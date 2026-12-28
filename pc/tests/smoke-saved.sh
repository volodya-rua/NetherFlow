# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Songs saved on this device (saved.rs): read in by smoke.sh — its go, $T, $NET, and the stand-in for the internet.
# A found song saved from Search's results: its stream fetched whole, a megabyte at a time, the best there is (Opus) —
# said when it starts and when it's whole; then pressed in the results, it plays from its file (no stream asked), and
# is liked
rm -f "$T/net.log"
go "search,type:crystal,look,look,look,save:0,look,look,look,look,look,result:0,look,like,look" 7 'said Downloading Crystal Clear' 'saved 1 | Crystal Clear whole' 'said Saved for offline: Crystal Clear' \
    'status ◆ saved on this device | from Some(Search)'
# (its file is the stream's own bytes, under the song's id, with its cover; nothing half-written left beside it; the
# stream asked for twice — its two megabytes — and never again to play it; the next song's start, found ahead once the
# queue changes, is another song's and not counted: on a busy computer it lands inside the run or after it)
cmp -s "$T/p/saved/1001.webm" tests/tune.webm || { echo "FAILED: the saved song isn't the stream's own bytes"; ls -la "$T/p/saved"; exit 1; }
[ -s "$T/p/saved/1001.cover" ] && ! ls "$T/p/saved" | grep -q part || { echo "FAILED: the saved song's cover is missing, or a half-written file was left"; ls -la "$T/p/saved"; exit 1; }
asked=$(grep "videoplayback" "$T/net.log" | grep -c '"id": "vid00001001"')
[ "$asked" = 2 ] || { echo "FAILED: the saved song's stream was asked for $asked times, not 2"; cat "$T/net.log"; exit 1; }
# started again with NO internet at all: it plays from its file in Liked songs — paused and played again where it was,
# not started over — and on the Downloads page; the tune's own 100 seconds, its clock moving
net_was="$NET"
NET=""
go "liked,look,row:0,look,look,pause,look,play,look,saved,look,row:0,look,look,look,look" 7.5 'page Some(Liked)' 'status ◆ saved on this device | from Some(Liked)' \
    'page Some(Saved)' 'shown 1 | first Crystal Clear' 'status ◆ saved on this device | from Some(Saved)' '/ 100.0 | qi 0 of 1'
