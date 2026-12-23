<div align="center">

<a href="https://flower-ribbon.vercel.app/"><img src="docs/images/banner.png" alt="Flower Ribbon: lock your files with a password and tuck them inside a photo" width="100%"></a>

# Flower Ribbon · 花リボン

**🎀 Hide private files inside an ordinary photo, locked with a password.**<br>
ふつうの写真に、秘密のファイルを。<br>
<sub>By Moeko Works</sub>

[![Download for Windows](https://img.shields.io/badge/download-v1.2.0%20for%20Windows-8e2a24?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/PastelSalt/flower-ribbon/releases/download/v1.2.0/flower-ribbon-v1.2.0-win64-portable.zip)
[![Website](https://img.shields.io/badge/website-flower--ribbon.vercel.app-e3b23c?style=for-the-badge&logo=vercel&logoColor=white)](https://flower-ribbon.vercel.app/)

[![Latest release](https://img.shields.io/github/v/release/PastelSalt/flower-ribbon)](https://github.com/PastelSalt/flower-ribbon/releases)
![Rust 2024](https://img.shields.io/badge/Rust-2024-b7410e?logo=rust&logoColor=white)
![Tauri 2](https://img.shields.io/badge/Tauri-2-24c8db?logo=tauri&logoColor=white)
![Offline](https://img.shields.io/badge/works-offline-8fae7a)
[![Licence: MIT or Apache 2.0](https://img.shields.io/badge/licence-MIT%20or%20Apache--2.0-3e4a89)](#licence)
![Maintenance mode](https://img.shields.io/badge/status-maintenance%20mode-c96f5b)

[Download](#download) · [Screenshots](#screenshots) · [Features](#features) · [Limits to know](#limits-to-know) · [How it works](#how-it-works) · [Command line](#command-line) · [Build](#build-and-check) · [Documents](#documents)

</div>

---

## About

Flower Ribbon is a small Windows app for keeping files private in plain sight. Choose a photo, add your files, set a password. You get a photo that looks the same and carries the files, encrypted. Open it again with the password whenever you like.

It works offline, needs no installer and no account, and sends nothing anywhere. It is also a workbench for studying steganography, with quality and detection measurements built in.

> **Maintenance mode.** Flower Ribbon is feature-complete. Expect security fixes, bug fixes and compatibility updates. The file format (`FORMAT_VERSION = 1`) is frozen, so photos made with any release keep opening. Issues are welcome; new features are unlikely.

## Download

1. Get **[the portable zip](https://github.com/PastelSalt/flower-ribbon/releases/latest)** from the latest release.
2. Compare its SHA-256 hash with `SHA256SUMS.txt` on the release page:

   ```powershell
   Get-FileHash .\flower-ribbon-v1.2.0-win64-portable.zip
   ```

3. Unzip it anywhere and run `Flower Ribbon.exe`.

Needs Windows 10 or 11, 64-bit, with the Microsoft WebView2 runtime (already on Windows 11 and most updated Windows 10 PCs). The program is not code-signed, so SmartScreen may ask for confirmation.

## Screenshots

| 1. Choose what to hide | 2. Set a password |
|---|---|
| <img src="docs/images/hide-files.png" alt="The Hide wizard: adding files to hide inside a photo"> | <img src="docs/images/hide-password.png" alt="The Hide wizard: choosing a password"> |

| Open a photo | Midnight Tea theme |
|---|---|
| <img src="docs/images/open-sample.png" alt="Opening a photo and seeing the files inside it"> | <img src="docs/images/home-midnight.png" alt="The home page in the dark Midnight Tea theme"> |

## Features

- 🔐 **Strong encryption.** Argon2id for the password, XChaCha20-Poly1305 for the data, BLAKE3 for key derivation.
- 🖼️ **PNG and JPEG covers.** Adaptive embedding (HILL costs with syndrome-trellis codes, UERD for JPEG) keeps changes where they are harder to notice.
- 📦 **Many files at once,** compressed with Zstandard when that helps.
- 🎀 **Optional decoy vault** (PNG only, off by default): one password opens harmless files, another opens the real ones.
- 📏 **Overflow mode** for files bigger than the photo can hold. The file grows visibly, and the app says so.
- 📊 **Photo lab** with PSNR, SSIM, chi-square and RS measurements.
- 🕶️ **Discreet mode** that hides steganography wording on screen.
- 🎨 **Looks:** six themes, seven accents, patterns, text size and high contrast.
- ❔ **Help on every page,** plus a Technical details section that explains the whole pipeline.

## Limits to know

Please read these before trusting it with anything important.

- **There is no password recovery.** Lose the password and the files are gone.
- **Send the photo as a file.** Messaging apps and social sites re-encode pictures, which destroys what is hidden.
- **It is not proof against experts.** Passing classic statistical tests does not make a photo undetectable to modern machine-learning analysis.
- **Do not reuse a public photo.** Anyone with the original can compare the two and see that it changed.
- **Your computer is part of the trust boundary.** Keyloggers, crash dumps and Windows' recent-file lists are outside the app's control.

The full list is in [docs/limitations.md](docs/limitations.md) and [docs/threat-model.md](docs/threat-model.md).

## How it works

```mermaid
flowchart LR
  files["Your files"] --> pack["Bundle and compress"]
  pass["Password"] --> key["Argon2id key"]
  pack --> enc["Encrypt"]
  key --> enc
  enc --> embed["Hide in the pixels<br/>or JPEG coefficients"]
  photo["Cover photo"] --> embed
  embed --> out["A photo that looks the same"]
```

The code is a Cargo workspace: a core library, the desktop app (`apps/ribbon-app`, Tauri 2), a command-line tool and an evaluation crate. See [docs/architecture.md](docs/architecture.md).

**Supported images:** 8-bit non-interlaced RGB and RGBA PNGs, and baseline JPEGs. Indexed, grayscale, 16-bit, interlaced and animated PNGs, and progressive or arithmetic JPEGs, are refused with a clear message.

## Command line

```powershell
# What fits in this cover?
cargo run -p ribbon-cli -- inspect --cover cover.png --payload secret.txt

# Hide, list and extract
cargo run -p ribbon-cli -- hide --cover cover.png --payload secret1.txt --payload secret2.png --out stego.png --mode png-v4
cargo run -p ribbon-cli -- ls --stego stego.png --json
cargo run -p ribbon-cli -- extract --stego stego.png --out-dir .\extracted --only secret1.txt
```

<details>
<summary><b>More commands, passphrases, exit codes and limits</b></summary>

```powershell
cargo run -p ribbon-cli -- hide --cover cover.jpg --payload large_video.mp4 --out stego.jpg --allow-overflow
cargo run -p ribbon-cli -- hide --cover cover.jpg --payload-dir .\secrets --out stego.jpg
cargo run -p ribbon-cli -- hide-dual --cover cover.png --decoy-payload decoy.txt --hidden-payload secret.txt --out dual.png --mode png-v4
cargo run -p ribbon-cli -- eval --cover samples\sample-1.png --payload samples\payload\艦上LOYALTY.txt --mode png-v2 --json
```

Existing output files are never replaced unless you pass `--force` (`hide`, `hide-dual`, `extract`), and the cover itself is never replaced.

**Passphrases:** every command reads `--password-env` or `--password-file` the same way: the whole value minus one trailing newline, no other trimming. `--allow-overflow` is rejected by `hide-dual` and `eval`.

**Exit codes:** `0` success, `2` usage error or bad or missing passphrase, `3` wrong passphrase or corrupted data (one code on purpose, so it is not an oracle), `4` unsupported carrier, `5` payload does not fit, `6` file read or write failure, `7` refused to overwrite, `1` anything else.

**JSON output (`--json`):** every object has `schema_version` (currently `1`) and uses stable mode names such as `png-v2`, `png-v4`, `jpeg-uerd` and `appended-tail`. A breaking change bumps `schema_version`.

**Metadata and size:** PNG output keeps the cover's colour chunks (`--strip-metadata` drops them). JPEG capacity is what wet-paper STC can really fill, about a third of the nominal figure. `png-v2`, `v3` and `v4` accept covers up to 16 megapixels.

</details>

## Build and check

Needs Rust 1.88 or newer and the Visual Studio C++ Build Tools with a Windows SDK.

```powershell
# Run the app
cargo run -p ribbon-app

# Full quality gate: check, clippy with warnings as errors, release guard, tests
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\check.ps1

# Build the portable zip and SHA256SUMS.txt into dist\
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\package-portable.ps1
```

<details>
<summary><b>Experimental features and test notes</b></summary>

```powershell
# Opt-in experimental randomized cipher cascade (AEGIS-256 and XChaCha20)
cargo test --workspace --features experimental-cascade
cargo run -p ribbon-cli --features experimental-cascade -- hide --cover cover.png --payload secret.txt --out stego.png --experimental-cascade

# Quarantined, unaudited research harness (ribbon-core only; never in release binaries)
cargo test -p ribbon-core --all-features
```

Tests use a weak `test-fast-kdf` Argon2id feature; `scripts/check.ps1` verifies it never reaches a shipped binary. Compatibility with real `v1.0.0` files is checked by `tests/golden_v1_0_0.rs` against committed fixtures with production parameters.

</details>

## Documents

| File | What is in it |
|---|---|
| [CHANGELOG.md](CHANGELOG.md) | Every release, from the first alpha to `v1.2.0` |
| [PROJECT-SPECS.md](PROJECT-SPECS.md) | Binary format, cryptography and carrier design |
| [docs/architecture.md](docs/architecture.md) | Crates, pipeline and framing |
| [docs/threat-model.md](docs/threat-model.md) | What is protected, against whom, and what is not |
| [docs/limitations.md](docs/limitations.md) | Supported images and operational limits |
| [docs/RESEARCH.md](docs/RESEARCH.md) | The research behind the choices |
| [docs/benchmarks-phase6.md](docs/benchmarks-phase6.md) | Measurements |
| [CODEMAP.md](CODEMAP.md) · [LOG.md](LOG.md) · [INSTRUCTIONS.md](INSTRUCTIONS.md) | Repository map, work log and rules |

## Licence

Your choice of [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE).

---

<div align="center">

🎀 <sub>Made by <a href="https://moekoworks.vercel.app/">Moeko Works</a>. Use it for things you have the right to keep private.</sub>

</div>
