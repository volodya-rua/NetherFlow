# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- what's under the sung line: its translation and backing vocals (Customize › Lyrics › Translation line and
# Backing vocals, Overlay next line's Translation: lyrics/fetch.rs, lyrics/timing.rs, lyrics/stage/under.rs, overlay.rs,
# overlay/win.rs; read in by smoke.sh: go, $T, $NET and the stand-in are its) ----------
# (the stand-in's AMLL TTML entry for Crystal Clear — tests/standin_lyrics.py — has them on its third line, "I can hear
# the river call my name": "(ooh)" sung over its last word, from 16.9 s, and its translation "traduction". A profile of
# its own; a test run's overlay is made off the screen and never shown: its picture is what it drew, to a PNG)
NET0=$NET
rm -rf "$T/ptr" "$T"/tr-*.png
NET="$NET0 --profile $T/ptr"
TR_AT=$(cygpath -m "$T" 2>/dev/null || echo "$T")
LINE="find:crystal,look,look,look,result:0,look,look,look,look,look,seek:0.148,look,look"
# the song page: both kept from the AMLL entry through the fetch, on their own line, the others none; shown only once
# picked (an empty profile's: neither, as ever); then back as they were
go "set:Show=Lyrics,set:Extreme lyrics=Off,$LINE,set:Translation line=Under the line,set:Backing vocals=Small,seek:0.148,look,look,set:Translation line=Off,set:Backing vocals=Hidden,look" 10 \
    'lyrics Crystal Clear | word-synced lyrics | lines 24 | words true | from The Testers — Crystal Clear (AMLL) | line 2 "I can hear the river call my name"' \
    '   lyricsunder translation Off | backing Hidden | lines 1 1 | tr "traduction" | bg "(ooh)"' 'knob Translation line = Under the line' 'knob Backing vocals = Small' \
    '   lyricsunder translation Under the line | backing Small | lines 1 1 | tr "traduction" | bg "(ooh)"' 'knob Backing vocals = Hidden'
grep -a '^   lyricsunder ' "$T/log" | tail -n 1 | grep -qF 'translation Off | backing Hidden |' || { echo "FAILED, run $n: Translation line and Backing vocals back as they were aren't"; grep -a 'lyricsunder' "$T/log" | tail -n 3; exit 1; }
# the line after it has none
go "$LINE,seek:0.19,look,look" 6 '   lyricsunder translation Off | backing Hidden | lines 1 1 | tr "" | bg ""'
# the overlay: the translation one more choice under the line; the backing vocals while Backing vocals is Small — a row
# of their own under it, lit as they're sung, the window taller by it; each picture paused at 17.1 s ("(ooh)" sung from
# 16.9 s, the line after from 17.65 s), the line kept while paused; then each back as it was
OVL="island:front:0,set:Lyrics overlay=On,set:Overlay when paused=Keep the line,$LINE,wait:overlay line"
go "$OVL,set:Overlay next line=Translation,wait:overlay line,seek:0.171,pause,look,look,island:ovlshot:$TR_AT/tr-ovl-tr.png,look,play,seek:0.148,set:Backing vocals=Small,wait:overlay line,seek:0.171,pause,look,look,island:ovlshot:$TR_AT/tr-ovl-both.png,look,play,seek:0.148,set:Backing vocals=Hidden,set:Overlay next line=Next line,rest:1,set:Overlay when paused=Hide,look" 24 \
    'overlay line I can hear the river call my name | words 8 | light true' 'knob Overlay next line = Translation' '| under traduction | bg -' '| under traduction | bg 1 (ooh)' \
    'knob Backing vocals = Hidden' 'knob Overlay next line = Next line' 'overlay shot ok'
# (the line as it was before the rest: the song goes on after it)
back=$(sed -n '1,/^do rest:1/p' "$T/log" | grep -a '^overlay line ' | tail -n 1)
case "$back" in *'I can hear the river call my name | words 8 | light true | size '*'| next true | under Nothing here will ever be the same | bg -'*) ;; *) echo "FAILED, run $n: the overlay's line back as it was isn't: $back"; grep -aE '^do |overlay line' "$T/log" | tail -n 12; exit 1;; esac
python -I - "$T/log" "$T" <<'PY' || { echo "FAILED, run $n: the overlay's backing vocals"; grep -E '^do |overlay (line|placed|shot)' "$T/log" | tail -n 30; exit 1; }
import re, sys
from PIL import Image
log = open(sys.argv[1], encoding="utf-8", errors="replace").read().splitlines()
sizes = [tuple(map(int, m.groups())) for m in map(re.compile(r"overlay placed -?\d+,-?\d+ \| (\d+)x(\d+)").search, log) if m]
print("placed", sizes)
assert sizes and any(h > sizes[0][1] for _, h in sizes), "the window taller while they're shown"
assert sizes[-1] == sizes[0], "and as it was after"
a, b = (Image.open(f"{sys.argv[2]}/tr-ovl-{n}.png").convert("RGBA") for n in ("tr", "both"))
ink = lambda i: i.getchannel("A").point(lambda v: 255 if v > 60 else 0).getbbox()
print("translation", a.size, ink(a), "| with the backing vocals", b.size, ink(b))
assert b.size[1] > a.size[1] and ink(b)[3] - ink(b)[1] > ink(a)[3] - ink(a)[1], "a row more"
PY
NET=$NET0
