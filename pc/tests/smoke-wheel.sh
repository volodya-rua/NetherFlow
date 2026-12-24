# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Wheel mode (a phone's: phone/panels/more/over.rs; Kotlin's Wheel.kt draws and turns it) ----------
# Read in by smoke.sh: its $EXE, $T, $NET, n and the stand-in for the internet. As a phone, in a profile of its own (wh).
# A playlist of the demo's songs, one of them liked; Wheel mode opened by its row (Settings › Car › Wheel mode › Start);
# a song picked in Liked plays that list (its one song), in Songs every song of the library (the first by name);
# Shuffle songs plays one of them all; Back closes it.
wh_go() {
    local acts="$1" secs="$2"
    shift 2
    n=$((n + 1))
    rm -f "$T/log"
    NETHERFLOW_PHONE=2.625 timeout 180 "$EXE" --offscreen --mute --demo --size 412x915 --profile "$T/wh" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^do " "$T/log" | tail -n 30; exit 1; }
    done
    echo "ok $n: $acts"
}
wh_go "newlist:Road songs,addall:0,like,phone:own:Wheel mode=Start,look,phone:wheel:L:0,look,phone:wheel:S:0,look,phone:wheel:shuffle,look,phone:back,look" 9 \
    'do phone:wheel:L:0 -> Crystal clear | playing true | t 0.0 / 24.0 | qi 0 of 1 |' \
    'do phone:wheel:S:0 -> A very long name for a song that will not fit in the row it is given, not even nearly | playing true | t 0.0 / 24.0 | qi 0 of 8 |' \
    'do phone:wheel:shuffle -> '
