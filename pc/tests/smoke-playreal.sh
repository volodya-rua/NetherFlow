# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Songs as they played on a real PC, measured there: read in by smoke.sh (its $T, $NET, $EXE and the
# stand-in). Play on the song left from last time, its start kept, never started: the clock at 0.2 s, its lyrics on
# their intro. The visitor id kept since 5 Dec was no longer trusted: every stream found with it stopped at its first
# megabyte (a part reaching it a 403 in ~20 ms, a 256 KB part ~40 ms) while a new id's played whole — a song went quiet
# ~40 s in, failed, and with Repeat one its dead stream was played again 40 times a second. The stand-in's "Stale…"
# visitor id is that one; NETHERFLOW_CUTOFF=1 starts a stand-in of its own whose streams all stop there, whoever asks.
# Profiles of their own.
pr_go() { # pr_go <profile> <demo|nodemo> <acts> <secs> <what the log must say>…
    local prof="$1" demo=--demo acts="$3" secs="$4"
    [ "$2" = nodemo ] && demo=
    shift 4
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute $demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|stream|ahead|err|failed|ended|sound)" "$T/log" | tail -n 40; exit 1; }
    done
    echo "ok $n: ${acts:0:150}"
}
# a profile as a real one was: <visitor> ("-": as it is) the visitor id kept, its song left at <at> s, Repeat <repeat>,
# and the upload found for it kept on the device (<song id>:<video id>)
pr_left() {
    python - "$T/$1/store.json" "$2" "$3" "$4" "$5" <<'EOF'
import json, os, sys
p, vis, at, rep, up = sys.argv[1:6]
s = json.load(open(p, encoding="utf-8")) if os.path.exists(p) else {}
s.pop("netherflow.ytpace", None)  # (no rest of YouTube's left from the run before)
if vis != "-":
    s["netherflow.fsvisitor"] = vis
if at:
    s["netherflow.last"]["at"] = float(at)
if rep:
    s["netherflow.repeat"] = rep
if up:
    song, vid = up.split(":")
    s["netherflow.vids"] = [[song, [{"id": vid, "dur": 215.0, "title": "Crystal Clear", "channel": "The Testers - Topic"}]]]
os.makedirs(os.path.dirname(p), exist_ok=True)
json.dump(s, open(p, "w", encoding="utf-8"))
EOF
}
# what the stand-in was asked since: a new visitor id once, and <video>'s stream (<itag>, 251 if not said) asked of an
# address found with it
pr_asked() {
    local v; v=$(grep -c "/youtubei/v1/visitor_id" "$T/net.log")
    [ "$v" = 1 ] || { echo "FAILED, run $n: a new visitor id asked for $v times, not once"; grep -E "visitor_id|/player|videoplayback" "$T/net.log"; exit 1; }
    grep "videoplayback" "$T/net.log" | grep "$1" | grep "\"itag\": \"${2:-251}\"" | grep -qv '"vis": "stale"' || { echo "FAILED, run $n: $1's stream ${2:-251} was never asked of a trusted address"; grep -E "visitor_id|/player|videoplayback" "$T/net.log"; exit 1; }
}
# (<song>'s clock past 3 s, playing)
pr_moved() {
    grep -qE "$1 \| playing true \| t ([3-9]|[1-9][0-9])\.[0-9] /" "$T/log" || { echo "FAILED, run $n: $1 didn't play on"; grep -E "^(do look|stream|ahead|err|failed|ended|sound)" "$T/log" | tail -n 30; exit 1; }
}
L14=$(printf ',look%.0s' $(seq 14))

# The song left from last time, its start kept here and its upload known: Play — it plays from its kept start at once
# (it stayed at 0.2 s: the engine was given it paused, Play not taken yet)
pr_go pr2 nodemo "search,type:crystal,look,look,look,result:0,look,look,look,look,look,look" 5 'stream Crystal Clear | vid00001001 | itag 251'
pr_left pr2 - 0.25 one 1001:vid00001001
pr_go pr2 nodemo "look,play$L14" 7.5 'ahead kept start Crystal Clear | vid00001001'
pr_moved "Crystal Clear"
# A found song with the untrusted visitor id, at each quality (Best's 251, Normal's 250, Data saver's 249): its first
# 256 KB, then its rest refused — a new id asked for, the same stream's address found with it, the rest from that: it
# plays on, nothing failed or loaded again
for q in "Best 251" "Normal 250" "Data saver 249"; do
    pr_left pr1 StaleVisitor%3D%3D "" "" ""
    rm -f "$T/net.log"
    pr_go pr1 demo "eqset:Quality=${q% *},search,type:night drive,look,look,look,result:0,look,look$L14" 7.5 "stream Night Drive | vid00001006 | itag ${q##* }"
    pr_asked vid00001006 "${q##* }"
    pr_moved "Night Drive"
    grep -qE "^(err|failed) " "$T/log" && { echo "FAILED, run $n: the song failed, or was loaded again"; grep -E "^(err|failed|stream)" "$T/log"; exit 1; }
