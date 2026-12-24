// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › stage: The stage: the record, the visualiser, the paused screen, the beat round them (cover.rs, vis.rs, paused.rs, edges.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    row("Show", "Lyrics"),
    row("Visualiser", "Ether"),
    row(crate::paused::ROW, "Pause"),
    row(crate::paused::SCREEN, "Off"),
    row("Beat style", "Wave"),
    row("Beat on the screen edges", "Off"),
    row("Edge look", "Wave"),
    row("Edge size", "Medium"),
    row("Rim motion", "Music"),
    row("Rim glow", "Medium"),
    row("Rim colours", "Mood"),
    row("Rim mix", "50/50"),
];
