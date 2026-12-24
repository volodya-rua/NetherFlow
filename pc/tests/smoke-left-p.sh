# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The left-p part's runs (an animated PNG playing in the Pictures background; Sync everywhere's run a second after the
# connection comes back; the player's stage while talk plays), read in by smoke.sh: they use its $T, $NET, $EXE and the
# stand-in it started (the relay: standin_sync.py's; the shows: standin_shows.py's). Each run in a profile of its own
# (lpgo): what one keeps isn't seen by the others — but by the restart's.
LEFTP_T=$T
T=$LEFTP_T/left-p
mkdir -p "$T"
LP=$(cygpath -m "$PWD/tests" 2>/dev/null || echo "$PWD/tests")
NETLOG=$LEFTP_T/net.log # (each question the stand-in was asked)

# lpgo <profile> <presses> <seconds> <what the log must say>…: as go, in a profile folder of its own ($T/<profile>)
lpgo() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do |   (pictures|sync|lyrics|page) )" "$T/log" | tail -n 30; exit 1; }
    done
    echo "ok $n: $acts"
}
lpfail() { echo "FAILED, run $n: $1"; exit 1; }
# looks <n>: n looks in a row (one every 0.4 s)
lplooks() { local s=look i; for ((i = 1; i < $1; i++)); do s="$s,look"; done; echo "$s"; }
relay_gets() { grep -c "^GET netherflow-relay.netherflow.workers.dev/l/" "$NETLOG" 2>/dev/null; }

# Your pictures: an animated PNG (tests/pic-moving.png: 5 frames, 0.05–0.3 s each, played twice) moves — its frames in
# turn at their own times, blended and cleared as a browser does (the unit test's), then its last frame for good
lpgo apng "moods,set:Background=Pictures,look,pictures:$LP/pic-moving.png,$(lplooks 8)" 6 'frames 5 of 12x8 plays 2 | frame'
[ "$(grep -o "frames 5 of 12x8 plays 2 | frame [0-9]*" "$T/log" | sort -u | wc -l)" -ge 2 ] || lpfail "the animated PNG stood at one frame"
grep -o "plays 2 | frame [0-9]*" "$T/log" | tail -n 1 | grep -qx "plays 2 | frame 4" || lpfail "played twice, the animated PNG didn't stay on its last frame"

# Sync everywhere turned on (its copy put at the stand-in relay); started again — its start's run, then the connection
# back (as the system would say it: here the tests' online): a run a second later, the relay asked again. With no word
# of it, the start's run alone — the next would be five minutes on
CODE_P=PARTPXYZ23456789
lpgo sync "newlist:Road songs,addall:0,sync:on=$CODE_P,$(lplooks 6)" 4.6 'sync PART-PXYZ-2345-6789 | busy false | synced true | ver 1 | runs 1 | say -'
rm -f "$NETLOG"
lpgo sync "$(lplooks 12),online,$(lplooks 6)" 8.4 'sync PART-PXYZ-2345-6789 | busy false | synced true | ver 1 | runs 2 | say -'
[ "$(relay_gets)" = 2 ] || lpfail "the connection back: the relay asked $(relay_gets) times, not twice"
rm -f "$NETLOG"
lpgo sync "$(lplooks 19)" 8.4 'sync PART-PXYZ-2345-6789 | busy false | synced true | ver 1 | runs 1 | say -'
! grep -qF "| runs 2 |" "$T/log" || lpfail "a second run with no coming back"
[ "$(relay_gets)" = 1 ] || lpfail "no coming back: the relay asked $(relay_gets) times, not once"

# The player's stage while a podcast's episode plays (the page's epStage): what it is and whose, its name large, what
# it's about — and no lyrics looked for it, as the page's playEpisode; a concert's song: its band, where and when, and
# the Archive's credit
rm -f "$NETLOG"
lpgo ep "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showep:0,$(lplooks 6)" 7.5 \
    'episode Episode 12: Endings | podcast |' 'page None' \
    'lyrics Episode 12: Endings | shows episode | Podcast | Made-up show | What happens in episode 12 & why it matters. |'
! grep -E "lrclib\.net|music\.163\.com|lyrics\.kugou\.com|amll-ttml-db" "$NETLOG" | grep -qi "ending" || lpfail "lyrics were looked for an episode"
lpgo live "concerts,look,showfind:stand-ins,look,look,showfound:0,look,look,showgo,$(lplooks 6)" 7.5 \
    'lyrics Opening Jam | shows episode | Live | The Stand-ins | Pretend Hall | Nowhere, NY | 2001-06-15 | from the Internet Archive Live Music Archive |'
T=$LEFTP_T
