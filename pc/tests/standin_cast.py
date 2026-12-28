# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
"""Pretend TVs and speakers on this computer, for cast.rs's tests (tests/smoke-cast.sh), on 127.0.0.1 alone, each
asked of it alone (the app's --cast-at <its address>). They fetch nothing they're given (a song's address is only
written down); a song "plays" by the clock and stops at its end. Every command is a line in the log.

    python tests/standin_cast.py <port file> <log> [dlna|cast|firetv]      (the port file: where it's asked)

  dlna    a DLNA renderer, as a smart TV or a network speaker is one: found by SSDP, its description, then SOAP —
          AVTransport (a song's address, Play, Pause, Seek, Stop, where it is) and RenderingControl (its volume)
  cast    a Google Cast speaker: found by mDNS, then CASTV2 over TLS (a certificate of its own, made by openssl beside
          the port file) — the Default Media Receiver launched, LOAD, PLAY, PAUSE, SEEK, SET_VOLUME, STOP, its status
  firetv  a Fire TV without NetherFlow open on it: found by DIAL; NetherFlow opened on it by DIAL's launch, and from
          then on it's a TV running NetherFlow (found by mDNS's _netherflow, played on as the DLNA renderer is)

(tests/standin.py takes each standin_*.py beside it as a part's hosts on the pretend internet: this one has none.)"""
import html, http.server, json, os, re, socket, ssl, struct, subprocess, sys, threading, time

AV = "urn:schemas-upnp-org:service:AVTransport:1"
RC = "urn:schemas-upnp-org:service:RenderingControl:1"
CM = "urn:schemas-upnp-org:service:ConnectionManager:1"
RENDERER = "urn:schemas-upnp-org:device:MediaRenderer:1"
DIAL = "urn:dial-multiscreen-org:service:dial:1"
UUID = "uuid:5f9ec1b3-ed59-49e4-9d1c-standin00001"
ORIGIN = "package:io.github.volodya_rua.netherflow"  # (who may open NetherFlow on a Fire TV: whisperplay.xml's)


def route(*a):  # (none of the pretend internet's hosts are this one's)
    return None


