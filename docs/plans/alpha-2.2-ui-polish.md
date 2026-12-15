# Alpha 2.2 UI Layout, Focus & Release Completion Plan (`v0.1.0-alpha.2.2`)

- **Plan Version:** `v1` (Remediation & Release Completion Baseline from Alpha 2.1 E2E Re-Audit)
- **Target Release:** `v0.1.0-alpha.2.2` (UI Polish, Interaction Hardening & Final Release Packaging)
- **Type:** Focused UI Layout / Interaction Fix & Release Finalization Plan
- **Author / Maintainer:** `PastelSalt`
- **Status:** `Completed` (all UI layout/focus/extension fixes, regression tests, clippy, release ZIP & `dumpbin` checks verified; live manual GUI launch ready for user visual check)
- **Baseline:** [`alpha-2.1-hardening.md`](./alpha-2.1-hardening.md) (`Alpha 2.1` working tree; `v0.1.0-alpha.2` committed at `18c6987`)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md), [`docs/RESEARCH.md`](../RESEARCH.md), [`docs/architecture.md`](../architecture.md), [`docs/threat-model.md`](../threat-model.md)

---

## 1. Goal & Scope

The full end-to-end re-audit of the **Alpha 2.1** implementation confirmed that `ribbon-core`, `ribbon-eval`, `ribbon-cli`, single-pass `Analyze`, `zune-jpeg` RAM previews, `ram_preview_image` lock wipes, and live CLI black-box round-trips (`A2.1-01` and `A2.1-02`) are solid.

However, the re-audit uncovered **6 remaining UI layout/interaction edge cases** in `apps/ribbon-ui/` (`A2.2-01`–`A2.2-06`), alongside the **deferred regression tests, portable ZIP rebuild, and release documentation completion** (`A2.2-07`) left pending from the code-only Alpha 2.1 pass.

- **In Scope:**
  1. **`A2.2-01`:** Eliminate horizontal clipping in the unlocked Vault File Manager header (`extract.slint`).
  2. **`A2.2-02`:** Reflow Settings Appearance toggles into a 2×2 grid so `min-width: 840px` never clips (`settings.slint`).
  3. **`A2.2-03`:** Restore `key-scope` focus immediately after vault unlock and tab switches so `Ctrl+L` never misses (`worker.rs`, `app.slint`).
  4. **`A2.2-04`:** Prevent out-of-order Hide cover/output selection from saving PNG bytes as `.jpg` or JPEG bytes as `.png` (`main.rs`).
  5. **`A2.2-05`:** Fix `Midnight Petal (Dark)` label contrast on the onboarding `"Show on startup"` checkbox (`onboarding.slint`).
  6. **`A2.2-06`:** Center & size Vault row `Preview` / `×` buttons cleanly inside `40px` rows and sync `v0.1.0-alpha.2.2` UI/packager version text (`extract.slint`, `onboarding.slint`, `about.slint`, `app.slint`, `Cargo.toml`, `package-portable.ps1`).
  7. **`A2.2-07`:** Author missing Alpha 2.1/2.2 regression tests (`tests/vault_roundtrip.rs`, `crates/ribbon-eval/src/report.rs`, `apps/ribbon-ui/src/state.rs`), run full `clippy` + `cargo test` (default & `--features experimental-cascade`), rebuild the signed/hashed portable Windows `.zip` (`+crt-static` + `dumpbin` audit), and sync all repository docs (`README.md`, `CODEMAP.md`, `LOG.md`, plan statuses).
- **Non-Goals (Deferred to Alpha 3):**
  - Dual-password Decoy Vault (`Opt-6`), PNG `v4` ternary `±1` STC, OS live-window drop (`UX-2`), and Word-Ribbon passphrase generator (`UX-8`) remain in [`alpha-3-decoy-vault.md`](./alpha-3-decoy-vault.md).

---

## 2. Workstream Details (`A2.2-01`–`A2.2-07`)

