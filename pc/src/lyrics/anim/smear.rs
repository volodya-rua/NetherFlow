// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Smear: the line sung a few words at a time in the stage's middle — the group's longest word big on a row of its own,
// the words before and after it small above and below —, each word coming in out of a hard motion smear (sideways, or
// up or down) the moment it's sung and sharpening as it lands; while they sit, a letter or two smears for a moment here
// and there; the group smears away sideways just before the next one comes. Warm white, glowing in the mood's colour.
use super::*;
use eframe::egui::Vec2;
use std::ops::Range;
use std::sync::Arc;

/// How long a word takes to land and a row to go (s); how long before the next group the last one is gone.
const IN: f32 = 0.13;
const OUT: f32 = 0.13;
const LEAD: f64 = 0.1;

#[derive(Default)]
pub struct St {
    lines: Lines<()>,
}

pub fn draw(st: &mut St, fx: &Fx, ink: &mut Ink, said: &mut String) {
    st.lines.step(fx, true, OUT as f64 + 0.1);
    let Lines { cur, old } = &st.lines;
    if let Some(o) = old {
        fx.in_room(o.room, |fx| one(fx, ink, o, &mut String::new()));
    }
    if let Some(c) = cur {
        one(fx, ink, c, said);
    }
}

/// The line's words in groups of at most three (as even as they split): a pause of over .6 s ends one, and one of more
/// than 20 letters is cut in two where its halves are most even.
pub fn groups(words: &[String], times: &[(f64, f64)]) -> Vec<Range<usize>> {
    let len = |r: Range<usize>| words[r].iter().map(|w| w.chars().count()).sum::<usize>();
    let mut out = Vec::new();
    let mut a = 0;
    for i in 1..=words.len() {
        let pause = i < words.len() && matches!((times.get(i - 1), times.get(i)), (Some(p), Some(n)) if n.0 - p.1 > 0.6);
        if i == words.len() || pause {
            let (n, mut s) = (i - a, a);
            let g = n.div_ceil(3);
            for k in 0..g {
                let size = n / g + usize::from(k < n % g);
                out.push(s..s + size);
                s += size;
            }
            a = i;
        }
    }
    let mut i = 0;
    while i < out.len() {
        let r = out[i].clone();
        if r.len() > 1 && len(r.clone()) > 20 {
            let m = (r.start + 1..r.end).min_by_key(|&m| len(r.start..m).max(len(m..r.end))).unwrap_or(r.start + 1);
            out[i] = r.start..m;
            out.insert(i + 1, m..r.end);
        } else {
            i += 1;
        }
    }
    out
}

/// A group's rows: its longest word (the later of equals) on a row of its own, the words before it above, those after
/// it below — a break's dots all on one.
pub fn rows(words: &[String], r: Range<usize>, rest: bool) -> (Vec<Range<usize>>, usize) {
    if rest || r.len() < 2 {
        return (vec![r.clone()], usize::MAX);
    }
    let hero = r.clone().fold(r.start, |b, i| if words[i].chars().count() >= words[b].chars().count() { i } else { b });
    let out = [r.start..hero, hero..hero + 1, hero + 1..r.end].into_iter().filter(|x| !x.is_empty()).collect();
    (out, hero)
}

/// The size (px) a group's big word is drawn at: as big as `most`, its rows (each `w` wide and `h` tall per px of it,
/// `gap` between them per px) within `maxw` by `maxh`.
pub fn fit_px(most: f32, rows: &[(f32, f32)], gap: f32, maxw: f32, maxh: f32) -> f32 {
    let w = rows.iter().fold(0f32, |a, r| a.max(r.0));
    let h: f32 = rows.iter().map(|r| r.1).sum::<f32>() + gap * rows.len().saturating_sub(1) as f32;
    most.min(maxw / w.max(1e-3)).min(maxh / h.max(1e-3)).max(4.)
}

/// A word laid out: which, its galley, its top left, its size, its row.
struct Put {
    i: usize,
    g: Arc<Galley>,
    at: Pos2,
    px: f32,
    row: usize,
}

