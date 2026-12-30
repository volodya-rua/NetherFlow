# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Play on a TV or speaker (cast.rs), pressed through: read into smoke.sh near its end (go, $T, $NET, $EXE, the stand-in).
# Nothing here asks the house's network: --cast-at sends the app's questions for TVs and speakers to one pretend device
# on this computer alone (tests/standin_cast.py on 127.0.0.1: a DLNA TV, a Google Cast speaker, a Fire TV), and none of
# them fetches what it's given.
python tests/standin_cast.py "$T/tvport" "$T/tv.log" dlna &
TV=$!
python tests/standin_cast.py "$T/spport" "$T/sp.log" cast &
SP=$!
python tests/standin_cast.py "$T/ftport" "$T/ft.log" firetv &
FT=$!
trap 'kill $STANDIN $TV $SP $FT 2>/dev/null; rm -rf "$T"' EXIT
timeout 20 bash -c "until [ -s '$T/tvport' ] && [ -s '$T/spport' ] && [ -s '$T/ftport' ]; do :; done" || { echo "FAILED: the pretend TVs didn't start"; exit 1; }

# cgo <presses> <seconds> <what the app's log must say>… [-- <what the pretend device's log must say>…]: as go, with the
# pretend device whose port file is $TVP (its log $TVL) the only one there is (DEMO= cgo …: without the demo's songs, the last song
# and its queue back; PF=<name> cgo …: another profile)
cgo() {
    local acts="$1" secs="$2" f="$T/log"
    shift 2
    n=$((n + 1))
    rm -f "$T/log"
    : >"$TVL"
    timeout 180 "$EXE" --offscreen --mute ${DEMO---demo} --size 1280x800 --profile "$T/${PF:-cast}" --log "$T/log" $NET --cast-at "127.0.0.1:$(cat "$TVP")" --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        [ "$want" = "--" ] && { f="$TVL"; continue; }
        grep -qF -- "$want" "$f" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|cast|   cast)" "$T/log" | cut -c1-200; grep -v asked "$TVL"; exit 1; }
    done
    echo "ok $n: $acts"
}
# what the pretend device was told, in order (a song by its name)
tv_did() { grep -v ' asked ' "$TVL" | cut -d' ' -f2- | sed 's/ |.*//; s/ at [0-9.]*$//' | tr '\n' ','; }
# the song back on this computer, on from where the device had it: <its name>
back_here() {
    python -c "
import re, sys
log = open(sys.argv[1], encoding='utf-8').read()
at = float(re.search(r'cast stopped .+? \| at ([0-9.]+) \| playing true', log).group(1))
t = [float(x) for x in re.findall(r'do look -> %s \| playing true \| t ([0-9.]+)' % re.escape(sys.argv[2]), log.split('cast stopped')[1])]
sys.exit(0 if t and 0.5 < at <= t[-1] < at + 4 else 'the song back here at %s, not on from %.1f' % (t[-1:], at))" "$T/log" "$1" || { echo "FAILED, run $n: this computer didn't play $1 on from where the TV had it"; exit 1; }
}
W=look,look,look,look,look

# ---------- a DLNA TV ----------
TVP=$T/tvport TVL=$T/tv.log
# a found song playing; the header's cast button: its panel looks, and the pretend TV is in it; its row pressed — the
# song moves there from where it was (its stream's address, AAC, with its name, artist and cover); Pause, Play, a place
# on the timeline and the volume, on the TV; near its end — the TV plays it out, and the next song follows there; This
# computer — the song back here, playing on from where the TV was (the TV in the list the moment it answers, the look for
# others still going on)
cgo "search,type:crystal,look,look,look,result:0,look,look,click:1067:40,$W,look,look,click:1000:183,$W,look,toggle,$W,toggle,look,look,look,seek:0.3,look,look,look,look,vol:0.4,look,look,look,seek:0.98,$W,$W,$W,$W,caststop,$W" 29.5 \
    'cast looking true | found ["Living Room TV (dlna)"] | on - |' 'cast found Living Room TV (dlna)' 'cast on Living Room TV | dlna |' 'said Playing on Living Room TV' 'now from YouTube | tag YouTube |  | here false' 'cast ended' \
    'cast stopped Living Room TV' 'said Playing on this computer again' -- \
    'SetAVTransportURI Crystal Clear | The Testers | audio/mp4 | https://rr1---sn-standin.googlevideo.com/videoplayback?id=vid00001001&itag=140 | 215 s | cover yes | from NetherFlow on a computer' \
    'ended Crystal Clear'
