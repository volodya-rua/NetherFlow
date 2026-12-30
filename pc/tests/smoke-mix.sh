# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Smooth mix, every way the next song comes (radio.rs): read in by smoke.sh — its go, $T, $NET and the stand-in for the
# internet. A playlist of found songs, played near its first song's end: the next one (the list's, a shuffled list's, Up
# next's) is readied, begun while the first still sounds, and the two cross for seconds before the app moves on. (A
# profile of its own, Smooth mix on by itself: the runs' own one put back after)
mx_looks=$(printf 'look,%.0s' $(seq 1 40)) # (the hand-over comes as the song going out ends: looks on past it)
mx_list="search,type:crystal,look,look,look,result:0,look,look,newlist:Mix,key:Enter,look,addto:0,result:1,look,look,addto:0,result:2,look,look,addto:0,look,list:0,look"
# mx_overlap <the song going out>: the mix begun with it still playing, crossed for 3 s or more, and the next only taken
# over after that — the log's own words
mx_overlap() {
    local len
    len=$(grep '^mix begins ' "$T/log" | sed -E 's/.*\| for ([0-9.]+) s \|.*/\1/')
    awk -v l="$len" 'BEGIN { exit !(l + 0 >= 3) }' || { echo "FAILED, run $n: the songs crossed for ${len:-no} seconds"; grep -E "^(play|stream|mix)" "$T/log"; exit 1; }
    sed -n '/^mix begins /,/^play /p' "$T/log" | grep -q "^do look -> $1 | playing true" || { echo "FAILED, run $n: $1 wasn't still playing as the next began"; grep -E "^(play|mix|do look)" "$T/log" | tail -40; exit 1; }
    sed -n '/^mix begins /,$p' "$T/log" | grep -q '^stream ' && { echo "FAILED, run $n: the next was asked for again, not taken over as it was"; exit 1; }
    # (the engine's own clock: the song coming in had been sounding for half the cross by the hand-over — not started then)
    local in at
    in=$(grep '^mix begins ' "$T/log" | sed -E 's/^mix begins ([^|]*) \|.*/\1/')
    at=$(sed -n '/^mix begins /,$p' "$T/log" | sed -n "/^play $in |/,\$p" | grep -m1 "^do look -> $in | playing true" | sed -E 's/.*\| t ([0-9.]+) \/.*/\1/')
    awk -v t="$at" -v l="$len" 'BEGIN { exit !(t != "" && t + 0 >= l / 2 - 0.5) }' || { echo "FAILED, run $n: $in was at ${at:-nothing} s as it took over, not ${len}/2 into it"; grep -E "^(play|mix|do look)" "$T/log" | tail -40; exit 1; }
    # (the song going out's timeline, as every timeline style and its time show it: on through the mix, never back, never
    # a jump, and full the moment the next takes over — radio.rs's mix_shown)
    local tl tr
    tl=$(grep -m1 '^mix hands over ' "$T/log")
    # (frame by frame, the app's own words: full at the change, never more than half a second on in a step, never back)
    echo "$tl" | awk -F' [|] ' '{ split($2, a, " "); split($3, b, " "); split($4, c, " "); exit !(a[2] >= 0.999 && b[3] < 0.5 && c[2] < 0.01) }' || { echo "FAILED, run $n: the timeline going out wasn't full and smooth at the change: ${tl:-no hand-over}"; grep -E "^(mix|ended|play)" "$T/log" | tail -20; exit 1; }
    # (and as the looks through the mix saw it: its fraction at each, never back)
    tr=$(sed -n '/^mix begins /,/^mix hands over /p' "$T/log" | grep "^do look -> $1 |" | sed -E 's/.*\| t ([0-9.]+) \/ ([0-9.]+) .*/\1 \2/' | awk '{ printf "%.3f ", $1 / $2; if (NR > 1 && $1 < p) bad = 1; p = $1 } END { exit bad || !NR }') || { echo "FAILED, run $n: the timeline going out went back through the mix: $tr"; exit 1; }
    # (the next song's lyrics found ahead — lyrics.rs's lyrics_ahead —, in before the hand-over, and shown with its name:
    # in the same frame as its "play", no act between)
    # (a song saved with its lyrics has them without asking: nothing asked ahead)
    # (mx_overlap <song> rest: YouTube Music not asked for them ahead, in its rest — a first answer will do)
    local ly="known without asking" how='ready'
    [ -n "$2" ] && how='ready|first answer'
    if grep -q "^lyrics ahead asked $in" "$T/log"; then
        sed -n '1,/^mix hands over /p' "$T/log" | grep -q "^lyrics ahead ready $in |" || [ -n "$2" ] || { echo "FAILED, run $n: $in's lyrics weren't in before the hand-over"; grep -E "^(lyrics ahead|mix|play)" "$T/log"; exit 1; }
        ly=$(sed -n "/^lyrics ahead shown $in |/,/^play $in |/p" "$T/log")
        echo "$ly" | head -1 | grep -qE "\\| ($how) \\|" && echo "$ly" | tail -1 | grep -q "^play $in |" && ! echo "$ly" | grep -q '^do ' || { echo "FAILED, run $n: $in's lyrics didn't change with its name: ${ly:-no lyrics ahead shown}"; exit 1; }
    fi
    # (Windows' media box: the app's timeline through the mix — on, never back, full at the change, then its own player's)
    local mb
    mb=$(sed -n '/^mix begins /,/^play /p' "$T/log" | grep '^media box | [0-9]' | sed -E 's/^media box \| ([0-9.]+) \/ ([0-9.]+)/\1 \2/' | awk '{ if (NR > 1 && $1 < p - 0.01) bad = 1; p = $1; d = $2; n++ } END { printf "%d told, last %.2f / %.2f", n, p, d; exit bad || !n || p < d - 0.01 }') || { echo "FAILED, run $n: the media box went back or wasn't full at the change: $mb"; exit 1; }
    sed -n '/^mix hands over /,$p' "$T/log" | grep -q "^media box | its player's own time" || { echo "FAILED, run $n: the media box wasn't given back its player's time"; exit 1; }
    echo "   crossed for $len s ($in at $at s as it took over) | ${tl#mix hands over | } | through the mix: $tr | lyrics: $(echo "$ly" | head -1) | media box: $mb"
}
mv "$T/p" "$T/p.all"
# the list's next song
go "$mx_list,playall,look,look,look,look,seek:0.88,${mx_looks%,}" 38 'mix readied Crystal Garden | itag 251 | fade 8' 'mix begins Crystal Garden' 'play Crystal Garden' 'mix done'
mx_overlap "Crystal Clear"
# Up next: the song put there comes next, mixed in the same way
rm -rf "$T/p"; go "$mx_list,playall,look,look,look,upnext:2,look,look,seek:0.88,${mx_looks%,}" 34 'mix readied Crystal Tide | itag 251 | fade 8' 'mix begins Crystal Tide' 'play Crystal Tide' 'mix done'
mx_overlap "Crystal Clear"
# a shuffled list: the song shuffle comes to next
rm -rf "$T/p"; go "$mx_list,shufflelist,look,look,look,look,seek:0.88,${mx_looks%,}" 34 'mix readied ' '| fade 8' 'mix begins ' 'mix done'
mx_out=$(grep '^do shufflelist -> ' "$T/log" | sed -E 's/^do shufflelist -> ([^|]*) \|.*/\1/')
mx_in=$(grep '^mix begins ' "$T/log" | sed -E 's/^mix begins ([^|]*) \|.*/\1/')
[ -n "$mx_in" ] && [ "$mx_in" != "$mx_out" ] && grep -q "^play $mx_in |" "$T/log" || { echo "FAILED, run $n: the shuffled next wasn't the one mixed in"; grep -E "^(play|mix)" "$T/log"; exit 1; }
mx_overlap "$mx_out"
# a shuffled list's last song, Repeat all: the next go round's first song, drawn ahead, mixed in
rm -rf "$T/p"; go "$mx_list,shufflelist,look,repeat,look,look,next,look,look,look,next,look,look,look,look,seek:0.88,${mx_looks%,}" 38 'mix readied ' 'mix begins ' 'mix done'
mx_out=$(grep '^do next -> ' "$T/log" | tail -1 | sed -E 's/^do next -> ([^|]*) \|.*/\1/')
mx_overlap "$mx_out"
# the next one come late (5 s left as it's readied, its scans not in): still crossed, over what's left
rm -rf "$T/p"; go "$mx_list,playall,look,look,look,seek:0.955,${mx_looks%,}" 30 'mix readied Crystal Garden | itag 251 | fade 8' 'mix begins Crystal Garden' 'play Crystal Garden' 'mix done'
grep -q '^mix joined at once' "$T/log" && { echo "FAILED, run $n: the late next was cut in, not crossed"; exit 1; }
mx_left=$(grep '^mix begins ' "$T/log" | sed -E 's/.*\| ([0-9.]+) s left \|.*/\1/'); mx_len=$(grep '^mix begins ' "$T/log" | sed -E 's/.*\| for ([0-9.]+) s \|.*/\1/')
awk -v a="$mx_left" -v l="$mx_len" 'BEGIN { exit !(a != "" && l + 0 <= a + 0) }' || { echo "FAILED, run $n: the late cross ($mx_len s) was longer than what was left ($mx_left s)"; exit 1; }
mx_overlap "Crystal Clear"
# saved on this PC: the two songs saved, then played from their files — mixed all the same
rm -rf "$T/p"; go "search,type:crystal,look,look,look,save:0,save:1,$(printf 'look,%.0s' $(seq 1 10))${mx_list#search,type:crystal,look,look,look,},playall,look,look,look,look,seek:0.88,${mx_looks%,}" 40 'mix readied Crystal Garden | itag 0 | fade 8' 'mix begins Crystal Garden' 'play Crystal Garden' 'mix done'
mx_overlap "Crystal Clear"
# paused halfway through the mix: the mix let go, the song going out paused where its timeline shows — never back
rm -rf "$T/p"; go "$mx_list,playall,look,look,look,look,seek:0.88,$(printf 'look,%.0s' $(seq 1 24))pause,$(printf 'look,%.0s' $(seq 1 8))look" 30 'mix begins Crystal Garden' 'mix dropped: paused or moved'
sed -n '/^do seek:0.88/,$p' "$T/log" | grep -q '^play Crystal Garden' && { echo "FAILED, run $n: paused mid-mix, yet the next took over"; exit 1; }
mx_tr=$(sed -n '/^do seek:0.88/,$p' "$T/log" | grep '^do look -> Crystal Clear |' | sed -E 's/.*\| t ([0-9.]+) \/.*/\1/' | awk '{ printf "%s ", $1; if (NR > 1 && $1 < p) bad = 1; p = $1 } END { exit bad || !NR }') || { echo "FAILED, run $n: paused mid-mix, its timeline went back: $mx_tr"; exit 1; }
echo "   paused mid-mix: $(sed -n '/^do pause/,$p' "$T/log" | grep -m1 '^do look' | sed -E 's/.*(playing [a-z]+ \| t [0-9.]+ \/ [0-9.]+).*/\1/')"
# another song told to play next while the next is already heard: the mix let go, the song going out plays to its end — its timeline
# never back —, then the one told; the one that was fading in never takes over
rm -rf "$T/p"; go "$mx_list,playall,look,look,look,look,seek:0.88,$(printf 'look,%.0s' $(seq 1 20))upnext:2,${mx_looks%,}" 40 'mix begins Crystal Garden' 'mix dropped: the queue changed'
mx_tr=$(sed -n '/^do seek:0.88/,$p' "$T/log" | grep -m1 '^play ')
[ -n "$mx_tr" ] && ! echo "$mx_tr" | grep -q '^play Crystal Garden' || { echo "FAILED, run $n: told another next mid-mix, yet: ${mx_tr:-nothing played after}"; exit 1; }
sed -n '/^do seek:0.88/,/^play /p' "$T/log" | grep '^do look -> Crystal Clear |' | sed -E 's/.*\| t ([0-9.]+) \/.*/\1/' | awk '{ if (NR > 1 && $1 < p) bad = 1; p = $1 } END { exit bad || !NR || p < 97 }' || { echo "FAILED, run $n: told another next mid-mix, the song going out went back or was cut"; exit 1; }
echo "   another next told mid-mix: $mx_tr" | cut -c1-120
# YouTube resting after a refusal of a while ago (kept from the run before), though it answers what's asked: the next isn't looked for
# 45 s ahead, but once, as this one's about to end — 20 s —, and the two still cross; Autoplay's next the same way
mx_rest() { # mx_rest: the profile's YouTube rest, ten minutes from now
    python - "$T/p/store.json" <<'PY'
import json, sys, time
p = sys.argv[1]; s = json.load(open(p, encoding="utf-8")); now = int(time.time())
s["netherflow.ytpace"] = {"asked": [], "took": 0, "until": now + 600, "last": now - 60, "times": 1}
json.dump(s, open(p, "w", encoding="utf-8"))
PY
}
mx_late() { # mx_late <the song going out>: its next readied with 20 s of it left, not looked for before
    local at
    grep -q "^mix next wouldn't load" "$T/log" && { echo "FAILED, run $n: in YouTube's rest the next was looked for early"; grep -E "^(mix|radio)" "$T/log"; exit 1; }
    at=$(sed '/^mix readied /q' "$T/log" | grep "^do look -> $1 |" | tail -1 | sed -E 's/.*\| t ([0-9.]+) \/.*/\1/')
    awk -v t="$at" 'BEGIN { exit !(t != "" && t + 0 >= 79 && t + 0 < 90) }' || { echo "FAILED, run $n: in YouTube's rest $1's next was readied at ${at:-no} s of its 100"; grep -E "^(play|stream|mix|radio|do look)" "$T/log" | tail -40; exit 1; }
}
rm -rf "$T/p"; go "$mx_list" 9 'play Crystal Clear'
mx_rest; go "look,list:0,look,playall,look,look,look,look,seek:0.75,rest:4,$mx_looks${mx_looks:0:120}look" 38 \
    'mix readied Crystal Garden | itag 251 | fade 8' 'mix begins Crystal Garden' 'play Crystal Garden' 'mix done'
mx_late "Crystal Clear"; mx_overlap "Crystal Clear" rest
rm -rf "$T/p"; go "look,set:Autoplay=Off" 2
mx_rest; go "look,set:Autoplay=On,search,type:crystal,look,look,look,look,result:0,look,look,look,look,seek:0.75,rest:4,$mx_looks${mx_looks:0:120}look" 38 \
    'radio none yet | YouTube is limiting your connection' 'radio from Crystal Clear | added' 'mix readied ' 'mix begins ' 'mix done'
mx_late "Crystal Clear"; mx_overlap "Crystal Clear" rest
rm -rf "$T/p" && mv "$T/p.all" "$T/p"
