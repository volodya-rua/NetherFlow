# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Settings › Double-click to pause (read in by smoke.sh: go, $T, $NET): a song playing, the switch On — a double-click on
# the song's page's open space pauses it, another plays it again; a double-click on a button (the bar's cover, which
# switches the view) and on the header (which still fills the window) toggles nothing; nor one whose first click shuts
# Settings, nor one with nothing loaded; the switch Off — nothing either.
mkdir -p "$T/dc"
PLAY="search,type:crystal,look,look,look,result:0,look,look,look"
T="$T/dc" go "set:Double-click to pause=On,$PLAY,dclick:640:330,look,look,dclick:640:330,look,look" 7 'dbl toggle at 640,330 -> playing false' 'dbl toggle at 640,330 -> playing true'
[ "$(grep -c '^dbl toggle' "$T/dc/log")" = 2 ] || { echo "FAILED, run $n: two double-clicks on open space didn't toggle twice"; exit 1; }
T="$T/dc" go "$PLAY,dclick:450:30,look,look,dclick:424:732,look,look" 7 'playing true'
! grep -q '^dbl toggle' "$T/dc/log" || { echo "FAILED, run $n: a double-click on the header or a button played or paused"; grep '^dbl' "$T/dc/log"; exit 1; }
grep -q 'window Max' "$T/dc/log" || { echo "FAILED, run $n: the header's double-click no longer fills the window"; exit 1; }
# (Settings open, a double-click beside it: the first click shuts it, the second finds the page — still nothing toggled;
# with nothing loaded, a double-click on open space doesn't open Search)
T="$T/dc" go "$PLAY,settings,look,dclick:200:500,look,look" 7 'panel None'
! grep -q '^dbl toggle' "$T/dc/log" || { echo "FAILED, run $n: a double-click that shut Settings played or paused"; exit 1; }
rm -rf "$T/dc0"; mkdir -p "$T/dc0"
# (without --demo, which starts a song)
timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$T/dc0/p" --log "$T/dc0/log" $NET --do "set:Double-click to pause=On,look,dclick:640:330,look,look" --quit 4
grep -q 'qi 0 of 0' "$T/dc0/log" || { echo "FAILED, run $n: something was loaded with no --demo"; exit 1; }
! grep -q '^dbl toggle' "$T/dc0/log" || { echo "FAILED, run $n: a double-click with nothing loaded did something"; exit 1; }
T="$T/dc" go "set:Double-click to pause=Off,$PLAY,dclick:640:330,look,look" 5 'playing true'
! grep -q '^dbl toggle' "$T/dc/log" || { echo "FAILED, run $n: a double-click with the switch Off played or paused"; exit 1; }
