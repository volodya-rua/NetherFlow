// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Settings › Lyrics animation: the page's other looks of the line being sung (index.html: LANIMS, the CSS's "lyrics
// animations", LA_HOOKS, lensFocus, fishLay, layoutLyricShape / turnLyricShape / PLACE), each drawn as the page draws
// it; Classic stays the stage's own (stage.rs). Here: the table, what's kept from frame to frame, and the kit the looks
// share — a line's words in one mesh (turned, tilted, mirrored or deep in space, an edge of colour sweeping across
// them), the CSS's 3D transforms and transitions, the rows fitText lays a line out in. The looks themselves: easy.rs
// (the easy to read ones, Wave, Shatter, Tunnel and Cube), shape.rs (those whose letters are placed one by one) and
// smear.rs (Smear: a few words at a time, smearing in and out).
mod easy;
mod echo;
mod emoji;
mod glitch;
mod scroll;
mod shape;
mod smear;
pub mod soul;
mod stretch;

use super::stage::{bez, caps, fit, lk, spare, Stage};
use super::timing::{self, Deck, Line};
use super::Lyr;
use crate::ui::{fade, mix, txt, Fam, Txt};
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{pos2, vec2, Color32, Galley, Painter, Pos2, Rect, Shape, Vec2};
use std::f32::consts::TAU;

/// The looks, in the page's order (its LANIMS: Settings › Lyrics animation's choices). NFF was Soul until 20 Dec: a pick
/// kept under that name is NFF's.
pub const LOOKS: [&str; 27] = [
    "Classic", "NFF", "Scroll", "Lens", "Pop", "Drift", "Wall", "Wave", "Spiral", "Shatter", "Fireworks", "Swarm", "Black Hole", "Cylinder", "Globe", "Helix",
    "DNA", "Tornado", "Ribbon", "Orbit", "Atom", "Tunnel", "Cube", "Echo", "Smear", "Glitch", "Stretch",
];

/// The look picked (kept where the page keeps it, netherflow.lanim); none, or one that's gone: Scroll (the user's word,
/// 23 Dec — Classic till then, kept as nothing; a Classic picked since is kept by its name).
pub fn pick(store: &crate::store::Store) -> &'static str {
    let v = store.get("netherflow.lanim");
    LOOKS.iter().copied().find(|l| *l == v || (*l == "NFF" && v == "Soul")).unwrap_or("Scroll")
}

/// A pick kept, by its name (false: not one of the looks).
pub fn keep(store: &mut crate::store::Store, v: &str) -> bool {
    let v = if v == "Soul" { "NFF" } else { v }; // (NFF's old name)
    let ok = LOOKS.contains(&v);
    if ok {
        store.set("netherflow.lanim", v);
    }
    ok
}

/// The row's sub-group a look is listed under (the page's GS_SUBS, from the row's note: its 2D and its 3D ones, the rest
/// easy to read).
pub fn group(look: &str) -> &'static str {
    match look {
        "Wave" | "Spiral" | "Shatter" | "Fireworks" => "2D",
        "Swarm" | "Black Hole" | "Cylinder" | "Globe" | "Helix" | "DNA" | "Tornado" | "Ribbon" | "Orbit" | "Atom" | "Tunnel" | "Cube" => "3D",
        _ => "Easy to read",
    }
}

/// What's kept from frame to frame: the look the rest is for, the line on the stage (whose lyrics, which line), when it
/// was last drawn, what it laid out (for the tests' log), and the looks' own.
#[derive(Default)]
pub struct State {
    look: &'static str,
    key: (usize, usize),
    seen: f64,
    said: String,
    easy: easy::St,
    shape: shape::St,
    soul: soul::St,
    scroll: scroll::St,
    echo: echo::St,
    smear: smear::St,
    glitch: glitch::St,
    stretch: stretch::St,
    lay: (bool, bool, bool, Option<bool>),
}

/// The tests' log line: the look, its group, what it laid out of the line on the stage.
pub fn log(st: &State, store: &crate::store::Store) -> String {
    let l = pick(store);
    format!("look {l} ({}){}", group(l), if st.look == l && !st.said.is_empty() { format!(" | {}", st.said) } else { String::new() })
}

/// For a line made for a larger room than there is now (a phone's controls coming back: lyrics.rs): the share of its room's
/// height the look picked may fill, and whether about the room's middle; none, it goes with the room by itself (Soul's words
/// stay over their light).
pub fn fills(store: &crate::store::Store) -> Option<(f32, bool)> {
    match pick(store) {
        "Scroll" | "Ribbon" | "NFF" => None,
        l if shape::SELF_LAID.contains(&l) || matches!(l, "Echo" | "Smear" | "Glitch" | "Stretch") => Some((1., true)),
        l => Some((0.72, matches!(l, "Lens" | "Cube" | "Tunnel"))),
    }
}

/// The line being sung (line `i` of `l`) drawn in the look picked, when it's one of these — false for Classic, the
/// stage's own. `now`: the app's clock. (The page draws Classic while Extreme lyrics are on: theirs to say, when built.)
#[allow(clippy::too_many_arguments)]
pub fn draw(st: &mut State, s: &Stage, l: &Lyr, i: usize, dur: f64, c: &crate::screen::Cx, now: f64, store: &crate::store::Store) -> bool {
    let look = pick(store);
    if look == "Classic" {
        if !st.look.is_empty() {
            *st = State::default();
        }
        return false;
    }
    // (Scroll's column and Ribbon's band go on from line to line: in the room there is this moment)
    let own = match look {
        "Scroll" => Some(s.at(s.now)),
        "Ribbon" => Some(s.at(s.middle())),
        _ => None,
    };
    let s = own.as_ref().unwrap_or(s);
    let lay = lk().lay(); // (Customize › Lyrics' lines around, accent word and capitals: laid out afresh too)
    if st.look != look || st.lay != lay {
        *st = State { look, lay, ..Default::default() }; // (another look picked: the line laid out afresh, nothing of the old one's leaving)
    }
    let key = (l as *const Lyr as usize, i);
    let fresh = st.key != key;
    // (the line before leaves as the look lets it go only if it was on the stage a moment ago — not after the intro, the
    // cover, another page)
    let leave = fresh && st.key.0 == key.0 && now - st.seen < 0.25;
    st.key = key;
    st.seen = now;
    let fx = Fx { s, lines: &l.lines, i, dur, pace: l.pace, now, dt: c.dt.clamp(0., 0.1), kick: c.kick, emoji: store.get("netherflow.kinemoji") != "Off", fresh, leave, look };
    let mut ink = Ink::on(&s.p);
    if look == "NFF" {
        soul::draw(&mut st.soul, &fx, key.0, &mut ink, &mut st.said);
    } else if look == "Scroll" {
        scroll::draw(&mut st.scroll, &fx, &mut ink, &mut st.said); // (every line, the sung one glowing: scroll.rs)
    } else if look == "Echo" {
        echo::draw(&mut st.echo, &fx, &mut ink, &mut st.said);
    } else if look == "Smear" {
        smear::draw(&mut st.smear, &fx, &mut ink, &mut st.said); // (a few words at a time, smearing in and out: smear.rs)
    } else if look == "Glitch" {
        glitch::draw(&mut st.glitch, &fx, &mut ink, &mut st.said); // (a few words at a time, glitching in and out: glitch.rs)
    } else if look == "Stretch" {
        stretch::draw(&mut st.stretch, &fx, &mut ink, &mut st.said);
    } else if shape::SELF_LAID.contains(&look) {
        shape::draw(&mut st.shape, &fx, &mut ink, &mut st.said);
    } else {
        easy::draw(&mut st.easy, &fx, &mut ink, &mut st.said);
    }
    // (Side by side: nothing past the lyrics' half — Ribbon's band and the like fade out at its edges, never over the cover)
    let side_by = s.p.ctx().data(|d| d.get_temp::<bool>(eframe::egui::Id::unique("side-by"))).unwrap_or(false);
    if side_by {
        let r = s.room;
        for (at, level) in [(r.min.x - 32., false), (r.min.x, false), (r.max.x, false), (r.max.x + 32., false), (r.min.y - 32., true), (r.min.y, true), (r.max.y, true), (r.max.y + 32., true)] {
            ink.split(at, level); // (a big triangle reaching far past it — a firework's flash, Echo's heart — would fade only across its whole length)
        }
        ink.mask(0, |q| 1. - ((r.min.x - q.x).max(q.x - r.max.x).max(r.min.y - q.y).max(q.y - r.max.y) / 32.).clamp(0., 1.));
    }
    // (and cut there too: a face's letters in a picture of their own)
    ink.paint(&if side_by { s.p.with_clip_rect(s.room.expand(32.)) } else { s.p.clone() });
    true
}

