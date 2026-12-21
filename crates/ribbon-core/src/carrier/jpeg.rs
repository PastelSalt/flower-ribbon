//! Baseline JPEG carrier (`dct-io` `0.1.1`) with closed outward-only header steps
//! and UERD + Wet-Paper Syndrome-Trellis Codes (`h = 7`) over luminance AC coefficients.

use dct_io::{JpegCoefficients, inspect, read_coefficients, write_coefficients};

use crate::carrier::stc::{bytes_to_bits_lsb, stc_embed_h7};
use crate::carrier::{CapacityInfo, HEADER_OVERHEAD_BITS, JPEG_STC_PRACTICAL_FRACTION};
use crate::crypto::kdf::derive_bootstrap_key;
use crate::crypto::scatter::{shuffle_all, shuffle_prefix};
use crate::error::{Result, RibbonError};
use crate::format::{BOOTSTRAP_LEN, CarrierTypeId};

/// Number of bits in Region 1 (`320` bits).
pub const BOOTSTRAP_BITS: usize = BOOTSTRAP_LEN * 8;
const AC_PER_BLOCK: usize = 63;

/// Parsed JPEG quantization table & SOF dimensions for UERD distortion scoring.
#[derive(Debug, Clone)]
pub struct JpegMeta {
    /// Image width in pixels.
    pub width: u16,
    /// Image height in pixels.
    pub height: u16,
    /// Luminance (`Y`) quantization table in zigzag order (`64` entries).
    pub y_qtable: [u16; 64],
    /// Luminance horizontal sampling factor (`1` to `4`).
    pub y_h_samp: u8,
    /// Luminance vertical sampling factor (`1` to `4`).
    pub y_v_samp: u8,
    /// Number of frame components (`1` for grayscale, usually `3`).
    pub num_components: u8,
}

