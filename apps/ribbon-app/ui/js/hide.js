// Hide wizard: Photo, Files, Password, Save.
"use strict";
import { Flow, app, invoke, toast, esc, ext, icons, t, modal, petals, watchCaps, copyTemporarily, $ } from "./core.js";

const S = {
  cover: null,
  items: [],
  fit: null,
  password: "",
  strength: { score: 0, label: "" },
  output: "",
  quality: 0,
  result: null,
};
let fitSeq = 0;

const itemsForBackend = () => S.items.map((i) => (i.kind === "file" ? { kind: "file", path: i.path, name: i.as || null } : { kind: "note", name: i.name, text: i.text }));
const shownName = (i) => i.as || i.name;

async function refreshFit() {
  const seq = ++fitSeq;
  if (!S.cover) { S.fit = null; return; }
  try {
    const fit = await invoke("check_fit", { cover: S.cover.path, items: itemsForBackend() });
    if (seq === fitSeq) S.fit = fit;
  } catch (e) {
    if (seq === fitSeq) S.fit = { tier: 4, ratio: 1, label: "Could not check", tip: String(e) };
  }
}

async function setCover(info) {
  if (!info) return;
  S.cover = info;
  S.output = "";
  await refreshFit();
  flow.render();
}
async function chooseCover() {
  try { await setCover(await invoke("pick_cover")); } catch (e) { toast(String(e)); }
}
async function addFiles(list) {
  for (const f of list) {
    if (!S.items.some((i) => i.kind === "file" && i.path === f.path)) S.items.push({ kind: "file", fresh: true, ...f });
  }
  await refreshFit();
  flow.render();
}
async function renameFile(index) {
  const it = S.items[index];
  const r = await modal({
    title: "Rename file",
    html: `<p class="lede note-lede">This changes the name inside the photo only. Your file on disk keeps its name.</p>
      <label class="note-label" for="file-name">Name inside the photo</label>
      <input class="input note-name" id="file-name" type="text" maxlength="120" value="${esc(shownName(it))}" autocomplete="off" spellcheck="false">`,
    actions: [{ label: "Cancel", value: "no" }, { label: "Save name", value: "yes", kind: "btn-primary" }],
    read: (box) => box.querySelector("#file-name").value,
    onOpen: (box) => {
      const inp = box.querySelector("#file-name");
      inp.addEventListener("keydown", (e) => { if (e.key === "Enter") box.querySelector('[data-i="1"]').click(); });
      setTimeout(() => { inp.focus(); inp.select(); }, 0);
    },
  });
  if (!r || r.value !== "yes") return;
  const name = r.data.trim().replace(/[\\/:*?"<>|\u0000-\u001f]/g, "").replace(/\.+$/, "");
  if (!name) return;
  it.as = name === it.name ? null : name;
  flow.render();
}

function moveItem(i, delta) {
  const j = i + delta;
  if (j < 0 || j >= S.items.length) return;
  [S.items[i], S.items[j]] = [S.items[j], S.items[i]];
  flow.render();
}

async function addNote(index, prefill = "") {
  const existing = Number.isInteger(index) ? S.items[index] : null;
  const n = S.items.filter((i) => i.kind === "note").length + 1;
  const discreet = app.settings && app.settings.discreet_mode;
  const r = await modal({
    title: existing ? "Edit note" : "Write a note",
    html: `<p class="lede note-lede">${discreet ? "The note is attached as a text file. It is never saved to your disk as plain text." : "The note is hidden as a text file. It is never saved to your disk as plain text."}</p>
      <label class="note-label" for="note-name">Name <span>(optional)</span></label>
      <input class="input note-name" id="note-name" type="text" maxlength="60" placeholder="note-${n}" autocomplete="off" spellcheck="false" value="${existing ? esc(existing.name.replace(/\.txt$/i, "")) : ""}">
      <label class="note-label" for="note-text">Your note</label>
      <textarea class="input note-text" id="note-text" placeholder="Type your note here" autofocus>${existing ? esc(existing.text) : esc(prefill)}</textarea>
      <div class="note-foot"><span id="note-count">0 characters</span><span>Ctrl + Enter to add</span></div>`,
    actions: [{ label: "Cancel", value: "no" }, { label: existing ? "Save changes" : "Add note", value: "yes", kind: "btn-primary" }],
    read: (box) => ({ text: box.querySelector("#note-text").value, name: box.querySelector("#note-name").value }),
    onOpen: (box) => {
      const ta = box.querySelector("#note-text"), add = box.querySelector('[data-i="1"]'), count = box.querySelector("#note-count");
      const sync = () => {
        const len = ta.value.length;
        count.textContent = `${len.toLocaleString()} ${len === 1 ? "character" : "characters"}`;
        add.disabled = !ta.value.trim();
      };
      ta.addEventListener("input", sync);
      ta.addEventListener("keydown", (e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && !add.disabled) add.click(); });
      sync();
      setTimeout(() => ta.focus(), 0);
    },
  });
  if (!r || r.value !== "yes" || !r.data.text.trim()) return;
  // Keep the name a plain file name: no folders, no odd characters, always .txt.
  let name = r.data.name.trim().replace(/[\\/:*?"<>|\u0000-\u001f]/g, "").replace(/\.+$/, "");
  if (!name) name = `note-${n}`;
  if (!/\.txt$/i.test(name)) name += ".txt";
  if (existing) { existing.name = name; existing.text = r.data.text; }
  else S.items.push({ kind: "note", fresh: true, name, text: r.data.text });
  await refreshFit();
  flow.render();
}
function fitNotice() {
  const f = S.fit;
  if (!f || f.tier < 4) return "";
  return `<div class="notice warn"><b>It will still work, but the photo gets bigger.</b><p>Your files are more than this photo can hide in its pixels, so the rest is attached after the picture. It stays locked, but the file will be noticeably larger than the original. A bigger photo avoids that.</p></div>`;
}

function fitMeter() {
  const f = S.fit;
  if (!f || !S.items.length) return "";
  const labels = { 1: "Fits comfortably", 2: "Fits, but it is getting full", 3: "Fits, but it is nearly full", 4: "Too big for this photo", 5: "Will be attached after the photo" };
  return `<div class="meter" data-t="${f.tier}"><div class="k">Will it fit?</div><div class="row"><span class="dot"></span>${esc(f.label || labels[f.tier] || "")}</div><div class="bar"><i style="width:${Math.max(4, Math.round(f.ratio * 100))}%"></i></div><div class="detail">${esc(f.tip || "")}</div></div>`;
}

const stagePhoto = () => {
  const head = `<p class="eyebrow">Step 1 of 4</p><h2>Choose a photo</h2><p class="lede">${esc(t("hide.photoLede"))}</p>`;
  if (!S.cover) {
    return `${head}<button class="drop" id="drop-cover"><span class="badge">${icons.upload}</span><span class="t">Choose your photo</span><span class="s">Drop a PNG or JPEG here, or click to browse</span></button>`;
  }
  const c = S.cover;
  return `${head}<div class="photo">${c.preview ? `<img src="${c.preview}" alt="Preview of ${esc(c.name)}">` : "<div></div>"}
    <div><div class="name">${esc(c.name)}</div><div class="meta">${c.kind.toUpperCase()} · ${c.width} × ${c.height} px · room for about ${esc(c.capacity_text)}</div>
    <button class="btn btn-soft" id="change-cover">Choose a different photo</button></div></div>`;
};

const stageFiles = () => {
  const list = S.items.map((it, i) => `<li class="${it.fresh ? "is-new" : ""}"><span class="ico">${esc(it.kind === "file" ? ext(it.name) : "note")}</span><span class="n">${esc(shownName(it))}${it.as ? `<small class="was">was ${esc(it.name)}</small>` : ""}</span><span class="z">${it.kind === "file" ? esc(it.size_text) : `${it.text.length.toLocaleString()} characters`}</span><span class="rowtools">${S.items.length > 1 ? `<button class="icon-btn" data-up="${i}" aria-label="Move ${esc(shownName(it))} up" title="Move up" ${i === 0 ? "disabled" : ""}>${icons.up}</button><button class="icon-btn" data-down="${i}" aria-label="Move ${esc(shownName(it))} down" title="Move down" ${i === S.items.length - 1 ? "disabled" : ""}>${icons.down}</button>` : ""}<button class="icon-btn" data-edit="${i}" aria-label="${it.kind === "note" ? "Edit" : "Rename"} ${esc(shownName(it))}" title="${it.kind === "note" ? "Edit this note" : "Rename inside the photo"}">${icons.edit}</button><button class="icon-btn" data-rm="${i}" aria-label="Remove ${esc(shownName(it))}" title="Remove">${icons.x}</button></span></li>`).join("");
  const has = S.items.length > 0;
  return `<p class="eyebrow">Step 2 of 4</p><h2>${esc(t("hide.filesTitle"))}</h2><p class="lede">${esc(t("hide.filesLede"))}</p>
    ${has ? `<ul class="files">${list}</ul>` : ""}
    <button class="drop ${has ? "compact" : ""}" id="drop-files"><span class="badge" ${has ? 'style="display:none"' : ""}>${icons.upload}</span><span class="t">${has ? "Add more files" : "Choose files"}</span><span class="s">Drop files here, or click to browse</span></button>
    <div class="row-actions"><button class="btn btn-soft btn-small" id="add-note">Write a note instead</button></div>
    ${fitNotice()}`;
};

const stagePassword = () => {
  const s = S.strength;
  return `<p class="eyebrow">Step 3 of 4</p><h2>Lock it with a password</h2><p class="lede">You will need this password to open the photo later. There is no way to recover it, so keep it somewhere safe.</p>
    <div class="field"><input class="input" id="pw" type="password" autocomplete="off" spellcheck="false" placeholder="Type a password" value="${esc(S.password)}" aria-label="Password"><button class="btn btn-soft" id="show-pw" style="height:54px">Show</button><button class="btn btn-soft" id="copy-pw" style="height:54px" title="Copies it, then clears the clipboard after 30 seconds">Copy</button></div>
    <div class="strength" data-s="${s.score}" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
    <div class="strength-label" id="pw-label">${esc(s.label)}</div>
    <div class="row-actions"><button class="btn btn-soft" id="gen-pw">Make me a strong one</button></div>
    <details class="more"><summary>More options</summary><div class="body"><div><div style="font-size:13px;color:var(--muted);font-weight:600;margin-bottom:8px">Hiding quality</div>
      <div class="seg" id="quality">${["Simple", "Careful", "Extra careful", "Best"].map((n, i) => `<button aria-pressed="${S.quality === i}" data-q="${i}">${n}</button>`).join("")}</div>
      <p style="color:var(--muted);font-size:13.5px;margin:8px 0 0">Higher settings are harder to detect, but hold less and take longer.</p></div></div></details>`;
};

const stageSave = () => `<p class="eyebrow">Step 4 of 4</p><h2>Ready to save</h2><p class="lede">Your original photo is never changed. We save a new copy that carries your files.</p>
    <div class="save-card"><div><div class="k">New photo</div><div class="v">${S.output ? esc(S.output) : "Not chosen yet"}</div></div><button class="btn btn-soft" id="pick-out">${S.output ? "Change" : "Choose where to save"}</button></div>
    ${fitNotice()}
    <div class="notice info"><b>Before you go</b><p>${S.items.length} ${S.items.length === 1 ? "file" : "files"} will go into ${esc(S.cover ? S.cover.name : "your photo")}. Keep your password safe, it cannot be recovered.</p></div>`;

const stageDone = () => {
  const r = S.result;
  const word = app.settings && app.settings.discreet_mode ? "attached" : "hidden";
  return `<div class="success"><div class="big"><svg width="46" height="46" viewBox="0 0 24 24" fill="none" stroke="var(--green)" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg></div>
    <h2 style="margin-top:8px">${esc(t("hide.done"))}</h2>
    <p class="lede" style="margin:0">${r.items} ${r.items === 1 ? "file is" : "files are"} now inside <b>${esc(r.output_name)}</b> (${esc(r.final_size)}).${r.overflow ? " The photo is larger than the original because the files did not fit inside the pixels." : ""}</p>
    <div class="path">${esc(r.output_path)}</div>
    <div class="row-actions" style="justify-content:center"><button class="btn btn-soft" id="reveal">Show in folder</button><button class="btn btn-soft" id="copy-path">Copy path</button><button class="btn btn-primary" id="again">Do another</button></div>
    <div class="notice info done-box"><b>Check that you can open it</b><p>Type the password once more to test it. It is not saved anywhere.</p>
      <div class="field"><input class="input" id="verify-pw" type="password" autocomplete="off" spellcheck="false" placeholder="Password" aria-label="Password to test"><button class="btn btn-soft" id="verify-btn" style="height:54px">Test it</button></div>
      <div id="verify-out" role="status" aria-live="polite"></div></div>
    <div class="notice warn done-box"><b>Sending it to someone?</b><p>Send the photo as a file or document. Chat apps shrink photos, and that destroys what is ${word} inside.</p></div></div>`;
};

async function pickOutput() {
  const p = await invoke("pick_output", { cover: S.cover.path, discreet: !!app.settings.discreet_mode });
  if (p) { S.output = p; flow.render(); }
}

export const flow = new Flow({
  root: $("page-hide"),
  steps: ["Photo", "Files", "Password", "Save"],
  title: () => t("hide.title"),
  doneTitle: () => "Done",
  stages: [stagePhoto, stageFiles, stagePassword, stageSave, stageDone],
  summary: () => [
    ["Photo", S.cover ? S.cover.name : null],
    ["Files", S.items.length ? `${S.items.length} ${S.items.length === 1 ? "file" : "files"}` : null],
    ["Password", S.password ? "Set" : null],
    ["Saved copy", S.output ? S.output.split(/[\\/]/).pop() : null],
  ],
  extra: () => (flow.step >= 1 ? fitMeter() : ""),
  canNext: (step) => {
    if (step === 0) return !!S.cover;
    if (step === 1) return S.items.length > 0;
    if (step === 2) return S.password.length > 0;
    return true;
  },
  nextLabel: (step) => (step === 3 ? (S.output ? t("hide.go") : "Choose where to save") : "Next"),
  hint: (step) => {
    if (step === 0) return S.cover ? "" : "Choose a photo to continue";
    if (step === 1) return S.items.length ? "" : "Add at least one file to continue";
    if (step === 2) return S.password ? "" : "Type a password to continue";
    return S.output ? "" : "Choose where to save the new photo";
  },
  busyLabel: () => t("hide.working"),
  busyHint: () => `Locking… ${Math.max(0, Math.round((Date.now() - S.t0) / 1000))} s. This is slow on purpose, to keep it strong.`,
  onCancel() {
    invoke("cancel_hide").catch(() => {});
    if (S.cancelNow) S.cancelNow();
  },
  async onNext(step) {
    if (step < 3) return true;
    if (!S.output) { await pickOutput(); return false; }
    flow.setBusy(true);
    S.t0 = Date.now();
    const tick = setInterval(() => flow.syncFooter(), 500);
    try {
      const work = invoke("hide", { req: { cover: S.cover.path, items: itemsForBackend(), password: S.password, output: S.output, quality: S.quality } });
      const stop = new Promise((res) => { S.cancelNow = () => res("cancelled"); });
      const winner = await Promise.race([work, stop]);
      if (winner === "cancelled") {
        work.catch(() => {});
        flow.busy = false;
        toast("Cancelled. Nothing was saved.");
        return false;
      }
      S.result = winner;
      S.password = "";
      S.strength = { score: 0, label: "" };
      setTimeout(petals, 250);
      flow.busy = false;
      return true;
    } catch (e) {
      toast(String(e));
      const n = $("next");
      n.classList.add("shake");
      setTimeout(() => n.classList.remove("shake"), 450);
      flow.busy = false;
      return false;
    } finally {
      clearInterval(tick);
      S.cancelNow = null;
    }
  },
  bind(step, stage) {
    const on = (sel, fn) => { const e = stage.querySelector(sel); if (e) e.addEventListener("click", fn); };
    on("#drop-cover", chooseCover);
    on("#change-cover", chooseCover);
    on("#drop-files", async () => addFiles(await invoke("pick_files")));
    on("#add-note", () => addNote());
    stage.querySelectorAll("[data-edit]").forEach((b) => b.addEventListener("click", () => {
      const i = +b.dataset.edit;
      if (S.items[i].kind === "note") addNote(i); else renameFile(i);
    }));
    stage.querySelectorAll("[data-up]").forEach((b) => b.addEventListener("click", () => moveItem(+b.dataset.up, -1)));
    stage.querySelectorAll("[data-down]").forEach((b) => b.addEventListener("click", () => moveItem(+b.dataset.down, 1)));
    on("#copy-path", async () => { try { await navigator.clipboard.writeText(S.result.output_path); toast("Path copied"); } catch { toast("Could not copy"); } });
    const vpw = stage.querySelector("#verify-pw");
    if (vpw) {
      watchCaps(vpw);
      const out = stage.querySelector("#verify-out");
      const test = async () => {
        if (!vpw.value) return;
        out.className = "verify";
        out.textContent = "Checking…";
        try {
          const n = await invoke("verify_output", { path: S.result.output_path, password: vpw.value });
          out.className = "verify ok";
          out.textContent = `It works. ${n} ${n === 1 ? "file was" : "files were"} found inside.`;
        } catch (e) {
          out.className = "verify bad";
          out.textContent = String(e);
        }
        vpw.value = "";
      };
      on("#verify-btn", test);
      vpw.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.stopPropagation(); test(); } });
    }
    on("#pick-out", pickOutput);
    on("#reveal", () => invoke("reveal", { path: S.result.output_path }));
    on("#again", () => {
      Object.assign(S, { cover: null, items: [], fit: null, password: "", strength: { score: 0, label: "" }, output: "", result: null, quality: app.settings.png_mode || 0 });
      flow.go(0);
    });
    stage.querySelectorAll("[data-rm]").forEach((b) => b.addEventListener("click", async () => {
      const at = +b.dataset.rm;
      const [removed] = S.items.splice(at, 1);
      await refreshFit();
      flow.render();
      toast(`Removed ${shownName(removed)}`, 7000, {
        label: "Undo",
        fn: async () => { S.items.splice(Math.min(at, S.items.length), 0, removed); await refreshFit(); flow.render(); },
      });
    }));
    S.items.forEach((i) => { delete i.fresh; });

    const pw = stage.querySelector("#pw");
    if (pw) {
      pw.focus();
      watchCaps(pw);
      on("#copy-pw", async () => {
        if (!S.password) { toast("Type or make a password first"); return; }
        try { await copyTemporarily(S.password, 30); toast("Copied. The clipboard is cleared in 30 seconds."); } catch { toast("Could not copy"); }
      });
      pw.addEventListener("input", async () => {
        S.password = pw.value;
        try { S.strength = await invoke("password_strength", { password: S.password }); } catch { /* ignore */ }
        stage.querySelector("#pw-label").textContent = S.strength.label;
        stage.querySelector(".strength").dataset.s = S.strength.score;
        flow.renderSummary();
        flow.syncFooter();
      });
      on("#show-pw", () => { pw.type = pw.type === "password" ? "text" : "password"; stage.querySelector("#show-pw").textContent = pw.type === "password" ? "Show" : "Hide"; });
      on("#gen-pw", async () => {
        const g = await invoke("generate_password");
        S.password = g.password;
        S.strength = { score: g.score, label: g.label };
        flow.render();
        stage.querySelector("#pw")?.setAttribute("type", "text");
        document.querySelector("#page-hide #pw").type = "text";
        toast("Password made. Write it down somewhere safe.");
      });
    }
    stage.querySelectorAll("#quality [data-q]").forEach((b) => b.addEventListener("click", () => {
      S.quality = +b.dataset.q;
      stage.querySelectorAll("#quality [data-q]").forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
    }));
  },
});

/** Called by the router for files dropped on the window while this page is open. */
export async function handleDrop(paths) {
  if (flow.step === 0) await setCover(await invoke("cover_from_path", { path: paths[0] }));
  else if (flow.step === 1) {
    const list = await invoke("files_from_paths", { paths });
    if (list.length < paths.length) toast(list.length ? "Folders were skipped. Only files can be added." : "Only files can be added, not folders.");
    await addFiles(list);
  }
}

/** Re-checks the fit after a setting that changes the numbers or wording (Discreet, compression). */
export function refit() {
  refreshFit().then(() => flow.render());
}

/** Keyboard shortcuts routed from main.js. */
export function shortcut(name) {
  if (name === "open") {
    if (flow.step === 0) return chooseCover();
    if (flow.step === 1) return invoke("pick_files").then(addFiles).catch((e) => toast(String(e)));
  }
  if (name === "note" && flow.step === 1) return addNote();
  if (name === "save") return flow.next();
}

/** Text pasted on the Files step becomes a note. */
export function pasteText(text) {
  if (flow.step !== 1 || !text.trim()) return false;
  addNote(undefined, text);
  return true;
}

export function resetDefaults() {
  S.quality = app.settings ? app.settings.png_mode || 0 : 0;
}
