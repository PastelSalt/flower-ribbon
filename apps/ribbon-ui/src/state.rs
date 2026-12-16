//! Pure GUI state helpers: password strength meter, live Stealth Budget + Bloom state,
//! PNG thumbnail preview, amplified pixel-diff heatmap (`UX-7`), and zero-disk RAM preview.

use std::fs;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use ribbon_core::carrier::jpeg::jpeg_eoi_end_offset;
use ribbon_core::carrier::png::{PngImage, decode_validated_png, encode_and_optimize_png};
use ribbon_core::carrier::{CapacityInfo, HEADER_OVERHEAD_BITS, StealthBudgetTier};
use ribbon_core::codec::{compress_adaptive, is_sample_incompressible};
use ribbon_core::crypto::aead::{AEAD_TAG_LEN, CASCADE_TAG_OVERHEAD, MANIFEST_CIPHERTEXT_LEN};
use ribbon_core::crypto::kdf::fill_random;
use ribbon_core::format::dual::manifest_b_prefix_len;
use ribbon_core::format::vault::{RibbonVault, VaultEntry};
use ribbon_core::format::{BOOTSTRAP_LEN, CarrierTypeId, EmbeddingMode};
use ribbon_core::pipeline::{
    ExtractedVault, HideOptions, hide_vault_in_memory, inspect_carrier_capacity,
};
use slint::{Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use zeroize::Zeroizing;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::VaultFileItem;

/// Maximum UTF-8 byte length eligible for instant zero-disk in-memory text preview (`512 KiB`).
pub const MAX_RAM_TEXT_PREVIEW_BYTES: usize = 512 * 1024;

/// Longest edge (pixels) for Slint UI thumbnail/preview bitmaps (`P-2`).
pub const MAX_PREVIEW_EDGE: u32 = 640;

/// Entry queued for packing into a cover image (disk file or zero-disk Quick Note, `FUN-2`).
#[derive(Debug, Clone)]
pub enum PackSource {
    DiskFile(PathBuf),
    MemoryNote {
        name: String,
        content: Zeroizing<String>,
    },
}

impl PackSource {
    /// Human-readable file name shown in the pack queue.
    #[must_use]
    pub fn display_name(&self) -> String {
        match self {
            Self::DiskFile(p) => p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("(invalid UTF-8)")
                .to_owned(),
            Self::MemoryNote { name, .. } => name.clone(),
        }
    }

    /// Subtitle/location string shown beneath the queued item name.
    #[must_use]
    pub fn subtitle_or_path(&self) -> String {
        match self {
            Self::DiskFile(p) => p.display().to_string(),
            Self::MemoryNote { .. } => "In-RAM note (never written to disk)".to_owned(),
        }
    }

    /// Uncompressed byte length of this item.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        match self {
            Self::DiskFile(p) => fs::metadata(p).map(|m| m.len() as usize).unwrap_or(0),
            Self::MemoryNote { content, .. } => content.len(),
        }
    }

    /// Reads and packages this source into an in-RAM [`VaultEntry`].
    pub fn to_vault_entry(&self, strip_timestamps: bool) -> Result<VaultEntry, String> {
        match self {
            Self::DiskFile(p) => {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or_else(|| "payload filename must be valid UTF-8".to_owned())?;
                let data = fs::read(p)
                    .map_err(|e| format!("failed to read '{}': {e}", p.display()))?;
                let mtime = if strip_timestamps {
                    0
                } else {
                    fs::metadata(p)
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                };
                VaultEntry::from_bytes(name, data, mtime).map_err(|e| e.to_string())
            }
            Self::MemoryNote { name, content } => {
                let trimmed = name.trim();
                let safe_name = if trimmed.is_empty() {
                    "secret-note.txt"
                } else {
                    trimmed
                };
                let mtime = if strip_timestamps {
                    0
                } else {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                };
                VaultEntry::from_bytes(safe_name, content.as_bytes().to_vec(), mtime)
                    .map_err(|e| e.to_string())
            }
        }
    }
}

/// Result of computing live Hide capacity, Stealth Budget, and Bloom Gauge state (`UX-3`).
#[derive(Debug, Clone, PartialEq)]
pub struct BudgetPreview {
    /// UI tier code (`0=Idle, 1=Green, 2=Yellow, 3=Red, 4=OverCapacity`).
    pub tier_code: i32,
    /// Bar fill ratio (`0.0..=1.0`).
    pub fill_ratio: f32,
    /// Formatted density string (e.g., `"0.0326 bpp"` or `"0.0210 bpnzAC"`).
    pub bpp_text: String,
    /// Human-readable tier label.
    pub tier_label: &'static str,
    /// Signature Bloom Gauge state (`0=Idle, 1=Blooming, 2=Folded, 3=Wilted`).
    pub bloom_state: i32,
    /// Plain-English coaching tip for the Hide screen (`UX-3`).
    pub coaching_tip: String,
}

/// Unlocked in-memory vault held exclusively in RAM until locked or replaced.
pub struct UnlockedVaultState {
    pub stego_path: PathBuf,
    pub extracted: ExtractedVault,
    pub active_passphrase: Zeroizing<String>,
}

/// Zero-disk in-memory preview artifact built from an unlocked [`VaultEntry`].
pub enum RamPreviewContent {
    Text {
        title: String,
        body: Zeroizing<String>,
        truncated_note: Option<String>,
    },
    ImagePng {
        title: String,
        image: Image,
        dims: String,
    },
    BinaryInfo {
        title: String,
        summary: String,
    },
}

/// Formats byte counts concisely for pack queues and the Vault File Manager.
#[must_use]
pub fn format_bytes(len: usize) -> String {
    if len < 1024 {
        format!("{len} B")
    } else if len < 1024 * 1024 {
        format!("{:.1} KiB", len as f64 / 1024.0)
    } else {
        format!("{:.2} MiB", len as f64 / (1024.0 * 1024.0))
    }
}

/// Classifies a filename into a concise kind tag (`TEXT`, `IMG`, `CODE`, `BIN`) for custom file icons.
#[must_use]
pub fn file_kind_tag(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "IMG"
    } else if lower.ends_with(".json")
        || lower.ends_with(".rs")
        || lower.ends_with(".py")
        || lower.ends_with(".toml")
        || lower.ends_with(".xml")
        || lower.ends_with(".csv")
    {
        "CODE"
    } else if lower.ends_with(".txt") || lower.ends_with(".md") || lower.ends_with(".log") {
        "TEXT"
    } else {
        "BIN"
    }
}

/// Builds UI rows from unlocked vault entries for `VaultFileManager`.
#[must_use]
pub fn build_vault_rows(entries: &[VaultEntry]) -> Vec<VaultFileItem> {
    entries
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let hex = entry.blake3_hex();
            let mtime_text = if entry.mtime_unix == 0 {
                "scrubbed".to_owned()
            } else {
                format!("t={}", entry.mtime_unix)
            };
            VaultFileItem {
                index: idx as i32,
                name: entry.sanitized_name.clone().into(),
                size_text: format_bytes(entry.data.len()).into(),
                blake3_short: format!("{}..", &hex[..10]).into(),
                mtime_text: mtime_text.into(),
                kind_tag: file_kind_tag(&entry.sanitized_name).into(),
                checked: true,
            }
        })
        .collect()
}

