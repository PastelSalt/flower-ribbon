# Changelog

All notable milestones of **Flower Ribbon** (`PastelSalt`) are documented below. Full per-commit audit logs and SHA-256 verification records live in [`LOG.md`](./LOG.md).

---

> **Status: maintenance mode.** No active feature development after `v1.2.0`; only security fixes, bug fixes and compatibility updates.

## `v1.2.0`
- **Version 1.2.0.** The crate, app and package version are now 1.2.0. Website links: <https://flower-ribbon.vercel.app/> (the app) and <https://moekoworks.vercel.app/> (Moeko Works), shown on the About page and opened in the normal browser through an allowlisted `open_url` command.
- **About > Technical details:** 14 collapsible sections that explain the whole pipeline (keys, encryption, the three regions, scattering, the four PNG quality levels, JPEG, compression, multi-file container, capacity and Overflow, runtime protections, Photo lab metrics, compatibility, limits, libraries).
- **Help, Looks and Home:** Help button on every page; six themes (including follow-system), seven accents, seven patterns, text size, spacing, corners, font, high contrast; experimental Home page with the look chooser.
- **New desktop app:** the Slint `ribbon-ui` is replaced by `ribbon-app`, a Tauri 2 app with a web-style interface (Hide and Open wizards, Photo lab, Settings, About, Tea Party / Midnight Tea / Discreet themes, drag and drop, bundled Fraunces and Plus Jakarta Sans fonts). The engine, CLI and file format (`FORMAT_VERSION = 1`) are unchanged; v1.0.0 files still open. The executable is now `Flower Ribbon.exe` and needs the WebView2 runtime. Settings stay in the optional `ribbon-settings.json` next to the exe, and the app still writes no Registry or AppData entries.
- New app icon (flower with a keyhole and ribbon streamers).

## `v1.0.0` — Stable Release
- First stable release (`FORMAT_VERSION = 1`, `RibbonVault` v1), promoting the audited `v1.0.0-rc.1` baseline to GA with zero-install portable Windows `x86_64` binaries (`+crt-static`, `ribbon-ui.exe` + `ribbon-cli.exe`), `PNG v1–v4`, Baseline JPEG (`UERD + Wet-Paper STC`), opt-in `Dual-Ribbon`, unlimited `AppendedTail = 0x20` overflow mode, and 5-tab `Discreet Viewer Mode`.

## `v1.0.0-rc.1` (Pre-1.0 Release Candidate 1 — Feature Freeze)
- **Discreet & Overflow Polish (`A3.3-01`–`A3.3-10`):**
  - Fixed `Discreet Viewer Mode` so active pack queue summaries and custom note titles are preserved cleanly (`main.rs`), and neutralized Discreet budget tiers, cover summaries, Quality Pills, placeholders, and all 5 tabs (`hide`, `extract`, `analyze`, `about`, `onboarding`).
  - Tolerates UTF-8 BOM (`\u{feff}`) in portable `ribbon-settings.json` edited by Windows Notepad / PowerShell (`portable.rs`).
  - Added streaming PNG `IEND` / JPEG `EOI` prefix reading (`read_image_prefix_for_preview`) so opening 100+ MiB overflow containers in UI is instant, plus immediate buffer drops (`pipeline.rs`) cutting transient RAM during overflow hides.
  - Shared `O(1)` 64 KiB mid-file Zstd entropy probing across both single-vault and Dual-Ribbon budgets (`state.rs`, `codec/mod.rs`), added `--allow-overflow` hint on capacity errors (`commands.rs`), and brought `docs/{architecture,threat-model,limitations}.md` + `CHANGELOG.md` to `v1.0` status.

## `v0.1.0-alpha.3.2` — Unlimited Encrypted Overflow ("Ribbon-Tail") & E2E Audit Polish
- Added opt-in **Overflow Mode (`EmbeddingMode::AppendedTail = 0x20`)** storing Region 1+2 in pixels/DCT and appending AEAD ciphertext cleanly after PNG `IEND` or JPEG `EOI` with zero plaintext headers, strict tail bounds, CLI `--allow-overflow` warning, GUI `tier == 5` amber callout banner, `max_decompressed_mb` raised to `4096` MiB, and inner `ScrollView` `content-width` + `LOG.md` link fixes.

## `v0.1.0-alpha.3.1` — Alpha 3 E2E Audit Remediation
- Fixed Dual-Ribbon RGB channel budget math, hidden-state cleanup across UI transitions, single-pass `PreparedVault` compression, disabled `QualityPill` styling, clamped portable settings, dry-slot STC capacity errors, RAM preview wrapping, and `--decoy-payload-dir` / `--hidden-payload-dir` CLI parity.

## `v0.1.0-alpha.3` — Live Visual Fixes, `PNG v4` Ternary STC & Opt-In `Dual-Ribbon`
- Resolved live Windows `PrintWindow` visual issues (`Palette.color-scheme` sync, `840×600` responsiveness, titlebar PNG emblem), promoted `PngV4TernaryStc` (`0x04`), added offline Word-Ribbon passphrase generator (`UX-8`), and shipped strictly opt-in `Dual-Ribbon` deniable decoy vaults.

## `v0.1.0-alpha.2` through `alpha.2.4` — Portable Desktop UI & Hardening
- Zero-install `+crt-static` portable Windows build, multi-file `RibbonVault` (`RVLT`), uniform clean-image passphrase prompt, theme/pattern customization, skippable onboarding, Demo Keepsake, inline RAM Quick Notes, `O(1)` `f32` HILL blur, linear-space STC (`h=7`/`h=10`), and Explorer reveal.

## `v0.1.0-alpha.1` (Phases 0–6 Prototype)
- Core Argon2id + BLAKE3 + XChaCha20-Poly1305 framing (`FORMAT_VERSION = 1`), PNG v1–v3 & Baseline JPEG `UERD + Wet-Paper STC`, adaptive Zstd bomb guards, `ribbon-eval` metrics, `ribbon-cli`, and feature-gated AEGIS-256 cascade.
