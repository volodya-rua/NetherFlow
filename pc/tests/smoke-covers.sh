# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The song playing's cover (read in by smoke.sh: its go, $T, $NET and the stand-in). A 622-song playlist, as the user's
# (20 Dec: "Still … doesn't load properly"), every row's cover from the stand-in's picture servers, each picture 0.1 to
# 0.3 s in coming as the real internet's and every 25th of Apple's a 429: the list scrolled through — some 300 covers
# asked — then its 536th song played and the player's stage shown. Its cover is in within 3 s (before: about 9, behind
# every row's asked before it, and thrown away with them past 300).
mkdir -p "$T/cv/p"
python - "$T/cv/p/store.json" <<'PYEOF'
import json, sys
art = lambda i: "https://is1-ssl.mzstatic.com/image/thumb/Music1/v4/%02x/cover%d.jpg/100x100bb.jpg" % (i % 256, i) if i % 3 else "https://yt3.googleusercontent.com/pic%d=w120-h120-l90-rj" % i
songs = [{"trackId": "q:row%d" % i, "trackName": "Row song %d" % i, "artistName": "The Testers", "collectionName": "Many", "kind": "song", "trackTimeMillis": 200000, "artworkUrl100": art(i)} for i in range(622)]
songs[535] = {"trackId": "q:15a7z4x", "trackName": "Derniere danse", "artistName": "The Testers", "collectionName": "Mini World", "kind": "song", "trackTimeMillis": 213000, "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music116/v4/49/58/30/49583018/14UMGIM01109.rgb.jpg/100x100bb.jpg"}
json.dump({"netherflow.library": {"albums": [], "liked": [], "playlists": [{"id": "pmain", "name": "Main playlist", "src": "", "tracks": songs}]}}, open(sys.argv[1], "w", encoding="utf-8"))
PYEOF
echo 0.2 > "$T/pic-slow" && echo 25 > "$T/pic-429"
acts="list:0,look,hover:640:500"
for i in $(seq 1 19); do acts="$acts,wheel:-2500,look"; done # (row 535 drawn, its cover asked as a row, before it is played)
acts="$acts,row:535,stage"
for i in $(seq 1 12); do acts="$acts,look"; done
T="$T/cv" go "$acts" 22 '"Main playlist (622)"' 'do row:535 -> Derniere danse'
rm -f "$T/pic-slow" "$T/pic-429"
# (each look 0.4 s apart: in by the 8th after the press)
k=$(awk '/^do row:535/ { on = 1 } on && /its cover/ { n++; if (/its cover in/) { print n; exit } }' "$T/cv/log")
[ -n "$k" ] && [ "$k" -le 8 ] || { echo "FAILED, run $n: the song playing's cover not in within 3 s (${k:-never})"; awk '/^do row:535/ { on = 1 } on && /its cover/' "$T/cv/log" | head -20; exit 1; }
echo "ok: the song playing's cover in, look $k after the press, in a 622-song list on slow pictures with 429s"
rm -rf "$T/cv"
