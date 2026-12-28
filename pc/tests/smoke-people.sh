# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# With your people (people.rs), pressed through: read into smoke.sh near its end (go, $T, $NET, $EXE, the stand-in).
# Nothing here reaches the person's real relay or the Discord app on this PC: the relay is the stand-in
# (tests/standin_people.py), Discord a pretend one that keeps what it's sent in the run's own profile folder.

# pgo <profile> <presses> <seconds> <what the log must say>…: as go, with a profile folder of this part's own
pgo() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|   discord|discord|   share|   room|people|play )" "$T/log"; exit 1; }
    done
    echo "ok $n: $acts"
}

# ---------- Discord status ----------
# turned on: the pretend Discord is greeted and told the song, in the app's words; paused: cleared — four seconds
# after the last change, never sooner
pgo people-d "set:Discord status=On,look,look,toggle,look,look,look,look,look,look,look,look,look,look" 7 \
    'discord sent hello' 'discord sent Crystal clear | by The Testers | Demo | ' ' | https://volodya-rua.github.io/NetherFlow/' 'discord On | sent 3 | last cleared'
# (what it was sent, as the real one would get it: three frames — the handshake, the song, the clearing)
frames=$(python -c "
import struct, sys
b = open(sys.argv[1], 'rb').read(); at = 0; ops = []
while at < len(b):
    op, n = struct.unpack('<ii', b[at:at + 8]); ops.append('%d%s' % (op, ':song' if b'\"details\":\"Crystal clear\"' in b[at + 8:at + 8 + n] else '')); at += 8 + n
print(' '.join(ops))" "$T/people-d/discord-pipe.bin")
[ "$frames" = "0 1:song 1" ] || { echo "FAILED: the pretend Discord was sent \"$frames\", not the handshake, the song, the clearing"; exit 1; }
# (started again: kept) and off again
pgo people-d "look,set:Discord status=Off,look" 2.5 'discord On | sent 0' 'discord Off | sent 0'
# the real way to Discord, its own pipe, against a stand-in of it (tests/discord_pipe.py — never the real one: the app,
# given its name, tries no other): greeted, READY, its ping answered, the song taken as Discord checks it
python tests/discord_pipe.py "$T/dp.name" "$T/dp.log" &
DP=$!
timeout 10 bash -c "until grep -qs ready '$T/dp.log'; do :; done" || { echo "FAILED: the stand-in of Discord's pipe didn't start"; kill $DP; exit 1; }
export NETHERFLOW_DISCORD_PIPE="$(cat "$T/dp.name")"
pgo people-dp "set:Discord status=On,look,look,look,look,look,look,look" 5 'discord sent hello' 'discord sent Crystal clear | by The Testers'
unset NETHERFLOW_DISCORD_PIPE
kill $DP
{ grep -q '^hello ok ' "$T/dp.log" && grep -q '^pong ' "$T/dp.log" && grep -q '^activity ok Crystal clear | by The Testers' "$T/dp.log" && ! grep -q 'error' "$T/dp.log" && ! grep -q 'discord sent refused' "$T/log"; } || { echo "FAILED: Discord's pipe wasn't told the song as Discord takes it"; cat "$T/dp.log"; exit 1; }

# ---------- Share a playlist ----------
# the demo's 8 songs and a found one (Apple's) in a playlist, shared: its short link made on the relay, the sheet with
# its code (all 9 songs in it) and Stop sharing (a link made here)
# (what the stand-in was asked from here on: in a grouped run, other parts' runs before these put their own links)
from=$(($(wc -l < "$T/net.log") + 1))
pgo people-s "newlist:Road songs,addall:0,search,type:crystal,look,look,look,result:0,look,addto:0,list:0,share,look,look,look,look" 7.6 \
    'lists ["Road songs (9)"]' 'share https://volodya-rua.github.io/NetherFlow/p/#s.' '| sheet 9 of 9 ours |'
link=$(grep -o 'share https://volodya-rua.github.io/NetherFlow/p/#s\.[A-Za-z0-9]*\.[A-Za-z0-9_-]*' "$T/log" | tail -1 | cut -c7-)
[ "$(tail -n +$from "$T/net.log" | grep -c '^PUT netherflow-relay.netherflow.workers.dev/s/')" = 1 ] || { echo "FAILED: the short link wasn't put on the relay, once"; exit 1; }
# opened on another device (a profile of its own): the playlist, all of it — Apple's song looked up by its id
pgo people-o "openlink:$link,look,look,look,look" 3.5 'said Imported Road songs: 9 songs, ready to play' 'lists ["Road songs (9)"]' 'page Some(Playlist(' 'opened Road songs (9)'
grep -qF 'itunes.apple.com/lookup {"id": "1001"' "$T/net.log" || { echo "FAILED: the shared Apple song wasn't looked up by its id"; exit 1; }
# shared again, unchanged: the same link, nothing put again; Stop sharing, pressed twice — then the link no longer opens
pgo people-s "list:0,share,look,look,sheet:stop,look,sheet:stop,look,look,look,look" 5.6 "share $link" '| sheet 9 of 9 ours sure |' 'said Stopped sharing: that link no longer opens'
[ "$(tail -n +$from "$T/net.log" | grep -c '^PUT netherflow-relay')" = 1 ] || { echo "FAILED: shared again unchanged, the link was put again"; exit 1; }
pgo people-o2 "openlink:$link,look,look,look" 3 'said That shared playlist is gone' 'opened gone'

# ---------- Listen together ----------
# three copies of the app at once, each its own profile, on the stand-in's relay: Ana starts a session (a test run may
# name its code) with a found song playing, her panel open; Ben joins with the code as it's read out — her song, at her
# place in it; she pauses, so does he; her reaction floats up on his screen; she ends it, and he's told. Cai's code
# has nobody behind it.
looks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }
tgo() { # tgo <profile> <presses> <seconds>: its log in $T/log-<profile>
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$1" --log "$T/log-$1" $NET --do "$2" --quit "$3"
}
tgwant() { # tgwant <profile> <what its log must say>…
    local who="$1" want
    shift
    for want in "$@"; do
        grep -qF -- "$want" "$T/log-$who" || { echo "FAILED, run $n: no \"$want\" in $who's run"; grep -E "^(do|   room|people|together)" "$T/log-$who"; exit 1; }
    done
}
n=$((n + 1))
rm -f "$T"/log-people-[abc]
tgo people-a "tg:name=Ana,search,type:crystal,look,look,look,result:0,look,tg:start=ABCDEFGHJ,together,$(looks 11),toggle,$(looks 4),tg:react=1,$(looks 3),tg:leave,look,look,look" 15 &
A=$!
tgo people-c "tg:join=ZZZ-ZZZ-ZZZ,$(looks 22)" 10.5 &
C=$!
tgo people-b "tg:name=Ben,together,tg:join=ABC,$(looks 9),tg:join=abc-def-ghj,$(looks 22)" 15.5 || { echo "FAILED, run $n: Ben's app stopped answering or fell over"; exit 1; }
wait $A || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
wait $C || { echo "FAILED, run $n: Cai's app stopped answering or fell over"; exit 1; }
tgwant people-a 'room Host | code ABC-DEF-GHJ | members 1 ["Ana"]' 'said Ben joined' 'room Host | code ABC-DEF-GHJ | members 2 ["Ana", "Ben"] | host true' 'panel Some(Together)' 'room Off | code - | members 0'
tgwant people-b 'status A code has 9 letters and numbers' 'said Joined: listening together' 'room Guest | code ABC-DEF-GHJ | members 2 ["Ana", "Ben"] | host true' \
    '-> Crystal Clear | playing true' '-> Crystal Clear | playing false' '| floats 1 |' 'said The session ended' 'room Off | code - | members 0'