did=$(tv_did)
[[ "$did" =~ ^described,SetAVTransportURI\ Crystal\ Clear,Play,Seek\ 0:00:0[1-9],Pause,Play,Seek\ 0:01:04,SetVolume\ 40,Seek\ 0:03:30,ended\ Crystal\ Clear,SetAVTransportURI\ [^,]+,Play,Stop,$ ]] || { echo "FAILED, run $n: the TV was told \"$did\""; exit 1; }
# (only the pretend TV was asked, and each of the four questions three times)
[ "$(grep -c ' asked .*from 127.0.0.1\| asked mDNS ' "$TVL")" = 12 ] || { echo "FAILED, run $n: the questions for TVs weren't the four, three times each"; grep asked "$TVL"; exit 1; }
# (that one looked for while the TV played the one before it, not only once it was over)
sed '/^cast ended/q' "$T/log" | grep -q 'radio from Crystal Clear | added' || { echo "FAILED, run $n: Autoplay's next was looked for only once the TV's song was over"; grep -E "^(do|cast|radio|   radio)" "$T/log" | cut -c1-200 | tail -n 30; exit 1; }
# (Autoplay's next song, the one the TV was given, back here)
back_here "$(grep -o 'SetAVTransportURI [^|]* |' "$TVL" | tail -1 | sed 's/^SetAVTransportURI //; s/ |$//')"

# a song file (the demo's songs are): no TV can reach it — said, and the TV given nothing; This computer: it's here again
# (the TV in the list, and pressed, the moment it answers: the look for others still going on)
cgo "cast,wait:cast found,look,castpick:0,look,look,look,toggle,look,caststop,$W,look,look" 8 \
    'cast looking true | found ["Living Room TV (dlna)"]' 'cast looking false | found ["Living Room TV (dlna)"]' \
    "said Not on Living Room TV: it's saved on this computer only" "◇ it's saved on this computer only" 'cast stopped Living Room TV' 'said Playing on this computer again' -- 'described' 'Stop'
grep -q SetAVTransportURI "$TVL" && { echo "FAILED, run $n: the TV was given a song file"; exit 1; }
# (what the TV still had from the run before — its own song, its length — isn't taken for this one's)
grep -E '^do .*-> Crystal clear \|' "$T/log" | grep -v ' / 24.0 |' | grep -q . && { echo "FAILED, run $n: the song's length was the TV's"; exit 1; }

# a song saved here while a TV plays, YouTube limiting the connection (yt-refuse) as its stream for the TV is asked for: it
# waits, said so, and the TV has it once YouTube answers again (28 Dec: the music ended there). With no internet at all: it
# waits too, the others saved here not run through one after the other — a TV is given none of those either
cgo "search,type:crystal,look,look,look,save:0,look,save:1,look,save:2,$W,$W,$W" 11 'saved 3 |'
echo all > "$T/yt-refuse"
(for i in $(seq 1 200); do grep -q 'slowing this connection down: trying again in 10 s' "$T/log" 2>/dev/null && break; sleep 0.2; done; sleep 1; rm -f "$T/yt-refuse") &
cgo "cast,wait:cast found,look,castpick:0,look,look,saved,look,row:0,$(printf 'look,%.0s' $(seq 1 43))look" 22 'status ◌ YouTube is slowing this connection down: trying again in 10 s' 'now from YouTube | tag YouTube |  | here false' -- 'SetAVTransportURI Crystal '
rm -f "$T/yt-refuse"
NET_TV=$NET NET=""
cgo "cast,wait:cast found,look,castpick:0,look,look,saved,look,row:0,$(printf 'look,%.0s' $(seq 1 14))look" 9 "status ◌ waiting for the internet: it carries on when it's back" -- 'described'
NET=$NET_TV
[ "$(sed '1,/^do row:0/d' "$T/log" | grep -c '^play ')" -le 1 ] || { echo "FAILED, run $n: with no internet the TV's list ran through"; grep -E "^(do|play|failed|cast|   status)" "$T/log"; exit 1; }

