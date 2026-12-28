#!/bin/bash
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The library and home, pressed through from the outside in: the app off screen and muted, with its pretend songs and a throwaway
# profile, given pretend clicks, typing and keys from inside (--do click:x:y, type:, key:) — the real mouse and keyboard
# are never touched. It fails when a step leaves the app in another state than the one expected, or the app stops
# answering (a hover once froze it). Build first: cargo build --release --offline
cd "$(dirname "$0")" || exit 1
[ -f ~/.netherflow-dev ] && . ~/.netherflow-dev # (where your copies of the voice and AI packs are: NETHERFLOW_VOICE_FILES and the rest)
EXE=${EXE:-target/release/netherflow.exe} # (or another copy of it, so a build can go on meanwhile)
[ -f "$EXE" ] || EXE=target/release/netherflow
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
n=0
# go <presses> <seconds> <what the log must say>…
go() {
    local acts="$1" secs="$2"
    shift 2
    n=$((n + 1))
    rm -f "$T/log"
    # (a run takes 10 to 35 s on a busy PC, its start the most of it; very busy, past 60 — 3 minutes before it's stuck)
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/p" --log "$T/log" $NET --do "$acts" --quit "$secs"
    local code=$?
    if [ $code != 0 ]; then
        [ $code = 124 ] && echo "FAILED, run $n: the app stopped answering, still going after 3 minutes ($acts)" || echo "FAILED, run $n: the app fell over, exit code $code ($acts)"
        tail -n 20 "$T/log"
        exit 1
    fi
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; tail -n 60 "$T/log"; [ -n "$KEEP" ] && cp "$T/log" "$KEEP"; exit 1; }
    done
    echo "ok $n: $acts"
}

# a playlist made and filled, a song liked; the library opened, a tile hovered; New playlist pressed, a name typed,
# Enter — its page opens; one Esc — back to the library's folders, as Back (the user's word); a second — home
go "newlist:Road songs,addall:0,like,library,hover:470:620,click:635:720,type:Sunday morning,key:Enter,look,key:Escape,look,key:Escape,look" 6.5 \
    'page Some(Playlist(' 'lists ["Road songs (8)", "Sunday morning (0)"]' 'liked 1' 'page None | menu false | ask false' 'page None'
[ "$(sed -n '/^do key:Escape/,$p' "$T/log" | grep '^   page' | cut -d'|' -f1 | head -n 2 | tr -d '\n')" = '   page Some(Library)    page None ' ] || { echo "FAILED, run $n: Esc on a playlist didn't go back to the library, then home"; grep -E '^(do|   page)' "$T/log"; exit 1; }
# (the app started again: all of it was kept) a row's options, Add to playlist, the second playlist; then a row
# pressed — the list plays from it, the page closes
go "list:0,click:1190:548,look,click:1050:378,click:1050:677,look,click:500:702,look" 5.5 \
    'menu true' 'said Added to Sunday morning' '"Sunday morning (1)"' 'page None'
# a list's own row: the Title button, then Custom; two letters in the find box — one song left — and out again; Edit
# order, the first song dragged down by its handle to third, Done; then the Artist button (the next run finds it kept)
go "list:0,click:178:405,look,click:100:405,look,click:300:358,type:ni,look,key:Backspace,key:Backspace,click:520:405,drag:1190:471:1190:635,look,click:490:405,look,click:254:405,look" 8.5 \
    'first A very long name for a song that will not fit in the row it is given, not even nearly | order Title' 'first Crystal clear | order Custom' \
    'shown 1 | first Night drive' 'shown 8 | first नया गीत | order Custom | edit true' 'order Custom | edit false' 'order Artist'
