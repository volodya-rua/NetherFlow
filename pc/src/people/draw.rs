// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// With your people, on the screen: the share sheet (the page's #qrShare, a .consent dialog), Listen together's panel
// (#togetherPanel), the reactions floating up, the header button's count — laid out to the page's CSS.
use super::together::{show, Role, PICK, TG_MAX};
use super::Act;
use crate::pages::{field_look, glow, link, shadow};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{gfx, icons, App};
use eframe::egui::epaint::RectShape;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Galley, Painter, Pos2, Rect, Sense, Stroke, StrokeKind};
use std::sync::Arc;

// a pill (the page's .pill: the mood's colour, the words in the page's) or a ghost one (.pill.ghost: a ring, an icon
// before its words), its left side at x; its box and whether it was pressed
#[allow(clippy::too_many_arguments)]
pub(crate) fn pill(ui: &mut egui::Ui, p: &Painter, th: &Th, id: &str, x: f32, cy: f32, words: &str, ghost: bool, ic: Option<(&mut icons::Icons, &'static icons::Icon)>) -> (Rect, bool) {
    let t = lbl(words, if ghost { th.a } else { th.bg }).w(500.);
    let tw = t.width(p);
    let r = if ghost { Rect::from_min_size(pos2(x, cy - 18.4), vec2(tw + 32. + if ic.is_some() { 23. } else { 0. }, 36.8)) } else { Rect::from_min_size(pos2(x, cy - 19.4), vec2(tw + 40., 38.8)) };
    let hr = ui::hit(ui, id, r, words); // (the page's pills: no hover of their own)
    if ghost {
        let ink = crate::themes::look::ghost(p, th, r);
        let mut tx = r.left() + 14.;
        if let Some((icons, ic)) = ic {
            icons.paint(p, ic, pos2(tx + 7.5, cy), 15., ink);
            tx += 23.;
        }
        ui::Txt { col: ink, ..t }.paint(p, pos2(tx, cy), Align2::LEFT_CENTER);
    } else {
        crate::themes::look::pill(p, th, r);
        t.paint(p, r.center(), Align2::CENTER_CENTER);
    }
    (r, hr.clicked())
}

// a text box as the page's .name-in: big italic words on a line of the mood's colour; its response
#[allow(clippy::too_many_arguments)]
pub(crate) fn name_in(ui: &mut egui::Ui, th: &Th, r: Rect, value: &mut String, hint: &str, limit: usize, fs: f32, name: &str) -> egui::Response {
    let at = Rect::from_min_max(pos2(r.left(), r.top() + 4.), pos2(r.right(), r.bottom() - 8.));
    let font = egui::FontId::new(fs, egui::FontFamily::Name("serif-i".into()));
    ui.painter().hline(r.left()..=r.right(), r.bottom() - 0.5, Stroke::new(1., th.a));
    let resp = ui
        .scope(|ui| {
            field_look(ui, th);
            let edit = egui::TextEdit::singleline(value).font(font.clone()).text_color(th.ink).char_limit(limit).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).hint_text(egui::RichText::new(hint).font(font).color(th.ink(0.3)));
            ui.put(at, edit)
        })
        .inner;
    if ui.ctx().memory(|m| m.has_focus(resp.id)) {
        ui::keys_note(ui.ctx(), &resp, name); // (no ring round a field, as the page's, but what has the keys all the same: its row brought into view)
    }
    resp
}

/// A QR code drawn as the page's drawQr does: dark on white with its quiet zone of four modules, in a box `r` (its
/// corners rounded by `round`, as the canvas's CSS has them) — each module whole pixels, on whole pixels (grid).
pub fn code(p: &Painter, r: Rect, modules: &[Vec<bool>], round: f32) {
    p.rect_filled(r, round, Color32::WHITE);
    code_on(p, r, modules, Color32::from_rgb(0x0b, 0x0b, 0x0d));
}

/// The code alone, on a light ground there already (the magazine's page: spread/together.rs).
pub fn code_on(p: &Painter, r: Rect, modules: &[Vec<bool>], dark: Color32) {
    let (o, m) = grid(r, modules.len(), p.pixels_per_point());
    for (y, row) in modules.iter().enumerate() {
        // (a run of dark modules side by side: one box)
        let mut x = 0;
        while x < row.len() {
            if !row[x] {
                x += 1;
                continue;
            }
            let from = x;
            while x < row.len() && row[x] {
                x += 1;
            }
            p.rect_filled(Rect::from_min_size(o + vec2(from as f32 * m, y as f32 * m), vec2((x - from) as f32 * m, m)), 0., dark);
        }
    }
}

