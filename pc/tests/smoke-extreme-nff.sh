# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Extreme lyrics with NFF: their page, the music video with them (extreme.rs, lyrics.rs, settings.rs; read in by smoke.sh) ----------
# (the user's word, 21 Dec: "when i select extreme lyrics it is going from settings 1 to settings 2", "when the lyrics
# animations is NFF the extreme lyrics never even come", "why the fuck is video is not coming man when i chose extreme lyrics")
mv "$T/p" "$T/p-before-xn"
NET_BEFORE_XN="$NET"
# (the page the mood menu shows, by its name)
xpage() { grep -o 'swipe moods | page [0-9]*/[0-9]* [^|]*' "$T/log" | tail -1 | sed 's/^swipe moods | page [0-9]*\/[0-9]* //; s/ *$//'; }
for size in 1280x800 1920x1080 2560x1440; do
    NET="$NET_BEFORE_XN --size $size"
    # Extreme lyrics Off, NFF the Lyrics animation: picked, they stay on the page they're on, the Video link with them
    go "set:Extreme lyrics=Music video,set:Music video=Off,set:Extreme lyrics=Off,set:Lyrics animation=NFF,moods,look,page:Extreme lyrics,look,look" 4 'swipe moods | page'
    was=$(xpage)
    go "moods,look,page:Extreme lyrics,look,set:Extreme lyrics=Music video,look,look,page:Extreme lyrics,look,look" 4 'swipe moods | page'
    now=$(xpage)
    [ -n "$was" ] && [ "$was" = "$now" ] || { echo "FAILED, run $n ($size): Extreme lyrics went from \"$was\" to \"$now\" once picked"; exit 1; }
    go "moods,look,page:Video link,look,look" 3 'swipe moods | page'
    [ "$(xpage)" = "$now" ] || { echo "FAILED, run $n ($size): the Video link on \"$(xpage)\", not with Extreme lyrics on \"$now\""; exit 1; }
done
# NFF still the Lyrics animation: Extreme lyrics show, and (picked) the music video with them — Music video On
# (the stand-in's music video: made here as smoke-mv.sh makes it — that part runs after this one and takes its copy away)
"$EXE" --test-video "$T/mv.mp4" || { echo "FAILED: the test video wasn't made"; exit 1; }
NET="$NET_BEFORE_XN --size 1920x1080"
go "find:crystal,look,look,look,result:0,look,look,seek:0.085,look,look,look,look,look,look,look,look" 9 'extreme showing' 'mv showing | fade 1.00'
rm -rf "$T/p" "$T/mv.mp4"
mv "$T/p-before-xn" "$T/p"
NET="$NET_BEFORE_XN"
