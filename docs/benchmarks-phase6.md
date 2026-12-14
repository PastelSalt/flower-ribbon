# Phase 6 Experimental Benchmarks & Research Notes

> **Date:** 2026-12-14  
> **Profile:** `--release` (`lto = "fat"`, `codegen-units = 1`, Windows `x86_64` MSVC)  
> **Payload Fixture:** `samples/payload/艦上LOYALTY.txt` (`1,827` B raw → `923` B Zstd-9) + synthetic structured JSON/CSV/NDJSON (`500` rows)

---

## 1. PNG Embedding Comparison (`v1` vs `v2` vs `v3` vs `Ternary ±1 STC`)

Evaluated end-to-end (`Argon2id` + `Zstd-9` + `AEAD` + `oxipng -p2`) for `v1_lsb`, `v2_h7`, and `v3_h10` via `ribbon_eval::report::evaluate_png_roundtrip`.  
`ternary_h7` measures the core `HILL` + double-layered ternary `±1` STC (`stc_embed_ternary_pm1_h7` / `stc_extract_ternary_pm1_h7`) on the compressed payload buffer over the shuffled remaining pixels (without Argon2id/`oxipng`).

| Sample (`W×H`) | Stage / Mode | PSNR (dB) | SSIM | Modified Channels | RS Rate ($\hat{p}$) | Encode (ms) | Decode (ms) | Peak RSS (bytes) |
| --- | --- | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| `sample-1.png` (`466×659`) | `v1_lsb` (`ChaCha20 ±1 LSB`) | `70.76` | `0.999976` | `5,034 / 921,282` (`0.546%`) | `0.0043` | `885.7` | `469.5` | `152,981,504` |
| `sample-1.png` (`466×659`) | `v2_h7` (`HILL + STC h=7`) | `73.06` | `0.999994` | `2,962 / 921,282` (`0.322%`) | `0.0046` | `1,740.1` | `567.5` | `152,981,504` |
| `sample-1.png` (`466×659`) | `v3_h10` (`HILL + STC h=10`) | `73.16` | `0.999993` | `2,895 / 921,282` (`0.314%`) | `0.0038` | `4,481.9` | `586.6` | `158,859,264` |
| `sample-1.png` (`466×659`) | `ternary_h7` (core `HILL + ±1 STC`) | `75.87` | `0.999999` | `1,551 / 921,282` (`0.168%`) | `0.0042` | `1,474.3` | `16.8` | `N/A` |
| `sample-2.png` (`736×736`) | `v1_lsb` (`ChaCha20 ±1 LSB`) | `73.22` | `0.999984` | `5,034 / 1,625,088` (`0.310%`) | `0.0045` | `1,191.3` | `508.0` | `160,972,800` |
| `sample-2.png` (`736×736`) | `v2_h7` (`HILL + STC h=7`) | `76.30` | `0.999995` | `2,479 / 1,625,088` (`0.153%`) | `0.0045` | `3,499.9` | `823.6` | `160,972,800` |
| `sample-2.png` (`736×736`) | `v3_h10` (`HILL + STC h=10`) | `76.37` | `0.999995` | `2,440 / 1,625,088` (`0.150%`) | `0.0044` | `10,810.7` | `742.9` | `274,640,896` |
| `sample-2.png` (`736×736`) | `ternary_h7` (core `HILL + ±1 STC`) | `79.39` | `1.000000` | `1,215 / 1,625,088` (`0.075%`) | `0.0045` | `2,577.1` | `33.0` | `N/A` |
| `sample-3.png` (`736×736`) | `v1_lsb` (`ChaCha20 ±1 LSB`) | `73.18` | `0.999986` | `5,086 / 1,625,088` (`0.313%`) | `0.1315` | `1,127.9` | `461.7` | `274,640,896` |
| `sample-3.png` (`736×736`) | `v2_h7` (`HILL + STC h=7`) | `75.84` | `0.999996` | `2,757 / 1,625,088` (`0.170%`) | `0.1333` | `2,795.9` | `658.8` | `274,640,896` |
| `sample-3.png` (`736×736`) | `v3_h10` (`HILL + STC h=10`) | `76.01` | `0.999996` | `2,650 / 1,625,088` (`0.163%`) | `0.1333` | `8,252.1` | `918.0` | `274,796,544` |
| `sample-3.png` (`736×736`) | `ternary_h7` (core `HILL + ±1 STC`) | `78.49` | `1.000000` | `1,495 / 1,625,088` (`0.092%`) | `0.1335` | `3,401.5` | `54.3` | `N/A` |

### Key Architectural Takeaways
1. **`h = 10` Trellis Memory & Latency vs. Gains:** Upgrading binary STC from `h = 7` (`128` states, `16 B/element` traceback) to `h = 10` (`1,024` states, `[u64; 16]` = `128 B/element` traceback) consumes ~`208 MB` on `1.62M` channels (pushing `sample-2.png` process peak RSS from `161.0 MB` to `274.6 MB`) and increases encode time by ~`3×` (`3.5s → 10.8s`), while shaving another `1.6%–3.9%` off modified channel count (`+0.07` to `+0.17 dB` PSNR). Therefore `v2` (`h = 7`) remains the practical everyday default, with `v3` (`h = 10`) offered opt-in via `--mode png-v3` or GUI Settings.
2. **Ternary `±1` STC (`h = 7`) Potential:** Double-layered ternary embedding drops modified channel count roughly **in half** (`2,479 → 1,215` on `sample-2.png`, raising PSNR from `76.30` to `79.39 dB` at `~2.6s`) with bounded `±1` pixel steps, making it a strong future `v4` candidate if paired with bit-plane framing.

