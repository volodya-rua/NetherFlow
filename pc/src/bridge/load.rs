// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What a list loading shows (the page's loadOf, prepBox and cardLoad — "a big playlist: every cover got, a loader showing
// how far", the user's wish): being read (its link read page by page), the rest of it on its way (the service stopped
// sending: read again by itself), or its songs' covers being got (bridge_prep: one every 5 s, Liked songs' too). At the
// top of its page: its progress round a glowing ring, a spark running round it, what it's doing and what's left — done,
// the ring full, said, and gone. Its card in the Library: a glowing bar over its picture, how far in its line.
use super::{miss_of, pending, prep_gap, LIKED};
use crate::screen::Cx;
use crate::ui::{fade, mix, txt, Fam, Th};
use crate::{App, View};
use eframe::egui::{self, epaint::RectShape, pos2, vec2, Color32, Mesh, Pos2, Rect, Shape, Stroke, StrokeKind};
use std::f32::consts::{PI, TAU};

/// What a list is doing now (the page's loadOf).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Load {
    /// Its link being read: its songs so far.
    Read(usize),
    /// The service stopped sending the rest of it, read again by itself soon: its songs so far.
    Rest(usize),
    /// Its covers being got: those in (or that Apple hasn't), those still to get, all its songs.
    Prep(usize, usize, usize),
}

/// The loader on the list open: whose, what it was doing last, when that ended (0: not yet), when it was last drawn, and
/// what it said (the tests' log).
pub(super) struct Loader {
    id: String,
    load: Load,
    done: f64,
    drawn: f64,
    said: String,
}

// a list's id (its record's: Liked songs' is LIKED), from its page
fn list_id(v: &View) -> Option<&str> {
    match v {
        View::Liked => Some(LIKED),
        View::Playlist(id) => Some(id),
        _ => None,
    }
}

// how long the covers left take, as the page says it (prepLeftSaid)
fn left_said(left: usize) -> String {
    let s = left as f64 * prep_gap();
    if s < 60. {
        "under a minute left".into()
    } else if s < 3600. {
        format!("about {} min left", (s / 60.).round())
    } else {
        format!("about {} h {} min left", (s / 3600.).floor(), (s % 3600. / 60.).round())
    }
}

// CSS's ease-in-out, near enough
fn smooth(k: f32) -> f32 {
    let k = k.clamp(0., 1.);
    k * k * (3. - 2. * k)
}

// an arc round `c` (radius r, w wide, round ends) from `from` to `to` turns, clockwise from the top; `col` its colour at
// each place
fn arc(p: &egui::Painter, c: Pos2, r: f32, from: f32, to: f32, w: f32, col: &dyn Fn(Pos2) -> Color32) {
    let dir = |turns: f32| {
        let a = turns * TAU - TAU / 4.;
        vec2(a.cos(), a.sin())
    };
    let n = ((to - from) * 120.).ceil().max(1.) as u32;
    let mut m = Mesh::default();
    for i in 0..=n {
        let d = dir(from + (to - from) * i as f32 / n as f32);
        for q in [c + d * (r - w / 2.), c + d * (r + w / 2.)] {
            m.colored_vertex(q, col(q));
        }
        if i > 0 {
            let j = 2 * i;
            m.add_triangle(j - 2, j - 1, j);
            m.add_triangle(j - 1, j + 1, j);
        }
    }
    // (its round ends: a half disc on each, outward along it)
    for (turns, way) in [(from, -1.), (to, 1.)] {
        let d = dir(turns);
        let (mid, along) = (c + d * r, vec2(-d.y, d.x) * way);
        let o = m.vertices.len() as u32;
        m.colored_vertex(mid, col(mid));
        for s in 0..=8 {
            let a = s as f32 / 8. * PI;
            let q = mid + (-d * a.cos() + along * a.sin()) * (w / 2.);
            m.colored_vertex(q, col(q));
            if s > 0 {
                m.add_triangle(o, o + s, o + s + 1);
            }
        }
    }
    p.add(Shape::mesh(m));
}

