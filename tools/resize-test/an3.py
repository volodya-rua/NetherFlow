# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
import sys
rows = []
for l in open(sys.argv[1] + "/wgc/frames.txt"):
    p = l.split()
    d = dict(zip(p[4::2], p[5::2]))
    rows.append((int(p[2]), int(p[3]), float(d.get("xr", -1)), float(d.get("yb", -1)), int(d.get("sum", 0))))
def ref(i):
    v = sorted(r[i] for r in rows[:20] if r[i] > 0)
    return v[len(v) // 2] if v else 0
rx, ry = ref(2), ref(3)
badx = [r for r in rows if r[2] <= 0 or abs(r[2] - rx) > 2.0]
bady = [r for r in rows if ry and (r[3] <= 0 or abs(r[3] - ry) > 3.0)]
bad = [r for r in rows if r in badx or r in bady]
same = sum(1 for a, b in zip(rows, rows[1:]) if a[4] == b[4])
ch = sum(1 for a, b in zip(rows, rows[1:]) if a[:2] != b[:2])
print(f"{sys.argv[1]}: {len(rows)} frames, size changed {ch} times; out of place: {len(bad)} ({100*len(bad)/max(1,len(rows)):.1f}%) — sideways {len(badx)}, up/down {len(bady)}; frames the same as the one before: {same}")
# (with NETHERFLOW_SIZE_MARK: the size each frame was drawn at, read from its colour, against the size Windows showed it at)
marks = []
for l in open(sys.argv[1] + "/wgc/frames.txt"):
    p = l.split()
    d = dict(zip(p[4::2], p[5::2]))
    if len(d.get("mk", "")) == 6:
        r, g, b = (int(d["mk"][i:i + 2], 16) for i in (0, 2, 4))
        marks.append((int(p[2]), int(p[3]), r | (g & 15) << 8, b | (g >> 4) << 8))
if marks:
    off = [m for m in marks if m[:2] != m[2:]]
    grow = [m for m in off if m[0] > m[2] or m[1] > m[3]]
    print(f"  drawn at another size than shown: {len(off)} of {len(marks)} ({100*len(off)/len(marks):.1f}%), {len(grow)} of them shown bigger than drawn; most off {max((abs(m[0]-m[2]) + abs(m[1]-m[3]) for m in off), default=0)} px {off[:3]}")
