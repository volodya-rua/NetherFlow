// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › moods: The mood menu and the moods (moods.rs): behind the mood menu's door.
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    Knob { door: Door::Moods, ..row("Mood", crate::moods::MOOD) },
];
