# Flower Ribbon — System Architecture

> **Status:** Phase 0 Baseline (`format_version = 1`)  
> **Primary References:** [`PROJECT-SPECS.md`](../PROJECT-SPECS.md), [`docs/RESEARCH.md`](./RESEARCH.md)

---

## 1. Four-Member Workspace Boundaries

Flower Ribbon separates core cryptography and steganography from evaluation, CLI, and native GUI code:

| Crate / App | Role | Allowed Internal Dependencies | Strict Boundary Rule |
| --- | --- | --- | --- |
| `crates/ribbon-core` | KDF, AEAD, Zstd codec, binary manifest, filename sanitizer, PNG/JPEG carriers, STC solver | None | **Zero UI or CLI dependencies** (`slint`, `winit`, `clap`, etc. forbidden). |
| `crates/ribbon-eval` | PSNR, SSIM, Chi-Square PoV, RS Steganalysis, size deltas, timings | `ribbon-core` | Read-only metrics & statistical benchmarking; never alters carrier rules. |
| `apps/ribbon-cli` | Headless CLI (`hide`, `extract`, `eval`, `inspect`) | `ribbon-core`, `ribbon-eval` | Thin argument parsing, secure password input, and JSON/text formatting. |
| `apps/ribbon-ui` | Native Windows `x86_64` Slint `1.19` desktop UI (`renderer-femtovg`) | `ribbon-core`, `ribbon-eval` | All heavy work runs off the UI thread via `slint::invoke_from_event_loop`. |

---

## 2. End-to-End Pipeline Data Flow

```mermaid
flowchart LR
    Cover["Cover Image (PNG / Baseline JPEG)"] --> Validate["1. Validate Format & Capacity"]
    Payload["Secret Payload File"] --> Compress["2. Zstd Compress & Compare Size"]
    Password["User Password + OS CSPRNG"] --> KeyTree["3. Argon2id + BLAKE3 Key Tree"]
    Compress --> Pack["4. Pack 256B Manifest + AEAD Encrypt"]
    KeyTree --> Pack
    Validate --> Scatter["5. K_boot (40B) + K_scatter (Manifest + Payload)"]
    Pack --> Scatter
    Scatter --> Finalize["6. Optimize / Serialize, Re-Parse, Atomic Write, Zeroize"]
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

---

## 3. Three-Region Bitstream Contract

| Region | Size | Coordinate Order | Encryption & Integrity |
| --- | --- | --- | --- |
| **Region 1: Bootstrap Block** | `40` bytes (`salt[16] \|\| manifest_nonce[24]`) | Modification-invariant `ChaCha20(K_boot)` geometry permutation | Unencrypted uniform CSPRNG noise; authenticated via Manifest AAD (`salt \|\| carrier_type_id`). |
| **Region 2: Encrypted Manifest** | `272` bytes (`256`B plaintext + `16`B tag) | First `2,176` bits of `ChaCha20(K_scatter)` over remaining coordinates | XChaCha20-Poly1305 (`K_manifest`), stage-invariant per `carrier_type_id`. |
| **Region 3: Encrypted Payload** | `payload_cipher_len` bytes | Remainder of `ChaCha20(K_scatter)` stream, dispatched by `embedding_mode` | `CipherSuite` (`0x01` XChaCha20-Poly1305 default; `0x02`/`0x03` Phase 6 cascade) bound to `manifest_aead_tag \|\| format_version_le`. |

---

## 4. Planned Core Trait & Module Boundaries

- **`CipherSuite` (`crypto/aead.rs`):** Abstracts AEAD sealing/opening across `0x01` (`XChaCha20Poly1305`) and Phase 6 feature-gated cascades (`0x02`, `0x03`), binding AAD uniformly.
- **`Codec` (`codec/mod.rs`):** Enforces exact-size Zstd comparison (`compressed.len() < raw.len()`) and hard `payload_raw_len` + `max_decompressed_bytes` caps.
- **`Carrier` (`carrier/mod.rs`):** Decouples `carrier/png` (`png` + `oxipng`) and `carrier/jpeg` (`dct-io`) behind explicit format validation, capacity/stealth-budget inspection, and shared `carrier/stc.rs` optimization.
