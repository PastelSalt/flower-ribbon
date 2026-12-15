# Alpha 2 Refinement Plan (`v0.1.0-alpha.2`)

- **Plan Version:** `v2` (Consolidated UI/UX refinement baseline incorporating comparative research proposals `UX-1`, `UX-3`, `UX-4`, `UX-5`, `UX-6`, `UX-7`)
- **Target Release:** `v0.1.0-alpha.2` (Alpha 2 Early Prototype Refinement)
- **Type:** Focused Refinement Plan (non-breaking over Alpha 1 `v0.1.0-alpha.1`)
- **Author / Maintainer:** `PastelSalt`
- **Status:** `Completed` (Workstreams A–E + `Opt-1`–`Opt-5` + `UX-1/3/4/5/6/7` implemented & automated suite verified; manual live GUI launch pending visual inspection; `Opt-6`, `UX-2`, and `UX-8` deferred to Alpha 3)
- **Baseline:** [`phase-0`](./phase-0-feasibility.md)–[`phase-6`](./phase-6-experimental-backlog.md) (`v0.1.0-alpha.1` committed at `b390b1c`)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md), [`docs/RESEARCH.md`](../RESEARCH.md), [`docs/architecture.md`](../architecture.md), [`docs/threat-model.md`](../threat-model.md)

---

## 1. Goal & Scope

Alpha 2's **primary focus is UI/UX polish, visual life, and personalization** paired with minimal, targeted engine updates (zero-install portable packaging, backwards-compatible multi-file `RibbonVault`, and uniform clean-image password prompting), while maintaining **100% backwards compatibility** with every Alpha 1 single-file PNG (`v1`–`v3`) and Baseline JPEG stego image.

- **In Scope:**
  1. **Workstream E (Primary Focus — Onboarding, Brand Identity & Visual Life):** Always-on, skippable startup onboarding walkthrough, `"Ribbon-Wrap"` keepsake unlock (`UX-1`), Signature Bloom Capacity Gauge (`UX-3`), live `"Paper & Ink"` Theme Studio (`UX-5`) with custom accent swatches & dark mode, optional canvas background patterns, amplified pixel-diff heatmap in `Analyze` (`UX-7`), custom vector icons, and reduced-motion micro-animations.
  2. **Workstream A:** True portable run-and-go Windows packaging (no installer, zero Registry/AppData writes, `Portable • RAM Only` / `Portable • Local JSON` status pill `UX-6`, static CRT check, embedded `.ico`, ZIP release helper).
  3. **Workstream B:** Multi-file image vault container (`RibbonVault` at Manifest offset `246`) + CLI `ls`/`extract --only` + unified GUI **Open / Vault File Manager** (showing e.g. 3 secret files hidden inside 1 image).
  4. **Workstream C:** Clean-image uniform password prompt (`UX-1` uniform gentle card shake & calm error on clean/wrong images) spending identical Argon2id cost.
  5. **Workstream D (Approved Additions):** `Opt-1` (Explorer drag/argv launch), `Opt-2` + `UX-4` (Zero-disk `"Keepsake Drawer"` RAM previewer + 15s clipboard auto-clear countdown), `Opt-3` + `UX-6` (Auto-lock idle wipe + minimize-to-lock guard + `Ctrl+L`), `Opt-4` (Default-ON timestamp scrubbing), and `Opt-5` (Discreet Viewer appearance toggle).
- **Non-Goals (Alpha 2 — Deferred to Alpha 3):**
  - Windows MSI/NSIS/Inno installers or background auto-updaters.
  - Lossy platform re-compression resistance (social media uploads remain destructive).
  - `Opt-6` Dual-Password Decoy Vault ("Dual-Ribbon"), `UX-2` (live-window OS drag-and-drop routing; Alpha 2 handles Explorer drop-onto-`.exe` via `Opt-1`), and `UX-8` (offline 1,024-word Word-Ribbon passphrase generator).

---

## 2. Workstream A — True Portable Run-and-Go Packaging (No Installer)

1. **Zero-Install Contract & Portable Status Badge (`UX-6`):**
   - Standalone `ribbon-ui.exe` and `ribbon-cli.exe` run from any folder or USB drive with **zero installation**, **zero Windows Registry writes**, and **zero `%AppData%` / `%LocalAppData%` state**.
   - Settings stay in RAM by default; an optional **Save Portable Settings** button writes `ribbon-settings.json` strictly beside the running executable (never into system profile directories).
   - Sidebar footer displays an honest live **`Portable • RAM Only`** / **`Portable • Local JSON`** status pill (`UX-6`).
