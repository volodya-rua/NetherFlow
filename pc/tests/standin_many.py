# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The stand-in's answers for the lookups of an imported list's songs (bridge/many.rs): a catalogue of 600 made-up songs by
# 150 artists on YouTube Music, 30 of the songs not there at all — its search (20 rows, the artist's page linked in each), a
# song's radio and its next pages, an artist's page (its five songs with no length, the list its "Top songs" lead to) and
# that list — in the shapes the real ones have (26 Dec 2026), and as sparing as they are with a list's songs: a radio
# holds nine of the catalogue's in fifty, its next pages four, the rest being songs no list here has.
#   "First home"   263 of its songs on Spotify (firsthome…), "Second home" 129 others (secondhome…): standin_bridge.py's
# Each lookup answered is a line in many.log beside the port file: when, which kind, what for (smoke-many.sh counts them).
# Among them: an artist with two pages of the same name (the first another's), one with no list on its page, one whose list
# holds two songs of the ten, a compilation's songs by "Various Artists" and names in other scripts.
import os
import sys
import threading
import time

A, B = "Amber Quiet Paper Silver Northern Velvet Hollow Copper Distant Little Golden Winter Electric Broken Crimson".split(), "Foxes Lanterns Rivers Engines Sparrows Mirrors Harbours Meadows Signals Orchards".split()
C, D = "Slow Bright Hidden Paper Falling Silent Open Second Burning Lost Early Heavy Tender Borrowed Endless Fading Wild Narrow Copper Distant".split(), "Tide Avenue Window Garden Letter Compass Station Shadow Summer Engine Mirror Feather Island Ribbon Thunder Lullaby Carousel Orchard Bridge Lantern Winter Marble Anchor Candle Meadow Signal Harbour Velvet Morning River".split()
ARTISTS = ["%s %s" % (a, b) for a in A for b in B]
ARTISTS[3:6] = ["परीक्षक", "試験の人", "Various Artists"]
TWO, BARE, SHORT = 0, 1, 2  # (two pages of one name; no list on its page; a list of two songs)
PER = 50


def who(i):  # (thirty artists with ten songs each, a hundred and twenty with two or three)
    return i // 2 % 30 if i % 2 == 0 else 30 + i // 2 % 120


