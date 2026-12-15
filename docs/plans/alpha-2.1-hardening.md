# Alpha 2.1 Hardening & Audit Remediation Plan (`v0.1.0-alpha.2.1`)

- **Plan Version:** `v1` (Remediation Baseline from Full End-to-End Audit of Alpha 2)
- **Target Release:** `v0.1.0-alpha.2.1` (Focused Defect & Parity Hardening)
- **Type:** Stabilization & Spec-Parity Release (non-breaking binary contract over `v0.1.0-alpha.2`)
- **Author / Maintainer:** `PastelSalt`
- **Status:** `Completed` (all `A2.1-01`–`A2.1-16` changes implemented and automated/packaging suites passed cleanly alongside Alpha 2.2; live desktop visual check pending user launch)
- **Baseline:** [`alpha-2-refinement.md`](./alpha-2-refinement.md) (`v0.1.0-alpha.2` committed at `18c6987`)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md), [`docs/RESEARCH.md`](../RESEARCH.md), [`docs/architecture.md`](../architecture.md), [`docs/threat-model.md`](../threat-model.md)

---

## 1. Goal & Scope

Alpha 2 (`18c6987`) established the multi-file `RibbonVault` engine, portable static-CRT Windows packaging, uniform clean-image prompting, and the Slint `1.19` Studio shell. A subsequent line-by-line E2E code, layout, security-hygiene, and release-binary audit surfaced **16 concrete bugs, spec gaps, and UI rough edges** (`A2.1-01` through `A2.1-16`).

Alpha 2.1 fixes **all 16 findings** cleanly without changing the cryptographic binary format (`FORMAT_VERSION = 1`, `Manifest` offset `246`, `RVLT` v1) and without introducing installer bloat.

- **In Scope:**
  1. **Workstream 1 (`A2.1-01`–`A2.1-04`):** Core engine boundary fixes (`129–256B` single-file fallback, `--only` duplicate-collision selectivity, public atomic writer) + single-pass `Analyze` evaluation with matching diff heatmap.
  2. **Workstream 2 (`A2.1-05`–`A2.1-08`):** True in-RAM Add/Remove vault editing before fresh-cover repack, complete `ram_preview_image` zeroization on lock/close, live idle-timer re-arming, post-Argon2id idle reset, format-locked save dialogs, and fail-fast form validation before password clearing.
  3. **Workstream 3 (`A2.1-09`):** Native JPEG cover, stego, and zero-disk `Keepsake Drawer` RAM thumbnails everywhere in `ribbon-ui`.
  4. **Workstream 4 (`A2.1-10`–`A2.1-15`):** Inner `ScrollView` clipping & placeholder alignment fixes, initial `FocusScope` activation (`Esc` / `Ctrl+L`), true `FlowerMark` busy pulse + `reduced-motion` preference, neutral Discreet Viewer sidebar/busy chrome, cleaned UI copy + live `"Show guide on startup"` onboarding checkbox, and `evenodd` lock-icon keyhole cutout.
  5. **Workstream 5 (`A2.1-16`):** Dual `LICENSE` files (`MIT OR Apache-2.0`, `PastelSalt`) + bundling in `scripts/package-portable.ps1` and `SHA256SUMS.txt`.
- **Non-Goals (Deferred to Alpha 3):**
  - Dual-password Decoy Vault (`Opt-6`), PNG `v4` ternary `±1` STC, OS live-window drop targets (`UX-2`), and offline passphrase diceware (`UX-8`) remain in [`alpha-3-decoy-vault.md`](./alpha-3-decoy-vault.md).

---

## 2. Workstream 1 — Core Engine & Single-Pass Evaluation (`ribbon-core`, `ribbon-eval`)

