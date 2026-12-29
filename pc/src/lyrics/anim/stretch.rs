// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Stretch: the line packed into one tight block of heavy capitals — its rows at different sizes so the block's edges
// are straight, a short first word standing the block's full height beside them —, leaning in depth, seen from its
// foot. As a word is sung its letters stretch like rubber, each as it lights (the letters beside it pulled along),
// away from the block's middle, and spring back once it's done; a new line springs up out of its letters' feet as the
// old one squashes flat.
use super::*;
use eframe::egui::{text::LayoutJob, FontFamily, FontId};
use std::sync::Arc;

/// The pair whose big face is the closest the app carries to the look's heavy capitals (Unbounded at its heaviest).
const FACE: &str = "Wide";
/// The face's letters a little narrower (its width, as they're drawn); the word beside the rows narrower still.
const SQ: f32 = 0.8;
const SIDE_SQ: f32 = 0.42;
/// Room between a row's words (in its ems), between rows (in the smaller row's letter heights), beside the side word
/// (in the block's height).
const GAP: f32 = 0.26;
const ROW_GAP: f32 = 0.1;
const SIDE_GAP: f32 = 0.07;
/// How much taller a sung letter stretches (2.5 times), at most.
const PULL: f32 = 1.5;
/// The biggest the face is drawn at (past it, the letters scaled).
const MAX_PX: f32 = 256.;

#[derive(Default)]
pub struct St {
    lines: Lines<X>,
}

/// A line's own: the family its words are drawn in (the face, and those of its scripts).
#[derive(Default)]
pub struct X {
    fam: Option<FontFamily>,
}

pub fn draw(st: &mut St, fx: &Fx, ink: &mut Ink, said: &mut String) {
    st.lines.step(fx, true, 0.5);
    let Lines { cur, old } = &mut st.lines;
    if let Some(o) = old {
        fx.in_room(o.room, |fx| one(fx, ink, o, &mut String::new()));
    }
    if let Some(c) = cur {
        one(fx, ink, c, said);
    }
}

/// Rubber let go: 0 till `t` is past 0, then up to 1, a third past it and back, a wobble, still within a second.
fn spr(t: f64) -> f32 {
    if t <= 0. {
        return 0.;
    }
    let (z, w, t) = (0.3f32, 12f32, t as f32);
    let wd = w * (1. - z * z).sqrt();
    1. - (-z * w * t).exp() * ((wd * t).cos() + z * w / wd * (wd * t).sin())
}

/// Words `w` wide (at 1 em) in at most `n` rows, each word in the row its middle falls in when they're laid end to end
/// (`gap` between them) and cut into `n` equal lengths: in order, none empty.
pub fn split(w: &[f32], gap: f32, n: usize) -> Vec<Vec<usize>> {
    let total = w.iter().sum::<f32>() + gap * w.len().saturating_sub(1) as f32;
    let len = total / n.max(1) as f32;
    let (mut rows, mut at, mut last): (Vec<Vec<usize>>, f32, usize) = (Vec::new(), 0., usize::MAX);
    for (i, &x) in w.iter().enumerate() {
        let r = (((at + x * 0.5) / len.max(1e-6)) as usize).min(n.max(1) - 1);
        if r != last {
            rows.push(Vec::new());
            last = r;
        }
        if let Some(row) = rows.last_mut() {
            row.push(i);
        }
        at += x + gap;
    }
    rows
}

/// The block for these rows, its rows 1 wide: its width and height, and its smallest letters' height (words `w` wide
/// and `h` tall at 1 em; `side`: word 0 standing beside the rows, the block's full height).
fn measure(w: &[f32], h: f32, rows: &[Vec<usize>], side: bool) -> (f32, f32, f32) {
    let ks: Vec<f32> = rows.iter().map(|r| 1. / row_w(w, r).max(1e-3)).collect();
    let bh = ks.iter().map(|k| k * h).sum::<f32>() + ks.windows(2).map(|p| p[0].min(p[1]) * h * ROW_GAP).sum::<f32>();
    let small = ks.iter().fold(f32::MAX, |a, &k| a.min(k)) * h;
    let bw = if side { 1. + bh * (SIDE_GAP + w[0] / h * SIDE_SQ) } else { 1. };
    (bw, bh, small)
}

