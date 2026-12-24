# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Extreme lyrics (extreme.rs, extreme/; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# (in a profile of their own: the one before is put back after, for the runs after these)
mv "$T/p" "$T/p-before-extreme"
# (a look kept that's been taken out since — Frost — is Mixed, as the page's own: the first run's "look Mixed")
mkdir -p "$T/p" && printf '%s' '{"netherflow.kinlook":"frost"}' > "$T/p/store.json"
# (after a seek the stream can take over a second to come again on a busy computer: what comes after one waits for the
# app's own line — the lyrics back, a shot laid out in its look —, 8 s at most: the steps' wait:<words>)
# the quality at Extreme, Extreme lyrics on, the stand-in's song played from its first line: its timed words cut into
# shots, each laid out in a look (Mixed); its cover comes in for the looks that show it through their letters
go "set:Background quality=Extreme,set:Extreme lyrics=Music video,find:crystal,look,look,look,result:0,look,look,seek:0.085,wait:extreme laid out 0:0,look,look" 7 \
    'extreme showing | look Mixed | emoji On | shot 0:' 'extreme laid out 0:0 ' 'Verse 1: from the' 'extreme cover in: 1001'
# (started again: kept) a chorus's shots are picked from the loud looks; the sung "sing" brings its emoji (🎶)
go "find:crystal,look,look,look,result:0,look,look,seek:0.205,wait:extreme laid out 4:,look,look,look,look,look,look,look,look,look" 10\
    'extreme laid out 4:' 'Chorus: from the loud looks' 'extreme emoji in: 1f3b6'
# a word's own emoji coming in as it's sung ("Morning": 🌅), in a look that shows them (the themes' own looks: below;
# the music video: smoke-mv.sh)
go "set:Extreme look=Slam,find:crystal,look,look,look,result:0,look,look,seek:0.075,wait:extreme laid out 0:0 Slam (slam),look,look,look,set:Music video=On,look" 6.9 \
    'extreme laid out 0:0 Slam (slam) | Verse 1: picked' 'extreme emoji in: 1f305'
# Emoji off: none comes in, and it's kept
go "set:Emoji=Off,find:crystal,look,look,look,result:0,look,look,seek:0.075,wait:extreme laid out 0:0 Slam (slam),look,look,look" 5.9 'extreme showing | look Slam | emoji Off' 'extreme laid out 0:0 Slam (slam)'
! grep -q "extreme emoji in" "$T/log" || { echo "FAILED, run $n: an emoji came in with Emoji off"; exit 1; }
go "look" 2 'look Slam | emoji Off'
# every look built, forced in turn (Settings' Extreme look), each laid out with the song's words (back to the first line
# every four: the song's break has none) and drawn — the next picked once it's laid out — in four runs, as one would
# run past a minute
looks_run() {
    local acts="set:Emoji=On,set:Background quality=Extreme,set:Extreme lyrics=Music video,find:crystal,look,look,look,result:0,look,look,seek:0.085,look"
    local wants=() k=0 l
    for l in "$@"; do
        k=$((k + 1))
        [ $((k % 4)) = 0 ] && acts="$acts,seek:0.085"
        acts="$acts,set:Extreme look=${l%%=*},wait:${l%%=*} (${l#*=}) |,look"
        wants+=("${l%%=*} (${l#*=}) | ")
    done
    go "$acts" "$(echo "$acts" | tr ',' '\n' | wc -l | awk '{ print 2.5 + $1 * 0.4 }')" "${wants[@]}"
}
looks_run "Slam=slam" "Echo=echo" "Sketch=sketch" "Marker=marker" "Floor=floor" "VHS=track" "Typewriter=typewriter" "Drop=drop" "Decode=decode" "Depth=depth" \
    "3D=extrude" "Split=split" "Chrome=chrome" "Neon=neon" "Editorial=stack" "Highlighter=highlighter" "Ripple=ripple" "Strobe=strobe" "Cube=cube"
looks_run "Split-flap=flap" "Flip=flip" "Tunnel=tunnel" "Handwriting=script" "Sticker=sticker" "Arcade=arcade" "Graffiti=graffiti" "Collage=collage" "Ring=ring" \
    "Slice=slice" "Focus=focus" "Karaoke=karaoke" "Spotlight=spotlight" "Mirror=mirror" "Jelly=jelly" "Captions=captions" "Music app=glass" "Cover cut-out=coverfill"