/// What a look is given, this frame: the stage, the lyrics' lines (the one sung: i), the app's clock and the frame's
/// length, the beat, Settings' Emoji, whether the line is new (and the one before may leave), and the look.
pub struct Fx<'a> {
    pub s: &'a Stage,
    pub lines: &'a [Line],
    pub i: usize,
    pub dur: f64,
    pub pace: f64,
    pub now: f64,
    pub dt: f32,
    pub kick: f32,
    pub emoji: bool,
    pub fresh: bool,
    pub leave: bool,
    pub look: &'static str,
}

impl Fx<'_> {
    /// The room between words, in ems: the face's space, the page's .04em more, and the pair's own.
    pub fn gap(&self) -> f32 {
        let p = &self.s.p;
        let w = |x: &str| txt(x, 100., Fam::Lyr(0), self.s.th.ink).ls(0.012).width(p);
        (w("A A") - w("AA")) / 100. + 0.04 + crate::fonts::now().ws
    }
    /// A per-frame easing of the page's (`x += (to - x) * k` each frame, at 60 a second) for this frame's length.
    pub fn k(&self, k: f32) -> f32 {
        1. - (1. - k).powf(self.dt * 60.)
    }
    /// This frame's in another room: a line leaving stays in the one it was sung in.
    pub fn in_room<R>(&self, room: Rect, f: impl FnOnce(&Fx) -> R) -> R {
        f(&Fx { s: &self.s.at(room), ..*self })
    }
    /// The page's .cur size before any look sizes it (its CSS clamp: what Lens's words glide in from).
    pub fn css_px(&self, d: &Deck) -> f32 {
        let s = self.s;
        let n = if d.rest { 3. } else { (d.words.join(" ").encode_utf16().count() as f32).min(70.) };
        (4. * s.room.width() / (n + 4.)).min(0.15 * s.win.y).clamp(34., 150.) * s.ls
    }
}

/// A line on the stage: the one being sung, or the one before while it leaves (the looks that keep it a moment) — its
/// words and their times, its own song clock (stopped where it was once it leaves), when it came and began to leave
/// (the app's clock), its random numbers, and the look's own.
pub struct Ln<X> {
    pub d: Deck,
    pub idx: usize,
    pub t: f64,
    pub born: f64,
    pub gone: f64,
    pub seed: u64,
    pub room: Rect, // (the stage's while it's sung: Fx::in_room)
    pub x: X,
}

impl<X> Ln<X> {
    pub fn since(&self, now: f64) -> f32 {
        if !crate::cursor::motion() {
            return 1e4; // (less motion: its entrance done)
        }
        (now - self.born) as f32
    }
    /// Seconds since it began to go (less motion: long gone, its exit done).
    pub fn gone_for(&self, now: f64) -> f32 {
        if !self.gone.is_finite() {
            return 0.;
        }
        if !crate::cursor::motion() {
            return 1e4;
        }
        (now - self.gone).max(0.) as f32
    }
    /// How far it's gone, 0…1 over `dur` (0: it's being sung).
    pub fn lp(&self, now: f64, dur: f32) -> f32 {
        if self.gone.is_finite() { if crate::cursor::motion() { ((now - self.gone) as f32 / dur).clamp(0., 1.) } else { 1. } } else { 0. }
    }
    pub fn leaving(&self) -> bool {
        self.gone.is_finite()
    }
    pub fn tt(&self, i: usize) -> (f64, f64) {
        self.d.times.get(i).copied().unwrap_or((f64::INFINITY, f64::INFINITY))
    }
    /// How far word i is sung, 0…1 (the page's curP).
    pub fn p(&self, i: usize) -> f32 {
        let (t0, t1) = self.tt(i);
        ((self.t - t0) / (t1 - t0).max(0.05)).clamp(0., 1.) as f32
    }
    /// The last word begun (the page's k for Lens): 0 before any.
    pub fn k(&self) -> usize {
        (0..self.d.words.len()).rev().find(|&i| self.p(i) > 0.).unwrap_or(0)
    }
    /// The word being sung, as the self-laid looks have it (the last begun; None before any; a leaving line its last).
    pub fn sung(&self) -> Option<usize> {
        if self.leaving() {
            return self.d.words.len().checked_sub(1);
        }
        (0..self.d.words.len()).rev().find(|&i| self.p(i) > 0.)
    }
    /// The page's CSS transitions as word i turns on (as it starts) and off (as it ends): each eased 0…1 by the song's
    /// clock — the classic stage's own way (its on(t0) − on(t1)).
    pub fn turns(&self, i: usize, dur: f32, e: [f32; 4]) -> (f32, f32) {
        let (t0, t1) = self.tt(i);
        (self.after(t0, dur, e), self.after(t1.max(t0 + 0.05), dur, e))
    }
    /// A transition run from song time `at`, eased, 0…1 (0 till then).
    pub fn after(&self, at: f64, dur: f32, e: [f32; 4]) -> f32 {
        if !crate::cursor::motion() {
            return (self.t >= at) as u8 as f32; // (less motion: no transition)
        }
        if at.is_finite() { ez(e, ((self.t - at) / dur as f64) as f32) } else { 0. }
    }
    /// When letter `k` of `n` of word i lights (the page's .lit: (k + .5) / n of the way through it).
    pub fn lit_at(&self, i: usize, k: usize, n: usize) -> f64 {
        let (t0, t1) = self.tt(i);
        t0 + (t1 - t0).max(0.05) * (k as f64 + 0.5) / n.max(1) as f64
    }
    pub fn is_lit(&self, i: usize, k: usize, n: usize) -> bool {
        self.p(i) > 0. && self.t >= self.lit_at(i, k, n) - 1e-9
    }
    /// Word i in the line's face: poster capitals, the accent word in the pair's italic and 1.12 times as big —
    /// unless the look keeps every word in the one face (`poster`: their .w.em > span { font: inherit }).
    pub fn face(&self, s: &Stage, i: usize, px: f32, poster: bool) -> Txt<'_> {
        face(s, &self.d.words[i], self.d.accent == Some(i) && !poster, px)
    }
    pub fn em(&self, i: usize) -> bool {
        self.d.accent == Some(i)
    }
}

/// Some lyric words in the sung line's face (`em`: the accent's).
pub fn face<'a>(s: &Stage, w: &'a str, em: bool, px: f32) -> Txt<'a> {
    caps(if em { txt(w, px * 1.12, Fam::Lyr(2), s.th.ink).ls(-0.01) } else { txt(w, px, Fam::Lyr(0), s.th.ink).ls(0.012).up() }) // (capitals as Customize › Lyrics has them)
}

/// The line on the stage and, a moment, the one before it (`hold` seconds, at most one: the page's .deck.leaving).
pub struct Lines<X> {
    pub cur: Option<Ln<X>>,
    pub old: Option<Ln<X>>,
}

impl<X> Default for Lines<X> {
    fn default() -> Self {
        Lines { cur: None, old: None }
    }
}

impl<X: Default> Lines<X> {
    /// This frame's: a new line taken on (the one before kept to leave if the look keeps it), its clock moved on.
    pub fn step(&mut self, fx: &Fx, keep: bool, hold: f64) {
        if fx.fresh || self.cur.is_none() {
            let was = self.cur.take();
            self.old = was.filter(|_| keep && fx.leave).map(|mut o| {
                o.gone = fx.now;
                o
            });
            let seed = fx.now.to_bits() ^ (fx.i as u64).wrapping_mul(0x9E37_79B9);
            self.cur = Some(Ln { d: timing::deck(fx.lines, fx.i, fx.dur, fx.pace), idx: fx.i, t: fx.s.t, born: fx.now, gone: f64::INFINITY, seed, room: fx.s.room, x: X::default() });
        }
        if let Some(c) = &mut self.cur {
            (c.t, c.room) = (fx.s.t, fx.s.room);
        }
        if self.old.as_ref().is_some_and(|o| fx.now - o.gone > hold) {
            self.old = None;
        }
    }
}

