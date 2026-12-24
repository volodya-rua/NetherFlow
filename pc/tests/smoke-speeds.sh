# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- a podcast's speed, and .opus files (the sound engine: sound/src/dsp.rs's Stretch, sound/src/opus.rs) ----------
# Read in by smoke.sh (its go, $T and $NET, the stand-in for the internet started). These runs in a profile of their
# own: the speed they leave kept isn't seen by the runs after them.
[ -d "$T/p" ] && mv "$T/p" "$T/p-before-speeds"

# (presses are 0.4 s apart: the time shown <k> presses after the last <press>; how many presses after it till <song> played)
shown_at() { awk -v m="^do $1" -v k="$2" '/^do / { d[++n] = $0; if ($0 ~ m) last = n } END { s = d[last + k]; sub(/.*\| t /, "", s); sub(/ \/.*/, "", s); print s }' "$T/log"; }
presses_till() { awk -v m="^do $1" -v s="-> $2 |" '/^do / { d[++n] = $0; if ($0 ~ m) last = n } END { for (i = last; i <= n; i++) if (index(d[i], s)) { print i - last; exit } }' "$T/log"; }
L=$(printf ',look%.0s' $(seq 22))

# Speed pressed twice on a show's page (1.25×, then 1.5×), then its newest episode played and sought to 90 s of its 100:
# the time shown runs 1.5 s a second (96 s four seconds on, not 94), and it ends 6.7 s on, not 10 — the next episode
# then, at 1.5× too
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showspeed,showspeed,look,showep:0,look,look,seek:0.9$L" 15.5 \
    'status ◆ podcast | 1.5× | from Some(Podcasts)' 'play Episode 11: Last orders'
ends=$(presses_till seek: "Episode 11: Last orders")
[ "${ends:-0}" -ge 16 ] && [ "$ends" -le 18 ] || { echo "FAILED, run $n: at 1.5× the episode's last 10 s took ${ends:-over 22} presses, not 17 (6.7 s)"; grep -E "^(do |   status)" "$T/log" | tail -30; exit 1; }
at=$(shown_at seek: 10)
awk -v t="$at" 'BEGIN { exit !(t >= 95.4 && t <= 96.6) }' || { echo "FAILED, run $n: 4 s after the seek to 90 s the time shown was $at, not 96"; exit 1; }
# (started again: 1.5× kept) another episode, then Speed pressed on round — 1.75×, 2×, 0.8×, 1× — said as it goes; at
# 1× again its time runs a second a second
go "podcasts,showfind:made-up,look,look,showfound:0,look,look,showep:2,look,look,showspeed,showspeed,showspeed,showspeed$L" 14 \
    'status ◆ podcast | 1.5× | from Some(Podcasts)' 'status ◆ podcast | 1.75× | from Some(Podcasts)' 'status ◆ podcast | 2× | from Some(Podcasts)' \
    'status ◆ podcast | 0.8× | from Some(Podcasts)' 'status ◆ podcast | from Some(Podcasts)'
from=$(shown_at showspeed 0)
at=$(shown_at showspeed 10)
awk -v a="$from" -v b="$at" 'BEGIN { exit !(b - a >= 3.6 && b - a <= 4.4) }' || { echo "FAILED, run $n: at 1× again the time shown went from $from to $at in 4 s"; exit 1; }
rm -rf "$T/p"
[ -d "$T/p-before-speeds" ] && mv "$T/p-before-speeds" "$T/p"

# an .opus file opened from the command line (tests/tune.opus: half a second of silence, then two tones, 6 s in all —
# made by ffmpeg, nobody's song): Symphonia reads its Ogg, Windows' own Opus decoder its sound — it plays, its clock
# moving; sought to 3/4
net_sp="$NET"
NET="$NET $(cygpath -m "$PWD/tests/tune.opus" 2>/dev/null || echo "$PWD/tests/tune.opus")"
go "look,look,look,look,seek:0.75,look,look,look" 4.5 'do look -> tune | playing true | t 1.' 'do seek:0.75 -> tune | playing true | t 4.5 / 6.0' 'do look -> tune | playing true | t 5.'
NET="$net_sp"
! grep -q '^err' "$T/log" || { echo "FAILED, run $n: the .opus file didn't play"; grep '^err' "$T/log"; exit 1; }
