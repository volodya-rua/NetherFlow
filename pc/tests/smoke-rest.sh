# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- at rest (read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# Windows' own frame, lighter at rest: the song paused on the stage, the background's motion Off, the record still
# (Classic), the timeline a still picture (paused with the motion Off), nothing touched — no frame drawn that's the same
# as the last, about one made a second to look; then a press after the rest drawn at once, its frames as many as ever.
# (rest:<s>: the next press s seconds on, nothing asked of the window meanwhile — the frames made and drawn then, said.)
# (The first 45 s aren't looked at: for some 20 after the start what first openings need is made ahead, a step every sixth
# frame — smooth.rs's ahead —, and the window rests only after.)
# eframe's own frame (Linux's; --old-frame) rests by the same rule (desktop.rs's Rest): each frame made is drawn there, one
# a second. (The test VM's software graphics rest only when told to do as a card does — NF_TEST_NOT_STILL —, and draw few.)
F=; least=2; [ -n "$(command -v cygpath)" ] && { F=" --old-frame"; least=20; }
WAS=$NET; NET=$NET$F; export NF_TEST_NOT_STILL=1
go "pause,stage,set:Background quality=Off,set:Beat style=Classic,rest:45,rest:5,settings,look" 6 'rested 5 s' 'panel Some(Settings)'
NET=$WAS; unset NF_TEST_NOT_STILL
made=$(sed -n 's/^rested 5 s: frames \([0-9]*\) .*/\1/p' "$T/log"); after=$(sed -n 's/^frames after settings: \([0-9]*\) .*/\1/p' "$T/log")
[ "${made:-99}" -le 12 ] && [ "${after:-0}" -ge $least ] || { echo "FAILED, run $n: eframe's frame: ${made:-?} frames made in 5 s at rest, not about one a second, or Settings after it in ${after:-no} frames"; grep -E "^(do|rested|frames after)" "$T/log"; exit 1; }
if [ -n "$(command -v cygpath)" ]; then
    go "pause,stage,set:Background quality=Off,set:Beat style=Classic,rest:45,rest:5,settings,look" 6 'rested 5 s' 'panel Some(Settings)'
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
# the sound's output at rest: paused, with nothing left to hear, silence is no longer made (after a minute; here a second),
# and Play runs it again at once; never with Wake up set, the sound running being what keeps the computer awake for it
# (sound/src/lib.rs's Rest, mood.rs)
NETHERFLOW_SOUND_REST=1 go "look,pause,rest:4,play,look,look,look" 8 'sound at rest | stopped' 'sound run again' 'do look -> Crystal clear | playing true'
[ "$(grep -nE '^(sound at rest|do play|sound run again)' "$T/log" | sed 's/^[0-9]*:\(sound [a-z]*\|do play\).*/\1/' | tr '\n' ',')" = "sound at,do play,sound run," ] || { echo "FAILED, run $n: the sound's output didn't rest while paused, then run again at Play"; grep -E "^(do|sound)" "$T/log"; exit 1; }
NETHERFLOW_SOUND_REST=1 go "eqset:Wake up=05:10,pause,rest:4,eqset:Wake up=Off,look" 7 'rested 4 s'
! grep -B99 '^rested 4 s' "$T/log" | grep -q '^sound at rest' || { echo "FAILED, run $n: the sound's output rested with Wake up set"; grep -E "^(do|sound|rested)" "$T/log"; exit 1; }
