# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Listen together requests (people/knock.rs): read into smoke.sh near its end (go, $T, $NET, $EXE, the stand-in).
# Two copies of the app at once, each its own profile, through the stand-in's relay — never the real relay, never the
# real Discord (a pretend one: people/discord.rs). Ana plays a song with Discord status on; her status's button holds a
# Listen link; Ben is started with it, his app plays her song and asks; he says Yes; she accepts → one session for both.
# Again with Reject → Ben is told; again with no answer → Ben is told that after a minute.
# KNOCK_SHOTS=<folder>: the popups' pictures too, at 1080p and 4K.
export NETHERFLOW_OPEN_LIVE=1 # (as once the website's /o/ page is up: links.rs)

kgo() { # kgo <profile> <presses> <seconds> [more of the app's flags]: its log in $T/log-<profile>
    local who="$1" acts="$2" secs="$3"
    shift 3
    rm -f "$T/log-$who"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$who" --log "$T/log-$who" $NET --do "$acts" --quit "$secs" "$@"
}
kwant() { # kwant <profile> <what its log must say>…
    local who="$1" want
    shift
    for want in "$@"; do
        grep -qF -- "$want" "$T/log-$who" || { echo "FAILED, run $n: no \"$want\" in $who's run"; grep -E "^(do |knock|link|discord|   knock|   room|said)" "$T/log-$who" | tail -40; exit 1; }
    done
}
# Ana's start: her name, Discord status on, a found song playing; then the presses given — in the background
ana() { # ana <profile> <presses after the song> <seconds> [flags]
    local who="$1" acts="$2" secs="$3"
    shift 3
    kgo "$who" "tg:name=Ana,set:Discord status=On,search,type:crystal,look,look,look,result:0,look,wait:knock listening,$acts" "$secs" "$@" &
    ANA=$!
    timeout 60 bash -c "until grep -qs 'netherflow://listen/' '$T/log-$who'; do sleep 0.2; done" || { echo "FAILED, run $n: Ana's status had no Listen link"; grep -E "^(discord|knock|   discord|   knock)" "$T/log-$who"; kill $ANA 2>/dev/null; exit 1; }
    LINK=$(grep -o 'netherflow://listen/[0-9a-f]*\.[A-Za-z0-9_-]*/[A-Za-z0-9_-]*/[A-Za-z0-9._-]*' "$T/log-$who" | tail -1)
}
# Ben's presses wait for what Ana's must say: Ana's checked once both have ended
both() { wait $ANA 2>/dev/null; }

# ---------- accepted: one session for both ----------
n=$((n + 1))
ana knock-a "wait:knock from,look,wait:knock from,knock:accept,$(for i in $(seq 24); do printf 'look,'; done)look" 30
kwant knock-a 'discord sent Crystal Clear | by ' '| https://volodya-rua.github.io/NetherFlow/o/#netherflow://listen/'
kgo knock-b "look,look,knock:yes,wait:knock answer,$(for i in $(seq 16); do printf 'look,'; done)look" 18 "$LINK"
both
kwant knock-b 'link listen Ana' 'knock offer Ana' 'knock asked Ana as ' 'knock answer yes' 'opened song Crystal Clear' '   room Guest'
kwant knock-a 'knock from ' 'knock accepted ' 'knock sent the session to ' '   room Host'
code=$(grep -o '   room Host | code [A-Z0-9-]*' "$T/log-knock-a" | tail -1 | cut -c21-)
kwant knock-b "   room Guest | code $code | members 2"
kwant knock-a "   room Host | code $code | members 2"
grep -q ' in clear!' "$T/net.log" && { echo "FAILED, run $n: a request went through the relay unsealed"; exit 1; }
echo "ok $n: Ben asked, Ana accepted: both in session $code"
# (the terms not agreed to yet: her link waits — no song looked up, nobody asked, no name, nothing sent —, and opens as they are)
kgo knock-n "look,look,look,countbox,agree,look,look,look,look" 6 --agreement "$LINK"
kwant knock-n 'link kept' 'link listen Ana' 'knock offer Ana'
! sed '/^do countbox/q' "$T/log-knock-n" | grep -q 'link listen\|knock offer\|knock asked' || { echo "FAILED, run $n: a request offered before the terms were agreed to"; exit 1; }
# (nor a friend's session joined or a playlist edited together from their links: no relay hears of it)
relays=$(grep -c '/mqtt' "$T/net.log")
kgo knock-t "look,openlink:https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ,look,look,look,look" 7 --agreement
kwant knock-t 'status Agree to the terms first'
kgo knock-e "look,openlink:https://volodya-rua.github.io/NetherFlow/p/#e.ABCDEFGHJKLMNPQR,look,look,look,look" 7 --agreement
[ "$relays" -gt 0 ] && [ "$(grep -c '/mqtt' "$T/net.log")" = "$relays" ] || { echo "FAILED, run $n: a relay was asked before the terms were agreed to"; grep '/mqtt' "$T/net.log" | tail -3; exit 1; }