/// A group laid out in the middle of the stage's room (rows right to left in a line that reads so).
fn lay(fx: &Fx, ln: &Ln<()>, r: Range<usize>) -> (Vec<Put>, usize) {
    let (s, words) = (fx.s, &ln.d.words);
    let (rs, hero) = rows(words, r, ln.d.rest);
    let rel = |row: &Range<usize>| if ln.d.rest { 0.5 } else if rs.len() == 1 || row.start == hero && row.len() == 1 { 1. } else { 0.6 };
    let gap = fx.gap();
    // (each word at 100 px: how wide, its ink from its baseline up and down)
    let m: Vec<(f32, f32, f32)> = (0..words.len())
        .map(|i| {
            let g = face(s, &words[i], false, 100.).galley(&s.p);
            let b = baseline(&g);
            (g.size().x / 100., (g.mesh_bounds.top() - b) / 100., (g.mesh_bounds.bottom() - b) / 100.)
        })
        .collect();
    let per: Vec<(f32, f32, f32, f32)> = rs
        .iter()
        .map(|row| {
            let k = rel(row);
            let w = row.clone().map(|i| m[i].0).sum::<f32>() + gap * (row.len() - 1) as f32;
            let (top, bot) = row.clone().fold((0f32, 0f32), |a, i| (a.0.min(m[i].1), a.1.max(m[i].2)));
            (w * k, (bot - top) * k, top * k, k)
        })
        .collect();
    let room = s.room;
    let most = (0.38 * room.width()).min(0.22 * s.win.y).min(240.) * s.ls;
    let rg = 0.14;
    let px = fit_px(most, &per.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(), rg, 0.88 * room.width(), 0.8 * room.height());
    let total = per.iter().map(|p| p.1 * px).sum::<f32>() + rg * px * (per.len() - 1) as f32;
    let rtl = crate::fonts::rtl(&words.concat());
    let mut y = room.center().y - total * 0.5;
    let mut out = Vec::new();
    for (ri, (row, &(w, h, top, k))) in rs.iter().zip(&per).enumerate() {
        let base = y - top * px;
        let mut x = room.center().x - 0.5 * w * px; // (each row centred, as in the video, whatever the lyrics alignment)
        let order: Vec<usize> = if rtl { row.clone().rev().collect() } else { row.clone().collect() };
        for i in order {
            let g = face(s, &words[i], false, px * k).galley(&s.p);
            let at = pos2(x, base - baseline(&g));
            x += g.size().x + gap * px * k;
            out.push(Put { i, g, at, px: px * k, row: ri });
        }
        y += h * px + rg * px;
    }
    (out, rs.len())
}

/// A convex piece of a glyph (each corner where it's drawn and its place in the font's texture) moved `from` along
/// `dir` and smeared on `len` past that: copies all along, each stretched to meet the next, about as bright together as
/// the piece alone. `step`: the most between two copies.
#[allow(clippy::too_many_arguments)]
fn smear(ink: &mut Ink, pts: &[(Pos2, Pos2)], dir: Vec2, from: f32, len: f32, step: f32, c: Color32, own: bool) {
    if pts.len() < 3 || c.a() == 0 {
        return;
    }
    if len < 0.5 {
        let q: Vec<(Pos2, Pos2)> = pts.iter().map(|&(p, uv)| (p + dir * from, uv)).collect();
        ink.piece(&q, c, own);
        return;
    }
    let n = ((len / step.max(0.5)).ceil() as usize).clamp(3, 32);
    let s = len / n as f32;
    let (m0, m1) = pts.iter().fold((f32::MAX, f32::MIN), |a, (p, _)| (a.0.min(p.to_vec2().dot(dir)), a.1.max(p.to_vec2().dot(dir))));
    let ext = (m1 - m0).max(1.);
    let a = fade(c, (2.4 / n as f32).min(1.));
    for j in 0..n {
        let o = from + len * j as f32 / n as f32;
        let q: Vec<(Pos2, Pos2)> = pts.iter().map(|&(p, uv)| (p + dir * (o + s * (p.to_vec2().dot(dir) - m0) / ext), uv)).collect();
        ink.piece(&q, a, own);
    }
}

