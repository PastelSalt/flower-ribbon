//! Header-only input caps (audit CP-04): crafted dimensions must be rejected before any buffer is
//! allocated, with a clean `UnsupportedCarrier` error instead of an allocation abort.

mod common;

use ribbon_core::carrier::jpeg::parse_baseline_jpeg_meta;
use ribbon_core::carrier::png::decode_validated_png;
use ribbon_core::carrier::{MAX_IMAGE_DIM, MAX_IMAGE_PIXELS, check_image_dimensions};
use ribbon_core::error::RibbonError;
use ribbon_core::pipeline::{HideOptions, hide_jpeg_in_memory, hide_png_in_memory, inspect_carrier_capacity};

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
    out
}

/// A structurally valid PNG whose IHDR declares `w x h` RGB8 but which carries almost no pixels.
fn png_with_declared_size(w: u32, h: u32) -> Vec<u8> {
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend(chunk(b"IHDR", &ihdr));
    png.extend(chunk(b"IDAT", &[0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01]));
    png.extend(chunk(b"IEND", &[]));
    png
}

fn jpeg_with_sof_patch(patch: impl FnOnce(&mut [u8])) -> Vec<u8> {
    let mut jpeg = common::cover("cover-420.jpg");
    let pos = jpeg.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    // marker(2) length(2) precision(1) height(2) width(2) components(1) then 3 bytes per component
    patch(&mut jpeg[pos + 4..]);
    jpeg
}

fn is_range_error(e: &RibbonError) -> bool {
    matches!(e, RibbonError::UnsupportedCarrier(m) if m.contains("outside the supported range"))
}

#[test]
fn dimension_helper_accepts_normal_and_rejects_extremes() {
    assert!(check_image_dimensions(4000, 3000).is_ok());
    assert!(check_image_dimensions(MAX_IMAGE_DIM, 3000).is_ok());
    assert!(check_image_dimensions(0, 10).is_err());
    assert!(check_image_dimensions(MAX_IMAGE_DIM + 1, 1).is_err());
    let side = (MAX_IMAGE_PIXELS as f64).sqrt() as u32 + 2;
    assert!(check_image_dimensions(side, side).is_err());
}

#[test]
fn huge_declared_png_is_rejected_before_allocation() {
    // 30000 x 30000 RGB8 would need 2.7 GB for pixels alone.
    let png = png_with_declared_size(30_000, 30_000);
    assert!(is_range_error(&decode_validated_png(&png).unwrap_err()));
    assert!(is_range_error(
        &hide_png_in_memory(&png, b"x", "x.txt", b"pw", &HideOptions::default()).unwrap_err()
    ));
    assert!(is_range_error(&inspect_carrier_capacity(&png).unwrap_err()));
}

#[test]
fn normal_png_is_still_accepted() {
    assert!(decode_validated_png(&common::cover("cover-rgb-224.png")).is_ok());
}

#[test]
fn huge_declared_jpeg_is_rejected_before_allocation() {
    let jpeg = jpeg_with_sof_patch(|seg| {
        seg[1..3].copy_from_slice(&60_000u16.to_be_bytes());
        seg[3..5].copy_from_slice(&60_000u16.to_be_bytes());
    });
    assert!(is_range_error(&parse_baseline_jpeg_meta(&jpeg).unwrap_err()));
    assert!(is_range_error(
        &hide_jpeg_in_memory(&jpeg, b"x", "x.txt", b"pw", &HideOptions::default()).unwrap_err()
    ));
    assert!(is_range_error(&inspect_carrier_capacity(&jpeg).unwrap_err()));
}

#[test]
fn jpeg_with_bad_precision_or_sampling_is_rejected() {
    let twelve_bit = jpeg_with_sof_patch(|seg| seg[0] = 12);
    assert!(matches!(
        parse_baseline_jpeg_meta(&twelve_bit),
        Err(RibbonError::UnsupportedCarrier(m)) if m.contains("precision")
    ));
    let bad_sampling = jpeg_with_sof_patch(|seg| seg[7] = 0x00); // component 0: h = 0, v = 0
    assert!(matches!(
        parse_baseline_jpeg_meta(&bad_sampling),
        Err(RibbonError::UnsupportedCarrier(m)) if m.contains("sampling")
    ));
    let too_big_sampling = jpeg_with_sof_patch(|seg| seg[7] = 0x99);
    assert!(parse_baseline_jpeg_meta(&too_big_sampling).is_err());
}

#[test]
fn normal_jpegs_are_still_accepted() {
    for name in ["cover-420.jpg", "cover-444.jpg"] {
        assert!(parse_baseline_jpeg_meta(&common::cover(name)).is_ok(), "{name}");
    }
}

/// `CP-07`: HILL+STC needs about 100 bytes per pixel and minutes of CPU, so very large covers are
/// refused up front with a message that names the way out.
#[test]
fn huge_cover_is_refused_by_stc_modes_with_a_helpful_message() {
    use png::{BitDepth, ColorType, Encoder};
    use ribbon_core::format::EmbeddingMode;
    let (w, h) = (4100u32, 4100u32); // 16.8 MP, solid colour so the file stays tiny
    let mut png_bytes = Vec::new();
    {
        let mut enc = Encoder::new(&mut png_bytes, w, h);
        enc.set_color(ColorType::Rgb);
        enc.set_depth(BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(&vec![120u8; (w * h * 3) as usize]).unwrap();
    }
    for mode in [EmbeddingMode::PngV2HillStc7, EmbeddingMode::PngV3HillStc10, EmbeddingMode::PngV4TernaryStc] {
        let mut opts = HideOptions::default();
        opts.embedding_mode = mode;
        match hide_png_in_memory(&png_bytes, b"x", "x.txt", b"pw", &opts) {
            Err(RibbonError::InvalidInput(m)) => assert!(m.contains("png-v1"), "{m}"),
            other => panic!("{mode:?}: expected InvalidInput, got {:?}", other.map(|o| o.embedding_mode)),
        }
    }
}
