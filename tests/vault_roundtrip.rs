//! Alpha 2 integration tests:
//! - Multi-file `RibbonVault` round-trip (PNG + JPEG, 3+ files, `ls`, `extract --only`)
//! - Alpha 1 `PayloadKind::SingleFile` backward compatibility
//! - Clean-image uniform `AuthenticationFailed` behavior (zero oracle, zero disk writes)
//! - Duplicate basename collision deduplication (`notes.txt` -> `notes (2).txt`)

use std::path::Path;
use std::process::Command;

use png::{BitDepth, ColorType, Encoder};
use ribbon_core::error::RibbonError;
use ribbon_core::format::PayloadKind;
use ribbon_core::format::vault::{RibbonVault, VaultEntry};
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, extract_vault_from_memory, extract_vault_to_dir,
    Overwrite, hide_png_in_memory, hide_vault_in_memory, write_bytes_atomic,
};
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
        *b = ((i.wrapping_mul(73)).wrapping_add(41)) as u8;
    }
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    drop(writer);
    out
}

#[test]
fn cli_multi_file_vault_pack_ls_and_selective_extract() {
    let dir = tempdir().unwrap();
    let cover_path = dir.path().join("cover.png");
    let stego_path = dir.path().join("vault_stego.png");
    std::fs::write(&cover_path, make_rgb_png(220, 220)).unwrap();

    let f1 = dir.path().join("艦上LOYALTY.txt");
    let f2 = dir.path().join("config.json");
    let f3 = dir.path().join("mini.png");
    let b1 = b"Secret keep notes with CJK filename".repeat(4);
    let b2 = br#"{"vault":"alpha2","files":3}"#.to_vec();
    let b3 = make_rgb_png(12, 12);

    std::fs::write(&f1, &b1).unwrap();
    std::fs::write(&f2, &b2).unwrap();
    std::fs::write(&f3, &b3).unwrap();

    let hide_status = Command::new(cli_bin())
        .args([
            "hide",
            "--cover",
            cover_path.to_str().unwrap(),
            "--payload",
            f1.to_str().unwrap(),
            "--payload",
            f2.to_str().unwrap(),
            "--payload",
            f3.to_str().unwrap(),
            "--out",
            stego_path.to_str().unwrap(),
            "--mode",
            "png-v2",
            "--password-env",
            "RIBBON_VAULT_PW",
        ])
        .env("RIBBON_VAULT_PW", "alpha2-vault-passphrase")
        .status()
        .unwrap();
    assert!(hide_status.success(), "CLI multi-file vault hide failed");

    // `ls --json` inspects contained entries strictly in memory without creating output files
    let ls_out = Command::new(cli_bin())
        .args([
            "ls",
            "--stego",
            stego_path.to_str().unwrap(),
            "--json",
            "--password-env",
            "RIBBON_VAULT_PW",
        ])
        .env("RIBBON_VAULT_PW", "alpha2-vault-passphrase")
        .output()
        .unwrap();
    assert!(ls_out.status.success(), "CLI ls failed");
    let ls_json: Value = serde_json::from_slice(&ls_out.stdout).unwrap();
    assert_eq!(ls_json["payload_kind"], "VaultBundle");
    assert_eq!(ls_json["entry_count"], 3);
    assert_eq!(ls_json["entries"][0]["mtime_unix"], 0);
    assert_eq!(ls_json["entries"][0]["sanitized_name"], "艦上LOYALTY.txt");
    assert_eq!(ls_json["entries"][1]["sanitized_name"], "config.json");
    assert_eq!(ls_json["entries"][2]["sanitized_name"], "mini.png");

    // Selective `--only config.json` extract
    let only_dir = dir.path().join("only_out");
    let only_status = Command::new(cli_bin())
        .args([
            "extract",
            "--stego",
            stego_path.to_str().unwrap(),
            "--out-dir",
            only_dir.to_str().unwrap(),
            "--only",
            "config.json",
            "--password-env",
            "RIBBON_VAULT_PW",
        ])
        .env("RIBBON_VAULT_PW", "alpha2-vault-passphrase")
        .status()
        .unwrap();
    assert!(only_status.success());
    assert!(only_dir.join("config.json").is_file());
    assert!(!only_dir.join("艦上LOYALTY.txt").exists());
    assert!(!only_dir.join("mini.png").exists());

    // Full multi-file extract
    let all_dir = dir.path().join("all_out");
    let all_status = Command::new(cli_bin())
        .args([
            "extract",
            "--stego",
            stego_path.to_str().unwrap(),
            "--out-dir",
            all_dir.to_str().unwrap(),
            "--password-env",
            "RIBBON_VAULT_PW",
        ])
        .env("RIBBON_VAULT_PW", "alpha2-vault-passphrase")
        .status()
        .unwrap();
    assert!(all_status.success());
    assert_eq!(blake3::hash(&std::fs::read(all_dir.join("艦上LOYALTY.txt")).unwrap()), blake3::hash(&b1));
    assert_eq!(blake3::hash(&std::fs::read(all_dir.join("config.json")).unwrap()), blake3::hash(&b2));
    assert_eq!(blake3::hash(&std::fs::read(all_dir.join("mini.png")).unwrap()), blake3::hash(&b3));
}