# home: the song played last is first under "Recently played" (the middle card of its carousel; no album played from
# yet, so no "Albums" row) — a press plays it again; Esc twice, back home; the folders turned on, the first of them
# (Liked songs) pressed
go "home,click:980:350,look,key:Escape,key:Escape,folders,click:110:120,look" 5.5     '| playing true |' 'page Some(Liked)'
# (started again: the order picked was kept, and under it the order the drag left) Rename (the old name is selected:
# typing replaces it), then Delete — only at its second press
go "list:0,look,sort:Custom,look,click:588:296,type:Trip,key:Enter,look,click:657:296,look,click:657:296,look" 6.5 \
    'first Night drive 🌙✨ ★ ♪ ♥ | order Artist' 'first नया गीत | order Custom' \
    'lists ["Trip (8)", "Sunday morning (1)"] | recent 0 | said -' 'said Deleted Trip' 'lists ["Sunday morning (1)"]'
# Settings: the gear's panel in Classic, its first page (Basics); Advanced pressed — every row; swiped to the page with
# "Skip back / forward" (swipe.rs; since panels end over the bar's time, the row heads a page of its own), + pressed
# (11 s); a choice whose part isn't built says so; the size and the folders through their rows' own names; Esc shuts it
go "settings,look,click:1005:203,look,page:Skip back / forward,look,look,click:1005:208,look,set:Lyrics size=Large,look,set:Interface size=125%,look,look,set:Interface size=100%,set:Folders on the home screen=Off,look,key:Escape,look" 9     'settings 28 rows | size 100% | zoom 1 | jump 10' 'settings 62 rows' 'jump 11' 'size Large | align Left' 'size 125% | zoom 1.25' 'zoom 1 | jump 11 | folders false' 'panel None'
# (started again: what was chosen was kept)
go "settings,look" 2.5 'settings 62 rows | size 100% | zoom 1 | jump 11 | folders false'
# the stage's views: Show and the ring's look are kept; the Visualiser gets a row of its own, a press on its stage
# changes nothing (its look only from Settings), a look picked is kept
go "settings,set:Show=Cover,set:Beat style=Flame,look,set:Show=Visualiser,look,key:Escape,stage,click:640:300,look,set:Visualiser=Lace,settings,look" 6 'settings 62 rows | size 100% | zoom 1 | jump 11 | folders false | show Cover | beat Flame' 'settings 63 rows | size 100% | zoom 1 | jump 11 | folders false | show Visualiser | beat Flame | vis Ether Ether' 'vis Lace'
grep -q 'said Visualiser' "$T/log" && { echo "FAILED, run $n: a press on the Visualiser changed its look"; exit 1; }
# (started again: kept) V: the cover again, and back; the bar's cover does the same
go "settings,look,key:Escape,stage,key:v,settings,look,key:Escape,stage,click:424:731,settings,look,set:Show=Lyrics,set:Beat style=Wave,look" 6.5 'show Visualiser | beat Flame | vis Lace Lace' 'settings 62 rows | size 100% | zoom 1 | jump 11 | folders false | show Lyrics | beat Flame' 'show Lyrics | beat Wave'
# the mood menu: Auto takes the cover's colours; swiped to the moods' page, a mood pressed is the mood; to the page with
# Background beat, its On pressed; Esc shuts it; M is the next mood; Auto again by its row's name
go "moods,look,page:Ember,look,look,click:765:166,look,page:Background beat,look,look,click:501:414,look,key:Escape,look,key:m,moods,look,set:Mood=Auto,look" 8.6 'moods 4 rows | mood Auto now Cover | bgbeat false' 'mood Ember now Ember | bgbeat false' 'mood Ember now Ember | bgbeat true' 'panel None' 'mood Acid now Acid' 'mood Auto now Cover | bgbeat true'
# (started again: kept)
go "set:Mood=Glacier,moods,look,set:Mood=Auto,set:Background beat=Off,look" 3.5 'mood Glacier now Glacier | bgbeat true' 'mood Auto now Cover | bgbeat false'
# the mood menu's Background row: one pressed is put on — Pictures too (none of your own yet: the mood's gradient)
go "moods,look,page:Cosmos,look,look,click:549:397,look,set:Background=Pictures,look,set:Background=Fractal,look" 5.8 'bgbeat false | bg Smoke' 'bgbeat false | bg Cosmos' 'bgbeat false | bg Pictures' 'bgbeat false | bg Fractal'
# (started again: kept) then every other one that's built, and Smoke again
go "moods,look,set:Background=Nebula,set:Background=Silk,set:Background=Kaleido,set:Background=Cosmos,look,set:Background=Smoke,look" 5 'bg Fractal' 'bg Cosmos' 'bg Smoke'
# GoFlow's own word (the mood menu's Your word row, under Background while GoFlow is on): typed in the box, a space and
# an 11th letter aren't taken; kept after a restart; Afterglow has none (no row, no word); Reset gives the picture's back
go "set:Background=GoFlow,moods,set:Your word=Change,type:my soul now,key:Enter,look,set:Your word=Change,type:abcdefghijkl,key:Enter,look" 5 'bg GoFlow' 'word mysoulnow' 'word abcdefghij'
go "moods,look,set:Background=Afterglow,look,set:Background=GoFlow,set:Your word=Reset,look,set:Background=Smoke,look" 4 'bg GoFlow | q Extreme+ | colours' 'word abcdefghij' 'moods 4 rows' 'word NFF' 'bg Smoke | q Extreme+'
grep 'bg Afterglow' "$T/log" | grep -q 'word -$' || { echo "FAILED, run $n: Afterglow still has a word"; exit 1; }
# the Background quality row: a pick is the quality; Extreme says what it is; the plain Gradient is a
# background too
go "set:Background quality=Ultra,moods,look,set:Background quality=Extreme,look,set:Background quality=Off,set:Background=Gradient,look" 5 'bg Smoke | q Ultra' 'said Extreme: the backdrop at its sharpest' 'bg Smoke | q Extreme' 'bg Gradient | q Off'
# (started again: kept) the Cover background, the song's cover blurred: still at Off, drifting at Balanced
go "moods,look,set:Background=Cover,look,set:Background quality=Balanced,look,set:Background=Smoke,look" 5 'bg Gradient | q Off' 'bg Cover | q Off' 'bg Cover | q Balanced' 'bg Smoke | q Balanced'
# the timeline's looks (Settings, Timeline): each put on in turn, the song playing under it; the last one is kept
go "settings,set:Timeline=Aurora,look,set:Timeline=Prism,set:Timeline=Constellation,set:Timeline=Fuse,set:Timeline=Skyline,set:Timeline=Liquid,set:Timeline=Chapters,set:Timeline=Vinyl,set:Timeline=Pulse,set:Timeline=Ribbon,set:Timeline=Ruler,look" 7 'bar Aurora' 'bar Ruler'
# (started again: kept) and Spectrum again
go "settings,look,set:Timeline=Spectrum,look" 3.5 'bar Ruler' 'bar Spectrum'
# ---------- Search ----------
# off screen with no --net there is no internet: "/" opens the search, a word typed is answered at once — nobody asked
go "key:Slash,look,type:crystal,look,look" 3 'page Some(Search)' 'find "crystal" | sent "crystal" | stat You'"'"'re offline. Saved songs are in your Library.'
# the rest against the stand-in for the internet (tests/standin.py): no test ever asks the real one
python tests/standin.py "$T/port" "$T/net.log" &
STANDIN=$!
trap 'kill $STANDIN 2>/dev/null; rm -rf "$T"' EXIT
timeout 10 bash -c "until [ -s '$T/port' ]; do :; done" || { echo "FAILED: the stand-in for the internet didn't start"; exit 1; }
NET="--net http://127.0.0.1:$(cat "$T/port")"
# a word typed is searched a moment after its last letter: whichever's songs come first, then all of it — an artist,
# albums, the top result, the songs only YouTube Music has among Apple's; Songs alone; Esc closes it
go "search,type:crystal,look,look,look,look,filter:Songs,look,key:Escape,look" 5.5 'found "crystal" | quick true | songs' \
    'found "crystal" | quick false | songs 26 | artists 1 | albums 3 | mine 1 | extra [] | top song Crystal Clear | uploads 5 | stat 26 songs | full songs' \
    'stat 26 songs | full songs | filter Songs' 'page None'
