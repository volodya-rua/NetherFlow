// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Echo: the line sung one word at a time, big, in tall heavy capitals with a worn print in them — each word in the other
// of the mood's two colours. A line's words each alone at their place across the stage (March), or each in the middle
// (Centre: the longest one growing with a huge faint copy of it behind, cut off by the stage's edges, and the word after
// it written in a thin script between that word's two halves as it splits), or the line built word by word, small, in
// a round face (Build). A word held long lights letter by letter; a break ends in a heart that grows from a dot into
// the camera in rings of the mood's colours.
use super::*;
use crate::ui::Th;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{FontId, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct St {
    lines: Lines<X>,
}

/// Each glyph's specks of a worn print: pieces of the glyph, in its galley's own space (specks()).
type Specks = Vec<Vec<Vec<(Pos2, Pos2)>>>;

/// A line's own: its words' specks, by word (and for the split its half), with the galley they were made for.
#[derive(Default)]
pub struct X {
    specks: HashMap<(usize, u8), (Arc<Galley>, Specks)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    March,
    Centre,
    Build,
}

/// How a line is drawn: one word alone in the middle; else, line by line, at its places, in the middle, built.
fn mode(idx: usize, n: usize) -> Mode {
    if n <= 1 {
        return Mode::Centre;
    }
    [Mode::March, Mode::Centre, Mode::Build][idx % 3]
}

pub fn draw(st: &mut St, fx: &Fx, ink: &mut Ink, said: &mut String) {
    st.lines.step(fx, false, 0.);
    if let Some(ln) = &mut st.lines.cur {
        line(fx, ink, ln, said);
    }
}

// Some words laid out in one of the app's pairs' big face (Poster: Anton, tall and heavy; Waltz: Corinthia, a thin
// script; Bubble: Bagel Fat One, round), in capitals but for the script — every other script in its own face.
fn gal(s: &Stage, w: &str, pair: &str, px: f32) -> Arc<Galley> {
    let w = if pair == "Waltz" || crate::lyrics::stage::lk().caps == Some(false) { w.to_string() } else { w.to_uppercase() }; // (Lyrics capitals: Never — as written)
    let fam = crate::fonts::family_k(crate::fonts::pair_k(pair), 0, &w);
    s.p.ctx().fonts_mut(|f| f.layout_job(LayoutJob::single_section(w, TextFormat { font_id: FontId::new(px.max(1.), fam), color: Color32::WHITE, ..Default::default() })))
}

// The size to lay a word out at for `px` (`g100`: it at 100, `ppp` pixels a point): no bigger than the text renderer
// draws a letter (1024 px wide or tall — past it, the letter isn't drawn at all); the rest scaled up.
fn fit_px(ppp: f32, g100: &Galley, px: f32) -> f32 {
    let side = glyph_quads(g100, Pos2::ZERO).iter().map(|(q, _)| (q[2].0 - q[0].0).max_elem()).fold(1e-3, f32::max);
    px.min(100. * 1000. / (ppp * side))
}

// eased out, 0…1 over `dur` seconds from `t0` (less motion: there at once)
fn out(t: f64, t0: f64, dur: f32) -> f32 {
    if !crate::cursor::motion() {
        return (t >= t0) as u8 as f32;
    }
    ez([0.16, 1., 0.3, 1.], ((t - t0) as f32 / dur).clamp(0., 1.))
}

/// Word i's colour: the mood's two in turn (the line's place counted on, so the next line carries on the swap).
fn color(th: Th, idx: usize, i: usize) -> Color32 {
    if (idx + i) % 2 == 0 { th.ink } else { th.a }
}

fn line(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let n = ln.d.words.len();
    if n == 0 {
        return;
    }
    if ln.d.rest {
        let (a, b) = (ln.tt(0).0, ln.tt(n - 1).1);
        let d = (b - a).min(2.2);
        if d >= 1. && crate::cursor::motion() {
            let u = ((ln.t - (b - d)) / d) as f32;
            if (0. ..=1.).contains(&u) {
                heart(ink, s, u);
            }
        }
        *said = "Echo: a break".into();
        return;
    }
    let m = mode(ln.idx, n);
    if m == Mode::Build {
        build(fx, ink, ln, said);
        return;
    }
    let Some(i) = ln.sung() else {
        *said = format!("Echo: {m:?}, {n} words, none sung yet");
        return;
    };
    let (t0, t1) = ln.tt(i);
    let shown = 1.; // (each word stays till the next one comes, the last till the line goes)
    let r = s.room;
    let mo = crate::cursor::motion();
    let longest = (0..n).fold(0, |b, j| if ln.d.words[j].chars().count() > ln.d.words[b].chars().count() { j } else { b });
    let c = color(th, ln.idx, i);
    let paper = fade(mix(th.bg, Color32::BLACK, 0.25), 0.92);
    let seed = ln.seed ^ (i as u64 + 7).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let w = &ln.d.words[i];
    let g100 = gal(s, w, "Poster", 100.);
    let b100 = g100.mesh_bounds;
    if !b100.is_positive() {
        return;
    }
    // (the word after the longest, short: written small in a script between the longest's two halves as it splits)
    if m == Mode::Centre && i == longest + 1 && w.chars().count() <= 7 && n > 1 {
        let gl = gal(s, &ln.d.words[longest], "Poster", 100.);
        let bl = gl.mesh_bounds;
        if bl.is_positive() {
            let px = 100. * (0.38 * r.height() * s.ls / bl.height()).min(0.86 * r.width() / bl.width());
            let gpx = fit_px(s.p.ctx().pixels_per_point(), &gl, px);
            let f = px / gpx;
            let g = gal(s, &ln.d.words[longest], "Poster", gpx);
            let b = g.mesh_bounds;
            let open = out(ln.t, t0, 0.32);
            let gap = b.height() * f * (0.62 * open + if mo { 0.12 * ((ln.t - t0) as f32).min(3.) } else { 0. });
            let cut = b.top() + 0.58 * b.height();
            let cy = r.center().y;
            let o = |q: Pos2, dy: f32| pos2(r.center().x, cy + dy) + (q - b.center()) * f;
            let top = [pos2(-1e5, -1e5), pos2(1e5, -1e5), pos2(1e5, cut), pos2(-1e5, cut)];
            let bot = [pos2(-1e5, cut), pos2(1e5, cut), pos2(1e5, 1e5), pos2(-1e5, 1e5)];
            let a = fade(c, shown);
            let sd = ln.seed ^ (longest as u64 + 7).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            worn(ink, &g, Some(&top[..]), &|q| o(q, -0.5 * gap), &|_| a, fade(paper, shown), kept(&mut ln.x, (longest, 1), &g, Some(&top[..]), sd));
            worn(ink, &g, Some(&bot[..]), &|q| o(q, 0.5 * gap), &|_| a, fade(paper, shown), kept(&mut ln.x, (longest, 2), &g, Some(&bot[..]), sd));
            // (the script word, in the gap's middle: as tall as the gap lets it, its letters drawn in)
            let sg = gal(s, w, "Waltz", 100.);
            let sb = sg.mesh_bounds;
            if sb.is_positive() {
                let spx = 100. * (0.62 * b.height() * f * 0.8 / sb.height()).min(0.7 * b.width() * f / sb.width());
                let sg = gal(s, w, "Waltz", spx);
                let sb = sg.mesh_bounds;
                let sc = pos2(r.center().x, cy - 0.5 * b.height() * f + 0.58 * b.height() * f);
                let x0 = sb.left() + (sb.width() * out(ln.t, t0, 0.45)).max(0.);
                ink.text(&sg, &|q| sc + (q - sb.center()), &|x| if x <= x0 { a } else { Color32::TRANSPARENT }, &[x0]);
            }
            *said = format!("Echo: Centre, word {} of {n} in a script in the split, {px:.0} px", i + 1);
            return;
        }
    }
    // (its size: its capitals' height a share of the stage's, as wide as the stage lets it)
    let (kh, kw) = if m == Mode::March { (0.3, 0.9) } else { (0.46, 0.86) };
    let px = 100. * (kh * r.height() * s.ls / b100.height()).min(kw * r.width() / b100.width());
    let gpx = fit_px(s.p.ctx().pixels_per_point(), &g100, px);
    let g = gal(s, w, "Poster", gpx);
    let b = g.mesh_bounds;
    let echo = m == Mode::Centre && i == longest && w.chars().count() >= 3;
    let u = out(ln.t, t0, 0.6);
    // (the longest grows a half again as it's sung; the others a little, coming in — and all of it the rest of the way
    // to px if laid out smaller)
    let k = px / gpx * if echo { 0.68 + 0.32 * u } else if m == Mode::Centre { 0.92 + 0.08 * u } else { 1. };
    let fade_in = if echo || m == Mode::March { 1. } else { out(ln.t, t0, 0.2) };
    let at_x = if m == Mode::March {
        let ws: Vec<f32> = (0..n).map(|j| gal(s, &ln.d.words[j], "Poster", 100.).mesh_bounds.width().max(0.) * px / 100.).collect();
        let xs = march(&ws, 0.18 * px, r.width() * 0.92);
        let x = if crate::fonts::rtl(&ln.d.words.concat()) { r.width() * 0.92 - xs[i] } else { xs[i] };
        r.left() + 0.04 * r.width() + x
    } else {
        r.center().x // (Centre: in the middle, whatever the alignment — the look's own)
    };
    let ctr = pos2(at_x, r.center().y);
    let a = shown * fade_in;
    if echo {
        // (cut off by the stage's edges, as by the video's frame: the stage's corners in the galley's own space)
        let e = k * (1.28 + 0.25 * u);
        let keep = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|p| b.center() + (p - ctr) / e);
        worn(ink, &g, Some(&keep[..]), &|q| ctr + (q - b.center()) * e, &|_| fade(c, 0.24 * a), Color32::TRANSPARENT, &[]);
    }
    // (held long: its letters dim, the one being sung lit — running across them)
    let held = t1 - t0 >= 0.9;
    let glyphs = g.rows.iter().map(|r| r.glyphs.len()).sum::<usize>().max(1);
    let lit = ((ln.p(i) * glyphs as f32) as usize).min(glyphs - 1);
    let col = |j: usize| if held && j != lit { fade(c, 0.4 * a) } else { fade(c, a) };
    worn(ink, &g, None, &|q| ctr + (q - b.center()) * k, &col, fade(paper, a), kept(&mut ln.x, (i, 0), &g, None, seed));
    // (the longest: a dashed cut across it a moment, as a print slips)
    if echo && mo {
        let e = (ln.t - t0) as f32;
        if (0.15..0.55).contains(&e) {
            let y = ctr.y + b.height() * k * if ((e / 0.12) as i32) % 2 == 0 { 0.14 } else { -0.2 };
            let (x0, x1) = ((ctr.x - 0.55 * b.width() * k).max(r.left()), (ctr.x + 0.62 * b.width() * k).min(r.right()));
            let (dash, step) = (0.09 * px, 0.14 * px);
            let mut x = x0 + (e * 3. * px) % step;
            while x < x1 {
                ink.line(pos2(x, y), pos2((x + dash).min(x1), y), 0.022 * px, fade(c, 0.5 * a), fade(c, 0.5 * a));
                x += step;
            }
        }
    }
    *said = format!("Echo: {m:?}, word {} of {n}{}{}, {px:.0} px", i + 1, if echo { ", its echo" } else { "" }, if held { ", lit letter by letter" } else { "" });
}

