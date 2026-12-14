# Codebase Map

> Describes the **current** repository contents (**Alpha 1 `v0.1.0-alpha.1` early prototype** — Phases 0–6 complete: PNG v1/v2/v3, Baseline JPEG, opt-in `AEGIS-256` cascade, CLI, GUI, `ribbon-eval`, and research benchmarks).

## Repository Structure

```text
flower-ribbon/
├── .cargo/
│   └── config.toml            # Release --remap-path-prefix for x86_64-pc-windows-msvc
├── .gitignore                 # Ignores /target, /samples, editor/OS temp files
├── Cargo.lock                 # Pinned Rust 1.88+ compatible workspace lockfile
├── Cargo.toml                 # 4-member Cargo workspace (Edition 2024, MSRV 1.88, release hardening)
├── CODEMAP.md                 # Current repository index (this file)
├── INSTRUCTIONS.md            # Documentation maintenance rules for contributors and agents
├── LOG.md                     # Chronological activity log and entry template
├── PROJECT-SPECS.md           # Technical specification and phased implementation roadmap
├── README.md                  # Project overview, workspace status, and build/test commands
├── apps/
│   ├── ribbon-cli/            # Headless CLI binary crate (`inspect`, `hide`, `extract`, `eval`)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── commands.rs    # Subcommands, JSON/text reporting, stealth budget warnings
│   │       ├── main.rs        # CLI entrypoint (`clap` Parser)
│   │       └── password.rs    # Non-echo TTY prompt, `--password-env`, `--password-file`
│   └── ribbon-ui/             # Native Windows Slint 1.19 GUI application
│       ├── Cargo.toml
│       ├── build.rs
│       ├── src/
│       │   ├── main.rs        # Win32 GUI entrypoint, file pickers (`rfd`), callback wiring
│       │   ├── state.rs       # Password strength meter, live Stealth Budget, PNG previews
│       │   └── worker.rs      # Non-blocking background threads + `invoke_from_event_loop`
│       └── ui/
│           ├── app.slint      # Root `AppWindow` shell & sidebar navigation
│           ├── theme.slint    # Pastel-pink/cream tokens & Stealth Budget colors
│           ├── components/
│           │   ├── flower_mark.slint # Vector 4-petal flower emblem
│           │   └── widgets.slint     # `RibbonCard` (`backdrop-blur`), `StealthBudgetMeter`, buttons
│           └── views/
│               ├── about.slint       # Overview, honest limitations & `AboutSlint`
│               ├── analyze.slint     # Side-by-side previews + `ribbon-eval` report grid
│               ├── extract.slint     # Stego picker, sanitized preview & extraction
│               ├── hide.slint        # Cover/payload pickers, strength bar & budget meter
│               └── settings.slint    # Zstd level, bomb cap, `oxipng`, PNG mode & cascade toggle
├── crates/
│   ├── ribbon-core/           # Core engine crate (zero UI dependencies)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs         # Crate root exports (`FORMAT_VERSION`, modules)
│   │       ├── error.rs       # Typed, non-leaking `RibbonError` enum
│   │       ├── pipeline.rs    # End-to-end PNG v1/v2/v3 & JPEG hide/extract pipelines + cascade dispatch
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
│   │           ├── mod.rs     # `BootstrapBlock` (40B), `Manifest` (256B LE), AAD builders
│   │           └── sanitize.rs# Windows/POSIX basename & DOS-device filename sanitizer
│   └── ribbon-eval/           # Quantitative evaluation & steganalysis crate
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs         # Evaluation crate root exports
│           ├── psnr.rs        # RGB PSNR metric
│           ├── report.rs      # End-to-end `EvalReport` + peak RSS + BLAKE3 check
│           ├── ssim.rs        # 11×11 Gaussian luminance SSIM metric
│           └── steganalysis.rs# Chi-Square PoV and RS Steganalysis checks
├── docs/                      # Technical documentation & modular plans
│   ├── RESEARCH.md            # Deep technical audit: crates, crypto, STC/HILL/UERD, eval, Windows hygiene
│   ├── architecture.md        # System crate boundaries, pipeline data flow, key hierarchy
│   ├── benchmarks-phase6.md   # Phase 6 empirical benchmarks (v1/v2/v3/ternary, cascade, Ascon, Zstd/OpenZL)
│   ├── limitations.md         # Supported/rejected image variants and operational limitations
│   ├── threat-model.md        # Protected assets, adversary profiles, and explicit non-goals
│   └── plans/                 # Modularized phased implementation plans (v1 baseline)
│       ├── README.md
│       ├── phase-0-feasibility.md
│       ├── phase-1-core-engine.md
│       ├── phase-2-png-v1-eval.md
│       ├── phase-3-cli-fault-suite.md
│       ├── phase-4-native-gui.md
│       ├── phase-5-jpeg-adaptive-png.md
│       └── phase-6-experimental-backlog.md
└── samples/                   # Local benchmark covers & payload fixtures (gitignored)
    ├── sample-{1..3}.jpg
    ├── sample-{1..3}.png
    └── payload/
        └── 艦上LOYALTY.txt
└── tests/                     # Cross-crate integration, benchmark & security fault matrix
    ├── bench_v1_vs_v2.rs      # Side-by-side PNG v1 vs. PNG v2 (HILL+STC) & JPEG benchmarks
    ├── experimental_cascade.rs# PNG v3 (`h=10`), opt-in AEGIS-256 cascade (`0x02`/`0x03`) & benchmarks
    ├── fault_matrix.rs        # Wrong password, 3-region bit flips, traversal, bombs, bad PNGs
    ├── roundtrip_jpeg.rs      # Baseline JPEG round-trips, zero shrinkage, EXIF & SOF2 checks
    └── roundtrip_png.rs       # End-to-end CLI round-trips, JSON eval, real-sample checks
```

