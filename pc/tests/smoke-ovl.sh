# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the lyrics overlay's look, Customize's choices (overlay.rs, overlay/win.rs, knobs/overlay.rs; read in by
# smoke.sh: go, $T, $NET and the stand-in are its) ----------
# (a test run's overlay is made off the screen and never shown: its pictures are what it drew, to a PNG. A profile of
# its own, so no other part's runs see these choices)
NET0=$NET
rm -rf "$T/pol" "$T"/ovl-*.png
NET="$NET0 --profile $T/pol"
OVL_AT=$(cygpath -m "$T" 2>/dev/null || echo "$T")
# Crystal Clear playing, the overlay on (another app taken as in front: the overlay is away while NetherFlow's own window
# is, which Windows may make a test window); each picture at 22 s: "Crystal clear, crystal clear", its first word sung,
# the rest to come, the next line under it
SUNG="island:front:0,set:Lyrics overlay=On,find:crystal,look,look,look,result:0,look,look,look,look,seek:0.212,wait:overlay line"
shot() { printf 'seek:0.212,look,island:ovlshot:%s/ovl-%s.png' "$OVL_AT" "$1"; }
TODAY="overlay look Classic | ink 0.70 | place 2 | next true | backing false | white false | size 38 | width 100% | align centre | gap 8 | small 55% | sung tint | dim 50% same | nink 42% same | edge soft #000000 1 | box #000000 60% 16 22 | screen main | at 50% 84% | snap off | type 0% today's as written | light sweep sharp | shape one box | strength as now | tile mood | pointer off"
# an empty profile: the overlay as it always was. Its size (an old name: its size), half as wide, left and right, as the
# lyrics are (Lyrics alignment), the lines further apart and the next one as big
go "$SUNG,$(shot today),set:Overlay size=Large,look,set:Overlay size=64,$(shot big),set:Overlay size=Normal,set:Overlay width=50,$(shot narrow),set:Overlay width=100,set:Overlay alignment=Left,$(shot left),set:Overlay alignment=Right,$(shot right),set:Overlay alignment=Left,look,set:Lyrics alignment=Right,set:Overlay alignment=Same as the lyrics,look,set:Lyrics alignment=Center,look,set:Overlay alignment=Centre,set:Lyrics alignment=Left,set:Overlay line gap=30,set:Overlay next line size=100,$(shot tall),look" 28 \
    "$TODAY" 'overlay line Crystal clear, crystal clear | words 4 | light true' 'white false | size 48 | width 100%' 'white false | size 64 | width 100%' 'size 38 | width 50% | align centre' \
    'size 38 | width 100% | align left' 'width 100% | align right' 'align centre | gap 30 | small 100% | sung tint' 'overlay shot ok'
said=$(grep -o 'width [0-9]*% | align [a-z]*' "$T/log" | sed 's/.*align //' | uniq | tr '\n' ' ')
[ "$said" = "centre left right left right centre " ] || { echo "FAILED, run $n: the overlay's alignment went $said"; exit 1; }
# its colours (the edge off, to see them plain): the sung words, those to come and the next line each in its own; the
# mood's own, white; then an outline in a colour of its own, 3 wide, and a shadow — and both 6 wide (from the letters'
# own shapes: overlay/shape.rs)
go "$SUNG,set:Overlay text edge=Off,set:Overlay colour=Yours=#ff4a1c,set:Overlay words to come=90,set:Overlay words to come colour=Yours=#20e0ff,set:Overlay next line brightness=90,set:Overlay next line colour=Yours=#80ff40,$(shot colours),set:Overlay colour=Full mood,look,set:Overlay colour=White,look,set:Overlay text edge=Outline,set:Overlay edge colour=Yours=#0000ff,set:Overlay edge width=3,$(shot outline),set:Overlay text edge=Shadow,$(shot shadow),set:Overlay edge width=6,look,$(shot shadow6),set:Overlay text edge=Outline,$(shot outline6),set:Overlay text edge=Shadow,look" 26 \
    'white false | size 38 | width 100% | align centre | gap 30 | small 100% | sung #ff4a1c | dim 90% #20e0ff | nink 90% #80ff40 | edge off #000000 1' \
    '| sung mood |' 'white true | size 38' '| sung #ffffff |' 'edge outline #0000ff 3' 'edge shadow #0000ff 3' 'edge shadow #0000ff 6 | box #000000 60% 16 22' 'overlay shot ok'
# (started again: all of it kept) the backing: in a colour of its own, solid (the overlay's own see-through 0 too),
# square, roomy; the mood's, nearly clear, rounder; then every choice back to how it was — the overlay as it always was
go "$SUNG,set:Overlay backing=Soft,look,set:Overlay see-through=0%,set:Overlay backing colour=Yours=#3050ff,set:Overlay backing see-through=0,set:Overlay backing corners=0,set:Overlay backing padding=40,$(shot backing),set:Overlay backing colour=Mood,set:Overlay backing see-through=90,set:Overlay backing corners=40,look,set:Overlay backing=Off,set:Overlay see-through=30%,set:Overlay backing colour=Black,set:Overlay backing see-through=60,set:Overlay backing corners=16,set:Overlay backing padding=22,set:Overlay colour=Mood,set:Overlay words to come=50,set:Overlay words to come colour=Same,set:Overlay next line brightness=42,set:Overlay next line colour=Same,set:Overlay text edge=Soft,set:Overlay edge colour=Black,set:Overlay edge width=1,set:Overlay line gap=8,set:Overlay next line size=55,look,look" 26 \
    'white true | size 38 | width 100% | align centre | gap 30 | small 100% | sung #ffffff | dim 90% #20e0ff | nink 90% #80ff40 | edge shadow #0000ff 6' \
    'ink 1.00 | place 2 | next true | backing true | white true' 'box #3050ff 0% 0 40' 'box mood 90% 40 40' 'overlay shot ok'
[ "$(grep -o 'overlay look .*' "$T/log" | tail -n 1)" = "$TODAY" ] || { echo "FAILED, run $n: every overlay choice back as it was isn't the overlay as it was"; grep 'overlay look' "$T/log" | tail -n 2; exit 1; }
# what was drawn (the pictures: straight alpha)
python -I - "$T" <<'PY' || { echo "FAILED: the overlay's pictures"; exit 1; }
import sys
from PIL import Image
d = sys.argv[1]
def im(n):
    return Image.open(f"{d}/ovl-{n}.png").convert("RGBA")
def box(i, a=40):
    return i.getchannel("A").point(lambda v: 255 if v > a else 0).getbbox()
