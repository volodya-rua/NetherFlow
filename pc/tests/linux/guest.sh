#!/bin/bash
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The Linux app's own checks, in the test VM's guest (as tester, over SSH; put there by tests/linux/vm.sh push): the app
# the .deb installed (/usr/bin/netherflow; else the build's, B= another), in the desktop's session, its internet the
# stand-in on the guest's own 127.0.0.1, muted unless a check is of its sound. Pictures and logs into ~/nf/out.
#   guest.sh shots [name acts at] | play <secs> | mpris | discord | awake | away | notify | fonts | ask | cover | mv | mvsave |
#            pick | rows | deb | upgrade | tgz | launch | carry | takeover
# (the parts' own runs — lyrics, playfix with Next on the last song… — by linux-smoke.sh <release> installed <part>)
export XDG_RUNTIME_DIR=/run/user/$(id -u) WAYLAND_DISPLAY=wayland-0 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus
cd ~/nf || exit 1
B=${B:-/usr/bin/netherflow}; [ -x "$B" ] || B=./target/release/netherflow
mkdir -p out
T=$(mktemp -d)
case $1 in mv | mvsave) python3 tests/make_av1_mv.py "$T/mv.mp4" > /dev/null; export NETHERFLOW_MV_AV1="$T/mv.mp4" ;; esac
python3 tests/standin.py "$T/port" "$T/net.log" & SP=$!
trap 'kill $SP 2>/dev/null; rm -rf "$T"' EXIT
for i in $(seq 50); do [ -s "$T/port" ] && break; sleep 0.2; done
NET="--net http://127.0.0.1:$(cat "$T/port")"
run() { # run <name> <acts> <shot at> [more flags]: quits 2 s after its picture
    local n=$1 acts=$2 at=$3; shift 3
    timeout 240 $B --offscreen --mute --demo --size 1280x800 --profile "$T/p-$n" --log out/$n.log $NET --do "$acts" --shot out/$n.png --at "$at" --quit "$(( ${at%.*} + 2 ))" "$@" 2> out/$n.err
    echo "$n: exit $? $(ls -la out/$n.png 2>/dev/null | awk '{print $5}')"
}
case $1 in
shots) # home, a song playing (its word-timed lyrics), Settings, the mood menu, two backgrounds: a desktop window
    [ -n "$2" ] && { run "$2" "$3" "$4"; exit; }
    rm -f out/*.png
    run home "home,look" 7
    run playing "find:crystal,look,look,look,result:0,look,look,look,look,look,section:2,look,look" 9
    grep -o "lyrics Crystal Clear | [^|]* | lines [0-9]* | words [a-z]*" out/playing.log | head -1
    run settings "settings,look" 7
    run moods "moods,look" 7
    run bg-carving "set:Background=Carving,look" 9
    run bg-koi "set:Background=ASCII Koi,look" 9
    grep -h "^graphics\|graphics " out/home.log | head -2
    ;;
play) # the app heard: not muted, a song for <secs>
    timeout 240 $B --offscreen --demo --size 1280x800 --profile "$T/p-snd" --log out/snd.log $NET --do "look" --quit "${2:-20}" 2> out/snd.err
    echo "play: exit $?"; grep -E "^play |sound|engine" out/snd.log | head -5 | cut -c1-200
    ;;
mpris) # the desktop's media controls: Next and PlayPause over D-Bus, while the host presses the media keys too (vm.sh keys)
    timeout 240 $B --offscreen --mute --demo --size 1280x800 --profile "$T/p-m" --log out/mpris.log $NET --do "look" --quit 60 2> out/mpris.err & AP=$!
    sleep 14
    N=$(dbus-send --session --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.ListNames | grep -o 'org.mpris.MediaPlayer2.netherflow[^"]*' | head -1)
    echo "bus name: $N"
    P() { dbus-send --session --print-reply --dest=$N /org/mpris/MediaPlayer2 org.freedesktop.DBus.Properties.Get string:org.mpris.MediaPlayer2.Player string:$1 | grep -E 'string|int64' | head -3 | tr -s ' ' | tr '\n' ' '; echo; }
    echo "status: $(P PlaybackStatus)"; P Metadata
    dbus-send --session --print-reply --dest=$N /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player.Next > /dev/null && echo "sent Next"
    sleep 4; echo "after Next:"; P Metadata
    dbus-send --session --print-reply --dest=$N /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player.PlayPause > /dev/null && echo "sent PlayPause"
    sleep 3; echo "status: $(P PlaybackStatus)"
    touch out/mpris-ready # (the host's media keys now)
    sleep 16; echo "status after the host's keys: $(P PlaybackStatus)"; P Metadata
    wait $AP; echo "mpris: exit $?"
    grep -E "^play |^do |key" out/mpris.log | cut -c1-160 | head -30
    ;;
discord) # Discord status, the real way (its socket) against the stand-in of it
    python3 tests/discord_pipe.py "$T/dp.name" "$T/dp.log" & DP=$!
    for i in $(seq 50); do grep -qs ready "$T/dp.log" && break; sleep 0.2; done
    NETHERFLOW_DISCORD_PIPE="$(cat "$T/dp.name")" timeout 240 $B --offscreen --mute --demo --size 1280x800 --profile "$T/p-d" --log out/discord.log $NET --do "set:Discord status=On,look,look,look,look,look,look" --quit 12 2> out/discord.err
    echo "discord: exit $?"; kill $DP; grep -h "discord" out/discord.log | head -5 | cut -c1-160; cut -c1-160 "$T/dp.log"
    ;;
awake) # on the guest's own screen (no one's but QEMU's), muted: the screen held while a song plays, let go after
    timeout 240 $B --mute --demo --size 1280x800 --profile "$T/p-a" --log out/awake.log $NET --do "look" --quit 30 2> out/awake.err & AP=$!
    sleep 18
    echo "inhibited (idle) while playing: $(gdbus call --session --dest org.gnome.SessionManager --object-path /org/gnome/SessionManager --method org.gnome.SessionManager.IsInhibited 8)"
    wait $AP; echo "awake: exit $?"; sleep 2
    echo "inhibited after it closed: $(gdbus call --session --dest org.gnome.SessionManager --object-path /org/gnome/SessionManager --method org.gnome.SessionManager.IsInhibited 8)"
    ;;
away) # (by vm.sh away, whose keys hide the window and bring it back) the screen held only while the window's on it: Wayland
    # never says a window is minimised, its frames are only held back
    held() { gdbus call --session --dest org.gnome.SessionManager --object-path /org/gnome/SessionManager --method org.gnome.SessionManager.IsInhibited 8; }
    timeout 240 $B --mute --demo --size 1280x800 --profile "$T/p-w" --log out/away.log $NET --do "look" --quit 60 2> out/away.err & AP=$!
    sleep 16; ON=$(held); touch out/away-ready
    until [ -f out/away-hidden ]; do sleep 0.5; done; HID=$(held)
    until [ -f out/away-back ]; do sleep 0.5; done; BACK=$(held)
    wait $AP; echo "away: exit $? | held: on screen $ON hidden $HID back $BACK"
    [ "$ON$HID$BACK" = "(true,)(false,)(true,)" ] || { echo "FAILED: the screen isn't let go while the window is hidden, and held again after"; exit 1; }
    ;;
notify) # on the guest's own screen, not a demo (a demo's notifications go to its log alone): one notification
    timeout 20 dbus-monitor --session "interface='org.freedesktop.Notifications',member='Notify'" > out/notify-bus.txt 2>&1 & MP=$!
    sleep 1
    timeout 240 $B --mute --size 1280x800 --profile "$T/p-n" --log out/notify.log $NET --do "look,look,island:notify:NetherFlow on Linux" --quit 14 2> out/notify.err
    echo "notify: exit $?"; sleep 1; kill $MP 2>/dev/null
    grep -A6 "member=Notify" out/notify-bus.txt | grep string | head -4
    ;;
fonts) # the system's fonts and the user's own: Orbitron put in ~/.local/share/fonts as a user does
    mkdir -p ~/.local/share/fonts && cp tests/font-added.ttf ~/.local/share/fonts/Orbitron-wght.ttf && fc-cache -f
    echo "fc-list: $(fc-list --format '%{file}\n' | wc -l) files"
    run fonts "settings,set:Settings=Advanced,look,set:Lyrics font=Your PC's fonts…,look,look,look,look,look" 6
    grep -o "pcfonts open .*" out/fonts.log | tail -1 | cut -c1-400
    run fonts2 "pcfonts,look,look,look,pcfontsfind:orbi,look,look,pcfontspick:Orbitron,look,look" 6
    grep -o "pcfonts open .*" out/fonts2.log | grep -E "shown 1|did" | tail -2 | cut -c1-300
    ls "$T/p-fonts2/fonts"
    rm ~/.local/share/fonts/Orbitron-wght.ttf && fc-cache -f
    ;;
ask) # a notification with Accept and Reject (Listen together), its Accept pressed as the desktop says it: the link back in the app
    dbus-monitor "interface='org.freedesktop.Notifications'" "type='method_return'" > out/ask-mon.txt 2>&1 & DM=$!
    run ask "island:ask:Tester wants to listen together,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look,look" 12 &
    AP=$!; sleep 7
    S=$(grep "member=Notify" out/ask-mon.txt | tail -1 | grep -o "serial=[0-9]*" | head -1 | cut -d= -f2)
    ID=$(grep -A1 "reply_serial=$S\b" out/ask-mon.txt | grep -o "uint32 [0-9]*" | head -1 | cut -d' ' -f2)
    echo "the desktop's number for it: $ID"
    dbus-send --session --type=signal /org/freedesktop/Notifications org.freedesktop.Notifications.ActionInvoked uint32:${ID:-0} string:netherflow://knock/accept/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef
    wait $AP; kill $DM
    grep -E "^ask |link |again" out/ask.log | cut -c1-200
    grep -E "Accept|Reject|knock" out/ask-mon.txt | head -6 | cut -c1-160
    ;;
cover) # the desktop's media controls given the cover as a file of this computer's
    run cover "look" 12 &
    AP=$!; sleep 10
    N=$(dbus-send --session --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.ListNames | grep -o 'org.mpris.MediaPlayer2.netherflow[^"]*' | head -1)
    U=$(dbus-send --session --print-reply --dest=$N /org/mpris/MediaPlayer2 org.freedesktop.DBus.Properties.Get string:org.mpris.MediaPlayer2.Player string:Metadata | grep -A1 artUrl | grep -o 'string "[^"]*"' | tail -1)
    echo "artUrl: $U"; F=$(echo "$U" | sed 's/string "file:\/\///; s/"$//'); file "$F" | cut -c1-120
    wait $AP; echo "after it closed: $(ls $XDG_RUNTIME_DIR/netherflow 2>/dev/null | wc -l) cover files"
    ;;
mv) # Extreme lyrics' music video: the stand-in's AV1 one (software graphics keep Extreme off: B= a build that lets it, NF_TEST_NOT_STILL)
    NF_TEST_NOT_STILL=1 timeout 240 $B --offscreen --mute --demo --size 1920x1080 --profile "$T/p-mv" --log out/mv.log $NET --do "set:Background quality=Extreme,set:Extreme lyrics=Music video,find:crystal,look,look,look,result:0,look,look,seek:0.085,look,look,look,look,look,look,look,look,look,look,seek:0.3,look,look,look,look,look,look" --shot out/mv.png --at ${2:-40} --quit ${3:-44} 2> out/mv.err
    echo "mv: exit $?"; grep -E "mv (found|stream|opened|first|decoded|caught|failed|no stream|none)|^   mv showing" out/mv.log | sort | uniq -c | sort -rn | head -14 | cut -c1-200
    echo "frames shown: $(grep -c '^   mv showing' out/mv.log)"
    ;;
mvsave) # Download music videos: the video saved with the song, then played from there with no stream
    F="NF_TEST_NOT_STILL=1 timeout 240 $B --offscreen --mute --demo --size 1920x1080 --profile $T/p-s $NET"
    eval $F --log out/mvs1.log --do "set:Extreme\ lyrics=Off,set:Download\ music\ videos=On,search,type:crystal,look,look,look,save:0,look,look,look,look,look,look,look,look,look,look,look,look" --quit 9 2>/dev/null
    grep -E "saved [0-9]" out/mvs1.log | tail -1 | cut -c1-120; ls -la $T/p-s/saved | grep mv | cut -c25-200
    eval $F --log out/mvs2.log --do "find:crystal,look,look,look,result:0,look,look,set:Extreme\ lyrics=Music\ video,seek:0.085,look,look,look,look,look,look,set:Extreme\ lyrics=Off" --quit 8 2>/dev/null
    grep -E "mv (from|first|opened|stream)" out/mvs2.log | head -5 | cut -c1-160
    ;;
pick) # on the guest's screen (muted): the mood menu's Pictures with none kept opens the desktop's file box (vm.sh filebox types into it)
    timeout 120 $B --mute --demo --size 1280x800 --profile "$T/p-pick" --log out/pick.log $NET --do "moods,look,look,set:Background=Pictures$(printf ',look%.0s' $(seq 36))" --quit 45 2> out/pick.err
    echo "pick: exit $?"; grep -iE "picture|picked|adding" out/pick.log | grep -v "^   page" | head -6 | cut -c1-160; ls "$T/p-pick/pictures" 2>&1 | head -3
    ;;
rows) # Settings' rows that say "not built yet" here
    run rows "settings,set:Settings=Advanced,look,look" 5 > /dev/null; grep -o 'unbuilt .*' out/rows.log | tail -1 | cut -c1-800
    ;;
deb) # the .deb installed as a user installs it, its entry checked, its program run
    sudo dpkg -i ~/nf/pkg/NetherFlow-*-amd64.deb 2>&1 | tail -1
    dpkg -L netherflow | grep -E "bin/|desktop$"; desktop-file-validate /usr/share/applications/netherflow.desktop && echo "desktop file valid"
    echo "netherflow:// opens with: $(xdg-mime query default x-scheme-handler/netherflow)"
    B=/usr/bin/netherflow run deb "home,look" 7
    ;;
tgz) # the .tar.gz unpacked into ~/.local, for this user alone; then taken out again (the .deb's stays the one in use)
    tar -xzf ~/nf/pkg/NetherFlow-*-x86_64.tar.gz -C ~/.local --strip-components=1 && ls -la ~/.local/bin/netherflow | cut -c1-80
    update-desktop-database ~/.local/share/applications; gio mime x-scheme-handler/netherflow | head -1
    desktop-file-validate ~/.local/share/applications/netherflow.desktop && echo "desktop file valid"
    B=~/.local/bin/netherflow run tgz "home,look" 7
    tar -tzf ~/nf/pkg/NetherFlow-*-x86_64.tar.gz | sed -n 's#^[^/]*/\(.*[^/]\)$#\1#p' | (cd ~/.local && xargs rm -f); update-desktop-database ~/.local/share/applications
    ;;
