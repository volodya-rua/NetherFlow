# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Redline's race (read in by smoke.sh: it uses its go, $T and $NET). The race without the theme (--race): it loads as
# the demo's song plays — its programs and the five cars on the graphics card, Settings › 3D race saying how far it's
# got and then that it's ready — then each of the eight circuits is made and drawn in turn (its buildings, trees and
# people built), the field racing on it, the film cutting. Then a race left to run: passes made as the seconds go.
# Out of sight under a full page and the Visualiser; back after.
OLD=$NET
w=look,look,look,look,look
NET="$OLD --race monza"
go "settings,look,look,look,look,look,look,look,look,look,look,look,look,key:Escape,$w,race:spa,$w,race:suzuka,$w,race:interlagos,$w,race:nurburgring,$w,race:zandvoort,$w,race:imola,$w,race:redbullring,$w,race:monza,$w,$w,$w,$w,$w,$w" 40 \
    'row Loading the' 'race Ready: 5 cars on 8 circuits. It shows as a song plays. | on true | shown true' \
    '| row Ready: 5 cars on 8 circuits. It shows as a song plays.' \
    'race cars 6 | Porsche 911 (930) Turbo · Lamborghini Revuelto · Ford Mustang "Hoonicorn" · Lamborghini Temerario · BMW M4 CSL · Porsche 911 (930) Turbo | wheels [4, 4, 4, 5, 7] | lamps [4, 4, 4, 4, 4]' \
    'race track spa | ' 'race track suzuka | ' 'race track interlagos | ' 'race track nurburgring | ' 'race track zandvoort | ' 'race track imola | ' 'race track redbullring | ' 'race track monza | '
for k in spa monza suzuka interlagos nurburgring zandvoort imola redbullring; do
    grep -qE "race track $k \| [1-9][0-9]* buildings .*, [1-9][0-9]* trees .* [1-9][0-9]* people" "$T/log" || { echo "FAILED, run $n: $k wasn't built round its track"; grep "race track" "$T/log" | tail -n 3; exit 1; }
done
# (drawn every frame it's seen, at its full size: the frames counted rise with the steps; the film cut more than once)
drew=$(grep -oE "drew [0-9]+" "$T/log" | tail -n 1 | cut -d' ' -f2)
[ "${drew:-0}" -gt 300 ] || { echo "FAILED, run $n: the race drew $drew frames in 40 s"; grep "race shot" "$T/log" | tail -n 3; exit 1; }
[ "$(grep -oE "race shot [a-z]+" "$T/log" | sort -u | wc -l)" -gt 2 ] || { echo "FAILED, run $n: the film never cut to another shot"; exit 1; }
# a race left to run on one circuit (the song taken back near its end: a new song lines the field up again, as the
# page's does): the field lined up two by two, the quicker cars catching the slower and getting past
go "$w,$w,$w,$w,$w,$w,$w,$w,$w,seek:0.08,$w,$w,$w,$w,$w,$w,$w,$w,$w,look,seek:0.08,$w,$w,$w,$w,$w" 49 'race track monza | '
grep -qE "overtakes [1-9]" "$T/log" || { echo "FAILED, run $n: nobody overtook in 45 s"; grep "race shot" "$T/log" | tail -n 3; exit 1; }
grep "race shot" "$T/log" | tail -n 1
# once it's shown: a full page over it (Search), then the Visualiser — out of sight each time, its last frame faded
# out; back as they close; the shots asked for by name, a chorus (quick cuts)
go "$w,$w,$w,search,look,look,back,look,look,set:Show=Visualiser,look,look,set:Show=Lyrics,racekind:drop,raceshot:orbit,look,raceshot:roof,look,raceshot:heli,look,raceshot:,look,look,look" 16 \
    'page Some(Search)' 'race shot orbit | part drop |' 'race shot roof |' 'race shot heli |' 'shown true | fade 1.00'
awk '/   race .*shown true/ { if (s % 2 == 0) s++ } /   race .*shown false \| fade 0\.00/ { if (s % 2 == 1) s++ } END { exit s < 5 }' "$T/log" || { echo "FAILED, run $n: the race wasn't hidden under Search and the Visualiser, and back after"; grep -E "   race .*shown" "$T/log" | cut -c1-100; exit 1; }
# Drive mode's solid screen over the whole window: the race out of sight under it (nothing raced or drawn there), back
# as Drive mode closes
go "$w,$w,$w,drive,look,look,look,driveexit,look,look,look" 12 'shown true | fade 1.00'
awk '/^do drive/ && !/driveexit/ { d = 1 } /^do driveexit/ { if (d == 2) d = 3 } d == 1 && /   race .*shown false \| fade 0\.00/ { d = 2 } d == 3 && /   race .*shown true/ { d = 4 } END { exit d < 4 }' "$T/log" || { echo "FAILED, run $n: the race wasn't hidden under Drive mode, and back after"; grep -E "^do |   race .*shown" "$T/log" | cut -c1-100 | tail -n 20; exit 1; }
NET=$OLD
# no theme kept (a profile of its own, never given one: Redline comes with the themes), on Extreme+ with the song
# playing, Settings opened: no race, nothing loaded — the race says nothing in the log till it's on or loading
mv "$T/p" "$T/p-kept"
go "set:Background quality=Extreme+,settings,look,key:Escape,moods,look,look" 4 'q Extreme+ |'
grep -q "   race " "$T/log" && { echo "FAILED, run $n: the race came on with no theme kept"; grep "   race " "$T/log" | head -n 3; exit 1; }
rm -rf "$T/p"
mv "$T/p-kept" "$T/p"
