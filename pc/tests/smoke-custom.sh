# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Customize (knobs.rs): Settings' third mode, a page for each part of the app ----------
# Read in by smoke.sh: its go, $EXE, $T, $NET, n and the stand-in for the internet. In a profile of its own (cz), started
# empty: today's look everywhere. Customize's line in the log: "customize <n> pages: <names> | rows | knobs <n> <first> |
# changed <every row of its pages not as it came> | back <where Back is>".
NET0=$NET
rm -rf "$T/cz"
NET="$NET0 --profile $T/cz"
cz_last() { grep -a '^   customize ' "$T/log" | tail -n 1; }
cz_fail() { echo "FAILED, run $n: $1"; grep -aE '^(do |   customize |   swipe customize|   find settings)' "$T/log" | tail -n 30; exit 1; }

# its row in Settings › Basics (Classic: it's one of the main ones) opens it on its first page — the two cards and
# Reset all —, its pages by their parts' names, nothing changed yet; → the next page, ← ← round to the last, a page by
# its name
go "settings,look,set:Customize=Open,look,look,key:ArrowRight,look,look,key:ArrowLeft,key:ArrowLeft,look,look,page:Home,look,look" 8 \
    'plain: Settings, Presets, Customize, ' 'swipe customize | page 1/' 'swipe customize | page 2/' \
    ' pages: Start, Overlay lyrics, Lyrics, Layout, Top bar, Controls, Player, Timeline, Frosted background, Home, ' '| changed - |'
last=$(sed -n '/^do key:ArrowLeft/,$p' "$T/log" | grep -ao 'swipe customize | page [0-9]*/[0-9]*' | sed 's/.* page //' | awk -F/ '$1 == $2' | head -n 1)
[ -n "$last" ] || cz_fail "← from its first page didn't go round to its last"
sed -n '/^do page:Home/,$p' "$T/log" | grep -aq 'swipe customize | page [0-9]*/[0-9]* Home |' || cz_fail "page:Home didn't go to Home"

# a part's choices changed (Lyrics: its size, Song parts), shown changed; Reset lyrics: back to how they came, how they
# were kept first as "Before reset: Lyrics", said so; that preset used: back as they were
go "set:Lyrics size=Large,set:Song parts=Off,set:Customize=Open,look,look,page:Lyrics,look,look,set:Reset lyrics=Reset,look,look" 6.5 \
    'swipe customize | page ' 'said Lyrics back to how it came. “Before reset: Lyrics” takes you back' 'items 1: ^Before reset: Lyrics (' 'anim Scroll | size 100 |'
grep -a '^   customize ' "$T/log" | head -n 1 | grep -qE '\| changed Lyrics size=[^,|]+, Song parts=Off \|' || cz_fail "the two changed not shown: $(grep -a '^   customize ' "$T/log" | head -n 1)"
cz_last | grep -qF '| changed - |' || cz_fail "Reset lyrics left: $(cz_last)"
grep -aq 'swipe customize | page [0-9]*/[0-9]* Lyrics' "$T/log" || cz_fail "no Lyrics page"
go "usepreset:0,set:Customize=Open,look,look" 4 'said Before reset: Lyrics in use'
cz_last | grep -qE '\| changed Lyrics size=[^,|]+, Song parts=Off \|' || cz_fail "\"Before reset: Lyrics\" didn't take it back: $(cz_last)"

# two pages reset one after the other: each keeps its own way back, holding its own page alone (the checker's "a second
# page reset deletes the first page's way back", 23 Dec) — Timeline's taken back leaves the cursor as reset, then the
# cursor's; the overlay's exact place (in no code) comes back with its page too
rm -rf "$T/cz2"
NET="$NET0 --profile $T/cz2"
go "set:Timeline=Comet,set:Cursor=System,settings,look,set:Customize=Open,look,set:Reset timeline=Reset,look,set:Reset cursor=Reset,look,look" 6 \
    'items 2: ^Before reset: Cursor (1 setting — Theme and look) / ^Before reset: Timeline (1 setting — Song page and lyrics)' '| changed - |'
