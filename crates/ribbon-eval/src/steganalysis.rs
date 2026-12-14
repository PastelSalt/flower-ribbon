//! Classical empirical steganalysis checks: Chi-Square PoV and RS Steganalysis.

use ribbon_core::carrier::png::PngImage;

/// Result of a Chi-Square Pair-of-Values (PoV) histogram test (Westfeld & Pfitzmann, 1999).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChiSquareResult {
    /// Chi-square test statistic summed over eligible `(2k, 2k+1)` pairs.
    pub chi_square: f64,
    /// Number of histogram pairs with sufficient expected counts (`df`).
    pub degrees_of_freedom: usize,
    /// Upper-tail p-value (`0.0..=1.0`). High p-value (~`1.0`) indicates PoV equalization
    /// typical of naive sequential/overwritten LSB embedding; natural or ±1-matched images
    /// typically yield low p-values on structured content.
    pub p_value: f64,
}

/// Result of Regular-Singular (RS) steganalysis (Fridrich, Goljan & Du, 2001).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RsResult {
    /// Estimated relative LSB embedding rate (`0.0..=1.0`).
    pub estimated_rate: f64,
    /// Fraction of Regular groups under mask `M = [0, 1, 1, 0]`.
    pub r_m: f64,
    /// Fraction of Singular groups under mask `M`.
    pub s_m: f64,
    /// Fraction of Regular groups under negative mask `-M`.
    pub r_neg_m: f64,
    /// Fraction of Singular groups under negative mask `-M`.
    pub s_neg_m: f64,
}

/// Computes the Chi-Square Pair-of-Values (PoV) test across RGB channels
/// (skipping `alpha == 0` pixels).
#[must_use]
pub fn compute_chi_square_pov(img: &PngImage) -> ChiSquareResult {
    let mut hist = [0u64; 256];
    let ch = img.channels();
    if ch == 3 {
        for &b in &img.pixels {
            hist[usize::from(b)] += 1;
        }
    } else if ch == 4 {
        for px in img.pixels.as_chunks::<4>().0 {
            if px[3] != 0 {
                hist[usize::from(px[0])] += 1;
                hist[usize::from(px[1])] += 1;
                hist[usize::from(px[2])] += 1;
            }
        }
    }

    let mut chi_sq = 0.0_f64;
    let mut df = 0usize;
    for k in 0..128 {
        let a = hist[2 * k] as f64;
        let b = hist[2 * k + 1] as f64;
        let expected = (a + b) * 0.5;
        if expected >= 5.0 {
            let diff = a - b;
            chi_sq += (diff * diff) / (2.0 * expected);
            df += 1;
        }
    }

    if df == 0 {
        for k in 0..128 {
            let a = hist[2 * k] as f64;
            let b = hist[2 * k + 1] as f64;
            let expected = (a + b) * 0.5;
            if expected > 0.0 {
                let diff = a - b;
                chi_sq += (diff * diff) / (2.0 * expected);
                df += 1;
            }
        }
    }

    let p_value = if df == 0 {
        1.0
    } else {
        upper_incomplete_gamma_q(df as f64 * 0.5, chi_sq * 0.5).clamp(0.0, 1.0)
    };

    ChiSquareResult {
        chi_square: chi_sq,
        degrees_of_freedom: df,
        p_value,
    }
}

/// Computes RS Steganalysis over `2×2` pixel blocks across RGB channels.
#[must_use]
pub fn compute_rs_analysis(img: &PngImage) -> RsResult {
    let w = img.width as usize;
    let h = img.height as usize;
    let ch = img.channels();
    if w < 2 || h < 2 || (ch != 3 && ch != 4) {
        return RsResult {
            estimated_rate: 0.0,
            r_m: 0.0,
            s_m: 0.0,
            r_neg_m: 0.0,
            s_neg_m: 0.0,
        };
    }

    let (r_m, s_m, r_neg_m, s_neg_m) = count_rs_fractions(img, false);
    let (r1_m, s1_m, r1_neg_m, s1_neg_m) = count_rs_fractions(img, true);

    let d0 = r_m - s_m;
    let dm0 = r_neg_m - s_neg_m;
    let d1 = r1_m - s1_m;
    let dm1 = r1_neg_m - s1_neg_m;

    let estimated_rate = solve_rs_rate(d0, dm0, d1, dm1);

    RsResult {
        estimated_rate,
        r_m,
        s_m,
        r_neg_m,
        s_neg_m,
    }
}

