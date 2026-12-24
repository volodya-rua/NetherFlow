# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- NetherFlow's own installer and uninstaller (setup.rs) — read in by smoke.sh: $EXE and $T are its ----------
# Every folder under a test folder (--install-root) and a fake registry (a file of lines): never this PC's own.
# make_setup.py on this exe (MAKE_SETUP: where it is, when the tests run from a copy); a profile.txt carried, pointing
# at a test settings folder; Install pressed: the program, profile.txt, both shortcuts, the Apps entry; once more:
# an Update in place; then the installed program's --uninstall, Remove pressed: all it made gone, the settings kept
S="$T/setup"
rm -rf "$S"; mkdir -p "$S/build" "$S/root/Data"
fail() { echo "FAILED, setup: $1"; for f in "$S"/log*; do echo "-- $f"; cat "$f"; done; [ -f "$S/reg.txt" ] && cat "$S/reg.txt"; exit 1; }
cp "$EXE" "$S/build/NetherFlow.exe"
printf '%s' "$(cygpath -w "$S/root/Data")" > "$S/build/profile.txt"
echo keep > "$S/root/Data/store.json"; echo mine > "$S/root/Data/mine.txt"
python "${MAKE_SETUP:-../tools/make_setup.py}" "$S/build" || fail "make_setup.py"
export NETHERFLOW_FAKE_REG="$S/reg.txt"
P="$S/root/Programs/NetherFlow"
timeout 150 "$S/build/NetherFlow-Setup.exe" --offscreen --install-root "$(cygpath -w "$S/root")" --log "$S/log1" --do "press:Install" --quit 10 || fail "the setup fell over ($?)"
grep -q "state Done" "$S/log1" || fail "no Done after Install"
grep -q "^open .*NetherFlow.exe" "$S/log1" || fail "Open NetherFlow when done didn't open it"
cmp -s "$EXE" "$P/NetherFlow.exe" || fail "the installed program isn't the build's"
cmp -s "$S/build/profile.txt" "$P/profile.txt" || fail "profile.txt not carried"
[ -s "$S/root/Start Menu/NetherFlow.lnk" ] && [ -s "$S/root/Desktop/NetherFlow.lnk" ] || fail "a shortcut missing"
K='HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\NetherFlow-Native'
for want in "$K | DisplayName = NetherFlow" "$K | Publisher = Volodya.rua" "$K | UninstallString = \"$(cygpath -w "$P")\\NetherFlow.exe\" --uninstall" "$K | NoModify = dword:1"; do
    grep -qF -- "$want" "$S/reg.txt" || fail "no registry line: $want"