# (one search: two questions to the catalogues — Apple's songs, albums and artists by one, of the home store alone when
# it gave enough songs, and YouTube Music's — the pictures, what's suggested while typing and the rows' lyrics marks
# — lyrics.rs — apart; and Search's Audius songs and radio stations: audius.rs, stations.rs; and its first song made
# ready to play, once: ahead.rs)
asked=$(grep -vcE "mzstatic|googleusercontent|ytimg|get_search_suggestions|lrclib.net|music.163.com|lyrics.kugou.com|raw.githubusercontent.com|radio-browser.info|api.audius.co/v1/tracks/search|visitor_id|/player |googlevideo" "$T/net.log")
[ "$asked" = 2 ] || { echo "FAILED: a search asked the catalogues $asked times, not 2"; cat "$T/net.log"; exit 1; }
[ "$(grep -c '/player ' "$T/net.log")" = 1 ] && [ "$(grep -c 'googlevideo' "$T/net.log")" = 1 ] || { echo "FAILED: the first song found wasn't made ready, or not once"; cat "$T/net.log"; exit 1; }
# a misspelling: nothing by that name, YouTube Music says what was meant, and that is searched (its songs shown at once;
# Crystal Clear (Acoustic), another take, a song of its own since 19 Dec)
go "search,type:cristal cleer,look,look,look,look,look" 4.5 'top song Crystal Clear | uploads 1 | stat 12 songs | showing results for “crystal clear” | full songs'
# no source answers: said as a connection's fault, not a spelling's
go "search,type:nointernet,look,look,look,look,look,look,look" 5 "stat Couldn't reach search: check your internet."
# a found song pressed: its sound asked for and played in full — Opus, a megabyte at a time through the app's own
# door, the engine reading the tune's own 100 seconds from it
go "search,type:crystal,look,look,look,result:0,look,look,look,look,look,look" 6 'stream Crystal Clear | vid00001001 | itag 251 | audio/webm; codecs="opus" | 215 s' \
    'status ◆ full song | from Some(Search)' '/ 100.0 | qi 0 of'
