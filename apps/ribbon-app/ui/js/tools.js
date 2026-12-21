// Tools pages: Photo lab, Settings, About.
"use strict";
import { app, invoke, toast, esc, icons, modal, $ } from "./core.js";
import { updateSettings, mountLook, LOOK_DEFAULTS } from "./look.js";
import { helpButton } from "./help.js";
import { techHtml, bindTech } from "./about-tech.js";

// ---- Settings ---------------------------------------------------------------------------------
const update = updateSettings;

const sw = (key, label, desc) => `<div class="setting"><div class="s-text"><b>${esc(label)}</b><span>${esc(desc)}</span></div>
  <label class="switch"><input type="checkbox" role="switch" data-k="${key}" ${app.settings[key] ? "checked" : ""} aria-label="${esc(label)}"><span class="track"><span class="knob"></span></span></label></div>`;
const seg = (key, label, desc, options) => `<div class="setting"><div class="s-text"><b>${esc(label)}</b><span>${esc(desc)}</span></div>
  <div class="seg" data-segk="${key}">${options.map(([v, n]) => `<button data-v="${v}" aria-pressed="${app.settings[key] === v}">${esc(n)}</button>`).join("")}</div></div>`;
const sel = (key, label, desc, options) => `<div class="setting"><div class="s-text"><b>${esc(label)}</b><span>${esc(desc)}</span></div>
  <div class="select"><select data-sel="${key}" aria-label="${esc(label)}">${options.map(([v, n]) => `<option value="${v}" ${app.settings[key] === v ? "selected" : ""}>${esc(n)}</option>`).join("")}</select>${icons.chevron}</div></div>`;

export async function renderSettings() {
  const root = $("page-settings");
  const saved = await invoke("settings_saved");
  root.innerHTML = `<div class="page-head"><h1>Settings</h1>${helpButton("settings")}</div>
    <div class="cards">
      <section class="card wide"><h2>Looks</h2><div id="settings-look"></div>
        ${sw("pattern_subtle", "Soft pattern", "Keep the background pattern gentle. Turn off for a bolder pattern.")}
        ${sw("card_glassy", "Frosted cards", "Let the pattern shine faintly through the cards.")}
      </section>
      <section class="card"><h2>Text and layout</h2>
        ${seg("ui_scale", "Text size", "Makes everything bigger or smaller.", [[90, "Small"], [100, "Normal"], [115, "Large"], [125, "Extra large"]])}
        ${seg("density", "Spacing", "Compact fits more on the screen.", [[0, "Cozy"], [1, "Compact"]])}
        ${seg("corners", "Corners", "How round the buttons and cards are.", [[0, "Round"], [1, "Soft"], [2, "Square"]])}
        ${seg("font_id", "Font", "Headings can use a plainer font.", [[0, "Classic"], [1, "Plain"], [2, "System"]])}
        ${sw("high_contrast", "High contrast", "Darker text and stronger outlines.")}
        <div class="row-actions reset-look"><button class="btn btn-soft btn-small" id="reset-look">Reset looks to the default</button></div>
      </section>
      <section class="card"><h2>Motion</h2>
        ${sw("reduced_motion", "Reduce motion", "Turns off sliding, fading and falling petals.")}
        ${sw("celebrate", "Falling petals", "A little celebration when files are hidden.")}
      </section>
      <section class="card"><h2>Privacy and safety</h2>
        ${sw("discreet_mode", "Discreet mode", "Plain, neutral wording everywhere. Nothing mentions hiding or secrets.")}
        ${sw("strip_timestamps", "Remove file dates", "Do not store when your files were last changed.")}
        ${sel("idle_lock_minutes", "Lock when idle", "Close an opened photo after this long without activity.", [[0, "Never"], [1, "1 minute"], [3, "3 minutes"], [5, "5 minutes"], [10, "10 minutes"], [15, "15 minutes"]])}
        ${sw("minimize_to_lock", "Lock when minimised", "Close an opened photo when the window is hidden.")}
        ${sw("cooldown_on_fail", "Slow down wrong guesses", "Wait a moment after a wrong password.")}
        ${sw("playful_copy", "Friendly wording", "Gentle messages when something does not open.")}
      </section>
      <section class="card"><h2>Hiding engine</h2>
        ${seg("png_mode", "Default quality", "Higher is harder to detect, but holds less and takes longer.", [[0, "Simple"], [1, "Careful"], [2, "Extra careful"], [3, "Best"]])}
        ${seg("compression_level", "Compression", "Smaller files fit more, but take longer.", [[3, "Fast"], [9, "Balanced"], [19, "Smallest"]])}
        ${seg("oxipng_preset", "Photo recompression", "How hard to squeeze the saved PNG.", [[0, "Fast"], [2, "Balanced"], [6, "Smallest"]])}
        ${sel("max_decompressed_mb", "Biggest file to unpack", "A safety limit when opening a photo.", [[64, "64 MB"], [256, "256 MB"], [1024, "1 GB"], [4096, "4 GB"]])}
      </section>
      <section class="card"><h2>Start</h2>
        ${sw("show_onboarding_on_startup", "Start on the Home page", "Open the Home page (with the quick look setup) when the app starts. Off opens Hide a file.")}
      </section>
      <section class="card"><h2>Saving your settings</h2>
        <p class="lede" style="margin:0 0 14px">Settings live in memory and are gone when you close the app. To keep them, save a small file next to the app. The app never writes to the Registry or your AppData folder.</p>
        <div class="row-actions" style="margin-top:0"><button class="btn btn-primary" id="save-settings">Save settings next to the app</button>
        <button class="btn btn-soft" id="delete-settings" ${saved ? "" : "disabled"}>Remove saved settings</button></div>
        <p class="s-note" id="save-note">${saved ? "A saved settings file exists." : "No settings file saved."}</p>
      </section>
    </div>`;

  mountLook($("settings-look"), { all: true });
  $("reset-look").addEventListener("click", async () => { await update({ ...LOOK_DEFAULTS }); renderSettings(); toast("Looks reset"); });
  root.querySelectorAll("input[data-k]").forEach((i) => i.addEventListener("change", () => update({ [i.dataset.k]: i.checked })));
  root.querySelectorAll("[data-segk]").forEach((g) => g.querySelectorAll("button").forEach((b) => b.addEventListener("click", async () => {
    await update({ [g.dataset.segk]: +b.dataset.v });
    g.querySelectorAll("button").forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
  })));
  root.querySelectorAll("select[data-sel]").forEach((s) => s.addEventListener("change", () => update({ [s.dataset.sel]: +s.value })));
  $("save-settings").addEventListener("click", async () => {
    try { const p = await invoke("save_settings"); toast("Settings saved"); $("save-note").textContent = `Saved to ${p}`; $("delete-settings").disabled = false; }
    catch (e) { toast(String(e)); }
  });
  $("delete-settings").addEventListener("click", async () => {
    const r = await modal({ title: "Remove saved settings?", html: `<p class="lede" style="margin:0">The settings file next to the app will be deleted. The app goes back to its defaults the next time it starts.</p>`, actions: [{ label: "Keep it", value: "no" }, { label: "Remove", value: "yes", kind: "btn-primary" }] });
    if (!r || r.value !== "yes") return;
    try { await invoke("delete_settings"); toast("Saved settings removed"); $("save-note").textContent = "No settings file saved."; $("delete-settings").disabled = true; }
    catch (e) { toast(String(e)); }
  });
}