// ---------- the kit: one mesh ----------

/// What a look draws this frame, in one mesh on the font's texture (its glyphs; plain shapes on its white corner), in
/// the order drawn: one shape for the painter however many letters there are.
#[derive(Default)]
pub struct Ink {
    m: Mesh,
    l: Mesh, // (a lit pair's light, under it all: halo)
    under: Vec<Mesh>, // (what was drawn before floor(), in order: the light over it)
    ctx: Option<eframe::egui::Context>,
}

/// A lit pair's word being sung: how strong its wide light is (the page's second shadow, half of the word's and its first's).
pub const WIDE: f32 = 0.9;

impl Ink {
    /// One that a lit pair's light can be drawn in (halo).
    pub fn on(p: &Painter) -> Ink {
        Ink { ctx: Some(p.ctx().clone()), ..Default::default() }
    }
    fn v(&mut self, pos: Pos2, color: Color32) -> u32 {
        self.m.vertices.push(Vertex { pos, uv: Pos2::ZERO, color });
        self.m.vertices.len() as u32 - 1
    }
    /// How much is drawn so far (for mask()).
    pub fn mark(&self) -> usize {
        self.m.vertices.len()
    }
    /// What's drawn since `from` seen through a mask (its opacity at each point: the page's mask-image).
    pub fn mask(&mut self, from: usize, f: impl Fn(Pos2) -> f32) {
        for v in self.m.vertices[from..].iter_mut().chain(&mut self.l.vertices).chain(self.under.iter_mut().flat_map(|m| &mut m.vertices)) {
            v.color = fade(v.color, f(v.pos));
        }
    }
    /// Its triangles cut in two along an upright line at `at` (`level`: a level one): a mask that begins or ends there is right all
    /// across a big one, not only at its corners.
    fn split(&mut self, at: f32, level: bool) {
        let side = |v: &Vertex| if level { v.pos.y - at } else { v.pos.x - at };
        for m in [&mut self.m, &mut self.l].into_iter().chain(&mut self.under) {
            if !(m.vertices.iter().any(|v| side(v) < 0.) && m.vertices.iter().any(|v| side(v) > 0.)) {
                continue;
            }
            for t in std::mem::take(&mut m.indices).chunks_exact(3) {
                let d = [0, 1, 2].map(|k| side(&m.vertices[t[k] as usize]));
                // (the corner alone on its side of the line)
                let Some(k) = (0..3).find(|&k| d[k] * d[(k + 1) % 3] < 0. && d[k] * d[(k + 2) % 3] <= 0.) else {
                    m.indices.extend(t);
                    continue;
                };
                let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                let mut on = |to: u32, dt: f32| {
                    let (v, w, f) = (m.vertices[a as usize], m.vertices[to as usize], d[k] / (d[k] - dt));
                    m.vertices.push(Vertex { pos: v.pos + (w.pos - v.pos) * f, uv: v.uv + (w.uv - v.uv) * f, color: mix(v.color, w.color, f) });
                    m.vertices.len() as u32 - 1
                };
                let (p, q) = (on(b, d[(k + 1) % 3]), on(c, d[(k + 2) % 3]));
                m.indices.extend([a, p, q, p, b, c, p, c, q]);
            }
        }
    }
    /// What's drawn so far is behind all that comes: a lit pair's light, which goes under every letter, goes over it (the
    /// cube's faces behind its line, the black hole before the letters in front of it).
    pub fn floor(&mut self) {
        self.under.extend([std::mem::take(&mut self.l), std::mem::take(&mut self.m)].into_iter().filter(|m| !m.is_empty()));
    }
    /// A flat polygon round its middle `c`: a fan from it.
    pub fn fan(&mut self, c: (Pos2, Color32), pts: &[(Pos2, Color32)]) {
        let o = self.v(c.0, c.1);
        for &(p, col) in pts {
            self.v(p, col);
        }
        let n = pts.len() as u32;
        for k in 0..n {
            self.m.add_triangle(o, o + 1 + k, o + 1 + (k + 1) % n);
        }
    }
    /// A band between two outlines of as many points (closed), each with its colour: a soft edge, a glow, a frame.
    pub fn ring(&mut self, inner: &[(Pos2, Color32)], outer: &[(Pos2, Color32)]) {
        let o = self.m.vertices.len() as u32;
        for &(p, c) in inner.iter().chain(outer) {
            self.v(p, c);
        }
        let n = inner.len() as u32;
        for k in 0..n {
            let j = (k + 1) % n;
            self.m.add_triangle(o + k, o + n + k, o + n + j);
            self.m.add_triangle(o + k, o + n + j, o + j);
        }
    }
    /// A four-cornered shape (in order round it), each corner its colour.
    pub fn quad(&mut self, q: [Pos2; 4], c: [Color32; 4]) {
        let o = self.m.vertices.len() as u32;
        for k in 0..4 {
            self.v(q[k], c[k]);
        }
        self.m.add_triangle(o, o + 1, o + 2);
        self.m.add_triangle(o, o + 2, o + 3);
    }
    /// A line `w` wide from a to b (its two ends' colours).
    pub fn line(&mut self, a: Pos2, b: Pos2, w: f32, ca: Color32, cb: Color32) {
        if (b - a).length_sq() < 1e-6 || (ca.a() == 0 && cb.a() == 0) {
            return;
        }
        let d = (b - a).normalized().rot90() * (w * 0.5);
        self.quad([a + d, b + d, b - d, a - d], [ca, cb, cb, ca]);
    }
    /// A line `w0` wide at a narrowing to `w1` at b (its two ends' colours): a streak.
    pub fn taper(&mut self, a: Pos2, b: Pos2, w0: f32, w1: f32, ca: Color32, cb: Color32) {
        if (b - a).length_sq() < 1e-4 || (ca.a() == 0 && cb.a() == 0) {
            return;
        }
        let n = (b - a).normalized().rot90() * 0.5;
        self.quad([a + n * w0, b + n * w1, b - n * w1, a - n * w0], [ca, cb, cb, ca]);
    }
    /// A convex piece of glyphs (each corner where it's drawn and where it is in the font's texture), in one colour — a
    /// colour glyph (`own`) keeping its own colours at the colour's opacity.
    pub fn piece(&mut self, pts: &[(Pos2, Pos2)], c: Color32, own: bool) {
        if pts.len() < 3 || c.a() == 0 {
            return;
        }
        let c = if own { Color32::from_white_alpha(c.a()) } else { c };
        let o = self.m.vertices.len() as u32;
        for &(pos, uv) in pts {
            self.m.vertices.push(Vertex { pos, uv, color: c });
        }
        for k in 1..pts.len() as u32 - 1 {
            self.m.add_triangle(o, o + k, o + k + 1);
        }
    }
    /// A galley's glyphs, each point of them through `at` (from the galley's own top left), each coloured by `col` at its
    /// x in the galley (glyphs split at `cuts`, so an edge of colour lies where it's said to be). A colour glyph (an emoji)
    /// keeps its own colours at the colour's opacity — a black colour draws its shadow.
    pub fn text(&mut self, g: &Galley, at: &dyn Fn(Pos2) -> Pos2, col: &dyn Fn(f32) -> Color32, cuts: &[f32]) {
        for row in &g.rows {
            let vs = &row.visuals.mesh.vertices;
            for gl in &row.glyphs {
                let k = gl.first_vertex as usize;
                if gl.uv_rect.is_nothing() || k + 4 > vs.len() {
                    continue;
                }
                let o = row.pos.to_vec2();
                let [lt, rt, lb, rb] = [0, 1, 2, 3].map(|j| (vs[k + j].pos + o, vs[k + j].uv));
                let (x0, x1) = (lb.0.x, rb.0.x);
                let colr = |x: f32| {
                    let c = col(x);
                    match gl.is_color {
                        true if c.r() == 0 && c.g() == 0 && c.b() == 0 => c,
                        true => Color32::from_white_alpha(c.a()),
                        false => c,
                    }
                };
                // (from cut to cut: as shares of its width, the next one past the last)
                let mut ua = 0f32;
                while ua < 1. {
                    let ub = cuts.iter().filter(|&&c| c > x0 && c < x1).map(|c| (c - x0) / (x1 - x0)).filter(|&u| u > ua).fold(1f32, f32::min);
                    let l = |a: (Pos2, Pos2), b: (Pos2, Pos2), u: f32| (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
                    let pts = [l(lt, rt, ua), l(lt, rt, ub), l(lb, rb, ua), l(lb, rb, ub)];
                    let (ca, cb) = (colr(x0 + (x1 - x0) * ua), colr(x0 + (x1 - x0) * ub));
                    let o = self.m.vertices.len() as u32;
                    for (j, (p, uv)) in pts.into_iter().enumerate() {
                        self.m.vertices.push(Vertex { pos: at(p), uv, color: if j % 2 == 0 { ca } else { cb } });
                    }
                    self.m.add_triangle(o, o + 1, o + 2);
                    self.m.add_triangle(o + 2, o + 1, o + 3);
                    ua = ub;
                }
            }
        }
    }
    /// Another's drawing, over this one's.
    pub fn add(&mut self, o: Ink) {
        if !o.under.is_empty() {
            self.floor();
            self.under.extend(o.under);
        }
        self.m.append(o.m);
        if self.l.is_empty() || o.l.texture_id == self.l.texture_id {
            self.l.append(o.l);
        }
    }
    /// A galley in one colour.
    pub fn plain(&mut self, g: &Galley, at: &dyn Fn(Pos2) -> Pos2, c: Color32) {
        if c.a() > 0 {
            self.text(g, at, &|_| c, &[]);
        }
    }
    /// A lit pair's galley (Neon's: fonts.rs's glow) alight, soft and close along its strokes — or `wide`, round the word
    /// being sung —, coloured by `col` at each letter's x: letters.rs.
    pub fn halo(&mut self, g: &Galley, wide: bool, at: &dyn Fn(Pos2) -> Pos2, col: &dyn Fn(f32) -> Color32) {
        let k = lk().glow; // (Customize › Lyrics glow)
        if let Some(ctx) = self.ctx.as_ref().filter(|_| k > 0.) {
            crate::letters::light(ctx, &mut self.l, g, wide, at, &|x| fade(col(x), k));
        }
    }
    /// A galley glowing (the page's text-shadow / drop-shadow 0 0 r: faint copies all round, `r` in its own space).
    pub fn glow(&mut self, g: &Galley, at: &dyn Fn(Pos2) -> Pos2, c: Color32, r: f32) {
        let c = fade(c, lk().glow); // (Customize › Lyrics glow: Soft half as strong, Off none)
        if c.a() < 3 || crate::smooth::software() {
            return;
        }
        for (rad, k) in [(0.45, 0.14), (1., 0.07)] {
            for j in 0..8 {
                let a = j as f32 * TAU / 8.;
                let d = vec2(a.cos(), a.sin()) * rad * r;
                self.plain(g, &|q| at(q + d), fade(c, k));
            }
        }
    }
    /// A galley glowing as light blooms round it, `r` past its edges, smooth (glow()'s copies far apart show as copies):
    /// each glyph's soft halo, its light falling off as a blur's does, and close round its strokes copies in rings near
    /// enough to blend into one edge of light.
    pub fn bloom(&mut self, g: &Galley, at: &dyn Fn(Pos2) -> Pos2, c: Color32, r: f32) {
        let c = fade(c, lk().glow); // (Customize › Lyrics glow)
        if c.a() < 3 || crate::smooth::software() {
            return;
        }
        const N: u32 = 28;
        static ROUND: std::sync::LazyLock<[Vec2; N as usize]> = std::sync::LazyLock::new(|| std::array::from_fn(|j| Vec2::angled(j as f32 / N as f32 * TAU)));
        // (a gaussian's fall, roughly: bright in the middle, a long faint tail)
        let (mid, st) = (fade(c, 0.34), [(0.4, fade(c, 0.26)), (0.7, fade(c, 0.1)), (1., fade(c, 0.))]);
        for row in &g.rows {
            let vs = &row.visuals.mesh.vertices;
            for gl in &row.glyphs {
                let k = gl.first_vertex as usize;
                if gl.uv_rect.is_nothing() || k + 4 > vs.len() {
                    continue;
                }
                let (lt, rb) = (vs[k].pos + row.pos.to_vec2(), vs[k + 3].pos + row.pos.to_vec2());
                let (m, h) = (lt + (rb - lt) * 0.5, (rb - lt) * 0.5 + vec2(r, r));
                // (a fan to the first round, a band to each of the next two: its corners shared)
                let o = self.v(at(m), mid) + 1;
                for (u, c) in st {
                    for d in ROUND.iter() {
                        self.v(at(m + *d * h * u), c);
                    }
                }
                for k in 0..N {
                    self.m.add_triangle(o - 1, o + k, o + (k + 1) % N);
                }
                for o in [o, o + N] {
                    for k in 0..N {
                        let j = (k + 1) % N;
                        self.m.add_triangle(o + k, o + N + k, o + N + j);
                        self.m.add_triangle(o + k, o + N + j, o + j);
                    }
                }
            }
        }
        for (rad, n, k) in [(0.1, 8, 0.12), (0.25, 12, 0.07)] {
            for j in 0..n {
                let a = j as f32 * TAU / n as f32;
                let d = vec2(a.cos(), a.sin()) * rad * r;
                self.plain(g, &|q| at(q + d), fade(c, k));
            }
        }
    }
    /// Drawn: the glyphs' places in the font's texture (kept in its pixels till now: it may have grown meanwhile) as
    /// shares of it, the whole on the painter.
    // ponytail: text laid out after this in the same frame that grows the texture leaves these glyphs wrong for that one
    // frame; to be exact, the mesh would be made at tessellation (a paint callback)
    pub fn paint(mut self, p: &Painter) {
        self.floor();
        let [w, h] = p.ctx().fonts(|f| f.font_image_size());
        let k = vec2(1. / w as f32, 1. / h as f32);
        for mut m in self.under {
            if m.texture_id == Mesh::default().texture_id {
                for v in &mut m.vertices {
                    v.uv = pos2(v.uv.x * k.x, v.uv.y * k.y);
                }
            }
            p.add(Shape::mesh(m));
        }
    }
}

// where a galley's first row has its baseline, from its top
pub fn baseline(g: &Galley) -> f32 {
    g.rows.first().map_or(g.size().y * 0.8, |r| r.pos.y + r.glyphs.first().map_or(g.size().y * 0.8, |x| x.pos.y))
}

// ---------- the kit: CSS's transforms ----------

/// A CSS transform in 3D (rows acting on (x, y, z, 1): y down, z toward the viewer), built as the page's transform lists
/// compose (`a.then(b)`: b first, then a).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct M4(pub [[f32; 4]; 4]);

impl M4 {
    pub fn t(x: f32, y: f32, z: f32) -> M4 {
        M4([[1., 0., 0., x], [0., 1., 0., y], [0., 0., 1., z], [0., 0., 0., 1.]])
    }
    pub fn s(x: f32, y: f32, z: f32) -> M4 {
        M4([[x, 0., 0., 0.], [0., y, 0., 0.], [0., 0., z, 0.], [0., 0., 0., 1.]])
    }
    /// rotateX (degrees: the top away from the viewer)
    pub fn rx(deg: f32) -> M4 {
        let (s, c) = deg.to_radians().sin_cos();
        M4([[1., 0., 0., 0.], [0., c, -s, 0.], [0., s, c, 0.], [0., 0., 0., 1.]])
    }
    /// rotateY (degrees: the right side away)
    pub fn ry(deg: f32) -> M4 {
        let (s, c) = deg.to_radians().sin_cos();
        M4([[c, 0., s, 0.], [0., 1., 0., 0.], [-s, 0., c, 0.], [0., 0., 0., 1.]])
    }
    /// rotate (degrees: clockwise on the screen)
    pub fn rz(deg: f32) -> M4 {
        let (s, c) = deg.to_radians().sin_cos();
        M4([[c, -s, 0., 0.], [s, c, 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]])
    }
    /// perspective(d): seen from d in front
    pub fn eye(d: f32) -> M4 {
        M4::eye_inv(1. / d)
    }
    /// The same by its inverse (0: none — CSS interpolates perspective so)
    pub fn eye_inv(k: f32) -> M4 {
        M4([[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., -k, 1.]])
    }
    pub fn then(self, b: M4) -> M4 {
        let (a, b) = (self.0, b.0);
        let mut m = [[0f32; 4]; 4];
        for (r, row) in m.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = (0..4).map(|k| a[r][k] * b[k][c]).sum();
            }
        }
        M4(m)
    }
    /// About a point (the page's transform-origin, or perspective-origin for eye()).
    pub fn about(self, x: f32, y: f32, z: f32) -> M4 {
        M4::t(x, y, z).then(self).then(M4::t(-x, -y, -z))
    }
    pub fn about2(self, p: Pos2) -> M4 {
        self.about(p.x, p.y, 0.)
    }
    /// Drawn into a flat parent (no preserve-3d): what's left of its depth is dropped.
    pub fn flat(self) -> M4 {
        let mut m = self.0;
        m[2] = [0.; 4];
        M4(m)
    }
    pub fn v(&self, x: f32, y: f32, z: f32) -> [f32; 4] {
        let m = &self.0;
        [0, 1, 2, 3].map(|r| m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3])
    }
    /// A point of the plane (z 0) on the screen.
    pub fn at(&self, p: Pos2) -> Pos2 {
        let v = self.v(p.x, p.y, 0.);
        let w = v[3].max(1e-3);
        pos2(v[0] / w, v[1] / w)
    }
    /// How far in front of the eye a point of the plane is (its w: ≤ 0 behind it, not drawn).
    pub fn w(&self, p: Pos2) -> f32 {
        self.v(p.x, p.y, 0.)[3]
    }
}

