# Flower Ribbon — Final Technical Specification

Flower Ribbon is a native Windows (`x86_64`) steganography utility and evaluation workbench written in Rust (Edition 2024). Designed as a focused, demonstrable portfolio project, it showcases applied cryptography, adaptive image steganography, lossless compression, binary serialization, native GUI engineering, and empirical distortion testing—without exaggerated security claims or unnecessary scope creep.

For detailed crate verification, mathematical derivations, and desynchronization analyses supporting these decisions, see [`docs/RESEARCH.md`](./docs/RESEARCH.md).

---

## 1. Core Identity & Scope

- **Primary Platform:** Windows `x86_64` native executable (zero JVM, browser, or WebView2 runtime dependencies).
- **Language & Toolchain:** Rust Edition 2024, MSRV 1.88+ (required by `oxipng` 10.2.x; core crypto crates require 1.85+). Requires Visual Studio / MSVC Build Tools on Windows for C dependencies (`zstd`, default `aegis`).
- **Carrier Formats:** PNG (v1 primary) and Baseline JPEG (v2 secondary), implemented as independent modules sharing a pure-Rust STC solver.
- **Payload Support:** Arbitrary binary files with authenticated filename preservation and strict Windows-aware path-traversal sanitization.
- **Stealth Principle:** No EOF appends, no plaintext magic bytes, and no metadata/EXIF chunk smuggling. Outputs remain spec-compliant, visually intact images with minimized statistical distortion.
- **Explicit Non-Goals:** Flower Ribbon is an experimental engineering showcase, not an enterprise vault or commercial OPSEC suite. It avoids unverifiable claims of undetectability or zero forensic artifacts.

---

## 2. Verified Dependency Stack

Every core dependency is verified for Rust compatibility, licensing, and active maintenance:

| Component | Crate & Version | License | Role & Engineering Constraints |
| --- | --- | --- | --- |
| Password KDF | `argon2` `0.6.0` | MIT / Apache-2.0 | Pure-Rust Argon2id key stretching (Edition 2024, MSRV 1.85, `password-hash` 0.6). |
| Subkey Tree / XOF | `blake3` `1.8.9` | CC0-1.0 / Apache-2.0 | Domain-separated key derivation via `derive_key` mode. |
| Primary AEAD | `chacha20poly1305` `0.11.0` | MIT / Apache-2.0 | Default audited AEAD (`aead` 0.6 / `cipher` 0.5, 192-bit XChaCha20 nonce, constant-time on x86_64). |
| Coordinate PRNG | `chacha20` `0.10.2` | MIT / Apache-2.0 | Explicit deterministic keystream for Fisher-Yates coordinate shuffling (`0.10.1` yanked; pin `>=0.10.2`). |
| Entropy Source | `getrandom` `0.4.4` | MIT / Apache-2.0 | OS CSPRNG entropy for salts, nonces, and per-file `MasterKey`. |
| Secondary AEAD (Opt-In) | `aegis` `0.9.8` | MIT | `Aegis256` for experimental randomized cascade mode; uses C `libaegis` AES-NI acceleration by default (`pure-rust` fallback available, slower). |
| Research AEAD (Quarantined) | `ascon-aead128` `0.1.1` | MIT / Apache-2.0 | Explicitly unaudited; gated strictly behind an off-by-default Cargo research feature. |
| Memory Hygiene | `zeroize` `1.9.2` + `secrecy` `0.10.3` | MIT / Apache-2.0 | Compiler-barrier buffer wiping on drop (Edition 2024) + typed secret wrappers. |
| Win32 Memory Lock | `windows-sys` `0.101.0` | MIT / Apache-2.0 | `Win32_System_Memory` feature for best-effort `VirtualLock` on small key material. |
| Compression | `zstd` `0.14.5` | BSD-3-Clause | Primary payload compressor with strict decompression allocation caps. |
| Atomic File I/O | `tempfile` `3.27.0` | MIT / Apache-2.0 | Same-directory temp creation + atomic `persist()` on NTFS. |
| PNG Codec | `png` `0.18.1` / `image` `0.25.10` | MIT / Apache-2.0 | Memory-safe, pure-Rust PNG encoder/decoder compliant with the third-edition PNG specification. |
| PNG Size Optimizer | `oxipng` `10.2.1` | MIT | Multithreaded lossless PNG re-compressor (`Options.interlace` is `Option<bool>` in `10.0+`). Must disable all pixel-altering reductions and chunk stripping (`StripChunks::None`). |
| JPEG DCT I/O | `dct-io` `0.1.1` | MIT / Apache-2.0 | Pure-Rust quantized DCT coefficient reader/writer (~1,070 SLoC). Baseline JPEG only; `APP0`–`APP15` preservation verified in tests. |
| Native Desktop GUI | `slint` `1.19` | GPLv3 or Royalty-Free Desktop | Compiles declarative `.slint` UI to native code; supports Edition 1.19, `backdrop-blur` (requires Skia or FemtoVG renderer), and Windows reduced-motion settings. |

