// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › controls: The play button, transport, actions, time, the song block, the volume (screen.rs, volume.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    row("Hide controls", "Full screen"),
    row("Volume slider", "Ruler"),
];
