# Phase 2 — PNG v1 Carrier & Quantitative Evaluation (`carrier/png`, `ribbon-eval`)

- **Plan Version:** `v1`
- **Phase:** `2 — PNG v1 + Eval`
- **Milestone:** `v1.0 Core`
- **Status:** `Completed` (`2026-12-14`)
- **Prerequisites:** Phase 1 (`ribbon-core` crypto/codec/format passing)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 7.A, 8, 9, 10, 11), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 1, 3, 4, 5)

---

## 1. Goal & Scope

Build the shippable PNG v1 steganographic carrier (`±1` LSB matching over `K_boot` / `K_scatter` coordinates + safe `oxipng` re-compression), wire the end-to-end `encode_png`/`decode_png` pipeline with atomic NTFS disk output, and implement `crates/ribbon-eval` for empirical quality and steganalysis benchmarking.

- **In Scope:**
  - `ribbon-core/src/carrier/mod.rs`: Capacity & stealth-budget calculation (`bpp` thresholds: `< 0.10`, `0.10–0.25`, `> 0.25`).
  - `ribbon-core/src/carrier/png.rs`: 8-bit non-interlaced RGB/RGBA parsing via `png` `0.18.1`, explicit rejection of indexed/grayscale/16-bit/interlaced/APNG (`acTL`), `alpha == 0` skip, `K_boot` invariant Region 1, `K_scatter` Region 2 + Region 3 ±1 LSB matching (CSPRNG ±1 tie-breaking, `0`/`255` boundary clamping), `oxipng` `10.2.1` with all 8 preservation flags, and post-crush in-memory re-parse verification.
  - End-to-end `encode`/`decode` API using `tempfile::NamedTempFile::new_in` + `persist()`.
  - `crates/ribbon-eval`: PSNR, SSIM ($11\times 11$ Gaussian $\sigma=1.5$), Chi-Square PoV, RS Steganalysis, file-size delta (pre/post-`oxipng`), `bpp`, modification rate, latency, peak RSS, and format compliance checks.
- **Out of Scope:**
  - CLI subcommands and cross-crate negative fault suite (Phase 3).
  - HILL + STC (`PNG v2`) and JPEG DCT carrier (Phase 5).

---

## 2. Target File Map

- `CREATED`: `crates/ribbon-core/src/carrier/mod.rs`
- `CREATED`: `crates/ribbon-core/src/carrier/png.rs`
- `CREATED`: `crates/ribbon-core/src/pipeline.rs`
- `CREATED`: `crates/ribbon-eval/src/psnr.rs`
- `CREATED`: `crates/ribbon-eval/src/ssim.rs`
- `CREATED`: `crates/ribbon-eval/src/steganalysis.rs`
- `CREATED`: `crates/ribbon-eval/src/report.rs`
- `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `crates/ribbon-core/src/lib.rs`, `crates/ribbon-eval/Cargo.toml`, `crates/ribbon-eval/src/lib.rs`, `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [x] **Carrier Abstraction & Budget (`carrier/mod.rs`)**
  - [x] Define capacity inspection structs returning eligible bit count, overhead bits (`40 + 272 = 312` bytes = `2,496` bits), max payload bytes, and `StealthBudgetTier` (`Green`, `Yellow`, `Red`, `OverCapacity`).