// ---- About ------------------------------------------------------------------------------------
export async function renderAbout() {
  const v = await invoke("app_version");
  $("page-about").innerHTML = `<div class="page-head"><h1>About Flower Ribbon</h1>${helpButton("about")}</div>
    <div class="about-hero"><img src="logo.png" alt="" width="84" height="84"><div><h2>Flower Ribbon <span class="pill">v${esc(v)}</span></h2>
      <p class="lede" style="margin:0">Hide private files inside an ordinary photo, locked with a password. Free, offline and portable. Nothing leaves your computer.</p></div></div>
    <div class="maker"><a class="logo-link" href="https://moekoworks.vercel.app/" data-ext title="Visit the Moeko Works website"><img src="brand/moekoworks-logo.svg" alt="Moeko Works"></a><p>Flower Ribbon is made by <b>Moeko Works</b>. Free to use, and nothing you do in it leaves your computer.</p></div>
    <div class="link-row">
      <a class="btn btn-soft" href="https://flower-ribbon.vercel.app/" data-ext>Flower Ribbon website <span class="ext" aria-hidden="true">\u2197</span></a>
      <a class="btn btn-soft" href="https://moekoworks.vercel.app/" data-ext>Moeko Works website <span class="ext" aria-hidden="true">\u2197</span></a>
      <span class="s-note" style="margin:0">Opens in your web browser.</span>
    </div>
    <div class="cols" style="margin-top:18px">
      <section class="card"><h2>What it does</h2><ul class="ticks">
        <li>Locks your files with strong encryption before they go into the photo.</li>
        <li>Changes the photo so little that it looks the same to the eye.</li>
        <li>Opens files in memory first, so nothing touches your disk until you save.</li>
        <li>Keeps old photos working: files made with version 1.0 still open.</li>
      </ul></section>
      <section class="card"><h2>What it does not do</h2><ul class="crosses">
        <li>Chat apps (WhatsApp, Messenger, Discord, Instagram) re-compress photos and destroy what is hidden. Send the photo as a file or document.</li>
        <li>Overflow mode keeps any amount of data, but makes the photo noticeably bigger.</li>
        <li>Anyone holding your original photo can compare the two. Never reuse a public photo.</li>
        <li>Passing the Photo lab checks shows resistance to simple inspection, not to advanced analysis.</li>
        <li>The app writes nothing to the Registry or AppData. Windows file dialogs may remember recent folders, and memory can still reach a hibernation file or crash dump.</li>
      </ul></section>
    </div>
    <div style="margin-top:18px">${techHtml()}</div>
    <p class="s-note" style="margin-top:18px">Fonts: Fraunces and Plus Jakarta Sans, both under the SIL Open Font License. Built with Rust and Tauri.</p>`;
  bindTech($("page-about"));
}

