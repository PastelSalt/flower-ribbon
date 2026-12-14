# Phase 5 — Shared STC, Adaptive PNG v2 (HILL) & Baseline JPEG

- **Plan Version:** `v1`
- **Phase:** `5 — JPEG & Adaptive PNG`
- **Milestone:** `v1.1 Carrier Expansion`
- **Status:** `Completed` (`2026-12-14`)
- **Prerequisites:** Phase 4 (v1.0 GUI & CLI baseline passing)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 5, 7.A, 7.B, 11, 12), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 1, 3, 4.C)

---

## 1. Goal & Scope

Implement the shared pure-Rust Syndrome-Trellis Codes (`carrier/stc.rs`) solver and deliver both **PNG v2** (`HILL` + Binary STC $h = 7$) and **Baseline JPEG** (`dct-io` `0.1.1` + `UERD` + Wet-Paper STC $h = 7$), backed by side-by-side empirical benchmarks in `ribbon-eval`.

- **In Scope:**
  - `crates/ribbon-core/src/carrier/stc.rs`: Banded parity-check matrix $\hat{H}$ ($h = 7$), Viterbi minimum-distortion encoder with wet-paper ($\rho = +\infty$) support, and $O(n)$ syndrome decoder $m = H \cdot \text{lsb}(y)$.
  - `crates/ribbon-core/src/carrier/hill.rs` + `carrier/png.rs` (**PNG v2**, `embedding_mode = 0x02`): Pure-Rust HILL cost map ($3\times 3$ high-pass $H$, $3\times 3$ $L_1$, $15\times 15$ $L_2$) + Binary STC ($h = 7$) on Region 3 while keeping Regions 1 & 2 stage-invariant.
  - `crates/ribbon-core/src/carrier/jpeg.rs` (`embedding_mode = 0x11`, `carrier_type_id = 0x02`): `dct-io` `0.1.1` Baseline JPEG parser, explicit progressive/arithmetic JPEG rejection, closed same-category/outward-only `|AC| >= 2` header (`±2 ↔ ±3`, never `±1`) for Regions 1 & 2, UERD block-energy + $q_{ij}$ cost map + Wet-Paper STC ($h = 7$) across the 63-AC luminance lattice (wet cost `∞` on `0` and `±1`) for Region 3, and EXIF/ICC preservation verification.
  - Integrated PNG v1/v2 and Baseline JPEG across `pipeline.rs`, `ribbon-eval`, `ribbon-cli`, and `ribbon-ui`.
- **Out of Scope:**
  - STC $h = 10$ / ternary STC (`PNG v3`), `aegis`, `ascon`, OpenZL (Phase 6).

---

## 2. Target File Map

