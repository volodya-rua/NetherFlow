# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The last bits of two checklist lines (lastbits, 6 Dec), read into smoke.sh near its end (it gives $EXE, $T, $NET, n and
# the stand-in): Search's Join this playlist pill — said for a playlist's link, never for a plain search; pressed, the
# playlist joined, here with NetherFlow's relay down, from the public one its copy is on (tests/standin_left_l.py);
# Liked songs' covers got ahead, none for 8 s after the app asks Apple for itself (the page's itunesAt); a QR code
# photographed at a slant, the other way from tests/pic-qr-slant.png: made here from tests/pic-qr.png.
LASTBITS_T=$T
T=$LASTBITS_T/lastbits
mkdir -p "$T"
LB=$(cygpath -m "$T" 2>/dev/null || echo "$T")

# lbgo <profile> <presses> <seconds>: a run in a profile of its own, its log in $T/log-<profile>
lbgo() {
    timeout 60 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$1" --log "$T/log-$1" $NET --do "$2" --quit "$3"
}
# lbrun <profile> <presses> <seconds> <what its log must say>…: one run, checked
lbrun() {
    local who="$1" acts="$2" secs="$3" want
    shift 3
    n=$((n + 1))
    rm -f "$T/log-$who"
    lbgo "$who" "$acts" "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log-$who" || { echo "FAILED, run $n: no \"$want\" in $who's run"; tail -n 40 "$T/log-$who"; exit 1; }
    done
    echo "ok $n: $who: $acts"
}
lblooks() { local i s=""; for i in $(seq "$1"); do s="$s,look"; done; echo "${s#,}"; }
# lbmode <mode>: the stand-in's relays (standin_left_l.py): down — NetherFlow's refusing, two public ones answering —
# or off, as every other part's runs find them
lbmode() {
    python -c "import sys, urllib.request; urllib.request.urlopen(sys.argv[1]).read()" "http://127.0.0.1:$(cat "$LASTBITS_T/port")/left-l.standin/$1" || { echo "FAILED: the stand-in's relays weren't set $1"; exit 1; }
}

# ---------- Search's Join this playlist pill ----------
python - "$T" <<'EOF'
import json, os, sys
def song(i, name, secs):
    return {"trackId": str(i), "trackName": name, "artistName": "The Testers", "collectionName": "Crystal Clear", "trackTimeMillis": secs * 1000, "artistId": 501, "primaryGenreName": "Pop",
            "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/9001/100x100bb.jpg", "previewUrl": "https://audio-ssl.itunes.apple.com/preview/%d.m4a" % i}
night = {"id": "plbcola0", "name": "Night songs", "tracks": [song(1001, "Crystal Clear", 215), song(1003, "Glass Harbour", 201), song(1004, "Tide and Tether", 187)]}
for name, lists in (("lb-a", [night]), ("lb-b", [])):
    os.makedirs(os.path.join(sys.argv[1], name), exist_ok=True)
    with open(os.path.join(sys.argv[1], name, "store.json"), "w", encoding="utf-8") as f:
        json.dump({"netherflow.library": {"liked": [], "playlists": lists, "albums": []}}, f)
