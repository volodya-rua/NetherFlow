# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- What still said "not built yet" (the notbuilt2 part) ----------
# Read in by smoke.sh: its $EXE, $T, $NET, n and the stand-in for the internet (with tests/standin_notbuilt2.py's
# artist, Fresh Paint, whose album came out ten days ago). In a profile of its own (nb2), Fresh Paint followed, so the
# runs before and after find theirs as they were.
# nb_go <presses> <seconds> <what the log must say>…
nb_go() {
    local acts="$1" secs="$2"
    shift 2
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/nb2" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|   page|   album|explore|   explore|   concert|open)" "$T/log" | tail -n 40; exit 1; }
    done
    echo "ok $n: $acts"
}
python -I - "$T/nb2" <<'EOF' || { echo "FAILED: the notbuilt2 profile wasn't made"; exit 1; }
import json, os, sys
os.makedirs(sys.argv[1], exist_ok=True)
json.dump({"netherflow.follows": [{"id": 599, "name": "Fresh Paint", "seen": ""}]}, open(os.path.join(sys.argv[1], "store.json"), "w", encoding="utf-8"))
EOF

# a live concert's page: On the Internet Archive and Licence, pressed, open the browser at the show's own page there and
# at its licence (a test only says so in its log); their names do the same
nb_go "concerts,look,showfind:stand-ins,look,look,showfound:0,look,look,click:652:257,look,click:838:257,look,showarchive,showlicence,look" 7 \
    'licence true' 'open https://archive.org/details/standins2001-06-15.sbd.flac16' 'open https://creativecommons.org/licenses/by-nc-sa/4.0/'
[ "$(grep -c '^open https://archive.org/details/standins2001-06-15.sbd.flac16' "$T/log")" = 2 ] || { echo "FAILED, run $n: On the Internet Archive didn't open its page once a press"; grep '^open' "$T/log"; exit 1; }
# Explore: the album out lately from an artist followed, pressed, opens its own page over Explore (it closed Explore
# before); Back, Explore again
nb_go "explore,look,look,look,look,click:138:715,look,look,look,back,look" 6 \
    'explore sections 6 | made 6 | fresh 1 |' 'page Some(Album("9599"))' '   album Wet Paint | songs 2 | saved false |' 'back to Some(Explore)'
[ "$(grep -E '^   page' "$T/log" | tail -n 1 | cut -d'|' -f1)" = '   page Some(Explore) ' ] || { echo "FAILED, run $n: Back on the album didn't go back to Explore"; grep -E '^(do|   page)' "$T/log" | tail -n 8; exit 1; }
# the time of day's mix: songs played at this time of day (three, five seconds each) — it's made from them, and says so
nb_go "statslisten:5,next,statslisten:5,next,statslisten:5,explore,xmix:2,look,look,look,look,look,look,look" 7 \
    '   explore sub What you play at this hour, and more like it'
grep -qE "^explore list (Morning|Afternoon|Evening|Late night) mix \| Made for you \| songs [1-9]" "$T/log" || { echo "FAILED, run $n: the time of day's mix came empty"; grep '^explore ' "$T/log" | tail -n 2; exit 1; }
rm -rf "$T/nb2"
