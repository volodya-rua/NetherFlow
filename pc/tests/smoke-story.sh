# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Story clips (story.rs) ----------
# Read in by smoke.sh: it uses go, $T, $NET and the stand-in started there. Each run in a folder of its own: its saved
# files land in its profile (a test's own, never Pictures).
# story_files <picture> <video> <picture's w h> <video's w h> <seconds> <frames a second>: read as a phone would read
# them — the picture a JPEG that size; the video an MP4 with H.264 at its size, AAC, that long, that many a second
story_files() {
    python -I - "$@" <<'EOF' || { echo "FAILED: the story's files aren't as made: $1 / $2"; exit 1; }
import struct, sys
jpg, mp4 = open(sys.argv[1], 'rb').read(), open(sys.argv[2], 'rb').read()
pw, ph, vw, vh, secs, fps = map(float, sys.argv[3:9])
i = jpg.find(b'\xff\xc0')
assert jpg[:2] == b'\xff\xd8' and i > 0 and struct.unpack('>HH', jpg[i + 5:i + 9]) == (ph, pw), 'the picture'
m = mp4.rfind(b'moov')  # (its tables, at the end: never a chance 'avc1' in the pictures' own bytes)
i = mp4.find(b'avc1', m)
assert i > 0 and struct.unpack('>HH', mp4[i + 28:i + 32]) == (vw, vh), 'the video: %s' % (struct.unpack('>HH', mp4[i + 28:i + 32]),)
assert mp4.find(b'mp4a') > 0, 'the sound'
n = struct.unpack('>I', mp4[mp4.find(b'stsz', i) + 12:][:4])[0]
i = mp4.find(b'mvhd', m)
scale, dur = struct.unpack('>II', mp4[i + 16:i + 24]) if mp4[i + 4] == 0 else struct.unpack('>IQ', mp4[i + 24:i + 36])
assert secs - 0.1 <= dur / scale <= secs + 0.2, 'its length: %.2f s' % (dur / scale)
assert abs(n / (dur / scale) - fps) < 1.5, 'its frames a second: %.1f' % (n / (dur / scale))
print('ok: %s, %dx%d, %.2f s, %.1f a second' % (sys.argv[2].split('/')[-1], vw, vh, dur / scale, n / (dur / scale)))
EOF
}
# story_done <folder>: the video's first picture, read back by Windows, is the picture drawn; and a story closed leaves
# no video of its own behind
story_done() {
    grep -o 'first frame off by [0-9.]*' "$1/log" | tail -n 1 | awk '{ exit !($5 < 4) }' || { echo "FAILED: the video's first picture isn't the one drawn"; grep -o 'first frame off by [0-9.]*' "$1/log" | tail -n 1; exit 1; }
    ls "$1/p"/netherflow-story-*.mp4 2>/dev/null && { echo "FAILED: a closed story's video was left behind"; exit 1; }
    echo "ok: the story's files, its first picture, nothing left behind"
}
# story_moves <folder> <yes|no>: its background moving through the video (a scene), or still (a picture) — a still one measures
# 0.1, the calmest scene (Tide, the first look) 1.9 and up
story_moves() {
    grep -o 'background moves by [0-9.]*' "$1/log" | tail -n 1 | awk -v want="$2" '{ exit !(want == "yes" ? $4 > 1 : $4 < 0.5) }' || { echo "FAILED: the background's moving isn't $2: $(grep -o 'background moves by [0-9.]*' "$1/log" | tail -n 1)"; exit 1; }
    echo "ok: the background moves: $2 ($(grep -o 'background moves by [0-9.]*' "$1/log" | tail -n 1))"
}
# (a video made: Save video, then up to 40 s while it's drawn and saved — its file in the saved list)
MADE='storyvid,look,wait:.mp4"],look,wait:.mp4"],look,wait:.mp4"],look,wait:.mp4"],look,wait:.mp4"],look'
# a song file (the pretend one: no lyrics, no cover) — its story from where it's paused, on the backdrop's scene drawn
# afresh by the renderer: the picture; Save video (1080p, 30 a second, 15 s); both saved, then Close
mkdir -p "$T/st"
T="$T/st" go "pause,story,look,look,look,storypic,$MADE,storycopy,storyclose,look" 16 \
    'story "Crystal clear" | scene | lyrics 0 plain | line - | clip from ' 'lines in it 0 | ' 'Format=Story Frames=30' '| picture 1080x1920' \
    'video 1080x1920 | 15.0' 'note  | button Save video' 'story copy: a test run, the clipboard left alone' \
    'saved ["NetherFlow - Crystal clear story.jpg", "NetherFlow - Crystal clear story.mp4"]'
