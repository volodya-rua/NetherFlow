# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Mood swing: every mood in turn by the clock, never the cover (moods.rs; read in by smoke.sh: $T, $EXE, $NET its) ----------
# three apps started together, Mood swing picked: their colours as the mood menu says them 0, 60 and 120 s on are clearly
# other ones, and so is a patch of bare backdrop in their pictures (right of the search, above the wave: no text, no cover —
# --demo plays a pretend song with its own cover and headline in each run, so the whole picture would differ anyway)
sw=()
for at in 0 60 120; do
    mkdir -p "$T/sw$at"
    timeout 200 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/sw$at" --log "$T/sw$at.log" $NET \
        --do "set:Mood=Mood swing,rest:$((at + 2)),moods,look,key:Escape" --shot "$T/swing-$at.png" --at $((at + 7)) --quit $((at + 9)) &
    sw+=($!)
done
wait "${sw[@]}" # (these three only: the stand-in ends by itself after ten minutes, and was waited for too)
for at in 0 60 120; do
    grep -q 'mood Mood swing now Mood swing' "$T/sw$at.log" || { echo "FAILED: Mood swing not on in the run at $at s"; tail -n 20 "$T/sw$at.log"; exit 1; }
    [ -f "$T/swing-$at.png" ] || { echo "FAILED: no picture at $at s"; exit 1; }
done
cols() { grep -o 'colours #[0-9a-f]* #[0-9a-f]* #[0-9a-f]*' "$T/sw$1.log" | tail -n 1; }
echo "swing colours: 0 s $(cols 0) | 60 s $(cols 60) | 120 s $(cols 120)"
[ "$(cols 0)" != "$(cols 60)" ] && [ "$(cols 60)" != "$(cols 120)" ] && [ "$(cols 0)" != "$(cols 120)" ] || { echo "FAILED: Mood swing's colours the same a minute apart"; exit 1; }
python -I -c "
import sys
from PIL import Image
m = [list(Image.open(p).convert('RGB').crop((760, 400, 1240, 620)).resize((48, 22)).getdata()) for p in sys.argv[1:4]]
mean = [[sum(px[k] for px in d) / len(d) for k in range(3)] for d in m]
gap = lambda a, b: max(abs(x - y) for x, y in zip(a, b))
print('swing backdrop means', [[round(v) for v in c] for c in mean], 'gaps', round(gap(mean[0], mean[1]), 1), round(gap(mean[1], mean[2]), 1))
sys.exit(gap(mean[0], mean[1]) < 3 or gap(mean[1], mean[2]) < 3)" "$T/swing-0.png" "$T/swing-60.png" "$T/swing-120.png" || { echo "FAILED: Mood swing's backdrop a minute apart looks the same"; exit 1; }
[ -n "$KEEP_SHOTS" ] && cp "$T"/swing-*.png "$KEEP_SHOTS/"
echo "ok: Mood swing goes through the moods by the clock, no cover"
