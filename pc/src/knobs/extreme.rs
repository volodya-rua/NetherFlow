// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › extreme: Extreme lyrics (extreme.rs): behind the mood menu's door, never Settings'.
use super::*;
use crate::extreme as ex;

// a new one of theirs: in the song page's presets (as their rows are), behind the mood menu's door, shown while they're
// on (extreme.rs extreme_rows puts them after their rows, Mixed's own only with Mixed)
const fn x(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { label, key, kind, today, note, group: Some(2), door: Door::Moods, when: Some(("Extreme lyrics", "Music video")), ..BASE }
}

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    Knob { door: Door::Moods, ..row("Extreme lyrics", "Off") },
    Knob { door: Door::Moods, ..row("Extreme look", "Mixed") },
    Knob { door: Door::Moods, ..row("Emoji", "On") },
    Knob { door: Door::Moods, ..row("Music video", "On") },
    Knob { door: Door::Moods, ..row("Video quality", "HD") },
    // (new: the words)
    x(ex::K_SIZE, "netherflow.k.extreme.size", Kind::Seg(&["As now", "Smaller", "Bigger", "Biggest"]), "As now", "Every word still stays whole on the screen."),
    x(ex::K_MOST, "netherflow.k.extreme.most", Kind::Seg(&["Up to 3", "1 or 2", "Up to 5"]), "Up to 3", "How many words come up together."),
    x(ex::K_MARGIN, "netherflow.k.extreme.margin", Kind::Slide(0, 15, 1, " %"), "5", "Room left round the words."),
    x(ex::K_FONT, "netherflow.k.extreme.font", Kind::Seg(&["The look's own", "Your lyrics font"]), "The look's own", "Your lyrics font: Lyrics font's, in every look."),
    // (Mixed's)
    x(ex::K_MOOD, "netherflow.k.extreme.mood", Kind::Seg(&["By the song", "Calm only", "Loud only"]), "By the song", "By the song: loud looks in a chorus, calm ones in a verse."),
    x(ex::K_LOOKS, "netherflow.k.extreme.looks", Kind::Ticks(&ex::LOOK_NAMES), ex::LOOKS_ALL, "The looks Mixed picks from. None ticked: all of them."),
    x(ex::K_THEMES, "netherflow.k.extreme.themes", Kind::Seg(&["The theme's own looks", "All looks"]), "The theme's own looks", "What Mixed picks from while a theme is on."),
    x(ex::K_CHANGES, "netherflow.k.extreme.changes", Kind::Seg(&["Every few words", "Every line", "Every song part"]), "Every few words", "How often Mixed picks a new look."),
    // (their colours, and what's behind them)
    x(ex::K_COLOURS, "netherflow.k.extreme.colours", Kind::Seg(&["The look's own", "Mood", "White", "Yours"]), "The look's own", "The words. On paper and white grounds they go dark."),
    Knob { when: Some((ex::K_COLOURS, "Yours")), ..x(ex::K_COLOUR2, "netherflow.k.extreme.colour2", Kind::Seg(&["Same", "Yours"]), "Same", "Echoes and highlights. Same: your first colour.") },
    x(ex::K_GROUNDS, "netherflow.k.extreme.grounds", Kind::Seg(&["The look's own", "The app's background"]), "The look's own", "Behind the words: each look's paper or colour, or the app's own background."),
    x(ex::K_DARK, "netherflow.k.extreme.dark", Kind::Slide(0, 80, 5, " %"), "30", "How much the app's background darkens behind the words."),
    // (their effects)
    x(ex::K_GLOW, "netherflow.k.extreme.glow", Kind::Seg(&["As now", "Soft", "Off"]), "As now", "The words' own glow."),
    x(ex::K_KICK, "netherflow.k.extreme.kick", Kind::Seg(&["As now", "Off", "Gentle", "Strong"]), "As now", "The jump on the beat and the zoom at each cut."),
    x(ex::K_FLASHES, "netherflow.k.extreme.flashes", Kind::Seg(&["On", "Off"]), "On", "Off: no flashes, and Mixed leaves Strobe out."),
];
