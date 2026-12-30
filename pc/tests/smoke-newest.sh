# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the page's newest (newest.rs): a long list's find row; the last song's list past 5,000, and where it was
# picked from, back after a restart ----------
# Read in by smoke.sh: its $EXE, $T, $NET, n and the stand-in for the internet. In profiles of their own and without
# --demo (its songs would take the place of the list kept): nb, 6,000 liked songs (the test tune) and a playlist of
# three of them; ns, a search's; na, an artist's.
# nw_go <profile> <presses> <seconds> <what the log must say>…
nw_go() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|   page|   shown|   newest)" "$T/log" | tail -n 40; exit 1; }
    done
    echo "ok $n: $acts"
}
mkdir -p "$T/nb"
python -I - "$T/nb" "$(pwd -W 2>/dev/null || pwd)/tests/tune.mp3" <<'EOF' || { echo "FAILED: the big list's profile wasn't made"; exit 1; }
import json, os, sys
song = lambda i: {"trackId": "t:%d" % i, "trackName": "Song %d" % i, "artistName": "The Testers", "collectionName": "Big list", "trackTimeMillis": 100000, "src": sys.argv[2]}
liked = [song(i) for i in range(6000)]
json.dump({"netherflow.library": {"liked": liked, "playlists": [{"id": "road", "name": "Road trip", "tracks": liked[:3]}], "albums": []}}, open(os.path.join(sys.argv[1], "store.json"), "w", encoding="utf-8"))
EOF
# the find box a row of its own, held at the top of the list: scrolled far down, a song's name typed in it — the one
# found right under it, the list back at its top
nw_go nb "liked,look,hover:640:600,wheel:-3000,look,look,click:300:320,type:5999,look,look" 6 'shown 6000 | first Song 0' 'shown 1 | first Song 5999'
sed -n '/^do wheel/,/^do type/p' "$T/log" | grep -q '^   newest .* | scroll [1-9]' && [ "$(grep '^   newest' "$T/log" | tail -n 1 | sed 's/.*| scroll //')" = 0 ] || { echo "FAILED, run $n: the list didn't go back to its top for what was found"; grep -E "^(do|   newest)" "$T/log" | tail -n 20; exit 1; }
# a liked song far down the 6,000 played: its list kept as two stretches of the liked songs, not as 6,000 songs (nor cut
# to the first 5,000); started again — that song, the whole list round from it, from Liked songs; the next one after it
nw_go nb "liked,row:5500,look,look" 3 'do look -> Song 5500 |' 'qi 0 of 6000' 'newest | kept q 0 spans 2 extra 0 | from Some(Liked) None'
grep -qF '"extra":[],"f":{"v":"liked"},"id":"t:5500","l":"liked","n":0,"on":null,"spans":[[5500,5999],[0,5499]],"up":[]}' "$T/nb/store.json" || { echo "FAILED, run $n: the list wasn't kept as its stretches: $(grep -o '"netherflow.last":.\{0,160\}' "$T/nb/store.json")"; exit 1; }
nw_go nb "look,look,next,look" 3 'do look -> Song 5500 | playing false' 'qi 0 of 6000' 'from Some(Liked)' 'do look -> Song 5501 |' 'qi 1 of 6000'
# a playlist's song: from it, after a restart too
nw_go nb "list:0,row:1,look,look" 3 'do look -> Song 1 |' 'from Some(Playlist("road")) None'
nw_go nb "look,look" 2 'do look -> Song 1 | playing false' 'from Some(Playlist("road")) None'
# … the list where it stood: what's played of it doesn't come again after its end
nw_go nb "list:0,row:0,look,next,look,look" 3 'do look -> Song 1 | playing true' '| qi 1 of 3 |'
nw_go nb "look,next,look,next,look" 3 'do look -> Song 1 | playing false' '| qi 1 of 3 |' 'do next -> Song 2 |' '| qi 2 of 3 |'
grep '^do look' "$T/log" | tail -n 1 | grep -q -- '-> Song 2 |' || { echo "FAILED, run $n: a song already played came again"; grep '^do' "$T/log"; exit 1; }
# … a file of theirs gone since: the song after it, from its start
python -I - "$T/nb/store.json" <<'EOF' || { echo "FAILED: the list isn't kept as it stood"; exit 1; }
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8")); l = d["netherflow.last"]; o = json.loads(l) if isinstance(l, str) else l
assert o["n"] == 2 and [t["trackId"] for t in o["q"]] == ["t:0", "t:1", "t:2"] and o["by"]["trackId"] == "t:2"
o["n"], o["id"], o["at"], o["by"] = 1, "t:1", 40.0, {**o["q"][1], "src": o["q"][1]["src"] + ".gone"}; o["q"][1]["src"] += ".gone"
d["netherflow.last"] = json.dumps(o) if isinstance(l, str) else o; json.dump(d, open(sys.argv[1], "w", encoding="utf-8"))
EOF
nw_go nb "look,look" 2 'do look -> Song 2 | playing false | t 0.0' '| qi 1 of 2 |'
# a found song: from the search it was found by, after a restart too
nw_go ns "search,type:crystal,look,look,look,result:0,look,look,look" 5 'from Some(Search) Some("crystal")'
nw_go ns "look,look" 2 'from Some(Search) Some("crystal")'
# an artist's Play all: from them; after a restart, their name as kept, and pressed — their page
nw_go na "search,type:crystal,look,look,look,look,artist:0,look,look,playall,look,look" 6 'from Some(Artist("505")) Some("Crystal Fen")'
nw_go na "look,click:605:755,look,look,look" 3.2 'do look -> Crystal Garden | playing false' 'from Some(Artist("505")) Some("Crystal Fen")' 'page Some(Artist("505"))'
echo "ok: a long list's find row, a list past 5,000 kept as its stretches, and where a song was picked from, after a restart"
