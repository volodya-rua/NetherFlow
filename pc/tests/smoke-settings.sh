# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Settings' runs: read in by smoke.sh — its go, $T, $NET. The plain list, in the page's order (the page's sections, drawn
# under Glass alone, went with Glass: taken out at the user's word, 14 Dec). Each run's own profile comes after $NET's
# (the last --profile is the one taken).
NET0=$NET

# the plain list: Classic's rows, then all of them, in the page's order — Sync with phone now Sync
rm -rf "$T/ps0"
NET="$NET0 --profile $T/ps0"
go "settings,look,set:Settings=Advanced,look" 2.8 \
    'plain: Settings, Presets, Customize, Tiles, Update, Privacy, Interface size, Top buttons, Button shape, Panels, Opening animation, Daily lines, Search on Home, Show, Layout, Hide controls, Frosted background, Frosted panels, Animations when paused, Paused screen, Lyrics animation, Volume slider, Play button words, Quality tag, Lyrics size, Song parts, Double-click to pause, Autoplay, Smooth mix, Sync, Liked songs offline, Island' \
    'plain: Settings, Presets, Customize, Tiles, Update, Update notifications, Privacy, Interface size, Top buttons, Button shape, Panels, Opening animation, Home, Daily lines, Search on Home, Show, Layout, Hide controls, Frosted background, Frosted panels, Animations when paused, Paused screen, Lyrics animation, Lyrics font, Emoji font, Beat style, Beat on the screen edges, Timeline, Volume slider, Play button words, Quality tag, Lyrics size, Lyrics alignment, Song parts, Romanize lyrics, Lyrics overlay, Skip back / forward, Double-click to pause, Autoplay, Open the player when a song starts, Instant start, Kept song starts, AI karaoke, Voice pack, Mic button, Hey NetherFlow, Lyrics timing, Smooth mix, Sync, Download music videos, Liked songs offline, Imported playlists, Folders on the home screen, Discord status, Listen together requests, Island, Island look, Island glow, Island size, Island beat, Island cover, Island background, Island position, Hold to move, Cursor, Drive mode, Keyboard focus'

# the words that turn round the play button: Off,
# kept after a restart — and On, nothing's kept
rm -rf "$T/pw0"
NET="$NET0 --profile $T/pw0"
go "set:Play button words=Off,look" 2.5
grep -q '"netherflow.playwords":"Off"' "$T/pw0/store.json" || { echo "FAILED, run $n: the play button's words not kept Off"; exit 1; }
go "look,set:Play button words=On,look" 2.5
! grep -q '"netherflow.playwords":"Off"' "$T/pw0/store.json" || { echo "FAILED, run $n: the play button's words still Off"; exit 1; }
NET=$NET0

# the tag after the song's name (Quality tag): a file of your own told as what it is; Off, and kept so after a restart
rm -rf "$T/qt0"
python -c "import sys, wave; w = wave.open(sys.argv[1], 'wb'); w.setnchannels(2); w.setsampwidth(3); w.setframerate(96000); w.writeframes(bytes(6 * 96000)); w.close()" "$T/hi.wav"
NET="$NET0 --profile $T/qt0 $T/hi.wav"
go "look,set:Quality tag=Off,look" 2.5 'now your own file, WAV, 24 bit, 96 kHz, lossless | tag Offline file | WAV 24/96 | here true | lossless true' 'kHz, lossless | tag -'
grep -q '"netherflow.qtag":"Off"' "$T/qt0/store.json" || { echo "FAILED, run $n: the quality tag not kept Off"; exit 1; }
NET=$NET0

# what home shows by the welcome (Home, under Interface size): Songs picked, kept after a restart; None, then Albums and
# songs again
rm -rf "$T/ph0"
NET="$NET0 --profile $T/ph0"
go "settings,set:Home=Songs,look" 2.8 '| home Songs'
go "settings,look,set:Home=None,look,set:Home=Albums and songs,look" 3.6 '| home Songs' '| home None' '| home Albums and songs'
NET=$NET0

