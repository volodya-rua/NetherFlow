# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Voice control (voice.rs), its voice pack and "Hey NetherFlow": read in by smoke.sh — its $T, $NET, $EXE, n and the
# stand-in for the internet (Hugging Face, where the pack comes from: tests/standin_voice.py). The real microphone is
# never heard: each run is given a recording in its place (--mic), sentences Windows' own text-to-speech says into WAV
# files here; nothing is downloaded. Run on Windows, whose text-to-speech makes the recordings; the same ones are given to
# the Linux app with --mic, and a phone's debug app has a pretend speech service (Pretend.kt).
command -v powershell.exe >/dev/null || { echo "voice control: skipped (no Windows here to say its test sentences)"; return 0; }
W=$(cygpath -m "$T")
cat > "$T/say.txt" <<EOF
$W/next.wav|next song
$W/pause.wav|pause
$W/down.wav|volume down
$W/drive.wav|play night drive
$W/forty.wav|volume forty
$W/heynext.wav|Hey NetherFlow, next song.
$W/heypause.wav|Hey NetherFlow.|-|pause
EOF
# (each line: the file, then what's said in it — "-" a pause of two and a half seconds)
SAY_LIST="$W/say.txt" powershell.exe -NoProfile -NonInteractive -Command - >/dev/null <<'EOF'
Add-Type -AssemblyName System.Speech
$f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo 16000, ([System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen), ([System.Speech.AudioFormat.AudioChannel]::Mono)
foreach ($line in Get-Content $env:SAY_LIST) { $p = $line.Split('|'); $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SetOutputToWaveFile($p[0], $f); $b = New-Object System.Speech.Synthesis.PromptBuilder; foreach ($w in $p[1..($p.Length - 1)]) { if ($w -eq '-') { $b.AppendBreak([TimeSpan]::FromSeconds(2.5)) } else { $b.AppendText($w) } }; $s.Speak($b); $s.Dispose() }
EOF
[ -s "$T/heypause.wav" ] || { echo "FAILED: Windows' text-to-speech didn't make the voice tests' recordings"; exit 1; }
# ("next song" as a microphone turned far down hears it, a fiftieth as loud; and a room where nobody speaks)
python - "$W/next.wav" "$W/quiet.wav" "$W/nobody.wav" <<'EOF'
import array, sys, wave
w = wave.open(sys.argv[1])
s, p = array.array("h", w.readframes(w.getnframes())), w.getparams()
for f, k in ((sys.argv[2], 0.02), (sys.argv[3], 0)):
    o = wave.open(f, "wb")
    o.setparams(p)
    o.writeframes(array.array("h", (int(v * k) + i * 7919 % 5 - 2 for i, v in enumerate(s))).tobytes())
    o.close()
EOF

# vgo <profile> <recording|-> <presses> <seconds> <what the log must say>…: as go, with a profile of this part's own and
# a recording heard in place of the microphone ("-": none — an off-screen run then never listens)
vgo() {
    local prof="$1" wav="$2" acts="$3" secs="$4" mic=()
    shift 4
    [ "$wav" = - ] || mic=(--mic "$W/$wav.wav")
    n=$((n + 1))
    rm -f "$T/log"
    # (Windows' ML, which runs the voice pack, talks on stderr: kept aside, shown if it falls over)
    timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/$prof" --log "$T/log" $NET "${mic[@]}" --do "$acts" --quit "$secs" 2>"$T/err" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; tail -5 "$T/err"; exit 1; }
    for want in "$@"; do
        grep -qiF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -E "^(do|   voice|voice|play )" "$T/log"; exit 1; }
    done
    echo "ok $n: $acts"
}
# the music as the last step left it: "playing true" or "playing false"
vlast() { grep '^do ' "$T/log" | tail -1 | grep -qF -- "$1" || { echo "FAILED, run $n: the last step doesn't say \"$1\""; grep -E "^(do|   voice|voice|play )" "$T/log"; exit 1; }; }
vlooks() { printf 'look,%.0s' $(seq "$1") | sed 's/,$//'; }

# ---------- Windows' own speech recognition (no voice pack) ----------
# the header's mic, after Search, pressed (at 922: cast's button to the right of Listen together moved it one place
# left): the first time it offers the voice pack — Windows' own picked — then says where the words go; Continue, and
# "next song" is heard: the next song plays
vgo voice next "set:Mic button=On,click:922:40,look,voiceanswer:win,look,voiceanswer:ok,$(vlooks 7)" 6 \
    'ask Offer' 'voice answer Offer "win"' 'ask Note' 'voice answer Note "ok"' 'voice heard "next song"' 'voice did "Next song"' 'play नया गीत | परीक्षक'
