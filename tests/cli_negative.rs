//! CLI black-box tests for `hide-dual`, failure behaviour and the documented exit codes. A test
//! marked `#[ignore = "V11-xx"]` would encode an audit finding that is not fixed yet; the attribute
//! is removed in the wave that fixes it.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::tempdir;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ribbon-cli"))
}

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        std::fs::write(dir.path().join("cover.png"), common::cover("cover-rgb-224.png")).unwrap();
        std::fs::write(dir.path().join("decoy.txt"), b"decoy contents").unwrap();
        std::fs::write(dir.path().join("hidden.txt"), b"hidden contents").unwrap();
        Self { dir }
    }
    fn p(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn hide_dual(f: &Fixture, out: &str, decoy_pw: &str, hidden_pw: &str) -> Output {
    cli()
        .args([
            "hide-dual", "--cover", s(&f.p("cover.png")), "--out", s(&f.p(out)),
            "--decoy-payload", s(&f.p("decoy.txt")), "--hidden-payload", s(&f.p("hidden.txt")),
            "--mode", "png-v2", "--decoy-password-env", "RB_DECOY", "--hidden-password-env", "RB_HIDDEN",
        ])
        .env("RB_DECOY", decoy_pw)
        .env("RB_HIDDEN", hidden_pw)
        .output()
        .unwrap()
}

fn extract(f: &Fixture, stego: &str, out_dir: &str, pw: &str) -> Output {
    cli()
        .args(["extract", "--stego", s(&f.p(stego)), "--out-dir", s(&f.p(out_dir)), "--password-env", "RB_PW"])
        .env("RB_PW", pw)
        .output()
        .unwrap()
}

#[test]
fn hide_dual_cli_roundtrips_both_vaults_and_wrong_password_writes_nothing() {
    let f = Fixture::new();
    let out = hide_dual(&f, "dual.png", "decoy-pass-1", "hidden-pass-2");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));

    assert!(extract(&f, "dual.png", "out-a", "decoy-pass-1").status.success());
    assert_eq!(std::fs::read(f.p("out-a/decoy.txt")).unwrap(), b"decoy contents");
    assert!(extract(&f, "dual.png", "out-b", "hidden-pass-2").status.success());
    assert_eq!(std::fs::read(f.p("out-b/hidden.txt")).unwrap(), b"hidden contents");

    let bad = extract(&f, "dual.png", "out-bad", "not-it");
    assert!(!bad.status.success());
    assert!(
        !f.p("out-bad").exists() || std::fs::read_dir(f.p("out-bad")).unwrap().next().is_none(),
        "wrong password must not write any file"
    );
}

#[test]
fn extract_from_clean_image_and_wrong_password_fail_with_the_same_message() {
    let f = Fixture::new();
    assert!(hide_dual(&f, "dual.png", "decoy-pass-1", "hidden-pass-2").status.success());
    let wrong = extract(&f, "dual.png", "o1", "nope");
    let clean = extract(&f, "cover.png", "o2", "nope");
    assert!(!wrong.status.success() && !clean.status.success());
    assert_eq!(wrong.stderr, clean.stderr, "wrong password and clean image must be indistinguishable");
}

#[test]
fn hide_dual_and_extract_read_the_same_password_file_identically() {
    let f = Fixture::new();
    // A password file that ends with a blank line: hide-dual uses "dual-pass", extract uses
    // "dual-pass\n" (it strips only one trailing newline), so the vault cannot be reopened.
    std::fs::write(f.p("decoy.pw"), "dual-pass\n\n").unwrap();
    std::fs::write(f.p("hidden.pw"), "hidden-pass\n").unwrap();
    let out = cli()
        .args([
            "hide-dual", "--cover", s(&f.p("cover.png")), "--out", s(&f.p("dual.png")),
            "--decoy-payload", s(&f.p("decoy.txt")), "--hidden-payload", s(&f.p("hidden.txt")),
            "--mode", "png-v2", "--decoy-password-file", s(&f.p("decoy.pw")),
            "--hidden-password-file", s(&f.p("hidden.pw")),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let open = cli()
        .args(["extract", "--stego", s(&f.p("dual.png")), "--out-dir", s(&f.p("out")), "--password-file", s(&f.p("decoy.pw"))])
        .output()
        .unwrap();
    assert!(open.status.success(), "the same password file must open what hide-dual just created");
}

#[test]
fn hide_refuses_out_equal_to_cover() {
    let f = Fixture::new();
    let before = std::fs::read(f.p("cover.png")).unwrap();
    let out = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("cover.png")), "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(std::fs::read(f.p("cover.png")).unwrap(), before, "cover must be untouched");
}

#[test]
fn hide_refuses_existing_output_without_force() {
    let f = Fixture::new();
    std::fs::write(f.p("existing.png"), b"precious").unwrap();
    let out = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("existing.png")), "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(std::fs::read(f.p("existing.png")).unwrap(), b"precious");
}

#[test]
fn hide_dual_rejects_allow_overflow() {
    let f = Fixture::new();
    let out = cli()
        .args([
            "hide-dual", "--cover", s(&f.p("cover.png")), "--out", s(&f.p("d.png")),
            "--decoy-payload", s(&f.p("decoy.txt")), "--hidden-payload", s(&f.p("hidden.txt")),
            "--allow-overflow", "--decoy-password-env", "RB_DECOY", "--hidden-password-env", "RB_HIDDEN",
        ])
        .env("RB_DECOY", "decoy-pass-1")
        .env("RB_HIDDEN", "hidden-pass-2")
        .output()
        .unwrap();
    assert!(!out.status.success(), "a flag that has no effect must be an error");
}

