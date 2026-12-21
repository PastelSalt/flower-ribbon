# Flower Ribbon: End-to-End Audit

Audited: 2026-12-21, commit `aeb5a1e` (release v1.0.0), branch `main`.
Scope: the whole repository (93 tracked files, about 22.6k lines). Goal chosen: security and correctness, plus a UI originality review and a plan to make the Mami Tomoe palette the default theme.
Nothing in the source was changed. The only additions are this file and the `.cartographer/` folder (scope file and the five detailed reports).

---

## 1. What this project is (context)

**Flower Ribbon** is a Windows-only (x86_64), zero-install portable steganography tool, written in Rust (edition 2024) by `PastelSalt`. You give it a cover image (PNG or Baseline JPEG) and one or more files. It encrypts the files with a passphrase and hides them inside the image so that the result still looks like an ordinary picture. It also ships an evaluation workbench that measures how detectable the hiding is.

### The pipeline in one paragraph
Payload files are packed into a **RibbonVault** (`RVLT`), compressed with adaptive **Zstd**, then encrypted with **XChaCha20-Poly1305**. Keys come from the passphrase through **Argon2id** (128 MiB), and **BLAKE3** `derive_key` splits that into separate keys for the manifest, payload and bit-scatter. The ciphertext is written in three regions. Regions 1 and 2 (a 40-byte bootstrap block and a 256-byte manifest) are hidden in the image pixels or JPEG DCT coefficients. Region 3 (the payload) is scattered across the carrier by a keyed shuffle. Embedding uses **STC** (syndrome-trellis codes) with **HILL** costs for PNG and **UERD + wet-paper STC** for JPEG, which keeps visual and statistical change low. There is no plaintext header anywhere, so a wrong password and a clean image are meant to fail in exactly the same way.

### Features
| Feature | What it means |
|---|---|
| PNG v1 to v4 | v1 is plain ±1 LSB. v2 and v3 use HILL + STC (h=7 and h=10). v4 uses a ternary ±1 STC. |
| Baseline JPEG | UERD costs with wet-paper STC. Progressive and arithmetic JPEGs are rejected. |
| Dual-Ribbon (opt-in, PNG only) | A decoy vault (password A) plus a hidden vault (password B) in the same image. |
| Overflow mode (`AppendedTail = 0x20`) | Payloads larger than the image capacity go in an encrypted tail after PNG `IEND` or JPEG `EOI`. The file gets noticeably bigger. |
| Experimental cascade (feature flag) | AEGIS-256 / XChaCha20 cascade. Not in release binaries. |
| Research Ascon (feature flag) | Quarantined benchmark harness. Never enabled in release. |

### Workspace layout
```
crates/ribbon-core   engine, zero UI deps   (crypto, format, codec, carrier, pipeline)   ~6.8k lines
crates/ribbon-eval   PSNR, SSIM, Chi-square, RS steganalysis, peak RSS                   ~1.2k
apps/ribbon-cli      clap CLI: inspect, hide, hide-dual, ls, extract, eval               ~1.2k
apps/ribbon-ui       Slint 1.19 GUI (4.2k Rust + 3.7k Slint), portable settings JSON      ~8.0k
tests/               8 integration tests wired into ribbon-cli as [[test]] targets        ~1.9k
```
Dependency direction: `ribbon-core` at the base, `ribbon-eval` on core, CLI and UI on both. CLI and UI share no code.

### Project conventions
- Docs are maintained by hand: `INSTRUCTIONS.md` (rules), `CODEMAP.md` (file index), `LOG.md` (77 KB changelog), `docs/plans/` (one plan per milestone), `PROJECT-SPECS.md` (authoritative spec).
- Release profile: `lto = "fat"`, `panic = "abort"`, `strip = true`, static CRT. Release builds therefore abort on any panic or failed allocation.
- Single maintainer, no CI, `samples/` and `dist/` are gitignored.

---

## 2. How this audit was done

1. Read `README.md`, `CODEMAP.md`, the manifests and per-file sizes.
2. Cartographer's scripted mapper only parses Python, JS/TS and Go, so I mapped the Rust crates by hand into 5 segments.
3. **Verified by running** (not by reading): `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` with 2 jobs.
4. Five read-only specialist reviewers, one per segment. Each cites file and line.
5. I did not re-verify each individual finding by hand. Treat the findings as reviewer claims with citations, and spot-check the P1s before you act on them. Memory and time figures in the reports are analytic, not measured.

