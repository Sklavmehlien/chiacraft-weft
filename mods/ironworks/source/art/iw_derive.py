"""Ironworks art made in code from approved art (12-08): recolours of our approved metal block,
ingots, ores and buckets, the molten metals and oils (16 looping frames like our lava and water),
the controllers' unformed `_idle` fronts, lit fronts merged onto their cold front, glow masks.

    python3 iw_derive.py metals      # blocks, ores, ingots, raw silver, buckets -> out/
    python3 iw_derive.py fluids      # molten_<metal>(_e), <oil>_still -> out/
    python3 iw_derive.py fronts      # tiles/<x>_lit merged onto <x>, <x>_idle, glow masks -> out/

`dev_refs/` holds the approved textures from dev (`git show dev:mods/base/...`); `out/` is what
goes into mods/ironworks/assets/textures (block/, item/).
"""
import colorsys
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.join(HERE, "dev_refs")
TILES = os.path.join(HERE, "notes", "blocks", "tiles")
OUT = os.path.join(HERE, "out")

# Metal ramps, dark to light (the block guide's style: shadows hue-shifted, no pure black/white).
RAMPS = {
    "iron": ["#3f3d42", "#6c6b70", "#9a9a9c", "#c3c3c0", "#e2e1da"],
    "tin": ["#454a54", "#737c8a", "#a2abb8", "#c8cfd8", "#e6eaef"],
    "silver": ["#4a4c5a", "#868b9a", "#b6bcc8", "#dce1e8", "#f6f8fa"],
    "bronze": ["#4a2e12", "#7e5424", "#b07c3a", "#d4a35a", "#ecc888"],
    "electrum": ["#4e4626", "#8e8248", "#c4b468", "#e2d68e", "#f6f0c4"],
    "rose_gold": ["#5a2e2e", "#985a50", "#c68472", "#e2a890", "#f6d2bf"],
    "steel": ["#252c3a", "#3d4a5c", "#5a6a80", "#7e90a6", "#a8b8ca"],
    "copper": ["#432712", "#7a4220", "#9c5d2c", "#c4743e", "#de8d51"],
}
# Molten metals: hot ramps from crust to white heat.
HOT = {
    "iron": ["#3a1610", "#7b2414", "#cd4a18", "#f0901c", "#fad06a"],
    "steel": ["#301818", "#6e2a1a", "#c85a1e", "#f2a43a", "#fde49a"],
    "gold": ["#4a2a0c", "#8e5a14", "#d89a1e", "#f6c83a", "#fff0a0"],
    "copper": ["#3e140c", "#82301a", "#d0602a", "#f29a4e", "#fcd09a"],
    "tin": ["#3a2a26", "#7a5a48", "#c49a6a", "#eccc96", "#fff4d6"],
    "silver": ["#3a3036", "#7a6a6a", "#c4b0a0", "#ecdccc", "#fffaf0"],
    "bronze": ["#3e1e0a", "#86441a", "#cc7a2a", "#f0ae4a", "#fde09a"],
    "electrum": ["#423010", "#8a6a1e", "#d2ac3a", "#f2d866", "#fffac0"],
    "rose_gold": ["#421614", "#8a3a2e", "#d06e56", "#f2a07a", "#ffd8bc"],
}
OILS = {  # (ramp, alpha): partly see-through like the game's water
    "crude_oil": (["#0c0a0a", "#151110", "#1f1916", "#2c2420", "#4a3c34"], 235),
    "diesel": (["#6a4612", "#8e6018", "#b07e24", "#cc9c3a", "#e8c46a"], 190),
    "creosote": (["#1a1008", "#2a1a0c", "#3e2812", "#56381a", "#7a5226"], 225),
}


def hexes(r):
    return np.array([[int(h[i:i + 2], 16) for i in (1, 3, 5)] for h in r], float)


def load(path):
    return np.asarray(Image.open(path).convert("RGBA")).astype(float)


def save(a, rel):
    path = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    Image.fromarray(np.clip(a, 0, 255).round().astype(np.uint8), "RGBA").save(path)
    print(rel)


def lum(rgb):
    return rgb[..., :3] @ [0.3, 0.55, 0.15]


def gradient(a, ramp, mask=None, lo=None, hi=None):
    """Recolour `a` (RGBA) onto `ramp` by brightness, within `mask` (default: every opaque texel)."""
    ramp = hexes(ramp)
    m = (a[..., 3] > 0) if mask is None else mask
    l = lum(a)
    lo = np.percentile(l[m], 1) if lo is None else lo
    hi = np.percentile(l[m], 99) if hi is None else hi
    t = np.clip((l - lo) / max(hi - lo, 1), 0, 1) * (len(ramp) - 1)
    i = np.clip(np.floor(t).astype(int), 0, len(ramp) - 2)
    f = (t - i)[..., None]
    rgb = ramp[i] * (1 - f) + ramp[i + 1] * f
    out = a.copy()
    out[m, :3] = rgb[m]
    return out


