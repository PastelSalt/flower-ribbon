# Activity Log

## 📝 Entry Template (Copy & Paste for Future Updates)

```markdown
### `[YYYY-MM-DD HH:MM PHT]` — <Short Action Title>
* **Author / Contributor:** <Name / GitHub Handle>
* **Category:** `<Feat | Fix | Update | Style | Refactor | Test | Docs | Chore>`
* **Summary:** <1–2 concise sentences explaining what was done and why.>
* **Files Changed:**
  * `ADDED`: `/path/to/new-file.js` — <Brief purpose>
  * `MODIFIED`: `/path/to/existing-file.js` — <Brief edit of summary>
  * `DELETED`: `/path/to/removed-file.js` — <Reason for removal>
* **Branch / Commit Ref:** `<branch-name>` (`<short-commit-hash or PR #>`)
```

## Entries

### `[2026-12-14 18:01 PHT]` — Initial Codebase Audit & Documentation Cleanup
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Audited the initial repository contents and cleaned up copy-pasted Markdown formatting in `PROJECT-SPECS.md` (restoring tables, lists, delimiters, slashes, and aligning Section 7.B's JPEG carrier phase label with Section 12 Phase 5), while populating `README.md`, `CODEMAP.md`, and `LOG.md` to reflect the current pre-implementation state per `INSTRUCTIONS.md`. Verified `rustc`/`cargo` are not yet installed on `PATH` and no Git repository is initialized yet.
* **Files Changed:**
  * `MODIFIED`: `PROJECT-SPECS.md` — Restored GitHub-Flavored Markdown tables, lists, bold labels, stripped symbols (`/`/`||`/`<T>`), and fixed Section 7.B Phase 4 → Phase 5 mismatch.
  * `MODIFIED`: `README.md` — Populated accurate pre-implementation project overview, status, documentation table, and Phase 0 prerequisites.
  * `MODIFIED`: `CODEMAP.md` — Documented current root file layout and responsibilities.
  * `MODIFIED`: `LOG.md` — Added `# Activity Log` heading, preserved entry template, and recorded this initial audit/cleanup entry.
* **Branch / Commit Ref:** `N/A` (`not yet a Git repository`)


### `[2026-12-14 18:09 PHT]` — Deep Research Report & Specification Refinement
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Conducted deep research on verified Rust crates (MSRV/Edition 2024), deterministic `ChaCha20` Fisher-Yates scattering, steganographic desynchronization failure modes (Region 1 invariant geometry ordering, HILL + STC, JPEG outward-only header + UERD Wet-Paper STC), classical steganalysis metrics, and Windows security hygiene; documented findings in `docs/RESEARCH.md` and updated `PROJECT-SPECS.md`, `CODEMAP.md`, and `README.md`.
* **Files Changed:**
  * `ADDED`: `docs/RESEARCH.md` — Comprehensive deep research report with verified crate versions, exact formulas, architectural resolutions, and spec traceability.
  * `MODIFIED`: `PROJECT-SPECS.md` — Pinned `secrecy` `0.10.3` and support crates, pinned 5 BLAKE3 contexts and `carrier_type_id`, added `embedding_mode` at manifest offset `245`, resolved Region 1/HILL/JPEG desync issues via `carrier/stc.rs`, added Chi-Square/RS checks, Stealth Budget thresholds, `oxipng` safeguards, and Windows sanitization details.
  * `MODIFIED`: `CODEMAP.md` — Added `docs/RESEARCH.md` to structure tree and file responsibilities table.
  * `MODIFIED`: `README.md` — Added `docs/RESEARCH.md` link to Repository Documentation table.
* **Branch / Commit Ref:** `N/A` (`not yet a Git repository`)


### `[2026-12-14 18:20 PHT]` — Modularized Phase Plans (v1) & Environment Audit
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Created modularized v1 implementation plans (`docs/plans/README.md` and `phase-0` through `phase-6`), audited the local Windows environment (`winget` and `git 2.56.1` present; `rustc`/`cargo` and Visual Studio C++ Build Tools missing), and updated `CODEMAP.md` and `README.md`.
* **Files Changed:**
  * `ADDED`: `docs/plans/README.md` — Master index and v1 versioning baseline for all phases.
  * `ADDED`: `docs/plans/phase-0-feasibility.md` — Phase 0 plan (workspace skeleton, Cargo pins, Phase 0 docs).
  * `ADDED`: `docs/plans/phase-1-core-engine.md` — Phase 1 plan (`ribbon-core`: crypto, codec, format, sanitize, error).
  * `ADDED`: `docs/plans/phase-2-png-v1-eval.md` — Phase 2 plan (PNG v1 ±1 LSB + `oxipng`, pipeline, `ribbon-eval`).
  * `ADDED`: `docs/plans/phase-3-cli-fault-suite.md` — Phase 3 plan (`ribbon-cli` + negative security fault matrix).
  * `ADDED`: `docs/plans/phase-4-native-gui.md` — Phase 4 plan (Slint `1.19` native Windows GUI, v1.0 milestone).
  * `ADDED`: `docs/plans/phase-5-jpeg-adaptive-png.md` — Phase 5 plan (`carrier/stc.rs`, PNG v2 HILL+STC, Baseline JPEG UERD+Wet-Paper STC).
  * `ADDED`: `docs/plans/phase-6-experimental-backlog.md` — Phase 6 plan (PNG v3 $h=10$, `aegis` cascade, quarantined `ascon`, OpenZL R&D).
  * `MODIFIED`: `CODEMAP.md` — Indexed `docs/plans/` and all 8 plan documents.
  * `MODIFIED`: `README.md` — Linked `docs/plans/README.md` in the Repository Documentation table.
* **Branch / Commit Ref:** `N/A` (`not yet a Git repository`)


### `[2026-12-14 18:56 PHT]` — Stage Local Test Samples & Secret Payload
* **Author / Contributor:** PastelSalt
* **Category:** `Chore`
* **Summary:** Staged user-supplied Baseline (`SOF0`) JPEG cover images (`sample-1..3.jpg`), lossless 24bpp RGB PNG conversions (`sample-1..3.png`), and UTF-8 CJK test payload (`艦上LOYALTY.txt`, 1,827 bytes) under `samples/` for upcoming PNG and JPEG benchmark/integration testing, and updated `CODEMAP.md`.
* **Files Changed:**
  * `ADDED`: `samples/sample-1.jpg`, `samples/sample-2.jpg`, `samples/sample-3.jpg` — Original Baseline (`SOF0`) JPEG cover images.
  * `ADDED`: `samples/sample-1.png`, `samples/sample-2.png`, `samples/sample-3.png` — 8-bit 24bpp RGB non-interlaced PNG conversions for Phases 2–5.
  * `ADDED`: `samples/payload/艦上LOYALTY.txt` — Copied test payload (`1,827` bytes, 17-byte UTF-8 filename).
  * `MODIFIED`: `CODEMAP.md` — Indexed `samples/` directory and fixtures (marked to be gitignored in Phase 0).
* **Branch / Commit Ref:** `N/A` (`not yet a Git repository`)


### `[2026-12-14 18:59 PHT]` — Pre-Phase-0 Final Audit & Documentation Sync
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Completed a full pre-Phase-0 audit across all 13 Markdown documents (`0` broken relative links), verified exact 256-byte contiguous manifest offsets in `PROJECT-SPECS.md`, confirmed `windows-sys` `0.101.0`, Rust `1.100.1`, and VS Build Tools `2026` readiness, and applied final polish updates to `README.md`, `phase-0-feasibility.md`, and `phase-2-png-v1-eval.md`.
* **Files Changed:**
  * `MODIFIED`: `README.md` — Updated Prerequisites section to reflect verified Rust `1.100.1` and VS Build Tools `2026` environment.
  * `MODIFIED`: `docs/plans/phase-0-feasibility.md` — Recorded user-approved Phase 0 decisions (`git init -b main`, `/samples` in `.gitignore`, `resolver = "3"`, `license = "MIT OR Apache-2.0"`).
  * `MODIFIED`: `docs/plans/phase-2-png-v1-eval.md` — Pinned exact 10-byte `K_boot` IKM serialization and defensive Region 3 length/capacity bounds check before allocation.
* **Branch / Commit Ref:** `N/A` (`not yet a Git repository`)


### `[2026-12-14 19:20 PHT]` — Phase 0: Workspace Scaffold, Dependency Verification & Baseline Docs
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Initialized the Git repository on `main` (initial docs commit `aad8119`), scaffolded the 4-member Cargo workspace (`ribbon-core`, `ribbon-eval`, `ribbon-cli`, `ribbon-ui`) with pinned Rust 1.88+ dependencies and hardened release settings, authored `docs/{architecture,threat-model,limitations}.md`, and verified clean builds, zero clippy warnings, passing smoke tests, zero UI dependencies in `ribbon-core`, and `renderer-femtovg` in `ribbon-ui`.
* **Files Changed:**
  * `ADDED`: `.gitignore`, `.cargo/config.toml`, `Cargo.toml`, `Cargo.lock` — Git ignore rules (`/target`, `/samples`), path-remapping, and 4-member workspace manifest (`resolver = "3"`, `edition = "2024"`, `license = "MIT OR Apache-2.0"`).
  * `ADDED`: `crates/ribbon-core/{Cargo.toml,src/lib.rs}` — UI-free core library stub verifying all 12 pinned core dependencies.
  * `ADDED`: `crates/ribbon-eval/{Cargo.toml,src/lib.rs}` — Evaluation library stub linked to `ribbon-core`, `blake3`, `png`, and `image`.
  * `ADDED`: `apps/ribbon-cli/{Cargo.toml,src/main.rs}` — CLI binary stub.
  * `ADDED`: `apps/ribbon-ui/{Cargo.toml,build.rs,src/main.rs,ui/app.slint}` — Slint `1.19` (`renderer-femtovg`) native Windows GUI stub with `backdrop-blur` card.
  * `ADDED`: `docs/architecture.md`, `docs/threat-model.md`, `docs/limitations.md` — Foundational Phase 0 architecture, threat model, and variant/limitation docs.
  * `MODIFIED`: `docs/plans/phase-0-feasibility.md`, `docs/plans/README.md`, `CODEMAP.md`, `README.md` — Marked Phase 0 completed and updated codebase index/README build instructions.
* **Validation:** `cargo check --workspace` (exit `0`, `2.79s`), `cargo clippy --workspace --all-targets -- -D warnings` (exit `0`, `19.40s`), `cargo test --workspace` (exit `0`, `4` passed, `0` failed), `cargo tree -p ribbon-core --depth 1` (zero UI deps), `cargo tree -p ribbon-ui -e features -i slint --depth 1` (`renderer-femtovg` active).
* **Branch / Commit Ref:** `main` (`Phase 0 commit`)


### `[2026-12-14 19:27 PHT]` — Phase 1: Core Engine (`ribbon-core`)
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Implemented the complete `ribbon-core` foundational engine (`error.rs`, `crypto/{mem,kdf,scatter,aead}.rs`, `codec/mod.rs`, `format/{mod,sanitize}.rs`), verified all 15 `ribbon-core` unit tests and full workspace lint/test suite, and updated maintained documentation.
* **Files Changed:**
  * `ADDED`: `crates/ribbon-core/src/error.rs` — Typed, non-leaking `RibbonError` enum (`AuthenticationFailed` uniform oracle-free error).
  * `ADDED`: `crates/ribbon-core/src/crypto/{mod,mem,kdf,scatter,aead}.rs` — `LockedKey<N>` (`VirtualLock` + `zeroize`), Argon2id (`128 MiB`, `t=3`, `p=4`), 5 BLAKE3 contexts, deterministic `ChaCha20` Fisher-Yates shuffler, `CipherSuite` + XChaCha20-Poly1305 manifest/payload AEAD.
  * `ADDED`: `crates/ribbon-core/src/codec/mod.rs` — Adaptive Zstd (`level 9` default) exact-size rule and hard byte-limit decompression bomb protection.
  * `ADDED`: `crates/ribbon-core/src/format/{mod,sanitize}.rs` — 40B `BootstrapBlock`, 256B LE `Manifest` (`embedding_mode` at `245`, zero-padding checks), AAD builders, and Windows/POSIX filename sanitizer.
  * `MODIFIED`: `crates/ribbon-core/src/lib.rs`, `docs/plans/phase-1-core-engine.md`, `docs/plans/README.md`, `CODEMAP.md`, `README.md` — Exported new modules and updated Phase 1 status/docs.
* **Validation:** `cargo test -p ribbon-core` (`15 passed; 0 failed`), `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings), `cargo test --workspace` (`18 passed; 0 failed`), `cargo tree -p ribbon-core --depth 1` (zero UI dependencies).
* **Branch / Commit Ref:** `main` (`Phase 1 commit`)


### `[2026-12-14 19:39 PHT]` — Phase 2: PNG v1 Carrier, Pipeline & Quantitative Evaluation
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Implemented the PNG v1 carrier (`carrier/{mod,png}.rs`), end-to-end atomic pipeline (`pipeline.rs`), and full `ribbon-eval` metrics suite (`psnr.rs`, `ssim.rs`, `steganalysis.rs`, `report.rs`), verified bit-exact BLAKE3 round-trips and zero pixel drift across `oxipng`, and benchmarked `samples/sample-1..3.png` with `samples/payload/艦上LOYALTY.txt`.
* **Files Changed:**
  * `ADDED`: `crates/ribbon-core/src/carrier/{mod,png}.rs` — Strict 8-bit RGB/RGBA validation, `K_boot` invariant Region 1, `K_scatter` ±1 LSB matching, all 8 `oxipng` preservation options + re-parse verification.
  * `ADDED`: `crates/ribbon-core/src/pipeline.rs` — In-memory and atomic `NamedTempFile` hide/extract PNG pipeline with pre-allocation Region 3 bounds checking.
  * `ADDED`: `crates/ribbon-eval/src/{psnr,ssim,steganalysis,report}.rs` — RGB PSNR, 11×11 Gaussian SSIM, Chi-Square PoV, RS Steganalysis, peak RSS, and round-trip benchmark report.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `crates/ribbon-core/src/lib.rs`, `crates/ribbon-eval/{Cargo.toml,src/lib.rs}`, `docs/plans/{README,phase-2-png-v1-eval}.md`, `CODEMAP.md`, `README.md` — Wired modules, cleaned `image` workspace dep, and updated Phase 2 status/docs.
* **Validation:** `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings), `cargo test --workspace` (`29 passed; 0 failed`). Real-sample benchmarks (`艦上LOYALTY.txt`, `1,827` B): `sample-1.png` (`466×659`, `bpp=0.0326`, `mod=0.544%`, `PSNR=70.78 dB`, `SSIM=0.999975`, `RS_p=0.0042->0.0041`, `-33.34%` size via `oxipng`); `sample-2.png` (`736×736`, `bpp=0.0185`, `mod=0.303%`, `PSNR=73.32 dB`, `SSIM=0.999985`, `RS_p=0.0046->0.0043`, `-41.29%` size); `sample-3.png` (`736×736`, `bpp=0.0185`, `mod=0.302%`, `PSNR=73.34 dB`, `SSIM=0.999987`, `RS_p=0.1337->0.1316`, `-31.48%` size).
* **Branch / Commit Ref:** `main` (`Phase 2 commit`)


### `[2026-12-14 19:49 PHT]` — Phase 3: Headless CLI (`ribbon-cli`) & Automated Fault Suite
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Implemented the full `apps/ribbon-cli` binary (`inspect`, `hide`, `extract`, `eval` with JSON support and non-echo/env/file password acquisition) and the cross-crate integration & negative fault matrix (`tests/roundtrip_png.rs`, `tests/fault_matrix.rs`), plus added `[profile.dev.package.*]` optimization for fast Argon2id/crypto test runs.
* **Files Changed:**
  * `ADDED`: `apps/ribbon-cli/src/{commands,password}.rs`, `tests/{roundtrip_png,fault_matrix}.rs` — CLI subcommands, secure password prompts, end-to-end round-trips, and 6-category negative fault tests.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `apps/ribbon-cli/{Cargo.toml,src/main.rs}` — Added `clap 4.6`, `rpassword 7.5`, `serde`, `serde_json`, dev crypto `opt-level = 3`, and `[[test]]` mappings.
  * `MODIFIED`: `docs/plans/{README,phase-3-cli-fault-suite}.md`, `CODEMAP.md`, `README.md` — Documented CLI usage, `tests/` suites, and Phase 3 completion.
* **Validation:** `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings, `20.41s`), `cargo test --workspace` (`37 passed; 0 failed`: `1` `ribbon-cli`, `5` `fault_matrix`, `3` `roundtrip_png`, `20` `ribbon-core`, `7` `ribbon-eval`, `1` `ribbon-ui`), `cargo run -p ribbon-cli -- --help` (exit `0`).
* **Branch / Commit Ref:** `main` (`Phase 3 commit`)


### `[2026-12-14 20:11 PHT]` — Phase 4: Native Windows GUI (`ribbon-ui`, v1.0 Core Milestone)
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Built the native Windows `x86_64` desktop application in `apps/ribbon-ui` using Slint `1.19` (`renderer-femtovg` + `backdrop-blur`) and `rfd` `0.17.2`, featuring 5 modular views (`Hide`, `Extract`, `Analyze`, `Settings`, `About` with `AboutSlint`), live Stealth Budget Meter, password strength indicator, and non-blocking background worker threads; verified full release build (`13,025,280` bytes) and `39` passing workspace tests.
* **Files Changed:**
  * `ADDED`: `apps/ribbon-ui/src/{state,worker}.rs`, `apps/ribbon-ui/ui/{theme.slint,components/{flower_mark,widgets}.slint,views/{hide,extract,analyze,settings,about}.slint}` — UI theme, components, 5 views, live budget/preview state, and background workers.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `apps/ribbon-ui/{Cargo.toml,src/main.rs,ui/app.slint}` — Added `rfd 0.17.2`, wired Slint callbacks, file dialogs, and zeroizing password handling.
  * `MODIFIED`: `docs/plans/{README,phase-4-native-gui}.md`, `CODEMAP.md`, `README.md` — Marked v1.0 Core Milestone (Phases 0–4) complete and updated codebase index/README.
* **Validation:** `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings, `16.87s`), `cargo test --workspace` (`39 passed; 0 failed`: `1` `ribbon-cli`, `5` `fault_matrix`, `3` `roundtrip_png`, `20` `ribbon-core`, `7` `ribbon-eval`, `3` `ribbon-ui`), `cargo build -p ribbon-ui --release` (exit `0`, `target\release\ribbon-ui.exe` = `13,025,280` bytes).
* **Branch / Commit Ref:** `main` (`Phase 4 commit`)