/// Builds a zero-disk in-memory preview from an unlocked [`VaultEntry`] (`Opt-2`).
#[must_use]
pub fn build_ram_preview(entry: &VaultEntry) -> RamPreviewContent {
    let name = entry.sanitized_name.clone();
    if let Some((image, width, height)) = load_image_preview_and_dims(&entry.data) {
        return RamPreviewContent::ImagePng {
            title: name,
            image,
            dims: format!("{width}×{height} px • {}", format_bytes(entry.data.len())),
        };
    }

    let check_len = entry.data.len().min(MAX_RAM_TEXT_PREVIEW_BYTES);
    let truncated = entry.data.len() > MAX_RAM_TEXT_PREVIEW_BYTES;
    if let Ok(text) = std::str::from_utf8(&entry.data[..check_len])
        && !text.bytes().any(|b| b < 0x09 || (b > 0x0D && b < 0x20))
    {
        return RamPreviewContent::Text {
            title: name,
            body: Zeroizing::new(text.to_owned()),
            truncated_note: truncated.then(|| {
                format!(
                    "Showing first {} of {} in RAM (extract file for full view).",
                    format_bytes(check_len),
                    format_bytes(entry.data.len())
                )
            }),
        };
    }

    let hex = entry.blake3_hex();
    RamPreviewContent::BinaryInfo {
        title: name,
        summary: format!(
            "Binary file ({}) — zero temp files written.\nBLAKE3: {}\nClick Extract Selected to save atomically to disk.",
            format_bytes(entry.data.len()),
            hex.as_str()
        ),
    }
}

/// Estimates passphrase strength on a `0..=4` scale for the UI indicator.
/// Offline curated Word-Ribbon passphrase dictionary (128 memorable, distinct botanical/stationery words).
const WORD_RIBBON_WORDS: [&str; 128] = [
    "acacia", "almond", "amber", "anemone", "apricot", "ash", "aster", "azalea",
    "bamboo", "banyan", "barley", "basil", "begonia", "berry", "birch", "blossom",
    "borage", "boulder", "briar", "brook", "buttercup", "camellia", "candle", "canyon",
    "cardamom", "cedar", "chamomile", "cherry", "chestnut", "clover", "cobalt", "comfrey",
    "coral", "coriander", "cosmos", "cottage", "cotton", "cowslip", "crocus", "cypress",
    "dahlia", "daisy", "dandelion", "daphne", "dewdrop", "dove", "elder", "elm",
    "ember", "emerald", "fennel", "fern", "fig", "finch", "flax", "flora",
    "forest", "foxglove", "freesia", "gardenia", "garland", "gentian", "ginger", "gingko",
    "glade", "glacier", "hazel", "heather", "hemlock", "hibiscus", "hickory", "holly",
    "honey", "hyacinth", "indigo", "iris", "ivory", "ivy", "jasmine", "juniper",
    "kestrel", "lantern", "larch", "larkspur", "laurel", "lavender", "lemon", "lilac",
    "lily", "linden", "linen", "lotus", "lupine", "magnolia", "maple", "marigold",
    "meadow", "mint", "mist", "moss", "mulberry", "myrtle", "nectar", "nutmeg",
    "oak", "olive", "orchid", "orris", "pansy", "papyrus", "parchment", "peach",
    "pebble", "peony", "petal", "pine", "plum", "poppy", "primrose", "quill",
    "reed", "ribbon", "rose", "rosemary", "rowan", "saffron", "sage", "sakura",
];

/// Generates an offline memorable passphrase (`word1-word2-word3-word4-NN`) via OS CSPRNG (`UX-8`).
#[must_use]
pub fn generate_word_ribbon_passphrase() -> String {
    let mut entropy = [0u8; 6];
    fill_random(&mut entropy).expect("OS CSPRNG unavailable");
    let mut picked = [usize::MAX; 4];
    let mut words = Vec::with_capacity(4);
    for i in 0..4 {
        let mut idx = (entropy[i] as usize) & 0x7F;
        while picked[..i].contains(&idx) {
            idx = (idx + 17) & 0x7F;
        }
        picked[i] = idx;
        words.push(WORD_RIBBON_WORDS[idx]);
    }
    let suffix = (u16::from_le_bytes([entropy[4], entropy[5]]) % 90) + 10;
    format!("{}-{}-{}-{}-{suffix}", words[0], words[1], words[2], words[3])
}

#[must_use]
pub fn estimate_password_strength(pw: &str) -> (i32, &'static str) {
    if pw.is_empty() {
        return (0, "Enter passphrase");
    }
    let len = pw.chars().count();
    let has_lower = pw.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = pw.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = pw.chars().any(|c| c.is_ascii_digit());
    let has_symbol = pw.chars().any(|c| !c.is_ascii_alphanumeric());

    let classes = usize::from(has_lower)
        + usize::from(has_upper)
        + usize::from(has_digit)
        + usize::from(has_symbol);

    if len < 8 {
        (1, "Weak (< 8 chars)")
    } else if len < 12 || classes < 2 {
        (2, "Fair")
    } else if len < 16 || classes < 3 {
        (3, "Good")
    } else {
        (4, "Strong")
    }
}

fn read_one_byte<R: Read>(reader: &mut R) -> Result<Option<u8>, String> {
    let mut b = [0u8; 1];
    match reader.read(&mut b) {
        Ok(0) => Ok(None),
        Ok(_) => Ok(Some(b[0])),
        Err(e) => Err(format!("Failed to read image: {e}")),
    }
}

