# Flower Ribbon — Phased Implementation Plans

- **Plan Version:** `v1` (Creation Baseline)
- **Last Updated:** `2026-12-14`
- **Status:** `Phases 0–6 Complete (Alpha 1 / v0.1.0-alpha.1 Early Prototype)`
- **Authoritative References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md), [`docs/RESEARCH.md`](../RESEARCH.md), [`INSTRUCTIONS.md`](../../INSTRUCTIONS.md)

## Versioning Convention

This directory contains modularized, per-phase execution plans. This initial creation set is **Version 1 (`v1`)** so every phase shares a single unambiguous baseline. Any future architectural or scope revisions must increment the `Plan Version` header in the affected plan file(s) and record the change in [`LOG.md`](../../LOG.md).

## Phase Index

| Phase | Plan Document | Milestone | Status | Prerequisites | Primary Deliverable |
| --- | --- | --- | --- | --- | --- |
| Phase 0 | [`phase-0-feasibility.md`](./phase-0-feasibility.md) | `v1.0 Core` | `Completed` | Rust `1.88+`, MSVC Build Tools | Cargo workspace skeleton, pinned `Cargo.toml`, `docs/{architecture,threat-model,limitations}.md` |
| Phase 1 | [`phase-1-core-engine.md`](./phase-1-core-engine.md) | `v1.0 Core` | `Completed` | Phase 0 | `ribbon-core` (`crypto`, `codec`, `format`, `error.rs`, Windows filename sanitizer) |
| Phase 2 | [`phase-2-png-v1-eval.md`](./phase-2-png-v1-eval.md) | `v1.0 Core` | `Completed` | Phase 1 | `carrier/png` (PNG v1 ±1 LSB + safe `oxipng`) + `ribbon-eval` (PSNR, SSIM, Chi-Square/RS) |
| Phase 3 | [`phase-3-cli-fault-suite.md`](./phase-3-cli-fault-suite.md) | `v1.0 Core` | `Completed` | Phase 2 | `apps/ribbon-cli` (`hide`, `extract`, `eval`, `inspect`) + `tests/` negative fault matrix |
| Phase 4 | [`phase-4-native-gui.md`](./phase-4-native-gui.md) | `v1.0 Core` | `Completed` | Phase 3 | `apps/ribbon-ui` in Slint `1.19` (5 views, Stealth Budget Meter, background threads) |
| Phase 5 | [`phase-5-jpeg-adaptive-png.md`](./phase-5-jpeg-adaptive-png.md) | `v1.1 Carrier Expansion` | `Completed` | Phase 4 | Shared `carrier/stc.rs`, PNG v2 (HILL + Binary STC $h=7$), `carrier/jpeg` (Baseline DCT + UERD + Wet-Paper STC) |
| Phase 6 | [`phase-6-experimental-backlog.md`](./phase-6-experimental-backlog.md) | `Experimental / Backlog` | `Completed` | Phase 5 | PNG v3 (`STC h=10` & ternary `±1`), `aegis` randomized cascade (`pure-rust`), quarantined `ascon-aead`, OpenZL/Dual-Ribbon R&D |

## Refinement Plans (Post-Alpha 1)