def find(i, test):
    # (the pixels that pass: how many, their middle across and down, their box)
    w, ps = i.size[0], [n for n, p in enumerate(i.getdata()) if test(*p)]
    if not ps:
        return 0, 0, 0, (0, 0, 0, 0)
    xs, ys = [n % w for n in ps], [n // w for n in ps]
    return len(ps), sum(xs) / len(ps), sum(ys) / len(ps), (min(xs), min(ys), max(xs) + 1, max(ys) + 1)
def near(rgb, tol=24, amin=110):
    return lambda r, g, b, a: a >= amin and abs(r - rgb[0]) <= tol and abs(g - rgb[1]) <= tol and abs(b - rgb[2]) <= tol
today = im("today")
W, H = today.size
k = H / 112.57  # (the window's scale: 38 px words, today's 112.57 tall)
t = box(today)
print("today", today.size, t, "scale %.2f" % k)
assert abs((t[0] + t[2]) / 2 - W / 2) < 3 * k, "in the middle"
big = im("big")
b = box(big)
print("big", big.size, b)
assert big.size[1] > H * 1.35 and (b[3] - b[1]) > (t[3] - t[1]) * 1.3, "bigger words, a taller window"
narrow = im("narrow")
print("narrow", narrow.size)
assert abs(narrow.size[0] - W / 2) <= 2 and narrow.size[1] == H, "half as wide"
l, r = box(im("left")), box(im("right"))
print("left", l, "right", r)
assert abs(l[0] - 60 * k) < 6 * k and abs(r[2] - (W - 60 * k)) < 6 * k, "left and right, 60 in"
tall = im("tall")
print("tall", tall.size)
assert tall.size[1] > H * 1.3, "lines further apart, the next one as big"
c = im("colours")
sung, dim, nxt = find(c, near((0xFF, 0x4A, 0x1C))), find(c, near((0x20, 0xE0, 0xFF))), find(c, near((0x80, 0xFF, 0x40)))
dark = find(c, lambda r, g, b, a: a > 40 and r + g + b < 90)[0]
print("colours: sung", sung, "| to come", dim, "| next", nxt, "| dark", dark)
assert sung[0] > 40 and dim[0] > sung[0] and nxt[0] > 40, "each in its own colour"
assert sung[1] < dim[1] and nxt[2] > sung[2] + 10 * k and dark == 0, "sung first, the next line under, no edge"
blue = lambda r, g, b, a: a > 60 and r < 60 and g < 60 and b > 150
words = lambda r, g, b, a: a > 100 and r > 150
o, s = im("outline"), im("shadow")
ob, ow, sb, sw = find(o, blue), find(o, words), find(s, blue), find(s, words)
print("outline", ob, ow[3], "| shadow", sb, sw)
assert ob[0] > 400 and ob[3][0] < ow[3][0] and ob[3][1] < ow[3][1] and ob[3][2] > ow[3][2] and ob[3][3] > ow[3][3], "an outline all round, in its colour"
assert sb[0] > 200 and sb[2] > sw[2] + 1.5 * k and sb[1] > sw[1], "a shadow down and to the right"
# 6 wide, from the letters' own shapes (overlay/shape.rs): the outline as wide all round — every pixel within 5 of the
# words its, next to none past 7.5, and its outer edge nowhere nearer them than 4.5 (copies moved round the words left
# bites in it, 3.25 from them) —; the shadow soft (over 40 % of it under half its darkest: the copies' hard step had 23
# %), down and right
import numpy as np
def grow(m, r):
    ri = int(np.ceil(r))
    p, out = np.pad(m, ri), np.zeros((m.shape[0] + 2 * ri, m.shape[1] + 2 * ri), bool)
    for dy in range(-ri, ri + 1):
        for dx in range(-ri, ri + 1):
            if dx * dx + dy * dy <= r * r:
                out |= np.roll(np.roll(p, dy, 0), dx, 1)
    return out[ri:-ri, ri:-ri]
def parts(n):
    x = np.asarray(im(n), dtype=np.int32)
    r, g, b, a = (x[..., i] for i in range(4))
    return (a > 100) & (g > 150), (r < 60) & (g < 60) & (b > 150), a
W, B, a = parts("outline6")
far = np.full(W.shape, 99.)
for r in np.arange(0.5, 8.75, 0.25):
    far[grow(W, r * k) & (far == 99.)] = r
ring, past = grow(W, 5 * k) & ~W, B & (a > 60) & ~grow(W, 7.5 * k)
rim = (a > 89) & grow(a <= 89, 1.) & ~W & (far > 3)
print("outline 6: covered within 5 %.4f | past 7.5 %d | its edge from the words: nearest %.2f, middle %.2f" % ((a[ring] > 89).mean(), past.sum(), far[rim].min(), np.median(far[rim])))
assert (a[ring] > 89).mean() > 0.998 and past.sum() < 100, "the outline 6 wide all round"
assert far[rim].min() >= 4.5, "its edge as far from the words everywhere: no bites"
W, B, a = parts("shadow6")
S = B & (a > 8)
soft, ys, xs, wy, wx = (a[S] < a[S].max() / 2).mean(), *np.nonzero(S), *np.nonzero(W)
print("shadow 6: %d px | darkest %d | under half of it %.2f | %.1f right, %.1f down" % (S.sum(), a[S].max(), soft, xs.mean() - wx.mean(), ys.mean() - wy.mean()))
assert a[S].max() > 100 and soft > 0.4 and xs.mean() > wx.mean() and ys.mean() > wy.mean() + 3 * k, "a soft shadow, down and to the right"
bk = im("backing")
fill, solid, ink = find(bk, near((0x30, 0x50, 0xFF), 24, 200)), box(bk, 200), find(bk, words)
print("backing", fill, solid, ink[3])
assert fill[0] > 0.5 * (solid[2] - solid[0]) * (solid[3] - solid[1]), "solid, in its colour"
x0, y0, x1, _ = fill[3]
assert near((0x30, 0x50, 0xFF), 24, 200)(*bk.getpixel((x0, y0))) and near((0x30, 0x50, 0xFF), 24, 200)(*bk.getpixel((x1 - 1, y0))), "square corners"
assert fill[3][0] < ink[3][0] - 30 * k and fill[3][2] > ink[3][2] + 30 * k, "room beside the words"
PY
# five more of the app's own looks (Overlay animation): each said as picked, drawn about the middle, never cut by the
# window's top, and moving — its picture 0.8 s on (a word on: Lens holds still while a word is sung) not the same —; then
# Classic again: the overlay as it always was
acts="$SUNG"
for L in Wave Drift Lens Echo Stretch; do acts="$acts,set:Overlay animation=$L,$(shot "$L-1"),look,island:ovlshot:$OVL_AT/ovl-$L-2.png"; done
go "$acts,set:Overlay animation=Classic,look" 40 'overlay look Wave |' 'overlay look Drift |' 'overlay look Lens |' 'overlay look Echo |' 'overlay look Stretch |' 'overlay shot ok'
[ "$(grep -o 'overlay look .*' "$T/log" | tail -n 1)" = "$TODAY" ] || { echo "FAILED, run $n: Overlay animation back to Classic isn't the overlay as it was"; grep 'overlay look' "$T/log" | tail -n 2; exit 1; }
python -I - "$T" <<'PY' || { echo "FAILED: the overlay's five more looks"; exit 1; }
import sys
from PIL import Image, ImageChops
d = sys.argv[1]
for n in ("Wave", "Drift", "Lens", "Echo", "Stretch"):
    a, b = (Image.open(f"{d}/ovl-{n}-{i}.png").convert("RGBA") for i in (1, 2))
    ink = a.getchannel("A").point(lambda v: 255 if v > 40 else 0).getbbox()
    moved = sum(max(p) > 24 for p in zip(*(c.tobytes() for c in ImageChops.difference(a, b).split())))
    print(n, "ink", ink, "| moved", moved)
    assert ink and abs((ink[0] + ink[2]) / 2 - a.size[0] / 2) < a.size[0] * 0.2, f"{n}: its words about the middle"
    assert moved > 40, f"{n}: the same between two times"
    assert not any(i.getchannel("A").crop((0, 0, i.size[0], 1)).point(lambda v: 255 if v > 8 else 0).getbbox() for i in (a, b)), f"{n}: cut by the window's top"
PY
# when it shows (Customize): away while NetherFlow's own window is in front — or kept there —, away while paused — or
# its line kept, still —; in the song's long break (from 46.4 s to 56 s) away at once, or as long after its line as
# picked, or never; then all back as it was
go "$SUNG,island:front:1,wait:overlay shown 0,set:Overlay with NetherFlow in front=Keep showing,wait:overlay shown 1,pause,wait:overlay shown 0,set:Overlay when paused=Keep the line,wait:overlay shown 1,set:Overlay with NetherFlow in front=Hide,wait:overlay shown 0,island:front:0,wait:overlay shown 1,play,seek:0.52,wait:overlay shown 0,set:Overlay between lines=Hide after,look,set:Overlay hides after=15,wait:overlay shown 1,seek:0.455,look,set:Overlay hides after=1,wait:overlay shown 0,set:Overlay between lines=Never hide,wait:overlay shown 1,seek:0.52,rest:1,look,set:Overlay between lines=Hide,set:Overlay hides after=4,set:Overlay when paused=Hide,look" 26 \
    'knob Overlay with NetherFlow in front = Keep showing' 'knob Overlay when paused = Keep the line' 'knob Overlay between lines = Hide after' 'knob Overlay hides after = 15' 'overlay line Nothing ever is the way it seems' 'knob Overlay between lines = Never hide' 'knob Overlay hides after = 4'
seen=$(grep -o '^overlay shown [01]' "$T/log" | cut -c15 | tr -d '\n')
case "$seen" in 10101010101*) ;; *) echo "FAILED, run $n: the overlay came and went $seen"; grep -E '^do |overlay (shown|line)' "$T/log" | tail -n 40; exit 1;; esac
! grep -q 'not heard' "$T/log" || { echo "FAILED, run $n: the overlay didn't come or go in time"; grep -E '^do |overlay (shown|line)' "$T/log" | tail -n 40; exit 1; }
# what's under the sung line (Overlay next line): the line after it; the one before it; the same line in Latin letters
# (this one's in them already: none); none; the line after it again
go "$SUNG,set:Overlay next line=Previous line,wait:overlay line,$(shot previous),seek:0.212,set:Overlay next line=Romanised line,wait:overlay line,set:Overlay next line=Off,wait:overlay line,seek:0.212,set:Overlay next line=Next line,look,look" 14 \
    '| under Every word I sing is ringing here' '| under Nothing here will ever be the same' 'knob Overlay next line = Romanised line' 'next false | under -' \
    'place 2 | next false | backing false' 'next true | under -' 'knob Overlay next line = Next line' 'overlay shot ok'
