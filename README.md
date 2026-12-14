# Flower Ribbon

Flower Ribbon is a native Windows (`x86_64`) steganography utility and empirical evaluation workbench written in Rust (Edition 2024). It combines authenticated encryption (`Argon2id`, `BLAKE3`, `XChaCha20-Poly1305`), adaptive `Zstandard` compression, PNG and Baseline JPEG embedding engines, and quantitative distortion evaluation (`PSNR`, `SSIM`, Chi-Square PoV, RS Steganalysis, size delta).

## Current Status

**Alpha 1 (`v0.1.0-alpha.1`) — Early Prototype (Phases 0–6 Complete)** | Maintainer: `PastelSalt`  
Flower Ribbon is an early alpha prototype covering Phases 0–6: it supports 8-bit non-interlaced RGB/RGBA PNGs (`png-v1` ±1 LSB, `png-v2` HILL + STC `h = 7`, and `png-v3` HILL + STC `h = 10`) and Baseline (`SOF0`) JPEGs (`dct-io` + UERD + Wet-Paper STC `h = 7` with EXIF/APP preservation), wrapped in `ribbon-cli` and the native Slint `1.19` desktop UI. Opt-in Cargo features gate `experimental-cascade` (`AEGIS-256` ↔ `XChaCha20-Poly1305`) and quarantined `research-ascon` (`ascon-aead`) without affecting default builds. Expect CLI/GUI UX and experimental features to evolve across alpha releases (see [`docs/plans/README.md`](./docs/plans/README.md) and [`docs/benchmarks-phase6.md`](./docs/benchmarks-phase6.md)).

## Building, Running & Checking

```powershell
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Launch the native Windows GUI
cargo run -p ribbon-ui

# Build hardened standalone release binary (strip + fat LTO + panic=abort)
cargo build -p ribbon-ui --release

# Inspect cover capacity & stealth budget preview (PNG or Baseline JPEG)
cargo run -p ribbon-cli -- inspect --cover samples\sample-1.png --payload samples\payload\艦上LOYALTY.txt

# Hide & extract (auto-detects PNG/JPEG; --mode png-v2 / png-v3 enables HILL + STC)
cargo run -p ribbon-cli -- hide --cover cover.png --payload secret.txt --out stego.png --mode png-v2
cargo run -p ribbon-cli -- hide --cover cover.png --payload secret.txt --out stego.png --mode png-v3
cargo run -p ribbon-cli -- hide --cover cover.jpg --payload secret.txt --out stego.jpg
cargo run -p ribbon-cli -- extract --stego stego.jpg --out-dir .\extracted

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
