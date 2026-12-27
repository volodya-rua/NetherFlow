# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the song page's lyrics, Customize's choices (lyrics.rs, lyrics/stage.rs, lyrics/anim*, knobs/lyrics.rs; read
# in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# (a profile of its own, so no other part's runs see these choices; each picture's a folder of its own)
NET0=$NET
rm -rf "$T/plk" "$T"/plk-* "$T"/lk-*.png
NET="$NET0 --profile $T/plk"
# Crystal Clear playing, its lyrics on the page (Extreme lyrics off: Classic's own)
SUNG="set:Show=Lyrics,set:Extreme lyrics=Off,find:crystal,look,look,look,result:0,look,look,look,look,look,seek:0.12,look"
TODAY='lyricslook Mood | prev true | next true | accent true | caps look | come own same | lift 1 | glow 1 | edge 0.18 | rise 1'
# an empty profile: the lyrics as they come (Lyrics animation Scroll, the user's word, 23 Dec)
go "$SUNG,look,look" 8 "$TODAY" '| shows lines | size Normal | align Left | look Scroll'
# the size: any from 40 to 200 % in 5 % steps (off a step: not taken), the names from before as their sizes
go "$SUNG,set:Lyrics size=135,look,set:Lyrics size=137,look,set:Lyrics size=Small,look,set:Lyrics size=40,look,set:Lyrics size=200,look,set:Lyrics size=Normal,look,look" 12.5 \
    'knob Lyrics size = 135' '| size 135% | align Left' 'knob Lyrics size = 80' '| size Small | align Left' 'knob Lyrics size = 40' '| size 40% |' 'knob Lyrics size = 200' '| size 200% |' 'knob Lyrics size = 100'
! grep -q 'knob Lyrics size = 137' "$T/log" || { echo "FAILED, run $n: a size off its steps was taken"; exit 1; }
sizes=$(grep -a '^   lyrics ' "$T/log" | grep -o '| size [^|]* | align' | uniq | tr '\n' ' ')
[ "$sizes" = '| size Normal | align | size 135% | align | size Small | align | size 40% | align | size 200% | align | size Normal | align ' ] || { echo "FAILED, run $n: the sizes went $sizes"; exit 1; }
# a size kept by its old name before Customize: Extra small (62 %, off the slider's steps) as it was
rm -rf "$T/plkx"; mkdir -p "$T/plkx"; printf '{"netherflow.lsize":"Extra small"}' > "$T/plkx/store.json"
NET="$NET0 --profile $T/plkx"
go "$SUNG,look,look" 8 '| shows lines | size Extra small | align Left'
NET="$NET0 --profile $T/plk"
# the colours: white; your own (the two picks under it shown only then: what's still to come, the accent)
go "$SUNG,set:Lyrics colours=White,look,set:Lyrics colours=Yours=#ff2a2a,look,set:Lyrics colour to come=Yours=#2aa0ff,look,set:Lyrics accent colour=Yours=#ffd000,look,set:Lyrics colours=Mood,look,look" 12 \
    'knob Lyrics colours = White' 'lyricslook White | prev true' 'knob Lyrics colours = Yours #ff2a2a' 'lyricslook Yours | prev true | next true | accent true | caps look | come own same' \
    'knob Lyrics colour to come = Yours #2aa0ff' 'come own #2aa0ff' 'knob Lyrics accent colour = Yours #ffd000' 'knob Lyrics colours = Mood'
grep -a 'lyricslook' "$T/log" | tail -n 1 | grep -qF "$TODAY" || { echo "FAILED, run $n: your colour for what's to come kept in force with Lyrics colours on Mood"; grep -a lyricslook "$T/log" | tail -n 1; exit 1; }
# each of the rest, then each back: the lyrics as they were
go "$SUNG,set:Lines around the sung one=Next only,look,set:Lines around the sung one=Previous only,look,set:Lines around the sung one=None,look,set:Bigger accent word=Off,look,set:Lyrics capitals=Always,look,set:Lyrics capitals=Never,look,set:Words still to sing=56,look,set:Words still to sing=57,look,set:Sung word lift=Big,look,set:Sung word lift=Off,look,set:Lyrics glow=Soft,look,set:Lyrics glow=Off,look,set:Sweep edge=Sharp,look,set:Sweep edge=Very soft,look,set:Word entrance=Gentle,look,set:Word entrance=Strong,look,look" 21 \
    'prev false | next true | accent true' 'prev true | next false | accent true' 'prev false | next false | accent true' 'prev false | next false | accent false | caps look' \
    'caps always' 'caps never | come own same' 'knob Words still to sing = 56' 'come 56% same | lift 1' 'lift 2 | glow 1' 'lift 0 | glow 1' 'lift 0 | glow 0.5' 'lift 0 | glow 0 | edge 0.18' \
    'glow 0 | edge 0.04' 'glow 0 | edge 0.36 | rise 1' 'edge 0.36 | rise 0.5' 'lyricslook Mood | prev false | next false | accent false | caps never | come 56% same | lift 0 | glow 0 | edge 0.36 | rise 1.6'