### `A2.1-01` — Fix 129–256-Byte Filename Crash in Single-Entry Vaults
- **Problem:** `hide_vault_in_memory` ([`crates/ribbon-core/src/pipeline.rs`](../../crates/ribbon-core/src/pipeline.rs#L807-L817)) routes any 1-entry, `mtime_unix == 0` vault into `PayloadKind::SingleFile` (`0x00`), whose `Manifest` enforces `MAX_FILENAME_LEN = 128`, whereas `VaultEntry::from_bytes` accepts up to `MAX_VAULT_PATH_LEN = 256` UTF-8 bytes. A single file with a `129..=256`-byte name therefore errors unnecessarily.
- **Plan:** Require `vault.entries.len() == 1 && vault.entries[0].mtime_unix == 0 && vault.entries[0].raw_name.len() <= MAX_FILENAME_LEN` for compact `PayloadKind::SingleFile`, automatically using `PayloadKind::VaultBundle` (`0x01`) for `129..=256`-byte single filenames. Add a unit test verifying round-trip for a 200-byte UTF-8 filename.

### `A2.1-02` — Fix CLI `--only` Over-Matching on Sanitized Name Collisions
- **Problem:** `extract_vault_to_dir` ([`crates/ribbon-core/src/pipeline.rs`](../../crates/ribbon-core/src/pipeline.rs#L911-L916)) matches `filter` against both `sanitized_name` and `raw_name` per entry. When two packed files collide (`dir_a/notes.txt` -> `notes.txt` and `dir_b/notes.txt` -> `notes (2).txt`), passing `--only notes.txt` matches both entries and extracts both files.
- **Plan:** Resolve each requested `--only` filter token against `entry.sanitized_name` (exact case-insensitive match) first; only fall back to `entry.raw_name` matching when a filter token has zero `sanitized_name` matches. Add an assertion in [`tests/vault_roundtrip.rs`](../../tests/vault_roundtrip.rs) confirming `--only notes.txt` extracts strictly `notes.txt` and not `notes (2).txt`.

### `A2.1-03` — Public Atomic Write Helper for Repack Safety
- **Problem:** GUI repack (`spawn_repack_vault_job` in [`apps/ribbon-ui/src/worker.rs`](../../apps/ribbon-ui/src/worker.rs#L262)) uses raw `fs::write(&output_path, &out.stego_bytes)` instead of same-volume `NamedTempFile` atomic persistence.
- **Plan:** Expose `pub fn write_bytes_atomic(dest_path: &Path, bytes: &[u8]) -> Result<()>` (or `hide_vault_struct_to_file`) in [`crates/ribbon-core/src/pipeline.rs`](../../crates/ribbon-core/src/pipeline.rs) and switch GUI repack onto it so partial/power-loss writes never leave a corrupted target image.

### `A2.1-04` — Single-Pass `Analyze` Evaluation & Exact Diff Heatmap
- **Problem:** `spawn_eval_job` ([`apps/ribbon-ui/src/worker.rs`](../../apps/ribbon-ui/src/worker.rs#L330-L351)) runs `evaluate_png_roundtrip` and then runs a second independent `hide_png_in_memory` with a fresh random salt/nonce just to render the stego preview and pixel-diff heatmap. This doubles execution time and displays a heatmap from a *different* ciphertext scatter pattern than the displayed PSNR/SSIM/Chi-Square/RS numbers.
- **Plan:** Add `pub fn evaluate_png_roundtrip_with_stego(...) -> Result<(EvalReport, Vec<u8>)>` in [`crates/ribbon-eval/src/report.rs`](../../crates/ribbon-eval/src/report.rs) (keeping `evaluate_png_roundtrip` as a thin backwards-compatible delegating wrapper). Update `spawn_eval_job` to invoke `evaluate_png_roundtrip_with_stego` once so the diff heatmap visualizes the exact stego bytes measured by the metrics grid in half the runtime.

---

## 3. Workstream 2 — Unlocked Vault Editing, RAM Wipe Hygiene & Session Controls (`apps/ribbon-ui/src/`)

### `A2.1-05` — Implement True Add / Remove Entries in Unlocked Vault File Manager
- **Problem:** Alpha 2 Workstream B §3.3 promised *"Modify & Re-pack onto Fresh Cover..."* (adding or removing entries in the unlocked RAM vault before embedding into a fresh cover), but [`extract.slint`](../../apps/ribbon-ui/ui/views/extract.slint) and [`main.rs`](../../apps/ribbon-ui/src/main.rs) expose no Add File or Remove Row actions—only unmodified re-packing.
- **Plan:**
  - Add **`Add Files to Vault...`** button and per-row **`Remove`** (`×`) button in the unlocked Vault File Manager ([`extract.slint`](../../apps/ribbon-ui/ui/views/extract.slint), [`app.slint`](../../apps/ribbon-ui/ui/app.slint)).
  - Wire `add-vault-files()` and `remove-vault-entry(int)` callbacks in [`main.rs`](../../apps/ribbon-ui/src/main.rs) to mutate `UnlockedVaultState.extracted.vault.entries` in RAM:
    - Adding reads chosen files into `Zeroizing<Vec<u8>>` (`VaultEntry::from_bytes`, respecting `strip_timestamps` for `mtime_unix`) and re-runs collision-safe sanitized name deduplication (`notes (2).txt`) across the whole vault.
    - Removing removes the entry at `idx` (refusing or disabling remove if only 1 entry remains, or disabling repack when empty with clear banner guidance) and closes/clears the `Keepsake Drawer` preview if the removed row was open.
    - Track a `vault_dirty: bool` property in `AppWindow` so the summary bar shows `Modified in RAM — Re-pack Fresh Cover to save` until repacked.
    - Guard `repack_vault_fresh_cover` so neither `fresh_cover` nor `out_path` equals the currently open `stego_path`, and save via `A2.1-03` atomic write; after a clean repack, clear `vault_dirty` (or update summary message clearly).

### `A2.1-06` — Clear Decrypted `ram_preview_image` on Lock, Wipe & Preview Close
- **Problem:** `lock_and_wipe_vault_state` ([`apps/ribbon-ui/src/main.rs`](../../apps/ribbon-ui/src/main.rs#L163-L182)) and `on_close_ram_preview` ([`main.rs`](../../apps/ribbon-ui/src/main.rs#L567-L574)) clear `ram_preview_kind`, `title`, `text`, and `note`, but leave `ram_preview_image` untouched—retaining decrypted image pixels in Slint's image state after locking.
- **Plan:** Explicitly call `app.set_ram_preview_image(slint::Image::default())` in `lock_and_wipe_vault_state`, `on_close_ram_preview`, and whenever `spawn_unlock_vault_job` errors/resets state.

### `A2.1-07` — Live Idle-Lock Re-Arming & Post-KDF Reset
- **Problem:** Changing `Auto-Lock Idle Timeout` in Settings while a vault is already unlocked does not update `vault_idle_secs_remaining` (so switching from `0` Off to `3` min leaves auto-lock dead for the current session), and `reset_idle_timer` is called *before* Argon2id rather than right when unlock completes.
- **Plan:**
  - Call `reset_idle_timer(&app)` in `on_refresh_hide_budget` / `on_settings_changed` whenever `app.get_vault_unlocked()` is true (or add dedicated `on_idle_setting_changed`).
  - Also call `reset_idle_timer` inside `spawn_unlock_vault_job`'s `Ok(extracted)` UI-thread branch ([`worker.rs`](../../apps/ribbon-ui/src/worker.rs)) so the user gets the full configured idle window after Argon2id completes.

### `A2.1-08` — Format-Locked Save Dialogs & Validation Before Clearing Passphrases
- **Problem:** Save dialogs (`on_pick_hide_output`, `on_repack_vault_fresh_cover`) allow saving `.jpg` output when the cover is a PNG (or `.png` when JPEG), producing an extension/content mismatch. Also, clicking `Hide` / `Unlock` / `Analyze` with missing file paths clears the typed passphrase before validating the required paths.
- **Plan:**
  - Detect cover type (`PNG` vs `JPEG`) via extension or magic bytes in `on_pick_hide_output` and `on_repack_vault_fresh_cover` and pass **only** `"PNG Image" => &["png"]` or `"Baseline JPEG" => &["jpg", "jpeg"]` to `FileDialog::add_filter`, enforcing the matching extension if omitted.
  - Validate required non-empty file paths (and non-over-capacity state on Hide) *before* reading and wiping the typed passphrase in `on_run_hide`, `on_run_unlock_vault`, and `on_run_analyze`.

---

## 4. Workstream 3 — Native JPEG Previews Everywhere (`apps/ribbon-ui`)

### `A2.1-09` — Full JPEG Thumbnail Support Across Hide, Vault, Analyze & Keepsake Drawer
- **Problem:** `load_png_preview_from_bytes` ([`apps/ribbon-ui/src/state.rs`](../../apps/ribbon-ui/src/state.rs#L301-L306)) rejects every non-PNG file, leaving `Hide`, `Vault / Open` (including `Opt-5` Discreet Image Viewer mode), `Analyze` (cover + Baseline JPEG eval), and the `Keepsake Drawer` showing a gray text box for JPEGs.
- **Plan:**
  - Reuse `zune-jpeg` (already in `Cargo.lock` as a direct dependency of `image`/existing workspace graph—add explicitly or verify direct import compatibility in `apps/ribbon-ui/Cargo.toml`) in [`state.rs`](../../apps/ribbon-ui/src/state.rs) to decode baseline/standard RGB & grayscale JPEG bytes **strictly in RAM** into a `SharedPixelBuffer<Rgb8Pixel>` -> `slint::Image`:
    - `load_image_preview_from_bytes(bytes: &[u8]) -> Option<Image>` supporting both validated 8-bit PNGs and JPEGs cleanly with zero temporary files.
    - Apply across `Hide` cover preview, `Vault / Open` container preview (making `Opt-5` Discreet Viewer actually display JPEG images), `Analyze` cover + JPEG stego evaluation preview, and `build_ram_preview` inside the zero-disk `Keepsake Drawer` (for `.jpg`/`.jpeg` vault entries in RAM, including explicit zeroize cleanup of temporary decoded pixel buffers where practical).
    - Also decode `eval` Baseline JPEG `stego_bytes` in [`worker.rs`](../../apps/ribbon-ui/src/worker.rs) so `Analyze` renders both `Original Cover` and `Generated Stego` for Baseline JPEG covers (keeping Diff Heatmap PNG-specific or labeled DCT-domain).
  - Add unit tests in [`state.rs`](../../apps/ribbon-ui/src/state.rs) covering in-memory JPEG preview loading + `Keepsake Drawer` JPEG detection.

---

## 5. Workstream 4 — Slint Layout, Focus, Icons, Motion & Discreet Mode Polish (`apps/ribbon-ui/ui/`)

### `A2.1-10` — Fix Inner `ScrollView` Clipping & Placeholder Text Centering
- **Plan:**
  - Add `clip: true;` to bounded list/preview container `Rectangle`s and explicit `width: parent.width; height: parent.height;` to inner `ScrollView`s in [`hide.slint`](../../apps/ribbon-ui/ui/views/hide.slint#L129-L187) (Pack Queue) and [`extract.slint`](../../apps/ribbon-ui/ui/views/extract.slint#L253-L314) (Vault File Manager list & Keepsake Drawer text scroller).
  - Add `width: parent.width; height: parent.height;` on centered placeholder `Text` elements inside preview boxes in [`hide.slint`](../../apps/ribbon-ui/ui/views/hide.slint#L77-L83), [`extract.slint`](../../apps/ribbon-ui/ui/views/extract.slint#L140-L146), and [`analyze.slint`](../../apps/ribbon-ui/ui/views/analyze.slint#L148-L154) & `#L205-211`.

### `A2.1-11` — Guarantee Startup `FocusScope` Focus (`Esc` / `Ctrl+L`)
- **Plan:**
  - Add `init => { key-scope.focus(); }` on `AppWindow` in [`app.slint`](../../apps/ribbon-ui/ui/app.slint) and re-focus `key-scope` on onboarding overlay open/close and tab switches (without stealing active `LineEdit` input when typing) so pressing `Esc` dismisses the startup guide immediately on launch and `Ctrl+L` reliably triggers `lock-and-wipe-vault()`.

### `A2.1-12` — Real `FlowerMark` Busy Pulse & `reduced-motion` Support
- **Plan:**
  - Add `in-out property <bool> reduced-motion: false;` to `RibbonTheme` ([`theme.slint`](../../apps/ribbon-ui/ui/theme.slint)), persist it in `PortableSettings` ([`portable.rs`](../../apps/ribbon-ui/src/portable.rs)), and expose a `"Reduce Motion & Animations"` switch in [`settings.slint`](../../apps/ribbon-ui/ui/views/settings.slint).
  - Drive a genuine alternating breathing phase in `Main` (`app_pulse_phase` toggled cleanly on a lightweight Slint `Timer` or `500ms` state while `busy && !reduced_motion`) or Slint property binding so `FlowerMark` actually pulses smoothly rather than fading once and freezing ([`flower_mark.slint`](../../apps/ribbon-ui/ui/components/flower_mark.slint)).
  - Gate `animate` durations (`RibbonTheme.reduced-motion ? 0ms : ...`) and skip `vault_shake_x` horizontal card shake in [`worker.rs`](../../apps/ribbon-ui/src/worker.rs) when `reduced_motion` is enabled.

### `A2.1-13` — Complete Neutral Chrome Under `Opt-5` Discreet Viewer Mode
- **Plan:** Update [`app.slint`](../../apps/ribbon-ui/ui/app.slint) so when `RibbonTheme.discreet-mode` is active:
  - Sidebar labels render as `"Export"`, `"Viewer"`, `"Inspect"`, `"Preferences"`, and `"Info"` instead of `"Hide"` / `"Vault / Open"` / `"Analyze"`.
  - Sidebar version subtitle reads `"v0.1.0-alpha.2.1 • Viewer"` (no stego cues) and busy text reads `"Working..."` instead of `"Processing (Argon2id / STC)..."`.

### `A2.1-14` — Clean UI Copy & Wire Startup Checkbox Inside Onboarding Modal
- **Plan:**
  - Strip all literal Markdown backticks and internal plan identifiers (`Opt-4`, `` `0` ``, `` `Green / Yellow / Red` ``, `` `--features experimental-cascade` ``) from [`settings.slint`](../../apps/ribbon-ui/ui/views/settings.slint) and [`onboarding.slint`](../../apps/ribbon-ui/ui/views/onboarding.slint), using natural punctuation instead.
  - Wire an actual `CheckBox { text: "Show walkthrough on normal launch"; checked <=> root.show-on-startup; }` inside [`onboarding.slint`](../../apps/ribbon-ui/ui/views/onboarding.slint)'s footer so users can uncheck startup tutorial right from the overlay (synced with `AppWindow.show-onboarding-on-startup`), and remove the unused `toggle-startup(bool)` dead callback.

### `A2.1-15` — Fix `RibbonIcon` `"lock"` Keyhole Fill Rule
- **Plan:** Add `fill-rule: evenodd;` on `RibbonIcon` in [`apps/ribbon-ui/ui/components/icons.slint`](../../apps/ribbon-ui/ui/components/icons.slint) and ensure the inner keyhole subpath winds cleanly so the keyhole cuts out transparently across all themes and icon tints.

---

## 6. Workstream 5 — Portable Distribution Completeness (`LICENSE` & Packaging)

### `A2.1-16` — Add Repository License Files & Bundle in Portable ZIP
- **Plan:**
  - Add standard `LICENSE-MIT` and `LICENSE-APACHE` files (or a unified dual-license `LICENSE` header referencing MIT / Apache-2.0, Copyright `PastelSalt`) at the repository root matching `Cargo.toml`'s `license = "MIT OR Apache-2.0"`.
  - Update [`scripts/package-portable.ps1`](../../scripts/package-portable.ps1) to copy `LICENSE*` into the staged folder, include them in `flower-ribbon-v0.1.0-alpha.2.1-win64-portable.zip`, and update `Cargo.toml` workspace version to `0.1.0-alpha.2.1`.

---

## 7. Candidate Target File Map (Alpha 2.1)

- `CREATED`: `LICENSE-MIT`, `LICENSE-APACHE` — Dual MIT / Apache-2.0 license files (`PastelSalt`).
- `MODIFIED`: `Cargo.toml`, `Cargo.lock` — Bump version to `0.1.0-alpha.2.1`; expose `zune-jpeg` dependency for `ribbon-ui` RAM JPEG decoding if not already re-exported.
- `MODIFIED`: `crates/ribbon-core/src/pipeline.rs` — `MAX_FILENAME_LEN` single-entry check, `sanitized_name`-first `--only` matching, public `write_bytes_atomic`.
- `MODIFIED`: `crates/ribbon-eval/src/report.rs` — `evaluate_png_roundtrip_with_stego` single-pass API.
- `MODIFIED`: `apps/ribbon-ui/{Cargo.toml,src/{portable,state,worker,main}.rs}` — Add/Remove unlocked vault entries, `ram_preview_image` wipe, live idle-timer re-arm + post-KDF reset, JPEG RAM/disk preview support, single-pass eval heatmap, atomic repack, format-locked save dialogs, pre-wipe validation, `reduced-motion`.
- `MODIFIED`: `apps/ribbon-ui/ui/{app,theme}.slint`, `components/{flower_mark,icons,widgets}.slint`, `views/{analyze,extract,hide,onboarding,settings}.slint` — Add/Remove vault buttons, inner `ScrollView` + placeholder sizing/clipping, `key-scope` init focus, real busy pulse + reduced-motion gating, Discreet Mode neutral sidebar/busy labels, clean copy, wired onboarding startup checkbox, `evenodd` lock icon.
- `MODIFIED`: `scripts/package-portable.ps1` — Stage `LICENSE*` in portable bundle.
- `MODIFIED`: `tests/vault_roundtrip.rs`, `apps/ribbon-ui/src/state.rs` (tests) — Regression tests for 200B single-file vault fallback, `--only` duplicate-collision strictness, single-pass `evaluate_png_roundtrip_with_stego`, JPEG preview decoding, and vault entry add/remove collision handling.
- `MODIFIED`: `docs/plans/{alpha-2.1-hardening,README}.md`, `CODEMAP.md`, `README.md`, `LOG.md`.

---

## 8. Verification & Exit Criteria (When Approved & Implemented)

- [x] `cargo clippy --workspace --all-targets -- -D warnings` passes with `0` warnings (default & `--features experimental-cascade`).
- [x] `cargo test --workspace` and `cargo test --workspace --features experimental-cascade` pass with `0` failures, including new regression tests for `A2.1-01` (200B single-file fallback), `A2.1-02` (`--only` collision strictness), `A2.1-04` (single-pass eval consistency), and `A2.1-09` (in-RAM JPEG preview decoding).
- [x] Release CLI black-box E2E passes cleanly across multi-file PNG/JPEG vaults, `--only` collision extraction, `--keep-timestamps`, and uniform wrong-password vs. clean-image error behavior.
- [x] `.\scripts\package-portable.ps1` builds `dist/flower-ribbon-v0.1.0-alpha.2.2-win64-portable.zip` containing `ribbon-ui.exe`, `ribbon-cli.exe`, `README.md`, `README-PORTABLE.txt`, and `LICENSE*` with `SHA256SUMS.txt` and zero VC++ CRT dependencies verified via `dumpbin /dependents`.
- [ ] Live `ribbon-ui.exe` desktop launch & interactive verification checklist reviewed *(compiled, packaged, and unit-tested cleanly; pending manual interactive desktop launch by user)*: `Esc` dismisses onboarding immediately on startup, `Ctrl+L` locks & wipes `ram_preview_image`, JPEG covers & JPEG Keepsake previews render, Add/Remove + Fresh Cover repack produces a valid extractable stego container, `Analyze` displays matching heatmap for PNG & preview for JPEG, `reduced-motion` stops pulse/shake, and `Opt-5` Discreet Mode neutralizes sidebar/busy chrome.