/// The stage's own depth (the page's .stage: perspective 1400px, seen from its middle), under all of a deck's 3D.
pub fn stage_eye(s: &Stage) -> M4 {
    M4::eye(1400.).about2(s.room.center())
}

/// A CSS transition of one number: from where it was when last told, to where it's going, eased (the app's clock).
#[derive(Clone, Copy, Default, Debug)]
pub struct Glide {
    from: f32,
    to: f32,
    at: f64,
    dur: f32,
    e: [f32; 4],
}

impl Glide {
    pub fn get(&self, now: f64) -> f32 {
        if self.dur <= 0. || !crate::cursor::motion() {
            return self.to;
        }
        let k = ez(self.e, ((now - self.at) / self.dur as f64) as f32);
        self.from + (self.to - self.from) * k
    }
    /// Going to `to` from where it is now (as a transition interrupted takes off from where it got to).
    pub fn go(&mut self, to: f32, now: f64, dur: f32, e: [f32; 4]) {
        if to != self.to {
            *self = Glide { from: self.get(now), to, at: now, dur, e };
        }
    }
    /// There at once.
    pub fn snap(v: f32) -> Glide {
        Glide { from: v, to: v, ..Default::default() }
    }
}

/// The page's plain "ease", "ease-in-out" and "ease-in".
pub const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.];
pub const IN_OUT: [f32; 4] = [0.42, 0., 0.58, 1.];
pub const EASE_IN: [f32; 4] = [0.42, 0., 1., 1.];