done
echo "ok setup: installed"
# (installed: the button says Update, the files replaced in place)
timeout 150 "$S/build/NetherFlow-Setup.exe" --offscreen --install-root "$(cygpath -w "$S/root")" --log "$S/log2" --do "press:Update" --quit 10 || fail "the update fell over ($?)"
grep -q "state Done" "$S/log2" || fail "no Done after Update"
cmp -s "$EXE" "$P/NetherFlow.exe" || fail "the updated program isn't the build's"
echo "ok setup: updated"
# NetherFlow open (the installed one, its settings folder locked): Update and Remove both ask to close it first
"$P/NetherFlow.exe" --offscreen --mute --net 127.0.0.1:9 --size 1280x720 --one-copy --profile "$(cygpath -w "$S/root/Data")" --log "$S/log-app" --quit 40 & APP=$!
sleep 8
timeout 150 "$S/build/NetherFlow-Setup.exe" --offscreen --install-root "$(cygpath -w "$S/root")" --log "$S/log4" --do "press:Update" --shot "$S/busy-update.png" --at 5 --quit 6 || fail "the busy update fell over ($?)"
grep -q "state Busy" "$S/log4" || fail "no Busy when NetherFlow is open (update)"
timeout 150 "$P/NetherFlow.exe" --uninstall --offscreen --install-root "$(cygpath -w "$S/root")" --log "$S/log5" --do "press:Remove" --shot "$S/busy-remove.png" --at 5 --quit 6 || fail "the busy uninstaller fell over ($?)"
grep -q "state Busy" "$S/log5" || fail "no Busy when NetherFlow is open (remove)"
grep -qxF "delete $K" "$S/reg.txt" && fail "the Apps entry went while NetherFlow was open"
[ -f "$P/NetherFlow.exe" ] && [ -f "$P/profile.txt" ] || fail "files went while NetherFlow was open"
kill $APP 2>/dev/null; wait $APP 2>/dev/null
[ -n "$SHOTS" ] && cp "$S"/busy-*.png "$SHOTS/"
echo "ok setup: asks to close NetherFlow first"
# the uninstaller: removed only what the installer made; the program and its folder a moment after it closes
timeout 150 "$P/NetherFlow.exe" --uninstall --offscreen --install-root "$(cygpath -w "$S/root")" --log "$S/log3" --do "press:Remove" --quit 6 || fail "the uninstaller fell over ($?)"
grep -q "state Done" "$S/log3" || fail "no Done after Remove"
for i in 1 2 3 4 5 6 7 8; do [ -e "$P" ] && sleep 1; done
[ -e "$P" ] && fail "the program's folder is still there"
[ -e "$S/root/Start Menu/NetherFlow.lnk" ] || [ -e "$S/root/Desktop/NetherFlow.lnk" ] && fail "a shortcut is still there"
grep -qxF "delete $K" "$S/reg.txt" || fail "the Apps entry not removed"
[ -f "$S/root/Data/mine.txt" ] || { ls -la "$S/root/Data"; fail "the settings folder went, unasked"; }
echo "ok setup: removed, settings kept"
# an older NetherFlow 1.6.5 installed (a stand-in: its Apps entry, its program, an uninstaller that takes both off):
# Setup says Update, takes it off first by its own uninstaller, then goes into the folder it left
O="$S/root/Programs/NetherFlow"; mkdir -p "$O"; echo old > "$O/NetherFlow.exe"
OK='Software\Microsoft\Windows\CurrentVersion\Uninstall\{5f3b6d1e-7a4c-5e2f-9b8d-1c6a0e4f2d73}'
printf '@echo delete HKCU\\%s>>"%s"\r\n@rmdir /s /q "%s"\r\n' "$OK" "$(cygpath -w "$S/reg.txt")" "$(cygpath -w "$O")" > "$O/Uninstall NetherFlow.cmd"
{ echo "set HKCU\\$OK | DisplayName = NetherFlow"; echo "set HKCU\\$OK | DisplayVersion = 1.6.5"; echo "set HKCU\\$OK | QuietUninstallString = \"$(cygpath -w "$O")\\Uninstall NetherFlow.cmd\" /currentuser /S"; } >> "$S/reg.txt"
timeout 60 "$S/build/NetherFlow-Setup.exe" --offscreen --install-root "$(cygpath -w "$S/root")" --log "$S/log6r" --shot "$S/older-ready.png" --at 1 --quit 3 || fail "the setup over 1.6.5 fell over ($?)"
[ -s "$S/older-ready.png" ] || fail "no picture of the setup over 1.6.5"
timeout 150 "$S/build/NetherFlow-Setup.exe" --offscreen --install-root "$(cygpath -w "$S/root")" --log "$S/log6" --do "press:Update" --shot "$S/older-done.png" --at 9 --quit 12 || fail "the update over 1.6.5 fell over ($?)"
grep -q "state Done" "$S/log6" || fail "no Done after the update over 1.6.5"
grep -qF "delete HKCU\\$OK" "$S/reg.txt" || fail "1.6.5 wasn't taken off" # (its echo ends its line with CR LF)
[ -e "$O/Uninstall NetherFlow.cmd" ] && fail "1.6.5's uninstaller is still there"
cmp -s "$EXE" "$O/NetherFlow.exe" || fail "the program in 1.6.5's folder isn't the build's"
[ -s "$S/root/Start Menu/NetherFlow.lnk" ] || fail "no Start menu shortcut after the update over 1.6.5"
echo "ok setup: an older NetherFlow taken off first, the new one in its folder"
# a test build's install, in its old folder with its old shortcuts: Setup moves it to the new folder
N="$S/root/Programs/NetherFlow-Native"; mkdir -p "$N"; cp "$EXE" "$N/NetherFlow.exe"; cp "$S/build/profile.txt" "$N/profile.txt"
echo x > "$S/root/Start Menu/NetherFlow Native.lnk"; echo x > "$S/root/Desktop/NetherFlow Native.lnk"
echo "set $K | InstallLocation = $(cygpath -w "$N")" >> "$S/reg.txt"
timeout 150 "$S/build/NetherFlow-Setup.exe" --offscreen --install-root "$(cygpath -w "$S/root")" --log "$S/log7" --do "press:Update" --shot "$S/moved-ready.png" --at 1 --quit 10 || fail "the move fell over ($?)"
grep -q "state Done" "$S/log7" || fail "no Done after the move"
[ -e "$N" ] && fail "the old folder is still there"
cmp -s "$EXE" "$P/NetherFlow.exe" || fail "the moved program isn't the build's"
[ -e "$S/root/Start Menu/NetherFlow Native.lnk" ] || [ -e "$S/root/Desktop/NetherFlow Native.lnk" ] && fail "an old-named shortcut is still there"
grep -qxF "set $K | InstallLocation = $(cygpath -w "$P")" "$S/reg.txt" || fail "the Apps entry doesn't name the new folder"
[ -n "$SHOTS" ] && cp "$S"/older-ready.png "$S"/older-done.png "$S"/moved-ready.png "$SHOTS/"
echo "ok setup: a test build moved to the new folder"
unset NETHERFLOW_FAKE_REG
