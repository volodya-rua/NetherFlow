# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# About NetherFlow, "Before you press play" and Count me once (about.rs): read in by smoke.sh — its go, $T, $NET, and the
# stand-in for the internet (tests/standin_about.py answers the count's relay). A run of its own profile and flags is
# given them after $NET's (the last --profile is the one taken).
NET0=$NET
rm -f "$T/net.log"
# the header's brand pressed: About, at the top of the terms; a tab; a licence's own text; a page of the web (said in the
# log: never opened from a test); the Credits; Back closes it
go "click:120:40,look,about:privacy,look,aboutlink:licenses/NetherFlow-NOTICE.txt,look,aboutlink:https://www.youtube.com/t/terms,about:credits,look,back,look" 5.5 \
    'page Some(About)' 'about sections 5 | scroll 0 | tab - | text -' 'tab privacy | text -' 'tab privacy | text NetherFlow-NOTICE.txt' \
    'about open https://www.youtube.com/t/terms' 'tab credits | text -' 'page None'
grep -q "scroll [1-9][0-9]* | tab privacy | text -" "$T/log" || { echo "FAILED: About opened at Privacy isn't scrolled to it"; grep "   about" "$T/log"; exit 1; }
# "Before you press play" (--agreement: as at a first start, a profile of its own): over everything, and a found song's
# sound not asked for till it's agreed to, nor a picture — the agreement is there again at the next start
NET="$NET0 --agreement --profile $T/pa"
LYR='lrclib\.net|music\.163\.com|lyrics\.kugou\.com|raw\.githubusercontent\.com'
PICS='mzstatic\.com|googleusercontent\.com|ytimg\.com'
go "look,find:crystal,look,look,look,result:0,look,look,look" 4 'agreement up | box on | counted - | waiting true'
! grep -q "^stream " "$T/log" && ! grep -qE "/player|$LYR" "$T/net.log" || { echo "FAILED: a found song's sound or lyrics were asked for before the agreement"; cat "$T/net.log"; exit 1; }
! grep -qE "$PICS" "$T/net.log" || { echo "FAILED, run $n: a picture was asked for before the agreement"; cat "$T/net.log"; exit 1; }
# a live station's neither: its directory isn't told it plays, nor its host asked
go "stations,look,look,look,showtop:0,look,look,showep:0,look,look,look" 6 'agreement up | box on | counted - | waiting true'
! grep -qE '/json/url/|/live/' "$T/net.log" || { echo "FAILED: a station was asked for before the agreement"; cat "$T/net.log"; exit 1; }
# agreed to with Count me once unticked: the song's sound asked for, nothing counted, the box kept unticked; a second
# start doesn't ask again
go "look,find:crystal,look,look,look,result:0,look,look,countbox,agree,look,look,look,look,look,look" 6.5 'agreement up | box on' \
    'agreement agreed | box off | counted no | waiting false' 'stream Crystal Clear' 'lyrics Crystal Clear | word-synced lyrics'
