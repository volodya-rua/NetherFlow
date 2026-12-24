# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Settings › Lyrics animation's runs (read in by smoke.sh: they use its go, $T, $NET and the stand-in it started).
# Crystal Clear, its words timed one by one, drawn in each of the looks in turn: each says in the log what it laid
# out of the line being sung (those that place their letters one by one: how many of them show). Then the pick kept
# after a restart, and Classic again.
# (Extreme lyrics Off: shown at any background quality since 19 Dec, over the looks)
sung="set:Background quality=Balanced,set:Extreme lyrics=Off,set:Show=Lyrics,find:crystal,look,look,look,result:0,look,look,look,look,look,seek:0.12,look"
# each <look>…: each picked in turn, and looked at a moment later
each() {
    local s=""
    for l in "$@"; do s="$s,set:Lyrics animation=$l,look"; done
    echo "$s"
}
# shown <look>…: each drew letters of the line
shown() {
    for l in "$@"; do
        grep -qE "look $l \([23]D\) \| $l: .*, [1-9][0-9]* shown" "$T/log" || { echo "FAILED, run $n: $l drew none of the line's letters"; grep -F "look $l (" "$T/log" | tail -n 2; exit 1; }
    done
}
# the easy to read ones and the 2D ones
go "$sung$(each NFF Scroll Lens Pop Drift Wall Wave Spiral Shatter Fireworks)" 18.2 \
    'look NFF (Easy to read) | NFF: ' 'look Scroll (Easy to read) | Scroll: ' 'look Lens (Easy to read) | Lens: on word ' 'look Pop (Easy to read) | Pop: ' 'look Drift (Easy to read) | Drift: ' \
    'look Wall (Easy to read) | Wall: ' \
    'look Wave (2D) | Wave: ' 'look Spiral (2D) | Spiral: ' 'look Shatter (2D) | Shatter: ' 'look Fireworks (2D) | Fireworks: '
shown Spiral Fireworks
# Extreme lyrics show with NFF picked too, in its place while they're on (9dcf01c), as over any other look
go "set:Background quality=Extreme,set:Extreme lyrics=Music video,set:Show=Lyrics,set:Lyrics animation=NFF,find:crystal,look,look,look,result:0,look,look,look,look,look,seek:0.12,look,look,set:Lyrics animation=Pop,look,look" 11 \
    'extreme showing'
[ "$(grep -c '^   extreme showing' "$T/log")" -ge 10 ] && ! grep -q '^   lyrics .*| NFF: ' "$T/log" || { echo "FAILED, run $n: Extreme lyrics not over NFF, or not over Pop"; grep -E '^(do|   extreme)' "$T/log" | cut -c1-120; exit 1; }
# the 3D ones
go "$sung$(each Swarm 'Black Hole' Cylinder Globe Helix DNA Tornado Ribbon Orbit Atom Tunnel Cube)" 19 \
    'look Swarm (3D) | Swarm: ' 'look Black Hole (3D) | Black Hole: ' 'look Cylinder (3D) | Cylinder: ' 'look Globe (3D) | Globe: ' 'look Helix (3D) | Helix: ' \
    'look DNA (3D) | DNA: ' ', 26 rungs' 'look Tornado (3D) | Tornado: ' 'look Ribbon (3D) | Ribbon: ' \
    'look Orbit (3D) | Orbit: ' 'look Atom (3D) | Atom: ' 'look Tunnel (3D) | Tunnel: ' 'look Cube (3D) | Cube: '
shown Swarm 'Black Hole' Cylinder Globe Helix DNA Tornado Ribbon Orbit Atom
# (started again: the last one picked kept, and drawn) Classic again — the stage's own
go "look,$sung,look,look,set:Lyrics animation=Classic,look" 9 '| look Cube (3D)' 'look Cube (3D) | Cube: ' 'look Classic (Easy to read)'
# (started again: Classic)
go "look" 1.5 '| look Classic (Easy to read)'
