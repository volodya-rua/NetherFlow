// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Lyrics animation's Glitch (the user's video, 22 Dec): a few words at a time in the stage's middle — a small row, one
// big word, a small row — in the line's poster capitals, glowing in the mood's colour. Each word comes as it's sung
// through a digital glitch: cut in thin strips, then its slices thrown sideways; the big word smeared in sideways,
// leaning, growing to its size. The group drifts slowly while it's up, a slice jumping now and then, and goes in a
// glitch cut (thrown off, smeared, falling apart) just before the next comes — broken bars and blocks of fine lines
// flickering round it at each cut. The glitches change at the video's 30 frames a second. Less motion: the words just
// come and go.
use super::*;
use std::f32::consts::PI;

const IN: f64 = 0.1; // (a word's way in: the video's three frames)
const BIG_IN: f64 = 0.2; // (the big word growing to its size)
const OUT: f64 = 0.17; // (a group's way out: five frames)
const EARLY: f64 = 0.13; // (a group begins to go that long before the next one comes)
const FPS: f64 = 30.;

#[derive(Default)]
pub struct St {
    lines: Lines<()>,
}

pub fn draw(st: &mut St, fx: &Fx, ink: &mut Ink, said: &mut String) {
    st.lines.step(fx, true, OUT + 0.15);
    // (every glow under every letter)
    let (mut glow, mut top) = (Ink::default(), Ink::default());
    if let Some(o) = &st.lines.old {
        fx.in_room(o.room, |fx| one(fx, &mut glow, &mut top, o, &mut String::new()));
    }
    if let Some(c) = &st.lines.cur {
        one(fx, &mut glow, &mut top, c, said);
    }
    ink.add(glow);
    ink.add(top);
}

/// A line's words in the video's groups: as even as can be, at most five a group — where a pause or a comma is a word
/// away from a cut, the cut moves there.
pub fn groups(words: &[String], times: &[(f64, f64)]) -> Vec<(usize, usize)> {
    let n = words.len();
    let k = n.div_ceil(5).max(1);
    let tt = |i: usize| times.get(i).copied().unwrap_or((0., 0.));
    let mut cuts = vec![0];
    for g in 1..k {
        let (even, last) = (g * n / k, *cuts.last().unwrap_or(&0));
        let score = |c: usize| (tt(c).0 - tt(c - 1).1).max(0.) + if words[c - 1].ends_with([',', '.', '!', '?', ';', ':', '،', '、', '，']) { 0.3 } else { 0. } - 0.01 * c.abs_diff(even) as f64;
        let c = [even.saturating_sub(1), even, even + 1].into_iter().filter(|&c| c > last && c < n).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(even);
        cuts.push(c.max(last));
    }
    cuts.push(n);
    cuts.windows(2).filter(|w| w[1] > w[0]).map(|w| (w[0], w[1])).collect()
}

/// A group's big word: the one the phrase lands on — its letters, and two more for each second it's held (three at
/// most); on a tie, the later.
pub fn big(words: &[String], times: &[(f64, f64)], (a, b): (usize, usize)) -> usize {
    let score = |i: usize| words[i].chars().filter(|c| c.is_alphanumeric()).count() as f64 + 2. * times.get(i).map_or(0., |t| (t.1 - t.0).clamp(0., 1.5));
    (a..b).fold(a, |best, i| if score(i) >= score(best) { i } else { best })
}

/// Rows' tops, by their capitals' heights (an empty row, 0: no room and no gap for it), the whole centred on `cy`.
pub fn stack(caps: &[f32], gap: f32, cy: f32) -> Vec<f32> {
    let used = caps.iter().filter(|&&c| c > 0.).count();
    let h = caps.iter().sum::<f32>() + gap * used.saturating_sub(1) as f32;
    let mut y = cy - 0.5 * h;
    caps.iter()
        .map(|&c| {
            let top = y;
            if c > 0. {
                y += c + gap;
            }
            top
        })
        .collect()
}

/// A band of the group thrown sideways (`dx`) for a frame, from `y0` to `y1`, seen at `al`.
#[derive(Clone, Copy)]
struct Band {
    y0: f32,
    y1: f32,
    dx: f32,
    al: f32,
}