/// Validates Baseline JPEG markers and parses luminance quantization table & dimensions.
pub fn parse_baseline_jpeg_meta(bytes: &[u8]) -> Result<JpegMeta> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err(RibbonError::UnsupportedCarrier(
            "not a valid JPEG file (missing SOI marker)".into(),
        ));
    }

    let mut q_tables = [[1u16; 64]; 4];
    let mut width = 0u16;
    let mut height = 0u16;
    let mut y_tq = 0usize;
    let mut y_h_samp = 1u8;
    let mut y_v_samp = 1u8;
    let mut num_components = 1u8;
    let mut found_sof = false;

    let mut pos = 2usize;
    while pos + 1 < bytes.len() {
        if bytes[pos] != 0xFF {
            pos += 1;
            continue;
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let marker = bytes[pos];
        pos += 1;

        // Standalone markers (TEM, RST0..7, SOI, EOI)
        if marker == 0x00 || marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            if marker == 0xD9 {
                break;
            }
            continue;
        }
        // Start of Scan ends marker header section
        if marker == 0xDA {
            break;
        }

        if pos + 2 > bytes.len() {
            return Err(RibbonError::UnsupportedCarrier("truncated JPEG marker".into()));
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[pos], bytes[pos + 1]]));
        if seg_len < 2 || pos + seg_len > bytes.len() {
            return Err(RibbonError::UnsupportedCarrier(
                "invalid JPEG segment length".into(),
            ));
        }
        let seg = &bytes[pos + 2..pos + seg_len];

        match marker {
            0xC0 | 0xC1 => {
                // Baseline DCT (SOF0) / Extended Sequential (SOF1)
                if seg.len() < 9 {
                    return Err(RibbonError::UnsupportedCarrier("truncated JPEG SOF segment".into()));
                }
                if seg[0] != 8 {
                    return Err(RibbonError::UnsupportedCarrier(format!(
                        "unsupported JPEG sample precision {} bits; only 8-bit Baseline JPEG is supported",
                        seg[0]
                    )));
                }
                height = u16::from_be_bytes([seg[1], seg[2]]);
                width = u16::from_be_bytes([seg[3], seg[4]]);
                // Header-only check, before any coefficient buffer exists (audit CP-04).
                super::check_image_dimensions(u32::from(width), u32::from(height))?;
                let num_comps = usize::from(seg[5]);
                if !(1..=4).contains(&num_comps) || seg.len() < 6 + num_comps * 3 {
                    return Err(RibbonError::UnsupportedCarrier("invalid JPEG SOF components".into()));
                }
                for comp in 0..num_comps {
                    let sampling = seg[7 + comp * 3];
                    let (h, v) = (sampling >> 4, sampling & 0x0F);
                    if !(1..=4).contains(&h) || !(1..=4).contains(&v) {
                        return Err(RibbonError::UnsupportedCarrier(
                            "invalid JPEG component sampling factors".into(),
                        ));
                    }
                }
                y_h_samp = (seg[7] >> 4).max(1);
                y_v_samp = (seg[7] & 0x0F).max(1);
                num_components = num_comps as u8;
                y_tq = usize::from(seg[8]).min(3);
                found_sof = true;
            }
            0xC2 => {
                return Err(RibbonError::UnsupportedCarrier(
                    "progressive JPEG (SOF2) is not supported; only Baseline JPEG is supported"
                        .into(),
                ));
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCF => {
                return Err(RibbonError::UnsupportedCarrier(format!(
                    "unsupported JPEG frame marker 0xFF{marker:02X}; only Baseline JPEG is supported"
                )));
            }
            0xDB => {
                // Define Quantization Table(s)
                let mut qpos = 0usize;
                while qpos < seg.len() {
                    let info = seg[qpos];
                    qpos += 1;
                    let precision = info >> 4;
                    let table_id = usize::from(info & 0x0F);
                    if table_id >= 4 {
                        return Err(RibbonError::UnsupportedCarrier(
                            "invalid JPEG quantization table ID".into(),
                        ));
                    }
                    if precision == 0 {
                        if qpos + 64 > seg.len() {
                            break;
                        }
                        for i in 0..64 {
                            q_tables[table_id][i] = u16::from(seg[qpos + i]).max(1);
                        }
                        qpos += 64;
                    } else if precision == 1 {
                        if qpos + 128 > seg.len() {
                            break;
                        }
                        for i in 0..64 {
                            let val = u16::from_be_bytes([seg[qpos + i * 2], seg[qpos + i * 2 + 1]]);
                            q_tables[table_id][i] = val.max(1);
                        }
                        qpos += 128;
                    } else {
                        return Err(RibbonError::UnsupportedCarrier(
                            "unsupported JPEG quantization precision".into(),
                        ));
                    }
                }
            }
            _ => {}
        }

        pos += seg_len;
    }

    if !found_sof || width == 0 || height == 0 {
        return Err(RibbonError::UnsupportedCarrier(
            "missing Baseline JPEG SOF0 header".into(),
        ));
    }

    Ok(JpegMeta {
        width,
        height,
        y_qtable: q_tables[y_tq],
        y_h_samp,
        y_v_samp,
        num_components,
    })
}

/// Returns the byte offset immediately after the Baseline JPEG `EOI` (`0xFF 0xD9`) marker.
///
/// Walks marker headers and SOS entropy-coded scan data (skipping byte-stuffed `0xFF 0x00`
/// and `RST0..7` markers) so overflow `AppendedTail` ciphertexts can be strictly isolated.
pub fn jpeg_eoi_end_offset(bytes: &[u8]) -> Result<usize> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err(RibbonError::UnsupportedCarrier(
            "not a valid JPEG file (missing SOI marker)".into(),
        ));
    }

    let mut pos = 2usize;
    while pos < bytes.len() {
        if bytes[pos] != 0xFF {
            pos += 1;
            continue;
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let marker = bytes[pos];
        pos += 1;

        if marker == 0xD9 {
            return Ok(pos);
        }
        if marker == 0x00 || marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            continue;
        }

        if pos + 2 > bytes.len() {
            return Err(RibbonError::UnsupportedCarrier("truncated JPEG marker".into()));
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[pos], bytes[pos + 1]]));
        if seg_len < 2 || pos + seg_len > bytes.len() {
            return Err(RibbonError::UnsupportedCarrier(
                "invalid JPEG segment length".into(),
            ));
        }
        pos += seg_len;

        if marker == 0xDA {
            // Walk SOS entropy-coded scan data until next non-stuffed, non-RST marker.
            while pos < bytes.len() {
                if bytes[pos] != 0xFF {
                    pos += 1;
                    continue;
                }
                let mut mpos = pos + 1;
                while mpos < bytes.len() && bytes[mpos] == 0xFF {
                    mpos += 1;
                }
                if mpos >= bytes.len() {
                    return Err(RibbonError::UnsupportedCarrier(
                        "truncated JPEG entropy scan before EOI".into(),
                    ));
                }
                let next_marker = bytes[mpos];
                if next_marker == 0x00 {
                    pos += 2;
                    continue;
                }
                if (0xD0..=0xD7).contains(&next_marker) {
                    pos = mpos + 1;
                    continue;
                }
                if next_marker == 0xD9 {
                    return Ok(mpos + 1);
                }
                pos = mpos - 1;
                break;
            }
        }
    }

    Err(RibbonError::UnsupportedCarrier(
        "JPEG missing terminating EOI marker".into(),
    ))
}