## Module & File Responsibilities

| Path | Current Role |
| --- | --- |
| `Cargo.toml` / `Cargo.lock` | Workspace manifest (`resolver = "3"`, `edition = "2024"`, MSRV `1.88`), pinned v1.0 dependencies, and hardened `[profile.release]`. |
| `.cargo/config.toml` | Strips local workspace path prefixes during Windows `x86_64` MSVC builds. |
| `crates/ribbon-core/` | Core library implementing `error.rs`, `crypto/` (Argon2id, BLAKE3 key tree, `ChaCha20` scattering, XChaCha20-Poly1305 AEAD, opt-in `AEGIS-256` cascade, quarantined `research_ascon`, `VirtualLock` + `zeroize`), `codec/` (adaptive Zstd + bomb caps), `format/` (40B bootstrap, 256B LE manifest, AAD builders, Windows filename sanitizer), `carrier/{stc,hill,png,jpeg}.rs` (PNG v1/v2/v3 + Baseline JPEG), and `pipeline.rs` (atomic hide/extract) with zero UI dependencies. |
| `crates/ribbon-eval/` | Quantitative evaluation library implementing RGB PSNR, 11×11 Gaussian SSIM, Chi-Square PoV, RS Steganalysis, JPEG `bpnzAC` + APP segment preservation checks, peak RSS tracking, file-size deltas, and BLAKE3 round-trip reporting. |
| `apps/ribbon-cli/` | Headless CLI (`inspect`, `hide`, `extract`, `eval`) with `--mode png-v1\|png-v2\|png-v3`, `--experimental-cascade`, and JSON reporting. |
| `tests/` | Cross-crate integration tests (`roundtrip_png`, `roundtrip_jpeg`, `experimental_cascade`), benchmarks (`bench_v1_vs_v2`), and 6-category security fault matrix (`fault_matrix`). |
| `apps/ribbon-ui/` | Native Windows `x86_64` Slint `1.19` (`renderer-femtovg`) desktop app with 5 views, live Stealth Budget Meter, and background worker threads. |
| `docs/architecture.md` | Crate dependency boundaries, 6-stage pipeline diagram, and 3-region bitstream contract. |
| `docs/threat-model.md` | Protected assets, adversary mitigations, and non-goals. |
| `docs/limitations.md` | Supported/rejected PNG and JPEG variants plus operational caveats. |
| `docs/RESEARCH.md` | Verified crate audit, deterministic PRNG/KDF spec, HILL+STC, JPEG UERD+Wet-Paper STC, eval formulas, and Windows hygiene. |
| `docs/plans/` | Modularized per-phase execution checklists (`v1` baseline: `README.md` + `phase-0` through `phase-6`). |
| `README.md` / `INSTRUCTIONS.md` / `CODEMAP.md` / `LOG.md` / `PROJECT-SPECS.md` | Project overview, maintenance rules, codebase index, activity log, and authoritative specification. |
| `samples/` | User-supplied local cover images (Baseline `SOF0` JPEGs + 8-bit RGB PNG conversions) and UTF-8 test payload `艦上LOYALTY.txt` (gitignored). |
