// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › island: The island (the computer's) (island.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    Knob { pc: true, ..row("Island", "On") },
    Knob { pc: true, ..row("Island look", "Floating") },
    Knob { pc: true, ..row("Island glow", "On") },
    Knob { pc: true, ..row("Island size", "Normal") },
    Knob { pc: true, ..row("Island beat", "Bars") },
    Knob { pc: true, ..row("Island cover", "Rounded") },
    Knob { pc: true, ..row("Island background", "Black") },
    Knob { pc: true, ..row("Island scene", "As the app") },
    Knob { pc: true, ..row("Island brightness", "60%") },
    Knob { pc: true, ..row("Hold to move", "1") },
];
