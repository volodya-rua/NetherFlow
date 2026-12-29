// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The small volume slider: a window under 960 points wide (a bigger Interface size) has no slider in the bar, and the
// volume button opens this in its place — the page's volume menu (showMenu with its .vol-row): the speaker, a slider made
// for a finger (0 to 2 on its scale: half up to 100 %, half the booster on to 300 %) and how loud in words; a note; Mute
// or Unmute. By its button, kept on the screen. Its slider pressed takes the arrow keys (the
// page's focus): the arrows a step, Page Up and Down a tenth, Home and End the ends — the song isn't skipped then; the
// mouse wheel over the button still moves it (screen.rs). Closed by a press outside it, the button again, Esc, Mute,
// a song's options or a panel opening (one menu at a time, as the page's popovers), or the bar not drawn small.
use crate::pages::shadow;
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{icons, Act, App};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind};

const NOTE: &str = "Past 100% it gets louder still. Go easy on your ears.";

/// What the menu keeps between frames.
pub struct Volm {
    open: Option<f64>, // (when it opened: it fades in, .2 s)
    by: Rect,          // (its button, as last drawn)
    seen: Option<f64>, // (… when: drawn small this frame, or the menu goes)
    keys: bool,        // (its slider pressed last: the arrow keys are its)
    panel: bool,       // (a panel open as it opened)
    r: Rect,           // (where it was drawn: for the log)
    shown: f32,        // (the ruler: the number under the needle now, sliding to the volume's)
    grab: Option<(f32, f32, bool)>, // (the ruler held: where the pointer was, the number under the needle then, and moved)
}

impl Default for Volm {
    fn default() -> Self {
        Volm { open: None, by: Rect::NOTHING, seen: None, keys: false, panel: false, r: Rect::NOTHING, shown: f32::NAN, grab: None }
    }
}

/// The volume's number (0 … 300, as it's shown) for its strength (what the sound is given and what's kept: 0 … 3), and
/// back: every step the same change in loudness — 0.6 dB a step to 100 (0 silent), past it the booster's 9.5 dB in 200
/// even steps to 300 (three times as strong, as before).
pub fn num(v: f32) -> f32 {
    let v = v as f64;
    (if v <= 0. { 0. } else if v <= 1. { (100. + v.log10() / 0.03).max(0.) } else { 100. + 200. * v.ln() / 3f64.ln() }) as f32
}
pub fn strength(n: f32) -> f32 {
    let n = n.clamp(0., 300.) as f64;
    (if n <= 0. { 0. } else if n <= 100. { 10f64.powf((n - 100.) * 0.03) } else { 3f64.powf((n - 100.) / 200.) }) as f32
}
/// The whole number shown for a strength (0 only for silence).
pub fn shown(v: f32) -> f32 {
    if v <= 0. { 0. } else { num(v).round().max(1.) }
}
/// A number's place on a slider (0 … 2: to 100 its first half, the booster's to 300 the second), and back.
pub fn place(n: f32) -> f32 {
    if n <= 100. { n / 100. } else { 1. + (n - 100.) / 200. }
}
pub fn place_num(s: f32) -> f32 {
    if s <= 1. { s * 100. } else { 100. + (s - 1.) * 200. }
}
/// How loud, in words (the page's volPct).
pub fn pct(v: f32) -> String {
    let n = shown(v);
    format!("{n}%{}", if n > 100. { " boost" } else { "" })
}

// (the small menu's ruler held: the pointer as it is)
fn ruler_held_at(app: &mut App, ctx: &egui::Context, sr: &egui::Response, rr: Rect, dt: f32, acts: &mut Vec<Act>) -> f32 {
    let x = sr.interact_pointer_pos().map(|at| at.x);
    app.ruler_held(ctx, sr, x, rr.center().x, dt, acts)
}

/// The ruler's ticks: 5 points apart, one for each volume (each whole number, 0 to 300).
const GAP: f32 = 5.;

