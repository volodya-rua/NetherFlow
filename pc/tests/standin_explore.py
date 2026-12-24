# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's YouTube Music for Explore (read in by standin.py): its Explore page (new albums and singles, moods and
# genres, what's trending), its charts, a mood's or genre's page, their playlists (page after page, as YouTube Music
# sends them), an album's page, and a song's radio — in YouTube Music's own shapes, made from the stand-in's songs, so
# whatever is pressed plays. Only its own: FEmusic_explore, FEmusic_charts, the moods it lists, VLPLstandin…,
# MPREb_standin…, its own continuation tokens; and the radio ("next") while no tests/standin_radio.py answers it.
# One chart, "Global Top 50", never answers (a source that's down).
import json

MOODS = [("Chill", 0xFF4CAF50), ("Commute", 0xFF2196F3), ("Energy boosters", 0xFFFF9800), ("Feel good", 0xFFFFEB3B), ("Focus", 0xFF9C27B0), ("Party", 0xFFE91E63),
         ("Romance", 0xFFF44336), ("Sleep", 0xFF3F51B5), ("Pop", 0xFFFF4081), ("Hip-Hop", 0xFF795548), ("Bollywood & Indian", 0xFFFF5722), ("Electronic", 0xFF00BCD4)]
COUNTRIES = {"US": "United States", "IN": "India", "GB": "United Kingdom", "DE": "Germany", "FR": "France", "BR": "Brazil", "JP": "Japan"}
PAGE = 20  # (songs on a playlist's first page, and on each one after it)


def runs(*texts):
    return {"runs": [{"text": t} for t in texts]}


def byline(*parts):
    out = []
    for p in parts:
        out += [{"text": " • "}, {"text": p}] if out else [{"text": p}]
    return {"runs": out}


def thumb(url):
    return {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": url.replace("=w226-h226", "=w60-h60"), "width": 60}, {"url": url, "width": 226}]}}}


def pic(seed):
    return "https://lh3.googleusercontent.com/standin-%s=w226-h226-l90-rj" % seed


def mm(secs):
    return "%d:%02d" % divmod(secs, 60)


def shelf(title, items):
    return {"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": {"title": runs(title)}}, "contents": items}}


def grid(title, items):
    return {"gridRenderer": {"header": {"gridHeaderRenderer": {"title": runs(title)}}, "items": items}}


def page(sections, header=None):
    j = {"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": sections}}}}]}}}
    if header:
        j["header"] = header
    return j


def two_row(browse_id, title, sub, seed):
    return {"musicTwoRowItemRenderer": {"title": runs(title), "subtitle": sub, "navigationEndpoint": {"browseEndpoint": {"browseId": browse_id}}, "thumbnailRenderer": thumb(pic(seed))}}


def artist_of(me, s):
    return me.ARTISTS[me.ALBUMS[s[2]][1]][0]


def album_name(me, aid):
    return me.ALBUMS[aid][0].replace(" - Single", "")


def kind_of(me, aid):
    name = me.ALBUMS[aid][0]
    return "Single" if name.endswith(" - Single") else "EP" if aid == 9006 else "Album"


def playlists(me):
    """Every playlist it has: id -> (title, its songs)."""
    songs = me.SONGS
    pl = {"PLstandinTop100": ("Top 100 Songs", songs), "PLstandinVideos": ("Top 100 Music Videos", songs[::-1]), "PLstandinTrend20": ("Trending 20", songs[5:25]),
          "PLstandinPop": ("Pop Hits", [s for s in songs if me.ARTISTS[me.ALBUMS[s[2]][1]][1] in ("Pop", "Indie Pop")]),
          "PLstandinElectronic": ("Electronic Hits", [s for s in songs if me.ARTISTS[me.ALBUMS[s[2]][1]][1] == "Electronic"]),
          "PLstandinBollywood": ("Bollywood Hits", [s for s in songs if me.ARTISTS[me.ALBUMS[s[2]][1]][1] == "Bollywood"] + songs[:4])}
    for i, (mood, _) in enumerate(MOODS):
        for k, name in enumerate(["%s Hits", "%s Essentials", "%s Mix", "%s Classics", "%s for Days", "Only %s", "%s Radio"]):
            n = 8 + (i + k) % 9
            start = (i * 3 + k * 5) % len(songs)
            pl["PLstandinMood%02d%d" % (i, k)] = (name % mood, (songs[start:] + songs[:start])[:n])
    return pl


