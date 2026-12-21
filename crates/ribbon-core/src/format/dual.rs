//! Opt-in Dual-Password Decoy Vault ("Dual-Ribbon") orchestration (`Alpha 3`).
//!
//! Packs two independent, cryptographically isolated vaults inside one 8-bit PNG:
//! - Vault A (outer decoy) uses `±1 LSB` over `K_scatter(RootKey_A)`.
//! - Vault B (inner hidden) derives domain-separated keys from `RootKey_B` + shared
//!   Region 1 bootstrap metadata (`zero` extra Argon2id cost on unlock) and embeds via
//!   wet-paper STC (`h = 7`, `h = 10`, or ternary `±1`) treating `Used_A` as wet (`∞`).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use zeroize::{Zeroize, Zeroizing};

use crate::FORMAT_VERSION;
use crate::carrier::png::{
    PngImage, capacity_of_image, decode_validated_png, embed_bytes_hill_stc_wet_u32,
    embed_bytes_pm1_u32, embed_bytes_stc_h7_wet_u32, encode_and_optimize_png,
    extract_bytes_stc_ternary_u32, partition_bootstrap_and_remaining_u32,
};
use crate::carrier::stc::{bits_to_bytes_lsb, stc_extract_h10, stc_extract_h7};
use crate::carrier::{EmbedStats, HEADER_OVERHEAD_BITS, StealthBudgetTier};
use crate::codec::{CompressionId, compress_adaptive, decompress_bounded};
use crate::crypto::aead::{
    AEAD_TAG_LEN, CipherSuiteId, MANIFEST_CIPHERTEXT_LEN, MANIFEST_PLAINTEXT_LEN,
    decrypt_manifest, encrypt_manifest, generate_payload_nonces, suite_for_id,
};
use crate::crypto::kdf::{
    HiddenKeys, derive_hidden_keys, derive_manifest_key, derive_root_key_with_params,
    derive_scatter_key, random_array, random_locked_key,
};
use crate::crypto::mem::LockedKey;
use crate::crypto::scatter::CoordinateShuffler;
use crate::error::{Result, RibbonError};
use crate::format::sanitize::sanitize_filename;
use crate::format::vault::{RibbonVault, VaultEntry};
use crate::format::{
    BootstrapBlock, CarrierTypeId, EmbeddingMode, MAX_FILENAME_LEN, Manifest,
    PayloadKind, manifest_aad, payload_aad,
};
use crate::pipeline::{
    ExtractOptions, ExtractedPayload, HideOptions, resolve_hide_suite, write_bytes_atomic,
};

const MANIFEST_BITS: usize = MANIFEST_CIPHERTEXT_LEN * 8;

/// Deterministic Region 2B (`Manifest B`) wet-paper STC prefix slice size over shuffled `non_boot` slots.
#[must_use]
pub fn manifest_b_prefix_len(non_boot_len: usize) -> usize {
    (non_boot_len / 4).clamp(8_704, 32_768).min(non_boot_len)
}

/// Output produced by dual-vault (`Dual-Ribbon`) PNG encoding.
#[derive(Debug, Clone)]
pub struct DualHideOutput {
    pub stego_png: Vec<u8>,
    pub decoy_stats: EmbedStats,
    pub hidden_stats: EmbedStats,
    pub combined_bpp: f64,
    pub combined_tier: StealthBudgetTier,
    pub hidden_mode: EmbeddingMode,
    pub decoy_cipher_len: u64,
    pub hidden_cipher_len: u64,
}

fn serialize_vault_payload(vault: &RibbonVault) -> Result<(PayloadKind, String, Zeroizing<Vec<u8>>)> {
    if vault.entries.is_empty() {
        return Err(RibbonError::InvalidInput(
            "at least one payload file is required".into(),
        ));
    }
    if vault.entries.len() == 1
        && vault.entries[0].mtime_unix == 0
        && vault.entries[0].raw_name.len() <= MAX_FILENAME_LEN
    {
        let e = &vault.entries[0];
        return Ok((
            PayloadKind::SingleFile,
            e.raw_name.clone(),
            e.data.clone(),
        ));
    }
    let bytes = vault.to_bytes()?;
    Ok((PayloadKind::VaultBundle, "vault.rvlt".to_owned(), bytes))
}

