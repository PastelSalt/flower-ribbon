// Open wizard: Photo, Password, Files. The unlocked files live only in the Rust process's memory.
"use strict";
import { Flow, app, invoke, toast, esc, icons, t, watchCaps, $ } from "./core.js";

const S = {
  container: null,
  password: "",
  error: "",
  rows: [],
  selected: new Set(),
  active: -1,
  preview: null,
  saved: null,
  fails: 0,
  coolUntil: 0,
};
let coolTimer = 0;

const cooling = () => Date.now() < S.coolUntil;
const coolLeft = () => Math.max(0, Math.ceil((S.coolUntil - Date.now()) / 1000));

function startCooldown() {
  if (!app.settings.cooldown_on_fail) return;
  const secs = Math.min(4, 1 << Math.min(2, S.fails - 1));
  S.coolUntil = Date.now() + secs * 1000;
  clearInterval(coolTimer);
  coolTimer = setInterval(() => {
    flow.syncFooter();
    if (!cooling()) clearInterval(coolTimer);
  }, 250);
}

async function setContainer(info) {
  if (!info) return;
  S.container = info;
  S.password = "";
  S.error = "";
  flow.render();
}
async function chooseContainer() {
  try { await setContainer(await invoke("pick_container")); } catch (e) { toast(String(e)); }
}
async function trySample() {
  try {
    await setContainer(await invoke("open_sample"));
    flow.go(1);
  } catch (e) { toast(String(e)); }
}

const stagePhoto = () => {
  const head = `<p class="eyebrow">Step 1 of 3</p><h2>Choose the photo</h2><p class="lede">${esc(t("open.photoLede"))}</p>`;
  if (!S.container) {
    return `${head}<button class="drop" id="drop-container"><span class="badge">${icons.upload}</span><span class="t">Choose a photo to open</span><span class="s">Drop a PNG or JPEG here, or click to browse</span></button>
      <div class="row-actions" style="justify-content:center"><button class="btn btn-soft" id="try-sample">Try the sample photo</button></div>`;
  }
  const c = S.container;
  return `${head}<div class="photo">${c.preview ? `<img src="${c.preview}" alt="Preview of ${esc(c.name)}">` : "<div></div>"}
    <div><div class="name">${esc(c.name)}</div><div class="meta">${esc(c.size_text)}${c.source === "sample" ? " · made just now, only in memory" : ""}</div>
    <button class="btn btn-soft" id="change-container">Choose a different photo</button></div></div>`;
};

const stagePassword = () => {
  const sample = S.container && S.container.source === "sample";
  return `<p class="eyebrow">Step 2 of 3</p><h2>Enter the password</h2><p class="lede">This is the password that was used when the files were hidden. Nothing is saved to your disk while you look around.</p>
    <div class="field"><input class="input" id="pw" type="password" autocomplete="off" spellcheck="false" placeholder="Password" value="${esc(S.password)}" aria-label="Password"><button class="btn btn-soft" id="show-pw" style="height:54px">Show</button></div>
    ${S.error ? `<div class="notice bad" id="pw-error"><b>That did not work</b><p>${esc(S.error)}</p></div>` : ""}
    ${sample ? `<div class="notice info"><b>This is the sample photo</b><p>Its password is <b>ribbon</b>. <button class="link" id="fill-sample">Fill it in for me</button></p></div>` : ""}`;
};

const stageFiles = () => {
  const rows = S.rows.map((r) => `<li class="vrow ${S.active === r.index ? "active" : ""}" data-i="${r.index}">
      <label class="check" title="Select ${esc(r.name)}"><input type="checkbox" data-c="${r.index}" ${S.selected.has(r.index) ? "checked" : ""}><span class="box">${icons.check}</span></label>
      <span class="ico">${esc(r.kind)}</span><span class="n">${esc(r.name)}</span><span class="z">${esc(r.size_text)}</span></li>`).join("");
  return `<p class="eyebrow">Step 3 of 3</p><h2>${S.rows.length} ${S.rows.length === 1 ? "file" : "files"} inside</h2><p class="lede">Click a file to look at it. Nothing touches your disk until you save.</p>
    <div class="vault"><div><div class="vtools"><button class="btn btn-soft btn-small" id="sel-all">Select all</button><button class="btn btn-soft btn-small" id="sel-none">Select none</button></div><ul class="vlist">${rows}</ul></div>
    <div class="vpreview" id="vpreview"></div></div>
    ${S.saved ? `<div class="notice good"><b>Saved ${S.saved.saved} ${S.saved.saved === 1 ? "file" : "files"}</b><p>${esc(S.saved.dir)} <button class="link" id="open-dir">Open folder</button></p></div>` : ""}`;
};

function paintPreview() {
  const el = $("vpreview");
  if (!el) return;
  const p = S.preview;
  if (!p) { el.innerHTML = `<div class="empty"><div class="eico">${icons.lock}</div><b>Nothing selected</b><span>Pick a file on the left to look at it here.</span></div>`; return; }
  const body = p.kind === "image" ? `<img src="${p.data_url}" alt="${esc(p.title)}">` : p.kind === "text" ? `<pre>${esc(p.text)}</pre>` : `<div class="empty"><b>No preview</b></div>`;
  el.innerHTML = `<div class="pt">${esc(p.title)}</div><div class="pb ${p.kind}">${body}</div>${p.note ? `<div class="pn">${esc(p.note)}</div>` : ""}`;
}

async function showPreview(i) {
  S.active = i;
  document.querySelectorAll("#page-open .vrow").forEach((r) => r.classList.toggle("active", +r.dataset.i === i));
  try { S.preview = await invoke("preview_entry", { index: i }); } catch (e) { S.preview = null; toast(String(e)); }
  paintPreview();
}

