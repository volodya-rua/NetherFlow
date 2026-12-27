# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The leftovers' runs (left-i: the player's "from" for songs played from Explore and from Mix with a friend's list, and
# a list saved from Explore keeping where it came from), read in by smoke.sh: they use its go, $T, $NET and the stand-in
# it started — in profiles of their own (what they play and save is no other part's business).
LEFTI_T=$T
T=$LEFTI_T/left-i
mkdir -p "$T"
# the page and Explore lines a run left, each cut at its first " | ", the last n of them
li_trail() { grep -E "^(explore |   page )" "$T/log" | tail -n "$1" | sed -E 's/ \|.*//' | tr '\n' '/'; }
# the first Explore line a run wrote after the step given
li_after() { sed -n "/^do $1/,\$p" "$T/log" | grep -m1 '^explore ' | cut -d'|' -f1; }
# a chart's song played: the player's "from" names the chart, as its page names it; the "from" pressed, the chart opens
# again by itself — and Back closes it at once, as the page's back does
go "explore,look,look,xchart:0,look,look,xrow:2,look,look,xfrom,look,key:Escape,look" 6.5 \
    'playing from Top 100 Songs' 'from Some(Explore)'
[ "$(li_after xfrom)" = 'explore list Top 100 Songs ' ] || { echo "FAILED, run $n: the player's \"from\" didn't open the chart again"; grep -E '^(do|explore |   page)' "$T/log"; exit 1; }
[ "$(li_trail 2)" = 'explore list Top 100 Songs/   page None/' ] || { echo "FAILED, run $n: Back from the chart the \"from\" opened didn't close it: $(li_trail 2)"; exit 1; }
# a song of Explore's own (Trending, on Explore itself): "from Explore"; pressed, Explore again — a chart opened over it
# goes back to it, and Back there closes it
go "explore,look,look,xrow:0,look,look,xfrom,look,xchart:0,look,look,back,back" 7 'playing from Explore'
[ "$(li_after xfrom)" = 'explore sections 6 ' ] || { echo "FAILED, run $n: the player's \"from\" didn't open Explore again"; grep -E '^(do|explore |   page)' "$T/log"; exit 1; }
[ "$(li_trail 3)" = '   page Some(Explore)/explore sections 6/   page None/' ] || { echo "FAILED, run $n: Back didn't go Explore, then closed: $(li_trail 3)"; exit 1; }
# a mood's playlist, shuffled: the playlist by its name; opened again by the "from", Back closes it (not back to the mood)
go "explore,look,look,xmood:0,look,look,xlist:0,look,look,xshuffle,look,xfrom,look,key:Escape,look" 7 'playing from Chill Hits'
[ "$(li_after xfrom)" = 'explore list Chill Hits ' ] || { echo "FAILED, run $n: the player's \"from\" didn't open the mood's playlist again"; grep -E '^(do|explore |   page)' "$T/log"; exit 1; }
[ "$(li_trail 1)" = '   page None/' ] || { echo "FAILED, run $n: Back from the playlist the \"from\" opened didn't close it: $(li_trail 1)"; exit 1; }
# the "from" itself pressed, in the player (after the artist's name, at 1280 × 800): the chart again
go "explore,look,look,xchart:0,look,look,xrow:2,look,look,click:585:754,look" 6 'playing from Top 100 Songs'
[ "$(li_after 'click:')" = 'explore list Top 100 Songs ' ] || { echo "FAILED, run $n: a press on the player's \"from\" didn't open the chart"; grep -E '^(do|explore |   page)' "$T/log"; exit 1; }