/// Validates and reads quantized DCT coefficients from a Baseline JPEG byte slice.
pub fn decode_validated_jpeg(bytes: &[u8]) -> Result<(JpegMeta, JpegCoefficients)> {
    let eoi_end = jpeg_eoi_end_offset(bytes)?;
    let clean = &bytes[..eoi_end];
    let meta = parse_baseline_jpeg_meta(clean)?;
    let coeffs = read_coefficients(clean)
        .map_err(|err| RibbonError::UnsupportedCarrier(format!("JPEG parse failed: {err}")))?;
    if coeffs.components.is_empty() || coeffs.components[0].blocks.is_empty() {
        return Err(RibbonError::UnsupportedCarrier(
            "JPEG has no luminance DCT blocks".into(),
        ));
    }
    Ok((meta, coeffs))
}

/// Inspects a Baseline JPEG and returns its steganographic capacity (`bpnzAC` + dry `|AC| >= 2`).
pub fn inspect_jpeg_capacity(bytes: &[u8]) -> Result<CapacityInfo> {
    let eoi_end = jpeg_eoi_end_offset(bytes)?;
    let (meta, coeffs) = decode_validated_jpeg(bytes)?;
    let _info = inspect(&bytes[..eoi_end])
        .map_err(|err| RibbonError::UnsupportedCarrier(format!("JPEG inspect failed: {err}")))?;
    Ok(capacity_of_jpeg(&meta, &coeffs))
}

/// Computes capacity metadata from parsed JPEG metadata and quantized DCT coefficients.
#[must_use]
pub fn capacity_of_jpeg(meta: &JpegMeta, coeffs: &JpegCoefficients) -> CapacityInfo {
    let mut nonzero_ac = 0u64;
    let mut dry_ac = 0u64;
    for block in &coeffs.components[0].blocks {
        for &c in &block[1..] {
            if c != 0 {
                nonzero_ac += 1;
                if c.abs() >= 2 {
                    dry_ac += 1;
                }
            }
        }
    }

    // Nominal capacity is every dry bit; wet-paper STC can only fill a fraction of it.
    let nominal = dry_ac.saturating_sub(HEADER_OVERHEAD_BITS) / 8;
    let max_payload_cipher_bytes = (nominal as f64 * JPEG_STC_PRACTICAL_FRACTION) as u64;
    CapacityInfo {
        carrier_type: CarrierTypeId::Jpeg,
        width: u32::from(meta.width),
        height: u32::from(meta.height),
        eligible_units: nonzero_ac,
        eligible_bits: dry_ac,
        max_payload_cipher_bytes,
    }
}

/// Derives `K_boot` from immutable JPEG carrier metadata:
/// `[0x02] || width_le[4] || height_le[4] || y_block_count_le[4]`.
#[must_use]
pub fn jpeg_bootstrap_key(meta: &JpegMeta, y_block_count: usize) -> [u8; 32] {
    let mut ikm = [0u8; 13];
    ikm[0] = CarrierTypeId::Jpeg as u8;
    ikm[1..5].copy_from_slice(&u32::from(meta.width).to_le_bytes());
    ikm[5..9].copy_from_slice(&u32::from(meta.height).to_le_bytes());
    ikm[9..13].copy_from_slice(&(y_block_count as u32).to_le_bytes());
    derive_bootstrap_key(&ikm)
}

/// Returns the parity bit (`0` or `1`) of a quantized DCT coefficient's magnitude.
#[inline]
#[must_use]
pub const fn ac_lsb(c: i16) -> u8 {
    (c.unsigned_abs() & 1) as u8
}

