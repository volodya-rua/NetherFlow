# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Gallery (gallery.rs): read in by smoke.sh — its go, $T, $NET and the stand-in, which answers as GitHub would for the
# NFG repo (standin.py's gallery()). Each tab opened; a background picture downloaded and set; a background video kept;
# an island video set; a theme's code imported as a preset and used; fonts (with a licence or not) shown in their
# own face, a licence read, one kept for the lyrics (one named as the user's own faces are, under another name); emoji
# fonts drawn on their cards, one kept and made the app's emoji; two over 100 MB; offline, what's kept still listed. A
# profile of its own.
NET0=$NET
rm -rf "$T/gal"
mkdir -p "$T/gal/fonts"
echo "the user's own emoji face" > "$T/gal/fonts/emoji.ttf" # (never touched by the Gallery)
NET="$NET0 --profile $T/gal"
if command -v ffmpeg >/dev/null; then
    ffmpeg -v error -y -f lavfi -i "testsrc2=s=320x180:r=30" -t 1.5 -c:v libx264 -pix_fmt yuv420p "$T/gallery.mp4" || { echo "FAILED: Gallery's test video wasn't made"; exit 1; }
fi
go "gallery:0,look,look,look,look" 3 'gallery tab Some(0) | items 17 | kept 0 | loading false | offline false' 'did listed 17'
go "gallery:0,look,look,look,galleryget:Dusk glow,look,look,look,look,look,look" 5 'gallery set background picture Dusk glow' '| kept 1 |'
# (taken again: the copy Pictures kept shown, no second one)
go "gallery:0,look,look,look,galleryget:Dusk glow,look,look,look" 4 'gallery set background picture Dusk glow' '   pictures 1 |'
go "gallery:0,look,look,look,galleryget:Neon rain,look,look,look,look,look,look,look,look" 6 'gallery set background video Neon rain' '| kept 2 |' 'mv from its download | app-backgrounds~videos~Neon rain.mp4'
go "gallery:2,look,look,look,galleryget:Night drive,look,look,look,look" 5 'gallery imported theme Night drive' 'did used "Night drive"'
go "gallery:2,look,look,look,galleryget:Night drive,look,look,look,look" 5 'gallery imported theme Night drive' 'did used "Night drive"' '| items 2: '
if [ -f "$T/gallery.mp4" ]; then
    go "gallery:1,look,look,look,galleryget:Wave,look,look,look,look,look,look,look,look" 7 'gallery set island video Wave' '| ground video island-'
