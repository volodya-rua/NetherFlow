// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Customize › lyrics: The song page's lyrics: size, colours, lines, spacing, looks (lyrics.rs).
use super::*;

// a new one of the song page's lyrics: in the song page's presets, on the phone too (Rust draws its lyrics there)
const fn ly(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { label, key, kind, today, note, group: Some(2), ..BASE }
}

// … of your own colours: shown while Lyrics colours is Yours
const fn yours(label: &'static str, key: &'static str, kind: Kind, today: &'static str, note: &'static str) -> Knob {
    Knob { when: Some(("Lyrics colours", "Yours")), ..ly(label, key, kind, today, note) }
}

pub(super) const TABLE: &[Knob] = &[
    // (its rows from before, with today's value: an empty profile's on a computer)
    row("Lyrics animation", "Scroll"),
    // (taken over: any size, the names kept before read as their sizes — the page's old Huge is Large; Extra small's
    // 62 % as 60, on the line's 5 % steps)
    Knob { key: "netherflow.lsize", kind: Kind::Slide(40, 200, 5, " %"), old: &[("Extra small", "60"), ("Small", "80"), ("Normal", "100"), ("Large", "125"), ("Huge", "125")], ..row("Lyrics size", "100") },
    row("Lyrics alignment", "Left"),
    // (new: what's under the sung line — Classic draws both, the looks with lines around the sung one the translation;
    // the lyrics overlay the backing vocals too, its own next line the translation: stage/under.rs)
    Knob { label: "Translation line", key: "netherflow.k.lyrics.translation", kind: Kind::Seg(&["Off", "Under the line"]), today: "Off", note: "Only word-timed lyrics carry one, and not all of them.", group: Some(2), ..BASE },
    Knob { label: "Backing vocals", key: "netherflow.k.lyrics.backing", kind: Kind::Seg(&["Hidden", "Small"]), today: "Hidden", note: "Small: under the line, lit as they're sung, here and on the lyrics overlay. Only word-timed lyrics carry them.", group: Some(2), ..BASE },
    row("Song parts", "Full"),
    row("Romanize lyrics", "Off"),
    // (new: how the words look — lyrics/stage.rs's Lk)
    ly("Lyrics colours", "netherflow.k.lyrics.colour", Kind::Seg(&["Mood", "White", "Yours"]), "Mood", "Yours: your colour for the sung words, and two more picks under it."),
    yours("Lyrics colour to come", "netherflow.k.lyrics.comecolour", Kind::Seg(&["Same", "Yours"]), "Same", "The words still to sing. Same: the sung words' colour."),
    yours("Lyrics accent colour", "netherflow.k.lyrics.accentcolour", Kind::Seg(&["Mood", "Yours"]), "Mood", "The bigger word and each look's touches of colour."),
    ly("Lines around the sung one", "netherflow.k.lyrics.around", Kind::Seg(&["Both", "Next only", "Previous only", "None"]), "Both", ""),
    ly("Bigger accent word", "netherflow.k.lyrics.accent", Kind::Seg(&["On", "Off"]), "On", "A line's longest word, bigger and in italics."),
    ly("Lyrics capitals", "netherflow.k.lyrics.caps", Kind::Seg(&["As the look has it", "Always", "Never"]), "As the look has it", ""),
    ly("Words still to sing", "netherflow.k.lyrics.come", Kind::Slide(10, 70, 2, " %"), "20", "How bright they are. 20 %: as each look has it."),
    ly("Sung word lift", "netherflow.k.lyrics.lift", Kind::Seg(&["Small", "Off", "Big"]), "Small", "How far the word being sung rises."),
    ly("Lyrics glow", "netherflow.k.lyrics.glow", Kind::Seg(&["Full", "Soft", "Off"]), "Full", "The light round the words being sung."),
    ly("Sweep edge", "netherflow.k.lyrics.edge", Kind::Seg(&["Soft", "Sharp", "Very soft"]), "Soft", "The edge of the light running across a word."),
    ly("Word entrance", "netherflow.k.lyrics.entrance", Kind::Seg(&["As now", "Gentle", "Strong"]), "As now", "How far each word rises as a line comes in. Its time stays."),
];

#[cfg(test)]
mod tests {
    use crate::knobs::{find, value};

    #[test]
    fn lyrics_size_reads_its_names_from_before() {
        // (any size from 40 to 200 % in 5 % steps; the names kept before as their sizes — Extra small's 62 % on the step
        // under it, the page's old Huge as Large; anything else today's)
        let k = find("Lyrics size").unwrap();
        for (kept, size) in [("", "100"), ("Extra small", "60"), ("Small", "80"), ("Normal", "100"), ("Large", "125"), ("Huge", "125"), ("40", "40"), ("135", "135"), ("200", "200"), ("137", "100"), ("35", "100"), ("205", "100"), ("big", "100")] {
            assert_eq!(value(k, kept), size, "{kept:?}");
        }
    }
}