// a box with round corners filled with colours that change across it (`col` of a place: the page's gradients in a box
// with overflow: hidden) — a mesh from its middle out to its edge, in rings
fn fill_in(p: &egui::Painter, r: Rect, rad: f32, col: &dyn Fn(Pos2) -> Color32) {
    let rad = rad.min(r.width() / 2.).min(r.height() / 2.);
    let corners = [(r.right_bottom() + vec2(-rad, -rad), 0.), (r.left_bottom() + vec2(rad, -rad), 0.25), (r.left_top() + vec2(rad, rad), 0.5), (r.right_top() + vec2(-rad, rad), 0.75)];
    let at = |(c, a): (Pos2, f32), s: f32| c + vec2(((a + s) * TAU).cos(), ((a + s) * TAU).sin()) * rad;
    let mut edge: Vec<Pos2> = Vec::new();
    for (i, &corner) in corners.iter().enumerate() {
        edge.extend((0..=8).map(|s| at(corner, s as f32 / 32.)));
        // (and along the side to the next corner, every 24 px: the colours change along it)
        let (from, to) = (at(corner, 0.25), at(corners[(i + 1) % 4], 0.));
        let k = ((to - from).length() / 24.).ceil().max(1.) as usize;
        edge.extend((1..k).map(|s| from + (to - from) * (s as f32 / k as f32)));
    }
    const RINGS: u32 = 16;
    let (mid, n) = (r.center(), edge.len() as u32);
    let mut m = Mesh::default();
    m.colored_vertex(mid, col(mid));
    for k in 1..=RINGS {
        for e in &edge {
            let q = mid + (*e - mid) * (k as f32 / RINGS as f32);
            m.colored_vertex(q, col(q));
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(0, 1 + i, 1 + j);
        for k in 1..RINGS {
            let (a, b) = (1 + (k - 1) * n, 1 + k * n);
            m.add_triangle(a + i, b + i, b + j);
            m.add_triangle(a + i, b + j, a + j);
        }
    }
    p.add(Shape::mesh(m));
}

impl App {
    /// What a list is doing now (its id; Liked songs: LIKED). None: nothing.
    // ponytail: counted afresh each frame it's drawn, not once a second as the page's prepTick — a quick walk of the list
    pub(super) fn load_of(&self, id: &str) -> Option<Load> {
        let (_, songs) = self.prep_list(id)?;
        let rec = self.bridge.kept.get(id);
        if id != LIKED && self.bridge.runs.values().any(|r| r.p.as_deref() == Some(id)) {
            return Some(Load::Read(songs.len()));
        }
        if rec.is_some_and(|r| r["cut"] == true) {
            return Some(Load::Rest(songs.len()));
        }
        let miss = miss_of(rec.map(|r| &r["prep"]).filter(|p| p.is_object())?);
        let left = songs.iter().filter(|t| self.prep_waits(t, &miss)).count();
        Some(Load::Prep(songs.len() - left, left, songs.len()))
    }

    // the loader's words, the page's: the number in its ring, its title, the line under it (done: what it was doing ended)
    fn load_words(&self, id: &str, l: Load, done: bool) -> (String, &'static str, String) {
        let g = crate::eq::grouped;
        if done {
            let (_, songs) = self.prep_list(id).unwrap_or_default();
            let (prep, bare) = (matches!(l, Load::Prep(..)), songs.iter().filter(|t| pending(t) && t.art.is_empty()).count());
            let get = if prep && bare > 0 { format!(" | {} {} cover when played", g(bare), if bare == 1 { "gets its" } else { "get their" }) } else { String::new() };
            return ("100%".into(), if prep { "Every cover in" } else { "All of it is in" }, format!("{} song{}, ready to play{get}", g(songs.len()), if songs.len() == 1 { "" } else { "s" }));
        }
        match l {
            Load::Prep(d, left, all) => {
                let paused = crate::net::apple_rest() > 0. || self.bridge.prep_fails > 0 && self.t < self.bridge.prep_at; // (Apple asking for a pause, or not answering)
                let how = if paused { "Apple asked for a pause: going on in a few minutes".to_string() } else { format!("{} | it plays meanwhile", left_said(left)) };
                (format!("{}%", (d * 100).checked_div(all).unwrap_or(0)), "Getting every cover", format!("{} of {} | {how}", g(d), g(all)))
            }
            Load::Read(n) => (g(n), "Reading the playlist", format!("{} song{} in so far | they play as they come in", g(n), if n == 1 { "" } else { "s" })),
            Load::Rest(n) => (g(n), "The rest of it is on its way", "The service paused: the rest comes by itself".into()),
        }
    }

    /// At the top of a list's page while it loads (the page's prepBox, laid out as its .prep): drawn at `y` in the list;
    /// its height with its margins (0: none).
    pub fn bridge_loader(&mut self, c: &Cx, pl: &egui::Painter, list: Rect, y: f32, inner: f32, view: &View) -> f32 {
        let Some(id) = list_id(view).map(str::to_string) else { return 0. };
        let t = self.t;
        // (what it was doing ended while it was in sight: the ring full and said, then gone — the page's .prep.done)
        let was = self.bridge.loader.take().filter(|l| l.id == id && t - l.drawn < 0.5);
        let (load, done) = match (self.load_of(&id), was) {
            (Some(l), _) => (l, 0.),
            (None, Some(w)) if w.done == 0. || t - w.done < 3.6 => (w.load, if w.done > 0. { w.done } else { t }),
            _ => return 0.,
        };
        let (pct, title, sub) = self.load_words(&id, load, done > 0.);
        let turning = done == 0. && !matches!(load, Load::Prep(..)); // (being read: the ring itself hidden, the spark quicker)
        let (th, ctx) = (c.th, &c.ctx);
        // its words beside the ring: the title (italic, 3 % of the window: 20 to 26 px), the line under it 5 px below
        // (capitals, 9.5 px), wrapped in what's left of the box; the box as tall as they need, 86 px at least
        let bw = (inner - 24.).max(180.);
        let tw = (bw - 14. - 86. - 20. - 20.).max(40.);
        let fs = (0.03 * c.w).clamp(20., 26.);
        let tg = txt(title, fs, Fam::SerifI, th.ink).lh(1.1 * fs).wrap(tw).galley(pl);
        let sg = txt(&sub, 9.5, Fam::Mono, th.ink(0.6)).ls(0.1).up().lh(15.2).wrap(tw).galley(pl);
        let text_h = tg.size().y + 5. + sg.size().y;
        let bh = 28. + text_h.max(86.);
        // (done: 2.6 s later it fades and rises 6 px, in 0.8 s)
        let k = smooth(if done > 0. { ((t - done - 2.6) / 0.8) as f32 } else { 0. });
        let b = Rect::from_min_size(pos2(list.left() + 12., y + 8. - 6. * k), vec2(bw, bh));
        let mut p = pl.clone();
        p.multiply_opacity(1. - k);

        // the box: a soft glow under it, the page's colour at 55 %, the accent glowing in from its left (to 62 % of an
        // ellipse 130 % × 160 % of it), a soft light drifting across it and back (7 s each way; still when Windows'
        // animations are off), a line round it in the accent; a piece of glass with Glass on
        p.add(RectShape::filled(b.translate(vec2(0., 10.)), 20., fade(th.a, 0.1)).with_blur_width(40.));
        let glass = crate::themes::look::piece(&p, b, 20., fade(th.a, 0.12), 0., 1.);
        if !glass {
            p.rect_filled(b, 20., fade(th.bg, 0.55));
        }
        let (gc, gr) = (b.left_center(), vec2(1.3 * 0.62 * b.width(), 1.6 * 0.62 * b.height()));
        fill_in(&p, b, 20., &|q| fade(th.a, 0.18 * (1. - ((q - gc) / gr).length()).max(0.)));
        let u = if crate::cursor::motion() { ((t / 7.) % 2.) as f32 } else { 0. };
        let u = smooth(if u > 1. { 2. - u } else { u });
        let (lc, lr) = (pos2(b.left() - 0.075 * b.width() + 1.125 * b.width() * u, b.center().y), vec2(0.225 * b.width(), 1.1 * b.height()));
        fill_in(&p, b, 20., &|q| fade(th.b, 0.16 * (1. - ((q - lc) / lr).length()).max(0.)));
        if !glass {
            p.rect_stroke(b, 20., Stroke::new(1., fade(th.a, 0.24)), StrokeKind::Inside);
        }

        // the ring (the page's .prep-dial: 86 px, its circle r 52 and line 6 in a box of 120): the line behind; how far,
        // from the top, glowing — the accent at its lower left to the second colour at its upper right (its SVG turned
        // a quarter back), eased there in 0.9 s; a spark running round it (2.6 s a turn; being read, a longer one in
        // 1.3 s, the ring hidden), gone when it's done
        let dc = pos2(b.left() + 14. + 43., b.center().y);
        let (r, lw, sw) = (52. / 120. * 86., 6. / 120. * 86., 4. / 120. * 86.);
        p.circle_stroke(dc, r, Stroke::new(lw, th.ink(0.09)));
        let to = match load {
            _ if done > 0. => 1.,
            Load::Prep(d, _, all) => d as f32 / all.max(1) as f32,
            _ => 0.,
        };
        let f = crate::screen::css_to(&ctx, egui::Id::unique(("prep-ring", &id)), to, 0.9, (0.2, 0.8, 0.2, 1.), ctx.input(|i| i.time)); // (.pr-fill: .9 s, cubic-bezier(.2, .8, .2, 1))
        let shown = ctx.animate_bool_with_time(egui::Id::unique(("prep-fill", &id)), !turning, crate::cursor::secs(0.4));
        if f > 0.001 && shown > 0. {
            let lo = pos2(dc.x - r, dc.y + r);
            for (more, a) in [(22., 0.05), (12., 0.1), (5., 0.24)] {
                arc(&p, dc, r, 0., f, lw + more, &|_| fade(th.a, a * shown));
            }
            arc(&p, dc, r, 0., f, lw, &|q| fade(mix(th.a, th.b, (q.x - lo.x + lo.y - q.y) / (4. * r)), shown));
        }
        let spark = ctx.animate_bool_with_time(egui::Id::unique(("prep-spark", &id)), done == 0., crate::cursor::secs(0.4));
        if spark > 0. {
            let at = if crate::cursor::motion() { (t / if turning { 1.3 } else { 2.6 }).fract() as f32 } else { 0. };
            let len = if turning { 0.22 } else { 0.07 };
            for (more, a) in [(10., 0.1), (5., 0.22)] {
                arc(&p, dc, r, at, at + len, sw + more, &|_| fade(th.b, a * spark));
            }
            arc(&p, dc, r, at, at + len, sw, &|_| fade(th.b, spark));
        }
        // its number, in the poster face, glowing (text-shadow 0 0 18px, the accent at 70 %)
        let pg = txt(&pct, 21., Fam::Poster, th.ink).ls(0.02).galley(&p);
        let at = dc - pg.size() / 2.;
        for j in 0..12 {
            let a = j as f32 * TAU / 12.;
            for (rr, al) in [(3., 0.06), (8., 0.035)] {
                p.galley_with_override_text_color(at + vec2(a.cos(), a.sin()) * rr, pg.clone(), fade(th.a, 0.7 * al));
            }
        }
        p.galley(at, pg, th.ink);
        let (tx, ty, title_h) = (dc.x + 43. + 20., b.center().y - text_h / 2., tg.size().y);
        p.galley(pos2(tx, ty), tg, th.ink);
        p.galley(pos2(tx, ty + title_h + 5.), sg, th.ink(0.6));

        self.bridge.loader = Some(Loader { id, load, done, drawn: t, said: format!("{title} | {sub} | {pct}") });
        if crate::cursor::motion() || done > 0. {
            ctx.request_repaint(); // (its spark and its light go round; done, it fades)
        }
        8. + bh + 6.
    }

    /// A list's card in the Library while it loads (the page's cardLoad): the end of its line — " · 42% of covers",
    /// " · reading…", " · the rest on its way".
    pub fn bridge_card(&self, v: &View) -> String {
        match list_id(v).and_then(|id| self.load_of(id)) {
            Some(Load::Prep(d, _, all)) => format!(" | {}% of covers", (d * 100).checked_div(all).unwrap_or(0)),
            Some(Load::Read(_)) => " | reading…".into(),
            Some(Load::Rest(_)) => " | the rest on its way".into(),
            None => String::new(),
        }
    }

    /// Its card's bar (the page's .lc-bar): over its picture's top, 8 px in, 3 px high — how far its covers have got, in
    /// the mood's two colours, eased there in 0.9 s; while it's read, a third of it sweeping along (1.5 s).
    pub fn bridge_bar(&self, p: &egui::Painter, th: &Th, pic: Rect, act: &crate::Act) {
        let crate::Act::Open(v) = act else { return };
        let Some((id, l)) = list_id(v).and_then(|id| Some((id, self.load_of(id)?))) else { return };
        let bar = Rect::from_min_max(pic.min + vec2(8., 8.), pos2(pic.right() - 8., pic.top() + 11.));
        p.rect_filled(bar, 1.5, fade(th.bg, 0.6));
        p.rect_stroke(bar, 1.5, Stroke::new(1., th.ink(0.1)), StrokeKind::Outside);
        let (x0, x1) = match l {
            Load::Prep(d, _, all) => (0., crate::screen::css_to(p.ctx(), egui::Id::unique(("lc-bar", id)), d as f32 / all.max(1) as f32, 0.9, crate::island::EASE, p.ctx().input(|i| i.time))), // (.lc-bar: .9 s, CSS's ease)
            _ => {
                let s = if crate::cursor::motion() { -1. + 4. * smooth((self.t / 1.5).fract() as f32) } else { 0. };
                if crate::cursor::motion() {
                    p.ctx().request_repaint();
                }
                (0.34 * s, 0.34 * (s + 1.))
            }
        };
        let fill = Rect::from_min_max(pos2(bar.left() + x0 * bar.width(), bar.top()), pos2(bar.left() + x1 * bar.width(), bar.bottom()));
        if fill.width() > 0.5 {
            fill_in(&p.with_clip_rect(bar.intersect(p.clip_rect())), fill, 1.5, &|q| mix(th.a, th.b, (q.x - fill.left()) / fill.width()));
        }
    }

    /// Its lines in the tests' log: each list's covers being got, how far; the loader on the list open, its words.
    pub(super) fn load_log(&self) -> Vec<String> {
        let mut out: Vec<String> = (self.bridge.kept.iter().filter(|r| r.1["prep"].is_object()))
            .filter_map(|(id, _)| match self.load_of(id)? {
                Load::Prep(d, left, all) => Some(format!("   prep {} | {d} of {all} | left {left}", self.prep_list(id)?.0)),
                _ => None,
            })
            .collect();
        out.extend(self.bridge.loader.as_ref().filter(|l| self.t - l.drawn < 0.5).map(|l| format!("   loader {}", l.said)));
        out
    }
}
