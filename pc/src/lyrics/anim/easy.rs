// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The looks the page draws with its CSS (and a hook or two): the easy to read ones — Lens, Pop, Drift, Wall,
// every word big and the one being sung on a block of colour —, Wave and Shatter (letter by letter), Tunnel and Cube
// (in depth). Each as index.html's rules for it have it: its sizes, its entrances,
// its transitions (on the song's clock, as the classic stage's), the line before kept a moment as it leaves.
use super::*;
use crate::ui::Th;
use std::sync::Arc;

/// The ones of these that keep the line before a moment as it goes (the page's LEAVING).
const LEAVING: [&str; 4] = ["Tunnel", "Cube", "Shatter", "Wall"];

#[derive(Default)]
pub struct St {
    lines: Lines<X>,
}

/// A line's own, kept from frame to frame: Lens's words gliding (each word's numbers: where, how big,
/// turned, how seen…), Lens's row and the lines beside it; Shatter's shards.
#[derive(Default)]
pub struct X {
    g: Vec<[Glide; 6]>,
    row: Glide,
    dy: Glide,
    glass: Vec<Shard>,
}

/// A shard of a word's glass (Shatter): its word, its outline and middle as shares of the word's box, which way from
/// where the word cracks it lies and how far (in the box's heights), how big it is, and its own random numbers.
struct Shard {
    w: usize,
    poly: Vec<Pos2>,
    c: Pos2,
    dir: eframe::egui::Vec2,
    d: f32,
    size: f32,
    r: [f32; 8],
}

pub fn draw(st: &mut St, fx: &Fx, ink: &mut Ink, said: &mut String) {
    st.lines.step(fx, LEAVING.contains(&fx.look), if fx.look == "Shatter" { 1.75 } else { 0.7 });
    let Lines { cur, old } = &mut st.lines;
    if let Some(o) = old {
        fx.in_room(o.room, |fx| one(fx, ink, o, &mut String::new()));
    }
    if let Some(c) = cur {
        one(fx, ink, c, said);
    }
}

fn one(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    match fx.look {
        "Lens" => lens(fx, ink, ln, said),
        "Pop" => pop(fx, ink, ln, said),
        "Drift" => drift(fx, ink, ln, said),
        "Wall" => wall(fx, ink, ln, said),
        "Wave" => wave(fx, ink, ln, said),
        "Shatter" => shatter(fx, ink, ln, said),
        "Tunnel" => tunnel(fx, ink, ln, said),
        _ => cube(fx, ink, ln, said),
    }
}

// ---------- what they share ----------

/// Word i's colours, lit and still to come, as the look has them (the poster looks' to come brighter, their accent word
/// in the line's face; a break's dots in the accent) — under a colour face, still to come at 30 % (the page's mask).
fn colors(th: Th, ln: &Ln<X>, i: usize, look: &str) -> (Color32, Color32) {
    let (em, rest) = (ln.em(i), ln.d.rest);
    let (lit, dim) = match look {
        "Lens" | "Pop" | "Drift" | "Wall" if em => (th.a, fade(th.a, 0.45)),
        "Lens" | "Pop" | "Drift" if rest => (th.a, fade(th.ink, 0.42)),
        "Wall" if rest => (th.a, fade(th.a, 0.22)),
        "Lens" | "Pop" | "Drift" | "Wall" => (th.ink, fade(th.ink, 0.42)),
        _ if em || rest => (th.a, fade(th.a, if em { 0.26 } else { 0.22 })),
        _ => (th.ink, fade(th.ink, 0.2)),
    };
    (lit, crate::lyrics::stage::come(crate::fonts::to_come(lit, dim, 0.3)))
}

/// The poster looks' word being sung, on its block: the page's background colour — a colour face's black (the page's
/// brightness(0): its own colours on the accent couldn't be read).
fn on_block(th: Th) -> Color32 {
    if crate::fonts::colr() { Color32::BLACK } else { th.bg }
}

/// The page's .w.now > span lift as word i is sung (.3 s, springy) — none on a break's dots, as Classic has it.
fn lift(ln: &Ln<X>, i: usize) -> f32 {
    if ln.d.rest {
        return 0.;
    }
    let (a, b) = ln.turns(i, 0.3, [0.3, 1.6, 0.5, 1.]);
    a - b
}

/// Its glow then (drop-shadow .22em of the accent at 55 %).
fn glow(th: Th, l: f32) -> Option<Color32> {
    (l > 0.02).then(|| fade(th.a, 0.55 * l.min(1.)))
}

/// What a lit pair's words are alight in (the page's .fp-glow drop-shadow: word()).
fn tubes(th: Th) -> Color32 {
    th.a
}

/// Word i is the one being sung (not a break's dot).
fn sung_now(ln: &Ln<X>, i: usize) -> bool {
    let p = ln.p(i);
    !ln.d.rest && p > 0. && p < 1.
}

/// The poster looks' block under the word being sung, as it is now: how far it has swept in (.3 s from the word's
/// start; gone at once after it).
fn poster_in(ln: &Ln<X>, i: usize) -> f32 {
    if !sung_now(ln, i) {
        return 0.;
    }
    ln.after(ln.tt(i).0, 0.3, [0.2, 0.9, 0.3, 1.15])
}

/// That block, on the word's box `bx` (from `pad` in), turned -2.5° and swept in to `k` from its start (its
/// right, read right to left: `from_right`), through `at`.
#[allow(clippy::too_many_arguments)]
fn poster_block(ink: &mut Ink, th: Th, bx: Rect, pad: f32, em: f32, k: f32, from_right: bool, at: &dyn Fn(Pos2) -> Pos2) {
    if k <= 0.001 {
        return;
    }
    let r = Rect::from_min_max(pos2(bx.left() + pad - 0.14 * em, bx.top() + 0.04 * em), pos2(bx.right() + 0.14 * em, bx.bottom()));
    let o = pos2(if from_right { r.right() } else { r.left() }, r.center().y);
    let m = M4::rz(-2.5).then(M4::s(k, 1., 1.)).about2(o);
    block(ink, r, 0.12 * em, th.a, (0.1 * em, 0.45 * em, fade(th.a, 0.45)), &|q| at(m.at(q)));
}

/// The line as Classic lays it out (as big as fits up to 15 % of the window's height and `tall` of the stage's — `short`
/// on a very short window), its words or their letters measured, aligned as the lyrics are, from `x0`, `w` wide.
fn classic_flow(fx: &Fx, ln: &Ln<X>, poster: bool, lettered: bool, (short, tall): (f32, f32), x0: f32, w: f32) -> Flow {
    let s = fx.s;
    let w100 = widths100(s, ln, poster, lettered);
    let h = s.room.height() * if s.win.y <= 400. { short } else { tall };
    flow(s, ln, fx.gap(), &w100, x0, w, most(s, 0.15, 150., 0.095, 80.), h, poster, true, s.al)
}

/// A word's letters on its row (the page's letter spans side by side, right to left in a line that reads so): each
/// one's galley and its top left.
fn letters_at(s: &Stage, ln: &Ln<X>, i: usize, f: &Flow) -> Vec<(Arc<Galley>, Pos2)> {
    let em = ln.em(i);
    let base = f.at[i].y + baseline(&ln.face(s, i, f.px, false).galley(&s.p));
    let gs: Vec<Arc<Galley>> = letters(&ln.d.words[i]).iter().map(|c| face(s, c, em, f.px).galley(&s.p)).collect();
    let mut x = if f.rtl { f.bx[i].right() } else { f.at[i].x };
    gs.into_iter()
        .map(|g| {
            let w = g.size().x;
            if f.rtl {
                x -= w;
            }
            let at = pos2(x, base - baseline(&g));
            if !f.rtl {
                x += w;
            }
            (g, at)
        })
        .collect()
}

// ---------- light, for these looks to share ----------

/// A point of light `r` across: a soft halo round a hard bright core.
fn dot(ink: &mut Ink, c: Pos2, r: f32, col: Color32) {
    if r < 0.25 || col.a() == 0 {
        return;
    }
    for (k, a) in [(1., 0.45), (0.3, 1.)] {
        let rim: Vec<(Pos2, Color32)> = (0..8).map(|j| (c + vec2((j as f32 * TAU / 8.).cos(), (j as f32 * TAU / 8.).sin()) * r * k, Color32::TRANSPARENT)).collect();
        ink.fan((c, fade(col, a)), &rim);
    }
}

/// A soft round light (an oval `rx` by `ry` round `c` in its own space, through `at`): bright in the middle, gone at the rim.
fn light(ink: &mut Ink, c: Pos2, rx: f32, ry: f32, col: Color32, at: &dyn Fn(Pos2) -> Pos2) {
    if col.a() < 2 || rx < 1. || ry < 1. {
        return;
    }
    disc(ink, &[0., 0.4, 0.75, 1.], 20, &|u, v| fade(col, (1. - u.hypot(v)).max(0.).powi(2)), &|u, v| at(pos2(c.x + u * rx, c.y + v * ry)));
}

/// A look's whole entrance, 0…1 over its first second (what its lights fade in by).
fn e_all(since: f32) -> f32 {
    (since / 0.8).clamp(0., 1.)
}

