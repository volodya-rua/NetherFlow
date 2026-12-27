# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Playlists edited together and Mix with a friend (collab.rs), pressed through: read into smoke.sh near its end (it gives
# $EXE, $T, $NET, n and the stand-in). Two copies of the app, each with a profile folder of its own — Ana's and Ben's —
# edit one playlist through the stand-in's relay (tests/standin_collab.py: the relay's playlist topics, as
# relay/worker.js answers them), never the real one.

# colgo <profile> <presses> <seconds>: a run of its own, its log in $T/log-<profile>
colgo() {
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$1" --log "$T/log-$1" $NET --do "$2" --quit "$3"
}
# colwant <profile> <what its log must say>…
colwant() {
    local who="$1" want
    shift
    for want in "$@"; do
        grep -qF -- "$want" "$T/log-$who" || { echo "FAILED, run $n: no \"$want\" in $who's run"; grep -E "^(do|   collab|   share|   mixed|   blend|   page)" "$T/log-$who" | tail -n 40; exit 1; }
    done
}
# colrun <profile> <presses> <seconds> <what the log must say>…: one run, checked
colrun() {
    local who="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log-$who"
    colgo "$who" "$acts" "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    colwant "$who" "$@"
    echo "ok $n: $who: $acts"
}
collooks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }
# the last line of a profile's run that starts so
collast() { grep -F -- "$2" "$T/log-$1" | tail -n 1; }

# the profiles: Ana's playlist of three of the catalogue's songs; Ben with nothing; for the mix, Ana's and Ben's liked
# songs (five each: a mix is made from them), and someone who has liked one
python - "$T" <<'EOF'
import json, os, sys
SONGS = {1001: ("Crystal Clear", "Crystal Clear", 9001, 215, 501), 1003: ("Glass Harbour", "Crystal Clear", 9001, 201, 501), 1004: ("Tide and Tether", "Crystal Clear", 9001, 187, 501),
         1005: ("Clear Water", "Crystal Clear", 9001, 244, 501), 1006: ("Night Drive", "Night Drive", 9002, 256, 502), 1009: ("Neon Rain", "Night Drive", 9002, 223, 502),
         1010: ("Paper Moons", "Paper Moons - Single", 9003, 209, 503), 1011: ("Harbour Lights", "Harbour Lights", 9004, 262, 503)}
ARTISTS = {501: ("The Testers", "Pop"), 502: ("Neon & the 808s", "Electronic"), 503: ("Lumen Vale", "Alternative")}
def song(i):
    name, album, aid, secs, who = SONGS[i]
    return {"trackId": str(i), "trackName": name, "artistName": ARTISTS[who][0], "collectionName": album, "trackTimeMillis": secs * 1000, "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/100x100bb.jpg" % aid,
            "previewUrl": "https://audio-ssl.itunes.apple.com/preview/%d.m4a" % i, "artistId": who, "primaryGenreName": ARTISTS[who][1]}
def profile(name, liked=(), lists=()):
    os.makedirs(os.path.join(sys.argv[1], name), exist_ok=True)
    lib = {"liked": [song(i) for i in liked], "playlists": [{"id": "p%s%d" % (name.replace("-", ""), k), "name": l, "tracks": [song(i) for i in ids]} for k, (l, ids) in enumerate(lists)], "albums": []}
    with open(os.path.join(sys.argv[1], name, "store.json"), "w", encoding="utf-8") as f:
        json.dump({"netherflow.library": lib}, f)
profile("collab-a", lists=[("Road songs", [1001, 1003, 1006])])
profile("collab-b")
profile("collab-n", lists=[("Road songs", [1001, 1003, 1006])])
profile("collab-m1", liked=[1001, 1003, 1004, 1006, 1010])
profile("collab-m2", liked=[1005, 1010, 1011, 1009, 1001])
profile("collab-e", liked=[1001])
profile("tog-a", lists=[("Road songs", [1001, 1003, 1006])])
profile("tog-b")
EOF

# ---------- Playlists edited together ----------
# Ana's Edit together: her playlist's code made, her copy kept on the relay, the invite — its link and code, and the
# words for it
colrun collab-a "list:0,collab:edit,$(collooks 6)" 4.5 \
    '   share https://volodya-rua.github.io/NetherFlow/p/#e.' '| sheet 3 of 3 |' ' live | songs ["Crystal Clear", "Glass Harbour", "Night Drive"] | pushed 1'
