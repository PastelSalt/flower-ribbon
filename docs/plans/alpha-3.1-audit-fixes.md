# Alpha 3.1 — E2E Audit Remediation Plan

- **Plan Version:** `v1`
- **Target Version:** `v0.1.0-alpha.3.1`
- **Created:** `2026-12-15`
- **Maintainer:** `PastelSalt`
- **Status:** `Completed — Alpha 3.1 (v0.1.0-alpha.3.1)`
- **Baseline:** Alpha 3 (`a7772c0`)

## Scope & Remediation Items

| ID | Severity | Component | Finding & Remediation |
| --- | --- | --- | --- |
| `A3.1-01` | High | `apps/ribbon-ui/src/state.rs` | `compute_dual_hide_budget_cached` used `eligible_units` (pixels) instead of `eligible_bits` (RGB channels) and legacy `512`/`112` constants, undercounting capacity by ~3× and omitting `MANIFEST_CIPHERTEXT_LEN` (`272` B) from combined density. Fix using `cap.eligible_bits`, `BOOTSTRAP_LEN * 8`, `MANIFEST_CIPHERTEXT_LEN`, and add a regression unit test. |
| `A3.1-02` | High | `apps/ribbon-ui/src/main.rs` | Toggling Dual-Vault OFF, switching to a JPEG cover, enabling Discreet Viewer Mode, or running single-vault Hide left stale `hide_hidden_password`, `hide_hidden_note_body`, or `hidden_pack_queue` in state. Add `clear_hidden_dual_state` and invoke it across all transitions; also wrap generated passphrases in `Zeroizing<String>` and avoid duplicate A/B generations. |
| `A3.1-03` | Medium | `crates/ribbon-core/src/format/dual.rs` | `hide_dual_png_in_memory` serialized and Zstd-compressed each vault twice (`prepare_vault` + `seal_prepared_vault`). Store `compressed: Zeroizing<Vec<u8>>` in `PreparedVault` so each vault is serialized and compressed once. |
| `A3.1-04` | Medium | `apps/ribbon-ui/{src/{portable,main}.rs,ui/views/hide.slint}` | Add distinct muted visual styling on disabled `QualityPill` (`Quick Wrap` under Dual-Ribbon), auto-bump `png_mode = 1` inside `on_refresh_hide_budget` when Dual-Ribbon is active and Settings sets `png_mode == 0`, and clamp deserialized `PortableSettings` values on load (`clamped()`). |
| `A3.1-05` | Medium | `apps/ribbon-ui/ui/{theme.slint,components/widgets.slint,views/hide.slint}` | Neutralize `RibbonTheme.meter-track` under `discreet-mode` (`#e4e7ee` instead of pastel pink) and replace remaining stego labels (`Secret Vault Queue`, `Encryption Passphrase`, `Stealth Budget & Bloom Gauge`, `Hide Payload`) in Discreet Mode with neutral image-viewer wording. |
| `A3.1-06` | Low | `crates/ribbon-core/src/carrier/stc.rs` | Report finite dry-slot count (`costs.iter().filter(|c| c.is_finite()).count()`) instead of raw slice length `n` in `InsufficientCapacity` errors when wet masks exhaust all states (`h=7` and `h=10`). |
| `A3.1-07` | Low | `apps/ribbon-ui/ui/views/extract.slint` | Add `content-width: self.visible-width;` to the inner `ScrollView` inside `In-RAM Keepsake Preview` so wide text wraps instead of scrolling horizontally. |
| `A3.1-08` | Low | `apps/ribbon-cli/src/commands.rs` | Add `--decoy-payload-dir` and `--hidden-payload-dir` to `hide-dual` sharing `collect_payload_paths` with `hide`. |
| `A3.1-09` | Chore | Workspace & Docs | Bump version strings to `0.1.0-alpha.3.1`, run full verification (`clippy`, `test --workspace`, `--features experimental-cascade`, `package-portable.ps1`, `dumpbin`, black-box CLI, live `PrintWindow` re-check), sync docs, and commit on `main`. |

## Verification Gate
1. `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`).
2. `cargo test --workspace` & `cargo test --workspace --features experimental-cascade` (all new `state`, `portable`, and `dual_vault` tests passing).
3. `.\scripts\package-portable.ps1` + `dumpbin /dependents` (`0` CRT DLL leaks).
4. Black-box `ribbon-cli.exe`: `hide-dual --decoy-payload-dir ... --hidden-payload-dir ...` and pure-black PNG `png-v4` error output showing dry slots `0`.
5. Live `EnumWindows` + `PrintWindow` re-capture of Dual-Vault pills, Discreet Mode neutral surfaces/labels, and In-RAM Keepsake Preview (`read_file` verified).
