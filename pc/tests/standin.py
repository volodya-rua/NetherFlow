#!/usr/bin/env python3
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The tests' stand-in for the internet: a small server on this computer that answers as the catalogues do, with songs
# that don't exist. The app is sent to it with --net http://127.0.0.1:<port>: each request comes with its real host
# first in the path (https://itunes.apple.com/search -> /itunes.apple.com/search), so one server stands in for them all
# and no test ever asks the real ones for anything.
#
#   python standin.py <port file> [<log file>]
#
# It picks a free port, writes it to <port file>, and stops by itself ten minutes after the last request. Every request
# is a line in <log file> (how many a search makes can be counted). A song's stream is a made-up tune, 100 seconds of
# it, in the two kinds YouTube has (tune.webm: Opus, its format 251; tune.m4a: AAC, its 140), made by make_tune.sh.
#
# What it knows, by search word:
#   crystal          many songs, three artists, albums: every block of the results
#   cristal cleer    a misspelling: nothing in the catalogue, YouTube Music says "crystal clear"
#   nointernet       every source fails (HTTP 500)
#   robotcheck       YouTube answers with its "unusual traffic" page (all it's asked: the file yt-refuse)
# and by song: "Paper Moons" has an upload that's gone, "Harbour Lights" one behind an age check (the app never
# passes one: neither plays). More of them gone: their ids in the file yt-gone beside the port file ("all": every one);
# yt-dead there: YouTube answers nothing at all, each connection shut (a line that breaks off).
import http.server, json, math, random, struct, sys, threading, time, urllib.parse, zlib, os

ARTISTS = {501: ("The Testers", "Pop"), 502: ("Neon & the 808s", "Electronic"), 503: ("Lumen Vale", "Alternative"), 504: ("परीक्षक", "Bollywood"), 505: ("Crystal Fen", "Indie Pop")}
ALBUMS = {9001: ("Crystal Clear", 501, 2024), 9002: ("Night Drive", 502, 2023), 9003: ("Paper Moons - Single", 503, 2025), 9004: ("Harbour Lights", 503, 2022), 9005: ("नया गीत", 504, 2021), 9006: ("Crystal Fen", 505, 2020), 9007: ("Crystal Nights", 502, 2019)}
SONGS = [  # (id, name, album, seconds)
    (1001, "Crystal Clear", 9001, 215), (1002, "Crystal Clear (Remix)", 9001, 232), (1003, "Glass Harbour", 9001, 201), (1004, "Tide and Tether", 9001, 187),
    (1005, "Clear Water", 9001, 244), (1006, "Night Drive", 9002, 256), (1007, "Night Drive (Live)", 9002, 301), (1008, "Midnight Circuit", 9002, 198),
    (1009, "Neon Rain", 9002, 223), (1010, "Paper Moons", 9003, 209), (1011, "Harbour Lights", 9004, 262), (1012, "Clear Skies Over the Harbour", 9004, 240),
    (1013, "नया गीत", 9005, 275),
]
for i, name in enumerate(["Garden", "Tide", "Morning", "Avenue", "Static", "Lantern", "Orchard", "Parade", "Window", "Summer", "Engine", "Letters", "Harbour", "Signal", "Meadow", "Carousel", "Lullaby", "Compass"]):
    SONGS.append((1100 + i, "Crystal " + name, [9006, 9007, 9001][i % 3], 170 + 7 * i))
# (only on YouTube Music: what its own block of the results shows)
YTM_ONLY = [("ytmonly001", "Crystal Caves", "Echo Atlas", "Depths", 201), ("ytmonly002", "Crystal Clear (Acoustic)", "The Testers", "Unplugged", 222), ("ytmonly003", "Crystal Method", "Low Tide Radio", "Signals", 188)]
# (YouTube's own: an official video, a film's song, a fan's upload)
YT = [("mvofficial1", "The Testers - Crystal Clear (Official Video)", "The Testers", 218), ("ytv0000002", "Crystal Clear | Full Song | Some Movie | A Cast", "Movie Songs", 231), ("ytv0000003", "crystal clear lyrics", "LyricsHub", 216), ("ytv0000004", "Crystal Rain - Slowed", "Night Edits", 264)]
FIXES = {"cristal cleer": "crystal clear", "nite drive": "night drive"}


def words(s):
    return "".join(c.lower() if c.isalnum() else " " for c in s).split()


def has(text, term):
    have = words(text)
    return all(any(h.startswith(w) for h in have) for w in words(term))