/// An oval's band `w` wide round `c` (its radius `rx` by `ry`), soft at both edges, through `at`.
fn band(ink: &mut Ink, c: Pos2, rx: f32, ry: f32, w: f32, col: Color32, at: &dyn Fn(Pos2) -> Pos2) {
    if col.a() < 2 || rx < 1. {
        return;
    }
    let side = |d: f32, k: f32| -> Vec<(Pos2, Color32)> {
        (0..36).map(|j| j as f32 * TAU / 36.).map(|a| (at(pos2(c.x + a.cos() * (rx + d), c.y + a.sin() * (ry + d * ry / rx))), fade(col, k))).collect()
    };
    let mid = side(0., 1.);
    ink.ring(&side(-w, 0.), &mid);
    ink.ring(&mid, &side(w, 0.));
}

/// Points of light hanging in the air, each at its own depth (the same ones each time): `n` over `area`, spread `z.0`…`z.1`
/// in depth, through `m`; they swim a little, twinkle, and rise at `up` (shares of the area a second; 0 hangs them).
#[allow(clippy::too_many_arguments)]
fn motes(ink: &mut Ink, fx: &Fx, seed: u64, n: usize, area: Rect, z: (f32, f32), m: &M4, col: Color32, up: f32, size: f32) {
    let t = if crate::cursor::motion() { fx.now as f32 } else { 0. };
    for k in 0..n {
        let mut r = Rng::new(seed.wrapping_add(k as u64 * 7919));
        let (x0, y0, zz, sp, ph, tw, sz) = (r.f(0., 1.), r.f(0., 1.), r.f(z.0, z.1), r.f(0.5, 1.5), r.f(0., TAU), r.f(0.5, 1.6), r.f(0.5, 1.5));
        let yy = (y0 - t * up * sp).rem_euclid(1.);
        let x = area.left() + area.width() * (x0 + 0.03 * (t * 0.3 * sp + ph).sin());
        let y = area.top() + area.height() * (yy + if up == 0. { 0.03 * (t * 0.23 * sp + ph).cos() } else { 0. });
        let v = m.v(x, y, zz);
        if v[3] < 0.1 {
            continue;
        }
        let a = (0.3 + 0.7 * (t * tw + ph).sin().powi(2)) * if up == 0. { 1. } else { (yy * std::f32::consts::PI).sin() };
        dot(ink, pos2(v[0] / v[3], v[1] / v[3]), size * sz / v[3], fade(col, a));
    }
}

// ---------- the poster looks ----------

/// Pop's spring, `t` seconds after it's let go: 0…1, a quick overshoot (13 % past, at .12 s) that settles by .3 s — a
/// damped spring's own curve, no wobble after. Less motion: at once.
fn pop_spring(t: f64) -> f32 {
    if !crate::cursor::motion() {
        return (t >= 0.) as u8 as f32;
    }
    if t <= 0. {
        return 0.;
    }
    let (z, w, t) = (0.55f32, 32f32, t as f32);
    let wd = w * (1. - z * z).sqrt();
    1. - (-z * w * t).exp() * ((wd * t).cos() + z * w / wd * (wd * t).sin())
}

#[cfg(test)]
mod pop_tests {
    #[test]
    fn pop_springs_past_once_and_settles() {
        let x = |ms: u32| super::pop_spring(ms as f64 / 1000.);
        assert_eq!((x(0), super::pop_spring(f64::NEG_INFINITY)), (0., 0.));
        let (peak, at) = (0..400).map(|ms| (x(ms), ms)).fold((0f32, 0), |a, b| if b.0 > a.0 { b } else { a });
        assert!((1.1..1.15).contains(&peak) && (100..140).contains(&at), "{peak} at {at} ms");
        assert!((300..3000).all(|ms| (x(ms) - 1.).abs() < 0.02), "settled by .3 s, no wobble after");
    }
}

/// Pop: the words not sung yet a little small and faint; each pops up full as it's sung — on a tile of the mood's colour,
/// the word and its tile one piece, springing up a size and tipped, in front of the rest; full size once it's been —,
/// and a word with an emoji of its own (fire, love, moon, dil…) pops its emoji up by it.
fn pop(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let w = s.room.width().min(1500.);
    // (Classic's layout, with a tenth of an em more between the words: a popped word's tile clear of the next)
    let w100 = widths100(s, ln, true, false);
    let h = s.room.height() * if s.win.y <= 400. { 0.92 } else { 0.58 };
    let f = flow(s, ln, fx.gap() + 0.1, &w100, s.room.left(), w, most(s, 0.15, 150., 0.095, 80.), h, true, true, s.al);
    beside(s, ln, ink, &f, s.room.left(), w, 1., 0., ln.since(fx.now), &|q| q);
    let n = ln.d.words.len();
    let sung: Vec<bool> = (0..n).map(|i| sung_now(ln, i)).collect();
    for i in (0..n).filter(|&i| !sung[i]).chain((0..n).filter(|&i| sung[i])) {
        let g = ln.face(s, i, f.px, true).galley(&s.p);
        let (lit, dim) = colors(th, ln, i, "Pop");
        let (bx, now, em) = (f.bx[i], sung[i], f.px);
        // (.86 till it's sung, 1.08 and tipped 2.5° while it is, 1 after: each change on the spring)
        let (t0, t1) = ln.tt(i);
        let (a, b) = (pop_spring(ln.t - t0), pop_spring(ln.t - t1.max(t0 + 0.05)));
        let k = 0.86 + 0.22 * a - 0.08 * b;
        let m = M4::rz(-2.5 * (a - b)).then(M4::s(k, k, 1.)).about2(bx.center());
        let at = |q: Pos2| m.at(q);
        if now {
            let r = Rect::from_min_max(pos2(bx.left() - 0.14 * em, bx.top() + 0.04 * em), pos2(bx.right() + 0.14 * em, bx.bottom()));
            block(ink, r, 0.12 * em, th.a, (0.1 * em, 0.45 * em, fade(th.a, 0.45)), &at);
        }
        let lt = if now { Lit::one(on_block(th)) } else { Lit { prog: ln.p(i), lit, dim, rtl: f.rtl } };
        word(ink, &g, f.at[i], &at, f.px, lt, 0., None, 1., if now { Color32::TRANSPARENT } else { tubes(th) });
    }
    // (the emoji over it all, at its word's top right corner — or, where that would cover another word or the lines
    // before and after, or leave the stage, at the first of its sides and other corners that's clear; none clear: none)
    let (mut emo, emoji_on, em) = (0, fx.emoji && !ln.d.rest, f.px);
    let mut busy: Vec<Rect> = (0..n).map(|j| ln.face(s, j, em, true).galley(&s.p).mesh_bounds.translate(f.at[j].to_vec2()).expand(0.05 * em)).collect();
    for (t, y, k) in [(crate::lyrics::stage::caps(txt(&ln.d.prev, f.sp, Fam::Lyr(2), th.ink)), f.prev_y, f.sp), (crate::lyrics::stage::caps(txt(&ln.d.next, f.sn, Fam::Lyr(0), th.ink).ls(0.04).up().ws(crate::fonts::now().ws)), f.next_y, f.sn)] {
        if !t.s.trim().is_empty() && s.kit > 0. {
            let g = t.max(w).galley(&s.p);
            busy.push(Rect::from_min_size(pos2(s.room.left() + (w - g.size().x) * s.al, y - 0.5 * g.size().y), g.size()).expand(0.1 * k));
        }
    }
    let stage = s.room.shrink(0.1 * em);
    for i in (0..n).filter(|_| emoji_on) {
        let (Some(e), bx) = (emoji_of(&ln.d.words[i]), f.bx[i]) else { continue };
        let spots = [
            (pos2(bx.right() - 0.1 * em, bx.top() - 0.15 * em), true),
            (pos2(bx.right() + 0.5 * em, bx.center().y), false),
            (pos2(bx.right() - 0.1 * em, bx.bottom() + 0.15 * em), true),
            (pos2(bx.left() - 0.5 * em, bx.center().y), false),
            (pos2(bx.left() + 0.1 * em, bx.top() - 0.15 * em), true),
        ];
        let clear = |c: &Pos2| {
            let r = Rect::from_center_size(*c, vec2(0.8, 0.96) * em);
            stage.contains_rect(r) && busy.iter().enumerate().all(|(j, b)| j == i || !b.intersects(r))
        };
        // (a corner kept on the stage: moved in along its own word's top or foot, as on a phone's narrow rows)
        let Some(c) = spots.into_iter().map(|(c, corner)| if corner { pos2(c.x.min(stage.right() - 0.4 * em).max(stage.left() + 0.4 * em), c.y) } else { c }).find(clear) else { continue };
        emo += 1;
        let t0 = ln.tt(i).0;
        let on = pop_spring(ln.t - t0);
        let up = bob((ln.t - t0) as f32 - 0.5, 2.4);
        emoji(s, ink, e, 0.8 * em, c - vec2(0., 0.08 * em * up), -30. + 38. * on - 10. * up, on, 1., &|q| q);
    }
    *said = format!("Pop: {} words in {} rows, {:.0} px, {emo} with an emoji", ln.d.words.len(), f.rows, f.px);
}

