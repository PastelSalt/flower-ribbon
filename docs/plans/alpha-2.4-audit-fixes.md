# Alpha 2.4 E2E Audit Fixes, Security Hygiene & `840px` Layout Plan (`v0.1.0-alpha.2.4`)

- **Plan Version:** `v1`
- **Target Release:** `v0.1.0-alpha.2.4`
- **Type:** Security Hygiene, Responsive Layout, Discreet Mode & `O(1)` HILL Refinement (100% binary-format compatible with Alpha 1 / Alpha 2)
- **Author / Maintainer:** `PastelSalt`
- **Status:** `Completed` (All Verification & Exit Gates Passed)
- **Baseline:** [`alpha-2.3-onboarding-fix.md`](./alpha-2.3-onboarding-fix.md) (`v0.1.0-alpha.2.3` committed at `d2f98f6`)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md), [`docs/RESEARCH.md`](../RESEARCH.md), [`docs/architecture.md`](../architecture.md), [`docs/threat-model.md`](../threat-model.md)

---

## 1. Goal & Scope

The full end-to-end re-audit of **Alpha 2.3 (`d2f98f6`)** confirmed core cryptography, `RibbonVault` round-trips, negative clean-image/bit-flip handling, and static-CRT packaging remain solid, while surfacing **7 concrete gaps (`A2.4-01`–`A2.4-07`)** across GUI security hygiene, `Opt-5` Discreet Mode isolation, `840px` responsive widths, and `P-3` HILL algorithmic complexity. Alpha 2.4 resolves all 7 findings plus release version sync (`A2.4-08`).

---

## 2. Remediations (`A2.4-01`–`A2.4-08`)

### `A2.4-01` — Wipe Vault Quick Note Drafts on Lock (`Ctrl+L` / Idle / Minimize)
- **Finding:** `vault-note-open` and `vault-note-body` in [`extract.slint`](../../apps/ribbon-ui/ui/views/extract.slint) were view-local properties invisible to `lock_and_wipe_vault_state()` in [`main.rs`](../../apps/ribbon-ui/src/main.rs).
- **Fix:** Promote `hide-note-*` and `vault-note-*` properties onto `AppWindow` in [`app.slint`](../../apps/ribbon-ui/ui/app.slint), bind two-way into `HideView` / `ExtractView`, and explicitly clear `vault_note_open`, `vault_note_title`, and `vault_note_body` inside `lock_and_wipe_vault_state()`.

### `A2.4-02` — Enforce Strict `Opt-5` Discreet Mode Gating Across Workers, Onboarding & About
- **Finding:** `spawn_hide_job`, `spawn_unlock_vault_job`, and `spawn_repack_vault_job` formatted Cozy/Playful `"ribbon"` and `"keepsake"` messages even when `discreet-mode` was enabled, and `"Try Demo"` / `"Try Demo Keepsake"` remained visible inside Onboarding & About without `busy` disabling.
- **Fix:** Pass `discreet_mode: bool` to background workers so Discreet Mode always overrides `simple_mode` and `playful_copy` with neutral status/error wording; hide `"Try Demo"` / `"Try Demo Keepsake"` under `RibbonTheme.discreet-mode` and gate `enabled: !root.busy`.

### `A2.4-03` — Resolve Horizontal Overflow at `min-width: 840px` (`hide.slint`, `settings.slint`, `about.slint`)
- **Finding:** Multi-button rows in `HideView` Card 2 (`Add Files...` + `Write Note...` + `Clear`), `SettingsView` (`Cozy / Simple Mode` + `Playful Keepsake Messages`), and `AboutView` (`About Flower Ribbon` + two header buttons) exceeded inner widths at `840px`.
- **Fix:** Wrap or separate conflicting rows so every control fits comfortably inside `840px` minimum width without clipping or horizontal overflow.

