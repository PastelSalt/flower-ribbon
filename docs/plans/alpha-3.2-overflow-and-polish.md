# Alpha 3.2 Plan — Overflow Mode ("Ribbon-Tail") & E2E Audit Polish

**Plan Version:** `v1`  
**Target Milestone:** `v0.1.0-alpha.3.2`  
**Status:** `Completed`  
**Author:** PastelSalt (`Kyle Zoleta`)  
**Previous Milestone:** [Alpha 3.1 (`v0.1.0-alpha.3.1`)](./alpha-3.1-audit-fixes.md)

---

## Goals

1. Close all three remaining findings (`A3.2-01`–`A3.2-03`) from the Alpha 3.1 E2E audit:
   - Prevent horizontal scrollbars inside inner file-queue and vault-file `ScrollView`s in `HideView` and `ExtractView`.
   - Repair the two broken relative Markdown links in `LOG.md`.
   - Neutralize pre-interaction Discreet Mode strings containing `"secret"` before a user opens Settings or toggles Discreet Mode at runtime.
2. Add opt-in **Unlimited-Size Encrypted Overflow Mode ("Ribbon-Tail")** (`A3.2-04`–`A3.2-07`) so users can attach files larger than pixel/DCT capacity (e.g. a 100 MiB video inside a 5 MiB PNG/JPEG) whenever the cover fits the 312 B (`HEADER_OVERHEAD_BITS`) header:
   - Zero plaintext magic headers or unencrypted metadata in the appended tail (`EmbeddingMode::AppendedTail = 0x20`).
   - Only Flower Ribbon with the exact passphrase (`Argon2id` + `XChaCha20-Poly1305`) can authenticate, strip/parse, and extract the tail.
   - Explicit stealth-loss warning in CLI (`stderr`) and GUI (`tier == 5` status meter + amber callout banner) that overflowing inflates output file size visibly.
   - Keep **Dual-Ribbon (`Optional: Decoy Vault`)** pixel-capacity-bounded because Dual-Ribbon relies on wet-paper STC channels inside pixel data.
3. Bump portable metadata & UI version strings cleanly to `0.1.0-alpha.3.2` (`A3.2-08`) and complete a full E2E verification, portable build, black-box CLI test, live `PrintWindow` UI capture, Markdown link audit, and local commit.

---

## Scope & Task Matrix

| ID | Component | Change |
| :--- | :--- | :--- |
| `A3.2-01` | `apps/ribbon-ui/ui/views/{hide,extract}.slint` | Add `content-width: self.visible-width;` on inner file-queue and vault-file `ScrollView`s. |
| `A3.2-02` | `LOG.md` | Fix relative links `./alpha-2.3-onboarding-fix.md` and `../../crates/ribbon-core/src/carrier/hill.rs`. |
| `A3.2-03` | `apps/ribbon-ui/{src/main.rs,ui/views/hide.slint,ui/components/widgets.slint}` | Neutralize pre-interaction Discreet Mode defaults (`"secret"`). |
| `A3.2-04` | `crates/ribbon-core` (`format`, `codec`, `carrier/{png,jpeg}`, `pipeline`) | Add `EmbeddingMode::AppendedTail = 0x20`, strict `png_iend_end_offset` / `jpeg_eoi_end_offset` boundary helpers, >2 MiB 64 KiB Zstd probe fast-path, `HideOptions::allow_overflow`, `HideOutput::embedding_mode`, and `overflow_tail.rs` integration suite. |
| `A3.2-05` | `apps/ribbon-cli/src/commands.rs` | Add `--allow-overflow` on `hide` and emit clear `stderr` stealth-loss warning when `AppendedTail` is used. |
| `A3.2-06` | `apps/ribbon-ui/{src/state.rs,src/worker.rs,src/portable.rs}` | Strip appended tails before preview decoding, add `O(1)` >2 MiB budget estimator (`tier == 5`), enable `allow_overflow = true` on single hide & vault repack, and raise `max_decompressed_mb` cap (`16..=4096`). |
| `A3.2-07` | `apps/ribbon-ui/ui/{views/hide.slint,views/settings.slint,components/widgets.slint}` | Add `tier == 5` Overflow badge & amber warning banner, keep Dual-Ribbon capacity-blocked (`tier >= 4`), enable single-vault CTA on `tier == 5`, and raise Settings memory limit SpinBox to `4096`. |
| `A3.2-08` | `Cargo.toml`, `scripts/package-portable.ps1`, Slint UI, docs | Bump version strings to `0.1.0-alpha.3.2` / `Alpha 3.2`, update `CODEMAP.md`, `README.md`, `docs/plans/README.md`, `LOG.md`. |

---

## Verification Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes under both default features and `--features experimental-cascade`.
2. `cargo test --workspace` and `cargo test --workspace --features experimental-cascade` pass (only existing `#[ignore]` microbench ignored).
3. `.\scripts\package-portable.ps1` produces `dist/flower-ribbon-v0.1.0-alpha.3.2-win64-portable.zip` with `0` non-system CRT DLL dependencies via `dumpbin /dependents`.
4. Black-box `ribbon-cli.exe` test embeds a 25 MiB synthetic incompressible binary into `samples/sample-1.png` and `samples/sample-1.jpg` with `--allow-overflow`, verifies stderr warning, `ls`, BLAKE3 round-trip match on `extract`, uniform wrong-password failure, and 1-bit tail corruption rejection.
5. Live `PrintWindow` capture confirms Discreet Mode neutral defaults and clean Hide/Extract/Settings layout.
6. Markdown relative link audit passes with `0` broken links and `git diff` contains zero unintended contributor leaks.