def explore(me):
    albums = [two_row("MPREb_standin%d" % aid, album_name(me, aid), byline(kind_of(me, aid), me.ARTISTS[me.ALBUMS[aid][1]][0]), "album%d" % aid)
              for aid in sorted(me.ALBUMS, key=lambda a: -me.ALBUMS[a][2])]
    moods = [{"musicNavigationButtonRenderer": {"buttonText": runs(name), "solid": {"leftStripeColor": color},
                                                "clickCommand": {"browseEndpoint": {"browseId": "FEmusic_moods_and_genres_category", "params": "ggMPOg1uXStandIn%02d" % i}}}}
             for i, (name, color) in enumerate(MOODS)]
    col = lambda r: {"musicResponsiveListItemFlexColumnRenderer": {"text": r}}
    trending = [{"musicResponsiveListItemRenderer": {"playlistItemData": {"videoId": me.vid_of(s[0])}, "flexColumns": [col(runs(s[1])), col(byline(artist_of(me, s), "%d.%dM views" % (9 - n % 9, n)))],
                                                     "thumbnail": thumb(pic("trend%d" % s[0]))}} for n, s in enumerate(me.SONGS[5:17])]
    # (YouTube Music's music videos open a video, not a page: left out)
    videos = [{"musicTwoRowItemRenderer": {"title": runs(s[1] + " (Official Video)"), "subtitle": byline(artist_of(me, s), "3M views"), "navigationEndpoint": {"watchEndpoint": {"videoId": me.vid_of(s[0])}},
                                           "thumbnailRenderer": thumb(pic("mv%d" % s[0]))}} for s in me.SONGS[:3]]
    return page([shelf("New albums & singles", albums), shelf("Moods & genres", moods), shelf("Trending", trending), shelf("New music videos", videos)])


def charts(me, country):
    pl = playlists(me)
    card = lambda pid: two_row("VL" + pid, pl[pid][0] if pid in pl else "Global Top 50", byline("Chart", "YouTube Music"), pid)
    artists = [two_row("UCstandin%d" % a, me.ARTISTS[a][0], runs("1.2M subscribers"), "artist%d" % a) for a in me.ARTISTS]
    picker = {"musicShelfRenderer": {"subheaders": [{"musicSideAlignedItemRenderer": {"startItems": [{"musicSortFilterButtonRenderer": {"title": runs(COUNTRIES.get(country, country))}}]}}], "contents": []}}
    return page([picker, shelf("Top songs", [card("PLstandinTop100"), card("PLstandinGone")]), shelf("Video charts", [card("PLstandinVideos"), card("PLstandinTrend20")]),
                 shelf("Top artists", artists), shelf("Genres", [card("PLstandinPop"), card("PLstandinElectronic"), card("PLstandinBollywood")])])


def mood_page(me, i):
    name = MOODS[i][0]
    pl = playlists(me)
    card = lambda k: two_row("VLPLstandinMood%02d%d" % (i, k), pl["PLstandinMood%02d%d" % (i, k)][0], byline("Playlist", "YouTube Music"), "mood%02d%d" % (i, k))
    return page([grid(name + " playlists", [card(k) for k in range(4)]), shelf("Community playlists", [card(k) for k in range(4, 7)])],
                {"musicHeaderRenderer": {"title": runs(name)}})


def song_item(me, s):
    col = lambda t: {"musicResponsiveListItemFlexColumnRenderer": {"text": runs(t)}}
    vid = me.vid_of(s[0])
    return {"musicResponsiveListItemRenderer": {"playlistItemData": {"videoId": vid}, "flexColumns": [col(s[1]), col(artist_of(me, s)), col(album_name(me, s[2]))],
                                                "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": runs(mm(s[3]))}}],
                                                "thumbnail": thumb("https://i.ytimg.com/vi/%s/sddefault.jpg" % vid)}}


def more(pid, at):
    return {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "xstandin:%s:%d" % (pid, at), "request": "CONTINUATION_REQUEST_TYPE_BROWSE"}}}}


def songs_from(me, pid, at):
    songs = playlists(me)[pid][1]
    items = [song_item(me, s) for s in songs[at:at + PAGE]]
    return items + ([more(pid, at + PAGE)] if at + PAGE < len(songs) else [])


