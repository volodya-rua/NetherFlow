// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The player's sound button (the headphones, left of Like): 360 sound, the Audio profile and Dream mode, a press from
//! the song in a small menu by it — they were only in the Equalizer's panel (a listener's word, 28 Dec), whose Sound page
//! its last row opens. A choice pressed is heard at once and the menu stays, to try the next; closed by a press outside
//! it, the button again, Esc, a song's options or a panel opening. A phone's: Kotlin's, from the same rows
//! (phone/panels/more/sound.rs).
use crate::eq::ROWS;
use crate::pages::{menu_row, shadow};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{icons, Act, App, Panel};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense, Stroke, StrokeKind};

/// Its rows, of the Equalizer's.
pub const HAS: [&str; 3] = ["360 sound", "Audio profile", "Dream mode"];

/// What the menu keeps between frames.
pub struct Sounds {
    pub open: bool,
    by: Rect,          // (its button, as last drawn)
    seen: Option<f64>, // (… when: not drawn this frame, the menu goes)
    y: f32,            // (a window too low for all of it: how far it's scrolled)
    r: Rect,           // (where it was drawn: for the log)
}

impl Default for Sounds {
    fn default() -> Self {
        Sounds { open: false, by: Rect::NOTHING, seen: None, y: 0., r: Rect::NOTHING }
    }
}

impl App {
    /// What's on of them, in words: "Orbit | Focus" (nothing: empty).
    pub fn sounds_on(&self) -> String {
        HAS.iter().map(|r| self.eq_choice(r)).filter(|c| *c != "Off").collect::<Vec<_>>().join(" | ")
    }

    /// Its button, where it's drawn this frame (screen.rs).
    pub fn sounds_button(&mut self, by: Rect) {
        (self.sounds.by, self.sounds.seen) = (by, Some(self.t));
    }

    /// … pressed: the menu opened, or closed.
    pub fn sounds_press(&mut self) {
        (self.sounds.open, self.sounds.y) = (!self.sounds.open, 0.);
        if self.sounds.open {
            self.menu = None; // (a song's options closed: one menu at a time)
        }
    }

