# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the sound and look leftovers (read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# (these runs in a profile of their own: what they keep — songs played, settings, an episode saved — isn't seen by the
# runs after them)
[ -d "$T/p" ] && mv "$T/p" "$T/p-before-left-b"
# the Visualiser: a song playing and nothing touched, the controls fade away after 2.6 s (Hide controls' default, Full
# screen, counts the Visualiser as the page's idleOk does) — only the thin line for how far the song's got is left
go "set:Show=Visualiser,look,look,look,look,look,look,look,look,look" 6 'hide Full screen | idle true | op 0.00 | shield true'
# an album's next track goes by its number (the page's albumNext): Crystal Fen's track 2, then its track 1 — the list's
# next song, of the same album, but not its next track: nothing readied to join on with no gap (Smooth mix off)
go "set:Smooth mix=Off,search,type:crystal,look,look,look,result:1,look,look,result:4,look,look,recent:0,look,look,look,look,seek:0.9,look,look,look,look,look" 10.5 'do recent:0 -> Crystal Avenue'
! grep -q '^mix readied' "$T/log" || { echo "FAILED, run $n: an album's track 1 readied to join on after its track 2"; grep -E "^(play|mix)" "$T/log"; exit 1; }
# an episode saved for offline (the page's fetchEpisode): the made-up show's second, its own file whole from its own
# host; then with NO internet, pressed on the Downloads page, it plays from that file — said as saved
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showsave:1,look,look,look,look,look" 7 'said Downloading Episode 11' 'saved 1 | Episode 11'
net_lb="$NET"
NET=""
go "saved,look,row:0,look,look,look,look" 4 'status ◆ podcast | saved' '| podcast | from 0 | saved | '
NET="$net_lb"
# Your pictures: a WebP and a GIF (read by Windows' own decoders), kept here as copies; Clear, then Undo on its toast —
# both back in the profile, shown again
PL=$(cygpath -m "$PWD/tests" 2>/dev/null || echo "$PWD/tests")
go "moods,set:Background=Pictures,look,pictures:$PL/pic.webp|$PL/pic.gif,look,look,look,set:Your pictures=Clear,look,picundo,look,look,look" 6.5 \
    'said 2 pictures added, kept on this device only' 'pictures 0 | on true | at 0 | shown false' 'pictures 2 | on true | at 0 | shown true'
kept=$(ls "$T/p/pictures" | wc -l)
[ "$kept" = 2 ] || { echo "FAILED, run $n: $kept pictures in the profile after Undo, not 2"; exit 1; }
# an Ogg file opened from the command line (tests/tune.ogg: 6 s of two tones in Vorbis, made by ffmpeg — nobody's
# song): the engine reads it with Symphonia, Windows having no Ogg reader — it plays, its clock moving; sought to 3/4
net_lb="$NET"
NET="$NET $(cygpath -m "$PWD/tests/tune.ogg" 2>/dev/null || echo "$PWD/tests/tune.ogg")"
# (a fifth look before the seek: at the fourth the clock is at 2.0 s, and reads 1.9 on a busy computer)
go "look,look,look,look,look,seek:0.75,look,look,look" 5 'do look -> tune | playing true | t 2.' 'do look -> tune | playing true | t 5.'
NET="$net_lb"
# the Custom mood (the page's customPal): picked, it starts from the colours on screen (Glacier's); a highlight and a
# lyric text too dark to read shown lighter, the hue kept; a colour's own button says the box isn't opened in a test;
# Reset: back to the colours as Custom was picked
go "set:Mood=Glacier,moods,look,set:Mood=Custom,look,set:Your colours=Highlight=#300000,look,set:Your colours=Lyric text=#202020,look,set:Your colours=Secondary,look,set:Your colours=Reset,look,look" 6.5 \
    'moods 5 rows | mood Custom now Custom' '| colours #e8f5ff #8b7070 #3557ff' '| colours #c1c1c1 #8b7070 #3557ff' 'picker open | Your colours | #'
grep '^   moods' "$T/log" | tail -1 | grep -F 'mood Custom now Custom' | grep -qF '| colours #e8f5ff #5ce9ff #3557ff' || { echo "FAILED, run $n: Reset didn't bring back the colours as Custom was picked"; grep '^   moods' "$T/log" | tail -2; exit 1; }
# (started again: Custom and your colours kept)
go "moods,look" 2.5 'moods 5 rows | mood Custom now Custom'
rm -rf "$T/p"
[ -d "$T/p-before-left-b" ] && mv "$T/p-before-left-b" "$T/p"
