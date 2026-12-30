# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The checklist's claims that no run proved till now (the claims part), read in by smoke.sh: they use its go, $T, $NET
# and the stand-in it started (tests/standin_claims.py: its answers for these). Each group in a profile of its own:
# what they keep isn't seen by the runs after them.
CLAIMS_T=$T
NET_CL=$NET
CL=$(cygpath -m "$PWD/tests" 2>/dev/null || echo "$PWD/tests")
cl_looks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }
# (the presses' lines, as name|title|playing|t|qi|of)
cl_steps() { sed -nE 's/^do ([^ ]+) -> (.*) \| playing (true|false) \| t ([0-9.]+) \/ [0-9.]+ \| qi ([0-9]+) of ([0-9]+) .*/\1|\2|\3|\4|\5|\6/p' "$T/log"; }
cl_in() { T=$CLAIMS_T/claims-$1; mkdir -p "$T"; }

# ---------- Song files: FLAC, FLAC in Ogg, M4A ----------
# (tests/tune.flac, tune-flac.oga and tune-file.m4a: 6 s of a 440 Hz tone each — nobody's song —, made by ffmpeg:
#   S=sine=f=440:d=6:r=22050
#   ffmpeg -f lavfi -i $S -c:a flac -compression_level 12 tune.flac
#   ffmpeg -f lavfi -i $S -c:a flac -compression_level 12 -f ogg tune-flac.oga
#   ffmpeg -f lavfi -i $S -c:a aac -b:a 32k tune-file.m4a)
# opened from the command line, one list: each plays, its clock moving — the Ogg one read by Symphonia, Windows having
# no Ogg reader
cl_in files
NET="$NET_CL $CL/tune.flac $CL/tune-flac.oga $CL/tune-file.m4a"
go "$(cl_looks 5),next,$(cl_looks 5),next,$(cl_looks 5)" 8.5 '| qi 0 of 3 |' '| qi 1 of 3 |' '| qi 2 of 3 |'
for f in tune tune-flac tune-file; do
    cl_steps | grep -qE "^look\|$f\|true\|[1-5]\." || { echo "FAILED, run $n: the file $f didn't play"; grep '^do' "$T/log"; exit 1; }
done
NET=$NET_CL

# ---------- Shuffle, Repeat, Previous ----------
# Shuffle (the demo's eight songs): every song once — seven Nexts after the first, none twice; Previous back through
# what was heard, not the list's order
cl_in shuffle
go "set:Autoplay=Off,shuffle,next,next,next,next,next,next,next,prev,prev,prev" 6 'said Shuffle on: the list in a random order'
heard=$(cl_steps | grep -E '^(shuffle|next)\|' | cut -d'|' -f2)
back=$(cl_steps | grep -E '^prev\|' | cut -d'|' -f2)
[ "$(echo "$heard" | wc -l)" = 8 ] && [ "$(echo "$heard" | sort -u | wc -l)" = 8 ] || { echo "FAILED, run $n: a go round wasn't every song once"; echo "$heard"; exit 1; }
[ "$back" = "$(echo "$heard" | sed -n '5,7p' | tac)" ] || { echo "FAILED, run $n: Previous didn't go back through what was heard"; echo "$heard"; echo "-- back: $back"; exit 1; }
# Repeat: off — the list's last song ends, and the music stops; all — after the last song, the first; one — the song
# again from its start
cl_in repeat
go "set:Autoplay=Off,playrest:7,look,seek:0.97,$(cl_looks 6),repeat,playrest:7,look,seek:0.97,$(cl_looks 6),repeat,look,seek:0.97,$(cl_looks 6),repeat" 13.5 \
    'said Repeat: all' 'said Repeat: one' 'said Repeat: off'
cl_steps | awk -F'|' '$1 == "repeat" { k++ } $1 == "look" { last[k + 0] = $0; if (k == 2 && $4 > 20) end = 1; if (k == 2 && end && $2 == "Crystal clear" && $3 == "true" && $4 < 3 && $5 == 0) one = 1 }
    END { split(last[0], a, "|"); split(last[1], b, "|"); exit !(a[2] ~ /^A very long name/ && a[3] == "false" && b[2] == "Crystal clear" && b[3] == "true" && b[5] == 0 && one) }' \
    || { echo "FAILED, run $n: Repeat's off, all and one didn't do as said"; grep '^do' "$T/log"; exit 1; }
