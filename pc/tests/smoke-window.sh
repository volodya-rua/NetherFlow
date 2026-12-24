# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the window (read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# minimised (the tests' own "fold" — a press on Minimise is only said in a test's log; a test window folded down is out
# of sight, not even on the taskbar): nothing drawn, 10 passes a second at most, and the app's work goes on — of two
# files opened, the first's end (6 s) starts the second, and --quit still ends it. Windows' own frame (frame.rs), then
# eframe's (--old-frame, and Linux's), under which nothing of the app ran while minimised.
# Windows: NetherFlow's icon on the window at the sizes Windows draws it — the taskbar's (big) and the window's own
# (small), the exe's own (build.rs), not one 256-pixel picture — the same coloured record on a dark taskbar and a light
# one ("black" in the log: not white ink), whichever Windows' "Choose your mode" says; then switched both ways, the window
# told as Windows tells it (NETHERFLOW_TASKBAR and the tests' own taskbar: — Windows' colours are never changed), and
# back with the colour written only after Windows' message (taskbar:…:late — the watch on Personalize follows it).
# The least size: a window asked for far less, as Windows' snapping, its keys or another program ask, held at it
win=$(command -v cygpath)
icon_is() { # icon_is <which> <colour> <the log's icon line>
    local big small colour
    read -r big small colour <<< "$(sed -n 's/^icon big \([0-9]*\) small \([0-9]*\) \([a-z]*\)$/\1 \2 \3/p' <<< "$3")"
    [ "${small:-0}" -gt 0 ] && [ "$small" -lt 256 ] && [ "$big" -gt "$small" ] && [ "$colour" = "$2" ] || { echo "FAILED, run $n: the window's icons ($1): big ${big:-none}, small ${small:-none}, ${colour:-no colour} — not $2"; grep '^icon' "$T/log"; exit 1; }
}
# (since the new logo one coloured icon, its crimson record, for both taskbars — deb8b06: neither white ink)
ink() { echo black; }
if [ -n "$win" ]; then
    MSYS_NO_PATHCONV=1 reg query 'HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' /v SystemUsesLightTheme 2>/dev/null | tr -d '\r' | grep -q 'REG_DWORD *0x0$' && sys=dark || sys=light
fi
net_w="$NET"
for frame in "" --old-frame; do
    NET="$net_w $frame"
    for f in tune.ogg tune.mp3; do NET="$NET $(cygpath -m "$PWD/tests/$f" 2>/dev/null || echo "$PWD/tests/$f")"; done
    go "fold" 10.5 'do fold'
    fps=$(grep -o '^fps [0-9]*' "$T/log" | cut -d' ' -f2)
    [ "$(sed -n '/^do fold/,$p' "$T/log" | grep -c '^play ')" = 1 ] && [ -n "$fps" ] && [ "$fps" -lt 15 ] || { echo "FAILED, run $n: minimised ($frame), the first song's end didn't start the next, or it was still drawn (fps ${fps:-none})"; grep -E "^(play|do|fps|sound)" "$T/log"; exit 1; }
    [ -z "$win" ] || icon_is "${frame:-own frame}, this PC's $sys taskbar" "$(ink $sys)" "$(grep -m1 '^icon' "$T/log")"
done
# the taskbar's colour switched: under Windows' own frame from dark to light, under eframe's from light to dark
if [ -n "$win" ]; then
    for frame in "" --old-frame; do
        if [ -z "$frame" ]; then from=dark to=light; else from=light to=dark; fi
        NET="$net_w $frame"
        export NETHERFLOW_TASKBAR=$from
        go "look,taskbar:$to,look,taskbar:$from:late,look" 3.5 "do taskbar:$to" "do taskbar:$from:late"
        unset NETHERFLOW_TASKBAR
        icon_is "${frame:-own frame}, a $from taskbar" "$(ink $from)" "$(grep -m1 '^icon' "$T/log")"
        icon_is "${frame:-own frame}, switched to $to" "$(ink $to)" "$(grep '^icon' "$T/log" | sed -n 2p)"
        icon_is "${frame:-own frame}, back to $from, written after the message" "$(ink $from)" "$(grep '^icon' "$T/log" | tail -n 1)"
    done
    # the least size, under both frames: asked for 500 × 300, the window's no smaller than its least — 960 × 600 (MIN)
    # at this PC's scale, in pixels, as the log says it (the scale from the window's first size: go's 1280 wide)
    for frame in "" --old-frame; do
        NET="$net_w $frame"
        go "size:500x300,look,look" 3 "do size:500x300"
        read -r ww wh lw lh <<< "$(sed -n 's/^window \([0-9]*\)x\([0-9]*\) | least \([0-9]*\)x\([0-9]*\)$/\1 \2 \3 \4/p' "$T/log" | tail -n 1)"
        w0=$(sed -n 's/^window \([0-9]*\)x.*/\1/p' "$T/log" | head -n 1)
        [ "${lw:-0}" -gt 500 ] && [ "${lh:-0}" -gt 300 ] && [ "${ww:-0}" -ge "$lw" ] && [ "${wh:-0}" -ge "$lh" ] && [ $(( ${lw:-0} * 1280 - 960 * ${w0:-0} )) -le 1280 ] && [ $(( 960 * ${w0:-0} - ${lw:-0} * 1280 )) -le 1280 ] && [ $(( ${lh:-0} * 8 )) -ge $(( ${lw:-0} * 5 - 8 )) ] && [ $(( ${lh:-0} * 8 )) -le $(( ${lw:-0} * 5 + 8 )) ] || { echo "FAILED, run $n: asked for 500x300 (${frame:-own frame}), the window is ${ww:-?}x${wh:-?}, its least ${lw:-?}x${lh:-?} (960x600 at the scale of ${w0:-?} for 1280)"; grep -E '^(window|do size)' "$T/log"; exit 1; }
    done
fi
NET="$net_w"
