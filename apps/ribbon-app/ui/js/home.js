// Home: an experimental landing page with the onboarding built in: look, how it works, quick start.
"use strict";
import { app, esc, $ } from "./core.js";
import { mountLook, updateSettings } from "./look.js";
import { helpButton } from "./help.js";

const svg = (p) => `<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">${p}</svg>`;
const STEPS = [
  [svg('<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="9" cy="10" r="2"/><path d="m21 16-5-5-8 9"/>'), "Pick a photo", "Any PNG or JPEG. Your original is never changed."],
  [svg('<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5M9 13h6M9 17h4"/>'), "Add your files", "Any files, or type a note. A meter shows if it fits."],
  [svg('<rect x="5" y="11" width="14" height="9" rx="2.5"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>'), "Set a password", "It locks everything. There is no way to recover it."],
  [svg('<path d="M12 4v11M7 10l5 5 5-5"/><path d="M5 20h14"/>'), "Save the new photo", "It looks the same. Check that you can open it, then share it."],
];

const art = `<svg viewBox="0 0 340 340" aria-hidden="true"><g transform="rotate(-5 170 170)"><rect x="40" y="50" width="260" height="230" rx="22" style="fill:var(--surface)"/><rect x="54" y="64" width="232" height="170" rx="14" style="fill:var(--gold-soft)"/><circle cx="222" cy="110" r="26" style="fill:var(--gold)"/><path d="M54 214 Q110 150 160 200 T286 180 V234 H54Z" style="fill:var(--green);opacity:.75"/><path d="M54 226 Q120 190 180 222 T286 208 V234 H54Z" style="fill:var(--gold-text);opacity:.45"/><rect x="54" y="248" width="120" height="10" rx="5" style="fill:var(--line)"/><rect x="54" y="264" width="80" height="8" rx="4" style="fill:var(--line)"/></g><g transform="translate(240 248)"><circle r="42" style="fill:var(--gold)"/><rect x="-15" y="-4" width="30" height="24" rx="6" style="fill:var(--on-gold)"/><path d="M-10 -4 v-9 a10 10 0 0 1 20 0 v9" fill="none" style="stroke:var(--on-gold)" stroke-width="5" stroke-linecap="round"/></g></svg>`;

let actions = { go: () => {}, sample: () => {} };
export function initHome(a) { actions = a; }

export function renderHome() {
  const root = $("page-home");
  const D = !!app.settings.discreet_mode;
  const steps = D ? [STEPS[0], [STEPS[1][0], "Add files", "Any files, or type a note. A meter shows if it fits."], [STEPS[2][0], "Set a password", "It protects everything. A lost password cannot be recovered."], [STEPS[3][0], "Save the new file", "Check that you can open it, then share it."]] : STEPS;
  const photoStep = D ? [STEPS[0][0], "Pick a photo", "Any PNG or JPEG. Your original is never changed."] : STEPS[0];
  steps[0] = photoStep;
  const first = !!app.settings.show_onboarding_on_startup;
  root.innerHTML = `<div class="page-head" style="margin-bottom:6px">${helpButton("home")}</div>
    <section class="hero">
      <div>
        <span class="exp-pill">Experimental home</span>
        <h1>${D ? "Keep your files together." : "Hide private files inside an ordinary photo."}</h1>
        <p class="lede">${D ? "Attach files to a photo and protect them with a password. Open them again whenever you need. Offline and portable." : "Lock your files with a password, tuck them inside a picture that looks completely normal, and open them again whenever you need. Free, offline and portable."}</p>
        <div class="cta"><button class="btn btn-primary" data-go="hide">${D ? "Attach files" : "Hide a file"}</button><button class="btn btn-soft" data-go="open">Open a photo</button><button class="btn btn-soft" id="home-sample">Try the sample photo</button></div>
      </div>
      <div class="hero-art">${art}</div>
    </section>

    <div class="home-step"><span class="n">1</span><div><h2>${first ? "Welcome! How should it look?" : "How should it look?"}</h2><span class="s">Pick a theme, an accent colour and a background. You can change all of this later in Settings.</span></div></div>
    <section class="look-card"><div id="home-look"></div>
      <div class="look-foot"><span class="s-note" style="margin:0">Looks are kept until you close the app. Save them next to the app in Settings.</span><button class="btn btn-soft btn-small" data-go="settings">More looks and options</button></div>
    </section>

    <div class="home-step" style="margin-top:26px"><span class="n">2</span><div><h2>How it works</h2><span class="s">${D ? "Attaching takes four short steps." : "Hiding takes four short steps."}</span></div></div>
    <ol class="how">${steps.map(([ic, t, d]) => `<li><span class="ic">${ic}</span><b>${esc(t)}</b><p>${esc(d)}</p></li>`).join("")}</ol>
    <p class="how-open"><b>Opening a photo</b> is three steps: choose the photo, enter the password, then look at and save your files. Nothing touches your disk until you save.</p>

    <div class="home-step" style="margin-top:26px"><span class="n">3</span><div><h2>Good to know</h2><span class="s">The short version of the small print.</span></div></div>
    <div class="facts"><span class="fact">Works offline</span><span class="fact">Nothing written to the Registry or AppData</span><span class="fact">Files from version 1.0 still open</span><span class="fact">${D ? "Send photos as files, not through chat apps" : "Send photos as files, not through chat apps"}</span></div>

    <div class="home-foot">
      <label class="inline-check"><input type="checkbox" id="home-startup" ${app.settings.show_onboarding_on_startup ? "checked" : ""}> Show this page when the app starts</label>
      <span>A free app by <a class="logo-link" href="https://moekoworks.vercel.app/" data-ext title="Visit the Moeko Works website"><img src="brand/moekoworks-logo.svg" alt="Moeko Works"></a></span>
    </div>`;
  mountLook($("home-look"), { all: false });
  root.querySelectorAll("[data-go]").forEach((b) => b.addEventListener("click", () => actions.go(b.dataset.go)));
  $("home-sample").addEventListener("click", () => actions.sample());
  $("home-startup").addEventListener("change", (e) => updateSettings({ show_onboarding_on_startup: e.target.checked }));
}