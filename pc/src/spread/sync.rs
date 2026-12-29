// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Everywhere (Settings › Sync) as a page: its name in one line of letters across it; under that a field of the mood's
//! colour that turns it on — it says ON then, with what turns it off beside it —, and what it is, the ways in, the devices
//! that synced before. Another device's code is typed in the name's place, in letters as big. A code asked for, the library's or the
//! phone's, takes the page: itself in letters, and as a square to scan on a field of ink, run off the window's edge. What
//! it does is sync.rs's, as its card's (sync_panel), by the same presses.
use super::*;
use crate::smooth;
use crate::sync::Act as Do;
use crate::Act;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::Sense;

#[derive(Default)]
pub struct State {
    frame: u64,   // (last drawn: opened afresh when that wasn't the frame before)
    typing: bool, // (a code being typed; the library's own code asked for)
    code: bool,
    keys: bool,               // (the line to type on wants the keys)
    heard: String,            // (what was said when a letter was last typed: said no more)
    tried: String,            // (the code last tried: back on its line if no library has it)
    line: (String, f64),      // (what's said over the letters; from when on a code tried says there that it's looked for)
    cells: [(char, f64); 16], // (the letters on it, each since when)
    qr: (String, Vec<Vec<bool>>), // (the code shown, as a QR code)
}

// (what there is to show, asked for once a frame)
struct See {
    lib: Option<(String, String, String)>, // (sync_phone's: on — its code, that code's text for a QR code, how it's going)
    say: String,
    twice: u8,
    others: Option<Vec<(f64, String)>>,
    joining: bool,
    here: String, // (this computer, as a phone finds it)
    status: String,
}

const WHAT: [&str; 2] = ["Your library on all your devices,", "sent encrypted. No account."];
const ONCE: &str = "Swap your library with your phone.\nIt never leaves your Wi-Fi.";
const TYPE: &str = "Type the code in Settings › Sync on your other device.";

/// The rows beside ON, `h` high in all, for `n` devices: their words' size (`most` at the most), a device's height and a
/// part's (its name `head` high over its words). They fill it; of more devices than there's room for, as many as stand
/// whole over the two parts, the rest scrolled to.
fn rows(h: f32, head: f32, n: usize, most: f32) -> (f32, f32, f32) {
    let n = n as f32;
    let size = ((h - 2. * head) / (1.25 * (n + 2.))).clamp(16., most);
    let (dev, part) = (1.25 * size, head + 1.25 * size);
    let over = h - n * dev - 2. * part;
    if over > -0.5 {
        return (size, dev + over / (n + 2.), part + over / (n + 2.));
    }
    let list = h - 2. * part;
    (size, list / (list / dev).floor().max(1.), part)
}

/// Where a library code's 16 letters stand in `w`: each one's left, and how wide a letter may be (a dash's room after
/// every four).
fn cells(w: f32) -> ([f32; 16], f32) {
    let c = w / 17.74;
    (std::array::from_fn(|i| c * (i as f32 + 0.62 * (i / 4) as f32)), 0.88 * c)
}

/// What's typed or pasted, as a code has it — its letters and numbers, capitals, 16 at most —, and where the caret, `at` in
/// it, is then.
fn only(s: &str, at: usize) -> (String, usize) {
    let is = |c: &char| c.is_ascii_alphanumeric();
    (s.chars().filter(is).take(16).collect::<String>().to_uppercase(), s.chars().take(at).filter(is).count().min(16))
}

/// A poster word's width and height in `w` by `most`: narrower where its letters would be too high.
fn boxed(s: &str, w: f32, most: f32) -> (f32, f32) {
    let cap = height(s, w, most);
    (w * (most / cap).min(1.), cap.min(most))
}

/// The size of two lines as wide as `w` at the most, `most` at the most.
fn two(p: &Painter, l: [&str; 2], w: f32, most: f32) -> f32 {
    l.iter().map(|s| w / ems(p, s, false)).fold(most, f32::min)
}

/// Words risen to stand on `y`.
fn stand(pg: &Pg, p: &Painter, t: &Txt, x: f32, y: f32, k: f32) {
    let h = t.galley(p).size().y;
    pg.rise(p, t, pos2(x, y - base(t, p) + 0.5 * h), Align2::LEFT_CENTER, k);
}

