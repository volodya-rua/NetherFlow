// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A shot's words cut and laid out, and its cards seen through the camera (the page's kinChunks, kinWord, kinLayout,
// kinLetters, kinCard, kinFlush): where each word goes in the lyrics' area, each card's corners, and every word kept
// inside that area as a whole — smaller and nearer the middle if it must — so nothing is ever cut off at its edges.
use super::gpu::VERT;
use super::raster::{Fnt, Fonts, E};
use super::{Look, Rand, Rows};
use unicode_general_category::{get_general_category as cat, GeneralCategory as G};
use unicode_segmentation::UnicodeSegmentation;

/// A line's words in shots: `most` at most (three: today's — Customize's Extreme words a shot), about five letters a
/// word (15 for three), and a shot ends at a comma or a full stop.
pub fn chunks(ws: &[String], most: usize) -> Vec<(usize, usize)> {
    let len16 = |w: &str| w.encode_utf16().count(); // (the page counts as JavaScript does)
    let mut out = Vec::new();
    let (mut s, mut len) = (0, 0);
    for (i, w) in ws.iter().enumerate() {
        len += len16(w) + if i > s { 1 } else { 0 };
        if i == ws.len() - 1 || i - s + 1 >= most || len + 1 + len16(&ws[i + 1]) > most * 5 || w.ends_with([',', '.', ';', ':', '!', '?']) {
            out.push((s, i + 1));
            (s, len) = (i + 1, 0);
        }
    }
    out
}

fn letter_or_number(c: char) -> bool {
    matches!(cat(c), G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter | G::DecimalNumber | G::LetterNumber | G::OtherNumber)
}

/// Whether there's a letter or a digit in it.
pub fn has_word(t: &str) -> bool {
    t.chars().any(letter_or_number)
}

/// A word without what's round it: no leading signs, no trailing ones but ! and ? (a word's own last vowel sign,
/// nasal mark or virama kept).
pub fn word(w: &str) -> String {
    let t = w.trim_start_matches(|c| !letter_or_number(c));
    let t = t.trim_end_matches(|c: char| !(letter_or_number(c) || matches!(cat(c), G::NonspacingMark | G::SpacingMark | G::EnclosingMark) || c == '!' || c == '?'));
    if t.is_empty() { w.to_string() } else { t.to_string() }
}

/// A small word: set smaller, over the word after.
pub fn small(w: &str) -> bool {
    const S: &[&str] = &["a", "an", "the", "in", "on", "at", "of", "to", "for", "and", "or", "but", "by", "as", "is", "it", "so", "if", "my", "with", "from", "into"];
    S.iter().any(|s| s.eq_ignore_ascii_case(w))
}

/// A laid-out word: its middle (x, y), size, width, face, row, whether it's a small word over the next, its tilt, its
/// ink above and below its middle; and what its look made of it (its entry, variants, a box, its letters).
#[derive(Default)]
pub struct LW {
    pub t: String,
    pub font: Option<Fnt>,
    pub fs: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub ri: usize,
    pub small: bool,
    pub rot: f32,
    pub asc: f32,
    pub desc: f32,
    pub e: E,
    pub v: Vec<E>,
    pub b: Vec<E>,
    pub l: Vec<Letter>,
    /// (a look's own numbers for the word)
    pub n: [f32; 4],
}

impl LW {
    pub fn fnt(&self) -> Fnt {
        self.font.unwrap_or(Fnt::Pair)
    }
}

/// A letter of a laid-out word: its middle's offset along the word, its advance, its own two small randoms; what its
/// look made of it (its entry, a second one under it — a tile, a scrap — its numbers, a list of its own).
#[derive(Default, Clone)]
pub struct Letter {
    pub ch: String,
    pub dx: f32,
    pub adv: f32,
    pub j: f32,
    pub k: f32,
    pub e: E,
    pub t: E,
    pub n: [f32; 8],
    pub d: Vec<[f32; 4]>,
}

