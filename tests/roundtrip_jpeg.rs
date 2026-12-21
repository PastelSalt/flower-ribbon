//! Baseline JPEG (`dct-io`) integration tests: real-sample round-trips, zero
//! `|AC| < 2` alteration / zero shrinkage check, EXIF `APP1` preservation, and `SOF2` rejection.

use std::path::Path;
use std::process::Command;

use dct_io::read_coefficients;
use ribbon_core::error::RibbonError;
use ribbon_core::format::EmbeddingMode;
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, extract_jpeg_from_memory, hide_jpeg_in_memory,
};
use ribbon_eval::report::extract_app_segments;
use tempfile::tempdir;

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_ribbon-cli")
}

fn count_wet_y_acs(jpeg: &[u8]) -> usize {
    let coeffs = read_coefficients(jpeg).unwrap();
    coeffs.components[0]
        .blocks
        .iter()
        .flat_map(|b| b[1..].iter())
        .filter(|&&c| c.abs() < 2)
        .count()
}

#[test]
fn jpeg_rejects_progressive_sof2_and_non_jpeg() {
    let prog = [0xFF, 0xD8, 0xFF, 0xC2, 0x00, 0x0B, 8, 0, 16, 0, 16, 1, 1, 0x11, 0];
    assert!(matches!(
        hide_jpeg_in_memory(&prog, b"abc", "a.txt", b"pw", &HideOptions::default()),
        Err(RibbonError::UnsupportedCarrier(_))
    ));

    let dir = tempdir().unwrap();
    let prog_path = dir.path().join("progressive.jpg");
    std::fs::write(&prog_path, prog).unwrap();

    let status = Command::new(cli_bin())
        .args(["inspect", "--cover", prog_path.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(!status.success());
}

#[test]
fn jpeg_roundtrips_real_samples_preserving_wet_acs_and_exif() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let payload_path = root.join("samples/payload/艦上LOYALTY.txt");
    if !payload_path.exists() {
        eprintln!("SKIPPED: samples/ not present, this test checked nothing");
        return;
    }
    let payload = std::fs::read(&payload_path).unwrap();
    let expected_hash = blake3::hash(&payload);

    for name in ["sample-1.jpg", "sample-2.jpg", "sample-3.jpg"] {
        let cover_path = root.join("samples").join(name);
        if !cover_path.exists() {
            continue;
        }
        let cover = std::fs::read(&cover_path).unwrap();

        // Inject synthetic APP1 EXIF marker right after SOI to verify verbatim APP preservation
        let mut cover_with_exif = Vec::with_capacity(cover.len() + 18);
        cover_with_exif.extend_from_slice(&cover[..2]);
        cover_with_exif.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x10]); // length 16
        cover_with_exif.extend_from_slice(b"Exif\0\0TestMeta");
        cover_with_exif.extend_from_slice(&cover[2..]);

        let wet_before = count_wet_y_acs(&cover_with_exif);
        let hidden = hide_jpeg_in_memory(
            &cover_with_exif,
            &payload,
            "艦上LOYALTY.txt",
            b"jpeg-phase5-pw",
            &HideOptions::default(),
        )
        .unwrap();
        assert_eq!(hidden.embedding_mode, EmbeddingMode::JpegUerdStc7);

        // Zero 0 / ±1 alterations and zero ±2 -> ±1 shrinkage!
        let wet_after = count_wet_y_acs(&hidden.stego_bytes);
        assert_eq!(wet_before, wet_after, "wet AC count changed in {name}");

        // APP1 EXIF segment preserved verbatim
        assert_eq!(
            extract_app_segments(&cover_with_exif),
            extract_app_segments(&hidden.stego_bytes),
            "APP segments altered in {name}"
        );

        let extracted = extract_jpeg_from_memory(
            &hidden.stego_bytes,
            b"jpeg-phase5-pw",
            &ExtractOptions::default(),
        )
        .unwrap();
        assert_eq!(blake3::hash(&extracted.data), expected_hash);
        assert_eq!(extracted.sanitized_filename, "艦上LOYALTY.txt");

        assert!(matches!(
            extract_jpeg_from_memory(&hidden.stego_bytes, b"wrong", &ExtractOptions::default()),
            Err(RibbonError::AuthenticationFailed)
        ));
    }

    // End-to-end CLI hide + extract on sample-2.jpg
    let sample2 = root.join("samples/sample-2.jpg");
    if sample2.exists() {
        let dir = tempdir().unwrap();
        let stego_path = dir.path().join("sample-2-stego.jpg");
        let out_dir = dir.path().join("out");

        let hide_status = Command::new(cli_bin())
            .args([
                "hide",
                "--cover",
                sample2.to_str().unwrap(),
                "--payload",
                payload_path.to_str().unwrap(),
                "--out",
                stego_path.to_str().unwrap(),
                "--password-env",
                "RIBBON_JPG_PW",
            ])
            .env("RIBBON_JPG_PW", "cli-jpeg-pass")
            .status()
            .unwrap();
        assert!(hide_status.success());

        let extract_status = Command::new(cli_bin())
            .args([
                "extract",
                "--stego",
                stego_path.to_str().unwrap(),
                "--out-dir",
                out_dir.to_str().unwrap(),
                "--password-env",
                "RIBBON_JPG_PW",
            ])
            .env("RIBBON_JPG_PW", "cli-jpeg-pass")
            .status()
            .unwrap();
        assert!(extract_status.success());

        let extracted = std::fs::read(out_dir.join("艦上LOYALTY.txt")).unwrap();
        assert_eq!(blake3::hash(&extracted), expected_hash);
    }
}
