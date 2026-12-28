# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Audius and live radio (src/audius.rs, src/stations.rs) ----------
# Read in by smoke.sh (its go, $T and $NET, the stand-in for the internet started), against the stand-in's Audius and
# radio-browser.info (tests/standin_ahead.py, tests/standin_catalogs.py): Search finds an Audius song (a gated one
# left out) and plays it, "from Audius"; Search's Radio strip and the Radio page find stations (a name once), one plays
# live through the app's own door — its clock moves, no length — and is asked for only as it plays; kept in Your stations.
LOOKS=$(printf ',look%.0s' $(seq 8))
LOOKS3=$(printf ',look%.0s' $(seq 3))
rm -f "$T/net.log"
# Search: Audius's one open song and the two stations named for the words; the song played (the file asked for once)
go "search,type:moonlight$LOOKS,searchau:0$LOOKS" 10 'search catalogs "moonlight" | audius 1 | radio 2' 'status ◆ full song | from Audius' 'stream Moonlight Drive |  | itag 0 | audio/mpeg | 100 s'
grep -qE 'Moonlight Drive \| playing true \| t (0\.[1-9]|[1-9])[0-9.]* / 100\.' "$T/log" || { echo "FAILED, run $n: Audius's song didn't play"; grep -E "^do" "$T/log"; exit 1; }
[ "$(grep -c '^GET api.audius.co/v1/tracks/AuCat01/stream' "$T/net.log")" = 1 ] && ! grep -q 'googlevideo\|/player' "$T/net.log" || { echo "FAILED, run $n: Audius's file wasn't asked for once, or YouTube was asked about it"; grep -E "audius|player" "$T/net.log"; exit 1; }
grep -q '^GET de1.api.radio-browser.info/json/stations/search .*"name": "moonlight"' "$T/net.log" && grep -q '^GET all.api.radio-browser.info/json/servers' "$T/net.log" || { echo "FAILED, run $n: the radio directory wasn't asked as it asks"; grep radio-browser "$T/net.log"; exit 1; }
grep -q '/json/url/' "$T/net.log" && { echo "FAILED, run $n: a station's address was asked for before it played"; exit 1; }
# … and at such a song's end Autoplay goes on: it's not on YouTube, so it has no radio of its own, but its artist has songs there
go "set:Smooth mix=Off,search,type:crystal orchard$LOOKS,searchau:3$LOOKS,seek:0.97$LOOKS$LOOKS$LOOKS" 19 'ended Crystal Fen - Crystal Orchard'
grep '^do look' "$T/log" | tail -1 | grep -v ' Crystal Orchard ' | grep -q '| playing true |' || { echo "FAILED, run $n: the music ended with Audius's song"; grep -E "^(do look|ended|play|stream|radio|   radio|   status)" "$T/log" | tail -n 30; exit 1; }
# … nor any artist there: on from the radio of the song heard before it
go "set:Smooth mix=Off,search,type:crystal,look,look,look,result:0,look,look,look,look,search,type:moonlight$LOOKS,searchau:0$LOOKS,seek:0.97$LOOKS$LOOKS$LOOKS" 23 'ended Moonlight Drive'
grep '^do look' "$T/log" | tail -1 | grep -v ' Moonlight Drive ' | grep -q '| playing true |' || { echo "FAILED, run $n: the music ended with a song and an artist YouTube doesn't have"; grep -E "^(do look|ended|play|stream|radio|   radio|   status)" "$T/log" | tail -n 30; exit 1; }
# Search's Radio strip: a station's page opens (live, one stream), nothing asked for its address yet
go "search,type:moonlight$LOOKS,searchradio:0,look,look" 8 'station "Moonlight Lofi" | streams 1 | go Listen live (1) | kept false' 'page Some(Radio)'
# the Radio page: the most listened first (the same name once), a tag, then the first station played — live
go "stations,look,look" 3 'shows Radio | find "" | found - | mine 0 | new - | top 4'
go "stations,showfind:tag:jazz,look,look,look,showfound:0,look,look" 5 'shows Radio | find "tag:jazz"' 'station "Blue Hour Jazz" | streams 1 | go Listen live (1) | kept false'
go "stations,look,look,look,showtop:0,look,look,showkeep,look,showep:0$LOOKS$LOOKS,look" 12 'station "Stand-in Pop" | streams 1 | go Listen live (1) | kept true' \
    'status ◆ live radio | from radio-browser.info | from Some(Radio)' 'page None'