# a line too long for its width (Overlay width 30 %): shrunk as ever, on one row in the lyrics' font; wrapped onto two
# rows at its size (Overlay long lines), a row more room, a word of it popped on its own row (Pop); then as it was
go "$SUNG,set:Overlay width=30,look,$(shot shrunk),set:Overlay long lines=Wrap onto two rows,wait:overlay lines wrap,seek:0.18,seek:0.212,wait:overlay rows 2,$(shot wrapped),set:Overlay animation=Pop,seek:0.2305,island:ovlshot:$OVL_AT/ovl-wrappop.png,set:Overlay animation=Classic,set:Overlay long lines=Shrink then cut,set:Overlay width=100,look" 24 \
    'overlay lines shrink | turn off | scripts segoe | two off' 'overlay rows 1 | face Anton' 'overlay lines wrap | turn off | scripts segoe | two off' 'overlay rows 2 | face Anton' 'overlay look Pop |' 'overlay shot ok'
# the next line sung in turn (Overlay lines in turn): waiting on the other row, as big, and sung there as it comes —
# the one after it then waiting where the last one was —, with one backing behind both rows; then the sung line in two
# colours of its own, left to right (the next line off, to see them alone); then all as it was
go "$SUNG,set:Overlay lines in turn=On,wait:overlay lines shrink | turn on,wait:overlay turn 1,island:ovlshot:$OVL_AT/ovl-turn.png,wait:overlay turn 0,set:Overlay backing=Soft,island:ovlshot:$OVL_AT/ovl-turnback.png,set:Overlay backing=Off,set:Overlay lines in turn=Off,set:Overlay next line=Off,set:Overlay text edge=Off,set:Overlay two colours=Gradient,set:Overlay left colour=Yours=#ff2020,set:Overlay right colour=Yours=#2040ff,$(shot two),set:Overlay two colours=Off,set:Overlay left colour=Same,set:Overlay right colour=Mood,set:Overlay text edge=Soft,set:Overlay next line=Next line,look,look" 30 \
    'overlay turn 1 | waiting Hold the light and hold it near' 'overlay turn 0 | waiting Crystal clear, crystal clear' 'overlay lines shrink | turn off | scripts segoe | two #ff2020 #2040ff' 'overlay lines shrink | turn off | scripts segoe | two off' 'overlay shot ok'
