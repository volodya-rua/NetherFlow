# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's own for the left-e part (smoke-left-e.sh), read in by standin.py: a made-up podcast whose episodes are
# Ogg files, as some feeds serve theirs. "formats" finds "Open Formats Hour": its newest episode an .opus one
# (tests/tune.opus: Opus), the one before it an .ogg one (tests/tune.ogg: Vorbis) — 6 s each, nobody's — from its own
# host, in the parts asked for (Range), as a host sends them. The shape of it all is standin_shows.py's.
import json, os
import standin_shows as shows

POD = (1700901, "Open Formats Hour", "Nobody & Co", "Technology", 2, "open-formats")
EPS = [(2, "Opus", "opus", "audio/opus", "Fri, 28"), (1, "Vorbis", "ogg", "audio/ogg", "Thu, 27")]  # (newest first)
HERE = os.path.dirname(os.path.abspath(__file__))


def feed():
    slug = POD[5]
    items = "".join(f"""<item><title>Episode {k}: {what}</title><guid isPermaLink="false">{slug}-{k}</guid>
<pubDate>{day} Nov 2025 08:30:00 +0000</pubDate><itunes:duration>0:06</itunes:duration>
<enclosure url="{shows.MEDIA_AT}/{slug}/{k}.{ext}" length="{os.path.getsize(os.path.join(HERE, "tune." + ext))}" type="{kind}"/></item>""" for k, what, ext, kind, day in EPS)
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel><title>{POD[1]}</title><itunes:author>{POD[2].replace("&", "&amp;")}</itunes:author>
<description>A made-up show in open formats: nothing in it ever happened.</description>
<itunes:image href="{shows.ROOT}/{slug}.jpg"/>
{items}
</channel></rss>"""


def route(h, me, host, path, q, sent, body):
    if host == "itunes.apple.com" and q.get("media") == "podcast":
        if path == "/search" and "formats" in me.words(q.get("term", "")):
            return h.answer(200, json.dumps({"resultCount": 1, "results": [shows.pod_json(POD)]})) or True
        if path == "/lookup" and str(POD[0]) in q.get("id", "").split(","):
            return h.answer(200, json.dumps({"resultCount": 1, "results": [shows.pod_json(POD)]})) or True
        return None
    if host == "feeds.standin.example" and path == "/%s.xml" % POD[5]:
        return h.answer(200, feed(), "application/rss+xml; charset=utf-8") or True
    if host == "media.standin.example" and path.startswith("/%s/" % POD[5]):
        ext = path.rsplit(".", 1)[-1]
        if ext in ("opus", "ogg"):
            return shows.ranged(h, open(os.path.join(HERE, "tune." + ext), "rb").read(), "audio/ogg") or True
    return None
