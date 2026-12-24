# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the last pieces that said "not built yet" (read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# (in a profile of their own: what they keep isn't seen by the runs after them)
[ -d "$T/p" ] && mv "$T/p" "$T/p-before-notbuilt"
# the player's ⋯: the song's options by their button (pages.rs's menu); Esc closes them
go "look,click:870:731,look,key:Escape,look" 3.5 'menu true' 'menu false'
# … but a podcast's episode has none, and isn't liked (the page's): its ⋯ and its heart pressed, nothing
go "podcasts,look,showfind:made-up,look,look,showfound:0,look,look,showep:0,look,look,click:870:731,click:750:731,look" 7 'status ◆ podcast'
! grep -qE '^   page None \| menu true|liked 1' "$T/log" || { echo "FAILED, run $n: an episode's ⋯ or heart did something"; grep -E "^(do|   page)" "$T/log" | tail -4; exit 1; }
# Settings, every row (Advanced): every one built (Update, the last: update.rs)
go "set:Settings=Advanced,settings,look" 2.5 'unbuilt []'
# a file that won't play: on to the next, said so — the music carries on (the page's playerError, songFailed)
mkdir -p "$T/nb-files" && printf 'not a song at all' > "$T/nb-files/a-broken.mp3" && cp tests/tune.mp3 "$T/nb-files/b-tune.mp3" || exit 1
net_nb="$NET"
NET="$NET $(cygpath -m "$T/nb-files" 2>/dev/null || echo "$T/nb-files")"
go "look,look,look,look" 3 "said a-broken wouldn't play: on to the next" 'play b-tune'
grep -qE '^do look -> b-tune \| playing true \| t [0-9]' "$T/log" || { echo "FAILED, run $n: the file after the one that won't play didn't play"; grep -E "^(do|play|failed|err)" "$T/log"; exit 1; }
# … and with none after it: tried again by itself in 10 s, said so
rm "$T/nb-files/b-tune.mp3"
go "look,look" 2.5 "status ◌ it wouldn't play: trying again in 10 s"
NET="$net_nb"
# no internet, and the list goes on with what's saved here (the page's savedAhead): a playlist of three found songs, the
# third saved for offline …
go "newlist:Trip,search,type:crystal,look,look,look,result:0,addto:0,result:1,addto:0,result:2,addto:0,save:2,look,look,look,look,look,look,look" 7.5 'lists ["Trip (3)"]' 'saved 1 | '
first=$(grep -m1 '^do result:0 -> ' "$T/log" | sed -E 's/^do result:0 -> (.*) \| playing .*/\1/')
second=$(grep -m1 '^do result:1 -> ' "$T/log" | sed -E 's/^do result:1 -> (.*) \| playing .*/\1/')
third=$(grep -m1 '^do result:2 -> ' "$T/log" | sed -E 's/^do result:2 -> (.*) \| playing .*/\1/')
[ -n "$first" ] && [ -n "$second" ] && [ -n "$third" ] || { echo "FAILED, run $n: the three songs weren't played"; grep -E "^do" "$T/log"; exit 1; }
# … then with NO internet: the list played from its first song — chosen, it isn't saved: it says so and waits; the
# connection back, it's tried again by itself; Next — the second isn't saved either: on to the third, from this device
NET= go "list:0,playall,look,look,online,look,look,next,look,look,look" 6 "status ◇ offline | it plays when the internet's back" \
    "said Offline: $second isn't saved here, so on to $third" 'status ◆ saved on this device'
[ "$(grep -c "^play $first |" "$T/log")" = 2 ] || { echo "FAILED, run $n: the song waiting for the internet wasn't tried again when it was back"; grep -E "^(do|play)" "$T/log"; exit 1; }
rm -rf "$T/p"
[ -d "$T/p-before-notbuilt" ] && mv "$T/p-before-notbuilt" "$T/p"