/// Streams only up to PNG `IEND` or Baseline JPEG `EOI` (`0xFF 0xD9`) for responsive previews,
/// avoiding reading 100+ MiB appended overflow ciphertexts into RAM on the UI thread (`A3.3-06`).
pub fn read_image_prefix_for_preview(path: &Path) -> Result<Vec<u8>, String> {
    const MAX_PREFIX_BYTES: usize = 64 * 1024 * 1024;
    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    let mut file = fs::File::open(path).map_err(|e| format!("Failed to read image: {e}"))?;
    let mut sig = [0u8; 8];
    let mut sig_len = 0usize;
    while sig_len < sig.len() {
        let n = file
            .read(&mut sig[sig_len..])
            .map_err(|e| format!("Failed to read image: {e}"))?;
        if n == 0 {
            break;
        }
        sig_len += n;
    }
    if sig_len < 8 {
        return Ok(sig[..sig_len].to_vec());
    }

    if sig == PNG_SIG {
        let mut out = Vec::from(PNG_SIG);
        let mut reader = BufReader::new(file);
        let mut hdr = [0u8; 8];
        while reader.read_exact(&mut hdr).is_ok() {
            let chunk_len = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize;
            let total_after = out
                .len()
                .checked_add(8)
                .and_then(|v| v.checked_add(chunk_len))
                .and_then(|v| v.checked_add(4))
                .ok_or_else(|| "PNG chunk size overflow".to_owned())?;
            if total_after > MAX_PREFIX_BYTES {
                return Err("PNG image data exceeds 64 MiB preview cap".to_owned());
            }
            out.extend_from_slice(&hdr);
            let data_start = out.len();
            out.resize(data_start + chunk_len + 4, 0);
            if reader.read_exact(&mut out[data_start..]).is_err() {
                return Ok(out);
            }
            if &hdr[4..8] == b"IEND" {
                return Ok(out);
            }
        }
        return Ok(out);
    }

    if sig[0] == 0xFF && sig[1] == 0xD8 {
        file.seek(SeekFrom::Start(2))
            .map_err(|e| format!("Failed to seek JPEG: {e}"))?;
        let mut reader = BufReader::new(file);
        let mut out = vec![0xFFu8, 0xD8u8];
        let mut pending_marker: Option<u8> = None;

        loop {
            let marker = if let Some(m) = pending_marker.take() {
                m
            } else {
                loop {
                    match read_one_byte(&mut reader)? {
                        Some(0xFF) => {
                            out.push(0xFF);
                            if out.len() > MAX_PREFIX_BYTES {
                                return Err("JPEG image data exceeds 64 MiB preview cap".into());
                            }
                            break;
                        }
                        Some(other) => {
                            out.push(other);
                            if out.len() > MAX_PREFIX_BYTES {
                                return Err("JPEG image data exceeds 64 MiB preview cap".into());
                            }
                        }
                        None => return Ok(out),
                    }
                }
                loop {
                    match read_one_byte(&mut reader)? {
                        Some(0xFF) => {
                            out.push(0xFF);
                            if out.len() > MAX_PREFIX_BYTES {
                                return Err("JPEG image data exceeds 64 MiB preview cap".into());
                            }
                        }
                        Some(m) => {
                            out.push(m);
                            if out.len() > MAX_PREFIX_BYTES {
                                return Err("JPEG image data exceeds 64 MiB preview cap".into());
                            }
                            break m;
                        }
                        None => return Ok(out),
                    }
                }
            };

            if marker == 0xD9 {
                return Ok(out);
            }
            if marker == 0x00 || marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
                continue;
            }
            let Some(hi) = read_one_byte(&mut reader)? else {
                return Ok(out);
            };
            let Some(lo) = read_one_byte(&mut reader)? else {
                return Ok(out);
            };
            out.push(hi);
            out.push(lo);
            let seg_len = usize::from(u16::from_be_bytes([hi, lo]));
            if seg_len < 2 {
                return Ok(out);
            }
            let body_len = seg_len - 2;
            if out.len().saturating_add(body_len) > MAX_PREFIX_BYTES {
                return Err("JPEG segment exceeds 64 MiB preview cap".into());
            }
            let start = out.len();
            out.resize(start + body_len, 0);
            if reader.read_exact(&mut out[start..]).is_err() {
                return Ok(out);
            }

            if marker == 0xDA {
                loop {
                    let Some(b) = read_one_byte(&mut reader)? else {
                        return Ok(out);
                    };
                    out.push(b);
                    if out.len() > MAX_PREFIX_BYTES {
                        return Err("JPEG scan exceeds 64 MiB preview cap".into());
                    }
                    if b != 0xFF {
                        continue;
                    }
                    let next_m = loop {
                        match read_one_byte(&mut reader)? {
                            Some(0xFF) => {
                                out.push(0xFF);
                                if out.len() > MAX_PREFIX_BYTES {
                                    return Err("JPEG scan exceeds 64 MiB preview cap".into());
                                }
                            }
                            Some(m) => {
                                out.push(m);
                                if out.len() > MAX_PREFIX_BYTES {
                                    return Err("JPEG scan exceeds 64 MiB preview cap".into());
                                }
                                break m;
                            }
                            None => return Ok(out),
                        }
                    };
                    if next_m == 0x00 || (0xD0..=0xD7).contains(&next_m) {
                        continue;
                    }
                    if next_m == 0xD9 {
                        return Ok(out);
                    }
                    pending_marker = Some(next_m);
                    break;
                }
            }
        }
    }

    let meta_len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if meta_len > 8 * 1024 * 1024 {
        return Err("Unsupported or oversized non-image file".to_owned());
    }
    let mut out = Vec::from(&sig[..sig_len]);
    file.read_to_end(&mut out)
        .map_err(|e| format!("Failed to read file: {e}"))?;
    Ok(out)
}

fn probe_sources_incompressible(sources: &[PackSource], compression_level: i32) -> bool {
    const PROBE_THRESHOLD_BYTES: u64 = 2 * 1024 * 1024;
    const PROBE_SAMPLE_BYTES: usize = 64 * 1024;
    let mut saw_large_disk = false;
    let mut sample = vec![0u8; PROBE_SAMPLE_BYTES];
    for src in sources {
        if let PackSource::DiskFile(p) = src {
            let Ok(meta) = fs::metadata(p) else {
                return false;
            };
            let len = meta.len();
            if len > PROBE_THRESHOLD_BYTES {
                saw_large_disk = true;
                let Ok(mut f) = fs::File::open(p) else {
                    return false;
                };
                let mid_offset = (len - PROBE_SAMPLE_BYTES as u64) / 2;
                if f.seek(SeekFrom::Start(mid_offset)).is_err()
                    || f.read_exact(&mut sample).is_err()
                    || !is_sample_incompressible(&sample, compression_level).unwrap_or(false)
                {
                    return false;
                }
            }
        }
    }
    saw_large_disk
}

fn compressed_sources_len(
    sources: &[PackSource],
    compression_level: i32,
    strip_timestamps: bool,
) -> Result<usize, String> {
    if sources.len() == 1 && strip_timestamps {
        let payload_bytes: Zeroizing<Vec<u8>> = match &sources[0] {
            PackSource::DiskFile(p) => Zeroizing::new(
                fs::read(p).map_err(|e| format!("failed to read payload: {e}"))?,
            ),
            PackSource::MemoryNote { content, .. } => {
                Zeroizing::new(content.as_bytes().to_vec())
            }
        };
        let (_, compressed) =
            compress_adaptive(&payload_bytes, compression_level).map_err(|e| e.to_string())?;
        Ok(compressed.len())
    } else {
        let mut entries = Vec::with_capacity(sources.len());
        for src in sources {
            entries.push(src.to_vault_entry(strip_timestamps)?);
        }
        let mut vault = RibbonVault { entries };
        vault.normalize_names();
        let vault_bytes = vault.to_bytes().map_err(|e| e.to_string())?;
        let (_, compressed) =
            compress_adaptive(&vault_bytes, compression_level).map_err(|e| e.to_string())?;
        Ok(compressed.len())
    }
}

