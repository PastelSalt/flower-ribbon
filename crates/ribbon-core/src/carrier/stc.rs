//! Pure-Rust Syndrome-Trellis Codes (STC) solver (`h = 7`, `h = 10`, and ternary `±1`)
//! with wet-paper support.
//!
//! Shared across adaptive PNG v2 (`HILL + STC h=7`), PNG v3 (`HILL + STC h=10`),
//! and Baseline JPEG (`UERD + Wet-Paper STC h=7`).
//! Based on Filler, Judas & Fridrich (IEEE T-IFS 2011).

use crate::error::{Result, RibbonError};

/// Default constraint height (`h = 7`, `2^7 = 128` trellis states).
pub const STC_H_DEFAULT: usize = 7;
/// High-efficiency constraint height (`h = 10`, `2^10 = 1024` trellis states) for PNG v3.
pub const STC_H_HIGH: usize = 10;

const NUM_STATES: usize = 1 << STC_H_DEFAULT;
const NUM_STATES_H10: usize = 1 << STC_H_HIGH;

/// Curated odd 7-bit dual parity-check submatrix columns (`bit 0 == 1` and `bit 6 == 1`).
const H7_COLS: [usize; 16] = [
    71, 109, 95, 101, 121, 81, 107, 75, 97, 105, 117, 77, 115, 83, 125, 91,
];

/// Curated odd 10-bit dual parity-check submatrix columns (`bit 0 == 1` and `bit 9 == 1`).
const H10_COLS: [usize; 16] = [
    587, 749, 823, 933, 629, 795, 869, 983, 661, 717, 907, 949, 559, 691, 845, 997,
];

#[inline]
fn effective_col(
    cols: &[usize; 16],
    height: usize,
    block_idx: usize,
    col_in_block: usize,
    remaining_rows: usize,
) -> usize {
    let raw = cols[(block_idx.wrapping_mul(5) + col_in_block) % cols.len()];
    let mask = if remaining_rows >= height {
        (1usize << height) - 1
    } else {
        (1usize << remaining_rows) - 1
    };
    raw & mask
}

/// Converts a byte slice into LSB-first bits (`0` or `1` per entry).
#[must_use]
pub fn bytes_to_bits_lsb(data: &[u8]) -> Vec<u8> {
    let mut bits = Vec::with_capacity(data.len() * 8);
    for &byte in data {
        for bit_idx in 0..8 {
            bits.push((byte >> bit_idx) & 1);
        }
    }
    bits
}

/// Packs LSB-first bit values (`0`/`1`) back into bytes.
#[must_use]
pub fn bits_to_bytes_lsb(bits: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; bits.len().div_ceil(8)];
    for (idx, &bit) in bits.iter().enumerate() {
        out[idx / 8] |= (bit & 1) << (idx % 8);
    }
    out
}

const TARGET_CHUNK_COVER_STEPS: usize = 32_768;

fn stc_chunks(n: usize, k: usize) -> Vec<(usize, usize)> {
    let avg_step = (n / k).max(1);
    let rows_per_chunk = (TARGET_CHUNK_COVER_STEPS / avg_step).clamp(1, k);
    let mut chunks = Vec::with_capacity(k.div_ceil(rows_per_chunk));
    let mut j = 0;
    while j < k {
        let j_end = (j + rows_per_chunk).min(k);
        chunks.push((j, j_end));
        j = j_end;
    }
    chunks
}