### Verified build and test results
| Check | Result |
|---|---|
| `cargo check --workspace --all-targets` | Pass (1m13s cold) |
| `cargo clippy ... -D warnings` | Pass, no warnings |
| `cargo test --workspace` | **Pass.** 32 core unit, 8 eval unit, 11 UI unit, plus 8 integration targets, 0 failures, 1 ignored |
| Slowest test | `bench_v1_vs_v2` took 170 s, `dual_vault` 54 s, `roundtrip_jpeg` 52 s (Argon2id at full strength in every test) |

---

## 3. Executive summary

**No P0 (exploitable, data-loss or crypto-break) finding.** The cryptographic construction is sound: Argon2id parameters are not attacker-controlled, KDF contexts are domain-separated, the AAD binds payload to manifest, nonces are fresh, and every pre-authentication failure collapses to the same error. Parsing of the manifest, vault and zstd data is bounds-checked, and the `unsafe` code (3 lines) looked sound.

**Counts (by ID):** 0 P0. 5 P1 (2 in code, 3 in UI design). 36 P2 (26 in code, 10 in UI design). 39 P3.

What matters most:

1. **UL-02 (P1): the generated passphrase is only about 34 bits** (4 of 128 words plus a 2-digit suffix), and the strength meter calls it "Strong". An offline attacker with the stego file can brute-force that. Argon2id slows each guess but cannot rescue 34 bits.
2. **UL-01 / CP-04 (P1 / P2): untrusted images can crash or freeze the app.** There is no dimension or pixel cap, previews decode on the UI thread, and a crafted header can request multiple GB. Release builds use `panic = "abort"`, so an allocation failure kills the process.
3. **Silent file overwrite** in the core and in both front ends (CP-06, CE-02, UL-09, UL-18). `hide --out` can equal `--cover`, which destroys the original.
4. **JPEG stealth quality is lower than documented** (CP-02, CP-03: wrong coefficient indexing and neighbour order for UERD costs), and the capacity gate over-promises (CP-01). This is not a confidentiality break, but it weakens the "undetectable" claim.
5. **Zeroization has real gaps** (CF-02, CF-03): derived keys and Argon2 state are not wiped because the RustCrypto `zeroize` features are off.
6. **The UI has no keyboard or screen-reader access** (UV-01) and its contrast fails once the new palette goes in as given (UV-02, UV-03).
7. **Tests are green but partly vacuous:** about 9 tests pass without doing anything when `samples/` is missing, including every real-JPEG test, and there is no CI (CE-04).

---

## 4. Findings

Severity: P1 = fix before the next release, P2 = should fix, P3 = minor or hygiene. Full evidence, impact and fix text for every ID is in the linked report.

### 4.1 Core crypto and format ([report](.cartographer/reports/core-crypto-format.md))
| ID | Sev | Summary |
|---|---|---|
| CF-01 | P2 | With the experimental cascade enabled, Dual-Ribbon picks the cipher suite twice (`dual.rs:101` and `:143`), so hide fails about 75% of the time. Fix: reuse `suite_for_id(prep.suite_id)`. Feature-flag only, not in release. |
| CF-02 | P2 | `zeroize` features for argon2, chacha20poly1305, chacha20 are off in the workspace `Cargo.toml`, so derived keys and Argon2 state are not wiped. |
| CF-03 | P3 | `decrypt_manifest` frees the plaintext manifest `Vec` (contains the master key) without wiping it. |
| CF-04 | P3 | Filename sanitizer misses `COM¹²³`, `CONIN$`, `CONOUT$`, trailing spaces before the dot, bidi and C1 characters. |
| CF-05 | P3 | Vault name de-dup folds only ASCII case, so `É.txt` and `é.txt` overwrite each other on NTFS. |
| CF-06 | P3 | `VirtualLock` is per page: dropping one key can unlock a page shared with another, and a failed lock is silent. |
| CF-07 | P3 | Master key is also held in an unlocked `Manifest` array. |
| CF-08 | P3 | Spec drift: `PROJECT-SPECS.md:132` has the old layout, the `AppendedTail`+`Raw` cap exception is undocumented, and an early return before Argon2 contradicts the "clean image costs one Argon2 evaluation" claim. |
| CF-09 | P3 | A cascade-suite file opened on a non-cascade build reports "invalid password". |
| CF-10 | P3 | Release profile has `panic=abort` but no `overflow-checks`. |
| CF-11 | P3 | Decode copies large payloads several times (peak memory). |