/// The area the words keep inside (canvas px).
#[derive(Clone, Copy, Default, Debug)]
pub struct Bx {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

#[derive(Default)]
pub struct Lay {
    pub words: Vec<LW>,
    pub bx: Bx,
    pub rows: Vec<Vec<usize>>,
    pub cx: f32,
    pub cy: f32,
}

/// The user's own for the layout (Customize › Extreme lyrics, in the mood menu): how big the words are (times today's:
/// grow), the margin (a share of the area's smaller side), the lyric font in every look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Opts {
    pub size: f32,
    pub margin: f32,
    pub pair: bool,
}
/// Today's: each look as it was made, a 5 % margin (the tests').
#[cfg(test)]
pub const OPTS: Opts = Opts { size: 1., margin: 0.05, pair: false };

/// The words' size (Customize's Extreme word size): `size` times today's, the look's own proportions kept — bigger only
/// while each row (`ws`: their widths) keeps inside 98 % of the room's width (`ww`) and all of them (`tall`) inside 98 % of
/// its height (`hh`), and never smaller for it.
fn grow(size: f32, ws: impl IntoIterator<Item = f32>, tall: f32, ww: f32, hh: f32) -> f32 {
    if size <= 1. {
        return size;
    }
    ws.into_iter().fold(size.min(hh * 0.98 / tall.max(1e-3)), |k, w| k.min(ww * 0.98 / w.max(1e-3))).max(1.)
}