### `[2026-12-14 20:30 PHT]` — Phase 5: Shared STC Solver, Adaptive PNG v2 (HILL) & Baseline JPEG Carrier
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Implemented the shared pure-Rust Syndrome-Trellis Codes (`h = 7`) Viterbi solver (`carrier/stc.rs`), pure-Rust HILL spatial distortion cost engine (`carrier/hill.rs`) for PNG v2 (`PngV2HillStc7`), and Baseline (`SOF0`) JPEG carrier (`carrier/jpeg.rs`) using `dct-io 0.1.1` with outward-only `K_boot` header + UERD + Wet-Paper STC `h = 7` and same-category non-shrinkage AC flips; wired auto-detection, CLI `--mode png-v1|png-v2`, Slint GUI toggles/`bpnzAC` budget meter, `ribbon-eval` JPEG reporting, and benchmark/integration tests.
* **Files Changed:**
  * `ADDED`: `crates/ribbon-core/src/carrier/stc.rs` — Pure-Rust Syndrome-Trellis Codes (`h = 7`, wet-paper `f64::INFINITY` aware, LSB bit helpers).
  * `ADDED`: `crates/ribbon-core/src/carrier/hill.rs` — Pure-Rust HILL spatial distortion cost map (`3x3` high-pass, `3x3`/`15x15` low-pass).
  * `ADDED`: `crates/ribbon-core/src/carrier/jpeg.rs` — Baseline (`SOF0`) JPEG carrier (`dct-io 0.1.1`) rejecting `SOF2`/non-baseline, `K_boot` header + UERD + Wet-Paper STC `h = 7` over the 63-AC luminance lattice with same-category non-shrinkage flips (`|AC| >= 2`).
  * `ADDED`: `tests/roundtrip_jpeg.rs`, `tests/bench_v1_vs_v2.rs` — Baseline JPEG round-trip/SOF2-rejection integration tests and side-by-side PNG v1 vs. PNG v2 + JPEG real-sample benchmark suite.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `crates/ribbon-core/Cargo.toml` — Added `dct-io = "0.1.1"`.
  * `MODIFIED`: `crates/ribbon-core/src/carrier/{mod,png}.rs`, `crates/ribbon-core/src/pipeline.rs` — Added PNG v2 (`embed_bytes_hill_stc`), `evaluate_budget`, `evaluate_jpeg_budget` (`bpnzAC`), JPEG hide/extract pipelines, and format auto-detection.
  * `MODIFIED`: `crates/ribbon-eval/src/report.rs` — Added `JpegEvalReport`, `evaluate_jpeg_roundtrip`, and `extract_app_segments`.
  * `MODIFIED`: `apps/ribbon-cli/{Cargo.toml,src/commands.rs}` — Added `--mode png-v1|png-v2`, PNG/JPEG auto-detection in `inspect`/`hide`/`extract`/`eval`, and `roundtrip_jpeg` / `bench_v1_vs_v2` `[[test]]` entries.
  * `MODIFIED`: `apps/ribbon-ui/{ui/{app,components/widgets,views/{hide,extract,analyze,settings}}.slint,src/{state,worker,main}.rs}` — Integrated PNG v2 Settings toggle, Baseline JPEG file pickers, `bpnzAC` budget meter, and background evaluation.
  * `MODIFIED`: `docs/plans/{README,phase-5-jpeg-adaptive-png}.md`, `CODEMAP.md`, `README.md`, `LOG.md` — Marked Phase 5 complete and synced documentation and benchmarks.
* **Validation:** `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings, `30.49s`), `cargo test --workspace -- --nocapture` (`48 passed; 0 failed`: `1` `ribbon-cli`, `1` `bench_v1_vs_v2`, `5` `fault_matrix`, `2` `roundtrip_jpeg`, `3` `roundtrip_png`, `26` `ribbon-core`, `7` `ribbon-eval`, `3` `ribbon-ui`), `cargo tree -p ribbon-core --depth 1` (zero UI deps, `dct-io v0.1.1` linked).
* **Benchmarks (`samples/payload/艦上LOYALTY.txt`, `1,827` B):**
  * `sample-1.png (466x659)`: `v1 [PSNR=70.74dB SSIM=0.999976 mod=0.548% RS=0.0042 enc=3969ms] vs v2 [PSNR=72.96dB SSIM=0.999993 mod=0.329% RS=0.0043 enc=13739ms]`
  * `sample-2.png (736x736)`: `v1 [PSNR=73.29dB SSIM=0.999985 mod=0.305% RS=0.0046 enc=7879ms] vs v2 [PSNR=76.28dB SSIM=0.999996 mod=0.153% RS=0.0043 enc=29746ms]`
  * `sample-3.png (736x736)`: `v1 [PSNR=73.21dB SSIM=0.999986 mod=0.310% RS=0.1317 enc=6526ms] vs v2 [PSNR=75.80dB SSIM=0.999996 mod=0.171% RS=0.1331 enc=25544ms]`
  * `sample-1.jpg (466x659)`: `cover=48433B stego=48427B (-0.01%), bpnzAC=0.2915 (Red), mod=9.851% (3275/33245 dry ACs), APP_ok=true, enc=3499ms dec=1834ms`
  * `sample-2.jpg (736x736)`: `cover=60591B stego=60594B (+0.00%), bpnzAC=0.2323 (Red), mod=7.517% (3107/41331 dry ACs), APP_ok=true, enc=6200ms dec=4040ms`
  * `sample-3.jpg (736x736)`: `cover=105305B stego=105306B (+0.00%), bpnzAC=0.1237 (Yellow), mod=4.297% (3051/71007 dry ACs), APP_ok=true, enc=7681ms dec=3042ms`
* **Branch / Commit Ref:** `main` (`Phase 5 commit`)



### `[2026-12-14 21:08 PHT]` — Phase 6: Experimental Backlog (`PNG v3 h=10`, Opt-In `AEGIS-256` Cascade, Quarantined `Ascon`, Benchmarks)
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Implemented Phase 6 strictly behind opt-in modes and Cargo feature flags without impacting default v1.0/v1.1 builds: extended `carrier/stc.rs` with constraint height `h = 10` (`stc_embed_h10`/`stc_extract_h10`, PNG v3 `PngV3HillStc10`) and double-layered ternary `±1` STC (`stc_embed_ternary_pm1_h7`), added feature-gated `aegis 0.9.8` (`pure-rust`, resolved `0.9.22`) two-pass randomized cascade AEAD (`0x02` XChaCha20→AEGIS-256, `0x03` AEGIS-256→XChaCha20), isolated quarantined `research-ascon` (`ascon-aead 0.6.1`) benchmark wrapper, wired CLI/GUI settings, and documented release benchmarks and MSVC toolchain findings in `docs/benchmarks-phase6.md`.
* **Toolchain Findings Recorded:**
  * On Windows MSVC without `clang-cl.exe`, `aegis`'s build script fails C compilation via `prefer_clang_cl_over_msvc(true)`; configured `aegis` with `pure-rust` so `--features experimental-cascade` builds cleanly with MSVC Build Tools alone.
  * `ascon-aead128 0.1.1` fails to compile against resolved `ascon 0.5.0`; switched quarantined `research-ascon` to `ascon-aead 0.6.1` (`AsconAead128`, NIST SP 800-232).
* **Files Changed:**
  * `ADDED`: `crates/ribbon-core/src/crypto/research_ascon.rs`, `tests/experimental_cascade.rs`, `docs/benchmarks-phase6.md` — Quarantined Ascon benchmark wrapper, Phase 6 cascade/v3 integration & release benchmark suite, and empirical benchmark report.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `crates/ribbon-core/Cargo.toml`, `crates/ribbon-eval/Cargo.toml`, `apps/ribbon-cli/Cargo.toml`, `apps/ribbon-ui/Cargo.toml` — Added optional `aegis` / `ascon-aead` workspace dependencies and `experimental-cascade` / `research-ascon` feature gates.
  * `MODIFIED`: `crates/ribbon-core/src/carrier/{stc,png}.rs`, `crates/ribbon-core/src/crypto/{mod,aead}.rs`, `crates/ribbon-core/src/format/mod.rs`, `crates/ribbon-core/src/pipeline.rs` — Added `STC h=10`, ternary `±1` STC, PNG v3, cascade cipher suites (`0x02`/`0x03`) with exact per-suite nonce padding checks, and feature-gated dispatch.
  * `MODIFIED`: `apps/ribbon-cli/src/commands.rs`, `apps/ribbon-ui/{ui/{app,views/settings}.slint,src/{main,state,worker}.rs}` — Added `--mode png-v3`, `--experimental-cascade`, PNG mode ComboBox selector, and feature-gated cascade toggle/budget overhead.
  * `MODIFIED`: `docs/plans/{README,phase-6-experimental-backlog}.md`, `CODEMAP.md`, `README.md`, `LOG.md` — Marked Phase 6 complete and synced repository documentation.
* **Validation:** `cargo tree -p ribbon-core --depth 1` (zero UI/`aegis`/`ascon-aead` default deps); default `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings) & `cargo test --workspace` (`51 passed; 0 failed; 1 ignored` release benchmark); cascade `cargo clippy --workspace --all-targets --features experimental-cascade -- -D warnings` (`0` warnings) & `cargo test --workspace --features experimental-cascade` (`53 passed; 0 failed; 1 ignored`); core all-features `cargo clippy -p ribbon-core --all-targets --all-features -- -D warnings` (`0` warnings) & `cargo test -p ribbon-core --all-features` (`30 passed; 0 failed; 1 ignored`).
* **Release Benchmarks (`--release`, `艦上LOYALTY.txt` `1,827` B on `sample-2.png` `736×736`):**
  * `PNG v1`: `PSNR=73.22dB`, `SSIM=0.999984`, `mod=0.310% (5,034)`, `enc=1191.3ms`, `RSS=160.97MB`
  * `PNG v2 (h=7)`: `PSNR=76.30dB`, `SSIM=0.999995`, `mod=0.153% (2,479)`, `enc=3499.9ms`, `RSS=160.97MB`
  * `PNG v3 (h=10)`: `PSNR=76.37dB`, `SSIM=0.999995`, `mod=0.150% (2,440)`, `enc=10810.7ms`, `RSS=274.64MB`
  * `Ternary ±1 STC (h=7 core)`: `PSNR=79.39dB`, `SSIM=1.000000`, `mod=0.075% (1,215)`, `enc=2577.1ms`
  * `AEAD 1MiB`: `XChaCha20` (`2.560ms / 3.058ms`), `Cascade 0x02` (`25.972ms / 23.453ms`), `Cascade 0x03` (`24.677ms / 19.238ms`), `Ascon-AEAD128` (`6.261ms / 5.254ms`)
* **Branch / Commit Ref:** `main` (`Phase 6 commit`)



### `[2026-12-14 21:24 PHT]` — Alpha 1 (`v0.1.0-alpha.1`) Attribution Update & Public GitHub Publish
* **Author / Contributor:** PastelSalt
* **Category:** `Chore`
* **Summary:** Bumped workspace package version to `0.1.0-alpha.1` (early prototype encompassing Phases 0–6), updated all author/contributor attributions in `Cargo.toml`, `LOG.md`, `README.md`, `CODEMAP.md`, `docs/plans/README.md`, and Slint UI metadata to `PastelSalt`, tagged `v0.1.0-alpha.1`, and published the repository publicly under `PastelSalt/flower-ribbon`.
* **Files Changed:**
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock` — Set workspace `version = "0.1.0-alpha.1"` and `authors = ["PastelSalt"]`.
  * `MODIFIED`: `apps/ribbon-ui/ui/{app.slint,views/about.slint}` — Updated UI sidebar subtitle, default version string, and tech stack summary for `v0.1.0-alpha.1`.
  * `MODIFIED`: `LOG.md`, `README.md`, `CODEMAP.md`, `docs/plans/README.md` — Updated contributor attributions to `PastelSalt` and labeled the repository as Alpha 1 (`v0.1.0-alpha.1`).
* **Validation:** `rg -i -n "antigravity"` (`0` matches in tracked files), `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings), `cargo test -p ribbon-ui` (`3 passed; 0 failed`), `cargo test -p ribbon-cli --bin ribbon-cli` (`1 passed; 0 failed`).
* **Branch / Commit Ref:** `main` (`v0.1.0-alpha.1` tag)



### `[2026-12-14 21:33 PHT]` — Alpha 2 Refinement Plan (`v0.1.0-alpha.2` Proposal)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Authored `docs/plans/alpha-2-refinement.md` proposing focused Alpha 2 refinements over the Alpha 1 (`v0.1.0-alpha.1`) baseline: zero-install portable Windows packaging, backwards-compatible multi-file image vault (`RibbonVault` at Manifest offset `246` + unified GUI File Manager), uniform clean-image password prompting to deter probing, and optional UX/security enhancements awaiting user selection.
* **Files Changed:**
  * `ADDED`: `docs/plans/alpha-2-refinement.md` — Detailed Alpha 2 (`v0.1.0-alpha.2`) refinement plan (Workstreams A–D, binary vault extension, test/verification criteria).
  * `MODIFIED`: `docs/plans/README.md`, `CODEMAP.md`, `LOG.md` — Indexed `alpha-2-refinement.md` and recorded this documentation update.
* **Branch / Commit Ref:** `main` (`uncommitted draft pending user review`)



### `[2026-12-14 21:50 PHT]` — Lock Approved Scope for Alpha 2 Refinement Plan (`Opt-1`–`Opt-5`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Updated `docs/plans/alpha-2-refinement.md` and `docs/plans/README.md` to mark the Alpha 2 refinement plan `Approved` with `Opt-1` through `Opt-5` included in scope (`Opt-6` deferred to Alpha 3), prior to beginning implementation.
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-2-refinement.md`, `docs/plans/README.md`, `LOG.md` — Locked approved Alpha 2 (`v0.1.0-alpha.2`) scope (`Opt-1`–`Opt-5`).
* **Branch / Commit Ref:** `main` (`awaiting start command for implementation`)



### `[2026-12-14 22:01 PHT]` — Alpha 3 Draft Plan (`v0.1.0-alpha.3` Dual-Ribbon Decoy Vault)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Authored `docs/plans/alpha-3-decoy-vault.md` as an experimental/R&D draft for Alpha 3 covering Dual-Password Plausible Deniability (`Opt-6` Dual-Ribbon via shared Region 1, domain-separated hidden BLAKE3 keys, and zero-collision Wet-Paper STC masking), optional `PNG v4` ternary `±1` STC capacity recovery, and CI portable release automation; indexed in `docs/plans/README.md` and `CODEMAP.md`.
* **Files Changed:**
  * `ADDED`: `docs/plans/alpha-3-decoy-vault.md` — Draft Alpha 3 (`v0.1.0-alpha.3`) Dual-Ribbon decoy vault architecture, CLI/GUI UX guardrails, and open design questions.
  * `MODIFIED`: `docs/plans/README.md`, `CODEMAP.md`, `LOG.md` — Indexed `alpha-3-decoy-vault.md` and recorded this draft creation.
* **Branch / Commit Ref:** `main` (`uncommitted draft docs pending review`)



### `[2026-12-14 22:03 PHT]` — Clarify Alpha 3 Decoy Vault as Strictly Optional / Opt-In
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Updated `docs/plans/alpha-3-decoy-vault.md` and `docs/plans/README.md` to state explicitly that the Dual-Password Decoy Vault (`Opt-6` Dual-Ribbon) is strictly optional / off-by-default across CLI and GUI, preserving single-vault behavior as the default.
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-3-decoy-vault.md`, `docs/plans/README.md`, `LOG.md` — Clarified opt-in decoy vault defaults.
* **Branch / Commit Ref:** `main` (`uncommitted draft docs pending review`)



### `[2026-12-14 22:06 PHT]` — Expand Alpha 2 Plan with UI/UX Focus (Startup Onboarding, Themes & Custom Icons)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Expanded `docs/plans/alpha-2-refinement.md` and `docs/plans/README.md` to make UI/UX polish and personalization the central theme of Alpha 2 (`v0.1.0-alpha.2`), adding Workstream E: an always-on skippable startup onboarding walkthrough (with smart bypass on `Opt-1` direct image launch and a Replay button), 4 built-in reactive color themes + custom accent swatches, pure-Slint vector icons, and reduced-motion-aware micro-animations.
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-2-refinement.md`, `docs/plans/README.md`, `LOG.md` — Added Workstream E (onboarding tutorial, themes/accents, custom icons/animations) and updated verification criteria.
* **Branch / Commit Ref:** `main` (`awaiting start command for Alpha 2 implementation`)



### `[2026-12-14 22:08 PHT]` — Add Optional Canvas Background Patterns to Alpha 2 Plan
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Added optional canvas background pattern customization (`components/background_pattern.slint`: `None (Solid)`, `Soft Polka Dots`, `Diagonal Ribbon Stripes`, `Petal Watermark`, `Ambient Glow`) to Workstream E and Section 7/8 of `docs/plans/alpha-2-refinement.md`, with automatic neutral fallback under `Opt-5` Discreet Viewer Mode.
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-2-refinement.md`, `LOG.md` — Documented optional canvas background pattern presets and verification criteria.
* **Branch / Commit Ref:** `main` (`awaiting start command for Alpha 2 implementation`)



