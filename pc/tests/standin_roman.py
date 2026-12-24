# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Romanized lyrics' songs (src/roman.rs): five of the stand-in's songs by The Testers, given made-up words in other
# scripts. The lyric hosts are the lyrics part's stand-in's (tests/standin_lyrics.py: it answers every lyric request,
# "not found" for the songs it doesn't know), so these songs join its own tables, and it answers for them as for its own:
#   Crystal Morning   Korean, timed by the word (the open database, and the AMLL TTML DB by the first service's id)
#   Crystal Lantern   Japanese kana with kanji, timed by the line
#   Crystal Window    Russian, timed by the line
#   Crystal Letters   Greek, plain words only (no times: read along)
#   Crystal Meadow    Hindi and Punjabi, timed by the word (the open database, and the second service's packed file)
import standin_lyrics as LY

MORNING = [(1.0, "아침 햇살 창문 위에"), (4.2, "맑은 물이 흘러가요"), (7.4, "사랑해요 너를"), (10.6, "보고 싶어 매일 밤"), (13.8, "괜찮아 다 괜찮아"),
           (17.0, "Love you 사랑해"), (20.2, ""), (26.0, "밝은 별 빛나요"), (29.2, "꿈속에서 만나요"), (32.4, "아침 햇살 창문 위에")]
LANTERN = [(1.0, "あさの ひかり まどの そと"), (4.2, "きっと また あえる"), (7.4, "ちょっと まって ラーメン"), (10.6, "ありがとう 東京タワー"),
           (13.8, "コーヒー の ゆめ"), (17.0, "しゃしん に のこる きみ"), (20.2, ""), (26.0, "ずっと いっしょ に いよう"), (29.2, "きっと また あえる")]
WINDOW = [(1.0, "Утренний свет на окне"), (4.2, "Я тебя люблю"), (7.4, "Щёки горят, ёлки шумят"), (10.6, "ЖИЗНЬ — ЭТО ПЕСНЯ"),
          (13.8, "Чистая вода бежит"), (17.0, "Ты и я, и больше никого"), (20.2, ""), (26.0, "Утренний свет на окне")]
LETTERS = ["Καλημέρα ήλιε μου", "Σ' αγαπώ για πάντα", "ΘΑΛΑΣΣΑ ΚΑΙ ΦΩΣ", "Ψυχή μου, ξύπνα", "Το νερό τρέχει καθαρό", "Κάθε φως ένας δρόμος"]
MEADOW = [(1.0, "सुबह की धूप खिड़की पर"), (4.2, "मेरा इश्क़ है चाय"), (7.4, "मैं नहीं हूँ तेरे बिना"), (10.6, "ज़िंदगी में तू ही है"),
          (13.8, "प्यार दिलबर समझना"), (17.0, "ਤੇਰੇ ਬਿਨਾ ਸੱਚ ਜੱਟ"), (20.2, ""), (26.0, "अंबर रंग यहाँ"), (29.2, "हम भी हैं")]

LY.TITLES.update({"crystal morning": ("Crystal Morning", 184, MORNING), "crystal lantern": ("Crystal Lantern", 205, LANTERN), "crystal window": ("Crystal Window", 226, WINDOW),
                  "crystal letters": ("Crystal Letters", 247, None), "crystal meadow": ("Crystal Meadow", 268, MEADOW)})
LY.NETEASE.update({7102: "crystal morning"})
LY.KUGOU.update({"880114": "crystal meadow"})
_entry = LY.entry


def entry(key):  # (a song with plain words only: its own, not Glass Harbour's)
    e = _entry(key)
    if key == "crystal letters":
        e["plainLyrics"] = "\n".join(LETTERS)
    return e


LY.entry = entry


def route(h, me, host, path, q, sent, body):
    return None  # (no hosts of its own)