struct PreparedVault {
    manifest: Manifest,
    compressed: Zeroizing<Vec<u8>>,
    ciphertext: Vec<u8>,
    compression: CompressionId,
    suite_id: CipherSuiteId,
    cipher_len: u64,
}

fn prepare_vault(
    vault: &RibbonVault,
    mode: EmbeddingMode,
    options: &HideOptions,
) -> Result<PreparedVault> {
    let suite = resolve_hide_suite(options)?;
    let (kind, filename, raw_payload) = serialize_vault_payload(vault)?;
    let (compression, compressed) = compress_adaptive(&raw_payload, options.compression_level)?;
    let cipher_len = compressed
        .len()
        .checked_add(suite.tag_overhead())
        .ok_or_else(|| RibbonError::InvalidInput("payload size overflow".into()))?
        as u64;

    let master_key: LockedKey<32> = random_locked_key()?;
    let (payload_nonce_outer, payload_nonce_inner) = generate_payload_nonces(suite.id())?;
    let manifest = Manifest {
        format_version: FORMAT_VERSION,
        cipher_suite: suite.id(),
        compression,
        payload_cipher_len: cipher_len,
        payload_raw_len: raw_payload.len() as u64,
        payload_nonce_outer,
        payload_nonce_inner,
        payload_master_key: *master_key.as_bytes(),
        filename,
        embedding_mode: mode,
        payload_kind: kind,
    };

    Ok(PreparedVault {
        manifest,
        compressed,
        ciphertext: Vec::new(),
        compression,
        suite_id: suite.id(),
        cipher_len,
    })
}

fn seal_prepared_vault(
    prep: &mut PreparedVault,
    salt: &[u8; 16],
    manifest_key: &LockedKey<32>,
    manifest_nonce: &[u8; 24],
    _options: &HideOptions,
) -> Result<[u8; MANIFEST_CIPHERTEXT_LEN]> {
    // Must be the suite chosen in `prepare_vault` (its nonces were generated for it). Re-rolling
    // the random cascade suite here made most experimental dual hides fail (audit CF-01).
    let suite = suite_for_id(prep.suite_id)?;
    let manifest_pt = prep.manifest.to_bytes()?;
    let m_aad = manifest_aad(salt, CarrierTypeId::Png);
    let sealed_manifest = encrypt_manifest(manifest_key, manifest_nonce, &manifest_pt, &m_aad)?;
    let manifest_tag: [u8; AEAD_TAG_LEN] = sealed_manifest[MANIFEST_PLAINTEXT_LEN..]
        .try_into()
        .map_err(|_| RibbonError::Crypto("invalid manifest tag slice".into()))?;
    let p_aad = payload_aad(&manifest_tag, FORMAT_VERSION);
    let master_key = LockedKey::from_bytes(prep.manifest.payload_master_key);
    prep.ciphertext = suite.encrypt(
        &master_key,
        &prep.manifest.payload_nonce_outer,
        &prep.manifest.payload_nonce_inner,
        &prep.compressed,
        &p_aad,
    )?;
    prep.compressed.zeroize();
    if prep.ciphertext.len() as u64 != prep.cipher_len {
        return Err(RibbonError::Crypto("ciphertext length mismatch".into()));
    }
    Ok(sealed_manifest)
}