def song(s, n=0):
    sid, name, album, secs = s
    al, artist, year = ALBUMS[album]
    n = n or 1 + [x for x in SONGS if x[2] == album].index(s)  # (its number on its album, as Apple's search gives it too)
    return {"wrapperType": "track", "kind": "song", "trackId": sid, "artistId": artist, "collectionId": album, "trackName": name, "artistName": ARTISTS[artist][0], "collectionName": al,
            "trackTimeMillis": secs * 1000, "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/100x100bb.jpg" % album, "previewUrl": "https://audio-ssl.itunes.apple.com/preview/%d.m4a" % sid,
            "releaseDate": "%d-03-01T12:00:00Z" % year, "discNumber": 1, "trackNumber": n, "primaryGenreName": ARTISTS[artist][1]}


def album(aid):
    name, artist, year = ALBUMS[aid]
    return {"wrapperType": "collection", "collectionType": "Album", "collectionId": aid, "artistId": artist, "collectionName": name, "artistName": ARTISTS[artist][0],
            "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/100x100bb.jpg" % aid, "releaseDate": "%d-03-01T12:00:00Z" % year, "trackCount": sum(1 for s in SONGS if s[2] == aid)}


def artist(aid):
    return {"wrapperType": "artist", "artistType": "Artist", "artistId": aid, "artistName": ARTISTS[aid][0], "primaryGenreName": ARTISTS[aid][1]}


def itunes(path, q):
    term, entity, limit = q.get("term", ""), q.get("entity", "song"), int(q.get("limit", "50"))
    if path == "/lookup":
        i = int(q.get("id", "0"))
        if entity == "album":
            out = [artist(i)] + [album(a) for a in ALBUMS if ALBUMS[a][1] == i] if i in ARTISTS else []
        else:
            out = [album(i)] + [song(s, n + 1) for n, s in enumerate(x for x in SONGS if x[2] == i)] if i in ALBUMS else []
    elif "," in entity:  # (songs, artists and albums by one question, as Apple's search answers one)
        out = [x for e in entity.split(",") for x in itunes(path, {**q, "entity": e, "limit": {"song": str(limit), "album": "10"}.get(e, "8")})["results"]]
        return {"resultCount": len(out), "results": out}
    elif entity == "musicArtist":
        out = [artist(a) for a in ARTISTS if has(ARTISTS[a][0], term)]
    elif entity == "album":
        out = [album(a) for a in ALBUMS if has(ALBUMS[a][0] + " " + ARTISTS[ALBUMS[a][1]][0], term)]
    elif q.get("attribute") == "artistTerm":
        out = [song(s) for s in SONGS if has(ARTISTS[ALBUMS[s[2]][1]][0], term)]
    else:
        out = [song(s) for s in SONGS if has(s[1] + " " + ALBUMS[s[2]][0] + " " + ARTISTS[ALBUMS[s[2]][1]][0], term)]
    out = out[:limit]
    return {"resultCount": len(out), "results": out}


def ytm_item(vid, title, by, al, secs):
    line = [{"text": by}, {"text": " • "}, {"text": al}, {"text": " • "}, {"text": "%d:%02d" % divmod(secs, 60)}]
    col = lambda runs: {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}}
    return {"musicResponsiveListItemRenderer": {"playlistItemData": {"videoId": vid}, "flexColumns": [col([{"text": title}]), col(line)],
                                                "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://lh3.googleusercontent.com/%s=w120-h120-l90-rj" % vid}]}}}}}


def vid_of(song_id):
    return {1010: "gone%07d", 1011: "agegate%04d"}.get(song_id, "vid%08d") % song_id  # (eleven letters, as a real one)


def ytm_search(query):
    fixed = FIXES.get(" ".join(words(query)))
    term = fixed or query
    items = [ytm_item(vid_of(s[0]), s[1], ARTISTS[ALBUMS[s[2]][1]][0], ALBUMS[s[2]][0], s[3]) for s in SONGS if has(s[1] + " " + ARTISTS[ALBUMS[s[2]][1]][0], term)][:6]
    items += [ytm_item(*y) for y in YTM_ONLY + (YTM_MORE if more_ytm() else []) + [y for x in EXTRA if hasattr(x, "ytm") for y in x.ytm(term)] if has(y[1] + " " + y[2], term)]
    shelf = [{"musicShelfRenderer": {"contents": items}}]
    if fixed:
        shelf.insert(0, {"itemSectionRenderer": {"contents": [{"showingResultsForRenderer": {"correctedQuery": {"runs": [{"text": fixed}]}}}]}})
    return {"contents": {"tabbedSearchResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": shelf}}}}]}}}


def yt_page(query):
    more = [y for x in EXTRA if hasattr(x, "results") for y in x.results(query)]  # (a part's own, first: standin_mv.py's)
    vids = [{"videoRenderer": {"videoId": v[0], "title": {"runs": [{"text": v[1]}]}, "ownerText": {"runs": [{"text": v[2]}]}, "lengthText": {"simpleText": "%d:%02d" % divmod(v[3], 60)}}} for v in more + YT if has(v[1] + " " + v[2], " ".join(words(query)[:1]))]
    data = {"contents": {"twoColumnSearchResultsRenderer": {"primaryContents": {"sectionListRenderer": {"contents": [{"itemSectionRenderer": {"contents": vids}}]}}}}}
    return "<!doctype html><html><body><script>var ytInitialData = " + json.dumps(data) + ";</script></body></html>"


