# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the keys alone (read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# Pressed by keys only — the tests' own (--do key:…, held with shift+ / ctrl+), never the real keyboard — on profiles of
# this part's own. What has the keys is in the log after each step ("keys focus <its name> | at <its box> | …"): the
# page's way round by Tab.
# (a step every 0.4 s from 1 s: each run's seconds are its steps' and 2 more)
NET_KBD=$NET
# (Settings › Keyboard focus On — and Mic button On, the header as these runs count it —, kept in each profile before its
# first run: these runs go round by Tab — Off, the default, is the last run's)
for d in kbd-a kbd kbd-t kbd-q kbd-y kbd-x kbd-s kbd-w kbd-d kbd-h; do mkdir -p "$T/$d" && printf '{"netherflow.kbdfocus":"On","netherflow.micbtn":"On"}' > "$T/$d/store.json"; done
# (what has the keys at the first look after the first step $1 — a --do step as the log says it, a look's with its line)
keys_after() { sed -n "/^do $1\( \|\$\)/,\$p" "$T/log" | grep -m1 '^   keys focus' | sed 's/^   keys focus //'; }
want_keys() { # want_keys <step> <what has the keys after it: its start>
    case "$(keys_after "$1")" in "$2"*) ;; *) echo "FAILED, run $n: after $1 the keys are on \"$(keys_after "$1")\", not \"$2\""; exit 1 ;; esac
}
look_after() { sed -n "/^do $1\( \|\$\)/,\$p" "$T/log" | grep -m1 '^do look ->'; } # (the player's line at the look after it)

# "Before you press play" by keys alone: the keys in it as it opens (its heading); Tab through its links, Count me once
# and Decline to Agree & continue; Enter agrees; then the maker's Instagram has them, and Esc goes on
NET="$NET_KBD --agreement --profile $T/kbd-a"
go "look,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,look,key:Enter,look,key:Escape,look" 8 'agreement agreed' '| insta up' '| insta -'
want_keys look 'Before you press play'
want_keys key:Enter 'volodya.rua'
sed -n '/^do key:Escape$/,$p' "$T/log" | grep -q '| insta -' || { echo "FAILED, run $n: Esc didn't go on from the maker's Instagram"; exit 1; }
want_keys key:Tab 'Agree & continue'
grep -m1 '^   about ' "$T/log" | grep -q 'agreement agreed' && { echo "FAILED, run $n: agreed before Enter"; exit 1; }

NET="$NET_KBD --profile $T/kbd"
# from nothing, Tab: the first button in sight (back to the home screen, top left — nothing unseen before it); M still
# the next mood with a button holding the keys; Shift+Tab back; Tab round the header in the page's order to Library,
# Space presses it (not play or pause); on the page the shortcuts are quiet; Esc: the page shut, the keys back on
# Library; Shift+/ is /: on home it puts the caret in home's Search, whose Enter opens Search with the words
go "look,key:Tab,look,key:m,look,key:Tab,key:shift+Tab,look,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,look,key:Space,look,key:m,key:Space,look,key:Escape,look,key:shift+Slash,look,type:abc,key:Enter,look" 13.5 \
    'page Some(Library)' 'page Some(Search)'
want_keys look '- |'
want_keys key:Tab 'Back to the home screen (the song plays on) | at 43,22 36x36'
[ "$(keys_after key:m | grep -o 'mood [^|]*')" != "$(keys_after look | grep -o 'mood [^|]*')" ] || { echo "FAILED, run $n: M didn't go to the next mood with a button holding the keys"; exit 1; }
want_keys key:shift+Tab 'Back to the home screen (the song plays on) |'
look_after key:Space | grep -q 'playing true' || { echo "FAILED, run $n: Space on Library played or paused"; exit 1; }
sed -n '/^do key:Space$/,/^do key:Escape$/p' "$T/log" | grep -q '^   page Some(Library)' || { echo "FAILED, run $n: Space didn't press Library"; exit 1; }
[ "$(sed -n '/^do key:Space$/,/^do key:Escape$/p' "$T/log" | grep -v '^   top ' | grep -o 'mood [^|]*\|playing [a-z]*' | sort -u | wc -l)" = 2 ] || { echo "FAILED, run $n: M or Space did something on a page"; exit 1; }
want_keys key:Escape 'Library (L) |'