tgwant people-c "status No session with that code (or it's ended)" 'room Off | code - | members 0 [] | host false | heard 0'
# (both rooms' topics as the page's, asked for at the stand-in; nothing put on the relay that it could read)
[ "$(grep -c '^GET netherflow-relay.netherflow.workers.dev/mqtt {"t": "nf2/6c8cf19e2f9d95cf6627df22f7eb8fba"}' "$T/net.log")" = 2 ] || { echo "FAILED: Ana and Ben weren't in the page's room for ABC-DEF-GHJ"; exit 1; }
grep -q '^MQTT nf2/6c8cf19e2f9d95cf6627df22f7eb8fba publish' "$T/net.log" && ! grep -q 'in clear!' "$T/net.log" || { echo "FAILED: the room's messages weren't sealed"; exit 1; }
# (Ben at Ana's place in the song: their times, step by step, while both played it)
python - "$T/log-people-a" "$T/log-people-b" <<'EOF' || { echo "FAILED: Ben wasn't at Ana's place in the song"; exit 1; }
import re, sys
def steps(path):
    return [(m.group(1), m.group(2) == "true", float(m.group(3))) for m in (re.match(r"do \S+ -> (.*?) \| playing (\w+) \| t ([\d.]+)", l) for l in open(path, encoding="utf-8")) if m]
both = [(a[2], b[2]) for a, b in zip(steps(sys.argv[1]), steps(sys.argv[2])) if a[0] == b[0] == "Crystal Clear" and a[1] and b[1]]
sys.exit(0 if len(both) >= 3 and all(abs(a - b) < 1.5 for a, b in both[-3:]) else "Ana and Ben at: %s" % both)
EOF
echo "ok $n: Listen together, three at once"
# … to a song's end, Smooth mix and Autoplay on, as they come: nothing of Ben's own is mixed in there, and no skip of his
# reaches Ana (28 Dec: one a frame, songs skipped for both) — her next song starts on both
n=$((n + 1))
tgo people-d "tg:name=Ana,search,type:crystal,look,look,look,result:0,look,tg:start=BCDEFGHJK,together,rest:7,seek:0.86,$(looks 48)" 36 &
A=$!
sleep 5
tgo people-e "tg:name=Ben,rest:0.5,tg:join=BCDEFGHJK,together,$(looks 66)" 31 || { echo "FAILED, run $n: Ben's app stopped answering or fell over"; exit 1; }
wait $A || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
tgwant people-e 'said Joined: listening together' '-> Crystal Clear | playing true'
both=$(for who in d e; do grep '^play ' "$T/log-people-$who" | sed '1,/^play Crystal Clear /d' | head -1; done | sort | uniq -c | sed 's/^ *//')
[ "${both%% *}" = 2 ] && [ "$(grep -c '^play ' <<< "$both")" = 0 ] && ! grep -q '^said .*skipped' "$T/log-people-d" && ! grep -q '^mix begins' "$T/log-people-e" \
    || { echo "FAILED, run $n: at the song's end a guest skipped it for everyone, mixed in its own, or didn't follow ($both)"; grep -hE "^(play|mix|ended|said) " "$T/log-people-d"; echo; grep -hE "^(play|mix|ended|said) " "$T/log-people-e"; exit 1; }
echo "ok $n: Listen together, to a song's end"