/// Flips the LSB of `c` within the **exact same JPEG Huffman magnitude category**,
/// guaranteeing `|c'| >= 2` (zero shrinkage to `±1`) and valid original Huffman symbols.
#[inline]
#[must_use]
pub const fn flip_ac_same_category(c: i16) -> i16 {
    let flipped_mag = (c.unsigned_abs() ^ 1) as i16;
    if c >= 0 { flipped_mag } else { -flipped_mag }
}

#[inline]
pub(crate) fn read_y_ac_at(coeffs: &JpegCoefficients, coord: usize) -> i16 {
    let block_idx = coord / AC_PER_BLOCK;
    let zz = (coord % AC_PER_BLOCK) + 1;
    coeffs.components[0].blocks[block_idx][zz]
}

#[inline]
pub(crate) fn write_y_ac_at(coeffs: &mut JpegCoefficients, coord: usize, val: i16) {
    let block_idx = coord / AC_PER_BLOCK;
    let zz = (coord % AC_PER_BLOCK) + 1;
    coeffs.components[0].blocks[block_idx][zz] = val;
}

/// Collects invariant Region 1 (`320` bits) and disjoint dry `|AC| >= 2` remaining pool.
pub fn partition_jpeg_header_pool(
    meta: &JpegMeta,
    coeffs: &JpegCoefficients,
) -> Result<([usize; BOOTSTRAP_BITS], Vec<usize>)> {
    let mut dry_coords = Vec::new();
    for (block_idx, block) in coeffs.components[0].blocks.iter().enumerate() {
        for (ac_offset, &val) in block[1..].iter().enumerate() {
            if val.abs() >= 2 {
                dry_coords.push(block_idx * AC_PER_BLOCK + ac_offset);
            }
        }
    }

    let available = dry_coords.len() as u64;
    if available < HEADER_OVERHEAD_BITS {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: HEADER_OVERHEAD_BITS,
            available_bits: available,
        });
    }

    let k_boot = jpeg_bootstrap_key(meta, coeffs.components[0].blocks.len());
    shuffle_prefix(&k_boot, &mut dry_coords, BOOTSTRAP_BITS);

    let mut boot_coords = [0usize; BOOTSTRAP_BITS];
    boot_coords.copy_from_slice(&dry_coords[..BOOTSTRAP_BITS]);
    let remaining_dry = dry_coords.split_off(BOOTSTRAP_BITS);
    Ok((boot_coords, remaining_dry))
}

/// Builds the full `K_scatter`-shuffled non-header luminance 63-AC lattice for Region 3 Wet-Paper STC.
#[must_use]
pub fn build_shuffled_ac_lattice(
    y_block_count: usize,
    k_scatter: &[u8; 32],
    boot_coords: &[usize; BOOTSTRAP_BITS],
    manifest_coords: &[usize],
) -> Vec<usize> {
    let total_slots = y_block_count * AC_PER_BLOCK;
    let mut header_used = vec![false; total_slots];
    for &c in boot_coords {
        header_used[c] = true;
    }
    for &c in manifest_coords {
        header_used[c] = true;
    }

    let mut lattice = Vec::with_capacity(total_slots.saturating_sub(boot_coords.len() + manifest_coords.len()));
    for (coord, &used) in header_used.iter().enumerate() {
        if !used {
            lattice.push(coord);
        }
    }
    shuffle_all(k_scatter, &mut lattice);
    lattice
}

/// Zigzag scan index `k` to natural (row-major) position, as used by JPEG and `dct-io`.
const ZIGZAG_TO_NATURAL: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

impl JpegMeta {
    /// Luminance quantization table in **natural** (row-major) coefficient order.
    ///
    /// `y_qtable` is stored as in the `DQT` segment (zigzag order), but `dct-io` returns each
    /// block in natural order, so costs must index this table instead (audit CP-02).
    #[must_use]
    pub fn y_qtable_natural(&self) -> [u16; 64] {
        let mut natural = [1u16; 64];
        for (zz, &nat) in ZIGZAG_TO_NATURAL.iter().enumerate() {
            natural[nat] = self.y_qtable[zz];
        }
        natural
    }

