# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Every picture as sharp as the screen (crisp-b) ----------
# Read in by smoke.sh (it uses $EXE, $T and n). Its own stand-in for the internet, started here with CRISP_B=1: every
# cover it serves is one sharp test picture (tests/standin_crisp_b.py) — rings closing in, fine stripes and checks —, so
# a picture squeezed badly shows false patterns. The window 1920 x 1080 at 100 %, as the user sees it.
CRISP_B=1 python tests/standin.py "$T/cb-port" "$T/cb-net.log" &
CB=$!
trap 'kill $STANDIN $CB 2>/dev/null; rm -rf "$T"' EXIT
timeout 10 bash -c "until [ -s '$T/cb-port' ]; do :; done" || { echo "FAILED: crisp-b's stand-in didn't start"; exit 1; }
CBNET="--net http://127.0.0.1:$(cat "$T/cb-port")"
# cgo <name> <presses> <seconds> [--demo]: the app at 1920 x 1080, a picture of it then in $T/cb-<name>.png (it closes as it's
# taken: --quit only if it doesn't)
cgo() {
    n=$((n + 1))
    NETHERFLOW_LAYOUT=1 timeout 180 "$EXE" --offscreen --mute $4 --size 1920x1080 --profile "$T/cb-$1" --log "$T/cb-$1.log" $CBNET --do "$2" --shot "$T/cb-$1.png" --at "$3" --quit $((${3%.*} + 4)) ||
        { echo "FAILED, run $n: the app stopped answering or fell over ($2)"; exit 1; }
}
# (a check of the pictures, in Python: what it says when it fails)
cpy() {
    python -I - "$@" || { echo "FAILED, run $n: crisp-b's pixel check"; exit 1; }
}

# a found song playing, the Cover view shown: the play button's spinning cover (54 px, from a 300 one) is drawn from
# the cover's copy nearest its size — no false rings, stripes or checks: as smooth as a browser's (Chromium's: 51)
cgo player "set:Background quality=Balanced,search,type:crystal,look,look,look,result:0,look,look,look,key:Escape,set:Show=Cover,look,look,look,look,look" 9
cpy "$T/cb-player.png" "$T/cb-player.log" <<'EOF'
import re, sys
import numpy as np
from PIL import Image
png, log = sys.argv[1:]
# (the play button: the one press 100 px square along the bottom)
boxes = [tuple(map(float, m.groups())) for m in re.finditer(r"layout press ([\d.]+) ([\d.]+) ([\d.]+) ([\d.]+) \|", open(log, encoding="utf-8").read())]
play = [b for b in boxes if abs(b[2] - b[0] - 100) < 1 and abs(b[3] - b[1] - 100) < 1 and b[1] > 900]
assert len(play) == 1, "the play button's press: %r" % play
cx, cy = (play[0][0] + play[0][2]) / 2, (play[0][1] + play[0][3]) / 2
l = np.asarray(Image.open(png).convert("RGB")).astype(float) @ [0.299, 0.587, 0.114]
lap = np.abs(4 * l[1:-1, 1:-1] - l[:-2, 1:-1] - l[2:, 1:-1] - l[1:-1, :-2] - l[1:-1, 2:])
yy, xx = np.mgrid[1:l.shape[0] - 1, 1:l.shape[1] - 1]
d = np.hypot(xx + 0.5 - cx, yy + 0.5 - cy)
e = lap[(d >= 9) & (d <= 22)].mean()
# (between the pause sign and the rim: squeezed from the whole picture it was 110 to 190)
assert 10 < e < 80, "the play button's cover sparkles: %.1f" % e
print("ok: the play button's cover, smooth (%.1f)" % e)
EOF

