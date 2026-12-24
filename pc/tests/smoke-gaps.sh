# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The gaps part's runs (an Explore list's "from" after a restart; Disco's word gaps in Drive mode's title; the speakers
# picked in the current app, after its library is brought over; a moving picture played as it's shown, still while the
# window is minimised), read in by smoke.sh: they use its $T, $NET, $EXE and the stand-in it started (Explore's YouTube
# Music: standin_explore.py's). Each run in a profile of its own (gpgo): what one keeps isn't seen by the others — but by
# the restart's.
GAPS_T=$T
T=$GAPS_T/gaps
mkdir -p "$T"
GT=$(cygpath -m "$PWD/tests" 2>/dev/null || echo "$PWD/tests")

# gpgo <profile> <--demo, or ""> <presses> <seconds> <what the log must say>…: as go, in a profile folder of its own
# ($T/<profile>); GP_MORE: more flags (--current-app)
gpgo() {
    local prof="$1" demo="$2" acts="$3" secs="$4"
    shift 4
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute $demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET $GP_MORE --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do |   (pictures|page|drive|takeover|playing|newest|status) |explore )" "$T/log" | tail -n 30; exit 1; }
    done
    [ ${#acts} -gt 160 ] && acts="${acts:0:157}..."
    echo "ok $n: $acts"
}
gpfail() { echo "FAILED, run $n: $1"; exit 1; }
# looks <n>: n looks in a row (one every 0.4 s)
gplooks() { local s=look i; for ((i = 1; i < $1; i++)); do s="$s,look"; done; echo "$s"; }

# An Explore list's "from" after a restart (without --demo: its songs would take the place of the list kept): a chart's
# first song played from it — kept with the last song as the page keeps it (k "yt", the list's key, label, name and
# picture); started again, the player says "from Top 100 Songs", and that pressed opens the list again
gpgo gx "" "explore,look,look,look,xchart:0,look,look,xrow:0,look,look,look" 6 \
    'explore list Top 100 Songs | Chart | songs 31' 'play Crystal Clear | The Testers' 'from Some(Explore)' '   playing from Top 100 Songs'
grep -qF '"v":"yt"' "$T/gx/store.json" && grep -qF '"k":"yt","key":"pl:' "$T/gx/store.json" && grep -qF '"label":"Chart","title":"Top 100 Songs"' "$T/gx/store.json" ||
    gpfail "the list played from wasn't kept with the last song: $(grep -o '"netherflow.last":.\{0,240\}' "$T/gx/store.json")"
gpgo gx "" "look,look,click:600:755,look,look,look" 3.5 'do look -> Crystal Clear | playing false' '   playing from Top 100 Songs' 'page Some(Explore)' 'explore list Top 100 Songs | Chart | songs 31'
sed -n '1,/^do click:600:755/p' "$T/log" | grep -q '^   playing from Top 100 Songs' || gpfail "the player didn't say where it was from before it was pressed"
# (a list made on the spot — Trending — isn't kept, as the page's: no "from" after a restart)
gpgo gx "" "explore,look,look,look,xtrend,look,look,xrow:0,look,look" 5 'explore list Trending | Trending | songs 12' '   playing from Trending'
gpgo gx "" "look,look" 2 'playing false'
! grep -q '^   playing from' "$T/log" || gpfail "Trending's songs were said to be from it after a restart"

# Disco's word gaps in Drive mode's title, as the page's .dv-title (its --ws): another lyrics font has none; Disco's
# .12 em more between its words (as laid out: on whole pixels, so within one of it)
gpgo gd --demo "set:Drive mode=Start,look,key:Escape,look,set:Lyrics font=Disco,set:Drive mode=Start,look,look" 4.5 '   drive Crystal clear |'
plain=$(sed -n '/^do key:Escape/q;p' "$T/log" | grep -o 'title gap [0-9.]*' | tail -n 1 | cut -d' ' -f3)
disco=$(grep -o 'title gap [0-9.]*' "$T/log" | tail -n 1 | cut -d' ' -f3)
awk -v a="$plain" -v b="$disco" 'BEGIN { exit !(a != "" && b != "" && a < 0.04 && b > 0.09) }' || gpfail "Drive mode's title: word gaps of ${plain:-none} em, then ${disco:-none} with Disco"

# The speakers picked in the current app (kept there as its browser's own code for them, which names no speaker here —
# the page never kept their name): Default here, and said, till they're picked here (Equalizer › Play on)
python -I tests/current_app.py make "$T/ca" whole || gpfail "the current app's stand-in wasn't made"
GP_MORE="--current-app $T/ca"
gpgo gs --demo "look,takeover:yes,look,look,look,eq,look" 4.5 \
    "Pick your speakers again in Equalizer › Play on." '| play on Default |'
GP_MORE=
! grep -qF '"netherflow.sink"' "$T/gs/store.json" || gpfail "the current app's code for its speakers was kept here"

# A moving picture played as it's shown: an animated PNG of 1920 x 1080 (made here: 24 frames a second, a bar going
# across), each frame made for the window as it comes — too many to keep, so made as shown, never more than one waiting
# —, the one on screen going on with the time; minimised (the tests' fold), it stands still: none shown, none made
python -I - "$T/moving.png" <<'PY' || gpfail "the moving picture wasn't made"
import struct, sys, zlib
W, H, N = 1920, 1080, 24
def chunk(kind, data):
    return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
def frame(k):
    x = k * (W - 160) // (N - 1)
    row = b'\0' + bytes((16, 24, 48)) * x + bytes((240, 200, 80)) * 160 + bytes((16, 24, 48)) * (W - x - 160)
    return zlib.compress(row * H, 1)
out, seq = [b'\x89PNG\r\n\x1a\n', chunk(b'IHDR', struct.pack('>IIBBBBB', W, H, 8, 2, 0, 0, 0)), chunk(b'acTL', struct.pack('>II', N, 0))], 0
for k in range(N):
    out.append(chunk(b'fcTL', struct.pack('>IIIIIHHBB', seq, W, H, 0, 0, 1, 24, 0, 0)))
    seq += 1
    if k == 0:
        out.append(chunk(b'IDAT', frame(k)))
    else:
        out.append(chunk(b'fdAT', struct.pack('>I', seq) + frame(k)))
        seq += 1
out.append(chunk(b'IEND', b''))
open(sys.argv[1], 'wb').write(b''.join(out))
PY
MOVING=$(cygpath -m "$T/moving.png" 2>/dev/null || echo "$T/moving.png")
gpgo gm --demo "moods,set:Background=Pictures,look,pictures:$MOVING,$(gplooks 8),fold,$(gplooks 6)" 9 'frames 24 of ' '| made as shown'
seen=$(sed -n '/^do fold/q;p' "$T/log" | grep -o 'plays 0 | frame [0-9]*' | sort -u | wc -l)
[ "$seen" -ge 3 ] || gpfail "the moving picture stood still ($seen of its frames seen before it was minimised)"
grep -o 'made [0-9]* | shown [0-9]*' "$T/log" | awk '$2 - $5 > 2 { bad = 1 } END { exit bad }' || gpfail "more than one frame was made ahead: $(grep -o 'made [0-9]* | shown [0-9]*' "$T/log" | sort -u | tail -n 3 | tr '\n' ' ')"
still=$(sed -n '/^do fold/,$p' "$T/log" | grep -o 'frame [0-9]* | made [0-9]* | shown [0-9]*' | tail -n 4)
[ "$(echo "$still" | grep -c .)" = 4 ] && [ "$(echo "$still" | sort -u | wc -l)" = 1 ] || gpfail "minimised, the moving picture still moved or was still made: $(echo "$still" | tr '\n' ' ')"
rm -f "$T/moving.png" "$T/gm/pictures/"*

# A moving AVIF the same way (tests/pic-moving-1080.avif: 1920 x 1080, 48 frames at 24 a second, played for ever — made
# by FFmpeg with SVT-AV1): its frames made one at a time as they're shown (their AV1 decoded a few at once), never more
# than one waiting; kept in the profile as it is, to move; minimised, it stands still: none shown, none made
AVIF=$(cygpath -m "$PWD/tests/pic-moving-1080.avif" 2>/dev/null || echo "$PWD/tests/pic-moving-1080.avif")
gpgo ga --demo "moods,set:Background=Pictures,look,pictures:$AVIF,$(gplooks 8),fold,$(gplooks 6)" 9 'frames 48 of 1280x800 plays 0' '| made as shown'
ls "$T/ga/pictures/"*.avif > /dev/null 2>&1 || gpfail "the moving AVIF wasn't kept as it is: $(ls "$T/ga/pictures/")"
seen=$(sed -n '/^do fold/q;p' "$T/log" | grep -o 'plays 0 | frame [0-9]*' | sort -u | wc -l)
[ "$seen" -ge 3 ] || gpfail "the moving AVIF stood still ($seen of its frames seen before it was minimised)"
grep -o 'made [0-9]* | shown [0-9]*' "$T/log" | awk '$2 - $5 > 2 { bad = 1 } END { exit bad }' || gpfail "more than one AVIF frame was made ahead: $(grep -o 'made [0-9]* | shown [0-9]*' "$T/log" | sort -u | tail -n 3 | tr '\n' ' ')"
still=$(sed -n '/^do fold/,$p' "$T/log" | grep -o 'frame [0-9]* | made [0-9]* | shown [0-9]*' | tail -n 4)
[ "$(echo "$still" | grep -c .)" = 4 ] && [ "$(echo "$still" | sort -u | wc -l)" = 1 ] || gpfail "minimised, the moving AVIF still moved or was still made: $(echo "$still" | tr '\n' ' ')"
rm -f "$T/ga/pictures/"*

# An HDR one (tests/pic-hdr.avif: PQ in BT.2020's primaries, eight patches — greys of 20, 100, 203 and 1000 cd/m², a red,
# a green, a blue and BT.2020's own green), brought within the screen's range: each patch's middle on screen (the
# backdrop alone, Picture dim Off) near the colour it should show — the film grain lightens it a little
HDR=$(cygpath -m "$PWD/tests/pic-hdr.avif" 2>/dev/null || echo "$PWD/tests/pic-hdr.avif")
GP_MORE="--bare --shot $T/hdr.png --at 5 --shot-scale 0.25"
gpgo gh "" "set:Background=Pictures,set:Picture dim=Off,pictures:$HDR,look,look,look" 7 'pictures 1 | on true | at 0 | shown true | dim Off'
GP_MORE=
python -I - "$T/hdr.png" <<'PY' || gpfail "the HDR AVIF's colours on screen weren't brought within its range"
import struct, sys, zlib
# (the shot, 320 x 200: a PNG as the app writes it, 8-bit RGBA, not interlaced — its rows unfiltered)
b = open(sys.argv[1], "rb").read()
w, h = struct.unpack(">II", b[16:24])
data, i = b"", 8
while i < len(b):
    k, kind = struct.unpack(">I4s", b[i:i + 8])
    data += b[i + 8:i + 8 + k] if kind == b"IDAT" else b""
    i += 12 + k
raw, st, up, rows = zlib.decompress(data), w * 4, bytearray(w * 4), []
for y in range(h):
    f, r = raw[y * (st + 1)], bytearray(raw[y * (st + 1) + 1:(y + 1) * (st + 1)])
    for x in range(st):
        a, c, u = (r[x - 4], up[x - 4], up[x]) if x >= 4 else (0, 0, up[x])
        p = a + u - c
        paeth = a if abs(p - a) <= abs(p - u) and abs(p - a) <= abs(p - c) else u if abs(p - u) <= abs(p - c) else c
        r[x] = (r[x] + (0, a, u, (a + u) // 2, paeth)[f]) & 255
    rows.append(r)
    up = r
want = [(88, 88, 88), (180, 180, 180), (215, 215, 215), (255, 255, 255), (242, 0, 45), (0, 219, 57), (0, 67, 240), (0, 207, 0)]
bad = []
for k, c in enumerate(want):
    cx, cy = w * (2 * (k % 4) + 1) // 8, h * (2 * (k // 4) + 1) // 4
    got = [sorted(rows[y][x * 4 + j] for y in range(cy - 8, cy + 8) for x in range(cx - 8, cx + 8))[128] for j in range(3)]
    if any(abs(g - v) > 8 for g, v in zip(got, c)):
        bad.append(f"patch {k}: {got} for {list(c)}")
print("\n".join(bad))
sys.exit(1 if bad else 0)
PY

T=$GAPS_T