/// The volume as a ruler: thin ticks that slide under a needle that stays put, tallest by the needle and fading to
/// both ends, the booster's in the mood's colour; over the needle a pill with how loud, its figures rolling as a
/// counter's do. `r`: its whole room (the pill `ph` high at its top, the ticks under it); `s`: the number under the
/// needle (0 to 300).
pub fn ruler(p: &egui::Painter, th: &ui::Th, r: Rect, s: f32, ph: f32, size: f32) {
    let ppp = p.pixels_per_point();
    let cx = (r.center().x * ppp).round() / ppp;
    let (top, half) = (r.top() + ph + 2., r.width() * 0.5);
    let base = r.bottom() - 4.; // (the ticks stand on one line, the needle a little on past it)
    let most = base - top;
    let (i0, i1) = (((s - half / GAP).ceil() as i32).max(0), ((s + half / GAP).floor() as i32).min(300));
    for i in i0..=i1 {
        let dx = (i as f32 - s) * GAP;
        let u = 1. - (dx.abs() / half).min(1.);
        let (hill, al) = ((-(dx / (half * 0.42)).powi(2)).exp(), u * u * (3. - 2. * u));
        let hgt = 3. + (most - 3.) * hill;
        let col = if i > 100 { th.a } else { th.ink };
        p.rect_filled(Rect::from_min_max(pos2(cx + dx - 0.75, base - hgt), pos2(cx + dx + 0.75, base)), 0.75, fade(col, al * if i > 100 { 0.85 } else { 0.55 }));
    }
    // (how loud: whole numbers at rest; between them the figures part rolled)
    let v = s.clamp(0., 300.);
    let v = if (v - v.round()).abs() < 0.02 { v.round() } else { v };
    let fig = |d: i32| txt(["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"][d.rem_euclid(10) as usize], size, Fam::Mono, th.bg).w(600.).ls(0.).el("btn"); // (a pill's words: no theme's shadow under them)
    let dw = (fig(0).width(p) + 0.6).ceil();
    // (each column: its figure, how far it's rolled to the next — the ones always, the tens and hundreds only as the
    // column under them turns over)
    let col = |k: i32| {
        let ten = 10f32.powi(k);
        let x = v / ten;
        let (base, low) = (x.floor(), (x - x.floor()) * ten);
        (base as i32, if k == 0 { low } else { (low - (ten - 1.)).max(0.) })
    };
    let cols = [col(2), col(1), col(0)];
    let wide = if cols[0].0 >= 1 { 1. } else { cols[0].1 }; // (the hundreds: its column there from 100 %, opening as it's reached)
    let pw = ph + dw * (2. + wide) - 3.;
    let pill = Rect::from_min_size(pos2(cx - pw * 0.5, r.top()), vec2(pw, ph));
    p.rect_filled(Rect::from_min_max(pos2(cx - 1., pill.center().y), pos2(cx + 1., r.bottom())), 1., th.ink); // (the needle)
    shadow(p, pill, ph * 0.5, 2., 6., 0.45);
    p.rect_filled(pill, ph * 0.5, th.ink);
    let pc = p.with_clip_rect(pill.shrink2(vec2(0., 1.)).intersect(p.clip_rect()));
    let mut x = pill.center().x - dw * (2. + wide) * 0.5;
    for (n, (d, off)) in cols.into_iter().enumerate() {
        let w = if n == 0 { dw * wide } else { dw };
        if w > 0. {
            let mid = pill.center().y;
            for (d, y) in [(d, mid - off * ph), (d + 1, mid + (1. - off) * ph)] {
                if (y - mid).abs() < ph && !(n == 0 && d == 0) {
                    fig(d).paint(&pc, pos2(x + w - dw * 0.5, y), Align2::CENTER_CENTER);
                }
            }
        }
        x += w;
    }
}

