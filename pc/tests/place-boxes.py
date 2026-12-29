# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
"""place-boxes.py <log> <how many lines at the least>: each box behind the player's controls (place.rs: place_grounds) has
everything that's in it inside, with a little air all round."""
import re, sys

lines = [l for l in open(sys.argv[1], encoding="utf-8", errors="replace") if l.startswith("   layout") and "| boxes " in l]
assert len(lines) >= int(sys.argv[2]), f"{len(lines)} lines with boxes"
for line in lines:
    boxes = re.findall(r"(\w+) (-?\d+) (-?\d+) (-?\d+) (-?\d+) holds (-?\d+) (-?\d+) (-?\d+) (-?\d+)", line.split("| boxes ")[1])
    assert boxes, line
    for name, *n in boxes:
        left, right, top, bottom, l, r, t, b = map(int, n)
        assert left < l and right > r and top < t and bottom > b, (name, n)