link=$(grep -o 'share https://volodya-rua.github.io/NetherFlow/p/#e\.[A-Z0-9]*' "$T/log-collab-a" | tail -1 | cut -c7-)
code=${link##*#e.}
topic=$(python -c "import hashlib, sys; print('nf1/l' + hashlib.sha256(('nf-list:' + sys.argv[1]).encode()).hexdigest()[:32])" "$code")
colwant collab-a "collab \"Road songs\" $code live"
# (on the page's own topic for that code, sealed: kept there, nothing the relay could read)
grep -qF "GET netherflow-relay.netherflow.workers.dev/mqtt {\"t\": \"$topic\"}" "$T/net.log" || { echo "FAILED: Ana's playlist wasn't on the page's topic for $code ($topic)"; grep mqtt "$T/net.log" | tail -5; exit 1; }
grep -q "^MQTT $topic publish [0-9]* kept$" "$T/net.log" || { echo "FAILED: Ana's copy wasn't kept on the relay, sealed"; grep "^MQTT" "$T/net.log" | tail -5; exit 1; }
# (new terms not agreed to yet: no relay hears of it, however long it's open)
relays=$(grep -c '/mqtt' "$T/net.log")
NET="$NET --agreement" colrun collab-a "$(collooks 14)" 7 "collab \"Road songs\" $code"
[ "$(grep -c '/mqtt' "$T/net.log")" = "$relays" ] || { echo "FAILED, run $n: a relay was asked before the terms were agreed to"; grep '/mqtt' "$T/net.log" | tail -3; exit 1; }

# Ben opens the link: the playlist as the relay keeps it, in his library, edited together and live
colrun collab-b "openlink:$link,$(collooks 7)" 4.5 \
    'said Joined Road songs: 3 songs, edited together' "collab \"Road songs\" $code live | songs [\"Crystal Clear\", \"Glass Harbour\", \"Night Drive\"]" 'page Some(Playlist('

# both at once: Ana adds a song she found — Ben has it; Ben takes it out again and renames the playlist — Ana has that;
# Ana moves a song (Edit order) — her next send puts it back in the order every copy has, the order the songs were added
n=$((n + 1))
rm -f "$T"/log-collab-[ab]
colgo collab-a "list:0,look,look,search,type:tide,look,look,look,result:0,look,addto:0,$(collooks 13),list:0,collab:move=0-2,$(collooks 6)" 14 &
A=$!
colgo collab-b "list:0,$(collooks 15),collab:remove=3,look,look,collab:rename=Road trip,$(collooks 12)" 14 || { echo "FAILED, run $n: Ben's app stopped answering or fell over"; exit 1; }
wait $A || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
colwant collab-a 'said Added to Road songs' "collab \"Road songs\" $code live | songs [\"Crystal Clear\", \"Glass Harbour\", \"Night Drive\", \"Tide and Tether\"]" \
    "collab \"Road trip\" $code live | songs [\"Glass Harbour\", \"Night Drive\", \"Crystal Clear\"]"
colwant collab-b "collab \"Road songs\" $code live | songs [\"Crystal Clear\", \"Glass Harbour\", \"Night Drive\", \"Tide and Tether\"]" 'said Removed from Road songs'
for who in collab-a collab-b; do
    last=$(collast $who '   collab "')
    case "$last" in *"collab \"Road trip\" $code live | songs [\"Crystal Clear\", \"Glass Harbour\", \"Night Drive\"]"*) ;; *) echo "FAILED, run $n: $who ended with $last"; exit 1 ;; esac
done
echo "ok $n: Ana and Ben at once — a song added on one, taken out on the other; renamed; a song moved, put back"

# both at once again: Ana stops editing it together (her copy stays, as it is); Ben carries on — adds a song she won't get
n=$((n + 1))
rm -f "$T"/log-collab-[ab]
colgo collab-a "list:0,look,collab:stop,$(collooks 17)" 9.5 &
A=$!
colgo collab-b "list:0,look,look,look,look,search,type:clear water,look,look,look,result:0,look,addto:0,$(collooks 8)" 9.5 || { echo "FAILED, run $n: Ben's app stopped answering or fell over"; exit 1; }
wait $A || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
colwant collab-a 'said Road trip: no longer edited together here (your copy stays)'
colwant collab-b 'said Added to Road trip'
case "$(collast collab-a '   page ')" in *'lists ["Road trip (3)"]'*) ;; *) echo "FAILED, run $n: Ana's copy changed after she left: $(collast collab-a '   page ')"; exit 1 ;; esac
case "$(collast collab-a '   collab ')" in "   collab -") ;; *) echo "FAILED, run $n: Ana's playlist is still edited together"; exit 1 ;; esac
echo "ok $n: Ana left, Ben carried on"
# (each started again: as they were left)
colrun collab-a "list:0,look,look" 2.5 '   collab -' 'lists ["Road trip (3)"]'
colrun collab-b "list:0,look,look,look" 3 "collab \"Road trip\" $code live | songs [\"Crystal Clear\", \"Glass Harbour\", \"Night Drive\", \"Clear Water\"]"
# (all that while: every copy sealed — nothing the relay could read — and none sent so often the relay let it drop)
grep "^MQTT nf1/l" "$T/net.log" | grep -E "in clear!|dropped" && { echo "FAILED: a playlist's copy went to the relay unsealed, or too often"; exit 1; }
# the link typed in Search (left-f): what it is and the page's Join this playlist — nothing joined till that's pressed —;
# pressed, Search closes and the playlist is joined as the relay keeps it
colrun collab-j "search,type:$link,look,look,look,click:100:334,$(collooks 8)" 6.9 \
    'stat A playlist you edit together |' 'said Joined Road trip: 4 songs, edited together' 'page Some(Playlist('
