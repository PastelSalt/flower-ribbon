//! PNG v1 carrier engine: strict 8-bit RGB/RGBA validation, `K_boot` invariant
//! bootstrap placement, scattered ±1 LSB matching, and pixel-preserving `oxipng`.

use std::io::Cursor;

use oxipng::{Options as OxiOptions, StripChunks, optimize_from_memory};
use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use zeroize::Zeroizing;

use crate::carrier::hill::{compute_hill_costs, compute_hill_costs_f32};
use crate::carrier::stc::{
    bits_to_bytes_lsb, bytes_to_bits_lsb, stc_embed_h10, stc_embed_h10_f32, stc_embed_h7,
    stc_embed_h7_f32, stc_embed_ternary_pm1_h7_f32, stc_extract_ternary_pm1_h7,
};
use crate::carrier::{CapacityInfo, HEADER_OVERHEAD_BITS};
use crate::crypto::kdf::{derive_bootstrap_key, fill_random};
use crate::crypto::scatter::shuffle_prefix;
use crate::error::{Result, RibbonError};
use crate::format::{BOOTSTRAP_LEN, CarrierTypeId, EmbeddingMode};

/// Number of bits in Region 1 (`40 * 8 = 320` bits).
pub const BOOTSTRAP_BITS: usize = BOOTSTRAP_LEN * 8;

/// Validated 8-bit non-interlaced RGB or RGBA PNG pixel buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngImage {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Color layout (`ColorType::Rgb` or `ColorType::Rgba`).
    pub color_type: ColorType,
    /// Raw interleaved 8-bit pixel data (`RGBRGB...` or `RGBARGBA...`).
    pub pixels: Vec<u8>,
}

impl PngImage {
    /// Number of byte channels per pixel (`3` for RGB, `4` for RGBA).
    #[must_use]
    pub const fn channels(&self) -> usize {
        match self.color_type {
            ColorType::Rgb => 3,
            ColorType::Rgba => 4,
            _ => 0,
        }
    }
}

/// Returns the byte offset immediately after the PNG `IEND` chunk CRC.
///
/// Used so overflow `AppendedTail` ciphertexts after `IEND` can be cleanly bounded
/// and isolated from the decoded pixel stream.
pub fn png_iend_end_offset(bytes: &[u8]) -> Result<usize> {
    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < PNG_SIG.len() || bytes[..PNG_SIG.len()] != PNG_SIG {
        return Err(RibbonError::UnsupportedCarrier(
            "invalid PNG signature".into(),
        ));
    }
    let mut pos = PNG_SIG.len();
    while pos + 12 <= bytes.len() {
        let chunk_len = u32::from_be_bytes([
            bytes[pos],
            bytes[pos + 1],
            bytes[pos + 2],
            bytes[pos + 3],
        ]) as usize;
        let chunk_type = &bytes[pos + 4..pos + 8];
        let chunk_end = pos
            .checked_add(12)
            .and_then(|v| v.checked_add(chunk_len))
            .ok_or_else(|| RibbonError::UnsupportedCarrier("PNG chunk length overflow".into()))?;
        if chunk_end > bytes.len() {
            return Err(RibbonError::UnsupportedCarrier(
                "truncated PNG chunk before IEND".into(),
            ));
        }
        if chunk_type == b"IEND" {
            return Ok(chunk_end);
        }
        pos = chunk_end;
    }
    Err(RibbonError::UnsupportedCarrier(
        "PNG missing terminating IEND chunk".into(),
    ))
}

