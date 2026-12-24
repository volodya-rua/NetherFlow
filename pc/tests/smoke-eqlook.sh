# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the Sound panel's look and your presets (eq.rs; its choices on Customize's Sound page: knobs/sound.rs) ----------
# Read in by smoke.sh: its go, $EXE, $T, $NET, n and the stand-in for the internet. In profiles of its own, started empty:
# today's look. The equalizer's second line: "eq mine <yours> | naming | renaming | menu <a preset's menu open> | look
# <the curve as it's drawn> | shown <the app's presets shown> | pages <their order> | graph <where it was drawn>".
NET0=$NET
rm -rf "$T/el" "$T/el2" "$T/elp"
NET="$NET0 --profile $T/el"
el_fail() { echo "FAILED, run $n: $1"; grep -aE '^(do |   eq on|   eq mine|   swipe eq|   find eq|   presets (dlg|code)|said |panel )' "$T/log" | tail -n 30 | cut -c1-400; exit 1; }
el_after() { sed -n "/^do $1/,\$p" "$T/log"; } # (the log from that step on)

# nothing picked: today's look — the mood's highlight with its glow, smooth, its shade at 35 %, points of 8, each value
# over its point, the graph as tall as before; the app's 13 presets and Add; its pages in their order, the first in sight
go "eq,look,look" 4 '| renaming None | menu None | look glow true | straight false | shade 0.35 | point 8 | values 2 | tall 1 | colour #' \
    '| shown 13 | pages Presets and bands | Headphones | Sound' 'find eq "" | found 14' 'swipe eq | page 1/6 Presets and bands |'

# each look picked (Customize › Sound): plain, straight, no shade, small points, no values, half as tall again, your own
# colour; then 60 %, big points, values only on the pointed one, the secondary colour; Reset sound: all as they came
go "set:Curve look=Plain line,set:Curve shape=Straight,set:Shade under the curve=Off,set:Curve points=Small,set:Values over points=Hidden,set:Graph height=Tall,set:Curve colour=Yours=#3366ff,eq,look,look" 6 \
    '| look glow false | straight true | shade 0 | point 5 | values 0 | tall 1.5 | colour #3366ff |'
go "set:Shade under the curve=60 %,set:Curve points=Big,set:Values over points=When pointed,set:Curve colour=Secondary,eq,look,look" 5 \
    '| look glow false | straight true | shade 0.6 | point 11 | values 1 | tall 1.5 | colour #'
el_after look | grep -a '^   eq mine' | tail -n 1 | grep -qF 'colour #3366ff' && el_fail "Secondary left your own colour on"
go "set:Reset sound=Reset,eq,look,look" 4 'said Sound back to how it came.' '| look glow true | straight false | shade 0.35 | point 8 | values 2 | tall 1 |'

# the app's presets shown: two ticked, the rest gone from the panel; one hidden from its own menu (a right-click on it:
# Hide), said where it comes back; ticked again (Customize's chips)
go "set:Built-in presets=Flat | Rock,eq,look,look" 4 '| shown 2 |' 'find eq "" | found 3'
go "eq,look,rclick:736:219,look,look,click:800:335,look,look" 5 'menu Some("Flat")' 'said “Flat” hidden. Customize › Sound brings it back' '| menu None | look ' '| shown 1 |'
go "tick:Built-in presets=Flat,tick:Built-in presets=Pop,eq,look" 3.5 '| shown 3 |'
go "set:Built-in presets=Flat | Bass boost | Vocal | Pop | Rock | Hip-hop | Electronic | Acoustic | Jazz | Classical | Treble boost | Loudness | Night,eq,look" 3 '| shown 13 |' 'find eq "" | found 14'

