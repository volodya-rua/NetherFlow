// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › design: Design mode: the song page's parts moved, sized, hidden (place.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    row(crate::place::ROW, "Classic"),
    // (new: how a part dragged in Design is caught, and how long the parts glide to another layout — the computer's: the
    // phone lays its own out, Lay.kt; both ride the song page's codes and its "Before …", as the layout does)
    Knob { label: crate::place::SNAP, key: "netherflow.k.design.snap", kind: Kind::Seg(&crate::place::SNAPS), today: "On", note: "While you drag a part in Design. Hold Alt to drag it freely.", group: Some(2), pc: true, ..BASE },
    Knob { label: crate::place::GLIDE_ROW, key: "netherflow.k.design.glide", kind: Kind::Seg(&crate::place::GLIDES), today: "0.5 s", note: "How long the parts take to glide to another layout.", group: Some(2), pc: true, ..BASE },
];
