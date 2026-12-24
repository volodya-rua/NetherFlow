# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- at rest (read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# Windows' own frame, lighter at rest: the song paused on the stage, the background's motion Off, the record still
# (Classic), the timeline a still picture (paused with the motion Off), nothing touched — no frame drawn that's the same
# as the last, about one made a second to look; then a press after the rest drawn at once, its frames as many as ever.
# (rest:<s>: the next press s seconds on, nothing asked of the window meanwhile — the frames made and drawn then, said.)
# eframe's own frame (--old-frame, Linux's) draws as before.
if [ -n "$(command -v cygpath)" ]; then
    go "pause,stage,set:Background quality=Off,set:Beat style=Classic,rest:3,rest:5,settings,look" 6 'rested 5 s' 'panel Some(Settings)'
    read -r made drawn <<< "$(sed -n 's/^rested 5 s: frames \([0-9]*\) | drawn \([0-9]*\)$/\1 \2/p' "$T/log")"
    [ "${made:-99}" -le 12 ] && [ "${drawn:-99}" -le 2 ] || { echo "FAILED, run $n: 5 s at rest, ${made:-?} frames made and ${drawn:-?} drawn — not about one a second, none drawn"; grep -E "^(do|rested|frames after)" "$T/log"; exit 1; }
    after=$(sed -n 's/^frames after settings: \([0-9]*\) .*/\1/p' "$T/log")
    [ "${after:-0}" -ge 20 ] || { echo "FAILED, run $n: Settings opened after the rest in ${after:-no} frames — not drawn at once, as smoothly as ever"; grep -E "^(do|rested|frames after)" "$T/log"; exit 1; }
    # wholly under another app's window — a game (cover:on stands in for Windows' word: frame.rs, island/win.rs's
    # covered) —: the song plays on and nothing's drawn, the background's quality (the app's own pick) never stepped down
    # for it; out from under it (cover:off), drawn at once, as many frames as ever
    go "set:Background quality=On,find:crystal,look,look,look,result:0,look,look,cover:on,rest:4,cover:off,rest:2,moods,look,look" 10 'rested 4 s' 'rested 2 s' 'do moods -> Crystal Clear | playing true'
    cdrawn=$(sed -n 's/^rested 4 s: frames [0-9]* | drawn \([0-9]*\)$/\1/p' "$T/log")
    udrawn=$(sed -n 's/^rested 2 s: frames [0-9]* | drawn \([0-9]*\)$/\1/p' "$T/log")
    [ "${cdrawn:-99}" -le 1 ] && [ "${udrawn:-0}" -ge 60 ] || { echo "FAILED, run $n: covered, ${cdrawn:-?} frames drawn in 4 s (none wanted); after, ${udrawn:-?} in 2 s"; grep -E "^(do|rested)" "$T/log"; exit 1; }
    t=$(sed -n 's/^do moods -> Crystal Clear | playing true | t \([0-9.]*\) .*/\1/p' "$T/log")
    awk -v t="${t:-0}" 'BEGIN { exit !(t >= 6) }' || { echo "FAILED, run $n: the song didn't play on while covered (t ${t:-?})"; exit 1; }
    grep -E "^   moods .* \| q " "$T/log" | tail -1 | grep -q "| q Extreme+ |" || { echo "FAILED, run $n: the quality was stepped down while covered: $(grep -E "^   moods .* \| q " "$T/log" | tail -1)"; exit 1; }
fi
