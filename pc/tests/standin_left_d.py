# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's answers for the left-d part's runs (smoke-left-d.sh): the lyrics a music video's page lists (lyrics.rs,
# lyrics/fetch.rs: for_video). YouTube Music's "next" for an upload, asked with no playlist (the lyrics' own question, not
# a radio's), names its lyrics tab; that tab asked as the music app gives the timed lines and who provides them, asked as
# anything else only the plain words.
#   Midnight Circuit   timed there, and nowhere else
#   Crystal Parade     timed there 3 s later than the open database's own lines, which were timed to a recording 3.8 s
#                      shorter than the upload that plays (its 219 s)
import json

import standin_lyrics as LY

CIRCUIT = [(5.0, "Wires humming in the dark"), (9.0, "Every signal finds its mark"), (13.0, "♪"), (17.0, "Midnight circuit, round and round"), (21.0, ""),
           (25.0, "Lights are running underground"), (29.0, "Midnight circuit, hold me near"), (33.0, "Every pulse is ringing clear")]
PARADE = [(8.0 + 4 * i, x) for i, x in enumerate(["Drums are rolling down the street", "Every window keeps the beat", "Crystal parade, crystal parade", "Colours falling where we played",
                                                   "Ribbons spinning in the light", "Hold the music through the night", "Crystal parade, crystal parade", "Every promise that we made"])]
LISTED = {"vid00001008": CIRCUIT, "vid00001107": [(t + 3.0, x) for t, x in PARADE]}
TAB = "MPLYt_standin_"


def parade():
    return {"id": 41107, "trackName": "Crystal Parade", "artistName": "Neon & the 808s", "albumName": "Crystal Nights", "duration": 215.2, "instrumental": False,
            "plainLyrics": "\n".join(x for _, x in PARADE), "syncedLyrics": LY.lrc(PARADE)}


def route(h, me, host, path, q, sent, body):
    if host == "music.youtube.com" and path.endswith("/next") and "playlistId" not in sent and sent.get("videoId") in LISTED:
        tab = {"browseEndpoint": {"browseId": TAB + sent["videoId"], "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_TRACK_LYRICS"}}}}
        tabs = [{"tabRenderer": {"title": "Up next"}}, {"tabRenderer": {"title": "Lyrics", "endpoint": tab}}, {"tabRenderer": {"title": "Related"}}]
        h.answer(200, json.dumps({"contents": {"singleColumnMusicWatchNextResultsRenderer": {"tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": tabs}}}}}))
        return True
    if host == "music.youtube.com" and path.endswith("/browse") and sent.get("browseId", "").startswith(TAB):
        lines = LISTED.get(sent["browseId"][len(TAB):], [])
        app = sent.get("context", {}).get("client", {}).get("clientName") == "ANDROID_MUSIC" and h.headers.get("User-Agent", "").startswith("com.google.android.apps.youtube.music/")
        if app:
            timed = [{"lyricLine": x, "cueRange": {"startTimeMilliseconds": str(int(t * 1000)), "endTimeMilliseconds": str(int(t * 1000) + 3500), "metadata": {"id": str(i)}}} for i, (t, x) in enumerate(lines)]
            model = {"timedLyricsModel": {"lyricsData": {"timedLyricsData": timed, "sourceMessage": "Source: LyricFind"}}}
            h.answer(200, json.dumps({"contents": {"elementRenderer": {"newElement": {"type": {"componentType": {"model": model}}}}}}))
        else:
            plain = "\n".join(x for _, x in lines if x and x != "♪")
            shelf = {"musicDescriptionShelfRenderer": {"description": {"runs": [{"text": plain}]}, "footer": {"runs": [{"text": "Source: LyricFind"}]}}}
            h.answer(200, json.dumps({"contents": {"sectionListRenderer": {"contents": [shelf]}}}))
        return True
    # (the open database: Crystal Parade's entry, timed to 215.2 s — not the 219 s asked for, so found by its search)
    if host == "lrclib.net" and "crystal parade" in LY.low(q.get("track_name") or q.get("q")):
        if path == "/api/get":
            h.answer(404, json.dumps({"code": 404, "name": "TrackNotFound", "message": "Failed to find specified track"}))
        else:
            h.answer(200, json.dumps([parade()]))
        return True
    return None