upgrade) # this .deb over 1.6.5's, as a person updates, then started from the desktop's app list. 1.6.5's .deb a stand-in
    # whose link is made and taken away as electron-builder 26.15.3's own scripts (v1.6.5's) do: its postrm, run as it's
    # replaced, after this one's files are in, takes /usr/bin/netherflow away; this one's postinst puts it back
    O=$T/old; mkdir -p "$O/DEBIAN" "$O/opt/NetherFlow"
    printf '#!/bin/sh\nsleep 600\n' > "$O/opt/NetherFlow/netherflow"; chmod 755 "$O/opt/NetherFlow/netherflow"
    printf 'Package: netherflow\nVersion: 1.6.5\nArchitecture: amd64\nMaintainer: t <t@t>\nDescription: 1.6.5 stand-in\n' > "$O/DEBIAN/control"
    printf '#!/bin/bash\nupdate-alternatives --install /usr/bin/netherflow netherflow /opt/NetherFlow/netherflow 100\n' > "$O/DEBIAN/postinst"
    printf '#!/bin/bash\nupdate-alternatives --remove netherflow /opt/NetherFlow/netherflow\n' > "$O/DEBIAN/postrm"
    chmod 755 "$O/DEBIAN/postinst" "$O/DEBIAN/postrm"; dpkg-deb --root-owner-group -b "$O" "$T/old.deb" > /dev/null
    sudo dpkg --purge netherflow > /dev/null 2>&1; sudo dpkg -i "$T/old.deb" > /dev/null 2>&1
    A=$(readlink /usr/bin/netherflow); echo "1.6.5: /usr/bin/netherflow -> $A" # (update-alternatives' own link: it went in)
    sudo dpkg -i ~/nf/pkg/NetherFlow-*-amd64.deb > /dev/null 2>&1; echo "over it: exit $?"
    echo "then: $(dpkg-query -W -f '${Version}' netherflow) | /usr/bin/netherflow -> $(readlink /usr/bin/netherflow) | as a command: $(command -v netherflow || echo none)"
    D=$(ip route show default | head -1); sudo ip route del default # (no real internet for it meanwhile)
    gtk-launch netherflow > out/upgrade.err 2>&1 & sleep 15 # (the app's own words kept apart from this check's)
    P=$(pgrep -n -x netherflow); E=$(readlink /proc/$P/exe 2>/dev/null); echo "from the app list: pid $P, $E"
    kill $P 2>/dev/null; sleep 2; sudo ip route add $D
    [ "$A" = /etc/alternatives/netherflow ] && [ -n "$P" ] && [ "$E" = /opt/NetherFlow/netherflow ] && [ "$(command -v netherflow)" = /usr/bin/netherflow ] && echo "upgrade: all right"
    ;;