# your own presets: two kept; one renamed (its menu's Rename…: Add's box with its name, its button Rename; a name taken
# gets a number), renamed again; the other moved a place earlier (the first goes no earlier); the one in force renamed:
# in force under its new name, kept so (started again); Esc shuts a menu, the panel stays
go "eq,eqset:By style=Off,preset:Flat,band:0:6,eqadd,eqname:Late night,eqkeep,band:1:3,eqadd,eqname:Bright,eqkeep,look,eqmenu:Late night,look,look,eqrename:Late night,look,look,eqname:Bright,eqkeep,look" 10.5 \
    'eq mine Late night [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] / Bright [6, 3, 0, 0, 0, 0, 0, 0, 0, 0] | naming None | renaming None | menu Some("Late night")' \
    'naming Some("Late night") | renaming Some("Late night") | menu None' 'said “Late night” is now “Bright 2”' \
    'eq mine Bright 2 [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] / Bright [6, 3, 0, 0, 0, 0, 0, 0, 0, 0] | naming None | renaming None'
go "eq,eqrename:Bright 2,eqname:Night drive,eqkeep,look,equp:Bright,look,equp:Bright,look,eqrename:Bright,eqname:Sunny,eqkeep,look" 7.5 \
    'eq mine Night drive [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] / Bright [6, 3, 0, 0, 0, 0, 0, 0, 0, 0] |' \
    'eq mine Bright [6, 3, 0, 0, 0, 0, 0, 0, 0, 0] / Night drive [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] |' \
    'eq on true | preset Sunny | g [6, 3, 0, 0, 0, 0, 0, 0, 0, 0]' 'eq mine Sunny [6, 3, 0, 0, 0, 0, 0, 0, 0, 0] / Night drive [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] |'
go "look,eq,eqmenu:Sunny,look,look,key:Escape,look,look" 5 'eq on true | preset Sunny | g [6, 3, 0, 0, 0, 0, 0, 0, 0, 0] | by style Off' 'menu Some("Sunny")'
el_after key:Escape | grep -a '^   eq mine' | tail -n 1 | grep -qF '| menu None |' || el_fail "Esc left the menu open"
el_after key:Escape | grep -aq 'panel Some(Eq)' || el_fail "Esc closed the Sound panel with a menu open in it"

# one of yours shared as a code (its menu's Share as a code: Share's box with the code over the panel, which stays);
# added in another profile (a friend's) and used: its bands in force, and one of that friend's own presets from then
# on under its name — added again, still one
go "eq,eqmenu:Sunny,look,eqshare:Sunny,look,look" 4.5 'presets dlg Share' 'presets code NF1-' 'panel Some(Eq)'
code=$(grep -a '^   presets code ' "$T/log" | tail -n 1 | sed 's/^   presets code //')
[ -n "$code" ] || el_fail "no code for Sunny"
NET="$NET0 --profile $T/el2"
go "eqset:By style=Off,presetadd,addcode:$code,look,look,addnow,look,eq,look,look" 6 \
    'read Sunny: ' 'eq on true | preset Sunny | g [6, 3, 0, 0, 0, 0, 0, 0, 0, 0]' 'eq mine Sunny [6, 3, 0, 0, 0, 0, 0, 0, 0, 0] |'
go "presetadd,addcode:$code,look,addnow,look,eq,look" 5 'eq mine Sunny [6, 3, 0, 0, 0, 0, 0, 0, 0, 0] |'
grep -aq 'eq mine Sunny .* / Sunny' "$T/log" && el_fail "the same code added twice made two"
NET="$NET0 --profile $T/el"

