# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The lyric hosts, stood in for (the lyrics part: src/lyrics.rs, src/lyrics/fetch.rs), each answering in its own shape
# with made-up words (standin.py reads this file in: route() is asked about every request it doesn't know):
#   lrclib.net                  the open lyrics database: /api/get (artist, name, length), /api/search (by name, or q)
#   music.163.com               a public lyric service: its search, a song's lyrics (its "yrc": word by word)
#   raw.githubusercontent.com   the AMLL TTML DB: a song's word-by-word TTML, by that service's song id
#   lyrics.kugou.com            another: its search, its packed "krc" files (XOR over zlib, in base64)
# Crystal Clear: timed lines across the tune's 100 s, a break in the middle, word by word in the TTML DB (and at both
# services); Clear Water: timed lines, word by word only at the second service; Glass Harbour: plain words only; Tide
# and Tether: none anywhere.
import base64, json, urllib.parse, zlib

CRYSTAL = [
    (8.0, "Morning light on the window pane"), (11.2, "Every color running clear again"), (14.4, "I can hear the river call my name"),
    (17.6, "Nothing here will ever be the same"), (21.0, "Crystal clear, crystal clear"), (24.2, "Every word I sing is ringing here"),
    (27.4, "Hold the light and hold it near"), (30.6, "Crystal clear, crystal clear"), (34.0, "Paper boats along the silver stream"),
    (37.2, "Carry every little thing we dream"), (40.4, "Shadows fold and open at the seams"), (43.6, "Nothing ever is the way it seems"),
    (47.0, ""), (56.0, "Crystal clear, crystal clear"), (59.2, "Every word I sing is ringing here"), (62.4, "Hold the light and hold it near"),
    (65.6, "Crystal clear, crystal clear"), (69.0, "Underneath the glass the water sings"), (72.2, "Turning over all the smaller things"),
    (75.6, "Crystal clear, crystal clear"), (78.8, "Every word I sing is ringing here"), (82.0, "Hold the light and hold it near"),
    (85.2, "Crystal clear, crystal clear"), (88.6, "Morning light, and we are here"),
]
WATER = [(6.0 + 4.0 * i, x) for i, x in enumerate(["Down along the river where the clear water goes", "Every little stone a story no one knows",
                                                      "Carry me the long way, carry me slow", "Down along the river, that's the way I go",
                                                      "Clear water, clear water", "Running to the sea", "Clear water, clear water", "Carry me"])]
HARBOUR = ["Lanterns on the harbour wall", "Ships that never came at all", "Glass and water, salt and stone", "Every light a way back home",
           "Hold the rope and hold the line", "Every harbour keeps its time"]
TITLES = {"crystal clear": ("Crystal Clear", 215, CRYSTAL), "clear water": ("Clear Water", 244, WATER), "glass harbour": ("Glass Harbour", 201, None)}
ARTIST = "The Testers"
NETEASE = {7001: "crystal clear"}             # (the first service's song ids: only Crystal Clear is there)
KUGOU = {"880001": "crystal clear", "880005": "clear water"}
KRC_KEY = [64, 71, 97, 119, 94, 50, 116, 71, 81, 54, 49, 45, 206, 210, 110, 105]


