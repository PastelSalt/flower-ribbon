// Router, theme, welcome card, idle lock and window-level events.
"use strict";
import { app, invoke, $, t, modal, icons, tauri, toast } from "./core.js";
import { shortcut as hideShortcut, pasteText } from "./hide.js";
import { shortcut as openShortcut } from "./open.js";
import * as hide from "./hide.js";
import * as open from "./open.js";
import { renderSettings, renderAbout, renderLab, handleLabDrop, setSettingsListener } from "./tools.js";

const pages = ["hide", "open", "lab", "settings", "about"];
const flows = { hide: hide.flow, open: open.flow };
let current = "hide";

function applySettings() {
  const s = app.settings;
  const html = document.documentElement;
  html.dataset.theme = s.theme_id === 1 ? "dark" : "light";
  html.dataset.discreet = s.discreet_mode ? "1" : "0";
  html.dataset.reduced = s.reduced_motion ? "1" : "0";
  document.querySelector('[data-page="hide"]').textContent = t("tab.hide");
  document.querySelector('[data-page="open"]').textContent = t("tab.open");
  const title = s.discreet_mode ? "Notes" : "Flower Ribbon";
  document.title = title;
  $("brand-name").textContent = title;
  try { tauri.window.getCurrentWindow().setTitle(title).catch(() => {}); } catch { /* not available */ }
  hide.flow.render();
  open.flow.render();
  hide.refit();
  armIdle();
}

function show(name) {
  current = name;
  pages.forEach((p) => { $("page-" + p).hidden = p !== name; });
  document.querySelectorAll(".tab").forEach((b) => b.setAttribute("aria-current", b.dataset.page === name ? "page" : "false"));
  $("tools").classList.toggle("on", ["lab", "settings", "about"].includes(name));
  closeMenu();
  app.flow = flows[name] || null;
  // The Back / Next bar lives inside the active wizard card, under the step.
  const bar = $("actionbar");
  bar.style.display = app.flow ? "" : "none";
  if (app.flow) app.flow.q(".f-actions").appendChild(bar);
  if (app.flow) app.flow.render();
  if (name === "settings") renderSettings();
  if (name === "about") renderAbout();
  if (name === "lab") renderLab();
  $("main").scrollTop = 0;
  const page = $("page-" + name);
  page.classList.remove("swap"); void page.offsetWidth; page.classList.add("swap");
}

// ---- Tools menu ---------------------------------------------------------------------------------
function closeMenu() { $("tools-menu").classList.remove("open"); $("tools").setAttribute("aria-expanded", "false"); }
$("credit").addEventListener("click", (e) => { e.preventDefault(); show("about"); });
$("tools").addEventListener("click", (e) => {
  e.stopPropagation();
  const m = $("tools-menu");
  const o = !m.classList.contains("open");
  m.classList.toggle("open", o);
  $("tools").setAttribute("aria-expanded", String(o));
  if (o) setTimeout(() => m.querySelector("button").focus(), 30);
});
// Arrow keys move through the menu; Escape closes it and returns focus to the button.
$("tools-menu").addEventListener("keydown", (e) => {
  const items = [...$("tools-menu").querySelectorAll("button")];
  const i = items.indexOf(document.activeElement);
  if (e.key === "ArrowDown") { e.preventDefault(); items[(i + 1) % items.length].focus(); }
  if (e.key === "ArrowUp") { e.preventDefault(); items[(i - 1 + items.length) % items.length].focus(); }
  if (e.key === "Escape") { e.stopPropagation(); closeMenu(); $("tools").focus(); }
});
document.addEventListener("click", closeMenu);
document.querySelectorAll("[data-page]").forEach((b) => b.addEventListener("click", () => show(b.dataset.page)));

// ---- Footer buttons and keys --------------------------------------------------------------------
$("next").addEventListener("click", () => app.flow && app.flow.next());
$("back").addEventListener("click", () => app.flow && app.flow.back());
function showHelp() {
  const rows = [["Ctrl + O", "Choose a photo (or add files on the Files step)"], ["Ctrl + N", "Write a note"], ["Ctrl + V", "Paste text as a note"], ["Ctrl + S", "Save the selected files, or finish saving"], ["Ctrl + L", "Lock an opened photo right away"], ["Enter", "Next step"], ["Esc", "Back one step"], ["?", "Show this list"]];
  modal({
    title: "Keyboard shortcuts",
    html: `<table class="keys">${rows.map(([k, d]) => `<tr><td><kbd>${k}</kbd></td><td>${d}</td></tr>`).join("")}</table><p class="lede" style="margin:12px 0 0;font-size:13.5px">You can also drop files anywhere on the window.</p>`,
    actions: [{ label: "Close", value: "x", kind: "btn-primary" }],
  });
}

document.addEventListener("paste", (e) => {
  if (current !== "hide" || document.querySelector(".modal-back")) return;
  if (e.target instanceof Element && e.target.closest("input, textarea")) return;
  const text = e.clipboardData ? e.clipboardData.getData("text/plain") : "";
  if (text && pasteText(text)) e.preventDefault();
});