impl App {
    /// The ruler's own doing, the bar's and the small menu's: held, its ticks go with the pointer (to the left louder —
    /// the needle stays), the volume a whole number at a time, each one passed on its tick; a press on a tick brings
    /// that tick under the needle; let go, or moved by the keys, the wheel, Mute or anything else, it slides to the
    /// volume's number and the figures roll there. `x`: the pointer, while it's on it; `mid`: the needle's place.
    /// Gives the number to draw the ruler at.
    pub fn ruler_held(&mut self, ctx: &egui::Context, sr: &egui::Response, x: Option<f32>, mid: f32, dt: f32, acts: &mut Vec<Act>) -> f32 {
        let now = shown(self.vol);
        let goal = if self.muted { 0. } else { now };
        let v = &mut self.volm;
        if !v.shown.is_finite() {
            v.shown = goal;
        }
        let mut to = None;
        let moved = v.grab.is_some_and(|g| g.2); // (the release frame clears grab)
        match (sr.is_pointer_button_down_on(), x) {
            (true, Some(x)) => {
                let held = v.grab.get_or_insert((x, v.shown, false));
                if !held.2 && (x - held.0).abs() > 0.5 {
                    (held.1, held.2) = (v.shown, true); // (moved: with the pointer from where it went down, from where the ticks are)
                }
                if held.2 {
                    to = Some((held.1 - (x - held.0) / GAP).clamp(0., 300.));
                }
            }
            _ => v.grab = None,
        }
        if let (true, Some(x)) = (sr.clicked() && !moved, x) {
            to = Some((v.shown + (x - mid) / GAP).round().clamp(0., 300.));
        }
        match to {
            Some(s) if v.grab.is_some() => v.shown = s, // (held: with the pointer, point for point)
            _ => {
                let goal = to.unwrap_or(goal);
                v.shown += (goal - v.shown) * (1. - (-dt.min(0.1) * 14.).exp());
                if (goal - v.shown).abs() < 0.01 {
                    v.shown = goal;
                } else {
                    ctx.request_repaint();
                }
            }
        }
        if let Some(n) = to.map(f32::round).filter(|n| *n != now || self.muted) {
            acts.push(Act::Vol(strength(n))); // (moved: unmuted too)
        }
        self.volm.shown
    }

    /// The bar's volume button, drawn while the window's too narrow for the slider (screen.rs): pressed, the menu
    /// opens — or closes, open already.
    pub fn volume_button(&mut self, by: Rect, pressed: bool) {
        (self.volm.by, self.volm.seen) = (by, Some(self.t));
        if pressed {
            self.volm.open = if self.volm.open.is_some() { None } else { Some(self.t) };
            (self.volm.keys, self.volm.panel) = (false, self.panel.is_some());
            if self.volm.open.is_some() {
                self.menu = None; // (a song's options closed: one menu at a time)
            }
        }
    }

