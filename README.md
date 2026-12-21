# Flower Ribbon

Flower Ribbon is a native Windows (`x86_64`) steganography utility and empirical evaluation workbench written in Rust (Edition 2024). It combines authenticated encryption (`Argon2id`, `BLAKE3`, `XChaCha20-Poly1305`), adaptive `Zstandard` compression, PNG and Baseline JPEG embedding engines, and quantitative distortion evaluation (`PSNR`, `SSIM`, Chi-Square PoV, RS Steganalysis, size delta).

## Current Status

> **Maintenance mode.** Flower Ribbon is feature-complete and no longer in active development. Expect only security fixes, bug fixes and compatibility updates. The file format (`FORMAT_VERSION = 1`) is frozen, so photos made with any release keep opening. Issues are welcome, but new features are unlikely.

**Release `v1.2.0`** | Maintainer: `PastelSalt` | Website: <https://flower-ribbon.vercel.app/> | Made by [Moeko Works](https://moekoworks.vercel.app/)  
`v1.2.0` replaces the Slint GUI with the Tauri 2 app (`apps/ribbon-app`, `Flower Ribbon.exe`) and adds a Home page, Help on every page, a Looks system and an in-app Technical details section. The format is unchanged (`FORMAT_VERSION = 1`). `v1.0.0` marked the stable General Availability release of Flower Ribbon (maintaining **100% binary compatibility** with `FORMAT_VERSION = 1` and `RibbonVault` v1) over its zero-install portable Windows utility (`+crt-static`, no Registry/`%AppData%` writes of its own (Windows file dialogs may still record recent files), optional UTF-8-BOM-tolerant `ribbon-settings.json`, embedded `.ico`, `LICENSE-MIT` / `LICENSE-APACHE`, and `scripts/package-portable.ps1`):
- **Pre-1.0 Release Freeze Fixes (`A3.3-01`–`A3.3-10`):** Preserved active Discreet queue summaries & custom Quick Note titles (`main.rs`), completed full 5-tab `Discreet Viewer Mode` copy/placeholder parity (`state.rs`, `hide`, `extract`, `analyze`, `about`, `onboarding`), added UTF-8 BOM tolerance in `load_portable_settings()` (`portable.rs`), unified an `O(1)` 64 KiB midpoint Zstd probe across both single-vault and Dual-Ribbon budgets, added streaming PNG `IEND`/JPEG `EOI` prefix reading (`read_image_prefix_for_preview`) so 100+ MiB overflow containers open instantaneously in UI, dropped overflow intermediate buffers immediately in `pipeline.rs`, added `--allow-overflow` CLI capacity hints, upgraded `docs/{architecture,threat-model,limitations}.md` to `v1.0` status, and added [`CHANGELOG.md`](./CHANGELOG.md).
- **Unlimited-Size Encrypted Overflow Mode (`AppendedTail = 0x20`):** Single-vault Hide (the desktop app switches to overflow automatically when exceeding cover stego space, `ribbon-cli hide --allow-overflow`) and Vault Repack can now attach payloads larger than cover pixel/DCT capacity (e.g., hiding a 25–100+ MiB video inside a 5 MiB PNG/JPEG) whenever the cover fits the 312 B header. Region 1+2 remain steganographically embedded while Region 3 ciphertext is strictly bounded after PNG `IEND` / Baseline JPEG `EOI`, with **zero plaintext headers** and explicit UI (`tier == 5` amber callout) + CLI `stderr` warnings that file size is noticeably enlarged while remaining undecryptable without Flower Ribbon + the exact passphrase. `Dual-Ribbon` remains pixel-capacity-bounded.
- **Performance & Security Polish (`A3.2-01`–`A3.2-03`):** Added a 64 KiB Zstd entropy probe for >2 MiB files, `O(1)` >2 MiB Hide budget estimation, tail-safe thumbnail decoding, raised Decompression Cap SpinBox/portable clamp (`16..=4096` MiB), inner `ScrollView` `content-width: self.visible-width` in `HideView`/`ExtractView`, neutral pre-interaction Discreet Mode copy, and repaired `LOG.md` links.
- **Live Visual Audit Fixes (`VIS-1`–`VIS-8`):** Explicit Slint `Palette.color-scheme` sync so native inputs stay high-contrast regardless of Windows OS Light/Dark preference (`VIS-1`), `840×600` `ScrollView` wrapping/eliding (`VIS-2`), `alignment: start` card layouts (`VIS-3`), compact above-fold Hide primary CTA at `1020×710` (`VIS-4`), embedded runtime `flower_ribbon_64.png` titlebar icon (`VIS-5`), shrunk `ExtractView` sash + Cozy Mode onboarding/`StealthBudgetMeter` copy (`VIS-6`), instant `Discreet Viewer Mode` budget sync (`VIS-7`), and multi-theme `PrintWindow` screenshot verification (`VIS-8`).
- **`PNG v4` Ternary `±1` STC & `UX-8` Offline Word-Ribbon Generator:** Promoted Phase 6's `PngV4TernaryStc` (`0x04`, `~1.585` bits/coeff HILL + ternary `±1` STC) into `ribbon-core`, `ribbon-cli` (`--mode png-v4`), `ribbon-eval`, and the desktop app; added an offline CSPRNG 4-word botanical/stationery + 2-digit passphrase generator (`+ Generate` / `Show`/`Hide` in Hide).
- **Strictly Opt-In `Dual-Ribbon` Decoy Vault (PNG Only):** Disabled by default (`hide` CLI and Hide GUI keep single-vault untouched). When explicitly enabled (`hide-dual` CLI or the **Optional: Decoy Vault** switch), **Password A** unlocks an outer Decoy Vault in `±1 LSB` while distinct **Password B** derives domain-separated `HiddenKeys` (`Manifest B` + `Payload B`) embedded strictly inside non-modified wet-paper HILL+STC (`v2`/`v3`/`v4`) slots. Wrong passwords and clean images still spend a single Argon2id evaluation and fail identically.