    /// Maps each luminance block (in `dct-io` storage order) to its raster position in the padded
    /// block grid, returning `(grid_width, grid_height, raster_index_of_block)`.
    ///
    /// Baseline scans store luminance blocks MCU by MCU, `h x v` blocks per MCU, not row by row,
    /// so 4:2:0 and 4:2:2 covers need this remap before looking at neighbours (audit CP-03).
    /// Returns `None` if the geometry does not match `num_blocks`.
    #[must_use]
    pub fn y_block_raster_map(&self, num_blocks: usize) -> Option<(usize, usize, Vec<usize>)> {
        // A single-component scan is non-interleaved: plain raster, one block per MCU.
        let (h, v) = if self.num_components == 1 {
            (1, 1)
        } else {
            (usize::from(self.y_h_samp), usize::from(self.y_v_samp))
        };
        if h == 0 || v == 0 {
            return None;
        }
        let mcu_cols = usize::from(self.width).div_ceil(8 * h);
        let mcu_rows = usize::from(self.height).div_ceil(8 * v);
        let grid_w = mcu_cols * h;
        let grid_h = mcu_rows * v;
        if mcu_cols * mcu_rows * h * v != num_blocks {
            return None;
        }
        let per_mcu = h * v;
        let map = (0..num_blocks)
            .map(|b| {
                let mcu = b / per_mcu;
                let within = b % per_mcu;
                let bx = (mcu % mcu_cols) * h + within % h;
                let by = (mcu / mcu_cols) * v + within / h;
                by * grid_w + bx
            })
            .collect();
        Some((grid_w, grid_h, map))
    }
}

/// Computes UERD (Guo et al., IEEE T-IFS 2015) block-energy + `q_ij` distortion costs
/// for each luminance AC lattice coordinate (`f64::INFINITY` for wet `|c| < 2` slots).
#[must_use]
pub fn compute_uerd_lattice_costs(
    meta: &JpegMeta,
    coeffs: &JpegCoefficients,
    lattice: &[usize],
) -> Vec<f64> {
    let blocks = &coeffs.components[0].blocks;
    let num_blocks = blocks.len();
    let qnat = meta.y_qtable_natural();

    let mut raw_energy = vec![1.0_f64; num_blocks];
    for (b_idx, block) in blocks.iter().enumerate() {
        let mut e = 0.0_f64;
        for pos in 1..64 {
            e += f64::from(block[pos].abs()) * f64::from(qnat[pos]);
        }
        raw_energy[b_idx] = e.max(1.0);
    }

    let smoothed = smooth_block_energy(meta, &raw_energy);

    lattice
        .iter()
        .map(|&coord| {
            let val = read_y_ac_at(coeffs, coord);
            if val.abs() < 2 {
                f64::INFINITY
            } else {
                let block_idx = coord / AC_PER_BLOCK;
                let pos = (coord % AC_PER_BLOCK) + 1;
                f64::from(qnat[pos]) / smoothed[block_idx]
            }
        })
        .collect()
}

/// Adds `0.25 x` the energy of each of the (up to 8) spatially adjacent blocks to every block,
/// using true raster adjacency. Falls back to the unsmoothed energy if the geometry is unknown.
fn smooth_block_energy(meta: &JpegMeta, raw_energy: &[f64]) -> Vec<f64> {
    let Some((grid_w, grid_h, raster_of)) = meta.y_block_raster_map(raw_energy.len()) else {
        return raw_energy.to_vec();
    };
    let mut grid = vec![0.0_f64; grid_w * grid_h];
    for (b, &r) in raster_of.iter().enumerate() {
        grid[r] = raw_energy[b];
    }
    raster_of
        .iter()
        .enumerate()
        .map(|(b, &r)| {
            let (bx, by) = ((r % grid_w) as isize, (r / grid_w) as isize);
            let mut s = raw_energy[b];
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let (nx, ny) = (bx + dx, by + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < grid_w && (ny as usize) < grid_h {
                        s += 0.25 * grid[(ny as usize) * grid_w + nx as usize];
                    }
                }
            }
            s
        })
        .collect()
}

/// Embeds `data` at `coords` using closed outward/same-category parity flips.
pub fn embed_jpeg_header_bytes(
    coeffs: &mut JpegCoefficients,
    coords: &[usize],
    data: &[u8],
) -> Result<u64> {
    let needed = data.len().saturating_mul(8);
    if coords.len() < needed {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: needed as u64,
            available_bits: coords.len() as u64,
        });
    }

    let mut modified = 0u64;
    for (byte_idx, &byte) in data.iter().enumerate() {
        for bit_idx in 0..8 {
            let target_bit = (byte >> bit_idx) & 1;
            let coord = coords[byte_idx * 8 + bit_idx];
            let cur = read_y_ac_at(coeffs, coord);
            if ac_lsb(cur) != target_bit {
                write_y_ac_at(coeffs, coord, flip_ac_same_category(cur));
                modified += 1;
            }
        }
    }
    Ok(modified)
}