/// Build: the line in the round face, in rows centred whatever Settings › Lyrics alignment says (as the video's), each
/// word coming in faint as it's sung and filling in; the line fading back once sung.
fn build(fx: &Fx, ink: &mut Ink, ln: &mut Ln<X>, said: &mut String) {
    let (s, th) = (fx.s, fx.s.th);
    let r = s.room;
    let n = ln.d.words.len();
    let w100: Vec<f32> = ln.d.words.iter().map(|w| gal(s, w, "Bubble", 100.).size().x).collect();
    let h100 = gal(s, "A", "Bubble", 100.).size().y.max(1.);
    let (maxw, gap) = (0.84 * r.width(), 0.28);
    let widest = w100.iter().fold(1f32, |a, b| a.max(*b));
    let mut px = (100. * 0.24 * r.height() * s.ls / h100).min(100. * maxw / widest);
    // (at most three rows, and the rows within the stage's height whatever Settings › Lyrics size says)
    while px > 12. && rows(&w100, px, gap, maxw).len().max(1) as f32 * h100 * px / 100. > (3. * h100 * px / 100.).min(0.9 * r.height()) {
        px *= 0.92;
    }
    let rs = rows(&w100, px, gap, maxw);
    let lh = h100 * px / 100.;
    let top = r.center().y - 0.5 * lh * rs.len() as f32;
    let rtl = crate::fonts::rtl(&ln.d.words.concat());
    let c = color(th, ln.idx, 1);
    let paper = fade(mix(th.bg, Color32::BLACK, 0.25), 0.92);
    let end = ln.tt(n - 1).1;
    let back = 1. - 0.45 * out(ln.t, end + 0.2, 0.3);
    for (row, &(from, to, rw)) in rs.iter().enumerate() {
        let mut x = r.left() + 0.08 * r.width() + (maxw - rw) * 0.5;
        for k in from..to {
            let i = if rtl { from + to - 1 - k } else { k };
            let t0 = ln.tt(i).0;
            if ln.t >= t0 {
                let a = (0.42 + 0.58 * out(ln.t, t0 + 0.08, 0.2)) * back;
                let g = gal(s, &ln.d.words[i], "Bubble", px);
                let o = pos2(x, top + row as f32 * lh);
                let seed = ln.seed ^ (i as u64 + 7).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                worn(ink, &g, None, &|q| o + q.to_vec2(), &|_| fade(c, a), fade(paper, a), kept(&mut ln.x, (i, 0), &g, None, seed));
            }
            x += w100[i] * px / 100. + gap * px;
        }
    }
    *said = format!("Echo: Build, {n} words in {} rows, {px:.0} px", rs.len());
}

