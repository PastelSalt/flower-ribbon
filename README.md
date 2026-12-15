# Flower Ribbon

Flower Ribbon is a native Windows (`x86_64`) steganography utility and empirical evaluation workbench written in Rust (Edition 2024). It combines authenticated encryption (`Argon2id`, `BLAKE3`, `XChaCha20-Poly1305`), adaptive `Zstandard` compression, PNG and Baseline JPEG embedding engines, and quantitative distortion evaluation (`PSNR`, `SSIM`, Chi-Square PoV, RS Steganalysis, size delta).

## Current Status

**Alpha 2.4 (`v0.1.0-alpha.2.4`) — Security Hygiene, `840px` Layout & `O(1)` HILL Refinement** | Maintainer: `PastelSalt`  
Alpha 2.4 refines Alpha 2.3's zero-install portable Windows utility (`+crt-static`, zero Registry/`%AppData%` writes, optional adjacent `ribbon-settings.json`, embedded `.ico`, `LICENSE-MIT` / `LICENSE-APACHE`, and `scripts/package-portable.ps1`) with full E2E audit fixes while maintaining **100% binary compatibility** (`FORMAT_VERSION = 1`, `RibbonVault` v1):
- **Core & UI Performance (`P-1`–`P-6`, `A2.4-06`):** Non-blocking background Stealth Budget with cached `CapacityInfo` & monotonic cancellation (`P-1`), `640px` in-RAM UI thumbnail/heatmap downscaling (`P-2`), parallel `f32` true `O(1)` sliding-window HILL distortion (`P-3` / `A2.4-06`), `f32` Viterbi + checkpointed linear-space STC traceback capping HD/4K `PNG v3` memory (`P-4`), `u32` coordinate pools + fast pre-`oxipng` encoding (`P-5`), and `std::thread::scope` parallel `ribbon-eval` metrics (`P-6`).
- **Cozy / Casual UX Mode & Strict Discreet Mode Isolation (`FUN-1`–`FUN-6`, `A2.4-01`–`A2.4-07`):** Friendly `Cozy / Simple Mode` (default ON, strictly overridden across UI & background workers by `Opt-5` Discreet Viewer Mode, toggleable anytime to `Pro / Lab Mode`), zero-disk sanitized **"Write Note..."** Quick Note RAM composer in Hide & unlocked Vault (`FUN-2`, auto-wiped on `Ctrl+L` / idle / minimize vault lock), 3 PNG Hide quality pills automatically swapped for Baseline JPEG guidance (`FUN-3`, `A2.4-04`), **"Surprise Me!"** theme preset dice, optional playful uniform keepsake copy (`FUN-4`), Win32-quoted **"Show in Folder"** Explorer reveal + Safe Sharing strip (`FUN-5`, `A2.4-05`), zero-disk **"Try Demo Picture"** postcard playground locked with `"ribbon"` (`FUN-6`), and verified clean `min-width: 840px` layout (`A2.4-03`).
- **Multi-file `RibbonVault` (`RVLT`), Clean-Image Trick & Onboarding Fix:** Hide multiple files/notes inside one PNG or Baseline JPEG, prompt uniformly for any clean image with progressive `1s -> 4s` cooldown, view/edit in zero-disk RAM `"Keepsake Drawer"`, inspect diffs in single-pass `Analyze`, and click the fixed `"Show on startup"` text label inside onboarding (`A2.3-01`).

See [`docs/plans/README.md`](./docs/plans/README.md), [`docs/plans/alpha-2.3-onboarding-fix.md`](./docs/plans/alpha-2.3-onboarding-fix.md), and [`docs/plans/alpha-2.4-audit-fixes.md`](./docs/plans/alpha-2.4-audit-fixes.md) for details (`Alpha 3` Decoy Vault draft is strictly opt-in).

## Building, Running & Checking

```powershell
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Launch the native Windows GUI (or pass a PNG/JPEG directly for Opt-1 lock prompt)
cargo run -p ribbon-ui
cargo run -p ribbon-ui -- stego.jpg

# Build portable ZIP release (`dist/flower-ribbon-v0.1.0-alpha.2.4-win64-portable.zip` + SHA256SUMS.txt)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\package-portable.ps1

# Inspect cover capacity & stealth budget preview (PNG or Baseline JPEG)
cargo run -p ribbon-cli -- inspect --cover samples\sample-1.png --payload samples\payload\艦上LOYALTY.txt

# Hide single or multi-file RibbonVault & list / extract (`--mode png-v2` / `png-v3` enables HILL + STC)
cargo run -p ribbon-cli -- hide --cover cover.png --payload secret1.txt --payload secret2.png --out stego.png --mode png-v2
cargo run -p ribbon-cli -- hide --cover cover.jpg --payload-dir .\secrets --out stego.jpg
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

**Supported Image Formats:** 8-bit/channel non-interlaced RGB and RGBA PNGs (indexed, grayscale, 16-bit, interlaced, and APNG files are explicitly rejected) and Baseline (`SOF0`) JPEGs (progressive `SOF2` / arithmetic JPEGs are explicitly rejected). See [`docs/limitations.md`](./docs/limitations.md) for the full variant matrix.

## Repository Documentation

| File | Purpose |
| --- | --- |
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
