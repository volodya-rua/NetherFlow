# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the current app's library taken over (takeover.rs; read in by smoke.sh: go, $T, $NET, $EXE and the
# stand-in for the internet are its). The current app's storage here is never the person's: tests/current_app.py writes
# a stand-in from known data — Chromium's LevelDB under localStorage and IndexedDB, Blink's values, the files beside
# them — into $T, and --current-app points the app at it (without it, a test run looks nowhere).

# ggo <profile> <stand-in, or ""> <presses> <seconds> <what the log must say>…: as go, in a profile of its own ($T/<profile>)
# (DEMO= ggo …: not as a demo — the last song kept comes back, as it does for the person)
ggo() {
    local prof="$1" at="$2" acts="$3" secs="$4"
    shift 4
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute ${DEMO---demo} --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET ${at:+--current-app "$T/$at"} --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; tail -n 40 "$T/log"; exit 1; }
    done
    echo "ok $n: $acts"
}
# what came, against the stand-in's known data (every field this app keeps)
gcheck() {
    python -I tests/current_app.py check "$T/$1" "$2" || { echo "FAILED, run $n: what came over isn't what the current app had ($2)"; exit 1; }
}
for v in whole electron-newer no-idb no-lib vol-zero; do
    python -I tests/current_app.py make "$T/ca-$v" "$v" || { echo "FAILED: the current app's stand-in ($v) wasn't made"; exit 1; }
done

# no current app (a test run without --current-app looks nowhere): no question, and Settings has no row for it
ggo g-none "" "look,settings,look" 2.5 'settings 27 rows'
! grep -q 'takeover' "$T/log" || { echo "FAILED, run $n: the current app looked for in a test run"; grep takeover "$T/log" | head -3; exit 1; }
# found, and this library empty: asked by itself; Esc is Not now, and that's kept
ggo g-no ca-whole "look,key:Escape,look" 2.5 '   takeover asking | found 1 | busy false | asked by itself' '   takeover - | found 1 | busy false | not now'
grep -qF '"netherflow.takeover":"no"' "$T/g-no/store.json" || { echo "FAILED, run $n: Not now wasn't kept"; exit 1; }
# (started again: not asked again; Settings has its row — Classic's 15, and Your other NetherFlow)
ggo g-no ca-whole "look,settings,look" 2.5 'settings 28 rows' '   takeover - | found 1 | busy false | -'
! grep -q 'takeover asking' "$T/log" || { echo "FAILED, run $n: asked again after Not now"; exit 1; }
# (then brought over from Settings: Not now wasn't a bringing over — the settings both have come too, as they would have)
ggo g-no ca-whole "look,set:Your other NetherFlow=Bring over,look,takeover:yes,look,look,look" 4.5 '   takeover asking | found 1 | busy false | asked' '| settings 31 | notes 0 |'
gcheck g-no whole
# Bring it over pressed: the library, playlists (their songs in order, their links), albums, history, stats, follows,
# Autoplay's memory, the uploads found, the settings both have (the theme, Extreme lyrics' and Sing's voice level among
# them), each song's lyrics timed by listening, saved songs whose files are there — the stand-in's known data, every
# field; the settings in force at once (Settings' rows; the mood; Extreme lyrics' look) — its Theme Glass, taken out at
# the user's word (14 Dec), NetherFlow's own look and its background here; what came, and what couldn't, said
ggo g-y ca-whole "look,click:815:484,look,look,look,look,settings,look,moods,look" 5.5 \
    'takeover done | liked 1505 | lists 5 | albums 2 | recent 3 | terms 3 | artists 2 | pods 1 | books 1 | lives 1 | saved 2 | lost 1 | settings 31 | notes 0 | from ' '| dl 1 | stats true | joined 1 | pics 1' \
    "   takeover said | found 1 | busy false | Your library is here: From your other NetherFlow: 1505 liked songs, 5 playlists, 2 albums, 3 songs played lately, your stats, 3 searches, 2 artists followed, 1 podcast, 1 audiobook, 1 concert, 2 saved songs, 1 song still to save and 31 settings. 1 saved song couldn't come: its file wasn't found (Crystal Garden). Your background picture didn't come over: add it in the mood menu." \
    '   collab "Mixed with Ana" c0ffee12ab ' \
    'settings 63 rows | size 100% | zoom 1 | jump 15 | folders true | show Cover | beat Flame' 'mood Ember now Ember | bgbeat false | bg Smoke' \
    '| look Slam |'
gcheck g-y whole
grep -qF '"netherflow.voice":"35"' "$T/g-y/store.json" && grep -qF '"netherflow.lt.crystal clear|the testers":[2,5.5,9,12.5]' "$T/g-y/store.json" ||
    { echo "FAILED, run $n: Sing's voice level, or a song's lyrics timed by listening, didn't come"; exit 1; }
