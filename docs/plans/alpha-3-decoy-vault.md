# Alpha 3 Plan (`v0.1.0-alpha.3`) — Live Visual UI Fixes & Opt-In Dual-Password Decoy Vault ("Dual-Ribbon")

- **Plan Version:** `v2` (Live Visual UI Audit Fixes + Alpha 2.4 Polish + Opt-In Dual-Ribbon Decoy Vault)
- **Target Release:** `v0.1.0-alpha.3` (Alpha 3 Refinement)
- **Type:** Live Visual UI/UX Remediation + Experimental R&D (`Opt-6` Dual-Ribbon)
- **Author / Maintainer:** `PastelSalt`
- **Status:** `Completed — Alpha 3 (v0.1.0-alpha.3)`
- **Prerequisites:** [`alpha-2.4-audit-fixes.md`](./alpha-2.4-audit-fixes.md) (`v0.1.0-alpha.2.4`, commit `83579be`)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md), [`docs/benchmarks-phase6.md`](../benchmarks-phase6.md), [`docs/threat-model.md`](../threat-model.md)

---

## 1. Goal & Threat Model Positioning

Alpha 3 first closes **every visual layout, contrast, scrolling, and Windows dark-mode styling issue (`VIS-1`–`VIS-8`)** surfaced by live `EnumWindows` + `PrintWindow` inspection of the running `v0.1.0-alpha.2.4` desktop UI, and then delivers **strictly optional, opt-in** support for **Opt-6 (Dual-Password Plausible-Deniability Decoy Vault — "Dual-Ribbon")**.

Standard single-vault packing remains the default across both the CLI and GUI (zero change to everyday single-password workflows, file sizes, or distortion budgets). When the user explicitly opts in, a single cover image can carry **two independent, cryptographically separate encrypted vaults** with zero structural difference from an ordinary single-vault or clean image:

- **`Password A` (Outer / Decoy Passphrase):** Unlocks **Vault A** containing harmless, believable decoy files.
- **`Password B` (Inner / Hidden Passphrase):** Unlocks **Vault B** containing sensitive real files.
- **Wrong Passphrase / Clean Image:** Performs the same single Argon2id check and fails uniformly with identical latency and error messaging.

### Honest Operational Caveats (Non-Negotiable Disclosures)
1. **Shared Distortion Budget:** Both vaults share the same image pixels (`bpp`), so total embedded density equals `Decoy + Hidden`; high combined payloads quickly cross Yellow/Red statistical steganalysis thresholds (`> 0.10–0.25 bpp`).
2. **No Independent Re-Pack of Vault A:** Adding or deleting files using `Password A` alone on an existing dual-stego image would corrupt or overwrite Vault B. Any vault edit **must** re-pack both vaults together onto a **fresh, never-published clean cover**.
3. **Same Scope Boundaries:** Known-original cover diffing and ML-based spatial steganalysis can still detect overall embedding energy; plausible deniability applies against cryptographic probing and coerced passphrase inspection when `Password A` is disclosed.

---

## 2. Workstream 0 — Live Visual UI Audit Fixes & Alpha 2.4 Polish (`VIS-1`–`VIS-8`)

Real GUI screenshot inspection (`1020×710` and `840×600` live captures on Windows) revealed critical rendering defects invisible to headless compilation checks:

### `VIS-1` (Critical) — Fix Windows OS Dark Mode `Palette.color-scheme` Mismatch on Standard Widgets
- **Observed Visual Bug:** When Windows OS uses Dark Mode while Flower Ribbon defaults to light themes (`Sakura Blossom`, `Lavender Mist`, `Matcha Cream`, `Discreet Mode`), `std-widgets.slint` (`LineEdit`, `TextEdit`, `ComboBox`, `SpinBox`) adopts white/invisible dark-mode foreground colors over white backgrounds — making passphrase boxes, Quick Note text fields, Theme Preset / Background Pattern dropdowns, and SpinBoxes appear completely invisible or blank.
- **Fix:** Bind `Palette.color-scheme` (via `"std-widgets.slint"`) reactively to `RibbonTheme.is-dark && !RibbonTheme.discreet-mode ? ColorScheme.dark : ColorScheme.light`, and wrap/style text fields (`LineEdit`, `TextEdit`) and pickers inside clean `RibbonTheme.bg-input` / `RibbonTheme.border-soft` containers so placeholders, focus rings, typed text, and combo labels have crisp high contrast across every theme.