### `[2026-12-14 22:13 PHT]` — Comparative Ecosystem UX Research & Brand UI/UX Proposals
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Expanded `docs/RESEARCH.md` with Section 7 (comparative research across OpenStego, OpenPuff, SilentEye, Steghide, Picocrypt, Cryptomator, VeraCrypt, and KeePassXC) and Section 8 (`PastelSalt` / Flower Ribbon stationery & keepsake brand pillars plus 8 original UI/UX proposals `UX-1` through `UX-8` for Alpha 2+); synced `CODEMAP.md` and `LOG.md`.
* **Files Changed:**
  * `MODIFIED`: `docs/RESEARCH.md` — Added Sections 7 (comparative ecosystem analysis) and 8 (brand identity & `UX-1`–`UX-8` proposals).
  * `MODIFIED`: `CODEMAP.md`, `LOG.md` — Updated `docs/RESEARCH.md` description and logged this research update.
* **Branch / Commit Ref:** `main` (`uncommitted draft docs pending review`)



### `[2026-12-15 05:14 PHT]` — Fold Recommended Brand UI/UX Proposals (`UX-1/3/4/5/6/7`) into Alpha 2 Plan (`v2`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Upgraded `docs/plans/alpha-2-refinement.md` to Plan Version `v2`, incorporating the recommended `PastelSalt` UI/UX proposals from `docs/RESEARCH.md` (`UX-1` Ribbon-Wrap unlock, `UX-3` Bloom capacity gauge, `UX-4` 15s clipboard auto-clear in RAM Keepsake Drawer, `UX-5` Paper & Ink Theme Studio live preview, `UX-6` portable badge + minimize-to-lock, `UX-7` amplified pixel-difference heatmap) while deferring `UX-2` and `UX-8` cleanly to `docs/plans/alpha-3-decoy-vault.md`.
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-2-refinement.md`, `docs/plans/alpha-3-decoy-vault.md`, `docs/plans/README.md`, `LOG.md` — Consolidated Alpha 2 (`v2`) and Alpha 3 plan docs without touching implementation code.
* **Branch / Commit Ref:** `main` (`awaiting start command for Alpha 2 implementation`)


### `[2026-12-15 08:01 PHT]` — Implement Alpha 2 (`v0.1.0-alpha.2`): Portable Packaging, Multi-File `RibbonVault`, Clean-Image Trick & `PastelSalt` UI/UX Studio
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Completed all implementation and automated verification for Alpha 2 (`v0.1.0-alpha.2`, Plan `v2`): (A) zero-install portable Windows `x86_64` build with `+crt-static`, embedded `.ico`/version resource (`winresource`), adjacent `ribbon-settings.json`, `Portable • RAM Only / Local JSON` status pill, and `scripts/package-portable.ps1`; (B) backwards-compatible multi-file `RibbonVault` (`RVLT`, `PayloadKind` at Manifest offset `246`, bomb/entry caps, per-entry BLAKE3 verification, CLI repeatable `--payload` / `--payload-dir`, `ls`, `extract --only`, and GUI Pack Queue / Vault File Manager); (C) uniform clean-image password prompt with constant-cost Argon2id verification, zero-oracle failure, and progressive `1s->4s` cooldown + card shake; (D/E) always-on skippable 4-step startup onboarding tutorial (bypassed on `Opt-1` direct image launch), 4 built-in themes (`Sakura Blossom`, `Lavender Mist`, `Matcha Cream`, `Midnight Petal`) + live `"Paper & Ink"` preview (`UX-5`), optional canvas background patterns, pure-Slint vector `RibbonIcon`s, `"Ribbon-Wrap"` unlock (`UX-1`), Signature Bloom Capacity Gauge (`UX-3`), zero-disk RAM `"Keepsake Drawer"` preview + 15s `arboard` clipboard auto-clear (`Opt-2` + `UX-4`), idle/minimize/`Ctrl+L` auto-lock (`Opt-3` + `UX-6`), default timestamp stripping (`Opt-4`), Discreet Viewer appearance toggle (`Opt-5`), and amplified pixel-diff heatmap in `Analyze` (`UX-7`).
* **Checks & Portable Audit:**
  * `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings** (`default` and `--features experimental-cascade`).
  * `cargo test --workspace`: **56 passed, 0 failed, 1 ignored** (`ribbon-core` 30, `ribbon-eval` 7, `ribbon-cli` 1, `ribbon-ui` 4, `bench_v1_vs_v2` 1, `experimental_cascade` 1 + 1 opt-in benchmark ignored, `fault_matrix` 5, `roundtrip_jpeg` 2, `roundtrip_png` 3, `vault_roundtrip` 2).
  * `cargo test --workspace --features experimental-cascade`: **58 passed, 0 failed, 1 ignored** (`ribbon-core` 31, `experimental_cascade` 2 + 1 opt-in benchmark ignored).
  * `.\scripts\package-portable.ps1` + `dumpbin /dependents`: Produced `dist/flower-ribbon-v0.1.0-alpha.2-win64-portable.zip` (`8,263,006` B, SHA-256 `f1dc11bad916db35b0ffa616051ca18d6c39fbd1cea3caa8ed5f969b0988b354`), `ribbon-ui.exe` (`14,656,512` B, SHA-256 `5c00b523576082071d516bcb0c05dd9a76bfb58f0a12a4ffe369c9ed59ff6a20`), and `ribbon-cli.exe` (`2,206,208` B, SHA-256 `96fc367f0edc41ec4422ee6efe80306b6f5045b5f7763f547d4f2b42b420225b`); `dumpbin` confirmed zero `VCRUNTIME140*.dll` / `MSVCP140*.dll` dependencies on both binaries.
* **Files Changed:**
  * `CREATED`: `crates/ribbon-core/src/format/vault.rs`, `apps/ribbon-ui/assets/flower_ribbon.ico`, `apps/ribbon-ui/src/portable.rs`, `apps/ribbon-ui/ui/components/{icons,background_pattern}.slint`, `apps/ribbon-ui/ui/views/onboarding.slint`, `scripts/package-portable.ps1`, `tests/vault_roundtrip.rs`.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, `.gitignore`, `crates/ribbon-core/src/format/mod.rs`, `crates/ribbon-core/src/pipeline.rs`, `apps/ribbon-cli/{Cargo.toml,src/commands.rs}`, `apps/ribbon-ui/{Cargo.toml,build.rs,src/{main,state,worker}.rs,ui/{app,theme}.slint,ui/components/widgets.slint,ui/views/{about,analyze,extract,hide,settings}.slint}`, `docs/plans/{alpha-2-refinement,README}.md`, `CODEMAP.md`, `README.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`Alpha 2 local commit`)


### `[2026-12-15 08:33 PHT]` — Author Alpha 2.1 Hardening & Audit Remediation Plan (`v0.1.0-alpha.2.1`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Performed a full end-to-end audit of `v0.1.0-alpha.2` (`18c6987`) covering `ribbon-core`, `ribbon-eval`, `ribbon-cli` (black-box release E2E tests), `ribbon-ui` Rust backend + Slint views, and portable packaging (`dumpbin`), identifying 16 concrete fixes and spec-parity gaps (`A2.1-01`–`A2.1-16`). Authored [`docs/plans/alpha-2.1-hardening.md`](./docs/plans/alpha-2.1-hardening.md) (`Draft`, awaiting approval; no code edited) and synced `docs/plans/README.md` and `CODEMAP.md`.
* **Files Changed:**
  * `CREATED`: `docs/plans/alpha-2.1-hardening.md` — 5-workstream remediation plan covering core edge cases, single-pass `Analyze`, unlocked vault Add/Remove, `ram_preview_image` wipe, JPEG previews, Slint layout/focus/`reduced-motion`, Discreet Mode neutral chrome, and `LICENSE` bundling.
  * `MODIFIED`: `docs/plans/README.md`, `CODEMAP.md`, `LOG.md` — Registered `alpha-2.1-hardening.md` (`v0.1.0-alpha.2.1`, `Draft`).
* **Branch / Commit Ref:** `main` (`draft plan awaiting user approval before coding`)


### `[2026-12-15 09:23 PHT]` — Author Alpha 2.2 UI Polish & Release Completion Plan (`v0.1.0-alpha.2.2`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Following the full E2E re-audit of the Alpha 2.1 working tree, created [`docs/plans/alpha-2.2-ui-polish.md`](./docs/plans/alpha-2.2-ui-polish.md) (`Draft`, zero code modified in this step) detailing `A2.2-01`–`A2.2-07`: Vault header & Settings 2×2 layout fixes for `840px` minimum width, post-unlock/tab-switch `Ctrl+L` focus restoration, out-of-order Hide cover/output extension normalization, dark-mode onboarding checkbox contrast, symmetric `30px` Vault row controls + `v0.1.0-alpha.2.2` version sync, and the deferred regression tests + portable ZIP rebuild gate.
* **Files Changed:**
  * `CREATED`: `docs/plans/alpha-2.2-ui-polish.md` — Plan document covering 6 UI/interaction fixes and test/release completion.
  * `MODIFIED`: `docs/plans/README.md`, `CODEMAP.md`, `LOG.md` — Registered `alpha-2.2-ui-polish.md` (`v0.1.0-alpha.2.2`, `Draft`).
* **Branch / Commit Ref:** `main` (`draft plan awaiting user approval before coding`)


### `[2026-12-15 09:47 PHT]` — Complete Alpha 2.1 & Alpha 2.2 (`v0.1.0-alpha.2.2`): E2E Audit Remediation, UI Polish, Regression Tests & Portable Bundle
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Implemented and verified all items across [`docs/plans/alpha-2.1-hardening.md`](./docs/plans/alpha-2.1-hardening.md) (`A2.1-01`–`A2.1-16`) and [`docs/plans/alpha-2.2-ui-polish.md`](./docs/plans/alpha-2.2-ui-polish.md) (`A2.2-01`–`A2.2-07`): fixed `129–256B` single-filename `VaultBundle` fallback, `sanitized_name`-first `--only` selection, public atomic writer `write_bytes_atomic`, and single-pass `evaluate_{png,jpeg}_roundtrip_with_stego`; implemented true in-RAM **Add Files / Remove** vault editing before fresh-cover repack, cleared `ram_preview_image` on lock/close, added pure-RAM JPEG thumbnail previews (`zune-jpeg`) across Hide/Vault/Analyze/Keepsake Drawer, fixed `840px` Vault header & Settings 2×2 responsive layout, restored `Esc` / `Ctrl+L` `FocusScope` focus on startup/unlock/tab-switch, synced out-of-order Hide cover/output extensions, fixed dark-mode onboarding `"Show on startup"` checkbox contrast, added `reduced-motion` + genuine `FlowerMark` busy pulse, added neutral Discreet Mode sidebar/busy labels, fixed `evenodd` lock keyhole cutout, and bundled dual `LICENSE-MIT` / `LICENSE-APACHE` in portable releases.
* **Verification & Portable Release Audit:**
  * `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings** (`default` and `--features experimental-cascade`).
  * `cargo test --workspace`: **59 passed, 0 failed, 1 ignored** (opt-in Phase 6 benchmark; includes new `alpha21_long_single_filename_and_exact_only_collision_filter`, `single_pass_eval_with_stego_returns_matching_bytes`, and `jpeg_ram_preview_and_vault_normalize_names_work`).
  * `cargo test --workspace --features experimental-cascade`: **61 passed, 0 failed, 1 ignored** (`ribbon-core` 31 passed, `experimental_cascade` 2 passed + 1 ignored).
  * Release CLI Black-Box E2E (`target\release\ribbon-cli.exe 0.1.0-alpha.2.2`): Verified `180B` filename `VaultBundle` round-trip (`samples/sample-1.png`), exact `--only notes.txt` duplicate-collision extraction (`samples/sample-3.jpg`), and identical `AuthenticationFailed` exit/message on wrong password vs. clean cover.
  * `.\scripts\package-portable.ps1` + `dumpbin /dependents`: Built `dist/flower-ribbon-v0.1.0-alpha.2.2-win64-portable.zip` (`8,346,858` B, SHA-256 `2e16ff4f04295c0524df0b68200fb6cf5923083712559c884b09dae2ff10fb65`), `ribbon-ui.exe` (`14,852,096` B, SHA-256 `0b7557fab2c819f9491de5cb0a96405722bca96a38723f20e6139bd2dc13bb0c`), `ribbon-cli.exe` (`2,206,720` B, SHA-256 `ad7e4e730795640ce45e9a0bdeac1d0bc791ea0e44c65605d7b4e589b92f7a76`), `README.md`, `README-PORTABLE.txt`, `LICENSE-MIT`, and `LICENSE-APACHE`; `dumpbin` confirmed zero `VCRUNTIME140*.dll` / `MSVCP140*.dll` dependencies.
* **Files Changed:**
  * `CREATED`: `LICENSE-MIT`, `LICENSE-APACHE`, `docs/plans/alpha-2.1-hardening.md`, `docs/plans/alpha-2.2-ui-polish.md`.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `crates/ribbon-core/src/{format/vault.rs,pipeline.rs}`, `crates/ribbon-eval/src/report.rs`, `apps/ribbon-ui/{Cargo.toml,src/{main,portable,state,worker}.rs,ui/{app,theme}.slint,ui/components/{flower_mark,icons,widgets}.slint,ui/views/{about,analyze,extract,hide,onboarding,settings}.slint}`, `tests/vault_roundtrip.rs`, `scripts/package-portable.ps1`, `docs/plans/README.md`, `CODEMAP.md`, `README.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`Alpha 2.2 local commit`)


### `[2026-12-15 09:53 PHT]` — Author Alpha 2.3 Onboarding Fix Plan (`v0.1.0-alpha.2.3`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Following the Alpha 2.2 full E2E re-audit (`f15f793`), created [`docs/plans/alpha-2.3-onboarding-fix.md`](./docs/plans/alpha-2.3-onboarding-fix.md) (`Draft`, zero code modified) documenting `A2.3-01` (giving the `"Show on startup"` label wrapper explicit `width` so clicking the text toggles cleanly and reserves horizontal layout width inside `onboarding.slint`) and `A2.3-02` (`v0.1.0-alpha.2.3` release sync).
* **Files Changed:**
  * `CREATED`: `docs/plans/alpha-2.3-onboarding-fix.md` — Plan document for `v0.1.0-alpha.2.3` onboarding fix.
  * `MODIFIED`: `docs/plans/README.md`, `CODEMAP.md`, `LOG.md` — Registered `alpha-2.3-onboarding-fix.md` (`v0.1.0-alpha.2.3`, `Draft`).
* **Branch / Commit Ref:** `main` (`draft plan awaiting user approval before coding`)


### `[2026-12-15 09:56 PHT]` — Fold Performance Optimizations (`P-1`–`P-6`) into Alpha 2.3 Plan (`v2`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Expanded [`docs/plans/alpha-2.3-onboarding-fix.md`](./docs/plans/alpha-2.3-onboarding-fix.md) to Plan Version `v2` (`Draft`, zero code modified), incorporating all 6 zero-breakage performance & memory optimizations (`P-1` async Hide Stealth Budget + cached `CapacityInfo`, `P-2` `640px` RAM preview thumbnail downscaling, `P-3` `O(1)` sliding-sum HILL + `f32`, `P-4` `f32` Viterbi DP + checkpointed linear-space STC traceback, `P-5` `u32` coordinate pools + fast pre-`oxipng` PNG compression, and `P-6` `std::thread::scope` parallel `ribbon-eval` metrics) alongside `A2.3-01`; synced `docs/plans/README.md`.
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-2.3-onboarding-fix.md`, `docs/plans/README.md`, `LOG.md` — Upgraded Alpha 2.3 plan to `v2`.
* **Branch / Commit Ref:** `main` (`draft plan awaiting user approval before coding`)


