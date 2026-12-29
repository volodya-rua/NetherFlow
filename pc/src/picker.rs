// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's own colour picker — the user's word, 15 Dec: "make the color picker look better man" —, in place of Windows'
// colour box (Island colour, Your rim colours, Your colours): a card over everything in the app's look — the colour's
// strength and brightness in a square, its hue along a bar under it, the mood's colours and a few to start from, its
// value in hex —, each change seen as it's made (the island, the rim, the mood take it at once), Done keeping it; Cancel,
// Esc or a press outside it putting back the one before.
use crate::island::edit::{corners, pill};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, Fam};
use crate::App;
use eframe::egui::{self, ecolor::HsvaGamma, pos2, vec2, Align2, Color32, Pos2, Rect, Stroke};
use std::sync::Mutex;

struct Picker {
    name: &'static str,
    hsv: HsvaGamma,
    was: u32,
    hex: String,
    send: Box<dyn Fn(u32) -> crate::Msg + Send>,
    back: Option<crate::Msg>, // (a cancel's in place of the colour before: on_cancel)
}

static OPEN: Mutex<Option<Picker>> = Mutex::new(None);

// a few to start from, beside the mood's own: white, red, orange, yellow, green, teal, blue, violet, pink
const STARTS: [u32; 9] = [0xffffff, 0xe5484d, 0xf76b15, 0xffc53d, 0x30a46c, 0x12a594, 0x3e63dd, 0x8e4ec6, 0xd6409f];