/// Where each of a shot's words goes (the page's kinLayout): `area` the lyrics' own (canvas px), in rows of the look's
/// kind, inside it less a margin; `pair` the lyric font's line height and whether it's a script face; `o` the user's own.
#[allow(clippy::too_many_arguments)]
pub fn layout(fo: &mut Fonts, words: &[String], h: u32, look: &Look, area: Bx, pair_lh: f32, script: bool, o: &Opts) -> Lay {
    let m = (area.x1 - area.x0).min(area.y1 - area.y0) * o.margin;
    let bx = Bx { x0: area.x0 + m, y0: area.y0 + m, x1: area.x1 - m, y1: area.y1 - m };
    let (ww, hh) = (bx.x1 - bx.x0, bx.y1 - bx.y0);
    let own = look.font.filter(|_| !o.pair); // (the lyric font picked for every look: none of its own)
    let font = own.map_or(Fnt::Pair, Fnt::Kf);
    let kfont = look.kicker.filter(|_| !o.pair).map_or(font, Fnt::Kf);
    let lh = if look.lh > 0. { look.lh } else { 0.95 } * if own.is_some() { 1. } else { pair_lh };
    let caps = look.caps && !(script && own.is_none()); // (a script face in capitals can't be read)
    let mut ws: Vec<LW> = words.iter().map(|t| LW { t: t.clone(), small: small(t) && words.len() > 1, ..Default::default() }).collect();
    let n = ws.len();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    match look.rows {
        Rows::Line => rows.push((0..n).collect()),
        Rows::One => rows = (0..n).map(|i| vec![i]).collect(),
        Rows::Pairs => rows = (0..n).step_by(2).map(|i| (i..(i + 2).min(n)).collect()).collect(),
        Rows::Type => {
            let mut c = 0;
            for (i, w) in ws.iter().enumerate() {
                let l = w.t.encode_utf16().count();
                if rows.is_empty() || c + l > 14 {
                    rows.push(Vec::new());
                    c = 0;
                }
                rows.last_mut().unwrap().push(i);
                c += l + 1;
            }
        }
        Rows::Stack | Rows::Justify => {
            for i in 0..n {
                match rows.last_mut() {
                    Some(row) if ws[*row.last().unwrap()].small && ws[i].small => row.push(i),
                    _ => rows.push(vec![i]),
                }
            }
        }
    }
    let one = look.rows == Rows::One;
    let kicker: Vec<bool> = rows.iter().map(|row| !one && rows.len() > 1 && row.iter().all(|&k| ws[k].small)).collect();
    for (ri, row) in rows.iter().enumerate() {
        for &k in row {
            ws[k].font = Some(if kicker[ri] { kfont } else { font });
            if caps && !kicker[ri] {
                ws[k].t = ws[k].t.to_uppercase();
            }
        }
    }
    let wd: Vec<f32> = ws.iter().map(|w| fo.width(w.fnt(), &w.t, 100.)).collect();
    let sp: Vec<f32> = ws.iter().map(|w| fo.width(w.fnt(), " ", 100.) * if look.gap > 0. { look.gap } else { 1. }).collect(); // (gap: wider, for a look with thick edges)
    let wide = if look.wide > 0. { look.wide } else { 0.9 };
    let cap = if look.cap > 0. { look.cap } else { 0.4 };
    let row_w = |row: &[usize]| row.iter().enumerate().map(|(j, &k)| wd[k] + if j > 0 { sp[k] } else { 0. }).sum::<f32>();
    let mut fs: Vec<f32> = rows
        .iter()
        .enumerate()
        .map(|(ri, row)| {
            let w100 = row_w(row).max(1.);
            if look.rows == Rows::Justify {
                (ww * 0.94 / w100 * 100.).min(hh * cap * 1.5) * if kicker[ri] { 0.55 } else { 1. }
            } else {
                (ww * wide / w100 * 100.).min(hh * cap) * if kicker[ri] { 0.45 } else { 1. }
            }
        })
        .collect();
    let mut r = Rand::new(h ^ 0x5bd1e995);
    if one {
        // (each word alone: one size for all of them, as each keeps inside the room)
        let g = rows.iter().zip(&fs).map(|(row, f)| grow(o.size, [row_w(row) * f / 100.], f * lh, ww, hh)).fold(o.size, f32::min);
        for (ri, row) in rows.iter().enumerate() {
            let k = row[0];
            let w = &mut ws[k];
            let f = fs[ri] * g;
            (w.fs, w.x, w.y, w.w, w.ri) = (f, (bx.x0 + bx.x1) / 2., (bx.y0 + bx.y1) / 2., wd[k] * f / 100., ri);
        }
    } else {
        let total: f32 = fs.iter().map(|f| f * lh).sum();
        let fit = (hh * if look.room > 0. { look.room } else { 0.9 } / total.max(1e-3)).min(1.); // (room: what's left round it, for labels)
        for f in fs.iter_mut() {
            *f *= fit;
        }
        let g = grow(o.size, rows.iter().zip(&fs).map(|(row, f)| row_w(row) * f / 100.), total * fit, ww, hh); // (the words' size)
        for f in fs.iter_mut() {
            *f *= g;
        }
        let th = total * fit * g;
        let mut y = bx.y0 + if look.low_anchor { hh * 0.66 - th } else { (hh - th) / 2. - look.raise * hh };
        y = y.max(bx.y0);
        for (ri, row) in rows.iter().enumerate() {
            let f = fs[ri];
            let rw = row_w(row) * f / 100.;
            let mut x = bx.x0 + if look.left { ww * 0.04 } else { (ww - rw) / 2. };
            for &k in row {
                let w = wd[k] * f / 100.;
                let lw = &mut ws[k];
                (lw.fs, lw.x, lw.y, lw.w, lw.ri, lw.small) = (f, x + w / 2., y + f * lh / 2., w, ri, kicker[ri]);
                x += w + sp[k] * f / 100.;
            }
            y += f * lh;
        }
    }
    for w in ws.iter_mut() {
        w.rot = if look.tilt != 0. { (r.f() - 0.5) * look.tilt } else { 0. };
        let run = fo.run(w.fnt(), &w.t, w.fs);
        let (a, d) = run.reach();
        (w.asc, w.desc) = (if a > 0. { a } else { w.fs * 0.5 }, if d > 0. { d } else { w.fs * 0.5 });
    }
    Lay { words: ws, bx, rows, cx: (bx.x0 + bx.x1) / 2., cy: (bx.y0 + bx.y1) / 2. }
}