# a song that streams, then one saved here, both on the TV; This computer: the saved one's file plays on here (30 Dec: the
# streamed one did, under its name)
cgo "cast,wait:cast found,look,castpick:0,look,look,search,type:crystal,look,look,look,result:4,$W,$W,saved,look,row:0,$W,$W,caststop,$W" 19 'now from YouTube | tag YouTube |  | here false' -- 'SetAVTransportURI Crystal '
did=$(grep -o 'SetAVTransportURI [^|]* |' "$TVL" | sed 's/^SetAVTransportURI //; s/ |$//')
[ "$(wc -l <<< "$did")" = 2 ] && [ "$(uniq <<< "$did" | wc -l)" = 2 ] || { echo "FAILED, run $n: the TV wasn't given two songs"; echo "$did"; exit 1; }
sed '1,/^cast stopped/d' "$T/log" | grep -q 'tag Saved | .* | here true' || { echo "FAILED, run $n: not the saved song's own file, back here"; grep -E "^(do|cast|stream|   sound quality)" "$T/log" | cut -c1-200 | tail -n 14; exit 1; }
back_here "$(tail -1 <<< "$did")"

# a song the TV won't take, after one it played (tv-refuse beside its port file): on to the next, as here
echo 'Crystal Garden' > "$T/tv-refuse"
cgo "cast,wait:cast found,look,castpick:0,look,look,saved,look,row:0,$W,$W,next,$W,$W,$W,look" 14 "said Crystal Garden wouldn't load: on to the next" -- 'refused /ctl/av SetAVTransportURI'
rm -f "$T/tv-refuse"
did=$(sed 's/.*refused .ctl.av.*/x refused | /' "$TVL" | grep -v ' asked ' | cut -d' ' -f2- | sed 's/ |.*//' | grep -E '^(Set|refused)' | tr '\n' ',')
[[ "$did" =~ ^SetAVTransportURI\ Crystal\ [A-Z][a-z]+,refused,SetAVTransportURI\ Crystal\ [A-Z][a-z]+,$ ]] || { echo "FAILED, run $n: the TV was told \"$did\""; grep -E "^(do|play|failed|cast|   status)" "$T/log"; exit 1; }

