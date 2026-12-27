# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Autoplay and a song's radio (radio.rs): read in by smoke.sh — its go, $T, $NET, and the stand-in for the internet
# (YouTube Music's radio for a song: tests/standin_radio.py).
# A found song alone in its list, near its end, Autoplay on: songs like it looked up as it started and shown in the queue
# under Autoplay's head; at its end one of them plays, and looks up its own next
go "search,type:crystal,look,look,look,result:0,look,look,look,look,queue,look,seek:0.98,look,look,look,look,look,look,look,look,look,look" 11.5 \
    'radio from Crystal Clear | added 7 | autoplay true | station false' 'queue Autoplay | songs like this | Turn off | rows 7 | first ' '| qi 1 of 3'
[ "$(grep '^play ' "$T/log" | tail -1)" != "play Crystal Clear | The Testers" ] || { echo "FAILED, run $n: Autoplay's song didn't start"; grep -E "^(play|stream|failed)" "$T/log"; exit 1; }
# Autoplay off: the list ends, and the music stops as before; then the song's radio — it, and songs like it, whether
# Autoplay's on or not (Autoplay turned on again for the runs after)
go "set:Autoplay=Off,search,type:crystal,look,look,look,result:0,look,look,look,queue,look,seek:0.98,look,look,look,look,look,look,radio,look,look,look,look,set:Autoplay=On,look" 13 \
    'queue Autoplay is off | Turn on | rows 0 | first - | note -' 'Crystal Clear | playing false' 'said Radio: Crystal Clear, and songs like it' \
    'radio from Crystal Clear | added 7 | autoplay false | station true' 'queue Autoplay | songs like this | Turn off | rows 7'
sed '/^do radio /q' "$T/log" | grep -q "radio from" && { echo "FAILED, run $n: Autoplay was off, and it added songs"; exit 1; }
# the queue's Autoplay rows: one of the next few pressed plays at once; the song it picked after that one taken out (✕),
# and another picked in its place
go "search,type:crystal,look,look,look,result:0,look,look,look,spare:2,look,look,look,look,droppick,look,look" 8 '| qi 1 of 3' 'do droppick -> '
grep '^do droppick ' "$T/log" | grep -q '| qi 1 of 2 |' && grep '^do look' "$T/log" | tail -1 | grep -q '| qi 1 of 3 |' || { echo "FAILED, run $n: no song picked again after one was taken out"; grep -E "^(do|   radio|play)" "$T/log"; exit 1; }
# Smooth mix: near a found song's end the next (Autoplay's pick) is readied, silent, in the engine's other player; it
# begins, and halfway the app moves on to it — its stream not asked for again; at the fade's end the song gone out is
# let go
radio_looks=$(printf 'look,%.0s' $(seq 1 35))
go "search,type:crystal,look,look,look,result:0,look,look,look,look,set:Smooth mix=On,seek:0.85,${radio_looks%,}" 22 \
    '| itag 251 | fade 8' 'mix begins ' 'mix done'
sed -n '/^mix begins /,$p' "$T/log" | grep -q '^play ' && ! sed -n '/^mix begins /,$p' "$T/log" | grep -q '^stream ' || { echo "FAILED, run $n: Smooth mix's next didn't take over as it was"; grep -E "^(play|stream|mix)" "$T/log"; exit 1; }
# an album's next track (two songs of one album, as the list plays them): readied the same way, Smooth mix or not, and
# joined the moment the first one ends — no fade, no new stream (Smooth mix off again for the runs after)
go "set:Smooth mix=Off,search,type:crystal,look,look,look,result:4,look,look,result:1,look,look,recent:0,look,look,look,look,seek:0.9,${radio_looks%,}" 21 \
    'mix readied Crystal Avenue | itag 251 | fade 0' 'mix joined at once'