# the ring: 2 px of the mood's colour, 3 px out, round what has the keys (the home button) — none round what hasn't (Search)
rm -f "$T/kbd-ring.png"
timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 $NET --log "$T/log" --do "key:Tab" --shot "$T/kbd-ring.png" --at 3 \
    && [ -f "$T/kbd-ring.png" ] || { echo "FAILED: the ring's picture wasn't taken"; exit 1; }
python - "$T/kbd-ring.png" <<'EOF' || { echo "FAILED: no ring round what has the keys, or one round what hasn't"; exit 1; }
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
def mean(x0, x1, y0, y1):
    px = [im.getpixel((x, y)) for x in range(x0, x1) for y in range(y0, y1)]
    return [sum(c[i] for c in px) / len(px) for i in range(3)]
def ring(cx):  # its top: the ring's 2 px (17, 18) against the gap under it (20) and what's over it (12, 13)
    r, gap, over = mean(cx - 2, cx + 3, 17, 19), mean(cx - 2, cx + 3, 20, 21), mean(cx - 2, cx + 3, 12, 14)
    return min(sum(abs(r[i] - gap[i]) for i in range(3)), sum(abs(r[i] - over[i]) for i in range(3)))
home, search = ring(61), ring(875)
print('the ring', round(home), '- none', round(search))
sys.exit(0 if home > 60 and search < 20 else 1)
EOF

# a slider by the arrows: Tab to the volume (the twentieth), ← one (99: 0.6 dB down), Page Down twenty (79), Home its end
go "key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,look,key:ArrowLeft,look,key:PageDown,look,key:Home,look" 14 \
    'keys focus Volume 100% | at 1109,715 120x34'
want_keys key:ArrowLeft 'Volume 99% |'
keys_after key:ArrowLeft | grep -q '| vol 0.93 |' && keys_after key:PageDown | grep -q '| vol 0.23 |' && keys_after key:Home | grep -q '| vol 0.00 |' \
    || { echo "FAILED, run $n: the volume by its keys: $(keys_after key:ArrowLeft | grep -o 'vol [0-9.]*'), $(keys_after key:PageDown | grep -o 'vol [0-9.]*'), $(keys_after key:Home | grep -o 'vol [0-9.]*')"; exit 1; }

# the queue by keys: Q with a button holding the keys takes them in (its Back first, the page's .panel-back, then the
# song playing); Tab to the first song up
# next's handle; ↓ moves it a place, the keys going with it; Esc shuts the queue, and only it — one job a press (the
# checker's "one Esc closes the panel and goes home", 23 Dec) —, the keys back on the home button they came from
go "vol:1,upnext:3,upnext:5,key:Tab,key:q,look,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,look,key:ArrowDown,look,key:Escape,look" 9.5 \
    'up కొత్త పాట / أغنية جديدة' 'up أغنية جديدة / కొత్త పాట' 'panel None'
want_keys key:q 'Back: close Queue'
want_keys key:ArrowDown 'Move కొత్త పాట: drag it, or up and down | at 1144,309 36x36'
want_keys key:Escape 'Back to the home screen (the song plays on) |'

# a list's rows out of sight: Tab reaches each, brought into view (a playlist of the eight, rows 77 tall: the fifth
# half seen, the sixth not at all)
go "newlist:Keys,addall:0,list:0,look,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,look" 16.9 \
    'keys focus Play أغنية جديدة | at 51,705 1168x77 | scroll 112'
# Listen together's name and code fields: the window at its least with everything at 150 % (640 x 400), its panel 416
# tall, the code's row cut off at its foot (380). Opened by keys (Tab round the header to its button, Space: its Back has
# them), Tab to each field brings it into view as its rows are — no ring round a field, as the page's, but what has the
# keys all the same
NET="$NET_KBD --profile $T/kbd-t --size 960x600"
go "set:Interface size=150%,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Space,look,key:Tab,look,key:Tab,key:Tab,key:Tab,look" 9 \
    'keys focus Your name | at ' 'keys focus Session code | at '
