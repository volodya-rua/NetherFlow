# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The library's pictures got ready at the start (warm.rs; read in by smoke.sh: its go, $T, $NET and the stand-in). Five
# playlists of 16 songs and 20 of them liked, every song its own picture from the stand-in's servers: the app started and
# left alone — every picture kept, each folder's first screen made ready —, then the library and three folders opened:
# each one's first frame has every cover, each picture was asked for once; started again, none is asked for.
mkdir -p "$T/wm/p"
python - "$T/wm/p/store.json" <<'PYEOF'
import json, sys
art = lambda i: "https://yt3.googleusercontent.com/wpic%d=w120-h120-l90-rj" % i if i % 3 == 2 else "https://is1-ssl.mzstatic.com/image/thumb/Music%d/v4/w%d/100x100bb.jpg" % (i % 7, i)
song = lambda i: {"trackId": "w:%d" % i, "trackName": "Warm song %d" % i, "artistName": "The Testers", "collectionName": "Warm", "kind": "song", "trackTimeMillis": 200000, "artworkUrl100": art(i)}
lists = [{"id": "pw%d" % f, "name": "Warm %d" % f, "src": "", "tracks": [song(f * 16 + k) for k in range(16)]} for f in range(5)]
json.dump({"netherflow.library": {"albums": [], "liked": [song(i * 4) for i in range(20)], "playlists": lists}}, open(sys.argv[1], "w", encoding="utf-8"))
PYEOF
rm -f "$T/net.log"
T="$T/wm" go "rest:20,look,library,look,list:0,look,back,list:4,look,back,liked,look" 27 '   warm done | ready ' \
    'first frame of Some(Library): covers' 'first frame of Some(Playlist("pw0")): covers' 'first frame of Some(Playlist("pw4")): covers' 'first frame of Some(Liked): covers'
blank=$(grep -E '^first frame of Some\((Library|Playlist|Liked)' "$T/wm/log" | grep -v ', 0 without')
[ -z "$blank" ] || { echo "FAILED, run $n: a folder opened with covers still to come: $blank"; exit 1; }
pics=$(grep -oE '(mzstatic\.com/[^ ]*/w[0-9]+/|googleusercontent\.com/wpic[0-9]+)[^ ]*' "$T/net.log" | sort)
[ "$(echo "$pics" | wc -l)" = 80 ] && [ -z "$(echo "$pics" | uniq -d)" ] || { echo "FAILED, run $n: $(echo "$pics" | wc -l) pictures asked for, not the 80 once each"; echo "$pics" | uniq -d | head; exit 1; }
rm -f "$T/net.log"
T="$T/wm" go "rest:6,look,list:2,look" 9 '   warm done | ready ' 'first frame of Some(Playlist("pw2")): covers'
! grep -qE '(mzstatic\.com/[^ ]*/w[0-9]+/|googleusercontent\.com/wpic[0-9]+)' "$T/net.log" || { echo "FAILED, run $n: pictures kept were asked for again"; grep -E 'mzstatic|googleusercontent' "$T/net.log" | head; exit 1; }
echo "ok: the library's 80 pictures kept, each asked for once; folders opened with every cover in their first frame; none asked for at the next start"
rm -rf "$T/wm"
