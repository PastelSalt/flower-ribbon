# Flower Ribbon — System Architecture

> **Status:** `v1.2.0` Architecture (`FORMAT_VERSION = 1`, `RibbonVault` v1; desktop app is Tauri 2 since v1.2)  
> **Primary References:** [`PROJECT-SPECS.md`](../PROJECT-SPECS.md), [`docs/RESEARCH.md`](./RESEARCH.md)

---

## 1. Four-Member Workspace Boundaries

Flower Ribbon separates core cryptography and steganography from evaluation, CLI, and native GUI code:

| Crate / App | Role | Allowed Internal Dependencies | Strict Boundary Rule |
| --- | --- | --- | --- |
| `crates/ribbon-core` | KDF, AEAD, Zstd codec, binary manifest, `RibbonVault`, opt-in `Dual-Ribbon`, filename sanitizer, PNG (`v1`–`v4` + `AppendedTail`) / Baseline JPEG carriers, STC solver | None | **Zero UI or CLI dependencies** (`slint`, `winit`, `clap`, etc. forbidden). |
| `crates/ribbon-eval` | PSNR, SSIM, Chi-Square PoV, RS Steganalysis, JPEG `APP`/`bpnzAC` checks, size deltas, timings, RSS | `ribbon-core` | Read-only metrics & statistical benchmarking; never alters carrier rules. |
| `apps/ribbon-cli` | Headless CLI (`inspect`, `hide`, `hide-dual`, `ls`, `extract`, `eval`) | `ribbon-core`, `ribbon-eval` | Thin argument parsing, secure password input, `--allow-overflow`, and JSON/text formatting. |
| `apps/ribbon-app` | Portable Windows `x86_64` Tauri 2 desktop app (WebView2, plain HTML/CSS/JS in `ui/`) | `ribbon-core`, `ribbon-eval`, `ribbon-gui-core` | Replaced the Slint `apps/ribbon-ui` in v1.2. Heavy work runs on background threads behind Tauri commands. |
| `crates/ribbon-gui-core` | Front-end-neutral helpers and the settings file | `ribbon-core` | Moved out of the retired Slint app. |

---

## 2. End-to-End Pipeline Data Flow

```mermaid
flowchart LR
    Cover["Cover Image (8-bit PNG / Baseline JPEG)"] --> Validate["1. Validate Format, Trim Prefix & Inspect Capacity"]
    Payload["Single File or RibbonVault Bundle"] --> Compress["2. Probe >2 MiB & Adaptive Zstd Compare"]
    Password["Passphrase + OS CSPRNG"] --> KeyTree["3. Argon2id + BLAKE3 Key Tree"]
    Compress --> Pack["4. Pack 256B Manifest + AEAD Encrypt"]
    KeyTree --> Pack
    Validate --> Scatter["5. K_boot (40B) + K_scatter (Manifest + Payload / AppendedTail)"]
    Pack --> Scatter
    Scatter --> Finalize["6. Optimize / Verify Round-Trip, Atomic Write, Zeroize"]
```

### Key Hierarchy & Subkey Isolation
1. **Entropy (`getrandom` `0.4.4`):** Fresh 16-byte `salt`, 24-byte `manifest_nonce`, and 32-byte per-file `MasterKey` per encode.
2. **Password Hardening (`argon2` `0.6.0`):** Argon2id (`m = 131072 KiB`, `t = 3`, `p = 4`) → 256-bit `RootKey`.
3. **Domain-Separated BLAKE3 (`blake3` `1.8.9` `derive_key`):**
   - `"flower-ribbon v1 bootstrap-order"` (from `carrier_type_id || dims`) → `K_boot`
   - `"flower-ribbon v1 scatter-key"` (from `RootKey`) → `K_scatter`
   - `"flower-ribbon v1 manifest-key"` (from `RootKey`) → `K_manifest`
   - `"flower-ribbon v1 payload-outer-key"` (from `MasterKey`) → `K_payload_outer`
   - `"flower-ribbon v1 payload-inner-key"` (from `MasterKey`) → `K_payload_inner`
   - Opt-in **Dual-Ribbon** derives domain-separated `HiddenKeys` from `RootKey` using BLAKE3 so Decoy Vault A and Hidden Vault B are cryptographically isolated with zero extra Argon2id cost.

---

## 3. Three-Region Bitstream Contract

| Region | Size | Coordinate Order / Placement | Encryption & Integrity |
| --- | --- | --- | --- |
| **Region 1: Bootstrap Block** | `40` bytes (`salt[16] \|\| manifest_nonce[24]`) | Modification-invariant `ChaCha20(K_boot)` geometry permutation (`u32` pool) | Unencrypted uniform CSPRNG noise; authenticated via Manifest AAD (`salt \|\| carrier_type_id`). |
| **Region 2: Encrypted Manifest** | `272` bytes (`256`B plaintext + `16`B tag) | First `2,176` bits of `ChaCha20(K_scatter)` over remaining coordinates | XChaCha20-Poly1305 (`K_manifest`), encoding `embedding_mode` (`0x01`–`0x04`, `0x11`, `0x20`) & `payload_kind` (`0x00` single, `0x01` `RibbonVault`). |
| **Region 3: Encrypted Payload** | `payload_cipher_len` bytes | Remainder of `ChaCha20(K_scatter)` stream (`PNG v1–v4`, `JPEG UERD+STC`), or after `IEND`/`EOI` when `AppendedTail` (`0x20`) is active | `CipherSuite` (`0x01` XChaCha20-Poly1305 default; opt-in `0x02`/`0x03` cascade) bound to `manifest_aead_tag \|\| format_version_le`. |

---

## 4. Core Module Boundaries

- **`CipherSuite` (`crypto/aead.rs`):** Abstracts AEAD sealing/opening across `0x01` (`XChaCha20Poly1305`) and feature-gated cascades (`0x02`, `0x03`), binding AAD uniformly.
- **`Codec` (`codec/mod.rs`):** Probes 64 KiB midpoint slices on >2 MiB inputs (`is_sample_incompressible`), stores Zstd only when strictly smaller than raw input, and enforces hard `payload_raw_len` + `max_decompressed_bytes` caps.
- **`Carrier` (`carrier/{png,jpeg,hill,stc}.rs`):** Decouples strict PNG (`png` + `oxipng`, `IEND` boundary framing) and Baseline JPEG (`dct-io`, UERD + wet-paper STC, `EOI` boundary framing) behind shared `CapacityInfo`, stealth-budget thresholds, and `stc.rs` (`h = 7`, `h = 10`, ternary `±1`).