# (started again, not as a demo) the last song there is the last song here: its list, where it was picked from, its
# shuffle's go round carried on — Next plays the one song of it not heard yet
DEMO= ggo g-y ca-whole "look,next,look" 3 'do look -> Filler 3007: Glass harbour | playing false |' '| qi 3 of 5 |' '| from Some(Playlist("pA"))' 'do next -> Filler 3003: Café au lait |'
# (started again) a saved song brought over plays from this device: its own file, its own 100 seconds
ggo g-y ca-whole "saved,look,row:0,look,look,look" 4 'status ◆ saved on this device | from Some(Saved)' '/ 100.0 | qi 0 of 2'
# two builds' storage: the one used last is read (Electron's here, after the shell's)
ggo g-el ca-electron-newer "look,takeover:yes,look,look,look" 3.5 '   takeover said | found 2 | busy false | Your library is here: From your other NetherFlow: 1 liked song, 1 playlist, your stats, 1 search,'
gcheck g-el electron-newer
# its volume at nothing (the user's: this app started silent after it): not taken — this app's own stays, the 100 %
# it starts at; any other volume comes (the whole stand-in's 0.6, gcheck)
ggo g-v0 ca-vol-zero "look,takeover:yes,look,look,look" 3.5 'takeover done | liked 1505 |'
[ "$(grep '^   keys focus' "$T/log" | tail -n 1 | grep -o '| vol [0-9.]* |')" = '| vol 1.00 |' ] || { echo "FAILED, run $n: a volume of nothing taken over: $(grep '^   keys focus' "$T/log" | tail -n 1)"; exit 1; }
gcheck g-v0 vol-zero
# no IndexedDB (gone, or kept another way): the library's copy in localStorage — over 32 KiB, a record in pieces
# across the log's blocks —, and the saved songs said to be unreadable
ggo g-ls ca-no-idb "look,takeover:yes,look,look,look" 3.5 'takeover done | liked 252 | lists 1 | albums 0 | recent 3 |' 'saved 0 | lost 0 | settings 31 | notes 1' "Its saved songs couldn't be read (not there)."
gcheck g-ls no-idb
# a library here already (from trying this app): asked by itself all the same, once — and Settings › Your other NetherFlow:
# what's here kept first (its songs, its settings), the page's added after, none twice
python -I tests/current_app.py mine "$T/g-m"
ggo g-m ca-whole "look,set:Your other NetherFlow=Bring over,look,takeover:yes,look,look,look" 4.5 '   takeover asking | found 1 | busy false | asked by itself' \
    'takeover done | liked 1504 | lists 5 | albums 2 | recent 3 | terms 3 | artists 1 |' 'saved 2 | lost 1 | settings 29 | notes 0'
gcheck g-m mine
# (and again: nothing new — and nothing twice; a song still to save there, still waiting here, not twice either)
ggo g-m ca-whole "look,set:Your other NetherFlow=Bring over,look,takeover:yes,look,look,look" 4.5 '| dl 0 | stats false | joined 0 | pics 1' \
    "   takeover said | found 1 | busy false | Nothing new to bring over: 1 saved song couldn't come: its file wasn't found (Crystal Garden). Your background picture didn't come over: add it in the mood menu."
! grep -q 'here already' "$T/log" || { echo "FAILED, run $n: everything said to be here, a saved song's file gone"; exit 1; }
gcheck g-m mine
# the library itself unreadable (its file gone, no copy in localStorage): what could come comes, it's said that the
# library couldn't, and it isn't kept as brought over — asked by itself again at the next start
ggo g-nl ca-no-lib "look,takeover:yes,look,look,look" 3.5 'takeover done | liked 0 | lists 0 | albums 0 |' '| notes 1 |' \
    "   takeover said | found 1 | busy false | It couldn't all be brought over: " "Its library couldn't be read."
! grep -qF '"netherflow.takeover"' "$T/g-nl/store.json" || { echo "FAILED, run $n: kept as brought over, its library unread"; exit 1; }
ggo g-nl ca-no-lib "look,look" 2.5 '   takeover asking | found 1 | busy false | asked by itself'
# the drive the saved songs go to nearly full: the newest that fit come, the rest said; its last 2 GiB never filled
export NETHERFLOW_FREE_BYTES=$((2147483648 + 1220067 + 44))  # (room for the newest saved song and its cover, no more)
ggo g-nf ca-whole "look,takeover:yes,look,look,look" 3.5 '| saved 1 | lost 1 |' '| nofit 1' \
    "1 saved song didn't fit: the disk is nearly full (Harbour Lights"
unset NETHERFLOW_FREE_BYTES
# a copy left by an app closed half-way through bringing it over: gone as the app starts, once it's an hour old (a
# newer one may be another app's, still busy)
mkdir -p "$T/g-sw/takeover-copy/1-0" "$T/g-sw/takeover-copy/2-0" && echo x > "$T/g-sw/takeover-copy/1-0/blob-1-1024" && echo x > "$T/g-sw/takeover-copy/2-0/blob-1-1024"
touch -d '2 hours ago' "$T/g-sw/takeover-copy/1-0"
ggo g-sw ca-whole "look" 2 '   takeover asking | found 1'
[ ! -e "$T/g-sw/takeover-copy/1-0" ] && [ -e "$T/g-sw/takeover-copy/2-0/blob-1-1024" ] || { echo "FAILED, run $n: an old copy wasn't swept, or a new one was"; ls -la "$T/g-sw/takeover-copy"; exit 1; }
