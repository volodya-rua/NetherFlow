# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# What the probe saw, by the app's size mark (NETHERFLOW_SIZE_MARK=1, main.rs): frames drawn at another size than
# the window had when Windows showed them (an old frame stretched to fit: "stale"), frames with white or more black at an
# edge than at rest, and the gaps between frames — over the resize (from the first change of size to the last), or for a
# drag (no change of size) over the run past its first and last half second.
# python marks.py <out folder>...
import re, sys

def drawn(mk):  # (the mark's colour, RRGGBB: the width's low 8 bits in red, the height's in blue, the high 4 of each in green)
    if len(mk) != 6:
        return None
    r, g, b = (int(mk[i:i + 2], 16) for i in (0, 2, 4))
    return r | (g & 15) << 8, b | (g >> 4) << 8

E = re.compile(r"white ([\d.]+) r ([\d.]+) b ([\d.]+) l ([\d.]+) \| black ([\d.]+) r ([\d.]+) b ([\d.]+) l ([\d.]+) t ([\d.]+)")
for d in sys.argv[1:]:
    rows = []
    for l in open(d + "/wgc/frames.txt"):
        p = l.split()
        kv = dict(zip(p[4::2], p[5::2]))
        rows.append(dict(t=float(p[1]), w=int(p[2]), h=int(p[3]), mk=kv.get("mk", "-"), e=[float(x) for x in E.search(l).groups()]))
    rest = rows[:20]
    ch = [i for i in range(1, len(rows)) if (rows[i]["w"], rows[i]["h"]) != (rows[i - 1]["w"], rows[i - 1]["h"])]
    ph = rows[ch[0] - 1:ch[-1] + 1] if ch else [r for r in rows if rows[0]["t"] + 0.5 < r["t"] < rows[-1]["t"] - 0.5]
    marked = [r for r in ph if drawn(r["mk"])]
    # (the window is a row taller than its client: a frame drawn at the client size is its own, not stale)
    stale = [r for r in marked if drawn(r["mk"])[0] != r["w"] or r["h"] - drawn(r["mk"])[1] not in (0, 1)]
    white = [r for r in ph if r["e"][0] > max(r["e"][0] for r in rest) + 0.01]
    edge = [max(r["e"][k] for r in rest) + 0.1 for k in range(5, 9)]  # (black at rest, right, bottom, left, top)
    black = [r for r in ph if any(r["e"][5 + k] > edge[k] for k in range(4))]
    gaps = sorted(1000 * (b["t"] - a["t"]) for a, b in zip(ph, ph[1:]))
    q = lambda f: gaps[min(len(gaps) - 1, int(len(gaps) * f))] if gaps else 0
    dur = ph[-1]["t"] - ph[0]["t"] if ph else 0
    print(f"{d}: {len(ph)} frames in {dur:.1f} s ({len(ch)} sizes); stale {len(stale)} ({100 * len(stale) / max(1, len(marked)):.1f}%), "
          f"unmarked {len(ph) - len(marked)}; white {len(white)}, black at an edge {len(black)}; "
          f"gaps median {q(.5):.1f} ms, 90% {q(.9):.1f}, max {q(1):.1f}, over 25 ms {sum(g > 25 for g in gaps)}")
    for r in stale[:3]:
        print(f"   stale: window {r['w']}x{r['h']}, frame %dx%d" % drawn(r["mk"]))
