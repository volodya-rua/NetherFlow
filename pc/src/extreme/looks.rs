// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The looks (the page's KIN_LOOKS), each as the page draws it: its pool (loud: a chorus's; calm: a verse's), layout,
// ground, colours, glow, its atlas entries (prep) and its cards every frame (draw). A theme's own looks are in LOOKS
// too, in the page's place (after acid), with `skin: true`: Mixed picks them only while that theme is on (OWN).
use super::lay::{letters, Letter, Turn, K, LW, O, O0, WS};
use super::raster::{self, k_box, k_burst, k_cross, k_dot, k_frame, k_pill, k_rect, k_slant, k_stick, k_word, Ch, Fnt, Fonts, Kf, WordO, E};
use super::{Cols, Item, Look, Pool, Rand, Rows, Shot, BLOOD, INK, LIME, LOOK, MESH, NIGHT, PAPER, WHITE, Y2K};
use std::f32::consts::PI;
use unicode_segmentation::UnicodeSegmentation;

// ---------- the looks' helpers (the page's) ----------

pub fn c01(x: f32) -> f32 {
    x.clamp(0., 1.)
}
pub fn e_out(x: f32) -> f32 {
    1. - (1. - c01(x)).powi(3)
}
pub fn e_back(x: f32) -> f32 {
    let x = c01(x);
    1. + 2.9 * (x - 1.).powi(3) + 1.9 * (x - 1.).powi(2)
}
pub fn e_bounce(x: f32) -> f32 {
    let (n, d) = (7.5625, 2.75);
    let x = c01(x);
    if x < 1. / d {
        n * x * x
    } else if x < 2. / d {
        let x = x - 1.5 / d;
        n * x * x + 0.75
    } else if x < 2.5 / d {
        let x = x - 2.25 / d;
        n * x * x + 0.9375
    } else {
        let x = x - 2.625 / d;
        n * x * x + 0.984375
    }
}
pub fn e_elastic(x: f32) -> f32 {
    let x = c01(x);
    if x == 0. || x == 1. { x } else { 2f32.powf(-10. * x) * ((x * 10. - 0.75) * 2.094).sin() + 1. }
}
/// Smooth, −.5….5.
pub fn n1(x: f64) -> f32 {
    ((x * 1.7).sin() + (x * 2.9 + 1.3).sin() * 0.6 + (x * 4.3 + 2.1).sin() * 0.3) as f32 / 3.8
}
/// A shake.
pub fn jig(now: f64, amt: f32, k: f64) -> (f32, f32) {
    (n1(now / 37. + k) * amt, n1(now / 41. + k + 9.) * amt)
}
pub fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// The looks' colours (the page's KC).
pub mod kc {
    pub const WHITE: [f32; 3] = [0.93, 0.9, 0.85];
    pub const RED: [f32; 3] = [0.8, 0.12, 0.1];
    pub const YEL: [f32; 3] = [0.96, 0.8, 0.24];
    pub const ORG: [f32; 3] = [0.94, 0.42, 0.12];
    pub const INK: [f32; 3] = [0.07, 0.05, 0.05];
    pub const DRED: [f32; 3] = [0.3, 0.03, 0.04];
    pub const GREY: [f32; 3] = [0.55, 0.53, 0.5];
}
const CZ: Cols = Cols { fill: [0.; 3], line: [0.; 3], echo: [0.; 3], hl: [0.; 3] };
const W0: WordO = WordO { lw: 0., no_fill: false, jit: 0, neon: false };
const ONE: [f32; 3] = [1.; 3];
const NONE: [f32; 3] = [0.; 3];

/// The words sung so far, each at its place (the page's kinEach).
pub fn each(s: &Shot, k: &mut K, mut f: impl FnMut(&mut K, WS, &LW, usize)) {
    for i in 0..k.ws.len().min(s.lay.words.len()) {
        let st = k.ws[i];
        if st.sung {
            f(k, st, &s.lay.words[i], i);
        }
    }
}

/// A group of its own (the page's 's' + k + i: the cards kept inside the area together): a tag, the word, a number.
fn gk(tag: u8, k: usize, i: usize) -> i64 {
    ((tag as i64) << 40) | ((k as i64) << 20) | i as i64
}

// (the page's pick by a sine: one of n, changing as x does)
fn hpick(x: f64, m: f64, n: usize) -> usize {
    (x.sin().abs() * m).floor() as usize % n.max(1)
}

// (the page's fmt: m:ss, both two digits)
fn clock(s: f64) -> String {
    if s.is_finite() { format!("{:02}:{:02}", (s / 60.).floor() as i64, (s % 60.).floor() as i64) } else { "00:00".into() }
}

