# Flower Ribbon — Deep Technical Research Report

> **Date:** 2026-12-14  
> **Scope:** Crate ecosystem verification, cryptographic key-schedule & deterministic PRNG specification, steganographic desynchronization analysis (Bootstrap invariance, HILL+STC, UERD+Wet-Paper STC), quantitative evaluation metrics, Windows `x86_64` security hygiene, comparative ecosystem UX research, original `PastelSalt` UI/UX proposals, and specification traceability.

---

## 1. Verified Rust Crate Ecosystem Audit (Edition 2024 / MSRV 1.88+)

All dependency versions and compatibility notes below were verified against crates.io and docs.rs prior to Phase 0 scaffolding.

| Component | Crate & Version | License | Verification Notes & Engineering Constraints |
| --- | --- | --- | --- |
| Password KDF | `argon2` `0.6.0` | MIT / Apache-2.0 | Pure-Rust Argon2id, Edition 2024, MSRV `1.85+`; aligns with `password-hash` `0.6` trait updates. |
| Subkey Tree / XOF | `blake3` `1.8.9` | CC0-1.0 / Apache-2.0 | Provides `blake3::derive_key(context, key_material)` for domain-separated 256-bit subkeys. |
| Primary AEAD | `chacha20poly1305` `0.11.0` | MIT / Apache-2.0 | Edition 2024, MSRV `1.85+`. Bumps `aead` `0.6`, `cipher` `0.5`, `chacha20` `0.10`, `poly1305` `0.9`; removes legacy `std` and `stream` feature flags. |
| Coordinate PRNG | `chacha20` `0.10.2` | MIT / Apache-2.0 | Explicit keystream generator for deterministic Fisher-Yates coordinate shuffling (`0.10.1` is yanked; pin `>=0.10.2`). |
| Entropy Source | `getrandom` `0.4.4` | MIT / Apache-2.0 | OS CSPRNG (`BCryptGenRandom` / `ProcessPrng` on Windows) for salt, nonces, and per-file `MasterKey`. |
| Secondary AEAD (Opt-In) | `aegis` `0.9.8` | MIT | Builds C `libaegis` via `cc` by default (AES-NI accelerated, requires MSVC Build Tools on Windows). Optional `pure-rust` feature avoids C compilation at substantial throughput cost and is incompatible with `raf`. |
| Research AEAD (Quarantined) | `ascon-aead128` `0.1.1` | MIT / Apache-2.0 | Explicitly unaudited; must remain isolated behind an off-by-default Cargo feature. |
| Memory Hygiene | `zeroize` `1.9.2` + `secrecy` `0.10.3` | MIT / Apache-2.0 | `Zeroizing<T>` compiler-barrier wiping on drop + `SecretBox`/`SecretSlice` wrappers (`secrecy` version pinned at `0.10.3`). |
| Win32 Memory Lock | `windows-sys` `0.101.0` | MIT / Apache-2.0 | Enable feature `Win32_System_Memory` for `VirtualLock` / `VirtualUnlock` on small key buffers. |
| Compression | `zstd` `0.14.5` | BSD-3-Clause | Safe Rust bindings over C `libzstd` (requires MSVC Build Tools on Windows); wrap decode in hard byte-limit reader. |
| PNG Codec | `png` `0.18.1` / `image` `0.25.10` | MIT / Apache-2.0 | Pure-Rust third-edition PNG decoder/encoder. Inspect `png::Info::animation_control` (`acTL`) to explicitly reject APNGs. |
| PNG Size Optimizer | `oxipng` `10.2.1` | MIT | MSRV `1.88+` (sets workspace MSRV floor). Note `10.0+` breaking change: `Options.interlace` is `Option<bool>` (not `Option<Interlacing>`). |
| JPEG DCT I/O | `dct-io` `0.1.1` | MIT / Apache-2.0 | Pure-Rust `read_coefficients` / `write_coefficients` returning `JpegCoefficients { components }` in SOF order (`Y`, `Cb`, `Cr`). Baseline JPEG only; progressive/arithmetic JPEGs unsupported. `APP0`–`APP15` (EXIF/ICC) preservation must be asserted in Phase 5 integration tests. |
| Atomic Temp Files | `tempfile` `3.27.0` | MIT / Apache-2.0 | Same-directory `NamedTempFile::new_in` + `persist()` for atomic NTFS rename without cross-volume fallback bugs. |
| Native Desktop GUI | `slint` `1.19` (`1.19.0`/`1.19.1`) | GPLv3 or Royalty-Free Desktop | Supports Edition `1.19`, `backdrop-blur`, and Windows reduced-motion settings. `backdrop-blur` requires the **Skia** or **FemtoVG** renderer (it does not blur under the software renderer). |