---

## 2. Cryptographic Suites: Standard vs. Cascade (`0x02`/`0x03`) vs. Quarantined Ascon

### Build & Ecosystem Findings on Windows `x86_64` MSVC
1. **`aegis` (`0.9.8` / `0.9.22`) C Backend Needs `clang-cl.exe`:** `aegis`'s `build.rs` unconditionally calls `build.prefer_clang_cl_over_msvc(true)` when `target_env == "msvc"`. Because `clang-cl.exe` is not installed in the base MSVC Build Tools toolchain, C `libaegis` fails unless LLVM/clang-cl is added. Enabling `aegis` feature `pure-rust` (`softaes`) builds cleanly on Windows with zero external LLVM tools and preserves bit-for-bit AEAD compatibility.
2. **`ascon-aead128` (`0.1.1`) Broken Dependency Graph:** `ascon-aead128 0.1.1` pulls `ascon 0.5.0`, whose `State` API broke `asconcore.rs` at compile time (`error[E0599]: State::new / permute_12 / permute_8 not found`). Quarantined `research-ascon` was moved to **`ascon-aead` `0.6.1`** (`ascon-core 0.5.1`), which implements NIST SP 800-232 `AsconAead128` cleanly with zero dependency conflicts alongside `chacha20poly1305 0.11.0`.

### Measured AEAD Throughput (`--release`)

| Cipher Suite | Tag Overhead | 64 KiB Enc / Dec (ms) | 1 MiB Enc / Dec (ms) | Status |
| --- | ---: | ---: | ---: | --- |
| `XChaCha20Poly1305` (`0x01`) | `16` B | `0.151` / `0.142` | `2.560` / `3.058` | **Default v1.x (Audited)** |
| `CascadeXChaChaThenAegis` (`0x02`, `pure-rust`) | `32` B | `1.150` / `1.148` | `25.972` / `23.453` | **Opt-in (`experimental-cascade`)** |
| `CascadeAegisThenXChaCha` (`0x03`, `pure-rust`) | `32` B | `1.332` / `1.183` | `24.677` / `19.238` | **Opt-in (`experimental-cascade`)** |
| `AsconAead128` (`ascon-aead 0.6.1`) | `16` B | `0.495` / `0.390` | `6.261` / `5.254` | **Quarantined (`research-ascon`)** |

---

## 3. Zstd `0.14.5` Structured-Payload Benchmarks & Meta OpenZL Verdict

| Dataset | Raw Size (B) | Zstd-3 (B / Ratio / Enc) | Zstd-9 (B / Ratio / Enc) | Zstd-19 (B / Ratio / Enc) |
| --- | ---: | --- | --- | --- |
| `JSON` (`500` rows) | `72,391` | `3,221` B (`22.47x`, `0.377 ms`) | `2,513` B (`28.81x`, `2.131 ms`) | `1,823` B (`39.71x`, `127.528 ms`) |
| `CSV` (`500` rows) | `34,442` | `2,797` B (`12.31x`, `0.324 ms`) | `2,302` B (`14.96x`, `1.194 ms`) | `1,518` B (`22.69x`, `38.912 ms`) |
| `NDJSON` (`500` log lines) | `72,390` | `3,219` B (`22.49x`, `0.389 ms`) | `2,515` B (`28.78x`, `1.892 ms`) | `1,821` B (`39.75x`, `108.483 ms`) |
| `艦上LOYALTY.txt` | `1,827` | `952` B (`1.92x`, `0.075 ms`) | `923` B (`1.98x`, `0.132 ms`) | `914` B (`2.00x`, `0.461 ms`) |

- **OpenZL Deferral Verdict:** `zstd 0.14.5` already compresses typical structured JSON/CSV/NDJSON payloads by `93.3%–97.5%` in `< 2.2 ms` at default level `9` without schema parsers, C++ ABI surface, or Windows MSVC CMake/clang toolchain fragility (`libzstd` compiles cleanly with standard MSVC `cl.exe`). Integrating Meta OpenZL would add high FFI maintenance and security parsing risk (custom structured decoders running on attacker-controlled Region 3 plaintext before sanitization) for marginal gains on single-file steganographic payloads. **Recommendation: keep Zstd `0.14.5` exclusively.**

---

## 4. Dual-Ribbon Multi-Layer Carrier Prototype Notes (R&D Only)

- **Concept:** Split or decoy-layer payloads inside a single carrier: e.g., a spatial-domain PNG (`v1/v2`) encoding Layer A under Password A while non-overlapping higher-bit-plane or decoupled channel masks (e.g., separate sub-lattice partitioned by HMAC-tagged Region 1 slots) carry Layer B under Password B, or embedding an outer innocent decoy JPEG container while hiding secondary metadata.
- **Why Deferred Beyond Phase 6:**
  1. **Capacity & Steganalysis Interference:** Independent hidden regions share the finite cover distortion budget (`bpp` / `bpnzAC`). Either outer embedding noise pushes the cover over the `Yellow`/`Red` detection boundary, or inner flips overwrite Region 1/2/3 slots of the outer layer if coordinates overlap.
  2. **Plausible-Deniability Complexity:** True plausible deniability requires the decoy layer to leave free cover noise statistically indistinguishable from random padding even under active difference attacks — impossible once cover size drops below twice the payload + `312` B header.
  3. **Conclusion:** Documented for future isolated experimentation only; production remains strictly one-authenticated-payload-per-carrier with `272`-byte constant Manifest AEAD indistinguishability.
