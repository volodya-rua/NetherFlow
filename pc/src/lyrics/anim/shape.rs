// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The looks whose letters the page places one by one, every frame, round the middle of the stage (index.html's
// SELF_LAID: layoutLyricShape lays a line out, PLACE and curvePlace place it): Spiral, Swarm, Fireworks, Globe, Helix,
// DNA, Tornado, Black Hole, Orbit, Atom, Cylinder (its words whole) and Ribbon — each with what goes with
// it (the globe's glass, the hole and its disk, the rockets and their sparks, DNA's rungs, the orb, the band). Their
// glides are the page's per frame (at 60 a second); the line before stays a moment, whirled away.
use super::easy::{disc, over, stops};
use super::*;
use crate::ui::Th;
use std::f32::consts::PI;
use std::sync::Arc;

/// These looks (the page's SELF_LAID).
pub const SELF_LAID: [&str; 12] = ["Spiral", "Fireworks", "Swarm", "Black Hole", "Cylinder", "Globe", "Helix", "DNA", "Tornado", "Ribbon", "Orbit", "Atom"];

/// How fast the spiral tightens: each turn in, e^(-2π·0.2) ≈ 0.28 the size (the page's SPIRAL_B).
const SPIRAL_B: f32 = 0.2;

#[derive(Default)]
pub struct St {
    lines: Lines<X>,
    rib: Rib,
}

/// A letter laid out (Cylinder's: none, its words): what it says, in the accent's face or not, its word and its place in
/// it (of n), half its width, its middle along the line (the page's c.s), its home in a block (Swarm, Fireworks), its own
/// random numbers, and when it lit (the app's clock: Swarm's flight home, the curves' fade in).
#[derive(Clone, Default)]
struct Ch {
    s: String,
    em: bool,
    w: usize,
    k: usize,
    n: usize,
    half: f32,
    at: f32,
    home: Pos2,
    r: [f32; 6],
    lit: Option<f64>,
}

/// A line laid out for a look, kept from frame to frame: for what stage; its letters' size, the line's length, its
/// letters, each word's start and end along it (Cylinder: its angle round the drum and half its width); how far the shape
/// has turned to the singing (the page's off and rot), when the line came (Tornado's wind); the look's own sizes and
/// pieces (DNA's other strand, the ring's spread and the orb, the rockets' sparks; Ribbon's place on its ribbon: start).
#[derive(Default)]
pub struct X {
    key: [f32; 3],
    fs: f32,
    len: f32,
    chs: Vec<Ch>,
    words: Vec<[f32; 2]>,
    off: f32,
    rot: f32,
    t0: f64,
    r: f32,
    cy: f32,
    k: f32,
    pitch: f32,
    drop: f32,
    top: f32,
    rows: usize,
    aspect: f32,
    start: f32,
    ghost: Vec<Ch>,
    gfs: f32,
    stretch: f32,
    big: Option<(Option<usize>, f64)>,
    big_fs: f32,
    burst: Vec<(Pos2, Vec<[f32; 6]>)>,
}

impl X {
    fn set(&mut self, s: &Stage, d: &Deck, fs: f32) {
        (self.chs, self.words, self.len) = measure(s, d, fs);
        self.fs = fs;
    }
}

pub fn draw(st: &mut St, fx: &Fx, ink: &mut Ink, said: &mut String) {
    st.lines.step(fx, true, if fx.look == "Ribbon" { 1.8 } else { 0.7 });
    if fx.look == "Ribbon" {
        return ribbon(st, fx, ink, said);
    }
    let Lines { cur, old } = &mut st.lines;
    if let Some(o) = old {
        fx.in_room(o.room, |fx| one(fx, ink, o, &mut String::new()));
    }
    if let Some(c) = cur {
        one(fx, ink, c, said);
    }
}

fn one(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let s = fx.s;
    // (laid out afresh for another size of stage, carrying on where it had turned to)
    let key = [s.room.width().round(), s.room.height().round(), s.ls];
    if ln.x.key != key {
        let was = (ln.x.key != [0.; 3]).then_some((ln.x.off, ln.x.rot, ln.x.t0));
        ln.x = X { key, t0: fx.now, ..X::default() };
        lay(fx, ln);
        if let Some((off, rot, t0)) = was {
            (ln.x.off, ln.x.rot, ln.x.t0) = (off, rot, t0);
        }
    }
    let lit: Vec<bool> = ln.x.chs.iter().map(|c| ln.is_lit(c.w, c.k, c.n)).collect();
    for (c, on) in ln.x.chs.iter_mut().zip(lit) {
        c.lit = if on { c.lit.or(Some(fx.now)) } else { None };
    }
    // (how far it's gone: over .65 s)
    let lp = ln.lp(fx.now, 0.65);
    let mut put = Put { c0: s.room.center(), all: Vec::new(), shown: 0, soft: fx.look == "Fireworks" };
    let what = match fx.look {
        "Spiral" => spiral(fx, ln, lp, &mut put),
        "Swarm" => swarm(fx, ln, lp, &mut put),
        "Fireworks" => fireworks(fx, ln, lp, &mut put),
        "Globe" => globe(fx, ln, lp, &mut put),
        "Helix" | "DNA" => helix(fx, ln, lp, &mut put),
        "Tornado" => tornado(fx, ln, lp, &mut put),
        "Black Hole" => black_hole(fx, ln, lp, &mut put),
        "Orbit" => orbit(fx, ln, lp, &mut put),
        "Atom" => atom(fx, ln, lp, &mut put),
        _ => cylinder(fx, ln, lp, &mut put),
    };
    let n = if fx.look == "Cylinder" { format!("{} words", ln.x.words.len()) } else { format!("{} letters", ln.x.chs.len()) };
    *said = format!("{}: {n}, {:.0} px, {what}, {} shown", fx.look, ln.x.fs, put.shown);
    put.paint(ink);
}

// ---------- laid out ----------

/// Its letters measured along a line at `fs` px (the page's lay): each one's middle and half its width, the words'
/// starts and ends (.32 em between them), the whole length.
fn measure(s: &Stage, d: &Deck, fs: f32) -> (Vec<Ch>, Vec<[f32; 2]>, f32) {
    let (mut chs, mut words, mut at) = (Vec::new(), Vec::new(), 0f32);
    for (i, w) in d.words.iter().enumerate() {
        if i > 0 {
            at += fs * 0.32;
        }
        let (s0, em, ls) = (at, d.accent == Some(i), letters(w));
        let n = ls.len();
        for (k, c) in ls.into_iter().enumerate() {
            let wd = face(s, &c, em, fs).width(&s.p);
            chs.push(Ch { s: c, em, w: i, k, n, half: wd * 0.5, at: at + wd * 0.5, ..Default::default() });
            at += wd;
        }
        words.push([s0, at]);
    }
    (chs, words, at)
}

/// Another line's letters, shown on a strand or a ring of their own (not sung), measured as measure() does, at most
/// `room` long (smaller if need be) → its letters, their size, its length.
fn ghost(s: &Stage, text: &str, fs: f32, room: f32) -> (Vec<Ch>, f32, f32) {
    let ls = letters(text);
    let m = |f: f32| {
        let mut at = 0f32;
        let chs: Vec<Ch> = ls
            .iter()
            .map(|c| {
                let wd = face(s, c, false, f).width(&s.p);
                at += wd;
                Ch { s: c.clone(), w: usize::MAX, half: wd * 0.5, at: at - wd * 0.5, ..Default::default() }
            })
            .collect();
        (chs, at)
    };
    let (chs, len) = m(fs);
    if len > room {
        let f = fs * room / len;
        let (chs, len) = m(f);
        return (chs, f, len);
    }
    (chs, fs, len)
}

/// Swarm's and Fireworks' block: the line in at most three centred rows (the size tried down from 17 % of the stage's
/// height till they fit), each letter's home in it → its size, its letters, their rows.
fn block(s: &Stage, d: &Deck, w: f32, h: f32, ls: f32) -> (f32, (Vec<Ch>, Vec<[f32; 2]>, f32), usize) {
    let fs0 = (h * 0.17).min(120.) * ls;
    let mut m = measure(s, d, fs0);
    let (mut fs, mut rows) = (fs0, Vec::new());
    for _ in 0..10 {
        rows = block_rows(&m.1, fs / fs0, w.min((w - fs - 48.) / 0.9)); // (its ends clear of where letters fade: edge)
        if (rows.len() <= 3 && rows.len() as f32 * fs * 1.1 <= h * 0.62) || fs < 16. {
            break;
        }
        fs *= 0.88;
    }
    if fs != fs0 {
        m = measure(s, d, fs);
    }
    let n = rows.len() as f32;
    for (ri, row) in rows.iter().enumerate() {
        let (Some(&a), Some(&b)) = (row.first(), row.last()) else { continue };
        let (a, b) = (m.1[a][0], m.1[b][1]);
        let (x0, y) = (-(b - a) / 2. - a, (ri as f32 - (n - 1.) / 2.) * fs * 1.1);
        for c in m.0.iter_mut().filter(|c| row.contains(&c.w)) {
            c.home = pos2(x0 + c.at, y);
        }
    }
    (fs, m, rows.len())
}

/// The block's rows: the words in order, a new row where one would make it wider than 90 % of the stage, `w` (`q`: the
/// size tried, to the size they were measured at).
pub fn block_rows(words: &[[f32; 2]], q: f32, w: f32) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = vec![vec![]];
    for (i, wd) in words.iter().enumerate() {
        let row = rows.last_mut().unwrap();
        if !row.is_empty() && (wd[1] - words[row[0]][0]) * q > w * 0.9 {
            rows.push(vec![i]);
        } else {
            row.push(i);
        }
    }
    rows
}

