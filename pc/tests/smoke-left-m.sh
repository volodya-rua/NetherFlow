# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The last leftovers' runs (left-m: an animated PNG that moves; a QR code photographed at a slant; Liked songs' covers
# got slowly ahead after Everything from Spotify, and what a list loading shows), read in by smoke.sh: they use its $T,
# $NET, $EXE and the stand-in it started (Apple's search: standin.py's; the Spotify album: standin_left_d.py's). Each run
# in a profile of its own (lmgo): what one keeps isn't seen by the others — but by the restart's.
LEFTM_T=$T
T=$LEFTM_T/left-m
mkdir -p "$T"
LM=$(cygpath -m "$PWD/tests" 2>/dev/null || echo "$PWD/tests")
NETLOG=$LEFTM_T/net.log # (each question the stand-in was asked: Apple's searches for a cover counted)

# lmgo <profile> <presses> <seconds> <what the log must say>…: as go, in a profile folder of its own ($T/<profile>)
lmgo() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; tail -n 40 "$T/log"; exit 1; }
    done
    echo "ok $n: $acts"
}
# looks <n>: n looks in a row (one every 0.4 s); asked: Apple's searches for a song's cover since the stand-in's log was
# last cleared
looks() { local s=look i; for ((i = 1; i < $1; i++)); do s="$s,look"; done; echo "$s"; }
asked() { grep -F '"entity": "song", "limit": "10"' "$NETLOG" 2>/dev/null | wc -l; }

# Your pictures: an animated PNG (5 frames, 0.05–0.3 s each, played twice — then its last frame for good, as a browser
# plays it) kept as itself, its frames shown in turn
lmgo apng "moods,set:Background=Pictures,look,pictures:$LM/pic-moving.png,$(looks 8)" 6 \
    'said Your picture added, kept on this device only' 'frames 5 of 12x8 plays 2 | frame'
shown=$(grep -o "frames 5 of 12x8 plays 2 | frame [0-9]*" "$T/log" | sort -u | wc -l)
[ "$shown" -ge 2 ] || { echo "FAILED, run $n: an animated PNG stood at one frame"; grep "^   pictures" "$T/log" | tail -n 5; exit 1; }
grep -o "plays 2 | frame [0-9]*" "$T/log" | tail -n 1 | grep -qx "plays 2 | frame 4" || { echo "FAILED, run $n: played twice, the animated PNG didn't stay on its last frame"; exit 1; }
[ -f "$T/apng/pictures/000001.png" ] || { echo "FAILED, run $n: the PNG wasn't kept as itself"; ls "$T/apng/pictures"; exit 1; }

# Scan a QR code: a photo of an album's code taken at a slant (the code a four-sided shape, not a square; the light
# uneven) — found and read as jsQR reads one, and imported
lmgo scan "importpage,scan,scanpic:$LM/pic-qr-slant.png,$(looks 8)" 6.5 \
    'scan opened https://open.spotify.com/album/roadalbum0000000000000' 'bridge said Crystal Clear: 11 of 11 songs are in'