# (asked once: from now on the mic listens at once) "pause": the song paused to listen stays paused
vgo voice pause "voice,$(vlooks 7)" 4.4 'over Listening…' 'voice heard "pause"' 'voice did "Paused"'
vlast 'playing false'
# "volume down": quieter, and the song carries on
vgo voice down "voice,$(vlooks 8)" 4.8 'voice heard "volume down"' 'voice did "Volume '
vlast 'playing true'
# a microphone turned far down: heard all the same
vgo voice quiet "voice,$(vlooks 7)" 4.4 'voice heard "next song"' 'voice did "Next song"'
# turned off again before anything's said — the mic pressed once more, Escape, a press on what it shows —: nothing
# heard, nothing left on the screen, and the song carries on
vgo voice nobody "voice,look,voice,$(vlooks 6)" 4 'over Listening…' 'voice heard "" | why stopped' 'voice busy false | over -'
vlast 'playing true'
vgo voice drive "voice,look,key:Escape,$(vlooks 5)" 3.4 'over Listening…' 'voice off' 'voice busy false | over -'
vlast 'playing true'
! grep -qE '^ *voice (heard|did)' "$T/log" || { echo "FAILED, run $n: heard after it was turned off"; grep voice "$T/log"; exit 1; }
vgo voice nobody "voice,look,click:640:630,$(vlooks 6)" 4 'over Listening…' 'voice off' 'voice busy false | over -'
vlast 'playing true'
# off screen with no recording given, it never listens: no microphone, said so
vgo voice - "voice,look" 2 'voice heard "" | why no microphone' 'over No microphone found'

# ---------- the voice pack ----------
# a pack that isn't what it should be (the stand-in's noughts): refused, nothing of it kept
NET0=$NET NET="$NET/fakevoice"
vgo voice-f - "set:Voice pack=Standard | 32 MB,$(vlooks 6)" 4 'pack getting' 'voice pack failed | encoder_model_int8.onnx: not the file it should be' 'pack - |'
NET=$NET0
[ -z "$(find "$T/voice-f/voice" -type f 2>/dev/null)" ] || { echo "FAILED, run $n: a voice pack that wasn't right was kept"; ls -la "$T/voice-f/voice"; exit 1; }
# (not got after all: the mic offers it once more)
vgo voice-f - "voice,look" 2 'ask Offer'
# Settings › Voice pack › Standard: Moonshine Tiny's three files, four megabytes a time from the stand-in (eight asks),
# each checked
vp_files="${NETHERFLOW_VOICE_FILES:-$HOME/netherflow-test-files/voice}"
if [ ! -f "$vp_files/tiny/onnx/encoder_model_int8.onnx" ] || [ ! -f "$vp_files/base/onnx/encoder_model_int8.onnx" ]; then
    echo "voice control: the voice pack's runs skipped (no copy of its files on this computer for the stand-in to serve)"
