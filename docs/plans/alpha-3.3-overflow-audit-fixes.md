# Alpha 3.3 / v1.0.0-rc.1 Plan — Final Pre-Release Hardening, Responsiveness & Discreet Audit Fixes

**Plan Version:** `v3` (Single-Pass Pre-`v1.0.0` Freeze & Release Candidate Blueprint)  
**Target Milestone:** `v1.0.0-rc.1` (or `v0.1.0-alpha.3.3` if continuing alpha numbering until `v1.0.0`)  
**Status:** `Completed`  
**Author:** PastelSalt (`Kyle Zoleta`)  
**Previous Milestone:** [Alpha 3.2 (`v0.1.0-alpha.3.2`)](./alpha-3.2-overflow-and-polish.md)

---

## Release Naming & Lifecycle Recommendation

Since this is the **final feature/architecture fix pass before the true stable release**, standard SemVer naming fits cleanly:

1. **`v1.0.0-rc.1` (this milestone — Release Candidate 1, or `v0.1.0-alpha.3.3`):** Locks all core formats (`FORMAT_VERSION = 1`, `RibbonVault` v1), steganography engines, Dual-Ribbon, Overflow Mode, RAM hygiene, and UI UX flows. No new major features after this cut.
2. **`v1.0.0` (True / General Availability Release):** After final testing/soak of `rc.1` (only minor copy tweaks or bug fixes if needed), tag **`v1.0.0`**.
3. **`v1.0.x` (Post-Release Maintenance):** Bugfixes, security patches, and non-breaking UI refinements only.

---

## Context

Following the full E2E re-audit of **Alpha 3.2 (`7594868`)** and a final pre-`1.0` readiness sweep across UX responsiveness, RAM usage, 5-tab Discreet Mode consistency, and technical documentation:
- **Verified Passing Today:** Core crypto & `AppendedTail = 0x20`, PNG `IEND` / JPEG `EOI` isolation, >2 MiB Zstd entropy probe, Dual-Ribbon capacity guards, `cargo test -p ribbon-core --all-features` (`34 passed, 1 ignored`), static CRT linkage, and `0` broken Markdown links.
- **Resolved Here Before `1.0` Freeze:** 5 audit fixes (`A3.3-01`–`A3.3-05`) plus 5 final pre-release hardening/polish items (`A3.3-06`–`A3.3-10`).

---

## Scope & Task Matrix

### Part A — Alpha 3.2 Audit Remediations (`A3.3-01`–`A3.3-05`)

| ID | Severity | Files | Issue & Planned Fix |
| :--- | :--- | :--- | :--- |
| `A3.3-01` | High | `apps/ribbon-ui/src/main.rs` | `sync_discreet_idle_copy` currently resets `hide_pack_summary` to `"No items queued yet"` even when files are already queued, and clobbers custom Quick Note titles back to `"note.txt"` whenever `on_refresh_hide_budget` triggers. Fix by guarding `hide_pack_summary` updates to empty queues only (`queue.is_empty()`), and only resetting `hide_note_title`, `hide_hidden_note_title`, and `vault_note_title` when empty or still matching `"secret-note.txt"` / `"vault-secret.txt"`. |
| `A3.3-02` | High | `apps/ribbon-ui/src/{state,worker,main}.rs`, `apps/ribbon-ui/ui/views/{hide,extract}.slint` | Once files are queued under Discreet Mode (`simple_mode = false`), `build_budget_preview` exposes steganography/crypto strings (`"Overflow Tail (Size Visible • Encrypted)"`, `"AppendedTail (0x20, Argon2id + AEAD)"`, `"PNG v2/v3 HILL+STC"`, `"casual stealth"`), `on_pick_hide_cover` shows `"cipher B"`/`"eligible px"`/`"nzAC"`, and `hide.slint` (`412`, `456–498`) / `extract.slint` (`184`) show `"Argon2id 128 MiB + XChaCha20-Poly1305"`, `"Smart stealth (v2)"`, `"UERD + Wet-Paper STC h=7"`, and `"unlock hidden files in RAM"`. Fix by threading `discreet_mode: bool` through budget + cover descriptions with strictly neutral viewer copy (`tier == 5` -> `"Extended Container (Larger File)"`), and gating those Slint strings on `RibbonTheme.discreet-mode`. |
| `A3.3-03` | Medium | `apps/ribbon-ui/src/portable.rs` | `load_portable_settings()` uses `serde_json::from_str(&raw)` directly, so Windows Notepad / PowerShell UTF-8 BOM (`\u{feff}`) files silently fail to load while the pill still reads `Portable • Local JSON`. Strip leading `\u{feff}` via `raw.trim_start_matches('\u{feff}')` and add a BOM-prefixed JSON parsing unit test. |
| `A3.3-04` | Medium | `apps/ribbon-ui/src/state.rs` | `compute_dual_hide_budget_cached` reads full >100 MiB queues into RAM before reporting `OverCapacity`, whereas `compute_hide_budget_cached` skips compression blindly for any >2 MiB file even if highly compressible (e.g., large logs/text that Zstd shrinks to fit in-pixel). Add a shared `O(1)` 64 KiB mid-file seek-and-Zstd probe (`probe_sources_incompressible`) used by both single and dual budgets so huge incompressible media skip `fs::read` while huge compressible text files run accurate compression previews; add unit tests. |
| `A3.3-05` | Low | `apps/ribbon-cli/src/commands.rs`, `apps/ribbon-ui/ui/views/about.slint` | Append an `--allow-overflow` hint on `stderr` when `ribbon-cli hide` hits `InsufficientCapacity` without `--allow-overflow` (whenever cover `eligible_bits >= HEADER_OVERHEAD_BITS`), and mention `Overflow Tail` + its visible file-size trade-off in `about.slint`. |

