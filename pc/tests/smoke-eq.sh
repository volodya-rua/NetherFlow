# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the equalizer (eq.rs; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# the header's Equalizer button opens its panel; Rock pressed is the curve, and the engine is told; the 250 point
# dragged to the graph's foot is -12 (Custom); Esc shuts it
go "click:1155:40,look,click:1036:219,look,drag:883:398:883:478,look,key:Escape,look" 5 'panel Some(Eq)' \
    'eq on true | preset Rock | g [5, 4, 2, 0, -1, 0, 1, 3, 4, 4] | by style On | engine {"g":[5,4,2,0,-1,0,1,3,4,4],"on":true,"op":"eq"}' \
    'eq on true | preset Custom | g [5, 4, 2, -12, -1, 0, 1, 3, 4, 4] | by style On' 'panel None'
# (started again: kept, and told to the engine at once) By style: a found song's genre (Pop) is its preset; the
# switch turns it off
go "look,search,type:crystal,look,look,look,result:0,look,look,look,eq,click:1178:140,look" 7 \
    'eq on true | preset Custom | g [5, 4, 2, -12, -1, 0, 1, 3, 4, 4] | by style On | engine {"g":[5,4,2,-12,-1,0,1,3,4,4],"on":true,"op":"eq"}' \
    'eq on true | preset Pop | g [-1, 0, 1, 3, 3, 2, 0, -1, 0, 1]' 'eq on false | preset Pop'
# By style off: the one set by hand everywhere again; then the panel's Flat, kept for next time
go "eq,look,eqset:By style=Off,look,click:736:219,look" 4 'by style Off' 'eq on true | preset Flat | g [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | by style Off'
go "look" 2 'eq on true | preset Flat | g [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] | by style Off | engine {"g":[0,0,0,0,0,0,0,0,0,0],"on":true,"op":"eq"}'
# the stand-in's song playing: Loudness's Levelled turns it down by its own level (1.5 dB: 0.841); the rows' first line
# says what plays; Quality's Normal asks for the song again, at that quality, from where it was
go "search,type:crystal,look,look,look,result:0,look,look,look,eqset:Loudness=Levelled,look,eq,look,eqset:Quality=Normal,look,look,look,look" 7 \
    'sound quality Best | loudness Levelled | level 0.841 | now from YouTube, Opus at 96 kbps | tag YouTube | Opus 96 | here false | lossless false' 'sound quality Normal | loudness Levelled | level 0.841'
asked=$(grep -c "^stream Crystal Clear" "$T/log")
[ "$asked" = 2 ] || { echo "FAILED: Quality's Normal asked for the song playing $asked times, not 2"; exit 1; }
# (started again: kept; a demo song is a file — no stream, no level) both back as they were
go "look,eqset:Quality=Best,eqset:Loudness=Original,look" 3 'sound quality Normal | loudness Levelled | level 1 | now ' 'sound quality Best | loudness Original | level 1'
# the sound's tools, each told to the engine (its fx): the panel's wheel down to its last row, Night mode's On pressed;
# Loudness at low volume follows the volume (Orbit: smoke-small.sh). (Play on, the
# first row, is there only on a computer with more than one output — never in a test run, so the rows stand alike on
# every computer: outputs 0.)
go "eq,eqset:360 sound=Wide,eqset:Crossfeed=Strong,eqset:Clarity=On,page:Night mode,look,look,click:787:361,look,eqset:Loudness at low volume=On,vol:0.7,look" 6 \
    'sound tools 360 Wide | crossfeed Strong | clarity On | low volume Off | night On | ' \
    'engine {"clarity":true,"cross":"Strong","level":0.7,"lowvol":0.077,"night":true,"op":"fx","sing":0,"space":"Wide"}'
