# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The app's own account of a resize (NETHERFLOW_TRACE=<file>: frame.rs) on one time line with what Windows showed (the
# probe's frames, NETHERFLOW_SIZE_MARK=1 set): around each frame drawn at another size than the window had, what the app and
# Windows did just before. Both clocks are Windows' performance counter.
# python timeline.py <out folder> <trace file> [frames to show]
import sys

def drawn(mk):  # (the size mark's colour, RRGGBB, as marks.py reads it)
    if len(mk) != 6:
        return None
    r, g, b = (int(mk[i:i + 2], 16) for i in (0, 2, 4))
    return r | (g & 15) << 8, b | (g >> 4) << 8

d, tr = sys.argv[1], sys.argv[2]
show = int(sys.argv[3]) if len(sys.argv) > 3 else 6
ev, odd = [], []
for l in open(d + "/wgc/frames.txt"):
    p = l.split()
    kv = dict(zip(p[4::2], p[5::2]))
    t, w, h = float(p[1]), int(p[2]), int(p[3])
    m = drawn(kv.get("mk", "-"))
    ok = m in (None, (w, h))
    ev.append((t, f"=== shown: window {w}x{h}, frame {'%dx%d' % m if m else '-'}{'' if ok else '   <-- not its size'}"))
    if not ok:
        odd.append(t)
for l in open(tr):
    t, e = l.split(None, 1)
    ev.append((float(t), "    " + e.strip()))
ev.sort()
flushes = [t for t, e in ev if e == "    flush"]
print(f"{len(odd)} frames not at the window's size; the compositor came round {len(flushes)} times")
for t0 in odd[:show]:
    print(f"--- {t0:.4f}")
    for t, e in ev:
        if t0 - 0.035 <= t <= t0 + 0.004:
            print(f"   {1000 * (t - t0):+7.1f} ms {e}")
