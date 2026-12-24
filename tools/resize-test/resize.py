# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The app's off-screen window resized fast, as a quick drag of an edge does, and what Windows shows of it meanwhile:
# PrintWindow(PW_RENDERFULLCONTENT) pictures taken on a thread of their own, counted for white and for black.
# python resize.py <netherflow.exe> <out folder> [right|left|corner] [steps] [extra app flags...]
import ctypes, ctypes.wintypes as W, subprocess, sys, os, time, threading, math, tempfile, json
import numpy as np
from PIL import Image

exe, out = sys.argv[1], sys.argv[2]
mode = sys.argv[3] if len(sys.argv) > 3 else "right"
steps = int(sys.argv[4]) if len(sys.argv) > 4 else 400
extra = sys.argv[5:]
os.makedirs(out, exist_ok=True)
u = ctypes.WinDLL("user32", use_last_error=True)
g = ctypes.WinDLL("gdi32")
u.SetWindowPos.argtypes = [W.HWND, W.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, W.UINT]
u.PrintWindow.argtypes = [W.HWND, W.HDC, W.UINT]
u.GetWindowRect.argtypes = [W.HWND, ctypes.POINTER(W.RECT)]
g.CreateCompatibleDC.restype = W.HDC
g.CreateDIBSection.restype = W.HBITMAP
g.CreateDIBSection.argtypes = [W.HDC, ctypes.c_void_p, W.UINT, ctypes.POINTER(ctypes.c_void_p), W.HANDLE, W.DWORD]
g.SelectObject.argtypes = [W.HDC, W.HGDIOBJ]
g.SelectObject.restype = W.HGDIOBJ
g.DeleteObject.argtypes = [W.HGDIOBJ]
g.DeleteDC.argtypes = [W.HDC]

tmp = tempfile.mkdtemp()
# (ONSCREEN=1: on the real screen — only when the person at the PC has said so; its throwaway profile with the island
# off, and Windows' media box left alone, as off screen)
on = bool(os.environ.get("ONSCREEN"))
X0, Y0 = (160, 120) if on else (-4000, -4000)
if on:
    os.makedirs(tmp + "/p")
    with open(tmp + "/p/store.json", "w") as f:
        json.dump({"netherflow.island": "Off"}, f)
p = subprocess.Popen([exe, *([] if on else ["--offscreen"]), "--mute", "--demo", "--size", "1280x800", "--profile", tmp + "/p", "--log", out + "/app.log", "--quit", "60", *extra],
                     env=dict(os.environ, NETHERFLOW_NO_MEDIA_BOX="1"))

def find():
    found = []
    CB = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def cb(h, _):
        pid = W.DWORD()
        u.GetWindowThreadProcessId(h, ctypes.byref(pid))
        t = ctypes.create_unicode_buffer(64)
        u.GetWindowTextW(h, t, 64)
        if pid.value == p.pid and u.IsWindowVisible(h) and t.value.endswith("NetherFlow"):  # ("<song> — NetherFlow" too)
            r = W.RECT()
            u.GetWindowRect(h, ctypes.byref(r))
            found.append(((r.right - r.left) * (r.bottom - r.top), h))
        return True
    u.EnumWindows(CB(cb), 0)
    return max(found)[1] if found else None

h = None
for _ in range(200):
    h = find()
    if h:
        break
    time.sleep(0.05)
if not h:
    print("no window")
    p.kill()
    sys.exit(1)
time.sleep(5)  # (its first frames, the backdrop's programs)
probe = os.environ.get("PROBE")
pp = None
if probe:
    pp = subprocess.Popen([probe, str(h), str((float(os.environ.get("FOLLOW") or 0) or steps * 0.06) + 4), out + "/wgc"])
    time.sleep(1.5)

class BIH(ctypes.Structure):
    _fields_ = [("biSize", W.DWORD), ("biWidth", W.LONG), ("biHeight", W.LONG), ("biPlanes", W.WORD), ("biBitCount", W.WORD),
                ("biCompression", W.DWORD), ("biSizeImage", W.DWORD), ("biXPelsPerMeter", W.LONG), ("biYPelsPerMeter", W.LONG),
                ("biClrUsed", W.DWORD), ("biClrImportant", W.DWORD)]

def grab():
    r = W.RECT()
    u.GetWindowRect(h, ctypes.byref(r))
    w, hh = r.right - r.left, r.bottom - r.top
    mdc = g.CreateCompatibleDC(None)
    bi = BIH(ctypes.sizeof(BIH), w, -hh, 1, 32, 0, 0, 0, 0, 0, 0)
    bits = ctypes.c_void_p()
    hb = g.CreateDIBSection(mdc, ctypes.byref(bi), 0, ctypes.byref(bits), None, 0)
    old = g.SelectObject(mdc, hb)
    ok = u.PrintWindow(h, mdc, 2)
    a = np.ctypeslib.as_array((ctypes.c_ubyte * (w * hh * 4)).from_address(bits.value)).reshape(hh, w, 4)[:, :, :3].copy()
    g.SelectObject(mdc, old)
    g.DeleteObject(hb)
    g.DeleteDC(mdc)
    return ok, a

