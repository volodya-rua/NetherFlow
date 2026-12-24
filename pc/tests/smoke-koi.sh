# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- ASCII Koi (scenes-water.wgsl; read in by smoke.sh: go and $T are its) ----------
# picked from the mood menu it's the background, found by its name in the menu's search; drawn (not black) and moving:
# two shots three seconds apart differ
go "moods,key:ctrl+f,type:koi,look,look,key:Escape,set:Background=ASCII Koi,look" 3.5 'find moods "koi" | found 1' 'bg ASCII Koi'
NET0=$NET
for at in 5 8; do
    NET="$NET0 --shot $T/koi-$at.png --at $at"
    go "moods,set:Background=ASCII Koi,stage,look" $((at + 2)) 'bg ASCII Koi'
done
NET=$NET0
python -I -c "
import sys
from PIL import Image, ImageChops
a, b = (Image.open(p).convert('L').resize((320, 200)) for p in sys.argv[1:3])
lit = sum(v > 40 for v in a.getdata()) / (320 * 200)
moved = sum(v > 12 for v in ImageChops.difference(a, b).getdata()) / (320 * 200)
print('koi lit', round(lit, 3), 'moved', round(moved, 3))
sys.exit(lit < .1 or moved < .05)" "$T/koi-5.png" "$T/koi-8.png" || { echo "FAILED: ASCII Koi black or still"; exit 1; }
go "moods,set:Background=Smoke,look" 2 'bg Smoke'
echo "ok: ASCII Koi listed, found, drawn and moving"