fn row_w(w: &[f32], r: &[usize]) -> f32 {
    r.iter().map(|&i| w[i]).sum::<f32>() + GAP * r.len().saturating_sub(1) as f32
}

/// How a line's words (`w` wide, `h` tall at 1 em) are packed in a box `room` (w, h): whether word 0 stands beside the
/// rows (`side`: it may), the rows (each to be as wide as the others), and how wide they are — of every way to split
/// them, the one whose smallest letters are biggest (a short first word always beside them where it may: the look's own).
pub fn pack(w: &[f32], h: f32, room: (f32, f32), side: bool) -> (bool, Vec<Vec<usize>>, f32) {
    let mut best = (0f32, false, vec![(0..w.len()).collect::<Vec<_>>()], 0f32);
    for sd in [false, true] {
        let from = sd as usize;
        let beside = side && w.len() >= 3;
        if sd != beside {
            continue;
        }
        for n in 1..=(w.len() - from).min(7) {
            let rows: Vec<Vec<usize>> = split(&w[from..], GAP, n).into_iter().map(|r| r.into_iter().map(|i| i + from).collect()).collect();
            let (bw, bh, small) = measure(w, h, &rows, sd);
            let wr = (room.0 / bw).min(room.1 / bh);
            let score = small * wr;
            if score > best.0 * 1.0001 {
                best = (score, sd, rows, wr);
            }
        }
    }
    (best.1, best.2, best.3)
}

fn gal(p: &Painter, w: &str, px: f32, fam: &FontFamily) -> Arc<Galley> {
    p.layout_job(LayoutJob::simple_singleline(w.to_string(), FontId::new(px, fam.clone()), Color32::WHITE))
}

/// A word on the stage: which, its galley's left and its letters' top (before stretching), its size (px a em, across and
/// down), the line its letters stretch away from, its row (the side word: its own), and its galley.
struct Put {
    i: usize,
    x: f32,
    y: f32,
    kx: f32,
    k: f32,
    anchor: f32,
    row: usize,
    g: Arc<Galley>,
}

