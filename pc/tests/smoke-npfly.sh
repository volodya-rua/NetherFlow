# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Home's Now playing pressed (read in by smoke.sh: its go, $T, $NET): the stage opens and the cover flies into it, landing
# on the cover view's record (stage 3) — once, then gone
go "home,look,look,look,look,click:150:485,look,look,look,look" 7 'now playing flew in | stage 3' 'page None'
[ "$(grep -c 'now playing flew in' "$T/log")" = 1 ] || { echo "FAILED: the Now playing cover's flight should end once"; exit 1; }