awk '/^do click:100:334/{c=1} /collab joining|said Joining/ && !c{bad=1} END{exit bad}' "$T/log-collab-j" || { echo "FAILED, run $n: the playlist was joined before its pill was pressed"; exit 1; }

# a link whose playlist nobody has kept: given up after seven seconds, and said so; with no internet, said so at once
colrun collab-e "openlink:https://volodya-rua.github.io/NetherFlow/p/#e.ZZZZZZZZZZZZZZZZ,$(collooks 20)" 9.5 \
    'collab joining ZZZZZZZZZZZZZZZZ' "said Not found: someone in it must open NetherFlow, then try again"
NETWAS=$NET
NET=
colrun collab-n "list:0,collab:edit,look,look,openlink:$link,look" 3.5 \
    "said Couldn't connect: check your internet" 'collab "Road songs" ' ' off | songs' "said You're offline: joining needs the internet"
NET=$NETWAS

# ---------- A playlist edited together, synced everywhere (sync.rs, sync/merge.rs: the stand-in's library relay) ----------
# Ana's playlist edited together, then Sync everywhere turned on: the copy says it's edited together (its songs go by its
# own topic); her other device joins the library — and the playlist's editing there too, its songs as the topic keeps them
SCODE=TGTHERTGTHERTGTH
colrun tog-a "list:0,collab:edit,$(collooks 4),sync:on=$SCODE,$(collooks 6)" 6.4 \
    ' live | songs ["Crystal Clear", "Glass Harbour", "Night Drive"]' 'sync TGTH-ERTG-THER-TGTH | busy false | synced true'
tcode=$(sed -n 's/^   collab "Road songs" \([A-Z0-9]*\) live.*/\1/p' "$T/log-tog-a" | tail -n 1)
[ -n "$tcode" ] || { echo "FAILED, run $n: no code for Ana's playlist edited together"; exit 1; }
colrun tog-b "sync:join=$SCODE,$(collooks 9)" 5 'said Synced everywhere: 0 liked songs and 1 playlists here' \
    "collab \"Road songs\" $tcode live | songs [\"Crystal Clear\", \"Glass Harbour\", \"Night Drive\"]"
# both at once: renamed on one, a song taken out on the other — each has the other's, the copy's runs meanwhile changing
# none of it
n=$((n + 1))
rm -f "$T"/log-tog-[ab]
colgo tog-a "list:0,look,look,look,collab:rename=Road trip,$(collooks 12)" 7.8 &
A=$!
colgo tog-b "list:0,look,look,look,collab:remove=0,$(collooks 12)" 7.8 || { echo "FAILED, run $n: the other device's app stopped answering or fell over"; exit 1; }
wait $A || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
for who in tog-a tog-b; do
    last=$(collast $who '   collab "')
    case "$last" in *"collab \"Road trip\" $tcode live | songs [\"Glass Harbour\", \"Night Drive\"]"*) ;; *) echo "FAILED, run $n: $who ended with $last"; exit 1 ;; esac
done
echo "ok $n: on both of Ana's devices at once — renamed on one, a song taken out on the other"
# Ana's Stop: her copy stays, an ordinary playlist; Sync everywhere tells her other device, which leaves it too — an
# ordinary playlist of the songs she had
colrun tog-a "list:0,look,collab:stop,$(collooks 15)" 8.2 'said Road trip: no longer edited together here (your copy stays)' 'lists ["Road trip (2)"]'
case "$(collast tog-a '   collab ')" in "   collab -") ;; *) echo "FAILED, run $n: Ana's playlist is still edited together"; exit 1 ;; esac
colrun tog-b "$(collooks 10)" 5 'lists ["Road trip (2)"]'
case "$(collast tog-b '   collab ')" in "   collab -") ;; *) echo "FAILED, run $n: the other device wasn't told of the Stop: $(collast tog-b '   collab ')"; exit 1 ;; esac

# ---------- Mix with a friend ----------
# too little to go on: said so; Ana's: her name asked for, then her link — a share link marked as a mix
colrun collab-e "blend,look" 2 'said Play and like a few more songs first: the mix needs your taste'
colrun collab-m1 "blend,look,blend:Ana,$(collooks 5)" 4 'blend asking ""' '   share https://volodya-rua.github.io/NetherFlow/p/#s.' '| sheet 5 of 5 ours |'
mix=$(grep -o 'share https://volodya-rua.github.io/NetherFlow/p/#s\.[A-Za-z0-9]*\.[A-Za-z0-9_-]*' "$T/log-collab-m1" | tail -1 | cut -c7-)
# Ben opens it: "Mix with Ana" — hers and his in turn (none they both love: a link names the catalogue's songs only by
# their ids), the same song from each side once
colrun collab-m2 "openlink:$mix,$(collooks 7)" 4.5 'said Imported Mix with Ana: 8 songs, ready to play' 'lists ["Mix with Ana (8)"]' \
    'mixed "Mix with Ana" ["Crystal Clear", "Clear Water", "Glass Harbour", "Paper Moons", "Tide and Tether", "Harbour Lights", "Night Drive", "Neon Rain", "Paper Moons", "Crystal Clear"]'
