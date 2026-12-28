# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Podcasts, audiobooks, live concerts (src/shows.rs) ----------
# Read in by smoke.sh (its go, $T and $NET, the stand-in for the internet started), against the stand-in's own shows
# (tests/standin_shows.py): a show found, its page, an episode played through the app's own door — its clock moves —
# then paused; started again, it carries on where it was left. A book's chapter the same; a concert's song always from
# its start (the page's rule), and only the Live Music Archive's concerts are asked for (Legal's).

# (the episode playing, where the log last said it was: at least <s> whole seconds in)
got_to() {
    local at
    at=$(grep -F "   episode \"$1\"" "$T/log" | tail -1 | sed -E 's/.* \| at ([0-9]+)\.[0-9] .*/\1/')
    [ "$at" -ge "$2" ] 2>/dev/null || { echo "FAILED, run $n: \"$1\" played to ${at:-nothing} s, not $2"; grep -E "^(do |   (episode|status))" "$T/log" | tail -6; exit 1; }
}
LOOKS=$(printf ',look%.0s' $(seq 16)) # (sixteen of them: 6.4 s)

# off screen with no --net there is no internet: each page says so
NET= go "podcasts,look,look" 2.5 "shows Podcasts | find \"\" | found - | mine 0 | new - | top You're offline: this page needs the internet."
NET= go "audiobooks,look,look" 2.5 "shows Audiobooks | find \"\" | found - | mine 0 | new - | top You're offline: this page needs the internet."
NET= go "concerts,look,look" 2.5 "shows Live concerts | find \"\" | found - | mine 0 | new - | top You're offline: this page needs the internet."
# Podcasts: a show found by name, its page, its newest episode played (the page closes), then paused — where it was left
# is kept; nothing of it is asked of YouTube or Audius: not the episode after it, nor songs like it
rm -f "$T/net.log"
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showep:0$LOOKS,pause,look,look,look" 13 \
    'shows Podcasts | find "made-up" | found 2 | mine 0 | new - | top 6' 'podcast "Made-up show" | episodes 12 | go Play latest (1) | following false' \
    'episode Episode 12: Endings | podcast | from 0 | audio/mpeg | https://media.standin.example/made-up-show/12.mp3' 'status ◆ podcast | from Some(Podcasts)' 'page None'
got_to "Episode 12: Endings" 5
! grep -E "music.youtube.com|www.youtube.com|api.audius.co" "$T/net.log" || { echo "FAILED, run $n: an episode was looked for as a song"; exit 1; }
# the player's "from": the show — its last episode (the twelfth row, far down) played, then the link: the show's page again, the
# episode in sight (scrolled down), once
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showep:11,look,look,openfrom,look,look,look,look" 9 \
    'status ◆ podcast | from Some(Podcasts)' 'podcast "Made-up show" | episodes 12' 'to_song false'
[ "$(grep -E '^   keys focus' "$T/log" | tail -n 1 | sed -E 's/.*\| scroll ([0-9]+) \|.*/\1/')" -gt 0 ] 2>/dev/null || { echo "FAILED, run $n: the show opened from the player's link wasn't scrolled to the episode playing"; grep -E '^   (keys focus|page|to)' "$T/log" | tail -n 3; exit 1; }
# (started again) Follow; Back — the list, its find box empty, the show under Your shows with its new episodes; its card
# pressed, then Continue: from where it was left
go "podcasts,showfind:made-up,look,look,showfound:0,look,look,showfollow,look,back,look,click:138:460,look,look,click:431:257,look,look,look" 8.5 \
    'go Continue (1) | following false' 'go Continue (1) | following true' 'shows Podcasts | find "" | found - | mine 1 | new 5 | top 6' \
    'status ◆ podcast | from 00:' 'page None'
got_to "Episode 12: Endings" 6
# (an episode whose host says "too many requests" twice: asked again two seconds later, no more, then on to the next, which
# plays; pressed again a while later, it plays — not kept from it, as a song's address that said so is)
echo 2 > "$T/ep-429"
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showep:3,look,wait:Episode 8: ,rest:4,podcasts,showfind:made-up,look,look,showfound:0,look,look,showep:3$LOOKS,pause,look" 21 "failed Episode 9: Neighbours | wouldn't load" 'status ◆ podcast | from Some(Podcasts)'
got_to "Episode 9: Neighbours" 3
# (…one whose host says to come back in ten minutes: in New episodes, a list of several shows, on to the next show's at once)
echo "3 600" > "$T/ep-429"
go "podcasts,showfind:stand-in,look,look,showfound:0,look,look,showfollow,look,back,look,look,shownew:1,rest:3,look,look" 10 \
    "failed Episode 12: Endings | wouldn't load" 'episode Episode 4: What the river said | podcast | from 0' 'status ◆ podcast'
got_to "Episode 4: What the river said" 1
# (the last of its list, its host asking for eight seconds: asked again as they're over, not before)
echo "4 8" > "$T/ep-429"
go "podcasts,showfind:made-up,look,look,showfound:0,look,look,showep:11,rest:4,look,rest:9,look,look" 20 \
    'failed Episode 1: Beginnings | network: its stream broke off' 'no answer yet: trying again in 8 s' 'status ◆ podcast'
