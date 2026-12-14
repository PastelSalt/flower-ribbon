//! End-to-end PNG v1 encode/decode pipeline with atomic NTFS disk writes.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;
use zeroize::Zeroizing;

use crate::FORMAT_VERSION;
use crate::carrier::png::{
    PngImage, capacity_of_image, decode_validated_png, embed_bytes_pm1,
    encode_and_optimize_png, extract_bytes_lsb, partition_bootstrap_and_remaining,
};
use crate::carrier::{EmbedStats, HEADER_OVERHEAD_BITS, StealthBudgetTier};
use crate::codec::{
    CompressionId, DEFAULT_MAX_DECOMPRESSED_BYTES, DEFAULT_ZSTD_LEVEL, compress_adaptive,
    decompress_bounded,
};
use crate::crypto::aead::{
    AEAD_TAG_LEN, CipherSuite, CipherSuiteId, MANIFEST_CIPHERTEXT_LEN, MANIFEST_PLAINTEXT_LEN,
    XCHACHA20_NONCE_LEN, XChaCha20Suite, decrypt_manifest, encrypt_manifest, suite_for_id,
};
use crate::crypto::kdf::{
    KdfParams, derive_manifest_key, derive_root_key_with_params, derive_scatter_key, random_array,
    random_locked_key,
};
use crate::crypto::mem::LockedKey;
use crate::crypto::scatter::CoordinateShuffler;
use crate::error::{Result, RibbonError};
use crate::format::sanitize::sanitize_filename;
use crate::format::{
    BOOTSTRAP_LEN, BootstrapBlock, CarrierTypeId, EmbeddingMode, Manifest, manifest_aad,
    payload_aad,
};

const MANIFEST_BITS: usize = MANIFEST_CIPHERTEXT_LEN * 8;

/// Configuration options for hiding a payload into a PNG carrier.
#[derive(Debug, Clone, Copy)]
pub struct HideOptions {
    /// Zstandard compression effort (`0..=19`, default `9`).
    pub compression_level: i32,
    /// `oxipng` lossless filter/DEFLATE optimization preset (`0..=6`, default `2`).
    pub oxipng_preset: u8,
    pub(crate) kdf_params: KdfParams,
}

impl Default for HideOptions {
    fn default() -> Self {
        Self {
            compression_level: DEFAULT_ZSTD_LEVEL,
            oxipng_preset: 2,
            kdf_params: KdfParams::production(),
        }
    }
}

/// Configuration options for extracting a payload from a stego PNG.
#[derive(Debug, Clone, Copy)]
pub struct ExtractOptions {
    /// Maximum allowed decompressed payload size in bytes (default `256 MiB`).
    pub max_decompressed_bytes: u64,
    pub(crate) kdf_params: KdfParams,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            max_decompressed_bytes: DEFAULT_MAX_DECOMPRESSED_BYTES,
            kdf_params: KdfParams::production(),
        }
    }
}

/// Output produced by [`hide_png_in_memory`] / [`hide_png_to_file`].
#[derive(Debug, Clone)]
pub struct HideOutput {
    /// Finalized, pixel-verified stego PNG bytes.
    pub stego_png: Vec<u8>,
    /// Embedding statistics (modified channels, `bpp`, stealth tier, sizes).
    pub stats: EmbedStats,
    /// Compression algorithm selected by the exact-size rule.
    pub compression: CompressionId,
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
}

