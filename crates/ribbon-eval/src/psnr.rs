//! Pixel-level Peak Signal-to-Noise Ratio (PSNR) over RGB channels.

use ribbon_core::carrier::png::PngImage;
use ribbon_core::error::{Result, RibbonError};

/// Computes RGB PSNR in decibels between `cover` and `stego`.
///
/// Alpha bytes (when present) are excluded because Flower Ribbon never modifies alpha.
/// Returns `f64::INFINITY` when all RGB channel values are identical (`MSE == 0`).
pub fn compute_psnr_rgb(cover: &PngImage, stego: &PngImage) -> Result<f64> {
    if cover.width != stego.width || cover.height != stego.height {
        return Err(RibbonError::InvalidInput(format!(
            "dimension mismatch: cover {}x{} vs stego {}x{}",
            cover.width, cover.height, stego.width, stego.height
        )));
    }
    if cover.color_type != stego.color_type {
        return Err(RibbonError::InvalidInput(
            "color type mismatch between cover and stego PNGs".into(),
        ));
    }

    let channels = cover.channels();
    if channels != 3 && channels != 4 {
        return Err(RibbonError::UnsupportedCarrier(
            "PSNR requires 8-bit RGB or RGBA PNGs".into(),
        ));
    }

    let mut sum_sq: u64 = 0;
    for (c_px, s_px) in cover
        .pixels
        .chunks_exact(channels)
        .zip(stego.pixels.chunks_exact(channels))
    {
        for i in 0..3 {
            let diff = i32::from(c_px[i]) - i32::from(s_px[i]);
            sum_sq = sum_sq.saturating_add((diff * diff) as u64);
        }
    }

    let num_samples = u64::from(cover.width) * u64::from(cover.height) * 3;
    if num_samples == 0 || sum_sq == 0 {
        return Ok(f64::INFINITY);
    }

    let mse = sum_sq as f64 / num_samples as f64;
    Ok(10.0 * ((255.0_f64 * 255.0_f64) / mse).log10())
}

#[cfg(test)]
mod tests {
    use png::ColorType;
    use ribbon_core::carrier::png::PngImage;

    use super::compute_psnr_rgb;

    #[test]
    fn identical_images_return_infinity_and_1lsb_flip_matches_expected_psnr() {
        let cover = PngImage {
            width: 4,
            height: 4,
            color_type: ColorType::Rgb,
            pixels: vec![128u8; 4 * 4 * 3],
        };
        assert!(compute_psnr_rgb(&cover, &cover).unwrap().is_infinite());

        let mut stego = cover.clone();
        // Flip every RGB sample by 1 -> MSE = 1.0 -> PSNR = 10*log10(255^2) ≈ 48.1308 dB
        for b in &mut stego.pixels {
            *b += 1;
        }
        let psnr = compute_psnr_rgb(&cover, &stego).unwrap();
        assert!((psnr - 48.1308).abs() < 0.001, "psnr was {psnr}");
    }
}