### Part B — Final Pre-`v1.0.0` Hardening & Polish (`A3.3-06`–`A3.3-10`)

| ID | Severity | Files | Issue & Planned Fix |
| :--- | :--- | :--- | :--- |
| `A3.3-06` | High | `apps/ribbon-ui/src/{main,state}.rs` | Selecting or opening (`Opt-1`) a 100+ MiB overflow PNG/JPEG in Vault (`arm_vault_container_path`) calls `fs::read(path)` on the UI thread before displaying a thumbnail, freezing the window while reading the encrypted tail. Add streaming `read_image_prefix_for_preview(path)` reading strictly through PNG `IEND` or JPEG `EOI` via `BufReader<File>` so thumbnails appear instantaneously; full container bytes are read only on background Unlock. |
| `A3.3-07` | Medium | `crates/ribbon-core/src/pipeline.rs` | During large `AppendedTail` hides (e.g. 100+ MiB video), `payload`, `compressed_payload`, `payload_ciphertext`, and `stego_png`/`stego_jpeg` overlap in RAM (`~3x–4x` payload size). Explicitly `drop(compressed_payload)` right after `suite.encrypt(...)` and `drop(payload_ciphertext)` right after extending `stego_png`/`stego_jpeg` to cut peak transient RAM substantially with zero API change. |
| `A3.3-08` | Medium | `apps/ribbon-ui/ui/views/{analyze,about,onboarding}.slint` | Complete 5-tab `Discreet Viewer Mode` consistency: neutralize `AnalyzeView` (`"Inspect Image Metrics"`), `AboutView` (`"Application Information"`), and `OnboardingView` (neutral viewer guide or suppressed stego terms when `RibbonTheme.discreet-mode` is active) so switching tabs never breaks camouflage. |
| `A3.3-09` | Medium | `docs/{architecture,threat-model,limitations}.md`, `apps/ribbon-ui/ui/views/{about,onboarding}.slint` | Upgrade the three Phase 0 specs (`architecture.md`, `threat-model.md`, `limitations.md`) from `Phase 0 Baseline` / `"JPEG: Planned (Phase 5)"` to accurate `v1.0` reality (`PNG v1–v4`, Baseline JPEG `UERD + Wet-Paper STC`, `RibbonVault`, opt-in `Dual-Ribbon`, and `Overflow Mode / AppendedTail = 0x20` including its explicit file-size visibility caveat), and sync `about.slint` + `onboarding.slint` honest-scope copy. |
| `A3.3-10` | Chore | `Cargo.toml`, `scripts/package-portable.ps1`, `CHANGELOG.md`, `README.md`, `CODEMAP.md`, `docs/plans/README.md`, `LOG.md` | Create root `CHANGELOG.md` covering `v0.1.0-alpha.1` through the final pre-release cut, bump version strings cleanly to the finalized tag (`1.0.0-rc.1` or `0.1.0-alpha.3.3`), and keep `PastelSalt` (`Kyle Zoleta`) attribution clean. |