fn one(fx: &Fx, glow: &mut Ink, ink: &mut Ink, ln: &Ln<()>, said: &mut String) {
    let (s, d, th) = (fx.s, &ln.d, fx.s.th);
    let moving = crate::cursor::motion();
    // (the song's clock — a leaving line's carried on by the app's, from when it began to go)
    let t = ln.t + ln.gone_for(fx.now) as f64;
    let next = fx.lines.get(ln.idx + 1).map_or(f64::INFINITY, |l| l.t);
    let tt = |i: usize| d.times.get(i).copied().unwrap_or((f64::INFINITY, f64::INFINITY));
    let gs = groups(&d.words, &d.times);
    // (the big word as big as the video's — a sixth of the window's height, a phone's a little less —, the small rows
    // .37 of it; each row smaller where it wouldn't fit across)
    let base = most(s, 0.17, 190., 0.13, 130.);
    let cap_k = (txt("H", 100., Fam::Lyr(0), th.ink).galley(&s.p).mesh_bounds.height() / 100.).clamp(0.4, 1.1);
    let (gap, rtl) = (fx.gap(), crate::fonts::rtl(&d.words.concat()));
    let (left, avail) = (s.room.left() + 0.04 * s.room.width(), 0.92 * s.room.width());
    let cy = s.room.center().y;
    let lit = mix(th.a, Color32::WHITE, 0.3);
    let width = |r: &[usize], px: f32| r.iter().map(|&i| face(s, &d.words[i], false, px).width(&s.p)).sum::<f32>() + gap * px * r.len().saturating_sub(1) as f32;
    let fits = |r: &[usize], px: f32| if r.is_empty() { px } else { px.min(avail * px / width(r, px).max(1e-3)) };
    let mut up = 0;
    for (gi, &(a, b)) in gs.iter().enumerate() {
        let start = tt(a).0;
        if t < start {
            break;
        }
        let te = (if gi + 1 < gs.len() { tt(gs[gi + 1].0).0 } else { next } - EARLY).min(tt(b - 1).1 + 2.5).max(tt(b - 1).0 + 0.12);
        let te = if ln.leaving() { te.min(ln.t) } else { te }; // (left by a seek or a tap: its cut out begins at once)
        let end = te + if moving { OUT } else { EARLY };
        if t >= end {
            continue;
        }
        let bi = (!d.rest).then(|| big(&d.words, &d.times, (a, b)));
        let rows: [Vec<usize>; 3] = match bi {
            Some(k) => [(a..k).collect(), vec![k], (k + 1..b).collect()],
            None => [(a..b).collect(), Vec::new(), Vec::new()],
        };
        let pxs = [fits(&rows[0], 0.37 * base), fits(&rows[1], base), fits(&rows[2], 0.37 * base)];
        let on: Vec<Vec<usize>> = rows.iter().map(|r| r.iter().copied().filter(|&i| tt(i).0 <= t).collect()).collect();
        let caps: Vec<f32> = (0..3).map(|r| if on[r].is_empty() { 0. } else { cap_k * pxs[r] }).collect();
        let tops = stack(&caps, 0.09 * cap_k * base, cy);
        let (y_top, y_bot) = (0..3).filter(|&r| caps[r] > 0.).fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), r| (lo.min(tops[r]), hi.max(tops[r] + caps[r])));
        let cap = cap_k * base;
        // (the group's own: its slow drift and push in, and the way it's thrown when it goes)
        let mut r = Rng::new(ln.seed ^ (a as u64 + 1).wrapping_mul(0x2545_F491_4F6C_DD1D));
        let life = if moving { ((t - start) as f32).min(1.5) } else { 0. };
        let ang = r.f(-0.5, 0.5) + if r.f(0., 1.) < 0.5 { 0. } else { PI };
        let drift = vec2(ang.cos(), ang.sin()) * r.f(0.08, 0.22) * cap * life;
        let zoom = 1. + 0.02 * life;
        let thrown = vec2(r.f(-0.9, 0.9), 1.).normalized();
        let ex = (moving && t >= te).then(|| (((t - te) * FPS) as usize).min(4));
        let jump = ex.map_or(vec2(0., 0.), |e| thrown * cap * [0.05, 0.14, 0.27, 0.45, 0.68][e]);
        let al = ex.map_or(1., |e| [1., 0.9, 0.72, 0.5, 0.25][e]);
        let c = pos2(s.room.center().x, cy);
        let gm = move |p: Pos2| c + (p - c) * zoom + drift + jump;
        // (this frame's glitch: now and then a slice or two thrown, every frame as it goes)
        let slot = (t * FPS).floor() as i64 as u64;
        let mut sr = Rng::new(ln.seed ^ slot.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (a as u64) << 40);
        let micro = moving && sr.f(0., 1.) < 0.16;
        let mut bands = Vec::new();
        if ex.is_some() || micro {
            let nb = if ex.is_some() { 4 } else { 1 + (sr.f(0., 1.) < 0.5) as usize };
            for _ in 0..nb {
                let y0 = lerp(y_top, y_bot, sr.f(-0.05, 0.95));
                let dx = cap * sr.f(-1., 1.) * if ex.is_some() { 0.45 } else { 0.16 };
                let gone = ex.is_some_and(|e| e >= 2) && sr.f(0., 1.) < 0.35;
                bands.push(Band { y0, y1: y0 + cap * sr.f(0.05, 0.28), dx, al: if gone { 0. } else { 1. } });
            }
        }
        // (as it goes, smeared: copies of it either side)
        let smear: &[(f32, f32)] = match ex {
            Some(e) if e >= 1 => &[(0., 1.), (-0.12, 0.3), (0.12, 0.3), (0.26, 0.18)],
            _ => &[(0., 1.)],
        };
        for (ri, row) in on.iter().enumerate() {
            if row.is_empty() {
                continue;
            }
            let px = pxs[ri];
            let mut x = left + (avail - width(row, px)) * 0.5; // (centred, as the video: whatever the lyrics' alignment)
            let order: Vec<usize> = if rtl { row.iter().rev().copied().collect() } else { row.clone() };
            for i in order {
                up += 1;
                let g = face(s, &d.words[i], false, px).galley(&s.p);
                let o = pos2(x, tops[ri] + cap_k * px - baseline(&g));
                x += g.size().x + gap * px;
                let k = t - tt(i).0;
                let f = if moving { (k * FPS) as usize } else { usize::MAX }; // (its own frames since it came)
                let is_big = bi == Some(i);
                let wc = o + g.size() * 0.5;
                // (the big word: grows to its size; smeared in for two frames, leaning and stretched)
                let sc = if is_big && moving { lerp(0.88, 1., bez(0.2, 0.9, 0.3, 1., (k / BIG_IN) as f32)) } else { 1. };
                let smearing = is_big && f < 2;
                let (lean, sx) = if smearing { ([0.26, 0.14][f], 1.4) } else { (0., 1.) };
                let map = |p: Pos2| {
                    let q = wc + vec2((p.x - wc.x) * sc * sx, (p.y - wc.y) * sc);
                    gm(pos2(q.x + (wc.y - q.y) * lean, q.y))
                };
                let quads = glyph_quads(&g, o);
                let col = fade(lit, al);
                let mut wr = Rng::new(ln.seed ^ (i as u64 + 7).wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ f as u64);
                let gk = if smearing || (!is_big && f == 0) { 0.6 } else { 1. };
                // (its light, as strong as the video's: a wide bloom and a tight halo, in the mood's colour)
                glow.bloom(&g, &|q| map(o + q.to_vec2()), fade(th.a, 0.8 * al * gk), 0.3 * px);
                glow.glow(&g, &|q| map(o + q.to_vec2()), fade(th.a, 0.7 * al * gk), 0.08 * px);
                if !is_big && f == 0 {
                    // (its first frame: only thin upright strips of it, each stretched a little up and down)
                    let (per, mid) = (0.15 * px, tops[ri] + 0.5 * cap_k * px);
                    let mut xs = o.x - wr.f(0., per);
                    while xs < o.x + g.size().x {
                        let (st, w) = (wr.f(1.05, 1.5), 0.06 * px * wr.f(0.6, 1.4));
                        for (q, own) in &quads {
                            if let Some(cq) = cut(q, xs, xs + w, f32::NEG_INFINITY, f32::INFINITY) {
                                ink.piece(&cq.map(|(p, uv)| (map(pos2(p.x, mid + (p.y - mid) * st)), uv)), fade(col, 0.9), *own);
                            }
                        }
                        xs += per;
                    }
                } else if smearing {
                    // (smeared: copies of it across, wider than it, off to one side)
                    let (w, side) = (g.size().x, if wr.f(0., 1.) < 0.5 { -1. } else { 1. });
                    for j in 0..7 {
                        let dx = side * 0.25 * w + (j as f32 / 6. - 0.5) * [1., 0.5][f] * w;
                        for (q, own) in &quads {
                            ink.piece(&q.map(|(p, uv)| (map(p + vec2(dx, 0.)), uv)), fade(col, 0.3), *own);
                        }
                    }
                } else {
                    // (its next frames: a slice or two of it thrown sideways; after, the group's)
                    let mut mine: Vec<Band> = Vec::new();
                    let frames = if is_big { 4 } else { 3 };
                    if f < frames {
                        for _ in 0..2 {
                            let y0 = lerp(tops[ri], tops[ri] + cap_k * px, wr.f(-0.1, 0.8));
                            mine.push(Band { y0, y1: y0 + cap_k * px * wr.f(0.12, 0.4), dx: px * wr.f(-0.35, 0.35), al: 1. });
                        }
                    }
                    mine.extend(bands.iter().copied());
                    for &(dx, k) in smear {
                        for (q, own) in &quads {
                            sliced(ink, q, *own, fade(col, k), &mine, dx * cap, &map);
                        }
                    }
                }
            }
        }
        // (the noise round a cut: as a group comes, as its big word comes, as it goes; now and then with a slice)
        let cut_now = ex.is_some() || t - start < IN || bi.is_some_and(|k| (0. ..4. / FPS).contains(&(t - tt(k).0)));
        if moving && (cut_now || micro && sr.f(0., 1.) < 0.5) && y_bot > y_top {
            let area = Rect::from_min_max(gm(pos2(left, y_top)), gm(pos2(left + avail, y_bot))).expand2(vec2(0.3, 0.9) * cap).intersect(s.room);
            noise(ink, &mut sr, area, cap, mix(th.a, lit, 0.3), if cut_now { 3 } else { 1 });
        }
    }
    *said = format!("Glitch: {} words in {} groups, {up} up, {:.0} px", d.words.len(), gs.len(), base);
}