/// Embeds `payload` (labeled `filename`) into `cover_png` in memory.
pub fn hide_png_in_memory(
    cover_png: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    options: &HideOptions,
) -> Result<HideOutput> {
    let mut img: PngImage = decode_validated_png(cover_png)?;
    let (compression, compressed_payload) = compress_adaptive(payload, options.compression_level)?;

    let suite = XChaCha20Suite;
    let payload_cipher_len = compressed_payload
        .len()
        .checked_add(suite.tag_overhead())
        .ok_or_else(|| RibbonError::InvalidInput("payload size overflow".into()))?
        as u64;

    let cap = capacity_of_image(&img);
    let (bpp, budget_tier) = cap.evaluate_png_budget(payload_cipher_len);
    if budget_tier == StealthBudgetTier::OverCapacity {
        let required_bits = HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_len.saturating_mul(8));
        return Err(RibbonError::InsufficientCapacity {
            required_bits,
            available_bits: cap.eligible_bits,
        });
    }

    let salt: [u8; 16] = random_array()?;
    let manifest_nonce: [u8; 24] = random_array()?;
    let boot = BootstrapBlock {
        salt,
        manifest_nonce,
    };

    let master_key: LockedKey<32> = random_locked_key()?;
    let nonce_outer_24: [u8; XCHACHA20_NONCE_LEN] = random_array()?;
    let mut payload_nonce_outer = [0u8; 32];
    payload_nonce_outer[..XCHACHA20_NONCE_LEN].copy_from_slice(&nonce_outer_24);

    let root_key = derive_root_key_with_params(password, &salt, options.kdf_params)?;
    let k_scatter = derive_scatter_key(&root_key);
    let k_manifest = derive_manifest_key(&root_key);

    let manifest = Manifest {
        format_version: FORMAT_VERSION,
        cipher_suite: CipherSuiteId::XChaCha20Poly1305,
        compression,
        payload_cipher_len,
        payload_raw_len: payload.len() as u64,
        payload_nonce_outer,
        payload_nonce_inner: [0u8; 32],
        payload_master_key: *master_key.as_bytes(),
        filename: filename.to_owned(),
        embedding_mode: EmbeddingMode::PngV1Lsb,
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
        &[0u8; 32],
        &compressed_payload,
        &p_aad,
    )?;
    if payload_ciphertext.len() as u64 != payload_cipher_len {
        return Err(RibbonError::Crypto("ciphertext length mismatch".into()));
    }

    let (boot_coords, mut remaining_coords) = partition_bootstrap_and_remaining(&img)?;
    let mut shuffler = CoordinateShuffler::new(k_scatter.as_bytes());
    let manifest_coords = shuffler.take_n(&mut remaining_coords, MANIFEST_BITS);
    let payload_bits = usize::try_from(payload_cipher_len)
        .ok()
        .and_then(|b| b.checked_mul(8))
        .ok_or_else(|| RibbonError::InvalidInput("payload bit count overflow".into()))?;
    let payload_coords = shuffler.take_n(&mut remaining_coords, payload_bits);

    let mut modified_channels = 0u64;
    modified_channels += embed_bytes_pm1(&mut img.pixels, &boot_coords, &boot.to_bytes())?;
    modified_channels += embed_bytes_pm1(&mut img.pixels, &manifest_coords, &sealed_manifest)?;
    modified_channels += embed_bytes_pm1(&mut img.pixels, &payload_coords, &payload_ciphertext)?;

    let (stego_png, pre_oxipng_bytes) = encode_and_optimize_png(&img, options.oxipng_preset)?;
    let post_oxipng_bytes = stego_png.len();
    let total_bits_embedded = HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_len * 8);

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
        stats,
        compression,
        payload_cipher_len,
    })
}

/// Extracts and authenticates a payload from `stego_png` in memory.
pub fn extract_png_from_memory(
    stego_png: &[u8],
    password: &[u8],
    options: &ExtractOptions,
) -> Result<ExtractedPayload> {
    let img = decode_validated_png(stego_png)?;
    let (boot_coords, mut remaining_coords) =
        partition_bootstrap_and_remaining(&img).map_err(|err| match err {
            RibbonError::InsufficientCapacity { .. } => RibbonError::AuthenticationFailed,
            other => other,
        })?;

    let boot_raw = extract_bytes_lsb(&img.pixels, &boot_coords, BOOTSTRAP_LEN)?;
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
        extract_bytes_lsb(&img.pixels, &manifest_coords, MANIFEST_CIPHERTEXT_LEN)?;
    let sealed_manifest: [u8; MANIFEST_CIPHERTEXT_LEN] = sealed_manifest_vec
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;

    let m_aad = manifest_aad(&boot.salt, CarrierTypeId::Png);
    let manifest_pt =
        decrypt_manifest(&k_manifest, &boot.manifest_nonce, &sealed_manifest, &m_aad)?;
    let manifest = Manifest::from_bytes(&manifest_pt)?;

    if manifest.embedding_mode != EmbeddingMode::PngV1Lsb {
        return Err(RibbonError::UnsupportedCarrier(format!(
            "embedding mode {:?} is not supported in this decoder version",
            manifest.embedding_mode
        )));
    }

    let suite = suite_for_id(manifest.cipher_suite)?;
    if manifest.payload_cipher_len < suite.tag_overhead() as u64 {
        return Err(RibbonError::AuthenticationFailed);
    }

    // Defensive capacity check prior to allocating Region 3 ciphertext buffer.
    let cipher_bits = usize::try_from(manifest.payload_cipher_len)
        .ok()
        .and_then(|b| b.checked_mul(8))
        .ok_or(RibbonError::AuthenticationFailed)?;
    let available_remaining = remaining_coords.len().saturating_sub(shuffler.cursor());
    if cipher_bits > available_remaining {
        return Err(RibbonError::AuthenticationFailed);
    }

    let payload_coords = shuffler.take_n(&mut remaining_coords, cipher_bits);
    let payload_ct = extract_bytes_lsb(
        &img.pixels,
        &payload_coords,
        manifest.payload_cipher_len as usize,
    )?;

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

    let raw_data = decompress_bounded(
        &compressed_pt,
        manifest.compression,
        manifest.payload_raw_len,
        options.max_decompressed_bytes,
    )?;

    let raw_filename = manifest.filename.clone();
    let sanitized_filename = sanitize_filename(&raw_filename);

    Ok(ExtractedPayload {
        raw_filename,
        sanitized_filename,
        data: raw_data,
        compression: manifest.compression,
        embedding_mode: manifest.embedding_mode,
    })
}