/// Drift: the line's words hanging in the air, each at its own depth (fitted into the stage's middle 84 %) — the near
/// ones a little bigger, the far ones smaller and fainter —, all drifting slowly, the near ones more than the far; the
/// word being sung comes forward on its block.
fn drift(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let w = s.room.width().min(1500.);
    // (laid out as Classic, with a little more room between the words: room for their depths)
    let h = s.room.height() * if s.win.y <= 400. { 0.86 } else { 0.54 };
    let f = flow(s, ln, fx.gap() + 0.16, &widths100(s, ln, true, false), s.room.left() + 0.08 * w, 0.84 * w, most(s, 0.15, 150., 0.095, 80.), h, true, true, s.al);
    let since = ln.since(fx.now);
    beside(s, ln, ink, &f, s.room.left(), w, 1., 0., since, &|q| q);
    // (each word's depth, as how big it's seen there: spread evenly, never two alike side by side. Seen from d away, a word
    // seen k times as big is d (1 - 1/k) nearer; each on its own line of sight, so it's seen where the line lays it out)
    let u0 = Rng::new(ln.seed).f(0., 1.);
    let size = |i: usize| lerp(0.86, 1.06, (u0 + i as f32 * 0.618_034).fract());
    let d = 7. * f.px;
    let z = |k: f32| d * (1. - 1. / k);
    // (the drift: each word sliding slowly, the nearer the more — the farthest not at all —, and the whole a little; less
    // motion: still)
    let t = fx.now as f32;
    let sw = |p: f32, ph: f32| if crate::cursor::motion() { (t * TAU / p + ph).sin() } else { 0. };
    let par = vec2(0.14 * sw(26., 0.), 0.07 * sw(19., 1.3));
    let all = vec2(0.05 * sw(23., 0.4), 0.035 * sw(17., 2.1)) * f.px;
    let mut ws: Vec<(usize, f32, f32, f32, f32)> = (0..ln.d.words.len())
        .map(|i| {
            // (in from the depth, one after another; the one being sung comes forward, and goes back once it's sung)
            let e = ez([0.25, 0.8, 0.3, 1.], (since - i as f32 * 0.045) / 0.7);
            let (a, b) = ln.turns(i, 0.5, [0.25, 0.8, 0.3, 1.]);
            let (k, l) = (size(i), (a - b).clamp(0., 1.));
            (i, k, l, e, lerp(z(k), z(1.1), l) - 2. * f.px * (1. - e))
        })
        .collect();
    ws.sort_by(|p, q| p.4.total_cmp(&q.4)); // (the far ones first)
    for &(i, k, l, e, zz) in &ws {
        let g = ln.face(s, i, f.px, true).galley(&s.p);
        let (lit, dim) = colors(th, ln, i, "Drift");
        let (bx, now_w) = (f.bx[i], sung_now(ln, i));
        let mut r = Rng::new(ln.seed ^ (i as u64 + 1).wrapping_mul(0x2545_F491_4F6C_DD1D));
        let own = vec2(0.035 * sw(r.f(9., 15.), r.f(0., TAU)), 0.03 * sw(r.f(11., 17.), r.f(0., TAU))) * f.px;
        let sc = d / (d - zz);
        let c = bx.center() + (par * (z(k) - z(0.86)) + all + own + vec2(0., 0.4 * f.px * (1. - e))) * sc;
        let at = |q: Pos2| c + (q - bx.center()) * sc;
        // (the far ones fainter, every one sharp; the one being sung dark where its block has swept in under it)
        let al = lerp(0.7, 1., (k - 0.86) / 0.2).max(l) * e.clamp(0., 1.);
        let k_in = poster_in(ln, i);
        poster_block(ink, th, bx, 0., f.px, k_in, f.rtl, &at);
        let lt = if now_w { Lit { prog: k_in, lit: on_block(th), dim: lit, rtl: f.rtl } } else { Lit { prog: ln.p(i), lit, dim, rtl: f.rtl } };
        word(ink, &g, f.at[i], &at, f.px, lt, 0., None, al, if now_w { Color32::TRANSPARENT } else { tubes(th) });
    }
    let (near, far) = ws.iter().fold((0f32, 9f32), |(a, b), w| (a.max(w.1), b.min(w.1)));
    *said = format!("Drift: {} words in {} rows, {:.0} px, seen {far:.2} to {near:.2} as big", ln.d.words.len(), f.rows, f.px);
}

/// Lens: the line in one row through a magnifying glass — the word being sung nearest, big in the middle; the others
/// smaller, fainter and turned away the further off they are; the row gliding along (the page's lensFocus).
/// Its sizes for the word on `k` of words `w` wide at 1 em (`px`; with `gap` between): the sung word's fit and the
/// others', each word's middle along the row, the row's width, and the row's move to put the sung word in the middle of
/// a `deck` that wide.
pub fn lens_lay(w: &[f32], gap: f32, k: usize, deck: f32, px: f32) -> (f32, f32, Vec<f32>, f32, f32) {
    let n = w.len();
    let d = |i: usize| (i as f32 - k as f32).abs();
    let z = |i: usize, fit: f32, rest: f32| (1.75 - d(i).min(3.) * 0.32) * if i == k { fit } else { rest };
    let width = |fit: f32, rest: f32| (0..n).map(|i| w[i] * z(i, fit, rest)).sum::<f32>() + gap * n.saturating_sub(1) as f32;
    let mut fit = (deck * 0.9 / (w[k] * 1.75).max(1e-3)).min(1.);
    let (safe, floor, gaps) = (deck * 0.9, if deck < 600. { 0.45 } else { 0.6 }, gap * n.saturating_sub(1) as f32);
    let (w1, wk) = (width(fit, 1.), w[k] * 1.75 * fit);
    let others = w1 - wk - gaps;
    let mut rest = 1.;
    if w1 > safe && others > 0. {
        rest = ((safe - wk - gaps) / others).min(1.).max(floor);
        if rest == floor && n <= 6 {
            fit *= ((safe - gaps - floor * others) / wk).min(1.).max(0.7);
        }
    }
    let mut xs = Vec::with_capacity(n);
    let mut x = 0.;
    for i in 0..n {
        let ww = w[i] * z(i, fit, rest);
        xs.push(x + ww * 0.5);
        x += ww + gap;
    }
    let big = x - gap;
    let half = safe * 0.5 - z(k, fit, rest) * px * 0.14;
    let (lo, hi) = ((half - big).min(-half), (half - big).max(-half));
    let tr = (-xs[k]).clamp(lo, hi);
    (fit, rest, xs, big, tr)
}

fn lens(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let (p, dw, n) = (&s.p, s.room.width().min(1500.), ln.d.words.len());
    let phone = s.win.x <= 720.;
    let px = (s.win.y * if phone { 0.07 } else { 0.1 }).min(s.room.width() / 10.) * s.ls;
    let all = ln.d.words.concat();
    let (lh, rtl) = (crate::fonts::cur_lh(&all), crate::fonts::rtl(&all));
    // (its words at 1 px: right to left, the row's first word on the right)
    let w100 = widths100(s, ln, true, false);
    let order: Vec<usize> = if rtl { (0..n).rev().collect() } else { (0..n).collect() };
    let w1: Vec<f32> = order.iter().map(|&i| w100[i] / 100. * px).collect();
    let gap = fx.gap() * px;
    let k = ln.k();
    let kk = order.iter().position(|&i| i == k).unwrap_or(0);
    let (fit, rest, xs, big, tr) = lens_lay(&w1, gap, kk, dw, px);
    let z = |i: usize| (1.75 - (i as f32 - k as f32).abs().min(3.) * 0.32) * if i == k { fit } else { rest };
    let zmax = (0..n).map(z).fold(1f32, f32::max);
    let now = fx.now;
    // (a new line's words: in from where they'd be at the size the line had before Lens sized it, every one far off)
    if ln.x.g.len() != n {
        let z0 = 0.79 * fx.css_px(&ln.d) / px;
        let mut x = 0.;
        let mut g = vec![[Glide::default(); 6]; n];
        for (j, &i) in order.iter().enumerate() {
            let ww = w1[j] * z0;
            g[i] = [Glide::snap(x + ww * 0.5), Glide::snap(z0), Glide::snap(-39.), Glide::snap(0.49), Glide::default(), Glide::default()];
            x += ww + gap;
        }
        ln.x.g = g;
        ln.x.row = Glide::snap(0.);
        ln.x.dy = Glide::snap(0.);
    }
    let gl = [0.2, 0.8, 0.2, 1.];
    for (j, &i) in order.iter().enumerate() {
        let d = (i as f32 - k as f32).abs();
        let side = if i < k { -1. } else { 1. };
        let g = &mut ln.x.g[i];
        g[0].go(xs[j], now, 0.4, gl);
        g[1].go(z(i), now, 0.4, gl);
        g[2].go(side * d.min(3.) * -13., now, 0.4, EASE);
        g[3].go(1. - d.min(4.) * 0.17, now, 0.4, EASE);
    }
    ln.x.row.go(tr, now, 0.5, gl);
    ln.x.dy.go((lh * px - zmax * lh * px) * 0.5, now, 0.4, gl);
    // the deck: the row in the middle, the lines before and after (clear of the fade at its sides) moved apart for it
    let (sp, sn) = ((0.024 * s.win.x).clamp(18., 32.) * s.ls, (0.024 * s.win.x).clamp(16., 34.) * s.ls);
    let (mb, mt, ch) = (0.018 * s.win.y, 0.034 * s.win.y, lh * px);
    let above = s.kit * (1.1 * sp + mb);
    let top = s.room.center().y - (above + ch + s.kit * (mt + 1.1 * sn + crate::lyrics::stage::under::kit_room(ln.idx, sn))) * 0.5 + above;
    let cy = top + ch * 0.5;
    let from = ink.mark();
    let dy = ln.x.dy.get(now);
    beside_at(s, ln, ink, [top - mb - 0.55 * sp, top + ch + mt + 0.55 * sn, sp, sn], s.room.left() + 0.04 * dw, 0.92 * dw, 1., dy, ln.since(now), &|q| q);
    let row_x = s.room.left() + dw * 0.5 + ln.x.row.get(now);
    let eye = M4::eye(900.).about2(pos2(row_x + big * 0.5, cy));
    for i in 0..n {
        let [gx, gz, gr, go, _, _] = ln.x.g[i].map(|g| g.get(now));
        let zt = z(i);
        let size = zt * px;
        let g = ln.face(s, i, size, true).galley(p);
        let gsz = g.size();
        let bx = Rect::from_center_size(Pos2::ZERO, vec2(gsz.x, lh * size));
        let m = eye.then(M4::t(row_x + gx, cy, 0.).then(M4::ry(gr)).then(M4::s(gz / zt, gz / zt, 1.)));
        let at = |q: Pos2| m.at(q);
        let (lit, dim) = colors(th, ln, i, "Lens");
        let now_w = sung_now(ln, i);
        let o = pos2(-gsz.x * 0.5, -gsz.y * 0.5);
        let k_in = poster_in(ln, i);
        poster_block(ink, th, bx, 0., size, k_in, rtl, &at);
        let lt = if now_w { Lit { prog: k_in, lit: on_block(th), dim: lit, rtl } } else { Lit { prog: ln.p(i), lit, dim, rtl } };
        word(ink, &g, o, &at, size, lt, lift(ln, i), None, go, if now_w { Color32::TRANSPARENT } else { tubes(th) });
    }
    // (what a long line can't fit fades at the deck's sides, never cut in half)
    let (l, r, e) = (s.room.left(), s.room.left() + dw, 0.04 * dw);
    ink.mask(from, |q| ((q.x - l) / e).clamp(0., 1.) * ((r - q.x) / e).clamp(0., 1.));
    *said = format!("Lens: on word {} of {n}, {:.0} px there (the rest {:.0}%), the row at {:+.0}", k + 1, z(k) * px, rest * 100., tr);
}