thread_local! {
    static LIT: std::cell::Cell<f64> = const { std::cell::Cell::new(-1e9) };
    // (the strobe's black and white, swapped with each flash — the page's kinDark)
    static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Flashes, for people with photosensitive epilepsy (WCAG 2.3.1: three a second at most): a look asks, once a word,
/// before it flashes, and it may every half second at most. None at all when the computer asks for less motion, or
/// Customize's Extreme flashes is Off.
pub fn flash_ok(s: &Shot, k: &K, key: i64) -> bool {
    let mut m = s.lits.borrow_mut();
    if let Some(x) = m.iter().find(|x| x.0 == key) {
        return x.1;
    }
    let ok = k.motion && k.flashes && k.now - LIT.with(|l| l.get()) >= 500.;
    if ok {
        LIT.with(|l| l.set(k.now));
    }
    m.push((key, ok));
    ok
}

// (every word as one entry)
fn words(s: &mut Shot, fo: &mut Fonts, o: impl Fn(&LW) -> WordO) {
    for w in s.lay.words.iter_mut() {
        w.e = k_word(fo, &mut s.ents, &w.t, w.fnt(), w.fs, o(w));
    }
}
// (every word's letters, each as one entry)
fn letters_of(s: &mut Shot, fo: &mut Fonts, seed: u32, o: impl Fn(&LW) -> WordO) {
    let mut r = Rand::new(seed);
    for w in s.lay.words.iter_mut() {
        w.l = letters(fo, w, &mut r);
        let (f, fs, wo) = (w.fnt(), w.fs, o(w));
        for l in w.l.iter_mut() {
            l.e = k_word(fo, &mut s.ents, &l.ch, f, fs, wo);
        }
    }
}
// (a second entry for every word: its outline alone, a thick edge…)
fn words_b(s: &mut Shot, fo: &mut Fonts, o: impl Fn(&LW) -> WordO) {
    for w in s.lay.words.iter_mut() {
        let (f, fs, wo) = (w.fnt(), w.fs, o(w));
        w.b = vec![k_word(fo, &mut s.ents, &w.t, f, fs, wo)];
    }
}
// (a set of glyphs for every word to flicker through)
fn glyphs(s: &mut Shot, fo: &mut Fonts, cs: &str) {
    for w in s.lay.words.iter_mut() {
        let (f, fs) = (w.fnt(), w.fs);
        w.v = cs.chars().map(|c| k_word(fo, &mut s.ents, &c.to_string(), f, fs, W0)).collect();
    }
}
fn least(v: impl Iterator<Item = f32>) -> f32 {
    v.fold(f32::INFINITY, f32::min)
}
fn most(v: impl Iterator<Item = f32>) -> f32 {
    v.fold(f32::NEG_INFINITY, f32::max)
}

// (the slot's glyph at y, through its letter's window — only the part of it inside — the window's middle cy, its height hh)
fn reel(k: &mut K, e: E, x: f32, y: f32, hh: f32, cy: f32, o: O) {
    let eh = k.geo.get(e).map_or(1., |g| g.h.max(1.));
    let (v0, v1) = ((cy - hh / 2. - (y - eh / 2.)) / eh, (cy + hh / 2. - (y - eh / 2.)) / eh);
    k.card(e, x, y, O { crop: [0., v0.max(0.), 1., v1.min(1.)], ..o });
}

// Story text's layout and boxes: the words in at most two rows of about the same length (more only for a long shot),
// all one size, each row in the middle; then each row's box as its own entry (an item: its first word, its middle, its
// top edge), with what it adds where it meets the row above — the corners there made square, curving out into the
// wider row's edge — and a strip over the seam, so the rows read as one shape.
fn story_prep(s: &mut Shot, fo: &mut Fonts) {
    use vello_cpu::kurbo::{Affine, BezPath, Rect, RoundedRect, RoundedRectRadii, Shape};
    let (bx, n) = (s.lay.bx, s.lay.words.len());
    let len = |a: usize, z: usize| s.lay.words[a..z].iter().map(|w| w.t.chars().count() + 1).sum::<usize>();
    if n >= 2 && len(0, n) > 11 && s.lay.rows.len() <= 2 {
        let k = (1..n).min_by_key(|&k| len(0, k).abs_diff(len(k, n))).unwrap();
        s.lay.rows = vec![(0..k).collect(), (k..n).collect()];
    }
    let fnt = s.lay.words[0].fnt();
    let sp = fo.width(fnt, " ", 100.);
    let w100: Vec<f32> = s.lay.rows.iter().map(|r| r.iter().map(|&k| fo.width(fnt, &s.lay.words[k].t, 100.) + sp).sum::<f32>() - sp).collect();
    let (ww, hh, lh) = (bx.x1 - bx.x0, bx.y1 - bx.y0, 1.24);
    let f = least(w100.iter().map(|w| ww * 0.78 / w.max(1.) * 100.)).min(hh * 0.15).min(hh * 0.8 / (lh * s.lay.rows.len() as f32));
    let mut y = s.lay.cy - f * lh * (s.lay.rows.len() as f32 - 1.) / 2.;
    for (ri, row) in s.lay.rows.iter().enumerate() {
        let mut x = s.lay.cx - w100[ri] * f / 200.;
        for &k in row {
            let w = &mut s.lay.words[k];
            let (k0, tw) = (f / w.fs, fo.width(fnt, &w.t, f));
            (w.asc, w.desc, w.fs, w.w, w.x, w.y, w.ri, w.small) = (w.asc * k0, w.desc * k0, f, tw, x + tw / 2., y, ri, false);
            x += tw + sp * f / 100.;
        }
        y += f * lh;
    }
    words(s, fo, |_| W0);
    // (each row's box: the ink's reach plus even room round it, its corners' radius r)
    let (px, r, dy) = (f * 0.3, f * 0.24, f * 0.04);
    let ws = &s.lay.words;
    let mut bs: Vec<[f32; 4]> = s.lay.rows.iter().map(|row| {
        let (a, z) = (&ws[row[0]], &ws[*row.last().unwrap()]);
        [a.x - a.w / 2. - px, a.y - f * lh / 2. + dy, z.x + z.w / 2. + px, a.y + f * lh / 2. + dy]
    }).collect();
    // (two rows' edges only a hair apart: made one straight edge)
    for i in 1..bs.len() {
        for (e, sd) in [(0, -1f32), (2, 1.)] {
            if (bs[i][e] - bs[i - 1][e]).abs() < r * 0.35 {
                let m = if sd > 0. { bs[i][e].max(bs[i - 1][e]) } else { bs[i][e].min(bs[i - 1][e]) };
                (bs[i][e], bs[i - 1][e]) = (m, m);
            }
        }
    }
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_points((x0 as f64, y0 as f64), (x1 as f64, y1 as f64));
    // (the inside corner at (x, y), reaching rr that way (sx) and up or down (sy): the square there less the circle beyond)
    let flare = |x: f32, y: f32, sx: f32, sy: f32, rr: f32| {
        let (k, mut p) = (0.5523 * rr, BezPath::new());
        p.move_to((x as f64, y as f64));
        p.line_to(((x + sx * rr) as f64, y as f64));
        p.curve_to(((x + sx * (rr - k)) as f64, y as f64), (x as f64, (y + sy * (rr - k)) as f64), (x as f64, (y + sy * rr) as f64));
        p.close_path();
        p
    };
    let mut items = Vec::new();
    for (i, b) in bs.iter().enumerate() {
        // (where two rows meet, both corners on a side turn by half the step between their edges, r at most)
        let step = |e: usize| if i == 0 { r } else { ((b[e] - bs[i - 1][e]).abs() / 2.).min(r) };
        let (tl, tr) = (step(0), step(2));
        let mut ps = vec![RoundedRect::from_rect(rect(b[0], b[1], b[2], b[3]), RoundedRectRadii::new(tl as f64, tr as f64, r as f64, r as f64)).to_path(0.05)];
        let mut up = Vec::new(); // (what it changes of the row above, an entry of its own: it stays put as this row grows)
        if i > 0 {
            let (q, j) = (bs[i - 1], b[1]);
            ps.push(rect(q[0].max(b[0]), j - 1.5, q[2].min(b[2]), j + 1.5).to_path(0.05));
            for (e, sd, rr) in [(0, -1f32, tl), (2, 1., tr)] {
                let (pe, me) = (q[e], b[e]);
                // (the row above's corner here: square where this row is as wide or wider, else turning by rr)
                let c = rect(pe - sd * r, j - r, pe, j);
                let rad = if (pe - me) * sd > 0. { rr as f64 } else { 0. };
                up.push(RoundedRect::from_rect(c, if sd > 0. { RoundedRectRadii::new(0., 0., rad, 0.) } else { RoundedRectRadii::new(0., 0., 0., rad) }).to_path(0.05));
                if (me - pe) * sd > 0. {
                    up.push(flare(pe, j, sd, -1., rr)); // (this row wider: the row above's edge curving out into this row's top)
                    up.push(rect(pe.min(pe + sd * rr), j, pe.max(pe + sd * rr), j + 1.5).to_path(0.05)); // (over the seam, as the strip)
                } else {
                    ps.push(rect(me - sd * r, j, me, j + r).to_path(0.05)); // (narrower or as wide: this row's corner square,
                    if me != pe {
                        ps.push(flare(me, j, sd, 1., rr)); // curving out into the row above's bottom)
                        ps.push(rect(me.min(me + sd * rr), j - 1.5, me.max(me + sd * rr), j).to_path(0.05)); // (over the seam, as the strip)
                    }
                }
            }
        }
        for (k, ps) in [ps, up].into_iter().enumerate().filter(|(_, ps)| !ps.is_empty()) {
            let bb = ps.iter().map(|p| p.bounding_box()).reduce(|a, b| a.union(b)).unwrap();
            let (c, m) = (bb.center(), f as f64 * 0.25);
            let e = s.ents.ent(format!("story|{i}|{k}"), (bb.width() + m * 2.) as f32, (bb.height() + m * 2.) as f32, || {
                ps.into_iter().map(|p| raster::Op { path: Affine::translate((-c.x, -c.y)) * p, stroke: None, ch: Ch::R, alpha: 1. }).collect()
            });
            items.push(Item { e, x: c.x as f32, y: c.y as f32, n: [s.lay.rows[i][0] as f32, (b[0] + b[2]) / 2., b[1], k as f32] });
        }
    }
    s.items = items;
    s.n[0] = f;
}

// fontmix's faces (the page's KIN_MIX): the face, in capitals, how it comes in (rise, punch, write, type, swing,
// stretch), how big
const MIX: [(&Kf, bool, u8, f32); 6] =
    [(&raster::SERIF, false, 0, 1.), (&raster::ANTON, true, 1, 1.), (&raster::SCRIPT, false, 2, 0.95), (&raster::MONO, true, 3, 0.7), (&raster::ABRIL, false, 4, 0.95), (&raster::WIDE, true, 5, 0.8)];

// ---------- the emoji in a word (see emoji.rs) ----------

/// An emoji in a word (its code, as the emoji's files are named) and the word without it.
pub fn split_emoji(w: &str) -> (Option<String>, String) {
    super::emoji::split(w)
}

/// The emoji a word has (fire, love, moon, dil…).
pub fn emoji_for(t: &str) -> Option<String> {
    super::emoji::word(t).filter(|c| super::emoji::has(c))
}

// ---------- the looks ----------

pub static LOOKS: &[Look] = &[
    // grunge block letters, a word a row, each punched in on its beat with a shake
    Look {
        key: "slam",
        pool: Pool::Loud,
        caps: true,
        cap: 0.55,
        wide: 0.88,
        tilt: 0.08,
        wear: 0.55,
        ground: |r| if r.f() < 0.5 { BLOOD } else { NIGHT },
        colors: |r, a, _| Cols { fill: r.pick(&[kc::WHITE, kc::WHITE, kc::YEL, a]), line: kc::DRED, ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.03, ..W0 }),
        draw: |s, k| {
            let amt = s.lay.words.first().map_or(0., |w| w.fs) * 0.06 * k.nw().map_or(0., |nw| 1. - c01(nw.age / 0.3));
            let (dx, dy) = jig(k.now, amt, 0.);
            each(s, k, |k, st, w, i| {
                let o = O { s: (0.55 + 0.45 * e_back(st.age / 0.22)) * (1. + k.kick * 0.03), rz: w.rot, a: c01(st.age / 0.03), g: i as i64, ..O0 };
                k.card(w.e, w.x + dx, w.y + dy, o)
            });
        },
        ..LOOK
    },
    // one row, echoed above and below, the echoes spreading out of it
    Look {
        key: "echo",
        pool: Pool::Loud,
        rows: Rows::Line,
        caps: true,
        cap: 0.24,
        wide: 0.86,
        wear: 0.3,
        ground: |_| BLOOD,
        colors: |r, a, _| Cols { fill: kc::WHITE, line: kc::WHITE, echo: if r.f() < 0.5 { [0.95, 0.25, 0.2] } else { a }, ..CZ },
        prep: |s, fo| words(s, fo, |_| W0),
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let sp = w.fs * 0.98 * e_out(st.age / 0.3);
                for d in [-2i64, -1, 1, 2] {
                    let a = if d.abs() == 1 { 0.55 } else { 0.22 } * c01(st.age / 0.1);
                    k.card(w.e, w.x + d.signum() as f32 * w.fs * 0.05 * d.abs() as f32, w.y + d as f32 * sp, O { fill: Some(s.col.echo), line: Some(s.col.echo), a, g: gk(b'e', i, (d + 2) as usize), ..O0 });
                }
                k.card(w.e, w.x, w.y, O { s: 1. + k.kick * 0.03, a: c01(st.age / 0.03), g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // hand-drawn outlines on paper, boiling (a new hand-drawn frame eight times a second), the longest word boxed
    Look {
        key: "sketch",
        pool: Pool::Calm,
        rows: Rows::Pairs,
        caps: true,
        cap: 0.3,
        wide: 0.8,
        tilt: 0.06,
        wear: 0.15,
        glow: 0.25,
        ground: |_| PAPER,
        colors: |r, _, _| Cols { fill: kc::WHITE, line: kc::INK, echo: if r.f() < 0.5 { kc::RED } else { kc::INK }, ..CZ },
        prep: |s, fo| {
            let n = s.lay.words.len();
            s.pick = if n > 1 { (0..n).fold(0, |bi, i| if s.lay.words[i].t.chars().count() > s.lay.words[bi].t.chars().count() { i } else { bi }) as i32 } else { -1 };
            let h = s.h;
            for (i, w) in s.lay.words.iter_mut().enumerate() {
                let lw = (w.fs * 0.028).max(1.5);
                w.v = (1..=3).map(|v| k_word(fo, &mut s.ents, &w.t, w.fnt(), w.fs, WordO { no_fill: true, jit: h.wrapping_add(i as u32 * 7 + v), lw, ..W0 })).collect();
                if i as i32 == s.pick {
                    w.b = (1..=3).map(|v| k_box(&mut s.ents, w.w + w.fs * 0.25, w.fs * 1.05, (w.fs * 0.025).max(1.5), h.wrapping_add(v * 13))).collect();
                }
            }
        },
        draw: |s, k| {
            let v = (k.now / 125.).floor() as usize % 3;
            each(s, k, |k, st, w, i| {
                let crop = [0., 0., e_out(st.age / 0.3), 1.]; // (drawn on, left to right)
                k.card(w.v[v], w.x, w.y, O { rz: w.rot, crop, g: i as i64, ..O0 });
                if !w.b.is_empty() {
                    k.card(w.b[v], w.x, w.y, O { rz: w.rot, crop: [0., 0., e_out((st.age - 0.15) / 0.4), 1.], line: Some(s.col.echo), g: gk(b'b', 0, 0), ..O0 });
                }
            });
        },
        ..LOOK
    },
    // marker letters, each popping in at its own tilt
    Look {
        key: "marker",
        pool: Pool::Calm,
        caps: true,
        cap: 0.4,
        wide: 0.86,
        tilt: 0.14,
        wear: 0.55,
        font: Some(&raster::MARKER),
        lh: 1.05,
        glow: 0.3,
        ground: |_| PAPER,
        colors: |r, a, _| Cols { fill: r.pick(&[kc::RED, kc::YEL, kc::ORG, a]), line: [0.12, 0.05, 0.04], ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |w| WordO { lw: w.fs * 0.07, ..W0 })
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * 0.035;
                    if la <= 0. {
                        continue;
                    }
                    let (sn, c) = w.rot.sin_cos();
                    let q = 1. - e_out(la / 0.18);
                    k.card(l.e, w.x + l.dx * c, w.y + l.dx * sn + (l.j - 0.5) * w.fs * 0.08, O { s: 1. + 0.55 * q, rz: w.rot + (l.k - 0.5) * 0.18 + q * (l.k - 0.5) * 1.2, a: c01(la / 0.04), g: i as i64, ..O0 });
                }
            });
        },
        ..LOOK
    },
    // the words lying on a floor that runs off into the distance, the camera gliding over it
    Look {
        key: "floor",
        pool: Pool::Calm,
        caps: true,
        cap: 0.5,
        wide: 0.95,
        low_anchor: true,
        wear: 0.2,
        glow: 1.2,
        ground: |_| NIGHT,
        colors: |r, a, _| Cols { fill: if r.f() < 0.7 { kc::WHITE } else { a }, line: [0.4, 0.06, 0.06], ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.025, ..W0 }),
        draw: |s, k| {
            let Some(last) = s.lay.words.last() else { return };
            let age = ((k.now - s.t0) / 1000.) as f32;
            let turn = Turn { p: [s.lay.cx - k.cx, last.y + last.fs / 2. - k.cy, k.f * (1.1 - 0.1 * e_out(age / 5.))], rx: -(0.72 + 0.06 * (k.now / 1600.).sin() as f32), ry: 0., rz: s.roll * 0.4 };
            each(s, k, |k, st, w, i| k.card(w.e, w.x, w.y, O { s: 1. + 0.25 * (1. - e_out(st.age / 0.25)), a: c01(st.age / 0.06), turn: Some(turn), g: i as i64, ..O0 }));
        },
        ..LOOK
    },
    // a tape glitching: the row and its ghosts above and below, rolling
    Look {
        key: "track",
        pool: Pool::Loud,
        rows: Rows::Line,
        caps: true,
        cap: 0.24,
        wide: 0.86,
        wear: 0.2,
        ground: |_| BLOOD,
        colors: |_, _, _| Cols { fill: kc::WHITE, line: kc::WHITE, echo: [0.25, 0.45, 1.], ..CZ },
        prep: |s, fo| words(s, fo, |_| W0),
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                for d in [-1f64, 1.] {
                    let (x, y) = (w.x + n1(k.now / 90. + d) * w.fs * 0.08, w.y + d as f32 * w.fs * (1. + n1(k.now / 140. + d * 3.) * 0.12));
                    k.card(w.e, x, y, O { fill: Some(s.col.echo), line: Some(s.col.echo), a: 0.6, g: gk(b'e', i, (d + 1.) as usize), ..O0 });
                }
                k.card(w.e, w.x, w.y, O { a: c01(st.age / 0.03), g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // a typewriter on paper: each letter struck in turn, a little off its line, the cursor blinking after
    Look {
        key: "typewriter",
        pool: Pool::Calm,
        rows: Rows::Type,
        cap: 0.24,
        wide: 0.86,
        font: Some(&raster::TYPE),
        wear: 0.45,
        glow: 0.15,
        ground: |r| if r.f() < 0.6 { WHITE } else { PAPER },
        colors: |_, _, _| Cols { fill: kc::INK, line: kc::INK, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0);
            let f = s.lay.words[0].fs;
            s.es = vec![k_rect(&mut s.ents, f * 0.5, f * 0.85, 0., 1, Ch::R)];
        },
        draw: |s, k| {
            let (mut at, mut last) = (None, 9f32);
            each(s, k, |k, st, w, i| {
                let step = (st.dur * 0.8 / w.l.len().max(1) as f32).clamp(0.03, 0.08);
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * step;
                    if la < 0. {
                        continue;
                    }
                    last = last.min(la);
                    k.card(l.e, w.x + l.dx, w.y + (l.j - 0.5) * w.fs * 0.06 + w.fs * 0.02 * (1. - c01(la / 0.06)), O { a: 0.78 + l.k * 0.22, g: i as i64, ..O0 });
                    at = Some((w.x + l.dx + l.adv * 0.5 + w.fs * 0.3, w.y));
                }
            });
            if let Some((x, y)) = at.filter(|_| last < 0.3 || (k.now / 530.).floor() as i64 % 2 == 0) {
                k.card(s.es[0], x, y, O { a: 0.85, wear: Some(0.), g: gk(b'c', 0, 0), ..O0 });
            }
        },
        ..LOOK
    },
    // letters dropping in, one after another, bouncing as they land
    Look {
        key: "drop",
        pool: Pool::Loud,
        caps: true,
        cap: 0.4,
        wide: 0.86,
        font: Some(&raster::WIDE),
        lh: 1.05,
        wear: 0.2,
        glow: 1.2,
        ground: |r| if r.f() < 0.5 { NIGHT } else { BLOOD },
        colors: |r, a, _| Cols { fill: r.pick(&[kc::WHITE, kc::YEL, a]), line: kc::DRED, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |w| WordO { lw: w.fs * 0.025, ..W0 })
        },
        draw: |s, k| {
            let y0 = s.lay.bx.y0;
            each(s, k, |k, st, w, i| {
                let room = (w.y - w.fs * 0.55 - y0).min(w.fs * 1.1).max(w.fs * 0.2);
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * 0.03;
                    if la > 0. {
                        k.card(l.e, w.x + l.dx, w.y - room * (1. - e_bounce(la / 0.55)), O { rz: (1. - e_out(la / 0.5)) * (l.k - 0.5) * 0.9, a: c01(la / 0.05), g: i as i64, ..O0 });
                    }
                }
            });
        },
        ..LOOK
    },
    // a code decoding: random characters flickering, each settling on its letter in turn
    Look {
        key: "decode",
        pool: Pool::Calm,
        rows: Rows::Pairs,
        caps: true,
        cap: 0.3,
        wide: 0.82,
        font: Some(&raster::CRT),
        lh: 0.9,
        glow: 1.4,
        ground: |_| INK,
        colors: |r, a, _| Cols { fill: if r.f() < 0.5 { [0.55, 1., 0.7] } else { mix3(a, ONE, 0.3) }, line: NONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0);
            glyphs(s, fo, "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#%&@$*+=?!<>/");
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let n = w.l.len();
                let span = (st.dur * 0.9).min(n as f32 * 0.06) + 0.08;
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - span * (j + 1) as f32 / n as f32;
                    if la < 0. {
                        let g = w.v[hpick((i * 31 + j) as f64 * 12.9 + (k.now / 55.).floor() * 78.2, 43758., w.v.len())];
                        k.card(g, w.x + l.dx, w.y, O { a: 0.55, g: i as i64, ..O0 });
                    } else {
                        k.card(l.e, w.x + l.dx, w.y, O { fill: Some(if la < 0.08 { ONE } else { s.col.fill }), g: i as i64, ..O0 });
                    }
                }
            });
        },
        ..LOOK
    },
    // words flying in out of the dark, each the next one nearer; the ones before falling back
    Look {
        key: "depth",
        pool: Pool::Both,
        caps: true,
        cap: 0.42,
        wide: 0.86,
        font: Some(&raster::ORBIT),
        glow: 1.6,
        ground: |_| NIGHT,
        colors: |r, a, _| Cols { fill: if r.f() < 0.5 { kc::WHITE } else { a }, line: mix3(a, NONE, 0.5), ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.02, ..W0 }),
        draw: |s, k| {
            let turn = Turn { p: [0., 0., k.f * 1.3], rx: (k.now / 2900.).sin() as f32 * 0.06, ry: (k.now / 2100.).sin() as f32 * 0.14, rz: 0. };
            each(s, k, |k, st, w, i| {
                let back = k.ws.get(i + 1).filter(|n| n.sung).map_or(0., |n| c01(n.age / 0.8));
                let f = k.f;
                let z = |t: f32| f * (1. + 4. * (1. - e_back(t / 0.45))) * (1. + 0.3 * back);
                for j in (1..=3).rev() {
                    let ta = st.age - j as f32 * 0.035;
                    if ta > 0. && st.age < 0.4 {
                        k.card(w.e, w.x, w.y, O { z: Some(z(ta)), a: 0.22 / j as f32, turn: Some(turn), g: gk(b't', i, j), ..O0 });
                    }
                }
                k.card(w.e, w.x, w.y, O { z: Some(z(st.age)), a: c01(st.age / 0.08) * (1. - 0.45 * back), turn: Some(turn), g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // thick extruded 3D letters, swaying so their depth shows, each word punching out toward the lens
    Look {
        key: "extrude",
        pool: Pool::Loud,
        caps: true,
        cap: 0.4,
        wide: 0.78,
        wear: 0.3,
        glow: 1.,
        ground: |r| if r.f() < 0.5 { BLOOD } else { NIGHT },
        colors: |r, a, _| Cols { fill: r.pick(&[kc::WHITE, kc::YEL, a]), line: kc::DRED, ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.03, ..W0 }),
        draw: |s, k| {
            const N: usize = 12;
            each(s, k, |k, st, w, i| {
                let zf = k.f * (1. + 1.6 * (1. - e_back(st.age / 0.38)));
                let (d, back) = (w.fs * 0.45, s.col.fill.map(|v| v * 0.18));
                let turn = Turn { p: [w.x - k.cx, w.y - k.cy, zf], rx: 0.2 * (k.now / 2600. + i as f64 * 2.).sin() as f32, ry: 0.38 * (k.now / 1900. + i as f64).sin() as f32, rz: 0. };
                for j in (0..N).rev() {
                    let c = mix3(s.col.fill, back, j as f32 / (N - 1) as f32 * 0.9 + if j > 0 { 0.1 } else { 0. });
                    let o = O { z: Some(zf + d * j as f32 / (N - 1) as f32), fill: Some(c), line: Some(if j > 0 { c } else { s.col.line }), a: c01(st.age / 0.05), turn: Some(turn), g: i as i64, ..O0 };
                    k.card(w.e, w.x, w.y, o);
                }
            });
        },
        ..LOOK
    },
    // each word in two halves sliding together from either side, a flash where they meet
    Look {
        key: "split",
        pool: Pool::Loud,
        caps: true,
        cap: 0.36,
        wide: 0.8,
        font: Some(&raster::WIDE),
        lh: 1.05,
        wear: 0.15,
        glow: 0.9,
        ground: |r| if r.f() < 0.5 { INK } else { BLOOD },
        colors: |r, a, _| Cols { fill: if r.f() < 0.6 { kc::WHITE } else { a }, line: kc::DRED, ..CZ },
        prep: |s, fo| {
            words(s, fo, |w| WordO { lw: w.fs * 0.02, ..W0 });
            for w in s.lay.words.iter_mut() {
                w.b = vec![k_rect(&mut s.ents, w.w * 1.1, (w.fs * 0.025).max(2.), 0., 1, Ch::R)];
            }
        },
        draw: |s, k| {
            let b = s.lay.bx;
            each(s, k, |k, st, w, i| {
                let dist = ((b.x1 - b.x0) * 0.3).min(b.x1 - (w.x + w.w / 2.)).min((w.x - w.w / 2.) - b.x0) * (1. - e_out(st.age / 0.32));
                let a = c01(st.age / 0.05);
                k.card(w.e, w.x - dist.max(0.), w.y, O { crop: [0., 0., 1., 0.5], a, g: gk(b't', i, 0), ..O0 });
                k.card(w.e, w.x + dist.max(0.), w.y, O { crop: [0., 0.5, 1., 1.], a, g: gk(b'b', i, 0), ..O0 });
                let lock = st.age - 0.32;
                if lock > 0. && lock < 0.3 {
                    k.card(w.b[0], w.x, w.y, O { fill: Some(ONE), a: 1. - lock / 0.3, wear: Some(0.), g: gk(b's', i, 0), ..O0 });
                    if flash_ok(s, k, gk(b's', i, 0)) {
                        k.flash = k.flash.max(0.6 * (1. - lock / 0.15));
                    }
                }
            });
        },
        ..LOOK
    },
    // glossy Y2K chrome, popping in with a wobble (no glints twinkling on it: clutter, taken out 22 Dec)
    Look {
        key: "chrome",
        pool: Pool::Loud,
        caps: true,
        cap: 0.4,
        wide: 0.84,
        font: Some(&raster::WIDE),
        lh: 1.05,
        glow: 0.9,
        ground: |_| Y2K,
        colors: |r, a, _| Cols { fill: if r.f() < 0.5 { [0.6, 0.72, 1.] } else { a }, line: ONE, ..CZ },
        prep: |s, fo| {
            words(s, fo, |w| WordO { lw: w.fs * 0.035, ..W0 });
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let side = if i % 2 == 1 { 1. } else { -1. };
                k.card(w.e, w.x, w.y, O { s: 0.3 + 0.7 * e_elastic(st.age / 0.7), rz: (1. - e_out(st.age / 0.5)) * 0.25 * side, mode: 1., a: c01(st.age / 0.05), g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // neon tubes lighting up letter by letter, flickering as they catch
    Look {
        key: "neon",
        pool: Pool::Calm,
        cap: 0.38,
        wide: 0.84,
        font: Some(&raster::NEON),
        lh: 1.05,
        glow: 0.5,
        ground: |_| INK,
        colors: |_, a, b| Cols { fill: mix3(a, ONE, 0.75), line: a, echo: b, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| WordO { neon: true, ..W0 })
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let tube = if i % 2 == 1 { s.col.echo } else { s.col.line };
                let core = mix3(tube, ONE, 0.65);
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * 0.02;
                    if la <= 0. {
                        continue;
                    }
                    let flick = (((i * 13 + j) as f64 * 91.7 + (k.now / 45.).floor() * 12.3).sin().abs() % 1.) as f32;
                    let on = if la < 0.45 { if flick > 0.55 - la * 0.9 { 1. } else { 0.12 } } else if flick > 0.997 { 0.35 } else { 1. };
                    k.card(l.e, w.x + l.dx, w.y, O { fill: Some(core), line: Some(tube), mode: 2., a: on, g: i as i64, ..O0 });
                }
            });
        },
        ..LOOK
    },
    // an editorial stack: every row as wide as the rest, short words small in italic, rules between, small type round it;
    // each word slides up into its row
    Look {
        key: "stack",
        pool: Pool::Calm,
        rows: Rows::Justify,
        caps: true,
        cap: 0.3,
        room: 0.7,
        kicker: Some(&raster::SERIF),
        lh: 0.92,
        wear: 0.1,
        glow: 0.2,
        ground: |r| if r.f() < 0.5 { WHITE } else { PAPER },
        colors: |_, _, _| Cols { fill: kc::INK, line: kc::INK, echo: kc::RED, ..CZ },
        prep: |s, fo| {
            let mut r = Rand::new(s.h);
            s.pick = (r.f() * s.lay.words.len() as f32) as i32;
            words(s, fo, |_| W0);
            let ws = &s.lay.words;
            let (x0, x1) = (least(ws.iter().map(|w| w.x - w.w / 2.)), most(ws.iter().map(|w| w.x + w.w / 2.)));
            let y0 = least(ws.iter().map(|w| w.y - w.asc));
            let lf = (least(ws.iter().map(|w| w.fs)) * 0.14).max(11.);
            let rows = &s.lay.rows;
            let mut items = Vec::new();
            // (a rule between two big rows: none by a small italic one, which it would crowd)
            for i in 0..rows.len().saturating_sub(1) {
                let (w, nx) = (&ws[rows[i][0]], &ws[rows[i + 1][0]]);
                if !w.small && !nx.small {
                    let e = k_rect(&mut s.ents, x1 - x0, (lf * 0.12).max(1.5), 0., 1, Ch::R);
                    items.push(Item { e, x: (x0 + x1) / 2., y: (w.y + w.desc + nx.y - nx.asc) / 2., n: [rows[i][0] as f32, 1., 0., 0.] });
                }
            }
            // (all three over the words: under them, the area's edge could push one into them)
            let sec = if s.sec.is_empty() { "Lyrics" } else { &s.sec }.to_uppercase();
            for (t, x, side) in [(format!("№ {:02}", s.line_no + 1), x0, -1.), (clock(s.line_t), x1, 1.), (sec, (x0 + x1) / 2., 0.)] {
                let e = k_word(fo, &mut s.ents, &t, Fnt::Kf(&raster::MONO), lf, W0);
                items.push(Item { e, x: x - side * s.ents.list[e].tw / 2., y: y0 - lf * 1.2, n: [0.; 4] });
            }
            s.items = items;
        },
        draw: |s, k| {
            for (j, it) in s.items.iter().enumerate() {
                if it.n[1] == 0. {
                    k.card(it.e, it.x, it.y, O { a: 0.75, wear: Some(0.), g: gk(b'l', j, 0), ..O0 });
                } else if let Some(&st) = k.ws.get(it.n[0] as usize).filter(|st| st.sung) {
                    k.card(it.e, it.x, it.y, O { crop: [0., 0., e_out(st.age / 0.5), 1.], wear: Some(0.), g: gk(b'r', it.n[0] as usize, 0), ..O0 });
                }
            }
            each(s, k, |k, st, w, i| {
                let dy = 1. - e_out(st.age / 0.35);
                let h = k.geo[w.e].h;
                k.card(w.e, w.x, w.y + dy * h, O { crop: [0., 0., 1., 1. - dy], fill: Some(if i as i32 == s.pick { s.col.echo } else { s.col.fill }), g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // ink on white paper, the whole phrase there in pencil; each word inked as it's sung, a highlighter swiped behind it
    Look {
        key: "highlighter",
        pool: Pool::Calm,
        rows: Rows::Pairs,
        cap: 0.3,
        wide: 0.8,
        font: Some(&raster::DISPLAY),
        lh: 1.15,
        wear: 0.1,
        glow: 0.1,
        ground: |_| WHITE,
        colors: |r, _, _| Cols { fill: kc::INK, line: kc::INK, hl: r.pick(&[[1., 0.88, 0.2], [1., 0.45, 0.75], [0.45, 1., 0.5]]), ..CZ },
        prep: |s, fo| {
            words(s, fo, |_| W0);
            let h = s.h;
            for (i, w) in s.lay.words.iter_mut().enumerate() {
                w.b = vec![k_rect(&mut s.ents, w.w * 1.1, w.fs * 0.62, 0.2, h.wrapping_add(i as u32), Ch::R), k_rect(&mut s.ents, w.w * 1.04, w.fs * 0.3, 0.3, h.wrapping_add(i as u32 + 99), Ch::R)];
            }
        },
        draw: |s, k| {
            for (i, w) in s.lay.words.iter().enumerate() {
                let Some(&st) = k.ws.get(i) else { continue };
                let rz = ((i * 7 % 5) as f32 - 2.) * 0.008; // (each swipe at its own slight slant)
                if st.sung {
                    // (a marker's two passes: the second thinner and a touch late)
                    let sw = st.p.max(e_out(st.age / 0.35));
                    k.card(w.b[0], w.x, w.y + w.fs * 0.06, O { rz, crop: [0., 0., sw, 1.], fill: Some(s.col.hl), a: 0.8, wear: Some(0.3), g: gk(b'h', i, 0), ..O0 });
                    let sw2 = st.p.max(e_out((st.age - 0.12) / 0.35));
                    k.card(w.b[1], w.x, w.y + w.fs * 0.2, O { rz: -rz, crop: [0., 0., sw2, 1.], fill: Some(s.col.hl), a: 0.45, wear: Some(0.4), g: gk(b'h', i, 1), ..O0 });
                    k.card(w.e, w.x + w.fs * 0.015, w.y + w.fs * 0.03, O { fill: Some(kc::GREY), a: 0.12 * c01(st.age / 0.2), blur: 0.3, g: i as i64, ..O0 }); // (the ink's faint shadow)
                }
                let lift = if st.sung { e_out(st.age / 0.25) } else { 0. }; // (inked: lifted a hair off the page)
                k.card(w.e, w.x, w.y - w.fs * 0.015 * lift, O { fill: Some(if st.sung { s.col.fill } else { kc::GREY }), a: if st.sung { 0.45 + 0.55 * lift } else { 0.4 }, g: i as i64, ..O0 });
            }
        },
        ..LOOK
    },
    // letters riding a wave that runs along the line with the music, rising in as they're sung
    Look {
        key: "ripple",
        pool: Pool::Both,
        rows: Rows::Line,
        caps: true,
        cap: 0.28,
        wide: 0.86,
        wear: 0.15,
        glow: 1.4,
        ground: |_| NIGHT,
        colors: |_, a, b| Cols { fill: a, line: kc::DRED, echo: b, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |w| WordO { lw: w.fs * 0.02, ..W0 })
        },
        draw: |s, k| {
            let all: usize = s.lay.words.iter().map(|w| w.l.len()).sum();
            let mut at = 0usize;
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let (la, n) = (st.age - j as f32 * 0.02, at);
                    at += 1;
                    let ph = n as f64 * 0.55 - k.now / 180.;
                    if la <= 0. {
                        continue;
                    }
                    let fill = mix3(s.col.fill, s.col.echo, if all > 1 { n as f32 / (all - 1) as f32 } else { 0. });
                    let y = w.y + ph.sin() as f32 * w.fs * 0.07 * (0.5 + k.kick) + w.fs * 0.45 * (1. - e_out(la / 0.3));
                    k.card(l.e, w.x + l.dx, y, O { rz: ph.cos() as f32 * 0.08, fill: Some(fill), a: c01(la / 0.06), g: i as i64, ..O0 });
                }
            });
        },
        ..LOOK
    },
    // a strobe: each word alone, huge, black on white then white on black, flashing in with a shake
    Look {
        key: "strobe",
        pool: Pool::Loud,
        rows: Rows::One,
        caps: true,
        cap: 0.55,
        wide: 0.9,
        font: Some(&raster::STENCIL),
        wear: 0.1,
        glow: 0.4,
        ground: |_| WHITE,
        colors: |_, _, _| Cols { fill: kc::INK, line: kc::INK, ..CZ },
        prep: |s, fo| words(s, fo, |_| W0),
        draw: |s, k| {
            let Some(st) = k.nw() else { return };
            let i = k.nk as usize;
            let w = &s.lay.words[i];
            let (dx, dy) = jig(k.now, w.fs * 0.08 * (1. - c01(st.age / 0.3)), 0.);
            let lit = flash_ok(s, k, i as i64); // (black and white swap with a flash: on the words that may)
            if lit && s.cell.get() != i as i64 + 1 {
                s.cell.set(i as i64 + 1);
                DARK.with(|d| d.set(!d.get()));
            }
            let dark = k.bg.map_or(DARK.with(|d| d.get()), |lit| !lit);
            k.ground = Some(if dark { INK } else { WHITE });
            k.card(w.e, w.x + dx, w.y + dy, O { s: 1.15 - 0.15 * e_out(st.age / 0.12), fill: Some(if dark { kc::WHITE } else { kc::INK }), g: i as i64, ..O0 });
            if lit && st.age < 0.05 {
                k.invert = 1.;
            }
            if lit {
                k.flash = k.flash.max(0.5 * (1. - c01(st.age / 0.1)));
            }
        },
        ..LOOK
    },
    // each word on a face of a cube, which turns to the next face as the next word's sung
    Look {
        key: "cube",
        pool: Pool::Loud,
        rows: Rows::One,
        caps: true,
        cap: 0.32,
        wide: 0.5,
        wear: 0.15,
        glow: 1.1,
        ground: |r| if r.f() < 0.5 { INK } else { NIGHT },
        colors: |r, a, _| Cols { fill: if r.f() < 0.5 { kc::WHITE } else { a }, line: kc::DRED, echo: a, ..CZ },
        prep: |s, fo| {
            let rr = most(s.lay.words.iter().map(|w| w.w)) / 2. * 1.12;
            let fs = most(s.lay.words.iter().map(|w| w.fs));
            s.n[0] = rr;
            s.es = vec![k_rect(&mut s.ents, rr * 2., fs * 1.5, 0., 1, Ch::R)];
            words(s, fo, |w| WordO { lw: w.fs * 0.025, ..W0 });
        },
        draw: |s, k| {
            let Some(st) = k.nw() else { return };
            let th = (k.nk as f32 - 1. + e_back(st.age / 0.5)) * PI / 2.;
            let rr = s.n[0];
            for (i, w) in s.lay.words.iter().enumerate() {
                let a = i as f32 * PI / 2. - th;
                if a.cos() < 0.05 || (!k.ws[i].sung && i as i32 != k.nk) {
                    continue;
                }
                let o = O { z: Some(k.f + rr - rr * a.cos()), ry: -a, g: gk(b'f', i, 0), ..O0 };
                k.card(s.es[0], w.x + rr * a.sin(), w.y, O { fill: Some([0.06, 0.05, 0.07]), a: 0.7, wear: Some(0.), ..o });
                k.card(w.e, w.x + rr * a.sin(), w.y, O { fill: Some(if i % 2 == 1 { s.col.echo } else { s.col.fill }), ..o });
            }
        },
        ..LOOK
    },
    // a split-flap board: each letter on its own tile, flipping through letters till it lands on its own
    Look {
        key: "flap",
        pool: Pool::Calm,
        rows: Rows::Type,
        caps: true,
        cap: 0.26,
        wide: 0.9,
        font: Some(&raster::MONO),
        lh: 1.25,
        glow: 0.7,
        ground: |_| INK,
        colors: |r, _, _| Cols { fill: if r.f() < 0.6 { [0.98, 0.93, 0.78] } else { [1., 0.82, 0.25] }, line: NONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0);
            glyphs(s, fo, "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789");
            for w in s.lay.words.iter_mut() {
                let fs = w.fs;
                for l in w.l.iter_mut() {
                    l.t = k_rect(&mut s.ents, l.adv * 0.92, fs * 1.12, 0., 1, Ch::R);
                }
                w.b = vec![k_rect(&mut s.ents, w.l.first().map_or(fs, |l| l.adv) * 0.92, (fs * 0.025).max(1.), 0., 1, Ch::R)];
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let n = w.l.len();
                let span = (st.dur * 0.9).min(n as f32 * 0.07) + 0.1;
                for (j, l) in w.l.iter().enumerate() {
                    let (la, x) = (st.age - span * (j + 1) as f32 / n as f32, w.x + l.dx);
                    let ta = c01(st.age / 0.08);
                    k.card(l.t, x + w.fs * 0.03, w.y + w.fs * 0.06, O { fill: Some(NONE), blur: 0.25, a: ta * 0.7, g: i as i64, ..O0 }); // (its shadow)
                    k.card(l.t, x, w.y, O { fill: Some([0.11, 0.11, 0.13]), a: ta, g: i as i64, ..O0 });
                    k.card(l.t, x, w.y, O { crop: [0., 0., 1., 0.5], fill: Some([0.17, 0.17, 0.2]), a: ta, g: i as i64, ..O0 }); // (its top flap, lit)
                    if la < 0. {
                        // (still flipping: a letter a flap, each flap folding down)
                        let (step, ph) = ((k.now / 70.).floor(), (k.now % 70. / 70.) as f32);
                        let g = w.v[hpick((i * 37 + j) as f64 * 9.1 + step * 3.7, 9999., w.v.len())];
                        k.card(g, x, w.y, O { sy: (ph * PI / 2.).cos().abs().max(0.08), a: 0.85, g: i as i64, ..O0 });
                    } else {
                        // (landed: no flash of light on it — a board's letter just stops, as the page had it; taken out 22 Dec)
                        k.card(l.e, x, w.y, O { sy: if la < 0.07 { (la / 0.07).max(0.08) } else { 1. }, g: i as i64, ..O0 });
                    }
                    k.card(w.b[0], x, w.y, O { fill: Some(NONE), a: 0.9, g: i as i64, ..O0 });
                }
            });
        },
        ..LOOK
    },
    // letters spinning in on their uprights, one after another, from edge-on
    Look {
        key: "flip",
        pool: Pool::Loud,
        caps: true,
        cap: 0.44,
        wide: 0.86,
        wear: 0.25,
        glow: 1.,
        ground: |r| if r.f() < 0.5 { BLOOD } else { INK },
        colors: |r, a, _| Cols { fill: r.pick(&[kc::WHITE, kc::YEL, a]), line: kc::DRED, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |w| WordO { lw: w.fs * 0.025, ..W0 })
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * 0.03;
                    if la > 0. {
                        k.card(l.e, w.x + l.dx, w.y, O { ry: PI / 2. * (1. - e_back(la / 0.4)) * if j % 2 == 1 { 1. } else { -1. }, a: c01(la / 0.05), g: i as i64, ..O0 });
                    }
                }
            });
        },
        ..LOOK
    },
    // the word at the front of a tunnel of itself, the copies spiralling away into the dark (and coming on, on and on)
    Look {
        key: "tunnel",
        pool: Pool::Loud,
        rows: Rows::One,
        caps: true,
        cap: 0.32,
        wide: 0.62,
        font: Some(&raster::ORBIT),
        glow: 1.5,
        ground: |_| NIGHT,
        colors: |_, a, _| Cols { fill: kc::WHITE, line: mix3(a, NONE, 0.5), echo: a, ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.02, ..W0 }),
        draw: |s, k| {
            let Some(st) = k.nw() else { return };
            let w = &s.lay.words[k.nk as usize];
            let fr = (k.now / 650.) % 1.;
            for i in (1..=7).rev() {
                let d = (i as f64 - fr) as f32;
                let fade = c01(d / 0.8) * (1. - i as f32 / 8.);
                let fill = if i % 2 == 1 { s.col.echo } else { s.col.fill };
                let (z, rz) = (k.f * (1. + d * 0.55), d * 0.22 + (k.now / 1300.).sin() as f32 * 0.1);
                let o = O { z: Some(z), rz, fill: Some(fill), line: Some(s.col.echo), a: 0.55 * fade * c01(st.age / 0.2), g: gk(b't', 0, i), ..O0 };
                k.card(w.e, w.x, w.y, o);
            }
            k.card(w.e, w.x, w.y, O { s: 0.6 + 0.4 * e_back(st.age / 0.3), a: c01(st.age / 0.05), g: gk(b'w', 0, 0), ..O0 });
        },
        ..LOOK
    },
    // handwriting, written in as it's sung (no spark at the pen: clutter, taken out 22 Dec)
    Look {
        key: "script",
        pool: Pool::Calm,
        rows: Rows::Pairs,
        cap: 0.3,
        wide: 0.8,
        font: Some(&raster::SCRIPT),
        lh: 1.15,
        glow: 0.8,
        ground: |r| if r.f() < 0.5 { PAPER } else { NIGHT },
        colors: |_, _, _| Cols { fill: [1., 0.8, 0.45], line: [1., 0.8, 0.45], ..CZ },
        prep: |s, fo| {
            words(s, fo, |_| W0);
            if s.ground == PAPER {
                s.col = Cols { fill: kc::INK, line: kc::INK, ..CZ };
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let p = e_out(st.age / (st.dur * 0.85).max(0.35));
                k.card(w.e, w.x, w.y, O { crop: [0., 0., p, 1.], g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // stickers slapped on: a thick white border, a shadow lifting off as each lands
    Look {
        key: "sticker",
        pool: Pool::Both,
        caps: true,
        cap: 0.4,
        wide: 0.78,
        lh: 1.22,
        tilt: 0.14,
        glow: 0.2,
        ground: |r| r.pick(&[PAPER, WHITE, BLOOD]),
        colors: |_, a, _| Cols { fill: a, line: ONE, ..CZ },
        prep: |s, fo| {
            words(s, fo, |_| W0);
            words_b(s, fo, |w| WordO { lw: w.fs * 0.11, ..W0 });
        },
        draw: |s, k| {
            let p = [[1., 0.35, 0.6], [1., 0.85, 0.2], [0.3, 0.85, 1.], s.col.fill, [0.6, 1., 0.3]];
            each(s, k, |k, st, w, i| {
                let land = e_back(st.age / 0.3);
                let o = O { s: 1.5 - 0.5 * land, rz: w.rot * (3. - 2. * land), a: c01(st.age / 0.04), g: i as i64, ..O0 };
                let lift = w.fs * (0.03 + 0.05 * (1. - c01(st.age / 0.3)));
                k.card(w.b[0], w.x + lift, w.y + lift * 1.4, O { fill: Some(NONE), line: Some(NONE), a: 0.35 * o.a, ..o });
                k.card(w.b[0], w.x, w.y, O { fill: Some(ONE), line: Some(ONE), ..o });
                k.card(w.e, w.x, w.y, O { fill: Some(p[(i + s.h as usize) % p.len()]), ..o });
            });
        },
        ..LOOK
    },
    // 8-bit arcade type: letters stepping in, in a retro set of colours, a hard shadow under each
    Look {
        key: "arcade",
        pool: Pool::Loud,
        rows: Rows::Pairs,
        caps: true,
        cap: 0.2,
        wide: 0.86,
        font: Some(&raster::PIXEL),
        lh: 1.5,
        glow: 0.9,
        ground: |_| INK,
        colors: |_, _, _| Cols { fill: ONE, line: NONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0)
        },
        draw: |s, k| {
            const P: [[f32; 3]; 5] = [[1., 0.3, 0.3], [1., 0.85, 0.2], [0.3, 1., 0.5], [0.3, 0.7, 1.], [1., 0.45, 1.]];
            let mut n = 0;
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let (la, c) = (st.age - j as f32 * 0.04, P[(n + i) % P.len()]);
                    n += 1;
                    if la <= 0. {
                        continue;
                    }
                    let (sc, sh) = ((e_out(la / 0.2) * 4.).round() / 4., w.fs * 0.09);
                    k.card(l.e, w.x + l.dx + sh, w.y + sh, O { s: sc, fill: Some([0.08, 0.02, 0.15]), g: i as i64, ..O0 });
                    k.card(l.e, w.x + l.dx, w.y, O { s: sc, fill: Some(c), g: i as i64, ..O0 });
                }
            });
        },
        ..LOOK
    },
    // graffiti sprayed onto the wall: the paint coming in as speckles that fill up, a dark outline, a few drips running
    Look {
        key: "graffiti",
        pool: Pool::Loud,
        cap: 0.4,
        wide: 0.86,
        font: Some(&raster::GRAFFITI),
        lh: 1.05,
        tilt: 0.08,
        glow: 0.4,
        ground: |_| PAPER,
        colors: |r, a, _| Cols { fill: r.pick(&[[0.6, 1., 0.25], [1., 0.3, 0.7], [0.3, 0.9, 1.], a]), line: [0.05, 0.05, 0.08], ..CZ },
        prep: |s, fo| {
            let mut r = Rand::new(s.h);
            for w in s.lay.words.iter_mut() {
                w.e = k_word(fo, &mut s.ents, &w.t, w.fnt(), w.fs, WordO { lw: w.fs * 0.06, ..W0 });
                let fs = w.fs;
                // (the drips: under three of its letters, each its own length)
                let ls = letters(fo, w, &mut r);
                w.l = ls
                    .into_iter()
                    .filter(|l| l.k < 0.3)
                    .take(3)
                    .map(|l| Letter { dx: l.dx, e: k_rect(&mut s.ents, fs * 0.045, fs * 0.5, 0., 1, Ch::R), n: [0.5 + l.j * 0.8, 0., 0., 0., 0., 0., 0., 0.], ..Default::default() })
                    .collect();
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                k.card(w.e, w.x, w.y, O { rz: w.rot, wear: Some(0.35 + 1.4 * (1. - e_out(st.age / 0.4))), g: i as i64, ..O0 });
                for d in &w.l {
                    let p = e_out((st.age - 0.3) / 1.4) * d.n[0];
                    if p > 0. {
                        let dh = k.geo[d.e].h;
                        k.card(d.e, w.x + d.dx, w.y + w.desc * 0.8 + dh * 0.5, O { crop: [0., 0., 1., p], fill: Some(s.col.fill), wear: Some(0.2), g: gk(b'd', i, 0), ..O0 });
                    }
                }
            });
        },
        ..LOOK
    },
    // a ransom note: every letter cut out of something else — its own scrap of paper, its own face, its own tilt
    Look {
        key: "collage",
        pool: Pool::Both,
        caps: true,
        cap: 0.32,
        wide: 0.82,
        lh: 1.2,
        wear: 0.1,
        glow: 0.25,
        ground: |r| if r.f() < 0.6 { PAPER } else { BLOOD },
        colors: |_, _, _| Cols { fill: kc::INK, line: kc::INK, ..CZ },
        prep: |s, fo| {
            const SCRAP: [[f32; 3]; 6] = [[0.95, 0.93, 0.88], [1., 0.88, 0.3], [1., 0.55, 0.7], [0.08, 0.08, 0.08], [0.78, 0.76, 0.7], [0.85, 0.1, 0.1]];
            let (mut r, h) = (Rand::new(s.h), s.h);
            for w in s.lay.words.iter_mut() {
                let mut ls = letters(fo, w, &mut r);
                for l in ls.iter_mut() {
                    let f = raster::CUT[(r.f() * raster::CUT.len() as f32) as usize];
                    let bi = (r.f() * SCRAP.len() as f32) as usize;
                    let (bg, dark) = (SCRAP[bi], SCRAP[bi].iter().sum::<f32>() < 1.3 || bi == 5);
                    l.e = k_word(fo, &mut s.ents, &l.ch, Fnt::Kf(f), w.fs * (0.8 + r.f() * 0.2), W0);
                    l.t = k_rect(&mut s.ents, l.adv * 1.05, w.fs * 1.08, 0.06, h.wrapping_add((r.f() * 999.) as u32), Ch::R);
                    let ink = if dark { [0.97, 0.95, 0.9] } else { kc::INK };
                    l.n = [bg[0], bg[1], bg[2], ink[0], ink[1], ink[2], (r.f() - 0.5) * 0.3, (r.f() - 0.5) * w.fs * 0.12];
                }
                w.l = ls;
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * 0.04;
                    if la <= 0. {
                        continue;
                    }
                    let o = O { s: 1. + 0.4 * (1. - e_back(la / 0.22)), rz: l.n[6], g: i as i64, ..O0 };
                    k.card(l.t, w.x + l.dx, w.y + l.n[7], O { fill: Some([l.n[0], l.n[1], l.n[2]]), wear: Some(0.15), ..o });
                    k.card(l.e, w.x + l.dx, w.y + l.n[7], O { fill: Some([l.n[3], l.n[4], l.n[5]]), wear: Some(0.1), ..o });
                }
            });
        },
        ..LOOK
    },
    // the phrase's letters circling on a ring, the word being sung big in the middle of it
    Look {
        key: "ring",
        pool: Pool::Calm,
        rows: Rows::One,
        caps: true,
        cap: 0.2,
        wide: 0.42,
        wear: 0.1,
        glow: 1.2,
        ground: |_| NIGHT,
        colors: |_, a, _| Cols { fill: kc::WHITE, line: kc::DRED, echo: a, ..CZ },
        prep: |s, fo| {
            let mut r = Rand::new(s.h);
            words(s, fo, |_| W0);
            // (the ring: big enough for the phrase in letters of a size that suits it, at most nearly the area's height)
            let b = s.lay.bx;
            let rm = (b.x1 - b.x0).min(b.y1 - b.y0) * 0.42;
            let f = s.lay.words[0].fnt();
            let n: usize = s.lay.words.iter().map(|w| w.t.encode_utf16().count() + 2).sum();
            let fr = (rm * 0.16).min(2. * PI * rm * 0.85 / (n as f32 * 0.62));
            let gap = fo.width(f, "  ", fr);
            let l: f32 = s.lay.words.iter().map(|w| fo.width(f, &w.t, fr) + gap).sum();
            let rr = (rm * 0.7).max(rm.min(l / (2. * PI * 0.85)));
            let (mut at, mut items) = (0., Vec::new());
            for (wi, w) in s.lay.words.iter().enumerate() {
                for ch in w.t.graphemes(true) {
                    let adv = fo.width(f, ch, fr);
                    items.push(Item { e: k_word(fo, &mut s.ents, ch, f, fr, W0), n: [wi as f32, (at + adv / 2.) / rr, 0., 0.], ..Default::default() });
                    at += adv;
                }
                at += gap;
            }
            s.items = items;
            (s.n[0], s.n[1]) = (rr, r.f() * 6.28);
        },
        draw: |s, k| {
            let sp = s.n[1] as f64 + k.now / 5200.;
            let (cx, cy, rr) = (s.lay.cx, s.lay.cy, s.n[0]);
            for c in &s.items {
                let wi = c.n[0] as usize;
                let Some(&st) = k.ws.get(wi) else { continue };
                let a = (c.n[1] as f64 + sp) as f32;
                let (x, y) = (cx + a.cos() * rr, cy + a.sin() * rr);
                // (the words still to come already round the ring, faint: each lit as it's sung)
                let lit = if st.sung { c01(st.age / 0.2) } else { 0. };
                // (the word being sung in the mood's colour on the ring — no glow copies stuck on it or behind the middle
                // word: taken out 22 Dec, as the page had it)
                let o = O { rz: a + PI / 2., fill: Some(if wi as i32 == k.nk { s.col.echo } else { s.col.fill }), a: 0.16 + 0.84 * lit, g: gk(b'r', 0, 0), ..O0 };
                k.card(c.e, x, y, o);
            }
            if let Some(st) = k.nw() {
                let w = &s.lay.words[k.nk as usize]; // (inside the ring, breathing with the kick)
                let sc = (0.5 + 0.5 * e_back(st.age / 0.3)) * (rr * 1.15 / w.w.max(1.)).min(1.6).min(rr * 0.9 / w.fs.max(1.)) * (1. + k.kick * 0.04);
                k.card(w.e, w.x, w.y, O { s: sc, a: c01(st.age / 0.05), g: gk(b'w', 0, 0), ..O0 });
            }
        },
        ..LOOK
    },
    // the word in strips, shoved apart in a glitch and snapping back together (some strips in the wrong colour a moment)
    Look {
        key: "slice",
        pool: Pool::Loud,
        caps: true,
        cap: 0.42,
        wide: 0.8,
        wear: 0.2,
        glow: 0.9,
        ground: |r| if r.f() < 0.5 { INK } else { BLOOD },
        colors: |r, a, _| Cols { fill: kc::WHITE, line: kc::DRED, echo: if r.f() < 0.5 { [0.2, 0.9, 1.] } else { a }, ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.02, ..W0 }),
        draw: |s, k| {
            const N: usize = 7;
            let b = s.lay.bx;
            each(s, k, |k, st, w, i| {
                let (q, step) = (1. - e_out(st.age / 0.45), (k.now / 50.).floor());
                let room = (b.x1 - (w.x + w.w / 2.)).min((w.x - w.w / 2.) - b.x0).min(w.fs * 0.6);
                for j in 0..N {
                    let h = ((i * 17 + j) as f64 * 12.7 + step * 4.1).sin() as f32;
                    let fill = if q > 0.1 && h.abs() > 0.6 { s.col.echo } else { s.col.fill };
                    k.card(w.e, w.x + h * room * q, w.y, O { crop: [0., j as f32 / N as f32, 1., (j + 1) as f32 / N as f32], fill: Some(fill), a: c01(st.age / 0.03), g: gk(b's', i, j), ..O0 });
                }
            });
        },
        ..LOOK
    },
    // a rack focus: each word coming sharp out of a blur as it's sung; the ones before going soft
    Look {
        key: "focus",
        pool: Pool::Calm,
        caps: true,
        cap: 0.42,
        wide: 0.86,
        font: Some(&raster::DISPLAY),
        glow: 1.,
        ground: |r| if r.f() < 0.6 { NIGHT } else { INK },
        colors: |r, a, _| Cols { fill: if r.f() < 0.6 { kc::WHITE } else { a }, line: kc::WHITE, ..CZ },
        prep: |s, fo| words(s, fo, |_| W0),
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let soft = k.ws.get(i + 1).filter(|n| n.sung).map_or(0., |n| c01(n.age / 0.5) * 0.35);
                k.card(w.e, w.x, w.y, O { s: 1.12 - 0.12 * e_out(st.age / 0.45), blur: (1. - e_out(st.age / 0.45)).max(soft), a: c01(st.age / 0.1) * (1. - soft * 0.8), g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // karaoke: the phrase in grey, each word filling with colour as it's sung, a ball bouncing on to the next
    Look {
        key: "karaoke",
        pool: Pool::Calm,
        rows: Rows::Pairs,
        caps: true,
        cap: 0.26,
        wide: 0.84,
        font: Some(&raster::WIDE),
        lh: 1.25,
        glow: 0.8,
        ground: |r| if r.f() < 0.5 { INK } else { BLOOD },
        colors: |_, a, _| Cols { fill: a, line: NONE, echo: [0.35, 0.35, 0.38], ..CZ },
        prep: |s, fo| {
            words(s, fo, |w| WordO { lw: w.fs * 0.04, ..W0 });
            s.es = vec![k_dot(&mut s.ents, s.lay.words[0].fs * 0.24)];
        },
        draw: |s, k| {
            for (i, w) in s.lay.words.iter().enumerate() {
                let Some(&st) = k.ws.get(i) else { continue };
                k.card(w.e, w.x, w.y, O { fill: Some(s.col.echo), a: 0.8, g: i as i64, ..O0 });
                if st.sung {
                    k.card(w.e, w.x, w.y, O { crop: [0., 0., st.p, 1.], g: i as i64, ..O0 });
                }
            }
            if let Some(st) = k.nw().filter(|st| st.p < 1.) {
                let w = &s.lay.words[k.nk as usize];
                let (x, y) = (w.x - w.w / 2. + w.w * st.p, w.y - w.asc - w.fs * (0.18 + 0.4 * (PI * st.p).sin()));
                k.card(s.es[0], x, y, O { fill: Some(ONE), wear: Some(0.), g: gk(b'b', 0, 0), ..O0 });
            }
        },
        ..LOOK
    },
    // the word being sung huge in the middle; the ones before it shrinking off into a list in the corner
    Look {
        key: "spotlight",
        pool: Pool::Loud,
        rows: Rows::One,
        caps: true,
        cap: 0.5,
        wide: 0.8,
        wear: 0.3,
        glow: 1.1,
        ground: |r| if r.f() < 0.5 { BLOOD } else { NIGHT },
        colors: |_, a, _| Cols { fill: kc::WHITE, line: kc::DRED, echo: a, ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.025, ..W0 }),
        draw: |s, k| {
            let (b, small) = (s.lay.bx, 0.22);
            each(s, k, |k, st, w, i| {
                let away = k.ws.get(i + 1).filter(|n| n.sung).map_or(0., |n| e_out(n.age / 0.4));
                let (tx, ty) = (b.x0 + w.w * small / 2., b.y0 + w.fs * small * (0.7 + i as f32 * 1.15));
                let sc = (1. + (small - 1.) * away) * if away != 0. { 1. } else { 0.55 + 0.45 * e_back(st.age / 0.3) };
                let fill = if away != 0. { s.col.echo } else { s.col.fill };
                k.card(w.e, w.x + (tx - w.x) * away, w.y + (ty - w.y) * away, O { s: sc, fill: Some(fill), a: c01(st.age / 0.05), g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // the words over their reflection, as if on still water — the reflection rippling a little
    Look {
        key: "mirror",
        pool: Pool::Calm,
        rows: Rows::Line,
        caps: true,
        cap: 0.26,
        wide: 0.84,
        room: 0.5,
        raise: 0.22,
        font: Some(&raster::DISPLAY),
        glow: 1.1,
        ground: |_| NIGHT,
        colors: |r, a, _| Cols { fill: if r.f() < 0.5 { kc::WHITE } else { a }, line: kc::WHITE, ..CZ },
        prep: |s, fo| words(s, fo, |_| W0),
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let (a, up, axis) = (c01(st.age / 0.15), w.fs * 0.25 * (1. - e_out(st.age / 0.35)), w.y + w.desc);
                k.card(w.e, w.x, w.y + up, O { a, g: i as i64, ..O0 });
                k.card(w.e, w.x + (k.now / 300. + i as f64).sin() as f32 * w.fs * 0.02, 2. * axis - w.y - up, O { sy: -1., a: a * 0.28, blur: 0.25, g: gk(b'm', i, 0), ..O0 });
            });
        },
        ..LOOK
    },
    // jelly letters: dropping in long and wobbling back, squashing on the beat
    Look {
        key: "jelly",
        pool: Pool::Loud,
        caps: true,
        cap: 0.42,
        wide: 0.84,
        glow: 1.,
        ground: |_| INK,
        colors: |_, a, _| Cols { fill: a, line: NONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0)
        },
        draw: |s, k| {
            const P: [[f32; 3]; 5] = [[1., 0.4, 0.65], [1., 0.8, 0.3], [0.45, 0.9, 1.], [0.7, 1., 0.45], [0.8, 0.55, 1.]];
            let mut n = 0usize;
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let (la, c) = (st.age - j as f32 * 0.03, P[(n + s.h as usize) % P.len()]);
                    n += 1;
                    if la <= 0. {
                        continue;
                    }
                    let sy = (1. + 1.2 * (1. - e_elastic(la / 0.8))) * (1. - k.kick * 0.12);
                    k.card(l.e, w.x + l.dx, w.y + w.desc - w.desc * sy, O { sx: 1. / sy.sqrt(), sy, fill: Some(c), a: c01(la / 0.05), g: i as i64, ..O0 });
                }
            });
        },
        ..LOOK
    },
    // TikTok captions: chunky white words with a thick black edge, each popping in as it's sung, the one being sung yellow
    Look {
        key: "captions",
        pool: Pool::Both,
        rows: Rows::Type,
        caps: true,
        cap: 0.17,
        wide: 0.86,
        font: Some(&raster::WIDE),
        lh: 1.3,
        gap: 1.8,
        glow: 0.2,
        ground: |_| NIGHT,
        colors: |r, _, _| Cols { fill: ONE, line: NONE, echo: if r.f() < 0.5 { [1., 0.86, 0.1] } else { [0.35, 1., 0.45] }, ..CZ },
        prep: |s, fo| {
            words(s, fo, |_| W0);
            words_b(s, fo, |w| WordO { no_fill: true, lw: w.fs * 0.2, ..W0 });
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let now = i as i32 == k.nk;
                let o = O { s: (0.6 + 0.4 * e_back(st.age / 0.22)) * if now { 1.08 } else { 1. }, a: c01(st.age / 0.04), g: i as i64, ..O0 };
                k.card(w.b[0], w.x, w.y, O { line: Some(s.col.line), ..o }); // (the black edge under the letters, not over them)
                k.card(w.e, w.x, w.y, O { fill: Some(if now { s.col.echo } else { s.col.fill }), ..o });
            });
        },
        ..LOOK
    },
    // the lyrics as a music app shows them: the phrase in big bold type, dim till each word's sung and lit; the line before
    // above it and the next below, blurred; over the cover's colours, moving
    Look {
        key: "glass",
        pool: Pool::Calm,
        rows: Rows::Type,
        cap: 0.15,
        wide: 0.86,
        left: true,
        font: Some(&raster::UI),
        lh: 1.12,
        glow: 0.55,
        ground: |_| MESH,
        colors: |_, _, _| Cols { fill: ONE, line: ONE, ..CZ },
        prep: |s, fo| {
            words(s, fo, |_| W0);
            let ws = &s.lay.words;
            let (f, b, font) = (ws[0].fs, s.lay.bx, ws[0].fnt());
            let (top, bot) = (least(ws.iter().map(|w| w.y - w.asc)), most(ws.iter().map(|w| w.y + w.desc)));
            let x0 = b.x0 + (b.x1 - b.x0) * 0.04;
            let mut items = Vec::new();
            for (j, (t, y)) in [(&s.around[0], top - f * 0.75), (&s.around[1], bot + f * 0.85)].into_iter().enumerate() {
                if !t.is_empty() {
                    let e = k_word(fo, &mut s.ents, t, font, f * 0.62, W0);
                    items.push(Item { e, x: x0 + s.ents.list[e].w / 2. - f * 0.12, y, n: [j as f32, 0., 0., 0.] });
                }
            }
            s.items = items;
        },
        draw: |s, k| {
            let up = (1. - e_out(((k.now - s.t0) / 450.) as f32)) * s.lay.words[0].fs * 0.6; // (the phrase scrolling up into place)
            for it in &s.items {
                let (a, blur, g) = if it.n[0] == 0. { (0.28, 0.45, b'p') } else { (0.3, 0.3, b'n') };
                k.card(it.e, it.x, it.y + up, O { a, blur, g: gk(g, 0, 0), ..O0 });
            }
            for (i, w) in s.lay.words.iter().enumerate() {
                let Some(&st) = k.ws.get(i) else { continue };
                k.card(w.e, w.x, w.y + up, O { a: if st.sung { 0.35 + 0.65 * e_out(st.age / 0.25) } else { 0.35 }, g: i as i64, ..O0 });
            }
        },
        ..LOOK
    },
    // the words cut out of the album cover: huge letters with the cover showing through them
    Look {
        key: "coverfill",
        pool: Pool::Loud,
        caps: true,
        cap: 0.55,
        wide: 0.9,
        lh: 0.9,
        font: Some(&raster::ANTON), // (its own face, the Poster's, whatever the lyric font: the user's word)
        glow: 0.5,
        ground: |_| INK,
        colors: |_, _, _| Cols { fill: ONE, line: ONE, ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.012, ..W0 }),
        draw: |s, k| {
            let mode = if k.cover { 5. } else { 0. };
            each(s, k, |k, st, w, i| k.card(w.e, w.x, w.y, O { s: 1.1 - 0.1 * e_out(st.age / 0.45), blur: 0.6 * (1. - e_out(st.age / 0.3)), mode, a: c01(st.age / 0.08), g: i as i64, ..O0 }));
        },
        ..LOOK
    },
    // each word solid, with its outline repeated round it in rings, flowing out as it lands
    Look {
        key: "outline",
        pool: Pool::Loud,
        caps: true,
        cap: 0.36,
        wide: 0.7,
        wear: 0.15,
        glow: 1.,
        ground: |r| if r.f() < 0.5 { BLOOD } else { INK },
        colors: |r, a, _| Cols { fill: kc::WHITE, line: kc::DRED, echo: if r.f() < 0.5 { a } else { [1., 0.85, 0.3] }, ..CZ },
        prep: |s, fo| {
            words(s, fo, |w| WordO { lw: w.fs * 0.02, ..W0 });
            words_b(s, fo, |w| WordO { no_fill: true, lw: (w.fs * 0.018).max(1.5), ..W0 });
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                for j in (1..=6).rev() {
                    let e = e_out((st.age - j as f32 * 0.03) / 0.5);
                    if e > 0. {
                        k.card(w.b[0], w.x, w.y, O { s: 1. + j as f32 * 0.1 * e, line: Some(s.col.echo), a: (1. - j as f32 / 7.) * 0.7 * e, wear: Some(0.), g: gk(b'o', i, j), ..O0 });
                    }
                }
                k.card(w.e, w.x, w.y, O { s: 0.7 + 0.3 * e_back(st.age / 0.25), a: c01(st.age / 0.04), g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // soft lowercase italic, drifting up out of a haze as it's sung, glowing
    Look {
        key: "dreamy",
        pool: Pool::Calm,
        rows: Rows::Pairs,
        cap: 0.32,
        wide: 0.8,
        font: Some(&raster::SERIF),
        lh: 1.1,
        glow: 1.4,
        ground: |_| NIGHT,
        colors: |_, a, _| Cols { fill: mix3(a, ONE, 0.6), line: ONE, ..CZ },
        prep: |s, fo| {
            for w in s.lay.words.iter_mut() {
                w.t = w.t.to_lowercase();
            }
            words(s, fo, |_| W0);
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let e = e_out(st.age / 0.8);
                k.card(w.e, w.x + (k.now / 1700. + i as f64).sin() as f32 * w.fs * 0.04, w.y + w.fs * 0.18 * (1. - e), O { blur: 1. - e, a: e, g: i as i64, ..O0 });
            });
        },
        ..LOOK
    },
    // a velocity edit: each word alone, whipped in from the side with a streak behind it, a flash and a shake as it lands
    Look {
        key: "velocity",
        pool: Pool::Loud,
        rows: Rows::One,
        caps: true,
        cap: 0.5,
        wide: 0.86,
        wear: 0.2,
        glow: 0.8,
        ground: |_| INK,
        colors: |_, a, _| Cols { fill: kc::WHITE, line: kc::DRED, echo: a, ..CZ },
        prep: |s, fo| words(s, fo, |w| WordO { lw: w.fs * 0.02, ..W0 }),
        draw: |s, k| {
            let Some(st) = k.nw() else { return };
            let i = k.nk as usize;
            let w = &s.lay.words[i];
            let (dir, e) = (if i % 2 == 1 { -1. } else { 1. }, e_out(st.age / 0.14));
            let (jx, jy) = jig(k.now, w.fs * 0.07 * (1. - c01(st.age / 0.35)), 0.);
            k.ground = Some(if i % 2 == 1 { BLOOD } else { INK });
            let x = w.x + dir * w.fs * 1.4 * (1. - e) + jx;
            if st.age < 0.3 {
                for j in (1..=6).rev() {
                    k.card(w.e, x - dir * w.fs * j as f32 * 0.22 * (1. - c01(st.age / 0.3)), w.y + jy, O { fill: Some(s.col.echo), line: Some(s.col.echo), a: 0.35 / j as f32, g: gk(b'v', 0, j), ..O0 });
                }
            }
            k.card(w.e, x, w.y + jy, O { s: 1.25 - 0.25 * e_out(st.age / 0.2), a: c01(st.age / 0.03), g: gk(b'w', 0, 0), ..O0 });
            if flash_ok(s, k, i as i64) {
                k.flash = k.flash.max(0.55 * (1. - c01(st.age / 0.08)));
            }
        },
        ..LOOK
    },
    // a punch in, then shattering: as the next word's sung, the one before breaks into pieces tumbling off toward the lens
    Look {
        key: "shatter",
        pool: Pool::Loud,
        rows: Rows::One,
        caps: true,
        cap: 0.5,
        wide: 0.86,
        wear: 0.15,
        font: Some(&raster::ANTON), // (as Cover cut-out's)
        glow: 1.,
        ground: |r| if r.f() < 0.5 { BLOOD } else { INK },
        colors: |r, a, _| Cols { fill: if r.f() < 0.6 { kc::WHITE } else { a }, line: kc::DRED, ..CZ },
        prep: |s, fo| {
            // (its pieces, five across and three down: each one's middle, the way it flies, its spin, how far)
            const C: usize = 5;
            const R: usize = 3;
            let mut r = Rand::new(s.h);
            for w in s.lay.words.iter_mut() {
                w.e = k_word(fo, &mut s.ents, &w.t, w.fnt(), w.fs, WordO { lw: w.fs * 0.02, ..W0 });
                let (ew, eh) = (s.ents.list[w.e].w, s.ents.list[w.e].h);
                w.l = (0..C * R)
                    .map(|q| {
                        let (i, j) = (q / R, q % R);
                        let (dx, dy) = (((i as f32 + 0.5) / C as f32 - 0.5) * ew, ((j as f32 + 0.5) / R as f32 - 0.5) * eh);
                        let a = (dy * 2.).atan2(dx) + (r.f() - 0.5) * 0.9;
                        Letter { n: [dx, dy, a.cos(), a.sin() - 0.4, (r.f() - 0.5) * 5., 0.5 + r.f() * 0.7, i as f32, j as f32], ..Default::default() }
                    })
                    .collect();
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let b = k.ws.get(i + 1).filter(|n| n.sung).map_or(-1., |n| n.age);
                if b < 0. {
                    let (jx, jy) = jig(k.now, w.fs * 0.05 * (1. - c01(st.age / 0.25)), 0.);
                    k.card(w.e, w.x + jx, w.y + jy, O { s: 1.3 - 0.3 * e_out(st.age / 0.18), a: c01(st.age / 0.03), g: i as i64, ..O0 });
                    return;
                }
                if b > 0.6 {
                    return;
                }
                if b < 0.05 && flash_ok(s, k, i as i64) {
                    k.flash = k.flash.max(0.35);
                }
                let (f, a) = (e_out(b / 0.6), 1. - c01((b - 0.2) / 0.4));
                let z = k.f * (1. - 0.35 * f);
                for (q, p) in w.l.iter().enumerate() {
                    // (each piece turning round its own middle: the card's middle moved to keep it there)
                    let [dx, dy, vx, vy, sp, d, pi, pj] = p.n;
                    let rz = sp * f;
                    let (sn, c) = rz.sin_cos();
                    let (px, py) = (w.x + dx + vx * w.fs * d * f, w.y + dy + vy * w.fs * d * f + w.fs * 1.2 * b * b);
                    let crop = [pi / 5., pj / 3., (pi + 1.) / 5., (pj + 1.) / 3.];
                    k.card(w.e, px - (dx * c - dy * sn), py - (dx * sn + dy * c), O { crop, rz, z: Some(z), a, g: gk(b'p', i, q), ..O0 });
                }
            });
        },
        ..LOOK
    },
    // letters gathered out of glowing dust: specks streaming in round each one, the letter coming sharp as they meet
    Look {
        key: "dust",
        pool: Pool::Calm,
        caps: true,
        cap: 0.38,
        wide: 0.84,
        font: Some(&raster::TECH),
        lh: 1.05,
        glow: 1.6,
        ground: |_| NIGHT,
        colors: |r, a, _| Cols { fill: if r.f() < 0.5 { kc::WHITE } else { mix3(a, ONE, 0.35) }, line: ONE, echo: mix3(a, ONE, 0.5), ..CZ },
        prep: |s, fo| {
            let mut r = Rand::new(s.h);
            s.es = vec![k_dot(&mut s.ents, s.lay.words[0].fs * 0.08)];
            for w in s.lay.words.iter_mut() {
                let mut ls = letters(fo, w, &mut r);
                for l in ls.iter_mut() {
                    l.e = k_word(fo, &mut s.ents, &l.ch, w.fnt(), w.fs, W0);
                    l.d = (0..6).map(|_| [r.f() * 6.28, w.fs * (0.8 + r.f() * 1.6), (r.f() - 0.5) * w.fs * 0.7, 0.5 + r.f()]).collect();
                }
                w.l = ls;
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let (la, x) = (st.age - j as f32 * 0.03, w.x + l.dx);
                    if la <= 0. {
                        continue;
                    }
                    if la < 0.55 {
                        let t = e_out(la / 0.45);
                        for (q, d) in l.d.iter().enumerate() {
                            let (an, rr) = (d[0] + (1. - t) * 2.2, d[1] * (1. - t));
                            let o = O { s: d[3] * (1. - 0.5 * t), fill: Some(s.col.echo), a: 1. - c01((la - 0.38) / 0.17), wear: Some(0.), g: gk(b'd', i, j * 8 + q), ..O0 };
                            k.card(s.es[0], x + an.cos() * rr, w.y + d[2] * (1. - t) + an.sin() * rr * 0.6, o);
                        }
                    }
                    let e = c01((la - 0.28) / 0.3);
                    if e > 0. {
                        k.card(l.e, x, w.y, O { s: 1.12 - 0.12 * e_out(e), blur: (1. - e) * 0.7, a: e, g: i as i64, ..O0 });
                    }
                }
            });
        },
        ..LOOK
    },
    // typefaces mixed, as edits set them now: each word in another (an italic serif, a tall condensed sans, a script, a
    // monospace, a fat serif, a wide sans), each coming in its own way, a little off the middle
    Look {
        key: "fontmix",
        pool: Pool::Both,
        cap: 0.36,
        wide: 0.84,
        lh: 1.08,
        glow: 0.7,
        ground: |r| if r.f() < 0.6 { INK } else { NIGHT },
        colors: |_, a, _| Cols { fill: kc::WHITE, line: kc::WHITE, echo: a, ..CZ },
        prep: |s, fo| {
            let b = s.lay.bx;
            let ww = b.x1 - b.x0;
            let (mut r, h) = (Rand::new(s.h), s.h as usize);
            for (k, w) in s.lay.words.iter_mut().enumerate() {
                let (kf, caps, how, kk) = MIX[(k + h) % MIX.len()];
                w.t = if caps { w.t.to_uppercase() } else { w.t.to_lowercase() };
                w.font = Some(Fnt::Kf(kf));
                w.n[0] = how as f32;
                let f = w.fnt();
                w.fs = (w.fs * kk).min(ww * 0.84 / fo.width(f, &w.t, 100.).max(1e-3) * 100.);
                let run = fo.run(f, &w.t, w.fs);
                let (a, d) = run.reach();
                (w.w, w.asc, w.desc) = (run.adv, if a > 0. { a } else { w.fs * 0.5 }, if d > 0. { d } else { w.fs * 0.5 });
                w.x = (b.x0 + b.x1) / 2. + if k % 2 == 1 { 1. } else { -1. } * ((ww - w.w) / 2.).max(0.) * 0.35 * r.f();
                w.e = k_word(fo, &mut s.ents, &w.t, f, w.fs, W0);
                if how == 3 {
                    w.l = letters(fo, w, &mut r);
                    for l in w.l.iter_mut() {
                        l.e = k_word(fo, &mut s.ents, &l.ch, f, w.fs, W0);
                    }
                }
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let c = if i % 2 == 1 { s.col.echo } else { s.col.fill };
                let (o, t) = (O { fill: Some(c), line: Some(c), g: i as i64, ..O0 }, st.age);
                match w.n[0] as u8 {
                    0 => k.card(w.e, w.x, w.y + w.fs * 0.3 * (1. - e_out(t / 0.5)), O { blur: 1. - e_out(t / 0.5), a: c01(t / 0.25), ..o }),
                    1 => k.card(w.e, w.x, w.y, O { s: 1.35 - 0.35 * e_back(t / 0.22), a: c01(t / 0.03), ..o }),
                    2 => k.card(w.e, w.x, w.y, O { crop: [0., 0., e_out(t / (st.dur * 0.8).max(0.3)), 1.], ..o }),
                    3 => {
                        for (j, l) in w.l.iter().enumerate() {
                            if t > j as f32 * 0.04 {
                                k.card(l.e, w.x + l.dx, w.y, o);
                            }
                        }
                    }
                    4 => k.card(w.e, w.x, w.y, O { rz: (1. - e_back(t / 0.4)) * 0.35 * if i % 2 == 1 { 1. } else { -1. }, a: c01(t / 0.05), ..o }),
                    _ => k.card(w.e, w.x, w.y + w.desc * (1. - e_elastic(t / 0.7)), O { sy: 0.1 + 0.9 * e_elastic(t / 0.7), a: c01(t / 0.05), ..o }), // (stretching up)
                }
            });
        },
        ..LOOK
    },
    // a film's title: wide-spaced serif capitals drawing together out of a blur, slowly (no lens streak across them:
    // clutter, taken out 22 Dec)
    Look {
        key: "cinema",
        pool: Pool::Calm,
        caps: true,
        cap: 0.26,
        wide: 0.6,
        font: Some(&raster::GARAMOND),
        lh: 1.15,
        glow: 1.3,
        ground: |_| NIGHT,
        colors: |r, _, _| Cols { fill: if r.f() < 0.5 { [1., 0.94, 0.84] } else { [1., 0.84, 0.55] }, line: ONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0);
        },
        draw: |s, k| {
            let ww = s.lay.bx.x1 - s.lay.bx.x0;
            each(s, k, |k, st, w, i| {
                let (e, a) = (e_out(st.age / 1.3), c01(st.age / 0.6));
                let spread = (1.18 + 0.7 * (1. - e)).min(ww * 0.95 / w.w.max(1.));
                for l in &w.l {
                    k.card(l.e, w.x + l.dx * spread, w.y, O { blur: (1. - e) * 0.8, a, g: i as i64, ..O0 });
                }
            });
        },
        ..LOOK
    },
    // a slot machine: each letter on its own reel, spinning, the reels stopping in turn on their letters with a jolt
    Look {
        key: "slot",
        pool: Pool::Loud,
        rows: Rows::Type,
        caps: true,
        cap: 0.22,
        wide: 0.88,
        lh: 1.3,
        glow: 1.1,
        ground: |r| if r.f() < 0.5 { BLOOD } else { INK },
        colors: |r, _, _| Cols { fill: if r.f() < 0.5 { [1., 0.84, 0.3] } else { kc::WHITE }, line: NONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0);
            for w in s.lay.words.iter_mut() {
                let fs = w.fs;
                w.n[0] = fs * 1.15;
                for l in w.l.iter_mut() {
                    l.t = k_rect(&mut s.ents, l.adv * 0.94, fs * 1.15, 0., 1, Ch::R);
                }
            }
            glyphs(s, fo, "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789$");
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let n = w.l.len();
                let (span, hh) = ((st.dur * 0.9).min(n as f32 * 0.08) + 0.15, w.n[0]);
                let cy = w.y + (w.desc - w.asc) / 2.; // (the ink's middle)
                for (j, l) in w.l.iter().enumerate() {
                    let (x, la) = (w.x + l.dx, st.age - span * (j + 1) as f32 / n as f32);
                    k.card(l.t, x, cy, O { fill: Some([0.2, 0.16, 0.19]), a: c01(st.age / 0.08), g: i as i64, ..O0 });
                    if la < 0. {
                        // (spinning: the strip of letters running down past the window)
                        let p = k.now / 55. + j as f64 * 0.37 + j as f64 * 7.;
                        let (u, q) = ((p % 1.) as f32, p.floor() as usize);
                        let o = O { blur: 0.3, a: 0.8, g: i as i64, ..O0 };
                        reel(k, w.v[q % w.v.len()], x, w.y + u * hh, hh, cy, o);
                        reel(k, w.v[(q + 1) % w.v.len()], x, w.y + (u - 1.) * hh, hh, cy, o);
                    } else {
                        let o = O { fill: Some(if la < 0.12 { ONE } else { s.col.fill }), g: i as i64, ..O0 };
                        reel(k, l.e, x, w.y + (e_back(la / 0.3) - 1.) * hh, hh, cy, o);
                    }
                }
            });
        },
        ..LOOK
    },
    // the lyrics as texts in a chat: the words in a bubble — sent (blue, on the right) or received (grey, on the left), a
    // line each — that grows as each is sung; the message before above it; and when it's quiet, the other side typing
    Look {
        key: "texts",
        pool: Pool::Calm,
        rows: Rows::Type,
        cap: 0.12,
        wide: 0.6,
        left: true,
        font: Some(&raster::UI),
        lh: 1.18,
        glow: 0.25,
        ground: |_| INK,
        colors: |_, _, _| Cols { fill: ONE, line: ONE, ..CZ },
        prep: |s, fo| {
            let b = s.lay.bx;
            let ww = b.x1 - b.x0;
            let f = least(s.lay.words.iter().map(|w| w.fs));
            let (px, py, rr) = (f * 0.55, f * 0.3, f * 0.62);
            let side: f32 = if s.line_no % 2 == 1 { 1. } else { -1. };
            // (the bubble round the first n words)
            let ext = |ws: &[LW], n: usize| {
                let u = &ws[..=n];
                [least(u.iter().map(|w| w.x - w.w / 2.)), least(u.iter().map(|w| w.y - f * 0.6)), most(u.iter().map(|w| w.x + w.w / 2.)), most(u.iter().map(|w| w.y + f * 0.6))]
            };
            let n = s.lay.words.len();
            let full = ext(&s.lay.words, n - 1);
            let dx = if side > 0. { b.x1 - ww * 0.04 - px - full[2] } else { b.x0 + ww * 0.04 + px - full[0] };
            for w in s.lay.words.iter_mut() {
                w.x += dx;
            }
            let mut items = Vec::new();
            for j in 0..n {
                let [x0, y0, x1, y1] = ext(&s.lay.words, j);
                items.push(Item { e: k_pill(&mut s.ents, x1 - x0 + px * 2., y1 - y0 + py * 2., rr, side as i32), x: (x0 + x1) / 2., y: (y0 + y1) / 2., n: [0.; 4] });
            }
            words(s, fo, |_| W0);
            // the message before: the line's words before these (the same side), or the line before (the other)
            let mut prev = s.before.clone();
            if prev.chars().count() > 42 {
                prev = prev.chars().take(40).collect::<String>().trim().to_string() + "…";
            }
            if prev.chars().any(char::is_alphanumeric) {
                let (pside, font) = (if s.ci > 0 { side } else { -side }, s.lay.words[0].fnt());
                let pf = (f * 0.8).min(ww * 0.6 / fo.width(font, &prev, 100.).max(1e-3) * 100.);
                let e = k_word(fo, &mut s.ents, &prev, font, pf, W0);
                let (bw, bh) = (s.ents.list[e].tw + pf * 1.1, pf * 1.7);
                let (x, y) = (if pside > 0. { b.x1 - ww * 0.04 - bw / 2. } else { b.x0 + ww * 0.04 + bw / 2. }, full[1] - py - f * 0.3 - bh / 2.);
                items.push(Item { e: k_pill(&mut s.ents, bw, bh, pf * 0.7, pside as i32), x, y, n: [2., pside, 0., 0.] });
                items.push(Item { e, x, y, n: [1., pside, 0., 0.] });
            }
            s.items = items;
            s.es = vec![k_pill(&mut s.ents, f * 2.1, f * 1.25, f * 0.62, -side as i32), k_dot(&mut s.ents, f * 0.26)];
            (s.n[0], s.n[1]) = (side, f);
        },
        draw: |s, k| {
            const BLUE: [f32; 3] = [0.04, 0.52, 1.];
            const GREY: [f32; 3] = [0.23, 0.23, 0.25];
            let (pop, side, f) = (0.5 + 0.5 * e_back(((k.now - s.t0) / 1000.) as f32 / 0.3), s.n[0], s.n[1]);
            let (es, nb) = (&s.ents.list, s.lay.words.len());
            for p in s.items[nb..].iter() {
                let o = O { a: if p.n[0] == 2. { 0.5 } else { 0.55 }, g: gk(b'p', 0, 0), ..O0 };
                k.card(p.e, p.x, p.y, if p.n[0] == 2. { O { fill: Some(if p.n[1] > 0. { BLUE } else { GREY }), ..o } } else { o });
            }
            if k.nk < 0 {
                return;
            }
            // (the bubble growing from its last size to this word's, its top left corner kept; the whole popping up from its tail)
            let n = k.nk as usize;
            let (bb, aa) = (s.items[n], s.items[n.saturating_sub(1)]);
            let e = if n > 0 { e_out(k.ws[n].age / 0.2) } else { 1. };
            let (be, ae) = (&es[bb.e], &es[aa.e]);
            let (bw, bh) = (ae.bw + (be.bw - ae.bw) * e, ae.bh + (be.bh - ae.bh) * e);
            let (x0, y0) = (bb.x - be.bw / 2., bb.y - be.bh / 2.);
            let (ax, ay) = (if side > 0. { x0 + bw } else { x0 }, y0 + bh);
            let at = |x: f32, y: f32| (ax + (x - ax) * pop, ay + (y - ay) * pop);
            let (bx, by) = at(x0 + bw / 2., y0 + bh / 2.);
            k.card(bb.e, bx, by, O { s: pop, sx: bw / be.bw.max(1.), sy: bh / be.bh.max(1.), fill: Some(if side > 0. { BLUE } else { GREY }), g: gk(b'm', 0, 0), ..O0 });
            each(s, k, |k, st, w, _| {
                let (x, y) = at(w.x, w.y);
                k.card(w.e, x, y, O { s: pop * (0.8 + 0.2 * e_out(st.age / 0.15)), a: c01(st.age / 0.1), g: gk(b'm', 0, 0), ..O0 });
            });
            let Some(&last) = k.ws.last() else { return };
            if last.sung && last.age > 1.2 {
                let (l, d, dot) = (s.items[nb - 1], s.es[0], s.es[1]);
                let (b, de) = (s.lay.bx, &es[d]);
                let (ww, q) = (b.x1 - b.x0, e_back((last.age - 1.2) / 0.3));
                let x = if side > 0. { b.x0 + ww * 0.04 + de.bw / 2. } else { b.x1 - ww * 0.04 - de.bw / 2. };
                let y = l.y + es[l.e].bh / 2. + f * 0.45 + de.bh / 2.;
                k.card(d, x, y, O { s: q, fill: Some(GREY), g: gk(b'd', 0, 0), ..O0 });
                for j in 0..3 {
                    let a = 0.45 + 0.55 * (k.now / 160. - j as f64 * 0.9).sin().max(0.) as f32;
                    k.card(dot, x + (j as f32 - 1.) * f * 0.5 * q, y, O { s: q, fill: Some([0.62, 0.62, 0.65]), a, wear: Some(0.), g: gk(b'd', 0, 0), ..O0 });
                }
            }
        },
        ..LOOK
    },
    // embossed label tape: each word punched letter by letter into a strip of coloured plastic, the strip feeding out
    Look {
        key: "label",
        pool: Pool::Both,
        caps: true,
        cap: 0.26,
        wide: 0.74,
        font: Some(&raster::ANTON),
        lh: 1.45,
        tilt: 0.1,
        wear: 0.08,
        glow: 0.15,
        ground: |r| if r.f() < 0.5 { PAPER } else { WHITE },
        colors: |_, _, _| Cols { fill: [0.97, 0.96, 0.93], line: NONE, ..CZ },
        prep: |s, fo| {
            const T: [[f32; 3]; 4] = [[0.78, 0.08, 0.1], [0.07, 0.07, 0.08], [0.1, 0.3, 0.75], [0.08, 0.5, 0.3]];
            let h = s.h;
            letters_of(s, fo, h, |_| W0);
            for (k, w) in s.lay.words.iter_mut().enumerate() {
                w.b = vec![k_rect(&mut s.ents, w.w + w.fs * 0.7, w.fs * 1.12, 0., 1, Ch::R)];
                let c = T[(k + h as usize) % T.len()];
                w.n = [c[0], c[1], c[2], 0.];
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let n = w.l.len();
                let step = (st.dur * 0.8 / n.max(1) as f32).clamp(0.035, 0.07);
                let ((sn, c), tc) = (w.rot.sin_cos(), [w.n[0], w.n[1], w.n[2]]);
                k.card(w.b[0], w.x, w.y, O { crop: [0., 0., 0.12 + 0.88 * c01(st.age / (step * n as f32)), 1.], rz: w.rot, fill: Some(tc), wear: Some(0.1), g: i as i64, ..O0 });
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * step;
                    if la < 0. {
                        continue;
                    }
                    let (x, y) = (w.x + l.dx * c, w.y + l.dx * sn);
                    let o = O { rz: w.rot, s: 1. + 0.25 * (1. - c01(la / 0.06)), g: i as i64, ..O0 };
                    k.card(l.e, x + w.fs * 0.025, y + w.fs * 0.035, O { fill: Some(tc.map(|v| v * 0.35)), a: 0.9, ..o }); // (the raised letter's shadow)
                    k.card(l.e, x, y, o);
                }
            });
        },
        ..LOOK
    },
    // holographic foil: a rainbow sheen sliding over chunky letters, each flipping up into place (no glint on each word:
    // clutter, taken out 22 Dec)
    Look {
        key: "holo",
        pool: Pool::Loud,
        caps: true,
        cap: 0.42,
        wide: 0.84,
        font: Some(&raster::WIDE),
        lh: 1.05,
        glow: 0.8,
        ground: |r| if r.f() < 0.5 { INK } else { NIGHT },
        colors: |_, _, _| Cols { fill: ONE, line: ONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |w| WordO { lw: w.fs * 0.015, ..W0 });
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * 0.03;
                    if la > 0. {
                        let o = O { rx: -PI / 2. * (1. - e_back(la / 0.45)), ry: (k.now / 1500. + j as f64 * 0.4).sin() as f32 * 0.12, mode: 7., a: c01(la / 0.06), g: i as i64, ..O0 };
                        k.card(l.e, w.x + l.dx, w.y, o);
                    }
                }
            });
        },
        ..LOOK
    },
    // each word an outline filling up with liquid as it's sung, its surface sloshing (harder on the beat)
    Look {
        key: "liquid",
        pool: Pool::Both,
        caps: true,
        cap: 0.42,
        wide: 0.84,
        lh: 1.02,
        font: Some(&raster::ANTON), // (as Cover cut-out's)
        glow: 1.2,
        ground: |r| if r.f() < 0.5 { NIGHT } else { INK },
        colors: |_, a, _| Cols { fill: mix3(a, ONE, 0.15), line: mix3(a, ONE, 0.45), ..CZ },
        prep: |s, fo| {
            words(s, fo, |_| W0);
            words_b(s, fo, |w| WordO { no_fill: true, lw: (w.fs * 0.025).max(1.5), ..W0 });
        },
        draw: |s, k| {
            const N: usize = 18;
            each(s, k, |k, st, w, i| {
                k.card(w.b[0], w.x, w.y, O { a: c01(st.age / 0.1), g: i as i64, ..O0 });
                let h = k.geo[w.e].h.max(1.);
                let (top, bot) = (0.5 - w.asc / h, 0.5 + w.desc / h);
                let p = e_out(st.age / st.dur.max(0.35)) * 1.1;
                let amp = (0.05 + k.kick * 0.05) * (1.1 - p.min(1.));
                for j in 0..N {
                    // (in upright strips, each filled to its own height on the wave)
                    let lvl = bot - (bot - top) * p + (j as f64 * 0.8 + k.now / 160. + i as f64).sin() as f32 * amp;
                    k.card(w.e, w.x, w.y, O { crop: [j as f32 / N as f32, lvl.max(0.), (j + 1) as f32 / N as f32, 1.], g: i as i64, ..O0 });
                }
            });
        },
        ..LOOK
    },
    // letters spiralling in to their places from round the middle, spinning as they come, sharp as they land
    Look {
        key: "swirl",
        pool: Pool::Calm,
        cap: 0.36,
        wide: 0.84,
        font: Some(&raster::DISPLAY),
        lh: 1.05,
        glow: 1.2,
        ground: |_| NIGHT,
        colors: |_, a, _| Cols { fill: mix3(a, ONE, 0.55), line: ONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0)
        },
        draw: |s, k| {
            let (b, cx, cy) = (s.lay.bx, s.lay.cx, s.lay.cy);
            let r0 = (b.x1 - b.x0).min(b.y1 - b.y0) * 0.35;
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * 0.035;
                    if la <= 0. {
                        continue;
                    }
                    let t = e_out(la / 0.7);
                    let (x1, y1) = (w.x + l.dx - cx, w.y - cy);
                    let (rr, an) = (x1.hypot(y1) + r0 * (1. - t), y1.atan2(x1) + 2.4 * (1. - t));
                    let o = O { s: 0.35 + 0.65 * t, rz: (1. - t) * 3., blur: (1. - t) * 0.5, a: c01(la / 0.12), g: if t < 1. { gk(b'L', i, j) } else { i as i64 }, ..O0 };
                    k.card(l.e, cx + an.cos() * rr, cy + an.sin() * rr, o);
                }
            });
        },
        ..LOOK
    },
    // a story's text: the words set bold on a highlight that hugs each row, the rows' boxes flowing into one shape (the
    // narrower row's corners curving out into the wider's edge); each row's box grows in with its first word, its words
    // popping on as they're sung, all of it folding away when the line's long over
    Look {
        key: "story",
        pool: Pool::Both,
        rows: Rows::Type,
        cap: 0.15,
        wide: 0.78,
        font: Some(&raster::UI),
        lh: 1.24,
        glow: 0.12,
        ground: |r| if r.f() < 0.5 { MESH } else { Y2K },
        colors: |r, a, _| {
            // (the mood's colour most often, else white or black; the ink black on a light box, white on a dark — the
            // box itself pushed lighter or deeper, so the words always read)
            let hl = r.pick(&[a, a, ONE, NONE]);
            let dark = hl[0] * 0.3 + hl[1] * 0.59 + hl[2] * 0.11 < 0.55;
            let (hl, ink) = if dark { (mix3(hl, NONE, 0.25), ONE) } else { (mix3(hl, ONE, 0.3), [0.04, 0.035, 0.04]) };
            Cols { fill: ink, line: ink, hl, ..CZ }
        },
        prep: story_prep,
        draw: |s, k| {
            let turn = Turn { p: [s.lay.cx - k.cx, s.lay.cy - k.cy, k.f], rx: 0., ry: 0., rz: -0.05 + s.roll * 0.1 };
            let (f, n) = (s.n[0], k.ws.len().min(s.lay.words.len()));
            // (the line long over — 3 s past its last word —: the boxes fade away, the last row first; never without
            // motion, where every word's age is made up)
            let over = if k.motion { k.ws.get(n.wrapping_sub(1)).map_or(0., |w| w.age - w.dur - 3.) } else { 0. };
            let nr = s.lay.rows.len();
            let out = |ri: usize| e_out((over - (nr - 1 - ri.min(nr - 1)) as f32 * 0.07) / 0.4);
            for pass in 0..2 {
                for b in &s.items {
                    let Some(&st) = k.ws.get(b.n[0] as usize).filter(|st| st.sung) else { continue };
                    // (grown from the row's middle at its top edge; what it changes of the row above only fading in once
                    // this row has nearly reached it)
                    let (t, o, up) = (st.age / 0.45, out(s.lay.words[b.n[0] as usize].ri), b.n[3] > 0.);
                    let (sx, sy) = if up { (1., 1.) } else { (0.4 + 0.6 * e_out(t), 0.7 + 0.3 * e_out(t)) };
                    let (x, y) = (b.n[1] + (b.x - b.n[1]) * sx, b.n[2] + (b.y - b.n[2]) * sy);
                    let a = if up { c01((e_out(t) - 0.9) / 0.1) } else { c01(st.age / 0.14) } * (1. - o);
                    if pass == 0 {
                        // its soft shadow, a little below
                        k.card(b.e, x, y + f * 0.07, O { sx, sy, fill: Some(NONE), a: a * 0.32, blur: 0.5, turn: Some(turn), g: gk(b'm', 0, 0), ..O0 });
                    } else {
                        k.card(b.e, x, y, O { sx, sy, fill: Some(s.col.hl), a, turn: Some(turn), g: gk(b'm', 0, 0), ..O0 });
                    }
                }
            }
            each(s, k, |k, st, w, _| {
                let (t, o) = (st.age / 0.32, out(w.ri));
                // (riding its row's box as that grows, so it's never outside it)
                let b = s.items.iter().find(|b| b.n[3] == 0. && s.lay.words[b.n[0] as usize].ri == w.ri).map_or([w.x, w.y], |b| [b.n[1], b.n[2]]);
                let g = e_out(k.ws[s.lay.rows[w.ri][0]].age / 0.45);
                let (x, y) = (b[0] + (w.x - b[0]) * (0.4 + 0.6 * g), b[1] + (w.y - b[1]) * (0.7 + 0.3 * g) + (1. - e_out(t)) * w.fs * 0.1);
                k.card(w.e, x, y, O { s: (0.8 + 0.2 * e_back(t)) * (0.4 + 0.6 * g), a: c01(st.age / 0.1) * (1. - o), turn: Some(turn), g: gk(b'm', 0, 0), ..O0 });
            });
        },
        ..LOOK
    },
    // lime green, lower case, a plain narrow face a little soft: deadpan, each word simply there as it's sung
    Look {
        key: "acid",
        pool: Pool::Both,
        rows: Rows::Pairs,
        cap: 0.3,
        wide: 0.8,
        font: Some(&raster::PLAIN),
        lh: 1.,
        glow: 0.,
        ground: |_| LIME,
        colors: |_, _, _| Cols { fill: NONE, line: NONE, ..CZ },
        prep: |s, fo| {
            for w in s.lay.words.iter_mut() {
                w.t = w.t.to_lowercase();
            }
            words(s, fo, |_| W0);
            for row in s.lay.rows.clone() {
                // (squeezed narrower: each row closed up round its middle)
                let (a, z) = (&s.lay.words[row[0]], &s.lay.words[*row.last().unwrap()]);
                let (gap, cx) = (a.fs * 0.2, (a.x - a.w / 2. + z.x + z.w / 2.) / 2.);
                let tws: Vec<f32> = row.iter().map(|&k| s.ents.list[s.lay.words[k].e].tw * 0.8).collect();
                let mut x = cx - (tws.iter().sum::<f32>() + gap * (row.len() - 1) as f32) / 2.;
                for (&k, &tw) in row.iter().zip(&tws) {
                    let w = &mut s.lay.words[k];
                    (w.w, w.x) = (tw, x + tw / 2.);
                    x += tw + gap;
                }
            }
        },
        draw: |s, k| {
            // (still deadpan: each word lands with a small squash, a dark-lime print shadow under it; the ones before the
            // newest a step back)
            each(s, k, |k, st, w, i| {
                let land = e_out(st.age / 0.18);
                let (sx, sy) = (0.8 * (1.06 - 0.06 * land) * (1. + k.kick * 0.05), 0.94 + 0.06 * land);
                let back = if i as i32 == k.nk || k.nk < 0 { 1. } else { 0.82 };
                k.card(w.e, w.x + w.fs * 0.02, w.y + w.fs * 0.03, O { sx, sy, fill: Some([0.36, 0.5, 0.]), blur: 0.35, a: 0.35 * c01(st.age / 0.06), g: i as i64, ..O0 });
                k.card(w.e, w.x, w.y, O { sx, sy, blur: 0.14, a: back * c01(st.age / 0.04), g: i as i64, ..O0 });
            })
        },
        ..LOOK
    },
    // ---- the themes' own (skin: in Mixed only while that theme's on — OWN, below) ----
    // Stickman: marker words drawn on, the longest underlined in red, and a stick figure by the newest word striking a new
    // pose on every beat (a jump on a big one)
    Look {
        key: "doodle",
        pool: Pool::Both,
        rows: Rows::Pairs,
        cap: 0.3,
        wide: 0.74,
        font: Some(&raster::MARKER),
        lh: 1.12,
        tilt: 0.05,
        wear: 0.2,
        glow: 0.,
        ground: |r| if r.f() < 0.7 { PAPER } else { WHITE },
        colors: |_, _, _| Cols { fill: kc::INK, line: kc::INK, echo: kc::RED, ..CZ },
        prep: |s, fo| {
            let ws = &s.lay.words;
            let big = (0..ws.len()).fold(0, |bi, i| if ws[i].w > ws[bi].w { i } else { bi });
            let (bw, bf, fig) = (ws[big].w, ws[big].fs, most(ws.iter().map(|w| w.fs)) * 1.15);
            words(s, fo, |_| W0);
            s.pick = big as i32;
            s.es = vec![k_rect(&mut s.ents, bw * 1.05, bf * 0.09, 0.5, s.h, Ch::R)];
            s.es.extend((0..6).map(|p| k_stick(&mut s.ents, fig, p)));
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                k.card(w.e, w.x, w.y, O { rz: w.rot, crop: [0., 0., e_out(st.age / 0.25), 1.], g: i as i64, ..O0 });
                if i as i32 == s.pick {
                    k.card(s.es[0], w.x, w.y + w.desc + w.fs * 0.1, O { rz: w.rot, crop: [0., 0., e_out((st.age - 0.2) / 0.35), 1.], fill: Some(s.col.echo), g: gk(b'u', 0, 0), ..O0 });
                }
            });
            let (Some(nw), Some(w)) = (k.nw(), s.lay.words.get(k.nk.max(0) as usize)) else { return };
            // (the figure: right of the word if there's room, else left of it, facing it)
            let (ew, eh) = k.geo.get(s.es[1]).map_or((0., 0.), |g| (g.w, g.h));
            let right = w.x + w.w / 2. + ew < s.lay.bx.x1;
            let pose = if k.kick > 0.6 { 4 } else { ((k.now / 420.).floor() as i64 + k.nk as i64).rem_euclid(6) as usize };
            let x = if right { w.x + w.w / 2. + ew * 0.5 } else { w.x - w.w / 2. - ew * 0.5 };
            k.card(s.es[1 + pose], x, w.y + w.desc - eh * 0.4, O { sx: if right { 1. } else { -1. }, fill: Some(s.col.echo), a: c01(nw.age / 0.08), wear: Some(0.), g: gk(b'f', 0, 0), ..O0 });
        },
        skin: true,
        ..LOOK
    },
    // Spider: comic captions — each word in a yellow box, printed in dots, slammed in at a tilt with a hard shadow; in a
    // chorus the last word bursts out of a red star
    Look {
        key: "comic",
        pool: Pool::Both,
        caps: true,
        cap: 0.34,
        wide: 0.74,
        font: Some(raster::CUT[0]),
        lh: 1.24,
        tilt: 0.1,
        wear: 0.12,
        glow: 0.4,
        ground: |_| NIGHT,
        colors: |_, _, _| Cols { fill: kc::INK, line: NONE, echo: [1., 0.88, 0.3], ..CZ },
        prep: |s, fo| {
            let sec = s.sec.to_lowercase();
            let loud = sec.contains("chorus") || sec.contains("hook");
            s.pick = if loud { s.lay.words.len() as i32 - 1 } else { -1 };
            // (each word: itself and its box — the box's edge and shadow are the box a little bigger —; a chorus's last,
            // in its burst: itself with a thick edge instead of a box. Only what's drawn: at 1080 p each is a big picture)
            for (i, w) in s.lay.words.iter_mut().enumerate() {
                let (f, fs) = (w.fnt(), w.fs);
                w.e = k_word(fo, &mut s.ents, &w.t, f, fs, W0);
                w.b = vec![if i as i32 == s.pick { k_word(fo, &mut s.ents, &w.t, f, fs, WordO { lw: fs * 0.08, ..W0 }) } else { k_rect(&mut s.ents, w.w + fs * 0.5, fs * 1.1, 0., 1, Ch::R) }];
            }
            if let Some(b) = s.lay.words.last().filter(|_| loud) {
                s.es = vec![k_burst(&mut s.ents, (b.w * 1.5).max(b.fs * 2.4), s.h)];
            }
        },
        draw: |s, k| {
            let (dx, dy) = jig(k.now, s.lay.words[0].fs * 0.03 * k.kick, 0.);
            each(s, k, |k, st, w, i| {
                let land = e_back(st.age / 0.22);
                let o = O { s: 0.6 + 0.4 * land, rz: w.rot * (2. - land), a: c01(st.age / 0.03), g: i as i64, ..O0 };
                let (x, y) = (w.x + dx, w.y + dy);
                if i as i32 == s.pick {
                    k.card(s.es[0], x, y, O { s: o.s * (1. + k.kick * 0.08) * 2., rz: o.rz + (k.now / 5000.) as f32, fill: Some([1., 0.18, 0.33]), line: Some(NONE), mode: 8., wear: Some(0.), ..o });
                    k.card(w.b[0], x + w.fs * 0.07, y + w.fs * 0.08, O { fill: Some(NONE), line: Some(NONE), ..o });
                    k.card(w.b[0], x, y, O { fill: Some(s.col.echo), line: Some(NONE), ..o });
                    return;
                }
                let edge = O { sx: (w.w + w.fs * 0.64) / (w.w + w.fs * 0.5), sy: 1.24 / 1.1, fill: Some(NONE), wear: Some(0.), ..o };
                k.card(w.b[0], x + w.fs * 0.11, y + w.fs * 0.13, edge);
                k.card(w.b[0], x, y, edge);
                k.card(w.b[0], x, y, O { fill: Some(s.col.echo), mode: 8., wear: Some(0.), ..o });
                k.card(w.e, x, y, o);
            });
        },
        skin: true,
        ..LOOK
    },
    // Blocks: pixel letters as blocks, each dropping in on its turn and bouncing to rest, turned a little to show their sides
    Look {
        key: "blocks",
        pool: Pool::Both,
        rows: Rows::Pairs,
        caps: true,
        cap: 0.2,
        wide: 0.8,
        font: Some(&raster::PIXEL),
        lh: 1.7,
        glow: 0.6,
        ground: |_| NIGHT,
        colors: |r, _, _| Cols { fill: r.pick(&[ONE, [1., 1., 0.33], [0.5, 1., 0.13]]), line: NONE, ..CZ },
        prep: |s, fo| {
            let h = s.h;
            letters_of(s, fo, h, |_| W0)
        },
        draw: |s, k| {
            // (each letter six times over, from its back to its face: the sides darker)
            const N: usize = 6;
            let side = s.col.fill.map(|v| v * 0.42);
            each(s, k, |k, st, w, i| {
                for (j, l) in w.l.iter().enumerate() {
                    let la = st.age - j as f32 * 0.05;
                    if la <= 0. || l.ch == " " {
                        continue;
                    }
                    let (x, y, d) = (w.x + l.dx, w.y - (1. - e_bounce(la / 0.45)) * w.fs * 3., w.fs * 0.32);
                    let turn = Turn { p: [x - k.cx, y - k.cy, k.f], rx: 0.32, ry: -0.42 + (k.now / 1800. + i as f64).sin() as f32 * 0.08, rz: 0. };
                    for n in (0..N).rev() {
                        let (c, ln) = if n > 0 { (side, side) } else { (s.col.fill, NONE) };
                        k.card(l.e, x, y, O { z: Some(k.f + d * n as f32 / (N - 1) as f32), fill: Some(c), line: Some(ln), a: c01(la / 0.05), turn: Some(turn), g: i as i64, ..O0 });
                    }
                }
            });
        },
        skin: true,
        ..LOOK
    },
    // Tactical: each word on a slanted banner wiped in — signal red for the word being sung, dark for the rest — inside
    // corner brackets that close in on the shot, a small label over it (the line's number and its part of the song)
    Look {
        key: "tactical",
        pool: Pool::Both,
        caps: true,
        cap: 0.32,
        wide: 0.7,
        font: Some(raster::CUT[0]),
        lh: 1.14,
        glow: 0.5,
        ground: |_| NIGHT,
        colors: |_, _, _| Cols { fill: [0.93, 0.91, 0.88], line: [0.93, 0.91, 0.88], echo: [1., 0.27, 0.33], ..CZ },
        prep: |s, fo| {
            for w in s.lay.words.iter_mut() {
                w.e = k_word(fo, &mut s.ents, &w.t, w.fnt(), w.fs, W0);
                w.b = vec![k_slant(&mut s.ents, w.w + w.fs * 0.55, w.fs * 0.86, w.fs * 0.24)];
            }
            let ws = &s.lay.words;
            let f0 = ws[0].fs;
            let (x0, x1) = (least(ws.iter().map(|w| w.x - w.w / 2.)) - f0 * 0.4, most(ws.iter().map(|w| w.x + w.w / 2.)) + f0 * 0.4);
            let (y0, y1) = (least(ws.iter().map(|w| w.y - w.fs * 0.5)) - f0 * 0.2, most(ws.iter().map(|w| w.y + w.fs * 0.5)) + f0 * 0.2);
            let lf = (least(ws.iter().map(|w| w.fs)) * 0.16).max(11.);
            let (l, th) = ((lf * 1.6).max(10.), (lf * 0.12).max(1.5));
            // (the corners: where, which way each bracket's arms run, their length and thickness)
            s.items = [(x0, y0, 1., 1.), (x1, y0, -1., 1.), (x0, y1, 1., -1.), (x1, y1, -1., -1.)].map(|(x, y, sx, sy)| Item { x, y, n: [sx, sy, l, th], ..Default::default() }).to_vec();
            s.es = vec![k_rect(&mut s.ents, l, th, 0., 1, Ch::R), k_rect(&mut s.ents, th, l, 0., 1, Ch::R)];
            let label = format!("{:02} // {}", s.line_no + 1, if s.sec.is_empty() { "Lyrics" } else { &s.sec }.to_uppercase());
            let e = k_word(fo, &mut s.ents, &label, Fnt::Kf(&raster::TECH), lf, W0);
            s.es.push(e);
            (s.n[0], s.n[1]) = (x0 + s.ents.list[e].tw / 2., y0 - lf * 1.2);
        },
        draw: |s, k| {
            let op = e_out(((k.now - s.t0) / 300.) as f32);
            for c in &s.items {
                // (the brackets closing in)
                let [sx, sy, l, th] = c.n;
                let o = (1. - op) * l;
                let (x, y) = (c.x - sx * o, c.y - sy * o);
                k.card(s.es[0], x + sx * l / 2., y + sy * th / 2., O { fill: Some(s.col.echo), a: op, wear: Some(0.), g: gk(b'c', 0, 0), ..O0 });
                k.card(s.es[1], x + sx * th / 2., y + sy * l / 2., O { fill: Some(s.col.echo), a: op, wear: Some(0.), g: gk(b'c', 0, 0), ..O0 });
            }
            k.card(s.es[2], s.n[0], s.n[1], O { a: 0.8 * op, wear: Some(0.), g: gk(b'l', 0, 0), ..O0 });
            each(s, k, |k, st, w, i| {
                let now = i as i32 == k.nk;
                k.card(w.b[0], w.x, w.y, O { crop: [0., 0., e_out(st.age / 0.14), 1.], fill: Some(if now { s.col.echo } else { [0.06, 0.1, 0.14] }), a: if now { 1. } else { 0.88 }, g: i as i64, ..O0 });
                k.card(w.e, w.x, w.y, O { crop: [0., 0., e_out((st.age - 0.06) / 0.16), 1.], g: i as i64, ..O0 });
            });
        },
        skin: true,
        ..LOOK
    },
    // Ops: a kill feed — each word an entry sliding in, on a dark strip with a crosshair before it; the newest outlined red,
    // as a player's own
    Look {
        key: "killfeed",
        pool: Pool::Both,
        caps: true,
        cap: 0.16,
        wide: 0.56,
        font: Some(&raster::TECH),
        lh: 1.6,
        glow: 0.3,
        ground: |_| NIGHT,
        colors: |_, _, _| Cols { fill: [0.95, 0.96, 0.97], line: NONE, echo: [0.86, 0.24, 0.24], ..CZ },
        prep: |s, fo| {
            // (each word: itself, its strip — n[0] its width —, the strip's outline, its crosshair)
            for w in s.lay.words.iter_mut() {
                w.e = k_word(fo, &mut s.ents, &w.t, w.fnt(), w.fs, W0);
                let (bw, bh) = (w.w + w.fs * 2.1, w.fs * 1.35);
                w.n[0] = bw;
                w.b = vec![k_rect(&mut s.ents, bw, bh, 0., 1, Ch::R), k_frame(&mut s.ents, bw, bh, (w.fs * 0.07).max(2.)), k_cross(&mut s.ents, w.fs * 0.8)];
            }
        },
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let (bw, now) = (w.n[0], i as i32 == k.nk);
                let (x, a) = (w.x + (1. - e_out(st.age / 0.18)) * bw * 0.6, c01(st.age / 0.05) * if now { 1. } else { 0.8 });
                k.card(w.b[0], x, w.y, O { fill: Some(NONE), a: a * 0.62, wear: Some(0.), g: i as i64, ..O0 });
                if now {
                    k.card(w.b[1], x, w.y, O { fill: Some(s.col.echo), a, wear: Some(0.), g: i as i64, ..O0 });
                }
                k.card(w.b[2], x - bw / 2. + w.fs * 0.65, w.y, O { fill: Some(if now { s.col.echo } else { [0.75, 0.78, 0.8] }), a, rz: if now { k.kick * 0.4 } else { 0. }, wear: Some(0.), g: i as i64, ..O0 });
                k.card(w.e, x + w.fs * 0.35, w.y, O { a, g: i as i64, ..O0 });
            });
        },
        skin: true,
        ..LOOK
    },
    // Redline: each word whooshing in from the side, its smear trailing behind it, the newest underscored in racing red
    Look {
        key: "speed",
        pool: Pool::Both,
        caps: true,
        cap: 0.3,
        wide: 0.76,
        font: Some(&raster::WIDE),
        lh: 1.1,
        glow: 0.8,
        ground: |_| NIGHT,
        colors: |_, _, _| Cols { fill: ONE, line: NONE, echo: [1., 0.12, 0.18], ..CZ },
        prep: |s, fo| {
            words(s, fo, |_| W0);
            for w in s.lay.words.iter_mut() {
                w.b = vec![k_slant(&mut s.ents, w.w + w.fs * 0.4, w.fs * 0.12, w.fs * 0.2)];
            }
        },
        draw: |s, k| {
            let (jx, jy) = jig(k.now, s.lay.words[0].fs * 0.025 * k.kick, 0.);
            each(s, k, |k, st, w, i| {
                let (inn, now) = (e_out(st.age / 0.24), i as i32 == k.nk);
                let dx = (1. - inn) * w.fs * 5. + jx;
                for j in (1..=3).rev() {
                    let o = O { sx: 1. + (1. - inn) * 0.7, a: (0.1 + (1. - inn) * 0.2) * (4 - j) as f32 / 3., fill: Some(s.col.echo), blur: 0.3, g: gk(b's', i, 0), ..O0 };
                    k.card(w.e, w.x + dx + j as f32 * w.fs * (0.3 + (1. - inn) * 1.3), w.y + jy, o);
                }
                k.card(w.e, w.x + dx, w.y + jy, O { sx: 1. + (1. - inn) * 0.4, a: c01(st.age / 0.04), fill: Some(if now { ONE } else { [0.78, 0.8, 0.83] }), g: i as i64, ..O0 });
                if now {
                    k.card(w.b[0], w.x + dx, w.y + jy + w.fs * 0.56, O { fill: Some(s.col.echo), crop: [0., 0., e_out(st.age / 0.2), 1.], wear: Some(0.), g: i as i64, ..O0 });
                }
            });
        },
        skin: true,
        ..LOOK
    },
    // Prism: each word comes in split into its colours (red, green and blue copies sliding together out of a spread, white
    // light where they meet); the newest keeps a thin spectrum at its edges, a little wider on the kick (a theme's own
    // once, the theme taken out at the user's word, 14 Dec: picked by name alone, never by Mixed)
    Look {
        key: "prism",
        pool: Pool::Both,
        caps: true,
        cap: 0.3,
        wide: 0.8,
        font: Some(&raster::BODONI),
        lh: 1.1,
        glow: 1.2,
        ground: |_| NIGHT,
        colors: |_, _, _| Cols { fill: [0.97, 0.98, 1.], line: NONE, ..CZ },
        prep: |s, fo| words(s, fo, |_| W0),
        draw: |s, k| {
            each(s, k, |k, st, w, i| {
                let inn = e_out(st.age / 0.32);
                let new = i as i32 == k.nk;
                let sp = (1. - inn) * w.fs * 0.2 + if new { w.fs * 0.035 * (1. + 1.5 * k.kick) } else { 0. };
                let a = c01(st.age / 0.06); // (no wash of light behind the newest word: a glow stuck on, taken out 22 Dec)
                if sp > 0.5 {
                    for (c, d) in [([1., 0.2, 0.32], -1.), ([0.25, 1., 0.5], 0.), ([0.32, 0.5, 1.], 1.)] {
                        k.card(w.e, w.x + d * sp, w.y + d * sp * 0.25 * inn, O { fill: Some(c), a: a * (0.3 + 0.3 * (1. - inn) + if new { 0.2 * inn } else { 0. }), blur: 0.04 + (1. - inn) * 0.15, g: gk(b'p', i, 0), ..O0 });
                    }
                }
                k.card(w.e, w.x, w.y, O { s: 0.92 + 0.08 * inn, a: a * inn * if new || k.nk < 0 { 1. } else { 0.8 }, g: i as i64, ..O0 });
            });
        },
        skin: true,
        ..LOOK
    },
];