- [x] **PNG Carrier v1 (`carrier/png.rs`)**
  - [x] Decode PNG header & pixels with `png` `0.18.1` (`Transformations::IDENTITY`); reject any file that is not `BitDepth::Eight`, `ColorType::Rgb | ColorType::Rgba`, `interlaced == false`, or has `animation_control.is_some()` (`acTL` APNG).
  - [x] Build eligible coordinate list `(byte_offset)` covering R, G, B bytes of pixels where `alpha != 0` (always `alpha != 0` for RGB).
  - [x] Compute `K_boot = BLAKE3("flower-ribbon v1 bootstrap-order", [0x01] || (width as u32).to_le_bytes() || (height as u32).to_le_bytes() || png_color_type_byte)` (10 bytes: `2 = RGB`, `6 = RGBA`) and select the first 320 unique indices via `scatter.rs` for Region 1.
  - [x] Shuffle remaining indices with `K_scatter` for Region 2 (2,176 bits) + Region 3 (`payload_cipher_len * 8` bits). On decode, verify `payload_cipher_len >= aead_tag_len` (`16`) and `payload_cipher_len * 8 <= remaining_bits` before allocating the Region 3 ciphertext buffer.
  - [x] Implement ±1 LSB matching: if `(pixel_byte & 1) != bit`, adjust by `+1` or `-1` chosen by CSPRNG bit (clamped to `+1` at `0` and `-1` at `255`); track exact modified channel count.
  - [x] Re-encode PNG buffer and run `oxipng` `10.2.1` with all 8 required options (`optimize_alpha = false`, `bit_depth_reduction = false`, `color_type_reduction = false`, `palette_reduction = false`, `grayscale_reduction = false`, `scale_16 = false`, `interlace = Some(false)`, `strip = StripChunks::None`).
  - [x] Re-parse the `oxipng` output in memory with `png` `0.18.1` and assert pixel-by-pixel equality with the embedded buffer before returning/writing.
- [x] **End-to-End Pipeline (`pipeline.rs`)**
  - [x] Wire `hide_png_to_file` and `extract_png_to_dir` (plus memory variants for `ribbon-eval`): validate cover & capacity → compress & compare → derive keys & encrypt → scatter & embed → optimize & re-parse → atomic `NamedTempFile::new_in` + `persist()`.
  - [x] Ensure zero output files are created if authentication or validation fails during `extract`.
- [x] **Quantitative Evaluation (`ribbon-eval`)**
  - [x] Implement RGB `psnr` (`f64::INFINITY` on identical images).
  - [x] Implement `ssim` ($11\times 11$ Gaussian kernel $\sigma=1.5$, $C_1 = 6.5025$, $C_2 = 58.5225$).
  - [x] Implement `steganalysis::chi_square_pov` (Westfeld & Pfitzmann) and `steganalysis::rs_analysis` (Fridrich et al.).
  - [x] Implement `EvalReport` capturing PSNR, SSIM, Chi-Square $p$-value, RS $\hat{p}$, raw/post-`oxipng` file-size delta, `bpp`, modification rate (`%`), encode/decode ms, peak RSS (`K32GetProcessMemoryInfo`), and round-trip BLAKE3 equality.

---

## 4. Verification & Test Plan

- [x] `cargo test -p ribbon-core -p ribbon-eval` (`20` passed in `ribbon-core`, `7` passed in `ribbon-eval`):
  - [x] Bit-exact BLAKE3 round-trips on synthetic 8-bit RGB and RGBA PNGs (including `alpha == 0` pixels verifying alpha and transparent RGB bytes remain untouched).
  - [x] `oxipng` pixel-identity check verified.
  - [x] Real-sample benchmarks (`sample-1..3.png` + `艦上LOYALTY.txt`): `PSNR 70.78–73.34 dB`, `SSIM 0.999975–0.999987`, `bpp 0.0185–0.0326 (Green)`.
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — zero warnings (`3.09s`).
- [x] `cargo test --workspace` — `29 passed; 0 failed`.

---

## 5. Documentation Maintenance Gate

- [x] Update `CODEMAP.md` with `carrier/{mod,png}.rs`, `pipeline.rs`, and `ribbon-eval` modules.
- [x] Update `README.md` status to Phase 2 complete.
- [x] Append Phase 2 entry to `LOG.md` with recorded PSNR/SSIM/size-delta benchmark outputs.

---

## 6. Exit Criteria

- Bit-exact encode/decode round-trips on 8-bit RGB and RGBA PNGs passing post-`oxipng` validation.
- Automated `ribbon-eval` metrics (PSNR, SSIM, Chi-Square/RS, file-size delta, `bpp`, modification rate) tested and passing.
- Ready to expose CLI commands and build the negative fault matrix in **Phase 3**.