/// The line laid out as its look has it, sized to the stage (the page's layoutLyricShape).
fn lay(fx: &Fx, ln: &mut Ln<X>) {
    let s = fx.s;
    let (w, h, ls) = (s.room.width(), s.room.height(), s.ls);
    let Ln { d, x, idx, seed, .. } = ln;
    let (idx, d) = (*idx, &*d);
    let mut rng = Rng::new(*seed);
    let text = |j: Option<usize>| j.and_then(|j| fx.lines.get(j)).map_or("", |l| l.text.as_str());
    match fx.look {
        "Spiral" => {
            let m = (w * 0.85).min(h);
            (x.r, x.cy) = (m * 0.34, h * 0.1);
            x.k = x.r * (1. + SPIRAL_B * SPIRAL_B).sqrt();
            x.set(s, d, (m * 0.15).min(110.) * ls);
            x.off = -x.k * PI * 3.; // (it comes in winding out of the middle)
        }
        "Helix" | "DNA" => {
            let dna = fx.look == "DNA";
            let pick = |a: f32, b: f32| if dna { a } else { b };
            x.set(s, d, (h * pick(0.13, 0.16)).min(w * pick(0.11, 0.13)).min(110.) * ls);
            x.r = (w * pick(0.3, 0.36)).min(x.fs * pick(2.6, 3.));
            x.pitch = x.fs * pick(2.4, 1.5);
            x.off = -x.r * TAU;
            if dna {
                // (the other strand: the next line; after the last line, the one before — as Customize › Lines around
                // the sung one lets them: Next only no line before, Previous only the line before, None no strand)
                let k = crate::lyrics::stage::lk();
                let t = Some(text(Some(idx + 1))).filter(|t| k.next && !t.is_empty());
                let t = t.unwrap_or_else(|| if k.prev { text(idx.checked_sub(1)) } else { "" });
                (x.ghost, x.gfs, _) = ghost(s, t, x.fs * 0.8, f32::INFINITY);
            }
        }
        "Tornado" => {
            x.set(s, d, (h * 0.16).min(w * 0.13).min(116.) * ls); // (big: the letters alone are the funnel)
            x.r = (w * 0.2).min(x.fs * 1.8);
            x.pitch = x.fs * 1.35;
            x.off = -x.r * PI * 4.; // (it comes up out of the tip)
        }
        "Globe" => {
            x.r = (w * 0.4).min(h * 0.44);
            x.set(s, d, (x.r * 0.24).min(72.) * ls);
            x.drop = x.fs * 1.3 / (TAU * x.r * x.r); // (how far south the line goes per px along it: a row a turn)
            x.top = (x.len * x.drop / 2.).min(1.); // (the line's middle on the equator)
            x.off = -x.r * PI;
        }
        "Orbit" | "Atom" => {
            let atom = fx.look == "Atom";
            x.r = if atom { (w * 0.44).min(h * 0.7) } else { (w * 0.46).min(h * 1.2) };
            let room = TAU * x.r * 0.92;
            x.set(s, d, (h * if atom { 0.07 } else { 0.09 }).min(if atom { 42. } else { 54. }) * ls);
            if x.len > room {
                x.set(s, d, x.fs * room / x.len); // (a long line: smaller letters, to go round once at most)
            }
            x.stretch = (room * 0.6 / x.len).clamp(1., 1.8); // (a short line: spread round more of its ring)
            x.big_fs = (h * 0.24).min(170.) * ls;
        }
        "Swarm" | "Fireworks" => {
            let (fs, m, rows) = block(s, d, w, h, ls);
            (x.fs, (x.chs, x.words, x.len), x.rows) = (fs, m, rows);
            let mm = w.min(h);
            if fx.look == "Swarm" {
                // (till it's sung, each letter flies its own loop)
                for c in &mut x.chs {
                    let (or, ow) = (rng.f(0.18, 0.5) * mm, rng.f(0.35, 1.));
                    let ow = if rng.f(0., 1.) < 0.5 { -ow } else { ow };
                    c.r = [or, ow, rng.f(0., 6.28), rng.f(0.3, 1.3), rng.f(0., 6.28), rng.f(-2.5, 2.5)];
                }
                x.aspect = (w / h).min(1.8);
            } else {
                // (for each word a rocket, and the sparks it bursts into)
                x.burst = (0..x.words.len())
                    .map(|i| {
                        let hs: Vec<Pos2> = x.chs.iter().filter(|c| c.w == i).map(|c| c.home).collect();
                        let n = hs.len().max(1) as f32;
                        let at = pos2(hs.iter().map(|p| p.x).sum::<f32>() / n, hs.iter().map(|p| p.y).sum::<f32>() / n);
                        // (a shell's stars thrown out evenly all round — a sphere, seen flat, so thicker toward its
                        // rim — near the same speed; most in the shell's colour, some in the other, some crackling)
                        let (v0, main) = (rng.f(0.75, 0.95) * mm, (i % 2) as f32);
                        let sparks = (0..80)
                            .map(|_| {
                                let (z, a) = (rng.f(-1., 1.), rng.f(0., TAU));
                                let (k, v) = ((1. - z * z).sqrt(), v0 * rng.f(0.92, 1.));
                                let c = if rng.f(0., 1.) < 0.8 { main } else { 1. - main };
                                [a.cos() * k * v, a.sin() * k * v, c, rng.f(1.3, 2.), (rng.f(0., 1.) < 0.3) as u8 as f32, rng.f(0., 1.)]
                            })
                            .collect();
                        (at, sparks)
                    })
                    .collect();
                for c in &mut x.chs {
                    c.r[..3].copy_from_slice(&[rng.f(-1.8, 1.8), rng.f(-1., 1.), rng.f(0., 0.8)]);
                }
            }
        }
        "Black Hole" => {
            x.set(s, d, (h * 0.12).min(w * 0.09).min(84.) * ls);
            x.r = (w * 0.4).min(h * 0.78);
            x.cy = -h * 0.1;
            x.off = -x.r * 2.5; // (it comes in round the outside)
        }
        "Cylinder" => {
            // the words side by side round a drum of the right size (each size tried scaling them as measured once): big,
            // to fill the stage, its longest word at most 80 % of its width
            let fs0 = (h * 0.2).min(160.) * ls;
            let w0: Vec<f32> = (0..d.words.len()).map(|i| face(s, &d.words[i], d.accent == Some(i), fs0).width(&s.p)).collect();
            let n = w0.len() as f32;
            let fit = (w * 0.8 / w0.iter().fold(1f32, |a, &b| a.max(b))).min(1.);
            let (mut fs, mut ws, mut r) = (fs0 * fit, w0.clone(), 0f32);
            for _ in 0..8 {
                ws = w0.iter().map(|v| v * fs / fs0).collect();
                r = ((ws.iter().sum::<f32>() + fs * 0.45 * n) / TAU).max(fs * 1.6);
                if r < (w * 0.48).min(h * 1.2) || fs < 18. {
                    break;
                }
                fs *= 0.86;
            }
            let mut a = 0.;
            x.words = ws
                .iter()
                .map(|wd| {
                    let span = (wd + fs * 0.45) / r;
                    a += span;
                    [a - span / 2., wd / 2.]
                })
                .collect();
            (x.fs, x.r) = (fs, r);
        }
        _ => {} // (Ribbon lays its lines out itself, one after another on its one ribbon: ribbon)
    }
}

// ---------- what they share ----------

/// What a look puts on the stage this frame, stacked as the page's z-index has it (the same: in the order put), and how
/// many letters show.
struct Put {
    c0: Pos2,
    all: Vec<(i32, Piece)>,
    shown: usize,
    soft: bool, // (its glow a bloom: Fireworks' light)
}

/// A CSS matrix(a, b, c, d, e, f): a letter's middle to where it goes from the stage's middle.
type Aff = [f32; 6];

enum Piece {
    G(Arc<Galley>, Aff, Color32, Option<(Color32, f32)>),
    Ink(Ink),
}