go "usepreset:1,set:Customize=Open,look,look" 4 'said Before reset: Timeline in use' '| changed Timeline=Comet |' 'items 2: ^Before reset: Timeline ('
go "usepreset:1,set:Customize=Open,look,look" 4 'said Before reset: Cursor in use' '| changed Timeline=Comet, Cursor=System |'
go "set:Overlay across=20,set:Customize=Open,look,set:Reset overlay lyrics=Reset,look,look" 4 'items 3: ^Before reset: Overlay lyrics (' 'Overlay across=20'
cz_last | grep -qE 'Overlay (across|place)=' && cz_fail "Reset overlay lyrics left its place: $(cz_last)" # (Move it too, the overlay off: the fix1 helper's, 23 Dec)
go "usepreset:0,set:Customize=Open,look,look" 4 'said Before reset: Overlay lyrics in use'
cz_last | grep -qE 'Overlay across=20[,| ]' || cz_fail "\"Before reset: Overlay lyrics\" didn't bring its place back: $(cz_last)"
NET="$NET0 --profile $T/cz"

# Frosted background and Frosted panels reset: nothing kept for them (Frosted background then comes On by itself with
# the ASCII backgrounds, as on a fresh start)
go "set:Reset all=Reset,set:Frosted background=On,set:Frosted panels=On,set:Customize=Open,look,set:Reset frosted background=Reset,set:Reset panels=Reset,look,set:Background=ASCII Koi,moods,look,look" 6 \
    '| changed Frosted background=On, Frosted panels=On |' 'plates true bg ASCII Koi |'
# (the settings themselves: "Before reset: …" keeps how they were, to go back — never in force)
kept=$(python -I -c "import json, sys; s = json.load(open(sys.argv[1], encoding='utf-8')); print(' '.join(k + '=' + str(s[k]) for k in ('netherflow.plates', 'netherflow.frosted') if k in s))" "$T/cz/store.json")
[ -z "$kept" ] || cz_fail "a reset kept a value for the frosted ones: $kept"
# Reset all: every page's (Lyrics animation, Timeline, Daily lines) as it came — Frosted background On by itself again
# with the ASCII background —, kept as "Before reset: all"; the mood menu's own (Background) kept
go "set:Lyrics animation=NFF,set:Timeline=Comet,set:Daily lines=Off,set:Customize=Open,look,set:Reset all=Reset,look,moods,look" 6 \
    '| changed Lyrics animation=NFF, ' 'said Every page back to how it came. “Before reset: all” takes you back' 'items 4: ^Before reset: all (' 'bg ASCII Koi |'
cz_last | grep -qF '| changed - |' || cz_fail "Reset all left: $(cz_last)"
go "set:Background=Smoke,set:Customize=Open,look" 3 '| changed - |'

# its own search line (Settings' own: Esc clears it first): "song parts" finds one row, on a page of its own with its
# page's name over it; Enter goes to it, the words gone; nonsense finds nothing; Esc clears, the next Esc closes
go "set:Customize=Open,look,key:ctrl+f,type:song parts,look,look,key:Enter,look,look,look" 6 \
    'find settings "song parts" | found 1 | find row | section bottom' 'swipe customize | page 1/1 Found' 'find settings "" | found'
sed -n '/^do key:Enter/,$p' "$T/log" | grep -aqE 'swipe customize \| page [0-9]+/[0-9]+ (Lyrics|Lyrics alignment|Song parts) \|' || cz_fail "Enter didn't go to Song parts' page" # (Lyrics' second page is named by its first row, as in Settings: since panels end over the bar's time, Lyrics alignment, Song parts under it)
# (then Esc goes back to Settings, as Back does, and the next closes it — only that: the song's page stays under it, never
# Home with it — one job a press, the checker's "one Esc closes the panel and goes Home", 23 Dec)
go "set:Customize=Open,look,key:ctrl+f,type:zzzz,look,key:Escape,look,look,key:Escape,look,look,key:Escape,look,look" 7 'find settings "zzzz" | found 0' 'panel None'
awk '/^do key:Escape/ { e = 1; next } e && /^do look/ { print; exit }' "$T/log" | grep -q 'panel Some(Settings)' || cz_fail "the first Esc closed it with words in its search line"
awk '/^do key:Escape/ { e++; next } e == 2 && /^do look/ { print; exit }' "$T/log" | grep -q 'panel Some(Settings)' && [ "$(awk '/^do key:Escape/ { e++ } e == 2' "$T/log" | grep -ac '^   customize ')" = 0 ] || cz_fail "the second Esc didn't go back to Settings"
h0=$(sed -n '1,/^do key:Escape/p' "$T/log" | grep -ao '| home [a-z]*$' | tail -n 1)
[ -n "$h0" ] && [ "$(grep -ao '| home [a-z]*$' "$T/log" | tail -n 1)" = "$h0" ] || cz_fail "Esc closing the panel went Home too ($h0 before)"