/// A note after a line of words (standing from `at` on, in `w`, their part's name over them): its last line on theirs. Its
/// sentences stand each on a line of its own where there's room, else its lines are about as long as each other; more of
/// them than fit under `top` (a small window): without its first ones.
#[allow(clippy::too_many_arguments)]
fn beside(pg: &Pg, p: &Painter, s: &str, name: &str, words: &[Say], size: f32, at: Pos2, [w, top]: [f32; 2], k: f32) {
    if s.is_empty() || k <= 0. {
        return;
    }
    let lh = (17. * pg.g.u).max(14.5);
    let past = lay(p, words, w, size).0.last().map_or(0., |l| l.1 + l.2).max(pg.label(name, pg.acc).width(p));
    let x = past + (36. * pg.g.u).max(18.);
    let lines = |s: &str, w: f32| pg.note(s).lh(lh).wrap(w).galley(p).rows.len();
    let (mut w, mut s, most) = ((w - x).max(60.), s, ((at.y - top - 4.) / lh + 0.27) as usize);
    while let Some((_, rest)) = s.split_once('\n').filter(|_| lines(&s.replace('\n', " "), w) > most) {
        s = rest;
    }
    let mut say = s.to_string();
    if lines(s, w) > s.lines().count().min(most) {
        say = s.replace('\n', " ");
        let n = lines(&say, w);
        w = (0..14).map(|i| w * (1. - 0.04 * i as f32)).take_while(|w| lines(&say, *w) == n).last().unwrap_or(w);
    }
    Txt { col: pg.th.ink(0.68 * k), ..pg.note(&say) }.lh(lh).wrap(w).paint(p, at + vec2(x, 0.27 * lh), Align2::LEFT_BOTTOM);
}

/// The size of words one of which asks, pressed, to be pressed again, in more words and in capitals: what those fit at
/// (`asked`), so nothing moves — but where they'd make the rest too small to read, at rest what that fits at (`rest`).
fn asks(rest: f32, asked: f32, now: bool) -> f32 {
    if now { asked } else { asked.max(rest.min(17. * crate::themes::mono_k())) } // (Blocks' letters are of that face)
}

/// What's said beside the phone's words: what it is, and after it how it's going.
fn phone_note(status: &str) -> String {
    if status.is_empty() { ONCE.into() } else { format!("{ONCE}\n{status}") }
}

/// How far the field's word stands over its foot.
fn pad(high: f32) -> f32 {
    (0.1 * high).clamp(14., 44.)
}

impl App {
    pub(super) fn spread_sync(&mut self, ui: &mut egui::Ui, c: &Cx, pg: &Pg, acts: &mut Vec<Act>) {
        let nr = c.ctx.cumulative_frame_nr();
        if self.spread.sync.frame + 1 < nr {
            self.spread.sync = State::default();
        }
        self.spread.sync.frame = nr;
        let ((lib, say, twice), (swap, status)) = (self.sync_phone(), self.swap_page());
        let others = self.sync_others();
        let joining = self.spread.sync.typing && self.sync_joining(); // (its letters stay while their library is looked for)
        let st = &mut self.spread.sync;
        st.typing &= lib.is_none() || joining;
        st.code &= lib.is_some();
        // (a code to show: the phone's while it's open, or the library's, asked for)
        let shown = match (&swap, &lib) {
            (Some(s), _) => Some((s.0.clone(), true)),
            (_, Some(l)) if st.code => Some((l.0.clone(), false)),
            _ => None,
        };
        if let Some((code, phone)) = shown.as_ref().filter(|s| s.0 != st.qr.0) {
            let qr = if *phone { self.swap_qr() } else { lib.as_ref().and_then(|l| crate::people::qr::qr(&l.1)).unwrap_or_default() };
            self.spread.sync.qr = (code.clone(), qr);
        }
        let see = See { lib, say, twice, others, joining, here: swap.map_or(String::new(), |s| s.1), status };
        let name = format!("Everywhere | {}", if see.lib.is_none() || joining { "off" } else { "on" });
        self.sync_part(ui, pg, "sync-name", smooth::key(&name), |_, _, pg| _ = pg.rise(&pg.p, &pg.label(&name, pg.th.ink), pos2(pg.g.m, pg.g.slug), Align2::LEFT_CENTER, pg.k(0)));
        self.spread_close(ui, pg, pg.th.ink);
        self.sync_part(ui, pg, "sync-face", smooth::key(&shown), |app, ui, pg| match &shown {
            Some((code, phone)) => app.sync_code(ui, pg, &see, code, *phone, acts),
            None => app.sync_stage(ui, pg, &see, acts),
        });
    }

