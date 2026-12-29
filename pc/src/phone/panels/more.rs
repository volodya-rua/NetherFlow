// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The phone's other panels, as blocks: the Equalizer, Listen together, Play on a TV, Sync, and what the parts ask over
//! everything (Save for offline's question, a story, presets, the Gallery, an update…).
use super::super::*;

mod sound; // (the Equalizer)
mod boxes; // (presets, the Gallery, the voice's question, Make a story, your colours)
mod devices; // (Play on a TV, Sync, Sing's bar)
mod over; // (the parts' questions: Save for offline, a song's editor, Road trip, Drive mode, Repeat a part)
mod together; // (Listen together, requests, the share sheet, Mix with a friend)

impl App {
    pub(super) fn more_sheet(&mut self, p: Panel) -> Value {
        match p {
            Panel::Eq => self.eq_sheet(),
            Panel::Together => self.together_sheet(),
            Panel::Cast => self.cast_sheet(),
            Panel::Sync => self.sync_sheet(),
            _ => json!({ "key": p.word(), "t": p.word(), "blocks": [] }),
        }
    }
    pub(super) fn more_over(&mut self) -> Option<Value> {
        self.together_over().or_else(|| self.voice_box()).or_else(|| self.parts_over()).or_else(|| self.boxes_over()).or_else(|| self.sing_sheet())
    }
    pub(super) fn more_word(&mut self, ctx: &egui::Context, word: &str) -> bool {
        // (a press with a value: its word, "=", the value — so the name ends at the first ":" or "=")
        let (name, arg) = word.split_once([':', '=']).unwrap_or((word, ""));
        self.sound_word(ctx, name, arg) || self.together_word(ctx, name, arg) || self.parts_word(ctx, name, arg) || self.devices_word(ctx, name, arg) || self.boxes_word(ctx, name, arg)
    }
    pub(super) fn more_shut(&mut self, ctx: &egui::Context) -> bool {
        self.together_shut(ctx) || self.parts_shut(ctx) || self.boxes_shut(ctx) || self.devices_shut()
    }
}