def stats(a):
    white = (a.min(axis=2) >= 235)
    black = (a.max(axis=2) <= 3)
    hh, w = white.shape
    rs, bs = slice(int(w * 0.85), None), slice(int(hh * 0.85), None)
    ls = slice(0, int(w * 0.15))
    return dict(white=float(white.mean()), black=float(black.mean()),
                white_r=float(white[:, rs].mean()), white_b=float(white[bs, :].mean()), white_l=float(white[:, ls].mean()),
                black_r=float(black[:, rs].mean()), black_b=float(black[bs, :].mean()), black_l=float(black[:, ls].mean()))

ok, a = grab()
Image.fromarray(a[:, :, ::-1]).save(out + "/before.png")
base = stats(a)
print("before", ok, a.shape, {k: round(v, 3) for k, v in base.items()})

go = True
caps = []
def capper():
    n = 0
    while go:
        t = time.perf_counter()
        r0 = W.RECT()
        u.GetWindowRect(h, ctypes.byref(r0))
        ok, a = grab()
        s = stats(a)
        s["t"], s["size"], s["took"] = t, a.shape[:2], time.perf_counter() - t
        if len(caps) % 15 == 7 and len(caps) < 120:
            Image.fromarray(a[:, :, ::-1]).save(f"{out}/cap{len(caps):03d}.png")
        caps.append(s)
        odd = s["white"] > base["white"] + 0.01 or s["black"] > max(0.5, base["black"] + 0.3)
        if odd and n < 40:
            Image.fromarray(a[:, :, ::-1]).save(f"{out}/odd{n:02d}.png")
            s["file"] = f"odd{n:02d}.png"
            n += 1
th = threading.Thread(target=capper)
if not probe:
    th.start()

# FOLLOW=<seconds>: the pointer moves by itself, as a hand does, and the window follows it as Windows' own loop does —
# whenever the app's thread has done the last step, the next is where the pointer is then (one asked at a time). Read
# at each refresh of the screen (DwmFlush): how far the window is behind the pointer, and the refreshes it stood still
# while the pointer moved (a stutter). With ASYNC=1 too. (A step asked is made with the place it was asked with; the
# real loop takes the pointer's place when it gets to it, so a step held up by a frame counts here up to twice)
follow = float(os.environ.get("FOLLOW") or 0)
k32, dwm = ctypes.WinDLL("kernel32"), ctypes.WinDLL("dwmapi")
def qpc():
    v = ctypes.c_int64()
    k32.QueryPerformanceCounter(ctypes.byref(v))
    return v.value
QF = ctypes.c_int64()
k32.QueryPerformanceFrequency(ctypes.byref(QF))
def rect():
    r = W.RECT()
    u.GetWindowRect(h, ctypes.byref(r))
    return (r.left, r.top, r.right - r.left, r.bottom - r.top)