/// Where a code of n modules square starts in a box `r`, and a module's size (points): the page's (the box over the code
/// and its quiet zone of four) to the nearest whole pixels, three modules of quiet zone at least, the code in the box's
/// middle on a whole pixel — no module a pixel wider than the next, no edge shared between two pixels.
fn grid(r: Rect, n: usize, ppp: f32) -> (Pos2, f32) {
    let side = r.width() * ppp;
    let m = (side / (n + 8) as f32).round().min((side / (n + 6) as f32).floor()).max(1.) / ppp;
    (icons::snap(r.center() - vec2(1., 1.) * (n as f32 * m * 0.5), ppp), m)
}

/// Save QR's card (the page's qrSave canvas), 1080 × 1350: the mood's two glows on the dark, the code on a white square
/// with round corners, the words (laid out by the screen's text engine: each glyph's picture from its atlas, `ppp` its
/// pixels to a point; where each one's first baseline starts, in the card's pixels; how opaque).
// ponytail: the words' blit is stats.rs's Card's again (that file's lines left as they are): one helper for both at a merge
pub fn qr_card(a: [f32; 4], b: [f32; 4], modules: &[Vec<bool>], words: &[(Arc<Galley>, [f32; 2], f32)], atlas: &egui::ColorImage, ppp: f32) -> image::RgbImage {
    const W: usize = 1080;
    const H: usize = 1350;
    // (src: a colour times its coverage k; laid over what's there)
    let over = |d: &mut [f32; 3], src: [f32; 3], k: f32| *d = std::array::from_fn(|i| src[i] + d[i] * (1. - k));
    let mut px = vec![[8. / 255., 6. / 255., 12. / 255.]; W * H];
    // the glows: each a radial gradient from its colour to transparent, at .35 (the canvas's: not premultiplied between)
    for (cx, cy, r, col) in [(160f32, 140f32, 620f32, a), (960., 1260., 680., b)] {
        for y in ((cy - r).max(0.) as usize)..((cy + r).ceil() as usize).min(H) {
            for x in ((cx - r).max(0.) as usize)..((cx + r).ceil() as usize).min(W) {
                let f = 1. - ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / r).min(1.);
                let k = 0.35 * f;
                over(&mut px[y * W + x], [col[0] * f * k, col[1] * f * k, col[2] * f * k], k);
            }
        }
    }
    // the code: whole pixels a module, its quiet zone of four, on a white square 20 bigger all round (corners of 36)
    let m = 760 / (modules.len() + 8);
    let s = (modules.len() + 8) * m;
    let (x0, y0) = ((W - s) / 2, 360 + (800 - s) / 2);
    let (cx, cy, half) = (x0 as f32 + s as f32 / 2., y0 as f32 + s as f32 / 2., s as f32 / 2. + 20.);
    for y in y0 - 20..y0 + s + 20 {
        for x in x0 - 20..x0 + s + 20 {
            let (qx, qy) = ((x as f32 + 0.5 - cx).abs() - half + 36., (y as f32 + 0.5 - cy).abs() - half + 36.);
            let k = (0.5 - (qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - 36.)).clamp(0., 1.);
            over(&mut px[y * W + x], [k; 3], k);
        }
    }
    for (my, row) in modules.iter().enumerate() {
        for (mx, _) in row.iter().enumerate().filter(|d| *d.1) {
            for y in 0..m {
                let at = (y0 + (my + 4) * m + y) * W + x0 + (mx + 4) * m;
                px[at..at + m].fill([11. / 255., 11. / 255., 13. / 255.]);
            }
        }
    }
    // the words: in white, at their opacity
    let aw = atlas.size[0];
    for (g, at, alpha) in words {
        let base = g.rows.first().and_then(|r| r.glyphs.first().map(|gl| r.pos.y + gl.pos.y)).unwrap_or(0.);
        for row in &g.rows {
            for gl in &row.glyphs {
                let uv = gl.uv_rect;
                if uv.is_nothing() {
                    continue;
                }
                let lt = row.pos + gl.pos.to_vec2() + uv.offset;
                let (gx, gy) = ((at[0] + lt.x * ppp).round() as i64, (at[1] + (lt.y - base) * ppp).round() as i64);
                for ty in 0..(uv.max[1] - uv.min[1]) as i64 {
                    for tx in 0..(uv.max[0] - uv.min[0]) as i64 {
                        let (x, y) = (gx + tx, gy + ty);
                        if x < 0 || y < 0 || x >= W as i64 || y >= H as i64 {
                            continue;
                        }
                        let c = atlas.pixels[(uv.min[1] as usize + ty as usize) * aw + uv.min[0] as usize + tx as usize];
                        let k = c.a() as f32 / 255. * alpha;
                        if k > 0. {
                            over(&mut px[y as usize * W + x as usize], [c.r() as f32 / 255. * alpha, c.g() as f32 / 255. * alpha, c.b() as f32 / 255. * alpha], k);
                        }
                    }
                }
            }
        }
    }
    let bytes = px.iter().flat_map(|p| p.map(|c| (c.clamp(0., 1.) * 255.).round() as u8)).collect();
    image::RgbImage::from_raw(W as u32, H as u32, bytes).unwrap_or_default()
}