### Toolchain & Build Takeaways
1. **Windows MSVC Build Tools Required:** Even though `argon2`, `chacha20poly1305`, `png`, and `dct-io` are pure Rust, `zstd` `0.14.5` and default `aegis` `0.9.8` compile C sources via `cc` and require Visual Studio / MSVC Build Tools on Windows `x86_64`.
2. **RustCrypto Trait Alignment:** With `chacha20poly1305` `0.11.0` moving to `aead` `0.6` / `cipher` `0.5` and `argon2` `0.6.0` moving to `password-hash` `0.6`, avoid mixing older `0.5`/`0.4` RustCrypto crates so `rand_core` and `zeroize` trait bounds stay unified.
3. **Required `oxipng` `10.2.1` Pixel-Preservation Options:** To guarantee zero silent pixel changes after embedding, configure all eight safeguards explicitly:
   ```rust
   options.optimize_alpha = false;
   options.bit_depth_reduction = false;
   options.color_type_reduction = false;
   options.palette_reduction = false;
   options.grayscale_reduction = false;
   options.scale_16 = false;
   options.interlace = Some(false);
   options.strip = oxipng::StripChunks::None;
   ```

---

## 2. Cryptographic Key Schedule, AAD Binding & Deterministic Scattering

### A. Complete Domain-Separated BLAKE3 Key Tree
Using `blake3::derive_key(context, ikm)` ensures every derived key is cryptographically independent even when derived from the same root secret:

| Context String | Input Key Material (IKM) | Output Key | Purpose |
| --- | --- | --- | --- |
| `"flower-ribbon v1 bootstrap-order"` | Public carrier metadata (`carrier_type_id \|\| dims`) | `K_boot` (256-bit) | Public, modification-invariant permutation key for Region 1 coordinates. |
| `"flower-ribbon v1 scatter-key"` | `RootKey` (Argon2id output) | `K_scatter` (256-bit) | Seeds `ChaCha20` coordinate PRNG for Regions 2 & 3. |
| `"flower-ribbon v1 manifest-key"` | `RootKey` (Argon2id output) | `K_manifest` (256-bit) | XChaCha20-Poly1305 key encrypting Region 2 Manifest. |
| `"flower-ribbon v1 payload-outer-key"` | `MasterKey` (per-file random) | `K_payload_outer` (256-bit) | Outer AEAD key for Region 3 Payload. |
| `"flower-ribbon v1 payload-inner-key"` | `MasterKey` (per-file random) | `K_payload_inner` (256-bit) | Inner AEAD key for Region 3 Cascade modes (`0x02`, `0x03`). |

### B. Pinned `carrier_type_id` & AAD Bindings
- `carrier_type_id`: `0x01` = PNG, `0x02` = Baseline JPEG.
- **Manifest AAD:** `salt[0..16] || carrier_type_id` (17 bytes). Prevents cross-carrier replay or tampering with the bootstrap salt.
- **Payload AAD:** `manifest_aead_tag[0..16] || format_version_le[0..2]` (18 bytes). Binds the payload ciphertext cryptographically to the exact authenticated manifest and schema version.

### C. Cross-Version Deterministic Scattering (Never `rand::SliceRandom::shuffle`)
`rand::seq::SliceRandom::shuffle` explicitly warns that its algorithm is not guaranteed stable across `rand` versions. Changing the PRNG or Fisher-Yates indexing across a crate update would silently break extraction of existing stego images.

**Specification:** Implement a custom Durstenfeld Fisher-Yates shuffle backed directly by `chacha20::ChaCha20` (`0.10.2`, 32-byte key, 12-byte all-zero nonce, 32-bit LE block counter starting at `0`), drawing little-endian `u64` words with unbiased Lemire/rejection sampling over `[0, i]` (`for i in (1..len).rev()`). This ~25-line helper is 100% deterministic across Rust editions and dependency updates.

