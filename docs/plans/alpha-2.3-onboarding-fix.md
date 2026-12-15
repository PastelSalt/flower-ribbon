# Alpha 2.3 Onboarding Fix, Performance & Cozy UX Plan (`v0.1.0-alpha.2.3`)

- **Plan Version:** `v3` (Unified Onboarding Fix `A2.3-01` + Performance `P-1`–`P-6` + Casual/Fun Cozy UX `FUN-1`–`FUN-6`)
- **Target Release:** `v0.1.0-alpha.2.3`
- **Type:** Onboarding Layout Fix + Performance/Memory Pass + Casual Non-Technical UX Edition (100% binary-format compatible with Alpha 1 & Alpha 2)
- **Author / Maintainer:** `PastelSalt`
- **Status:** `Completed` (Automated & Release Smoke Gates Verified)
- **Baseline:** [`alpha-2.2-ui-polish.md`](./alpha-2.2-ui-polish.md) (`v0.1.0-alpha.2.2` committed at `f15f793`)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md), [`docs/RESEARCH.md`](../RESEARCH.md), [`docs/architecture.md`](../architecture.md), [`docs/threat-model.md`](../threat-model.md)

---

## 1. Goal & Scope

The full E2E re-audit of **`f15f793`** (live portable execution of `ribbon-ui.exe` in normal launch and `Opt-1` direct JPEG mode, `SHA256SUMS.txt` + `.zip` verification, `dumpbin /dependents`, `clippy`, and `59`/`61` test passes) confirmed clean stability and surfaced one Slint layout defect (`A2.3-01`), 6 performance optimization opportunities (`P-1`–`P-6`), and an opportunity to make Flower Ribbon genuinely effortless and fun for non-technical users (`FUN-1`–`FUN-6`).

Alpha 2.3 delivers **all three workstreams** while preserving **100% compatibility** with `FORMAT_VERSION = 1` and `RibbonVault` (`RVLT`) v1.

---

## 2. Workstream 1 — Onboarding Label Fix & Version Sync (`A2.3-01`–`A2.3-02`)

### `A2.3-01` — Fix `"Show on startup"` Label Wrapper Width in [`onboarding.slint`](../../apps/ribbon-ui/ui/views/onboarding.slint#L145-L158)
- **Problem:** A plain `Rectangle` inside a `HorizontalLayout` with no explicit `width` and no child layout reports `preferred-width: 0px` in Slint, collapsing its `TouchArea` hit target to `0px` and failing to reserve horizontal footer width.
- **Plan:** Name `startup-lbl := Text { ... }` and set `width: startup-lbl.preferred-width; height: 24px;` (or bind `TouchArea` directly on the `Text` without an unsized `Rectangle` wrapper) so clicking the label text toggles `show-on-startup` reliably and reserves full footer spacing in light themes and `Midnight Petal (Dark)`.

### `A2.3-02` — Version & Portable Release Sync (`v0.1.0-alpha.2.3`)
- Bump `Cargo.toml`, `scripts/package-portable.ps1`, `app.slint`, `about.slint`, and `onboarding.slint` strings to `0.1.0-alpha.2.3` and rebuild the portable `.zip` + `SHA256SUMS.txt`.

---

## 3. Workstream 2 — Performance & Memory Optimizations (`P-1`–`P-6`)

All 6 optimizations maintain exact cryptographic and steganographic protocol compatibility:

### `P-1` — Non-Blocking Hide Stealth Budget & Cached Cover Capacity (`apps/ribbon-ui/src/{main,state,worker}.rs`)
- **Bottleneck:** `update_hide_budget_ui` synchronously reads and decodes the full cover image, reads every queued secret file, and runs Zstd level-9 compression on the Slint UI thread on every queue or Settings change.
- **Plan:** Cache `CapacityInfo` when the cover image is picked; offload queue compression & budget calculation onto a background worker thread with a monotonic request-ID guard (`Arc<AtomicU64>`) so stale intermediate calculations are dropped and the UI stays 60fps responsive.

