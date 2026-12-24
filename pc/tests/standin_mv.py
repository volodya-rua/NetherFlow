# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Extreme lyrics' music video, for the tests' stand-in (standin.py reads it in): the picture of "The Testers - Crystal
# Clear (Official Video)" (mvofficial1, on the stand-in's YouTube). It's the video smoke-mv.sh has the app make with
# Windows' own encoder (--test-video: 45 s at 1920 x 1080, 30 frames a second, each frame's number along its top), put
# beside the port file as mv.mp4; listed in that video's /player answer with the sound's streams, as YouTube lists a
# video's, and served a part at a time as the songs' are. No mv.mp4 (the other parts' runs): the video has no picture
# stream, as one whose streams can't be had.
import os, sys, time

ID, ITAG, KIND = "mvofficial1", 137, 'video/mp4; codecs="avc1.640028"'
# (Video quality 4K: a 2160-line stream of it as well, where mv-tall is beside the port file — one that won't show here:
# "broken", bytes no video is made of, or "stall", its answer 25 s in coming —: the app goes down to the 1080 one by
# itself; smoke-mv.sh)
TALL, TALL_KIND = 266, 'video/mp4; codecs="avc1.640033"'
HARBOUR = "mvharbour01"
# (an AV1 mv.mp4 — make_av1_mv.py's, for Linux, which decodes AV1 alone — listed as YouTube lists its AV1 stream)
AV1, AV1_KIND = 399, 'video/mp4; codecs="av01.0.08M.08"'


def which(data):
    return (AV1, AV1_KIND) if data and b"av01" in data[:65536] else (ITAG, KIND)
KEPT = [None, None]  # (the file as last read: its size and time, its bytes)


def picture():
    f = os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), "mv.mp4")
    try:
        st = os.stat(f)
        if KEPT[0] != (st.st_size, st.st_mtime_ns):
            with open(f, "rb") as h:
                KEPT[:] = [(st.st_size, st.st_mtime_ns), h.read()]
        return KEPT[1]
    except OSError:
        return None


def tall():
    try:
        with open(os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), "mv-tall")) as f:
            return f.read().strip()
    except OSError:
        return ""


def formats(vid, secs):
    data = picture() if vid in (ID, HARBOUR) else None
    if not data:
        return []
    big = [{"itag": TALL, "url": "https://rr1---sn-standin.googlevideo.com/videoplayback?id=%s&itag=%d" % (vid, TALL), "mimeType": TALL_KIND, "bitrate": 16000000,
            "width": 3840, "height": 2160, "fps": 30, "contentLength": str(1 << 20), "approxDurationMs": "45000"}] if vid == ID and tall() else []
    itag, kind = which(data)
    return big + [{"itag": itag, "url": "https://rr1---sn-standin.googlevideo.com/videoplayback?id=%s&itag=%d" % (vid, itag), "mimeType": kind, "bitrate": 4000000,
             "width": 1920, "height": 1080, "fps": 30, "contentLength": str(len(data)), "approxDurationMs": "45000"}]


def media(q):
    if q.get("itag") == str(TALL) and tall():
        if tall() == "stall":
            time.sleep(25)
        return (bytes(range(256)) * 4096, TALL_KIND)
    data = picture()
    itag, kind = which(data)
    return (data, kind) if data and q.get("itag") == str(itag) else None


# (the searches for official videos: Crystal Clear's first another of it whose every stream is behind a cipher, no plain
# address — passed over, and this one played; Clear Water's only one wants an age check — passed over too, none shown.
# Legal's rule, both. Glass Harbour's — a song with plain words only, no timed ones — the same picture)
def results(query):
    return {
        "the testers crystal clear official video": [("cipher0mv01", "The Testers - Crystal Clear (Official Music Video)", "The Testers", 220)],
        "the testers clear water official video": [("agegate0mv2", "The Testers - Clear Water (Official 4K Video)", "The Testers", 246)],
        "the testers glass harbour official video": [(HARBOUR, "The Testers - Glass Harbour (Official Video)", "The Testers", 201)],
    }.get(" ".join(query.lower().split()), [])


def route(h, me, host, path, q, sent, body):
    return None
