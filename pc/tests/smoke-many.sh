# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# An imported list's songs found on YouTube Music (bridge/many.rs) under YouTube's ceiling (net.rs), read in by smoke.sh:
# lists of 263 and 129 songs of the stand-in's catalogue (tests/standin_many.py), 20 of them not there. How many are
# found with an hour's 200 requests (the app's own ceiling is higher: MANY_HOUR), never one more, the lists imported
# again and the app started again; all of them once the hour is over; and YouTube refusing half-way. In profiles of
# their own.
# The guard lets ten times as many a minute through here as it does; MANY_PACE=60 MANY_HOUR=260: as the app does it, by
# hand (the first part alone, five minutes): all of them
MANY_T=$T
trap 'kill $STANDIN 2>/dev/null; rm -rf "$MANY_T"' EXIT
export NETHERFLOW_YT_MINUTE=${MANY_PACE:-600} NETHERFLOW_YT_HOUR=${MANY_HOUR:-200}
FIRST=https://open.spotify.com/playlist/firsthome0000000000000
SECOND=https://open.spotify.com/playlist/secondhome000000000000
looks() { printf 'look,%.0s' $(seq 1 "$1"); }
asked() { grep -cE '^(GET|POST) (www|music)\.youtube\.com/' "$MANY_T/net.log"; } # (all YouTube was asked, whatever for)
fail() { echo "FAILED, run $n: $1"; grep -E "^   bridge|^do import" "$T/log" | uniq | tail -n 20; exit 1; }
# in_place <how many at least, or all> <list> …: each song in its place in its list, under the very upload the stand-in
# has of it, or waiting as it was; "all": none waiting but those not there
in_place() {
    python - "$T/p/store.json" "$@" <<'PY' || fail "the songs aren't as they should be"
import json, sys
sys.path.insert(0, "tests")
import standin_many as m
lists = {p["name"]: [str(t["trackId"]) for t in p["tracks"]] for p in json.load(open(sys.argv[1], encoding="utf-8"))["netherflow.library"]["playlists"]}
least, found, bad = sys.argv[2], 0, []
for name in sys.argv[3:]:
    want, have = m.home(name), lists[name]
    for s, i in zip(want, have):
        there = m.there(int(s[4][4:]))
        found += i == "yt:" + s[4]
        if not (there and i == "yt:" + s[4] or i.startswith("q:") and not (there and least == "all")):
            bad.append((name, s[0], i))
    if len(want) != len(have):
        bad.append((name, len(want), len(have)))
print("%s: %d found, %d not as they should be %s" % (" and ".join(sys.argv[3:]), found, len(bad), bad[:3] or ""))
sys.exit(bool(bad) or least != "all" and found < int(least))
PY
}
# the lookups of a run (many.log): how many of each kind, in how long; nothing asked for twice
told() {
    python - "$MANY_T/many.log" <<'PY' || fail "something was asked for twice"
import collections, sys
l = [x.split(" ", 2) for x in open(sys.argv[1], encoding="utf-8").read().splitlines()]
kinds, twice = collections.Counter(x[1] for x in l), [k for k, n in collections.Counter((x[1], x[2]) for x in l).items() if n > 1]
print("%d lookups in %.0f s: %s" % (len(l), float(l[-1][0]) - float(l[0][0]), ", ".join("%s %d" % k for k in kinds.most_common())))
sys.exit(bool(twice) and str(twice[:5]))
PY
}

# both lists imported: most of their songs found with the 200 requests
T=$MANY_T/many
mkdir -p "$T"
rm -f "$MANY_T/net.log" "$MANY_T/many.log"
if [ -n "$MANY_PACE" ]; then secs=172; else secs=48; fi
go "import:$FIRST,look,look,look,import:$SECOND,$(looks $((secs * 5 / 2 - 14)))" $secs 'bridge import "First home" | 263 songs | from Spotify' 'bridge import "Second home" | 129 songs | from Spotify'
told
[ -n "$MANY_PACE" ] && go "look,importauto,$(looks 250)" 105
if [ "${MANY_HOUR:-200}" -ge 260 ]; then in_place all "First home" "Second home"; else in_place 320 "First home" "Second home"; fi
echo "YouTube was asked $(asked) times"
[ "$(asked)" -le "${MANY_HOUR:-200}" ] || fail "YouTube was asked $(asked) times within the hour"
[ -n "$MANY_PACE" ] && { unset NETHERFLOW_YT_MINUTE NETHERFLOW_YT_HOUR; T=$MANY_T; return 0; }
# started again, the same lists imported again: nothing new in them, and YouTube not asked once more
go "look,importauto,import:$FIRST,look,look,look,import:$SECOND,$(looks 15)" 12 'bridge said First home: nothing new in it' 'bridge said Second home: nothing new in it' 'lists ["First home (263)", "Second home (129)"]'
[ "$(asked)" -le 200 ] || fail "YouTube was asked $(asked) times within the hour, the lists imported again"
in_place 320 "First home" "Second home"
# (what someone looks for and plays goes on all the same)
go "find:crystal,look,look,look,result:0,look,look,look,look,look" 5.5 'stream Crystal Clear | vid00001001'
# the hour over (its ceiling put up): all of them looked up, those not there left as they are
rm -f "$MANY_T/many.log"
NETHERFLOW_YT_HOUR=900 go "look,importauto,$(looks 60)" 28 '| waiting 0 |'
told
in_place all "First home" "Second home"
# (and started again: nothing more to look up)
rm -f "$MANY_T/many.log"
NETHERFLOW_YT_HOUR=900 go "look,importauto,$(looks 8)" 5.5
[ -f "$MANY_T/many.log" ] && fail "$(wc -l < "$MANY_T/many.log") lookups more, everything looked up"
# YouTube refuses half-way: none for a while (4 s here, ten minutes really), then one at a time (every half second here,
# every 30 s really), then as before till all are in
T=$MANY_T/many-no
mkdir -p "$T"
rm -f "$MANY_T/net.log" "$MANY_T/many.log"
echo "35 3" > "$MANY_T/yt-most"
NETHERFLOW_YT_REST=4 NETHERFLOW_SLOW_GAP=0.5 go "import:$SECOND,$(looks 140)" 60 'bridge import "Second home" | 129 songs | from Spotify' '| waiting 0 |'
rm -f "$MANY_T/yt-most"
told
in_place all "Second home"
python - "$MANY_T/many.log" <<'PY' || fail "the lookups after a refusal weren't as they should be"
import sys
t = [float(x.split()[0]) for x in open(sys.argv[1], encoding="utf-8")]
gaps = [b - a for a, b in zip(t, t[1:])]
at = next((i for i, g in enumerate(gaps) if g > 3.5), 0)  # (the rest: the first long time without one — a busy PC can make another)
slow = [g for g, when in zip(gaps[at + 1:], t[at + 1:]) if when - t[at + 1] < 20]
print("refused after %d: none for %.1f s, then %d in 20 s, none sooner than %.2f s after the last, then %d more" % (at + 1, gaps[at], len(slow), min(slow), len(t) - at - 1 - len(slow)))
sys.exit(not (3.5 < gaps[at] < 9 and min(slow) > 0.4))
PY
unset NETHERFLOW_YT_MINUTE NETHERFLOW_YT_HOUR
T=$MANY_T
