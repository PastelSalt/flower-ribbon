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
    ExtractOptions, HideOptions, extract_jpeg_from_memory, extract_png_from_memory,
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
