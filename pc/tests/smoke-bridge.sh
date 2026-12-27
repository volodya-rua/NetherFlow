# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Import (bridge.rs), read in by smoke.sh: playlists brought in from their links — the stand-in's Spotify, YouTube Music
# and Apple Music pages (tests/standin_bridge.py) — in a profile of its own (its playlists are no other part's business)
BRIDGE_T=$T
T=$BRIDGE_T/bridge
mkdir -p "$T"
trap 'kill $STANDIN 2>/dev/null; rm -rf "$BRIDGE_T"' EXIT
# the library's Import tile pressed (a fresh library: the fourth of its playlists' row), a Spotify playlist's link
# typed, Enter: read, made a playlist — its songs waiting (q: ids) — and opened; its first song played (by its name,
# artist and length); the covers come from Apple's catalogue, and once the song has had its 6 s, the matcher puts
# YouTube Music's entries in place
go "library,click:635:720,look,type:https://open.spotify.com/playlist/roadsongs0000000000000?si=abc,key:Enter,look,playall,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look" 11.5 \
    'page Some(Import)' 'bridge said Reading the playlist…' 'bridge import "Road songs" | 30 songs | from Spotify' \
    'bridge said Road songs: 30 of 30 songs are in' 'lists ["Road songs (30)"]' 'page Some(Playlist(' 'stream Crystal Clear | vid00001001'
grep -qE "matched [1-9][0-9]* \| covers [1-9]" "$T/log" || { echo "FAILED: the matcher or the covers put nothing in place"; grep "bridge" "$T/log"; exit 1; }
# a long YouTube Music list (its pages slow to come): its first 100 in at once and played, then its first 500, then
# all 650 — each joining the queue it's played from
go "import:https://music.youtube.com/playlist?list=PLslowroad,look,playall,look,look,look,look,look,look,look,look,look,look,look,look,look" 7.5 \
    'bridge said Long road: 100 of 650 songs ready to play | the rest on its way' 'qi 0 of 100' \
    'bridge said Long road: 500 of 650 songs ready to play | the rest on its way' 'qi 0 of 500' 'bridge import "Long road" | 650 songs | from YouTube' \
    'bridge said Long road: 650 of 650 songs are in' 'qi 0 of 650' '"Long road (650)"' 'stream Crystal Clear | vid00001001'
# a long Spotify list (its embed's 100, the rest by its web player's own question: covers from Spotify's picture host)
# and a long Apple Music one (its page's 100, the rest by its web player's API)
rm -f "$BRIDGE_T/net.log"
go "import:https://open.spotify.com/playlist/longroad00000000000000,look,look,look,import:https://music.apple.com/us/playlist/long-road/pl.u-longroad,look,look,look,look" 5.5 \
    'bridge import "Long road" | 130 songs | from Spotify' 'bridge import "Long road" | 130 songs | from Apple Music' \
    'lists ["Road songs (30)", "Long road (650)", "Long road (130)", "Long road (130)"]'
grep -q "^GET i.scdn.co/image/ab67616d0000b273" "$BRIDGE_T/net.log" || { echo "FAILED: a long Spotify list's covers weren't shown from Spotify's picture host"; exit 1; }
# a playlist's link typed into Search: said so, and its pill, Import this playlist, pressed (the page's): Import opens and
# reads it — nothing is searched for
rm -f "$BRIDGE_T/net.log"
go "search,type:https://music.apple.com/us/playlist/road-songs/pl.u-roadsongs,look,look,look,click:100:334,look,look,look,look,look" 5.4 \
    'stat A playlist link |' 'bridge import "Road songs" | 30 songs | from Apple Music' 'page Some(Playlist('
