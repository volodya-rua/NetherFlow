# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- backgrounds: Moiré taken out, Background quality On | Off (settings.rs; read in by smoke.sh: go and $T are its) ----------
# Moiré isn't a background any more: picked by its name, nothing changes
go "moods,set:Background=Fractal,look,set:Background=Moiré,look" 3.5 'bg Fractal'
grep -q 'bg Moir' "$T/log" && { echo "FAILED: Moiré is still a background"; exit 1; }
# Background quality: Off, one still picture; On again, the app's own pick afresh from the sharpest (Low on 4 cores or fewer)
go "moods,set:Background quality=Off,look,set:Background quality=On,look,set:Background=Smoke,look" 4 'bg Fractal | q Off' 'bg Smoke | q '
q=$(grep -o 'bg Smoke | q [A-Za-z+]*' "$T/log" | tail -n 1)
case "$q" in *'q Extreme+'|*'q Low') ;; *) echo "FAILED: On should be the app's own pick from its sharpest: $q"; exit 1 ;; esac
# Redline on a profile of its own, the app's own pick Extreme+ already: its Extreme+ kept as one's own pick all the same
# (the app's own steps down when frames come slowly, and would take the theme with it: themes.rs' theme_pick)
mkdir -p "$T/rl"
T="$T/rl" go "settings,set:Theme=Redline,look" 3.5 'theme Redline'
grep -q '"netherflow.bg":"Extreme+"' "$T/rl/p/store.json" || { echo "FAILED: Redline's Extreme+ isn't kept as one's own pick"; exit 1; }
rm -rf "$T/rl"
# Lava and Liquid, remade (scenes.wgsl, scenes-water.wgsl): each built and shown, the app still standing
go "moods,set:Background=Lava,look,set:Background=Liquid,look,look" 5 'bg Lava' 'bg Liquid'
# Rings, Silk, Fractal and Carving, made richer, and Kaleido, Gyroid, Folds, Flare (the user's word, 20 Dec) and Glyph (21 Dec) as before 19 Dec: each built and shown
go "moods,set:Background=Rings,look,set:Background=Silk,look,set:Background=Kaleido,look,set:Background=Gyroid,look,set:Background=Fractal,look,set:Background=Carving,look,set:Background=Folds,look,set:Background=Flare,look,set:Background=Glyph,look,look" 10 'bg Rings' 'bg Silk' 'bg Kaleido' 'bg Gyroid' 'bg Fractal' 'bg Carving' 'bg Folds' 'bg Flare' 'bg Glyph'
# LED Stars (the user's picture, 22 Dec): built and shown
go "moods,set:Background=LED Stars,look,look" 3.5 'bg LED Stars'
# Cover: the song's cover in the middle over its own glow, its row Lyrics over the cover under Background (On, then Off),
# the next song crossfaded in, the app still standing; Smoke again after
go "moods,set:Background=Cover,playall,stage,look,set:Lyrics over the cover=Off,look,next,look,look,set:Lyrics over the cover=On,set:Background=Smoke,look" 6 'moods 5 rows' 'bg Cover' 'cover lyrics true' 'cover lyrics false'
echo "ok: Moiré gone; Background quality Off, then On (${q#bg Smoke | })"
# Soul (Soul II until 22 Dec): a profile that kept it by its old name, its mood too, opens it; the panel behind the controls
# (Frosted background, Settings' since 22 Dec) comes by itself with an ASCII background until picked, then stays as picked
# whatever the background (the user's word, 22 Dec: it turned itself off with another)
mkdir -p "$T/s2/p" && echo '{"netherflow.theme":"Soul II","netherflow.mood":"Soul II"}' > "$T/s2/p/store.json"
T="$T/s2" go "moods,look,set:Background=ASCII Koi,look,set:Frosted background=Off,look,set:Background=Smoke,look,set:Background=ASCII Hands,look,set:Frosted background=On,look,set:Background=Smoke,look" 6 'bg Soul |' 'mood Soul now Soul' \
    'plates true bg ASCII Koi |' 'plates false bg ASCII Koi |' 'plates false bg Smoke |' 'plates false bg ASCII Hands |' 'plates true bg ASCII Hands |' 'plates true bg Smoke |'
