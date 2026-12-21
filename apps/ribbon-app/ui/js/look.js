// Looks: theme, accent colour, pattern, size, density, corners, font. Shared by Settings and Home.
"use strict";
import { app, invoke, esc, icons } from "./core.js";

export const THEMES = [
  { id: 0, name: "Tea Party", note: "Light and warm", colors: ["#f7efdf", "#fffdf8", "#e8b84b"] },
  { id: 1, name: "Midnight Tea", note: "Dark and cozy", colors: ["#1c1511", "#291f19", "#e8b84b"] },
  { id: 2, name: "Match my system", note: "Follows Windows", colors: ["#f7efdf", "#1c1511", "#e8b84b"] },
  { id: 3, name: "Matcha Latte", note: "Soft green", colors: ["#eef3e4", "#fbfdf6", "#8fc79b"] },
  { id: 4, name: "Strawberry Milk", note: "Soft pink", colors: ["#fbeef0", "#fffafa", "#e68aa3"] },
  { id: 5, name: "Blueberry Night", note: "Deep blue", colors: ["#12162a", "#1a2038", "#7db4e8"] },
];
export const ACCENTS = [["Honey", "#e8b84b"], ["Rose", "#e68aa3"], ["Sage", "#8fc79b"], ["Sky", "#7db4e8"], ["Lavender", "#b49af2"], ["Tangerine", "#f3a05c"], ["Graphite", "#98a4b6"]];
export const PATTERNS = [[0, "None"], [1, "Dots"], [2, "Stripes"], [3, "Flowers"], [4, "Glow"], [5, "Grid"], [6, "Hearts"], [7, "Stars"]];

let listener = () => {};
export function setSettingsListener(fn) { listener = fn; }

/** Saves a change to the in-memory settings and tells the page to repaint. */
export async function updateSettings(patch) {
  app.settings = await invoke("set_settings", { settings: { ...app.settings, ...patch } });
  listener();
}

function resolve(s) {
  const id = s.theme_id;
  if (id === 1) return { dark: true, skin: "" };
  if (id === 2) return { dark: window.matchMedia("(prefers-color-scheme: dark)").matches, skin: "" };
  if (id === 3) return { dark: false, skin: "matcha" };
  if (id === 4) return { dark: false, skin: "strawberry" };
  if (id === 5) return { dark: true, skin: "blueberry" };
  return { dark: false, skin: "" };
}

/** Puts every look setting on the <html> element, where the style sheets pick it up. */
export function applyLook(s) {
  const el = document.documentElement;
  const { dark, skin } = resolve(s);
  el.dataset.theme = dark ? "dark" : "light";
  if (skin) el.dataset.skin = skin; else delete el.dataset.skin;
  el.dataset.accent = String(s.accent_id || 0);
  el.dataset.pattern = String(s.pattern_id || 0);
  el.dataset.patsub = s.pattern_subtle ? "1" : "0";
  el.dataset.glass = s.card_glassy ? "1" : "0";
  el.dataset.density = String(s.density || 0);
  el.dataset.corners = String(s.corners || 0);
  el.dataset.font = String(s.font_id || 0);
  el.dataset.contrast = s.high_contrast ? "1" : "0";
  el.style.setProperty("--ui-zoom", String((s.ui_scale || 100) / 100));
}

const themeCard = (t, on) => `<button class="theme-card" data-theme-id="${t.id}" aria-pressed="${on}"><span class="sw">${t.colors.map((c) => `<i style="background:${c}"></i>`).join("")}</span><b>${esc(t.name)}</b><small>${esc(t.note)}</small></button>`;

/**
 * Draws the look controls into `el` and keeps them in step with the settings.
 * `all` shows every theme; otherwise only the three most common ones.
 */
export function mountLook(el, { all = true } = {}) {
  const paint = () => {
    const s = app.settings;
    const themes = all ? THEMES : THEMES.slice(0, 3);
    el.innerHTML = `
      <div class="look-row"><b>Theme</b><div class="theme-cards">${themes.map((t) => themeCard(t, s.theme_id === t.id)).join("")}</div></div>
      <div class="look-row"><b>Accent colour</b><div class="swatches">${ACCENTS.map(([n, c], i) => `<button class="swatch" data-accent-id="${i}" style="background:${c}" title="${esc(n)}" aria-label="${esc(n)} accent" aria-pressed="${s.accent_id === i}"></button>`).join("")}</div></div>
      <div class="look-row"><b>Background pattern</b><div class="patterns">${PATTERNS.map(([i, n]) => `<button class="pat" data-pattern-id="${i}" aria-pressed="${s.pattern_id === i}" aria-label="${esc(n)} pattern"><i data-p="${i}"></i><span>${esc(n)}</span></button>`).join("")}</div></div>`;
    el.querySelectorAll("[data-theme-id]").forEach((b) => b.addEventListener("click", async () => { await updateSettings({ theme_id: +b.dataset.themeId }); paint(); }));
    el.querySelectorAll("[data-accent-id]").forEach((b) => b.addEventListener("click", async () => { await updateSettings({ accent_id: +b.dataset.accentId }); paint(); }));
    el.querySelectorAll("[data-pattern-id]").forEach((b) => b.addEventListener("click", async () => { await updateSettings({ pattern_id: +b.dataset.patternId }); paint(); }));
  };
  paint();
}

export const LOOK_DEFAULTS = { theme_id: 0, accent_id: 0, pattern_id: 1, pattern_subtle: true, card_glassy: true, ui_scale: 100, density: 0, corners: 0, font_id: 0, high_contrast: false };
export { icons };