grep -qE 'Crystal Clear \| playing true \| t (0\.[1-9]|[1-9])[0-9.]* / 100\.0' "$T/log" || { echo "FAILED: the saved song's clock didn't move with no internet"; grep -E "^do" "$T/log"; exit 1; }
[ "$(grep -c '^play Crystal Clear' "$T/log")" = 2 ] || { echo "FAILED: the saved song was started over by Play"; grep -E "^(do|play)" "$T/log"; exit 1; }
# (still no internet) the library's Downloads tile opens its page; the song's options › Remove download: gone from the
# page and from the folder
go "library,look,click:305:718,look,click:1191:330,look,click:1059:569,look,look" 5 'page Some(Saved)' 'menu true' 'said Download removed' 'saved 0 | Crystal Clear removed' 'shown 0'
[ ! -e "$T/p/saved/1001.webm" ] && [ ! -e "$T/p/saved/1001.cover" ] || { echo "FAILED: a removed download's files were left"; ls -la "$T/p/saved"; exit 1; }
NET="$net_was"
# Liked songs' Download all: whatever of it isn't on this device (two more liked from Search's results), three at once;
# the batch said once, the button "All downloaded"
go "search,type:crystal,look,look,look,result:1,like,result:2,like,liked,look,saveall,withlyrics,look,look,look,look,look" 8.4 'said Downloading 3 songs' 'said Saved 3 songs for offline' ' | button All downloaded'
# one the current app saved its old way (recorded: takeover.rs keeps its mark), its file a stand-in for the recording:
# its options offer Save again, better quality; pressed, it's saved again the real way — its file the stream's own
# bytes, the mark and the item gone, said once as it starts (Crystal Clear: the one the stand-in finds by its name alone)
python -I - "$T/p/store.json" > "$T/again" <<'PY'
import json, sys
f = sys.argv[1]; s = json.load(open(f, encoding='utf-8'))
l = s['netherflow.saved']; k = next(k for k in l if k['track']['trackName'] == 'Crystal Clear'); k['old'] = True
l.remove(k); l.insert(0, k)  # (the first row: the picture's menu is its)
json.dump(s, open(f, 'w', encoding='utf-8')); print(k['file'])
PY
again=$(cat "$T/again")
printf 'recorded' > "$T/p/saved/$again"
[ -n "$SAVED_SHOTS" ] && timeout 150 "$EXE" --offscreen --mute --demo $NET --size 1280x800 --profile "$T/p" --do "saved,look,click:1191:330,look" --shot "$SAVED_SHOTS/save-again.png" --at 2.5 --quit 3
go "saved,look,saveagain:Crystal Clear,look,look,look,look,look" 5 'said Saving ' ' whole | downloading 0'
cmp -s "$T/p/saved/$again" tests/tune.webm && ! grep -q '"old"' "$T/p/store.json" || { echo "FAILED: Save again, better quality didn't put the real download in place of the old one"; ls -la "$T/p/saved"; exit 1; }
! grep -q '^said Saved for offline' "$T/log" || { echo "FAILED: saved again was said twice"; grep '^said' "$T/log"; exit 1; }
echo "ok: Save again, better quality"
# a copy that isn't the whole song (1.6.7 and before took an upload of any length): with no internet it plays; with one the
# song itself is streamed, and the copy stays in Downloads till Save again, offered for it, puts the song in its place
python -I - "$T/p/store.json" <<'PY'
import json, sys
f = sys.argv[1]; s = json.load(open(f, encoding='utf-8'))
next(k for k in s['netherflow.saved'] if k['track']['trackName'] == 'Crystal Clear')['dur'] = 29
json.dump(s, open(f, 'w', encoding='utf-8'))
PY
NET=""
go "saved,look,row:0,look,look,look" 4 'play Crystal Clear' 'status ◆ saved on this device'
NET="$net_was"
go "saved,look,row:0,look,look,look,saveagain:Crystal Clear,look,look,look,look,look" 7 'stream Crystal Clear | vid00001001 | ' 'said Saving ' ' whole | downloading 0'
! grep '^   saved ' "$T/log" | grep -v '^   saved 3 ' || { echo "FAILED: a copy that isn't the whole song didn't stay saved"; exit 1; }
# with no internet: one removed and Download all again — it waits for the internet, the button counts it as on its
# way and offers Stop; Stop: not saved after all. (The one removed by its name, not the first in the list: the three
# finish in any order, and the stand-in finds only Crystal Clear again with no search's results — Crystal Tide's
# album isn't in its name.)
NET=""
go "liked,look,unsave:Crystal Clear,look,saveall,withlyrics,look,look,stopsave,look" 5.4 'said Download removed' 'waiting 1 | button Downloading | ' "said No internet: the download carries on when it's back" \
    'downloading 0 | queued 0 | waiting 0 | button Download 1 more'