2. **Static CRT & Dependency Audit:**
   - Evaluate adding `"-C", "target-feature=+crt-static"` under `[target.x86_64-pc-windows-msvc]` in `.cargo/config.toml` and verify compatibility with `slint` `1.19` (`renderer-femtovg`), `zstd`, and `rfd`.
   - Verify with `dumpbin /dependents target\release\ribbon-ui.exe` and `ribbon-cli.exe` that no `VCRUNTIME140*.dll` or non-OS runtime DLLs are required on clean Windows 10/11 installations.
3. **Executable Icon & Portable Bundle Script:**
   - Derive a clean Flower Ribbon `.ico` asset from the vector motif and embed it via `winresource` in `apps/ribbon-ui/build.rs`.
   - Add `scripts/package-portable.ps1` to build hardened `--release` binaries and assemble `flower-ribbon-v0.1.0-alpha.2-win64-portable.zip` (containing `ribbon-ui.exe`, `ribbon-cli.exe`, `README.md`, `LICENSE`) plus `SHA256SUMS.txt`.

---

## 3. Workstream B — Multi-File Image Vault ("Embedded File Manager")

### 3.1 Backwards-Compatible Binary Format Extension
- Dedicate Manifest offset `246` (1 byte from existing 10-byte `reserved[0..10]` at `246..256`, leaving `reserved` as `9` zero-verified bytes at `247..256`) as `payload_kind: u8`:
  - `0x00` — **Single File (Alpha 1 Legacy):** 100% backwards-compatible with every `v0.1.0-alpha.1` PNG and JPEG stego file (where offset `246` is always `0x00`).
  - `0x01` — **Ribbon Vault Bundle (`RibbonVault`):** Multi-file container packed inside Region 3 *before* Zstd compression and AEAD encryption so filenames, file count, timestamps, and contents share Zstd compression and stay hidden with zero plaintext leakage.
- **`crates/ribbon-core/src/format/vault.rs` Binary Layout (Little-Endian):**
  - Header: magic `b"RVLT"` (`4` B) | `vault_version: u16 = 1` (`2` B) | `entry_count: u32` (`<= 4096`, `4` B)
  - Per entry (`entry_count` times):
    - `path_len: u16` (`1..=256`, `2` B)
    - `raw_len: u64` (`8` B)
    - `mtime_unix: u64` (`8` B; `0` when scrubbed)
    - `blake3_digest: [u8; 32]` (`32` B)
    - `path_utf8: [u8; path_len]` (sanitized per segment via `format/sanitize.rs` and checked for duplicate/colliding basenames on extract)
    - `data: [u8; raw_len]`
- **Safety Invariants:**
  - Validate `sum(raw_len) <= payload_raw_len <= max_decompressed_bytes` prior to allocation.
  - Verify per-entry `blake3_digest` alongside outer AEAD authentication.
  - Legacy `payload_kind == 0x00` stego images automatically wrap into a 1-entry `RibbonVault` view in the GUI and CLI `ls` without requiring re-encoding.

### 3.2 CLI Refinements (`apps/ribbon-cli`)
- **`hide`:** Allow repeatable `--payload <FILE>` and `--payload-dir <DIR>` to pack multiple files into a single PNG or Baseline JPEG (single `--payload` can stay compact `0x00` or opt into vault `0x01`).
- **`ls` (New Subcommand):** `ribbon-cli ls --stego <IMAGE>` unlocks in RAM and prints contained entries (sanitized name, raw size, BLAKE3 prefix) or `--json`, writing zero files to disk.
- **`extract`:** Unpacks all entries (creating unique sanitized paths cleanly) or filters specific entries with repeatable `--only <NAME>`.

### 3.3 GUI Refinements (`apps/ribbon-ui`)
- **Hide View Pack Queue:** Support adding multiple files (`Add Files...`, `Remove`, `Clear`) showing file list + total raw size against the live Stealth Budget Meter (`bpp` / `bpnzAC`).
- **Unified Open / Vault File Manager View:**
  - Load/drop any PNG or Baseline JPEG → displays passphrase unlock prompt.
  - On unlock, renders an interactive in-memory **File Manager** listing all contained files (for example, 3 secret files inside 1 image) with per-row checkboxes, sanitized filename, byte size, and quick actions:
    - **Preview in RAM** (Opt-2: view text/small images inside the window without touching disk)
    - **Extract Selected...** / **Extract All...** (atomic same-volume NTFS writes)
    - **Modify & Re-pack onto Fresh Cover...** (adds/removes files from the unlocked RAM vault and embeds into a *newly selected clean cover image*, deliberately disallowing re-embedding over the same stego carrier to avoid double-stego distortion)
    - **Lock & Wipe RAM** (zeroizes unlocked vault buffers immediately and returns to the locked prompt)