story_files "$T/st/p/NetherFlow - Crystal clear story.jpg" "$T/st/p/NetherFlow - Crystal clear story.mp4" 1080 1920 1080 1920 15 30
story_done "$T/st"
story_moves "$T/st" yes
# a found song, from a line being sung, by the song's options: its ⋯, Make a story (last) — its timed lyrics as the
# stage has them, word by word, 20 s from that line with the lines after it on the moving scene, its sound through the
# app's own door; Esc closes it
mkdir -p "$T/sf"
T="$T/sf" go "search,type:crystal,look,look,look,result:0,look,look,look,skip:10,look,click:870:731,look,click:697:681,look,look,look,storyset:Style=Word by word,storyto:+20,look,look,storypic,$MADE,key:Escape,look" 22 \
    'story "Crystal Clear" | scene | lyrics 23 timed | line "Every color running clear again" | clip from 1' 'Style=Word by word' \
    'video 1080x1920 | 20.0' '| 30 fps |' 'saved ["NetherFlow - Crystal Clear story.jpg", "NetherFlow - Crystal Clear story.mp4"]'
story_files "$T/sf/p/NetherFlow - Crystal Clear story.jpg" "$T/sf/p/NetherFlow - Crystal Clear story.mp4" 1080 1920 1080 1920 20 30
story_done "$T/sf"
story_moves "$T/sf" yes
# a song whose lyrics are plain words (untimed): Word by word, then Karaoke, on white — each picture's words spread over
# the clip, lit as they're sung, never a black box where the sung line is
mkdir -p "$T/su"
T="$T/su" go "find:glass harbour,look,look,look,result:0,look,look,look,pause,story,look,look,look,storyset:Background=Colour,storyset:Colour=#FFFFFF,storyset:Cover=Off,storyset:Style=Word by word,look,look,look,storypic,look,storyset:Style=Karaoke,look,look,look,storypic,look,storyclose,look" 16 \
    'story "Glass Harbour" | colour | lyrics 6 plain | line "Lanterns on the harbour wall"' 'Style=Karaoke' \
    'saved ["NetherFlow - Glass Harbour story.jpg", "NetherFlow - Glass Harbour story (1).jpg"]'
python -I - "$T/su/p/NetherFlow - Glass Harbour story.jpg" "$T/su/p/NetherFlow - Glass Harbour story (1).jpg" <<'EOF2' || { echo "FAILED: untimed lyrics drew a black box"; exit 1; }
import sys
from PIL import Image
for f in sys.argv[1:]:
    im = Image.open(f).convert('RGB')
    dark = sum(1 for p in im.getdata() if max(p) < 16)
    assert dark < im.width * im.height // 500, '%s: %d black pixels' % (f, dark)
    print('ok: %s, %d black pixels' % (f.split('/')[-1], dark))
