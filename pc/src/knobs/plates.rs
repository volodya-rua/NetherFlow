// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › plates: Frosted background: the plates behind the controls and the icons (screen.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    // (Off on an empty profile; with none kept it comes On by itself with the ASCII backgrounds: settings.rs plates())
    row(crate::settings::PLATES, "Off"),
];