def hue_mask(a, lo, hi, smin=0.25):
    """Texels whose hue (0-360) lies in [lo, hi] and are saturated."""
    rgb = a[..., :3] / 255
    h = np.zeros(a.shape[:2])
    s = np.zeros(a.shape[:2])
    for y in range(a.shape[0]):
        for x in range(a.shape[1]):
            hh, _, ss = colorsys.rgb_to_hls(*rgb[y, x])
            h[y, x], s[y, x] = hh * 360, ss
    return (h >= lo) & (h <= hi) & (s >= smin) & (a[..., 3] > 0)


def metals():
    block = load(os.path.join(REF, "block", "iron_block.png"))
    for m in ("tin", "silver", "bronze", "electrum", "rose_gold", "steel"):
        save(gradient(block, RAMPS[m]), f"block/{m}_block.png")
    save(load(os.path.join(REF, "block", "copper_block.png")), "block/copper_block.png")
    # Ores: dev's graded ores (tile 0, on our stone); silver from tin's marks recoloured.
    save(load(os.path.join(REF, "block", "copper_ore.png")), "block/copper_ore.png")
    tin = load(os.path.join(REF, "block", "tin_ore.png"))
    save(tin, "block/tin_ore.png")
    stone_hue = hue_mask(tin, 100, 200, 0.0) & (np.abs(tin[..., 0] - tin[..., 2]) < 40)
    marks = (~stone_hue) & (tin[..., 3] > 0)
    # Galena-dark lumps with bright native-silver glints.
    # tin's cream rims would turn into white halos: they become the stone's deep crevice shade.
    L = lum(tin[..., :3])
    core = marks & (L < np.percentile(L[marks], 70))
    rim = marks & ~core
    silver = gradient(tin, ["#262632", "#45475a", "#7a7e92", "#c4c8d6", "#f4f6fa"], core)
    crevice = np.percentile(tin[stone_hue][:, :3], 8, axis=0)
    silver[rim, :3] = crevice
    save(silver, "block/silver_ore.png")
    # Ingots: approved where base has the metal, iron's recoloured for the rest.
    for m in ("copper", "tin", "bronze", "steel"):
        save(load(os.path.join(REF, "item", f"{m}_ingot.png")), f"item/{m}_ingot.png")
    ingot = load(os.path.join(REF, "item", "iron_ingot.png"))
    for m in ("silver", "electrum", "rose_gold"):
        save(gradient(ingot, RAMPS[m]), f"item/{m}_ingot.png")
    for m in ("copper", "tin"):
        save(load(os.path.join(REF, "item", f"raw_{m}.png")), f"item/raw_{m}.png")
    raw = load(os.path.join(REF, "item", "raw_iron.png"))
    flecks = hue_mask(raw, 0, 45, 0.3)
    save(gradient(raw, ["#3a3c48", "#6a6e80", "#aab0c0", "#dfe3ea", "#fafbfd"], flecks), "item/raw_silver.png")
    # Buckets: water's blue recoloured to each oil.
    water = load(os.path.join(REF, "item", "water_bucket.png"))
    blue = hue_mask(water, 180, 250, 0.2)
    for oil, (ramp, _) in OILS.items():
        save(gradient(water, ramp, blue), f"item/{oil}_bucket.png")