### 4.2 Carriers and pipeline ([report](.cartographer/reports/core-carriers-pipeline.md))
| ID | Sev | Summary |
|---|---|---|
| CP-01 | P2 | JPEG capacity gate promises about 100% of the `|AC|>=2` set, which wet-paper STC cannot reach. `hide` fails late with `InsufficientCapacity` and does not fall back to `AppendedTail` even with `--allow-overflow`. No test fills a JPEG near capacity. |
| CP-02 | P2 | UERD costs index a zigzag quantization table with natural-order coefficient indices. |
| CP-03 | P2 | UERD block smoothing assumes raster order; `dct-io` emits MCU order, so 4:2:0 and 4:2:2 JPEGs get the wrong neighbours. CP-02 and CP-03 affect stealth only, not extraction. |
| CP-04 | P2 | No dimension, sampling-factor or precision cap: crafted PNG/JPEG headers can force multi-GB allocations (process abort). |
| CP-05 | P2 | PNG re-encode drops all ancillary chunks (iCCP, gAMA, tRNS, ...), which can change colour or transparency. |
| CP-06 | P2 | `write_atomic` silently overwrites the destination, including the cover itself. |
| CP-07 | P2 | PNG HILL/STC uses about 100 B/pixel and Viterbi time is O(n·2^h) with no size guard. |
| CP-08 to CP-15 | P3 | Extra copies in `AppendedTail`, no fsync, Dual-Ribbon feasibility not pre-checked, duplicated PNG/JPEG/dual code with dead variants, stale doc comments (`K_boot`, SOF1, dual prefix), JPEG parser leniency, bespoke unoptimized STC, minor hygiene. |

### 4.3 CLI, eval and tests ([report](.cartographer/reports/cli-eval-tests.md))
| ID | Sev | Summary |
|---|---|---|
| CE-01 | P2 | `hide-dual` strips all trailing CR/LF from env values and uses only the first line of a password file (`commands.rs:624-671`), while `extract`/`ls` strip a single trailing newline only (`password.rs:26-57`). A password file ending in a blank line therefore creates a dual vault that cannot be reopened with the same file. Reproduced by `tests/cli_negative.rs` (spaces in env values, as first described, were **not** a problem). |
| CE-02 | P2 | `hide`, `hide-dual`, `extract` silently overwrite existing files; `--out` may equal `--cover`; there is no `--force`. |
| CE-03 | P2 | `--allow-overflow` is accepted but ignored by `hide-dual` and `eval`. |
| CE-04 | P2 | `samples/` is gitignored and there is no CI, so about 9 tests pass vacuously (all real-JPEG tests). |
| CE-05 | P2 | `kdf_params` is `pub(crate)`, so every integration test runs production Argon2id (128 MiB, t=3, p=4). **Measured in Wave 0:** Argon2 was a minor cost; the suite was slow mainly because `ribbon-core` (STC, HILL) ran unoptimized in test builds. Fixed with a `test-fast-kdf` feature plus `opt-level = 3` for the engine crates in the dev profile: full test execution fell from about 6 minutes to about 70 seconds. |
| CE-06 | P2 | RS steganalysis is a non-standard 2x2 variant with `.abs()` on the estimate and no calibration test. |
| CE-07 | P2 | `report.rs:456` asserts `peak_rss.is_some()`, which fails off Windows. |
| CE-08 to CE-17 | P3 | Chi-square df off by one, SSIM padding and memory, zeroization gaps in password files, Debug-formatted enums in JSON, all errors exit 1, bidi characters in filenames, coverage gaps (no `hide-dual` CLI test, progressive-JPEG test uses a truncated stub, tail truncation only 1 byte for PNG), a tautological test, a dead `SystemTime` hack, Ctrl-C can leave a temp file with plaintext next to the output. |

Verified sound: no `--password` flag, nothing echoes a secret, PSNR, SSIM kernel and constants, chi-square statistic and p-value, gamma routines, and the `unsafe` at `report.rs:394`. Tests do assert real security properties (tamper in all 3 regions, uniform error text, no files written on failure, sanitizer table, decompression cap).

