# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Romanized lyrics' runs (read in by smoke.sh: they use its go, $T, $NET and the stand-in it started — tests/standin_roman.py
# gives five songs words in other scripts). What the page's ROMAN shows for each line, run under node, is what's looked for.
# Crystal Morning, Korean timed by the word: Settings › Romanize lyrics On; its first line under the intro, then sung,
# each word by itself; a line with English in it
go "set:Romanize lyrics=On,find:crystal morning,look,look,look,result:0,look,look,look,look,look,look,look,seek:0.18,look,look" 8 \
    'lyrics Crystal Morning | word-synced lyrics' 'line - shown "achim haessal changmun wie" | shows intro' \
    'line 0 "아침 햇살 창문 위에" shown "achim haessal changmun wie" | shows lines' 'line 5 "Love you 사랑해" shown "Love you saranghae" | shows lines'
# (started again: kept) Crystal Lantern, kana and kanji timed by the line: the kanji as they are
go "find:crystal lantern,look,look,look,result:0,look,look,look,look,look,look,seek:0.075,look,look,seek:0.11,look" 7.5 \
    'lyrics Crystal Lantern | synced lyrics' 'line 2 "ちょっと まって ラーメン" shown "chyotto matte raamen"' 'line 3 "ありがとう 東京タワー" shown "arigatou 東京tawaa"'
# Crystal Window, Russian, in the cover view (its line under the song's name: the picture shots/roman-cover-line-russian.png)
go "set:Show=Cover,find:crystal window,look,look,look,result:0,look,look,look,look,look,look,seek:0.11,look,look,set:Show=Lyrics,look" 7.5 \
    'lyrics Crystal Window | synced lyrics' 'line 3 "ЖИЗНЬ — ЭТО ПЕСНЯ" shown "ZhIZN — ETO PESNYa"'
# Crystal Meadow, Hindi and Punjabi timed by the word (the second service's packed file)
go "find:crystal meadow,look,look,look,result:0,look,look,look,look,look,look,seek:0.08,look,look,seek:0.172,look" 7.5 \
    'lyrics Crystal Meadow | word-synced lyrics' 'shown "main nahin hoon tere bina" | shows lines' 'shown "tere bina sacch jatt" | shows lines'
# Crystal Letters, Greek with no times: its cover, then V — its words to read along
go "find:crystal letters,look,look,look,result:0,look,look,look,look,look,view,look" 6 'lyrics Crystal Letters | plain lyrics' 'line - shown "Kalimera ilie moy" | shows sheet'
# Off again: the lines as they are (and kept so for the runs after these)
go "set:Romanize lyrics=Off,find:crystal morning,look,look,look,result:0,look,look,look,look,look,look,look" 6.5 'line 0 "아침 햇살 창문 위에" | shows lines'
