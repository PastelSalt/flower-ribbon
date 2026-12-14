# Flower Ribbon — Threat Model

> **Status:** Phase 0 Baseline  
> **Scope:** Security goals, realistic adversary capabilities, engineering mitigations, and explicit non-goals for Flower Ribbon.

---

## 1. Protected Assets

1. **Payload Confidentiality & Authenticity:** Secret file contents, uncompressed size, compression choice, cipher suite choice (`cipher_suite_id`), and original filename.
2. **User Passphrase & Derived Keys:** Password input, `RootKey`, `MasterKey`, `K_scatter`, `K_manifest`, and `K_payload_*`.
3. **Host Filesystem Integrity:** Destination directories must never suffer path traversal, NTFS Alternate Data Stream (ADS) writes, Windows DOS device overwrites, or partial plaintext leaks on failed decodes.

---

## 2. Adversary Profiles & Mitigations

| Adversary | Attack Vector | Concrete Mitigation in Flower Ribbon |
| --- | --- | --- |
| **Passive Inspector** | Runs `file`, `binwalk`, `exiftool`, or inspects trailing EOF bytes / chunk headers for signatures. | Zero magic headers, zero EOF appends, zero EXIF/tEXt smuggling. Region 1 (`40`B) is uniform CSPRNG noise; Regions 2 & 3 are ciphertext scattered with `ChaCha20(K_scatter)`. |
| **Classical Statistical Analyst** | Chi-Square Pair-of-Values (`PoV`) or RS Steganalysis on LSB planes. | ±1 LSB matching (PNG v1) removes PoV asymmetry; HILL + STC (PNG v2) and UERD + Wet-Paper STC (JPEG) push edits into high-complexity regions; Stealth Budget Meter warns above `0.10`/`0.25 bpp`. |
| **Active Tamperer** | Flips bits, truncates file, swaps carrier format, or replays headers across files. | Manifest AAD binds `salt[0..16] \|\| carrier_type_id`; Payload AAD binds `manifest_aead_tag[0..16] \|\| format_version_le[0..2]`. Any tamper fails AEAD verification with a uniform `AuthenticationFailed` error and writes zero files. |
| **Offline Brute-Forcer** | Guesses weak passwords against extracted Region 1 + Region 2 bits. | Argon2id (`128 MiB`, `t=3`, `p=4`) raises per-guess memory-hard cost; per-file `MasterKey` prevents multi-file key reuse. |
| **Malicious Payload Crafter** | Embeds `../../evil.exe`, `NUL.txt`, `foo:ads`, or a Zstd decompression bomb (`payload_raw_len = 100 GiB` or crafted stream). | Strict Windows basename sanitization (`sanitize.rs`), pre-decode `max_decompressed_bytes` cap (`256 MiB` default), and hard byte-limit Zstd reader aborting before memory exhaustion. |

---

## 3. Explicit Non-Goals & Out-of-Scope Threats

- **Known-Original Cover Comparison:** If an adversary holds the exact original cover image, pixel/coefficient differencing trivially reveals modified coordinates. Users must never reuse published/public cover images.
- **Modern Deep-Learning Steganalysis:** Resistance to classical PoV/RS checks does not prove undetectability against trained CNN/SRM ML detectors, especially at high embedding rates.
- **Compromised Endpoint / OS Forensics:** Keyloggers, active screen capture, Windows crash dumps, hibernation files (`hiberfil.sys`), and third-party GUI/input-method text buffers are outside application control (`zeroize` + `VirtualLock` only reduce exposure in application-owned RAM).
- **Deniable Existence Under Compulsion:** Flower Ribbon is an engineering showcase, not an enterprise vault or commercial OPSEC/anti-forensics suite.