/// Decodes raw PNG bytes while strictly enforcing v1.0 variant rules.
///
/// Explicitly rejects indexed/palette, grayscale, grayscale+alpha, 16-bit,
/// interlaced (Adam7), and animated (APNG `acTL`) PNGs without silent conversion.
pub fn decode_validated_png(bytes: &[u8]) -> Result<PngImage> {
    let iend_end = png_iend_end_offset(bytes)?;
    let mut decoder = Decoder::new(Cursor::new(&bytes[..iend_end]));
    decoder.set_transformations(Transformations::IDENTITY);

    let mut reader = decoder
        .read_info()
        .map_err(|err| RibbonError::UnsupportedCarrier(format!("invalid PNG stream: {err}")))?;

    let info = reader.info();
    // Header-only check, before any pixel buffer exists (audit CP-04).
    super::check_image_dimensions(info.width, info.height)?;
    if info.animation_control.is_some() {
        return Err(RibbonError::UnsupportedCarrier(
            "animated PNG (APNG) files are not supported".into(),
        ));
    }
    if info.interlaced {
        return Err(RibbonError::UnsupportedCarrier(
            "interlaced (Adam7) PNG files are not supported".into(),
        ));
    }
    if info.bit_depth != BitDepth::Eight {
        return Err(RibbonError::UnsupportedCarrier(format!(
            "unsupported PNG bit depth {:?}; only 8-bit/channel RGB and RGBA PNGs are supported",
            info.bit_depth
        )));
    }
    if !matches!(info.color_type, ColorType::Rgb | ColorType::Rgba) {
        return Err(RibbonError::UnsupportedCarrier(format!(
            "unsupported PNG color type {:?}; only 8-bit RGB and RGBA PNGs are supported",
            info.color_type
        )));
    }

    let width = info.width;
    let height = info.height;
    let color_type = info.color_type;
    let channels = match color_type {
        ColorType::Rgb => 3usize,
        ColorType::Rgba => 4usize,
        _ => unreachable!(),
    };

    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(channels))
        .ok_or_else(|| RibbonError::UnsupportedCarrier("PNG dimensions overflow".into()))?;
    let buf_len = reader
        .output_buffer_size()
        .ok_or_else(|| RibbonError::UnsupportedCarrier("PNG buffer size overflow".into()))?;
    if buf_len != expected_len {
        return Err(RibbonError::UnsupportedCarrier(
            "unexpected PNG frame buffer size".into(),
        ));
    }

    let mut pixels = vec![0u8; buf_len];
    let frame = reader.next_frame(&mut pixels).map_err(|err| {
        RibbonError::UnsupportedCarrier(format!("failed to decode PNG frame: {err}"))
    })?;
    pixels.truncate(frame.buffer_size());

    if pixels.len() != expected_len {
        return Err(RibbonError::UnsupportedCarrier(
            "decoded PNG frame length mismatch".into(),
        ));
    }

    Ok(PngImage {
        width,
        height,
        color_type,
        pixels,
    })
}

/// Inspects a PNG byte slice and returns its eligible steganographic capacity.
pub fn inspect_png_capacity(bytes: &[u8]) -> Result<CapacityInfo> {
    let img = decode_validated_png(bytes)?;
    Ok(capacity_of_image(&img))
}

/// Computes capacity metadata from an already-decoded [`PngImage`].
#[must_use]
pub fn capacity_of_image(img: &PngImage) -> CapacityInfo {
    let eligible_pixels = match img.color_type {
        ColorType::Rgb => u64::from(img.width) * u64::from(img.height),
        ColorType::Rgba => img
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] != 0)
            .count() as u64,
        _ => 0,
    };
    let eligible_bits = eligible_pixels.saturating_mul(3);
    let max_payload_cipher_bytes = eligible_bits.saturating_sub(HEADER_OVERHEAD_BITS) / 8;

    CapacityInfo {
        carrier_type: CarrierTypeId::Png,
        width: img.width,
        height: img.height,
        eligible_units: eligible_pixels,
        eligible_bits,
        max_payload_cipher_bytes,
    }
}

/// Returns byte offsets into `img.pixels` for all eligible R, G, B channels
/// (skipping pixels with `alpha == 0` and never including the alpha channel).
#[must_use]
pub fn eligible_channel_indices(img: &PngImage) -> Vec<usize> {
    let channels = img.channels();
    if channels == 3 {
        return (0..img.pixels.len()).collect();
    }
    if channels == 4 {
        let mut out = Vec::with_capacity((img.pixels.len() / 4) * 3);
        for (px_idx, px) in img.pixels.as_chunks::<4>().0.iter().enumerate() {
            if px[3] != 0 {
                let base = px_idx * 4;
                out.push(base);
                out.push(base + 1);
                out.push(base + 2);
            }
        }
        return out;
    }
    Vec::new()
}

/// Derives the modification-invariant 256-bit `K_boot` key from PNG carrier metadata:
/// `[0x01] || width_le[4] || height_le[4] || color_type_byte[1]`.
#[must_use]
pub fn png_bootstrap_key(img: &PngImage) -> [u8; 32] {
    let color_byte = match img.color_type {
        ColorType::Rgb => 2u8,
        ColorType::Rgba => 6u8,
        _ => 0u8,
    };
    let mut ikm = [0u8; 10];
    ikm[0] = CarrierTypeId::Png as u8;
    ikm[1..5].copy_from_slice(&img.width.to_le_bytes());
    ikm[5..9].copy_from_slice(&img.height.to_le_bytes());
    ikm[9] = color_byte;
    derive_bootstrap_key(&ikm)
}

