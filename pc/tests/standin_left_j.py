# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The left-j part's host for the tests' stand-in (standin.py reads it in): the open lyrics database's plain lyrics for
# Tide and Tether — the ten lines of the test song for plain lyrics timed by listening (make_spoken.sh has Windows' own
# text-to-speech say them over the tune: tests/spoken.webm, their true starts in tests/spoken.txt). Only in a stand-in
# started with NETHERFLOW_SPOKEN set — smoke-left-j.sh's own, which serves that song as every stream —: elsewhere Tide
# and Tether has no lyrics anywhere, as the lyrics' runs expect.
import json, os

LINES = ["Paper lanterns drifting on the tide", "Every window open to the night", "I have walked this road a hundred times", "Counting all the stars along the line",
         "Hold on to the morning light", "Silver rivers running through the town", "Nobody is going to slow us down", "Turn the music up and sing it loud",
         "We are dancing high above the crowd", "Hold on to the morning light"]


def route(h, me, host, path, q, sent, body):
    if not os.environ.get("NETHERFLOW_SPOKEN") or host != "lrclib.net" or path not in ("/api/get", "/api/search"):
        return None
    if "tide and tether" not in " ".join(me.words(q.get("track_name") or q.get("q") or "")):
        return None
    entry = {"id": 31187, "trackName": "Tide and Tether", "artistName": "The Testers", "albumName": "Crystal Clear", "duration": 187.0, "instrumental": False,
             "plainLyrics": "\n".join(LINES), "syncedLyrics": None}
    h.answer(200, json.dumps(entry if path == "/api/get" else [entry]))
    return True
