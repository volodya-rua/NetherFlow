# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Your stats (stats.rs) ----------
# In profiles of their own (the runs above count their own listening in theirs). Read in by smoke.sh: it uses $EXE, $T,
# $NET and n from there.
# stats_go <profile> <presses> <seconds> <what the log must say>…
stats_go() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|   page|   stats)" "$T/log"; exit 1; }
    done
    echo "ok $n: $acts"
}
# nothing played yet: the page says so
stats_go st0 "pause,stats,look" 2.5 'page Some(Stats)' 'stats month 0 min | plays 0 | days 0 | streak 0 | top - | artists 0 | top artist - | genres 0 | card -'
# three songs listened to — 60, 45 and 30 s, each a play at its 30th second (statslisten: the tests' own, counted at
# once) — then paused: the library's card says this month's minutes; pressed, it opens the page
stats_go st "statslisten:60,next,statslisten:45,next,next,next,next,next,statslisten:30,pause,library,look,click:799:720,look" 6.6 \
    'stats month 2 min | plays 3 | days 1 | streak 1 | top Crystal clear | artists 4 | top artist The Testers | genres 0 | card -' 'page Some(Stats)'
# (started again: all of it kept) each period; the card saved — in the profile's folder in a test, never in Pictures;
# a top song pressed: the top ten play from it, the page closes
stats_go st "pause,stats,look,statsperiod:year,look,statsperiod:all,statscard,look,look,look,statsplay:1,look" 5.8 \
    'stats month 2 min | plays 3 | days 1 | streak 1 | top Crystal clear | artists 4' 'stats year 2 min | plays 3' 'stats all 2 min | plays 3' \
    'said Saved to ' 'netherflow-stats-all.png' 'do statsplay:1 -> नया गीत | playing true' 'page None'
# the card: a picture, 1080 x 1920
python -I - "$T/st/netherflow-stats-all.png" <<'EOF' || { echo "FAILED: the card isn't a picture 1080 x 1920"; exit 1; }
import struct, sys
b = open(sys.argv[1], 'rb').read(24)
sys.exit(0 if b[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack('>II', b[16:24]) == (1080, 1920) else 1)
EOF
echo "ok: the card, a picture 1080 x 1920"
