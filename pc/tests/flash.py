# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Windows: is any of the app's windows on show before its first picture (the white flash at the start)? A real start, muted,
# on a desktop nobody sees, each window's state written as it changes:   python tests/flash.py <netherflow.exe> [seconds]
# A line "ON THE SCREEN" comes only once, at the first picture (after the start film's graphics are ready: about 2 s).
import ctypes as C, ctypes.wintypes as W, sys, time, subprocess, os
exe, secs = sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 5
u, k, dwm = C.WinDLL('user32', use_last_error=True), C.WinDLL('kernel32', use_last_error=True), C.WinDLL('dwmapi')
u.CreateDesktopW.restype = W.HANDLE
u.CreateDesktopW.argtypes = [W.LPCWSTR, W.LPCWSTR, C.c_void_p, W.DWORD, W.DWORD, C.c_void_p]
desk = u.CreateDesktopW('nf_unseen', None, None, 0, 0x10000000, None)
assert desk, C.get_last_error()
class SI(C.Structure):
    _fields_ = [('cb', W.DWORD), ('r', W.LPWSTR), ('desk', W.LPWSTR), ('title', W.LPWSTR), ('x', W.DWORD), ('y', W.DWORD), ('xs', W.DWORD), ('ys', W.DWORD), ('xc', W.DWORD), ('yc', W.DWORD), ('fill', W.DWORD), ('flags', W.DWORD), ('show', W.WORD), ('cb2', W.WORD), ('r2', C.c_void_p), ('i', W.HANDLE), ('o', W.HANDLE), ('e', W.HANDLE)]
class PI(C.Structure):
    _fields_ = [('p', W.HANDLE), ('t', W.HANDLE), ('pid', W.DWORD), ('tid', W.DWORD)]
si, pi = SI(), PI(); si.cb = C.sizeof(si); si.desk = 'nf_unseen'
prof = os.path.join(os.environ['TEMP'], 'nf-flash'); os.makedirs(prof, exist_ok=True)
os.environ['NETHERFLOW_NO_LINKS'] = '1'
cmd = C.create_unicode_buffer(f'"{exe}" --demo --mute --net 127.0.0.1:9 --profile "{prof}" --quit {secs:g}')
assert k.CreateProcessW(None, cmd, None, None, False, 0, None, None, C.byref(si), C.byref(pi)), C.get_last_error()
t0 = time.perf_counter(); last = {}; cbt = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM); u.EnumDesktopWindows.argtypes = [W.HANDLE, cbt, W.LPARAM]
n = 0
def one(h, _):
    pid = W.DWORD(); u.GetWindowThreadProcessId(h, C.byref(pid))
    if pid.value != pi.pid: return True
    r = W.RECT(); u.GetWindowRect(h, C.byref(r)); c = W.DWORD(); dwm.DwmGetWindowAttribute(W.HWND(h), 14, C.byref(c), 4)
    cls = C.create_unicode_buffer(64); u.GetClassNameW(h, cls, 64)
    now = (bool(u.IsWindowVisible(h)), c.value, bool(u.IsZoomed(h)), r.right - r.left, r.bottom - r.top)
    if (r.right - r.left > 100 or now[0]) and last.get(h) != now:
        last[h] = now
        print(f'{(time.perf_counter()-t0)*1e3:7.1f} ms  {cls.value[:28]:28} shown {now[0]!s:5} cloaked {now[1]} maximized {now[2]!s:5} {now[3]}x{now[4]}  {"<-- ON THE SCREEN" if now[0] and not now[1] else ""}')
    return True
cb = cbt(one)
while k.WaitForSingleObject(pi.p, 0) == 0x102 and time.perf_counter() - t0 < secs + 6:
    u.EnumDesktopWindows(desk, cb, 0); n += 1
if k.WaitForSingleObject(pi.p, 3000) == 0x102: k.TerminateProcess(pi.p, 1); print('ended by the test')
u.CloseDesktop(desk); print('looked', n, 'times')
