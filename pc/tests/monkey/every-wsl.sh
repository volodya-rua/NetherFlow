#!/bin/bash
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# every.py's Linux runs, headless and silent in WSL: the app's window on nullwl.py's compositor, which shows nothing
# (WSLg's own display is the user's screen), its sound into ALSA's null device, no PulseAudio (WSLg's reaches the
# speakers), no session bus, a profile of its own, gone after the run.
#   every-wsl.sh <seconds at most> <the Linux build> <its words...>      (every.py --wsl starts nullwl.py first)
T=$1; B=$2; shift 2
unset DISPLAY
export WAYLAND_DISPLAY=${NF_WAYLAND:-/tmp/nf-every-wl/wayland-every}
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/nf-every-xdg.XXXXXX)
[ -f /tmp/nf-every-alsa.conf ] || printf 'pcm.null {\n    type null\n}\n' > /tmp/nf-every-alsa.conf
export ALSA_CONFIG_PATH=/tmp/nf-every-alsa.conf NETHERFLOW_ALSA_DEVICE=null NETHERFLOW_SOUND_MUTE=1 PULSE_SERVER=unix:/nonexistent
export NETHERFLOW_NO_MEDIA_BOX=1 NETHERFLOW_LAYOUT=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent
# (the sound libraries the app opens, where this WSL has them: libasound, libopus)
export LD_LIBRARY_PATH=${NF_LIBS:-/var/tmp/nf-libs/usr/lib/x86_64-linux-gnu}
P=$(mktemp -d /tmp/nf-every-prof.XXXXXX)
timeout -k 5 "$T" "$B" "$@" --profile "$P"
rc=$?
rm -rf "$P" "$XDG_RUNTIME_DIR"
exit $rc