    /// The menu, over the player.
    pub fn sounds_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>) {
        let there = self.sounds.seen == Some(self.t);
        self.sounds.open &= self.menu.is_none() && self.ask.is_none() && there;
        if self.magazine(c.w, c.h) {
            // (the magazine's: steps over the button, seen till they've sunk — spread/quick.rs)
            crate::themes::field(true);
            let r = if there { self.spread_quick(ui, c, self.sounds.by, acts) } else { crate::spread::quick::down(&c.ctx) };
            crate::themes::field(false);
            if r.is_positive() {
                self.sounds.r = r;
            }
            return;
        }
        if !self.sounds.open {
            return;
        }
        let (ctx, p, th, w, h, by) = (c.ctx.clone(), c.p.clone(), c.th, c.w, c.h, self.sounds.by);
        let mw = (w - 16.).min(410.);
        let cw = mw - 36.; // (its words 18 in from its sides, as a song's options')
        // each row's place from the menu's top: its name, its choices in as many lines as they take
        const HEAD: f32 = 66.95; // (its name, what's on, a line: the options')
        let (tall, mut y) = (32. + crate::themes::look::seg_taller(), HEAD + 10.);
        let mut rows = Vec::new();
        for (label, names, _) in HAS.iter().filter_map(|l| ROWS.iter().find(|r| r.0 == *l)) {
            let (at, mut x, mut chips) = (y, 0f32, Vec::new());
            y += 16.8 + 8.;
            for name in *names {
                let bw = txt(name, 10., Fam::Mono, th.ink).ls(0.1).up().css_width(&p) + 28.;
                if x > 0. && x + bw > cw + 0.5 {
                    (x, y) = (0., y + tall + 6.);
                }
                chips.push((*name, Rect::from_min_size(pos2(x, y), vec2(bw, tall))));
                x += bw + 6.;
            }
            y += tall + 14.;
            rows.push((*label, at, chips));
        }
        let content = y + 5. + 36.8 + 8.; // (a line; the last row)
        let mh = content.min(h - 16.);
        let left = (by.right() - mw).min(w - mw - 8.).max(8.);
        // (below its button if there's room, else above)
        let top = if by.bottom() + 6. + mh <= h - 8. { by.bottom() + 6. } else { (by.top() - 6. - mh).max(8.) };
        let r = Rect::from_min_size(pos2(left, top), vec2(mw, mh));
        self.sounds.r = r;
        // (pressed anywhere else: closed — the press still does what it lands on; on the button, its press closes it; Esc)
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let press = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
        if esc || press.is_some_and(|at| !r.contains(at) && !by.contains(at)) {
            self.sounds.open = false;
            return;
        }
        if !crate::themes::look::frost(c, &p, r, 16., 1.) {
            shadow(&p, r, 16., 30., 80., 0.6);
            p.rect_filled(r, 16., fade(th.bg, 0.96));
            p.rect_stroke(r, 16., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        ui.interact(r, egui::Id::unique("sounds"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        let most = content - mh;
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| r.contains(at)) {
            self.sounds.y -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.sounds.y = self.sounds.y.clamp(0., most);
        let view = r.shrink(1.);
        let pm = p.with_clip_rect(view);
        let o = pos2(r.left() + 18., r.top() - self.sounds.y);

        let on = self.sounds_on();
        txt("Sound", 21., Fam::SerifI, th.ink).paint(&pm, o + vec2(0., 28.075), Align2::LEFT_CENTER);
        let (says, col) = if on.is_empty() { ("Press one to hear it", th.ink(0.55)) } else { (on.as_str(), th.a) };
        lbl(says, col).max(cw).paint(&pm, o + vec2(0., 51.55), Align2::LEFT_CENTER);
        let line = |y: f32| pm.hline(r.left() + 8.0..=r.right() - 8., o.y + y, Stroke::new(1., th.hair()));
        line(62.45);
        for (label, at, chips) in rows {
            lbl(label, th.ink).line(&pm, o + vec2(0., at), 16.8);
            if label == HAS[0] {
                let t = lbl("On headphones", th.ink(0.5));
                t.line(&pm, o + vec2(cw - t.css_width(&pm), at), 16.8);
            }
            let cur = self.eq_choice(label);
            for (name, b) in chips {
                let b = b.translate(o.to_vec2());
                if !b.intersect(view).is_positive() {
                    continue;
                }
                let hr = ui::hit(ui, &format!("snd-{label}-{name}"), b.intersect(view), &format!("{label}: {name}"));
                let over = ctx.animate_bool_with_time(egui::Id::unique(("snd-h", label, name)), hr.hovered(), crate::cursor::secs(0.2));
                let ink = crate::themes::look::bead(&pm, &th, b, cur == name, over, true).unwrap_or_else(|| {
                    pm.rect_filled(b, crate::themes::look::ends(b), fade(th.ink, 0.06 * over));
                    pm.rect_stroke(b, crate::themes::look::ends(b), Stroke::new(1., if cur == name { th.a } else { th.hair() }), StrokeKind::Inside);
                    if cur == name { th.a } else { th.ink }
                });
                txt(name, 10., Fam::Mono, ink).ls(0.1).up().paint(&pm, b.center(), Align2::CENTER_CENTER);
                if hr.clicked() && cur != name {
                    acts.push(Act::Set(label, name.to_string()));
                }
            }
        }
        // the rest: the Equalizer's panel, at its Sound page
        line(y);
        let ir = Rect::from_min_size(pos2(r.left() + 8., o.y + y + 5.), vec2(mw - 16., 36.8));
        if ir.intersect(view).is_positive() {
            let hr = ui::hit(ui, "snd-all", ir.intersect(view), "All of the sound");
            let ink = menu_row(&pm, &th, ir, crate::screen::css(&ctx, egui::Id::unique("snd-all-h"), hr.hovered(), 0.2, crate::island::EASE)); // (.mi: .2 s, CSS's ease)
            self.icons.paint(&pm, &icons::EQ, pos2(ir.left() + 19., ir.center().y), 14., ink);
            lbl("All of the sound", th.ink).paint(&pm, pos2(ir.left() + 40., ir.center().y), Align2::LEFT_CENTER);
            lbl("›", th.ink(0.5)).paint(&pm, pos2(ir.right() - 10., ir.center().y), Align2::RIGHT_CENTER);
            if hr.clicked() {
                self.sounds.open = false;
                crate::swipe::want("Sound");
                if self.panel != Some(Panel::Eq) {
                    acts.push(Act::Panel(Panel::Eq));
                }
            }
        }
    }

    /// For the tests: the menu, once it's been opened.
    pub fn sounds_log(&self) -> Vec<String> {
        let s = &self.sounds;
        if s.r == Rect::NOTHING {
            return Vec::new();
        }
        vec![format!("   sounds open {} | on {} | box {:.0},{:.0} {:.0}x{:.0} | button {:.0},{:.0}", s.open, self.sounds_on(), s.r.left(), s.r.top(), s.r.width(), s.r.height(), s.by.center().x, s.by.center().y)]
    }
}
