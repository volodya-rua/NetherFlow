#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# A Wayland compositor that shows nothing: the Linux app's window, off any screen, for the tests in WSL (every.py,
# every-wsl.sh) — where the only display is WSLg's, which is the user's own screen. It speaks just enough of the protocol
# for a window to be made and drawn: the compositor, shared-memory buffers (software graphics: lavapipe), xdg-shell, one
# output, a seat with nothing in it; each buffer handed back at once, each frame callback at the next 60th of a second.
# The app's pictures are its own (--shot), so nothing here ever looks at a pixel. Python's standard library only.
#
#   python3 nullwl.py <socket path>      (then WAYLAND_DISPLAY=<socket path>; it stops by itself 10 minutes after its last client)
import os, selectors, socket, struct, sys, time

GLOBALS = [("wl_compositor", 4), ("wl_subcompositor", 1), ("wl_shm", 1), ("xdg_wm_base", 3), ("wl_output", 3), ("wl_seat", 5)]
# (each interface's requests that end the object: the client is told its id is free again)
DESTROY = {"wl_surface": 0, "wl_region": 0, "wl_shm_pool": 1, "wl_buffer": 0, "xdg_wm_base": 0, "xdg_positioner": 0, "xdg_surface": 0, "xdg_toplevel": 0, "xdg_popup": 0, "wl_subcompositor": 0, "wl_subsurface": 0, "wl_output": 0, "wl_seat": 3, "wl_pointer": 1, "wl_keyboard": 0, "wl_touch": 0}
# (requests that make an object: interface, opcode -> the new object's interface; its id is the first argument)
MAKES = {("wl_display", 0): "wl_callback", ("wl_display", 1): "wl_registry", ("wl_compositor", 0): "wl_surface", ("wl_compositor", 1): "wl_region",
         ("wl_surface", 3): "wl_callback", ("wl_shm", 0): "wl_shm_pool", ("wl_shm_pool", 0): "wl_buffer", ("xdg_wm_base", 1): "xdg_positioner",
         ("xdg_wm_base", 2): "xdg_surface", ("xdg_surface", 1): "xdg_toplevel", ("xdg_surface", 2): "xdg_popup", ("wl_subcompositor", 1): "wl_subsurface",
         ("wl_seat", 0): "wl_pointer", ("wl_seat", 1): "wl_keyboard", ("wl_seat", 2): "wl_touch"}


def s_arg(text):
    b = text.encode() + b"\0"
    return struct.pack("<I", len(b)) + b + b"\0" * (-len(b) % 4)


class Client:
    def __init__(self, sock):
        self.sock, self.buf, self.fds, self.out = sock, b"", [], b""
        self.objs = {1: "wl_display"}
        self.outputs, self.pending, self.configured = [], {}, set()
        self.frames = []

    def send(self, oid, op, payload=b""):
        self.out += struct.pack("<II", oid, (8 + len(payload)) << 16 | op) + payload

    def flush(self):
        while self.out:
            try:
                n = self.sock.send(self.out)
            except BlockingIOError:
                return
            except OSError:
                self.out = b""
                return
            self.out = self.out[n:]

    def gone(self, oid):
        self.objs.pop(oid, None)
        if oid < 0xff000000:
            self.send(1, 1, struct.pack("<I", oid))  # (wl_display.delete_id)


SERIAL = [0]


def serial():
    SERIAL[0] += 1
    return SERIAL[0]


