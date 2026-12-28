# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's podcasts, audiobooks and live concerts (shows.rs), read in by standin.py: Apple's podcast directory
# (its search, its lookup by id, its top chart), each show's own feed and its episodes, and the Internet Archive —
# LibriVox's audiobooks and the Live Music Archive's concerts: its search, an item's files, the files themselves and
# its pictures. Made-up shows, books and concerts only, in the shapes the real ones answer in. Their sound is tune.mp3:
# the stand-in's 100-second tune as an MP3, as most feeds and the Archive serve theirs (made once, beside it, by
#   python -c "import standin; open('tune.wav', 'wb').write(standin.tune(100, 44100))"
#   ffmpeg -v error -y -i tune.wav -ac 1 -c:a libmp3lame -b:a 64k tune.mp3
# ), in the parts asked for (Range), as a host does.
#
# What it knows: "made-up" finds two shows, "Made-up show" first (12 episodes, the newest first); the top chart has
# six; "voyage" finds a book in six chapters; "stand-ins" finds two concerts, the second kept for streaming only.
import json, os

ROOT = "https://feeds.standin.example"
MEDIA_AT = "https://media.standin.example"
PODS = [  # (Apple's id, name, by, genre, episodes, its feed's name)
    (1700001, "Made-up show", "Nobody & Co", "Society & Culture", 12, "made-up-show"),
    (1700002, "Made-up News", "Daily Nothing", "News", 9, "made-up-news"),
    (1700003, "The Stand-in Hour", "Pretend Radio", "Comedy", 5, "stand-in-hour"),
    (1700004, "Quiet Facts", "A. Narrator", "Education", 8, "quiet-facts"),
    (1700005, "Tests in the Wild", "QA Weekly", "Technology", 3, "tests-in-the-wild"),
    (1700006, "Night Shift Stories", "Owl Media", "Fiction", 6, "night-shift"),
]
TOPICS = ["Beginnings", "The long way round", "Small hours", "What the river said", "Lists", "Odd jobs", "The quiet part", "Weather", "Neighbours", "Echoes", "Last orders", "Endings"]
DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
BOOKS = [  # (identifier, title, author, chapters)
    ("madeup_voyage_1901_librivox", "The Made-up Voyage", "Anne Author", 6),
    ("stand_in_tales_librivox", "Stand-in Tales", "Ben Writer", 4),
    ("quiet_poems_vol1_librivox", "Quiet Poems, Volume 1", "Cleo Poet", 3),
    ("collection_madeup_short_works_001_librivox", "Short Works Collection 001", "Various", 5),  # (a collection: never shown)
    ("madeup_voyage_1901_m4b", "The Made-up Voyage (M4B)", "Anne Author", 1),  # (its one-file copy: never shown)
]
LIVES = [  # (identifier, band, date, venue, place, songs, licence, kept for streaming only)
    ("standins2001-06-15.sbd.flac16", "The Stand-ins", "2001-06-15", "Pretend Hall", "Nowhere, NY", 5, "https://creativecommons.org/licenses/by-nc-sa/4.0/", False),
    ("standins2003-09-20.aud.shnf", "The Stand-ins", "2003-09-20", "The Made-up Ballroom", "Somewhere, CA", 4, "", True),
    ("testers1999-12-31.sbd.vbr", "The Testers", "1999-12-31", "Fake Arena", "Anytown, TX", 3, "", False),
]
SONGS = ["Opening Jam", "Tide and Tether", "Long Way Down", "Crowd Song", "Encore: Goodnight"]


def pod_json(p):
    pid, name, by, genre, n, slug = p
    art = "https://is1-ssl.mzstatic.com/image/thumb/Podcasts/%d/%%dx%%dbb.jpg" % pid
    return {"wrapperType": "track", "kind": "podcast", "collectionId": pid, "trackId": pid, "artistName": by, "collectionName": name, "trackName": name,
            "feedUrl": "%s/%s.xml" % (ROOT, slug), "artworkUrl30": art % (30, 30), "artworkUrl100": art % (100, 100), "artworkUrl600": art % (600, 600),
            "primaryGenreName": genre, "trackCount": n, "country": "USA"}


