# Flower Ribbon

Flower Ribbon is a native Windows (`x86_64`) steganography utility and empirical evaluation workbench written in Rust (Edition 2024). It combines authenticated encryption (`Argon2id`, `BLAKE3`, `XChaCha20-Poly1305`), adaptive `Zstandard` compression, PNG and Baseline JPEG embedding engines, and quantitative distortion evaluation (`PSNR`, `SSIM`, Chi-Square PoV, RS Steganalysis, size delta).

## Current Status

**v1.0 Core Milestone Complete (Phases 0–4) — Engine, Evaluation, CLI, Fault Suite & Native Windows GUI Ready.**  
Flower Ribbon builds a standalone native Windows `x86_64` desktop executable (`ribbon-ui.exe`, Slint `1.19` `renderer-femtovg` with `AboutSlint` attribution under the Slint Royalty-Free Desktop License) alongside the headless `ribbon-cli` binary (`39` workspace tests passing, zero clippy warnings). Phase 5 (shared STC, PNG v2 HILL, Baseline JPEG) and Phase 6 (experimental backlog) proceed next (see [`docs/plans/README.md`](./docs/plans/README.md)).

## Building, Running & Checking

```powershell
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Launch the native Windows GUI
cargo run -p ribbon-ui

# Build hardened standalone release binary (strip + fat LTO + panic=abort)
cargo build -p ribbon-ui --release

# Inspect cover capacity & stealth budget preview
cargo run -p ribbon-cli -- inspect --cover samples\sample-1.png --payload samples\payload\艦上LOYALTY.txt

# Hide & extract (prompts interactively without echo, or use --password-env / --password-file)
cargo run -p ribbon-cli -- hide --cover cover.png --payload secret.txt --out stego.png
cargo run -p ribbon-cli -- extract --stego stego.png --out-dir .\extracted

# Quantitative round-trip evaluation (PSNR, SSIM, Chi-Square PoV, RS Steganalysis)
cargo run -p ribbon-cli -- eval --cover samples\sample-1.png --payload samples\payload\艦上LOYALTY.txt --json
```

**Supported Image Formats (v1.0 Scope):** 8-bit/channel non-interlaced RGB and RGBA PNGs (indexed, grayscale, 16-bit, interlaced, and APNG files are explicitly rejected; Baseline `SOF0` JPEG support is planned for Phase 5). See [`docs/limitations.md`](./docs/limitations.md) for the full variant matrix.

## Repository Documentation

| File | Purpose |
| --- | --- |
| [`PROJECT-SPECS.md`](./PROJECT-SPECS.md) | Full technical specification, binary format, cryptography, carrier design, and phased roadmap. |
| [`docs/architecture.md`](./docs/architecture.md) | 4-crate workspace boundaries, 6-stage pipeline data flow, and 3-region framing. |
| [`docs/threat-model.md`](./docs/threat-model.md) | Protected assets, adversary profiles, concrete mitigations, and explicit non-goals. |
| [`docs/limitations.md`](./docs/limitations.md) | Supported/rejected image variants and operational limitations. |
| [`docs/RESEARCH.md`](./docs/RESEARCH.md) | Deep technical research report: crate audit, deterministic PRNG/KDF, HILL+STC, JPEG UERD+Wet-Paper STC, eval metrics, and Windows hygiene. |
| [`docs/plans/README.md`](./docs/plans/README.md) | Modularized phased implementation plans (`v1` baseline for Phases 0–6). |
| [`INSTRUCTIONS.md`](./INSTRUCTIONS.md) | Repository rules for maintaining `LOG.md`, `CODEMAP.md`, and `README.md`. |
| [`CODEMAP.md`](./CODEMAP.md) | Index of the current repository structure and file responsibilities. |
| [`LOG.md`](./LOG.md) | Chronological log of changes and validation outcomes. |

## Verified Toolchain Environment

- **OS / Architecture:** Windows `x86_64`
- **Rust Toolchain:** Rust Edition 2024, MSRV `1.88+` (verified locally: `rustc 1.100.1`, `cargo 1.100.1`, `clippy`, `rustfmt`)
- **Native Build Tools:** Visual Studio Build Tools 2026 (`VC.Tools.x86.x64`) + Windows SDK `10.0.26100.0`