said=$(grep -o '^overlay turn [01]' "$T/log" | cut -c14 | tr -d '\n')
case "$said" in 10*) ;; *) echo "FAILED, run $n: the two rows didn't take turns ($said)"; grep -E '^do |overlay (turn|line)' "$T/log"; exit 1 ;; esac
[ "$(grep -o 'overlay look .*' "$T/log" | tail -n 1)" = "$TODAY" ] || { echo "FAILED, run $n: the overlay isn't as it was"; grep 'overlay look' "$T/log" | tail -n 2; exit 1; }
# other scripts (Overlay other scripts): the Hindi song's Hindi line in the system's Segoe UI Variable, as ever; then in
# the app's own faces, as the lyrics draw them — Odia (none of the app's: the system's), Hindi, Urdu (Nastaliq), Hindi
# and Tamil in one line —; the Korean song's line in the lyrics' own font both ways (Hangul: the system's)
go "island:front:0,set:Lyrics overlay=On,find:नया गीत,look,look,look,result:0,wait:overlay line,island:ovlshot:$OVL_AT/ovl-hindi.png,set:Overlay other scripts=The app's own,wait:scripts own,seek:0.15,wait:overlay line,seek:0.03,wait:overlay line,island:ovlshot:$OVL_AT/ovl-hindiown.png,seek:0.365,wait:overlay line,island:ovlshot:$OVL_AT/ovl-urdu.png,seek:0.42,wait:overlay line,find:crystal morning,look,look,look,result:0,wait:overlay line,set:Overlay other scripts=Segoe UI Variable,wait:scripts segoe,seek:0.06,wait:overlay line,look" 30 \
    'overlay rows 1 | face Segoe UI Variable Display' 'overlay rows 1 | face Anton + system' 'overlay rows 1 | face Anton + Anek' 'overlay rows 1 | face Anton + Noto Nastaliq' 'overlay line 아침 햇살 창문 위에' 'overlay shot ok'
python -I - "$T/log" <<'PY' || { echo "FAILED, run $n: other scripts' faces"; grep -E '^do |overlay (rows|line|lines)' "$T/log"; exit 1; }
import sys
log = [l.strip() for l in open(sys.argv[1], encoding="utf-8", errors="replace")]
def faces(start):
    # (the faces said for each line that starts so: the rows' line nearest before it)
    out = []
    for i, l in enumerate(log):
        if l.startswith("overlay line " + start):
            out.append(next(log[j] for j in range(i - 1, -1, -1) if log[j].startswith("overlay rows ")).split(" | face ")[1])
    return out
said = {k: faces(k)[-1] for k in ("ମୋ", "میرا", "नमस्ते")}
hindi, koreans = faces("तेरी"), faces("아침") + faces("맑은")
print(ascii((hindi, said, koreans)))
assert hindi[0] == "Segoe UI Variable Display" and hindi[-1].startswith("Anton + Anek"), "Hindi: the system's, then the app's own"
assert said["ମୋ"] == "Anton + system" and said["میرا"].startswith("Anton + Noto Nastaliq"), "Odia the system's, Urdu Nastaliq"
assert said["नमस्ते"].count(" + ") == 2 and "Tamil" in said["नमस्ते"], "Hindi and Tamil each in its own"
assert len(koreans) == 2 and all(k == "Anton" for k in koreans), "Korean in the lyrics' own font both ways"
PY
python -I - "$T" <<'PY' || { echo "FAILED: the overlay's rows' pictures"; exit 1; }
import sys
from PIL import Image
d = sys.argv[1]
def im(n):
    return Image.open(f"{d}/ovl-{n}.png").convert("RGBA")
def box(i, a=40):
    return i.getchannel("A").point(lambda v: 255 if v > a else 0).getbbox()
def bands(i, a=60):
    # (the rows of words down it: each run of pixel rows with ink, as (top, height); a gap of 3 or more between)
    A, (w, h) = i.getchannel("A"), i.size
    ink = [max(A.crop((0, y, w, y + 1)).getdata()) > a for y in range(h)]
    out, y = [], 0
    while y < h:
        if ink[y]:
            t = y
            while y < h and (ink[y] or any(ink[y:y + 3])):
                y += 1
            out.append((t, y - t))
        y += 1
    return out
k = im("today").size[1] / 112.57
s, w = im("shrunk"), im("wrapped")
sb, wb = box(s), box(w)
print("shrunk", s.size, sb, "| wrapped", w.size, wb)
assert w.size[0] == s.size[0] and w.size[1] > s.size[1] + 30 * k, "a row more room"
assert (wb[3] - wb[1]) > 1.3 * (sb[3] - sb[1]), "two rows of words, at their size"
t = im("turn")
tb = bands(t)
print("turn", t.size, tb)
big = sorted(tb, key=lambda b: -b[1])[:2]
assert len(big) == 2 and min(b[1] for b in big) > 0.7 * max(b[1] for b in big), "two rows as big"
tb2 = im("turnback")
mid = (big[0][0] + big[0][1] + big[1][0]) // 2 if big[0][0] < big[1][0] else (big[1][0] + big[1][1] + big[0][0]) // 2
gap = lambda i: max(i.getchannel("A").crop((0, mid, i.size[0], mid + 1)).getdata())
print("between the rows", gap(t), gap(tb2))
assert gap(tb2) > gap(t) + 20, "one backing behind both rows"
two = im("two")
px = [(n % two.size[0], p) for n, p in enumerate(two.getdata()) if p[3] > 60]
xs = [x for x, _ in px]
lo, hi = min(xs), max(xs)
third = (hi - lo) / 3
left = [p for x, p in px if x < lo + third]
right = [p for x, p in px if x > hi - third]
redness = lambda ps: sum(p[0] - p[2] for p in ps) / len(ps)
print("two colours: left", redness(left), "right", redness(right))
assert redness(left) > 40 and redness(right) < -40, "from the left colour to the right one"
for n in ("hindi", "hindiown", "urdu"):
    print(n, im(n).size, box(im(n)))
    assert box(im(n))[3] < im(n).size[1] - 3, "the lines in the box, the one under it too"
assert im("hindi").size == im("today").size and im("urdu").size[1] > im("hindiown").size[1] > im("today").size[1], "the box as ever; grown for the taller faces"
assert im("hindi").tobytes() != im("hindiown").tobytes(), "the Hindi line in another face"
PY
# its exact place (Customize, beside Move it), half as wide to go anywhere: let go with its middle 60 % across and 40 %
# down the main screen — kept as its place across and down, in hundredths, and there exactly —; then by its numbers:
# the top left corner, the far right (twice as far as half way), half way down (as Middle), the bottom; Screen 2 (no
# second screen: the main one); snapped as it's dragged
go "$SUNG,set:Overlay width=50,look,island:ovlshot:drop:0.6:0.4,wait:overlay kept,look,look,set:Overlay across=0,set:Overlay down=0,look,set:Overlay across=100,look,set:Overlay across=50,look,set:Overlay down=50,look,set:Overlay place=Middle,look,set:Overlay down=100,look,set:Overlay screen=Screen 2,look,look,set:Overlay snap=On,look,set:Overlay width=100,look" 22 \
    'overlay moved' 'overlay kept screen main | at 70% ' 'knob Overlay across = 70' '| place 3 |' 'overlay placed 0,0 |' '| at 0% 0% | snap off' '| screen 2 | at 50% 100% | snap off' '| snap on'
