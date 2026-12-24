# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The last leftovers' runs (left-d: YouTube Music's own lyrics, and an upload of another length; a picture that moves;
# a QR code read from a picture; Everything from Spotify), read in by smoke.sh: they use its go, $T, $NET and the
# stand-in it started (tests/standin_left_d.py: its answers for these). In a profile of their own: what they keep
# isn't seen by the runs after them.
LEFTD_T=$T
T=$LEFTD_T/left-d
mkdir -p "$T"
LD=$(cygpath -m "$PWD/tests" 2>/dev/null || echo "$PWD/tests")
# YouTube Music's own lyrics of the upload that plays (asked as its app asks: timed, and who provides them — the page's
# EndVerse): a song only they have lyrics for
go "find:midnight circuit,look,look,look,result:0,look,look,look,look,look,look,look,look" 6 \
    'lyrics Midnight Circuit | synced lyrics | lines 6 | words false | from YouTube Music' 'lyrics status ◆ full song | synced lyrics by LyricFind'
# an upload 4 s longer than the recording the open database's lines were timed to: the database asked again for that
# length, its lines lined up to YouTube Music's own timing of that upload (3 s later), and the status line says so
go "find:crystal parade,look,look,look,result:0,look,look,look,look,look,look,look,look,look,look,seek:0.125,look,look,look" 8.6 \
    'lyrics Crystal Parade | synced lyrics | lines 8 | words false | from Neon & the 808s — Crystal Parade' 'line 0 "Drums are rolling down the street"' \
    'lyrics status ◆ full song | synced lyrics | this upload runs 4s longer, nudge sync if off'
# Your pictures: a GIF that moves (5 frames, 0.1–0.3 s each, for ever) — kept as itself, its frames shown in turn
go "moods,set:Background=Pictures,look,pictures:$LD/pic-moving.gif,look,look,look,look,look,look,look,look" 6 \
    'said Your picture added, kept on this device only' 'frames 5 of 12x8 plays 0 | frame'
shown=$(grep -o "frames 5 of 12x8 plays 0 | frame [0-9]*" "$T/log" | sort -u | wc -l)
[ "$shown" -ge 2 ] || { echo "FAILED, run $n: a moving GIF stood at one frame"; grep "^   pictures" "$T/log" | tail -n 5; exit 1; }
[ -f "$T/p/pictures/000001.gif" ] || { echo "FAILED, run $n: the GIF wasn't kept as itself"; ls "$T/p/pictures"; exit 1; }
# Scan a QR code: no camera here, it says so — Esc closes it, not the Import page under it
go "importpage,scan,look,key:Escape,look,look" 4.5 'scan open true | note No camera here. Choose a picture of the code instead.' 'scan open false'
grep "^   page " "$T/log" | tail -n 1 | grep -qF "page Some(Import)" || { echo "FAILED, run $n: Esc on the scanner closed the Import page too"; exit 1; }
# pictures of codes, as if chosen in Windows' box: one with no code, a file that isn't a picture, a code of a link
# that isn't one of the services' (not opened), then a phone's screenshot of a Spotify album's code — imported
go "importpage,scan,scanpic:$LD/pic.gif,look,look,scanpic:$LD/standin.py,look,look,scanpic:$LD/pic-qr-other.png,look,look,scanpic:$LD/pic-qr.png,look,look,look,look,look,look" 8 \
    'scan said No QR code found: try a sharper picture.' "scan said Couldn't read that picture." \
    "scan said Not opened: that isn't a music link NetherFlow knows." \
    'scan opened https://open.spotify.com/album/roadalbum0000000000000' 'bridge said Imported Crystal Clear: 11 songs, ready to play'
# Everything from Spotify: the person's own download of their data (made here as Spotify makes it: its library's two
# files among others — what was played, the account's details — that are never opened: not even JSON)
python - "$T/spot" <<'EOF'
import json, os, sys, zipfile
d = sys.argv[1]
os.makedirs(d, exist_ok=True)
t = lambda name, artist, album: {"trackName": name, "artistName": artist, "albumName": album, "trackUri": "spotify:track:x"}
lib = {"tracks": [{"artist": "The Testers", "album": "Crystal Clear", "track": "Crystal Clear", "uri": "spotify:track:a"},
                  {"artist": "Neon & the 808s", "album": "Night Drive", "track": "Night Drive", "uri": "spotify:track:b"},
                  {"artist": "Nobody Known", "album": "Nowhere", "track": "A Song Nowhere", "uri": "spotify:track:c"}],
       "albums": [{"artist": "The Testers", "album": "Crystal Clear", "uri": "spotify:album:roadalbum0000000000000"}],
       "artists": [{"name": "The Testers", "uri": "spotify:artist:a"}, {"name": "Nobody Known", "uri": "spotify:artist:b"}],
       "shows": [{"name": "Made-up show", "publisher": "Nobody & Co", "uri": "spotify:show:a"}],
       "episodes": [], "bannedTracks": [], "other": []}
