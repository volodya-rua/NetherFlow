// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Double-click to pause (the user's word, 20 Dec: "when the user double taps on the screen the music stops and again
// when the double click the music starts"): Off by default. On, a double-click (a double-tap arrives the same way) on
// the window's open space — the background, the scene, the cover, the lyrics — pauses or plays, and a small mark blooms
// where it was. Never on anything that takes a press or a drag (buttons, sliders, rows, the header, the window's
// edges): egui's own hit test says what the pointer is over, from the widgets the last frame laid out.
use crate::App;
use eframe::egui;

pub const ROW: &str = "Double-click to pause";
const KEY: &str = "netherflow.dblpause";

/// Whether a double-click counts where the pointer is now: the switch on, nothing open over the page, and nothing under
/// the pointer that takes a press or a drag.
pub(crate) fn counts(ctx: &egui::Context, on: bool, open: bool) -> bool {
    on && !open && ctx.viewport(|v| v.hits.click.is_none() && v.hits.drag.is_none())
}

impl App {
    pub fn dbl_on(&self) -> bool {
        self.store.get(KEY) == "On"
    }

    pub fn dbl_row(&self, label: &str) -> Option<String> {
        (label == ROW).then(|| if self.dbl_on() { "On" } else { "Off" }.to_string())
    }

    pub fn dbl_set(&mut self, label: &str, v: &str) -> bool {
        (label == ROW).then(|| self.store.set(KEY, if v == "On" { "On" } else { "" })).is_some()
    }

    /// A frame of it (main.rs, before the page is drawn): a double-click on open space plays or pauses; the mark painted.
    pub fn dbl_frame(&mut self, ctx: &egui::Context) {
        let id = egui::Id::unique("dbl-mark");
        let at = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary).then(|| i.pointer.interact_pos()).flatten());
        let open = self.menu.is_some() || self.sounds.open || self.ask.is_some() || self.panel.is_some();
        let ok = counts(ctx, self.dbl_on(), open);
        // (each press's answer kept, the last two as bits: both presses of the pair must have been on open space, so a
        // first click that shuts a dialog, a menu or Settings never lets the second fall through onto the page)
        let pid = id.with("press");
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.data_mut(|d| {
                let h = d.get_temp::<u8>(pid).unwrap_or(0);
                d.insert_temp(pid, (h << 1 | ok as u8) & 3)
            });
        }
        let both = ctx.data(|d| d.get_temp::<u8>(pid)) == Some(3);
        // (nothing loaded: Toggle would open Search, so nothing happens)
        if let Some(p) = at.filter(|_| ok && both && self.pl.current.is_some()) {
            self.act(ctx, crate::Act::Toggle);
            self.note(format!("dbl toggle at {:.0},{:.0} -> playing {}", p.x, p.y, self.playing));
        }
        // (no play or pause sign over the screen: the music's own change is the answer — the user's word, 21 Dec: "remove that
        // play and pause button thing when i double click")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    // where a double-click counts: open space yes; a control (the header, pressed and dragged; a button; a row) no; something open
    // over the page no; the switch off no — by egui's own hit test, as the app's frames run
    #[test]
    fn a_double_click_counts_only_on_open_space_with_the_switch_on() {
        let ctx = egui::Context::default();
        let frame = |at: Pos2| {
            let input = egui::RawInput { events: vec![egui::Event::PointerMoved(at)], screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800., 600.))), ..Default::default() };
            let _ = ctx.run_ui(input, |ui| {
                ui.interact(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800., 58.)), egui::Id::unique("header"), egui::Sense::CLICK | egui::Sense::DRAG);
                ui.interact(egui::Rect::from_min_size(egui::pos2(380., 500.), egui::vec2(40., 40.)), egui::Id::unique("play"), egui::Sense::click());
                ui.interact(egui::Rect::from_min_size(egui::pos2(100., 400.), egui::vec2(600., 48.)), egui::Id::unique("row"), egui::Sense::click());
            });
        };
        frame(egui::pos2(400., 300.));
        frame(egui::pos2(400., 300.));
        assert!(counts(&ctx, true, false), "open space");
        assert!(!counts(&ctx, false, false), "switch off");
        assert!(!counts(&ctx, true, true), "a menu open");
        frame(egui::pos2(400., 20.));
        assert!(!counts(&ctx, true, false), "the header");
        frame(egui::pos2(400., 520.));
        assert!(!counts(&ctx, true, false), "a button");
        frame(egui::pos2(300., 420.));
        assert!(!counts(&ctx, true, false), "a song row");
    }
}
