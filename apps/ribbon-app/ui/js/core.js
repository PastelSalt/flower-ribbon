// Shared helpers and the step-by-step "Flow" engine used by the Hide and Open pages.
"use strict";

export const tauri = window.__TAURI__;
export const invoke = (cmd, args) => tauri.core.invoke(cmd, args);
export const $ = (id) => document.getElementById(id);

/** Mutable app-wide state: current settings and the page that owns the footer. */
export const app = { settings: null, flow: null };

export const icons = {
  upload: '<svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V5M7 9.5 12 4.5l5 5"/><path d="M5 15v3a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-3"/></svg>',
  check: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>',
  x: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>',
  arrow: '<svg class="arrow" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg>',
  lock: '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="11" width="14" height="9" rx="2.5"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>',
  edit: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 20h4L19 9l-4-4L4 16v4z"/><path d="m13.5 6.5 4 4"/></svg>',
  up: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m6 15 6-6 6 6"/></svg>',
  down: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>',
  chevron: '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>',
};

export function esc(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

export function toast(msg, ms = 3400, action = null) {
  const t = $("toast");
  t.textContent = msg;
  if (action) {
    const b = document.createElement("button");
    b.className = "toast-btn";
    b.textContent = action.label;
    b.addEventListener("click", () => { t.classList.remove("show"); clearTimeout(toast.h); action.fn(); });
    t.append(b);
  }
  t.classList.add("show");
  clearTimeout(toast.h);
  toast.h = setTimeout(() => t.classList.remove("show"), ms);
}

// Wording that changes in Discreet mode (neutral, no "secret" or "hidden").
const WORDS = {
  "tab.hide": ["Hide a file", "Attach"],
  "tab.open": ["Open a photo", "Open"],
  "hide.title": ["Hide files inside a photo", "Attach files to a photo"],
  "hide.photoLede": ["Pick the photo that will carry your files. Nobody looking at it will see any change.", "Pick the photo to attach your files to."],
  "hide.filesTitle": ["What should we hide?", "Which files?"],
  "hide.filesLede": ["Add the files you want to keep private. You can add as many as you like.", "Add the files to attach. You can add as many as you like."],
  "hide.go": ["Hide my files", "Export"],
  "hide.done": ["All wrapped up", "Export complete"],
  "hide.working": ["Hiding…", "Working…"],
  "open.title": ["Open a photo", "Open a photo"],
  "open.photoLede": ["Choose the photo that is carrying your files.", "Choose the photo to open."],
};
export function t(key) {
  const w = WORDS[key];
  return w ? w[app.settings && app.settings.discreet_mode ? 1 : 0] : key;
}

/** Shows a "Caps Lock is on" note under a password field while the key is active. */
export function watchCaps(input) {
  const field = input.closest(".field");
  if (!field) return;
  const note = document.createElement("div");
  note.className = "caps-warn";
  note.hidden = true;
  note.textContent = "Caps Lock is on";
  field.after(note);
  const upd = (e) => { note.hidden = !(e.getModifierState && e.getModifierState("CapsLock")); };
  input.addEventListener("keydown", upd);
  input.addEventListener("keyup", upd);
  input.addEventListener("blur", () => { note.hidden = true; });
}

/** Copies text, then wipes the clipboard after `secs` seconds (used for generated passwords). */
export async function copyTemporarily(text, secs = 30) {
  await navigator.clipboard.writeText(text);
  clearTimeout(copyTemporarily.h);
  copyTemporarily.h = setTimeout(() => { navigator.clipboard.writeText("").catch(() => {}); }, secs * 1000);
}

export function ext(name) {
  const i = name.lastIndexOf(".");
  return i > 0 ? name.slice(i + 1, i + 5) : "file";
}

// ---- Modal ------------------------------------------------------------------------------------
/**
 * Shows a dialog. `actions` are { label, value, kind } buttons; resolves with the clicked value
 * (or null when dismissed). `onOpen(box)` can wire up inputs; `read(box)` returns extra data.
 */
export function modal({ title, html, actions, onOpen, read, dismissible = true }) {
  return new Promise((resolve) => {
    const back = document.createElement("div");
    back.className = "modal-back";
    back.innerHTML = `<div class="modal" role="dialog" aria-modal="true" aria-label="${esc(title)}"><h2>${esc(title)}</h2><div class="modal-body">${html}</div><div class="modal-actions">${actions
      .map((a, i) => `<button class="btn ${a.kind || "btn-soft"}" data-i="${i}">${esc(a.label)}</button>`)
      .join("")}</div></div>`;
    document.body.appendChild(back);
    const box = back.querySelector(".modal");
    const close = (value) => {
      back.classList.add("out");
      document.removeEventListener("keydown", onKey, true);
      setTimeout(() => back.remove(), 180);
      resolve(value);
    };
    const onKey = (e) => {
      if (e.key === "Escape" && dismissible) { e.stopPropagation(); close(null); }
      if (e.key === "Tab") {
        // keep keyboard focus inside the dialog
        const f = [...box.querySelectorAll("button, input, textarea, select, [href]")].filter((x) => !x.disabled);
        if (!f.length) return;
        const first = f[0], last = f[f.length - 1];
        if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
        else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
      }
    };
    document.addEventListener("keydown", onKey, true);
    back.addEventListener("mousedown", (e) => { if (e.target === back && dismissible) close(null); });
    const shownAt = Date.now();
    back.querySelectorAll("[data-i]").forEach((b) => b.addEventListener("click", () => {
      // A dialog that pops up on its own can catch a stray click or key press meant for the window
      // behind it. Ignore anything in the first moments after it appears.
      if (Date.now() - shownAt < 400) return;
      const a = actions[+b.dataset.i];
      close({ value: a.value, data: read ? read(box) : null });
    }));
    if (onOpen) onOpen(box, close);
    const first = box.querySelector("[autofocus], input, textarea, .btn-primary");
    if (first) first.focus();
  });
}

export function petals() {
  if (app.settings && (app.settings.reduced_motion || app.settings.celebrate === false)) return;
  const colors = ["#e8b84b", "#fce8a6", "#f4c3a8", "#fffdf8", "#d49635"];
  for (let i = 0; i < 46; i++) {
    const p = document.createElement("i");
    p.className = "petal";
    p.style.left = Math.random() * 100 + "vw";
    p.style.background = colors[i % colors.length];
    p.style.setProperty("--dx", Math.random() * 160 - 80 + "px");
    p.style.setProperty("--rot", Math.random() * 900 - 450 + "deg");
    p.style.animationDuration = 2.4 + Math.random() * 2.2 + "s";
    p.style.animationDelay = Math.random() * 0.9 + "s";
    document.body.appendChild(p);
    setTimeout(() => p.remove(), 6500);
  }
}

// ---- Flow engine ------------------------------------------------------------------------------
/**
 * A page with a stepper, a stage that changes per step, a "Your choices" side panel and the shared
 * footer. Config: root, title(), doneTitle(), steps[], stages[] (one fn per step plus a done fn),
 * summary() -> [[label, value|null]], extra() -> html, canNext(step), nextLabel(step),
 * backLabel(step), hint(step), bind(step, stageEl), onNext(step) (return false to stay),
 * onBack(step) (handles going back itself), showFooterWhenDone.
 */
export class Flow {
  constructor(cfg) {
    Object.assign(this, cfg);
    this.step = 0;
    this.busy = false;
    this.last = -1;
    this.prevDone = {};
  }
  q(sel) { return this.root.querySelector(sel); }
  get done() { return this.step >= this.steps.length; }

  go(n) { this.step = n; this.render(); }

  async next() {
    if (this.busy || this.done || !this.canNext(this.step)) return;
    const r = await this.onNext(this.step);
    if (r === false) { this.render(); return; }
    this.go(this.step + 1);
  }

  async back() {
    if (this.busy) { if (this.onCancel) this.onCancel(); return; }
    if (this.step === 0 || this.done) return;
    if (this.onBack) await this.onBack(this.step);
    else this.go(this.step - 1);
  }

  setBusy(b) { this.busy = b; this.render(); }

  render() {
    const stage = this.q(".f-stage");
    const changed = this.last !== this.step;
    stage.className = "stage f-stage" + (changed ? " enter" + (this.last > this.step ? " back" : "") : "");
    this.last = this.step;
    stage.innerHTML = (this.stages[this.step] || (() => ""))();

    this.q(".f-title").textContent = this.done ? this.doneTitle() : this.title();
    this.q(".f-wizard").style.gridTemplateColumns = this.done ? "1fr" : "";
    this.q(".f-summary").style.display = this.done ? "none" : "";
    this.renderStepper();
    this.renderSummary();
    if (app.flow === this) this.syncFooter();
    if (this.bind) this.bind(this.step, stage);
    if (changed && app.flow === this) {
      // Screen readers and keyboard users land on the new step heading.
      const h = stage.querySelector("h2");
      if (h) { h.tabIndex = -1; h.focus({ preventScroll: true }); }
    }
  }

  renderStepper() {
    const el = this.q(".f-stepper");
    if (this.done) { el.innerHTML = ""; return; }
    el.innerHTML = this.steps.map((name, i) => {
      const cls = i < this.step ? "done" : i === this.step ? "current" : "";
      const dot = i < this.step ? icons.check : i + 1;
      const inner = `<span class="dot">${dot}</span><span>${esc(name)}</span>`;
      return `<li class="${cls}" ${i === this.step ? 'aria-current="step"' : ""}>${i < this.step ? `<button data-go="${i}" aria-label="Go back to ${esc(name)}">${inner}</button>` : inner}</li>`;
    }).join("");
    el.querySelectorAll("[data-go]").forEach((b) => b.addEventListener("click", () => {
      if (this.busy) return;
      if (this.onJump) this.onJump(+b.dataset.go); else this.go(+b.dataset.go);
    }));
  }

  renderSummary() {
    const rows = this.summary();
    const html = rows.map(([k, v]) =>
      `<li class="${v ? "done" : ""}${v && !this.prevDone[k] ? " just" : ""}"><span class="tick">${icons.check}</span><div><div class="k">${esc(k)}</div><div class="v">${v ? esc(v) : "Not chosen yet"}</div></div></li>`).join("");
    this.q(".f-sumbody").innerHTML = `<h3>Your choices</h3><ul>${html}</ul>${this.extra ? this.extra() : ""}`;
    this.prevDone = Object.fromEntries(rows.map(([k, v]) => [k, !!v]));
  }

  syncFooter() {
    const bar = $("actionbar"), next = $("next"), back = $("back");
    bar.style.display = this.done && !this.showFooterWhenDone ? "none" : "";
    if (this.done && !this.showFooterWhenDone) return;
    const step = Math.min(this.step, this.steps.length - 1);
    back.textContent = this.busy && this.onCancel ? "Cancel" : this.backLabel ? this.backLabel(step) : "Back";
    back.disabled = this.busy ? !this.onCancel : this.step === 0;
    const was = next.disabled;
    next.disabled = !this.canNext(step) || this.busy;
    next.innerHTML = this.busy
      ? `<span class="busy-ring"></span> ${esc(this.busyLabel ? this.busyLabel() : "Working…")}`
      : `${this.nextLabel(step)}${icons.arrow}`;
    if (was && !next.disabled) { next.classList.remove("ready"); void next.offsetWidth; next.classList.add("ready"); }
    $("hint").textContent = this.busy ? (this.busyHint ? this.busyHint() : "") : this.hint(step);
  }
}