# the headphones' correction (AutoEq's, from the stand-in's: tests/standin_eq.py): Pick yours pressed, a name typed in
# its box; a model starred goes first; one with nothing in its correction and one with no file say why; one that has
# it is the correction, told to the engine, and Correction strength at 50 halves it
rm -f "$T/net.log"
go "eq,page:Headphones,look,look,click:1150:241,look,type:testers,look,look,hpstar:Testers Two Pro,look,hppick:Testers Two Pro,look,look,hppick:Studio Monitor 7,look,look,hppick:Testers One,look,look,eqset:Correction strength=50,look" 9.5 \
    'list open | index 3 | found [Testers One, Testers Two Pro] | starred 0' 'found [Testers Two Pro, Testers One] | starred 1' \
    "note Couldn't get it: no correction for these." "note Couldn't get it: its correction didn't load." \
    'headphones Testers One | by oratory1990 | filters 4 | preamp -6.2 | strength 100 | list shut' 'said Corrected for Testers One' \
    'engine {"f":[["lowshelf",105.0,5.5,0.7],["peaking",180.0,-3.1,0.8],["peaking",3200.0,4.0,2.0],["highshelf",10000.0,-2.5,0.7]],"op":"hp","pre":-6.2}' \
    'strength 50 | list shut | index 3 | found [Testers Two Pro, Testers One] | starred 1 | note - | engine {"f":[["lowshelf",105.0,2.75,0.7],["peaking",180.0,-1.55,0.8],["peaking",3200.0,2.0,2.0],["highshelf",10000.0,-1.25,0.7]],"op":"hp","pre":-3.1}'
asked=$(grep -c "INDEX.md" "$T/net.log")
[ "$asked" = 1 ] || { echo "FAILED: AutoEq's index was asked for $asked times, not once"; cat "$T/net.log"; exit 1; }
# (started again: kept — the engine told at once, the list not asked for till it's shown) Off: no correction
go "look,hpoff,look" 2.5 'headphones Testers One | by oratory1990 | filters 4 | preamp -6.2 | strength 50 | list shut | index - | found [] | starred 1 | note - | engine {"f":[["lowshelf",105.0,2.75' \
    'headphones None | by - | filters 0 | preamp null | strength 50 | list shut | index - | found [] | starred 1 | note - | engine {"f":[],"op":"hp","pre":0}'
# (started again: kept) all off again
go "look,eqset:360 sound=Off,eqset:Crossfeed=Off,eqset:Clarity=Off,eqset:Night mode=Off,eqset:Loudness at low volume=Off,vol:1,look" 3.5 \
    'sound tools 360 Wide | crossfeed Strong | clarity On | low volume On | night On | outputs 0 | play on Default | engine {"clarity":true,"cross":"Strong","level":0.7,"lowvol":0.077,"night":true,"op":"fx","sing":0,"space":"Wide"}' \
    'sound tools 360 Off | crossfeed Off | clarity Off | low volume Off | night Off | outputs 0 | play on Default | engine {"clarity":false,"cross":"Off","level":1.0,"lowvol":-1.0,"night":false,"op":"fx","sing":0,"space":"Off"}'
# the search line at Back's right (pfind.rs): "rock" leaves the one preset (and no band: found 1), pressed it's the
# preset; "k" the presets and bands with a k (Rock and the 1K to 16K points: 6); nothing named so says so; Esc clears
# first, the next shuts the panel
go "eq,key:ctrl+f,type:rock,look,look,click:736:219,look,key:Escape,look,key:ctrl+f,type:k,look,look,key:Backspace,type:zzzz,look,look,key:Escape,look,key:Escape,look" 11.5 \
    'find eq "rock" | found 1' 'eq on true | preset Rock' 'find eq "k" | found 6' 'find eq "zzzz" | found 0' 'find eq "" | found' 'panel None'
