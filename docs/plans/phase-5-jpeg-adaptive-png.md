# Phase 5 — Shared STC, Adaptive PNG v2 (HILL) & Baseline JPEG

- **Plan Version:** `v1`
- **Phase:** `5 — JPEG & Adaptive PNG`
- **Milestone:** `v1.1 Carrier Expansion`
- **Status:** `Pending`
- **Prerequisites:** Phase 4 (v1.0 GUI & CLI baseline passing)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 5, 7.A, 7.B, 11, 12), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 1, 3, 4.C)

---

## 1. Goal & Scope

Implement the shared pure-Rust Syndrome-Trellis Codes (`carrier/stc.rs`) solver and deliver both **PNG v2** (`HILL` + Binary STC $h = 7$) and **Baseline JPEG** (`dct-io` `0.1.1` + `UERD` + Wet-Paper STC $h = 7$), backed by side-by-side empirical benchmarks in `ribbon-eval`.

- **In Scope:**
  - `crates/ribbon-core/src/carrier/stc.rs`: Banded parity-check matrix $\hat{H}$ ($h = 7$), Viterbi minimum-distortion encoder with wet-paper ($\rho = +\infty$) support, and $O(n)$ syndrome decoder $m = H \cdot \text{lsb}(y)$.
  - `carrier/png.rs` (**PNG v2**, `embedding_mode = 0x02`): Pure-Rust HILL cost map ($3\times 3$ high-pass $H$, $3\times 3$ $L_1$, $15\times 15$ $L_2$) + Binary STC ($h = 7$) on Region 3 while keeping Regions 1 & 2 stage-invariant.
  - `crates/ribbon-core/src/carrier/jpeg.rs` (`embedding_mode = 0x11`, `carrier_type_id = 0x02`): `dct-io` `0.1.1` Baseline JPEG parser, explicit progressive/arithmetic JPEG rejection, closed outward-only `|AC| >= 2` header (`±2 → ±3`, never `±1`) for Regions 1 & 2, UERD block-energy + $q_{ij}$ cost map + Wet-Paper STC ($h = 7$) across the 63-AC luminance lattice (wet cost `∞` on `0` and `±1`) for Region 3, and EXIF/ICC preservation verification.
  - Wire PNG v1/v2 and JPEG support into `ribbon-eval`, `ribbon-cli`, and `ribbon-ui` (including JPEG `bpnzAC` Stealth Budget Meter: `< 0.05` / `0.05–0.15` / `> 0.15`).
- **Out of Scope:**
  - STC $h = 10$ / ternary STC (`PNG v3`), `aegis`, `ascon`, OpenZL (Phase 6).

---

## 2. Target File Map

- `MODIFIED`: `Cargo.toml`, `crates/ribbon-core/Cargo.toml` (add `dct-io = "0.1.1"`)
- `CREATED`: `crates/ribbon-core/src/carrier/stc.rs`
- `CREATED`: `crates/ribbon-core/src/carrier/jpeg.rs`
- `MODIFIED`: `crates/ribbon-core/src/carrier/mod.rs`, `crates/ribbon-core/src/carrier/png.rs`, `crates/ribbon-core/src/pipeline.rs`
- `MODIFIED`: `crates/ribbon-eval/src/*`, `apps/ribbon-cli/src/*`, `apps/ribbon-ui/{src,ui}/*`
- `CREATED`: `tests/roundtrip_jpeg.rs`, `tests/bench_v1_vs_v2.rs`
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [ ] **Shared Pure-Rust STC (`carrier/stc.rs`)**
  - [ ] Implement dual parity-check submatrix $\hat{H}$ generation for constraint height $h = 7$ and block width $w$ chosen from payload density $\alpha = m / n$.
  - [ ] Implement Viterbi forward pass + backward traceback minimizing $\sum_i \rho_i |x_i - y_i|$ subject to $H \cdot \text{lsb}(y) = m$, honoring $\rho_i = +\infty$ (wet pixels/coefficients never flipped).
  - [ ] Implement fast linear-time syndrome extraction $m = H \cdot \text{lsb}(y)$ (zero dependency on cover cost maps).
