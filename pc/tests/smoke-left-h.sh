# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- The lyrics' text, its last details (the left-h part; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# tests/standin_left_h.py gives two songs words read right to left. (In a profile of their own: the one before is put back
# after, for the runs after these.)
mv "$T/p" "$T/p-before-left-h"
# the colour faces in the mood's colours, as the page's moodPalette turns them: Voxel's in Ember's hue, then Glaze's in
# Ruby's — each mood's a face of its own (shots/left-h-voxel-ember.png, shots/left-h-glaze-ruby.png)
go "set:Lyrics animation=Classic,set:Mood=Ember,set:Lyrics font=Voxel,find:crystal clear,look,look,look,result:0,look,look,look,seek:0.1,look,look,set:Mood=Ruby,set:Lyrics font=Glaze,look,look" 9 \
    'fonts Voxel |' '| tinted 1 for #ff4a1c #ffb21e |' 'fonts Glaze |'
grep -qE "fonts Glaze .*\| tinted [2-9] for #e0115f #ff8fab \|" "$T/log" || { echo "FAILED, run $n: Glaze wasn't given Ruby's colours"; grep "^   fonts" "$T/log" | tail -2; exit 1; }
# Disco's wider word gaps beyond the sung line — the line after it, the cover view's line —, and Waltz's sweep, wider either
# side of each word: room for its swashes (shots/left-h-disco-next.png, shots/left-h-waltz-sweep.png)
go "set:Mood=Auto,set:Lyrics font=Disco,find:crystal clear,look,look,look,result:0,look,look,look,seek:0.1,look,set:Show=Cover,look,look,set:Show=Lyrics,set:Lyrics font=Waltz,look,look" 9 \
    'fonts Disco |' 'fonts Waltz |'
# Crystal Static, Arabic and Urdu timed by the line: its long line under the song's name in the cover view, on two rows,
# each read right to left (shots/left-h-rtl-cover.png)
go "set:Lyrics font=Poster,set:Show=Cover,find:crystal static,look,look,look,result:0,look,look,look,look,look,look,seek:0.055,look" 7.5 \
    'lyrics Crystal Static | synced lyrics | lines 6' 'line 1 "يا حبيبي تعال نرقص' 'fonts Poster | scripts arab |' '| rtl rows 2'
# Crystal Signal, plain words: the sheet, a line too long for a row broken where it's written, each row read right to
# left (shots/left-h-rtl-sheet.png)
go "set:Show=Lyrics,find:crystal signal,look,look,look,result:0,look,look,look,look,look,view,look,look" 7.5 \
    'lyrics Crystal Signal | plain lyrics | lines 4' 'shows sheet' 'scripts arab urdu |' '| rtl rows 2'
# Settings › Romanize lyrics in the places built since it, with Crystal Morning's Korean: Atom's rings (the lines before
# and after, as the page's lyrDisp gives them), Extreme lyrics' shots, a story made from the line being sung
# (shots/left-h-roman-atom.png, shots/left-h-roman-extreme.png, shots/left-h-roman-story.png)
go "set:Romanize lyrics=On,set:Lyrics animation=Atom,find:crystal morning,look,look,look,result:0,look,look,look,look,look,look,look,seek:0.05,look,look" 9 \
    'line 1 "맑은 물이 흘러가요" shown "malgeun muli heulreogayo"' 'look Atom (3D) | Atom: '
go "set:Lyrics animation=Classic,set:Background quality=Extreme,set:Extreme lyrics=Music video,set:Extreme look=Slam,find:crystal morning,look,look,look,result:0,look,look,seek:0.05,look,look" 8 \
    'extreme laid out 1:0 Slam (slam) | Verse 1: picked' 'rows "MALGEUN'
go "set:Extreme lyrics=Off,set:Background quality=Balanced,find:crystal morning,look,look,look,result:0,look,look,look,look,look,look,look,seek:0.05,look,look,story,look,look,look,look,look,look,storyclose,look" 11.5 \
    'story "Crystal Morning" | scene | lyrics 9 timed | line "malgeun muli heulreogayo"'
rm -rf "$T/p"
mv "$T/p-before-left-h" "$T/p"