/// Computes live Stealth Budget + Bloom Gauge preview from cached cover capacity (`P-1`, `FUN-1`, `FUN-2`).
pub fn compute_hide_budget_cached(
    cap: &CapacityInfo,
    sources: &[PackSource],
    compression_level: i32,
    strip_timestamps: bool,
    experimental_cascade: bool,
    simple_mode: bool,
    discreet_mode: bool,
) -> Result<BudgetPreview, String> {
    if sources.is_empty() {
        return Err(if discreet_mode {
            "Select at least one file or note".to_owned()
        } else {
            "Select at least one secret file or note".to_owned()
        });
    }
    let total_raw: u64 = sources.iter().map(|s| s.byte_len() as u64).sum();
    let tag_len = if experimental_cascade {
        CASCADE_TAG_OVERHEAD
    } else {
        AEAD_TAG_LEN
    };
    let raw_cipher_est = total_raw.saturating_add(tag_len as u64);
    // O(1) overflow fast-path: skip full read ONLY when 64 KiB midpoint probe confirms incompressibility.
    if total_raw > 2 * 1024 * 1024
        && raw_cipher_est > cap.max_payload_cipher_bytes.saturating_mul(4)
        && probe_sources_incompressible(sources, compression_level)
    {
        return Ok(build_budget_preview(
            cap,
            raw_cipher_est,
            false,
            simple_mode,
            discreet_mode,
        ));
    }

    let compressed_len = compressed_sources_len(sources, compression_level, strip_timestamps)?;
    let cipher_len = (compressed_len + tag_len) as u64;
    Ok(build_budget_preview(
        cap,
        cipher_len,
        false,
        simple_mode,
        discreet_mode,
    ))
}

fn dual_queue_size_for_budget(
    cap: &CapacityInfo,
    sources: &[PackSource],
    compression_level: i32,
    strip_timestamps: bool,
) -> Result<u64, String> {
    let total_raw: u64 = sources.iter().map(|s| s.byte_len() as u64).sum();
    if total_raw > 2 * 1024 * 1024
        && total_raw > cap.max_payload_cipher_bytes.saturating_mul(4)
        && probe_sources_incompressible(sources, compression_level)
    {
        return Ok(total_raw);
    }
    compressed_sources_len(sources, compression_level, strip_timestamps).map(|n| n as u64)
}

/// Computes combined Dual-Ribbon Stealth Budget + Bloom Gauge across outer Decoy A and inner Hidden B vaults.
pub fn compute_dual_hide_budget_cached(
    cap: &CapacityInfo,
    decoy_sources: &[PackSource],
    hidden_sources: &[PackSource],
    compression_level: i32,
    strip_timestamps: bool,
    experimental_cascade: bool,
    simple_mode: bool,
) -> Result<BudgetPreview, String> {
    if cap.carrier_type != CarrierTypeId::Png {
        return Err("Dual-Ribbon decoy vaults require a PNG cover image".to_owned());
    }
    if decoy_sources.is_empty() || hidden_sources.is_empty() {
        return Err("Queue at least one file or note in BOTH Decoy Vault A and Hidden Vault B".to_owned());
    }
    let decoy_compressed =
        dual_queue_size_for_budget(cap, decoy_sources, compression_level, strip_timestamps)?;
    let hidden_compressed =
        dual_queue_size_for_budget(cap, hidden_sources, compression_level, strip_timestamps)?;
    let tag_len = if experimental_cascade {
        CASCADE_TAG_OVERHEAD
    } else {
        AEAD_TAG_LEN
    };
    let decoy_cipher = decoy_compressed.saturating_add(tag_len as u64);
    let hidden_cipher = hidden_compressed.saturating_add(tag_len as u64);

    // Account for Bootstrap (320 bits), Manifest A (272 B), and deterministic Manifest B prefix slice over RGB channel slots
    let non_boot_units = (cap.eligible_bits as usize).saturating_sub(BOOTSTRAP_LEN * 8);
    let prefix_len = manifest_b_prefix_len(non_boot_units);
    let decoy_total_bits = usize::try_from(decoy_cipher)
        .unwrap_or(usize::MAX)
        .saturating_add(MANIFEST_CIPHERTEXT_LEN)
        .saturating_mul(8);
    let hidden_payload_bits = usize::try_from(hidden_cipher)
        .unwrap_or(usize::MAX)
        .saturating_mul(8);
    let payload_b_region = non_boot_units.saturating_sub(prefix_len);
    let wet_fraction = if non_boot_units == 0 {
        1.0
    } else {
        (decoy_total_bits as f64 / non_boot_units as f64).min(1.0)
    };
    let est_dry_b = ((1.0 - wet_fraction) * payload_b_region as f64) as usize;
    let force_over = decoy_total_bits >= non_boot_units
        || est_dry_b < hidden_payload_bits.saturating_mul(9) / 8;

    Ok(build_budget_preview(
        cap,
        decoy_cipher
            .saturating_add(hidden_cipher)
            .saturating_add(MANIFEST_CIPHERTEXT_LEN as u64),
        force_over,
        simple_mode,
        false,
    ))
}

