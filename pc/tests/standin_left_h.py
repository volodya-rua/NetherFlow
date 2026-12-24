# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The left-h part's stand-in: the open lyrics database answering for two of the stand-in's songs by Neon & the 808s with
# made-up words read right to left, lines long enough to need two rows:
#   Crystal Static   Arabic and Urdu, timed by the line (the cover view's line under the song's name)
#   Crystal Signal   Arabic and Urdu, plain words only (no times: the sheet to read along)
# standin.py reads this file in (route() is asked about every request it doesn't know); every other song is left to the
# lyrics part's stand-in.
import json

STATIC = [(2.0, "قلبي يغني الليلة تحت ضوء القمر"), (5.0, "يا حبيبي تعال نرقص معا حتى يطلع الصباح على أنغام الموسيقى التي تملأ الشوارع بالفرح والضياء"),
          (8.0, "كل النجوم تضيء الطريق إلى بيتنا الصغير"), (11.0, "میرا دل گاتا ہے ہر رات تیرے لیے یہ گیت اور چاند سنتا ہے خاموشی سے ہماری کہانی"),
          (14.0, "الموسيقى في دمي والحب في عيوني"), (17.0, "Morning light on the window pane")]
SIGNAL = ["قلبي يغني الليلة تحت ضوء القمر الجميل ويحمل الأغاني القديمة إلى كل البيوت في المدينة النائمة حتى يطلع الفجر",
          "يا حبيبي تعال نرقص معا حتى يطلع الصباح على أنغام الموسيقى التي تملأ الشوارع بالفرح والضياء",
          "كل النجوم تضيء الطريق",
          "میرا دل گاتا ہے ہر رات تیرے لیے یہ گیت اور چاند سنتا ہے خاموشی سے ہماری کہانی ہر رات"]
SONGS = {"Crystal Static": (198, STATIC), "Crystal Signal": (261, None)}


def lrc(lines):
    return "\n".join("[%02d:%05.2f] %s" % (t // 60, t % 60, x) for t, x in lines)


def entry(title):
    secs, lines = SONGS[title]
    return {"id": 52000 + secs, "trackName": title, "artistName": "Neon & the 808s", "albumName": "Crystal Nights", "duration": float(secs), "instrumental": False,
            "plainLyrics": "\n".join(SIGNAL) if lines is None else "\n".join(x for _, x in lines), "syncedLyrics": None if lines is None else lrc(lines)}


def route(h, me, host, path, q, sent, body):
    if host != "lrclib.net":
        return None
    if path == "/api/get" and q.get("track_name") in SONGS:
        return h.answer(200, json.dumps(entry(q["track_name"]))) or True
    if path == "/api/search":
        found = [entry(t) for t in SONGS if t in (q.get("q") or q.get("track_name") or "")]
        if found:
            return h.answer(200, json.dumps(found)) or True
    return None
