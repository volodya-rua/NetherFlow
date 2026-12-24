# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The public relays in the tests' stand-in for the internet (standin.py loads this file): what Listen together and
# playlists edited together fall back on while NetherFlow's own relay can't be reached — the page's three, at their
# addresses: broker.emqx.io:8084 refusing; broker.hivemq.com:8884 and test.mosquitto.org:8081 each a little MQTT broker
# of its own over a WebSocket (any topic: its subscribers, its latest kept copy) — and NetherFlow's own made to refuse.
# Only while smoke-left-l.sh's runs ask for it (GET left-l.standin/<mode>): up (the public relays on, NetherFlow's as
# ever), down (… and NetherFlow's refusing every connection), off (the default: nothing claimed here, so every other
# part's runs find the public relays refusing, as standin.py answers what it hasn't). In memory only; never the real ones.
import base64, hashlib, struct, threading, time
import standin_collab as collab
import standin_people as people

MODE = ["off"]
BROKERS = {"broker.hivemq.com:8884", "test.mosquitto.org:8081"}
REFUSING = "broker.emqx.io:8084"
ROOMS = {}  # (a relay, a topic): the connections subscribed to it
KEPT = {}  # (a relay, a topic): its kept copy
LOCK = threading.Lock()


# NetherFlow's relay down, while asked: refused (its playlists' topics are standin_collab.py's, which comes before this
# file — so it's asked through there, for every topic)
def _refused(h, host, path, q):
    if MODE[0] == "down" and host == people.RELAY and path == "/mqtt" and h.command == "GET":
        people.note("RELAY refused %s %s" % (host, q.get("t", "")))
        return people.said(h, 503, "Down")
    return None


_collab_route = collab.route
collab.route = lambda h, me, host, path, q, sent, body: _refused(h, host, path, q) or _collab_route(h, me, host, path, q, sent, body)


# a public relay's broker: connect, subscribe (one topic: SUBACK, then its kept copy), publish (to everyone on its topic,
# the sender too; retain: kept, an empty one taking it away), ping; noted in the stand-in's log as it goes
def _broker(h, me, host):
    if (h.headers.get("Upgrade") or "").lower() != "websocket":
        return people.said(h, 404, "Not found")
    accept = base64.b64encode(hashlib.sha1(((h.headers.get("Sec-WebSocket-Key") or "") + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
    h.send_response(101)
    for k, v in (("Upgrade", "websocket"), ("Connection", "Upgrade"), ("Sec-WebSocket-Accept", accept), ("Sec-WebSocket-Protocol", "mqtt")):
        h.send_header(k, v)
    h.end_headers()
    h.wfile.flush()
    h.close_connection = True
    c = {"w": h.wfile, "lock": threading.Lock(), "on": False, "at": None}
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
                people._send(c, data, 10)
            if op != 2:
                continue
            p = 0
            while p < len(data):  # (a frame may hold several packets)
                n, mul, i = 0, 1, p + 1
                while True:
                    x = data[i]
                    i += 1
                    n, mul = n + (x & 127) * mul, mul * 128
                    if not x & 128:
                        break
                head, body, p = data[p], data[i:i + n], i + n
                kind = head >> 4
                if kind == 1:  # CONNECT → CONNACK
                    c["on"] = True
                    people._send(c, b"\x20\x02\x00\x00")
                elif not c["on"]:
                    raise ConnectionError
                elif kind == 8:  # SUBSCRIBE → SUBACK, then the kept copy
                    tl = body[2] << 8 | body[3]
                    t = body[4:4 + tl]
                    c["at"] = (host, t.decode())
                    with LOCK:
                        ROOMS.setdefault(c["at"], []).append(c)
                        kept = KEPT.get(c["at"])
                    people.note("RELAY %s %s subscribed" % c["at"])
                    people._send(c, bytes([0x90, 3, body[0], body[1], 0]))
                    if kept:
                        people._send(c, people._packet(0x31, bytes([tl >> 8, tl & 255]) + t + kept))
                elif kind == 3:  # PUBLISH (QoS 0)
                    tl = body[0] << 8 | body[1]
                    t, payload = body[2:2 + tl], body[2 + tl:]
                    at = (host, t.decode())
                    people.note("RELAY %s %s publish %d%s%s" % (host, at[1], len(payload), " kept" if head & 1 else "", " in clear!" if b'"trackId"' in payload or b'"v":1' in payload or b'"k":' in payload else ""))
                    with LOCK:
                        if head & 1:
                            if payload:
                                KEPT[at] = payload
                            else:
                                KEPT.pop(at, None)
                        subs = list(ROOMS.get(at, []))
                    for o in subs:
                        try:
                            people._send(o, people._packet(0x30, bytes([tl >> 8, tl & 255]) + t + payload))
                        except OSError:
                            pass
                elif kind == 12:  # PINGREQ → PINGRESP
                    people._send(c, b"\xd0\x00")
                else:  # DISCONNECT
                    raise ConnectionError
    except (ConnectionError, OSError, IndexError):
        pass
    finally:
        with LOCK:
            if c["at"] and c in ROOMS.get(c["at"], []):
                ROOMS[c["at"]].remove(c)
    return True


def route(h, me, host, path, q, sent, body):
    if host == "left-l.standin":  # (smoke-left-l.sh: the mode its next runs want)
        MODE[0] = path.strip("/")
        return people.said(h, 200, MODE[0])
    if MODE[0] == "off" or path != "/mqtt" or h.command != "GET":
        return None
    if host == REFUSING:
        people.note("RELAY refused %s" % host)
        return people.said(h, 503, "Down")
    if host in BROKERS:
        return _broker(h, me, host)
    return None
