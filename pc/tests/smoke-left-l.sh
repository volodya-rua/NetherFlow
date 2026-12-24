# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Part left-l's pieces (6 Dec), read into smoke.sh near its end (it gives $EXE, $T, $NET, n and the stand-in): Redline's
# 3D race in the motorway's place (themes.rs race_ready, race.rs); the small volume ruler a window narrower than the
# least (a bigger Interface size) opens from the bar's button (volume.rs); the public relays when NetherFlow's own is
# down, for Listen together and playlists edited together (people/relay.rs; tests/standin_left_l.py stands in for
# them — the real ones are never asked).
# Settings' Pictures row, the fourth, is the edges part's: smoke-edges.sh.

# llgo <profile> <size> <presses> <seconds>: a run of its own, its log in $T/log-<profile>
llgo() {
    timeout 180 "$EXE" --offscreen --mute --demo --size "$2" --profile "$T/$1" --log "$T/log-$1" $NET --do "$3" --quit "$4"
}
# llorder <profile> <what its log must say>…: each on a line after the one before's (one given as /…/: a regex)
llorder() {
    python - "$T/log-$1" "${@:2}" <<'EOF' || { echo "FAILED, run $n: $1's run"; exit 1; }
import re, sys
lines, at = open(sys.argv[1], encoding="utf-8").read().splitlines(), 0
for want in sys.argv[2:]:
    regex = len(want) > 1 and want[0] == want[-1] == "/"
    found = next((i for i in range(at, len(lines)) if (re.search(want[1:-1], lines[i]) if regex else want in lines[i])), None)
    if found is None:
        print("no %r after line %d of %d:" % (want, at, len(lines)))
        print("\n".join([l for l in lines[at:] if re.match(r"do |   (volume|room|collab|said|theme|dash)", l)][:40]))
        sys.exit(1)
    at = found + 1
EOF
}
# llrun <profile> <size> <presses> <seconds> <what its log must say, in that order>…: one run, checked
llrun() {
    local who="$1" size="$2" acts="$3" secs="$4"
    shift 4
    n=$((n + 1))
    rm -f "$T/log-$who"
    llgo "$who" "$size" "$acts" "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    llorder "$who" "$@"
    echo "ok $n: $who: $acts"
}
lllooks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }
# llmode <mode>: the stand-in's public relays for the runs that follow — up (two answer, one refuses), down (… and
# NetherFlow's own refuses), off (none answers: what every other part's runs find)
llmode() {
    python -c "import sys, urllib.request; urllib.request.urlopen(sys.argv[1]).read()" "http://127.0.0.1:$(cat "$T/port")/left-l.standin/$1" || { echo "FAILED: the stand-in's public relays weren't set $1"; exit 1; }
}

# ---------- Redline and its 3D race ----------
# Redline at Extreme+: its night motorway while the race loads, and under the race as it fades in; once the race covers
# the window, the plain backdrop under it (the motorway not drawn) and the dash on the race car's speed — a gear every
# 45 km/h; a full page over it: the motorway back at once, under the race's fade-out; the page closed: the race again
n=$((n + 1))
rm -f "$T/log-ll-race"
llgo ll-race 1280x800 "settings,set:Theme=Redline,key:Escape,$(lllooks 50),search,look,look,key:Escape,$(lllooks 6)" 26.5 || { echo "FAILED, run $n: the app stopped answering or fell over (Redline's race)"; exit 1; }
python - "$T/log-ll-race" <<'EOF' || { echo "FAILED, run $n: Redline's doors to its race"; grep -E "^(do |   theme|   dash|   race [A-Z])" "$T/log-ll-race" | tail -n 40; exit 1; }
import math, re, sys
steps, cur = [], None
for l in open(sys.argv[1], encoding="utf-8"):
    if l.startswith("do "):
        cur = {"do": l.split()[1]}
        steps.append(cur)
    elif cur is not None:
        for k, pat in (("scene", r"   theme Redline [|] scene (\w+)"), ("fade", r"   race .*[|] shown (\w+) [|] fade [\d.]+ [(]([\d.]+)[)]"), ("dash", r"   dash [|] gear (\w+) [|] kmh (\d+) [|] rev [\d.]+ [|] race (\w+)")):
            m = re.match(pat, l)
            if m:
                cur[k] = m.groups()