// ---------- Wall ----------

/// Wall's rows: a word or two a row — two short words share one (their letters together no more than 9, or 12 in a line
/// of more than 8 words), a long one stands alone, a break's dots all on one. `wide`: a wide stage's rows, as many words
/// a row as that many letters hold.
pub fn wall_rows(words: &[String], rest: bool, wide: Option<usize>) -> Vec<Vec<usize>> {
    let (room, most) = wide.map_or((if words.len() > 8 { 12 } else { 9 }, 2), |r| (r, usize::MAX));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for (i, w) in words.iter().enumerate() {
        match rows.last_mut() {
            Some(r) if rest || (r.len() < most && r.iter().map(|&j| words[j].chars().count()).sum::<usize>() + w.chars().count() <= room) => r.push(i),
            _ => rows.push(vec![i]),
        }
    }
    rows
}

/// Wall: the line set as a poster wall — a word or two a row (more on a wide stage), big, the rows tight and a little
/// staggered — floating in space on two slow swings of their own (in step from line to line); the word being sung comes
/// off it towards you on a
/// block of the mood's colour; the next line's wall is laid in row after row from the depth as the old one slides up
/// and away.
fn wall(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let (p, dw, rest) = (&s.p, s.room.width().min(1500.), ln.d.rest);
    let cw = 0.9 * dw;
    let cur_l = s.room.left() + (dw - cw) * s.al;
    let all = ln.d.words.concat();
    let (lh, rtl) = (crate::fonts::cur_lh(&all), crate::fonts::rtl(&all));
    let (w100, gap) = (widths100(s, ln, true, false), fx.gap());
    // (how high the line's letters stand over their baseline and how far below it they reach, in ems — whatever the face
    // or the script; the rows as tight as a poster's: that and a little between, never further apart than the face's lines)
    let (asc, desc) = (0..ln.d.words.len()).map(|i| ln.face(s, i, 100., true).galley(p)).filter(|g| g.mesh_bounds.is_finite()).fold((0f32, 0f32), |(a, d), g| {
        let b = baseline(&g);
        (a.max((b - g.mesh_bounds.min.y) / 100.), d.max((g.mesh_bounds.max.y - b) / 100.))
    });
    let lh = (asc + desc + 0.16).min(lh);
    // (a row of two too wide for the wall: one under the other)
    let row_w = |r: &Vec<usize>, px: f32| r.iter().map(|&i| w100[i] / 100. * px).sum::<f32>() + gap * px * (r.len() - 1) as f32;
    let split = |r: &Vec<usize>, px: f32| r.len() > 1 && row_w(r, px) > cw - 0.24 * px;
    let tall_of = |rows: &[Vec<usize>], px: f32| rows.iter().map(|r| if split(r, px) { r.len() } else { 1 } as f32).sum::<f32>() * lh * px;
    let widest = w100.iter().fold(0f32, |a, b| a.max(*b)) / 100.;
    let h = s.room.height();
    let share = if s.win.y <= 400. { 0.84 } else { (1. - 64. / h).clamp(0.7, 0.84) };
    // (as big as the room the tight rows leave allows)
    let size = |rows: &[Vec<usize>]| fit(if rest { 0.45 } else { 1. } * most(s, 0.18, 180., 0.1, 84.), cw, h * share, crate::lyrics::stage::spare(), |px| widest * px, |px| tall_of(rows, px));
    // (a stage too wide for a word or two a row: more a row where that lets the words be bigger — the wall filling it)
    let opts: Vec<Vec<Vec<usize>>> = std::iter::once(None).chain([14, 18, 22, 28].map(Some)).map(|r| wall_rows(&ln.d.words, rest, r)).collect();
    let best = opts.iter().map(|r| size(r)).fold(0f32, f32::max);
    let rows = opts.into_iter().find(|r| size(r) >= 0.97 * best).unwrap_or_default();
    let px = size(&rows);
    let tall = |px: f32| tall_of(&rows, px);
    let wall_w = rows.iter().map(|r| if split(r, px) { r.iter().map(|&i| w100[i] / 100. * px).fold(0., f32::max) } else { row_w(r, px) }).fold(0f32, f32::max);
    let wall_h = tall(px);
    let wall = Rect::from_min_size(pos2(cur_l + 0.12 * px + (cw - 0.24 * px - wall_w) * s.al, s.room.center().y - wall_h * 0.5), vec2(wall_w, wall_h));
    // its depth in step with its size (so a big wall turns as mildly as a small one); its swings on the app's clock
    let wp = (1.8 * wall_w.max(wall_h) / px).max(9.);
    // (less motion: held as the page holds it, turned -7° and tipped 5°)
    let tilt = match (sway(fx.now, 17., IN_OUT), sway(fx.now, 11., IN_OUT)) {
        (Some(k1), Some(k2)) => M4::ry(lerp(-12., 10., k1)).then(M4::rx(lerp(8., -5., k2))).then(M4::t(0., 0., lerp(-0.2, 0.2, k2) * px)),
        _ => M4::ry(-7.).then(M4::rx(5.)),
    }
    .about2(wall.center());
    let m0 = M4::eye(wp * px).about2(wall.center()).then(tilt);
    let since = ln.since(fx.now);
    let lt = ln.gone_for(fx.now);
    // (going: it slides up its own face a row's height and a little back, out of sight in half that)
    let (leave_u, leave_al) = if ln.leaving() { (ez([0.2, 0.7, 0.3, 1.], lt / 0.55), 1. - ez([0.2, 0.7, 0.3, 1.], lt / 0.275)) } else { (0., 1.) };
    // (a row's baseline: its letters in its middle)
    let base = ((lh - asc - desc) * 0.5 + asc) * px;
    // where each word goes, row after row: its row, its box's top left
    let mut put: Vec<(usize, usize, Pos2)> = Vec::new();
    let mut y = wall.top();
    for (r, row) in rows.iter().enumerate() {
        let shift = ([0., 0.5, 0.2][r % 3] - s.al * 0.5) * px;
        let lines: Vec<Vec<usize>> = if split(row, px) { row.iter().map(|&i| vec![i]).collect() } else { vec![row.clone()] };
        for line in lines {
            let mut x = wall.left() + (wall_w - row_w(&line, px)) * s.al + shift;
            let order: Vec<usize> = if rtl { line.iter().rev().copied().collect() } else { line };
            for i in order {
                put.push((i, r, pos2(x, y)));
                x += (w100[i] / 100. + gap) * px;
            }
            y += lh * px;
        }
    }
    // (a word on its block drawn last: it stands off the wall, in front of the rows round it)
    put.sort_by_key(|&(i, _, _)| !rest && ln.t >= ln.tt(i).0 && ln.after(ln.tt(i).1, 0.2, [0.2, 0.8, 0.3, 1.]) < 1.);
    for (i, r, o) in put {
        let g = ln.face(s, i, px, true).galley(p);
        let bx = Rect::from_min_size(o, vec2(w100[i] / 100. * px, lh * px));
        // (in from the depth, row after row; the one being sung lifted towards you, kept to its row — seen from the
        // wall's middle it would look further from it; going, up and away)
        let e = bez(0.2, 0.8, 0.25, 1., (since - 0.08 - r as f32 * 0.045) / 0.6);
        let (a, b) = ln.turns(i, 0.5, [0.2, 0.9, 0.3, 1.15]);
        let l = a - b;
        let up = (wall.center().y - bx.center().y) * 0.5 / wp;
        let m = m0.then(M4::t(0., 0.4 * px * (1. - e) + up * l - lh * px * leave_u, -3. * px * (1. - e) + 0.5 * px * l - 1.5 * px * leave_u));
        let at = |q: Pos2| m.at(q);
        let al = e * leave_al;
        let (lit, dim) = colors(th, ln, i, "Wall");
        let (t0, t1) = ln.tt(i);
        let now_w = sung_now(ln, i);
        let line = o.y + base;
        // the block: shooting out from the word's start as it's sung, shrinking away to its end after, fading; as close
        // round the letters above and below as at their ends, its shadow on the wall
        let grow = ez([0.1, 0.9, 0.2, 1.], ((ln.t.min(t1) - t0) / 0.12) as f32);
        let mut going = None; // (sung, its block shrinking away: how much of the word it still covers, and how solid)
        if !rest && ln.t >= t0 {
            let (k, right, op) = if ln.t < t1 { (grow, rtl, 1.) } else { (grow * (1. - ln.after(t1, 0.2, [0.3, 0., 0.2, 1.])), !rtl, 1. - ln.after(t1, 0.2, [0.2, 0.8, 0.3, 1.])) };
            if k > 0.001 && op > 0.001 {
                let br = Rect::from_min_max(pos2(bx.left() - 0.1 * px, line - (asc + 0.08) * px), pos2(bx.right() + 0.1 * px, line + (desc + 0.08) * px));
                let o = pos2(if right { br.right() } else { br.left() }, br.center().y);
                let bm = M4::s(k, 1., 1.).about2(o);
                block(ink, br, 0.07 * px, fade(th.a, op * al), (0.06 * px, 0.3 * px, fade(Color32::BLACK, 0.32 * op * al)), &|q| at(bm.at(q)));
                going = (ln.t >= t1).then_some((k, op));
            }
        }
        // (dark where its block is under it: as the block shoots out, and as it shrinks away to the word's end after)
        let lit_ = match going {
            _ if now_w => Lit { prog: grow, lit: on_block(th), dim: lit, rtl },
            Some((k, op)) => Lit { prog: 1. - k, lit, dim: mix(lit, on_block(th), op), rtl },
            None => Lit { prog: ln.p(i), lit, dim, rtl },
        };
        word(ink, &g, pos2(o.x, line - baseline(&g)), &at, px, lit_, lift(ln, i), None, al, if now_w || going.is_some() { Color32::TRANSPARENT } else { tubes(th) });
    }
    let bricks: Vec<String> = rows.iter().map(|r| r.len().to_string()).collect();
    *said = format!("Wall: {} rows ({}), {px:.0} px, its depth {wp:.1} em", rows.len(), bricks.join("+"));
}

