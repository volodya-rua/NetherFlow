# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's Audius (ahead.rs): its search, as its public API answers it (asked only with the app's name), and an
# upload's stream — tune.mp3, the made-up tune as an MP3, 100 s at 64 kbps (shared with standin_shows.py, whose header
# says how it was made)
# "Crystal Orchard" by Crystal Fen is there on the artist's own verified account, its name after theirs — among a
# fan's upload of it, a remix, one of another length and one behind a gate, none of them it. "Crystal Summer" is there
# on their account too, but its stream fails.
import os


def track(tid, title, artist, verified, secs, **more):
    return dict({"id": tid, "title": title, "duration": secs, "user": {"name": artist, "is_verified": verified}, "is_streamable": True}, **more)


FOUND = {
    "crystal orchard": [track("AuFan01", "Crystal Orchard", "Crystal Fen Fans", False, 212), track("AuRmx01", "Crystal Orchard (Remix)", "Crystal Fen", True, 212),
                        track("AuLen01", "Crystal Orchard", "Crystal Fen", True, 230), track("AuGat01", "Crystal Orchard", "Crystal Fen", True, 212, is_stream_gated=True),
                        track("AuOwn01", "Crystal Fen - Crystal Orchard", "Crystal Fen", True, 213)],
    "crystal summer": [track("AuOwn02", "Crystal Summer", "Crystal Fen", True, 233)],
    # (Audius as a catalogue of its own, Search's Audius songs: standin_catalogs.py's smoke part — one open, one behind a gate)
    "moonlight": [track("AuCat01", "Moonlight Drive", "Fen Dreamer", False, 100, artwork={"480x480": "https://audius-art.standin.example/moon.jpg"}),
                  track("AuCat02", "Moonlight Gate", "Fen Dreamer", False, 100, is_stream_gated=True)],
}
MP3 = []


def route(h, me, host, path, q, sent, body):
    if host != "api.audius.co":
        return None
    if q.get("app_name") != "NetherFlow":
        h.answer(400, me.json.dumps({"error": "app_name is required"}))
    elif path == "/v1/tracks/search":
        term = " ".join(me.words(q.get("query", "")))
        h.answer(200, me.json.dumps({"data": [t for name, ts in FOUND.items() if term.endswith(name) for t in ts]}))
    elif path in ("/v1/tracks/AuOwn01/stream", "/v1/tracks/AuCat01/stream"):
        if not MP3:
            MP3.append(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "tune.mp3"), "rb").read())
        data, rng = MP3[0], h.headers.get("Range", "")
        if rng.startswith("bytes="):
            a, _, b = rng[6:].partition("-")
            a, b = int(a or 0), min(int(b), len(data) - 1) if b else len(data) - 1
            h.answer(206, data[a:b + 1], "audio/mpeg", [("Content-Range", "bytes %d-%d/%d" % (a, b, len(data))), ("Accept-Ranges", "bytes")])
        else:
            h.answer(200, data, "audio/mpeg", [("Accept-Ranges", "bytes")])
    else:
        h.answer(404, me.json.dumps({"error": "not found"}))
    return True
