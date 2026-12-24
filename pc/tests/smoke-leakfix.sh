# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- a long session (read in by smoke.sh: $EXE, $T and $NET are its) ----------
# Windows ending the session (shut down, restart, sign out): store.json, written 30 s after a change, is written at once.
# A playlist made, then WM_QUERYENDSESSION sent as Windows sends it — to each of this test app's own windows, never the
# real session: the app lets the session end, and the playlist is in store.json once it has answered (not before).
# Another made, then the PC going to sleep (WM_POWERBROADCAST, PBT_APMSUSPEND): in it once that's answered. A third,
# then WM_ENDSESSION alone, as a forced shutdown sends it: in it once it's answered, after which Windows may end the app
# at any moment. The app goes on and closes as it would. Windows' own frame (frame.rs); eframe's (--old-frame) has no
# hook for these messages (frame.rs, save).
if command -v cygpath > /dev/null; then
    n=$((n + 1))
    rm -rf "$T/end"
    mkdir -p "$T/end"
    looks=$(printf 'look,%.0s' $(seq 20))
    python - "$n" "$T/end" "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/end/p" --log "$T/end/log" $NET \
        --do "newlist:Shutdown songs,${looks}newlist:Sleep songs,${looks}newlist:Forced songs,look" --quit 25 <<'EOF' || exit 1
import ctypes, os, subprocess, sys, time
from ctypes import wintypes as W
n, d, cmd = sys.argv[1], sys.argv[2], sys.argv[3:]
store, log = os.path.join(d, "p", "store.json"), os.path.join(d, "log")
def read(f):
    try:
        return open(f, encoding="utf-8", errors="replace").read()
    except OSError:
        return ""
def fail(why):
    print(f"FAILED, run {n}: {why}")
    print(read(log)[-3000:])
    app.kill()  # (the test's own app alone)
    sys.exit(1)
def made(name):
    t = time.time()
    while f"do newlist:{name}" not in read(log):
        if app.poll() is not None or time.time() - t > 150:
            fail(f'the playlist "{name}" was never made (the app gone, or 150 s)')
        time.sleep(0.1)
    if name in read(store):
        fail(f'"{name}" was in store.json before Windows\' message: written on its own meanwhile, too late to tell (rerun alone)')
u = ctypes.windll.user32
Each = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
u.EnumWindows.argtypes = [Each, W.LPARAM]
u.GetWindowThreadProcessId.argtypes = [W.HWND, ctypes.POINTER(W.DWORD)]
u.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, ctypes.POINTER(ctypes.c_size_t)]
u.SendMessageTimeoutW.restype = ctypes.c_ssize_t
def tell(m, w):  # (to each top-level window of the test app's, as Windows tells every app's; 5 s each at most)
    own = []
    def each(h, _):
        p = W.DWORD()
        u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == app.pid:
            own.append(h)
        return True
    u.EnumWindows(Each(each), 0)
    if not own:
        fail("no window of the test app's to tell")
    r, said = ctypes.c_size_t(), []
    for h in own:
        sent = u.SendMessageTimeoutW(h, m, w, 0, 0, 5000, ctypes.byref(r))  # (SMTO_NORMAL)
        said.append(r.value if sent else "no answer")
    return said
cmd[0] = os.path.abspath(cmd[0])
app = subprocess.Popen(cmd)
made("Shutdown songs")
said = tell(0x11, 0)  # WM_QUERYENDSESSION: may the session end?
if not all(s not in (0, "no answer") for s in said):
    fail(f"the app held the session's end back, or didn't answer: {said}")
if "Shutdown songs" not in read(store):
    fail("the playlist made wasn't in store.json once WM_QUERYENDSESSION was answered")
made("Sleep songs")
tell(0x218, 4)  # WM_POWERBROADCAST, PBT_APMSUSPEND: the PC goes to sleep
if "Sleep songs" not in read(store):
    fail("the playlist made wasn't in store.json once WM_POWERBROADCAST (going to sleep) was answered")
made("Forced songs")
tell(0x16, 1)  # WM_ENDSESSION, TRUE: the session ends
if "Forced songs" not in read(store):
    fail("the playlist made wasn't in store.json once WM_ENDSESSION was answered")
try:
    code = app.wait(180)
except subprocess.TimeoutExpired:
    fail("the app didn't close at its --quit after Windows' messages")
if code != 0:
    fail(f"the app's exit code {code} after Windows' messages")
print(f"ok {n}: the session's end, as Windows tells it: store.json written at once ({len(said)} windows told)")
EOF
fi