### `VIS-2` (Critical) — Eliminate Horizontal `ScrollView` Clipping at `840×600` & Header Collisions
- **Observed Visual Bug:**
  - `ScrollView` views (`SettingsView`, `HideView`, `AboutView`, `ExtractView`, `AnalyzeView`) allowed horizontal virtual overflow at `840×600` instead of constraining content to visible width — clipping `"Surprise Me!"`, swatches, ComboBoxes, right-column switches (`"Frosted Card Blur"`, `"Discreet Viewer Mode"`, `"Failed-Unlock Cooldown"`), and `"Replay Tutorial"` off the right edge of `SettingsView`.
  - In `HideView` Card 2 at `840px`, `"2. What to Tuck Inside"` collided with `"No secret files queued yet"`.
  - In `RibbonButton` ([`widgets.slint`](../../apps/ribbon-ui/ui/components/widgets.slint)), toggled labels like `"Hide Composer"` sat flush against narrow button edges without elision.
- **Fix:**
  - Constrain `viewport-width: self.visible-width;` on all view `ScrollView`s (so child cards reflow vertically instead of scrolling/clipping horizontally off-screen).
  - Add `wrap: word-wrap;` on Settings description labels, shorten Card 2 summary text + add `horizontal-stretch: 1; overflow: elide;`, add `overflow: elide` on `RibbonButton` label `Text`, and shorten `"Hide Composer"` → `"Close Note"`.

### `VIS-3` (Major) — Fix Vertical Layout Stretch Gaps (`ExtractView`, `HideView`, `AnalyzeView`)
- **Observed Visual Bug:**
  - `ExtractView` showed a `~340px` empty vertical gap between `"Open a Keepsake Photo"` and the `"Keepsake Picture"` card.
  - Opening Quick Note in `HideView` Card 2 stretched Card 1 vertically, creating uneven voids between the preview box, filename, and `"Choose Photo..."`.
  - In `AnalyzeView`, `"Generated Stego"` sat lower than `"Original Cover"` because Card 1 included cover/payload path labels below the button row.
- **Fix:** Apply explicit `alignment: start;` on view and card inner `VerticalLayout`s so content packs cleanly from top to bottom and peer cards align symmetrically.

### `VIS-4` (Major) — Bring Primary `"Hide"` CTA Above the `1020×710` Fold
- **Observed Visual Bug:** At default launch size (`1020×710`), `HideView`'s bottom primary CTA (`"Create Secret Photo"`) sat below the viewport fold, requiring scrolling just to click the primary button.
- **Fix:** Tighten card padding (`16px → 12px`), vertical section spacing (`16px → 12px`), and cover preview box height (`112px → 84px`) so Cards 1–3, Stealth Budget Meter, Safe Sharing strip, and `"Create Secret Photo"` are all visible without scrolling at `1020×710`.

### `VIS-5` (Medium) — Explicit Window & Taskbar Icon on `AppWindow` (`@image-url`)
- **Observed Visual Bug:** While `ribbon-ui.exe` embeds `flower_ribbon.ico` via `winresource`, Slint's Win32/winit window rendered the generic default Windows executable icon in the titlebar top-left corner at runtime.
- **Fix:** Add an explicit `icon: @image-url("../assets/flower_ribbon_64.png");` (or PNG icon asset, switched to neutral monochrome or omitted cleanly if desired under Discreet Mode) on `AppWindow` in [`app.slint`](../../apps/ribbon-ui/ui/app.slint).

