# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The "with your people" part's hosts in the tests' stand-in for the internet (standin.py loads this file): NetherFlow's
# own relay as relay/worker.js answers — a shared playlist's short link, /s/<12 letters and digits>: put once (201; 409
# when taken), given back (200; 404), deleted by its maker's token (204; 403 not theirs; 404); Listen together's rooms,
# /mqtt?t=<topic>: a WebSocket with the little of MQTT the worker speaks — and Apple's lookup of songs by their ids,
# several at once (id=1001,1013), as a shared link's songs are asked for.
import base64, hashlib, http.server, json, re, struct, sys, threading, time, urllib.parse

me = sys.modules["__main__"]
RELAY = "netherflow-relay.netherflow.workers.dev"
SHARES = {}  # a short link's id: its copy, its delete token's SHA-256
TOPIC = re.compile(r"nf2/[0-9a-f]{32}|nf1/l[0-9a-f]{32}")
ROOMS = {}  # a topic: the connections on it, each {"w": its writer, "lock", "sub": subscribed}
ROOMS_LOCK = threading.Lock()


# (standin.py's own lookup knows an album's songs and an artist's albums: a list of songs' ids is answered here)
_itunes = me.itunes


def itunes(path, q):
    ids, songs = q.get("id", "").split(","), {s[0]: s for s in me.SONGS}
    if path == "/lookup" and q.get("entity", "song") == "song" and all(i.isdigit() and int(i) in songs for i in ids):
        out = [me.song(songs[int(i)]) for i in ids]
        return {"resultCount": len(out), "results": out}
    return _itunes(path, q)


me.itunes = itunes


# (standin.py answers GET and POST: a PUT's and a DELETE's bytes are read and handed, as they came, to every part's
# route — this one's among them)
def _other(h):
    body = h.rfile.read(int(h.headers.get("Content-Length") or 0))
    u = urllib.parse.urlsplit(h.path)
    host, _, rest = u.path.lstrip("/").partition("/")
    me.LAST[0] = time.time()
    if me.LOG[0]:
        with me.LOCK, open(me.LOG[0], "a", encoding="utf-8") as f:
            f.write("%s %s/%s  \n" % (h.command, host, rest))
    for extra in me.EXTRA:
        if extra.route(h, me, host, "/" + rest, dict(urllib.parse.parse_qsl(u.query)), {}, body):
            return
    h.answer(404, json.dumps({"error": "the stand-in has no " + host + "/" + rest}))


http.server.BaseHTTPRequestHandler.do_PUT = _other
http.server.BaseHTTPRequestHandler.do_DELETE = _other


def said(h, code, words=""):
    h.answer(code, words, "text/plain;charset=UTF-8")
    return True


def note(line):
    if me.LOG[0]:
        with me.LOCK, open(me.LOG[0], "a", encoding="utf-8") as f:
            f.write(line + "\n")


# a frame to a client (the server's: not masked)
def _send(c, data, op=2):
    n = len(data)
    head = bytes([0x80 | op]) + (bytes([n]) if n < 126 else b"\x7e" + struct.pack(">H", n) if n < 65536 else b"\x7f" + struct.pack(">Q", n))
    with c["lock"]:
        c["w"].write(head + data)
        c["w"].flush()


def _packet(head, body):
    n, out = len(body), bytearray([head])
    while True:
        n, x = divmod(n, 128)
        out.append(x | 128 if n else x)
        if not n:
            return bytes(out) + body