---

## 4. Workstream C — Clean-Image Uniform Password Prompt (Anti-Probing Behavior)

- **Always-Prompt Zero-Oracle UX:** Loading or dropping *any* valid 8-bit PNG or Baseline JPEG — whether stego or completely clean/unmodified — presents the **exact same locked state**:
  > `"Protected Image Container — Enter passphrase to unlock"`
- **No Pre-Password Stego Indicator:** Never display "no payload found", capacity hints, or checksum clues before a valid passphrase is entered and Manifest AEAD succeeds.
- **Constant-Cost Decoy Execution:** When a user enters a passphrase for a clean image, `ribbon-ui` runs the identical extraction path (`partition_bootstrap_and_remaining` / JPEG header pool + full Argon2id `128 MiB`, `t=3`, `p=4` + Manifest XChaCha20-Poly1305 decrypt + constant-time failure), taking the same ~200–400 ms and returning the uniform message:
  > `"Unable to unlock — incorrect passphrase or unreadable container."`
- **Optional Failed-Attempt Friction Cooldown:** Configurable UI toggle adding progressive delay on consecutive unlock failures (`1s → 2s → 4s` cap) to further slow casual snooping in the desktop app (disabled in headless CLI scripting).

---

## 5. Workstream D — Approved Alpha 2 Additions (`Opt-1`–`Opt-5`) & Deferred Scope

- **[Approved] `Opt-1` — Windows Explorer "Open With" & Launch-Argument Support:** Running `ribbon-ui.exe path\to\image.png` (or dragging an image onto the `.exe` icon on Desktop/USB) parses the optional path argument and opens straight into the uniform locked password prompt for that image (working identically for stego and clean images).
- **[Approved] `Opt-2` + `UX-4` — Zero-Disk In-Memory "Keepsake Drawer" Previewer & 15s Clipboard Auto-Clear:** Preview UTF-8 text (`.txt`, `.md`, `.json`, `.csv`, logs up to `512 KiB`) and small PNGs inside a slide-in `Zeroizing<Vec<u8>>` RAM drawer inside the Vault File Manager without writing temporary files to disk; copying secret text starts a live **15-second clipboard auto-clear countdown pill** (`UX-4`, inspired by KeePassXC).
- **[Approved] `Opt-3` + `UX-6` — Auto-Lock Idle Timer, Minimize-to-Lock Guard & `Ctrl+L` Wipe:** Automatically lock and zeroize any unlocked in-memory vault (and preview/clipboard state) after a configurable idle timeout (default `3 min`), immediately on `Ctrl+L` / **Lock & Wipe RAM**, or optionally whenever the window is minimized (`Auto-lock when minimized`, `UX-6`).
- **[Approved] `Opt-4` — Privacy Timestamp Scrubbing:** Settings toggle **Strip File Timestamps** (default **ON**) so packed `RibbonVault` entries zero out `mtime_unix` instead of leaking local filesystem timestamps (matching CLI `--strip-timestamps` default behavior).
- **[Approved] `Opt-5` — Discreet Image Viewer Appearance Mode:** Settings toggle switching the window chrome to a neutral image-viewer presentation (`"Image Viewer"` titlebar displaying the cover image cleanly) while retaining a subtle `Unlock` trigger and the uniform clean-image password prompt.
- **[Deferred to Alpha 3] `Opt-6` — Dual-Password Decoy Vault:** Plausible-deniability container unlocking different files depending on passphrase. Deferred past Alpha 2 due to strict cover-capacity halving and cross-layer steganalysis interference.

---

## 6. Workstream E — Skippable Startup Onboarding, Themes & Visual Life (UI/UX Core)

