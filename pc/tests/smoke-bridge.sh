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
    'bridge said Imported Road songs: 30 songs, ready to play' 'lists ["Road songs (30)"]' 'page Some(Playlist(' 'stream Crystal Clear | vid00001001'
grep -qE "matched [1-9][0-9]* \| covers [1-9]" "$T/log" || { echo "FAILED: the matcher or the covers put nothing in place"; grep "bridge" "$T/log"; exit 1; }
# a long YouTube Music list (its pages slow to come): its first 100 in at once and played, then its first 500, then
# all 650 — each joining the queue it's played from
go "import:https://music.youtube.com/playlist?list=PLslowroad,look,playall,look,look,look,look,look,look,look,look,look,look,look,look,look" 7.5 \
    'bridge said Long road: 100 songs ready to play | the rest on its way' 'qi 0 of 100' \
    'bridge said Long road: 500 songs ready to play | the rest on its way' 'qi 0 of 500' 'bridge import "Long road" | 650 songs | from YouTube' \
    'qi 0 of 650' '"Long road (650)"' 'stream Crystal Clear | vid00001001'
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
    'bridge said Road songs: looking for new songs in it…' 'bridge said Road songs: nothing new in it' \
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
T=$BRIDGE_T