pub fn ez(e: [f32; 4], x: f32) -> f32 {
    bez(e[0], e[1], e[2], e[3], x)
}

/// An animation's to and fro (CSS's `infinite alternate`, eased each way): 0…1…0 over twice `dur`, at `t` seconds in.
/// None with less motion: the page's `animation: none`, the look's own resting pose (each caller's).
pub fn sway(t: f64, dur: f32, e: [f32; 4]) -> Option<f32> {
    if !crate::cursor::motion() {
        return None;
    }
    let k = (t / dur as f64).rem_euclid(2.) as f32;
    Some(ez(e, if k < 1. { k } else { 2. - k }))
}

/// A keyframe animation out to its 50 % and back (the page's bob, emo-bob: eased each half), `t` seconds in.
pub fn bob(t: f32, dur: f32) -> f32 {
    if t < 0. {
        return 0.;
    }
    let u = (t / dur).fract();
    if u < 0.5 { ez(IN_OUT, u * 2.) } else { 1. - ez(IN_OUT, u * 2. - 1.) }
}

/// A galley's glyphs as four corners each (round them: where they lie, from `at`, and where they are in the font's
/// texture) and whether each is a colour glyph.
pub fn glyph_quads(g: &Galley, at: Pos2) -> Vec<([(Pos2, Pos2); 4], bool)> {
    let mut out = Vec::new();
    for row in &g.rows {
        let vs = &row.visuals.mesh.vertices;
        for gl in &row.glyphs {
            let k = gl.first_vertex as usize;
            if gl.uv_rect.is_nothing() || k + 4 > vs.len() {
                continue;
            }
            let o = row.pos.to_vec2() + at.to_vec2();
            out.push(([0, 1, 3, 2].map(|j| (vs[k + j].pos + o, vs[k + j].uv)), gl.is_color));
        }
    }
    out
}

/// What of polygon `p` (each corner with its place in the texture) lies inside the convex polygon `by` (either way
/// round): the polygon cut to it, corner by corner.
pub fn clip(mut p: Vec<(Pos2, Pos2)>, by: &[Pos2]) -> Vec<(Pos2, Pos2)> {
    let n = by.len();
    let s: f32 = (0..n).map(|k| by[k].x * by[(k + 1) % n].y - by[(k + 1) % n].x * by[k].y).sum::<f32>().signum();
    for k in 0..n {
        if p.len() < 3 {
            return Vec::new();
        }
        let (a, b) = (by[k], by[(k + 1) % n]);
        let side = |q: Pos2| s * ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x));
        let inp = std::mem::take(&mut p);
        for j in 0..inp.len() {
            let (c, d) = (inp[j], inp[(j + 1) % inp.len()]);
            let (sc, sd) = (side(c.0), side(d.0));
            if sc >= 0. {
                p.push(c);
            }
            if (sc >= 0.) != (sd >= 0.) {
                let u = sc / (sc - sd);
                p.push((c.0 + (d.0 - c.0) * u, c.1 + (d.1 - c.1) * u));
            }
        }
    }
    p
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Numbers that look random, the same each time for the same seed (Shatter's shards, Swarm's loops, the sparks).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    /// Between a and b.
    pub fn f(&mut self, a: f32, b: f32) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        a + (b - a) * ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A word's letters as they're seen (the page's graphemes): its grapheme clusters, one ending in a virama (maybe with a
/// zero-width joiner) taking the next one too, so a conjunct stays whole; a word of the joined scripts (Arabic, Urdu,
/// Persian, Syriac, N'Ko, Mongolian) is one piece — apart, its letters would lose their shapes.
pub fn letters(w: &str) -> Vec<String> {
    use unicode_segmentation::UnicodeSegmentation;
    if w.chars().any(|c| matches!(c as u32, 0x600..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF | 0x1800..=0x18AF)) {
        return vec![w.to_string()];
    }
    let virama = |s: &str| {
        let s = s.strip_suffix('\u{200D}').unwrap_or(s);
        s.ends_with(['\u{94D}', '\u{9CD}', '\u{A4D}', '\u{ACD}', '\u{B4D}', '\u{BCD}', '\u{C4D}', '\u{CCD}', '\u{D4D}', '\u{DCA}'])
    };
    let mut out: Vec<String> = Vec::new();
    for g in w.graphemes(true) {
        match out.last_mut() {
            Some(last) if virama(last) => last.push_str(g),
            _ => out.push(g.to_string()),
        }
    }
    out
}

/// A word's own emoji (the page's emojiFor: the word in small letters, its letters alone).
pub fn emoji_of(w: &str) -> Option<&'static str> {
    let key: String = w.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    emoji::WORDS.binary_search_by(|x| x.0.cmp(key.as_str())).ok().map(|i| emoji::WORDS[i].1)
}

// ---------- the kit: a line laid out as the page lays it out ----------

/// A line in rows (the page's .cur: its words wrapped, as large as fitText makes them): its size, each word's galley's
/// top left and its box (its row's height), how many rows, the line's box and its deck's (with the lines
/// before and after), where those two sit (their middles) and their sizes, and whether it reads right to left.
pub struct Flow {
    pub px: f32,
    pub at: Vec<Pos2>,
    pub bx: Vec<Rect>,
    pub rows: usize,
    pub cur: Rect,
    pub deck: Rect,
    pub prev_y: f32,
    pub next_y: f32,
    pub sp: f32,
    pub sn: f32,
    pub rtl: bool,
}

