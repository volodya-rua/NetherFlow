# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the left-e part: what the speeds and trip parts left — a podcast's Ogg episodes, its end and clock at a
# speed, Smooth mix and episodes, a road trip's lyrics with no internet, Drive mode over the page and the mic's glow.
# Read in by smoke.sh: its $EXE, $T, $NET, n and the stand-in for the internet (a show in Ogg files:
# tests/standin_left_e.py). Each run in a profile of its own (le_go), so the runs before and after find theirs as they were.

# le_go <profile> <presses> <seconds> <what the log must say>…: as go, in $T/<profile>; le_more: the app's flags besides
le_more=()
le_go() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    # (Windows' ML, when the voice pack runs, talks on stderr: kept aside)
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET "${le_more[@]}" --do "$acts" --quit "$secs" 2>"$T/err" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; tail -5 "$T/err"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|episode|play|err|mix|   status|   saved|   lyrics|   voice|   drive)" "$T/log" | tail -n 40; exit 1; }
    done
    [ ${#acts} -gt 160 ] && acts="${acts:0:157}..."
    echo "ok $n: $acts"
}
# (the time shown <k> presses after the last <press>; how many presses after it till <song> played — as smoke-speeds.sh's)
le_at() { awk -v m="^do $1" -v k="$2" '/^do / { d[++n] = $0; if ($0 ~ m) last = n } END { s = d[last + k]; sub(/.*\| t /, "", s); sub(/ \/.*/, "", s); print s }' "$T/log"; }
le_till() { awk -v m="^do $1" -v s="-> $2 |" '/^do / { d[++n] = $0; if ($0 ~ m) last = n } END { for (i = last; i <= n; i++) if (index(d[i], s)) { print i - last; exit } }' "$T/log"; }
le_looks() { printf ',look%.0s' $(seq "$1"); }

# A podcast whose episodes are Ogg files, through the app's door (Windows has no reader of its own for Ogg: the sound
# engine reads the door's address as Linux does — sound/src/http.rs): the .opus one plays, its clock moving to its 6 s,
# and sought to half way; then the .ogg (Vorbis) one
le_go le-o "podcasts,look,showfind:formats,look,look,showfound:0,look,look,showep:0,look,look,look,look,seek:0.5,look,look" 7.5 \
    'episode Episode 2: Opus | podcast | from 0 | audio/ogg | https://media.standin.example/open-formats/2.opus' 'do look -> Episode 2: Opus | playing true | t 1.' \
    'do seek:0.5 -> Episode 2: Opus | playing true | t 3.0 / 6.0' 'do look -> Episode 2: Opus | playing true | t 3.'
! grep -q '^err' "$T/log" || { echo "FAILED, run $n: the .opus episode didn't play"; grep '^err' "$T/log"; exit 1; }
le_go le-o "podcasts,look,showfind:formats,look,look,showfound:0,look,look,showep:1,look,look,look,look,look" 6.5 \
    'episode Episode 1: Vorbis | podcast | from 0 | audio/ogg | https://media.standin.example/open-formats/1.ogg' 'do look -> Episode 1: Vorbis | playing true | t 1.'
! grep -q '^err' "$T/log" || { echo "FAILED, run $n: the .ogg episode didn't play"; grep '^err' "$T/log"; exit 1; }
# at 2× (Speed pressed four times): its clock runs two seconds a second between the engine's words too, and it plays to
# its very end — three seconds on, the next episode begins, at 2× as well
le_go le-o "podcasts,look,showfind:formats,look,look,showfound:0,look,look,showspeed,showspeed,showspeed,showspeed,look,showep:0$(le_looks 12)" 9.5 \
    'status ◆ podcast | 2× | from Some(Podcasts)' 'play Episode 1: Vorbis'
ends=$(le_till showep:0 "Episode 1: Vorbis")
[ "${ends:-0}" -ge 7 ] && [ "$ends" -le 10 ] || { echo "FAILED, run $n: at 2× the 6 s episode took ${ends:-over 12} presses to end, not 8 (3 s)"; grep -E "^do " "$T/log" | tail -14; exit 1; }
from=$(le_at showep:0 1)
at=$(le_at showep:0 6)
awk -v a="$from" -v b="$at" 'BEGIN { exit !(b - a >= 3.4 && b - a <= 4.6) }' || { echo "FAILED, run $n: at 2× the time shown went from $from to $at in 2 s"; exit 1; }

# Smooth mix on, an episode near its end (at 2×): nothing readied for the next in the engine's other player — no YouTube
# upload in an episode's place, nothing at 1× —; the next episode plays its own sound, at its speed (the page's mix
# leaves episodes out)
le_go le-m "set:Smooth mix=On,podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showspeed,showspeed,showspeed,showspeed,look,showep:0,look,look,seek:0.9$(le_looks 18)" 15 \
    'status ◆ podcast | 2× | from Some(Podcasts)' 'episode Episode 11: Last orders | podcast | from 0 | audio/mpeg | https://media.standin.example/made-up-show/11.mp3'
! grep -q '^mix ' "$T/log" || { echo "FAILED, run $n: Smooth mix took an episode in"; grep -E "^(mix|stream|episode)" "$T/log"; exit 1; }
grep -A 2 '^episode Episode 11' "$T/log" | grep -q '^play Episode 11: Last orders' || { echo "FAILED, run $n: the next episode didn't play its own"; grep -E "^(play|stream|episode)" "$T/log"; exit 1; }

# A road trip's songs are saved with their lyrics (the page's "with its lyrics"): kept beside the song's file; started
# again with NO internet, the song plays from this device with them — not "you're offline"
le_go le-t "search,type:crystal,look,look,look,result:0,like,liked,look,trip,look,tripgo:0$(le_looks 8)" 8.5 \
    'trip said Road trip: 1 song,' 'saved 1 | Crystal Clear whole'
grep -q '"kind":"word-synced lyrics"' "$T/le-t/saved/1001.lyrics" 2>/dev/null || { echo "FAILED, run $n: the road trip's song was saved without its lyrics"; ls -la "$T/le-t/saved"; exit 1; }
net_le="$NET"
NET=""
le_go le-t "liked,look,row:0,look,look,seek:0.09,look,look,look" 5 'status ◆ saved on this device | from Some(Liked)' \
    'lyrics Crystal Clear | word-synced lyrics | lines 24 | words true | from The Testers — Crystal Clear (AMLL)' 'line 0 "Morning light on the window pane"'
NET="$net_le"
# Remove download: its lyrics go with it
le_go le-t "saved,look,unsave:0,look" 3 'saved 0 | Crystal Clear removed'
[ ! -e "$T/le-t/saved/1001.lyrics" ] || { echo "FAILED, run $n: a removed download's lyrics were left"; ls -la "$T/le-t/saved"; exit 1; }

# Drive mode over the whole window: what's under it isn't drawn — a list opened under it (Liked songs) looks up no
# lyrics marks for its rows till Drive mode's Exit, then it does
le_go le-d "search,type:crystal,look,look,look,result:0,like,result:1,like" 5 'liked 2'
le_go le-d "drive,look,look,liked$(le_looks 5),driveexit$(le_looks 4)" 6.5 'page Some(Liked)' 'drive Crystal clear |'
sed '/^do driveexit/q' "$T/log" | grep -q '^   lyrics marks' && { echo "FAILED, run $n: the page under Drive mode was drawn (its rows' lyrics marks looked up)"; grep -E "^(do|   lyrics marks)" "$T/log"; exit 1; }
sed -n '/^do driveexit/,$p' "$T/log" | grep -q '^   lyrics marks 1001 synced' || { echo "FAILED, run $n: the list wasn't drawn again after Drive mode"; grep -E "^(do|   lyrics marks)" "$T/log"; exit 1; }

# "Hey NetherFlow" listening (the voice pack and a recording of silence in the microphone's place): Drive mode opening
# over the header — the frame after it opens, in its fade — shows no glowing mic over it (the mood's colour in
# it; Smoke and Auto, grey there: the first look's violet stands behind the mic)
vp_files="${NETHERFLOW_VOICE_FILES:-$HOME/netherflow-test-files/voice}"
if [ ! -f "$vp_files/tiny/onnx/encoder_model_int8.onnx" ] || ! command -v cygpath >/dev/null; then
    echo "left-e: the mic's glow under Drive mode skipped (Windows and a copy of the voice pack's files are needed)"
else
mkdir -p "$T/le-v/voice/tiny"
cp "$vp_files"/tiny/onnx/{encoder_model_int8,decoder_model_merged_int8}.onnx "$vp_files/tiny/tokenizer.json" "$T/le-v/voice/tiny/"
printf '%s' '{"netherflow.wake":"On","netherflow.heyok":"1","netherflow.heyasked":"1","netherflow.theme":"Smoke","netherflow.mood":"Auto"}' > "$T/le-v/store.json"
python -I - "$T/le-quiet.wav" <<'EOF'
import sys, wave
w = wave.open(sys.argv[1], "wb")
w.setnchannels(1), w.setsampwidth(2), w.setframerate(16000)
w.writeframes(bytes(2 * 16000 * 10))
w.close()
EOF
le_more=(--mic "$T/le-quiet.wav" --shot "$T/le-hey.png" --at 3)
le_go le-v "look,look,look,look,look,drive,look" 4 'hey on listening' 'do drive -> '
le_more=()
python -I - "$T/le-hey.png" <<'EOF' || { echo "FAILED, run $n: the mic glowed over Drive mode"; exit 1; }
import struct, sys, zlib
# (the shot's pixels, a PNG as the app writes it: 8-bit RGBA, not interlaced — its rows unfiltered down to the mic's)
b = open(sys.argv[1], "rb").read()
w = struct.unpack(">I", b[16:20])[0]
data, i = b"", 8
while i < len(b):
    k, kind = struct.unpack(">I4s", b[i:i + 8])
    data += b[i + 8:i + 8 + k] if kind == b"IDAT" else b""
    i += 12 + k
raw, st, up, rows = zlib.decompress(data), w * 4, bytearray(w * 4), []
for y in range(56):
    f, r = raw[y * (st + 1)], bytearray(raw[y * (st + 1) + 1:(y + 1) * (st + 1)])
    for x in range(st):
        a, c, u = (r[x - 4], up[x - 4], up[x]) if x >= 4 else (0, 0, up[x])
        p = a + u - c
        paeth = a if abs(p - a) <= abs(p - u) and abs(p - a) <= abs(p - c) else u if abs(p - u) <= abs(p - c) else c
        r[x] = (r[x] + (0, a, u, (a + u) // 2, paeth)[f]) & 255
    rows.append(r)
    up = r
# the header's mic (its middle at 772, 40): grey as the header's other buttons, not the mood's colour a glow is drawn in
most = max(max(rows[y][x * 4:x * 4 + 3]) - min(rows[y][x * 4:x * 4 + 3]) for y in range(26, 55) for x in range(758, 787))
sys.exit(0 if most < 60 else 1)
EOF
fi
