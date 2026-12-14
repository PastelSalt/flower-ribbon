# Phase 4 — Native Windows GUI (`apps/ribbon-ui` in Slint 1.19)

- **Plan Version:** `v1`
- **Phase:** `4 — Native GUI`
- **Milestone:** `v1.0 Core`
- **Status:** `Completed` (`2026-12-14`)
- **Prerequisites:** Phase 3 (`ribbon-cli` and full fault test matrix passing)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 10, 11, 12), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 1, 4.C, 5)

---

## 1. Goal & Scope

Deliver the native Windows `x86_64` desktop application in `apps/ribbon-ui` using Slint `1.19` (`renderer-femtovg`), featuring the pastel-pink/cream aesthetic, 5 views, live Stealth Budget Meter, native file dialogs, and non-blocking background worker threads—completing the **v1.0** milestone.

- **In Scope:**
  - `apps/ribbon-ui` with `slint = "1.19"` (`backend-winit`, `renderer-femtovg` supporting `backdrop-blur` on Windows without heavy Skia source builds), native file picker (`rfd` `0.17.2`), and `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`.
  - Soft pastel-pink/cream visual theme, rounded cards, minimal vector flower/ribbon motif, `backdrop-blur` surfaces, and automatic support for Windows reduced-motion settings.
  - Five views: `Hide`, `Extract`, `Analyze`, `Settings`, and `About` (including `AboutSlint`).
  - Live Stealth Budget Meter (`< 0.10` / `0.10–0.25` / `> 0.25 bpp` for PNG).
  - Background worker threads (`std::thread::spawn` + `slint::invoke_from_event_loop`) keeping the UI responsive during Argon2id and `oxipng`.
- **Out of Scope:**
  - Active Phase 5 JPEG / PNG v2 toggles (Settings marks Experimental Randomized Cascade disabled until Phase 6).

---

## 2. Target File Map

- `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `apps/ribbon-ui/Cargo.toml`
- `MODIFIED`: `apps/ribbon-ui/src/main.rs`, `apps/ribbon-ui/ui/app.slint`
- `CREATED`: `apps/ribbon-ui/src/worker.rs`, `apps/ribbon-ui/src/state.rs`
- `CREATED`: `apps/ribbon-ui/ui/theme.slint`, `apps/ribbon-ui/ui/components/{flower_mark,widgets}.slint`, `apps/ribbon-ui/ui/views/{hide,extract,analyze,settings,about}.slint`
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [x] **Renderer, Theme & Window Shell**
  - [x] Configure `slint` `1.19` with `backend-winit` and `renderer-femtovg` (`backdrop-blur: 12px` compiling cleanly on Windows `x86_64`).
  - [x] Implement `theme.slint` (pastel pink accents, cream/white surfaces, rounded cards, vector flower/ribbon emblem in `flower_mark.slint`, reduced-motion awareness).
  - [x] Build sidebar navigation shell in `app.slint` switching between `Hide`, `Extract`, `Analyze`, `Settings`, and `About`.
- [x] **Five Core Views**
  - [x] **Hide View:** Cover PNG + payload + output pickers, live cover thumbnail, password input with 4-tier strength indicator, live Stealth Budget Meter (`Green` `< 0.10 bpp`, `Yellow` `0.10–0.25 bpp`, `Red` `> 0.25 bpp`, `OverCapacity`), and encode trigger.
  - [x] **Extract View:** Stego PNG + thumbnail preview, password input, destination directory picker, sanitized filename readout, and generic error banner.
  - [x] **Analyze View:** Side-by-side cover vs. stego previews + `ribbon-eval` metrics grid (PSNR, SSIM, Chi-Square PoV, RS $\hat{p}$, file-size delta, `bpp`, modification rate, timing & peak RSS, format/BLAKE3 badges).
  - [x] **Settings View:** Zstd compression level (`0–19`, default `9`), decompression cap (`16–1024 MiB`, default `256`), safe `oxipng` effort preset (`0–6`, default `2`), and Phase 6 experimental toggle placeholder.
  - [x] **About View:** Honest security scope & limitations summary, `MIT OR Apache-2.0` notice, and `AboutSlint` attribution widget.
- [x] **Concurrency & Memory Hygiene**
  - [x] Offload all `ribbon-core` and `ribbon-eval` operations to background worker threads communicating via `slint::invoke_from_event_loop`.
  - [x] Wrap UI password buffers in `Zeroizing<String>` and clear password fields immediately upon job dispatch.

---

## 4. Verification & Test Plan

- [x] `cargo clippy --workspace --all-targets -- -D warnings` — zero warnings (`16.87s`).
- [x] `cargo test --workspace` — `39 passed; 0 failed` (`1` `ribbon-cli`, `5` `fault_matrix`, `3` `roundtrip_png`, `20` `ribbon-core`, `7` `ribbon-eval`, `3` `ribbon-ui`).
- [x] `cargo build -p ribbon-ui --release` — compiled cleanly with `strip = true`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `--remap-path-prefix` (`target\release\ribbon-ui.exe` = `13,025,280` bytes).
- Note: Interactive GUI window launch was not run inside the headless automation session; all UI state, Slint compilation, background worker types, and hardened release binary linking passed.

---

## 5. Documentation Maintenance Gate

- [x] Update `CODEMAP.md` with `apps/ribbon-ui` Rust modules and `.slint` view hierarchy.
- [x] Update `README.md` with GUI launch/build instructions (`cargo run -p ribbon-ui`, `cargo build -p ribbon-ui --release`) and v1.0 completion status.
- [x] Append Phase 4 entry to `LOG.md` documenting release build size and verification results.

---

## 6. Exit Criteria

- Native Windows executable (`target\release\ribbon-ui.exe`, `13,025,280` bytes) built and verified with zero JVM/WebView2 dependencies.
- All 7 criteria in the **v1.0 Definition of Success** met cleanly.
- Ready for **Phase 5** (`v1.1` carrier expansion: STC, PNG v2 HILL, Baseline JPEG).