    // a part of the page, by a clock of its own: when what it shows (`key`) changes, that goes as the new comes in
    fn sync_part(&mut self, ui: &mut egui::Ui, pg: &Pg, name: &'static str, key: u64, f: impl FnOnce(&mut App, &mut egui::Ui, &Pg)) {
        let (id, now) = (egui::Id::unique(("spread-part", name)), self.t);
        let since = ui.ctx().data_mut(|d| {
            let k = d.get_temp_mut_or(id, (key, now));
            if k.0 != key {
                *k = (key, now);
            }
            k.1
        });
        let mine = Pg { age: pg.age.min((now - since) as f32), p: pg.p.clone(), ..*pg };
        if mine.age < 0.9 {
            ui.ctx().request_repaint();
        }
        let from = smooth::mark(ui);
        f(self, ui, &mine);
        smooth::end(ui, name, key, from, smooth::Look::Own);
    }

    // a press, by its name
    fn sync_press(&mut self, id: &str, acts: &mut Vec<Act>) {
        if id == "sync-join" && self.sync_joining() {
            return;
        }
        let st = &mut self.spread.sync;
        acts.push(Act::Libsync(match id {
            "sync-on" => Do::On(None),
            "sync-scan" => Do::Scan,
            "sync-type" => return (st.typing, st.keys) = (!st.typing, !st.typing),
            "sync-join" => {
                (st.heard, st.keys, st.line.1) = (String::new(), true, self.t + 0.25); // (an answer as quick as that comes alone)
                let code = self.sync_typed().clone();
                self.spread.sync.tried = code.clone();
                Do::Join(code)
            }
            "sync-now" => Do::Now,
            "sync-code" | "sync-hide" => return st.code = !st.code,
            "sync-new" => Do::NewCode,
            "sync-off" => Do::Off,
            "sync-delete" => Do::Delete,
            "sync-show" => Do::SwapOpen(None),
            _ => Do::SwapCancel,
        }));
    }
    fn sync_pressed(&mut self, words: &[Say], got: &[Option<Response>], acts: &mut Vec<Act>) {
        for (it, _) in words.iter().zip(got).filter(|(_, r)| r.as_ref().is_some_and(|r| r.clicked())) {
            self.sync_press(&it.id, acts);
        }
    }

