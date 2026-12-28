# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The left-j part's runs (plain lyrics timed by listening — lyrics/listen.rs —, and your most played songs' names as
# voice control's hints), read in by smoke.sh: they use its $T, $EXE and n. As smoke-voice.sh's voice pack runs, they
# need the pack's files on this computer (never downloaded) and Windows' own text-to-speech for what's said (--mic: never
# the real microphone). A stand-in of their own (the shared one's hosts, run from a folder of their own) serves the test
# song as every stream — tests/spoken.webm, ten lines said over the tune, their true starts in tests/spoken.txt
# (make_spoken.sh) — and Tide and Tether's plain lyrics (standin_left_j.py: only there; elsewhere it has none, as the
# lyrics' runs expect).
vp_files="${NETHERFLOW_VOICE_FILES:-$HOME/netherflow-test-files/voice}"
command -v powershell.exe >/dev/null && [ -f "$vp_files/encoder_model_quantized.onnx" ] || { echo "left-j: skipped (no Windows here, or no copy of the voice pack's files on this computer)"; return 0; }
LJ_T=$T LJ_NET=$NET
T=$LJ_T/left-j
mkdir -p "$T/lj" "$T/p/voice" "$T/q/voice"
cp tests/standin*.py "$T/lj/" && cp tests/spoken.webm "$T/lj/tune.webm" || exit 1
for f in encoder_model_quantized.onnx decoder_model_merged_quantized.onnx vocab.json merges.txt generation_config.json; do
    cp "$vp_files/$f" "$T/p/voice/" && cp "$vp_files/$f" "$T/q/voice/" || exit 1
done
NETHERFLOW_SPOKEN=1 python "$T/lj/standin.py" "$T/lj/port" "$T/lj/net.log" &
LJ_STANDIN=$!
trap 'kill $STANDIN $LJ_STANDIN $TV $SP $FT 2>/dev/null; rm -rf "$LJ_T"' EXIT  # (cast's pretend TV, speaker and Fire TV too, when it ran)
timeout 10 bash -c "until [ -s '$T/lj/port' ]; do :; done" || { echo "FAILED: left-j's stand-in for the internet didn't start"; exit 1; }
NET="--net http://127.0.0.1:$(cat "$T/lj/port")"
W=$(cygpath -m "$T")
printf '%s\n' "$W/forty.wav|volume forty" "$W/drive.wav|play night drive" >"$T/say.txt"
SAY_LIST="$W/say.txt" powershell.exe -NoProfile -NonInteractive -Command - >/dev/null <<'EOF'
Add-Type -AssemblyName System.Speech
$f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo 16000, ([System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen), ([System.Speech.AudioFormat.AudioChannel]::Mono)
foreach ($line in Get-Content $env:SAY_LIST) { $p = $line.Split('|'); $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SetOutputToWaveFile($p[0], $f); $s.Speak($p[1]); $s.Dispose() }
EOF
[ -s "$T/drive.wav" ] || { echo "FAILED: Windows' text-to-speech didn't make left-j's recordings"; exit 1; }

# ljgo <profile> <recording|-> <presses> <seconds> <what the log must say>…: as smoke-voice.sh's vgo, in left-j's folder
ljgo() {
    local prof="$1" wav="$2" acts="$3" secs="$4" mic=()
    shift 4
    [ "$wav" = - ] || mic=(--mic "$W/$wav.wav")
    n=$((n + 1))
    rm -f "$T/log"
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET "${mic[@]}" --do "$acts" --quit "$secs" 2>"$T/err" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; tail -5 "$T/err"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|   lyrics|   voice|voice|play )" "$T/log" | tail -n 60; exit 1; }
    done
    echo "ok $n: $acts"
}
ljlooks() { printf 'look,%.0s' $(seq "$1") | sed 's/,$//'; }
# the number of the log's first line saying it (none: 0)
ljline() { grep -nF -m1 -- "$1" "$T/log" | cut -d: -f1 | grep . || echo 0; }

# Tide and Tether's plain lyrics, the whole song through the app's own door: the sheet while the voice pack's Whisper
# times them, then its timed lines — each line's start heard within half a second of where its voice starts
ljgo p - "find:tide and tether,look,look,look,result:0,look,look,look,view,$(ljlooks 44)" 22 \
    'lyrics Tide and Tether | plain lyrics | lines 10' 'lyrics listen timing' 'shows sheet' 'lyrics listen timed | ' 'shows lines'
got=$(grep -m1 "lyrics listen timed" "$T/log" | sed 's/.* | at //')
far=$(paste -d' ' <(tr ' ' '\n' <<<"$got") <(cut -f1 tests/spoken.txt) | awk '{ d = $1 - $2; if (d < 0) d = -d; if (d > m) m = d } END { print m + 0 }')
awk "BEGIN { exit !($far <= 0.5) }" || { echo "FAILED, run $n: a line timed $far s from where its voice starts (heard at $got; tests/spoken.txt has where)"; exit 1; }
# (started again) kept for the song: timed at once, nothing heard again
ljgo p - "find:tide and tether,look,look,look,result:0,look,look,look,view,look,seek:0.3,look,look" 6.5 \
    'lyrics listen kept' 'line 3 "Counting all the stars along the line" | shows lines'
! grep -q "lyrics listen timing" "$T/log" || { echo "FAILED, run $n: lyrics timed before were timed again"; exit 1; }
if [ ! -f "$vp_files/tiny/onnx/encoder_model_int8.onnx" ]; then
    echo "left-j: voice control's runs skipped (no copy of the voice pack's files on this computer)"
else
mkdir -p "$T/q/voice/tiny"
cp "$vp_files"/tiny/onnx/{encoder_model_int8,decoder_model_merged_int8}.onnx "$vp_files/tiny/tokenizer.json" "$T/q/voice/tiny/"
# voice control while they're timed (a profile with none kept; the mic pressed as the song starts): "volume forty"
# answered between Whisper's windows, before the lyrics are all placed — and they still are
ljgo q forty "find:tide and tether,look,look,look,result:0,voice,look,voiceanswer:no,$(ljlooks 34)" 18 \
    'lyrics listen timing' 'ask Hey(true)' 'voice did "Volume 40%"' 'lyrics listen timed | '
[ "$(ljline 'voice did "Volume 40%"')" -lt "$(ljline 'lyrics listen timed')" ] || { echo "FAILED, run $n: voice control waited for the lyrics' timing"; exit 1; }
# your most played as voice control's names: Night drive 🌙✨ ★ ♪ ♥ played a while (counted), then "play night drive" is
# that song of yours — not searched for, as with none played (smoke-voice.sh)
ljgo q - "next,next,next,next,next,next,$(ljlooks 18)" 10 'play Night drive 🌙✨ ★ ♪ ♥ | Neon & the 808s 🎧'
ljgo q drive "voice,$(ljlooks 16)" 8 'voice did "Playing Night drive' 'play Night drive 🌙✨ ★ ♪ ♥ | Neon & the 808s 🎧'
! grep -q "voice search" "$T/log" || { echo "FAILED, run $n: a song of yours, most played, was searched for"; exit 1; }
fi
kill $LJ_STANDIN 2>/dev/null
T=$LJ_T NET=$LJ_NET
trap 'kill $STANDIN $TV $SP $FT 2>/dev/null; rm -rf "$T"' EXIT