- [ ] **PNG v2: HILL + Binary STC (`carrier/png.rs`)**
  - [ ] Implement pure-Rust HILL spatial cost calculation per channel: $\rho = \frac{1}{|I * H| * L_1 + \epsilon} * L_2$ with boundary padding.
  - [ ] Keep Regions 1 & 2 identical to PNG v1 so Manifest decryption works seamlessly before reading `embedding_mode = 0x02`.
  - [ ] Embed Region 3 with STC ($h = 7$) using ±1 parity-matching adjustments (never pushing values outside `0..=255`).
- [ ] **Baseline JPEG Carrier (`carrier/jpeg.rs`)**
  - [ ] Parse JPEG via `dct_io::read_coefficients`; reject progressive, arithmetic, or malformed JPEGs with clear typed errors.
  - [ ] Implement `K_boot` invariant geometry order over luminance (`Y`) AC lattice (`components[0]`) for Region 1, and `K_scatter` for Region 2, using closed outward-only `|AC| >= 2` steps (`±2 → ±3`, never `±1`).
  - [ ] Implement UERD cost map ($\rho_{\text{block}}(m, n) \cdot \rho_{\text{mode}}(i, j)$ with $3\times 3$ block-energy smoothing and quantization table $q_{ij}$ scaling).
  - [ ] Assign wet cost $+\infty$ to `0`, `±1`, and header-occupied positions, and embed Region 3 via Wet-Paper STC ($h = 7$) over the fixed 63-AC luminance lattice (`zigzag 1..=63`).
  - [ ] Serialize via `dct_io::write_coefficients` and re-parse in memory to verify format compliance and `APP0`–`APP15` (EXIF/ICC) preservation.
- [ ] **CLI, UI & Eval Integration**
  - [ ] Add `--mode png-v1 | png-v2` (and auto-detect JPEG by carrier format) in `ribbon-cli` and `ribbon-ui`.
  - [ ] Add JPEG `bpnzAC` metrics and Stealth Budget Meter thresholds (`< 0.05` / `0.05–0.15` / `> 0.15 bpnzAC`) to `ribbon-eval` and `ribbon-ui`.

---

## 4. Verification & Test Plan

- [ ] `cargo test --workspace`:
  - [ ] STC unit tests: exact syndrome recovery across varying densities $\alpha$, wet-pixel preservation guarantee ($\rho = +\infty$ items strictly unmodified), and lower total cost than unguided LSB flipping.
  - [ ] PNG v2 round-trip tests (RGB & RGBA, post-`oxipng`) and `ribbon-eval` comparison proving lower modification rate / improved RS metrics vs. PNG v1 on textured images.
  - [ ] JPEG round-trip tests (including `|AC| == 2` boundary stress tests confirming zero shrinkage desync), progressive JPEG rejection test, and EXIF/ICC metadata preservation check.
- [ ] `cargo clippy --workspace --all-targets` — zero warnings.

---

## 5. Documentation Maintenance Gate

- [ ] Update `CODEMAP.md` with `carrier/stc.rs`, `carrier/jpeg.rs`, and new `tests/` suites.
- [ ] Update `README.md` with PNG v2 and Baseline JPEG usage & supported variants.
- [ ] Append Phase 5 entry to `LOG.md` including side-by-side PNG v1 vs. PNG v2 vs. JPEG benchmark numbers.

---

## 6. Exit Criteria

- `carrier/stc.rs` powers both PNG v2 and Baseline JPEG cleanly with zero desync.
- Side-by-side `ribbon-eval` benchmarks comparing PNG v1 vs. PNG v2 and Baseline JPEG pass.
- EXIF/ICC preservation and progressive JPEG rejection verified.
- Ready for optional post-v1.0 R&D in **Phase 6**.