// CSS's cubic-bezier(.2, .7, .3, 1), a reaction's rise: where along the curve x is, found by halving; then its y
fn rise(x: f32) -> f32 {
    let b = |s: f32, p1: f32, p2: f32| 3. * (1. - s) * (1. - s) * s * p1 + 3. * (1. - s) * s * s * p2 + s * s * s;
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..20 {
        let m = (lo + hi) / 2.;
        if b(m, 0.2, 0.3) < x {
            lo = m;
        } else {
            hi = m;
        }
    }
    b((lo + hi) / 2., 0.7, 1.)
}

// a row of Listen together's panel, as the page's tgRender puts them one under another
enum Row {
    Head(String),
    Note(Arc<Galley>),
    Name,
    Start,
    Scan,
    Code,
    Qr,
    TgCode,
    Mem(String),
    Reacts,
    Picker,
    Leave,
}

impl App {
    /// The header's Listen together button in a session (the page's .tg-btn.on): its icon in the mood's colour, glowing,
    /// how many are listening at its corner (.tg-count). `b`: the button.
    pub fn people_nav(&mut self, p: &Painter, th: &Th, b: Rect, k: f32) {
        // (`k`: how far its name has come in for its icon — Settings › Top buttons —, its glow as wide as the name, the
        // count at its corner all the same)
        let tg = &self.people.tg;
        if tg.role == Role::Off {
            return;
        }
        let n = if tg.members.is_empty() { String::new() } else { tg.members.len().to_string() };
        glow(p, b.center(), 15. + (b.width() - 36.) * 0.5, 15., fade(th.a, 0.35));
        crate::screen::nav_face(p, &mut self.icons, &icons::TOGETHER, 19., crate::screen::nav_word("nav-together", false), b, k, th.a);
        let t = txt(&n, 10., Fam::Mono, th.bg);
        let bw = (t.width(p) + 8.).max(16.);
        let r = Rect::from_min_size(pos2(b.right() + 6. - bw, b.top() - 4.), vec2(bw, 16.));
        p.rect_filled(r, 8., th.a);
        t.paint(p, r.center(), Align2::CENTER_CENTER);
    }

