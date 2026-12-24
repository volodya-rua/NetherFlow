# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Pages swiped round for ever (swipe.rs): Settings' groups, the mood menu's, the Equalizer's parts. Read in by smoke.sh —
# its go, $T, $NET. A 1280 x 800 window; pages found by their names in the log ("swipe <which> | page i/n <name>"),
# never by how many there are.
inorder() { local from=1 at; for w in "$@"; do at=$(tail -n +$from "$T/log" | grep -nF -- "$w" | head -1 | cut -d: -f1); [ -n "$at" ] || { echo "FAILED: no \"$w\" after the one before it"; tail -n 40 "$T/log"; exit 1; }; from=$((from + at)); done; }

# Settings: on its first page (Basics); ← goes round to the last (Updates), → back to the first and on to the next —
# never a jump back the long way; a drag to the left is the next page, thrown; the name at the strip's right pressed
# glides there; the wheel, a page a turn (the drag and the wheel high in the panel: it's as tall as the page in sight)
go "settings,look,key:ArrowLeft,look,look,look,key:ArrowRight,look,look,key:ArrowRight,look,look,drag:1180:200:960:200,look,look,click:1159:117,look,look,hover:1040:200,wheel:-120,look,look" 9.5 'swipe settings | page 1/'
inorder 'swipe settings | page 1/' 'Updates | pos' 'swipe settings | page 1/' 'swipe settings | page 2/' 'swipe settings | page 3/' 'swipe settings | page 4/' 'swipe settings | page 5/'

# the mood menu: the themes first; → the moods; past the last page, the first again
# (← from the first page: the last, however many the rows shown make; → past it: the first)
go "moods,look,key:ArrowLeft,look,look,look,key:ArrowRight,look,look,look" 6 'swipe moods | page 1/'
seq=$(grep -o 'swipe moods | page [0-9]*/[0-9]*' "$T/log" | awk '{print $5}' | uniq | tr '\n' ' ')
echo "$seq" | grep -qE '^1/([0-9]+) \1/\1 1/\1 $' || { echo "FAILED, run $n: the mood menu didn't go round: $seq"; exit 1; }

# the Equalizer: its presets and the bands they make first; → the headphones, → the rest (Sound); ← three times goes
# round past the first to the last; its name and switch stay put over them
go "eq,look,key:ArrowRight,look,look,key:ArrowRight,look,look,key:ArrowLeft,key:ArrowLeft,key:ArrowLeft,look,look,look" 6.5 'swipe eq | page 1/'
inorder 'Presets and bands | pos 0.00' ' Headphones | pos' ' Sound'
grep -F 'swipe eq |' "$T/log" | tail -1 | grep -qE 'page ([0-9]+)/\1 ' || { echo "FAILED: ← from the Equalizer's first page didn't go round to its last"; grep -F 'swipe eq |' "$T/log"; exit 1; }

# Listen together's emojis (people/draw.rs, together.rs): a session of one (the stand-in's relay); the button at the
# row's end opens the picker — yours ringed —: one pressed goes in at the row's end, one of yours comes out; more than
# the row holds, it swipes round for ever, an emoji a step (the wheel, a drag); a press sends one of yours as itself
go "tg:name=Ana,tg:start=ABCDEFGHJ,together,look,look,click:1188:600,look,look,click:1139:688,look,click:851:688,look,tg:emoji=7,tg:emoji=8,tg:emoji=9,tg:emoji=10,tg:emoji=11,tg:emoji=12,look,click:1178:600,look,look,hover:1000:600,wheel:-60,look,look,drag:1100:600:860:600,look,look,look,tg:react=0,look" 16 \
    'emojis 6 | ❤️ 🔥 😭 🙌 💀 🎉' 'emojis 7 | ❤️ 🔥 😭 🙌 💀 🎉 😂' 'emojis 6 | 🔥 😭 🙌 💀 🎉 😂' 'emojis 12 | 🔥 😭 🙌 💀 🎉 😂 😍 🥹 😎 🤯 🥳 😮' 'floats 1'
inorder 'swipe tg-reacts | page 1/'
grep -F 'swipe tg-reacts |' "$T/log" | tail -1 | grep -qF 'page 1/' && { echo "FAILED: the wheel and a drag didn't move the emojis' row"; grep -F 'swipe tg-reacts |' "$T/log"; exit 1; }
# (the picker open, the panel taller than the window, so it scrolls: the wheel over your emojis' row turns the row, not
# the panel)
go "tg:name=Ana,tg:start=ABCDEFGHJ,together,look,look,click:1188:600,look,look,hover:1000:600,look,wheel:-60,look,look,look" 8 'emojis 12'
scrolled=$(grep -oE '^   bars \| scroll [0-9]+' "$T/log" | grep -oE '[0-9]+$' | sort -u | tr '\n' ' ')
[ "$scrolled" = "0 " ] || { echo "FAILED, run $n: the wheel over the emojis' row scrolled the panel ($scrolled)"; exit 1; }
! grep -F 'swipe tg-reacts |' "$T/log" | tail -1 | grep -qF 'page 1/' || { echo "FAILED, run $n: the wheel didn't turn the emojis' row"; grep -F 'swipe tg-reacts |' "$T/log"; exit 1; }