    // the page at rest, on, or a code being typed: the name (or the letters typed), the field under it, and beside that the
    // ways in, or the devices
    fn sync_stage(&mut self, ui: &mut egui::Ui, pg: &Pg, see: &See, acts: &mut Vec<Act>) {
        let (g, th, ctx, u, now) = (pg.g, pg.th, ui.ctx().clone(), pg.g.u, self.t);
        let (on, typing) = (see.lib.is_some() && !see.joining, self.spread.sync.typing);
        let top = g.slug + (0.053 * g.s).max(22.);
        let cap = height("Everywhere", g.r - g.m, 0.4 * g.s);
        let foot = top + cap;
        self.sync_part(ui, pg, "sync-top", typing as u64, |app, ui, pg| {
            if typing { app.sync_type(ui, pg, see, top, foot, acts) } else { poster(&pg.p, "Everywhere", pos2(g.m, foot), g.r - g.m, cap, th.ink(0.92), pg.come(0.08, 0.5)) }
        });

        // ---------- the field, run off the left edge: all of it to press, till it's on ----------
        let y0 = (foot + 0.2 * cap - 10.).round();
        let (high, half) = (g.b - y0, 0.5 * g.w);
        let r = Rect::from_min_max(pos2(0., y0), pos2(half, g.b)).translate(vec2(-half * (1. - pg.come(0., 0.55)), 0.));
        let (id, word) = if on { ("", "On") } else if typing { ("sync-join", "Join") } else { ("sync-on", "Turn on") };
        let press = (!on).then(|| ui::hit(ui, id, r, word));
        let lit = css(&ctx, egui::Id::unique("sync-field"), press.as_ref().is_some_and(|h| h.hovered()), 0.25, EASE);
        let (to, by) = if light(pg.on) < light(pg.field) { (th.a, 1.) } else { (th.bg, 0.14) }; // (its word reads better, never worse)
        pg.fill(&pg.p, r, mix(pg.field, to, by * lit), 1.);
        let ready = css(&ctx, egui::Id::unique("sync-ready"), !typing || see.joining || self.sync_typed().len() == 16, 0.35, OUT);
        self.sync_part(ui, pg, "sync-word", smooth::key(&word), |app, ui, pg| {
            let pad = pad(high);
            let (x, end) = (r.left() + g.m, r.right() - pad);
            let (w, cap) = boxed(word, (end - x) * if on { 0.42 } else { 1. }, 0.72 * high); // (on: room for what turns it off, however wide a theme's letters)
            poster(&pg.p, word, pos2(x, g.b - pad), w, cap, fade(pg.on, 0.4 + 0.6 * ready), pg.come(0.12, 0.5));
            if !on {
                return;
            }
            let x = x + w + (48. * u).max(24.);
            let words = [twice(see.twice == 2, "sync-off", "Turn off", "Tap again to stop here"), twice(see.twice == 3, "sync-delete", "Delete everywhere", "Tap again: off everywhere")];
            let most = (56. * u).max(28.);
            let at = |s: &str, on: bool| most.min((end - x) / ems(&pg.p, s, on));
            let (rest, asked) = (at("Delete everywhere", false), at("Tap again: off everywhere", true));
            let lh = 1.24 * asks(rest, asked, false);
            for (i, it) in words.iter().enumerate() {
                let size = asks(rest, asked, it.on);
                let y = g.b - pad - (1.5 - i as f32) * lh - 0.3 * size;
                let it = std::slice::from_ref(it);
                let got = ringed(ui, pg.on, |ui| run(ui, pg, &pg.p, "sync-off", it, pos2(x, y), 1., size, lh, pg.on, 1 + i, Rect::EVERYTHING, now));
                app.sync_pressed(it, &got, acts);
            }
        });
        let r = Rect::from_min_max(pos2(half + (64. * u).max(26.), y0), pos2(g.r, g.b));
        let n = see.others.as_ref().map_or(0, Vec::len);
        self.sync_part(ui, pg, "sync-side", smooth::key(&(on, n)), |app, ui, pg| if on { app.sync_devices(ui, pg, see, r, acts) } else { app.sync_ways(ui, pg, see, r, acts) });
        if press.is_some_and(|h| h.clicked()) {
            self.sync_press(id, acts);
        }
    }

