# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's answers for Autoplay and a song's radio (radio.rs): YouTube Music's "next" for a song, in its real shape —
# the song itself first (with its year), then the songs its radio would play after it, from the stand-in's own songs
# (their uploads are vid_of(song): what Autoplay adds really plays), and a music video among them, as real radios have.
# A song's radio starts after it in the stand-in's list and goes round, so the radios of songs near each other share most
# of their songs, as real ones do.


def item(vid, title, by, meta, secs, kind="MUSIC_VIDEO_TYPE_ATV"):
    runs = [{"text": by}] + [r for m in meta for r in ({"text": " • "}, {"text": m})]
    thumbs = [{"url": "https://lh3.googleusercontent.com/%s=w%d-h%d-l90-rj" % (vid, n, n), "width": n, "height": n} for n in (60, 120, 180, 226)]
    return {"playlistPanelVideoRenderer": {"title": {"runs": [{"text": title}]}, "longBylineText": {"runs": runs}, "shortBylineText": {"runs": [{"text": by}]}, "thumbnail": {"thumbnails": thumbs},
                                           "lengthText": {"runs": [{"text": "%d:%02d" % divmod(secs, 60)}]}, "videoId": vid,
                                           "navigationEndpoint": {"watchEndpoint": {"videoId": vid, "playlistId": "RDAMVM", "params": "OAHyAQIIAQ%3D%3D",
                                                                                    "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"hasPersistentPlaylistPanel": True, "musicVideoType": kind}}}}}}


def radio(me, vid):
    songs = [s for s in me.SONGS if not me.vid_of(s[0]).startswith(("gone", "agegate"))]  # (uploads that play)
    at = next((i for i, s in enumerate(songs) if me.vid_of(s[0]) == vid), 0)
    of = lambda s: item(me.vid_of(s[0]), s[1], me.ARTISTS[me.ALBUMS[s[2]][1]][0], [me.ALBUMS[s[2]][0], str(me.ALBUMS[s[2]][2])], s[3])
    out = [of(songs[(at + k) % len(songs)]) for k in range(16)]  # (the song itself first)
    v = me.YT[0]  # (a music video: its views where an album's name would be, and no year)
    out.insert(4, item(v[0], v[1], v[2], ["1.2M views", "34K likes"], v[3], "MUSIC_VIDEO_TYPE_OMV"))
    return out


def route(h, me, host, path, q, sent, body):
    if host != "music.youtube.com" or not path.endswith("/next"):
        return None
    vid = sent.get("videoId", "")
    panel = {"playlistPanelRenderer": {"title": "Mix", "contents": radio(me, vid), "playlistId": "RDAMVM" + vid, "isInfinite": True}}
    tabs = [{"tabRenderer": {"title": "Up next", "content": {"musicQueueRenderer": {"content": panel}}}}, {"tabRenderer": {"title": "Lyrics", "unselectable": True}}, {"tabRenderer": {"title": "Related"}}]
    h.answer(200, me.json.dumps({"contents": {"singleColumnMusicWatchNextResultsRenderer": {"tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": tabs}}}}}))
    return True
