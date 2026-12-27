# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Extreme lyrics' music video (extreme/mv.rs; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# (in a profile of its own, at 1920 x 1080: the one before and the size are put back after, for the runs after these)
mv "$T/p" "$T/p-before-mv"
NET_BEFORE_MV="$NET"
NET="$NET --size 1920x1080"
# the stand-in song's official video, made by the app with Windows' own encoder: 45 s at 1920 x 1080, 30 frames a second,
# each frame's number along its top (read back from the picture shown); the stand-in serves it as that video's stream
# (tests/standin_mv.py), the song's own 3 s longer: in step, 3 s in
"$EXE" --test-video "$T/mv.mp4" || { echo "FAILED: the test video wasn't made"; exit 1; }
# in_step: every frame shown within two frames of where the song is in the video (and none ahead of it) — of a video
# in step with its song: one that isn't (the test's own demo song's, 24 s, playing as the app starts: its video carries
# on by itself, from a fifth of the way in) has no "where the song is" to be judged by
in_step() {
    awk -F'off ' '/   mv showing .* off / && !/\| not in step \|/ { k++; split($2, a, " "); x = a[1] + 0; if (x < -0.1 || x > 2) { bad++; print } }
        END { if (!k) print "(no frame shown)"; exit !k || bad }' "$T/log" || { echo "FAILED, run $n: the music video wasn't in step with the song"; exit 1; }
}
# Extreme lyrics on, the music video On (as it starts): the song's video found and streamed through the app's own door
# (the search's first official video passed over: its streams are behind a cipher, no plain address — Legal's rule;
# tests/standin_mv.py),
# the song played from a few seconds in — the frame shown each time is the one for that moment, after a seek ahead and
# one back too
go "set:Background quality=Extreme,set:Extreme lyrics=Music video,find:crystal,look,look,look,result:0,look,look,seek:0.085,look,look,look,look,look,seek:0.3,look,look,look,look,look,seek:0.15,look,look,look,look,look" 12 \
    'mv found mvofficial1 | The Testers - Crystal Clear (Official Video) | 218 s | in step +3.0 s' 'mv stream mvofficial1 | itag 137 | video/mp4; codecs="avc1.640028" | 1920x1080 | 30 fps' \
    'mv first frame' 'extreme showing' 'mv no stream cipher0mv01 | shape: no public stream for cipher0mv01'
in_step
for at in 30 15; do
    grep -q "mv showing .*(song $at\." "$T/log" || { echo "FAILED, run $n: no frame shown after the seek to $at s"; tail -n 60 "$T/log"; exit 1; }
done
# paused, a Paused screen picked (Clock): the video stays under it, held on its frame as the music is, never gone (the
# user's word, 21 Dec: "make it so that the video also pauses instead of disappearing")
go "set:Paused screen=Clock,find:crystal,look,look,look,result:0,look,look,seek:0.085,look,look,look,look,key:Space,look,look,look,look,look,look,set:Paused screen=Off" 8 '| screen Clock'
{ sed -n '/| screen Clock/,$p' "$T/log" | grep '^   mv ' | grep -q '^   mv showing | fade 1.00' && ! sed -n '/| screen Clock/,$p' "$T/log" | grep '^   mv ' | grep -qv '^   mv showing | fade 1.00'; } ||
    { echo "FAILED, run $n: the music video went away while paused"; grep -E '^   mv |\| screen ' "$T/log" | tail -n 20; exit 1; }
# (started again: it's On still) shown, then Off: it fades away, the words' ground as it was
go "find:crystal,look,look,look,result:0,look,look,seek:0.085,look,look,look,look,set:Music video=Off,look,look,look" 7.5 'mv showing | fade 1.00' 'mv off | fade 0.00'
in_step
# (started again: Off is kept) nothing of it looked for or fetched, Extreme lyrics as they were
rm -f "$T/net.log"
go "find:crystal,look,look,look,result:0,look,look,seek:0.085,look,look,look" 5.5 'mv off | fade 0.00' 'extreme showing'
! grep -qE "official video|mvofficial1|\"itag\": \"137\"" "$T/net.log" || { echo "FAILED, run $n: the music video was looked for or fetched while it's Off"; grep -E "official video|mvofficial1|\"itag\": \"137\"" "$T/net.log"; exit 1; }
# On again, a song whose only official video wants an age check (Clear Water: tests/standin_mv.py) — passed over,
# Legal's rule: the words alone
go "set:Music video=On,find:clear water,look,look,look,result:0,look,look,seek:0.1,look,look,look" 6 'mv none for Clear Water' 'mv none | fade 0.00' 'extreme showing' 'extreme laid out' \
    'mv no stream agegate0mv2 | blocked: Sign in to confirm your age'