/// Each letter of a laid-out word: its middle's offset along the word (px), and its own small jitter.
pub fn letters(fo: &mut Fonts, w: &LW, r: &mut Rand) -> Vec<Letter> {
    let chars: Vec<&str> = w.t.graphemes(true).collect();
    let tw = fo.width(w.fnt(), &w.t, w.fs);
    (0..chars.len())
        .map(|j| {
            let left = if j == 0 { 0. } else { fo.width(w.fnt(), &chars[..j].concat(), w.fs) };
            let adv = fo.width(w.fnt(), &chars[..j + 1].concat(), w.fs) - left;
            Letter { ch: chars[j].to_string(), dx: left + adv / 2. - tw / 2., adv, j: r.f(), k: r.f(), ..Default::default() }
        })
        .collect()
}

// ---------- the cards ----------

/// Where a word is in the song: sung yet, how long since it began (s), how far through it, how long it lasts.
#[derive(Clone, Copy, Default, Debug)]
pub struct WS {
    pub sung: bool,
    pub age: f32,
    pub p: f32,
    pub dur: f32,
}

/// An entry's size and place in its atlas (or an emoji's slot), as a card reads it.
#[derive(Clone, Copy, Default)]
pub struct Geo {
    pub w: f32,
    pub h: f32,
    pub uv: [f32; 4],
    pub ax: f32,
}

/// A whole card turned about a pivot.
#[derive(Clone, Copy, Default)]
pub struct Turn {
    pub p: [f32; 3],
    pub rx: f32,
    pub ry: f32,
    pub rz: f32,
}

/// The group a card belongs to when none is given (the page's 'x').
pub const GX: i64 = i64::MIN;

/// A card's choices (the page's o): scale (and each way), the part shown (crop, 0…1), depth (none: the screen's own
/// plane), turns, a pivot's turn, colours, how much shows, how worn, what it's made of, how blurred, its group.
#[derive(Clone, Copy)]
pub struct O {
    pub s: f32,
    pub sx: f32,
    pub sy: f32,
    pub crop: [f32; 4],
    pub z: Option<f32>,
    pub rx: f32,
    pub ry: f32,
    pub rz: f32,
    pub turn: Option<Turn>,
    pub fill: Option<[f32; 3]>,
    pub line: Option<[f32; 3]>,
    pub a: f32,
    pub wear: Option<f32>,
    pub mode: f32,
    pub blur: f32,
    pub g: i64,
}
pub const O0: O = O { s: 1., sx: 1., sy: 1., crop: [0., 0., 1., 1.], z: None, rx: 0., ry: 0., rz: 0., turn: None, fill: None, line: None, a: 1., wear: None, mode: 0., blur: 0., g: GX };

pub struct Sprite {
    pub geo: Geo,
    pub pts: [[f32; 3]; 4],
    pub crop: [f32; 4],
    pub fill: [f32; 3],
    pub line: [f32; 3],
    pub a: f32,
    pub wear: f32,
    pub mode: f32,
    pub blur: f32,
    pub g: i64,
    pub z: f32,
}

/// A frame of a shot (the page's K): the clock (ms), the beat, the camera (its focal length, the middle it looks at),
/// each word's moment, the newest word sung, the cards so far, and what the look asks of the pass (invert, flash).
pub struct K<'a> {
    pub now: f64,
    pub kick: f32,
    pub f: f32,
    pub cx: f32,
    pub cy: f32,
    pub ws: Vec<WS>,
    pub nk: i32,
    pub sprites: Vec<Sprite>,
    pub flash: f32,
    pub invert: f32,
    pub ground: Option<u8>,
    pub fill: [f32; 3],
    pub line: [f32; 3],
    pub wear: f32,
    pub geo: &'a [Geo],
    pub motion: bool,
    /// (the song's cover is in its texture: the coverfill look's letters show it)
    pub cover: bool,
    /// (flashes allowed: Customize's Extreme flashes — looks.rs flash_ok)
    pub flashes: bool,
    /// (Customize's Extreme grounds: the app's background behind every look, and whether it's light — Stickman's paper:
    /// Strobe's words keep the one colour that reads on it)
    pub bg: Option<bool>,
}