    /// The menu, over the player, after a song's options (pages.rs over).
    pub fn volume_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>) {
        if self.volm.open.is_none() {
            return;
        }
        if self.menu.is_some() || self.panel.is_some() && !self.volm.panel || self.volm.seen != Some(self.t) {
            self.volm.open = None;
            return;
        }
        let (ctx, th, w, h, by) = (c.ctx.clone(), c.th, c.w, c.h, self.volm.by);
        let mw = (w - 16.).min(300.);
        // (the note, .mi-note: the label's face in its own case, 40 in as the items' words are)
        let (nl, nr, nt, lh, ncol) = (40., 10., 2., 16.8, th.ink(0.5));
        let note = txt(NOTE, 10.5, Fam::Mono, ncol).ls(0.02).lh(lh).wrap(mw - 16. - nl - nr).galley(&c.p);
        let mh = 8. + 68. + 2. + nt + note.size().y + 8. + 2. + 37.6 + 8.;
        let left = (by.right() - mw).min(w - mw - 8.).max(8.);
        // (below its button if there's room, else above)
        let top = if by.bottom() + 6. + mh <= h - 8. { by.bottom() + 6. } else { (by.top() - 6. - mh).max(8.) };
        let r = Rect::from_min_size(pos2(left, top), vec2(mw, mh));
        self.volm.r = r;
        // (pressed anywhere else: closed — the press still does what it lands on; on the button, its press closes it;
        // Esc)
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let press = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
        if esc || press.is_some_and(|at| !r.contains(at) && !by.contains(at)) {
            self.volm.open = None;
            return;
        }
        let p = c.p.clone(); // (grown in and shrunk away as the other menus: smooth.rs, by screen.rs)
        if !crate::themes::look::frost(c, &p, r, 16., 1.) {
            shadow(&p, r, 16., 30., 80., 0.6);
            p.rect_filled(r, 16., fade(th.bg, 0.96));
            p.rect_stroke(r, 16., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        ui.interact(r, egui::Id::unique("vol-menu"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)

        // ---------- its row: the speaker, the slider, how loud (Classic's: 10 figures wide, to the right) ----------
        let mid = r.top() + 8. + 14. + 22.;
        self.icons.paint(&p, &icons::SPEAKER, pos2(r.left() + 8. + 10. + 8., mid), 16., th.a);
        let ruler_on = self.ruler(); // (the volume's look: Settings › Volume slider)
        let mut end = r.right() - 8. - 10.;
        if !ruler_on {
            // (how loud in words: Classic's alone — the ruler says it over its needle, never twice; there, its room the ruler's)
            let says = lbl(&pct(self.vol), th.a).w(500.).galley(&p);
            let bw = 10. * txt("0", 10.5, Fam::Mono, th.a).w(500.).ls(0.).width(&p);
            let lw = says.size().x;
            p.galley(pos2(if lw > bw { end - bw } else { end - lw }, ui::css_top(&says, mid - 8.4, Some(16.8))), says, th.a); // (wider than its room: on past its right, as the page's)
            end -= bw + 14.;
        }
        let rr = Rect::from_min_max(pos2(r.left() + 8. + 10. + 16. + 14., mid - 22.), pos2(end, mid + 22.));
        let rr = if ruler_on { Rect::from_center_size(rr.center(), vec2(rr.width().min(160.), rr.height())) } else { rr }; // (pressed where its ticks are)
        let sr = ui.interact(rr, egui::Id::unique("vol-menu-slider"), Sense::click_and_drag());
        crate::cursor::hand(&sr);
        let cur = shown(self.vol);
        let mut to = None;
        // (Classic: held, the volume where the pointer is, a whole number — its thumb 22 across, its middle from half its
        // width in to half its width from the end)
        let d = 22.;
        if let (false, true, Some(at)) = (ruler_on, sr.is_pointer_button_down_on(), sr.interact_pointer_pos()) {
            to = Some(place_num(((at.x - rr.left() - d * 0.5) / (rr.width() - d).max(1.)).clamp(0., 1.) * 2.).round());
        }
        if let Some(at) = press {
            self.volm.keys = rr.contains(at); // (pressed: the slider has the keys; pressed elsewhere in the menu: not)
        }
        let tabbed = ui::slider_keys(ui, &sr, 1., 20.); // (Tab gave it the keys: the same steps, the arrows its, not egui's)
        ui::keyring(ui, &sr, "Volume (over 100%: boost)");
        if self.volm.keys || tabbed != 0. {
            let by_keys = tabbed + ctx.input_mut(|i| {
                use egui::Key::*;
                let mut d = 0.;
                for (k, step) in [(ArrowRight, 1.), (ArrowUp, 1.), (ArrowLeft, -1.), (ArrowDown, -1.), (PageUp, 20.), (PageDown, -20.), (Home, -999.), (End, 999.)] {
                    if i.consume_key(egui::Modifiers::NONE, k) {
                        d += step;
                    }
                }
                d
            });
            if by_keys != 0. {
                to = Some((cur + by_keys).clamp(0., 300.));
            }
        }
        if let Some(n) = to.filter(|n| *n != cur) {
            acts.push(Act::Vol(strength(n))); // (moved: unmuted too, as the page's)
        }
        if ruler_on {
            // (the ruler: volume.rs's own — its room the row's, 160 across at the most)
            let at = ruler_held_at(self, &ctx, &sr, rr, c.dt, acts);
            ruler(&p, &th, Rect::from_center_size(rr.center(), vec2(rr.width().min(160.), 40.)), at, 17., 10.5);
        } else {
            // (Classic's track: up to 100 % in the ink, past it the accent, the rest faint, a tick at 100 %; its thumb)
            let s = place(to.unwrap_or(cur));
            let (l, rt, half) = (rr.left(), rr.right(), rr.center().x);
            let fill = l + rr.width() * s * 0.5;
            let (tk, cols) = (3., [th.ink, th.a, th.ink(0.2), th.ink(0.6)]);
            let seg = |a: f32, b: f32, col: Color32| {
                if b > a {
                    let (ra, rb) = (if a <= l { 2 } else { 0 }, if b >= rt { 2 } else { 0 });
                    p.rect_filled(Rect::from_min_max(pos2(a, mid - tk * 0.5), pos2(b, mid + tk * 0.5)), CornerRadius { nw: ra, sw: ra, ne: rb, se: rb }, col);
                }
            };
            seg(l, fill.min(half), cols[0]);
            seg(fill.min(half), fill, cols[1]);
            seg(fill, rt, cols[2]);
            seg(half - 0.5, half + 0.5, cols[3]);
            let tx = l + d * 0.5 + (rr.width() - d) * s * 0.5;
            p.circle_filled(pos2(tx, mid), d * 0.5 + 6., fade(th.a, 0.22)); // (a ring of the accent round it)
            p.circle_filled(pos2(tx, mid), d * 0.5, th.a);
            crate::themes::look::dome(&p, pos2(tx, mid), d * 0.5, 999.);
        }

        // ---------- the note; Mute or Unmute ----------
        let mut y = r.top() + 8. + 68. + 2.;
        p.galley(pos2(r.left() + 8. + nl, y + nt), note.clone(), ncol);
        y += nt + note.size().y + 8. + 2.;
        let ir = Rect::from_min_size(pos2(r.left() + 8., y), vec2(mw - 16., 37.6));
        let words = if self.muted { "Unmute" } else { "Mute" };
        let hr = ui::hit(ui, "vol-menu-mute", ir, words);
        let on = crate::screen::css(&ctx, egui::Id::unique("vol-menu-mute-h"), hr.hovered(), 0.2, crate::island::EASE); // (.mi: .2 s, CSS's ease)
        crate::themes::look::band(&p, &th, ir, 10., on);
        self.icons.paint(&p, if self.muted { &icons::SPEAKER } else { &icons::MUTE }, pos2(ir.left() + 19., ir.center().y), 16., th.a);
        txt(words, 11., Fam::Mono, th.ink).max(ir.width() - 50.).paint(&p, pos2(ir.left() + 40., ir.center().y), Align2::LEFT_CENTER);
        if hr.clicked() {
            self.volm.open = None;
            acts.push(Act::Mute);
        }
    }

    /// For the tests: the volume and the small slider's menu, once the window's been narrow.
    pub fn volume_log(&self) -> Vec<String> {
        let v = &self.volm;
        if v.seen.is_none() {
            return Vec::new();
        }
        let r = v.r;
        let at = if v.open.is_some() && r.is_finite() { format!("{:.0},{:.0} {:.0}x{:.0}", r.left(), r.top(), r.width(), r.height()) } else { "-".into() };
        vec![format!(
            "   volume {:.4} | muted {} | menu {} | slider {:.3} | says {} | keys {} | box {at} | button {:.0},{:.0}",
            self.vol,
            self.muted,
            v.open.is_some(),
            place(shown(self.vol)),
            pct(self.vol).to_uppercase(),
            v.keys && v.open.is_some(),
            v.by.center().x,
            v.by.center().y
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_steps_and_words() {
        let db = |n: f32| 20. * (strength(n + 1.) / strength(n)).log10();
        // (every step the same change in loudness: 0.6 dB to 100, 0.048 past it; 0 silent, 100 and 300 as before)
        for n in [1., 10., 50., 98.] {
            assert!((db(n) - 0.6).abs() < 1e-3, "{n}: {}", db(n));
        }
        for n in [100., 150., 299.] {
            assert!((db(n) - 20. * 3f32.log10() / 200.).abs() < 1e-3, "{n}: {}", db(n));
        }
        assert_eq!((strength(0.), strength(100.), strength(300.), strength(-5.), strength(400.)), (0., 1., 3., 0., 3.));
        // (a kept strength plays as before; its number and back is the same strength)
        for v in [0.002, 0.2, 0.5, 1., 1.6, 3.] {
            assert!((strength(num(v)) / v - 1.).abs() < 1e-5, "{v}");
        }
        // (the user's own 0.2 shows 77; a whole number shown is that number's strength)
        assert_eq!((shown(0.2), shown(0.), shown(1e-6), shown(1.), shown(3.)), (77., 0., 1., 100., 300.));
        for n in 0..=300 {
            assert_eq!(shown(strength(n as f32)), n as f32);
        }
        // (its place on a slider: half to 100, half the booster; and back)
        assert_eq!((place(50.), place(100.), place(200.), place(300.), place_num(1.5), place_num(0.25)), (0.5, 1., 1.5, 2., 200., 25.));
        // (how loud in the page's words)
        assert_eq!((pct(1.), pct(3.), pct(0.2), pct(0.)), ("100%".to_string(), "300% boost".to_string(), "77%".to_string(), "0%".to_string()));
    }
}
