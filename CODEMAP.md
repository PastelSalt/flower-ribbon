# Codebase Map

> Describes the **current** repository contents (**Stable Release `v1.0.0`** — Portable Windows steganography utility, `FORMAT_VERSION = 1`, `RibbonVault` v1, `PNG v1–v4`, Baseline JPEG `UERD + Wet-Paper STC`, opt-in `Dual-Ribbon`, unlimited `AppendedTail = 0x20` overflow mode, streaming preview prefix loading, UTF-8 BOM `ribbon-settings.json` support, and 5-tab `Discreet Viewer Mode`).

## Repository Structure

```text
flower-ribbon/
├── .cargo/
│   └── config.toml            # Release --remap-path-prefix & +crt-static for x86_64-pc-windows-msvc
├── .gitignore                 # Ignores /target, /samples, /dist, editor/OS temp files
├── Cargo.lock                 # Pinned Rust 1.88+ compatible workspace lockfile
├── Cargo.toml                 # 4-member Workspace (v1.0.0, Edition 2024, MSRV 1.88, release hardening)
├── CHANGELOG.md               # Consolidated release changelog from Alpha 1 through v1.0.0
├── LICENSE-APACHE             # Apache License 2.0 (`PastelSalt`)
├── LICENSE-MIT                # MIT License (`PastelSalt`)
├── CODEMAP.md                 # Current repository index (this file)
├── INSTRUCTIONS.md            # Documentation maintenance rules for contributors and agents
├── LOG.md                     # Chronological activity log and entry template
├── PROJECT-SPECS.md           # Technical specification and phased implementation roadmap
├── README.md                  # Project overview, workspace status, and build/test commands
├── apps/
│   ├── ribbon-cli/            # Headless CLI binary crate (`inspect`, `hide`, `hide-dual`, `ls`, `extract`, `eval`)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── commands.rs    # Subcommands, multi-file `--payload`/`--payload-dir`, `ls`, `--only`, JSON/text
│   │       ├── exit.rs        # `CliError`, stable exit codes 1-7, JSON `schema_version`, stable mode names
│   │       ├── main.rs        # CLI entrypoint (`clap` Parser)
│   │       └── password.rs    # One shared passphrase reader: non-echo prompt, `--password-env`, `--password-file` (one trailing newline stripped)
│   └── ribbon-ui/             # Native Windows Slint 1.19 portable GUI application
│       ├── Cargo.toml
│       ├── build.rs           # Slint UI compiler + `winresource` embedded `.ico`/version info
│       ├── assets/
│       │   ├── flower_ribbon.ico    # Multi-size RGBA icon (`32x32`, `64x64`, `256x256`)
│       │   └── flower_ribbon_64.png # Runtime Win32 titlebar/taskbar PNG emblem (`VIS-5`)
│       ├── src/
│       │   ├── main.rs        # Win32 GUI entrypoint, `Opt-1` routing, async budget, Explorer reveal, Surprise Me, callbacks
│       │   ├── portable.rs    # Adjacent `ribbon-settings.json` I/O (field-by-field parse, atomic write; no Registry/`%AppData%` writes of its own), Cozy/Playful/Discreet prefs
│       │   ├── state.rs       # Bit-based strength meter + 61-bit passphrase generator, `PackSource`, cached Bloom budget, `Send` preview pixels (header-capped), Discreet-safe copy helpers, Demo Keepsake
│       │   ├── wordlist.rs    # 256-word Word-Ribbon dictionary (8 bits per word)
│       │   └── worker.rs      # Non-blocking budget/hide/unlock/demo/repack/eval workers (`invoke_from_event_loop`)
│       └── ui/
│           ├── app.slint      # Root `AppWindow`, `Ctrl+L` lock, Cozy/Discreet/Pro nav, onboarding overlay, portable pill
│           ├── theme.slint    # Reactive 4 themes, `simple-mode`, accent swatches & motion tokens
│           ├── components/
│           │   ├── background_pattern.slint # Optional canvas patterns (`Polka`, `Stripes`, `Petal`, `Glow`)
│           │   ├── flower_mark.slint # Vector 4-petal flower emblem
│           │   ├── icons.slint       # Custom pure-Slint vector `RibbonIcon` glyph set
│           │   └── widgets.slint     # `RibbonCard`, `"Ribbon-Wrap"` card (`UX-1`), Signature Bloom gauge (`UX-3`)
│           └── views/
│               ├── about.slint       # Overview, Try Demo Keepsake, Replay Tutorial, honest limitations & `AboutSlint`
│               ├── analyze.slint     # Side-by-side previews, bounded pixel-diff heatmap (`UX-7`), eval grid
│               ├── extract.slint     # Uniform unlock prompt, Demo Keepsake, Vault Manager, Quick Note & Keepsake Drawer
│               ├── hide.slint        # Cover + queue/`Write Note...`, 3 quality pills, Safe Sharing & Bloom budget
│               ├── onboarding.slint  # Always-on skippable 4-step walkthrough (`Show on startup` clickable fix, `Try Demo`)
│               └── settings.slint    # Theme Studio w/ `"Surprise Me!"`, Cozy/Pro & Playful switches, crypto/carrier prefs
├── crates/
│   ├── ribbon-core/           # Core engine crate (zero UI dependencies)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs         # Crate root exports (`FORMAT_VERSION`, modules)
│   │       ├── error.rs       # Typed, non-leaking `RibbonError` enum
│   │       ├── pipeline.rs    # End-to-end PNG/JPEG single-file (`0x00`) & `RibbonVault` (`0x01`) pipelines
│   │       ├── carrier/
│   │       │   ├── mod.rs     # Capacity inspection, `EmbeddingMode`, `StealthBudgetTier`, `bpnzAC`
│   │       │   ├── hill.rs    # Pure-Rust HILL spatial distortion cost map (`3x3` HP + `3x3`/`15x15` LP)
│   │       │   ├── jpeg.rs    # Baseline JPEG (`dct-io`) UERD + Wet-Paper STC `h=7` same-category engine
│   │       │   ├── png.rs     # PNG v1 ±1 LSB, v2 HILL+STC `h=7`, v3 `h=10`, strict checks, `oxipng`
│   │       │   └── stc.rs     # Shared STC (`h=7`, `h=10`, ternary `±1`) Viterbi solver (wet-paper aware)
│   │       ├── codec/
│   │       │   └── mod.rs     # Adaptive Zstd compression + bomb-safe decompression
│   │       ├── crypto/
│   │       │   ├── mod.rs
│   │       │   ├── aead.rs    # `CipherSuite` trait, XChaCha20-Poly1305 & opt-in AEGIS-256 cascade
│   │       │   ├── kdf.rs     # OS CSPRNG + Argon2id (`128 MiB`) + 5 BLAKE3 `derive_key` contexts
│   │       │   ├── mem.rs     # `LockedKey<N>` (`VirtualLock` + `zeroize`) & `secrecy` re-exports
│   │       │   ├── research_ascon.rs # Quarantined `ascon-aead` benchmark harness (`research-ascon`)
│   │       │   └── scatter.rs # Deterministic `ChaCha20` Durstenfeld Fisher-Yates shuffler
│   │       └── format/
│   │           ├── mod.rs     # `BootstrapBlock` (40B), `Manifest` (256B LE, `PayloadKind` at 246), AAD builders
│   │           ├── dual.rs    # Opt-in `Dual-Ribbon` Decoy Vault A + wet-paper STC Hidden Vault B
│   │           ├── sanitize.rs# Windows/POSIX basename & DOS-device filename sanitizer
│   │           └── vault.rs   # Multi-file `RibbonVault` (`RVLT`) binary pack/unpack, BLAKE3 & bomb caps
│   └── ribbon-eval/           # Quantitative evaluation & steganalysis crate
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs         # Evaluation crate root exports
│           ├── psnr.rs        # RGB PSNR metric
│           ├── report.rs      # End-to-end `EvalReport` + peak RSS + BLAKE3 check
│           ├── ssim.rs        # 11×11 Gaussian luminance SSIM metric
│           └── steganalysis.rs# Chi-Square PoV and RS Steganalysis checks
├── docs/                      # Technical documentation & modular plans
│   ├── RESEARCH.md            # Deep technical audit + comparative app UX research & brand proposals
│   ├── architecture.md        # System crate boundaries, pipeline data flow, key hierarchy
│   ├── benchmarks-phase6.md   # Phase 6 empirical benchmarks (v1/v2/v3/ternary, cascade, Ascon, Zstd/OpenZL)
│   ├── limitations.md         # Supported/rejected image variants and operational limitations
│   ├── threat-model.md        # Protected assets, adversary profiles, and explicit non-goals
│   └── plans/                 # Modularized phased & refinement implementation plans
│       ├── README.md
│       ├── alpha-2-refinement.md
│       ├── alpha-2.1-hardening.md
│       ├── alpha-2.2-ui-polish.md
│       ├── alpha-2.3-onboarding-fix.md
│       ├── alpha-3-decoy-vault.md
│       ├── alpha-3.1-audit-fixes.md
│       ├── alpha-3.2-overflow-and-polish.md
│       ├── alpha-3.3-overflow-audit-fixes.md
│       ├── phase-0-feasibility.md
│       ├── phase-1-core-engine.md
│       ├── phase-2-png-v1-eval.md
│       ├── phase-3-cli-fault-suite.md
│       ├── phase-4-native-gui.md
│       ├── phase-5-jpeg-adaptive-png.md
│       └── phase-6-experimental-backlog.md
├── .github/workflows/ci.yml   # Windows CI: runs scripts/check.ps1
├── AUDIT.md                   # v1.0.0 end-to-end audit (findings by ID)
├── scripts/
│   ├── check.ps1              # Quality gate: check, clippy -D warnings, release-graph guard (no `test-fast-kdf`), tests (-j 2)
│   └── package-portable.ps1   # Builds static-CRT release `.exe`s, ZIP bundle, and `SHA256SUMS.txt`
├── samples/                   # Local benchmark covers & payload fixtures (gitignored)
│   ├── sample-{1..3}.jpg
│   ├── sample-{1..3}.png
│   └── payload/
│       └── 艦上LOYALTY.txt
└── tests/                     # Cross-crate integration, benchmark & security fault matrix
    ├── common/mod.rs          # Helpers: committed synthetic covers, golden fixtures, deterministic LCG bytes
    ├── fixtures/              # `make_fixtures.py`, `covers/` (synthetic PNG/JPEG 4:2:0 + 4:4:4), `v1.0.0/` golden stego files from the real v1.0.0 CLI
    ├── cli_negative.rs        # `hide-dual` CLI round-trip, wrong-password parity; `#[ignore = "V11-xx"]` red tests for open audit findings
    ├── golden_v1_0_0.rs       # Compatibility guard: every v1.0.0 fixture must still extract (production Argon2id)
    ├── input_caps.rs          # Header-only image size / JPEG precision and sampling caps (rejected before any allocation)
    ├── synthetic_covers.rs    # PNG v1-v4, JPEG 4:2:0/4:4:4, vault, overflow-tail tamper/truncation, CLI round-trips, SOF2 rejection: no `samples/` needed
    ├── bench_v1_vs_v2.rs      # Side-by-side PNG v1 vs. PNG v2 (HILL+STC) & JPEG benchmarks
    ├── dual_vault.rs          # PNG v4 ternary ±1 STC & Dual-Ribbon Decoy/Hidden cross-unlock isolation
    ├── experimental_cascade.rs# PNG v3 (`h=10`), opt-in AEGIS-256 cascade (`0x02`/`0x03`) & benchmarks
    ├── fault_matrix.rs        # Wrong password, 3-region bit flips, traversal, bombs, bad PNGs
    ├── overflow_tail.rs       # Alpha 3.2 unlimited-size `AppendedTail` (PNG/JPEG/Vault + Dual guard)
    ├── roundtrip_jpeg.rs      # Baseline JPEG round-trips, zero shrinkage, EXIF & SOF2 checks
    ├── roundtrip_png.rs       # End-to-end CLI round-trips, JSON eval, real-sample checks
    └── vault_roundtrip.rs     # Multi-file `RibbonVault`, Alpha 1 compat, clean-image & collision tests