#[inline]
fn f1(v: u8) -> u8 {
    v ^ 1
}

#[inline]
fn f_neg1(v: u8) -> u8 {
    if v == 0 {
        0
    } else if v == 255 {
        255
    } else if v.is_multiple_of(2) {
        v - 1
    } else {
        v + 1
    }
}

#[inline]
fn smoothness(g: [u8; 4]) -> i32 {
    (i32::from(g[0]) - i32::from(g[1])).abs()
        + (i32::from(g[1]) - i32::from(g[3])).abs()
        + (i32::from(g[3]) - i32::from(g[2])).abs()
        + (i32::from(g[2]) - i32::from(g[0])).abs()
}

fn count_rs_fractions(img: &PngImage, pre_flip_lsb: bool) -> (f64, f64, f64, f64) {
    let w = img.width as usize;
    let h = img.height as usize;
    let ch = img.channels();

    let mut total: u64 = 0;
    let mut rm: u64 = 0;
    let mut sm: u64 = 0;
    let mut r_neg: u64 = 0;
    let mut s_neg: u64 = 0;

    let map_val = |v: u8| if pre_flip_lsb { f1(v) } else { v };

    for by in 0..(h / 2) {
        let y0 = by * 2;
        let y1 = y0 + 1;
        for bx in 0..(w / 2) {
            let x0 = bx * 2;
            let x1 = x0 + 1;
            let idx00 = (y0 * w + x0) * ch;
            let idx01 = (y0 * w + x1) * ch;
            let idx10 = (y1 * w + x0) * ch;
            let idx11 = (y1 * w + x1) * ch;

            if ch == 4
                && (img.pixels[idx00 + 3] == 0
                    || img.pixels[idx01 + 3] == 0
                    || img.pixels[idx10 + 3] == 0
                    || img.pixels[idx11 + 3] == 0)
            {
                continue;
            }

            for c in 0..3 {
                let g = [
                    map_val(img.pixels[idx00 + c]),
                    map_val(img.pixels[idx01 + c]),
                    map_val(img.pixels[idx10 + c]),
                    map_val(img.pixels[idx11 + c]),
                ];
                let base = smoothness(g);
                // Mask M = [0, 1, 1, 0]
                let gm = [g[0], f1(g[1]), f1(g[2]), g[3]];
                let sm_m = smoothness(gm);
                if sm_m > base {
                    rm += 1;
                } else if sm_m < base {
                    sm += 1;
                }

                // Mask -M = [0, -1, -1, 0]
                let g_neg = [g[0], f_neg1(g[1]), f_neg1(g[2]), g[3]];
                let sm_neg = smoothness(g_neg);
                if sm_neg > base {
                    r_neg += 1;
                } else if sm_neg < base {
                    s_neg += 1;
                }

                total += 1;
            }
        }
    }

    if total == 0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let t = total as f64;
    (rm as f64 / t, sm as f64 / t, r_neg as f64 / t, s_neg as f64 / t)
}

fn solve_rs_rate(d0: f64, dm0: f64, d1: f64, dm1: f64) -> f64 {
    let a = 2.0 * (d1 + d0);
    let b = dm0 - dm1 - d1 - 3.0 * d0;
    let c = d0 - dm0;

    let x = if a.abs() < 1e-12 {
        if b.abs() < 1e-12 { 0.0 } else { -c / b }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            0.0
        } else {
            let sqrt_d = disc.sqrt();
            let x1 = (-b + sqrt_d) / (2.0 * a);
            let x2 = (-b - sqrt_d) / (2.0 * a);
            if x1.abs() < x2.abs() { x1 } else { x2 }
        }
    };

    let denom = x - 0.5;
    if denom.abs() < 1e-12 {
        0.0
    } else {
        (x / denom).abs().clamp(0.0, 1.0)
    }
}

