# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# smoke-place.sh: the designer's last layout line — the volume in the middle of the window, where it was dragged; the
# buttons larger, as their corner was dragged, in their own shape.
import re
import sys

last = [l for l in open(sys.argv[1], encoding="utf-8", errors="replace") if l.startswith("   layout")][-1]
at = {m[1]: [float(x) for x in m.groups()[1:]] for m in re.finditer(r"(\w+) (-?\d+),(-?\d+) (\d+)x(\d+)", last)}
volume, buttons = at["Volume"], at["Buttons"]
assert abs(volume[0] - 640) <= 1 and abs(volume[1] - 287) < 12, volume
assert buttons[2] > 350 and abs(buttons[2] / buttons[3] - 3.22) < 0.05, buttons