/// Each word's width at 100 px in its face (`lettered`: its letters side by side, each its own — the page's letter
/// spans), for flow().
pub fn widths100<X>(s: &Stage, ln: &Ln<X>, poster: bool, lettered: bool) -> Vec<f32> {
    (0..ln.d.words.len())
        .map(|i| {
            let em = ln.em(i) && !poster;
            if lettered { letters(&ln.d.words[i]).iter().map(|c| face(s, c, em, 100.).width(&s.p)).sum() } else { face(s, &ln.d.words[i], em, 100.).width(&s.p) }
        })
        .collect()
}

/// The line laid out in a box `w` wide from `x0`, as large as fits up to `max` and `max_h` tall (`w100`: its words'
/// widths at 100 px, `gap` the room between them in ems); `beside`: the lines before and after take their room above and
/// below it (shown or not) — else it's alone in the stage's middle; `al` its rows' alignment.
#[allow(clippy::too_many_arguments)]
pub fn flow<X>(s: &Stage, ln: &Ln<X>, gap: f32, w100: &[f32], x0: f32, w: f32, max: f32, max_h: f32, poster: bool, beside: bool, al: f32) -> Flow {
    let (d, p, vw, vh) = (&ln.d, &s.p, s.win.x, s.win.y);
    let all = d.words.concat();
    let (lh, rtl) = (crate::fonts::cur_lh(&all), crate::fonts::rtl(&all));
    let rows = |px: f32| {
        let mut out: Vec<(usize, usize, f32)> = Vec::new(); // (its first word, past its last, how wide)
        for (i, ww) in w100.iter().map(|x| x * px / 100.).enumerate() {
            match out.last_mut() {
                Some(r) if r.2 + gap * px + ww <= w => {
                    r.1 = i + 1;
                    r.2 += gap * px + ww;
                }
                _ => out.push((i, i + 1, ww)),
            }
        }
        out
    };
    let widest = w100.iter().fold(0f32, |a, b| a.max(*b)) / 100.;
    let (sp, sn) = ((0.024 * vw).clamp(18., 32.) * s.ls, (0.024 * vw).clamp(16., 34.) * s.ls);
    // (the sung line's translation under it, when shown: the deck taller by it — the line given that much less height, so
    // the deck is never taller than it is with none, at most half of it)
    let tr = if beside { super::stage::under::kit_room(ln.idx, sn) } else { 0. };
    let px = fit(max, w, (max_h - tr).max(0.5 * max_h), spare(), |px| widest * px, |px| rows(px).len() as f32 * lh * px);
    let lines = rows(px);
    let (mb, mt) = (0.018 * vh, 0.034 * vh);
    let ch = lines.len() as f32 * lh * px;
    let k = if beside { s.kit } else { 0. };
    let (deck_h, above) = (ch + k * (1.1 * sp + mb + mt + 1.1 * sn + tr), k * (1.1 * sp + mb));
    let top = s.room.center().y - deck_h * 0.5 + above;
    let probe = txt("A", px, Fam::Lyr(0), s.th.ink).galley(p);
    let base = (lh * px - probe.size().y) * 0.5 + baseline(&probe);
    let n = d.words.len();
    let (mut at, mut bx) = (vec![Pos2::ZERO; n], vec![Rect::NOTHING; n]);
    for (r, &(from, to, rw)) in lines.iter().enumerate() {
        let mut x = x0 + (w - rw) * al;
        let y = top + r as f32 * lh * px;
        for k in from..to {
            let i = if rtl { from + to - 1 - k } else { k }; // (right to left: the row's last word leftmost)
            let g = ln.face(s, i, px, poster).galley(p);
            let gw = w100[i] * px / 100.;
            at[i] = pos2(x, y + base - baseline(&g));
            bx[i] = Rect::from_min_size(pos2(x, y), vec2(gw, lh * px));
            x += gw + gap * px;
        }
    }
    let cur = Rect::from_min_size(pos2(x0, top), vec2(w, ch));
    let deck = Rect::from_min_size(pos2(s.room.left(), top - above), vec2(s.room.width().min(1500.), deck_h));
    Flow { px, at, bx, rows: lines.len(), cur, deck, prev_y: top - mb - 0.55 * sp, next_y: top + ch + mt + 0.55 * sn, sp, sn, rtl }
}

/// The page's sizes for a line: the most it may be (`k` of the window's height, at most `cap` — a phone's own), as
/// Settings › Lyrics size scales it.
pub fn most(s: &Stage, k: f32, cap: f32, phone_k: f32, phone_cap: f32) -> f32 {
    let phone = s.win.x <= 720.;
    (s.win.y * if phone { phone_k } else { k }).min(if phone { phone_cap } else { cap }) * s.ls
}

/// The lines before and after the sung one, as Classic has them — the one before small, italic and dim, rising in, the
/// one after small and quiet, fading in — aligned as the lyrics are in a box `w` wide from `x0`, `al` their opacity,
/// `dy` moved apart (Lens), through `at` (a deck in space).
#[allow(clippy::too_many_arguments)]
pub fn beside<X>(s: &Stage, ln: &Ln<X>, ink: &mut Ink, f: &Flow, x0: f32, w: f32, al: f32, dy: f32, since: f32, at: &dyn Fn(Pos2) -> Pos2) {
    beside_at(s, ln, ink, [f.prev_y, f.next_y, f.sp, f.sn], x0, w, al, dy, since, at)
}

/// The same, the two lines' middles and sizes given ([before, after, its size, the after's]).
#[allow(clippy::too_many_arguments)]
pub fn beside_at<X>(s: &Stage, ln: &Ln<X>, ink: &mut Ink, ys: [f32; 4], x0: f32, w: f32, al: f32, dy: f32, since: f32, at: &dyn Fn(Pos2) -> Pos2) {
    let ([prev_y, next_y, sp, sn], al) = (ys, al * s.kit);
    let (tr, tr_y, next_y) = super::stage::under::kit(ln.idx, next_y, sn); // (the sung line's translation where the line after was, that one under it)
    let (d, th) = (&ln.d, s.th);
    let put = |ink: &mut Ink, t: Txt, y: f32, k: f32| {
        if t.s.trim().is_empty() || k <= 0. {
            return;
        }
        let c = fade(t.col, k);
        let g = t.max(w).galley(&s.p);
        let o = pos2(x0 + (w - g.size().x) * s.al, y - g.size().y * 0.5);
        ink.plain(&g, &|q| at(o + q.to_vec2()), c);
    };
    let e = ez(EASE, (since - 0.1) / 0.5);
    put(ink, super::stage::under::face(&tr, sn, th), tr_y - dy + (1. - e) * 0.33 * sn, e * al); // (as the line after comes in)
    let e = bez(0.16, 1., 0.3, 1., since / 0.45);
    put(ink, caps(txt(&d.prev, sp, Fam::Lyr(2), th.ink)), prev_y + dy + (1. - e) * 1.32 * sp, 0.45 * e * al);
    let e = ez(EASE, (since - 0.1) / 0.5);
    put(ink, caps(txt(&d.next, sn, Fam::Lyr(0), th.ink(0.4)).ls(0.04).up().ws(crate::fonts::now().ws)), next_y - dy + (1. - e) * 0.33 * sn, e * al);
}

// ---------- the kit: a word drawn ----------

/// How a word's letters are lit: to `prog` (0…1) by the page's soft edge sweeping across its box (padded .14em either
/// side; right to left in a line that reads that way), its lit colour behind the edge, its dim one ahead.
#[derive(Clone, Copy)]
pub struct Lit {
    pub prog: f32,
    pub lit: Color32,
    pub dim: Color32,
    pub rtl: bool,
}

impl Lit {
    /// In one colour.
    pub fn one(c: Color32) -> Lit {
        Lit { prog: 1., lit: c, dim: c, rtl: false }
    }
}

