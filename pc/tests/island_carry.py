# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The island carried as a drop (win.rs: pick_up, blob_step, land, settle), by real window messages posted to a test run's
# own island — pressed, held till taken, dragged quickly in 80 px steps, let go — never the real mouse. Each frame (its
# times.txt row): the drop's middle under the pointer (3 px), round within its stretch, no words while it's a drop,
# never off its screen; each let-go lands where it should, its words only once its shape is nearly whole.
# usage: island_carry.py <exe> <folder> <strip picture or -> [--net …]
import sys, time, glob, subprocess, ctypes, os, math
from ctypes import wintypes as wt
from PIL import Image, ImageDraw

exe, at, pics, net = os.path.abspath(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4:]
u = ctypes.WinDLL("user32")
u.PostMessageW.argtypes = (wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
CB = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


class MI(ctypes.Structure):
    _fields_ = [("cb", wt.DWORD), ("mon", wt.RECT), ("work", wt.RECT), ("flags", wt.DWORD)]


mi = MI()
mi.cb = ctypes.sizeof(MI)
u.MonitorFromPoint.argtypes = (wt.POINT, wt.DWORD)
u.MonitorFromPoint.restype = wt.HANDLE
u.GetMonitorInfoW(u.MonitorFromPoint(wt.POINT(0, 0), 1), ctypes.byref(mi))
b, wk = mi.mon, mi.work
DROP = 44


def rows_of(d):
    try:
        return [list(map(float, l.split())) for l in open(f"{d}/times.txt") if len(l.split()) == 17]
    except FileNotFoundError:
        return []


def run(look, name, plans):
    d = f"{at}/carry-{name}"
    os.makedirs(d, exist_ok=True)
    for f in glob.glob(f"{d}/strip-*.png") + glob.glob(f"{d}/times.txt"):
        os.remove(f)
    start = "set:Island look=Edge,look,island:drop:0.02:0.5,look,look" if look == "Edge" else "set:Island look=Floating,look,look"
    p = subprocess.Popen([exe, "--offscreen", "--mute", "--demo", "--size", "1280x800", "--profile", f"{d}/p", "--log", f"{d}/log", *net,
                          "--do", f"{start},look,island:shot:strip:4000:{d}", "--quit", "40"])
    found = []

    def cb(h, _):
        pid, buf = wt.DWORD(), ctypes.create_unicode_buffer(64)
        u.GetWindowThreadProcessId(h, ctypes.byref(pid))
        u.GetClassNameW(h, buf, 64)
        if pid.value == p.pid and buf.value == "NetherFlowNativeIsland":
            found.append(h)
        return True

    t0 = time.time()
    while len(rows_of(d)) < 5:
        assert time.time() - t0 < 150 and p.poll() is None, "the strip never started"
        time.sleep(0.05)
    u.EnumWindows(CB(cb), 0)
    assert found, "no island window"
    h = found[0]
    s = u.GetDpiForWindow(h) / 96.
    time.sleep(0.6)
    goes = []
    for path, pause in plans(s):
        r = rows_of(d)[-1]
        press = (round(r[9] - r[15]), round(r[10] - r[16]))  # (its middle, in its window)
        lp = lambda x, y: ((round(y) & 0xFFFF) << 16) | (round(x) & 0xFFFF)
        u.PostMessageW(h, 0x201, 1, lp(*press))
        t1 = time.time()
        while not any(r[7] > -9999 and r[14] == 2 for r in rows_of(d)[-3:]):  # held (Hold to move: 1 s): taken — and moved at once, as a hand does
            assert time.time() - t1 < 4, "not taken"
            time.sleep(0.01)
        took = [r for r in rows_of(d) if r[7] > -9999]
        org = (took[-1][7] - press[0], took[-1][8] - press[1])
        ptr = [org[0] + press[0], org[1] + press[1]]
        for x, y in path:
            n = max(1, math.ceil(math.hypot(x - ptr[0], y - ptr[1]) / 80))
            a = list(ptr)
            for i in range(1, n + 1):
                ptr = [a[0] + (x - a[0]) * i / n, a[1] + (y - a[1]) * i / n]
                u.PostMessageW(h, 0x200, 1, lp(ptr[0] - org[0], ptr[1] - org[1]))
                time.sleep(1 / 60)
        time.sleep(pause)
        u.PostMessageW(h, 0x202, 0, lp(ptr[0] - org[0], ptr[1] - org[1]))
        goes.append(len(rows_of(d)))
        time.sleep(2.2)  # flown, spread, settled
    p.kill() if p.poll() is None else None
    rows = rows_of(d)
    said = [l.split("island cmd ", 1)[1].split()[0] for l in open(f"{d}/log", encoding="utf-8", errors="replace") if "island cmd edge-" in l or "island cmd move-done" in l]
    return d, s, rows, goes, said


def drawn(d, r):
    # what a frame drew: the box round its opaque pixels (its faint shadow left out), on the screen — None: nothing at
    # all; False: no picture of it
    try:
        a = Image.open(f"{d}/strip-{int(r[0]):02d}.png").getchannel("A")
    except (FileNotFoundError, OSError):  # (none, or its last, cut short as the run ended)
        return False
    bb = a.point(lambda v: 255 if v > 128 else 0).getbbox()
    return bb and (r[15] + bb[0], r[16] + bb[1], r[15] + bb[2], r[16] + bb[3])


def check(name, d, s, rows, goes, lands):
    bad = []
    near, still_r, fast_l, words_in, off = 0, [], [], 0, 0
    prev_go = 0
    for k, g in enumerate(goes):
        seg = rows[prev_go:g]
        took = [i for i, r in enumerate(seg) if r[14] == 2 and i and seg[i - 1][14] != 2]  # (taken: a frame or two of the last carry, drawn before its let-go came, aside)
        t_take = seg[took[0]][1]
        last_move, last_ptr, behind = None, None, 0
        for r in seg[took[0]:]:
            if r[14] not in (1, 2, 3):
                continue
            words_in += r[13]
            lo, hi = (b.left + 34 * s, b.right - 34 * s), (b.top + 34 * s, b.bottom - 34 * s)
            inside = lo[0] <= r[7] <= lo[1] and hi[0] <= r[8] <= hi[1]  # (the pointer well in from its screen's sides: no rubber band)
            if r[14] == 2 and r[1] < t_take + 300 and inside:
                # gathering, the pointer already moving: the drop goes with it — never left behind it (only its reach
                # in from a side, as it's taken there, between them)
                bx = drawn(d, r)
                dd = bx and math.hypot((bx[0] + bx[2]) / 2 - r[7], (bx[1] + bx[3]) / 2 - r[8])
                behind = max(behind, dd or 0)
            if r[14] != 2 or r[1] < t_take + 300:
                continue
            if (r[7], r[8]) != last_ptr:
                last_ptr, last_move = (r[7], r[8]), r[1]
            if inside:
                # (its middle as drawn — its picture's, not what it says of itself)
                bx = drawn(d, r)
                if bx:
                    near = max(near, math.hypot((bx[0] + bx[2]) / 2 - r[7], (bx[1] + bx[3]) / 2 - r[8]))
            L, S = max(r[11], r[12]), min(r[11], r[12])
            fast_l.append((L / DROP, S / DROP))
            if r[1] - last_move >= 350:
                still_r.append(L / S)
        if behind > 40 * s:
            bad.append(f"let-go {k}: {behind:.0f} px behind the pointer as it gathered")
        # landed: its last frame, and its words only once its shape is within a tenth of that
        after = rows[g:goes[k + 1] if k + 1 < len(goes) else len(rows)]
        after = after[:next((i for i, r in enumerate(after) if i and r[14] == 2 and after[i - 1][14] != 2), len(after))]  # (till it's taken again)
        fin = after[-1]
        # (its words back only once its shape is within a tenth of its size — then they stay, as it wobbles still)
        r = next((r for r in after if r[13] > 0), None)
        if r and min(r[11] / fin[11], fin[11] / r[11], r[12] / fin[12], fin[12] / r[12]) < 0.9:
            bad.append(f"let-go {k}: words at {r[11]:.1f}x{r[12]:.1f} of {fin[11]:.1f}x{fin[12]:.1f} (phase {r[14]:.0f})")
        # (its words, once back, stay: never gone again as it wobbles still)
        back = next((i for i, r in enumerate(after) if r[13] > 0), None)
        if back is not None and any(r[13] == 0 for r in after[back:]):
            bad.append(f"let-go {k}: its words came back, went, and came back again")
        ok, what = lands[k](fin, s)
        if not ok:
            bad.append(f"let-go {k}: {what} (last row {fin[3:7]}, {fin[11]:.0}x{fin[12]:.0})")
        prev_go = g
    blank = 0
    for r in rows[next(i for i, r in enumerate(rows) if r[14] == 2):]:  # (from its first take: a test run's place till then is none)
        if not (b.left - 1 <= r[3] and r[5] <= b.right + 1 and b.top - 1 <= r[4] and r[6] <= b.bottom + 1):
            off += 1
        blank += drawn(d, r) is None  # (a frame with nothing on it: a blink)
    if blank:
        bad.append(f"{blank} frames with nothing drawn")
    print(f"{name}: frames {len(rows)} | pointer to middle at most {near:.1f} px | stretch at most {max((l for l, _ in fast_l), default=0):.2f} long, "
          f"{min((w for _, w in fast_l), default=1):.2f} wide | still at most {max(still_r, default=1):.3f} | words while a drop {words_in:.0f} | off screen {off}")
    if near > 3:
        bad.append(f"its middle {near:.1f} px from the pointer")
    if max((l for l, _ in fast_l), default=0) > 1.45 or min((w for _, w in fast_l), default=1) < 0.65:  # (drawn out fast as it still gathers, a hair squashed then: 0.67)
        bad.append("stretched past its limits")
    if still_r and max(still_r) > 1.05:
        bad.append(f"still but not round: {max(still_r):.3f}")
    if words_in:
        bad.append("words drawn while a drop")
    if off:
        bad.append(f"{off} frames off its screen")
    return bad


mid = ((b.left + b.right) / 2, (b.top + b.bottom) / 2)
# the Edge look, upright on the left side: quickly to the right side, then up to the top; let go near the top — across
# on it. Taken again and let go near the right side (held still first) — upright on it. Then pushed up into the top at a
# slant, past it, held there and let go — across on the top (a slanted drop held short of it stayed a drop: 15 Dec)
edge_plans = lambda s: [
    ([(b.right - 150 * s, mid[1]), (b.right - 150 * s, b.top + 60 * s)], 0.0),
    ([(b.right - 300 * s, mid[1] + 100 * s), (b.right - 60 * s, mid[1])], 0.6),
    ([(b.right - 400 * s, b.top - 40 * s)], 0.6),
]
edge_lands = [
    lambda f, s: (f[11] > f[12] and abs(f[4] - wk.top) <= 1 and f[14] == 0, "not across on the top"),
    lambda f, s: (f[12] > f[11] and abs(f[5] - wk.right) <= 1 and f[14] == 0, "not upright on the right"),
    lambda f, s: (f[11] > f[12] and abs(f[4] - wk.top) <= 1 and f[14] == 0, "not across on the top (pushed into it at a slant)"),
]
# the floating look, across at the top middle: the same way, then let go near the left side (held still first) — across
# by it, whole on its screen (never stood up: the user, 15 Dec); taken again, let go in the middle — across there; then
# pushed into the left side at a slant, past it, held and let go — across by it
float_plans = lambda s: [
    ([(b.right - 150 * s, mid[1]), (b.right - 150 * s, b.top + 100 * s), (b.left + 80 * s, b.top + 300 * s)], 0.6),
    ([(b.right - 150 * s, mid[1]), (mid[0], mid[1])], 0.0),
    ([(b.left - 40 * s, mid[1] - 200 * s)], 0.6),
]
float_lands = [
    lambda f, s: (f[11] > 3 * f[12] and f[3] >= b.left - 1 and f[3] < b.left + 300 * s and f[14] == 0, "not across by the left side"),
    lambda f, s: (f[11] > f[12] and abs((f[3] + f[5]) / 2 - mid[0]) <= 3 and f[14] == 0, "not across in the middle"),
    lambda f, s: (f[11] > 3 * f[12] and f[3] >= b.left - 1 and f[3] < b.left + 300 * s and f[14] == 0, "not across by the left side (pushed into it at a slant)"),
]

bad = []
d, s, rows, goes, said = run("Edge", "edge", edge_plans)
bad += [f"Edge: {x}" for x in check("Edge", d, s, rows, goes, edge_lands)]
if said[-6:] != ["edge-top", "move-done", "edge-right", "move-done", "edge-top", "move-done"]:
    bad.append(f"Edge: said {said}")
# the strip: about 24 frames of its first carry — picked up, carried, let go, poured on — each at its place on a quarter
# of the screen, the pointer a small cross
take = next(i for i, r in enumerate(rows) if r[14] == 2)
end = next((i for i in range(goes[0], len(rows)) if rows[i][14] == 0), len(rows) - 1) + 8
phase = lambda lo, hi, n: [lo + (hi - lo) * k // n for k in range(n)] if hi > lo else []
carry = [i for i in range(take, goes[0]) if rows[i][1] >= rows[take][1] + 400]
pick = phase(take, carry[0] if carry else goes[0], 6) + phase(carry[0] if carry else goes[0], goes[0], 6) + phase(goes[0], min(end, len(rows)), 12)
W4, H4 = (b.right - b.left) // 4, (b.bottom - b.top) // 4
cols = 6
sheet = Image.new("RGB", (cols * W4, ((len(pick) + cols - 1) // cols) * H4), (0, 0, 0))
last_ptr = None
for k, i in enumerate(pick):
    r = rows[i]
    f = f"{d}/strip-{int(r[0]):02d}.png"
    if not os.path.exists(f):
        continue
    im = Image.open(f).convert("RGBA")
    im = im.resize((max(1, im.width // 4), max(1, im.height // 4)))
    cell = Image.new("RGBA", (W4, H4), (44, 48, 56, 255))
    cell.alpha_composite(im, (0, 0)) if False else cell.paste(im, (int((r[15] - b.left) / 4), int((r[16] - b.top) / 4)), im)
    if r[7] > -9999:
        last_ptr = (r[7], r[8])
    if last_ptr:
        dr = ImageDraw.Draw(cell)
        x, y = (last_ptr[0] - b.left) / 4, (last_ptr[1] - b.top) / 4
        dr.line((x - 4, y, x + 4, y), fill=(255, 255, 255, 255))
        dr.line((x, y - 4, x, y + 4), fill=(255, 255, 255, 255))
    ImageDraw.Draw(cell).rectangle((0, 0, W4 - 1, H4 - 1), outline=(70, 74, 84, 255))
    sheet.paste(cell.convert("RGB"), ((k % cols) * W4, (k // cols) * H4))
sheet.save(pics if pics != "-" else f"{at}/island-strip.png")
d, s, rows, goes, said = run("Floating", "float", float_plans)
bad += [f"Floating: {x}" for x in check("Floating", d, s, rows, goes, float_lands)]
for x in bad:
    print("FAILED:", x)
sys.exit(1 if bad else 0)