    // off: what it is, and the ways in, a third of the height each
    fn sync_ways(&mut self, ui: &mut egui::Ui, pg: &Pg, see: &See, r: Rect, acts: &mut Vec<Act>) {
        let (p, u, th) = (&pg.p, pg.g.u, pg.th);
        let typing = self.spread.sync.typing;
        let (row, head) = (r.height() / 3., Part::head(u));
        let ways = [Say::new("sync-scan", "Scan a code", false), Say::new("sync-type", "Type its code", false)];
        let most = (62. * u).max(28.).min((row - head) / 1.12);
        let size = fit(p, &ways, 0.62 * r.width(), most, 1, 14.);
        // (the words' foot is the field's word's, where the rows are high enough)
        let lh = (2. * (row - head - pad(r.height()) - 0.3 * size)).clamp(1.06 * size, row - head);
        p.hline(r.left()..=r.left() + r.width() * pg.k(1), r.top(), Stroke::new(1., th.ink(0.16)));
        let s = two(p, WHAT, r.width(), (0.37 * row).min(0.86 * size));
        for (i, l) in WHAT.iter().enumerate() {
            stand(pg, p, &ital(l, s, th.ink), r.left(), r.top() + 0.5 * row + (1.08 * i as f32 - 0.31) * s, pg.k(1 + i));
        }
        let [scan, own] = ways;
        let told = phone_note(&see.status);
        let parts = [
            (Part { name: "Another device is on already?", words: vec![scan, Say { on: typing, ..own }], note: "" }, if typing { "" } else { &see.say }),
            (Part { name: "Once, with your phone", words: vec![Say::new("sync-show", "Show the QR code", false)], note: "" }, told.as_str()),
        ];
        for (i, (part, note)) in parts.iter().enumerate() {
            let at = pos2(r.left(), r.top() + (i + 1) as f32 * row);
            let (got, _) = part.draw(ui, pg, p, at, r.width(), size, lh, 3 + 2 * i, Rect::EVERYTHING, self.t);
            beside(pg, p, note, part.name, &part.words, size, pos2(r.left(), at.y + head + 0.5 * lh + 0.3 * size), [r.width(), at.y], pg.k(5 + 2 * i));
            self.sync_pressed(&part.words, &got, acts);
        }
    }