def feed(p):
    pid, name, by, genre, n, slug = p
    media = MEDIA_AT.replace("media.", "media2.") if slug == "stand-in-hour" else MEDIA_AT  # (one show's sound on a host of its own)
    items = []
    for i in range(n):
        k = n - i  # (the newest first: the first item is the last episode)
        day = 28 - i * 2
        dur = "2:00:00" if os.environ.get("STANDIN_EPISODE") else ["1:40", "100", "00:01:40"][k % 3]
        items.append(f"""<item><title>Episode {k}: {TOPICS[(k - 1) % len(TOPICS)]}</title><guid isPermaLink="false">{slug}-{k}</guid>
<pubDate>{DAYS[day % 7]}, {day:02d} Nov 2025 0{k % 10}:30:00 +0000</pubDate><itunes:duration>{dur}</itunes:duration>
<description><![CDATA[<p>What happens in episode {k} &amp; why it matters.</p>]]></description>
<enclosure url="{media}/{slug}/{k}.mp3" length="801234" type="audio/mpeg"/></item>""")
    # (one that isn't sound — a video's — and one with no address: neither is an episode it can play)
    items.append(f'<item><title>A video</title><guid>{slug}-video</guid><enclosure url="{MEDIA_AT}/{slug}/video.mp4" type="video/mp4"/></item><item><title>Show notes only</title></item>')
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:content="http://purl.org/rss/1.0/modules/content/">
<channel><title>{name.replace("&", "&amp;")}</title><itunes:author>{by.replace("&", "&amp;")}</itunes:author>
<description>&lt;p&gt;A made-up show about {genre.lower().replace("&", "&amp;amp;")}: nothing in it ever happened. New every week.&lt;/p&gt;</description>
<itunes:image href="{ROOT}/{slug}.jpg"/><image><url>{ROOT}/{slug}-small.jpg</url></image>
{"".join(items)}
</channel></rss>"""


def words_in(q):
    # (an advancedsearch's own words: what's inside title:( ) or creator:( ))
    out = []
    for key in ("title:(", "creator:("):
        at = q.find(key)
        if at >= 0:
            out = q[at + len(key):q.find(")", at)].lower().split()
    return out


def search(me, q, rows):
    want = words_in(q)
    if "collection:librivoxaudio" in q:
        found = [b for b in BOOKS if all(me.has(b[1] + " " + b[2], w) for w in want)]
        docs = [{"identifier": b[0], "title": b[1], "creator": b[2]} for b in found]
    else:
        found = [c for c in LIVES if all(me.has(c[1], w) for w in want)]
        docs = [{"identifier": c[0], "creator": c[1], "date": c[2] + "T00:00:00Z", "venue": c[3], "coverage": c[4]} for c in found]
    return {"responseHeader": {"status": 0, "QTime": 3, "params": {"query": q, "rows": str(rows)}}, "response": {"numFound": len(docs), "start": 0, "docs": docs[:rows]}}


def item(ident):
    b = next((b for b in BOOKS if b[0] == ident), None)
    if b:
        files = []
        for k in range(b[3], 0, -1):  # (in no order: as the Archive lists them)
            base = "%s_%02d_author" % (b[0].split("_")[0], k)
            files.append({"name": base + "_64kb.mp3", "format": "64Kbps MP3", "length": ["100.08", "01:40", "1:40"][k % 3], "track": "%d/%d" % (k, b[3]), "title": "Chapter %d: %s" % (k, TOPICS[k % len(TOPICS)])})
            files.append({"name": base + ".mp3", "format": "VBR MP3", "length": "100.08", "track": str(k), "title": "Chapter %d (128 kbps)" % k})
        files += [{"name": "cover_thumb.jpg", "format": "JPEG Thumb"}, {"name": "madeup_cover.jpg", "format": "JPEG"}, {"name": "__ia_thumb.jpg", "format": "Item Tile"}]
        return {"created": 1700000000, "metadata": {"identifier": b[0], "mediatype": "audio", "collection": ["librivoxaudio"], "title": b[1], "creator": b[2],
                "description": "<p>A made-up book, read by made-up volunteers. <b>Nobody</b> wrote it.</p>", "licenseurl": "http://creativecommons.org/publicdomain/mark/1.0/"}, "files": files}
    c = next((c for c in LIVES if c[0] == ident), None)
    if c:
        files = [{"name": "%s.flac" % c[0], "format": "Flac"}]
        for k in range(1, c[5] + 1):
            files.append({"name": "%st%02d.mp3" % (c[0].split(".")[0], k), "format": "VBR MP3", "length": "100.10", "track": "%02d" % k, "title": SONGS[(k - 1) % len(SONGS)]})
        files.append({"name": "%st99.mp3" % c[0].split(".")[0], "format": "VBR MP3", "length": "100.10", "track": "99", "title": "Soundcheck", "private": "true"})  # (kept back: never listed)
        meta = {"identifier": c[0], "mediatype": "etree", "collection": ["etree", "LiveMusicArchive"], "creator": c[1], "date": c[2], "venue": c[3], "coverage": c[4],
                "description": "Set 1: made-up songs. Taped by a pretend fan from the pretend balcony."}
        if c[6]:
            meta["licenseurl"] = c[6]
        if c[7]:
            meta["access-restricted-item"] = "true"
        return {"created": 1700000000, "metadata": meta, "files": files}
    return {}


def ranged(h, data, kind):
    # (a file the way a host sends one: the part asked for, or all of it)
    rng = h.headers.get("Range", "")
    if rng.startswith("bytes="):
        a, _, b = rng[6:].partition("-")
        a = int(a or 0)
        b = min(int(b), len(data) - 1) if b else len(data) - 1
        if a >= len(data):
            return h.answer(416, b"", kind, [("Content-Range", "bytes */%d" % len(data))])
        return h.answer(206, data[a:b + 1], kind, [("Content-Range", "bytes %d-%d/%d" % (a, b, len(data))), ("Accept-Ranges", "bytes")])
    return h.answer(200, data, kind, [("Accept-Ranges", "bytes")])


TUNE = []
MANY = []


def tune(me):
    if not TUNE:
        f = os.environ.get("STANDIN_EPISODE") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "tune.mp3")  # (STANDIN_EPISODE=<file>, two hours long: every episode is this one)
        TUNE.append(open(f, "rb").read() if os.path.exists(f) else me.MEDIA[sorted(me.MEDIA)[0]][0])
    return TUNE[0]


def route(h, me, host, path, q, sent, body):
    if host == "itunes.apple.com" and path == "/search" and q.get("media") == "podcast":
        found = [pod_json(p) for p in PODS if all(me.has(p[1], w) for w in me.words(q.get("term", "")))]
        return h.answer(200, json.dumps({"resultCount": len(found), "results": found[:int(q.get("limit", 50))]})) or True
    if host == "itunes.apple.com" and path == "/lookup" and q.get("media") == "podcast":
        ids = [int(x) for x in q.get("id", "").split(",") if x.isdigit()]
        found = [pod_json(p) for p in PODS if p[0] in ids]
        return h.answer(200, json.dumps({"resultCount": len(found), "results": found})) or True
    if host == "itunes.apple.com" and path.endswith("/rss/toppodcasts/limit=50/json"):
        entry = [{"im:name": {"label": p[1]}, "id": {"label": "https://podcasts.apple.com/podcast/id%d" % p[0], "attributes": {"im:id": str(p[0])}}} for p in PODS]
        return h.answer(200, json.dumps({"feed": {"author": {"name": {"label": "iTunes Store"}}, "entry": entry}})) or True
    if host == "feeds.standin.example":
        name = path.lstrip("/")
        p = next((p for p in PODS if name == p[5] + ".xml"), None)
        if p:
            return h.answer(200, feed(p), "application/rss+xml; charset=utf-8") or True
        if name.endswith(".jpg"):
            return h.answer(200, me.picture(name), "image/png") or True
        return h.answer(404, "<html><body>Not found</body></html>", "text/html") or True
    if host in ("media.standin.example", "media2.standin.example"):
        # (ep-429 beside the port file, "<n> <seconds>": the first host's asks are "too many requests" till there have been n of
        # them, come back in so many seconds — if it says)
        n, _, secs = me.knob("ep-429", str).partition(" ")
        if not n:
            MANY.clear()  # (counted afresh for the next part's runs)
        if host == "media.standin.example" and len(MANY) < int(n or 0):
            MANY.append(path)
            return h.answer(429, b"", "text/plain", [("Retry-After", secs)] if secs else ()) or True
        return ranged(h, tune(me), "audio/mpeg") or True
    if host == "archive.org":
        if path == "/advancedsearch.php":
            return h.answer(200, json.dumps(search(me, q.get("q", ""), int(q.get("rows", "50"))))) or True
        if path.startswith("/metadata/"):
            return h.answer(200, json.dumps(item(path[len("/metadata/"):]))) or True
        if path.startswith("/services/img/"):
            return h.answer(200, me.picture(path), "image/png") or True
        if path.startswith("/download/"):
            if path.endswith(".mp3"):
                return ranged(h, tune(me), "audio/mpeg") or True
            return h.answer(200, me.picture(path), "image/png") or True
    return None