NET="$net_was"
# Settings › Liked songs offline: On — a liked song not on this device is saved by itself
go "set:Liked songs offline=On,look,look,look,look,look" 4.5 'said Saved for offline: ' 'saved 3 | '
# (Liked songs offline On) started again three times, the once-a-minute look each time: the liked songs saved already
# aren't asked for again, nor their uploads looked up
rm -f "$T/net.log"
for i in 1 2 3; do go "minute,look,look" 2.5 'saved 3 | '; done
! grep -qE "videoplayback|/player" "$T/net.log" || { echo "FAILED: a liked song saved already was asked for again at a start"; cat "$T/net.log"; exit 1; }
# a song whose download the app closed in the middle of (Crystal Clear, its first 600 000 bytes written): started
# again, it's finished from where it got to — its last 64 KB asked again to check them, then the rest — not over
python -I - "$T/p/store.json" > "$T/left" <<'PY'
import json, sys
f = sys.argv[1]; s = json.load(open(f, encoding='utf-8'))
l = s['netherflow.saved']; k = next(k for k in l if k['track']['trackName'] == 'Crystal Clear'); l.remove(k)
s['netherflow.dlpending'] = [{"t": k['track'], "withLyrics": False, "upgrade": False}]
json.dump(s, open(f, 'w', encoding='utf-8')); print(k['file'])
PY
left=$(cat "$T/left")
head -c 600000 "$T/p/saved/$left" > "$T/p/saved/$left.3.part" && rm "$T/p/saved/$left"
rm -f "$T/net.log"
go "$(printf 'look,%.0s' $(seq 1 10))look" 6 'saved 3 | Crystal Clear whole'
cmp -s "$T/p/saved/$left" tests/tune.webm && ! ls "$T/p/saved" | grep -q part || { echo "FAILED: the song left part-way wasn't finished whole"; ls -la "$T/p/saved"; exit 1; }
asked=$(grep videoplayback "$T/net.log" | grep '"id": "vid00001001"' | sed 's/.* //' | tr '\n' ' ')
[ "$asked" = "bytes=534464-1583039 " ] || { echo "FAILED: the song left part-way was asked for as $asked, not from where it got to"; cat "$T/net.log"; exit 1; }
# one upload saved for two songs (before 22 Dec, the same song liked twice under two names: two files): started, the
# copy goes and both songs play the one file; a file of another song is left alone
python -I - "$T/p/store.json" <<'PY'
import copy, json, sys
f = sys.argv[1]; s = json.load(open(f, encoding='utf-8'))
l = s['netherflow.saved']; k = next(k for k in l if k['track']['trackName'] == 'Crystal Clear')
d = copy.deepcopy(k); d['track']['trackId'] = '99001'; d['track']['trackName'] = 'Crystal Clear (liked again)'; d['file'] = '99001.webm'
l.insert(0, d)
json.dump(s, open(f, 'w', encoding='utf-8'))
PY
cp "$T/p/saved/$left" "$T/p/saved/99001.webm"
go "look,look,saved,look,row:0,look,look" 4 'saved 4 | 1 copies tidied | 1 MB' 'status ◆ saved on this device | from Some(Saved)'
[ ! -e "$T/p/saved/99001.webm" ] && cmp -s "$T/p/saved/$left" tests/tune.webm && [ "$(ls "$T/p/saved" | grep -cE '\.(webm|m4a)$')" = 3 ] || { echo "FAILED: the copy wasn't tidied to one file"; ls -la "$T/p/saved"; exit 1; }
python -I - "$T/p/store.json" "$left" <<'PY' || { echo "FAILED: the two songs don't both play the one file"; exit 1; }
import json, sys
l = json.load(open(sys.argv[1], encoding='utf-8'))['netherflow.saved']
sys.exit(sorted(k['file'] for k in l if k['track']['trackName'].startswith('Crystal Clear')) != [sys.argv[2]] * 2)
PY
go "saved,look,unsave:Crystal Clear (liked again),look" 3 'saved 3 | Crystal Clear (liked again) removed'
cmp -s "$T/p/saved/$left" tests/tune.webm || { echo "FAILED: removing one of the two songs took the other's file"; ls -la "$T/p/saved"; exit 1; }
echo "ok: liked songs saved are never fetched again; a download left part-way finishes; copies tidied"
# a liked song that can't be saved (its upload gone) is tried by itself once, and said so — not again at the starts
# after: nothing asked for it, nothing said (Save, pressed, still tries it: below)
python -I - "$T/p/store.json" <<'PY'
import copy, json, sys
f = sys.argv[1]; s = json.load(open(f, encoding='utf-8'))
liked = s['netherflow.library']['liked']; t = copy.deepcopy(liked[0])
t.update({'trackId': '1010', 'trackName': 'Paper Moons', 'collectionName': 'Paper Moons - Single', 'ytId': 'gone0001010'})
liked.insert(0, t)
json.dump(s, open(f, 'w', encoding='utf-8'))
PY
go "minute,$(printf 'look,%.0s' $(seq 1 8))look" 5.5 "said Couldn't save Paper Moons: Video unavailable" ' | Paper Moons failed: Video unavailable | downloading 0'
rm -f "$T/net.log"
for i in 1 2; do
    go "minute,look,look" 2.5 ' | downloading 0 | queued 0'
    ! grep -qE "said (Downloading|Couldn't save)" "$T/log" || { echo "FAILED: a liked song that couldn't be saved was tried again at a start"; grep -E "said [^-]" "$T/log"; exit 1; }