want_keys key:Space 'Back: close Listen together |'
foot=$(grep -m1 '^   keys focus Session code' "$T/log" | sed -n 's/.*| at [0-9]*,\([0-9]*\) [0-9]*x\([0-9]*\) | scroll 0 | panel scroll [1-9][0-9]* |.*/\1 + \2/p')
grep -q '^   keys focus Your name | at .* | panel scroll 0 |' "$T/log" && [ -n "$foot" ] && [ $((foot)) -le 380 ] \
    || { echo "FAILED, run $n: Listen together's code field reached by Tab not brought into view: $(grep -m1 '^   keys focus Session code' "$T/log")"; exit 1; }
# What's out of sight on a scrolling page or panel, past a tall row too: Tab reaches it, brought into view — at the same
# least window and 150 % (640 x 400: the window's foot at 400, a panel's at 380)
tabs() { local i s=""; for i in $(seq "$2"); do s="$s,key:$1,look"; done; echo "$s"; } # (tabs <key> <n>: each with a look)
inside() { # inside <a "keys focus" line> <the foot> <scroll> <panel scroll>: its box seen, above the foot; how far scrolled
    local y h sc ps
    read -r y h sc ps <<< "$(sed -n 's/.* | at [0-9]*,\([0-9]*\) [0-9]*x\([0-9]*\) | scroll \([0-9]*\) | panel scroll \([0-9]*\) |.*/\1 \2 \3 \4/p' <<< "$1")"
    [ -n "$y" ] && [ "$y" -ge 64 ] && [ $((y + h)) -le "$2" ] && [ "$sc" -ge "$3" ] && [ "$ps" -ge "$4" ]
}
focus_line() { grep "^   keys focus $1" "$T/log" | tail -n 1; } # (the last time it had the keys)
# Listen together as the host: its QR code, its code (Copy) and who's in, then the reactions — Tab from Copy goes on to
# the first of them, out of sight under the panel's foot (once passed: drawn only within a row's height of it), and the
# panel scrolls to it
NET="$NET_KBD --profile $T/kbd-q --size 960x600"
go "set:Interface size=150%,tg:name=Ana,tg:start,look,look,look,look,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Tab,key:Space,look$(tabs Tab 3)" 11 \
    'keys focus Copy | at '
next=$(grep '^   keys focus' "$T/log" | uniq | sed -n '/^   keys focus Copy |/{n;p;q}')
inside "$next" 380 0 1 && case "$next" in *'keys focus Copy'* | *'keys focus Back'*) false ;; esac \
    || { echo "FAILED, run $n: past Copy, the reactions out of sight weren't reached or brought into view: $next"; exit 1; }
# Sync on: its rows past its QR code — Sync now, Turn off, Show the QR code — all under the foot; Shift+Tab from nothing
# comes round to the last of them first, the panel scrolled to it
NET="$NET_KBD --profile $T/kbd-y --size 960x600"
go "set:Interface size=150%,sync:on,look,look,look,look,look,look,syncpanel,look$(tabs shift+Tab 7)" 12 \
    'keys focus Show the QR code | at ' 'keys focus Turn off | at '
inside "$(focus_line 'Show the QR code')" 380 0 1 \
    || { echo "FAILED, run $n: Sync's Show the QR code reached by Shift+Tab not brought into view: $(focus_line 'Show the QR code')"; exit 1; }
# Explore with no internet (nothing listens at 127.0.0.1:9): each shelf's Try again, three of the four under the foot —
# Tab reaches each, the page scrolled to it
NET="--net http://127.0.0.1:9 --profile $T/kbd-x --size 960x600"
go "set:Interface size=150%,explore,look,wait:moods failed,look,wait:moods failed,look,wait:moods failed,look,wait:moods failed$(tabs Tab 10)" 14 \
    'moods failed' 'keys focus Try again | at '
[ "$(grep '^   keys focus Try again |' "$T/log" | uniq | wc -l)" = 4 ] && inside "$(focus_line 'Try again')" 400 300 0 \
    || { echo "FAILED, run $n: Explore's Try again out of sight not reached, or not brought into view: $(grep '^   keys focus Try again |' "$T/log" | uniq)"; exit 1; }
