// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A QR code for a text (a shared playlist's link, a room's, a library's), made as the QR Code standard (ISO/IEC 18004)
// lays one out: byte mode; the smallest version (1–40) that holds the text at error correction L, then the strongest
// level (M, Q, H) that version still holds it at; Reed–Solomon words for each block, the blocks interleaved; the
// function patterns, the format and version bits; of the eight masks, the one with the fewest penalty points. And what
// a code in a picture says (read): the way it finds and reads one follows jsQR 1.4.0, by Cosmo Wolfe and the jsQR
// contributors, under the Apache License 2.0 (NOTICE; its text: pc/assets/about/licenses/Apache-2.0.txt).

// per level (L, M, Q, H): error-correction words per block, and blocks, for versions 1–40 (the standard's Table 9)
const ECC: [([u8; 40], [u8; 40]); 4] = [
    (
        [7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
        [1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25],
    ),
    (
        [10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28],
        [1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49],
    ),
    (
        [13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
        [1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68],
    ),
    (
        [17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
        [1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81],
    ),
];

// the second alignment pattern's row and column for versions 2–40 (the standard's Annex E): the first is at 6, the last
// at size − 7, those between evenly apart
const ALIGN: [u8; 39] = [18, 22, 26, 30, 34, 22, 24, 26, 28, 30, 32, 34, 26, 26, 26, 30, 30, 30, 34, 28, 26, 30, 28, 32, 30, 34, 26, 30, 26, 30, 34, 30, 34, 30, 24, 28, 32, 26, 30];

/// The code's modules, row by row, true = dark; None when the text is too long for one.
pub fn qr(text: &str) -> Option<Vec<Vec<bool>>> {
    let b = text.as_bytes();
    let words = |v: usize, e: usize| raw(v) / 8 - ECC[e].0[v - 1] as usize * ECC[e].1[v - 1] as usize; // (its data words)
    let need = |v: usize| 4 + if v < 10 { 8 } else { 16 } + 8 * b.len(); // (the mode, the count, the bytes)
    let ver = (1..=40).find(|&v| need(v) <= 8 * words(v, 0))?;
    let ecl = [3, 2, 1, 0].into_iter().find(|&e| need(ver) <= 8 * words(ver, e))?;
    let (cap, n) = (words(ver, ecl), need(ver));
    // the bits: mode 0100, the count, the bytes, up to four 0s to end them, 0s to a whole byte; then 0xEC, 0x11 by turns
    let mut bits = Vec::with_capacity(8 * cap);
    let mut put = |v: usize, k: usize| bits.extend((0..k).rev().map(|i| v >> i & 1 == 1));
    put(4, 4);
    put(b.len(), if ver < 10 { 8 } else { 16 });
    b.iter().for_each(|&c| put(c as usize, 8));
    let end = (8 * cap - n).min(4);
    put(0, end + (8 - (n + end) % 8) % 8);
    let mut data: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0, |a, &d| a << 1 | d as u8)).collect();
    data.extend([0xEC, 0x11].iter().cycle().take(cap - data.len()));
    // the blocks (the first `short` of them a data word shorter), each with its error-correction words; then their first
    // words, their second, … and their error-correction words the same way
    let (ec, nb, total) = (ECC[ecl].0[ver - 1] as usize, ECC[ecl].1[ver - 1] as usize, raw(ver) / 8);
    let (short, len) = (nb - total % nb, total / nb - ec);
    let (mut blocks, mut rest) = (Vec::with_capacity(nb), &data[..]);
    for j in 0..nb {
        let (d, r) = rest.split_at(len + (j >= short) as usize);
        blocks.push((d, rs(d, ec)));
        rest = r;
    }
    let mut out: Vec<u8> = (0..=len).flat_map(|i| blocks.iter().filter_map(move |(d, _)| d.get(i).copied())).collect();
    out.extend((0..ec).flat_map(|i| blocks.iter().map(move |(_, e)| e[i])));
    // laid in, the leftover bits light; masked each way, its format bits drawn: the one with the fewest points
    let mut g = grid(ver);
    let at = order(&g);
    for (i, &(x, y)) in at.iter().enumerate() {
        g.dark[y][x] = out.get(i / 8).is_some_and(|w| w >> (7 - i % 8) & 1 == 1);
    }
    (0..8u32)
        .map(|k| {
            let mut m = g.dark.clone();
            for &(x, y) in &at {
                m[y][x] ^= mask(k as usize, x, y) == 0;
            }
            let f = format_bits(ecl, k);
            for i in 0..15 {
                for (x, y) in format_at(i, g.n) {
                    m[y][x] = f >> i & 1 == 1;
                }
            }
            m
        })
        .min_by_key(|m| score(m))
}

// a version's modules (true = dark) and which of them are the function patterns': the finders with their light borders,
// the timing rows, the alignment patterns, the format bits' places (drawn with the mask) and the dark module, and from
// version 7 the version bits
struct Grid {
    n: usize,
    dark: Vec<Vec<bool>>,
    fixed: Vec<Vec<bool>>,
}

fn grid(ver: usize) -> Grid {
    let n = 17 + 4 * ver;
    let (mut dark, mut fixed) = (vec![vec![false; n]; n], vec![vec![false; n]; n]);
    let mut set = |x: usize, y: usize, d: bool| {
        dark[y][x] = d;
        fixed[y][x] = true;
    };
    for i in 0..n {
        set(6, i, i % 2 == 0);
        set(i, 6, i % 2 == 0);
    }
    for (cx, cy) in [(3, 3), (n - 4, 3), (3, n - 4)] {
        for y in cy.saturating_sub(4)..(cy + 5).min(n) {
            for x in cx.saturating_sub(4)..(cx + 5).min(n) {
                let d = x.abs_diff(cx).max(y.abs_diff(cy));
                set(x, y, d != 2 && d != 4);
            }
        }
    }
    if ver > 1 {
        let (k, second, last) = (ver / 7 + 2, ALIGN[ver - 2] as usize, n - 7);
        let step = if k > 2 { (last - second) / (k - 2) } else { 0 };
        let a: Vec<usize> = std::iter::once(6).chain((0..k - 1).map(|i| second + i * step)).collect();
        for &cy in &a {
            for &cx in a.iter().filter(|&&cx| ![(6, 6), (6, last), (last, 6)].contains(&(cx, cy))) {
                for y in cy - 2..=cy + 2 {
                    for x in cx - 2..=cx + 2 {
                        set(x, y, x.abs_diff(cx).max(y.abs_diff(cy)) != 1);
                    }
                }
            }
        }
    }
    for i in 0..15 {
        for (x, y) in format_at(i, n) {
            set(x, y, false);
        }
    }
    set(8, n - 8, true);
    if ver >= 7 {
        // (the version, then a BCH(18, 6) code's 12 bits: the remainder by x^12 + x^11 + x^10 + x^9 + x^8 + x^5 + x^2 + 1)
        let bch = (0..6).rev().fold((ver as u32) << 12, |r, i| if r >> (i + 12) & 1 == 1 { r ^ 0x1F25 << i } else { r });
        let v = (ver as u32) << 12 | bch;
        for i in 0..18 {
            set(i / 3, n - 11 + i % 3, v >> i & 1 == 1);
            set(n - 11 + i % 3, i / 3, v >> i & 1 == 1);
        }
    }
    Grid { n, dark, fixed }
}

// the places of a code's words' bits, in their order: up and down two columns at a time from the bottom right corner,
// the right one of each pair first, past the function patterns and the timing column
fn order(g: &Grid) -> Vec<(usize, usize)> {
    let (mut at, mut x, mut up) = (Vec::new(), g.n - 1, true);
    loop {
        for k in 0..g.n {
            let y = if up { g.n - 1 - k } else { k };
            at.extend([x, x - 1].into_iter().filter(|&c| !g.fixed[y][c]).map(|c| (c, y)));
        }
        if x == 1 {
            return at;
        }
        (x, up) = (if x == 8 { 5 } else { x - 2 }, !up);
    }
}

// how many modules a version has for its words' bits
fn raw(v: usize) -> usize {
    grid(v).fixed.iter().flatten().filter(|f| !**f).count()
}

// where format bit i goes (0 the lowest): by the top-left finder, and again by the other two
fn format_at(i: usize, n: usize) -> [(usize, usize); 2] {
    let a = match i {
        0..=5 => (8, i),
        6 => (8, 7),
        7 => (8, 8),
        8 => (7, 8),
        _ => (14 - i, 8),
    };
    [a, if i < 8 { (n - 1 - i, 8) } else { (8, n - 15 + i) }]
}

// the 15 format bits of a level (0–3: L, M, Q, H) and a mask: the level's two bits and the mask's three, a BCH(15, 5)
// code's 10 after them (the remainder by x^10 + x^8 + x^5 + x^4 + x^2 + x + 1), all turned by 101010000010010
fn format_bits(ecl: usize, mask: u32) -> u32 {
    let d = [1, 0, 3, 2][ecl] << 3 | mask;
    let bch = (0..5).rev().fold(d << 10, |r, i| if r >> (i + 10) & 1 == 1 { r ^ 0x537 << i } else { r });
    (d << 10 | bch) ^ 0x5412
}

// mask k at column x, row y (the standard's Table 10): 0 = the module turned over
fn mask(k: usize, x: usize, y: usize) -> usize {
    match k {
        0 => (y + x) % 2,
        1 => y % 2,
        2 => x % 3,
        3 => (y + x) % 3,
        4 => (y / 2 + x / 3) % 2,
        5 => y * x % 2 + y * x % 3,
        6 => (y * x % 2 + y * x % 3) % 2,
        _ => ((y + x) % 2 + y * x % 3) % 2,
    }
}

// a block's n error-correction words: its words, times x^n, divided by (x − 1)(x − 2)(x − 4)…(x − 2^(n − 1)) over
// GF(256) — the remainder
fn rs(data: &[u8], n: usize) -> Vec<u8> {
    let (exp, log) = tables();
    let mul = |a: u8, b: u8| if a == 0 || b == 0 { 0 } else { exp[(log[a as usize] as usize + log[b as usize] as usize) % 255] };
    let mut g = vec![1u8]; // (the divisor, its highest power first)
    for i in 0..n {
        g.push(0);
        for j in (1..g.len()).rev() {
            g[j] ^= mul(g[j - 1], exp[i]);
        }
    }
    let mut r = vec![0u8; n];
    for &d in data {
        let f = d ^ r.remove(0);
        r.push(0);
        for (c, &k) in r.iter_mut().zip(&g[1..]) {
            *c ^= mul(k, f);
        }
    }
    r
}

// a masked code's penalty points (the standard's four rules): 3 for a run of five alike along a row or column and one
// more for each past five; 3 for each 2 × 2 square alike; 40 for each finder-like 1:1:3:1:1 pattern — dark, light, three
// dark, light, dark — with four light before it, and 40 for each with four light after it, in the code itself; 10 for
// each whole 5 % that dark is off half
fn score(m: &[Vec<bool>]) -> usize {
    const BEFORE: [bool; 11] = [false, false, false, false, true, false, true, true, true, false, true];
    const AFTER: [bool; 11] = [true, false, true, true, true, false, true, false, false, false, false];
    let n = m.len();
    let mut p = 0;
    for across in [true, false] {
        for a in 0..n {
            let l: Vec<bool> = (0..n).map(|b| if across { m[a][b] } else { m[b][a] }).collect();
            p += l.chunk_by(|x, y| x == y).map(|r| if r.len() >= 5 { r.len() - 2 } else { 0 }).sum::<usize>();
            p += 40 * l.windows(11).filter(|w| *w == BEFORE || *w == AFTER).count();
        }
    }
    for y in 0..n - 1 {
        for x in 0..n - 1 {
            let d = m[y][x];
            p += if m[y][x + 1] == d && m[y + 1][x] == d && m[y + 1][x + 1] == d { 3 } else { 0 };
        }
    }
    let dark = m.iter().flatten().filter(|&&d| d).count();
    p + 10 * ((20 * dark).abs_diff(10 * n * n) / (n * n))
}

/// What a QR code in a picture says (its greys, w × h, a row after another): the picture split into dark and light at
/// the grey that splits it best — dark on light, or light on dark —; the code's three corner squares found, and the
/// small square by its fourth corner; its grid laid from those four as a perspective, as jsQR lays it (straight on,
/// turned, or photographed at a slant); its words read, mended where its spare words can mend them. None: no code read.
// ponytail: one grey splits the whole picture (no shadow across it: jsQR's is each 8-pixel block's own)
pub fn read(grey: &[u8], w: usize, h: usize) -> Option<String> {
    if w == 0 || h == 0 || grey.len() < w * h {
        return None;
    }
    let t = split(&grey[..w * h]);
    [false, true].into_iter().find_map(|light| read_dark(&grey[..w * h].iter().map(|&g| (g < t) != light).collect::<Vec<bool>>(), w, h))
}

// the grey that splits a picture's light from its dark best (Otsu's): darker than it is dark
fn split(grey: &[u8]) -> u8 {
    let mut hist = [0f64; 256];
    for &g in grey {
        hist[g as usize] += 1.;
    }
    let (n, all) = (grey.len() as f64, (0..256).map(|i| i as f64 * hist[i]).sum::<f64>());
    let (mut wb, mut sb, mut best, mut t) = (0., 0., -1., 127usize);
    for (i, &c) in hist.iter().enumerate() {
        (wb, sb) = (wb + c, sb + i as f64 * c);
        if wb == 0. || wb == n {
            continue;
        }
        let v = wb * (n - wb) * (sb / wb - (all - sb) / (n - wb)).powi(2);
        if v > best {
            (best, t) = (v, i);
        }
    }
    (t + 1).min(255) as u8
}

// a corner square found (or a small one): its middle, its module's size, how many rows found it
#[derive(Clone, Copy, Debug)]
struct Mark {
    x: f64,
    y: f64,
    m: f64,
    n: u32,
}

// five runs across a corner square, in its proportions — 1, 1, 3, 1, 1 —, or across a small one (`small`: the square by
// the fourth corner, a dark module ringed by light, then dark — its middle three a module each, its outer two dark however
// long): the module's size they say
fn ratio(c: &[usize; 5], small: bool) -> Option<f64> {
    if small {
        let m = (c[1] + c[2] + c[3]) as f64 / 3.;
        return (c[0] > 0 && c[4] > 0 && m >= 1. && c[1..4].iter().all(|&n| (n as f64 - m).abs() < m / 2.)).then_some(m);
    }
    let m = c.iter().sum::<usize>() as f64 / 7.;
    (m >= 1. && c.iter().zip([1., 1., 3., 1., 1.]).all(|(&n, k)| (n as f64 - k * m).abs() < k * m / 2.)).then_some(m)
}

// the five runs through pixel (x, y) along its row (down: its column) — dark, light, the dark middle, light, dark —, if
// they're a corner square's (a small one's): where its middle is along that line, and its module's size
fn across(dark: &[bool], w: usize, h: usize, x: usize, y: usize, down: bool, small: bool) -> Option<(f64, f64)> {
    let (len, p0) = if down { (h, y) } else { (w, x) };
    let at = |p: usize| if down { dark[p * w + x] } else { dark[y * w + p] };
    if !at(p0) {
        return None;
    }
    let (mut c, mut p, mut q) = ([0usize; 5], p0 as isize, p0 + 1);
    for (k, want) in [(2, true), (1, false), (0, true)] {
        while p >= 0 && at(p as usize) == want {
            (c[k], p) = (c[k] + 1, p - 1);
        }
    }
    for (k, want) in [(2, true), (3, false), (4, true)] {
        while q < len && at(q) == want {
            (c[k], q) = (c[k] + 1, q + 1);
        }
    }
    ratio(&c, small).map(|m| (q as f64 - c[4] as f64 - c[3] as f64 - c[2] as f64 / 2., m))
}

// every corner square in a picture (small: every small one): found along its rows, checked down its column and along
// its row again
fn marks(dark: &[bool], w: usize, h: usize, small: bool) -> Vec<Mark> {
    let mut found: Vec<Mark> = Vec::new();
    for y in 0..h {
        let mut runs: Vec<(bool, usize, usize)> = Vec::new();
        for (x, &d) in dark[y * w..(y + 1) * w].iter().enumerate() {
            match runs.last_mut() {
                Some(r) if r.0 == d => r.2 += 1,
                _ => runs.push((d, x, 1)),
            }
        }
        for r in runs.windows(5).filter(|r| r[0].0 && ratio(&[r[0].2, r[1].2, r[2].2, r[3].2, r[4].2], small).is_some()) {
            let cx = r[2].1 + r[2].2 / 2;
            let Some((cy, _)) = across(dark, w, h, cx, y, true, small) else { continue };
            let Some((x, m)) = across(dark, w, h, cx, cy as usize, false, small) else { continue };
            let full = found.len() >= 500; // (a picture of thousands of square-like marks isn't a code: each was compared with all the others)
            match found.iter_mut().find(|k| (k.x - x).abs() <= k.m.max(m) && (k.y - cy).abs() <= k.m.max(m) && (k.m / m - 1.).abs() < 0.4) {
                Some(k) => {
                    let n = k.n as f64;
                    (k.x, k.y, k.m, k.n) = ((k.x * n + x) / (n + 1.), (k.y * n + cy) / (n + 1.), (k.m * n + m) / (n + 1.), k.n + 1);
                }
                None if full => return found,
                None => found.push(Mark { x, y: cy, m, n: 1 }),
            }
        }
    }
    found
}

// the code's three corner squares — the corner one, the one to its right and the one below it, as the code reads —:
// of those found, the three most alike in size that make the most right-angled, even-sided corner (at a slant, the
// nearer square is the bigger and the corner less square: let be)
fn corners(marks: &[Mark]) -> Option<[Mark; 3]> {
    let mut l = marks.to_vec();
    l.sort_by(|a, b| b.n.cmp(&a.n));
    l.truncate(12);
    let d = |a: &Mark, b: &Mark| (a.x - b.x).hypot(a.y - b.y);
    let mut best: Option<(f64, [Mark; 3])> = None;
    for i in 0..l.len() {
        for j in i + 1..l.len() {
            for k in j + 1..l.len() {
                let t = [l[i], l[j], l[k]];
                let (lo, hi) = t.iter().fold((f64::MAX, 0f64), |(lo, hi), x| (lo.min(x.m), hi.max(x.m)));
                let mut s = [d(&t[0], &t[1]), d(&t[0], &t[2]), d(&t[1], &t[2])];
                s.sort_by(f64::total_cmp);
                let score = (s[0] - s[1]).abs() / s[1] + (s[0] * s[0] + s[1] * s[1] - s[2] * s[2]).abs() / (s[2] * s[2]);
                if hi / lo < 2. && s[0] >= 7. * lo && score < 1. && best.is_none_or(|b| score < b.0) {
                    best = Some((score, t));
                }
            }
        }
    }
    let [a, b, c] = best?.1;
    let (tl, p, q) = if d(&b, &c) >= d(&a, &b).max(d(&a, &c)) { (a, b, c) } else if d(&a, &c) >= d(&a, &b) { (b, a, c) } else { (c, a, b) };
    let turn = (p.x - tl.x) * (q.y - tl.y) - (p.y - tl.y) * (q.x - tl.x); // (from the right one to the lower one: clockwise on the screen)
    Some(if turn > 0. { [tl, p, q] } else { [tl, q, p] })
}

// a corner square's width along the line from its middle toward `to` (jsQR's countBlackWhiteRun: turned, a square is
// wider across a row than along its side): from its middle out both ways — dark, light, dark — to the light past it.
// Seven of its modules.
fn width(dark: &[bool], w: usize, h: usize, a: (f64, f64), to: (f64, f64)) -> f64 {
    let len = (to.0 - a.0).hypot(to.1 - a.1).max(1e-9);
    let (ux, uy) = ((to.0 - a.0) / len, (to.1 - a.1) / len);
    [1., -1.]
        .into_iter()
        .map(|s| {
            let (mut t, mut want, mut flips) = (0., true, 0);
            while flips < 3 {
                let (x, y) = (a.0 + s * ux * t, a.1 + s * uy * t);
                if x < 0. || y < 0. || x >= w as f64 || y >= h as f64 {
                    break;
                }
                if dark[y as usize * w + x as usize] == want {
                    t += 0.5;
                } else {
                    (want, flips) = (!want, flips + 1);
                }
            }
            t
        })
        .sum()
}

// the perspective that takes the corners of the square (0, 0), (1, 0), (1, 1), (0, 1) to four points (jsQR's
// squareToQuadrilateral), as a 3 × 3 matrix; None: three of them in a line
fn square_to([p1, p2, p3, p4]: [(f64, f64); 4]) -> Option<[[f64; 3]; 3]> {
    let (dx3, dy3) = (p1.0 - p2.0 + p3.0 - p4.0, p1.1 - p2.1 + p3.1 - p4.1);
    let (dx1, dx2, dy1, dy2) = (p2.0 - p3.0, p4.0 - p3.0, p2.1 - p3.1, p4.1 - p3.1);
    let den = dx1 * dy2 - dx2 * dy1;
    if den.abs() < 1e-9 {
        return None;
    }
    let (g, h) = ((dx3 * dy2 - dx2 * dy3) / den, (dx1 * dy3 - dx3 * dy1) / den);
    Some([[p2.0 - p1.0 + g * p2.0, p4.0 - p1.0 + h * p4.0, p1.0], [p2.1 - p1.1 + g * p2.1, p4.1 - p1.1 + h * p4.1, p1.1], [g, h, 1.]])
}

// the perspective that takes four points to four others: where it puts a point
fn persp(from: [(f64, f64); 4], to: [(f64, f64); 4]) -> Option<impl Fn(f64, f64) -> (f64, f64)> {
    let (a, b) = (square_to(from)?, square_to(to)?);
    // (a's way back: its adjugate — a perspective is the same times any number — then b after it)
    let c = |r: usize, k: usize| a[(r + 1) % 3][(k + 1) % 3] * a[(r + 2) % 3][(k + 2) % 3] - a[(r + 1) % 3][(k + 2) % 3] * a[(r + 2) % 3][(k + 1) % 3];
    let m: Vec<[f64; 3]> = (0..3).map(|i| [0, 1, 2].map(|j| (0..3).map(|k| b[i][k] * c(j, k)).sum())).collect();
    Some(move |x: f64, y: f64| {
        let z = m[2][0] * x + m[2][1] * y + m[2][2];
        ((m[0][0] * x + m[0][1] * y + m[0][2]) / z, (m[1][0] * x + m[1][1] * y + m[1][2]) / z)
    })
}

// a code read from a picture split into dark and light, as jsQR reads it (its locate and extract): a module's size
// along the lines between the corner squares, so how many lie between them; the small square by the fourth corner
// looked for — where it'd be if the code lay flat, those found nearest that first, then that place itself (a version 1
// code has none) —; the grid laid from the four as a perspective, at the size that says or one either side of it, as
// many times as that takes
fn read_dark(dark: &[bool], w: usize, h: usize) -> Option<String> {
    let [tl, tr, bl] = corners(&marks(dark, w, h, false))?.map(|k| (k.x, k.y));
    let d = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    let m = (width(dark, w, h, tl, bl) + width(dark, w, h, tl, tr) + width(dark, w, h, bl, tl) + width(dark, w, h, tr, tl)) / 28.;
    if m < 1. {
        return None;
    }
    let between = (d(tl, tr) + d(tl, bl)) / 2. / m;
    let v0 = ((between - 10.) / 4.).round() as i64;
    let k = 1. - 3. / between;
    let flat = (tl.0 + k * (tr.0 + bl.0 - 2. * tl.0), tl.1 + k * (tr.1 + bl.1 - 2. * tl.1));
    let mut at: Vec<(f64, f64)> = if between >= 15. { marks(dark, w, h, true).into_iter().filter(|a| a.m > m / 2. && a.m < m * 2.).map(|a| (a.x, a.y)).collect() } else { Vec::new() };
    at.sort_by(|a, b| d(*a, flat).total_cmp(&d(*b, flat)));
    at.truncate(3);
    at.push(flat);
    at.into_iter().find_map(|al| {
        [v0, v0 - 1, v0 + 1].into_iter().filter(|v| (1..=40).contains(v)).find_map(|v| {
            let (v, size) = (v as usize, 17 + 4 * v as usize);
            let s = size as f64;
            let to = persp([(3.5, 3.5), (s - 3.5, 3.5), (s - 6.5, s - 6.5), (3.5, s - 3.5)], [tl, tr, al, bl])?;
            let grid: Vec<Vec<bool>> = (0..size)
                .map(|r| {
                    (0..size)
                        .map(|c| {
                            let (x, y) = to(c as f64 + 0.5, r as f64 + 0.5); // (a module's middle)
                            x >= 0. && y >= 0. && (x as usize) < w && (y as usize) < h && dark[y as usize * w + x as usize]
                        })
                        .collect()
                })
                .collect();
            decode(&grid, v)
        })
    })
}

// a code's grid read: its level and mask (the nearer of its two copies of them, three bits off at most), its codewords
// unmasked in their order, its blocks put back together and mended, its words read
fn decode(m: &[Vec<bool>], ver: usize) -> Option<String> {
    let size = m.len();
    let at = |x: usize, y: usize| m[y][x] as u32;
    let mut a = (0..=5).map(|i| at(8, i) << i).sum::<u32>() | at(8, 7) << 6 | at(8, 8) << 7 | at(7, 8) << 8;
    a |= (9..15).map(|i| at(14 - i, 8) << i).sum::<u32>();
    let b = (0..8).map(|i| at(size - 1 - i, 8) << i).sum::<u32>() | (8..15).map(|i| at(8, size - 15 + i) << i).sum::<u32>();
    let off = |e: usize, k: u32| (format_bits(e, k) ^ a).count_ones().min((format_bits(e, k) ^ b).count_ones());
    let (ecl, k) = (0..4).flat_map(|e| (0..8).map(move |k| (e, k))).min_by_key(|&(e, k)| off(e, k))?;
    if off(ecl, k) > 3 {
        return None;
    }
    let bits: Vec<bool> = order(&grid(ver)).into_iter().map(|(x, y)| m[y][x] ^ (mask(k as usize, x, y) == 0)).collect();
    let words: Vec<u8> = bits.chunks_exact(8).take(raw(ver) / 8).map(|c| c.iter().fold(0, |a, &b| a << 1 | b as u8)).collect();
    // (the maker's interleaving, undone: a short block's missing word was a 0 put in and left out)
    let (blocks, ecc_len, total) = (ECC[ecl].1[ver - 1] as usize, ECC[ecl].0[ver - 1] as usize, raw(ver) / 8);
    let (short, short_len) = (blocks - total % blocks, total / blocks);
    let mut parts = vec![Vec::with_capacity(short_len + 1); blocks];
    let mut next = words.into_iter();
    for i in 0..=short_len {
        for (j, p) in parts.iter_mut().enumerate() {
            p.push(if i != short_len - ecc_len || j >= short { next.next()? } else { 0 });
        }
    }
    let mut data = Vec::new();
    for (j, mut p) in parts.into_iter().enumerate() {
        if j < short {
            p.remove(short_len - ecc_len);
        }
        if !mend(&mut p, ecc_len) {
            return None;
        }
        data.extend_from_slice(&p[..p.len() - ecc_len]);
    }
    text_of(&data, ver)
}

// GF(256)'s powers of 2, and their logs
fn tables() -> ([u8; 256], [u8; 256]) {
    let (mut exp, mut log, mut x) = ([0u8; 256], [0u8; 256], 1u16);
    for i in 0..255 {
        (exp[i], log[x as usize]) = (x as u8, i as u8);
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= 0x11D;
        }
    }
    exp[255] = exp[0];
    (exp, log)
}

