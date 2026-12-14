# Phase 6 — Experimental Backlog (Post-v1.0)

- **Plan Version:** `v1`
- **Phase:** `6 — Experimental Backlog`
- **Milestone:** `Experimental / Backlog`
- **Status:** `Completed` (`aegis pure-rust` MSVC build finding & `ascon-aead 0.6.1` fix recorded)
- **Prerequisites:** Phase 5 (PNG v2 + Baseline JPEG stable)
- **References:** [`PROJECT-SPECS.md`](../../PROJECT-SPECS.md) (Sections 2, 4.B, 6, 7.A, 12), [`docs/RESEARCH.md`](../RESEARCH.md) (Sections 1, 3)

---

## 1. Goal & Scope

Implement strictly opt-in, feature-gated experimental enhancements without altering or destabilizing the audited v1.0/v1.1 core.

- **In Scope:**
  - **PNG v3 (`embedding_mode = 0x03`):** Upgrade STC constraint height to $h = 10$ (and evaluate ternary ±1 STC) over the HILL cost map, with memory/latency profiling (~122 MB trellis table at $n = 10^6$).
  - **Experimental Randomized Cascade (`feature = "experimental-cascade"`):** Enable `aegis` `0.9.8` (`Aegis256`, optional `pure-rust` fallback) implementing `cipher_suite_id = 0x02` (Inner XChaCha20-Poly1305 → Outer AEGIS-256) and `0x03` (Inner AEGIS-256 → Outer XChaCha20-Poly1305), wired to CLI `--experimental-cascade` and GUI Settings opt-in toggle.
  - **Quarantined Research AEAD (`feature = "research-ascon"`):** Isolated `ascon-aead128` `0.1.1` trait harness for benchmark comparison only (off by default, never enabled in release binaries).
  - **Deferred Research Benchmarks:** Evaluate Meta OpenZL on structured payloads (JSON/CSV/logs) vs. Zstd `0.14.5`, and prototype Dual-Ribbon multi-layer carrier ideas in isolated `docs/` / benchmark harnesses.
- **Out of Scope:**
  - Making `ascon-aead128` or experimental features active by default in production releases.

---

## 2. Target File Map

- `MODIFIED`: `Cargo.toml`, `crates/ribbon-core/Cargo.toml`, `apps/ribbon-cli/Cargo.toml`, `apps/ribbon-ui/Cargo.toml`
- `MODIFIED`: `crates/ribbon-core/src/crypto/aead.rs` (feature-gated `aegis` & quarantined `ascon` suites)
- `MODIFIED`: `crates/ribbon-core/src/carrier/stc.rs`, `crates/ribbon-core/src/carrier/png.rs` ($h = 10$ / ternary STC)
- `MODIFIED`: `apps/ribbon-cli/src/commands.rs`, `apps/ribbon-ui/ui/views/settings.slint`
- `CREATED`: `tests/experimental_cascade.rs`, `docs/benchmarks-phase6.md`
- `MODIFIED`: `CODEMAP.md`, `README.md`, `LOG.md`

---

## 3. Step-by-Step Implementation Checklist

- [x] **PNG v3 (`embedding_mode = 0x03`)**
  - [x] Extend `carrier/stc.rs` to support constraint height $h = 10$ (and benchmark ternary ±1 layering over HILL).
  - [x] Profile peak RSS and encode latency against PNG v1 and PNG v2 in `ribbon-eval`.
- [x] **Randomized Cascade AEAD (`feature = "experimental-cascade"`)**
  - [x] Integrate `aegis` `0.9.8` (`Aegis256` with 32-byte nonces from `payload_nonce_outer` / `payload_nonce_inner` and `K_payload_outer` / `K_payload_inner`).
  - [x] Implement random selection between `0x02` (XChaCha20 → AEGIS-256) and `0x03` (AEGIS-256 → XChaCha20) via `getrandom` when `--experimental-cascade` / Settings toggle is enabled.
  - [x] Verify default build (`--no-default-features` / standard features) compiles without pulling `aegis` if disabled, and use `pure-rust` on Windows MSVC (`clang-cl.exe` absent).
- [x] **Quarantined `ascon-aead128` Harness (`feature = "research-ascon"`)**
  - [x] Gate strictly behind `research-ascon` feature (`ascon-aead` `0.6.1` replacement for broken `ascon-aead128` `0.1.1`) with explicit doc notice noting it is unaudited.
- [x] **OpenZL & Dual-Ribbon Research**
  - [x] Document empirical compression ratio/FFI maintenance findings in `docs/benchmarks-phase6.md` before any production dependency decision.

---

## 4. Verification & Test Plan

- [x] `cargo test --workspace` (default features) — passes with v1.0/v1.1 surface unaffected.
- [x] `cargo test --workspace --features experimental-cascade` — tests `0x02` and `0x03` cascade round-trips, cross-mode detection-resistance (manifest remains uniform 272 bytes), and tamper rejection.
- [x] `cargo test -p ribbon-core --all-features` — verifies quarantined `research-ascon` harness compiles and passes isolated vector checks.

---

## 5. Documentation Maintenance Gate

- [x] Update `CODEMAP.md`, `README.md` (clearly marking experimental flags), and `LOG.md` with Phase 6 benchmark results.

---

## 6. Exit Criteria

- Experimental cascade (`0x02`/`0x03`), PNG v3 ($h=10$), and quarantined research features compile cleanly behind explicit feature flags without affecting default v1.0/v1.1 stability.
