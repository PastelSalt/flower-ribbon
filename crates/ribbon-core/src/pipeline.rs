//! End-to-end PNG (v1/v2) and Baseline JPEG encode/decode pipelines with atomic disk writes.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use tempfile::NamedTempFile;
use zeroize::Zeroizing;

use crate::FORMAT_VERSION;
use crate::carrier::jpeg::{
    ac_lsb, build_shuffled_ac_lattice, capacity_of_jpeg, decode_validated_jpeg,
    embed_jpeg_header_bytes, embed_jpeg_payload_uerd_stc, extract_jpeg_bytes,
    inspect_jpeg_capacity, jpeg_eoi_end_offset, partition_jpeg_header_pool, read_y_ac_at,
    serialize_and_verify_jpeg,
};
use crate::carrier::png::{
    PngImage, capacity_of_image, decode_validated_png, embed_bytes_hill_stc_h10_u32,
    embed_bytes_hill_stc_ternary_u32, embed_bytes_hill_stc_u32, embed_bytes_pm1_u32,
    copy_colour_chunks, encode_and_optimize_png, extract_bytes_lsb_u32, extract_bytes_stc_ternary_u32,
    inspect_png_capacity, partition_bootstrap_and_remaining_u32, png_iend_end_offset,
};
use crate::carrier::stc::{bits_to_bytes_lsb, stc_extract_h10, stc_extract_h7};
use crate::carrier::{CapacityInfo, EmbedStats, HEADER_OVERHEAD_BITS, StealthBudgetTier};
use crate::codec::{
    CompressionId, DEFAULT_MAX_DECOMPRESSED_BYTES, DEFAULT_ZSTD_LEVEL, compress_adaptive,
    decompress_bounded,
};
#[cfg(feature = "experimental-cascade")]
use crate::crypto::aead::select_random_cascade_suite;
use crate::crypto::aead::{
    AEAD_TAG_LEN, CipherSuite, CipherSuiteId, MANIFEST_CIPHERTEXT_LEN, MANIFEST_PLAINTEXT_LEN,
    XChaCha20Suite, decrypt_manifest, encrypt_manifest, generate_payload_nonces, suite_for_id,
};
use crate::crypto::kdf::{
    KdfParams, derive_manifest_key, derive_root_key_with_params, derive_scatter_key, random_array,
    random_locked_key,
};
use crate::crypto::mem::LockedKey;
use crate::crypto::scatter::CoordinateShuffler;
use crate::error::{Result, RibbonError};
use crate::format::sanitize::sanitize_filename;
use crate::format::vault::{RibbonVault, VaultEntry};
use crate::format::{
    BOOTSTRAP_LEN, BootstrapBlock, CarrierTypeId, EmbeddingMode, MAX_FILENAME_LEN, Manifest,
    PayloadKind, manifest_aad, payload_aad,
};

pub use crate::format::dual::{DualHideOutput, hide_dual_png_in_memory, hide_dual_vault_to_file};

const MANIFEST_BITS: usize = MANIFEST_CIPHERTEXT_LEN * 8;
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Configuration options for hiding a payload into a PNG or Baseline JPEG carrier.
#[derive(Debug, Clone, Copy)]
pub struct HideOptions {
    /// Zstandard compression effort (`0..=19`, default `9`).
    pub compression_level: i32,
    /// `oxipng` lossless filter/DEFLATE optimization preset (`0..=6`, default `2`).
    pub oxipng_preset: u8,
    /// Drop the cover's colour profile and pixel-density chunks from PNG output (default `false`:
    /// keep `iCCP`/`sRGB`/`gAMA`/`cHRM`/`pHYs` so the stego image looks like the cover). Text,
    /// time and EXIF chunks are always dropped.
    pub strip_metadata: bool,
    /// Embedding mode for PNG carriers (`PngV1Lsb` default, `PngV2HillStc7`, or `PngV3HillStc10`).
    /// Ignored for JPEG carriers (which always use `JpegUerdStc7`).
    pub embedding_mode: EmbeddingMode,
    /// Opt-in Phase 6 randomized two-pass cascade (`0x02`/`0x03`, requires `experimental-cascade`).
    pub experimental_cascade: bool,
    /// Optional explicit cipher suite override (intended for Phase 6 deterministic testing).
    pub cipher_suite_override: Option<CipherSuiteId>,
    /// Permits exceeding cover stego capacity by appending encrypted ciphertext after `IEND`/`EOI`
    /// (`EmbeddingMode::AppendedTail`, visibly enlarging output size).
    pub allow_overflow: bool,
    /// Whether the `*_to_file` helpers may replace an existing output file (default: refuse).
    pub overwrite: Overwrite,
    pub(crate) kdf_params: KdfParams,
}

impl Default for HideOptions {
    fn default() -> Self {
        Self {
            compression_level: DEFAULT_ZSTD_LEVEL,
            oxipng_preset: 2,
            strip_metadata: false,
            embedding_mode: EmbeddingMode::PngV1Lsb,
            experimental_cascade: false,
            cipher_suite_override: None,
            allow_overflow: false,
            overwrite: Overwrite::Refuse,
            kdf_params: KdfParams::active(),
        }
    }
}

impl HideOptions {
    /// Forces production Argon2id (`128 MiB`, `t = 3`, `p = 4`) even in builds that enable the
    /// `test-fast-kdf` feature. Used by compatibility tests against real `v1.0.0` files.
    #[must_use]
    pub fn with_production_kdf(mut self) -> Self {
        self.kdf_params = KdfParams::production();
        self
    }
}

pub(crate) fn resolve_hide_suite(options: &HideOptions) -> Result<Box<dyn CipherSuite>> {
    if let Some(id) = options.cipher_suite_override {
        return suite_for_id(id).map_err(|_| {
            RibbonError::InvalidInput(
                "requested cascade cipher suite requires building with `--features experimental-cascade`"
                    .into(),
            )
        });
    }
    if options.experimental_cascade {
        #[cfg(feature = "experimental-cascade")]
        {
            let suite_id = select_random_cascade_suite()?;
            return suite_for_id(suite_id);
        }
        #[cfg(not(feature = "experimental-cascade"))]
        {
            return Err(RibbonError::InvalidInput(
                "experimental-cascade mode requires building with `--features experimental-cascade`"
                    .into(),
            ));
        }
    }
    Ok(Box::new(XChaCha20Suite))
}

/// Whether file-writing helpers may replace an existing destination file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overwrite {
    /// Fail with [`RibbonError::OutputExists`] if the destination already exists (default).
    #[default]
    Refuse,
    /// Atomically replace an existing destination. Use only after the user confirmed it.
    Replace,
}

/// Fails if `output` is the same file as `cover`: hiding in place would destroy the original
/// even when overwriting is otherwise allowed.
pub(crate) fn ensure_output_is_not_cover(cover: &Path, output: &Path) -> Result<()> {
    if let (Ok(a), Ok(b)) = (fs::canonicalize(cover), fs::canonicalize(output))
        && a == b
    {
        return Err(RibbonError::OutputExists(
            "the output path is the cover image itself".into(),
        ));
    }
    Ok(())
}

