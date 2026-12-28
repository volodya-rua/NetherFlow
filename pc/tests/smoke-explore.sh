# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Explore ---------- (read in by smoke.sh: its go, $T, $NET and the stand-in, whose YouTube Music for Explore
# is tests/standin_explore.py). What these runs add to the library and the songs played are put back after them: the
# runs that come after find the profile as it was.
cp -r "$T/p" "$T/p.explore"
# the last lines a run left of the pages it went through: "   page …" and "explore …" lines, cut at their first " | "
trail() { grep -E "^(explore |   page )" "$T/log" | tail -n "$1" | sed -E 's/ \|.*//' | tr '\n' '/'; }
# the library's Explore tile opens it
go "library,look,click:140:418,look,look" 3.5 'page Some(Explore)' 'explore sections 6 | made '
# each part comes: what the artists played put out lately (nothing in the last four months: the stand-in's albums are
# all older), the charts by group (an artist isn't a chart), new albums and singles, Trending, the moods and genres;
# the first chart opened — its 31 songs on two pages — and its first song played from it
go "explore,look,look,look,xchart:0,look,look,xrow:0,look,look,look,look,look" 6.5 'fresh 0 | charts 7 | albums 7 | trending 12 | moods 12' \
    'explore list Top 100 Songs | Chart | songs 31' 'play Crystal Clear | The Testers' 'stream Crystal Clear | vid00001001' 'from Some(Explore)'
# a mood: its playlists in their two shelves; one opened; Back goes back the way it came — the mood, Explore, the library
go "explore,look,look,xmood:0,look,look,xlist:0,look,look,back,back,back" 7.5 'explore mood Chill | groups 2 | lists 7' 'explore list Chill Hits | Playlist | songs 8'
[ "$(trail 5)" = "   page Some(Explore)/explore mood Chill/   page Some(Explore)/explore sections 6/   page Some(Library)/" ] || { echo "FAILED, run $n: Back didn't go back the way it came: $(trail 5)"; exit 1; }
# the same playlist: Esc goes back as Back does, a page a press — the mood, Explore, the library, home
go "explore,look,look,xmood:0,look,look,xlist:0,look,look,key:Escape,look,key:Escape,look,key:Escape,look,key:Escape,look" 9.5 'explore list Chill Hits | Playlist | songs 8'
[ "$(trail 6)" = "   page Some(Explore)/explore mood Chill/   page Some(Explore)/explore sections 6/   page Some(Library)/   page None/" ] || { echo "FAILED, run $n: Esc didn't go back the way it came: $(trail 6)"; exit 1; }
# an album (its songs, the album's artist where a song names none); back; All … trending
go "explore,look,look,xalbum:1,look,look,back,look,xtrend,look,look" 5.5 'explore list Crystal Clear | Album | songs 11' 'explore sections 6' 'explore list Trending | Trending | songs 12'
# a chart that's down: asked three times, then said, with Try again — which asks again
go "explore,look,look,xchart:1,look,look,look,look,look,look,look,look,look,look,look,look,look,xagain,look" 9 "explore list Global Top 50 | Chart | songs failed | said Couldn't load it (YouTube Music didn't answer)."
[ "$(grep '^explore ' "$T/log" | tail -n 1)" = "explore list Global Top 50 | Chart | songs loading" ] || { echo "FAILED, run $n: Try again didn't ask again"; grep '^explore ' "$T/log" | tail -n 3; exit 1; }
# (the demo's own song, 24 s: as long as its upload is from here on — one three minutes longer isn't that song: uploads.rs's wrong_length)
python - "$T/p/store.json" <<'EOF' || { echo "FAILED: the song played wasn't in the kept stats"; exit 1; }
import json, sys
p = sys.argv[1]; s = json.load(open(p, encoding='utf-8')); v = s['netherflow.stats']; own = isinstance(v, str); v = json.loads(v) if own else v
v['mine']['songs']['crystal clear|the testers']['t']['trackTimeMillis'] = 215000
s['netherflow.stats'] = json.dumps(v, ensure_ascii=False) if own else v; json.dump(s, open(p, 'w', encoding='utf-8'), ensure_ascii=False)
EOF
# Your mix: made from the songs played and liked, and their radios
go "explore,xmix:0,look,look,look,look,look,look,look" 5
grep -qE "^explore list Your mix \| Made for you \| songs [1-9]" "$T/log" || { echo "FAILED, run $n: Your mix came empty"; grep '^explore ' "$T/log" | tail -n 2; exit 1; }
# Weekly picks: made, and kept for its week — opened again, it's there at once, nothing asked
go "explore,xmix:3,look,look,look,look,look,look,look" 5
grep -qE "^explore list Weekly picks \| Made for you \| songs [1-9]" "$T/log" || { echo "FAILED, run $n: Weekly picks came empty"; grep '^explore ' "$T/log" | tail -n 2; exit 1; }
picks=$(grep -E "^explore list Weekly picks" "$T/log" | tail -n 1)
rm -f "$T/net.log"
go "explore,xmix:3,look" 2.5 "$picks"
[ "$(grep -c "/next" "$T/net.log")" = 0 ] || { echo "FAILED, run $n: Weekly picks was made again in its week"; exit 1; }
# Shuffle (a song of it at random, from Explore); Save to Library: a playlist of its own, opened
go "explore,look,look,xchart:0,look,look,xshuffle,look,look,xsave,look" 5.5 'from Some(Explore)' 'page Some(Playlist(' '"Top 100 Songs (31)"'
# offline: every part says so plainly, a mix too
NET_X=$NET
NET=
go "explore,look,xmix:0,look" 2.5 "fresh failed | charts failed | albums failed | trending failed | moods failed | said You're offline: Explore needs the internet." \
    "explore list Your mix | Made for you | songs failed | said You're offline: Explore needs the internet."
NET=$NET_X
rm -rf "$T/p"
mv "$T/p.explore" "$T/p"
