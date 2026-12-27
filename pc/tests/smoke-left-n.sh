# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- The colour faces' words still to be sung (the left-n part; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# Under a colour face (Voxel, Hype, Glaze, Foil) a letter takes no colour, only its alpha: what's still to be sung is its
# word's colour at 30 % (the page's .fp-colr mask), in the letter by letter looks as far as the look's unlit colour has it
# (the page's COLR_DIM: Swarm's 75 %, Atom's 50 %); the other faces keep each look's own (Atom's 80 %, Helix's 22 %,
# Classic's 20 %). The log's fonts line says the share of the last word drawn. (In a profile of their own: the one before
# is put back after.)
mv "$T/p" "$T/p-before-left-n"
# came <step> <want>: the state one step after <step> (0.4 s on: drawn by then) says <want>
came() {
    awk -v s="do $1 ->" -v w="$2" 'index($0, s) == 1 { k = 1; next } k == 1 && /^do / { k = 2; next } k == 2 && /^do / { exit } k == 2 && index($0, w) { f = 1; exit } END { exit !f }' "$T/log" \
        || { echo "FAILED, run $n: no \"$2\" after $1"; grep -F "to come" "$T/log" | tail -n 3; exit 1; }
}
# Crystal Clear's words under Voxel: Classic, Lens, Wave, Cylinder, Spiral, Swarm, Atom; then under Poster: Atom, Helix,
# Classic (shots/left-n-classic-voxel.png; the word being sung black on its block, shots/left-n-lens-hype.png and
# shots/left-n-stack-foil.png)
go "set:Lyrics animation=Classic,look" 2.5 'fonts Poster |'
go "set:Lyrics font=Voxel,find:crystal clear,look,look,look,result:0,look,look,look,seek:0.1,look,set:Lyrics animation=Lens,look,set:Lyrics animation=Wave,look,set:Lyrics animation=Cylinder,look,set:Lyrics animation=Spiral,look,set:Lyrics animation=Swarm,look,set:Lyrics animation=Atom,look,set:Lyrics font=Poster,look,set:Lyrics animation=Helix,look,set:Lyrics animation=Classic,look" 13 \
    'fonts Voxel |' 'look Atom (3D) | Atom: ' ', 3 orbits ' 'fonts Poster |'
came "seek:0.1" "fonts Voxel | " && came "seek:0.1" "| to come 30 %"
came "set:Lyrics animation=Lens" "| to come 30 %"
came "set:Lyrics animation=Wave" "| to come 30 %"
came "set:Lyrics animation=Cylinder" "| to come 30 %"
came "set:Lyrics animation=Spiral" "| to come 30 %"
came "set:Lyrics animation=Swarm" "| to come 75 %"
came "set:Lyrics animation=Atom" "| to come 50 %"
came "set:Lyrics font=Poster" "| to come 80 %"
came "set:Lyrics animation=Helix" "| to come 22 %"
came "set:Lyrics animation=Classic" "| to come 2"
rm -rf "$T/p"
mv "$T/p-before-left-n" "$T/p"
