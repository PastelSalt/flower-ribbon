#!/usr/bin/env python3
"""WCAG contrast gate for the Mami themes (v1.1, V11-5C).

Pairs mirror `apps/ribbon-ui/ui/theme.slint`. Every hex used here must still appear in that file,
so a retuned token cannot silently drift away from this check. Exit code 1 on any failure.
Text pairs need 4.5:1; UI outlines and large/bold labels need 3:1.
"""
import pathlib
import re
import sys

THEME = pathlib.Path(__file__).resolve().parent.parent / "apps/ribbon-ui/ui/theme.slint"

LIGHT = dict(canvas="fdf9f0", sidebar="f5ecd9", card="fffdf8", soft="f5ecd9", input="ffffff",
             text="2a1d15", muted="6b5848", accent="e8b84b", accent_soft="fce8a6",
             accent_text="7a5410", on_accent="2a1d15", border_strong="917647",
             green="44723f", green_bg="e9f1df", yellow="85520a", yellow_bg="fbefd0",
             red="9f3a2a", red_bg="f8e3dc", focus="2a1d15")
DARK = dict(canvas="1c1511", sidebar="241a14", card="291f19", soft="33261e", input="1c1511",
            text="f5ecd9", muted="b5a392", accent="e8b84b", accent_soft="4a3a1c",
            accent_text="e8b84b", on_accent="1c1511", border_strong="8a7360",
            green="9cc99a", green_bg="243222", yellow="e8b84b", yellow_bg="3a2c14",
            red="ea9a88", red_bg="3d211b", focus="fce8a6")


def lum(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    c = [v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4 for v in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def ratio(a, b):
    la, lb = sorted((lum(a), lum(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def pairs(t):
    text = 4.5
    ui = 3.0
    surfaces = ["canvas", "sidebar", "card", "soft"]
    out = []
    for s in surfaces:
        out.append((f"text on {s}", t["text"], t[s], text))
        out.append((f"muted on {s}", t["muted"], t[s], text))
        out.append((f"accent-text on {s}", t["accent_text"], t[s], text))
        out.append((f"border-strong on {s}", t["border_strong"], t[s], ui))
        out.append((f"focus ring on {s}", t["focus"], t[s], ui))
        for n in ("green", "yellow", "red"):
            out.append((f"status {n} on {s}", t[n], t[s], text))
    out.append(("on-accent on accent", t["on_accent"], t["accent"], text))
    out.append(("text on accent-soft", t["text"], t["accent_soft"], text))
    out.append(("accent-text on accent-soft", t["accent_text"], t["accent_soft"], text))
    out.append(("text on input", t["text"], t["input"], text))
    out.append(("border-strong on input", t["border_strong"], t["input"], ui))
    for n in ("green", "yellow", "red"):
        out.append((f"status {n} on its bg", t[n], t[f"{n}_bg"], text))
    return out


def main():
    source = THEME.read_text(encoding="utf-8").lower()
    failures = 0
    for name, theme in (("Mami light", LIGHT), ("Mami dark", DARK)):
        for hex_ in sorted(set(theme.values())):
            if re.search(r"#" + hex_ + r"\b", source) is None:
                print(f"STALE  {name}: #{hex_} is not in theme.slint")
                failures += 1
        for label, fg, bg, need in pairs(theme):
            r = ratio(fg, bg)
            if r < need:
                print(f"FAIL   {name}: {label} {r:.2f}:1 < {need}:1  (#{fg} on #{bg})")
                failures += 1
    print("contrast check:", "FAILED" if failures else "passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
