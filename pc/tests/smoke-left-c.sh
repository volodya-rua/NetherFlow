# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The leftovers' runs (left-c: the lyrics' stage, the artist's and the library's pages, a song's options, the lyric
# sources, Import), read in by smoke.sh: they use its go, $T, $NET and the stand-in it started.
# An album of YouTube Music's (Explore's): Save album keeps it as itself in Library › Albums; opened again from there, its
# page over Explore — Back goes back to the library (Esc: home at once) —; pressed again there, it's out of the library
go "explore,look,look,xalbum:1,look,look,xsave,look,library,look,xkept:0,look,look,back,look" 7.5 \
    'said Crystal Clear: saved to your Library' 'albums saved ["yt Crystal Clear"]' 'explore list Crystal Clear | Album | songs 11'
grep "^   page " "$T/log" | tail -n 1 | grep -qF "page Some(Library)" || { echo "FAILED: Back from a saved album didn't go back to the library"; exit 1; }
go "library,xkept:0,look,look,xsave,look" 4 'explore list Crystal Clear | Album | songs 11' 'said Crystal Clear: out of your Library'
# The lyrics' stage, into the chorus: the song map's rows moving (the one left dimming and shrinking, the chorus growing,
# its dots fading in) and the new line's words blurred as they come in — drawn on, nothing falls over
go "find:crystal,look,look,look,result:0,look,look,look,look,seek:0.205,look,look,look" 6.5 'line 3 "Nothing here will ever be the same" | shows lines' 'line 4 "Crystal clear, crystal clear" | shows lines'
# The rows' lyrics marks (the page's .lyb), an album's songs looked up as they show: Lyrics (timed lines, or word timing
# elsewhere), Unsynced lyrics (plain words only), No lyrics (none anywhere) — a song a search showed by its upload first
# keeps the mark it was given then, under that upload's id: not asked again (lyrics.rs, lyrics_mark)
go "search,type:testers,look,look,look,look,artist:0,look,look,album:0,look,look,look,look,look" 7 \
    '   lyrics marks '
for m in '1001 synced' '1002 plain' '1003 plain' '1004 none' '1005 synced'; do
    grep '^   lyrics marks ' "$T/log" | tail -n 1 | grep -qE "(marks|[|]) (yt:vid0000)?$m" || { echo "FAILED, run $n: a row's lyrics mark isn't \"$m\""; grep '^   lyrics marks ' "$T/log" | tail -n 1; exit 1; }
done
# …the open database saying no (lrc-no beside the port file): one that says when to come back is asked by three rows, by no
# other before that, and every mark comes then by itself; one that gives an error page, by three in all, twice each
refused=$(grep -c 'lrclib\.net' "$T/net.log")
echo "429 5" > "$T/lrc-no"
(for i in $(seq 1 100); do [ "$(grep -c 'lrclib\.net' "$T/net.log")" -gt "$refused" ] && break; sleep 0.1; done; sleep 1.5; grep -c 'lrclib\.net' "$T/net.log" > "$T/lrc-asked"; rm -f "$T/lrc-no") &
go "search,type:testers,look,look,look,look,look,look,look,look,look,look,look,look,look,look,rest:4,look,look,look" 7 '   lyrics marks '
[ $(($(cat "$T/lrc-asked") - refused)) -le 3 ] || { echo "FAILED, run $n: lrclib.net, which said no, was asked $(($(cat "$T/lrc-asked") - refused)) times"; exit 1; }
for m in '1001 synced' '1003 plain' '1004 none'; do
    grep '^   lyrics marks ' "$T/log" | tail -n 1 | grep -qE "(marks|[|]) (yt:vid0000)?$m" || { echo "FAILED, run $n: a row's mark isn't \"$m\" once lrclib.net answers again"; grep '^   lyrics marks ' "$T/log" | tail -n 1; exit 1; }
done
refused=$(grep -c 'lrclib\.net' "$T/net.log")
echo 503 > "$T/lrc-no"
go "search,type:testers,look,look,look,look,look,look,look,look,look,look" 5
[ $(($(grep -c 'lrclib\.net' "$T/net.log") - refused)) -le 6 ] || { echo "FAILED, run $n: lrclib.net, which gives an error page, was asked $(($(grep -c 'lrclib\.net' "$T/net.log") - refused)) times"; exit 1; }
# …and one whose error page says when to come back: once each
refused=$(grep -c 'lrclib\.net' "$T/net.log")
echo "503 600" > "$T/lrc-no"
go "search,type:testers,look,look,look,look,look,look,look,look,look,look" 5
[ $(($(grep -c 'lrclib\.net' "$T/net.log") - refused)) -le 3 ] || { echo "FAILED, run $n: lrclib.net, whose error page said when to come back, was asked $(($(grep -c 'lrclib\.net' "$T/net.log") - refused)) times"; exit 1; }
# …and "too many requests", with no word of when to come back: a song pressed asks it once, and not again by itself
refused=$(grep -c 'lrclib\.net' "$T/net.log")
echo 429 > "$T/lrc-no"
go "search,type:testers,look,look,look,result:0,look,look,rest:9,look" 14
grep -q '^play ' "$T/log" && [ "$(grep -c 'lrclib\.net' "$T/net.log")" -gt "$refused" ] && [ $(($(grep -c 'lrclib\.net' "$T/net.log") - refused)) -le 4 ] || { echo "FAILED, run $n: lrclib.net, which said no, was asked $(($(grep -c 'lrclib\.net' "$T/net.log") - refused)) times for three rows and a song"; exit 1; }
# …a stray one, or two: every mark comes at once all the same; and a word-timing site saying no holds no Unsynced lyrics up
echo '503 first 2' > "$T/lrc-no"
go "search,type:testers,look,look,look,look,look,look,look,look,look,look,look,look" 6 '   lyrics marks '
for m in '1001 synced' '1003 plain' '1004 none'; do
    grep '^   lyrics marks ' "$T/log" | tail -n 1 | grep -qE "(marks|[|]) (yt:vid0000)?$m" || { echo "FAILED, run $n: a row's mark isn't \"$m\" after two stray error pages"; grep '^   lyrics marks ' "$T/log" | tail -n 1; exit 1; }
