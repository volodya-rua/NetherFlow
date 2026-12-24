# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The leftovers' runs (left-f: a list's order in the language's own, Search's pills for links), read in by smoke.sh: they
# use its go, $T, $NET, $EXE and the stand-in it started. Each run in a profile of its own (lfgo).

# lfgo <profile> <presses> <seconds> <what the log must say>…: as go, in a profile folder of its own ($T/<profile>)
lfgo() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; tail -n 40 "$T/log"; exit 1; }
    done
    echo "ok $n: $acts"
}

# A list by Title in the language's own order (Windows' own for the user's language; a test's, NETHERFLOW_LANG): Swedish —
# å and ö after z, numbers by their value. Each row pressed in turn (it plays the list from there, the page closes), the
# list opened again between
mkdir -p "$T/lf-sv"
printf '%s' '{"netherflow.library":{"liked":[],"playlists":[{"id":"plf1","name":"Order","tracks":[{"trackId":"lf1","trackName":"Zebra","artistName":"Somebody","trackTimeMillis":200000},{"trackId":"lf2","trackName":"Öl","artistName":"Somebody","trackTimeMillis":200000},{"trackId":"lf3","trackName":"Track 10","artistName":"Somebody","trackTimeMillis":200000},{"trackId":"lf4","trackName":"Åsa","artistName":"Somebody","trackTimeMillis":200000},{"trackId":"lf5","trackName":"apa","artistName":"Somebody","trackTimeMillis":200000},{"trackId":"lf6","trackName":"Track 2","artistName":"Somebody","trackTimeMillis":200000}]}],"albums":[]}}' > "$T/lf-sv/store.json"
NETHERFLOW_LANG=sv-SE NET= lfgo lf-sv "list:0,sort:Title,row:0,list:0,row:1,list:0,row:2,list:0,row:3,list:0,row:4,list:0,row:5" 6.8 \
    'do row:0 -> apa |' 'do row:1 -> Track 2 |' 'do row:2 -> Track 10 |' 'do row:3 -> Zebra |' 'do row:4 -> Åsa |' 'do row:5 -> Öl |'

# Search: a list's link typed is said what it is, in the page's words, with the pill that opens it — and nothing is done
# till that's pressed: no Import, nothing searched for (no internet needed to say so)
NET= lfgo lf-l "search,type:https://open.spotify.com/playlist/roadsongs0000000000000,look,look,look" 3.2 'stat A playlist link |'
! grep -qE "bridge said|page Some\(Import\)|stat You're offline. Saved songs" "$T/log" || { echo "FAILED, run $n: a link typed was acted on, or searched for, before its pill was pressed"; grep -E "^(do|   page|   find|   bridge)" "$T/log"; exit 1; }
grep "^   page " "$T/log" | tail -n 1 | grep -qF "page Some(Search)" || { echo "FAILED, run $n: Search closed with no pill pressed"; exit 1; }
# a single song's link — Spotify's, YouTube's — is opened at once, no pill (the page's runSearch): Search closed, its box
# emptied, never searched for; with no internet, said so
NET= lfgo lf-l "search,type:https://open.spotify.com/track/crystalclear0000000000,look,look,look,search,type:https://youtu.be/vid00001003,look,look,look,search,look" 5.6 \
    "bridge said Couldn't open that song: Spotify didn't answer" "bridge said Couldn't open that song: YouTube didn't answer" 'find "" | sent ""'
! grep -q "stat You're offline. Saved songs" "$T/log" || { echo "FAILED, run $n: a song's link was searched for"; exit 1; }
