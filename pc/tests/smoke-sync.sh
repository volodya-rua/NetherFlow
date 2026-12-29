# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Sync (sync.rs), pressed through: read into smoke.sh near its end (go, $T, $NET, $EXE, the stand-in). Nothing here
# reaches the person's real relay, a real phone or another computer: Sync everywhere's relay is the stand-in
# (tests/standin_sync.py), and the swap over the Wi-Fi is two copies of the app on 127.0.0.1 — one the computer, the
# other playing the phone's part.

# sync_go <profile> <presses> <seconds> <what the log must say>…: as go, with a profile folder of this part's own
sync_go() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do |   page |   sync |   swap )" "$T/log" | tail -n 45; exit 1; }
    done
    echo "ok $n: $acts"
}
sync_looks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }
# sync_until <words> <n>: a look, then up to 8 s till the log has <words> — n times (the computer's wait for the phone,
# however long a busy PC takes to start it: on at once when it's come)
sync_until() { local i s=""; for i in $(seq "$2"); do s="$s,look,wait:$1"; done; echo "${s#,}"; }
sync_fail() { echo "FAILED: $1"; [ -n "$2" ] && grep -E "^(do |   page |   sync |   swap )" "$2" | tail -n 30; exit 1; }
# (a test run may give its code; its copy's address at the relay is made from it)
CODE=ABCDEFGHJKMNPQRS
LIB=netherflow-relay.netherflow.workers.dev/l/7f712a89b12ffde1114e6a9cf93267da

# ---------- Sync everywhere ----------
# turned on, on a computer with a playlist and a liked song: nothing at the relay yet, so its copy is put there
sync_go sync-a "newlist:Road songs,addall:0,like,sync:on=$CODE,$(sync_looks 6)" 4.6 \
    'liked 1 | lists ["Road songs (8)"]' 'sync ABCD-EFGH-JKMN-PQRS | busy false | synced true | ver 1 | runs 1 | say -'
[ "$(grep -c "^GET $LIB" "$T/net.log") $(grep -c "^PUT $LIB" "$T/net.log")" = "1 1" ] || sync_fail "turned on, the copy wasn't asked for and put, once each"
# (new terms not agreed to yet: the relay's asked nothing, however long it's open)
NET="$NET --agreement" sync_go sync-a "$(sync_looks 12)" 6 'sync ABCD-EFGH-JKMN-PQRS | busy false | synced true | ver 0 | runs 0'
[ "$(grep -c "^GET $LIB" "$T/net.log") $(grep -c "^PUT $LIB" "$T/net.log")" = "1 1" ] || sync_fail "the library was synced before the terms were agreed to"
# joined on another device by its code, typed as a person types it: the library there, and how much of it came
sync_go sync-b "sync:join=abcd-efgh-jkmn-pqrs,$(sync_looks 5)" 3.8 \
    'said Synced everywhere: 1 liked song and 1 playlist here' 'liked 1 | lists ["Road songs (8)"]' 'sync ABCD-EFGH-JKMN-PQRS | busy false | synced true | ver 2'
# there: the playlist renamed, a song taken out of it, another song liked, a playlist made with a song in it — synced
# by itself a few seconds after the last change (the songs came without the other device's place for them — sync's
# theirs —, so their options are a found song's: Save for offline above Remove from, Start radio and more under it)
sync_go sync-b "list:0,click:588:296,type:Trip,key:Enter,click:1190:548,click:1045:342,next,like,newlist:Night,addto:1,$(sync_looks 15)" 11 \
    'said Removed from Trip' 'liked 2 | lists ["Trip (7)", "Night (1)"]' 'sync ABCD-EFGH-JKMN-PQRS | busy false | synced true | ver 3'
# the first computer (started again: it syncs a moment after): all of that; there, the new playlist deleted and the first
# song no longer liked — Sync now
sync_go sync-a "$(sync_looks 8),dellist:1,dellist:1,like,sync:now,$(sync_looks 4)" 7.6 \
    'liked 2 | lists ["Trip (7)", "Night (1)"]' 'said Deleted Night' 'liked 1 | lists ["Trip (7)"]' 'busy false | synced true | ver 4'
# the other device again: the deleted playlist gone, the song no longer liked
sync_go sync-b "$(sync_looks 8),liked,look" 5 'liked 1 | lists ["Trip (7)"]' 'shown 1 | first नया गीत'
# Settings › Sync opens its panel
sync_go sync-a "settings,set:Sync=On,look" 2.4 'panel Some(Sync)'
# with no internet: said, and nothing else changes
NET="" sync_go sync-a "$(sync_looks 6)" 3.8 "sync ABCD-EFGH-JKMN-PQRS | busy false | synced true | ver 0 | runs 1 | say Offline: it syncs when you're back online" 'liked 1 | lists ["Trip (7)"]'
# a code that isn't one; one no library has (turned off again, and said why); Scan a code opens the scanner for a
# library code (smoke-gapfix-c.sh scans one)
sync_go sync-c "sync:join=hello,look,sync:join=ZZZZ-ZZZZ-ZZZZ-ZZZZ,$(sync_looks 4),sync:scan,look" 4.4 \
    "sync off | busy false | synced false | ver 0 | runs 0 | say That isn't a library code: 16 letters and numbers." \
    'sync off | busy false | synced false | ver 0 | runs 1 | say No library has that code: check it on your other device.' '| for Library'