/// Partitions eligible coordinates into the fixed `320`-bit Region 1 (`K_boot`) slots
/// and the disjoint remaining pool available to `K_scatter` for Regions 2 and 3.
pub fn partition_bootstrap_and_remaining(img: &PngImage) -> Result<([usize; BOOTSTRAP_BITS], Vec<usize>)> {
    let mut coords = eligible_channel_indices(img);
    let available = coords.len() as u64;
    if available < HEADER_OVERHEAD_BITS {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: HEADER_OVERHEAD_BITS,
            available_bits: available,
        });
    }

    let k_boot = png_bootstrap_key(img);
    shuffle_prefix(&k_boot, &mut coords, BOOTSTRAP_BITS);

    let mut boot_coords = [0usize; BOOTSTRAP_BITS];
    boot_coords.copy_from_slice(&coords[..BOOTSTRAP_BITS]);
    let remaining = coords.split_off(BOOTSTRAP_BITS);
    Ok((boot_coords, remaining))
}

/// Returns compact `u32` byte offsets into `img.pixels` for all eligible RGB channels.
#[must_use]
pub fn eligible_channel_indices_u32(img: &PngImage) -> Vec<u32> {
    let channels = img.channels();
    if img.pixels.len() > u32::MAX as usize {
        return Vec::new();
    }
    if channels == 3 {
        return (0..img.pixels.len() as u32).collect();
    }
    if channels == 4 {
        let mut out = Vec::with_capacity((img.pixels.len() / 4) * 3);
        for (px_idx, px) in img.pixels.as_chunks::<4>().0.iter().enumerate() {
            if px[3] != 0 {
                let base = (px_idx * 4) as u32;
                out.push(base);
                out.push(base + 1);
                out.push(base + 2);
            }
        }
        return out;
    }
    Vec::new()
}

/// Partitions eligible `u32` coordinates into Region 1 (`K_boot`) and remaining Region 2/3 pool.
pub fn partition_bootstrap_and_remaining_u32(
    img: &PngImage,
) -> Result<([u32; BOOTSTRAP_BITS], Vec<u32>)> {
    if img.pixels.len() > u32::MAX as usize {
        return Err(RibbonError::InvalidInput(
            "image pixel buffer exceeds 4 GiB u32 coordinate limit".into(),
        ));
    }
    let mut coords = eligible_channel_indices_u32(img);
    let available = coords.len() as u64;
    if available < HEADER_OVERHEAD_BITS {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: HEADER_OVERHEAD_BITS,
            available_bits: available,
        });
    }

    let k_boot = png_bootstrap_key(img);
    shuffle_prefix(&k_boot, &mut coords, BOOTSTRAP_BITS);

    let mut boot_coords = [0u32; BOOTSTRAP_BITS];
    boot_coords.copy_from_slice(&coords[..BOOTSTRAP_BITS]);
    let remaining = coords.split_off(BOOTSTRAP_BITS);
    Ok((boot_coords, remaining))
}

/// Embeds `data` bit-by-bit (LSB-first per byte) at `coords` using `±1` LSB matching.
///
/// Returns the number of channels whose byte value actually changed.
pub fn embed_bytes_pm1(pixels: &mut [u8], coords: &[usize], data: &[u8]) -> Result<u64> {
    let coords_u32: Vec<u32> = coords.iter().map(|&c| c as u32).collect();
    embed_bytes_pm1_u32(pixels, &coords_u32, data)
}

