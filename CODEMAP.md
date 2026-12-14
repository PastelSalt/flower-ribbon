# Codebase Map

> Describes the **current** repository contents only. No Rust workspace, crates, applications, or build artifacts have been scaffolded yet.

## Repository Structure

```text
flower-ribbon/
├── CODEMAP.md          # Current repository index (this file)
├── INSTRUCTIONS.md     # Documentation maintenance rules for contributors and agents
├── LOG.md              # Chronological activity log and entry template
├── PROJECT-SPECS.md    # Technical specification and phased implementation roadmap
├── README.md           # Project overview and current setup status
├── docs/               # Technical research & architecture documentation
│   ├── RESEARCH.md     # Deep technical audit: crates, crypto, STC/HILL/UERD, eval, Windows hygiene
│   └── plans/          # Modularized phased implementation plans (v1 baseline)
│       ├── README.md
│       ├── phase-0-feasibility.md
│       ├── phase-1-core-engine.md
│       ├── phase-2-png-v1-eval.md
│       ├── phase-3-cli-fault-suite.md
│       ├── phase-4-native-gui.md
│       ├── phase-5-jpeg-adaptive-png.md
│       └── phase-6-experimental-backlog.md
└── samples/            # Local benchmark covers & payload fixtures (to be gitignored in Phase 0)
    ├── sample-{1..3}.jpg
    ├── sample-{1..3}.png
    └── payload/
        └── 艦上LOYALTY.txt
```

## Module & File Responsibilities

| Path | Current Role |
| --- | --- |
| `README.md` | Project summary, current pre-implementation status, documentation links, and upcoming toolchain prerequisites. |
| `PROJECT-SPECS.md` | Authoritative technical specification covering cryptography, binary manifest layout, compression, PNG/JPEG carriers, evaluation metrics, GUI design, and Phases 0–6. |
| `INSTRUCTIONS.md` | Mandatory documentation maintenance rules (`LOG.md`, `CODEMAP.md`, `README.md`, and cross-referencing). |
| `CODEMAP.md` | Maintained index of existing files, directories, and responsibilities. |
| `LOG.md` | Entry template and chronological record of repository edits and checks. |
| `docs/` | Technical documentation directory (`RESEARCH.md` and `plans/`; additional Phase 0 docs planned). |
| `docs/RESEARCH.md` | Verified crate audit, key-schedule & PRNG spec, steganographic desync resolutions (bootstrap invariance, HILL+STC, JPEG UERD+Wet-Paper STC), eval formulas, and Windows hygiene. |
| `docs/plans/` | Modularized per-phase execution checklists (`v1` baseline: `README.md` + `phase-0` through `phase-6`). |
| `samples/` | User-supplied local cover images (Baseline `SOF0` JPEGs + 8-bit RGB PNG conversions) and UTF-8 test payload `艦上LOYALTY.txt`. |
