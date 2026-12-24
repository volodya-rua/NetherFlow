# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- While the song is paused (paused.rs; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
NET0=$NET
# clock <act> <n>: the animations' clock as the n-th state after the act says it
clock() { sed -nE "/^do $1( |$)/,\$p" "$T/log" | grep '^   paused clock' | sed -n "$2p" | sed -E 's/.*clock ([0-9.]+) .*/\1/'; }
# Settings › Animations when paused, Pause: a song playing, its clock goes; paused, it comes to rest in about a second and
# stands still; played again, it goes on from there (started again: kept)
rm -rf "$T/pp0"
NET="$NET0 --profile $T/pp0"
play="find:crystal,look,look,look,result:0,look,look,look,look"
go "set:Animations when paused=Pause,$play,key:Space,look,look,look,look,look,look,key:Space,look,look,look" 10.5 '| stops true'
python -c "
import sys
a,b,c,d,e=[float(x or 0) for x in sys.argv[1:]]
sys.exit(not (b-a < 1.6 and abs(c-b) < .005 and e-d > .25))" "$(clock key:Space 1)" "$(clock key:Space 5)" "$(clock key:Space 6)" "$(clock key:Space 7)" "$(clock key:Space 9)" ||
    { echo "FAILED, run $n: the animations didn't stop with the song, or didn't go on with it"; grep '^do\|^   paused clock' "$T/log" | tail -n 30; exit 1; }
# Keep moving: paused, they go on
go "set:Animations when paused=Keep moving,$play,key:Space,look,look,look,look,look" 7.5 '| going 1.00 | stops false'
# Settings › Paused screen (the user's word, 16 Dec: "an option for custom thing to show up when the music is paused"): a
# moment into a pause the clock's in the lyrics' place, gone as the song plays; kept after a restart — where nothing was
# paused yet, so it isn't there
go "set:Animations when paused=Keep moving,set:Paused screen=Clock,$play,key:Space,look,look,look,key:Space,look,look" 8.5 '| screen Clock'
[ "$(sed -n '/^do key:Space/,$p' "$T/log" | grep '^   paused clock' | sed 's/.*screen //' | uniq | tr '\n' ' ')" = "- Clock - " ] || { echo "FAILED, run $n: the paused screen should come after the pause and go as the song plays"; grep '^do\|^   paused clock' "$T/log" | tail -n 14; exit 1; }
go "look,look,look" 3 '| screen -'
! grep -q '| screen Clock' "$T/log" || { echo "FAILED, run $n: the paused screen over a song that only waits as the app opens"; exit 1; }
# Your words: asked for in the app's own box; your picture, kept in the profile (its box never opened in a test); one
# that isn't there: nothing shows
go "set:Paused screen=Your words,look,type:back in a minute,key:Enter,look,$play,key:Space,look,look,look" 8.5 'ask true' '| screen Your words'
grep -q '"netherflow.pausewords":"back in a minute"' "$T/pp0/store.json" || { echo "FAILED, run $n: the words weren't kept"; exit 1; }
go "set:Paused screen=Your picture,look,$play,key:Space,look,look" 7 "said Choose a picture: Windows' file box isn't opened in a test" '| stops false | screen -'
! grep -q '| screen Your' "$T/log" || { echo "FAILED, run $n: a paused screen with no picture chosen"; exit 1; }
go "set:On the paused screen=file=tests/pic.webp,look,$play,key:Space,look,look,look" 7.5 '| screen Your picture'
[ "$(ls "$T/pp0/paused" | wc -l)" = 1 ] || { echo "FAILED, run $n: the picture wasn't kept in the profile"; exit 1; }
# the Visualiser stands as it was, three seconds into a pause (it sank to black with the sound), and at another window
# size draws itself again: a good part of the picture lit
for size in look size:1400x860; do
    NET="$NET0 --profile $T/pp0 --shot $T/vis.png --at 12"
    go "set:Paused screen=Off,set:Animations when paused=Pause,set:Show=Visualiser,$play,look,look,look,look,look,look,key:Space,look,look,$size,look" 13 '| stops true'
    python -I -c "
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB').resize((320, 200))
lit = sum(max(p) > 30 for p in im.getdata()) / (320 * 200)
print('lit', round(lit, 3))
sys.exit(lit < .08)" "$T/vis.png" || { echo "FAILED, run $n: the Visualiser paused is black ($size)"; exit 1; }
done
NET=$NET0