# its pages in your order (Customize's Sound page order; a press moves one a place earlier): Sound first — the first in
# sight —; page:Headphones finds it at the end; Headphones pressed: a place earlier
go "set:Sound page order=Sound | Presets and bands | Headphones,eq,look,look,look" 4 '| pages Sound | Presets and bands | Headphones' 'swipe eq | page 1/6 Sound 1 |'
go "eq,page:Headphones,look,look,look,look,look,look" 5 'swipe eq | page 6/6 Headphones |'
go "tick:Sound page order=Headphones,eq,look,look" 3.5 '| pages Sound | Headphones | Presets and bands'
# opened again after Headphones: on it, as it came; or on the first page in your order (Sound opens on: The first)
go "set:Sound page order=Presets and bands | Headphones | Sound,eq,page:Headphones,look,look,look,look,look,key:Escape,look,rest:1,eq,look,look,look,look,look" 10 'swipe eq | page 2/6 Headphones |'
el_after rest | grep -a '^   swipe eq' | tail -n 1 | grep -qF 'page 2/6 Headphones' || el_fail "opened again, not on the page it was left on: $(el_after rest | grep -a '^   swipe eq' | tail -n 1)"
go "set:Sound opens on=The first,eq,page:Headphones,look,look,look,look,look,key:Escape,look,rest:1,eq,look,look,look,look,look,look,look" 10.5 'swipe eq | page 2/6 Headphones |'
el_after rest | grep -a '^   swipe eq' | tail -n 1 | grep -qF 'page 1/6 Presets and bands' || el_fail "opened again, not on the first page: $(el_after rest | grep -a '^   swipe eq' | tail -n 1)"
go "set:Reset sound=Reset,eq,look" 3 '| pages Presets and bands | Headphones | Sound'

# each choice draws the panel otherwise: the graph's place in its picture against today's (the song paused and the
# backdrop's clock held — the same panel the same picture, told apart by that first: pixels off by more than a tint)
el_shot() {
    rm -rf "$T/els" "$T/el-$1.png"
    timeout 120 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/els" --log "$T/els.log" $NET0 --fxt 3 --do "pause,preset:Rock,$2,eq,look,look,look" --at 4.5 --shot "$T/el-$1.png" --quit 5.3 > /dev/null 2>&1
    [ -s "$T/el-$1.png" ] || el_fail "no picture after $2"
}
el_off() { python -I - "$T/el-$1.png" "$T/el-$2.png" $box <<'PY'
import sys
from PIL import Image, ImageChops
box = tuple(int(v) for v in sys.argv[3:7])
a, b = (Image.open(f).convert("RGB").crop(box) for f in sys.argv[1:3])
print(sum(1 for p in ImageChops.difference(a, b).get_flattened_data() if max(p) > 24))
PY
}
el_shot today look
box=$(grep -a '^   eq mine' "$T/els.log" | tail -n 1 | sed -n 's/.* | graph \([0-9]* [0-9]* [0-9]* [0-9]*\)$/\1/p')
[ -n "$box" ] || el_fail "the graph's place isn't in the log"
el_shot again look
[ "$(el_off today again)" -lt 20 ] || el_fail "the same Sound panel made two pictures ($(el_off today again) pixels apart in the graph): they can't tell the choices apart"
for k in "Curve look=Plain line" "Curve shape=Straight" "Shade under the curve=Off" "Shade under the curve=60 %" "Curve colour=Ink" "Curve colour=Yours=#3366ff" \
    "Curve points=Small" "Curve points=Big" "Values over points=Hidden" "Graph height=Tall" "Built-in presets=Flat | Rock" "Sound page order=Headphones | Presets and bands | Sound"; do
    el_shot one "set:$k"
    off=$(el_off today one)
    [ "$off" -gt 60 ] || el_fail "the Sound panel's graph drawn the same with $k ($off pixels apart)"
    echo "ok: $k draws it otherwise ($off pixels)"