done
! grep -q "/player .*gone0001010" "$T/net.log" || { echo "FAILED: a liked song that couldn't be saved was asked for again at a start"; cat "$T/net.log"; exit 1; }
# an upload that's gone, and one behind an age check (never passed): not saved, and each says why in the page's words
go "search,type:paper moons,look,look,look,save:0,look,look,look,look,look" 5.5 "said Couldn't save Paper Moons: Video unavailable" ' | Paper Moons failed: Video unavailable | downloading 0'
go "search,type:harbour lights,look,look,look,save:0,look,look,look,look,look,look,look" 6.5 "said Couldn't save Harbour Lights: Sign in to confirm your age" ' | Harbour Lights failed: Sign in to confirm your age | downloading 0'
# a long list, in a profile of its own, its uploads known: with a visitor id YouTube no longer trusts (each stream refused at
# its first megabyte) every song is saved, its address asked for anew once; and YouTube refusing half-way (yt-most) gives
# none of it up — the rest waits, said so, no request made for it meanwhile, and goes on by itself once YouTube has rested
SAVED_T=$T
T=$SAVED_T/long
long() { # <visitor id> [how many songs]
    rm -rf "$T"; mkdir -p "$T/p"
    python -I - "$T/p/store.json" "$1" "${2:-20}" <<'PY'
import json, sys
songs = [{"trackId": str(77000 + i), "trackName": "Long list %d" % i, "artistName": "The Testers", "trackTimeMillis": 100000, "ytId": "longlist%03d" % i} for i in range(int(sys.argv[3]))]
json.dump({"netherflow.library": {"albums": [], "liked": [], "playlists": [{"id": "plong", "name": "Long", "tracks": songs}]}, "netherflow.fsvisitor": sys.argv[2], "netherflow.counted": "no"}, open(sys.argv[1], "w", encoding="utf-8"))
PY
}
long StaleLong%3D%3D
NETHERFLOW_YT_MINUTE=600 go "list:0,saveall,nolyrics,$(printf 'rest:0.5,look,%.0s' $(seq 1 7))look" 8 'said Downloading 20 songs' 'said Saved 20 songs for offline' ' | button All downloaded'
! grep -q "couldn't be saved\|Couldn't save" "$T/log" || { echo "FAILED: a song refused with an old visitor id wasn't asked for anew"; exit 1; }
long Fresh%3D%3D
echo "9 6" > "$SAVED_T/yt-most"
NETHERFLOW_YT_REST=8 NETHERFLOW_YT_MINUTE=600 go "list:0,saveall,nolyrics,$(printf 'rest:1,minute,look,%.0s' $(seq 1 12))look" 20 'said YouTube is slowing this connection down: the rest follow by themselves while the app is open' \
    'said Saved 20 songs for offline' ' | button All downloaded'