# the header's tools by their names (Top buttons, under Interface size: the user's "add an option which will show names
# instead of logos for these buttons"): Names picked — their words eased in; kept after a restart, the name, the mood and
# the tools apart, and a press on Settings' word opens Settings; a narrow window — their icons, no room for the words
rm -rf "$T/pt0"
NET="$NET0 --profile $T/pt0"
go "look,set:Top buttons=Names,look,look,look" 2.8 '   top Icons | names 0.00 |' '   top Names | names 1.00 |'
at=$(grep '^   top Names | names 1.00 |' "$T/log" | tail -n 1 | sed 's/.* settings at //')
go "look,look,click:$at:40,look,look" 3 '   top Names | names 1.00 |' 'panel Some(Settings)'
top=$(grep '^   top Names | names 1.00 |' "$T/log" | head -n 1)
# (the mood on the window's centre, or pushed aside: never nearer the tools' first word, 14 inside its box, than the name —
# the review, 15 Dec)
[[ "$top" =~ brand\ \.\.([0-9]+)\ \|\ mood\ ([0-9]+)\.\.([0-9]+)\ \|\ tools\ ([0-9]+)\.\. ]] && (( BASH_REMATCH[1] + 12 <= BASH_REMATCH[2] && BASH_REMATCH[3] + 12 <= BASH_REMATCH[4] && BASH_REMATCH[4] + 14 - BASH_REMATCH[3] + 2 >= BASH_REMATCH[2] - BASH_REMATCH[1] )) || { echo "FAILED, run $n: the name, the mood and the tools not apart: $top"; exit 1; }
NET="$NET0 --profile $T/pt0 --size 900x560"
go "look,look,look" 2.5 '   top Names | names 0.00 |'
! grep '^   top ' "$T/log" | grep -qv '| names 0.00 |' || { echo "FAILED, run $n: the tools' words at 900 x 560"; grep '^   top ' "$T/log" | head -n 3; exit 1; }
NET=$NET0

# a graphics error (the tests' gpu:error, as an older office PC's built-in graphics made one opening Settings): written in
# the profile's crash.log with the card and the window's size, the backdrop drawn still from then on, the app carrying
# on; a normal close writes nothing there (crash.rs)
rm -rf "$T/pc0"
NET="$NET0 --profile $T/pc0"
go "settings,gpu:error,look,set:Settings=Advanced,look" 3.6 'do gpu:error -> forced' 'graphics error -> the backdrop still' 'panel Some(Settings)'
grep -q '| graphics error Validation Error.*| graphics .* (driver .*) | window 1280x800$' "$T/pc0/crash.log" || { echo "FAILED: no graphics error in crash.log"; cat "$T/pc0/crash.log"; exit 1; }
rm -rf "$T/pc1"
NET="$NET0 --profile $T/pc1"
go "settings,look" 2.4 'panel Some(Settings)'
[ ! -e "$T/pc1/crash.log" ] || { echo "FAILED: crash.log after a normal close"; cat "$T/pc1/crash.log"; exit 1; }
# a panic, and a lost device (gpu:lost: egui's drawing then panics): each in crash.log — what, where, the card, the
# window; the lost one said to start the app again (not in the tests)
for f in panic gpu:lost; do
    rm -rf "$T/pc2"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1920x1200 --profile "$T/pc2" $NET0 --do "settings,$f,look" --quit 4 2>/dev/null
    code=$?
    grep -q "| panic panicked at .*| graphics .* (driver .*) | window 1920x1200$" "$T/pc2/crash.log" && [ $code = 101 ] || { echo "FAILED: $f: exit $code, crash.log:"; cat "$T/pc2/crash.log"; exit 1; }
    [ $f = panic ] && { grep -q 'main.rs.*forced by the tests' "$T/pc2/crash.log" || { echo "FAILED: panic's place"; exit 1; }; }
    [ $f = gpu:lost ] && { grep -q 'wgpu.*-> the graphics gone, not started again' "$T/pc2/crash.log" || { echo "FAILED: lost device not said"; cat "$T/pc2/crash.log"; exit 1; }; }
    echo "ok: $f in crash.log"
done
NET=$NET0
# the search line at Back's right (pfind.rs): nothing typed shows every row; Ctrl+F puts the typing in it; "skip" finds two
# rows (Opening animation by its everyday words), shown with their sections on a page of its own ("Found"); Enter jumps to the best (typed words gone, the pages glide to its
# page: Skip back / forward, its own since panels end over the bar's time); a word nothing has says so; Esc clears the
# words first, the next Esc shuts the panel
go "settings,set:Settings=Advanced,look,key:ctrl+f,type:skip,look,look,key:Enter,look,look,look,look,look,key:ctrl+f,type:zzzz,look,look,key:Escape,look,look" 9.5 \
    'find settings "" | found 68' 'find settings "skip" | found 2' 'page 1/1 Found' 'swipe settings | page 20/26 Skip back / forward' 'find settings "zzzz" | found 0'
