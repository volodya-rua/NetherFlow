# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the island, notifications, Hide controls (island.rs; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# (a test run's island is made off the screen and never shown; its notifications are written to the log, never shown;
# no key is taken from the keyboard)
# the island told what's playing as songs change, pause and play (the beat with them); pressed on it — play, next, like
# twice, repeat three times (all as they were) — each is the app's own press
go "look,next,look,pause,look,island:play,look,island:next,look,island:like,island:like,island:repeat,island:repeat,island:repeat,look" 7 \
    'island On | glow true | shown true | moving false | song Crystal clear | by The Testers | playing true' \
    'song नया गीत | by परीक्षक | playing true' 'song नया गीत | by परीक्षक | playing false | t ' '| beat off' \
    'island cmd toggle' 'island cmd next' 'song புதிய பாடல் | by சோதனையாளர்கள் | playing true' 'island cmd like' 'island cmd repeat'
# what it shows, as PNGs: the pill, then opened (its cover, the song, the timeline, the controls, the volume). (The
# folder as Windows names it: the app is given it inside its steps, where Git Bash doesn't turn /tmp into C:/…)
rm -f "$T/island-pill.png" "$T/island-open.png"
ISLAND_AT=$(cygpath -m "$T" 2>/dev/null || echo "$T")
go "look,island:shot:$ISLAND_AT/island-pill.png,look,island:pill,look,look,island:shot:$ISLAND_AT/island-open.png,look" 4.5 'island cmd shot 1.00'
[ -s "$T/island-pill.png" ] && [ -s "$T/island-open.png" ] || { echo "FAILED: the island's pictures weren't made"; exit 1; }
# only the island's own black takes the pointer: its middle and a hair past its edge are its; 8 px below it — its glow
# and shadow — goes through to what's under it (the same rule the window's pointer check uses, ~30 a second)
go "look,look,island:probe:0:0,look,island:probe:0:18.5,look,island:probe:0:26,look,island:probe:0:-26,look" 6.5 'island cmd probe 1.00' 'island cmd probe 0.00'
said=$(grep -o 'island cmd probe [01].00' "$T/log" | awk '{ printf "%s ", $4 }')
[ "$said" = "1.00 1.00 0.00 0.00 " ] || { echo "FAILED: the island's pointer rule: on it, at its edge, in its glow, above it said $said"; exit 1; }
# the Edge look (Settings › Island look): a black tab flush with the top edge, melting into it. Its pictures closed, a
# quarter, half and three quarters open (held there: island:freeze) and open; only its black takes the pointer — its
# middle and its flare by the edge, not its glow below it or beside the flare
rm -f "$T"/edge-*.png
go "set:Island look=Edge,look,look,island:shot:$ISLAND_AT/edge-top.png,island:freeze:0.25,island:shot:$ISLAND_AT/edge-top-25.png,island:freeze:0.5,island:shot:$ISLAND_AT/edge-top-50.png,island:freeze:0.75,island:shot:$ISLAND_AT/edge-top-75.png,island:freeze:1,island:shot:$ISLAND_AT/edge-top-open.png,island:freeze:off,island:probe:0:0,look,island:probe:0:21,look,island:probe:-96:-14,look,island:probe:-105:5,look" 12 'look Edge' 'island cmd shot 1.00'
said=$(grep -o 'island cmd probe [01].00' "$T/log" | awk '{ printf "%s ", $4 }')
[ "$said" = "1.00 0.00 1.00 0.00 " ] || { echo "FAILED: the Edge look's pointer rule: its middle, its glow, its flare, beside the flare said $said"; exit 1; }
# hovered, closed, it swells a hair (3 deeper) — never out toward open: "when I hover over it, slim" (the user, 15 Dec; on
# a side it stood 23 further out, 30 deep to 53). At rest and with the tests' pointer resting on its middle, on the left,
# the right and the top, each picture taken once its landing's wobble is over
rm -f "$T"/hover-*.png
go "island:drop:0.02:0.5,look,look,look,look,look,island:shot:$ISLAND_AT/hover-left-rest.png,island:point:0:0,look,look,look,look,island:shot:$ISLAND_AT/hover-left.png,island:point:off,look,island:drop:0.98:0.5,look,look,look,look,look,island:shot:$ISLAND_AT/hover-right-rest.png,island:point:0:0,look,look,look,look,island:shot:$ISLAND_AT/hover-right.png,island:point:off,look,island:drop:0.5:0.02,look,look,look,look,look,island:shot:$ISLAND_AT/hover-top-rest.png,island:point:0:0,look,look,look,look,island:shot:$ISLAND_AT/hover-top.png,island:point:off,look" 22 'island cmd edge-left' 'island cmd edge-right' 'island cmd edge-top'
python -I - "$T" <<'PY' || { echo "FAILED: the Edge look hovered: out toward the front, or not a hair deeper"; exit 1; }
import sys
from PIL import Image
def deep(f, top):
    x0, y0, x1, y1 = Image.open(f).getchannel("A").point(lambda v: 255 if v > 250 else 0).getbbox()  # (its black alone)
    return y1 - y0 if top else x1 - x0
