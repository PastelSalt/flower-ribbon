# Phase 4 — Native Windows GUI (`apps/ribbon-ui` in Slint 1.19)

- **Plan Version:** `v1`
- **Phase:** `4 — Native GUI`
- **Milestone:** `v1.0 Core`
- **Status:** `Pending`
- **Prerequisites:** Phase 3 (`ribbon-cli` and full fault test matrix passing)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 10, 11, 12), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 1, 4.C, 5)

---

## 1. Goal & Scope

Deliver the native Windows `x86_64` desktop application in `apps/ribbon-ui` using Slint `1.19` (`renderer-femtovg`), featuring the pastel-pink/cream aesthetic, 5 views, live Stealth Budget Meter, native file dialogs, and non-blocking background worker threads—completing the **v1.0** milestone.

- **In Scope:**
  - `apps/ribbon-ui` with `slint = "1.19"` (`backend-winit`, `renderer-femtovg` supporting `backdrop-blur` on Windows without heavy Skia source builds), native file picker (`rfd`), and `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`.
  - Soft pastel-pink/cream visual theme, rounded cards, minimal SVG flower/ribbon motifs, `backdrop-blur` surfaces, and automatic support for Windows reduced-motion settings.
  - Five views: `Hide`, `Extract`, `Analyze`, `Settings`, and `About` (including `AboutSlint` attribution).
  - Live Stealth Budget Meter (`< 0.10` / `0.10–0.25` / `> 0.25 bpp` for PNG; `< 0.05` / `0.05–0.15` / `> 0.15 bpnzAC` for JPEG).
  - Background worker threads (`std::thread::spawn` + `slint::invoke_from_event_loop`) keeping the UI responsive during Argon2id and `oxipng`.
- **Out of Scope:**
  - Active Phase 5 JPEG / PNG v2 toggles (Settings/UI should cleanly hide or mark post-v1.0 options disabled until Phase 5/6).

---

## 2. Target File Map

- `MODIFIED`: `Cargo.toml`, `apps/ribbon-ui/Cargo.toml`
- `MODIFIED`: `apps/ribbon-ui/src/main.rs`, `apps/ribbon-ui/ui/app.slint`
- `CREATED`: `apps/ribbon-ui/src/worker.rs`, `apps/ribbon-ui/src/state.rs`
- `CREATED`: `apps/ribbon-ui/ui/theme.slint`, `apps/ribbon-ui/ui/components/*.slint`, `apps/ribbon-ui/ui/views/{hide,extract,analyze,settings,about}.slint`
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [ ] **Renderer, Theme & Window Shell**
  - [ ] Configure `slint` `1.19` with `backend-winit` and `renderer-femtovg` (verify `backdrop-blur` renders cleanly on Windows `x86_64`).
  - [ ] Implement `theme.slint` (pastel pink accents, cream/white surfaces, rounded cards, legible typography, vector flower/ribbon header emblem, reduced-motion awareness).
  - [ ] Build navigation shell switching between `Hide`, `Extract`, `Analyze`, `Settings`, and `About`.
- [ ] **Five Core Views**
  - [ ] **Hide View:** Drag-and-drop cover PNG + payload file slots (plus native file picker), password input with basic entropy/strength indicator, live Stealth Budget Meter (`Green` `< 0.10 bpp`, `Yellow` `0.10–0.25 bpp`, `Red` `> 0.25 bpp` or over capacity), and encode trigger.
  - [ ] **Extract View:** Drag-and-drop stego PNG slot, password input, destination directory picker, sanitized filename preview before saving, and extract trigger.
  - [ ] **Analyze View:** Cover vs. Stego comparison panel displaying `ribbon-eval` metrics (PSNR, SSIM, Chi-Square PoV, RS $\hat{p}$, file-size delta pre/post-`oxipng`, `bpp`, modification rate, processing time).
  - [ ] **Settings View:** Zstd compression level (`0–19`, default `9`), decompression memory cap (default `256 MiB`), safe `oxipng` effort preset, and future experimental toggle placeholder (disabled/marked Phase 6 until implemented).
  - [ ] **About View:** Honest security scope & limitations summary, crate license notices, and `AboutSlint` attribution widget.
- [ ] **Concurrency & Memory Hygiene**
  - [ ] Offload all `ribbon-core` and `ribbon-eval` operations to background worker threads communicating via `slint::invoke_from_event_loop`.
  - [ ] Wrap UI password buffers in `Zeroizing<String>` and clear password fields immediately after job dispatch/completion.

---

## 4. Verification & Test Plan

- [ ] `cargo build -p ribbon-ui --release` — compiles cleanly with `strip = true`, `lto = "fat"`, `panic = "abort"`.
- [ ] `cargo test --workspace` and `cargo clippy --workspace --all-targets` — pass with zero warnings.
- [ ] Manual Windows GUI verification checklist:
  - [ ] Window stays responsive (animations/cancel/hover work) during Argon2id + `oxipng` execution.
  - [ ] Stealth Budget Meter transitions accurately across Green / Yellow / Red thresholds.
  - [ ] Wrong password in Extract view shows a clean generic error dialog and writes zero files.
  - [ ] `backdrop-blur` and reduced-motion behavior verified visually.

---

## 5. Documentation Maintenance Gate

- [ ] Update `CODEMAP.md` with `apps/ribbon-ui` Rust modules and `.slint` view hierarchy.
- [ ] Update `README.md` with GUI launch instructions (`cargo run -p ribbon-ui`) and v1.0 completion status.
- [ ] Append Phase 4 entry to `LOG.md` documenting release build size and GUI verification results.

---

## 6. Exit Criteria

- Native Windows executable (`ribbon-ui.exe`) built and verified across all 5 views with zero JVM/WebView2 dependencies.
- All 7 criteria in the **v1.0 Definition of Success** met cleanly.
- Ready for **Phase 5** (`v1.1` carrier expansion: STC, PNG v2 HILL, Baseline JPEG).
