# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's answers for Import (bridge.rs): each service's public playlist pages and its web player's own
# questions, in the shapes the real ones answer in (as bridgethemusic.js reads them), with made-up lists:
#   "Road songs"   30 songs — the first ten the stand-in's own (Crystal Clear by The Testers first: they really play),
#                  the rest made up — on Spotify (roadsongs…), YouTube Music (PLroadsongs), Apple Music (pl.u-roadsongs)
#   "Long road"    over 100, to page through: Spotify 130 (its embed's 100, the rest by its web player's question),
#                  YouTube Music 650 (100 a page: a first 100, then 500, then all — PLslowroad: the same, its pages
#                  after the first slow), Apple Music 130 (its page's 100, the rest by its web player's API)
#   "Huge road"    260 songs on Spotify (hugeroad…): more than 200 waiting, the rest matched in the slow lane
#   an album (Crystal Clear, on each), a song (Spotify's track), Spotify's short links (spotify.link/road, /song; /slowroad
#   and /slowsong a moment later)
import json
import time

SPOT = {"roadsongs0000000000000": "road", "longroad00000000000000": "long", "hugeroad00000000000000": "huge"}  # (Spotify's ids: 22 letters and digits)
QUERY = "5f" * 32  # (the id of the question Spotify's web player lists a playlist with)
PASS = "eyJhbGciOiJFUzI1NiJ9.eyJpc3MiOiJTdGFuZEluIn0.c3RhbmQtaW4"  # (Apple's web player's pass, in its script)


def songs(me, which):
    # (title, artist, album, seconds, its upload, its Apple id): the stand-in's own that play, then made-up ones
    own = [s for s in me.SONGS if s[0] not in (1010, 1011)]
    real = lambda s: (s[1], me.ARTISTS[me.ALBUMS[s[2]][1]][0], me.ALBUMS[s[2]][0], s[3], me.vid_of(s[0]), s[0])
    if which == "road":
        return [real(s) for s in own[:10]] + [("Road Song %d" % i, "The Wanderers", "Highway", 180 + i, "road%07d" % i, 7000 + i) for i in range(11, 31)]
    if which == "album":
        return [real(s) for s in own if s[2] == 9001]
    n = {"spotify": 130, "apple": 130, "youtube": 650, "huge": 260}[which]
    name = "Night Mile %d" if which in ("spotify", "huge") else "Long Road %d"  # (Spotify's songs its own: a song the library has already isn't left waiting)
    return [real(own[0])] + [(name % i, "The Wanderers", "Highway", 150 + i % 90, "long%07d" % i, 8000 + i) for i in range(2, n + 1)]


def html(h, text):
    h.answer(200, text, "text/html; charset=utf-8")
    return True


def spotify_embed(me, h, kind, sid):
    which = SPOT.get(sid) if kind == "playlist" else "album" if sid == "roadalbum0000000000000" else None
    if kind == "track" and sid == "crystalclear0000000000":
        entity = {"type": "track", "name": "Crystal Clear", "artists": [{"name": "The Testers"}], "duration": 215000,
                  "visualIdentity": {"image": [{"maxWidth": 300, "url": "https://image-cdn-ak.spotifycdn.com/image/ab67616d00001e02c0ffee"}, {"maxWidth": 640, "url": "https://image-cdn-ak.spotifycdn.com/image/ab67616d0000b273c0ffee"}]}}
    elif which:
        lst = songs(me, "spotify" if which == "long" else which)
        name = {"road": "Road songs", "long": "Long road", "huge": "Huge road", "album": "Crystal Clear"}[which]
        entity = {"type": kind, "name": name, "trackList": [{"title": s[0], "subtitle": s[1], "duration": s[3] * 1000} for s in lst[:100]]}
    else:
        return html(h, "<html><body>Page not found</body></html>")  # (a private list: no data in its page)
    data = {"props": {"pageProps": {"state": {"data": {"entity": entity}, "settings": {"session": {"accessToken": "standin-anon-pass"}}}}}}
    return html(h, '<html><body><script id="__NEXT_DATA__" type="application/json">' + json.dumps(data) + "</script></body></html>")


def spotify_contents(me, h, sent):
    v = sent.get("variables", {})
    if h.headers.get("Authorization") != "Bearer standin-anon-pass" or sent.get("extensions", {}).get("persistedQuery", {}).get("sha256Hash") != QUERY:
        return h.answer(200, json.dumps({"errors": [{"message": "PersistedQueryNotFound"}]})) or True
    lst = {"spotify:playlist:longroad00000000000000": songs(me, "spotify"), "spotify:playlist:hugeroad00000000000000": songs(me, "huge")}.get(v.get("uri"), [])
    at, n = int(v.get("offset", 0)), int(v.get("limit", 100))
    items = [{"itemV2": {"data": {"__typename": "Track", "name": s[0], "artists": {"items": [{"profile": {"name": s[1]}}]}, "trackDuration": {"totalMilliseconds": s[3] * 1000},
              "albumOfTrack": {"name": s[2], "coverArt": {"sources": [{"url": "https://i.scdn.co/image/ab67616d00001e02%04x" % i, "width": 300}, {"url": "https://i.scdn.co/image/ab67616d0000b273%04x" % i, "width": 640}]}}}}}
             for i, s in enumerate(lst[at:at + n], at)]
    h.answer(200, json.dumps({"data": {"playlistV2": {"content": {"totalCount": len(lst), "items": items}}}}))
    return True


