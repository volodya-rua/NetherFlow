// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › look: Corners and lines everywhere (ui.rs, themes/look.rs).
use super::*;
use crate::themes::look::{SHAPE, SHAPES};

pub(super) const TABLE: &[Knob] = &[
    // (every button's corners: look.rs's ends; the phone's own: Skin.kt)
    Knob { key: "netherflow.buttons", kind: Kind::Seg(SHAPES), kt: true, ..row(SHAPE, SHAPES[0]) },
];