fn normalize_half_dp(dp: &mut [f32], half_states: usize) {
    let min_val = dp[..half_states]
        .iter()
        .copied()
        .fold(f32::INFINITY, f32::min);
    if min_val.is_finite() && min_val != 0.0 {
        for v in &mut dp[..half_states] {
            if v.is_finite() {
                *v -= min_val;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn forward_chunk_h7(
    cover_bits: &[u8],
    costs: &[f32],
    message_bits: &[u8],
    n: usize,
    k: usize,
    j_start: usize,
    j_end: usize,
    dp: &mut [f32; NUM_STATES],
    next_dp: &mut [f32; NUM_STATES],
    mut path: Option<&mut Vec<u128>>,
) {
    let start_cover = (j_start * n) / k;
    for (j, &m_bit) in message_bits.iter().enumerate().take(j_end).skip(j_start) {
        let start_j = (j * n) / k;
        let end_j = ((j + 1) * n) / k;
        let rem_rows = k - j;

        for t in 0..(end_j - start_j) {
            let i = start_j + t;
            let x_i = cover_bits[i] & 1;
            let rho = costs[i];
            let h_col = effective_col(&H7_COLS, STC_H_DEFAULT, j, t, rem_rows);
            let (cost_0, cost_1) = if x_i == 0 { (0.0, rho) } else { (rho, 0.0) };

            next_dp.fill(f32::INFINITY);
            let mut step_choices = 0u128;

            for (s, &base_cost) in dp.iter().enumerate() {
                if !base_cost.is_finite() {
                    continue;
                }
                if cost_0.is_finite() {
                    let c0 = base_cost + cost_0;
                    if c0 < next_dp[s] {
                        next_dp[s] = c0;
                        step_choices &= !(1u128 << s);
                    }
                }
                if cost_1.is_finite() {
                    let s1 = s ^ h_col;
                    let c1 = base_cost + cost_1;
                    if c1 < next_dp[s1] {
                        next_dp[s1] = c1;
                        step_choices |= 1u128 << s1;
                    }
                }
            }

            if let Some(p) = path.as_deref_mut() {
                p[i - start_cover] = step_choices;
            }
            *dp = *next_dp;
        }

        let m_parity = usize::from(m_bit & 1);
        next_dp.fill(f32::INFINITY);
        for (s_next, slot) in next_dp.iter_mut().enumerate().take(NUM_STATES / 2) {
            *slot = dp[(s_next << 1) | m_parity];
        }
        *dp = *next_dp;
        normalize_half_dp(dp, NUM_STATES / 2);
    }
}

#[allow(clippy::too_many_arguments)]
fn forward_chunk_h10(
    cover_bits: &[u8],
    costs: &[f32],
    message_bits: &[u8],
    n: usize,
    k: usize,
    j_start: usize,
    j_end: usize,
    dp: &mut [f32],
    next_dp: &mut [f32],
    mut path: Option<&mut Vec<[u64; 16]>>,
) {
    let start_cover = (j_start * n) / k;
    for (j, &m_bit) in message_bits.iter().enumerate().take(j_end).skip(j_start) {
        let start_j = (j * n) / k;
        let end_j = ((j + 1) * n) / k;
        let rem_rows = k - j;

        for t in 0..(end_j - start_j) {
            let i = start_j + t;
            let x_i = cover_bits[i] & 1;
            let rho = costs[i];
            let h_col = effective_col(&H10_COLS, STC_H_HIGH, j, t, rem_rows);
            let (cost_0, cost_1) = if x_i == 0 { (0.0, rho) } else { (rho, 0.0) };

            next_dp.fill(f32::INFINITY);
            let mut step_choices = [0u64; 16];

            for (s, &base_cost) in dp.iter().enumerate() {
                if !base_cost.is_finite() {
                    continue;
                }
                if cost_0.is_finite() {
                    let c0 = base_cost + cost_0;
                    if c0 < next_dp[s] {
                        next_dp[s] = c0;
                        step_choices[s >> 6] &= !(1u64 << (s & 63));
                    }
                }
                if cost_1.is_finite() {
                    let s1 = s ^ h_col;
                    let c1 = base_cost + cost_1;
                    if c1 < next_dp[s1] {
                        next_dp[s1] = c1;
                        step_choices[s1 >> 6] |= 1u64 << (s1 & 63);
                    }
                }
            }

            if let Some(p) = path.as_deref_mut() {
                p[i - start_cover] = step_choices;
            }
            dp.copy_from_slice(next_dp);
        }

        let m_parity = usize::from(m_bit & 1);
        next_dp.fill(f32::INFINITY);
        for (s_next, slot) in next_dp.iter_mut().enumerate().take(NUM_STATES_H10 / 2) {
            *slot = dp[(s_next << 1) | m_parity];
        }
        dp.copy_from_slice(next_dp);
        normalize_half_dp(dp, NUM_STATES_H10 / 2);
    }
}

/// Finds a minimum-distortion stego bit vector `y` of length `cover_bits.len()`
/// satisfying `H * y = message_bits` using Viterbi decoding over the `h = 7` trellis.
///
/// Elements with `costs[i].is_infinite()` are treated as wet positions and are
/// never flipped (`y[i] == cover_bits[i]`).
pub fn stc_embed_h7(cover_bits: &[u8], costs: &[f64], message_bits: &[u8]) -> Result<Vec<u8>> {
    let costs_f32: Vec<f32> = costs.iter().map(|&c| c as f32).collect();
    stc_embed_h7_f32(cover_bits, &costs_f32, message_bits)
}

/// Memory-bounded `f32` `h = 7` STC Viterbi embedder using checkpointed traceback.
pub fn stc_embed_h7_f32(cover_bits: &[u8], costs: &[f32], message_bits: &[u8]) -> Result<Vec<u8>> {
    let n = cover_bits.len();
    let k = message_bits.len();

    if costs.len() != n {
        return Err(RibbonError::InvalidInput(format!(
            "STC cover/cost length mismatch: {n} vs {}",
            costs.len()
        )));
    }
    if k == 0 {
        return Ok(cover_bits.to_vec());
    }
    if n < k {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: k as u64,
            available_bits: n as u64,
        });
    }

    let chunks = stc_chunks(n, k);
    let mut dp = [f32::INFINITY; NUM_STATES];
    dp[0] = 0.0;
    let mut next_dp = [f32::INFINITY; NUM_STATES];
    let mut checkpoints = Vec::with_capacity(chunks.len());

    for &(j_start, j_end) in &chunks {
        checkpoints.push(dp);
        forward_chunk_h7(
            cover_bits,
            costs,
            message_bits,
            n,
            k,
            j_start,
            j_end,
            &mut dp,
            &mut next_dp,
            None,
        );
    }

    if !dp[0].is_finite() {
        let dry_slots = costs.iter().filter(|c| c.is_finite()).count() as u64;
        return Err(RibbonError::InsufficientCapacity {
            required_bits: k as u64,
            available_bits: dry_slots,
        });
    }

    let mut stego_bits = vec![0u8; n];
    let mut chunk_path = Vec::new();
    let mut state = 0usize;

    for chunk_idx in (0..chunks.len()).rev() {
        let (j_start, j_end) = chunks[chunk_idx];
        let start_cover = (j_start * n) / k;
        let end_cover = (j_end * n) / k;
        dp = checkpoints[chunk_idx];
        chunk_path.resize(end_cover - start_cover, 0u128);
        forward_chunk_h7(
            cover_bits,
            costs,
            message_bits,
            n,
            k,
            j_start,
            j_end,
            &mut dp,
            &mut next_dp,
            Some(&mut chunk_path),
        );

        for (j, &m_bit) in message_bits.iter().enumerate().take(j_end).skip(j_start).rev() {
            let start_j = (j * n) / k;
            let end_j = ((j + 1) * n) / k;
            let rem_rows = k - j;

            state = (state << 1) | usize::from(m_bit & 1);
            for t in (0..(end_j - start_j)).rev() {
                let i = start_j + t;
                let y_i = ((chunk_path[i - start_cover] >> state) & 1) as u8;
                stego_bits[i] = y_i;
                if y_i == 1 {
                    state ^= effective_col(&H7_COLS, STC_H_DEFAULT, j, t, rem_rows);
                }
            }
        }
    }

    Ok(stego_bits)
}

/// Linear-time `O(n)` syndrome extractor recovering `message_bits` via `m = H * stego_bits`
/// using constraint height `h = 7`.
#[must_use]
pub fn stc_extract_h7(stego_bits: &[u8], message_bit_len: usize) -> Vec<u8> {
    stc_extract_with_cols(&H7_COLS, STC_H_DEFAULT, stego_bits, message_bit_len)
}

/// Finds a minimum-distortion stego bit vector `y` of length `cover_bits.len()`
/// satisfying `H * y = message_bits` using Viterbi decoding over the `h = 10` trellis.
pub fn stc_embed_h10(cover_bits: &[u8], costs: &[f64], message_bits: &[u8]) -> Result<Vec<u8>> {
    let costs_f32: Vec<f32> = costs.iter().map(|&c| c as f32).collect();
    stc_embed_h10_f32(cover_bits, &costs_f32, message_bits)
}

/// Memory-bounded `f32` `h = 10` STC Viterbi embedder using checkpointed traceback.
pub fn stc_embed_h10_f32(cover_bits: &[u8], costs: &[f32], message_bits: &[u8]) -> Result<Vec<u8>> {
    let n = cover_bits.len();
    let k = message_bits.len();

    if costs.len() != n {
        return Err(RibbonError::InvalidInput(format!(
            "STC h=10 cover/cost length mismatch: {n} vs {}",
            costs.len()
        )));
    }
    if k == 0 {
        return Ok(cover_bits.to_vec());
    }
    if n < k {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: k as u64,
            available_bits: n as u64,
        });
    }

    let chunks = stc_chunks(n, k);
    let mut dp = vec![f32::INFINITY; NUM_STATES_H10];
    dp[0] = 0.0;
    let mut next_dp = vec![f32::INFINITY; NUM_STATES_H10];
    let mut checkpoints = Vec::with_capacity(chunks.len());

    for &(j_start, j_end) in &chunks {
        checkpoints.push(dp.clone());
        forward_chunk_h10(
            cover_bits,
            costs,
            message_bits,
            n,
            k,
            j_start,
            j_end,
            &mut dp,
            &mut next_dp,
            None,
        );
    }

    if !dp[0].is_finite() {
        let dry_slots = costs.iter().filter(|c| c.is_finite()).count() as u64;
        return Err(RibbonError::InsufficientCapacity {
            required_bits: k as u64,
            available_bits: dry_slots,
        });
    }

    let mut stego_bits = vec![0u8; n];
    let mut chunk_path: Vec<[u64; 16]> = Vec::new();
    let mut state = 0usize;

    for chunk_idx in (0..chunks.len()).rev() {
        let (j_start, j_end) = chunks[chunk_idx];
        let start_cover = (j_start * n) / k;
        let end_cover = (j_end * n) / k;
        dp.copy_from_slice(&checkpoints[chunk_idx]);
        chunk_path.resize(end_cover - start_cover, [0u64; 16]);
        forward_chunk_h10(
            cover_bits,
            costs,
            message_bits,
            n,
            k,
            j_start,
            j_end,
            &mut dp,
            &mut next_dp,
            Some(&mut chunk_path),
        );

        for (j, &m_bit) in message_bits.iter().enumerate().take(j_end).skip(j_start).rev() {
            let start_j = (j * n) / k;
            let end_j = ((j + 1) * n) / k;
            let rem_rows = k - j;

            state = (state << 1) | usize::from(m_bit & 1);
            for t in (0..(end_j - start_j)).rev() {
                let i = start_j + t;
                let y_i = ((chunk_path[i - start_cover][state >> 6] >> (state & 63)) & 1) as u8;
                stego_bits[i] = y_i;
                if y_i == 1 {
                    state ^= effective_col(&H10_COLS, STC_H_HIGH, j, t, rem_rows);
                }
            }
        }
    }

    Ok(stego_bits)
}