got_to "Episode 1: Beginnings" 1
[ "$(grep -c '^GET media.standin.example/made-up-show/1.mp3' "$T/net.log")" -lt 6 ] || { echo "FAILED, run $n: a host that said when to come back was asked before"; grep -c "made-up-show/1.mp3" "$T/net.log"; exit 1; }
rm -f "$T/ep-429"
# Audiobooks: a book found, its chapters in order, the first played and paused — the book is in Your books now
go "audiobooks,look,showfind:voyage,look,look,showfound:0,look,look,showep:0$LOOKS,pause,look,look,look" 13 \
    'shows Audiobooks | find "voyage" | found 1 | mine 0 | new - | top 3' 'audiobook "The Made-up Voyage" | chapters 6 | go Start listening (1) | in your books false' \
    'episode Chapter 1: The long way round | audiobook | from 0 | audio/mpeg | https://archive.org/download/madeup_voyage_1901_librivox/madeup_01_author_64kb.mp3' \
    'status ◆ audiobook | from Some(Audiobooks)'
got_to "Chapter 1: The long way round" 5
# (started again) Back on the list: the library; its Audiobooks tile pressed — the book under Your books; Continue
go "audiobooks,back,look,click:470:418,look,look,showmine:0,look,look,showgo,look,look,look" 7 \
    'page Some(Library)' 'shows Audiobooks | find "" | found - | mine 1 | new - | top 3' \
    'audiobook "The Made-up Voyage" | chapters 6 | go Continue (1) | in your books true' 'status ◆ audiobook | from 00:'
got_to "Chapter 1: The long way round" 6
# Live concerts: a band's shows found — one the band keeps off downloads says so; another opened (where and when, its
# licence, the Archive's credit line) and played from its first song
go "concerts,look,showfind:stand-ins,look,look,showfound:1,look,look,back,look,showfind:stand-ins,look,look,showfound:0,look,look,showgo$LOOKS" 12.5 \
    'shows Live concerts | find "stand-ins" | found 2 | mine 0 | new - | top 3' \
    'concert "The Stand-ins" | songs 4 | go Play the show (1) | The Made-up Ballroom | Somewhere, CA | 2003-09-20 | From the Internet Archive Live Music Archive | streaming only: the band keeps it off downloads | licence false' \
    'concert "The Stand-ins" | songs 5 | go Play the show (1) | Pretend Hall | Nowhere, NY | 2001-06-15 | From the Internet Archive Live Music Archive | licence true' \
    'episode Opening Jam | live concert | from the Internet Archive Live Music Archive | from 0 |' 'status ◆ live concert | from the Internet Archive Live Music Archive | from Some(Concerts)'
got_to "Opening Jam" 3
# (started again) under Your concerts now; played again: from its start, as the page has it
go "concerts,look,showmine:0,look,look,showgo,look,look,look" 5 \
    'shows Live concerts | find "" | found - | mine 1 | new - | top 3' \
    'episode Opening Jam | live concert | from the Internet Archive Live Music Archive | from 0 |' 'status ◆ live concert | from the Internet Archive Live Music Archive | from Some(Concerts)'
# (Legal's rule: the Archive asked for concerts only in its Live Music Archive)
outside=$(grep -F "archive.org/advancedsearch" "$T/net.log" | grep -vF "collection:librivoxaudio" | grep -vcF "collection:etree AND mediatype:etree")
[ "$outside" = 0 ] || { echo "FAILED: $outside concert searches outside the Live Music Archive"; grep -F "archive.org/advancedsearch" "$T/net.log"; exit 1; }
# the player's artist line (or "Go to show" in an episode's options) on talk goes to its show's page — a podcast's, a
# book's, a concert's — never to an artist page of the show's name, which the catalogue hasn't and was shown EMPTY (the
# tester's recording); Back from it is the player, as Esc
after() { sed -n "/^do $1/,\$p" "$T/log"; }
shown_after() { # <do name> <the line the page's log must have after it> <page the app is on>
    after "$1" | grep -aqF "$2" || { echo "FAILED, run $n: after $1 the page didn't show: $2"; after "$1" | grep -aE "^   (page|podcast|audiobook|concert|artist)" | head -n 6; exit 1; }
    after "$1" | grep -aq "^   page Some($3)" || { echo "FAILED, run $n: after $1 the page wasn't $3"; after "$1" | grep -a "^   page" | head -n 3; exit 1; }
}
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showep:0,look,look,look,goshow,look,look,look,look,back,look,look,look,goshow,look,look,look,key:Escape,look" 12.4 'page None'
shown_after goshow 'podcast "Made-up show" | episodes 12' Podcasts
after back | grep -aq '^   page None' || { echo "FAILED, run $n: Back from a show opened by the player's artist line didn't go back to the player"; exit 1; }
after back | grep -aq '^   artist ' && { echo "FAILED, run $n: the artist line opened an artist page"; exit 1; }
[ "$(after 'key:Escape' | grep -a '^   page' | head -n 1 | cut -d'|' -f1)" = '   page None ' ] || { echo "FAILED, run $n: Esc from the show didn't go back to the player"; exit 1; }
go "audiobooks,look,showfind:voyage,look,look,showfound:0,look,look,showep:0,look,look,look,goshow,look,look,look,look,back,look" 9.2 'page None'
shown_after goshow 'audiobook "The Made-up Voyage" | chapters 6' Audiobooks
go "concerts,look,showfind:stand-ins,look,look,showfound:0,look,look,showgo,look,look,look,goshow,look,look,look,look,back,look" 9.2 'page None'
shown_after goshow 'concert "The Stand-ins" | songs 5' Concerts