### `[2026-12-15 09:58 PHT]` — Expand Alpha 2.3 Plan (`v3`) with Cozy / Casual UX Features (`FUN-1`–`FUN-6`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Upgraded [`docs/plans/alpha-2.3-onboarding-fix.md`](./docs/plans/alpha-2.3-onboarding-fix.md) to Plan Version `v3` (`Draft`, zero code modified), incorporating Workstream 3 (`FUN-1` Cozy vs. Pro Lab mode labels, `FUN-2` zero-disk Quick Secret Note RAM composer, `FUN-3` 3 friendly Hide quality pills + `"Surprise Me!"` Theme Dice, `FUN-4` optional playful uniform keepsake copy, `FUN-5` one-click Explorer `"Show in Folder"` + sharing cheat-sheet, and `FUN-6` zero-disk `"Try a Demo Picture"` playground) alongside `A2.3-01` and `P-1`–`P-6`; synced `docs/plans/README.md`.
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-2.3-onboarding-fix.md`, `docs/plans/README.md`, `LOG.md` — Upgraded Alpha 2.3 plan to `v3`.
* **Branch / Commit Ref:** `main` (`draft plan awaiting user approval before coding`)


### `[2026-12-15 12:18 PHT]` — Complete Alpha 2.3 (`v0.1.0-alpha.2.3`): Onboarding Fix, Performance Pass (`P-1`–`P-6`) & Cozy UX (`FUN-1`–`FUN-6`)
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Executed all three workstreams of [`docs/plans/alpha-2.3-onboarding-fix.md`](./docs/plans/alpha-2.3-onboarding-fix.md) (`v3`) while maintaining 100% compatibility with `FORMAT_VERSION = 1` and `RibbonVault` (`RVLT`) v1: fixed the collapsed `"Show on startup"` footer wrapper in `onboarding.slint` (`A2.3-01`) and bumped release strings to `0.1.0-alpha.2.3` (`A2.3-02`); landed 6 core/GUI optimizations (`P-1` cached `CapacityInfo` + cancellable async Hide budget, `P-2` `640px` in-RAM UI thumbnail & max-pooled diff heatmap downscaling, `P-3` channel-parallel `f32` `O(1)` sequential-row HILL blur, `P-4` `f32` Viterbi DP + checkpointed linear-space STC `h=7`/`h=10`, `P-5` generic `CoordinateShuffler<T>` + `u32` PNG coordinate pools + `Compression::Fast`/preset-`0` `oxipng` bypass, `P-6` `std::thread::scope` parallel `ribbon-eval` metrics); and shipped Cozy / Simple Mode (`FUN-1`), zero-disk inline `"Write Note..."` Quick Note composer in Hide & Vault (`FUN-2`), 3 PNG quality pills + `"Surprise Me!"` theme preset dice (`FUN-3`), optional playful uniform keepsake copy (`FUN-4`), post-hide/repack Explorer `"Show in Folder"` + Safe Sharing strip (`FUN-5`), and zero-disk `"Try Demo Picture"` procedural keepsake locked with `"ribbon"` (`FUN-6`).
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`): Passed (`0` warnings).
  * `cargo test --workspace` & `cargo test --workspace --features experimental-cascade`: Passed (`0` failures across `ribbon-core` [32 unit tests incl. multi-chunk checkpointed STC], `ribbon-eval` [8 unit tests], `ribbon-ui` [6 unit tests incl. `downscale_pixels`, `PackSource::MemoryNote`, & `build_demo_keepsake_png`], `bench_v1_vs_v2`, `experimental_cascade`, `fault_matrix`, `roundtrip_jpeg`, `vault_roundtrip`; `bench_phase6_*` remains `#[ignore]`).
  * Release `ribbon-cli.exe eval` (`samples/sample-1.png` + `samples/payload/艦上LOYALTY.txt`): `png-v2` completed in `2.80s` (`encode_ms = 2073.8`, `decode_ms = 579.0`, `PSNR = 73.054 dB`, `SSIM = 0.999993`, `0.0326 bpp`, `peak_rss = 146,784,256` B, BLAKE3 match); `png-v3` completed in `10.98s` (`encode_ms = 9998.7`, `decode_ms = 886.2`, `PSNR = 73.037 dB`, `SSIM = 0.999993`, `0.0326 bpp`, `peak_rss = 146,841,600` B, BLAKE3 match).
  * `.\scripts\package-portable.ps1` + `dumpbin /dependents`: Built `dist/flower-ribbon-v0.1.0-alpha.2.3-win64-portable.zip` (`8,537,558` B, SHA-256 `51570df5bbf2538c2d21c7c36bfc6856b0bc3f3e34303a31682bcf0c81a6bc9e`), `ribbon-ui.exe` (`15,386,112` B, SHA-256 `4ad0fa9ad5fbe75c6d39b631b10f1feb30a9f6bb4aa482500760ef1f8060c954`), and `ribbon-cli.exe` (`2,236,416` B, SHA-256 `3d22a1c3da33209bea2a2e5da4b905e9d2e3eaf80f08c606d4cdea67168c57db`); `dumpbin` confirmed `0` `VCRUNTIME140*` / `MSVCP140*` imports.
  * Isolated temp-dir live `ribbon-ui.exe` smoke tests (normal launch & `Opt-1` JPEG arg launch): Both processes remained healthy and left zero files in their working directories.
* **Files Changed:**
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `crates/ribbon-core/src/{carrier/{hill,png,stc}.rs,crypto/scatter.rs,pipeline.rs}`, `crates/ribbon-eval/src/report.rs`, `apps/ribbon-ui/{Cargo.toml,src/{main,portable,state,worker}.rs,ui/{app,theme}.slint,ui/views/{about,extract,hide,onboarding,settings}.slint}`, `scripts/package-portable.ps1`, `docs/plans/{alpha-2.3-onboarding-fix,README}.md`, `CODEMAP.md`, `README.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`Alpha 2.3 local commit`)


### `[2026-12-15 13:10 PHT]` — Plan & Complete Alpha 2.4 (`v0.1.0-alpha.2.4`): E2E Audit Remediation, Strict Discreet Mode, `840px` Layout & `O(1)` `f32` HILL
* **Author / Contributor:** PastelSalt
* **Category:** `Fix`
* **Summary:** Following the full E2E re-audit of Alpha 2.3 (`d2f98f6`), authored [`docs/plans/alpha-2.4-audit-fixes.md`](./docs/plans/alpha-2.4-audit-fixes.md) (`v1`) and implemented all 8 audit items (`A2.4-01`–`A2.4-08`): promoted `hide-note-*` and `vault-note-*` onto `AppWindow` so `lock_and_wipe_vault_state` clears unsent Vault Quick Note drafts on lock (`A2.4-01`); enforced `discreet_mode` overrides inside `spawn_hide_job`, `spawn_unlock_vault_job`, `spawn_repack_vault_job`, `on_pick_hide_cover`, `update_hide_budget_ui`, and hid/busy-disabled `"Try Demo"` buttons under Discreet Mode (`A2.4-02`); eliminated `840px` horizontal overflows across `HideView`, `SettingsView`, and `AboutView` (`A2.4-03`); hid PNG quality pills behind an informational pill when a Baseline JPEG cover is loaded (`A2.4-04`); used Win32 `CommandExt::raw_arg` `/select,"<path>"` quoting and active-tab error routing in `on_reveal_in_explorer` (`A2.4-05`); upgraded [`hill.rs`](./crates/ribbon-core/src/carrier/hill.rs) to true `O(1)` per-pixel sliding-window blur in `f32` with 64-step exact resets and flat-to-textured drop-edge cancellation guard + naive reference unit test (`A2.4-06`); sanitized Quick Note titles immediately and kept whitespace-only drafts open (`A2.4-07`); and synced `0.1.0-alpha.2.4` metadata (`A2.4-08`).
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`): Passed (`0` warnings).
  * `cargo test --workspace` & `cargo test --workspace --features experimental-cascade`: Passed (`0` failures across `ribbon-core` [33 unit tests incl. `hill_o1_sliding_blur_matches_naive_reference_across_flat_and_textured_zones`], `ribbon-eval` [8 unit tests], `ribbon-ui` [6 unit tests], `ribbon-cli` [1 unit test], `bench_v1_vs_v2`, `experimental_cascade`, `fault_matrix`, `roundtrip_jpeg`, `vault_roundtrip`; `bench_phase6_*` remains `#[ignore]`).
  * Release `ribbon-cli.exe eval` (`samples/sample-1.png` + `samples/payload/艦上LOYALTY.txt`): `png-v2` completed in `6.50s` (`encode_ms = 2360.4`, `decode_ms = 504.1`, `PSNR = 72.983 dB`, `SSIM = 0.999993`, `0.0326 bpp`, `peak_rss = 147,173,376` B, BLAKE3 match); `png-v3` completed in `8.04s` (`encode_ms = 7259.7`, `decode_ms = 661.6`, `PSNR = 73.103 dB`, `SSIM = 0.999994`, `0.0326 bpp`, `peak_rss = 146,804,736` B, BLAKE3 match).
  * `.\scripts\package-portable.ps1` + `dumpbin /dependents`: Built `dist/flower-ribbon-v0.1.0-alpha.2.4-win64-portable.zip` (`8,551,043` B, SHA-256 `6da9c93c7fcae62aedf4963c7501c044b5099154a0e6c599b43944bdfdbfd69c`), `ribbon-ui.exe` (`15,433,728` B, SHA-256 `ef8d07d42d3b7390dfbbc30f3d13fa50051ca3a3138fe018a8b930068425505f`), and `ribbon-cli.exe` (`2,236,416` B, SHA-256 `1c1d7632e3705f93cb8539c0e6a02863c3df1b1d892605998d8817552a640698`); `dumpbin` confirmed `0` `VCRUNTIME140*` / `MSVCP140*` imports.
  * Isolated temp-dir live `ribbon-ui.exe` smoke tests (normal launch & `Opt-1` JPEG arg launch): Both processes remained healthy and wrote zero files to their temp directory.
* **Files Changed:**
  * `CREATED`: `docs/plans/alpha-2.4-audit-fixes.md`.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `crates/ribbon-core/src/carrier/hill.rs`, `apps/ribbon-ui/src/{main,worker}.rs`, `apps/ribbon-ui/ui/{app.slint,views/{about,extract,hide,onboarding,settings}.slint}`, `scripts/package-portable.ps1`, `docs/plans/README.md`, `CODEMAP.md`, `README.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`Alpha 2.4 local commit`)


### `[2026-12-15 14:40 PHT]` — Live Visual GUI Inspection & Alpha 3 Plan Upgrade (`v2`: `VIS-1`–`VIS-8`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Performed live rendered Windows screenshot inspection (`EnumWindows` + `PrintWindow`) of `v0.1.0-alpha.2.4` (`83579be`) across Onboarding, Hide, Quick Note, Open & Vault, Demo Keepsake unlock, Photo Lab (`Analyze`), Settings (scrolled & `840px`), About (`1020×710` & `840×600`), and `Opt-1` JPEG launch. Upgraded [`docs/plans/alpha-3-decoy-vault.md`](./docs/plans/alpha-3-decoy-vault.md) to Plan Version `v2` (`Draft`, zero code modified), adding **Workstream 0 (`VIS-1`–`VIS-8`)** ahead of opt-in Dual-Ribbon: OS dark-mode `Palette.color-scheme` mismatch making `std-widgets` controls invisible on light themes (`VIS-1`), `ScrollView` horizontal clipping at `840×600` (`VIS-2`), `VerticalLayout` stretch voids (`VIS-3`), Hide CTA below `1020×710` fold (`VIS-4`), missing runtime Win32 titlebar PNG icon (`VIS-5`), Extract sash overlap & Cozy Mode legend/onboarding parity (`VIS-6`), `Discreet Viewer Mode` instant budget refresh (`VIS-7`), and mandatory live `PrintWindow` multi-theme visual verification (`VIS-8`); synced `docs/plans/README.md`.
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-3-decoy-vault.md`, `docs/plans/README.md`, `LOG.md` — Upgraded Alpha 3 plan to `v2` with live visual UI audit findings (`VIS-1`–`VIS-8`).
* **Branch / Commit Ref:** `main` (`83579be` + local docs draft)


### `[2026-12-15 15:36 PHT]` — Complete Alpha 3 (`v0.1.0-alpha.3`): Live Visual Fixes (`VIS-1`–`VIS-8`), `PNG v4` Ternary STC, `UX-8` Passphrase Generator & Opt-In `Dual-Ribbon` Decoy Vault
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Executed Alpha 3 ([`docs/plans/alpha-3-decoy-vault.md`](./docs/plans/alpha-3-decoy-vault.md) `v2`) end-to-end while keeping `FORMAT_VERSION = 1` / `RibbonVault` v1 compatibility and keeping Decoy Vault strictly opt-in: resolved all 8 live visual UI findings (`Palette.color-scheme` sync in `app.slint`, `content-width: self.visible-width` & `word-wrap` across all views at `840×600`, `alignment: start` cards, compact above-fold Hide CTA at `1020×710`, embedded `flower_ribbon_64.png` titlebar icon, `64×64` Extract sash & Cozy Mode onboarding/`StealthBudgetMeter`, instant Discreet toggle refresh), promoted `EmbeddingMode::PngV4TernaryStc` (`0x04`) across core/CLI/GUI, shipped `UX-8` offline CSPRNG Word-Ribbon passphrase generator (`word1-word2-word3-word4-NN`), and implemented opt-in `Dual-Ribbon` (Password A in `±1 LSB`, domain-separated `HiddenKeys` + `Manifest B` + wet-paper HILL+STC `v2`/`v3`/`v4` Password B) via `ribbon-cli hide-dual` and the **Optional: Decoy Vault** toggle in Hide.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`, plus post-polish `ribbon-ui` clippy): Passed (`0` warnings).
  * `cargo test --workspace` & `cargo test --workspace --features experimental-cascade` (plus post-polish `cargo test -p ribbon-ui` [`7 passed, 0 failed`]): Passed (`0` failures across `ribbon-core` [32/33 tests], `ribbon-eval` [8 tests], `ribbon-ui` [7 tests incl. `word_ribbon_passphrase_is_well_formed_and_random`], `ribbon-cli`, `dual_vault` [2 tests covering `PngV4TernaryStc` + `Dual-Ribbon` `v2`/`v3`/`v4` cross-unlock], `bench_v1_vs_v2`, `experimental_cascade`, `fault_matrix`, `roundtrip_jpeg`, `roundtrip_png`, `vault_roundtrip`; `bench_phase6_*` remains `#[ignore]`).
  * Portable `.\scripts\package-portable.ps1` + `dumpbin /dependents`: Built `dist/flower-ribbon-v0.1.0-alpha.3-win64-portable.zip` (`8,750,489` B, SHA-256 `6fe2e3ecd6be50108de99161adf853d212b5b60e30c19fa3a601abf401f48528`), `ribbon-ui.exe` (`15,921,152` B, SHA-256 `d64d92f3936395c22a6a2bc4bd860ab9061d8b3cd62d59ff122ddab589338349`), and `ribbon-cli.exe` (`2,325,504` B, SHA-256 `bad66d2d0f57a2f7299d40c54ead4e0415eefb66db24e09f89a2e9eb89dff4de`); `dumpbin` confirmed `0` `VCRUNTIME`/`MSVCP` DLL imports on both binaries.
  * Black-box `ribbon-cli.exe` tests (`hide-dual --mode png-v4`, `ls`, `extract`, `eval --mode png-v4`): Password A unlocked ONLY `decoy.txt` (`52` B, `PngV1Lsb`), Password B unlocked ONLY `hidden.txt` (`46` B, `PngV4TernaryStc`), wrong passphrase failed cleanly with zero files written; `eval --mode png-v4` reported `PSNR = 70.55 dB`, `SSIM = 0.999997`, `0.0382 bpp`, `mod = 0.573%`, `blake3_match = true`.
  * Live Visual Gate (`VIS-8`): Inspected `EnumWindows` + `PrintWindow` PNG captures across Onboarding, Hide (`1020×710` & `840×600`), expanded Dual-Ribbon + Word-Ribbon generated passphrase, Open & Vault (locked + Demo Keepsake), Settings (`1020×710`, `840×600`, & `Midnight Petal` Dark Pro), and About (`1020×710`). Temporary screenshot artifacts cleaned up afterward.
* **Files Changed:**
  * `ADDED`: `crates/ribbon-core/src/format/dual.rs`, `apps/ribbon-ui/assets/flower_ribbon_64.png`, `tests/dual_vault.rs`.
  * `MODIFIED`: `Cargo.toml`, `scripts/package-portable.ps1`, `crates/ribbon-core/src/{crypto/kdf.rs,format/mod.rs,carrier/{stc,png}.rs,pipeline.rs}`, `apps/ribbon-cli/{Cargo.toml,src/commands.rs}`, `apps/ribbon-ui/{src/{main,state,worker}.rs,ui/{app.slint,components/widgets.slint,views/{about,analyze,extract,hide,onboarding,settings}.slint}}`, `docs/plans/{alpha-3-decoy-vault,README}.md`, `README.md`, `CODEMAP.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`a7772c0`)


### `[2026-12-15 16:17 PHT]` — Complete Alpha 3.1 (`v0.1.0-alpha.3.1`): E2E Audit Remediation
* **Author / Contributor:** PastelSalt
* **Category:** `Fix`
* **Summary:** Following the full E2E re-audit of Alpha 3 (`a7772c0`), created [`docs/plans/alpha-3.1-audit-fixes.md`](./docs/plans/alpha-3.1-audit-fixes.md) (`v1`) and resolved all 8 audit findings (`A3.1-01`–`A3.1-08`) while preserving `FORMAT_VERSION = 1` and `RibbonVault` v1 compatibility: fixed Dual-Ribbon live budget calculation to use `cap.eligible_bits` (RGB channels), `BOOTSTRAP_LEN * 8`, and `MANIFEST_CIPHERTEXT_LEN` (`A3.1-01`); added `clear_hidden_dual_state` across Dual-Vault off / JPEG cover / Discreet toggle / single-hide transitions plus `Zeroizing` passphrase generation (`A3.1-02`); eliminated redundant double vault serialization and double Zstd compression in [`dual.rs`](./crates/ribbon-core/src/format/dual.rs) (`A3.1-03`); added muted disabled `QualityPill` styling, Settings `png_mode == 0` auto-sync, and `PortableSettings::clamped` validation (`A3.1-04`); neutralized `RibbonTheme.meter-track` (`#e4e7ee`) and Hide labels under Discreet Mode (`A3.1-05`); reported accurate finite dry-slot counts in wet-paper STC `InsufficientCapacity` errors (`A3.1-06`); added `content-width: self.visible-width;` to `ExtractView` RAM text preview (`A3.1-07`); and added `--decoy-payload-dir` / `--hidden-payload-dir` parity via shared `collect_payload_paths` in [`commands.rs`](./apps/ribbon-cli/src/commands.rs) (`A3.1-08`).
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`): Passed (`0` warnings).
  * `cargo test --workspace` & `cargo test --workspace --features experimental-cascade`: Passed (`0` failures across `ribbon-core` [32/33 tests], `ribbon-eval` [8 tests], `ribbon-ui` [9 tests incl. `dual_hide_budget_uses_rgb_channel_capacity_and_exact_headers` and `clamped_bounds_out_of_range_values`], `ribbon-cli`, `dual_vault`, `bench_v1_vs_v2`, `experimental_cascade`, `fault_matrix`, `roundtrip_jpeg`, `roundtrip_png`, `vault_roundtrip`; `bench_phase6_*` remains `#[ignore]`).
  * Portable `.\scripts\package-portable.ps1` + `dumpbin /dependents`: Built `dist/flower-ribbon-v0.1.0-alpha.3.1-win64-portable.zip` (`8,757,089` B, SHA-256 `97c25d7b95d64f066fa81c84370a6ab95e0b631e11c7514567204a70103759de`), `ribbon-ui.exe` (`15,942,144` B, SHA-256 `dfc81db69e77607a73ca908438224ffbe1be391225332109f30b27be3fa31a45`), and `ribbon-cli.exe` (`2,309,632` B, SHA-256 `f5b209d46dd1e0958025def158861c84d0a14d8c3b1ba6945416e202c103e13b`); `dumpbin` confirmed `0` `VCRUNTIME`/`MSVCP` DLL imports on both binaries.
  * Black-box `ribbon-cli.exe`: Verified `--decoy-payload-dir` + `--hidden-payload-dir` (`2` + `2` files, `0.0897 bpp [Green]`) and pure-black PNG under `png-v4` failing cleanly with `need 101 bits, have 0 bits`.
  * Live Visual Re-Check (`PrintWindow` + `read_file`): Confirmed muted disabled `Quick Wrap` pill under Dual-Vault, wrapped `In-RAM Keepsake Preview`, and neutral `#e4e7ee` tracks/buttons and neutral copy in `Discreet Viewer Mode` over `Midnight Petal`. Temporary screenshots deleted.