! grep -q 'knob Words still to sing = 57' "$T/log" || { echo "FAILED, run $n: a brightness off its steps was taken"; exit 1; }
grep -a '^   lyrics Crystal Clear' "$T/log" | tail -n 1 | grep -q '| shows lines |' || { echo "FAILED, run $n: the lyrics not shown with every choice changed"; exit 1; }
go "$SUNG,set:Lines around the sung one=Both,set:Bigger accent word=On,set:Lyrics capitals=As the look has it,set:Words still to sing=20,set:Sung word lift=Small,set:Lyrics glow=Full,set:Sweep edge=Soft,set:Word entrance=As now,look,look" 12 "$TODAY"
grep -a 'lyricslook' "$T/log" | tail -n 1 | grep -qF "$TODAY" || { echo "FAILED, run $n: every choice back isn't the lyrics as they were"; grep -a lyricslook "$T/log" | tail -n 1; exit 1; }
# DNA's other strand is a line around the sung one: with None, no strand
go "$SUNG,set:Lyrics animation=DNA,set:Lines around the sung one=None,look,look,look,set:Lines around the sung one=Both,set:Lyrics animation=Classic,look" 11 'the other strand 0 letters'
# each look with every choice changed, a song on: drawn, nothing falling over (the 27 looks' names: Settings' row)
CHANGED="set:Lyrics colours=Yours=#ff2a2a,set:Lyrics colour to come=Yours=#2aa0ff,set:Lyrics accent colour=Yours=#ffd000,set:Lines around the sung one=None,set:Bigger accent word=Off,set:Lyrics capitals=Never,set:Words still to sing=70,set:Sung word lift=Big,set:Lyrics glow=Soft,set:Sweep edge=Very soft,set:Word entrance=Strong"
LOOKS="Classic NFF Scroll Echo Smear Glitch Stretch Lens Pop Drift Wall Wave Shatter Tunnel Cube Spiral Fireworks Swarm Black_Hole Cylinder Globe Helix DNA Tornado Ribbon Orbit Atom"
acts="$SUNG,$CHANGED,look"
for l in $LOOKS; do acts="$acts,set:Lyrics animation=${l//_/ },look,look"; done
go "$acts,set:Lyrics animation=Classic,look,look" 47 'lyricslook Yours | prev false | next false | accent false | caps never | come 70% #2aa0ff | lift 2 | glow 0.5 | edge 0.36 | rise 1.6'
for l in $LOOKS; do
    grep -aq "^   lyrics Crystal Clear .*| shows lines | .*| look ${l//_/ } (" "$T/log" || { echo "FAILED, run $n: ${l//_/ } not drawn with every choice changed"; grep -a '^   lyrics Crystal' "$T/log" | tail -n 3 | cut -c1-300; exit 1; }
done
NET=$NET0

# pictures: Classic, Scroll and a shape look as they always were, then in your colours (the words sung red, the accent
# yellow, those still to sing blue and brighter) — your colours where its words are, the mood's where they were
YOURS="set:Lyrics colours=Yours=#ff2a2a,set:Lyrics colour to come=Yours=#2aa0ff,set:Lyrics accent colour=Yours=#ffd000,set:Words still to sing=70"
lk_shot() { # lk_shot <name> <acts>: a picture at 14 s (a profile of its own)
    rm -rf "$T/plk-$1"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/plk-$1" --log "$T/log" $NET --do "$2" --shot "$T/lk-$1.png" --at 14 --quit 15
    [ -s "$T/lk-$1.png" ] || { echo "FAILED: no picture ($1)"; exit 1; }
}
for l in Classic Scroll Spiral; do
    # (held at 19 s, the line half sung, however slow the computer)
    lk_shot "$l-today" "$SUNG,set:Lyrics animation=$l,look,seek:0.19,pause,look"
    lk_shot "$l-yours" "$SUNG,set:Lyrics animation=$l,$YOURS,look,seek:0.19,pause,look"