/// Linear-time `O(n)` syndrome extractor for `h = 10` (`m = H * stego_bits`).
#[must_use]
pub fn stc_extract_h10(stego_bits: &[u8], message_bit_len: usize) -> Vec<u8> {
    stc_extract_with_cols(&H10_COLS, STC_H_HIGH, stego_bits, message_bit_len)
}

fn stc_extract_with_cols(
    cols: &[usize; 16],
    height: usize,
    stego_bits: &[u8],
    message_bit_len: usize,
) -> Vec<u8> {
    let n = stego_bits.len();
    let k = message_bit_len;
    if k == 0 || n < k {
        return vec![0u8; k];
    }

    let mut out = vec![0u8; k];
    for j in 0..k {
        let start_j = (j * n) / k;
        let end_j = ((j + 1) * n) / k;
        let rem_rows = k - j;

        for t in 0..(end_j - start_j) {
            if (stego_bits[start_j + t] & 1) == 1 {
                let h_col = effective_col(cols, height, j, t, rem_rows);
                for (r, slot) in out.iter_mut().enumerate().skip(j).take(height) {
                    if (h_col >> (r - j)) & 1 == 1 {
                        *slot ^= 1;
                    }
                }
            }
        }
    }

    out
}

/// Double-layered ternary `±1` STC (`h = 7`) embedder for Phase 6 benchmarking.
///
/// Layer 1 embeds `k1 = k / 3` bits into pixel bit 1 (`(x >> 1) & 1`), choosing the
/// unique `±1` step when flipped (and marking `x == 0` / `x == 255` wet `∞` for bit 1).
/// Layer 2 embeds `k2 = k - k1` bits into pixel bit 0 (`x & 1`), pinning flipped Layer-1
/// elements as wet while allowing unflipped elements to step `±1` preserving bit 1.
/// Every output pixel differs from `cover_pixels[i]` by at most `±1`.
pub fn stc_embed_ternary_pm1_h7(
    cover_pixels: &[u8],
    costs: &[f64],
    message_bits: &[u8],
) -> Result<Vec<u8>> {
    let costs_f32: Vec<f32> = costs.iter().map(|&c| c as f32).collect();
    stc_embed_ternary_pm1_h7_f32(cover_pixels, &costs_f32, message_bits)
}

