# Flower Ribbon — Documented Limitations & Supported Formats

> **Status:** `v1.2.0` Supported Carrier Matrix  
> **Primary References:** [`PROJECT-SPECS.md`](../PROJECT-SPECS.md) (Sections 7, 13), [`docs/RESEARCH.md`](./RESEARCH.md)

---

## 1. Supported vs. Rejected Image Variants

Every unsupported format is **explicitly detected and rejected** with a clear typed error before any embedding or modification occurs:

| Format | Variant Details | Status | Behavior |
| --- | --- | --- | --- |
| **PNG** | 8-bit/channel RGB (`ColorType::Rgb`, non-interlaced) | **Supported (`v1`–`v4`, Dual, Overflow)** | Embeds in R, G, B (`v1` `±1 LSB`, `v2`/`v3` HILL+STC, `v4` Ternary `±1` STC, opt-in `Dual-Ribbon`, or `AppendedTail`). |
| **PNG** | 8-bit/channel RGBA (`ColorType::Rgba`, non-interlaced) | **Supported (`v1`–`v4`, Dual, Overflow)** | Embeds in R, G, B only where `alpha != 0`; alpha channel untouched. |
| **PNG** | Indexed / palette (`ColorType::Indexed`) | **Rejected** | Explicit typed error (`UnsupportedCarrier`). |
| **PNG** | Grayscale / Grayscale+Alpha / 16-bit | **Rejected** | Explicit typed error (`UnsupportedCarrier`). |
| **PNG** | Adam7 Interlaced / Animated APNG (`acTL`) | **Rejected** | Explicit typed error (`UnsupportedCarrier`). |
| **JPEG** | Baseline DCT (`SOF0` / `SOF1`) | **Supported (`UERD + STC h=7`, Overflow)** | Luminance (`Y`) AC coefficients (`|AC| >= 2` dry set via `dct-io`, `APP`/`EXIF` preserved) or `AppendedTail`. |
| **JPEG** | Progressive (`SOF2`) / Arithmetic / Lossless | **Rejected** | Explicit typed error (`UnsupportedCarrier`). |

---

## 2. Operational & Technical Limitations

1. **Channel Fragility (No Lossy Re-Encoding Survival):**
   - Messaging apps and social platforms (WhatsApp, Messenger, Discord image compression, X/Instagram) re-encode uploaded images, stripping trailing tails and destroying embedded bitstreams.
   - Stego PNG/JPEG files must always be transferred as **unmodified files/documents** (e.g., archive, document upload, direct file transfer).
2. **Overflow Mode (`AppendedTail = 0x20`) Visibility Trade-Off:**
   - Single-vault overflow allows arbitrarily large encrypted payloads (limited only by system memory) whenever the cover fits the `312`-byte (`2,496`-bit) Region 1+2 header, but the appended ciphertext visibly enlarges file size and sits after `IEND`/`EOI`.
   - `Dual-Ribbon` remains strictly pixel-capacity-bounded because Hidden Vault B relies on in-pixel wet-paper STC channels.
3. **Known-Original Diff Attack:**
   - Anyone possessing the exact original cover image can compute `cover ^ stego` to pinpoint every altered pixel or DCT coefficient. Always use unique, unpublished covers.
4. **Memory Hygiene Caveats on Windows:**
   - `zeroize` (`1.9.2`) wipes application-owned buffers on drop and best-effort `VirtualLock` locks small key structs, while OS pagefiles, crash dumps, hibernation files, and WebView2/Win32 UI text-input buffers can retain transient copies.
5. **Empirical Stealth Only:**
   - Passing `binwalk`, `exiftool`, Chi-Square PoV, and RS checks demonstrates clean structural and first/second-order hygiene—not mathematical undetectability against modern ML steganalysis.
6. **Zero-Install Portable Contract:**
   - Distributed as a static-CRT portable `.zip` with no Registry or `%AppData%` writes of its own (Windows file dialogs may still record recent folders and files); optional `ribbon-settings.json` lives strictly alongside the executable.

## Input size and output safety (v1.1)

- Carrier images larger than 100 megapixels, or wider or taller than 32,768 px, are rejected from the header before any pixel or coefficient buffer is allocated. JPEG must be 8-bit with sampling factors 1 to 4.
- Output files are never replaced unless the caller opts in (`--force` on the CLI). The cover image is never replaced, even with `--force`.
- The 128 MiB Argon2id working memory is wiped after key derivation. Process memory can still be captured while a key is live, and the OS may page unlocked memory to disk.
- JPEG capacity is reported as 33 % of the nominal dry-coefficient count, because wet-paper STC cannot fill more (measured 37 to 57 %). Use `--allow-overflow` for larger payloads.
- `png-v2`, `png-v3`, `png-v4` and Dual-Ribbon accept covers up to 16 megapixels (about 100 bytes of RAM per pixel); use `png-v1` for larger covers.
- PNG output keeps the cover's `iCCP`, `sRGB`, `gAMA`, `cHRM` and `pHYs` chunks (`--strip-metadata` drops them) and always drops text, time, EXIF and `tRNS` chunks.