# (a new choice hidden while its row is off — the overlay's, Lyrics overlay Off as the app comes — found all the same, by
# Settings' search and Customize's own: Lyrics overlay, to turn on — the checker's "NOTHING FOUND", 23 Dec)
go "settings,look,key:ctrl+f,type:overlay width,look,look,key:Escape,set:Customize=Open,look,key:ctrl+f,type:words to come,look,look" 6.5 'find settings "overlay width" | found' 'find settings "words to come" | found'
grep -aqE 'find settings "(overlay width|words to come)" \| found 0' "$T/log" && cz_fail "a hidden overlay choice found nothing"

# (each page's reset on its page's last, never on a page of its own — the checker's "Reset fonts" at this size: the last
# page, round from the first)
go "set:Customize=Open,look,look,key:ArrowLeft,look,look,look" 4.5 'swipe customize | page '
end=$(sed -n '/^do key:ArrowLeft/,$p' "$T/log" | grep -ao 'swipe customize | page [0-9]*/[0-9]* [^|]*' | tail -n 1)
case "$end" in *" Reset "*|"") cz_fail "the last page: $end" ;; esac

# (the colour picker over Settings — Island colour's Pick; Customize's Yours the same —: a press in it is the picker's
# alone, Settings staying open under it — the checker's "any press inside the colour picker also closes Customize")
rm -rf "$T/cz3"
NET="$NET0 --profile $T/cz3"
go "set:Island background=Colour,settings,look,look,set:Island colour=Pick,look,look,click:812:570,look,look" 6 'picker open | Island colour' 'picker done | Island colour'
sed -n '/^do click:812:570/,$p' "$T/log" | grep -aq 'panel None' && cz_fail "a press in the colour picker closed Settings"

# (a colour row's Yours: the row Yours at once, the picker open on it — then Cancel, Esc or a press outside it puts the
# row back as it was, never Yours in the colour before (the checker's "Cancel doesn't put a colour choice back", 23 Dec);
# Done keeps Yours. The picker at this size: the red swatch at 563:520, Cancel at 732:570, Done at 812:570)
rm -rf "$T/cz4"
NET="$NET0 --profile $T/cz4"
go "set:Lyrics overlay=On,set:Overlay backing=Soft,settings,set:Customize=Open,look,set:Overlay colour=Yours,look,click:563:520,look,click:732:570,look,set:Overlay words to come colour=Yours,look,key:Escape,look,set:Overlay backing colour=Yours,look,click:60:60,look,set:Overlay edge colour=Yours,look,click:563:520,look,click:812:570,look,look" 12 \
    'knob Overlay colour = Yours #e5484d' 'picker done | Overlay colour | put back' 'knob Overlay colour = Mood' 'picker done | Overlay words to come colour | put back' 'knob Overlay words to come colour = Same' \
    'picker done | Overlay backing colour | put back' 'knob Overlay backing colour = Black' 'picker done | Overlay edge colour | #e5484d'
cz_last | grep -qF '| changed Lyrics overlay=On, Overlay backing=Soft, Overlay edge colour=Yours |' || cz_fail "a cancelled Yours left its row changed, or Done didn't keep it: $(cz_last)"
sed -n '/^do set:Customize=Open/,$p' "$T/log" | grep -aq 'panel None' && cz_fail "the colour picker closed Settings"

