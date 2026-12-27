# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's answers for Import (bridge.rs): each service's public playlist pages and its web player's own
# questions, in the shapes the real ones answer in (as bridgethemusic.js reads them), with made-up lists:
#   "Road songs"   30 songs — the first ten the stand-in's own (Crystal Clear by The Testers first: they really play),
#                  the rest made up — on Spotify (roadsongs…), YouTube Music (PLroadsongs), Apple Music (pl.u-roadsongs)
#   "Long road"    over 100, to page through: Spotify 130 (its embed's 100, the rest by its web player's question),
#                  YouTube Music 650 (100 a page: a first 100, then 500, then all — PLslowroad: the same, its pages
#                  after the first slow), Apple Music 130 (its page's 100, the rest by its web player's API)
#   "Huge road"    260 songs on Spotify (hugeroad…): twenty looked up at once, the rest one at a time, slowly
#   "Mixed road"   123 on Spotify (mixedroad…): one of them there twice, a file of the listener's own, one Spotify has no
#                  more, and a podcast's episode
#   "Gone road"    33 on YouTube Music (PLgoneroad): three of them deleted — counted, not shown
#   "First home"   263 on Spotify (firsthome…), "Second home" 129 (secondhome…): standin_many.py's catalogue
#   "Big road N"   N songs, any number of them, on Spotify (bigroad<N>xxx…, 22 letters), YouTube Music (PLbigroad<N>) and
#                  Apple Music (pl.u-bigroad<N>): each row as heavy as the real one's, packed as the real hosts pack
#                  them, and with STANDIN_REAL=1 as long in coming — to time a long import
#   an album (Crystal Clear, on each), a song (Spotify's track), Spotify's short links (spotify.link/road, /song; /slowroad
#   and /slowsong a moment later)
import gzip
import json
import re
import time

import standin_many

SPOT = {"roadsongs0000000000000": "road", "longroad00000000000000": "long", "hugeroad00000000000000": "huge", "mixedroad0000000000000": "mixed"}  # (Spotify's ids: 22 letters and digits)
QUERY = "5c94045b048151be305a86df3e5c339309cbe07082e2f7975dbf14b055b06e6b"  # (the id of the question Spotify's web player lists a playlist with: read.rs's KNOWN)
PASS = "eyJhbGciOiJFUzI1NiJ9.eyJpc3MiOiJTdGFuZEluIn0.c3RhbmQtaW4"  # (Apple's web player's pass, in its script)
SPOT.update(firsthome0000000000000="First home", secondhome000000000000="Second home")


def big(sid):  # ("Big road N"'s name, by its id on any of them; None: not one)
    m = re.fullmatch(r"(?:PL|pl[.]u-|)bigroad([0-9]+)x*", sid)
    return m and "Big road " + m[1]