/// Configuration options for extracting a payload from a stego carrier.
#[derive(Debug, Clone, Copy)]
pub struct ExtractOptions {
    /// Maximum allowed decompressed payload size in bytes (default `256 MiB`).
    pub max_decompressed_bytes: u64,
    /// Whether the `*_to_dir` helpers may replace existing files (default: refuse).
    pub overwrite: Overwrite,
    pub(crate) kdf_params: KdfParams,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            max_decompressed_bytes: DEFAULT_MAX_DECOMPRESSED_BYTES,
            overwrite: Overwrite::Refuse,
            kdf_params: KdfParams::active(),
        }
    }
}

impl ExtractOptions {
    /// Forces production Argon2id (`128 MiB`, `t = 3`, `p = 4`) even in builds that enable the
    /// `test-fast-kdf` feature. Required to open files made by a real release build.
    #[must_use]
    pub fn with_production_kdf(mut self) -> Self {
        self.kdf_params = KdfParams::production();
        self
    }
}

/// Output produced by PNG hide operations.
#[derive(Debug, Clone)]
pub struct HideOutput {
    /// Finalized, pixel-verified stego PNG bytes.
    pub stego_png: Vec<u8>,
    /// Effective steganographic embedding mode recorded in the Manifest.
    pub embedding_mode: EmbeddingMode,
    /// Embedding statistics (modified channels, `bpp`, stealth tier, sizes).
    pub stats: EmbedStats,
    /// Compression algorithm selected by the exact-size rule.
    pub compression: CompressionId,
    /// AEAD suite identifier encoded inside the manifest.
    pub cipher_suite: CipherSuiteId,
    /// Byte length of Region 3 ciphertext (including AEAD tag).
    pub payload_cipher_len: u64,
}

/// Format-agnostic output produced by auto-detecting hide operations (PNG or JPEG).
#[derive(Debug, Clone)]
pub struct HideAnyOutput {
    /// Carrier format that was produced.
    pub carrier_type: CarrierTypeId,
    /// Embedding mode recorded in the encrypted Manifest.
    pub embedding_mode: EmbeddingMode,
    /// Finalized stego image bytes (PNG or Baseline JPEG).
    pub stego_bytes: Vec<u8>,
    /// Embedding statistics (`bpp` for PNG, `bpnzAC` for JPEG).
    pub stats: EmbedStats,
    /// Compression algorithm selected by the exact-size rule.
    pub compression: CompressionId,
    /// AEAD suite identifier encoded inside the manifest.
    pub cipher_suite: CipherSuiteId,
    /// Region 3 payload framing kind (`SingleFile` or `VaultBundle`).
    pub payload_kind: PayloadKind,
    /// Byte length of Region 3 ciphertext (including AEAD tag).
    pub payload_cipher_len: u64,
}

/// Authenticated payload extracted from a stego carrier.
pub struct ExtractedPayload {
    /// Raw UTF-8 filename stored inside the authenticated manifest.
    pub raw_filename: String,
    /// Windows- and POSIX-safe sanitized basename used for disk output.
    pub sanitized_filename: String,
    /// Decrypted, decompressed payload bytes wrapped in [`Zeroizing`].
    pub data: Zeroizing<Vec<u8>>,
    /// Compression algorithm used inside the stego carrier.
    pub compression: CompressionId,
    /// Embedding mode recorded in the manifest.
    pub embedding_mode: EmbeddingMode,
    /// AEAD cipher suite used to wrap the payload.
    pub cipher_suite: CipherSuiteId,
    /// Region 3 payload framing kind (`SingleFile` or `VaultBundle`).
    pub payload_kind: PayloadKind,
}

/// Decrypted in-memory multi-file container (wrapping legacy single files seamlessly).
pub struct ExtractedVault {
    /// Contained secret files with Windows-safe deduplicated names.
    pub vault: RibbonVault,
    /// Compression algorithm used inside the stego carrier.
    pub compression: CompressionId,
    /// Embedding mode recorded in the manifest.
    pub embedding_mode: EmbeddingMode,
    /// AEAD cipher suite used to wrap the payload.
    pub cipher_suite: CipherSuiteId,
    /// Underlying manifest payload framing (`SingleFile` or `VaultBundle`).
    pub payload_kind: PayloadKind,
}

/// Detects carrier format from magic bytes (`PNG` vs `JPEG SOI`).
pub fn detect_carrier_type(bytes: &[u8]) -> Result<CarrierTypeId> {
    if bytes.starts_with(&PNG_MAGIC) {
        Ok(CarrierTypeId::Png)
    } else if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        Ok(CarrierTypeId::Jpeg)
    } else {
        Err(RibbonError::UnsupportedCarrier(
            "unrecognized image format; expected 8-bit RGB/RGBA PNG or Baseline JPEG".into(),
        ))
    }
}

/// Inspects capacity of either a PNG or Baseline JPEG carrier by magic bytes.
pub fn inspect_carrier_capacity(bytes: &[u8]) -> Result<CapacityInfo> {
    match detect_carrier_type(bytes)? {
        CarrierTypeId::Png => inspect_png_capacity(bytes),
        CarrierTypeId::Jpeg => inspect_jpeg_capacity(bytes),
    }
}

/// Embeds `payload` (labeled `filename`) into `cover_png` in memory (`PngV1Lsb`, `PngV2HillStc7`, or `PngV3HillStc10`).
pub fn hide_png_in_memory(
    cover_png: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    options: &HideOptions,
) -> Result<HideOutput> {
    hide_png_with_kind(
        cover_png,
        payload,
        filename,
        password,
        options,
        PayloadKind::SingleFile,
    )
}