    // on: the devices, this one first — more than there's room for go by under it —, then the library's code, and the phone
    fn sync_devices(&mut self, ui: &mut egui::Ui, pg: &Pg, see: &See, r: Rect, acts: &mut Vec<Act>) {
        let (ctx, u, th) = (ui.ctx().clone(), pg.g.u, pg.th);
        let head = Part::head(u);
        let mut names = vec![("This computer", see.lib.as_ref().map_or(String::new(), |l| l.2.clone()))];
        names.extend(see.others.iter().flatten().map(|(secs, ago)| {
            let m = (secs / 60.).round();
            // (told by what was listened to on it, kept for good: one that has gone since is among them)
            ("Synced before", if m < 1. { "Nothing played there yet".into() } else { format!("Last played {ago} | {} in all", if m < 60. { format!("{m} min") } else { format!("{} h", (m / 60.).round()) }) })
        }));
        let (size, dev, part) = rows(r.height(), head, names.len(), (62. * u).max(28.));
        let own = |sure: bool| vec![Say::new("sync-code", "Show the code", false), twice(sure, "sync-new", "New code", "Tap again: the old code stops")];
        let at = |sure: bool| fit(&pg.p, &own(sure), r.width(), size, 1, 12.);
        let small = asks(at(false), at(true), see.twice == 1);
        let size = size.min(1.5 * asks(at(false), at(true), false));
        let list = Rect::from_min_max(pos2(r.left() - 20., r.top()), pos2(r.right() + 12., r.bottom() - 2. * part));
        let most = (names.len() as f32 * dev - list.height()).max(0.).floor();
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|a| list.contains(a)) {
            self.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.scroll = self.scroll.clamp(0., most);
        let x = r.left() + ems(&pg.p, "Synced before", false).max(ems(&pg.p, "This computer", false)) * size + (36. * u).max(18.);
        let mut dy = 0.;
        for (i, (name, note)) in names.iter().enumerate() {
            let row = Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * dev - self.scroll), vec2(r.width(), dev));
            let (seen, k) = (shows(row, list), pg.k(i + 1));
            let mut p = pg.p.clone();
            p.multiply_opacity(seen);
            let foot = row.center().y + 0.3 * size;
            let (mid, mut end) = (foot - 0.2 * size, r.right());
            if i == 0 {
                let keys = ui::keys_at(&ctx);
                if self.spread_word(ui, pg, &p, "sync-now", "Sync now", pos2(end, mid), k, list) {
                    self.sync_press("sync-now", acts);
                }
                if ui::keys_came(&ctx, keys) {
                    dy = ui::into_view(row, list);
                }
                end -= pg.label("Sync now", th.ink).width(&p) + (24. * u).max(16.);
            }
            if seen <= 0. {
                continue;
            }
            p.hline(r.left()..=r.left() + r.width() * k, row.top(), Stroke::new(1., th.ink(0.16)));
            stand(pg, &p, &ital(name, size, th.ink), r.left(), foot, k);
            pg.rise(&p, &pg.note(note).lh((17. * u).max(14.5)).wrap(end - x), pos2(x, mid), Align2::LEFT_CENTER, k);
        }
        self.scroll = (self.scroll + dy).clamp(0., most);
        if most > 0. {
            let h = list.height();
            let len = (h * h / (h + most)).max(16.);
            let y = list.top() + (h - len) * (self.scroll / most);
            pg.p.vline(pg.g.w - 4., y..=y + len, Stroke::new(2., th.ink(0.45 * pg.k(6))));
        }

        // ---------- the library's code, and once with the phone ----------
        let (once, told) = ([Say::new("sync-show", "Show the QR code", false)], phone_note(&see.status));
        let parts = [("On your other devices", own(see.twice == 1), ""), ("Once, with your phone", once.into(), told.as_str())];
        for (i, (name, words, note)) in parts.into_iter().enumerate() {
            let top = list.bottom() + i as f32 * part;
            let n = names.len() + 1 + i;
            let it = Part { name, words, note: "" };
            let (got, _) = it.draw(ui, pg, &pg.p, pos2(r.left(), top), r.width(), small, part - head, n, Rect::EVERYTHING, self.t);
            beside(pg, &pg.p, note, it.name, &it.words, small, pos2(r.left(), top + head + 0.5 * (part - head) + 0.3 * small), [r.width(), top], pg.k(n + 2));
            self.sync_pressed(&it.words, &got, acts);
        }
    }

    // another device's code typed in the name's place: sixteen letters as big as a code's own, faint where there's none yet
    fn sync_type(&mut self, ui: &mut egui::Ui, pg: &Pg, see: &See, top: f32, foot: f32, acts: &mut Vec<Act>) {
        let (g, p, th, ctx, now) = (pg.g, &pg.p, pg.th, ui.ctx().clone(), self.t);
        let w = g.r - g.m;
        let cap = height("ABCD-EFGH-JKMN-PQRS", w, 0.22 * g.s);
        let (lefts, a) = cells(w);
        // (what it says over them: where the code is, or what comes of the one tried)
        let st = &mut self.spread.sync;
        let line = match &see.lib {
            Some(_) if now < st.line.1 => {
                ctx.request_repaint();
                st.line.0.as_str()
            }
            Some(l) => &l.2,
            None if see.say.is_empty() || see.say == st.heard => TYPE,
            None => &see.say,
        }
        .to_string();
        st.line.0.clone_from(&line);
        let size = two(p, [TYPE, &line], w, (0.42 * (foot - cap - top)).min((62. * g.u).max(28.)));
        self.sync_part(ui, pg, "sync-line", smooth::key(&line), |_, _, pg| stand(pg, &pg.p, &ital(&line, size, th.ink), g.m, top + 0.72 * size, pg.k(1)));

        // ---------- the keys go to a line of egui's own, not seen: typing, pasting, the arrows ----------
        let id = egui::Id::unique("sync-letters");
        let caret = || TextEditState::load(&ctx, id).and_then(|s| s.cursor.char_range()).map_or(16, |c| c.primary.index.0);
        let put = |i: usize| {
            let mut s = TextEditState::load(&ctx, id).unwrap_or_default();
            s.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(i))));
            s.store(&ctx, id);
        };
        let mut typed = std::mem::take(self.sync_typed());
        if see.lib.is_none() && typed.is_empty() && !self.spread.sync.tried.is_empty() {
            typed = std::mem::take(&mut self.spread.sync.tried);
            put(typed.len());
        }
        let area = Rect::from_min_max(pos2(g.m - 20., foot - cap), pos2(g.r + 20., foot));
        if !see.joining && std::mem::take(&mut self.spread.sync.keys) {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let hr = ui.interact(area, egui::Id::unique("sync-cells"), Sense::CLICK);
        if hr.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Text);
        }
        if let Some(q) = hr.interact_pointer_pos().filter(|_| hr.clicked()) {
            put(lefts.iter().filter(|l| g.m + **l + 0.5 * a < q.x).count().min(typed.len()));
            self.spread.sync.keys = true; // (the next frame: a press off the line has just taken them from it)
            ctx.request_repaint();
        }
        if !see.joining {
            let re = ui
                .scope(|ui| {
                    ui.set_clip_rect(Rect::NOTHING);
                    ui.put(area, egui::TextEdit::singleline(&mut typed).id(id))
                })
                .inner;
            if re.changed() {
                let (s, i) = only(&typed, caret());
                typed = s;
                put(i);
                self.spread.sync.heard = see.say.clone();
            }
            if ctx.memory(|m| m.has_focus(id)) {
                ui::keys_note(&ctx, &re, "The library code");
                let i = caret().min(typed.len());
                let x = if i < 16 { g.m + lefts[i] - 0.07 * a } else { g.r + 0.07 * a };
                let x = css_to(&ctx, id.with("x"), x, 0.15, OUT, now).round();
                p.rect_filled(Rect::from_min_max(pos2(x - 1.5, foot - cap * pg.come(0.08, 0.5)), pos2(x + 1.5, foot)), 0., pg.acc);
            }
            if re.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                *self.sync_typed() = typed.clone();
                self.sync_press("sync-join", acts);
            }
        }

        // ---------- the letters ----------
        let there: Vec<char> = match &see.lib {
            Some(l) => l.0.chars().filter(|c| *c != '-').collect(),
            None => typed.chars().collect(),
        };
        *self.sync_typed() = typed;
        let none = wide("X", cap).min(a);
        for (i, left) in lefts.iter().enumerate() {
            let to = there.get(i).copied().unwrap_or_default();
            let cell = &mut self.spread.sync.cells[i];
            if cell.0 != to {
                *cell = (to, now);
            }
            let k = if crate::cursor::motion() { bez(OUT, ((now - cell.1) / 0.3).clamp(0., 1.) as f32) } else { 1. };
            if k < 1. {
                ctx.request_repaint();
            }
            let up = pg.come(0.08 + 0.012 * i as f32, 0.5);
            let x = g.m + left;
            poster(p, "X", pos2(x + 0.5 * (a - none), foot), none, cap, th.ink(0.2 * if to == '\0' { k } else { 1. - k }), up);
            if to != '\0' {
                let say = to.to_string();
                let lw = (1.12 * wide(&say, cap)).min(a); // (a narrow one a little wider: evener gaps)
                poster(p, &say, pos2(x + 0.5 * (a - lw), foot), lw, cap, th.ink(0.92), up * k);
            }
            if i % 4 == 3 && i < 15 {
                // (the dash after every four)
                let k = css(&ctx, id.with(i), there.len() > i, 0.3, OUT);
                let mid = pos2(g.m + 0.5 * (left + a + lefts[i + 1]), foot - 0.45 * cap);
                p.rect_filled(Rect::from_center_size(mid, vec2(0.46 * a, 0.12 * cap)), 0., th.ink((0.2 + 0.72 * k) * up));
            }
        }
    }

    // a code asked for (`phone`: the one to swap with a phone by): itself in letters in the name's place, and as a square to
    // scan on a field of ink run off the right edge; beside it how it's used, and at the foot what can be done with it
    fn sync_code(&mut self, ui: &mut egui::Ui, pg: &Pg, see: &See, code: &str, phone: bool, acts: &mut Vec<Act>) {
        let (g, p, th, u) = (pg.g, &pg.p, pg.th, pg.g.u);
        let w = g.r - g.m;
        let cap = height(code, w, 0.22 * g.s);
        let foot = g.slug + (0.053 * g.s).max(22.) + cap;
        poster(p, code, pos2(g.m, foot), w, cap, th.ink(0.92), pg.come(0.08, 0.5));
        let y0 = (foot + (0.043 * g.s).max(18.)).round();
        let side = g.b - y0;
        // (dark on light in every mood)
        let (pale, dark) = if light(th.ink) > light(th.bg) { (th.ink, th.bg) } else { (th.bg, th.ink) };
        let (pale, dark) = if contrast(pale, dark) < 7. { (Color32::WHITE, Color32::BLACK) } else { (pale, dark) };
        let r = Rect::from_min_max(pos2(g.w - side, y0), pos2(g.w, g.b)).translate(vec2((side * (1. - pg.come(0., 0.55))).round(), 0.));
        p.rect_filled(r, 0., pale);
        crate::people::draw::code_on(p, r, &self.spread.sync.qr.1, dark);

        let w = g.w - side - (64. * u).max(26.) - g.m;
        p.hline(g.m..=g.m + w * pg.k(1), y0, Stroke::new(1., th.ink(0.16)));
        let name = if phone { "Once, with your phone" } else { "On your other devices" };
        pg.rise(p, &pg.label(name, pg.acc), pos2(g.m, y0 + (24. * u).max(17.)), Align2::LEFT_CENTER, pg.k(1));
        let (words, note) = if phone {
            (vec![Say::new("sync-cancel", "Cancel", false)], see.status.as_str())
        } else {
            (vec![twice(see.twice == 1, "sync-new", "New code", "Tap again: the old code stops"), Say::new("sync-hide", "Hide the code", false)], see.lib.as_ref().map_or("", |l| &l.2))
        };
        let size = fit(p, &words, w, (62. * u).max(28.), 1, 14.);
        let last = g.b - 0.32 * size; // (their foot)
        let notes = if phone { format!("Same Wi-Fi on both.{}\n{}", crate::sync::FIRE, see.here) } else { String::new() };
        let notes = pg.note(&notes).lh((19. * u).max(15.)).wrap(w);
        let nh = if phone { notes.galley(p).size().y } else { 0. };
        // how it's used, as large as there's room for
        let how = if phone { ["On your phone: Settings › Sync,", "then scan or type this."] } else { ["Settings › Sync,", "then scan or type this."] };
        let y = y0 + Part::head(u);
        let s = two(p, how, w, ((last - size - nh - y) / 2.5).min((120. * u).max(48.)));
        for (i, l) in how.iter().enumerate() {
            stand(pg, p, &ital(l, s, th.ink), g.m, y + (0.86 + 1.04 * i as f32) * s, pg.k(2 + i));
        }
        if phone {
            Txt { col: th.ink(0.68 * pg.k(4)), ..notes }.paint(p, pos2(g.m, y + 2.28 * s), Align2::LEFT_TOP);
        }
        let got = run(ui, pg, p, "sync-code", &words, pos2(g.m, last - 0.3 * size - 0.6 * size), w, size, 1.2 * size, th.ink, 5, Rect::EVERYTHING, self.t);
        beside(pg, p, note, "", &words, size, pos2(g.m, last), [w, 0.], pg.k(7));
        self.sync_pressed(&words, &got, acts);
    }
}