fn build_budget_preview(
    cap: &CapacityInfo,
    cipher_len: u64,
    force_over_capacity: bool,
    simple_mode: bool,
    discreet_mode: bool,
) -> BudgetPreview {
    let (density, raw_tier) = cap.evaluate_budget(cipher_len);
    let tier = if force_over_capacity {
        StealthBudgetTier::OverCapacity
    } else {
        raw_tier
    };
    let overflow_allowed_for_cover = !force_over_capacity && cap.eligible_bits >= HEADER_OVERHEAD_BITS;
    let is_overflow_tail = tier == StealthBudgetTier::OverCapacity && overflow_allowed_for_cover;
    let eff_simple = simple_mode && !discreet_mode;

    let (tier_code, tier_label, bloom_state) = if discreet_mode {
        if is_overflow_tail {
            (5, "Extended Container (Larger File)", 3)
        } else {
            match tier {
                StealthBudgetTier::Green => (1, "Optimal Size", 1),
                StealthBudgetTier::Yellow => (2, "Standard Size", 2),
                StealthBudgetTier::Red => (3, "Large Payload", 3),
                StealthBudgetTier::OverCapacity => (4, "Unsupported Cover", 3),
            }
        }
    } else if is_overflow_tail {
        if eff_simple {
            (5, "Overflow Mode (Size Noticeable)", 3)
        } else {
            (5, "Overflow Tail (Size Visible • Encrypted)", 3)
        }
    } else if eff_simple {
        match tier {
            StealthBudgetTier::Green => (1, "Safe & Subtle", 1),
            StealthBudgetTier::Yellow => (2, "Getting Cozy", 2),
            StealthBudgetTier::Red => (3, "Very Full (Try Bigger Photo)", 3),
            StealthBudgetTier::OverCapacity => (4, "Won't Fit in This Photo", 3),
        }
    } else {
        match tier {
            StealthBudgetTier::Green => (1, "Blooming • Low Distortion", 1),
            StealthBudgetTier::Yellow => (2, "Folded • Moderate Density", 2),
            StealthBudgetTier::Red => (3, "Wilted • High Distortion", 3),
            StealthBudgetTier::OverCapacity => (4, "Over Capacity", 3),
        }
    };

    let coaching_tip = if discreet_mode {
        if is_overflow_tail {
            "Attached data exceeds standard image capacity; exported file size will be noticeably larger than the source image."
        } else if tier == StealthBudgetTier::OverCapacity {
            "Selected cover image is too small for container framing; pick a slightly larger image."
        } else {
            "Container fits within standard output dimensions."
        }
    } else if is_overflow_tail {
        if eff_simple {
            "This file is larger than the photo's hidden space — Flower Ribbon will encrypt and attach the extra bytes after the photo. Anyone inspecting the file size will notice it's unusually large, but the data has no readable header and only this app + your password can open it."
        } else {
            "Exceeds in-pixel/DCT capacity — Header stays inside image; full payload uses AppendedTail (0x20, Argon2id + AEAD) after IEND/EOI. File size will visibly inflate (zero stealth vs. file-size audit), with no plaintext headers."
        }
    } else if eff_simple {
        match (cap.carrier_type, tier) {
            (CarrierTypeId::Png, StealthBudgetTier::Green) => {
                "Looking great! Plenty of room so your picture stays crystal clean."
            }
            (CarrierTypeId::Png, StealthBudgetTier::Yellow) => {
                "Fits nicely! Try Balanced or Extra Sneaky quality for extra peace of mind."
            }
            (CarrierTypeId::Png, StealthBudgetTier::Red) => {
                "Getting full — a larger photo gives your secret keepsake more room."
            }
            (CarrierTypeId::Jpeg, StealthBudgetTier::Green) => {
                "Looking great! Minimal changes inside this JPEG photo."
            }
            (CarrierTypeId::Jpeg, StealthBudgetTier::Yellow) => {
                "Fits nicely! A slightly larger photo leaves even more room."
            }
            (CarrierTypeId::Jpeg, StealthBudgetTier::Red) => {
                "Getting full for a JPEG — try a bigger photo or fewer files."
            }
            (_, StealthBudgetTier::OverCapacity) => {
                "Too small even for the 312 B encrypted header — pick a slightly larger photo."
            }
        }
    } else {
        match (cap.carrier_type, tier) {
            (CarrierTypeId::Png, StealthBudgetTier::Green) => {
                "Blooming cleanly: low spatial distortion; PNG v2/v3 HILL+STC concentrates edits into edges."
            }
            (CarrierTypeId::Png, StealthBudgetTier::Yellow) => {
                "Moderate density: consider enabling PNG v2/v3 (HILL+STC) or removing large attachments."
            }
            (CarrierTypeId::Png, StealthBudgetTier::Red) => {
                "High statistical density (>0.25 bpp): choose a larger cover PNG or trim the payload queue."
            }
            (CarrierTypeId::Jpeg, StealthBudgetTier::Green) => {
                "Blooming cleanly: minimal non-zero AC changes; zero-run Huffman stats stay calm."
            }
            (CarrierTypeId::Jpeg, StealthBudgetTier::Yellow) => {
                "Moderate DCT density: suitable for casual stealth, consider a higher-resolution JPEG cover."
            }
            (CarrierTypeId::Jpeg, StealthBudgetTier::Red) => {
                "High DCT density (>0.15 bpnzAC): consider a larger Baseline JPEG or 24-bit PNG cover."
            }
            (_, StealthBudgetTier::OverCapacity) => {
                "Exceeds dual/header capacity: cover too small for wet-paper Dual-Ribbon or 312 B header."
            }
        }
    }
    .to_owned();

    let scale_max = match cap.carrier_type {
        CarrierTypeId::Png => 0.35,
        CarrierTypeId::Jpeg => 0.22,
    };
    let fill_ratio = if is_overflow_tail || !density.is_finite() {
        1.0
    } else {
        (density / scale_max).clamp(0.03, 1.0) as f32
    };

    let size_text = format_bytes(usize::try_from(cipher_len).unwrap_or(usize::MAX));
    let bpp_text = if discreet_mode {
        if is_overflow_tail {
            format!("Extended container (+{size_text} attached)")
        } else {
            format!("Standard fit ({size_text})")
        }
    } else if is_overflow_tail {
        format!("Overflow Tail • {size_text} encrypted")
    } else if !density.is_finite() {
        "N/A".to_owned()
    } else if eff_simple {
        let pct = ((density / scale_max) * 100.0).clamp(1.0, 999.0);
        format!("{pct:.0}% space used ({size_text})")
    } else {
        let unit = match cap.carrier_type {
            CarrierTypeId::Png => "bpp",
            CarrierTypeId::Jpeg => "bpnzAC",
        };
        format!("{density:.4} {unit} ({cipher_len} cipher B)")
    };

    BudgetPreview {
        tier_code,
        fill_ratio,
        bpp_text,
        tier_label,
        bloom_state,
        coaching_tip,
    }
}

/// Computes live Stealth Budget + Bloom Gauge preview for a PNG/JPEG cover and 1..N disk paths.
#[allow(dead_code)]
pub fn compute_hide_budget(
    cover_path: &Path,
    payload_paths: &[PathBuf],
    compression_level: i32,
    strip_timestamps: bool,
    experimental_cascade: bool,
) -> Result<BudgetPreview, String> {
    if payload_paths.is_empty() {
        return Err("Select at least one secret file".to_owned());
    }
    let cover_bytes = fs::read(cover_path).map_err(|e| format!("failed to read cover: {e}"))?;
    let cap = inspect_carrier_capacity(&cover_bytes).map_err(|e| e.to_string())?;
    let sources: Vec<PackSource> = payload_paths
        .iter()
        .cloned()
        .map(PackSource::DiskFile)
        .collect();
    compute_hide_budget_cached(
        &cap,
        &sources,
        compression_level,
        strip_timestamps,
        experimental_cascade,
        false,
        false,
    )
}

/// Downscales dense RGB/RGBA pixel buffers in RAM so UI previews stay bounded to `max_edge` (`P-2`).
#[must_use]
pub fn downscale_pixels(
    pixels: &[u8],
    width: u32,
    height: u32,
    channels: usize,
    max_edge: u32,
) -> (Vec<u8>, u32, u32) {
    if width == 0
        || height == 0
        || max_edge == 0
        || (channels != 3 && channels != 4)
        || width.max(height) <= max_edge
    {
        return (pixels.to_vec(), width, height);
    }

    let (new_w, new_h) = if width >= height {
        let nw = max_edge;
        let nh = ((u64::from(height) * u64::from(max_edge) + u64::from(width) / 2)
            / u64::from(width))
        .max(1) as u32;
        (nw, nh)
    } else {
        let nh = max_edge;
        let nw = ((u64::from(width) * u64::from(max_edge) + u64::from(height) / 2)
            / u64::from(height))
        .max(1) as u32;
        (nw, nh)
    };

    let src_stride = (width as usize) * channels;
    let mut out = Vec::with_capacity((new_w as usize) * (new_h as usize) * channels);
    for dy in 0..new_h {
        let sy = ((u64::from(dy) * u64::from(height)) / u64::from(new_h)) as usize;
        let row_off = sy * src_stride;
        for dx in 0..new_w {
            let sx = ((u64::from(dx) * u64::from(width)) / u64::from(new_w)) as usize;
            let idx = row_off + sx * channels;
            out.extend_from_slice(&pixels[idx..idx + channels]);
        }
    }
    (out, new_w, new_h)
}

/// Converts a validated [`PngImage`] into a UI-bounded (`<=640px`) Slint [`Image`].
#[must_use]
pub fn png_to_slint_image(img: &PngImage) -> Option<Image> {
    let ch = img.channels();
    if ch != 3 && ch != 4 {
        return None;
    }
    let (scaled, sw, sh) = downscale_pixels(&img.pixels, img.width, img.height, ch, MAX_PREVIEW_EDGE);
    let scaled = Zeroizing::new(scaled);
    match ch {
        3 => {
            let buf = SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(&scaled, sw, sh);
            Some(Image::from_rgb8(buf))
        }
        4 => {
            let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&scaled, sw, sh);
            Some(Image::from_rgba8(buf))
        }
        _ => None,
    }
}