done
# Both, as the user had them: the song left at 0.25 s, Repeat one, the visitor id no longer trusted — Play: from its
# kept start, its rest from an address found with a new id
pr_left pr2 StaleVisitor%3D%3D 0.25 one 1001:vid00001001
rm -f "$T/net.log"
pr_go pr2 nodemo "look,play$L14" 7.5 'ahead kept start Crystal Clear | vid00001001'
pr_asked vid00001001
pr_moved "Crystal Clear"
# A song put back at the start with a visitor id YouTube wants to see confirmed isn't a robot's: looked for ahead, nobody
# waiting — asked once, no new id asked for, and what nobody pressed rests from then on (said in the profile, with the id);
# started again, then Play: a new id, once, and the whole song (the rest kept the new id away: nothing to play, for ten
# minutes and more)
rm -rf "$T/pr6" "$T/pr7"
pr_go pr6 nodemo "eqset:Quality=Normal,search,type:crystal,look,look,look,result:0,look,look,look,look,look,look" 5 'stream Crystal Clear | vid00001001 | itag 250'
cp -r "$T/pr6" "$T/pr7"
pr_left pr6 RobotVisitor%3D%3D 0.25 one 1001:vid00001001
rm -f "$T/net.log"
pr_go pr6 nodemo "look,look,look,look,look,look,look,look" 4
[ "$(grep -c "/youtubei/v1/player" "$T/net.log")" = 1 ] || { echo "FAILED, run $n: the song put back wasn't looked for ahead, or again once refused"; grep youtubei "$T/net.log"; exit 1; }
grep -q "visitor_id" "$T/net.log" && { echo "FAILED, run $n: a new visitor id asked for a song nobody pressed"; exit 1; }
python - "$T/pr6/store.json" <<'EOF' || { echo "FAILED, run $n: no rest kept after it, or not the id as one to be confirmed"; exit 1; }
import json, sys, time
s = json.load(open(sys.argv[1], encoding="utf-8"))
p = s.get("netherflow.ytpace") or {}
p = json.loads(p) if isinstance(p, str) else p
sys.exit(not (p.get("until", 0) > time.time() + 500 and s["netherflow.fsvisitor"].startswith("!Robot")))
EOF
rm -f "$T/net.log"
pr_go pr6 nodemo "look,look,look,look,look,look,look,look,play$L14" 7.5 'stream Crystal Clear | vid00001001 | itag 250'
pr_asked vid00001001 250
pr_moved "Crystal Clear"
# The same with an id no longer trusted, the song left past its first megabyte: refused there, and again no new id asked
# for what nobody pressed
pr_left pr6 StaleVisitor%3D%3D 180 one 1001:vid00001001
rm -f "$T/net.log" "$T/stale.log"
pr_go pr6 nodemo "eqset:Quality=Best,look,look,look,look,look,look,look,look" 4
grep -q " 403$" "$T/stale.log" || { echo "FAILED, run $n: the song put back wasn't looked for ahead where it carries on"; cat "$T/stale.log"; exit 1; }
grep -q "visitor_id" "$T/net.log" && { echo "FAILED, run $n: a new visitor id asked for a song nobody pressed"; exit 1; }
# A song whose stream's host says "too many requests" (429): asked once, never again and again; the song's kept, not
# skipped, and said why
pr_left pr7 - 0.25 one 1001:toomany0001
rm -f "$T/net.log"
pr_go pr7 nodemo "look,look,look,look,look,look,play$L14" 8 'status ◌ YouTube is slowing this connection down: trying again in 10 s'
[ "$(grep videoplayback "$T/net.log" | grep -c toomany0001)" = 1 ] || { echo "FAILED, run $n: a stream refused as too many requests was asked for again"; grep videoplayback "$T/net.log"; exit 1; }
# Repeat one, and an internet whose streams all stop at their first megabyte (a stand-in of its own): a song sought
# past it — loaded again, once, then failed. No end taken from its failed stream: never played again from its start,
# nor said to be a kind of file that can't play
NETHERFLOW_CUTOFF=1 python tests/standin.py "$T/port3" "$T/net3.log" &
CUT=$!
timeout 10 bash -c "until [ -s '$T/port3' ]; do :; done" || { echo "FAILED: the cut-off stand-in didn't start"; exit 1; }
NET0=$NET
NET="--net http://127.0.0.1:$(cat "$T/port3")"
pr_go pr3 demo "repeat,repeat,search,type:night drive,look,look,look,result:0,look,look,look,look,seek:0.9$L14$L14" 13 \
    'stream Night Drive | vid00001006 | itag 251' "failed Night Drive | wouldn't load"
