// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › themes: The themes your way (themes.rs).
use super::*;

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    // (Theme is picked on the mood menu's cards; Agent is Tactical's own)
    Knob { door: Door::Moods, ..row("Theme", "NetherFlow") },
    // (which glass, while Glass is on: glass.wgsl)
    Knob { label: "Glass", key: "netherflow.k.themes.glass", kind: Kind::Seg(&["Frost", "Clear", "Smoke"]), today: "Frost", note: "Frost: soft and deep. Clear: see-through. Smoke: darker.", group: Some(0), door: Door::Moods, when: Some(("Theme", crate::themes::GLASS)), ..BASE },
    row("Agent", "Each song"),
];