// ---------- colours laid over one another ----------

/// Premultiplied colours, one over the other.
pub fn over(top: Color32, under: Color32) -> Color32 {
    let k = 1. - top.a() as f32 / 255.;
    let f = |a: u8, b: u8| (a as f32 + b as f32 * k).round().min(255.) as u8;
    Color32::from_rgba_premultiplied(f(top.r(), under.r()), f(top.g(), under.g()), f(top.b(), under.b()), f(top.a(), under.a()))
}

/// A gradient's colour at `x` (its stops in order).
pub fn stops(x: f32, st: &[(f32, Color32)]) -> Color32 {
    if x <= st[0].0 {
        return st[0].1;
    }
    for w in st.windows(2) {
        if x <= w[1].0 {
            return mix(w[0].1, w[1].1, (x - w[0].0) / (w[1].0 - w[0].0).max(1e-6));
        }
    }
    st[st.len() - 1].1
}

/// A disc's fill (Ink::disc) with rings at the radii given (0 the middle, 1 the rim): an annulus if the first isn't 0.
pub fn disc(ink: &mut Ink, rs: &[f32], segs: usize, col: &dyn Fn(f32, f32) -> Color32, at: &dyn Fn(f32, f32) -> Pos2) {
    for w in rs.windows(2) {
        let (r0, r1) = (w[0], w[1]);
        let pts = |r: f32| -> Vec<(Pos2, Color32)> {
            (0..segs)
                .map(|k| {
                    let a = k as f32 / segs as f32 * TAU;
                    let (u, v) = (r * a.cos(), r * a.sin());
                    (at(u, v), col(u, v))
                })
                .collect()
        };
        if r0 <= 0. {
            ink.fan((at(0., 0.), col(0., 0.)), &pts(r1));
        } else {
            ink.ring(&pts(r0), &pts(r1));
        }
    }
}

// ---------- letter by letter ----------

/// Wave: the letters ride a wave running along the line, lit one by one as it's sung.
fn wave(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let w = s.room.width().min(1500.);
    let f = classic_flow(fx, ln, false, true, (0.92, 0.58), s.room.left(), w);
    let since = ln.since(fx.now);
    beside(s, ln, ink, &f, s.room.left(), w, 1., 0., since, &|q| q);
    let mut kk = 0;
    for i in 0..ln.d.words.len() {
        let em = ln.em(i);
        let size = if em { 1.12 * f.px } else { f.px };
        let lits = letters_at(s, ln, i, &f);
        let n = lits.len();
        // (the word popping in as Classic's do; the one being sung lifted and glowing, its letters with it)
        let e = bez(0.2, 0.9, 0.3, 1., (since - i as f32 * 0.018) / 0.4);
        let l = lift(ln, i);
        let c = f.bx[i].center();
        let k = crate::lyrics::stage::lk(); // (Customize › Lyrics: Sung word lift, Word entrance)
        let span = M4::t(0., -0.05 * size * l * k.lift + (1. - e) * 0.306 * f.px * k.rise, 0.).then(M4::s(1. + 0.04 * l * k.lift, 1. + 0.04 * l * k.lift, 1.).about2(c));
        let lit_c = if em { th.a } else { th.ink };
        for (k, (g, at)) in lits.into_iter().enumerate() {
            let v = bob(since + kk as f32 * 0.075, 1.5);
            let lc = at + g.size() * 0.5;
            let m = span.then(M4::t(0., -0.16 * size * v, 0.).then(M4::rz(-4. * v)).about2(lc));
            let place = |q: Pos2| m.at(at + q.to_vec2());
            // (a colour face's letters by their opacity: 30 % of their word's colour still to come, full over .15 s as each
            // is lit — the page's .la-wave .fp-colr .ch)
            let unlit = crate::lyrics::stage::come(crate::fonts::to_come(lit_c, fade(th.ink, 0.22), 0.3));
            let col = match ln.is_lit(i, k, n) {
                true if crate::fonts::colr() => mix(unlit, lit_c, ln.after(ln.lit_at(i, k, n), 0.15, EASE)),
                true => lit_c,
                false => unlit,
            };
            if crate::fonts::now().glow {
                let on = ln.is_lit(i, k, n);
                ink.halo(&g, false, &place, &|_| fade(tubes(th), if on { 0.7 } else { 0.15 } * e));
                if l > 0. {
                    ink.halo(&g, true, &place, &|_| fade(tubes(th), WIDE * l.min(1.) * if on { 1. } else { 0.2 } * e));
                }
            } else if let Some(gc) = glow(th, l) {
                ink.glow(&g, &place, fade(gc, e), 0.11 * size);
            }
            ink.plain(&g, &place, fade(col, e));
            kk += 1;
        }
    }
    *said = format!("Wave: {kk} letters in {} rows, {:.0} px", f.rows, f.px);
}

