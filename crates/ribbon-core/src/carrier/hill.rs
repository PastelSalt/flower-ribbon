//! Pure-Rust HILL (High-pass, Low-pass, Low-pass) spatial distortion cost map
//! (Li et al., ICIP 2014).

use crate::carrier::png::PngImage;

const EPSILON: f32 = 1e-10;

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
        plane.push(f32::from(px[channel]));
    }

    // 1. 3x3 high-pass residual |I * H|
    // H = [[-1, 2, -1], [2, -4, 2], [-1, 2, -1]]
    let mut buf_a = vec![0.0_f32; total];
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

    let mut horiz = vec![0.0_f32; total];
    let mut buf_b = vec![0.0_f32; total];

    // 2. First low-pass filter L1 (3x3 box average, radius = 1) -> writes into buf_b
    separable_box_blur_into(&buf_a, w, h, 1, &mut horiz, &mut buf_b);

    // 3. Element-wise reciprocal 1 / (L1 + eps) in-place in buf_b
    for v in &mut buf_b {
        *v = 1.0_f32 / (*v + EPSILON);
    }

    // 4. Second low-pass filter L2 (15x15 box average, radius = 7) -> writes into buf_a
    separable_box_blur_into(&buf_b, w, h, 7, &mut horiz, &mut buf_a);

    buf_a
}