/// Words `w` wide (each, at the size drawn) in rows at most `max` wide, `gap` between them: each row's first word, past
/// its last, and how wide it is.
fn rows(w100: &[f32], px: f32, gap: f32, max: f32) -> Vec<(usize, usize, f32)> {
    let mut out: Vec<(usize, usize, f32)> = Vec::new();
    for (i, w) in w100.iter().map(|x| x * px / 100.).enumerate() {
        match out.last_mut() {
            Some(r) if r.2 + gap * px + w <= max => {
                r.1 = i + 1;
                r.2 += gap * px + w;
            }
            _ => out.push((i, i + 1, w)),
        }
    }
    out
}

/// March: each word's middle at its place in the line, the line stretched to the stage (`w` wide): the first word at
/// its left edge, the last at its right, each kept whole on it.
fn march(ws: &[f32], gap: f32, w: f32) -> Vec<f32> {
    let total: f32 = ws.iter().sum::<f32>() + gap * ws.len().saturating_sub(1) as f32;
    let mut before = 0.;
    ws.iter()
        .map(|&wi| {
            let f = if total - wi > 0. { (before / (total - wi)).clamp(0., 1.) } else { 0.5 };
            before += wi + gap;
            let x = (w - wi).max(0.) * f + 0.5 * wi;
            x.clamp(0.5 * wi.min(w), w - 0.5 * wi.min(w))
        })
        .collect()
}