SORRY = "<html><head><title>Sorry...</title></head><body>Our systems have detected unusual traffic from your computer network.</body></html>"

PICS = {}
PIC_N = [0]


def youtubes(data):  # (an MP4 in pieces with the edit list YouTube's own have, which Windows' reader takes for the song's end; its index at the end, now 36 bytes off, left out)
    d = bytearray(data[:data.index(b"mfra") - 4])
    for box in (b"moov", b"trak"):
        i = d.index(box) - 4
        d[i:i + 4] = (int.from_bytes(d[i:i + 4], "big") + 36).to_bytes(4, "big")
    i = d.index(b"tkhd") - 4
    i += int.from_bytes(d[i:i + 4], "big")
    d[i:i] = struct.pack(">I4sI4s5I", 36, b"edts", 28, b"elst", 0, 1, 100 * 44100, 1600, 1 << 16)
    return bytes(d)


def knob(name, kind=float):  # (a value in the file `name` beside the port file; none: 0, or "")
    try:
        with open(os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), name)) as f:
            return kind(f.read().strip() or kind())
    except (OSError, ValueError):
        return kind()


ASKED = [0, 0.0]  # (requests to YouTube since yt-most was there, and when it first refused one)


def refused():  # (yt-most beside the port file, "<n> <seconds>": YouTube answers n requests, then refuses this connection for so long — smoke-many.sh)
    n, _, secs = knob("yt-most", str).partition(" ")
    with LOCK:
        ASKED[0] = ASKED[0] + 1 if n else 0
        if not n or ASKED[0] <= int(n):
            return False
        ASKED[1] = time.time() if ASKED[0] == int(n) + 1 else ASKED[1]
        return time.time() < ASKED[1] + float(secs)


IDS = [0]  # (visitor ids given since vis-stale was there)


def visitor():  # (vis-stale beside the port file, "<n>": the first n ids given aren't trusted by the streams' host, as about one new id in four wasn't on 27 Dec)
    n = knob("vis-stale", int)
    with LOCK:
        IDS[0] = IDS[0] + 1 if n else 0
        return "Stale%d%%3D%%3D" % IDS[0] if IDS[0] and IDS[0] <= n else "StandInVisitor%3D%3D"


def picture(seed, n=160):  # a cover that isn't one: two colours across it and a lighter disc, as a PNG
    if seed not in PICS:
        r = random.Random(seed)
        a, b = [r.randrange(20, 215) for _ in range(3)], [r.randrange(20, 215) for _ in range(3)]
        cx, cy, rad = r.uniform(0.25, 0.75), r.uniform(0.25, 0.75), r.uniform(0.18, 0.4)
        rows = bytearray()
        for y in range(n):
            rows.append(0)
            for x in range(n):
                t, k = (x + y) / (2 * n), 1.3 if math.hypot(x / n - cx, y / n - cy) < rad else 1.0
                rows += bytes(min(255, int((a[i] + (b[i] - a[i]) * t) * k)) for i in range(3))
        chunk = lambda tag, data: struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        PICS[seed] = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b"")
    return PICS[seed]


