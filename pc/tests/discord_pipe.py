# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# A stand-in for the Discord app's own local pipe, for the tests (smoke-people.sh) — never the real one: a pipe of its
# own name, given to the app as NETHERFLOW_DISCORD_PIPE (people/discord.rs then tries no other).
#   discord_pipe.py <its name, written here> <log>
# It takes the app's frames as Discord takes them (an 8-byte head — op, length — then the JSON): the handshake answered
# with READY, then a ping; each SET_ACTIVITY checked as Discord checks it and answered (its ERROR where Discord would
# refuse it). Each frame and its answer, a line in the log ("ready" once the pipe is up).
import json, os, socket, struct, sys

try:
    import _winapi
except ImportError:  # (Linux: Discord's socket there, a Unix one, in a folder of the test's own)
    _winapi = None

if _winapi:
    name = r"\\.\pipe\netherflow-test-discord-%d" % os.getpid()
else:
    name = os.path.join(os.path.dirname(os.path.abspath(sys.argv[2])), "discord-ipc-test-%d" % os.getpid())
open(sys.argv[1], "w").write(name)
LOG = sys.argv[2]


def log(line):
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(line + "\n")


def read(h, n):
    out = b""
    while len(out) < n:
        data = _winapi.ReadFile(h, n - len(out))[0] if _winapi else h.recv(n - len(out))
        if not data:
            raise BrokenPipeError
        out += data
    return out


def send(h, op, v):
    j = json.dumps(v).encode()
    (_winapi.WriteFile if _winapi else socket.socket.sendall)(h, struct.pack("<ii", op, len(j)) + j)


def text(v, lo, hi):
    return isinstance(v, str) and lo <= len(v) <= hi


# what Discord refuses in an activity (its own words for it, shortened); "" if it takes it
def wrong(a):
    known = {"type", "status_display_type", "name", "details", "details_url", "state", "state_url", "timestamps", "assets", "party", "secrets", "buttons", "instance"}
    if set(a) - known:
        return "unknown fields %s" % sorted(set(a) - known)
    if a.get("type", 0) not in (0, 2, 3, 5):
        return "type"
    if a.get("status_display_type", 0) not in (0, 1, 2):
        return "status_display_type"
    for k in ("details", "state"):
        if k in a and not text(a[k], 2, 128):
            return "%s length must be 2 to 128" % k
    for k, v in a.get("timestamps", {}).items():
        if k not in ("start", "end") or not isinstance(v, int) or isinstance(v, bool) or v < 0:
            return "timestamps.%s must be a whole number" % k
    for k, v in a.get("assets", {}).items():
        if k in ("large_image", "small_image") and not text(v, 1, 300):
            return "assets.%s" % k
        if k in ("large_text", "small_text") and not text(v, 2, 128):
            return "assets.%s length must be 2 to 128" % k
    b = a.get("buttons", [])
    if not isinstance(b, list) or len(b) > 2:
        return "buttons"
    for x in b:
        if set(x) != {"label", "url"} or not text(x["label"], 1, 32) or not text(x["url"], 1, 512) or not x["url"].startswith(("https://", "http://")):
            return "buttons: label 1 to 32, url 1 to 512"
    return ""


if not _winapi:
    srv = socket.socket(socket.AF_UNIX)
    srv.bind(name)
    srv.listen(1)
while True:
    if _winapi:
        h = _winapi.CreateNamedPipe(name, _winapi.PIPE_ACCESS_DUPLEX, 0, 1, 65536, 65536, 0, _winapi.NULL)
        log("ready")
        _winapi.ConnectNamedPipe(h, False)
    else:
        log("ready")
        h = srv.accept()[0]
    try:
        op, n = struct.unpack("<ii", read(h, 8))
        hello = json.loads(read(h, n))
        if op != 0 or hello.get("v") != 1 or not str(hello.get("client_id", "")).isdigit():
            log("hello refused %d %s" % (op, json.dumps(hello)))
            send(h, 2, {"code": 4000, "message": "Invalid handshake"})
            raise BrokenPipeError
        log("hello ok %s" % hello["client_id"])
        send(h, 1, {"cmd": "DISPATCH", "data": {"v": 1, "config": {"cdn_host": "cdn.example", "api_endpoint": "//api.example", "environment": "production"}, "user": {"id": "1", "username": "tester"}}, "evt": "READY", "nonce": None})
        send(h, 3, {"ping": 1})
        while True:
            op, n = struct.unpack("<ii", read(h, 8))
            m = json.loads(read(h, n))
            if op == 4:
                log("pong %s" % json.dumps(m))
            elif op == 1 and m.get("cmd") == "SET_ACTIVITY":
                args = m.get("args", {})
                a = args.get("activity")
                why = "args.pid" if not isinstance(args.get("pid"), int) else "nonce" if not isinstance(m.get("nonce"), str) else wrong(a) if a is not None else ""
                if why:
                    log("activity error %s" % why)
                    send(h, 1, {"cmd": "SET_ACTIVITY", "data": {"code": 4000, "message": why}, "evt": "ERROR", "nonce": m.get("nonce")})
                else:
                    log("activity ok %s | %s | %s" % (a["details"], a["state"], json.dumps(a, ensure_ascii=False)) if a else "cleared ok")
                    send(h, 1, {"cmd": "SET_ACTIVITY", "data": a, "evt": None, "nonce": m["nonce"]})
            else:
                log("unknown %d %s" % (op, json.dumps(m)))
    except (BrokenPipeError, OSError):
        log("gone")
    finally:
        _winapi.CloseHandle(h) if _winapi else h.close()