fn hide_png_with_kind(
    cover_png: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    options: &HideOptions,
    payload_kind: PayloadKind,
) -> Result<HideOutput> {
    if !matches!(
        options.embedding_mode,
        EmbeddingMode::PngV1Lsb
            | EmbeddingMode::PngV2HillStc7
            | EmbeddingMode::PngV3HillStc10
            | EmbeddingMode::PngV4TernaryStc
    ) {
        return Err(RibbonError::InvalidInput(format!(
            "embedding mode {:?} is not supported for PNG encoding",
            options.embedding_mode
        )));
    }

    let mut img: PngImage = decode_validated_png(cover_png)?;
    if options.embedding_mode != EmbeddingMode::PngV1Lsb {
        crate::carrier::check_stc_budget(img.width, img.height)?;
    }
    let suite = resolve_hide_suite(options)?;
    let (compression, compressed_payload) = compress_adaptive(payload, options.compression_level)?;

    let payload_cipher_len = compressed_payload
        .len()
        .checked_add(suite.tag_overhead())
        .ok_or_else(|| RibbonError::InvalidInput("payload size overflow".into()))?
        as u64;

    let cap = capacity_of_image(&img);
    let (bpp, budget_tier) = cap.evaluate_png_budget(payload_cipher_len);
    let mut effective_mode = options.embedding_mode;
    if budget_tier == StealthBudgetTier::OverCapacity {
        let required_bits = HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_len.saturating_mul(8));
        if !options.allow_overflow || cap.eligible_bits < HEADER_OVERHEAD_BITS {
            return Err(RibbonError::InsufficientCapacity {
                required_bits,
                available_bits: cap.eligible_bits,
            });
        }
        effective_mode = EmbeddingMode::AppendedTail;
    }

    let salt: [u8; 16] = random_array()?;
    let manifest_nonce: [u8; 24] = random_array()?;
    let boot = BootstrapBlock {
        salt,
        manifest_nonce,
    };

    let master_key: LockedKey<32> = random_locked_key()?;
    let (payload_nonce_outer, payload_nonce_inner) = generate_payload_nonces(suite.id())?;

    let root_key = derive_root_key_with_params(password, &salt, options.kdf_params)?;
    let k_scatter = derive_scatter_key(&root_key);
    let k_manifest = derive_manifest_key(&root_key);

    let manifest = Manifest {
        format_version: FORMAT_VERSION,
        cipher_suite: suite.id(),
        compression,
        payload_cipher_len,
        payload_raw_len: payload.len() as u64,
        payload_nonce_outer,
        payload_nonce_inner,
        payload_master_key: *master_key.as_bytes(),
        filename: filename.to_owned(),
        embedding_mode: effective_mode,
        payload_kind,
    };
    let manifest_pt = manifest.to_bytes()?;
    let m_aad = manifest_aad(&salt, CarrierTypeId::Png);
    let sealed_manifest = encrypt_manifest(&k_manifest, &manifest_nonce, &manifest_pt, &m_aad)?;

    let manifest_tag: [u8; AEAD_TAG_LEN] = sealed_manifest[MANIFEST_PLAINTEXT_LEN..]
        .try_into()
        .map_err(|_| RibbonError::Crypto("invalid manifest tag slice".into()))?;
    let p_aad = payload_aad(&manifest_tag, FORMAT_VERSION);
    let payload_ciphertext = suite.encrypt(
        &master_key,
        &payload_nonce_outer,
        &payload_nonce_inner,
        &compressed_payload,
        &p_aad,
    )?;
    drop(compressed_payload);
    if payload_ciphertext.len() as u64 != payload_cipher_len {
        return Err(RibbonError::Crypto("ciphertext length mismatch".into()));
    }

    let (boot_coords, mut remaining_coords) = partition_bootstrap_and_remaining_u32(&img)?;
    let mut shuffler = CoordinateShuffler::new(k_scatter.as_bytes());
    let manifest_coords = shuffler.take_n(&mut remaining_coords, MANIFEST_BITS);

    let mut modified_channels = 0u64;
    modified_channels += embed_bytes_pm1_u32(&mut img.pixels, &boot_coords, &boot.to_bytes())?;
    modified_channels += embed_bytes_pm1_u32(&mut img.pixels, &manifest_coords, &sealed_manifest)?;

    match effective_mode {
        EmbeddingMode::PngV1Lsb => {
            let payload_bits = usize::try_from(payload_cipher_len)
                .ok()
                .and_then(|b| b.checked_mul(8))
                .ok_or_else(|| RibbonError::InvalidInput("payload bit count overflow".into()))?;
            let payload_coords = shuffler.take_n(&mut remaining_coords, payload_bits);
            modified_channels +=
                embed_bytes_pm1_u32(&mut img.pixels, &payload_coords, &payload_ciphertext)?;
        }
        EmbeddingMode::PngV2HillStc7 => {
            let rest_len = remaining_coords.len().saturating_sub(shuffler.cursor());
            let stc_coords = shuffler.take_n(&mut remaining_coords, rest_len);
            modified_channels +=
                embed_bytes_hill_stc_u32(&mut img, &stc_coords, &payload_ciphertext)?;
        }
        EmbeddingMode::PngV3HillStc10 => {
            let rest_len = remaining_coords.len().saturating_sub(shuffler.cursor());
            let stc_coords = shuffler.take_n(&mut remaining_coords, rest_len);
            modified_channels +=
                embed_bytes_hill_stc_h10_u32(&mut img, &stc_coords, &payload_ciphertext)?;
        }
        EmbeddingMode::PngV4TernaryStc => {
            let rest_len = remaining_coords.len().saturating_sub(shuffler.cursor());
            let stc_coords = shuffler.take_n(&mut remaining_coords, rest_len);
            modified_channels +=
                embed_bytes_hill_stc_ternary_u32(&mut img, &stc_coords, &payload_ciphertext)?;
        }
        EmbeddingMode::AppendedTail => {
            // Only Region 1 + Region 2 sit in pixels; encrypted ciphertext appends after IEND.
        }
        EmbeddingMode::JpegUerdStc7 => unreachable!(),
    }

    let (mut stego_png, pre_oxipng_bytes) = encode_and_optimize_png(&img, options.oxipng_preset)?;
    if !options.strip_metadata {
        stego_png = copy_colour_chunks(cover_png, stego_png);
    }
    if effective_mode == EmbeddingMode::AppendedTail {
        stego_png.extend_from_slice(&payload_ciphertext);
    }
    drop(payload_ciphertext);
    let post_oxipng_bytes = stego_png.len();
    let total_bits_embedded = if effective_mode == EmbeddingMode::AppendedTail {
        HEADER_OVERHEAD_BITS
    } else {
        HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_len * 8)
    };

    let stats = EmbedStats {
        width: img.width,
        height: img.height,
        eligible_pixels: cap.eligible_units,
        eligible_channels: cap.eligible_bits,
        total_bits_embedded,
        modified_channels,
        bpp,
        budget_tier,
        pre_oxipng_bytes,
        post_oxipng_bytes,
    };

    Ok(HideOutput {
        stego_png,
        embedding_mode: effective_mode,
        stats,
        compression,
        cipher_suite: suite.id(),
        payload_cipher_len,
    })
}

