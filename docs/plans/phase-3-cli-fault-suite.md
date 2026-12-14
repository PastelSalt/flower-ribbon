# Phase 3 — Headless CLI & Automated Fault Suite (`apps/ribbon-cli`, `tests/`)

- **Plan Version:** `v1`
- **Phase:** `3 — CLI & Fault Suite`
- **Milestone:** `v1.0 Core`
- **Status:** `Pending`
- **Prerequisites:** Phase 2 (`carrier/png` and `ribbon-eval` passing)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 8, 9, 10), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 4, 5)

---

## 1. Goal & Scope

Deliver the headless `ribbon-cli` binary for repeatable encoding, extraction, inspection, and evaluation, and implement the full cross-crate integration and negative security/robustness test matrix under `tests/`.

- **In Scope:**
  - `apps/ribbon-cli`: `hide`, `extract`, `eval`, and `inspect` subcommands (`clap`), non-echo TTY password prompt + `--password-env` / `--password-file` (avoiding raw `--password` leakage in shell history), `--json` output for `eval`, and atomic output guarantees.
  - `tests/`: Automated integration & fault matrix covering wrong passwords, single-bit flips in Regions 1/2/3, truncated carriers, path-traversal & Windows reserved/NTFS filenames, Zstd decompression bombs, all unsupported PNG variants, and multi-run BLAKE3 round-trips.
- **Out of Scope:**
  - Slint desktop GUI (Phase 4).
  - `--experimental-cascade` / JPEG sub-modes (Phase 5 & Phase 6 — keep CLI flags extensible cleanly).

---

## 2. Target File Map

- `MODIFIED`: `Cargo.toml` (add `clap`, `rpassword`, `serde`, `serde_json` as needed for CLI/eval)
- `MODIFIED`: `apps/ribbon-cli/Cargo.toml`, `apps/ribbon-cli/src/main.rs`
- `CREATED`: `apps/ribbon-cli/src/commands.rs`, `apps/ribbon-cli/src/password.rs`
- `CREATED`: `tests/roundtrip_png.rs`
- `CREATED`: `tests/fault_matrix.rs`
- `CREATED`: `tests/fixtures/` (small deterministic synthetic test PNG generators or minimal fixtures)
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [ ] **CLI Architecture (`apps/ribbon-cli`)**
  - [ ] Implement `inspect <cover>` reporting dimensions, variant eligibility, max safe capacity, and `bpp` density preview for a payload size.
  - [ ] Implement `hide --cover <png> --payload <file> --out <png> [--compression-level 0..=19] [--oxipng-preset N]` with Stealth Budget warning if density enters Yellow/Red tier.
  - [ ] Implement `extract --stego <png> --out-dir <dir> [--max-decompressed-mb 256]` writing the sanitized basename atomically only after full AEAD verification.
  - [ ] Implement `eval --cover <png> --payload <file> [--json]` running full `ribbon-eval` metrics and reporting PSNR, SSIM, Chi-Square/RS, file-size delta, `bpp`, modification rate, and timing.
  - [ ] Implement `password.rs` supporting interactive non-echo prompt, `--password-env`, and `--password-file` (wrapping passwords immediately in `Zeroizing<String>`).
- [ ] **Cross-Crate Security & Fault Matrix (`tests/`)**
  - [ ] **Wrong Password:** Assert uniform generic error and confirm destination directory contains zero newly created/temp files.
  - [ ] **Bit-Flip & Truncation:** Flip 1 bit in Region 1 (bootstrap), Region 2 (manifest), and Region 3 (payload), plus truncate PNG IDAT/tail; assert clean AEAD/format failure with zero leaked output.
  - [ ] **Path Traversal & Windows Sanitization:** Embed payloads named `../../evil.exe`, `C:\Users\victim\run.bat`, `NUL.txt`, `COM1`, `secret.txt:stream`, `trailing. `, and control chars; verify extraction writes strictly inside `--out-dir` using safe sanitized names.
  - [ ] **Bomb & Resource Caps:** Craft oversized `payload_raw_len` (> cap) and high-ratio Zstd bomb; verify abort occurs within allocation cap without OOM.
  - [ ] **Unsupported Carriers:** Generate/supply indexed-palette PNG, grayscale PNG, 16-bit PNG, Adam7 interlaced PNG, APNG (`acTL`), and truncated PNG header; verify clean typed errors.
  - [ ] **Round-Trip Integrity:** Verify byte-for-byte BLAKE3 equality across empty (`0`-byte), incompressible (`random`), and compressible (`text`) payloads across repeated runs.

---

## 4. Verification & Test Plan

- [ ] `cargo test --workspace` — all unit + integration + fault-matrix tests pass.
- [ ] `cargo clippy --workspace --all-targets` — zero warnings.
- [ ] CLI smoke runs (`cargo run -p ribbon-cli -- --help`, `inspect`, `hide`, `extract`, `eval --json`) verified on Windows `x86_64`.

---

## 5. Documentation Maintenance Gate

- [ ] Update `CODEMAP.md` with `apps/ribbon-cli` modules and `tests/` suites.
- [ ] Update `README.md` with accurate `ribbon-cli` usage examples for `inspect`, `hide`, `extract`, and `eval`.
- [ ] Append Phase 3 entry to `LOG.md` with test matrix pass counts and CLI validation output.

---

## 6. Exit Criteria

- `ribbon-cli` (`hide`, `extract`, `eval`, `inspect`) works end-to-end with zero plaintext leakage on error.
- All 6 categories of the Automated Security & Robustness Test Matrix pass cleanly.
- Ready to build the native Slint desktop GUI in **Phase 4**.