#[test]
fn alpha1_single_file_interoperates_with_vault_extractor_and_clean_images_fail_uniformly() {
    let cover_png = make_rgb_png(160, 160);
    let legacy = hide_png_in_memory(
        &cover_png,
        b"legacy alpha1 single payload",
        "single.txt",
        b"alpha1-pw",
        &HideOptions::default(),
    )
    .unwrap();

    let unlocked = extract_vault_from_memory(
        &legacy.stego_png,
        b"alpha1-pw",
        &ExtractOptions::default(),
    )
    .unwrap();
    assert_eq!(unlocked.payload_kind, PayloadKind::SingleFile);
    assert_eq!(unlocked.vault.entries.len(), 1);
    assert_eq!(unlocked.vault.entries[0].sanitized_name, "single.txt");
    assert_eq!(&*unlocked.vault.entries[0].data, b"legacy alpha1 single payload");

    // Clean unmodified PNG & wrong password on stego PNG must return identical AuthenticationFailed
    let wrong_err = extract_vault_from_memory(
        &legacy.stego_png,
        b"wrong-password",
        &ExtractOptions::default(),
    )
    .err()
    .unwrap();
    let clean_err = extract_vault_from_memory(
        &cover_png,
        b"any-password-guess",
        &ExtractOptions::default(),
    )
    .err()
    .unwrap();
    assert!(matches!(wrong_err, RibbonError::AuthenticationFailed));
    assert!(matches!(clean_err, RibbonError::AuthenticationFailed));
    assert_eq!(wrong_err.to_string(), clean_err.to_string());

    // Zero files created on disk for clean image unlock attempt
    let dir = tempdir().unwrap();
    let clean_path = dir.path().join("clean_cover.png");
    let out_dir = dir.path().join("never_created");
    std::fs::write(&clean_path, &cover_png).unwrap();
    assert!(matches!(
        extract_vault_to_dir(&clean_path, &out_dir, b"guess", None, &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
    assert!(!out_dir.exists());

    // Duplicate filename collision deduplication + real Baseline JPEG multi-file check if available
    let dup_vault = RibbonVault {
        entries: vec![
            VaultEntry::from_bytes("notes.txt", b"first notes".to_vec(), 0).unwrap(),
            VaultEntry::from_bytes("notes.txt", b"second notes".to_vec(), 0).unwrap(),
        ],
    };
    let dup_stego = hide_vault_in_memory(&cover_png, &dup_vault, b"dup-pw", &HideOptions::default()).unwrap();
    let stego_dup_path = dir.path().join("dup.png");
    let dup_out = dir.path().join("dup_out");
    std::fs::write(&stego_dup_path, &dup_stego.stego_bytes).unwrap();
    let (written, _) = extract_vault_to_dir(&stego_dup_path, &dup_out, b"dup-pw", None, &ExtractOptions::default()).unwrap();
    assert_eq!(written.len(), 2);
    assert_eq!(std::fs::read(dup_out.join("notes.txt")).unwrap(), b"first notes");
    assert_eq!(std::fs::read(dup_out.join("notes (2).txt")).unwrap(), b"second notes");

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sample_jpg = root.join("samples/sample-3.jpg");
    if sample_jpg.exists() {
        let jpg_bytes = std::fs::read(&sample_jpg).unwrap();
        // Clean Baseline JPEG fails uniformly with AuthenticationFailed
        assert!(matches!(
            extract_vault_from_memory(&jpg_bytes, b"probe-pw", &ExtractOptions::default()),
            Err(RibbonError::AuthenticationFailed)
        ));
        // Multi-file vault inside Baseline JPEG round-trips cleanly
        let jpg_stego = hide_vault_in_memory(&jpg_bytes, &dup_vault, b"jpg-vault", &HideOptions::default()).unwrap();
        assert_eq!(jpg_stego.payload_kind, PayloadKind::VaultBundle);
        let jpg_ext = extract_vault_from_memory(&jpg_stego.stego_bytes, b"jpg-vault", &ExtractOptions::default()).unwrap();
        assert_eq!(jpg_ext.vault.entries.len(), 2);
        assert_eq!(jpg_ext.vault.entries[1].sanitized_name, "notes (2).txt");
    }
}

#[test]
fn alpha21_long_single_filename_and_exact_only_collision_filter() {
    // A2.1-01: Single timestamp-stripped entry with 180-byte filename (>128B Manifest limit)
    // automatically uses PayloadKind::VaultBundle and round-trips cleanly.
    let cover_png = make_rgb_png(180, 180);
    let long_name = format!("{}.txt", "a".repeat(176));
    assert_eq!(long_name.len(), 180);
    let long_vault = RibbonVault {
        entries: vec![VaultEntry::from_bytes(&long_name, b"long-name secret payload".to_vec(), 0).unwrap()],
    };
    let hidden = hide_vault_in_memory(&cover_png, &long_vault, b"long-pw", &HideOptions::default()).unwrap();
    assert_eq!(hidden.payload_kind, PayloadKind::VaultBundle);
    let opened = extract_vault_from_memory(&hidden.stego_bytes, b"long-pw", &ExtractOptions::default()).unwrap();
    assert_eq!(opened.vault.entries.len(), 1);
    assert_eq!(opened.vault.entries[0].sanitized_name, long_name);
    assert_eq!(&*opened.vault.entries[0].data, b"long-name secret payload");

    // A2.1-02: `--only notes.txt` on duplicate basenames extracts strictly `notes.txt` (not `notes (2).txt`)
    let dir = tempdir().unwrap();
    let dup_vault = RibbonVault {
        entries: vec![
            VaultEntry::from_bytes("dir_a/notes.txt", b"FIRST_NOTES".to_vec(), 0).unwrap(),
            VaultEntry::from_bytes("dir_b/notes.txt", b"SECOND_NOTES".to_vec(), 0).unwrap(),
        ],
    };
    let dup_stego = hide_vault_in_memory(&cover_png, &dup_vault, b"only-pw", &HideOptions::default()).unwrap();
    let stego_path = dir.path().join("dup_only.png");
    write_bytes_atomic(&stego_path, &dup_stego.stego_bytes, Overwrite::Refuse).unwrap();

    let only_first_dir = dir.path().join("only_first");
    let (written_first, _) = extract_vault_to_dir(
        &stego_path,
        &only_first_dir,
        b"only-pw",
        Some(&["notes.txt".to_owned()]),
        &ExtractOptions::default(),
    )
    .unwrap();
    assert_eq!(written_first.len(), 1);
    assert_eq!(std::fs::read(only_first_dir.join("notes.txt")).unwrap(), b"FIRST_NOTES");
    assert!(!only_first_dir.join("notes (2).txt").exists());

    let only_second_dir = dir.path().join("only_second");
    let (written_second, _) = extract_vault_to_dir(
        &stego_path,
        &only_second_dir,
        b"only-pw",
        Some(&["notes (2).txt".to_owned()]),
        &ExtractOptions::default(),
    )
    .unwrap();
    assert_eq!(written_second.len(), 1);
    assert_eq!(std::fs::read(only_second_dir.join("notes (2).txt")).unwrap(), b"SECOND_NOTES");
    assert!(!only_second_dir.join("notes.txt").exists());

    // A2.1-03: Public atomic write overwrites cleanly without partial files left behind
    let target_file = dir.path().join("atomic.bin");
    write_bytes_atomic(&target_file, b"first", Overwrite::Refuse).unwrap();
    // Default policy refuses to clobber (audit CP-06) and leaves the original untouched.
    assert!(matches!(
        write_bytes_atomic(&target_file, b"second", Overwrite::Refuse),
        Err(RibbonError::OutputExists(_))
    ));
    assert_eq!(std::fs::read(&target_file).unwrap(), b"first");
    write_bytes_atomic(&target_file, b"second", Overwrite::Replace).unwrap();
    assert_eq!(std::fs::read(&target_file).unwrap(), b"second");
}