```

## Module & File Responsibilities

| Path | Current Role |
| --- | --- |
| `Cargo.toml` / `Cargo.lock` | Workspace manifest (`resolver = "3"`, `edition = "2024"`, MSRV `1.88`), pinned v1.0 dependencies, and hardened `[profile.release]`. |
| `.cargo/config.toml` | Strips local workspace path prefixes and links static CRT (`+crt-static`) for portable Windows `x86_64` MSVC builds. |
| `crates/ribbon-core/` | Core library implementing `error.rs`, `crypto/` (Argon2id, BLAKE3 key tree incl. `HiddenKeys`, `ChaCha20` scattering, XChaCha20-Poly1305 AEAD, opt-in `AEGIS-256` cascade, quarantined `research_ascon`, `VirtualLock` + `zeroize`), `codec/` (adaptive Zstd + bomb caps), `format/` (40B bootstrap, 256B LE manifest w/ `PayloadKind`, Windows filename sanitizer, `RibbonVault`, opt-in `Dual-Ribbon`), `carrier/{mod,stc,hill,png,jpeg}.rs` (shared `MAX_IMAGE_PIXELS`/`MAX_IMAGE_DIM` header caps, PNG v1–v4 incl. Ternary ±1 & wet-paper STC + Baseline JPEG), and `pipeline.rs` (`Overwrite::{Refuse, Replace}` output policy; refuses to overwrite the cover) with zero UI dependencies. |
| `crates/ribbon-eval/` | Quantitative evaluation library implementing RGB PSNR, 11×11 Gaussian SSIM, Chi-Square PoV, RS Steganalysis, JPEG `bpnzAC` + APP segment preservation checks, peak RSS tracking, file-size deltas, single-pass `evaluate_*_with_stego`, and BLAKE3 round-trip reporting. |
| `apps/ribbon-cli/` | Headless CLI (`inspect`, `hide`, `hide-dual`, `ls`, `extract`, `eval`) with multi-file `--payload` / `--payload-dir`, `--allow-overflow`, `--only`, `--keep-timestamps`, `--mode png-v1\|png-v2\|png-v3\|png-v4`, `--experimental-cascade`, and JSON reporting. |
| `tests/` | Cross-crate integration tests (`roundtrip_png`, `roundtrip_jpeg`, `vault_roundtrip`, `dual_vault`, `overflow_tail`, `experimental_cascade`), benchmarks (`bench_v1_vs_v2`), and 6-category security fault matrix (`fault_matrix`). |
| `apps/ribbon-ui/` | Portable native Windows `x86_64` Slint `1.19` (`renderer-femtovg`) desktop app with `Palette.color-scheme` sync, `flower_ribbon_64.png` titlebar icon, 5-tab `Discreet Viewer Mode`, BOM-safe adjacent `ribbon-settings.json`, streaming `IEND`/`EOI` preview prefix loading, `O(1)` 64 KiB Zstd oversized budget checks (`tier == 5` Overflow banner & Dual-Ribbon guards), Cozy vs. Pro Lab modes, RAM Quick Notes, 4 PNG pills + `UX-8` Word-Ribbon generator, `"Surprise Me!"` theme dice, `"Try Demo Picture"`, Demo Keepsake, Vault File Manager, `640px` Keepsake Drawer, auto-lock, single-pass `Analyze`, and `Opt-1` launch routing. |
| `scripts/` | `package-portable.ps1` release packager generating the zero-install portable Windows `.zip` (with `LICENSE-MIT` & `LICENSE-APACHE`) and `SHA256SUMS.txt`. |
| `docs/architecture.md` | Crate dependency boundaries, 6-stage pipeline diagram, and 3-region bitstream contract. |
| `docs/threat-model.md` | Protected assets, adversary mitigations, and non-goals. |
| `docs/limitations.md` | Supported/rejected PNG and JPEG variants plus operational caveats. |
| `docs/RESEARCH.md` | Verified crate audit, deterministic PRNG/KDF spec, HILL+STC, JPEG UERD+Wet-Paper STC, eval formulas, Windows hygiene, comparative app UX research, and `PastelSalt` UI/UX proposals. |
| `docs/plans/` | Modularized per-phase execution checklists (`v1` baseline: `README.md` + `phase-0` through `phase-6`). |
| `README.md` / `INSTRUCTIONS.md` / `CODEMAP.md` / `LOG.md` / `PROJECT-SPECS.md` | Project overview, maintenance rules, codebase index, activity log, and authoritative specification. |
| `samples/` | User-supplied local cover images (Baseline `SOF0` JPEGs + 8-bit RGB PNG conversions) and UTF-8 test payload `艦上LOYALTY.txt` (gitignored). |