# (a part's reset leaves its own On or Off as it is — the overlay on, the beat on the edges on, the island off, Reset all
# too —, its look back as it came, its place too (Move it no more); the panel stays on the page with the reset, never
# another part's at its place (the checker's "Reset overlay lyrics turns the overlay off and jumps to Top bar", 23 Dec))
rm -rf "$T/cz5"
NET="$NET0 --profile $T/cz5"
go "set:Lyrics overlay=On,set:Overlay size=64,set:Overlay backing=Soft,set:Overlay backing colour=Yours=#3050ff,set:Overlay across=20,set:Beat on the screen edges=On,set:Edge look=Rim,set:Island=Off,settings,set:Customize=Open,look,page:Overlay backing colour,look,look,set:Reset overlay lyrics=Reset,look,look,look,page:Reset overlay lyrics,look,look,set:Reset player=Reset,set:Reset island=Reset,look,set:Reset all=Reset,look,look" 13 \
    '| changed Lyrics overlay=On, Overlay place=Move it, Overlay across=20, Overlay size=64, Overlay backing=Soft, Overlay backing colour=Yours, Beat on the screen edges=On, Edge look=Rim, Island=Off |' \
    'swipe customize | page ' 'said Overlay lyrics back to how it came.' 'said Every page back to how it came.'
cz_last | grep -qF '| changed Lyrics overlay=On, Beat on the screen edges=On, Island=Off |' || cz_fail "a reset turned a part on or off, or left some of its look: $(cz_last)"
# (the pages after a reset — the line logged with the press itself is from before it —: its own page there, where
# "page:" finds it, nothing glided to after)
cz_page() { sed -n "/^do $1/,/^do $2/p" "$T/log" | grep -ao 'swipe customize | page [0-9]*/[0-9]* [^|]*' | sed 1d | uniq; }
at=$(cz_page 'set:Reset overlay lyrics' 'page:Reset overlay lyrics')
[ -n "$at" ] && [ "$at" = "$(cz_page 'page:Reset overlay lyrics' 'set:Reset player')" ] || cz_fail "Reset overlay lyrics didn't stay on its page: $at"
at=$(cz_page 'set:Reset all' 'zz')
[ -n "$at" ] && [ "$at" = "$(echo "$at" | grep ' Start $')" ] || cz_fail "Reset all didn't stay on its page: $at"
NET="$NET0 --profile $T/cz"

# Back: Settings again (its own rows); the cards: the mood menu, the Sound panel
go "set:Customize=Open,look,look" 3 '   customize '
at=$(cz_last | sed 's/.* | back //')
[[ "$at" =~ ^[0-9]+:[0-9]+$ ]] || cz_fail "no place for Back: $at"
go "set:Customize=Open,look,click:$at,look,look" 4 'settings 27 rows' 'panel Some(Settings)'
go "set:Customize=Open,look,set:Mood menu=Open,look,key:Escape,set:Customize=Open,look,set:Sound panel=Open,look" 5 'panel Some(Moods)' 'panel Some(Eq)'

# Settings' search finds Customize's new choices, and opens Customize at the one found (none yet: that run waits for them)
go "set:Customize=Open,look" 3 '   customize '
knob=$(cz_last | sed -n 's/.* | knobs [1-9][0-9]* \(.*\) | changed .*/\1/p')
if [ -n "$knob" ]; then
    # (then page:<its name>: the page with its row — the same one)
    go "settings,look,key:ctrl+f,type:$knob,look,look,key:Enter,look,look,look,page:$knob,look,look" 7 "find settings \"$knob\" | found"
    sed -n '/^do key:Enter/,$p' "$T/log" | grep -aq '^   customize ' || cz_fail "Enter on \"$knob\" didn't open Customize"
    at=$(sed -n '/^do key:Enter/,/^do page:/p' "$T/log" | grep -a 'swipe customize | page' | tail -n 1 | cut -d'|' -f2)
    [ -n "$at" ] && [ "$at" = "$(sed -n '/^do page:/,$p' "$T/log" | grep -a 'swipe customize | page' | tail -n 1 | cut -d'|' -f2)" ] || cz_fail "Enter on \"$knob\" didn't go to its page ($at)"
else
    echo "ok: no new choices in Customize yet (Settings' search reaches them as they come)"
fi
NET=$NET0