---

## Single-Pass Execution Blueprint (Ordered 6-Wave Patch Plan)

Execute these six waves in exact dependency order so every crate, Slint UI component, and documentation file is edited cleanly in a single pass with zero rework.

### Wave 1 — Core Memory Drops & CLI Hint (`ribbon-core` & `ribbon-cli`)
1. **`crates/ribbon-core/src/pipeline.rs` (`A3.3-07`):**
   - In `hide_png_with_kind` (`~lines 310–375`) and `hide_jpeg_with_kind` (`~lines 615–650`), immediately `drop(compressed_payload);` right after `suite.encrypt(...)` succeeds, and immediately `drop(payload_ciphertext);` right after `stego_png.extend_from_slice(&payload_ciphertext)` / `stego_jpeg.extend_from_slice(&payload_ciphertext)` (or after STC embed returns).
2. **`apps/ribbon-cli/src/commands.rs` (`A3.3-05`):**
   - In `run_hide` (`~lines 530–545`), catch `Err(RibbonError::InsufficientCapacity { available_bits, .. })` when `!args.allow_overflow && available_bits >= HEADER_OVERHEAD_BITS` and format the error with an appended hint: `"{err} (hint: re-run with --allow-overflow to append encrypted ciphertext after IEND/EOI; visibly increases file size)"`.

### Wave 2 — Portable Settings BOM Fix & Streaming/Probe State Helpers (`apps/ribbon-ui/src/{portable,state}.rs`)
1. **`apps/ribbon-ui/src/portable.rs` (`A3.3-03`):**
   - Extract `pub fn parse_portable_settings(raw: &str) -> Option<PortableSettings>` using `raw.trim_start_matches('\u{feff}')` and call it from `load_portable_settings()`.
   - Add unit test `parses_utf8_bom_prefixed_settings_json` covering `"\u{feff}{...}"`.
2. **`apps/ribbon-ui/src/state.rs` (`A3.3-02`, `A3.3-04`, `A3.3-06`):**
   - **Streaming image prefix reader (`A3.3-06`):** Add `pub fn read_image_prefix_for_preview(path: &Path) -> Result<Vec<u8>, String>` (bounded `64 MiB` max prefix, buffered 64 KiB reader) reading only through PNG `IEND` (`pos + 12 + len` after 8-byte signature) or Baseline JPEG `EOI` (`0xFF 0xD9` walking marker lengths + byte-stuffed `0xFF 0x00` / `RST0..7` inside SOS). Never reads any appended overflow tail.
   - **Shared `O(1)` Zstd probe (`A3.3-04`):** Extract `probe_sources_incompressible(sources: &[PackSource], compression_level: i32) -> bool`: sums raw sizes; for any disk file `> 2 MiB`, opens `File`, seeks to `(len - 64 KiB) / 2` with `SeekFrom::Start`, reads `64 KiB`, compresses via `zstd::stream::Encoder::new(Vec::new(), compression_level.min(3))`, and returns `true` iff every >2 MiB disk item achieves `< 2%` savings (`probe_out.len() * 100 >= sample.len() * 98`) with negligible small items. Use this in BOTH `compute_hide_budget_cached` and `compute_dual_hide_budget_cached` before calling `compressed_sources_len`!
   - **Strict Discreet budget copy (`A3.3-02`):** Add `discreet_mode: bool` to `compute_hide_budget_cached` and `build_budget_preview`:
     - Labels: `"Optimal Size"` (`1`), `"Standard Size"` (`2`), `"Large Payload"` (`3`), `"Unsupported Cover"` (`4`), `"Extended Container (Larger File)"` (`5`).
     - `bpp_text`: neutral byte/size summary (`"Standard fit (<size>)"` / `"Extended container (<size> added)"`), zero `bpp`/`bpnzAC` or cipher mentions.
     - `coaching_tip`: plain neutral viewer guidance (`"Output image fits within standard container bounds."` / `"Output size will be larger than standard image bounds due to attached data."`), zero stego/crypto terms.
   - **Unit tests:** Add `reads_image_prefix_without_reading_appended_tail` (verifying 10 MiB tail after PNG `IEND` & JPEG `EOI` is never read), `probe_skips_incompressible_and_compresses_text_in_both_budgets`, and `discreet_budget_preview_omits_stego_terms`.