for side in ("left", "right", "top"):
    rest, hov = (deep(f"{sys.argv[1]}/hover-{side}{k}.png", side == "top") for k in ("-rest", ""))
    print(side, "deep at rest", rest, "| hovered", hov)
    assert rest < hov <= rest * 1.15
PY
# a game in front of it (island:game:1 — in use, Windows' word: another app over the whole of its screen, or the pointer
# hidden as a game hides it): the pointer goes through it everywhere, its middle too, and resting on it doesn't swell it;
# the game gone (island:game:0), its middle is its again and the pointer resting there swells it (the user's "when i am
# playing games and all idk how but suddenly i am clicking on the dynamic island", 15 Dec)
rm -f "$T"/game-*.png
go "island:drop:0.5:0.02,look,look,look,look,look,island:shot:$ISLAND_AT/game-rest.png,island:game:1,look,island:probe:0:0,island:point:0:0,look,look,look,look,island:shot:$ISLAND_AT/game-on.png,island:game:0,look,look,look,look,island:shot:$ISLAND_AT/game-off.png,island:probe:0:0,island:point:off,look" 11.5 'island cmd game 1.00' 'island cmd game 0.00'
said=$(grep -o 'island cmd probe [01].00' "$T/log" | awk '{ printf "%s ", $4 }')
[ "$said" = "0.00 1.00 " ] || { echo "FAILED: a game in front: the island's middle should let the pointer through, and be its again after ($said)"; exit 1; }
python -I - "$T" <<'PY' || { echo "FAILED: a game in front: the pointer resting on the island swelled it, or it didn't swell after"; exit 1; }
import sys
from PIL import Image
def deep(k):
    x0, y0, x1, y1 = Image.open(f"{sys.argv[1]}/game-{k}.png").getchannel("A").point(lambda v: 255 if v > 250 else 0).getbbox()
    return y1 - y0