def gallery():  # Gallery's repo (gallery.rs): its files by path — a picture, a video (gallery.mp4 beside the port file,
    # smoke-gallery.sh makes it; else tune.webm), a theme's share code — and GitHub's tree of them
    here = os.path.dirname(os.path.abspath(__file__))
    vid = os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), "gallery.mp4")
    vid = open(vid if os.path.exists(vid) else os.path.join(here, "tune.webm"), "rb").read()
    code = json.dumps({"v": 1, "n": "Night drive", "s": {"Island look": "Edge", "Skip back / forward": "17"}}, separators=(",", ":")).encode()
    z = zlib.compressobj(9, zlib.DEFLATED, -15)
    code = ("NF1-" + __import__("base64").urlsafe_b64encode(z.compress(code) + z.flush()).decode().rstrip("=")).encode()
    files = {"README.md": b"NFG", "app-backgrounds/images/README.md": b"x", "app-backgrounds/images/Dusk glow.png": picture("dusk", 400),
             "app-backgrounds/images/Dusk glow.preview.png": picture("dusk", 160), "app-backgrounds/images/Harbour.png": picture("harbour", 300),
             "app-backgrounds/videos/Neon rain.mp4": vid, "dynamic-island/images/Moon.png": picture("moon", 200),
             "dynamic-island/videos/Wave.mp4": vid, "themes/Night drive.txt": code, "themes/notes.pdf": b"%PDF"}
    # (fonts: one of Windows' own with its licence; a big one (over 3 MB) with its licence and preview; one with no
    # licence, listed all the same: the user's word of 20 Dec)
    wf = lambda n: open(os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts", n), "rb").read() if os.path.exists(os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts", n)) else b""
    files.update({"fonts/Georgia Sample.ttf": wf("georgia.ttf"), "fonts/Georgia Sample.license.txt": ("Georgia Sample — a test licence.\n\n" + "Permission is granted to use this font in the stand-in only. " * 40).encode(),
                  "fonts/Big Gothic.ttf": wf("malgunsl.ttf"), "fonts/Big Gothic.license.txt": b"A test licence for a big font.", "fonts/Big Gothic.preview.png": picture("moon", 160),
                  "fonts/No Licence.ttf": wf("consola.ttf"),
                  # (named as the user's own faces are: listed all the same, kept under another name)
                  "fonts/Emoji.ttf": wf("times.ttf"), "fonts/ui-Sample.ttf": wf("arial.ttf"),
                  # (emoji fonts: Windows' colour one, big (on a tap), with its licence; its signs' one, small (fetched for its
                  # sample); one that draws no emoji at all; one that isn't a font)
                  "emoji/Segoe Colour.ttf": wf("seguiemj.ttf"), "emoji/Segoe Colour.license.txt": b"A test licence for an emoji font.",
                  "emoji/Symbol Emoji.ttf": wf("seguisym.ttf"), "emoji/No Pictures.ttf": wf("marlett.ttf"),
                  "emoji/Broken.ttf": b"not a font, only some bytes"})
    # (two over 100 MB, as the user's Uploader puts them there: the file among the repo's releases — big() —, in its
    # folder a ".big" saying where it is and its size, its preview beside it)
    for p, name in (("app-backgrounds/videos/Long film", "a" * 40 + ".mp4"), ("emoji/Fat emoji", "b" * 40 + ".ttf")):
        files[p + name[40:] + ".big"] = ("https://github.com/volodya-rua/NFG/releases/download/big-files/%s\n%d bytes: over 100 MB, so it's kept in NFG's releases\n" % (name, BIG)).encode()
        files[p + ".preview.png"] = picture(p, 160)
    tree = {"sha": "standin", "truncated": False, "tree": [{"path": p, "type": "blob", "size": len(b)} for p, b in files.items()] + [{"path": "themes", "type": "tree"}]}
    return files, tree


BIG = int(os.environ.get("STANDIN_BIG") or 101 << 20)  # (their size)


def big(h, name):  # one of them, by its name among the releases: the video or a font again, noughts after it; slowly while gallery-slow is beside the port file
    b = gallery()[0]["app-backgrounds/videos/Neon rain.mp4" if name.endswith(".mp4") else "emoji/Symbol Emoji.ttf"]
    b += struct.pack(">I", BIG - len(b)) + b"free"
    slow = 0.05 if os.path.exists(os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), "gallery-slow")) else 0
    h.send_response(200)
    h.send_header("Content-Length", str(BIG))
    h.end_headers()
    h.wfile.write(b)
    for left in range(BIG - len(b), 0, -(1 << 20)):
        h.wfile.write(bytes(min(left, 1 << 20)))
        time.sleep(slow)


def tune(secs=20, rate=22050):  # a made-up tune, as a WAV (make_tune.sh: what the two stream files are made from)
    n = secs * rate
    out = bytearray(b"RIFF" + struct.pack("<I", 36 + n * 2) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, rate, rate * 2, 2, 16) + b"data" + struct.pack("<I", n * 2))
    for i in range(n):
        t = i / rate
        beat = t % 0.5
        v = math.sin(2 * math.pi * 55 * t) * 0.3 + math.sin(2 * math.pi * (220, 277.18, 329.63, 277.18)[int(t * 2) % 4] * t) * 0.2 + math.sin(2 * math.pi * 60 * beat) * math.exp(-beat * 9) * 0.45
        out += struct.pack("<h", int(v * 32767 * 0.7))
    return bytes(out)


MEDIA = {}  # (a format's number: its bytes, its kind)
YT140 = [b""]  # (format 140 as YouTube's host has it: youtubes)
LAST = [time.time()]
LOG = [None]
LOCK = threading.Lock()
# NETHERFLOW_CUTOFF=1: every stream stops at its first megabyte, whoever asks (smoke-playreal.sh: a song that fails for good)
SLOW_MV = float(os.environ.get("STANDIN_MV_SLOW") or 0)