### 4.4 UI logic ([report](.cartographer/reports/ui-logic.md))
| ID | Sev | Summary |
|---|---|---|
| UL-01 | **P1** | PNG/JPEG preview and decode run on the UI thread with no dimension cap (`state.rs:960`, `worker.rs:428/636/642`, `main.rs:473/1483`). Huge image freezes the app, and an out-of-memory allocation aborts it. |
| UL-02 | **P1** | Word-Ribbon passphrase is about 34 bits and the meter says "Strong" (`state.rs:286-328`). |
| UL-03 | P2 | Large-file I/O, hashing and writes run on the UI thread. |
| UL-04 | P2 | Idle lock counts timer ticks, ignores typing and sleep, and wipes an unsaved note. |
| UL-05 | P2 | Clipboard is not cleared on exit and is not excluded from Windows clipboard history or cloud sync. |
| UL-06 | P2 | Lock and Wipe is incomplete and overclaimed; Quick Notes in the Hide queue are never wiped. |
| UL-07 | P2 | Discreet mode still shows stego vocabulary (`{mode:?}`, "stego.png", "Never Reuse Stego"). |
| UL-08 | P2 | Windows file dialogs write registry MRU and Recent Items, contradicting the "zero registry/%AppData%" claim. |
| UL-09 | P2 | Hide can overwrite its own cover; the guard exists only in Repack. |
| UL-10 | P2 | `explorer.exe` is launched by bare name (PATH search). |
| UL-11, UL-12 | P2 | No cancel button; one global `busy` flag; budget job spawns unbounded threads and stale jobs run to completion. |
| UL-13 to UL-19 | P3 | All-or-nothing settings parse and non-atomic write, unparented dialogs with a `RefCell` borrow held across a modal, poisoned mutex skips the wipe, `expect` on a user-reachable path, `main()` is about 1,340 lines, silent overwrite on extract, `build.rs` host-cfg issue. |

### 4.5 UI visual design ([report](.cartographer/reports/ui-visual.md))
| ID | Sev | Summary |
|---|---|---|
| UV-01 | **P1** | No keyboard or screen-reader access. Every custom control is `Rectangle + TouchArea` (not focusable) and `accessible-*` appears nowhere in `ui/`. |
| UV-02 | **P1** | `text-on-accent` is hard white (`theme.slint:118`): white on Signature Gold is 1.84:1. |
| UV-03 | **P1** | Accent is used as text colour (`hide.slint:32, 215, 566`). Gold on cream is 1.75:1, amber 2.43:1. |
| UV-04 to UV-13 | P2 | Status colours fail as small text, 53 text sizes at 9 to 11 px, low-contrast outlines, stock std-widgets (Switch, ComboBox, LineEdit, ...) are not themed, 8 px remove-button hit target, Safe/Avoid chips truncate at 840 px, primary button is buried below the fold, onboarding card may overflow, hard-coded scrim and swatch colours, no font family anywhere. |
| UV-14 to UV-18 | P3 | Discreet mode keeps the flower icon, polka pattern cost, success/error shown by colour alone, copy density, franchise-name exposure if "Mami Tomoe" or "Soul Gem" appears in shipped strings or art. |

---

## 5. Why the UI looks AI-generated, and how to fix it

The reviewer found no gradients or emoji. The generic feel comes from a combination of:

- uniform 16 px frosted-glass cards everywhere,
- a pastel-pink accent with white text,
- ambient glow blobs and a polka-dot pattern,
- sparkle icons on 10+ buttons,
- a centred onboarding layout,
- one flat, bold sans-serif with no hierarchy,
- twee copy ("Surprise Me!", "Extra Sneaky", "Tuck", exclamation marks), which contradicts the project's own research doc ("Honest Precision Over Mysticism"),
- stock std-widgets sitting between custom cards.

### Contrast check of the supplied Mami palette (computed by the reviewer)
| Pair | Ratio | Verdict |
|---|---|---|
| `#E8B84B` gold text on `#FDF9F0` cream | 1.75:1 | Fails. Use gold for fills, icons, borders only (as your own rule says). |
| `#D49635` amber on cream | 2.43:1 | Fails as text. |
| White on gold | 1.84:1 | Fails. Button labels must be `#2A1D15`, which gives 8.86:1. |
| Gold text on dark `#1C1511` | 9.78:1 | Passes. |
| Success, warning, info, error as small text on surface | 3.69, 2.78, 4.13, 4.39 | Fail. Need darker text variants. |
| Dark-mode error text | 3.50:1 | Fails. |

The reviewer derived replacement values (marked as needing your approval): `accent-text #7A5410` (6.44:1), `border-strong #A58B5C` (3.10:1), `text-secondary #6B5848`, and per-status text colours.