### D. Argon2id Cost & Nonce/Padding Hygiene
- **Argon2id Parameters:** `m = 131072 KiB` (128 MiB), `t = 3`, `p = 4` (~150–400 ms per key derivation on modern `x86_64` desktop CPUs), aligning with OWASP interactive password-hardening baselines without freezing a desktop UX. Keep any low-memory test parameters strictly behind `#[cfg(test)]` helpers that are never compiled into release CLI/GUI paths.
- **Nonce & Zero-Padding Rules:**
  - When `cipher_suite_id == 0x01` (XChaCha20-Poly1305), store the 24-byte nonce in `payload_nonce_outer[0..24]`; bytes `payload_nonce_outer[24..32]` and all 32 bytes of `payload_nonce_inner` must be zero-filled.
  - Unused trailing bytes in `filename_utf8[filename_len..128]` and `reserved[0..10]` must be zero-filled on encode and verified as zero on decode (rejecting malformed non-zero padding).

---

## 3. Steganographic Failure Modes & Architectural Resolutions

Deep analysis of the original specification revealed four failure modes where naive implementation would corrupt extraction or desynchronize the bitstream. Each has a concrete mathematical resolution below.

### Failure Mode 1: Region 1 Bootstrap Coordinates Breaking Under ±1 LSB Matching
- **The Problem:** The initial spec placed Region 1 (40 bytes = 320 bits: `salt || manifest_nonce`) into *"the top-scoring texture coordinates via a deterministic, carrier-derived order."* If coordinate ranking depends on pixel intensities or texture filter residuals, flipping ±1 on those pixels changes their texture scores and swaps neighbor rankings. Worse, ±1 LSB matching is **not** confined to bit 0: when pixel `7` (`0b0111`) receives `+1`, it carries into bit 3 (`0b1000`), so even masking off the LSB before scoring does not make texture ranking invariant.
- **The Resolution (Modification-Invariant Carrier Geometry Ordering):**
  - **PNG:** Enumerate all eligible RGB sub-pixel coordinates where `alpha != 0` (alpha is never modified, so eligibility is invariant). Seed `ChaCha20` with `BLAKE3("flower-ribbon v1 bootstrap-order", [0x01] || width_le || height_le || color_type_byte)` and draw the first 320 unique coordinate indices via partial Fisher-Yates. Exclude these 320 indices from the `K_scatter` coordinate pool used by Regions 2 & 3. Because neither image dimensions, `color_type`, nor `alpha == 0` masks ever change during embedding, Region 1 coordinates are 100% invariant.
  - **Baseline JPEG:** Enumerate all luminance (`Y`) AC positions, seeded by `BLAKE3("flower-ribbon v1 bootstrap-order", [0x02] || blocks_w_le || blocks_h_le)`, using the outward-only `|AC| >= 2` rule described in Failure Mode 3 below.

### Failure Mode 2: Adaptive HILL Placement Without STC Breaks Decode
- **Mathematical Model (HILL — Li et al., ICIP 2014):**  
  For grayscale/channel plane $I$, HILL computes per-pixel embedding distortion cost $\rho$:
  $$\rho = \frac{1}{|I * H| * L_1 + \epsilon} * L_2$$
  where:
  $$H = \begin{bmatrix} -1 & 2 & -1 \\ 2 & -4 & 2 \\ -1 & 2 & -1 \end{bmatrix}, \quad L_1 = \frac{1}{9}\mathbf{1}_{3\times 3}, \quad L_2 = \frac{1}{225}\mathbf{1}_{15\times 15}, \quad \epsilon = 10^{-10}$$
  Smooth regions produce small $|I * H|$ residuals and therefore high distortion cost $\rho$, whereas textured regions receive low $\rho$.