# (a profile of its own) Shuffle on, Repeat all; started again: both as they were — Repeat's next press is one, Shuffle's
# turns it off
cl_in kept
go "shuffle,repeat,look" 3 'said Shuffle on: the list in a random order' 'said Repeat: all'
go "look,repeat,look,shuffle,look" 3.5 'said Repeat: one' 'said Shuffle off'

# ---------- The queue: clear, remove, play from here ----------
# (the panel's own buttons, by where they're drawn) two songs added by hand, the panel opened, Next in queue's Clear; a list song's ✕;
# the row now in its place pressed — it plays, and the list carries on from it
cl_in queue
go "set:Autoplay=Off,upnext:3,upnext:4,queue,look,click:1189:224,look,click:1199:315,look,click:900:315,look" 7 \
    '| qi 0 of 8 | up 2 | panel Some(Queue)' '| qi 0 of 8 | up 0 | panel Some(Queue)' '| qi 0 of 7 | up 0 | panel Some(Queue)'
cl_steps | grep -qE '^look\|కొత్త పాట\|true\|[0-9.]+\|2\|7$' || { echo "FAILED, run $n: the row pressed didn't play from there"; grep '^do' "$T/log"; exit 1; }

# ---------- A song's options (⋯): Add to queue, Play next, Add to playlist › New playlist… ----------
# on a playlist's rows: the third song added to the queue, then the second to play next — before it; the fourth into a
# new playlist named there; then Next twice: the one to play next first
cl_in options
go "newlist:Road songs,addall:0,list:0,look,click:1190:625,look,click:1050:419,look,click:1190:548,look,click:1050:303,look,click:1190:701,look,click:1050:534,look,click:1050:651,look,type:Night list,key:Enter,look,next,look,next,look,list:1,look" 13 \
    'said புதிய பாடல் added to the queue' 'said नया गीत plays next' '| up 2 |' 'lists ["Road songs (8)", "Night list (1)"]' 'said Added to Night list' \
    'do next -> नया गीत | playing true' 'do next -> புதிய பாடல் | playing true' 'shown 1 | first కొత్త పాట'

# ---------- The keys on the player: Space, ← →, R, Q, ] [ ----------
cl_in keys
go "look,look,look,key:Space,look,key:Space,look,key:ArrowRight,look,key:ArrowLeft,look,key:R,look,key:Q,look,key:CloseBracket,look,key:OpenBracket,look" 9.5 \
    'said Repeat: all' 'panel Some(Queue)' 'sync +0.10 | kept -' 'sync +0.00 | kept -'
cl_steps | awk -F'|' '$1 == "look" { n++; p[n] = $3; t[n] = $4 }
    END { exit !(p[4] == "false" && p[5] == "true" && t[6] - t[5] >= 9 && t[6] - t[5] <= 13 && t[7] - t[6] <= -6 && t[7] - t[6] >= -10.5) }' \
    || { echo "FAILED, run $n: Space, → or ← didn't do as said"; grep '^do' "$T/log"; exit 1; }

# ---------- Lyrics sooner / later: kept for each upload, as the page's netherflow.off.<upload> ----------
# the bar's + and then ] on a found song: the nudge kept for its upload; the next song starts from its own (none: 0)
cl_in sync
go "search,type:crystal,look,look,look,result:0,look,look,look,look,key:Escape,click:1035:743,key:CloseBracket,look,search,type:glass harbour,look,look,look,result:0,look,look,look,look,key:Escape,look" 9 \
    'sync +0.10 | kept netherflow.off.vid00001001' 'sync +0.20 | kept netherflow.off.vid00001001' 'sync +0.00 | for netherflow.off.vid00001003'
grep -qF '"netherflow.off.vid00001001":"0.2"' "$T/p/store.json" || { echo "FAILED, run $n: the nudge isn't kept for the upload"; grep -o '"netherflow.off[^,]*' "$T/p/store.json"; exit 1; }
# (started again) the song's own nudge back when it plays; the bar's − and then [: none — and nothing kept for it
go "search,type:crystal,look,look,look,result:0,look,look,look,look,key:Escape,click:923:743,key:OpenBracket,look" 6 \
    'sync +0.20 | for netherflow.off.vid00001001' 'sync +0.00 | kept netherflow.off.vid00001001'
grep -qF '"netherflow.off.vid00001001"' "$T/p/store.json" && { echo "FAILED, run $n: a nudge back at 0 is still kept"; exit 1; }