/// Embeds `data` bit-by-bit at `u32` `coords` using `±1` LSB matching.
pub fn embed_bytes_pm1_u32(pixels: &mut [u8], coords: &[u32], data: &[u8]) -> Result<u64> {
    let needed_bits = data
        .len()
        .checked_mul(8)
        .ok_or_else(|| RibbonError::InvalidInput("payload bit length overflow".into()))?;
    if coords.len() < needed_bits {
        return Err(RibbonError::InsufficientCapacity {
            required_bits: needed_bits as u64,
            available_bits: coords.len() as u64,
        });
    }

    let mut rand_buf = Zeroizing::new([0u8; 64]);
    let mut rand_bit_pos = rand_buf.len() * 8;
    let mut modified: u64 = 0;

    for (byte_idx, &byte) in data.iter().enumerate() {
        for bit_idx in 0..8 {
            let target_bit = (byte >> bit_idx) & 1;
            let coord = coords[byte_idx * 8 + bit_idx] as usize;
            let cur = pixels[coord];
            if (cur & 1) != target_bit {
                let delta: i16 = if cur == 0 {
                    1
                } else if cur == u8::MAX {
                    -1
                } else {
                    if rand_bit_pos >= rand_buf.len() * 8 {
                        fill_random(rand_buf.as_mut_slice())?;
                        rand_bit_pos = 0;
                    }
                    let dir_bit = (rand_buf[rand_bit_pos / 8] >> (rand_bit_pos % 8)) & 1;
                    rand_bit_pos += 1;
                    if dir_bit == 0 { 1 } else { -1 }
                };
                pixels[coord] = (i16::from(cur) + delta) as u8;
                modified += 1;
            }
        }
    }

    Ok(modified)
}

/// Embeds `data` into `coords` (all remaining shuffled Region 3 coordinates) using
/// HILL distortion costs paired with Syndrome-Trellis Codes (`h = 7`) and ±1 LSB steps.
pub fn embed_bytes_hill_stc(
    img: &mut PngImage,
    coords: &[usize],
    data: &[u8],
) -> Result<u64> {
    embed_bytes_hill_stc_height(img, coords, data, false)
}

/// Embeds `data` into `coords` using HILL distortion costs paired with
/// high-efficiency Syndrome-Trellis Codes (`h = 10`) and ±1 LSB steps (PNG v3).
pub fn embed_bytes_hill_stc_h10(
    img: &mut PngImage,
    coords: &[usize],
    data: &[u8],
) -> Result<u64> {
    embed_bytes_hill_stc_height(img, coords, data, true)
}

/// Compact `u32` Region 3 embedding using `f32` HILL + checkpointed STC (`h = 7`).
pub fn embed_bytes_hill_stc_u32(img: &mut PngImage, coords: &[u32], data: &[u8]) -> Result<u64> {
    embed_bytes_hill_stc_height_u32(img, coords, data, false)
}

/// Compact `u32` Region 3 embedding using `f32` HILL + checkpointed STC (`h = 10`).
pub fn embed_bytes_hill_stc_h10_u32(
    img: &mut PngImage,
    coords: &[u32],
    data: &[u8],
) -> Result<u64> {
    embed_bytes_hill_stc_height_u32(img, coords, data, true)
}

/// Compact `u32` Region 3 embedding using `f32` HILL + double-layered ternary `±1` STC (`PNG v4`).
pub fn embed_bytes_hill_stc_ternary_u32(
    img: &mut PngImage,
    coords: &[u32],
    data: &[u8],
) -> Result<u64> {
    embed_bytes_hill_stc_ternary_wet_u32(img, coords, &[], data)
}

/// Wet-paper-aware ternary `±1` STC (`PNG v4`) embedder leaving any `wet_mask[c] == true` untouched.
pub fn embed_bytes_hill_stc_ternary_wet_u32(
    img: &mut PngImage,
    coords: &[u32],
    wet_mask: &[bool],
    data: &[u8],
) -> Result<u64> {
    let msg_bits = bytes_to_bits_lsb(data);
    let hill_costs = compute_hill_costs_f32(img);
    let cover_pixels: Vec<u8> = coords.iter().map(|&c| img.pixels[c as usize]).collect();
    let coord_costs: Vec<f32> = coords
        .iter()
        .map(|&c| {
            let idx = c as usize;
            if wet_mask.get(idx).copied().unwrap_or(false) {
                f32::INFINITY
            } else {
                hill_costs[idx]
            }
        })
        .collect();

    let stego_pixels = stc_embed_ternary_pm1_h7_f32(&cover_pixels, &coord_costs, &msg_bits)?;
    let mut modified: u64 = 0;
    for (&c, (&before, &after)) in coords.iter().zip(cover_pixels.iter().zip(stego_pixels.iter())) {
        if before != after {
            img.pixels[c as usize] = after;
            modified += 1;
        }
    }
    Ok(modified)
}