[ "$(sed -n '/^do key:Escape/,$p' "$T/log" | grep -c 'panel None')" = 0 ] || { echo "FAILED, run $n: the first Esc closed Settings with words in its search line"; exit 1; }
go "settings,look,key:ctrl+f,type:zzzz,look,key:Escape,look,key:Escape,look" 5 'find settings "zzzz" | found 0' 'find settings "" | found' 'panel None'
# (a found row's section on a small line of its own over its name, never on the name's line, where a long name runs)
go "settings,set:Settings=Advanced,look,key:ctrl+f,type:open the player,look,look" 4.5 'find settings "open the player" | found 1 | find row | section bottom'
grep 'find row | section bottom' "$T/log" | tail -n 1 | awk '{ for (i = 1; i < NF; i++) { if ($i == "section") s = $(i + 2); if ($i == "name") m = $(i + 2) } exit !(s <= m) }' || { echo "FAILED, run $n: the found row's section not over its name"; grep 'find row' "$T/log" | tail -n 1; exit 1; }
# (a section's name finds its rows: "basics" the Basics page's; two words, both in the name or its section)
go "settings,set:Settings=Advanced,look,key:ctrl+f,type:basics,look,look,key:Backspace,key:Backspace,key:Backspace,key:Backspace,key:Backspace,key:Backspace,type:interface size,look,look" 7.2 'find settings "basics" | found' 'find settings "interface size" | found 1'
# (the user's "it is literally not showing the stuff": Classic too finds every row, the mood menu's too, by a choice or a
# slip of a letter, in any case)
go "settings,look,key:ctrl+f,type:EXTREME LYRICS,look,look" 4.5 'find settings "EXTREME LYRICS" | found 2'
go "settings,look,key:ctrl+f,type:extrem lyrcs,look,look" 4.5 'find settings "extrem lyrcs" | found 1'
go "settings,look,key:ctrl+f,type:lava,look,look" 4.5 'find settings "lava" | found'
! grep -aq 'find settings "lava" | found 0' "$T/log" || { echo "FAILED, run $n: lava found nothing"; exit 1; }
# (the words people type, in Classic: each finds something — the mood picker, the theme, Layout's double-click too)
rm -rf "$T/pq9"
NET="$NET0 --profile $T/pq9"
q="lyrics animation|discord|voice|double click|ai-karaoke|blood moon|redline|overlay size|vocie"
go "settings,look$(echo "$q" | tr '|' '\n' | while read -r w; do printf ',key:ctrl+f,type:%s,look,look,key:Escape' "$w"; done),look" 26
echo "$q" | tr '|' '\n' | while read -r w; do grep -aq "find settings \"$w\" | found [1-9]" "$T/log" || { echo "FAILED, run $n: \"$w\" found nothing"; exit 1; }; done || exit 1
# (a found row opened lights it where it is: Classic's EXTREME LYRICS in the mood menu, on its Settings page; Discord,
# Advanced's alone, with Settings put in Advanced)
go "settings,look,key:ctrl+f,type:EXTREME LYRICS,look,look,key:Enter,look,look,look" 5.5 'panel Some(Moods)'
grep -aq 'swipe moods | page [0-9/]* Motion ' "$T/log" || { echo "FAILED, run $n: EXTREME LYRICS not opened in the mood menu"; exit 1; }
go "settings,look,key:ctrl+f,type:discord,look,look,key:Enter,look,look,look" 5.5 'panel Some(Settings)'
grep -aq 'swipe settings | page [0-9/]* Discord' "$T/log" || { echo "FAILED, run $n: Discord not opened in Advanced"; exit 1; }
NET=$NET0
# the graphics built into the processor (NF_IGPU_NAME: a part of their name, on a PC that has them) start the backdrop
# at Low, and it stays there — no step a few seconds in (on the chip this was made on, Balanced was over the 11 ms step-down)
if [ -n "${NF_IGPU_NAME:-}" ]; then
rm -rf "$T/pq0"
NET="$NET0 --profile $T/pq0"
WGPU_ADAPTER_NAME=$NF_IGPU_NAME go "moods,look,rest:4,look" 7 'IntegratedGpu' '| q Low'
NET=$NET0
fi
# the lyrics overlay's own rows, shown while it's on (the user's "more customization", 22 Dec): Pop, a soft backing,
# solid, white, told to its window; Move it takes the pointer (to drag it) and Done gives it back; kept after a restart
rm -rf "$T/pov"
NET="$NET0 --profile $T/pov"
go "set:Lyrics overlay=On,set:Overlay animation=Pop,set:Overlay backing=Soft,set:Overlay see-through=0%,set:Overlay colour=White,set:Overlay place=Move it,look,look,set:Overlay place=Done,look,look" 7 \
    'overlay look Pop | ink 1.00 | place 2 | next true | backing true | white true' 'overlay moving 1' 'overlay moving 0'
go "set:Overlay next line=Off,set:Overlay place=Move it,look,look" 3 'overlay look Pop | ink 1.00 | place 2 | next false | backing true | white true' 'overlay moving 1'
NET=$NET0
