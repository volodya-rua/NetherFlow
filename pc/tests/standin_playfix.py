# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's own for smoke-playfix.sh (read in by standin.py): two made-up podcasts, found by the word "playfix".
# "Playfix Hour", four episodes, the newest first:
#   Episode 5: Seeks         the stand-in's 100-second tune.mp3, coming in at 160 KB a second; a part asked from past
#                            its start comes 1.5 s late (a slow host)
#   Episode 4: Stalls        its host takes 25 s to answer (a stalled request)
#   Episode 3: Stalls again  the same
#   Episode 2: Plays         the tune, at once
# "Playfix Short", one episode:
#   Episode 1: Ends short    a VBR MP3 whose sound ends at 33 s, though its header says 100 (the tune, cut short)
# Every range asked of an episode is a line in playfix-ranges.log, beside the stand-in's own log.
import json, os, time

HOST = "playfix.standin.example"
PODS = [  # (Apple's id, name, by, its feed's name, its episodes: number, name, how its host sends it)
    (1700099, "Playfix Hour", "The Fixers", "playfix-hour", [(5, "Seeks", "seeks"), (4, "Stalls", "stall"), (3, "Stalls again", "stall"), (2, "Plays", "plays")]),
    (1700098, "Playfix Short", "The Fixers", "playfix-short", [(1, "Ends short", "short")]),
]
TUNE, SHORT = [], []


def pod_json(p):
    pid, name, by, slug, eps = p
    art = "https://is1-ssl.mzstatic.com/image/thumb/Podcasts/%d/%%dx%%dbb.jpg" % pid
    return {"wrapperType": "track", "kind": "podcast", "collectionId": pid, "trackId": pid, "artistName": by, "collectionName": name, "trackName": name,
            "feedUrl": "https://%s/%s.xml" % (HOST, slug), "artworkUrl30": art % (30, 30), "artworkUrl100": art % (100, 100), "artworkUrl600": art % (600, 600),
            "primaryGenreName": "Technology", "trackCount": len(eps), "country": "USA"}


def feed(p):
    pid, name, by, slug, eps = p
    items = "".join(f"""<item><title>Episode {k}: {t}</title><guid isPermaLink="false">{slug}-{k}</guid>
<pubDate>Mon, {10 + k:02d} Nov 2025 08:30:00 +0000</pubDate><itunes:duration>100</itunes:duration>
<enclosure url="https://{HOST}/{how}/{k}.mp3" length="800644" type="audio/mpeg"/></item>""" for k, t, how in eps)
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel><title>{name}</title><itunes:author>{by}</itunes:author>
<description>A made-up show about playing things.</description><itunes:image href="https://{HOST}/{slug}.jpg"/>{items}</channel></rss>"""


def tune():
    if not TUNE:
        TUNE.append(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "tune.mp3"), "rb").read())
    return TUNE[0]


def short():
    # (the tune with its header saying VBR — its length then read from its frame count: 100 s — and a third of it sent)
    if not SHORT:
        b = bytearray(tune())
        at = b.find(b"Info")
        if at >= 0:
            b[at:at + 4] = b"Xing"
        SHORT.append(bytes(b[:len(b) // 3]))
    return SHORT[0]


def route(h, me, host, path, q, sent, body):
    if host == "itunes.apple.com" and path == "/search" and q.get("media") == "podcast" and "playfix" in me.words(q.get("term", "")):
        return h.answer(200, json.dumps({"resultCount": len(PODS), "results": [pod_json(p) for p in PODS]})) or True
    if host != HOST:
        return None
    p = next((p for p in PODS if path == "/%s.xml" % p[3]), None)
    if p:
        return h.answer(200, feed(p), "application/rss+xml; charset=utf-8") or True
    if path.endswith(".jpg"):
        return h.answer(200, me.picture(path), "image/png") or True
    rng = h.headers.get("Range", "")
    if me.LOG[0]:
        with me.LOCK, open(os.path.join(os.path.dirname(me.LOG[0]), "playfix-ranges.log"), "a", encoding="utf-8") as f:
            f.write("%s %s\n" % (path, rng or "-"))
    if path.startswith("/stall/"):
        time.sleep(25)
    elif path.startswith("/seeks/") and rng and not rng.startswith("bytes=0-"):
        time.sleep(1.5)
    data = short() if path.startswith("/short/") else tune()
    a, z = 0, len(data) - 1
    if rng.startswith("bytes="):
        x, _, y = rng[6:].partition("-")
        a, z = int(x or 0), min(int(y), len(data) - 1) if y else len(data) - 1
        if a >= len(data):
            return h.answer(416, b"", "audio/mpeg", [("Content-Range", "bytes */%d" % len(data))]) or True
    h.send_response(206 if rng else 200)
    for k, v in [("Content-Type", "audio/mpeg"), ("Content-Length", str(z + 1 - a)), ("Accept-Ranges", "bytes")] + ([("Content-Range", "bytes %d-%d/%d" % (a, z, len(data)))] if rng else []):
        h.send_header(k, v)
    h.end_headers()
    # (sent as a host does: "Seeks" a little at a time, 16 KB every 0.1 s)
    step = 16384 if path.startswith("/seeks/") else len(data)
    for at in range(a, z + 1, step):
        h.wfile.write(data[at:min(at + step, z + 1)])
        h.wfile.flush()
        if step < len(data):
            time.sleep(0.1)
    return True