# a playlist shared: its QR code on the sheet, every module the same whole pixels — no module a pixel wider than the next
cgo qr "set:Background quality=Balanced,newlist:Road songs,addall:0,list:0,share,look,look,look,look,look,look" 6 --demo
cpy "$T/cb-qr.png" <<'EOF'
import sys
import numpy as np
from PIL import Image
im = np.asarray(Image.open(sys.argv[1]).convert("RGB")).astype(int)
# (looked for on its white card only: the sheet's shadow makes the rows' lines beside it as dark as its modules)
white = np.abs(im - 255).sum(2) <= 3
cols, rows = np.flatnonzero(white.sum(0) >= 100), np.flatnonzero(white.sum(1) >= 100)
card = np.zeros(white.shape, bool)
card[rows.min():rows.max() + 1, cols.min():cols.max() + 1] = True
dark = (np.abs(im - [11, 11, 13]).sum(2) <= 3) & card
ys, xs = np.nonzero(dark)
x0, x1, y0, y1 = xs.min(), xs.max(), ys.min(), ys.max()
assert 150 < x1 - x0 < 600 and abs((x1 - x0) - (y1 - y0)) <= 1, "the code: %r" % ((x0, y0, x1, y1),)
box = im[y0:y1 + 1, x0:x1 + 1]
runs = []
for row in dark[y0:y1 + 1, x0:x1 + 1]:
    edges = np.flatnonzero(np.diff(row.astype(int))) + 1
    runs += np.diff(np.concatenate([[0], edges, [len(row)]])).tolist()
m = min(runs)
odd = sorted(set(r for r in runs if r % m))
assert not odd, "modules of %d px, and runs of %r" % (m, odd[:8])
grey = ~(dark[y0:y1 + 1, x0:x1 + 1] | (np.abs(box - 255).sum(2) <= 3))
assert grey.sum() == 0, "%d pixels neither dark nor white in the code" % grey.sum()
print("ok: the QR code, %d px a module, %d px across" % (m, x1 - x0 + 1))
EOF

# a story: its picture in the dialog as many pixels as it's shown — the saved picture made that size, once, well, is
# what's on the screen where it has detail (its words, the cover's edges): squeezed by the graphics card from a bigger
# copy it was 6.6 off there
cgo story "set:Background quality=Balanced,pause,story,look,look,look,storypic,look,look,look,look,look" 6.5 --demo
cpy "$T/cb-story.png" "$T/cb-story/NetherFlow - Crystal clear story.jpg" $(grep -o '| preview [0-9 .]*' "$T/cb-story.log" | tail -1 | tr -d '|' | sed 's/preview//') <<'EOF'
import sys
import numpy as np
from PIL import Image
shot = np.asarray(Image.open(sys.argv[1]).convert("RGB")).astype(float)
# (where it sits: the log's "preview x y w h" — the maker's own layout; its round corners left out)
x, y, w, h = (round(float(v)) for v in sys.argv[3:7])
want = np.asarray(Image.open(sys.argv[2]).convert("RGB").resize((w, h), Image.BICUBIC)).astype(float)
inner = (slice(20, h - 20), slice(20, w - 20))
d = np.abs(shot[y:y + h, x:x + w][inner] - want[inner]).mean(2)[:-1, :-1]
g = want[inner] @ [0.299, 0.587, 0.114]
hot = (np.abs(np.diff(g, axis=1))[:-1, :] + np.abs(np.diff(g, axis=0))[:, :-1]) > 40
assert hot.sum() > 1000 and d[hot].mean() < 3, "the story's picture, %.2f off the saved one made its size where it has detail (%d px)" % (d[hot].mean(), hot.sum())
print("ok: the story's picture, %.2f off the saved one made its size where it has detail" % d[hot].mean())
EOF
# Tactical's agent by the lyrics: its picture made at the size it's shown (94 % of the window's height, 0.9 of that
# wide) and drawn still at that size, on whole pixels: the box it sits in is a fraction of a pixel off (913.68 x 1015.2
# here), and drawn at the box's size its thin lines were spread over two pixels
cgo agent "set:Theme=Tactical,key:Escape,look,look,look,look,look,agent:Kestrel,look,look,look,look,look" 7 --demo
read -r x y w h <<< "$(grep -o 'agent Kestrel | pick Kestrel | drawn true | banner [^|]* | still [0-9. ]*' "$T/cb-agent.log" | tail -1 | sed 's/.*still //')"
[ "$w $h" = "914.00 1015.00" ] && [ "${x#*.}" = 00 ] && [ "${y#*.}" = 00 ] ||
    { echo "FAILED, run $n: Tactical's agent drawn at ${x:-?}, ${y:-?}, ${w:-?} x ${h:-?}: not its picture's 914 x 1015 on whole pixels"; exit 1; }
echo "ok: Tactical's agent, its picture's own 914 x 1015 pixels at $x, $y"
kill $CB 2>/dev/null
echo "crisp-b: the play button's cover, the QR code, the story's picture and Tactical's agent as sharp as the screen"