/// Shatter: the line is glass, and the song breaks it. A line comes out of the depth in pieces, which gather into words
/// hung in the air: thick shards a little apart, turning, the letters cut across them, shaken by the beat. A moment before
/// a letter is sung its shards draw back; then they snap home, light running along the cracks as they close. As the next
/// line comes the pane is struck where the last word was sung: long cracks shoot across the stage and the glass bursts
/// toward us in one blow, hangs there turning — time itself slowed —, then falls past us.
fn shatter(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let w = s.room.width().min(1500.);
    let f = classic_flow(fx, ln, false, true, (0.92, 0.58), s.room.left(), w);
    let since = ln.since(fx.now);
    let lt = ln.gone_for(fx.now);
    if !ln.leaving() {
        beside(s, ln, ink, &f, s.room.left(), w, 1., 0., since, &|q| q);
    }
    let lits: Vec<Vec<(Arc<Galley>, Pos2)>> = (0..ln.d.words.len()).map(|i| letters_at(s, ln, i, &f)).collect();
    let boxes: Vec<Rect> = lits.iter().map(|w| w.iter().fold(Rect::NOTHING, |r, (g, at)| r.union(Rect::from_min_size(*at, g.size())))).collect();
    if ln.x.glass.is_empty() {
        let mut rng = Rng::new(ln.seed);
        for (i, b) in boxes.iter().enumerate() {
            if b.is_positive() {
                crack(&mut rng, i, b.width() / b.height(), &mut ln.x.glass);
            }
        }
        ln.x.glass.sort_by(|a, b| (a.w, a.r[2]).partial_cmp(&(b.w, b.r[2])).unwrap_or(std::cmp::Ordering::Equal)); // (the nearer over the further)
    }
    let rich = !crate::smooth::software(); // (thick, its letters split into the two accents: not where every triangle costs)
    let al_cur = if ln.leaving() { 1. } else { ez(EASE, since / 0.35) };
    let vis = al_cur * if ln.leaving() { 1. - ez(EASE, (lt - 0.95) / 0.75) } else { 1. };
    let now = fx.now as f32;
    // the light on the glass: from up at the left, toward us — the way between it and the eye, which a shard turned
    // to catches
    let hv = {
        let l = vec2(-0.45, -0.65);
        let z = 0.62 + 1.;
        let k = (l.length_sq() + z * z).sqrt();
        [l.x / k, l.y / k, z / k]
    };
    // the blow that breaks the pane: where, and the glass's own time from then on (fast, then slowed, then the fall)
    let hit = boxes.iter().rev().find(|b| b.is_positive()).map_or(f.cur.center(), |b| b.center());
    let slow = |x: f32| if x < 0.17 { x.max(0.) } else { 0.17 + (x - 0.17) * 0.3 + 1.1 * (x - 0.6).max(0.).powi(2) };
    if ln.leaving() && vis > 0.004 {
        cracks(fx, ink, hit, lt, ln.seed);
    }
    let (mut placed, mut total) = (0, 0);
    for (i, word) in lits.iter().enumerate() {
        let b = boxes[i];
        if !b.is_positive() {
            continue;
        }
        let em = ln.em(i);
        let size = if em { 1.12 * f.px } else { f.px };
        let n = word.len();
        let l = lift(ln, i);
        let lf = l * crate::lyrics::stage::lk().lift; // (Customize › Lyrics' Sung word lift)
        let span = M4::t(0., -0.05 * size * lf, 0.).then(M4::s(1. + 0.04 * lf, 1. + 0.04 * lf, 1.).about2(f.bx[i].center()));
        let lit_c = if em { th.a } else { th.ink };
        // its glyphs (cut by the shards below) and, at home, the light of its lit letters (gone as the glass breaks)
        let mut qs = Vec::new();
        for (k, (g, at)) in word.iter().enumerate() {
            qs.extend(glyph_quads(g, *at));
            if !ln.is_lit(i, k, n) {
                continue;
            }
            let al = ln.after(ln.lit_at(i, k, n), 0.3, EASE) * al_cur * (1. - lt / 0.12).max(0.);
            let place = |p: Pos2| span.at(*at + p.to_vec2());
            if crate::fonts::now().glow {
                ink.halo(g, false, &place, &|_| fade(tubes(th), 0.7 * al));
                if l > 0. {
                    ink.halo(g, true, &place, &|_| fade(tubes(th), WIDE * l.min(1.) * al));
                }
                continue;
            }
            if sung_now(ln, i) {
                ink.bloom(g, &place, fade(th.a, 0.5 * al), 0.3 * size);
            }
            if let Some(gc) = glow(th, l) {
                ink.glow(g, &place, fade(gc, al), 0.11 * size);
            }
        }
        let to_px = |q: Pos2| b.min + vec2(q.x * b.width(), q.y * b.height());
        for sh in ln.x.glass.iter().filter(|s| s.w == i) {
            total += 1;
            let pts: Vec<Pos2> = sh.poly.iter().map(|&q| to_px(q)).collect();
            let lc = to_px(sh.c);
            // (it lights with the letter under its middle)
            let k = (0..n).min_by(|&a, &c| {
                let dx = |j: usize| (word[j].1.x + word[j].0.size().x * 0.5 - lc.x).abs();
                dx(a).total_cmp(&dx(c))
            });
            let k = k.unwrap_or(0);
            let la = ln.lit_at(i, k, n);
            let on = ln.is_lit(i, k, n);
            placed += on as usize;
            let (e, o) = if on { (ln.after(la, 0.42, [0.15, 1.5, 0.35, 1.]), ln.after(la, 0.2, EASE)) } else { (0., 0.) };
            let r = sh.r;
            let ago = (ln.t - la) as f32; // (since its letter was sung; below 0: to come)
            let back = if on { 0. } else { ez(EASE, (ago + 0.35) / 0.35) }; // (drawn back for the blow)
            let q = (1. - e) * (1. + 0.55 * back + 0.5 * fx.kick);
            // hanging: a little apart, tilted, drifting (em, em, em toward us, degrees round x, y and z); lit: home
            let sway = (now * 0.8 + r[6] * 6.).sin();
            let shake = (now * 47. + r[7] * 9.).sin() * back * 0.02;
            let mut v = [r[0] * 0.1 + shake, r[1] * 0.085 + sway * 0.025, r[2] * 0.45, r[3] * 15. + sway * 5., r[4] * 15., r[5] * 4. + sway * 1.5].map(|x| x * q);
            let mut apart = q.abs().min(1.);
            // out of the depth as the line comes
            let come = 1. - ez([0.16, 1., 0.3, 1.], (since - 0.1 * (1. + r[7])) / 0.6);
            if come > 0. && !ln.leaving() {
                for (a, d) in v.iter_mut().zip([r[0] * 1.6, r[1] * 1.3, -7. - 3. * r[2], r[3] * 150., r[4] * 150., r[5] * 70.]) {
                    *a += d * come;
                }
                apart = apart.max(come);
            }
            // light running along its cracks as they close, from where it was struck outward
            let run = ago - 0.1 - 0.06 * sh.d;
            let mut flash = if on && run > 0. && !ln.leaving() { (-run / 0.16).exp() } else { 0. };
            let mut dim = 1.;
            if ln.leaving() {
                // the crack's front reaches it, its edges flash; a moment later it's flung: out from the blow, toward us
                let away = (lc - hit) / size;
                let t0 = away.length() * 0.011;
                flash = if lt >= t0 { (-(lt - t0) / 0.12).exp() } else { 0. };
                apart = if lt >= t0 { 1. } else { apart };
                let t = slow(lt - t0 - 0.05);
                dim = 1. - 0.6 * ez(EASE, t / 0.25); // (its letters dimming as it flies, the next line clear through it)
                let d = (1. - (-2.4 * t).exp()) / 2.4; // (the air slowing it)
                let dir = (away * 0.5 + sh.dir * 0.8 + vec2(r[0], r[1]) * 0.35).normalized();
                let sp = (5.2 / (1. + 0.4 * away.length()) + 2.6) * (0.7 + 0.5 * r[7]) / (0.65 + sh.size);
                let spin = (0.35 / sh.size.max(0.08)).clamp(0.6, 2.2) * d;
                v[0] += dir.x * sp * d;
                v[1] += (dir.y * sp * 0.75 - 0.7) * d + 0.45 * s.room.height() / size * t * t;
                v[2] += (3.4 + 3.2 * r[2]) * d;
                v[3] += r[3] * 620. * spin;
                v[4] += r[4] * 620. * spin;
                v[5] += r[5] * 300. * spin;
            }
            let m = span.then(
                M4::eye_inv(1. / 700.)
                    .then(M4::t(v[0] * size, v[1] * size, v[2] * size))
                    .then(M4::rx(v[3]))
                    .then(M4::ry(v[4]))
                    .then(M4::rz(v[5]))
                    .about2(lc),
            );
            // (past the eye: gone, melting away just before)
            let near = ((m.w(lc) - 0.12) / 0.3).clamp(0., 1.);
            let vis = vis * near;
            if vis < 0.004 {
                continue;
            }
            let (a3, b3) = (v[3].to_radians(), v[4].to_radians());
            let spec = (a3.cos() * b3.sin() * hv[0] - a3.sin() * hv[1] + a3.cos() * b3.cos() * hv[2]).max(0.).powi(30);
            let sp: Vec<Pos2> = pts.iter().map(|&p| m.at(p)).collect();
            let mid = m.at(lc);
            let nn = sp.len();
            // how each of its edges lies to the light (up at the left the brightest)
            let face = |j: usize| {
                let (p0, p1) = (sp[j], sp[(j + 1) % nn]);
                let out = ((p0 + (p1 - p0) * 0.5) - mid).normalized();
                (-(out.x * 0.57 + out.y * 0.82)).max(0.)
            };
            if apart > 0.01 {
                // its thickness: the far face's outline and the sides between, one accent in the light, the other in the shade
                if rich {
                    let mb = m.then(M4::t(0., 0., -0.1 * size * (0.5 + apart)));
                    let bk: Vec<Pos2> = pts.iter().map(|&p| mb.at(p)).collect();
                    for j in 0..nn {
                        let (j1, k) = ((j + 1) % nn, face(j));
                        let c = fade(mix(th.b, mix(th.a, Color32::WHITE, 0.5 * spec + 0.35 * k), (0.25 + k).min(1.)), vis * apart * (0.07 + 0.2 * k + 0.4 * spec).min(0.6));
                        ink.quad([sp[j], sp[j1], bk[j1], bk[j]], [c, c, fade(c, 0.35), fade(c, 0.35)]);
                        let c = fade(th.b, vis * apart * 0.22);
                        ink.line(bk[j], bk[j1], 0.8, c, c);
                    }
                }
                // the glass itself: a faint body, brighter as it catches the light
                let body = fade(mix(mix(th.b, th.a, 0.5 + 0.5 * r[6]), th.ink, 0.3 + 0.7 * spec), vis * apart * (0.04 + 0.3 * spec));
                ink.fan((mid, body), &sp.iter().map(|&p| (p, fade(body, 0.45))).collect::<Vec<_>>());
            }
            // its letters' pieces, split a little into the two accents while it's apart (glass bends each differently)
            let col = fade(mix(fade(th.ink, 0.62), lit_c, o), (0.34 + 0.66 * o) * vis * dim);
            let split = if rich { apart * 0.022 * size } else { 0. };
            let (x0, x1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, c), p| (a.min(p.x), c.max(p.x)));
            let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, c), p| (a.min(p.y), c.max(p.y)));
            for (gq, own) in &qs {
                if gq[1].0.x < x0 || gq[0].0.x > x1 || gq[2].0.y < y0 || gq[0].0.y > y1 {
                    continue;
                }
                let pc = clip(gq.to_vec(), &pts);
                if pc.len() < 3 {
                    continue;
                }
                let at: Vec<(Pos2, Pos2)> = pc.iter().map(|&(p, uv)| (m.at(p), uv)).collect();
                if split > 0.4 && !own {
                    for (c, d) in [(th.a, split), (th.b, -split)] {
                        ink.piece(&at.iter().map(|&(p, uv)| (p + vec2(d, 0.35 * d), uv)).collect::<Vec<_>>(), fade(c, 0.4 * vis * dim), false);
                    }
                }
                ink.piece(&at, col, *own);
            }
            // its edges, catching the light, white as a crack runs through
            let edge = (apart * (0.2 + 0.8 * spec) + flash).min(1.) * vis;
            if edge > 0.01 {
                for j in 0..nn {
                    let k = face(j);
                    let c = fade(mix(th.a, Color32::WHITE, (0.35 + 0.65 * (spec + flash).min(1.)) * (0.4 + 0.6 * k)), edge * (0.35 + 0.65 * k.max(flash)));
                    ink.line(sp[j], sp[(j + 1) % nn], 1.1 + 0.7 * flash, c, c);
                }
            }
        }
    }
    *said = format!("Shatter: {total} shards, {placed} in place, {:.0} px", f.px);
}