/// Extracts and authenticates a payload from `stego_png` in memory (`PngV1Lsb` or `PngV2HillStc7`).
pub fn extract_png_from_memory(
    stego_png: &[u8],
    password: &[u8],
    options: &ExtractOptions,
) -> Result<ExtractedPayload> {
    let img = decode_validated_png(stego_png)?;
    let (boot_coords, mut remaining_coords) =
        partition_bootstrap_and_remaining_u32(&img).map_err(|err| match err {
            RibbonError::InsufficientCapacity { .. } => RibbonError::AuthenticationFailed,
            other => other,
        })?;

    let boot_raw = extract_bytes_lsb_u32(&img.pixels, &boot_coords, BOOTSTRAP_LEN)?;
    let boot_arr: [u8; BOOTSTRAP_LEN] = boot_raw
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;
    let boot = BootstrapBlock::from_bytes(&boot_arr);

    let root_key = derive_root_key_with_params(password, &boot.salt, options.kdf_params)?;
    let k_scatter = derive_scatter_key(&root_key);
    let k_manifest = derive_manifest_key(&root_key);

    let mut shuffler = CoordinateShuffler::new(k_scatter.as_bytes());
    let manifest_coords = shuffler.take_n(&mut remaining_coords, MANIFEST_BITS);
    if manifest_coords.len() != MANIFEST_BITS {
        return Err(RibbonError::AuthenticationFailed);
    }

    let sealed_manifest_vec =
        extract_bytes_lsb_u32(&img.pixels, &manifest_coords, MANIFEST_CIPHERTEXT_LEN)?;
    let sealed_manifest: [u8; MANIFEST_CIPHERTEXT_LEN] = sealed_manifest_vec
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;

    let m_aad = manifest_aad(&boot.salt, CarrierTypeId::Png);
    let manifest_pt =
        match decrypt_manifest(&k_manifest, &boot.manifest_nonce, &sealed_manifest, &m_aad) {
            Ok(pt) => pt,
            Err(_) => {
                // Zero-extra-Argon2id Dual-Ribbon fallback: attempt inner Hidden Vault B using RootKey.
                let (_, mut fresh_non_boot) = partition_bootstrap_and_remaining_u32(&img)
                    .map_err(|_| RibbonError::AuthenticationFailed)?;
                return crate::format::dual::try_extract_hidden_png(
                    &img,
                    &boot,
                    &mut fresh_non_boot,
                    &root_key,
                    options,
                );
            }
        };
    let manifest = Manifest::from_bytes(&manifest_pt)?;

    if !matches!(
        manifest.embedding_mode,
        EmbeddingMode::PngV1Lsb
            | EmbeddingMode::PngV2HillStc7
            | EmbeddingMode::PngV3HillStc10
            | EmbeddingMode::PngV4TernaryStc
            | EmbeddingMode::AppendedTail
    ) {
        return Err(RibbonError::UnsupportedCarrier(format!(
            "embedding mode {:?} is not supported in this decoder version",
            manifest.embedding_mode
        )));
    }

    let suite = suite_for_id(manifest.cipher_suite)?;
    if manifest.payload_cipher_len < suite.tag_overhead() as u64 {
        return Err(RibbonError::AuthenticationFailed);
    }

    let payload_ct = if manifest.embedding_mode == EmbeddingMode::AppendedTail {
        let iend_end = png_iend_end_offset(stego_png)?;
        let tail = stego_png
            .get(iend_end..)
            .ok_or(RibbonError::AuthenticationFailed)?;
        let expected_len = usize::try_from(manifest.payload_cipher_len)
            .map_err(|_| RibbonError::AuthenticationFailed)?;
        if tail.len() != expected_len {
            return Err(RibbonError::AuthenticationFailed);
        }
        tail.to_vec()
    } else {
        let cipher_bits = usize::try_from(manifest.payload_cipher_len)
            .ok()
            .and_then(|b| b.checked_mul(8))
            .ok_or(RibbonError::AuthenticationFailed)?;
        let available_remaining = remaining_coords.len().saturating_sub(shuffler.cursor());
        if cipher_bits > available_remaining {
            return Err(RibbonError::AuthenticationFailed);
        }

        match manifest.embedding_mode {
            EmbeddingMode::PngV1Lsb => {
                let payload_coords = shuffler.take_n(&mut remaining_coords, cipher_bits);
                extract_bytes_lsb_u32(
                    &img.pixels,
                    &payload_coords,
                    manifest.payload_cipher_len as usize,
                )?
            }
            EmbeddingMode::PngV2HillStc7 => {
                let stc_coords = shuffler.take_n(&mut remaining_coords, available_remaining);
                let stego_bits: Vec<u8> =
                    stc_coords.iter().map(|&c| img.pixels[c as usize] & 1).collect();
                let msg_bits = stc_extract_h7(&stego_bits, cipher_bits);
                bits_to_bytes_lsb(&msg_bits)
            }
            EmbeddingMode::PngV3HillStc10 => {
                let stc_coords = shuffler.take_n(&mut remaining_coords, available_remaining);
                let stego_bits: Vec<u8> =
                    stc_coords.iter().map(|&c| img.pixels[c as usize] & 1).collect();
                let msg_bits = stc_extract_h10(&stego_bits, cipher_bits);
                bits_to_bytes_lsb(&msg_bits)
            }
            EmbeddingMode::PngV4TernaryStc => {
                let stc_coords = shuffler.take_n(&mut remaining_coords, available_remaining);
                extract_bytes_stc_ternary_u32(
                    &img.pixels,
                    &stc_coords,
                    manifest.payload_cipher_len as usize,
                )?
            }
            _ => unreachable!(),
        }
    };

    let manifest_tag: [u8; AEAD_TAG_LEN] = sealed_manifest[MANIFEST_PLAINTEXT_LEN..]
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;
    let p_aad = payload_aad(&manifest_tag, manifest.format_version);

    let master_key = LockedKey::from_bytes(manifest.payload_master_key);
    let compressed_pt = suite.decrypt(
        &master_key,
        &manifest.payload_nonce_outer,
        &manifest.payload_nonce_inner,
        &payload_ct,
        &p_aad,
    )?;

    let effective_max = if manifest.embedding_mode == EmbeddingMode::AppendedTail
        && manifest.compression == CompressionId::Raw
        && options.max_decompressed_bytes > 0
    {
        options.max_decompressed_bytes.max(manifest.payload_raw_len)
    } else {
        options.max_decompressed_bytes
    };
    let raw_data = decompress_bounded(
        &compressed_pt,
        manifest.compression,
        manifest.payload_raw_len,
        effective_max,
    )?;

    let raw_filename = manifest.filename.clone();
    let sanitized_filename = sanitize_filename(&raw_filename);

    Ok(ExtractedPayload {
        raw_filename,
        sanitized_filename,
        data: raw_data,
        compression: manifest.compression,
        embedding_mode: manifest.embedding_mode,
        cipher_suite: manifest.cipher_suite,
        payload_kind: manifest.payload_kind,
    })
}

/// Embeds `payload` into a Baseline JPEG in memory using closed outward-only header steps
/// and UERD + Wet-Paper STC (`h = 7`) over luminance AC coefficients.
pub fn hide_jpeg_in_memory(
    cover_jpeg: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    options: &HideOptions,
) -> Result<HideAnyOutput> {
    hide_jpeg_with_kind(
        cover_jpeg,
        payload,
        filename,
        password,
        options,
        PayloadKind::SingleFile,
    )
}

/// How many fresh keys `hide` tries when wet-paper STC cannot place a payload that passed the
/// capacity gate. Each key gives a different coefficient shuffle; a payload near the gate fails on
/// roughly 2 to 5 % of keys, so five attempts make a failure vanishingly rare.
const JPEG_STC_ATTEMPTS: usize = 5;