def drift(size=32, frames=16, seed=0, top=4):
    """A seamless pattern in [0, 1] that moves one full period over the frames, so it loops
    (notes/blocks/derive.py's, which made our lava and water)."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:size, 0:size] / size * 2 * np.pi
    waves = [(rng.integers(1, top), rng.integers(1 - top, top), rng.uniform(0, 2 * np.pi), rng.uniform(0.5, 1)) for _ in range(6)]
    out = []
    for f in range(frames):
        t = f / frames * 2 * np.pi
        v = sum(amp * np.sin(kx * x + ky * y + ph + t * (1 if i % 2 else -1)) for i, (kx, ky, ph, amp) in enumerate(waves))
        out.append((v - v.min()) / (v.max() - v.min()))
    return out


def fluids():
    # Molten metal as our lava is drawn: crust plates and glowing cracks, in the metal's heat.
    for m, ramp in HOT.items():
        r = hexes(ramp)
        frames, masks = [], []
        for v in drift(seed=7, top=3):
            crack = np.clip(1 - np.abs(v - 0.5) * 6, 0, 1)
            i = np.clip(np.round((0.15 + 0.35 * v + 0.7 * crack) * (len(r) - 1)), 0, len(r) - 1).astype(int)
            frames.append(np.dstack([r[i], np.full(v.shape, 255)]))
            g = 150 + 105 * (i / (len(r) - 1))  # all of it glows, the cracks most
            masks.append(np.dstack([g, g, g, np.full(v.shape, 255)]))
        save(np.vstack(frames), f"block/molten_{m}.png")
        save(np.vstack(masks), f"block/molten_{m}_e.png")
    # Oils as our water moves, slower and thicker: dark with a soft sheen.
    for oil, (ramp, alpha) in OILS.items():
        r = hexes(ramp)
        frames = []
        for v in drift(seed=11, top=3):
            sheen = np.clip(1 - np.abs(v - 0.7) * 8, 0, 1)
            i = np.clip(np.round((0.15 + 0.45 * v + 0.5 * sheen) * (len(r) - 1)), 0, len(r) - 1).astype(int)
            frames.append(np.dstack([r[i], np.full(v.shape, alpha)]))
        save(np.vstack(frames), f"block/{oil}_still.png")


FRONTS_E = ["coke_oven_front", "blast_furnace_front", "foundry_front", "electric_foundry_front", "arc_furnace_front",
            "creosote_power_plant_front", "boiler_front", "boat_coal_engine_front"]
FRONTS_IDLE = ["coke_oven_front", "blast_furnace_front", "foundry_front", "electric_foundry_front", "arc_furnace_front",
               "creosote_power_plant_front", "boiler_front", "steam_press_front", "nodding_rig_front"]


def glow(a, arc=False):
    """Where a lit face burns (orange-yellow fire) or, for electric ones, the blue-white arc."""
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    fire = (r > 200) & (g > 90) & (b < 110) & (r - b > 110)
    if arc:
        fire |= (b > 170) & (b >= r) & (g > 150)
    v = np.where(fire, np.clip((lum(a) - 90) / 140, 0.35, 1) * 255, 0)
    return np.dstack([v, v, v, np.full(v.shape, 255)])


def merge_lit(cold, lit, arc=False):
    """The lit face is the cold one with only what lights up changed, so the two never drift apart:
    the texels where the lit picture differs clearly from the cold one (fire, a lamp, steam), grown
    by a texel for the glow they throw, pasted onto the cold one."""
    diff = np.sqrt(((lit[..., :3] - cold[..., :3]) ** 2).sum(-1))
    m = (diff > 70) | (glow(lit, arc)[..., 0] > 0)
    grown = m.copy()
    for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
        grown |= np.roll(m, (dy, dx), (0, 1)) & (diff > 30)
    out = cold.copy()
    out[grown] = lit[grown]
    return out


def idle(cold):
    """Not yet built: the cold front, a little duller and darker."""
    l = lum(cold)[..., None]
    rgb = (cold[..., :3] * 0.6 + l * 0.4) * 0.82
    return np.dstack([rgb, cold[..., 3]])


# A front's bricks toned to its side block, so a front sits in its wall without a colour step.
MATCH = {"foundry_front": "foundry_bricks", "electric_foundry_front": "foundry_bricks", "coke_oven_front": "coke_bricks",
         "blast_furnace_front": "blast_bricks", "metal_drain_front": "foundry_bricks", "metal_drain_side": "foundry_bricks"}


def hue_sat(a):
    rgb = a[..., :3] / 255
    mx, mn = rgb.max(-1), rgb.min(-1)
    l = (mx + mn) / 2
    s = np.where(mx > mn, (mx - mn) / (1 - np.abs(2 * l - 1) + 1e-6), 0)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    h = np.where(mx == r, (g - b) / (mx - mn + 1e-6) % 6, np.where(mx == g, (b - r) / (mx - mn + 1e-6) + 2, (r - g) / (mx - mn + 1e-6) + 4)) * 60
    return h, s


def tone_to(face, side):
    """Scale the face's texels that are the side's material (hue within 25 degrees, not grey) so
    their mean colour is the side's."""
    hs, ss = hue_sat(side)
    hf, sf = hue_sat(face)
    hue = np.median(hs[ss > 0.12])
    d = np.abs((hf - hue + 180) % 360 - 180)
    m = (d < 25) & (sf > 0.12) & (glow(face)[..., 0] == 0) & (lum(face[..., :3]) < 170)  # never the fire
    if m.sum() < 20:
        return face
    k = side[..., :3][ss > 0.12].mean(0) / face[..., :3][m].mean(0)
    out = face.copy()
    out[m, :3] = np.clip(face[m, :3] * k, 0, 255)
    return out