done
rm -f "$T/lrc-no"
echo 1 > "$T/163-no"
go "search,type:testers,look,look,look,look,look,look,look,look,look,look" 5 '   lyrics marks '
for m in '1001 synced' '1003 plain'; do
    grep '^   lyrics marks ' "$T/log" | tail -n 1 | grep -qE "(marks|[|]) (yt:vid0000)?$m" || { echo "FAILED, run $n: a row's mark isn't \"$m\" while a word-timing site says no"; grep '^   lyrics marks ' "$T/log" | tail -n 1; exit 1; }
done
rm -f "$T/163-no"
# …and one that doesn't take one song's question (400: a song over an hour long): every other mark comes at once all the same
printf '400 crystal clear' > "$T/lrc-no"
go "search,type:testers,look,look,look,look,look,look,look,look,look,look" 5 '   lyrics marks '
for m in '1001 synced' '1003 plain' '1004 none'; do
    grep '^   lyrics marks ' "$T/log" | tail -n 1 | grep -qE "(marks|[|]) (yt:vid0000)?$m" || { echo "FAILED, run $n: a row's mark isn't \"$m\" with one song's question refused"; grep '^   lyrics marks ' "$T/log" | tail -n 1; exit 1; }
done
rm -f "$T/lrc-no"
# … on a phone too: its own screens (Kotlin's) say which rows are in sight, by their ⋯'s words (read here from its page
# first), and are told by the songs' ids
tags_phone() { # tags_phone <presses> <seconds>
    n=$((n + 1))
    rm -f "$T/log"
    NETHERFLOW_KOTLIN=1 NETHERFLOW_PHONE=2.625 timeout 180 "$EXE" --offscreen --mute --demo --size 412x915 --profile "$T/p" --log "$T/log" $NET --do "$1" --quit "$2" \
        || { echo "FAILED, run $n: the app stopped answering or fell over ($1)"; exit 1; }
}
tags_phone "phone:tab:search,phone:find:=testers,look,look,look,look,look" 5
rows=$(grep -a '^phone page ' "$T/log" | tail -n 1 | grep -o '"menu":"[^"]*"' | cut -d'"' -f4 | tr '\n' ' ')
tags_phone "phone:tab:search,phone:find:=testers,look,look,look,look,look,phone:rows>$rows,look,look,look,look,look,look" 7.5
for m in '"1001":"synced"' '"1003":"plain"' '"1004":"none"'; do
    grep -a '^phone marks ' "$T/log" | tail -n 1 | grep -qF "$m" || { echo "FAILED, run $n: a phone's rows weren't told $m"; grep -a '^phone marks ' "$T/log" | tail -n 3; exit 1; }
done
echo "ok $n: a phone's lyrics tags"
# Imported playlists kept in sync (in a profile of their own): a list imported, then — a day on, as its record is made to
# say, two of its songs new in it since (out of what was read then, and of the playlist) and one taken out here — read
# again by the pass that looks after imported lists: the two added, said so, the one taken out stays out. As imported
# (Settings): never read again
LEFTC_T=$T
T=$LEFTC_T/left-c
mkdir -p "$T"
day_on() {
    python - "$T/p/store.json" <<'EOF'
import json, sys
f = sys.argv[1]
s = json.load(open(f, encoding="utf-8"))
for r in s["netherflow.bridge.lists"].values():
    r["synced"] = 0
    r["seen"] = r["seen"][:-2]
for p in s["netherflow.library"]["playlists"]:
    p["tracks"] = p["tracks"][1:-2]
json.dump(s, open(f, "w", encoding="utf-8"))
EOF
}
go "import:https://open.spotify.com/playlist/roadsongs0000000000000,look,look,look,look" 3.5 'bridge said Road songs: 30 of 30 songs are in'
day_on
go "importauto,look,look,look,look,look" 3.5 'bridge said Road songs: 2 new songs added' 'lists ["Road songs (29)"]'
day_on
go "set:Imported playlists=As imported,importauto,look,look,look" 2.5 'lists ["Road songs (26)"]'
! grep -q "bridge said Road songs" "$T/log" || { echo "FAILED: an imported list was read again with Settings' Imported playlists at As imported"; exit 1; }
T=$LEFTC_T
