//! Cross-crate CLI and round-trip integration tests for Flower Ribbon.

use std::path::Path;
use std::process::Command;

use png::{BitDepth, ColorType, Encoder};
use serde_json::Value;
use tempfile::tempdir;

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_ribbon-cli")
}

fn make_rgb_png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = Encoder::new(&mut out, width, height);
    enc.set_color(ColorType::Rgb);
    enc.set_depth(BitDepth::Eight);
    let mut pixels = vec![0u8; (width as usize) * (height as usize) * 3];
    for (i, b) in pixels.iter_mut().enumerate() {
        *b = ((i.wrapping_mul(53)).wrapping_add(17)) as u8;
    }
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    drop(writer);
    out
}

#[test]
fn cli_roundtrips_empty_random_and_compressible_payloads() {
    let dir = tempdir().unwrap();
    let cover_path = dir.path().join("cover.png");
    std::fs::write(&cover_path, make_rgb_png(160, 160)).unwrap();

    // Pseudo-random incompressible bytes
    let mut random_bytes = vec![0u8; 1024];
    for (idx, chunk) in random_bytes.chunks_mut(32).enumerate() {
        chunk.copy_from_slice(blake3::hash(&idx.to_le_bytes()).as_bytes());
    }
    let compressible_bytes = b"Flower Ribbon repeatable pattern! ".repeat(64);

    let cases: [(&str, &[u8]); 3] = [
        ("empty.bin", b""),
        ("random.bin", &random_bytes),
        ("notes.txt", &compressible_bytes),
    ];

    for (name, data) in cases {
        let payload_path = dir.path().join(name);
        let stego_a = dir.path().join(format!("stego_a_{name}.png"));
        let stego_b = dir.path().join(format!("stego_b_{name}.png"));
        let out_dir = dir.path().join(format!("out_{name}"));
        std::fs::write(&payload_path, data).unwrap();

        for stego in [&stego_a, &stego_b] {
            let status = Command::new(cli_bin())
                .args([
                    "hide",
                    "--cover",
                    cover_path.to_str().unwrap(),
                    "--payload",
                    payload_path.to_str().unwrap(),
                    "--out",
                    stego.to_str().unwrap(),
                    "--password-env",
                    "RIBBON_TEST_PW",
                ])
                .env("RIBBON_TEST_PW", "cli-roundtrip-secret")
                .status()
                .unwrap();
            assert!(status.success(), "hide failed for {name}");
        }

        // Fresh salt & nonces must yield distinct stego files on repeated encodes
        assert_ne!(
            std::fs::read(&stego_a).unwrap(),
            std::fs::read(&stego_b).unwrap()
        );

        let status = Command::new(cli_bin())
            .args([
                "extract",
                "--stego",
                stego_a.to_str().unwrap(),
                "--out-dir",
                out_dir.to_str().unwrap(),
                "--password-env",
                "RIBBON_TEST_PW",
            ])
            .env("RIBBON_TEST_PW", "cli-roundtrip-secret")
            .status()
            .unwrap();
        assert!(status.success(), "extract failed for {name}");

        let extracted = std::fs::read(out_dir.join(name)).unwrap();
        assert_eq!(blake3::hash(&extracted), blake3::hash(data));
    }
}

#[test]
fn cli_inspect_and_eval_emit_valid_json() {
    let dir = tempdir().unwrap();
    let cover_path = dir.path().join("cover.png");
    let payload_path = dir.path().join("payload.txt");
    std::fs::write(&cover_path, make_rgb_png(128, 128)).unwrap();
    std::fs::write(&payload_path, b"JSON eval smoke payload".repeat(20)).unwrap();

    let inspect_out = Command::new(cli_bin())
        .args([
            "inspect",
            "--cover",
            cover_path.to_str().unwrap(),
            "--payload",
            payload_path.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(inspect_out.status.success());
    let inspect_json: Value = serde_json::from_slice(&inspect_out.stdout).unwrap();
    assert_eq!(inspect_json["width"], 128);
    assert_eq!(inspect_json["height"], 128);
    assert!(inspect_json["preview_budget_tier"].is_string());

    let eval_out = Command::new(cli_bin())
        .args([
            "eval",
            "--cover",
            cover_path.to_str().unwrap(),
            "--payload",
            payload_path.to_str().unwrap(),
            "--password-env",
            "RIBBON_TEST_PW",
            "--json",
        ])
        .env("RIBBON_TEST_PW", "json-eval-pw")
        .output()
        .unwrap();
    assert!(eval_out.status.success());
    let eval_json: Value = serde_json::from_slice(&eval_out.stdout).unwrap();
    assert_eq!(eval_json["format_compliant"], true);
    assert_eq!(eval_json["roundtrip_blake3_match"], true);
    assert!(eval_json["ssim"].as_f64().unwrap() > 0.99);
}

#[test]
fn cli_roundtrips_real_sample_when_present() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cover_path = root.join("samples/sample-1.png");
    let payload_path = root.join("samples/payload/艦上LOYALTY.txt");
    if !cover_path.exists() || !payload_path.exists() {
        eprintln!("SKIPPED: samples/ not present, this test checked nothing");
        return;
    }

    let dir = tempdir().unwrap();
    let stego_path = dir.path().join("sample-1-stego.png");
    let out_dir = dir.path().join("out");

    let hide_status = Command::new(cli_bin())
        .args([
            "hide",
            "--cover",
            cover_path.to_str().unwrap(),
            "--payload",
            payload_path.to_str().unwrap(),
            "--out",
            stego_path.to_str().unwrap(),
            "--password-env",
            "RIBBON_SAMPLE_PW",
        ])
        .env("RIBBON_SAMPLE_PW", "flower-ribbon-sample")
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
            "RIBBON_SAMPLE_PW",
        ])
        .env("RIBBON_SAMPLE_PW", "flower-ribbon-sample")
        .status()
        .unwrap();
    assert!(extract_status.success());

    let orig = std::fs::read(&payload_path).unwrap();
    let extracted = std::fs::read(out_dir.join("艦上LOYALTY.txt")).unwrap();
    assert_eq!(blake3::hash(&extracted), blake3::hash(&orig));
}