# its page (the Experimental panels': spread/sync.rs), pressed as a person does: Type its code, a code that isn't one
# and Enter, the library's own typed over it and Join; Turn off, pressed twice; then Turn on, a library of its own
sync_go sync-p "set:Panels=Experimental,syncpanel,look,click:940:505,look,type:hello,key:Enter,look,key:ctrl+a,type:abcd-efgh-jkmn-pqrs,look,click:320:500,$(sync_looks 5),click:346:543,look,click:346:543,look,look,look,click:320:500,$(sync_looks 6)" 13.4 \
    "sync off | busy false | synced false | ver 0 | runs 0 | say That isn't a library code: 16 letters and numbers." \
    'said Synced everywhere: 1 liked song and 1 playlist here' 'liked 1 | lists ["Trip (7)"]' 'sync ABCD-EFGH-JKMN-PQRS | busy false | synced true' 'synced true | ver 1 | runs 2 | say -'
sed -n '/^do click:346:543/,$p' "$T/log" | grep -qF '   sync off | busy false | synced false' || sync_fail "Turn off, pressed twice on its page, didn't" "$T/log"
# New code, pressed twice: the library under a new code, the old copy deleted
sync_go sync-a "sync:new,look,sync:new,$(sync_looks 6)" 4.6 'said New code: give it to your other devices'
new=$(grep -o '^   sync [A-Z0-9-]* ' "$T/log" | tail -n 1 | cut -c9-27)
[ "${#new}" = 19 ] && [ "$new" != ABCD-EFGH-JKMN-PQRS ] || sync_fail "New code gave no new code ($new)" "$T/log"
[ "$(grep -c "^DELETE $LIB" "$T/net.log")" = 1 ] || sync_fail "the old code's copy wasn't deleted"
# …so the other device is told, and stops; given the new code, it syncs again
sync_go sync-b "$(sync_looks 8)" 4.6 'said Changed on another device: type its new code to sync' 'sync off | busy false'
sync_go sync-b "sync:join=$new,$(sync_looks 5)" 3.8 'said Synced everywhere: 1 liked song and 1 playlist here' "sync $new | busy false | synced true"
# Turn off, pressed twice: off on this device only
sync_go sync-b "sync:off,look,sync:off,look" 2.8 "sync $new | busy false" 'sync off | busy false | synced false | ver 0 | runs 0 | say -'
[ ! -f "$T/sync-b/netherflow.libsync.base.json" ] || sync_fail "turned off, the copy the last run left was kept"
# Delete everywhere, pressed twice: off, and its copy deleted at the relay
sync_go sync-a "sync:delete,sync:delete,look" 2.4 'said Sync everywhere is off, and its copy deleted' 'sync off | busy false'
[ "$(grep -c "^DELETE netherflow-relay.netherflow.workers.dev/l/" "$T/net.log")" = 2 ] || sync_fail "Delete everywhere didn't delete the copy"

# ---------- Once, with your phone (the swap) ----------
# the computer opens it (its code given: a test run's), the phone's part sends its library with that code: each has all
# of both after, said on each; the computer's closes a moment later (the computer waits for the phone, up to 80 s)
swap_pc() { # swap_pc <presses> <seconds>: the computer, in the background; its port in $port
    rm -f "$T/log-pc"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/sync-pc" --log "$T/log-pc" --do "$1" --quit "$2" &
    PC=$!
    timeout 20 bash -c "until grep -q '^   swap open' '$T/log-pc' 2>/dev/null; do sleep 0.2; done" || sync_fail "the computer's swap didn't open" "$T/log-pc"
    port=$(grep -o '^   swap open [0-9 ]* port [0-9]* on 127.0.0.1 ' "$T/log-pc" | head -n 1 | awk '{print $8}')
    [ -n "$port" ] || sync_fail "the computer's swap opened elsewhere than 127.0.0.1" "$T/log-pc"
}
swap_pc "newlist:Road songs,addall:0,swap:open=123456789012,$(sync_until 'swap closed | status Synced' 10)" 11
sync_go sync-ph "newlist:Phone songs,next,like,addto:0,swap:join=123456789012@$port,$(sync_looks 4)" 4.8 \
    'status Looking for your computer…' 'swap closed | status Synced with your computer: 1 playlist new here' 'liked 1 | lists ["Phone songs (1)", "Road songs (8)"]'
timeout 60 bash -c "until grep -q '^   swap closed | status Synced' '$T/log-pc'; do sleep 0.3; done" || sync_fail "the computer didn't take the phone's library in" "$T/log-pc"
grep -qF 'liked 1 | lists ["Road songs (8)", "Phone songs (1)"]' "$T/log-pc" && grep -qF 'swap closed | status Synced with your phone: 1 liked song and 1 playlist new here' "$T/log-pc" || sync_fail "the computer took in something else" "$T/log-pc"
wait $PC
# a code that isn't the computer's: refused, said on both; an older NetherFlow's code; no computer at that address;
# then Cancel closes it (once the phone's been: the computer waits for it, as above)
swap_pc "swap:open=123456789012,$(sync_until "status A phone tried a code that isn't this one" 10),swap:cancel,look,look" 12
sync_go sync-ph "swap:join=999 999 999 999@$port,look,look,look,swap:join=123456,look,swap:join=123456789012@1,$(sync_looks 6)" 6.6 \
    "status Wrong code: check the computer's screen" 'status That code is from an older NetherFlow: update the computer' \
    "status No computer found. Same Wi-Fi on both? Code still showing?"
wait $PC
grep -qF "status A phone tried a code that isn't this one" "$T/log-pc" && grep -qF 'do swap:cancel' "$T/log-pc" && [ "$(grep -A 40 'do swap:cancel' "$T/log-pc" | grep -c '^   swap closed | status -')" -ge 1 ] || sync_fail "the computer didn't refuse the wrong code, or Cancel didn't close it" "$T/log-pc"
echo "ok: Sync everywhere both ways (a like, a playlist made, renamed and deleted, a song taken out), its codes, and the swap"