---

## 3. Workspace Architecture

A balanced 4-member Cargo workspace keeps core logic decoupled from UI and benchmarking without premature crate fragmentation:

```text
flower-ribbon/
├── Cargo.toml
├── crates/
│   ├── ribbon-core/           # Independent library engine (zero UI dependencies)
│   │   └── src/
│   │       ├── crypto/        # Argon2id, BLAKE3 key tree, ChaCha20 shuffle, CipherSuite, AEADs
│   │       ├── codec/         # Zstd adaptive compression + bomb-safe decoding
│   │       ├── format/        # Versioned binary manifest & bootstrap framing
│   │       ├── carrier/       # Trait + stc.rs + independent png and jpeg submodules
│   │       └── error.rs       # Typed, non-leaking error hierarchy
│   └── ribbon-eval/           # Quantitative evaluation (PSNR, SSIM, Chi-Square/RS, delta, timings)
├── apps/
│   ├── ribbon-cli/            # Headless CLI for encode/decode/eval & CI testing
│   └── ribbon-app/            # Tauri 2 Windows desktop application (was Slint ribbon-ui before v1.2)
├── tests/                     # Cross-crate integration, corruption & round-trip suites
└── docs/
    ├── RESEARCH.md            # Deep technical audit & algorithmic verification
    ├── architecture.md
    ├── threat-model.md
    └── limitations.md
```

---

## 4. Cryptographic Architecture

### A. Key Schedule (Domain-Separated)

1. **Entropy Source:** Operating-system CSPRNG (`getrandom` `0.4.4`) generates a fresh 16-byte `salt` and 24-byte `manifest_nonce` per encode.
2. **Password Hardening:** Argon2id (`m = 131072 KiB` [128 MiB], `t = 3`, `p = 4`) derives a 256-bit `RootKey` from the user password and `salt`.
3. **Subkey Expansion:** BLAKE3 `derive_key` expands inputs into cryptographically independent 256-bit subkeys using five fixed context strings:
   - `"flower-ribbon v1 bootstrap-order"` (keyed from public `carrier_type_id || dimensions`) → `K_boot` (invariant Region 1 coordinate order).
   - `"flower-ribbon v1 scatter-key"` (from `RootKey`) → `K_scatter` (seeds the ChaCha20 coordinate PRNG for Regions 2 & 3).
   - `"flower-ribbon v1 manifest-key"` (from `RootKey`) → `K_manifest` (encrypts/authenticates the Manifest).
   - `"flower-ribbon v1 payload-outer-key"` (from `MasterKey`) → `K_payload_outer` (outer payload AEAD key).
   - `"flower-ribbon v1 payload-inner-key"` (from `MasterKey`) → `K_payload_inner` (inner cascade payload AEAD key).
4. **Per-File Master Key Wrapping:** A fresh random 256-bit `MasterKey` is generated for each payload, stored inside the encrypted Manifest, and expanded via BLAKE3 into independent `K_payload_outer` and `K_payload_inner` keys.
5. **Cross-Version Deterministic Scattering:** Coordinate permutations use a custom Durstenfeld Fisher-Yates shuffle driven directly by `chacha20::ChaCha20` (`0.10.2`, 32-byte key, 12-byte zero nonce, 32-bit LE counter) with unbiased `u64` rejection sampling—never `rand::SliceRandom::shuffle`, whose algorithm is not guaranteed stable across crate versions.