# A chart saved to the library: its link kept with it, as the page keeps it (the playlist's src) and as an import's is
# (its record, netherflow.bridge.lists) — <playlists named so> <its src> <its record's src> <songs seen> <read when>
li_src() {
    python - "$T/p/store.json" <<'EOF'
import json, sys
s = json.load(open(sys.argv[1], encoding="utf-8"))
p = [p for p in s["netherflow.library"]["playlists"] if p["name"] == "Top 100 Songs"]
r = s.get("netherflow.bridge.lists", {}).get(p[0]["id"], {}) if p else {}
print(len(p), p[0].get("src", "-") if p else "-", r.get("src", "-"), len(r.get("seen", [])), "synced" if r.get("synced") else "-")
EOF
}
LINK="https://music.youtube.com/playlist?list=PLstandinTop100"
go "explore,look,look,xchart:0,look,look,xsave,look" 4.5 'page Some(Playlist(' 'lists ["Top 100 Songs (31)"]'
[ "$(li_src)" = "1 $LINK $LINK 31 -" ] || { echo "FAILED, run $n: the saved chart didn't keep its link: $(li_src)"; exit 1; }
# its link imported: it's this one that's filled (nothing new in it), not a second copy
go "import:$LINK,look,look,look,look" 3.5 'bridge said Top 100 Songs: looking for new songs in it…' 'bridge said Top 100 Songs: nothing new in it' 'lists ["Top 100 Songs (31)"]'
[ "$(li_src)" = "1 $LINK $LINK 31 synced" ] || { echo "FAILED, run $n: the import didn't keep what it read: $(li_src)"; exit 1; }
# Kept in sync (Settings' Imported playlists): a day on — as its record is made to say —, two songs new in the chart
# since, one taken out here: the pass that looks after imported lists reads it again, the two added and said so, the
# one taken out stays out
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
go "importauto,look,look,look,look,look" 3.5 'bridge said Top 100 Songs: 2 new songs added' 'lists ["Top 100 Songs (30)"]'

# Mix with a friend's list: Ana's link opened by Ben — "Mix with Ana" —, played: the player's "from" is it
T=$LEFTI_T/left-i-mix
mkdir -p "$T"
python - "$T" <<'EOF'
import json, os, sys
SONGS = {1001: ("Crystal Clear", "Crystal Clear", 9001, 215, 501), 1003: ("Glass Harbour", "Crystal Clear", 9001, 201, 501), 1004: ("Tide and Tether", "Crystal Clear", 9001, 187, 501),
         1005: ("Clear Water", "Crystal Clear", 9001, 244, 501), 1006: ("Night Drive", "Night Drive", 9002, 256, 502), 1009: ("Neon Rain", "Night Drive", 9002, 223, 502),
         1010: ("Paper Moons", "Paper Moons - Single", 9003, 209, 503), 1011: ("Harbour Lights", "Harbour Lights", 9004, 262, 503)}
ARTISTS = {501: ("The Testers", "Pop"), 502: ("Neon & the 808s", "Electronic"), 503: ("Lumen Vale", "Alternative")}
def song(i):
    name, album, aid, secs, who = SONGS[i]
    return {"trackId": str(i), "trackName": name, "artistName": ARTISTS[who][0], "collectionName": album, "trackTimeMillis": secs * 1000, "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/Music/%d/100x100bb.jpg" % aid,
            "previewUrl": "https://audio-ssl.itunes.apple.com/preview/%d.m4a" % i, "artistId": who, "primaryGenreName": ARTISTS[who][1]}
for name, liked in (("ana", [1001, 1003, 1004, 1006, 1010]), ("ben", [1005, 1010, 1011, 1009, 1001])):
    os.makedirs(os.path.join(sys.argv[1], name), exist_ok=True)
    with open(os.path.join(sys.argv[1], name, "store.json"), "w", encoding="utf-8") as f:
        json.dump({"netherflow.library": {"liked": [song(i) for i in liked], "playlists": [], "albums": []}}, f)
EOF
mv "$T/ana" "$T/p"
go "blend:Ana,look,look,look,look,look" 3.5 '   share https://volodya-rua.github.io/NetherFlow/p/#s.'
mix=$(grep -o 'share https://volodya-rua.github.io/NetherFlow/p/#s\.[A-Za-z0-9]*\.[A-Za-z0-9_-]*' "$T/log" | tail -1 | cut -c7-)
rm -rf "$T/p"
mv "$T/ben" "$T/p"
go "openlink:$mix,look,look,look,look,look,look,playall,look,look" 5.5 'lists ["Mix with Ana (8)"]' 'from Some(Playlist('
T=$LEFTI_T
# (the stand-in's log begun afresh: the short link Ana's mix put on its relay isn't a later part's to count)
rm -f "$T/net.log"