rest, on, off = deep("rest"), deep("on"), deep("off")
print("game: deep at rest", rest, "| pointed at with a game in front", on, "| the game gone", off)
assert on <= rest + 1 and off >= rest + 2  # (resting on it with a game in front: as at rest; the game gone: swelled)
PY
# let go near the bottom middle: the nearest of the left and right edges (never the bottom); near a bottom corner: that
# side; near the top: the top
go "island:drop:0.45:0.97,look,island:drop:0.03:0.98,look,island:drop:0.97:0.98,look,island:drop:0.5:0.03,look" 5 'island cmd edge-top'
said=$(grep -o 'island cmd edge-[a-z]*' "$T/log" | awk '{ printf "%s ", $3 }')
[ "$said" = "edge-left edge-left edge-right edge-top " ] || { echo "FAILED: the Edge look dropped near the bottom middle, the bottom left and right corners and the top went to $said"; exit 1; }
# on the left and right edges, closed and open; Island position's Top middle brings it back to the top; Floating again
# (where the floating one was), and Edge again (from the top middle)
go "island:drop:0.02:0.5,look,look,island:shot:$ISLAND_AT/edge-left.png,island:freeze:1,island:shot:$ISLAND_AT/edge-left-open.png,island:freeze:off,island:drop:0.98:0.5,look,look,island:shot:$ISLAND_AT/edge-right.png,island:freeze:1,island:shot:$ISLAND_AT/edge-right-open.png,island:freeze:off,look" 9 'island cmd edge-left' 'island cmd edge-right'
# moved and Done without a drag: it stays where it was (a tab near the top of the left edge, not onto the top); moved
# and Top middle: there at once, the move done
go "island:drop:0.02:0.15,look,set:Island position=Move it,look,set:Island position=Done,look,set:Island position=Move it,look,set:Island position=Top middle,look,look" 6 'island cmd edge-top' 'moving false'
said=$(grep -o 'island cmd edge-[a-z]*\|island cmd move-done' "$T/log" | awk '{ printf "%s ", $3 }')
[ "$said" = "edge-left edge-left move-done edge-top move-done " ] || { echo "FAILED: the Edge look moved, Done without a drag and Top middle while moved went $said"; exit 1; }
go "set:Island position=Top middle,look,island:shot:$ISLAND_AT/edge-reset.png,set:Island look=Floating,look,island:shot:$ISLAND_AT/edge-floating.png,set:Island look=Edge,look,island:shot:$ISLAND_AT/edge-again.png,set:Island look=Floating,look" 7 'island cmd edge-top' 'look Floating' 'look Edge'
for f in top top-25 top-50 top-75 top-open left left-open right right-open reset floating again; do
    [ -s "$T/edge-$f.png" ] || { echo "FAILED: the Edge look's picture $f wasn't made"; exit 1; }