fn hide_jpeg_with_kind(
    cover_jpeg: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    options: &HideOptions,
    payload_kind: PayloadKind,
) -> Result<HideAnyOutput> {
    let mut stc_failed = false;
    let mut last = None;
    for _ in 0..JPEG_STC_ATTEMPTS {
        stc_failed = false;
        match hide_jpeg_attempt(
            cover_jpeg,
            payload,
            filename,
            password,
            options,
            payload_kind,
            &mut stc_failed,
        ) {
            Err(err) if stc_failed => last = Some(err),
            other => return other,
        }
    }
    debug_assert!(stc_failed);
    Err(last.unwrap_or_else(|| RibbonError::InvalidInput("JPEG embedding failed".into())))
}

fn hide_jpeg_attempt(
    cover_jpeg: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    options: &HideOptions,
    payload_kind: PayloadKind,
    stc_failed: &mut bool,
) -> Result<HideAnyOutput> {
    let (meta, mut coeffs) = decode_validated_jpeg(cover_jpeg)?;
    let suite = resolve_hide_suite(options)?;
    let (compression, compressed_payload) = compress_adaptive(payload, options.compression_level)?;

    let payload_cipher_len = compressed_payload
        .len()
        .checked_add(suite.tag_overhead())
        .ok_or_else(|| RibbonError::InvalidInput("payload size overflow".into()))?
        as u64;

    let cap = capacity_of_jpeg(&meta, &coeffs);
    let (bpnzac, budget_tier) = cap.evaluate_jpeg_budget(payload_cipher_len);
    let mut effective_mode = EmbeddingMode::JpegUerdStc7;
    if budget_tier == StealthBudgetTier::OverCapacity {
        let required_bits = HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_len.saturating_mul(8));
        if !options.allow_overflow || cap.eligible_bits < HEADER_OVERHEAD_BITS {
            return Err(RibbonError::InsufficientCapacity {
                required_bits,
                // The figure STC can actually fill, not the nominal dry-coefficient count.
                available_bits: HEADER_OVERHEAD_BITS
                    .saturating_add(cap.max_payload_cipher_bytes.saturating_mul(8)),
            });
        }
        effective_mode = EmbeddingMode::AppendedTail;
    }

    let salt: [u8; 16] = random_array()?;
    let manifest_nonce: [u8; 24] = random_array()?;
    let boot = BootstrapBlock {
        salt,
        manifest_nonce,
    };

    let master_key: LockedKey<32> = random_locked_key()?;
    let (payload_nonce_outer, payload_nonce_inner) = generate_payload_nonces(suite.id())?;

    let root_key = derive_root_key_with_params(password, &salt, options.kdf_params)?;
    let k_scatter = derive_scatter_key(&root_key);
    let k_manifest = derive_manifest_key(&root_key);

    let manifest = Manifest {
        format_version: FORMAT_VERSION,
        cipher_suite: suite.id(),
        compression,
        payload_cipher_len,
        payload_raw_len: payload.len() as u64,
        payload_nonce_outer,
        payload_nonce_inner,
        payload_master_key: *master_key.as_bytes(),
        filename: filename.to_owned(),
        embedding_mode: effective_mode,
        payload_kind,
    };
    let manifest_pt = manifest.to_bytes()?;
    let m_aad = manifest_aad(&salt, CarrierTypeId::Jpeg);
    let sealed_manifest = encrypt_manifest(&k_manifest, &manifest_nonce, &manifest_pt, &m_aad)?;

    let manifest_tag: [u8; AEAD_TAG_LEN] = sealed_manifest[MANIFEST_PLAINTEXT_LEN..]
        .try_into()
        .map_err(|_| RibbonError::Crypto("invalid manifest tag slice".into()))?;
    let p_aad = payload_aad(&manifest_tag, FORMAT_VERSION);
    let payload_ciphertext = suite.encrypt(
        &master_key,
        &payload_nonce_outer,
        &payload_nonce_inner,
        &compressed_payload,
        &p_aad,
    )?;
    drop(compressed_payload);

    let (boot_coords, mut remaining_dry) = partition_jpeg_header_pool(&meta, &coeffs)?;
    let mut shuffler = CoordinateShuffler::new(k_scatter.as_bytes());
    let manifest_coords = shuffler.take_n(&mut remaining_dry, MANIFEST_BITS);

    let mut modified_ac = 0u64;
    modified_ac += embed_jpeg_header_bytes(&mut coeffs, &boot_coords, &boot.to_bytes())?;
    modified_ac += embed_jpeg_header_bytes(&mut coeffs, &manifest_coords, &sealed_manifest)?;

    if effective_mode == EmbeddingMode::JpegUerdStc7 {
        let y_blocks = coeffs.components[0].blocks.len();
        let lattice =
            build_shuffled_ac_lattice(y_blocks, k_scatter.as_bytes(), &boot_coords, &manifest_coords);
        modified_ac += embed_jpeg_payload_uerd_stc(&meta, &mut coeffs, &lattice, &payload_ciphertext)
            .inspect_err(|err| {
                // Only a placement failure is worth another key; the capacity gate already passed.
                *stc_failed = matches!(err, RibbonError::InsufficientCapacity { .. });
            })?;
    }

    let mut stego_jpeg = serialize_and_verify_jpeg(cover_jpeg, &coeffs)?;
    if effective_mode == EmbeddingMode::AppendedTail {
        stego_jpeg.extend_from_slice(&payload_ciphertext);
    }
    drop(payload_ciphertext);
    let stego_len = stego_jpeg.len();
    let total_bits_embedded = if effective_mode == EmbeddingMode::AppendedTail {
        HEADER_OVERHEAD_BITS
    } else {
        HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_len * 8)
    };

    let stats = EmbedStats {
        width: u32::from(meta.width),
        height: u32::from(meta.height),
        eligible_pixels: cap.eligible_units,
        eligible_channels: cap.eligible_bits,
        total_bits_embedded,
        modified_channels: modified_ac,
        bpp: bpnzac,
        budget_tier,
        pre_oxipng_bytes: stego_len,
        post_oxipng_bytes: stego_len,
    };

    Ok(HideAnyOutput {
        carrier_type: CarrierTypeId::Jpeg,
        embedding_mode: effective_mode,
        stego_bytes: stego_jpeg,
        stats,
        compression,
        cipher_suite: suite.id(),
        payload_kind,
        payload_cipher_len,
    })
}

