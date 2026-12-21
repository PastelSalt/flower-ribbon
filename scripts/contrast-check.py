#!/usr/bin/env python3
"""WCAG contrast gate for the app themes (Tea Party, Midnight Tea, Discreet light and dark).

Reads the colour tokens straight from `apps/ribbon-app/ui/style.css` and `pages.css`, so the check
can never drift from what the app really uses. Text pairs need 4.5:1; UI outlines need 3:1.
Exit code 1 on any failure.
"""
import pathlib
import re
import sys

UI = pathlib.Path(__file__).resolve().parent.parent / "apps/ribbon-app/ui"
HEX = re.compile(r"--([a-z0-9-]+)\s*:\s*(#[0-9a-fA-F]{6})\b")


def block_vars(css, selector):
    """Colour variables declared in the first rule whose selector is exactly `selector`."""
    m = re.search(re.escape(selector) + r"\s*\{(.*?)\}", css, re.S)
    return {k: v[1:].lower() for k, v in HEX.findall(m.group(1))} if m else {}


def lum(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    c = [v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4 for v in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def ratio(a, b):
    la, lb = sorted((lum(a), lum(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def pairs(t):
    text, ui = 4.5, 3.0
    out = []
    for s in ("canvas", "surface", "surface-2"):
        out.append((f"ink on {s}", t["ink"], t[s], text))
        out.append((f"muted on {s}", t["muted"], t[s], text))
        out.append((f"gold-text on {s}", t["gold-text"], t[s], text))
        for n in ("green", "amber", "red"):
            out.append((f"{n} on {s}", t[n], t[s], text))
    out.append(("line-strong on surface (outlines)", t["line-strong"], t["surface"], ui))
    out.append(("on-gold on gold", t["on-gold"], t["gold"], text))
    out.append(("on-gold on gold-hover", t["on-gold"], t["gold-hover"], text))
    out.append(("ink on gold-soft", t["ink"], t["gold-soft"], text))
    out.append(("gold-text on gold-soft", t["gold-text"], t["gold-soft"], text))
    out.append(("ink on input", t["ink"], t["input-bg"], text))
    for n in ("green", "amber", "red"):
        out.append((f"{n} on {n}-soft", t[n], t[f"{n}-soft"], text))
    return out


def main():
    css = (UI / "style.css").read_text(encoding="utf-8") + "\n" + (UI / "pages.css").read_text(encoding="utf-8")
    base = {}
    for m in re.finditer(r":root\s*\{(.*?)\}", css, re.S):
        base.update({k: v[1:].lower() for k, v in HEX.findall(m.group(1))})
    dark = block_vars(css, '[data-theme="dark"]')
    discreet = block_vars(css, '[data-discreet="1"]')
    discreet_dark = block_vars(css, '[data-discreet="1"][data-theme="dark"]')
    themes = {
        "Tea Party": base,
        "Midnight Tea": {**base, **dark},
        "Discreet": {**base, **discreet},
        "Discreet dark": {**base, **dark, **discreet, **discreet_dark},
    }
    failures = 0
    for name, t in themes.items():
        missing = [k for k in ("ink", "muted", "canvas", "surface", "surface-2", "gold", "gold-hover", "gold-soft",
                               "gold-text", "on-gold", "line-strong", "input-bg", "green", "green-soft", "amber",
                               "amber-soft", "red", "red-soft") if k not in t]
        if missing:
            print(f"STALE  {name}: tokens not found in the CSS: {', '.join(missing)}")
            failures += 1
            continue
        for label, fg, bg, need in pairs(t):
            r = ratio(fg, bg)
            if r < need:
                print(f"FAIL   {name}: {label} {r:.2f}:1 < {need}:1  (#{fg} on #{bg})")
                failures += 1
    print("contrast check:", "FAILED" if failures else "passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