### `P-2` — In-RAM Thumbnail Downscaling (`apps/ribbon-ui/src/state.rs`)
- **Bottleneck:** `load_image_preview_and_dims` uploads full original resolution bitmaps (`4000×3000` ≈ `48 MiB` per image; `~144 MiB` across Cover + Stego + Heatmap in `Analyze`) to Slint just to draw inside `168×132` preview boxes.
- **Plan:** Downscale decoded PNG/JPEG UI preview bitmaps strictly in RAM (box/bilinear filter) to a maximum `640px` longest edge before building `SharedPixelBuffer`, reducing GUI RAM/VRAM by `10–40×` on high-res photos while leaving full-resolution images intact for stego encode/extract/eval.

### `P-3` — `O(1)` Sliding Prefix-Sum Blur & `f32` Costs in HILL (`crates/ribbon-core/src/carrier/hill.rs`)
- **Bottleneck:** `separable_box_blur` executes nested `-7..=7` clamped inner loops per pixel sequentially across R, G, and B channels while allocating multiple full-frame `Vec<f64>`s.
- **Plan:** Replace `separable_box_blur` with a branch-free `O(1)`-per-pixel sliding/prefix-sum blur, reuse 2 scratch buffers across channels, compute in `f32`, and parallelize R/G/B with `std::thread::scope` (`~8–15×` speedup + ~2× lower HILL RAM).

### `P-4` — `f32` Viterbi DP & Bounded-Memory Checkpointed STC (`crates/ribbon-core/src/carrier/stc.rs`)
- **Bottleneck:** `stc_embed_h7` and `stc_embed_h10` use `f64` DP arrays and allocate monolithic backtrace buffers (`path = vec![0u128; n]` for `h=7`; `[u128; 8]` = `128 B × n` for `h=10`, exceeding `~790 MiB` on 1080p and `>3 GiB` on 4K PNGs).
- **Plan:** Convert Viterbi DP state costs to `f32` for 2× tighter L1 cache residency, and replace full-frame backtrace storage with checkpointed / divide-and-conquer linear-space Viterbi traceback so HD/4K `PNG v3` (`h=10`) embedding caps traceback memory to a few megabytes while producing bit-identical stego outputs.

### `P-5` — `u32` Coordinate Pools & Fast Pre-`oxipng` Encoding (`crates/ribbon-core/src/{carrier/png.rs,crypto/scatter.rs,pipeline.rs}`)
- **Bottleneck:** Shuffled coordinate pools store `Vec<usize>` (`8 B` per channel on 64-bit Windows), and `encode_and_optimize_png` runs slow default zlib compression inside `png::Encoder` right before `oxipng` re-compresses IDAT.
- **Plan:** Switch Region 2/3 PNG/JPEG coordinate vectors where safe to `u32` (halving coordinate-pool memory while supporting up to `4.29B` channels and keeping deterministic `ChaCha20` indices identical) and configure `png::Encoder` with `png::Compression::Fast` prior to `oxipng` (skipping redundant `oxipng` passes cleanly when `oxipng_preset == 0` while preserving in-memory pixel-identity verification).

### `P-6` — Concurrent `ribbon-eval` Metric Execution (`crates/ribbon-eval/src/report.rs`)
- **Bottleneck:** `compute_psnr_rgb`, `compute_ssim`, `compute_chi_square_pov` (cover & stego), and `compute_rs_analysis` (cover & stego) run serially on a single core.
- **Plan:** Execute those 6 independent read-only analyses concurrently via `std::thread::scope` (zero new crate dependencies), cutting `Analyze` and `ribbon-cli eval` latency by `~2–3×` on multi-core CPUs.

---

## 4. Workstream 3 — Casual & "For Fun" UI/UX Optimizations (`FUN-1`–`FUN-6`)

