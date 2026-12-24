# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The story part's host for the tests' stand-in (standin.py reads it in, before standin_lyrics.py): the open lyrics
# database's timed lines in Arabic for Tide and Tether, for a story read right to left. Only in a stand-in started with
# NETHERFLOW_ARABIC set — smoke-story.sh's own —: elsewhere Tide and Tether has no lyrics anywhere, as the lyrics' runs
# expect.
import json, os

LINES = ["نور الصباح على النافذة", "كل الألوان تجري معنا", "أسمع النهر يناديني باسمي", "لا شيء هنا سيبقى كما",
         "صافية كالبلور صافية جدا", "كل كلمة أغنيها تبقى", "امسك الضوء وابقه قريبا", "صافية كالبلور صافية جدا"]


def route(h, me, host, path, q, sent, body):
    if not os.environ.get("NETHERFLOW_ARABIC") or host != "lrclib.net" or path not in ("/api/get", "/api/search"):
        return None
    if "tide and tether" not in " ".join(me.words(q.get("track_name") or q.get("q") or "")):
        return None
    # (each line 8 s on, each word 2 s after the one before: enhanced LRC's "<mm:ss.xx>" before each)
    stamp = lambda t: "%02d:%05.2f" % (t // 60, t % 60)
    synced = "\n".join("[%s] %s" % (stamp(8.0 * i), " ".join("<%s>%s" % (stamp(8.0 * i + 2.0 * k), w) for k, w in enumerate(x.split()))) for i, x in enumerate(LINES))
    entry = {"id": 31188, "trackName": "Tide and Tether", "artistName": "The Testers", "albumName": "Crystal Clear", "duration": 187.0, "instrumental": False,
             "plainLyrics": "\n".join(LINES), "syncedLyrics": synced}
    h.answer(200, json.dumps(entry if path == "/api/get" else [entry]))
    return True
