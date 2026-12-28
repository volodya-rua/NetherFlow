# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's live radio (stations.rs): radio-browser.info — the server list its name gives, a server's station search
# and its address for one station (asked only as it plays) — and a station's stream itself, which never ends (the 100 s
# tune as an MP3 over and over, a few seconds' worth at a time, with no length said), as a real station's is. Audius's
# songs for Search are in standin_ahead.py (the host is one); their pictures here. Made-up stations only.
#   "moonlight" finds two stations: "Moonlight Lofi" (MP3, India, tags lofi/chill) and "Moonlight Talk" (AAC);
#   tag=jazz finds "Blue Hour Jazz"; countrycode=IN finds both of India's; with nothing, the most listened first.
# A request with no "NetherFlow" User-Agent is refused (403), as the directory asks of every app.
import json, os, time

STATIONS = [  # (uuid, name, country, code, tags, codec, bitrate, clicks)
    ("st-0001", "Moonlight Lofi", "India", "IN", "lofi,chill,instrumental", "MP3", 128, 900),
    ("st-0002", "Moonlight Talk", "Germany", "DE", "talk,news", "AAC", 64, 400),
    ("st-0003", "Blue Hour Jazz", "India", "IN", "jazz,smooth jazz", "MP3", 192, 700),
    ("st-0004", "Moonlight Lofi", "Brazil", "BR", "lofi", "MP3", 128, 100),  # (the same name again: shown once)
    ("st-0005", "Stand-in Pop", "United States", "US", "pop,top40", "MP3", 128, 1200),
]
SERVER = "de1.api.radio-browser.info"
MP3 = []


def station(s):
    uuid, name, country, code, tags, codec, kbps, clicks = s
    return {"stationuuid": uuid, "name": name, "url": "https://radio.standin.example/live/%s.mp3" % uuid, "url_resolved": "https://radio.standin.example/live/%s.mp3" % uuid,
            "homepage": "https://radio.standin.example/", "favicon": "https://radio.standin.example/icon-%s.png" % uuid, "country": country, "countrycode": code,
            "tags": tags, "codec": codec, "bitrate": kbps, "clickcount": clicks, "lastcheckok": 1, "hls": 0}


def route(h, me, host, path, q, sent, body):
    if host == "audius-art.standin.example":
        return h.answer(200, me.picture(path), "image/png") or True
    if host == "radio.standin.example":
        if path.startswith("/live/"):
            return stream(h, me.knob("radio-cut"))
        return h.answer(200, me.picture(path), "image/png") or True
    if host.endswith("api.radio-browser.info") and me.knob("dir-no"):  # (beside the port file: too many requests, all of it)
        return h.answer(429, "", "text/plain") or True
    if host == "all.api.radio-browser.info" and path == "/json/servers":
        return h.answer(200, json.dumps([{"ip": "127.0.0.1", "name": SERVER}, {"ip": "::1", "name": SERVER}])) or True
    if host != SERVER:
        return None
    if not h.headers.get("User-Agent", "").startswith("NetherFlow"):
        return h.answer(403, json.dumps({"ok": False, "message": "no app name"})) or True
    if path == "/json/stations/search":
        found = [s for s in STATIONS if all(me.has(s[1], w) for w in me.words(q.get("name", "")))
                 and (not q.get("tag") or q["tag"].lower() in s[4]) and (not q.get("countrycode") or q["countrycode"] == s[3]) and (not q.get("country") or q["country"] == s[2])]
        found.sort(key=lambda s: -s[7])
        return h.answer(200, json.dumps([station(s) for s in found][:int(q.get("limit", "50"))])) or True
    if path.startswith("/json/url/"):
        s = next((s for s in STATIONS if s[0] == path[len("/json/url/"):]), None)
        if not s:
            return h.answer(404, json.dumps({"ok": False, "message": "station not found"})) or True
        return h.answer(200, json.dumps({"ok": True, "message": "retrieved station url", "stationuuid": s[0], "name": s[1], "url": station(s)["url"]})) or True
    return h.answer(404, json.dumps({"error": "not found"})) or True


def stream(h, cut=0.):
    # (a live stream: no length said, the connection closed when it's over; the tune again and again, at about twice its
    # pace — till `cut` seconds on: the file radio-cut beside the port file)
    if not MP3:
        MP3.append(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "tune.mp3"), "rb").read())
    h.send_response(200)
    h.send_header("Content-Type", "audio/mpeg")
    h.send_header("icy-name", "Stand-in")
    h.send_header("Connection", "close")
    h.end_headers()
    h.close_connection = True
    data, began = MP3[0], time.time()
    try:
        while True:
            for i in range(0, len(data), 16000):
                if cut and time.time() > began + cut:
                    return True
                h.wfile.write(data[i:i + 16000])
                h.wfile.flush()
                time.sleep(1.)
    except (BrokenPipeError, ConnectionResetError, OSError):
        pass
    return True