/// A point turned round z (in the screen), then y (its upright), then x (its level).
pub fn rot(p: [f32; 3], rx: f32, ry: f32, rz: f32) -> [f32; 3] {
    let [mut x, mut y, mut z] = p;
    if rz != 0. {
        let (s, c) = rz.sin_cos();
        (x, y) = (x * c - y * s, x * s + y * c);
    }
    if ry != 0. {
        let (s, c) = ry.sin_cos();
        (x, z) = (x * c + z * s, -x * s + z * c);
    }
    if rx != 0. {
        let (s, c) = rx.sin_cos();
        (y, z) = (y * c - z * s, y * s + z * c);
    }
    [x, y, z]
}

impl K<'_> {
    /// The newest word sung (the page's K.ws[K.nk]).
    pub fn nw(&self) -> Option<WS> {
        (self.nk >= 0).then(|| self.ws[self.nk as usize])
    }

    /// A card: an entry's quad at (x, y) on the canvas (the page's kinCard).
    pub fn card(&mut self, e: E, x: f32, y: f32, o: O) {
        let geo = self.geo.get(e).copied().unwrap_or_default();
        self.card_of(geo, x, y, o);
    }

    /// A card of a picture that isn't one of the shot's entries (an emoji in its slot).
    pub fn card_of(&mut self, geo: Geo, x: f32, y: f32, o: O) {
        let (hw, hh) = (geo.w / 2. * o.s * o.sx, geo.h / 2. * o.s * o.sy);
        let cr = o.crop;
        if cr[2] <= cr[0] || cr[3] <= cr[1] || o.a <= 0.003 {
            return;
        }
        let z = o.z.unwrap_or(self.f);
        let pts = [[cr[0], cr[1]], [cr[2], cr[1]], [cr[2], cr[3]], [cr[0], cr[3]]].map(|[u, v]| {
            let p = rot([(u * 2. - 1.) * hw, (v * 2. - 1.) * hh, 0.], o.rx, o.ry, o.rz);
            let mut p = [p[0] + x - self.cx, p[1] + y - self.cy, p[2] + z];
            if let Some(t) = o.turn {
                let q = rot([p[0] - t.p[0], p[1] - t.p[1], p[2] - t.p[2]], t.rx, t.ry, t.rz);
                p = [q[0] + t.p[0], q[1] + t.p[1], q[2] + t.p[2]];
            }
            p
        });
        self.sprites.push(Sprite {
            geo,
            pts,
            crop: cr,
            fill: o.fill.unwrap_or(self.fill),
            line: o.line.unwrap_or(self.line),
            a: o.a,
            wear: o.wear.unwrap_or(self.wear),
            mode: o.mode,
            blur: o.blur,
            g: o.g,
            z: (pts[0][2] + pts[2][2]) / 2.,
        });
    }
}

