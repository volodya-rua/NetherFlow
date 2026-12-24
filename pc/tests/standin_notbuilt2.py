# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The notbuilt2 part's own in the tests' stand-in for the internet (standin.py loads this file): an artist with an album
# out ten days ago — Explore's "New from artists you follow and play" — in Apple's catalogue (standin.py's own albums
# are all older). Only asked for by its name, so nobody else's runs see it.
import datetime, sys

me = sys.modules["__main__"]
_itunes = me.itunes
WHO = {"wrapperType": "artist", "artistType": "Artist", "artistId": 599, "artistName": "Fresh Paint", "primaryGenreName": "Pop"}


def album():
    day = (datetime.date.today() - datetime.timedelta(days=10)).isoformat()
    return {"wrapperType": "collection", "collectionType": "Album", "collectionId": 9599, "artistId": 599, "collectionName": "Wet Paint", "artistName": "Fresh Paint",
            "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/9599/100x100bb.jpg", "releaseDate": day + "T12:00:00Z", "trackCount": 2}


def song(sid, name, n):
    return {"wrapperType": "track", "kind": "song", "trackId": sid, "artistId": 599, "collectionId": 9599, "trackName": name, "artistName": "Fresh Paint", "collectionName": "Wet Paint",
            "trackTimeMillis": 200000, "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/9599/100x100bb.jpg", "releaseDate": album()["releaseDate"],
            "discNumber": 1, "trackNumber": n, "primaryGenreName": "Pop"}


def itunes(path, q):
    term, entity, i = q.get("term", ""), q.get("entity", "song"), q.get("id", "")
    if entity == "musicArtist" and term and me.has("Fresh Paint", term):
        return {"resultCount": 1, "results": [WHO]}
    if path == "/lookup" and i == "599" and entity == "album":
        return {"resultCount": 2, "results": [WHO, album()]}
    if path == "/lookup" and i == "9599":
        out = [album(), song(1599, "First Coat", 1), song(1600, "Drying Time", 2)]
        return {"resultCount": len(out), "results": out}
    return _itunes(path, q)


me.itunes = itunes


def route(h, me, host, path, q, sent, body):
    return None