### `A2.4-04` — Hide PNG Quality Preset Pills on Baseline JPEG Covers
- **Finding:** `QualityPill` buttons (`Quick Wrap` / `Balanced` / `Extra Sneaky`) remained active even after choosing a JPEG cover, though JPEG encoding ignores `png_mode` and always uses `UERD + Wet-Paper STC h=7`.
- **Fix:** Track `hide-cover-is-jpeg: bool` on cover selection and swap the 3 PNG preset pills for a clear single-line Baseline JPEG adaptive-DCT pill when a JPEG cover is loaded.

### `A2.4-05` — Fix Explorer Reveal Quoting & Cross-Tab Error Routing
- **Finding:** `on_reveal_in_explorer` separated `/select,` from the file path and always wrote spawn failures to `hide_status_*` even when triggered from `ExtractView`.
- **Fix:** Use Win32 `CommandExt::raw_arg(format!("/select,\"{}\"", p.display()))` and route errors based on `app.get_active_tab() == 1`.

### `A2.4-06` — True `O(1)` Sliding-Window `f32` Blur in [`hill.rs`](../../crates/ribbon-core/src/carrier/hill.rs)
- **Finding:** `separable_box_blur_into` ran `O(2r+1)` inner loops over 4 `Vec<f64>` buffers per RGB channel before converting to `f32`.
- **Fix:** Store per-channel frame buffers in `f32` (2× lower HILL RAM) and use `O(1)` sliding-window sums with periodic exact recomputation every 64 steps (`col_sum` in vertical pass), verified against a naive `O(r^2)` reference across mixed flat (`1e10`) + textured regions.

### `A2.4-07` — Quick Note Whitespace & Sanitized Filename Consistency
- **Finding:** Whitespace-only Quick Note bodies triggered an error yet still closed/cleared the composer in Slint, and `on_add_hide_note` displayed unsanitized note titles until pack time.
- **Fix:** Run `sanitize_filename` in `on_add_hide_note` and `on_add_vault_note`, and only clear/close the composer from Rust when the submission is valid and non-empty.

### `A2.4-08` — Version & Portable Bundle Sync (`v0.1.0-alpha.2.4`)
- Bump version strings to `0.1.0-alpha.2.4` across `Cargo.toml`, `scripts/package-portable.ps1`, `app.slint`, `about.slint`, `onboarding.slint`, `README.md`, `CODEMAP.md`, `docs/plans/README.md`, and `LOG.md`.

---

## 3. Target Files
- `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `scripts/package-portable.ps1`
- `MODIFIED`: `crates/ribbon-core/src/carrier/hill.rs`
- `MODIFIED`: `apps/ribbon-ui/src/{worker,main}.rs`
- `MODIFIED`: `apps/ribbon-ui/ui/{app.slint,views/{about,extract,hide,onboarding,settings}.slint}`
- `CREATED`: `docs/plans/alpha-2.4-audit-fixes.md`
- `MODIFIED`: `docs/plans/README.md`, `CODEMAP.md`, `README.md`, `LOG.md`

---

## 4. Verification & Exit Criteria
- [x] `cargo clippy --workspace --all-targets -- -D warnings` passes (`0` warnings, default + `--features experimental-cascade`).
- [x] `cargo test --workspace` and `cargo test --workspace --features experimental-cascade` pass with `0` failures, including `hill_o1_sliding_blur_matches_naive_reference_across_flat_and_textured_zones`.
- [x] Release `ribbon-cli.exe eval` confirms fast `png-v2` / `png-v3` round-trip PSNR/SSIM parity on `samples/sample-1.png`.
- [x] `.\scripts\package-portable.ps1` produces `dist/flower-ribbon-v0.1.0-alpha.2.4-win64-portable.zip` + matching `SHA256SUMS.txt` with zero VC++ redistributables (`dumpbin /dependents`).
- [x] Live `ribbon-ui.exe` isolated smoke tests (normal launch + `Opt-1` JPEG launch) run cleanly and leave zero disk files behind.