/// Extracts and authenticates a payload from a Baseline stego JPEG in memory.
pub fn extract_jpeg_from_memory(
    stego_jpeg: &[u8],
    password: &[u8],
    options: &ExtractOptions,
) -> Result<ExtractedPayload> {
    let (meta, coeffs) = decode_validated_jpeg(stego_jpeg)?;
    let (boot_coords, mut remaining_dry) = partition_jpeg_header_pool(&meta, &coeffs).map_err(
        |err| match err {
            RibbonError::InsufficientCapacity { .. } => RibbonError::AuthenticationFailed,
            other => other,
        },
    )?;

    let boot_raw = extract_jpeg_bytes(&coeffs, &boot_coords, BOOTSTRAP_LEN)?;
    let boot_arr: [u8; BOOTSTRAP_LEN] = boot_raw
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;
    let boot = BootstrapBlock::from_bytes(&boot_arr);

    let root_key = derive_root_key_with_params(password, &boot.salt, options.kdf_params)?;
    let k_scatter = derive_scatter_key(&root_key);
    let k_manifest = derive_manifest_key(&root_key);

    let mut shuffler = CoordinateShuffler::new(k_scatter.as_bytes());
    let manifest_coords = shuffler.take_n(&mut remaining_dry, MANIFEST_BITS);
    if manifest_coords.len() != MANIFEST_BITS {
        return Err(RibbonError::AuthenticationFailed);
    }

    let sealed_manifest_vec = extract_jpeg_bytes(&coeffs, &manifest_coords, MANIFEST_CIPHERTEXT_LEN)?;
    let sealed_manifest: [u8; MANIFEST_CIPHERTEXT_LEN] = sealed_manifest_vec
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;

    let m_aad = manifest_aad(&boot.salt, CarrierTypeId::Jpeg);
    let manifest_pt =
        decrypt_manifest(&k_manifest, &boot.manifest_nonce, &sealed_manifest, &m_aad)?;
    let manifest = Manifest::from_bytes(&manifest_pt)?;

    if !matches!(
        manifest.embedding_mode,
        EmbeddingMode::JpegUerdStc7 | EmbeddingMode::AppendedTail
    ) {
        return Err(RibbonError::UnsupportedCarrier(format!(
            "embedding mode {:?} is invalid for JPEG carrier",
            manifest.embedding_mode
        )));
    }

    let suite = suite_for_id(manifest.cipher_suite)?;
    if manifest.payload_cipher_len < suite.tag_overhead() as u64 {
        return Err(RibbonError::AuthenticationFailed);
    }

    let payload_ct = if manifest.embedding_mode == EmbeddingMode::AppendedTail {
        let eoi_end = jpeg_eoi_end_offset(stego_jpeg)?;
        let tail = stego_jpeg
            .get(eoi_end..)
            .ok_or(RibbonError::AuthenticationFailed)?;
        let expected_len = usize::try_from(manifest.payload_cipher_len)
            .map_err(|_| RibbonError::AuthenticationFailed)?;
        if tail.len() != expected_len {
            return Err(RibbonError::AuthenticationFailed);
        }
        tail.to_vec()
    } else {
        let cipher_bits = usize::try_from(manifest.payload_cipher_len)
            .ok()
            .and_then(|b| b.checked_mul(8))
            .ok_or(RibbonError::AuthenticationFailed)?;

        let y_blocks = coeffs.components[0].blocks.len();
        let lattice =
            build_shuffled_ac_lattice(y_blocks, k_scatter.as_bytes(), &boot_coords, &manifest_coords);
        if cipher_bits > lattice.len() {
            return Err(RibbonError::AuthenticationFailed);
        }

        let stego_bits: Vec<u8> = lattice
            .iter()
            .map(|&coord| ac_lsb(read_y_ac_at(&coeffs, coord)))
            .collect();
        let msg_bits = stc_extract_h7(&stego_bits, cipher_bits);
        bits_to_bytes_lsb(&msg_bits)
    };

    let manifest_tag: [u8; AEAD_TAG_LEN] = sealed_manifest[MANIFEST_PLAINTEXT_LEN..]
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;
    let p_aad = payload_aad(&manifest_tag, manifest.format_version);

    let master_key = LockedKey::from_bytes(manifest.payload_master_key);
    let compressed_pt = suite.decrypt(
        &master_key,
        &manifest.payload_nonce_outer,
        &manifest.payload_nonce_inner,
        &payload_ct,
        &p_aad,
    )?;

    let effective_max = if manifest.embedding_mode == EmbeddingMode::AppendedTail
        && manifest.compression == CompressionId::Raw
        && options.max_decompressed_bytes > 0
    {
        options.max_decompressed_bytes.max(manifest.payload_raw_len)
    } else {
        options.max_decompressed_bytes
    };
    let raw_data = decompress_bounded(
        &compressed_pt,
        manifest.compression,
        manifest.payload_raw_len,
        effective_max,
    )?;

    let raw_filename = manifest.filename.clone();
    let sanitized_filename = sanitize_filename(&raw_filename);

    Ok(ExtractedPayload {
        raw_filename,
        sanitized_filename,
        data: raw_data,
        compression: manifest.compression,
        embedding_mode: manifest.embedding_mode,
        cipher_suite: manifest.cipher_suite,
        payload_kind: manifest.payload_kind,
    })
}

/// Auto-detects PNG vs Baseline JPEG and embeds `payload` into `cover_bytes`.
pub fn hide_auto_in_memory(
    cover_bytes: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    options: &HideOptions,
) -> Result<HideAnyOutput> {
    hide_auto_with_kind(
        cover_bytes,
        payload,
        filename,
        password,
        options,
        PayloadKind::SingleFile,
    )
}

fn hide_auto_with_kind(
    cover_bytes: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    options: &HideOptions,
    payload_kind: PayloadKind,
) -> Result<HideAnyOutput> {
    match detect_carrier_type(cover_bytes)? {
        CarrierTypeId::Png => {
            let out = hide_png_with_kind(
                cover_bytes,
                payload,
                filename,
                password,
                options,
                payload_kind,
            )?;
            Ok(HideAnyOutput {
                carrier_type: CarrierTypeId::Png,
                embedding_mode: out.embedding_mode,
                stego_bytes: out.stego_png,
                stats: out.stats,
                compression: out.compression,
                cipher_suite: out.cipher_suite,
                payload_kind,
                payload_cipher_len: out.payload_cipher_len,
            })
        }
        CarrierTypeId::Jpeg => hide_jpeg_with_kind(
            cover_bytes,
            payload,
            filename,
            password,
            options,
            payload_kind,
        ),
    }
}

/// Packs one or more files in a [`RibbonVault`] into `cover_bytes` (PNG or Baseline JPEG).
///
/// Uses compact Alpha 1 `PayloadKind::SingleFile` when packing a single timestamp-stripped file,
/// and `PayloadKind::VaultBundle` (`RVLT`) for multi-file or timestamp-preserving vaults.
pub fn hide_vault_in_memory(
    cover_bytes: &[u8],
    vault: &RibbonVault,
    password: &[u8],
    options: &HideOptions,
) -> Result<HideAnyOutput> {
    if vault.entries.is_empty() {
        return Err(RibbonError::InvalidInput(
            "at least one payload file is required".into(),
        ));
    }
    if vault.entries.len() == 1
        && vault.entries[0].mtime_unix == 0
        && vault.entries[0].raw_name.len() <= MAX_FILENAME_LEN
    {
        let entry = &vault.entries[0];
        return hide_auto_with_kind(
            cover_bytes,
            &entry.data,
            &entry.raw_name,
            password,
            options,
            PayloadKind::SingleFile,
        );
    }
    let vault_bytes = vault.to_bytes()?;
    hide_auto_with_kind(
        cover_bytes,
        &vault_bytes,
        "vault.rvlt",
        password,
        options,
        PayloadKind::VaultBundle,
    )
}

