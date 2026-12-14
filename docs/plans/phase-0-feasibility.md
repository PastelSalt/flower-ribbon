# Phase 0 — Feasibility & Workspace Setup

- **Plan Version:** `v1`
- **Phase:** `0 — Feasibility`
- **Milestone:** `v1.0 Core`
- **Status:** `Completed` (`2026-12-14`)
- **Prerequisites:** Windows `x86_64`, Rust toolchain `1.88+` (`stable-x86_64-pc-windows-msvc`), Visual Studio C++ Build Tools (MSVC), `git`
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md), [`docs/RESEARCH.md`](../RESEARCH.md), [`INSTRUCTIONS.md`](../../INSTRUCTIONS.md)

---

## 1. Goal & Scope

Establish the compiling 4-member Cargo workspace skeleton on Windows `x86_64`, verify dependency resolution for every pinned v1.0 crate (including native C builds for `zstd` and Slint's FemtoVG backend), and author the foundational Phase 0 documentation (`architecture.md`, `threat-model.md`, `limitations.md`).

- **In Scope:**
  - Git initialization & `.gitignore` (if authorized by user).
  - Root `Cargo.toml` workspace manifest, `.cargo/config.toml` release path-remapping, and pinned `[workspace.dependencies]`.
  - Minimal compiling stubs for `ribbon-core`, `ribbon-eval`, `ribbon-cli`, and `ribbon-ui` (with a minimal `slint` `1.19` window smoke test).
  - Authoring `docs/architecture.md`, `docs/threat-model.md`, and `docs/limitations.md`.
- **Out of Scope:**
  - Any cryptographic, compression, manifest, or steganographic logic (Phase 1+).
  - Enabling `aegis` or `ascon-aead128` in default builds (Phase 6 experimental features).

---

## 2. Target File Map

- `CREATED`: `.gitignore`
- `CREATED`: `.cargo/config.toml`
- `CREATED`: `Cargo.toml`, `Cargo.lock`
- `CREATED`: `crates/ribbon-core/Cargo.toml`, `crates/ribbon-core/src/lib.rs`
- `CREATED`: `crates/ribbon-eval/Cargo.toml`, `crates/ribbon-eval/src/lib.rs`
- `CREATED`: `apps/ribbon-cli/Cargo.toml`, `apps/ribbon-cli/src/main.rs`
- `CREATED`: `apps/ribbon-ui/Cargo.toml`, `apps/ribbon-ui/build.rs`, `apps/ribbon-ui/src/main.rs`, `apps/ribbon-ui/ui/app.slint`
- `CREATED`: `docs/architecture.md`, `docs/threat-model.md`, `docs/limitations.md`
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [x] **Toolchain & Repository Init**
  - [x] Confirm `rustc --version` >= `1.88.0` (`1.100.1`), `cargo --version` (`1.100.1`), and MSVC linker (`Visual Studio Build Tools 2026`).
  - [x] Initialize Git repository (`git init -b main`), add `.gitignore` (`/target`, `/samples`, `**/*.rs.bk`, IDE/OS noise, test output artifacts), and create an initial docs commit (`aad8119`).
- [x] **Workspace `Cargo.toml` & Hardened Release Profile**
  - [x] Configure `[workspace]` with `resolver = "3"` (Edition 2024 MSRV-aware resolver) and members: `crates/ribbon-core`, `crates/ribbon-eval`, `apps/ribbon-cli`, `apps/ribbon-ui`.
  - [x] Set `[workspace.package]`: `edition = "2024"`, `rust-version = "1.88"`, `license = "MIT OR Apache-2.0"`.
  - [x] Pin `[workspace.dependencies]`: `argon2 = "0.6.0"`, `blake3 = "1.8.9"`, `chacha20poly1305 = "0.11.0"`, `chacha20 = "0.10.2"`, `getrandom = "0.4.4"`, `zeroize = "1.9.2"`, `secrecy = "0.10.3"`, `windows-sys = { version = "0.101.0", features = ["Win32_System_Memory"] }`, `zstd = "0.14.5"`, `tempfile = "3.27.0"`, `png = "0.18.1"`, `image = "0.25.10"`, `oxipng = "10.2.1"`, `slint = "1.19"`, `slint-build = "1.19"`.
  - [x] Configure `[profile.release]` (`strip = true`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`).
  - [x] Add `.cargo/config.toml` configuring `--remap-path-prefix` for release builds so local user paths are stripped.
- [x] **Crate Stubs**
  - [x] Scaffold `ribbon-core` (with zero UI dependencies) and `ribbon-eval` library stubs.
  - [x] Scaffold `apps/ribbon-cli` minimal binary stub.
  - [x] Scaffold `apps/ribbon-ui` with `slint-build` and a minimal `ui/app.slint` verifying `renderer-femtovg` + `backdrop-blur` compilation on Windows.
- [x] **Phase 0 Documentation**
  - [x] Write `docs/architecture.md` summarizing crate boundaries, data flow, and carrier/codec traits.
  - [x] Write `docs/threat-model.md` covering adversary capabilities, confidentiality/integrity boundaries, and non-goals.
  - [x] Write `docs/limitations.md` covering channel fragility, known-original diff attacks, capacity physics, OS memory caveats, and empirical stealth.

---

## 4. Verification & Test Plan

Run from workspace root:
- [x] `cargo check --workspace` — exited `0` (`2.79s`, zero warnings).
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exited `0` (`19.40s`, zero warnings).
- [x] `cargo test --workspace` — exited `0` (`4` passed across `ribbon-core`, `ribbon-eval`, `ribbon-cli`, `ribbon-ui`).
- [x] Verify `ribbon-core` dependency tree (`cargo tree -p ribbon-core --depth 1`) contains zero `slint`/`winit`/UI crates.

---

## 5. Documentation Maintenance Gate

- [x] Update `CODEMAP.md` with the new workspace layout, crate stubs, and `docs/` files.
- [x] Update `README.md` with actual build/check commands and supported PNG variant summary.
- [x] Append a Phase 0 completion entry in `LOG.md` including executed `cargo` verification outputs.

---

## 6. Exit Criteria

- Clean `cargo check --workspace`, `cargo clippy --workspace --all-targets`, and `cargo test --workspace` on Windows `x86_64`.
- Supported image variants and threat boundaries documented in `docs/`.
- Ready to implement `ribbon-core` internals in **Phase 1**.
