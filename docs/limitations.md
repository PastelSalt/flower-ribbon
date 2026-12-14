# Flower Ribbon — Documented Limitations & Supported Formats

> **Status:** Phase 0 Baseline  
> **Primary References:** [`PROJECT-SPECS.md`](../PROJECT-SPECS.md) (Sections 7, 13)

---

## 1. Supported vs. Rejected Image Variants

Every unsupported format is **explicitly detected and rejected** with a clear typed error before any embedding or modification occurs:

| Format | Variant Details | Status | Behavior |
| --- | --- | --- | --- |
| **PNG** | 8-bit/channel RGB (`ColorType::Rgb`, non-interlaced) | **Supported (v1.0)** | Embeds in R, G, B channels. |
| **PNG** | 8-bit/channel RGBA (`ColorType::Rgba`, non-interlaced) | **Supported (v1.0)** | Embeds in R, G, B only where `alpha != 0`; alpha channel untouched. |
| **PNG** | Indexed / palette (`ColorType::Indexed`) | **Rejected** | Explicit typed error (palette indices cannot accept ±1 LSB matching safely). |
| **PNG** | Grayscale / Grayscale+Alpha | **Rejected (v1.0)** | Explicit typed error. |
| **PNG** | 16-bit/channel PNG | **Rejected (v1.0)** | Explicit typed error. |
| **PNG** | Adam7 Interlaced PNG | **Rejected (v1.0)** | Explicit typed error. |
| **PNG** | Animated PNG (APNG with `acTL` chunk) | **Rejected (v1.0)** | Explicit typed error via `animation_control` check. |
| **JPEG** | Baseline DCT (`SOF0`) | **Planned (Phase 5)** | Luminance (`Y`) AC coefficients via `dct-io` + Wet-Paper STC. |
| **JPEG** | Progressive (`SOF2`) / Arithmetic / Lossless | **Rejected** | Explicit typed error. |

---

## 2. Operational & Technical Limitations

1. **Channel Fragility (No Lossy Re-Encoding Survival):**
   - Messaging apps and social platforms (WhatsApp, Messenger, Discord image compression, X/Instagram) re-encode uploaded images, destroying embedded bitstreams.
   - Stego PNG/JPEG files must always be transferred as **unmodified files/documents** (e.g., archive, document upload, direct file transfer).
2. **Known-Original Diff Attack:**
   - Anyone possessing the exact original cover image can compute `cover ^ stego` to pinpoint every altered pixel or DCT coefficient. Always use unique, unpublished covers.
3. **Capacity vs. Stealth Physics:**
   - Fixed overhead (`40`B bootstrap + `272`B encrypted manifest = `2,496` bits) means tiny icons lack capacity, while cramming large payloads into small covers pushes `bpp > 0.25` (Red tier) and creates measurable statistical distortion regardless of Zstd compression.
4. **Memory Hygiene Caveats on Windows:**
   - `zeroize` (`1.9.2`) wipes application-owned buffers on drop and best-effort `VirtualLock` locks small key structs, but OS pagefiles (for non-locked buffers), crash dumps, hibernation files, and Slint/Win32 UI text-input buffers can still retain transient copies.
5. **Empirical Stealth Only:**
   - Passing `binwalk`, `exiftool`, Chi-Square PoV, and RS checks demonstrates clean structural and first/second-order hygiene—not mathematical undetectability against modern ML steganalysis.