/// Galley `g`'s glyphs (cut to `keep`, a convex part of it, in its own space), each point through `at`, glyph j in
/// `col(j)` — with a worn print: `specks` (specks()'s for this galley and keep) over each in `paper`.
fn worn(ink: &mut Ink, g: &Galley, keep: Option<&[Pos2]>, at: &dyn Fn(Pos2) -> Pos2, col: &dyn Fn(usize) -> Color32, paper: Color32, specks: &[Vec<Vec<(Pos2, Pos2)>>]) {
    let mut pts = Vec::new();
    let mut put = |ink: &mut Ink, p: &[(Pos2, Pos2)], c: Color32, own: bool| {
        pts.clear();
        pts.extend(p.iter().map(|&(a, uv)| (at(a), uv)));
        ink.piece(&pts, c, own);
    };
    for (j, (q, own)) in glyph_quads(g, Pos2::ZERO).into_iter().enumerate() {
        let c = col(j);
        if c.a() == 0 {
            continue;
        }
        let mut poly = q.to_vec();
        if let Some(k) = keep {
            poly = clip(poly, k);
            if poly.len() < 3 {
                continue;
            }
        }
        put(ink, &poly, c, own);
        if own || paper.a() == 0 {
            continue;
        }
        let pa = fade(paper, c.a() as f32 / 255.);
        for chip in specks.get(j).into_iter().flatten() {
            put(ink, chip, pa, false);
        }
    }
}