done
# Island beat's Dots ("fix the dots in the island beat", the user, 22 Dec), filmed closed on both looks with the tests'
# pretend music (NETHERFLOW_LOUD: a beat twice a second): a column of round dots for each band, none run together, as far
# apart down as across (they were squeezed down), in the island's black; and moving with the music
rm -rf "$T"/dots-*
mkdir -p "$T/dots-float" "$T/dots-edge"
NETHERFLOW_LOUD=1 go "island:front:0,set:Island beat=Dots,look,look,look,island:shot:strip:40:$ISLAND_AT/dots-float,look,look,look,look,look,set:Island look=Edge,look,look,look,look,look,island:shot:strip:40:$ISLAND_AT/dots-edge,look,look,look,look,look,set:Island beat=Bars,set:Island look=Floating,look" 13 'playing true' 'look Edge'
python -I - "$T" <<'PY' || { echo "FAILED: Island beat's Dots: not round dots evenly apart in every column, or not moving with the music"; exit 1; }
import sys, glob
import numpy as np
from PIL import Image
def dots(f, back):
    # its lit dots: what's lit on its black at its far end, where its beat is (the last `back` px of its middle row — the
    # song's name stops short of it): each one's middle and size
    a = np.asarray(Image.open(f).convert("RGBA")).astype(int)
    solid, rgb = a[..., 3] >= 250, a[..., :3]
    ys = np.nonzero(solid)[0]
    x1 = np.nonzero(solid[(ys.min() + ys.max()) // 2])[0].max()
    lit = solid & (rgb.max(-1) > 70)
    lit[:, : int(x1 - back * a.shape[1] / 600)] = False
    seen, out = np.zeros_like(lit), []
    for y, x in zip(*np.nonzero(lit)):
        if seen[y, x]:
            continue
        st, px = [(y, x)], []
        seen[y, x] = True
        while st:
            cy, cx = st.pop()
            px.append((cy, cx))
            for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
                if 0 <= ny < lit.shape[0] and 0 <= nx < lit.shape[1] and lit[ny, nx] and not seen[ny, nx]:
                    seen[ny, nx] = True
                    st.append((ny, nx))
        p = np.array(px)
        out.append((p[:, 1].mean(), p[:, 0].mean(), np.ptp(p[:, 1]) + 1, np.ptp(p[:, 0]) + 1))
    return out, int(rgb[lit].sum())
def lines(v, gap):
    # the middles of the columns (or rows) these fall in
    out = []
    for x in sorted(v):
        if out and x - out[-1][-1] < gap:
            out[-1].append(x)
        else:
            out.append([x])
    return [sum(g) / len(g) for g in out]
for name, n, back in (("dots-float", 7, 48), ("dots-edge", 5, 36)):
    fr = sorted(glob.glob(f"{sys.argv[1]}/{name}/strip-*.png"))
    s = Image.open(fr[0]).width / 600
    seen = [dots(f, back) for f in fr]
    big = [p for ds, _ in seen for p in ds if p[2] > 5 * s or p[3] > 5 * s or abs(p[2] - p[3]) > 1.5 * s]
    cols = [len(lines([p[0] for p in ds], 2 * s)) for ds, _ in seen]
    most = max(seen, key=lambda f: len(f[0]))[0]
    across, down = (np.diff(lines(v, 2 * s)) for v in ([p[0] for p in most], [p[1] for p in most]))
    light = [t for _, t in seen]
    print(name, len(fr), "frames | dots", min(len(f[0]) for f in seen), "to", len(most), "| columns", min(cols), "to", max(cols), "| apart across", np.round(across, 2), "down", np.round(down, 2), "| run together", len(big), "| light", min(light), "to", max(light))
    assert len(fr) == 40 and not big and min(cols) == max(cols) == n and len(most) >= 2 * n
    assert len(down) >= 2 and abs(np.median(across) - np.median(down)) <= 0.75 * s
    assert min(light) < 0.8 * max(light)  # (moving with the music)
PY
# the Edge look opens on a click, never on the pointer alone; a press off it, or Esc, closes it. Ctrl+Alt+I asks where to
# go instead of the mover - the other two edges' keys (on the top: A left | D right) -: A pours it onto the left edge,
# there Esc leaves it where it is, D onto the right, the shortcut twice asks and stops asking, W back onto the top
go "set:Island look=Edge,look,island:pill,look,island:outside,look,island:pill,look,island:key-esc,look,island:hotkey,look,island:key-a,look,look,island:hotkey,look,island:key-esc,look,island:hotkey,look,island:key-d,look,look,island:hotkey,look,island:hotkey,look,island:hotkey,look,island:key-w,look,look,set:Island look=Floating,look" 14 'island cmd edge-left' 'island cmd edge-right' 'island cmd edge-top'
said=$(grep -o 'island cmd edge-[a-z]*' "$T/log" | awk '{ printf "%s ", $3 }')
[ "$said" = "edge-left edge-right edge-top " ] || { echo "FAILED: the Edge look asked where to go (A, Esc, D, asked twice, W) went $said"; exit 1; }
# away (here the island off; for the user, NetherFlow in front), the shortcut brings out the mover as before - never an
# ask no one sees, which would take W, A, D and Esc from every app
go "set:Island look=Edge,set:Island=Off,look,island:hotkey,look,island:done,look,set:Island=On,set:Island look=Floating,look" 5 \
    'island Off | glow true | shown true | moving true' 'island cmd move-done' 'island On | glow true | shown true | moving false'
# the floating one let go by the left side of its screen, the right, the middle: across everywhere, never stood up ("i
# don't want the floating dynamic island to be vertical", the user, 15 Dec); opened by a side, the player. Frame by frame
# as it's let go by a side and back: across the whole way, never an empty frame (the open player closed by a press on
# its cover: a press off it closes only the Edge look). Another app taken as in front (island:front:0) in each film run:
# the focus Windows now and then gives a test's own off-screen window hid the island a frame or two (it hides while
# NetherFlow's in front, as it should), 15 Dec
rm -rf "$T"/side-* "$T"/turn-*
mkdir -p "$T/turn-up" "$T/turn-down"
go "island:front:0,set:Island look=Floating,look,island:shot:strip:75:$ISLAND_AT/turn-up,island:drop:0.03:0.5,look,look,look,island:shot:$ISLAND_AT/side-left.png,island:pill,look,look,island:shot:$ISLAND_AT/side-open.png,island:art,look,look,island:drop:0.97:0.5,look,look,look,island:shot:$ISLAND_AT/side-right.png,island:shot:strip:75:$ISLAND_AT/turn-down,island:drop:0.5:0.5,look,look,look,look,look,look" 15 'island cmd side 0.00'
said=$(grep -o 'island cmd side -*[01].00' "$T/log" | awk '{ printf "%s ", $4 }')
[ "$said" = "0.00 0.00 0.00 " ] || { echo "FAILED: the floating island let go by the left side, the right and the middle went $said (never stood up: 0)"; exit 1; }
python -I - "$T" <<'PY' || { echo "FAILED: the floating island by a side: stood up, or a frame with nothing in it (or frames missing)"; exit 1; }
import sys, glob
import numpy as np
from PIL import Image
def look(f):
    a = np.asarray(Image.open(f).convert("RGBA")).astype(int)
    ys, xs = np.nonzero(a[..., 3] >= 250)
    if not len(xs):
        return 0, 1, 0  # (nothing solid on it: a blink)
    return xs.max() - xs.min() + 1, ys.max() - ys.min() + 1, int(((a[..., 3] >= 250) & (a[..., :3].max(-1) > 80)).sum())
for f in ("side-left", "side-right"):
    w, h, _ = look(f"{sys.argv[1]}/{f}.png")
    print(f, w, "x", h)
    assert w > 3 * h  # (across)
for d in ("turn-up", "turn-down"):
    fr = [look(f) for f in sorted(glob.glob(f"{sys.argv[1]}/{d}/strip-*.png"))]
    rows = open(f"{sys.argv[1]}/{d}/times.txt").read().split("\n")
    print(d, len(fr), "frames | least lit", min((f[2] for f in fr), default=0), "| least wide for its height", min((f[0] / f[1] for f in fr), default=0))
    for i, f in enumerate(fr):
        if f[2] <= 300 or f[0] <= 3 * f[1]:
            print("  frame", i, f, "| its row:", rows[i] if i < len(rows) else "-")  # (which, and when: for the reader of a failure)
    assert len(fr) == 75 and min(f[2] for f in fr) > 300 and all(f[0] > 3 * f[1] for f in fr)  # (the cover alone is 22 × 22)
PY
# held by a side (a long press): moved — gathered into a round drop (since 15 Dec, tests/island_carry.py), never a capsule;
# Esc: where it was, across (never stood up: the user, 15 Dec)
rm -rf "$T"/held-* "$T"/drag-*
go "island:front:0,set:Island look=Floating,look,island:drop:0.03:0.5,look,look,island:hold,look,look,look,look,island:shot:$ISLAND_AT/held-up.png,island:key-esc,look,look,look,look,island:shot:$ISLAND_AT/held-back.png" 8 'island cmd side 0.00' 'island cmd move' 'island cmd move-done'
# held and dragged from the middle to the left side (island:drag: as the system's dragging has it, never let go), back to
# the middle, let go: across the whole way — frame by frame, both ways, each frame round (never a box), never empty
mkdir -p "$T/drag-up" "$T/drag-down"
go "island:front:0,set:Island look=Floating,look,island:drag:0.5:0.5,look,island:shot:strip:70:$ISLAND_AT/drag-up,island:drag:0.03:0.5,look,look,look,look,island:shot:$ISLAND_AT/drag-left.png,island:shot:strip:70:$ISLAND_AT/drag-down,island:drag:0.5:0.5,look,look,look,look,island:shot:$ISLAND_AT/drag-mid.png,island:drag:off,look" 10 'island cmd side 0.00'
said=$(grep -o 'island cmd side -*[01].00' "$T/log" | awk '{ printf "%s ", $4 }')
[ "$said" = "0.00 0.00 0.00 0.00 " ] || { echo "FAILED: the island dragged to the left side and back, then let go, went $said (never stood up: 0)"; exit 1; }
python -I - "$T" <<'PY' || { echo "FAILED: the island held or dragged by a side: stood up, a box, an empty frame or no round drop when held"; exit 1; }
import sys, glob
import numpy as np
from PIL import Image
def look(f):
    a = np.asarray(Image.open(f).convert("RGBA")).astype(int)
    m = a[..., 3] >= 250
    ys, xs = np.nonzero(m)
    x0, x1, y0, y1 = xs.min(), xs.max(), ys.min(), ys.max()
    box = any(m[y, x] for y in (y0, y1) for x in (x0, x1))  # (its corners' own pixels filled: square corners)
    return x1 - x0 + 1, y1 - y0 + 1, box, int((m & (a[..., :3].max(-1) > 80)).sum())
w, h, box, lit = look(f"{sys.argv[1]}/held-up.png")
print("held-up", w, "x", h)
assert abs(w - h) <= 4 and w <= 52 * 1.5 and not box  # (a round drop)
for f in ("held-back", "drag-left", "drag-mid"):
    w, h, box, lit = look(f"{sys.argv[1]}/{f}.png")
    print(f, w, "x", h)
    assert w > 3 * h and not box  # (across)
for d in ("drag-up", "drag-down"):
    fr = [look(f) for f in sorted(glob.glob(f"{sys.argv[1]}/{d}/strip-*.png"))]
    print(d, len(fr), "frames | least lit", min(f[3] for f in fr), "| least wide for its height", min(f[0] / f[1] for f in fr))
    assert len(fr) == 70 and min(f[3] for f in fr) > 300 and not any(f[2] for f in fr)
    assert all(f[0] > 3 * f[1] for f in fr)  # (across the whole way)
PY
# the user's 15 Dec, from a screen recording of 321232b: "What is this piece of shit man !". Picked up (pressed and held,
# real window messages posted to a test run's own island, never the real mouse), it's a round drop carried with its
# middle under the pointer, 1:1, drawn out by its speed, never words or a capsule while carried, never off its screen;
# let go, it flies there and spreads, its words last — the Edge look from the left side onto the top, then the right;
# the floating one by the left side, then the middle (tests/island_carry.py). Its strip: $T/island-strip.png
# (PICS=<file>: there instead)
python -I tests/island_carry.py "$EXE" "$ISLAND_AT" "${PICS:--}" $NET || { echo "FAILED: the island carried as a drop: off the pointer, not round, words while carried, off its screen or not landed as it should"; exit 1; }
# NetherFlow in front (island:front:1 - a test window never is): neither look there, its picture all see-through - nor
# once moved meanwhile (the mover, out wherever NetherFlow is) and let go on an edge, the move done; behind another app
# again (front:0), back
rm -f "$T"/front-*.png
go "set:Island look=Edge,look,island:front:1,look,look,island:shot:$ISLAND_AT/front-edge.png,island:hotkey,look,island:drop:0.02:0.5,look,look,look,look,island:shot:$ISLAND_AT/front-dropped.png,set:Island look=Floating,look,look,island:shot:$ISLAND_AT/front-floating.png,island:front:0,look,look,island:shot:$ISLAND_AT/front-back.png,set:Island look=Edge,set:Island position=Top middle,set:Island look=Floating,look" 12 \
    'island On | glow true | shown false | moving false' 'island On | glow true | shown true | moving true' 'island cmd edge-left' 'island cmd move-done'
python -I - "$T" <<'PY' || { echo "FAILED: NetherFlow in front, the island still there (or not back behind another app)"; exit 1; }
import sys
import numpy as np
from PIL import Image
seen = {f: int(np.asarray(Image.open(f"{sys.argv[1]}/front-{f}.png").convert("RGBA"))[..., 3].max()) for f in ("edge", "dropped", "floating", "back")}
ok = seen["edge"] == seen["dropped"] == seen["floating"] == 0 < seen["back"]
ok or print("the island's most opaque pixel:", seen)
sys.exit(not ok)
PY
# Alt+Tab pressed on NetherFlow (island:front:passing - the system's own switcher in front): the island stays away; out
# once another app's in front (front:0); through the switcher back to NetherFlow, out till NetherFlow's in front, then away
go "look,island:front:1,look,look,island:front:passing,look,look,island:front:0,look,look,island:front:passing,look,look,island:front:1,look,look" 9.5 'island On | glow true | shown false'
said=$(awk '/^do island:front:/ { f = substr($2, 14); n = 0; next } /^do look/ { n++ } /^   island On/ && n == 2 && f != "" { printf "%s:%s ", f, ($0 ~ /\| shown true \|/) ? "out" : "away"; f = "" }' "$T/log")
[ "$said" = "1:away passing:away 0:out passing:out 1:away " ] || { echo "FAILED: the island through Alt+Tab's switcher went $said"; exit 1; }
# Settings › Island position: moved (out, held to be dragged), Done on it; the glow off and on; the island off — told
# nothing, away — and on again
go "set:Island position=Move it,look,island:done,look,set:Island glow=Off,look,set:Island glow=On,set:Island=Off,look,set:Island=On,look" 5.6 \
    'island On | glow true | shown true | moving true' 'island cmd move-done' 'island On | glow true | shown true | moving false' \
    'island On | glow false' 'island Off | glow true | shown false | moving false | song -' 'island On | glow true | shown true | moving false | song Crystal clear'
# a notification (written here, never shown); clicked, the window's brought up (not in a test run) and Settings opened
go "island:notify:Something new is out,look,island:clicked:update,look,key:Escape" 3.5 \
    'notify NetherFlow | Something new is out | test' 'notify clicked update' 'island front' 'panel Some(Settings)'
# Hide controls On: the controls gone after a few still seconds (a thin line for the song left), back at a mouse move
go "set:Hide controls=On,look,look,look,look,look,look,look,look,look,hover:640:400,look,look" 6.5 \
    'hide On | idle true | op 0.00 | shield true' 'hide On | idle false | op 1.00 | shield false'
# (kept) gone again, the mouse resting on Play: a press there only brings them back (the shield takes it); the next
# one pauses
go "hover:173:732,look,look,look,look,look,look,look,look,look,click:173:732,look,look,click:173:732,look,set:Hide controls=Full screen,look" 8 \
    'hide On | idle true | op 0.00 | shield true' 'hide On | idle false | op 1.00 | shield false' 'hide Full screen | idle false'
after=$(awk '/^do click:173:732$/ { n++; w = 1; next } w && /^do look/ { printf "%d %s ", n, ($0 ~ /\| playing true \|/) ? "playing" : "paused"; w = 0 }' "$T/log")
[ "$after" = "1 playing 2 paused " ] || { echo "FAILED: with the controls away, a press on Play should only bring them back, and the next pause ($after)"; exit 1; }
# its ground (Settings › Island background, the user's word, 15 Dec): a colour of their own — the mood's to start from,
# then the one picked —, as bright as picked; a picture of theirs, its copy kept beside what the app keeps (the one
# chosen free to go), the copy before gone; black again. Its rows only while they're for the ground picked. (Windows'
# boxes never opened in a test: the colour and the picture given)
GROUND_PIC=$(cygpath -m "$PWD/tests/pic-qr-lib.png" 2>/dev/null || echo "$PWD/tests/pic-qr-lib.png")
go "settings,look,set:Island background=Colour,look,set:Island colour=Pick=#2d6cdf,look,set:Island brightness=100%,look,set:Island background=Picture,set:Island picture=Choose=$GROUND_PIC,look,look,set:Island picture=Choose=$GROUND_PIC,look,look" 6 \
    '| ground black' '| ground colour #2d6cdf 60%' '| ground colour #2d6cdf 100%' '| ground picture island-' "said Island picture: Windows' file box isn't opened in a test"
[ "$(ls "$T/p" | grep -c '^island-.*\.png$')" = 1 ] || { echo "FAILED: the island's picture should be kept once, the copy before gone ($(ls "$T/p" | grep '^island-' | tr '\n' ' '))"; exit 1; }
go "set:Island background=Black,look,look" 2.5 '| ground black'
! grep -q '| ground picture' "$T/log" || { echo "FAILED: Black should take the island's picture off"; exit 1; }
# Island picture's editor (the user's word, 15 Dec: "crop or rotate or zoom in or out the image i want for the dynamic
# island"): opened as a picture's chosen (above) and by its row's Edit; its crop kept and the island drawn by it (moved,
# zoomed, turned); Esc shuts the editor; a new picture starts from its middle again
go "set:Island background=Picture,look,set:Island picture=Crop=0.3;0.6;2;90,look,look,set:Island picture=Edit,look,look,key:Escape,look,look" 6.5 \
    '| ground picture island-' '| crop 0.30,0.60 2.00x 90°' 'island edit open | ' 'island edit done | '
grep -q '^said .*choose one first' "$T/log" && { echo "FAILED: Edit should open the editor on the picture kept"; exit 1; }
go "set:Island picture=Choose=$GROUND_PIC,look,look,key:Escape,look" 4.5 '| crop 0.50,0.50 1.00x 0°' 'island edit open | ' 'island edit done | '
# a phone's photo taken upright — its pixels lying down, its EXIF saying to turn them (orientation 6) —: kept upright,
# as the editor shows it, so the island shows it so too (the review's find, 15 Dec: the island had it sideways)
if command -v ffmpeg >/dev/null; then
    ffmpeg -v error -y -f lavfi -i color=c=red:s=64x32 -frames:v 1 "$T/lying.jpg" && python -I - "$T/lying.jpg" <<'EOF' || { echo "FAILED: the turned test photo wasn't made"; exit 1; }
import struct, sys
p = sys.argv[1]
b = open(p, 'rb').read()
assert b[:2] == b'\xff\xd8'
# an APP1 Exif block: a big-endian TIFF header, one entry — Orientation (0x0112), a SHORT, 6
tiff = b'MM\x00\x2a' + struct.pack('>I', 8) + struct.pack('>H', 1) + struct.pack('>HHIHH', 0x0112, 3, 1, 6, 0) + struct.pack('>I', 0)
app1 = b'Exif\x00\x00' + tiff
open(p, 'wb').write(b[:2] + b'\xff\xe1' + struct.pack('>H', len(app1) + 2) + app1 + b[2:])
EOF
    go "set:Island picture=Choose=$(cygpath -m "$T/lying.jpg"),look,look,key:Escape,look" 4.5 'island edit open | 32x64'
    kept=$(ls "$T/p" | grep '^island-.*\.png$' | head -1)
    python -I -c "import struct, sys; b = open(sys.argv[1], 'rb').read(); sys.exit(0 if struct.unpack('>II', b[16:24]) == (32, 64) else 1)" "$T/p/$kept" || { echo "FAILED: the photo wasn't kept upright for the island ($kept)"; exit 1; }
fi
# Island background's Background (the user's word, 15 Dec: "for the island add so that i can also choose the
# backgrounds too"): one of the app's, moving, in the mood's colours — drawn on a thread of its own, the island taking
# each frame as it comes: the open island far brighter over it than over black; Island scene picks another. Zoomed out
# below filling the island ("i can't go below 100%"): kept so. The app's own colour picker ("make the color picker look
# better man") opened by Pick; Esc puts the colour back
go "set:Island background=Black,look,island:pill,look,look,look,look,island:shot:$ISLAND_AT/ground-black.png,set:Island background=Background,look,look,look,look,island:shot:$ISLAND_AT/ground-scene.png,set:Island scene=Aurora,look,look" 9 \
    '| ground scene As the app' '| ground scene Aurora'
python -I - "$ISLAND_AT/ground-black.png" "$ISLAND_AT/ground-scene.png" <<'EOF' || { echo "FAILED: the island's background didn't show"; exit 1; }
import sys
from PIL import Image
def mean(p):
    px = [q for q in Image.open(p).convert('RGBA').getdata() if q[3] > 200]
    return sum(max(q[:3]) for q in px) / max(len(px), 1)
black, scene = mean(sys.argv[1]), mean(sys.argv[2])
print('mean over black', round(black, 1), 'over the background', round(scene, 1))
sys.exit(0 if scene > black + 12 else 1)
EOF
go "set:Island background=Picture,set:Island picture=Crop=0.5;0.5;0.4;0,look,set:Island colour=Pick,look,key:Escape,look" 4 \
    '| crop 0.50,0.50 0.40x 0°' 'picker open | Island colour | #' 'picker done | Island colour | put back'