def fronts(names):
    for n in names:
        cold_p = os.path.join(TILES, n + ".png")
        if not os.path.exists(cold_p):
            continue
        cold = load(cold_p)
        if n in MATCH:
            cold = tone_to(cold, load(os.path.join(TILES, MATCH[n] + ".png")))
        save(cold, f"block/{n}.png")
        lit_name = n + ("_running" if n.endswith("_front") and os.path.exists(os.path.join(TILES, n + "_running.png")) else "_lit")
        lit_p = os.path.join(TILES, lit_name + ".png")
        if os.path.exists(lit_p):
            arc = n.startswith(("arc", "electric"))
            lit_raw = load(lit_p)
            if n in MATCH:
                lit_raw = tone_to(lit_raw, load(os.path.join(TILES, MATCH[n] + ".png")))
            lit = merge_lit(cold, lit_raw, arc)
            save(lit, f"block/{lit_name}.png")
            if n in FRONTS_E:
                save(glow(lit, arc), f"block/{lit_name}_e.png")
        if n in FRONTS_IDLE:
            save(idle(cold), f"block/{n}_idle.png")


def strip(frames):
    return np.vstack(frames)


def anim(name, text):
    path = os.path.join(OUT, "block", name + ".anim")
    open(path, "w").write(text)
    print(f"block/{name}.anim")


def anims():
    """Animated strips from the generated tiles: conveyor belts (8 frames, 4 px a frame as the
    old 2 px at 16: conveyor.rs's 2 px a tick), the turbine runner turning (8 frames over its
    quarter turn), and the fire of every lit front flickering (4 frames, with `_e` strips)."""
    belt = load(os.path.join(TILES, "conveyor_belt.png"))  # drawn running top to bottom
    for name, (axis, step, turn) in {"north": (0, -4, 0), "south": (0, 4, 0), "east": (1, 4, 1), "west": (1, -4, 1)}.items():
        t = np.rot90(belt, turn).copy() if turn else belt
        save(strip([np.roll(t, step * f, axis) for f in range(8)]), f"block/conveyor_{name}.png")
        anim(f"conveyor_{name}", "frametime = 1\n")
    top = load(os.path.join(TILES, "water_turbine_top.png"))
    save(top, "block/water_turbine_top.png")
    big = np.asarray(Image.fromarray(top.astype(np.uint8), "RGBA").resize((256, 256), Image.NEAREST))
    frames = []
    for f in range(8):
        r = np.asarray(Image.fromarray(big).rotate(-f * 90 / 8, Image.NEAREST))
        fr = r[4::8, 4::8].astype(float)  # back to 32 px, each texel its block's middle
        ring = np.hypot(*np.mgrid[-15.5:16.5, -15.5:16.5]) > 13  # the housing stays still
        fr[ring] = top[ring]
        frames.append(fr)
    save(strip(frames), "block/water_turbine_top_spin.png")
    anim("water_turbine_top_spin", "frametime = 1\n")


def flicker(names):
    """A lit front's fire in 4 frames: the fire's texels brighten and dim in a slow moving pattern,
    the glow mask with them. Frame 0 is the picture as drawn."""
    y, x = np.mgrid[0:32, 0:32]
    for n in names:
        p = os.path.join(OUT, "block", n + ".png")
        if not os.path.exists(p):
            continue
        lit = load(p)[:32]
        arc = n.startswith(("arc", "electric", "graphite"))
        m = glow(lit, arc)[..., 0] > 0
        cold_p = os.path.join(OUT, "block", n.replace("_running", "").replace("_lit", "") + ".png")
        by_diff = os.path.exists(cold_p)
        if by_diff:  # what lighting it changed, where bright: the fire, arc or gauge itself
            cold = load(cold_p)[:32]
            m = (np.abs(lit[..., :3] - cold[..., :3]).sum(-1) > 70) & (lum(lit[..., :3]) > 110)
        frames, masks = [], []
        for f in range(4):
            k = np.zeros((32, 32)) if f == 0 else 0.22 * np.sin(x * 0.9 + y * 0.6 + f * 1.7) - 0.06
            fr = lit.copy()
            fr[m, :3] = np.where(k[m, None] > 0, fr[m, :3] + (255 - fr[m, :3]) * k[m, None], fr[m, :3] * (1 + k[m, None]))
            frames.append(fr)
            em = np.zeros_like(fr)
            em[m] = [255, 255, 255, 255]
            masks.append(em if by_diff else glow(fr, arc))
        save(strip(frames), f"block/{n}.png")
        save(strip(masks), f"block/{n}_e.png")
        anim(n, "frametime = 3\ninterpolate = true\n")