- `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `crates/ribbon-core/Cargo.toml` (added `dct-io = "0.1.1"`)
- `CREATED`: `crates/ribbon-core/src/carrier/stc.rs`, `crates/ribbon-core/src/carrier/hill.rs`, `crates/ribbon-core/src/carrier/jpeg.rs`
- `MODIFIED`: `crates/ribbon-core/src/carrier/{mod,png}.rs`, `crates/ribbon-core/src/pipeline.rs`
- `MODIFIED`: `crates/ribbon-eval/src/report.rs`, `apps/ribbon-cli/{Cargo.toml,src/commands.rs}`, `apps/ribbon-ui/{src,ui}/*`
- `CREATED`: `tests/roundtrip_jpeg.rs`, `tests/bench_v1_vs_v2.rs`
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [x] **Shared Pure-Rust STC (`carrier/stc.rs`)**
  - [x] Implement dual parity-check submatrix $\hat{H}$ generation for constraint height $h = 7$ and variable block widths $w_j$ spanning all cover positions evenly.
  - [x] Implement Viterbi forward pass + backward traceback minimizing $\sum_i \rho_i |x_i - y_i|$ subject to $H \cdot \text{lsb}(y) = m$, honoring $\rho_i = +\infty$ (wet pixels/coefficients never flipped).
  - [x] Implement fast linear-time syndrome extraction $m = H \cdot \text{lsb}(y)$ (zero dependency on cover cost maps).
- [x] **PNG v2: HILL + Binary STC (`carrier/hill.rs`, `carrier/png.rs`)**
  - [x] Implement pure-Rust HILL spatial cost calculation per RGB channel with clamped borders and `INFINITY` for `alpha == 0`.
  - [x] Keep Regions 1 & 2 identical to PNG v1 so Manifest decryption works seamlessly before reading `embedding_mode = 0x02`.
  - [x] Embed Region 3 with STC ($h = 7$) using ±1 parity-matching adjustments.
- [x] **Baseline JPEG Carrier (`carrier/jpeg.rs`)**
  - [x] Validate Baseline JPEG markers (`SOF0`/`SOF1`, `DQT` quantization tables) and reject progressive (`SOF2`), lossless, or arithmetic JPEGs with clear typed errors.
  - [x] Implement `K_boot` invariant geometry order over luminance (`Y`) AC lattice (`components[0]`) for Region 1, and `K_scatter` for Region 2, using closed same-category/outward-only `|AC| >= 2` steps (`±2 ↔ ±3`, never `±1`).
  - [x] Implement UERD cost map ($\rho_{\text{block}}(m, n) \cdot \rho_{\text{mode}}(i, j)$ with $3\times 3$ block-energy smoothing and quantization table $q_{ij}$ scaling).
  - [x] Assign wet cost $+\infty$ to `0`, `±1`, and header-occupied positions, and embed Region 3 via Wet-Paper STC ($h = 7$) over the fixed 63-AC luminance lattice.
  - [x] Serialize via `dct_io::write_coefficients` and re-parse in memory to verify DCT coefficient identity and `APP0`–`APP15` preservation.
- [x] **CLI, UI & Eval Integration**
  - [x] Add `--mode png-v1 | png-v2` (and auto-detect JPEG by carrier format) in `ribbon-cli`, plus `Adaptive PNG v2` toggle in `ribbon-ui` Settings.
  - [x] Add JPEG `bpnzAC` metrics and Stealth Budget Meter thresholds (`< 0.05` / `0.05–0.15` / `> 0.15 bpnzAC`) to `ribbon-eval` and `ribbon-ui`.

---

## 4. Verification & Test Plan

- [x] `cargo clippy --workspace --all-targets -- -D warnings` — zero warnings (`30.49s`).
- [x] `cargo test --workspace` — `48 passed; 0 failed`:
  - [x] STC unit tests: exact syndrome recovery across densities, wet-pixel preservation, and distortion minimization.
  - [x] Side-by-side PNG v1 vs. PNG v2 (`sample-1..3.png` + `艦上LOYALTY.txt`): PNG v2 improved PSNR by `+2.22 dB` to `+2.99 dB` and cut modified channels by `40%–50%`.
  - [x] Baseline JPEG (`sample-1..3.jpg` + `艦上LOYALTY.txt`): bit-exact BLAKE3 round-trips, zero wet-AC shrinkage, verbatim `APP`/`EXIF` preservation, and `SOF2` progressive rejection.
- [x] `cargo tree -p ribbon-core --depth 1` — zero UI dependencies.

---

## 5. Documentation Maintenance Gate

- [x] Update `CODEMAP.md` with `carrier/{stc,hill,jpeg}.rs` and `tests/{roundtrip_jpeg,bench_v1_vs_v2}.rs`.
- [x] Update `README.md` with PNG v2 and Baseline JPEG usage & supported variants.
- [x] Append Phase 5 entry to `LOG.md` including side-by-side PNG v1 vs. PNG v2 vs. JPEG benchmark numbers.

---

## 6. Exit Criteria

- `carrier/stc.rs` powers both PNG v2 and Baseline JPEG cleanly with zero desync.
- Side-by-side `ribbon-eval` benchmarks comparing PNG v1 vs. PNG v2 and Baseline JPEG pass.
- EXIF/APP preservation and progressive JPEG rejection verified.
- Ready for optional post-v1.0 R&D in **Phase 6**.
