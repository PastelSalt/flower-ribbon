//! Compatibility guard: every stego file produced by the real `v1.0.0` release binary must still
//! extract byte-for-byte with the current code, using **production** Argon2id (not the test KDF).
//!
//! Fixtures live in `tests/fixtures/v1.0.0/` and are regenerated only with
//! `python tests/fixtures/make_fixtures.py golden <v1.0.0 ribbon-cli.exe>`. Never regenerate them
//! with a newer build: that would defeat the purpose of this test.

mod common;

use ribbon_core::error::RibbonError;
use ribbon_core::format::EmbeddingMode;
use ribbon_core::pipeline::{ExtractOptions, extract_vault_from_memory};

const PASS: &[u8] = b"golden-pass-1";
const PAYLOAD_A: &[u8] = b"Flower Ribbon golden fixture payload A (v1.0.0).\n";

fn payload_b() -> Vec<u8> {
    (0u8..64).collect()
}

fn opts() -> ExtractOptions {
    ExtractOptions::default().with_production_kdf()
}

fn assert_two_file_vault(name: &str, mode: EmbeddingMode) {
    let out = extract_vault_from_memory(&common::golden(name), PASS, &opts())
        .unwrap_or_else(|e| panic!("{name}: v1.0.0 fixture no longer extracts: {e}"));
    assert_eq!(out.embedding_mode, mode, "{name}");
    assert_eq!(out.vault.entries.len(), 2, "{name}");
    assert_eq!(out.vault.entries[0].sanitized_name, "golden-a.txt");
    assert_eq!(out.vault.entries[0].data.as_slice(), PAYLOAD_A);
    assert_eq!(out.vault.entries[1].sanitized_name, "golden-b.bin");
    assert_eq!(out.vault.entries[1].data.as_slice(), payload_b().as_slice());
}

#[test]
fn golden_png_v1_to_v4_extract() {
    assert_two_file_vault("png-v1.png", EmbeddingMode::PngV1Lsb);
    assert_two_file_vault("png-v2.png", EmbeddingMode::PngV2HillStc7);
    assert_two_file_vault("png-v3.png", EmbeddingMode::PngV3HillStc10);
    assert_two_file_vault("png-v4.png", EmbeddingMode::PngV4TernaryStc);
}

#[test]
fn golden_jpeg_420_and_444_extract() {
    assert_two_file_vault("jpeg-420.jpg", EmbeddingMode::JpegUerdStc7);
    assert_two_file_vault("jpeg-444.jpg", EmbeddingMode::JpegUerdStc7);
}

#[test]
fn golden_overflow_tails_extract() {
    for (name, len, seed) in [("png-tail.png", 6000, 7), ("jpeg-tail.jpg", 60000, 11)] {
        let out = extract_vault_from_memory(&common::golden(name), PASS, &opts())
            .unwrap_or_else(|e| panic!("{name}: v1.0.0 tail fixture no longer extracts: {e}"));
        assert_eq!(out.embedding_mode, EmbeddingMode::AppendedTail, "{name}");
        assert_eq!(out.vault.entries.len(), 1, "{name}");
        assert_eq!(out.vault.entries[0].data.as_slice(), common::lcg_bytes(len, seed).as_slice());
    }
}

#[test]
fn golden_dual_ribbon_extracts_both_vaults_and_rejects_wrong_password() {
    let dual = common::golden("dual.png");

    let decoy = extract_vault_from_memory(&dual, b"golden-decoy", &opts()).unwrap();
    assert_eq!(decoy.vault.entries.len(), 1);
    assert_eq!(decoy.vault.entries[0].data.as_slice(), b"Decoy vault: grocery list.\n");

    let hidden = extract_vault_from_memory(&dual, b"golden-hidden", &opts()).unwrap();
    assert_eq!(hidden.vault.entries.len(), 1);
    assert_eq!(hidden.vault.entries[0].data.as_slice(), b"Hidden vault: the real secret.\n");

    assert!(matches!(
        extract_vault_from_memory(&dual, b"wrong", &opts()),
        Err(RibbonError::AuthenticationFailed)
    ));
}