// ---- Photo lab --------------------------------------------------------------------------------
const L = { cover: null, file: null, quality: 0, busy: false, result: null, error: "" };

function labHtml() {
  const c = L.cover, f = L.file;
  const picker = (id, title, got, sub, icon) => `<button class="pick ${got ? "got" : ""}" id="${id}"><span class="pi">${got ? icons.check : icon}</span><span><b>${esc(got ? got : title)}</b><small>${esc(got ? "Click to change" : sub)}</small></span></button>`;
  const r = L.result;
  return `<div class="page-head"><h1>Photo lab</h1>${helpButton("lab")}<p class="lede" style="margin:0">See how visible the change is. Pick a photo and a file, and we test a full hide and open without saving anything.</p></div>
    <section class="card lab-form">
      ${picker("lab-cover", "Choose a photo", c && c.name, "PNG or JPEG", icons.upload)}
      ${picker("lab-file", "Choose a file to test with", f && f.name, "Any file you like", icons.upload)}
      <div class="seg" id="lab-q">${["Simple", "Careful", "Extra careful", "Best"].map((n, i) => `<button data-q="${i}" aria-pressed="${L.quality === i}">${n}</button>`).join("")}</div>
      <button class="btn btn-primary btn-lg" id="lab-run" ${c && f && !L.busy ? "" : "disabled"}>${L.busy ? '<span class="busy-ring"></span> Testing…' : `Run the test${icons.arrow}`}</button>
    </section>
    ${L.error ? `<div class="notice bad"><b>The test did not run</b><p>${esc(L.error)}</p></div>` : ""}
    ${r ? `<section class="card result ${r.verdict}"><div class="verdict"><span class="vd"></span><h2>${esc(r.headline)}</h2></div>
      ${r.before && r.after ? `<div class="compare" id="compare" style="--p:50%"><img src="${r.after}" alt="After"><img class="top" src="${r.before}" alt="Before"><span class="tag l">Before</span><span class="tag r">After</span><span class="handle"></span><input type="range" min="0" max="100" value="50" aria-label="Compare before and after"></div>` : ""}
      <div class="metrics">${r.metrics.map((m) => `<div class="metric"><span>${esc(m.label)}</span><b>${esc(m.value)}</b><small>${esc(m.hint)}</small></div>`).join("")}</div></section>` : ""}`;
}

/** Files dropped on the Photo lab page: the first photo is the cover, the first other file is the test file. */
export async function handleLabDrop(paths) {
  for (const p of paths) {
    const isPhoto = /\.(png|jpe?g)$/i.test(p);
    if (isPhoto && !L.cover) { L.cover = await invoke("cover_from_path", { path: p }); }
    else {
      const f = await invoke("files_from_paths", { paths: [p] });
      if (f[0]) L.file = f[0];
    }
  }
  L.result = null; L.error = "";
  renderLab();
}

export function renderLab() {
  const root = $("page-lab");
  root.innerHTML = labHtml();
  const pick = async (id, cmd, args, set) => {
    $(id).addEventListener("click", async () => {
      try { await set(await invoke(cmd, args)); } catch (e) { toast(String(e)); }
      renderLab();
    });
  };
  pick("lab-cover", "pick_cover", undefined, (v) => { if (v) { L.cover = v; L.result = null; L.error = ""; } });
  pick("lab-file", "pick_one_file", { title: "Choose a file to test with" }, (v) => { if (v && v[0]) { L.file = v[0]; L.result = null; L.error = ""; } });
  root.querySelectorAll("#lab-q [data-q]").forEach((b) => b.addEventListener("click", () => {
    L.quality = +b.dataset.q;
    root.querySelectorAll("#lab-q [data-q]").forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
  }));
  const run = $("lab-run");
  if (run) run.addEventListener("click", async () => {
    L.busy = true; L.error = ""; renderLab();
    try { L.result = await invoke("analyze", { cover: L.cover.path, payload: L.file.path, quality: L.quality }); }
    catch (e) { L.error = String(e); L.result = null; }
    L.busy = false; renderLab();
  });
  const cmp = $("compare");
  if (cmp) cmp.querySelector("input").addEventListener("input", (e) => cmp.style.setProperty("--p", e.target.value + "%"));
}