EOF2
# a song whose lyrics are timed lines in Arabic (a stand-in of the part's own: standin_arabic.py), on white: Fade, Word
# by word, then Karaoke — read right to left, the line's first words lit, at its right: what's still to come (where the
# picture differs from Fade's, all lit) at the left
mkdir -p "$T/sr"
NETHERFLOW_ARABIC=1 python tests/standin.py "$T/sr/port" "$T/sr/net.log" &
AR=$!
STANDIN="$STANDIN $AR"
timeout 10 bash -c "until [ -s '$T/sr/port' ]; do :; done" || { echo "FAILED: the story's stand-in for the internet didn't start"; exit 1; }
NET="--net http://127.0.0.1:$(cat "$T/sr/port")" T="$T/sr" go "find:tide and tether,look,look,look,result:0,look,look,look,pause,story,look,look,look,storyset:Background=Colour,storyset:Colour=#FFFFFF,storyset:Cover=Off,storyset:Style=Fade,look,look,look,storypic,look,storyset:Style=Word by word,look,look,look,storypic,look,storyset:Style=Karaoke,look,look,look,storypic,look,storyclose,look" 18 \
    'story "Tide and Tether" | colour | lyrics 8 timed | line "' 'Style=Karaoke' \
    'saved ["NetherFlow - Tide and Tether story.jpg", "NetherFlow - Tide and Tether story (1).jpg", "NetherFlow - Tide and Tether story (2).jpg"]'
kill $AR 2>/dev/null
cp "$T/sr/p/NetherFlow - Tide and Tether story (1).jpg" "${SHOTS:-$T}/story-arabic-word-by-word.jpg"
cp "$T/sr/p/NetherFlow - Tide and Tether story (2).jpg" "${SHOTS:-$T}/story-arabic-karaoke.jpg"
python -I - "$T/sr/p/NetherFlow - Tide and Tether story.jpg" "$T/sr/p/NetherFlow - Tide and Tether story (1).jpg" "$T/sr/p/NetherFlow - Tide and Tether story (2).jpg" <<'EOF2' || { echo "FAILED: a right-to-left line isn't lit from the right"; exit 1; }
import sys
from PIL import Image
fade = Image.open(sys.argv[1]).convert('RGB')
for f in sys.argv[2:]:
    im = Image.open(f).convert('RGB')
    xs = [i % im.width for i, (a, b) in enumerate(zip(fade.getdata(), im.getdata())) if sum(abs(x - y) for x, y in zip(a, b)) > 90]
    assert len(xs) > 200, '%s: nothing still to come (%d)' % (f, len(xs))
    mid = sum(xs) / len(xs)
    assert mid < im.width * 0.45, '%s: what is still to come is at %.0f of %d, not at the left' % (f, mid, im.width)
    print('ok: %s, still to come at %.0f of %d (the left), lit at the right' % (f.split('/')[-1], mid, im.width))
EOF2
echo "ok: the Arabic story's pictures, ${SHOTS:-$T}/story-arabic-word-by-word.jpg and ${SHOTS:-$T}/story-arabic-karaoke.jpg"
# Square, on your picture (a still one, copied into the profile's folder: still there later), dimmed, no lyrics, at 720p
mkdir -p "$T/sq"
PIC=$(cygpath -m "$PWD/tests/pic-qr.png")
T="$T/sq" go "pause,story,look,look,storyset:Format=Square,storyfile:$PIC,storyset:Dim=50,storyset:Lyrics=Off,storyset:Video=720p,look,look,look,storypic,$MADE,storyclose,look" 16 \
    'story "Crystal clear" | picture | ' 'Background=Picture or video' 'Dim=50' 'Lyrics=Off' 'Picture=' '| picture 1080x1080' 'video 720x720 | 15.0' \
    'saved ["NetherFlow - Crystal clear story.jpg", "NetherFlow - Crystal clear story.mp4"]'