/// Shatter's long cracks: from the blow at `hit` across the stage, jagged, forking, there at once and gone in a third of a
/// second.
fn cracks(fx: &Fx, ink: &mut Ink, hit: Pos2, lt: f32, seed: u64) {
    let k = (1. - lt / 0.36).max(0.).powf(1.4);
    if k <= 0.003 {
        return;
    }
    let (th, w, mut rng) = (fx.s.th, fx.s.room.width(), Rng::new(seed ^ 0x9e37));
    let front = lt * 11. * w; // (how far they've got)
    const N: usize = 13;
    for j in 0..N {
        let mut a = (j as f32 + rng.f(-0.35, 0.35)) / N as f32 * TAU;
        let (len, steps) = (w * rng.f(0.16, 0.62), 9);
        let (mut p, mut gone) = (hit, 0.);
        for n in 0..steps {
            let step = len / steps as f32 * rng.f(0.6, 1.4);
            a += rng.f(-0.38, 0.38);
            let q = p + vec2(a.cos(), a.sin() * 0.72) * step;
            let (fork, turn, far) = (rng.f(0., 1.) < 0.3, rng.f(0.5, 1.1) * if rng.f(0., 1.) < 0.5 { 1. } else { -1. }, rng.f(0.5, 1.6));
            if gone > front {
                break;
            }
            let u = |n: usize| 1. - n as f32 / steps as f32;
            let c = |n: usize| fade(mix(th.a, Color32::WHITE, u(n)), k * u(n).powf(0.6));
            ink.taper(p, q, 0.5 + 1.8 * u(n), 0.5 + 1.8 * u(n + 1), c(n), c(n + 1));
            if fork {
                let e = p + vec2((a + turn).cos(), (a + turn).sin() * 0.72) * step * far;
                ink.taper(p, e, 0.4 + u(n), 0.4, c(n), fade(th.b, 0.));
            }
            (p, gone) = (q, gone + step);
        }
    }
}

/// How a word's glass (`a` times as wide as high) breaks: struck at a point in it, cracks run out from there and rings
/// cross them, near and far — small shards round the point, big ones out at its ends; each piece cut to the word.
fn crack(rng: &mut Rng, w: usize, a: f32, out: &mut Vec<Shard>) {
    let a = a.clamp(0.3, 12.);
    let o = pos2(a * rng.f(0.3, 0.7), rng.f(0.35, 0.65));
    let n = (5. + 2.2 * a).round().clamp(7., 18.) as usize;
    let base = rng.f(0., TAU);
    let ang: Vec<f32> = (0..n).map(|k| base + (k as f32 + rng.f(-0.3, 0.3)) / n as f32 * TAU).collect();
    let rad: Vec<[f32; 3]> = (0..n).map(|_| [0.22 * rng.f(0.75, 1.25), 0.55 * rng.f(0.8, 1.2), 1.15 * rng.f(0.8, 1.2)]).collect();
    let far = 2. * a + 2.;
    let p = |k: usize, j: usize| {
        let k = k % n;
        o + vec2(ang[k].cos(), ang[k].sin()) * if j == 0 { 0. } else if j <= 3 { rad[k][j - 1] } else { far }
    };
    let bx = [pos2(0., 0.), pos2(a, 0.), pos2(a, 1.), pos2(0., 1.)].map(|q| (q, q));
    for k in 0..n {
        for j in 0..4 {
            let cell = if j == 0 { vec![o, p(k, 1), p(k + 1, 1)] } else { vec![p(k, j), p(k + 1, j), p(k + 1, j + 1), p(k, j + 1)] };
            // (a cell bent inward, and half the outer ones, cracked across too)
            let split = j > 0 && (!convex(&cell) || (j >= 2 && rng.f(0., 1.) < 0.5));
            let parts = if split { vec![vec![cell[0], cell[1], cell[2]], vec![cell[0], cell[2], cell[3]]] } else { vec![cell] };
            for c in parts {
                let s: Vec<Pos2> = clip(bx.to_vec(), &c).into_iter().map(|q| q.0).collect();
                let ar = area(&s);
                if ar < 0.002 {
                    continue;
                }
                let m = pos2(s.iter().map(|q| q.x).sum::<f32>() / s.len() as f32, s.iter().map(|q| q.y).sum::<f32>() / s.len() as f32);
                let r = [0; 8].map(|_| rng.f(-1., 1.));
                let (dir, d) = ((m - o).normalized(), (m - o).length());
                out.push(Shard { w, poly: s.iter().map(|q| pos2(q.x / a, q.y)).collect(), c: pos2(m.x / a, m.y), dir, d, size: ar.sqrt(), r });
            }
        }
    }
}

fn area(p: &[Pos2]) -> f32 {
    let n = p.len();
    (0..n).map(|k| p[k].x * p[(k + 1) % n].y - p[(k + 1) % n].x * p[k].y).sum::<f32>().abs() * 0.5
}

fn convex(p: &[Pos2]) -> bool {
    let n = p.len();
    let cr: Vec<f32> = (0..n)
        .map(|k| {
            let (a, b, c) = (p[k], p[(k + 1) % n], p[(k + 2) % n]);
            (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x)
        })
        .collect();
    cr.iter().all(|&c| c >= 0.) || cr.iter().all(|&c| c <= 0.)
}

// ---------- in depth ----------

/// Tunnel: words fly up out of the depth as they're sung; the line flies past you when it's done.
fn tunnel(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let w = s.room.width().min(1500.);
    let f = classic_flow(fx, ln, false, false, (0.92, 0.58), s.room.left(), w);
    let lt = ln.gone_for(fx.now);
    let m0 = stage_eye(s).then(M4::eye(900.).about2(f.cur.center()));
    let mut up = 0;
    for i in 0..ln.d.words.len() {
        let g = ln.face(s, i, f.px, false).galley(&s.p);
        let t0 = ln.tt(i).0;
        let (e, o) = (ln.after(t0, 0.75, [0.16, 1., 0.3, 1.]), ln.after(t0, 0.5, EASE));
        up += (ln.t >= t0) as usize;
        let (mut z, mut al) = (-1400. * (1. - e), 0.12 + 0.88 * o);
        if ln.leaving() {
            z = lerp(z, 700., ez([0.16, 1., 0.3, 1.], lt / 0.55));
            al *= 1. - ez(EASE, lt / 0.55);
        }
        let m = m0.then(M4::t(0., 0., z));
        if m.w(f.bx[i].center()) < 0.05 {
            continue; // (past you)
        }
        let (lit, dim) = colors(th, ln, i, "Tunnel");
        let em = if ln.em(i) { 1.12 * f.px } else { f.px };
        let l = lift(ln, i);
        word(ink, &g, f.at[i], &|q| m.at(q), em, Lit { prog: ln.p(i), lit, dim, rtl: f.rtl }, l, glow(th, l), al, tubes(th));
    }
    *said = format!("Tunnel: {} words, {up} come up, {:.0} px", ln.d.words.len(), f.px);
}

