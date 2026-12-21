"""Draws the Flower Ribbon app icon (a white flower with a keyhole centre and two ribbon streamers on a warm gold tile).

Hand-drawn with Pillow so it has no downloads and no licence questions; run it again to regenerate:

    python scripts/make-icon.py

Writes apps/ribbon-app/icons/icon.ico (16-256 px, the exe and window icon), icon.png (512 px),
icon-source.svg (the same shapes, editable) and ui/logo.png (the logo in the app's top bar).
"""
import math
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFilter

APP = pathlib.Path(__file__).resolve().parent.parent / "apps" / "ribbon-app"
OUT = APP / "icons"
S = 2048  # work big, shrink for crisp edges
K = S / 1024.0  # design coordinates are 0..1024

TILE_TOP = (250, 222, 134)
TILE_BOT = (233, 170, 44)
PETAL = (255, 249, 232)
PETAL_SHADE = (214, 150, 30)
INK = (66, 44, 20)
RIBBON = (66, 44, 20)
RIBBON_LIGHT = (104, 74, 36)
CENTER = (240, 184, 52)


def p(x, y):
    return (x * K, y * K)


def tile():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    grad = Image.new("RGBA", (S, S))
    gd = ImageDraw.Draw(grad)
    for y in range(S):
        t = y / (S - 1)
        c = tuple(int(TILE_TOP[i] + (TILE_BOT[i] - TILE_TOP[i]) * t) for i in range(3)) + (255,)
        gd.line([(0, y), (S, y)], fill=c)
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=int(230 * K), fill=255)
    img.paste(grad, (0, 0), mask)
    return img


def circle(draw, cx, cy, r, fill):
    draw.ellipse([(cx - r) * K, (cy - r) * K, (cx + r) * K, (cy + r) * K], fill=fill)


def build():
    img = tile()
    cx, cy = 512, 440

    # ribbon streamers first, so the flower sits on top of them
    ribbons = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    rd = ImageDraw.Draw(ribbons)
    left = [p(455, 560), p(545, 590), p(470, 905), p(410, 835), p(330, 870)]
    right = [p(1024 - x / K, y / K) for x, y in left]
    rd.polygon(left, fill=RIBBON)
    rd.polygon(right, fill=RIBBON)
    rd.polygon([p(470, 600), p(512, 612), p(452, 860), p(428, 826)], fill=RIBBON_LIGHT)
    rd.polygon([p(1024 - 470, 600), p(1024 - 512, 612), p(1024 - 452, 860), p(1024 - 428, 826)], fill=RIBBON_LIGHT)
    img = Image.alpha_composite(img, ribbons)

    # soft shadow under the flower
    sh = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sd = ImageDraw.Draw(sh)
    for i in range(5):
        a = -90 + i * 72
        circle(sd, cx + 175 * math.cos(math.radians(a)), cy + 14 + 175 * math.sin(math.radians(a)), 150, (120, 70, 0, 90))
    circle(sd, cx, cy + 14, 120, (120, 70, 0, 90))
    img = Image.alpha_composite(img, sh.filter(ImageFilter.GaussianBlur(14 * K)))

    d = ImageDraw.Draw(img)
    # five petals
    for i in range(5):
        a = math.radians(-90 + i * 72)
        circle(d, cx + 175 * math.cos(a), cy + 175 * math.sin(a), 150, PETAL)
    circle(d, cx, cy, 150, PETAL)
    # petal separation hints
    for i in range(5):
        a = math.radians(-90 + 36 + i * 72)
        d.line([p(cx + 70 * math.cos(a), cy + 70 * math.sin(a)), p(cx + 205 * math.cos(a), cy + 205 * math.sin(a))],
               fill=(246, 226, 176), width=int(5 * K))
    # centre with keyhole
    circle(d, cx, cy, 118, CENTER)
    circle(d, cx, cy, 98, INK)
    circle(d, cx, cy - 14, 30, CENTER)
    d.polygon([p(cx - 20, cy - 4), p(cx + 20, cy - 4), p(cx + 34, cy + 56), p(cx - 34, cy + 56)], fill=CENTER)
    return img

def svg():
    # Simplified vector version of the same composition for editing; the .ico comes from the render above.
    petals = "".join(
        f'<circle cx="{512 + 175 * math.cos(math.radians(-90 + i * 72)):.0f}" cy="{440 + 175 * math.sin(math.radians(-90 + i * 72)):.0f}" r="150" fill="#fff9e8"/>'
        for i in range(5)
    )
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">'
        '<defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fade86"/>'
        '<stop offset="1" stop-color="#e9aa2c"/></linearGradient></defs>'
        '<rect width="1024" height="1024" rx="230" fill="url(#bg)"/>'
        '<polygon points="455,560 545,590 470,905 410,835 330,870" fill="#422c14"/>'
        '<polygon points="569,560 479,590 554,905 614,835 694,870" fill="#422c14"/>'
        + petals
        + '<circle cx="512" cy="440" r="150" fill="#fff9e8"/><circle cx="512" cy="440" r="118" fill="#f0b834"/>'
        '<circle cx="512" cy="440" r="98" fill="#422c14"/><circle cx="512" cy="426" r="30" fill="#f0b834"/>'
        '<polygon points="492,436 532,436 546,496 478,496" fill="#f0b834"/></svg>'
    )

def main():
    big = build()
    OUT.mkdir(parents=True, exist_ok=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = [big.resize((s, s), Image.LANCZOS) for s in sizes]
    frames[-1].save(OUT / "icon.ico", format="ICO", sizes=[(s, s) for s in sizes], append_images=frames[:-1])
    big.resize((512, 512), Image.LANCZOS).save(OUT / "icon.png")
    big.resize((256, 256), Image.LANCZOS).save(APP / "ui" / "logo.png")
    (OUT / "icon-source.svg").write_text(svg(), encoding="utf-8")
    print("wrote", OUT)


if __name__ == "__main__":
    sys.exit(main())
