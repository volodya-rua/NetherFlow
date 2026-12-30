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
# the queue's Autoplay rows stay as they stand (a user's word, 30 Dec: "Can the queue be preserved??"): one of the next few
# pressed plays at once, the others still to come in their order, one more at the end; one taken out (✕): that one alone;
# Next plays the one that stood first all along; back to the song before, it's still to come; started again, the same list,
# before Play and after it. The same with Shuffle on. (A profile of its own)
rows_of() { # rows_of <press> <k>: the rows after that press are those before it, the k-th (from 0) gone, one more at the end
    awk -v press="$1" -v k="$2" '/^do / { if (on && $2 != "look") on = 0; if (!hit && $2 == press) on = hit = 1 }
        /^   queue list / { sub(/^   queue list /, ""); if (on) now = $0; else if (!hit) was = $0 }
        END { n = split(was, a, " / "); m = split(now, b, " / "); bad = n != 7 || m != n; for (i = 1; i <= n; i++) if (i != k + 1 && a[i] != b[++j]) bad = 1; exit bad }' "$T/log" \
        || { echo "FAILED, run $n: the queue's other songs didn't stay as they stood after $1"; grep -E "^(do |play |   queue list)" "$T/log"; exit 1; }
}
again() { # again <acts> <seconds>: the app as it's opened again (no --demo: the last song and its queue back)
    n=$((n + 1)); rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$T/p" --log "$T/log" $NET --do "$1" --quit "$2" || { echo "FAILED, run $n: the app stopped answering or fell over"; tail -n 20 "$T/log"; exit 1; }
}
bad() { echo "FAILED, run $n: $1"; grep -E "^(do |play |   queue)" "$T/log"; exit 1; }
mv "$T/p" "$T/p.all"
for shuffled in no yes; do
    go "$([ $shuffled = no ] || echo shuffle,)search,type:crystal,look,look,look,result:0,look,look,look,queue,look,look,spare:2,look,look,look,dropspare:1,look,look,next,look,look,look,droppick,look,look" 14 '| qi 1 of 3' '| qi 2 of 4'
    rows_of spare:2 3; rows_of dropspare:1 2; rows_of next 0; rows_of droppick 0
    first=$(sed -n '/^do spare:2 /q;s/^   queue Autoplay .* | first \(.*\) | note .*/\1/p' "$T/log" | tail -1)
    grep -qF "do next -> $first | playing true | " "$T/log" || { echo "FAILED, run $n: Next didn't play $first, which stood first"; grep -E "^(do |play |   queue)" "$T/log"; exit 1; }
    was=$(grep '^   queue list ' "$T/log" | tail -1)
    again "queue,look,look,play,look,look,look,look" 6
    [ -n "$was" ] && [ "$(grep -c '^   queue list ' "$T/log")" -ge 6 ] && ! grep '^   queue list ' "$T/log" | grep -qvxF -- "$was" && grep '^do look' "$T/log" | tail -1 | grep -q '| playing true |' \
        || { echo "FAILED, run $n: started again, the queue isn't as it was: $was"; grep -E "^(do |play |   queue)" "$T/log"; exit 1; }
    echo "ok $n: started again, the same queue (shuffled: $shuffled)"
    rm -rf "$T/p"