def more(size):  # (what else a real row holds — menus, buttons, addresses —, about so many bytes of it: "more<size>", its words put in as the page is packed)
    if size not in MORE:
        MORE[size] = json.dumps([{"runs": [{"text": "Go to artist", "bold": True}], "icon": {"iconType": "ARTIST"}, "clickTrackingParams": "CAEQ8e4EGAEiEwiA%06d" % k, "at": [k, 2, 3]} for k in range(size // 160)])
    return "more%d" % size


MORE = {}


def packed(me, h, text, kind="application/json; charset=utf-8", n=0, since=0):  # (packed, as the real hosts send it; a page of n songs asked at `since`: each as long in coming as it was from the real ones)
    for size, words in list(MORE.items()):
        text = text.replace('"more%d"' % size, words)
    text = gzip.compress(text.encode("utf-8"), 1)
    if me.REAL and n:
        time.sleep(max(0, since + 0.0015 * n - time.time()))
    h.answer(200, text, kind, [("Content-Encoding", "gzip")])
    return True


def songs(me, which):
    # (title, artist, album, seconds, its upload, its Apple id): the stand-in's own that play, then made-up ones
    if which.startswith("Big road"):
        return [("Big Mile %d" % i, "Band %d" % (i % 400), "Album %d" % (i % 900), 150 + i % 200, "big%08d" % i, 3000000 + i) for i in range(1, int(which[9:]) + 1)]
    if which.endswith("home"):
        return standin_many.home(which)
    own = [s for s in me.SONGS if s[0] not in (1010, 1011)]
    real = lambda s: (s[1], me.ARTISTS[me.ALBUMS[s[2]][1]][0], me.ALBUMS[s[2]][0], s[3], me.vid_of(s[0]), s[0])
    if which == "road":
        return [real(s) for s in own[:10]] + [("Road Song %d" % i, "The Wanderers", "Highway", 180 + i, "road%07d" % i, 7000 + i) for i in range(11, 31)]
    if which == "album":
        return [real(s) for s in own if s[2] == 9001]
    if which == "mixed":  # (its fourth a file of the listener's own, its eleventh the first again, two that are no song)
        out = [("Mixed Mile %d" % i, "The Wanderers", "Highway", 150 + i % 90, "", 0) for i in range(1, 122)]
        out[0] = real(own[0])
        out[3] = ("Home Tape", "My Band", "My files", 61, "", "local")
        out[10] = out[0]
        out[20:20] = [("", "", "", 0, "", "gone")]
        out[30:30] = [("Daily Talk", "A Show", "", 1800, "", "talk")]
        return out
    n = {"spotify": 130, "apple": 130, "youtube": 650, "huge": 260}[which]
    name = "Night Mile %d" if which in ("spotify", "huge") else "Long Road %d"  # (Spotify's songs its own: a song the library has already isn't left waiting)
    return [real(own[0])] + [(name % i, "The Wanderers", "Highway", 150 + i % 90, "long%07d" % i, 8000 + i) for i in range(2, n + 1)]


def ytm(term):  # (YouTube Music's own entry for one of Spotify's made-up songs, by its number)
    n = next((int(w) for w in term.split() if w.isdigit()), 0)
    return [("mile%07d" % n, "Night Mile %d" % n, "The Wanderers", "Highway", 150 + n % 90)] if "night mile" in term.lower() else []


def html(h, text):
    h.answer(200, text, "text/html; charset=utf-8")
    return True


def spotify_embed(me, h, kind, sid):
    which = SPOT.get(sid) or big(sid) if kind == "playlist" else "album" if sid == "roadalbum0000000000000" else None
    if kind == "track" and sid == "crystalclear0000000000":
        entity = {"type": "track", "name": "Crystal Clear", "artists": [{"name": "The Testers"}], "duration": 215000,
                  "visualIdentity": {"image": [{"maxWidth": 300, "url": "https://image-cdn-ak.spotifycdn.com/image/ab67616d00001e02c0ffee"}, {"maxWidth": 640, "url": "https://image-cdn-ak.spotifycdn.com/image/ab67616d0000b273c0ffee"}]}}
    elif which:
        lst = songs(me, "spotify" if which == "long" else which)
        name = {"road": "Road songs", "long": "Long road", "huge": "Huge road", "mixed": "Mixed road", "album": "Crystal Clear"}.get(which, which)
        entity = {"type": kind, "name": name, "trackList": [{"title": s[0], "subtitle": s[1], "duration": s[3] * 1000, "entityType": "episode" if s[5] == "talk" else "track", **({"more": more(300)} if big(sid) else {})} for s in lst[:100]]}
    else:
        return html(h, "<html><body>Page not found</body></html>")  # (a private list: no data in its page)
    data = {"props": {"pageProps": {"state": {"data": {"entity": entity}, "settings": {"session": {"accessToken": "standin-anon-pass"}}}}}}
    return packed(me, h, '<html><body><script id="__NEXT_DATA__" type="application/json">' + json.dumps(data) + "</script></body></html>", "text/html; charset=utf-8")


def spotify_contents(me, h, sent):
    v, now = sent.get("variables", {}), time.time()
    if h.headers.get("Authorization") != "Bearer standin-anon-pass" or sent.get("extensions", {}).get("persistedQuery", {}).get("sha256Hash") != QUERY:
        return h.answer(200, json.dumps({"errors": [{"message": "PersistedQueryNotFound"}]})) or True
    which = SPOT.get(v.get("uri", "").removeprefix("spotify:playlist:")) or big(v.get("uri", "").removeprefix("spotify:playlist:"))
    # ("Road songs": no answer for it — its embed's rows are all of it then, and its covers come from Apple's catalogue)
    lst = songs(me, "spotify" if which == "long" else which) if which not in (None, "road") else []
    at, n = int(v.get("offset", 0)), int(v.get("limit", 100))
    items = [{"itemV2": {"data": {"__typename": "Track", "name": s[0], "artists": {"items": [{"profile": {"name": s[1]}}]}, "trackDuration": {"totalMilliseconds": s[3] * 1000},
              "albumOfTrack": {"name": s[2], "coverArt": {"sources": [{"url": "https://i.scdn.co/image/ab67616d00001e02%04x" % i, "width": 300}, {"url": "https://i.scdn.co/image/ab67616d0000b273%04x" % i, "width": 640}]}}}}}
             for i, s in enumerate(lst[at:at + n], at)]
    for it, s in zip(items, lst[at:at + n]):
        if s[5] == "local":
            it["itemV2"]["data"] = {"__typename": "LocalTrack", "name": s[0], "artistName": s[1], "albumName": s[2], "localTrackDuration": {"totalMilliseconds": s[3] * 1000}}
        elif s[5] in ("gone", "talk"):
            it["itemV2"]["data"] = {"__typename": "Track" if s[5] == "gone" else "Episode", "name": s[0]}
        if which.startswith("Big road"):
            it["more"] = more(5000)
    return packed(me, h, json.dumps({"data": {"playlistV2": {"content": {"totalCount": len(lst), "items": items}}}}), n=len(items), since=now)


def music_browse(me, h, sent):
    key = sent.get("browseId") or sent.get("continuation") or ""
    if key == "MPREb_crystalclear":
        return h.answer(200, json.dumps({"contents": {"x": [{"musicPlayButtonRenderer": {"playNavigationEndpoint": {"watchEndpoint": {"playlistId": "OLAK5uy_crystalclear"}}}}]}})) or True
    lid, _, at = key.removeprefix("VL").partition(":")
    which = {"PLroadsongs": "road", "PLgoneroad": "road", "PLlongroad": "youtube", "PLslowroad": "youtube", "OLAK5uy_crystalclear": "album"}.get(lid) or big(lid)
    if not which:
        return None  # (another part's list — Explore's charts, an album: its own stand-in answers; none, a 404)
    lst, at = songs(me, which), int(at or 0)
    if lid == "PLslowroad" and at:
        time.sleep(0.8)  # (the same list, its pages after the first slow to come: played while it fills in)
    col = lambda text: {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": text}]}}}
    items = [{"musicResponsiveListItemRenderer": {"playlistItemData": {"videoId": s[4]}, "flexColumns": [col(s[0]), col(s[1] + " • 1.2M plays"), col(s[2])],
              "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": {"runs": [{"text": "%d:%02d" % divmod(s[3], 60)}]}}}], **({"menu": more(8500)} if big(lid) else {})}} for s in lst[at:at + 100]]
    if at + 100 < len(lst):
        items.append({"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "%s:%d" % (lid, at + 100)}}}})
    if at:
        out = {"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": items}}]}
    else:
        name = "Gone road" if lid == "PLgoneroad" else {"road": "Road songs", "youtube": "Long road"}.get(which) or big(lid)
        many = "%d tracks" % (len(lst) + (3 if lid == "PLgoneroad" else 0))  # (those deleted are counted, not shown)
        head = {"musicResponsiveHeaderRenderer": {"title": {"runs": [{"text": name}]}, "secondSubtitle": {"runs": [{"text": "70K views"}, {"text": " • "}, {"text": many}, {"text": " • "}, {"text": "2 hours"}]}}} if name else {}  # (an album's list: no title of its own)
        out = {"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [head]}}}}],
                                                               "secondaryContents": {"sectionListRenderer": {"contents": [{"musicPlaylistShelfRenderer": {"contents": items}}]}}}}}
    return packed(me, h, json.dumps(out))