### Wave 3 — GUI Worker & Main Wiring (`apps/ribbon-ui/src/{worker,main}.rs`)
1. **`apps/ribbon-ui/src/worker.rs` (`A3.3-02`):**
   - Add `discreet_mode: bool` parameter to `spawn_budget_job` and pass it to `compute_hide_budget_cached`.
2. **`apps/ribbon-ui/src/main.rs` (`A3.3-01`, `A3.3-02`, `A3.3-06`):**
   - Update `sync_discreet_idle_copy(app: &AppWindow, discreet: bool, pack_queue_empty: bool)`: only set `app.set_hide_pack_summary("No items queued yet".into())` if `pack_queue_empty == true`; only reset `hide_note_title`, `hide_hidden_note_title`, and `vault_note_title` when empty or equal to `"secret-note.txt"` / `"vault-secret.txt"`.
   - Pass `discreet_mode` in `update_hide_budget_ui` -> `spawn_budget_job`.
   - Replace `fs::read(&path)` with `read_image_prefix_for_preview(&path)` in BOTH `arm_vault_container_path` (`~line 361`) and `on_pick_hide_cover` (`~line 450`) so 100+ MiB overflow containers open instantaneously.
   - Add `if discreet_mode` cover description branch in `on_pick_hide_cover` (`~lines 466–496`): `"PNG {}×{} • Ready"` / `"JPEG {}×{} • Ready"`.

### Wave 4 — 5-Tab Discreet Slint Parity & Version Bump (`apps/ribbon-ui/ui/...`, `Cargo.toml`, `scripts/package-portable.ps1`)
1. **`apps/ribbon-ui/ui/views/hide.slint` (`A3.3-02`):**
   - Line `410`: when `RibbonTheme.discreet-mode`, use `"Enter access passphrase"`.
   - Lines `456–483`: when `RibbonTheme.discreet-mode`, show neutral mode names (`"Preset 1"`/`"Fast"`, `"Preset 2"`/`"Balanced"`, `"Preset 3"`/`"Compact"`, `"Preset 4"`/`"High Density"`).
   - Line `495`: when `RibbonTheme.discreet-mode`, show `"JPEG Mode: Uses default image export settings (PNG presets apply to PNG files only)."`.
2. **`apps/ribbon-ui/ui/views/extract.slint` (`A3.3-02`):**
   - Line `184`: when `RibbonTheme.discreet-mode`, show `"Enter the container passphrase to inspect or export attached files in memory."`.
3. **`apps/ribbon-ui/ui/views/analyze.slint` (`A3.3-08`):**
   - Neutralize title (`"Inspect Image Metrics"`), button labels (`"Select Image"`, `"Select Data File"`, `"Run Check"`), preview titles (`"Original Image"`, `"Exported Image"`, `"Comparison View"`), and metric subtitles when `RibbonTheme.discreet-mode` is true.
4. **`apps/ribbon-ui/ui/views/about.slint` (`A3.3-05`, `A3.3-08`, `A3.3-09`):**
   - Under `RibbonTheme.discreet-mode`, display `"About Image Viewer"` + neutral portable utility copy and hide `"Replay Tutorial"` (or render neutral viewer overview); under normal mode, update feature/scope bullets to include `Overflow Tail` (after `IEND`/`EOI`, visibly increases file size) and sync version strings.
5. **`apps/ribbon-ui/ui/views/onboarding.slint` (`A3.3-08`, `A3.3-09`, `A3.3-10`):**
   - Sync header subtitle to the target release label; add `Overflow Mode` mention in slide copy; add neutral viewer text if opened under `RibbonTheme.discreet-mode`.
