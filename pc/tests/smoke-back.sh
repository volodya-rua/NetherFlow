# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Back and Esc from a folder: to the page it was opened from (read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# home → a folder → Back, then → Esc: home both times (not the library's folders)
mkdir -p "$T/bk1"
T="$T/bk1" go "newlist:Trip,look,back,look,list:0,look,key:Escape,look" 5 'page Some(Playlist('
! sed -n '/^do back/,$p' "$T/bk1/log" | grep '^   page' | grep -q 'Some(Library)' || { echo "FAILED, run $n: Back or Esc from a folder opened at home went to the library"; exit 1; }
sed -n '/^do back/,$p' "$T/bk1/log" | grep '^   page' | grep -q 'page None' || { echo "FAILED, run $n: Back from a folder opened at home didn't go home"; exit 1; }
# Search (a query, its results) → Liked songs → Back: Search, the query kept; a second Back: home
go "find:crystal,look,look,look,liked,look,back,look,back,look" 6 'found "crystal"' 'page Some(Liked)'
[ "$(sed -n '/^do back/,$p' "$T/log" | grep '^   page' | cut -d'|' -f1 | uniq | tr -d '\n')" = '   page Some(Search)    page None ' ] || { echo "FAILED, run $n: Back from Liked songs opened in Search"; grep -E '^(do|   page)' "$T/log" | tail -8; exit 1; }
sed -n '/^do back/,$p' "$T/log" | grep -q '   find "crystal" | sent "crystal"' || { echo "FAILED, run $n: Search lost its query on the way back"; exit 1; }
# the same by Esc: Search, then home
go "find:crystal,look,look,look,liked,look,key:Escape,look,key:Escape,look" 6 'found "crystal"' 'page Some(Liked)'
[ "$(sed -n '/^do key:Escape/,$p' "$T/log" | grep '^   page' | cut -d'|' -f1 | uniq | tr -d '\n')" = '   page Some(Search)    page None ' ] || { echo "FAILED, run $n: Esc from Liked songs opened in Search"; grep -E '^(do|   page)' "$T/log" | tail -8; exit 1; }
# the library → a folder → Back: the library's folders (as ever), then home
go "library,look,liked,look,back,look,back,look" 5 'page Some(Liked)'
[ "$(sed -n '/^do back/,$p' "$T/log" | grep '^   page' | cut -d'|' -f1 | uniq | tr -d '\n')" = '   page Some(Library)    page None ' ] || { echo "FAILED, run $n: Back from a folder opened in the library"; grep -E '^(do|   page)' "$T/log" | tail -8; exit 1; }
# ---------- Esc, one job a press, in full screen (it glides on a stand-in off the screen: window Full is said, the log's "full" follows it) ----------
# a page open in full screen: the first Esc goes back, home — still full screen —, the second leaves full screen, gliding as F does
mkdir -p "$T/p5"
T="$T/p5" go "liked,look,full,look,look,look,look,look,look,key:Escape,look,look,look,look,look,look,key:Escape,look,look,look,look,look,look,look" 12 'page Some(Liked)' 'full true | glide true' 'full false | glide'
[ "$(awk '/^do key:Escape/{c++} c==1' "$T/p5/log" | grep '^   full' | sed -E 's/ \|.*//' | sort -u | tr -d '\n')" = '   full true' ] || { echo "FAILED, run $n: the first Esc, from a page, left full screen"; grep -E '^(do|   page|   full)' "$T/p5/log" | tail -20; exit 1; }
[ "$(awk '/^do key:Escape/{c++} c==1' "$T/p5/log" | grep -m1 '^   page' | sed -E 's/ \|.*//')" = '   page None' ] || { echo "FAILED, run $n: the first Esc, in full screen, didn't go back"; exit 1; }
[ "$(awk '/^do key:Escape/{c++} c>=2' "$T/p5/log" | grep '^   full' | sed -E 's/ \|.*//' | uniq | tr -d '\n')" = '   full false' ] || { echo "FAILED, run $n: the second Esc, at home, didn't leave full screen"; grep -E '^(do|   page|   full)' "$T/p5/log" | tail -12; exit 1; }
# at home in full screen, nothing open: Esc leaves full screen, gliding as F does
T="$T/p5" go "home,full,look,look,look,look,look,look,look,key:Escape,look,look,look,look,look,look,look" 9 'full true | glide true' 'full false | glide'
[ "$(awk '/^do key:Escape/{c++} c==1' "$T/p5/log" | grep '^   full' | sed -E 's/ \|.*//' | sort -u | tr -d '\n')" = '   full false' ] || { echo "FAILED, run $n: Esc at home in full screen didn't leave it"; grep -E '^(do|   page|   full)' "$T/p5/log" | tail -12; exit 1; }
# ---------- the way back to the playlist playing: the player's "from" link opens it at the song ----------
# a song picked from a playlist (its eighth of eight, so its row is far down): the list closes; "from" pressed — it opens again, scrolled down to that song, once
T="$T/p5" go "newlist:Trip,addall:0,look,row:7,look,openfrom,look,look,look,look" 7 'page Some(Playlist(' 'to_song true' 'to_song false'
[ "$(grep -E '^   keys focus' "$T/p5/log" | tail -n 1 | sed -E 's/.*\| scroll ([0-9]+) \|.*/\1/')" -gt 0 ] 2>/dev/null || { echo "FAILED, run $n: the playlist opened from the player's link wasn't scrolled to the song playing"; grep -E '^   keys focus' "$T/p5/log" | tail -n 2; exit 1; }
# ---------- Settings › Open the player when a song starts ----------
# Off: a song picked from the playlist plays, and the playlist stays; kept after a restart
T="$T/p5" go "list:0,look,set:Open the player when a song starts=Off,look,row:3,look,look" 5 'opens false' 'playing true'
sed -n '/^do row:3/,$p' "$T/p5/log" | grep -m1 '^   page' | grep -q '^   page Some(Playlist(' || { echo "FAILED, run $n: with the player not opened, a song picked from a playlist closed the list"; exit 1; }
T="$T/p5" go "look" 2 'opens false'
# a song found in Search: it plays and Search stays
T="$T/p5" go "search,type:crystal,look,look,look,result:0,look,look" 5 'opens false' 'playing true'
sed -n '/^do result:0/,$p' "$T/p5/log" | grep -m1 '^   page' | grep -q '^   page Some(Search)' || { echo "FAILED, run $n: with the player not opened, a song found in Search closed Search"; exit 1; }
# On again: the list closes, as ever
T="$T/p5" go "list:0,look,set:Open the player when a song starts=On,look,row:3,look" 4 'opens true'
[ "$(sed -n '/^do row:3/,$p' "$T/p5/log" | grep -m1 '^   page' | cut -c1-12)" = '   page None' ] || { echo "FAILED, run $n: with the player opened again, a song picked from a playlist left the list open"; exit 1; }
# ---------- rows that run sideways: arrows, the wheel, a drag (src/hrow.rs; Explore's own row of cards at 150 %, its room too small for all) ----------
at() { grep -E "^   hrow x-mine" "$T/p5/log" | tail -n 1 | sed -E 's/.*\| at ([0-9]+) of ([0-9]+) .*/\1/'; }
T="$T/p5" go "set:Interface size=150%,explore,look,look,look,look,look,hover:600:400,wheel:-100,look,look" 8 'hrow x-mine | at 100 of 199 | seen 34,286 to 809,513'
# the arrow at the right end: a screenful on (all that's left); the one at the left: back to the start — each on the
# middle of the cards' pictures (361: 8 + 134 / 2 under the row's top), not of the cards with their words
T="$T/p5" go "explore,look,look,look,look,look,hover:600:400,look,click:784:361,look,look,look,look,look,look,look,look,look,look" 11 'hrow x-mine | at 199 of 199'
T="$T/p5" go "explore,look,look,look,look,look,hover:600:400,wheel:-100,look,look,hover:300:400,look,click:59:361,look,look,look,look,look,look,look,look,look,look" 12 'hrow x-mine | at 100 of 199'
[ "$(at)" = 0 ] || { echo "FAILED, run $n: the left arrow didn't take the row back to its start ($(at))"; exit 1; }
# a press and drag moves it along, and no card under the pointer is pressed (Explore stays on its page)
T="$T/p5" go "explore,look,look,look,look,look,drag:500:400:430:400,look,look,look,look" 7 'explore sections'
[ "$(at)" -ge 70 ] 2>/dev/null || { echo "FAILED, run $n: a drag didn't move the row along ($(at))"; exit 1; }
grep -q 'page Some(Playlist\|explore list' "$T/p5/log" && { echo "FAILED, run $n: a drag pressed a card"; exit 1; }
T="$T/p5" go "settings,set:Interface size=100%,look" 3 'zoom 1 |'
mkdir -p "$T/sw"
# every page of the library there and back and there again shows its content both times, never a title over nothing (a
# show's page came back EMPTY in a tester's recording): Liked songs, Downloads, a playlist, Explore, Podcasts, Audiobooks,
# Live concerts, Your stats, an artist, a show — and the app ends on the page it should
seen_twice() { # <do name> <the log line (cut at its first " | ") that carries the page's content>: the same both times, and there
    local a
    a=$(awk -v want="$1" -v key="$2" '/^do /{ if ($2 == want) { seg++; on = 1 } else if ($2 == "back") on = 0 } on && index($0, key) == 1 { last[seg] = $0 } END { print last[1] "\n" last[2] }' "$T/log")
    [ -n "$(echo "$a" | head -n 1)" ] && [ "$(echo "$a" | head -n 1)" = "$(echo "$a" | tail -n 1)" ] || { echo "FAILED, run $n: $1 came back different: '$(echo "$a" | head -n 1 | cut -c1-90)' then '$(echo "$a" | tail -n 1 | cut -c1-90)'"; exit 1; }
}
T="$T/sw" go "newlist:Road songs,addall:0,like,library,look,liked,look,look,back,look,liked,look,look,back,look,list:0,look,look,back,look,list:0,look,look,back,look,saved,look,look,back,look,saved,look,look,back,look" 15.6 'page Some(Liked)' 'page Some(Playlist(' 'page Some(Saved)'
T="$T/sw" seen_twice liked '   shown 1 | first Crystal clear'
T="$T/sw" seen_twice list:0 '   shown 8 | first Crystal clear'
T="$T/sw" seen_twice saved '   shown '
T="$T/sw" go "explore,look,look,back,look,explore,look,look,back,look,podcasts,look,look,back,look,podcasts,look,look,back,look,audiobooks,look,look,back,look,audiobooks,look,look,back,look,concerts,look,look,back,look,concerts,look,look,back,look,stats,look,look,back,look,stats,look,look,back,look" 21.6 'page Some(Explore)' 'page Some(Podcasts)' 'page Some(Audiobooks)' 'page Some(Concerts)' 'page Some(Stats)'
for p in explore podcasts audiobooks concerts stats; do
    [ "$(grep -a "^do $p" "$T/sw/log" | wc -l)" = 2 ] && [ "$(sed -n "/^do $p/,/^do back/p" "$T/sw/log" | grep -a "^   page Some(" | sort -u | wc -l)" = 1 ] || { echo "FAILED, run $n: $p wasn't there both times"; exit 1; }
done
T="$T/sw" seen_twice stats '   stats month'
# an artist (Search's first) there and back and there again: their songs both times; then a show's page the same
T="$T/sw" go "find:crystal,look,look,look,look,artist:0,look,look,look,look,back,look,look,artist:0,look,look,look,look,back,look" 9.6 'page Some(Artist('
a=$(awk '/^do artist:0/{ s++ } /^   artist /{ k[s] = $0 } END { print k[1]; print k[2] }' "$T/sw/log")
echo "$a" | head -n 1 | grep -aqE '^   artist .* \| songs [1-9]' && [ "$(echo "$a" | head -n 1 | cut -d'|' -f1-3)" = "$(echo "$a" | tail -n 1 | cut -d'|' -f1-3)" ] || { echo "FAILED, run $n: an artist's page came back different: $a"; exit 1; }
T="$T/sw" go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,look,back,look,showfound:0,look,look,look,back,look,look" 8.8 'page Some(Podcasts)'
[ "$(grep -ac '^   podcast "Made-up show" | episodes 12' "$T/sw/log")" -ge 2 ] && ! sed -n '/^do back/,$p' "$T/sw/log" | grep -aq '^   podcast Object' || { echo "FAILED, run $n: a show's page wasn't there both times"; exit 1; }
# ---------- Esc on Search: back where Search was opened from, not home whatever it came from (the user's "when i am in
# the music screen and open the search screen and hit esc i am going back to the home screen fix this") ----------
# on the song's page by '/', and by the header's Search (its act): the song's page; at home: home; Liked songs opened in
# it: Search, then the song's page; an artist opened in it: the song's page at once; a playlist's Add songs: the playlist
mkdir -p "$T/se" "$T/se2"
T="$T/se" go "stage,look,key:Slash,look,key:Escape,look,search,look,key:Escape,look,home,look,search,look,key:Escape,look,stage,find:crystal,look,liked,look,key:Escape,look,key:Escape,look,find:crystal,look,look,look,look,artist:0,look,look,key:Escape,look,newlist:Trip,look,addsongs:0,look,key:Escape,look" 21 'page Some(Liked)' 'page Some(Artist('
# (where the nth Esc of the run in folder $1 went: the page, and home or the song's page under it, at the look after it)
lands() { awk -v k="$2" '/^do key:Escape/{c++} c==k' "$T/$1/log" | grep -a -m2 -E '^   (page|full)' | sed -E 's/^   (page [^|]*) \|.*/\1/; s/^   full .*\| (home [a-z]*)$/\1/' | tr '\n' ' '; }
want_lands() { # want_lands <folder> <the nth Esc>:<where it went, as lands says it: its start>...
    local f=$1 w
    shift
    for w in "$@"; do
        case "$(lands "$f" "${w%%:*}")" in "${w#*:}"*) ;; *) echo "FAILED, run $n: Esc number ${w%%:*} went to \"$(lands "$f" "${w%%:*}")\", not \"${w#*:}\""; grep -aE '^(do|   page|   full)' "$T/$f/log" | tail -40; exit 1 ;; esac
    done
}
want_lands se "1:page None home false" "2:page None home false" "3:page None home true" "4:page Some(Search) home false" "5:page None home false" "6:page Some(Search) home false" "7:page Some(Playlist("
# Search opened over a playlist's page (by the header's Search): Esc, the playlist; over an artist's page opened from
# Search: the artist, then Search, as Back goes; over Liked songs opened from Search:
# Liked songs, then Search, then the song's page — never round and round
T="$T/se2" go "stage,look,newlist:Trip,look,list:0,look,search,look,key:Escape,look,find:crystal,look,look,look,look,artist:0,look,look,search,look,key:Escape,look,key:Escape,look,find:crystal,look,liked,look,search,look,key:Escape,look,key:Escape,look,key:Escape,look" 18 'page Some(Artist('
want_lands se2 "1:page Some(Playlist(" "2:page Some(Artist(" "3:page Some(Search) home false" "4:page Some(Liked) home false" "5:page Some(Search) home false" "6:page None home false"
# a playlist opened at home, Search over it, Liked songs opened from Search: Esc, Search; Esc, the playlist; Esc, home —
# the playlist brought back with its own way back, never the Library (the review, 15 Dec)
mkdir -p "$T/se3"
T="$T/se3" go "home,look,newlist:Trip,look,list:0,look,search,look,liked,look,key:Escape,look,key:Escape,look,key:Escape,look" 8 'page Some(Liked)'
want_lands se3 "1:page Some(Search)" "2:page Some(Playlist(" "3:page None home true"