# a song with no timed words — plain ones alone (Glass Harbour): its video all the same, the stage once a frame of it is
# up (its cover by itself before), nothing over it
go "find:glass harbour,look,look,look,result:0,look,look,seek:0.1,look,look,look,look,look" 7 \
    'mv found mvharbour01 | The Testers - Glass Harbour (Official Video)' 'mv first frame' 'mv showing' 'shows cover' 'extreme showing'
# Download music videos On (the user's word, 15 Dec): a song downloaded with its music video — its file beside the
# song's —; played from its download, its video from that file, nothing streamed for it
go "set:Extreme lyrics=Off,set:Download music videos=On,search,type:crystal,look,look,look,save:0,look,look,look,look,look,look,look,look,look,look,look,look" 8 'saved 1 | Crystal Clear whole'
ls "$T/p/saved" | grep -q '\.mv\.mp4$' || { echo "FAILED, run $n: no music video saved with the song ($(ls "$T/p/saved" | tr '\n' ' '))"; exit 1; }
# (Extreme lyrics put on once it plays — Off as the app starts, from the run before's first step — at its last, a busy
# computer's run ended before it, 15 Dec —: the test's own demo song, playing then, would look for the same video and
# stream it)
rm -f "$T/net.log"
go "find:crystal,look,look,look,result:0,look,look,set:Extreme lyrics=Music video,seek:0.085,look,look,look,look,look,look,set:Extreme lyrics=Off" 7 'status ◆ saved on this device' 'mv from its download | ' 'mv first frame'
in_step
! grep -qE '"itag": "137"|mvofficial1.*range' "$T/net.log" || { echo "FAILED, run $n: the saved video was streamed all the same"; exit 1; }
# its download's file that won't play (cut short here): passed over once, the same video streamed instead — never opened
# again and again (the review's find, 15 Dec)
f=$(ls "$T/p/saved" | grep '\.mv\.mp4$' | head -1)
head -c 4096 "$T/p/saved/$f" > "$T/mv-cut" && mv -f "$T/mv-cut" "$T/p/saved/$f"
go "find:crystal,look,look,look,result:0,look,look,set:Extreme lyrics=Music video,seek:0.085,look,look,look,look,look,look,look" 7 'mv from its download | ' 'mv failed mvofficial1 (its download)' 'mv stream mvofficial1' 'mv first frame'
[ "$(grep -c 'mv from its download' "$T/log")" = 1 ] || { echo "FAILED, run $n: its download's file was opened again and again ($(grep -c 'mv from its download' "$T/log"))"; exit 1; }
go "unsave:0,look,look,set:Download music videos=Off,look" 3 'saved 0 | Crystal Clear removed'
! ls "$T/p/saved" | grep -q '\.mv\.' || { echo "FAILED, run $n: the video stayed when its song's download was removed"; exit 1; }
# Video quality 4K, a video whose 2160-line stream won't show here (tests/standin_mv.py: mv-tall) — bytes no video is
# made of, then an answer that never comes in time —: the same video at 1080 instead, in step, and 1080 asked for the
# rest of the run (the user's yes, 15 Dec)
echo broken > "$T/mv-tall"
go "set:Video quality=4K,set:Extreme lyrics=Music video,find:crystal,look,look,look,result:0,look,look,seek:0.085,wait:1080 instead,wait:mv first frame,look,look,look,find:glass harbour,look,look,look,result:0,look,look" 10.5 \
    'mv stream mvofficial1 | itag 266 | video/mp4; codecs="avc1.640033" | 3840x2160 | 30 fps' "mv 2160 lines won't show here (" \
    'mv stream mvofficial1 | itag 137 | video/mp4; codecs="avc1.640028" | 1920x1080 | 30 fps' 'mv first frame' 'mv looking ahead for Glass Harbour | searching | height 1080' 'mv looking for Glass Harbour | looked for ahead | height 1080'