/// Extracts `byte_len` bytes (LSB-first) from `coeffs` at `coords`.
pub fn extract_jpeg_bytes(
    coeffs: &JpegCoefficients,
    coords: &[usize],
    byte_len: usize,
) -> Result<Vec<u8>> {
    let needed = byte_len.saturating_mul(8);
    if coords.len() < needed {
        return Err(RibbonError::AuthenticationFailed);
    }

    let mut out = vec![0u8; byte_len];
    for (byte_idx, out_byte) in out.iter_mut().enumerate() {
        let mut acc = 0u8;
        for bit_idx in 0..8 {
            let coord = coords[byte_idx * 8 + bit_idx];
            acc |= ac_lsb(read_y_ac_at(coeffs, coord)) << bit_idx;
        }
        *out_byte = acc;
    }
    Ok(out)
}

/// Embeds Region 3 payload ciphertext using UERD costs + Wet-Paper STC (`h = 7`)
/// over the shuffled 63-AC luminance lattice.
pub fn embed_jpeg_payload_uerd_stc(
    meta: &JpegMeta,
    coeffs: &mut JpegCoefficients,
    lattice: &[usize],
    payload_ciphertext: &[u8],
) -> Result<u64> {
    let msg_bits = bytes_to_bits_lsb(payload_ciphertext);
    let cover_bits: Vec<u8> = lattice
        .iter()
        .map(|&coord| ac_lsb(read_y_ac_at(coeffs, coord)))
        .collect();
    let costs = compute_uerd_lattice_costs(meta, coeffs, lattice);

    let stego_bits = stc_embed_h7(&cover_bits, &costs, &msg_bits)?;
    let mut modified = 0u64;

    for (&coord, (&orig_bit, &target_bit)) in
        lattice.iter().zip(cover_bits.iter().zip(stego_bits.iter()))
    {
        if orig_bit != target_bit {
            let cur = read_y_ac_at(coeffs, coord);
            debug_assert!(cur.abs() >= 2, "wet coefficient modified by STC");
            write_y_ac_at(coeffs, coord, flip_ac_same_category(cur));
            modified += 1;
        }
    }
    Ok(modified)
}