def slow_mv():  # (STANDIN_MV_SLOW, or the seconds in mv-slow beside the port file: smoke-mv.sh's slow line)
    try:
        with open(os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), "mv-slow")) as f:
            return float(f.read().strip() or 0)
    except (OSError, ValueError):
        return SLOW_MV


# (a song by one of Apple's artists that only YouTube Music has: while ytm-more is beside the port file — smoke-left-a.sh)
YTM_MORE = [("ytmonly004", "Northern Wire", "Lumen Vale", "Night Signals", 205)]


def more_ytm():
    return os.path.exists(os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), "ytm-more"))


def slow_ytm():  # (the seconds in ytm-slow beside the port file: YouTube Music's search answers that late — smoke-left-a.sh)
    try:
        with open(os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), "ytm-slow")) as f:
            return float(f.read().strip() or 0)
    except (OSError, ValueError):
        return 0


CUTOFF = os.environ.get("NETHERFLOW_CUTOFF") == "1"

# STANDIN_REAL=1: each answer as late, and its bytes as slow, as the real internet's were from one PC on 27 Dec 2026
# (measured with a few requests; Wi-Fi, about 90 Mbit/s): how fast a thing is, timed with nobody's servers asked.
# STANDIN_IDLE: for how many seconds the app keeps a connection for its host's next request (net.rs) — older, or more at
# once than are kept, and connecting is waited for again. STANDIN_AHEAD=<hosts, by commas>: connected to ahead of time.
REAL = os.environ.get("STANDIN_REAL") == "1"
IDLE = float(os.environ.get("STANDIN_IDLE") or 15)
WAITS = [  # (the host's end, in its path, seconds to connect, an answer's least and most seconds)
    ("itunes.apple.com", "/lookup", 0.34, 0.35, 0.55), ("itunes.apple.com", "", 0.34, 0.6, 1.25),
    ("music.youtube.com", "suggestions", 0.14, 0.12, 0.19), ("music.youtube.com", "/browse", 0.14, 0.6, 0.9), ("music.youtube.com", "", 0.14, 0.34, 0.40),
    ("www.youtube.com", "/player", 0.12, 0.12, 0.16), ("www.youtube.com", "/visitor_id", 0.12, 0.09, 0.12), ("www.youtube.com", "", 0.12, 0.5, 0.9),
    ("googlevideo.com", "", 0.11, 0.022, 0.03), ("api.audius.co", "/search", 0.08, 1.15, 1.3), ("mzstatic.com", "", 0.06, 0.02, 0.05), ("ytimg.com", "", 0.06, 0.02, 0.05), ("googleusercontent.com", "", 0.06, 0.02, 0.05),
    ("amp-api.music.apple.com", "", 0.2, 0.3, 0.45), ("music.apple.com", "/assets/", 0.2, 0.5, 0.9), ("music.apple.com", "", 0.2, 1.2, 2.0),  # (lists' pages: standin_bridge.py adds each song's)
    ("open.spotify.com", "/embed/", 0.12, 0.25, 0.5), ("open.spotify.com", "", 0.12, 0.15, 0.3), ("spotifycdn.com", "", 0.06, 0.05, 0.15), ("api-partner.spotify.com", "", 0.12, 0.25, 0.4),
    ("", "", 0.25, 0.2, 0.45),  # (any other: a lyric service's, say)
]
LINE, EACH = 11e6, 6.5e6  # (bytes a second: the whole line's, one connection's)
KEPT, SENT = {}, [0.0]  # (each host's connections, when each was last used; till when the line is taken)


def connected(host, path):  # the wait before an answer's first byte; its connection is one more kept once it's answered
    _, _, new, least, most = next(w for w in WAITS if host.endswith(w[0]) and w[1] in path)
    now, had = time.time(), False
    with LOCK:
        k = KEPT.setdefault(host, [now] * 2 if host in (os.environ.get("STANDIN_AHEAD") or "").split(",") else [])
        k[:] = [t for t in k if now - t < IDLE][-3:]
        if k:
            k.pop()
            had = True
    time.sleep((0 if had else new) + random.uniform(least, most))


class Slowly:  # (bytes written at the line's pace, shared by all that write at once)
    def __init__(self, f):
        self.f, self.t = f, time.time()

    def write(self, b):
        for i in range(0, len(b), 32768):
            p = b[i:i + 32768]
            with LOCK:
                SENT[0] = max(SENT[0], time.time()) + len(p) / LINE
                at = SENT[0]
            self.t = max(self.t, time.time() - 0.02) + len(p) / EACH
            time.sleep(max(0, max(at, self.t) - time.time()))
            self.f.write(p)