def shape_mask(shape, c):
    """The five casting shapes, 32 px, centred on `c` (y, x): what the stencil or die is cut for."""
    y, x = np.mgrid[0:32, 0:32]
    cy, cx = c
    dy, dx = y - cy + 0.5, x - cx + 0.5
    if shape == "ingot":  # a bar seen from above, its corners rounded
        return (np.abs(dy) <= 3.5) & (np.abs(dx) <= 8) & ~((np.abs(dy) > 2.5) & (np.abs(dx) > 7))
    if shape == "plate":
        return (np.abs(dy) <= 6) & (np.abs(dx) <= 6)
    if shape == "rod":
        return (np.abs(dy) <= 1.5) & (np.abs(dx) <= 9.5)
    if shape == "block":
        return (np.abs(dy) <= 7) & (np.abs(dx) <= 7)
    if shape == "gear":
        r, a = np.hypot(dy, dx), np.arctan2(dy, dx)
        teeth = (np.cos(a * 8) > -0.15) & (r <= 7.8)
        return ((r <= 5.8) | teeth) & (r > 2.2)
    raise ValueError(shape)


def cut(blank, mask, depth=0.45):
    """A recess cut into a flat face, lit from the top left: the floor in the face's own colours,
    darker; the walls along the top and left in shadow, along the bottom and right lit."""
    out = blank.copy()
    floor = blank[..., :3] * (1 - depth)
    out[mask, :3] = floor[mask]
    up, left = np.roll(mask, 1, 0), np.roll(mask, 1, 1)
    down, right = np.roll(mask, -1, 0), np.roll(mask, -1, 1)
    shadow = mask & (~up | ~left)
    lit = mask & (~down | ~right) & ~shadow
    out[shadow, :3] = blank[shadow, :3] * (1 - depth - 0.2)
    out[lit, :3] = np.minimum(blank[lit, :3] * 1.15 + 18, 255)
    return out


def stencils(src):
    """Stencils and molds: one generated blank each (steel stencil, sand mould, press die), the
    shapes cut into them here so every shape sits the same in the same blank."""
    for blank_name, names in (("stencil_blank", ["{}_stencil"]), ("sand_stencil_blank", ["sand_{}_stencil"]),
                              ("mold_blank", ["{}_mold"])):
        b = load(os.path.join(src, blank_name + ".png"))
        ys, xs = np.nonzero(b[..., 3] > 0)
        c = ((ys.min() + ys.max() + 1) / 2, (xs.min() + xs.max() + 1) / 2)
        if blank_name == "mold_blank":  # the die's top face sits above its darker sides
            c = (c[0] - 1.5, c[1] - 1)
        for shape in ("ingot", "plate", "rod", "gear", "block"):
            if blank_name == "mold_blank" and shape in ("ingot", "block"):
                continue  # the press has plate, rod and gear dies only
            for n in names:
                depth = {"plate": 0.3, "block": 0.55}.get(shape, 0.45)
                save(cut(b, shape_mask(shape, c), depth), f"item/{n.format(shape)}.png")
    # Steel plate, rod and gear: iron's recoloured.
    for part in ("plate", "rod", "gear"):
        save(gradient(load(os.path.join(src, f"iron_{part}.png")), RAMPS["steel"]), f"item/steel_{part}.png")
        save(load(os.path.join(src, f"iron_{part}.png")), f"item/iron_{part}.png")


def masks():
    """Glow masks for faces that always glow (the code has no off state for them, see the notes)."""
    for n, arc in (("arc_panel", True), ("arc_trim", True), ("heating_coil_top", False)):
        p = os.path.join(OUT, "block", n + ".png")
        if os.path.exists(p):
            save(glow(load(p), arc), f"block/{n}_e.png")


LIT = ["coke_oven_front_lit", "blast_furnace_front_lit", "foundry_front_lit", "electric_foundry_front_lit",
       "arc_furnace_front_lit", "creosote_power_plant_front_lit", "boiler_front_lit", "boat_coal_engine_front_lit",
       "graphite_electrode_lit", "oil_still_front_running", "diesel_generator_front_running"]
# Running fronts whose steam wisps rise (4 frames): the white texels the running picture adds.
WISPS = {"steam_engine_front_running": "steam_engine_front", "steam_press_front_lit": "steam_press_front"}


