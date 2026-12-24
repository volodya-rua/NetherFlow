# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Windows' media box (the engine's smtc.rs): its timeline moved — the engine's "key" seekto, with the time — moves the
# song there, as the player's own timeline does (main.rs's media_key; a TV playing: smoke-cast.sh). Read in by smoke.sh
# (its go, $NET and the stand-in). The real media box is never used: --do mediakey: is the key as the engine says it.
# a found song playing (the stand-in's 100 s tune), the box's timeline moved to 42 s: the song there at once, and on
go "search,type:crystal,look,look,look,result:0,look,look,look,look,mediakey:seekto=42,look,look" 6.5 \
    'do mediakey:seekto=42 -> Crystal Clear | playing true | t 42.0 /' 'do look -> Crystal Clear | playing true | t 42.'