[ "$(awk '/^do key:Escape/ { c++ } c >= 1 && c < 3 && /panel None/ { k++ } END { print k + 0 }' "$T/log")" = 0 ] || { echo "FAILED, run $n: the first Esc closed the Equalizer with words in its search line"; exit 1; }
# the six tools on at once, at half the volume: each told to the engine (the volume too — Night mode and Feel the bass
# take it out —, and Loudness at low volume's amount, 6 dB down); Drift off's and Wake up's own (any number of minutes,
# any time of day: − and + under the choices). Started again: kept (Drift off's timer isn't: it doesn't outlive the
# app); a time of the user's that's none of the row's is theirs too. Then all off: the sound as it was
go "eq,eqset:Crossfeed=Light,eqset:Clarity=On,eqset:Loudness at low volume=On,eqset:Night mode=On,eqset:Singer close=In front,eqset:Feel the bass=Strong,vol:0.5,page:Wake up,eqset:Drift off=Your own 25 min,eqset:Wake up=Your own 06:47,look,look" 6 \
    '"bass":"Strong","clarity":true,"cross":"Light","level":0.5,"lowvol":0.151,"near":"In front","night":true,"op":"fx"' 'drift Your own | wake Your own | own 25 min, 06:47 |'
go "look,eqset:Wake up=07:00,look,eqset:Wake up=Your own,look,eqset:Drift off=Your own,eqset:Wake up=05:10,look" 5 \
    'crossfeed Light | clarity On | low volume On | night On |' '"bass":"Strong","clarity":true,"cross":"Light",' '"near":"In front","night":true,"op":"fx"' \
    'drift Off | wake Your own | own 25 min, 06:47 |' 'drift Off | wake 07:00 | own 25 min, 06:47 |' 'drift Off | wake Your own | own 25 min, 06:47 |' \
    'drift Your own | wake Your own | own 25 min, 05:10 |'
go "eqset:Crossfeed=Off,eqset:Clarity=Off,eqset:Loudness at low volume=Off,eqset:Night mode=Off,eqset:Singer close=Off,eqset:Feel the bass=Off,eqset:Wake up=Off,eqset:Drift off=Off,vol:1,look" 6 \
    '"clarity":false,"cross":"Off","level":1.0,"lowvol":-1.0,"night":false,"op":"fx","sing":0,"space":"Off"}' 'drift Off | wake Off | own 25 min, 05:10 |'
# the Audio profile's sliders: Gaming picked, its Level's ball dragged near the left end (-14 dB), the pages kept still
# under it — told to the engine with the profile; kept for Gaming alone (Work at its own), and started again, told at
# once; moved back to its own (-6), forgotten
go "eq,eqset:Audio profile=Gaming,page:Audio profile,look,look,look,look,look,look,drag:1030:496:900:496,look" 7 \
    '"profile":"Gaming","snap":false,"tune":{}' '"profile":"Gaming","snap":false,"tune":{"level":-14.0}' 'swipe eq | page 6/6 Sound 4 | pos 5.00'
go "look,eqset:Audio profile=Work,look,eqset:Audio profile=Gaming,eqset:Profile tune=level=-6,look" 4 \
    '"profile":"Gaming","snap":false,"tune":{"level":-14.0}' '"profile":"Work","snap":false,"tune":{}' '"profile":"Gaming","snap":false,"tune":{}'
go "look,eqset:Audio profile=Off,look" 3 '"profile":"Gaming","snap":false,"tune":{}' 'profile Off'
# Gaming pressed on its page, as a hand does it: its sliders open under it, on that page (Wake up's, with room for them
# since the panels end over the bar's time and volume, 23 Dec: no glide to a next page at this size)
go "eq,page:Audio profile,look,look,look,look,look,look,click:804:399,look,look,look,look,eqset:Audio profile=Off,look,look,look" 9 \
    'swipe eq | page 6/6 Sound 4 | pos' '"profile":"Gaming","snap":false,"tune":{}' 'swipe eq | page 6/6 Sound 4 | pos 5.00' 'profile Off'
# your own presets (Add): the bands as they are kept under the name typed (a plain one to start), listed and picked as
# the app's are; a name the app's has gets a number; the × on one removes it (its bands stay, as Custom); kept
go "eq,eqset:By style=Off,preset:Flat,band:0:6,eqadd,look,eqname:Late night,eqkeep,look,eqadd,eqname:Rock,eqkeep,preset:Rock,look,preset:Late night,look" 10 \
    'naming Some("My preset 1")' 'eq mine Late night [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] | naming None' 'eq mine Late night [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] / Rock 2 [6, 0, 0, 0, 0, 0, 0, 0, 0, 0]' \
    'eq on true | preset Rock | g [5, 4, 2' 'eq on true | preset Late night | g [6, 0, 0, 0, 0, 0, 0, 0, 0, 0]'