done
el_shot theme "set:Theme=Stickman"
el_shot own "set:Theme=Stickman,set:Sound under a theme=The theme's"
read -r bl bt _ _ <<< "$box"
box="$((bl - 30)) 0 1280 $bt" # (the panel's top over the graph, its edge and what holds it: the graph's paper is alike)
off=$(el_off theme own)
[ "$off" -gt 60 ] || el_fail "Sound under a theme: the theme's panel not drawn ($off pixels apart)"
echo "ok: each choice draws the Sound panel otherwise"
# Tall in a small window (960 by 600): as tall as the page's room lets it, never shorter than Normal, the note under it
# inside the panel (its foot at most 64 + 600 - 80), never cut off (the checker's, 23 Dec); the panels end over the bar's
# time and volume (23 Dec), so there it has no room past Normal's: taller where the room lets it (1280 by 800)
el_graph() {
    rm -rf "$T/els"
    timeout 120 "$EXE" --offscreen --mute --demo --size ${2:-960x600} --profile "$T/els" --log "$T/els.log" $NET0 --do "pause,${1}eq,look,look" --quit 3.5 > /dev/null 2>&1
    grep -a '^   eq mine' "$T/els.log" | tail -n 1 | sed -n 's/.* | graph [0-9]* \([0-9]*\) [0-9]* \([0-9]*\)$/\1 \2/p'
}
read -r t0 t1 <<< "$(el_graph 'set:Graph height=Tall,')"
read -r n0 n1 <<< "$(el_graph '')"
[ -n "$t1" ] && [ -n "$n1" ] && [ $((t1 - t0)) -ge $((n1 - n0)) ] && [ $((t1 + 28)) -le 584 ] || el_fail "Tall at 960 by 600: its graph $t0 to $t1 (Normal's $n0 to $n1), its note past the panel's foot"
read -r t0 t1 <<< "$(el_graph 'set:Graph height=Tall,' 1280x800)"
read -r n0 n1 <<< "$(el_graph '' 1280x800)"
[ -n "$t1" ] && [ -n "$n1" ] && [ $((t1 - t0)) -gt $((n1 - n0)) ] || el_fail "Tall at 1280 by 800: its graph $t0 to $t1, no taller than Normal's $n0 to $n1"
echo "ok: Tall in a small window, its note in the panel; taller where there's room"
NET=$NET0

# the phone (Kotlin draws the sheet from Rust's blocks): the app's presets as Customize shows them, each held: its own
# menu under them (yours: Rename, Move later, Share as a code, Remove, Close; the app's: Hide); Rename's box; the look
# Kotlin draws the curve with — its colour, shade and points ("c")
el_phone() {
    local acts="$1" secs="$2"
    shift 2
    n=$((n + 1))
    rm -f "$T/log"
    NETHERFLOW_KOTLIN=1 NETHERFLOW_PHONE=2.625 timeout 180 "$EXE" --offscreen --mute --demo --size 412x915 --profile "$T/elp" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -aE "^(do |phone sheet)" "$T/log" | tail -n 12 | cut -c1-600; exit 1; }
    done
    echo "ok $n: $acts"
}
el_phone "eq,look,look" 4 '"key":"eq"' '"on":false,"t":"Pop"}' '"sound.colour":"Mood highlight"' '"sound.points":"Normal"' '"sound.shade":"35 %"'
el_phone "set:Built-in presets=Flat | Rock,set:Curve colour=Ink,set:Shade under the curve=60 %,set:Curve points=Big,eq,eqset:By style=Off,preset:Flat,band:0:6,eqadd,eqname:Mine,eqkeep,band:1:3,eqadd,eqname:Two,eqkeep,look,eqmenu:Mine,look,look" 9 \
    '{"k":"text","style":"kick","t":"Mine"}' '"go":true,"t":"Rename"}' '"go":true,"t":"Move later"}' '"go":true,"t":"Share as a code"}' '"bad":true,"do":' '"go":true,"t":"Remove"}' '"go":true,"t":"Close"}' \
    '"sound.colour":"Ink"' '"sound.points":"Big"' '"sound.shade":"60 %"' 'Hold a preset for more.'
grep -a '^phone sheet .*"key":"eq"' "$T/log" | tail -n 1 | grep -qF '"t":"Pop"}' && { echo "FAILED, run $n: the phone's sheet has a preset unticked"; exit 1; }
grep -a '^phone sheet .*"key":"eq"' "$T/log" | tail -n 1 | grep -qF '"t":"Move earlier"}' && { echo "FAILED, run $n: the first of yours can go earlier on the phone"; exit 1; }
el_phone "eq,eqmenu:Flat,look,look,eqrename:Mine,look,look" 5 '{"k":"text","style":"kick","t":"Flat"}' '"go":true,"t":"Hide"}' '"icon":"CHECK","main":true,"t":"Rename"}' '"hint":"Name it"'
el_phone "eq,eqshare:Two,look,look" 4 '"key":"presets-share","t":"Share “Two”"' '"k":"code","t":"NF1-'
echo "ok: the phone's Sound sheet"