/// Reads `cover_path` and `payload_path`, embeds into PNG, and writes `output_path` atomically.
pub fn hide_png_to_file(
    cover_path: &Path,
    payload_path: &Path,
    output_path: &Path,
    password: &[u8],
    options: &HideOptions,
) -> Result<HideOutput> {
    let cover_bytes = fs::read(cover_path)?;
    let payload_bytes = Zeroizing::new(fs::read(payload_path)?);
    let filename = payload_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| RibbonError::InvalidInput("payload filename must be valid UTF-8".into()))?;

    let out = hide_png_in_memory(&cover_bytes, &payload_bytes, filename, password, options)?;
    write_atomic(output_path, &out.stego_png)?;
    Ok(out)
}

/// Extracts and authenticates `stego_path`, writing the sanitized file atomically into `output_dir`.
///
/// Guarantees zero files are created if authentication, decompression, or validation fails.
pub fn extract_png_to_dir(
    stego_path: &Path,
    output_dir: &Path,
    password: &[u8],
    options: &ExtractOptions,
) -> Result<(PathBuf, ExtractedPayload)> {
    let stego_bytes = fs::read(stego_path)?;
    let extracted = extract_png_from_memory(&stego_bytes, password, options)?;
    fs::create_dir_all(output_dir)?;
    let dest_path = output_dir.join(&extracted.sanitized_filename);
    write_atomic(&dest_path, &extracted.data)?;
    Ok((dest_path, extracted))
}

fn write_atomic(dest_path: &Path, bytes: &[u8]) -> Result<()> {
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
    tmp.persist(dest_path)
        .map_err(|err| RibbonError::Io(err.error))?;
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

    fn fast_hide_opts() -> HideOptions {
        HideOptions {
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
    fn roundtrip_rgb_and_rgba_png_with_blake3_verification() {
        let payload = b"Flower Ribbon test payload! ".repeat(40);
        let expected_hash = blake3::hash(&payload);

        for color_type in [ColorType::Rgb, ColorType::Rgba] {
            let cover = make_synthetic_png(120, 120, color_type, BitDepth::Eight, false);
            let hidden = hide_png_in_memory(
                &cover,
                &payload,
                "艦上LOYALTY.txt",
                b"strong-passphrase",
                &fast_hide_opts(),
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

            // Wrong password fails uniformly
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
            &fast_hide_opts(),
        )
        .unwrap();

        // Wrong password must write zero files into out_dir
        assert!(matches!(
            extract_png_to_dir(&stego_path, &out_dir, b"bad-pass", &fast_extract_opts()),
            Err(RibbonError::AuthenticationFailed)
        ));
        assert!(!out_dir.exists());

        // Correct password writes sanitized file
        let (written_path, extracted) =
            extract_png_to_dir(&stego_path, &out_dir, b"disk-pass", &fast_extract_opts()).unwrap();
        assert_eq!(written_path, out_dir.join("艦上LOYALTY.txt"));
        assert_eq!(std::fs::read(&written_path).unwrap(), secret);
        assert_eq!(&*extracted.data, secret);
    }

    #[test]
    fn rejects_insufficient_capacity_cover() {
        let tiny_cover = make_synthetic_png(20, 20, ColorType::Rgb, BitDepth::Eight, false);
        // 20*20*3 = 1200 bits < 2496 header bits
        let res = hide_png_in_memory(
            &tiny_cover,
            b"abc",
            "a.txt",
            b"pw",
            &fast_hide_opts(),
        );
        assert!(matches!(res, Err(RibbonError::InsufficientCapacity { .. })));
    }
}
