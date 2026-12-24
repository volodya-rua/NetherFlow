# ---------- Search's live concerts; Finish import (src/find.rs, src/shows.rs; src/bridge.rs) ----------
# Read in by smoke.sh (its go, $T and $NET, the stand-in for the internet started), against the stand-in only.

# an artist typed by name: after their results, "Live concerts | Internet Archive" — their concerts, asked for by the
# artist's own name; All opens Library › Live concerts with the words typed searched
rm -f "$T/net.log"
go "search,type:testers,look,look,look,look,look,look,searchliveall,look,look,look" 7 \
    'found "testers" | quick false' 'search live 1 | The Testers 1999-12-31' 'page Some(Concerts)' 'shows Live concerts | find "testers" | found 1 |'
grep -qF 'creator:(The Testers)' "$T/net.log" || { echo "FAILED, run $n: the concerts weren't asked for by the artist's own name"; grep -F advancedsearch "$T/net.log"; exit 1; }
# a card of it pressed: the concert; Back — the library (the page's from: libView), not the concerts' list; then one Esc
# goes home
go "search,type:the testers,look,look,look,look,look,look,searchlive:0,look,look,look,back,look,key:Escape,look" 7 \
    'search live 1 | The Testers' 'concert "The Testers" | songs 3 |' 'page Some(Library) |'
! grep -qF 'shows Live concerts | find "" |' "$T/log" || { echo "FAILED, run $n: Back went to the concerts' list"; exit 1; }
[ "$(sed -n '/^do key:Escape/,$p' "$T/log" | grep -m1 '^   page' | cut -d'|' -f1)" = '   page None ' ] || { echo "FAILED, run $n: Esc on the library didn't go home"; exit 1; }
# no artist by the name typed: no concerts asked for
rm -f "$T/net.log"
go "search,type:crystal,look,look,look,look,look" 4 'found "crystal" | quick false'
! grep -qF 'advancedsearch' "$T/net.log" || { echo "FAILED, run $n: concerts asked for with no artist typed"; grep -F advancedsearch "$T/net.log"; exit 1; }
! grep -qF '   search live' "$T/log" || { echo "FAILED, run $n: a concerts strip with no artist typed"; exit 1; }

# a playlist an earlier version cut short (its record's left, as the takeover brings it — tests/current_app.py, run by
# smoke-left-g.sh): "Finish import | 2 left" on its page; pressed, those songs in at the end, nothing read again, the
# pill gone. Another, at the start's pass that looks after imported lists: finished quietly by itself
GB_T=$T
T=$GB_T/gapfix-b
mkdir -p "$T"
cut_short() {
    python - "$T/p/store.json" <<'PY'
import json, sys
f = sys.argv[1]
s = json.load(open(f, encoding="utf-8"))
p = s["netherflow.library"]["playlists"][0]
left, p["tracks"] = p["tracks"][-2:], p["tracks"][:-2]
r = s["netherflow.bridge.lists"][p["id"]]
r.pop("rest", None)
r["left"] = [{"title": t["trackName"], "artist": t["artistName"], "dur": round(t.get("trackTimeMillis", 0) / 1000)} for t in left]
json.dump(s, open(f, "w", encoding="utf-8"))
PY
}
go "import:https://open.spotify.com/playlist/roadsongs0000000000000,look,look,look,look" 3.5 'bridge said Imported Road songs: 30 songs, ready to play'
cut_short
rm -f "$GB_T/net.log" # (the stand-in's, started with the first $T)
go "list:0,look,importfinish,look,look,look" 3.5 'lists ["Road songs (28)"]' 'bridge pill Finish import | 2 left' \
    'bridge said Imported Road songs: 30 songs, ready to play' 'lists ["Road songs (30)"]'
! grep -qF "spotify" "$GB_T/net.log" || { echo "FAILED, run $n: the list was read again to finish it"; grep -F spotify "$GB_T/net.log"; exit 1; }
go "list:0,look" 2 'lists ["Road songs (30)"]'
! grep -qF "bridge pill" "$T/log" || { echo "FAILED, run $n: the pill there once finished"; exit 1; }
cut_short
go "importauto,look,look,look" 2.5 'lists ["Road songs (30)"]'
! grep -qF "bridge said" "$T/log" || { echo "FAILED, run $n: finished by itself, but said so"; exit 1; }
go "list:0,look" 2 'lists ["Road songs (30)"]'
! grep -qF "bridge pill" "$T/log" || { echo "FAILED, run $n: the pill there after it finished by itself"; exit 1; }
T=$GB_T