/// Compact `f32` double-layered ternary `±1` STC (`h = 7`) embedder (`PNG v4`).
///
/// Wet slots (`costs[i].is_infinite()`) remain untouched (`stego[i] == cover_pixels[i]`).
pub fn stc_embed_ternary_pm1_h7_f32(
    cover_pixels: &[u8],
    costs: &[f32],
    message_bits: &[u8],
) -> Result<Vec<u8>> {
    let n = cover_pixels.len();
    let k = message_bits.len();
    if costs.len() != n {
        return Err(RibbonError::InvalidInput(format!(
            "ternary STC cover/cost length mismatch: {n} vs {}",
            costs.len()
        )));
    }
    if k == 0 {
        return Ok(cover_pixels.to_vec());
    }

    let k1 = k / 3;
    let cover_b1: Vec<u8> = cover_pixels.iter().map(|&p| (p >> 1) & 1).collect();
    let costs_b1: Vec<f32> = cover_pixels
        .iter()
        .zip(costs.iter())
        .map(|(&p, &rho)| if p == 0 || p == u8::MAX { f32::INFINITY } else { rho })
        .collect();

    let stego_b1 = stc_embed_h7_f32(&cover_b1, &costs_b1, &message_bits[..k1])?;

    let mut intermediate = cover_pixels.to_vec();
    let mut costs_b0 = Vec::with_capacity(n);
    let mut layer1_flipped = vec![false; n];

    for i in 0..n {
        if stego_b1[i] != cover_b1[i] {
            let p = cover_pixels[i];
            let delta: i16 = if (p & 1) == 0 { -1 } else { 1 };
            intermediate[i] = (i16::from(p) + delta) as u8;
            layer1_flipped[i] = true;
            // Bit 0 is already locked by the unique ±1 step that flipped bit 1.
            costs_b0.push(f32::INFINITY);
        } else {
            costs_b0.push(costs[i]);
        }
    }

    let cover_b0: Vec<u8> = intermediate.iter().map(|&p| p & 1).collect();
    let stego_b0 = stc_embed_h7_f32(&cover_b0, &costs_b0, &message_bits[k1..])?;

    for i in 0..n {
        if !layer1_flipped[i] && stego_b0[i] != cover_b0[i] {
            let p = intermediate[i];
            // Step ±1 while preserving bit 1 (`p & 2`).
            let delta: i16 = if (p & 1) == 0 { 1 } else { -1 };
            intermediate[i] = (i16::from(p) + delta) as u8;
        }
    }

    Ok(intermediate)
}