at=$(grep -F '   episode "Stand-in Pop"' "$T/log" | tail -1 | sed -E 's/.* \| at ([0-9]+)\.[0-9] .*/\1/')
[ "$at" -ge 2 ] 2>/dev/null || { echo "FAILED, run $n: the station played to ${at:-nothing} s, not 2"; grep -E "^(do |   (episode|status|station))" "$T/log" | tail -6; exit 1; }
grep -q '^GET radio.standin.example/live/st-0005.mp3' "$T/net.log" && [ "$(grep -c '/json/url/st-0005' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: the station's address wasn't asked for once as it played"; grep -E "json/url|live/" "$T/net.log"; exit 1; }
grep -F '   episode "Stand-in Pop"' "$T/log" | tail -1 | grep -q 'kept -' || { echo "FAILED, run $n: a live station's place was kept"; exit 1; }
! grep -E "(youtube.com|audius.co).*Stand-in Pop" "$T/net.log" || { echo "FAILED, run $n: a station was looked for as a song"; exit 1; }
# (the directory saying no, all of it: the list of its servers is asked for once, not again for each thing looked for)
echo 1 > "$T/dir-no"
lists=$(grep -c '^GET all.api.radio-browser.info/' "$T/net.log")
go "stations,look,look,showfind:tag:jazz,look,look,look,showfind:moonlight,look,look,look,showfind:tag:pop,look,look,look" 7
rm -f "$T/dir-no"
[ $(($(grep -c '^GET all.api.radio-browser.info/' "$T/net.log") - lists)) = 1 ] || { echo "FAILED, run $n: the radio directory's list of servers, which said no, was asked for $(($(grep -c '^GET all.api.radio-browser.info/' "$T/net.log") - lists)) times"; exit 1; }
# A station whose line breaks off (radio-cut beside the port file: each of its streams ends after 2 s): waited for, said so,
# and it plays on by itself (28 Dec: it went silent, and Play did nothing)
echo 2 > "$T/radio-cut"
listens=$(grep -c '/json/url/st-0005' "$T/net.log")
(for i in $(seq 1 150); do grep -q 'no answer yet: trying again in' "$T/log" 2>/dev/null && break; sleep 0.2; done; rm -f "$T/radio-cut") &
go "stations,look,look,look,showtop:0,look,look,showep:0$LOOKS$LOOKS$LOOKS$LOOKS$LOOKS,look" 19 'failed Stand-in Pop | network: the station broke off' 'status ◌ no answer yet: trying again in 3 s'
rm -f "$T/radio-cut"
grep '^do look' "$T/log" | tail -1 | grep -q 'Stand-in Pop | playing true' || { echo "FAILED, run $n: the station didn't come back"; grep -E "^(do |failed|   (episode|status))" "$T/log" | tail -n 30; exit 1; }
# (one listen, however often its line broke off: its directory isn't asked for its address again)
[ "$(grep -c '/json/url/st-0005' "$T/net.log")" = $((listens + 1)) ] || { echo "FAILED, run $n: the station's directory was asked $(($(grep -c '/json/url/st-0005' "$T/net.log") - listens)) times for one listen"; exit 1; }
# (started again) kept: Your stations has it
go "stations,look,look" 3 'shows Radio | find "" | found - | mine 1 | new - | top 4'