looks_run "Outline=outline" "Dreamy=dreamy" "Velocity=velocity" "Shatter=shatter" "Particles=dust" "Font mix=fontmix" "Cinematic=cinema" "Slot machine=slot" \
    "Texts=texts" "Label maker=label" "Holographic=holo" "Liquid=liquid" "Swirl=swirl" "Story text=story" "Acid green=acid" "Speed=speed" "Prism=prism"
looks_run "Doodle=doodle" "Comic=comic" "Blocks=blocks" "Tactical=tactical" "Kill feed=killfeed"
# Cover cut-out, Shatter and Liquid keep their own face, the Poster's, under another lyric font (the user's word); the
# lyric font put back after
go "set:Lyrics font=Vogue,set:Background quality=Extreme,set:Extreme lyrics=Music video,set:Extreme look=Cover cut-out,find:crystal,look,look,look,result:0,look,look,seek:0.085,wait:Cover cut-out (coverfill) |,set:Extreme look=Shatter,wait:Shatter (shatter) |,set:Extreme look=Liquid,wait:Liquid (liquid) |,look,set:Lyrics font=Poster" 10.5 \
    'Cover cut-out (coverfill) | Verse 1: picked' 'Shatter (shatter) |' 'Liquid (liquid) |'
for k in coverfill shatter liquid; do
    grep "extreme laid out .* ($k) |" "$T/log" | grep -q "| face Anton$" || { echo "FAILED, run $n: $k not in its own face"; grep "($k) |" "$T/log"; exit 1; }
done
# Mixed under a theme that brings a look of its own: every shot picked from that theme's looks alone (the page's list),
# its own among them — a verse's few looks are taken in turn, none of the last six again while another is left
mixed_run() {
    local theme="$1" own="$2"
    shift 2
    go "set:Background quality=Extreme,set:Theme=$theme,set:Extreme lyrics=Music video,set:Extreme look=Mixed,find:crystal,look,look,look,result:0,look,look,seek:0.085,wait:extreme laid out 0:0,look" 16 \
        "theme $theme | scene $theme" "$own | Verse 1: from the"
    local out
    out=$(grep -o 'extreme laid out [0-9:]* [^|]* ([a-z]*)' "$T/log" | sed 's/.*(\(.*\))$/\1/' | sort -u | grep -vxF "$(printf '%s\n' "$@")")
    [ -z "$out" ] || { echo "FAILED, run $n: under $theme, Mixed picked $out"; exit 1; }
}
mixed_run Stickman "Doodle (doodle)" doodle sketch marker script highlighter typewriter outline
mixed_run Spider "Comic (comic)" comic graffiti collage sticker slam split slice echo
mixed_run Blocks "Blocks (blocks)" blocks arcade extrude flap cube drop
mixed_run Tactical "Tactical (tactical)" tactical stack split slice decode slam focus
mixed_run Ops "Kill feed (killfeed)" killfeed decode typewriter track stack slam
mixed_run Redline "Speed (speed)" speed velocity slam split track extrude slice
# Customize's choices for them (knobs/extreme.rs, the mood menu's own), each set alone in a profile of its own: the
# first shot laid out — its sizes, face, room, colours, ground — or the frames' darkness, glow, kick and flashes, as
# logged, not today's
xfail() { echo "FAILED, run $n: $1"; grep -aE '^(do |knob |extreme (laid out|shot) |   extreme )' "$T/log" | tail -n 30; exit 1; }
xk() { # <look> <choices: set: acts, or none> <seconds>: the song from its first line; the first shot's lines kept
    rm -rf "$T/p" && mkdir -p "$T/p" && printf '%s' '{}' > "$T/p/store.json"
    go "set:Background quality=Extreme,set:Extreme lyrics=Music video,set:Extreme look=$1${2:+,$2},find:crystal,look,look,look,result:0,look,look,seek:0.085,wait:extreme laid out 0:0,look,look,look" "$3" \
        'extreme laid out 0:0 ' 'extreme shot 0:0 '
    laid=$(grep -am1 '^extreme laid out 0:0 ' "$T/log" | sed 's/ | [0-9.]* ms | / | /')
    shot=$(grep -am1 '^extreme shot 0:0 ' "$T/log")
    fx=$(grep -a '^   extreme showing' "$T/log" | tail -n 1 | grep -o '| dark .*')
    looks=$(grep -ao '^extreme laid out [0-9:]* [^|]* ([a-z]*)' "$T/log" | sed 's/.*(\(.*\))$/\1/' | sort -u)
}
fsum() { echo "$1" | grep -o '| fs [0-9,]*' | cut -c6- | tr ',' '\n' | awk '{ s += $1 } END { print s + 0 }'; }
col1() { echo "$1" | grep -o 'colours #[0-9a-f]*' | cut -c10-; }
lum() { echo $(( (2126 * 0x${1:0:2} + 7152 * 0x${1:2:2} + 722 * 0x${1:4:2}) / 10000 )); }
xk Slam "" 7
laid0=$laid shot0=$shot fx0=$fx
case "$fx0" in "| dark 0.30 | glow "*" | kick x1.00 | flash "*) ;; *) xfail "today's darkening, kick: $fx0" ;; esac
# the words' size: smaller, bigger (their sizes together)
xk Slam "set:Extreme word size=Smaller" 7
[ "$(fsum "$laid")" -lt "$(fsum "$laid0")" ] || xfail "Smaller words: $laid (today's: $laid0)"
xk Slam "set:Extreme word size=Biggest" 7
[ "$(fsum "$laid")" -gt "$(fsum "$laid0")" ] || xfail "Biggest words: $laid (today's: $laid0)"
# words a shot: 1 or 2, up to 5
xk Slam "set:Extreme words a shot=1 or 2" 7
w=$(echo "$shot" | grep -o '| words [0-9]*' | grep -o '[0-9]*$')
[ "$w" -le 2 ] && [ "$shot" != "$shot0" ] || xfail "1 or 2 words a shot: $shot (today's: $shot0)"
xk Slam "set:Extreme words a shot=Up to 5" 7
w=$(echo "$shot" | grep -o '| words [0-9]*' | grep -o '[0-9]*$')
[ "$w" -gt "$(echo "$shot0" | grep -o '| words [0-9]*' | grep -o '[0-9]*$')" ] || xfail "up to 5 words a shot: $shot (today's: $shot0)"
# the margin, all the way
xk Slam "set:Extreme margin=15" 7
[ "$laid$shot" != "$laid0$shot0" ] || xfail "a 15 % margin laid out as today's: $shot"
# a look with a face of its own (Marker) in the lyrics' font: today's Slam's
xk Marker "set:Extreme font=Your lyrics font" 7
[ "${laid##*| face }" = "${laid0##*| face }" ] || xfail "Marker not in the lyrics' font: $laid"
# Mixed: a chorus from the calm looks alone
rm -rf "$T/p" && mkdir -p "$T/p" && printf '%s' '{}' > "$T/p/store.json"
go "set:Background quality=Extreme,set:Extreme lyrics=Music video,set:Extreme Mixed mood=Calm only,find:crystal,look,look,look,result:0,look,look,seek:0.205,wait:extreme laid out 4:,look,look,look,look,look,look" 9 \
    'Chorus: from the calm looks'