def hms(t):
    t = int(max(t, 0))
    return "%d:%02d:%02d" % (t // 3600, t // 60 % 60, t % 60)


def secs(s):
    n = 0.0
    for x in s.split(":"):
        n = n * 60 + float(x or 0)
    return n


def refused():  # (the songs it won't take, by their names: in the file tv-refuse beside its port file)
    try:
        return open(os.path.join(os.path.dirname(sys.argv[1]), "tv-refuse"), encoding="utf-8").read().splitlines()
    except OSError:
        return []


class TV:
    def __init__(s, say):
        s.say, s.lock = say, threading.Lock()
        s.state, s.uri, s.title, s.dur, s.pos, s.since, s.vol = "NO_MEDIA_PRESENT", "", "", 0.0, 0.0, time.time(), 30

    def at(s):  # where the song is; at its end, stopped there (as a TV's player stops)
        if s.state != "PLAYING":
            return s.pos
        p = s.pos + time.time() - s.since
        if s.dur and p >= s.dur:
            s.state, s.pos = "STOPPED", 0.0
            s.say("ended %s" % s.title)
            return 0.0
        return p

    def act(s, action, a, sender):
        """A command → its answer's arguments, or None (no such command)."""
        with s.lock:
            p = s.at()
            if action == "SetAVTransportURI":
                meta = html.unescape(a.get("CurrentURIMetaData", ""))
                title = re.search(r"<dc:title>(.*?)</dc:title>", meta, re.S)
                artist = re.search(r"<upnp:artist>(.*?)</upnp:artist>", meta, re.S)
                mime = re.search(r'protocolInfo="http-get:\*:([^:"]*)', meta)
                dur = re.search(r'duration="([0-9:.]+)"', meta)
                art = re.search(r"<upnp:albumArtURI>(.*?)</upnp:albumArtURI>", meta, re.S)
                if title and html.unescape(title.group(1)) in refused():
                    return None
                s.uri, s.title = a.get("CurrentURI", ""), html.unescape(title.group(1)) if title else "?"
                s.dur, s.state, s.pos = secs(dur.group(1)) if dur else 0.0, "STOPPED", 0.0
                s.say("SetAVTransportURI %s | %s | %s | %s | %.0f s | cover %s | from %s" % (s.title, html.unescape(artist.group(1)) if artist else "?", mime.group(1) if mime else "?", s.uri, s.dur, "yes" if art else "no", sender))
                return {}
            if action == "Play":
                if s.uri and s.state != "PLAYING":
                    s.state, s.since = "PLAYING", time.time()
                s.say("Play")
                return {}
            if action == "Pause":
                if s.state == "PLAYING":
                    s.state, s.pos = "PAUSED_PLAYBACK", p
                s.say("Pause at %.1f" % p)
                return {}
            if action == "Seek":
                s.pos, s.since = min(secs(a.get("Target", "0")), max(s.dur - 0.5, 0)), time.time()
                s.say("Seek %s" % a.get("Target", ""))
                return {}
            if action == "Stop":
                s.state, s.pos = "STOPPED", 0.0
                s.say("Stop")
                return {}
            if action == "SetVolume":
                s.vol = int(a.get("DesiredVolume", "0"))
                s.say("SetVolume %d" % s.vol)
                return {}
            if action == "GetVolume":
                return {"CurrentVolume": str(s.vol)}
            if action == "GetTransportInfo":
                return {"CurrentTransportState": s.state, "CurrentTransportStatus": "OK", "CurrentSpeed": "1"}
            if action == "GetPositionInfo":
                return {"Track": "1" if s.uri else "0", "TrackDuration": hms(s.dur), "TrackMetaData": "NOT_IMPLEMENTED", "TrackURI": s.uri, "RelTime": hms(p), "AbsTime": hms(p), "RelCount": "2147483647", "AbsCount": "2147483647"}
            if action == "GetMediaInfo":
                return {"NrTracks": "1" if s.uri else "0", "MediaDuration": hms(s.dur), "CurrentURI": s.uri, "CurrentURIMetaData": "", "NextURI": "", "NextURIMetaData": "", "PlayMedium": "NETWORK", "RecordMedium": "NOT_IMPLEMENTED", "WriteStatus": "NOT_IMPLEMENTED"}
            if action == "GetProtocolInfo":
                return {"Source": "", "Sink": "http-get:*:audio/mpeg:*,http-get:*:audio/mp4:*,http-get:*:audio/webm:*,http-get:*:audio/ogg:*,http-get:*:audio/flac:*"}
            return None


DESC = """<?xml version="1.0" encoding="utf-8"?>
<root xmlns="urn:schemas-upnp-org:device-1-0" xmlns:dlna="urn:schemas-dlna-org:device-1-0">
  <specVersion><major>1</major><minor>0</minor></specVersion>
  <device>
    <deviceType>%(renderer)s</deviceType>
    <friendlyName>%(name)s</friendlyName>
    <manufacturer>%(maker)s</manufacturer>
    <manufacturerURL>http://127.0.0.1/</manufacturerURL>
    <modelDescription>A pretend TV for the tests</modelDescription>
    <modelName>%(model)s</modelName>
    <modelNumber>1</modelNumber>
    <UDN>%(uuid)s</UDN>
    <dlna:X_DLNADOC>DMR-1.50</dlna:X_DLNADOC>
    <serviceList>
      <service>
        <serviceType>%(rc)s</serviceType>
        <serviceId>urn:upnp-org:serviceId:RenderingControl</serviceId>
        <SCPDURL>/rc.xml</SCPDURL>
        <controlURL>ctl/rc</controlURL>
        <eventSubURL>/evt/rc</eventSubURL>
      </service>
      <service>
        <serviceType>%(cm)s</serviceType>
        <serviceId>urn:upnp-org:serviceId:ConnectionManager</serviceId>
        <SCPDURL>/cm.xml</SCPDURL>
        <controlURL>/ctl/cm</controlURL>
        <eventSubURL>/evt/cm</eventSubURL>
      </service>
      <service>
        <serviceType>%(av)s</serviceType>
        <serviceId>urn:upnp-org:serviceId:AVTransport</serviceId>
        <SCPDURL>/av.xml</SCPDURL>
        <controlURL>/ctl/av</controlURL>
        <eventSubURL>/evt/av</eventSubURL>
      </service>
    </serviceList>
  </device>
</root>
"""

DIAL_DESC = """<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0">
  <specVersion><major>1</major><minor>0</minor></specVersion>
  <device>
    <deviceType>urn:dial-multiscreen-org:device:dial:1</deviceType>
    <friendlyName>Fire TV Stick</friendlyName>
    <manufacturer>Amazon</manufacturer>
    <modelName>AFTMM</modelName>
    <UDN>uuid:5f9ec1b3-ed59-49e4-9d1c-standin00002</UDN>
    <serviceList><service><serviceType>urn:dial-multiscreen-org:service:dial:1</serviceType><serviceId>urn:dial-multiscreen-org:serviceId:dial</serviceId><SCPDURL>/upnp/dev/dial/scpd</SCPDURL><controlURL>/upnp/dev/dial/control</controlURL><eventSubURL>/upnp/dev/dial/event</eventSubURL></service></serviceList>
  </device>
</root>
"""


def mdns_answer(svc, inst, port, name, model):  # its PTR, SRV (the port), TXT (its name, model, id) and A
    label = lambda s: b"".join(bytes([len(p)]) + p.encode() for p in s.split(".")) + b"\0"
    rr = lambda n, ty, data, cls=0x8001: label(n) + struct.pack(">HHIH", ty, cls, 120, len(data)) + data
    full, host = "%s.%s._tcp.local" % (inst, svc), "standin01.local"
    txt = b"".join(bytes([len(x)]) + x for x in [b"id=standin01", b"cd=0", ("md=" + model).encode(), ("fn=" + name).encode(), b"ve=05"])
    return struct.pack(">HHHHHH", 0, 0x8400, 0, 1, 0, 3) + rr("%s._tcp.local" % svc, 12, label(full), 1) + rr(full, 33, struct.pack(">HHH", 0, 0, port) + label(host)) + rr(full, 16, txt) + rr(host, 1, socket.inet_aton("127.0.0.1"))


# ---------- a Google Cast speaker: CASTV2 (length-prefixed protobuf messages carrying JSON) over TLS ----------

NS_CONN, NS_BEAT = "urn:x-cast:com.google.cast.tp.connection", "urn:x-cast:com.google.cast.tp.heartbeat"
NS_RECV, NS_MEDIA = "urn:x-cast:com.google.cast.receiver", "urn:x-cast:com.google.cast.media"
TRANSPORT = "web-5"


def varint(n):
    out = b""
    while n > 0x7F:
        out, n = out + bytes([n & 0x7F | 0x80]), n >> 7
    return out + bytes([n])


def frame(src, dst, ns, obj):  # a CastMessage: version 0, from, to, namespace, a string payload
    s = lambda no, v: bytes([no << 3 | 2]) + varint(len(v)) + v
    body = b"\x08\x00" + s(2, src.encode()) + s(3, dst.encode()) + s(4, ns.encode()) + b"\x28\x00" + s(6, json.dumps(obj).encode())
    return struct.pack(">I", len(body)) + body


def unframe(b):  # → (from, to, namespace, payload)
    i, got = 0, {}
    while i < len(b):
        no, wt = b[i] >> 3, b[i] & 7
        i += 1
        n = sh = 0
        while True:
            c = b[i]
            i, n, sh = i + 1, n | (c & 0x7F) << sh, sh + 7
            if not c & 0x80:
                break
        if wt == 2:
            got[no], i = b[i:i + n], i + n
    return tuple(got.get(k, b"").decode("utf-8", "replace") for k in (2, 3, 4, 6))


class Speaker:
    """The Default Media Receiver on a speaker: opened by LAUNCH, given a song by LOAD, played by the clock."""

    def __init__(s, say):
        s.say, s.lock = say, threading.Lock()
        s.app, s.vol, s.mid, s.media, s.state, s.pos, s.since, s.over = None, 0.3, 0, None, "IDLE", 0.0, time.time(), True

    def dur(s):
        return float((s.media or {}).get("duration") or 0)

    def at(s):
        p = s.pos + (time.time() - s.since if s.state == "PLAYING" else 0)
        return min(p, s.dur()) if s.dur() else p

    def ended(s):  # once, the moment its song plays out: what it says then, unasked
        if s.state == "PLAYING" and s.dur() and s.at() >= s.dur():
            s.state, s.pos, s.over = "IDLE", s.dur(), True
            s.say("ended %s" % s.media.get("metadata", {}).get("title", "?"))
            return [{"mediaSessionId": s.mid, "playerState": "IDLE", "idleReason": "FINISHED", "currentTime": s.pos, "media": s.media}]
        return None

    def media_status(s):  # (no song, or one played out: nothing, as a real one says)
        if s.over:
            return []
        return [{"mediaSessionId": s.mid, "playbackRate": 1, "playerState": s.state, "currentTime": s.at(), "supportedMediaCommands": 274447, "volume": {"level": s.vol, "muted": False}, "media": s.media}]

    def take(s, ns, j):
        """A message for it → [(from, namespace, answer)]."""
        ty, rid, out = j.get("type", ""), j.get("requestId", 0), []
        if ns == NS_RECV:
            if ty == "LAUNCH":
                s.app = {"appId": j.get("appId"), "displayName": "Default Media Receiver", "isIdleScreen": False, "sessionId": "standin-session-1", "statusText": "Ready To Cast", "transportId": TRANSPORT, "namespaces": [{"name": NS_MEDIA}]}
                s.say("LAUNCH %s" % j.get("appId"))
            elif ty == "SET_VOLUME":
                s.vol = float(j.get("volume", {}).get("level", s.vol))
                s.say("SET_VOLUME %.2f" % s.vol)
            elif ty == "STOP":
                s.app, s.state, s.over = None, "IDLE", True
                s.say("STOP")
            elif ty != "GET_STATUS":
                return [("receiver-0", NS_RECV, {"type": "INVALID_REQUEST", "requestId": rid, "reason": "INVALID_COMMAND"})]
            out.append(("receiver-0", NS_RECV, {"type": "RECEIVER_STATUS", "requestId": rid, "status": {"applications": [s.app] if s.app else [], "volume": {"controlType": "attenuation", "level": s.vol, "muted": False, "stepInterval": 0.05}}}))
            if ty == "STOP":
                out.append((TRANSPORT, NS_CONN, {"type": "CLOSE"}))
            return out
        if ns != NS_MEDIA or not s.app:
            return []
        if ty == "LOAD":
            m = j.get("media", {})
            meta = m.get("metadata", {})
            s.mid, s.media, s.over = s.mid + 1, m, False
            s.pos, s.since, s.state = float(j.get("currentTime") or 0), time.time(), "PLAYING" if j.get("autoplay", True) else "PAUSED"
            s.say("LOAD %s | %s | %s | %s | %.0f s | cover %s | at %.1f" % (meta.get("title", "?"), meta.get("artist", "?"), m.get("contentType", "?"), m.get("contentId", ""), s.dur(), "yes" if meta.get("images") else "no", s.pos))
        elif ty == "PLAY":
            if s.state != "PLAYING":
                s.state, s.since = "PLAYING", time.time()
            s.say("PLAY")
        elif ty == "PAUSE":
            s.pos, s.state = s.at(), "PAUSED"
            s.say("PAUSE at %.1f" % s.pos)
        elif ty == "SEEK":
            s.pos, s.since = float(j.get("currentTime", 0)), time.time()
            s.say("SEEK %.1f" % s.pos)
        elif ty != "GET_STATUS":
            return [(TRANSPORT, NS_MEDIA, {"type": "INVALID_REQUEST", "requestId": rid, "reason": "INVALID_COMMAND"})]
        return [(TRANSPORT, NS_MEDIA, {"type": "MEDIA_STATUS", "requestId": rid, "status": s.media_status()})]


def speaker_conn(sock, sp, say, last):  # one sender's connection: its messages answered, the song's end told unasked
    sock.settimeout(0.25)
    buf, sender = b"", "sender-0"
    while True:
        with sp.lock:
            done = sp.ended()
        try:
            if done:
                sock.sendall(frame(TRANSPORT, sender, NS_MEDIA, {"type": "MEDIA_STATUS", "requestId": 0, "status": done}))
            d = sock.recv(65536)
        except socket.timeout:
            continue
        except (OSError, ssl.SSLError):
            return
        if not d:
            return
        last[0], buf = time.time(), buf + d
        while len(buf) >= 4 and len(buf) >= 4 + struct.unpack(">I", buf[:4])[0]:
            n = struct.unpack(">I", buf[:4])[0]
            src, dst, ns, payload = unframe(buf[4:4 + n])
            buf, sender = buf[4 + n:], src
            try:
                j = json.loads(payload or "{}")
            except ValueError:
                continue
            if ns == NS_BEAT:
                if j.get("type") == "PING":
                    sock.sendall(frame(dst, src, NS_BEAT, {"type": "PONG"}))
                continue
            if ns == NS_CONN:
                if j.get("type") == "CONNECT":
                    say("CONNECT %s" % dst)
                continue
            with sp.lock:
                answers = sp.take(ns, j)
            for who, ans_ns, ans in answers:
                sock.sendall(frame(who, src, ans_ns, ans))


def speaker(port_file, say, last):  # its TLS port, with a certificate of its own made beside the port file
    here = os.path.dirname(os.path.abspath(port_file))
    cert, key = os.path.join(here, "speaker-cert.pem"), os.path.join(here, "speaker-key.pem")
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "1", "-subj", "/CN=standin-speaker"], check=True, capture_output=True)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(cert, key)
    srv = socket.socket()
    srv.bind(("127.0.0.1", 0))
    srv.listen(4)
    sp = Speaker(say)

    def accept():
        while True:
            c, _ = srv.accept()
            try:
                c = ctx.wrap_socket(c, server_side=True)
            except (OSError, ssl.SSLError) as e:
                say("refused a connection: %s" % e)
                continue
            threading.Thread(target=speaker_conn, args=(c, sp, say, last), daemon=True).start()

    threading.Thread(target=accept, daemon=True).start()
    return srv.getsockname()[1]


