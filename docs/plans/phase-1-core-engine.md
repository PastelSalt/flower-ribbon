# Phase 1 — Core Engine (`ribbon-core`: `crypto`, `codec`, `format`, `error`)

- **Plan Version:** `v1`
- **Phase:** `1 — Core Engine`
- **Milestone:** `v1.0 Core`
- **Status:** `Pending`
- **Prerequisites:** Phase 0 (`cargo check --workspace` passing)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 4, 5, 6, 10), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 2, 5)

---

## 1. Goal & Scope

Implement the UI-independent cryptographic, compression, memory-hygiene, and binary manifest serialization engine inside `crates/ribbon-core` with full unit test coverage.

- **In Scope:**
  - `error.rs`: Typed, non-leaking `RibbonError` enum (uniform `AuthenticationFailed` on wrong password, AEAD tag mismatch, or malformed manifest padding).
  - `crypto/`: Argon2id KDF, 5-context BLAKE3 `derive_key` tree, deterministic `ChaCha20` (`0.10.2`) Fisher-Yates coordinate shuffling, `CipherSuite` trait + `XChaCha20Poly1305` (`0x01`), `Zeroizing<T>` wrappers + best-effort Win32 `VirtualLock`.
  - `codec/`: Zstandard (`zstd` `0.14.5`) adaptive exact-size compression rule + decompression bomb protection.
  - `format/`: `CarrierTypeId` (`0x01` PNG, `0x02` JPEG), `EmbeddingMode` (`0x01`/`0x02`/`0x03`/`0x11`), 40-byte `BootstrapBlock`, exact 256-byte LE `Manifest` (with `embedding_mode` at offset `245`, `reserved` at `246..256`), AAD builders, and Windows-safe filename sanitization.
- **Out of Scope:**
  - PNG/JPEG carrier pixel/DCT embedding (Phase 2 & Phase 5).
  - `aegis` (`0x02`/`0x03`) and `ascon-aead128` implementations (Phase 6 — define enum variants/trait hooks cleanly so Phase 6 plugs in without format breakage).

---

## 2. Target File Map

- `CREATED`: `crates/ribbon-core/src/error.rs`
- `CREATED`: `crates/ribbon-core/src/crypto/mod.rs`
- `CREATED`: `crates/ribbon-core/src/crypto/kdf.rs`
- `CREATED`: `crates/ribbon-core/src/crypto/scatter.rs`
- `CREATED`: `crates/ribbon-core/src/crypto/aead.rs`
- `CREATED`: `crates/ribbon-core/src/crypto/mem.rs`
- `CREATED`: `crates/ribbon-core/src/codec/mod.rs`
- `CREATED`: `crates/ribbon-core/src/format/mod.rs`
- `CREATED`: `crates/ribbon-core/src/format/sanitize.rs`
- `MODIFIED`: `crates/ribbon-core/src/lib.rs`, `CODEMAP.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [ ] **Typed Error Hierarchy (`error.rs`)**
  - [ ] Define `RibbonError` separating carrier validation errors, capacity/budget errors, decompression bomb errors, I/O errors, and a single uniform `AuthenticationFailed` variant for all password/AEAD/padding failures (zero oracle leakage).
- [ ] **Memory Hygiene (`crypto/mem.rs`)**
  - [ ] Wrap keys, passwords, and plaintext manifest bytes in `zeroize::Zeroizing<T>` / `secrecy` types with explicit `Drop` wipes.
  - [ ] Implement `LockedKey<const N: usize>` using `windows_sys::Win32::System::Memory::{VirtualLock, VirtualUnlock}` on Windows `x86_64` for small fixed key structs only (treat lock failure as non-fatal best-effort).
- [ ] **Key Schedule & CSPRNG (`crypto/kdf.rs`)**
  - [ ] Draw 16-byte `salt`, 24-byte `manifest_nonce`, and 32-byte `MasterKey` via `getrandom` `0.4.4`.
  - [ ] Implement Argon2id (`m = 131072 KiB`, `t = 3`, `p = 4`) deriving 256-bit `RootKey`; keep any fast test parameters strictly under `#[cfg(test)]`.
  - [ ] Implement all 5 BLAKE3 `derive_key` helpers:
    - `"flower-ribbon v1 bootstrap-order"` → `K_boot`
    - `"flower-ribbon v1 scatter-key"` → `K_scatter`
    - `"flower-ribbon v1 manifest-key"` → `K_manifest`
    - `"flower-ribbon v1 payload-outer-key"` → `K_payload_outer`
    - `"flower-ribbon v1 payload-inner-key"` → `K_payload_inner`
