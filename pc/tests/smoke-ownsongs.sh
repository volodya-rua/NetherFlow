# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Your own song files (ownsongs.rs; read in by smoke.sh: go, $T, $NET and the stand-in are its; a profile of its own).
# A file added to a folder (the tests' addfiles:<playlist>:<files>), not twice; Edit song: its title and artist, a cover,
# its lyrics saved (Save lyrics) and kept — as the song plays; a link read for a file with no artist: its real name finds
# the lyrics; a link that isn't a song's refused; a file dropped on a folder in the library and on an open playlist's page
# is added, not played; a file that isn't a song, nothing.
mkdir -p "$T/os"
T="$T/os" go "newlist:Mine,addfiles:Mine:tests/tune.mp3,look,look" 4 'own added 1 of 1 to Mine' 'said Added 1 song to Mine' '"Mine (1)"'
T="$T/os" go "addfiles:Mine:tests/tune.mp3;tests/qr-fixtures.txt,look,look" 4 'own added 0 of 1 (already in)'
T="$T/os" go "list:0,look,editsong:tune,look,own:title:Crystal Clear,own:artist:The Testers,own:lyrics,wait:own lyrics,look,own:cover:tests/pic.webp,wait:own cover kept,look,own:save,look,look" 9 \
    'editing Crystal Clear | The Testers |  | lyrics Saved' 'own lyrics Saved' 'own cover kept' 'own saved file:' 'said Song saved' 'own 1 songs | editing -'
ls "$T/os/p/saved" | grep -q '\.lyrics$' || { echo "FAILED, run $n: Save lyrics kept nothing"; ls "$T/os/p/saved"; exit 1; }
ls "$T/os/p/saved" | grep -q '\.cover$' || { echo "FAILED, run $n: the cover wasn't kept"; exit 1; }
grep -q '"trackName":"Crystal Clear"' "$T/os/p/store.json" || { echo "FAILED, run $n: the new name wasn't kept in its folder"; exit 1; }
# (started again) the song plays by its new name, its lyrics the ones kept; the editor opens with what was said
T="$T/os" go "list:0,look,look,look,click:300:367,look,look,look,look,look,editsong:Crystal Clear,look" 8 'lyrics Crystal Clear |' 'editing Crystal Clear | The Testers |  | lyrics Saved'
# a link read, for a file that says no artist: its real name finds the lyrics; one that isn't a song's: refused
mkdir -p "$T/os2"
T="$T/os2" go "newlist:Mine,addfiles:Mine:tests/tune.mp3,list:0,look,editsong:tune,look,own:link:https://example.com/not-a-song,own:save,look,own:link:https://music.apple.com/us/album/crystal-clear/9001?i=1001,own:lyrics,wait:own lyrics,own:save,wait:own link,look" 9 \
    "said That isn't a link to a song" 'own link read Crystal Clear | The Testers' 'own lyrics Saved'
# files dropped (the tests' songdrop:<x>:<y>:<files>): on an open playlist's page; on its folder in the library — Mine is the
# third of the library's own folders, after Liked songs and Downloads —; on a place that isn't a playlist's: none; and a
# folder that isn't a song's file (a text file) added nowhere
mkdir -p "$T/os3"
T="$T/os3" go "newlist:Mine,addfiles:Mine:tests/tune.mp3,list:0,look,look,songdrop:600:500:tests/spoken.webm,wait:own added,look" 5 'own added 1 of 1 to Mine' '"Mine (2)"'
T="$T/os3" go "library,look,songdrop:140:715:tests/tune.mp3,songdrop:470:715:tests/tune.mp3;tests/qr-fixtures.txt,look,look" 4 'songdrop on no folder' 'own added 0 of 1 (already in)'
# Esc in the editor: closed, nothing saved — and only that, the list's page staying (one job a press: the checker's "one
# Esc closes the panel and goes home", 23 Dec)
mkdir -p "$T/os4"
T="$T/os4" go "newlist:Mine,addfiles:Mine:tests/tune.mp3,list:0,look,editsong:tune,look,own:title:Changed,key:Escape,look,look" 5 'editing tune' 'editing -'
[ "$(sed -n '/^do key:Escape/,$p' "$T/os4/log" | grep -m1 '^   page' | cut -d'(' -f2)" = "Playlist" ] || { echo "FAILED, run $n: Esc in the editor left the list's page: $(sed -n '/^do key:Escape/,$p' "$T/os4/log" | grep -m1 '^   page')"; exit 1; }
grep -q '"trackName":"tune"' "$T/os4/p/store.json" || { echo "FAILED, run $n: Esc in the editor saved the name"; exit 1; }
