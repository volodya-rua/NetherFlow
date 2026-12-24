# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
import sys, numpy as np
from PIL import Image
for f in sys.argv[1:]:
    b = open(f, "rb").read()
    w, h = int.from_bytes(b[:4], "little"), int.from_bytes(b[4:8], "little")
    a = np.frombuffer(b[8:], np.uint8).reshape(h, w, 4)[:, :, [2, 1, 0]]
    Image.fromarray(a).save(f[:-5] + ".png")
