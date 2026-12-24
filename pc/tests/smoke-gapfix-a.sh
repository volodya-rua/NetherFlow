# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The screen kept on while a song plays, Play with nothing loaded, the install count's one more try, one NetherFlow at a
# time (desktop.rs, about.rs): read in by smoke.sh — its $EXE, $T, $NET, n and the stand-in for the internet. Each run in
# a profile of its own under $T/ga.
GA=$T/ga
mkdir -p "$GA"
# ga <profile> <log> <presses> <seconds> [flags…]: one run, off screen and muted
ga() {
    local who="$1" log="$2" acts="$3" secs="$4"
    shift 4
    rm -f "$GA/$log"
    timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$GA/$who" --log "$GA/$log" "$@" --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($who: $acts)"; exit 1; }
}
# has <log> <what it must say>…
has() {
    local log="$1" want
    shift
    for want in "$@"; do
        grep -qF -- "$want" "$GA/$log" || { echo "FAILED, run $n: no \"$want\" in $log"; tail -n 40 "$GA/$log"; exit 1; }
    done
}

# ---------- the screen kept on: while a song plays or Drive mode is open, and the window shows (off screen: only said) ----------
n=$((n + 1))
ga aw aw.log "look,pause,look,look,drive,look,look,fold,look,look,look" 5 --demo
said=$(grep -oE "^awake (true|false)" "$GA/aw.log" | tr '\n' ' ')
[ "$said" = "awake true awake false awake true awake false " ] || { echo "FAILED, run $n: the screen kept on as \"$said\", not playing on, paused off, Drive mode on, minimised off"; grep -E "^(do |awake)" "$GA/aw.log"; exit 1; }
echo "ok $n: the screen kept on while playing and in Drive mode, let go paused and minimised"

# ---------- Play with nothing loaded and no last song: Search, its box taking the keys ----------
n=$((n + 1))
ga fresh fresh.log "play,look,type:crystal,look" 3
has fresh.log 'page Some(Search)' 'find "crystal"'
grep -qF 'said Drop a song file' "$GA/fresh.log" && { echo "FAILED, run $n: Play still says to drop a file"; exit 1; }
echo "ok $n: Play with nothing loaded opens Search, focused"

# ---------- the install count: the relay not reached — one more try about 15 s into the next start ----------
DEAD="--net http://127.0.0.1:9" # (nothing listens there: the relay can't be reached)
posts() { grep -c "^POST netherflow-relay.netherflow.workers.dev/c" "$T/net.log" 2>/dev/null; }
before=$(posts)
n=$((n + 1))
ga cnt cnt.log "set:Privacy=Count me once,look,look,look,look,look,look,look,look" 5 $DEAD # (Windows tries a refused connection for 2 s)
has cnt.log "said Not counted: couldn't connect. It tries again next time." 'counted retry'
echo "ok $n: not reached: said, kept as retry"
# the next start, online: nothing at once, then the one more try — counted
n=$((n + 1))
ga cnt cnt.log "look" 19 $NET
has cnt.log 'counted retry' 'about counted true'
[ "$(posts)" = $((before + 1)) ] || { echo "FAILED, run $n: the one more try sent $(($(posts) - before)) counts, not one"; exit 1; }
ga cnt cnt.log "look" 1.5 $NET
has cnt.log 'counted 1'
[ "$(posts)" = $((before + 1)) ] || { echo "FAILED, run $n: counted again at the start after"; exit 1; }
echo "ok $n: the next start's one more try counted it, once"
# that try not through either: left — not tried at the start after
n=$((n + 1))
ga cnt2 cnt2.log "set:Privacy=Count me once,look,look,look,look,look,look,look,look" 5 $DEAD
has cnt2.log 'counted retry'
ga cnt2 cnt2.log "look" 21 $DEAD
has cnt2.log 'about counted false'
ga cnt2 cnt2.log "look" 1.5 $DEAD
has cnt2.log 'counted -'
echo "ok $n: the one more try not through: left"

# ---------- one NetherFlow at a time (per profile): a second start brings the open one forward with its songs ----------
n=$((n + 1))
rm -rf "$GA/one"
"$EXE" --offscreen --mute --size 1280x800 --profile "$GA/one" --one-copy --log "$GA/one1.log" --do "look" --quit 25 &
FIRST=$!
timeout 60 bash -c "until [ -s '$GA/one/instance' ] && grep -q '^first_frame' '$GA/one1.log' 2>/dev/null; do sleep 0.2; done" || { echo "FAILED, run $n: the first copy didn't start"; kill $FIRST 2>/dev/null; exit 1; }
# the second, given a song: ends at once, no window of its own
rm -f "$GA/one2.log"
timeout 30 "$EXE" --offscreen --mute --size 1280x800 --profile "$GA/one" --one-copy --log "$GA/one2.log" --quit 20 tests/tune.mp3
code=$?
[ $code = 0 ] || { echo "FAILED, run $n: the second start ended with $code"; kill $FIRST 2>/dev/null; exit 1; }
[ -s "$GA/one2.log" ] && { echo "FAILED, run $n: the second start opened a window of its own"; cat "$GA/one2.log"; kill $FIRST 2>/dev/null; exit 1; }
timeout 20 bash -c "until grep -q '^play ' '$GA/one1.log'; do sleep 0.2; done"
# a run without --one-copy (the tests' own, side by side) takes no lock: it opens beside it
rm -f "$GA/one3.log"
timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$GA/one" --log "$GA/one3.log" --do "look" --quit 1.5
grep -q '^first_frame' "$GA/one3.log" || { echo "FAILED, run $n: a test run without --one-copy was kept from starting"; kill $FIRST 2>/dev/null; exit 1; }
wait $FIRST
has one1.log 'again shown | files 1' 'play '
# the first closed: its lock let go — the next start opens
rm -f "$GA/one4.log"
timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$GA/one" --one-copy --log "$GA/one4.log" --do "look" --quit 1.5
grep -q '^first_frame' "$GA/one4.log" || { echo "FAILED, run $n: the lock wasn't let go when the first closed"; exit 1; }
echo "ok $n: one copy per profile: the second start handed its song over and ended; let go at the end"
