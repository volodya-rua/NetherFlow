# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Sing (sing.rs): its button, its bar's voice slider, the big lyrics, and AI karaoke — the engine's own AI, and its pack
# from Settings. Read in by smoke.sh: its $T, $NET, $EXE, n and the stand-in for the internet (NetherFlow's release, where
# the pack comes from: tests/standin_sing.py, serving the copy already on this computer — nothing is downloaded). The
# AI runs on the processor only (NETHERFLOW_AI_CPU), the graphics card left alone.
W=$(cygpath -m "$T" 2>/dev/null || echo "$T")
export NETHERFLOW_AI_CPU=1
# sgo <profile> <song files in $T|-> <presses> <seconds> <what the log must say>…: as go, with a profile of this part's
# own and song files played from the first ("-": the demo's songs)
sgo() {
    local prof="$1" song="$2" acts="$3" secs="$4" file=()
    shift 4
    [ "$song" = - ] || for s in $song; do file+=("$W/$s"); done
    n=$((n + 1))
    rm -f "$T/log"
    timeout 90 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET "${file[@]}" --do "$acts" --quit "$secs" 2>"$T/err" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; tail -5 "$T/err"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do |   sing|sing|voice|play )" "$T/log" | tail -n 40; exit 1; }
    done
    echo "ok $n: $acts"
}
slooks() { printf 'look,%.0s' $(seq "$1") | sed 's/,$//'; }
# the voice's share of what the engine played, summed since Sing last changed, as the last step left it (dB)
sshare() { grep -o 'share [-0-9.]* dB' "$T/log" | tail -1 | cut -d' ' -f2; }

# ---------- Sing ----------
# the player's Sing button (beside Like): on — the voice turned down by the standard voice remover (no pack: 80% of it
# taken out, the slider's 20 staying), said so; pressed again, off
sgo sing - "click:790:732,look,click:790:732,look" 3 \
    'said Sing: the voice turned down' 'sing on true | voice 20 | fx 0.8 |' 'said Sing off' 'sing on false | voice 20 | fx 0 |'
# its bar's slider: pressed at 60, then its knob dragged to 35
sgo sing - "sing,look,click:551:626,look,drag:551:626:500:626,look" 3.5 'sing on true | voice 60 | fx 0.4 |' 'sing on true | voice 35 | fx 0.65 |'
# (started again: the slider's kept) "sing" said to voice control: Sing on
sgo sing - "voicesay:sing,look" 2.5 'voice did "Sing on"' 'sing on true | voice 35 | fx 0.65 |'
# the lyrics made big (the stage turned to them from the cover): 1.3 while singing, as they were once Done's pressed
sgo sing - "set:Show=Cover,find:crystal,look,look,look,result:0,$(slooks 5),sing,look,look,singdone,look,look" 7 \
    'sing on true | voice 35 | fx 0.65 | lyrics 1.3 |' 'sing on false | voice 35 | fx 0 | lyrics 1 |'

# ---------- AI karaoke's pack (Settings) ----------
# one that isn't what it should be (the stand-in's noughts): refused, nothing of it kept, said so
NET0=$NET NET="$NET/fakesing"
sgo sing-f - "set:AI karaoke=Get,$(slooks 6)" 3.5 'pack getting ' 'get "Getting AI karaoke… ' 'row "Getting… ' \
    'sing pack failed | spleeter-vocals.int8.onnx: not the file it should be' "said Couldn't get AI karaoke: check the internet and try again" 'pack - |'
NET=$NET0
[ -z "$(ls -A "$T/sing-f/ai" 2>/dev/null)" ] || { echo "FAILED, run $n: an AI karaoke pack that wasn't right was kept"; ls -la "$T/sing-f/ai"; exit 1; }
sp_files="${NETHERFLOW_AI_FILES:-$HOME/netherflow-test-files/ai}"
sc_file="${NETHERFLOW_SCNET_FILE:-$HOME/netherflow-test-files/scnet-vocals.onnx}"
if [ ! -f "$sp_files/spleeter-vocals.int8.onnx" ]; then
    echo "Sing: AI karaoke's pack runs skipped (no copy of Spleeter's nets on this computer for the stand-in to serve)"
else
# Get AI karaoke, on Sing's bar (the slider at none: "off"): Spleeter's two nets, four megabytes a time from the stand-in
# (fourteen asks), each checked; ready, said so — the AI given them at once
rm -f "$T/net.log"
sgo sing - "singvoice:0,sing,look,click:760:626,$(slooks 10)" 5 'get "Get AI karaoke | 52 MB" | row "Get | 52 MB"' \
    'sing pack ready' 'said AI karaoke is ready: the singer goes, the music stays' 'pack ready |' 'row "Remove"' 'sing ai nets | scnet false | spleeter true'