    /// Listen together's panel (the page's #togetherPanel: a .moods.textp.qpanel popover), under the header at the right,
    /// moved by the wheel, closed by a press anywhere else; in it, what the page's tgRender shows. `pressed`: where a
    /// press landed this frame; `btn`: the header's button.
    pub fn people_panel(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, pressed: Option<Pos2>, btn: Rect) {
        let (ctx, mut p, th, w, h, ppp) = (c.ctx.clone(), c.p.clone(), c.th, c.w, c.h, c.ppp);
        let k = crate::settings::shown(&ctx, "together", self.t); // (coming in, as the page's panels: all of it faded)
        p.multiply_opacity(k);
        let pw = 420f32.min(w - 32.);
        let fs = (0.06 * w).clamp(28., 40.); // (.name-in: clamp(28px, 6vw, 40px), its line 1.15 of that)
        let field = 13. + fs * 1.15;
        let side = 210f32.min(0.62 * w); // (.sync-qr)
        let tg = &self.people.tg;
        let role = tg.role;
        let pick_id = egui::Id::unique("tg-picking");
        let picking = ctx.data(|d| d.get_temp::<bool>(pick_id)).unwrap_or(false); // (your emojis' picker open)
        // (its rows for a width inside its border and padding: the page's tgRender)
        let build = |iw: f32| {
            let note = |s: &str| Row::Note(txt(s, 10.5, Fam::Mono, th.ink(0.6)).ls(0.02).lh(16.8).wrap(iw - 16.).galley(&p));
            let mut rows = vec![Row::Head("Listen together".into())];
            if role == Role::Off {
                rows.extend([note(&format!("Up to {TG_MAX} people hear the same song at once.")), Row::Name, Row::Start, Row::Head("Have a code?".into()), Row::Scan, Row::Code]);
            } else {
                if role == Role::Host {
                    rows.extend([Row::Qr, Row::TgCode, note("Friends scan this in NetherFlow, or type the code.")]);
                } else {
                    rows.push(note(if tg.host.is_empty() { "Joining…" } else { "You're in. A song you pick plays next for everyone." }));
                }
                rows.push(Row::Head(format!("Listening | {} of {TG_MAX}", tg.members.len())));
                let started = if role == Role::Host { &tg.me } else { &tg.host };
                rows.extend(tg.members.iter().map(|m| Row::Mem(format!("{}{}{}", m.name, if m.id == tg.me { " (you)" } else { "" }, if &m.id == started { " | started it" } else { "" }))));
                rows.push(Row::Reacts);
                if picking {
                    rows.push(Row::Picker);
                }
                rows.push(Row::Leave);
            }
            if !tg.status.is_empty() {
                rows.push(note(&tg.status));
            }
            rows
        };
        // (.hist-h's 12 above it: Back is the panel's first, so no heading is its first child)
        let tall = |r: &Row| match r {
            Row::Head(_) => 34.8,
            Row::Note(g) => 28. + g.size().y,
            Row::Name | Row::Code => 12. + field,
            Row::Start => 50.8,
            Row::Scan | Row::Leave => 48.8,
            Row::Qr => 10. + side,
            Row::TgCode => 58.,
            Row::Mem(_) => 41.4,
            Row::Reacts => 64.,
            Row::Picker => 30. + 48. * PICK.len().div_ceil((((pw - 44.) / 48.).floor() as usize).max(1)) as f32, // (as many across as fit, the same however wide its words are)
        };
        // (Back, then each row 2 under the last — the panel's grid gap; one that scrolls is its bar's 10 narrower)
        let all = |rows: &[Row]| crate::settings::back_h() + rows.iter().map(|r| 2. + tall(r)).sum::<f32>();
        let (mut iw, mut rows) = (pw - 22., build(pw - 22.));
        if all(&rows) + 22. > crate::ui::panel_max(w, h) {
            (iw, rows) = (pw - 32., build(pw - 32.));
        }
        let content = all(&rows);
        self.people_floats(c); // (under the panel)
        self.people.floated = true;

        let panel = Rect::from_min_size(pos2(w - c.pad - pw, crate::ui::panel_top(w, h)), vec2(pw, (content + 22.).min(crate::ui::panel_max(w, h))));
        let view = panel.shrink(1.);
        if pressed.is_some_and(|at| !panel.contains(at) && !btn.contains(at)) {
            self.panel = None;
        }
        if crate::themes::look::frost(c, &p, panel, 18., k) {
        } else if self.still {
            p.rect_filled(panel, 18., fade(th.bg, 0.96));
            p.rect_stroke(panel, 18., Stroke::new(1., th.ink(0.14)), StrokeKind::Inside);
        } else {
            let px = [panel.min.x * ppp, panel.min.y * ppp, panel.width() * ppp, panel.height() * ppp];
            p.add(gfx::Layer::new(None, vec![gfx::Pane { rect: px, prm: [18. * ppp, 1., 0., 2. + 0.4 * (1. - k)], tint: [self.pal[0][0], self.pal[0][1], self.pal[0][2], 0.72], ..Default::default() }]).callback(c.s));
        }
        ui.interact(panel, egui::Id::unique("together-panel"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        // (the wheel over your emojis' row going round is the row's: swipe.rs)
        let row_id = egui::Id::unique("tg-reacts-row");
        let on_row = |at: Pos2| ctx.data(|d| d.get_temp::<(Rect, u64)>(row_id)).is_some_and(|(r, pass)| pass + 1 >= ctx.cumulative_pass_nr() && r.contains(at));
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| panel.contains(at) && !on_row(at)) {
            self.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.scroll = self.scroll.clamp(0., (content + 22. - panel.height()).max(0.));
        // (its insides in a part of the screen of their own: drawn, and pressed, only within the panel)
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
        inside.set_clip_rect(view);
        inside.multiply_opacity(k);
        let ui = &mut inside;
        let pc = ui.painter().clone();
        let (x0, mut y) = (panel.left() + 11., panel.top() + 11. - self.scroll);
        let keys = ui::keys_at(&ctx);
        if crate::settings::back(ui, &pc, &th, &mut self.icons, "tg-back", pos2(x0, y), view, "Back: close Listen together") {
            self.panel = None;
        }
        if ui::keys_came(&ctx, keys) {
            self.scroll += ui::into_view(Rect::from_min_size(pos2(x0, y), vec2(iw, crate::settings::back_h())), view);
        }
        y += crate::settings::back_h();
        let say = |a: Act| crate::Act::People(a);
        // (every row, in sight or not — a few: Tab reaches each, past a tall one too (the QR code), brought into view)
        for r in rows {
            let top = y + 2.;
            y = top + tall(&r);
            let keys = ui::keys_at(&ctx);
            match r {
                // (.hist-h)
                Row::Head(words) => {
                    lbl(&words, th.a).paint(&pc, pos2(x0 + 8., top + 20.4), Align2::LEFT_CENTER);
                }
                Row::Note(g) => {
                    pc.galley(pos2(x0 + 8., top + 14.), g, th.ink(0.6));
                }
                Row::Name => {
                    let r = Rect::from_min_size(pos2(x0 + 12., top + 6.), vec2(iw - 24., field));
                    if name_in(ui, &th, r, &mut self.people.tg.name, "Your name", 30, fs, "Your name").lost_focus() {
                        acts.push(say(Act::TgName(self.people.tg.name.clone())));
                    }
                }
                Row::Start => {
                    if pill(ui, &pc, &th, "tg-start", x0 + 12., top + 25.4, "Start a session", false, None).1 {
                        acts.push(say(Act::TgStart(None)));
                    }
                }
                Row::Scan => {
                    if pill(ui, &pc, &th, "tg-scan", x0 + 12., top + 24.4, "Scan the code", true, Some((&mut self.icons, &icons::QR))).1 {
                        acts.push(say(Act::TgScan));
                    }
                }
                // (the code typed, then Join beside it; Enter joins too)
                Row::Code => {
                    let jw = lbl("Join", th.a).w(500.).width(&pc) + 32.;
                    let r = Rect::from_min_size(pos2(x0 + 12., top + 6.), vec2(iw - 34. - jw, field));
                    let resp = name_in(ui, &th, r, &mut self.people.tg.code_in, "XXX-XXX-XXX", 12, fs, "Session code");
                    let enter = resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                    if pill(ui, &pc, &th, "tg-join", r.right() + 10., r.center().y, "Join", true, None).1 || enter {
                        acts.push(say(Act::TgJoin(self.people.tg.code_in.clone())));
                    }
                }
                // (.sync-qr: in the middle, its hairline, a glow of the mood's colour under it)
                Row::Qr => {
                    let q = Rect::from_min_size(pos2(x0 + (iw - side) * 0.5, top + 4.), vec2(side, side));
                    pc.add(RectShape::filled(q.translate(vec2(0., 14.)), 14., fade(th.a, 0.24)).with_blur_width(48.));
                    code(&pc, q, &self.people.tg.qr, 14.);
                    pc.rect_stroke(q, 14., Stroke::new(1., th.hair()), StrokeKind::Outside);
                }
                // (.tg-code: the code big, Copy at its right; smaller when it wouldn't fit, as the page's fitCode)
                Row::TgCode => {
                    let cw = lbl("Copy", th.ink).width(&pc);
                    let words = show(&self.people.tg.code);
                    let t = txt(&words, 46., Fam::Poster, th.a).ls(0.08);
                    let (tw, room) = (t.width(&pc), iw - 28. - cw - 12.);
                    let t = if tw > room { t.size(46. * room / tw) } else { t };
                    t.paint(&pc, pos2(x0 + 14., top + 29.), Align2::LEFT_CENTER);
                    if link(ui, &pc, "tg-copy", pos2(x0 + iw - 14. - cw, top + 40.), "Copy", th.ink).clicked() {
                        acts.push(say(Act::TgCopy));
                    }
                }
                Row::Mem(words) => {
                    txt(&words, 14., Fam::Mono, th.ink).max(iw - 28.).paint(&pc, pos2(x0 + 14., top + 20.2), Align2::LEFT_CENTER);
                    pc.hline(x0..=x0 + iw, top + 40.9, Stroke::new(1., th.hair()));
                }
                // (.tg-reacts: a round button each — your own row of them; more than it holds, it swipes round for ever,
                // an emoji a step, its ends fading: swipe.rs) and at its end the button that opens the picker
                Row::Reacts => {
                    let mine = self.tg_reacts();
                    let n = mine.len();
                    let room = Rect::from_min_max(pos2(x0 + 6., top), pos2(x0 + iw - 56., top + 64.));
                    let slots = ((room.width() / 48.).floor() as usize).max(1);
                    let pos = if n > slots { crate::swipe::pager(ui, &pc, "tg-reacts", room, None, &mine, 48., false, room.intersects(view), None, self.t).pos } else { 0. };
                    if n > slots {
                        let pass = ctx.cumulative_pass_nr(); // (asked before data_mut: the context asked inside it would wait on itself)
                        ctx.data_mut(|d| d.insert_temp(row_id, (room, pass))); // (the wheel over it is the row's, not the panel's)
                    }
                    for (k, e) in mine.iter().enumerate() {
                        let d = if n > slots { (k as f32 - pos).rem_euclid(n as f32) } else { k as f32 };
                        for (lap, d) in [d, d - n as f32].into_iter().enumerate().take(if n > slots { 2 } else { 1 }) {
                            let at = pos2(x0 + 30. + d * 48., top + 32.);
                            let seen = if n > slots { ((at.x - room.left() + 2.) / 26.).clamp(0., 1.) * ((room.right() - at.x + 2.) / 26.).clamp(0., 1.) } else { 1. };
                            if seen <= 0. || d < -1. {
                                continue;
                            }
                            // (an emoji keeps its own colours, as the page's: the button's ink isn't put on it)
                            let (r, _) = ui::round(ui, &th, &format!("tg-react-{k}{}", if lap > 0 { "-round" } else { "" }), at, 44., e, seen > 0.5); // (named by its emoji, as the page's button; its copy come round, an id of its own)
                            txt(e, 22., Fam::Mono, fade(Color32::WHITE, seen)).ls(0.).paint(&pc, at, Align2::CENTER_CENTER);
                            if r.clicked() {
                                acts.push(say(Act::TgReact(k)));
                            }
                        }
                    }
                    let at = pos2(x0 + iw - 30., top + 32.);
                    let (r, ink) = ui::round(ui, &th, "tg-react-edit", at, 44., if picking { "Done choosing emojis" } else { "Choose your emojis" }, true);
                    if picking {
                        pc.add(RectShape::filled(Rect::from_center_size(at, vec2(40., 40.)), 20., fade(th.a, 0.3)).with_blur_width(14.));
                    }
                    self.icons.paint(&pc, if picking { &icons::CHECK } else { &icons::PLUS }, at, 18., if picking { th.a } else { ink });
                    if r.clicked() {
                        ctx.data_mut(|d| d.insert_temp(pick_id, !picking));
                    }
                }
                // (the picker: common emojis drawn as the row draws them — yours ringed in the mood's colour, glowing;
                // pressed, one goes in at your row's end or comes out of it)
                Row::Picker => {
                    let mine = self.tg_reacts();
                    txt("Tap to add | tap yours to take it out", 10., Fam::Mono, th.ink(0.6)).ls(0.12).up().paint(&pc, pos2(x0 + 14., top + 14.), Align2::LEFT_CENTER);
                    let per = (((pw - 44.) / 48.).floor() as usize).max(1);
                    for (k, e) in PICK.iter().enumerate() {
                        let at = pos2(x0 + 30. + (k % per) as f32 * 48., top + 30. + 24. + (k / per) as f32 * 48.);
                        let on = mine.iter().any(|m| m == e);
                        if on {
                            pc.add(RectShape::filled(Rect::from_center_size(at, vec2(40., 40.)), 20., fade(th.a, 0.28)).with_blur_width(12.));
                            pc.circle_stroke(at, 20.5, Stroke::new(1.5, th.a));
                        }
                        let (r, _) = ui::round(ui, &th, &format!("tg-pick-{k}"), at, 44., &format!("{e}{}", if on { ": take it out" } else { ": add it" }), true);
                        txt(e, 22., Fam::Mono, Color32::WHITE).ls(0.).paint(&pc, at, Align2::CENTER_CENTER);
                        if r.clicked() {
                            acts.push(say(Act::TgEmoji(e.to_string())));
                        }
                    }
                }
                Row::Leave => {
                    if pill(ui, &pc, &th, "tg-leave", x0 + 12., top + 24.4, if role == Role::Host { "End the session" } else { "Leave" }, true, None).1 {
                        acts.push(say(Act::TgLeave));
                    }
                }
            }
            if ui::keys_came(&ctx, keys) {
                self.scroll += ui::into_view(Rect::from_min_max(pos2(x0, top), pos2(x0 + iw, y)), view);
            }
        }
        crate::settings::bar(ui, &p, &th, panel, content + 20., &mut self.scroll);
    }

    // the reactions floating up (the page's .tg-float and its tg-up, 2.6 s): each from 130 above the window's foot, at its
    // place across, growing in, then rising and fading — its sender's name under it
    fn people_floats(&self, c: &Cx) {
        for (e, who, at, across) in &self.people.tg.floats {
            let k = ((self.t - at) / 2.6).clamp(0., 1.) as f32;
            let (dy, s, o) = if k < 0.12 {
                let q = rise(k / 0.12);
                (-40. * q, 0.5 + 0.65 * q, q)
            } else {
                let q = rise((k - 0.12) / 0.88);
                (-40. - 340. * q, 1.15 - 0.15 * q, 1. - q)
            };
            let mid = pos2(c.w * across, c.h - 130. - 44.8 + dy);
            txt(e, 46. * s, Fam::Mono, fade(Color32::WHITE, o)).ls(0.).paint(&c.p, mid - vec2(0., 8. * s), Align2::CENTER_CENTER);
            txt(who, 10. * s, Fam::Mono, c.th.ink(0.8 * o)).ls(0.12).up().paint(&c.p, mid + vec2(0., 36.8 * s), Align2::CENTER_CENTER);
        }
    }

    /// What this part opens over every screen: the reactions floating up (under Listen together's panel when it's open,
    /// as the page's popover is over them), the share sheet.
    pub fn people_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let t = self.t;
        self.people.tg.floats.retain(|f| t - f.2 < 2.6); // (risen and gone; a session left too)
        if !std::mem::take(&mut self.people.floated) {
            self.people_floats(c);
        }
        self.knock_over(ui, c, acts); // (Listen together requests' popups: knock.rs)
        if self.people.sheet.is_some() {
            self.about_face(&c.ctx); // (its words' face, the system's: about.rs)
        }
        let Some(at) = self.people.sheet.as_ref().map(|sh| sh.at) else { return };
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        // (it fades in: the page's show, .4 s, CSS's ease; Esc closes it, and nothing under it takes a press)
        let mut p = c.p.clone();
        p.multiply_opacity(crate::island::bez(crate::island::EASE, (((self.t - at) / crate::cursor::secs(0.4) as f64) as f32).clamp(0., 1.)));
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            acts.push(crate::Act::People(Act::SheetClose));
        }
        // (the page's modal dialog: the keys go in with it, its heading first; nothing behind takes them or a Tab)
        let ui = &mut self.kbd_modal(ui, "share");
        let Some(sh) = &self.people.sheet else { return };
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("share-behind"), Sense::CLICK | Sense::DRAG);