* **Files Changed:**
  * `CREATED`: `docs/plans/alpha-3.1-audit-fixes.md`.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `scripts/package-portable.ps1`, `crates/ribbon-core/src/{carrier/stc.rs,format/dual.rs}`, `apps/ribbon-cli/src/commands.rs`, `apps/ribbon-ui/{src/{main,portable,state}.rs,ui/{app,theme,components/widgets,views/{about,extract,hide,onboarding}}.slint}`, `docs/plans/README.md`, `README.md`, `CODEMAP.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`Alpha 3.1 local commit`)



### `[2026-12-16 01:26 PHT]` — Complete Alpha 3.2 (`v0.1.0-alpha.3.2`): Unlimited Encrypted Overflow Mode ("Ribbon-Tail") & E2E Audit Polish
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Executed [`docs/plans/alpha-3.2-overflow-and-polish.md`](./docs/plans/alpha-3.2-overflow-and-polish.md) (`v1`) while keeping `FORMAT_VERSION = 1` / `RibbonVault` v1 backwards compatibility: closed the three Alpha 3.1 E2E audit nits (`A3.2-01` `content-width: self.visible-width;` on inner `ScrollView`s in [`hide.slint`](./apps/ribbon-ui/ui/views/hide.slint) & [`extract.slint`](./apps/ribbon-ui/ui/views/extract.slint), `A3.2-02` broken relative links across `LOG.md`, and `A3.2-03` neutral pre-interaction Discreet Mode copy across [`main.rs`](./apps/ribbon-ui/src/main.rs)/Slint views), and implemented unlimited-size encrypted **Overflow Mode (`EmbeddingMode::AppendedTail = 0x20`)** (`A3.2-04`–`A3.2-08`): added strict `png_iend_end_offset` / `jpeg_eoi_end_offset` framing helpers, a >2 MiB 64 KiB Zstd entropy probe fast-path in [`codec/mod.rs`](./crates/ribbon-core/src/codec/mod.rs), `HideOptions::allow_overflow` + `HideOutput::embedding_mode` in [`pipeline.rs`](./crates/ribbon-core/src/pipeline.rs), CLI `--allow-overflow` + explicit `stderr` size-visibility warning in [`commands.rs`](./apps/ribbon-cli/src/commands.rs), `O(1)` >2 MiB UI budget estimation (`tier_code = 5`), amber overflow warning callout in [`hide.slint`](./apps/ribbon-ui/ui/views/hide.slint), tail-safe preview slicing in [`state.rs`](./apps/ribbon-ui/src/state.rs), `max_decompressed_mb` raised to `16..=4096` MiB in [`portable.rs`](./apps/ribbon-ui/src/portable.rs)/[`settings.slint`](./apps/ribbon-ui/ui/views/settings.slint), and kept Dual-Ribbon strictly pixel-capacity-bounded.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`): Passed (`0` warnings).
  * `cargo test --workspace` & `cargo test --workspace --features experimental-cascade`: Passed (`0` failures across `ribbon-core` [32/33 tests], `ribbon-eval` [8 tests], `ribbon-ui` [9 tests], `ribbon-cli` [1 test], `overflow_tail` [5 tests covering PNG/JPEG/Vault overflow, tail bit-flip/truncation/append rejection, bomb-cap `0` block, and Dual-Ribbon guard], `dual_vault`, `bench_v1_vs_v2`, `experimental_cascade`, `fault_matrix`, `roundtrip_jpeg`, `roundtrip_png`, `vault_roundtrip`; `bench_phase6_*` remains `#[ignore]`).
  * Portable `.\scripts\package-portable.ps1` + `dumpbin /dependents`: Built `dist/flower-ribbon-v0.1.0-alpha.3.2-win64-portable.zip` (`8,769,308` B, SHA-256 `2e33fc6aa04469c1541c3693691799b54469ebc8a20416922527812ed4f4e107`), `ribbon-ui.exe` (`15,959,040` B, SHA-256 `e108136651bd266141934edda4645e97ee933f6933aa42106a16f965001dee4d`), and `ribbon-cli.exe` (`2,344,960` B, SHA-256 `c4e7a881cdde1b277986c2b604dccc0e9c7cb054d3ad2ea1d30b3bcd1b4042bb`); `dumpbin` confirmed `0` non-system CRT DLL imports on both binaries.
  * Black-box `ribbon-cli.exe` 25 MiB (`26,214,400` B) overflow test (`samples/sample-1.png` -> `26,516,006` B & `samples/sample-1.jpg` -> `26,262,850` B): Confirmed `stderr` stealth-loss warning, `ls`, exact SHA-256 (`C2CA2219FA3CA5D7D7F8856260C6BF43CE0679238E6A922DCBBFEAB67EC92FAB`) extraction match, and uniform `authentication failed` rejection on wrong password and 1-bit tail tampering.
  * Live Visual Check (`PrintWindow` + `read_file`) & Markdown Link Audit: Inspected `cozy_default.png` and `discreet_default.png` (confirming `0` `"secret"` strings in pre-interaction Discreet Mode and clean `1020×710` layout) and verified `BROKEN_LINKS=0` across all repository `.md` files.
* **Files Changed:**
  * `CREATED`: `docs/plans/alpha-3.2-overflow-and-polish.md`, `tests/overflow_tail.rs`.
  * `MODIFIED`: `Cargo.toml`, `scripts/package-portable.ps1`, `crates/ribbon-core/src/{carrier/{jpeg,png}.rs,codec/mod.rs,format/{dual,mod}.rs,pipeline.rs}`, `apps/ribbon-cli/{Cargo.toml,src/commands.rs}`, `apps/ribbon-ui/{src/{main,portable,state,worker}.rs,ui/{app.slint,components/widgets.slint,views/{about,extract,hide,onboarding,settings}.slint}}`, `docs/plans/README.md`, `README.md`, `CODEMAP.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`Alpha 3.2 local commit`)



### `[2026-12-16 09:46 PHT]` — Alpha 3.2 Full E2E Re-Audit & Alpha 3.3 Plan Draft (`v1`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Completed a full E2E re-audit of Alpha 3.2 (`7594868`) across `ribbon-core --all-features` (`34 passed, 1 ignored`), live `ribbon-cli.exe` edge cases (rejecting overflow without `--allow-overflow`, compressing 3 MiB zeros in-pixel, multi-file overflow vault `inspect`/`ls`/`extract --only`, tail-stripping when re-hiding onto overflowed PNG/JPEG, Dual-Ribbon overflow rejection, and `png-v4`/JPEG `eval`), GUI source code, and portable config loading; authored [`docs/plans/alpha-3.3-overflow-audit-fixes.md`](./docs/plans/alpha-3.3-overflow-audit-fixes.md) (`v1`, `Draft`, zero code modified) targeting 5 findings (`A3.3-01` Discreet `sync_discreet_idle_copy` clobbering active queue/note titles, `A3.3-02` Discreet budget/placeholder terminology leaks when queued, `A3.3-03` UTF-8 BOM `ribbon-settings.json` silent ignore, `A3.3-04` shared `O(1)` 64 KiB Zstd probe for Dual-Ribbon & compressible >2 MiB files, and `A3.3-05` CLI `--allow-overflow` hint + About `Overflow Tail` docs) plus `A3.3-06` version sync; registered in [`docs/plans/README.md`](./docs/plans/README.md).
* **Files Changed:**
  * `CREATED`: `docs/plans/alpha-3.3-overflow-audit-fixes.md`.
  * `MODIFIED`: `docs/plans/README.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`7594868` + draft Alpha 3.3 plan docs; zero code edited)



### `[2026-12-16 09:50 PHT]` — Upgrade Alpha 3.3 Plan (`v2`) to Final Pre-`v1.0.0` Feature Freeze (`v1.0.0-rc.1`)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Upgraded [`docs/plans/alpha-3.3-overflow-audit-fixes.md`](./docs/plans/alpha-3.3-overflow-audit-fixes.md) from `v1` to `v2` (`Draft`, zero code modified) as the final pre-`v1.0.0` development & hardening pass before maintenance-only / minor UI refinements: added SemVer release naming guidance (`v1.0.0-rc.1` -> `v1.0.0`) alongside `A3.3-01`–`A3.3-05`, and incorporated 5 final pre-release items (`A3.3-06` streaming `read_image_prefix_for_preview` up to PNG `IEND`/JPEG `EOI` so 100+ MiB overflow files open instantaneously in Viewer, `A3.3-07` explicit buffer drops cutting transient peak RAM during overflow hides, `A3.3-08` full 5-tab Discreet Mode parity across `Analyze`/`About`/`Onboarding`, `A3.3-09` upgrading Phase 0 `docs/{architecture,threat-model,limitations}.md` + About/Onboarding copy to `v1.0` truth, and `A3.3-10` root `CHANGELOG.md` + RC version sync); updated [`docs/plans/README.md`](./docs/plans/README.md).
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-3.3-overflow-audit-fixes.md`, `docs/plans/README.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`7594868` + `v2` pre-1.0 freeze draft; zero code edited)



### `[2026-12-16 09:53 PHT]` — Upgrade Alpha 3.3 Plan (`v3`) with Single-Pass 6-Wave Execution Blueprint
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Upgraded [`docs/plans/alpha-3.3-overflow-audit-fixes.md`](./docs/plans/alpha-3.3-overflow-audit-fixes.md) from `v2` to `v3` (`Draft`, zero code modified), adding an ordered **Single-Pass Execution Blueprint (Waves 1–6)** detailing exact file targets, helper signatures (`read_image_prefix_for_preview`, `probe_sources_incompressible`, `parse_portable_settings`, `sync_discreet_idle_copy`, streaming PNG `IEND`/JPEG `EOI` prefix reading, buffer drops in `pipeline.rs`, CLI hint in `commands.rs`), 5-tab `Discreet Viewer Mode` Slint parity (including Hide quality pills & cover description), pre-1.0 doc updates, unit tests, and verification commands; synced [`docs/plans/README.md`](./docs/plans/README.md).
* **Files Changed:**
  * `MODIFIED`: `docs/plans/alpha-3.3-overflow-audit-fixes.md`, `docs/plans/README.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`7594868` + `v3` single-pass draft; zero code edited)



### `[2026-12-16 10:52 PHT]` — Complete Release Candidate 1 (`v1.0.0-rc.1` / Alpha 3.3): Pre-1.0 Feature Freeze & 2-Cycle E2E Audit Pass
* **Author / Contributor:** PastelSalt
* **Category:** `Feat`
* **Summary:** Executed all 6 waves of [`docs/plans/alpha-3.3-overflow-audit-fixes.md`](./docs/plans/alpha-3.3-overflow-audit-fixes.md) (`v3`) and bumped the release baseline to **`v1.0.0-rc.1`** while preserving `FORMAT_VERSION = 1` and `RibbonVault` v1 compatibility: extracted shared `is_sample_incompressible` in [`codec/mod.rs`](./crates/ribbon-core/src/codec/mod.rs) and added immediate intermediate buffer drops in [`pipeline.rs`](./crates/ribbon-core/src/pipeline.rs) (`A3.3-07`); added `--allow-overflow` CLI hints gated by header capacity in [`commands.rs`](./apps/ribbon-cli/src/commands.rs) (`A3.3-05`); added UTF-8 BOM stripping in [`portable.rs`](./apps/ribbon-ui/src/portable.rs) (`A3.3-03`); implemented streaming PNG `IEND`/Baseline JPEG `EOI` preview prefix loading (`read_image_prefix_for_preview`), shared `O(1)` 64 KiB Zstd probe across single & Dual-Ribbon budgets, and Discreet Mode neutral budget previews in [`state.rs`](./apps/ribbon-ui/src/state.rs) (`A3.3-02`, `A3.3-04`, `A3.3-06`); wired `sync_discreet_idle_copy` active-queue preservation, `arm_vault_container_path`/`on_pick_hide_cover` streaming reads, and 12-byte JPEG sniffing in [`main.rs`](./apps/ribbon-ui/src/main.rs)/[`worker.rs`](./apps/ribbon-ui/src/worker.rs) (`A3.3-01`); completed full 5-tab Discreet Mode camouflage across [`hide.slint`](./apps/ribbon-ui/ui/views/hide.slint), [`extract.slint`](./apps/ribbon-ui/ui/views/extract.slint), [`analyze.slint`](./apps/ribbon-ui/ui/views/analyze.slint), [`about.slint`](./apps/ribbon-ui/ui/views/about.slint), [`onboarding.slint`](./apps/ribbon-ui/ui/views/onboarding.slint), and [`widgets.slint`](./apps/ribbon-ui/ui/components/widgets.slint) (`A3.3-08`, plus Audit Pass #1 remediation hiding `Density:`/`bpp`/`bpnzAC` legend inside `StealthBudgetMeter`); upgraded [`docs/architecture.md`](./docs/architecture.md), [`docs/threat-model.md`](./docs/threat-model.md), and [`docs/limitations.md`](./docs/limitations.md) from Phase 0 baselines to `v1.0` reality (`A3.3-09`); and created [`CHANGELOG.md`](./CHANGELOG.md) (`A3.3-10`).
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings` (default & `--features experimental-cascade`): Passed (`0` warnings, re-run after final `widgets.slint`/`main.rs` edit).
  * `cargo test --workspace`, `cargo test --workspace --features experimental-cascade`, & `cargo test -p ribbon-core --all-features`: Passed (`0` failures across `ribbon-core` [`34 passed, 1 ignored`], `ribbon-eval` [`8` tests], `ribbon-ui` [`11 passed` incl. `parses_utf8_bom_prefixed_settings_json` & `discreet_budget_preview_omits_stego_terms_and_streaming_prefix_skips_tail`], `ribbon-cli`, `overflow_tail`, `dual_vault`, `bench_v1_vs_v2`, `experimental_cascade`, `fault_matrix`, `roundtrip_jpeg`, `roundtrip_png`, `vault_roundtrip`; `cargo test -p ribbon-ui` re-verified `11 passed, 0 failed` after final edit).
  * Portable `.\scripts\package-portable.ps1` + `dumpbin /dependents`: Built `dist/flower-ribbon-v1.0.0-rc.1-win64-portable.zip` (`8,780,050` B, SHA-256 `42f8d65b1a82c54b85dd02ad84269518446901506efab3365783fdb9897bd7f2`), `ribbon-ui.exe` (`16,001,024` B, SHA-256 `d845e3c961b2149269a4c918c444ae24065f88c8eacbe7802126824ae2a1b5bd`), and `ribbon-cli.exe` (`2,345,984` B, SHA-256 `cdabab7cdf8e695e09bee91fa5b56e4d910cc0f1ddc4981fa566868ad7b2fa80`); `dumpbin` confirmed `0` non-system CRT DLL imports.
  * Black-box `ribbon-cli.exe`: Confirmed `--allow-overflow` hint on capacity error for `samples/sample-1.png` (`need 209717824 bits, have 921282 bits`), absence of hint on tiny `16×16` PNG (`768` bits), and exact 25 MiB PNG & JPEG `--allow-overflow` round-trip SHA-256 matches.
  * Iterative Live Visual Audit (`PrintWindow` + `read_file` across 2 cycles): Cycle #1 caught lingering `Density:` / `bpp | bpnzAC` / `"distortion density"` text in `StealthBudgetMeter` while verifying UTF-8 BOM `ribbon-settings.json` load and instantaneous `1187 ms` Opt-1 launch of a 25 MiB overflow PNG; Cycle #2 inspected `p2_discreet_export.png`, `p2_discreet_inspect.png`, `p2_discreet_info.png`, `p2_cozy_hide.png`, plus `discreet_tab1_25m.png` and confirmed zero bugs/leaks. Temporary screenshots cleaned up.
