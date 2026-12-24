# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The Android app on the emulator — headless, no sound out of the PC, guarded —: the tests' stand-in for the internet on
# this computer (pc/tests/standin.py, the PC seen from the phone as 10.0.2.2), the app (bash build.sh first) installed,
# then runs of it, each given the PC's own test words (--do: what a click would do) through files/args.txt, each with
# pictures (adb screencap) and the app's log: home, Search, a song playing (and what Android says plays), its lyrics,
# Settings, and the phone's Back pressed (the emulator's own input, never this computer's); then out of sight: the
# notification, the next song started by itself, the media session's pause and next, a pretend call's pause and play
# (audio focus), the keyboard shown by a tap and its letters, Back leaving the app, a NetherFlow link opened in it. An emulator already up is used and left up; one started here is stopped at the end, the stand-in too.
#   bash proof.sh [pictures folder]
cd "$(dirname "$0")"
SDK="${ANDROID_HOME:-$LOCALAPPDATA/Android/Sdk}"
PKG=io.github.volodya_rua.netherflow.native
APK=app/build/outputs/apk/debug/app-debug.apk
OUT="${1:-../../shots/android}"; mkdir -p "$OUT"
T="$(mktemp -d)"
adb() { MSYS_NO_PATHCONV=1 "$SDK/platform-tools/adb.exe" "$@"; }
# (an emulator only, never a real phone that happens to be plugged in)
export ANDROID_SERIAL="${ANDROID_SERIAL:-$(adb devices | awk '/^emulator-/ { print $1; exit }')}"; : "${ANDROID_SERIAL:=emulator-5554}"
[ -f "$APK" ] || { echo "no app built: bash build.sh"; exit 2; }
python ../tests/standin.py "$T/port" "$T/net.log" & SP=$!
n=0; until [ -s "$T/port" ] || [ $n -ge 50 ]; do sleep 0.2; n=$((n + 1)); done
P=$(cat "$T/port" 2>/dev/null); [ -n "$P" ] || { echo "the stand-in didn't start"; kill $SP; exit 2; }
started=
finish() {
  [ -n "$started" ] && { adb emu kill > /dev/null 2>&1; echo "emulator stopped"; }
  kill $SP 2> /dev/null; rm -rf "$T"
}
trap finish EXIT
if [ "$(adb get-state 2> /dev/null | tr -d '\r')" != device ]; then
  "$SDK/emulator/emulator.exe" -avd "${AVD:?set AVD to the emulator to start (emulator -list-avds)}" -no-window -gpu host -no-audio -no-boot-anim -no-snapshot-save > "$T/emu.log" 2>&1 &
  started=1
  n=0; until [ "$(adb shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ] || [ $n -ge 72 ]; do sleep 5; n=$((n + 1)); done
  [ $n -ge 72 ] && { echo "the emulator didn't start: $(tail -3 "$T/emu.log")"; exit 4; }
  echo "emulator up after $((n * 5)) s"; sleep 15
fi
[ "$(adb shell settings get global airplane_mode_on | tr -d '\r')" = 1 ] && adb shell cmd connectivity airplane-mode disable
adb uninstall $PKG > /dev/null 2>&1 # (a first start, as a new phone has it)
adb install "$(cygpath -w "$PWD/$APK")" | tail -1
F=/data/user/0/$PKG/files
ok=0; bad=0
log() { adb shell run-as $PKG cat files/run.log 2> /dev/null | tr -d '\r'; }
check() { if log | grep -q "$2"; then echo "  ok   $1"; ok=$((ok + 1)); else echo "  MISS $1 (no \"$2\" in the app's log)"; bad=$((bad + 1)); fi; }
# shot <file>: the screen's picture — taken again, up to twice, when the app's part of it is all black: the emulator's
# capture of a Vulkan window sometimes is, while the app's log has it drawing every frame
shot() {
  local k
  for k in 1 2 3; do
    adb exec-out screencap -p > "$1"
    python -c "import sys;from PIL import Image;sys.exit(Image.open(sys.argv[1]).convert('L').crop((0,200,1080,1400)).getextrema()[1] == 0)" "$(cygpath -w "$1")" 2> /dev/null && return 0
    echo "  (a black picture, taken again)"; sleep 2
  done
}
# run <name> <secs> [--do words]: the app started afresh with these words, a picture after <secs>
run() {
  local name=$1 secs=$2; shift 2
  adb shell input keyevent KEYCODE_HOME; sleep 2 # (the one before sent out of sight first, as a person leaves it: it keeps what it has)
  adb shell am force-stop $PKG
  printf '%s\n' --net http://10.0.2.2:$P --log $F/run.log "$@" > "$T/args.txt" # (a word a line)
  adb push "$(cygpath -w "$T/args.txt")" /data/local/tmp/nf-args.txt > /dev/null 2>&1
  adb shell run-as $PKG sh -c "'mkdir -p files; rm -f files/run.log; cat /data/local/tmp/nf-args.txt > files/args.txt'"
  adb logcat -c
  adb shell am start -n $PKG/io.github.volodya_rua.netherflow.MainActivity > /dev/null
  sleep "$secs"
  shot "$OUT/$name.png" && echo "$name: $OUT/$name.png ($(stat -c %s "$OUT/$name.png") bytes)"
  adb logcat -d -s NetherFlow:I | tr -d '\r' > "$OUT/$name.logcat.txt"
  log > "$OUT/$name.log.txt"
}
run home 14 --do agree,look
check "home drawn, the terms agreed to (a first start's own page)" "agreement agreed"
grep -q "from Kotlin: hello" "$OUT/home.logcat.txt" && { echo "  ok   the bridge: Rust → Kotlin → Rust"; ok=$((ok + 1)); } || { echo "  MISS the bridge"; bad=$((bad + 1)); }
grep -q "from Kotlin: insets" "$OUT/home.logcat.txt" && { echo "  ok   the system's bars given to Rust (insets)"; ok=$((ok + 1)); } || { echo "  MISS the insets"; bad=$((bad + 1)); }
run search 12 --do "find:crystal,look,look,look,look"
check "a search through the stand-in" "found \"crystal\" | quick false | songs [1-9]"
run play 22 --do "find:crystal,look,look,look,result:0,look,look,look,look,look,look,look,look,stage"
check "a found song's stream (Opus, YouTube's 251)" "stream Crystal Clear | .* | itag 251"
check "the engine playing it" "^sound "
check "its lyrics, word by word" "word-synced lyrics"
adb shell dumpsys media_session > "$OUT/play.media_session.txt"
adb shell dumpsys audio > "$OUT/play.audio.txt"
grep -q "type:AAudio .*state:started attr:AudioAttributes: usage=USAGE_MEDIA" "$OUT/play.audio.txt" && { echo "  ok   Android: the app's AAudio player started, as music (dumpsys audio)"; ok=$((ok + 1)); } || { echo "  MISS Android's player (dumpsys audio)"; bad=$((bad + 1)); }
run settings 10 --do "settings,look"
n1=$(log | grep -c "change panel"); adb shell input keyevent KEYCODE_BACK; sleep 2
[ "$(log | grep -c "change panel")" -gt "$n1" ] && { echo "  ok   the phone's Back closes Settings"; ok=$((ok + 1)); } || { echo "  MISS the phone's Back"; bad=$((bad + 1)); }
# part 2: the music out of sight, the phone's controls, audio focus, the keyboard, Back, links
yes_() { echo "  ok   $1"; ok=$((ok + 1)); }
no_() { echo "  MISS $1"; bad=$((bad + 1)); }
ours() { adb shell dumpsys media_session | grep -A12 "NetherFlow $PKG" | grep -m1 -o "{state=[A-Z]*" | tr -d '{'; }
run bg 1 --do "find:crystal,look,look,look,result:0,look,look,look,look,look,look,seek:0.9"
n=0; until log | grep -q "^do seek" || [ $n -ge 80 ]; do sleep 0.25; n=$((n + 1)); done
adb shell input keyevent KEYCODE_HOME; sleep 1 # (out of sight before the song's end)
before=$(log | grep -c "^play ")
adb shell dumpsys notification --noredact | grep -A30 "pkg=$PKG" | grep -q "android.title=String (Crystal Clear)" && yes_ "the notification: the song's name" || no_ "the notification"
sleep 40
[ "$(log | grep -c "^play ")" -gt "$before" ] && yes_ "out of sight, a song's end starts the next" || no_ "the next song out of sight"
adb shell cmd media_session dispatch pause; sleep 3
[ "$(ours)" = state=PAUSED ] && yes_ "the phone's pause, out of sight (media session)" || no_ "pause from the media session ($(ours))"
adb shell cmd media_session dispatch play; sleep 3
before=$(log | grep -c "^play "); adb shell cmd media_session dispatch next; sleep 6
[ "$(log | grep -c "^play ")" -gt "$before" ] && yes_ "the phone's next, out of sight" || no_ "next from the media session"
adb emu gsm call 5551234 > /dev/null; sleep 6; s1=$(ours)
adb emu gsm cancel 5551234 > /dev/null; sleep 6; s2=$(ours)
[ "$s1 $s2" = "state=PAUSED state=PLAYING" ] && yes_ "a call pauses it, its end plays it again (audio focus)" || no_ "audio focus ($s1 $s2)"
run kb 12 --do look
# (the home screen's search box: just above its line — the screen's longest even row between its big lines and
# its song —, wherever the day's two big lines put it)
y=$(python -c "
import sys;from PIL import Image
im=Image.open(sys.argv[1]).convert('L');px=im.load()
def even(y):
    r=[px[x,y] for x in range(100,800,4)];return min(r)>40 and max(r)-min(r)<30
print(next((y for y in range(600,1400) if even(y)),905)-30)" "$(cygpath -w "$OUT/kb.png")")
adb shell input tap 600 $y; sleep 2
adb shell dumpsys input_method | grep -q "mInputShown=true" && yes_ "a tap on a box shows the keyboard" || no_ "the keyboard"
adb shell input tap 432 2020; sleep 2 # (its c)
adb logcat -d -s NetherFlow:I | grep -q "from Kotlin: type 0 c" && yes_ "the keyboard's letters into the app" || no_ "the keyboard's letters"
adb shell input keyevent KEYCODE_BACK; sleep 1; adb shell input keyevent KEYCODE_BACK; sleep 2
adb shell dumpsys activity activities | grep -m1 topResumedActivity | grep -q "$PKG" && no_ "Back on the home screen leaves the app" || yes_ "Back on the home screen leaves the app"
adb shell am start -a android.intent.action.VIEW -d "'https://volodya-rua.github.io/NetherFlow/p/#t.ABC123XYZ'" $PKG > /dev/null 2>&1; sleep 4
adb logcat -d -s NetherFlow:I | grep -q "link true" && yes_ "a NetherFlow link opens in the app" || no_ "a NetherFlow link"
adb shell input keyevent KEYCODE_HOME
echo "the stand-in was asked $(wc -l < "$T/net.log") times"
echo "$ok ok, $bad missed"
[ $bad -eq 0 ]