# each part's own hosts: a file tests/standin_<part>.py beside this one, with route(h, me, host, path, q, sent, body) —
# it answers with h.answer(...) and returns True, or returns None for what isn't its own. `me` is this file (its
# SONGS, ARTISTS, ALBUMS, MEDIA, words, has, vid_of...); `sent`: a JSON body read, `body`: the bytes as they came
import glob, importlib  # noqa: E402
EXTRA = [importlib.import_module(os.path.basename(f)[:-3]) for f in sorted(glob.glob(os.path.join(os.path.dirname(os.path.abspath(__file__)), "standin_*.py")))]


class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def handle(self):
        try:
            super().handle()
        except (ConnectionError, OSError):
            pass  # (the app closed while a connection was kept open)

    def answer(self, code, body, kind="application/json; charset=utf-8", more=()):
        body = body.encode("utf-8") if isinstance(body, str) else body
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        for k, v in more:
            self.send_header(k, v)
        self.end_headers()
        if REAL:
            Slowly(self.wfile).write(body)
            with LOCK:
                KEPT.setdefault(getattr(self, "real_host", ""), []).append(time.time())
            return
        self.wfile.write(body)

    def do_GET(self):
        self.route(b"")

    def do_POST(self):
        self.route(self.rfile.read(int(self.headers.get("Content-Length") or 0)))

    def route(self, body):
        u = urllib.parse.urlsplit(self.path)
        q = dict(urllib.parse.parse_qsl(u.query))
        host, _, rest = u.path.lstrip("/").partition("/")
        path = "/" + rest
        sent = json.loads(body) if body[:1] == b"{" else {}
        said = sent.get("query") or sent.get("input") or sent.get("videoId") or ""
        if path == "/videoplayback":  # (the range a stream is asked for, in the log: smoke-ahead.sh checks each is asked once)
            said = self.headers.get("Range", "")
        LAST[0] = time.time()
        if LOG[0]:
            with LOCK, open(LOG[0], "a", encoding="utf-8") as f:
                f.write("%s %s%s %s %s\n" % (self.command, host, path, json.dumps(q, ensure_ascii=False) if q else "", said))
        if REAL:
            self.real_host = host
            connected(host, path)
        term = " ".join(words(q.get("term") or q.get("search_query") or said))
        if "nointernet" in term:
            return self.answer(500, "no")
        if host.endswith("youtube.com") and refused():
            return self.answer(429, SORRY, "text/html; charset=utf-8")
        if host == "itunes.apple.com" and (q.get("media") == "podcast" or "/rss/toppodcasts/" in path):  # (Apple's podcast directory: standin_shows.py)
            for extra in EXTRA:
                if extra.route(self, sys.modules[__name__], host, path, q, sent, body):
                    return
        if host == "itunes.apple.com":
            return self.answer(200, json.dumps(itunes(path, q)))
        if host == "api.github.com" and path == "/repos/volodya-rua/NFG/git/trees/main":
            return self.answer(200, json.dumps(gallery()[1]))
        if host == "raw.githubusercontent.com" and path.startswith("/volodya-rua/NFG/main/"):
            b = gallery()[0].get(urllib.parse.unquote(path[len("/volodya-rua/NFG/main/"):]))
            return self.answer(200, b, "application/octet-stream") if b is not None else self.answer(404, "404: Not Found", "text/plain")
        if host == "github.com" and path.startswith("/volodya-rua/NFG/releases/download/big-files/"):  # (GitHub sends to its store's host)
            return self.answer(302, "", "text/plain", [("Location", "http://%s/release-assets.githubusercontent.com/%s" % (self.headers["Host"], path.rsplit("/", 1)[1]))])
        if host == "release-assets.githubusercontent.com":
            return big(self, path[1:])
        # (yt-refuse beside the port file: YouTube refuses this connection while it's there — "all" it asks, or "search", its
        # searches and lists alone, the songs' streams still answered; "pages": it answers a list's next pages with an
        # error of its own)
        no = knob("yt-refuse", str) if host.endswith("youtube.com") else ""
        if no == "pages" and sent.get("continuation"):
            return self.answer(503, json.dumps({"error": {"code": 503, "message": "The service is currently unavailable."}}))
        if knob("yt-dead", str) and host.endswith(("youtube.com", ".googlevideo.com")):
            self.close_connection = True
            return
        if host.endswith("youtube.com") and "robotcheck" in term or no == "all" or no == "search" and not path.endswith(("/player", "/visitor_id")):
            return self.answer(429, SORRY, "text/html; charset=utf-8")
        if host == "music.youtube.com" and path.endswith("/search"):
            time.sleep(slow_ytm())
            own = next((r for x in EXTRA if hasattr(x, "searched") for r in [x.searched(sys.modules[__name__], said)] if r), None)  # (a part's own: standin_many.py's)
            return self.answer(200, json.dumps(own or ytm_search(said)))
        if host == "music.youtube.com" and path.endswith("/get_search_suggestions"):
            guess = [s for s in SONGS if has(s[1], said)][:8]
            col = lambda runs: {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}}
            by = lambda s: ARTISTS[ALBUMS[s[2]][1]][0]
            # (and the songs it would play, as the real one has them: no lengths, "Song • artist • plays", an album's column)
            play = [{"musicResponsiveListItemRenderer": {"flexColumns": [col([{"text": s[1], "navigationEndpoint": {"watchEndpoint": {"videoId": vid_of(s[0])}}}]), col([{"text": "Song"}, {"text": " • "}, {"text": by(s)}, {"text": " • "}, {"text": "%dM plays" % s[3]}]), col([{"text": ALBUMS[s[2]][0]}])],
                                                             "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://lh3.googleusercontent.com/%s=w120-h120-l90-rj" % vid_of(s[0])}]}}}}} for s in guess[:3]]
            parts = [[{"searchSuggestionRenderer": {"suggestion": {"runs": [{"text": s[1].lower()}]}}} for s in guess], play]
            return self.answer(200, json.dumps({"contents": [{"searchSuggestionsSectionRenderer": {"contents": p}} for p in parts if p]}))
        if host == "www.youtube.com" and path == "/results":
            return self.answer(200, yt_page(q.get("search_query", "")), "text/html; charset=utf-8")
        if host == "www.youtube.com" and path.endswith("/visitor_id"):
            return self.answer(200, json.dumps({"responseContext": {"visitorData": visitor()}}))
        if host == "www.youtube.com" and path.endswith("/player"):
            vid = sent.get("videoId", "")
            if vid.startswith("agegate"):
                return self.answer(200, json.dumps({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in to confirm your age"}}))
            if vid.startswith("gone") or {vid, "all"} & set(knob("yt-gone", str).split()):
                return self.answer(200, json.dumps({"playabilityStatus": {"status": "ERROR", "reason": "Video unavailable"}}))
            if vid.startswith("cipher"):  # (every stream behind a cipher, no plain address: one FlowStream never works out)
                f = {"itag": 137, "mimeType": 'video/mp4; codecs="avc1.640028"', "width": 1920, "height": 1080, "signatureCipher": "s=AB&sp=sig&url=https%3A%2F%2Frr1---sn-standin.googlevideo.com%2Fvideoplayback%3Fid%3D" + vid}
                return self.answer(200, json.dumps({"playabilityStatus": {"status": "OK"}, "videoDetails": {"videoId": vid, "lengthSeconds": "220"}, "streamingData": {"adaptiveFormats": [f]}}))
            secs = next((s[3] for s in SONGS if vid_of(s[0]) == vid), 100)
            more = [f for x in EXTRA if hasattr(x, "formats") for f in x.formats(vid, secs)]  # (a part's own streams: standin_mv.py's video)
            # (a visitor id YouTube stopped trusting — tests/smoke-playreal.sh's "Stale…", as a 7-day-old one was on 12 Dec:
            # its addresses say so, and serve the first megabyte only; "StaleVideo…": a music video's only, the sound's as usual)
            vis = str(sent.get("context", {}).get("client", {}).get("visitorData", ""))
            if vis.startswith("Robot"):  # (one YouTube asks to confirm it's no robot, as it does an id some days old)
                return self.answer(200, json.dumps({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in to confirm you\u2019re not a bot"}}))
            stale = "&vis=stale" if vis.startswith("Stale") else ""
            more = [dict(f, url=f["url"] + stale) for f in more]
            stale = "" if vis.startswith("StaleVideo") else stale
            fmt = lambda itag: {"itag": itag, "url": "https://rr1---sn-standin.googlevideo.com/videoplayback?id=%s&itag=%d%s" % (vid, itag, stale), "mimeType": MEDIA[itag][1], "bitrate": 96000, "contentLength": str(len(YT140[0] if itag == 140 else MEDIA[itag][0])), "approxDurationMs": str(secs * 1000), "loudnessDb": 1.5}
            only = [140] if knob("mp4-only") else sorted(MEDIA)  # (mp4-only beside the port file: songs YouTube has no Opus of — smoke-playreal.sh)
            return self.answer(200, json.dumps({"playabilityStatus": {"status": "OK"}, "videoDetails": {"videoId": vid, "lengthSeconds": str(secs)}, "streamingData": {"expiresInSeconds": "21600", "adaptiveFormats": [fmt(i) for i in only] + more}}))
        if host.endswith(".googlevideo.com"):
            # a song's stream, the part asked for (a megabyte at a time, as the app asks)
            own = [m for x in EXTRA if hasattr(x, "media") for m in [x.media(q)] if m]  # (a part's own: standin_mv.py's video)
            data, kind = own[0] if own else MEDIA[int(q.get("itag", 140)) if int(q.get("itag", 140)) in MEDIA else sorted(MEDIA)[0]]
            if not own and q.get("itag") == "140" and host.endswith(".googlevideo.com"):
                data = YT140[0]
            if own and slow_mv():  # (each part of the music video as long in coming as the real internet's)
                time.sleep(slow_mv())
            kind = kind.split(";")[0]
            rng = self.headers.get("Range", "")
            if q.get("id", "").startswith("toomany"):  # (a stream's host saying "too many requests": smoke-playreal.sh)
                return self.answer(429, b"", "text/plain")
            if q.get("vis") == "stale" or CUTOFF:
                # (as the real one did, 12 Dec: an address given to a visitor id it stopped trusting serves the first
                # megabyte of the stream only — a part reaching its last byte or past it is a 403, in ~20 ms; a 256 KB
                # part comes in ~40 ms)
                a, _, b = rng[6:].partition("-") if rng.startswith("bytes=") else ("0", "", "")
                end = min(int(b) if b else len(data) - 1, len(data) - 1)
                code = 403 if end >= 1048575 else 206
                if LOG[0]:  # (each range asked of such an address, and its answer: stale.log, beside the stand-in's own log)
                    with LOCK, open(os.path.join(os.path.dirname(LOG[0]), "stale.log"), "a", encoding="utf-8") as f:
                        f.write("%s %s %d\n" % (q.get("id"), rng, code))
                time.sleep(0.02 if code == 403 else 0.04)
                if code == 403:
                    return self.answer(403, b"", "text/plain")
            if rng.startswith("bytes="):
                a, _, b = rng[6:].partition("-")
                a = int(a or 0)
                b = min(int(b), len(data) - 1) if b else len(data) - 1
                if a >= len(data):
                    return self.answer(416, b"", kind, [("Content-Range", "bytes */%d" % len(data))])
                return self.answer(206, data[a:b + 1], kind, [("Content-Range", "bytes %d-%d/%d" % (a, b, len(data))), ("Accept-Ranges", "bytes")])
            return self.answer(200, data, kind, [("Accept-Ranges", "bytes")])
        if host.endswith("mzstatic.com") or host.endswith("googleusercontent.com") or host.endswith("ytimg.com"):
            # (pic-slow beside the port file: each picture 0.5 to 1.5 times that late, as the real internet's; pic-429:
            # every Nth of Apple's a 429 — smoke-covers.sh; pic-gone: a picture whose address has that in it, a 404)
            slow, nth, gone = knob("pic-slow"), knob("pic-429"), knob("pic-gone", str)
            if slow:
                time.sleep(slow * (0.5 + random.random()))
            if gone and gone in rest:
                return self.answer(404, b"", "text/plain")
            if nth and host.endswith("mzstatic.com"):
                with LOCK:
                    PIC_N[0] += 1
                    if PIC_N[0] % int(nth) == 0:
                        return self.answer(429, b"", "text/plain")
            parts = [p for p in rest.split("/") if p]
            seed = parts[-1].split("=")[0] if host.endswith("googleusercontent.com") else parts[-2] if len(parts) > 1 else rest
            return self.answer(200, picture(seed), "image/png")
        for extra in EXTRA:
            if extra.route(self, sys.modules[__name__], host, path, q, sent, body):
                return
        self.answer(404, json.dumps({"error": "the stand-in has no " + host + path}))


if __name__ == "__main__":
    port_file = sys.argv[1]
    LOG[0] = sys.argv[2] if len(sys.argv) > 2 and sys.argv[2] else None
    here = os.path.dirname(os.path.abspath(__file__))
    for itag, name, kind in [(251, "tune.webm", 'audio/webm; codecs="opus"'), (140, "tune.m4a", 'audio/mp4; codecs="mp4a.40.2"')]:
        if os.path.exists(os.path.join(here, name)):
            MEDIA[itag] = (open(os.path.join(here, name), "rb").read(), kind)
    if 140 in MEDIA:
        YT140[0] = youtubes(MEDIA[140][0])
    if not MEDIA:
        sys.exit("the stand-in has no tune.webm or tune.m4a beside it: make_tune.sh makes them")
    if 251 in MEDIA:  # (Normal's and Data saver's streams, as YouTube has them beside 251: the same Opus file, numbered 250 and 249)
        MEDIA[250] = MEDIA[249] = MEDIA[251]
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
    srv.daemon_threads = True
    with open(port_file, "w") as f:
        f.write(str(srv.server_address[1]))

    # (nobody asked for ten minutes: the tests are over, or fell over — smoke.sh's own end stops it before; two minutes
    # was too short: Sing's AI runs on a file and the runs after them ask nothing of the internet for longer)
    def idle():
        while time.time() - LAST[0] < 600:
            time.sleep(2)
        os._exit(0)

    threading.Thread(target=idle, daemon=True).start()
    srv.serve_forever()