def playlist(me, pid):
    title, songs = playlists(me)[pid]
    head = {"musicResponsiveHeaderRenderer": {"title": runs(title), "subtitle": byline("Playlist", "2025"), "secondSubtitle": runs("%d songs" % len(songs)), "thumbnail": thumb(pic(pid))}}
    return {"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [head]}}}}],
                                                            "secondaryContents": {"sectionListRenderer": {"contents": [{"musicPlaylistShelfRenderer": {"playlistId": pid, "contents": songs_from(me, pid, 0)}}]}}}}}


def album(me, aid):
    name, artist, year = me.ALBUMS[aid]
    items = []
    for s in [s for s in me.SONGS if s[2] == aid]:
        col = lambda t: {"musicResponsiveListItemFlexColumnRenderer": {"text": runs(t)}}
        items.append({"musicResponsiveListItemRenderer": {"playlistItemData": {"videoId": me.vid_of(s[0])}, "flexColumns": [col(s[1]), col(""), col("1.2M plays")],
                                                          "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": runs(mm(s[3]))}}]}})
    head = {"musicResponsiveHeaderRenderer": {"title": runs(album_name(me, aid)), "subtitle": byline(kind_of(me, aid), str(year)), "straplineTextOne": runs(me.ARTISTS[artist][0]),
                                              "thumbnail": thumb(pic("album%d" % aid))}}
    return {"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [head]}}}}],
                                                            "secondaryContents": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {"contents": items}}]}}}}}


def radio(me, vid):
    """A song's radio: itself first, then the songs after it in the stand-in's list, round to the start (fifteen)."""
    songs = me.SONGS
    i = next((n for n, s in enumerate(songs) if me.vid_of(s[0]) == vid), -1)
    after = (songs[i + 1:] + songs[:i])[:15] if i >= 0 else songs[:15]
    panel = lambda v, title, by, secs: {"playlistPanelVideoRenderer": {"videoId": v, "title": runs(title), "longBylineText": by, "lengthText": runs(mm(secs)),
                                                                       "thumbnail": {"thumbnails": [{"url": "https://i.ytimg.com/vi/%s/hqdefault.jpg" % v}]}}}
    first = [panel(vid, songs[i][1], byline(artist_of(me, songs[i]), album_name(me, songs[i][2]), str(me.ALBUMS[songs[i][2]][2])), songs[i][3])] if i >= 0 else []
    rest = [panel(me.vid_of(s[0]), s[1], byline(artist_of(me, s), album_name(me, s[2]), str(me.ALBUMS[s[2]][2])), s[3]) for s in after]
    return {"contents": {"singleColumnMusicWatchNextResultsRenderer": {"tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": [
        {"tabRenderer": {"content": {"musicQueueRenderer": {"content": {"playlistPanelRenderer": {"contents": first + rest}}}}}}]}}}}}


def route(h, me, host, path, q, sent, body):
    if host != "music.youtube.com":
        return None
    if path.endswith("/next"):
        if "standin_radio" in me.sys.modules or not sent.get("videoId"):
            return None
        h.answer(200, json.dumps(radio(me, sent["videoId"])))
        return True
    if not path.endswith("/browse"):
        return None
    bid, token = sent.get("browseId", ""), sent.get("continuation", "")
    if token.startswith("xstandin:"):
        _, pid, at = token.split(":")
        h.answer(200, json.dumps({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": songs_from(me, pid, int(at))}}]}))
        return True
    if bid == "FEmusic_explore":
        h.answer(200, json.dumps(explore(me)))
    elif bid == "FEmusic_charts":
        h.answer(200, json.dumps(charts(me, (sent.get("formData", {}).get("selectedValues") or ["US"])[0])))
    elif bid == "FEmusic_moods_and_genres_category" and sent.get("params", "").startswith("ggMPOg1uXStandIn"):
        h.answer(200, json.dumps(mood_page(me, int(sent["params"][-2:]))))
    elif bid == "VLPLstandinGone":
        h.answer(500, json.dumps({"error": {"code": 500, "message": "Internal error encountered."}}))
    elif bid.startswith("VLPLstandin") and bid[2:] in playlists(me):
        h.answer(200, json.dumps(playlist(me, bid[2:])))
    elif bid.startswith("MPREb_standin") and bid[13:].isdigit() and int(bid[13:]) in me.ALBUMS:
        h.answer(200, json.dumps(album(me, int(bid[13:]))))
    else:
        return None
    return True