        // the dialog: 560 wide at most, its 1 px border and 28 in from it, in the middle of the window
        let bw = (w - 32.).min(560.);
        let inner = bw - 58.;
        let fs = (0.05 * w).clamp(32., 46.);
        let note = if sh.n < sh.total { format!("The code holds {} of {} songs; the link has them all.", sh.n, sh.total) } else { format!("{}. Scan it, or paste the link in NetherFlow's search.", crate::ui::many(sh.total, "song")) };
        let note = if matches!(super::share::kind(&sh.link), Some(super::share::Kind::Collab(_))) { crate::collab::INVITE.to_string() } else { note }; // (a playlist edited together's invite: collab.rs)
        let ng = crate::bridge::para(&ctx, &note, 14., 23.8, th.ink(0.76), inner); // (.consent p: the system's face)
        // (its words' 12 under them and the buttons' 22 above: one gap of 22, as the page's margins meet)
        let rest = 58. + 16.8 + 10. + fs + 14. + 4. + 18. + ng.size().y + 22. + 38.8;
        // (a short window: the code smaller, so the whole dialog fits — the page's would scroll)
        let side = inner.min(440.).min(0.58 * h).min(h - 16. - rest).max(96.);
        let bh = rest + side;
        let r = Rect::from_min_size(pos2((w - bw) * 0.5, ((h - bh) * 0.5).max(8.)), vec2(bw, bh));
        if !crate::themes::look::frost(c, &p, r, 22., 1.) {
            shadow(&p, r, 22., 40., 120., 0.7);
            p.rect_filled(r, 22., th.bg);
            p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        let x0 = r.left() + 29.;
        let mut y = r.top() + 29.;
        let kick = lbl("Share playlist", th.a);
        kick.paint(&p, pos2(x0, y + 8.4), Align2::LEFT_CENTER);
        y += 16.8 + 10.;
        let nr = txt(&sh.name, fs, Fam::SerifI, th.ink).max(inner).paint(&p, pos2(x0, y + fs * 0.5), Align2::LEFT_CENTER);
        ui::heading(ui, "share-head", nr, &sh.name);
        y += fs + 14. + 4.;
        // the code: its hairline round it, and a glow of the mood's colour under it
        let q = Rect::from_min_size(pos2(x0 + (inner - side) * 0.5, y), vec2(side, side));
        p.add(RectShape::filled(q.translate(vec2(0., 18.)), 18., fade(th.a, 0.22)).with_blur_width(60.));
        code(&p, q, &sh.modules, 18.);
        p.rect_stroke(q, 18., Stroke::new(1., th.hair()), StrokeKind::Outside);
        y += side + 18.;
        p.galley(pos2(x0, y), ng.clone(), th.ink(0.76));
        y += ng.size().y + 22.;

        // its buttons, from the right: Copy link, Save QR, Stop sharing (a short link made here), Close — made from the left,
        // the order Tab goes (the page's)
        let cy = y + 19.4;
        let ok = lbl("Copy link", th.bg).w(500.);
        let stop = if sh.stopping { "Stopping…" } else if self.t < sh.sure { "Tap again: the link stops opening" } else { "Stop sharing" };
        let links: Vec<(&str, &str, Color32, Act)> = [("share-close", "Close", th.ink, Act::SheetClose, true), ("share-stop", stop, th.a, Act::SheetStop, sh.ours), ("share-save", "Save QR", th.ink, Act::SheetSave, true)].into_iter().filter(|b| b.4).map(|b| (b.0, b.1, b.2, b.3)).collect();
        let mut widths: Vec<f32> = links.iter().map(|b| lbl(b.1, b.2).width(&p)).collect();
        widths.push(ok.css_width(&p) + 40.);
        // (a phone's narrow box: the gaps closed up so the row stays inside it — Close ran off its left edge)
        let gap = ((r.width() - 58. - widths.iter().sum::<f32>()) / (widths.len() as f32 - 1.)).clamp(10., 24.);
        let rights = ui::from_right(&widths, r.right() - 29., gap);
        for ((id, words, col, act), (right, bw)) in links.into_iter().zip(rights.iter().zip(&widths)) {
            if link(ui, &p, id, pos2(right - bw, cy), words, col).clicked() {
                acts.push(crate::Act::People(act));
            }
        }
        let okr = Rect::from_min_size(pos2(r.right() - 29. - ok.css_width(&p) - 40., y), vec2(ok.css_width(&p) + 40., 38.8));
        let hit = ui::hit(ui, "share-copy", okr, "Copy link");
        crate::themes::look::pill(&p, &th, okr); // (a pill: no hover)
        ok.paint(&p, okr.center(), Align2::CENTER_CENTER);
        if hit.clicked() {
            acts.push(crate::Act::People(Act::SheetCopy));
        }
        // (what's left of the keys is no one's behind it)
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
    }
}