# Autoplay's list kept, two of the listener's own files among its songs, and a TV: the one that stands next already is said and
# passed over, the one that waits isn't put next at all — the music goes on there (a profile of its own: the other one's YouTube rests)
PF=own cgo "search,type:crystal,look,look,look,result:0,look,look,look,queue,rest:6,look" 14 '| rows 7 |'
python - "$T/own/store.json" "$(pwd -W 2>/dev/null || pwd)/tests/tune.flac" <<'END'
import json, sys
s = json.load(open(sys.argv[1], encoding="utf-8"))
last = s["netherflow.last"]
own = [{"trackId": "own%d" % n, "trackName": "Own Tune %d" % n, "artistName": "The Testers", "src": sys.argv[2]} for n in (1, 2)]
last["q"].insert(last["n"] + 1, own[0])
last["auto"]["i"].append("own1")
last["auto"]["m"].insert(0, own[1])
json.dump(s, open(sys.argv[1], "w", encoding="utf-8"))
END
PF=own DEMO= cgo "cast,wait:cast found,look,castpick:0,$W,next,$W,$W,next,$W,$W,look" 17 "said Not on Living Room TV: it's saved on this computer only"
did=$(grep '^play ' "$T/log" | cut -d' ' -f2 | tr '\n' ' ')
[[ "$did" =~ ^([^\ ]+\ )?Own\ [^\ ]+\ [^\ ]+\ $ ]] && [ "$(grep -o Own <<< "$did" | wc -l)" = 1 ] && [ "$(grep -o 'SetAVTransportURI [^|]*' "$TVL" | sort -u | wc -l)" -ge 2 ] || { echo "FAILED, run $n: a song file among Autoplay's stopped the music on the TV: $did"; grep -E "^(do|play|failed|said|cast|   status)" "$T/log" | cut -c1-200; grep -v asked "$TVL" | cut -c1-120; exit 1; }
# … the other one played here, paused, and the TV picked: nothing starts by itself; Play pressed, on to the next one there
PF=own DEMO= cgo "next,$W,next,$W,toggle,look,cast,wait:cast found,look,castpick:0,$W,$W,toggle,$W,$W,look" 19 "said Not on Living Room TV: it's saved on this computer only"
did=$(grep '^play ' "$T/log" | cut -d' ' -f2 | tr '\n' ' ')
[[ "$did" =~ ^[^\ ]+\ Own\ [^\ ]+\ $ ]] && grep '^do look' "$T/log" | tail -n 12 | head -n 1 | grep -q 'Own Tune 2 | playing false' && grep '^do look' "$T/log" | tail -n 1 | grep -q '| playing true' \
    || { echo "FAILED, run $n: a paused song file of Autoplay's, a TV picked: $did"; grep -E "^(do|play|failed|said|cast|   status)" "$T/log" | cut -c1-200; exit 1; }

# ---------- a Google Cast speaker ----------
TVP=$T/spport TVL=$T/sp.log
# found by mDNS, spoken to over TLS: the Default Media Receiver opened on it, the song loaded from where it was, Pause,
# Play, a place, another from Windows' media box (smoke-mediabox.sh), the volume (moved: the profile kept the last
# run's 40 %); This computer — its receiver closed, the song back here
cgo "search,type:crystal,look,look,look,result:0,look,look,cast,$W,look,look,castpick:0,$W,look,toggle,$W,toggle,look,look,look,seek:0.3,look,look,look,look,mediakey:seekto=43,look,look,vol:0.6,look,look,look,caststop,$W" 23 \
    'cast found Den speaker (cast)' 'cast on Den speaker | cast |' 'said Playing on Den speaker' 'cast stopped Den speaker' -- \
    'LOAD Crystal Clear | The Testers | audio/mp4 | https://rr1---sn-standin.googlevideo.com/videoplayback?id=vid00001001&itag=140 | 215 s | cover yes | at '
did=$(tv_did)
[[ "$did" =~ ^CONNECT\ receiver-0,LAUNCH\ CC1AD845,CONNECT\ web-5,LOAD\ Crystal\ Clear,PAUSE,PLAY,SEEK\ 64.5,SEEK\ 43.0,SET_VOLUME\ 0.60,STOP,$ ]] || { echo "FAILED, run $n: the speaker was told \"$did\""; exit 1; }
back_here "Crystal Clear"

# ---------- a Fire TV ----------
TVP=$T/ftport TVL=$T/ft.log
# found by DIAL, without NetherFlow open on it: its row says so; pressed — NetherFlow opened on it (the origin the TV
# allows), and once it's in the list the song plays there: once, though it was pressed twice (an older press's look is old news)
cgo "search,type:crystal,look,look,look,result:0,look,look,cast,$W,look,look,castpick:0,look,castpick:0,look,$W,$W,$W,$W,caststop,look" 18.8 \
    'cast found Fire TV Stick (firetv)' 'note Opening NetherFlow on Fire TV Stick…' 'cast on Fire TV Stick | dlna |' 'cast stopped Fire TV Stick' -- \
    'described (DIAL)' 'opened NetherFlow | origin package:io.github.volodya_rua.netherflow' 'SetAVTransportURI Crystal Clear | The Testers | audio/mp4 |'
[ "$(grep -c 'SetAVTransportURI' "$TVL")" = 1 ] || { echo "FAILED, run $n: the Fire TV pressed twice was given the song more than once"; grep -v asked "$TVL"; exit 1; }
