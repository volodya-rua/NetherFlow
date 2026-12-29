# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The themes' runs (read in by smoke.sh: they use its go, $T, $NET and the stand-in it started). Each theme put on from
# the mood menu's cards or from Settings › Theme: its own scene drawn (the log counts the frames it was given to the
# backdrop), its timeline and faces, its extras; kept when the app starts again; Tactical's agents; NetherFlow's own
# look again at the end. The cards at 1280 x 800: NetherFlow 483,153 · Stickman 635,153 · Spider 786,153 · Blocks
# 483,245 · Tactical 635,245 · Ops 786,245 · Redline 483,340 Glass 635,340.
theme_drawn() {
    grep -qE "theme $1 \| scene $1 \| .* drawn [1-9][0-9]* frames" "$T/log" || { echo "FAILED, run $n: $1's own scene wasn't drawn"; grep "   theme " "$T/log" | tail -n 3; exit 1; }
}
# the mood menu's Stickman card: its scene (the stick figures stand on its timeline, Pencil), its faces; the moods give
# way to its note
go "set:Mood=Auto,moods,look,click:635:187,look,look" 4 'theme - |' 'theme Stickman | scene Stickman | bar Pencil' 'face Permanent Marker / Permanent Marker / Special Elite' 'mood Auto now Stickman'
theme_drawn Stickman
# (started again: kept) Settings › Theme: Spider
go "look,settings,set:Theme=Spider,look,key:Escape,look,look" 4 'theme Stickman | scene Stickman | bar Pencil' 'theme Spider | scene Spider | bar Web'
theme_drawn Spider
# Spider's sound effects: a song playing, on the stage (none on home), a word in a burst on a big kick
go "find:crystal,look,look,look,result:0,key:Escape,look,look,look,look,look,look,look,look,look,look,look,look" 8.5 'theme Spider | scene Spider'
grep -qE "   sfx (POW|BAM|WHAM|ZAP|KRAK|BOOM|THWIP|SNAP|WHOOSH)!" "$T/log" || { echo "FAILED, run $n: no sound effect on the beat"; grep "   sfx" "$T/log" | tail -n 3; exit 1; }
# the Blocks card
go "moods,click:483:272,look,look" 3.5 'theme Blocks | scene Blocks | bar XP | q ' 'face Press Start 2P / VT323 / VT323'
theme_drawn Blocks
# the rest each way: Stickman, Blocks and Ops from Settings › Theme, Spider's card
go "settings,set:Theme=Stickman,look,set:Theme=Blocks,look,set:Theme=Ops,look,key:Escape,moods,click:786:187,look" 5.8 'theme Stickman | scene Stickman' 'theme Blocks | scene Blocks' 'theme Ops | scene Ops' 'theme Spider | scene Spider'
# (every program made for a pick is let go once the menu's been shut a second — 30 for a person — but the one on screen;
# one picked after that is made again)
NETHERFLOW_PICK_REST=1 go "moods,rest:3,set:Theme=Blocks,look,key:Escape,rest:4,look,set:Theme=Ops,look,look,look" 14 'theme Blocks | scene Blocks' 'frames | programs 1' 'theme Ops | scene Ops'
theme_drawn Ops
# Settings › Theme: Tactical — the agent by the lyrics is the song's own (its picture made and slid in); then one picked
go "settings,set:Theme=Tactical,key:Escape,look,look,look,look,look,agent:Kestrel,look,look,look,look,look" 7 'theme Tactical | scene Tactical | bar Tactical' 'pick Each song | drawn true' 'agent Kestrel | pick Kestrel | drawn true'
theme_drawn Tactical
# (started again: Kestrel kept) Each song again, Crystal Clear playing: its own agent; its chorus (21 s) a round banner
go "look,find:crystal,look,look,look,result:0,key:Escape,agent:Each song,look,seek:0.19,look,look,look,look,look,look,look" 8 'agent Kestrel | pick Kestrel' 'agent Halcyon | pick Each song | drawn true' 'banner ACE'
# the Ops card: a chorus is the blue team's round; near the end of a song over 90 s, its final 40 seconds, once
go "moods,click:786:272,key:Escape,find:crystal,look,look,look,result:0,key:Escape,look,seek:0.19,look,look,look,look,look,look,seek:0.7,look,look" 9.5 'theme Ops | scene Ops | bar Ops' 'ops | banner BLUE TEAM WINS | bomb false' 'ops | banner FINAL 40 SECONDS | bomb true'
theme_drawn Ops
# the Redline card: Extreme+ put on with it; a song playing: the dash's gear and speed, the needle on the bass
go "moods,click:483:361,look,key:Escape,find:crystal,look,look,look,result:0,key:Escape,look,look,look,look" 6.5 'theme Redline | scene Redline | bar Lap | q Extreme+' 'dash | gear 1 |'
theme_drawn Redline
# (started again: kept, at Extreme+) another quality picked: Redline off, NetherFlow's own look
go "look,moods,set:Background quality=Balanced,look" 3 'theme Redline | scene Redline' "said Redline is for Extreme+ only: back to NetherFlow's own look" 'theme - |' 'q Balanced'
# Redline from Settings › Theme too (Extreme+ again), NetherFlow's own there, and the quality as it was
go "settings,set:Theme=Redline,look,set:Theme=NetherFlow,set:Background quality=Balanced,look" 3.6 'theme Redline | scene Redline | bar Lap | q Extreme+' 'theme - |'
# a theme again, then Glass (its look alone: the background, the mood and the timeline stay);
# NetherFlow's card: the moods, the backgrounds and timeline as kept
go "moods,click:635:272,look,click:635:361,look,click:483:187,look" 4 'theme Tactical' 'theme Glass |' 'theme - |' 'moods 4 rows | mood Auto now'
# a profile kept with the first Glass theme and its rows: Glass, its background and mood as kept;
# Settings the plain list, Timeline and Lyrics font there as NetherFlow has them;
# nothing else in it lost
rm -rf "$T/pglass"; mkdir -p "$T/pglass"
printf '%s' '{"netherflow.skin":"Glass","netherflow.glasskind":"Clear","netherflow.glass":"Tinted","netherflow.glasslight":"On","netherflow.gldock":"Frosted:70","netherflow.glpanel":"Clear:20","netherflow.mood":"Ember","netherflow.theme":"Aurora","netherflow.setmode":"Advanced","netherflow.jump":"15"}' > "$T/pglass/store.json"
TNET=$NET
NET="$TNET --profile $T/pglass"
go "look,settings,look,key:Escape,moods,look" 3.5 'presets now theme Glass | mood Ember | background Aurora' '| scene Aurora | bar Spectrum' 'jump 15' \
    'plain: Settings, Presets, Customize, Tiles, Update, Update notifications, Privacy, Interface size, Top buttons, Button shape, Panels, Opening animation, Home, Daily lines, Search on Home, Show, Layout, Hide controls, Frosted background, Frosted panels, Animations when paused, Paused screen, Lyrics animation, Lyrics font, Emoji font, Beat style, Beat on the screen edges, Timeline, Volume slider, Play button words, Quality tag, Lyrics size, Lyrics alignment, Song parts, Romanize lyrics, Lyrics overlay, Skip back / forward, Double-click to pause, Autoplay, Open the player when a song starts, Instant start, Kept song starts, AI karaoke, Voice pack, Mic button, Hey NetherFlow, Lyrics timing, Smooth mix, Sync, Download music videos, Liked songs offline, Imported playlists, Folders on the home screen, Discord status, Listen together requests, Island, Island look, Island glow, Island size, Island beat, Island cover, Island background, Island position, Hold to move, Cursor, Drive mode, Keyboard focus' \
    'mood Ember now Ember | bgbeat false | bg Aurora'
