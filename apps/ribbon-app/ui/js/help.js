// Help: a "?" button on every page opens step-by-step instructions (it opens on the current step).
"use strict";
import { app, modal, esc } from "./core.js";

const HIDE_STEPS = [
  ["Choose a photo", ["Pick the photo that will carry your files. PNG and JPEG both work.", "Bigger photos hold more. The size under the photo tells you roughly how much fits.", "Your original photo is never changed. A new copy is saved at the end.", "Tip: you can drop a photo anywhere on the window, or press Ctrl + O."]],
  ["Add your files", ["Add any files, or choose Write a note to type text straight in.", "The Will it fit? box on the right turns from green to red as the photo fills up. Over red, the photo still works but gets bigger.", "The pencil renames a file inside the photo (the file on your computer keeps its name). The arrows reorder, and the X removes. Removed by mistake? Press Undo in the message that appears.", "Tip: you can paste text with Ctrl + V to make a note."]],
  ["Lock it with a password", ["Type a password, or press Make me a strong one for a long random one. Copy it and keep it somewhere safe.", "There is no way to recover a lost password. Nobody, including us, can open the photo without it.", "More options > Hiding quality: Simple is fastest. Best is hardest to detect but holds less and takes longer."]],
  ["Save", ["Press Choose where to save, then Hide my files. It takes a few seconds on purpose, and you can Cancel while it works.", "When it finishes, type the password into Check that you can open it. That proves the password works before you send the photo anywhere.", "Send the finished photo as a file or document. Chat apps shrink photos, and that destroys what is inside."]],
];
const OPEN_STEPS = [
  ["Choose the photo", ["Pick the photo that is carrying files. Drop it on the window, or press Ctrl + O.", "Not sure how this works? Try the sample photo. Its password is ribbon."]],
  ["Enter the password", ["Type the password that was used when the files were hidden.", "After a wrong guess the app waits a moment before you can try again.", "If it never opens, the photo may have been re-saved or shrunk by a chat app. Ask for the original file."]],
  ["Look at your files", ["Click a file to preview it. Nothing is written to your disk yet.", "Tick the files you want and press Save selected. You choose the folder, and nothing is ever overwritten.", "Press Lock it again (or Ctrl + L) to wipe everything from memory. The app also locks by itself when idle."]],
];
const PAGES = {
  home: { title: "Home", intro: "A quick start. Pick how the app looks, see how it works, then jump in.", sections: [["What is on this page", ["Look: choose a theme, accent colour and background pattern. Everything can be changed later in Settings.", "How it works: the four steps of hiding files, and the three steps of opening them.", "Buttons at the top start hiding, opening, or the sample photo."]], ["Do not want this page?", ["Untick Show this page when the app starts at the bottom. The app then opens on Hide a file."]]] },
  lab: { title: "Photo lab", intro: "Try a photo before you use it for real. Nothing is saved.", sections: [["How to use it", ["Choose a photo and a file to test with.", "Pick a quality, then press Run the check.", "The slider compares the original with the changed photo.", "The numbers say how much of the picture changed. Passing the checks shows resistance to simple inspection, not to expert analysis."]]] },
  settings: { title: "Settings", intro: "Looks apply straight away. Safety options change how the app behaves.", sections: [["Looks", ["Theme, accent colour and pattern change the colours. Text size, layout, corners and font change the shape.", "Reset looks puts every appearance option back to the default."]], ["Privacy and safety", ["Discreet mode uses plain wording and hides the app name.", "Lock when idle closes an opened photo after a while with no activity."]], ["Keeping your settings", ["Settings are forgotten when you close the app unless you press Save settings next to the app. That writes one small file in the same folder. The app never writes to the Registry or AppData."]]] },
  about: { title: "About", intro: "What the app does, what it does not do, and who made it.", sections: [["Good to know", ["Chat apps re-compress photos and destroy what is inside. Send the photo as a file.", "Anyone who holds your original photo can compare the two. Never reuse a public photo."]]] },
};

export const words = (s) => (app.settings && app.settings.discreet_mode
  ? s.replace(/\bHide my files\b/g, "Export").replace(/\bhidden\b/gi, "attached").replace(/\bhiding\b/gi, "attaching").replace(/\bhide\b/gi, "attach").replace(/\bsecret\b/gi, "private")
  : s);

function stepList(steps, current) {
  return steps.map(([title, lines], i) => `<details ${i === current ? "open" : ""}><summary><span class="n">${i + 1}</span>${esc(words(title))}${i === current ? '<span class="here">You are here</span>' : ""}</summary><ul>${lines.map((l) => `<li>${esc(words(l))}</li>`).join("")}</ul></details>`).join("");
}

export function helpButton(page) {
  return `<button class="help-btn" data-help="${page}" aria-label="Help for this page" title="Help for this page"><span class="q">?</span>Help</button>`;
}

/** Opens the help for a page. `getStep(page)` tells which wizard step is showing. */
export function showHelp(page, getStep = () => 0) {
  let title, intro, body;
  if (page === "hide") {
    title = "Help: hiding files"; intro = "Four short steps. Open the step you need.";
    body = stepList(HIDE_STEPS, getStep("hide"));
  } else if (page === "open") {
    title = "Help: opening a photo"; intro = "Three short steps. Open the step you need.";
    body = stepList(OPEN_STEPS, getStep("open"));
  } else {
    const p = PAGES[page] || PAGES.home;
    title = `Help: ${p.title}`; intro = p.intro;
    body = p.sections.map(([t, lines]) => `<details open><summary><span class="n">i</span>${esc(words(t))}</summary><ul>${lines.map((l) => `<li>${esc(words(l))}</li>`).join("")}</ul></details>`).join("");
  }
  return modal({
    title: words(title),
    html: `<p class="lede" style="margin:0 0 10px">${esc(words(intro))}</p><div class="help-body">${body}</div><div class="notice info help-tip"><b>Shortcuts</b><p>Press <b>?</b> any time for the keyboard shortcuts.</p></div>`,
    actions: [{ label: "Got it", value: "ok", kind: "btn-primary" }],
  });
}