/// Packs two cryptographically independent vaults (`decoy_vault` under `decoy_password`,
/// `hidden_vault` under `hidden_password`) into one 8-bit RGB/RGBA PNG in memory.
pub fn hide_dual_png_in_memory(
    cover_png: &[u8],
    decoy_vault: &RibbonVault,
    decoy_password: &[u8],
    hidden_vault: &RibbonVault,
    hidden_password: &[u8],
    options: &HideOptions,
) -> Result<DualHideOutput> {
    if decoy_password.is_empty() || hidden_password.is_empty() {
        return Err(RibbonError::InvalidInput(
            "both decoy and hidden passphrases must be non-empty".into(),
        ));
    }
    if decoy_password == hidden_password {
        return Err(RibbonError::InvalidInput(
            "decoy and hidden passphrases must be distinct".into(),
        ));
    }

    let hidden_mode = match options.embedding_mode {
        EmbeddingMode::PngV1Lsb | EmbeddingMode::PngV2HillStc7 => EmbeddingMode::PngV2HillStc7,
        EmbeddingMode::PngV3HillStc10 => EmbeddingMode::PngV3HillStc10,
        EmbeddingMode::PngV4TernaryStc => EmbeddingMode::PngV4TernaryStc,
        EmbeddingMode::JpegUerdStc7 | EmbeddingMode::AppendedTail => {
            return Err(RibbonError::UnsupportedCarrier(
                "Dual-Ribbon decoy vaults require pixel-bounded 8-bit PNG modes (overflow is not permitted)"
                    .into(),
            ));
        }
    };

    let mut img: PngImage = decode_validated_png(cover_png)?;
    crate::carrier::check_stc_budget(img.width, img.height)?;
    let cap = capacity_of_image(&img);

    let mut decoy_prep = prepare_vault(decoy_vault, EmbeddingMode::PngV1Lsb, options)?;
    let mut hidden_prep = prepare_vault(hidden_vault, hidden_mode, options)?;

    let (boot_coords, non_boot_coords) = partition_bootstrap_and_remaining_u32(&img)?;
    let non_boot_len = non_boot_coords.len();
    let prefix_len = manifest_b_prefix_len(non_boot_len);

    let decoy_bits = usize::try_from(decoy_prep.cipher_len)
        .ok()
        .and_then(|b| b.checked_mul(8))
        .ok_or_else(|| RibbonError::InvalidInput("decoy size overflow".into()))?;
    let hidden_bits = usize::try_from(hidden_prep.cipher_len)
        .ok()
        .and_then(|b| b.checked_mul(8))
        .ok_or_else(|| RibbonError::InvalidInput("hidden size overflow".into()))?;

    let total_required_bits = (HEADER_OVERHEAD_BITS as usize)
        .saturating_add(MANIFEST_BITS)
        .saturating_add(decoy_bits)
        .saturating_add(hidden_bits);

    if MANIFEST_BITS + decoy_bits > non_boot_len
        || MANIFEST_BITS > prefix_len
        || hidden_bits > non_boot_len.saturating_sub(prefix_len)
        || total_required_bits as u64 > cap.eligible_bits
    {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: total_required_bits as u64,
            available_bits: cap.eligible_bits,
        });
    }

    let salt: [u8; 16] = random_array()?;
    let manifest_nonce_a: [u8; 24] = random_array()?;
    let boot = BootstrapBlock {
        salt,
        manifest_nonce: manifest_nonce_a,
    };

    let root_a = derive_root_key_with_params(decoy_password, &salt, options.kdf_params)?;
    let k_scatter_a = derive_scatter_key(&root_a);
    let k_manifest_a = derive_manifest_key(&root_a);

    let root_b = derive_root_key_with_params(hidden_password, &salt, options.kdf_params)?;
    let hidden_keys: HiddenKeys = derive_hidden_keys(&root_b, &salt, &manifest_nonce_a);

    let sealed_manifest_a = seal_prepared_vault(
        &mut decoy_prep,
        &salt,
        &k_manifest_a,
        &manifest_nonce_a,
        options,
    )?;
    let sealed_manifest_b = seal_prepared_vault(
        &mut hidden_prep,
        &salt,
        &hidden_keys.manifest_key,
        &hidden_keys.manifest_nonce,
        options,
    )?;

    // 1. Write shared Region 1 bootstrap block.
    let mut wet_mask = vec![false; img.pixels.len()];
    let mut mod_a = embed_bytes_pm1_u32(&mut img.pixels, &boot_coords, &boot.to_bytes())?;
    for &c in &boot_coords {
        wet_mask[c as usize] = true;
    }

    // 2. Embed Vault A (Outer Decoy) via ±1 LSB and mark Used_A coordinates wet.
    let mut rem_a = non_boot_coords.clone();
    let mut shuffler_a = CoordinateShuffler::new(k_scatter_a.as_bytes());
    let manifest_a_coords = shuffler_a.take_n(&mut rem_a, MANIFEST_BITS);
    mod_a += embed_bytes_pm1_u32(&mut img.pixels, &manifest_a_coords, &sealed_manifest_a)?;
    for &c in &manifest_a_coords {
        wet_mask[c as usize] = true;
    }

    let payload_a_coords = shuffler_a.take_n(&mut rem_a, decoy_bits);
    mod_a += embed_bytes_pm1_u32(&mut img.pixels, &payload_a_coords, &decoy_prep.ciphertext)?;
    for &c in &payload_a_coords {
        wet_mask[c as usize] = true;
    }

    // 3. Embed Vault B (Inner Hidden) via wet-paper STC leaving Used_A untouched.
    let mut rem_b = non_boot_coords;
    let mut shuffler_b = CoordinateShuffler::new(hidden_keys.scatter_key.as_bytes());
    let prefix_coords = shuffler_b.take_n(&mut rem_b, prefix_len);
    let mut mod_b =
        embed_bytes_stc_h7_wet_u32(&mut img, &prefix_coords, &wet_mask, &sealed_manifest_b)?;
    for &c in &prefix_coords {
        wet_mask[c as usize] = true;
    }

    let rest_b_len = rem_b.len().saturating_sub(shuffler_b.cursor());
    let payload_b_coords = shuffler_b.take_n(&mut rem_b, rest_b_len);
    mod_b += embed_bytes_hill_stc_wet_u32(
        &mut img,
        &payload_b_coords,
        &wet_mask,
        &hidden_prep.ciphertext,
        hidden_mode,
    )?;

    let (mut stego_png, pre_oxipng_bytes) = encode_and_optimize_png(&img, options.oxipng_preset)?;
    if !options.strip_metadata {
        stego_png = crate::carrier::png::copy_colour_chunks(cover_png, stego_png);
    }
    let post_oxipng_bytes = stego_png.len();
    let total_cipher_bytes = MANIFEST_CIPHERTEXT_LEN as u64 + decoy_prep.cipher_len + hidden_prep.cipher_len;
    let (combined_bpp, combined_tier) = cap.evaluate_png_budget(total_cipher_bytes);

    let (decoy_bpp, decoy_tier) = cap.evaluate_png_budget(decoy_prep.cipher_len);
    let (hidden_bpp, hidden_tier) = cap.evaluate_png_budget(hidden_prep.cipher_len);

    let decoy_stats = EmbedStats {
        width: img.width,
        height: img.height,
        eligible_pixels: cap.eligible_units,
        eligible_channels: cap.eligible_bits,
        total_bits_embedded: HEADER_OVERHEAD_BITS + decoy_bits as u64,
        modified_channels: mod_a,
        bpp: decoy_bpp,
        budget_tier: decoy_tier,
        pre_oxipng_bytes,
        post_oxipng_bytes,
    };
    let hidden_stats = EmbedStats {
        width: img.width,
        height: img.height,
        eligible_pixels: cap.eligible_units,
        eligible_channels: cap.eligible_bits,
        total_bits_embedded: (MANIFEST_BITS + hidden_bits) as u64,
        modified_channels: mod_b,
        bpp: hidden_bpp,
        budget_tier: hidden_tier,
        pre_oxipng_bytes,
        post_oxipng_bytes,
    };

    let _ = (decoy_prep.compression, decoy_prep.suite_id, hidden_prep.compression, hidden_prep.suite_id);

    Ok(DualHideOutput {
        stego_png,
        decoy_stats,
        hidden_stats,
        combined_bpp,
        combined_tier,
        hidden_mode,
        decoy_cipher_len: decoy_prep.cipher_len,
        hidden_cipher_len: hidden_prep.cipher_len,
    })
}