SONGS = [("many%07d" % i, "%s %s" % (C[i % 20], D[(i // 20 + i) % 30]), who(i), 150 + i * 37 % 120) for i in range(600)]  # (its upload, name, artist, seconds)
there = lambda i: i % 20 != 7


def home(which):  # (a list's songs as standin_bridge.py's: title, artist, album, seconds, upload, Apple id)
    at = [k * 7 % 600 for k in range(392)]
    return [(SONGS[i][1], ARTISTS[SONGS[i][2]], "Album %d" % (i // 9), SONGS[i][3], SONGS[i][0], 60000 + i) for i in (at[:263] if which == "First home" else at[263:])]


LOCK = threading.Lock()  # (two answers at once: a line each, whole)


def seen(kind, what):
    with LOCK, open(os.path.join(os.path.dirname(os.path.abspath(sys.argv[1])), "many.log"), "a", encoding="utf-8") as f:
        f.write("%.3f %s %s\n" % (time.time(), kind, what))


def link(text, to, kind):
    return {"text": text, "navigationEndpoint": {"browseEndpoint": {"browseId": to, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_" + kind}}}}}


def page(a):
    return "UCmany%03d" % a


def by(a):
    return {"text": ARTISTS[a]} if ARTISTS[a] == "Various Artists" else link(ARTISTS[a], page(a) + ("other" if a == TWO else ""), "ARTIST")


def other(n):  # (one no list here has)
    return ("else%07d" % n, "Elsewhere %d" % n, None, 180 + n % 60)


def row(s, cols, fixed=None):
    watch = {"watchEndpoint": {"videoId": s[0], "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}}
    r = {"thumbnail": {"musicThumbnailRenderer": {"thumbnail": pics(s)}}, "playlistItemData": {"videoId": s[0]},
         "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": c}}} for c in [[{"text": s[1], "navigationEndpoint": watch}]] + cols]}
    if fixed:
        r["fixedColumns"] = [{"musicResponsiveListItemFixedColumnRenderer": {"text": {"runs": [{"text": fixed}]}}}]
    return {"musicResponsiveListItemRenderer": r}


def pics(s):
    return {"thumbnails": [{"url": "https://lh3.googleusercontent.com/%s=w%d-h%d-l90-rj" % (s[0], n, n), "width": n, "height": n} for n in (60, 120)]}


def singer(s):
    return by(s[2]) if s[2] is not None else link("Somebody Else", "UCelsewhere", "ARTIST")


def long(s):
    return "%d:%02d" % divmod(s[3], 60)


DOT = {"text": " • "}
ALBUM = link("Its Album", "MPREb_many", "ALBUM")


def shelf(name, contents, to=None):
    r = {"title": {"runs": [{"text": name}]}, "contents": contents}
    if to:
        r["bottomEndpoint"] = {"browseEndpoint": {"browseId": to, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}}
    return {"musicShelfRenderer": r}


def tab(shelves):
    return {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": shelves}}}}]}


def searched(me, said):  # YouTube Music's search for one of the catalogue's songs, by its artist and name (and more): it, another of the artist's, and others
    w = set(me.words(said))
    # (the one with the most of those words: "Distant Carousel" by Hollow Orchards isn't the one by Distant Orchards)
    hit = max((i for i, s in enumerate(SONGS) if set(me.words(s[1] + " " + ARTISTS[s[2]])) <= w), key=lambda i: len(set(me.words(SONGS[i][1] + " " + ARTISTS[SONGS[i][2]]))), default=None)
    if hit is None:
        return None
    seen("song", SONGS[hit][0])
    near = [i for i in [hit] + [i for i in range(600) if SONGS[i][2] == SONGS[hit][2] and i > hit][:1] if there(i)]
    rows = [SONGS[i] for i in near] + [other(hit * 20 + n) for n in range(20 - len(near))]
    return {"contents": {"tabbedSearchResultsRenderer": tab([shelf("Songs", [row(s, [[singer(s), DOT, ALBUM, DOT, {"text": long(s)}], [{"text": "394M plays"}]]) for s in rows])])}}


def radio(up, at):  # the at-th page of an upload's radio (0: its first)
    i = int(up[4:])
    near = [(i + 1 + k * 11) % 600 for k in (range(9) if at == 0 else range(5 + 4 * at, 9 + 4 * at))]
    rows = ([SONGS[i]] if at == 0 else []) + [SONGS[k] for k in near if there(k)]
    rows += [other(i * 100 + at * PER + n) for n in range((PER if at == 0 else PER - 1) - len(rows))]
    rows = [{"playlistPanelVideoRenderer": {"title": {"runs": [{"text": s[1]}]}, "longBylineText": {"runs": [singer(s), DOT, ALBUM, DOT, {"text": "1987"}]}, "lengthText": {"runs": [{"text": long(s)}]}, "videoId": s[0], "thumbnail": pics(s),
             "navigationEndpoint": {"watchEndpoint": {"videoId": s[0], "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}}}} for s in rows]
    panel = {"contents": rows, "continuations": [{"nextRadioContinuationData": {"continuation": "%s|%d" % (up, at + 1)}}]}
    if at:
        return {"continuationContents": {"playlistPanelContinuation": panel}}
    return {"contents": {"singleColumnMusicWatchNextResultsRenderer": {"tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": [{"tabRenderer": {"title": "Up next", "content": {"musicQueueRenderer": {"content": {"playlistPanelRenderer": panel}}}}}]}}}}}


def of(key):  # an artist's songs that are there (of a page of theirs, or of its list): (the artist, the songs)
    a = int(key[6:9])
    return a, [] if a == TWO and key.endswith("other") else [s for i, s in enumerate(SONGS) if s[2] == a and there(i)][: 2 if a == SHORT else None]


def artist(key):
    a, l = of(key)
    top = [row(s, [[singer(s)], [{"text": "616M plays"}], [ALBUM]]) for s in l[:5]]
    # (artists alike, linked from it; for the name with two pages the other one too)
    alike = [link(ARTISTS[(a + n) % 150], page((a + n) % 150), "ARTIST") for n in (1, 2)] + ([link(ARTISTS[a], page(a), "ARTIST")] if a == TWO else [])
    more = {"musicCarouselShelfRenderer": {"contents": [{"musicTwoRowItemRenderer": {"title": {"runs": [x]}}} for x in alike]}}
    return {"header": {"musicImmersiveHeaderRenderer": {"title": {"runs": [{"text": ARTISTS[a]}]}}}, "contents": {"singleColumnBrowseResultsRenderer": tab([shelf("Top songs", top, None if a == BARE else "VLOLAK5uy_" + key), more])}}


def listed(key):
    a, l = of(key)
    rows = [row(s, [[singer(s)], [{"text": "616M plays"}], [ALBUM]], long(s)) for s in l + [other(90000 + a * 100 + n) for n in range(100 - len(l) if a != SHORT else 0)]]
    return {"contents": {"twoColumnBrowseResultsRenderer": {"secondaryContents": {"sectionListRenderer": {"contents": [{"musicPlaylistShelfRenderer": {"contents": rows}}]}}}}}


def route(h, me, host, path, q, sent, body):
    if host != "music.youtube.com":
        return None
    out, up, key, more = None, sent.get("videoId") or "", sent.get("browseId") or "", str(sent.get("continuation") or "")
    if path.endswith("/next") and up[:4] == "many":
        seen("radio", up)
        out = radio(up, 0)
    elif path.endswith("/next") and more[:4] == "many":
        seen("more", more)
        out = radio(more[:11], int(more[12:]))
    elif path.endswith("/browse") and key.startswith("UCmany"):
        seen("page", key)
        out = artist(key)
    elif path.endswith("/browse") and key.startswith("VLOLAK5uy_UCmany"):
        seen("list", key)
        out = listed(key[10:])
    if out:
        h.answer(200, me.json.dumps(out))
        return True
    return None


if __name__ == "__main__":  # (its own check: names that are each a song's alone, 30 not there, two lists of 392 songs in all)
    assert len(set(ARTISTS)) == 150 and len({(s[1], s[2]) for s in SONGS}) == 600 and sum(not there(i) for i in range(600)) == 30
    one, two = home("First home"), home("Second home")
    assert (len(one), len(two), len({s[4] for s in one + two})) == (263, 129, 392)
    assert len(radio("many0000010", 0)["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["musicQueueRenderer"]["content"]["playlistPanelRenderer"]["contents"]) == 50
    print("of the lists' songs,", sum(not there(int(s[4][4:])) for s in one + two), "aren't there;", len({s[1] for s in one + two}), "artists")