export async function lockNow(message) {
  try { await invoke("lock"); } catch { /* ignore */ }
  Object.assign(S, { container: null, password: "", error: "", rows: [], preview: null, active: -1, saved: null });
  S.selected = new Set();
  if (flow.step > 0 || flow.last >= 0) flow.go(0);
  if (message) toast(message);
}

export const isOpen = () => S.rows.length > 0;

export const flow = new Flow({
  root: $("page-open"),
  steps: ["Photo", "Password", "Files"],
  title: () => t("open.title"),
  doneTitle: () => t("open.title"),
  stages: [stagePhoto, stagePassword, stageFiles],
  summary: () => [
    ["Photo", S.container ? S.container.name : null],
    ["Password", S.rows.length ? "Accepted" : null],
    ["Files", S.rows.length ? `${S.rows.length} ${S.rows.length === 1 ? "file" : "files"}` : null],
  ],
  canNext: (step) => {
    if (step === 0) return !!S.container;
    if (step === 1) return S.password.length > 0 && !cooling();
    return S.selected.size > 0;
  },
  nextLabel: (step) => (step === 0 ? "Next" : step === 1 ? "Open it" : `Save selected (${S.selected.size})`),
  backLabel: (step) => (step === 2 ? "Lock it again" : "Back"),
  hint: (step) => {
    if (step === 0) return S.container ? "" : "Choose a photo to continue";
    if (step === 1) return cooling() ? `Try again in ${coolLeft()}s` : S.password ? "" : "Type the password to continue";
    return S.selected.size ? "" : "Tick the files you want to save";
  },
  busyLabel: () => "Opening…",
  showFooterWhenDone: false,
  async onNext(step) {
    if (step === 0) return true;
    if (step === 1) {
      flow.setBusy(true);
      try {
        const r = await invoke("unlock", { source: S.container.source, path: S.container.path, password: S.password });
        S.rows = r.rows;
        S.selected = new Set(r.rows.map((x) => x.index));
        S.active = -1;
        S.preview = null;
        S.saved = null;
        S.error = "";
        S.fails = 0;
        S.password = "";
        flow.busy = false;
        return true;
      } catch (e) {
        S.error = String(e);
        S.fails += 1;
        startCooldown();
        flow.busy = false;
        const card = $("page-open").querySelector(".f-stage");
        card.classList.add("shake");
        setTimeout(() => card.classList.remove("shake"), 450);
        return false;
      }
    }
    // step 2: save the ticked files, then stay here so more can be saved
    try {
      const r = await invoke("save_entries", { indexes: [...S.selected] });
      if (r) { S.saved = r; flow.render(); toast(`Saved ${r.saved} ${r.saved === 1 ? "file" : "files"}`); }
    } catch (e) { toast(String(e)); }
    return false;
  },
  async onBack(step) {
    if (step === 2) { await lockNow("Locked. Nothing is left in memory."); return; }
    flow.go(step - 1);
  },
  onJump(i) { if (i === 0 && S.rows.length) lockNow(); else flow.go(i); },
  bind(step, stage) {
    const on = (sel, fn) => { const e = stage.querySelector(sel); if (e) e.addEventListener("click", fn); };
    on("#drop-container", chooseContainer);
    on("#change-container", chooseContainer);
    on("#try-sample", trySample);
    on("#open-dir", () => invoke("open_folder", { path: S.saved.dir }));

    const pw = stage.querySelector("#pw");
    if (pw) {
      pw.focus();
      watchCaps(pw);
      pw.addEventListener("input", () => { S.password = pw.value; flow.renderSummary(); flow.syncFooter(); });
      on("#show-pw", () => { pw.type = pw.type === "password" ? "text" : "password"; stage.querySelector("#show-pw").textContent = pw.type === "password" ? "Show" : "Hide"; });
      on("#fill-sample", () => { S.password = "ribbon"; pw.value = "ribbon"; flow.syncFooter(); });
    }

    if (step === 2) {
      const sync = () => { flow.syncFooter(); flow.renderSummary(); };
      stage.querySelectorAll(".vrow").forEach((row) => row.addEventListener("click", (e) => {
        if (e.target.closest(".check")) return;
        showPreview(+row.dataset.i);
      }));
      stage.querySelectorAll("[data-c]").forEach((c) => c.addEventListener("change", () => {
        const i = +c.dataset.c;
        if (c.checked) S.selected.add(i); else S.selected.delete(i);
        sync();
      }));
      on("#sel-all", () => { S.selected = new Set(S.rows.map((r) => r.index)); stage.querySelectorAll("[data-c]").forEach((c) => { c.checked = true; }); sync(); });
      on("#sel-none", () => { S.selected = new Set(); stage.querySelectorAll("[data-c]").forEach((c) => { c.checked = false; }); sync(); });
      paintPreview();
      if (S.rows.length && S.active < 0) showPreview(S.rows[0].index);
    }
  },
});

export async function handleDrop(paths) {
  if (flow.step > 1) return; // already unlocked: do not swap the photo underneath the open files
  await setContainer(await invoke("container_from_path", { path: paths[0] }));
}

/** Keyboard shortcuts routed from main.js. */
export function shortcut(name) {
  if (name === "open" && flow.step <= 1) return chooseContainer();
  if (name === "save" && flow.step === 2) return flow.next();
  if (name === "lock" && isOpen()) return lockNow("Locked. Nothing is left in memory.");
}

/** Entry point for the welcome card's "Try the sample". */
export async function startSample() {
  await trySample();
}

/** Opens a photo handed to the app at launch: jumps straight to the password step. */
export async function useLaunchContainer(info) {
  await setContainer(info);
  flow.go(1);
}