# Listen together's room (the worker's Topic): CONNECT → CONNACK; SUBSCRIBE (this topic only) → SUBACK; PUBLISH (QoS 0,
# this topic) → to everyone subscribed, its sender too; PINGREQ → PINGRESP; DISCONNECT or a close: gone. 32 at once.
# Each PUBLISH noted in the log — "in clear!" if it carries a message the relay could read.
def _room(h, topic):
    if not TOPIC.fullmatch(topic) or (h.headers.get("Upgrade") or "").lower() != "websocket":
        return said(h, 404, "Not found")
    c = {"w": h.wfile, "lock": threading.Lock(), "sub": False}
    with ROOMS_LOCK:
        room = ROOMS.setdefault(topic, [])
        if len(room) >= 32:
            return said(h, 429, "Full")
        room.append(c)
    accept = base64.b64encode(hashlib.sha1(((h.headers.get("Sec-WebSocket-Key") or "") + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
    h.send_response(101)
    for k, v in (("Upgrade", "websocket"), ("Connection", "Upgrade"), ("Sec-WebSocket-Accept", accept), ("Sec-WebSocket-Protocol", "mqtt")):
        h.send_header(k, v)
    h.end_headers()
    h.wfile.flush()
    h.close_connection = True
    rf = h.rfile
    try:
        while True:
            b = rf.read(2)
            if len(b) < 2:
                break
            op, n = b[0] & 15, b[1] & 127
            if n == 126:
                n = struct.unpack(">H", rf.read(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", rf.read(8))[0]
            mask = rf.read(4) if b[1] & 128 else bytes(4)
            data = bytes(x ^ mask[i % 4] for i, x in enumerate(rf.read(n)))
            me.LAST[0] = time.time()
            if op == 8:
                break
            if op == 9:
                _send(c, data, 10)
            if op != 2:
                continue
            p = 0
            while p < len(data):  # (a frame may hold several packets: whole ones, as the worker wants them)
                n, mul, i = 0, 1, p + 1
                while True:
                    x = data[i]
                    i += 1
                    n, mul = n + (x & 127) * mul, mul * 128
                    if not x & 128:
                        break
                head, body, p = data[p], data[i:i + n], i + n
                kind = head >> 4
                if kind == 1:
                    _send(c, b"\x20\x02\x00\x00")
                elif kind == 8:
                    tl = body[2] << 8 | body[3]
                    if body[4:4 + tl].decode() != topic:
                        raise ConnectionError  # (not this topic: closed, as the worker's)
                    c["sub"] = True
                    _send(c, bytes([0x90, 3, body[0], body[1], 0]))
                elif kind == 3:
                    tl = body[0] << 8 | body[1]
                    if head & 6 or body[2:2 + tl].decode() != topic:
                        raise ConnectionError
                    note("MQTT %s publish %d%s" % (topic, len(body) - 2 - tl, " in clear!" if b'"k":' in body else ""))
                    with ROOMS_LOCK:
                        subs = [o for o in room if o["sub"]]
                    for o in subs:
                        try:
                            _send(o, _packet(0x30, body))
                        except OSError:
                            pass
                elif kind == 12:
                    _send(c, b"\xd0\x00")
                elif kind == 14:
                    raise ConnectionError
    except (ConnectionError, OSError, IndexError, UnicodeDecodeError):
        pass
    finally:
        with ROOMS_LOCK:
            room.remove(c)
    return True


def route(h, me, host, path, q, sent, body):
    if host != RELAY:
        return None
    if path == "/mqtt" and h.command == "GET":
        return _room(h, q.get("t", ""))
    m = re.fullmatch(r"/s/([A-Za-z0-9]{12})", path)
    if not m:
        return said(h, 404, "Not found")
    sid = m.group(1)
    if h.command == "PUT":
        if sid in SHARES:
            return said(h, 409, "Taken")
        if not body or len(body) > 256 * 1024:
            return said(h, 413, "Too big")
        SHARES[sid] = (body, (h.headers.get("X-Delete-Hash") or "").lower())
        return said(h, 201)
    if sid not in SHARES:
        return said(h, 404, "Not found")
    if h.command == "DELETE":
        token = h.headers.get("X-Delete-Token") or ""
        if not re.fullmatch(r"[\w-]{22,64}", token) or hashlib.sha256(token.encode()).hexdigest() != SHARES[sid][1]:
            return said(h, 403, "Not yours")
        del SHARES[sid]
        return said(h, 204)
    h.answer(200, SHARES[sid][0], "application/octet-stream")
    return True