launch) # started from the desktop's own app list, as a person does (on the guest's screen only), a link opened, then closed
    D=$(ip route show default | head -1); sudo ip route del default # (no real internet for it: the guest's way out taken away meanwhile)
    gtk-launch netherflow & sleep 15
    P=$(pgrep -n -x netherflow); echo "running: pid $P, $(tr '\0' ' ' < /proc/$P/cmdline)"
    rm -f ~/nf/out/launch-*; touch ~/nf/out/launch-pre; sleep 5
    xdg-open "netherflow://code/NF1-test"; sleep 4; echo "still one: $(pgrep -c -x netherflow)"
    touch ~/nf/out/launch-ready; sleep 6; kill $P; sleep 2; echo "after close: $(pgrep -c -x netherflow)"
    sudo ip route add $D; echo "route back: $(ip route show default | head -1)"
    ;;
takeover) # 1.6.5's library where Electron keeps it on Linux (~/.config/NetherFlow: current_app.py's stand-in, never a
    # person's), a real start in a home of its own (no test folder): asked by itself, brought over, all of it checked —
    # with no internet at all (a shared list syncing: the app's own work after it, not this), and over before the imported
    # lists' own pass 20 s in (bridge_auto: it finishes the list 1.6.5 cut short, as meant — smoke-gapfix-b.sh's)
    H="$T/home"; mkdir -p "$H/.config"
    python3 -I tests/current_app.py make "$H/.config" electron-whole || { echo "takeover: no stand-in"; exit 1; }
    rm -f out/takeover.log
    HOME="$H" XDG_CONFIG_HOME= XDG_DATA_HOME= timeout 240 $B --mute --size 1280x800 --log out/takeover.log --net 127.0.0.1:9 --do "look,look,takeover:yes,look,look,look" --quit 14 2> out/takeover.err
    echo "takeover: exit $?"; grep -E "^takeover|takeover (done|why)" out/takeover.log | head -4 | cut -c1-240
    python3 -I tests/current_app.py check "$H/.local/share/NetherFlow-Native" electron-whole && echo "takeover: all of it here"
    ;;
carry) # "Play to carry on": the last song back as it was left, its words round the song, level at the top of each lap
    timeout 240 $B --offscreen --mute --demo --size 1280x800 --profile "$T/p-c" --log out/carry0.log $NET --do "find:crystal,look,look,look,result:0,look,look,look,look,seek:0.4,look,look" --quit 7 2> /dev/null
    for at in ${2:-1.2 1.6 2.0 3.6}; do
        timeout 240 $B --offscreen --mute --size 1280x800 --profile "$T/p-c" --log out/carry-$at.log $NET --do "look" --shot out/carry-$at.png --at "$at" --quit "$(echo "$at + 1" | bc)" 2> /dev/null
        echo "carry at $at: exit $? $(grep -o 'Play to carry on[^"|]*' out/carry-$at.log | head -1)"
    done
    ;;
esac
