# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the small missing pieces of the library and online lines (read in by smoke.sh: go, $T, $NET, $EXE and the
# stand-in are its). Each run in a profile of its own (lgo), so the others' listening and history don't touch these.

# lgo <profile> <presses> <seconds> <what the log must say>…: as go, in a profile folder of its own ($T/<profile>)
lgo() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; tail -n 40 "$T/log"; exit 1; }
    done
    echo "ok $n: $acts"
}

# Your stats: talk isn't counted — a podcast's episode playing, and 30 s of it counted at once: nothing, no play
lgo la-st "pause,podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showep:0,look,look,look,look,statslisten:30,stats,look" 8 \
    'episode Episode 12: Endings' 'stats month 0 min | plays 0 | days 0'
# the clock's bars say their hour and minutes under the pointer (the page's title): the page wheeled to its foot, the
# first bar (two pixels at least, whatever the hour) and then the one of this hour
lgo la-st "pause,statslisten:60,stats,hover:640:500,wheel:-3000,hover:85:743,look" 4 'stats month 1 min | plays 1' 'stats clock 00:00 | '

# The queue: a row moved by dragging its grip (the tests' own pointer) — the list's next song, नया गीत, dragged down
# three rows: Next plays the one that was after it
lgo la-qq "newlist:Mine,addall:0,list:0,row:0,look,pause,queue,look,look,drag:1162:252:1162:414,look,look,next,look" 7 'do next -> புதிய பாடல் | playing true' 'panel Some(Queue)'

# Clear history (Search with nothing typed): at its second press, all of it as the page's — the searches, what was
# played and the lists it was played from
lgo la-h "newlist:Mine,addall:0,list:0,row:2,look,search,type:crystal,look,look,look,result:0,look,search,look,clearhistory,look,clearhistory,look" 8 \
    'terms ["crystal"]'
awk '/^do clearhistory/{f=1;next} f&&/^do /{exit} f&&/^   page/{print;exit}' "$T/log" | grep -qE 'recent [1-9]' || { echo "FAILED, run $n: the first press of Clear history cleared"; grep -E '^(do|   page|   find)' "$T/log"; exit 1; }
grep '^   page' "$T/log" | tail -1 | grep -qF 'recent 0 |' && grep '^   find' "$T/log" | tail -1 | grep -qF 'terms []' || { echo "FAILED, run $n: Clear history left $(grep -E '^   (page|find)' "$T/log" | tail -2)"; exit 1; }
grep -qF '"netherflow.history":{"lists":[],"terms":[],"tracks":[]}' "$T/la-h/store.json" || { echo "FAILED, run $n: the history kept isn't empty: $(grep -o '"netherflow.history":[^}]*}' "$T/la-h/store.json")"; exit 1; }
# The empty Search's Liked songs (the page's showHistory: first, a strip of their covers): the second one pressed plays
# them from it — the list from that song round to the one above it —; See all opens Liked songs
mkdir -p "$T/la-l"
printf '%s' '{"netherflow.library":{"liked":[{"trackId":1001,"trackName":"Crystal Clear","artistName":"The Testers","collectionName":"Glass","artworkUrl100":"https://is1-ssl.mzstatic.com/image/thumb/Music/a1/100x100bb.jpg","trackTimeMillis":215000},{"trackId":1003,"trackName":"Glass Harbour","artistName":"The Testers","collectionName":"Glass","artworkUrl100":"https://is1-ssl.mzstatic.com/image/thumb/Music/a3/100x100bb.jpg","trackTimeMillis":200000},{"trackId":1002,"trackName":"Crystal Garden","artistName":"Somebody Else Entirely With A Long Name","collectionName":"Garden","artworkUrl100":"https://is1-ssl.mzstatic.com/image/thumb/Music/a2/100x100bb.jpg","trackTimeMillis":170000}],"playlists":[],"albums":[]}}' > "$T/la-l/store.json"
lgo la-l "pause,search,look,look,click:259:415,look,look" 4 'do look -> Glass Harbour | playing true' '| qi 0 of 3 |' 'page None'
lgo la-l "pause,search,look,look,click:1187:332,look" 3 'page Some(Liked)'