#[test]
fn hide_with_force_replaces_an_existing_output() {
    let f = Fixture::new();
    std::fs::write(f.p("existing.png"), b"old").unwrap();
    let out = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("existing.png")), "--password-env", "RB_PW", "--force"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_ne!(std::fs::read(f.p("existing.png")).unwrap(), b"old");
}

#[test]
fn hide_refuses_out_equal_to_cover_even_with_force() {
    let f = Fixture::new();
    let before = std::fs::read(f.p("cover.png")).unwrap();
    let out = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("cover.png")), "--password-env", "RB_PW", "--force"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(std::fs::read(f.p("cover.png")).unwrap(), before, "cover must be untouched");
}

#[test]
fn extract_refuses_existing_file_without_force_and_replaces_with_it() {
    let f = Fixture::new();
    let hide = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("stego.png")), "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert!(hide.status.success(), "{}", String::from_utf8_lossy(&hide.stderr));
    std::fs::create_dir_all(f.p("out")).unwrap();
    std::fs::write(f.p("out").join("decoy.txt"), b"keep me").unwrap();
    let extract = |force: bool| {
        let mut c = cli();
        c.args(["extract", "--stego", s(&f.p("stego.png")), "--out-dir", s(&f.p("out")), "--password-env", "RB_PW"]);
        if force {
            c.arg("--force");
        }
        c.env("RB_PW", "pw-123456").output().unwrap()
    };
    assert!(!extract(false).status.success());
    assert_eq!(std::fs::read(f.p("out").join("decoy.txt")).unwrap(), b"keep me");
    assert!(extract(true).status.success());
    assert_ne!(std::fs::read(f.p("out").join("decoy.txt")).unwrap(), b"keep me");
}

fn code(out: &Output) -> i32 {
    out.status.code().unwrap()
}

fn hide_ok(f: &Fixture, out_name: &str) {
    let r = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p(out_name)), "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
}

#[test]
fn exit_code_3_for_wrong_password_and_for_a_clean_image() {
    let f = Fixture::new();
    hide_ok(&f, "stego.png");
    for stego in ["stego.png", "cover.png"] {
        let r = cli()
            .args(["extract", "--stego", s(&f.p(stego)), "--out-dir", s(&f.p("o")), "--password-env", "RB_PW"])
            .env("RB_PW", "wrong-password")
            .output()
            .unwrap();
        assert_eq!(code(&r), 3, "{stego}: {}", String::from_utf8_lossy(&r.stderr));
    }
}

#[test]
fn exit_code_4_for_an_unsupported_carrier() {
    let f = Fixture::new();
    std::fs::write(f.p("notes.png"), b"this is not an image").unwrap();
    let r = cli()
        .args(["hide", "--cover", s(&f.p("notes.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("o.png")), "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert_eq!(code(&r), 4, "{}", String::from_utf8_lossy(&r.stderr));
}

#[test]
fn exit_code_5_when_the_payload_does_not_fit() {
    let f = Fixture::new();
    std::fs::write(f.p("cover.png"), common::cover("cover-tiny-48.png")).unwrap();
    std::fs::write(f.p("big.bin"), common::lcg_bytes(200_000, 7)).unwrap();
    let r = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("big.bin")), "--out", s(&f.p("o.png")), "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert_eq!(code(&r), 5, "{}", String::from_utf8_lossy(&r.stderr));
}

#[test]
fn exit_code_6_for_a_missing_input_file() {
    let f = Fixture::new();
    let r = cli()
        .args(["hide", "--cover", s(&f.p("missing.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("o.png")), "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert_eq!(code(&r), 6, "{}", String::from_utf8_lossy(&r.stderr));
}

#[test]
fn exit_code_7_when_refusing_to_overwrite() {
    let f = Fixture::new();
    hide_ok(&f, "stego.png");
    let r = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("stego.png")), "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert_eq!(code(&r), 7, "{}", String::from_utf8_lossy(&r.stderr));
}

#[test]
fn exit_code_2_for_a_missing_password_variable() {
    let f = Fixture::new();
    let r = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("o.png")), "--password-env", "RB_NOT_SET_ANYWHERE"])
        .env_remove("RB_NOT_SET_ANYWHERE")
        .output()
        .unwrap();
    assert_eq!(code(&r), 2, "{}", String::from_utf8_lossy(&r.stderr));
}

#[test]
fn json_output_has_a_schema_version_and_stable_mode_names() {
    let f = Fixture::new();
    let hide = cli()
        .args(["hide", "--cover", s(&f.p("cover.png")), "--payload", s(&f.p("decoy.txt")), "--out", s(&f.p("s.png")), "--mode", "png-v2", "--password-env", "RB_PW"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert!(hide.status.success());
    let ls = cli()
        .args(["ls", "--stego", s(&f.p("s.png")), "--password-env", "RB_PW", "--json"])
        .env("RB_PW", "pw-123456")
        .output()
        .unwrap();
    assert!(ls.status.success(), "{}", String::from_utf8_lossy(&ls.stderr));
    let v: serde_json::Value = serde_json::from_slice(&ls.stdout).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["embedding_mode"], "png-v2");
    let inspect = cli().args(["inspect", "--cover", s(&f.p("cover.png")), "--json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&inspect.stdout).unwrap();
    assert_eq!(v["schema_version"], 1);
}