### B. Modular `CipherSuite` Design

- **Default Standard Mode (v1.0):** Uses audited XChaCha20-Poly1305 (`cipher_suite_id = 0x01`) for both the Manifest and Payload.
- **Experimental Randomized Cascade Mode (Opt-In):** Enabled via Settings or CLI flag (`--experimental-cascade`). The Manifest remains wrapped in standard XChaCha20-Poly1305 (keeping header length deterministic and zero-plaintext), while the Payload randomly selects one of two orthogonal two-pass cascades:
  - `0x02`: Inner XChaCha20-Poly1305 → Outer AEGIS-256 (separate keys and fresh nonces).
  - `0x03`: Inner AEGIS-256 → Outer XChaCha20-Poly1305.
- **Zero Plaintext Cipher Leakage:** Because `cipher_suite_id` lives exclusively inside the encrypted Manifest, observers cannot determine whether standard or cascade mode was used.
- **Pinned `carrier_type_id` & Authentication Binding (AAD):**
  - `carrier_type_id`: `0x01` = PNG, `0x02` = Baseline JPEG.
  - Manifest AAD = `salt[0..16] || carrier_type_id`.
  - Payload AAD = `manifest_aead_tag[0..16] || format_version_le[0..2]`. Any tampering with the bootstrap salt, manifest, or payload causes immediate authentication failure.

---

## 5. Versioned Binary Format & Serialization

Flower Ribbon combines zero plaintext signatures with strict versioned serialization by splitting the embedded bitstream into three fixed-contract regions:

### Region 1: Bootstrap Block (40 Bytes, Unencrypted Random Noise)

Embedded into 320 coordinates chosen in a **modification-invariant carrier geometry order** derived via `ChaCha20(K_boot)` (seeded from `carrier_type_id` and immutable image dimensions/alpha mask—never pixel intensities or texture scores that could shift under ±1 LSB carries). Those 320 coordinates are excluded from the `K_scatter` pool for Regions 2 and 3.

- `salt`: 16 bytes (CSPRNG)
- `manifest_nonce`: 24 bytes (CSPRNG)

Because all 40 bytes are uniformly random, extracting them from an unmodified image yields statistically identical noise.

### Region 2: Encrypted Manifest (Fixed 272 Bytes = 256-Byte Plaintext + 16-Byte Tag)

Embedded into the first 2,176 bits of the `K_scatter`-shuffled coordinate stream using stage-invariant placement per `carrier_type_id`. Little-endian fixed layout:

| Offset | Size (Bytes) | Field | Purpose |
| --- | --- | --- | --- |
| `0` | 2 | `format_version` | Schema version (`1` for v1.0) enabling clean future migrations. |
| `2` | 1 | `cipher_suite_id` | `0x01` XChaCha20, `0x02` XChaCha20→AEGIS, `0x03` AEGIS→XChaCha20. |
| `3` | 1 | `compression_id` | `0x00` RAW (uncompressed), `0x01` Zstd. |
| `4` | 8 | `payload_cipher_len` | Exact byte length of Region 3 ciphertext (including AEAD tags). |
| `12` | 8 | `payload_raw_len` | Original uncompressed payload size (checked against bomb cap before decoding). |
| `20` | 32 | `payload_nonce_outer` | Fresh CSPRNG nonce (`[0..24]` used + `[24..32]` zeroed for XChaCha20; 32 bytes for AEGIS-256). |
| `52` | 32 | `payload_nonce_inner` | Fresh CSPRNG nonce for inner cascade layer (all zero in single-AEAD mode). |
| `84` | 32 | `payload_master_key` | Random per-file 256-bit key wrapped inside the manifest. |
| `116` | 1 | `filename_len` | Length of UTF-8 basename (`0` to `128`). |
| `117` | 128 | `filename_utf8` | Original filename (zero-padded after `filename_len`; sanitized on extract). |
| `245` | 1 | `embedding_mode` | `0x01` PNG v1 (±1 LSB), `0x02` PNG v2 (HILL+STC h=7), `0x03` PNG v3 (HILL+STC h=10), `0x11` JPEG (UERD+STC h=7). |
| `246` | 10 | `reserved` | Zero-filled reserved bytes for minor extensions. |