rm -f "$SAVED_T/yt-most"
grep -qE '\| downloading 0 \| queued [1-9]' "$T/log" || { echo "FAILED: the rest of the long list didn't wait"; grep -E '^   saved [0-9]' "$T/log"; exit 1; }
! grep -q "couldn't be saved\|Couldn't save" "$T/log" || { echo "FAILED: a long list was given up when YouTube refused half-way"; exit 1; }
[ "$(ls "$T/p/saved" | grep -cE '\.(webm|m4a)$')" = 20 ] || { echo "FAILED: not every song of the long list is here"; ls -la "$T/p/saved"; exit 1; }
# (a new install, no visitor id yet, the first two YouTube gives not trusted: every song's saved all the same, three ids
# asked for in all, and the one that's trusted kept for the next start)
ids() { grep -c '/youtubei/v1/visitor_id' "$SAVED_T/net.log"; }
long "" 6
echo 2 > "$SAVED_T/vis-stale"
was=$(ids)
go "list:0,saveall,nolyrics,$(printf 'rest:0.5,look,%.0s' $(seq 1 7))look" 8 'said Saved 6 songs for offline' ' | button All downloaded'
[ $(($(ids) - was)) = 3 ] || { echo "FAILED: $(($(ids) - was)) visitor ids asked for, not 3"; exit 1; }
grep -q 'StandInVisitor%3D%3D' "$T/p/store.json" || { echo "FAILED: the visitor id isn't kept after downloads"; exit 1; }
# (none trusted: after four it rests, the songs waiting)
long "" 3
echo 99 > "$SAVED_T/vis-stale"
was=$(ids)
go "list:0,saveall,nolyrics,rest:2,minute,rest:1,look" 6 'said YouTube is slowing this connection down: 3 downloads carry on by themselves' ' waits for YouTube | downloading 0 | queued 0 | waiting 3 | '
[ $(($(ids) - was)) = 4 ] || { echo "FAILED: $(($(ids) - was)) visitor ids asked for, not 4"; exit 1; }
rm -f "$SAVED_T/vis-stale"
# (a few songs refused: they wait too, and nothing is asked of YouTube till it has rested — not a minute on, nor by the app
# started again)
long Fresh%3D%3D 3
echo "0 90" > "$SAVED_T/yt-most"
go "list:0,saveall,nolyrics,rest:1,look,rest:9,minute,rest:1,look" 14 'said YouTube is slowing this connection down: 3 downloads carry on by themselves' ' waits for YouTube | downloading 0 | queued 0 | waiting 3 | '
python -I - "$T/p/store.json" <<'PY' || { echo "FAILED: a song YouTube refused was asked for again a minute on"; exit 1; }
import json, sys
v = json.load(open(sys.argv[1], encoding="utf-8"))["netherflow.ytpace"]
a = (json.loads(v) if isinstance(v, str) else v)["asked"]
print("YouTube asked %d times, all within %d s" % (len(a), max(a) - min(a)))
sys.exit(not 1 <= len(a) <= 3 or max(a) - min(a) > 5)
PY
asks() { grep -cE '^(GET|POST) (www|music)\.youtube\.com/' "$SAVED_T/net.log"; }
was=$(asks)
go "rest:1,minute,look" 3 ' | downloading 0 | queued 3 | waiting 0'
[ "$(asks)" = "$was" ] || { echo "FAILED: started again, it asked for a song YouTube had refused before its rest was over"; exit 1; }
rm -f "$SAVED_T/yt-most"
# an episode whose own site says "too many requests" (ep-429): it waits for that site, said so, and holds up no liked song;
# that site isn't asked again a minute on, before its time's over
long Fresh%3D%3D 1
python -I - "$T/p/store.json" <<'PY'
import json, sys
f = sys.argv[1]; s = json.load(open(f, encoding="utf-8"))
s["netherflow.library"]["liked"] = s["netherflow.library"]["playlists"][0]["tracks"]
json.dump(s, open(f, "w", encoding="utf-8"))
PY
echo "9 600" > "$SAVED_T/ep-429"
was=$(grep -c '^GET media.standin.example/' "$SAVED_T/net.log")
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showsave:1,look,look,look,set:Liked songs offline=On,minute,$(printf 'look,%.0s' $(seq 1 8))minute,look,look" 14 \
    'said Its site is busy just now: the download carries on by itself' ' waits for its site | downloading 0 | queued 0 | waiting 1' 'said Saved for offline: Long list 0' ' | downloading 0 | queued 0 | waiting 1'
