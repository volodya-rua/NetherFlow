# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- playback's fixes: Repeat One and Play at a song's end, Next past stalled streams, seeks, talk in order ----------
# Read in by smoke.sh (its go, $T and $NET, the stand-in for the internet started), with the stand-in's own podcasts
# (tests/standin_playfix.py). These runs in a profile of their own: the Repeat, Shuffle and Autoplay they press aren't
# seen by the runs after them.
[ -d "$T/p" ] && mv "$T/p" "$T/p-before-playfix"
L=$(printf ',look%.0s' $(seq 10)) # (ten of them: 4 s)
# (the last press's line: the song's time then, and whether it played)
last_t() { grep '^do ' "$T/log" | tail -1 | sed -E 's/.*\| t ([0-9.]+) \/.*/\1/'; }
last_playing() { grep '^do ' "$T/log" | tail -1 | grep -q '| playing true |'; }
# (the episode playing, where the log last said it was)
last_at() { grep -F "   episode \"$1\"" "$T/log" | tail -1 | sed -E 's/.* \| at ([0-9.]+) .*/\1/'; }
within() { awk -v t="$1" -v a="$2" -v b="$3" 'BEGIN { exit !(t >= a && t <= b) }'; }

# Repeat One, the song sought to its last second: at its end it plays again from its start — once, its clock moving
go "repeat,repeat,seek:0.96$L" 6.5 'ended Crystal clear'
ends=$(grep -c '^ended ' "$T/log")
t=$(last_t)
[ "$ends" = 1 ] && last_playing && within "$t" 1.5 4.5 || { echo "FAILED, run $n: Repeat One's song ended $ends times, and was at ${t:-nothing} s"; grep -E "^(do |ended|err)" "$T/log" | tail -14; exit 1; }
go "repeat" 1.5 # (Repeat off again)

# Next on the list's last song (Repeat and Autoplay off): it pauses, as the button shows — its clock stays (it once
# played on to its end under a Play button)
go "set:Autoplay=Off,next,next,next,next,next,next,next,look,look,next$L" 8 'qi 7 of 8'
t0=$(grep '^do next' "$T/log" | tail -1 | sed -E 's/.*\| t ([0-9.]+) \/.*/\1/')
t=$(last_t)
! last_playing && within "$t" "$t0" "$(awk -v a="$t0" 'BEGIN { print a + 0.5 }')" || { echo "FAILED, run $n: Next on the last song left it at ${t:-nothing} s (pressed at ${t0:-nothing} s)"; grep -E "^(do |ended)" "$T/log" | tail -6; exit 1; }

# an episode whose sound ends before its header says (a VBR MP3: its header's 100 s, its sound 33), the only one in its
# list: sought near its end, it ends there; Play then plays it again from its start — the engine said it ended, though
# the clock is far from the length
go "set:Autoplay=Off,podcasts,look,showfind:playfix,look,look,showfound:1,look,look,showep:0,look,look,seek:0.32$L,play$L" 15 'ended Episode 1: Ends short'
at=$(last_at "Episode 1: Ends short")
last_playing && within "$at" 1 8 || { echo "FAILED, run $n: Play at the episode's end left it at ${at:-nothing} s"; grep -E "^(do |ended|err)" "$T/log" | tail -14; exit 1; }

# Next pressed twice on episodes whose host stalls (25 s): the third plays at once — the engine isn't left waiting on
# the stalled ones (their requests at the app's door cut), and nothing they say comes as the third's error
go "set:Autoplay=Off,podcasts,look,showfind:playfix,look,look,showfound:0,look,look,showep:1,next,next$L" 10 'do next -> Episode 2: Plays'
at=$(last_at "Episode 2: Plays")
within "$at" 2 6 && ! grep -qE '^(err|ended)' "$T/log" || { echo "FAILED, run $n: past the stalled episodes, the third was at ${at:-nothing} s"; grep -E "^(do |   status|err|ended)" "$T/log" | tail -14; exit 1; }

# seeks pressed one after another (the timeline dragged) while the first is fetched from a slow host: only the last of
# the rest is fetched after it — two ranges asked from past the start, not four — and the song plays on from there
rm -f "$T/playfix-ranges.log"
go "set:Autoplay=Off,podcasts,look,showfind:playfix,look,look,showfound:0,look,look,showep:0,look,look,seek:0.5,seek:0.6,seek:0.7,seek:0.8$L" 13 'episode "Episode 5: Seeks"'
asked=$(grep -c '^/seeks/5.mp3 bytes=[1-9]' "$T/playfix-ranges.log")
from=$(grep '^/seeks/5.mp3 bytes=[1-9]' "$T/playfix-ranges.log" | tail -1 | sed -E 's/.*bytes=([0-9]+)-.*/\1/')
at=$(last_at "Episode 5: Seeks")
[ "$asked" = 2 ] && [ "${from:-0}" -ge 600000 ] && within "$at" 80.5 86 || { echo "FAILED, run $n: the seeks asked $asked ranges (the last from ${from:-nothing}), and it was at ${at:-nothing} s"; cat "$T/playfix-ranges.log"; exit 1; }

# an audiobook's or a podcast's episodes with Shuffle on: in their order still, Next the one after
go "shuffle,podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showep:0,look,next,look,next,look" 8 \
    'do showep:0 -> Episode 12: Endings' 'do next -> Episode 11: Last orders' 'do next -> Episode 10: Echoes'

rm -rf "$T/p"
[ -d "$T/p-before-playfix" ] && mv "$T/p-before-playfix" "$T/p"