// a block mended by its spare words (Reed–Solomon: Berlekamp–Massey, then Chien's search and Forney's), up to half their
// number of wrong words; false: more wrong than that
fn mend(r: &mut [u8], ecc: usize) -> bool {
    let (exp, log) = tables();
    let mul = |a: u8, b: u8| if a == 0 || b == 0 { 0 } else { exp[(log[a as usize] as usize + log[b as usize] as usize) % 255] };
    let inv = |a: u8| exp[(255 - log[a as usize] as usize) % 255];
    let eval = |p: &[u8], x: u8| p.iter().rev().fold(0, |acc, &c| mul(acc, x) ^ c); // (lowest power first)
    let syn = |r: &[u8]| -> Vec<u8> { (0..ecc).map(|i| r.iter().fold(0, |acc, &c| mul(acc, exp[i % 255]) ^ c)).collect() };
    let s = syn(r);
    if s.iter().all(|&x| x == 0) {
        return true;
    }
    let (mut c, mut b, mut l, mut m, mut bb) = (vec![1u8], vec![1u8], 0usize, 1usize, 1u8);
    for k in 0..ecc {
        let d = (1..=l).filter(|&i| i < c.len()).fold(s[k], |d, i| d ^ mul(c[i], s[k - i]));
        if d == 0 {
            m += 1;
            continue;
        }
        let (t, coef) = (c.clone(), mul(d, inv(bb)));
        if c.len() < b.len() + m {
            c.resize(b.len() + m, 0);
        }
        for (i, &x) in b.iter().enumerate() {
            c[i + m] ^= mul(coef, x);
        }
        if 2 * l <= k {
            (l, b, bb, m) = (k + 1 - l, t, d, 1);
        } else {
            m += 1;
        }
    }
    let n = r.len();
    let wrong: Vec<usize> = (0..n).filter(|&i| eval(&c, inv(exp[(n - 1 - i) % 255])) == 0).collect();
    if 2 * l > ecc || wrong.len() != l {
        return false;
    }
    let mut om = vec![0u8; ecc];
    for (i, &si) in s.iter().enumerate() {
        for (j, &cj) in c.iter().enumerate().filter(|(j, _)| i + j < ecc) {
            om[i + j] ^= mul(si, cj);
        }
    }
    let dc: Vec<u8> = (1..c.len()).map(|i| if i % 2 == 1 { c[i] } else { 0 }).collect(); // (Λ's derivative)
    for i in wrong {
        let x = exp[(n - 1 - i) % 255];
        let den = eval(&dc, inv(x));
        if den == 0 {
            return false;
        }
        r[i] ^= mul(x, mul(eval(&om, inv(x)), inv(den)));
    }
    syn(r).iter().all(|&x| x == 0)
}

