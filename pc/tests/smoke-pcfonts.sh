# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Settings › Lyrics font › Your PC's fonts… (sysfonts.rs): read in by smoke.sh — its go, $T and $NET. A stand-in for
# this PC's font folders (NETHERFLOW_FONT_DIRS): four of Windows' own (one a .ttc), copied from its folder, and one a user added
# (tests/font-added.ttf: Orbitron, the app's own). Only the added one is listed; searched for; picked — its file copied
# into the profile's fonts/ folder and handed to Settings › Lyrics font as "own:<file>". A profile of its own.
NET0=$NET
rm -rf "$T/pcf" "$T/pcdirs"
mkdir -p "$T/pcf" "$T/pcdirs/a" "$T/pcdirs/b"
for f in arial.ttf segoeui.ttf cambria.ttc; do cp "C:/Windows/Fonts/$f" "$T/pcdirs/a/"; done
cp C:/Windows/Fonts/consola.ttf "$T/pcdirs/b/"
cp tests/font-added.ttf "$T/pcdirs/b/Orbitron-wght.ttf"
export NETHERFLOW_FONT_DIRS="$(cygpath -w "$T/pcdirs/a");$(cygpath -w "$T/pcdirs/b")"
NET="$NET0 --profile $T/pcf"
# (the chip on Settings › Lyrics font opens it)
go "settings,set:Settings=Advanced,look,set:Lyrics font=Your PC's fonts…,look,look,look" 4 '| found 1 | shown 1 [Orbitron] |'
go "pcfonts,look,look,pcfontsfind:zz,look,pcfontsfind:orbi,look,pcfontspick:Orbitron,look" 4 '| shown 0 [] |' '| shown 1 [Orbitron] |' 'did Orbitron -> fonts/Orbitron-wght.ttf (set ' 'pcfonts open false'
cmp -s "$T/pcf/fonts/Orbitron-wght.ttf" tests/font-added.ttf || { echo "FAILED: the picked font wasn't copied into the profile's fonts folder"; exit 1; }
# (picked again: the same file kept, no second copy; Esc closes it)
go "pcfonts,look,look,pcfontspick:Orbitron,look,pcfonts,look,key:Escape,look" 4 'did Orbitron -> fonts/Orbitron-wght.ttf (set ' 'pcfonts open false'
[ "$(ls "$T/pcf/fonts" | wc -l)" = 1 ] || { echo "FAILED: a second copy was made"; ls "$T/pcf/fonts"; exit 1; }
# (none added: the words saying so)
rm "$T/pcdirs/b/Orbitron-wght.ttf"
go "pcfonts,look,look" 3 '| found 0 | shown 0 [] |'
unset NETHERFLOW_FONT_DIRS
NET=$NET0