asked=$(grep -E "itunes.apple.com/search|youtubei/v1/search" "$BRIDGE_T/net.log" | grep -ciE "pl\.u-|playlist") # (the link itself: the covers' own questions for other songs go on meanwhile)
[ "$asked" = 0 ] || { echo "FAILED: a link typed into Search was searched for ($asked questions)"; cat "$BRIDGE_T/net.log"; exit 1; }
# a private list's (the stand-in has no such list): Import says why; a song's link plays at once, no pill (the page's
# runSearch): Search closed, its box emptied (opened again: empty)
go "search,type:https://open.spotify.com/playlist/privatelist00000000000,look,click:100:334,look,look,look" 3.4 \
    'page Some(Import)' "bridge stat Couldn't read that playlist: it may be private"
go "search,type:https://open.spotify.com/track/crystalclear0000000000,look,look,look,look,look,look,look,search,look" 6.1 \
    'bridge said Opening the song…' 'stream Crystal Clear | vid00001001' 'page None' 'find "" | sent ""'
# the same list imported again: into its own playlist, nothing new in it; then words that aren't a link, and (the page
# opened again: its box empty) a link with no connection — each said so
go "import:https://open.spotify.com/playlist/roadsongs0000000000000,look,look,look" 3 \
    'bridge said Road songs: looking for new songs in it…' 'bridge said Road songs: nothing new in it | 30 of 30 songs are in' \
    'lists ["Road songs (30)", "Long road (650)", "Long road (130)", "Long road (130)", "Road songs (30)"]'
NET= go "importpage,type:road songs,key:Enter,look,importpage,type:https://open.spotify.com/playlist/roadsongs0000000000000,key:Enter,look" 4.2 \
    "bridge said That isn't a playlist link NetherFlow can read" "bridge stat Couldn't connect: check your internet"
# ---------- a single song's link in Search plays at once (the page's runSearch), nothing searched for ----------
# Apple Music's (an album's link with ?i=: that very recording): Search closed, its box emptied
go "search,type:https://music.apple.com/us/album/crystal-clear/9001?i=1003,look,look,look,look,look,look,look,search,look" 6.1 \
    'bridge said Opening the song…' 'do look -> Glass Harbour | playing true' 'page None' 'find "" | sent ""'
! grep -q '^found "' "$T/log" || { echo "FAILED, run $n: a song's link was searched for"; exit 1; }
# Spotify's short link, read first ("● opening the link" meanwhile, no pill): a song's plays at once, Search closed, its
# box emptied; a list's is said as any list's, its pill under it — Search stays open
go "search,type:https://spotify.link/slowsong,look,look,look,look,look,look,look,look,look,look,search,look" 6.6 \
    'stat ● opening the link' 'stream Crystal Clear | vid00001001' 'page None' 'find "" | sent ""'
go "search,type:https://spotify.link/slowroad,look,look,look,look,look,look,look" 4.6 'stat ● opening the link' 'stat A playlist link |'
grep "^   page " "$T/log" | tail -n 1 | grep -qF "page Some(Search)" || { echo "FAILED, run $n: a list's short link closed Search"; exit 1; }
# one still being read when another song's link is opened (the box's text replaced): that song plays, the late answer
# is dropped (the page's: its box isn't that link any more)
mkdir -p "$T/race"
T="$T/race" go "search,type:https://spotify.link/slowsong,key:ctrl+a,type:https://youtu.be/vid00001003,look,look,look,look,look,look,search,look" 6 \
    'stat ● opening the link' 'bridge said Opening the song…' 'stream Glass Harbour | vid00001003' 'page None' 'find "" | sent ""'
