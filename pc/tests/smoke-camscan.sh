# The scanner's live camera, in all three of its places: read into smoke.sh near its end (go, $T, $NET, $EXE, the
# stand-in). Never the real camera (its light would come on): NETHERFLOW_FAKE_CAMERA stands in for it — a picture of a
# code, a folder of them in turn, or "none" / "denied" as Windows would say.

# cmgo <fake camera> <presses> <seconds> <what the log must say>…: as go, the stand-in camera showing <fake camera>
cmgo() {
    local cam="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    NETHERFLOW_FAKE_CAMERA="$cam" timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/camscan" --log "$T/log" $NET $CMMORE --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do |   scan |   panel |   sync )" "$T/log" | tail -n 30; exit 1; }
    done
    echo "ok $n: $acts"
}
cmlooks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }

# Listen together's "Scan the code": the camera shows a session's code — read as soon as it's in view, joined; the
# camera off with the scanner
cmgo tests/pic-qr-tg.png "together,look,tg:scan,$(cmlooks 8)" 6 \
    'scan camera saw https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ' 'scan opened https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ' 'code ABC-DEF-GHJ' 'camera off'
# Sync's "Scan a code": a library code in view — joined, Sync's panel open
cmgo tests/pic-qr-lib.png "syncpanel,look,sync:scan,$(cmlooks 8)" 6 'scan camera saw netherflow-library:1/ABCDEFGHJKMNPQRS' 'scan opened library ABCDEFGHJKMNPQRS' 'panel Some(Sync)'
# Import's "Scan a QR code", the camera a folder of frames: first a code that isn't one of the services' (said once,
# the camera still on), then a Spotify album's — imported
mkdir -p "$T/camdir" && cp tests/pic-qr-other.png "$T/camdir/a.png" && cp tests/pic-qr.png "$T/camdir/b.png"
cmgo "$T/camdir" "importpage,scan,$(cmlooks 10)" 7 \
    "scan said Not opened: that isn't a music link NetherFlow knows." \
    'scan opened https://open.spotify.com/album/roadalbum0000000000000' 'bridge said Imported Crystal Clear: 11 songs, ready to play'
[ "$(grep -cF "scan said Not opened: that isn't a music link" "$T/log")" = 1 ] || { echo "FAILED: the camera's same code was said more than once"; exit 1; }
# live in its square while it looks; Esc: the scanner shut, the camera let go
CMMORE="--shot $T/camscan.png --at 3" cmgo tests/pic-qr-other.png "importpage,scan,$(cmlooks 6)" 4 'camera live'
cmgo tests/pic-qr-other.png "importpage,scan,$(cmlooks 4),key:Escape,look,look" 5 'camera live' 'scan open false | note'
grep -E '^   scan open false.*camera off' "$T/log" >/dev/null || { echo "FAILED: the camera stayed on after the scanner closed"; exit 1; }
[ -s "$T/camscan.png" ] && cp "$T/camscan.png" ./camscan.png
# no camera, and Windows' privacy setting keeping it: said plainly, Choose a picture still there
cmgo none "importpage,scan,look,look" 4 'note No camera here. Choose a picture of the code instead.'
cmgo denied "together,look,tg:scan,look,look" 4 "note Camera not allowed." '| for Together | camera off'
