# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the left-k part: the last small leftovers — Save for offline's question (With lyrics / Without lyrics), a
# name box that has the keys from the frame it opens, the player's "from" beside a saved song's status, and Drive mode's
# line Romanized in the lyrics font's faces.
# Read in by smoke.sh: its $EXE, $T, $NET, n and the stand-in for the internet. Each run in a profile of its own (lk_go),
# so the runs before and after find theirs as they were.

# lk_go <profile> <presses> <seconds> <what the log must say>…: as go, in $T/<profile>, the window lk_size big
lk_size=1280x800
lk_go() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size "$lk_size" --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|play|   page|   status|   saved|   lyrics status|   blend|   drive)" "$T/log" | tail -n 40; exit 1; }
    done
    [ ${#acts} -gt 160 ] && acts="${acts:0:157}..."
    echo "ok $n: $acts"
}
lk_net="$NET"

# ---------- Save for offline: the page's question ----------
# a found song's options (the bar's ⋯) › Save for offline: the question opens by the button, the options' Back first in
# it — Back: the options again; Save for offline again, Esc: shut, nothing saved
lk_go lk-q "search,type:crystal,look,look,look,result:0,look,look,click:870:731,look,click:700:483,look,click:700:510,look,click:700:483,look,key:Escape,look,look" 9 \
    'saved ask 1 songs | by 866,732 | back true'
lk_back=$(sed -n '/^do click:700:510/,/^do click:700:483/p' "$T/log")
grep -q '| menu true |' <<<"$lk_back" && ! grep -q '   saved ask' <<<"$lk_back" || { echo "FAILED, run $n: Back didn't go back to the song's options"; exit 1; }
sed -n '/^do key:Escape/,$p' "$T/log" | grep -qE '   saved (ask|[0-9])' && { echo "FAILED, run $n: Esc didn't shut the question, or something was saved"; exit 1; }
# Without lyrics: the music and its cover, no lyrics kept with it (the page's "Music and cover only.")
lk_go lk-q "search,type:crystal,look,look,look,result:0,look,look,click:870:731,look,click:700:483,look,click:700:652,look,look,look,look,look,look" 8.5 \
    'said Saved for offline: Crystal Clear' 'saved 1 | Crystal Clear whole'
[ -s "$T/lk-q/saved/1001.webm" ] && [ -s "$T/lk-q/saved/1001.cover" ] && [ ! -e "$T/lk-q/saved/1001.lyrics" ] || { echo "FAILED, run $n: saved without lyrics, but not as the music and cover alone"; ls -la "$T/lk-q/saved"; exit 1; }
# (started again with NO internet) played from Downloads: its lyrics weren't saved — said so, as the page's playSaved
NET=""
lk_go lk-q "saved,look,row:0,look,look,look,look" 4.5 "lyrics status ◆ saved on this device | lyrics weren't saved"
NET="$lk_net"
# Liked songs' Download all: the question under the button (no Back: it's no menu's), With lyrics — the songs saved, the
# lyrics with them (the one that has any: Crystal Clear)
lk_go lk-a "search,type:crystal,look,look,look,result:0,like,result:1,like,liked,look,click:805:257,look,click:700:308,look,look,look,look,look,look,look" 9.5 \
    'saved ask 2 songs | by 805,257 | back false' 'said Saved 2 songs for offline' ' | button All downloaded'
[ -s "$T/lk-a/saved/1001.lyrics" ] && [ -s "$T/lk-a/saved/1100.webm" ] || { echo "FAILED, run $n: Download all's With lyrics didn't keep the lyrics with the songs"; ls -la "$T/lk-a/saved"; exit 1; }

# ---------- a name box: the keys are its own from the frame it opens ----------
# (clicktype: a press, and the words typed the very next frame — before, they were lost: the box asked for the keys only
# once it had been drawn) the library's New playlist; a playlist's Rename (its name selected: the words replace it);
# Explore's Mix with a friend, once five songs are liked
lk_go lk-n "library,look,clicktype:470:720:Sunday morning,key:Enter,look" 3.5 'lists ["Sunday morning (0)"]' 'page Some(Playlist('
lk_go lk-n "list:0,look,clicktype:735:259:Monday,key:Enter,look" 3.5 'lists ["Monday (0)"]'
lk_go lk-n "like,next,like,next,like,next,like,next,like,explore,look,clicktype:938:416:Ana,look,look" 7 'blend asking "Ana"'

# ---------- Drive mode's line: Romanized when that's on ----------
# Crystal Morning (Korean timed by the word, tests/standin_roman.py) under way, Settings › Drive mode › Start: its line in
# Latin letters, as the page's lyrDisp shows it; Romanize lyrics Off: as it's written
lk_go lk-d "set:Romanize lyrics=On,find:crystal morning,look,look,look,result:0,look,look,look,look,look,look,look,seek:0.18,look,set:Drive mode=Start,look,look" 8.5 \
    '| line Love you saranghae |'
lk_go lk-d "set:Romanize lyrics=Off,find:crystal morning,look,look,look,result:0,look,look,look,look,look,look,look,seek:0.18,look,set:Drive mode=Start,look,look" 8.5 \
    '| line Love you 사랑해 |'

# ---------- the player's "from" for a road trip's songs ----------
# Liked songs' Road trip, Just this list: a song of "Road trip · Liked songs" played from its page — from its file on this
# device, its status long —; the "from" still has its share of the row, as the page's: pressed, the road trip's page
lk_size=1600x1000
lk_go lk-f "search,type:crystal,look,look,look,result:0,like,result:1,like,result:2,like,liked,look,trip,look,tripgo:0,look,look,look,look,look,look,row:0,look,look,look,look,click:700:957,look,look" 13 \
    'lists ["Road trip · Liked songs (3)"]' 'status ◆ saved on this device' 'from Some(Playlist('
sed -n '/^do click:700:957/,$p' "$T/log" | grep -q '   page Some(Playlist(' || { echo "FAILED, run $n: the road trip's \"from\" wasn't there to press"; grep -E "^(do|   page|   status)" "$T/log" | tail -n 12; exit 1; }
lk_size=1280x800
