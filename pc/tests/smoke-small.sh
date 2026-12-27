# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- small finishing touches (read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# 360 sound's Orbit: sent to the engine as the page sends it (no "ears": the engine's own head model turns it); kept
go "eq,eqset:360 sound=Orbit,look" 2.5 'sound tools 360 Orbit' '"op":"fx","sing":0,"space":"Orbit"'
go "look,eqset:360 sound=Off,look" 2.5 'sound tools 360 Orbit' '"space":"Off"'
# home's folders: Settings' own row (Advanced: its page reached by the row's name, its On at 949,204), its On pressed;
# kept, and Off again by its name
go "settings,set:Settings=Advanced,set:Show=Lyrics,page:Folders on the home screen,look,look,click:949:204,look" 5 '| folders false |' '| folders true |'
go "settings,look,set:Folders on the home screen=Off,look" 2.5 '| folders true |' '| folders false |'
# Edit order by the keys (a playlist of its own, in a profile of its own, Keyboard focus On in it: Off, the default, a
# pressed handle doesn't keep the keys — kbd.rs): the second song's handle pressed, ↑ takes it to the top, ↓ ↓ two places
# down, ↑ ↑ back; Done; (started again) the order kept
mkdir -p "$T/k"
T="$T/k" go "set:Keyboard focus=On,newlist:Keys,addall:0,editorder,look,click:1190:548,key:ArrowUp,look,key:ArrowDown,key:ArrowDown,look,key:ArrowUp,key:ArrowUp,look,editorder,look" 8 'shown 8 | first'
seq=$(grep "^   shown" "$T/k/log" | sed 's/.*| first \(.*\) | order .* | edit \(.*\)/\1 \2/' | uniq | tr '\n' '/')
[ "$seq" = "- false/Crystal clear false/Crystal clear true/नया गीत true/Crystal clear true/नया गीत true/नया गीत false/" ] || { echo "FAILED, run $n: Edit order by the keys went $seq"; exit 1; }
T="$T/k" go "list:0,look" 2.5 'shown 8 | first नया गीत | order Custom | edit false'
# Open on YouTube (a test run: only a line in the log, never a browser; a profile of its own): the playing song's ⋯,
# its last entry — the upload it plays; 10 s on, from there; a found song not played: its upload as the search found it
mkdir -p "$T/y"
T="$T/y" go "search,type:crystal,look,look,look,result:0,look,look,look,click:870:731,look,click:697:641,look,skip:10,source,search,type:crystal,look,look,look,source:3,look,look" 10 \
    'open https://www.youtube.com/watch?v=vid00001001' 'open https://www.youtube.com/watch?v=vid00001001&t=1' 'open https://www.youtube.com/watch?v=vid00001102'
# no internet: a search for it there
NET= T="$T/y" go "recent:0,source,look" 2.5 'open https://www.youtube.com/results?search_query=The%20Testers%20Crystal%20Clear'
# an artist's page by the keys: ↓ to Play all, ↓ ↓ to Radio, Enter — their best-known song's radio, in the page's
# words; an album's page: ↓ ↓ to its second, ↑ back to its first (a profile of its own with Keyboard focus On: Off, the
# default, the arrows never put the keys on a page's buttons — kbd.rs)
mkdir -p "$T/r/p" && printf '{"netherflow.kbdfocus":"On"}' > "$T/r/p/store.json"
T="$T/r" go "search,type:crystal,look,look,look,look,artist:0,look,look,key:ArrowDown,look,key:ArrowDown,key:ArrowDown,look,key:Enter,look,look" 8 \
    '| keys 0 of 11' '| keys 2 of 11' 'said Radio: Crystal Fen, and songs like it' 'radio from Crystal Garden | added' '| station true'