go "look,eq,look,look,click:976:291,look,look,eqremove:Rock 2,look" 7 'eq mine Rock 2 [6' 'eq on true | preset Custom | g [6, 0, 0, 0, 0, 0, 0, 0, 0, 0]' 'eq mine  | naming None'
# By style for a song that came with no style (a YouTube link's, as most are: Night Drive by Neon & the 808s): your own
# while its style is looked up — once, at Apple's, by its name and artist —, then its style's preset (Electronic), said
# on By style's row; 360 sound and Night mode stay on all along. The next song's (Autoplay's pick) looked up 15 s in:
# Next, and its preset is on as it starts
rm -f "$T/net.log"
go "eqset:By style=On,eqset:360 sound=Wide,eqset:Night mode=On,search,type:https://music.youtube.com/watch?v=vid00001006,look,look,look,look,look,look,look,look,look,look,look,look,rest:14,next,look,look,look" 10 \
    'preset Custom | g [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] | by style On | engine {"g":[6,0,0,0,0,0,0,0,0,0],"on":true,"op":"eq"} | song style "" | asking true | by hand false |' \
    'note This song: finding its style…' \
    'eq on true | preset Electronic | g [6, 5, 2, 0, -1, -1, 0, 2, 4, 5] | by style On | engine {"g":[6,5,2,0,-1,-1,0,2,4,5],"on":true,"op":"eq"} | song style "Electronic" | asking false | by hand false |' \
    'note This song: Electronic.'
[ "$(grep -c '^GET itunes.apple.com/search .*"term": "Night Drive' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: Night Drive's style wasn't asked for once"; grep itunes "$T/net.log"; exit 1; }
case "$(grep '^   sound tools' "$T/log" | tail -n 1)" in *'night On |'*'"night":true,"op":"fx","sing":0,"space":"Wide"}') ;; *) echo "FAILED, run $n: 360 sound or Night mode went with By style's preset"; exit 1 ;; esac
case "$(sed -n '/^do next/,$p' "$T/log" | grep -m1 '^do ')" in 'do next -> Night Drive'*|'') echo "FAILED, run $n: Next didn't play Autoplay's pick"; grep '^do ' "$T/log" | tail -n 4; exit 1 ;; esac
sed -n '/^do next/,$p' "$T/log" | grep -m1 '^   eq on' | grep -q '| asking false |' && ! sed -n '/^do next/,$p' "$T/log" | grep -q 'finding its style' \
    || { echo "FAILED, run $n: the next song's style wasn't looked up before it started"; sed -n '/^do next/,$p' "$T/log" | grep -E '^(do|   eq on)' | cut -c1-200; exit 1; }
# (started again: kept — its style known at once, not asked again) a preset pressed while it plays is its own from then
# on (and your own); another song has its own (Crystal Clear: set by hand in the second run); back, Rock again
go "search,type:https://music.youtube.com/watch?v=vid00001006,look,look,eq,preset:Rock,look,key:Escape,search,type:crystal,look,look,look,result:0,look,look,search,type:https://music.youtube.com/watch?v=vid00001006,look,look,look" 9 \
    'preset Electronic | g [6, 5, 2, 0, -1, -1, 0, 2, 4, 5] | by style On | engine {"g":[6,5,2,0,-1,-1,0,2,4,5],"on":true,"op":"eq"} | song style "Electronic" | asking false' \
    'eq on true | preset Rock | g [5, 4, 2, 0, -1, 0, 1, 3, 4, 4] | by style On | engine {"g":[5,4,2,0,-1,0,1,3,4,4],"on":true,"op":"eq"} | song style "Electronic" | asking false | by hand true |' \
    'note This song: as you set it.' \
    'eq on false | preset Pop | g [-1, 0, 1, 3, 3, 2, 0, -1, 0, 1] | by style On | engine {"g":[-1,0,1,3,3,2,0,-1,0,1],"on":false,"op":"eq"} | song style "Pop" | asking false | by hand true'