grep -qE "$PICS" "$T/net.log" || { echo "FAILED, run $n: the pictures weren't asked for once it was agreed to"; cat "$T/net.log"; exit 1; }
# (the maker's Instagram over the app since it was agreed to, there again at a next start till it's gone on from; then not)
go "look,insta,look" 2.3 'agreement agreed | box off | counted no | waiting false | insta up' '| insta -'
go "look" 1.5 'agreement agreed | box off | counted no'
! grep -q '| insta up' "$T/log" || { echo "FAILED, run $n: the maker's Instagram came again"; exit 1; }
# what's new: nothing to say to a new install; after an update once, the terms not asked for again where their words are the
# same; scrolled inside its box, gone with its button or Escape, not there at the next start
! grep -q '^   news up' "$T/log" && grep -q '"netherflow.news":"[0-9]' "$T/pa/store.json" || { echo "FAILED, run $n: what's new shown to a new install"; exit 1; }
updated() { sed -i 's/"netherflow.news":"[^"]*"/"netherflow.news":"1.0.0"/' "$T/pa/store.json"; }
updated
go "look,rest:1,key:End,look,key:Escape,look" 3.5 'agreement agreed | box off | counted no | waiting false | insta -' '   news up | box ' '   news - | box '
! grep -q 'agreement up' "$T/log" && grep -qE '^   news up .*down [1-9]' "$T/log" || { echo "FAILED, run $n: the agreement came with an update that changed none of its words, or what's new doesn't scroll"; grep -E '^   (about|news)' "$T/log"; exit 1; }
go "look" 1.5 '   news - | box '
! grep -q '^   news up' "$T/log" || { echo "FAILED, run $n: what's new came again"; exit 1; }
# an update whose terms' words changed: the agreement, then the maker's Instagram (never seen here), then what's new
updated
sed -i 's/"netherflow.terms":"[^"]*"/"netherflow.terms":"2026-12-01"/; s/"netherflow.insta":"1"/"netherflow.insta":""/' "$T/pa/store.json"
go "look,agree,look,insta,look,news,look" 3.5 'agreement up'
[ "$(grep -E '^   (about sections|news)' "$T/log" | sed -E 's/.*agreement ([a-z]*).*insta ([a-z-]*).*/\1 \2/; s/^   news ([a-z-]*).*/\1/' | paste -d' ' - - | uniq | tr '\n' '#')" = "up - -#agreed up -#agreed - up#agreed - -#" ] || { echo "FAILED, run $n: the agreement, the maker's Instagram and what's new aren't one after the other"; grep -E '^   (about|news)' "$T/log"; exit 1; }
# newer terms: songs saved here play at a media key under their sheet, one after the other, and nobody's asked for a thing
# meanwhile (GitHub, for the app's own new version, aside): not the next one's lyrics, a pasted list's links left, the artists
# followed (30 s in), the music video behind Extreme lyrics, Autoplay's next — once they're agreed to, it all comes
left() { # left <presses> <seconds>: as go, the app as people have it (no pretend songs): the song left from last time on the stage
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --size 1280x800 --log "$T/log" $NET --do "$1" --quit "$2" || { echo "FAILED, run $n: the app stopped answering or fell over ($1)"; tail -n 20 "$T/log"; exit 1; }
    echo "ok $n: $1"
}
left "set:Autoplay=Off,import:https://open.spotify.com/track/crystalclear0000000000 https://open.spotify.com/track/nosuchsong000000000000 https://youtu.be/vid00001003,rest:5,list:0,look,saveall,look,nolyrics,rest:4,playall,rest:2,look" 14
grep -qF 'saved 2 | ' "$T/log" && grep -qF '1 more tried again in a while' "$T/log" || { echo "FAILED, run $n: the two songs weren't saved, or no link was left"; grep -E "   saved|bridge said" "$T/log" | tail -n 4; exit 1; }
sed -i 's/"netherflow.terms":"[^"]*"/"netherflow.terms":"2026-01-01","netherflow.kinetic":"On","netherflow.follows":[{"id":1001,"name":"The Testers","seen":"2019-01-01T00:00:00Z"}]/; s/"netherflow.autoplay":"Off"/"netherflow.autoplay":"On"/' "$T/pa/store.json"
rm -f "$T/net.log"
left "look,mediakey:play,look,look,seek:0.85,rest:28,look" 33
grep '^do look' "$T/log" | tail -n 1 | grep -q 'Glass Harbour | playing true' && grep -qF 'agreement up' "$T/log" || { echo "FAILED, run $n: the saved songs didn't play under the new terms' sheet"; grep -E "^(do look|   about)" "$T/log" | tail -n 4; exit 1; }
! grep -v ' api\.github\.com/' "$T/net.log" 2>/dev/null || { echo "FAILED, run $n: that was asked for before the new terms were agreed to"; exit 1; }
# (that song first in its list now, the other after it: Next, and it's the list's last — the first's lyrics saved with it, not
# to be seen any more then)
echo '{"raw":"[00:00.10] Saved with it\n[03:00.00] To its end","yrc":"","guide":"","kind":"synced lyrics","src":"Saved","extra":""}' > "$T/pa/saved/yt_3Avid00001003.lyrics"
left "look,mediakey:play,look,look,mediakey:nexttrack,look,look,look,look,agree,look,look,look,look,look,look,look" 9
grep -q '^   lyrics Glass Harbour | synced lyrics | lines 2' "$T/log" && ! grep -q '^   lyrics Crystal Clear | synced lyrics | lines 2' "$T/log" && grep -q '^   lyrics Crystal Clear | word-synced lyrics' "$T/log" || { echo "FAILED, run $n: the lyrics under the sheet, or once it's agreed to, aren't the song's own"; grep "^   lyrics [GC]" "$T/log" | cut -c1-120; exit 1; }
grep -q 'radio from Crystal Clear | added' "$T/log" || { echo "FAILED, run $n: Autoplay's next wasn't looked for once they were agreed to"; grep "   radio" "$T/log" | tail -n 3; exit 1; }
for h in lrclib.net open.spotify.com; do
    grep -qF " $h/" "$T/net.log" || { echo "FAILED, run $n: $h wasn't asked once they were agreed to"; cut -c1-120 "$T/net.log"; exit 1; }
done
# agreed to with it ticked (a new profile): the install counted, kept so
NET="$NET0 --agreement --profile $T/pb"
go "agree,look,look,look,look" 3 'about counted true' 'agreement agreed | box on | counted 1'
posts=$(grep -c "^POST netherflow-relay.netherflow.workers.dev/c" "$T/net.log")
[ "$posts" = 1 ] || { echo "FAILED: the count was sent $posts times, not once"; cat "$T/net.log"; exit 1; }
# (its page opened only as Open Instagram is pressed; nothing's asked of Instagram for the panel itself)
go "look,insta:open,look" 2.3 '| insta up' 'about open https://www.instagram.com/volodya.rua/' '| insta -'
! grep -qi instagram "$T/net.log" || { echo "FAILED, run $n: Instagram was asked for something"; exit 1; }
# Settings › Privacy: Count me once pressed twice — one count on its way, never two; pressed again once it's counted
# (and at a next start): nothing sent
NET="$NET0 --profile $T/pc"
go "set:Privacy=Count me once,set:Privacy=Count me once,look,look,look,set:Privacy=Count me once,look" 3 'about counted true' 'counted 1'
go "set:Privacy=Count me once,look" 1.5 'counted 1'
posts=$(grep -c "^POST netherflow-relay.netherflow.workers.dev/c" "$T/net.log")
[ "$posts" = 2 ] || { echo "FAILED: Settings' Count me once sent $(($posts - 1)) counts, not one"; cat "$T/net.log"; exit 1; }
# a run with no stand-in is never counted: a build from the source says why, one as people install it reaches no internet
# in a test
NET="--profile $T/pd"
go "set:Privacy=Count me once,look" 1.5 'said Not counted: '
grep -qE 'counted (-|retry) ' "$T/log" || { echo "FAILED, run $n: a test's run was counted"; grep "about sections" "$T/log"; exit 1; }
NET=$NET0