/// Every card seen through the camera, each word (its group) kept inside the area as a whole, the far ones first —
/// the emoji last, over the words; their corners (18 numbers each) and how many are the emoji's.
pub fn flush(sp: &mut [Sprite], f: f32, cx: f32, cy: f32, bx: Bx, cw: f32, ch: f32) -> (Vec<f32>, u32) {
    if sp.is_empty() {
        return (Vec::new(), 0);
    }
    let scr: Vec<[[f32; 3]; 4]> = sp.iter().map(|s| s.pts.map(|p| {
        let w = p[2].max(f * 0.15) / f;
        [cx + p[0] / w, cy + p[1] / w, w]
    })).collect();
    // (each group's bounds, then how much smaller and how far over it must go to be inside)
    let mut groups: Vec<(i64, [f32; 4])> = Vec::new();
    for (s, q) in sp.iter().zip(&scr) {
        let k = match groups.iter().position(|g| g.0 == s.g) {
            Some(k) => k,
            None => {
                groups.push((s.g, [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY]));
                groups.len() - 1
            }
        };
        let b = &mut groups[k].1;
        for p in q {
            (b[0], b[1], b[2], b[3]) = (b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1]));
        }
    }
    let fits: Vec<(i64, [f32; 5])> = groups
        .iter()
        .map(|&(g, b)| {
            let k = ((bx.x1 - bx.x0) / (b[2] - b[0]).max(1.)).min((bx.y1 - bx.y0) / (b[3] - b[1]).max(1.)).min(1.);
            let (gx, gy) = ((b[0] + b[2]) / 2., (b[1] + b[3]) / 2.);
            let (nx0, nx1, ny0, ny1) = (gx + (b[0] - gx) * k, gx + (b[2] - gx) * k, gy + (b[1] - gy) * k, gy + (b[3] - gy) * k);
            let dx = (bx.x0 - nx0).max(0.) + (bx.x1 - nx1).min(0.);
            let dy = (bx.y0 - ny0).max(0.) + (bx.y1 - ny1).min(0.);
            (g, [k, gx, gy, dx, dy])
        })
        .collect();
    let emo = |s: &Sprite| s.mode == 4. || s.mode == 6.;
    let mut order: Vec<usize> = (0..sp.len()).collect();
    // (stable: same depth, in the order drawn; the emoji always so — a light, a shadow, the emoji — as their depths, a
    // rounding apart, could put a light over its emoji)
    order.sort_by(|&a, &b| emo(&sp[a]).cmp(&emo(&sp[b])).then(if emo(&sp[a]) { std::cmp::Ordering::Equal } else { sp[b].z.total_cmp(&sp[a].z) }));
    let ne = sp.iter().filter(|s| emo(s)).count() as u32 * 6;
    let mut v = Vec::with_capacity(sp.len() * 6 * VERT);
    const L: [[f32; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
    for &i in &order {
        let s = &sp[i];
        let gk = fits.iter().find(|x| x.0 == s.g).unwrap().1;
        let (uv, cr, seed) = (s.geo.uv, s.crop, s.geo.ax % 97.);
        for c in [0, 1, 2, 0, 2, 3] {
            let q = scr[i][c];
            let (x, y, w) = (gk[1] + (q[0] - gk[1]) * gk[0] + gk[3], gk[2] + (q[1] - gk[2]) * gk[0] + gk[4], q[2]);
            let (cu, cv) = (cr[0] + (cr[2] - cr[0]) * L[c][0], cr[1] + (cr[3] - cr[1]) * L[c][1]);
            v.extend_from_slice(&[(x / cw * 2. - 1.) * w, (1. - y / ch * 2.) * w, w, uv[0] + (uv[2] - uv[0]) * cu, uv[1] + (uv[3] - uv[1]) * cv, cu, cv]);
            v.extend_from_slice(&s.fill);
            v.extend_from_slice(&s.line);
            v.extend_from_slice(&[s.a, s.wear, s.mode, seed, s.blur]);
        }
    }
    (v, ne)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn a_line_is_cut_where_the_page_cuts_it() {
        // (three words at most; about 15 letters; a comma or a full stop ends a shot)
        assert_eq!(chunks(&ws("I can feel it coming in the air tonight"), 3), vec![(0, 3), (3, 6), (6, 9)]);
        assert_eq!(chunks(&ws("Hello, is it me you're looking for"), 3), vec![(0, 1), (1, 4), (4, 6), (6, 7)]);
        assert_eq!(chunks(&ws("Supercalifragilistic expialidocious"), 3), vec![(0, 1), (1, 2)]);
        assert_eq!(chunks(&ws("one"), 3), vec![(0, 1)]);
        assert!(chunks(&[], 3).is_empty());
        // (Customize's Extreme words a shot: 1 or 2, about 10 letters; up to 5, about 25 — a comma still ends one)
        assert_eq!(chunks(&ws("I can feel it coming in the air tonight"), 2), vec![(0, 2), (2, 4), (4, 6), (6, 8), (8, 9)]);
        assert_eq!(chunks(&ws("Supercalifragilistic expialidocious love"), 2), vec![(0, 1), (1, 2), (2, 3)]);
        assert_eq!(chunks(&ws("I can feel it coming in the air tonight"), 5), vec![(0, 5), (5, 9)]);
        assert_eq!(chunks(&ws("Hello, is it me you're looking for"), 5), vec![(0, 1), (1, 6), (6, 7)]);
        // (what's round a word goes, a mark of its own stays; a word that's only signs stays as it is)
        assert_eq!((word("\"Hello,"), word("(yeah!)"), word("मैं"), word("...")), ("Hello".into(), "yeah!".into(), "मैं".into(), "...".into()));
        assert!(small("The") && !small("then") && has_word("2Pac") && !has_word("♪ ..."));
    }

    // (the words' size: today's exactly; smaller by its share; bigger only as far as the room's 98 %, never smaller for it)
    #[test]
    fn the_words_size_keeps_inside() {
        assert_eq!((OPTS.size, OPTS.margin, OPTS.pair), (1., 0.05, false));
        assert_eq!((grow(1., [500.], 300., 1000., 600.), grow(0.8, [900.], 590., 1000., 600.)), (1., 0.8));
        assert_eq!(grow(1.45, [500., 300.], 300., 1000., 600.), 1.45);
        assert!((grow(1.45, [900., 300.], 300., 1000., 600.) - 980. / 900.).abs() < 1e-6, "as wide as the room lets it");
        assert!((grow(1.2, [500.], 550., 1000., 600.) - 588. / 550.).abs() < 1e-6, "as tall as the room lets it");
        assert_eq!(grow(1.45, [990.], 300., 1000., 600.), 1., "already past it: as today");
    }

    #[test]
    fn nothing_is_ever_cut_off_at_the_edges() {
        let bx = Bx { x0: 100., y0: 50., x1: 900., y1: 550. };
        let geo = [Geo { w: 3000., h: 400., uv: [0., 0., 1., 1.], ax: 0. }, Geo { w: 200., h: 100., uv: [0., 0., 1., 1.], ax: 0. }];
        let mut k = K { now: 0., kick: 0., f: 660., cx: 500., cy: 300., ws: vec![], nk: -1, sprites: vec![], flash: 0., invert: 0., ground: None, fill: [1.; 3], line: [0.; 3], wear: 0., geo: &geo, motion: true, cover: false, flashes: true, bg: None };
        // a word far too wide, one off the left edge, one tilted and near (bigger), one tiny turned away, all at once
        k.card(0, 500., 300., O { g: 1, ..O0 });
        k.card(1, -400., 900., O { g: 2, ..O0 });
        k.card(1, 950., 80., O { g: 3, rz: 0.7, z: Some(200.), ..O0 });
        k.card(1, 500., 300., O { g: 4, ry: 1.4, ..O0 });
        k.card(1, 120., 560., O { g: 4, s: 3., ..O0 });
        let (v, ne) = flush(&mut k.sprites, k.f, k.cx, k.cy, bx, 1000., 600.);
        assert_eq!((v.len(), ne), (5 * 6 * VERT, 0));
        for c in v.chunks(VERT) {
            let (x, y) = ((c[0] / c[2] + 1.) / 2. * 1000., (1. - c[1] / c[2]) / 2. * 600.);
            assert!(x >= bx.x0 - 0.01 && x <= bx.x1 + 0.01 && y >= bx.y0 - 0.01 && y <= bx.y1 + 0.01, "a corner at {x} {y}");
        }
    }
}