def main():
    port_file, log = sys.argv[1], sys.argv[2]
    kind = sys.argv[3] if len(sys.argv) > 3 else "dlna"
    name = {"dlna": "Living Room TV", "cast": "Den speaker", "firetv": "Fire TV Stick"}[kind]
    last, lock, woke = [time.time()], threading.Lock(), [False]

    def say(line):
        with lock, open(log, "a", encoding="utf-8") as f:
            f.write("%.1f %s\n" % (time.time() - t0, line))

    tv = TV(say)

    class H(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, *a):
            pass

        def answer(self, code, body, kind='text/xml; charset="utf-8"', more=()):
            body = body.encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Server", "Standin/1.0 UPnP/1.0 Renderer/1.0")
            for k, v in more:
                self.send_header(k, v)
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            last[0] = time.time()
            # (a Fire TV: its DIAL description, and where its apps are opened; a renderer only once NetherFlow is open)
            if kind == "firetv" and self.path == "/dd.xml":
                say("described (DIAL)")
                return self.answer(200, DIAL_DESC, more=[("Application-URL", "http://127.0.0.1:%d/apps/" % port)])
            if self.path == "/desc.xml" and (kind == "dlna" or woke[0]):
                say("described")
                maker, model = ("Amazon", "AFTMM") if kind == "firetv" else ("Standin", "Renderer 1")
                return self.answer(200, DESC % {"renderer": RENDERER, "name": html.escape(name), "maker": maker, "model": model, "uuid": UUID, "rc": RC, "cm": CM, "av": AV})
            self.answer(404, "")

        def do_POST(self):
            last[0] = time.time()
            body = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode("utf-8", "replace")
            if kind == "firetv" and self.path == "/apps/NetherFlow":
                ok = self.headers.get("Origin") == ORIGIN
                say("opened NetherFlow | origin %s" % self.headers.get("Origin") if ok else "refused to open NetherFlow | origin %s" % self.headers.get("Origin"))
                woke[0] = woke[0] or ok
                return self.answer(201 if ok else 403, "", "text/plain", [("Location", "http://127.0.0.1:%d/apps/NetherFlow/run" % port)] if ok else [])
            svc, _, action = self.headers.get("SOAPACTION", "").strip('"').partition("#")
            want = {"/ctl/av": AV, "/ctl/rc": RC, "/ctl/cm": CM}.get(self.path) if kind == "dlna" or woke[0] else None
            m = re.search(r"<u:%s\b[^>]*>(.*)</u:%s>" % (re.escape(action), re.escape(action)), body, re.S)
            got = tv.act(action, {k: html.unescape(v) for k, v in re.findall(r"<(\w+)>(.*?)</\1>", m.group(1), re.S)}, self.headers.get("X-NetherFlow-From", "-")) if m and svc == want else None
            if got is None:
                say("refused %s %s" % (self.path, action or "-"))
                fault = '<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns="urn:schemas-upnp-org:control-1-0"><errorCode>401</errorCode><errorDescription>Invalid Action</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>'
                return self.answer(500, fault)
            args = "".join("<%s>%s</%s>" % (k, html.escape(v, quote=False), k) for k, v in got.items())
            self.answer(200, '<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:%sResponse xmlns:u="%s">%s</u:%sResponse></s:Body></s:Envelope>' % (action, svc, args, action))

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
    srv.daemon_threads = True
    port = srv.server_address[1]
    tls_port = speaker(port_file, say, last) if kind == "cast" else 0
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp.bind(("127.0.0.1", 0))  # (a port of its own: Windows keeps some ranges from UDP that TCP may be given)

    def questions():  # SSDP's and mDNS's questions, asked of it alone: its own answered, straight back; all written down
        while True:
            try:
                d, who = udp.recvfrom(9000)
            except OSError:
                continue
            last[0] = time.time()
            if not d.startswith(b"M-SEARCH"):
                # (mDNS's question: its name, read from the first question)
                i, labels = 12, []
                while i < len(d) and d[i] and len(labels) < 8:
                    labels.append(d[i + 1:i + 1 + d[i]].decode("utf-8", "replace"))
                    i += 1 + d[i]
                q = ".".join(labels)
                say("asked mDNS %s" % q)
                if kind == "cast" and q == "_googlecast._tcp.local":
                    udp.sendto(mdns_answer("_googlecast", "Chromecast-Audio-standin01", tls_port, name, "Chromecast Audio"), who)
                if kind == "firetv" and woke[0] and q == "_netherflow._tcp.local":
                    udp.sendto(mdns_answer("_netherflow", "Fire-TV-Stick-standin01", port, name, "AFTMM"), who)
                continue
            st = next((l.split(":", 1)[1].strip() for l in d.decode("utf-8", "replace").split("\r\n") if l.lower().startswith("st:")), "")
            say("asked SSDP %s from %s" % (st, who[0]))
            where = {"dlna": (RENDERER, "desc.xml"), "firetv": (DIAL, "dd.xml")}.get(kind)
            if where and st in (where[0], "ssdp:all"):
                udp.sendto(("HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nDATE: %s\r\nEXT:\r\nLOCATION: http://127.0.0.1:%d/%s\r\nSERVER: Standin/1.0 UPnP/1.0 Renderer/1.0\r\nST: %s\r\nUSN: %s::%s\r\n\r\n" % (time.strftime("%a, %d %b %Y %H:%M:%S GMT", time.gmtime()), port, where[1], st, UUID, st)).encode(), who)

    def idle():  # (nobody asked for ten minutes, or the tests' folder is gone: over)
        while time.time() - last[0] < 600 and os.path.isdir(os.path.dirname(os.path.abspath(port_file))):
            time.sleep(1)
        os._exit(0)

    threading.Thread(target=questions, daemon=True).start()
    threading.Thread(target=idle, daemon=True).start()
    with open(port_file, "w") as f:
        f.write(str(udp.getsockname()[1]))  # (where it's asked: the app's --cast-at 127.0.0.1:<this>)
    srv.serve_forever()


t0 = time.time()
if __name__ == "__main__":
    main()