* **Files Changed:**
  * `CREATED`: `CHANGELOG.md`.
  * `MODIFIED`: `Cargo.toml`, `scripts/package-portable.ps1`, `crates/ribbon-core/src/{codec/mod.rs,pipeline.rs}`, `apps/ribbon-cli/src/commands.rs`, `apps/ribbon-ui/{src/{main,portable,state,worker}.rs,ui/{app.slint,components/widgets.slint,views/{about,analyze,extract,hide,onboarding}.slint}}`, `docs/{architecture,limitations,threat-model}.md`, `docs/plans/{README,alpha-3.3-overflow-audit-fixes}.md`, `README.md`, `CODEMAP.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (`v1.0.0-rc.1 local commit`)



### `[2026-12-16 11:08 PHT]` — Release Flower Ribbon `v1.0.0` (Stable GA)
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Promoted the verified `v1.0.0-rc.1` baseline (`f8fa458`) to stable **`v1.0.0`**: updated version metadata across `Cargo.toml`, `scripts/package-portable.ps1`, Slint UI (`app.slint`, `about.slint`, `onboarding.slint`), technical specifications (`docs/{architecture,limitations,threat-model}.md`), [`CHANGELOG.md`](./CHANGELOG.md), [`README.md`](./README.md), [`CODEMAP.md`](./CODEMAP.md), and `LOG.md`; rebuilt and signed the static-CRT Windows `x86_64` portable release ZIP (`flower-ribbon-v1.0.0-win64-portable.zip`) and `SHA256SUMS.txt`.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p ribbon-ui` (`11 passed, 0 failed`), & `cargo test -p ribbon-cli --bin ribbon-cli` (`1 passed, 0 failed`): Passed (`0` warnings / failures; underlying core/CLI/UI logic identical to `f8fa458` 2-cycle full E2E pass).
  * Portable `.\scripts\package-portable.ps1` + `dumpbin /dependents` + `ribbon-cli.exe --version`: Built `dist/flower-ribbon-v1.0.0-win64-portable.zip` (`8,780,205` B, SHA-256 `ca097d35d2bfbafe4e9af71206e8a92e6b8e210df969b4d9e5ed57fbe2604f7d`), `ribbon-ui.exe` (`16,001,024` B, SHA-256 `1f21b4cd5763f8e3a56e1cf4f76df75154466aeab59592b2edb4a17cde35bd1e`), `ribbon-cli.exe` (`2,345,984` B, SHA-256 `9c4f83d9c9245bc4acbd0fc248f090eb95ca1fc78cd829feced2df38e2e277c0`, `ribbon-cli 1.0.0`), and `SHA256SUMS.txt` (`273` B); `dumpbin` confirmed `0` non-system CRT DLL imports.
* **Files Changed:**
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `CODEMAP.md`, `LOG.md`, `README.md`, `apps/ribbon-ui/ui/{app.slint,views/{about,onboarding}.slint}`, `docs/{architecture,limitations,threat-model}.md`, `scripts/package-portable.ps1`.
* **Branch / Commit Ref:** `main` (`v1.0.0` release tag)


