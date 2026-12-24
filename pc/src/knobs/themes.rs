// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › themes: The themes your way (themes.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    // (Theme is picked on the mood menu's cards; Agent is Tactical's own)
    Knob { door: Door::Moods, ..row("Theme", "NetherFlow") },
    row("Agent", "Each song"),
];