See [`CHANGELOG.md`](./CHANGELOG.md), [`docs/plans/README.md`](./docs/plans/README.md), [`docs/plans/alpha-3.2-overflow-and-polish.md`](./docs/plans/alpha-3.2-overflow-and-polish.md), and [`docs/plans/alpha-3.3-overflow-audit-fixes.md`](./docs/plans/alpha-3.3-overflow-audit-fixes.md) for details.

## Building, Running & Checking

```powershell
# One-shot quality gate (check, clippy -D warnings, release-graph guard, tests with -j 2)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\check.ps1

cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Launch the Windows app (Tauri; needs the WebView2 runtime, built into Windows 11) (or pass a PNG/JPEG directly for Opt-1 lock prompt)
cargo run -p ribbon-app
cargo run -p ribbon-app -- stego.jpg

# Build portable ZIP release (`dist/flower-ribbon-v1.2.0-win64-portable.zip` + SHA256SUMS.txt)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\package-portable.ps1

# Inspect cover capacity & stealth budget preview (PNG or Baseline JPEG)
cargo run -p ribbon-cli -- inspect --cover samples\sample-1.png --payload samples\payload\艦上LOYALTY.txt

# Hide single or multi-file RibbonVault (`--mode png-v2|png-v3|png-v4`, optional `--allow-overflow`)
cargo run -p ribbon-cli -- hide --cover cover.png --payload secret1.txt --payload secret2.png --out stego.png --mode png-v4
cargo run -p ribbon-cli -- hide --cover cover.jpg --payload large_video.mp4 --out stego.jpg --allow-overflow
cargo run -p ribbon-cli -- hide --cover cover.jpg --payload-dir .\secrets --out stego.jpg
cargo run -p ribbon-cli -- hide-dual --cover cover.png --decoy-payload decoy.txt --hidden-payload secret.txt --out dual.png --mode png-v4
# Existing output files are never replaced unless you pass --force (hide, hide-dual, extract); the cover itself is never replaced.
cargo run -p ribbon-cli -- ls --stego stego.png --json
cargo run -p ribbon-cli -- extract --stego stego.png --out-dir .\extracted --only secret1.txt

# Quantitative round-trip evaluation
cargo run -p ribbon-cli -- eval --cover samples\sample-1.png --payload samples\payload\艦上LOYALTY.txt --mode png-v2 --json

# Opt-in Phase 6 experimental randomized cascade (`0x02`/`0x03`, AEGIS-256 <-> XChaCha20)
cargo test --workspace --features experimental-cascade
cargo run -p ribbon-cli --features experimental-cascade -- hide --cover cover.png --payload secret.txt --out stego.png --experimental-cascade

# Quarantined unaudited research harness (`ribbon-core` only; never enabled in release binaries)
cargo test -p ribbon-core --all-features
```