fn separable_box_blur_into(
    src: &[f32],
    w: usize,
    h: usize,
    radius: usize,
    horiz: &mut [f32],
    out: &mut [f32],
) {
    let r = radius as isize;
    let inv_win = 1.0_f64 / ((2 * radius + 1) as f64);

    // Horizontal O(1) sliding-window pass with periodic reset and drop-edge exactness guard
    for y in 0..h {
        let srow = &src[y * w..(y + 1) * w];
        let hrow = &mut horiz[y * w..(y + 1) * w];
        let mut sum = 0.0_f64;
        for (x, slot) in hrow.iter_mut().enumerate() {
            let mut exact = x == 0 || x % 64 == 0;
            if !exact {
                let rem_val = f64::from(srow[(x as isize - r - 1).clamp(0, (w - 1) as isize) as usize]);
                let add_val = f64::from(srow[(x as isize + r).clamp(0, (w - 1) as isize) as usize]);
                sum = (sum + add_val - rem_val).max(0.0);
                // Guard against catastrophic cancellation when exiting high-cost flat (1e10) zones
                if rem_val > 0.0 && sum < rem_val * 1e-2 {
                    exact = true;
                }
            }
            if exact {
                sum = 0.0_f64;
                for dx in -r..=r {
                    let sx = (x as isize + dx).clamp(0, (w - 1) as isize) as usize;
                    sum += f64::from(srow[sx]);
                }
            }
            *slot = (sum * inv_win) as f32;
        }
    }

    // Vertical O(1) sequential row-major sliding-window pass with periodic reset and drop-edge guard
    let mut col_sum = vec![0.0_f64; w];
    for y in 0..h {
        if y == 0 || y % 64 == 0 {
            col_sum.fill(0.0);
            for dy in -r..=r {
                let sy = (y as isize + dy).clamp(0, (h - 1) as isize) as usize;
                let srow = &horiz[sy * w..(sy + 1) * w];
                for (acc, &val) in col_sum.iter_mut().zip(srow.iter()) {
                    *acc += f64::from(val);
                }
            }
        } else {
            let rem_y = (y as isize - r - 1).clamp(0, (h - 1) as isize) as usize;
            let add_y = (y as isize + r).clamp(0, (h - 1) as isize) as usize;
            let rem_row = &horiz[rem_y * w..(rem_y + 1) * w];
            let add_row = &horiz[add_y * w..(add_y + 1) * w];
            for (x, (acc, (&add_v, &rem_v))) in
                col_sum.iter_mut().zip(add_row.iter().zip(rem_row.iter())).enumerate()
            {
                let rem_f = f64::from(rem_v);
                *acc = (*acc + f64::from(add_v) - rem_f).max(0.0);
                if rem_f > 0.0 && *acc < rem_f * 1e-2 {
                    let mut exact = 0.0_f64;
                    for dy in -r..=r {
                        let sy = (y as isize + dy).clamp(0, (h - 1) as isize) as usize;
                        exact += f64::from(horiz[sy * w + x]);
                    }
                    *acc = exact;
                }
            }
        }
        let orow = &mut out[y * w..(y + 1) * w];
        for (dst, &acc) in orow.iter_mut().zip(col_sum.iter()) {
            *dst = (acc * inv_win) as f32;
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

    #[test]
    fn hill_o1_sliding_blur_matches_naive_reference_across_flat_and_textured_zones() {
        let w = 64u32;
        let h = 80u32;
        let mut pixels = vec![120u8; (w * h * 3) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let idx = (y * w as usize + x) * 3;
                if (24..48).contains(&y) && (16..48).contains(&x) {
                    let c = if (x + y) % 2 == 0 { 220u8 } else { 40u8 };
                    pixels[idx] = c;
                    pixels[idx + 1] = c.saturating_sub(15);
                    pixels[idx + 2] = c.saturating_add(10);
                } else if y >= 56 {
                    pixels[idx] = ((x * 3 + y * 5) % 251) as u8;
                    pixels[idx + 1] = ((x * 7 + y) % 239) as u8;
                    pixels[idx + 2] = ((x + y * 11) % 241) as u8;
                }
            }
        }
        let img = PngImage {
            width: w,
            height: h,
            color_type: ColorType::Rgb,
            pixels: pixels.clone(),
        };
        let fast = super::compute_hill_costs_f32(&img);

        let naive_blur = |src: &[f64], r: isize| -> Vec<f64> {
            let wu = w as usize;
            let hu = h as usize;
            let norm = ((2 * r + 1) * (2 * r + 1)) as f64;
            let mut out = vec![0.0_f64; wu * hu];
            for y in 0..hu {
                for x in 0..wu {
                    let mut s = 0.0_f64;
                    for dy in -r..=r {
                        let sy = (y as isize + dy).clamp(0, hu as isize - 1) as usize;
                        for dx in -r..=r {
                            let sx = (x as isize + dx).clamp(0, wu as isize - 1) as usize;
                            s += src[sy * wu + sx];
                        }
                    }
                    out[y * wu + x] = s / norm;
                }
            }
            out
        };

        let wu = w as usize;
        let hu = h as usize;
        for ch_idx in 0..3 {
            let plane: Vec<f64> = pixels.as_chunks::<3>().0.iter().map(|p| f64::from(p[ch_idx])).collect();
            let mut hp = vec![0.0_f64; wu * hu];
            for y in 0..hu {
                let ym1 = y.saturating_sub(1);
                let yp1 = (y + 1).min(hu - 1);
                for x in 0..wu {
                    let xm1 = x.saturating_sub(1);
                    let xp1 = (x + 1).min(wu - 1);
                    let v = -plane[ym1 * wu + xm1] + 2.0 * plane[ym1 * wu + x] - plane[ym1 * wu + xp1]
                        + 2.0 * plane[y * wu + xm1] - 4.0 * plane[y * wu + x] + 2.0 * plane[y * wu + xp1]
                        - plane[yp1 * wu + xm1] + 2.0 * plane[yp1 * wu + x] - plane[yp1 * wu + xp1];
                    hp[y * wu + x] = v.abs();
                }
            }
            let l1 = naive_blur(&hp, 1);
            let recip: Vec<f64> = l1.into_iter().map(|v| 1.0 / (v + 1e-10)).collect();
            let expected = naive_blur(&recip, 7);
            for (i, &exp) in expected.iter().enumerate() {
                let got = f64::from(fast[i * 3 + ch_idx]);
                let rel = (got - exp).abs() / exp.max(1e-6);
                assert!(
                    rel < 1e-4,
                    "HILL mismatch at ch={ch_idx} px={i}: got={got}, exp={exp}, rel={rel}"
                );
            }
        }
    }
}