Unused trailing bytes in `payload_nonce_outer[24..32]` (in single-AEAD mode), `payload_nonce_inner`, `filename_utf8[filename_len..128]`, and `reserved[0..10]` must be zero-filled on encode and verified on decode.

### Region 3: Encrypted Payload Stream (`payload_cipher_len` Bytes)

Continues immediately after the Manifest along the `K_scatter`-shuffled coordinate stream, dispatched according to the decrypted `embedding_mode`. Any single bit error or wrong password fails AEAD verification and produces a uniform generic decode error.

---

## 6. Compression Layer

- **Primary Compressor:** Zstandard (`zstd` `0.14.5`) at configurable effort (default level `9`, max `19`).
- **Exact Size-Comparison Rule:** Attempt Zstd compression in memory (subject to input size ceiling) and keep the compressed buffer only if `compressed.len()` is strictly less than `raw.len()`. Otherwise store `RAW` (`compression_id = 0x00`). This replaces unreliable small-sample entropy heuristics.
- **Decompression Bomb Protection:** Before decompressing, verify `payload_raw_len` does not exceed `max_decompressed_bytes` (default `256 MiB`, user-configurable), and wrap the Zstd stream in a hard byte-limit reader that aborts immediately if output exceeds the declared `payload_raw_len`.
- **Deferred Research:** Meta OpenZL remains in the Phase 6 backlog pending real-world structured-file benchmarks and C FFI maintenance review.

---

## 7. Independent Carrier Engines

### A. PNG Carrier (`carrier/png`) — Staged Progression

- **Supported Variants:** 8-bit/channel RGB and RGBA non-interlaced PNGs decoded via `png` `0.18.1`. Indexed/palette, grayscale, 16-bit, interlaced, and APNG (`acTL` / `animation_control`) files are explicitly detected and rejected with actionable messages in v1.0.
- **Channel Rules:** Embeds in R, G, and B channels only; skips pixels where `alpha == 0` and never modifies the alpha channel.
- **Stage-Invariant Header (Regions 1 & 2):** Because `embedding_mode` lives inside the encrypted Manifest, Regions 1 (geometry-ordered `K_boot`) and 2 (`K_scatter` scattered ±1 LSB matching) remain fixed across PNG v1, v2, and v3 so every decoder can authenticate the Manifest before dispatching Region 3.
- **Three Measurable Region 3 Embedding Stages:**
  1. **PNG v1 (Shippable MVP):** Password-seeded `ChaCha20` scattered ±1 LSB matching (randomly adds or subtracts 1 when a bit mismatches, eliminating LSB pair-of-values artifacts).
  2. **PNG v2 (HILL + Binary STC, $h = 7$):** Pure-Rust HILL (`3×3` high-pass + `3×3` / `15×15` low-pass) spatial distortion cost map paired with shared pure-Rust Syndrome-Trellis Codes (`carrier/stc.rs`, constraint height $h = 7$) across the `K_scatter` stream. Minimizes statistical distortion in smooth regions while remaining 100% decode-invariant (the decoder computes $m = H \cdot \text{lsb}(y)$ without recomputing HILL).
  3. **PNG v3 (High-Efficiency STC, $h = 10$ / Ternary):** Upgrades the STC constraint height to $h = 10$ (or ternary ±1 STC) over the HILL cost map to approach theoretical rate-distortion bounds.
- **Safe Lossless Size Re-Crushing (`oxipng` `10.2.1`):** Runs post-embedding lossless filter and DEFLATE optimization with all eight pixel-preservation options forced:
  - `optimize_alpha = false`
  - `bit_depth_reduction = false`
  - `color_type_reduction = false`
  - `palette_reduction = false`
  - `grayscale_reduction = false`
  - `scale_16 = false`
  - `interlace = Some(false)`
  - `strip = StripChunks::None`

### B. JPEG Carrier (`carrier/jpeg` — Phase 5)