fn one(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, p) = (fx.s, &fx.s.p);
    let n = ln.d.words.len();
    if n == 0 {
        return;
    }
    let up: Vec<String> = ln.d.words.iter().map(|w| w.to_uppercase()).collect();
    let all = up.join(" ");
    let fam = ln.x.fam.get_or_insert_with(|| crate::fonts::family_k(crate::fonts::pair_k(FACE), 0, &all)).clone();
    let rtl = crate::fonts::rtl(&all);
    // (each word at 100 px: how wide, and the band its letters' ink fills, the same for all)
    let g100: Vec<Arc<Galley>> = up.iter().map(|w| gal(p, w, 100., &fam)).collect();
    let (top, bot) = g100.iter().filter(|g| g.mesh_bounds.is_finite()).fold((f32::MAX, f32::MIN), |(a, b), g| (a.min(g.mesh_bounds.min.y), b.max(g.mesh_bounds.max.y)));
    if top >= bot {
        return;
    }
    let h = (bot - top) / 100.;
    let w: Vec<f32> = g100.iter().map(|g| g.size().x / 100. * SQ).collect();
    let room = s.room;
    let pad = 0.05 * room.width();
    let k_ls = s.ls.clamp(0.5, 1.6);
    let box_w = ((room.width() - 2. * pad) * k_ls.min(1.)).min(1400. * k_ls);
    let box_h = room.height() * 0.34 * k_ls;
    let side_ok = !ln.d.rest && letters(&ln.d.words[0]).len() <= 3;
    let (side, rows, wr) = pack(&w, h, (box_w, box_h), side_ok);
    if wr < 1. {
        return; // (no room)
    }
    // the block: its rows' sizes and tops, the side word's size, where it all sits
    let ks: Vec<f32> = rows.iter().map(|r| wr / row_w(&w, r).max(1e-3)).collect();
    let mut ys = Vec::with_capacity(rows.len());
    let mut y = 0.;
    for (j, &k) in ks.iter().enumerate() {
        if j > 0 {
            y += ks[j - 1].min(k) * h * ROW_GAP;
        }
        ys.push(y);
        y += k * h;
    }
    let bh = y;
    let sk = bh / h;
    let sw = if side { w[0] * sk * SIDE_SQ } else { 0. };
    let bw = wr + if side { sw + SIDE_GAP * bh } else { 0. };
    // (in the middle of the lyrics' room both ways, as the look has it, whatever the lyrics' alignment)
    let bx = room.center().x - bw * 0.5;
    let by = room.center().y - bh * 0.5;
    let mid = by + bh * 0.5;
    // (the side word on the side the line starts from)
    let (side_x, rows_x) = match (side, rtl) {
        (false, _) => (0., bx),
        (true, false) => (bx, bx + sw + SIDE_GAP * bh),
        (true, true) => (bx + wr + SIDE_GAP * bh, bx),
    };
    let mut put: Vec<Put> = Vec::with_capacity(n);
    let fpx = |k: f32| k.min(MAX_PX);
    if side {
        put.push(Put { i: 0, x: side_x, y: by, kx: sk * SQ * SIDE_SQ, k: sk, anchor: by, row: rows.len(), g: gal(p, &up[0], fpx(sk), &fam) });
    }
    for (j, r) in rows.iter().enumerate() {
        let k = ks[j];
        let (t, b) = (by + ys[j], by + ys[j] + k * h);
        // (a row above the block's middle stretches up, one below it down, a lone row both ways)
        let anchor = if rows.len() == 1 && !side { (t + b) * 0.5 } else if (t + b) * 0.5 < mid - 1. { b } else { t };
        let mut x = rows_x;
        let order: Vec<usize> = if rtl { r.iter().rev().copied().collect() } else { r.clone() };
        for i in order {
            put.push(Put { i, x, y: t, kx: k * SQ, k, anchor, row: j, g: gal(p, &up[i], fpx(k), &fam) });
            x += (w[i] + GAP) * k;
        }
    }
    // each letter: where its middle is, how far it's stretched (sung, pulled by the ones beside it, coming, going)
    let motion = crate::cursor::motion();
    let (since, gone) = (ln.since(fx.now), ln.gone_for(fx.now));
    let mut field: Vec<Vec<(f32, f32)>> = vec![Vec::new(); rows.len() + 1];
    let mut own: Vec<Vec<f32>> = vec![Vec::new(); rows.len() + 1];
    let mut order = 0usize;
    let mut reading: Vec<&Put> = put.iter().collect();
    reading.sort_by_key(|q| q.i);
    let mut pull_most = 0f32;
    let mut first = vec![0usize; n];
    for q in &reading {
        first[q.i] = order;
        order += q.g.rows.iter().map(|r| r.glyphs.len()).sum::<usize>();
    }
    let total = order.max(1) as f32;
    for q in &put {
        let e = q.k / fpx(q.k);
        let ng = q.g.rows.iter().map(|r| r.glyphs.len()).sum::<usize>();
        let (t0, t1) = ln.tt(q.i);
        let mut gi = 0;
        for row in &q.g.rows {
            for gl in &row.glyphs {
                let cx = q.x + (row.pos.x + gl.pos.x + gl.advance_width * 0.5) * e * (q.kx / q.k);
                let lit = ln.lit_at(q.i, gi, ng);
                let st = if motion && !ln.d.rest && ln.t >= lit { PULL * (spr(ln.t - lit) - spr(ln.t - t1.max(t0 + 0.35).max(lit + 0.2))) } else { 0. };
                // (let go, it dips a little under its height and settles, as in the video: never squashed to a sliver)
                let st = if st < 0. { 0.2 * st } else { st };
                pull_most = pull_most.max(st);
                // (in letter by letter over 0.4 s once the line before is mostly flat, which goes in a third of a second)
                let j = (first[q.i] + if rtl { ng - 1 - gi } else { gi }) as f32 / total;
                let come = spr(since as f64 - 0.12 - 0.4 * j as f64);
                let go = 1. - ez(EASE_IN, (gone - 0.12 * j) / 0.22);
                // (never quite still: each letter's height breathing a little, out of step with the next)
                let idle = if motion { 0.07 * ((fx.now * 2.1) as f32 + 0.9 * (first[q.i] + gi) as f32).sin() } else { 0. };
                field[q.row].push((cx, come * go));
                own[q.row].push(st + idle);
                gi += 1;
            }
        }
    }
    // (a letter pulls the ones beside it in its row up with it, less with each; how far each may go: to the stage's edge)
    for (r, f) in field.iter_mut().enumerate() {
        let mut ix: Vec<usize> = (0..f.len()).collect();
        ix.sort_by(|&a, &b| f[a].0.total_cmp(&f[b].0));
        let st: Vec<f32> = ix.iter().map(|&a| own[r][a]).collect();
        let mut sorted: Vec<(f32, f32)> = ix.iter().map(|&a| f[a]).collect();
        for (a, v) in sorted.iter_mut().enumerate() {
            let pulled = st.iter().enumerate().map(|(b, &e)| e.max(0.) * 0.55f32.powi((a as i32 - b as i32).abs())).fold(0f32, f32::max);
            v.1 *= 1. + pulled + st[a].min(0.);
        }
        *f = sorted;
    }
    // the block leaning in depth, seen from its foot (the side further away, its top coming down to it), swaying; a
    // stretch turning it further and twisting it a little
    let pull = (pull_most / PULL).clamp(0., 1.3);
    let (yaw, tip) = match (sway(fx.now, 6.5, IN_OUT), sway(fx.now, 4.3, IN_OUT)) {
        (Some(a), Some(b)) => (lerp(9., 19., a), lerp(-4., 4., b)),
        _ => (13., 0.),
    };
    let c = pos2(bx + bw * 0.5, mid);
    let lean = if rtl { 1. } else { -1. };
    let m3 = M4::eye(2.4 * bw.max(bh)).about2(pos2(c.x, by + bh)).then(M4::ry(lean * (yaw + 9. * pull)).then(M4::rx(tip)).then(M4::rz(-3. * lean * pull)).about2(c));
    // colours: the mood's brightest, a word dim till it's sung
    let th = s.th;
    let lum = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    let lit_c = if lum(th.b) > lum(th.a) { th.b } else { th.a };
    let dim_c = crate::lyrics::stage::come(fade(lit_c, 0.42)); // (as Customize › Lyrics has the words to come)
    let mut smallest = f32::MAX;
    for q in &put {
        let (g, e) = (&q.g, q.k / fpx(q.k));
        let gt = top / 100. * fpx(q.k);
        let ax = q.kx / q.k;
        // the room each way: no letter stretched past the stage's top or foot
        let (t, b) = (q.y, q.y + h * q.k);
        let most = if (q.anchor - b).abs() < 0.5 { (q.anchor - room.top()) / (b - t).max(1.) } else if (q.anchor - t).abs() < 0.5 { (room.bottom() - q.anchor) / (b - t).max(1.) } else { ((q.anchor - room.top()).min(room.bottom() - q.anchor)) / (0.5 * (b - t)).max(1.) };
        let f = &field[q.row];
        let at_x = |x: f32| -> f32 {
            let m = match f.iter().position(|v| v.0 >= x) {
                None => f.last().map_or(1., |v| v.1),
                Some(0) => f[0].1,
                Some(k) => {
                    let (a, b) = (f[k - 1], f[k]);
                    lerp(a.1, b.1, ((x - a.0) / (b.0 - a.0).max(1e-3)).clamp(0., 1.))
                }
            };
            m.min(most.max(1.))
        };
        let at = |v: Pos2| {
            let x = q.x + v.x * e * ax;
            let y0 = q.y + (v.y - gt) * e;
            m3.at(pos2(x, q.anchor + (y0 - q.anchor) * at_x(x)))
        };
        // (its glyphs cut in narrow strips, so a letter's top slopes as the letters beside it are stretched)
        let gw = g.size().x;
        let step = (0.08 * fpx(q.k)).max(1.);
        let prog = ln.p(q.i);
        let (xa, xb) = (gw * (prog * 1.18 - 0.18), gw * prog * 1.18);
        let mut cuts: Vec<f32> = (1..(gw / step) as usize + 1).map(|k| k as f32 * step).collect();
        let edge = if rtl { [gw - xa, gw - xb] } else { [xa, xb] };
        cuts.extend(edge.iter().filter(|&&x| x > 0. && x < gw));
        let col = |gx: f32| {
            if prog >= 1. {
                return lit_c;
            }
            if prog <= 0. {
                return dim_c;
            }
            let gx = if rtl { gw - gx } else { gx };
            mix(lit_c, dim_c, ((gx - xa) / (xb - xa)).clamp(0., 1.))
        };
        ink.text(g, &at, &col, &cuts);
        if q.row < rows.len() {
            smallest = smallest.min(h * q.k);
        }
    }
    *said = format!("Stretch: {n} words in {} rows{}, its smallest letters {smallest:.0} px", rows.len(), if side { " and one beside" } else { "" });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretch_packs_rows_flush_in_order() {
        // each word in the row its middle falls in: in order, none left out, no empty row
        assert_eq!(split(&[1., 1., 1., 1.], 0., 2), vec![vec![0, 1], vec![2, 3]]);
        assert_eq!(split(&[3., 1.], 0.2, 3).concat(), vec![0, 1]);
        assert_eq!(split(&[1.], 0.2, 1), vec![vec![0]]);
        // a short first word stands beside the rest, the rest in order in rows of the same width
        let w = [3.0, 4.5, 1.8, 4.2];
        let (side, rows, wr) = pack(&[1.8, 3.0, 4.5, 4.2], 0.75, (650., 330.), true);
        assert!(side && rows.concat() == vec![1, 2, 3] && rows.len() >= 2, "{side} {rows:?}");
        let (bw, bh, _) = measure(&[1.8, 3.0, 4.5, 4.2], 0.75, &rows, true);
        assert!(bw * wr <= 650.5 && bh * wr <= 330.5, "fits: {} x {}", bw * wr, bh * wr);
        // not allowed beside: every word in the rows; one word: one row
        let (side, rows, _) = pack(&w, 0.75, (650., 330.), false);
        assert!(!side && rows.concat() == vec![0, 1, 2, 3]);
        assert_eq!(pack(&[2.], 0.75, (650., 330.), true).1, vec![vec![0]]);
        // a long line still fits, in more rows
        let long = [2f32; 16];
        let (_, rows, wr) = pack(&long, 0.75, (400., 700.), false);
        let (bw, bh, _) = measure(&long, 0.75, &rows, false);
        assert!(rows.len() > 2 && bw * wr <= 400.5 && bh * wr <= 700.5);
    }

    #[test]
    fn stretch_rubber_overshoots_and_settles() {
        assert_eq!(spr(0.), 0.);
        let peak = (1..600).map(|ms| spr(ms as f64 / 1000.)).fold(0f32, f32::max);
        assert!((1.25..1.45).contains(&peak), "{peak}");
        assert!((spr(1.2) - 1.).abs() < 0.03);
    }
}
