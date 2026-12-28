# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The lyrics' runs (read in by smoke.sh: they use its go, $T, $NET and the stand-in it started — tests/standin_lyrics.py
# answers as the lyric hosts do, with made-up words).
# Crystal Clear: the open database's timed lines, word by word from the AMLL TTML DB; the intro before its first line,
# then the break in the middle of it
go "set:Lyrics size=Normal,set:Lyrics alignment=Left,find:crystal,look,look,look,result:0,look,look,look,look,look,seek:0.5,look,look" 8 \
    'lyrics Crystal Clear | word-synced lyrics | lines 24 | words true | from The Testers — Crystal Clear (AMLL)' '| shows intro | size Normal | align Left' 'line 12 "" | shows lines'
# the song map: its third row (the chorus) pressed — the song from a moment before its first line
go "find:crystal,look,look,look,result:0,look,look,look,look,look,section:2,look,look" 7 'line 4 "Crystal clear, crystal clear" | shows lines'
# Clear Water: word by word only at the second lyric service (its packed file read); Glass Harbour: plain words alone —
# its cover by itself, V: its words to read along, aligned and sized as the rows say; Tide and Tether: none anywhere — V:
# why
go "find:clear water,look,look,look,result:0,look,look,look,look,look" 5.5 'lyrics Clear Water | word-synced lyrics | lines 8 | words true | from The Testers — Clear Water (Kugou)'
go "set:Lyrics size=Small,set:Lyrics alignment=Center,find:glass harbour,look,look,look,result:0,look,look,look,look,view,look" 6.5 \
    'lyrics Glass Harbour | plain lyrics | lines 6 | words false | from The Testers — Glass Harbour | line - | shows cover | size Small | align Center' 'shows sheet | size Small | align Center'
go "set:Lyrics size=Normal,set:Lyrics alignment=Left,find:tide and tether,look,look,look,result:0,look,look,look,look,look,view,look" 6.5 'lyrics Tide and Tether | no lyrics found | lines 0' 'shows message | size Normal | align Left'
# V, the song's cover pressed, round in three: the lyrics, the cover, the Visualiser, the lyrics again; a song with no
# timed words as long a round, none left out: its cover by itself, why there are none, the Visualiser, its cover again
round() { # <song> <what it should go through>
    go "find:$1,look,look,look,result:0,look,look,look,look,look,seek:0.5,look,view,look,view,look,view,look" 9
    local was; was=$(sed -n '/^do seek/,$p' "$T/log" | grep "^   lyrics .* | view " | sed -E 's/.*shows ([a-z]*) .*view ([A-Za-z]*).*/\2 \1/' | uniq | tr '\n' ',')
    [ "$was" = "$2" ] || { echo "FAILED, run $n: V went $was not $2"; exit 1; }
}
round crystal "Lyrics lines,Cover lines,Visualiser lines,Lyrics lines,"
round "tide and tether" "Lyrics cover,Lyrics message,Visualiser cover,Lyrics cover,"
# …and the song left from last time, its words not looked for till Play: its cover and the Visualiser, never a press that
# does nothing
for acts in "search,type:crystal,wait:quick false,look,result:0,rest:2,look" "rest:1,stage,look,view,look,view,look"; do
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$T/left" --log "$T/log" $NET --do "$acts" --quit 7 || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; tail -n 20 "$T/log"; exit 1; }
    echo "ok $n: $acts"
done
was=$(sed -n '/^do stage/,$p' "$T/log" | grep -o '| view [A-Za-z]*$' | uniq | tr -d '\n')
[ "$was" = "| view Lyrics| view Visualiser| view Lyrics" ] || { echo "FAILED, run $n: with the song left from last time V went $was"; exit 1; }