T="$T/r" go "search,type:crystal,look,look,look,look,album:0,look,look,key:ArrowDown,key:ArrowDown,look,key:ArrowUp,look" 7 '| keys 1 of 14'
seq=$(grep "^   album " "$T/r/log" | sed 's/.*| keys \([^ ]*\) of .*/\1/' | uniq | tr '\n' ' ')
[ "$seq" = "- 1 0 " ] || { echo "FAILED, run $n: an album's page's keys went $seq"; exit 1; }
# adding songs to a playlist (a profile of its own): Search left by Back (Esc: home at once) (a page takes no shortcut keys, L included: the
# page's keys go to its top dialog; once a press beside the box
# took the keys off it) — adding ends, and that playlist's page opens again, as by Back; not the library's front page
mkdir -p "$T/a"
T="$T/a" go "newlist:Adding,look,addsongs:0,look,type:crystal,look,look,look,click:640:36,look,back,look,look" 7 '| adding Adding' 'page Some(Playlist('
grep "^   page" "$T/a/log" | tail -1 | grep -q "page Some(Playlist(" && ! grep -q "page Some(Library)" "$T/a/log" || { echo "FAILED, run $n: Search left by Back while adding went to $(grep "^   page" "$T/a/log" | tail -1)"; exit 1; }
# covers kept between runs (a profile of its own), as the page's sw.js keeps them: a search's fetched and kept in the
# profile's covers folder; the same search again — none asked for, all from there; a found song played in the Cover
# view — its cover asked for at 600, as the page's player asks for it
mkdir -p "$T/c"
rm -f "$T/net.log"
T="$T/c" go "search,type:crystal,look,look,look,look,look,look" 4.5 'found "crystal" | quick false'
pics='mzstatic\.com\|googleusercontent\.com' # (Apple's covers, YouTube Music's)
kept=$(ls "$T/c/p/covers" | wc -l) asked=$(grep "$pics" "$T/net.log" | sort -u | wc -l)
[ "$kept" -gt 0 ] && [ "$kept" = "$asked" ] || { echo "FAILED, run $n: $kept covers kept of the $asked asked for"; exit 1; }
rm -f "$T/net.log"
T="$T/c" go "search,type:crystal,look,look,look,look,look,look" 4.5 'found "crystal" | quick false'
! grep -q "$pics" "$T/net.log" || { echo "FAILED, run $n: covers kept were asked for again"; grep "$pics" "$T/net.log"; exit 1; }
T="$T/c" go "set:Show=Cover,search,type:crystal,look,look,look,result:0,look,look,look" 5 'shows intro'
grep -q "mzstatic.*/600x600bb.jpg" "$T/net.log" || { echo "FAILED, run $n: the Cover view's cover wasn't asked for at 600"; exit 1; }
# which speakers: looked up as the equalizer's panel opens and every 3 s while it's open (one plugged in or out is
# noticed), never once it's shut — open 1 s to 6.2 s, then shut till 11 s: twice
go "eq,look,look,look,look,look,look,look,look,look,look,look,look,eq,look" 11 'panel None'
[ "$(grep -c "^speakers looked up" "$T/log")" = 2 ] || { echo "FAILED, run $n: the speakers were looked up $(grep -c "^speakers looked up" "$T/log") times, not twice"; exit 1; }
# Smooth mix with Loudness Levelled (a profile of its own): the two songs in the mix each at its own level, as the
# page's mixStep has them — the stand-in's streams are both 1.5 dB over: 0.841
mkdir -p "$T/m"
T="$T/m" go "eqset:Loudness=Levelled,search,type:crystal,look,look,look,result:0,look,look,look,look,set:Smooth mix=On,seek:0.85,$(printf 'look,%.0s' $(seq 1 34))look" 22 \
    'mix begins ' '| levels 0.841 0.841' 'mix done'
# a shared playlist's link opened again (profiles of their own: one shares it on the stand-in's relay, the other opens
# it): the playlist it made before, open at once and filled again — not a second one; a song taken out of it comes
# back, the rest aren't added twice
mkdir -p "$T/s1" "$T/s2"
T="$T/s1" go "newlist:Mine,addall:0,search,type:crystal,look,look,look,result:0,look,addto:0,list:0,share,look,look,look,look" 7.6 'share https://volodya-rua.github.io/NetherFlow/p/#s.'
link=$(grep -o 'share https://volodya-rua.github.io/NetherFlow/p/#s\.[A-Za-z0-9]*\.[A-Za-z0-9_-]*' "$T/s1/log" | tail -1 | cut -c7-)
T="$T/s2" go "openlink:$link,look,look,look,look" 3.5 'said Imported Mine: 9 songs, ready to play' 'lists ["Mine (9)"]'
T="$T/s2" go "openlink:$link,look,look,look,look" 3.5 'said Mine: looking for new songs in it…' 'said Mine: nothing new in it' 'lists ["Mine (9)"]'
! grep -qF '", "Mine' "$T/s2/log" || { echo "FAILED, run $n: the link opened again made a second playlist"; exit 1; }
T="$T/s2" go "addsongs:0,look,type:crystal,look,look,look,look,plus:0,look,back,look,openlink:$link,look,look,look,look" 7.5 'lists ["Mine (8)"]' 'said Mine: 1 new song added' 'lists ["Mine (9)"]'
! grep -qF '", "Mine' "$T/s2/log" || { echo "FAILED, run $n: the link opened again made a second playlist"; exit 1; }
