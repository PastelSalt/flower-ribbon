# Phase 1 — Core Engine (`ribbon-core`: `crypto`, `codec`, `format`, `error`)

- **Plan Version:** `v1`
- **Phase:** `1 — Core Engine`
- **Milestone:** `v1.0 Core`
- **Status:** `Completed` (`2026-12-14`)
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
  - `aegis` (`0x02`/`0x03`) and `ascon-aead128` implementations (Phase 6 — enum variants/trait hooks prepared so Phase 6 plugs in without format breakage).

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
- `MODIFIED`: `crates/ribbon-core/src/lib.rs`, `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [x] **Typed Error Hierarchy (`error.rs`)**
  - [x] Define `RibbonError` separating carrier validation errors, capacity/budget errors, decompression bomb errors, I/O errors, and a single uniform `AuthenticationFailed` variant for all password/AEAD/padding failures (zero oracle leakage).
- [x] **Memory Hygiene (`crypto/mem.rs`)**
  - [x] Wrap keys, passwords, and plaintext manifest bytes in `zeroize::Zeroizing<T>` / `secrecy` types with explicit `Drop` wipes.
  - [x] Implement `LockedKey<const N: usize>` using `windows_sys::Win32::System::Memory::{VirtualLock, VirtualUnlock}` on Windows `x86_64` for small fixed key structs only (treat lock failure as non-fatal best-effort).
- [x] **Key Schedule & CSPRNG (`crypto/kdf.rs`)**
  - [x] Draw 16-byte `salt`, 24-byte `manifest_nonce`, and 32-byte `MasterKey` via `getrandom` `0.4.4`.
  - [x] Implement Argon2id (`m = 131072 KiB`, `t = 3`, `p = 4`) deriving 256-bit `RootKey`; keep fast test parameters strictly under `#[cfg(test)]`.
  - [x] Implement all 5 BLAKE3 `derive_key` helpers (`bootstrap-order`, `scatter-key`, `manifest-key`, `payload-outer-key`, `payload-inner-key`).
- [x] **Deterministic Scattering (`crypto/scatter.rs`)**
  - [x] Implement custom Durstenfeld Fisher-Yates partial/full/incremental permutation backed by `chacha20::ChaCha20` (`0.10.2`, 32-byte key, 12-byte zero nonce, 32-bit LE counter) with unbiased `u64` rejection sampling.
- [x] **AEAD & `CipherSuite` (`crypto/aead.rs`)**
  - [x] Implement `CipherSuite` trait and standard `XChaCha20Poly1305` (`0x01`) for both Manifest and Payload.
  - [x] Implement Manifest AAD (`salt[0..16] || carrier_type_id`) and Payload AAD (`manifest_aead_tag[0..16] || format_version_le[0..2]`).
- [x] **Compression Layer (`codec/mod.rs`)**
  - [x] Implement Zstandard (`zstd` `0.14.5`, configurable level default `9`, max `19`) keeping compressed output **only** when `compressed.len() < raw.len()`; otherwise emit `CompressionId::Raw` (`0x00`).
  - [x] Enforce `payload_raw_len <= max_decompressed_bytes` (default `256 MiB`) prior to decompression, and wrap Zstd decode in a hard byte-limit reader aborting if decompressed output exceeds `payload_raw_len`.
- [x] **Binary Format & Sanitization (`format/mod.rs`, `format/sanitize.rs`)**
  - [x] Implement `BootstrapBlock` (40 bytes), `CarrierTypeId` (`0x01` PNG, `0x02` JPEG), `EmbeddingMode` (`0x01`, `0x02`, `0x03`, `0x11`).
  - [x] Implement exact 256-byte LE `Manifest` serializer/deserializer (`embedding_mode` at `245`, `reserved` at `246..256`).
  - [x] Validate zero-padding on unused `payload_nonce_outer[24..32]` (for `0x01`), `payload_nonce_inner` (for `0x01`), `filename_utf8[filename_len..128]`, and `reserved[0..10]` on decode; reject `filename_len > 128` or invalid UTF-8 as `AuthenticationFailed`.
  - [x] Implement `sanitize_filename` stripping directory separators, control chars (`0x00..=0x1F`), NTFS forbidden chars (`< > : " / \ | ? *`), trailing dots/spaces, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`, with or without extensions), falling back to `"extracted_payload.bin"`.

---

## 4. Verification & Test Plan

- [x] `cargo test -p ribbon-core` — `15 passed; 0 failed`:
  - [x] Argon2id + BLAKE3 key tree test (including real `128 MiB` parameter smoke test + fast test-only vector tests).
  - [x] Deterministic `ChaCha20` Fisher-Yates test verifying incremental/prefix/full equivalence and bounds safety.
  - [x] Manifest serialization test asserting exact `256`-byte plaintext size, `272`-byte encrypted length, little-endian field offsets, and rejection of non-zero reserved/padding bytes.
  - [x] AEAD round-trip + AAD tamper tests returning `AuthenticationFailed`.
  - [x] Zstd exact-size rule test + declared/streamed bomb tests.
  - [x] Filename sanitizer matrix including `../../evil.exe`, `C:\Windows\cmd.exe`, `C:drive_rel.exe`, `NUL`, `con.txt`, `LPT9.log`, `secret.txt:hidden_ads`, `trail. . `, `\x00bad\x1Fname\x7F.bin`, and `艦上LOYALTY.txt`.
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — zero warnings (`3.88s`).
- [x] `cargo test --workspace` — `18 passed; 0 failed`.

---

## 5. Documentation Maintenance Gate

- [x] Update `CODEMAP.md` with `ribbon-core` submodules (`crypto`, `codec`, `format`, `error.rs`).
- [x] Update `README.md` status to Phase 1 complete.
- [x] Append Phase 1 entry to `LOG.md` with `cargo test -p ribbon-core` results.

---

## 6. Exit Criteria

- All unit tests for `kdf`, `scatter`, `aead`, `mem`, `codec`, `format`, and `sanitize` pass under `cargo test -p ribbon-core`.
- Zero UI dependencies in `ribbon-core`.
- Ready to implement the PNG v1 carrier and quantitative evaluator in **Phase 2**.