EOF
# NetherFlow's relay down: Ana's Edit together keeps her copy on a public relay
lbmode down
lbrun lb-a "list:0,collab:edit,$(lblooks 8)" 4.5 '   share https://volodya-rua.github.io/NetherFlow/p/#e.'
link=$(grep -o 'share https://volodya-rua.github.io/NetherFlow/p/#e\.[A-Z0-9]*' "$T/log-lb-a" | tail -1 | cut -c7-)
code=${link##*#e.}
at=$(grep "collab \"Night songs\" $code live" "$T/log-lb-a" | tail -1 | grep -o "relay [12]" | cut -c7)
[ -n "$at" ] || { echo "FAILED, run $n: Ana's copy wasn't kept on a public relay"; grep "^   collab" "$T/log-lb-a" | tail -n 5; exit 1; }
# Ben: a plain search — searched, no pill —; then her link as a message pastes it — what it is, the pill, nothing
# searched or joined —; the pill pressed: Search closes, the playlist joined from the public relay her copy is on
lbrun lb-b "search,type:crystal,$(lblooks 5),search,type:Join Night songs with me $link!,$(lblooks 3),click:100:334,$(lblooks 8)" 11 \
    'said Joined Night songs: 3 songs, edited together'
python - "$T/log-lb-b" "$code" "$at" <<'EOF' || { echo "FAILED, run $n: Search's pill"; grep -E "^(do |found |   find |   collab|   page|said )" "$T/log-lb-b" | tail -n 50; exit 1; }
import re, sys
lines, code, at = open(sys.argv[1], encoding="utf-8").read().splitlines(), sys.argv[2], sys.argv[3]
first = lambda pat, start: next(i for i in range(start, len(lines)) if re.search(pat, lines[i]))
a = first(r"^do type:crystal", 0)
b = first(r"^do search", a)
c = first(r"^do click:100:334", b)
plain, linked, pressed = lines[a:b], lines[b:c], lines[c:]
assert any(re.match(r'found "crystal" [|] quick false [|] songs [1-9]', l) for l in plain), "the plain search wasn't searched"
assert not any("edit together" in l for l in plain), "a plain search was said to be a playlist to join"
assert any(l.startswith("   find ") and "| stat A playlist you edit together |" in l for l in linked), "the link wasn't said to be a playlist to join"
assert not any(re.match(r"found |collab joining|said Join", l) for l in linked), "the link was searched for, or joined before its pill was pressed"
assert any(re.match(r'   collab "Night songs" %s live [|] .*[|] relay %s [|]' % (code, at), l) for l in pressed), "not joined from the public relay"
assert any("page Some(Playlist(" in l for l in pressed), "its page didn't open"
EOF
lbmode off

# ---------- Liked songs' covers got ahead ----------
# Everything from Spotify with 24 liked songs, none with a cover (20 Apple has, 4 it hasn't), at a test's quicker pace
# (NETHERFLOW_PREP_GAP); a search started by the app — no typing — asks Apple: no cover asked for 8 s after it, then
# they carry on to the end
python - "$T/spot" <<'EOF'
import json, os, sys, zipfile
os.makedirs(sys.argv[1], exist_ok=True)
crystal = ["Garden", "Tide", "Morning", "Avenue", "Static", "Lantern", "Orchard", "Parade", "Window", "Summer", "Engine", "Letters", "Harbour", "Signal", "Meadow", "Carousel", "Lullaby", "Compass"]
by = [("Crystal Fen", "Crystal Fen"), ("Neon & the 808s", "Crystal Nights"), ("The Testers", "Crystal Clear")]
songs = [("Crystal " + w, by[i % 3][0], by[i % 3][1]) for i, w in enumerate(crystal)] + [("Night Drive", "Neon & the 808s", "Night Drive"), ("Midnight Circuit", "Neon & the 808s", "Night Drive")]
songs += [(w, "Nobody Known", "Nowhere") for w in ["A Song Nowhere", "Far Away Song", "Quiet Hours", "Paper Boats"]]
lib = {"tracks": [{"artist": a, "album": al, "track": t, "uri": "spotify:track:x%d" % i} for i, (t, a, al) in enumerate(songs)], "albums": [], "artists": [], "shows": [], "episodes": [], "bannedTracks": [], "other": []}
with zipfile.ZipFile(os.path.join(sys.argv[1], "liked.zip"), "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("Spotify Account Data/YourLibrary.json", json.dumps(lib))
    z.writestr("Spotify Account Data/Playlist1.json", json.dumps({"playlists": []}))
EOF
# (without 1.6.7's quick lookups on YouTube Music, which bring covers along: NETHERFLOW_YT_HOUR under one)
NETHERFLOW_YT_HOUR=0.5 NETHERFLOW_PREP_GAP=0.3 lbrun lb-covers "importpage,spotmove,spotpick,spotagree,spotfiles:$LB/spot/liked.zip,look,look,find:paper moons,$(lblooks 45)" 23 \
    'spotify said In your Library now: 24 liked songs.' 'found "paper moons" | quick false' 'bridge said Liked songs: every cover in (4 get theirs when played)'
python - "$T/log-lb-covers" <<'EOF' || { echo "FAILED, run $n: Liked songs' covers weren't held 8 s after the app asked Apple"; grep -E "^do |   prep" "$T/log-lb-covers" | sed 's/ -> .* | t / t /; s/ | qi .*//'; exit 1; }
import re, sys
t, found, seen = None, None, []
for l in open(sys.argv[1], encoding="utf-8"):
    m = re.match(r"do (.+?) -> .* [|] t ([\d.]+) / ", l)
    if m:
        t = float(m.group(2))
        found = t if m.group(1).startswith("find:") else found
    m = re.match(r"   prep Liked songs [|] (\d+) of 24 ", l)
    if m and t is not None:
        seen.append((t, int(m.group(1))))
# (how many had their cover, or were matched or not at Apple, when the search began: one asked before its first
# question to Apple may still land)
d0 = max([d for at, d in seen if at <= found] or [0])
held = [d for at, d in seen if found < at < found + 7.8]
assert held and max(held) <= d0 + 2, "asked while held: %d, then %s" % (d0, held)
assert max([d for at, d in seen if at >= found + 7.8] or [0]) > d0 + 2, "not on again after 8 s"
EOF

# ---------- A QR code photographed at a slant ----------
# tests/pic-qr.png (a Spotify album's code, straight) as a camera held off to one side sees it: the paper's near edge
# tall, its far edge 6/10 of that, turned a little, the light falling off across it, a little soft
python - tests/pic-qr.png "$T/qr-side.png" <<'EOF'
import sys
import numpy as np
from PIL import Image, ImageFilter
im = Image.open(sys.argv[1]).convert("L")
w, h = im.size
# (where its corners land in the photo, and the photo's pixel back to the picture's: PIL's perspective)
to, fr, A, B = [(46, 18), (448, 96), (466, 336), (24, 404)], [(0, 0), (w, 0), (w, h), (0, h)], [], []
for (x, y), (u, v) in zip(to, fr):
    A += [[x, y, 1, 0, 0, 0, -u * x, -u * y], [0, 0, 0, x, y, 1, -v * x, -v * y]]
    B += [u, v]
ph = im.transform((500, 420), Image.PERSPECTIVE, tuple(np.linalg.solve(np.array(A, float), np.array(B, float))), Image.BICUBIC, fillcolor=120)
light = np.linspace(1.08, 0.7, 500)[None, :] * np.linspace(1.0, 0.85, 420)[:, None]
Image.fromarray(np.clip(np.asarray(ph, float) * light, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.7)).save(sys.argv[2])
EOF
lbrun lb-scan "importpage,scan,scanpic:$LB/qr-side.png,$(lblooks 8)" 6.5 \
    'scan opened https://open.spotify.com/album/roadalbum0000000000000' 'bridge said Crystal Clear: 11 of 11 songs are in'
T=$LASTBITS_T