def path(t):
    x0, y0, w0, h0 = X0, Y0, 1280, 800
    d = round(260 * math.sin(2 * math.pi * t / 1.2))  # (an edge at up to 1360 px a second)
    if mode == "move":  # (up to 1960 px a second)
        return (x0 + round(500 * math.sin(2 * math.pi * t / 1.6)), y0 + round(150 * math.sin(2 * math.pi * t / 1.1)), w0, h0)
    return {"right": (x0, y0, w0 + d, h0), "left": (x0 - d, y0, w0 + d, h0), "top": (x0, y0 - d // 2, w0, h0 + d // 2)}.get(mode, (x0, y0, w0 + d, h0 + d // 2))
def edges(r):
    return (r[0], r[1], r[0] + r[2], r[1] + r[3])
def behind(a, b):
    return max(abs(p - q) for p, q in zip(edges(a), edges(b)))
def run_follow():
    t0, vb, done, go = qpc(), [], [], [True]
    now = lambda: (qpc() - t0) / QF.value
    def sampler():
        while go[0]:
            dwm.DwmFlush()
            t = now()
            vb.append((t, rect(), path(t)))
    sm = threading.Thread(target=sampler)
    sm.start()
    pend, asked = None, 0.
    while (t := now()) < follow:
        p = path(t)
        if pend is not None and (rect() == pend or t - asked > 0.5):
            done.append(t - asked)
            pend = None
        if pend is None and p != rect():
            u.SetWindowPos(h, None, *p, SWP | (0x0001 if mode == "move" else 0))
            pend, asked = p, t
        time.sleep(0.0005)
    go[0] = False
    sm.join()
    first = [behind(wr, pr) for t, wr, pr in vb if t <= 0.3]  # (the drag's first moments: told apart)
    vb = [v for v in vb if v[0] > 0.3]
    hist = [(i / 1000, path(i / 1000)) for i in range(int(follow * 1000) + 1)]
    px, ms = [], []
    for t, wr, pr in vb:
        px.append(behind(wr, pr))
        ms.append(1000 * min((abs(t - tau) + 1e3 * (behind(wr, p) > 2) for tau, p in hist if t - 0.3 <= tau <= t), default=999))
    still = sum(1 for a, b in zip(vb, vb[1:]) if behind(a[2], b[2]) >= 4 and behind(a[1], b[1]) < 1)
    q = lambda v, f: sorted(v)[min(len(v) - 1, int(len(v) * f))] if v else -1
    ms = [m for m in ms if m < 999]
    print(f"{mode} follow: {len(vb)} refreshes; behind the pointer median {q(px, .5)} px / {q(ms, .5):.0f} ms, 95% {q(px, .95)} px / {q(ms, .95):.0f} ms, max {max(px, default=-1)} px (in its first 0.3 s: {max(first, default=-1)} px); "
          f"stood still while the pointer moved: {still}; steps {len(done)}, each done in median {1000 * q(done, .5):.1f} ms, 95% {1000 * q(done, .95):.1f}, max {1000 * max(done, default=0):.1f}")
    return done

SWP = 0x0004 | 0x0010  # NOZORDER | NOACTIVATE
# (ASYNC=1: as Windows' own resize loop does it — inside its loop's messages, each step made on the app's own thread, the
# next only once it's done)
asyn = bool(os.environ.get("ASYNC"))
u.SendMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
u.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, ctypes.POINTER(ctypes.c_size_t)]
if asyn:
    SWP |= 0x4000
    u.SendMessageW(h, 0x0231, 0, 0)  # WM_ENTERSIZEMOVE
x0, y0, w0, h0 = X0, Y0, 1280, 800
times = run_follow() if follow else []
for i in range(0 if follow else steps):
    d = int(260 * math.sin(i / 9.0))  # (in and out by up to 260 px, ~30 px a step at its fastest)
    if mode == "right":
        x, y, w, hh = x0, y0, w0 + d, h0
    elif mode == "left":
        x, y, w, hh = x0 - d, y0, w0 + d, h0
    elif mode == "move":
        x, y, w, hh = x0 + 3 * d, y0 + d, w0, h0
    elif mode == "top":
        x, y, w, hh = x0, y0 - d // 2, w0, h0 + d // 2
    elif mode == "big":
        import random
        r = random.Random(i)
        dw, dh = r.randint(-350, 450), r.randint(-220, 300)
        x, y, w, hh = x0 - (dw if i % 2 else 0), y0 - (dh if i % 3 == 0 else 0), w0 + dw, h0 + dh
    else:
        x, y, w, hh = x0, y0, w0 + d, h0 + d // 2
    t = time.perf_counter()
    u.SetWindowPos(h, None, x, y, w, hh, SWP | (0x0001 if mode == "move" else 0))
    if asyn:
        res = ctypes.c_size_t()
        u.SendMessageTimeoutW(h, 0, 0, 0, 0, 2000, ctypes.byref(res))  # (WM_NULL: back once the step's done)
    times.append(time.perf_counter() - t)
    time.sleep(0.004)  # (a mouse's next move)
if asyn:
    u.SendMessageW(h, 0x0232, 0, 0)  # WM_EXITSIZEMOVE
go = False
if not probe:
    th.join()
else:
    caps = [dict(white=0, black=0, took=0)]
    pp.wait(timeout=90)
time.sleep(0.5)
ok, a = grab()
Image.fromarray(a[:, :, ::-1]).save(out + "/after.png")
p.kill()

times.sort()
print(f"{mode}: {steps} steps; SetWindowPos took median {1000*times[len(times)//2]:.1f} ms, 90% {1000*times[int(len(times)*.9)]:.1f}, max {1000*times[-1]:.1f}")
n = len(caps)
odd_w = [c for c in caps if c["white"] > base["white"] + 0.01]
odd_b = [c for c in caps if c["black"] > max(0.5, base["black"] + 0.3)]
tk = sorted(c["took"] for c in caps)
print(f"PrintWindow took median {1000*tk[len(tk)//2]:.1f} ms, max {1000*tk[-1]:.1f}")
print(f"{n} pictures: {len(odd_w)} with white ({max([c['white'] for c in caps] or [0]):.3f} at most), {len(odd_b)} mostly black")
for c in (odd_w + odd_b)[:12]:
    print({k: (round(v, 3) if isinstance(v, float) else v) for k, v in c.items() if k != "t"})