| Plan | Plan Document | Target Version | Status | Focus |
| --- | --- | --- | --- | --- |
| Alpha 2 Refinement | [`alpha-2-refinement.md`](./alpha-2-refinement.md) | `v0.1.0-alpha.2` (`v2`) | `Completed` | UI/UX focus (`Opt-1`–`Opt-5`, `UX-1`/`3`/`4`/`5`/`6`/`7`: skippable onboarding, `"Ribbon-Wrap"` unlock, themes/patterns, Bloom gauge, diff heatmap) + portable `.exe`, multi-file `RibbonVault`, clean-image trick |
| Alpha 2.1 Hardening | [`alpha-2.1-hardening.md`](./alpha-2.1-hardening.md) | `v0.1.0-alpha.2.1` (`v1`) | `Completed` | Full E2E audit remediation (`A2.1-01`–`A2.1-16`): unlocked vault Add/Remove, `ram_preview_image` wipe, JPEG previews everywhere, single-pass `Analyze`, focus/layout/`reduced-motion` fixes & `LICENSE` bundling |
| Alpha 2.2 UI Polish | [`alpha-2.2-ui-polish.md`](./alpha-2.2-ui-polish.md) | `v0.1.0-alpha.2.2` (`v1`) | `Completed` | UI layout overflow fixes (`840px` Settings/Vault), post-unlock `Ctrl+L` focus, out-of-order extension sync, dark-mode onboarding checkbox contrast, regression tests & portable `.zip` completion |
| Alpha 2.3 Onboarding, Perf & Cozy UX | [`alpha-2.3-onboarding-fix.md`](./alpha-2.3-onboarding-fix.md) | `v0.1.0-alpha.2.3` (`v3`) | `Completed` | Onboarding `"Show on startup"` width (`A2.3-01`), perf/RAM optimizations (`P-1`–`P-6`: async UI budget, `640px` thumbnails, `O(1)` HILL, bounded-RAM STC `h=10`, `u32` pools, parallel eval) & Cozy UX (`FUN-1`–`FUN-6`: Cozy/Pro modes, RAM Quick Note, quality pills, theme dice, Demo Keepsake, Explorer reveal) |
| Alpha 2.4 E2E Audit Fixes | [`alpha-2.4-audit-fixes.md`](./alpha-2.4-audit-fixes.md) | `v0.1.0-alpha.2.4` (`v1`) | `Completed` | Vault Quick Note draft lock-wipe (`A2.4-01`), strict Discreet Mode isolation (`A2.4-02`), `840px` overflow fixes (`A2.4-03`), JPEG pill hiding (`A2.4-04`), Explorer reveal quoting & routing (`A2.4-05`), true `O(1)` `f32` HILL blur (`A2.4-06`), and Quick Note sanitization/trimming (`A2.4-07`) |
| Alpha 3 | [`alpha-3-decoy-vault.md`](./alpha-3-decoy-vault.md) | `v0.1.0-alpha.3` (`v2`) | `Completed` | Live visual UI audit fixes (`VIS-1`–`VIS-8`: `Palette.color-scheme` dark-OS contrast, `ScrollView` `840px` clipping, `alignment: start`, `1020×710` CTA fold, titlebar icon, sash clearance, Discreet toggle refresh) + strictly optional Dual-Password Decoy Vault ("Dual-Ribbon"), PNG `v4` ternary `±1` STC, `UX-8` passphrase generator & verification |
| Alpha 3.1 Audit Fixes | [`alpha-3.1-audit-fixes.md`](./alpha-3.1-audit-fixes.md) | `v0.1.0-alpha.3.1` (`v1`) | `Completed` | Full E2E audit fixes (`A3.1-01`–`A3.1-09`): Dual-Ribbon RGB channel budget (`eligible_bits`), secret state wipe on transitions, single-pass `PreparedVault` compression, disabled `QualityPill` styling + `PortableSettings::clamped`, neutral Discreet Mode `#e4e7ee`/labels, dry-slot `stc` error count, `In-RAM Keepsake Preview` wrap, and `--*-payload-dir` CLI parity |
| Alpha 3.2 Overflow & Polish | [`alpha-3.2-overflow-and-polish.md`](./alpha-3.2-overflow-and-polish.md) | `v0.1.0-alpha.3.2` (`v1`) | `Completed` | Unlimited-size encrypted Overflow Mode (`EmbeddingMode::AppendedTail = 0x20`, PNG `IEND`/JPEG `EOI` isolation, >2 MiB Zstd probe fast-path, CLI `--allow-overflow` & UI `tier == 5` warning banner, Dual-Ribbon capacity guard, `max_decompressed_mb` `16..=4096`) + `A3.2-01`–`A3.2-03` (`ScrollView` `content-width`, Discreet idle strings, `LOG.md` relative links) |
| Alpha 3.3 / RC1 Pre-1.0 Freeze | [`alpha-3.3-overflow-audit-fixes.md`](./alpha-3.3-overflow-audit-fixes.md) | `v1.0.0-rc.1` (`v3`) | `Completed` | Single-pass 6-wave blueprint for final pre-`v1.0.0` freeze (`A3.3-01`–`A3.3-10`): Discreet active-queue & 5-tab parity (`StealthBudgetMeter` clean too), UTF-8 BOM settings load, shared `O(1)` 64 KiB Zstd probe, streaming `IEND`/`EOI` overflow preview, overflow buffer drop RAM cut, CLI hint, pre-1.0 doc sync (`architecture`/`threat-model`/`limitations`), & `CHANGELOG.md` |
| v1.1 Audit Fixes & Mami Theme | [`v1.1-audit-fixes-and-mami-theme.md`](./v1.1-audit-fixes-and-mami-theme.md) | `v1.1.0` (`v1`) | `Planned` | 9-wave plan from [`AUDIT.md`](../../AUDIT.md): test infra + golden v1.0.0 fixtures, core safety (zeroize, input caps, overwrite policy), CLI fixes, UERD/JPEG capacity correctness, UI logic (passphrase entropy, off-thread decode), accessibility primitives, Mami Tomoe default theme with bundled fonts, layout polish, docs & release |

## Global Rules Across All Phases

1. **Verification Gate:** Never mark a phase complete until all commands in its **Verification & Test Plan** pass cleanly.
2. **Documentation Sync:** Per [`INSTRUCTIONS.md`](../../INSTRUCTIONS.md), update [`LOG.md`](../../LOG.md), [`CODEMAP.md`](../../CODEMAP.md), and [`README.md`](../../README.md) alongside every phase's code changes.
3. **Non-Negotiable Protocol Invariants:** Preserve zero plaintext magic signatures, modification-invariant Region 1 (`K_boot`) & Region 2 (`K_scatter`) framing, Zstd bomb caps, zero-padding checks, and uniform non-leaking AEAD error responses across all phases.

## v1.0 Definition of Success (Phases 0–4)

1. Validates supported 8-bit non-interlaced RGB/RGBA PNGs and rejects indexed, grayscale, 16-bit, interlaced, and APNG carriers cleanly.
2. Compresses payloads with Zstandard only when strictly smaller than raw input, enforcing decompression bomb limits.
3. Encrypts manifest and payload using Argon2id + BLAKE3 + XChaCha20-Poly1305 with zero plaintext signatures.
4. Embeds via deterministic `ChaCha20` scattering + ±1 LSB matching and safe lossless `oxipng` optimization without altering pixel values.
5. Extracts and verifies exact original bytes (BLAKE3 match) with strict Windows-safe filename sanitization.
6. Produces zero output files and generic typed errors on wrong passwords, bit-flips, truncation, or unsupported carriers.
7. Reports transparent PSNR, SSIM, Chi-Square PoV, RS Steganalysis, file-size delta, and `bpp` metrics via `ribbon-eval`.