1. **Always-Show, Instantly Skippable Startup Onboarding Walkthrough (`views/onboarding.slint`):**
   - **Startup Behavior:** Displays automatically on every normal launch by default as a clean modal card overlay (`4` concise interactive steps with step dots, **Back**, **Next / Get Started**, and a prominent **Skip** button + `Esc` key dismissal).
   - **Walkthrough Slides:**
     1. *Pack Multiple Secret Files into 1 Image* (multi-file `RibbonVault` + drag/drop Hide flow).
     2. *Open & Manage Files Inside Any Image* (uniform password prompt on clean & stego images alike, plus in-RAM File Manager).
     3. *Read the Stealth Budget Meter & Stay Portable* (`Green`/`Yellow`/`Red` density guardrails + zero-install single `.exe` portability).
     4. *Honest Golden Rules* (share unmodified originals — never re-upload via lossy chat/social apps — and choose strong passphrases).
   - **Smart Bypass for `Opt-1` Direct Image Launch:** When launched with an image path argument (`ribbon-ui.exe path\to\image.png`), skip the onboarding overlay straight into the uniform locked password prompt so Explorer integration and anti-probing stay seamless.
   - **Controls:** Include a **"Replay Tutorial"** button in `About` / `Settings` and an optional `"Show onboarding tutorial on startup"` toggle (default **ON**, saved only if the user chooses **Save Portable Settings**).

2. **Reactive Theme, `"Paper & Ink"` Theme Studio & Accent Personalization (`theme.slint`, `views/settings.slint`, `UX-5`):**
   - Replace static color constants in `RibbonTheme` with reactive theme + accent tokens supporting 4 curated built-in themes:
     - **Sakura Blossom** *(Default)* — soft pastel pink & warm cream surfaces.
     - **Lavender Mist** — muted lilac cards & cool porcelain background.
     - **Matcha Cream** — gentle sage botanical tones & ivory surfaces.
     - **Midnight Petal** — dark charcoal-plum surfaces with crisp high-contrast rose accents.
   - Add clickable **Accent Color Swatches** (and subtle card glassiness/softness controls) alongside a live miniature **`Paper & Ink` preview card** (`UX-5`) inside Settings so theme, accent swatch, and background pattern edits preview in real time.
   - Keep `StealthBudgetMeter` semantic colors (`Green`, `Yellow`, `Red`) crisp and contrast-accessible across both light and dark themes.

3. **Custom Vector Icons, `"Ribbon-Wrap"` Unlock (`UX-1`), Bloom Gauge (`UX-3`) & Micro-Interactions (`components/icons.slint`, `components/widgets.slint`):**
   - Author clean pure-Slint SVG-path vector icons (`RibbonIcon`) for sidebar tabs (`Hide`, `Vault / Extract`, `Analyze`, `Settings`, `About`), lock/unlock states, Vault File Manager file types (text/doc, image, code/JSON, generic binary), and action buttons (`Add`, `Preview`, `Extract`, `Re-pack`, `Lock`).
   - Implement **`UX-1` ("Ribbon-Wrap" Keepsake Card & Tactile Unlock):** locked cover images render inside a frosted keepsake card tied with a diagonal SVG ribbon badge; valid passphrases smoothly transition into the unlocked Vault File Manager, while wrong passphrases or clean images perform a subtle horizontal card shake + calm uniform error.
   - Implement **`UX-3` (Signature Bloom Capacity Gauge):** pair `StealthBudgetMeter` (`bpp` / `bpnzAC`) with a 4-petal `FlowerMark` state (`Blooming` Green, `Folded` Yellow, `Wilted` Red) and plain-English coaching tooltips.
   - Add responsive hover/transition micro-animations and gentle `FlowerMark` breathing motion during background crypto/`oxipng`/STC jobs (strictly honoring OS/Slint reduced-motion settings), paired with the custom `.ico` embedded in `ribbon-ui.exe` (`apps/ribbon-ui/build.rs`).
   - Add **`UX-7` (Amplified Pixel-Difference Heatmap in `Analyze` Tab):** compute an optional in-memory `|cover - stego| × 128` pastel-rose diff overlay beside Cover/Stego PNG previews so users visually witness `PNG v1` random scatter vs. `PNG v2/v3` HILL texture hugging.

4. **Optional Canvas Background Patterns (`components/background_pattern.slint`, `views/settings.slint`):**
   - Add an optional **Canvas Background Pattern** selector in Settings with subtle, low-contrast vector/gradient motifs layered cleanly behind translucent `backdrop-blur` cards:
     - `None (Solid)` — flat theme canvas background.
     - `Soft Polka Dots` — light repeating grid of translucent theme-tinted dots.
     - `Diagonal Ribbon Stripes` — soft pastel diagonal ribbon bands.
     - `Petal Watermark` — faint oversized corner flower-petal silhouettes synced to the active accent color.
     - `Ambient Glow` — soft radial pastel gradient halos matching the active theme.
   - Include a **Subtle / Off** pattern intensity control and automatically fall back to clean `None (Solid)` whenever **`Opt-5` Discreet Viewer Mode** is active.