/// Serializes modified `JpegCoefficients` back into a valid JPEG and verifies exact
/// round-trip DCT coefficient identity via in-memory re-parse.
pub fn serialize_and_verify_jpeg(
    original_jpeg: &[u8],
    coeffs: &JpegCoefficients,
) -> Result<Vec<u8>> {
    let eoi_end = jpeg_eoi_end_offset(original_jpeg)?;
    let out = write_coefficients(&original_jpeg[..eoi_end], coeffs)
        .map_err(|err| RibbonError::Codec(format!("JPEG coefficient encode failed: {err}")))?;
    let reparsed = read_coefficients(&out)
        .map_err(|err| RibbonError::Codec(format!("JPEG self-verify re-parse failed: {err}")))?;

    if coeffs.components.len() != reparsed.components.len() {
        return Err(RibbonError::Codec("JPEG component count mismatch".into()));
    }
    for (a, b) in coeffs.components.iter().zip(reparsed.components.iter()) {
        if a.blocks != b.blocks {
            return Err(RibbonError::Codec(
                "JPEG coefficient mismatch after serialization".into(),
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{
        JpegMeta, ac_lsb, flip_ac_same_category, parse_baseline_jpeg_meta, smooth_block_energy,
    };

    fn meta(width: u16, height: u16, h: u8, v: u8, comps: u8) -> JpegMeta {
        JpegMeta {
            width,
            height,
            y_qtable: core::array::from_fn(|i| i as u16 + 1),
            y_h_samp: h,
            y_v_samp: v,
            num_components: comps,
        }
    }

    #[test]
    fn qtable_is_converted_from_zigzag_to_natural_order() {
        // y_qtable[k] = k + 1 in zigzag order. Zigzag index 2 sits at natural position 8
        // (row 1, col 0) and zigzag index 3 at natural position 16.
        let nat = meta(8, 8, 1, 1, 3).y_qtable_natural();
        assert_eq!(nat[0], 1);
        assert_eq!(nat[1], 2);
        assert_eq!(nat[8], 3);
        assert_eq!(nat[16], 4);
        assert_eq!(nat[63], 64);
        let mut seen = nat.to_vec();
        seen.sort_unstable();
        assert_eq!(seen, (1..=64).collect::<Vec<u16>>());
    }

    #[test]
    fn mcu_order_maps_to_raster_for_420_and_444() {
        // 4:2:0, 32x32: 2x2 MCUs of 2x2 luminance blocks -> 4x4 block grid.
        let (w, h, map) = meta(32, 32, 2, 2, 3).y_block_raster_map(16).unwrap();
        assert_eq!((w, h), (4, 4));
        // MCU 0 holds raster blocks 0,1,4,5; MCU 1 holds 2,3,6,7; MCU 2: 8,9,12,13; MCU 3: 10,11,14,15.
        assert_eq!(map, [0, 1, 4, 5, 2, 3, 6, 7, 8, 9, 12, 13, 10, 11, 14, 15]);
        // 4:2:2 (h=2, v=1), 32x16: 2 MCUs of 2x1 blocks -> 4x2 grid in raster order already.
        let (w, h, map) = meta(32, 16, 2, 1, 3).y_block_raster_map(8).unwrap();
        assert_eq!((w, h), (4, 2));
        assert_eq!(map, [0, 1, 2, 3, 4, 5, 6, 7]);
        // 4:4:4 is plain raster; a grayscale scan ignores the declared sampling factors.
        let (_, _, map) = meta(24, 16, 1, 1, 3).y_block_raster_map(6).unwrap();
        assert_eq!(map, [0, 1, 2, 3, 4, 5]);
        let (w, _, map) = meta(24, 16, 2, 2, 1).y_block_raster_map(6).unwrap();
        assert_eq!(w, 3);
        assert_eq!(map, [0, 1, 2, 3, 4, 5]);
        // Wrong block count: geometry unknown.
        assert!(meta(32, 32, 2, 2, 3).y_block_raster_map(15).is_none());
    }

    #[test]
    fn smoothing_uses_true_spatial_neighbours_in_420() {
        // 4x4 grid; storage block 0 is raster (0,0). Give the raster-adjacent block (1,0) energy 100
        // (storage index 1) and the raster-distant block (2,0) energy 1000 (storage index 4).
        let mut raw = vec![1.0; 16];
        raw[1] = 100.0;
        raw[4] = 1000.0;
        let out = smooth_block_energy(&meta(32, 32, 2, 2, 3), &raw);
        // Storage 0 at raster (0,0): neighbours are raster (1,0)=100, (0,1)=1, (1,1)=1 -> 1 + 0.25*102.
        assert!((out[0] - (1.0 + 0.25 * 102.0)).abs() < 1e-9, "{}", out[0]);
        // A raster-order assumption would have used storage 4 (energy 1000) as a neighbour instead.
    }

    use crate::error::RibbonError;

    #[test]
    fn flip_ac_same_category_never_shrinks_two_and_toggles_lsb() {
        for v in [-15i16, -8, -7, -3, -2, 2, 3, 7, 8, 15, 1024] {
            let flipped = flip_ac_same_category(v);
            assert!(flipped.abs() >= 2, "shrunk {v} -> {flipped}");
            assert_eq!(ac_lsb(flipped), ac_lsb(v) ^ 1);
            assert_eq!(
                16 - v.unsigned_abs().leading_zeros(),
                16 - flipped.unsigned_abs().leading_zeros(),
                "category changed for {v} -> {flipped}"
            );
        }
    }

    #[test]
    fn rejects_progressive_sof2_and_non_jpeg() {
        assert!(matches!(
            parse_baseline_jpeg_meta(b"not-a-jpeg"),
            Err(RibbonError::UnsupportedCarrier(_))
        ));

        // Minimal SOI + SOF2 (0xFF 0xC2)
        let prog = [0xFF, 0xD8, 0xFF, 0xC2, 0x00, 0x0B, 8, 0, 16, 0, 16, 1, 1, 0x11, 0];
        assert!(matches!(
            parse_baseline_jpeg_meta(&prog),
            Err(RibbonError::UnsupportedCarrier(_))
        ));
    }
}
