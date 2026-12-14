//! Pure-Rust HILL (High-pass, Low-pass, Low-pass) spatial distortion cost map
//! (Li et al., ICIP 2014).

use crate::carrier::png::PngImage;

const EPSILON: f64 = 1e-10;

/// Computes per-byte HILL embedding distortion costs aligned with `img.pixels`.
///
/// Smooth regions receive high costs; noisy/textured regions receive low costs.
/// Alpha bytes and any pixel with `alpha == 0` receive `f64::INFINITY`.
#[must_use]
pub fn compute_hill_costs(img: &PngImage) -> Vec<f64> {
    let w = img.width as usize;
    let h = img.height as usize;
    let ch = img.channels();
    let mut costs = vec![f64::INFINITY; img.pixels.len()];
    if w == 0 || h == 0 || (ch != 3 && ch != 4) {
        return costs;
    }

    let mut plane = vec![0.0_f64; w * h];
    let mut abs_hp = vec![0.0_f64; w * h];

    for c in 0..3 {
        for (i, px) in img.pixels.chunks_exact(ch).enumerate() {
            plane[i] = f64::from(px[c]);
        }

        // 1. 3x3 high-pass residual |I * H|
        // H = [[-1, 2, -1], [2, -4, 2], [-1, 2, -1]]
        for y in 0..h {
            let ym1 = y.saturating_sub(1);
            let yp1 = (y + 1).min(h - 1);
            for x in 0..w {
                let xm1 = x.saturating_sub(1);
                let xp1 = (x + 1).min(w - 1);

                let v = -plane[ym1 * w + xm1]
                    + 2.0 * plane[ym1 * w + x]
                    - plane[ym1 * w + xp1]
                    + 2.0 * plane[y * w + xm1]
                    - 4.0 * plane[y * w + x]
                    + 2.0 * plane[y * w + xp1]
                    - plane[yp1 * w + xm1]
                    + 2.0 * plane[yp1 * w + x]
                    - plane[yp1 * w + xp1];
                abs_hp[y * w + x] = v.abs();
            }
        }

        // 2. First low-pass filter L1 (3x3 box average, radius = 1)
        let l1 = separable_box_blur(&abs_hp, w, h, 1);

        // 3. Element-wise reciprocal 1 / (L1 + eps)
        let inv: Vec<f64> = l1.into_iter().map(|v| 1.0 / (v + EPSILON)).collect();

        // 4. Second low-pass filter L2 (15x15 box average, radius = 7)
        let l2 = separable_box_blur(&inv, w, h, 7);

        for (px_idx, &rho) in l2.iter().enumerate() {
            if ch == 4 && img.pixels[px_idx * 4 + 3] == 0 {
                continue;
            }
            costs[px_idx * ch + c] = rho;
        }
    }

    costs
}

fn separable_box_blur(src: &[f64], w: usize, h: usize, radius: usize) -> Vec<f64> {
    let win = (2 * radius + 1) as f64;
    let r = radius as isize;
    let mut horiz = vec![0.0_f64; w * h];

    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut sum = 0.0_f64;
            for dx in -r..=r {
                let sx = (x as isize + dx).clamp(0, (w - 1) as isize) as usize;
                sum += src[row + sx];
            }
            horiz[row + x] = sum / win;
        }
    }

    let mut out = vec![0.0_f64; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0_f64;
            for dy in -r..=r {
                let sy = (y as isize + dy).clamp(0, (h - 1) as isize) as usize;
                sum += horiz[sy * w + x];
            }
            out[y * w + x] = sum / win;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use png::ColorType;

    use super::compute_hill_costs;
    use crate::carrier::png::PngImage;

    #[test]
    fn hill_assigns_lower_cost_to_textured_regions_than_flat_regions() {
        let w = 48u32;
        let h = 48u32;
        let mut pixels = vec![128u8; (w * h * 3) as usize];
        // Left half: completely flat (128). Right half: high-frequency texture.
        for y in 0..h as usize {
            for x in (w as usize / 2)..(w as usize) {
                let idx = (y * w as usize + x) * 3;
                let v = if (x + y) % 2 == 0 { 200u8 } else { 50u8 };
                pixels[idx] = v;
                pixels[idx + 1] = v;
                pixels[idx + 2] = v;
            }
        }
        let img = PngImage {
            width: w,
            height: h,
            color_type: ColorType::Rgb,
            pixels,
        };
        let costs = compute_hill_costs(&img);
        let flat_cost = costs[(24 * w as usize + 6) * 3];
        let textured_cost = costs[(24 * w as usize + 38) * 3];
        assert!(
            flat_cost > textured_cost * 100.0,
            "expected flat_cost ({flat_cost}) >> textured_cost ({textured_cost})"
        );
    }
}