in_step
echo stall > "$T/mv-tall"
go "find:crystal,look,look,look,result:0,look,look,wait:1080 instead,wait:mv first frame,look,look,look" 7 \
    'mv stream mvofficial1 | itag 266' "mv 2160 lines won't show here (no frame in 8 s): 1080 instead" 'mv stream mvofficial1 | itag 137' 'mv first frame'
in_step
rm -f "$T/mv-tall"
# Repeat one (the user, 15 Dec: "make it so that the video also loops too"): the song played to its end and round
# again — its video in step goes back with it, never blank —
go "repeat,repeat,find:crystal,look,look,look,result:0,look,look,seek:0.97,look,look,look,look,look,look,look,look,look,look,look,look,look,look" 11 'said Repeat: one' 'mv first frame'
sed -n '/^do seek:0.97/,$p' "$T/log" | grep -qE "mv showing \| fade 1\.00 .*in step.*\(song [0-2]\.[0-9]+\) \| off -?[01]\.[0-9]+ frames" || { echo "FAILED, run $n: its video wasn't up, in step, as the song went round again"; grep -E "^mv |   mv |^do " "$T/log" | tail -n 40; exit 1; }
# — and one not in step (the test's own demo song's, 24 s, as the app starts: from a fifth of the way in) goes round
# again at its own end, and again as the song starts over, from that fifth (9 s of the 45): never off
go "$(printf 'look,%.0s' $(seq 1 72))repeat" 31 'mv first frame'
grep -q "mv showing .* | not in step | " "$T/log" || { echo "FAILED, run $n: the demo song's video wasn't the one not in step"; grep -E "^mv |   mv " "$T/log" | head -n 20; exit 1; }
[ "$(grep -c 'mv jump .* -> 9\.000' "$T/log")" -ge 2 ] || { echo "FAILED, run $n: its video didn't go round again at its end and as the song started over"; grep -E "^mv |   mv |said" "$T/log" | tail -n 40; exit 1; }
! sed -n '/mv showing | fade 1\.00/,$p' "$T/log" | grep -q "   mv .*| fade 0\." || { echo "FAILED, run $n: its video went off on the way round"; grep -E "^mv |   mv " "$T/log" | tail -n 40; exit 1; }
# Video link (right under Extreme lyrics while they're on — the user's word, 21 Dec: "the video should only change when
# i give a custom link"): the link pasted (any of the video site's addresses: its id read from it), its video played
# behind the lyrics in the song's own's place — no search, from its start, round and round —, a link to anywhere else
# not taken
go "set:Extreme lyrics=Music video,set:Video link=https://example.com/watch?v=mvofficial1,set:Video link=https://youtu.be/mvofficial1?t=3,find:glass harbour,look,look,look,result:0,look,look,seek:0.1,look,look,look,look,look,look" 8 \
    "That isn't a video's link" 'mv found mvofficial1 | Your video | 0 s | not in step: from 0 s' 'mv first frame' 'mv showing | fade 1.00 | mvofficial1'
! grep -q 'mv found mvharbour01' "$T/log" || { echo "FAILED, run $n: the song's own video was looked for over the link's"; exit 1; }
# (the user's word, 21 Dec: "the video plays even when the music is paused") paused, the link's video holds its frame
go "find:glass harbour,look,look,look,result:0,look,look,seek:0.1,look,look,look,look,look,pause,look,look,look,look,look,look,look,play,look,look,look,look,look" 13 'mv first frame'
sed -n '/^do pause/,/^do play/p' "$T/log" | grep -o '   mv showing .*| frame [0-9]*' | sed 's/.*frame //' | tail -n +3 | sort -u | awk 'END { exit NR != 1 }' || { echo "FAILED, run $n: the link's video went on while the music was paused"; grep -E "^do pause|   mv showing" "$T/log" | tail -n 12; exit 1; }
# (and played on, it moves on again)
sed -n '/^do play/,$p' "$T/log" | grep -o '   mv showing .*| frame [0-9]*' | sed 's/.*frame //' | sort -u | awk 'END { exit NR < 3 }' || { echo "FAILED, run $n: the link's video didn't move on once the music played again"; grep -E "^do p|   mv showing" "$T/log" | tail -n 12; exit 1; }
# Reset: each song's own video again
go "set:Extreme lyrics=Music video,set:Video link=Reset,find:glass harbour,look,look,look,result:0,look,look,seek:0.1,look,look,look,look,look,look" 7 \
    'mv found mvharbour01 | The Testers - Glass Harbour (Official Video)' 'mv showing | fade 1.00 | mvharbour01'