# Podcasts with no internet: its Try again under the foot, reached and brought into view; then round again, its find box
# scrolled out of sight above the list — reached, brought back into view
NET="--net http://127.0.0.1:9 --profile $T/kbd-s --size 960x600"
go "set:Interface size=150%,podcasts,look,wait:chart didn't answer,look,wait:chart didn't answer$(tabs Tab 8)" 11 \
    'keys focus Try again | at '
again=$(focus_line 'Try again')
find=$(focus_line 'Find a podcast')
inside "$again" 400 1 0 && inside "$find" 400 0 0 && [ "$(sed -n 's/.* | at [0-9]*,\([0-9]*\) .*/\1/p' <<< "$find")" -ge 200 ] \
    && [ "$(grep -c '^   keys focus Find a podcast |' "$T/log")" -ge 2 ] \
    || { echo "FAILED, run $n: Podcasts' Try again or find box out of sight: $again / $find"; exit 1; }
# a show's page: Tab down its episodes (the page scrolls), then Shift+Tab back up — its about (Show all), scrolled out
# of sight above them, reached and brought back into view
NET="$NET_KBD --profile $T/kbd-w --size 960x600"
go "set:Interface size=150%,podcasts,showfind:made-up,look,look,showfound:0,look,look$(tabs Tab 12)$(tabs shift+Tab 7)" 21 \
    'podcast "Made-up show" | episodes 12' 'keys focus Play Episode 9:'
low=$(focus_line 'Play Episode 9:')
inside "$(focus_line 'Show all')" 500 0 0 && inside "$low" 500 1 0 && case "$(grep '^   keys focus' "$T/log" | tail -n 1)" in '   keys focus Show all |'*) true ;; *) false ;; esac \
    || { echo "FAILED, run $n: a show's Show all out of sight not reached by Shift+Tab, or not brought into view: $(grep '^   keys focus' "$T/log" | tail -n 1)"; exit 1; }
NET=$NET_KBD
# Drive mode by keys: opened with a press, not going round by Tab, Space plays or pauses and → is the next song though Exit
# has the keys (the page's); going round by Tab, Space presses the button with the keys (Next song: no pause); Esc shuts it
NET="$NET_KBD --profile $T/kbd-d"
go "drive,look,key:Space,look,key:ArrowRight,look,key:Tab,key:Tab,key:Tab,look,key:Space,look,key:Escape,look" 9
looks() { grep '^do look ->' "$T/log" | sed -n "$1p"; } # (the player's line at the Nth look)
want_keys look 'Exit |'
want_keys key:Tab 'Next song |'
looks 2 | grep -q 'playing false' && looks 3 | grep -q 'qi 1 of 8' && looks 5 | grep -q 'qi 2 of 8' \
    && [ "$(looks 4 | grep -o 'playing [a-z]*')" = "$(looks 5 | grep -o 'playing [a-z]*')" ] \
    || { echo "FAILED, run $n: Drive mode's keys: $(looks 2) / $(looks 3) / $(looks 4) / $(looks 5)"; exit 1; }
sed -n '/^do key:Escape$/,$p' "$T/log" | awk 'NR > 1 && /^do /{n++} n == 1' | grep -q '^   drive ' && { echo "FAILED, run $n: Esc didn't shut Drive mode"; exit 1; }
NET=$NET_KBD

# Hide controls On, going round by Tab: hidden, the first key only brings them back — M not the next mood (the page's
# first key, as a first tap) —; the next one acts
NET="$NET_KBD --profile $T/kbd-h"
go "set:Hide controls=On,key:Tab,look,look,look,look,look,look,look,look,look,key:m,look,key:m,look,set:Hide controls=Full screen" 8 'hide On | idle true'
moods=$(awk '/^   keys focus/ { match($0, /mood [^|]*/); last = substr($0, RSTART, RLENGTH) } /^do key:m$/ { if (!n++) printf "%s;", last; w = 1; next } w && /^   keys focus/ { printf "%s;", last; w = 0 }' "$T/log")
woke=$(sed -n '/^do key:m$/,$p' "$T/log" | grep -m1 '^   hide ')
IFS=';' read -r m0 m1 m2 <<< "$moods"
[ -n "$m0" ] && [ "$m0" = "$m1" ] && [ "$m1" != "$m2" ] && case "$woke" in *'idle false'*) true ;; *) false ;; esac \
    || { echo "FAILED, run $n: hidden, the first key should only bring them back, the next act ($moods / $woke)"; exit 1; }