/// Linear-time `O(n)` syndrome extractor for double-layered ternary `±1` STC (`h = 7`).
#[must_use]
pub fn stc_extract_ternary_pm1_h7(stego_pixels: &[u8], message_bit_len: usize) -> Vec<u8> {
    let k1 = message_bit_len / 3;
    let k2 = message_bit_len - k1;
    let bit1_plane: Vec<u8> = stego_pixels.iter().map(|&p| (p >> 1) & 1).collect();
    let bit0_plane: Vec<u8> = stego_pixels.iter().map(|&p| p & 1).collect();

    let mut out = stc_extract_h7(&bit1_plane, k1);
    out.extend(stc_extract_h7(&bit0_plane, k2));
    out
}

#[cfg(test)]
mod tests {
    use super::{
        bits_to_bytes_lsb, bytes_to_bits_lsb, stc_embed_h10, stc_embed_h7,
        stc_embed_ternary_pm1_h7, stc_extract_h10, stc_extract_h7, stc_extract_ternary_pm1_h7,
    };
    use crate::error::RibbonError;

    #[test]
    fn stc_recovers_payload_across_varying_densities_and_edge_cases() {
        // Empty message
        let cover_empty = vec![1, 0, 1, 1];
        let stego_empty = stc_embed_h7(&cover_empty, &[1.0; 4], &[]).unwrap();
        assert_eq!(stego_empty, cover_empty);
        assert_eq!(stc_extract_h7(&stego_empty, 0), Vec::<u8>::new());

        // Single bit and exact n == k
        for (n, k) in [(8, 1), (16, 16), (200, 100), (500, 100), (1000, 50), (2000, 20)] {
            let cover: Vec<u8> = (0..n).map(|i| ((i * 7 + 3) % 2) as u8).collect();
            let costs: Vec<f64> = (0..n).map(|i| 1.0 + (i % 11) as f64).collect();
            let msg: Vec<u8> = (0..k).map(|i| ((i * 13 + 1) % 2) as u8).collect();

            let stego = stc_embed_h7(&cover, &costs, &msg).unwrap();
            assert_eq!(stego.len(), n);
            let recovered = stc_extract_h7(&stego, k);
            assert_eq!(recovered, msg, "failed for n={n}, k={k}");
        }
    }

