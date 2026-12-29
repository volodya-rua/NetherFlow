// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › panels: Every panel's look: Classic or Experimental (spread.rs), see-through, tint, corners, side (themes/look.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (the panels themselves: spread.rs; the phone's own: Spread.kt)
    Knob { key: "netherflow.panels", kind: Kind::Seg(crate::spread::LOOKS), kt: true, ..row(crate::spread::ROW, crate::spread::LOOKS[0]) },
    // (its rows from before, with today's value: an empty profile's on a computer)
    row(crate::settings::FROSTED, "Off"),
];