# the phone (Kotlin draws its screens from Rust's blocks): Settings' row goes on to a Customize sheet that slides in
# (deep), its pages the same, the computer's own left out (the overlay, the island, the cursor); Back: Settings again; the
# phone's look carries Customize's choices Kotlin draws ("c")
cz_phone() {
    local acts="$1" secs="$2"
    shift 2
    n=$((n + 1))
    rm -f "$T/log"
    NETHERFLOW_KOTLIN=1 NETHERFLOW_PHONE=2.625 timeout 180 "$EXE" --offscreen --mute --demo --size 412x915 --profile "$T/czp" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -aE "^(do |phone sheet)" "$T/log" | tail -n 20 | cut -c1-400; exit 1; }
    done
    echo "ok $n: $acts"
}
rm -rf "$T/czp"
cz_phone "settings,look,look,set:Customize=Open,look,look,phone:back,look,look" 7 \
    '"do":"set:Customize=Open","go":true,"icon":"LOOK"' '"deep":true,"find":"Find a choice","full":true,"key":"customize","t":"Customize","tabs":true' \
    '{"k":"title","t":"Start"}' '{"k":"title","t":"Lyrics"}' '{"k":"title","t":"Home"}' '"do":"set:Reset lyrics"' '"c":{'
sheet=$(grep -a '^phone sheet .*"key":"customize"' "$T/log" | tail -n 1)
for pc in Overlay\ lyrics Island Cursor; do
    echo "$sheet" | grep -qF "{\"k\":\"title\",\"t\":\"$pc\"}" && { echo "FAILED, run $n: the phone's Customize has the computer's $pc"; exit 1; }
done
echo "$sheet" | grep -qF '"do":"moods","go":true,"icon":"MOON"' && echo "$sheet" | grep -qF '"do":"eq","go":true,"icon":"EQ"' || { echo "FAILED, run $n: the phone's cards"; echo "$sheet" | cut -c1-600; exit 1; }
sed -n '/^do phone:back/,$p' "$T/log" | grep -aq '^phone sheet .*"key":"settings"' || { echo "FAILED, run $n: Back didn't go to Settings"; exit 1; }
echo "ok: the phone's Customize sheet"
# (as it came on a phone: its own Tiles, Classic as 1.6.5's — a computer's are Folders; Reset home brings the phone's back)
cz_phone "set:Customize=Open,look,set:Tiles=CD cases,look,look,set:Reset home=Reset,look,look" 5 '| changed - |' '| changed Tiles=CD cases |'
[ "$(grep -a '^   customize ' "$T/log" | sed 's/.* | changed \(.*\) | back .*/\1/' | uniq | tr '\n' ',')" = '-,Tiles=CD cases,-,' ] || { echo "FAILED, run $n: the phone's Reset home"; grep -a '^   customize ' "$T/log" | uniq; exit 1; }
grep -a '^phone sheet .*"key":"customize"' "$T/log" | tail -n 1 | grep -qF '"cur":"Classic","do":"set:Tiles"' || { echo "FAILED, run $n: the phone's Tiles not Classic after Reset home"; exit 1; }
# (a phone's Top bar and Layout resets taken back by their own ways back — the head icon hidden again, the layout as it
# was, Design and both icons hidden: the checker's "on a phone, the Top bar and Layout resets can't be undone", 23 Dec)
cz_phone "set:Customize=Open,look,phone:icon:SEARCH,look,set:Reset top bar=Reset,look,look,usepreset:0,look,look,phone:icon:LIBRARY,look,set:Reset layout=Reset,look,look,usepreset:0,look,look" 9 \
    'said Before reset: Top bar in use' 'said Before reset: Layout in use'
cz_sheet() { sed -n "/^do $1/,/^do $2/p" "$T/log" | grep -a '^phone sheet .*"key":"customize"' | tail -n 1; }
cz_sheet 'set:Reset top bar' 'usepreset:0' | grep -qF '{"do":"icon:SEARCH","on":true' || { echo "FAILED, run $n: Reset top bar didn't show Search"; exit 1; }
cz_sheet 'usepreset:0' 'phone:icon:LIBRARY' | grep -qF '{"do":"icon:SEARCH","on":false' || { echo "FAILED, run $n: \"Before reset: Top bar\" didn't hide Search again"; exit 1; }
s=$(grep -a '^phone sheet .*"key":"customize"' "$T/log" | tail -n 1)
for want in '{"do":"icon:SEARCH","on":false' '{"do":"icon:LIBRARY","on":false' '{"do":"arrange","on":true'; do
    echo "$s" | grep -qF "$want" || { echo "FAILED, run $n: \"Before reset: Layout\" didn't bring the layout back ($want)"; echo "$s" | cut -c1-600; exit 1; }
done
echo "ok: the phone's Top bar and Layout resets taken back"