impl Put {
    fn g(&mut self, z: i32, g: Arc<Galley>, m: Aff, col: Color32, glow: Option<(Color32, f32)>) {
        if col.a() > 0 {
            self.shown += 1;
            self.all.push((z, Piece::G(g, m, col, glow)));
        }
    }
    /// A letter of the line, `fs` px (its accent's 1.12 times), placed by `m`, at `op`: its colour as the look has it.
    #[allow(clippy::too_many_arguments)]
    fn ch(&mut self, fx: &Fx, ln: &Ln<X>, c: &Ch, fs: f32, z: i32, m: Aff, op: f32, unlit: Color32) {
        if op <= 0. {
            return;
        }
        let (col, glow) = ink_of(fx, ln, c, unlit, fs);
        self.g(z, face(fx.s, &c.s, c.em, fs).galley(&fx.s.p), m, fade(col, op), glow.map(|(g, r)| (fade(g, op), r)));
    }
    /// A letter of another line, shown (not sung), in colour `col` — a colour face's in the ink, dimmed as the look's
    /// letters not lit are (the page's fade: a ghost is never lit).
    #[allow(clippy::too_many_arguments)]
    fn ghost(&mut self, fx: &Fx, c: &Ch, fs: f32, z: i32, m: Aff, op: f32, col: Color32) {
        if op > 0. {
            let col = crate::fonts::to_come(fx.s.th.ink, col, colr_dim(fx.look));
            self.g(z, face(fx.s, &c.s, false, fs).galley(&fx.s.p), m, fade(col, op), None);
        }
    }
    fn ink(&mut self, z: i32, e: Ink) {
        self.all.push((z, Piece::Ink(e)));
    }
    fn paint(mut self, ink: &mut Ink) {
        self.all.sort_by_key(|x| x.0);
        let (c0, soft) = (self.c0, self.soft);
        for (_, p) in self.all {
            match p {
                Piece::G(g, m, col, glow) => {
                    let h = g.size() * 0.5;
                    let at = |q: Pos2| {
                        let (x, y) = (q.x - h.x, q.y - h.y);
                        c0 + vec2(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
                    };
                    match glow {
                        // (a lit pair's letter; the word being sung's: wide too)
                        Some((gc, r)) if crate::fonts::now().glow => {
                            ink.halo(&g, false, &at, &|_| gc);
                            if r > 0. {
                                ink.halo(&g, true, &at, &|_| gc);
                            }
                        }
                        Some((gc, r)) if soft => ink.bloom(&g, &at, gc, r),
                        Some((gc, r)) => ink.glow(&g, &at, gc, r),
                        None => {}
                    }
                    ink.plain(&g, &at, col);
                }
                Piece::Ink(e) => ink.add(e),
            }
        }
    }
}

/// A letter's colour as the look has it — still to come in `unlit` (the page's .la-letters ink at 22 %, Swarm's 75 %…),
/// lit in the ink (the accent word's, Orbit's and Atom's: the accent) over .15 s; Ribbon's in the ink always, lighting
/// up by opacity — and its glow (px): the word being sung's lit letters, Fireworks' every lit one, a lit
/// pair's.
fn ink_of(fx: &Fx, ln: &Ln<X>, c: &Ch, unlit: Color32, fs: f32) -> (Color32, Option<(Color32, f32)>) {
    let th = fx.s.th;
    let on = ln.is_lit(c.w, c.k, c.n);
    let em = if c.em { 1.12 * fs } else { fs };
    let p = ln.p(c.w);
    let glow = match () {
        _ if !on => None,
        _ if p > 0. && p < 1. => Some((fade(th.a, 0.75), 0.25 * em)),
        _ if fx.look == "Fireworks" => {
            // (lit by its burst: bright and wide at first, settling)
            let f = (1. - (ln.t - ln.tt(c.w).0) as f32 / 0.9).clamp(0., 1.).powi(2);
            Some((fade(mix(th.a, Color32::WHITE, 0.45 * f), 0.7 + 0.3 * f), 0.3 * em))
        }
        _ if crate::fonts::now().glow => Some((fade(th.a, 0.7), 0.)), // (its light alone: Put::paint)
        _ => None,
    };
    if fx.look == "Ribbon" {
        return (if on && c.em { th.a } else { th.ink }, glow);
    }
    let lit = if c.em || matches!(fx.look, "Orbit" | "Atom") { th.a } else { th.ink };
    // (a colour face's letter takes no colour, only alpha: one still to come is its word's colour, dimmed as far as the
    // look's unlit colour has it, and lit at once — by its opacity: the page's fade)
    let unlit = crate::lyrics::stage::come(crate::fonts::to_come(if c.em { th.a } else { th.ink }, unlit, colr_dim(fx.look)));
    let e = match on {
        true if crate::fonts::colr() => 1.,
        true => ln.after(ln.lit_at(c.w, c.k, c.n), 0.15, EASE),
        false => 0.,
    };
    (mix(unlit, lit, e), glow)
}

/// How far a colour face's letters not lit are dimmed in a look: as far as its unlit colour has it (the page's COLR_DIM —
/// Swarm's 75 %, Orbit's and Atom's 50 %, the others' 30 %).
fn colr_dim(look: &str) -> f32 {
    match look {
        "Swarm" => 0.75,
        "Orbit" | "Atom" => 0.5,
        _ => 0.3,
    }
}

/// How much of a letter can show, its middle at (x, y) from the stage's middle and reaching `r` round it: none past the
/// stage's edge, fading in over the last 24 px — nothing ever cut off there (the page's edge).
fn edge(fx: &Fx, x: f32, y: f32, r: f32) -> f32 {
    let (w2, h2) = (fx.s.room.width() * 0.5, fx.s.room.height() * 0.5);
    ((w2 - x.abs() - r) / 24.).min((h2 - y.abs() - r) / 24.).clamp(0., 1.)
}

/// How far a letter scaled `k` reaches from its middle, turned any way.
fn reach(c: &Ch, fs: f32, k: f32) -> f32 {
    c.half.max(fs * 0.5) * k.abs()
}

/// The page's placeCh: a letter's middle at (x, y), turned `rot` (radians), scaled (sx, sy; below 0: mirrored, seen
/// from behind).
fn place(x: f32, y: f32, rot: f32, sx: f32, sy: f32) -> Aff {
    let (sn, cs) = rot.sin_cos();
    [cs * sx, sn * sx, -sn * sy, cs * sy, x, y]
}

fn sgn(v: f32) -> f32 {
    if v < 0. { -1. } else { 1. }
}

/// Eases in past the end and settles back (the page's backOut).
pub fn back_out(x: f32) -> f32 {
    1. + 2.7 * (x - 1.).powi(3) + 1.7 * (x - 1.).powi(2)
}

/// How far along its line the singing is (px): the end of what's been sung (a leaving line: all of it).
fn sung_to(ln: &Ln<X>) -> f32 {
    match ln.sung() {
        None => 0.,
        Some(i) => {
            let [s0, s1] = ln.x.words.get(i).copied().unwrap_or_default();
            s0 + (s1 - s0) * if ln.leaving() { 1. } else { ln.p(i).min(1.) }
        }
    }
}

/// The page's glide of the shape toward the singing: `k` of the way a frame (`kl` while the line goes).
fn ease_off(fx: &Fx, ln: &mut Ln<X>, to: f32, k: f32, kl: f32) {
    let k = fx.k(if ln.leaving() { kl } else { k });
    ln.x.off += (to - ln.x.off) * k;
}

/// A circle's outline, `n` points round `c`, each in colour `col`.
fn round(c: Pos2, r: f32, n: usize, col: Color32) -> Vec<(Pos2, Color32)> {
    (0..n).map(|j| j as f32 / n as f32 * TAU).map(|a| (c + vec2(a.cos(), a.sin()) * r, col)).collect()
}

/// A soft glow round a circle (a box-shadow 0 0 `blur`px `spread`px): from its edge out, fading.
fn halo(e: &mut Ink, c: Pos2, r: f32, spread: f32, blur: f32, col: Color32) {
    let at = [(r, 0.67), (r + spread, 0.5), (r + spread + blur * 0.5, 0.16), (r + spread + blur, 0.)];
    for w in at.windows(2) {
        e.ring(&round(c, w[0].0, 48, fade(col, w[0].1)), &round(c, w[1].0, 48, fade(col, w[1].1)));
    }
}

// ---------- 2D ----------

/// Spiral: a whirlpool — a logarithmic spiral, so every letter is the size of its turn: the singing big at the top, what's
/// to come winding in toward the middle, what's sung sweeping on round and out, growing and fading.
fn spiral(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let to = sung_to(ln) + lp * ln.x.k * 6.;
    ease_off(fx, ln, to, 0.1, 0.25);
    let x = &ln.x;
    let r = x.r * (1. + fx.kick * 0.05);
    for c in &x.chs {
        let a = (c.at - x.off) / x.k;
        let (px, py, sc) = spiral_at(a, r, x.cy);
        let op = (if a < 0. { 1. + a / 2.6 } else { (sc - 0.035) / 0.12 }) * (1. - lp) * edge(fx, px, py, reach(c, x.fs, sc));
        put.ch(fx, ln, c, x.fs, 0, place(px, py, a + SPIRAL_B.atan(), sc, sc), op, fx.s.th.ink(0.22));
    }
    format!("round a spiral {:.0} px across", 2. * x.r)
}

/// A point of the spiral `a` radians round from the top (clockwise), the spiral `r` round at the top and its middle `cy`
/// below the stage's: where, and how big (e^(-B·a)).
pub fn spiral_at(a: f32, r: f32, cy: f32) -> (f32, f32, f32) {
    let sc = (-SPIRAL_B * a).exp();
    (a.sin() * r * sc, cy - a.cos() * r * sc, sc)
}

/// Swarm: the letters fly loops round the middle like a swarm, each tumbling on its own tilted orbit, the near ones bigger
/// and brighter; as it's sung each flies to its place in the line, and the line bursts apart when the next comes.
fn swarm(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let x = &ln.x;
    let tt = fx.now;
    // (where a letter's own loop has it at time `t`: on the stage, how near, and its tilt's sine and cosine)
    let free = |c: &Ch, t: f64| {
        let [or, ow, oph, oi, oz, _] = c.r;
        let a = ((oph as f64 + t * ow as f64) % std::f64::consts::TAU) as f32;
        let r = or * (1. + fx.kick * 0.2);
        let (px, py, pz) = (a.cos() * r, a.sin() * r * oi.cos(), a.sin() * r * oi.sin());
        let k = 900. / (900. - pz).max(90.);
        let (so, co) = oz.sin_cos();
        ((px * co - py * so) * k * x.aspect, (px * so + py * co) * k, k, so, co)
    };
    // (how far it's flown home at `t`)
    let flown = |c: &Ch, t: f64| c.lit.map_or(0., |l| back_out((((t - l) / 0.6) as f32).clamp(0., 1.)));
    for c in &x.chs {
        let [_, _, _, _, _, ospin] = c.r;
        let (fx_, fy_, k, so, co) = free(c, tt);
        let g = flown(c, tt);
        let tumble = ((((ospin as f64 * tt) % 6.283) as f32 + 9.425) % 6.283) - 3.142;
        let (mut xx, mut yy) = (fx_ + (c.home.x - fx_) * g, fy_ + (c.home.y - fy_) * g);
        let (mut sc, mut rot, mut op) = (k * 0.6 + (1. - k * 0.6) * g, tumble * (1. - g), 0.4 + 0.6 * g);
        // (far ones dimmer, near ones brighter, till they've flown home)
        let near = 0.5 + 0.5 * ((k - 0.3) / 0.9).clamp(0., 1.);
        op *= near + (1. - near) * g;
        let z = (k * 10.).round() as i32 - 10 + (g * 60.) as i32;
        if lp > 0. {
            // (blown apart, out from the middle)
            let d = c.home.to_vec2().length();
            let d = if d > 0. { d } else { 1. };
            xx += (c.home.x / d + co * 0.6) * lp * 800.;
            yy += (c.home.y / d + so * 0.6) * lp * 600.;
            (sc, rot, op) = (sc * (1. + lp * 2.), rot + ospin * lp * 2., op * (1. - lp));
        }
        put.ch(fx, ln, c, x.fs, z, place(xx, yy, rot, sc, sc), op * edge(fx, xx, yy, reach(c, x.fs, sc)), fx.s.th.ink(0.75));
    }
    format!("{} rows", x.rows)
}

/// Fireworks: the line as a block, each word waiting faint in its place; just before it's sung its shell goes up from
/// below, slowing as it climbs, shedding sparks; as it's sung it bursts — a flash that lights the word, its letters
/// flying out to their places, its stars thrown out all round, held back by the air and pulled down, white-hot and
/// cooling to the mood's colours, trailing, some crackling as they die; the line, done, falls away like embers.
fn fireworks(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let (x, th, c0) = (&ln.x, fx.s.th, put.c0);
    let h = fx.s.room.height();
    let (up, h2) = (0.6, h * 0.5);
    let mut bursting = 0;
    for (i, (wh, sparks)) in x.burst.iter().enumerate() {
        let dt = if ln.leaving() { 9. } else { (ln.t - ln.tt(i).0) as f32 };
        // (the letters fly out as the stars do: fast, slowed by the air, home)
        let g = if dt < 0. { 0. } else { (1. - (-6. * (dt / 0.55).min(1.)).exp()) / (1. - (-6f32).exp()) };
        if dt < 0. && dt > -up && lp == 0. {
            put.ink(-5, shell(th, c0, *wh, h2 + 20., -dt / up, up, h, i));
        }
        if (0. ..=2.4).contains(&dt) && lp == 0. {
            bursting += 1;
            put.ink(-10, burst(th, c0 + wh.to_vec2(), sparks, dt, h));
        }
        for c in x.chs.iter().filter(|c| c.w == i) {
            let [ospin, fx0, fy0, ..] = c.r;
            // (not yet: dim where it'll be)
            let (mut xx, mut yy, mut sc, mut rot, mut op) = (c.home.x, c.home.y, 0.94, 0., 0.6);
            if dt >= 0. {
                (xx, yy) = (wh.x + (c.home.x - wh.x) * g, wh.y + (c.home.y - wh.y) * g);
                (sc, rot, op) = (0.3 + 0.7 * g, ospin * (1. - g), (0.6 + dt * 4.).min(1.));
            }
            if lp > 0. {
                (xx, yy) = (xx + fx0 * lp * x.fs * 2., yy + lp * lp * h * (0.7 + fy0));
                (rot, op) = (rot + ospin * lp * 2.5, op * (1. - lp).powi(2));
            }
            put.ch(fx, ln, c, x.fs, 0, place(xx, yy, rot, sc, sc), op * edge(fx, xx, yy, reach(c, x.fs, sc)), th.ink(0.22));
        }
    }
    format!("{} rows, {bursting} bursting", x.rows)
}

/// A shell going up (`u` of its climb left, 1 at the launch, over `up` s) from `y0` below to its word `to`: slowing as
/// it climbs (thrown up against gravity), swaying a little; a hot head, a fading trail and the sparks it sheds, each
/// falling and going out.
#[allow(clippy::too_many_arguments)]
fn shell(th: Th, c0: Pos2, to: Pos2, y0: f32, u: f32, up: f32, h: f32, i: usize) -> Ink {
    let mut e = Ink::default();
    let sway = (i as f32 * 2.3).sin() * 6.;
    let at = |u: f32| c0 + vec2(to.x + sway * u * u + (u * 11. + i as f32).sin() * 1.5 * u, y0 + (to.y - y0) * (1. - u * u));
    // the trail: the head's last fifth of a second, thinning and cooling
    let n = 9;
    for j in 0..n {
        let (ua, ub) = ((u + j as f32 * 0.035).min(1.), (u + (j + 1) as f32 * 0.035).min(1.));
        let (ka, kb) = (1. - j as f32 / n as f32, 1. - (j + 1) as f32 / n as f32);
        let col = |k: f32| fade(mix(th.a, Color32::from_rgb(255, 236, 200), k), k * k * 0.9);
        e.taper(at(ua), at(ub), 3. * ka, 3. * kb, col(ka), col(kb));
    }
    // the sparks it sheds as it passes, each dropping and going out in 0.4 s
    let mut rng = Rng::new(i as u64 * 7919 + 1);
    for j in 0..10 {
        let us = (j as f32 + rng.f(0., 1.)) / 10.;
        let (dx, life) = (rng.f(-14., 14.), rng.f(0.25, 0.45));
        let age = (us - u) * up;
        if !(0. ..life).contains(&age) {
            continue;
        }
        let p = at(us) + vec2(dx * age, 0.6 * h * age * age);
        let k = 1. - age / life;
        e.fan((p, fade(Color32::from_rgb(255, 226, 180), k)), &round(p, 1.3, 6, fade(th.a, k * 0.6)));
    }
    let p = at(u);
    e.fan((p, fade(th.a, 0.35)), &round(p, 9., 12, Color32::TRANSPARENT));
    e.fan((p, Color32::WHITE), &round(p, 2.2, 8, fade(Color32::WHITE, 0.6)));
    e
}

/// A shell's burst `dt` s after, at `c`: a flash that lights the air round it, then its stars — each thrown out at its
/// speed, slowed by the air (falling at last no faster than the air lets it) and pulled down, white-hot at first and
/// cooling to its colour, a streak behind it as long as it's fast; those that crackle strobe and pop as they die.
fn burst(th: Th, c: Pos2, sparks: &[[f32; 6]], dt: f32, h: f32) -> Ink {
    let mut e = Ink::default();
    let (k, g) = (2.6, 0.6 * h);
    let at = |t: f32, vx: f32, vy: f32| {
        let d = (1. - (-k * t).exp()) / k;
        c + vec2(vx * d, g / k * t + (vy - g / k) * d)
    };
    // the flash, and the light it throws on the air and the word
    let fl = (1. - dt / 0.7).max(0.).powi(2);
    if fl > 0. {
        e.fan((c, fade(th.a, 0.3 * fl)), &round(c, h * 0.4, 32, Color32::TRANSPARENT));
        let f2 = (1. - dt / 0.3).max(0.).powi(2);
        e.fan((c, fade(Color32::WHITE, 0.6 * f2)), &round(c, h * 0.05 * (1. + 4. * dt), 24, Color32::TRANSPARENT));
    }
    let hot = (1. - dt / 0.35).clamp(0., 1.);
    for &[vx, vy, ci, life, cr, ph] in sparks {
        if dt > life + if cr > 0. { 0.3 } else { 0. } {
            continue;
        }
        let col = if ci > 0. { th.b } else { th.a };
        let t = dt.min(life);
        let p = at(t, vx, vy);
        if dt <= life {
            let al = 1. - (dt / life).powi(3);
            let tail = at((t - 0.11).max(0.), vx, vy);
            let w = (1.5 + 1.4 * ph) * (0.55 + 0.45 * al);
            let head = fade(mix(col, Color32::WHITE, 0.3 + 0.7 * hot), al);
            e.taper(p, tail, w, 0.2, head, fade(col, 0.));
            e.fan((p, fade(col, 0.32 * al)), &round(p, 3.5 * w, 8, Color32::TRANSPARENT));
            e.fan((p, head), &round(p, 0.6 * w, 6, fade(head, 0.5)));
        }
        // crackle: in its last moments it strobes, and pops into a few white glints
        if cr > 0. && dt > life * 0.6 {
            let step = (dt * 24. + ph * 7.).floor();
            let r = ((step * 12.9898 + ph * 78.233).sin() * 43758.547).fract().abs();
            if r > 0.45 {
                let q = p + vec2(0., 0.5 * g * (dt - life).max(0.).powi(2));
                let k = (1. - (dt - life).max(0.) / 0.3).min(1.);
                let a = r * TAU * 3.;
                for m in 0..3 {
                    let d = vec2((a + m as f32 * 2.1).cos(), (a + m as f32 * 2.1).sin()) * (2. + 4. * r);
                    e.line(q + d * 0.4, q + d, 1.1, fade(Color32::WHITE, 0.9 * k), fade(col, 0.));
                }
                e.fan((q, fade(Color32::WHITE, k)), &round(q, 1.6, 6, fade(Color32::WHITE, 0.4 * k)));
            }
        }
    }
    e
}

// ---------- 3D ----------

/// Globe: the line written round a turning glass globe, spiralling down it (south as it goes, round as it goes), turned
/// so the singing faces us; each letter lies on the glass, those round the back seen through it, mirrored. The glass is
/// lit from its upper left (no grid lines ruled on it nor white glint: stuck on, 22 Dec — as the page had it).
fn globe(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let to = sung_to(ln) + lp * ln.x.r * 4.;
    ease_off(fx, ln, to, 0.08, 0.25);
    let x = &ln.x;
    let rr = x.r * (1. + fx.kick * 0.05) * (1. - lp * 0.35);
    let wob = ((fx.now / 1.7).sin() * 0.1) as f32;
    for c in &x.chs {
        let [gx, gy, gz, ex, ey, nx, ny] = globe_at(c.at, x.off, x.r, x.top, x.drop, wob);
        let k = 1300. / (1300. - gz * rr);
        let (px, py) = (gx * rr * k, -gy * rr * k);
        // (what faces the light, up at the left, a little brighter)
        let lit = 0.85 + 0.3 * (0.55 * gy - 0.45 * gx + 0.2).clamp(0., 0.5);
        let op = (if gz > 0. { (0.25 + 0.75 * gz) * lit } else { 0.05 - 0.2 * gz }) * (1. - lp) * edge(fx, px, py, reach(c, x.fs, k));
        put.ch(fx, ln, c, x.fs, (gz * 8.).round() as i32 + 100, [ex * k, -ey * k, -nx * k, ny * k, px, py], op, fx.s.th.ink(0.22));
    }
    put.ink(100, glass(fx.s.th, put.c0, rr, 1. - lp, fx.kick));
    format!("round a globe {:.0} px across", 2. * x.r)
}

/// A point of the line written round the globe (`r` round), `u` px along it — the line from latitude `top`, `drop` south
/// a px; the singing at `off`, turned to face us, the globe swaying `wob` — on the unit sphere (y up, z toward us), and
/// which ways its east (ex, ey) and north (nx, ny) lie there.
pub fn globe_at(u: f32, off: f32, r: f32, top: f32, drop: f32, wob: f32) -> [f32; 7] {
    let lat_of = |u: f32| top - u * drop;
    let lat0 = lat_of(off);
    let lon0 = off / (r * lat0.cos()) - wob;
    let (sa, ca) = lat0.sin_cos();
    let lat = lat_of(u);
    let (sl, cl) = lat.sin_cos();
    let (so, co) = (u / (r * lat.cos()) - lon0).sin_cos();
    [cl * so, sl * ca - cl * co * sa, sl * sa + cl * co * ca, co, so * sa, -sl * so, cl * ca + sl * co * sa]
}

/// The globe's glass (the page's .globe, lit from its upper left): a soft highlight up there, a tint
/// at its rim that brightens on the lit side, the far lower right in shade, a fine rim, a soft glow round it that
/// swells with the beat — `r` round `c`, at `al`.
fn glass(th: Th, c: Pos2, r: f32, al: f32, kick: f32) -> Ink {
    let mut e = Ink::default();
    if al <= 0. {
        return e;
    }
    halo(&mut e, c, r, 0., 70., fade(th.a, 0.14 * al));
    halo(&mut e, c, r, 0., 22., fade(th.a, (0.07 + 0.2 * kick) * al));
    let a = th.a;
    let shine = mix(th.ink, th.a, 0.25);
    disc(
        &mut e,
        &[0., 0.25, 0.5, 0.7, 0.85, 0.95, 1.],
        72,
        &|u, v| {
            // (radial-gradient(circle at 34% 28%, accent 20%, transparent 60%) over one from 62 % to the accent at 10 %)
            let hi = ((u + 0.32).hypot(v + 0.44) / 1.172).min(1.);
            let rim = ((u.hypot(v) - 0.877) / 0.537).clamp(0., 1.);
            // (toward the light, and how far out to the rim: shade lower right, a bright edge on the lit side)
            let to_light = -0.6 * u - 0.8 * v;
            let shade = ((-to_light - 0.1) / 1.1).clamp(0., 1.);
            let outer = ((u.hypot(v) - 0.78) / 0.22).clamp(0., 1.).powi(2);
            let sheen = fade(shine, outer * (0.12 + 0.28 * (to_light * 0.5 + 0.5)) * al);
            over(sheen, over(fade(Color32::BLACK, 0.3 * shade * shade * al), over(fade(a, 0.2 * (1. - hi) * al), fade(a, 0.1 * rim * al))))
        },
        &|u, v| c + vec2(u, v) * r,
    );
    // (the rim, brighter toward the light)
    let rim = |d: f32| -> Vec<(Pos2, Color32)> {
        (0..72)
            .map(|j| j as f32 / 72. * TAU)
            .map(|an| (c + vec2(an.cos(), an.sin()) * (r - d), fade(th.ink, (0.07 + 0.16 * (0.5 - 0.5 * (0.6 * an.cos() + 0.8 * an.sin()))) * al)))
            .collect()
    };
    e.ring(&rim(1.), &rim(0.));
    e
}

/// Where a point of the column lies (Helix, DNA: the line wound down round it), `u` px along the line and `shift` round
/// from it — the singing (`off`) at the front, the column `r` round, a turn `pitch` lower, leaning `tilt`, seen from
/// `eye`: on the screen, how far round to the front (cos), its scale, its turn.
#[derive(Clone, Copy, Debug)]
pub struct Hx {
    pub x: f32,
    pub y: f32,
    pub cz: f32,
    pub k: f32,
    pub rot: f32,
}

pub fn helix_at(u: f32, shift: f32, off: f32, r: f32, pitch: f32, tilt: f32, eye: f32) -> Hx {
    let (st, ct) = tilt.sin_cos();
    let slope = pitch.atan2(TAU * r);
    let d = u - off;
    let th = d / r + shift;
    let cz = th.cos();
    let k = eye / (eye + (1. - cz) * r);
    let (x, y) = (th.sin() * r * k, d / (TAU * r) * pitch * k);
    Hx { x: x * ct - y * st, y: x * st + y * ct, cz, k, rot: tilt + if cz < 0. { -slope } else { slope } }
}

/// Helix: the line wound down round a leaning column that turns to bring the singing to the front, the letters round the
/// back seen through it, mirrored. DNA: two strands half a turn apart — the line and the next — joined by glowing rungs.
fn helix(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let dna = fx.look == "DNA";
    let to = sung_to(ln) + lp * ln.x.r * 7.;
    ease_off(fx, ln, to, 0.1, 0.25);
    let (x, th) = (&ln.x, fx.s.th);
    let r = x.r * (1. + fx.kick * 0.06);
    let tilt = if dna { -0.25 + ((fx.now / 2.1).sin() * 0.05) as f32 } else { -0.2 };
    let at = |u: f32, shift: f32| helix_at(u, shift, x.off, r, x.pitch, tilt, 1100.);
    let h = fx.s.room.height();
    // (the front bright, the back faint and mirrored; fading toward the top and bottom)
    let op_of = |a: &Hx, c: &Ch, fs: f32, dim: f32| (if a.cz > 0. { 0.3 + 0.7 * a.cz } else { 0.03 - 0.16 * a.cz }) * (1. - a.y.abs() / (h * 0.5)) * (1. - lp) * dim * edge(fx, a.x, a.y, reach(c, fs, a.k));
    let m_of = |a: &Hx| place(a.x, a.y, a.rot, sgn(a.cz) * a.cz.abs().max(0.04) * a.k, a.k);
    let z_of = |a: &Hx| (a.cz * 8.).round() as i32 + 100;
    for c in &x.chs {
        let a = at(c.at, 0.);
        put.ch(fx, ln, c, x.fs, z_of(&a), m_of(&a), op_of(&a, c, x.fs, 1.), th.ink(0.22));
    }
    if !dna {
        return format!("round a column {:.0} px across", 2. * x.r);
    }
    for c in &x.ghost {
        let a = at(c.at, PI);
        put.ghost(fx, c, x.gfs, z_of(&a), m_of(&a), op_of(&a, c, x.gfs, 0.75), fade(th.b, 0.65));
    }
    dna_tail(fx, x, put, &at, lp);
    format!("round a column {:.0} px across, the other strand {} letters, 26 rungs", 2. * x.r, x.ghost.len())
}

/// What DNA has besides its letters: the rungs (base pairs) between its strands, a gap apart, which stay put on the
/// strands as they turn — only along their letters, fading past their ends, none floating where there are none — the
/// strands are the two lines' letters (no threads through them, glow down its axis, light running along the ladder,
/// beads or knots: stuck-on extras, 22 Dec). `at` is a point of a strand (`u` along it, the strand's `shift`).
fn dna_tail(fx: &Fx, x: &X, put: &mut Put, at: &dyn Fn(f32, f32) -> Hx, lp: f32) {
    let (th, c0, h) = (fx.s.th, put.c0, fx.s.room.height());
    let gap = x.fs * 1.15;
    let u0 = (x.off / gap).round() * gap;
    let span = x.len.max(x.ghost.last().map_or(0., |c| c.at + c.half));
    for j in 0..26 {
        let u = u0 + (j as f32 - 13.) * gap;
        let (a, b) = (at(u, 0.), at(u, PI));
        let on = (u.min(span - u) / gap + 1.).clamp(0., 1.);
        let op = 0.5 * on * (1. - (a.y + b.y).abs() / h).max(0.) * (1. - lp);
        if op > 0.004 {
            put.ink(100, rung(th, c0 + vec2(a.x, a.y), c0 + vec2(b.x, b.y), op));
        }
    }
}

/// One of DNA's rungs (the page's .rung): two bars meeting in the middle, one from each strand, the accent to the second
/// colour, glowing.
fn rung(th: Th, a: Pos2, b: Pos2, op: f32) -> Ink {
    let mut e = Ink::default();
    let m = a + (b - a) * 0.5;
    let mid = mix(th.a, th.b, 0.5);
    for (p, q, from, to) in [(a, m, th.a, mid), (m, b, mid, th.b)] {
        let gl = fade(from, 0.6 * 0.18 * op);
        let gt = fade(to, 0.6 * 0.18 * op);
        e.line(p, q, 12., gl, gt);
        e.line(p, q, 6., gl, gt);
        e.line(p, q, 2., fade(from, op), fade(to, op));
    }
    e
}

/// Tornado: the line spun up a funnel narrowing downward — what's to come wound tight into its tip, what's sung whirled
/// up and out on wider turns; away from the singing the wind whirls the letters on round, seen from a little above (no
/// cloud walls round it in rings, flashes nor debris: stuck-on extras, 22 Dec — the letters are the funnel).
fn tornado(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let to = sung_to(ln) + lp * ln.x.r * 9.;
    ease_off(fx, ln, to, 0.1, 0.25);
    let x = &ln.x;
    let gust = (fx.now - x.t0) as f32;
    let r0 = x.r * (1. + fx.kick * 0.08);
    let sway = ((fx.now * 0.8).sin() * 0.12) as f32;
    let (sw, cw) = sway.sin_cos();
    let h = fx.s.room.height();
    // (a point of the funnel `turns` down and `th` round: on the stage, how far to the front (cos), its scale, its width
    // there)
    let spot = |turns: f32, th: f32| {
        let r = r0 * (-turns * 0.45).exp();
        let cz = th.cos();
        let k = 1000. / (1000. + (1. - cz) * r);
        let (px, py) = (th.sin() * r * k, (turns * x.pitch + cz * r * 0.25) * k - lp * h * 0.5);
        ((px * cw - py * sw, px * sw + py * cw), cz, k, r)
    };
    for c in &x.chs {
        let turns = (c.at - x.off) / (TAU * r0);
        // (away from the singing, each side its own way)
        let th = TAU / 0.45 * ((turns * 0.45).exp() - 1.) + turns.signum() * gust * 1.8 * (1. - (-turns.abs() * 1.4).exp());
        let ((xx, yy), cz, k, r) = spot(turns, th);
        let g = (r / r0).sqrt();
        let op = (if cz > 0. { 0.3 + 0.7 * cz } else { 0.03 - 0.16 * cz }) * (1. - yy.abs() / (h * 0.55)) * (1. - lp) * edge(fx, xx, yy, reach(c, x.fs, k * g));
        let m = place(xx, yy, sway + if cz < 0. { -0.12 } else { 0.12 }, sgn(cz) * cz.abs().max(0.04) * k * g, k * g);
        put.ch(fx, ln, c, x.fs, (cz * 8.).round() as i32 + 100, m, op, fx.s.th.ink(0.22));
    }
    format!("up a funnel {:.0} px across", 2. * x.r)
}

/// Black Hole: the line on a log spiral round a black hole, on a disk seen from a little above — the singing at the
/// front, what's to come round the outside, what's sung falling in (drawn out and shrinking as it nears the hole) and
/// swallowed; the hole's ring glowing, its disk turning.
fn black_hole(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let to = sung_to(ln) + lp * ln.x.r * 6.;
    ease_off(fx, ln, to, 0.08, 0.2);
    let (x, th) = (&ln.x, fx.s.th);
    let (se, eye) = (0.38f32, 1200.);
    let ce = (1. - se * se).sqrt();
    let big = x.r * (1. + fx.kick * 0.04);
    let rh = x.r * 0.17;
    for c in &x.chs {
        let ph = (c.at - x.off) / x.r;
        let r = big * (0.24 * ph).exp();
        let (sn, cs) = ph.sin_cos();
        let z = cs * r;
        let k = eye / (eye - z * ce).max(60.);
        let (px, py) = (sn * r * k, z * se * k + x.cy);
        // (drawn out as it falls in; its way round, on the screen)
        let (sc, st) = ((r / big).min(1.5), 1. + (1. - r / big).max(0.) * 1.6);
        let (dx, dy) = ((cs + 0.24 * sn) * r * k, (-sn + 0.24 * cs) * r * se * k);
        let fall = ((r - rh * 1.1) / (rh * 0.9)).clamp(0., 1.);
        let far = if ph > 2.6 { (1. - (ph - 2.6) / 1.4).max(0.) } else { 1. };
        let op = (if cs > 0. { 1. } else { 0.4 }) * fall * far * (1. - lp) * edge(fx, px, py, reach(c, x.fs, k * sc * st));
        let z = if cs > 0. { 200 + (cs * 4.).round() as i32 } else { 100 + (cs * 8.).round() as i32 };
        let rot = if cs < 0. { (-dy).atan2(-dx) } else { dy.atan2(dx) };
        put.ch(fx, ln, c, x.fs, z, place(px, py, rot, sgn(cs) * cs.abs().max(0.06) * k * sc * st, k * sc), op, th.ink(0.22));
    }
    let c = put.c0 + vec2(0., x.cy);
    let spin = ((fx.now / 0.04) % 360.) as f32;
    put.ink(60, disk(th, c, x.r * 1.4, se, spin, 1. - lp));
    put.ink(150, hole(th, c, rh * (1. + fx.kick * 0.06 + lp * 0.25), 1. - lp));
    format!("round a hole {:.0} px across", 2. * rh)
}

/// Piecewise straight through (x, y) points, flat beyond them.
fn ramp(x: f32, st: &[(f32, f32)]) -> f32 {
    stops(x, &st.iter().map(|&(a, v)| (a, Color32::from_white_alpha((v * 255.) as u8))).collect::<Vec<_>>()).a() as f32 / 255.
}

/// The black hole's disk (the page's .disk): glowing toward the middle — white-hot, the accent, the second colour — with
/// faint spokes turning in it, its middle and edge masked away; `r` round, squashed to `se` (seen from above), turned
/// `spin` degrees.
fn disk(th: Th, c: Pos2, r: f32, se: f32, spin: f32, al: f32) -> Ink {
    let mut e = Ink::default();
    if al <= 0. {
        return e;
    }
    // (the gradients' 100 %: the box's farthest corner)
    let g = r * std::f32::consts::SQRT_2;
    let (sn, cs) = spin.to_radians().sin_cos();
    let at = |u: f32, v: f32| c + vec2(u * cs - v * sn, (u * sn + v * cs) * se);
    let mask = [(0.05, 0.), (0.07, 1.), (0.34, 1.), (0.62, 0.)];
    // the spokes: 5° of the ink at 12 % in every 17°, from the top round (under the glow)
    let spoke = th.ink(0.12 * al);
    for j in 0..22 {
        let (a0, a1) = ((17. * j as f32).to_radians(), (17. * j as f32 + 5.).min(360.).to_radians());
        for w in mask.windows(2) {
            let ((ra, ma), (rb, mb)) = (w[0], w[1]);
            let p = |a: f32, rr: f32| at(a.sin() * rr * g, -a.cos() * rr * g);
            let (ca, cb) = (fade(spoke, ma), fade(spoke, mb));
            e.quad([p(a0, ra), p(a1, ra), p(a1, rb), p(a0, rb)], [ca, ca, cb, cb]);
        }
    }
    let hot = mix(th.a, Color32::WHITE, 0.25);
    let glow = [(0.06, hot), (0.11, fade(th.a, 0.4)), (0.26, fade(th.b, 0.16)), (0.6, Color32::TRANSPARENT)];
    disc(
        &mut e,
        &[0.05, 0.06, 0.07, 0.11, 0.18, 0.26, 0.34, 0.45, 0.6],
        72,
        &|u, v| {
            let d = u.hypot(v);
            fade(stops(d, &glow), ramp(d, &mask) * al)
        },
        &|u, v| at(u * g, v * g),
    );
    e
}

/// The hole (the page's .hole): black, `r` round, ringed by a fine bright line and the accent's glow.
fn hole(th: Th, c: Pos2, r: f32, al: f32) -> Ink {
    let mut e = Ink::default();
    if al <= 0. {
        return e;
    }
    halo(&mut e, c, r, 18., 80., fade(th.a, 0.22 * al));
    halo(&mut e, c, r, 4., 18., fade(th.a, 0.6 * al));
    let rim = fade(mix(th.a, Color32::WHITE, 0.15), al);
    e.ring(&round(c, r, 64, rim), &round(c, r + 1.5, 64, rim));
    let black = fade(Color32::BLACK, al);
    e.fan((c, black), &round(c, r, 64, black));
    e.floor(); // (over the letters behind it, under the light of those in front)
    e
}

/// A point of a ring (Orbit, Atom) `th` round from its front, the ring `a` round, tilted `tau` toward us and rolled
/// `roll` in the screen, seen from `eye`: on the screen, its scale, how far to the front (cos), its turn.
pub fn ring_at(th: f32, a: f32, tau: f32, roll: f32, eye: f32) -> (f32, f32, f32, f32, f32) {
    let ((sr, cr), (st, ct), (sn, cs)) = (roll.sin_cos(), tau.sin_cos(), th.sin_cos());
    let (x0, y0, z) = (sn * a, cs * st * a, cs * ct * a);
    let k = eye / (eye + a - z);
    let rot = (-sn * st * sgn(cs)).atan2(cs.abs()) + roll;
    ((x0 * cr - y0 * sr) * k, (x0 * sr + y0 * cr) * k, k, cs, rot)
}

/// A ring's path (Orbit's, Atom's orbits), thin, brighter toward its front: `on` a point of the ring by its angle (where
/// from the stage's middle, its scale, how far to the front). The back half of it, then the front. (No moon with a trail
/// going round it: a comet stuck on, 22 Dec; the words are what goes round.)
fn path(c0: Pos2, th: Th, on: &dyn Fn(f32) -> (f32, f32, f32, f32), op: f32) -> [Ink; 2] {
    const N: usize = 96;
    let mut two = [Ink::default(), Ink::default()];
    let at = |q: &(f32, f32, f32, f32)| c0 + vec2(q.0, q.1);
    let pts: Vec<_> = (0..=N).map(|k| on(k as f32 / N as f32 * TAU)).collect();
    for w in pts.windows(2) {
        let cs = (w[0].3 + w[1].3) * 0.5;
        let c = fade(mix(th.ink, th.a, 0.6), op * (0.1 + 0.13 * (cs + 1.)));
        two[(cs > 0.) as usize].line(at(&w[0]), at(&w[1]), 1.3 * w[0].2, c, c);
    }
    two
}

/// Orbit: the word being sung huge in the middle, the whole line on a tilted ring round it, which turns as it's sung: the
/// word always at its front, the rest coming round to it and going on past, each letter gone as it turns edge-on — none
/// ever seen from behind, back to front. Its path all the way round.
fn orbit(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    // (the orb: the word being sung, a new one popping in)
    let i = ln.sung();
    if !ln.leaving() && ln.x.big.map(|b| b.0) != Some(i) {
        ln.x.big = Some((i, fx.now));
    }
    // (turned to the word being sung, gliding on toward the next as it goes, as Cylinder's drum)
    let mid = |j: usize| ln.x.words.get(j).map(|w| (w[0] + w[1]) * 0.5);
    let j = i.unwrap_or(0);
    let here = mid(j).unwrap_or(0.);
    let target = -(here + if ln.leaving() || i.is_none() { 0. } else { mid(j + 1).map_or(0., |b| (b - here) * ln.p(j).clamp(0., 1.)) });
    if ln.x.off == 0. {
        ln.x.off = target + 0.5 * ln.x.r; // (it swings in as it comes)
    }
    ln.x.off += (target - ln.x.off) * fx.k(0.11);
    // (the ring's tilt: as far toward us as the stage's height has room for, rocking a little; the word then as large as
    // fits inside it)
    let tilt = ((fx.s.room.height() * 0.5 - ln.x.fs) / (ln.x.r * 1.1)).clamp(0.2, 0.7).asin();
    let word = ln.x.big.map(|(w, at)| orb(fx, ln, w, at, ln.x.r * tilt.sin() - 0.8 * ln.x.fs));
    let (x, th, now) = (&ln.x, fx.s.th, fx.now);
    let show = if ln.leaving() { 1. } else { ez(EASE, ln.since(fx.now) / 0.45) };
    let a = x.r * (1. + fx.kick * 0.04 + lp * 0.8);
    let (tau, roll) = (tilt * (0.97 + 0.03 * (now / 2.3).sin() as f32), -0.16 + 0.03 * (now / 3.1).sin() as f32);
    for c in &x.chs {
        let (px, py, k, cs, rot) = ring_at((c.at + x.off) * x.stretch / x.r, a, tau, roll, 1100.);
        let o = ((cs - 0.1) / 0.45).clamp(0., 1.) * (1. - lp) * show * edge(fx, px, py, reach(c, x.fs, k));
        // (past a quarter round: gone, whichever way it goes on)
        let o = if ((c.at + x.off) * x.stretch / x.r).abs() < PI * 0.5 { o } else { 0. };
        put.ch(fx, ln, c, x.fs, 200 + (cs * 4.).round() as i32, place(px, py, rot, cs.max(0.05) * k, k), o, th.ink(0.5));
    }
    // (its path: under the letters, by two thirds of one)
    let on = |t: f32| {
        let (px, py, k, cs, _) = ring_at(t, a, tau, roll, 1100.);
        (px, py + 0.68 * x.fs * k, k, cs)
    };
    let [back, front] = path(put.c0, th, &on, (1. - lp) * show);
    put.ink(100, back);
    put.ink(199, front);
    let said = match x.big {
        Some((Some(w), _)) => format!("1 ring {:.0} px across, the orb on word {}", 2. * x.r, w + 1),
        _ => format!("1 ring {:.0} px across, the orb waiting", 2. * x.r),
    };
    if let Some(e) = word {
        put.ink(150, e);
    }
    said
}

/// Atom: the line's words are electrons, small and upright on three crossing orbits round the middle; each, as it's sung,
/// flies in and is the nucleus, huge, till the next comes in and sends it back out, lit, to go on round.
fn atom(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let (s, th, now, x) = (fx.s, fx.s.th, fx.now, &ln.x);
    let (w, h) = (s.room.width(), s.room.height());
    let show = if ln.leaving() { 1. } else { ez([0.16, 1., 0.3, 1.], ln.since(fx.now) / 0.7) };
    let op = (1. - lp) * show;
    let grow = (0.7 + 0.3 * show) * (1. + fx.kick * 0.04 + lp * 0.8);
    let (ax, ay) = ((w * 0.42).min(h * 0.95) * grow, (h * 0.5 - 1.1 * x.fs) / 0.9 * grow);
    let on = |j: usize, t: f32| {
        let roll = [0., 1.05, -1.05][j] + 0.14 * (now / 5. + j as f64 * 2.1).sin() as f32;
        let (px, py, k, cs, _) = ring_at(t, 1., 0.34 + 0.05 * (now / 1.9 + j as f64 * 2.).sin() as f32, roll, 2.6);
        (px * ax, py * ay, k, cs)
    };
    let n = ln.d.words.len();
    let turn = |v: f64| (now * v % TAU as f64) as f32;
    for j in 0..3.min(n.max(1)) {
        let [back, front] = path(put.c0, th, &|t| on(j, t), op);
        put.ink(100, back);
        put.ink(100 + front.mark().min(1) as i32, front); // (both behind the words: nothing ever crosses the one being sung)
    }
    // each word: how far it's in the middle (in as it's sung, out as the next is), and where it is on its orbit
    let sung = ln.sung();
    let gone = if ln.leaving() { ez(EASE_IN, ln.gone_for(fx.now) / 0.55) } else { 0. };
    let em = |i: usize| ln.em(i);
    let t = |i: usize, size: f32, c: Color32| crate::lyrics::stage::caps(if em(i) { txt(&ln.d.words[i], size, Fam::Lyr(2), c).ls(-0.01) } else { txt(&ln.d.words[i], size, Fam::Lyr(0), c).ls(0.012).up() });
    let big = |i: usize| {
        let wd = t(i, x.big_fs, th.ink).width(&s.p);
        x.big_fs * (w * 0.7 / wd.max(1.)).min(1.)
    };
    let half = sung.map_or(vec2(0., 0.), |i| {
        let b = big(i);
        vec2(0.5 * t(i, b, th.ink).width(&s.p), 0.36 * b)
    });
    for i in 0..n {
        let next = if i + 1 < n { ln.tt(i + 1).0 } else { f64::INFINITY };
        let c = ln.after(ln.tt(i).0, 0.45, [0.2, 1.15, 0.35, 1.]) * (1. - ln.after(next, 0.55, EASE));
        let j = i % 3;
        let dir = if j == 1 { -1. } else { 1. };
        let each = n.div_ceil(3).max(1) as f32;
        let (px, py, k, cs) = on(j, dir * ((i / 3) as f32 / each * TAU + turn(0.34 + 0.05 * j as f64)) + j as f32 * 0.9 + 0.5);
        let near = (cs + 1.) * 0.5;
        let (small, bs) = (x.fs * (0.62 + 0.5 * k), big(i));
        let px_now = small + (bs - small) * c.max(0.) * (1. + 1.2 * gone);
        // (drawn from letters near the size they're seen at: crisp small, crisp large)
        let size = if px_now < (small * bs).sqrt() { x.fs } else { bs };
        let on_it = ln.p(i) > 0.;
        let g = t(i, size, th.ink).galley(&s.p);
        let sc = px_now / size;
        let hw = vec2(g.size().x * 0.5, 0.36 * size) * sc;
        let at = vec2(px, py) * (1. - c.clamp(0., 1.));
        // (one going behind the word being sung, or in front of it: away while it's there)
        let clear = if c > 0.02 { 1. } else { (((at.x.abs() - half.x - hw.x).max(0.) + (at.y.abs() - half.y - hw.y).max(0.)) / x.fs - 0.25).clamp(0., 1.) };
        let there = (0.3 + 0.6 * near) * clear * edge(fx, at.x, at.y, hw.y);
        let o = (there + (1. - there) * c.clamp(0., 1.)) * op.min(1. - gone);
        let rest = if on_it { th.a } else { crate::lyrics::stage::come(crate::fonts::to_come(if em(i) { th.a } else { th.ink }, th.ink(0.8), colr_dim(fx.look))) };
        let col = fade(mix(rest, if em(i) { th.a } else { th.ink }, c.clamp(0., 1.)), o);
        if col.a() == 0 {
            continue;
        }
        put.shown += letters(&ln.d.words[i]).len();
        let (c0, mid) = (put.c0, g.size() * 0.5);
        let mut e = Ink::on(&s.p);
        let to = |q: Pos2| c0 + at + (q.to_vec2() - mid) * sc;
        if crate::fonts::now().glow {
            e.halo(&g, false, &to, &|_| fade(th.a, 0.7 * col.a() as f32 / 255.));
        }
        e.plain(&g, &to, col);
        put.ink(if c > 0.5 { 250 } else { 150 + (near * 40.) as i32 }, e);
    }
    match sung {
        Some(w) => format!("3 orbits {:.0} px across, the nucleus word {}", 2. * ax, w + 1),
        None => format!("3 orbits {:.0} px across, the nucleus waiting", 2. * ax),
    }
}

/// Orbit's orb: the word being sung, huge in the middle — popping in as each comes, faint before the first, blown up and
/// away as the line goes. As large as fits inside the ring (`tall`: how far its front and back are from the middle, its
/// letters left out). Crisp, with no copies of itself round it: a glow or a blur made of them, at this size, shows as a
/// heap of grey ghosts (the user's picture, 16 Dec).
fn orb(fx: &Fx, ln: &Ln<X>, i: Option<usize>, at: f64, tall: f32) -> Ink {
    let (s, th) = (fx.s, fx.s.th);
    let mut e = Ink::on(&s.p);
    let j = i.unwrap_or(0);
    let Some(w) = ln.d.words.get(j) else { return e };
    let em = ln.em(j);
    let t = |size: f32| crate::lyrics::stage::caps(if em { txt(w, size, Fam::Lyr(2), th.a).ls(-0.01) } else { txt(w, size, Fam::Lyr(0), th.ink).ls(0.012).up() });
    let (mut size, room) = (ln.x.big_fs, s.room.width() * 0.86);
    let wd = t(size).width(&s.p);
    if wd > room {
        size *= room / wd;
    }
    // (its corners inside the ring: an ellipse, rolled a little — its -0.16 —, so one corner is nearer)
    let (x, y) = (0.5 * wd.min(room), 0.36 * size + 0.5 * wd.min(room) * 0.16);
    size /= (x / (ln.x.r - ln.x.fs)).hypot(y / tall.max(1.)).max(0.9) / 0.9;
    let g = t(size).galley(&s.p);
    let (mut k, mut al) = (1., if i.is_none() { 0.3 } else { 1. });
    if i.is_some() {
        let p = ez([0.2, 1.4, 0.4, 1.], ((fx.now - at) / 0.45) as f32);
        (k, al) = (0.3 + 0.7 * p, p.clamp(0., 1.));
    }
    if ln.leaving() {
        let p = ez(EASE_IN, ln.gone_for(fx.now) / 0.55);
        (k, al) = (1. + 1.4 * p, al * (1. - p));
    }
    let (c0, h) = (s.room.center(), g.size() * 0.5);
    let to = |q: Pos2| c0 + (q.to_vec2() - h) * k;
    if crate::fonts::now().glow {
        e.halo(&g, false, &to, &|_| fade(th.a, al)); // (Neon's own light, one soft picture: no copies)
    }
    e.plain(&g, &to, fade(if em { th.a } else { th.ink }, al));
    e
}

/// Cylinder: the line wrapped round a drum, which turns to face each word as it's sung, gliding on toward the next as it
/// goes; each word turned edge-on as it goes round, smaller and higher toward the back. The words are the drum: no glass,
/// rims or panel lines drawn round them, nor words seen through from behind (stuck on, 22 Dec: as the page had it).
fn cylinder(fx: &Fx, ln: &mut Ln<X>, lp: f32, put: &mut Put) -> String {
    let i = ln.sung().unwrap_or(0);
    let ai = ln.x.words.get(i).map_or(0., |w| w[0]);
    let next = if ln.leaving() { None } else { ln.x.words.get(i + 1).map(|w| w[0]) };
    let target = -(ai + next.map_or(0., |b| (b - ai) * ln.p(i).clamp(0., 1.))) - lp * 2.5;
    let k = fx.k(if ln.leaving() { 0.2 } else { 0.12 });
    ln.x.rot += (target - ln.x.rot) * k;
    let (x, s, th, c0) = (&ln.x, fx.s, fx.s.th, put.c0);
    // (the line fades in as it comes: the page's show)
    let show = if ln.leaving() { 1. } else { ez(EASE, ln.since(fx.now) / 0.5) };
    let rtl = crate::fonts::rtl(&ln.d.words.concat());
    for (j, wd) in x.words.iter().enumerate() {
        let a = wd[0] + x.rot;
        let c = a.cos();
        if c <= 0. {
            continue;
        }
        let depth = (1. - c) * x.r;
        let k = 1100. / (1100. + depth);
        let (cx, cy) = (a.sin() * x.r * k, -depth * 0.13 * k);
        let op = (0.12 + 0.88 * c.powf(1.5)) * (1. - lp) * edge(fx, cx, cy, (wd[1] * c).max(x.fs * 0.5) * k) * show;
        if op <= 0. {
            continue;
        }
        let g = ln.face(s, j, x.fs, false).galley(&s.p);
        let size = if ln.em(j) { 1.12 * x.fs } else { x.fs };
        let (sx, sy) = ((c * k).max(0.01), k);
        // (as Classic's words: lit by the sweep, the one being sung lifted and glowing)
        let (lit, dim) = if ln.em(j) || ln.d.rest { (th.a, fade(th.a, if ln.em(j) { 0.26 } else { 0.22 })) } else { (th.ink, fade(th.ink, 0.2)) };
        let dim = crate::lyrics::stage::come(crate::fonts::to_come(lit, dim, 0.3)); // (a colour face's: the page's mask)
        let l = if ln.d.rest {
            0.
        } else {
            let (a, b) = ln.turns(j, 0.3, [0.3, 1.6, 0.5, 1.]);
            a - b
        };
        let mut e = Ink::on(&s.p);
        let at = |q: Pos2| c0 + vec2(cx + q.x * sx, cy + q.y * sy);
        word(&mut e, &g, (g.size() * -0.5).to_pos2(), &at, size, Lit { prog: ln.p(j), lit, dim, rtl }, l, (l > 0.02).then(|| fade(th.a, 0.55 * l.min(1.))), op, th.a);
        put.ink((c * 8.).round() as i32 + 100, e);
        put.shown += 1;
    }
    format!("round a drum {:.0} px across", 2. * x.r)
}

// ---------- Ribbon: the line along a curve through space ----------

pub type V3 = [f32; 3];

pub fn dot3(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross3(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit3(a: V3) -> V3 {
    let l = a[0].hypot(a[1]).hypot(a[2]);
    let l = if l > 0. { l } else { 1. };
    [a[0] / l, a[1] / l, a[2] / l]
}
/// a·x + b·y
fn mix3(a: V3, b: V3, x: f32, y: f32) -> V3 {
    [a[0] * x + b[0] * y, a[1] * x + b[1] * y, a[2] * x + b[2] * y]
}
pub fn dist3(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// The ribbon's point `x` units along it (`t` the time, for its ripple): rippling through space without end (the page's
/// CURVES' banner, its shape the same).
fn rib_at(x: f32, t: f32) -> V3 {
    [x, 0.7 * (x * 0.42 + t * 0.5).sin() + 0.22 * (x * 1.1 - t * 0.8).sin(), 1.1 * (x * 0.3 + 1. + t * 0.35).sin()]
}

/// Which way the banner's letters' tops face where it runs `tt`.
fn up_at(tt: V3) -> V3 {
    unit3([-tt[0] * tt[1], 1. - tt[1] * tt[1], -tt[2] * tt[1]])
}

/// The banner measured out by its length (the page's curveTable): m + 1 points evenly along it, `len` px long all told.
pub struct Tab {
    pub p: Vec<V3>,
    pub m: usize,
    pub len: f32,
}

pub fn table(x0: f32, len: f32, unit: f32, t: f32) -> Tab {
    // (from x0 units along it, `len` px of it — its arc never shorter than its run, so x0 to x0 + len / unit holds it —,
    // in px from x0: as near to nothing as anywhere, however far along the song has come)
    let n = ((len / unit * 40.).ceil() as usize).max(16);
    let raw: Vec<V3> = (0..=n).map(|i| rib_at(x0 + len / unit * i as f32 / n as f32, t)).map(|v| [(v[0] - x0) * unit, v[1] * unit, v[2] * unit]).collect();
    let mut cum = vec![0f32; n + 1];
    for i in 1..=n {
        cum[i] = cum[i - 1] + dist3(raw[i], raw[i - 1]);
    }
    let m = n / 2;
    let (mut p, mut i) = (Vec::with_capacity(m + 1), 0);
    for j in 0..=m {
        let want = j as f32 / m as f32 * len;
        while i < n - 1 && cum[i + 1] < want {
            i += 1;
        }
        let d = cum[i + 1] - cum[i];
        let f = ((want - cum[i]) / if d != 0. { d } else { 1. }).min(1.);
        p.push(mix3(raw[i], raw[i + 1], 1. - f, f));
    }
    Tab { p, m, len }
}

/// The point `x` px along the banner (held at its ends): where, which way it runs (T), which way its letters' tops face
/// (U, square to T).
pub fn curve_at(tb: &Tab, x: f32) -> (V3, V3, V3) {
    let mf = tb.m as f32;
    let f = if tb.len != 0. { x / tb.len * mf } else { 0. };
    let f = f.clamp(0., mf - 1e-3);
    let i = (f.floor() as usize).min(tb.m - 1);
    let g = f - i as f32;
    let (a, b) = (tb.p[i], tb.p[i + 1]);
    let t = unit3([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
    let u = up_at(t);
    (mix3(a, b, 1. - g, g), t, unit3(mix3(u, t, 1., -dot3(u, t))))
}

/// The ribbon's own, kept from line to line: where it's measured from (x units along it), the camera's place on it (px
/// from there) and how fast it's moving, which way it looks.
#[derive(Default)]
struct Rib {
    on: bool,
    x0: f32,
    cam: f32,
    v: f32,
    rot: Option<[V3; 2]>,
}

/// Ribbon (the user's word, 19 Dec: "make the ribbon lyrics better and smoother and richer and with perfect
/// transitions"): the song along one silk ribbon rippling through space, without end — each line written on after the
/// one before, a gap between, followed close up by a camera gliding along it on a spring (never a jump): the line sung
/// going by to the left as the next comes in, both on the same ribbon. The camera turns smoothly to the singing (the way
/// the ribbon runs there to the right, its letters' tops up, a little from above, swaying); each letter a card on it,
/// mirrored from behind (the page's curvePlace); the band see-through with glowing edges, slow sheens of light running
/// along it as silk catches the light.
fn ribbon(st: &mut St, fx: &Fx, ink: &mut Ink, said: &mut String) {
    let (s, th, now) = (fx.s, fx.s.th, fx.now as f32);
    let (w, h) = (s.room.width(), s.room.height());
    let (unit, fs) = (0.17 * w, (h * 0.12).min(w * 0.11).min(92.) * s.ls);
    let key = [w.round(), h.round(), s.ls];
    let St { lines: Lines { cur, old }, rib } = st;
    let Some(c) = cur.as_mut() else { return };
    let mut old = old.as_mut().filter(|o| o.x.key == key);
    if c.x.key != key {
        // a line laid out: a gap on from the one before while it's on the ribbon, else a little ahead of the camera — a
        // ribbon of its own begun where there's none (the camera a screen and a half along it, room behind for its band)
        c.x = X { key, t0: fx.now, ..X::default() };
        c.x.set(s, &c.d, fs);
        if !rib.on {
            *rib = Rib { on: true, x0: (fx.now * 0.37 % 60.) as f32, cam: 1.6 * w, ..Rib::default() };
        }
        // (measured from 2 screens behind the camera again: what's further back is out of sight)
        let back = rib.cam - 2. * w;
        if back > 0. {
            let tb = table(rib.x0, rib.cam, unit, now);
            rib.x0 += curve_at(&tb, back).0[0] / unit;
            rib.cam -= back;
        }
        c.x.start = match old.as_deref_mut() {
            Some(o) => {
                o.x.start -= back.max(0.);
                o.x.start + o.x.len + 2.2 * fs
            }
            None => rib.cam + 0.45 * w,
        };
    }
    let lit_now = |ln: &mut Ln<X>| {
        let lit: Vec<bool> = ln.x.chs.iter().map(|c| ln.is_lit(c.w, c.k, c.n)).collect();
        for (ch, on) in ln.x.chs.iter_mut().zip(lit) {
            ch.lit = if on { ch.lit.or(Some(fx.now)) } else { None };
        }
    };
    lit_now(c);
    if let Some(o) = old.as_deref_mut() {
        lit_now(o);
    }
    // the camera: on a spring to the singing — a line's end to the next one's start a glide
    let to = c.x.start + sung_to(c);
    if crate::cursor::motion() {
        let (x, k, dt) = (rib.cam - to, 8.5, fx.dt);
        let e = (-k * dt).exp();
        (rib.cam, rib.v) = (to + (x + (rib.v + k * x) * dt) * e, (rib.v - k * (rib.v + k * x) * dt) * e);
    } else {
        (rib.cam, rib.v) = (to, 0.);
    }
    rib.cam = rib.cam.max(1.5 * w);
    // the ribbon this frame (it ripples: measured afresh), to a screen and a half past the camera and past the line
    let tb = table(rib.x0, (rib.cam + 1.6 * w).max(c.x.start + c.x.len + 0.6 * w), unit, now);
    let (o, ot, ou) = curve_at(&tb, rib.cam);
    let n3 = cross3(ot, ou);
    let tl = 0.2 + ((fx.now * 0.4).sin() * 0.08) as f32;
    let yaw = (fx.now * 0.27).sin() as f32 * 0.22;
    let ((st_, ct), (sy, cy)) = (tl.sin_cos(), yaw.sin_cos());
    let (ey0, ez0) = (mix3(ou, n3, ct, -st_), mix3(n3, ou, ct, st_));
    let want = [mix3(ot, ez0, cy, sy), ey0];
    let k = fx.k(0.1);
    let cam = match rib.rot {
        Some(r) if crate::cursor::motion() => [0, 1].map(|i| unit3(mix3(r[i], want[i], 1. - k, k))),
        _ => want,
    };
    rib.rot = Some(cam);
    let ex = cam[0];
    let ey = unit3(mix3(cam[1], ex, 1., -dot3(cam[1], ex)));
    let ez = cross3(ex, ey);
    let (eye, yc, grow) = (1100f32, -h * 0.04, 1. + fx.kick * 0.05);
    // (a point as the camera sees it: x, y on the screen, its depth, its scale)
    let view = |p: V3| -> [f32; 4] {
        let d = [(p[0] - o[0]) * grow, (p[1] - o[1]) * grow, (p[2] - o[2]) * grow];
        let z = dot3(d, ez);
        let k = eye / (eye * 0.25).max(eye - z);
        [dot3(d, ex) * k, -dot3(d, ey) * k + yc, z, k]
    };
    // (the ribbon turns over away from the camera: none round it, up to a turn and a half further off)
    let w2 = w * 0.5;
    let turn = |t: V3, u: V3, at: f32| -> V3 {
        let d = (at - rib.cam) / w2;
        let a = 2.4 * (1. - (-d * d * 1.5).exp()) * ((d * 1.3) as f64 + fx.now * 0.5).sin() as f32;
        mix3(u, cross3(t, u), a.cos(), a.sin())
    };
    let deep = fs * 25.;
    let depth_of = |z: f32| (1. + z / deep).clamp(0., 1.);
    // the band: 150 stretches, three screens' worth round the camera, a sheen of light running along it now and then
    let (n, bh) = (150, fs * 0.78);
    let span = w * 3.;
    let from = rib.cam - span / 2.;
    let pts: Vec<([f32; 4], [f32; 4], f32, f32)> = (0..=n)
        .map(|i| {
            let along = from + span * i as f32 / n as f32;
            let (p, t, u) = curve_at(&tb, along);
            let u = turn(t, u, along);
            let sheen = (0.5 + 0.5 * (TAU * (along / (1.4 * w) - now * 0.16)).cos()).powi(4);
            (view(mix3(p, u, 1., -bh)), view(mix3(p, u, 1., bh)), dot3(t, ex) * dot3(u, ey) - dot3(t, ey) * dot3(u, ex), sheen)
        })
        .collect();
    let mut put = Put { c0: s.room.center(), all: Vec::new(), shown: 0, soft: false };
    put.ink(50, band(th, &pts, &depth_of, 1., put.c0));
    // the letters: the line before still on the ribbon (fading over 1.8 s as it goes by), the line being sung
    let lines: Vec<(&Ln<X>, f32)> = old.as_deref().map(|o| (o, 1. - o.lp(fx.now, 1.8))).into_iter().chain([(&*c, 1.)]).collect();
    for (ln, keep) in lines {
        for ch in &ln.x.chs {
            let along = ln.x.start + ch.at;
            if (along - rib.cam).abs() > 1.4 * w {
                continue; // (out of sight)
            }
            let (p, t, u) = curve_at(&tb, along);
            let u = turn(t, u, along);
            let [px, py, z, k] = view(p);
            let (tx, ty, ux, uy) = (dot3(t, ex), dot3(t, ey), dot3(u, ex), dot3(u, ey));
            let face = tx * uy - ty * ux;
            // (lighting up from 22 % to full over .15 s)
            let lit = ch.lit.map_or(0., |l| 1. - (1. - (((fx.now - l) / 0.15) as f32).min(1.)).powi(2));
            let op = (if face > 0. { 0.3 + 0.7 * face.min(1.) } else { 0.04 + 0.12 * (-face).min(1.) }) * depth_of(z) * keep * (0.22 + 0.78 * lit);
            let zi = 200 + ((z / deep).clamp(-1., 1.) * 10.).round() as i32;
            put.ch(fx, ln, ch, fs, zi, [tx * k, -ty * k, -ux * k, uy * k, px, py], op * edge(fx, px, py, reach(ch, fs, k)), th.ink);
        }
    }
    *said = format!("Ribbon: {} letters, {:.0} px, along one ribbon {:.0} px from the singing, {} shown", c.x.chs.len(), fs, to - rib.cam, put.shown);
    put.paint(ink);
}

/// The band (the page's band canvas): each stretch's fill, its edges' glow (6 px) and its edges (1.4 px), shaded by which
/// way it faces — the far side's, in the second colour, first, so the near side lies over it.
fn band(th: Th, pts: &[([f32; 4], [f32; 4], f32, f32)], depth_of: &dyn Fn(f32) -> f32, ga: f32, c0: Pos2) -> Ink {
    let mut e = Ink::default();
    let p2 = |v: [f32; 4]| c0 + vec2(v[0], v[1]);
    for far in [true, false] {
        for kind in 0..3 {
            for w in pts.windows(2) {
                let ((a0, b0, f0, s0), (a1, b1, f1, s1)) = (w[0], w[1]);
                let (f, sheen) = ((f0 + f1) / 2., (s0 + s1) / 2.);
                if (f < 0.) != far {
                    continue;
                }
                let dp = depth_of((a0[2] + b0[2] + a1[2] + b1[2]) / 4.) * ga;
                let (col, m) = (if far { th.b } else { th.a }, f.abs().min(1.));
                if kind == 0 {
                    let c = fade(mix(col, th.ink, 0.35 * sheen), (if f >= 0. { 0.05 + 0.17 * m } else { 0.06 + 0.12 * m }) * dp * (0.8 + 1.2 * sheen));
                    if c.a() > 0 {
                        e.quad([p2(a0), p2(a1), p2(b1), p2(b0)], [c; 4]);
                    }
                } else {
                    let (wd, al) = if kind == 1 { (6., 0.16 * dp) } else { (1.4, (if f >= 0. { 0.5 + 0.45 * m } else { 0.3 }) * dp) };
                    let c = fade(mix(col, th.ink, 0.3 * sheen), al * (0.85 + 0.5 * sheen));
                    e.line(p2(a0), p2(a1), wd, c, c);
                    e.line(p2(b0), p2(b1), wd, c, c);
                }
            }
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_sings_at_the_top_and_winds_in() {
        let (x, y, sc) = spiral_at(0., 100., 10.);
        assert!(x.abs() < 1e-4 && (y + 90.).abs() < 1e-4 && (sc - 1.).abs() < 1e-6);
        // (a turn on: at the top again, e^(-2π·0.2) the size; a quarter turn: to the right)
        let (x, _, sc) = spiral_at(TAU, 100., 0.);
        assert!(x.abs() < 1e-3 && (sc - (-TAU * 0.2).exp()).abs() < 1e-5);
        assert!(spiral_at(PI / 2., 100., 0.).0 > 0.);
    }

    #[test]
    fn helix_brings_the_singing_to_the_front() {
        let a = helix_at(50., 0., 50., 100., 60., 0., 1100.);
        assert!(a.x.abs() < 1e-4 && a.y.abs() < 1e-4 && (a.cz - 1.).abs() < 1e-6 && (a.k - 1.).abs() < 1e-6);
        // (the other strand, half a turn round: at the back, smaller; a turn on down the column: a pitch lower)
        let b = helix_at(50., PI, 50., 100., 60., 0., 1100.);
        assert!(b.cz < -0.99 && b.k < 1.);
        let c = helix_at(50. + TAU * 100., 0., 50., 100., 60., 0., 1100.);
        assert!((c.y - 60.).abs() < 1e-2 && c.x.abs() < 1e-2, "{c:?}");
    }

    #[test]
    fn globe_turns_the_singing_to_face_us() {
        let [x, y, z, ex, _, _, ny] = globe_at(300., 300., 200., 0.5, 0.001, 0.);
        assert!(x.abs() < 1e-5 && y.abs() < 1e-5 && (z - 1.).abs() < 1e-5 && (ex - 1.).abs() < 1e-5 && (ny - 1.).abs() < 1e-5);
        // (further along: round to the right, and lower — south)
        let [x, y, ..] = globe_at(400., 300., 200., 0.5, 0.001, 0.);
        assert!(x > 0. && y < 0.);
    }

    #[test]
    fn rings_bring_their_front_down_and_near() {
        let (x, y, k, cs, rot) = ring_at(0., 300., 0.4, 0., 1100.);
        assert!(x.abs() < 1e-4 && y > 0. && (cs - 1.).abs() < 1e-6 && rot.abs() < 1e-6);
        let (_, yb, kb, csb, _) = ring_at(PI, 300., 0.4, 0., 1100.);
        assert!(yb < 0. && kb < k && csb < -0.99);
    }

    #[test]
    fn the_banner_is_measured_out_evenly() {
        let tb = table(3., 2000., 120., 0.);
        let each = 2000. / tb.m as f32;
        assert_eq!(tb.p.len(), tb.m + 1);
        assert!(tb.p.windows(2).all(|w| (dist3(w[0], w[1]) - each).abs() < each * 0.05));
        // (the letters' tops square to the way it runs; its ends held at its ends)
        let (_, t, u) = curve_at(&tb, 123.);
        assert!(dot3(t, u).abs() < 1e-4);
        assert!(dist3(curve_at(&tb, 5000.).0, tb.p[tb.m]) < 5.);
    }

    #[test]
    fn the_block_breaks_into_rows_that_fit() {
        let words = [[0., 100.], [130., 230.], [260., 360.]];
        assert_eq!(block_rows(&words, 1., 500.), vec![vec![0, 1, 2]]);
        assert_eq!(block_rows(&words, 1., 300.), vec![vec![0, 1], vec![2]]);
        assert_eq!(block_rows(&words, 0.5, 300.), vec![vec![0, 1, 2]]);
        // (a letter flies home past its place and settles)
        assert!(back_out(0.).abs() < 1e-6 && (back_out(1.) - 1.).abs() < 1e-6 && back_out(0.8) > 1.);
    }
}