def music_browse(me, h, sent):
    key = sent.get("browseId") or sent.get("continuation") or ""
    if key == "MPREb_crystalclear":
        return h.answer(200, json.dumps({"contents": {"x": [{"musicPlayButtonRenderer": {"playNavigationEndpoint": {"watchEndpoint": {"playlistId": "OLAK5uy_crystalclear"}}}}]}})) or True
    lid, _, at = key.removeprefix("VL").partition(":")
    which = {"PLroadsongs": "road", "PLlongroad": "youtube", "PLslowroad": "youtube", "OLAK5uy_crystalclear": "album"}.get(lid)
    if not which:
        return None  # (another part's list — Explore's charts, an album: its own stand-in answers; none, a 404)
    lst, at = songs(me, which), int(at or 0)
    if lid == "PLslowroad" and at:
        time.sleep(0.8)  # (the same list, its pages after the first slow to come: played while it fills in)
    col = lambda text: {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": text}]}}}
    items = [{"musicResponsiveListItemRenderer": {"playlistItemData": {"videoId": s[4]}, "flexColumns": [col(s[0]), col(s[1] + " • 1.2M plays"), col(s[2])],
              "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": {"runs": [{"text": "%d:%02d" % divmod(s[3], 60)}]}}}]}} for s in lst[at:at + 100]]
    if at + 100 < len(lst):
        items.append({"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "%s:%d" % (lid, at + 100)}}}})
    if at:
        out = {"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": items}}]}
    else:
        name = {"road": "Road songs", "youtube": "Long road"}.get(which)
        head = {"musicResponsiveHeaderRenderer": {"title": {"runs": [{"text": name}]}}} if name else {}  # (an album's list: no title of its own)
        out = {"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [head]}}}}],
                                                               "secondaryContents": {"sectionListRenderer": {"contents": [{"musicPlaylistShelfRenderer": {"contents": items}}]}}}}}
    h.answer(200, json.dumps(out))
    return True


def apple_item(s):
    return {"contentDescriptor": {"kind": "song", "identifiers": {"storeAdamID": str(s[5])}}, "title": s[0], "artistName": s[1], "duration": s[3] * 1000,
            "artwork": {"dictionary": {"url": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/{w}x{h}bb.{f}" % s[5]}}, "tertiaryLinks": [{"title": s[2]}]}


def apple_page(me, h, path):
    which = "road" if path.endswith("/pl.u-roadsongs") else "apple" if path.endswith("/pl.u-longroad") else "album" if "/album/crystal-clear/9001" in path else None
    if not which:
        return html(h, "<html><head><title>Apple Music</title></head><body></body></html>")
    name = {"road": "Road songs", "apple": "Long road", "album": "Crystal Clear"}[which]
    data = [{"data": {"sections": [{"items": [apple_item(s) for s in songs(me, which)[:100]]}]}}]
    kind = "Album by The Testers" if which == "album" else "Playlist by NetherFlow Stand-in"
    return html(h, '<html><head><meta name="apple:title" content="%s"><title>‎%s - %s - Apple Music</title><script type="module" crossorigin src="/assets/index~standin.js"></script></head>'
                   '<body><script type="application/json" id="serialized-server-data">%s</script></body></html>' % (name, name, kind, json.dumps(data)))


def apple_tracks(me, h, path, q):
    if h.headers.get("Authorization") != "Bearer " + PASS:
        return h.answer(401, json.dumps({"errors": [{"status": "401"}]})) or True
    lst = songs(me, "apple") if "/playlists/pl.u-longroad/" in path else []
    at = int(q.get("offset", 0))
    if at >= len(lst):
        return h.answer(404, json.dumps({"errors": [{"status": "404"}]})) or True
    data = [{"id": str(s[5]), "type": "songs", "attributes": {"name": s[0], "artistName": s[1], "albumName": s[2], "durationInMillis": s[3] * 1000, "genreNames": ["Pop", "Music"],
             "artwork": {"url": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/{w}x{h}bb.jpg" % s[5]}, "previews": [{"url": "https://audio-ssl.itunes.apple.com/preview/%d.m4a" % s[5]}]}} for s in lst[at:at + 100]]
    out = {"data": data}
    if at + 100 < len(lst):
        out["next"] = "/v1/catalog/us/playlists/pl.u-longroad/tracks?offset=%d" % (at + 100)
    h.answer(200, json.dumps(out))
    return True


def route(h, me, host, path, q, sent, body):
    if host == "open.spotify.com":
        parts = [p for p in path.split("/") if p]
        if len(parts) == 3 and parts[0] == "embed":
            return spotify_embed(me, h, parts[1], parts[2])
        if path == "/":
            return html(h, '<html><head><script src="https://open.spotifycdn.com/cdn/build/web-player/web-player.standin1.js"></script></head></html>')
    if host == "open.spotifycdn.com" and path.endswith("/web-player.standin1.js"):
        h.answer(200, '(function(){var q=["fetchPlaylistContents","query","%s","playlist"];})();' % QUERY, "text/javascript")
        return True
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
            h.answer(200, 'const t="%s";export{t};' % PASS, "text/javascript")
            return True
        return apple_page(me, h, path)
    if host == "amp-api.music.apple.com" and path.startswith("/v1/catalog/"):
        return apple_tracks(me, h, path, q)
    if host == "i.scdn.co" and path.startswith("/image/"):
        h.answer(200, me.picture(path), "image/png")  # (a made-up picture)
        return True
    return None