- **The Problem:** If PNG v2 simply sorts pixels by $\rho$ and embeds into the lowest-cost $N$ pixels without STC, embedding modifies $I \to I'$ and alters $|I' * H|$ around the cutoff threshold. On decode, recomputing HILL on the stego image $I'$ produces a slightly shifted rank order and corrupts the extracted bitstream.
- **Evaluated Options:**
  1. *Checkerboard Anchor Invariant HILL:* Restrict embedding to one parity (`(x + y) % 2 == 0`) while computing HILL only from untouched anchor pixels (`(x + y) % 2 == 1`). Simple, but immediately sacrifices **50% of cover capacity** and creates parity asymmetry.
  2. *HILL + Pure-Rust Syndrome-Trellis Codes (Filler, Judas & Fridrich, IEEE T-IFS 2011):* Embed across the `K_scatter`-shuffled pixel sequence using a banded parity-check matrix $H$ built from a small $h \times w$ submatrix $\hat{H}$ (where relative payload $\alpha \approx 1/w$). The **encoder** uses the Viterbi algorithm over the $2^h$-state trellis to pick the stego vector $y$ minimizing $\sum_i \rho_i |x_i - y_i|$ subject to $H \cdot \text{lsb}(y) = m$. Crucially, the **decoder does not need the HILL cost map at all**—it simply multiplies $m = H \cdot \text{lsb}(y)$ in $O(n)$ time!
- **Architectural Resolution:** Implement a single shared pure-Rust STC module (`crates/ribbon-core/src/carrier/stc.rs`) for **PNG v2** (HILL + binary STC at constraint height $h = 7$; ~15 MB forward state table at $n = 10^6$ elements, fast encode, zero capacity loss from checkerboard anchors) and **PNG v3** (HILL + high-efficiency STC at $h = 10$, ~122 MB at $n = 10^6$, or ternary ±1 STC). Note: PNG v2 binary STC flips LSBs (`x ^ 1`) or applies ±1 matching preserving parity (`lsb(x ± 1) == bit`) to avoid PoV bias when flipping a bit.

### Failure Mode 3: JPEG AC Coefficient Shrinkage (`|AC| >= 2` Desync)
- **The Problem:** The initial spec modifies luminance (`Y`) AC coefficients with `|c| >= 2` (preserving `0` and `±1` to protect zero-run Huffman efficiency). However, naive `±1` matching on `c = +2` or `c = -2` can step inward to `+1` or `-1`. On decode, any coefficient that shrank to `±1` disappears from the `|c| >= 2` filter, desynchronizing all subsequent coordinates!
- **UERD Cost Model (Guo et al., IEEE T-IFS 2015):**  
  UERD computes distortion from DCT block energy and quantization step size $q_{ij}$:
  $$\rho_{m,n}^{(i,j)} = \rho_{\text{block}}(m, n) \cdot \rho_{\text{mode}}(i, j)$$
  where $8\times 8$ block energy is smoothed across a $3\times 3$ neighborhood of adjacent blocks so high-energy textured blocks receive lower cost, scaled by quantization step $q_{ij}$.
- **The Resolution (Split Header + Wet-Paper STC Payload):**
  1. **Regions 1 & 2 (Fixed 312-Byte Header):** Embed across `|AC| >= 2` luminance coefficients using a **closed outward-only step** when `|c| == 2`: if parity mismatches on `+2`, step to `+3` (never `+1`); on `-2`, step to `-3` (never `-1`); for `|c| >= 3`, use random `±1` matching (minimum stays `>= 2`). Thus, the set of `|AC| >= 2` coordinates is **100% invariant** between cover and stego images before manifest decryption!
  2. **Region 3 (Payload Stream):** Run **Wet-Paper STC** (using the same shared `carrier/stc.rs`) over the fixed `K_scatter`-shuffled lattice of all 63 luminance AC positions per $8\times 8$ block (`zigzag 1..=63`). Assign wet cost $\rho = +\infty$ to every `0` and `±1` coefficient (plus any header-used positions) and UERD costs to `|AC| >= 2` coefficients. Because wet coefficients are never modified by the Viterbi solver and the decoder reads `lsb(|c|)` across the fixed 63-AC lattice regardless of coefficient magnitude, **zero shrinkage desync can ever occur** and zero-run `0`/`±1` entropy remains untouched.