// (one of the three pressed twice: the first press asks, and stands up as what's on does)
fn twice(sure: bool, id: &str, say: &'static str, ask: &'static str) -> Say<'static> {
    Say::new(id, if sure { ask } else { say }, sure)
}

#[cfg(test)]
mod tests {
    use super::*;

    // the rows fill their height while the devices fit, and go on past it at a size to read when they don't; a code's
    // letters end where the line does, a dash's room after every four; what's typed or pasted is only a code's own
    #[test]
    fn rows_letters_and_what_is_typed() {
        for (h, head) in [(156., 28.), (174., 28.), (204., 28.), (371., 40.), (511., 53.)] {
            for n in 1..12 {
                let (size, dev, part) = rows(h, head, n, 62.);
                let all = n as f32 * dev + 2. * part;
                let whole = (h - 2. * part) / dev; // (of those scrolled to, none is half in view)
                assert!(size >= 16. && dev >= 1.2 * size && part >= head + size, "{h} {n}: {size} {dev} {part}");
                assert!((all - h).abs() < 0.6 || all > h && (whole - whole.round()).abs() < 0.01 && whole > 0.9, "{h} {n}: {size} {dev} {part}");
            }
        }
        let (l, a) = cells(1808.);
        assert!((l[15] + a - 1808.).abs() < 0.5 && l[4] - l[3] > 1.6 * (l[3] - l[2]), "{l:?} {a}");
        assert_eq!(only("abcd-efgh-jkmn-pqrs", 19), ("ABCDEFGHJKMNPQRS".into(), 16));
        assert_eq!(only("ab-", 3), ("AB".into(), 2));
    }
}