# A list shared from NetherFlow pasted in Search, its pill pressed (Import this playlist): Search closes, the list is read
# and made a playlist, opened
lgo la-s1 "newlist:Mine,addall:0,list:0,share,look,look,look,look" 4 'share https://volodya-rua.github.io/NetherFlow/p/#s.'
link=$(grep -o 'share https://volodya-rua.github.io/NetherFlow/p/#s\.[A-Za-z0-9]*\.[A-Za-z0-9_-]*' "$T/log" | tail -1 | cut -c7-)
lgo la-s2 "search,type:$link,look,look,look,click:100:334,look,look,look,look,look,look" 5.7 'stat A playlist link |' 'said Imported Mine: 8 songs, ready to play' 'lists ["Mine (8)"]' 'page Some(Playlist('
# Save QR on the share sheet (the page's qrSave): its card, 1080 x 1350 — in a test, in the run's own folder (Pictures,
# in use); pressed again, a second one numbered beside the first, as a download is
rm -f "$T"/la-q/netherflow-playlist*.png
lgo la-q "newlist:Mine,addall:0,list:0,share,look,look,look,look,sheet:save,look,look,sheet:save,look,look" 6.5 'said Saved to ' 'netherflow-playlist (1).png'
python -I - "$T/la-q/netherflow-playlist.png" <<'EOF' || { echo "FAILED, run $n: the card isn't a picture 1080 x 1350"; exit 1; }
import struct, sys
b = open(sys.argv[1], 'rb').read(24)
sys.exit(0 if b[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack('>II', b[16:24]) == (1080, 1350) else 1)
EOF

# Listen together, a guest's own choices (the page's tgIntercept): two copies of the app on the stand-in's relay. Ben,
# in Ana's session, picks a song — it's added for everyone (it plays next at Ana's), his own goes on being the
# session's —, then presses Next: Ana's skips to it, and Ben follows. Ana jumps near its end: there, Ben's song ending
# does nothing of its own (nothing else sent: what's next is Ana's to say), and he follows her next one. Ben joins 4.4 s
# after Ana starts it (each by its own clock), just before his search: a guest says hi once, as the page's does, the
# relay keeps nothing for later, and two copies started at once on a busy computer reach their first frame up to some
# seconds apart (Ben's hi sent before Ana was there: never answered — "No session with that code")
la_looks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }
la_tg() { timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$1" --log "$T/log-$1" $NET --do "$2" --quit "$3"; }
n=$((n + 1))
la_tg la-ta "tg:name=Ana,search,type:crystal,look,look,look,result:0,look,tg:start=KLMNPQRST,$(la_looks 28),seek:0.98,$(la_looks 14)" 20 &
A=$!
la_tg la-tb "tg:name=Ben,$(la_looks 18),tg:join=KLM-NPQ-RST,search,type:crystal,look,look,look,result:1,$(la_looks 5),next,$(la_looks 20)" 19.5 || { echo "FAILED, run $n: Ben's app stopped answering or fell over"; exit 1; }
wait $A || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
for want in 'said Added to the session: Crystal Garden' 'do result:1 -> Crystal Clear | playing true' 'do look -> Crystal Garden | playing true'; do
    grep -qF -- "$want" "$T/log-la-tb" || { echo "FAILED, run $n: no \"$want\" in Ben's run"; grep -E "^(do|   room)|said [^-]" "$T/log-la-tb"; exit 1; }
done
for want in 'said Ben added Crystal Garden' 'said Ben skipped' 'do look -> Crystal Garden | playing true'; do
    grep -qF -- "$want" "$T/log-la-ta" || { echo "FAILED, run $n: no \"$want\" in Ana's run"; grep -E "^(do|   room)|said [^-]" "$T/log-la-ta"; exit 1; }
done
[ "$(grep -o 'said Added to the session: .*' "$T/log-la-tb" | sort -u | wc -l)" = 1 ] && [ "$(grep -o 'said Ben added .*' "$T/log-la-ta" | sort -u | wc -l)" = 1 ] || { echo "FAILED, run $n: Ben sent more than his one pick: $(grep -o 'said Added to the session: .*' "$T/log-la-tb" | sort -u)"; exit 1; }
echo "ok $n: Listen together, a guest's pick and Next"

# Audius: the equalizer's quality line says what plays, as the page words it (from there the second time it's played)
lgo la-au "search,type:crystal orchard,look,look,look,result:0,look,look,look,result:0,look,look,look,look,look,look,look,look,eq,look" 8.5 \
    'status ◆ full song | Audius 320 kbps' "now from Audius, MP3 at 320 kbps | tag Audius | MP3 320 | here false | lossless false"
# Audius, saved songs: one saved from the artist's own upload there — its MP3 straight from Audius (the stand-in's
# tune.mp3, byte for byte) —, read back at the next start and played from this device
lgo la-as "search,type:crystal orchard,look,look,look,save:0,look,look,look,look,look,look" 6 'said Saved for offline: Crystal Orchard' 'saved 1 | Crystal Orchard whole'
cmp -s "$T/la-as/saved/1106.mp3" tests/tune.mp3 || { echo "FAILED, run $n: the song saved isn't Audius's own file"; ls -la "$T/la-as/saved"; exit 1; }
lgo la-as "saved,look,row:0,look,look,look,look" 4 'page Some(Saved)' 'status ◆ saved on this device | from Some(Saved)'

# FlowStream: the uploads found for a song kept on this device (the page's netherflow.vids) — a song from Recently played
# looked for once, and played again in a later run not searched for again; Clear history clears them too
lgo la-v "search,type:crystal,look,look,look,result:0,look,look,look,look,look,look" 6 'status ◆ full song'
lgo la-v "recent:0,look,look,look,look,look,look" 6 'status ◆ full song'
grep -qF '"netherflow.vids":[["1001",[{"channel":"The Testers - Topic","dur":215.0,"id":"vid00001001","title":"Crystal Clear"}]]]' "$T/la-v/store.json" || { echo "FAILED, run $n: the uploads found weren't kept: $(grep -o '"netherflow.vids":.\{0,200\}' "$T/la-v/store.json")"; exit 1; }
rm -f "$T/net.log"
lgo la-v "recent:0,look,look,look,look,look,look,search,look,clearhistory,look,clearhistory,look" 6.5 'status ◆ full song'
! grep -q 'youtubei/v1/search' "$T/net.log" || { echo "FAILED, run $n: a song played again was searched for again"; cat "$T/net.log"; exit 1; }
grep -qF '"netherflow.vids":[]' "$T/la-v/store.json" || { echo "FAILED, run $n: Clear history left the uploads kept: $(grep -o '"netherflow.vids":.\{0,200\}' "$T/la-v/store.json")"; exit 1; }

# A YouTube song's link in Search plays at once (the page's runSearch and playLink): a music video's — its album recording
# plays instead, found on YouTube Music (standin_left_a.py) —, then an album recording's own; each shown as its cover,
# with no lyrics, as the page shows a song shared from YouTube
lgo la-y "search,type:https://www.youtube.com/watch?v=omv00001001,look,look,look,look,look,look,look,look,look,look,search,type:https://youtu.be/vid00001003,look,look,look,look,look,look,look,look,look,look" 10.4 \
    'bridge said Opening the song' 'stream Crystal Clear | vid00001001 | itag 251' 'lyrics Crystal Clear | its cover | lines 0' 'stream Glass Harbour | vid00001003 | itag 251' 'lyrics Glass Harbour | its cover | lines 0'

# Covers that don't come (standin_left_a.py's image servers): one whose server says "too many" — asked once, its server
# then left alone (10 minutes: none of its other addresses asked in the run); one whose size isn't there — its other
# addresses asked 1.5 s and then 3 s later, then the full-size one at once; one with no answer — all of those too, then
# asked again when the internet's back (a search's covers come). (The library's covers are got ahead too, 2.5 s in —
# warm.rs —: its own ask at a cover's two addresses, once, at any place among these.)
mkdir -p "$T/la-c"
printf '%s' '{"netherflow.library":{"liked":[{"trackId":"la1","trackName":"Busy Server","artistName":"Somebody","artworkUrl100":"https://yt3.ggpht.com/busy=w544-h544-l90-rj"},{"trackId":"la2","trackName":"No Such Size","artistName":"Somebody","artworkUrl100":"https://yt4.ggpht.com/size=w544-h544-l90-rj"},{"trackId":"la3","trackName":"Back Online","artistName":"Somebody","artworkUrl100":"https://yt5.ggpht.com/back=w544-h544-l90-rj"}],"playlists":[],"albums":[]}}' > "$T/la-c/store.json"
rm -f "$T/net.log"
lgo la-c "liked,look,look,look,look,look,look,look,look,look,look,look,look,look,look,search,type:crystal,look,look,look,look,look,look" 10 'page Some(Liked)'
covers() { grep -o "^GET $1[^ ]*" "$T/net.log" | cut -d/ -f2- | tr '\n' ' '; }
[ "$(covers yt3.ggpht.com)" = "busy=w300-h300-l90-rj " ] || { echo "FAILED, run $n: a server that said too many was asked again: $(covers yt3.ggpht.com)"; exit 1; }
asked() { covers "$1" | tr ' ' '\n' | grep . | sort | uniq -c | tr -s ' \n' ' '; }
[ "$(asked yt4.ggpht.com)" = " 1 size=w120-h120 1 size=w226-h226 2 size=w300-h300-l90-rj 2 size=w544-h544-l90-rj " ] || { echo "FAILED, run $n: a cover's other addresses weren't asked: $(covers yt4.ggpht.com)"; exit 1; }
[ "$(asked yt5.ggpht.com)" = " 1 back=w120-h120 1 back=w226-h226 3 back=w300-h300-l90-rj 1 back=w544-h544-l90-rj " ] && [ "$(covers yt5.ggpht.com | cut -d' ' -f6)" = "back=w300-h300-l90-rj" ] || { echo "FAILED, run $n: a cover that had no answer wasn't asked again when the internet was back: $(covers yt5.ggpht.com)"; exit 1; }

# YouTube Music's answer late — past the 3 s Apple's results wait for it (the user's word, 15 Dec: "even if i search for
# a thing which is there it doesn't show"): the results sent without it first, then again with its songs once it comes
echo 4.5 > "$T/ytm-slow"
lgo la-slow "search,type:crystal caves,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look" 13 'found "crystal caves" | quick false' 'top song Crystal Caves | uploads 0 | stat 24 songs | full songs'
rm -f "$T/ytm-slow"
first=$(grep -m1 -F 'found "crystal caves" | quick false' "$T/log")
case "$first" in *"top song Crystal Caves"*) echo "FAILED: the first results should have come without YouTube Music's late answer ($first)"; exit 1 ;; esac
# (and never Apple's songs alone again in between: the whole stays on the screen till the whole comes again)
awk '/found "crystal caves" \| quick false/ { f = 1; next } f && /found "crystal caves" \| quick true/ { bad = 1 } END { exit bad }' "$T/log" || { echo "FAILED: the results went back to Apple's songs alone before YouTube Music's came"; exit 1; }
# (nor YouTube's own search page asked for again by the second pass: kept, as YouTube Music's answers are)
[ "$(grep -c 'youtube.com/results .*"search_query": "crystal caves"' "$T/net.log")" -le 1 ] || { echo "FAILED: YouTube's search page was asked for twice for one search"; exit 1; }
# an artist typed (Lumen Vale): the song only YouTube Music has listed with theirs, not left out
echo 1 > "$T/ytm-more"
lgo la-more "search,type:lumen vale,look,look,look,look,look,look,look,look,look,look" 7 'found "lumen vale" | quick false | songs 4 | artists 1' 'Northern Wire / Lumen Vale'
# (and YouTube Music late too: their whole list stays on the screen as its songs come — never their few songs again)
echo 4.5 > "$T/ytm-slow"
lgo la-more-slow "search,type:lumen vale,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look" 13 'found "lumen vale" | quick false | songs 3 | artists 1' 'found "lumen vale" | quick false | songs 4 | artists 1'
rm -f "$T/ytm-slow" "$T/ytm-more"
awk '/found "lumen vale" \| quick false/ { f = 1; next } f && /found "lumen vale" \| quick true/ { bad = 1 } END { exit bad }' "$T/log" || { echo "FAILED: an artist's few songs were sent again over their whole list"; exit 1; }