def stamp(t):
    return "[%02d:%05.2f]" % (t // 60, t % 60)


def lrc(lines):
    return "\n".join(stamp(t) + (" " + x if x else "") for t, x in lines)


def timed(lines, shift):
    # each sung line's words, timed: (start ms, length ms, word) — the line 0.3 s after its LRC time, sung over 2.6 s
    out = []
    for t, x in lines:
        if not x:
            continue
        ws = x.split()
        total = sum(len(w) + 1 for w in ws)
        at, ts = (t + shift) * 1000, []
        for w in ws:
            n = 2600 * (len(w) + 1) / total
            ts.append((round(at), round(n * 0.85), w))
            at += n
        out.append(ts)
    return out


def yrc(lines, shift):
    return "\n".join("[%d,%d]" % (ts[0][0], ts[-1][0] + ts[-1][1] - ts[0][0]) + "".join("(%d,%d,0)%s " % w for w in ts).rstrip() for ts in timed(lines, shift))


def ms(v):
    return "%02d:%06.3f" % (v // 60000, v % 60000 / 1000)


def ttml(lines, shift):
    ps = []
    for k, ts in enumerate(timed(lines, shift)):
        words = " ".join('<span begin="%s" end="%s">%s</span>' % (ms(a), ms(a + n), w.replace("&", "&amp;")) for a, n, w in ts)
        if k == 2:  # (background vocals, and a translation: neither one a sung word)
            words += '<span ttm:role="x-bg"><span begin="%s" end="%s">(ooh)</span></span><span ttm:role="x-translation" xml:lang="fr">traduction</span>' % (ms(ts[-1][0]), ms(ts[-1][0] + 400))
        ps.append('<p begin="%s" end="%s" ttm:agent="v1">%s</p>' % (ms(ts[0][0]), ms(ts[-1][0] + ts[-1][1]), words))
    return ('<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:itunes="http://music.apple.com/lyric-ttml-internal">'
            '<head><metadata><ttm:agent type="person" xml:id="v1"/></metadata></head><body dur="01:40.000"><div>' + "".join(ps) + "</div></body></tt>")


def krc(title, lines, shift):
    head = "[id:$00000000]\n[ar:%s]\n[ti:%s]\n[by:]\n[offset:0]\n[0,1500]<0,500,0>%s<500,500,0> - <1000,500,0>%s\n" % (ARTIST, title, ARTIST, title)
    rows = ["[%d,%d]" % (ts[0][0], ts[-1][0] + ts[-1][1] - ts[0][0]) + "".join("<%d,%d,0>%s " % (a - ts[0][0], n, w) for a, n, w in ts).rstrip() for ts in timed(lines, shift)]
    packed = bytes(c ^ KRC_KEY[i % 16] for i, c in enumerate(zlib.compress((head + "\n".join(rows)).encode("utf-8"))))
    return base64.b64encode(b"krc1" + packed).decode("ascii")


def entry(key):
    title, secs, lines = TITLES[key]
    plain = "\n".join(HARBOUR) if lines is None else "\n".join(x for _, x in lines if x)
    return {"id": 31000 + secs, "trackName": title, "artistName": ARTIST, "albumName": "Crystal Clear", "duration": float(secs), "instrumental": False,
            "plainLyrics": plain, "syncedLyrics": None if lines is None else lrc(lines)}


def low(s):
    return " ".join("".join(c.lower() if c.isalnum() else " " for c in s or "").split())


STRAY = []  # (lrc-no's "first": the asks it said no to)


def route(h, me, host, path, q, sent, body):
    if host == "lrclib.net":
        # (lrc-no beside the port file: it says no — "503", or "429 2": too many requests, to come back in 2 s)
        # ("400 crystal clear": that song alone, as it answers one over an hour long; "503 first 2": the first two asks alone)
        code, _, after = me.knob("lrc-no", str).partition(" ")
        if code == "400":
            if path == "/api/get" and low(q.get("track_name")) == after:
                return h.answer(400, json.dumps({"message": "duration: must be between 1 and 3600", "name": "ValidationError", "statusCode": 400})) or True
        elif after.startswith("first "):
            if len(STRAY) < int(after[6:]):
                STRAY.append(path)
                return h.answer(int(code), "", "text/plain") or True
        elif code:
            return h.answer(int(code), "", "text/plain", [("Retry-After", after)] if after else ()) or True
        if path == "/api/get":
            key = low(q.get("track_name"))
            if key in TITLES and low(q.get("artist_name")) == low(ARTIST) and abs(TITLES[key][1] - float(q.get("duration") or 0)) <= 2:
                return h.answer(200, json.dumps(entry(key))) or True
            return h.answer(404, json.dumps({"code": 404, "name": "TrackNotFound", "message": "Failed to find specified track"})) or True
        if path == "/api/search":
            want = low(q.get("q") or q.get("track_name"))
            found = [entry(k) for k in TITLES if want and all(w in (k + " " + low(ARTIST)).split() for w in want.split())
                     and (not q.get("artist_name") or low(q.get("artist_name")) == low(ARTIST))]
            return h.answer(200, json.dumps(found)) or True
    if host == "music.163.com":
        if me.knob("163-no"):  # (beside the port file: too many requests, to come back in ten minutes)
            return h.answer(429, "", "text/plain", [("Retry-After", "600")]) or True
        if path == "/api/cloudsearch/pc":
            want = low(q.get("s"))
            songs = [{"id": i, "name": TITLES[k][0], "ar": [{"id": 1, "name": ARTIST}], "al": {"name": "Crystal Clear"}, "dt": TITLES[k][1] * 1000}
                     for i, k in NETEASE.items() if want == low(TITLES[k][0] + " " + ARTIST)]
            return h.answer(200, json.dumps({"result": {"songs": songs, "songCount": len(songs)}, "code": 200})) or True
        if path == "/api/song/lyric/v1":
            k = NETEASE.get(int(q.get("id") or 0))
            if not k:
                return h.answer(200, json.dumps({"code": 200, "nolyric": True})) or True
            lines = TITLES[k][2]
            return h.answer(200, json.dumps({"code": 200, "lrc": {"lyric": "[00:00.00] 作词 : Somebody\n" + lrc(lines)}, "yrc": {"lyric": yrc(lines, 0.35)}})) or True
    if host == "raw.githubusercontent.com" and path.startswith("/amll-dev/amll-ttml-db/refs/heads/main/ncm-lyrics/"):
        k = NETEASE.get(int(path.rsplit("/", 1)[1].split(".")[0] or 0))
        if not k:
            return h.answer(404, "404: Not Found", "text/plain; charset=utf-8") or True
        return h.answer(200, ttml(TITLES[k][2], 0.3), "text/plain; charset=utf-8") or True
    if host == "lyrics.kugou.com":
        if path == "/search":
            want = low(q.get("keyword"))
            cands = [{"id": i, "accesskey": "AK" + i, "song": TITLES[k][0], "singer": ARTIST, "duration": TITLES[k][1] * 1000, "uid": "0", "language": "英语"}
                     for i, k in KUGOU.items() if want == low(ARTIST + " - " + TITLES[k][0])]
            return h.answer(200, json.dumps({"status": 200, "info": "OK", "candidates": cands})) or True
        if path == "/download":
            k = KUGOU.get(q.get("id"))
            if not k or q.get("accesskey") != "AK" + q.get("id", ""):
                return h.answer(200, json.dumps({"status": 404, "info": "no such file"})) or True
            title, _, lines = TITLES[k]
            return h.answer(200, json.dumps({"status": 200, "info": "OK", "fmt": "krc", "content": krc(title, lines, 0.25 if k == "crystal clear" else 0.3)})) or True
    return None
