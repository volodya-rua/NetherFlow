# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Road trip and Drive mode (trip.rs) ----------
# Read in by smoke.sh: its $EXE, $T, $NET, n and the stand-in for the internet. In a profile of its own (tr), so the runs
# before and after find theirs as they were.
# tr_go <presses> <seconds> <what the log must say>…
tr_go() {
    local acts="$1" secs="$2"
    shift 2
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/tr" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|play|trip|   page|   status|   saved|   trip|   drive)" "$T/log" | tail -n 60; exit 1; }
    done
    [ ${#acts} -gt 160 ] && acts="${acts:0:157}..."
    echo "ok $n: $acts"
}
# (the last line of the log that has these words)
tr_last() { grep -F -- "$1" "$T/log" | tail -n 1; }
net_was="$NET"

# three songs liked from Search's results; Liked songs' Road trip pressed: its menu by the button — Esc shuts it;
# pressed again, "Just this list": a playlist of its own ("Road trip · Liked songs"), its songs saved for offline
# (saved.rs), how long it is said, its page opened
tr_go "search,type:crystal,look,look,look,result:0,like,result:1,like,result:2,like,liked,look,click:967:257,look,key:Escape,look,click:967:257,look,click:837:308,look,look,look,look" 11 \
    'trip menu Liked songs | 3 songs | by 967,257' 'trip said Road trip: 3 songs, 9 min, downloading. In the car, play "Road trip · Liked songs"' \
    'lists ["Road trip · Liked songs (3)"]' 'page Some(Playlist('
sed -n '/^do key:Escape/,/^do click/p' "$T/log" | grep -q "   trip menu" && { echo "FAILED, run $n: Esc left the Road trip menu open"; exit 1; }
# "This list + 1 hour like it": looked for first (said), then the list and the songs like it from the stand-in's
# radios — the same playlist filled again, an hour and more of it, on its way to this device
# (all three songs' radios: the uploads they were saved from are remembered since the run before)
tr_go "liked,look,click:967:257,look,click:837:348,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look" 9.5 \
    'trip said Road trip: finding an hour of songs like Liked songs…' 'trip said Road trip: 20 songs, 1 h 13 min, downloading. In the car, play "Road trip · Liked songs"' \
    'lists ["Road trip · Liked songs (20)"]'
# a little later (started again, what was still to come carried on): all of it on this device — the song whose only
# upload is the stand-in's official video too, now that its id has a real one's eleven letters (the mv part's)
tr_go "liked,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look" 9 '   saved 20 | '
case "$(tr_last "   saved")" in *"| downloading 0 | queued 0 | waiting 0"*) ;; *) echo "FAILED, run $n: the road trip's songs weren't all saved: $(tr_last "   saved")"; exit 1 ;; esac
# started again with NO internet at all: the road trip's page — a song of the list's own and one found like it play
# from their files on this device
NET=""
tr_go "list:0,look,row:0,look,look,look,row:5,look,look,look,look" 6.5 'page Some(Playlist(' 'status ◆ saved on this device | from Some(Playlist('
[ "$(grep -c '^play ' "$T/log")" = 2 ] && tr_last "   status" | grep -q "◆ saved on this device" || { echo "FAILED, run $n: the road trip's songs didn't both play from this device"; grep -E "^(play|   status)" "$T/log" | tail -n 6; exit 1; }
# (still no internet) Liked songs' Road trip pressed by name (its menu at the window's top middle), "+ 1 hour": nobody
# answers — said so — and the list alone is the road trip, made again: three songs
tr_go "liked,look,trip,look,tripgo:1,look,look,look,look" 5 'trip menu Liked songs | 3 songs | by 640,120' \
    'trip said Road trip: finding an hour of songs like Liked songs…' "trip said YouTube Music didn't answer: Liked songs alone, for now" \
    'trip said Road trip: 3 songs, 9 min, downloading. In the car, play "Road trip · Liked songs"' 'lists ["Road trip · Liked songs (3)"]'
NET="$net_was"
# from a list that isn't the library's own: Explore's first chart, "Just this list" — its 31 songs, two hours of them
tr_go "explore,look,look,xchart:0,look,look,look,click:878:257,look,click:748:308,look,look,look" 7 \
    'trip menu Top 100 Songs | 31 songs | by 878,257' 'trip said Road trip: 31 songs, 2 h 0 min, downloading. In the car, play "Road trip · Top 100 Songs"' \
    '"Road trip · Top 100 Songs (31)"' 'page Some(Playlist('
# a song with nowhere to stream from (the stand-in's Paper Moons: its only upload is gone — it plays as its 30-second
# preview, which isn't saved) liked beside one that streams, in a profile of their own; "Just this list": both in the
# road trip's playlist, the one saved and the other not, said once the downloads are over as the page says it, nothing
# left waiting for it, and the list's button still offering it
rm -rf "$T/tr"
tr_go "find:paper moons,look,look,look,result:0,like,find:crystal,look,look,look,result:0,like,liked,look,click:967:257,look,click:837:308,look,look,look,look,look,look,look,look" 11.5 \
    'trip said Road trip: 2 songs, 7 min, downloading. In the car, play "Road trip · Liked songs"' 'lists ["Road trip · Liked songs (2)"]' 'page Some(Playlist(' \
    "said Saved 1 songs for offline | 1 couldn't be saved (Video unavailable)" '| button Download 1 more'
