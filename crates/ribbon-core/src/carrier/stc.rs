//! Pure-Rust Syndrome-Trellis Codes (STC) solver (`h = 7`) with wet-paper support.
//!
//! Shared across adaptive PNG v2 (`HILL + STC`) and Baseline JPEG (`UERD + Wet-Paper STC`).
//! Based on Filler, Judas & Fridrich (IEEE T-IFS 2011).

use crate::error::{Result, RibbonError};

/// Constraint height (`h = 7`, `2^7 = 128` trellis states).
pub const STC_H_DEFAULT: usize = 7;
const NUM_STATES: usize = 1 << STC_H_DEFAULT;

/// Curated odd 7-bit dual parity-check submatrix columns (`bit 0 == 1` and `bit 6 == 1`).
const H7_COLS: [u8; 16] = [
    71, 109, 95, 101, 121, 81, 107, 75, 97, 105, 117, 77, 115, 83, 125, 91,
];

#[inline]
fn effective_col(block_idx: usize, col_in_block: usize, remaining_rows: usize) -> usize {
    let raw = H7_COLS[(block_idx.wrapping_mul(5) + col_in_block) % H7_COLS.len()];
    let mask = if remaining_rows >= STC_H_DEFAULT {
        0x7Fu8
    } else {
        (1u8 << remaining_rows) - 1
    };
    usize::from(raw & mask)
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

/// Finds a minimum-distortion stego bit vector `y` of length `cover_bits.len()`
/// satisfying `H * y = message_bits` using Viterbi decoding over the `h = 7` trellis.
///
/// Elements with `costs[i].is_infinite()` are treated as wet positions and are
/// never flipped (`y[i] == cover_bits[i]`).
pub fn stc_embed_h7(cover_bits: &[u8], costs: &[f64], message_bits: &[u8]) -> Result<Vec<u8>> {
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

    let mut dp = [f64::INFINITY; NUM_STATES];
    dp[0] = 0.0;
    let mut next_dp = [f64::INFINITY; NUM_STATES];
    let mut path = vec![0u128; n];

    for (j, &m_bit) in message_bits.iter().enumerate() {
        let start_j = (j * n) / k;
        let end_j = ((j + 1) * n) / k;
        let rem_rows = k - j;

        for t in 0..(end_j - start_j) {
            let i = start_j + t;
            let x_i = cover_bits[i] & 1;
            let rho = costs[i];
            let h_col = effective_col(j, t, rem_rows);

            let (cost_0, cost_1) = if x_i == 0 { (0.0, rho) } else { (rho, 0.0) };

            next_dp.fill(f64::INFINITY);
            let mut step_choices = 0u128;

            for (s, &base_cost) in dp.iter().enumerate() {
                if !base_cost.is_finite() {
                    continue;
                }

                // Branch y_i = 0 -> target state s
                if cost_0.is_finite() {
                    let c0 = base_cost + cost_0;
                    if c0 < next_dp[s] {
                        next_dp[s] = c0;
                        step_choices &= !(1u128 << s);
                    }
                }

                // Branch y_i = 1 -> target state s ^ h_col
                if cost_1.is_finite() {
                    let s1 = s ^ h_col;
                    let c1 = base_cost + cost_1;
                    if c1 < next_dp[s1] {
                        next_dp[s1] = c1;
                        step_choices |= 1u128 << s1;
                    }
                }
            }

            path[i] = step_choices;
            dp = next_dp;
        }

        // Enforce syndrome bit `j` == `m_bit & 1` and shift window down by 1 row.
        let m_parity = usize::from(m_bit & 1);
        next_dp.fill(f64::INFINITY);
        for (s_next, slot) in next_dp.iter_mut().enumerate().take(NUM_STATES / 2) {
            *slot = dp[(s_next << 1) | m_parity];
        }
        dp = next_dp;
    }

    if !dp[0].is_finite() {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: k as u64,
            available_bits: n as u64,
        });
    }

    // Backward traceback reconstructing optimal stego bit vector `y`.
    let mut stego_bits = vec![0u8; n];
    let mut state = 0usize;

    for (j, &m_bit) in message_bits.iter().enumerate().rev() {
        let start_j = (j * n) / k;
        let end_j = ((j + 1) * n) / k;
        let rem_rows = k - j;

        state = (state << 1) | usize::from(m_bit & 1);

        for t in (0..(end_j - start_j)).rev() {
            let i = start_j + t;
            let y_i = ((path[i] >> state) & 1) as u8;
            stego_bits[i] = y_i;
            if y_i == 1 {
                state ^= effective_col(j, t, rem_rows);
            }
        }
    }

    Ok(stego_bits)
}

/// Linear-time `O(n)` syndrome extractor recovering `message_bits` via `m = H * stego_bits`.
#[must_use]
pub fn stc_extract_h7(stego_bits: &[u8], message_bit_len: usize) -> Vec<u8> {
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
                let h_col = effective_col(j, t, rem_rows);
                for (r, slot) in out.iter_mut().enumerate().skip(j).take(STC_H_DEFAULT) {
                    if (h_col >> (r - j)) & 1 == 1 {
                        *slot ^= 1;
                    }
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::{bits_to_bytes_lsb, bytes_to_bits_lsb, stc_embed_h7, stc_extract_h7};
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
}
