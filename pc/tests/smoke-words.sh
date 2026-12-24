# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The words part's runs (lyrics timed by the word, on this computer — lyrics/words.rs), read in by smoke.sh: they use its $T,
# $EXE and n. As smoke-left-j.sh's, they need the voice pack's files on this computer (never downloaded) and Windows' own
# text-to-speech; the stand-in serves the test song (tests/spoken.webm: ten lines said over a tune, each line's true start in
# spoken.txt, each word's true start in spoken-words.txt) as every stream, and Tide and Tether's plain lyrics.
vp_files="${NETHERFLOW_VOICE_FILES:-$HOME/netherflow-test-files/voice}"
command -v powershell.exe >/dev/null && [ -f "$vp_files/encoder_model_quantized.onnx" ] || { echo "words: skipped (no Windows here, or no copy of the voice pack's files on this computer)"; return 0; }
WD_T=$T WD_NET=$NET
T=$WD_T/words
mkdir -p "$T/lj" "$T/p/voice"
cp tests/standin*.py "$T/lj/" && cp tests/spoken.webm "$T/lj/tune.webm" || exit 1
for f in encoder_model_quantized.onnx decoder_model_merged_quantized.onnx vocab.json merges.txt generation_config.json; do
    cp "$vp_files/$f" "$T/p/voice/" || exit 1
done
NETHERFLOW_SPOKEN=1 python "$T/lj/standin.py" "$T/lj/port" "$T/lj/net.log" &
WD_STANDIN=$!
trap 'kill $STANDIN $WD_STANDIN 2>/dev/null; rm -rf "$WD_T"' EXIT
timeout 10 bash -c "until [ -s '$T/lj/port' ]; do :; done" || { echo "FAILED: words' stand-in for the internet didn't start"; exit 1; }
NET="--net http://127.0.0.1:$(cat "$T/lj/port")"

# wdgo <profile> <presses> <seconds> <what the log must say>…
wdgo() {
    local prof="$1" acts="$2" secs="$3"
    shift 3
    n=$((n + 1))
    rm -f "$T/log"
    timeout 240 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET --do "$acts" --quit "$secs" 2>"$T/err" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; tail -5 "$T/err"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|   lyrics|   voice|voice|play )" "$T/log" | tail -n 60; exit 1; }
    done
    [ -n "$KEEP" ] && cp "$T/log" "$KEEP"
    echo "ok $n: ${acts:0:60}…"
}
wdlooks() { printf 'look,%.0s' $(seq "$1") | sed 's/,$//'; }

# the plain lyrics timed by the line, then by the word (shown word by word), each word's start heard near where it's said
wdgo p "find:tide and tether,look,look,look,result:0,look,look,look,view,$(wdlooks 60)" 40 \
    'lyrics listen timed | ' 'lyrics words timed | ' 'words true' # (not the 'timing' between: done in 0.3 s, it can fall between two looks)
got=$(grep -m1 "lyrics words timed" "$T/log" | sed 's/.* | at //')
# (how far each word's start is from the true one, in tests/spoken-words.txt: the middle one's, and how many are within a third of a second)
python - "$got" tests/spoken-words.txt <<'PY' || { echo "FAILED, run $n: words timed too far from where they're said (heard at $got)"; exit 1; }
import sys
got = [x.split("-")[0] for r in sys.argv[1].split(" / ") for x in r.split()]
true = [l.split("\t")[0] for l in open(sys.argv[2]) if l.strip()]
assert len(got) <= len(true)
# (a line left as it was has no words: only the lines timed are measured)
rows, k = [], 0
for r in sys.argv[1].split(" / "):
    ws = r.split()
    if ws:
        rows += [abs(float(w.split("-")[0]) - float(t)) for w, t in zip(ws, true[k:k + len(ws)])]
    k += len(r.split()) or 0
print("words timed:", len(rows), "of", len(true), "| median %.2f s" % sorted(rows)[len(rows) // 2], "| within 0.2 s:", sum(r <= 0.2 for r in rows))
sys.exit(0 if len(rows) >= 40 and sorted(rows)[len(rows) // 2] <= 0.25 and sum(r <= 0.35 for r in rows) >= 0.75 * len(rows) else 1)
PY
# (started again) kept for the song: its words at once, nothing listened to again
wdgo p "find:tide and tether,look,look,look,result:0,look,look,look,view,look,seek:0.3,look,look" 8 \
    'lyrics words kept' 'words true'
! grep -q "lyrics words timing" "$T/log" || { echo "FAILED, run $n: words timed before were timed again"; exit 1; }
# (the voice pack here is the older one, so the app asks to update it as it starts: Later first, or the question keeps
# the keys from Search's box)
# (a profile of its own) the song downloaded, then played from its download: its lines and words heard all the same —
# before 15 Dec a downloaded song was never listened to, its words spread by the song's pace (the user's SILENCE)
mkdir -p "$T/p2" && cp -r "$T/p/voice" "$T/p2/" || exit 1
wdgo p2 "voiceanswer:later,look,search,type:tide and tether,look,look,look,save:0,look,look,look,look,look,result:0,look,look,look,view,$(wdlooks 60)" 40 \
    'saved 1 | Tide and Tether whole' 'status ◆ saved on this device' 'lyrics listen timed | ' 'lyrics words timed | ' 'words true'
kill $WD_STANDIN 2>/dev/null
T=$WD_T NET=$WD_NET
trap 'kill $STANDIN $TV $SP $FT 2>/dev/null; rm -rf "$T"' EXIT