done
python -I - "$T" <<'PY' || { echo "FAILED: the lyrics' pictures"; exit 1; }
import sys
from PIL import Image
d = sys.argv[1]
def count(name, want):
    im = Image.open(f"{d}/lk-{name}.png").convert("RGB")
    w, h = im.size
    px = im.load()
    return sum(1 for y in range(0, h, 2) for x in range(0, w, 2) if want(*px[x, y]))
red = lambda r, g, b: r > 170 and g < 80 and b < 80
yellow = lambda r, g, b: r > 200 and g > 160 and b < 90
blue = lambda r, g, b: b > 120 and r < 0.45 * b and g > 0.45 * b
for look in ("Classic", "Scroll", "Spiral"):
    a, b = (count(f"{look}-today", red) + count(f"{look}-today", yellow), count(f"{look}-yours", red) + count(f"{look}-yours", yellow))
    c, e = (count(f"{look}-today", blue), count(f"{look}-yours", blue))
    print(f"{look}: your sung and accent colours {a} -> {b}, to come {c} -> {e}")
    assert b > a + 150, f"{look}: the sung words not in your colours ({a} -> {b})"
    assert e > c + 150, f"{look}: the words still to sing not in your colour ({c} -> {e})"
PY
echo "ok: the lyrics' pictures"

# the phone (Rust draws its lyrics too): Customize › Lyrics has these rows, the size a slider, the two picks under
# Lyrics colours shown only while it's Yours
lk_phone() {
    n=$((n + 1))
    rm -f "$T/log"
    NETHERFLOW_KOTLIN=1 NETHERFLOW_PHONE=2.625 timeout 180 "$EXE" --offscreen --mute --demo --size 412x915 --profile "$T/plkp" --log "$T/log" $NET --do "$1" --quit "$2" || { echo "FAILED, run $n: the app stopped answering or fell over ($1)"; exit 1; }
    echo "ok $n: $1"
}
rm -rf "$T/plkp"
lk_phone "set:Customize=Open,look,page:Lyrics,look,look" 5
sheet=$(grep -a '^phone sheet .*"key":"customize"' "$T/log" | tail -n 1)
for row in 'Lyrics size' 'Lyrics colours' 'Lines around the sung one' 'Bigger accent word' 'Lyrics capitals' 'Words still to sing' 'Sung word lift' 'Lyrics glow' 'Sweep edge' 'Word entrance'; do
    echo "$sheet" | grep -qF "\"do\":\"set:$row\"" || { echo "FAILED, run $n: the phone's Customize has no $row"; echo "$sheet" | cut -c1-800; exit 1; }
done
echo "$sheet" | grep -qF '"do":"set:Lyrics colour to come"' && { echo "FAILED, run $n: the phone shows the picks under Lyrics colours with Mood on"; exit 1; }
lk_phone "set:Customize=Open,look,page:Lyrics,set:Lyrics colours=Yours=#ff2a2a,look,look" 5
grep -a '^phone sheet .*"key":"customize"' "$T/log" | tail -n 1 | grep -qF '"do":"set:Lyrics colour to come"' || { echo "FAILED, run $n: the phone's picks under Lyrics colours not shown with Yours on"; exit 1; }
echo "ok: the phone's Customize › Lyrics"

# the lock screen's and the widget's line of the lyrics (Lyrics on the lock screen, On as it comes): out of sight — the
# phone's screen off, which cover:on stands in for — it goes on with the song, and nothing else is said there
lk_phone "find:crystal,look,look,look,result:0,look,look,look,look,look,seek:0.17,look,cover:on,rest:9,cover:off,look" 17
sed -n '/^do cover:on/,/^do cover:off/p' "$T/log" | grep -a '^phone ' > "$T/away"
lines=$(grep -a '^phone lyric ' "$T/away" | sort -u | grep -avcF '["",')
[ "$lines" -ge 2 ] || { echo "FAILED, run $n: the lock screen's line stood still with the screen off ($lines lines sung)"; cat "$T/away"; exit 1; }
grep -avq '^phone lyric ' "$T/away" && { echo "FAILED, run $n: more than the line said with the screen off"; cut -c1-200 "$T/away"; exit 1; }
echo "ok: the lock screen's lyrics with the screen off ($lines lines)"