document.addEventListener("keydown", (e) => {
  bump();
  const typingNow = e.target instanceof Element && e.target.closest("input, textarea, select");
  if (!document.querySelector(".modal-back")) {
    const mod = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    const page = current === "hide" ? hideShortcut : current === "open" ? openShortcut : null;
    if (mod && page && ["o", "s", "n", "l"].includes(k)) {
      e.preventDefault();
      const name = { o: "open", s: "save", n: "note", l: "lock" }[k];
      if (current === "hide" && name !== "lock") hideShortcut(name);
      else if (current === "open" && name !== "note") openShortcut(name);
      return;
    }
    if (mod && k === "l" && open.isOpen()) { e.preventDefault(); openShortcut("lock"); return; }
    if ((e.key === "?" || e.key === "F1") && !typingNow) { e.preventDefault(); showHelp(); return; }
  }
  if (e.key === "Escape" && $("tools-menu").classList.contains("open")) { closeMenu(); return; }
  if (!app.flow || document.querySelector(".modal-back")) return;
  const tag = e.target instanceof HTMLElement ? e.target.tagName : "";
  if (e.key === "Enter" && tag !== "BUTTON" && tag !== "TEXTAREA" && tag !== "SELECT") app.flow.next();
  const typing = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
  if (e.key === "Escape" && !app.flow.done && !typing) app.flow.back();
});

// ---- No browser chrome: the page should behave like an app, not a web page -----------------------
document.addEventListener("contextmenu", (e) => { if (!(e.target instanceof Element && e.target.closest("input, textarea"))) e.preventDefault(); });
document.addEventListener("keydown", (e) => {
  const k = e.key.toLowerCase();
  if (e.key === "F5" || (e.ctrlKey && ["r", "p", "u", "s"].includes(k))) e.preventDefault();
}, true);
document.addEventListener("wheel", (e) => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });

// ---- Files dropped on the window ----------------------------------------------------------------
tauri.event.listen("tauri://drag-enter", () => document.querySelectorAll(".drop").forEach((d) => d.classList.add("over")));
tauri.event.listen("tauri://drag-leave", () => document.querySelectorAll(".drop").forEach((d) => d.classList.remove("over")));
tauri.event.listen("tauri://drag-drop", async (ev) => {
  document.querySelectorAll(".drop").forEach((d) => d.classList.remove("over"));
  const paths = (ev.payload && ev.payload.paths) || [];
  if (!paths.length) return;
  if (current === "settings" || current === "about") show("hide"); // a drop from anywhere starts a new hide
  try {
    if (current === "hide") await hide.handleDrop(paths);
    else if (current === "open") await open.handleDrop(paths);
    else if (current === "lab") await handleLabDrop(paths);
  } catch (e) { toast(String(e)); }
});

// ---- Idle lock ----------------------------------------------------------------------------------
let idleTimer = 0;
function bump() { armIdle(); }
function armIdle() {
  clearTimeout(idleTimer);
  const mins = app.settings ? app.settings.idle_lock_minutes : 0;
  if (!mins || !open.isOpen()) return;
  idleTimer = setTimeout(() => {
    if (open.isOpen()) { open.lockNow(`Locked after ${mins} ${mins === 1 ? "minute" : "minutes"} without activity.`); }
  }, mins * 60_000);
}
["mousemove", "mousedown", "wheel", "touchstart"].forEach((n) => document.addEventListener(n, bump, { passive: true }));
document.addEventListener("visibilitychange", () => {
  if (document.hidden && app.settings.minimize_to_lock && open.isOpen()) open.lockNow("Locked because the window was hidden.");
});
// Re-arm when the open flow changes state.
const origRender = open.flow.render.bind(open.flow);
open.flow.render = () => { origRender(); armIdle(); };

// ---- Welcome card -------------------------------------------------------------------------------
async function welcome() {
  const r = await modal({
    title: "Welcome to Flower Ribbon",
    html: `<div class="welcome"><img src="logo.png" alt="" width="72" height="72"><p class="lede" style="margin:0">Hide private files inside an ordinary photo, locked with a password. It takes four short steps, and your original photo is never changed.</p></div>
      <ul class="ticks"><li><b>Hide a file</b> picks a photo, your files and a password.</li><li><b>Open a photo</b> shows what is inside, in memory first.</li><li><b>Tools</b> has the Photo lab, Settings and About.</li></ul>
      <label class="inline-check"><input type="checkbox" id="welcome-show" ${app.settings.show_onboarding_on_startup ? "checked" : ""}> Show this on startup</label>
      <div class="welcome-by">A free app by <img src="brand/moekoworks-logo.svg" alt="Moeko Works"></div>`,
    actions: [{ label: "Skip", value: "skip" }, { label: "Try the sample photo", value: "sample", kind: "btn-primary" }],
    read: (box) => box.querySelector("#welcome-show").checked,
  });
  const show = r ? r.data : app.settings.show_onboarding_on_startup;
  if (show !== app.settings.show_onboarding_on_startup) {
    app.settings = await invoke("set_settings", { settings: { ...app.settings, show_onboarding_on_startup: show } });
  }
  if (r && r.value === "sample") { show_("open"); await open.startSample(); }
}
const show_ = show;

// ---- Start --------------------------------------------------------------------------------------
(async function start() {
  await invoke("lock").catch(() => {}); // a reload must never leave an unlocked vault behind
  app.settings = await invoke("get_settings");
  hide.resetDefaults();
  setSettingsListener(() => { applySettings(); });
  applySettings();
  show("hide");
  const launched = await invoke("launch_path").catch(() => null);
  if (launched) { show("open"); await open.useLaunchContainer(launched); }
  else if (app.settings.show_onboarding_on_startup) setTimeout(welcome, 350);
})();