/// Each glyph's specks (cut to `keep` first): most of them tiny, a few larger and drawn out — each a small rounded
/// six-sided piece of the glyph itself, so only on its ink.
fn specks(g: &Galley, keep: Option<&[Pos2]>, seed: u64) -> Specks {
    let em = g.size().y;
    glyph_quads(g, Pos2::ZERO)
        .into_iter()
        .enumerate()
        .map(|(j, (q, own))| {
            let poly = if let Some(k) = keep { clip(q.to_vec(), k) } else { q.to_vec() };
            if own || poly.len() < 3 {
                return Vec::new();
            }
            let mut r = Rng::new(seed ^ (j as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
            let (lo, hi) = (q[0].0, q[2].0);
            (0..34)
                .filter_map(|_| {
                    let x = r.f(0., 1.);
                    let rad = em * (0.0025 + 0.011 * x * x * x);
                    let (cx, cy, a0, long) = (r.f(lo.x, hi.x), r.f(lo.y, hi.y), r.f(0., TAU), r.f(1., 2.2));
                    let tri: Vec<Pos2> = (0..6)
                        .map(|k| {
                            let a = k as f32 * TAU / 6.;
                            let d = rad * r.f(0.85, 1.);
                            let v = vec2(a.cos() * d * long, a.sin() * d);
                            pos2(cx + v.x * a0.cos() - v.y * a0.sin(), cy + v.x * a0.sin() + v.y * a0.cos())
                        })
                        .collect();
                    Some(clip(poly.clone(), &tri)).filter(|chip| chip.len() >= 3)
                })
                .collect()
        })
        .collect()
}

/// Word `key`'s specks for galley `g`: made the first time it's drawn and kept while it's drawn from that galley (a new
/// one — another size, the font's texture made again — makes them again).
fn kept<'a>(x: &'a mut X, key: (usize, u8), g: &Arc<Galley>, keep: Option<&[Pos2]>, seed: u64) -> &'a Specks {
    let e = x.specks.entry(key).or_insert_with(|| (g.clone(), specks(g, keep, seed)));
    if !Arc::ptr_eq(&e.0, g) {
        *e = (g.clone(), specks(g, keep, seed));
    }
    &e.1
}