pls = {"playlists": [
    {"name": "Road trip", "items": [{"track": t("Glass Harbour", "The Testers", "Crystal Clear"), "episode": None},
                                    {"track": t("Neon Rain", "Neon & the 808s", "Night Drive"), "episode": None},
                                    {"track": None, "episode": {"episodeName": "One", "showName": "Made-up show"}}]},
    {"name": "Road trip", "items": [{"track": t("Paper Moons", "Lumen Vale", "Paper Moons - Single"), "episode": None}]},
    {"name": "Nothing in it", "items": []}]}
with zipfile.ZipFile(os.path.join(d, "my_spotify_data.zip"), "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("Spotify Account Data/ReadMeFirst_AccountData.pdf", b"%PDF-1.4 never opened")
    z.writestr("Spotify Account Data/Userdata.json", "{ never opened")
    z.writestr("Spotify Account Data/StreamingHistory_music_0.json", "[ never opened")
    z.writestr("Spotify Account Data/YourLibrary.json", json.dumps(lib))
    z.writestr("Spotify Account Data/Playlist1.json", json.dumps(pls))
open(os.path.join(d, "bad.zip"), "w").write("not a zip")
EOF
SP=$(cygpath -m "$T/spot" 2>/dev/null || echo "$T/spot")
# its dialog: a file given before they've agreed isn't read; Choose the file asks first what's used of it — Don't
# continue: nothing read
go "importpage,spotmove,look,spotfiles:$SP/my_spotify_data.zip,look,spotpick,look,spotno,look" 5.5 'spotify open true | ask false | busy false | stat ' \
    'spotify files not read: not agreed to' 'spotify open true | ask true' 'spotify open true | ask false | busy false | stat Stopped: nothing was read.'
# agreed: a picture (not the library), then a broken .zip — each said
go "importpage,spotmove,spotpick,spotagree,spotfiles:$LD/pic.gif,look,look,spotpick,spotagree,spotfiles:$SP/bad.zip,look,look" 7.5 \
    "said Everything from Spotify: Windows' file box isn't opened in a test" \
    "spotify said That isn't your Spotify library. Choose my_spotify_data.zip." \
    "spotify said Couldn't read that file. Choose Spotify's my_spotify_data.zip."
# the download: liked songs and both playlists of one name (an episode in one, and an empty list, left out) in at once;
# then in the background its album (imported by the scan above: the same playlist), the artist Apple has followed
# (the other isn't there), the podcast added — the dialog closed meanwhile, the last line said
go "importpage,spotmove,spotpick,spotagree,look,spotfiles:$SP/my_spotify_data.zip,look,look,look,look,look,look,look,look,key:Escape,look,look" 19.5 \
    'spotify said Reading it…' 'spotify said In your Library now: 3 liked songs, 2 playlists. Still coming: 1 album, 2 artists, 1 podcast.' \
    'liked 3 | lists ["Crystal Clear (11)", "Road trip (2)", "Road trip (1)"]' \
    'spotify said Your Spotify is here: 3 liked songs, 2 playlists, 1 album, following 1 of 2 artists, 1 of 1 podcast.'
grep -o '"netherflow.follows":\[[^]]*\]' "$T/p/store.json" | grep -F '"name":"The Testers"' | grep -qvF 'Nobody Known' || { echo "FAILED, run $n: the artist followed on Spotify isn't followed here (or one Apple hasn't is)"; exit 1; }
grep -qF '"feed":"https://feeds.standin.example/made-up-show.xml"' "$T/p/store.json" || { echo "FAILED, run $n: the podcast followed on Spotify isn't in Podcasts"; exit 1; }
grep "^   page " "$T/log" | tail -n 1 | grep -qF "page Some(Import)" || { echo "FAILED, run $n: Esc on Everything from Spotify closed the Import page too"; exit 1; }
# brought over again (a newer download): nothing twice
go "importpage,spotmove,spotpick,spotagree,spotfiles:$SP/my_spotify_data.zip,look,look,look" 6 \
    "spotify said In your Library now: nothing new. Still coming: 1 album, 2 artists, 1 podcast." \
    'liked 3 | lists ["Crystal Clear (11)", "Road trip (2)", "Road trip (1)"]'
T=$LEFTD_T
