#!/bin/bash
# smoke.sh's core runs (its 24, and the flag that isn't one) against the Linux build, on a real Linux desktop: the
# hidden Ubuntu VM (a WSL distro, NF_VM_DISTRO — QEMU with no display and a sound card that plays into
# nothing; its guest started first with /vm/run.sh and signed in). The build and the tests' files are put in the guest
# and smoke.sh runs there in the desktop's own session: the app on the guest's screen (no one's but QEMU's), muted, its
# internet the stand-in inside the guest (tests/standin.py, on the guest's own 127.0.0.1). The parts' own runs
# (tests/smoke-<part>.sh) aren't put in.
#   bash linux-smoke.sh [noble|resolute] [installed]      (from Windows, Git Bash; build first: bash linux-build.sh)
# installed: the runs use the program the .deb put in the guest (/usr/bin/netherflow) in place of the build's (- : not)
# a part's name after it: that part's own runs (tests/smoke-<part>.sh, smoke.sh's ONLY) in place of the core runs
cd "$(dirname "$0")" || exit 1
R=${1:-noble}
if [ "$R" = guest ]; then
    # (in the guest: the desktop's display and the session's own folder; a "python" for smoke.sh's stand-in)
    export XDG_RUNTIME_DIR=/run/user/$(id -u)
    eval "$(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|DISPLAY|XAUTHORITY)=' | sed 's/^/export /')"
    mkdir -p bin && ln -sf "$(command -v python3)" bin/python && export PATH="$PWD/bin:$PATH"
    if [ "$2" = installed ]; then ln -sf /usr/bin/netherflow target/release/netherflow && echo "the installed program: $(dpkg-query -W netherflow)"; fi
    # (the guest's screen 1920 x 1080 for now: at 1280 x 800 GNOME shrinks the tests' 1280 x 800 window under its top bar,
    # and smoke.sh's clicks land beside what they press)
    DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus python3 - <<'PYEOF'
# In the guest's session: its screen set to 1920 x 1080 for now (mutter's DisplayConfig; temporary), so a 1280 x 800 test
# window fits whole under GNOME's top bar
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
call = lambda m, a, t: bus.call_sync("org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig", "org.gnome.Mutter.DisplayConfig", m, a, GLib.VariantType(t) if t else None, 0, -1, None)
serial, monitors, logical, props = call("GetCurrentState", None, "(ua((ssss)a(siiddada{sv})a{sv})a(iiduba(ssss)a{sv})a{sv})").unpack()
conn = monitors[0][0][0]
mode = next(m[0] for m in monitors[0][1] if m[1] == 1920 and m[2] == 1080)
call("ApplyMonitorsConfig", GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (serial, 1, [(0, 0, 1.0, 0, True, [(conn, mode, {})])], {})), None)
print("screen", conn, mode)
PYEOF
    echo "the desktop: ${WAYLAND_DISPLAY:+Wayland $WAYLAND_DISPLAY} ${DISPLAY:+X $DISPLAY}"
    # (no graphics card in the guest: the app's own pick there leaves the backgrounds still)
    sed -i 's/| q Extreme+/| q Off/g' smoke.sh
    # (one stream back, in order; Mesa's notes as wgpu looks at GL with no graphics card left out)
    ONLY=${3:-none} bash smoke.sh 2>&1 | grep --line-buffered -vE '^(libEGL warning: |MESA: error: ZINK: |$)'
    exit "${PIPESTATUS[0]}"
fi
[ -f ~/.netherflow-dev ] && . ~/.netherflow-dev; : "${NF_VM_DISTRO:?set it to the test VM, a WSL distro}"
G() { MSYS_NO_PATHCONV=1 wsl.exe -d "$NF_VM_DISTRO" --exec /vm/g.sh "$R" "$@"; } # (--exec: the words as they are, no shell of WSL's reading them)
B=target/x86_64-unknown-linux-gnu/release/netherflow
[ -f "$B" ] || { echo "no Linux build: bash linux-build.sh"; exit 1; }
G true || { echo "the $R guest isn't up (wsl -d $NF_VM_DISTRO -- bash /vm/run.sh $R)"; exit 1; }
W=/mnt$(pwd) # (this folder as the VM's WSL sees it)
T=(); for f in tests/standin*.py tests/tune.* ${3:+tests/smoke-$3.sh tests/*.py tests/*.ttf tests/pic* tests/spoken*}; do T+=("$W/$f"); done
G "rm -rf nf && mkdir -p nf/target/release nf/tests" &&
    G put "$W/$B" tester@127.0.0.1:nf/target/release/ &&
    G put "$W/smoke.sh" "$W/linux-smoke.sh" tester@127.0.0.1:nf/ &&
    G put "${T[@]}" tester@127.0.0.1:nf/tests/ || { echo "couldn't put the files in the guest"; exit 1; }
G "cd nf && bash linux-smoke.sh guest ${2:--} $3"
