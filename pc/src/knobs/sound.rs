// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › sound: The Sound panel: the equalizer's look, bands, presets (eq.rs): behind its own door.
use super::*;

// a new one of the Sound panel's look: on Customize's own Sound page (the panel keeps its own rows as they were), in the
// Sound presets
const fn look(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { label, key, kind, today, note, group: Some(4), ..BASE }
}

// … the computer's alone (a phone's curve is plain already, its sheet one long list)
const fn pc_look(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { pc: true, ..look(label, key, kind, today, note) }
}

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    Knob { door: Door::Sound, ..row("By style", "On") },
    Knob { door: Door::Sound, ..row("Quality", "Best") },
    Knob { door: Door::Sound, ..row("Loudness", "Original") },
    Knob { door: Door::Sound, ..row("360 sound", "Off") },
    Knob { door: Door::Sound, ..row("Singer close", "Off") },
    Knob { door: Door::Sound, ..row("Feel the bass", "Off") },
    Knob { door: Door::Sound, ..row("Crossfeed", "Off") },
    Knob { door: Door::Sound, ..row("Clarity", "Off") },
    Knob { door: Door::Sound, ..row("Loudness at low volume", "Off") },
    Knob { door: Door::Sound, ..row("Night mode", "Off") },
    Knob { door: Door::Sound, ..row("Dream mode", "Off") },
    Knob { door: Door::Sound, ..row("Audio profile", "Off") },
    // (new: the equalizer's curve, the app's presets shown, the panel's pages — eq.rs; the phone's Sound sheet draws the
    // shade, the colour and the points: phone/panels/more/sound.rs)
    // (the Experimental page has its own curve, bent words under it, all of it on one page: spread/sound.rs)
    Knob { when: CLASSIC, ..pc_look("Curve look", "netherflow.k.sound.curve", Kind::Seg(&["Soft glow", "Plain line"]), "Soft glow", "The equalizer's curve.") },
    pc_look("Curve shape", "netherflow.k.sound.shape", Kind::Seg(&["Smooth", "Straight"]), "Smooth", "Straight: a line from point to point."),
    Knob { kt: true, when: CLASSIC, ..look("Shade under the curve", "netherflow.k.sound.shade", Kind::Seg(&["35 %", "Off", "60 %"]), "35 %", "") },
    Knob { kt: true, ..look("Curve colour", "netherflow.k.sound.colour", Kind::Seg(&["Mood highlight", "Secondary", "Ink", "Yours"]), "Mood highlight", "The curve, its shade and its points.") },
    Knob { kt: true, ..look("Curve points", "netherflow.k.sound.points", Kind::Seg(&["Normal", "Small", "Big"]), "Normal", "") },
    pc_look("Values over points", "netherflow.k.sound.values", Kind::Seg(&["Shown", "When pointed", "Hidden"]), "Shown", "Each band's dB over its point."),
    Knob { when: CLASSIC, ..pc_look("Graph height", "netherflow.k.sound.height", Kind::Seg(&["Normal", "Tall"]), "Normal", "") },
    look("Built-in presets", "netherflow.k.sound.builtins", Kind::Ticks(&crate::eq::NAMES), crate::eq::ALL_SHOWN, "The app's presets in the Sound panel. Untick the ones you never use."),
    Knob { when: CLASSIC, ..pc_look("Sound page order", "netherflow.k.sound.order", Kind::Order(&crate::eq::PAGES), "Presets and bands | Headphones | Sound", "The Sound panel's pages. Press one to move it a place earlier.") },
    Knob { when: CLASSIC, ..pc_look("Sound opens on", "netherflow.k.sound.opens", Kind::Seg(&["The one you left", "The first"]), "The one you left", "The first: the first in your page order.") },
    Knob { when: CLASSIC, ..pc_look("Sound under a theme", "netherflow.k.sound.theme", Kind::Seg(&["The app's panel", "The theme's"]), "The app's panel", "With a theme on: the Sound panel in the app's look, or the theme's own.") },
];
