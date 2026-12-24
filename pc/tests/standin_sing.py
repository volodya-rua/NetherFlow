# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Sing's own host for the tests' stand-in (standin.py reads it in): NetherFlow's GitHub release where AI karaoke's pack —
# Spleeter's two nets — comes from, a part at a time as the app asks. Each is the copy already on this computer
# (NETHERFLOW_AI_FILES, else the current app's own folder of them: nothing is ever downloaded for a test), or else
# noughts of its size; "fakesing" (--net <stand-in>/fakesing) always serves noughts: a pack that isn't what it should
# be, which the app must refuse.
import os

BASE = "/volodya-rua/NetherFlow/releases/download/ai-karaoke-1/"
SIZES = {"spleeter-vocals.int8.onnx": 26238864, "spleeter-accompaniment.int8.onnx": 26238869}
HERE = os.environ.get("NETHERFLOW_AI_FILES") or os.path.join(os.path.expanduser("~"), "netherflow-test-files", "ai")
KEPT = {}


def data(name, fake):
    if fake:
        return bytes(SIZES[name])
    if name not in KEPT:
        f = os.path.join(HERE, name)
        KEPT[name] = open(f, "rb").read() if os.path.isfile(f) and os.path.getsize(f) == SIZES[name] else bytes(SIZES[name])
    return KEPT[name]


def route(h, me, host, path, q, sent, body):
    fake = host == "fakesing"
    if fake:
        host, _, rest = path.lstrip("/").partition("/")
        path = "/" + rest
    if host != "github.com" or not path.startswith(BASE):
        return None
    name = path[len(BASE):]
    if name not in SIZES:
        h.answer(404, "Not Found", "text/plain")
        return True
    b = data(name, fake)
    rng = h.headers.get("Range", "")
    if rng.startswith("bytes="):
        a, _, e = rng[6:].partition("-")
        a = int(a or 0)
        e = min(int(e), len(b) - 1) if e else len(b) - 1
        if a >= len(b):
            h.answer(416, b"", "application/octet-stream", [("Content-Range", "bytes */%d" % len(b))])
        else:
            h.answer(206, b[a:e + 1], "application/octet-stream", [("Content-Range", "bytes %d-%d/%d" % (a, e, len(b))), ("Accept-Ranges", "bytes")])
        return True
    h.answer(200, b, "application/octet-stream", [("Accept-Ranges", "bytes")])
    return True