NET=$NET0
kill $CUT
{ grep -q "^ended Night Drive" "$T/log" || grep -qF "said Can't play Night Drive" "$T/log"; } && { echo "FAILED, run $n: the failed song was taken as ended ($(grep -c '^ended Night Drive' "$T/log") times)"; grep -E "^(err|failed|ended)" "$T/log" | head -n 20; exit 1; }
echo "ok $n: (no end taken from a failed stream)"
# A song YouTube has no Opus of: its MP4, made as YouTube makes them, has an edit list, and Windows' reader said its end
# before a sound of it — the next song came on at once ("Bohemian Rhapsody", 27 Dec). It plays, from its start kept here
# too, and from its file once it's saved
echo 1 > "$T/mp4-only"
rm -rf "$T/pr5"
pr_go pr5 nodemo "search,type:night drive,look,look,look,result:0,look$L14" 7.5 'stream Night Drive | vid00001006 | itag 140'
pr_moved "Night Drive"
grep -qE "^(ended|err|failed) " "$T/log" && { echo "FAILED, run $n: a song there only as MP4 was passed over"; grep -E "^(stream|ended|err|failed|play )" "$T/log"; exit 1; }
pr_go pr5 nodemo "search,type:night drive,look,look,look,result:0,look$L14,seek:0.2,look,look,look,look,save:0,look,look,look,look" 12 'ahead kept start Night Drive | vid00001006' 'said Saved for offline: Night Drive'
pr_moved "Night Drive"
grep -qE "Night Drive \| playing true \| t 5[1-6]\." "$T/log" || { echo "FAILED, run $n: it didn't play on after a jump"; grep -E "^do (look|seek)" "$T/log" | tail -n 8; exit 1; }
rm -f "$T/net.log"
pr_go pr5 nodemo "search,type:night drive,look,look,look,result:0,look$L14" 7.5 'status ◆ saved on this device'
pr_moved "Night Drive"
grep videoplayback "$T/net.log" | grep -q vid00001006 && { echo "FAILED, run $n: the saved song asked for its stream"; exit 1; }
grep -qE "^(ended|err|failed) " "$T/log" && { echo "FAILED, run $n: a saved song that's an MP4 was passed over"; grep -E "^(stream|ended|err|failed|play )" "$T/log"; exit 1; }
rm -f "$T/mp4-only"
echo "ok $n: (a song there only as MP4 plays, and from its file)"
# Extreme lyrics' music video, found with a visitor id no longer trusted for videos ("StaleVideo…": the song's sound as
# usual): its stream refused at its first megabyte — a new id asked for, the video's same stream found anew, its
# frames shown on from there, after a seek too (its door asked again: the new address at once, no new id)
"$EXE" --test-video "$T/mv.mp4" || { echo "FAILED: the test video wasn't made"; exit 1; }
pr_left pr4 StaleVideo%3D%3D "" "" ""
rm -f "$T/net.log"
NET0=$NET
NET="$NET --size 1920x1080"
pr_go pr4 demo "set:Background quality=Extreme,set:Extreme lyrics=Music video,find:crystal,look,look,look,result:0,look,look,seek:0.085,look,look,look,look,look,seek:0.3,look,look,look,look,look,look" 11 \
    'mv stream mvofficial1 | itag 137' 'mv first frame'
NET=$NET0
rm -f "$T/mv.mp4"
grep -qE "mv showing .*\(song 3[0-9]\." "$T/log" || { echo "FAILED, run $n: no frame of the music video shown after the seek to 30 s"; grep -E "^(mv|stream|err|failed)|   mv " "$T/log" | tail -n 20; exit 1; }
pr_asked mvofficial1 137
echo "ok $n: (the music video played on)"