/// A glyph's corners (round it, each with its place in the font's texture: glyph_quads) cut to the box from x0 to x1,
/// y0 to y1 — None where they don't meet.
fn cut(q: &[(Pos2, Pos2); 4], x0: f32, x1: f32, y0: f32, y1: f32) -> Option<[(Pos2, Pos2); 4]> {
    let (a, b) = (q[0], q[2]);
    let (l, r, t, bt) = (a.0.x.max(x0), b.0.x.min(x1), a.0.y.max(y0), b.0.y.min(y1));
    if l >= r || t >= bt {
        return None;
    }
    let u = |x: f32| a.1.x + (b.1.x - a.1.x) * (x - a.0.x) / (b.0.x - a.0.x).max(1e-6);
    let v = |y: f32| a.1.y + (b.1.y - a.1.y) * (y - a.0.y) / (b.0.y - a.0.y).max(1e-6);
    Some([(pos2(l, t), pos2(u(l), v(t))), (pos2(r, t), pos2(u(r), v(t))), (pos2(r, bt), pos2(u(r), v(bt))), (pos2(l, bt), pos2(u(l), v(bt)))])
}

/// A glyph cut along the bands' edges, each piece where its band throws it (outside them all, where it is), moved `dx0`
/// more, through `map`.
fn sliced(ink: &mut Ink, q: &[(Pos2, Pos2); 4], own: bool, col: Color32, bands: &[Band], dx0: f32, map: &dyn Fn(Pos2) -> Pos2) {
    let (top, bot) = (q[0].0.y, q[2].0.y);
    let mut ys = vec![top, bot];
    ys.extend(bands.iter().flat_map(|b| [b.y0, b.y1]).filter(|&y| y > top && y < bot));
    ys.sort_by(f32::total_cmp);
    for w in ys.windows(2) {
        let m = 0.5 * (w[0] + w[1]);
        let (dx, al) = bands.iter().find(|b| m >= b.y0 && m < b.y1).map_or((0., 1.), |b| (b.dx, b.al));
        if let Some(c) = cut(q, f32::NEG_INFINITY, f32::INFINITY, w[0], w[1]) {
            ink.piece(&c.map(|(p, uv)| (map(p + vec2(dx + dx0, 0.)), uv)), fade(col, al), own);
        }
    }
}