sed -n '/^mix joined /,$p' "$T/log" | grep -q '^play Crystal Avenue' && ! sed -n '/^mix joined /,$p' "$T/log" | grep -q '^stream ' || { echo "FAILED, run $n: the album's next track wasn't joined on"; grep -E "^(play|stream|mix)" "$T/log"; exit 1; }
# Autoplay and Smooth mix on by themselves (a profile of its own, neither touched): near a found song's end, alone in
# its list, Autoplay's pick is readied and mixed in — the timeline each song's own time and length all the way, never a
# jump back in a song nor another's length (the stream's own 100 s); Smooth mix off, it's joined the moment the song
# ends, as it was readied: no stream asked for again
mv "$T/p" "$T/p.all"
go "search,type:crystal,look,look,look,result:0,look,look,look,look,seek:0.85,${radio_looks%,},rest:2,look" 25 \
    'autoplay true' '| itag 251 | fade 8' 'mix begins ' 'mix done' '| qi 1 of 3'
sed -n '/^do seek/,$p' "$T/log" | awk -F' [|] ' '/^do look -> / { split($3, x, " "); t = x[2] + 0; d = x[4] + 0; if ($1 == last && (t < lt - 0.05 || d != ld) || $1 != last && last != "" && (t > 9 || d != 100)) bad = bad "\n" $0; last = $1; lt = t; ld = d } END { if (bad) { print bad; exit 1 } }' || { echo "FAILED, run $n: the timeline jumped through the mix"; exit 1; }
go "set:Smooth mix=Off,search,type:crystal,look,look,look,result:0,look,look,look,look,seek:0.9,${radio_looks%,},rest:2,look" 24 \
    '| itag 251 | fade 0' 'mix joined at once' '| qi 1 of 3'
sed -n '/^mix joined /,$p' "$T/log" | grep -q '^stream ' && { echo "FAILED, run $n: Autoplay's pick wasn't joined on as it was readied"; grep -E "^(play|stream|mix)" "$T/log"; exit 1; }
rm -rf "$T/p" && mv "$T/p.all" "$T/p"
# Repeat a part (the song playing's ⋯): Start where the song is, End two seconds on — that bit plays over and over (back
# to its Start at least once, never on past its End); then it's stopped
go "search,type:crystal,look,look,look,result:0,look,look,look,look,part,seek:0.5,partstart,look,look,look,look,look,partend,$(printf 'look,%.0s' $(seq 1 12))part,look" 15 \
    'said Tap Start, then End, to mark the part' 'said Repeating 00:5' 'said Repeating the part: off'
awk -F'|' '/^do partend/ { on = 1 } /^do part / { on = 0 } on && /^do look/ { split($3, x, " "); t = x[2] + 0; if (t > 53.5) bad = 1; if (t < last) back = 1; last = t } END { exit !(back && !bad) }' "$T/log" || { echo "FAILED, run $n: the part didn't play over and over"; grep -E "^do (look|part)" "$T/log"; exit 1; }
# a song that won't play, the only one in its list (the internet down: every request answered "not here"): tried again
# by itself from where it was once 10 s are over, said so — and failing again, in 20 s. (A profile of its own, with
# that one song played before: the runs' own one is put back after. Instant start off: its first quarter of a minute,
# kept from then, would play first)
mv "$T/p" "$T/p.all"
go "set:Instant start=Off,search,type:crystal,look,look,look,result:0,look" 4.5 'play Crystal Clear' 'title Crystal Clear — NetherFlow'
NET0=$NET NET="$NET/down"
go "recent:0,$(printf 'look,%.0s' $(seq 1 30))look" 13.5 "status ◌ it wouldn't load: trying again in 10 s" "status ◌ it wouldn't load: trying again in 20 s"
[ "$(grep -c 'trying again in 10 s' "$T/log")" -ge 20 ] || { echo "FAILED, run $n: the song was tried again before its 10 s were over"; grep -E "^(play|stream|failed|   status)" "$T/log"; exit 1; }
NET=$NET0
rm -rf "$T/p" && mv "$T/p.all" "$T/p"