/// Wet-paper-aware `h = 7` STC embedder (`1.0` dry cost, `f32::INFINITY` wet cost) for fixed slice headers.
pub fn embed_bytes_stc_h7_wet_u32(
    img: &mut PngImage,
    coords: &[u32],
    wet_mask: &[bool],
    data: &[u8],
) -> Result<u64> {
    let msg_bits = bytes_to_bits_lsb(data);
    let cover_bits: Vec<u8> = coords.iter().map(|&c| img.pixels[c as usize] & 1).collect();
    let costs: Vec<f32> = coords
        .iter()
        .map(|&c| {
            if wet_mask.get(c as usize).copied().unwrap_or(false) {
                f32::INFINITY
            } else {
                1.0
            }
        })
        .collect();
    let stego_bits = stc_embed_h7_f32(&cover_bits, &costs, &msg_bits)?;
    apply_stc_pm1_flips_u32(&mut img.pixels, coords, &cover_bits, &stego_bits)
}

/// Wet-paper-aware HILL + STC embedder supporting `PngV2HillStc7`, `PngV3HillStc10`, and `PngV4TernaryStc`.
pub fn embed_bytes_hill_stc_wet_u32(
    img: &mut PngImage,
    coords: &[u32],
    wet_mask: &[bool],
    data: &[u8],
    mode: EmbeddingMode,
) -> Result<u64> {
    if mode == EmbeddingMode::PngV4TernaryStc {
        return embed_bytes_hill_stc_ternary_wet_u32(img, coords, wet_mask, data);
    }
    let msg_bits = bytes_to_bits_lsb(data);
    let hill_costs = compute_hill_costs_f32(img);
    let cover_bits: Vec<u8> = coords.iter().map(|&c| img.pixels[c as usize] & 1).collect();
    let coord_costs: Vec<f32> = coords
        .iter()
        .map(|&c| {
            let idx = c as usize;
            if wet_mask.get(idx).copied().unwrap_or(false) {
                f32::INFINITY
            } else {
                hill_costs[idx]
            }
        })
        .collect();

    let stego_bits = match mode {
        EmbeddingMode::PngV3HillStc10 => stc_embed_h10_f32(&cover_bits, &coord_costs, &msg_bits)?,
        _ => stc_embed_h7_f32(&cover_bits, &coord_costs, &msg_bits)?,
    };

    apply_stc_pm1_flips_u32(&mut img.pixels, coords, &cover_bits, &stego_bits)
}

/// Extracts `byte_len` bytes encoded via `PNG v4` double-layered ternary `±1` STC (`h = 7`).
pub fn extract_bytes_stc_ternary_u32(
    pixels: &[u8],
    coords: &[u32],
    byte_len: usize,
) -> Result<Vec<u8>> {
    let needed_bits = byte_len
        .checked_mul(8)
        .ok_or(RibbonError::AuthenticationFailed)?;
    let stego_pixels: Vec<u8> = coords.iter().map(|&c| pixels[c as usize]).collect();
    if stego_pixels.len() < needed_bits {
        return Err(RibbonError::AuthenticationFailed);
    }
    let msg_bits = stc_extract_ternary_pm1_h7(&stego_pixels, needed_bits);
    Ok(bits_to_bytes_lsb(&msg_bits))
}

fn embed_bytes_hill_stc_height(
    img: &mut PngImage,
    coords: &[usize],
    data: &[u8],
    high_efficiency_h10: bool,
) -> Result<u64> {
    let msg_bits = bytes_to_bits_lsb(data);
    let hill_costs = compute_hill_costs(img);

    let cover_bits: Vec<u8> = coords.iter().map(|&c| img.pixels[c] & 1).collect();
    let coord_costs: Vec<f64> = coords.iter().map(|&c| hill_costs[c]).collect();

    let stego_bits = if high_efficiency_h10 {
        stc_embed_h10(&cover_bits, &coord_costs, &msg_bits)?
    } else {
        stc_embed_h7(&cover_bits, &coord_costs, &msg_bits)?
    };

    let coords_u32: Vec<u32> = coords.iter().map(|&c| c as u32).collect();
    apply_stc_pm1_flips_u32(&mut img.pixels, &coords_u32, &cover_bits, &stego_bits)
}

fn embed_bytes_hill_stc_height_u32(
    img: &mut PngImage,
    coords: &[u32],
    data: &[u8],
    high_efficiency_h10: bool,
) -> Result<u64> {
    let msg_bits = bytes_to_bits_lsb(data);
    let hill_costs = compute_hill_costs_f32(img);

    let cover_bits: Vec<u8> = coords.iter().map(|&c| img.pixels[c as usize] & 1).collect();
    let coord_costs: Vec<f32> = coords.iter().map(|&c| hill_costs[c as usize]).collect();

    let stego_bits = if high_efficiency_h10 {
        stc_embed_h10_f32(&cover_bits, &coord_costs, &msg_bits)?
    } else {
        stc_embed_h7_f32(&cover_bits, &coord_costs, &msg_bits)?
    };

    apply_stc_pm1_flips_u32(&mut img.pixels, coords, &cover_bits, &stego_bits)
}

