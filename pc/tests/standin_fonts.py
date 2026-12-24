# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The fonts part's stand-in (src/fonts.rs): the open lyrics database answering for the stand-in's Hindi song, नया गीत by
# परीक्षक, with made-up timed lines in every script the lyrics have faces for — one line each, three seconds apart —, a
# line that mixes Hindi into English and one in Hindi, Tamil and English, then English. standin.py reads this file in
# (route() is asked about every request it doesn't know); everything else is left to the lyrics part's stand-in.
import json

TITLE, ARTIST = "नया गीत", "परीक्षक"
LINES = [
    (2.0, "तेरी आँखों में सपने हैं"),  # Devanagari (Hindi)
    (5.0, "আমার মন গান গায়"),  # Bengali
    (8.0, "ਮੇਰਾ ਦਿਲ ਗਾਉਂਦਾ ਹੈ"),  # Gurmukhi (Punjabi)
    (11.0, "મારું હૃદય ગાય છે"),  # Gujarati
    (14.0, "ମୋ ହୃଦୟ ଗୀତ ଗାଏ"),  # Odia
    (17.0, "என் இதயம் பாடுகிறது"),  # Tamil
    (20.0, "నా హృదయం పాడుతోంది"),  # Telugu
    (23.0, "ನನ್ನ ಹೃದಯ ಹಾಡುತ್ತಿದೆ"),  # Kannada
    (26.0, "എന്റെ ഹൃദയം പാടുന്നു"),  # Malayalam
    (29.0, "මගේ හදවත ගී ගයයි"),  # Sinhala
    (32.0, "قلبي يغني الليلة"),  # Arabic
    (35.0, "میرا دل گاتا ہے"),  # Urdu
    (38.0, "Hello दुनिया, I love you"),  # English and Hindi
    (41.0, "नमस्ते வணக்கம் hello"),  # Hindi, Tamil and English
    (44.0, "Morning light on the window pane"),
    (47.0, "Every color running clear again"),
]


def lrc(lines):
    return "\n".join("[%02d:%05.2f] %s" % (t // 60, t % 60, x) for t, x in lines)


def entry():
    return {"id": 41275, "trackName": TITLE, "artistName": ARTIST, "albumName": TITLE, "duration": 275.0, "instrumental": False,
            "plainLyrics": "\n".join(x for _, x in LINES), "syncedLyrics": lrc(LINES)}


def route(h, me, host, path, q, sent, body):
    if host != "lrclib.net":
        return None
    if path == "/api/get" and q.get("track_name") == TITLE:
        return h.answer(200, json.dumps(entry())) or True
    if path == "/api/search" and TITLE in (q.get("q") or q.get("track_name") or ""):
        return h.answer(200, json.dumps([entry()])) or True
    return None
