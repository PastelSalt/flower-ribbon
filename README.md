# Flower Ribbon

Flower Ribbon is a native Windows (`x86_64`) steganography utility and empirical evaluation workbench written in Rust (Edition 2024). It combines authenticated encryption (`Argon2id`, `BLAKE3`, `XChaCha20-Poly1305`), adaptive `Zstandard` compression, PNG and Baseline JPEG embedding engines, and quantitative distortion evaluation (`PSNR`, `SSIM`, Chi-Square PoV, RS Steganalysis, size delta).

## Current Status

**Phase 2 Complete — PNG v1 Carrier, End-to-End Pipeline & Quantitative Evaluation Implemented.**  
`ribbon-core` now provides the full PNG v1 ±1 LSB carrier (`K_boot` invariant bootstrap + `K_scatter` payload + pixel-preserving `oxipng` + atomic NTFS writes), and `ribbon-eval` measures PSNR, SSIM, Chi-Square PoV, RS Steganalysis, file-size deltas, peak RSS, and BLAKE3 round-trip integrity (`29` workspace tests passing, zero clippy warnings). Headless CLI (`apps/ribbon-cli`), negative fault suite (`tests/`), and Slint GUI (`apps/ribbon-ui`) proceed in Phases 3–6 (see [`docs/plans/README.md`](./docs/plans/README.md)).

## Building & Checking (Current Workspace)

```powershell
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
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