- **Codec Engine:** Quantized DCT coefficient manipulation via `dct-io` `0.1.1`.
- **Format Guardrails:** Supports Baseline JPEG only; progressive and arithmetic JPEGs are explicitly detected and rejected with a clear diagnostic message.
- **Frequency-Domain Embedding (Zero-Shrinkage Guarantee):**
  - **Regions 1 & 2 (Fixed Header):** Embeds in luminance (`Y`) AC coefficients with `|AC| >= 2` using **closed outward-only** steps when `|c| == 2` (`±2` steps to `±3`, never shrinking to `±1`; `|c| >= 3` uses ±1 matching), ensuring the `|AC| >= 2` coordinate set is invariant before decryption.
  - **Region 3 (Payload Stream):** Applies **UERD + shared Wet-Paper STC ($h = 7$)** over the `K_scatter`-shuffled lattice of all 63 luminance AC positions per $8\times 8$ block (`zigzag 1..=63`). Coefficients with `0` or `±1` (plus header-used slots) receive wet cost $\rho = +\infty$ so zero-run entropy is preserved and decoding never desynchronizes.
- **Preservation:** Writes modified quantized coefficients directly without re-quantization and preserves intact quantization tables and EXIF/ICC (`APP0`–`APP15`) segments.

---

## 8. End-to-End Encoding Pipeline

1. **Validate Cover & Compute Capacity:** Rejects unsupported variants and enforces configurable distortion budget. Parse the PNG or Baseline JPEG carrier, verify format compliance, compute eligible embedding capacity (and HILL/UERD cost map when active), and confirm the payload fits within the safe density threshold.
2. **Compress & Compare:** Run Zstandard compression against the payload file. Retain compressed bytes only when strictly smaller than the raw input; otherwise mark codec as `RAW`.
3. **Generate Bootstrap & Key Tree:** Draw 40 CSPRNG bytes (16-byte `salt` + 24-byte `manifest_nonce`), derive `RootKey` via Argon2id (`128 MiB`, `t=3`, `p=4`), and expand `K_scatter` and `K_manifest` via BLAKE3 `derive_key`.
4. **Pack & Encrypt Manifest + Payload:** Generate a fresh 256-bit `MasterKey` and payload nonces, serialize the 256-byte versioned Manifest (including `embedding_mode`), encrypt it with XChaCha20-Poly1305, and encrypt the payload using the selected `CipherSuite` bound to the Manifest AEAD tag.
5. **Scatter & Embed Bitstream:** Embed the 40-byte Bootstrap Block at the modification-invariant `K_boot` coordinates, shuffle remaining eligible coordinates via `ChaCha20(K_scatter)`, embed the 272-byte Encrypted Manifest using the stage-invariant header rule, and embed the Encrypted Payload Stream via the selected `embedding_mode` (`±1 LSB` or `STC`).
6. **Finalize Carrier & Wipe Memory:** Atomic file output and buffer zeroization. Apply safe `oxipng` lossless re-compression (PNG) or direct DCT serialization (JPEG), validate the resulting image by re-parsing it in memory, write atomically to disk via `tempfile::NamedTempFile::new_in` + `persist()`, and zeroize all sensitive buffers.

---

## 9. Quantitative Evaluation Module (`ribbon-eval`)

`ribbon-eval` turns Flower Ribbon into a measurable engineering tool rather than a black-box encoder. It runs both from `ribbon-cli eval` and inside the GUI's Analyze tab.

### Measured Metrics

| Metric | Purpose |
| --- | --- |
| PSNR (dB) | Pixel-level RGB reconstruction fidelity between cover and stego images. |
| SSIM (0.0–1.0) | Structural and perceptual image similarity ($11\times 11$ Gaussian window, $\sigma = 1.5$). |
| Chi-Square PoV & RS | Classical steganalysis regression checks tracking PoV $p$-value and RS estimated rate $\hat{p}$ across stages. |
| File-Size Delta | Byte and percentage difference before/after embedding (and post-`oxipng`). |
| Embedding Rate | Payload density (`bpp` for PNG, `bpnzAC` for JPEG). |
| Modification Rate | Percentage of pixels or AC coefficients actually altered (tracks v1 → v2 → v3 gains). |
| Throughput & Memory | Encode/decode latency (ms) and peak RSS allocation. |
| Format Compliance | Strict round-trip decode check confirming a valid, uncorrupted image file. |

### Automated Security & Robustness Test Matrix