fn apply_stc_pm1_flips_u32(
    pixels: &mut [u8],
    coords: &[u32],
    cover_bits: &[u8],
    stego_bits: &[u8],
) -> Result<u64> {
    let mut rand_buf = Zeroizing::new([0u8; 64]);
    let mut rand_bit_pos = rand_buf.len() * 8;
    let mut modified: u64 = 0;

    for (&coord_u32, (&orig_bit, &target_bit)) in
        coords.iter().zip(cover_bits.iter().zip(stego_bits.iter()))
    {
        if orig_bit != target_bit {
            let coord = coord_u32 as usize;
            let cur = pixels[coord];
            let delta: i16 = if cur == 0 {
                1
            } else if cur == u8::MAX {
                -1
            } else {
                if rand_bit_pos >= rand_buf.len() * 8 {
                    fill_random(rand_buf.as_mut_slice())?;
                    rand_bit_pos = 0;
                }
                let dir_bit = (rand_buf[rand_bit_pos / 8] >> (rand_bit_pos % 8)) & 1;
                rand_bit_pos += 1;
                if dir_bit == 0 { 1 } else { -1 }
            };
            pixels[coord] = (i16::from(cur) + delta) as u8;
            modified += 1;
        }
    }

    Ok(modified)
}

/// Extracts `byte_len` bytes (LSB-first per byte) from `pixels` at `coords`.
pub fn extract_bytes_lsb(pixels: &[u8], coords: &[usize], byte_len: usize) -> Result<Vec<u8>> {
    let coords_u32: Vec<u32> = coords.iter().map(|&c| c as u32).collect();
    extract_bytes_lsb_u32(pixels, &coords_u32, byte_len)
}

/// Compact `u32`-coordinate LSB extractor matching `extract_bytes_lsb`.
pub fn extract_bytes_lsb_u32(pixels: &[u8], coords: &[u32], byte_len: usize) -> Result<Vec<u8>> {
    let needed_bits = byte_len
        .checked_mul(8)
        .ok_or(RibbonError::AuthenticationFailed)?;
    if coords.len() < needed_bits {
        return Err(RibbonError::AuthenticationFailed);
    }

    let mut out = vec![0u8; byte_len];
    for (byte_idx, out_byte) in out.iter_mut().enumerate() {
        let mut acc = 0u8;
        for bit_idx in 0..8 {
            let coord = coords[byte_idx * 8 + bit_idx] as usize;
            acc |= (pixels[coord] & 1) << bit_idx;
        }
        *out_byte = acc;
    }
    Ok(out)
}

/// Encodes `img` to PNG, applies lossless pixel-preserving `oxipng`, and verifies
/// via in-memory re-parse that every pixel byte matches `img.pixels` identically.
///
/// Returns `(final_png_bytes, pre_oxipng_len)`.
pub fn encode_and_optimize_png(img: &PngImage, oxipng_preset: u8) -> Result<(Vec<u8>, usize)> {
    let mut raw_png = Vec::new();
    {
        let mut encoder = Encoder::new(&mut raw_png, img.width, img.height);
        encoder.set_color(img.color_type);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder
            .write_header()
            .map_err(|err| RibbonError::Codec(format!("PNG header encode failed: {err}")))?;
        writer
            .write_image_data(&img.pixels)
            .map_err(|err| RibbonError::Codec(format!("PNG pixel encode failed: {err}")))?;
    }
    let pre_oxipng_bytes = raw_png.len();

    let optimized = if oxipng_preset == 0 {
        raw_png
    } else {
        let mut opts = OxiOptions::from_preset(oxipng_preset.min(6));
        opts.optimize_alpha = false;
        opts.bit_depth_reduction = false;
        opts.color_type_reduction = false;
        opts.palette_reduction = false;
        opts.grayscale_reduction = false;
        opts.scale_16 = false;
        opts.interlace = Some(false);
        opts.strip = StripChunks::None;

        optimize_from_memory(&raw_png, &opts)
            .map_err(|err| RibbonError::Codec(format!("oxipng optimization failed: {err}")))?
    };

    // Self-verification: re-parse in memory and confirm exact pixel-byte identity.
    let reparsed = decode_validated_png(&optimized)?;
    if reparsed.width != img.width
        || reparsed.height != img.height
        || reparsed.color_type != img.color_type
        || reparsed.pixels != img.pixels
    {
        return Err(RibbonError::Codec(
            "internal integrity error: oxipng output altered pixel values".into(),
        ));
    }

    Ok((optimized, pre_oxipng_bytes))
}