python -I - "$T/log" <<'PY' || { echo "FAILED, run $n: the overlay's exact place"; grep -E '^do |overlay (moved|kept|placed)' "$T/log"; exit 1; }
import re, sys
log = open(sys.argv[1], encoding="utf-8", errors="replace").read().splitlines()
PL = re.compile(r"overlay placed (-?\d+),(-?\d+) \| (\d+)x(\d+) \| screen (\d+) of (\d+)")
def where(a, b=None):
    # (where it was placed last after the press a — before the press b —: none if it didn't move)
    i = next(n for n, l in enumerate(log) if l.startswith("do " + a))
    j = next((n for n, l in enumerate(log) if n > i and b and l.startswith("do " + b)), len(log))
    ps = [tuple(map(int, m.groups())) for m in map(PL.search, log[i:j]) if m]
    return ps[-1] if ps else None
mv = next(m for m in map(re.compile(r"overlay moved (-?\d+),(-?\d+) \| screen main \| at (\d+)% (\d+)%").search, log) if m)
cx, cy, ax, ay = map(int, mv.groups())
x, y, w, h = where("island:ovlshot:drop", "set:Overlay across=0")[:4]
print("let go", mv.group(0), "| placed", (x, y, w, h))
assert (x, y) == (cx - w // 2, cy - h // 2), "exactly where it was let go"
assert any(l.startswith(f"knob Overlay down = {ay}") for l in log) or ay == 84, "how far down, filled in"
far, half = where("set:Overlay across=100", "set:Overlay across=50"), where("set:Overlay across=50", "set:Overlay down=50")
down, middle = where("set:Overlay down=50", "set:Overlay place=Middle"), where("set:Overlay place=Middle", "set:Overlay down=100")
print("far", far, "half", half, "half down", down, "middle", middle)
assert abs(far[0] - 2 * half[0]) <= 1 and far[1] == half[1] == 0, "100 %: twice as far as 50 %"
assert middle is None or abs(middle[1] - down[1]) <= 1, "50 % down: where Middle is"
last = [tuple(map(int, m.groups())) for m in map(PL.search, log) if m][-1]
print("last", last)
assert last[4] == (2 if last[5] > 1 else 1), "Screen 2: the second, or the main one if there's none"
PY
# a spot kept by an older version (its middle, by the pixels): there as it was, on its own screen — then kept as its
# exact place, nothing moved; then every choice back as it was — the overlay as it always was
python -I - "$T/pol/store.json" <<'PY'
import json, sys
s = json.load(open(sys.argv[1], encoding="utf-8"))
for k in ("netherflow.k.overlay.across", "netherflow.k.overlay.down", "netherflow.k.overlay.screen"):
    s.pop(k, None)
s.update({"netherflow.ovlplace": "Move it", "netherflow.ovlspot": "960,200"})
json.dump(s, open(sys.argv[1], "w", encoding="utf-8"))
PY
go "$SUNG,look,look,set:Overlay across=50,set:Overlay down=84,set:Overlay screen=Main,set:Overlay snap=Off,set:Overlay place=Bottom,look,look" 12 \
    '| place 3 |' '| screen main | at 960,200 px | snap on' 'overlay kept as screen main | at ' 'overlay kept screen main | at '
[ -z "$(sed -n '/overlay kept as/,/^do set:Overlay across/p' "$T/log" | grep 'overlay placed')" ] || { echo "FAILED, run $n: an older spot, kept as its exact place, moved"; grep -E 'overlay (placed|kept|look)' "$T/log"; exit 1; }
[ "$(grep -o 'overlay look .*' "$T/log" | tail -n 1)" = "$TODAY" ] || { echo "FAILED, run $n: every choice back as it was isn't the overlay as it was"; grep 'overlay look' "$T/log" | tail -n 2; exit 1; }
# (each picture drawn over the one of its still parts at rest is also drawn whole, to check they're the same to the pixel)
same() { grep -q 'still same' "$T/log" && ! grep -q 'px differ' "$T/log" || { echo "FAILED, run $n: a frame at rest isn't the same drawn over its still parts"; grep 'overlay shot' "$T/log"; exit 1; }; }
# its type and light (Customize; in colours of their own, the edge off, to see them; the song paused and its line kept,
# each picture at 21.55 s, "Crystal" half sung): letters spaced wider, then tighter; regular, bold; in capitals; each
# word lit whole as it starts; the whole line lit; the light's edge soft; faded while the pointer's over it (the tests'
# pointer, never the real one), back as it goes; Pop's tile in a colour of its own over the backing, at 22.15 s ("clear,"
# being sung)
held() { printf 'seek:0.2155,look,look,island:ovlshot:%s/ovl-%s.png' "$OVL_AT" "$1"; }
go "$SUNG,set:Overlay when paused=Keep the line,pause,set:Overlay text edge=Off,set:Overlay colour=Yours=#ff4a1c,set:Overlay words to come=90,set:Overlay words to come colour=Yours=#20e0ff,$(held plain),set:Overlay letter spacing=20,$(held spaced),set:Overlay letter spacing=-5,$(held tight),set:Overlay letter spacing=0,set:Overlay weight=Regular,$(held regular),set:Overlay weight=Bold,$(held bold),set:Overlay weight=Today's,set:Overlay capitals=All capitals,$(held caps),set:Overlay capitals=As written,set:Overlay highlight=Word by word,$(held byword),set:Overlay highlight=Whole line,$(held whole),set:Overlay highlight=Sweep,set:Overlay sweep edge=Soft,$(held soft),set:Overlay pointer fade=On,island:ovlshot:ptr:0.5:0.3,wait:overlay pointer 1,$(held pointer),island:ovlshot:ptr:0.02:0.97,wait:overlay pointer 0,set:Overlay pointer fade=Off,set:Overlay animation=Pop,set:Overlay Pop tile=Yours=#ff00ff,set:Overlay backing=Soft,seek:0.2215,look,look,island:ovlshot:$OVL_AT/ovl-pop.png,set:Overlay when paused=Hide,look" 40 \
    "| type 20% today's as written | light sweep sharp |" "| type -5% today's as written |" '| type 0% bold as written |' "| type 0% today's all capitals |" '| light word by word sharp |' '| light whole line sharp |' '| light sweep soft |' \
    '| pointer on' 'overlay pointer 1' 'overlay pointer 0' 'overlay look Pop |' '| tile #ff00ff | pointer off' 'overlay shot ok'
same
# the backing's shapes (solid, in a colour of its own): a box round each line, a pill, a strip across the screen (from a
# window half as wide); its lines moving further, and less far, as they come and go; away over a game or a video full
# screen (the tests' word in place of Windows'), or not; the words big, a wide outline, the backing: nothing cut at the
# foot (nor without the backing); then every choice back as it was — the overlay as it always was
go "$SUNG,set:Overlay animation=Classic,set:Overlay Pop tile=Mood,set:Overlay see-through=0%,set:Overlay backing=Soft,set:Overlay backing colour=Yours=#3050ff,set:Overlay backing see-through=0,$(shot onebox),set:Overlay backing shape=A box per line,$(shot perline),set:Overlay backing shape=Pill,$(shot pill),set:Overlay width=50,set:Overlay backing shape=Strip across the screen,wait:overlay placed,$(shot strip),set:Overlay backing shape=One box,wait:overlay placed,set:Overlay width=100,set:Overlay animation strength=Strong,look,set:Overlay animation strength=Gentle,look,set:Overlay over full screen=Hide,island:ovlshot:full:1,wait:overlay shown 0,island:ovlshot:full:0,wait:overlay shown 1,island:ovlshot:full:1,wait:overlay shown 0,set:Overlay over full screen=Show,wait:overlay shown 1,island:ovlshot:full:-,set:Overlay size=120,set:Overlay text edge=Outline,set:Overlay edge width=6,$(shot huge),set:Overlay backing=Off,$(shot hugebare),set:Overlay size=38,set:Overlay text edge=Soft,set:Overlay edge width=1,set:Overlay colour=Mood,set:Overlay words to come=50,set:Overlay words to come colour=Same,set:Overlay sweep edge=Sharp,set:Overlay see-through=30%,set:Overlay backing colour=Black,set:Overlay backing see-through=60,set:Overlay animation strength=As now,look,look" 44 \
    '| shape a box per line |' '| shape pill |' '| shape strip across the screen |' '| strip ' '| strength strong |' '| strength gentle |' 'overlay full screen 1' 'overlay full screen 0' \
    'white false | size 120 |' 'edge outline #000000 6' 'overlay shot ok'
same
seen=$(grep -o '^overlay shown [01]' "$T/log" | cut -c15 | tr -d '\n')
case "$seen" in 10101*) ;; *) echo "FAILED, run $n: over a game full screen, the overlay came and went $seen"; grep -E '^do |overlay (shown|full)' "$T/log" | tail -n 30; exit 1;; esac
[ "$(grep -o 'overlay look .*' "$T/log" | tail -n 1)" = "$TODAY" ] || { echo "FAILED, run $n: every choice back as it was isn't the overlay as it was"; grep 'overlay look' "$T/log" | tail -n 2; exit 1; }
grep -E 'overlay shot ok .*ovl-(huge|onebox)' "$T/log" | sed 's/.*ovl-/  ovl-/'
# what was drawn (straight alpha)
python -I - "$T" <<'PY' || { echo "FAILED: the overlay's type, light and backing shapes"; exit 1; }
import sys
from PIL import Image
d = sys.argv[1]
def im(n):
    return Image.open(f"{d}/ovl-{n}.png").convert("RGBA")