#[cfg(test)]
mod tests {
    // Save QR's card: 1080 x 1350, the dark ground, the code's quiet zone white and its modules dark, on a square whose
    // sides are white to their edge but whose corners are round
    #[test]
    fn the_qr_card_is_the_pages_card() {
        let modules = super::super::qr::qr("https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ").unwrap();
        let im = super::qr_card([1., 0., 0., 1.], [0., 0., 1., 1.], &modules, &[], &super::egui::ColorImage::filled([1, 1], super::Color32::TRANSPARENT), 1.);
        assert_eq!(im.dimensions(), (1080, 1350));
        // (33 modules: 18 pixels each, 41 with the quiet zone — 738 square, from 171 across and 391 down)
        let at = |x: u32, y: u32| im.get_pixel(x, y).0;
        assert_eq!(at(1079, 0), [8, 6, 12], "the ground, far from the glows");
        assert_eq!(at(171 + 2, 391 + 2), [255; 3], "the quiet zone");
        assert_eq!(at(171 + 4 * 18 + 1, 391 + 4 * 18 + 1), [11, 11, 13], "the finder's first module");
        assert_eq!(at(171 - 20, 391 + 369), [255; 3], "the square's side");
        assert!(at(171 - 20, 391 - 20)[1] < 100, "the square's corner is round");
    }