search = next(i for i, s in enumerate(steps) if s["do"] == "search")
steps = [dict(s, at=i) for i, s in enumerate(steps) if {"scene", "fade", "dash"} <= s.keys()]
for s in steps:
    covered = s["fade"][0] == "true" and float(s["fade"][1]) > 0.999  # (unrounded, as the door compares it: race_drawn)
    gear, kmh, race = s["dash"]
    assert (s["scene"][0] == "Gradient") == covered == (race == "true"), s
    assert race == "false" or gear == str(min(7, max(1, math.ceil(int(kmh) / 45)))), s
covered = [s["at"] for s in steps if s["dash"][2] == "true"]
assert covered and covered[0] < search < covered[-1], "the race never covered the window, or not before and after the page"
assert any(s["scene"][0] == "Redline" and s["at"] < covered[0] for s in steps), "no motorway while the race loaded"
assert any(s["dash"][2] == "false" and search <= s["at"] <= search + 2 for s in steps), "the motorway not back under a page"
EOF
echo "ok $n: Redline: the motorway till its race covers the window, the plain backdrop under the race, the dash on its car's speed"

# ---------- The small volume slider ----------
# a window narrower than the least (1000 x 700 at Interface size 125%: 800 points): no ruler in the bar — its button
# opens the small one above it (the page's volume menu): a press on a tick of its ruler, the third right of the needle,
# brings it under the needle (a tick each volume: 103, its strength 3^(3/200)); the arrow keys then its (one each), End
# and Home its ends, Page Up twenty (20: 10^-2.4, every step 0.6 dB); Esc closes it; the button opens and closes it
llrun ll-vol 1000x700 "set:Interface size=125%,look,click:750:492,look,click:648:343,look,key:ArrowRight,key:ArrowRight,look,key:End,look,key:Home,look,key:PageUp,look,key:Escape,look,click:750:492,look,click:750:492,look" 9.5 \
    'volume 1.0000 | muted false | menu true | slider 1.000 | says 100% | keys false | box 468,299 300x169 | button 750,492' \
    '/frames after click:750:492: [0-9]+ \| work worst/' \
    'volume 1.0166 | muted false | menu true | slider 1.015 | says 103% BOOST | keys true' 'volume 1.0278 | muted false | menu true | slider 1.025 | says 105% BOOST | keys true' \
    'volume 3.0000 | muted false | menu true | slider 2.000 | says 300% BOOST | keys true' 'volume 0.0000 | muted false | menu true | slider 0.000 | says 0% | keys true' \
    'volume 0.0040 | muted false | menu true | slider 0.200 | says 20% | keys true' 'volume 0.0040 | muted false | menu false' \
    'volume 0.0040 | muted false | menu true' 'volume 0.0040 | muted false | menu false'
# (kept) the wheel over the button, 5 a notch (25: 10^-2.25); the menu's Mute mutes and closes it; a press outside
# closes it; the arrow keys aren't its till its slider is pressed (they're the song's); the queue opening closes it
llrun ll-vol 1000x700 "hover:750:492,wheel:30,look,click:750:492,look,click:528:441,look,click:750:492,look,click:500:150,look,click:750:492,look,key:ArrowLeft,look,key:Q,look" 8 \
    'volume 0.0056 | muted false | menu false' 'volume 0.0056 | muted false | menu true | slider 0.250 | says 25% | keys false' 'volume 0.0056 | muted true | menu false' \
    'volume 0.0056 | muted true | menu true' 'volume 0.0056 | muted true | menu false' 'volume 0.0056 | muted true | menu true | slider 0.250 | says 25% | keys false' \
    'volume 0.0056 | muted true | menu true | slider 0.250 | says 25% | keys false' 'panel Some(Queue)' 'volume 0.0056 | muted true | menu false'