/// Decodes validated PNG or JPEG bytes purely in RAM into a bounded Slint thumbnail [`Image`] + full dimensions.
#[must_use]
pub fn load_image_preview_and_dims(bytes: &[u8]) -> Option<(Image, u32, u32)> {
    if let Ok(img) = decode_validated_png(bytes) {
        let slint_img = png_to_slint_image(&img)?;
        return Some((slint_img, img.width, img.height));
    }

    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let clean = jpeg_eoi_end_offset(bytes).map_or(bytes, |end| &bytes[..end]);
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(clean), options);
        let pixels = Zeroizing::new(decoder.decode().ok()?);
        let info = decoder.info()?;
        let width = u32::from(info.width);
        let height = u32::from(info.height);
        let expected = (width as usize).checked_mul(height as usize)?.checked_mul(3)?;
        if pixels.len() < expected || width == 0 || height == 0 {
            return None;
        }
        let (scaled, sw, sh) =
            downscale_pixels(&pixels[..expected], width, height, 3, MAX_PREVIEW_EDGE);
        let scaled = Zeroizing::new(scaled);
        let buf = SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(&scaled, sw, sh);
        return Some((Image::from_rgb8(buf), width, height));
    }

    None
}

/// Decodes raw PNG or JPEG bytes in RAM into a Slint thumbnail [`Image`].
#[must_use]
pub fn load_image_preview_from_bytes(bytes: &[u8]) -> Option<Image> {
    load_image_preview_and_dims(bytes).map(|(img, _, _)| img)
}

/// Decodes raw PNG or JPEG bytes in RAM into a Slint thumbnail [`Image`].
#[must_use]
#[allow(dead_code)]
pub fn load_png_preview_from_bytes(bytes: &[u8]) -> Option<Image> {
    load_image_preview_from_bytes(bytes)
}

/// Computes a UI-bounded (`<=640px`) amplified `|cover - stego| × 128` pastel-rose diff heatmap (`UX-7`, `P-2`).
#[must_use]
pub fn compute_diff_heatmap_image(cover: &PngImage, stego: &PngImage) -> Option<Image> {
    if cover.width != stego.width
        || cover.height != stego.height
        || cover.color_type != stego.color_type
    {
        return None;
    }
    let ch = cover.channels();
    if ch != 3 && ch != 4 {
        return None;
    }

    let (out_w, out_h) = if cover.width.max(cover.height) <= MAX_PREVIEW_EDGE {
        (cover.width, cover.height)
    } else if cover.width >= cover.height {
        let nw = MAX_PREVIEW_EDGE;
        let nh = ((u64::from(cover.height) * u64::from(MAX_PREVIEW_EDGE)
            + u64::from(cover.width) / 2)
            / u64::from(cover.width))
        .max(1) as u32;
        (nw, nh)
    } else {
        let nh = MAX_PREVIEW_EDGE;
        let nw = ((u64::from(cover.width) * u64::from(MAX_PREVIEW_EDGE)
            + u64::from(cover.height) / 2)
            / u64::from(cover.height))
        .max(1) as u32;
        (nw, nh)
    };

    let src_w = cover.width as usize;
    let src_h = cover.height as usize;
    let mut heat = Vec::with_capacity((out_w as usize) * (out_h as usize) * 3);

    for dy in 0..out_h {
        let y0 = ((u64::from(dy) * src_h as u64) / u64::from(out_h)) as usize;
        let y1 = (((u64::from(dy) + 1) * src_h as u64) / u64::from(out_h))
            .max(y0 as u64 + 1)
            .min(src_h as u64) as usize;
        for dx in 0..out_w {
            let x0 = ((u64::from(dx) * src_w as u64) / u64::from(out_w)) as usize;
            let x1 = (((u64::from(dx) + 1) * src_w as u64) / u64::from(out_w))
                .max(x0 as u64 + 1)
                .min(src_w as u64) as usize;

            let mut diff_max = 0u8;
            let mut luma_sample = 0u16;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let off = (sy * src_w + sx) * ch;
                    let c_px = &cover.pixels[off..off + 3];
                    let s_px = &stego.pixels[off..off + 3];
                    if sy == y0 && sx == x0 {
                        luma_sample = u16::from(c_px[0]) + u16::from(c_px[1]) + u16::from(c_px[2]);
                    }
                    let d = c_px[0]
                        .abs_diff(s_px[0])
                        .max(c_px[1].abs_diff(s_px[1]))
                        .max(c_px[2].abs_diff(s_px[2]));
                    diff_max = diff_max.max(d);
                }
            }

            if diff_max == 0 {
                let luma = (luma_sample / 12) as u8;
                heat.push(luma.saturating_add(18));
                heat.push(luma.saturating_add(12));
                heat.push(luma.saturating_add(16));
            } else {
                let amp = (u16::from(diff_max) * 128).min(255) as u8;
                heat.push(amp);
                heat.push((amp / 4).max(40));
                heat.push((amp / 2).max(110));
            }
        }
    }

    let buf = SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(&heat, out_w, out_h);
    Some(Image::from_rgb8(buf))
}

