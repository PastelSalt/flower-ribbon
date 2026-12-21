// About > Technical details: how Flower Ribbon works, in plain words first and exact numbers after.
"use strict";
import { app } from "./core.js";
import { words } from "./help.js";

const T = (rows) => `<table class="tech-table"><tbody>${rows.map(([a, b]) => `<tr><th scope="row">${a}</th><td>${b}</td></tr>`).join("")}</tbody></table>`;

const SECTIONS = [
  ["The short version", `<p>Your files are packed together, squeezed smaller, then locked with a key made from your password. The locked bytes look like random noise. That noise is then written into the least noticeable parts of a photo, at positions that only your password can predict. Opening reverses every step. Nothing is written to your disk until the lock has been checked and you press Save.</p>
    <ol class="tech-steps">
      <li><b>Check the photo.</b> Is it a supported PNG or JPEG, and will your files fit?</li>
      <li><b>Pack and compress.</b> All files go into one container, then Zstandard shrinks it if that really helps.</li>
      <li><b>Make keys.</b> Argon2id stretches your password, BLAKE3 splits the result into separate keys.</li>
      <li><b>Lock.</b> XChaCha20-Poly1305 encrypts and authenticates a small header and the data.</li>
      <li><b>Scatter.</b> A key-driven shuffle picks where every bit goes in the photo.</li>
      <li><b>Embed.</b> The bits are written with the smallest possible changes to the picture.</li>
      <li><b>Finish.</b> The photo is re-checked, shrunk without changing a pixel, and saved safely.</li>
    </ol>`],
  ["Passwords and keys", `<p>A password alone is a weak secret, so it is made expensive to guess before it becomes a key.</p>` + T([
    ["Randomness", "Salt, nonces and the per-file key come from the operating system's secure random generator (<code>getrandom</code>)."],
    ["Password stretching", "Argon2id, version 1.3, with 128 MiB of memory, 3 passes and 4 lanes. Every guess costs an attacker 128 MiB and a noticeable amount of time. A fresh 16-byte random salt is used for every photo."],
    ["Root key", "The Argon2id output is a 256-bit root key. It is never stored."],
    ["Splitting the key", "BLAKE3 <code>derive_key</code> turns the root key into independent keys, each with its own fixed context text (for example <code>flower-ribbon v1 scatter-key</code> and <code>flower-ribbon v1 manifest-key</code>). Knowing one key tells you nothing about the others."],
    ["Per-file master key", "Each photo gets a fresh random 256-bit master key. It sits inside the locked header and is split again into the payload keys. Two photos made with the same password never share a payload key."],
  ])],
  ["Encryption", T([
    ["Cipher", "XChaCha20-Poly1305: a 256-bit key, a 24-byte random nonce and a 16-byte authentication tag. It both hides the data and detects any change to it."],
    ["What is locked", "The header (called the manifest) and the data are locked separately, with different keys."],
    ["Binding", "The header is bound to the salt and the photo type. The data is bound to the header's tag and the format version. Swapping, cutting or editing any part makes the check fail."],
    ["Wrong password", "A wrong password, a damaged photo and a photo with nothing inside all produce the same generic error. Nothing is written to disk."],
    ["Optional extra layer", "The engine can wrap the data in a second cipher, AEGIS-256, around XChaCha20-Poly1305. It is experimental and off by default. Which cipher was used is stored inside the locked header, so nobody can tell from outside."],
  ])],
  ["What is stored inside the photo", `<p>There is no file signature, no magic number and no plain text. Everything is either random or encrypted, so an unmodified photo and a finished one carry the same kind of noise.</p>` + T([
    ["Region 1 – bootstrap", "40 bytes of pure randomness: the 16-byte salt and the 24-byte header nonce. They sit at 320 positions chosen only from the photo's size and type, so they can be found before the password is known."],
    ["Region 2 – manifest", "272 bytes: 256 bytes of header plus a 16-byte tag. It holds the format version, cipher, compression, lengths, the nonces, the per-file master key, the embedding method and a spare area for future use. Everything unused is zero and is checked on opening."],
    ["Region 3 – payload", "The locked data, as long as the manifest says. It follows straight on from the manifest along the same shuffled path."],
  ])],
  ["Scattering: where the bits go", `<p>Writing bits in order would make a visible smear at the top of the picture. Instead every bit goes to a position chosen by a shuffle that only the right password can reproduce.</p>` + T([
    ["Shuffle", "A Fisher-Yates shuffle driven by the ChaCha20 stream cipher, seeded by the scatter key. Unbiased rejection sampling keeps every ordering equally likely."],
    ["Why not a library shuffle", "Library shuffles may change between versions. This one is written out in full so a photo made today still opens in any later version."],
    ["Region 1 positions", "Fixed by the photo's width, height and type only, never by pixel values. A small change to a pixel can therefore never move the header."],
  ])],
  ["PNG photos and the four quality levels", `<p>The quality setting decides how carefully the bits are written. Higher levels change fewer, better-chosen pixels, but need more room and more time.</p>` + T([
    ["Supported", "8-bit RGB and RGBA PNG that is not interlaced and not animated. Palette, grayscale, 16-bit, interlaced and animated PNGs are rejected with a clear message."],
    ["Where it writes", "Only the red, green and blue values. Fully transparent pixels are skipped and the alpha channel is never touched."],
    ["Simple (PNG v1)", "Scattered \u00b11 matching. When a pixel's lowest bit differs from the wanted bit it is randomly raised or lowered by 1. The random direction avoids the classic pair-of-values pattern that old detectors look for."],
    ["Careful (PNG v2)", "HILL cost map plus Syndrome-Trellis Codes (STC), constraint height 7."],
    ["Extra careful (PNG v3)", "HILL plus STC with constraint height 10, which gets closer to the theoretical minimum number of changes."],
    ["Best (PNG v4)", "HILL plus a double-layered ternary \u00b11 STC, height 7."],
    ["HILL", "Scores every pixel by how noticeable a change would be: a 3\u00d73 high-pass filter finds detail, then a 3\u00d73 and a 15\u00d715 low-pass filter spread that score. Busy, textured areas get a low cost, smooth areas a high one."],
    ["STC", "A coding trick: instead of setting each pixel's bit directly, the bits are the syndrome of a large matrix. A Viterbi search finds the cheapest set of pixel changes that produces the right syndrome. Opening only multiplies by the matrix, so it never needs the cost map."],
    ["Limits", "Up to 100 megapixels and 32,768 pixels per side in general. The STC levels stop at 16 megapixels because the search needs a lot of memory."],
    ["Lossless shrinking", "After embedding the PNG is recompressed with <code>oxipng</code> with every option that could change a pixel switched off (no palette, bit-depth, colour or alpha changes, no interlacing, no chunk stripping). The result is decoded and compared with the original pixels before it is saved."],
  ])],
  ["JPEG photos", T([
    ["Supported", "Baseline JPEG. Progressive and arithmetic-coded JPEGs are rejected."],
    ["Where it writes", "Directly into the quantized DCT coefficients of the brightness (luminance) channel, not into pixels. The picture is not decoded and re-encoded, so there is no extra quality loss."],
    ["Header", "Uses coefficients with a value of at least 2 in size, moving them outward only (for example 2 to 3), never towards zero, so the set of usable coefficients does not change."],
    ["Payload", "UERD cost map plus wet-paper STC (height 7) across the shuffled list of all 63 AC positions in every 8\u00d78 block. Coefficients that are 0 or \u00b11 are marked wet, meaning they are never changed, which keeps the pattern of zeros intact."],
    ["Capacity", "Roughly a third of the usable coefficients can actually carry data with wet-paper coding."],
    ["Kept as they were", "Quantization tables and EXIF and ICC profile segments."],
  ])],
  ["Compression", T([
    ["Method", "Zstandard. Default level 9, up to 19 (the Compression setting)."],
    ["Only if it helps", "The compressed copy is kept only when it is strictly smaller. Otherwise the data is stored raw. Photos, videos and archives usually do not shrink, so they are stored as they are."],
    ["Large inputs", "Above 2 MiB a 64 KiB sample from the middle is tried first, so a hopeless file does not waste time."],
    ["Decompression bomb guard", "The unpacked size is checked against a limit before anything is unpacked (default 256 MiB, adjustable from 64 MB to 4 GB), and the decoder is cut off the moment it produces more than the declared size."],
  ])],
  ["Many files in one photo", T([
    ["Container", "A small container with the tag <code>RVLT</code>, a version, and up to 4,096 entries."],
    ["Each entry", "Name (up to 256 bytes), length, modified date and a 32-byte BLAKE3 hash of the content. The date is stored as zero when Remove file dates is on."],
    ["Checked on opening", "Every file is hashed again and compared with its stored hash before it is offered to you."],
    ["Safe names", "Names are cleaned when you save: folder parts, control characters, <code>&lt; &gt; : \" / \\ | ? *</code>, trailing dots and spaces and Windows device names (CON, NUL, COM1 and so on) are removed. Two files with the same name get different names."],
  ])],
  ["Capacity, the fit meter and Overflow", T([
    ["Fit meter (PNG)", "Measured in bits per pixel. Green below 0.10, yellow from 0.10 to 0.25, red above 0.25 or when it does not fit."],
    ["Fit meter (JPEG)", "Measured in bits per non-zero AC coefficient. Green below 0.05, yellow up to 0.15, red above."],
    ["Overflow", "When the photo is too small you can still continue. The small header stays inside the picture, but the locked data is appended after the end of the file. Any amount fits, but the file becomes clearly bigger than the photo it came from, which is a visible giveaway."],
  ])],
  ["How the app protects you while it runs", T([
    ["Memory", "Passwords, keys and opened files are wiped when no longer needed. Small keys are also pinned in memory (best effort, using <code>VirtualLock</code>) so Windows does not write them to the page file."],
    ["Nothing on disk early", "An opened photo is decrypted only in memory. Plain files appear on disk only when you press Save."],
    ["Safe saving", "Output is written to a temporary file in the same folder and then renamed in one step, so you never get a half-written photo. Existing files are not overwritten."],
    ["Idle and minimise lock", "An opened photo is closed after a set idle time, or when the window is minimised, if you turn that on in Settings."],
    ["Slowing guesses", "After a wrong password the app makes you wait a moment (Slow down wrong guesses)."],
    ["No network", "The app has no network code and a strict content policy. The only web links are the two buttons below, and they open in your normal browser."],
    ["No traces", "It writes nothing to the Registry or AppData. The window engine's temporary folder is created in your Temp folder, locked while the app runs, and deleted when it closes. Settings are saved only if you press Save, as a small file next to the app."],
  ])],
  ["The Photo lab", T([
    ["PSNR", "How close the changed photo is to the original, in decibels. Higher is better."],
    ["SSIM", "Structural similarity from 0 to 1, using an 11\u00d711 Gaussian window with \u03c3 = 1.5."],
    ["Chi-square and RS", "Two classic tests that detect simple hiding methods."],
    ["Others", "File size change, embedding rate, how many pixels or coefficients were changed, and the time taken."],
    ["Read it honestly", "Passing these tests means the photo resists simple checks. It does not make hidden data undetectable by advanced analysis."],
  ])],
  ["Compatibility and honest limits", `<ul class="tech-list">
      <li>The file format number has been 1 since the first release and never changes. Photos made with version 1.0 still open, and every sample from that version is checked by the test suite.</li>
      <li>Chat apps and social networks re-compress photos and destroy what is inside. Send the photo as a file or document.</li>
      <li>Anyone holding your original photo can compare the two and see exactly which pixels changed. Never use a photo that is already public.</li>
      <li>Memory wiping cannot reach copies made by hibernation, crash dumps or the operating system itself.</li>
      <li>A strong, long, unique password matters most. Everything above only slows an attacker down as far as the password allows.</li>
    </ul>`],
  ["Built with", T([
    ["Language and shell", "Rust, and Tauri 2 with the Windows WebView2 for the window. The interface is plain HTML, CSS and JavaScript with no frameworks."],
    ["Libraries", "<code>argon2</code>, <code>blake3</code>, <code>chacha20poly1305</code>, <code>chacha20</code>, <code>zstd</code>, <code>oxipng</code>, <code>png</code>, <code>dct-io</code>, <code>zeroize</code>, <code>getrandom</code>."],
    ["Fonts", "Fraunces and Plus Jakarta Sans, under the SIL Open Font License."],
    ["Licences", "MIT or Apache-2.0, at your choice."],
  ])],
];

/** The collapsible technical section shown on the About page. */
export function techHtml() {
  const body = SECTIONS.map(([title, html], i) => `<details class="tech" ${i === 0 ? "open" : ""}><summary>${title}</summary><div class="tech-body">${html}</div></details>`).join("");
  return words(`<section class="card tech-card"><div class="tech-head"><h2>Technical details</h2><div class="tech-tools"><button class="btn btn-soft btn-small" id="tech-open">Open all</button><button class="btn btn-soft btn-small" id="tech-close">Close all</button></div></div><p class="lede" style="margin:0 0 12px">How it works, step by step. Plain explanation first, exact numbers after.</p>${body}</section>`);
}

export function bindTech(root) {
  const all = () => root.querySelectorAll("details.tech");
  const o = root.querySelector("#tech-open"), c = root.querySelector("#tech-close");
  if (o) o.addEventListener("click", () => all().forEach((d) => { d.open = true; }));
  if (c) c.addEventListener("click", () => all().forEach((d) => { d.open = false; }));
  void app;
}