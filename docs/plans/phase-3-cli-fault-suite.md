# Phase 3 — Headless CLI & Automated Fault Suite (`apps/ribbon-cli`, `tests/`)

- **Plan Version:** `v1`
- **Phase:** `3 — CLI & Fault Suite`
- **Milestone:** `v1.0 Core`
- **Status:** `Completed` (`2026-12-14`)
- **Prerequisites:** Phase 2 (`carrier/png` and `ribbon-eval` passing)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 8, 9, 10), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 4, 5)

---

## 1. Goal & Scope

Deliver the headless `ribbon-cli` binary for repeatable encoding, extraction, inspection, and evaluation, and implement the full cross-crate integration and negative security/robustness test matrix under `tests/`.

- **In Scope:**
  - `apps/ribbon-cli`: `hide`, `extract`, `eval`, and `inspect` subcommands (`clap`), non-echo TTY password prompt + `--password-env` / `--password-file` (avoiding raw `--password` leakage in shell history), `--json` output for `inspect` and `eval`, and atomic output guarantees.
  - `tests/`: Automated integration & fault matrix covering wrong passwords, single-bit flips in Regions 1/2/3, truncated carriers, path-traversal & Windows reserved/NTFS filenames, Zstd decompression bombs, all 6 unsupported PNG variants (including APNG `acTL`), and multi-run BLAKE3 round-trips.
- **Out of Scope:**
  - Slint desktop GUI (Phase 4).
  - `--experimental-cascade` / JPEG sub-modes (Phase 5 & Phase 6).

---

## 2. Target File Map

- `MODIFIED`: `Cargo.toml`, `Cargo.lock` (added `clap 4.6`, `rpassword 7.5`, `serde 1.0`, `serde_json 1.0`, plus `[profile.dev.package.*]` `opt-level = 3` for fast test crypto)
- `MODIFIED`: `apps/ribbon-cli/Cargo.toml`, `apps/ribbon-cli/src/main.rs`
- `CREATED`: `apps/ribbon-cli/src/commands.rs`, `apps/ribbon-cli/src/password.rs`
- `CREATED`: `tests/roundtrip_png.rs`, `tests/fault_matrix.rs`
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [x] **CLI Architecture (`apps/ribbon-cli`)**
  - [x] Implement `inspect --cover` reporting dimensions, variant eligibility, max safe capacity, and `bpp` density preview (`--payload` / `--payload-bytes`, `--json`).
  - [x] Implement `hide --cover --payload --out [--compression-level 0..=19] [--oxipng-preset 0..=6]` with Stealth Budget warning if density enters Yellow/Red tier.
  - [x] Implement `extract --stego --out-dir [--max-decompressed-mb 256]` writing the sanitized basename atomically only after full AEAD verification.
  - [x] Implement `eval --cover --payload [--json]` running full `ribbon-eval` metrics and reporting PSNR, SSIM, Chi-Square/RS, file-size delta, `bpp`, modification rate, and timing.
  - [x] Implement `password.rs` supporting interactive non-echo prompt, `--password-env`, and `--password-file` (wrapping passwords immediately in `Zeroizing<String>`).
- [x] **Cross-Crate Security & Fault Matrix (`tests/`)**
  - [x] **Wrong Password:** Assert uniform generic error and confirm destination directory contains zero newly created/temp files.
  - [x] **Bit-Flip & Truncation:** Flip 1 LSB in Region 1 (bootstrap), Region 2 (manifest), and Region 3 (payload), plus truncate PNG stream; assert clean AEAD/format failure with zero leaked output.
  - [x] **Path Traversal & Windows Sanitization:** Embed payloads named `../../evil.exe`, `C:\Windows\System32\cmd.exe`, `NUL.txt`, `CON`, `LPT9.log`, `secret.txt:hidden_ads`, `trail. . `, `\x00bad\x1Fname.bin`, and `..`; verify extraction writes strictly inside `--out-dir` using safe sanitized names.
  - [x] **Bomb & Resource Caps:** Craft Zstd bomb (1 MiB zeros) and verify library cap (`4096`B) and CLI (`--max-decompressed-mb 0`) abort cleanly with zero files written.
  - [x] **Unsupported Carriers:** Indexed PNG, grayscale PNG, 16-bit PNG, Adam7 interlaced PNG, synthetic APNG (`acTL` chunk), and truncated header rejected cleanly by library and CLI `inspect`.
  - [x] **Round-Trip Integrity:** Byte-for-byte BLAKE3 equality across empty (`0`-byte), incompressible (`random`), compressible (`text`) payloads, JSON CLI outputs, and `samples/sample-1.png` + `艦上LOYALTY.txt`.

---

## 4. Verification & Test Plan

- [x] `cargo test --workspace` — `37 passed; 0 failed` (`1` `ribbon-cli` unit, `5` `fault_matrix`, `3` `roundtrip_png`, `20` `ribbon-core`, `7` `ribbon-eval`, `1` `ribbon-ui`).
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — zero warnings (`20.41s`).
- [x] `cargo run -p ribbon-cli -- --help` — verified cleanly.

---

## 5. Documentation Maintenance Gate

- [x] Update `CODEMAP.md` with `apps/ribbon-cli` modules and `tests/` suites.
- [x] Update `README.md` with accurate `ribbon-cli` usage examples (`inspect`, `hide`, `extract`, `eval`).
- [x] Append Phase 3 entry to `LOG.md` with test matrix pass counts and CLI validation output.

---

## 6. Exit Criteria

- `ribbon-cli` (`hide`, `extract`, `eval`, `inspect`) works end-to-end with zero plaintext leakage on error.
- All 6 categories of the Automated Security & Robustness Test Matrix pass cleanly.
- Ready to build the native Slint desktop GUI in **Phase 4**.
