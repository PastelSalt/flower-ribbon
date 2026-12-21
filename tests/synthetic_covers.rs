//! Round-trip tests that run on every machine: they use the committed synthetic covers in
//! `tests/fixtures/covers/` instead of the gitignored `samples/` directory, so the JPEG paths
//! can never pass vacuously.

mod common;

use std::process::Command;

use dct_io::read_coefficients;
use ribbon_core::carrier::jpeg::{decode_validated_jpeg, jpeg_eoi_end_offset};
use ribbon_core::error::RibbonError;
use ribbon_core::format::EmbeddingMode;
use ribbon_core::format::vault::{RibbonVault, VaultEntry};
use ribbon_core::pipeline::{
    inspect_carrier_capacity, ExtractOptions, HideOptions, extract_jpeg_from_memory, extract_png_from_memory,
    extract_vault_from_memory, hide_jpeg_in_memory, hide_png_in_memory, hide_vault_in_memory,
};
use ribbon_eval::report::extract_app_segments;
use tempfile::tempdir;

const PAYLOAD: &[u8] = "synthetic cover payload: 艦上LOYALTY\n".as_bytes();

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_ribbon-cli")
}

fn count_wet_y_acs(jpeg: &[u8]) -> usize {
    read_coefficients(jpeg).unwrap().components[0]
        .blocks
        .iter()
        .flat_map(|b| b[1..].iter())
        .filter(|&&c| c.abs() < 2)
        .count()
}

fn with_exif(jpeg: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(jpeg.len() + 20);
    out.extend_from_slice(&jpeg[..2]);
    out.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x10]);
    out.extend_from_slice(b"Exif\0\0TestMeta");
    out.extend_from_slice(&jpeg[2..]);
    out
}

#[test]
fn png_all_modes_roundtrip_on_synthetic_cover() {
    let cover = common::cover("cover-rgb-224.png");
    for mode in [
        EmbeddingMode::PngV1Lsb,
        EmbeddingMode::PngV2HillStc7,
        EmbeddingMode::PngV3HillStc10,
        EmbeddingMode::PngV4TernaryStc,
    ] {
        let mut opts = HideOptions::default();
        opts.embedding_mode = mode;
        opts.oxipng_preset = 0;
        let hidden = hide_png_in_memory(&cover, PAYLOAD, "note.txt", b"synthetic-pw", &opts)
            .unwrap_or_else(|e| panic!("{mode:?}: {e}"));
        assert_eq!(hidden.embedding_mode, mode);
        let out = extract_png_from_memory(&hidden.stego_png, b"synthetic-pw", &ExtractOptions::default())
            .unwrap();
        assert_eq!(out.data.as_slice(), PAYLOAD, "{mode:?}");
        assert!(matches!(
            extract_png_from_memory(&hidden.stego_png, b"wrong", &ExtractOptions::default()),
            Err(RibbonError::AuthenticationFailed)
        ));
    }
}

#[test]
fn jpeg_420_and_444_roundtrip_preserves_wet_acs_and_exif() {
    for name in ["cover-420.jpg", "cover-444.jpg"] {
        let cover = with_exif(&common::cover(name));
        let wet_before = count_wet_y_acs(&cover);
        let hidden =
            hide_jpeg_in_memory(&cover, PAYLOAD, "note.txt", b"jpeg-synth-pw", &HideOptions::default())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(hidden.embedding_mode, EmbeddingMode::JpegUerdStc7, "{name}");

        // Zero alterations of |AC| < 2 coefficients (wet paper) and zero shrinkage of |AC| >= 2.
        assert_eq!(wet_before, count_wet_y_acs(&hidden.stego_bytes), "wet ACs changed in {name}");
        assert_eq!(
            extract_app_segments(&cover),
            extract_app_segments(&hidden.stego_bytes),
            "APP segments altered in {name}"
        );
        decode_validated_jpeg(&hidden.stego_bytes).unwrap();

        let out =
            extract_jpeg_from_memory(&hidden.stego_bytes, b"jpeg-synth-pw", &ExtractOptions::default())
                .unwrap();
        assert_eq!(out.data.as_slice(), PAYLOAD, "{name}");
        assert!(matches!(
            extract_jpeg_from_memory(&hidden.stego_bytes, b"wrong", &ExtractOptions::default()),
            Err(RibbonError::AuthenticationFailed)
        ));
    }
}