Tests use the weak `test-fast-kdf` Argon2id feature (a dev-dependency only; `scripts/check.ps1` verifies it never reaches a shipped binary). Compatibility with real `v1.0.0` files is checked by `tests/golden_v1_0_0.rs` against committed fixtures with production parameters.

**Metadata and size limits:** PNG output keeps the cover's colour chunks (`--strip-metadata` drops them). JPEG capacity is what wet-paper STC can really fill (about a third of the nominal figure). `png-v2/v3/v4` accept covers up to 16 megapixels.

**CLI exit codes:** `0` success, `2` usage error or bad/missing passphrase, `3` wrong passphrase or corrupted data (one code on purpose, so it is not an oracle), `4` unsupported carrier, `5` payload does not fit, `6` file read/write failure, `7` refused to overwrite (use `--force`), `1` anything else.

**Passphrases:** every command reads `--password-env` or `--password-file` the same way: the whole value minus one trailing newline, no other trimming. `hide-dual` no longer stops at the first line of a file. `--allow-overflow` is rejected by `hide-dual` and `eval`.

**JSON output (`--json`):** every object has `schema_version` (currently `1`) and uses stable names such as `png-v2`, `png-v4`, `jpeg-uerd`, `appended-tail` for modes. A breaking change bumps `schema_version`.

**Supported Image Formats:** 8-bit/channel non-interlaced RGB and RGBA PNGs (indexed, grayscale, 16-bit, interlaced, and APNG files are explicitly rejected) and Baseline (`SOF0`) JPEGs (progressive `SOF2` / arithmetic JPEGs are explicitly rejected). See [`docs/limitations.md`](./docs/limitations.md) for the full variant matrix.

## Repository Documentation

| File | Purpose |
| --- | --- |
| [`CHANGELOG.md`](./CHANGELOG.md) | Consolidated release changelog from Alpha 1 through `v1.2.0`. |
| [`PROJECT-SPECS.md`](./PROJECT-SPECS.md) | Full technical specification, binary format, cryptography, carrier design, and phased roadmap. |
| [`docs/architecture.md`](./docs/architecture.md) | 4-crate workspace boundaries, 6-stage pipeline data flow, and 3-region framing. |
| [`docs/threat-model.md`](./docs/threat-model.md) | Protected assets, adversary profiles, concrete mitigations, and explicit non-goals. |
| [`docs/limitations.md`](./docs/limitations.md) | Supported/rejected image variants and operational limitations. |
| [`docs/RESEARCH.md`](./docs/RESEARCH.md) | Deep technical research report: crate audit, deterministic PRNG/KDF, HILL+STC, JPEG UERD+Wet-Paper STC, eval metrics, and Windows hygiene. |
| [`docs/benchmarks-phase6.md`](./docs/benchmarks-phase6.md) | Empirical Phase 6 benchmarks (`PNG v1/v2/v3/ternary`, `AEGIS-256` cascade, quarantined `Ascon-AEAD128`, `Zstd`/OpenZL verdict). |
| [`docs/plans/README.md`](./docs/plans/README.md) | Modularized phased implementation plans (`v1` baseline for Phases 0–6). |
| [`INSTRUCTIONS.md`](./INSTRUCTIONS.md) | Repository rules for maintaining `LOG.md`, `CODEMAP.md`, and `README.md`. |
| [`CODEMAP.md`](./CODEMAP.md) | Index of the current repository structure and file responsibilities. |
| [`LOG.md`](./LOG.md) | Chronological log of changes and validation outcomes. |

## Verified Toolchain Environment

- **OS / Architecture:** Windows `x86_64`
- **Rust Toolchain:** Rust Edition 2024, MSRV `1.88+` (verified locally: `rustc 1.100.1`, `cargo 1.100.1`, `clippy`, `rustfmt`)
- **Native Build Tools:** Visual Studio Build Tools 2026 (`VC.Tools.x86.x64`) + Windows SDK `10.0.26100.0`