/// Reads `cover_path` and `payload_paths`, packs them into a PNG/JPEG vault, and writes atomically.
pub fn hide_vault_to_file(
    cover_path: &Path,
    payload_paths: &[PathBuf],
    output_path: &Path,
    password: &[u8],
    strip_timestamps: bool,
    options: &HideOptions,
) -> Result<HideAnyOutput> {
    if payload_paths.is_empty() {
        return Err(RibbonError::InvalidInput(
            "at least one payload path is required".into(),
        ));
    }
    ensure_output_is_not_cover(cover_path, output_path)?;
    let cover_bytes = fs::read(cover_path)?;
    let mut entries = Vec::with_capacity(payload_paths.len());
    for path in payload_paths {
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| RibbonError::InvalidInput("payload filename must be valid UTF-8".into()))?;
        let data = fs::read(path)?;
        let mtime_unix = if strip_timestamps {
            0
        } else {
            fs::metadata(path)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0)
        };
        entries.push(VaultEntry::from_bytes(filename, data, mtime_unix)?);
    }
    let vault = RibbonVault { entries };
    let out = hide_vault_in_memory(&cover_bytes, &vault, password, options)?;
    write_atomic(output_path, &out.stego_bytes, options.overwrite)?;
    Ok(out)
}

/// Extracts and authenticates a stego PNG or Baseline JPEG into an in-memory [`ExtractedVault`].
pub fn extract_vault_from_memory(
    stego_bytes: &[u8],
    password: &[u8],
    options: &ExtractOptions,
) -> Result<ExtractedVault> {
    let extracted = extract_auto_from_memory(stego_bytes, password, options)?;
    let vault = match extracted.payload_kind {
        PayloadKind::SingleFile => RibbonVault::from_single(
            &extracted.raw_filename,
            &extracted.sanitized_filename,
            extracted.data,
        ),
        PayloadKind::VaultBundle => {
            let vault_max = if extracted.embedding_mode == EmbeddingMode::AppendedTail
                && extracted.compression == CompressionId::Raw
                && options.max_decompressed_bytes > 0
            {
                options
                    .max_decompressed_bytes
                    .max(extracted.data.len() as u64)
            } else {
                options.max_decompressed_bytes
            };
            RibbonVault::from_bytes(&extracted.data, vault_max)?
        }
    };
    Ok(ExtractedVault {
        vault,
        compression: extracted.compression,
        embedding_mode: extracted.embedding_mode,
        cipher_suite: extracted.cipher_suite,
        payload_kind: extracted.payload_kind,
    })
}

/// Authenticates `stego_path`, optionally filters entries by `only_names`, and writes sanitized files atomically.
pub fn extract_vault_to_dir(
    stego_path: &Path,
    output_dir: &Path,
    password: &[u8],
    only_names: Option<&[String]>,
    options: &ExtractOptions,
) -> Result<(Vec<PathBuf>, ExtractedVault)> {
    let stego_bytes = fs::read(stego_path)?;
    let extracted = extract_vault_from_memory(&stego_bytes, password, options)?;

    let selected: Vec<&VaultEntry> = match only_names {
        Some(filter) if !filter.is_empty() => {
            let entries = &extracted.vault.entries;
            let mut matched_indices = vec![false; entries.len()];
            for wanted in filter {
                let mut found_sanitized = false;
                for (i, entry) in entries.iter().enumerate() {
                    if entry.sanitized_name.eq_ignore_ascii_case(wanted) {
                        matched_indices[i] = true;
                        found_sanitized = true;
                    }
                }
                if !found_sanitized {
                    for (i, entry) in entries.iter().enumerate() {
                        if entry.raw_name.eq_ignore_ascii_case(wanted) {
                            matched_indices[i] = true;
                        }
                    }
                }
            }
            entries
                .iter()
                .enumerate()
                .filter_map(|(i, entry)| matched_indices[i].then_some(entry))
                .collect()
        }
        _ => extracted.vault.entries.iter().collect(),
    };

    if selected.is_empty() {
        return Err(RibbonError::InvalidInput(
            "none of the requested filenames were found in the vault".into(),
        ));
    }

    let written = save_vault_entries_to_dir(&selected, output_dir, options.overwrite)?;
    Ok((written, extracted))
}

/// Atomically writes already-authenticated [`VaultEntry`] items into `output_dir`.
pub fn save_vault_entries_to_dir(
    entries: &[&VaultEntry],
    output_dir: &Path,
    overwrite: Overwrite,
) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(output_dir)?;
    let dests: Vec<PathBuf> = entries
        .iter()
        .map(|entry| output_dir.join(&entry.sanitized_name))
        .collect();
    // Check every destination first so a collision does not leave a half-written extraction.
    if overwrite == Overwrite::Refuse
        && let Some(existing) = dests.iter().find(|d| d.exists())
    {
        return Err(RibbonError::OutputExists(format!(
            "'{}' already exists (pass --force or choose another folder)",
            existing.display()
        )));
    }
    let mut written = Vec::with_capacity(entries.len());
    for (entry, dest_path) in entries.iter().zip(dests) {
        write_atomic(&dest_path, &entry.data, overwrite)?;
        written.push(dest_path);
    }
    Ok(written)
}

/// Auto-detects PNG vs Baseline JPEG and extracts an authenticated payload.
pub fn extract_auto_from_memory(
    stego_bytes: &[u8],
    password: &[u8],
    options: &ExtractOptions,
) -> Result<ExtractedPayload> {
    match detect_carrier_type(stego_bytes)? {
        CarrierTypeId::Png => extract_png_from_memory(stego_bytes, password, options),
        CarrierTypeId::Jpeg => extract_jpeg_from_memory(stego_bytes, password, options),
    }
}

/// Reads `cover_path` and `payload_path`, embeds into PNG, and writes `output_path` atomically.
pub fn hide_png_to_file(
    cover_path: &Path,
    payload_path: &Path,
    output_path: &Path,
    password: &[u8],
    options: &HideOptions,
) -> Result<HideOutput> {
    ensure_output_is_not_cover(cover_path, output_path)?;
    let cover_bytes = fs::read(cover_path)?;
    let payload_bytes = Zeroizing::new(fs::read(payload_path)?);
    let filename = payload_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| RibbonError::InvalidInput("payload filename must be valid UTF-8".into()))?;

    let out = hide_png_in_memory(&cover_bytes, &payload_bytes, filename, password, options)?;
    write_atomic(output_path, &out.stego_png, options.overwrite)?;
    Ok(out)
}