# Everything from Spotify, liked songs only (made here as Spotify makes the download): 24 of them, none with a cover
# (Spotify's file has none) — 20 Apple has, 4 it hasn't; and 19 of them
python - "$T/spot" <<'EOF'
import json, os, sys, zipfile
d = sys.argv[1]
os.makedirs(d, exist_ok=True)
crystal = ["Garden", "Tide", "Morning", "Avenue", "Static", "Lantern", "Orchard", "Parade", "Window", "Summer", "Engine", "Letters", "Harbour", "Signal", "Meadow", "Carousel", "Lullaby", "Compass"]
by = [("Crystal Fen", "Crystal Fen"), ("Neon & the 808s", "Crystal Nights"), ("The Testers", "Crystal Clear")]
known = [("Crystal " + w, by[i % 3][0], by[i % 3][1]) for i, w in enumerate(crystal)] + [("Night Drive", "Neon & the 808s", "Night Drive"), ("Midnight Circuit", "Neon & the 808s", "Night Drive")]
unknown = [(w, "Nobody Known", "Nowhere") for w in ["A Song Nowhere", "Far Away Song", "Quiet Hours", "Paper Boats"]]
def zipped(name, songs):
    lib = {"tracks": [{"artist": a, "album": al, "track": t, "uri": "spotify:track:x%d" % i} for i, (t, a, al) in enumerate(songs)],
           "albums": [], "artists": [], "shows": [], "episodes": [], "bannedTracks": [], "other": []}
    with zipfile.ZipFile(os.path.join(d, name), "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("Spotify Account Data/YourLibrary.json", json.dumps(lib))
        z.writestr("Spotify Account Data/Playlist1.json", json.dumps({"playlists": []}))
zipped("liked.zip", known + unknown)
zipped("few.zip", known[:19])
EOF
SP=$(cygpath -m "$T/spot" 2>/dev/null || echo "$T/spot")
SPOT="importpage,spotmove,spotpick,spotagree,spotfiles"
# fewer than 20 without a cover: got ahead all the same, one every 5 s, as every list's waiting covers are since 19 Dec
# ("every waiting song's cover asked of Apple's catalogue in every list") — with no "how far" line, that's for 20 or more
rm -f "$NETLOG"
lmgo few "$SPOT:$SP/few.zip,$(looks 6)" 5 'spotify said In your Library now: 19 liked songs.'
! grep -qF "prep Liked songs" "$T/log" || { echo "FAILED, run $n: 19 liked songs showed how far their covers are (that's for 20 or more)"; exit 1; }
[ "$(asked)" -ge 1 ] || { echo "FAILED, run $n: the covers of fewer than 20 songs weren't got ahead, as every list's are"; exit 1; }
# 24: each one's cover got from Apple's catalogue, ahead, one every 5 s (the page's prepPump: about 20 a minute is what
# Apple's search takes, and the person's own searches go first) — in the 8 s till the run ends, two asked. (1.6.7's quick
# lookups on YouTube Music bring most covers along at once: none of them here, NETHERFLOW_YT_HOUR under one)
rm -f "$NETLOG"
NETHERFLOW_YT_HOUR=0.5 lmgo liked "$SPOT:$SP/liked.zip,$(looks 20)" 11 'spotify said In your Library now: 24 liked songs.' 'prep Liked songs | '
k=$(asked)
[ "$k" -ge 1 ] && [ "$k" -le 2 ] || { echo "FAILED, run $n: $k covers asked in 8 s, not one every 5 s"; cat "$NETLOG"; exit 1; }
# started again: on from where it was, 15 s after the start (the page's restart) — in 17.5 s, one asked
rm -f "$NETLOG"
NETHERFLOW_YT_HOUR=0.5 lmgo liked "$(looks 40)" 17.5 "prep Liked songs | $k of 24 | left $((24 - k))" "prep Liked songs | $((k + 1)) of 24 | left $((23 - k))"
[ "$(asked)" = 1 ] || { echo "FAILED, run $n: $(asked) covers asked in the 17.5 s after a restart, not one (at 15 s)"; cat "$NETLOG"; exit 1; }
# at a test's quicker pace (NETHERFLOW_PREP_GAP), all of it, Liked songs open: the loader at the top of it — how far,
# what's left — then done: every cover in (Apple hasn't 4 — three questions each: they get theirs when played),
# said, and the loader gone a few seconds after
NETHERFLOW_YT_HOUR=0.5 NETHERFLOW_PREP_GAP=0.3 lmgo loader "$SPOT:$SP/liked.zip,key:Escape,liked,$(looks 48)" 23 \
    'spotify said In your Library now: 24 liked songs.' 'loader Getting every cover | ' ' | under a minute left | it plays meanwhile | ' \
    'bridge said Liked songs: every cover in (4 get theirs when played)' 'loader Every cover in | 24 songs, ready to play | 4 get their cover when played | 100%'
awk '/^do /{b=""} {b=b $0 "\n"} END{printf "%s", b}' "$T/log" | grep -qF "loader " && { echo "FAILED, run $n: the loader stayed on after it was done"; exit 1; }
T=$LEFTM_T
