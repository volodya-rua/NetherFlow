# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# About NetherFlow, "Before you press play" and Count me once (about.rs): read in by smoke.sh — its go, $T, $NET, and the
# stand-in for the internet (tests/standin_about.py answers the count's relay). A run of its own profile and flags is
# given them after $NET's (the last --profile is the one taken).
NET0=$NET
rm -f "$T/net.log"
# the header's brand pressed: About, at the top of the terms; a tab; a licence's own text; a page of the web (said in the
# log: never opened from a test); the Credits; Back closes it
go "click:120:40,look,about:privacy,look,aboutlink:licenses/NetherFlow-NOTICE.txt,look,aboutlink:https://www.youtube.com/t/terms,about:credits,look,back,look" 5.5 \
    'page Some(About)' 'about sections 5 | scroll 0 | tab - | text -' 'tab privacy | text -' 'tab privacy | text NetherFlow-NOTICE.txt' \
    'about open https://www.youtube.com/t/terms' 'tab credits | text -' 'page None'
grep -q "scroll [1-9][0-9]* | tab privacy | text -" "$T/log" || { echo "FAILED: About opened at Privacy isn't scrolled to it"; grep "   about" "$T/log"; exit 1; }
# "Before you press play" (--agreement: as at a first start, a profile of its own): over everything, and a found song's
# sound not asked for till it's agreed to — the agreement is there again at the next start
NET="$NET0 --agreement --profile $T/pa"
go "look,find:crystal,look,look,look,result:0,look,look,look" 4 'agreement up | box on | counted - | waiting true'
! grep -q "^stream " "$T/log" && ! grep -q "/player" "$T/net.log" || { echo "FAILED: a found song's sound was asked for before the agreement"; cat "$T/net.log"; exit 1; }
# agreed to with Count me once unticked: the song's sound asked for, nothing counted, the box kept unticked; a second
# start doesn't ask again
go "look,find:crystal,look,look,look,result:0,look,look,countbox,agree,look,look,look,look,look,look" 6.5 'agreement up | box on' \
    'agreement agreed | box off | counted no | waiting false' 'stream Crystal Clear'
go "look" 1.5 'agreement agreed | box off | counted no'
# agreed to with it ticked (a new profile): the install counted, kept so
NET="$NET0 --agreement --profile $T/pb"
go "agree,look,look,look,look" 3 'about counted true' 'agreement agreed | box on | counted 1'
posts=$(grep -c "^POST netherflow-relay.netherflow.workers.dev/c" "$T/net.log")
[ "$posts" = 1 ] || { echo "FAILED: the count was sent $posts times, not once"; cat "$T/net.log"; exit 1; }
# Settings › Privacy: Count me once pressed twice — one count on its way, never two; pressed again once it's counted
# (and at a next start): nothing sent
NET="$NET0 --profile $T/pc"
go "set:Privacy=Count me once,set:Privacy=Count me once,look,look,look,set:Privacy=Count me once,look" 3 'about counted true' 'counted 1'
go "set:Privacy=Count me once,look" 1.5 'counted 1'
posts=$(grep -c "^POST netherflow-relay.netherflow.workers.dev/c" "$T/net.log")
[ "$posts" = 2 ] || { echo "FAILED: Settings' Count me once sent $(($posts - 1)) counts, not one"; cat "$T/net.log"; exit 1; }
# a run with no stand-in is never counted: a build from the source says why, one as people install it reaches no internet
# in a test
NET="--profile $T/pd"
go "set:Privacy=Count me once,look" 1.5 'said Not counted: '
grep -qE 'counted (-|retry) ' "$T/log" || { echo "FAILED, run $n: a test's run was counted"; grep "about sections" "$T/log"; exit 1; }
NET=$NET0