# ---------- The public relays, when NetherFlow's own is down ----------
# Listen together (the page's list for a room: NetherFlow's relay, then the three public ones in an order its topic
# picks — VWX-YZ2-34E's has the one that refuses first): Ana starts while NetherFlow's is down — on the public relay
# that answers; NetherFlow's back, Ben joins: nobody there, so after 7 s he looks on the others in turn, finds Ana and
# joins her. Sealed there too; NetherFlow's relay asked once each.
TGT=nf2/c1cbac1f5d30a550c5d31142eb1bcae6
n=$((n + 1))
rm -f "$T"/log-ll-tg-[ab]
llmode down
llgo ll-tg-a 1280x800 "tg:name=Ana,tg:start=VWXYZ234E,$(lllooks 95)" 40 & # (time for Ben's app to start on a busy computer)
A=$!
for i in $(seq 200); do grep -q "room Host | code VWX-YZ2-34E | .* | relay 2$" "$T/log-ll-tg-a" 2>/dev/null && break; sleep 0.1; done
llmode up
llgo ll-tg-b 1280x800 "tg:name=Ben,tg:join=VWX-YZ2-34E,$(lllooks 35)" 15.5 || { echo "FAILED, run $n: Ben's app stopped answering or fell over"; exit 1; }
wait $A || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
llorder ll-tg-a '/room Host [|] code VWX-YZ2-34E [|] members 1 .*[|] relay 2$/' 'said Ben joined' '/room Host [|] code VWX-YZ2-34E [|] members 2 .*[|] host true [|] .*[|] relay 2$/'
llorder ll-tg-b '/room Guest [|] code VWX-YZ2-34E [|] .*[|] relay 0$/' 'said Joined: listening together' '/room Guest [|] code VWX-YZ2-34E [|] members 2 .*[|] host true [|] .*[|] relay 2$/'
grep -qF "RELAY refused netherflow-relay.netherflow.workers.dev $TGT" "$T/net.log" && grep -q "^RELAY refused broker.emqx.io:8084" "$T/net.log" \
    && [ "$(grep -c "^GET netherflow-relay.netherflow.workers.dev/mqtt {\"t\": \"$TGT\"}" "$T/net.log")" = 2 ] \
    && [ "$(grep -c "^RELAY broker.hivemq.com:8884 $TGT subscribed" "$T/net.log")" = 2 ] && grep -q "^RELAY broker.hivemq.com:8884 $TGT publish" "$T/net.log" \
    && ! grep -q "^RELAY .*in clear!" "$T/net.log" || { echo "FAILED, run $n: Listen together wasn't on the public relays as the page's, sealed"; grep -E "^RELAY|$TGT" "$T/net.log"; exit 1; }
echo "ok $n: Listen together, NetherFlow's relay down: Ana on a public one; back up, Ben looks further and finds her there"

# playlists edited together (the page's list for a code: NetherFlow's relay, then the three public ones in an order the
# code picks, all tried at once, the first in that order that answers taken): NetherFlow's down — Ana's Edit together
# keeps her copy on a public relay; Ben opens her link: on the same one, the playlist as it's kept there
python - "$T" <<'EOF'
import json, os, sys
def song(i, name, secs):
    return {"trackId": str(i), "trackName": name, "artistName": "The Testers", "collectionName": "Crystal Clear", "trackTimeMillis": secs * 1000, "artistId": 501, "primaryGenreName": "Pop",
            "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/9001/100x100bb.jpg", "previewUrl": "https://audio-ssl.itunes.apple.com/preview/%d.m4a" % i}
night = {"id": "pllcola0", "name": "Night songs", "tracks": [song(1001, "Crystal Clear", 215), song(1003, "Glass Harbour", 201), song(1004, "Tide and Tether", 187)]}
for name, lists in (("ll-col-a", [night]), ("ll-col-b", []), ("ll-col-z", [])):
    os.makedirs(os.path.join(sys.argv[1], name), exist_ok=True)
    with open(os.path.join(sys.argv[1], name, "store.json"), "w", encoding="utf-8") as f:
        json.dump({"netherflow.library": {"liked": [], "playlists": lists, "albums": []}}, f)
EOF
llmode down
llrun ll-col-a 1280x800 "list:0,collab:edit,$(lllooks 8)" 4.5 '   share https://volodya-rua.github.io/NetherFlow/p/#e.' \
    '/collab "Night songs" [A-Z0-9]{16} live [|] songs .*"Tide and Tether".* [|] pushed 1 [|] got [0-9]+ [|] relay [12] [|] old -$/'
link=$(grep -o 'share https://volodya-rua.github.io/NetherFlow/p/#e\.[A-Z0-9]*' "$T/log-ll-col-a" | tail -1 | cut -c7-)
code=${link##*#e.}
at=$(grep "collab \"Night songs\" $code live" "$T/log-ll-col-a" | tail -1 | grep -o "relay [12]" | cut -c7)
# (the code's topic, as the page's; the public relay at that place in the code's list)
topic=$(python -c "import hashlib, sys; print('nf1/l' + hashlib.sha256(('nf-list:' + sys.argv[1]).encode()).hexdigest()[:32])" "$code")
host=$(python -c "import sys; print(['broker.emqx.io:8084', 'broker.hivemq.com:8884', 'test.mosquitto.org:8081'][(sum(map(ord, sys.argv[1])) + int(sys.argv[2]) - 1) % 3])" "$code" "$at")
grep -qF "RELAY refused netherflow-relay.netherflow.workers.dev $topic" "$T/net.log" && grep -q "^RELAY $host $topic publish [0-9]* kept$" "$T/net.log" \
    || { echo "FAILED, run $n: Ana's copy wasn't kept on the public relay $at ($host) when NetherFlow's was down"; grep -E "^RELAY|$topic" "$T/net.log"; exit 1; }
llrun ll-col-b 1280x800 "openlink:$link,$(lllooks 7)" 4.5 'said Joined Night songs: 3 songs, edited together' \
    "/collab \"Night songs\" $code live [|] songs .*\"Tide and Tether\".* [|] relay $at [|] old -$/"
# NetherFlow's back: Ana's app started again — on NetherFlow's relay, and on the first public one that answers too,
# where members still on an older NetherFlow are; meanwhile a link nobody kept: NetherFlow's relay, then the public
# ones from the next in turn, 7 s each (the one that refuses passed over), then said so
llmode up
n=$((n + 1))
rm -f "$T"/log-ll-col-[az]
from=$(($(wc -l < "$T/net.log") + 1)) # (the link nobody kept, asked from here: in a grouped run collab's own runs asked for it before)
llgo ll-col-z 1280x800 "openlink:https://volodya-rua.github.io/NetherFlow/p/#e.ZZZZZZZZZZZZZZZZ,$(lllooks 79)" 33 &
Z=$!
llgo ll-col-a 1280x800 "list:0,$(lllooks 16)" 8 || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
wait $Z || { echo "FAILED, run $n: the app joining stopped answering or fell over"; exit 1; }
llorder ll-col-a "/collab \"Night songs\" $code live [|] .*[|] relay 0 [|] old [12]$/"
llorder ll-col-z 'collab joining ZZZZZZZZZZZZZZZZ | from 0' 'collab joining ZZZZZZZZZZZZZZZZ | from 1' 'collab joining ZZZZZZZZZZZZZZZZ | from 2' \
    'collab joining ZZZZZZZZZZZZZZZZ | from 3' "said Not found: someone in it must open NetherFlow, then try again"
ztopic=$(python -c "import hashlib; print('nf1/l' + hashlib.sha256(b'nf-list:ZZZZZZZZZZZZZZZZ').hexdigest()[:32])")
[ "$(tail -n +$from "$T/net.log" | grep -c "^GET netherflow-relay.netherflow.workers.dev/mqtt {\"t\": \"$ztopic\"}")" = 1 ] && tail -n +$from "$T/net.log" | grep -q "^RELAY broker.hivemq.com:8884 $ztopic subscribed" \
    && tail -n +$from "$T/net.log" | grep -q "^RELAY test.mosquitto.org:8081 $ztopic subscribed" && [ "$(grep -c "^RELAY $host $topic subscribed" "$T/net.log")" -ge 3 ] \
    && ! grep -qE "^RELAY .*in clear!|^MQTT nf1/l.* dropped" "$T/net.log" \
    || { echo "FAILED, run $n: the public relays weren't asked as the page asks them"; grep -E "^RELAY|$ztopic|$topic" "$T/net.log"; exit 1; }
echo "ok $n: playlists edited together, NetherFlow's relay back: on it and on a public one; a link nobody kept, tried on each in turn"
llmode off