else
rm -f "$T/net.log"
vgo voice - "settings,set:Voice pack=Standard | 32 MB,$(vlooks 8)" 4.5 'pack getting' 'voice pack ready' 'pack ready |'
[ "$(grep -c '^GET huggingface.co/onnx-community/moonshine-tiny-ONNX/resolve/' "$T/net.log")" = 8 ] || { echo "FAILED, run $n: the voice pack wasn't asked for four megabytes at a time"; grep huggingface "$T/net.log"; exit 1; }
[ "$(ls "$T/voice/voice/tiny" | tr '\n' ' ')" = "decoder_model_merged_int8.onnx encoder_model_int8.onnx tokenizer.json " ] || { echo "FAILED, run $n: the voice pack's files aren't all there"; ls -la "$T/voice/voice/tiny"; exit 1; }
# over a connection that breaks on the way: got all the same
NET0=$NET NET="$NET/shakyvoice"
vgo voice-s - "set:Voice pack=Standard | 32 MB,$(vlooks 35)" 16 'pack getting' 'voice pack ready' 'pack ready |'
NET=$NET0
[ "$(ls "$T/voice-s/voice/tiny" | tr '\n' ' ')" = "decoder_model_merged_int8.onnx encoder_model_int8.onnx tokenizer.json " ] || { echo "FAILED, run $n: the voice pack's files aren't all there"; ls -la "$T/voice-s/voice/tiny"; exit 1; }
# with it, Moonshine hears on this computer: the mic offers "Hey NetherFlow" once (Not now: it listens all the same) —
# "next song"
vgo voice next "voice,look,voiceanswer:no,$(vlooks 14)" 8 'ask Hey(true)' 'voice answer Hey(true) "no"' 'over Getting ready…' 'voice heard "Next song' 'voice did "Next song"' 'play नया गीत | परीक्षक'
# a song by name (as heard: a name not in the library's list comes back in Moonshine's own case): searched as Search searches, its best match played — the player says the search it came from
vgo voice drive "voice,$(vlooks 16)" 8 'voice search "night drive"' 'voice found "night drive"' 'play Night Drive | Neon & the 808s' 'voice did "Playing night drive"' 'from Some(Search)'
# a microphone turned far down, and the mic pressed once more before anything's said: with the pack too
vgo voice quiet "voice,$(vlooks 14)" 8 'voice heard "Next song' 'voice did "Next song"'
vgo voice nobody "voice,look,look,voice,$(vlooks 6)" 4.4 'voice heard "" | why stopped' 'voice busy false | over -'
# Settings › Voice pack › Sharper: Moonshine Base got the same checked way, and it hears from then on
vgo voice - "set:Voice pack=Sharper,$(vlooks 10)" 6 'pack getting' 'voice pack ready' 'pack ready |'
[ "$(ls "$T/voice/voice/base" | tr '\n' ' ')" = "decoder_model_merged_int8.onnx encoder_model_int8.onnx tokenizer.json " ] || { echo "FAILED, run $n: the sharper pack's files aren't all there"; ls -la "$T/voice/voice/base"; exit 1; }
[ ! -e "$T/voice/voice/tiny" ] || { echo "FAILED, run $n: Standard wasn't let go once Sharper came"; ls -la "$T/voice/voice/tiny"; exit 1; }
vgo voice next "voice,$(vlooks 14)" 8 'voice heard "Next song' 'voice did "Next song"'
# (once heard with, the pack keeps just its encoder rewritten for Windows' ML — and counts it as there)
[ "$(ls "$T/voice/voice/base" | tr '\n' ' ')" = "decoder_model_merged_int8.onnx encoder_win.onnx tokenizer.json " ] || { echo "FAILED, run $n: the encoder kept twice"; ls -la "$T/voice/voice/base"; exit 1; }
# a word said alone, the box's own "pause": the music pauses
vgo voice pause "voice,$(vlooks 14)" 8 'voice heard "Pause"' 'voice did "Paused"'
vlast 'playing false'
# a volume said as a number (Sharper: Standard writes "volume forty" as "Volume 4")
vgo voice forty "voice,$(vlooks 16)" 8 'voice heard "Volume 40' 'voice did "Volume 40%"'
vlast 'playing true'

# ---------- "Hey NetherFlow" ----------
# turned on in Settings: asked first (both buttons alike), then listening — "Hey NetherFlow, next song.": the next song
vgo voice heynext "set:Hey NetherFlow=On,look,voiceanswer:on,$(vlooks 24)" 13 'ask Hey(false)' 'voice answer Hey(false) "on"' 'voice hey on' 'hey on listening' \
    'voice hey heard "' 'voice chime' 'voice did "Next song"' 'play नया गीत | परीक्षक'
# (started again: still on) "Hey NetherFlow." alone: the music paused, listening for what you want — "pause": it stays paused
vgo voice heypause "$(vlooks 28)" 14 'voice hey on' 'voice chime' 'armed true' 'over Listening… · Say a song or an artist, or "next", "pause", "volume 40"…' 'voice hey heard "Pause' 'voice did "Paused"'
vlast 'playing false'
# Settings › Voice pack › Remove: its files and its folder gone (Hey NetherFlow waits for it to come back)
vgo voice - "set:Voice pack=Remove,$(vlooks 3)" 3 "said Voice pack removed: voice control uses Windows' own" 'pack - | hey on |'
[ ! -e "$T/voice/voice" ] || { echo "FAILED, run $n: the voice pack wasn't removed"; ls -la "$T/voice/voice"; exit 1; }
fi