6. **Version Sync (`A3.3-10`):**
   - Update `Cargo.toml`, `scripts/package-portable.ps1`, and `apps/ribbon-ui/ui/app.slint` to target tag (`1.0.0-rc.1` or `0.1.0-alpha.3.3`).

### Wave 5 — Pre-1.0 Technical Docs & `CHANGELOG.md`
1. **`docs/architecture.md`, `docs/threat-model.md`, `docs/limitations.md` (`A3.3-09`):**
   - Update status from `Phase 0 Baseline` to `v1.0 Architecture / Release Baseline`.
   - Document Baseline JPEG (`UERD + Wet-Paper STC h=7`), `PNG v1–v4` (including Ternary `±1` STC), `RibbonVault` (`RVLT`), opt-in `Dual-Ribbon` (`dual.rs`), and opt-in `Overflow Mode` (`AppendedTail = 0x20`, zero plaintext headers, strict `IEND`/`EOI` bounds, explicit non-covert file-size trade-off).
2. **Release Summary (`A3.3-10`):**
   - Create root `CHANGELOG.md` covering `v0.1.0-alpha.1` through this pre-1.0 cut.
   - Update `README.md`, `CODEMAP.md`, `docs/plans/README.md`, and `LOG.md` (with final artifacts, SHA-256 checksums, and verification results).

### Wave 6 — Single-Pass Verification Gate & Local Commit
1. `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`).
2. `cargo test --workspace`, `cargo test --workspace --features experimental-cascade`, and `cargo test -p ribbon-core --all-features`.
3. `.\scripts\package-portable.ps1` + `dumpbin /dependents` on packaged `.exe`s (`0` non-system CRT imports).
4. Black-box CLI `--allow-overflow` hint verification + streaming 25 MiB overflow preview check.
5. Live `PrintWindow` + `read_file` capture across Hide (with queued files + UTF-8 BOM `ribbon-settings.json` in `discreet_mode: true`), Viewer, Inspect, and About (`0` leaked stego terms; temporary screenshots cleaned up).
6. Markdown relative link audit (`BROKEN_LINKS=0`) + clean local commit as `Kyle Zoleta` (`PastelSalt`).

---

## Verification & Acceptance Plan

1. **Unit & Integration Tests:**
   - New unit tests in `apps/ribbon-ui/src/{portable,state}.rs` verifying UTF-8 BOM `ribbon-settings.json` loading, active-queue/title preservation + neutral copy under `discreet_mode: true`, `probe_sources_incompressible` behavior for large incompressible vs. compressible sources in single and dual budgets, and streaming `read_image_prefix_for_preview` prefix bounds on overflow PNG/JPEG files.
   - `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`).
   - `cargo test --workspace` & `cargo test --workspace --features experimental-cascade` (`0` failures; `bench_phase6_*` remains `#[ignore]`).
2. **Portable Packaging & CRT Check:**
   - `.\scripts\package-portable.ps1` producing the final pre-release ZIP + `SHA256SUMS.txt`.
   - `dumpbin /dependents` confirming `0` non-system CRT DLL imports on `ribbon-ui.exe` and `ribbon-cli.exe`.
3. **Black-Box CLI Verification:**
   - Confirm `ribbon-cli.exe hide` without `--allow-overflow` on an oversized payload emits the `--allow-overflow` hint (when cover fits the 312 B header) and exits cleanly with `0` files written.
4. **Live Visual Gate (`PrintWindow` + `read_file`):**
   - Load UTF-8 BOM `ribbon-settings.json` with `discreet_mode: true` (`show_onboarding_on_startup: false`), confirm settings load cleanly, capture views across Hide, Viewer, Inspect/Analyze, Preferences/Settings, and Info/About, verify zero stego terms leak under Discreet Mode and active queue summaries stay intact, inspect PNG captures via `read_file`, then clean up temporary capture files.
5. **Markdown Link & Contributor Audit:**
   - Relative link check across all `.md` files (`0` broken links) and `git diff` attribution check (`PastelSalt` / `Kyle Zoleta` only).