/// Ancillary chunks that change how a decoder displays the pixels, so re-encoding must keep them.
///
/// `tRNS` is deliberately not copied: for RGB covers it holds a colour key, and an LSB change can
/// turn a pixel into (or out of) a match, which would make it transparent. Text, time and
/// `eXIf` chunks are dropped because they can carry personal metadata.
const COLOUR_CHUNKS: [&[u8; 4]; 5] = [b"iCCP", b"sRGB", b"gAMA", b"cHRM", b"pHYs"];

/// Copies the colour and physical-size chunks of `cover_png` into `stego_png` (right after `IHDR`).
///
/// `encode_and_optimize_png` rebuilds the file from raw pixels, which would otherwise silently
/// drop the cover's colour profile and change how the stego image looks (audit CP-05). Chunks the
/// stego already has are not duplicated. If the cover cannot be parsed, `stego_png` is returned
/// unchanged.
#[must_use]
pub fn copy_colour_chunks(cover_png: &[u8], stego_png: Vec<u8>) -> Vec<u8> {
    const SIG: usize = 8;
    const IHDR_END: usize = SIG + 4 + 4 + 13 + 4;
    let mut keep: Vec<&[u8]> = Vec::new();
    let mut pos = SIG;
    while pos + 12 <= cover_png.len() {
        let len = u32::from_be_bytes([cover_png[pos], cover_png[pos + 1], cover_png[pos + 2], cover_png[pos + 3]]) as usize;
        let end = pos.saturating_add(12).saturating_add(len);
        if end > cover_png.len() {
            break;
        }
        let kind: &[u8] = &cover_png[pos + 4..pos + 8];
        if kind == b"IDAT" || kind == b"IEND" {
            break;
        }
        if COLOUR_CHUNKS.iter().any(|k| k.as_slice() == kind) && !has_chunk(stego_png.as_slice(), kind) {
            keep.push(&cover_png[pos..end]);
        }
        pos = end;
    }
    if keep.is_empty() || stego_png.len() < IHDR_END {
        return stego_png;
    }
    let mut out = Vec::with_capacity(stego_png.len() + keep.iter().map(|c| c.len()).sum::<usize>());
    out.extend_from_slice(&stego_png[..IHDR_END]);
    for chunk in keep {
        out.extend_from_slice(chunk);
    }
    out.extend_from_slice(&stego_png[IHDR_END..]);
    out
}

/// Returns `true` if `png` contains a chunk of type `kind` before its first `IDAT`.
fn has_chunk(png: &[u8], kind: &[u8]) -> bool {
    let mut pos = 8;
    while pos + 12 <= png.len() {
        let len = u32::from_be_bytes([png[pos], png[pos + 1], png[pos + 2], png[pos + 3]]) as usize;
        let t = &png[pos + 4..pos + 8];
        if t == kind {
            return true;
        }
        if t == b"IDAT" || t == b"IEND" {
            return false;
        }
        pos = pos.saturating_add(12).saturating_add(len);
    }
    false
}

#[cfg(test)]
pub(crate) mod test_helpers {
    use oxipng::{Options as OxiOptions, optimize_from_memory};
    use png::{BitDepth, ColorType, Encoder};