### `A2.2-01` — Fix Vault File Manager Header Horizontal Overflow
- **Problem:** In [`apps/ribbon-ui/ui/views/extract.slint`](../../apps/ribbon-ui/ui/views/extract.slint#L223-L280), `vault-summary-text` (with no `horizontal-stretch: 1` or `overflow: elide`) shares one `HorizontalLayout` with `Modified in RAM` + `Add Files...` + `Select All` + `Clear Checks`, overflowing standard card widths (`542px` at `840px` window width and even clipping around `1020px`).
- **Plan:** Split the Vault File Manager header into two stacked rows inside `VerticalLayout`:
  - **Row 1 (`HorizontalLayout`):** `unlock` icon + `vault-summary-text` (`horizontal-stretch: 1; overflow: elide;`) + optional `Modified in RAM` pill.
  - **Row 2 (`HorizontalLayout`, `alignment: end` or `space-between`):** `Add Files...`, `Select All`, and `Clear Checks` action buttons so every control stays visible with breathing room down to `min-width: 840px`.

### `A2.2-02` — Reflow Settings Appearance `Switch` Row for `840px` Minimum Width
- **Problem:** [`apps/ribbon-ui/ui/views/settings.slint`](../../apps/ribbon-ui/ui/views/settings.slint#L213-L235) lays out 4 switches (`Subtle Pattern`, `Frosted Card Blur`, `Reduce Motion`, `Discreet Viewer Mode`) in a single `HorizontalLayout { spacing: 24px; }`, exceeding the card interior width when resized to `840px`.
- **Plan:** Replace that single row with a `VerticalLayout { spacing: 10px; }` containing two balanced `HorizontalLayout` rows (`Subtle Pattern` + `Frosted Card Blur` on row 1; `Reduce Motion` + `Discreet Viewer Mode` on row 2).

### `A2.2-03` — Preserve `Ctrl+L` Shortcut Focus After Unlock & Tab Switch
- **Problem:** Typing in the locked passphrase `LineEdit` inside `extract.slint` moves focus away from `key-scope`; when `vault_unlocked` becomes `true`, `locked-card` unmounts without calling `focus-shortcuts()`, causing `Ctrl+L` to miss until the user clicks outside.
- **Plan:**
  - Invoke `app.invoke_focus_shortcuts()` at the end of `spawn_unlock_vault_job`'s `Ok(extracted)` UI-thread update in [`apps/ribbon-ui/src/worker.rs`](../../apps/ribbon-ui/src/worker.rs).
  - Also call `root.focus-shortcuts()` in [`apps/ribbon-ui/ui/app.slint`](../../apps/ribbon-ui/ui/app.slint) when switching sidebar tabs (especially returning to `Vault / Open` while unlocked) and inside `lock-and-wipe-vault`.

### `A2.2-04` — Re-Enforce Output Extension on Out-of-Order Hide Selection
- **Problem:** In [`apps/ribbon-ui/src/main.rs`](../../apps/ribbon-ui/src/main.rs), if a user selects `Choose Output Path` (`stego.png`) *before* picking a JPEG cover (`sample-1.jpg`), `hide_output_path` retains `.png`, causing JPEG stego bytes to be written to a `.png` path.
- **Plan:**
  - Inside `on_pick_hide_cover`, if `app.get_hide_output_path()` is already non-empty, normalize its extension via `enforce_extension(PathBuf::from(out), cap.carrier_type == CarrierTypeId::Jpeg)` and update `hide_output_path` immediately.
  - Inside `on_run_hide`, double-check extension consistency (or normalize cleanly using `is_jpeg_carrier(&cover)`) prior to invoking `spawn_hide_job`.

### `A2.2-05` — Fix Onboarding `"Show on startup"` CheckBox Dark-Mode Contrast
- **Problem:** [`apps/ribbon-ui/ui/views/onboarding.slint`](../../apps/ribbon-ui/ui/views/onboarding.slint#L140-L143) uses `CheckBox { text: "Show on startup"; }`. On Windows in Light OS mode while `Midnight Petal (Dark)` is active in-app, `std-widgets::CheckBox` renders dark OS label text against the `#2b2234` modal surface.
- **Plan:** Replace with a bare `CheckBox { checked <=> root.show-on-startup; }` inside a `HorizontalLayout { spacing: 6px; }` paired with an explicitly styled `Text { text: "Show on startup"; font-size: 12px; color: RibbonTheme.text-primary; vertical-alignment: center; }` (also clickable via `TouchArea` if desired).

### `A2.2-06` — Vault Row Action Sizing & Version Text Consistency
- **Problem:** Inside `height: 40px` Vault Manager rows ([`extract.slint`](../../apps/ribbon-ui/ui/views/extract.slint#L296-L350)), `RibbonButton` defaults to `height: 36px` (`RibbonTheme` card/button token), sitting slightly tight vertically against the top edge, and [`onboarding.slint`](../../apps/ribbon-ui/ui/views/onboarding.slint#L44) / fallback text in [`about.slint`](../../apps/ribbon-ui/ui/views/about.slint#L7) still read `Alpha 2` / `v0.1.0-alpha.2`.
- **Plan:**
  - Expose an optional `in property <length> btn-height: 36px;` (or set `height: 30px; y: (parent.height - self.height) / 2;`) on `RibbonButton` / row buttons (`Preview`, `×`) in `extract.slint` so row controls align symmetrically inside `40px` rows.
  - Bump workspace version to `0.1.0-alpha.2.2` in [`Cargo.toml`](../../Cargo.toml), fallback `$Version` in [`scripts/package-portable.ps1`](../../scripts/package-portable.ps1), sidebar default string in [`app.slint`](../../apps/ribbon-ui/ui/app.slint), onboarding subtitle (`"Alpha 2.2 Portable Guide • PastelSalt"`), and [`about.slint`](../../apps/ribbon-ui/ui/views/about.slint) fallback default.

### `A2.2-07` — Alpha 2.1 + 2.2 Regression Tests, Portable Packaging & Docs Finalization
- **Plan:**
  - Add automated regression tests that were skipped during the code-only Alpha 2.1 pass:
    - [`tests/vault_roundtrip.rs`](../../tests/vault_roundtrip.rs): Assert single-file `200`-byte UTF-8 filename packs cleanly as `PayloadKind::VaultBundle` and extracts intact (`A2.1-01`); assert `--only notes.txt` on duplicate basenames (`notes.txt` vs `notes (2).txt`) extracts *strictly* the exact matched entry (`A2.1-02`).
    - [`crates/ribbon-eval/src/report.rs`](../../crates/ribbon-eval/src/report.rs): Unit test verifying `evaluate_png_roundtrip_with_stego` and `evaluate_jpeg_roundtrip_with_stego` produce valid compliant stego bytes matching their reported metrics (`A2.1-04`).
    - [`apps/ribbon-ui/src/state.rs`](../../apps/ribbon-ui/src/state.rs): Unit test constructing an in-RAM Baseline JPEG sample and verifying `load_image_preview_from_bytes` + `build_ram_preview` decode JPEG thumbnails without disk I/O (`A2.1-09`), plus `RibbonVault::normalize_names` after simulated entry addition/removal (`A2.1-05`).
  - Verification & Packaging Gate:
    - `cargo clippy --workspace --all-targets -- -D warnings` (default + `--features experimental-cascade`).
    - `cargo test --workspace` and `cargo test --workspace --features experimental-cascade`.
    - `.\scripts\package-portable.ps1` producing `dist/flower-ribbon-v0.1.0-alpha.2.2-win64-portable.zip` (with `LICENSE-MIT` & `LICENSE-APACHE`), `dist/SHA256SUMS.txt`, and `dumpbin /dependents` zero external VC++ CRT check.
  - Finalize documentation statuses across `docs/plans/alpha-2.1-hardening.md`, `docs/plans/alpha-2.2-ui-polish.md`, `docs/plans/README.md`, `CODEMAP.md`, `README.md`, and `LOG.md` (contributor strictly `PastelSalt`).

---

## 3. Candidate Target File Map (Alpha 2.2)

- `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `scripts/package-portable.ps1` — Bump version to `0.1.0-alpha.2.2`.
- `MODIFIED`: `apps/ribbon-ui/ui/components/widgets.slint` — Optional `btn-height` property on `RibbonButton`.
- `MODIFIED`: `apps/ribbon-ui/ui/views/{extract,settings,onboarding,about}.slint`, `apps/ribbon-ui/ui/app.slint` — Two-row Vault header (`A2.2-01`), 2×2 Settings toggle grid (`A2.2-02`), tab/lock shortcut focus (`A2.2-03`), dark-safe onboarding `CheckBox` label (`A2.2-05`), `30px` centered row buttons & `alpha.2.2` strings (`A2.2-06`).
- `MODIFIED`: `apps/ribbon-ui/src/{worker,main}.rs` — Post-unlock `invoke_focus_shortcuts()` (`A2.2-03`) and cover-pick output extension sync (`A2.2-04`).
- `MODIFIED`: `tests/vault_roundtrip.rs`, `crates/ribbon-eval/src/report.rs`, `apps/ribbon-ui/src/state.rs` — Regression tests (`A2.2-07`).
- `MODIFIED`: `docs/plans/{alpha-2.1-hardening,alpha-2.2-ui-polish,README}.md`, `CODEMAP.md`, `README.md`, `LOG.md`.

---

## 4. Verification & Exit Criteria (When Approved & Implemented)

- [x] `cargo clippy --workspace --all-targets -- -D warnings` passes (`0` warnings, default + `--features experimental-cascade`).
- [x] `cargo test --workspace` and `cargo test --workspace --features experimental-cascade` pass with `0` failures, including new automated tests for `A2.1-01`, `A2.1-02`, `A2.1-04`, `A2.1-05`, and `A2.1-09`.
- [x] `.\scripts\package-portable.ps1` produces `dist/flower-ribbon-v0.1.0-alpha.2.2-win64-portable.zip` (with `ribbon-ui.exe`, `ribbon-cli.exe`, `README.md`, `README-PORTABLE.txt`, `LICENSE-MIT`, `LICENSE-APACHE`) + `SHA256SUMS.txt` and `dumpbin /dependents` confirms zero VC++ redistributable DLL imports.
- [x] Release CLI black-box E2E checks pass on PNG/JPEG multi-file vaults, `200B` filename fallback, `--only` collision extraction, and clean-image uniform error behavior.
- [ ] Live interactive GUI verification checklist ready for user visual launch (`840px` narrow layout without clipping in Vault Manager or Settings, `Midnight Petal` checkbox legibility, `Ctrl+L` lock right after unlock, out-of-order Hide extension normalization, and `30px` centered Vault row buttons).