ls "$T/sq/p/story/"*.* >/dev/null 2>&1 || { echo "FAILED: your picture wasn't kept in the profile's folder"; exit 1; }
story_files "$T/sq/p/NetherFlow - Crystal clear story.jpg" "$T/sq/p/NetherFlow - Crystal clear story.mp4" 1080 1080 720 720 15 30
story_done "$T/sq"
story_moves "$T/sq" no
# your picture moving: a GIF (9:16, each frame at its own time, round and round) and an AVIF (wide, 60 a second), their
# files kept as they are; the picture their first frame, said so by the choice
for kind in gif:Story:1080:1920:30 avif:Wide:1920:1080:60; do
    IFS=: read -r ext fmt vw vh fps <<<"$kind"
    mkdir -p "$T/sm$ext"
    PIC=$(cygpath -m "$PWD/tests/pic-moving.$ext")
    T="$T/sm$ext" go "pause,story,look,look,storyset:Format=$fmt,storyset:Frames=$fps,storyfile:$PIC,storyset:Lyrics=Off,look,look,look,storypic,$MADE,storyclose,look" 16 \
        'story "Crystal clear" | picture | ' 'Background=Picture or video' "| picture ${vw}x${vh}" 'back note It moves in the video' "video ${vw}x${vh} | 15.0" \
        'saved ["NetherFlow - Crystal clear story.jpg", "NetherFlow - Crystal clear story.mp4"]'
    ls "$T/sm$ext/p/story/"*."$ext" >/dev/null 2>&1 || { echo "FAILED: your moving $ext wasn't kept as it is"; exit 1; }
    story_files "$T/sm$ext/p/NetherFlow - Crystal clear story.jpg" "$T/sm$ext/p/NetherFlow - Crystal clear story.mp4" "$vw" "$vh" "$vw" "$vh" 15 "$fps"
    story_done "$T/sm$ext"
    story_moves "$T/sm$ext" yes
done
# your video: a short one made by the story's own encoder (3 s of a moving scene, wide, 720p), then a 9:16 story of 15 s
# on it — read as it's made, round again from its start, never its own sound — and on a broken one: the cover, said why
mkdir -p "$T/sv0" "$T/sv"
T="$T/sv0" go "pause,story,look,look,storyset:Background=Rings,storyset:Format=Wide,storyset:Video=720p,storyset:Lyrics=Off,storyto:+3,look,look,look,$MADE,storyclose,look" 16 \
    'video 1280x720 | 3.0' 'saved ["NetherFlow - Crystal clear story.mp4"]'
mv "$T/sv0/p/NetherFlow - Crystal clear story.mp4" "$T/sv/short.mp4"
head -c 3000 "$T/sv/short.mp4" >"$T/sv/broken.mp4"
VID=$(cygpath -m "$T/sv/short.mp4")
T="$T/sv" go "pause,story,look,look,storyfile:$VID,look,look,look,storypic,$MADE,look,look,storyfile:$(cygpath -m "$T/sv/broken.mp4"),look,look,look,look" 30 \
    'story "Crystal clear" | picture | ' 'Picture=' '| picture 1080x1920' 'back note It moves in the video' 'video 1080x1920 | 15.0' '| 30 fps |' \
    'saved ["NetherFlow - Crystal clear story.jpg", "NetherFlow - Crystal clear story.mp4"]' "back note That file couldn't be played. The cover shows instead."
[ "$(ls "$T/sv/p/story/"*.mp4 2>/dev/null | wc -l)" = 1 ] || { echo "FAILED: your video wasn't kept, or the one it replaced wasn't removed"; ls "$T/sv/p/story/"; exit 1; }
story_files "$T/sv/p/NetherFlow - Crystal clear story.jpg" "$T/sv/p/NetherFlow - Crystal clear story.mp4" 1080 1920 1080 1920 15 30
story_moves "$T/sv" yes
# (the maker with a video chosen, its Background part scrolled to: a picture to look at)
timeout 180 "$EXE" --offscreen --mute --demo --size 1280x800 --profile "$T/sv/p2" --log "$T/sv/log2" $NET --do "pause,story,look,look,storyfile:$VID,look,look,look,look,look,storyscroll:1250,look,look" --shot "$T/story-maker-video.png" --at 6 --quit 7 ||
    { echo "FAILED: the maker with a video"; exit 1; }
grep -qF 'back note It moves in the video' "$T/sv/log2" && [ -s "$T/story-maker-video.png" ] || { echo "FAILED: the maker with a video isn't shown"; exit 1; }
echo "ok: the maker with a video, $T/story-maker-video.png"
# Wide, at 60 a second, the cover a turning record, karaoke, the beat bars and the timeline
mkdir -p "$T/sw"
T="$T/sw" go "pause,story,look,look,storyset:Format=Wide,storyset:Frames=60,storyset:Cover=Record,storyset:Style=Karaoke,storyset:Beat bars=On,storyset:Timeline=On,look,look,look,storypic,$MADE,storyclose,look" 16 \
    'Format=Wide' 'Frames=60' '| picture 1920x1080' 'video 1920x1080 | 15.0' '| 60 fps |' \
    'saved ["NetherFlow - Crystal clear story.jpg", "NetherFlow - Crystal clear story.mp4"]'