def apple_item(s, lid=""):
    return {"contentDescriptor": {"kind": "song", "identifiers": {"storeAdamID": str(s[5])}}, "title": s[0], "artistName": s[1], "duration": s[3] * 1000,
            "artwork": {"dictionary": {"url": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/{w}x{h}bb.{f}" % s[5]}}, "tertiaryLinks": [{"title": s[2]}],
            **({"id": "track-lockup - %s - %d" % (lid, s[5]), "more": more(3600)} if big(lid) else {})}


def apple_page(me, h, path):  # (its first 300 songs — "Long road"'s 100 —, where the rest of it begins, and no word of how many that is)
    lid = path.rsplit("/", 1)[1]
    which = "road" if lid == "pl.u-roadsongs" else "apple" if lid == "pl.u-longroad" else "album" if "/album/crystal-clear/9001" in path else big(lid)
    if not which:
        return html(h, "<html><head><title>Apple Music</title></head><body></body></html>")
    name = {"road": "Road songs", "apple": "Long road", "album": "Crystal Clear"}.get(which, which)
    lst, most = songs(me, which), 100 if which == "apple" else 300
    head = {"id": "playlist-detail-header - " + lid, "title": name, "contentDescriptor": {"kind": "playlist"}, "trackCount": min(len(lst), most)}
    data = {"sections": [{"items": [head] if big(lid) else []}, {"items": [apple_item(s, lid) for s in lst[:most]]}]}
    if len(lst) > most:
        data["nextIntent"] = {"$kind": "PlaylistPaginationIntent", "url": "/v1/catalog/us/playlists/%s/tracks?l=en-US&offset=%d" % (lid, most), "id": lid, "isChart": False}
    data = [{"data": data}]
    kind = "Album by The Testers" if which == "album" else "Playlist by NetherFlow Stand-in"
    return packed(me, h, '<html><head><meta name="apple:title" content="%s"><title>‎%s - %s - Apple Music</title><script type="module" crossorigin src="/assets/index~standin.js"></script></head>'
                         '<body><script type="application/json" id="serialized-server-data">%s</script></body></html>' % (name, name, kind, json.dumps(data)), "text/html; charset=utf-8")


def apple_tracks(me, h, path, q):
    if h.headers.get("Authorization") != "Bearer " + PASS:
        return h.answer(401, json.dumps({"errors": [{"status": "401"}]})) or True
    lid, now = path.split("/")[5], time.time()
    lst = songs(me, "apple" if lid == "pl.u-longroad" else big(lid)) if lid == "pl.u-longroad" or big(lid) else []
    at, n = int(q.get("offset", 0)), int(q.get("limit", 100)) if big(lid) else 100
    if at >= len(lst):
        return h.answer(404, json.dumps({"errors": [{"status": "404"}]})) or True
    data = [{"id": str(s[5]), "type": "songs", "attributes": {"name": s[0], "artistName": s[1], "albumName": s[2], "durationInMillis": s[3] * 1000, "genreNames": ["Pop", "Music"],
             "artwork": {"url": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/{w}x{h}bb.jpg" % s[5]}, "previews": [{"url": "https://audio-ssl.itunes.apple.com/preview/%d.m4a" % s[5]}], **({"more": more(700)} if big(lid) else {})}} for s in lst[at:at + n]]
    out = {"data": data}
    if at + n < len(lst):
        out["next"] = "/v1/catalog/us/playlists/%s/tracks?offset=%d" % (lid, at + n)
    return packed(me, h, json.dumps(out), n=len(data), since=now)


def route(h, me, host, path, q, sent, body):
    if host == "open.spotify.com":
        parts = [p for p in path.split("/") if p]
        if len(parts) == 3 and parts[0] == "embed":
            return spotify_embed(me, h, parts[1], parts[2])
        if path == "/":
            return html(h, '<html><head><script src="https://open.spotifycdn.com/cdn/build/web-player/web-player.standin1.js"></script></head></html>')
    if host == "open.spotifycdn.com" and path.endswith("/web-player.standin1.js"):
        # (as big a script as the real one: 5.4 MB)
        return packed(me, h, "/*%s*/" % ("player " * 440000) + '(function(){var q=["fetchPlaylistContents","query","%s","playlist"];})();' % QUERY + "/*%s*/" % ("player " * 330000), "text/javascript")
    if host == "api-partner.spotify.com" and path == "/pathfinder/v2/query":
        return spotify_contents(me, h, sent)
    if host in ("spotify.link", "spotify.app.link"):
        if path.startswith("/slow"):  # (/slowroad, /slowsong: the same, a second and a half later — what Search says meanwhile)
            time.sleep(1.5)
            path = "/" + path[5:]
        to = {"/road": "playlist/roadsongs0000000000000", "/song": "track/crystalclear0000000000"}.get(path)
        return html(h, '<html><body><a href="https://open.spotify.com/%s?si=standin">Open in Spotify</a></body></html>' % to if to else "<html><body>Not found</body></html>")
    if host == "music.youtube.com" and path == "/youtubei/v1/browse":
        return music_browse(me, h, sent)
    if host == "music.apple.com":
        if path == "/assets/index~standin.js":
            # (as big a script as the real one, 3.4 MB, the pass past its first quarter)
            return packed(me, h, "/*%s*/" % ("player " * 130000) + 'const t="%s";export{t};' % PASS + "/*%s*/" % ("player " * 350000), "text/javascript")
        return apple_page(me, h, path)
    if host == "amp-api.music.apple.com" and path.startswith("/v1/catalog/"):
        return apple_tracks(me, h, path, q)
    if host == "i.scdn.co" and path.startswith("/image/"):
        h.answer(200, me.picture(path), "image/png")  # (a made-up picture)
        return True
    return None
