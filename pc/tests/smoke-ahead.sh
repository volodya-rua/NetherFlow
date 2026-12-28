# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Songs found ahead (ahead.rs): read in by smoke.sh — its go, $T, $NET, and the stand-in for the internet. A profile of
# its own (the runs' own one is put back after), so what it changes stays out of the runs after it.
mv "$T/p" "$T/p.all"
# A found song plays, and another is pressed "Play next": the queue changed, so that one's stream is found at once —
# before the first one ends, its first part fetched with it; Next: it starts from that, its stream not asked for again
rm -f "$T/net.log"
go "search,type:crystal,look,look,look,result:0,look,look,aheadnext:1,look,look,look,next,look,look" 7.5 \
    'ahead found Crystal Garden | vid00001100 | itag 251 | best' 'ahead handed Crystal Garden | vid00001100' 'stream Crystal Garden | vid00001100 | itag 251' 'quick starts 1'
sed '/^do next /q' "$T/log" | grep -q '^ahead found Crystal Garden' || { echo "FAILED, run $n: the next song wasn't found before Next"; grep -E "^(do|play|stream|ahead)" "$T/log"; exit 1; }
[ "$(grep -c '/player .* vid00001100' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: the song found ahead was asked for again"; grep "/player" "$T/net.log"; exit 1; }
# Each song's bytes fetched once, whoever reads them: the first song's, its lyrics' timing listening to it as it plays
# (before 21 Dec, a first play fetched the whole song a second time for that)
grep -q "^GET [^ ]*/videoplayback .*vid00001001.*bytes=" "$T/net.log" || { echo "FAILED, run $n: the first song's ranges aren't in the log"; grep videoplayback "$T/net.log"; exit 1; }
dup=$(grep "^GET [^ ]*/videoplayback " "$T/net.log" | sort | uniq -d)
[ -z "$dup" ] || { echo "FAILED, run $n: a song's bytes were fetched more than once:"; echo "$dup"; exit 1; }
# Instant start (started again): a song whose first part is kept here, and whose upload the search came across, plays
# from it at once, its address found meanwhile — only the rest of it asked for
rm -f "$T/net.log"
go "search,type:crystal,look,look,look,result:1,look,look,look,look" 5 'ahead kept start Crystal Garden | vid00001100' 'stream Crystal Garden | vid00001100 | itag 251 | audio/webm | 170 s' 'quick starts 1'
[ "$(grep -c 'videoplayback .*vid00001100' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: the kept start was asked for again"; grep "videoplayback" "$T/net.log"; exit 1; }
# Settings: Kept song starts › Clear deletes them, said so; Instant start › Off keeps none from then on
go "settings,look,set:Kept song starts=Clear,look,look,set:Instant start=Off,look" 3.5 'said Cleared: songs start as usual till you play them again' 'instant true | starts kept 0' 'instant false | starts kept 0'
# The moment a song's sound is in, the list's next song is found;
# Next: it starts from that, and from its first part fetched with it (kept in memory: Instant start is off)
go "set:Autoplay=Off,recent:0,look,look,look,look,look,look,look,look,look,next,look,look" 8.5 'ahead looking Crystal Clear | the song'"'"'s sound is in' 'ahead handed Crystal Clear | vid00001001' \
    'instant false | starts kept 0 | quick starts 1'
sed '/^stream Crystal Garden/q' "$T/log" | grep -q '^ahead looking' && { echo "FAILED, run $n: the next song was looked for before the song's own sound was in"; grep -E "^(do|play|stream|ahead)" "$T/log"; exit 1; }
# (and its lyrics, found meanwhile: there as it starts)
grep -q '^lyrics ahead shown Crystal Clear | ready' "$T/log" || { echo "FAILED, run $n: the next song's lyrics weren't there as it started"; grep -E "^(do|play|lyrics ahead)" "$T/log"; exit 1; }
# A song is never played as the catalogue's 30-second clip of it (the user's word, 28 Dec): waited for, or another upload of it.
whole_only() { # whole_only: no clip asked for, and the log's last look has the song playing on
    ! grep -q 'itunes.apple.com/preview' "$T/net.log" || { echo "FAILED, run $n: a clip of a song was asked for"; grep preview "$T/net.log"; exit 1; }
    grep -E '^do look ' "$T/log" | tail -1 | grep -qE "$1 \| playing true \| t [0-9.]+ / " || { echo "FAILED, run $n: $1 isn't playing at the end"; grep -E "^(do look|play|stream|failed|   status)" "$T/log" | tail -n 12; exit 1; }
}
# YouTube limiting the connection (yt-refuse: its "unusual traffic" page, whatever it's asked): a song pressed meanwhile
# waits, said so, and is tried again 10 s on (the guard lets a check through every 8): then it plays, from its start
echo all > "$T/yt-refuse"
(for i in $(seq 1 150); do grep -q 'slowing this connection down: trying again in 10 s' "$T/log" 2>/dev/null && break; sleep 0.2; done; sleep 1; rm -f "$T/yt-refuse" "$T/net.log") &
go "recent:0,$(printf 'look,%.0s' $(seq 1 38))look" 17 'status ◌ YouTube is slowing this connection down: trying again in 10 s' \
    'said YouTube is slowing you down for now: songs may start late.' 'stream Crystal Clear | vid00001001 | itag 251' 'status ◆ full song'
