# Flower Ribbon — Threat Model

> **Status:** `v1.0.0` Release Security Model  
> **Scope:** Protected assets, realistic adversary capabilities, concrete mitigations, and explicit non-goals.

---

## 1. Protected Assets

1. **Payload Confidentiality & Authenticity:** Secret file contents, multi-file `RibbonVault` directory structure & optional timestamps, uncompressed size, compression choice, cipher suite (`cipher_suite_id`), and original filenames.
2. **User Passphrase & Derived Keys:** Password input, `RootKey`, `HiddenKeys` (when opt-in Dual-Ribbon is enabled), `MasterKey`, `K_scatter`, `K_manifest`, and `K_payload_*`.
3. **Host Filesystem & Memory Hygiene:** Destination directories must never suffer path traversal, NTFS Alternate Data Stream (ADS) writes, Windows DOS device overwrites, or partial plaintext leaks on failed decodes.

---

## 2. Adversary Profiles & Mitigations

| Adversary | Attack Vector | Concrete Mitigation in Flower Ribbon |
| --- | --- | --- |
| **Passive / Casual Inspector** | Runs `file`, `binwalk`, `exiftool`, pokes untouched images, or inspects standard stego outputs. | Zero magic headers in any mode (`PngV1Lsb`–`PngV4TernaryStc`, `JpegUerdStc7`, and `AppendedTail`). Untouched images fail uniformly after the same Argon2id evaluation (`Clean-Image Uniform Prompt`); opt-in `Discreet Viewer Mode` hides stego branding across all 5 GUI tabs. *(Note: `Overflow Mode / AppendedTail` appends after `IEND`/`EOI` and is **explicitly non-covert against file-size inspection**.)* |
| **Classical Statistical Analyst** | Chi-Square Pair-of-Values (`PoV`) or RS Steganalysis on spatial/DCT coefficients. | `±1` LSB matching (`png-v1`), `O(1)` `f32` HILL + Binary/Ternary STC (`png-v2`/`v3`/`v4`), and JPEG `UERD + Wet-Paper STC` (`|AC| >= 2`, zero `0/±1` shrinkage); Stealth Budget Meter warns before dense `Yellow`/`Red` tiers. |
| **Active Tamperer** | Flips bits in pixels/DCT/`AppendedTail`, truncates/appends bytes, swaps carriers, or replays headers. | Manifest AAD binds `salt[0..16] \|\| carrier_type_id`; Payload AAD binds `manifest_aead_tag[0..16] \|\| format_version_le[0..2]`; `AppendedTail` enforces exact `tail.len() == payload_cipher_len`. Any tamper fails AEAD verification with uniform `AuthenticationFailed` and writes zero files. |
| **Offline Brute-Forcer** | Guesses weak passwords against extracted Region 1 + Region 2 bits. | Argon2id (`128 MiB`, `t=3`, `p=4`) raises per-guess memory-hard cost; offline Word-Ribbon generator promotes high-entropy passphrases; per-file `MasterKey` isolates ciphertexts; GUI adds exponential fail-streak cooldown & idle/minimize auto-lock. |
| **Malicious Payload Crafter** | Embeds `../../evil.exe`, `NUL.txt`, `foo:ads`, or a Zstd bomb (`payload_raw_len = 100 GiB`). | Strict Windows basename sanitization (`sanitize.rs`), pre-decode `max_decompressed_bytes` caps (`256 MiB` default, `16..=4096 MiB` configurable in GUI; strict `0` enforcement on Zstd bombs), and bounded streaming decompression. |
| **Compulsion Over Harmless Cover** | Coerces user to reveal an embedded vault (when `Dual-Ribbon` was explicitly used). | Optional `Dual-Ribbon` (`hide-dual` CLI / **Optional: Decoy Vault** toggle, PNG only) pairs outer Password A (`±1 LSB`) with inner Password B (`HiddenKeys` + wet-paper HILL/STC over unmodified pixels) sharing one Argon2id verification pass. |

---

## 3. Explicit Non-Goals & Out-of-Scope Threats

- **File-Size Covertness in Overflow Mode (`AppendedTail = 0x20`):** Attaching large files (e.g. a 100 MiB video inside a 5 MiB photo) makes total file size obviously inflated and reveals trailing encrypted bytes after `IEND`/`EOI` upon structural inspection, even though zero plaintext headers exist and only Flower Ribbon with the exact passphrase can decrypt it.
- **Known-Original Cover Comparison:** If an adversary holds the exact original cover image, pixel/coefficient differencing trivially reveals modified coordinates. Never reuse published/public cover images.
- **Modern Deep-Learning Steganalysis:** Resistance to classical PoV/RS checks does not prove undetectability against trained CNN/SRM ML detectors, especially at high embedding rates.
- **Compromised Endpoint / OS Forensics:** Keyloggers, active screen capture, Windows crash dumps, hibernation files (`hiberfil.sys`), and third-party GUI/input-method text buffers remain outside application control (`zeroize` + `VirtualLock` only reduce application-owned RAM exposure).

## Windows recent-file records (v1.1)

The app itself writes nothing to the Registry or `%AppData%`. The Windows common file dialogs it
opens, however, can record the folders and file names a user picks (the "Recent" list and the
`ComDlg32` most-recently-used keys under `HKCU`). An examiner of the host could therefore see which
cover images and containers were chosen, and the default save names. Discreet mode uses neutral
default names but cannot stop the operating system recording a picked file. Treat the host account
as part of the trust boundary, and clear Recent items yourself when that matters.