    pub fn make_synthetic_png(
        width: u32,
        height: u32,
        color_type: ColorType,
        bit_depth: BitDepth,
        interlaced: bool,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = Encoder::new(&mut out, width, height);
        enc.set_color(color_type);
        enc.set_depth(bit_depth);
        if color_type == ColorType::Indexed {
            enc.set_palette(vec![0, 0, 0, 255, 255, 255]);
        }
        let bpp = match (color_type, bit_depth) {
            (ColorType::Rgb, BitDepth::Eight) => 3,
            (ColorType::Rgba, BitDepth::Eight) => 4,
            (ColorType::Rgb, BitDepth::Sixteen) => 6,
            (ColorType::Grayscale, BitDepth::Eight) => 1,
            (ColorType::Indexed, BitDepth::Eight) => 1,
            _ => 1,
        };
        let mut data = vec![0u8; (width as usize) * (height as usize) * bpp];
        for (i, b) in data.iter_mut().enumerate() {
            *b = match color_type {
                ColorType::Indexed => (i % 2) as u8,
                ColorType::Rgba if i % 4 == 3 => {
                    // Mix fully transparent and opaque pixels
                    if (i / 4) % 5 == 0 { 0 } else { 255 }
                }
                _ => ((i.wrapping_mul(37)).wrapping_add(13)) as u8,
            };
        }
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(&data).unwrap();
        drop(writer);
        if interlaced {
            let mut opts = OxiOptions::from_preset(1);
            opts.interlace = Some(true);
            return optimize_from_memory(&out, &opts).unwrap();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use png::{BitDepth, ColorType};

    use super::test_helpers::make_synthetic_png;
    use super::{
        BOOTSTRAP_BITS, decode_validated_png, embed_bytes_pm1, encode_and_optimize_png,
        extract_bytes_lsb, inspect_png_capacity, partition_bootstrap_and_remaining,
    };
    use crate::error::RibbonError;

    #[test]
    fn rejects_indexed_grayscale_16bit_and_interlaced_pngs() {
        let indexed = make_synthetic_png(64, 64, ColorType::Indexed, BitDepth::Eight, false);
        assert!(matches!(
            decode_validated_png(&indexed),
            Err(RibbonError::UnsupportedCarrier(_))
        ));

        let gray = make_synthetic_png(64, 64, ColorType::Grayscale, BitDepth::Eight, false);
        assert!(matches!(
            decode_validated_png(&gray),
            Err(RibbonError::UnsupportedCarrier(_))
        ));

        let rgb16 = make_synthetic_png(64, 64, ColorType::Rgb, BitDepth::Sixteen, false);
        assert!(matches!(
            decode_validated_png(&rgb16),
            Err(RibbonError::UnsupportedCarrier(_))
        ));

        let interlaced = make_synthetic_png(64, 64, ColorType::Rgb, BitDepth::Eight, true);
        assert!(matches!(
            decode_validated_png(&interlaced),
            Err(RibbonError::UnsupportedCarrier(_))
        ));
    }

    #[test]
    fn rgba_skips_transparent_pixels_and_oxipng_preserves_exact_pixels() {
        let raw_rgba = make_synthetic_png(80, 80, ColorType::Rgba, BitDepth::Eight, false);
        let cap = inspect_png_capacity(&raw_rgba).unwrap();
        // 80*80 = 6400 pixels, 1/5 have alpha==0 -> 5120 eligible pixels
        assert_eq!(cap.eligible_units, 5120);
        assert_eq!(cap.eligible_bits, 5120 * 3);

        let mut img = decode_validated_png(&raw_rgba).unwrap();
        let orig_pixels = img.pixels.clone();

        let (boot_coords, rem) = partition_bootstrap_and_remaining(&img).unwrap();
        assert_eq!(boot_coords.len(), BOOTSTRAP_BITS);

        let msg = [0xA7u8; 40];
        let payload = b"hello flower-ribbon!";
        let _ = embed_bytes_pm1(&mut img.pixels, &boot_coords, &msg).unwrap();
        let _ = embed_bytes_pm1(&mut img.pixels, &rem, payload).unwrap();

        // Alpha bytes and all RGB bytes of alpha==0 pixels must remain untouched
        for (px_before, px_after) in orig_pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(img.pixels.as_chunks::<4>().0.iter())
        {
            assert_eq!(px_before[3], px_after[3]);
            if px_before[3] == 0 {
                assert_eq!(px_before, px_after);
            }
        }

        let (optimized, pre_len) = encode_and_optimize_png(&img, 2).unwrap();
        assert!(optimized.len() <= pre_len || !optimized.is_empty());

        let reparsed = decode_validated_png(&optimized).unwrap();
        assert_eq!(reparsed.pixels, img.pixels);

        let (boot2, rem2) = partition_bootstrap_and_remaining(&reparsed).unwrap();
        assert_eq!(boot2, boot_coords);
        assert_eq!(rem2, rem);
        assert_eq!(
            extract_bytes_lsb(&reparsed.pixels, &boot2, 40).unwrap(),
            msg
        );
        assert_eq!(
            extract_bytes_lsb(&reparsed.pixels, &rem2, payload.len()).unwrap(),
            payload
        );
    }
}