fn hex_of(c: Color32) -> u32 {
    (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32
}
fn colour(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

/// Whether the picker is open (a panel under it leaves the keys to it: story.rs).
pub fn is_open() -> bool {
    OPEN.lock().is_ok_and(|o| o.is_some())
}

/// What the open picker's cancel — Cancel, Esc, a press outside it, the phone's — sends in place of the colour before: a
/// colour row's choice as it was too, Yours having been picked as it opened (knobs.rs).
pub fn on_cancel(m: crate::Msg) {
    if let Some(pk) = OPEN.lock().unwrap().as_mut() {
        pk.back = Some(m);
    }
}

impl App {
    /// The phone's sheet for it: the colour's name and where it is now (no frame draws the picker there).
    pub(crate) fn picker_phone(&self) -> Option<(&'static str, u32)> {
        OPEN.lock().ok()?.as_ref().map(|pk| (pk.name, hex_of(Color32::from(pk.hsv))))
    }

    /// The phone's sheet: a colour set (sent as the picker sends each change), or closed — Done keeps it, else the first.
    pub(crate) fn picker_phone_set(&self, x: Option<u32>, keep: bool) {
        let mut open = OPEN.lock().unwrap();
        let Some(pk) = open.as_mut() else { return };
        if let Some(x) = x {
            pk.hsv = HsvaGamma::from(colour(x));
            let _ = self.tx.send((pk.send)(x));
        } else {
            if !keep {
                let _ = self.tx.send(pk.back.take().unwrap_or_else(|| (pk.send)(pk.was)));
            }
            *open = None;
        }
    }

    /// A colour picked in the app's own picker, opened at `now` (0xRRGGBB): each change sent as `send` makes it.
    pub(crate) fn pick_colour(&mut self, name: &'static str, now: u32, send: impl Fn(u32) -> crate::Msg + Send + 'static) {
        *OPEN.lock().unwrap() = Some(Picker { name, hsv: HsvaGamma::from(colour(now)), was: now, hex: format!("#{now:06X}"), send: Box::new(send), back: None });
        self.note(format!("picker open | {name} | #{now:06x}"));
    }

    /// Each frame (screen.rs, over everything): the picker, while it's open.
    pub fn picker(&mut self, ui: &mut egui::Ui, c: &Cx) {
        let mut open = OPEN.lock().unwrap();
        let Some(pk) = open.as_mut() else { return };
        let (ctx, th, w, h, p) = (c.ctx.clone(), c.th, c.w, c.h, c.p.clone());
        let ui = &mut self.kbd_modal(ui, "picker");
        let all = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        let back = ui.interact(all, egui::Id::unique("picker-back"), egui::Sense::click_and_drag()); // (nothing under it takes a press)
        p.rect_filled(all, 0., Color32::from_black_alpha(140));

        // the card: its name and the value in hex; the square, the hue's bar, the colours to start from; the one before
        // and the one now side by side, Cancel and Done
        let cw = (w - 32.).min(440.);
        let ground = fade(th.bg, 0.97);
        let card = Rect::from_center_size(pos2(w / 2., h / 2.), vec2(cw, 54. + 210. + 14. + 16. + 18. + 26. + 18. + 34. + 16.));
        if !crate::themes::look::frost(c, &p, card, 16., 1.) {
            crate::pages::shadow(&p, card, 16., 30., 80., 0.6);
            p.rect_filled(card, 16., ground);
            p.rect_stroke(card, 16., Stroke::new(1., th.hair()), egui::StrokeKind::Inside);
        }
        ui.interact(card, egui::Id::unique("picker-card"), egui::Sense::click()); // (a press on the card isn't one outside it)
        lbl(pk.name, th.a).paint(&p, pos2(card.left() + 20., card.top() + 29.), Align2::LEFT_CENTER);
        let mut changed = false;
        let field = Rect::from_min_size(pos2(card.right() - 16. - 110., card.top() + 13.), vec2(110., 32.));
        if !crate::themes::look::piece(&p, field, crate::themes::look::ends(field), Color32::TRANSPARENT, 0., 1.) {
            p.rect_stroke(field, crate::themes::look::ends(field), Stroke::new(1., th.hair()), egui::StrokeKind::Inside);
        }
        let typed = ui.put(field.shrink2(vec2(14., 7.)), egui::TextEdit::singleline(&mut pk.hex).frame(egui::Frame::NONE).font(egui::FontId::new(12., egui::FontFamily::Monospace)).text_color(th.ink).align(egui::Align2::CENTER_CENTER).char_limit(7));
        if typed.changed() {
            if let Some(x) = crate::moods::hex_of(pk.hex.trim()) {
                pk.hsv = HsvaGamma::from(colour(x));
                changed = true;
            }
        }

        // the square: the hue's strength across, its brightness up — drawn as a grid, each point its own colour
        let sq = Rect::from_min_size(pos2(card.left() + 16., card.top() + 54.), vec2(cw - 32., 210.));
        let (nx, ny) = (24u32, 12u32);
        let mut mesh = egui::Mesh::default();
        for j in 0..=ny {
            for i in 0..=nx {
                let (s, v) = (i as f32 / nx as f32, 1. - j as f32 / ny as f32);
                mesh.colored_vertex(pos2(sq.left() + s * sq.width(), sq.top() + (1. - v) * sq.height()), HsvaGamma { h: pk.hsv.h, s, v, a: 1. }.into());
            }
        }
        for j in 0..ny {
            for i in 0..nx {
                let a = j * (nx + 1) + i;
                mesh.add_triangle(a, a + 1, a + nx + 2);
                mesh.add_triangle(a, a + nx + 2, a + nx + 1);
            }
        }
        p.add(egui::Shape::mesh(mesh));
        corners(&p, sq, 10., ground);
        let r = ui.interact(sq, egui::Id::unique("picker square"), egui::Sense::click_and_drag());
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.dragged() || r.clicked()) {
            pk.hsv.s = ((at.x - sq.left()) / sq.width()).clamp(0., 1.);
            pk.hsv.v = 1. - ((at.y - sq.top()) / sq.height()).clamp(0., 1.);
            changed = true;
        }

        // the hue's bar
        let bar = Rect::from_min_size(pos2(sq.left(), sq.bottom() + 14.), vec2(sq.width(), 16.));
        let mut mesh = egui::Mesh::default();
        for i in 0..=36u32 {
            let c: Color32 = HsvaGamma { h: i as f32 / 36., s: 1., v: 1., a: 1. }.into();
            let x = bar.left() + i as f32 / 36. * bar.width();
            mesh.colored_vertex(pos2(x, bar.top()), c);
            mesh.colored_vertex(pos2(x, bar.bottom()), c);
            if i > 0 {
                let b = 2 * i;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b + 1, b);
            }
        }
        p.add(egui::Shape::mesh(mesh));
        corners(&p, bar, 8., ground);
        let r = ui.interact(bar.expand2(vec2(0., 6.)), egui::Id::unique("picker hue"), egui::Sense::click_and_drag());
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.dragged() || r.clicked()) {
            pk.hsv.h = ((at.x - bar.left()) / bar.width()).clamp(0., 0.9999);
            changed = true;
        }

        // the colours to start from: the mood's two, then a few — the one picked ringed
        let now = hex_of(pk.hsv.into());
        let moods = [1, 2].map(|k| self.pal[k].map(|c| (c.clamp(0., 1.) * 255.).round() as u32)).map(|a| a[0] << 16 | a[1] << 8 | a[2]);
        let y = bar.bottom() + 16. + 13.;
        for (i, x) in moods.into_iter().chain(STARTS).enumerate() {
            let at = pos2(sq.left() + 12. + i as f32 * ((sq.width() - 24.) / 10.), y);
            let r = ui::hit(ui, &format!("picker start {i}"), Rect::from_center_size(at, vec2(26., 26.)), &format!("#{x:06x}"));
            p.circle_filled(at, 12., colour(x));
            p.circle_stroke(at, 12., Stroke::new(1., th.hair()));
            if x == now {
                p.circle_stroke(at, 16., Stroke::new(1.5, th.a));
            }
            if r.clicked() {
                pk.hsv = HsvaGamma::from(colour(x));
                changed = true;
            }
        }

        // where it is: a ring on the square, a mark on the bar
        let dot = pos2(sq.left() + pk.hsv.s * sq.width(), sq.top() + (1. - pk.hsv.v) * sq.height());
        p.circle_stroke(dot, 8., Stroke::new(1., Color32::from_black_alpha(140)));
        p.circle_stroke(dot, 7., Stroke::new(2., Color32::WHITE));
        let mx = bar.left() + pk.hsv.h * bar.width();
        let mark = Rect::from_center_size(pos2(mx, bar.center().y), vec2(6., bar.height() + 6.));
        p.rect_stroke(mark, 3., Stroke::new(2., Color32::WHITE), egui::StrokeKind::Outside);

        // its foot: the one before and the one now, side by side; Cancel, Done
        let by = card.bottom() - 16. - 34.;
        let was_now = Rect::from_min_size(pos2(card.left() + 16., by), vec2(96., 34.));
        let n = crate::themes::look::ends(was_now).min(17.) as u8;
        p.rect_filled(Rect::from_min_max(was_now.min, pos2(was_now.center().x, was_now.max.y)), egui::CornerRadius { nw: n, sw: n, ne: 0, se: 0 }, colour(pk.was));
        p.rect_filled(Rect::from_min_max(pos2(was_now.center().x, was_now.min.y), was_now.max), egui::CornerRadius { nw: 0, sw: 0, ne: n, se: n }, colour(now));
        p.rect_stroke(was_now, crate::themes::look::ends(was_now), Stroke::new(1., th.hair()), egui::StrokeKind::Inside);
        crate::ui::txt("Before | Now", 10.5, Fam::Mono, th.ink(0.5)).paint(&p, pos2(was_now.right() + 12., was_now.center().y), Align2::LEFT_CENTER);
        let mut right = card.right() - 16.;
        let mut shut = None;
        for words in ["Done", "Cancel"] {
            let bw = crate::ui::txt(words, 11., Fam::Mono, th.ink).width(&p) + 32.;
            right -= bw;
            if pill(ui, &p, &th, Rect::from_min_size(pos2(right, by), vec2(bw, 34.)), words, words, false) {
                shut = Some(words == "Done");
            }
            right -= 8.;
        }

        let now = hex_of(pk.hsv.into());
        if changed {
            if !typed.has_focus() {
                pk.hex = format!("#{now:06X}");
            }
            let _ = self.tx.send((pk.send)(now));
            ctx.request_repaint();
        }
        let (esc, enter) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Escape), i.key_pressed(egui::Key::Enter)));
        let shut = shut.or((esc || back.clicked()).then_some(false)).or((enter && !typed.has_focus()).then_some(true));
        if let Some(keep) = shut {
            let undo = pk.back.take(); // (put back: the colour before, or a colour row's choice as it was — on_cancel)
            if let Some(m) = undo.filter(|_| !keep).or_else(|| (!keep && now != pk.was).then(|| (pk.send)(pk.was))) {
                let _ = self.tx.send(m);
                ctx.request_repaint();
            }
            let said = format!("picker done | {} | {}", pk.name, if keep { format!("#{now:06x}") } else { "put back".into() });
            *open = None;
            drop(open);
            self.note(said);
        }
    }
}