def wisps():
    for n, cold_n in WISPS.items():
        p, cp = os.path.join(OUT, "block", n + ".png"), os.path.join(OUT, "block", cold_n + ".png")
        if not (os.path.exists(p) and os.path.exists(cp)):
            continue
        run, cold = load(p)[:32], load(cp)[:32]
        L = lum(run[..., :3])
        m = (L > 200) & (np.abs(run[..., :3] - cold[..., :3]).sum(-1) > 60)
        if m.sum() < 3:
            print("no wisps in", n)
            continue
        frames = []
        for f in range(4):
            fr = cold.copy()
            fr[~m] = run[~m]  # everything else as running
            mm = np.roll(m, -f, 0)
            mm[32 - f:] = False
            fade = 1 - 0.18 * f
            fr[mm, :3] = fr[mm, :3] + (np.array([236, 238, 240]) - fr[mm, :3]) * fade
            frames.append(fr)
        save(strip(frames), f"block/{n}.png")
        anim(n, "frametime = 4\ninterpolate = true\n")


def pipes():
    """Steam pipe: even copper, colours sampled from dev's copper block, soft streaks along the
    pipe and a dark collar band every 16 texels; the generated one came out a plaid (12-08)."""
    t = load(os.path.join(REF, "block", "copper_block.png"))[:32]
    cols = t[8:24, 8:24, :3].reshape(-1, 3)
    cols = cols[np.argsort(lum(cols))]
    ramp = cols[np.linspace(len(cols) * 0.1, len(cols) * 0.9, 9).astype(int)]
    rng = np.random.default_rng(5)
    streak = np.repeat(rng.uniform(-1, 1, 16), 2)[:32]
    out = np.zeros((32, 32, 4))
    out[..., 3] = 255
    for y in range(32):
        for x in range(32):
            v = 0.5 + 0.18 * streak[x] + 0.06 * np.sin(y * 0.4 + x)
            out[y, x, :3] = ramp[int(np.clip(round(v * 8), 0, 8))]
    for y0 in (0, 16):
        out[y0:y0 + 2, :, :3] = ramp[0] * 0.7
        out[y0 + 2, :, :3] = ramp[7]
        for x in (4, 12, 20, 28):
            out[y0, x, :3] = ramp[6]
    save(out, "block/steam_pipe.png")


