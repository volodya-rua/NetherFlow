# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Halftone (scenes-water.wgsl; read in by smoke.sh: go, $T and $EXE are its) ----------
# picked by its name in the mood menu
go "moods,set:Background=Halftone,look,look" 4 'bg Halftone'
# drawn, not black, as dots (a fine screen: next pixels often far apart), and moving: two shots of it, 2.5 s apart
for at in 4 6.5; do
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/ht" --log "$T/ht.log" $NET --do "moods,set:Background=Halftone,key:Escape,look" --shot "$T/ht-$at.png" --at $at --quit $((${at%.*} + 3)) ||
        { echo "FAILED: Halftone, the app stopped answering or fell over"; exit 1; }
done
python -I - "$T/ht-4.png" "$T/ht-6.5.png" <<'PY' || { echo "FAILED: Halftone isn't drawn, isn't dots, or doesn't move"; exit 1; }
import sys
import numpy as np
from PIL import Image
a, b = (np.asarray(Image.open(f).convert("RGB")).astype(float) for f in sys.argv[1:])
assert a.mean() > 4, "black: %.1f" % a.mean()
h, w = a.shape[:2]
m = (slice(h // 4, 3 * h // 4), slice(w // 2, w - 40))
L = a[m].mean(2)
lit = L > 30
dots = np.abs(np.diff(L, axis=1))[lit[:, 1:]].mean() if lit.any() else 0
assert dots > 6, "no dots: %.1f" % dots
d = np.abs(a[m] - b[m]).mean()
assert d > 1.5, "still: %.2f" % d
print("ok: Halftone drawn (%.1f), as dots (%.1f) and moving (%.2f)" % (a.mean(), dots, d))
PY
