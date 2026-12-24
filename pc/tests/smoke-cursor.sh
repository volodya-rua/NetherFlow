# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The cursor's runs, and the lyrics leaning to the mouse (read in by smoke.sh: they use its go, $T, $NET and the
# stand-in it started). The pointer is the tests' own (hover:x:y): the real mouse is never moved.
# Glow: the arrow over the stage, the hand over a button (Play) and a slider (the volume), the system's own at the
# window's edge (resizing), the I-beam in Search's box
go "hover:640:300,look,hover:173:732,look,hover:1200:732,look,hover:2:400,look,key:Slash,hover:400:160,look,look" 6 \
    'cursor Glow | arrow | at 640,300 |' 'cursor Glow | hand | at 173,732 |' 'cursor Glow | hand | at 1200,732 |' \
    'cursor Glow | system ResizeHorizontal | at 2,400 |' 'cursor Glow | text | at 400,160 |'
# System: the computer's own everywhere, kept as the page keeps it
go "settings,set:Cursor=System,hover:173:732,look,look" 3.5 'cursor System | system PointingHand | at 173,732'
# (started again: kept) and Glow again
go "look,set:Cursor=Glow,hover:640:300,look" 3 'cursor System |' 'cursor Glow | arrow'
# the lyrics leaning to the mouse: the pointer in the bottom right corner — turned 3° each way, toward it, in .4 s
# (none of it where the computer asks for less motion)
go "find:crystal,look,look,look,result:0,look,look,look,look,look,section:2,look,look,hover:1279:799,look,look,look" 8.5 'line 4 "Crystal clear, crystal clear" | shows lines'
if grep -q "motion false" "$T/log"; then want='lean 0\.00 0\.00 to 0\.00 0\.00 \| turned 0'; else want='lean 2\.99 -2\.99 to 2\.99 -2\.99 \| turned [1-9]'; fi
grep -qE "$want" "$T/log" || { echo "FAILED, run $n: the lyrics didn't lean as the page leans them ($want)"; grep "cursor" "$T/log" | tail -n 8; exit 1; }
