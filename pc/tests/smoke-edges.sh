# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- the beat on the screen's edges and the Pictures background (edges.rs, edges/; read in by smoke.sh: go, $T,
# $NET and the stand-in are its). The profile is the one every run shares: left as it was found — the edges Off, the
# background Smoke ----------
# each edge look put on in turn by its row, on the player's screen, drawn; Rim with its own rows; the last one kept
go "stage,set:Beat on the screen edges=On,set:Edge look=Wave,look,set:Edge look=Bars,look,set:Edge look=Neon,look,set:Edge look=Glow,look,set:Edge look=Aurora,look,set:Edge look=Spikes,look,set:Edge size=Large,set:Edge look=Rim,set:Rim glow=Bright,look,set:Edge look=Trace,look" 11.6 \
    'edges On | edge Wave | size Medium | rim Music Medium Mood 50/50 | drawn true' 'edge Bars | size Medium' 'edge Neon | size Medium' 'edge Glow | size Medium' \
    'edge Aurora | size Medium' 'edge Spikes | size Medium' \
    'edge Rim | size Large | rim Music Bright Mood 50/50 | drawn true' 'edge Trace | size Large | rim Music Bright Mood 50/50 | drawn true'
# (started again: kept) Rim's colours your own: the app's own picker opened at it (15 Dec: Windows' box no more); the
# mix is kept
go "stage,look,set:Edge look=Rim,set:Rim colours=Custom,set:Your rim colours=Primary,look,set:Rim mix=85/15,look" 4 'edges On | edge Trace | size Large | rim Music Bright Mood 50/50' \
    'picker open | Your rim colours | #' 'edge Rim | size Large | rim Music Bright Custom 50/50' 'rim Music Bright Custom 85/15'
# the Pictures background: picked with none of your own yet (Windows' file box is never opened in a test: two small
# pictures given instead), the first fades in; they're kept in the profile
python - "$T" <<'PY'
import struct, sys, zlib
def png(path, w, h, px):
    rows = b''.join(b'\0' + bytes(c for x in range(w) for c in px(x, y)) for y in range(h))
    chunk = lambda kind, data: struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
    with open(path, 'wb') as f:
        f.write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(rows)) + chunk(b'IEND', b''))
png(sys.argv[1] + '/a.png', 96, 60, lambda x, y: (x * 2, 60, 200 - y * 3))
png(sys.argv[1] + '/b.png', 60, 96, lambda x, y: (230, y * 2, x * 4))
PY
P=$(cygpath -m "$T" 2>/dev/null || echo "$T")
go "moods,set:Background=Pictures,look,pictures:$P/a.png|$P/b.png,look,look,look" 4.5 "said Your pictures: Windows' file box isn't opened in a test" \
    'pictures 2 | on true | at 0 | shown true | dim Medium | blur Off | change Each song' 'said 2 pictures added, kept on this device only'
kept=$(ls "$T/p/pictures" | wc -l)
[ "$kept" = 2 ] || { echo "FAILED: $kept pictures kept in the profile, not 2"; exit 1; }
# (started again: kept) the next song, the next picture (once the first has faded in); then its rows
go "moods,look,next,look,look,look,set:Picture dim=High,set:Picture blur=Soft,set:Picture change=Every 30 s,look,look" 5.5 \
    'pictures 2 | on true | at 0 | shown true | dim Medium' 'pictures 2 | on true | at 1 | shown true' 'at 1 | shown true | dim High | blur Soft | change Every 30 s'
# (started again: kept, the one shown too) Clear: none kept, the mood's gradient; then all as it was found
go "moods,look,set:Your pictures=Clear,look,set:Picture dim=Medium,set:Picture blur=Off,set:Picture change=Each song,set:Background=Smoke,set:Rim colours=Mood,set:Rim mix=50/50,set:Rim glow=Medium,set:Edge size=Medium,set:Edge look=Wave,set:Beat on the screen edges=Off,look" 7.5 \
    'pictures 2 | on true | at 1 | shown true | dim High | blur Soft | change Every 30 s' 'pictures 0 | on true | at 0 | shown false' 'said Your pictures are cleared from this device' \
    'edges Off | edge Wave | size Medium | rim Music Medium Mood 50/50' 'pictures 0 | on false | at 0 | shown false | dim Medium | blur Off | change Each song' 'bg Smoke'
kept=$(ls "$T/p/pictures" | wc -l)
[ "$kept" = 0 ] || { echo "FAILED: $kept pictures left in the profile after Clear"; exit 1; }