/// Cube: each line on the face of a glass cube with glowing edges, which rolls up to bring on the next; it sways a
/// little all the while, and the words flip up as they're sung.
fn cube(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let w = s.room.width().min(1500.);
    // (the line a little in from the stage's sides, the cube round it: its edges clear of the window's)
    let f = classic_flow(fx, ln, false, false, (0.92, 0.58), s.room.left() + 0.06 * w, 0.88 * w);
    let since = ln.since(fx.now);
    let lt = ln.gone_for(fx.now);
    let size = (0.62 * s.room.height()).min(0.9 * s.room.width());
    let roll = if ln.leaving() { 90. * ez([0.55, 0., 0.25, 1.], lt / 0.7) } else { -90. * (1. - ez([0.55, 0., 0.25, 1.], since / 0.7)) };
    let c = f.deck.center();
    let md = stage_eye(s).then(M4::ry(sway(fx.now, 12., IN_OUT).map_or(0., |k| lerp(-10., 10., k))).then(M4::rx(roll)).about(c.x, c.y, -size * 0.5));
    // its six faces, furthest first; the line on its front
    let bx = Rect::from_min_max(pos2(s.room.left() + 0.02 * w, c.y - size * 0.5), pos2(s.room.left() + 0.98 * w, c.y + size * 0.5));
    let faces: [(Rect, M4, f32); 6] = [
        (bx, M4::t(0., 0., -size), 0.6),
        (Rect::from_min_size(bx.min, vec2(bx.width(), size)), M4::rx(-90.).about(bx.center().x, bx.top(), 0.), 1.),
        (Rect::from_min_max(pos2(bx.left(), bx.bottom() - size), bx.max), M4::rx(90.).about(bx.center().x, bx.bottom(), 0.), 1.),
        (Rect::from_min_size(bx.min, vec2(size, bx.height())), M4::ry(90.).about(bx.left(), c.y, 0.), 1.),
        (Rect::from_min_max(pos2(bx.right() - size, bx.top()), bx.max), M4::ry(-90.).about(bx.right(), c.y, 0.), 1.),
        (bx, M4::t(0., 0., -2.), 1.),
    ];
    let depth = |r: &Rect, m: &M4| md.then(*m).w(r.center());
    let front = depth(&faces[5].0, &faces[5].1);
    let mut order: Vec<usize> = (0..6).collect();
    order.sort_by(|&a, &b| depth(&faces[b].0, &faces[b].1).total_cmp(&depth(&faces[a].0, &faces[a].1)));
    let line = |ink: &mut Ink| {
        ink.floor(); // (the faces behind it)
        let at = |q: Pos2| md.at(q);
        beside(s, ln, ink, &f, s.room.left() + 0.06 * w, 0.88 * w, 1., 0., since, &at);
        let eye = M4::eye(800.).about2(f.cur.center());
        for i in 0..ln.d.words.len() {
            let g = ln.face(s, i, f.px, false).galley(&s.p);
            let t0 = ln.tt(i).0;
            let (e, o) = (ln.after(t0, 0.5, [0.3, 1.6, 0.5, 1.]), ln.after(t0, 0.3, EASE));
            let bxi = f.bx[i];
            let mw = eye.then(M4::rx(75. * (1. - e)).about2(pos2(bxi.center().x, bxi.bottom())));
            let place = |q: Pos2| md.at(mw.at(q));
            let (lit, dim) = colors(th, ln, i, "Cube");
            let em = if ln.em(i) { 1.12 * f.px } else { f.px };
            let l = lift(ln, i);
            word(ink, &g, f.at[i], &place, em, Lit { prog: ln.p(i), lit, dim, rtl: f.rtl }, l, glow(th, l), 0.35 + 0.65 * o, tubes(th));
        }
    };
    let mut drawn = false;
    for k in order {
        let (r, m, al) = faces[k];
        if !drawn && depth(&r, &m) < front - 1e-4 {
            line(ink);
            drawn = true;
        }
        cube_face(ink, th, r, &md.then(m), k == 5, al);
        if k == 5 && !drawn {
            line(ink);
            drawn = true;
        }
    }
    if !drawn {
        line(ink);
    }
    *said = format!("Cube: {} words on a {size:.0} px cube, {:.0} px, rolled {roll:.0}°", ln.d.words.len(), f.px);
}

/// A face of the cube (the page's .cubebox i): see-through glass — the front clearer —, a glow of the accent round it and
/// in from its edges, its edges lit; `m` takes it onto the stage.
fn cube_face(ink: &mut Ink, th: Th, r: Rect, m: &M4, front: bool, al: f32) {
    let at = |q: Pos2| m.at(q);
    if m.w(r.center()) <= 0.05 {
        return;
    }
    let ring = |ink: &mut Ink, a: Rect, ra: f32, ca: Color32, b: Rect, rb: f32, cb: Color32| {
        let (pa, pb) = (outline(a, ra), outline(b, rb));
        ink.ring(&pa.into_iter().map(|q| (at(q), ca)).collect::<Vec<_>>(), &pb.into_iter().map(|q| (at(q), cb)).collect::<Vec<_>>());
    };
    ring(ink, r, 4., fade(th.a, 0.3 * 0.55 * al), r.expand(24.), 28., Color32::TRANSPARENT);
    if front {
        ink.quad([r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(at), [fade(th.bg, 0.4 * al); 4]);
    } else {
        // (a faint gradient over the background at 62 %: the ink at the top left, the accent, the second colour)
        let dir = vec2(155f32.to_radians().sin(), -155f32.to_radians().cos());
        let len = (r.width() * dir.x).abs() + (r.height() * dir.y).abs();
        let col = |q: Pos2| {
            let t = (q - r.center()).dot(dir) / len + 0.5;
            fade(over(stops(t, &[(0., fade(th.ink, 0.07)), (0.55, fade(th.a, 0.05)), (1., fade(th.b, 0.06))]), fade(th.bg, 0.62)), al)
        };
        for y in 0..2 {
            for x in 0..2 {
                let p = |i: usize, j: usize| pos2(r.left() + r.width() * (x + i) as f32 * 0.5, r.top() + r.height() * (y + j) as f32 * 0.5);
                let q = [p(0, 0), p(1, 0), p(1, 1), p(0, 1)];
                ink.quad(q.map(at), q.map(col));
            }
        }
    }
    let inset = 50f32.min(r.width() * 0.5 - 1.).min(r.height() * 0.5 - 1.).max(0.);
    ring(ink, r.shrink(inset), 0., Color32::TRANSPARENT, r, 4., fade(th.a, 0.14 * 0.6 * al));
    ring(ink, r.shrink(0.75), 3.25, fade(th.a, 0.6 * al), r.expand(0.75), 4.75, fade(th.a, 0.6 * al));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws(s: &str) -> Vec<String> {
        s.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn wall_bricks_pair_short_words() {
        let rows = |s: &str| wall_rows(&ws(s), false, None);
        // two short words share a row (letters together ≤ 9); a long one stands alone; never three
        assert_eq!(rows("Morning light on the window pane"), vec![vec![0], vec![1, 2], vec![3, 4], vec![5]]);
        assert_eq!(rows("I am so in love"), vec![vec![0, 1], vec![2, 3], vec![4]]);
        // (more than 8 words: room for 12 — 5 and 6 letters together)
        assert_eq!(rows("a bb ccc dddd eeeee ffffff g h iiiiiiii"), vec![vec![0, 1], vec![2, 3], vec![4, 5], vec![6, 7], vec![8]]);
        // a break's dots: all on one
        assert_eq!(wall_rows(&ws("● ● ●"), true, None), vec![vec![0, 1, 2]]);
        // a wide stage: as many words a row as its letters hold
        assert_eq!(wall_rows(&ws("I can hear the river call my name"), false, Some(12)), vec![vec![0, 1, 2, 3], vec![4, 5, 6], vec![7]]);
    }

    #[test]
    fn lens_centres_the_sung_word() {
        // five words of 100 px at 1 em, 20 px apart, on a 1500 px deck: the third sung — in the middle
        let (fit, rest, xs, big, tr) = lens_lay(&[100.; 5], 20., 2, 1500., 100.);
        assert_eq!((fit, rest), (1., 1.));
        assert!((xs[2] + tr).abs() < 1e-3, "the sung word's middle on the deck's");
        assert!(big > 0. && xs.windows(2).all(|w| w[1] > w[0]));
        // (a short line: its first word, sung, in the middle too)
        let (_, _, xs, _, tr) = lens_lay(&[100.; 5], 20., 0, 1500., 100.);
        assert!((xs[0] + tr).abs() < 1e-3);
        // a line longer than the deck: the others smaller, down to .6; its first word sung, the row held at the deck's
        // left rather than centred on it (its left half left empty)
        let (_, rest, xs, _, tr) = lens_lay(&[300.; 9], 20., 0, 1200., 100.);
        assert!(rest == 0.6 && xs[0] + tr < 0. && tr >= -540., "{rest} {} {tr}", xs[0] + tr);
    }

}
