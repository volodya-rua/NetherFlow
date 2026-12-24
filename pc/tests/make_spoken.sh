#!/bin/bash
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The test song for plain lyrics timed by listening (smoke-left-j.sh): standin_left_j.py's ten lines, each said by
# Windows' own text-to-speech into a file of its own (never the speakers), laid over the stand-in's made-up tune
# (tune.webm) — a 4 s intro, 1.2 s between lines, a 9 s break after the fifth —, its true starts (where each line's
# voice begins) written to spoken.txt. Made once and kept beside the stand-in, as tune.webm is: spoken.webm (Opus in
# WebM, format 251). Needs Windows, Python and ffmpeg; the tests themselves don't.
cd "$(dirname "$0")" || exit 1
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
W=$(cygpath -m "$D")
python -c "import standin_left_j as s; print('\n'.join('%s/%02d.wav|%s' % ('$W', i, x) for i, x in enumerate(s.LINES)))" >"$D/say.txt" || exit 1
SAY_LIST="$W/say.txt" powershell.exe -NoProfile -NonInteractive -Command - >/dev/null <<'EOF'
Add-Type -AssemblyName System.Speech
$f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo 22050, ([System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen), ([System.Speech.AudioFormat.AudioChannel]::Mono)
foreach ($line in Get-Content $env:SAY_LIST) { $p = $line.Split('|'); $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SetOutputToWaveFile($p[0], $f); $s.Speak($p[1]); $s.Dispose() }
EOF
[ -s "$D/09.wav" ] || { echo "Windows' text-to-speech didn't say the lines"; exit 1; }
ffmpeg -v error -y -i tune.webm -ac 1 -ar 22050 "$D/tune.wav" || exit 1
python - "$D" <<'EOF' || exit 1
import array, os, sys, wave
import standin_left_j
D, RATE = sys.argv[1], 22050


def read(f):
    w = wave.open(f)
    assert (w.getframerate(), w.getsampwidth(), w.getnchannels()) == (RATE, 2, 1), f
    return [x / 32768 for x in array.array("h", w.readframes(w.getnframes()))]


voice, starts, t = [], [], 4.0
for i, line in enumerate(standin_left_j.LINES):
    c = read(os.path.join(D, "%02d.wav" % i))
    peak = max(abs(x) for x in c)
    on = [k for k, x in enumerate(c) if abs(x) > 0.05 * peak]  # (where its voice is: above a twentieth of its loudest)
    at = round(t * RATE) - on[0]  # (placed so its voice begins at t)
    starts.append(t)
    voice += [0.0] * max(0, at + len(c) - len(voice))
    for k, x in enumerate(c):
        voice[at + k] += x
    t = (at + on[-1]) / RATE + (9.0 if i == 4 else 1.2)
secs = -(-(len(voice) + 4 * RATE) // RATE)
music = read(os.path.join(D, "tune.wav"))[: secs * RATE]
vpeak = max(abs(x) for x in voice)
out = array.array("h", (max(-32767, min(32767, int(32767 * (0.75 * (voice[i] / vpeak if i < len(voice) else 0) + 0.5 * m)))) for i, m in enumerate(music)))
w = wave.open(os.path.join(D, "spoken.wav"), "wb")
w.setnchannels(1)
w.setsampwidth(2)
w.setframerate(RATE)
w.writeframes(out.tobytes())
w.close()
open("spoken.txt", "w", encoding="utf-8").write("".join("%.2f\t%s\n" % (s, x) for s, x in zip(starts, standin_left_j.LINES)))
print("%d s, the lines at %s" % (secs, " ".join("%.2f" % s for s in starts)))
EOF
ffmpeg -v error -y -i "$D/spoken.wav" -ac 2 -ar 48000 -c:a libopus -b:a 96k -reserve_index_space 20000 spoken.webm || exit 1
ls -l spoken.webm spoken.txt
