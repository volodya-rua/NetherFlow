# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- The song's page laid out your own way (place.rs; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# The user's word, 16 Dec: "Custom layout designing". Settings › Layout: a ready one — its parts glide there, and their
# presses go with them (Centered: Play in the middle of the window's foot); on home too, from a start on (the user's
# word, 22 Dec); kept after a restart; Classic: nothing kept
NET0=$NET
rm -rf "$T/pl0"
NET="$NET0 --profile $T/pl0"
play="find:crystal,look,look,look,result:0,look,look"
go "$play,set:Layout=Centered,look,look,look,click:601:732,look,click:601:732,look,home,look,look,look" 9 \
    'layout Centered | design false | Timeline 640,662 717x38, Buttons 640,732 322x100, Song' '| playing false |'
[ "$(grep '^do look' "$T/log" | sed 's/.*| playing \([a-z]*\) .*/\1/' | tail -n 5 | tr '\n' ' ')" = "false true true true true " ] || { echo "FAILED, run $n: Play moved to the middle wasn't pressed there"; grep '^do ' "$T/log" | tail -n 9; exit 1; }
grep '^   layout' "$T/log" | tail -n 1 | grep -q 'design false | Timeline 640,662 717x38, Buttons 640,732 322x100,' || { echo "FAILED, run $n: home should show the layout picked"; grep '^   layout' "$T/log" | tail -n 2; exit 1; }
# (kept) Minimal: the song, its buttons, the time and the volume gone, and nothing to press where they were (Like)
go "look,$play,look,set:Layout=Minimal,look,look,look,click:950:732,look" 8 'layout Centered | design false' 'layout Minimal | design false | Lyrics' 'Song off, Actions off, Time off, Volume off'
grep '^   layout' "$T/log" | head -n 1 | grep -q 'Buttons 640,732 322x100,' || { echo "FAILED, run $n: home after a restart should show the layout kept at once"; grep '^   layout' "$T/log" | head -n 1; exit 1; }
# Design: each part in its frame over the song's page: the volume dragged up into the middle (caught by it), the buttons
# made larger by their corner, the time hidden by its ×, then Done
go "set:Layout=Classic,$play,set:Layout=Design,look,drag:1180:745:673:300,look,drag:382:787:500:850,look,click:956:703,look,click:860:37,look,look" 9.5 'layout Design | design true |' 'layout Design | design false |' ' Time off,'
python -I tests/place-dragged.py "$T/log" || { echo "FAILED, run $n: the parts weren't moved and sized as they were dragged"; grep '^   layout' "$T/log" | tail -n 3; exit 1; }
# (kept, and Esc shuts the designer) the window as small as it goes (960 wide): every part still in it
go "$play,size:900x600,look,look,set:Layout=Design,look,key:Escape,look" 7.5 'layout Design | design true |' 'layout Design | design false |' 'Volume 480,'
grep '^   layout' "$T/log" | tail -n 1 | grep -q 'design false .*Volume 480,' || { echo "FAILED, run $n: Esc should shut the designer, and the song's page stay"; grep '^   layout' "$T/log" | tail -n 2; exit 1; }
# (the boxes behind the controls: each as large as what's in it, in every layout and with the next song's name too)
rm -rf "$T/pl9"
NET="$NET0 --profile $T/pl9"
go "set:Frosted background=On,$play,rest:1,look,set:Layout=Centered,rest:1.6,look,set:Layout=Split,rest:1.6,look,set:Layout=Minimal,rest:1.6,look,next,rest:2,look" 14 'layout Split | design false |' '| boxes '
python -I tests/place-boxes.py "$T/log" 5 || { echo "FAILED, run $n: a box behind the controls should hold what's in it"; grep '^   layout' "$T/log" | tail -n 5; exit 1; }
NET="$NET0 --profile $T/pl0"
go "set:Layout=Classic,look,set:Layout=Design,look" 3 'layout Classic | design false |' # (no song yet: home — nothing to lay out)
grep -q '"netherflow.layout"' "$T/pl0/store.json" && { echo "FAILED, run $n: Classic should keep nothing"; exit 1; }
# Each piece of the page a part of its own (lane 1D): a button dragged up into the middle (Play, caught by it) — pressed
# there, nothing where it was —; an action hidden by its × (Like's, shown under the pointer) — nothing to press there
rm -rf "$T/pl1"
NET="$NET0 --profile $T/pl1"
go "$play,set:Layout=Design,look,drag:173:732:640:420,look,hover:746:732,look,click:788:714,look,click:860:37,look,look,click:173:732,look,click:640:420,look,look,click:746:732,look" 13 \
    'layout Design | design true | Play 640,420 100x100 | frames' 'layout Design | design false | Play 640,420 100x100, Like off'
[ "$(sed -n '/^do click:173:732/,$p' "$T/log" | grep '^do look' | sed 's/.*| playing \([a-z]*\) .*/\1/' | tr '\n' ' ')" = "true false false false " ] || { echo "FAILED, run $n: Play should be pressed where it was put, not where it was"; grep '^do ' "$T/log" | tail -n 7; exit 1; }
sed -n '/^do click:746:732/,$p' "$T/log" | grep -q 'liked true' && { echo "FAILED, run $n: a hidden Like was pressed"; exit 1; }
# (kept) Customize › Layout › Design snap on a grid of 16: a button let go with its edges on the grid's lines (Next)
go "set:Design snap=Grid 16,$play,set:Layout=Design,look,drag:242:732:500:300,look,click:860:37,look" 8 'layout Design | design false | Play 640,420 100x100, Next 497,305 34x34, Like off'
# a design kept before the pieces (its seven parts alone) draws as it did: each piece where its group's move takes it —
# the buttons half as large again in the middle, Play pressed there
rm -rf "$T/pl2"
NET="$NET0 --profile $T/pl2"
go "$play,set:Layout=Design,look,look,click:860:37,look" 7 'layout Classic | design true | | frames Lyrics'
cp "$T/log" "$T/log-own"
python -I - "$T/pl2/store.json" <<'PYEOF'
import json, sys
s = json.load(open(sys.argv[1], encoding="utf-8"))
s["netherflow.layout"] = {"name": "Design", "win": [1280, 800], "Buttons": [1, 0.5, 0.45, 1.5, 0, 0, False], "Time": [2, 0.96, -36, 1, 0, 0, True]}
json.dump(s, open(sys.argv[1], "w", encoding="utf-8"))
PYEOF
go "$play,set:Layout=Design,look,look,click:860:37,look,click:582:360,look,look" 9 'layout Design | design true | Buttons 640,360 483x150, Time off | frames' 'layout Design | design false | Buttons 640,360 483x150, Time off'
python -I tests/place-pieces.py "$T/log-own" "$T/log" || { echo "FAILED, run $n: a design kept before the pieces didn't draw as it did"; grep '^   layout.*| frames' "$T/log" | tail -n 1; exit 1; }
[ "$(sed -n '/^do click:582:360/,$p' "$T/log" | grep '^do look' | sed 's/.*| playing \([a-z]*\) .*/\1/' | tr '\n' ' ')" = "false false " ] || { echo "FAILED, run $n: Play wasn't pressed where its group took it"; grep '^do ' "$T/log" | tail -n 4; exit 1; }
NET=$NET0
