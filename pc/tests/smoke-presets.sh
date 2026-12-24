# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Presets and settings shared as codes (presets.rs): read in by smoke.sh — its go, $T, $NET. Settings › Presets' three
# buttons each open their panel; a code made with two groups left out (Song page and lyrics, Playback), read in a fresh
# profile, used there: what it held in force, what it didn't hold left as it was, how things were kept as "Before …";
# a wrong code says why; a preset saved, shared, deleted at the second press.
NET0=$NET
rm -rf "$T/pp0" "$T/pp1"
NET="$NET0 --profile $T/pp0"
# (the song page's own Design layout — Volume dragged to the foot, kept past the limits as the designer keeps it — and
# Soul's word, kept already: a code carries them, "Before …" gives back the old)
mkdir -p "$T/pp0" && echo '{"netherflow.layout":{"name":"Design","win":[1280,800],"Song":[0,0.04,-68,1.2,0,0,false],"Lyrics":[1,0.5,0.45,1,0.9,0.7,false],"Time":[2,0.96,-36,1,0,0,true],"Volume":[2,0.9,13,1,0,0,false]},"netherflow.word.soul":"glow"}' > "$T/pp0/store.json"
go "settings,set:Presets=Share,look,key:Escape,look,set:Presets=Add a code,look,presetsclose,set:Presets=Your presets,look" 4.5 \
    'presets dlg Share | ticks 111111' 'presets dlg Add' 'presets dlg List'
go "set:Theme=Spider,set:Mood=Custom,set:Lyrics animation=NFF,set:Skip back / forward=17,set:Island look=Edge,set:Island colour=Pick=#abcdef,preset:Rock,eqset:360 sound=Orbit,presetname:Night drive,share:0134,look" 6.5 \
    'presets dlg Share | ticks 110110' 'did made ' 'presets code NF1-'
code=$(grep '^   presets code ' "$T/log" | tail -n 1 | sed 's/^   presets code //')
[ -n "$code" ] || { echo "FAILED: no code made"; exit 1; }
# (a fresh profile: the code read — its name, how many, its groups — then used; the groups left out stay as they were)
NET="$NET0 --profile $T/pp1"
go "presetadd,addcode:$code,look,look" 3 'read Night drive: ' ' settings — Theme and look, Mood and background, Island, Sound'
# (its own island colour, not in use: taken by the code's, and given back by "Before …")
go "set:Island colour=Pick=#123456,set:Island background=Black,presetadd,addcode:$code,addnow,look" 4 'did used "Night drive": applied ' '| skipped 0 |' 'islandcol #abcdef' \
    'presets now theme Spider | mood Custom | background Spider | anim Scroll | size 100 | island look Edge | jump 10 | 360 Orbit | eq true Rock' \
    'items 2: ^Before Night drive (' '/ Night drive (' '| soul word "glow" | no design' 'layout Classic |'
# (Before takes it back; a wrong code and a newer one say why; a preset saved, shared, deleted at its second press only)
go "usepreset:0,look,presetadd,addcode:hello,look,look,addcode:NF9-abc,look,look" 6.5 'presets now theme NetherFlow | mood Auto' 'islandcol #123456' '| soul word "" |' '| read That isn'"'"'t a NetherFlow settings code |' '| read This code is from a newer NetherFlow'
go "presetname:Mine,presetsave,look,sharepreset:0,look,presetdel:0,look,presetdel:0,look" 6.5 'saved "Mine": ' 'presets dlg Share' 'deleted "' 
# (the look and the song page shared: in a profile with a Design layout and a word of its own, the code's are in force,
# as they fit there (Volume held to its limits, as the app shows it; the theme's own background, Spider, dropped without
# the theme); Before: its own again, its part kept past the limits too)
NET="$NET0 --profile $T/pp0"
go "share:12,look" 3 'layout Design |' 'presets code NF1-'
code=$(grep '^   presets code ' "$T/log" | tail -n 1 | sed 's/^   presets code //')
rm -rf "$T/pp2" && mkdir -p "$T/pp2"
echo '{"netherflow.layout":{"name":"Design","win":[1280,800],"Song":[0,0.1,0.3,1,0,0,false],"Volume":[0,0.05,9,1,0,0,false]},"netherflow.word.soul":"home"}' > "$T/pp2/store.json"
NET="$NET0 --profile $T/pp2"
go "presetadd,addcode:$code,addnow,look" 4 'did used "' '(1 skipped) |' '| skipped 1 |' '| soul word "glow" | design of 4 parts' 'layout Design | design false |'
go "usepreset:0,look" 3 '| soul word "home" | design of 2 parts' 'layout Design | design false |'
NET=$NET0
# Add (Settings › Presets' first): ticked by group as Share's, named (a plain name to start); Add keeps it as a new preset
rm -rf "$T/pp3"
NET="$NET0 --profile $T/pp3"
go "settings,set:Presets=Add,look,presetname:Road trip,presetsave,look" 4 'presets dlg Save | ticks 111111' 'did saved "Road trip": ' 'presets dlg None' 'items 1: Road trip ('
NET=$NET0
