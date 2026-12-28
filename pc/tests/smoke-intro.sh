# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The intro at every start (intro.rs): read in by smoke.sh — its go, $T, $NET. A start shows it (--intro-first: a test
# run as a real start); a press skips it, in a quarter of a second, and reaches nothing beneath; a second start shows it
# again; About's "Play the intro" plays it again; less motion: the calm one, gone in 1.5 s; a test run of its own (no
# flag) never shows it.
NET0=$NET
NET="$NET0 --intro-first --profile $T/pi"
go "look,look" 2.5 'intro on | skipped false'
# (started again, its profile kept: shown again — every start)
go "look" 1.5 'intro on | skipped false'
# a new profile: Space pressed while it plays — skipped, gone by the next step; the song still playing (the press
# never reached the app's play button)
NET="$NET0 --intro-first --profile $T/pj"
go "look,key:Space,look,look" 3 'intro on | skipped false' 'intro off | skipped true'
grep -A12 "^do key:Space" "$T/log" | grep "^do look" | head -1 | grep -q "playing true" || { echo "FAILED: a press that skipped the intro reached the app beneath"; grep "^do \|intro" "$T/log"; exit 1; }
# a click skips it too
NET="$NET0 --intro-first --profile $T/pk"
go "look,click:640:400,look,look" 3 'intro on | skipped false' 'intro off | skipped true'
# About's "Play the intro": played again
NET="$NET0 --profile $T/pl"
go "look,about:,playintro,look,look" 3 'intro off | skipped false' 'page Some(About)' 'intro on | skipped false'
# … and the start with it: About closed, home shown (its parts come in as the intro goes), the song playing on
sed -n '/^do playintro/,$p' "$T/log" | grep -m1 "^   page " | grep -q "page None" || { echo "FAILED: Play the intro left About open (a start shows home)"; grep "^do \|page \|intro" "$T/log"; exit 1; }
# I: the start played again — and pressed again while it plays, from its beginning, not skipped
NET="$NET0 --profile $T/pn"
go "look,key:I,look,key:I,look" 3 'intro off | skipped false' 'intro on | skipped false'
grep -q "skipped true" "$T/log" && { echo "FAILED: I skipped the intro instead of playing it again"; grep "^do \|intro" "$T/log"; exit 1; }
# less motion asked for: the calm one, gone in a second and a half
NET="$NET0 --profile $T/pm --less-motion --intro"
go "look,look,look,look,look,look,look,look" 4.6 'intro on | skipped false | calm true' 'intro off | skipped false'
# Settings › Opening animation Off (a listener's word, 28 Dec): the next start goes straight to home, I still plays it; On
# again: played
NET="$NET0 --profile $T/po"
go "set:Opening animation=Off,look" 2
NET="$NET0 --intro-first --profile $T/po"
go "look,look,key:I,look,set:Opening animation=On,look" 3.5 'intro on | skipped false'
grep -m1 "^   intro " "$T/log" | grep -q "intro off | skipped false" || { echo "FAILED, run $n: Opening animation Off, and the start's film played"; grep "^do \|intro" "$T/log"; exit 1; }
go "look" 1.5 'intro on | skipped false'
# by day or by night as asked (without either, by this computer's clock), the calm one too: said in its line
NET="$NET0 --profile $T/pd --intro --intro-day"
go "look,look" 2 'intro on | skipped false | calm false' '| day true'
NET="$NET0 --profile $T/pe --less-motion --intro --intro-night"
go "look,look" 1.5 'intro on | skipped false | calm true' '| day false'
NET=$NET0