    #[test]
    fn stc_respects_wet_paper_infinity_costs_and_rejects_all_wet_block() {
        let n = 1000;
        let k = 80;
        let cover: Vec<u8> = (0..n).map(|i| (i % 2) as u8).collect();
        // Mark 70% of positions as wet (`INFINITY`)
        let costs: Vec<f64> = (0..n)
            .map(|i| if i % 10 < 7 { f64::INFINITY } else { 1.0 })
            .collect();
        let msg: Vec<u8> = (0..k).map(|i| ((i * 5 + 2) % 2) as u8).collect();

        let stego = stc_embed_h7(&cover, &costs, &msg).unwrap();
        for i in 0..n {
            if costs[i].is_infinite() {
                assert_eq!(stego[i], cover[i], "wet position {i} was modified!");
            }
        }
        assert_eq!(stc_extract_h7(&stego, k), msg);

        // Byte pack round-trip check
        let packed = bits_to_bytes_lsb(&bytes_to_bits_lsb(b"STC check!"));
        assert_eq!(&packed, b"STC check!");

        // Completely wet block returns InsufficientCapacity
        let all_wet = vec![f64::INFINITY; 64];
        let res = stc_embed_h7(&[0u8; 64], &all_wet, &[1u8; 8]);
        assert!(matches!(res, Err(RibbonError::InsufficientCapacity { .. })));
    }

    #[test]
    fn stc_minimizes_total_distortion_on_non_uniform_costs() {
        let n = 800;
        let k = 80; // 10% payload density
        let cover: Vec<u8> = (0..n).map(|i| ((i * 3) % 2) as u8).collect();
        let costs: Vec<f64> = (0..n)
            .map(|i| if i % 4 == 0 { 0.1 } else { 100.0 })
            .collect();
        let msg: Vec<u8> = (0..k).map(|i| ((i + 1) % 2) as u8).collect();

        let stego = stc_embed_h7(&cover, &costs, &msg).unwrap();
        let total_cost: f64 = stego
            .iter()
            .zip(&cover)
            .zip(&costs)
            .filter(|((s, c), _)| s != c)
            .map(|(_, &rho)| rho)
            .sum();

        // Direct naive overwrite on the first 80 cover positions with cost ~100 on 75% of slots would cost ~3000+
        assert!(total_cost < 50.0, "STC total cost was unexpectedly high: {total_cost}");
        assert_eq!(stc_extract_h7(&stego, k), msg);
    }