def request(c, oid, op, a):
    iface = c.objs.get(oid)
    if iface is None:
        return
    u = lambda i: struct.unpack_from("<I", a, i)[0]
    if (iface, op) in MAKES:
        new = MAKES[(iface, op)]
        nid = u(0)
        c.objs[nid] = new
        if new == "wl_callback" and iface == "wl_display":
            c.send(nid, 0, struct.pack("<I", serial()))
            c.gone(nid)
        elif new == "wl_callback":
            c.frames.append(nid)
        elif new == "wl_registry":
            for i, (name, ver) in enumerate(GLOBALS):
                c.send(nid, 0, struct.pack("<I", i + 1) + s_arg(name) + struct.pack("<I", ver))
        elif new == "wl_shm_pool" and c.fds:
            os.close(c.fds.pop(0))  # (never looked at: nothing is shown)
        return
    if iface == "wl_registry" and op == 0:
        name = u(0)
        n = u(4)
        want = a[8:8 + n - 1].decode()
        off = 8 + n + (-n % 4)
        ver, nid = u(off), u(off + 4)
        got = GLOBALS[name - 1][0] if 0 < name <= len(GLOBALS) else want
        c.objs[nid] = got
        if got == "wl_shm":
            for fmt in (0, 1):
                c.send(nid, 0, struct.pack("<I", fmt))
        elif got == "wl_output":
            c.outputs.append(nid)
            c.send(nid, 0, struct.pack("<iiiii", 0, 0, 520, 325, 0) + s_arg("NetherFlow") + s_arg("tests") + struct.pack("<i", 0))
            c.send(nid, 1, struct.pack("<Iiii", 3, 1920, 1200, 60000))
            if ver >= 2:
                c.send(nid, 3, struct.pack("<i", 1))
                c.send(nid, 2)
        elif got == "wl_seat":
            c.send(nid, 0, struct.pack("<I", 0))
            if ver >= 2:
                c.send(nid, 1, s_arg("seat0"))
        elif got == "xdg_wm_base":
            pass
        return
    if iface == "wl_surface":
        if op == 1:
            c.pending[oid] = u(0)
        elif op == 6:  # commit
            buf = c.pending.pop(oid, None)
            if buf:
                if c.outputs and oid not in c.configured:
                    c.configured.add(oid)
                    c.send(oid, 0, struct.pack("<I", c.outputs[0]))  # (enter the output)
                c.send(buf, 0)  # (wl_buffer.release: handed back at once)
            for xs, (surf, top) in list(XDG.get(c, {}).items()):
                if surf == oid and xs not in c.configured:
                    c.configured.add(xs)
                    if top:
                        c.send(top, 0, struct.pack("<ii", 0, 0) + struct.pack("<I", 0))  # (xdg_toplevel.configure: its own size, no states)
                    c.send(xs, 0, struct.pack("<I", serial()))  # (xdg_surface.configure)
    elif iface == "xdg_wm_base" and op == 2:
        pass
    if DESTROY.get(iface) == op:
        c.gone(oid)


XDG = {}  # (client -> xdg_surface id -> (its wl_surface, its toplevel))


def track(c, oid, op, a):
    iface = c.objs.get(oid)
    u = lambda i: struct.unpack_from("<I", a, i)[0]
    if iface == "xdg_wm_base" and op == 2:
        XDG.setdefault(c, {})[u(0)] = (u(4), 0)
    elif iface == "xdg_surface" and op == 1:
        surf, _ = XDG.setdefault(c, {}).get(oid, (0, 0))
        XDG[c][oid] = (surf, u(0))
    elif iface == "xdg_surface" and op == 2:
        XDG.setdefault(c, {})[u(0)] = (0, 0)
        c.send(u(0), 0, struct.pack("<iiii", 0, 0, 1, 1))  # (xdg_popup.configure)
        c.send(oid, 0, struct.pack("<I", serial()))


def main():
    path = sys.argv[1]
    os.makedirs(os.path.dirname(path), mode=0o700, exist_ok=True)
    try:
        os.unlink(path)
    except FileNotFoundError:
        pass
    ls = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    ls.bind(path)
    ls.listen(64)
    ls.setblocking(False)
    sel = selectors.DefaultSelector()
    sel.register(ls, selectors.EVENT_READ, None)
    clients, last, tick = {}, time.time(), time.time()
    while True:
        for key, _ in sel.select(0.004):
            if key.data is None:
                s, _ = ls.accept()
                s.setblocking(False)
                clients[s] = Client(s)
                sel.register(s, selectors.EVENT_READ, clients[s])
                continue
            c = key.data
            try:
                data, anc, _, _ = c.sock.recvmsg(65536, socket.CMSG_SPACE(28 * 4))
            except BlockingIOError:
                continue
            except OSError:
                data = b""
            for level, kind, raw in anc:
                if level == socket.SOL_SOCKET and kind == socket.SCM_RIGHTS:
                    c.fds += list(struct.unpack("<%di" % (len(raw) // 4), raw[: len(raw) // 4 * 4]))
            if not data:
                sel.unregister(c.sock)
                c.sock.close()
                for fd in c.fds:
                    os.close(fd)
                clients.pop(c.sock, None)
                XDG.pop(c, None)
                last = time.time()
                continue
            c.buf += data
            while len(c.buf) >= 8:
                oid, word = struct.unpack_from("<II", c.buf)
                size, op = word >> 16, word & 0xffff
                if size < 8 or len(c.buf) < size:
                    break
                a = c.buf[8:size]
                c.buf = c.buf[size:]
                try:
                    track(c, oid, op, a)
                    request(c, oid, op, a)
                except Exception as e:
                    print("nullwl: %r on %s.%d" % (e, c.objs.get(oid), op), file=sys.stderr)
            c.flush()
        now = time.time()
        if now - tick >= 1 / 60:
            tick = now
            ms = int(now * 1000) & 0xffffffff
            for c in clients.values():
                for cb in c.frames:
                    c.send(cb, 0, struct.pack("<I", ms))
                    c.gone(cb)
                c.frames = []
                c.flush()
        if clients:
            last = now
        elif now - last > 600:
            os.unlink(path)
            return


if __name__ == "__main__":
    main()
