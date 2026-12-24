# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- ASCII Hands (scenes-word.wgsl; read in by smoke.sh: go, $T and $EXE are its) ----------
# picked by its name in the mood menu, and found by its search line
go "moods,set:Background=ASCII Hands,look,look" 4 'bg ASCII Hands'
go "moods,key:ctrl+f,type:ascii h,look,look" 3.5 'find moods "ascii h" | found 1'
# drawn, not black, and moving: two shots of it, 2.5 s apart, with the window's middle (the hands' gap) unlike
for at in 4 6.5; do
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/ah" --log "$T/ah.log" $NET --do "moods,set:Background=ASCII Hands,key:Escape,look" --shot "$T/ah-$at.png" --at $at --quit $((${at%.*} + 3)) ||
        { echo "FAILED: ASCII Hands, the app stopped answering or fell over"; exit 1; }
done
python -I - "$T/ah-4.png" "$T/ah-6.5.png" <<'PY' || { echo "FAILED: ASCII Hands isn't drawn, or doesn't move"; exit 1; }
import sys
import numpy as np
from PIL import Image
a, b = (np.asarray(Image.open(f).convert("RGB")).astype(float) for f in sys.argv[1:])
assert a.mean() > 4, "black: %.1f" % a.mean()
h, w = a.shape[:2]
m = (slice(h // 4, 3 * h // 4), slice(w // 4, 3 * w // 4))
d = np.abs(a[m] - b[m]).mean()
assert d > 1.5, "still: %.2f" % d
print("ok: ASCII Hands drawn (%.1f) and moving (%.2f)" % (a.mean(), d))
PY