### `VIS-6` (Medium) — Diagonal Sash Overlap & Full Cozy Mode Copy Consistency
- **Observed Visual Bug:**
  - In `ExtractView`, the decorative diagonal top-right ribbon sash (`96×96`) clipped across `"to peek inside safely in memory."` when showing the `"Keepsake Picture"` description.
  - `StealthBudgetMeter` ([`widgets.slint`](../../apps/ribbon-ui/ui/components/widgets.slint)) and Onboarding slide 1 still showed technical threshold legends (`PNG: <0.10 / 0.10–0.25 / >0.25 bpp`, `Argon2id + XChaCha20-Poly1305`, `HILL+STC`) even when `RibbonTheme.simple-mode` was ON.
- **Fix:** Add `padding-right: 48px;` on `ExtractView` card header text (or shrink sash to `56×56`), and swap `StealthBudgetMeter` legend + Onboarding slides cleanly for friendly descriptions when `RibbonTheme.simple-mode` is ON (`!discreet-mode`).

### `VIS-7` (Low — Alpha 2.4 E2E Audit Polish) — Immediate Hide Budget Refresh on `Discreet Viewer Mode` Toggle
- **Fix:** Attach `toggled => { root.settings-changed(); }` on the `Discreet Viewer Mode` `Switch` in [`settings.slint`](../../apps/ribbon-ui/ui/views/settings.slint) so any loaded cover/queue in `HideView` refreshes budget labels immediately without stale Cozy strings.

### `VIS-8` (Verification Gate) — Automated Live `PrintWindow` Multi-Theme Visual Gate
- Require live `EnumWindows` + `PrintWindow` captures across `Sakura Blossom (Light)`, `Midnight Petal (Dark)`, and `Discreet Viewer Mode` at both `1020×710` and `840×600`, inspecting rendered controls, inputs, swatches, and unlocked vault states visually before Alpha 3 sign-off.

---

## 3. Workstream A — Zero-Collision Dual-Ribbon Architecture (`Opt-In, PNG-First`)

### 3.1 Shared Region 1 & Zero-Extra-Argon2id Key Schedule
- **Zero Extra Bootstrap Overhead:** Both vaults reuse the existing `40`-byte Region 1 (`salt[16] || manifest_nonce_A[24]`) at fixed `K_boot` coordinates, keeping `100%` wire compatibility with Alpha 1 & Alpha 2 images.
- **Single-KDF Unlock Path:**
  1. Derive `RootKey = Argon2id(password, salt)` **once** (~200–400 ms).
  2. Derive `(K_scatter, K_manifest)` via the standard BLAKE3 contexts and attempt AEAD open of outer `Manifest A`.
  3. **Fallback on AEAD failure (`< 2 ms`, zero second Argon2id run):** Derive domain-separated hidden keys from the same `RootKey` + Region 1 metadata:
     - `K_scatter_hidden = BLAKE3("flower-ribbon v3 hidden-scatter-key", RootKey)`
     - `K_manifest_hidden = BLAKE3("flower-ribbon v3 hidden-manifest-key", RootKey)`
     - `manifest_nonce_B = BLAKE3("flower-ribbon v3 hidden-manifest-nonce", salt || manifest_nonce_A)[0..24]`
  4. Probe `Manifest B` via XChaCha20-Poly1305; if valid, decrypt Region 3 Vault B. Otherwise return the uniform authentication error.

### 3.2 Non-Interfering Embedding Layout (`Used_A` as Wet Coordinates)
1. **Embed Vault A (Outer Decoy) First:**
   - Place Region 1 (`boot_coords`), `Manifest A`, and `Payload A` (`±1 LSB` over `K_scatter`) cleanly.
   - Record the exact modified/occupied channel index set `Used_A` (`320 + 2,176 + 8 * len(Cipher_A)` bits).
