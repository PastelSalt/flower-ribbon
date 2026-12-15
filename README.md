# Flower Ribbon

Flower Ribbon is a native Windows (`x86_64`) steganography utility and empirical evaluation workbench written in Rust (Edition 2024). It combines authenticated encryption (`Argon2id`, `BLAKE3`, `XChaCha20-Poly1305`), adaptive `Zstandard` compression, PNG and Baseline JPEG embedding engines, and quantitative distortion evaluation (`PSNR`, `SSIM`, Chi-Square PoV, RS Steganalysis, size delta).

## Current Status

**Alpha 2 (`v0.1.0-alpha.2`) — Portable Refinement & Vault UI/UX Update** | Maintainer: `PastelSalt`  
Alpha 2 refines the Phases 0–6 steganography engine (`PNG v1/v2/v3` + Baseline `SOF0` JPEG + opt-in `AEGIS-256` cascade) into a **zero-install portable Windows utility** (`+crt-static`, zero Registry/`%AppData%` writes, optional adjacent `ribbon-settings.json`, embedded multi-size `.ico`, and `scripts/package-portable.ps1`). It adds:
- **Multi-file `RibbonVault` (`RVLT`) & File Manager UI:** Hide multiple files inside one PNG/JPEG image (`Manifest` `PayloadKind` at offset `246`, backwards-compatible with Alpha 1 `0x00` images), list/selectively extract via CLI (`--payload`, `--payload-dir`, `ls`, `--only`) or manage/add/remove entries in the GUI Vault Manager (`Alt`-free default timestamp stripping `Opt-4`).
- **Clean-Image Uniform Prompt:** Any clean PNG or Baseline JPEG prompts for a passphrase with identical Argon2id unlock work, zero-oracle failure messaging, and progressive `1s -> 4s` cooldown + card shake (`Opt-1` Explorer drag-and-drop / launch-arg jumps straight to the unlock card).
- **`PastelSalt` UI/UX Studio:** Always-on skippable 4-step startup onboarding tutorial, 4 built-in themes (including `Midnight Petal` dark mode) + `"Paper & Ink"` live preview (`UX-5`), optional canvas background patterns, pure-Slint vector `RibbonIcon`s, `"Ribbon-Wrap"` unlock card (`UX-1`), Signature Bloom Capacity Gauge (`UX-3`), zero-disk RAM `"Keepsake Drawer"` preview with 15s clipboard auto-clear (`Opt-2` + `UX-4`), idle/minimize/`Ctrl+L` auto-lock (`Opt-3` + `UX-6`), amplified `Analyze` pixel-diff heatmap (`UX-7`), and neutral Discreet Viewer appearance toggle (`Opt-5`).

See [`docs/plans/README.md`](./docs/plans/README.md) and [`docs/plans/alpha-2-refinement.md`](./docs/plans/alpha-2-refinement.md) for the roadmap (`Alpha 3` Decoy Vault draft is strictly opt-in).

## Building, Running & Checking

```powershell
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Launch the native Windows GUI (or pass a PNG/JPEG directly for Opt-1 lock prompt)
cargo run -p ribbon-ui
cargo run -p ribbon-ui -- stego.jpg

# Build portable ZIP release (`dist/flower-ribbon-v0.1.0-alpha.2-win64-portable.zip` + SHA256SUMS.txt)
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