/// A word: galley `g`, its top left at `o` in the word's own space (which `at` takes onto the stage); `em` its size;
/// `lift` how far it's the one being sung (eased — the page's translateY(-.05em) scale(1.04) on .w.now > span); `glow`
/// the page's drop-shadow round it (its strength in the alpha); `al` its opacity; `tubes`: the colour a lit pair's words
/// (Neon's, Disco's…) are alight in, every one of them.
#[allow(clippy::too_many_arguments)]
pub fn word(ink: &mut Ink, g: &Galley, o: Pos2, at: &dyn Fn(Pos2) -> Pos2, em: f32, lit: Lit, lift: f32, glow: Option<Color32>, al: f32, tubes: Color32) {
    let w = g.size().x;
    let c = o + g.size() * 0.5;
    let k = lk(); // (Customize › Lyrics: how far the sung word lifts, its sweep's edge)
    let sc = 1. + 0.04 * lift * k.lift;
    let up = -0.05 * em * lift * k.lift;
    let m = |q: Pos2| at(c + (q + o.to_vec2() - c) * sc + vec2(0., up));
    let pad = crate::fonts::pad(); // (a script face's .32em: room for its swashes)
    let x = |f: f32| -pad * em + (w + 2. * pad * em) * f;
    let (a, b) = k.sweep(lit.prog);
    let (xa, xb) = (x(a), x(b));
    let col = |gx: f32| {
        let gx = if lit.rtl { w - gx } else { gx };
        // (not begun, or over: all of it, its light's far corners too)
        let k = if lit.prog <= 0. { 1. } else if lit.prog >= 1. { 0. } else { ((gx - xa) / (xb - xa)).clamp(0., 1.) };
        fade(mix(lit.lit, lit.dim, k), al)
    };
    if crate::fonts::now().glow && tubes.a() > 0 {
        // (the page's .fp-glow: every word's light as strong as its ink there, the one being sung's full, and a wide one)
        let on = if glow.is_some() { lift.clamp(0., 1.) } else { 0. };
        ink.halo(g, false, &m, &|x| fade(tubes, (0.7 + 0.3 * on) * col(x).a() as f32 / 255.));
        if on > 0. {
            ink.halo(g, true, &m, &|x| fade(tubes, WIDE * on * col(x).a() as f32 / 255.));
        }
    } else if let Some(gc) = glow {
        ink.glow(g, &m, fade(gc, al), 0.11 * em);
    }
    if lit.lit == lit.dim || lit.prog >= 1. || lit.prog <= 0. {
        let c = if lit.prog <= 0. { lit.dim } else { lit.lit };
        return ink.plain(g, &m, fade(c, al));
    }
    let cuts = if lit.rtl { [w - xa, w - xb] } else { [xa, xb] };
    ink.text(g, &m, &col, &cuts);
}

/// A rounded box (the poster looks' block under the word being sung): `r` in its own space, `rad` its corners; its soft
/// shadow first (dropped `dy`, blurred `blur`, in its colour), then the box — every point through `at`.
pub fn block(ink: &mut Ink, r: Rect, rad: f32, col: Color32, shadow: (f32, f32, Color32), at: &dyn Fn(Pos2) -> Pos2) {
    if r.width() <= 0.05 || col.a() == 0 {
        return;
    }
    let (dy, blur, sc) = shadow;
    if sc.a() > 0 {
        let sr = r.translate(vec2(0., dy));
        let inner: Vec<(Pos2, Color32)> = outline(sr.shrink(blur * 0.5), (rad - blur * 0.5).max(0.)).into_iter().map(|q| (at(q), sc)).collect();
        let outer: Vec<(Pos2, Color32)> = outline(sr.expand(blur * 0.5), rad + blur * 0.5).into_iter().map(|q| (at(q), Color32::TRANSPARENT)).collect();
        ink.fan((at(sr.center()), sc), &inner);
        ink.ring(&inner, &outer);
    }
    let pts: Vec<(Pos2, Color32)> = outline(r, rad).into_iter().map(|q| (at(q), col)).collect();
    ink.fan((at(r.center()), col), &pts);
    // (its edge a little soft: drawn smooth, as the page's)
    let soft: Vec<(Pos2, Color32)> = outline(r.expand(0.6), rad + 0.6).into_iter().map(|q| (at(q), Color32::TRANSPARENT)).collect();
    ink.ring(&pts, &soft);
}

/// A rounded rectangle's outline: 20 points round it.
pub fn outline(r: Rect, rad: f32) -> Vec<Pos2> {
    let r = Rect::from_center_size(r.center(), vec2(r.width().max(0.), r.height().max(0.)));
    let rad = rad.clamp(0., r.width().min(r.height()) * 0.5);
    let mut pts = Vec::with_capacity(20);
    for (cx, cy, a0) in [(r.right() - rad, r.bottom() - rad, 0.), (r.left() + rad, r.bottom() - rad, 0.25), (r.left() + rad, r.top() + rad, 0.5), (r.right() - rad, r.top() + rad, 0.75)] {
        for k in 0..=4 {
            let a = (a0 + k as f32 / 16.) * TAU;
            pts.push(pos2(cx + a.cos() * rad, cy + a.sin() * rad));
        }
    }
    pts
}