def box(i, a=40):
    return i.getchannel("A").point(lambda v: 255 if v > a else 0).getbbox()
def count(i, test):
    return sum(1 for p in i.getdata() if test(*p))
def near(rgb, tol=40, amin=110):
    return lambda r, g, b, a: a >= amin and abs(r - rgb[0]) <= tol and abs(g - rgb[1]) <= tol and abs(b - rgb[2]) <= tol
far = lambda c, o: sum((x - y) ** 2 for x, y in zip(c, o)) ** 0.5
ORANGE, CYAN = (0xFF, 0x4A, 0x1C), (0x20, 0xE0, 0xFF)
lit, dim = near(ORANGE), near(CYAN)
mixed = lambda r, g, b, a: a >= 110 and far((r, g, b), ORANGE) > 90 and far((r, g, b), CYAN) > 90
plain = im("plain")
W, H = plain.size
k = H / 112.57
pb = box(plain)
width = lambda n: box(im(n))[2] - box(im(n))[0]
pw = pb[2] - pb[0]
print("plain", plain.size, pb, "| spaced", width("spaced"), "tight", width("tight"), "caps", width("caps"))
assert width("spaced") > pw + 150 * k and width("tight") < pw - 30 * k, "letters spaced wider, then tighter"
assert width("caps") > pw * 1.05, "in capitals"
ink = lambda n: count(im(n), lambda r, g, b, a: a > 40)
print("ink: regular", ink("regular"), "today's", ink("plain"), "bold", ink("bold"))
# (the lyrics' own font, one weight: today's is its Regular; Bold made bolder by DirectWrite)
assert ink("regular") <= ink("plain") * 1.01 and ink("bold") > max(ink("regular"), ink("plain")) * 1.08, "regular, bold"
L = {n: (count(im(n), lit), count(im(n), dim), count(im(n), mixed)) for n in ("plain", "byword", "whole", "soft")}
print("lit, to come, between:", L)
assert L["byword"][0] > L["plain"][0] + 100 and L["byword"][1] < L["plain"][1], "the word being sung lit whole"
assert L["whole"][1] == 0 and L["whole"][0] > L["byword"][0], "the whole line lit"
assert L["soft"][2] > 10 and L["plain"][2] < 5, "a soft edge between the words sung and those to come"
pt = max(im("pointer").getchannel("A").getdata())
print("under the pointer: alpha at most", pt, "| plain", max(plain.getchannel("A").getdata()))
assert pt < 45 and max(plain.getchannel("A").getdata()) > 150, "faded while the pointer's over it"
pop = count(im("pop"), lambda r, g, b, a: a > 100 and r > 150 and b > 150 and g < 90)
print("Pop's tile, its own colour:", pop)
assert pop > 200, "Pop's tile in its own colour"
BLUE = near((0x30, 0x50, 0xFF), 30, 200)
def blue_rows(i):
    w, h = i.size
    px = i.load()
    rows = []
    for y in range(h):
        xs = [x for x in range(w) if BLUE(*px[x, y])]
        rows.append((min(xs), max(xs) + 1) if xs else None)
    return rows