/// Auto-detects PNG or Baseline JPEG cover, embeds payload, and writes `output_path` atomically.
pub fn hide_auto_to_file(
    cover_path: &Path,
    payload_path: &Path,
    output_path: &Path,
    password: &[u8],
    options: &HideOptions,
) -> Result<HideAnyOutput> {
    ensure_output_is_not_cover(cover_path, output_path)?;
    let cover_bytes = fs::read(cover_path)?;
    let payload_bytes = Zeroizing::new(fs::read(payload_path)?);
    let filename = payload_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| RibbonError::InvalidInput("payload filename must be valid UTF-8".into()))?;

    let out = hide_auto_in_memory(&cover_bytes, &payload_bytes, filename, password, options)?;
    write_atomic(output_path, &out.stego_bytes, options.overwrite)?;
    Ok(out)
}

/// Extracts and authenticates `stego_path` (PNG), writing the sanitized file atomically into `output_dir`.
pub fn extract_png_to_dir(
    stego_path: &Path,
    output_dir: &Path,
    password: &[u8],
    options: &ExtractOptions,
) -> Result<(PathBuf, ExtractedPayload)> {
    extract_auto_to_dir(stego_path, output_dir, password, options)
}

/// Auto-detects PNG or Baseline JPEG stego file, extracts & authenticates, and writes atomically.
///
/// Guarantees zero files are created if authentication, decompression, or validation fails.
pub fn extract_auto_to_dir(
    stego_path: &Path,
    output_dir: &Path,
    password: &[u8],
    options: &ExtractOptions,
) -> Result<(PathBuf, ExtractedPayload)> {
    let stego_bytes = fs::read(stego_path)?;
    let extracted = extract_auto_from_memory(&stego_bytes, password, options)?;
    fs::create_dir_all(output_dir)?;
    let dest_path = output_dir.join(&extracted.sanitized_filename);
    write_atomic(&dest_path, &extracted.data, options.overwrite)?;
    Ok((dest_path, extracted))
}

/// Atomically persists `bytes` to `dest_path` using a same-volume temporary file.
pub fn write_bytes_atomic(dest_path: &Path, bytes: &[u8], overwrite: Overwrite) -> Result<()> {
    write_atomic(dest_path, bytes, overwrite)
}

fn write_atomic(dest_path: &Path, bytes: &[u8], overwrite: Overwrite) -> Result<()> {
    let parent = dest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if let Some(p) = dest_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(p)?;
    }

    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.flush()?;
    match overwrite {
        Overwrite::Replace => {
            tmp.persist(dest_path)
                .map_err(|err| RibbonError::Io(err.error))?;
        }
        Overwrite::Refuse => {
            // Atomic "create new": no race between an existence check and the rename.
            tmp.persist_noclobber(dest_path).map_err(|err| {
                if err.error.kind() == std::io::ErrorKind::AlreadyExists {
                    RibbonError::OutputExists(format!(
                        "'{}' already exists (pass --force or choose another path)",
                        dest_path.display()
                    ))
                } else {
                    RibbonError::Io(err.error)
                }
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use png::{BitDepth, ColorType};
    use tempfile::tempdir;

    use super::{
        ExtractOptions, HideOptions, extract_png_from_memory, extract_png_to_dir,
        hide_png_in_memory, hide_png_to_file,
    };
    use crate::carrier::png::test_helpers::make_synthetic_png;
    use crate::codec::CompressionId;
    use crate::crypto::kdf::KdfParams;
    use crate::error::RibbonError;
    use crate::format::EmbeddingMode;

    fn fast_hide_opts(mode: EmbeddingMode) -> HideOptions {
        HideOptions {
            embedding_mode: mode,
            kdf_params: KdfParams::fast_test(),
            ..HideOptions::default()
        }
    }

    fn fast_extract_opts() -> ExtractOptions {
        ExtractOptions {
            kdf_params: KdfParams::fast_test(),
            ..ExtractOptions::default()
        }
    }

    #[test]
    fn roundtrip_rgb_and_rgba_png_v1_and_v2_hill_stc() {
        let payload = b"Flower Ribbon test payload! ".repeat(40);
        let expected_hash = blake3::hash(&payload);

        for mode in [
            EmbeddingMode::PngV1Lsb,
            EmbeddingMode::PngV2HillStc7,
            EmbeddingMode::PngV3HillStc10,
        ] {
            for color_type in [ColorType::Rgb, ColorType::Rgba] {
                let cover = make_synthetic_png(120, 120, color_type, BitDepth::Eight, false);
                let hidden = hide_png_in_memory(
                    &cover,
                    &payload,
                    "艦上LOYALTY.txt",
                    b"strong-passphrase",
                    &fast_hide_opts(mode),
                )
                .unwrap();
                assert_eq!(hidden.compression, CompressionId::Zstd);

                let extracted = extract_png_from_memory(
                    &hidden.stego_png,
                    b"strong-passphrase",
                    &fast_extract_opts(),
                )
                .unwrap();
                assert_eq!(blake3::hash(&extracted.data), expected_hash);
                assert_eq!(extracted.sanitized_filename, "艦上LOYALTY.txt");
                assert_eq!(extracted.embedding_mode, mode);

                assert!(matches!(
                    extract_png_from_memory(
                        &hidden.stego_png,
                        b"wrong-passphrase",
                        &fast_extract_opts()
                    ),
                    Err(RibbonError::AuthenticationFailed)
                ));
            }
        }
    }

    #[test]
    fn disk_roundtrip_writes_atomically_and_writes_zero_files_on_auth_failure() {
        let dir = tempdir().unwrap();
        let cover_path = dir.path().join("cover.png");
        let payload_path = dir.path().join("艦上LOYALTY.txt");
        let stego_path = dir.path().join("stego.png");
        let out_dir = dir.path().join("extracted");

        let cover = make_synthetic_png(128, 128, ColorType::Rgb, BitDepth::Eight, false);
        let secret = b"Atomic disk persistence test payload";
        std::fs::write(&cover_path, &cover).unwrap();
        std::fs::write(&payload_path, secret).unwrap();

        let _ = hide_png_to_file(
            &cover_path,
            &payload_path,
            &stego_path,
            b"disk-pass",
            &fast_hide_opts(EmbeddingMode::PngV1Lsb),
        )
        .unwrap();

        assert!(matches!(
            extract_png_to_dir(&stego_path, &out_dir, b"bad-pass", &fast_extract_opts()),
            Err(RibbonError::AuthenticationFailed)
        ));
        assert!(!out_dir.exists());

        let (written_path, extracted) =
            extract_png_to_dir(&stego_path, &out_dir, b"disk-pass", &fast_extract_opts()).unwrap();
        assert_eq!(written_path, out_dir.join("艦上LOYALTY.txt"));
        assert_eq!(std::fs::read(&written_path).unwrap(), secret);
        assert_eq!(&*extracted.data, secret);
    }

    #[test]
    fn rejects_insufficient_capacity_cover() {
        let tiny_cover = make_synthetic_png(20, 20, ColorType::Rgb, BitDepth::Eight, false);
        let res = hide_png_in_memory(
            &tiny_cover,
            b"abc",
            "a.txt",
            b"pw",
            &fast_hide_opts(EmbeddingMode::PngV1Lsb),
        );
        assert!(matches!(res, Err(RibbonError::InsufficientCapacity { .. })));
    }
}