fi
# (fonts: all five — those named "Emoji" and "ui-…" too —, a licence beside them or not; the small ones fetched for their samples as the tab opens, the big one not; its
# licence read, Esc closing it before the Gallery; a font picked for the lyrics kept in the profile's fonts folder)
go "gallery:3,look,look,look,look,look,look" 4 'did sample ' 'gallery fonts Big Gothic, Emoji, Georgia Sample, No Licence, ui-Sample | samples 4 |'
[ -f "$T/gal/gallery/fonts~Big Gothic.ttf" ] && { echo "FAILED: the big font was fetched without a tap"; exit 1; }
go "gallery:3,look,look,gallerylicence:Georgia Sample,look,key:Escape,look,look" 5.5 'licence Georgia Sample 2475' '| licence -' 'gallery tab Some(3)'
go "gallery:3,look,look,look,galleryget:Georgia Sample,look,look" 4 'gallery font kept Georgia Sample.ttf | lyrics font set'
[ -f "$T/gal/fonts/Georgia Sample.ttf" ] || { echo "FAILED: the font picked for the lyrics wasn't kept in the profile's fonts folder"; exit 1; }
# (the big one's card tapped: fetched for its sample only, the lyrics font left alone; then picked by its button)
go "gallery:3,look,look,look,gallerysample:Big Gothic,look,look,look,look,look,look,look,look" 7 'did sample Big Gothic' 'samples 5 |'
grep -q 'gallery font kept Big Gothic' "$T/log" && { echo "FAILED: a tap on a font's card picked it for the lyrics"; exit 1; }
[ -f "$T/gal/fonts/Big Gothic.ttf" ] && { echo "FAILED: a tap on a font's card kept it for the lyrics"; exit 1; }
go "gallery:3,look,look,look,galleryget:Big Gothic,look,look" 4 'gallery font kept Big Gothic.ttf | lyrics font set'
# (the font named "Emoji", and a "ui-…" one, picked for the lyrics: kept under another name; the user's own emoji.ttf as it was)
go "gallery:3,look,look,look,galleryget:Emoji,look,look,galleryget:ui-Sample,look,look" 4.5 'gallery font kept Lyrics Emoji.ttf | lyrics font set true' 'gallery font kept Lyrics ui-Sample.ttf | lyrics font set true'
[ "$(cat "$T/gal/fonts/emoji.ttf")" = "the user's own emoji face" ] && [ ! -f "$T/gal/fonts/ui-Sample.ttf" ] || { echo "FAILED: a Gallery font took the place of the user's own face"; exit 1; }
# (emoji fonts: the small ones fetched for their samples as the tab opens — one drawing five emoji, one none, one not a font, each said so —, the
# big one not; it's tapped: its emoji drawn; its licence read. One used: kept in the profile's fonts/emoji folder and made the app's emoji;
# used again, the same file, never a second)
go "gallery:4,look,look,look,look,look,look" 4 'gallery tab Some(4)' 'gallery emoji Broken x, Fat emoji -, No Pictures 0, Segoe Colour -, Symbol Emoji 5'
[ -f "$T/gal/gallery/emoji~Segoe Colour.ttf" ] || [ -f "$T/gal/gallery/emoji~Fat emoji.ttf" ] && { echo "FAILED: the big emoji font was fetched without a tap"; exit 1; }
go "gallery:4,look,look,look,gallerysample:Segoe Colour,look,look,look,look,look,look,look,look,gallerylicence:Segoe Colour,look,look" 7.5 'did sample Segoe Colour' 'Segoe Colour 5,' 'licence Segoe Colour 33'
go "gallery:4,look,look,look,galleryget:Symbol Emoji,look,look,galleryget:Symbol Emoji,look,look" 4.5 'gallery emoji kept Symbol Emoji.ttf | emoji set true'
cmp -s "$T/gal/fonts/emoji/Symbol Emoji.ttf" "$T/gal/gallery/emoji~Symbol Emoji.ttf" && [ "$(ls "$T/gal/fonts/emoji" | wc -l)" = 1 ] || { echo "FAILED: the emoji font wasn't kept once in fonts/emoji"; ls -la "$T/gal/fonts/emoji"; exit 1; }
grep -q '"netherflow.emoji": *"own:Symbol Emoji.ttf"' "$T/gal/store.json" || { echo "FAILED: the emoji font picked wasn't kept as the app's emoji"; exit 1; }
[ "$(cat "$T/gal/fonts/emoji.ttf")" = "the user's own emoji face" ] || { echo "FAILED: the user's own emoji.ttf was touched"; exit 1; }
# (one with no emoji used: the user's pick, their word of 20 Dec — kept and made the app's emoji, Windows' own for what it
# lacks; one that isn't a font: refused as it comes — its card has no button, only "This font can't be read" — and said so,
# nothing kept, the app's emoji left alone)
go "gallery:4,look,look,look,galleryget:No Pictures,look,look" 4 'gallery emoji kept No Pictures.ttf | emoji set true'
go "gallery:4,look,look,look,galleryget:Broken,look,look" 4 "did failed emoji/Broken.ttf: it wasn't what it should be" "said Gallery: that couldn't be downloaded (it wasn't what it should be)"
[ "$(ls "$T/gal/fonts/emoji" | wc -l)" = 2 ] && grep -q '"netherflow.emoji": *"own:No Pictures.ttf"' "$T/gal/store.json" || { echo "FAILED: the font with no emoji wasn't kept and used, or the broken one was"; ls "$T/gal/fonts/emoji"; exit 1; }
# (two over 100 MB: git takes none that big, so the repo's folder has a ".big" in its place, saying where it is among its
# releases. One stopped on the way leaves nothing behind, nor does one the app was closed on, cleared as the Gallery opens;
# then the whole of it, by GitHub's way round over its store's host. An emoji font that big: used, one file on the disk
# under both its names)
echo half > "$T/gal/gallery/app-backgrounds~videos~Old film.mp4.part"
touch "$T/gallery-slow"
go "gallery:0,look,look,look,galleryget:Long film,look,look,galleryget:Long film,look,look" 5 'did stopped app-backgrounds/videos/Long film.mp4'
rm "$T/gallery-slow"
ls "$T/gal/gallery" | grep -E 'part$|Long film' && { echo "FAILED: a download stopped on the way left something behind"; exit 1; }
go "gallery:0,look,look,look,galleryget:Long film,look,look,look,look,look,look,look,look" 6 'gallery set background video Long film' 'mv from its download | app-backgrounds~videos~Long film.mp4'
[ "$(stat -c %s "$T/gal/gallery/app-backgrounds~videos~Long film.mp4")" = $((101 << 20)) ] || { echo "FAILED: the video over 100 MB didn't come whole"; exit 1; }
go "gallery:4,look,look,look,galleryget:Fat emoji,look,look,look,look" 5 'gallery emoji kept Fat emoji.ttf | emoji set true'
[ "$(stat -c %h "$T/gal/fonts/emoji/Fat emoji.ttf")" = 2 ] || { echo "FAILED: the emoji font over 100 MB is on the disk twice"; exit 1; }
# (offline: the list last seen, only what's kept; deleted, gone from here — the big emoji font too, the app's emoji still)
# (Long film is Your video now: kept till another is picked)
NET="--profile $T/gal" go "gallery:0,look,look,look,gallerydel:Long film,look,gallerydel:Dusk glow,look,gallery:4,look,gallerydel:Fat emoji,look" 5.5 '| offline true |' 'items 14 | kept 14' 'did in use Long film' 'items 14 | kept 13 |' 'did deleted Dusk glow' 'kept 12 |' 'did deleted Fat emoji'
[ -f "$T/gal/fonts/emoji/Fat emoji.ttf" ] || { echo "FAILED: the app's emoji font went with the Gallery's copy"; exit 1; }
NET=$NET0
