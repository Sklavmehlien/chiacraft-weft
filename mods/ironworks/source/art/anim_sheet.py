"""Frame-by-frame sheet of animated strips (12-08): each row one texture, frames left to right,
3x, with its _e mask frames under it in red where there is one."""
import os, sys
from PIL import Image, ImageDraw
B = "out/block"
names = sys.argv[2:]
S, rows = 96, []
for n in names:
    im = Image.open(f"{B}/{n}.png").convert("RGBA")
    fr = [im.crop((0, k * 32, 32, k * 32 + 32)) for k in range(min(8, im.height // 32))]
    rows.append((n, fr))
    if os.path.exists(f"{B}/{n}_e.png"):
        e = Image.open(f"{B}/{n}_e.png").convert("RGBA")
        rows.append((n + "_e", [e.crop((0, k * 32, 32, k * 32 + 32)) for k in range(min(8, e.height // 32))]))
W = 260 + 8 * (S + 6)
sheet = Image.new("RGBA", (W, len(rows) * (S + 8) + 8), (40, 40, 44, 255))
d = ImageDraw.Draw(sheet)
for j, (n, fr) in enumerate(rows):
    y = 8 + j * (S + 8)
    d.text((8, y + S // 2), n, fill=(230, 230, 230))
    for i, f in enumerate(fr):
        b = f.resize((S, S), Image.NEAREST)
        sheet.paste(b, (260 + i * (S + 6), y), b)
sheet.save(sys.argv[1])
print(sys.argv[1])