NET=$NET_KBD

# Keyboard focus Off (the default): Tab never puts the keys on a button and draws no ring; Space still plays or pauses
NET="$NET_KBD --profile $T/kbd-off"
go "look,key:Tab,key:Tab,look,key:Space,look" 5
want_keys key:Tab '- |'
look_after key:Space | grep -q 'playing false' || { echo "FAILED, run $n: Keyboard focus Off, Space after Tab didn't pause"; exit 1; }
rm -f "$T/kbd-ring.png"
timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 $NET --log "$T/log" --do "key:Tab" --shot "$T/kbd-ring.png" --at 3 \
    && [ -f "$T/kbd-ring.png" ] || { echo "FAILED: Off's picture wasn't taken"; exit 1; }
python - "$T/kbd-ring.png" <<'EOF' || { echo "FAILED: Keyboard focus Off, a ring was drawn round the home button"; exit 1; }
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
def mean(x0, x1, y0, y1):
    px = [im.getpixel((x, y)) for x in range(x0, x1) for y in range(y0, y1)]
    return [sum(c[i] for c in px) / len(px) for i in range(3)]
r, gap, over = mean(59, 64, 17, 19), mean(59, 64, 20, 21), mean(59, 64, 12, 14)
home = min(sum(abs(r[i] - gap[i]) for i in range(3)), sum(abs(r[i] - over[i]) for i in range(3)))
print('Off: no ring', round(home))
sys.exit(0 if home < 20 else 1)
EOF
NET=$NET_KBD

# ---------- typing with the mood menu, Settings or the Equalizer open goes straight into its search line, nothing pressed
# first (the user's "when i open mood, settings, equillizer and type it should automatically type rather than clicking
# on it") ----------
# a word typed as a keyboard types it (press: each letter's key and its character together): the line has it and filters;
# Esc clears it, then the app's letter keys typed (M I R Q F L V): all of them in the line, none of them acting
NET="$NET_KBD --profile $T/kbd-type"
go "settings,set:Settings=Advanced,look,press:skip,look,key:Escape,press:mirqflv,look,key:Escape,key:Escape,look,moods,look,press:ember,look,key:Escape,press:mirqflv,look,key:Escape,key:Escape,look,eq,look,press:rock,look,key:Escape,press:mirqflv,look,look" 14 \
    'find settings "skip" | found 2' 'find settings "mirqflv" | found 0' 'find moods "ember" | found 1' 'find moods "mirqflv" | found 0' 'find eq "rock" | found 1' 'find eq "mirqflv" | found 0'
! grep -a '^   keys focus' "$T/log" | grep -aqv '| mood Rise |' || { echo "FAILED, run $n: a letter typed in a panel changed the mood"; exit 1; }
! grep -aqE '^   full true|glide true' "$T/log" || { echo "FAILED, run $n: a letter typed in a panel went full screen"; exit 1; }
! grep -aqE 'said Repeat|^   page Some\(Library\)|panel Some\(Queue\)|^   intro on' "$T/log" || { echo "FAILED, run $n: a letter typed in a panel was the app's key (R, L, Q or I)"; exit 1; }
[ "$(grep -ao '| show [A-Za-z]*' "$T/log" | sort -u | wc -l)" = 1 ] || { echo "FAILED, run $n: a letter typed in a panel changed the view (V)"; exit 1; }
# Space: on an empty line it still plays and pauses; with words in the line, the typing taken away by a press in the
# panel, it plays and pauses again — never typed into a line that was left (the review, 15 Dec)
go "moods,look,press: ,look,press:emb,look,click:640:175,look,press: ,look,look" 5.5 'find moods "emb" | found 1'
[ "$(grep -ao 'playing [a-z]*' "$T/log" | uniq | tr '\n' ' ')" = 'playing true playing false playing true ' ] || { echo "FAILED, run $n: Space with a panel's line empty, then with words in it left: $(grep -ao 'playing [a-z]*' "$T/log" | uniq | tr '\n' ' ')"; exit 1; }
NET=$NET_KBD