- **Wrong Password:** Must fail cleanly with a generic authentication error and write zero output files.
- **Bit-Flip & Truncation:** Single-bit corruption in bootstrap, manifest, or payload regions must fail AEAD validation.
- **Path Traversal & Windows Name Sanitization:** Malicious embedded filenames (e.g., `../../evil.exe`, `C:\evil.exe`, `NUL.txt`, `file:ads`, trailing dots, control chars) must be sanitized to safe basenames.
- **Bomb & Resource Caps:** Crafted oversized `payload_raw_len` or high-ratio Zstd streams must abort before exhausting RAM.
- **Unsupported Carriers:** Indexed PNGs, 16-bit PNGs, interlaced PNGs, APNGs, progressive JPEGs, and truncated headers must produce clean typed errors.
- **Round-Trip Integrity:** Byte-for-byte BLAKE3 hash equality between original and extracted payloads across repeated runs.

---

## 10. Memory Hygiene & Release Hardening

- **Defensible Goal:** Minimize persistent sensitive data rather than promising impossible zero-residue guarantees.
- **Buffer Safety:** Wrap passwords, keys, and decrypted manifests in `zeroize` `1.9.2` (`Zeroizing<T>` and explicit `Drop` implementations—never relying on `ZeroizeOnDrop` as a bare marker without a real drop wipe) and lock small fixed-size key structs (`RootKey`, `MasterKey`, subkeys) in RAM via Win32 `VirtualLock` on a best-effort basis (never locking full payloads or Argon2id's 128 MiB arena).
- **Disk Safety & Filename Hygiene:** Never flush decrypted payload bytes to disk until AEAD verification succeeds; write finalized outputs via same-directory `tempfile::NamedTempFile::new_in` + atomic `persist()`. Sanitize extracted filenames by stripping directory separators, control chars (`0x00..=0x1F`), NTFS forbidden chars (`< > : " / \ | ? *`), trailing dots/spaces, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`), falling back to `extracted_payload.bin`.
- **Clean Release Profile:** Enable `strip = true`, `lto = fat`, `codegen-units = 1`, `panic = abort`, and `--remap-path-prefix` to remove symbols and local filesystem paths.
- **Intentionally Excluded:** Control-flow obfuscation macros, UPX packers, and anti-debugging tricks are omitted to avoid Windows Defender false positives and preserve clean debugging.

---

## 11. Native Windows GUI (`apps/ribbon-app`)

> **v1.2:** this section describes the original Slint `1.19` app (`apps/ribbon-ui`), which has been replaced by the Tauri 2 app in `apps/ribbon-app`. The screens, safety rules and wording below still apply; only the toolkit changed. See `CODEMAP.md` for the current layout.

Built with Slint `1.19` (selecting the **Skia** or **FemtoVG** renderer so `backdrop-blur` functions on Windows), the interface uses a deliberately soft, friendly aesthetic contrasting with the cryptographic engine underneath, with all heavy crypto/stego/`oxipng` work offloaded to background worker threads (`slint::invoke_from_event_loop`):

- **Visual System:** Pastel pink accents, clean white and cream surfaces, softly rounded cards, minimal vector flower/ribbon motifs, legible typography, subtle `backdrop-blur` surfaces where appropriate, and automatic support for Windows reduced-motion settings.
- **Five Views:**
  1. **Hide:** Drag-and-drop cover image and payload slots, password input with strength indicator, and a live Stealth Budget Meter:
     - **PNG (`bpp`):** Green `< 0.10 bpp`, Yellow `0.10–0.25 bpp`, Red `> 0.25 bpp` or over capacity.
     - **JPEG (`bpnzAC`):** Green `< 0.05 bpnzAC`, Yellow `0.05–0.15 bpnzAC`, Red `> 0.15 bpnzAC` or over capacity.
  2. **Extract:** Drag-and-drop stego image, password input, sanitized output filename preview, and safe destination picker.
  3. **Analyze:** Visual side-by-side cover vs. stego report displaying `ribbon-eval` metrics (PSNR, SSIM, Chi-Square/RS, file-size delta, embedding rate, processing time).
  4. **Settings:** Compression level, decompression memory cap, safe `oxipng` effort preset, and opt-in toggle for Experimental Randomized Cascade Mode.
  5. **About:** Project overview, honest security limitations, licensing notices, and the `AboutSlint` attribution widget (if distributed under the Slint Royalty-Free Desktop License).

---

## 12. Phased Implementation Roadmap & Definition of Done

| Phase | Deliverable | Exit Criteria |
| --- | --- | --- |
| Phase 0 — Feasibility | Workspace skeleton, verified `Cargo.toml`, `docs/threat-model.md` & `docs/limitations.md`. | Clean `cargo check` on Windows `x86_64`; supported image variants documented. |
| Phase 1 — Core Engine | `ribbon-core` (`crypto`, `codec`, `format`). | Full unit tests for Argon2id + BLAKE3 key tree, `ChaCha20` shuffle, XChaCha20-Poly1305, Zstd bomb limits, and 256-byte manifest serialization. |
| Phase 2 — PNG v1 + Eval | `carrier/png` (scattered ±1 LSB + safe `oxipng`) and `ribbon-eval`. | Bit-exact round-trips on RGB/RGBA PNGs; automated PSNR/SSIM/Chi-Square/RS/size-delta benchmarks passing. |
| Phase 3 — CLI & Fault Suite | `apps/ribbon-cli` (`hide`, `extract`, `eval`) + `tests/` negative matrix. | Wrong passwords, bit flips, Windows/path-traversal names, and malformed PNGs fail safely. |
| Phase 4 — Native GUI | `apps/ribbon-ui` in Slint `1.19` (Hide / Extract / Analyze / Settings / About); replaced by `apps/ribbon-app` (Tauri 2) in v1.2. | Responsive background worker threads, Skia/FemtoVG `backdrop-blur`, live Stealth Budget Meter, clean Windows binary. |
| Phase 5 — JPEG & Adaptive PNG | Shared `carrier/stc.rs`, PNG v2 (HILL + Binary STC $h=7$), and `carrier/jpeg` (Baseline DCT + UERD + Wet-Paper STC). | Side-by-side `ribbon-eval` benchmarks comparing PNG v1 vs. v2 and Baseline JPEG with preserved EXIF/ICC. |
| Phase 6 — Experimental Backlog | PNG v3 (STC $h=10$ / ternary), Opt-in Randomized Cascade (`aegis` `0.9.8`), OpenZL benchmarking, Dual-Ribbon research. | Kept behind explicit feature flags/experimental toggles without destabilizing v1.0. |

### v1.0 Definition of Success

1. Selects and validates any supported RGB/RGBA PNG carrier and arbitrary payload file.
2. Compresses payload via Zstandard only when output size strictly decreases, with enforced bomb caps.
3. Encrypts manifest and payload with Argon2id + BLAKE3 + XChaCha20-Poly1305 and zero plaintext signatures.
4. Embeds payload via keyed scattering and safe lossless PNG optimization without corrupting image validity.
5. Extracts and verifies the exact original file (BLAKE3 match) with the correct password and safe Windows filename sanitization.
6. Fails safely with zero leaked plaintext on wrong passwords, corrupted files, or unsupported formats.
7. Produces transparent PSNR, SSIM, Chi-Square/RS, file-size delta, and embedding-rate reports via `ribbon-eval`.

---

## 13. Documented Limitations

- **Channel Fragility:** Lossy re-encoding (WhatsApp, Messenger, Discord image compression, X/Instagram uploads) destroys embedded payloads. Stego files must be transferred as unmodified documents/files.
- **Known-Original Diff Attack:** If an adversary holds the exact original cover image, a simple pixel-by-pixel diff reveals every modified coordinate immediately. Always use unique, unpublished cover images.
- **Capacity Physics:** Staying quiet against statistical analysis caps realistic payloads well below raw file size; attempting to hide large archives in small images breaks stealth regardless of compression.
- **Memory & OS Caveats:** `zeroize` and `VirtualLock` reduce exposure inside application-owned memory, but cannot guarantee elimination of copies created by OS hibernation, crash dumps, GUI text-buffer allocators, or microarchitectural side channels.
- **Empirical Stealth Only:** Passing tools such as `binwalk`, `exiftool`, or classical Chi-Square/RS checks proves resistance to shallow inspection—not mathematical undetectability against modern ML-based steganalysis.