#[test]
fn jpeg_vault_roundtrip_and_clean_jpeg_fails_uniformly() {
    let cover = common::cover("cover-420.jpg");
    assert!(matches!(
        extract_vault_from_memory(&cover, b"probe-pw", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
    let vault = RibbonVault {
        entries: vec![
            VaultEntry::from_bytes("a.txt", b"first".to_vec(), 0).unwrap(),
            VaultEntry::from_bytes("a.txt", b"second".to_vec(), 0).unwrap(),
        ],
    };
    let hidden = hide_vault_in_memory(&cover, &vault, b"jpg-vault", &HideOptions::default()).unwrap();
    let out =
        extract_vault_from_memory(&hidden.stego_bytes, b"jpg-vault", &ExtractOptions::default())
            .unwrap();
    assert_eq!(out.vault.entries.len(), 2);
    assert_eq!(out.vault.entries[1].sanitized_name, "a (2).txt");
}

#[test]
fn jpeg_overflow_tail_roundtrip_tamper_and_truncation() {
    let cover = common::cover("cover-420.jpg");
    let payload = common::lcg_bytes(300_000, 99);
    let mut opts = HideOptions::default();
    opts.allow_overflow = true;
    let hidden = hide_jpeg_in_memory(&cover, &payload, "big.bin", b"tail-pw", &opts).unwrap();
    assert_eq!(hidden.embedding_mode, EmbeddingMode::AppendedTail);

    let eoi_end = jpeg_eoi_end_offset(&hidden.stego_bytes).unwrap();
    assert_eq!((hidden.stego_bytes.len() - eoi_end) as u64, hidden.payload_cipher_len);

    let out = extract_jpeg_from_memory(&hidden.stego_bytes, b"tail-pw", &ExtractOptions::default())
        .unwrap();
    assert_eq!(out.data.as_slice(), payload.as_slice());

    // Truncation by 1 byte and by many bytes, extension, and a flipped tail byte all fail uniformly.
    for cut in [1usize, 17, 4096] {
        let truncated = &hidden.stego_bytes[..hidden.stego_bytes.len() - cut];
        assert!(
            matches!(
                extract_jpeg_from_memory(truncated, b"tail-pw", &ExtractOptions::default()),
                Err(RibbonError::AuthenticationFailed)
            ),
            "cut {cut}"
        );
    }
    let mut extended = hidden.stego_bytes.clone();
    extended.push(0);
    assert!(matches!(
        extract_jpeg_from_memory(&extended, b"tail-pw", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
    let mut flipped = hidden.stego_bytes.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 0x01;
    assert!(matches!(
        extract_jpeg_from_memory(&flipped, b"tail-pw", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
}

#[test]
fn png_overflow_tail_truncation_by_many_bytes_fails() {
    let cover = common::cover("cover-tiny-48.png");
    let payload = common::lcg_bytes(20_000, 5);
    let mut opts = HideOptions::default();
    opts.allow_overflow = true;
    opts.oxipng_preset = 0;
    let hidden = hide_png_in_memory(&cover, &payload, "big.bin", b"png-tail-pw", &opts).unwrap();
    assert_eq!(hidden.embedding_mode, EmbeddingMode::AppendedTail);
    for cut in [1usize, 33, 1000] {
        let truncated = &hidden.stego_png[..hidden.stego_png.len() - cut];
        assert!(
            matches!(
                extract_png_from_memory(truncated, b"png-tail-pw", &ExtractOptions::default()),
                Err(RibbonError::AuthenticationFailed)
            ),
            "cut {cut}"
        );
    }
}

#[test]
fn cli_roundtrips_png_and_jpeg_synthetic_covers() {
    let dir = tempdir().unwrap();
    let payload_path = dir.path().join("note.txt");
    std::fs::write(&payload_path, PAYLOAD).unwrap();

    for (cover_name, stego_name) in [("cover-rgb-224.png", "s.png"), ("cover-420.jpg", "s.jpg")] {
        let cover_path = dir.path().join(cover_name);
        std::fs::write(&cover_path, common::cover(cover_name)).unwrap();
        let stego_path = dir.path().join(stego_name);
        let out_dir = dir.path().join(format!("out-{stego_name}"));

        let hide = Command::new(cli_bin())
            .args([
                "hide", "--cover", cover_path.to_str().unwrap(), "--payload",
                payload_path.to_str().unwrap(), "--out", stego_path.to_str().unwrap(),
                "--password-env", "RIBBON_SYNTH_PW",
            ])
            .env("RIBBON_SYNTH_PW", "cli-synth-pass")
            .status()
            .unwrap();
        assert!(hide.success(), "hide {cover_name}");

        let extract = Command::new(cli_bin())
            .args([
                "extract", "--stego", stego_path.to_str().unwrap(), "--out-dir",
                out_dir.to_str().unwrap(), "--password-env", "RIBBON_SYNTH_PW",
            ])
            .env("RIBBON_SYNTH_PW", "cli-synth-pass")
            .status()
            .unwrap();
        assert!(extract.success(), "extract {cover_name}");
        assert_eq!(std::fs::read(out_dir.join("note.txt")).unwrap(), PAYLOAD);
    }
}

#[test]
fn progressive_jpeg_header_is_rejected_with_real_sof2() {
    // Take a real baseline JPEG and rewrite its SOF0 marker (0xFFC0) to SOF2 (0xFFC2), so the
    // rest of the file is a structurally real JPEG and only the frame type differs.
    let mut jpeg = common::cover("cover-420.jpg");
    let pos = jpeg
        .windows(2)
        .position(|w| w == [0xFF, 0xC0])
        .expect("baseline cover has SOF0");
    jpeg[pos + 1] = 0xC2;
    assert!(matches!(
        hide_jpeg_in_memory(&jpeg, b"abc", "a.txt", b"pw", &HideOptions::default()),
        Err(RibbonError::UnsupportedCarrier(_))
    ));
}

#[test]
fn production_kdf_hide_and_extract_roundtrip() {
    // Everything else in this suite runs with the weak `test-fast-kdf` Argon2id. This one test
    // proves the real production parameters still work end to end.
    let cover = common::cover("cover-rgb-224.png");
    let hide_opts = HideOptions::default().with_production_kdf();
    let hidden = hide_png_in_memory(&cover, PAYLOAD, "note.txt", b"production-kdf-pw", &hide_opts).unwrap();
    let ok = extract_png_from_memory(
        &hidden.stego_png,
        b"production-kdf-pw",
        &ExtractOptions::default().with_production_kdf(),
    )
    .unwrap();
    assert_eq!(ok.data.as_slice(), PAYLOAD);
    // Files made with production parameters must NOT open with the fast test parameters.
    assert!(matches!(
        extract_png_from_memory(&hidden.stego_png, b"production-kdf-pw", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
}

/// `CP-01`: the capacity the gate reports must be reachable. Before the fix the gate promised every
/// dry coefficient, but wet-paper STC fills only about 40 %, so `hide` failed late and (without
/// `--allow-overflow`) with a confusing number.
#[test]
fn jpeg_payload_at_the_reported_capacity_always_embeds() {
    for name in ["cover-420.jpg", "cover-444.jpg"] {
        let cover = common::cover(name);
        let cap = inspect_carrier_capacity(&cover).unwrap();
        // Random bytes do not compress; the AEAD tag adds 16 bytes to the cipher length.
        let n = (cap.max_payload_cipher_bytes - 16) as usize;
        let payload = common::lcg_bytes(n, 99);
        // Every hide draws a fresh random key and therefore a different lattice shuffle.
        for round in 0..8 {
            let out = hide_jpeg_in_memory(&cover, &payload, "full.bin", b"pw", &HideOptions::default())
                .unwrap_or_else(|e| panic!("{name} round {round}: {e}"));
            assert_eq!(out.embedding_mode, EmbeddingMode::JpegUerdStc7);
            let back = extract_jpeg_from_memory(&out.stego_bytes, b"pw", &ExtractOptions::default()).unwrap();
            assert_eq!(back.data.as_slice(), payload.as_slice());
        }
    }
}

#[test]
fn jpeg_over_the_reported_capacity_fails_early_or_falls_back_to_the_tail() {
    let cover = common::cover("cover-444.jpg");
    let cap = inspect_carrier_capacity(&cover).unwrap();
    let payload = common::lcg_bytes(cap.max_payload_cipher_bytes as usize + 200, 5);
    match hide_jpeg_in_memory(&cover, &payload, "big.bin", b"pw", &HideOptions::default()) {
        Err(RibbonError::InsufficientCapacity { available_bits, .. }) => {
            assert!(available_bits > 0);
        }
        other => panic!("expected InsufficientCapacity, got {:?}", other.map(|o| o.embedding_mode)),
    }
    let mut opts = HideOptions::default();
    opts.allow_overflow = true;
    let out = hide_jpeg_in_memory(&cover, &payload, "big.bin", b"pw", &opts).unwrap();
    assert_eq!(out.embedding_mode, EmbeddingMode::AppendedTail);
    let back = extract_jpeg_from_memory(&out.stego_bytes, b"pw", &ExtractOptions::default()).unwrap();
    assert_eq!(back.data.as_slice(), payload.as_slice());
}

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
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
    out
}

/// Chunk types of a PNG in file order.
fn chunk_types(png: &[u8]) -> Vec<String> {
    let mut pos = 8;
    let mut out = Vec::new();
    while pos + 12 <= png.len() {
        let len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
        out.push(String::from_utf8_lossy(&png[pos + 4..pos + 8]).into_owned());
        if &png[pos + 4..pos + 8] == b"IEND" {
            break;
        }
        pos += 12 + len;
    }
    out
}

/// A copy of the committed RGB cover with extra ancillary chunks inserted right after `IHDR`.
fn cover_with_metadata() -> Vec<u8> {
    let base = common::cover("cover-rgb-224.png");
    let ihdr_end = 8 + 12 + 13;
    let mut out = base[..ihdr_end].to_vec();
    out.extend(chunk(b"gAMA", &45455u32.to_be_bytes()));
    out.extend(chunk(b"pHYs", &[0, 0, 0x0B, 0x13, 0, 0, 0x0B, 0x13, 1]));
    out.extend(chunk(b"tEXt", b"Author\0someone@example.com"));
    out.extend(chunk(b"tIME", &[0x07, 0xE9, 12, 21, 10, 0, 0]));
    out.extend_from_slice(&base[ihdr_end..]);
    out
}

/// `CP-05`: re-encoding used to drop every ancillary chunk, silently changing gamma and colour.
#[test]
fn png_hide_keeps_colour_chunks_and_drops_text_and_time() {
    let cover = cover_with_metadata();
    assert!(chunk_types(&cover).contains(&"tEXt".to_owned()));
    let out = hide_png_in_memory(&cover, PAYLOAD, "note.txt", b"pw", &HideOptions::default()).unwrap();
    let types = chunk_types(&out.stego_png);
    assert_eq!(&types[..3], ["IHDR", "gAMA", "pHYs"], "{types:?}");
    assert!(!types.contains(&"tEXt".to_owned()) && !types.contains(&"tIME".to_owned()), "{types:?}");
    assert!(types.iter().any(|t| t == "IDAT"));
    let back = extract_png_from_memory(&out.stego_png, b"pw", &ExtractOptions::default()).unwrap();
    assert_eq!(back.data.as_slice(), PAYLOAD);
}

#[test]
fn png_strip_metadata_option_drops_colour_chunks_too() {
    let cover = cover_with_metadata();
    let mut opts = HideOptions::default();
    opts.strip_metadata = true;
    let out = hide_png_in_memory(&cover, PAYLOAD, "note.txt", b"pw", &opts).unwrap();
    let types = chunk_types(&out.stego_png);
    assert!(!types.contains(&"gAMA".to_owned()) && !types.contains(&"pHYs".to_owned()), "{types:?}");
}
