// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › home: Home: the welcome, its lists (pages.rs, carousel.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    row("Home", "Albums and songs"),
    row("Daily lines", "On"),
    row(crate::settings::SEARCH_HOME, "On"),
    row(crate::tiles::ROW, "Folders"),
    row("Folders on the home screen", "Off"),
];
