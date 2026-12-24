# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Follow artists; smart playlists (follow.rs) ----------
# Read in by smoke.sh: its $EXE, $T, $NET, n and the stand-in for the internet. In profiles of their own — fw, the
# artists followed; fs, made below with songs played, liked and kept — so the runs before and after find theirs as
# they were. fs runs without --demo: nothing plays by itself there, nothing is counted before its lists are looked at.
# fo_go <profile> <presses> <seconds> <what the log must say>…
fo_go() {
    local prof="$1" acts="$2" secs="$3" demo=--demo
    shift 3
    [ "$prof" = fs ] && demo=
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute $demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|   page|   status|   follows|   smart|follow|notify)" "$T/log" | tail -n 60; exit 1; }
    done
    [ ${#acts} -gt 160 ] && acts="${acts:0:157}..."
    echo "ok $n: $acts"
}
# (the last line of the log that has these words)
fo_last() { grep -F -- "$1" "$T/log" | tail -n 1; }

# nobody followed: nothing looked for. An artist's page (Crystal Fen, from a search): Follow pressed — Following, said;
# what's out already isn't news: their newest album's day is kept
fo_go fw "followcheck,search,type:crystal,look,look,look,look,artist:0,look,look,click:655:257,look,look" 7 'follow look skipped: nobody followed' \
    'follows [] | seen [] | looked never | button Follow' "said Following Crystal Fen: you'll hear about their new music" \
    'follows ["Crystal Fen"] | seen ["2020-03-01T12:00:00Z"] | looked never | button Following'
# (started again: kept) Following pressed: not any more; then followed again
fo_go fw "search,type:crystal,look,look,look,look,artist:0,look,look,click:655:257,look,follow,look,look" 7 \
    'follows ["Crystal Fen"] | seen ["2020-03-01T12:00:00Z"] | looked never | button Following' 'said Not following Crystal Fen' 'follows [] | seen [] | looked never | button Follow'
[ "$(fo_last '   follows')" = '   follows ["Crystal Fen"] | seen ["2020-03-01T12:00:00Z"] | looked never | button Following' ] || { echo "FAILED, run $n: followed again, not Following: $(fo_last '   follows')"; exit 1; }
# a second artist, after the first
fo_go fw "search,type:neon,look,look,look,look,artist:0,look,look,follow,look,look" 6 'artist Neon & the 808s' \
    'follows ["Crystal Fen", "Neon & the 808s"] | seen ["2020-03-01T12:00:00Z", "2023-03-01T12:00:00Z"] | looked never | button Following'
# new music looked for by itself 30 s after the start, as the page does (the last looks set back to 2019 first): what
# came out since is said — here and as the system's notification — and the last looks move on to it
looks=$(printf 'look,%.0s' $(seq 76))
fo_go fw "followback:2019-01-01T00:00:00.000Z,${looks%,}" 32 'follow look at 30 s: 2 artists' 'follow looked: 2 of 2 artists answered, 3 new' \
    'said New from Crystal Fen: Crystal Fen (and 2 more) | in Explore' 'notify NetherFlow | New from Crystal Fen: Crystal Fen (and 2 more) | follow' \
    'follows ["Crystal Fen", "Neon & the 808s"] | seen ["2020-03-01T12:00:00Z", "2023-03-01T12:00:00Z"] | looked lately'
# (started again) never twice within six hours; offline, not at all
fo_go fw "followcheck,look" 2.5 'follow look skipped: looked within six hours'
NET= fo_go fw "followback:2019-01-01T00:00:00.000Z,followcheck,look" 2.5 'follow look skipped: offline'
# Explore: new music from the artists followed (and played) — both asked for
rm -f "$T/net.log"
fo_go fw "explore,look,look,look,look" 3.5 'explore sections 6'
for who in "Crystal Fen" "Neon & the 808s"; do
    grep -qF "\"term\": \"$who\", \"entity\": \"musicArtist\"" "$T/net.log" || { echo "FAILED, run $n: Explore didn't ask for $who, who is followed"; cat "$T/net.log"; exit 1; }
done
echo "ok: Explore asks for the artists followed"

# the smart playlists' profile: songs played (one on a synced phone too, and an episode, which never counts), liked,
# in a playlist, heard by Autoplay — this month, the one before, and long ago
python -I - "$T/fs" <<'EOF' || { echo "FAILED: the smart playlists' profile wasn't made"; exit 1; }
import datetime, json, os, sys
d = datetime.date.today()
mon, prev, old = d.strftime("%Y-%m"), (d.replace(day=1) - datetime.timedelta(days=1)).strftime("%Y-%m"), "%d-01" % (d.year - 2)
WHO = {501: ("The Testers", "Pop"), 503: ("Lumen Vale", "Alternative"), 505: ("Crystal Fen", "Indie Pop")}
def song(sid, name, who, album, al, secs):
    return {"trackId": str(sid), "trackName": name, "artistName": WHO[who][0], "collectionName": al, "trackTimeMillis": secs * 1000, "artistId": who, "primaryGenreName": WHO[who][1],
            "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/100x100bb.jpg" % album, "previewUrl": "https://audio-ssl.itunes.apple.com/preview/%d.m4a" % sid}
A = song(1001, "Crystal Clear", 501, 9001, "Crystal Clear", 215)
B = song(1003, "Glass Harbour", 501, 9001, "Crystal Clear", 201)
C = song(1004, "Tide and Tether", 501, 9001, "Crystal Clear", 187)
D = song(1011, "Harbour Lights", 503, 9004, "Harbour Lights", 262)
E = song(1012, "Clear Skies Over the Harbour", 503, 9004, "Harbour Lights", 240)
F = song(1100, "Crystal Garden", 505, 9006, "Crystal Fen", 170)
G = song(1005, "Clear Water", 501, 9001, "Crystal Clear", 244)
I = song(1103, "Crystal Avenue", 505, 9006, "Crystal Fen", 191)
key = lambda t: (t["trackName"] + "|" + t["artistName"]).lower()
mine = {"d": {}, "h": [0] * 24, "artists": {}, "genres": {}, "songs": {
    key(A): {"t": A, "n": 6, "m": {mon: 300}, "p": [0, 300, 0, 0]},
    key(B): {"t": B, "n": 1, "m": {prev: 150}, "p": [150, 0, 0, 0]},
    key(C): {"t": C, "n": 8, "m": {old: 900}, "p": [0, 0, 0, 900]},
    key(D): {"t": D, "n": 2, "m": {old: 200}, "p": [50, 0, 0, 150]},
    "an episode|a show": {"t": {"trackId": "ep1", "trackName": "An Episode", "artistName": "A Show", "kind": "episode"}, "n": 10, "m": {mon: 999}, "p": [0, 0, 0, 999]}}}
phone = {"songs": {key(B): {"t": B, "n": 2, "m": {prev: 250}, "p": [0, 250, 0, 0]}}}
store = {"netherflow.stats": {"mine": mine, "others": {"phone": phone}},
         "netherflow.library": {"liked": [A, D, E, G], "playlists": [{"id": "pl-kept", "name": "Kept", "tracks": [F, E, I]}], "albums": []},
         "netherflow.autoplay.mem": {"heard": [key(G)], "taste": {}}}
os.makedirs(sys.argv[1], exist_ok=True)
json.dump(store, open(os.path.join(sys.argv[1], "store.json"), "w", encoding="utf-8"))
EOF
# the library's Smart playlists: those with songs, each filled as the page fills it; the first card pressed opens its
# page, Esc the library again; each one's page
fo_go fs "library,look,hover:640:500,wheel:-1500,look,look,click:140:587,look,key:Escape,look,smart:repeat,look,smart:forgotten,look,smart:night,look,smart:liked,look,smart:unplayed,look,smart:top,look" 9.5 \
    '   smart On repeat 2 | Forgotten favourites 2 | Late nights 2 | Recently liked 4 | Not played yet 3 | All-time top 3' \
    'page Some(Smart("repeat"))' 'smart page On repeat | songs 2 | Crystal Clear, Glass Harbour' \
    'smart page Forgotten favourites | songs 2 | Tide and Tether, Harbour Lights' 'smart page Late nights | songs 2 | Tide and Tether, Harbour Lights' \
    'smart page Recently liked | songs 4 | Crystal Clear, Harbour Lights, Clear Skies Over the Harbour, Clear Water' \
    'smart page Not played yet | songs 3 | Clear Skies Over the Harbour, Crystal Garden, Crystal Avenue' \
    'smart page All-time top | songs 3 | Tide and Tether, Glass Harbour, Crystal Clear'
[ "$(sed -n '/^do key:Escape/,$p' "$T/log" | grep -m1 '^   page' | cut -d'|' -f1)" = '   page Some(Library) ' ] || { echo "FAILED, run $n: Esc on a smart playlist's page didn't go back to the library's folders"; grep -E '^(do|   page)' "$T/log"; exit 1; }
# its page's buttons, pressed: Road trip — its menu, by the button (trip.rs); Save to Library — a playlist of the library's, opened
fo_go fs "smart:repeat,look,click:878:257,look,click:703:257,look" 4 'trip menu On repeat | 2 songs | by 878,257' 'said Added to On repeat' 'page Some(Playlist(' '"On repeat (2)"'
# Play all: the list from its first song, the page shut; a song pressed plays the list from it (the rest after it, then
# round); Shuffle (the last run here: what's played is counted from now on)
fo_go fs "smart:repeat,look,click:431:257,look,look,smart:repeat,look,click:500:407,look,look,smart:liked,look,click:548:257,look,look" 7.5 \
    'do look -> Crystal Clear |' 'qi 0 of 2' 'from Some(Smart("repeat"))' 'do look -> Glass Harbour |' 'from Some(Smart("liked"))'
[ "$(fo_last '   page' | cut -d'|' -f1)" = '   page None ' ] || { echo "FAILED, run $n: the page didn't shut when its list played"; exit 1; }