# ---------- Audius: its song's lyrics, and its nudge ----------
# the artist's own upload played from Audius (from there the second time it's played): YouTube Music's own lyrics of the label's upload of it (the stand-in's,
# for Crystal Orchard: tests/standin_claims.py); ] kept as the page keeps it for Audius, "au" and its id
cl_in audius
rm -f "$CLAIMS_T/net.log"
go "search,type:crystal orchard,look,look,look,result:0,look,look,look,result:0,$(cl_looks 10),key:Escape,key:CloseBracket,look,look" 10.5 \
    'status ◆ full song | Audius 320 kbps' 'lyrics Crystal Orchard | synced lyrics | lines 4 | words ' \
    'lyrics status ◆ full song | Audius 320 kbps | synced lyrics by LyricFind' 'sync +0.10 | kept netherflow.off.auAuOwn01'
# (its words: false until this PC has timed them, true after — word timing, 1fc2b86 — either is right; its source still checked)
grep -qE 'lyrics Crystal Orchard \| synced lyrics \| lines 4 \| words (true|false) \| from YouTube Music' "$T/log" \
    || { echo "FAILED, run $n: Crystal Orchard's lyrics weren't YouTube Music's"; exit 1; }
grep -q '^POST music.youtube.com/youtubei/v1/next .* vid00001106$' "$CLAIMS_T/net.log" && grep -q '^GET api.audius.co/v1/tracks/AuOwn01/stream' "$CLAIMS_T/net.log" \
    || { echo "FAILED, run $n: the label's upload's lyrics weren't asked for, or Audius didn't play"; cat "$CLAIMS_T/net.log"; exit 1; }
# saved for offline from Audius (its own MP3), then played from this device with no internet: the nudge it had when it
# streamed, as the page's — its record's offKey, "au" and Audius's id
go "search,type:crystal orchard,look,look,look,save:0,$(cl_looks 8)" 6 'said Saved for offline: Crystal Orchard' 'saved 1 | Crystal Orchard whole'
NET=""
go "saved,look,row:0,look,look,look" 4 'status ◆ saved on this device' 'sync +0.10 | for netherflow.off.auAuOwn01'
NET=$NET_CL

# ---------- Three songs in a row that can't be had: passed over, and the fourth plays ----------
# four found songs in a playlist, every upload of the first three gone (yt-gone): the first two said and skipped at once,
# the third tried once more after 10 s, then skipped too — a list never ends at three of them (28 Dec: it did). (Instant
# start off: their first quarter of a minute, kept as each was pressed, would play first)
cl_in skip
go "set:Instant start=Off,search,type:crystal,look,look,look,newlist:Found,result:0,addto:0,result:1,addto:0,result:2,addto:0,result:3,addto:0,look" 7 'lists ["Found (4)"]'
echo vid00001001 mvofficial1 ytv0000003 vid00001100 vid00001101 > "$CLAIMS_T/yt-gone"
go "list:0,playall,$(cl_looks 55)" 24 "status ◌ it wouldn't load: trying again in 10 s"
rm -f "$CLAIMS_T/yt-gone"
order=$(sed -n '/^do list:0/,$p' "$T/log" | grep -E '^(play|failed) ' | cut -d'|' -f1 | tr '\n' ',')
two() { echo "play Crystal $1 ,failed Crystal $1 ,"; }
[ "$order" = "$(two Clear)$(two Garden)$(two Tide)$(two Tide)play Crystal Morning ," ] && grep -q "said Couldn't load Crystal Garden: on to the next" "$T/log" \
    && cl_steps | tail -1 | grep -qE '^look\|Crystal Morning\|true\|(0\.[1-9]|[1-9])' \
    || { echo "FAILED, run $n: not two skipped, the third tried once more, and the fourth played: $order"; grep -E '^(do|play|failed|   status)' "$T/log"; exit 1; }

# ---------- Autoplay with no internet: saved songs; a like moves its artist up ----------
# three saved (none of them played), and another song of one of their artists liked; then offline, the first of them
# (by name) played alone — the saved list's two others taken out of the queue —: at its end, Autoplay's next is the
# liked artist's song, of the two left
cl_in autoplay
go "search,type:clear skies,look,look,look,save:0,search,type:night drive,look,look,look,save:0,search,type:glass harbour,look,look,look,save:0,search,type:neon rain,look,look,look,result:0,look,look,look,like,$(cl_looks 14)" 14 \
    'saved 3 |' 'liked 1'
# (the like kept: its artist's standing, the page's netherflow.autoplay.mem)
python -c "import json, sys; sys.exit(json.load(open(sys.argv[1], encoding='utf-8'))['netherflow.autoplay.mem']['taste'] != {'neon': 3.0})" "$T/p/store.json" \
    || { echo "FAILED, run $n: the like didn't move its artist up"; exit 1; }
