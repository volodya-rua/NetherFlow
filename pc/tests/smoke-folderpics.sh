# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Your own picture on a library folder (folderpics.rs; read in by smoke.sh: go, $T, $NET are its; a profile of its own).
# Set (the tests' folderpic:<name>:<file>, as if chosen in Windows' box), drawn on the folder, kept in the profile and
# after a restart; the right-click menu (Choose a picture… never opens Windows' box in a test) and its Remove picture;
# a picture dropped on a folder; a file that isn't a picture, and a kept one gone: the folder as it was.
mkdir -p "$T/fp"
T="$T/fp" go "newlist:Road songs,addall:0,library,look,folderpic:Liked songs:tests/pic-qr-lib.png,wait:folderpic kept,folderpic:Road songs:tests/pic.webp,wait:folderpic kept,look,look" 6 \
    'folderpic kept tile:Liked songs' 'folderpic kept list:' 'folderpics 2 | shown Liked songs, Road songs'
[ "$(ls "$T/fp/p/folder-pics" | wc -l)" = 2 ] || { echo "FAILED, run $n: the two pictures weren't kept in the profile"; ls -la "$T/fp/p"; exit 1; }
# (started again: kept) the right-click menu on Liked songs (its Edit picture… the same editor as the island's, below): its name, Choose a picture… (a test: no box) and Remove picture
T="$T/fp" go "library,look,rclick:140:715,look,click:290:572,look,rclick:140:715,look,click:290:650,look,look" 6 \
    'folderpics 2 | shown Liked songs, Road songs' 'menu Liked songs' "said Choose a picture: Windows' file box isn't opened in a test" 'folderpics 1 | shown Road songs | menu -'
[ "$(ls "$T/fp/p/folder-pics" | wc -l)" = 1 ] || { echo "FAILED, run $n: Remove picture left its file"; exit 1; }
# a picture dropped on Downloads; a file that isn't a picture set on Liked songs: said so, nothing changed
T="$T/fp" go "library,look,folderdrop:305:715:tests/pic-qr-lib.png,wait:folderpic kept,folderpic:Liked songs:tests/qr-fixtures.txt,wait:folderpic unreadable,look,look" 5 \
    'folderpic kept tile:Saved offline' 'folderpic unreadable tile:Liked songs' 'folderpics 2 | shown Downloads, Road songs'
# a kept picture gone (Downloads', the newest): the folder as it was, the other still its own
rm -f "$T/fp/p/folder-pics/$(ls -t "$T/fp/p/folder-pics" | head -1)"
T="$T/fp" go "library,look,look" 3 'folderpics 2 | shown Road songs |'
# a playlist with its own picture deleted (twice, as its page asks): its picture's file goes with it; a stray file in
# folder-pics that no folder has: gone as the app starts
mkdir -p "$T/fpd"
T="$T/fpd" go "newlist:Gone soon,addall:0,library,look,folderpic:Gone soon:tests/pic.webp,wait:folderpic kept,look,dellist:0,dellist:0,look,look" 5 \
    'folderpic kept list:' 'folderpics 1 | shown Gone soon' 'folderpics tidied list:' 'folderpics 0 |'
[ -z "$(ls -A "$T/fpd/p/folder-pics")" ] || { echo "FAILED, run $n: a deleted playlist's picture kept its file"; ls -la "$T/fpd/p/folder-pics"; exit 1; }
echo stray > "$T/fpd/p/folder-pics/1700000000000.jpg"
T="$T/fpd" go "library,look" 2 'folderpics 0 |'
[ -z "$(ls -A "$T/fpd/p/folder-pics")" ] || { echo "FAILED, run $n: a stray file in folder-pics was kept"; exit 1; }
# a picture file held over the library, dragged (the tests' folderhover): the folder under it lit, following it from
# folder to folder; let go, none; a file that isn't a picture held there lights nothing
mkdir -p "$T/fph"
T="$T/fph" go "library,look,folderhover:140:715:tests/pic.webp,look,folderhover:305:715:tests/pic.webp,look,folderhover:-,look,folderhover:140:715:tests/qr-fixtures.txt,look" 5 \
    '| lit Liked songs' '| lit Downloads'
[ "$(grep 'folderpics ' "$T/fph/log" | tail -2 | grep -c '| lit -')" = 2 ] || { echo "FAILED, run $n: a file that isn't a picture lit a folder"; grep 'folderpics ' "$T/fph/log"; exit 1; }
# a folder's own background (the menu's Choose a background…, the tests' folderbg:<name>:<background>): kept, shown while
# the folder is open (and not on the library's page), the app's own again after Back; a background that isn't the app's,
# or one that needs something else (Pictures), is none; the menu's second page lists them, ticks the folder's, Back
mkdir -p "$T/fb"
T="$T/fb" go "newlist:Road songs,addall:0,library,look,folderbg:Road songs:Aurora,folderbg:Liked songs:Pictures,look,list:0,look,wait:folderbg,look,look,look,look,look,look" 8 \
    'folderbg set list:' 'folderpics 0 | shown - | menu - | lit - | bgs 1 | bg Aurora'
