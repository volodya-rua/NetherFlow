# Less motion, and a code scanned from a picture for Listen together and Sync everywhere: read into smoke.sh near its
# end (go, $T, $NET, $EXE, the stand-in). Windows' own animation setting is never changed: --less-motion asks as if
# it were off. No camera, and Windows' file box never opens: --pick is the picture "Choose a picture" takes.

# gcgo <flags> <presses> <seconds> <what the log must say>…: as go, with flags of its own and a profile of its own
gcgo() {
    local flags="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/gapfix-c" --log "$T/log" $NET $flags --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do |   page |   motion |   scan |   sync |   room )" "$T/log" | tail -n 40; exit 1; }
    done
    echo "ok $n: $acts"
}
gclooks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }

# ---------- less motion (#9) ----------
# Settings, a page, back, the mood menu: with motion each begins a change (smooth.rs); with less motion none does
gcgo "" "settings,look,key:Escape,library,look,key:Escape,look" 4 '   motion true | changes '
grep -E '^   motion true \| changes [1-9]' "$T/log" >/dev/null || { echo "FAILED: with motion, nothing came in as a change"; exit 1; }
grep -E '^   motion true .*\| panels in from 0\.' "$T/log" >/dev/null || { echo "FAILED: with motion, Settings didn't fade in"; exit 1; }
gcgo "--less-motion" "settings,look,key:Escape,library,look,key:Escape,look,settings,look" 4 '   motion false | changes 0' 'panel Some(Settings)'
grep -E '^   motion false \| changes [1-9]' "$T/log" >/dev/null && { echo "FAILED: with less motion, a change still came in"; exit 1; }
grep -E '^   motion false .*\| panels in from 0\.' "$T/log" >/dev/null && { echo "FAILED: with less motion, Settings still faded in"; exit 1; }

# ---------- the pictures of the codes ----------
# (tests/pic-qr-tg.png: https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ; tests/pic-qr-lib.png:
# netherflow-library:1/ABCDEFGHJKMNPQRS)

# ---------- Listen together: Scan the code (#13) ----------
# its panel's button: the scanner for its code, Listen together's panel closed; "Choose a picture" pressed (--pick: a
# Spotify album's code) — not a session's code, said so; then a session's: joined, its panel open
gcgo "--pick tests/pic-qr.png" "together,look,tg:scan,look,look,click:803:685,$(gclooks 6),scanpic:tests/pic-qr-tg.png,$(gclooks 6)" 9 \
    'scan open true | note No camera here. Choose a picture of the code instead. | for Together' \
    'scan open true | note Not a Listen together code. Your friend'"'"'s people button shows it. | for Together' \
    'scan opened https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ' 'panel Some(Together)' 'code ABC-DEF-GHJ'
grep -F 'do tg:scan -> ' "$T/log" | grep -qF 'panel None' || { echo "FAILED: Listen together's panel didn't give way to the scanner"; exit 1; }

# ---------- Sync everywhere: Scan a code (#14) ----------
# Settings › Sync › Everywhere's button: the scanner for a library code; a Spotify album's code — not one, said so; the
# library code's picture: joined, Sync's panel open (no library has it at the stand-in: said so, as for a typed one)
gcgo "--pick tests/pic-qr.png" "syncpanel,look,sync:scan,look,look,click:803:685,$(gclooks 6),scanpic:tests/pic-qr-lib.png,$(gclooks 6)" 9 \
    'scan open true | note No camera here. Choose a picture of the code instead. | for Library' \
    'note Not a library code. Find it in Settings › Sync. | for Library' \
    'scan opened library ABCDEFGHJKMNPQRS' 'panel Some(Sync)' 'runs 1 | say No library has that code: check it on your other device.'
# (joined as a typed code is: that code's copy asked for at the relay — the stand-in, which has none)
grep -qF 'GET netherflow-relay.netherflow.workers.dev/l/7f712a89b12ffde1114e6a9cf93267da' "$T/net.log" || { echo "FAILED: the scanned library code's copy wasn't asked for"; exit 1; }
# (a library code read from Import's scanner joins too, as the page's scanGot from any mode)
gcgo "" "importpage,scan,look,scanpic:tests/pic-qr-lib.png,$(gclooks 6)" 6 'scan opened library ABCDEFGHJKMNPQRS' 'panel Some(Sync)'
