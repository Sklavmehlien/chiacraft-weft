"""Ironworks entity textures (12-08): the mod's models are built in code (`Part::cube(origin, size,
uv)` box unwraps), so their skins are painted here, box by box, at 2 texels a model pixel (32 a
block, the house density), from our approved 32 px materials: each face tiles its material at the
blocks' own scale, then gets the box models' light (top lit, a falloff down the sides, bottoms
dark, a soft lit top edge and a darker rim, never black). The declared UV size stays the same in
code; the engine divides by it, so the 2x picture lines up (`model.wgsl`).

    python3 iw_entities.py      # -> out/entity/
"""
import os

import numpy as np
from PIL import Image

import iw_derive as d

HERE = os.path.dirname(os.path.abspath(__file__))
TILES = os.path.join(HERE, "notes", "blocks", "tiles")
OUT = os.path.join(HERE, "out", "entity")
S = 2  # texels a model pixel


def tile(name):
    for p in (os.path.join(TILES, name + ".png"), os.path.join(d.OUT, "block", name + ".png"),
              os.path.join(d.REF, "block", name + ".png")):
        if os.path.exists(p):
            return d.load(p)[:32]
    raise FileNotFoundError(name)


def recolour(t, ramp):
    return d.gradient(t, ramp)


def plate(t):
    """A framed metal tile's plain middle (no frame, no corner rivets), mirrored into a seamless
    32 px tile: even plate for boxes of any size."""
    m = t[7:23, 7:23]
    top = np.concatenate([m, m[:, ::-1]], 1)
    return np.concatenate([top, top[::-1]], 0)


def mat(t, rot=False):
    """A material: a tiled 32 px picture, optionally turned a quarter (grain along the other axis)."""
    if rot:
        t = np.rot90(t).copy()
    return lambda x, y: t[y % 32, x % 32]