# ---------- rejected ----------
n=$((n + 1))
ana knock-ar "wait:knock from,look,wait:knock from,knock:reject,$(for i in $(seq 12); do printf 'look,'; done)look" 34
kgo knock-br "look,look,knock:yes,wait:knock answer,$(for i in $(seq 30); do printf 'look,'; done)look" 28 "$LINK"
both
kwant knock-ar 'knock rejected '
kwant knock-br 'knock answer no' '| ask said Ana said no to listening together.' '   room Off'
echo "ok $n: Ana rejected: Ben was told"

# ---------- no answer, then Cancel ----------
n=$((n + 1))
ana knock-an "$(for i in $(seq 40); do printf 'look,'; done)look" 75
kgo knock-bn "look,look,knock:yes,wait:knock asked,rest:62,look,look" 72 "$LINK"
kwant knock-bn 'knock asked Ana' 'knock no answer' '| ask said No answer from Ana.'
both
kwant knock-an 'knock from '
echo "ok $n: no answer in a minute: Ben was told"

n=$((n + 1))
ana knock-ac "wait:knock from,look,wait:knock taken back,$(for i in $(seq 4); do printf 'look,'; done)look" 24
kgo knock-bc "look,look,knock:yes,wait:knock asked,look,look,knock:cancel,look,look" 10 "$LINK"
both
kwant knock-bc 'knock cancelled' '| ask -'
kwant knock-ac 'knock taken back' '| waiting 0 |'
echo "ok $n: Cancel took the request back"

# ---------- requests off: the plain song's link, nothing heard ----------
n=$((n + 1))
kgo knock-off "tg:name=Ana,set:Listen together requests=Off,set:Discord status=On,search,type:crystal,look,look,look,result:0,$(for i in $(seq 14); do printf 'look,'; done)look" 12
kwant knock-off '| https://volodya-rua.github.io/NetherFlow/o/#netherflow://p/%23' '   knock Off | door shut'
grep -q 'netherflow://listen/' "$T/log-knock-off" && { echo "FAILED, run $n: a Listen link with requests off"; exit 1; }
echo "ok $n: requests off: no door, the plain link"

# ---------- the popups' pictures ----------
if [ -n "$KNOCK_SHOTS" ]; then
    mkdir -p "$KNOCK_SHOTS"
    for size in 1920x1080 3840x2160; do
        rm -rf "$T/knock-s1" "$T/knock-s2"
        timeout 120 "$EXE" --offscreen --mute --demo --size $size --profile "$T/knock-s1" --log "$T/log-s1" $NET --do "look" --shot "$KNOCK_SHOTS/offer-$size.png" --at 5 --quit 8 "$LINK" &
        timeout 120 "$EXE" --offscreen --mute --demo --size $size --profile "$T/knock-s2" --log "$T/log-s2" $NET --do "look,look,knock:yes" --shot "$KNOCK_SHOTS/asking-$size.png" --at 5 --quit 8 "$LINK"
        wait
        ana knock-s3 "look" 20 --size $size --shot "$KNOCK_SHOTS/request-$size.png" --at 16
        kgo knock-s4 "look,look,knock:yes" 12 "$LINK"
        both
        ana knock-s5 "wait:knock from,look,wait:knock from,knock:reject,look" 20
        kgo knock-s6 "look,look,knock:yes,wait:knock answer,look,look,look" 12 "$LINK" --size $size --shot "$KNOCK_SHOTS/said-no-$size.png" --at 10
        both
    done
    echo "pictures in $KNOCK_SHOTS"
fi