// a code's data read: numbers, letters and bytes (an ECI's number passed over; kanji not read: it stops there)
fn text_of(data: &[u8], ver: usize) -> Option<String> {
    const ALNUM: &[u8; 45] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
    let (mut at, mut out, size) = (0usize, Vec::new(), if ver < 10 { 0 } else if ver < 27 { 1 } else { 2 });
    let mut take = |n: usize| -> Option<u32> {
        (at + n <= data.len() * 8).then(|| {
            let v = (at..at + n).fold(0, |v, i| v << 1 | (data[i >> 3] >> (7 - (i & 7)) & 1) as u32);
            at += n;
            v
        })
    };
    while let Some(mode) = take(4) {
        match mode {
            1 => {
                let mut n = take([10, 12, 14][size])?;
                while n > 0 {
                    let k = n.min(3);
                    let v = take([0, 4, 7, 10][k as usize])?;
                    out.extend(format!("{v:0w$}", w = k as usize).bytes());
                    n -= k;
                }
            }
            2 => {
                let mut n = take([9, 11, 13][size])?;
                while n > 0 {
                    let v = take(if n >= 2 { 11 } else { 6 })? as usize;
                    if n >= 2 {
                        out.extend([*ALNUM.get(v / 45)?, *ALNUM.get(v % 45)?]);
                    } else {
                        out.push(*ALNUM.get(v)?);
                    }
                    n = n.saturating_sub(2);
                }
            }
            4 => {
                for _ in 0..take([8, 16, 16][size])? {
                    out.push(take(8)? as u8);
                }
            }
            7 => {
                let b = take(8)?;
                if b & 0x80 != 0 {
                    take(if b & 0x40 == 0 { 8 } else { 16 })?;
                }
            }
            _ => break,
        }
    }
    let s = String::from_utf8(out).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| b as char).collect());
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    // codes photographed at a slant: tests/pic-qr-slant.png (a Spotify album's code printed on paper, tilted back — its
    // top 60 % of its foot — and turned, the light uneven: drawn by a perspective of its own, not this one), and a longer
    // code, light on dark, as a camera sees it tilted the other way, turned; each read as jsQR reads it, not before
    #[test]
    fn a_code_at_a_slant_is_read() {
        let im = image::load_from_memory(include_bytes!("../../tests/pic-qr-slant.png")).unwrap().to_luma8();
        assert_eq!(read(im.as_raw(), im.width() as usize, im.height() as usize).as_deref(), Some("https://open.spotify.com/album/roadalbum0000000000000"));
        // (the code's plane tilted `tilt` radians about its middle row, a camera 2.5 codes away; the picture turned `a`)
        let seen = |m: &[Vec<bool>], px: f64, tilt: f64, a: f64| -> (Vec<u8>, usize) {
            let n = m.len() as f64;
            let side = ((n + 8.) * px * 1.6) as usize;
            let (c, (sn, cs), (st, ct), f) = (side as f64 / 2., a.sin_cos(), tilt.sin_cos(), 2.5 * n);
            let img = (0..side * side)
                .map(|i| {
                    let (x, y) = ((i % side) as f64 + 0.5 - c, (i / side) as f64 + 0.5 - c);
                    let (x, y) = ((x * cs + y * sn) / px, (y * cs - x * sn) / px);
                    let v = y * f / (f * ct - y * st); // (where the ray through that pixel meets the code: y = f v cos / (f + v sin))
                    let (u, v) = (x * (f + v * st) / f + n / 2., v + n / 2.);
                    if u >= 0. && v >= 0. && u < n && v < n && m[v as usize][u as usize] { 230 } else { 25 }
                })
                .collect();
            (img, side)
        };
        let long = format!("https://volodya-rua.github.io/NetherFlow/p/#{}", "AbCdEfGh-_0123456789".repeat(8));
        let (img, s) = seen(&qr(&long).unwrap(), 4., -0.75, 0.3);
        assert_eq!(read(&img, s, s).as_deref(), Some(long.as_str()), "tilted, turned, light on dark");
    }

    // codes made here, drawn as pictures — sharp, turned, light on dark, a few modules wrong — and read back
    #[test]
    fn a_code_in_a_picture_is_read() {
        // (each module px pixels, a margin round it, turned `a` radians about its middle: grey levels)
        let draw = |m: &[Vec<bool>], px: f64, a: f64, light: bool| -> (Vec<u8>, usize) {
            let n = m.len() as f64;
            let side = ((n + 8.) * px * 1.5) as usize;
            let (c, (sn, cs)) = (side as f64 / 2., a.sin_cos());
            let img = (0..side * side)
                .map(|i| {
                    let (x, y) = ((i % side) as f64 + 0.5 - c, (i / side) as f64 + 0.5 - c);
                    let (u, v) = ((x * cs + y * sn) / px + n / 2., (y * cs - x * sn) / px + n / 2.);
                    if (u >= 0. && v >= 0. && u < n && v < n && m[v as usize][u as usize]) != light { 20 } else { 235 }
                })
                .collect();
            (img, side)
        };
        let short = "https://open.spotify.com/album/roadalbum0000000000000";
        let (img, s) = draw(&qr(short).unwrap(), 4., 0., false);
        assert_eq!(read(&img, s, s).as_deref(), Some(short));
        let long = format!("https://volodya-rua.github.io/NetherFlow/p/#{}", "AbCdEfGh-_0123456789".repeat(8));
        let m = qr(&long).unwrap();
        assert!(m.len() > 45, "several blocks: {}", m.len());
        let (img, s) = draw(&m, 3.2, 0.35, true);
        assert_eq!(read(&img, s, s).as_deref(), Some(long.as_str()), "turned, light on dark");
        let mut hurt = m.clone();
        for i in 0..6 {
            hurt[25 + i][20 + 3 * i] ^= true;
        }
        let (img, s) = draw(&hurt, 4., 0., false);
        assert_eq!(read(&img, s, s).as_deref(), Some(long.as_str()), "a few modules wrong: mended");
        let plain: Vec<u8> = (0..100 * 100).map(|i| (i % 100) as u8 * 2).collect();
        assert_eq!(read(&plain, 100, 100), None, "no code");
        // (numbers and letters, as other makers write them)
        assert_eq!(text_of(&[0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11], 1).as_deref(), Some("01234567"));
        assert_eq!(text_of(&[0x20, 0x5B, 0x0B, 0x78, 0xD1, 0x72, 0xDC, 0x4D, 0x43, 0x40], 1).as_deref(), Some("HELLO WORLD"));
    }

    // (the values: the page's own lib.qr, run in node on the same texts — its modules as 0s and 1s, row after row, hashed)
    #[test]
    fn the_code_is_the_pages_code() {
        let flat = |m: &[Vec<bool>]| super::super::pack::sha256hex(m.iter().flatten().map(|d| if *d { "1" } else { "0" }).collect::<String>().as_bytes());
        let mid = format!("https://volodya-rua.github.io/NetherFlow/p/#s.Ab3dEf6hIj9L.{}?{}", "q".repeat(22), "x".repeat(60));
        let long = format!("https://volodya-rua.github.io/NetherFlow/p/#{}", "AbCdEfGh-_0123456789".repeat(45));
        for (text, size, sha) in [
            ("https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", 33, "5c81b7dbc36b3edb833c8ca1da613c74b908a14512fa7b9fe626084a4d43521e"),
            (mid.as_str(), 45, "3ab9aa1406fdfd83b6095feb3da46b5e70d3b9c366cbaa7fd00ce08f0b7a4ae6"),
            (long.as_str(), 105, "243153501a2299d518f8f98e4a1a3da56ae391431d9cd27fcec26cb29ae1dd02"),
        ] {
            let m = qr(text).unwrap();
            assert_eq!((m.len(), m[0].len()), (size, size), "{text}");
            assert_eq!(flat(&m), sha, "{text}");
        }
        let first: String = qr("https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ").unwrap()[0].iter().map(|d| if *d { '1' } else { '0' }).collect();
        assert_eq!(first, "111111100101000000111111001111111");
        assert!(qr(&"x".repeat(3000)).is_none(), "too long for any code");
    }

    // (the fixtures' own dice: xorshift, the same every run)
    fn dice(s: &mut u64, n: usize) -> usize {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        (*s % n as u64) as usize
    }

    fn some(s: &mut u64, abc: &str, n: usize) -> String {
        let c: Vec<char> = abc.chars().collect();
        (0..n).map(|_| c[dice(s, c.len())]).collect()
    }

    // the texts of tests/qr-fixtures.txt: the app's own links and codes as its callers make them (a room's, a playlist's
    // made together, a short link, a long one to QR_MAX, a library's code, a swap's), ASCII of every length to 40 and at
    // both ends of every version from 3 to 40 (so each level a version is made at), UTF-8, and past the largest code
    fn fixture_texts() -> Vec<String> {
        use super::super::share::{ABC, QR_MAX, SHARE_URL};
        let s = &mut 0x2545_F491_4F6C_DD1D_u64;
        let alnum = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let b64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let ascii: String = (0x20u8..0x7F).map(char::from).collect();
        let mut t: Vec<String> = vec![
            String::new(),
            format!("{SHARE_URL}t.ABCDEFGHJ"),
            "https://open.spotify.com/album/roadalbum0000000000000".into(),
            format!("{SHARE_URL}s.Ab3dEf6hIj9L.{}?{}", "q".repeat(22), "x".repeat(60)),
            format!("{SHARE_URL}{}", "AbCdEfGh-_0123456789".repeat(8)),
            format!("{SHARE_URL}{}", "AbCdEfGh-_0123456789".repeat(45)),
            "x".repeat(3000),
        ];
        for _ in 0..10 {
            t.push(format!("{SHARE_URL}t.{}", some(s, ABC, 9)));
            t.push(format!("{SHARE_URL}e.{}", some(s, ABC, 16)));
            t.push(format!("{SHARE_URL}s.{}.{}", some(s, alnum, 12), some(s, b64, 22)));
            t.push(format!("netherflow-library:1/{}", some(s, ABC, 16)));
            let at: Vec<String> = (0..dice(s, 4)).map(|_| format!("192.168.{}.{}", dice(s, 256), 1 + dice(s, 254))).collect();
            t.push(format!("netherflow-sync:1/{}/{}/{}", some(s, "0123456789", 12), 1024 + dice(s, 64000), at.join(",")));
        }
        for i in 0..24 {
            let n = if i == 0 { QR_MAX } else { SHARE_URL.len() + 20 + dice(s, QR_MAX - SHARE_URL.len() - 20) };
            t.push(format!("{SHARE_URL}{}", some(s, b64, n - SHARE_URL.len())));
        }
        for n in 1..=40 {
            t.push(some(s, &ascii, n));
        }
        // (the most bytes each version holds at level L: the standard's capacity table)
        const CAP: [usize; 40] = [
            17, 32, 53, 78, 106, 134, 154, 192, 230, 271, 321, 367, 425, 458, 520, 586, 644, 718, 792, 858, 929, 1003, 1091, 1171, 1273, 1367, 1465, 1528,
            1628, 1732, 1840, 1952, 2068, 2188, 2303, 2431, 2563, 2699, 2809, 2953,
        ];
        for v in 2..40 {
            t.push(some(s, &ascii, CAP[v - 1] + 1)); // (the least at version v + 1: its strongest level that still fits)
            t.push(some(s, &ascii, CAP[v])); // (the most: level L)
        }
        t.push(some(s, &ascii, CAP[39] + 1));
        for _ in 0..24 {
            let n = 1 + dice(s, 600);
            t.push(some(s, "aZ9 éñüßЖжЯяक्षगीत音楽中文한국🎵🎧😀€—…", n));
        }
        t
    }

    // the old maker's codes for these texts (tests/qr-fixtures.txt, made by it before this one took its place): each text
    // read back from a picture of this maker's code; how many codes are the same, module for module
    #[test]
    fn the_fixtures_read_back() {
        let fx: Vec<&str> = include_str!("../../tests/qr-fixtures.txt").lines().filter(|l| !l.starts_with('#')).collect();
        let texts = fixture_texts();
        assert_eq!(texts.len(), fx.len());
        let mut same = 0;
        for (text, line) in texts.iter().zip(fx) {
            let [bytes, size, sha] = line.split(' ').collect::<Vec<_>>()[..] else { panic!("{line}") };
            assert_eq!(bytes, text.len().to_string());
            let Some(m) = qr(text) else {
                assert_eq!(size, "0", "{text}");
                same += 1;
                continue;
            };
            let bits: String = m.iter().flatten().map(|&d| if d { '1' } else { '0' }).collect();
            same += (m.len().to_string() == size && super::super::pack::sha256hex(bits.as_bytes()) == sha) as usize;
            // (drawn 3 pixels a module, 4 modules of light round it; read() gives nothing for an empty text)
            let side = (m.len() + 8) * 3;
            let img: Vec<u8> = (0..side * side)
                .map(|i| {
                    let (x, y) = ((i % side / 3).wrapping_sub(4), (i / side / 3).wrapping_sub(4));
                    if x < m.len() && y < m.len() && m[y][x] { 20 } else { 235 }
                })
                .collect();
            assert_eq!(read(&img, side, side), (!text.is_empty()).then(|| text.clone()), "{} bytes", text.len());
        }
        assert_eq!(same, texts.len(), "codes the same as the old maker's");
    }

    // the standard's own example (ISO/IEC 18004, its annex's "01234567" at version 1-M): the data words' 10
    // error-correction words, and those the reader's mending finds right; the format bits of M and mask 101, the
    // version bits of version 7; the data words each level holds at versions 1 and 40
    #[test]
    fn as_the_standard_has_it() {
        let data = [0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11];
        let ecc = rs(&data, 10);
        assert_eq!(ecc, [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55]);
        let mut block = [&data[..], &ecc[..]].concat();
        block[3] ^= 0x5A;
        assert!(mend(&mut block, 10) && block[..16] == data);
        assert_eq!(format_bits(1, 0b101), 0b100000011001110);
        let v7: u32 = (0..18).map(|i| (grid(7).dark[45 - 11 + i % 3][i / 3] as u32) << i).sum();
        assert_eq!(v7, 0x07C94);
        let words = |v: usize, e: usize| raw(v) / 8 - ECC[e].0[v - 1] as usize * ECC[e].1[v - 1] as usize;
        assert_eq!((0..4).map(|e| (words(1, e), words(40, e))).collect::<Vec<_>>(), [(19, 2956), (16, 2334), (13, 1666), (9, 1276)]);
        assert_eq!((raw(1), raw(2), raw(7), raw(40)), (208, 359, 1568, 29648));
    }
}