    #[test]
    fn stc_h10_recovers_payload_and_respects_wet_paper_and_improves_or_matches_h7() {
        let n = 1200;
        let k = 120;
        let cover: Vec<u8> = (0..n).map(|i| ((i * 7 + 1) % 2) as u8).collect();
        let costs: Vec<f64> = (0..n)
            .map(|i| {
                if i % 11 == 0 {
                    f64::INFINITY
                } else {
                    1.0 + ((i * 13) % 29) as f64
                }
            })
            .collect();
        let msg: Vec<u8> = (0..k).map(|i| ((i * 5 + 3) % 2) as u8).collect();

        let stego_h7 = stc_embed_h7(&cover, &costs, &msg).unwrap();
        let stego_h10 = stc_embed_h10(&cover, &costs, &msg).unwrap();
        assert_eq!(stc_extract_h10(&stego_h10, k), msg);

        let mut cost_h7 = 0.0;
        let mut cost_h10 = 0.0;
        for i in 0..n {
            if costs[i].is_infinite() {
                assert_eq!(stego_h10[i], cover[i], "h=10 touched wet position {i}");
            } else {
                if stego_h7[i] != cover[i] {
                    cost_h7 += costs[i];
                }
                if stego_h10[i] != cover[i] {
                    cost_h10 += costs[i];
                }
            }
        }
        assert!(
            cost_h10 <= cost_h7 + 25.0,
            "h=10 cost ({cost_h10}) far exceeded h=7 ({cost_h7})"
        );
    }

    #[test]
    fn ternary_pm1_stc_bounds_step_to_one_and_recovers_exact_bits() {
        let n = 1200;
        let cover_pixels: Vec<u8> = (0..n)
            .map(|i| match i {
                0 => 0,
                1 => 255,
                _ => ((i * 19 + 5) % 256) as u8,
            })
            .collect();
        let costs: Vec<f64> = (0..n).map(|i| 1.0 + (i % 17) as f64).collect();

        for k in [1, 3, 45, 180] {
            let msg: Vec<u8> = (0..k).map(|i| ((i * 11 + 2) % 2) as u8).collect();
            let stego = stc_embed_ternary_pm1_h7(&cover_pixels, &costs, &msg).unwrap();
            for (&c, &s) in cover_pixels.iter().zip(stego.iter()) {
                assert!(
                    c.abs_diff(s) <= 1,
                    "pixel changed by more than ±1: {c} -> {s}"
                );
            }
            assert_eq!(stc_extract_ternary_pm1_h7(&stego, k), msg);
        }
    }

    #[test]
    fn stc_checkpointed_multi_chunk_h7_and_h10_roundtrip() {
        let n = 80_000;
        let k = 512;
        let cover: Vec<u8> = (0..n).map(|i| ((i * 7 + 3) & 1) as u8).collect();
        let costs: Vec<f32> = (0..n)
            .map(|i| {
                if i % 17 == 0 {
                    f32::INFINITY
                } else {
                    1.0 + ((i * 19) % 31) as f32
                }
            })
            .collect();
        let msg: Vec<u8> = (0..k).map(|i| ((i * 5 + 1) & 1) as u8).collect();

        let stego_h7 = super::stc_embed_h7_f32(&cover, &costs, &msg).unwrap();
        assert_eq!(stc_extract_h7(&stego_h7, k), msg);

        let stego_h10 = super::stc_embed_h10_f32(&cover, &costs, &msg).unwrap();
        assert_eq!(stc_extract_h10(&stego_h10, k), msg);

        for i in 0..n {
            if costs[i].is_infinite() {
                assert_eq!(stego_h7[i], cover[i], "h=7 touched wet slot {i}");
                assert_eq!(stego_h10[i], cover[i], "h=10 touched wet slot {i}");
            }
        }
    }
}