# an upload that's gone, and one behind an age check (never passed, asked once), no other upload of either: said so and
# tried again by itself — never a clip of the song in its place (the user's word, 28 Dec)
rm -f "$T/net.log"
go "search,type:paper moons,look,look,look,result:0,look,look,look,look,look,look,look,look,look,look" 7.5 "failed Paper Moons | couldn't load it" "status ◌ it wouldn't load: trying again in 10 s"
grep -q 'itunes.apple.com/preview' "$T/net.log" && { echo "FAILED: a clip of a song was asked for"; exit 1; }
rm -f "$T/net.log"
go "search,type:harbour lights,look,look,look,result:0,look,look,look,look,look,look,look,look" 6.5 "failed Harbour Lights | couldn't load it"
sed -i '/\/player /{/agegate/!d}' "$T/net.log" # (Autoplay's next song, found ahead meanwhile as the app finds it — ahead.rs: another upload's questions)
asked=$(grep -c "/player" "$T/net.log")
[ "$asked" = 2 ] || { echo "FAILED: an age-checked upload was asked for $asked times, not 2 (each of the two ways, no new visitor: none passes an age check)"; cat "$T/net.log"; exit 1; }
# each part's own runs (tests/smoke-<part>.sh, read in here: they use go, $T, $NET and the stand-in started above)
for f in tests/smoke-${ONLY:-*}.sh; do [ -f "$f" ] && . "$f"; done
# a flag that isn't one opens nothing
"$EXE" --no-such-flag; [ $? = 2 ] || { echo "FAILED: a flag that isn't one opened the app"; exit 1; }
echo "the library, home, Settings, the stage's views, the mood menu, its backgrounds and their quality, the timeline's looks, Search, a found song played: all as expected"