case "$(tr_last "   saved")" in "   saved 1 | "*"| downloading 0 | queued 0 | waiting 0 | button Download 1 more") ;; *) echo "FAILED, run $n: the song with nowhere to stream from wasn't left as it should be: $(tr_last "   saved")"; exit 1 ;; esac

# ---------- Drive mode ----------
rm -rf "$T/tr"
# (what Drive mode showed after each press from Start on: the song, playing or not, liked or not; "shut" once it's gone)
tr_trail() {
    awk '/^do / { if ($2 == "look") next; if (want) print want " => shut"; want = $2; next }
         want && /^   drive / { sub(/^   drive /, ""); split($0, f, / \| /); print want " => " f[1] " | " f[6] " | " f[5]; want = "" }
         END { if (want) print want " => shut" }' "$T/log" | sed -n '/^set:Drive/,$p'
}
# Settings › Drive mode › Start: over everything, the song and what's next; its play button pauses and plays, next and
# previous, the skips (10 s each way), Like; Speak — no voice pack here: the voice's question opens over it, and Esc
# shuts the question alone; a swipe left is the next song, right the one before; Space, → and ← do as the buttons,
# and the app's other keys are kept from it (M changes no mood); Exit — the mood menu after it: Auto, as it was
tr_go "settings,look,set:Drive mode=Start,look,click:640:601,look,click:640:601,look,click:859:601,look,click:421:601,look,click:841:746,look,click:439:746,look,click:569:746,look,click:705:746,look,key:Escape,look,drag:900:214:600:214,look,drag:600:214:900:214,look,key:Space,look,key:Space,look,key:ArrowRight,look,key:ArrowLeft,look,key:m,look,click:1039:49,look,moods,look" 18 \
    'up next नया गीत | liked false | playing true | line - | clock ' 'moods 4 rows | mood Auto now Cover'
want="set:Drive => Crystal clear | playing true | liked false
click:640:601 => Crystal clear | playing false | liked false
click:640:601 => Crystal clear | playing true | liked false
click:859:601 => नया गीत | playing true | liked false
click:421:601 => Crystal clear | playing true | liked false
click:841:746 => Crystal clear | playing true | liked false
click:439:746 => Crystal clear | playing true | liked false
click:569:746 => Crystal clear | playing true | liked true
click:705:746 => Crystal clear | playing true | liked true
key:Escape => Crystal clear | playing true | liked true
drag:900:214:600:214 => नया गीत | playing true | liked false
drag:600:214:900:214 => Crystal clear | playing true | liked true
key:Space => Crystal clear | playing false | liked true
key:Space => Crystal clear | playing true | liked true
key:ArrowRight => नया गीत | playing true | liked false
key:ArrowLeft => Crystal clear | playing true | liked true
key:m => Crystal clear | playing true | liked true
click:1039:49 => shut
moods => shut"
[ "$(tr_trail)" = "$want" ] || { echo "FAILED, run $n: Drive mode's presses didn't do what they say"; diff <(echo "$want") <(tr_trail); exit 1; }
sed -n '/^do click:705:746/,/^do key:Escape/p' "$T/log" | grep -q "^   voice .* | ask Offer | " &&
    sed -n '/^do key:Escape/,/^do drag/p' "$T/log" | grep -q "^   voice .* | ask - | " ||
    { echo "FAILED, run $n: Speak's question didn't open over Drive mode, or Esc didn't shut it"; grep -E "^(do [^l]|   voice)" "$T/log" | sed -n '/705:746/,+5p'; exit 1; }
# (the skips: ten seconds on, then back)
sed -n '/^do click:841:746/,/^do click:439:746/p' "$T/log" | grep -m1 "^   drive" | grep -qE " \| 00:1[0-3] −" &&
    sed -n '/^do click:439:746/,/^do click:569:746/p' "$T/log" | grep -m1 "^   drive" | grep -qE " \| 00:0[0-3] −" ||
    { echo "FAILED, run $n: Drive mode's skips didn't skip 10 s"; grep -E "^(do click|   drive)" "$T/log" | sed -n '/841:746/,+4p'; exit 1; }
# over a library page: Esc shuts Drive mode, and only it — the page stays
tr_go "library,look,set:Drive mode=Start,look,key:Escape,look,look" 4 'page Some(Library)'
[ "$(tr_trail)" = "set:Drive => Crystal clear | playing true | liked true
key:Escape => shut" ] && tr_last "   page" | grep -q "page Some(Library)" || { echo "FAILED, run $n: Esc didn't shut Drive mode alone"; tr_trail; tr_last "   page"; exit 1; }
rm -rf "$T/tr"
