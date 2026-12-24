# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The artist's and the album's pages, and Search's extras (read in by smoke.sh: go, $T, $NET and the stand-in are its own)
# a search's artist opened, then one of their albums; Back twice is Search again
go "search,type:crystal,look,look,look,look,artist:0,look,look,album:0,look,look,back,look,back,look" 7.5 \
    'artist Crystal Fen | songs 6 | albums 1 | all false | Indie Pop | 6 songs | 1 album | back to Some(Search)' \
    'album Crystal Fen | songs 6 | saved false | 6 songs | back to Some(Artist("505"))'
grep "^   page" "$T/log" | tail -1 | grep -qF "page Some(Search)" || { echo "FAILED, run $n: Back from an artist's page didn't come to Search"; grep -E "^(do|   page|   artist|   album)" "$T/log"; exit 1; }
# the album saved (said, kept in the library), a song of it played: the player's "from" is the album, and it's first
# Esc goes back as Back does (the user's word, 16 Dec: "when i am in a artist page and open a playlist of theirs and click
# esc it goes to the music screen rather than the artist page"): an artist's album, Esc, the artist; Esc, the search
go "search,type:crystal,look,look,look,look,artist:0,look,look,album:0,look,look,key:Escape,look,key:Escape,look" 7.5 'page Some(Album('
[ "$(sed -n '/^do key:Escape/,$p' "$T/log" | grep '^   page' | cut -d'(' -f2 | cut -d')' -f1 | uniq | tr '\n' ' ')" = "Artist Search " ] || { echo "FAILED, run $n: Esc on an artist's album didn't go back to the artist"; sed -n '/^do key:Escape/,$p' "$T/log" | grep '^   page'; exit 1; }
# under home's "Albums" — which opens it again; out of the library again
go "search,type:crystal,look,look,look,look,artist:0,look,look,album:0,look,look,savealbum,look,row:0,look,home,jump:0,look,look,savealbum,look" 10 \
    'album Crystal Fen | songs 6 | saved true' 'said Crystal Fen: saved to your Library' 'playing from Crystal Fen' \
    'albums saved ["album Crystal Fen"] | played from ["album Crystal Fen"' 'said Crystal Fen: out of your Library'
grep "^   page" "$T/log" | tail -1 | grep -qF 'page Some(Album("9006"))' || { echo "FAILED, run $n: home's Albums didn't open the album"; grep -E "^(do|   page|   album)" "$T/log"; exit 1; }
# what's suggested under the box as a word is typed; Down past the suggestions to the results' first (the 6 suggestions
# are Tab's only, as the current app's), the second, Up twice to the box (with Settings › Keyboard focus Off, the
# default: Up and Down's keys aren't Tab's — they stay)
go "search,type:crystal,look,look,look,key:ArrowDown,look,key:ArrowDown,look,key:ArrowUp,key:ArrowUp,look" 7.5 \
    'suggest ["crystal clear", "crystal clear (remix)", "crystal garden", "crystal tide", "crystal morning", "crystal avenue"] | keys box of'
[ "$(sed -n '/^do key:ArrowDown/,$p' "$T/log" | grep -o '| keys [^ ]* of' | cut -d' ' -f3 | tr '\n' ' ')" = "6 7 box " ] || { echo "FAILED, run $n: Search's Down and Up didn't go box > first result > second > box"; grep -E '^do|keys .* of' "$T/log"; exit 1; }
# a playlist's Add songs: Search for it, a found song's + puts it in, a second press takes it out; Back is the playlist
go "addsongs:0,look,type:crystal,look,look,look,look,plus:0,look,plus:0,look,back,look" 6.5 'said Added to' 'said Removed from' 'page Some(Playlist('
# no internet: the playing song's artist opens with what's known, and says why there's no more
NET= go "goartist,look,look" 2.5 "| You're offline: artists need the internet |"