- [ ] **Deterministic Scattering (`crypto/scatter.rs`)**
  - [ ] Implement custom Durstenfeld Fisher-Yates partial/full permutation backed by `chacha20::ChaCha20` (`0.10.2`, 32-byte key, 12-byte zero nonce, 32-bit LE counter) with unbiased `u64` rejection sampling.
- [ ] **AEAD & `CipherSuite` (`crypto/aead.rs`)**
  - [ ] Implement `CipherSuite` trait and standard `XChaCha20Poly1305` (`0x01`) for both Manifest and Payload.
  - [ ] Implement Manifest AAD (`salt[0..16] || carrier_type_id`) and Payload AAD (`manifest_aead_tag[0..16] || format_version_le[0..2]`).
- [ ] **Compression Layer (`codec/mod.rs`)**
  - [ ] Implement Zstandard (`zstd` `0.14.5`, configurable level default `9`, max `19`) keeping compressed output **only** when `compressed.len() < raw.len()`; otherwise emit `CompressionId::Raw` (`0x00`).
  - [ ] Enforce `payload_raw_len <= max_decompressed_bytes` (default `256 MiB`) prior to decompression, and wrap Zstd decode in a hard byte-limit reader aborting if decompressed output exceeds `payload_raw_len`.
- [ ] **Binary Format & Sanitization (`format/mod.rs`, `format/sanitize.rs`)**
  - [ ] Implement `BootstrapBlock` (40 bytes), `CarrierTypeId` (`0x01` PNG, `0x02` JPEG), `EmbeddingMode` (`0x01`, `0x02`, `0x03`, `0x11`).
  - [ ] Implement exact 256-byte LE `Manifest` serializer/deserializer (`embedding_mode` at `245`, `reserved` at `246..256`).
  - [ ] Validate zero-padding on unused `payload_nonce_outer[24..32]` (for `0x01`), `payload_nonce_inner` (for `0x01`), `filename_utf8[filename_len..128]`, and `reserved[0..10]` on decode; reject `filename_len > 128` or invalid UTF-8 as `AuthenticationFailed`.
  - [ ] Implement `sanitize_filename` stripping directory separators, control chars (`0x00..=0x1F`), NTFS forbidden chars (`< > : " / \ | ? *`), trailing dots/spaces, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`, with or without extensions), falling back to `"extracted_payload.bin"`.

---

## 4. Verification & Test Plan

- [ ] `cargo test -p ribbon-core` — all unit tests pass:
  - [ ] Argon2id + BLAKE3 key tree test (including real `128 MiB` parameter smoke test + fast test-only vector tests).
  - [ ] Deterministic `ChaCha20` Fisher-Yates golden-vector test verifying identical sequences across runs and bounds safety (`len = 0, 1, 2, 10_000`).
  - [ ] Manifest serialization test asserting exact `256`-byte plaintext size, `272`-byte encrypted length, little-endian field offsets, and rejection of non-zero reserved/padding bytes.
  - [ ] AEAD round-trip + AAD tamper tests (flipping 1 bit in `salt`, `carrier_type_id`, tag, or ciphertext fails with `AuthenticationFailed`).
  - [ ] Zstd exact-size rule test (incompressible random bytes store `RAW`; compressible text stores `Zstd`) + bomb test (oversized `payload_raw_len` and high-ratio crafted stream abort before allocating full output).
  - [ ] Filename sanitizer matrix (`../../evil.exe`, `C:\Windows\cmd.exe`, `NUL`, `con.txt`, `foo:ads`, `trail. `, `\x00bad`, empty string).
- [ ] `cargo clippy -p ribbon-core --all-targets` — zero warnings.

---

## 5. Documentation Maintenance Gate

- [ ] Update `CODEMAP.md` with `ribbon-core` submodules (`crypto`, `codec`, `format`, `error.rs`).
- [ ] Append Phase 1 entry to `LOG.md` with `cargo test -p ribbon-core` results.

---

## 6. Exit Criteria

- All unit tests for `kdf`, `scatter`, `aead`, `mem`, `codec`, `format`, and `sanitize` pass under `cargo test -p ribbon-core`.
- Zero UI dependencies in `ribbon-core`.
- Ready to implement the PNG v1 carrier and quantitative evaluator in **Phase 2**.
