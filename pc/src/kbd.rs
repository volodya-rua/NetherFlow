// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The keys, as the page's are kept: what opens from a control that has the keys takes them in (a panel's first control,
// as a popover's after its button; a box's, as a modal dialog's) and gives them back to that control when it closes (a
// page, a panel, a menu, a box); Page Up and Down scroll what's open; what has the keys, for the tests' log. The ring
// round what has them and a box's own layer are ui.rs's (ring, modal).
use crate::{ui, App, Panel, View};
use eframe::egui::{self, Color32, Rect};

// what's open on top: a page, a panel, a song's menu, the name box, a box over everything (egui's modal layer), Drive mode
type Sig = (Option<View>, Option<Panel>, bool, bool, Option<egui::Id>, bool);

#[derive(Default)]
pub struct Kb {
    was: Sig,                   // (what was open on top, the frame before)
    back: Vec<(Sig, egui::Id)>, // (what had the keys as each thing over it opened: given back to it when that's closed)
    into: bool,                 // (just opened from a control with the keys, or a box: the next control drawn of it takes them)
    focus: String,              // (what has them: its name, for the log)
    at: Option<Rect>,
    tabbing: bool, // (going round by Tab: the rings shown — the page's .kb, from a Tab till the pointer's next press)
}

impl App {
    /// Settings › Keyboard focus (Off by default): Off, Tab never moves the keys onto a button and no ring is drawn —
    /// a button pressed doesn't keep them either, so Space, Enter and the letters are always the app's own.
    pub fn kbd_on(&self) -> bool {
        self.store.get("netherflow.kbdfocus") == "On"
    }

    /// The frame's start: the ring's colour (the mood's, while going round by Tab: none after a press of the pointer, as
    /// the page's); and if what's open on top has changed since the frame before — closed, back to what was open under it:
    /// the keys back on the control that had them; opened from one with the keys (a panel), or a box: the keys go in with it.
    pub fn kbd_frame(&mut self, ctx: &egui::Context, accent: Color32) {
        let (tab, press) = ctx.input(|i| (i.key_pressed(egui::Key::Tab), i.pointer.any_pressed()));
        let on = self.kbd_on();
        self.kb.tabbing = on && (tab || (self.kb.tabbing && !press));
        if !on && !ctx.text_edit_focused() {
            // (Off: only a text box keeps the keys — and what Search's Up and Down went to, while they're on it, till
            // the pointer's next press: artist.rs)
            let f = ctx.memory(|m| m.focused());
            if press || f != self.artist.keyed {
                self.artist.keyed = None;
                if let Some(f) = f {
                    ctx.memory_mut(|m| m.surrender_focus(f));
                }
            }
        }
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(ui::RING), if self.kb.tabbing { accent } else { Color32::TRANSPARENT }));
        let boxed = ctx.memory(|m| m.top_modal_layer()).map(|l| l.id);
        let now: Sig = (self.page.clone(), self.panel, self.menu.is_some() || self.sounds.open, self.ask.is_some(), boxed, self.driving());
        if now == self.kb.was {
            return;
        }
        let had = ctx.memory(|m| m.focused());
        if let Some(i) = self.kb.back.iter().rposition(|(s, _)| *s == now) {
            let id = self.kb.back[i].1;
            self.kb.back.truncate(i);
            ctx.memory_mut(|m| m.request_focus(id));
        } else {
            if let Some(id) = had {
                self.kb.back.push((self.kb.was.clone(), id));
                if self.kb.back.len() > 16 {
                    self.kb.back.remove(0);
                }
            }
            // (a box that took the keys itself as it opened — the name box's field, its name selected, as the page's
            // autofocus — keeps them)
            let inside = had.and_then(|id| ctx.read_response(id)).is_some_and(|r| Some(r.layer_id.id) == boxed);
            self.kb.into = (boxed.is_some() && boxed != self.kb.was.4 && !inside) || (now.5 && !self.kb.was.5) || (had.is_some() && now.1.is_some() && now.1 != self.kb.was.1);
        }
        self.kb.was = now;
    }

    /// Where what just opened is drawn (a panel, a box): if the keys go in with it, they go to the first of its controls
    /// drawn after this.
    pub fn kbd_into(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.kb.into) && self.kbd_on() {
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
                m.move_focus(egui::FocusDirection::Next);
            });
        }
    }

    /// A box over everything (ui::modal) that takes the keys in as it opens: its Ui.
    pub fn kbd_modal(&mut self, ui: &mut egui::Ui, id: &str) -> egui::Ui {
        let m = ui::modal(ui, id);
        self.kbd_into(ui.ctx());
        m
    }

    /// The frame's end, before the app's own keys: Page Up and Down scroll the open panel, or the page, a screenful (as
    /// the page's own lists go by them; a slider with the keys has taken them first); what has the keys, for the log.
    pub fn kbd_end(&mut self, ctx: &egui::Context, h: f32) {
        self.kb.into = false;
        if !ctx.text_edit_focused() {
            let d = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::PageDown) as i32 - i.consume_key(egui::Modifiers::NONE, egui::Key::PageUp) as i32) as f32 * (h * 0.8);
            if d != 0. && self.panel.is_some() {
                self.scroll += d; // (each panel keeps it within what it has; for the magazine's moods it's a step: spread/moods.rs)
            } else if d != 0. && self.page.is_some() {
                self.page_scroll = (self.page_scroll + d).max(0.);
            }
        }
        let f = ctx.memory(|m| m.focused());
        let named = ctx.data(|d| d.get_temp::<(egui::Id, String, Rect)>(egui::Id::unique(ui::RING)));
        (self.kb.focus, self.kb.at) = match (f, named) {
            (None, _) => ("-".into(), None),
            (Some(f), Some((id, name, at))) if f == id => (name, Some(at)),
            _ if ctx.text_edit_focused() => ("a text box".into(), None),
            _ => ("?".into(), None),
        };
    }

    /// For the tests: what has the keys, and where (its box: the ring is 3 px out of it), what the keys move.
    pub fn kbd_log(&self) -> Vec<String> {
        let at = self.kb.at;
        let at = if let Some(at) = at.filter(|a| a.is_positive()) { format!("{:.0},{:.0} {:.0}x{:.0}", at.left(), at.top(), at.width(), at.height()) } else { "-".into() };
        let up: Vec<&str> = self.pl.up_next.iter().map(|t| t.title.as_str()).collect();
        vec![format!("   keys focus {} | at {at} | scroll {:.0} | panel scroll {:.0} | vol {:.2} | mood {} | up {}", self.kb.focus, self.page_scroll, self.scroll, self.vol, self.mood_pref(), up.join(" / "))]
    }
}