story_files "$T/sw/p/NetherFlow - Crystal clear story.jpg" "$T/sw/p/NetherFlow - Crystal clear story.mp4" 1920 1080 1920 1080 15 60
story_done "$T/sw"
# the maker itself, at 1280 x 800 and 900 x 640 (its options' Background part scrolled to): pictures to look at
for size in 1280x800 900x640; do
    mkdir -p "$T/sm-$size"
    timeout 180 "$EXE" --offscreen --mute --demo --size $size --profile "$T/sm-$size/p" --log "$T/sm-$size/log" $NET --do "pause,story,look,look,storyset:Style=Pop,look,look,look,look,look,storyscroll:820,look,look" --shot "$T/story-maker-$size.png" --at 5.5 --quit 6.5 ||
        { echo "FAILED: the maker at $size"; exit 1; }
    grep -qF 'story "Crystal clear" | ' "$T/sm-$size/log" && [ -s "$T/story-maker-$size.png" ] || { echo "FAILED: the maker at $size isn't shown"; exit 1; }
done
echo "ok: the maker's pictures, $T/story-maker-1280x800.png and $T/story-maker-900x640.png"
# the backgrounds a story draws itself: the Gradient's, then the Cover's — each picture saved, the second beside the
# first, numbered
mkdir -p "$T/sg"
T="$T/sg" go "set:Background=Gradient,pause,story,look,look,look,storypic,look,set:Background=Cover,story,look,look,look,storypic,look" 7 \
    'story "Crystal clear" | gradient | ' 'saved ["NetherFlow - Crystal clear story.jpg"]' 'story "Crystal clear" | cover | ' \
    'saved ["NetherFlow - Crystal clear story (1).jpg"]'
story_done "$T/sg"
# Your stats' card, for a story: the page's shareStory of its picture (stats.rs saves it) — a picture of 1080 x 1920
mkdir -p "$T/sc"
T="$T/sc" go "statslisten:60,pause,stats,statscard,look,look,look" 3.5 'said Saved to ' 'netherflow-stats-month.png'
python -I - "$T/sc/p/netherflow-stats-month.png" <<'EOF' || { echo "FAILED: the stats card isn't a picture 1080 x 1920"; exit 1; }
import struct, sys
b = open(sys.argv[1], 'rb').read(24)
sys.exit(0 if b[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack('>II', b[16:24]) == (1080, 1920) else 1)
EOF
echo "ok: the stats card, a picture 1080 x 1920"
# the app's own background, As the app: Pictures on a moving GIF — filling the frame, moving through the video (Wide:
# its corner changes there); then Your video with no connection — the cover, saying why, at once, and a video still made
mkdir -p "$T/sp"
PICG=$(cygpath -m "$PWD/tests/pic-moving.gif")
T="$T/sp" go "set:Background=Pictures,pictures:$PICG,look,pause,story,look,look,storyset:Format=Wide,storyset:Video=720p,look,look,look,$MADE,storyclose,look" 16 \
    'story "Crystal clear" | pictures | ' 'back note It moves in the video' 'video 1280x720 | 15.0'
story_moves "$T/sp" yes
mkdir -p "$T/syv"
NET="--net 127.0.0.1:9" T="$T/syv" go "set:Video link=https://youtu.be/mvofficial1,pause,story,look,look,look,storyset:Background=Your video,storyset:Video=720p,look,look,$MADE,storyclose,look" 14 \
    'story "Crystal clear" | video | ' "back note Your video couldn't load: no connection. The cover shows instead." 'video 720x1280 | 15.0'
echo "ok: the app's Pictures and Your video in the story"
