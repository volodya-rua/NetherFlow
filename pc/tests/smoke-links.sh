# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# netherflow:// links (links.rs): read into smoke.sh near its end (go, $T, $NET, $EXE, the stand-in). Windows' registry is
# never touched here: test runs (off screen, their own --profile) never tell Windows anything.

# lgo <name> <link> <seconds> <what the log must say>…: the app started with that link, as Windows starts it
lgo() {
    local name="$1" link="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/links-$name" --log "$T/log" $NET --do "look,look,look,look" --quit "$secs" "$link" || { echo "FAILED, run $n: the app stopped answering or fell over ($link)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $link"; grep -E "^(do|link|said|play |   share|   presets dlg)" "$T/log"; exit 1; }
    done
    echo "ok $n: $link"
}

# a song's link: the catalogue's song looked up by its id and played
lgo song "netherflow://song/1001" 4 'link song 1001' 'opened song Crystal Clear' 'play '
# a shared playlist's (the /p/ page's own # part, a song's own link here — the second # as a browser may write it)
one=$(python -c "import zlib,base64;z=zlib.compressobj(9,zlib.DEFLATED,-15);d=z.compress(b'{\"n\":\"\",\"s\":\"US\",\"t\":[1003],\"o\":1}')+z.flush();print(base64.urlsafe_b64encode(d).decode().rstrip('='))")
lgo shared "netherflow://p/%23$one" 4 'link shared' 'opened song Glass Harbour'
# a Listen together room's or a playlist edited together's: never joined from a link (anyone's link would put you in their room)
lgo room "netherflow://p/%23t.ABCDEFGHJ" 2 'link other'
lgo collab "netherflow://p/%23e.ABCDEFGHJKLMNPQR" 2 'link other'
# a settings code: Add a code, with it in, to look at before it's used (nothing changed by the link alone)
lgo code "netherflow://code/NF1-abc" 2 'link code' 'presets dlg Add'
# anything else: said, nothing run
lgo other "netherflow://run/calc.exe" 2 'link other' "This version can't open that NetherFlow link"
# under the terms' sheet a link waits: nothing's looked up till they're agreed to, and it opens then
kept() { # kept <presses> <seconds>
    n=$((n + 1))
    rm -f "$T/log" "$T/net.log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/links-kept" --log "$T/log" $NET --agreement --do "$1" --quit "$2" "netherflow://song/1001" || { echo "FAILED, run $n: the app stopped answering or fell over (a link under the terms' sheet)"; exit 1; }
    grep -qF 'link kept' "$T/log" || { echo "FAILED, run $n: a link under the terms' sheet wasn't kept"; exit 1; }
}
kept "look,look,look,look" 3
! grep -qE '^link song|opened song' "$T/log" && ! grep -v ' api\.github\.com/' "$T/net.log" 2>/dev/null || { echo "FAILED, run $n: a link was opened before the terms were agreed to"; exit 1; }
kept "look,look,countbox,agree,look,look,look,look" 5
grep -qF 'link song 1001' "$T/log" && grep -qF 'opened song Crystal Clear' "$T/log" || { echo "FAILED, run $n: the link kept wasn't opened once the terms were agreed to"; grep -E "^(do|link|said|play |   share)" "$T/log"; exit 1; }
echo "ok $n: a link under the terms' sheet waited for them"
# the address Discord's button opens (its /o/ page, the link after its #), pasted in Search or shared to a phone's app:
# the link in it opened, never searched for (a friend's name and code are in it)
# — also with words before it, or without its https:// as browsers copy it
for l in "https://volodya-rua.github.io/NetherFlow/o/#netherflow://song/1001" "volodya-rua.github.io/NetherFlow/o/#netherflow://song/1001" "Join me: netherflow://song/1001"; do
    go "search,type:$l,look,look,look,look" 4 'link song 1001' 'opened song Crystal Clear' 'play '
    ! grep -qi 'volodya-rua\|netherflow%3A' "$T/net.log" || { echo "FAILED, run $n: a pasted link of the app's own was searched for"; grep -i 'volodya-rua\|netherflow%3A' "$T/net.log" | head -3; exit 1; }
done
# (a song's own /p/ link with what Facebook puts before its #)
go "search,type:https://volodya-rua.github.io/NetherFlow/p/?fbclid=x#$one,look,look,look,look" 4 'opened song Glass Harbour' 'play '
! grep -qi 'volodya-rua\|fbclid' "$T/net.log" || { echo "FAILED, run $n: a /p/ link with a ? in it was searched for"; exit 1; }

# a second start with a link, while the first runs: it hands the link over and ends, no window of its own
n=$((n + 1))
rm -rf "$T/links-one"
"$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/links-one" --one-copy --log "$T/lone1.log" $NET --do "look" --quit 25 &
FIRST=$!
timeout 60 bash -c "until [ -s '$T/links-one/instance' ] && grep -q '^first_frame' '$T/lone1.log' 2>/dev/null; do sleep 0.2; done" || { echo "FAILED, run $n: the first copy didn't start"; kill $FIRST 2>/dev/null; exit 1; }
rm -f "$T/lone2.log"
# (as Windows starts it: --link "<link>"; what follows the link, as a quote in a link could add, is never read as flags)
rm -f "$T/lone3.log"
timeout 30 "$EXE" --offscreen --mute --size 1280x800 --profile "$T/links-one" --one-copy --log "$T/lone2.log" --quit 20 --link "netherflow://song/1001" --log "$T/lone3.log" --no-such-flag
code=$?
[ $code = 0 ] || { echo "FAILED, run $n: the second start ended with $code"; kill $FIRST 2>/dev/null; exit 1; }
[ -e "$T/lone3.log" ] && { echo "FAILED, run $n: a flag after the link was read"; kill $FIRST 2>/dev/null; exit 1; }
[ -s "$T/lone2.log" ] && { echo "FAILED, run $n: the second start opened a window of its own"; kill $FIRST 2>/dev/null; exit 1; }
timeout 30 bash -c "until grep -q '^play ' '$T/lone1.log'; do sleep 0.2; done"
kill $FIRST 2>/dev/null
wait $FIRST 2>/dev/null
grep -q '^link song 1001' "$T/lone1.log" && grep -q '^play ' "$T/lone1.log" || { echo "FAILED, run $n: the open copy wasn't handed the link"; grep -E "^(again|link|play)" "$T/lone1.log"; exit 1; }
echo "ok $n: a second start handed its link to the open copy and ended"
