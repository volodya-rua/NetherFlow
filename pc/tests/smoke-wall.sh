# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Song Wall (wall.rs, scenes-wall.wgsl; read in by smoke.sh: go, $T, $NET and $EXE are its) ----------
# picked by its name in the mood menu, on a profile of its own: the song playing (the stand-in's) on it
mkdir -p "$T/sw"
T="$T/sw" go "moods,set:Background=Song Wall,look,look" 4 'bg Song Wall' 'wall 1 Crystal clear |'
# two songs found and played: the wall fills from what was played, the newest first
T="$T/sw" go "moods,set:Background=Song Wall,key:Escape,find:crystal,look,look,look,result:1,look,look,look,result:0,look,look,look,moods,look,look" 10 'bg Song Wall' 'Crystal Clear, Crystal Garden |'
# drawn, not black, and moving: two shots of it, 2.5 s apart
for at in 5 7.5; do
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/sw/p" --log "$T/sw.log" $NET --do "moods,set:Background=Song Wall,key:Escape,look" --shot "$T/sw-$at.png" --at $at --quit $((${at%.*} + 3)) ||
        { echo "FAILED: Song Wall, the app stopped answering or fell over"; exit 1; }
done
python -I - "$T/sw-5.png" "$T/sw-7.5.png" <<'PY' || { echo "FAILED: Song Wall isn't drawn, or doesn't move"; exit 1; }
import sys
import numpy as np
from PIL import Image
a, b = (np.asarray(Image.open(f).convert("RGB")).astype(float) for f in sys.argv[1:])
assert a.mean() > 4, "black: %.1f" % a.mean()
h, w = a.shape[:2]
m = (slice(h // 8, 7 * h // 8), slice(w // 8, 7 * w // 8))
edges = np.abs(np.diff(a[m].mean(2), axis=1)).mean()
assert edges > 1, "no cards: %.2f" % edges
d = np.abs(a[m] - b[m]).mean()
assert d > 0.5, "still: %.2f" % d
print("ok: Song Wall drawn (%.1f), cards (%.2f) and moving (%.2f)" % (a.mean(), edges, d))
PY
rm -rf "$T/sw"