### Failure Mode 4: Self-Describing `embedding_mode` Dispatch
- Because the encrypted Region 2 Manifest must be read before any manifest fields are known, Regions 1 and 2 must remain **fixed and stage-invariant** per `carrier_type_id` (`0x01` PNG or `0x02` JPEG).
- Dedicate offset `245` (1 byte taken from the 11 `reserved` bytes, leaving `reserved` at `246..256`, 10 bytes) as `embedding_mode`:
  - `0x01` — PNG v1: Keyed `ChaCha20` scattered ±1 LSB matching
  - `0x02` — PNG v2: HILL cost map + Binary STC ($h = 7$)
  - `0x03` — PNG v3: HILL cost map + High-Efficiency STC ($h = 10$ / ternary)
  - `0x11` — Baseline JPEG: UERD cost map + Wet-Paper STC ($h = 7$)
- Total plaintext manifest length remains exactly `256` bytes (`256 + 16` tag = `272` bytes).

---

## 4. Empirical Evaluation & Steganalysis Methodology (`ribbon-eval`)

### A. Fidelity & Perceptual Metrics
- **PSNR (dB):** Computed over R, G, B channels (excluding alpha, which is immutable):
  $$\text{MSE} = \frac{1}{3 W H}\sum_{x,y,c\in\{R,G,B\}} (I_{\text{cover}}(x,y,c) - I_{\text{stego}}(x,y,c))^2, \quad \text{PSNR} = 10 \log_{10}\left(\frac{255^2}{\text{MSE}}\right)$$
  Return `f64::INFINITY` when `MSE == 0.0`.
- **SSIM (0.0–1.0):** Standard Wang et al. (2004) sliding $11 \times 11$ Gaussian window ($\sigma = 1.5$), $C_1 = (0.01 \cdot 255)^2 = 6.5025$, $C_2 = (0.03 \cdot 255)^2 = 58.5225$ on luminance ($Y = 0.299R + 0.587G + 0.114B$) or averaged across RGB channels.

### B. Classical Steganalysis Detectors (Empirical Regression Suite)
Including two classical statistical checks in `ribbon-eval` enables concrete A/B benchmarking across stages (e.g., demonstrating why ±1 LSB matching defeats Chi-Square PoV, and why HILL+STC improves RS margins over unguided scattering):
1. **Chi-Square Pair-of-Values (PoV) Test** (Westfeld & Pfitzmann, 1999): Measures equalization of adjacent value pairs $(2k, 2k+1)$ across channel histograms; reports $p$-value.
2. **RS Steganalysis** (Fridrich, Goljan & Du, 2001): Classifies $2\times 2$ pixel groups into Regular ($R_M, R_{-M}$) and Singular ($S_M, S_{-M}$) under mask $M = [0, 1; 1, 0]$ to estimate hidden LSB density $\hat{p}$.

### C. Stealth Budget Meter Thresholds (UI & CLI)
Replace qualitative meter colors with explicit density thresholds:
- **PNG (`bpp` = total embedded bits / eligible non-transparent pixels):**
  - **Green (Low Distortion):** `< 0.10 bpp`
  - **Yellow (Moderate Density):** `0.10 – 0.25 bpp`
  - **Red (High Statistical Distortion / Over Capacity):** `> 0.25 bpp` (or payload + overhead exceeds 100% capacity)
- **Baseline JPEG (`bpnzAC` = total embedded bits / non-zero luminance AC coefficients):**
  - **Green (Low Distortion):** `< 0.05 bpnzAC`
  - **Yellow (Moderate Density):** `0.05 – 0.15 bpnzAC`
  - **Red (High Statistical Distortion / Over Capacity):** `> 0.15 bpnzAC` (or exceeds wet-paper capacity)

---

## 5. Windows `x86_64` Security, Memory Hygiene & GUI Architecture

