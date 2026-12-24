# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Island background's Video (island/video.rs; the user's word, 17 Dec: "make it so that i can also add videos for the
# dynamic island"): read in by smoke.sh: go, $T, $NET are its; a profile of its own. Its little video: a second and a half
# at 30 a second, its left half a grey that brightens frame by frame (never black), its right half red. Nothing here
# opens Windows' box, or shows on the screen.
if command -v ffmpeg >/dev/null; then
    mkdir -p "$T/iv/film" "$T/iv/moved"
    V=$(cygpath -m "$T/iv" 2>/dev/null || echo "$T/iv")
    ffmpeg -v error -y -f lavfi -i "nullsrc=s=320x180:r=30,format=rgb24,geq=r='if(lt(X,160),60+4*N,255)':g='if(lt(X,160),60+4*N,0)':b='if(lt(X,160),60+4*N,0)'" -t 1.5 -c:v libx264 -pix_fmt yuv420p "$T/iv/own.mp4" || { echo "FAILED: the island's test video wasn't made"; exit 1; }
    ffmpeg -v error -y -i "$T/iv/own.mp4" -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -b:v 2M "$T/iv/own.webm" || { echo "FAILED: the island's test webm wasn't made"; exit 1; }
    head -c 3000 "$T/iv/own.mp4" >"$T/iv/broken.mp4"
    # picked with none chosen: the box (said so, in a test); one chosen: kept, its editor open; a broken one and a missing
    # one: said so, the one kept still there; its crop its own, not the picture's
    T="$T/iv" go "settings,set:Island background=Video,look,set:Island video=Edit,look,set:Island video=Choose=$V/own.mp4,wait:island edit open,look,key:Escape,look,set:Island video=Choose=$V/broken.mp4,wait:couldn't be played,look,set:Island video=Choose=$V/none.mp4,look,look,set:Island video=Crop=0.95;0.5;4;0,look,set:Island background=Black,look" 9 \
        "said Island video: Windows' file box isn't opened in a test" 'said Island video: choose one first' '| ground video island-' 'island edit open | 318x178' "said Island video: it couldn't be played" '| crop 0.95,0.50 4.00x 0°' '| ground black'
    [ "$(ls "$T/iv/p" | grep -c '^island-')" = 2 ] || { echo "FAILED: one video and its clear frame should be kept ($(ls "$T/iv/p" | grep '^island-' | tr '\n' ' '))"; exit 1; }
    # chosen again, a webm: the copy before gone, though it was playing, and the crop as it starts; filmed frame by frame while
    # it plays, brighter each time, round again from its start, never black; standing still with the song paused
    # (Animations when paused), going on after; darker by Island brightness; its crop to the red half
    T="$T/iv" go "island:front:0,set:Animations when paused=Pause,set:Island background=Video,set:Island brightness=100%,look,look,look,set:Island video=Choose=$V/own.webm,wait:island edit open,key:Escape,look,look,look,island:shot:strip:200:$V/film,look,look,look,look,look,look,look,look,pause,look,look,look,look,look,look,island:shot:$V/still-1.png,look,look,look,look,island:shot:$V/still-2.png,play,look,look,look,look,look,set:Island brightness=40%,look,look,island:shot:$V/dark.png,set:Island video=Crop=0.95;0.5;4;0,look,look,island:shot:$V/red.png,set:Island look=Edge,look,look,look,island:drop:0.02:0.5,look,look,look,look,look,island:shot:$V/side.png,look" 25 \
        '| ground video island-' '| crop 0.50,0.50 1.00x 0°'
    [ "$(ls "$T/iv/p" | grep -c '^island-')" = 2 ] || { echo "FAILED: the island's video before should be gone ($(ls "$T/iv/p" | grep '^island-' | tr '\n' ' '))"; exit 1; }
    # (started again: kept, there in the island's first picture; its file gone: its clear frame in its place)
    T="$T/iv" go "set:Island look=Floating,set:Island brightness=100%,set:Island video=Crop=0.5;0.5;1;0,look,island:front:0,look,look,look,look" 4
    T="$T/iv" go "island:front:0,island:shot:strip:60:$V/moved,look,look,look,look,look,look" 5 '| ground video island-'
    rm -f "$T"/iv/p/island-*.webm
    T="$T/iv" go "island:front:0,look,look,look,look,look,look,island:shot:$V/gone.png,look" 5 '| ground video island-' '| no thread'
    python -I - "$T/iv" <<'PY' || { echo "FAILED: the island's video"; exit 1; }
import glob, sys
from PIL import Image
at = sys.argv[1]
def at_(f, x, y=.95):  # (a spot of the island's shape, under its words: the middle one of a few beside each other, one of them may be a letter's)
    im = Image.open(f).convert("RGBA")
    b = im.getchannel("A").point(lambda v: 255 if v > 250 else 0).getbbox()
    return sorted(im.getpixel((int(b[0] + (b[2] - b[0]) * (x + k * .02)), int(b[1] + (b[3] - b[1]) * y)))[:3] for k in range(-3, 4))[3] if b else None
strip = lambda d: sorted(glob.glob(f"{at}/{d}/strip-*.png"), key=lambda f: (len(f), f))  # (strip-99 before strip-100)
grey = lambda f: (at_(f, .3) or [-1])[0]
film = [g for g in map(grey, strip("film")) if g >= 0]
back = sum(b < a - 60 for a, b in zip(film, film[1:]))  # (round again)
step = [b - a for a, b in zip(film, film[1:]) if b > a]
print("film", len(film), "frames | grey", min(film), "to", max(film), "| round again", back, "times | biggest step", max(step))
assert min(film) >= 55 and max(film) > 200 and back >= 1 and max(step) <= 24 and len(set(film)) > 25
assert sorted(step)[len(step) // 2] <= 5  # (every frame of it: Windows gave half a webm's, 8 apart)
one, two = grey(at + "/still-1.png"), grey(at + "/still-2.png")
print("paused:", one, two)
assert one == two >= 55
dark, red, side = at_(at + "/dark.png", .7), at_(at + "/red.png", .3), at_(at + "/side.png", .5, .9)
print("at 40 %:", dark, "| its crop:", red, "| up a side:", side)
assert 92 <= dark[0] <= 112 and dark[1] < 16 and 92 <= red[0] <= 112 and red[1] < 16
assert max(side) > 20  # (up a side it has its own crop: either half)
seen = [g for g in map(grey, strip("moved")) if g >= 0]
print("started again:", seen[:3], "to", seen[-1], "| its file gone:", grey(at + "/gone.png"))
assert min(seen) >= 55 and len(set(seen)) > 5 and grey(at + "/gone.png") >= 55
PY
fi