NET=""
# (Night Drive after it: the list was that one song; the radio's line then already says what it found after Night Drive)
go "saved,look,sort:Title,look,row:0,look,droprest:2,droprest:1,look,seek:0.97,$(cl_looks 14)" 11 'shown 3 | first Clear Skies Over the Harbour' '| qi 0 of 1 |' \
    'do look -> Night Drive | playing true' '| added 1 | saved on this device | autoplay true'
NET=$NET_CL
# … Autoplay's list kept, and the app opened again with no internet: the next of its songs isn't saved, so on to one that is, and
# then the other (without --demo, whose own songs would take that list's place)
cl_in keptlist
go "search,type:crystal,look,look,look,save:1,save:2,result:0,look,queue,$(cl_looks 14)" 11 'saved 2 |' '| rows 7 |'
rm -f "$T/log"
n=$((n + 1))
timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$T/p" --log "$T/log" --do "queue,look,look,next,look,look,look,next,look,look,look" --quit 6 || { echo "FAILED, run $n: the app stopped answering or fell over"; exit 1; }
[ "$(grep -o "said Offline: .* isn't saved here, so on to Crystal .*" "$T/log" | sort -u | wc -l)" = 1 ] && [ "$(grep '^do look' "$T/log" | tail -n 1 | grep -c '| playing true |')" = 1 ] \
    && [ "$(grep '^play ' "$T/log" | cut -d' ' -f3 | sort | tr '\n' ' ')" = "Garden Tide " ] \
    || { echo "FAILED, run $n: with no internet, Autoplay's kept list didn't go on to the saved songs"; grep -E "^(do|play|failed|said|   status|   queue list)" "$T/log" | cut -c1-220; exit 1; }
last=$(grep '^play ' "$T/log" | tail -n 1 | cut -d'|' -f1); last=${last#play }
! grep '^   queue list ' "$T/log" | tail -n 1 | grep -qF "${last% }" || { echo "FAILED, run $n: ${last% } waits still, though it plays"; exit 1; }
echo "ok $n: with no internet, on to the saved songs"

# ---------- An episode saved: its host tried again; a page in its place refused ----------
# (Night Shift Stories, the stand-in's: its Episode 6's host answers "not found" twice, then sends it; its Episode 5's
# sends a sign-in page)
cl_in episodes
rm -f "$CLAIMS_T/net.log"
go "podcasts,look,showfind:night shift,look,look,showfound:0,look,look,showsave:0,showsave:1,$(cl_looks 30)" 18 \
    'saved 1 | Episode 6: Odd jobs whole' 'Episode 5: Lists failed: its host sent a page, not the audio'
[ "$(grep -c '^GET media.standin.example/night-shift/6.mp3' "$CLAIMS_T/net.log")" = 3 ] && [ "$(grep -c '^GET media.standin.example/night-shift/5.mp3' "$CLAIMS_T/net.log")" = 1 ] \
    || { echo "FAILED, run $n: the episode wasn't tried twice more, or the page was asked for again"; grep night-shift "$CLAIMS_T/net.log"; exit 1; }
cmp -s "$(ls "$T"/p/saved/*.mp3 | head -1)" tests/tune.mp3 || { echo "FAILED, run $n: the episode saved isn't its host's file"; ls -la "$T/p/saved"; exit 1; }

# ---------- NetherFlow's links: a song's own, and a Listen together session's ----------
# a song's own link (the songs in the link itself, "o":1 — made here as the page makes it): the song plays
cl_in links
song=$(python -c "import base64, json, zlib; c = zlib.compressobj(9, zlib.DEFLATED, -15); z = c.compress(json.dumps({'n': 'Glass Harbour', 's': 'US', 't': [1003], 'o': 1}, separators=(',', ':')).encode()) + c.flush(); print('https://volodya-rua.github.io/NetherFlow/p/#' + base64.urlsafe_b64encode(z).decode().rstrip('='))")
go "openlink:$song,$(cl_looks 10)" 5.5 'said Opening the song…' 'opened song Glass Harbour' 'do look -> Glass Harbour | playing true'
# a session's link: joined at once (Ana hosts CLM-STW-XY2; Ben opens its link)
n=$((n + 1))
timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/pa" --log "$T/log-a" $NET --do "tg:name=Ana,tg:start=CLMSTWXY2,$(cl_looks 45)" --quit 20 &
A=$!
for i in $(seq 600); do grep -qF 'room Host | code CLM-STW-XY2' "$T/log-a" 2>/dev/null && break; sleep 0.1; done
timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/pb" --log "$T/log-b" $NET --do "tg:name=Ben,openlink:https://volodya-rua.github.io/NetherFlow/p/#t.CLMSTWXY2,$(cl_looks 20)" --quit 10 \
    || { echo "FAILED, run $n: Ben's app stopped answering or fell over"; exit 1; }
wait $A || { echo "FAILED, run $n: Ana's app stopped answering or fell over"; exit 1; }
grep -qF 'said Joined: listening together' "$T/log-b" && grep -qF 'room Guest | code CLM-STW-XY2 | members 2' "$T/log-b" && grep -qF 'said Ben joined' "$T/log-a" \
    || { echo "FAILED, run $n: the session's link wasn't joined"; grep -E '^(do|   room)' "$T/log-b" | tail -6; exit 1; }
echo "ok $n: a Listen together session's link, joined"

# ---------- A Spotify import's artists followed: nothing more asked of Apple for them ----------
# (Spotify's download of the person's data, made here as Spotify makes it: two artists followed there, one of them
# Apple's)
cl_in apple
python - "$T" <<'EOF'
import json, os, sys, zipfile
lib = {"tracks": [], "albums": [], "artists": [{"name": "The Testers", "uri": "spotify:artist:a"}, {"name": "Nobody Known", "uri": "spotify:artist:b"}],
       "shows": [], "episodes": [], "bannedTracks": [], "other": []}
with zipfile.ZipFile(os.path.join(sys.argv[1], "my_spotify_data.zip"), "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("Spotify Account Data/YourLibrary.json", json.dumps(lib))
    z.writestr("Spotify Account Data/Playlist1.json", json.dumps({"playlists": []}))
EOF
SP=$(cygpath -m "$T" 2>/dev/null || echo "$T")
rm -f "$CLAIMS_T/net.log"
go "importpage,spotmove,spotpick,spotagree,spotfiles:$SP/my_spotify_data.zip,$(cl_looks 6),wait:Your Spotify is here,look" 7 'following 1 of 2 artists' 'follows ["The Testers"]'
[ "$(grep -c '^GET itunes.apple.com/search .*musicArtist' "$CLAIMS_T/net.log")" = 2 ] && ! grep -q '^GET itunes.apple.com/lookup .*"entity": "album"' "$CLAIMS_T/net.log" \
    || { echo "FAILED, run $n: Apple was asked more than each artist's name"; grep itunes "$CLAIMS_T/net.log"; exit 1; }

# ---------- The stage's looks no run had put on: the beat ring's Silk, Aura, Petals, Vortex; the Visualiser's Ether, Spiral, Portal, Nova ----------
# a song playing on the stage: each look put on in turn and drawn a little while, said in Settings as the one drawn
# (pictures of each: shots/claims-ring-*.png, shots/claims-vis-*.png)
cl_in looks
go "set:Background quality=Balanced,settings,set:Show=Cover,set:Beat style=Silk,look,look,set:Beat style=Aura,look,look,set:Beat style=Petals,look,look,set:Beat style=Vortex,look,look,set:Show=Visualiser,set:Visualiser=Ether,look,look,set:Visualiser=Spiral,look,look,set:Visualiser=Portal,look,look,set:Visualiser=Nova,look,look" 12.5 \
    'show Cover | beat Silk |' 'show Cover | beat Aura |' 'show Cover | beat Petals |' 'show Cover | beat Vortex |' \
    'show Visualiser | beat Vortex | vis Ether Ether' 'vis Spiral Spiral' 'vis Portal Portal' 'vis Nova Nova'

# ---------- Before you press play: Decline closes the window ----------
# (as at a first start) a found song pressed waits for it; Decline: the window closes — nothing streamed
cl_in decline
NET="$NET_CL --agreement"
rm -f "$CLAIMS_T/net.log"
go "look,find:crystal,look,look,look,result:0,look,decline,$(cl_looks 8)" 7 'agreement up'
grep -q '^do decline' "$T/log" && ! sed -n '/^do decline/,$p' "$T/log" | grep -q '^do look' || { echo "FAILED, run $n: Decline didn't close the window"; grep '^do' "$T/log"; exit 1; }
! grep -qE '/player|googlevideo' "$CLAIMS_T/net.log" || { echo "FAILED, run $n: a song's sound was asked for before the agreement"; exit 1; }
NET=$NET_CL

T=$CLAIMS_T
