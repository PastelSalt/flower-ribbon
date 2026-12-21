"""Regenerates the synthetic test covers and the v1.0.0 golden stego fixtures.

Usage (from the repo root):
    python tests/fixtures/make_fixtures.py covers
    python tests/fixtures/make_fixtures.py golden <path-to-v1.0.0-ribbon-cli.exe>

`covers` needs Pillow. `golden` needs the real v1.0.0 release CLI so the files are produced by
production Argon2id and the shipped code, which is the whole point of the compatibility guard.
The payload bytes and passwords below are mirrored in tests/golden_v1_0_0.rs: change both or neither.
"""
import os
import random
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.abspath(__file__))
COVERS = os.path.join(ROOT, "covers")
GOLDEN = os.path.join(ROOT, "v1.0.0")


def textured(w, h, seed):
    from PIL import Image
    rng = random.Random(seed)
    img = Image.new("RGB", (w, h))
    px = []
    for y in range(h):
        for x in range(w):
            base = 128 + 60 * ((x * 3 + y * 5) % 97) / 97.0
            px.append(tuple(
                max(0, min(255, int(base + 40 * ((x * a + y * b) % 53) / 53.0 + rng.gauss(0, 14))))
                for a, b in ((2, 3), (5, 1), (1, 7))
            ))
    img.putdata(px)
    return img


def make_covers():
    os.makedirs(COVERS, exist_ok=True)
    textured(224, 224, 1).save(os.path.join(COVERS, "cover-rgb-224.png"), optimize=True)
    textured(48, 48, 2).save(os.path.join(COVERS, "cover-tiny-48.png"), optimize=True)
    textured(256, 256, 3).save(os.path.join(COVERS, "cover-420.jpg"), "JPEG", quality=90, subsampling=2, progressive=False, optimize=False)
    textured(256, 256, 4).save(os.path.join(COVERS, "cover-444.jpg"), "JPEG", quality=90, subsampling=0, progressive=False, optimize=False)


def lcg_bytes(n, seed):
    x, out = seed, bytearray()
    for _ in range(n):
        x = (x * 1103515245 + 12345) & 0x7FFFFFFF
        out.append((x >> 16) & 0xFF)
    return bytes(out)


PAYLOAD_A = b"Flower Ribbon golden fixture payload A (v1.0.0).\n"
PAYLOAD_B = bytes(range(64))
PAYLOAD_DECOY = b"Decoy vault: grocery list.\n"
PAYLOAD_HIDDEN = b"Hidden vault: the real secret.\n"
BIG_PNG = lcg_bytes(6000, 7)
BIG_JPG = lcg_bytes(60000, 11)


def run(cli, args, env):
    e = dict(os.environ)
    e.update(env)
    r = subprocess.run([cli] + args, env=e, capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"{args[0]} failed: {r.stderr}")


def make_golden(cli):
    os.makedirs(GOLDEN, exist_ok=True)
    tmp = tempfile.mkdtemp()
    try:
        def w(name, data):
            p = os.path.join(tmp, name)
            open(p, "wb").write(data)
            return p
        a = w("golden-a.txt", PAYLOAD_A)
        b = w("golden-b.bin", PAYLOAD_B)
        decoy = w("decoy.txt", PAYLOAD_DECOY)
        hidden = w("hidden.txt", PAYLOAD_HIDDEN)
        big_png = w("big-png.bin", BIG_PNG)
        big_jpg = w("big-jpg.bin", BIG_JPG)
        png = os.path.join(COVERS, "cover-rgb-224.png")
        tiny = os.path.join(COVERS, "cover-tiny-48.png")
        j420 = os.path.join(COVERS, "cover-420.jpg")
        j444 = os.path.join(COVERS, "cover-444.jpg")
        env = {"RIBBON_GOLDEN_PW": "golden-pass-1"}

        def hide(cover, out, payloads, extra=()):
            args = ["hide", "--cover", cover, "--out", os.path.join(GOLDEN, out), "--password-env", "RIBBON_GOLDEN_PW"]
            for p in payloads:
                args += ["--payload", p]
            run(cli, args + list(extra), env)

        for mode in ("png-v1", "png-v2", "png-v3", "png-v4"):
            hide(png, f"{mode}.png", [a, b], ["--mode", mode, "--oxipng-preset", "0"])
        hide(j420, "jpeg-420.jpg", [a, b])
        hide(j444, "jpeg-444.jpg", [a, b])
        hide(tiny, "png-tail.png", [big_png], ["--allow-overflow", "--oxipng-preset", "0"])
        hide(j420, "jpeg-tail.jpg", [big_jpg], ["--allow-overflow"])
        run(cli, ["hide-dual", "--cover", png, "--out", os.path.join(GOLDEN, "dual.png"),
                  "--decoy-payload", decoy, "--hidden-payload", hidden, "--mode", "png-v2",
                  "--decoy-password-env", "RIBBON_GOLDEN_DECOY", "--hidden-password-env", "RIBBON_GOLDEN_HIDDEN"],
            {"RIBBON_GOLDEN_DECOY": "golden-decoy", "RIBBON_GOLDEN_HIDDEN": "golden-hidden"})
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    if len(sys.argv) >= 2 and sys.argv[1] == "covers":
        make_covers()
    elif len(sys.argv) >= 3 and sys.argv[1] == "golden":
        make_golden(sys.argv[2])
    else:
        raise SystemExit(__doc__)