! grep -q 'stream Crystal Clear' "$T/race/log" || { echo "FAILED, run $n: a short link read late played over the song opened since"; grep -E '^(do|   stream|   bridge)' "$T/race/log"; exit 1; }
# a song's own NetherFlow link (the one-song link, "o":1: the song in the link itself) plays at once, as the page's; one
# whose song is broken says so
song=$(python -c "import base64, json, sys, zlib; c = zlib.compressobj(9, zlib.DEFLATED, -15); z = c.compress(json.dumps(json.loads(sys.argv[1]), separators=(',', ':')).encode()) + c.flush(); print('https://volodya-rua.github.io/NetherFlow/p/#' + base64.urlsafe_b64encode(z).decode().rstrip('='))" '{"n":"Glass Harbour","s":"US","t":[1003],"o":1}')
broken=$(python -c "import base64, json, sys, zlib; c = zlib.compressobj(9, zlib.DEFLATED, -15); z = c.compress(json.dumps(json.loads(sys.argv[1]), separators=(',', ':')).encode()) + c.flush(); print('https://volodya-rua.github.io/NetherFlow/p/#' + base64.urlsafe_b64encode(z).decode().rstrip('='))" '{"n":"x","s":"US","t":[["bad","x"]],"o":1}')
go "search,type:$broken,look,look,look,search,type:Listen on NetherFlow: $song,look,look,look,look,look,look,look,search,look" 7 \
    "said Couldn't open that song: its link is broken" 'said Opening the song…' 'opened song Glass Harbour' 'do look -> Glass Harbour | playing true' 'page None' 'find "" | sent ""'
# several songs' links pasted at once: a playlist of them, there at once, each song in it as it's found; one nothing came
# for is kept with it, to be tried again
T=$BRIDGE_T/bridge-links
mkdir -p "$T"
go "import:https://open.spotify.com/track/crystalclear0000000000 https://open.spotify.com/track/nosuchsong000000000000 https://youtu.be/vid00001003,look,look,look,look,look,look,look,look,look,look,look,look,look,look" 9 \
    'bridge said Looking up 3 songs…' 'page Some(Playlist(' 'bridge said Pasted songs: 2 of 3 songs are in | 1 more tried again in a while' 'lists ["Pasted songs (2)"]'
python - "$T/p/store.json" <<'EOF2' || { echo "FAILED, run $n: the link nothing came for isn't kept"; exit 1; }
import json, sys
v = json.load(open(sys.argv[1], encoding="utf-8"))["netherflow.bridge.lists"]
v = json.loads(v) if isinstance(v, str) else v
assert [r["links"] for r in v.values() if "links" in r] == [["https://open.spotify.com/track/nosuchsong000000000000"]], v
EOF2
T=$BRIDGE_T/bridge
# ---------- no song left out, and YouTube asked at a slow pace ----------
# in_order <playlist> <the stand-in's list>: the playlist as it's kept has that list's songs, each in its place, one
# that's in it twice twice (those looked up since under YouTube Music's own names: told by their upload)
in_order() {
    python - "$T/p/store.json" "$1" "$2" <<'EOF' || { echo "FAILED, run $n: $1 isn't the list it was read from"; exit 1; }
import json, sys
sys.path.insert(0, "tests")
__file__, __name__ = "tests/standin.py", "standin"  # (the stand-in's own songs: read in here, not started)
exec(compile(open(__file__, encoding="utf-8").read(), __file__, "exec"))
import standin_bridge as b
me = sys.modules["__main__"]
p = [p for p in json.load(open(sys.argv[1], encoding="utf-8"))["netherflow.library"]["playlists"] if p["name"] == sys.argv[2]][-1]
want = [s for s in b.songs(me, sys.argv[3]) if s[5] not in ("gone", "talk")]
same = lambda t, s: s[4] and str(t.get("trackId")) == "yt:" + s[4] or (t["trackName"], t["artistName"]) == (s[0], s[1])
bad = [i for i, (t, s) in enumerate(zip(p["tracks"], want)) if not same(t, s)]
print("%s: %d songs, %d in the list, %d not in their place" % (sys.argv[2], len(p["tracks"]), len(want), len(bad)))
sys.exit(len(p["tracks"]) != len(want) or bool(bad))
EOF
}
# a list with a song that's in it twice, a file of the listener's own, one Spotify has no more and a podcast's episode:
# all its songs in, in its order; the two others counted and named
T=$BRIDGE_T/bridge-all
mkdir -p "$T"
go "import:https://open.spotify.com/playlist/mixedroad0000000000000,look,look,look,look,look,look" 4.5 \
    'bridge said Mixed road: 121 of 123 songs are in | the other 2: Daily Talk (not a song), 1 gone from Spotify' 'lists ["Mixed road (121)"]'