[ "$(grep -c '/player .* vid00001001' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: the song's stream was asked for more than once"; grep "/player" "$T/net.log"; exit 1; }
whole_only 'Crystal Clear'
# … and one whose first seconds are kept here (Instant start): they play at once, then it waits where they end, and goes on
# from there — not taken for a song that's over, nor for one that won't load
cp -r "$T/p" "$T/p.start"
go "set:Instant start=On,search,type:crystal,look,look,look,result:0,$(printf 'look,%.0s' $(seq 1 8))look" 7 'instant true | starts kept 1'
echo all > "$T/yt-refuse"
rm -f "$T/net.log"
(for i in $(seq 1 150); do grep -q 'slowing this connection down: trying again in 10 s' "$T/log" 2>/dev/null && break; sleep 0.2; done; sleep 1; rm -f "$T/yt-refuse") &
go "recent:0,look,look,seek:0.1,$(printf 'rest:1,look,%.0s' $(seq 1 15))look" 26 'ahead kept start Crystal Clear | vid00001001' 'status ◌ YouTube is slowing this connection down: trying again in 10 s'
rm -f "$T/yt-refuse"
whole_only 'Crystal Clear'
grep -E '^do look ' "$T/log" | tail -1 | grep -qE ' t (1[4-9]|[2-9][0-9])\.' && ! sed '1,/^do recent:/d' "$T/log" | grep '^play ' | grep -qv '^play Crystal Clear' || { echo "FAILED, run $n: a song played from its kept start didn't go on from where that ends"; grep -E "^(do look|play|stream|failed)" "$T/log" | tail -n 12; exit 1; }
rm -rf "$T/p" && mv "$T/p.start" "$T/p"
# No answer at all (yt-dead: every connection to YouTube shut): the song's kept too, none skipped, tried again 3 s on, then 5
echo 1 > "$T/yt-dead"
(for i in $(seq 1 150); do grep -q 'no answer yet: trying again in 5 s' "$T/log" 2>/dev/null && break; sleep 0.2; done; sleep 1; rm -f "$T/yt-dead" "$T/net.log") &
go "search,type:crystal,look,look,look,look,look,look,look,look,look,look,result:0,$(printf 'look,%.0s' $(seq 1 45))look" 24 'status ◌ no answer yet: trying again in 3 s' 'status ◌ no answer yet: trying again in 5 s' 'stream Crystal Clear | vid00001001 | itag 251'
rm -f "$T/yt-dead"
! sed '1,/^do type:/d' "$T/log" | grep '^play ' | grep -qv '^play Crystal Clear' || { echo "FAILED, run $n: a song with no answer was skipped"; grep -E "^(play|stream|failed)" "$T/log"; exit 1; }
whole_only 'Crystal Clear'
# Its upload gone (yt-gone; a children's one, or one not for this country, the same way): another upload of the very song is
# looked for, and plays; it's kept, so it's had at once the next time
cp -r "$T/p" "$T/p.gone"
echo vid00001001 > "$T/yt-gone"
rm -f "$T/net.log"
go "search,type:crystal,look,look,look,result:0,$(printf 'look,%.0s' $(seq 1 14))look" 9 'stream Crystal Clear | mvofficial1 | itag 251' 'status ◆ full song'
whole_only 'Crystal Clear'
rm -f "$T/net.log"
go "recent:0,$(printf 'look,%.0s' $(seq 1 6))look" 5 'stream Crystal Clear | mvofficial1 | itag 251'
grep -q 'player .* vid00001001' "$T/net.log" && { echo "FAILED, run $n: the upload that's gone was asked for again"; grep "/player" "$T/net.log"; exit 1; }
rm -f "$T/yt-gone"
rm -rf "$T/p" && mv "$T/p.gone" "$T/p"
# Audius: the artist's own upload of a song there (on their verified account, by its very name, at the album's length)
# plays it from its second play on — the first doesn't wait for Audius's answer — the stand-in's others' uploads of it
# passed over — its file asked for once, through the app's door; one whose stream fails: the same song from YouTube
rm -f "$T/net.log"
go "search,type:crystal orchard,look,look,look,result:0,look,look,look,result:0,look,look,look,look,look,look,look,look" 7.5 'status ◆ full song | Audius 320 kbps' 'stream Crystal Orchard |  | itag 0 | audio/mpeg | 213 s'
grep -qE 'Crystal Orchard \| playing true \| t (0\.[1-9]|[1-9])[0-9.]* / 100\.' "$T/log" || { echo "FAILED, run $n: Audius's upload didn't play"; grep -E "^do" "$T/log"; exit 1; }
[ "$(grep -c '^GET api.audius.co/v1/tracks/AuOwn01/stream {"app_name": "NetherFlow"}' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: Audius's file wasn't asked for once"; grep audius "$T/net.log"; exit 1; }
rm -f "$T/net.log"
go "search,type:crystal summer,look,look,look,result:0,look,look,look,result:0,$(printf 'look,%.0s' $(seq 1 14))look" 9.5 'stream Crystal Summer |  | itag 0 | audio/mpeg | 233 s' 'stream Crystal Summer | vid00001109 | itag 251' 'status ◆ full song |'
[ "$(grep -c 'api.audius.co/v1/tracks/AuOwn02/stream' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: the failing Audius stream was asked for again"; grep audius "$T/net.log"; exit 1; }
# An album's card (an artist's the same way) the pointer rests on: what its page asks the catalogue is asked then; pressed,
# nothing's asked again and its songs are there at once
rm -f "$T/net.log"
go "search,type:crystal nights,wait:quick false,look,hover:300:450,rest:1,look,click:300:450,look,look" 6.5 'ahead page album 9007' 'page Some(Album("9007"))'
sed '/^do click/q' "$T/log" | grep -q '^ahead page album 9007' && [ "$(grep -c '^GET itunes.apple.com/lookup .*9007' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: an album pointed at wasn't asked for before its press, or was again at it"; grep -E "^(do|ahead)" "$T/log"; grep lookup "$T/net.log"; exit 1; }
# Started again on a song a search found with its upload (the store's list has it, the song itself says no upload): the
# upload was kept as it played, so what Play needs — its address, its start, the piece it carries on from — is here before
# the press, nothing searched for again and no byte asked for twice
again() {
    n=$((n + 1))
    rm -f "$T/log" "$T/net.log"
    timeout 180 "$EXE" --offscreen --mute --size 1280x800 --profile "$T/again" --log "$T/log" $NET --do "$1" --quit "$2" || { echo "FAILED, run $n: the app stopped answering or fell over ($1)"; tail -n 20 "$T/log"; exit 1; }
}
again "search,type:crystal,wait:quick false,look,result:3,rest:5,look" 12
grep -q '^stream Crystal Morning | vid00001102 | itag 251' "$T/log" || { echo "FAILED, run $n: the song to carry on with didn't play"; grep -E "^(do|play|stream|ahead)" "$T/log"; exit 1; }
again "rest:2.5,look,play,rest:1.5,look,look" 8
sed '/^do play/q' "$T/log" | grep -q '^ahead near Crystal Morning' && grep -q '^stream Crystal Morning | vid00001102 | itag 251' "$T/log" && grep -qE '^do look -> Crystal Morning \| playing true \| t [1-9]' "$T/log" || { echo "FAILED, run $n: the song to carry on with wasn't readied, or didn't play"; grep -E "^(do|play|stream|ahead)" "$T/log"; exit 1; }
grep -E '(youtubei/v1/search|www.youtube.com/results) .*Crystal Morning' "$T/net.log" && { echo "FAILED, run $n: a song played before the app was started again was searched for again"; exit 1; }
[ -z "$(grep "^GET [^ ]*/videoplayback .*vid00001102" "$T/net.log" | sort | uniq -d)" ] || { echo "FAILED, run $n: the song carried on with had bytes fetched twice:"; grep videoplayback "$T/net.log"; exit 1; }
echo "ok $n: started again, the last song carried on with at once"
# Played again in the same run — pressed again after another song, sought back to its start, round again by Repeat
# one — a song's bytes come from memory: none asked for twice (its two megabytes, once), none kept on the disk for it
rm -f "$T/net.log"
go "search,type:crystal,look,look,look,result:0,look,look,look,look,result:1,look,look,look,look,result:0,look,look,look,seek:0,look,look,repeat,repeat,seek:0.98,$(printf 'look,%.0s' $(seq 1 12))look" 17 'said Repeat: one'
[ "$(grep -c '^play Crystal Clear' "$T/log")" -ge 2 ] && sed -n '/^do seek:0.98/,$p' "$T/log" | grep -qE 'Crystal Clear \| playing true \| t [0-3]\.[0-9]+ / 100' || { echo "FAILED, run $n: the song wasn't played again, or Repeat one didn't start it over"; grep -E "^(do|play|stream)" "$T/log"; exit 1; }
dup=$(grep "^GET [^ ]*/videoplayback " "$T/net.log" | sort | uniq -d)
[ -z "$dup" ] && [ "$(grep -c 'videoplayback .*vid00001001' "$T/net.log")" = 2 ] || { echo "FAILED, run $n: a song played again was asked for again:"; grep videoplayback "$T/net.log"; exit 1; }
rm -rf "$T/p" && mv "$T/p.all" "$T/p"
