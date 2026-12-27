# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Smooth mix with the music video: the next song's video looked for before its turn (extreme/mv.rs; read in by smoke.sh) ----------
# (the user's word, 21 Dec: "when the smooth mix is make the next video also to load quickly") A list of two songs with
# videos at the stand-in (Crystal Clear: mvofficial1; Glass Harbour: mvharbour01), the first played near its end: the
# second's video looked for while the first plays, opened as the mix ends, and taken up at the hand-over — no search for
# it after. (A profile of its own, Smooth mix on by itself: the one before and the size put back after)
mv "$T/p" "$T/p-before-mva"
NET_BEFORE_MVA="$NET"
NET="$NET --size 1920x1080"
"$EXE" --test-video "$T/mv.mp4" || { echo "FAILED: the test video wasn't made"; exit 1; }
mva_list="set:Background quality=Extreme,set:Extreme lyrics=Music video,find:crystal,look,look,look,result:0,look,look,newlist:Ahead,key:Enter,look,addto:0,find:glass harbour,look,look,look,result:0,look,look,addto:0,look,list:0,look"
go "$mva_list,playall,look,look,look,look,seek:0.88,$(printf 'look,%.0s' $(seq 1 40))look" 40 \
    'mix begins Glass Harbour' 'mv looking ahead for Glass Harbour' 'play Glass Harbour' 'mv looking for Glass Harbour | looked for ahead' 'mv found mvharbour01'
# the look-up begun before the hand-over; none begun again after it; the video found, its first frame up
sed -n '/^play Crystal Clear/,/^play Glass Harbour/p' "$T/log" | grep -q 'mv looking ahead for Glass Harbour' || { echo "FAILED, run $n: Glass Harbour's video not looked for before its turn"; grep -E '^(mix|play|mv)' "$T/log" | tail -30; exit 1; }
sed -n '/^mix begins Glass Harbour/,$p' "$T/log" | sed -n '/^play Glass Harbour/,$p' | grep -q 'mv looking for Glass Harbour | searching\|mv looking for Glass Harbour | found before' && { echo "FAILED, run $n: Glass Harbour's video looked for again after the hand-over"; exit 1; }
sed -n '/^mix begins Glass Harbour/,$p' "$T/log" | sed -n '/^play Glass Harbour/,$p' | grep -q 'mv first frame' || { echo "FAILED, run $n: no frame of Glass Harbour's video after the hand-over"; grep -E '^(mix|play|mv)' "$T/log" | tail -30; exit 1; }
# (the times: the playing song and where it was, at each)
awk '/^do look -> / { s = $0; sub(/^do look -> /, "", s); split(s, a, " \\| "); song = a[1]; if (match(s, /t [0-9.]+/)) at = substr(s, RSTART + 2, RLENGTH - 2) }
    /^mv looking ahead for / { on = 1 }
    on && /^mix begins |mv looking ahead for |^play Glass Harbour|mv looking for Glass Harbour|mv found mvharbour01|mv first frame/ { printf "   %s (%s at %s s)\n", substr($0, 1, 70), song, at }' "$T/log" | head -8
rm -rf "$T/p"
mv "$T/p-before-mva" "$T/p"
NET="$NET_BEFORE_MVA"
