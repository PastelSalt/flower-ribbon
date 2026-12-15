//! Pure-Rust HILL (High-pass, Low-pass, Low-pass) spatial distortion cost map
//! (Li et al., ICIP 2014).

use crate::carrier::png::PngImage;

const EPSILON: f64 = 1e-10;

/// Computes per-byte HILL embedding distortion costs aligned with `img.pixels` (`f64`).
///
/// Smooth regions receive high costs; noisy/textured regions receive low costs.
/// Alpha bytes and any pixel with `alpha == 0` receive `f64::INFINITY`.
#[must_use]
pub fn compute_hill_costs(img: &PngImage) -> Vec<f64> {
    compute_hill_costs_f32(img)
        .into_iter()
        .map(f64::from)
        .collect()
}

/// Computes compact `f32` per-byte HILL embedding distortion costs concurrently across RGB channels.
#[must_use]
pub fn compute_hill_costs_f32(img: &PngImage) -> Vec<f32> {
    let w = img.width as usize;
    let h = img.height as usize;
    let ch = img.channels();
    let mut costs = vec![f32::INFINITY; img.pixels.len()];
    if w == 0 || h == 0 || (ch != 3 && ch != 4) {
        return costs;
    }

    let planes: [Vec<f32>; 3] = std::thread::scope(|s| {
        let pixels = &img.pixels;
        let h0 = s.spawn(move || compute_hill_channel(pixels, w, h, ch, 0));
        let h1 = s.spawn(move || compute_hill_channel(pixels, w, h, ch, 1));
        let h2 = s.spawn(move || compute_hill_channel(pixels, w, h, ch, 2));
        [
            h0.join().expect("HILL channel 0 panicked"),
            h1.join().expect("HILL channel 1 panicked"),
            h2.join().expect("HILL channel 2 panicked"),
        ]
    });

    for px_idx in 0..(w * h) {
        if ch == 4 && img.pixels[px_idx * 4 + 3] == 0 {
            continue;
        }
        let base = px_idx * ch;
        costs[base] = planes[0][px_idx];
        costs[base + 1] = planes[1][px_idx];
        costs[base + 2] = planes[2][px_idx];
    }

    costs
}

fn compute_hill_channel(pixels: &[u8], w: usize, h: usize, ch: usize, channel: usize) -> Vec<f32> {
    let total = w * h;
    let mut plane = Vec::with_capacity(total);
    for px in pixels.chunks_exact(ch) {
        plane.push(f64::from(px[channel]));
    }

    // 1. 3x3 high-pass residual |I * H|
    // H = [[-1, 2, -1], [2, -4, 2], [-1, 2, -1]]
    let mut buf_a = vec![0.0_f64; total];
    for y in 0..h {
        let ym1 = y.saturating_sub(1);
        let yp1 = (y + 1).min(h - 1);
        let r0 = &plane[ym1 * w..(ym1 + 1) * w];
        let r1 = &plane[y * w..(y + 1) * w];
        let r2 = &plane[yp1 * w..(yp1 + 1) * w];
        let dst = &mut buf_a[y * w..(y + 1) * w];
        for x in 0..w {
            let xm1 = x.saturating_sub(1);
            let xp1 = (x + 1).min(w - 1);
            let v = -r0[xm1] + 2.0 * r0[x] - r0[xp1]
                + 2.0 * r1[xm1] - 4.0 * r1[x] + 2.0 * r1[xp1]
                - r2[xm1] + 2.0 * r2[x] - r2[xp1];
            dst[x] = v.abs();
        }
    }

    let mut horiz = vec![0.0_f64; total];
    let mut buf_b = vec![0.0_f64; total];

    // 2. First low-pass filter L1 (3x3 box average, radius = 1) -> writes into buf_b
    separable_box_blur_into(&buf_a, w, h, 1, &mut horiz, &mut buf_b);

    // 3. Element-wise reciprocal 1 / (L1 + eps) in-place in buf_b
    for v in &mut buf_b {
        *v = 1.0 / (*v + EPSILON);
    }

    // 4. Second low-pass filter L2 (15x15 box average, radius = 7) -> writes into buf_a
    separable_box_blur_into(&buf_b, w, h, 7, &mut horiz, &mut buf_a);

    buf_a.into_iter().map(|v| v as f32).collect()
}

fn separable_box_blur_into(
    src: &[f64],
    w: usize,
    h: usize,
    radius: usize,
    horiz: &mut [f64],
    out: &mut [f64],
) {
    let inv_win = 1.0_f64 / ((2 * radius + 1) as f64);

    // Horizontal pass: handle border clamping outside fast interior loop
    for y in 0..h {
        let srow = &src[y * w..(y + 1) * w];
        let hrow = &mut horiz[y * w..(y + 1) * w];
        if w > 2 * radius {
            for (x, slot) in hrow.iter_mut().enumerate().take(radius) {
                let mut sum = 0.0_f64;
                for dx in -(radius as isize)..=(radius as isize) {
                    let sx = (x as isize + dx).clamp(0, (w - 1) as isize) as usize;
                    sum += srow[sx];
                }
                *slot = sum * inv_win;
            }
            for x in radius..(w - radius) {
                let mut sum = 0.0_f64;
                for &val in &srow[(x - radius)..=(x + radius)] {
                    sum += val;
                }
                hrow[x] = sum * inv_win;
            }
            for (x, slot) in hrow.iter_mut().enumerate().skip(w - radius) {
                let mut sum = 0.0_f64;
                for dx in -(radius as isize)..=(radius as isize) {
                    let sx = (x as isize + dx).clamp(0, (w - 1) as isize) as usize;
                    sum += srow[sx];
                }
                *slot = sum * inv_win;
            }
        } else {
            for (x, slot) in hrow.iter_mut().enumerate() {
                let mut sum = 0.0_f64;
                for dx in -(radius as isize)..=(radius as isize) {
                    let sx = (x as isize + dx).clamp(0, (w - 1) as isize) as usize;
                    sum += srow[sx];
                }
                *slot = sum * inv_win;
            }
        }
    }

    // Vertical pass: sequential row-major summation (zero column-stride cache misses)
    let r = radius as isize;
    for y in 0..h {
        let orow = &mut out[y * w..(y + 1) * w];
        orow.fill(0.0);
        for dy in -r..=r {
            let sy = (y as isize + dy).clamp(0, (h - 1) as isize) as usize;
            let srow = &horiz[sy * w..(sy + 1) * w];
            for (dst, &val) in orow.iter_mut().zip(srow.iter()) {
                *dst += val;
            }
        }
        for dst in orow.iter_mut() {
            *dst *= inv_win;
        }
    }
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