1. **`VirtualLock` Working-Set Scoping:** Windows enforces a strict per-process minimum working-set quota. Lock **only** small, fixed-size key material (`RootKey`, `MasterKey`, `K_scatter`, `K_manifest`, `K_payload_outer`, `K_payload_inner`) via `windows_sys::Win32::System::Memory::VirtualLock` (feature `Win32_System_Memory`). Never `VirtualLock` the 128 MiB Argon2id memory arena or full payload/image buffers, and treat `VirtualLock` failure as non-fatal best-effort.
2. **Atomic Disk Writes:** Use `tempfile::NamedTempFile::new_in(output_dir)` followed by `persist(target_path)` so writes remain on the same NTFS volume and replace the target atomically without leaving partial plaintext on disk if interrupted.
3. **Strict Windows Filename Sanitization:** Beyond stripping POSIX `/` and Windows `\` path components (to defeat `../../evil.exe` and drive-letter prefixes like `C:`), the extractor must:
   - Strip ASCII control characters (`0x00..=0x1F`) and NTFS forbidden characters (`< > : " / \ | ? *`, which also neutralizes NTFS Alternate Data Streams such as `file.txt:stream`).
   - Trim trailing spaces and periods (`.`, ` `) rejected/stripped silently by Win32 paths.
   - Reject or prefix Windows reserved DOS device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`, case-insensitive, both bare and before a dot like `NUL.txt`).
   - Fall back to `"extracted_payload.bin"` if the sanitized basename is empty.
4. **Slint `1.19` Threading & Rendering:**
   - Argon2id (~250 ms), HILL+STC (tens to hundreds of ms), and `oxipng` (hundreds of ms to seconds) must run off the GUI thread via `std::thread::spawn` and marshal progress/completion callbacks back via `slint::invoke_from_event_loop`.
   - Explicitly select the **Skia** or **FemtoVG** renderer backend in `apps/ribbon-ui` so `backdrop-blur` renders properly on Windows.

---

## 6. Traceability: Updates Applied to `PROJECT-SPECS.md`

| Finding | Updated Section(s) in `PROJECT-SPECS.md` |
| --- | --- |
| Pinned `secrecy` `0.10.3`, added `chacha20` `0.10.2`, `getrandom` `0.4.4`, `tempfile` `3.27.0`, `windows-sys` `0.101.0`, noted `oxipng`/`slint` renderer specifics | Section 2 (Verified Dependency Stack) |
| Added shared `carrier/stc.rs` and `docs/RESEARCH.md` | Section 3 (Workspace Architecture) |
| Pinned all 5 BLAKE3 contexts, `carrier_type_id` enum, and deterministic `ChaCha20` Fisher-Yates shuffle | Section 4 (Cryptographic Architecture) |
| Replaced texture-ranked Region 1 with modification-invariant geometry ordering; added `embedding_mode` at offset `245` (shrinking `reserved` to `10` bytes) & zero-padding checks | Section 5 (Versioned Binary Format & Serialization) |
| Added HILL + Binary STC ($h=7$) for PNG v2, $h=10$ STC for PNG v3, all 8 `oxipng` preservation options, and JPEG outward-only header + UERD Wet-Paper STC | Section 7 (Independent Carrier Engines) & Section 8 (Pipeline) |
| Added Chi-Square PoV & RS Steganalysis checks and Windows device-name/ADS test coverage | Section 9 (`ribbon-eval`) |
| Scoped `VirtualLock`, added `tempfile` atomic persist, and codified full Windows filename sanitization rules | Section 10 (Memory Hygiene & Release Hardening) |
| Added quantitative `bpp`/`bpnzAC` Stealth Budget Meter thresholds and Skia/FemtoVG renderer note | Section 11 (Native Windows GUI) |
| Aligned Phase 5 (`carrier/stc.rs` + PNG v2 + JPEG) and Phase 6 (PNG v3 + `aegis` + OpenZL) | Section 12 (Phased Implementation Roadmap) |

---

## 7. Comparative Ecosystem Research (Steganography & Portable Vault Apps)

To inform Alpha 2+ UX, portability, and threat-model polish without sacrificing mathematical rigor, we studied comparable steganography utilities (**OpenStego**, **OpenPuff**, **SilentEye**, **Steghide**) and portable desktop security/vault tools (**Picocrypt**, **Cryptomator**, **VeraCrypt**, **KeePassXC**).

### A. Feature, Runtime & UX Comparison Matrix

| Application | Mental Model | Portability & Runtime | Multi-File Handling | Deniability / Anti-Probing | Statistical / Crypto Rigor | Primary UX Strengths & Pain Points |
| --- | --- | --- | --- | --- | --- | --- |
| **OpenStego** | Wizard / Basic Tabs | Java GUI (`JRE` required) | Single carrier + single payload per run | None | Basic Java crypto; classic LSB vulnerable to Chi-Square PoV | Very approachable tabs, but heavy JRE runtime and no distortion telemetry |
| **OpenPuff** | Technical Wizard ("Cockpit") | Portable Windows native | Multi-carrier **chaining** (splits 1 stream across N carriers) | Decoy/nested payloads via alternate passwords | CSPRNG data whitening + 16-cipher cascade; strong PoV resistance | Strong security features, but intimidating 3-password technical cockpit UX |
| **SilentEye** | Qt Media Preview | Cross-platform desktop (`Qt`) | Single carrier + single payload | None | Spatial LSB (`BMP`/`PNG`/`JPG`/`WAV`); weak-to-moderate resistance | Friendly drag-and-preview GUI, lacks modern adaptive cost coding (HILL/STC) |
| **Steghide** | Classic UNIX CLI | Lightweight native CLI | 1-to-1 per run (scriptable) | None | Graph-theoretic LSB / DCT matching + AES-256 + compression | Fast scriptable CLI, steep syntax for casual desktop users |
| **Picocrypt** *(NG)* | Stateless "Drop & Lock Box" (`.pcv`) | Single ~3 MB portable `.exe` (no install) | Bundles dropped files/folders before sealing | Simple standalone archive (no decoy) | Argon2id + XChaCha20 + optional cascade + Reed-Solomon | **Gold standard for zero-install Windows drop-and-go UX** |
| **Cryptomator** | Mounted Virtual Safe (`Drive`) | Desktop app + Java + OS FUSE/WebDAV | Live transparent directory tree | Filename & directory structure obfuscation | Per-file AES-GCM + master key | Seamless daily editing via mounted drive, **requires driver/FUSE & install** |
| **VeraCrypt** | Encrypted Disk Container | Portable mode (needs driver/admin on Windows) | Full filesystem inside container | Outer decoy volume + hidden volume (strict write caveats) | Audited AES/Serpent/Twofish XTS + PIM | Canonical plausible-deniability pattern, heavy admin/driver footprint |
| **KeePassXC** | Local Secret Safe (`.kdbx`) | Portable via adjacent `.ini` sentinel (no Registry/AppData) | Structured tree + entries + attachments | Minimal metadata exposure | Argon2id + ChaCha20/AES + memory wipe | **Best-in-class auto-lock (idle/minimize/screen-lock) & clipboard auto-clear** |

### B. Key Design Takeaways for Flower Ribbon

- **Adopt:**
  1. **Picocrypt's Frictionless Drop-and-Go Flow:** Single portable executable, zero admin rights, zero installer, immediate drag-and-drop entry.
  2. **KeePassXC's Portable & RAM Hygiene Discipline:** Optional local-folder settings sentinel (`ribbon-settings.json` beside `.exe`, never Registry/`%AppData%`), auto-lock on idle or window minimize, and automatic timed clipboard clearing.
  3. **Cryptomator's Clarity After Unlock:** Once authenticated, display contained files in a structured, inspectable in-memory **File Manager** rather than blindingly dumping raw files to disk first.
  4. **OpenPuff's Anti-Steganalysis & VeraCrypt's Zero-Oracle Principles:** Keep HILL/UERD+STC distortion minimization and constant-length zero-plaintext manifests, while never revealing pre-auth whether an image holds hidden data (Clean-Image Uniform Password Prompt).
- **Avoid:**
  - **OpenPuff's Overwhelming Cockpit:** Never expose 3 mandatory password slots or dense crypto switches on the first screen — keep defaults clean and hide advanced options cleanly in `Settings`.
  - **Runtime & Driver Bloat:** No Java runtime (OpenStego/Cryptomator), no FUSE/WebDAV kernel drivers (Cryptomator/VeraCrypt), and no unguided raw LSB overwrite (OpenStego/SilentEye).

---

## 8. Flower Ribbon Personal Brand Identity (`PastelSalt`) & Original UI/UX Proposals

Almost all security and steganography tools share one visual trope: dark monospace terminals, harsh neon green highlights, warning triangles, or cold metallic padlocks. **Flower Ribbon** (`PastelSalt`) deliberately flips that expectation through a **tactile stationery & ribbon-wrapped keepsake** aesthetic paired with a rigorous Rust/cryptographic core:

- **Brand Pillars:**
  1. **Soft Outside, Steel Core:** Warm porcelain/pastel surfaces, botanical vector petals, and calm micro-motion wrapping Argon2id (`128 MiB`), `BLAKE3`, `XChaCha20-Poly1305`, and HILL/UERD Syndrome-Trellis Codes.
  2. **Honest Precision Over Mysticism:** Never use vague "military-grade hacker" labels; pair friendly stationery metaphors with real numbers (`bpp`, `bpnzAC`, `PSNR`, `SSIM`, `RS rate`).
  3. **Clean-State Composure:** Even when rejecting tampered or clean cover images under anti-probing rules, keep error states calm, uniform, and zero-oracle.

### Original UI/UX Proposals (`UX-1` through `UX-8`)

| ID | Proposal | Concrete UI/UX Design | Target Fit |
| --- | --- | --- | --- |
| **`UX-1`** | **"Ribbon-Wrap" Keepsake Card & Tactile Unlock** | Locked containers render the image inside a frosted glass keepsake card tied with a diagonal SVG ribbon badge. Entering the passphrase smoothly transitions the ribbon untying into the Vault File Manager; failed or clean-image unlocks perform a subtle horizontal card shake + uniform calm error. | Alpha 2 (`Workstream E`) |
| **`UX-2`** | **Smart "Drop Anywhere" Zone + Quick Role Pill** | Dropping any PNG/JPEG anywhere on the window routes contextually: Vault tab arms it for unlock; Hide tab displays an inline `"Use as Cover"` / `"Add to Secret Vault"` chip when ambiguous. | Alpha 2 (`Workstream B/E`) |
| **`UX-3`** | **Signature Bloom Capacity Gauge** | Pairs the quantitative Stealth Budget bar (`bpp` / `bpnzAC`) with a custom 4-petal `FlowerMark` state icon (`Blooming` Green `< 0.10 bpp`, `Folded` Yellow `0.10–0.25 bpp`, `Wilted` Red `> 0.25 bpp`) and plain-English coaching tooltips. | Alpha 2 (`Workstream E`) |
| **`UX-4`** | **In-RAM "Keepsake Drawer" Quick-Look + 15s Clipboard Auto-Clear** | Inside the unlocked File Manager, small UTF-8 notes and PNGs open in a slide-in `Zeroizing` RAM drawer. Copying secret text triggers a live **15-second clipboard auto-clear countdown** pill inspired by KeePassXC. | Alpha 2 (`Opt-2` + hygiene) |
| **`UX-5`** | **Interactive "Paper & Ink" Theme Studio Preview** | Settings includes a live miniature preview card updating in real time as the user picks Theme Preset (`Sakura`, `Lavender`, `Matcha`, `Midnight Petal`), Accent Swatch, Canvas Background Pattern, or Card Glassiness/Softness. | Alpha 2 (`Workstream E`) |
| **`UX-6`** | **Portable Status Pill & Minimize-to-Lock Guard** | Sidebar footer shows an honest `Portable • RAM Only` (or `Portable • Local JSON`) pill. Settings adds an opt-in **"Auto-lock when minimized"** switch alongside the idle wipe timer (`Opt-3`) and `Ctrl+L`. | Alpha 2 (`Workstream A` + `Opt-3`) |
| **`UX-7`** | **Amplified Pixel-Difference Heatmap (`Analyze` Tab)** | Computes an in-memory `|cover - stego| × 128` pastel-rose diff map beside Cover/Stego previews so users visually witness `PNG v1` uniform random scatter vs. `PNG v2/v3` HILL edge/texture hugging. | Alpha 2 / Alpha 3 (`Analyze` Tab) |
| **`UX-8`** | **Offline Cozy Word-Ribbon Passphrase Generator** | Compact diceware-style generator embedded directly beside the Hide passphrase bar using an offline `1,024`-word botanical/stationery list sampled strictly via OS `getrandom` (`4` words = `40` bits / `5` words = `50` bits entropy, zero network calls). | Alpha 2 / Alpha 3 (`Hide` Tab) |