fn draw_flower_postcard_png(size: u32, petals: usize) -> Result<Vec<u8>, String> {
    let w = size as usize;
    let h = size as usize;
    let mut pixels = vec![0u8; w * h * 3];
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.45;
    let scale = size as f32 / 220.0;

    for y in 0..h {
        let fy = y as f32;
        let grad_t = fy / h as f32;
        for x in 0..w {
            let fx = x as f32;
            // Warm cream-to-blush textured gradient
            let tex = (((x * 13 + y * 7) % 19) as f32 - 9.0) * 0.7;
            let mut r = 252.0 - grad_t * 14.0 + tex;
            let mut g = 240.0 - grad_t * 18.0 + tex * 0.6;
            let mut b = 244.0 - grad_t * 10.0 + tex * 0.8;

            // Soft sage stem below flower head
            if fy > cy + 16.0 * scale && fy < h as f32 * 0.88 && (fx - cx).abs() < 4.5 * scale {
                r = 122.0 + tex;
                g = 178.0 + tex;
                b = 142.0 + tex;
            }

            // Cute curved leaf on the right of stem
            let lx = (fx - (cx + 20.0 * scale)) / (22.0 * scale);
            let ly = (fy - (cy + 50.0 * scale)) / (11.0 * scale);
            if lx * lx + ly * ly < 1.0 && fy > cy + 20.0 * scale {
                r = 136.0 + tex;
                g = 192.0 + tex;
                b = 152.0 + tex;
            }

            // Flower petals (polar rose curve)
            let dx = fx - cx;
            let dy = fy - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let angle = dy.atan2(dx);
            let petal_r = (36.0 + 18.0 * (angle * petals as f32).cos().abs()) * scale;
            if dist < petal_r {
                let edge_shade = (dist / petal_r).powi(2);
                r = 248.0 - edge_shade * 18.0 + tex;
                g = 166.0 + (1.0 - edge_shade) * 34.0 + tex * 0.5;
                b = 196.0 + (1.0 - edge_shade) * 20.0 + tex * 0.6;
            }

            // Golden sunny flower core
            if dist < 17.5 * scale {
                let core_t = dist / (17.5 * scale);
                r = 252.0 - core_t * 18.0;
                g = 216.0 - core_t * 28.0;
                b = 114.0 + core_t * 12.0;
            }

            let off = (y * w + x) * 3;
            pixels[off] = r.clamp(0.0, 255.0) as u8;
            pixels[off + 1] = g.clamp(0.0, 255.0) as u8;
            pixels[off + 2] = b.clamp(0.0, 255.0) as u8;
        }
    }

    let img = PngImage {
        width: size,
        height: size,
        color_type: png::ColorType::Rgb,
        pixels,
    };
    let (bytes, _) = encode_and_optimize_png(&img, 0).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Builds an instant in-memory Demo Keepsake (`FUN-6`) locked with passphrase `"ribbon"`.
pub fn build_demo_keepsake_png() -> Result<Vec<u8>, String> {
    let cover_png = draw_flower_postcard_png(220, 6)?;
    let mini_flower_png = draw_flower_postcard_png(48, 5)?;
    let note = b"Welcome to Flower Ribbon!\n\n\
This tiny postcard picture is carrying two secret keepsakes in RAM:\n\
1. This secret note (`welcome-note.txt`)\n\
2. A miniature flower emblem (`mini-flower.png`)\n\n\
Nothing was written to your disk unless you choose Save Files.\n\
Try previewing `mini-flower.png`, adding your own Quick Note, or clicking\n\
Lock & Wipe RAM when you finish!"
        .to_vec();

    let vault = RibbonVault {
        entries: vec![
            VaultEntry::from_bytes("welcome-note.txt", note, 0).map_err(|e| e.to_string())?,
            VaultEntry::from_bytes("mini-flower.png", mini_flower_png, 0)
                .map_err(|e| e.to_string())?,
        ],
    };

    let mut opts = HideOptions::default();
    opts.embedding_mode = EmbeddingMode::PngV2HillStc7;
    opts.compression_level = 9;
    opts.oxipng_preset = 0;

    let out = hide_vault_in_memory(&cover_png, &vault, b"ribbon", &opts)
        .map_err(|e| e.to_string())?;
    Ok(out.stego_bytes)
}

#[cfg(test)]
mod tests {
    use png::{BitDepth, ColorType, Encoder};
    use ribbon_core::format::vault::VaultEntry;
    use tempfile::tempdir;

    use super::{
        RamPreviewContent, build_ram_preview, compute_diff_heatmap_image, compute_hide_budget,
        estimate_password_strength,
    };

    fn make_rgb_png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = Encoder::new(&mut out, w, h);
        enc.set_color(ColorType::Rgb);
        enc.set_depth(BitDepth::Eight);
        let data = vec![120u8; (w as usize) * (h as usize) * 3];
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(&data).unwrap();
        drop(writer);
        out
    }

    #[test]
    fn password_strength_levels_behave_expectedly() {
        assert_eq!(estimate_password_strength("").0, 0);
        assert_eq!(estimate_password_strength("abc").0, 1);
        assert_eq!(estimate_password_strength("abcdefgh").0, 2);
        assert_eq!(estimate_password_strength("Abcdefgh1234").0, 3);
        assert_eq!(estimate_password_strength("Flower!Ribbon#2026").0, 4);
    }

    #[test]
    fn compute_hide_budget_classifies_multi_file_and_over_capacity() {
        let dir = tempdir().unwrap();
        let cover_large = dir.path().join("large.png");
        let cover_tiny = dir.path().join("tiny.png");
        let p1 = dir.path().join("msg1.txt");
        let p2 = dir.path().join("msg2.txt");

        std::fs::write(&cover_large, make_rgb_png(256, 256)).unwrap();
        std::fs::write(&cover_tiny, make_rgb_png(20, 20)).unwrap();
        std::fs::write(&p1, b"hello stealth budget!").unwrap();
        std::fs::write(&p2, b"second packed file!").unwrap();

        let green = compute_hide_budget(&cover_large, &[p1.clone(), p2], 9, true, false).unwrap();
        assert_eq!(green.tier_code, 1);
        assert_eq!(green.bloom_state, 1);

        let over = compute_hide_budget(&cover_tiny, &[p1], 9, true, false).unwrap();
        assert_eq!(over.tier_code, 4);
        assert_eq!(over.bloom_state, 3);
    }

    #[test]
    fn ram_preview_and_diff_heatmap_work_without_disk_io() {
        let txt_entry = VaultEntry::from_bytes("note.txt", b"Secret keepsake text".to_vec(), 0).unwrap();
        assert!(matches!(build_ram_preview(&txt_entry), RamPreviewContent::Text { .. }));

        let bin_entry = VaultEntry::from_bytes("blob.bin", vec![0x00, 0xFF, 0x01], 0).unwrap();
        assert!(matches!(
            build_ram_preview(&bin_entry),
            RamPreviewContent::BinaryInfo { .. }
        ));

        let c_bytes = make_rgb_png(16, 16);
        let c_img = ribbon_core::carrier::png::decode_validated_png(&c_bytes).unwrap();
        let mut s_img = c_img.clone();
        s_img.pixels[0] ^= 1;
        let diff = compute_diff_heatmap_image(&c_img, &s_img).unwrap();
        assert_eq!(diff.size().width, 16);
    }

    #[test]
    fn jpeg_ram_preview_and_vault_normalize_names_work() {
        use std::path::Path;
        use ribbon_core::format::vault::RibbonVault;

        let mut vault = RibbonVault {
            entries: vec![
                VaultEntry::from_bytes("dir_a/notes.txt", b"one".to_vec(), 0).unwrap(),
                VaultEntry::from_bytes("dir_b/notes.txt", b"two".to_vec(), 0).unwrap(),
                VaultEntry::from_bytes("dir_c/notes.txt", b"three".to_vec(), 0).unwrap(),
            ],
        };
        vault.normalize_names();
        assert_eq!(vault.entries[0].sanitized_name, "notes.txt");
        assert_eq!(vault.entries[1].sanitized_name, "notes (2).txt");
        assert_eq!(vault.entries[2].sanitized_name, "notes (3).txt");

        vault.entries.remove(1);
        vault.normalize_names();
        assert_eq!(vault.entries[0].sanitized_name, "notes.txt");
        assert_eq!(vault.entries[1].sanitized_name, "notes (2).txt");

        let sample_jpg = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/sample-3.jpg");
        if sample_jpg.exists() {
            let jpg_bytes = std::fs::read(&sample_jpg).unwrap();
            let (img, orig_w, orig_h) = super::load_image_preview_and_dims(&jpg_bytes).unwrap();
            assert_eq!(orig_w, 736);
            assert_eq!(orig_h, 736);
            assert_eq!(img.size().width, 640);
            assert_eq!(img.size().height, 640);

            let jpg_entry = VaultEntry::from_bytes("secret.jpg", jpg_bytes, 0).unwrap();
            assert!(matches!(
                build_ram_preview(&jpg_entry),
                RamPreviewContent::ImagePng { .. }
            ));
        }
    }

    #[test]
    fn downscale_pixels_and_memory_note_budget_and_demo_keepsake_work() {
        let large = vec![128u8; 2000 * 1000 * 3];
        let (scaled, sw, sh) = super::downscale_pixels(&large, 2000, 1000, 3, 640);
        assert_eq!((sw, sh), (640, 320));
        assert_eq!(scaled.len(), 640 * 320 * 3);

        let cover_bytes = make_rgb_png(256, 256);
        let cap = ribbon_core::pipeline::inspect_carrier_capacity(&cover_bytes).unwrap();
        let sources = vec![super::PackSource::MemoryNote {
            name: "poem.txt".to_owned(),
            content: zeroize::Zeroizing::new("Roses stay folded quietly inside the margin.".to_owned()),
        }];
        let cozy = super::compute_hide_budget_cached(&cap, &sources, 9, true, false, true, false).unwrap();
        assert_eq!(cozy.tier_label, "Safe & Subtle");
        assert!(cozy.bpp_text.contains("% space used"));

        let demo_png = super::build_demo_keepsake_png().unwrap();
        let extracted = ribbon_core::pipeline::extract_vault_from_memory(
            &demo_png,
            b"ribbon",
            &ribbon_core::pipeline::ExtractOptions::default(),
        )
        .unwrap();
        assert_eq!(extracted.vault.entries.len(), 2);
        assert_eq!(extracted.vault.entries[0].sanitized_name, "welcome-note.txt");
        assert_eq!(extracted.vault.entries[1].sanitized_name, "mini-flower.png");
    }

    #[test]
    fn word_ribbon_passphrase_is_well_formed_and_random() {
        let p1 = super::generate_word_ribbon_passphrase();
        let p2 = super::generate_word_ribbon_passphrase();
        let parts: Vec<&str> = p1.split('-').collect();
        assert_eq!(parts.len(), 5);
        assert!(parts[..4].iter().all(|w| super::WORD_RIBBON_WORDS.contains(w)));
        let num: u16 = parts[4].parse().expect("2-digit suffix");
        assert!((10..=99).contains(&num));
        assert_ne!(p1, p2);
    }

    #[test]
    fn dual_hide_budget_uses_rgb_channel_capacity_and_exact_headers() {
        let cover_bytes = make_rgb_png(280, 280);
        let cap = ribbon_core::pipeline::inspect_carrier_capacity(&cover_bytes).unwrap();
        let decoy = vec![super::PackSource::MemoryNote {
            name: "decoy.txt".to_owned(),
            content: zeroize::Zeroizing::new("Harmless picnic note".to_owned()),
        }];
        let hidden_incompressible = vec![super::PackSource::MemoryNote {
            name: "secret.txt".to_owned(),
            content: zeroize::Zeroizing::new(
                (0..6000)
                    .map(|i| (b'A' + ((i * 7 + (i >> 3)) % 26) as u8) as char)
                    .collect(),
            ),
        }];
        let preview = super::compute_dual_hide_budget_cached(
            &cap,
            &decoy,
            &hidden_incompressible,
            9,
            true,
            false,
            false,
        )
        .unwrap();
        assert_ne!(preview.tier_code, 4, "280x280 RGB should comfortably fit dual payload");

        let tiny = make_rgb_png(20, 20);
        let tiny_cap = ribbon_core::pipeline::inspect_carrier_capacity(&tiny).unwrap();
        let over = super::compute_dual_hide_budget_cached(
            &tiny_cap,
            &decoy,
            &hidden_incompressible,
            9,
            true,
            false,
            false,
        )
        .unwrap();
        assert_eq!(over.tier_code, 4);

        let single_over = super::build_budget_preview(&cap, 10 * 1024 * 1024, false, false, false);
        assert_eq!(single_over.tier_code, 5);
        assert!(single_over.bpp_text.contains("Overflow Tail"));
    }

    #[test]
    fn discreet_budget_preview_omits_stego_terms_and_streaming_prefix_skips_tail() {
        let cover_bytes = make_rgb_png(256, 256);
        let cap = ribbon_core::pipeline::inspect_carrier_capacity(&cover_bytes).unwrap();
        let discreet_over = super::build_budget_preview(&cap, 10 * 1024 * 1024, false, true, true);
        assert_eq!(discreet_over.tier_code, 5);
        assert_eq!(discreet_over.tier_label, "Extended Container (Larger File)");
        let combined = format!(
            "{} {} {}",
            discreet_over.tier_label, discreet_over.bpp_text, discreet_over.coaching_tip
        )
        .to_lowercase();
        for forbidden in ["secret", "stego", "stealth", "argon2id", "aead", "appendedtail", "iend", "hill", "stc"] {
            assert!(!combined.contains(forbidden), "Discreet preview leaked '{forbidden}'");
        }

        let dir = tempdir().unwrap();
        let ov_png = dir.path().join("overflow.png");
        let mut raw_png = cover_bytes.clone();
        raw_png.extend(vec![0xAB; 512 * 1024]);
        std::fs::write(&ov_png, &raw_png).unwrap();
        let prefix = super::read_image_prefix_for_preview(&ov_png).unwrap();
        assert_eq!(prefix.len(), cover_bytes.len());

        let sample_jpg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/sample-1.jpg");
        if sample_jpg.exists() {
            let clean_jpg = std::fs::read(&sample_jpg).unwrap();
            let ov_jpg = dir.path().join("overflow.jpg");
            let mut raw_jpg = clean_jpg.clone();
            raw_jpg.extend(vec![0xCD; 512 * 1024]);
            std::fs::write(&ov_jpg, &raw_jpg).unwrap();
            let jpg_prefix = super::read_image_prefix_for_preview(&ov_jpg).unwrap();
            assert_eq!(jpg_prefix.len(), clean_jpg.len());
        }

        // Compressible 3 MiB text/zeros fits in-pixel via Zstd; incompressible 3 MiB triggers overflow tier 5.
        let zeros_path = dir.path().join("zeros3m.log");
        std::fs::write(&zeros_path, vec![0u8; 3 * 1024 * 1024]).unwrap();
        let zeros_q = vec![super::PackSource::DiskFile(zeros_path)];
        let zeros_budget =
            super::compute_hide_budget_cached(&cap, &zeros_q, 9, true, false, false, false).unwrap();
        assert_eq!(zeros_budget.tier_code, 1);

        let rand_path = dir.path().join("rand3m.bin");
        let mut s = 0x1234_5678_9ABC_DEF1u64;
        let rand_bytes: Vec<u8> = (0..(3 * 1024 * 1024))
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (s >> 24) as u8
            })
            .collect();
        std::fs::write(&rand_path, rand_bytes).unwrap();
        let rand_q = vec![super::PackSource::DiskFile(rand_path)];
        let rand_budget =
            super::compute_hide_budget_cached(&cap, &rand_q, 9, true, false, false, false).unwrap();
        assert_eq!(rand_budget.tier_code, 5);

        let decoy = vec![super::PackSource::MemoryNote {
            name: "d.txt".to_owned(),
            content: zeroize::Zeroizing::new("ok".to_owned()),
        }];
        let dual_over =
            super::compute_dual_hide_budget_cached(&cap, &decoy, &rand_q, 9, true, false, false)
                .unwrap();
        assert_eq!(dual_over.tier_code, 4);
    }
}
