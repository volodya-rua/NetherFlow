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
# Fifteen seconds (aheadfast: a tenth of them) after a song's sound and lyrics are in, the list's next song is found;
# Next: it starts from that, and from its first part fetched with it (kept in memory: Instant start is off)
go "set:Autoplay=Off,aheadfast,recent:0,look,look,look,look,look,look,look,look,look,next,look,look" 8.5 'ahead looking Crystal Clear | 15 s in' 'ahead handed Crystal Clear | vid00001001' \
    'instant false | starts kept 0 | quick starts 1'
sed '/^stream Crystal Garden/q' "$T/log" | grep -q '^ahead looking' && { echo "FAILED, run $n: the next song was looked for before the song's own sound was in"; grep -E "^(do|play|stream|ahead)" "$T/log"; exit 1; }
# YouTube limiting the connection (its "unusual traffic" page, for a search): a song played meanwhile is its preview,
# said so; its full song is looked for 9 s on (the guard lets a check through every 8) and played from its start
rm -f "$T/net.log"
go "find:robotcheck,look,recent:0,$(printf 'look,%.0s' $(seq 1 30))look" 14 'status ◇ 30s preview | YouTube is slowing you down, full song soon' \
    'said YouTube is slowing you down for now: songs may start late.' 'ahead full song now Crystal Clear' 'said Crystal Clear: the full song now'
sed -n '/^ahead full song now/,$p' "$T/log" | grep -q '^stream Crystal Clear | vid00001001 | itag 251' || { echo "FAILED, run $n: the full song didn't follow its preview"; grep -E "^(do recent|play|stream|ahead)" "$T/log"; exit 1; }
[ "$(grep -c '/player .* vid00001001' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: the full song's stream was asked for more than once"; grep "/player" "$T/net.log"; exit 1; }
# Audius: the artist's own upload of a song there (on their verified account, by its very name, at the album's length)
# plays it — the stand-in's others' uploads of it passed over — its file asked for once, through the app's door; one
# whose stream fails: the same song from YouTube
rm -f "$T/net.log"
go "search,type:crystal orchard,look,look,look,result:0,look,look,look,look,look,look,look,look" 6 'status ◆ full song | Audius 320 kbps' 'stream Crystal Orchard |  | itag 0 | audio/mpeg | 213 s | preview false'
grep -qE 'Crystal Orchard \| playing true \| t (0\.[1-9]|[1-9])[0-9.]* / 100\.' "$T/log" || { echo "FAILED, run $n: Audius's upload didn't play"; grep -E "^do" "$T/log"; exit 1; }
[ "$(grep -c '^GET api.audius.co/v1/tracks/AuOwn01/stream {"app_name": "NetherFlow"}' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: Audius's file wasn't asked for once"; grep audius "$T/net.log"; exit 1; }
rm -f "$T/net.log"
go "search,type:crystal summer,look,look,look,result:0,$(printf 'look,%.0s' $(seq 1 14))look" 8 'stream Crystal Summer |  | itag 0 | audio/mpeg | 233 s' 'stream Crystal Summer | vid00001109 | itag 251' 'status ◆ full song |'
[ "$(grep -c 'api.audius.co/v1/tracks/AuOwn02/stream' "$T/net.log")" = 1 ] || { echo "FAILED, run $n: the failing Audius stream was asked for again"; grep audius "$T/net.log"; exit 1; }
# Played again in the same run — pressed again after another song, sought back to its start, round again by Repeat
# one — a song's bytes come from memory: none asked for twice (its two megabytes, once), none kept on the disk for it
rm -f "$T/net.log"
go "search,type:crystal,look,look,look,result:0,look,look,look,look,result:1,look,look,look,look,result:0,look,look,look,seek:0,look,look,repeat,repeat,seek:0.98,$(printf 'look,%.0s' $(seq 1 12))look" 17 'said Repeat: one'
[ "$(grep -c '^play Crystal Clear' "$T/log")" -ge 2 ] && sed -n '/^do seek:0.98/,$p' "$T/log" | grep -qE 'Crystal Clear \| playing true \| t [0-3]\.[0-9]+ / 100' || { echo "FAILED, run $n: the song wasn't played again, or Repeat one didn't start it over"; grep -E "^(do|play|stream)" "$T/log"; exit 1; }
dup=$(grep "^GET [^ ]*/videoplayback " "$T/net.log" | sort | uniq -d)
[ -z "$dup" ] && [ "$(grep -c 'videoplayback .*vid00001001' "$T/net.log")" = 2 ] || { echo "FAILED, run $n: a song played again was asked for again:"; grep videoplayback "$T/net.log"; exit 1; }
rm -rf "$T/p" && mv "$T/p.all" "$T/p"