### `FUN-1` — Cozy Mode vs. Pro / Lab Mode (`theme.slint`, `portable.rs`, `app.slint`, `hide.slint`, `extract.slint`, `settings.slint`)
- **Problem:** Non-technical users can be intimidated by `Zstd`, `bpnzAC`, `HILL+STC`, `cipher B`, and forensic metric terminology when they just want to hide a fun note or photo keepsake.
- **Plan:**
  - Add `in-out property <bool> simple-mode: true;` to `RibbonTheme` & `PortableSettings` (with a clean **Experience Mode: Cozy (Simple) / Pro Lab** switch in `Settings` and sidebar toggle).
  - Under Cozy Mode (superseded cleanly whenever `discreet-mode` is ON):
    - Friendly tab labels (`Wrap Secret`, `Open Picture`, `Look Inside` / optional `Analyze` visibility, `Customize`, `Guide & About`).
    - Friendly fit gauge wording (`"Lots of room in this picture"`, `"Getting snug — still safe"`, `"Very tight fit — try a bigger picture"` instead of raw `0.0390 bpp (1185 cipher B)`).
    - Tuck advanced Zstd effort, decompression bomb cap, `oxipng` preset, and cascade toggles cleanly behind Pro / Lab Mode inside Settings while keeping safe defaults active underneath.

### `FUN-2` — Built-in "Write a Quick Secret Note..." In-RAM Composer (`hide.slint`, `extract.slint`, `state.rs`, `main.rs`, `worker.rs`)
- **Problem:** Creating a `.txt` file on disk just to hide a short message (and having to delete it afterward) creates friction and leaves traces.
- **Plan:**
  - Upgrade the Hide queue and Vault editor from bare `PathBuf`s to a small `PackSource` enum (`DiskFile(PathBuf)` or `MemoryNote { name: String, content: Zeroizing<String> }`).
  - Add **"Write a Note..."** inside `Hide` (and inside unlocked `Vault` alongside `Add Files...`) opening a clean stationery modal (`Note filename` e.g. `secret-note.txt` + multiline `TextEdit`) that adds the note strictly in RAM and packs/re-packs straight into the image with **zero temporary `.txt` files written to disk**.

### `FUN-3` — 3 Friendly Quality Presets & "Surprise Me!" Theme Dice (`hide.slint`, `settings.slint`, `main.rs`)
- **Plan:**
  - Inside `Hide` (shown cleanly in Cozy Mode for PNG covers), add 3 compact preset pills syncing `png_mode`: **Quick Wrap** (`PNG v1`), **Balanced** (`PNG v2` HILL+STC), and **Extra Sneaky** (`PNG v3` HILL+STC). (Baseline JPEG continues using UERD+STC automatically.)
  - Inside Settings' **Paper & Ink Theme Studio**, add a **"Surprise Me!"** dice button that cycles curated aesthetic `(theme_id, accent_id, pattern_id)` combinations in one click (automatically turning off `discreet_mode` if user clicks it).

### `FUN-4` — Playful Keepsake Copy & Uniform Clean-Image Tease (`portable.rs`, `worker.rs`, `settings.slint`)
- **Plan:**
  - Add `playful_copy: bool` (default `true` when Cozy Mode is active, customizable in Settings) controlling unlock/failure banner phrasing:
    - Unlocked example: `"Ribbon untied! Found 3 secret keepsake(s) tucked inside."` vs. `"Ribbon untied — authenticated 3 secret file(s) strictly in RAM."`
    - Uniform failed unlock / clean-image message: `"That knot won't budge — wrong secret word, or maybe this is just an ordinary picture."` (keeping clean images and wrong passphrases **100% indistinguishable** in timing, cooldown, card shake, and wording).

### `FUN-5` — Post-Hide "Show in Folder" Button & Visual "Safe to Share" Cheat-Sheet (`hide.slint`, `extract.slint`, `main.rs`)
- **Plan:**
  - Add a clickable **"Show in Folder"** button inside the green success banner after packing or re-packing (remembering `last_saved_output_path` and opening Windows Explorer cleanly via `explorer.exe /select,"<path>"`).
  - Add a collapsible/compact **"How to Share Without Breaking Your Secret"** pill strip on Hide success:
    - Green (`Safe`): USB drive, ZIP archive, Email attachment, Cloud Drive (`Google Drive` / `OneDrive`), Telegram *File*.
    - Red (`Compresses & Breaks`): Discord image paste, WhatsApp photo, Messenger, Instagram / X.