fn ln_gamma(z: f64) -> f64 {
    const COEFFS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if z < 0.5 {
        let sin_pi_z = (std::f64::consts::PI * z).sin();
        std::f64::consts::PI.ln() - sin_pi_z.abs().ln() - ln_gamma(1.0 - z)
    } else {
        let z = z - 1.0;
        let mut x = COEFFS[0];
        for (i, &c) in COEFFS.iter().enumerate().skip(1) {
            x += c / (z + i as f64);
        }
        let t = z + 7.5;
        0.5 * (2.0 * std::f64::consts::PI).ln() + (z + 0.5) * t.ln() - t + x.ln()
    }
}

fn upper_incomplete_gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x < a + 1.0 {
        // Series representation for P(a, x), return 1 - P(a, x)
        let gln = ln_gamma(a);
        let mut ap = a;
        let mut sum = 1.0 / a;
        let mut del = sum;
        for _ in 0..200 {
            ap += 1.0;
            del *= x / ap;
            sum += del;
            if del.abs() <= sum.abs() * 1e-14 {
                break;
            }
        }
        let p = sum * (-x + a * x.ln() - gln).exp();
        1.0 - p
    } else {
        // Lentz continued fraction for Q(a, x)
        let gln = ln_gamma(a);
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / 1e-30;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..=200 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < 1e-30 {
                d = 1e-30;
            }
            c = b + an / c;
            if c.abs() < 1e-30 {
                c = 1e-30;
            }
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() <= 1e-14 {
                break;
            }
        }
        (-x + a * x.ln() - gln).exp() * h
    }
}

#[cfg(test)]
mod tests {
    use png::ColorType;
    use ribbon_core::carrier::png::PngImage;

    use super::{compute_chi_square_pov, compute_rs_analysis};

    #[test]
    fn chi_square_distinguishes_equalized_lsb_from_skewed_pairs() {
        // Heavily skewed pairs (only even values -> strong PoV asymmetry -> p ≈ 0)
        let skewed = PngImage {
            width: 32,
            height: 32,
            color_type: ColorType::Rgb,
            pixels: (0..(32 * 32 * 3)).map(|i| (((i * 2) % 256) as u8) & !1).collect(),
        };
        let res_skewed = compute_chi_square_pov(&skewed);
        assert!(res_skewed.p_value < 0.01, "p was {}", res_skewed.p_value);

        // Equalized pairs (2k == 2k+1 -> p ≈ 1.0)
        let equalized = PngImage {
            width: 32,
            height: 32,
            color_type: ColorType::Rgb,
            pixels: (0..(32 * 32 * 3)).map(|i| (i % 256) as u8).collect(),
        };
        let res_eq = compute_chi_square_pov(&equalized);
        assert!(res_eq.p_value > 0.9, "p was {}", res_eq.p_value);
    }

    #[test]
    fn rs_analysis_produces_bounded_rate_on_smooth_gradient() {
        let mut pixels = Vec::with_capacity(64 * 64 * 3);
        for y in 0..64 {
            for x in 0..64 {
                let v = ((x + y) * 2).min(255) as u8;
                pixels.extend_from_slice(&[v, v, v]);
            }
        }
        let img = PngImage {
            width: 64,
            height: 64,
            color_type: ColorType::Rgb,
            pixels,
        };
        let rs = compute_rs_analysis(&img);
        assert!((0.0..=1.0).contains(&rs.estimated_rate));
        assert!(rs.estimated_rate < 0.1, "smooth gradient RS rate was {}", rs.estimated_rate);
    }
}