/// Reads `cover_path`, packs both `decoy_paths` and `hidden_paths` in a Dual-Ribbon PNG, and writes atomically.
#[allow(clippy::too_many_arguments)]
pub fn hide_dual_vault_to_file(
    cover_path: &Path,
    decoy_paths: &[PathBuf],
    decoy_password: &[u8],
    hidden_paths: &[PathBuf],
    hidden_password: &[u8],
    output_path: &Path,
    strip_timestamps: bool,
    options: &HideOptions,
) -> Result<DualHideOutput> {
    let read_entries = |paths: &[PathBuf]| -> Result<RibbonVault> {
        if paths.is_empty() {
            return Err(RibbonError::InvalidInput(
                "at least one file is required in each vault".into(),
            ));
        }
        let mut entries = Vec::with_capacity(paths.len());
        for p in paths {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| RibbonError::InvalidInput("payload filename must be valid UTF-8".into()))?;
            let data = fs::read(p)?;
            let mtime = if strip_timestamps {
                0
            } else {
                fs::metadata(p)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            };
            entries.push(VaultEntry::from_bytes(name, data, mtime)?);
        }
        let mut v = RibbonVault { entries };
        v.normalize_names();
        Ok(v)
    };

    crate::pipeline::ensure_output_is_not_cover(cover_path, output_path)?;
    let cover_bytes = fs::read(cover_path)?;
    let decoy_vault = read_entries(decoy_paths)?;
    let hidden_vault = read_entries(hidden_paths)?;
    let out = hide_dual_png_in_memory(
        &cover_bytes,
        &decoy_vault,
        decoy_password,
        &hidden_vault,
        hidden_password,
        options,
    )?;
    write_bytes_atomic(output_path, &out.stego_png, options.overwrite)?;
    Ok(out)
}

