"""Draws the Flower Ribbon app icon (a gold ribbon bow with a keyhole knot on a dark tea-brown tile).

Hand-drawn with Pillow so it has no downloads and no licence questions; run it again to regenerate:

    python scripts/make-icon.py

Writes apps/ribbon-ui/assets/flower_ribbon.ico (16-256 px), flower_ribbon_64.png (window icon),
flower_ribbon_512.png (README/preview) and assets/icon-source.svg (the same shapes, editable).
"""
import math
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFilter

OUT = pathlib.Path(__file__).resolve().parent.parent / "apps" / "ribbon-ui" / "assets"
S = 2048  # work big, shrink for crisp edges
K = S / 1024.0  # design coordinates are 0..1024

BG_TOP = (58, 42, 24)
BG_BOT = (31, 22, 13)
GOLD = (232, 185, 58)
GOLD_LIGHT = (247, 217, 128)
GOLD_DEEP = (176, 128, 24)
CREAM = (255, 244, 214)


def p(x, y):
    return (x * K, y * K)


def rounded_tile():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    grad = Image.new("RGBA", (S, S))
    gd = ImageDraw.Draw(grad)
    for y in range(S):
        t = y / (S - 1)
        c = tuple(int(BG_TOP[i] + (BG_BOT[i] - BG_TOP[i]) * t) for i in range(3)) + (255,)
        gd.line([(0, y), (S, y)], fill=c)
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=int(230 * K), fill=255)
    img.paste(grad, (0, 0), mask)
    return img


def rotated_ellipse(cx, cy, rx, ry, angle, fill):
    layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(layer).ellipse([(cx - rx) * K, (cy - ry) * K, (cx + rx) * K, (cy + ry) * K], fill=fill)
    return layer.rotate(angle, center=(cx * K, cy * K), resample=Image.BICUBIC)


def build():
    img = rounded_tile()

    # soft glow behind the bow
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse([p(150, 190), p(874, 790)], fill=(232, 185, 58, 70))
    img = Image.alpha_composite(img, glow.filter(ImageFilter.GaussianBlur(70 * K)))

    d = ImageDraw.Draw(img)

    # tails (behind loops)
    left_tail = [p(470, 520), p(560, 545), p(478, 842), p(420, 782), p(340, 818)]
    right_tail = [p(554, 520), p(464 + 90, 545), p(546, 842), p(604, 782), p(684, 818)]
    right_tail = [p(1024 - x / K, y / K) for x, y in left_tail]
    d.polygon(left_tail, fill=GOLD_DEEP)
    d.polygon(right_tail, fill=GOLD_DEEP)
    # tail highlight strips
    d.polygon([p(478, 545), p(520, 560), p(468, 800), p(446, 770)], fill=GOLD)
    d.polygon([p(1024 - 478, 545), p(1024 - 520, 560), p(1024 - 468, 800), p(1024 - 446, 770)], fill=GOLD)

    # loops: outer ring in gold, inner shade, small highlight
    for side in (-1, 1):
        cx = 512 + side * 215
        ang = side * -14
        img = Image.alpha_composite(img, rotated_ellipse(cx, 430, 215, 150, ang, GOLD))
        img = Image.alpha_composite(img, rotated_ellipse(cx + side * 8, 438, 140, 88, ang, GOLD_DEEP))
        img = Image.alpha_composite(img, rotated_ellipse(cx - side * 30, 372, 120, 22, ang, GOLD_LIGHT + (200,)))
    d = ImageDraw.Draw(img)

    # knot
    d.rounded_rectangle([p(432, 410), p(592, 580)], radius=int(58 * K), fill=GOLD_LIGHT)
    d.rounded_rectangle([p(444, 422), p(580, 568)], radius=int(48 * K), fill=GOLD)

    # keyhole
    key = (43, 29, 12)
    d.ellipse([p(488, 456), p(536, 504)], fill=key)
    d.polygon([p(500, 494), p(524, 494), p(534, 548), p(490, 548)], fill=key)

    # sparkles
    def sparkle(cx, cy, r):
        pts = []
        for i in range(8):
            a = math.pi / 4 * i - math.pi / 2
            rr = r if i % 2 == 0 else r * 0.28
            pts.append(p(cx + rr * math.cos(a), cy + rr * math.sin(a)))
        d.polygon(pts, fill=CREAM)

    sparkle(192, 214, 46)
    sparkle(846, 168, 34)
    sparkle(866, 700, 26)
    return img


def svg():
    # Same composition, simplified as vector shapes for editing; the .ico comes from the Pillow render.
    return """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#3a2a18"/><stop offset="1" stop-color="#1f160d"/></linearGradient></defs>
  <rect width="1024" height="1024" rx="230" fill="url(#bg)"/>
  <polygon points="470,520 560,545 478,842 420,782 340,818" fill="#b08018"/>
  <polygon points="554,520 464,545 546,842 604,782 684,818" fill="#b08018"/>
  <ellipse cx="297" cy="430" rx="215" ry="150" fill="#e8b93a" transform="rotate(14 297 430)"/>
  <ellipse cx="727" cy="430" rx="215" ry="150" fill="#e8b93a" transform="rotate(-14 727 430)"/>
  <ellipse cx="289" cy="438" rx="140" ry="88" fill="#b08018" transform="rotate(14 297 430)"/>
  <ellipse cx="735" cy="438" rx="140" ry="88" fill="#b08018" transform="rotate(-14 727 430)"/>
  <rect x="432" y="410" width="160" height="170" rx="58" fill="#f7d980"/>
  <rect x="444" y="422" width="136" height="146" rx="48" fill="#e8b93a"/>
  <circle cx="512" cy="480" r="24" fill="#2b1d0c"/>
  <polygon points="500,494 524,494 534,548 490,548" fill="#2b1d0c"/>
</svg>
"""


def main():
    big = build()
    OUT.mkdir(parents=True, exist_ok=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = [big.resize((s, s), Image.LANCZOS) for s in sizes]
    frames[-1].save(OUT / "flower_ribbon.ico", format="ICO", sizes=[(s, s) for s in sizes], append_images=frames[:-1])
    big.resize((64, 64), Image.LANCZOS).save(OUT / "flower_ribbon_64.png")
    big.resize((512, 512), Image.LANCZOS).save(OUT / "flower_ribbon_512.png")
    (OUT / "icon-source.svg").write_text(svg(), encoding="utf-8")
    print("wrote", OUT)


if __name__ == "__main__":
    sys.exit(main())