def flat(ramp, streak=0.0, seed=0):
    """An even painted material (fabric, paint) from a ramp, with soft streaks along x."""
    r = d.hexes(ramp)
    rng = np.random.default_rng(seed)
    n = rng.uniform(-1, 1, 64)

    def f(x, y):
        v = 0.55 + streak * n[(y // 3) % 64]
        i = int(np.clip(round(v * (len(r) - 1)), 0, len(r) - 1))
        return np.append(r[i], 255)
    return f


def shade(rgb, k):
    """Light a texel: k > 0 toward warm light, k < 0 toward a cool, more saturated shadow."""
    rgb = np.asarray(rgb[:3], float)
    if k >= 0:
        return np.clip(rgb + (np.array([255, 244, 220]) - rgb) * k * 0.6, 0, 255)
    out = rgb * (1 + k)
    out[2] = min(255, out[2] * (1 - k * 0.15))
    return np.clip(out, 0, 255)


def paint_cube(img, uv, size, material, faces=None, inside_top=None, rivets=False):
    """Paint one box's unwrap: uv (model px) and size (w, h, d) as in `Part::cube`."""
    u, v = uv
    w, h, dd = size
    W, H, D = (max(1, round(s * S)) for s in (w, h, dd))
    U, V = round(u * S), round(v * S)
    # (name, x0, y0, width, height, light)
    layout = [("top", U + D, V, W, D, 0.10), ("bottom", U + D + W, V, W, D, -0.30),
              ("east", U, V + D, D, H, -0.06), ("north", U + D, V + D, W, H, 0.0),
              ("west", U + D + W, V + D, D, H, -0.12), ("south", U + 2 * D + W, V + D, W, H, -0.04)]
    for name, x0, y0, fw, fh, light in layout:
        if faces and name not in faces:
            continue
        m = (faces or {}).get(name, material) if faces else material
        if name == "top" and inside_top:
            m = inside_top
        for j in range(fh):
            for i in range(fw):
                x, y = x0 + i, y0 + j
                if not (0 <= x < img.shape[1] and 0 <= y < img.shape[0]):
                    continue
                c = m(x, y)
                k = light
                if name not in ("top", "bottom"):
                    k += 0.06 - 0.16 * (j / max(fh - 1, 1))  # light fades down a side
                    if j == 0:
                        k += 0.10  # the lit top edge
                if i in (0, fw - 1) or j in (0, fh - 1):
                    k -= 0.10  # a darker rim gives the box its edge
                img[y, x, :3] = shade(c, k)
                img[y, x, 3] = c[3] if len(c) > 3 else 255
        if rivets and fw >= 10 and fh >= 10:
            for ry, rx in ((2, 2), (2, fw - 3), (fh - 3, 2), (fh - 3, fw - 3)):
                x, y = x0 + rx, y0 + ry
                base = img[y, x, :3].copy()
                img[y, x, :3] = shade(base, 0.35)
                img[y + 1, x, :3] = shade(base, -0.35)


def save(img, name):
    os.makedirs(OUT, exist_ok=True)
    Image.fromarray(np.clip(img, 0, 255).round().astype(np.uint8), "RGBA").save(os.path.join(OUT, name + ".png"))
    print("entity/" + name)


def canvas(w, h):
    return np.zeros((h * S, w * S, 4))


IRON_DARK = ["#1e1e24", "#2c2d34", "#3e4048", "#565a64", "#727884"]
YELLOW = ["#4a3a10", "#7a5e16", "#a8841e", "#d4aa2e", "#ecc85a"]


def pear():
    """The Bessemer converter: an egg of riveted dark iron on trunnion pins, its mouth lined with
    firebrick and glowing inside (bessemer.rs pear_model)."""
    img = canvas(64, 64)
    shell = mat(plate(recolour(tile("iron_block"), IRON_DARK)))
    brick = mat(tile("blast_bricks") if os.path.exists(os.path.join(TILES, "blast_bricks.png")) else tile("bricks"))
    mouth = flat(["#3a1206", "#6e2208", "#c8501a", "#f09a2a", "#fad06a"], 0.3, 3)
    pin = mat(plate(recolour(tile("iron_block"), d.RAMPS["iron"])))
    paint_cube(img, (0, 0), (11, 5, 11), shell, rivets=True)  # belly
    paint_cube(img, (0, 16), (9, 3, 9), shell)  # lower
    paint_cube(img, (0, 28), (9, 3, 9), shell)  # shoulder
    paint_cube(img, (0, 40), (6, 2, 6), shell)  # foot
    paint_cube(img, (24, 40), (7, 2, 7), shell)  # neck
    paint_cube(img, (0, 50), (5, 2, 5), brick, inside_top=mouth)  # mouth
    paint_cube(img, (22, 50), (16, 3, 3), pin)
    save(img, "bessemer_pear")


def handcar():
    img = canvas(128, 64)
    oak = mat(tile("planks_oak"), rot=True)  # boards along the car
    iron = mat(plate(recolour(tile("iron_block"), IRON_DARK)))
    wood = mat(tile("planks_oak"))
    paint_cube(img, (0, 0), (14, 2, 22), oak)
    paint_cube(img, (76, 0), (12, 1.5, 2), iron)
    paint_cube(img, (0, 24), (1, 5, 5), iron)
    paint_cube(img, (12, 24), (3, 9, 3), iron)
    paint_cube(img, (24, 24), (5, 2, 2), wood)
    paint_cube(img, (0, 36), (2, 1, 19), wood)
    paint_cube(img, (44, 36), (12, 2, 1.5), iron)
    save(img, "handcar")


def rig_beam():
    """The pumpjack (oil.rs beam_model): a yellow walking beam with a curved horsehead, a steel
    wireline, the equalizer and pitman arms, the crank with its oxide-red counterweights, and a
    dark gearbox under it."""
    img = canvas(128, 128)
    paint = mat(plate(recolour(tile("steel_plate"), YELLOW)))
    iron = mat(plate(recolour(tile("iron_block"), IRON_DARK)))
    rod = mat(plate(recolour(tile("iron_block"), d.RAMPS["iron"])))
    crank = mat(plate(recolour(tile("iron_block"), ["#2a1210", "#4a1e18", "#6e2a20", "#92402e", "#b05a44"])))
    paint_cube(img, (96, 64), (6, 3, 6), iron)  # bearing
    paint_cube(img, (68, 88), (8, 9, 8), iron, rivets=True)  # gearbox
    paint_cube(img, (0, 0), (4, 4, 52), paint)  # beam
    paint_cube(img, (0, 64), (6, 8, 6), paint)  # horsehead
    paint_cube(img, (24, 64), (7, 6, 7), paint)
    paint_cube(img, (52, 64), (6, 6, 6), paint)
    paint_cube(img, (52, 80), (1, 28.5, 1), rod)  # wireline
    paint_cube(img, (68, 80), (17, 3, 3), paint)  # equalizer
    paint_cube(img, (60, 80), (1, 27, 1), iron)  # pitman arms
    paint_cube(img, (0, 80), (2, 6.5, 5), crank)  # crank arms + weights
    paint_cube(img, (24, 80), (10, 2, 2), rod)  # shaft
    save(img, "nodding_rig_beam")


def water_wheel():
    """Every part samples the texture's top-left patch (uv 0,0 on a 256 x 256 layout, water.rs), so
    the skin stays an even plank tile: oak boards at the blocks' scale, 512 px for 2 texels a px."""
    t = tile("planks_oak")
    img = np.tile(t, (16, 16, 1))
    save(img, "water_wheel_body")


def canopy():
    """Parachute silk: red and cream gores 8 px wide, soft folds; tan cords."""
    img = canvas(256, 128)
    red, cream = d.hexes(["#6a1410", "#8a1e16", "#b8322a", "#d04a3a", "#e26a54"]), d.hexes(["#8a7a5e", "#b0a07c", "#d4c49e", "#e8dcbc", "#f4ecd4"])

    def silk(x, y):
        r = red if (x // 16) % 2 == 0 else cream
        fold = 0.55 + 0.18 * np.sin(x * 0.39) + 0.08 * np.sin(y * 0.2)
        return np.append(r[int(np.clip(round(fold * 4), 0, 4))], 255)
    for uv, size in (((0, 0), (48, 2, 48)), ((0, 50), (40, 2, 40)), ((0, 92), (30, 2, 30)), ((160, 50), (16, 2, 16))):
        paint_cube(img, uv, size, silk)
    paint_cube(img, (192, 0), (0.5, 36, 0.5), flat(["#5a4a30", "#7e6a46", "#a08a60", "#c4ae82", "#ddd0aa"], 0.2, 4))
    save(img, "parachute_canopy")


def pack():
    """Worn in the chest slot (player skin layout, body at uv 16,16): the pack on the back, its
    straps over the front, canvas round the sides; arms left clear."""
    img = canvas(64, 32)
    canvas_m = flat(["#2e3420", "#3a4228", "#46502e", "#606e40", "#7e8c56"], 0.25, 6)
    strap = flat(["#3a2414", "#4a2e1a", "#5e3a20", "#6e4626", "#8a5a34"], 0.1, 7)
    paint_cube(img, (16, 16), (8, 12, 4), canvas_m)
    # The front: only two straps and the ripcord handle show over the chest.
    x0, y0 = (16 + 4) * S, (16 + 4) * S
    fw, fh = 8 * S, 12 * S
    front = img[y0:y0 + fh, x0:x0 + fw]
    front[..., 3] = 0
    for sx in (3, 12):
        for j in range(fh):
            for i in range(sx, sx + 2):
                front[j, i, :3] = shade(strap(i, j), -0.05 * (j / fh) + (0.08 if i == sx else -0.06))
                front[j, i, 3] = 255
    for j in range(13, 16):  # the red pull ring on the right strap
        for i in range(11, 15):
            if j in (13, 15) or i in (11, 14):
                front[j, i, :3] = d.hexes(["#c8322a"])[0] if j == 13 else d.hexes(["#8a1a14"])[0]
                front[j, i, 3] = 255
    save(img, "parachute_pack")


if __name__ == "__main__":
    pear()
    handcar()
    rig_beam()
    water_wheel()
    canopy()
    pack()