[ "$(grep -c '^GET github.com/volodya-rua/NetherFlow/releases/download/ai-karaoke-1/' "$T/net.log")" = 14 ] || { echo "FAILED, run $n: AI karaoke's pack wasn't asked for four megabytes at a time"; grep github "$T/net.log"; exit 1; }
[ "$(ls "$T/sing/ai" | tr '\n' ' ')" = "spleeter-accompaniment.int8.onnx spleeter-vocals.int8.onnx " ] || { echo "FAILED, run $n: AI karaoke's pack isn't all there"; ls -la "$T/sing/ai"; exit 1; }

# ---------- the voice taken out, by the AI ----------
# a known song: a voice (Windows' own text-to-speech) over a kick and a bass, its two halves kept apart to measure by
if ! command -v powershell.exe >/dev/null; then
    echo "Sing: the AI's runs skipped (no Windows here to say the known song's voice)"
else
SING_WAV="$W/sing-voice.wav" powershell.exe -NoProfile -NonInteractive -Command - >/dev/null <<'EOF'
Add-Type -AssemblyName System.Speech
$f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo 16000, ([System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen), ([System.Speech.AudioFormat.AudioChannel]::Mono)
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SelectVoiceByHints([System.Speech.Synthesis.VoiceGender]::Female); $s.SetOutputToWaveFile($env:SING_WAV, $f); $s.Speak("Every morning the river carries the light down to the sea, and every evening it brings the stars back home again. Sing it slowly, sing it softly, and let the music hold the rest."); $s.Dispose()
EOF
[ -s "$T/sing-voice.wav" ] || { echo "FAILED: Windows' text-to-speech didn't make the known song's voice"; exit 1; }
python - "$W" <<'EOF'
# sing-song.wav: 30 s at 44.1 kHz, both ears alike — the voice (again from its start as long as the song is) over the
# demo's kick and a bass; sing-music.f32 and sing-voice.f32 its two halves (floats, one ear)
import array, math, sys, wave
here = sys.argv[1]
SR, N, TAU = 44100, 30 * 44100, 2 * math.pi
w = wave.open(here + "/sing-voice.wav")
sr0, v0 = w.getframerate(), array.array("h")
v0.frombytes(w.readframes(w.getnframes()))
g = 0.45 / (max(abs(x) for x in v0) or 1)
voice, music, out = array.array("f", bytes(4 * N)), array.array("f", bytes(4 * N)), array.array("h", bytes(4 * N))
for i in range(N):
    s = i * sr0 / SR % len(v0)
    j = int(s)
    voice[i] = (v0[j] + (v0[(j + 1) % len(v0)] - v0[j]) * (s - j)) * g
    t = i / SR
    beat = t % 0.5
    kick = math.sin(TAU * (45 * beat + 75 * (1 - math.exp(-beat * 30)) / 30)) * math.exp(-beat * 9)
    music[i] = (kick * 0.8 + math.sin(TAU * (41.2, 49.0, 55.0, 61.74)[int(t / 2) % 4] * t) * 0.35) * 0.6
    out[2 * i] = out[2 * i + 1] = int(max(-1.0, min(1.0, music[i] + voice[i])) * 32767)
o = wave.open(here + "/sing-song.wav", "wb")
o.setnchannels(2), o.setsampwidth(2), o.setframerate(SR), o.writeframes(out.tobytes()), o.close()
open(here + "/sing-music.f32", "wb").write(music.tobytes())
open(here + "/sing-voice.f32", "wb").write(voice.tobytes())
EOF
# sleft: how much of the voice is left in the music the AI made of the song (the engine's own dump of its pieces, 0.f32 on:
# each one's music's left ear, its right, the voice — end to end, sample k the song's k - 4096) against the song's, and how
# much of the music stayed; it fails under 10 dB down, or with under 70% of the music
sleft() {
    python - "$W" "$W/dump" <<'EOF' || { echo "FAILED, run $n: the AI didn't take the known song's voice out"; exit 1; }
import array, math, os, sys
here, dump = sys.argv[1], sys.argv[2]
music, voice, ai, k = array.array("f"), array.array("f"), array.array("f"), 0
music.frombytes(open(here + "/sing-music.f32", "rb").read())
voice.frombytes(open(here + "/sing-voice.f32", "rb").read())
while os.path.exists("%s/%d.f32" % (dump, k)):
    b = open("%s/%d.f32" % (dump, k), "rb").read()
    ai.frombytes(b[:len(b) // 3])
    k += 1
ai = ai[4096:]
n = min(len(ai), len(voice))
dot = lambda x, y: sum(x[k] * y[k] for k in range(n))
vv, mm = dot(voice, voice), dot(music, music)
left = 20 * math.log10(max(abs(dot(ai, voice) / vv), 1e-9) / abs(1 + dot(music, voice) / vv))
kept = dot(ai, music) / mm
print("   the voice %.1f dB in the AI's music, %.0f%% of the music kept (%.1f s of it)" % (left, 100 * kept, n / 44100))
sys.exit(0 if left <= -10 and kept >= 0.7 else 1)
EOF
}
# the song as it is (Sing off): the voice's share of what the engine plays
sgo sing sing-song.wav "singvoice:0,$(slooks 30)" 13 'sing on false | voice 0 | fx 0 |'
was=$(sshare)
# Sing on: the AI (Spleeter's) makes the song's parts and the engine plays them in its place — none of the voice
# kept, the standard voice remover off meanwhile; the voice's share of what it plays falls
rm -rf "$T/dump" && mkdir "$T/dump"
NETHERFLOW_AI_DUMP="$W/dump" sgo sing sing-song.wav "sing,$(slooks 38)" 17 \
    'sing ai nets | scnet false | spleeter true' 'sing ai-net spleeter' 'sing on true | voice 0 | fx 0 |' 'playing ai true | net spleeter |'
now=$(sshare)
awk -v a="$was" -v b="$now" 'BEGIN { exit !(a != "" && b != "" && b < a - 6) }' || { echo "FAILED, run $n: the voice's share of what the engine played didn't fall: $was dB without the AI, $now with it"; exit 1; }
echo "   the voice's share of what the engine played: $was dB as it is, $now with the AI"
sleft
# SCNet beside the app (a link to the app, SCNet's net in its ai folder): SCNet's, with Spleeter's two
if [ ! -f "$sc_file" ]; then
    echo "Sing: SCNet's run skipped (no copy of its net on this computer)"
else
mkdir -p "$T/app/ai"
ln "$EXE" "$T/app/netherflow.exe" 2>/dev/null || cp "$EXE" "$T/app/netherflow.exe"
ln "$sc_file" "$T/app/ai/" 2>/dev/null || cp "$sc_file" "$T/app/ai/"
rm -rf "$T/dump" && mkdir "$T/dump"
EXE0=$EXE EXE="$T/app/netherflow.exe"
NETHERFLOW_AI_DUMP="$W/dump" sgo sing sing-song.wav "sing,$(slooks 50)" 22 \
    'sing ai nets | scnet true | spleeter true' 'sing ai-net scnet' 'sing on true | voice 0 | fx 0 |' 'playing ai true | net scnet |'
# another song picked while SCNet makes the first one's parts (sing-next.wav: the same song by another name): no part
# of the first made after it is kept for the next — the engine's AI drops one made for a song left meanwhile (any that
# came, the log names: "of a song left"; one already on its way as Next was pressed, within that press's 0.4 s, isn't
# one) — and the next one's parts come at once, not after the rest of the first one's
cp "$T/sing-song.wav" "$T/sing-next.wav"
sgo sing "sing-song.wav sing-next.wav" "sing,$(slooks 24),next,$(slooks 80)" 44.5 'sing ai-net scnet' 'do next -> sing-next |'
awk -v n="$n" '/^do next/ { after = 1 } /^do / && after { k++ }
    /of a song left/ && k > 1 { print "FAILED, run " n ": a part of the song left was kept for the next (" $0 ")"; bad = 1 }
    /^   sing on / { if (!after) { match($0, /parts [0-9]+/); a = substr($0, RSTART + 6, RLENGTH - 6) } else if (!b && /\| parts [1-9]/) b = k }
    END { if (bad) exit 1; if (!b) { print "FAILED, run " n ": none of the next song'"'"'s parts came"; exit 1 }
        printf "   the first song: %d of its parts made before Next; the next one: its first %.1f s after\n", a, 0.4 * (b - 1) }' "$T/log" ||
    { grep -E '^(do |   sing on |sing ai)' "$T/log" | tail -n 30; exit 1; }
EXE=$EXE0
rm -rf "$T/app"
sleft
fi
# an AI that won't run (a pack of the right sizes, noughts inside): said once, and the standard voice remover carries on
mkdir -p "$T/sing-b/ai"
head -c 26238864 /dev/zero > "$T/sing-b/ai/spleeter-vocals.int8.onnx"
head -c 26238869 /dev/zero > "$T/sing-b/ai/spleeter-accompaniment.int8.onnx"
sgo sing-b sing-song.wav "sing,$(slooks 10)" 5.5 'sing ai broke | ' "said No AI karaoke here: Sing uses the standard voice remover" \
    'sing on true | voice 20 | fx 0.8 |' '| ai broken |'
fi

# Settings › AI karaoke › Remove: its files and its folder gone; Sing back on the standard voice remover
sgo sing - "set:AI karaoke=Remove,look,sing,look" 3 'said AI karaoke removed: Sing uses the standard voice remover' 'pack - |' 'row "Get | 52 MB"' 'sing on true | voice 0 | fx 1.0 |'
[ ! -e "$T/sing/ai" ] || { echo "FAILED, run $n: AI karaoke's pack wasn't removed"; ls -la "$T/sing/ai"; exit 1; }
fi
unset NETHERFLOW_AI_CPU
