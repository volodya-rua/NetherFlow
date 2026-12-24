# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- what the click monkey and the layout sweep found (tests/monkey/), pressed through again ----------
# Read in by smoke.sh: it uses $EXE, $T, $NET and n from there.
# mgo <size> <presses> <seconds> <what the log must say>…: as go, at a window size of its own, in a profile of this part's
mgo() {
    local size="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -rf "$T/log" "$T/mk"
    timeout 180 "$EXE" --offscreen --mute --demo --size "$size" --profile "$T/mk" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; tail -n 60 "$T/log"; exit 1; }
    done
    echo "ok $n: $acts"
}
# a test run never brings its window onto the screen: full screen (F), filled and folded down (its own buttons) — said in
# its log, never done
mgo 1280x800 "key:F,look,full,look,click:1165:18,click:1211:18,look,look" 5 'window Full: not in a test run' 'window Max: not in a test run' 'window Min: not in a test run'
# a row's ⋯ half past the list's foot is pressed only where it's seen: a press just under the list opens no song's menu
# (6 px under it: egui gives a press within 5 px of a button to that button)
mgo 1280x800 "newlist:Road songs,addall:0,look,hover:640:600,wheel:-80,look,look,click:1190:788,look,look,look" 5.5 'page Some(Playlist('
! grep -q "menu true" "$T/log" || { echo "FAILED, run $n: a press under the list opened a song's menu"; exit 1; }
# the narrowest window (the mic shown: Search nearest the mood's button): the mood's button keeps clear of Search (a press
# there was the moods'), its long name shortened
mgo 900x560 "set:Mic button=On,set:Mood=Midnight Drive,stage,look,click:510:40,look,look,look" 4.4 'page Some(Search)'
! grep -q "panel Some(Moods)" "$T/log" || { echo "FAILED, run $n: a press on Search at 900 wide opened the moods"; exit 1; }
