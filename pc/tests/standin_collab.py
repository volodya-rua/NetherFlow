# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Playlists edited together's topics in the tests' stand-in for the internet (standin.py loads this file): NetherFlow's
# own relay as relay/worker.js answers /mqtt?t=nf1/l<32 hex> — a WebSocket with the little of MQTT the worker speaks, and
# what only these topics have: the latest copy kept (PUBLISH with retain; an empty one: none kept), sent to whoever
# subscribes next right after its SUBACK; 50 at once; a message up to 256 KB; a burst of 10, then one every 2 s each
# (over it: dropped, as the worker drops it). In memory only. Claimed before standin_people.py, whose rooms are the rest.
import re, threading, time
import standin_people as people

TOPIC = re.compile(r"nf1/l[0-9a-f]{32}")
KEPT = {}  # a topic: its latest copy
ROOMS = {}  # a topic: the connections on it
LOCK = threading.Lock()


def _room(h, me, topic):
    import base64, hashlib, struct
    if (h.headers.get("Upgrade") or "").lower() != "websocket":
        return people.said(h, 404, "Not found")
    c = {"w": h.wfile, "lock": threading.Lock(), "sub": False, "on": False, "tokens": 10.0, "at": time.time()}
    with LOCK:
        room = ROOMS.setdefault(topic, [])
        if len(room) >= 50:
            return people.said(h, 429, "Full")
        room.append(c)
    accept = base64.b64encode(hashlib.sha1(((h.headers.get("Sec-WebSocket-Key") or "") + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
    h.send_response(101)
    for k, v in (("Upgrade", "websocket"), ("Connection", "Upgrade"), ("Sec-WebSocket-Accept", accept), ("Sec-WebSocket-Protocol", "mqtt")):
        h.send_header(k, v)
    h.end_headers()
    h.wfile.flush()
    h.close_connection = True
    rf = h.rfile
    t = topic.encode()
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
                if kind == 1:  # CONNECT → CONNACK
                    c["on"] = True
                    people._send(c, b"\x20\x02\x00\x00")
                elif not c["on"]:
                    raise ConnectionError  # (connect first)
                elif kind == 8:  # SUBSCRIBE (this topic only) → SUBACK, then the kept copy
                    tl = body[2] << 8 | body[3]
                    if body[4:4 + tl] != t:
                        raise ConnectionError
                    c["sub"] = True
                    people._send(c, bytes([0x90, 3, body[0], body[1], 0]))
                    with LOCK:
                        kept = KEPT.get(topic)
                    if kept:
                        people._send(c, people._packet(0x31, bytes([len(t) >> 8, len(t) & 255]) + t + kept))
                elif kind == 3:  # PUBLISH (QoS 0, this topic) → everyone subscribed, its sender too; retain: kept
                    tl = body[0] << 8 | body[1]
                    payload = body[2 + tl:]
                    if head & 6 or body[2:2 + tl] != t or len(payload) > 262144:
                        raise ConnectionError
                    now = time.time()
                    c["tokens"], c["at"] = min(10.0, c["tokens"] + (now - c["at"]) * 0.5), now
                    if c["tokens"] < 1:
                        people.note("MQTT %s publish %d dropped" % (topic, len(payload)))
                        continue
                    c["tokens"] -= 1
                    people.note("MQTT %s publish %d%s%s" % (topic, len(payload), " kept" if head & 1 else "", " in clear!" if b'"trackId"' in payload or b'"v":1' in payload else ""))
                    with LOCK:
                        subs = [o for o in room if o["sub"]]
                        if head & 1:
                            if payload:
                                KEPT[topic] = payload
                            else:
                                KEPT.pop(topic, None)
                    for o in subs:
                        try:
                            people._send(o, people._packet(0x30, bytes([len(t) >> 8, len(t) & 255]) + t + payload))
                        except OSError:
                            pass
                elif kind == 12:  # PINGREQ → PINGRESP
                    people._send(c, b"\xd0\x00")
                else:  # DISCONNECT, or what the worker doesn't take
                    raise ConnectionError
    except (ConnectionError, OSError, IndexError):
        pass
    finally:
        with LOCK:
            room.remove(c)
    return True


def route(h, me, host, path, q, sent, body):
    if host != people.RELAY or path != "/mqtt" or h.command != "GET" or not TOPIC.fullmatch(q.get("t", "")):
        return None
    return _room(h, me, q["t"])