[ $(($(grep -c '^GET media.standin.example/' "$SAVED_T/net.log") - was)) = 1 ] || { echo "FAILED, run $n: a site that said when to come back was asked $(($(grep -c '^GET media.standin.example/' "$SAVED_T/net.log") - was)) times for a download"; exit 1; }
! grep -q "^said No internet" "$T/log" || { echo "FAILED, run $n: a busy site was called no internet"; exit 1; }
python -I - "$T/p/store.json" "$SAVED_T/left.json" <<'PY'
import json, sys
v = json.load(open(sys.argv[1], encoding="utf-8"))["netherflow.dlpending"]
json.dump((json.loads(v) if isinstance(v, str) else v)[0], open(sys.argv[2], "w", encoding="utf-8"))
PY
# …and goes on by itself at the first minute after that time's over, though a song is on its way too
long Fresh%3D%3D 1
python -I - "$T/p/store.json" <<'PY'
import json, sys
f = sys.argv[1]; s = json.load(open(f, encoding="utf-8"))
s["netherflow.library"]["liked"] = s["netherflow.library"]["playlists"][0]["tracks"]
json.dump(s, open(f, "w", encoding="utf-8"))
PY
echo "2 3" > "$SAVED_T/ep-429"
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showsave:1,look,look,look,set:Liked songs offline=On,rest:3,minute,$(printf 'look,%.0s' $(seq 1 8))look" 15 \
    ' waits for its site | downloading 0 | queued 0 | waiting 1' ' saved 2 | ' ' | downloading 0 | queued 0 | waiting 0'
# (five of one show's left by a run before: the three asked at once are refused — the first alone, where its answer is in before
# the others' turn —, not till when, and the rest wait with them: none asked, nor any a minute on. Then a site that names a second:
# one of the five tried once that's over, refused again, the others not asked; it comes the next time, and they follow)
long Fresh%3D%3D 1
python -I - "$T/p/store.json" "$SAVED_T/left.json" <<'PY'
import json, sys
s, j = (json.load(open(f, encoding="utf-8")) for f in sys.argv[1:])
left = [json.loads(json.dumps(j)) for _ in range(5)]
for i, x in enumerate(left):
    x["t"].update(trackId=x["t"]["trackId"] + str(i), trackName="Left %d" % i, epUrl=x["t"]["epUrl"] + "?n=%d" % i)
s["netherflow.dlpending"] = left
json.dump(s, open(sys.argv[1], "w", encoding="utf-8"))
PY
asked() { grep -c '^GET media.standin.example/' "$SAVED_T/net.log"; }
echo 99 > "$SAVED_T/ep-429"
was=$(asked)
go "look,look,rest:2,look,minute,rest:2,look" 9 'said Their site is busy just now: 5 downloads carry on by themselves' ' | downloading 0 | queued 0 | waiting 5'
no=$(($(asked) - was))
[ $no -ge 1 ] && [ $no -le 3 ] || { echo "FAILED, run $n: a site that had refused was asked for $no downloads, not 3 at most"; exit 1; }
echo "$((no + 6)) 1" > "$SAVED_T/ep-429" # (these refused, and two before: four more)
go "rest:3,look,minute,rest:2,look,rest:2,minute,rest:5,look" 17 ' | downloading 0 | queued 0 | waiting 5' ' saved 5 | ' ' | downloading 0 | queued 0 | waiting 0'
[ "$(grep -c 'queued 0 | waiting 5' "$T/log")" -ge 2 ] || { echo "FAILED, run $n: more than one of a busy site's downloads tried once its rest was over"; grep 'queued' "$T/log"; exit 1; }
rm -f "$SAVED_T/ep-429"
# a song saved with its lyrics while the lyrics' site gives an error page: they're still to come, not lost
rm -rf "$T/p"
echo 503 > "$SAVED_T/lrc-no"
go "search,type:crystal,look,look,look,save:0,look,look,look,look,look,look,look,look" 7 'said Saved for offline: Crystal Clear'
[ ! -e "$T/p/saved/1001.lyrics" ] || { echo "FAILED, run $n: lyrics kept that nobody gave"; exit 1; }
rm -f "$SAVED_T/lrc-no"
go "minute,look,look,look,look,look,look,look,look" 5 'saved 1'
[ -s "$T/p/saved/1001.lyrics" ] || { echo "FAILED, run $n: a saved song's lyrics were lost with one error page"; ls -la "$T/p/saved"; exit 1; }
T=$SAVED_T
rm -rf "$T/long"
echo "ok: a long list is saved whole, an old visitor id or a refusal half-way; a busy site holds nothing else up, and loses no lyrics"
