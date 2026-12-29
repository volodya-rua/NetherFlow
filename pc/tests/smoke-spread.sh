# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- The Experimental panels (Settings › Panels: spread.rs, spread/*.rs) ----------
# Read in by smoke.sh: its go, $T, $NET, n and the stand-in for the internet. In a profile of its own (spread), started
# empty; what's pressed is pressed by its name (click:#<a button's id>, = for a ":" in it: main.rs's placed), wherever a
# look puts it.
SPREAD_NET=$NET
rm -rf "$T/spread"
NET="$NET --profile $T/spread"
sd_fail() { echo "FAILED, run $n: $1"; grep -aE '^(do |   (setpanel|moodwall|find|eq|sync|knock|cast|room|keys|sounds) )' "$T/log" | tail -n 40 | cut -c1-420; exit 1; }
# sd_all <words>…: the log has them in this order, each after the one before
sd_all() { python - "$T/log" "$@" <<'E' || sd_fail "not in this order: $*"
import sys
t = open(sys.argv[1], encoding="utf-8", errors="replace").read(); at = 0
for w in sys.argv[2:]:
    at = t.find(w, at)
    if at < 0: print("no", repr(w)); sys.exit(1)
    at += len(w)
E
}

# as it comes: Classic. Picked in Settings itself, the same page stays open, drawn the new way; and back
go "settings,page:Panels,look,look,click:#set-Panels-Experimental,look,look,click:#set-Panels-Classic,look,look,set:Panels=Experimental,look" 7 'panel Some(Settings)'
sd_all '   setpanel settings | pages Basics, Top buttons, Home, ' '| tall ' '| open Basics | size ' '   setpanel settings | pages Basics, Top buttons, Home, '

# (kept) the queue: two songs added by hand, Clear by its name; the ✕ of a list song; a row pressed plays from there;
# another held by its handle and dropped two places on; Esc, home again
go "set:Autoplay=Off,upnext:3,upnext:4,queue,look,click:#qh2,look,click:#qx4,look,click:#qp5,look,drag:#qg-false-demo=5:#qp6,look,look,key:Escape,look" 8.5 \
    '| qi 0 of 8 | up 2 | panel Some(Queue)' '| qi 0 of 8 | up 0 | panel Some(Queue)' '| qi 0 of 7 | up 0 | panel Some(Queue)' '| panel None'
sd_all 'do click:#qp5' '| qi 3 of 7 |'

# Settings: a page by its name, a choice on it, a word typed (the pages go, what has it stays), Esc clears it and Esc
# closes; the way to Customize and to Advanced
go "settings,look,click:#set-page-Playback,look,look,click:#set-Autoplay-Off,look,key:ctrl+F,type:skip,look,look,key:Escape,look,look,click:#set-way-Advanced,look,look,click:#set-way-Customize,look,look,key:Escape,look,key:Escape,look" 12 \
    '| open Playback | size ' 'find settings "skip" | found ' '| mode Advanced |' '   setpanel customize | ' '| panel None'

# Sound: On, a preset, a band by the keys, 360 sound and off again, a word typed
go "eq,look,look,click:#eq-switch,look,click:#eq-preset-Rock,look,look,click:#eq-360 sound-Orbit,look,key:ctrl+F,type:jazz,look,look,key:Escape,look,key:Escape,look" 9 \
    'eq on true | preset ' 'eq on true | preset Rock | ' '"space":"Orbit"' 'find eq "jazz" | found 1' '| panel None'

# the moods: a bar pressed is the mood; a background by its name; a theme on, and off again: the page stays
go "moods,look,look,click:#mood~Candy,look,look,click:#set-Background-Silk,look,set:Theme=Ops,look,look,set:Theme=NetherFlow,look,set:Mood=Rise,set:Background=Tide,look,key:Escape,look" 9 \
    'mood Candy now Candy' 'bg Silk' 'theme Ops' '| panel None'

# what's under a page asked for, the page goes: the house in the header (home), V (the song's page another way), pressed
# while it covers them; a layout of the user's own keeps its parts out of the page
go "list:0,row:2,stage,look,queue,look,look,click:#to-home,look,look,stage,look,queue,look,look,key:V,look,look,set:Layout=Split,look,settings,look,look,look,key:Escape,look,look,look,set:Layout=Classic,look" 12.5 \
    'panel Some(Queue)' 'panel Some(Settings)' '| panel None'
sd_all 'do click:#to-home' '| panel None' '| home true' 'do key:V' '| panel None' '| home false' 'layout Split | design false |' 'panel Some(Settings)'

# the others open and shut, from one to the next without a step home between: Listen together with its code typed on the
# keys (a wrong one is said so), Play on, Everywhere, the quick menu; and in a window too small for a page, their cards
go "tg:name=Ana,together,look,look,cast,look,look,syncpanel,look,look,queue,look,eq,look,settings,look,key:Escape,look,sound,look,look,sound,look" 10.5 \
    'panel Some(Together)' 'panel Some(Cast)' 'panel Some(Sync)' 'panel Some(Queue)' 'panel Some(Eq)' 'panel Some(Settings)' 'sounds open true | ' 'sounds open false | ' '| panel None'
NET="$NET --size 880x620" go "settings,look,look" 3 '| spacing Normal | '
grep -a '   setpanel settings ' "$T/log" | tail -n 1 | grep -q '| open ' && sd_fail "a page in a small window, not its card"
NET=$SPREAD_NET