one, per = blue_rows(im("onebox")), blue_rows(im("perline"))
wide = lambda rows, y: (rows[int(y)][1] - rows[int(y)][0]) if rows[int(y)] else 0
top, under = (12 + 28) * k, (12 + 57 + 8 + 15) * k
print("one box: across", wide(one, top), wide(one, under), "| a box per line:", wide(per, top), wide(per, under))
assert abs(wide(one, top) - wide(one, under)) <= 2 and wide(per, top) - wide(per, under) > 40 * k, "a box round each line"
pill = im("pill")
x0, y0, x1, y1 = box(pill, 200)
print("pill", (x0, y0, x1, y1))
assert not BLUE(*pill.getpixel((x0 + int(12 * k), y0 + int(12 * k)))) and BLUE(*pill.getpixel((x0 + int(2 * k), (y0 + y1) // 2))), "round ends"
assert BLUE(*im("onebox").getpixel((box(im("onebox"), 200)[0] + int(12 * k), box(im("onebox"), 200)[1] + int(12 * k)))), "(one box: its corners as they were)"
strip = im("strip")
sb = box(strip, 200)
print("strip", strip.size, sb)
assert strip.size[0] >= W and sb[0] == 0 and sb[2] == strip.size[0], "a strip across the whole screen"
for n in ("huge", "hugebare"):
    h = im(n)
    a = h.getchannel("A")
    foot = max(a.crop((0, h.size[1] - 1, h.size[0], h.size[1])).getdata())
    print(n, h.size, box(h), "foot", foot)
    assert h.size[1] > 300 * k and foot <= 2, "nothing cut at the foot"
PY
# Overlay frost (Customize, with the backing on): Windows' own blur in the backing's box, on a window of its own right
# under the words' (overlay/frost.rs; a test run's windows are never shown, its composition told all the same). Off, as
# ever: none made. Then made, its box the backing's own on each picture (solid, in a colour of its own): as it was, the
# words bigger, on two rows, on the left, at a new exact place, at their biggest, in turn, rounder corners, a box per
# line, a pill, a strip across the screen; each picture drawn over the one of its still parts the same to the pixel;
# its paint time as without it
FROST="set:Overlay see-through=0%,set:Overlay backing=Soft,set:Overlay backing colour=Yours=#3050ff,set:Overlay backing see-through=0"
go "$SUNG,$FROST,$(shot frostoff1),$(shot frostoff2),$(shot frostoff3),set:Overlay frost=Frost,wait:overlay frost: on,$(shot frost1),$(shot frost2),$(shot frost3),set:Overlay size=64,$(shot frostbig),set:Overlay size=Normal,set:Overlay width=30,look,set:Overlay long lines=Wrap onto two rows,wait:overlay lines wrap,seek:0.18,seek:0.212,wait:overlay rows 2,$(shot frostwrap),set:Overlay long lines=Shrink then cut,set:Overlay width=100,set:Overlay alignment=Left,$(shot frostleft),set:Overlay alignment=Centre,set:Overlay across=20,set:Overlay down=30,look,$(shot frostplace),set:Overlay across=50,set:Overlay down=84,set:Overlay place=Bottom,set:Overlay size=120,$(shot frosthuge),set:Overlay size=38,set:Overlay lines in turn=On,wait:overlay lines shrink | turn on,wait:overlay turn 1,island:ovlshot:$OVL_AT/ovl-frostturn.png,set:Overlay lines in turn=Off,look,set:Overlay backing corners=30,$(shot frostround),set:Overlay backing corners=16,set:Overlay backing shape=A box per line,$(shot frostper),set:Overlay backing shape=Pill,$(shot frostpill),set:Overlay width=50,set:Overlay backing shape=Strip across the screen,wait:overlay placed,$(shot froststrip),set:Overlay backing shape=One box,wait:overlay placed,set:Overlay width=100,look" 58 \
    'overlay frost: made | layered click-through' 'overlay frost: on |' 'white false | size 64 |' 'overlay rows 2' '| align left |' '| place 3 |' '| shape a box per line |' '| shape pill |' '| strip ' 'overlay shot ok'
same
python -I - "$T" <<'PY' || { echo "FAILED, run $n: the overlay's frost"; grep -E '^do set:Overlay frost|overlay (frost|shot|placed)' "$T/log"; exit 1; }
import re, sys
from statistics import median
from PIL import Image
d = sys.argv[1]
log = open(f"{d}/log", encoding="utf-8", errors="replace").read().splitlines()
SHOT = re.compile(r"overlay shot ok \S*ovl-([\w-]+)\.png \| (\d+)x(\d+) \| at (-?\d+),(-?\d+)")
TIME = re.compile(r"still same \| ([\d.]+) ms over it, ([\d.]+) ms all of it")
FROST = re.compile(r"^overlay frost: on \| (.+?) \| corner (\d+) \| opacity ([\d.]+) \| layered click-through \| window (\d+)x(\d+) at (-?\d+),(-?\d+) as the words' \| right under the words")
PANE = re.compile(r"(\d+)x(\d+) at (-?\d+),(-?\d+)")
# (each picture with the frost as the log said it beside it — said before it, after the picture before)
shots, frost, times, last = {}, {}, {}, None
for l in log:
    if l.startswith("overlay frost: "):
        last = l
    m = SHOT.search(l)
    if m:
        n = m.group(1)
        shots[n], frost[n], last = tuple(map(int, m.groups()[1:])), last, None
        t = TIME.search(l)
        times[n] = tuple(map(float, t.groups())) if t else None
on = next(i for i, l in enumerate(log) if l.startswith("do set:Overlay frost=Frost"))
assert not any(l.startswith("overlay frost") for l in log[:on]), "Off: none made"
assert not any("not available" in l or "NOT " in l for l in log if l.startswith("overlay frost")), "made, as the words' window, right under it"
for n in ("frostoff1", "frostoff2", "frostoff3"):
    assert frost[n] is None, f"{n}: no frost while it's off"
k = Image.open(f"{d}/ovl-today.png").size[1] / 112.57  # (the window's scale: the first picture's, as it always was, 112.57 tall)
for n, corner in (("frost1", 16), ("frost2", 16), ("frost3", 16), ("frostbig", 16), ("frostwrap", 16), ("frostleft", 16), ("frostplace", 16), ("frosthuge", 16), ("frostturn", 16), ("frostround", 30), ("frostper", 16), ("frostpill", None), ("froststrip", 0)):
    f = FROST.search(frost[n] or "")
    assert f, f"{n}: the frost said with it: {frost[n]}"
    w, h, x, y = shots[n]
    fw, fh, fx, fy = map(int, f.groups()[3:])
    assert (fw, fh, fx, fy) == (w, h, x, y), f"{n}: its window the words' own: {(fw, fh, fx, fy)} {shots[n]}"
    assert f.group(3) == "1.00", f"{n}: all of it at rest"
    panes = [tuple(map(int, p)) for p in PANE.findall(f.group(1))]
    r = int(f.group(2))
    im = Image.open(f"{d}/ovl-{n}.png").convert("RGBA")
    A = im.getchannel("A").point(lambda v: 255 if v > 200 else 0)
    b = A.getbbox()
    px = A.load()
    # (its boxes together the backing's own box — its first ring, solid —; each box across as the backing is at its middle;
    # its corners as round as the backing's)
    union = (min(p[2] for p in panes), min(p[3] for p in panes), max(p[2] + p[0] for p in panes), max(p[3] + p[1] for p in panes))
    print(n, im.size, "frost", panes, "corner", r, "| backing", b)
    assert all(abs(u - v) <= 2 for u, v in zip(union, b)), f"{n}: the frost's box the backing's"
    for pw, ph, pxx, py in panes:
        row = py + ph // 2
        xs = [i for i in range(im.size[0]) if px[i, row]]
        assert abs(xs[0] - pxx) <= 2 and abs(xs[-1] + 1 - (pxx + pw)) <= 2, f"{n}: across at its middle {xs[0]}..{xs[-1] + 1}"
    pw, ph, pxx, py = panes[0]
    want = ph / 2 if corner is None else corner * k
    assert abs(r - want) <= 1.5, f"{n}: corners {r}, the backing's {want:.1f}"
    if r >= 6:
        row = py + round(0.2 * r)
        dy = r - (row + 0.5 - py)
        inset = r - (r * r - dy * dy) ** 0.5
        xs = [i for i in range(pxx, pxx + pw) if px[i, row]]
        print("   corner: in by", xs[0] - pxx, "at", row - py, "down, round", round(inset, 1))
        assert abs(xs[0] - pxx - inset) <= 2.5, f"{n}: as round as the backing"
assert len(FROST.search(frost["frostper"]).group(1).split(" + ")) == 2, "a box per line: two"
assert FROST.search(frost["froststrip"]).group(1).startswith(f"{shots['froststrip'][0]}x"), "the strip across the whole window"
placed = [l for l in log if l.startswith("overlay placed")]
assert len(set(placed)) >= 3, "placed anew"
# (paint time, over the picture of its still parts and all of it: with the frost as without it)
off = [times[f"frostoff{i}"] for i in (1, 2, 3)]
fr = [times[f"frost{i}"] for i in (1, 2, 3)]
assert all(off) and all(fr), "each drawn over the picture of its still parts"
o, a = (median(t[0] for t in off), median(t[1] for t in off)), (median(t[0] for t in fr), median(t[1] for t in fr))
print("paint: without the frost %.2f ms over it, %.2f all of it | with it %.2f, %.2f" % (*o, *a))
assert a[0] <= 1.5 * o[0] + 0.5 and a[1] <= 1.5 * o[1] + 0.5, "the frost costs the overlay's frames nothing"
PY
# … and it comes and goes with the overlay's box, faded through its opacity (each said with how many changes that took):
# away while NetherFlow's own window is in front, while paused, in the song's long break, over a game full screen, with
# the overlay switched off — and back each time —; faded under the pointer; the backing off: gone, none made till it's
# on again; Overlay frost Off: gone — then every choice back as it was
go "$SUNG,wait:overlay frost: on,island:front:1,wait:overlay frost: hidden,island:front:0,wait:overlay frost: on,pause,wait:overlay frost: hidden,play,wait:overlay frost: on,seek:0.52,wait:overlay frost: hidden,seek:0.212,wait:overlay frost: on,set:Overlay over full screen=Hide,island:ovlshot:full:1,wait:overlay frost: hidden,island:ovlshot:full:0,wait:overlay frost: on,island:ovlshot:full:-,set:Overlay over full screen=Show,set:Lyrics overlay=Off,wait:overlay frost: hidden,set:Lyrics overlay=On,wait:overlay frost: on,set:Overlay pointer fade=On,island:ovlshot:ptr:0.5:0.3,wait:opacity 0.15,island:ovlshot:ptr:0.02:0.97,wait:opacity 1.00,set:Overlay pointer fade=Off,set:Overlay backing=Off,wait:overlay frost: gone,rest:1,set:Overlay backing=Soft,wait:overlay frost: made,wait:overlay frost: on,set:Overlay frost=Off,wait:overlay frost: gone,rest:1,set:Overlay see-through=30%,set:Overlay backing=Off,set:Overlay backing colour=Black,set:Overlay backing see-through=60,look,look" 44 \
    'overlay frost: made | layered click-through' 'overlay frost: hidden | opacity 0.00' 'overlay frost: gone' 'knob Overlay frost = Off'
! grep -q 'not heard' "$T/log" || { echo "FAILED, run $n: the overlay's frost didn't come or go in time"; grep -E '^do |overlay (frost|shown|pointer)' "$T/log"; exit 1; }
python -I - "$T/log" <<'PY' || { echo "FAILED, run $n: the overlay's frost coming and going"; grep -E '^do |overlay (frost|shown|pointer)' "$T/log"; exit 1; }
import re, sys
log = open(sys.argv[1], encoding="utf-8", errors="replace").read().splitlines()
def at(act, after):
    return next(i for i, l in enumerate(log) if i > after and l.startswith("do " + act))
def said(i, j):
    return [l for l in log[i:j] if l.startswith("overlay frost: ")]
steps = lambda l: int(re.search(r"\| (\d+) steps$", l).group(1))
i = 0
for hide, show in (("island:front:1", "island:front:0"), ("pause", "play"), ("seek:0.52", "seek:0.212"), ("island:ovlshot:full:1", "island:ovlshot:full:0"), ("set:Lyrics overlay=Off", "set:Lyrics overlay=On")):
    h = at(hide, i)
    s = at(show, h)
    gone = said(h, s)
    assert gone and gone[-1].startswith("overlay frost: hidden | opacity 0.00 |") and steps(gone[-1]) >= 2, f"{hide}: faded away with it: {gone}"
    nxt = next((j for j, l in enumerate(log) if j > s and l.startswith("do ") and not l.startswith("do wait:")), len(log))
    back = [l for l in said(s, nxt) if l.startswith("overlay frost: on |")]
    assert back and "| opacity 1.00 |" in back[-1] and sum(map(steps, back)) >= 2, f"{show}: faded back with it: {said(s, nxt)}"
    print(hide, "->", gone[-1].split(" | layered")[0], "|", steps(gone[-1]), "steps;", show, "->", back[-1].split(" | layered")[0])
p = at("island:ovlshot:ptr:0.5:0.3", i)
q = at("island:ovlshot:ptr:0.02:0.97", p)
under, away = said(p, q), said(q, at("set:Overlay pointer fade=Off", q))
print("under the pointer:", [l.split(" | opacity ")[1].split(" |")[0] for l in under], "| away:", [l.split(" | opacity ")[1].split(" |")[0] for l in away])
assert any("| opacity 0.15 |" in l for l in under) and any("| opacity 1.00 |" in l for l in away), "faded under the pointer, back as it goes"
b = at("set:Overlay backing=Off", q)
s = at("set:Overlay backing=Soft", b)
assert said(b, s) == ["overlay frost: gone"], f"the backing off: gone, none made: {said(b, s)}"
f = at("set:Overlay frost=Off", s)
again = said(s, f)
assert again[0] == "overlay frost: made | layered click-through" and any(l.startswith("overlay frost: on |") for l in again), "on again: made again"
assert said(f, len(log)) == ["overlay frost: gone"], f"Overlay frost Off: gone, its window with it: {said(f, len(log))}"
PY
[ "$(grep -o 'overlay look .*' "$T/log" | tail -n 1)" = "$TODAY" ] || { echo "FAILED, run $n: every choice back as it was isn't the overlay as it was"; grep 'overlay look' "$T/log" | tail -n 2; exit 1; }