/// The heart's outline at t (0…TAU), its box's middle at 0, 32 across, y down.
fn heart_xy(t: f32) -> Vec2 {
    let s = t.sin();
    vec2(16. * s * s * s, -(13. * t.cos() - 5. * (2. * t).cos() - 2. * (3. * t).cos() - (4. * t).cos()) - 2.5)
}

/// A break's end (u 0…1): a heart from a dot into the camera, in rings from the mood's light to its deep, till its
/// deepest fills the stage and fades as it passes.
fn heart(ink: &mut Ink, s: &Stage, u: f32) {
    let (r, th) = (s.room, s.th);
    let c = r.center();
    let z = r.size().length() * 2.2 / (0.4 * 32.) * (7.5 * (u - 1.)).exp();
    let a = (u / 0.04).min(1.) * (1. - ((u - 0.72) / 0.28).clamp(0., 1.));
    let (light, deep) = (mix(th.a, th.ink, 0.35), mix(th.a, Color32::BLACK, 0.62));
    let outline: Vec<Vec2> = (0..72).map(|j| heart_xy(j as f32 / 72. * TAU)).collect();
    for b in 0..6 {
        let k = 1. - b as f32 * 0.12;
        let col = fade(mix(light, deep, b as f32 / 5.), a);
        let pts: Vec<(Pos2, Color32)> = outline.iter().map(|v| (c + *v * z * k, col)).collect();
        ink.fan((c, col), &pts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_lines_fit_and_march_across() {
        // (rows: none wider than allowed unless one word alone is; every word once, in order)
        let rs = rows(&[100., 50., 80., 120., 30.], 100., 0.3, 300.);
        assert_eq!(rs.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), vec![(0, 3), (3, 5)]);
        assert!(rs.iter().all(|r| r.2 <= 300.) && rows(&[500.], 100., 0.3, 300.) == vec![(0, 1, 500.)]);
        // (march: first word at the left edge, last at the right, in order, each whole on the stage)
        let ws = [200., 150., 200., 50.];
        let xs = march(&ws, 30., 1000.);
        assert_eq!((xs[0], xs[3]), (100., 975.));
        assert!(xs.windows(2).all(|p| p[0] < p[1]));
        assert!(xs.iter().zip(ws).all(|(x, w)| x - w / 2. >= 0. && x + w / 2. <= 1000.));
        // (one word wider than the stage: in its middle)
        assert_eq!(march(&[1500.], 30., 1000.), vec![500.]);
        // (the modes: one word alone in the middle; lines take turns)
        assert_eq!((mode(4, 1), mode(0, 3), mode(1, 3), mode(2, 3), mode(3, 3)), (Mode::Centre, Mode::March, Mode::Centre, Mode::Build, Mode::March));
        // (the heart closes: its outline starts where it ends, its box's middle at 0)
        let (a, b) = (heart_xy(0.), heart_xy(TAU));
        assert!((a - b).length() < 1e-3);
        let ys: Vec<f32> = (0..360).map(|j| heart_xy(j as f32 / 360. * TAU).y).collect();
        let (lo, hi) = (ys.iter().fold(f32::MAX, |a, b| a.min(*b)), ys.iter().fold(f32::MIN, |a, b| a.max(*b)));
        assert!((lo + hi).abs() < 1.5, "{lo} {hi}");
    }

    #[test]
    fn echo_big_words_drawn_and_specks_kept() {
        let ctx = eframe::egui::Context::default();
        let _ = ctx.run_pass(eframe::egui::RawInput::default(), |ctx| {
            let lay = |px: f32| ctx.fonts_mut(|f| f.layout_job(LayoutJob::single_section("AGAIN".into(), TextFormat { font_id: FontId::proportional(px), ..Default::default() })));
            // (laid out past the text renderer's 1024 px letters a word isn't drawn; at fit_px all of it is; smaller, as asked)
            let g100 = lay(100.);
            assert!(glyph_quads(&lay(3000.), Pos2::ZERO).len() < 5);
            let quads = glyph_quads(&lay(fit_px(1., &g100, 3000.)), Pos2::ZERO);
            assert!(quads.len() == 5 && quads.iter().all(|(q, _)| (q[2].0 - q[0].0).max_elem() <= 1024.));
            assert_eq!(fit_px(1., &g100, 300.), 300.);
            // (specks: made once for a galley, the same as made afresh; another galley makes them again, in the same place)
            let (mut x, g, g2) = (X::default(), lay(200.), lay(250.));
            let made = kept(&mut x, (0, 0), &g, None, 7).as_ptr();
            assert!(kept(&mut x, (0, 0), &g, None, 7).as_ptr() == made && *kept(&mut x, (0, 0), &g, None, 7) == specks(&g, None, 7));
            assert!(specks(&g, None, 7).iter().all(|v| !v.is_empty()));
            assert!(*kept(&mut x, (0, 0), &g2, None, 7) == specks(&g2, None, 7) && x.specks.len() == 1);
            // (the same picture as when the specks were made afresh for each glyph each frame, whole or cut)
            let cut = [pos2(-1e5, -1e5), pos2(1e5, -1e5), pos2(1e5, 90.), pos2(-1e5, 90.)];
            for keep in [None, Some(&cut[..])] {
                let at = |q: Pos2| pos2(30., 40.) + (q - Pos2::ZERO) * 1.7;
                let col = |j: usize| if j == 2 { Color32::TRANSPARENT } else { fade(Color32::RED, 0.3 + 0.1 * j as f32) };
                let (mut was, mut now) = (Ink::default(), Ink::default());
                afresh(&mut was, &g, keep, &at, &col, Color32::BLUE, 7);
                worn(&mut now, &g, keep, &at, &col, Color32::BLUE, &specks(&g, keep, 7));
                assert!(was.m.vertices.len() > 200 && was.m.vertices == now.m.vertices && was.m.indices == now.m.indices);
            }
        });
    }

    // (worn() as it was: each glyph's specks made afresh as it's drawn)
    fn afresh(ink: &mut Ink, g: &Galley, keep: Option<&[Pos2]>, at: &dyn Fn(Pos2) -> Pos2, col: &dyn Fn(usize) -> Color32, paper: Color32, seed: u64) {
        let em = g.size().y;
        for (j, (q, own)) in glyph_quads(g, Pos2::ZERO).into_iter().enumerate() {
            let c = col(j);
            if c.a() == 0 {
                continue;
            }
            let mut poly = q.to_vec();
            if let Some(k) = keep {
                poly = clip(poly, k);
                if poly.len() < 3 {
                    continue;
                }
            }
            let tr = |p: &[(Pos2, Pos2)]| p.iter().map(|&(a, uv)| (at(a), uv)).collect::<Vec<_>>();
            ink.piece(&tr(&poly), c, own);
            if own || paper.a() == 0 {
                continue;
            }
            let mut r = Rng::new(seed ^ (j as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
            let (lo, hi) = (q[0].0, q[2].0);
            let pa = fade(paper, c.a() as f32 / 255.);
            for _ in 0..34 {
                let x = r.f(0., 1.);
                let rad = em * (0.0025 + 0.011 * x * x * x);
                let (cx, cy, a0, long) = (r.f(lo.x, hi.x), r.f(lo.y, hi.y), r.f(0., TAU), r.f(1., 2.2));
                let tri: Vec<Pos2> = (0..6)
                    .map(|k| {
                        let a = k as f32 * TAU / 6.;
                        let d = rad * r.f(0.85, 1.);
                        let v = vec2(a.cos() * d * long, a.sin() * d);
                        pos2(cx + v.x * a0.cos() - v.y * a0.sin(), cy + v.x * a0.sin() + v.y * a0.cos())
                    })
                    .collect();
                let chip = clip(poly.clone(), &tri);
                if chip.len() >= 3 {
                    ink.piece(&tr(&chip), pa, false);
                }
            }
        }
    }
}
