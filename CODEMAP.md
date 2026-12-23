# Codebase Map

> **Maintenance mode:** feature-complete, no active development (fixes only).
>
> Describes the **current** repository contents (**Release `v1.2.0`** — Tauri 2 desktop app (`Flower Ribbon.exe`) with Home, Help, Looks and Technical details, plus the same portable Windows steganography engine, `FORMAT_VERSION = 1`, `RibbonVault` v1, `PNG v1–v4`, Baseline JPEG `UERD + Wet-Paper STC`, opt-in `Dual-Ribbon`, unlimited `AppendedTail = 0x20` overflow mode, streaming preview prefix loading, UTF-8 BOM `ribbon-settings.json` support, and 5-tab `Discreet Viewer Mode`).

## Repository Structure

```text
flower-ribbon/
├── .cargo/
│   └── config.toml            # Release --remap-path-prefix & +crt-static for x86_64-pc-windows-msvc
├── .gitignore                 # Ignores /target, /samples, /dist, editor/OS temp files
├── Cargo.lock                 # Pinned Rust 1.88+ compatible workspace lockfile
├── Cargo.toml                 # 4-member Workspace (v1.2.0, Edition 2024, MSRV 1.88, release hardening)
├── CHANGELOG.md               # Consolidated release changelog from Alpha 1 through v1.2.0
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
│   └── ribbon-app/            # Tauri 2 desktop app (Windows, WebView2). Replaced the Slint `ribbon-ui` in v1.2.
│       ├── Cargo.toml
│       ├── build.rs           # `tauri_build` (embeds `icons/icon.ico` and version info)
│       ├── tauri.conf.json    # Product name, empty window list (the window is built in `main.rs`), embedded UI folder
│       ├── capabilities/default.json # Lets the window use Tauri core events (drag and drop)
│       ├── icons/             # `icon.ico`, `icon.png`, `icon-source.svg` (regenerate with `scripts/make-icon.py`)
│       ├── src/main.rs        # Tauri commands (settings, pick/describe files, `check_fit`, `hide`, `unlock`, `preview_entry`, `save_entries`, `analyze`), launch-argument photo, temp WebView2 profile, unlocked vault held in RAM only
│       └── ui/                # Plain HTML, CSS and ES modules (no build step)
│           ├── index.html, style.css (design system), pages.css (pages, dark and Discreet themes)
│           ├── fonts/         # Fraunces and Plus Jakarta Sans (SIL OFL, licences included)
│           └── js/            # core.js (`Flow` engine, modal), hide.js, open.js, tools.js (Photo lab, Settings, About), main.js (router, welcome card, idle lock)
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
│   ├── images/                # Banner and screenshots used by README.md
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
| `apps/ribbon-app/` | Tauri 2 desktop app: Hide and Open wizards, Photo lab, Settings (portable `ribbon-settings.json`), About, Tea Party / Midnight Tea / Discreet themes, in-memory unlock and preview, drag and drop, launch-argument photo, idle lock. |
| `scripts/` | `package-portable.ps1` release packager generating the zero-install portable Windows `.zip` (with `LICENSE-MIT` & `LICENSE-APACHE`) and `SHA256SUMS.txt`. |
| `docs/architecture.md` | Crate dependency boundaries, 6-stage pipeline diagram, and 3-region bitstream contract. |
| `docs/threat-model.md` | Protected assets, adversary mitigations, and non-goals. |
| `docs/limitations.md` | Supported/rejected PNG and JPEG variants plus operational caveats. |
| `docs/RESEARCH.md` | Verified crate audit, deterministic PRNG/KDF spec, HILL+STC, JPEG UERD+Wet-Paper STC, eval formulas, Windows hygiene, comparative app UX research, and `PastelSalt` UI/UX proposals. |
| `docs/plans/` | Modularized per-phase execution checklists (`v1` baseline: `README.md` + `phase-0` through `phase-6`). |
| `README.md` / `INSTRUCTIONS.md` / `CODEMAP.md` / `LOG.md` / `PROJECT-SPECS.md` | Project overview, maintenance rules, codebase index, activity log, and authoritative specification. |
| `samples/` | User-supplied local cover images (Baseline `SOF0` JPEGs + 8-bit RGB PNG conversions) and UTF-8 test payload `艦上LOYALTY.txt` (gitignored). |

## v1.2 Tauri front end (`apps/ribbon-app`, `crates/ribbon-gui-core`)

| Path | Purpose |
|---|---|
| `crates/ribbon-gui-core/src/lib.rs` | Front-end-neutral helpers (moved out of the retired Slint app): queue sources, "will it fit" budget, password strength and generator, streaming image reader, demo keepsake. `portable.rs` is the settings file; `wordlist.rs` the generator words. |
| `apps/ribbon-app/src/main.rs` | Tauri commands (settings, pick/describe photos and files, `check_fit`, `hide`, `open_sample`, `unlock`, `preview_entry`, `save_entries`, `lock`, `analyze`). Holds the unlocked vault in process memory only. Creates the window with a WebView2 profile folder in the temp directory (no `%LOCALAPPDATA%` writes). |
| `apps/ribbon-app/capabilities/default.json` | Lets the window use Tauri core events (drag and drop). |
| `apps/ribbon-app/ui/index.html`, `style.css`, `pages.css` | Shell, design system (Tea Party), pages, dark and Discreet themes. |
| `apps/ribbon-app/ui/js/core.js` | Shared helpers, modal, petals, and the `Flow` engine (stepper, stage, side panel, footer). |
| `apps/ribbon-app/ui/js/hide.js`, `open.js`, `tools.js`, `main.js` | Hide wizard, Open wizard, Photo lab / Settings / About, router, welcome card and idle lock. |