/// The noise round a cut, `n` of each at most, in `area` (each frame its own): blocks lined finely across (the video's
/// dotted ones), rows of short dashes, thin bars.
fn noise(ink: &mut Ink, r: &mut Rng, area: Rect, cap: f32, col: Color32, n: usize) {
    if area.width() <= 1. || area.height() <= 1. {
        return;
    }
    let bar = |ink: &mut Ink, a: Pos2, len: f32, w: f32, c: Color32| ink.line(a, a + vec2(len, 0.), w, c, c);
    for _ in 0..n {
        if r.f(0., 1.) < 0.7 {
            let b = Rect::from_min_size(spot(r, area), vec2(cap * r.f(0.3, 1.6), cap * r.f(0.15, 0.9))).intersect(area);
            ink.quad([b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom()], [fade(col, 0.05); 4]);
            let step = (0.045 * cap).max(2.5);
            let mut y = b.top() + 0.5 * step;
            while y < b.bottom() {
                bar(ink, pos2(b.left(), y), b.width(), (0.4 * step).max(1.), fade(col, 0.16));
                y += step;
            }
        }
        let (p, len, w, m) = (spot(r, area), cap * r.f(0.03, 0.09), (0.025 * cap).max(1.), r.f(3., 9.) as usize);
        for j in 0..m {
            bar(ink, p + vec2(j as f32 * len * 1.7, 0.), len, w, fade(col, 0.5));
        }
        let (p, len) = (spot(r, area), cap * r.f(0.4, 2.2));
        bar(ink, p, len, (0.015 * cap).max(1.), fade(col, 0.35));
    }
}