fn corners(r: Rect) -> [Pos2; 4] {
    [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

/// Numbers for word `i` of a line, the same each time (`k`: which).
fn rnd(seed: u64, i: usize, k: u64) -> Rng {
    Rng::new(seed ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xD1B5_4A32_D192_ED03))
}

fn one(fx: &Fx, ink: &mut Ink, ln: &Ln<()>, said: &mut String) {
    let (th, d) = (fx.s.th, &ln.d);
    if d.words.is_empty() {
        return;
    }
    let gs = groups(&d.words, &d.times);
    let motion = crate::cursor::motion();
    let t = ln.t;
    // (the line after's start: the last group gone a moment before it — or, with none, a while after its last word)
    let next = fx.lines.get(ln.idx + 1).map(|n| n.t).filter(|x| x.is_finite());
    let lit = mix(th.ink, th.a, 0.1);
    let soft = mix(th.ink, th.a, 0.26);
    let k_now = ln.k();
    let mut shown = Vec::new();
    for (gi, r) in gs.iter().enumerate() {
        let first = ln.tt(r.start).0;
        let last = ln.tt(r.end - 1);
        if t < first {
            continue;
        }
        let until = match gs.get(gi + 1) {
            Some(n) => ln.tt(n.start).0 - LEAD,
            None => next.map_or(last.1 + 0.6, |n| n - LEAD).min(last.1 + 2.5),
        }
        .max(last.0 + 0.2 + OUT as f64);
        if motion && t >= until || !motion && t >= until - OUT as f64 {
            continue;
        }
        let (puts, nrows) = lay(fx, ln, r.clone());
        shown.push(puts.iter().map(|p| d.words[p.i].as_str()).collect::<Vec<_>>().join(" "));
        let side = if rnd(ln.seed, r.start, 7).f(0., 1.) < 0.5 { 1. } else { -1. };
        for p in &puts {
            let (t0, _) = ln.tt(p.i);
            if t < t0 {
                continue; // (not sung yet: not there)
            }
            let since = (t - t0) as f32;
            // (as in the video: the rows above go together, top first, and the last row a tenth of a second after them,
            // gone by `until`)
            let lag = if p.row + 1 < nrows { 0.1 + 0.03 * (nrows - 2 - p.row) as f64 } else { 0. };
            let go_at = until - OUT as f64 - lag;
            let mut ko = if motion { ((t - go_at) as f32 / OUT).clamp(0., 1.) } else { 0. };
            if ln.leaving() {
                ko = ko.max(ln.gone_for(fx.now) / OUT - 0.3 * p.row as f32).clamp(0., 1.);
            }
            if ko >= 1. {
                continue;
            }
            let u = if motion { (since / IN).clamp(0., 1.) } else { 1. };
            let bx = p.g.mesh_bounds.translate(p.at.to_vec2());
            // (where it comes in from: sideways mostly, else from above or below — and how far it smears)
            let mut rg = rnd(ln.seed, p.i, 1);
            let pick = rg.f(0., 1.);
            let (dir_in, d_in) = if pick < 0.34 {
                (vec2(1., 0.), 0.9 * bx.width() + 0.3 * p.px)
            } else if pick < 0.64 {
                (vec2(-1., 0.), 0.9 * bx.width() + 0.3 * p.px)
            } else if pick < 0.82 {
                (vec2(0., -1.), 1.3 * bx.height())
            } else {
                (vec2(0., 1.), 1.3 * bx.height())
            };
            let d_out = 0.9 * bx.width() + 0.3 * p.px;
            let (dir, from, len, a) = if ko > 0. {
                (vec2(side, 0.), d_out * 0.3 * ko * ko, d_out * 1.1 * ko, (1. - ko).powf(1.3))
            } else {
                let w = (1. - u) * (1. - u);
                (dir_in, d_in * 0.22 * w, d_in * 0.8 * w, 0.6 + 0.4 * u)
            };
            let col = fade(if p.i == k_now && !ln.leaving() { lit } else { soft }, a);
            // (its glow, stretched over its smear)
            let (m0, m1) = (bx.min.to_vec2().dot(dir).min(bx.max.to_vec2().dot(dir)), bx.min.to_vec2().dot(dir).max(bx.max.to_vec2().dot(dir)));
            let ext = (m1 - m0).max(1.);
            let at = p.at.to_vec2();
            let stretch = |q: Pos2| {
                let q = q + at;
                q + dir * (from + len * ((q.to_vec2().dot(dir) - m0) / ext).clamp(0., 1.))
            };
            ink.bloom(&p.g, &stretch, fade(th.a, a * if len > 1. { 0.7 } else { 1. }), 0.3 * p.px);
            // (sitting: now and then a letter or two smears a moment — more often just after it lands)
            let mut patches: Vec<(Rect, f32)> = Vec::new();
            if motion && ko == 0. && u >= 1. && !d.rest {
                let slot = (since / 0.085).floor() as u64;
                for (k, chance) in [(0u64, if since < 0.4 { 0.85 } else { 0.42 }), (1, if bx.width() > 3. * p.px { 0.3 } else { 0. })] {
                    let mut q = rnd(ln.seed, p.i, 100 + slot * 2 + k);
                    if q.f(0., 1.) >= chance {
                        continue;
                    }
                    let w = (bx.width() * q.f(0.18, 0.5)).min(0.8 * p.px); // (a letter or two, as in the video)
                    let x = bx.left() + (bx.width() - w) * q.f(0., 1.);
                    let (y0, y1) = if q.f(0., 1.) < 0.5 {
                        (bx.top(), bx.bottom())
                    } else {
                        let h = bx.height() * q.f(0.35, 0.7);
                        let y = bx.top() + (bx.height() - h) * q.f(0., 1.);
                        (y, y + h)
                    };
                    patches.push((Rect::from_min_max(pos2(x, y0), pos2(x + w, y1)), p.px * q.f(0.08, 0.2)));
                }
            }
            let step = 0.025 * p.px;
            for (quad, own) in glyph_quads(&p.g, p.at) {
                let mut sharp = vec![quad.to_vec()];
                for &(pr, blur) in &patches {
                    let mut rest = Vec::new();
                    for piece in sharp {
                        let inside = clip(piece.clone(), &corners(pr));
                        if inside.is_empty() {
                            rest.push(piece);
                            continue;
                        }
                        // (sixteen copies: a patch sits a while, so its blur is smooth, never striped)
                        smear(ink, &inside, vec2(1., 0.), -0.5 * blur, blur, blur / 16., fade(col, 0.6), own);
                        // (the rest of it, round the patch: left, right, above, below)
                        let big = Rect::from_min_max(pos2(-1e5, -1e5), pos2(1e5, 1e5));
                        for r in [
                            Rect::from_min_max(big.min, pos2(pr.left(), big.bottom())),
                            Rect::from_min_max(pos2(pr.right(), big.top()), big.max),
                            Rect::from_min_max(pos2(pr.left(), big.top()), pos2(pr.right(), pr.top())),
                            Rect::from_min_max(pos2(pr.left(), pr.bottom()), pos2(pr.right(), big.bottom())),
                        ] {
                            let c = clip(piece.clone(), &corners(r));
                            if !c.is_empty() {
                                rest.push(c);
                            }
                        }
                    }
                    sharp = rest;
                }
                for piece in sharp {
                    smear(ink, &piece, dir, from, len, step, col, own);
                }
            }
        }
    }
    *said = format!("{} groups | {}", gs.len(), shown.join(" / "));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<String> {
        s.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn smear_groups_rows_and_size() {
        // (three at most, as even as they split; a pause ends a group; too many letters cut where it's most even)
        let t = |n: usize| (0..n).map(|i| (i as f64 * 0.3, i as f64 * 0.3 + 0.25)).collect::<Vec<_>>();
        assert_eq!(groups(&w("you don't know what you did"), &t(6)), vec![0..3, 3..6]);
        assert_eq!(groups(&w("a b c d"), &t(4)), vec![0..2, 2..4]);
        assert_eq!(groups(&w("a b c d e f g"), &t(7)), vec![0..3, 3..5, 5..7]);
        let mut tp = t(4);
        tp[2] = (2.0, 2.2);
        tp[3] = (2.3, 2.5);
        assert_eq!(groups(&w("your body light weight"), &tp), vec![0..2, 2..4]);
        assert_eq!(groups(&w("your body lightweight"), &t(3)), vec![0..3]);
        assert_eq!(groups(&w("incomprehensibilities extraordinarily"), &t(2)), vec![0..1, 1..2]);
        assert!(groups(&[], &[]).is_empty());
        // (the longest word alone and big, the rest above and below it; equals: the later)
        let x = w("you don't know");
        assert_eq!(rows(&x, 0..3, false), (vec![0..1, 1..2, 2..3], 1));
        let x = w("did to me");
        assert_eq!(rows(&x, 0..3, false), (vec![0..1, 1..3], 0));
        let x = w("your body");
        assert_eq!(rows(&x, 0..2, false), (vec![0..1, 1..2], 1));
        assert_eq!(rows(&x, 0..2, true).0, vec![0..2]);
        assert_eq!(rows(&x, 1..2, false).0, vec![1..2]);
        // (as big as it may be, unless its widest row or all its rows together want it smaller)
        assert_eq!(fit_px(200., &[(1., 0.7)], 0.14, 1000., 1000.), 200.);
        assert_eq!(fit_px(200., &[(4., 0.7), (2., 0.4)], 0.14, 400., 1000.), 100.);
        assert!((fit_px(200., &[(1., 0.7), (1., 0.7)], 0.1, 1000., 150.) - 100.).abs() < 1e-3);
    }
}