! grep -aq 'from the loud looks' "$T/log" || xfail "Calm only, a shot from the loud looks"
# … from the two looks ticked
xk Mixed "set:Extreme Mixed looks=Slam | Echo" 12
[ -n "$looks" ] && [ -z "$(echo "$looks" | grep -vx 'slam\|echo')" ] || xfail "Mixed picked $(echo $looks) of Slam and Echo"
# … under a theme, with every look
xk Mixed "set:Theme=Spider,set:Extreme in themes=All looks" 12
[ -n "$(echo "$looks" | grep -vxF "$(printf '%s\n' comic graffiti collage sticker slam split slice echo)")" ] || xfail "under Spider with all looks, Mixed picked $(echo $looks)"
# … one look a line
xk Mixed "set:Extreme look changes=Every line" 12
grep -aq '^extreme laid out [0-9]*:1 ' "$T/log" || xfail "no line in two shots"
two=$(grep -ao '^extreme laid out [0-9]*:[0-9]* [^|]* ([a-z]*)' "$T/log" | sed 's/^extreme laid out \([0-9]*\):.*(\(.*\))$/\1 \2/' | sort -u | cut -d' ' -f1 | uniq -d)
[ -z "$two" ] || xfail "Every line: line $two in two looks"
# the colours: white, yours; on paper they go dark
xk Slam "set:Extreme colours=White" 7
[ "$(col1 "$shot")" = ede6d9 ] || xfail "white words: $shot"
xk Slam "set:Extreme colours=Yours=#ff0000" 7
[ "$(col1 "$shot")" = ff0000 ] || xfail "your colour: $shot"
xk Typewriter "set:Extreme colours=White" 7
case "$laid" in *"| ground white |"* | *"| ground paper |"*) ;; *) xfail "Typewriter not on paper: $laid" ;; esac
[ "$(lum "$(col1 "$shot")")" -lt 40 ] || xfail "white words on paper not dark: $shot"
# the app's background behind a paper look
xk Typewriter "set:Extreme grounds=The app's background" 7
case "$laid" in *"| ground night |"*) ;; *) xfail "Typewriter not on the app's background: $laid" ;; esac
[ "$(lum "$(col1 "$shot")")" -gt 150 ] || xfail "dark words on the app's background: $shot"
# darker behind the words, no glow, a strong kick
xk Slam "set:Extreme darkening=80,set:Extreme glow=Off,set:Extreme kick and zoom=Strong" 7
case "$fx" in "| dark 0.80 | glow 0.00 | kick x1.50 | flash "*) ;; *) xfail "darkening 80, glow off, a strong kick: $fx" ;; esac
# flashes: Strobe's, then none
xk Strobe "" 7
case "$fx" in *"| flash 0.00") xfail "Strobe with no flash: $fx" ;; esac
xk Strobe "set:Extreme flashes=Off" 7
case "$fx" in *"| flash 0.00") ;; *) xfail "a flash with flashes off: $fx" ;; esac
# in the mood menu while they're on, after Background beat: Mixed's own with Mixed alone, In themes with a theme on (a
# row not there: the pages stay where they are)
xpg() { awk -v w="do page:$1" '$0 == w { on = 1; next } /^do page:/ { on = 0 } on && /swipe moods \| page/ { split($0, a, "page "); split(a[2], b, "/"); p = b[1] } END { print p + 0 }' "$T/log"; }
rm -rf "$T/p" && mkdir -p "$T/p" && printf '%s' '{}' > "$T/p/store.json"
go "moods,look,page:Extreme darkening,look,look" 5 'swipe moods | page'
[ "$(xpg 'Extreme darkening')" = 1 ] || xfail "Extreme darkening in the mood menu with Extreme lyrics off"
go "set:Background quality=Extreme,set:Extreme lyrics=Music video,moods,look,page:Extreme in themes,look,look,page:Background beat,look,look,page:Extreme Mixed mood,look,look,page:Extreme flashes,look,look" 10 'swipe moods | page'
th=$(xpg 'Extreme in themes') bb=$(xpg 'Background beat') mm=$(xpg 'Extreme Mixed mood') fl=$(xpg 'Extreme flashes')
[ "$th" = 1 ] && [ "$bb" -gt 1 ] && [ "$mm" -gt "$bb" ] && [ "$fl" -gt "$mm" ] || xfail "the choices not after Background beat, or In themes with no theme: pages $th $bb $mm $fl"
go "set:Extreme look=Slam,moods,look,page:Extreme Mixed looks,look,look,page:Extreme glow,look,look" 7 'swipe moods | page'
[ "$(xpg 'Extreme Mixed looks')" = 1 ] && [ "$(xpg 'Extreme glow')" -gt 1 ] || xfail "Mixed's choices with Slam picked, or no Extreme glow"
go "set:Theme=Spider,set:Extreme look=Mixed,moods,look,page:Extreme in themes,look,look" 7 'swipe moods | page'
[ "$(xpg 'Extreme in themes')" -gt 1 ] || xfail "no In themes under Spider"
# the mood menu's find counts a slider it finds (never "None found" over it), and a code with Mixed's looks all but Slam
# ticked (some 600 letters) brings them back, as a preset and its way back do (the checker's, 23 Dec)
go "set:Background quality=Extreme,set:Extreme lyrics=Music video,moods,look,key:ctrl+f,look,type:darkening,look,look" 6 'find moods "darkening" | found 1'
go "tick:Extreme Mixed looks=Slam,presetshare,look,share:2,look,look" 5 'presets code NF1-'
code=$(grep '^   presets code ' "$T/log" | tail -n 1 | sed 's/^   presets code //')
rm -rf "$T/p" && mkdir -p "$T/p" && printf '%s' '{}' > "$T/p/store.json"
go "presetadd,addcode:$code,addnow,look" 4 '| skipped 0 |'
grep -q '"netherflow.k.extreme.looks":"Echo | Sketch' "$T/p/store.json" || xfail "Mixed's looks all but Slam not back from a code"
rm -rf "$T/p"
mv "$T/p-before-extreme" "$T/p"