# ---------- Settings › Lyrics timing: Whisper base.en's files, for plain lyrics to be timed by listening ----------
# plain lyrics shown untimed and its files not here: the sheet's head says where to get them, and a press on it opens
# that row in Settings
vgo lt - "find:glass harbour,look,look,look,result:0,look,look,look,look,view,look,lyrhint,look" 6.5 'shows sheet' 'panel Some(Settings)'
# files that aren't what they should be (the stand-in's noughts): refused, nothing kept
NET0=$NET NET="$NET/fakevoice"
vgo lt-f - "set:Lyrics timing=Get | 78 MB,$(vlooks 6)" 4 'lyrics timing failed | encoder_model_quantized.onnx: not the file it should be'
NET=$NET0
[ -z "$(find "$T/lt-f/voice" -type f 2>/dev/null)" ] || { echo "FAILED, run $n: Lyrics timing's files that weren't right were kept"; ls -la "$T/lt-f/voice"; exit 1; }
if [ ! -f "$vp_files/vocab.json" ] || [ ! -f "$vp_files/encoder_model_quantized.onnx" ]; then
    echo "voice control: Lyrics timing's runs skipped (no copy of Whisper's files on this computer for the stand-in to serve)"
else
vgo lt - "settings,set:Lyrics timing=Get | 78 MB,$(vlooks 12)" 6 'said Getting lyrics timing (78 MB)…' 'lyrics timing ready'
[ "$(ls "$T/lt/voice" | tr '\n' ' ')" = "decoder_model_merged_quantized.onnx encoder_model_quantized.onnx generation_config.json merges.txt vocab.json " ] || { echo "FAILED, run $n: Lyrics timing's files aren't all there"; ls -la "$T/lt/voice"; exit 1; }
# got for timing: started again, it isn't an older voice pack (no update asked), and plain lyrics are timed
vgo lt - "find:glass harbour,look,look,look,result:0,look,look,look,look,view,look" 6 'lyrics listen timing'
! grep -qF 'ask Update' "$T/log" || { echo "FAILED, run $n: Lyrics timing's own files taken for an older voice pack"; exit 1; }
# the older voice pack (Whisper's files, not got for timing, and no Moonshine pack): its update asked once each time
# the app starts — Later: nothing got, asked again next time
mkdir -p "$T/old/voice" && cp "$T/lt/voice/"* "$T/old/voice/"
vgo old - "look,voiceanswer:later,look,look" 2.5 'ask Update' 'voice answer Update "later"'
[ "$(grep -c 'ask Update' "$T/log")" = 1 ] && ! grep -qF 'pack getting' "$T/log" || { echo "FAILED, run $n: Later didn't wait"; grep 'voice busy' "$T/log"; exit 1; }
vgo old - "look" 1.5 'ask Update'
# a Moonshine pack older than the pinned one (a file of another size): asked too
mkdir -p "$T/oldm/voice/base" && printf 'an older tokenizer' > "$T/oldm/voice/base/tokenizer.json"
vgo oldm - "look" 1.5 'ask Update'
if [ -f "$vp_files/base/onnx/encoder_model_int8.onnx" ]; then
# Update now: the new pack got (the Whisper files stay, timing lyrics); started again, nothing asked
vgo old - "look,voiceanswer:update,$(vlooks 10)" 6 'voice answer Update "update"' 'pack getting' 'voice pack ready'
[ -f "$T/old/voice/vocab.json" ] && [ -f "$T/old/voice/base/tokenizer.json" ] || { echo "FAILED, run $n: the update didn't leave both"; ls -laR "$T/old/voice"; exit 1; }
vgo old - "voice,look" 2 'pack ready'
! grep -qF 'ask Update' "$T/log" || { echo "FAILED, run $n: the update asked again once it was here"; exit 1; }
# then Voice pack › Remove: the Whisper files left time lyrics, never asked about as an older pack again
vgo old - "set:Voice pack=Remove,$(vlooks 3)" 3 "said Voice pack removed"
vgo old - "look" 1.5
! grep -qF 'ask Update' "$T/log" || { echo "FAILED, run $n: a removed pack asked to update"; exit 1; }
fi
# a Standard pack got before Sharper became the one unpicked (no size ever picked): still its pack, ready, nothing asked
mkdir -p "$T/std/voice/tiny"
for f in encoder_model_int8.onnx:7919835 decoder_model_merged_int8.onnx:20189512 tokenizer.json:3761754; do truncate -s "${f#*:}" "$T/std/voice/tiny/${f%%:*}"; done
vgo std - "voice,look" 2 'pack ready'
! grep -qF 'ask Update' "$T/log" || { echo "FAILED, run $n: a Standard pack taken for a missing one"; exit 1; }
# Settings › Lyrics timing › Remove: its files and the voice folder gone
vgo lt - "set:Lyrics timing=Remove,$(vlooks 3)" 2.5 'said Lyrics timing removed'
[ ! -e "$T/lt/voice" ] || { echo "FAILED, run $n: Lyrics timing wasn't removed"; ls -la "$T/lt/voice"; exit 1; }
fi