grep -q 'folderbg set tile:Liked songs -' "$T/fb/log" || { echo "FAILED, run $n: Pictures was kept as a folder's background"; exit 1; }
# (started again: kept; the library: none of them shown) the right-click menu: its page of backgrounds, the folder's ticked
T="$T/fb" go "library,look,rclick:140:715,look,look" 4 'menu Liked songs'
T="$T/fb" go "library,look,folderbg:Road songs:-,look" 3 'folderbg set list:' '| bgs 0 | bg -'
# a folder's background shows wherever the folder is open — it didn't before with home under the page (a fresh start, no
# song played yet: the tests' `home`), over a theme's own scene (Spider's), nor on the places' own pages (Podcasts, Explore,
# Your stats); with the backdrop at Off a still picture; kept, and drawn again after a restart
mkdir -p "$T/fb2"
T="$T/fb2" go "newlist:Road songs,addall:0,set:Theme=Spider,home,library,look,folderbg:Road songs:Aurora,folderbg:Podcasts:Nebula,folderbg:Your stats:Cosmos,folderbg:Explore:Silk,list:0,look,look,look,look,back,look,look,look,podcasts,look,look,look,look,back,look,look,look,look" 13.2 \
    'theme Spider | scene Spider' 'folderpics 0 | shown - | menu - | lit - | bgs 4 | bg Aurora' 'bgs 4 | bg Nebula'
# (the library, a place back out: the theme's own scene again — no folder's background on the library's page)
[ "$(grep -a '^   folderpics ' "$T/fb2/log" | tail -n 1 | sed -E 's/.*\| bg //')" = - ] || { echo "FAILED, run $n: the library kept a folder's background"; grep -a '^   folderpics ' "$T/fb2/log" | tail -n 2; exit 1; }
# (started again: kept) the places' pages and the list, each with its own; Background quality Off: a still picture, drawn once
T="$T/fb2" go "home,library,look,stats,look,look,look,look,back,look,look,look,explore,look,look,look,look,back,look,look,look,list:0,look,look,look,look,set:Background quality=Off,look,look,look,look" 14.0 \
    'bgs 4 | bg Cosmos' 'bgs 4 | bg Silk' 'bgs 4 | bg Aurora'
[ "$(grep -a '^   folderpics ' "$T/fb2/log" | tail -n 1 | sed -E 's/.*\| bg //')" = Aurora ] || { echo "FAILED, run $n: the list lost its background at Off"; exit 1; }
# the picture itself: the folder open with its background and without — never the same pixels (held on one moment of the scene)
for want in Aurora -; do
    cp -r "$T/fb2/p" "$T/fb2/p.$want"
    timeout 180 "$EXE" --offscreen --mute --demo --size 960x600 --profile "$T/fb2/p.$want" --log "$T/fb2/log.$want" $NET --fxt 5 --do "home,library,look,folderbg:Road songs:$want,list:0,look,look,look,look,look,look,look,look" --shot "$T/fb2/shot.$want.png" --at 6.5 --quit 7.5
    [ -s "$T/fb2/shot.$want.png" ] || { echo "FAILED: no picture of the folder (background $want)"; exit 1; }
done
grep -aq '| bg Aurora' "$T/fb2/log.Aurora" && ! cmp -s "$T/fb2/shot.Aurora.png" "$T/fb2/shot.-.png" || { echo "FAILED: the folder's picture is the same with and without its own background"; exit 1; }
echo "ok: the folder's own background, with a theme on, with home under it, on the places' pages, kept"
# a folder's picture in the island's own editor (the user's word, 16 Dec: "make it so that we have the same image editor
# for the folders like the dynamic island"): opened as it's chosen; zoomed by its +, turned by Turn right, Done: kept so,
# the folder drawn with it; the wheel zooms it and nothing under it; after a restart the same; Reset and Esc: as it came
mkdir -p "$T/fe"
T="$T/fe" go "newlist:Road songs,addall:0,library,look,folderpic:Road songs:tests/pic-moving.png,wait:folder edit open,look,click:385:617,click:572:617,look,click:921:617,look,look" 6.5 \
    'folder edit open | list:' '| 0.50,0.50 1.25x 90°' 'folderpics 1 | shown Road songs'
T="$T/fe" go "library,look,folderedit:Road songs,wait:folder edit open,hover:600:400,wheel:200,look,look,look,key:Escape,look,look" 6 'folder edit done | list:' 'folderpics 1 | shown Road songs' 'page Some(Library)'
python -I - "$T/fe/log" <<'EOF' || { echo "FAILED, run $n: the wheel didn't zoom the folder's picture from where it was kept"; grep -a 'folder edit' "$T/fe/log"; exit 1; }
import re, sys
m = re.search(r"folder edit done \| \S+ \| \S+ ([\d.]+)x (\d+)", open(sys.argv[1], encoding="utf-8").read())
sys.exit(not (m and float(m[1]) > 1.3 and m[2] == "90"))
EOF
T="$T/fe" go "library,look,folderedit:Road songs,wait:folder edit open,look,click:845:617,look,click:921:617,look,look" 5 '| 0.50,0.50 1.00x 0°' 'folderpics 1 | shown Road songs'
grep -q foldercrops "$T/fe/p/store.json" && { echo "FAILED, run $n: Reset left the folder's crop kept"; exit 1; }
:
