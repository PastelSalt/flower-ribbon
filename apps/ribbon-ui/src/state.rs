//! Pure GUI state helpers: password strength meter, live Stealth Budget calculation
//! (PNG bpp & JPEG bpnzAC), and PNG thumbnail preview decoding.

use std::fs;
use std::path::Path;

use ribbon_core::carrier::StealthBudgetTier;
use ribbon_core::carrier::png::{PngImage, decode_validated_png};
use ribbon_core::codec::compress_adaptive;
use ribbon_core::crypto::aead::{AEAD_TAG_LEN, CASCADE_TAG_OVERHEAD};
use ribbon_core::format::CarrierTypeId;
use ribbon_core::pipeline::inspect_carrier_capacity;
use slint::{Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use zeroize::Zeroizing;

/// Result of computing live Hide capacity & stealth density preview.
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

/// Computes live Stealth Budget preview for a PNG or Baseline JPEG cover and payload file.
pub fn compute_hide_budget(
    cover_path: &Path,
    payload_path: &Path,
    compression_level: i32,
    experimental_cascade: bool,
) -> Result<BudgetPreview, String> {
    let cover_bytes = fs::read(cover_path).map_err(|e| format!("failed to read cover: {e}"))?;
    let cap = inspect_carrier_capacity(&cover_bytes).map_err(|e| e.to_string())?;

    let payload_bytes =
        Zeroizing::new(fs::read(payload_path).map_err(|e| format!("failed to read payload: {e}"))?);
    let (_, compressed) =
        compress_adaptive(&payload_bytes, compression_level).map_err(|e| e.to_string())?;
    let tag_len = if experimental_cascade {
        CASCADE_TAG_OVERHEAD
    } else {
        AEAD_TAG_LEN
    };
    let cipher_len = (compressed.len() + tag_len) as u64;

    let (density, tier) = cap.evaluate_budget(cipher_len);
    let (tier_code, tier_label) = match tier {
        StealthBudgetTier::Green => (1, "Green (Low Distortion)"),
        StealthBudgetTier::Yellow => (2, "Yellow (Moderate Density)"),
        StealthBudgetTier::Red => (3, "Red (High Distortion)"),
        StealthBudgetTier::OverCapacity => (4, "Over Capacity"),
    };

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

#[cfg(test)]
mod tests {
    use png::{BitDepth, ColorType, Encoder};
    use tempfile::tempdir;

    use super::{compute_hide_budget, estimate_password_strength};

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
    fn compute_hide_budget_classifies_green_and_over_capacity() {
        let dir = tempdir().unwrap();
        let cover_large = dir.path().join("large.png");
        let cover_tiny = dir.path().join("tiny.png");
        let payload = dir.path().join("msg.txt");

        std::fs::write(&cover_large, make_rgb_png(256, 256)).unwrap();
        std::fs::write(&cover_tiny, make_rgb_png(20, 20)).unwrap();
        std::fs::write(&payload, b"hello stealth budget!").unwrap();

        let green = compute_hide_budget(&cover_large, &payload, 9, false).unwrap();
        assert_eq!(green.tier_code, 1);

        let over = compute_hide_budget(&cover_tiny, &payload, 9, false).unwrap();
        assert_eq!(over.tier_code, 4);
    }
}