    // a code on the screen: every module the same whole pixels, from a whole pixel, the quiet zone inside its box — at
    // 100 %, 125 % and 150 %, in the share sheet's box (440) and smaller ones, at fractional places
    #[test]
    fn a_code_on_the_screen_is_whole_pixels() {
        use super::{grid, pos2, vec2, Rect};
        for ppp in [1., 1.25, 1.5] {
            for (side, at) in [(440., pos2(740.5, 263.3)), (300.25, pos2(10.1, 20.7)), (96., pos2(0.6, 0.4))] {
                let r = Rect::from_min_size(at, vec2(side, side));
                let (o, m) = grid(r, 33, ppp);
                let whole = |v: f32| ((v * ppp) - (v * ppp).round()).abs() < 1e-3;
                assert!(whole(m) && m * ppp >= 1. && whole(o.x) && whole(o.y), "{ppp} {side}: {o:?} {m}");
                assert!(o.x - 3. * m >= r.left() - 1. / ppp && o.x + 36. * m <= r.right() + 1. / ppp && o.y - 3. * m >= r.top() - 1. / ppp, "{ppp} {side}: three modules of quiet zone inside the box");
                assert!((m * ppp - side * ppp / 41.).abs() <= 0.5 + 1e-3 || (m * ppp + 1.) * 39. > side * ppp, "{ppp} {side}: the page's module, to whole pixels");
            }
        }
        // (the share sheet's 440 at 100 %: 11 pixels a module for 33, 10 for 37 — the page's 10.7 and 9.8)
        let r = Rect::from_min_size(pos2(740.5, 263.3), vec2(440., 440.));
        assert_eq!((grid(r, 33, 1.).1, grid(r, 37, 1.).1), (11., 10.));
    }
}
