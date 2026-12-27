#!/bin/bash
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The Linux app's checks from the test VM's side (a WSL distro, NF_VM_DISTRO; its
# guest started first, signed in: wsl -d $NF_VM_DISTRO -- bash /vm/run.sh noble). Nothing on the PC's screen or speakers:
# the guest's picture by QMP's screendump, its sound by wavcapture into a file. Results into pc/target/linux-test.
# From Windows (Git Bash):  MSYS_NO_PATHCONV=1 wsl.exe -d "$NF_VM_DISTRO" -u root -- bash /mnt/c/…/pc/tests/linux/vm.sh <what>
#   pkg | push | snd [secs] | keys | away | shot <name> | get | launch | filebox | <a guest.sh check>     (R=resolute: 26.04)
R=${R:-noble}; G() { /vm/g.sh $R "$@"; }
W=$(cd "$(dirname "$0")/../.." && pwd) # (pc/, as this WSL sees it)
S=$W/target/linux-test; mkdir -p "$S"
qmp() { printf '%s\n' '{"execute":"qmp_capabilities"}' "$1" | socat -t 2 - UNIX-CONNECT:/vm/$R.qmp > /dev/null; }
hmp() { printf '%s\n' "$1" | socat -t 2 - UNIX-CONNECT:/vm/$R.hmp > /dev/null; }
key() { local k; for q in "$@"; do k="$k${k:+,}{\"type\":\"qcode\",\"data\":\"$q\"}"; done; qmp "{\"execute\":\"send-key\",\"arguments\":{\"keys\":[$k]}}"; } # (several: held down together)
shot() { qmp "{\"execute\":\"screendump\",\"arguments\":{\"filename\":\"/vm/$R-$1.png\",\"format\":\"png\"}}"; sleep 1; cp /vm/$R-$1.png "$S/"; }
case $1 in
pkg) # the .deb and the .tar.gz, from the Linux build (linux-build.sh)
    rm -rf /var/tmp/nf-out; OUT=/var/tmp/nf-out bash "$W/linux/package.sh" > /dev/null && cp /var/tmp/nf-out/* "$S/" && ls -la /var/tmp/nf-out | tail -2
    ;;
push) # the build, the packages and the tests' files into the guest's ~/nf
    G "rm -rf nf && mkdir -p nf/target/release nf/tests nf/pkg" &&
        G put "$W/target/x86_64-unknown-linux-gnu/release/netherflow" tester@127.0.0.1:nf/target/release/ &&
        G put "$W/tests/linux/guest.sh" tester@127.0.0.1:nf/ &&
        G put /var/tmp/nf-out/* tester@127.0.0.1:nf/pkg/ &&
        G put "$W"/tests/*.py "$W"/tests/*.ttf "$W"/tests/tune.* "$W"/tests/pic* tester@127.0.0.1:nf/tests/ && echo pushed
    ;;
snd) # the guest's sound card recorded while the app plays, unmuted (guest.sh play)
    rm -f /vm/$R-snd.wav
    hmp "wavcapture /vm/$R-snd.wav a0 48000 16 2"
    G "bash nf/guest.sh play ${2:-20}"
    hmp "stopcapture 0"
    cp /vm/$R-snd.wav "$S/" && ls -la "$S/$R-snd.wav" | awk '{print $5 " bytes recorded (python tests/linux/wav.py target/linux-test/'$R'-snd.wav)"}'
    ;;
keys) # the keyboard's media keys pressed on the guest (QEMU's keyboard) while guest.sh mpris runs
    for i in $(seq 120); do G "test -f nf/out/mpris-ready" && break; sleep 1; done
    key audioplay; sleep 4; key audionext; sleep 4; echo "keys pressed"
    ;;
away) # guest.sh away: the window hidden (Super+H) and brought back (Alt+Tab) while a song plays
    G "rm -f nf/out/away-*; bash nf/guest.sh away" & P=$!
    for i in $(seq 90); do G "test -f nf/out/away-ready" && break; sleep 1; done
    key meta_l h; sleep 9; G "touch nf/out/away-hidden"; sleep 2; key alt tab; sleep 5; G "touch nf/out/away-back"
    wait $P
    ;;
shot)
    shot "$2"
    ;;
get) # the guest's pictures and logs
    rm -rf "$S/out"; mkdir -p "$S/out"; G "cd nf/out && tar cf - ." | tar xf - -C "$S/out" && ls "$S/out" | wc -l
    ;;
launch) # started from the desktop's app list: the guest's screen before and after a netherflow:// link
    G "rm -f nf/out/launch-*; bash nf/guest.sh launch" & L=$!
    for i in $(seq 60); do G "test -f nf/out/launch-pre" && break; sleep 1; done
    shot launch0
    for i in $(seq 60); do G "test -f nf/out/launch-ready" && break; sleep 1; done
    shot launch
    wait $L
    ;;
filebox) # the desktop's file box seen and used on the guest's screen (QEMU's keyboard types a path), then closed
    G "bash nf/guest.sh pick" & P=$!
    sleep 22; shot fc1
    for c in $(echo "/home/tester/nf/tests/pic-qr.png" | grep -o .); do
        case $c in /) key slash ;; .) key dot ;; -) key minus ;; *) key $c ;; esac
    done
    sleep 1; shot fc2; key ret; sleep 8; shot fc3
    wait $P
    ;;
*)
    G "bash nf/guest.sh $*"
    ;;
esac