in_order "Mixed road" mixed
# songs YouTube counts in a list and doesn't show: said
go "import:https://music.youtube.com/playlist?list=PLgoneroad,look,look,look" 3 'bridge said Gone road: 30 of 33 songs are in | the other 3 are gone from YouTube'
# the app closed while a long list comes in: its first songs are kept, and the rest comes at the next start (importauto:
# as 20 s after it), said — with Settings' Imported playlists at As imported too
T=$BRIDGE_T/bridge-cut
mkdir -p "$T"
go "set:Imported playlists=As imported,import:https://music.youtube.com/playlist?list=PLslowroad,look,look" 1.9 'the rest on its way'
grep -q 'from YouTube' "$T/log" && { echo "FAILED, run $n: the list was read whole before the app closed"; exit 1; }
go "look,importauto,$(printf 'look,%.0s' $(seq 1 28))look" 14 'bridge said Long road: 650 of 650 songs are in' 'lists ["Long road (650)"]'
in_order "Long road" youtube
rm -f "$BRIDGE_T/net.log"
go "look,importauto,look,look,look" 3
grep -q "youtubei/v1/browse" "$BRIDGE_T/net.log" && { echo "FAILED, run $n: a list that's whole was read again"; exit 1; }
# its pages not coming (YouTube answering them with an error): what came is kept and said, and the rest read again by
# itself till it's all in, once they do
T=$BRIDGE_T/bridge-rest
mkdir -p "$T"
echo pages > "$BRIDGE_T/yt-refuse"
(for i in $(seq 1 150); do grep -q 'the rest comes by itself' "$T/log" 2>/dev/null && break; sleep 0.2; done; rm -f "$BRIDGE_T/yt-refuse") &
NETHERFLOW_REST_GAP=1.5 go "import:https://music.youtube.com/playlist?list=PLslowroad,$(printf 'look,%.0s' $(seq 1 70))look" 30 \
    'bridge said Long road: 100 of 650 songs are in | the rest comes by itself' 'bridge said Long road: 650 of 650 songs are in' 'lists ["Long road (650)"]'
in_order "Long road" youtube
# 260 songs, waiting to be looked up (none looked up by itself here, NETHERFLOW_YT_HOUR under one: how many and how fast is
# smoke-many.sh's)
T=$BRIDGE_T/bridge-pace
mkdir -p "$T"
export NETHERFLOW_YT_HOUR=0.5
go "import:https://open.spotify.com/playlist/hugeroad00000000000000,look,look,look,look,look" 4.5 'bridge said Huge road: 260 of 260 songs are in'
# YouTube refusing a song that's played: it stays on, said, tried again by itself — none skipped —, and plays when
# YouTube answers; a song whose upload is known plays while only the searches are refused
echo all > "$BRIDGE_T/yt-refuse"
(for i in $(seq 1 150); do grep -q 'slowing this connection down: trying again' "$T/log" 2>/dev/null && break; sleep 0.2; done; sleep 2; rm -f "$BRIDGE_T/yt-refuse") &
go "list:0,playall,$(printf 'look,%.0s' $(seq 1 62))look" 28 'status ◌ YouTube is slowing this connection down: trying again in' 'stream Crystal Clear | vid00001001'
rm -f "$BRIDGE_T/yt-refuse"
! grep '^play ' "$T/log" | grep -qiv '^play Crystal clear' || { echo "FAILED, run $n: a refused song was skipped"; grep -E '^(play|stream|do look)' "$T/log" | head -n 40; exit 1; }
echo search > "$BRIDGE_T/yt-refuse"
go "list:0,playall,look,look,look,look,look,look,look" 5 'stream Crystal Clear | vid00001001'
go "search,type:crystal,look,look,look,look,look" 4.5 'YouTube is slowing this connection down'
rm -f "$BRIDGE_T/yt-refuse"
unset NETHERFLOW_YT_HOUR
T=$BRIDGE_T