def bars():
    """Thin metal parts drawn in code with hard steps (12-08; the generated ones were airbrushed or
    read as cloth): axle and rail as a cylinder lit from the top (5 flat steps across, a highlight
    line, a few glints), gold and silver wire as twisted strands (3 px strands with a dark seam,
    slanted, a lit pixel per strand). Every texture runs along x and tiles."""
    def cylinder(ramp, glints=0, seed=0, nicks=False):
        r = hexes(ramp)
        rows = [1, 2, 3, 4, 4, 3, 3, 2, 2, 1, 1, 0]  # one 12-px profile: lit above the middle
        prof = [rows[int(y * len(rows) / 16)] for y in range(16)]
        out = np.zeros((32, 32, 4))
        out[..., 3] = 255
        for y in range(32):
            out[y, :, :3] = r[prof[y % 16]]
        rng = np.random.default_rng(seed)
        for _ in range(glints):
            y, x = rng.integers(0, 2) * 16 + 4, rng.integers(0, 32)
            out[y, x:x + 2, :3] = r[4] * 0.6 + 255 * 0.4
        if nicks:
            for x in range(0, 32, 16):
                for y0 in (0, 16):
                    out[y0 + 1:y0 + 15, x, :3] = r[1]
                    out[y0 + 1:y0 + 15, x + 1, :3] = r[3]
        return out
    save(cylinder(RAMPS["iron"], 6, 1, nicks=True), "block/axle.png")
    rail = cylinder(["#2c2a30", "#4a4950", "#6c6b70", "#9a9a9c", "#c3c3c0"], 5, 2)
    for y0 in (0, 16):  # the worn running surface on top, bright and even
        rail[y0 + 3:y0 + 5, :, :3] = hexes(["#d8d6d0"])[0]
    save(rail, "block/iron_track_rail.png")
    for name, ramp in (("gold_wire", ["#5a3c10", "#9a6e1c", "#d4a434", "#f2d066", "#fff0b4"]), ("silver_wire", RAMPS["silver"])):
        r = hexes(ramp)
        out = cylinder(ramp)
        for y in range(32):
            for x in range(32):
                k = (x + (y % 16) // 2) % 6  # a strand 5 px wide, a slanted dark seam between
                if k == 0:
                    out[y, x, :3] = r[0] if (y % 16) < 12 else r[0] * 0.8
                elif k == 1 and (y % 16) in (3, 4):
                    out[y, x, :3] = r[4]
        save(out, f"block/{name}.png")


def spin_strip(top, radius, frames=8, quarter=90):
    """`top` turned about its middle over `quarter` degrees in `frames` frames, texels farther
    than `radius` kept still (a housing)."""
    big = np.asarray(Image.fromarray(top.astype(np.uint8), "RGBA").resize((256, 256), Image.NEAREST))
    out = []
    ring = np.hypot(*np.mgrid[-15.5:16.5, -15.5:16.5]) > radius
    for f in range(frames):
        r = np.asarray(Image.fromarray(big).rotate(-f * quarter / frames, Image.NEAREST))
        fr = r[4::8, 4::8].astype(float)
        fr[ring] = top[ring]
        out.append(fr)
    return out


def hub_frames(t, radius=10.5):
    """The generator's shaft hub, drawn texel by texel at 0, 22.5, 45 and 67.5 degrees (it repeats
    every 90): a dark iron disc with a lit rim, four bolts and the square shaft, each texel tested
    against the shapes at its middle (clean pixels, no resampling). Outside `radius` the face
    stays as drawn. Also frame 0 replaces the still back, so running and still match."""
    yy, xx = np.mgrid[0:32, 0:32] + 0.5
    dy, dx = yy - 16, xx - 16
    r = np.hypot(dy, dx)
    inside = r <= radius
    _, sat = hue_sat(t)
    cols = t[inside & (sat < 0.2)][:, :3]  # the hub's iron, not the wood or paint round it
    if len(cols) < 20:
        cols = t[inside][:, :3]
    ramp = cols[np.argsort(lum(cols))][np.linspace(len(cols) * 0.05, len(cols) * 0.95, 5).astype(int)]
    out = []
    for f in range(4):
        a = np.radians(22.5 * f)
        u = dx * np.cos(a) + dy * np.sin(a)  # the hub's own axes
        v = -dx * np.sin(a) + dy * np.cos(a)
        fr = t.copy()
        img = np.zeros((32, 32, 3))
        img[:] = ramp[1]
        img[r > radius - 1.6] = ramp[3]  # the rim
        img[(r > radius - 1.6) & (dy + dx > 2)] = ramp[2]  # its shaded lower right
        img[(r <= radius - 1.6) & (r > radius - 2.6)] = ramp[0]  # a groove inside the rim
        for k in range(4):  # bolts on the hub's axes
            bu, bv = [(6.2, 0), (0, 6.2), (-6.2, 0), (0, -6.2)][k]
            d = np.hypot(u - bu, v - bv)
            img[d <= 1.5] = ramp[3]
            img[(d <= 1.5) & (dy + dx > 0) & (np.hypot(u - bu, v - bv) > 0.5)] = ramp[2]
        sq = (np.abs(u) <= 3.6) & (np.abs(v) <= 3.6)  # the shaft end, a square with a dark socket
        img[sq] = ramp[4]
        img[(np.abs(u) <= 2.1) & (np.abs(v) <= 2.1)] = ramp[0]
        fr[inside, :3] = img[inside]
        out.append(fr)
    return out


def states():
    """Pictures for the state props added for the art (12-08, see the notes): the wheel
    generators' shaft turning, the extractor's hazard ring marching, the arc shell's and heating
    coil's glow off and pulsing, the channel's running metal and the spout's falling stream."""
    B = os.path.join(OUT, "block")
    # Wheel generators: the round hub with its square shaft turns while it makes power.
    for n in ("wheel_generator_back", "steel_wheel_generator_back"):
        t = load(os.path.join(B, n + ".png"))[:32]
        frames = hub_frames(t)
        save(frames[0], f"block/{n}.png")
        save(strip(frames), f"block/{n}_running.png")
        anim(f"{n}_running", "frametime = 3\n")
    # Extractor: the hazard ring's yellow and dark dashes swap, marching; the hole darkens and
    # lightens as items pass.
    t = load(os.path.join(B, "extractor_front.png"))[:32]
    hs, ss = hue_sat(t)
    yellow = (np.abs(hs - 42) < 18) & (ss > 0.35) & (lum(t[..., :3]) > 90)
    yellow[:8] = False  # the hazard stripes along the top stay
    ys, xs = np.nonzero(yellow)
    if len(ys):
        y0, y1, x0, x1 = ys.min(), ys.max(), xs.min(), xs.max()
        band = np.zeros((32, 32), bool)
        band[y0:y1 + 1, x0:x1 + 1] = True
        band[y0 + 2:y1 - 1, x0 + 2:x1 - 1] = False  # the ring, 2 px wide
        dark = band & ~yellow
        ycol = t[yellow][:, :3].mean(0)
        dcol = t[dark][:, :3].mean(0) if dark.any() else np.array([30, 30, 34])
        inner = np.zeros((32, 32), bool)
        inner[y0 + 2:y1 - 1, x0 + 2:x1 - 1] = True
        def loop(i):  # the ring's i-th square loop (0 outer), clockwise from its top-left
            ya, yb, xa, xb = y0 + i, y1 - i, x0 + i, x1 - i
            return ([(ya, x) for x in range(xa, xb)] + [(y, xb) for y in range(ya, yb)] +
                    [(yb, x) for x in range(xb, xa, -1)] + [(y, xa) for y in range(yb, ya, -1)])
        frames = []
        for f in range(4):  # the dashes march clockwise round the frame, a texel a frame
            fr = t.copy()
            for i in (0, 1):
                path = loop(i)
                cols = [t[y, x].copy() for y, x in path]
                for k, (y, x) in enumerate(path):
                    fr[y, x] = cols[(k - f) % len(path)]
            fr[inner, :3] = fr[inner, :3] * (1 + [0, 0.12, 0.22, 0.12][f])
            frames.append(np.clip(fr, 0, 255))
        save(strip(frames), "block/extractor_front_running.png")
        anim("extractor_front_running", "frametime = 3\n")
    # Arc shell and heating coil: off (glow dimmed, no mask) and lit (a slow pulse, with masks).
    for n, arc in (("arc_panel", True), ("arc_trim", True), ("heating_coil_top", False)):
        t = load(os.path.join(B, n + ".png"))[:32]
        e = glow(t, arc)
        if n == "heating_coil_top":  # the whole hot spiral, not only its brightest texels
            hh, sa = hue_sat(t)
            coil = (hh < 40) & (sa > 0.45) & (lum(t[..., :3]) > 95)
            e = np.zeros_like(t)
            e[coil] = [255, 255, 255, 255]
        m = e[..., 0] > 0
        off = t.copy()
        g = off[m, :3].mean(-1, keepdims=True)
        off[m, :3] = (off[m, :3] * 0.4 + g * 0.6) * 0.5
        save(off, f"block/{n}_off.png")
        frames, masks_ = [], []
        for f in range(4):
            k = [0.0, 0.14, 0.26, 0.14][f]
            fr = t.copy()
            fr[m, :3] = fr[m, :3] + (255 - fr[m, :3]) * k
            frames.append(fr)
            em = e.copy()
            em[m, 3] = em[m, 3] * (0.75 + k)
            masks_.append(np.clip(em, 0, 255))
        save(strip(frames), f"block/{n}.png")
        save(strip(masks_), f"block/{n}_e.png")
        anim(n, "frametime = 5\ninterpolate = true\n")
    # Chests: the iron chest's bands and lock in each chest's metal.
    for part in ("front", "side", "top"):
        p = os.path.join(B, f"iron_chest_{part}.png")
        if not os.path.exists(p):
            continue
        t = load(p)
        _, sat = hue_sat(t)
        band = sat < 0.16
        for m in ("copper", "bronze", "steel"):
            save(gradient(t, RAMPS[m], band), f"block/{m}_chest_{part}.png")
    # Molten metal: running in a channel (the drift played fast) and falling from a spout (the
    # first frame scrolling down, 2 px a frame).
    for m in HOT:
        p = os.path.join(B, f"molten_{m}.png")
        if not os.path.exists(p):
            continue
        t, e = load(p), load(os.path.join(B, f"molten_{m}_e.png"))
        save(t, f"block/molten_{m}_flow.png")
        save(e, f"block/molten_{m}_flow_e.png")
        anim(f"molten_{m}_flow", "frametime = 1\ninterpolate = true\n")
        t0, e0 = t[:32], e[:32]
        save(strip([np.roll(t0, 2 * f, 0) for f in range(16)]), f"block/molten_{m}_fall.png")
        save(strip([np.roll(e0, 2 * f, 0) for f in range(16)]), f"block/molten_{m}_fall_e.png")
        anim(f"molten_{m}_fall", "frametime = 1\n")


if __name__ == "__main__":
    what = sys.argv[1]
    if what == "metals":
        metals()
    elif what == "fluids":
        fluids()
    elif what == "stencils":
        stencils(sys.argv[2])
    elif what == "masks":
        masks()
    elif what == "states":
        states()
    elif what == "pipes":
        pipes()
        bars()
    elif what == "anims":
        anims()
    elif what == "flicker":
        flicker(sys.argv[2:] or LIT)
        wisps()
    elif what == "fronts":
        fronts(sys.argv[2:] or sorted({*FRONTS_E, *FRONTS_IDLE, *MATCH, "oil_still_front", "diesel_generator_front", "steam_engine_front"}))