fn spot(r: &mut Rng, a: Rect) -> Pos2 {
    pos2(lerp(a.left(), a.right(), r.f(0., 1.)), lerp(a.top(), a.bottom(), r.f(0., 1.)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(ws: &str, times: &[(f64, f64)]) -> (Vec<String>, Vec<(f64, f64)>) {
        (ws.split(' ').map(str::to_string).collect(), times.to_vec())
    }

    #[test]
    fn a_line_goes_in_groups_of_at_most_five_cut_where_it_breathes() {
        let even = |n: usize| (0..n).map(|i| (i as f64 * 0.3, i as f64 * 0.3 + 0.3)).collect::<Vec<_>>();
        let (w, t) = line("got the gyal dem shake", &even(5));
        assert_eq!(groups(&w, &t), vec![(0, 5)]);
        for n in [1, 4, 6, 9, 11, 17] {
            let w: Vec<String> = (0..n).map(|i| format!("w{i}")).collect();
            let g = groups(&w, &even(n));
            assert_eq!((g[0].0, g.last().unwrap().1), (0, n), "{n}: every word");
            assert!(g.windows(2).all(|p| p[0].1 == p[1].0) && g.iter().all(|r| (1..=6).contains(&(r.1 - r.0))), "{n}: {g:?}");
        }
        // (a comma a word before the even cut moves it there; so does a pause)
        let (w, t) = line("i can't come, france he wan' talk badness", &even(8));
        assert_eq!(groups(&w, &t), vec![(0, 3), (3, 8)]);
        let mut t = even(8);
        t[5] = (2.5, 2.8);
        assert_eq!(groups(&w[..].iter().map(|x| x.replace(',', "")).collect::<Vec<_>>(), &t)[0], (0, 5));
        assert!(groups(&[], &[]).is_empty());
    }

    #[test]
    fn the_big_word_is_the_one_the_phrase_lands_on() {
        let (w, t) = line("shake hips in the dance", &[(0., 0.2), (0.2, 0.4), (0.4, 0.5), (0.5, 0.6), (0.6, 1.2)]);
        assert_eq!(big(&w, &t, (0, 5)), 4, "longest held");
        let (w, t) = line("flip that", &[(0., 0.6), (0.6, 0.8)]);
        assert_eq!(big(&w, &t, (0, 2)), 0);
        let (w, t) = line("man's lost", &[(0., 0.3), (0.3, 0.6)]);
        assert_eq!(big(&w, &t, (0, 2)), 1, "a tie: the later");
        assert_eq!(big(&w, &t, (1, 2)), 1);
    }

    #[test]
    fn rows_stack_round_the_middle_with_no_room_for_an_empty_one() {
        assert_eq!(stack(&[10., 30., 10.], 5., 100.), vec![70., 85., 120.]);
        assert_eq!(stack(&[0., 30., 0.], 5., 100.), vec![85., 85., 120.]);
        assert_eq!(stack(&[10., 0., 0.], 5., 100.), vec![95., 110., 110.]);
    }
}
