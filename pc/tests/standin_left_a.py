# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's answers for the left-a part's runs (smoke-left-a.sh):
#   - a music video's own link: YouTube Music's "next" for it says what it is, a music video (OMV) of "Crystal Clear",
#     so the app plays the song's album recording instead (bridge.rs: shared_song);
#   - covers from image servers that aren't well (screen.rs: ask_cover): yt3 says "too many" (429), yt4 hasn't got the
#     size asked for (404), yt5 doesn't answer its first five times (the page's four, the warm-up's one) and then does
#     (the internet back).
import standin_radio

MUSIC_VIDEO = "omv00001001"
UNANSWERED = [0]


def route(h, me, host, path, q, sent, body):
    if host in ("yt3.ggpht.com", "yt4.ggpht.com"):
        h.answer(429 if host == "yt3.ggpht.com" else 404, "")
        return True
    if host == "yt5.ggpht.com":
        UNANSWERED[0] += 1
        if UNANSWERED[0] <= 5:
            h.close_connection = True  # (no answer: the connection closed with nothing said)
            return True
        h.answer(200, me.picture(path), "image/png")
        return True
    vid = sent.get("videoId", "")
    if host != "music.youtube.com" or not path.endswith("/next") or vid != MUSIC_VIDEO:
        return None
    item = standin_radio.item(vid, "Crystal Clear (Official Video)", "The Testers", ["1.2M views", "34K likes"], 218, "MUSIC_VIDEO_TYPE_OMV")
    panel = {"playlistPanelRenderer": {"title": "Mix", "contents": [item], "playlistId": "RDAMVM" + vid, "isInfinite": True}}
    tabs = [{"tabRenderer": {"title": "Up next", "content": {"musicQueueRenderer": {"content": panel}}}}]
    h.answer(200, me.json.dumps({"contents": {"singleColumnMusicWatchNextResultsRenderer": {"tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": tabs}}}}}))
    return True
