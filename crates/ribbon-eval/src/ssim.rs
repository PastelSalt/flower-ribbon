//! Perceptual Structural Similarity Index Measure (SSIM) using an `11×11` Gaussian window.

use ribbon_core::carrier::png::PngImage;
use ribbon_core::error::{Result, RibbonError};

const C1: f64 = (0.01 * 255.0) * (0.01 * 255.0); // 6.5025
const C2: f64 = (0.03 * 255.0) * (0.03 * 255.0); // 58.5225
const RADIUS: isize = 5;

fn gaussian_kernel_11() -> [f64; 11] {
    let sigma = 1.5_f64;
    let two_sigma_sq = 2.0 * sigma * sigma;
    let mut k = [0.0_f64; 11];
    let mut sum = 0.0_f64;
    for (idx, val) in k.iter_mut().enumerate() {
        let d = (idx as isize - RADIUS) as f64;
        let w = (-(d * d) / two_sigma_sq).exp();
        *val = w;
        sum += w;
    }
    for val in &mut k {
        *val /= sum;
    }
    k
}

fn to_luminance(img: &PngImage) -> Vec<f64> {
    let ch = img.channels();
    img.pixels
        .chunks_exact(ch)
        .map(|px| 0.299 * f64::from(px[0]) + 0.587 * f64::from(px[1]) + 0.114 * f64::from(px[2]))
        .collect()
}

fn convolve_separable_gaussian(plane: &[f64], width: usize, height: usize, kernel: &[f64; 11]) -> Vec<f64> {
    let mut horiz = vec![0.0_f64; width * height];
    for y in 0..height {
        let row_off = y * width;
        for x in 0..width {
            let mut acc = 0.0_f64;
            for (k_idx, &w) in kernel.iter().enumerate() {
                let dx = k_idx as isize - RADIUS;
                let sx = (x as isize + dx).clamp(0, (width - 1) as isize) as usize;
                acc += plane[row_off + sx] * w;
            }
            horiz[row_off + x] = acc;
        }
    }

    let mut out = vec![0.0_f64; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut acc = 0.0_f64;
            for (k_idx, &w) in kernel.iter().enumerate() {
                let dy = k_idx as isize - RADIUS;
                let sy = (y as isize + dy).clamp(0, (height - 1) as isize) as usize;
                acc += horiz[sy * width + x] * w;
            }
            out[y * width + x] = acc;
        }
    }
    out
}

/// Computes mean SSIM (`0.0..=1.0`) on Rec. 601 luminance using Wang et al. (2004)
/// `11×11` Gaussian window (`σ = 1.5`, `C1 = 6.5025`, `C2 = 58.5225`).
pub fn compute_ssim(cover: &PngImage, stego: &PngImage) -> Result<f64> {
    if cover.width != stego.width || cover.height != stego.height {
        return Err(RibbonError::InvalidInput(format!(
            "dimension mismatch: cover {}x{} vs stego {}x{}",
            cover.width, cover.height, stego.width, stego.height
        )));
    }
    if cover.width == 0 || cover.height == 0 {
        return Err(RibbonError::InvalidInput("empty image".into()));
    }

    let w = cover.width as usize;
    let h = cover.height as usize;
    let x = to_luminance(cover);
    let y = to_luminance(stego);
    let kernel = gaussian_kernel_11();

    let mu_x = convolve_separable_gaussian(&x, w, h, &kernel);
    let mu_y = convolve_separable_gaussian(&y, w, h, &kernel);

    let x_sq: Vec<f64> = x.iter().map(|&v| v * v).collect();
    let y_sq: Vec<f64> = y.iter().map(|&v| v * v).collect();
    let xy: Vec<f64> = x.iter().zip(y.iter()).map(|(&a, &b)| a * b).collect();

    let ex2 = convolve_separable_gaussian(&x_sq, w, h, &kernel);
    let ey2 = convolve_separable_gaussian(&y_sq, w, h, &kernel);
    let exy = convolve_separable_gaussian(&xy, w, h, &kernel);

    let mut total_ssim = 0.0_f64;
    for i in 0..x.len() {
        let mx = mu_x[i];
        let my = mu_y[i];
        let mx2 = mx * mx;
        let my2 = my * my;
        let mxy = mx * my;

        let sigma_x2 = (ex2[i] - mx2).max(0.0);
        let sigma_y2 = (ey2[i] - my2).max(0.0);
        let sigma_xy = exy[i] - mxy;

        let num = (2.0 * mxy + C1) * (2.0 * sigma_xy + C2);
        let den = (mx2 + my2 + C1) * (sigma_x2 + sigma_y2 + C2);
        total_ssim += num / den;
    }

    Ok(total_ssim / (x.len() as f64))
}

#[cfg(test)]
mod tests {
    use png::ColorType;
    use ribbon_core::carrier::png::PngImage;

    use super::compute_ssim;

    #[test]
    fn identical_images_score_1_and_perturbed_images_score_below_1() {
        let mut pixels = vec![0u8; 32 * 32 * 3];
        for (i, b) in pixels.iter_mut().enumerate() {
            *b = ((i * 19 + 7) % 256) as u8;
        }
        let cover = PngImage {
            width: 32,
            height: 32,
            color_type: ColorType::Rgb,
            pixels,
        };
        let same = compute_ssim(&cover, &cover).unwrap();
        assert!((same - 1.0).abs() < 1e-12);

        let mut stego = cover.clone();
        for b in stego.pixels.iter_mut().step_by(3) {
            *b = b.saturating_add(4);
        }
        let diff = compute_ssim(&cover, &stego).unwrap();
        assert!(diff < 1.0 && diff > 0.9, "ssim was {diff}");
    }
}