/// Attempts blind fallback extraction of Dual-Ribbon Vault B using the already-derived `root_key`.
pub(crate) fn try_extract_hidden_png(
    img: &PngImage,
    boot: &BootstrapBlock,
    remaining_coords: &mut [u32],
    root_key: &LockedKey<32>,
    options: &ExtractOptions,
) -> Result<ExtractedPayload> {
    let hidden_keys = derive_hidden_keys(root_key, &boot.salt, &boot.manifest_nonce);
    let non_boot_len = remaining_coords.len();
    let prefix_len = manifest_b_prefix_len(non_boot_len);
    if prefix_len < MANIFEST_BITS {
        return Err(RibbonError::AuthenticationFailed);
    }

    let mut shuffler = CoordinateShuffler::new(hidden_keys.scatter_key.as_bytes());
    let prefix_coords = shuffler.take_n(remaining_coords, prefix_len);
    let prefix_stego_bits: Vec<u8> = prefix_coords.iter().map(|&c| img.pixels[c as usize] & 1).collect();
    let sealed_manifest_vec = bits_to_bytes_lsb(&stc_extract_h7(&prefix_stego_bits, MANIFEST_BITS));
    let sealed_manifest: [u8; MANIFEST_CIPHERTEXT_LEN] = sealed_manifest_vec
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;

    let m_aad = manifest_aad(&boot.salt, CarrierTypeId::Png);
    let manifest_pt = decrypt_manifest(
        &hidden_keys.manifest_key,
        &hidden_keys.manifest_nonce,
        &sealed_manifest,
        &m_aad,
    )?;
    let manifest = Manifest::from_bytes(&manifest_pt)?;

    if !matches!(
        manifest.embedding_mode,
        EmbeddingMode::PngV2HillStc7
            | EmbeddingMode::PngV3HillStc10
            | EmbeddingMode::PngV4TernaryStc
    ) {
        return Err(RibbonError::AuthenticationFailed);
    }

    let suite = suite_for_id(manifest.cipher_suite)?;
    if manifest.payload_cipher_len < suite.tag_overhead() as u64 {
        return Err(RibbonError::AuthenticationFailed);
    }

    let cipher_bits = usize::try_from(manifest.payload_cipher_len)
        .ok()
        .and_then(|b| b.checked_mul(8))
        .ok_or(RibbonError::AuthenticationFailed)?;
    let available = remaining_coords.len().saturating_sub(shuffler.cursor());
    if cipher_bits > available {
        return Err(RibbonError::AuthenticationFailed);
    }

    let stc_coords = shuffler.take_n(remaining_coords, available);
    let payload_ct = match manifest.embedding_mode {
        EmbeddingMode::PngV2HillStc7 => {
            let stego_bits: Vec<u8> = stc_coords.iter().map(|&c| img.pixels[c as usize] & 1).collect();
            bits_to_bytes_lsb(&stc_extract_h7(&stego_bits, cipher_bits))
        }
        EmbeddingMode::PngV3HillStc10 => {
            let stego_bits: Vec<u8> = stc_coords.iter().map(|&c| img.pixels[c as usize] & 1).collect();
            bits_to_bytes_lsb(&stc_extract_h10(&stego_bits, cipher_bits))
        }
        EmbeddingMode::PngV4TernaryStc => extract_bytes_stc_ternary_u32(
            &img.pixels,
            &stc_coords,
            manifest.payload_cipher_len as usize,
        )?,
        _ => return Err(RibbonError::AuthenticationFailed),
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
        cipher_suite: manifest.cipher_suite,
        payload_kind: manifest.payload_kind,
    })
}