2. **Embed Vault B (Inner Hidden) via Wet-Paper STC:**
   - Shuffle remaining non-boot coordinates with `K_scatter_hidden`.
   - Assign **wet cost `f32::INFINITY`** to every coordinate belonging to `Used_A` (making it impossible for Vault B's Viterbi STC solver to flip any bit of `Manifest A` or `Payload A`).
   - **Region 2B (`Manifest B`, `2,176` message bits):** Embed across a fixed deterministic prefix slice of `K_scatter_hidden` (e.g., first `32,768` shuffled coordinates, with any `Used_A` collisions marked wet) using `stc_embed_h7_f32`.
   - **Region 3B (`Payload B`):** Embed across the remaining `K_scatter_hidden` pool using **HILL distortion costs + Wet-Paper STC (`h=7` or `h=10`)**, marking `Used_A` and `Region 2B`'s prefix slice as wet `∞`.
3. **Why Decoding Is Blind & Order-Independent:**
   - Extracting with `Password A` reads `Used_A` directly (`±1 LSB`) — zero knowledge of Vault B needed.
   - Extracting with `Password B` derives `K_scatter_hidden` directly, extracts `Manifest B` in `O(n)` (`m = H · stego_bits`) from the fixed `32,768`-slot prefix slice without knowing `Used_A`, and extracts `Payload B` from the tail slice — zero knowledge of Vault A needed.

### 3.3 Baseline JPEG Feasibility Note
- Baseline JPEG (`|AC| >= 2` dry slots) has ~5–15× tighter dry capacity than spatial PNG, so dual vaults frequently breach `> 0.15 bpnzAC` Red limits. Alpha 3 targets **PNG-first** for Dual-Ribbon and will only enable JPEG Dual-Ribbon if an empirical dry-AC safety margin passes benchmark validation.

---

## 4. Workstream B — Optional Capacity Recovery (`PNG v4` Ternary `±1` STC)

- Promote Phase 6's benchmarked double-layered ternary `±1` STC (`stc_embed_ternary_pm1_h7` / `stc_extract_ternary_pm1_h7`, reserving `embedding_mode = 0x04` inside the encrypted Manifest) into an optional high-density spatial mode:
  - Phase 6 release benchmarks measured `~50%` fewer modified channels (`0.153% → 0.075%` on `sample-2.png`, `76.30 dB → 79.39 dB` PSNR) with strict `±1` max pixel delta.
  - Recovers distortion headroom specifically when packing dual vaults into mid-sized PNGs.

---

## 5. Workstream C — CLI & GUI Opt-In Dual-Vault UX & Guardrails

- **Default Behavior Unchanged:** Normal `ribbon-cli hide` and the GUI `Hide` tab remain **standard single-vault by default**; users never have to create or manage a decoy vault unless they explicitly opt in.
- **Headless CLI (`apps/ribbon-cli`):**
  - Add an opt-in `hide-dual` subcommand accepting `--decoy-payload <FILE>...`, `--hidden-payload <FILE>...`, and separate non-echo / `--decoy-password-*` + `--hidden-password-*` acquisition (rejecting identical decoy & hidden passphrases).
  - Keep `hide`, `ls`, and `extract` **completely uniform** — `extract` and `ls` accept one passphrase and transparently open whichever vault matches without requiring dual-vault flags or exposing hints.
- **Native Slint GUI (`apps/ribbon-ui`):**
  - Add an off-by-default **Optional: Enable Decoy Vault (Dual-Vault Pack)** switch in the `Hide` tab (collapsed cleanly in Cozy Mode unless enabled in Preferences/Pro). When OFF (default), only one passphrase and one file queue appear; when toggled ON, the UI reveals separate `Decoy Files` and `Hidden Files` queues, two passphrase fields, and a stacked **Combined Stealth Budget Meter** (`Decoy bpp + Hidden bpp = Total bpp`, enforcing capacity headroom checks for Vault B's wet-paper prefix).
  - Keep the **Open / Vault File Manager** view completely unchanged and uniform (`Password A` opens Vault A, `Password B` opens Vault B, clean/wrong attempts fail identically).
  - Display a non-dismissible reminder during dual-pack that re-packing *either* vault later requires the original clean cover + both file sets.

---

## 6. Workstream D — Backlog Release, Deferred UX (`UX-2`, `UX-8`) & Toolchain Candidates

- **Smart In-Window OS Drag-and-Drop + Quick Role Pill (`UX-2`):** Live `winit` file drop anywhere inside the running GUI window (showing an inline `"Use as Cover"` vs. `"Add to Vault"` chip when dropping a PNG/JPEG on the Hide tab).
- **Offline Cozy Word-Ribbon Passphrase Generator (`UX-8`):** Diceware-style offline `1,024`-word botanical/stationery generator (`40–50` bits via OS `getrandom`, zero network calls) — especially practical for generating memorable distinct Outer Decoy and Inner Hidden passphrases.
- **CI Portable Packaging Workflow:** Optional `.github/workflows/release-portable.yml` triggered on `v*` tags to build Windows `x86_64` portable `.zip` + `SHA256SUMS.txt` artifacts cleanly.
- **Optional LLVM/`clang-cl` AES-NI Cascade Benchmark:** Compare CI-built native AES-NI `aegis` (`0.9.x`) vs. local `pure-rust` fallback latency if `experimental-cascade` moves toward default hardware acceleration.

---

## 7. Candidate Target File Map (Alpha 3)

- `ADDED` / `MODIFIED`: `apps/ribbon-ui/assets/flower_ribbon_64.png`, `apps/ribbon-ui/ui/{app,theme}.slint`, `ui/components/widgets.slint`, `ui/views/{hide,extract,analyze,settings,onboarding,about}.slint` — `VIS-1`–`VIS-7` (`Palette.color-scheme` sync, `ScrollView` `viewport-width` constraint, `alignment: start`, above-fold Hide CTA, live titlebar PNG icon, sash margin & Cozy Mode `StealthBudgetMeter` + Onboarding parity, and Discreet Mode switch budget refresh).
- `CREATED`: `crates/ribbon-core/src/format/dual.rs` — Domain-separated hidden key tree (`v3 hidden-*` contexts), wet-mask `Used_A` construction, and dual-pack / dual-extract orchestration.
- `MODIFIED`: `crates/ribbon-core/src/crypto/kdf.rs` — Export hidden BLAKE3 context constants (`CTX_HIDDEN_*`).
- `MODIFIED`: `crates/ribbon-core/src/format/mod.rs`, `crates/ribbon-core/src/pipeline.rs` — Reserve `EmbeddingMode::PngV4TernaryStc = 0x04` and integrate `hide_dual_png_*` + blind fallback unlock in `extract_png_from_memory`.
- `MODIFIED`: `apps/ribbon-cli/src/commands.rs`, `apps/ribbon-ui/src/{main,state,worker}.rs` — `hide-dual` CLI subcommand, opt-in Dual-Vault Pack tab state, stacked Stealth Budget Meter, `UX-2` in-window drop, and `UX-8` passphrase generator.
- `CREATED`: `tests/dual_vault.rs` — Cross-unlock verification (`Password A` → decoy only, `Password B` → hidden only, zero mutual corruption across `PNG v1/v2/v3/v4`), equal-passphrase rejection, and uniform failure timing parity checks.
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`, `docs/plans/README.md`.

---

## 8. Open Design Questions & Visual Verification Gate

1. Exact fixed prefix slice size for `Manifest B` under wet `Used_A` collisions (e.g., `16,384` vs `32,768` bits when Vault A already uses `> 40%` of eligible channels).
2. Whether `Password A == Password B` should be rejected unconditionally (recommended: yes, always fail cleanly on encode if identical).
3. Whether `hide-dual` should randomize decoy vs. hidden payload sizes via optional padding to defeat known-size traffic guessing on fixed covers.
4. **Live Visual Gate (`VIS-8`):** Alpha 3 may not be marked complete until `PrintWindow` screenshot captures verify crisp dark-on-light widget contrast, zero `ScrollView` clipping at `840×600`, clean `Hide` CTA visibility at `1020×710`, and full layout checks across Light themes, `Midnight Petal (Dark)`, and `Discreet Viewer Mode`.