### `[2026-12-21]` — Full E2E audit and v1.1 plan (documentation only, no code changed)
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Docs`
* **Summary:** Audited the repository at `aeb5a1e` (`v1.0.0`) with five read-only reviewers (core crypto/format, carriers/pipeline, CLI/eval/tests, UI logic, UI visual) and wrote [`AUDIT.md`](./AUDIT.md) (0 P0, 5 P1, 36 P2, 39 P3). Drafted [`docs/plans/v1.1-audit-fixes-and-mami-theme.md`](./docs/plans/v1.1-audit-fixes-and-mami-theme.md) (`v1`, status `Planned`) covering the fixes and the Mami Tomoe default-theme migration, and added it to [`docs/plans/README.md`](./docs/plans/README.md).
* **Checks & Results:**
  * `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace -j 2`: Passed (`0` failures; slowest test `bench_v1_vs_v2` ~170 s).
* **Files Changed:**
  * `CREATED`: `AUDIT.md`, `docs/plans/v1.1-audit-fixes-and-mami-theme.md`, `.cartographer/` (scope and per-segment reports, untracked).
  * `MODIFIED`: `docs/plans/README.md`, `LOG.md`.
* **Branch / Commit Ref:** `main` (uncommitted)


### `[2026-12-21]` — v1.1 Wave 0: test infrastructure, golden fixtures, CI gate
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Chore`
* **Summary:** Implemented Wave 0 of [`docs/plans/v1.1-audit-fixes-and-mami-theme.md`](./docs/plans/v1.1-audit-fixes-and-mami-theme.md) on branch `feat/v1.1-audit-theme`. Added `KdfParams::active()` and the test-only `test-fast-kdf` feature (dev-dependency of the app crates; `HideOptions`/`ExtractOptions::with_production_kdf()` force real parameters). Added committed synthetic covers and golden stego fixtures produced by the real `v1.0.0` CLI (`tests/fixtures/`, regenerated by `make_fixtures.py`) with `tests/golden_v1_0_0.rs`, plus `tests/synthetic_covers.rs` (no `samples/` dependency), `tests/cli_negative.rs` (4 `#[ignore = "V11-xx"]` red tests that reproduce audit findings CE-01, CE-02, CE-03), visible `SKIPPED` notices for sample-dependent tests, a Windows-only `peak_rss` assertion fix, `scripts/check.ps1`, and `.github/workflows/ci.yml`. Set `opt-level = 3` for `ribbon-core` and `ribbon-eval` in the dev profile. No production behaviour changed; `FORMAT_VERSION = 1` untouched.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings`: Passed (`0` warnings).
  * `cargo test --workspace -j 2 -- --test-threads=2`: Passed (`0` failures, 4 intentionally ignored red tests); execution time fell from about 6 min to about 70 s (`bench_v1_vs_v2` 170 s to 31 s, `roundtrip_jpeg` 52 s to 4 s). Argon2 was a minor cost; unoptimized engine code was the main one.
  * `cargo test -p ribbon-cli --test cli_negative -- --ignored`: 4 of 4 fail as expected (findings reproduced).
  * `cargo tree -p ribbon-cli|ribbon-ui -e normal,build,features`: `test-fast-kdf` absent from shipped graphs, present only with dev edges.
  * Audit correction: CE-01 is about password-file/trailing-newline handling, not leading/trailing spaces in env values; CE-05 root cause was unoptimized test builds, not Argon2.
* **Files Changed:**
  * `CREATED`: `tests/{common/mod.rs,golden_v1_0_0.rs,synthetic_covers.rs,cli_negative.rs}`, `tests/fixtures/{make_fixtures.py,covers/*,v1.0.0/*}`, `scripts/check.ps1`, `.github/workflows/ci.yml`.
  * `MODIFIED`: `Cargo.toml`, `crates/ribbon-core/{Cargo.toml,src/crypto/kdf.rs,src/pipeline.rs}`, `crates/ribbon-eval/{Cargo.toml,src/report.rs}`, `apps/ribbon-cli/Cargo.toml`, `apps/ribbon-ui/Cargo.toml`, `tests/{bench_v1_vs_v2,overflow_tail,roundtrip_jpeg,roundtrip_png}.rs`, `README.md`, `CODEMAP.md`, `AUDIT.md`, `LOG.md`, `docs/plans/v1.1-audit-fixes-and-mami-theme.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.1 Wave 1: core safety fixes
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Fix`
* **Summary:** Implemented Wave 1 of [`docs/plans/v1.1-audit-fixes-and-mami-theme.md`](./docs/plans/v1.1-audit-fixes-and-mami-theme.md). `FORMAT_VERSION = 1` and the on-disk format are unchanged; every golden `v1.0.0` fixture still extracts.
  * `CF-01` (`V11-01`): Dual-Ribbon re-rolled the random cascade suite when sealing, so most experimental dual hides failed; `seal_prepared_vault` now uses the suite chosen in `prepare_vault`. New test hides 16 times under `--features experimental-cascade` (failed on round 0 before the fix).
  * `CF-02` (`V11-02`): enabled `zeroize` on `argon2`, `blake3`, `chacha20`, `chacha20poly1305`; the Argon2id 128 MiB working memory is now allocated by us and zeroized after use (the crate frees it unwiped).
  * `CF-03` (`V11-03`): `decrypt_manifest` wipes the plaintext manifest `Vec`. The `CF-07` half (master key held in the plain `Manifest` array) is deferred: `Manifest` already zeroizes on drop, and a locked wrapper changes the manifest serialization surface.
  * `CF-04`, `CF-05` (`V11-04`): the sanitizer now guards `COM¹²³`, `LPT¹²³`, `CONIN$`, `CONOUT$`, trailing spaces before the extension dot, and strips bidi/zero-width/C1 characters; vault name de-duplication uses Unicode `to_lowercase`.
  * `CF-10` (`V11-05`): `overflow-checks = true` in `[profile.release]`.
  * `CP-04` (`V11-06`): `carrier::{MAX_IMAGE_PIXELS = 100 MP, MAX_IMAGE_DIM = 32,768, check_image_dimensions}` run on PNG `IHDR` and JPEG `SOF` before any buffer is allocated; JPEG also requires 8-bit precision, 1 to 4 components and sampling factors 1 to 4. `tests/input_caps.rs` (6 tests).
  * `CP-06` (`V11-07`, decision `D6` applied): new `pipeline::Overwrite {Refuse (default), Replace}` and `RibbonError::OutputExists`; `write_bytes_atomic` and `save_vault_entries_to_dir` take it, refusing atomically (`persist_noclobber`); `*_to_file` helpers always refuse when the output is the cover. CLI gained `--force` on `hide`, `hide-dual`, `extract`. The GUI keeps replace-on-save (native save dialogs already confirm) until Wave 4. This is a behaviour change for scripts. `CE-02` red tests are now active; `CE-01` and `CE-03` remain `#[ignore]` for Wave 2.
  * `CF-09` (`V11-08`): not changed. A cascade-suite file on a non-cascade build returns the uniform `AuthenticationFailed` on purpose; a distinct error would let an observer tell a cascade file from a clean image without the passphrase.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings` and with `--features experimental-cascade` (core, cli): Passed (`0` warnings).
  * `cargo test --workspace -j 2 -- --test-threads=2`: Passed (`0` failures, `2` ignored red tests); `golden_v1_0_0` 4/4 and `synthetic_covers` 8/8 also pass after the Argon2 change.
  * `cargo test -p ribbon-cli --features experimental-cascade --test experimental_cascade`: Passed (3 passed); the new dual test was red before `CF-01`.
* **Files Changed:**
  * `CREATED`: `tests/input_caps.rs`.
  * `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `apps/ribbon-cli/{Cargo.toml,src/commands.rs}`, `apps/ribbon-ui/src/{main.rs,worker.rs}`, `crates/ribbon-core/src/{error.rs,pipeline.rs,carrier/{mod,png,jpeg}.rs,crypto/{aead,kdf}.rs,format/{dual,sanitize,vault}.rs}`, `tests/{cli_negative,experimental_cascade,vault_roundtrip}.rs`, `README.md`, `LOG.md`, `CODEMAP.md`, `docs/plans/v1.1-audit-fixes-and-mami-theme.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.1 Wave 2: CLI correctness
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Fix`
* **Summary:** Wave 1 was committed as `6b1846c`. Wave 2 of [`docs/plans/v1.1-audit-fixes-and-mami-theme.md`](./docs/plans/v1.1-audit-fixes-and-mami-theme.md):
  * `CE-01` (`V11-10`): one shared `password::read_passphrase` for `hide`, `hide-dual`, `extract`, `ls` (whole value minus one trailing newline). `hide-dual` previously used only the first line of a password file, so a vault could not be reopened with the same file. Behaviour change: a multi-line `hide-dual` password file now means the whole file.
  * `CE-02` (`V11-11`): finished in Wave 1 (`--force`, cover protection); new exit code `7`.
  * `CE-03` (`V11-12`): `--allow-overflow` is now a clear error on `hide-dual` and `eval`.
  * `V11-13`: `schema_version: 1` in all `--json` output; mode names are stable strings (`png-v2`, `appended-tail`, ...) instead of `Debug` text.
  * `V11-14`: typed `CliError` (`apps/ribbon-cli/src/exit.rs`) with exit codes 1 to 7, documented in `README.md`.
  * `V11-15` deferred (Ctrl-C temp-file cleanup), see plan.
* **Checks & Results:**
  * `cargo test -p ribbon-cli --test cli_negative`: `16 passed, 0 ignored` (adds one black-box test per exit code and a JSON schema test; the CE-01 and CE-03 red tests are now green).
* **Files Changed:**
  * `CREATED`: `apps/ribbon-cli/src/exit.rs`.
  * `MODIFIED`: `apps/ribbon-cli/src/{commands,main,password}.rs`, `tests/cli_negative.rs`, `README.md`, `CODEMAP.md`, `LOG.md`, `docs/plans/v1.1-audit-fixes-and-mami-theme.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.1 Wave 3: carrier correctness
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Fix`
* **Summary:** Wave 2 was committed as `3deccc7`. Wave 3 of [`docs/plans/v1.1-audit-fixes-and-mami-theme.md`](./docs/plans/v1.1-audit-fixes-and-mami-theme.md). The embedder now chooses different coefficients than `v1.0.0` for the same inputs, but extraction never depends on the cost function: golden `v1.0.0` fixtures extract, and files from this build extract with the `v1.0.0` release binary (JPEG 4:2:0, 4:4:4, PNG v2 checked).
  * `CP-02`/`CP-03` (`V11-20`): UERD costs indexed a zigzag quantization table with natural-order positions and assumed raster block order, but `dct-io` returns natural-order blocks in MCU order. Added `JpegMeta::{y_qtable_natural, y_block_raster_map}` (and `y_v_samp`, `num_components`), hand-computed unit tests for 4:2:0, 4:2:2, 4:4:4 and grayscale. Result: 3 to 8 % fewer modified coefficients ([`docs/benchmarks-v1.1.md`](./docs/benchmarks-v1.1.md)).
  * `CP-01` (`V11-21`): wet-paper STC fills only about 40 % of the nominal dry capacity (measured 37 to 57 %). `capacity_of_jpeg` now reports `0.33 x` nominal (`JPEG_STC_PRACTICAL_FRACTION`), so the gate fails early with the real number and `--allow-overflow` falls back to `AppendedTail`. Embedding success near the gate depends on the random key (2 to 5 % of keys fail at 28 to 33 % of nominal), so `hide` retries with a fresh key up to 5 times when STC cannot place a payload that passed the gate. `inspect` shows the smaller, honest maximum. Decision `D8` applied as planned.
  * `CP-05` (`V11-22`): PNG re-encoding dropped every ancillary chunk. `copy_colour_chunks` re-inserts `iCCP`, `sRGB`, `gAMA`, `cHRM`, `pHYs` from the cover; text, time and EXIF chunks are still dropped; `tRNS` is not copied (an LSB change could flip pixels to or from an RGB colour key). New `HideOptions::strip_metadata` and `--strip-metadata` drop the colour chunks too.
  * `CP-07` (`V11-23`): `png-v2/v3/v4` and Dual-Ribbon refuse covers above 16 MP (`MAX_STC_PIXELS`) with a message pointing to `png-v1`; measured about 100 B/pixel and 30 to 85 s at 4 MP. The 24 MP calibration run was not done.
  * `CE-06`, `CE-08` (`V11-24`): RS estimator uses standard 4-pixel row groups, no `.abs()` on the estimate, a no-real-root fallback, and a calibration test on a known LSB rate; chi-square degrees of freedom are pairs minus 1, sparse data reports no conclusion.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings`: Passed (`0` warnings).
  * `cargo test --workspace -j 2 -- --test-threads=2`: Passed (`0` failures, `1` pre-existing ignored benchmark); the JPEG capacity test passed 6 consecutive runs.
* **Files Changed:**
  * `CREATED`: `docs/benchmarks-v1.1.md`.
  * `MODIFIED`: `crates/ribbon-core/src/{carrier/{mod,jpeg,png}.rs,pipeline.rs,format/dual.rs}`, `crates/ribbon-eval/src/steganalysis.rs`, `apps/ribbon-cli/src/commands.rs`, `tests/{synthetic_covers,input_caps}.rs`, `LOG.md`, `README.md`, `docs/limitations.md`, `docs/plans/v1.1-audit-fixes-and-mami-theme.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.1 Wave 4: UI logic (partial)
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Fix`
* **Summary:** Wave 3 was committed as `1b740a5`. Wave 4 of [`docs/plans/v1.1-audit-fixes-and-mami-theme.md`](./docs/plans/v1.1-audit-fixes-and-mami-theme.md), the parts that can be unit-tested without driving the window:
  * `UL-01` (P1, `V11-30`): the Hide cover picker, Analyze cover picker and Extract container loader now read and decode on a worker thread (`run_off_thread`) and build the Slint image on the UI thread (`PreviewPixels` is `Send`). The JPEG preview path (zune) now checks the header against `MAX_IMAGE_PIXELS`/`MAX_IMAGE_DIM` before decoding; PNG already did via Wave 1.
  * `UL-02` (P1, `V11-31`, decision `D5` applied): generated passphrases are 6 words from a new 256-word list plus 4 digits (about 61.3 bits, rejection-sampled, no modulo bias; was about 34 bits). The meter is bit-based with no dictionary credit and only says "Strong" at 60 bits or more; generated passphrases show their real entropy. Generator returns an error instead of panicking (`UL-16`).
  * `UL-06`, `UL-15` (`V11-35`): Lock & Wipe now also drops unsent Quick Notes from both Hide queues, a poisoned vault mutex is wiped through `into_inner()`, and the wording says what is actually cleared (Slint copies are cleared, not zeroized).
  * `UL-07` (`V11-36`): vault summaries, default save name and the fresh-cover prompt have Discreet variants; Debug names (`PngV2HillStc7`) are gone; a unit test scans every Discreet string against a banned-term list.
  * `UL-08` (`V11-37`): README, About, onboarding, `limitations.md` and `threat-model.md` now say the app writes no Registry/`%AppData%` entries itself but Windows file dialogs may record recent files.
  * `UL-09` (part of `V11-38`): Hide refuses a save location that is the cover. `UL-10` (`V11-39`): Explorer is launched from `%SystemRoot%`. `UL-13` (`V11-3A`): settings parse field by field, are size-bounded and are written through a temp file. `UL-14` (part): the file picker no longer holds a `RefCell` borrow across the dialog. `UL-19`: `build.rs` uses `CARGO_CFG_TARGET_OS` and `rerun-if-changed`.
  * Deferred (need Slint changes that cannot be verified headlessly): `V11-32` cancel/per-job state/bounded budget job, `V11-33` wall-clock idle lock and lock on suspend, `V11-34` clipboard history exclusion, extract-collision prompt, window-parented dialogs.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings`: Passed (`0` warnings).
  * `cargo test --workspace -j 2 -- --test-threads=2`: Passed (`0` failures); `ribbon-ui` 21 tests (was 11), including passphrase bit math, the Discreet string scan, partial settings parse, Explorer argument and same-file guard.
  * Not verified: the changed Slint callbacks were compiled but not exercised by hand in the running window.
* **Files Changed:**
  * `CREATED`: `apps/ribbon-ui/src/wordlist.rs`.
  * `MODIFIED`: `apps/ribbon-ui/{build.rs,src/{main,state,portable}.rs,ui/views/{about,onboarding,settings}.slint}`, `README.md`, `CODEMAP.md`, `LOG.md`, `docs/{limitations,threat-model}.md`, `docs/plans/v1.1-audit-fixes-and-mami-theme.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.1 Wave 5: accessibility primitives
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Feature`
* **Summary:** Wave 4 was committed as `47dca98`. Wave 5 of [`docs/plans/v1.1-audit-fixes-and-mami-theme.md`](./docs/plans/v1.1-audit-fixes-and-mami-theme.md), done before the theme so the new look sits on accessible controls (`UV-01`, `UV-06`, `UV-08`, `UV-16`):
  * `V11-40`: new `RibbonFocusable` (a `FocusScope`) in `components/widgets.slint`: Tab focus, Enter/Space activation, `accessible-role: button`, label, description and default action, and a shared 2 px focus ring (`RibbonTheme.focus-ring`, drawn 3 px outside the control).
  * `V11-41`: migrated `RibbonButton`, `NavButton`, the Hide quality pills, accent swatches and onboarding dots. New `RibbonIconButton` (28 x 28 hit area, label "Remove <file name>") replaces the 13 px "x" text buttons in both queues.
  * `V11-42`: Ctrl+1 to Ctrl+5 switch tabs; Esc still closes onboarding; the budget gauge exposes tier, percent and density to screen readers.
  * `V11-43`: `StatusBanner` draws a check or exclamation glyph and is announced as "Success:" or "Problem:".
  * Not done: a skip-to-content shortcut, `accessible-*` on the remaining `CheckBox`-adjacent text click targets, and the manual verification below.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings`: Passed. Correction: the Wave 4 clippy result was reported from a shell whose output was swallowed; running it properly showed one real warning (the test-only `DISCREET_BANNED_TERMS` constant was compiled into the app). Fixed here.
  * `cargo test --workspace -j 2 -- --test-threads=2`: Passed (`0` failures).
  * Slint compiles. **Not verified:** keyboard-only walkthrough of all 5 tabs and a Windows Narrator pass on Hide and Extract (planned manual checks); nobody has seen the focus ring or the banner glyph in the running window yet.
* **Files Changed:**
  * `MODIFIED`: `apps/ribbon-ui/ui/{app.slint,theme.slint,components/widgets.slint,views/{hide,settings,onboarding}.slint}`, `apps/ribbon-ui/src/state.rs`, `LOG.md`, `docs/plans/v1.1-audit-fixes-and-mami-theme.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.1 Wave 6: Mami theme (core)
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Feature`
* **Summary:** Wave 5 was committed as `8551c78`. Wave 6 applied with the plan's recommended decisions (`D1` renumber, `D2` derived colours approved, `D3` palette-only name, `D4` fonts, `D7` plain copy), as the owner asked me to decide.
  * `V11-51`/`V11-52`: `theme.slint` rewritten around theme families. Ids: 0 Tea Party (Mami light, new default), 1 Midnight Tea (Mami dark), 2 to 5 the four legacy themes. New tokens `accent-text`, `border-strong`, per-theme `text-on-accent` (dark ink on gold), `focus-ring`, `font-display`, `mami`/`legacy-id`/`dark-ui` flags; Mami cards are opaque with 6 px radius and no blur. Discreet mode still overrides everything with the neutral palette. Status colours were retuned so they work as text. Old token names stay, so views kept compiling.
  * `V11-53`: settings carry `theme_version`; files without it are migrated (old 0 becomes Mami, 1 to 3 become 3 to 5); ids clamp to 0..=5; the random-theme presets and the theme list were updated. Accent swatches are hidden for the Mami themes (fixed gold).
  * `V11-54` (part): secondary buttons and quality pills use `border-strong`; accent used as text now uses `accent-text` (`UV-03`).
  * `V11-5B` (part): loud copy removed ("Surprise Me!", "Tuck ...", "Extra Sneaky", "Pro / Lab Tuning Is Tucked Away").
  * `V11-5C`: `scripts/contrast-check.py` checks Mami light and dark token pairs (4.5:1 text, 3:1 outlines and focus ring) and that every hex still exists in `theme.slint`; it runs in `scripts/check.ps1`. It caught `border-strong` at 2.77:1 on the sidebar; changed to `#917647`.
  * **Deliberately not done (needs your call or a viewer):** `V11-50` bundled fonts (downloading Playfair Display and Plus Jakarta Sans needs your OK; headings use Windows' Georgia in Mami for now); `V11-55` themed std-widgets (Switch, ComboBox, SpinBox keep the stock look); `V11-56` ornaments, `V11-57` brand mark, `V11-58` gauge redesign, `V11-59` numerals, `V11-5A` lace pattern; the 9 to 11 px text-size pass (`UV-05`). Legacy themes still use white text on their accents.
* **Checks & Results:**
  * `cargo clippy --workspace --all-targets -- -D warnings`: Passed. `cargo test --workspace -j 2 -- --test-threads=2`: Passed; `ribbon-ui` 22 tests (new: legacy theme migration). `python scripts/contrast-check.py`: passed.
  * **Not verified:** nobody has looked at the new theme in the running window; contrast is checked on token pairs only, not on rendered screens.
* **Files Changed:**
  * `CREATED`: `scripts/contrast-check.py`.
  * `MODIFIED`: `apps/ribbon-ui/ui/{theme.slint,components/widgets.slint,views/{hide,settings,onboarding}.slint}`, `apps/ribbon-ui/src/{main,portable}.rs`, `scripts/check.ps1`, `LOG.md`, `docs/plans/v1.1-audit-fixes-and-mami-theme.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.2 Phase 0: double-click and overflow button
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Fix`
* **Summary:** Plan in [`docs/plans/v1.2-ui-redesign.md`](./docs/plans/v1.2-ui-redesign.md). Wave 6 was committed as `041e62e`.
  * Double click (Wave 5 regression): `RibbonFocusable` now has `focus-on-click: false`, so the focus layer no longer swallows the first mouse press. Verified with a real single mouse click on an onboarding step dot (it changed step at once). Tab focus is unchanged.
  * Overflow: the engine was fine (CLI overflow into PNG and JPEG covers worked) and a new unit test shows oversized payloads give tier 5 for PNG and JPEG covers. The app, however, disabled "Create" whenever the size check ended in tier 4 (any measuring error) and showed the reason only below the fold. The button is no longer tied to the gauge; the hide job reports the exact error. **The reporter's exact failure was not reproduced**, so this is a fix for the most likely cause, not a confirmed one.
* **Checks & Results:** clippy `-D warnings` passed; `ribbon-ui` 23 tests passed. Only one control type was clicked by hand.
* **Files Changed:** `MODIFIED`: `apps/ribbon-ui/ui/{components/widgets.slint,views/hide.slint}`, `apps/ribbon-ui/src/state.rs`, `LOG.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.2 Phase 1: design-system components
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Feature`
* **Summary:** Phase 0 was committed as `6db9f58`. Phase 1 of [`docs/plans/v1.2-ui-redesign.md`](./docs/plans/v1.2-ui-redesign.md): new `components/ds.slint` with `PrimaryButton` (48 px), `PageTitle`, `HelperText`, `StepIndicator`, `DropZone`, `FitMeter`, `Notice`, `SummaryRail`, `MoreOptions`, `SuccessCard`, `TopBar`; type and spacing tokens and the `SummaryItem` struct in `theme.slint`; `RibbonButton` got a `label-size`. All interactive parts use the Wave 5 focus layer.
  * `ribbon-ui --ds-gallery [--dark]` opens `ui/gallery.slint` with every component and sample data so the look can be reviewed without the real screens. The real app is unchanged.
  * Looked at in the running gallery (light and dark): step pills, drop zone (empty and filled), fit meter, overflow notice, summary rail, top bar. Fixed two layout issues found there (Settings button not centred in the bar, tip card stretching).
* **Checks & Results:** clippy `-D warnings` and `ribbon-ui` tests passed; contrast script passed. **Not done:** real drag-and-drop from Explorer (the drop zone is a click target for now), `SuccessCard` and the bottom of the gallery were only partly viewed (the window could not be scrolled from the background).
* **Files Changed:** `CREATED`: `apps/ribbon-ui/ui/{components/ds.slint,gallery.slint}`. `MODIFIED`: `ui/{theme.slint,app.slint,components/widgets.slint}`, `src/main.rs`, `LOG.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)


### `[2026-12-21]` — v1.2 Phase 2 and the new icon: guided Hide flow, top bar
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Feature`
* **Summary:** Phase 1 was committed as `7d12e07`.
  * **Guided Hide screen** (`ui/views/hide_flow.slint`, `HideFlowView`): four steps (Photo, Files, Password, Save) with a step bar, a "Your choices" summary on the right, one big footer button, plain-language fit meter, a "Write a note instead" option, and a result screen with "Show in folder" / "Hide another". It uses the same properties and callbacks as the classic screen, so the Rust code did not change except for one helper (`file-label`, shows file names instead of full paths). The overflow case shows a calm card ("These files are bigger than this photo can hide inside") and the main button stays enabled. On the Save step the main button reads "Choose where to save" until a place is chosen, then "Hide now". Quality modes and the decoy vault moved under "More options"; "Decoy vault (advanced)..." opens the classic screen, which has a "Back to guided view" button.
  * **Top bar** replaces the sidebar: logo, Hide / Open tabs and a Tools menu (Photo lab, Settings, About). Ctrl+1..5 still switch pages. Default window height is now 640 px so the footer button is visible on a 1366x768 screen with the taskbar.
  * **New icon**: a gold ribbon bow with a keyhole knot on a dark tea-brown tile, hand-drawn by `scripts/make-icon.py` (Pillow, no downloads). Writes `flower_ribbon.ico` (16 to 256 px), the 64 px window icon, a 512 px preview and `icon-source.svg`. It is also shown in the top bar. Checked at 16, 32, 48 and 64 px.
  * **Checked by hand in the running app:** picked a PNG cover, added a 293 KiB file (overflow), generated a password, chose a save path in the dialog, pressed "Hide now (bigger file)". The job finished and the result screen showed; the output file was 423 KB. The success card text was reworded after that run and was not looked at again.
* **Checks & Results:** `cargo clippy --workspace --all-targets -- -D warnings` clean; full `cargo test --workspace` passed; contrast script passed.
* **Not done / known gaps:** the Open tab still shows the classic vault screen (Phase 3); no drag and drop from Explorer; onboarding card still shows the old flower mark and old wording ("Overflow Mode"); the JPEG path, "Write a note" and dark/Discreet themes were not clicked through in the new flow; fonts are still Georgia; keyboard-only and Narrator walkthrough not done.
* **Files Changed:** `CREATED`: `ui/views/hide_flow.slint`, `scripts/make-icon.py`, `assets/{flower_ribbon_512.png,icon-source.svg}`. `MODIFIED`: `ui/app.slint`, `ui/components/ds.slint`, `src/main.rs`, `assets/{flower_ribbon.ico,flower_ribbon_64.png}`, `docs/plans/v1.2-ui-redesign.md`, `LOG.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)

### `[2026-12-21]` — v1.2 Phase 3: guided Open screen, welcome card
* **Author / Contributor:** Claude Code (requested by PastelSalt)
* **Category:** `Feature`
* **Summary:** Phase 2 and the icon were committed as `97cf439`.
  * **Guided Open screen** (`ui/views/open_flow.slint`, `OpenFlowView`): Photo, Password, Files. "Try the sample photo", Enter in the password box opens, a wait notice during the cooldown after a wrong password, tick-box file list with Select all / none, and "Save selected" / "Save all" in the footer. Uses the same properties and callbacks as the classic vault screen; "More tools (preview, add files, re-pack)..." opens the classic screen, which has a "Back to guided view" button.
  * **Welcome card**: new logo and plain wording for the default (simple) mode. Discreet and pro wording are unchanged.
  * **Checked by hand:** welcome card Try Demo, Next, Open with the demo password, file list with two files shown, buttons enabled. "Save selected" / "Save all" and a wrong password were NOT clicked.
* **Checks & Results:** clippy `-D warnings` clean; `ribbon-ui` tests 23 passed (engine crates untouched since the last full run).
* **Not done:** Narrator and keyboard-only pass; screenshots for the docs; README/CODEMAP update for the new screens; Discreet and dark themes in the new screens; bundled fonts (needs download approval).
* **Files Changed:** `CREATED`: `ui/views/open_flow.slint`. `MODIFIED`: `ui/app.slint`, `ui/views/onboarding.slint`, `docs/plans/v1.2-ui-redesign.md`, `LOG.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)

### `[2026-12-21]` — v1.2 consistency pass
* **Author / Contributor:** Claude Code (requested by PastelSalt: "ui looks terrible and inconsistent")
* **Category:** `Fix`
* **Summary:** Photo lab, Settings and About still had the old look next to the new guided screens. Page titles now use the same serif 28 px style, section headings use the serif 20 px style with plain names (Appearance, Privacy and safety, Hiding engine, Saving your settings, Report), page padding is 24 px everywhere, the Tools menu closes after a choice and the Tools button is highlighted while a Tools page is open. The summary rail lines up with the first card, and the photo drop zone is taller so step 1 is not mostly empty.
* **Checks & Results:** clippy `-D warnings`, `ribbon-ui` tests and contrast script passed. Looked at Hide step 1, Photo lab and Settings (Settings only before the final padding change). About, the dark theme and the inside cards of Settings (switch rows, theme studio) were not restyled or checked.
* **Files Changed:** `MODIFIED`: `ui/app.slint`, `ui/views/{settings,about,analyze,hide_flow,open_flow}.slint`, `LOG.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)

### `[2026-12-21]` — v1.2 restyle: custom controls, soft surfaces
* **Author / Contributor:** Claude Code (requested by PastelSalt: "all of it ... looks like a java ui")
* **Category:** `Feature`
* **Summary:** The "Java" look came from the stock Slint form widgets, thin boxed outlines, 4-6 px corners, tiny text and beige-on-beige surfaces. Changes:
  * New `components/controls.slint` with our own `LineEdit`, `TextEdit`, `Switch`, `CheckBox`, `ComboBox` (popup list) and `SpinBox` (minus / plus). Same names and properties as the std ones, so views only changed their import.
  * Radii now 20 px (cards) and 12 px (controls) instead of 6 / 4 px. This deliberately departs from the squarer v1.1 Mami spec.
  * Cards have no outline and use a soft shadow; buttons are pills, secondary buttons are tonal (no outline); the top bar and the bottom action bar are white surfaces with a shadow; the canvas is a deeper cream (`#f7efdf`, contrast script updated).
  * Drop zone is a white card with a gold arrow badge; summary rail aligned; text floor is 12 px; Settings rows use the 15 px / 13 px scale; empty accent-swatch row hidden.
* **Checked by hand:** Hide step 1, Settings (top part), welcome card, Open files step. Fixed misaligned checkbox rows found on the way.
* **Checks & Results:** clippy `-D warnings`, `ribbon-ui` tests, contrast script passed.
* **Not done / known gaps:** lower half of Settings, About, Photo lab, Hide steps 2-4, the classic (advanced) screens and the dark and Discreet themes were not looked at after this change; some may still show spacing or colour slips. Switches have the generic spoken name "Switch". Fonts are still Georgia and the system font.
* **Files Changed:** `CREATED`: `ui/components/controls.slint`. `MODIFIED`: `ui/theme.slint`, `ui/components/{widgets,ds}.slint`, `ui/views/*.slint`, `scripts/contrast-check.py`, `LOG.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)

### `[2026-12-21]` — v1.2 fonts, wizard card, new icon
* **Author / Contributor:** Claude Code (requested by PastelSalt: "still looks terrible", downloads approved)
* **Category:** `Feature`
* **Summary:**
  * **Fonts bundled** (owner approved the download): Plus Jakarta Sans (body) and Fraunces (headings), both SIL OFL, in `apps/ribbon-ui/assets/fonts/` with licence texts and a README. Loaded with `import` in `app.slint`; `default-font-family` set on the window. Variable weights render (bold titles and labels look right).
  * **Layout:** Hide and Open steps now sit in one large white wizard card (`WizardCard` in `ds.slint`) with the step content on the left and a tinted "Your choices" panel on the right, instead of loose boxes floating on the beige page.
  * **New icon:** a cream five-petal flower with a keyhole centre and two dark ribbon streamers on a warm gold tile (the earlier bow with glow is gone). `scripts/make-icon.py` regenerates the .ico (16-256), 64 and 512 px PNGs and the SVG.
* **Checked by hand:** Hide step 1 in the running app. The Open screen, Settings, About, Photo lab and Hide steps 2-4 were not looked at after the layout change.
* **Checks & Results:** clippy `-D warnings`, `ribbon-ui` tests, contrast script passed.
* **Files Changed:** `CREATED`: `assets/fonts/*`. `MODIFIED`: `ui/app.slint`, `ui/gallery.slint`, `ui/theme.slint`, `ui/components/ds.slint`, `ui/views/{hide_flow,open_flow}.slint`, `scripts/make-icon.py`, `assets/flower_ribbon*`, `assets/icon-source.svg`, `LOG.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)

### `[2026-12-21]` — v1.2 pivot: Tauri front end prototype (Hide wizard)
* **Author / Contributor:** Claude Code (requested by PastelSalt: "research how to do a UI in Rust... replace Slint if necessary" -> "go with tauri")
* **Category:** `Feature`
* **Summary:**
  * **Why:** the Slint redesigns still read as a toolkit look. Research (ruststudio comparison, 2025 Rust GUI survey) pointed to a web front end in Tauri 2 for a designed look; WebView2 ships with Windows 11.
  * **New crate `crates/ribbon-gui-core`:** the Slint-free helpers copied from `apps/ribbon-ui/src/state.rs` (queue sources, fit/budget calculation, password strength and generator, streaming image reader, wordlist). The original stays until the Slint app is retired.
  * **New app `apps/ribbon-app` (Tauri 2):** Rust commands `pick_cover`, `cover_from_path`, `pick_files`, `files_from_paths`, `check_fit`, `password_strength`, `generate_password`, `pick_output`, `hide`, `reveal`. The page never gets file contents, only paths and small summaries; the hide job runs on a blocking worker thread; the password is wiped after use. `ribbon-core` and the file format are untouched.
  * **UI (`apps/ribbon-app/ui`, plain HTML/CSS/JS, no build step):** Tea Party design system (Fraunces + Plus Jakarta Sans, bundled), top bar, stepper, one wizard card with a "Your choices" side panel that also holds the live "Will it fit?" meter, eyebrow + heading + lede hierarchy, drop zones with drag and drop, password strength bars, optional hiding quality, success screen with falling petals. Motion: direction-aware staggered step transitions, tick pop, shimmering meter, hover lift, button nudge when a step becomes ready, Enter = next, Esc = back, reduced-motion respected.
  * **Not done yet:** Open flow, Tools (Settings, About, Photo lab), Discreet/Midnight themes, Quick Notes via a proper dialog (uses a basic prompt), accessibility walkthrough.
* **Checked by hand:** photo pick -> Files -> add file -> Password screens in the running app (real engine capacity and fit values came back). The password strength typing, Save step, final hide and success screen were NOT clicked through (app window focus blocked background control).
* **Checks & Results:** `cargo clippy -p ribbon-app -p ribbon-gui-core -D warnings` clean. No Rust tests added yet for the new crates.
* **Files Changed:** `CREATED`: `crates/ribbon-gui-core/*`, `apps/ribbon-app/*`. `MODIFIED`: `Cargo.toml`, `Cargo.lock`, `LOG.md`.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)

### `[2026-12-21]` — v1.2 Tauri app: the rest (Open, Tools, themes)
* **Author / Contributor:** Claude Code (requested by PastelSalt: "passable. now do the rest")
* **Category:** `Feature`
* **Summary:**
  * **Open wizard** (Photo, Password, Files): drop or pick a photo, "Try the sample photo" (built in memory, password `ribbon`), wrong-password message with the growing cooldown, tick list with an in-memory preview (text, images, binary info), Save selected (never overwrites: `name (1).ext`), Lock it again. Idle lock and lock-when-hidden follow the settings.
  * **Tools:** Photo lab (drop a photo and a file, full hide and open round trip in memory, plain-English verdict, before/after slider, metric cards), Settings (theme, reduced motion, Discreet mode, remove dates, idle lock, quality, compression, size limit, welcome card, save or remove the portable `ribbon-settings.json`), About (what it does and does not do).
  * **Themes:** Tea Party (light), Midnight Tea (dark), Discreet (neutral blue-grey with neutral wording), reduced motion.
  * **Welcome card** with "Try the sample photo"; notes use a proper dialog instead of the browser prompt.
  * **Privacy fix:** WebView2 would have kept its profile in `%LOCALAPPDATA%`, which breaks the "no AppData writes" promise. The window is now created with a profile folder in the temp directory, wiped at start and exit.
  * **Bug found by testing:** with no capability file Tauri blocked event use, so drag and drop would have silently failed. Added `capabilities/default.json`.
  * **Code:** `ui/js` split into ES modules (`core.js` Flow engine, `hide.js`, `open.js`, `tools.js`, `main.js`); `ribbon-gui-core` gained `portable.rs` and the demo keepsake; the backend gained settings, open, save and analyze commands.
* **Checked by hand:** drove the real app through WebView2's local debug port (script outside the repo): welcome card, Hide steps 1-4, a real hide through the backend, Open with a wrong then right password, file list, text preview, lock, sample photo, Photo lab result, Settings, About, dark theme, Discreet mode in light and dark. Screens looked right in all of them.
* **Not checked:** native file dialogs for Save selected, Save as and the Photo lab pickers (backend code only, `free_destination` unit tested); JPEG photos through Open and the lab; a high-DPI or small window; keyboard-only and Narrator walkthrough; the Discreet coaching copy from the Rust budget still uses the standard wording.
* **Checks & Results:** `cargo clippy -p ribbon-app -p ribbon-gui-core --all-targets -D warnings` clean; `ribbon-gui-core` 6 tests and `ribbon-app` 5 tests pass. Full workspace test run not repeated.
* **Files Changed:** `CREATED`: `apps/ribbon-app/ui/js/*`, `ui/pages.css`, `capabilities/default.json`. `MODIFIED`: `apps/ribbon-app/src/main.rs`, `ui/index.html`, `Cargo.toml` files, `crates/ribbon-gui-core/*`, `README.md`, `CODEMAP.md`, `.gitignore`, `LOG.md`. `DELETED`: `ui/app.js` (replaced by modules).
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)

### `[2026-12-21]` — v1.2: Slint app replaced by the Tauri app
* **Author / Contributor:** Claude Code (requested by PastelSalt: "Replace Slint")
* **Category:** `Refactor`
* **Summary:**
  * **Removed** `apps/ribbon-ui` (26 tracked files plus the uncommitted v1.2 Slint work: Open flow, custom controls, fonts) and the `slint`, `slint-build`, `arboard`, `winresource` and `zune-jpeg` workspace dependencies. The committed Slint history stays in git.
  * `ribbon-gui-core` now owns the shared logic, including the tests moved from `state.rs` (20 pass; the three that only exercised Slint image types were dropped).
  * **Launch argument kept:** `Flower Ribbon.exe photo.png` (or dropping a photo on the exe) opens at the password step, like the old `Opt-1`. Verified.
  * **Release build:** the `tauri` dependency now has `custom-protocol`, so release builds embed the UI instead of looking for a dev server. `package-portable.ps1` now builds `ribbon-app` and ships `Flower Ribbon.exe`; `check.ps1` guards `ribbon-app`; `make-icon.py` writes into `apps/ribbon-app`; an `experimental-cascade` feature was added to `ribbon-app` so the script's flag still resolves.
  * **Contrast gate rewritten** to read the real CSS tokens for all four themes. It found two failures in the new UI, both fixed: light `--line-strong` (outlines, 2.04:1, now `#9c8250`) and Discreet gold behind white text (4.28:1, now `#4f6fa5`).
  * Docs: README, CODEMAP, CHANGELOG (Unreleased v1.2), PROJECT-SPECS (note that section 11 is the old toolkit).
  * Deleted the leftover `%LOCALAPPDATA%\dev.pastelsalt.flowerribbon` folder from my first prototype runs; later runs write nothing there.
* **Checks & Results:** `cargo clippy --workspace --all-targets -D warnings` clean, `cargo test --workspace` all pass, contrast check passes, launch argument verified through the debug port.
* **Not done:** a release build (`package-portable.ps1`) was not run, so `Flower Ribbon.exe`, its size and the WebView2 behaviour in release are unverified; Windows 10 without WebView2 is untested; keyboard and Narrator walkthrough; native file dialogs.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)

### `[2026-12-21]` — v1.2: Moeko Works credit and logo, UI polish
* **Category:** `Feature`
* **Summary:**
  * Added the Moeko Works logo (`ui/brand/moekoworks-logo.svg`, copied from the portfolio repo's `public/brand`) in the top bar ("Flower Ribbon by Moeko Works"), the About page, and the welcome card. It is hidden in Discreet mode (top bar). Dark themes put it on a light pill so it stays readable. The `tauri.conf.json` bundle now names Moeko Works as publisher and copyright holder.
  * The wizard card now stretches down to the footer so nothing floats in empty space.
  * Keyboard: Tools menu opens with focus on its first item, arrow keys move, Esc closes and returns focus; dialogs keep Tab focus inside; settings switches expose `role="switch"`.
  * While locking or opening, the footer explains the pause ("slow on purpose") instead of going blank.
  * Fit meter and Discreet wording are re-checked on startup so a saved Discreet or compression setting is reflected immediately.
* **Checks & Results:** clippy `-D warnings` clean for `ribbon-app`, contrast check passes, scripted end-to-end run (hide, wrong and right password, preview, lock, sample, Photo lab) passes, screenshots of top bar, About, welcome and dark theme reviewed.
* **Not done:** keyboard and Narrator walkthrough with a real screen reader; release build.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)
* **Header reorganised (same day):** the name now carries a "Free steganography tool" tagline underneath, and the Moeko Works credit moved to the right ("Made by [logo]", divider, links to About) next to Tools. Tagline and credit hide in Discreet mode; below 1000 px the "Made by" text drops, below 820 px both hide. Checked in light and dark.


### `[2026-12-21]` — Tauri app audit and fixes (`docs/audit-v1.2-tauri-app.md`)
* **Category:** `Audit` + `Fix`
* **Summary:** Audited layout (5 window sizes), accessibility (all pages), every Rust command and the front end, then fixed all findings in one pass: strict CSP (was `null`); `open_folder` and `reveal` no longer launch files; the vault is locked on every page start; no whole-file read before the size check on covers; right-click menu, F5, Ctrl+R/P/U/S and Ctrl+wheel zoom blocked; Discreet mode now also changes the native window title, header name and hides every Moeko Works credit; compact spacing so the "Will it fit?" panel is fully visible at 1100x740; Esc in a field no longer goes back a step; the stage is no longer `aria-live` (focus moves to the step heading instead); high-contrast (`forced-colors`) styles; a message when folders are dropped.
* **Checks & Results:** clippy `-D warnings` clean; scripted end-to-end run passes; verified in the running app: no CSP violations, native title switches to "Notes" and back, meter above the footer, Esc stays in a password field, context menu blocked, folder toast shown.
* **Not done:** release build (CSP and `custom-protocol` are only exercised in debug so far), screen-reader pass, taskbar icon in Discreet mode.
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)
* **Back/Next bar moved into the card (same day):** the full-width footer is now a slim row inside the wizard card, under the step, so it no longer dominates the window. The router moves it into the active page's card. Scripted run still passes.

* **Back/Next moved again (same day):** now at the top of the "Your choices" side panel (buttons side by side, hint line under them), above the choices. The footer bar is gone from the window. Scripted run passes.

* **Clipped UI fixed (same day):** buttons in the side panel now wrap onto separate full-width rows when their labels are long ("Lock it again" / "Save selected (2)" were cut off), and file names in the opened-files list wrap instead of ending in an ellipsis. A scan of every step of both wizards plus Photo lab, Settings and About at 1100 and 880 px found no other clipped or overflowing text.

* **Note dialog redesigned (same day):** wider dialog with full-width fields, an optional name (cleaned to a plain .txt file name), a taller note box with a live character count, Add disabled until there is text, Ctrl+Enter to add, focus lands in the note box, Discreet-safe wording.

* **Notes are editable (same day):** each note row has a pencil button that reopens the note dialog with its name and text filled in ("Save changes"); Cancel keeps the original. The row now shows the character count instead of a second "Note" label. Tested in a separate build so a running window was not disturbed.


### `[2026-12-21]` — Quality-of-life batch
* **Category:** `Feature`
* **Summary:** Test-open on the done screen (type the password again; nothing saved) via new `verify_output`; undo toast after removing a file; Caps Lock warning on both password fields; Copy button for passwords that clears the clipboard after 30 s; save dialog suggests `photo (copy).png` (neutral name in Discreet) and every dialog opens in the folder used last; window size remembered (`window_width`/`window_height`, written at exit only when `ribbon-settings.json` already exists); shortcuts Ctrl+O/N/S/L, `?` help list, Ctrl+V pastes text as a note; a drop from Settings or About starts a hide; files can be renamed inside the photo and reordered before saving; done screen gets Copy path and a sharing warning; locking shows elapsed seconds and a Cancel button (`cancel_hide`: a cancelled run is numbered and can never write its file later).
* **Checks & Results:** clippy `-D warnings` clean, tests pass, scripted run of every new control passes; rename, password check and cancel verified through the real commands.
* **Not done:** native save dialog default name and last-folder memory, and window-size memory, were not exercised (they need a real dialog / settings file); compare-with-original on the done screen and opening a file in its default app were left out on purpose (disk write).
* **Branch / Commit Ref:** `feat/v1.1-audit-theme` (uncommitted)
* **First-run bug fix (same day):** the welcome card could end up on the Open page with the sample photo. Two fixes: its highlighted button is now "Get started" (closes the card) with "Try the sample photo" as the plain button, and dialogs ignore clicks in their first 400 ms. Related: every running copy now uses its own web-view profile folder (lower-ribbon-webview-<pid> with a lock file), so starting a second copy can no longer wipe the first copy's profile; stale folders are swept at start. Release rebuilt.

## 2026-12-21 - Help buttons, Looks, experimental Home page (uncommitted)
- Help: a "?" Help button in the header of every page (Home, Hide, Open, Photo lab, Settings, About). Hide and Open open on the current step ("You are here"); all wording passes the Discreet filter. New `ui/js/help.js`. The `?` key still shows shortcuts.
- Looks: `ui/js/look.js` + `ui/looks.css`. Themes Tea Party, Midnight Tea, Match my system (follows Windows live), Matcha Latte, Strawberry Milk, Blueberry Night; 7 accent colours (light and dark sets computed to keep contrast); 7 background patterns (dots, stripes, flowers, glow, grid, hearts, stars) with soft/bold and frosted cards; text size 90-125%, compact spacing, corner roundness, font (classic/plain/system), high contrast, petals toggle, Reset looks. Glow colours now follow the accent. Settings fields added in `portable.rs` (ui_scale, density, corners, font_id, high_contrast, celebrate; pattern_id clamp 0-7).
- Home: experimental landing page (`ui/js/home.js`) with hero, look chooser (onboarding), how-it-works, facts, "Show this page when the app starts". Replaces the welcome card; Settings > Start switches it off (then the app opens on Hide a file).
- Checked via CDP: Home start page, theme/accent/pattern switching, system theme, help on all six pages and the right step, Discreet help wording, 125% text with compact/system font/high contrast (no horizontal scroll), reset. clippy clean, 25 tests pass, contrast check passes (it covers the original four palettes only; new skins and accents were generated to the same thresholds, not yet in the script).

### Audit of Help/Looks/Home (2026-12-22)
Found and fixed: (1) dropping a photo on Home was ignored, now starts Hide; (2) Home leaked "hide / private / ordinary photo" wording in Discreet mode, now neutral and the Moeko Works line is hidden; (3) the new themes overrode the Discreet palette, now Discreet wins. Added `scripts/contrast-looks.py` (every theme x accent combination passes AA). Checked and fine: help text under Discreet, CSP (no inline script, no new network), no horizontal scroll at 125%, reset, system theme.

## 2026-12-22 - Version 1.2.0, website links, Technical details
- Version bumped to 1.2.0 (workspace `Cargo.toml`, `tauri.conf.json`, `scripts/package-portable.ps1`; `FORMAT_VERSION` stays 1). The portable package is now `flower-ribbon-v1.2.0-win64-portable`.
- About: links to https://flower-ribbon.vercel.app/ and https://moekoworks.vercel.app/ (logo and buttons; the Home footer logo too; all hidden in Discreet mode). Links open in the default browser through `open_url`, which accepts only those two exact addresses (unit test added); other anchors never navigate the window. The sites were not contacted.
- About: new Technical details section (`ui/js/about-tech.js`), written from `PROJECT-SPECS.md` and the core crates (Argon2id 128 MiB/3/4, BLAKE3 contexts, XChaCha20-Poly1305, 40-byte bootstrap, 272-byte manifest, ChaCha20 Fisher-Yates scatter, PNG v1-v4 / HILL / STC, JPEG UERD, Zstd rules, RVLT, fit meter thresholds, Overflow, runtime protections). Passes the Discreet wording filter.
- Checked: clippy clean, 26 tests pass, contrast scripts pass, About renders 14 sections, no horizontal scroll, no Discreet leaks. Release not rebuilt yet.

## 2026-12-22 - Project status: maintenance mode
Declared maintenance mode (feature-complete, fixes only). Recorded in README, CHANGELOG, CODEMAP and a new project `CLAUDE.md`.

## 2026-12-22 - v1.2.0 released on GitHub
Ran `scripts\check.ps1` (all passed), rebuilt the portable zip from commit `27b06d7` and published release `v1.2.0` with `SHA256SUMS.txt`. The website's download buttons now fetch the zip directly.
- `Flower Ribbon.exe`: `1f119eaaeb1c2c6f40c440f77786285b486d9ed102ab6c6167935d37a27c50f5`
- `ribbon-cli.exe`: `e92efcf7ab8055c70134d3f5b2568cc2985818740aa65c37efb89fc4a8418282`
- `flower-ribbon-v1.2.0-win64-portable.zip`: `30531b3d91b0740af75a8e669e5efbee8e3a2096dcad332f5472656c8dc56b33`

### `[2026-12-23 PHT]` — README redesign
* **Author / Contributor:** PastelSalt
* **Category:** `Docs`
* **Summary:** Rewrote the README around users (download, screenshots, features, limits), keeping the command-line and build notes. Release history now lives only in `CHANGELOG.md`.
* **Files Changed:**
  * `MODIFIED`: `/README.md` — new layout.
  * `ADDED`: `/docs/images/` — banner and app screenshots used by the README.
  * `MODIFIED`: `/CODEMAP.md` — listed `docs/images/`.
* **Validation:** Documentation only; no build or test run.
