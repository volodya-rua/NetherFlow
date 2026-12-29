// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › background: Backgrounds (gfx.rs): behind the mood menu's door.
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    Knob { door: Door::Moods, ..row("Background", crate::settings::BACKGROUND) },
    Knob { door: Door::Moods, ..row(crate::settings::COVER_LYRICS, "On") },
    Knob { door: Door::Moods, ..row("Background quality", "On") },
    Knob { door: Door::Moods, ..row("Background beat", "Off") },
];