/// The looks Mixed picks from while a theme is on (the page's SKINS[…].looks): its own first, then the ones that suit it.
pub const OWN: [(&str, &[&str]); 6] = [
    ("Stickman", &["doodle", "sketch", "marker", "script", "highlighter", "typewriter", "outline"]),
    ("Spider", &["comic", "graffiti", "collage", "sticker", "slam", "split", "slice", "echo"]),
    ("Blocks", &["blocks", "arcade", "extrude", "flap", "cube", "drop"]),
    ("Tactical", &["tactical", "stack", "split", "slice", "decode", "slam", "focus"]),
    ("Ops", &["killfeed", "decode", "typewriter", "track", "stack", "slam"]),
    ("Redline", &["speed", "velocity", "slam", "split", "track", "extrude", "slice"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    // (Mixed picks a look by the shot's hash from the looks in order: the page's pick only if they're in the page's
    // order; under a theme, from its list alone — every look in it built, its own first, for a chorus and a verse alike)
    #[test]
    fn every_look_is_built_in_the_page_s_order_and_a_theme_s_own_are_its_alone() {
        assert_eq!(LOOKS.iter().map(|l| l.key).collect::<Vec<_>>(), super::super::NAMES.iter().map(|n| n.0).collect::<Vec<_>>());
        for (theme, own) in OWN {
            let first = LOOKS.iter().find(|l| l.key == own[0]).unwrap();
            assert!(first.skin && first.pool == Pool::Both, "{theme}");
            assert!(own.iter().all(|k| LOOKS.iter().any(|l| l.key == *k)), "{theme}");
        }
        for l in LOOKS.iter().filter(|l| l.skin) {
            assert!(OWN.iter().filter(|o| o.1.contains(&l.key)).count() <= 1, "{}", l.key); // (Prism: none)
        }
    }
}
