# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Broken and crafted things read (read in by smoke.sh: go, $T, $NET and the stand-in are its), in a profile of its own:
# the app never falls over, nothing kept is lost, and each is done with at once (the rest: each file's own unit tests)
SAFE_T=$T
T=$SAFE_T/safe
mkdir -p "$T"
# an imported list's record broken in the store (its covers still to get a word, not an object: edited by hand, or an
# older app's), the list imported again: it says what's new in it (it fell over — the record written into)
go "import:https://open.spotify.com/playlist/roadsongs0000000000000,look,look,look,look" 3.5 'bridge said Imported Road songs: 30 songs, ready to play'
python - "$T/p/store.json" <<'EOF'
import json, sys
s = json.load(open(sys.argv[1], encoding="utf-8"))
for r in s["netherflow.bridge.lists"].values():
    r["prep"] = "broken"
json.dump(s, open(sys.argv[1], "w", encoding="utf-8"))
EOF
go "import:https://open.spotify.com/playlist/roadsongs0000000000000,look,look,look,look" 3.5 'bridge said Road songs: looking for new songs in it…' 'bridge said Road songs: nothing new in it'
# a half-written store.json (a disk's fault, or a hand's): kept aside as store.json.bad before anything is written over
# it, the app starting afresh (it was written over: the library and settings gone)
head -c 300 "$T/p/store.json" > "$T/half"
cp "$T/half" "$T/p/store.json"
go "look,look" 2 'lists []'
cmp -s "$T/half" "$T/p/store.json.bad" || { echo "FAILED, run $n: a store.json that couldn't be read wasn't kept aside as store.json.bad"; ls "$T/p"; exit 1; }
# a picture of 40,000 corner squares (no code: 1 px a module, 8 px apart) to Scan a QR code: looked through at once
# (each square was compared with all the others found: many seconds)
python - "$T/marks.png" <<'EOF'
import struct, sys, zlib
rows = [bytes([255] * 8) * 200] + [(bytes([255]) + bytes(0 if min(i, j, 6 - i, 6 - j) != 1 else 255 for i in range(7))) * 200 for j in range(7)]
raw = b"".join(b"\x00" + rows[y % 8] for y in range(1600))
chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1600, 1600, 8, 0, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
EOF
go "importpage,scan,scanpic:$(cygpath -m "$T/marks.png" 2>/dev/null || echo "$T/marks.png"),look,look,look,look" 4 'scan said No QR code found: try a sharper picture.'
T=$SAFE_T
