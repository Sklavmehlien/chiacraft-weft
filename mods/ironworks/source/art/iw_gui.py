"""Ironworks GUI parts (12-08), drawn in code in the base UI kit's style so they sit with it: the
bronze-framed bars of `attack_bar` (dark maroon outline, lit top-left edge, bronze sides, a dark
well), at 2 image px a GUI px. Gauges (12 or 14 x 44 GUI px, filled upward) and bars (80 x 8),
each an empty frame and a fill that covers the well. The flame is the kit's own.

    python3 iw_gui.py     # -> out/gui/
"""
import os
import shutil

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out", "gui")
REF = os.path.join(HERE, "dev_refs", "gui")


def hx(h):
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)] + [255], float)


OUTLINE, HI, HI2, MID, LO, LO2, IN_HI, IN_LO, WELL, WELL_TOP = (hx(h) for h in (
    "#3a100a", "#f9cd79", "#f4c375", "#dc772e", "#b34f1f", "#9c4f1e", "#a7561b", "#c27630", "#1f1711", "#140c08"))


def frame(w, h):
    """An empty gauge, w x h image px: outline, bronze ring lit from the top left, bevel, well."""
    a = np.zeros((h, w, 4))
    a[:, :] = OUTLINE
    a[1:-1, 1:-1] = MID
    a[1, 1:-1], a[1:-1, 1] = HI, HI2
    a[-2, 1:-1], a[1:-1, -2] = LO, LO2
    a[2:-2, 2:-2] = IN_HI
    a[-3, 2:-2], a[2:-2, -3] = IN_LO, IN_LO
    a[3:-3, 3:-3] = WELL
    a[3, 3:-3] = WELL_TOP
    for y, x in ((0, 0), (0, w - 1), (h - 1, 0), (h - 1, w - 1)):
        a[y, x, 3] = 0
    return a


def ticks(a, vertical):
    """Measure marks on the well's right side (gauges) or bottom (bars), quarter steps."""
    h, w = a.shape[:2]
    mark = hx("#4a3424")
    if vertical:
        for q in (1, 2, 3):
            y = 3 + round((h - 6) * q / 4)
            a[y, w - 7:w - 3] = mark
    else:
        for q in (1, 2, 3):
            x = 3 + round((w - 6) * q / 4)
            a[h - 5:h - 3, x] = mark
    return a


def fill(w, h, ramp, vertical, pattern=None):
    """The well's contents: lit along the top (bars) or the left (gauges), darker to the far side,
    a bright first row like a surface; `pattern(y, x)` in [-1, 1] adds texture."""
    a = np.zeros((h, w, 4))
    r = np.array([hx(c) for c in ramp])
    iy, ix = np.mgrid[3:h - 3, 3:w - 3]
    t = (ix - 3) / max(w - 7, 1) if vertical else (iy - 3) / max(h - 7, 1)
    v = 0.75 - 0.55 * t
    if pattern is not None:
        v = v + 0.15 * pattern(iy, ix)
    i = np.clip(np.round(v * (len(r) - 1)), 0, len(r) - 1).astype(int)
    a[3:h - 3, 3:w - 3] = r[i]
    if vertical:
        a[3:h - 3, 3] = r[-1]  # the glass's lit edge
    else:
        a[3, 3:w - 3] = r[-1]
    return a


def save(a, name):
    os.makedirs(OUT, exist_ok=True)
    Image.fromarray(np.clip(a, 0, 255).round().astype(np.uint8), "RGBA").save(os.path.join(OUT, name + ".png"))
    print("gui/" + name)


def main():
    # Patterns in [-1, 1], few and broad: pixel art, never noise.
    zig = lambda y, x: np.where(np.abs((y - 3) - (2.5 + np.abs(((x // 2) % 8) - 4))) < 0.8, 4.0, -0.6)  # a bright current along a dark bar
    waves = lambda y, x: 0.9 * np.sin(y * 0.45 + 0.8 * np.sin(x * 0.5))  # slow molten swirls
    ripple = lambda y, x: np.where((y % 8) == 0, 0.9, 0.0)  # light lines on the water
    puffs = lambda y, x: 0.7 * np.sin(x * 0.18) * np.sin(y * 0.35 + 1)
    sparks = zig
    bubbles = waves
    # (name, GUI size, vertical, ramp dark->light, pattern)
    parts = [
        ("ironworks_energy", (80, 8), False, ["#2a1e08", "#5a3e0c", "#a8781a", "#f2d23a", "#fffbd8"], sparks),
        ("ironworks_steam_bar", (80, 8), False, ["#6a7078", "#9aa2ac", "#c4cad2", "#e2e6ea", "#f8fafc"], puffs),
        ("ironworks_steam", (12, 44), True, ["#6a7078", "#9aa2ac", "#c4cad2", "#e2e6ea", "#f8fafc"], puffs),
        ("ironworks_water", (12, 44), True, ["#1e4a8a", "#2a66b0", "#3e86d6", "#62a6ea", "#a6d4fa"], ripple),
        ("ironworks_tank", (12, 44), True, ["#1a1008", "#3e2812", "#56381a", "#7a5226", "#a8783a"], ripple),
        ("ironworks_metal", (14, 44), True, ["#7b2414", "#cd4a18", "#f0901c", "#fad06a", "#fff4c8"], bubbles),
    ]
    for name, (gw, gh), vertical, ramp, pat in parts:
        w, h = gw * 2, gh * 2
        save(ticks(frame(w, h), vertical), name)
        save(fill(w, h, ramp, vertical, pat), name + "_fill")
    # The flame (14 x 14): the kit's own, on a square canvas so it isn't squashed.
    for n, out in (("flame", "ironworks_flame"), ("flame_fill", "ironworks_flame_fill")):
        im = Image.open(os.path.join(REF, n + ".png")).convert("RGBA")
        sq = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
        sq.paste(im, ((32 - im.width) // 2, 32 - im.height), im)
        sq.save(os.path.join(OUT, out + ".png"))
        print("gui/" + out)


if __name__ == "__main__":
    main()