case "$(grep '^   eq on' "$T/log" | tail -n 1)" in *'preset Rock | g [5, 4, 2, 0, -1, 0, 1, 3, 4, 4] | by style On'*'by hand true'*) ;; *) echo "FAILED, run $n: Night Drive's own settings didn't come back with it"; exit 1 ;; esac
[ "$(grep -c '^GET itunes.apple.com/search .*"term": "Night Drive' "$T/net.log")" = 1 ] && ! grep -q 'asking true' "$T/log" || { echo "FAILED, run $n: a style known was asked for again"; grep itunes "$T/net.log"; exit 1; }
# By style off: your own again (the last set by hand: Rock) — 360 sound and Night mode as they were; then all off
go "look,eqset:By style=Off,look,eqset:360 sound=Off,eqset:Night mode=Off,look" 3 \
    'eq on true | preset Rock | g [5, 4, 2, 0, -1, 0, 1, 3, 4, 4] | by style Off | engine {"g":[5,4,2,0,-1,0,1,3,4,4],"on":true,"op":"eq"}' \
    'night On | outputs 0 | play on Default | engine {"clarity":false,"cross":"Off","level":1.0,"lowvol":-1.0,"night":true,"op":"fx","sing":0,"space":"Wide"}' \
    'sound tools 360 Off | crossfeed Off | clarity Off | low volume Off | night Off | outputs 0 | play on Default | engine {"clarity":false,"cross":"Off","level":1.0,"lowvol":-1.0,"night":false,"op":"fx","sing":0,"space":"Off"}'
# the player's sound button (sounds.rs; a listener's word, 28 Dec: only in a panel before): its menu by it; Orbit pressed
# is heard at once and the menu stays; Esc closes it, and a press outside; its last row is the Equalizer's panel, the
# menu gone
go "look,click:706:732,look,click:424:448,look,key:Escape,look,click:706:732,look,click:604:557,look,click:200:300,look,sound,look,click:480:681,look,eqset:360 sound=Off,eqset:Audio profile=Off,look" 9 \
    'sounds open true | on  | box 314,331 410x377 | button 706,732' 'sounds open true | on Orbit | box' 'sounds open false | on Orbit | box' \
    'sounds open true | on Orbit | Focus | box' 'sounds open false | on Orbit | Focus | box' 'panel Some(Eq)' '"space":"Orbit"' 'sounds open false | on  | box'
case "$(sed -n '/^do click:480:681/,$p' "$T/log" | grep -m1 '^   sounds ')" in *'open false'*) ;; *) echo "FAILED, run $n: the sound menu stayed over the Equalizer's panel"; exit 1 ;; esac
# (the Experimental panels: steps over the button instead, each as high as it has choices — spread/quick.rs —,
# the same presses)
go "set:Panels=Experimental,look,click:706:732,look,click:677:369,look,key:Escape,look,click:706:732,look,click:825:554,look,click:200:300,look,sound,look,click:1143:574,look,eqset:360 sound=Off,eqset:Audio profile=Off,look,set:Panels=Classic" 9.4 \
    'sounds open true | on  | box 632,265 579x360 | button 706,732' 'sounds open true | on Orbit | box' 'sounds open false | on Orbit | box' \
    'sounds open true | on Orbit | Focus | box' 'sounds open false | on Orbit | Focus | box' 'panel Some(Eq)' '"space":"Orbit"' 'sounds open false | on  | box'
case "$(sed -n '/^do click:1143:574/,$p' "$T/log" | grep -m1 '^   sounds ')" in *'open false'*) ;; *) echo "FAILED, run $n: the sound menu stayed over the Sound page"; exit 1 ;; esac
