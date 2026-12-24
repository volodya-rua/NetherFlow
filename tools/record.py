# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The intro's record (src/intro.rs), from the logo's big picture (its path the one argument; the logo's renderer makes it,
# outside this repository): pc/assets/record.png, the record cut out of it; pc/assets/record-edge.png, how far each place
# is from its outline in its own pixels, as (d + 600) * 32 in 16 bits, below 0 inside, a pixel for each 2 x 2 of its own,
# AROUND of them round it. Its hole is filled there: the intro draws it by itself.
import os
import sys
import numpy as np
from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "pc", "assets", "")
BOX = (702, 444, 1312, 1557)
AROUND, STEP, UP, HOLE = 360, 2, 3, (319, 325)

pic = Image.open(sys.argv[1]).convert("RGBA").crop(BOX)
pic.save(OUT + "record.png", optimize=True)
W, H = pic.size
# its outline's points: where how much of it there is crosses a half, found on a picture three times as fine
a = Image.new("L", (W + 8, H + 8), 0)
a.paste(pic.split()[3], (4, 4))
b = np.asarray(a.resize((a.width * UP, a.height * UP), Image.BICUBIC), dtype=np.float32) / 255.0
yy, xx = np.mgrid[0 : b.shape[0], 0 : b.shape[1]]
b = np.where((xx - (HOLE[0] + 4) * UP) ** 2 + (yy - (HOLE[1] + 4) * UP) ** 2 < (16 * UP) ** 2, 1.0, b)
pts = []
for up in (False, True):
    p, q = (b[:-1], b[1:]) if up else (b[:, :-1], b[:, 1:])
    y, x = np.nonzero((p >= 0.5) != (q >= 0.5))
    t = (0.5 - p[y, x]) / (q[y, x] - p[y, x])
    pts.append(np.stack([x, y + t] if up else [x + t, y], 1))
pts = ((np.concatenate(pts) + 0.5) / UP - 4.0).astype(np.float32)
# how far each place is from the nearest of them (a block of places at a time: only the points any of them can be nearest to)
gw, gh = (W + 2 * AROUND) // STEP, (H + 2 * AROUND) // STEP
gx, gy = (np.arange(gw) + 0.5) * STEP - AROUND, (np.arange(gh) + 0.5) * STEP - AROUND
d = np.zeros((gh, gw), np.float32)
for j in range(0, gh, 16):
    for i in range(0, gw, 16):
        x, y = gx[i : i + 16], gy[j : j + 16]
        far = np.hypot(pts[:, 0] - x.mean(), pts[:, 1] - y.mean())
        near = pts[far <= far.min() + np.hypot(x[-1] - x[0], y[-1] - y[0]) + 0.01]
        d[j : j + 16, i : i + 16] = np.sqrt(((x[None, :, None] - near[None, None, :, 0]) ** 2 + (y[:, None, None] - near[None, None, :, 1]) ** 2).min(2))
whole = Image.new("L", (W + 2 * AROUND, H + 2 * AROUND), 0)
whole.paste(Image.fromarray((b * 255).clip(0, 255).astype(np.uint8)).resize(a.size, Image.BOX), (AROUND - 4, AROUND - 4))
inside = np.asarray(whole, dtype=np.float32)[: gh * STEP, : gw * STEP].reshape(gh, STEP, gw, STEP).mean((1, 3)) >= 127.5
Image.fromarray(np.round((np.where(inside, -d, d) + 600) * 32).clip(0, 65535).astype(np.uint16)).save(OUT + "record-edge.png", optimize=True)
print("record", pic.size, "outline", (gw, gh))
