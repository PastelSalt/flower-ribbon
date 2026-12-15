//! Pure GUI state helpers: password strength meter, live Stealth Budget + Bloom state,
//! PNG thumbnail preview, amplified pixel-diff heatmap (`UX-7`), and zero-disk RAM preview.

use std::fs;
use std::path::{Path, PathBuf};

use ribbon_core::carrier::StealthBudgetTier;
use ribbon_core::carrier::png::{PngImage, decode_validated_png};
use ribbon_core::codec::compress_adaptive;
use ribbon_core::crypto::aead::{AEAD_TAG_LEN, CASCADE_TAG_OVERHEAD};
use ribbon_core::format::CarrierTypeId;
use ribbon_core::format::vault::{RibbonVault, VaultEntry};
use ribbon_core::pipeline::{ExtractedVault, inspect_carrier_capacity};
use slint::{Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use zeroize::Zeroizing;

/// Maximum UTF-8 byte length eligible for instant zero-disk in-memory text preview (`512 KiB`).
pub const MAX_RAM_TEXT_PREVIEW_BYTES: usize = 512 * 1024;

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

/// Builds a zero-disk in-memory preview from an unlocked [`VaultEntry`] (`Opt-2`).
#[must_use]
pub fn build_ram_preview(entry: &VaultEntry) -> RamPreviewContent {
    let name = entry.sanitized_name.clone();
    if let Ok(png) = decode_validated_png(&entry.data)
        && let Some(image) = png_to_slint_image(&png)
    {
        return RamPreviewContent::ImagePng {
            title: name,
            image,
            dims: format!("{}×{} px • {}", png.width, png.height, format_bytes(entry.data.len())),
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

/// Computes live Stealth Budget + Bloom Gauge preview for a PNG/JPEG cover and 1..N payload files.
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

    let compressed_len = if payload_paths.len() == 1 && strip_timestamps {
        let payload_bytes = Zeroizing::new(
            fs::read(&payload_paths[0]).map_err(|e| format!("failed to read payload: {e}"))?,
        );
        let (_, compressed) =
            compress_adaptive(&payload_bytes, compression_level).map_err(|e| e.to_string())?;
        compressed.len()
    } else {
        let mut entries = Vec::with_capacity(payload_paths.len());
        for p in payload_paths {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| "payload filename must be valid UTF-8".to_owned())?;
            let data = fs::read(p)
                .map_err(|e| format!("failed to read '{}': {e}", p.display()))?;
            let mtime = if strip_timestamps { 0 } else { 1 };
            entries.push(VaultEntry::from_bytes(name, data, mtime).map_err(|e| e.to_string())?);
        }
        let vault_bytes = (RibbonVault { entries })
            .to_bytes()
            .map_err(|e| e.to_string())?;
        let (_, compressed) =
            compress_adaptive(&vault_bytes, compression_level).map_err(|e| e.to_string())?;
        compressed.len()
    };

    let tag_len = if experimental_cascade {
        CASCADE_TAG_OVERHEAD
    } else {
        AEAD_TAG_LEN
    };
    let cipher_len = (compressed_len + tag_len) as u64;

    let (density, tier) = cap.evaluate_budget(cipher_len);
    let (tier_code, tier_label, bloom_state) = match tier {
        StealthBudgetTier::Green => (1, "Blooming • Low Distortion", 1),
        StealthBudgetTier::Yellow => (2, "Folded • Moderate Density", 2),
        StealthBudgetTier::Red => (3, "Wilted • High Distortion", 3),
        StealthBudgetTier::OverCapacity => (4, "Over Capacity", 3),
    };

    let coaching_tip = match (cap.carrier_type, tier) {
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
            "Exceeds carrier capacity: pick a larger cover image or remove files from the pack queue."
        }
    }
    .to_owned();

    let scale_max = match cap.carrier_type {
        CarrierTypeId::Png => 0.35,
        CarrierTypeId::Jpeg => 0.22,
    };
    let fill_ratio = if density.is_finite() {
        (density / scale_max).clamp(0.03, 1.0) as f32
    } else {
        1.0
    };

    let unit = match cap.carrier_type {
        CarrierTypeId::Png => "bpp",
        CarrierTypeId::Jpeg => "bpnzAC",
    };
    let bpp_text = if density.is_finite() {
        format!("{density:.4} {unit} ({cipher_len} cipher B)")
    } else {
        "N/A".to_owned()
    };

    Ok(BudgetPreview {
        tier_code,
        fill_ratio,
        bpp_text,
        tier_label,
        bloom_state,
        coaching_tip,
    })
}

/// Converts a validated [`PngImage`] into a Slint [`Image`] for thumbnail display.
#[must_use]
pub fn png_to_slint_image(img: &PngImage) -> Option<Image> {
    match img.channels() {
        3 => {
            let buf = SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(
                &img.pixels,
                img.width,
                img.height,
            );
            Some(Image::from_rgb8(buf))
        }
        4 => {
            let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                &img.pixels,
                img.width,
                img.height,
            );
            Some(Image::from_rgba8(buf))
        }
        _ => None,
    }
}

/// Decodes raw PNG bytes into a Slint thumbnail [`Image`] when valid (returns `None` for JPEG).
#[must_use]
pub fn load_png_preview_from_bytes(bytes: &[u8]) -> Option<Image> {
    let img = decode_validated_png(bytes).ok()?;
    png_to_slint_image(&img)
}

/// Computes an amplified `|cover - stego| × 128` pastel-rose diff heatmap over dimmed cover (`UX-7`).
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

    let pixel_count = (cover.width as usize).saturating_mul(cover.height as usize);
    let mut heat = Vec::with_capacity(pixel_count * 3);
    for (c_px, s_px) in cover
        .pixels
        .chunks_exact(ch)
        .zip(stego.pixels.chunks_exact(ch))
    {
        let diff_max = c_px[0]
            .abs_diff(s_px[0])
            .max(c_px[1].abs_diff(s_px[1]))
            .max(c_px[2].abs_diff(s_px[2]));
        if diff_max == 0 {
            // Soft charcoal-tinted cover background so untouched zones stay legible
            let luma = ((u16::from(c_px[0]) + u16::from(c_px[1]) + u16::from(c_px[2])) / 12) as u8;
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

    let buf = SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(&heat, cover.width, cover.height);
    Some(Image::from_rgb8(buf))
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
}