### `FUN-6` — Zero-Disk "Try a Demo Keepsake!" 10-Second Playground (`onboarding.slint`, `extract.slint`, `about.slint`, `state.rs`, `worker.rs`, `main.rs`)
- **Plan:**
  - Add a **"Try a Demo Picture"** button on Onboarding, `Vault / Open` (when empty), and `About`.
  - Generates an in-RAM procedural `220×220` pastel `Flower Ribbon` postcard PNG containing 2 sample keepsakes (`welcome-note.txt` + `mini-flower.png`) encrypted with passphrase `"ribbon"` (`KdfParams::production()` on a background thread with `InMemory` container support in `worker.rs` — **zero files written to disk**).
  - Loads that in-RAM stego image straight into the `Vault / Open` locked prompt (`"(Demo Keepsake in RAM — Hint: passphrase is \"ribbon\")"`) so users can unlock, preview PNG & text inside the Keepsake Drawer, add/remove notes, and experience everything in 10 seconds.

---

## 5. Candidate Target File Map (Alpha 2.3)

- `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `scripts/package-portable.ps1` — Version bump to `0.1.0-alpha.2.3`.
- `MODIFIED`: `crates/ribbon-core/src/carrier/{hill,stc,png,jpeg}.rs`, `crypto/scatter.rs`, `pipeline.rs` — `P-3`, `P-4`, `P-5` + public `hide_vault_sources_to_file` helper or slice support for `MemoryNote` entries.
- `MODIFIED`: `crates/ribbon-eval/src/report.rs` — `P-6` parallel evaluation metrics.
- `MODIFIED`: `apps/ribbon-ui/src/{portable,state,worker,main}.rs` — `P-1`, `P-2`, `FUN-1`–`FUN-6` (`PackSource`, async budget, `640px` thumbnails, procedural demo keepsake in RAM, `"Show in Folder"`, `"Surprise Me!"` theme picker, `simple_mode` & `playful_copy`).
- `MODIFIED`: `apps/ribbon-ui/ui/{app,theme}.slint`, `ui/views/{onboarding,hide,extract,settings,about}.slint` — `A2.3-01` `"Show on startup"` label sizing, Cozy vs. Pro labels, inline Quick Note modal, 3 Hide quality pills, Sharing cheat-sheet card, Demo playground button, and `0.1.0-alpha.2.3` strings.
- `MODIFIED`: `docs/plans/{alpha-2.3-onboarding-fix,README}.md`, `CODEMAP.md`, `README.md`, `LOG.md`.

---

## 6. Verification & Exit Criteria (When Approved & Implemented)

- [x] `cargo clippy --workspace --all-targets -- -D warnings` passes (`0` warnings, default + `--features experimental-cascade`).
- [x] `cargo test --workspace` and `cargo test --workspace --features experimental-cascade` pass with `0` failures, including new automated tests covering:
  - Bounded-memory checkpointed STC (`h=7` & `h=10`) exact decoding & distortion parity (`P-4`).
  - `640px` thumbnail downscaling on PNG/JPEG previews (`P-2`).
  - `PackSource::MemoryNote` zero-disk vault packing & procedural Demo Keepsake PNG round-trip (`FUN-2`, `FUN-6`).
  - Cross-compatibility with existing Alpha 1 / Alpha 2 PNG & Baseline JPEG containers (`P-3`, `P-4`, `P-5`).
- [x] Quick timing/memory verification confirms faster `HILL`/`STC`/`ribbon-eval` throughput with PSNR/SSIM parity (`P-3`, `P-4`, `P-6`).
- [x] `.\scripts\package-portable.ps1` produces `dist/flower-ribbon-v0.1.0-alpha.2.3-win64-portable.zip` + matching `SHA256SUMS.txt` with zero VC++ redistributables (`dumpbin /dependents`).
- [x] Live `ribbon-ui.exe` smoke test confirms clean launch/exit with zero disk residue (`SMOKE_NORMAL_ALIVE=True`, `SMOKE_JPEG_ALIVE=True`).
- [ ] Manual interactive desktop review by user (Cozy/Pro toggle visuals, Quick Note composer typing, `"Surprise Me!"` swatches, `"ribbon"` Demo Keepsake flow, and clickable `"Show on startup"` text hit-target at `840px`–`1020px`).
