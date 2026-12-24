# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Settings › Emoji font's runs (read in by smoke.sh: its go, $T, $NET, $EXE). The test's emoji font (tests/emoji-test.ttf,
# made by tests/make_emoji_font.py) draws 😀 ❤ 🎵 🔥 ⭐ as plain magenta squares: a picture with them is one drawn from it.
EF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -W 2>/dev/null || pwd)"
# (how much of a picture is the test font's magenta)
magenta() { python -c "import sys; from PIL import Image; im=Image.open(sys.argv[1]).convert('RGB'); print(sum(1 for p in im.get_flattened_data() if p[0]>230 and p[1]<40 and p[2]>230))" "$1"; }
shot() { # shot <name> <acts> <secs>: a picture after the acts
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/p" --log "$T/log" $NET --do "$2" --shot "$T/$1.png" --at "$3" --quit "$(( $3 + 1 ))"
    [ -s "$T/$1.png" ] || { echo "FAILED: no picture ($1)"; exit 1; }
}
# the app's own emoji first: a list named with emoji (its page: the name drawn big), no magenta
go "newlist:Fire 🔥 😀 🎵,library,look" 3 'emoji - |'
shot own "list:1,look,look" 3
[ "$(magenta "$T/own.png")" -lt 50 ] || { echo "FAILED: magenta with the app's own emoji"; exit 1; }
# a plain face is the user's to pick (their word of 20 Dec): kept and in use; an SVG-only emoji font, every emoji of it
# drawn blank, refused — nothing kept, the one in use kept
go "set:Emoji font=file:C:/Windows/Fonts/arial.ttf,look,set:Emoji font=file:$EF/emoji-test-svg.ttf,look" 3 'emoji own:arial.ttf | changed 1' "said This emoji font draws its pictures in a way the app can't show yet"
[ "$(ls "$T/p/fonts/emoji")" = "arial.ttf" ] || { echo "FAILED: kept: $(ls "$T/p/fonts/emoji" | tr '\n' ' ') (the plain face alone)"; exit 1; }
# the test's emoji font chosen (the test's "file:", what Windows' box gives): kept in fonts/emoji, in use, drawn
go "set:Emoji font=file:$EF/emoji-test.ttf,look,library,look" 3 'emoji own:emoji-test.ttf | changed 1'
[ -f "$T/p/fonts/emoji/emoji-test.ttf" ] || { echo "FAILED: the emoji font wasn't kept"; exit 1; }
# (started again: still in use, its emoji drawn in the library)
shot chosen "list:1,look,look" 3
grep -qF 'emoji own:emoji-test.ttf |' "$T/log" || { echo "FAILED: the emoji font wasn't kept after a restart"; tail -20 "$T/log"; exit 1; }
[ "$(magenta "$T/chosen.png")" -gt 200 ] || { echo "FAILED: the emoji weren't drawn from the chosen font ($(magenta "$T/chosen.png") px)"; exit 1; }
cp "$T/chosen.png" "${EMOJI_SHOT:-/dev/null}" 2>/dev/null
# changed while the app runs: started on the app's own, the font picked by its name — egui's fonts rebuilt, drawn from
# it at once; then the app's own again — gone at once
go "set:Emoji font=The app's own,look" 2.5 'emoji - |'
shot live "list:1,look,look,set:Emoji font=emoji-test,look,look" 4
[ "$(magenta "$T/live.png")" -gt 200 ] || { echo "FAILED: the emoji font chosen while the app runs wasn't drawn"; exit 1; }
shot back "list:1,look,look,set:Emoji font=The app's own,look,look" 4
[ "$(magenta "$T/back.png")" -lt 50 ] || { echo "FAILED: the app's own emoji not back at once"; exit 1; }
go "set:Emoji font=emoji-test,look" 2.5 'emoji own:emoji-test.ttf |'
# on Settings: its row, by name, and Remove this font
go "settings,set:Settings=Advanced,look,page:Emoji font,look" 3 'emoji own:emoji-test.ttf |'
# its file gone while the app was closed: the app's own, never blank
mv "$T/p/fonts/emoji/emoji-test.ttf" "$T/aside.ttf"
go "library,look" 2.5 'emoji - |'
mv "$T/aside.ttf" "$T/p/fonts/emoji/emoji-test.ttf"
# picked again by its name on the row, then removed while the app runs: the app's own at once, the file gone
shot gone "list:1,look,set:Emoji font=emoji-test,look,look,set:Emoji font=Remove this font,look,look,look" 5
grep -qF 'emoji - |' "$T/log" || { echo "FAILED: still in use after Remove"; tail -20 "$T/log"; exit 1; }
[ "$(magenta "$T/gone.png")" -lt 50 ] || { echo "FAILED: the removed font's emoji still drawn"; exit 1; }
[ ! -f "$T/p/fonts/emoji/emoji-test.ttf" ] || { echo "FAILED: the removed font's file is still there"; exit 1; }
go "library,look" 2.5 'emoji - |'