### Migration plan (summary, full token table in the report)
1. Bundle static OFL fonts: **Playfair Display** (headings) and **Plus Jakarta Sans** (body), digits always in the sans. Add them as `.ttf` files with `import` in Slint and embed them, which works with `+crt-static` and keeps the app zero-install. This was not confirmed against the Slint 1.19 docs, so test it first.
2. Replace the 25 nested-ternary colour properties in `theme.slint` with one `ThemeColors` struct, with the old names kept as aliases so views need no edits. Do not name it `Palette`, because std-widgets already exports that.
3. Make **Mami Light (id 0) and Mami Dark (id 1)** the default. The existing themes shift to ids 2 to 5, with a `theme_version` field in `ribbon-settings.json` so old settings still load. `portable.rs` and `main.rs` PRESETS need the new ids.
4. Cards become opaque with a 6 px radius, a 1 px `#E2D4B7` border and a warm shadow (`rgba(42,29,21,0.08)`). Controls use 4 px, and pills are used only for state.
5. Original identity ideas, all feasible in pure Slint: gilded hairline dividers with a small fleuron, a ribbon-bow mark replacing the flower, Roman-numeral navigation in the serif, a lace-lattice background pattern replacing dots, a baroque double frame on just the locked card and onboarding, and a gem-shaped budget gauge (an egg-shaped gem whose overlay opacity tracks fill, since Slint cannot clip to a path). Keep the text tier label next to the gauge so colour is never the only signal.
6. Fix accessibility alongside: wrap custom controls in `FocusScope` with `accessible-*` and a 2 px focus ring, enforce a 12 px text floor, a sticky primary action bar, wrapping safe/avoid chips, and 28 px hit targets.
7. Gate fonts and ornaments on `!discreet-mode` so Discreet mode stays neutral.

Effort estimate from the reviewer: the theme file and widgets are medium, the six views are the large part, everything else is small.

**Decisions only you can make:** whether to renumber theme ids (or append Mami as ids 4 and 5 and change the default instead), whether to approve the derived colours, the copy tone, and whether to call it "Mami Tomoe" in the UI at all. The reviewer recommends a palette-only homage such as "Tea Party" so no franchise name or art ships in the binary.

---

## 6. Recommended order of work

**Quick wins (hours each)**
1. Never overwrite `--cover` or an existing output without confirmation (CP-06, CE-02, UL-09, UL-18).
2. Replace the Word-Ribbon generator with 6+ words and fix the strength meter (UL-02).
3. Turn on the `zeroize` features for argon2, chacha20poly1305 and chacha20 (CF-02), and wipe the manifest `Vec` (CF-03).
4. Make `hide-dual` and `extract` normalise passwords the same way (CE-01).
5. Fix the dual double-suite roll with `suite_for_id(prep.suite_id)` (CF-01).
6. Add `overflow-checks = true` to the release profile (CF-10).

**Medium**
7. Add dimension and memory caps to PNG and JPEG parsing, and move previews and big I/O off the UI thread (UL-01, UL-03, CP-04, CP-07).
8. Fix the UERD indexing and neighbour order, and make the JPEG capacity gate honest with an `AppendedTail` fallback (CP-01 to CP-03).
9. Make the tests meaningful: generate small synthetic JPEG covers in the tests instead of relying on `samples/`, lower Argon2 cost behind a test-only hook, add a `hide-dual` CLI test, and set up a basic CI (CE-04, CE-05, CE-14).
10. Accessibility and contrast fixes (UV-01 to UV-03).

**Larger**
11. The Mami theme migration and new visual identity (section 5).
12. Split `main()` (about 1,340 lines) and `state.rs`, and add cancellation to workers (UL-11, UL-17).
13. Correct the docs that drifted from the code (CF-08, CP-12) and the "zero registry" claim (UL-08).

---

## 7. What I did not check

- No fuzzing, no runtime profiling, and no actual memory or time measurements; the reviewer figures are analytic.
- No screenshots of the running GUI. Layout findings at 840x600 and 1020x710 come from reading the Slint source and should be verified visually.
- `cargo audit` or any dependency CVE scan was not run. Several dependency versions in `Cargo.toml` (argon2 0.6, chacha20poly1305 0.11, zstd 0.14, windows-sys 0.101) are newer than I can vouch for. They resolve and the tests pass, but I did not check them against advisories.
- Steganalysis resistance (how detectable the output is against modern detectors) is outside a code audit; only the correctness of the in-repo metrics was reviewed.
- Slint 1.19 behaviours flagged "verify" in the UI report (font embedding, runtime `Palette` overrides, software-renderer shadows) are unconfirmed.

## 8. Housekeeping

`.cartographer/` is new and untracked. It holds `scope.json` and the five detailed reports. Keep it for the details behind each ID, or delete it after you have read this file; it can also be added to `.gitignore`.