done
# … two songs added by hand, the first of them playing as the app closes: it's the one playing after a restart too, the other
# still to come after it, then Autoplay's as they stood
go "search,type:crystal,look,look,look,result:0,look,look,look,aheadnext:2,aheadnext:1,next,queue,look,look,look" 8 '| up 1 |'
was=$(grep '^   queue list ' "$T/log" | tail -1); on=$(sed -n 's/^do look -> \(.*\) | playing .*/\1/p' "$T/log" | tail -1)
again "queue,look,look,play,look,look,next,look,look,next,look,look" 8
first=${was#   queue list }; first=${first%% / *}
sed '/^do play /q' "$T/log" | grep -qE "^do look -> $on \| playing false \| .*\| up 1 \|" && [ "$(sed '/^do next /q' "$T/log" | grep '^   queue list ' | sort -u)" = "$was" ] || bad "started again, $on isn't back with the queue: $was"
grep '^do next ' "$T/log" | head -1 | grep -q '| up 0 |' && grep '^do look' "$T/log" | tail -1 | grep -qF -- "-> $first | playing true" || bad "the other one added, then $first didn't follow"
echo "ok $n: started again, the songs added by hand as they were"
rm -rf "$T/p"
# … a song's radio with Autoplay off: still on after a restart, its list as it was, and that goes on
go "set:Autoplay=Off,search,type:crystal,look,look,look,radio:0,look,look,look,look,queue,look,look" 8 'autoplay false | station true' '| rows 7 |'
was=$(grep '^   queue list ' "$T/log" | tail -1)
again "queue,look,look,play,look,look,next,look,look,next,look,look" 8
first=${was#   queue list }; first=${first%% / *}
[ "$(sed '/^do next /q' "$T/log" | grep '^   queue list ' | sort -u)" = "$was" ] && grep -qF "do next -> $first | playing true | " "$T/log" && [ "$(grep '^   queue Autoplay | songs like this' "$T/log" | tail -1 | sed 's/.*| rows \([0-9]*\) .*/\1/')" -ge 6 ] || bad "started again, the song's radio isn't as it was: $was"
echo "ok $n: started again, the song's radio as it was"
# (closed before its first songs were found: still on, and they come)
python - "$T/p/store.json" <<'EOF' || { echo "FAILED, run $n: the song's radio isn't kept"; exit 1; }
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8")); last = d["netherflow.last"]; l = json.loads(last) if isinstance(last, str) else last
l["q"] = l["q"][:1]; l["id"] = l["auto"]["r"]; l["n"] = 0; l["by"] = l["q"][0]; l["auto"].update(i=[], m=[], s="")
assert l["q"][0]["trackId"] == l["id"]
d["netherflow.last"] = json.dumps(l) if isinstance(last, str) else l; json.dump(d, open(sys.argv[1], "w", encoding="utf-8"))
EOF
again "queue,look,play,look,look,look,look" 6
grep -qF 'radio from Crystal Clear | added 7 | autoplay false | station true' "$T/log" || bad "started again before its first songs, the song's radio is gone"
echo "ok $n: a song's radio closed at once, still on"
rm -rf "$T/p"
# … a song file of theirs among Autoplay's (one they like): the list goes on past it, YouTube never asked for songs like it
go "search,type:crystal,look,look,look,result:0,look,look,look" 6
python - "$T/p/store.json" "$(cygpath -m "$PWD/tests/tune.m4a" 2>/dev/null || echo "$PWD/tests/tune.m4a")" <<'EOF' || { echo "FAILED, run $n: Autoplay's list isn't kept"; exit 1; }
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
last = d["netherflow.last"]; l = json.loads(last) if isinstance(last, str) else last
old = l["q"][1]; own = {"trackId": "own:tune", "trackName": "Tune of mine", "artistName": old["artistName"], "src": sys.argv[2], "trackTimeMillis": 100000}
assert old["trackId"] in l["auto"]["i"] and len(l["auto"]["m"]) == 6
l["q"][1] = own; l["auto"]["i"] = [own["trackId"]]
d["netherflow.last"] = json.dumps(l) if isinstance(last, str) else l
json.dump(d, open(sys.argv[1], "w", encoding="utf-8"))
EOF
rm -f "$T/net.log"
again "queue,look,look,next,look,look,look,look,next,look,look" 9
grep -q '^do next -> Tune of mine | playing true' "$T/log" && [ "$(sed -n '/^do next /,$p' "$T/log" | grep '^   queue Autoplay' | head -4 | tail -1 | sed 's/.*| rows \([0-9]*\) .*/\1/')" = 7 ] && grep '^do look' "$T/log" | tail -1 | grep -v ' Tune of mine ' | grep -q '| playing true |' || bad "Autoplay's list stopped at a file of theirs"
grep -i "youtube" "$T/net.log" | grep -i "tune.of.mine" && { echo "FAILED, run $n: YouTube was asked for songs like a file of theirs"; exit 1; } # (its lyrics and cover are looked for, as every song's)
echo "ok $n: the list goes on past a file of theirs"
rm -rf "$T/p"
mv "$T/p.all" "$T/p"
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
# a song that won't play, the only one in its list (the internet down: every request answered "not here"), Autoplay off:
# tried again by itself from where it was once 10 s are over, said so — and failing again, in 20 s. (A profile of its own, with
# that one song played before: the runs' own one is put back after. Instant start off: its first quarter of a minute,
# kept from then, would play first)
mv "$T/p" "$T/p.all"
go "set:Instant start=Off,set:Autoplay=Off,search,type:crystal,look,look,look,result:0,look" 4.5 'play Crystal Clear' 'title Crystal Clear — NetherFlow'
NET0=$NET NET="$NET/down"
go "recent:0,$(printf 'look,%.0s' $(seq 1 30))look" 13.5 "status ◌ it wouldn't load: trying again in 10 s" "status ◌ it wouldn't load: trying again in 20 s"
[ "$(grep -c 'trying again in 10 s' "$T/log")" -ge 20 ] || { echo "FAILED, run $n: the song was tried again before its 10 s were over"; grep -E "^(play|stream|failed|   status)" "$T/log"; exit 1; }
NET=$NET0
# Autoplay on: tried once more, then on to a song like it — the music doesn't end at one that can't be had (Paper Moons: its
# one upload is gone)
go "set:Autoplay=On,search,type:paper moons,look,look,look,result:0,$(printf 'look,%.0s' $(seq 1 42))look" 20 "status ◌ it wouldn't load: trying again in 10 s"
[ "$(grep -c '^failed Paper Moons ' "$T/log")" = 2 ] && grep '^do look' "$T/log" | tail -1 | grep -v ' Paper Moons ' | grep -qE '\| playing true \| t (0\.[1-9]|[1-9])' \
    || { echo "FAILED, run $n: Autoplay didn't go on from a song that can't be had"; grep -E "^(do look|play|stream|failed|   radio|   status)" "$T/log" | tail -n 30; exit 1; }
# Next pressed before Autoplay knows its next song (YouTube limiting its look for it — yt-refuse —, the song itself playing):
# it plays on, said so, never paused for it (28 Dec: a quick second Next stopped the music for good); pressed again once
# YouTube answers, the next one plays
rm -rf "$T/p"
go "set:Autoplay=Off,search,type:crystal,look,look,look,result:0,look,look,look,look,set:Autoplay=On" 6 'stream Crystal Clear'
cp -r "$T/p" "$T/p.one"
echo search > "$T/yt-refuse"
(for i in $(seq 1 150); do grep -q "said The next song isn't found yet" "$T/log" 2>/dev/null && break; sleep 0.2; done; rm -f "$T/yt-refuse") &
go "recent:0,look,look,look,look,next,look,look,look,rest:9,look,next,look,look,look,look,look" 20 'radio none yet | YouTube is limiting your connection | again in 60 s' "said The next song isn't found yet, so this one plays on" '| qi 1 of 3'
rm -f "$T/yt-refuse"
! grep '^do ' "$T/log" | sed '1,/^do next /d' | grep -q '| playing false' && sed '/^do rest/q' "$T/log" | grep '^do look' | tail -1 | grep -q '^do look -> Crystal Clear ' \
    && grep '^do look' "$T/log" | tail -1 | grep -v ' Crystal Clear ' | grep -q '| playing true |' || { echo "FAILED, run $n: Next pressed before Autoplay's next was known stopped the music, or never came to it"; grep -E "^(do|play|stream|radio|   radio|   status)" "$T/log" | tail -n 40; exit 1; }
# … and the song over with YouTube still limiting (the last of the songs played lately, two by now): its next waited for, said
# so, and it plays by itself as soon as it's found
echo search > "$T/yt-refuse"
(for i in $(seq 1 150); do grep -q 'slowing this connection down: trying again in 10 s' "$T/log" 2>/dev/null && break; sleep 0.2; done; sleep 1; rm -f "$T/yt-refuse") &
go "set:Smooth mix=Off,recent:1,look,look,next,look,look,look,look,seek:0.97,$(printf 'look,%.0s' $(seq 1 45))look" 25 'status ◌ YouTube is slowing this connection down: trying again in 10 s'
rm -f "$T/yt-refuse"
over=$(grep '^ended ' "$T/log" | head -1 | cut -c7-)
[ -n "$over" ] && grep '^do look' "$T/log" | tail -1 | grep -v " $over " | grep -q '| playing true |' || { echo "FAILED, run $n: the music ended with $over: Autoplay's next never came"; grep -E "^(do look|ended|play|stream|radio|   radio|   status)" "$T/log" | tail -n 40; exit 1; }
# … paused in that wait (a call, say): nothing's tried by itself any more, and Play goes on waiting — the song that's over
# doesn't start again; and on Play once more (that song again) and Pause, none cuts in either
rm -rf "$T/p" && mv "$T/p.one" "$T/p"
echo search > "$T/yt-refuse"
go "set:Smooth mix=Off,recent:0,look,look,look,look,seek:0.97,$(printf 'look,%.0s' $(seq 1 14))mediakey:pause,look,rest:10.5,look,mediakey:play,look,look,play,look,look,play,look,rest:10.5,look" 40 'ended Crystal Clear'
rm -f "$T/yt-refuse"
awk '/^do mediakey:pause/ { at = "held"; next } /^do mediakey:play/ { at = "again"; next } /^do play/ { at = at == "again" ? "on" : "off"; next }
    /^   status/ && /trying again in/ { said[at]++ } /^do look/ { look[at]++; if (/ playing true /) runs[at]++; if (at != "" && !/-> Crystal Clear /) other++ }
    END { exit !(said[""] && !said["held"] && look["held"] == 2 && !runs["held"] && said["again"] && !runs["again"] && runs["on"] == look["on"] && !said["off"] && look["off"] == 2 && !runs["off"] && !other) }' "$T/log" \
    || { echo "FAILED, run $n: paused while Autoplay's next was waited for, it didn't stay so, or Play didn't go on waiting"; grep -E "^(do|ended|play|stream|radio|   status)" "$T/log" | tail -n 50; exit 1; }
rm -rf "$T/p" && mv "$T/p.all" "$T/p"