/// An emoji, `size` across, its middle at `c` in its own space (turned `rot` degrees and scaled `k` there), through
/// `at`, at `al`; with the page's soft shadow under it (drop-shadow 0 .06em .1em, black at 45 %).
#[allow(clippy::too_many_arguments)]
pub fn emoji(s: &Stage, ink: &mut Ink, e: &str, size: f32, c: Pos2, rot: f32, k: f32, al: f32, at: &dyn Fn(Pos2) -> Pos2) {
    if k.abs() <= 0.01 || al <= 0.01 {
        return;
    }
    // (the face every text falls back to: Windows' colour emoji first)
    let g = txt(e, size / 1.2, Fam::Mono, Color32::WHITE).ls(0.).galley(&s.p);
    let (gs, rt) = (g.size(), eframe::egui::emath::Rot2::from_angle(rot.to_radians()));
    let m = |q: Pos2, d: eframe::egui::Vec2| at(c + rt * ((q.to_vec2() - gs * 0.5) * k) + d);
    for j in 0..4 {
        let a = j as f32 * TAU / 4. + 0.4;
        let d = vec2(a.cos() * 0.05 * size, 0.06 * size + a.sin() * 0.05 * size);
        ink.plain(&g, &|q| m(q, d), Color32::from_black_alpha((0.45 / 4. * 1.6 * al * 255.) as u8));
    }
    ink.plain(&g, &|q| m(q, eframe::egui::Vec2::ZERO), fade(Color32::WHITE, al));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transforms_compose_as_the_page_does() {
        // rotateX(90deg) lays the plane back: a point above the middle goes away from the viewer
        let v = M4::rx(90.).v(0., -100., 0.);
        assert!(v[1].abs() < 1e-3 && (v[2] + 100.).abs() < 1e-3, "{v:?}");
        // perspective: a point nearer is drawn further out; one in the plane where it is
        let m = M4::eye(1000.).then(M4::t(0., 0., 500.));
        assert!((m.at(pos2(100., 0.)).x - 200.).abs() < 1e-3);
        assert_eq!(M4::eye(1000.).at(pos2(30., 40.)), pos2(30., 40.));
        // about a point: the point stays put; a list's rightmost first
        assert_eq!(M4::rz(90.).about(10., 10., 0.).at(pos2(10., 10.)), pos2(10., 10.));
        let p = M4::t(5., 0., 0.).then(M4::s(2., 2., 1.)).at(pos2(1., 1.));
        assert!((p.x - 7.).abs() < 1e-5 && (p.y - 2.).abs() < 1e-5);
        // flattened: its depth gone, its x and y as they were
        let f = M4::ry(60.).flat();
        assert!(f.v(100., 0., 0.)[2].abs() < 1e-5 && (f.at(pos2(100., 0.)).x - 50.).abs() < 1e-3);
    }

    // a big triangle cut along a line: as large as it was, no piece over it, its colour along the line as it was there
    #[test]
    fn a_big_triangle_is_cut_along_a_line() {
        let mut ink = Ink::default();
        let c = |a: u8| Color32::from_rgba_premultiplied(a, a, a, a);
        ink.fan((pos2(0., 0.), c(200)), &[(pos2(100., -50.), c(0)), (pos2(100., 50.), c(0)), (pos2(-30., 0.), c(100))]);
        let area = |m: &Mesh| -> f32 {
            m.indices.chunks_exact(3).map(|t| [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos)).map(|[a, b, c]| ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.).sum()
        };
        let was = area(&ink.m);
        ink.split(40., false);
        ink.split(10., true);
        assert!((area(&ink.m) - was).abs() < 0.1, "{was} {}", area(&ink.m));
        let side = |t: &[u32], f: fn(Pos2) -> f32| t.iter().any(|i| f(ink.m.vertices[*i as usize].pos) < -1e-3) && t.iter().any(|i| f(ink.m.vertices[*i as usize].pos) > 1e-3);
        assert!(!ink.m.indices.chunks_exact(3).any(|t| side(t, |p| p.x - 40.) || side(t, |p| p.y - 10.)));
        let on = ink.m.vertices.iter().find(|v| (v.pos - pos2(40., 20.)).length() < 0.01).unwrap(); // (two fifths of the way out)
        assert!((on.color.a() as i32 - 120).abs() <= 1, "{:?}", on.color);
    }

    #[test]
    fn glides_and_sways() {
        let mut g = Glide::snap(0.);
        g.go(10., 1., 0.5, EASE);
        assert!(g.get(1.).abs() < 1e-4);
        assert!((g.get(1.5) - 10.).abs() < 1e-3);
        // (interrupted half way: from where it got to)
        g.go(0., 1.25, 0.5, EASE);
        assert!(g.get(1.25) > 5. && (g.get(2.) - 0.).abs() < 1e-3);
        let sw = |t| sway(t, 11., IN_OUT).unwrap();
        assert!(sw(0.).abs() < 1e-4 && (sw(11.) - 1.).abs() < 1e-4 && sw(22.).abs() < 1e-4);
        assert!(bob(0., 1.5).abs() < 1e-4 && (bob(0.75, 1.5) - 1.).abs() < 1e-4 && bob(-1., 1.5) == 0.);
    }

    #[test]
    fn letters_as_the_page_splits_them() {
        assert_eq!(letters("Hey"), ["H", "e", "y"]);
        // (a vowel sign stays with its letter; a conjunct — virama and the next letter — whole)
        assert_eq!(letters("नमस्ते"), ["न", "म", "स्ते"]);
        assert_eq!(letters("ਪ੍ਰੇਮ"), ["ਪ੍ਰੇ", "ਮ"]);
        // (an emoji with its skin tone or its joined pieces is one)
        assert_eq!(letters("👍🏽!").len(), 2);
        // (Arabic, Urdu: the word whole)
        assert_eq!(letters("سلام").len(), 1);
    }

    #[test]
    fn words_find_their_emoji() {
        assert_eq!(emoji_of("Fire!"), Some("\u{1f525}"));
        assert_eq!(emoji_of("dil"), Some("\u{2764}\u{fe0f}"));
        assert_eq!((emoji_of("Coffee"), emoji_of("the"), emoji_of("...")), (None, None, None));
        assert!(emoji::WORDS.windows(2).all(|w| w[0].0 < w[1].0), "sorted, for the lookup");
        // (the pick kept where the page keeps it, by its name; none: Scroll; a name that isn't a look not taken)
        let mut st = crate::store::Store::open(None);
        assert_eq!(pick(&st), "Scroll");
        assert!(keep(&mut st, "Ribbon") && pick(&st) == "Ribbon" && !keep(&mut st, "Nope") && pick(&st) == "Ribbon");
        // (Knot, Möbius and Tower, taken out: a pick of one kept from before comes back as the default, Scroll)
        for gone in ["Knot", "Möbius", "Tower"] {
            st.set("netherflow.lanim", gone);
            assert!(pick(&st) == "Scroll" && !keep(&mut st, gone), "{gone}");
        }
        assert!(keep(&mut st, "Classic") && st.get("netherflow.lanim") == "Classic" && pick(&st) == "Classic");
        assert_eq!((group("Scroll"), group("Lens"), group("Wave"), group("Fireworks"), group("Swarm"), group("Cube")), ("Easy to read", "Easy to read", "2D", "2D", "3D", "3D"));
    }

    // a word's glow and its letters, cut where a sweep's edge is: the very triangles, in the very order, as when each of
    // its rounds was made anew (fan, ring) and a letter's cuts were put in a list and sorted — so the same picture
    #[test]
    fn a_word_and_its_glow_are_the_same_triangles() {
        let ctx = eframe::egui::Context::default();
        let mut g = None;
        let _ = ctx.run_ui(Default::default(), |ui| g = Some(ui.painter().layout_no_wrap("Glow it".into(), eframe::egui::FontId::proportional(40.), Color32::WHITE)));
        let g = g.unwrap();
        let tris = |k: &Ink| k.m.indices.iter().map(|&i| (k.m.vertices[i as usize].pos, k.m.vertices[i as usize].uv, k.m.vertices[i as usize].color)).collect::<Vec<_>>();
        let at = |q: Pos2| pos2(1.1 * q.x + 0.2 * q.y, q.y + 3.);
        let boxes: Vec<(Pos2, Pos2)> = g.rows.iter().flat_map(|r| r.glyphs.iter().filter(|x| !x.uv_rect.is_nothing()).map(|x| [0, 3].map(|j| r.visuals.mesh.vertices[x.first_vertex as usize + j].pos + r.pos.to_vec2())).map(|[a, b]| (a, b))).collect();
        assert_eq!(boxes.len(), 6);
        let (c, r) = (Color32::from_rgb(200, 90, 60), 9.);
        let mut was = Ink::default();
        for &(lt, rb) in &boxes {
            let (m, h) = (lt + (rb - lt) * 0.5, (rb - lt) * 0.5 + vec2(r, r));
            let round = |u: f32, a: f32| (0..28).map(|j| j as f32 / 28. * TAU).map(|t| (at(m + vec2(t.cos() * h.x, t.sin() * h.y) * u), fade(c, a))).collect::<Vec<_>>();
            was.fan((at(m), fade(c, 0.34)), &round(0.4, 0.26));
            was.ring(&round(0.4, 0.26), &round(0.7, 0.1));
            was.ring(&round(0.7, 0.1), &round(1., 0.));
        }
        let n = was.m.indices.len();
        let mut now = Ink::default();
        now.bloom(&g, &at, c, r);
        assert!(tris(&now)[..n] == tris(&was)[..]);
        assert_eq!(now.m.indices.len(), n + 20 * 6 * boxes.len()); // (and twenty copies of the word)
        // (cut in the middle of the first letter, out of order and one of them twice; the rest whole)
        let (x0, x1) = (boxes[0].0.x, boxes[0].1.x);
        let (a, b) = (x0 + 0.3 * (x1 - x0), x0 + 0.6 * (x1 - x0));
        let mut cut = Ink::default();
        cut.text(&g, &|q| q, &|x| if x <= a { c } else { Color32::WHITE }, &[b, a, a, x0 - 5.]);
        assert_eq!(cut.m.indices.len(), 6 * (boxes.len() + 2));
        let xs: Vec<f32> = [0, 1, 4, 5, 8, 9].map(|k| cut.m.vertices[k].pos.x).to_vec();
        assert!(xs.iter().zip([x0, a, a, b, b, x1]).all(|(p, q)| (p - q).abs() < 1e-3), "{xs:?}");
        assert_eq!([0, 1, 4, 5].map(|k| cut.m.vertices[k].color == c), [true, true, true, false]);
    }

    /// A glyph cut by a shard (Shatter): what's left lies inside it, its texture places following its corners.
    #[test]
    fn clip_cuts_to_the_shard() {
        let q = [(0., 0.), (10., 0.), (10., 10.), (0., 10.)].map(|(x, y)| (pos2(x, y), pos2(x * 2., y * 2.))).to_vec();
        let tri = [pos2(5., -5.), pos2(20., 10.), pos2(5., 25.)];
        let c = clip(q.clone(), &tri);
        assert!(c.len() >= 3 && c.iter().all(|(p, uv)| p.x >= 5. - 1e-4 && (uv.x - 2. * p.x).abs() < 1e-3));
        assert!(clip(q, &[pos2(20., 20.), pos2(30., 20.), pos2(25., 30.)]).is_empty());
    }
}