NET=$TNET
python -c "import json, sys; d = json.load(open(sys.argv[1], encoding='utf-8')); sys.exit(not all(d.get('netherflow.' + k) == v for k, v in [('mood', 'Ember'), ('theme', 'Aurora'), ('setmode', 'Advanced'), ('jump', '15')]))" "$T/pglass/store.json" ||
    { echo "FAILED, run $n: a profile kept with Theme Glass lost something"; cat "$T/pglass/store.json"; exit 1; }
# the lyrics after a theme change (the user's pictures, 20 Dec: Tactical's lines broken white blocks, Stickman's a brown
# blur): Scroll's lines, laid out once, laid out again in the font atlas egui starts over as Stickman's paper comes and
# goes, and at a new pixel scale — after each theme to each, from Settings › Theme and from the mood menu's cards, and
# the interface size changed and back, the sung line's letters as kept are the ones egui lays out in that frame
fresh() {
    grep -q 'Scroll: [0-9]* lines' "$T/log" || { echo "FAILED, run $n: no Scroll lyrics drawn"; exit 1; }
    grep -o 'Scroll: [0-9]* lines.*' "$T/log" | grep -v 'letters fresh true' | grep . && { echo "FAILED, run $n: Scroll's lines kept from an old font atlas or pixel scale"; exit 1; }
    :
}
sw=""; for th in Stickman Tactical Ops Stickman Spider Blocks Stickman Redline NetherFlow; do sw="$sw,settings,set:Theme=$th,key:Escape,stage,look,look"; done
cards=""; for c in 635:272 635:187 786:272 483:187 635:187; do cards="$cards,moods,click:$c,key:Escape,stage,look,look"; done # (Tactical, Stickman, Ops, NetherFlow, Stickman)
go "set:Show=Lyrics,set:Lyrics animation=Scroll,find:crystal,look,look,look,result:0,look,look,stage,look,seek:0.12,look,look$sw$cards,settings,set:Interface size=125%,look,key:Escape,stage,look,look,settings,set:Interface size=100%,key:Escape,stage,look,look" 46 'theme Stickman' 'theme Tactical' 'theme Redline' 'theme Ops' 'size 125% | zoom 1.25'
for th in Stickman Tactical Ops Spider Blocks Redline NetherFlow; do
    sed -n "/^do set:Theme=$th/,/^do set:Theme=/p" "$T/log" | grep -q 'Scroll: [0-9]* lines' || { echo "FAILED, run $n: no Scroll lyrics drawn after $th"; exit 1; }
done
for c in 635:272 635:187 786:272 483:187; do
    sed -n "/^do click:$c/,/^do moods/p" "$T/log" | grep -q 'Scroll: [0-9]* lines' || { echo "FAILED, run $n: no Scroll lyrics drawn after the card at $c"; exit 1; }
done
fresh
[ "$(grep -o 'Scroll: [0-9]* lines.*atlas [0-9]*' "$T/log" | grep -o '[0-9]*$' | sort -u | wc -l)" -ge 3 ] || { echo "FAILED, run $n: the font atlas's rebuilds (Stickman's paper on and off) weren't seen"; exit 1; }
# (started again in Stickman, Scroll kept: a theme picked at the start, its lyrics as crisp) then the look as it was
go "find:crystal,look,look,look,result:0,look,look,stage,look,seek:0.12,look,look,settings,set:Theme=NetherFlow,set:Lyrics animation=Classic,look" 9 'theme Stickman' 'theme - |'
fresh
