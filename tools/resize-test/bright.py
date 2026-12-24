# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
import sys
for d in sys.argv[1:]:
    rows = []
    for l in open(d + "/wgc/frames.txt"):
        p = l.split(); kv = dict(zip(p[4::2], p[5::2]))
        w, h = int(p[2]), int(p[3]); t = float(p[1])
        n = ((w + 1) // 2) * ((h + 1) // 2) * 3
        rows.append((t, w, h, int(kv["sum"]) / n, float(kv["xr"])))
    base = sorted(r[3] for r in rows[:20])[10]
    dark = [r for r in rows if r[3] < base * 0.6]
    dts = sorted(b[0] - a[0] for a, b in zip(rows, rows[1:]))
    mid = rows[60:-60]
    dm = sorted(b[0] - a[0] for a, b in zip(mid, mid[1:]))
    print(f"{d:14s} idle brightness {base:.1f}; darkest {min(r[3] for r in rows):.1f}; frames under 60%: {len(dark)} {[(r[1], r[2], round(r[3])) for r in dark[:4]]}; gap median {1000*dm[len(dm)//2]:.1f} ms, 90% {1000*dm[int(len(dm)*.9)]:.1f}, max {1000*dm[-1]:.1f}")
