# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Beat style › Classic: the record on a turntable (cover.rs; read in by smoke.sh: go and $T are its) ----------
# the Cover view in Classic while a song plays: the arm on the record, the record at speed; paused, the arm lifted, swung
# out and set down on its rest, the record stopped (2 s on: five looks 0.4 s apart); played again, back on the record
go "set:Show=Cover,set:Beat style=Classic,look,key:Space,look,look,look,look,look,key:Space,look,look,look,look,look" 9.5 'classic arm 1.00 | lift 0.00 | speed 1.00' 'classic arm 0.00 | lift 0.00 | speed 0.00'
arms=($(awk '/^do look/ { w = 1; next } w && /classic arm/ { match($0, /classic arm [0-9.-]+/); print substr($0, RSTART + 12, RLENGTH - 12); w = 0 }' "$T/log"))
[ "${arms[0]} ${arms[5]} ${arms[10]}" = "1.00 0.00 1.00" ] || { echo "FAILED: Classic's arm should be on the record, at its rest when paused, back on when played: ${arms[*]}"; exit 1; }
echo "ok: Classic's arm on the record, out to its rest on pause, back on play (${arms[*]})"
