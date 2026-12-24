// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › overlay: Overlay lyrics (the computer's): the sung line over your other apps (overlay.rs).
use super::*;

// a new one of the overlay's: in the song page's presets, the computer's alone, shown while the overlay is on
const fn ovl(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { label, key, kind, today, note, group: Some(2), pc: true, when: Some(("Lyrics overlay", "On")), ..BASE }
}

// … of its backing: shown while Overlay backing is Soft
const fn backing(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { when: Some(("Overlay backing", "Soft")), ..ovl(label, key, kind, today, note) }
}

// … of where it is: this computer's own, in no preset (as Move it isn't: presets.rs)
const fn spot(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { group: None, ..ovl(label, key, kind, today, note) }
}

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    Knob { pc: true, ..row("Lyrics overlay", "Off") },
    Knob { pc: true, ..row("Overlay place", "Bottom") },
    // (new: its exact place, beside Move it — picking it puts it there, dragging it fills it in —, snapped while dragged,
    // its screen)
    spot("Overlay across", "netherflow.k.overlay.across", Kind::Step(0, 100, " %"), "50", "Its exact place, left to right. Dragging it fills this in."),
    spot("Overlay down", "netherflow.k.overlay.down", Kind::Step(0, 100, " %"), "84", "Its exact place, top to bottom."),
    spot("Overlay snap", "netherflow.k.overlay.snap", Kind::Seg(&["Off", "On"]), "Off", "While you drag it: to the screen's middle lines and edges."),
    spot("Overlay screen", "netherflow.k.overlay.screen", Kind::Seg(&crate::overlay::SCREENS), "Main", "No such screen: the main one."),
    Knob { pc: true, ..row("Overlay see-through", "30%") },
    // (taken over: any size, the names kept before read as their sizes)
    Knob { key: "netherflow.ovlsize", kind: Kind::Slide(16, 120, 2, " px"), old: &[("Small", "30"), ("Normal", "38"), ("Large", "48")], pc: true, ..row("Overlay size", "38") },
    // (taken over: five more of the app's looks; Same as the app follows yours into the first five only, as before)
    Knob { key: "netherflow.ovlanim", kind: Kind::Seg(&crate::overlay::ANIM_ROW), pc: true, ..row("Overlay animation", "Classic") },
    Knob { pc: true, ..row("Overlay font", "Same as the lyrics") },
    // (taken over: what's under the line, two more choices; On and Off mean what they did)
    // (these two shown while the overlay is on, as Settings has them: their own choices under them follow — knob_shown)
    Knob { key: "netherflow.ovlnext", kind: Kind::Seg(&crate::overlay::SECOND), old: &[("On", "Next line")], note: "Under the sung line, smaller. Romanised line: the same line in Latin letters. Translation: only word-timed lyrics carry one.", pc: true, when: Some(("Lyrics overlay", "On")), ..row("Overlay next line", "Next line") },
    Knob { pc: true, when: Some(("Lyrics overlay", "On")), ..row("Overlay backing", "Off") },
    // (taken over: the sung words' colour, two more choices; Mood and White mean what they did)
    Knob { key: "netherflow.ovlcolour", kind: Kind::Seg(&["Mood", "White", "Full mood", "Yours"]), note: "The sung words. Mood: lightly tinted | Full mood: the mood's own colour.", pc: true, ..row("Overlay colour", "Mood") },
    // (new)
    ovl("Overlay width", "netherflow.k.overlay.width", Kind::Slide(30, 100, 5, " %"), "100", "How wide it is. 100 %: the screen, up to 1700 px."),
    ovl("Overlay alignment", "netherflow.k.overlay.align", Kind::Seg(&crate::overlay::ALIGNS), "Centre", "Where its lines sit, left to right."),
    ovl("Overlay line gap", "netherflow.k.overlay.gap", Kind::Slide(0, 40, 2, " px"), "8", "Room between the line and the next one."),
    ovl("Overlay next line size", "netherflow.k.overlay.nextsize", Kind::Slide(40, 100, 5, " %"), "55", "The next line's size, as a share of the sung one's."),
    // (new: a line too long for its width, the next line sung in turn, other scripts' faces, the sung line in two colours)
    ovl("Overlay long lines", "netherflow.k.overlay.long", Kind::Seg(&["Shrink then cut", "Wrap onto two rows"]), "Shrink then cut", "A line too long for its width."),
    Knob { when: Some(("Overlay next line", "Next line")), ..ovl("Overlay lines in turn", "netherflow.k.overlay.turn", Kind::Seg(&["Off", "On"]), "Off", "The coming line waits on the other row, as big, and is sung there.") },
    ovl("Overlay other scripts", "netherflow.k.overlay.scripts", Kind::Seg(&["Segoe UI Variable", "The app's own"]), "Segoe UI Variable", "Hindi, Tamil, Arabic, Urdu and the like. The app's own: as the lyrics draw them."),
    ovl("Overlay two colours", "netherflow.k.overlay.two", Kind::Seg(&["Off", "Gradient"]), "Off", "The sung line from one colour to another, left to right."),
    Knob { when: Some(("Overlay two colours", "Gradient")), ..ovl("Overlay left colour", "netherflow.k.overlay.left", Kind::Seg(&["Same", "Yours"]), "Same", "Same: the sung words' colour.") },
    Knob { when: Some(("Overlay two colours", "Gradient")), ..ovl("Overlay right colour", "netherflow.k.overlay.right", Kind::Seg(&["Mood", "Yours"]), "Mood", "Mood: the mood's own colour.") },
    ovl("Overlay words to come", "netherflow.k.overlay.dim", Kind::Slide(10, 90, 2, " %"), "50", "How bright the words still to sing are."),
    ovl("Overlay words to come colour", "netherflow.k.overlay.dimcolour", Kind::Seg(&["Same", "Yours"]), "Same", "Same: the sung words' colour."),
    ovl("Overlay next line brightness", "netherflow.k.overlay.nextink", Kind::Slide(10, 90, 2, " %"), "42", "How bright the next line is."),
    ovl("Overlay next line colour", "netherflow.k.overlay.nextcolour", Kind::Seg(&["Same", "Yours"]), "Same", "Same: the sung words' colour."),
    ovl("Overlay text edge", "netherflow.k.overlay.edge", Kind::Seg(&crate::overlay::EDGES), "Soft", "Round the words, to read them on any screen."),
    ovl("Overlay edge colour", "netherflow.k.overlay.edgecolour", Kind::Seg(&["Black", "Yours"]), "Black", ""),
    ovl("Overlay edge width", "netherflow.k.overlay.edgewidth", Kind::Slide(1, 6, 1, " px"), "1", ""),
    backing("Overlay backing colour", "netherflow.k.overlay.backcolour", Kind::Seg(&["Black", "Mood", "Yours"]), "Black", "A light colour makes the words harder to read."),
    backing("Overlay backing see-through", "netherflow.k.overlay.backsee", Kind::Slide(0, 90, 5, " %"), "60", "In its middle. Its edge stays soft."),
    backing("Overlay backing corners", "netherflow.k.overlay.backcorners", Kind::Slide(0, 40, 2, " px"), "16", ""),
    backing("Overlay backing padding", "netherflow.k.overlay.backpad", Kind::Slide(6, 40, 2, " px"), "22", "Room left and right of the words."),
    // (new: Windows' own blur in the backing's box, its one strength Windows' — overlay/frost.rs)
    backing("Overlay frost", "netherflow.k.overlay.frost", Kind::Seg(&["Off", "Frost"]), "Off", "Windows' own blur. Shows in recordings. Needs Windows' transparency effects on; goes away in battery saver."),
    // (when it shows)
    ovl("Overlay with NetherFlow in front", "netherflow.k.overlay.front", Kind::Seg(&["Hide", "Keep showing"]), "Hide", ""),
    ovl("Overlay when paused", "netherflow.k.overlay.paused", Kind::Seg(&["Hide", "Keep the line"]), "Hide", ""),
    ovl("Overlay between lines", "netherflow.k.overlay.between", Kind::Seg(&["Hide", "Hide after", "Never hide"]), "Hide", "When nothing's sung. Hide: at once in a break, else 4 s after its line."),
    Knob { when: Some(("Overlay between lines", "Hide after")), ..ovl("Overlay hides after", "netherflow.k.overlay.hideafter", Kind::Step(1, 15, " s"), "4", "Once its line has ended, break or not.") },
    // (its words' type, how they light up, the backing's shape, how far its lines move, Pop's tile, over full-screen
    // apps, under the pointer)
    ovl("Overlay letter spacing", "netherflow.k.overlay.spacing", Kind::Slide(-5, 20, 1, " %"), "0", "Room between the letters, as a share of their size."),
    ovl("Overlay weight", "netherflow.k.overlay.weight", Kind::Seg(&crate::overlay::WEIGHTS), "Today's", "Today's: Semibold in the system's font, Regular in the lyrics' own."),
    ovl("Overlay capitals", "netherflow.k.overlay.caps", Kind::Seg(&["As written", "All capitals"]), "As written", ""),
    ovl("Overlay highlight", "netherflow.k.overlay.highlight", Kind::Seg(&crate::overlay::LIGHTS), "Sweep", "How the words light up as they're sung, where the lyrics have each word's time."),
    ovl("Overlay sweep edge", "netherflow.k.overlay.sweep", Kind::Seg(&["Sharp", "Soft"]), "Sharp", "Where the words sung meet those still to come."),
    backing("Overlay backing shape", "netherflow.k.overlay.backshape", Kind::Seg(&crate::overlay::SHAPES), "One box", ""),
    ovl("Overlay animation strength", "netherflow.k.overlay.strength", Kind::Seg(&crate::overlay::STRENGTHS), "As now", "How far its lines move as they come and go. Their times stay."),
    ovl("Overlay Pop tile", "netherflow.k.overlay.poptile", Kind::Seg(&["Mood", "Yours"]), "Mood", "Pop: the tile behind the word being sung."),
    ovl("Overlay over full screen", "netherflow.k.overlay.fullscreen", Kind::Seg(&["Show", "Hide"]), "Show", "Over games and videos in full screen."),
    ovl("Overlay pointer fade", "netherflow.k.overlay.pointer", Kind::Seg(&["Off", "On"]), "Off", "On: it fades while the pointer is over it."),
];
