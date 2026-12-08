"""Review renders of the Ironworks code models (12-08): each cube of a model drawn in an isometric
view from the front-right-top with its box-unwrap texture, texel by texel, far boxes first. Part
rotations are left out (a review of the skins, not of the poses). Models copied from the mod's
code (bessemer.rs, track.rs, oil.rs, parachute.rs).

    python3 iw_render.py    # -> sheets/entities_3d.png
"""
import math
import os

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
ENT = os.path.join(HERE, "out", "entity")

# name: (texture, declared uv size, [(origin, size, uv)])
# name: (texture, declared uv size, [(pivot, [(origin relative to the pivot, size, uv)])])
MODELS = {
    "bessemer_pear": ("bessemer_pear", (64, 64), [((0, 9, 0), [
        ((-3, 1, -3), (6, 2, 6), (0, 40)), ((-4.5, 3, -4.5), (9, 3, 9), (0, 16)), ((-5.5, 6, -5.5), (11, 5, 11), (0, 0)),
        ((-4.5, 11, -4.5), (9, 3, 9), (0, 28)), ((-3.5, 14, -3.5), (7, 2, 7), (24, 40)), ((-2.5, 16, -1.5), (5, 2, 5), (0, 50)),
        ((-8, 7.5, -1.5), (16, 3, 3), (22, 50))])]),
    "handcar": ("handcar", (128, 64), [((0, 0, 0), [
        ((-7, 4, -11), (14, 2, 22), (0, 0)), ((-6, 2.5, -10), (12, 1.5, 2), (76, 0)), ((-6, 2.5, 8), (12, 1.5, 2), (76, 0)),
        ((-8, 0, -9), (1, 5, 5), (0, 24)), ((7, 0, -9), (1, 5, 5), (0, 24)), ((-8, 0, 4), (1, 5, 5), (0, 24)), ((7, 0, 4), (1, 5, 5), (0, 24)),
        ((-1.5, 6, 6), (3, 9, 3), (12, 24)), ((-2.5, 14, 6.5), (5, 2, 2), (24, 24)),
        ((-1, 14.5, -2), (2, 1, 19), (0, 36)), ((-6, 14, -3.5), (12, 2, 1.5), (44, 36)), ((-6, 14, 17), (12, 2, 1.5), (44, 36))])]),
    "nodding_rig_beam": ("nodding_rig_beam", (128, 128), [
        ((0, 0, 0), [((-3, 0, -3), (6, 3, 6), (96, 64)), ((-4, -32, -20), (8, 9, 8), (68, 88))]),
        ((0, 3, 0), [((-2, 0, -22), (4, 4, 52), (0, 0)), ((-3, -1, 27), (6, 8, 6), (0, 64)), ((-3.5, -7, 28), (7, 6, 7), (24, 64)),
                     ((-3, -13, 27), (6, 6, 6), (52, 64)), ((-0.5, -30, 35.5), (1, 23.5, 1), (52, 80)),
                     ((-8.5, -2.5, -18), (17, 3, 3), (68, 80)), ((7.5, -29, -17), (1, 27, 1), (60, 80)), ((-8.5, -29, -17), (1, 27, 1), (60, 80))]),
        ((0, -26, -16), [((5, -5, -2.5), (2, 6.5, 5), (0, 80)), ((-7, -5, -2.5), (2, 6.5, 5), (0, 80)), ((-5, -1, -1), (10, 2, 2), (24, 80))])]),
    "parachute_canopy": ("parachute_canopy", (256, 128), [((0, 0, 0), [
        ((-24, 0, -24), (48, 2, 48), (0, 0)), ((-20, 2, -20), (40, 2, 40), (0, 50)), ((-15, 4, -15), (30, 2, 30), (0, 92)),
        ((-8, 6, -8), (16, 2, 16), (160, 50))])]),
}
C30, S30 = math.cos(math.radians(30)), math.sin(math.radians(30))


def proj(p, s):
    x, y, z = p
    return ((x - z) * C30 * s, (-y + (x + z) * S30 * 1.0) * s)


def render(name, scale=8):
    tex_name, (uw, vh), parts = MODELS[name]
    cubes = [((px + ox, py + oy, pz + oz), size, uv) for (px, py, pz), boxes in parts for (ox, oy, oz), size, uv in boxes]
    tex = np.asarray(Image.open(os.path.join(ENT, tex_name + ".png")).convert("RGBA"))
    k = tex.shape[1] / uw  # texels a declared uv px
    polys = []
    for (ox, oy, oz), (w, h, d), (u, v) in cubes:
        # (face region in uv px, corner, u axis, v axis): top, +z (south), +x (east)
        faces = [((u + d, v, w, d), (ox, oy + h, oz), (w, 0, 0), (0, 0, d)),
                 ((u + d + w + d, v + d, w, h), (ox + w, oy + h, oz + d), (-w, 0, 0), (0, -h, 0)),
                 ((u, v + d, d, h), (ox + w, oy + h, oz + d), (0, 0, -d), (0, -h, 0))]
        for (fu, fv, fw, fh), c, du, dv in faces:
            nu, nv = max(1, round(fw * k)), max(1, round(fh * k))
            c, du, dv = np.array(c, float), np.array(du, float), np.array(dv, float)
            for j in range(nv):
                for i in range(nu):
                    tx, ty = int(fu * k) + i, int(fv * k) + j
                    if not (0 <= tx < tex.shape[1] and 0 <= ty < tex.shape[0]):
                        continue
                    col = tex[ty, tx]
                    if col[3] == 0:
                        continue
                    p0 = c + du * i / nu + dv * j / nv
                    q = [p0, p0 + du / nu, p0 + du / nu + dv / nv, p0 + dv / nv]
                    depth = sum(x + y + z for x, y, z in q) / 4
                    polys.append((depth, [proj(p, scale) for p in q], tuple(int(x) for x in col)))
    polys.sort(key=lambda t: t[0])
    xs = [x for _, q, _ in polys for x, _ in q]
    ys = [y for _, q, _ in polys for _, y in q]
    img = Image.new("RGBA", (int(max(xs) - min(xs)) + 20, int(max(ys) - min(ys)) + 20), (0, 0, 0, 0))
    dr = ImageDraw.Draw(img)
    for _, q, col in polys:
        dr.polygon([(x - min(xs) + 10, y - min(ys) + 10) for x, y in q], fill=col)
    return img


def main():
    shots = [(n, render(n, 6 if n == "parachute_canopy" else 10)) for n in MODELS]
    W = sum(im.width for _, im in shots) + 20 * (len(shots) + 1)
    H = max(im.height for _, im in shots) + 50
    sheet = Image.new("RGB", (W, H), (150, 170, 190))
    d = ImageDraw.Draw(sheet)
    x = 20
    for n, im in shots:
        sheet.paste(im, (x, 10), im)
        d.text((x, H - 30), n, fill=(30, 30, 30))
        x += im.width + 20
    out = os.path.join(HERE, "sheets", "entities_3d.png")
    sheet.save(out)
    print(out)


if __name__ == "__main__":
    main()
