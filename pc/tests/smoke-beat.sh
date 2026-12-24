# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- what moves with the music while nothing is pressed: the island's lines, the play button's turn (island.rs,
# island/win.rs, frame.rs, screen.rs; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# the window minimised (the tests' fold): the island's seven lines still follow the music — a new beat at every look
go "look,fold,look,look,look,look,look,look,look,look" 6 'island On | glow true | shown true'
beats=$(awk '/^do fold/ { w = 1 } w && /^ *island On/ { if (match($0, /beat (on|off) [0-9.]+/)) print substr($0, RSTART, RLENGTH) }' "$T/log")
[ "$(echo "$beats" | grep -c 'beat on')" -ge 7 ] && [ "$(echo "$beats" | sort -u | wc -l)" -ge 6 ] || { echo "FAILED: minimised, the island's lines should keep moving with the music: $(echo $beats)"; exit 1; }
echo "ok: minimised, the island's lines moving ($(echo "$beats" | sort -u | wc -l) beats)"
# a minute with nothing pressed: the play button's ring turns on (16 s a turn: 2π/16 a second), never a stop
go "look,$(printf 'look,%.0s' $(seq 1 150))look" 62 'island On'
turns=$(awk '/^do look/ { w = 1; next } w && /\| turn [0-9.]+/ { match($0, /\| turn [0-9.]+/); print substr($0, RSTART + 7, RLENGTH - 7); w = 0 }' "$T/log")
echo "$turns" | awk 'NR > 1 && $1 <= last { bad++ } { last = $1; n++ } END { exit !(n >= 140 && !bad && last > 21) }' || { echo "FAILED: the play button stopped turning in a minute with nothing pressed: $(echo "$turns" | tr '\n' ' ' | tail -c 400)"; exit 1; }
echo "ok: the play button turned all the minute ($(echo "$turns" | tail -n 1) rad)"