# (store.json's values set as an old profile or the Gallery leaves them)
keep() { python -I - "$T/p/store.json" "$@" <<'PY'
import json, os, sys
f, kv = sys.argv[1], sys.argv[2:]
d = json.load(open(f, encoding='utf-8'))
for k, v in zip(kv[::2], kv[1::2]):
    d[k] = os.path.abspath(v) if v.endswith('.mp4') else v
json.dump(d, open(f, 'w', encoding='utf-8'))
PY
}
# an old profile's Background › Your video and its link: the app's own background (Smoke), the link behind Extreme
# lyrics while they're on — with them Off, no video
keep netherflow.theme "Your video" netherflow.ownvideo mvofficial1
go "moods,find:glass harbour,look,look,look,result:0,look,look,seek:0.1,look,look,look,look,look,look" 7 '| bg Smoke |' 'mv found mvofficial1 | Your video' 'mv showing | fade 1.00 | mvofficial1'
go "set:Extreme lyrics=Off,find:glass harbour,look,look,look,result:0,look,look,seek:0.1,look,look,look,look,look" 6 'mv hidden | fade 0.00'
! sed -n '/^do set:Extreme lyrics=Off/,$p' "$T/log" | grep -q 'mv found' || { echo "FAILED, run $n: a video was looked for with Extreme lyrics Off"; exit 1; } # (the song resumed at the start, with them still On, may have found it before)
# a Gallery video as the background (its file), the link Reset: the background kept; another background picked after:
# behind Extreme lyrics each song's own video, never the Gallery's file (the review's find, 21 Dec)
keep netherflow.theme "Your video" netherflow.ownvideo "$T/mv.mp4"
go "set:Extreme lyrics=Music video,set:Video link=Reset,moods,look" 3 '| bg Your video |'
go "set:Background=Soul,moods,find:glass harbour,look,look,look,result:0,look,look,seek:0.1,look,look,look,look,look,look" 7 '| bg Soul |' \
    'mv found mvharbour01 | The Testers - Glass Harbour (Official Video)' 'mv showing | fade 1.00 | mvharbour01'
keep netherflow.theme "" netherflow.ownvideo ""
# a video as YouTube's are — its header, an index of its parts (sidx), no table at its end — on a line as slow as the
# real internet's (each part a quarter of a second in coming): a jump deep into it opened from the part it falls in,
# read here a part at a time — never by Windows' own reader, which walked such a file a part at a time (Starboy's video
# never showed, 15 Dec, two real runs) —, its frame up at once and in step. ffmpeg makes it, where it's on this computer
if command -v ffmpeg >/dev/null; then
    ffmpeg -v error -y -i "$T/mv.mp4" -c copy -f mp4 -movflags +dash+global_sidx -frag_duration 2000000 "$T/frag.mp4" && python -I - "$T/frag.mp4" "$T/mv.mp4" <<'EOF' || { echo "FAILED: the fragmented test video wasn't made"; exit 1; }
import struct, sys
b, out, at = open(sys.argv[1], 'rb').read(), [], 0
while at + 8 <= len(b):
    n, k = struct.unpack('>I4s', b[at:at + 8])
    out += [] if k == b'mfra' else [b[at:at + n]]
    at += n
open(sys.argv[2], 'wb').write(b''.join(out))
EOF
    echo 0.25 > "$T/mv-slow"
    go "find:crystal,look,look,look,result:0,look,look,seek:0.15,look,look,look,look,look,look,look,look,look,look,look,look" 9 'from its part at 18.0 s | read here' 'mv first frame'
    grep -q "mv showing .*(song 1[5-9]\." "$T/log" || { echo "FAILED, run $n: no frame shown soon after the jump deep into it, on a slow line"; grep -E "^mv |   mv " "$T/log" | tail -n 30; exit 1; }
    in_step
    ! grep -q '^mv door' "$T/log" || { echo "FAILED, run $n: Windows' own reader read the video's parts"; grep '^mv door' "$T/log" | head; exit 1; }
    rm -f "$T/mv-slow" "$T/frag.mp4"
fi
rm -rf "$T/p" "$T/mv.mp4"
mv "$T/p-before-mv" "$T/p"
NET="$NET_BEFORE_MV"