---

## 7. Candidate Target File Map (Alpha 2)

- `CREATED`: `crates/ribbon-core/src/format/vault.rs` — `RibbonVault` & `VaultEntry` serialization, bomb caps, per-entry BLAKE3 checks, collision-safe sanitization.
- `CREATED`: `scripts/package-portable.ps1` — Portable ZIP + SHA256 packager.
- `CREATED`: `apps/ribbon-ui/assets/flower_ribbon.ico` (or generated icon) & `apps/ribbon-ui/build.rs` update.
- `CREATED`: `apps/ribbon-ui/ui/components/icons.slint`, `apps/ribbon-ui/ui/components/background_pattern.slint`, `apps/ribbon-ui/ui/views/onboarding.slint` — Custom pure-Slint vector icons, optional canvas background pattern renderer, and 4-step skippable startup tutorial overlay.
- `MODIFIED`: `.cargo/config.toml`, `Cargo.toml` — Evaluate `+crt-static`, bump workspace version to `0.1.0-alpha.2`.
- `MODIFIED`: `crates/ribbon-core/src/format/mod.rs`, `crates/ribbon-core/src/pipeline.rs` — Offset `246` `payload_kind` (`0x00`/`0x01`), multi-file hide/list/extract APIs.
- `MODIFIED`: `apps/ribbon-cli/src/commands.rs` — Repeatable `--payload` / `--payload-dir`, `ls`, `--only`.
- `MODIFIED`: `apps/ribbon-ui/ui/...`, `apps/ribbon-ui/src/...` — Reactive `RibbonTheme` presets, accent swatches & `"Paper & Ink"` live preview (`UX-5`), `"Ribbon-Wrap"` unlock card (`UX-1`), Signature Bloom gauge (`UX-3`), amplified diff heatmap in `Analyze` (`UX-7`), animated micro-interactions, unified Vault File Manager UI, multi-file pack queue, clean-image uniform prompt, launch-arg loader (`Opt-1`), RAM `"Keepsake Drawer"` previewer + 15s clipboard auto-clear (`Opt-2` + `UX-4`), idle + minimize auto-lock + `Ctrl+L` wipe (`Opt-3` + `UX-6`), portable status pill (`UX-6`), timestamp-strip toggle (`Opt-4`), and Discreet Viewer appearance toggle (`Opt-5`).
- `CREATED`: `tests/vault_roundtrip.rs` — Multi-file vault round-trips, Alpha 1 legacy `0x00` compatibility, clean-image uniform-error verification, filename collision & bomb-cap fault tests.
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`, `docs/plans/README.md`.

---

## 8. Verification & Exit Criteria (When Implemented)

- [x] `cargo clippy --workspace --all-targets -- -D warnings` passes (`0` warnings, both default and `--features experimental-cascade`).
- [x] `cargo test --workspace` and `cargo test --workspace --features experimental-cascade` pass (including multi-file vault, Alpha 1 backward compatibility, clean-image uniform-error tests, and `ribbon-ui` state/preview/heatmap unit tests).
- [x] Hardened portable release build (`cargo build --release -p ribbon-ui -p ribbon-cli` via `scripts/package-portable.ps1`) passes `dumpbin /dependents` runtime DLL audit with zero external VC++ redistributable (`VCRUNTIME140*` / `MSVCP140*`) imports and writes no Registry/`%AppData%` entries.
- [ ] Clean image vs. multi-file stego image UI behavior manually inspected in live window *(Slint `1.19` UI compiles cleanly, `vault_roundtrip` CLI + `ribbon-ui` unit tests pass, and portable release binary is built; pending interactive desktop launch by user)*.
- [ ] Onboarding & Visual Customization manually inspected in live window *(4-step onboarding, 4 themes + live `"Paper & Ink"` preview, optional background patterns, `"Ribbon-Wrap"`, Bloom gauge, `Analyze` diff heatmap, and pure-Slint icons compiled and packaged; pending interactive desktop launch by user)*.
- [ ] Approved `Opt-1`–`Opt-5` & `UX-4`/`UX-6` manually inspected in live window *(underlying portable JSON settings, `Opt-1` argv routing, RAM preview/diff unit tests, `arboard` 15s wipe timer, idle/minimize auto-lock, default `mtime_unix == 0` stripping, and Discreet Viewer wiring compiled and packaged; pending interactive desktop launch by user)*.
