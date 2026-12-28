# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# smoke-place.sh: a design kept before the pieces draws as it did — each piece where its group's move takes it (its
# middle as far from the group's, and its size, times the group's) — from the designer's frames in their own places (the
# first log) and in that design (the second).
import sys

GROUPS = {"Buttons": ["Skip back", "Previous", "Play", "Next", "Skip forward", "Shuffle", "Repeat"], "Song": ["Cover", "Title", "Artist", "From"], "Actions": ["Like", "Sing", "Queue", "More", "Sound"], "Time": ["Song time", "Sync"]}


def frames(log):
    line = [l for l in open(log, encoding="utf-8", errors="replace") if l.startswith("   layout") and "| frames " in l][-1]
    out = {}
    for e in line.split("| frames ", 1)[1].strip().split(", "):
        name, at, size = e.rsplit(" ", 2)
        out[name] = [float(v) for v in at.split(",") + size.split("x")]
    return out


own, now = frames(sys.argv[1]), frames(sys.argv[2])
assert abs(now["Buttons"][2] / own["Buttons"][2] - 1.5) < 0.02, now["Buttons"]
for g, pieces in GROUPS.items():
    (gx, gy, gw, _), (nx, ny, nw, _) = own[g], now[g]
    k = nw / gw
    for p in [p for p in pieces if p in own]:  # (From: only while it plays from a list)
        x, y, w, h = own[p]
        want = [nx + (x - gx) * k, ny + (y - gy) * k, w * k, h * k]
        assert all(abs(a - b) <= 2 for a, b in zip(now[p], want)), (g, p, now[p], want)