rm -rf "$T/s2"
# GoFlow: a profile that kept it and a typed word (its key from when it was called Soul) opens it with that word; Reset gives NFF
mkdir -p "$T/gf/p" && echo '{"netherflow.theme":"GoFlow","netherflow.word.soul":"glow"}' > "$T/gf/p/store.json"
T="$T/gf" go "moods,look,set:Your word=Reset,look" 4 'bg GoFlow' 'word glow' 'word NFF'
rm -rf "$T/gf"
# a card that can't make a background's program (the tests' gpu:scenes: every one but Smoke's): Settings opened, every
# program made ahead fails and is written in crash.log, Lava picked — Smoke drawn in its place, never a crash (gfx.rs)
NET0=$NET
rm -rf "$T/pb0"
NET="$NET0 --profile $T/pb0"
go "gpu:scenes,settings,set:Background=Lava,look,look" 4 'do gpu:scenes -> forced' 'scene Lava'
grep -q 'graphics error, the background Lava not made' "$T/pb0/crash.log" && ! grep -q 'background Smoke not made' "$T/pb0/crash.log" || { echo "FAILED: the backgrounds' errors"; head -3 "$T/pb0/crash.log"; exit 1; }
NET=$NET0
echo "ok: backgrounds the card can't make: Smoke in their place"
# a background the last run fell over on (its name still in trial.txt: crash.rs): Smoke in its place, said; picked again, tried
# again; closed as it should, no name left behind
mkdir -p "$T/fe/p" && echo '{"netherflow.theme":"Lava"}' > "$T/fe/p/store.json" && printf Lava > "$T/fe/p/trial.txt"
T="$T/fe" go "look,moods,look,look,look,set:Background=Lava,look" 6 'said Lava closed the app last time: Smoke for now' 'bg Lava'
grep -q 'the background Lava brought the app down last time' "$T/fe/p/crash.log" && [ ! -e "$T/fe/p/trial.txt" ] || { echo "FAILED: the background the app fell over on"; ls "$T/fe/p"; exit 1; }
rm -rf "$T/fe"
# the mood menu's search line (pfind.rs): "ember" leaves the one mood (found 1), pressed it's the mood; "fract" the
# backgrounds named so (Fractal); Esc clears the words first, the next shuts the menu
go "moods,key:ctrl+f,type:ember,look,look,click:480:160,look,key:Escape,look,key:ctrl+f,type:fract,look,look,set:Background=Fractal,look,key:Escape,look" 7.5 \
    'find moods "ember" | found 1' 'mood Ember now Ember' 'find moods "fract" | found 1' 'bg Fractal' 'find moods "" | found'
# (what was made for a pick is let go once the menu's been shut a second — 30 for a person — with nothing moving on the screen too)
NETHERFLOW_PICK_REST=1 go "set:Background=Gradient,moods,rest:3,look,key:Escape,rest:4,look" 11 'theme - | scene Gradient' 'panel None'
grep "   theme - | scene Gradient" "$T/log" | tail -n 1 | grep -q 'programs 1$' || { echo "FAILED, run $n: the backgrounds made for a pick weren't let go with nothing moving"; grep "   theme " "$T/log" | tail -n 3; exit 1; }
go "moods,set:Background=Smoke,set:Mood=Auto,look" 2 'bg Smoke' 'mood Auto now' # (the mood back to Auto: the themes' runs after start from it)
# a piece of the word "Background" is no reason to show every background: only the rows named so (Background, its quality,
# its beat ... — the search finds rows by name since 0c962eb), never each background in the list
go "moods,key:ctrl+f,type:background,look,look" 3.5 'find moods "background" | found 5'
# Plasma taken out (the user's word, 20 Dec): a saved Plasma, and its old lyrics key, open Smoke; picked by its name, nothing changes
mkdir -p "$T/pl/p" && echo '{"netherflow.theme":"Plasma","netherflow.plasmalyrics":"On"}' > "$T/pl/p/store.json"
T="$T/pl" go "moods,look,set:Background=Plasma,look" 3.5 'bg Smoke'
grep -q 'bg Plasma' "$T/pl/log" && { echo "FAILED: Plasma is still a background"; exit 1; }
rm -rf "$T/pl"
# Storm, Vortex, Hyperbolic and Fireflies taken out (the user's word, 22 Dec): a saved Storm opens Smoke; picked by their names,
# nothing changes
mkdir -p "$T/sv/p" && echo '{"netherflow.theme":"Storm"}' > "$T/sv/p/store.json"
T="$T/sv" go "moods,look,set:Background=Vortex,look,set:Background=Hyperbolic,look,set:Background=Fireflies,look" 4 'bg Smoke'
grep -Eq 'bg (Storm|Vortex|Hyperbolic|Fireflies)' "$T/sv/log" && { echo "FAILED: Storm, Vortex, Hyperbolic or Fireflies is still a background"; exit 1; }
rm -rf "$T/sv"
# Rise and Horizon taken out (the user's word, 23 Dec): a saved Rise, or Horizon, opens Smoke; picked by their names,
# nothing changes; the Rise mood stays
for b in Rise Horizon; do
    mkdir -p "$T/rh/p" && echo "{\"netherflow.theme\":\"$b\"}" > "$T/rh/p/store.json"
    T="$T/rh" go "moods,look,set:Background=Rise,look,set:Background=Horizon,look,set:Mood=Rise,look" 4 'bg Smoke' 'mood Rise now Rise'
    grep -Eq 'bg (Rise|Horizon)' "$T/rh/log" && { echo "FAILED: $b is still a background"; exit 1; }
    rm -rf "$T/rh"
done
