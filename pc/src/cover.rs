// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The Cover view: the record turning with the song's cover on it (the page's .cover-stage) and the beat ring round it
//! (the page's drawRing): 64 bands of the music being heard, spaced as hearing is (40 Hz – 16 kHz), on 128 spokes
//! clockwise from the top — the bass at the top, mirrored left and right — each band jumping up fast and falling back
//! slowly; nothing flies off it (sparks and embers taken out as clutter, 22 Dec). Eight looks, as the app has them —
//! and Classic: no ring, the record on a turntable with its arm, as a record player is seen from above.

use crate::motion::Spring;
use crate::screen::{big_cover, level, Cx};
use crate::ui::{self, fade, lbl, mix, txt, Fam, Th};
use crate::App;
use eframe::egui::epaint::{Mesh, PathStroke};
use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

pub const BEATS: &[&str] = &["Wave", "Silk", "Aura", "Petals", "Liquid", "Nova", "Vortex", "Flame", "Classic"];

// (Vortex's dust: how far out, where round, how fast, how thick, which colour)
struct Dust {
    f: f32,
    a0: f32,
    v: f32,
    s: f32,
    c: f32,
}

pub struct Ring {
    bands: [f32; 64],
    slow: [f32; 64],
    mean: [f32; 64],
    peak: [f32; 64],
    hist: VecDeque<[f32; 64]>,
    avg: [f32; 111],
    flux: f32,
    dev: f32,
    last_beat: f64,
    rot: f32,
    spin: f32,
    dust: Vec<Dust>,
    seed: u32,
    deck: Deck, // (Classic's turntable)
}

/// Spoke i's direction, clockwise from the top: band k on the right at i = k, on the left at i = 127 − k.
fn spoke(i: usize) -> f32 {
    -PI / 2. + (i as f32 + 0.5) * PI / 64.
}
fn fold(i: usize) -> usize {
    if i < 64 { i } else { 127 - i }
}
pub(crate) fn band_hz(k: usize) -> f32 {
    40. * 400f32.powf(k as f32 / 64.)
}
/// A rate meant for one frame at 60 a second, the same at any frame rate.
pub(crate) fn ease(rate: f32, dt: f32) -> f32 {
    1. - (1. - rate).powf((dt * 60.).min(4.))
}
/// A colour as light added to what's under it (the canvas's "lighter"): `a` of it.
pub(crate) fn add(c: Color32, a: f32) -> Color32 {
    let a = a.clamp(0., 1.);
    Color32::from_rgba_premultiplied((c.r() as f32 * a) as u8, (c.g() as f32 * a) as u8, (c.b() as f32 * a) as u8, 0)
}
/// A gradient's colour at x: its stops (where, the colour), in order.
fn grad(stops: &[(f32, Color32)], x: f32) -> Color32 {
    for w in stops.windows(2) {
        if x <= w[1].0 {
            return mix(w[0].1, w[1].1, (x - w[0].0) / (w[1].0 - w[0].0).max(1e-6));
        }
    }
    stops[stops.len() - 1].1
}
/// A dice, 0 to 1 (its seed moved on): enough of one for sparks and dust, and the timeline's stars and towers.
pub(crate) fn dice(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed >> 8) as f32 / (1u32 << 24) as f32
}
fn dir(a: f32) -> Vec2 {
    vec2(a.cos(), a.sin())
}

/// A smooth closed curve through the spokes at radius r(i), turned by rot: the page's — a bend at each spoke, from
/// the middle of one gap to the middle of the next — as points (three a spoke).
fn curve(c: Pos2, r: impl Fn(usize) -> f32, rot: f32) -> Vec<Pos2> {
    let pt = |i: usize| c + dir(spoke(i % 128) + rot) * r(i % 128);
    let mut out = Vec::with_capacity(384);
    let mut a = pt(127);
    // (software graphics: a point a spoke, not three — its lines and fills a third the triangles: smooth::software)
    let ts: &[f32] = if crate::smooth::software() { &[1.] } else { &[1. / 3., 2. / 3., 1.] };
    for i in 0..128 {
        let (b, n) = (pt(i), pt(i + 1));
        let (from, to) = (a + (b - a) * 0.5, b + (n - b) * 0.5);
        for &t in ts {
            out.push((from.to_vec2() * (1. - t) * (1. - t) + b.to_vec2() * 2. * t * (1. - t) + to.to_vec2() * t * t).to_pos2());
        }
        a = b;
    }
    out
}

/// The closed line `line` clipped to what the closed curve `edge` round `c` holds (the page's ctx.clip()): its parts
/// inside, each cut exactly where it crosses the curve; all of it, closed, when none of it is outside (None).
fn clip_inside(c: Pos2, edge: &[Pos2], line: &[Pos2]) -> Option<Vec<Vec<Pos2>>> {
    // (the curve goes once round c, in order: its radius toward a point, between its two points either side of it)
    let a0 = (edge[0].y - c.y).atan2(edge[0].x - c.x);
    let turn = |q: Pos2| a0 + ((q.y - c.y).atan2(q.x - c.x) - a0).rem_euclid(TAU);
    let ang: Vec<f32> = edge.iter().map(|q| turn(*q)).collect();
    let inside = |q: Pos2| {
        let t = turn(q);
        let k = ang.partition_point(|a| *a <= t).max(1) - 1;
        let (ta, tb) = (ang[k], ang.get(k + 1).copied().unwrap_or(ang[0] + TAU));
        let f = if tb > ta { ((t - ta) / (tb - ta)).clamp(0., 1.) } else { 0. };
        (q - c).length() < (edge[k] - c).length() * (1. - f) + (edge[(k + 1) % edge.len()] - c).length() * f
    };
    // (where the step from a to b crosses it: halved down to a few thousandths of a pixel)
    let cross = |a: Pos2, b: Pos2| {
        let (from, mut lo, mut hi) = (inside(a), 0f32, 1f32);
        for _ in 0..12 {
            let m = (lo + hi) * 0.5;
            if inside(a + (b - a) * m) == from { lo = m } else { hi = m }
        }
        a + (b - a) * ((lo + hi) * 0.5)
    };
    let n = line.len();
    let ins: Vec<bool> = line.iter().map(|q| inside(*q)).collect();
    let s = (0..n).find(|&k| !ins[k])?; // (walked from a point outside: every part then starts and ends on the curve)
    let (mut out, mut run) = (Vec::new(), Vec::new());
    for j in 1..=n {
        let (a, b) = ((s + j - 1) % n, (s + j) % n);
        if ins[a] != ins[b] {
            run.push(cross(line[a], line[b]));
        }
        if ins[b] {
            run.push(line[b]);
        } else if !run.is_empty() {
            out.push(std::mem::take(&mut run));
        }
    }
    Some(out)
}

/// What a closed curve round `c` holds, filled from `inner` (a radius under the record) out to it: `rings` steps on
/// the way, each point's colour asked for by its distance from the middle and its place; a soft last pixel.
fn fill(p: &Painter, c: Pos2, inner: f32, pts: &[Pos2], rings: usize, col: impl Fn(f32, Pos2) -> Color32) {
    let n = pts.len() as u32;
    let mut m = Mesh::default();
    let edge = usize::from(!crate::smooth::software()); // (software graphics: no soft last pixel — smooth::software)
    for j in 0..=rings + edge {
        for q in pts {
            let d = *q - c;
            let rho = d.length().max(0.001);
            let rr = if j > rings { rho + 1. } else { inner + (rho - inner) * j as f32 / rings as f32 };
            let at = c + d * (rr / rho);
            m.colored_vertex(at, if j > rings { Color32::TRANSPARENT } else { col(rr, at) });
        }
    }
    for j in 0..(rings + edge) as u32 {
        for i in 0..n {
            let (k, o, q) = ((i + 1) % n, j * n, (j + 1) * n);
            m.add_triangle(o + i, q + i, q + k);
            m.add_triangle(o + i, q + k, o + k);
        }
    }
    p.add(Shape::mesh(m));
}

impl Ring {
    pub fn new() -> Self {
        Self { bands: [0.; 64], slow: [0.; 64], mean: [0.; 64], peak: [0.; 64], hist: VecDeque::new(), avg: [0.; 111], flux: 0., dev: 0., last_beat: 0., rot: 0., spin: 0., dust: Vec::new(), seed: 0x9e37_79b9, deck: Deck::new() }
    }

    // (0 to 1: enough of a dice for Vortex's dust)
    fn rnd(&mut self) -> f32 {
        dice(&mut self.seed)
    }

    /// A frame's hearing: the bands from the spectrum (512 bytes, 0 – 24 kHz), a beat looked for.
    fn hear(&mut self, live: Option<&[u8; 512]>, dt: f32, now: f64) {
        let bin_hz = 48000. / 2. / 512.;
        for k in 0..64 {
            let mut v = 0.;
            if let Some(f) = live {
                let (lo, hi) = (band_hz(k) / bin_hz, band_hz(k + 1) / bin_hz);
                let raw = if hi - lo < 1. {
                    // (narrow low bands: between two bins)
                    let (i, fr) = (lo.floor() as usize, lo.fract());
                    f[i] as f32 * (1. - fr) + f[i + 1] as f32 * fr
                } else {
                    (lo.floor() as usize..hi.ceil() as usize).map(|i| f[i.min(511)] as f32).fold(0., f32::max)
                };
                // each bar against its own band: how far above its usual level it is right now (kicks and hits jump out
                // whatever the mix), on a base from its loudness (the quieter treble lifted a little)
                let x = raw / 255.;
                self.mean[k] += (x - self.mean[k]) * ease(0.03, dt);
                self.peak[k] = x.max(self.peak[k] - dt * 0.15);
                let jump = (x - self.mean[k]).max(0.) / (self.peak[k] - self.mean[k]).max(0.06);
                v = (jump * 0.62 + x.powf(2.4) * (0.45 + k as f32 / 63. * 0.5)).min(1.);
            }
            self.bands[k] += (v - self.bands[k]) * ease(if v > self.bands[k] { 0.65 } else { 0.13 }, dt);
        }
        if let Some(f) = live {
            // a beat: a kick's punch (~90–230 Hz) and its click (~1.9–5.2 kHz) rising over their recent level, well past the usual
            let (mut kick_rise, mut click_rise) = (0., 0.);
            for i in 2..=4 {
                kick_rise += (f[i] as f32 - self.avg[i]).max(0.);
            }
            for i in 40..=110 {
                click_rise += (f[i] as f32 - self.avg[i]).max(0.);
            }
            for i in 0..=110 {
                self.avg[i] += (f[i] as f32 - self.avg[i]) * ease(0.15, dt);
            }
            let flux = kick_rise / 3. + 2. * click_rise / 71.;
            let limit = self.flux + self.dev * 2.5 + 0.5;
            if flux > limit && f[2] as u32 + f[3] as u32 + f[4] as u32 > 120 && now - self.last_beat > 0.22 {
                self.last_beat = now;
            }
            self.dev += ((flux - self.flux).abs() - self.dev) * ease(0.1, dt);
            self.flux += (flux - self.flux) * ease(0.1, dt);
        }
        self.rot += dt * 0.12; // (a slow turn, for the looks that drift)
        for k in 0..64 {
            self.slow[k] += (self.bands[k] - self.slow[k]) * ease(if self.bands[k] > self.slow[k] { 0.25 } else { 0.04 }, dt);
        }
        self.hist.push_back(self.bands);
        if self.hist.len() > 21 {
            self.hist.pop_front();
        }
    }

    /// (the screen's edges hear the music as the ring does, with a hearing of their own: edges.rs) A frame's hearing,
    /// the bands, the slow ones, when the last beat was.
    pub(crate) fn heard(&mut self, live: Option<&[u8; 512]>, dt: f32, now: f64) -> ([f32; 64], [f32; 64], f64) {
        self.hear(live, dt, now);
        (self.bands, self.slow, self.last_beat)
    }

    /// The ring round a record at `c` of radius `r`, in the look named; `t`: the app's clock.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, p: &Painter, th: &Th, c: Pos2, r: f32, style: &str, kick: f32, live: Option<&[u8; 512]>, dt: f32, t: f64) {
        self.hear(live, dt, t);
        let (a, b, ink) = (th.a, th.b, th.ink);
        // the glow behind the record, flaring on the kick (software graphics: none — smooth::software)
        let soft = crate::smooth::software();
        if !soft {
            ui::disc(p, c, None, &[(r * 0.8, fade(a, 0.16 + kick * 0.38)), (r * 2., Color32::TRANSPARENT)]);
        }
        // the shape: the bands' levels on the spokes, joined into smooth curves; every look is drawn from such curves
        let r0 = r * 1.07;
        let len = |bd: &[f32; 64], i: usize| r * (0.035 + bd[fold(i)] * 0.5);
        let under = r * 0.9;
        let flat = |col: Color32| move |_: f32, _: Pos2| col;
        // (the live line's colour: the mood's first at the record, its second, the ink at the tips)
        let color = move |at: Pos2| grad(&[(r0, a), (r0 + r * 0.33, b), (r0 + r * 0.55, ink)], (at - c).length());
        let (bands, slow, rot) = (self.bands, self.slow, self.rot);
        match style {
            "Silk" => {
                // fine threads: the wave of the last few moments, each a little further out and turned
                for j in (0..10usize).rev() {
                    let h = self.hist[self.hist.len().saturating_sub(1 + j * 2)];
                    let jf = j as f32;
                    let pts = curve(c, |i| r0 + r * 0.025 * jf + len(&h, i) * (1. - jf * 0.03), rot * 0.6 + jf * 0.03);
                    if j > 0 {
                        p.add(Shape::closed_line(pts, Stroke::new(1.1, fade(if j % 2 == 1 { b } else { a }, 0.7 - jf * 0.06))));
                    } else {
                        p.add(Shape::closed_line(pts, PathStroke::new_uv(2.4, move |_, at| color(at))));
                    }
                }
            }
            "Aura" => {
                // glowing veils, blended like light, drifting different ways
                for (k, col, turn) in [(1.4, b, rot), (1.1, a, -rot * 1.4), (0.75, ink, rot * 0.6)] {
                    let pts = curve(c, |i| r0 + (len(&slow, i) * 0.6 + len(&bands, i) * 0.4) * k, turn);
                    let (from, to) = (r0 * 0.95, r0 + r * 0.6 * k);
                    let veil = [(from, Color32::TRANSPARENT), ((from + to) * 0.5, add(col, 0.3)), (to, Color32::TRANSPARENT)];
                    fill(p, c, under, &pts, 8, |rr, _| grad(&veil, rr));
                }
            }
            "Petals" => {
                // a flower: 16 slender pointed petals, each as long as its loudest band
                let at = |ang: f32, rr: f32| c + dir(ang) * rr;
                for n in 0..16 {
                    let top = (n * 8..n * 8 + 8).map(|i| len(&bands, i)).fold(0., f32::max);
                    let l = top * 1.35;
                    let a0 = spoke(n * 8) - PI / 128. + rot * 0.5;
                    let (a1, am) = (a0 + PI / 8., a0 + PI / 16.);
                    let sides = [[at(a0 + 0.03, r0), at(a0 - 0.02, r0 + l * 0.45), at(am - 0.07, r0 + l * 0.9), at(am, r0 + l)], [at(am, r0 + l), at(am + 0.07, r0 + l * 0.9), at(a1 + 0.02, r0 + l * 0.45), at(a1 - 0.03, r0)]];
                    let mut pts = Vec::with_capacity(22);
                    for s in sides {
                        for k in 0..=10 {
                            let (u, v) = (k as f32 / 10., 1. - k as f32 / 10.);
                            pts.push((s[0].to_vec2() * v * v * v + s[1].to_vec2() * 3. * v * v * u + s[2].to_vec2() * 3. * v * u * u + s[3].to_vec2() * u * u * u).to_pos2());
                        }
                    }
                    // (full at the base, fading to the tip: from a point inside it, out to its edge)
                    let shade = [(r0, fade(a, 0.7)), (r0 + l.max(0.01), fade(b, 0.12))];
                    let mut m = Mesh::default();
                    let heart = at(am, r0 + l * 0.4);
                    m.colored_vertex(heart, grad(&shade, r0 + l * 0.4));
                    for q in &pts {
                        m.colored_vertex(*q, grad(&shade, (*q - c).length()));
                    }
                    for k in 0..pts.len() as u32 {
                        m.add_triangle(0, 1 + k, 1 + (k + 1) % pts.len() as u32);
                    }
                    p.add(Shape::mesh(m));
                    p.add(Shape::closed_line(pts, Stroke::new(1.1, fade(ink, 0.45))));
                    p.line_segment([at(am, r0), at(am, r0 + l * 0.75)], Stroke::new(1., fade(ink, 0.25))); // (its vein)
                }
            }
            "Liquid" => {
                // a glossy band of liquid round the record, light running along its crest
                let crest = |i: usize| r0 + len(&bands, i) * 1.1;
                let pts = curve(c, crest, 0.);
                fill(p, c, under, &pts, 2, |_, at| fade(mix(a, b, (at.y - (c.y - r * 1.7)) / (r * 3.4)), 0.6));
                // (the gloss: a light edge just inside it, offset up and left — clipped to the liquid, as the page clips it)
                let gloss: Vec<Pos2> = curve(c, |i| crest(i) - r * 0.02, 0.).into_iter().map(|q| q - vec2(r * 0.03, r * 0.03)).collect();
                let lit = Stroke::new(2., fade(ink, 0.55));
                match clip_inside(c, &pts, &gloss) {
                    None => {
                        p.add(Shape::closed_line(gloss, lit));
                    }
                    Some(runs) => p.extend(runs.into_iter().filter(|run| run.len() > 1).map(|run| Shape::line(run, lit))),
                }
                p.add(Shape::closed_line(pts, Stroke::new(1., fade(ink, 0.35))));
            }
            "Nova" => {
                // a star going off: rays of light out of the record, each as long as its band is loud
                let rays = [(r0, add(ink, 0.9)), (r0 + r * 0.192, add(a, 0.7)), (r0 + r * 0.8, add(b, 0.25)), (r0 + r * 1.6, Color32::TRANSPARENT)];
                let mut m = Mesh::default();
                for i in 0..128 {
                    let bd = bands[fold(i)];
                    let (ang, l, w, alpha) = (spoke(i) + rot * 0.4, r * (0.12 + bd * 1.3) * (1. + kick * 0.3), PI / 128. * (0.5 + bd), 0.2 + bd * 0.8);
                    let o = m.vertices.len() as u32;
                    for j in 0..=4 {
                        let f = j as f32 / 4.;
                        let col = fade(grad(&rays, r0 + l * f), alpha);
                        for side in [-1f32, 1.] {
                            m.colored_vertex(c + dir(ang + side * w * (1. - f)) * (r0 + l * f), col);
                        }
                    }
                    for j in 0..4 {
                        m.add_triangle(o + j * 2, o + j * 2 + 1, o + j * 2 + 2);
                        m.add_triangle(o + j * 2 + 1, o + j * 2 + 3, o + j * 2 + 2);
                    }
                }
                p.add(Shape::mesh(m));
                // (the star's corona — no lens-flare streaks across the screen: clutter, taken out 22 Dec)
                let cr = r0 * (1.35 + kick * 0.2);
                ui::disc(p, c, None, &[(r0 * 0.95, add(ink, 0.28 + kick * 0.35)), (r0 * 0.95 + (cr - r0 * 0.95) * 0.35, add(a, 0.2)), (cr, Color32::TRANSPARENT)]);
            }
            "Vortex" => {
                // a galaxy round the record: three arms of glowing dust whirling, flung out by the music
                if self.dust.is_empty() {
                    for k in 0..480 {
                        let f = self.rnd().powf(0.8);
                        let d = Dust { f, a0: (k % 3) as f32 * 2.094 + f * 3.6 + (self.rnd() - 0.5) * 0.55, v: 0.97 + self.rnd() * 0.06, s: 0.5 + self.rnd() * 1.6, c: self.rnd() };
                        self.dust.push(d);
                    }
                }
                self.spin += dt * (0.4 + kick * 1.2);
                for d in &self.dust {
                    let ang = d.a0 + self.spin * d.v;
                    let bd = bands[fold((((ang + PI / 2.).rem_euclid(TAU)) / TAU * 128.) as usize % 128)];
                    let (rr, trail) = (r0 + r * (0.06 + d.f * 1.3) * (1. + bd * 0.45 + kick * 0.12), 0.06 + bd * 0.2 + kick * 0.1);
                    let col = add(if d.c < 0.5 { a } else if d.c < 0.85 { b } else { ink }, (0.2 + bd * 0.8) * (1. - d.f * 0.6));
                    let arc = (0..=4).map(|k| c + dir(ang - trail * (1. - k as f32 / 4.)) * rr).collect();
                    p.add(Shape::line(arc, Stroke::new(d.s * (1. + bd * 1.3), col)));
                }
            }
            "Flame" => {
                // a ring of fire: tongues of flame licking out of the record, white-hot at the root
                let fire = [(r0 * 0.97, add(ink, 0.85)), (r0 * 0.97 + (r0 * 0.03 + r) * 0.12, add(a, 0.75)), (r0 * 0.97 + (r0 * 0.03 + r) * 0.45, add(b, 0.35)), (r0 + r, Color32::TRANSPARENT)];
                let tt = t as f32;
                for (k, sp, al) in [(1f32, 1f32, 0.5f32), (0.72, 1.6, 0.45), (0.45, 2.3, 0.6)] {
                    let pts = curve(
                        c,
                        |i| {
                            let bd = slow[fold(i)] * 0.6 + bands[fold(i)] * 0.4;
                            let lick = ((i as f32 * 0.9 + tt * 7. * sp).sin() * (i as f32 * 0.37 - tt * 4.3 * sp + k * 3.).sin()).abs();
                            r0 + r * (0.05 + bd * 0.85 * k) * (0.3 + 0.7 * lick) * (1. + kick * 0.25)
                        },
                        -rot * 0.2,
                    );
                    fill(p, c, under, &pts, 6, |rr, _| fade(grad(&fire, rr), al));
                }
            }
            _ => {
                // Wave: a slower, lingering outline outside, the live one (glowing), and a core
                fill(p, c, under, &curve(c, |i| r0 + len(&slow, i) * 1.3, 0.), 1, flat(fade(b, 0.18)));
                let pts = curve(c, |i| r0 + len(&bands, i), 0.);
                fill(p, c, under, &pts, 1, flat(fade(a, 0.3)));
                if !soft {
                    p.add(Shape::closed_line(pts.clone(), Stroke::new(8., fade(a, 0.22))));
                }
                p.add(Shape::closed_line(pts, PathStroke::new_uv(2.4, move |_, at| color(at))));
                p.add(Shape::closed_line(curve(c, |i| r0 + len(&bands, i) * 0.55, 0.), Stroke::new(1.2, fade(ink, 0.55))));
            }
        }
    }
}

/// A label with no cover (or one just come, fading in over this: smooth.rs): the mood's two colours across it, turned by
/// `turn`; its edge smoothed over a pixel, as a browser's round corners (a true circle's, the sides a tenth of a pixel off it).
fn plain_label(p: &Painter, th: &Th, c: Pos2, ar: f32, turn: f32, ppp: f32) {
    let n = (PI * (5. * ar * ppp).sqrt()).ceil().max(72.) as u32;
    let mut m = Mesh::default();
    m.colored_vertex(c, mix(th.a, th.b, 0.5));
    for (rr, k) in [(ar - 0.5, 1.), (ar + 0.5, 0.)] {
        for i in 0..n {
            let ang = i as f32 / n as f32 * TAU;
            // (the page's linear-gradient(135deg) runs corner to corner of the square round the disc: on its rim, ½ ± ½√2 of the way)
            m.colored_vertex(c + dir(ang) * rr, fade(mix(th.a, th.b, 0.5 + std::f32::consts::FRAC_1_SQRT_2 * 0.5 * (ang - turn - TAU / 8.).cos()), k));
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(0, 1 + i, 1 + j);
        m.add_triangle(1 + i, 1 + n + i, 1 + n + j);
        m.add_triangle(1 + i, 1 + n + j, 1 + j);
    }
    p.add(Shape::mesh(m));
}

// ---------- Classic: a record on a turntable ----------

/// Classic's turntable: the record's turn and its speed (easing to a stop and back up), the arm's swing (0 at its rest
/// beside the record, 1 on it) and its lift (0 down), where the swing is going (changed only while the arm is up), the
/// beat slowed for the glow's breath, and when it was last drawn (away a while: as it should be at once, no swing).
struct Deck {
    turn: f32,
    speed: Spring,
    swing: Spring,
    lift: Spring,
    to: f32,
    calm: f32,
    seen: f64,
}

// (the arm, in the record's radii from its middle: its pivot, its tube's length, the headshell's and its bend, and its
// swing's two ends in degrees — at its rest beside the record, and with its stylus in the outer grooves)
const PIVOT: Vec2 = vec2(0.94, -0.72);
const TUBE: f32 = 0.95;
const HEAD: f32 = 0.25;
const BEND: f32 = 22.;
const REST: f32 = 77.;
const PLAY: f32 = 94.5;
// (its springs: the swing — a whisper past the mark, as an arm's weight carries it —, the lift, the platter's speed)
const SWING: (f32, f32) = (0.75, 0.86);
const LIFT: (f32, f32) = (0.4, 1.);
const SPIN: (f32, f32) = (1., 1.);
/// The light, from the upper left: where the record's highlights sit, which side of the metal shines, where shadows fall.
const LIGHT: f32 = -0.75 * PI;
const SHADOW: Vec2 = vec2(0.55, 0.85);

impl Deck {
    fn new() -> Self {
        Deck { turn: 0., speed: Spring::at(0.), swing: Spring::at(0.), lift: Spring::at(0.), to: 0., calm: 0., seen: -1e9 }
    }

    /// A frame on (`on`: a song playing; `moving`: no less motion asked): to the record, the arm lifts, swings in and
    /// sets down; off it, it lifts, swings out and sets down on its rest — never across the record low.
    fn step(&mut self, on: bool, kick: f32, dt: f32, t: f64, moving: bool) {
        let want = if on { 1. } else { 0. };
        if t - self.seen > 0.3 {
            self.speed = Spring::at(want);
        }
        if t - self.seen > 0.3 || !moving {
            (self.swing, self.lift, self.to) = (Spring::at(want), Spring::at(0.), want);
        }
        self.seen = t;
        if self.lift.x > 0.5 {
            self.to = want;
        }
        self.swing.step(self.to, SWING, dt);
        let there = self.to == want && (self.swing.x - want).abs() < 0.06;
        self.lift.step(if there { 0. } else { 1. }, LIFT, dt);
        self.speed.step(want, SPIN, dt);
        // (a turn in 4 s, as the other looks' record; with less motion a tenth of it, as the backdrop's)
        self.turn = (self.turn + dt * TAU / 4. * self.speed.x * if moving { 1. } else { 0.1 }).rem_euclid(TAU);
        self.calm += (kick - self.calm) * ease(if kick > self.calm { 0.12 } else { 0.04 }, dt);
    }
}

fn grey(l: f32) -> Color32 {
    Color32::from_rgb(l.clamp(0., 255.) as u8, l.clamp(0., 255.) as u8, (l * 1.03).clamp(0., 255.) as u8)
}

/// A straight bar from `a` to `b`, `w0` across at a and `w1` at b, shaded across by `shade` (−1 its side away from the
/// light, 1 the side toward it), its edges smoothed over `px` all round: crisp at any size, soft as a shadow with a big px.
fn bar(p: &Painter, a: Pos2, b: Pos2, (w0, w1): (f32, f32), px: f32, shade: &dyn Fn(f32) -> Color32) {
    const K: u32 = 9;
    let len = (b - a).length().max(1e-3);
    let d = (b - a) / len;
    let n = vec2(-d.y, d.x);
    let n = if n.dot(dir(LIGHT)) < 0. { -n } else { n };
    let mut m = Mesh::default();
    for (s, al) in [(-0.5 * px, 0.), (0.5 * px, 1.), (len - 0.5 * px, 1.), (len + 0.5 * px, 0.)] {
        let half = (w0 + (w1 - w0) * (s / len).clamp(0., 1.)) * 0.5;
        let at = a + d * s;
        m.colored_vertex(at - n * (half + 0.5 * px), Color32::TRANSPARENT);
        for i in 0..K {
            let u = i as f32 / (K - 1) as f32 * 2. - 1.;
            m.colored_vertex(at + n * u * (half - 0.5 * px).max(0.), fade(shade(u), al));
        }
        m.colored_vertex(at + n * (half + 0.5 * px), Color32::TRANSPARENT);
    }
    let row = K + 2;
    for j in 0..3 {
        for i in 0..row - 1 {
            let (o, q) = (j * row + i, (j + 1) * row + i);
            m.add_triangle(o, o + 1, q + 1);
            m.add_triangle(o, q + 1, q);
        }
    }
    p.add(Shape::mesh(m));
}

/// A thin ring at `r` catching the light: brightest toward it, nothing on the far side (a bevel, a rim).
fn lit_ring(p: &Painter, c: Pos2, r: f32, w: f32, col: Color32) {
    const N: u32 = 96;
    let mut m = Mesh::default();
    for (rr, k) in [(r - w, 0.), (r, 1.), (r + w, 0.)] {
        for i in 0..N {
            let a = i as f32 / N as f32 * TAU;
            m.colored_vertex(c + dir(a) * rr, fade(col, k * (a - LIGHT).cos().max(0.).powi(2)));
        }
    }
    for b in 0..2 {
        for i in 0..N {
            let (j, o, q) = ((i + 1) % N, b * N, (b + 1) * N);
            m.add_triangle(o + i, q + i, q + j);
            m.add_triangle(o + i, q + j, o + j);
        }
    }
    p.add(Shape::mesh(m));
}

/// Classic's record: black vinyl from under the label (`ar`) to its rim — fine grooves, a ring a pixel apart, each a
/// little unlike the next; the light catching them in two soft opposite wedges that stay put while it turns, a faint
/// sheen turning with it; three gaps between the songs; a smooth band at its edge and round the label; a thin rim.
fn vinyl(p: &Painter, c: Pos2, r: f32, ar: f32, turn: f32, tint: Color32, px: f32) {
    let n = (PI * (5. * r / px).sqrt()).ceil().max(192.) as u32;
    let off = |a: f32, to: f32| ((a - to + PI).rem_euclid(TAU) - PI).abs();
    let wedge = |d: f32| (-(d / 0.22).powi(2)).exp() + 0.16 * (-(d / 0.62).powi(2)).exp();
    // (each step round: how much light it catches, the turning sheen there, its direction)
    let round: Vec<(f32, f32, Vec2)> = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * TAU;
            let s = a - turn;
            let sheen = (0.5 + 0.5 * s.cos()).powi(6) * 0.6 + (0.5 + 0.5 * (2. * s + 1.1).cos()).powi(10) * 0.4;
            (wedge(off(a, LIGHT)) + 0.8 * wedge(off(a, LIGHT + PI)), sheen, dir(a))
        })
        .collect();
    // (the rings, out from under the label: radius, how much a groove there shines, rim)
    let step = px.max((r - ar) / if crate::smooth::software() { 8. } else { 200. }); // (software graphics: a few grooves)
    let mut rings: Vec<(f32, f32, f32)> = Vec::new();
    let (mut seed, mut rho) = (0x5bd1_e995u32, ar - 2. * px);
    while rho < r - 1.5 * px {
        let f = rho / r;
        let g = dice(&mut seed);
        let gain = if !(0.705..0.965).contains(&f) {
            0.8
        } else if [0.78, 0.855, 0.92].iter().any(|x| (f - x).abs() * r < step * 0.6) {
            1.7
        } else {
            0.5 + 0.5 * g
        };
        rings.push((rho, gain, 0.));
        rho += step;
    }
    rings.extend([(r - 1.5 * px, 0.8, 1.), (r - 0.5 * px, 0.8, 1.)]);
    let shine = ui::rgbf(0xcdcdd4).map(|v| v * 255.);
    let tint = [tint.r() as f32, tint.g() as f32, tint.b() as f32];
    let mut m = Mesh::default();
    if crate::settings::phone_card() {
        // (a phone: the same record of a few hundred corners, not twenty-odd thousand made and sent each frame. The grooves
        // from the middle out are a strip of a texel each, kept: how dark each is, how much of the light it catches, how
        // much of the sheen — the light's and the sheen's own colours round it are the corners', laid over it as light.
        // The rim as below, from the last groove on)
        const TOP: f32 = 1.55; // (what the most a groove shines comes to: the light on the gaps at its brightest, all of it)
        let cut = rings.len() - 3;
        let id = egui::Id::unique("vinyl-grooves");
        let key = (r, ar, px);
        let kept = p.ctx().data(|d| d.get_temp::<((f32, f32, f32), egui::TextureHandle)>(id)).filter(|k| k.0 == key);
        let tex = kept.map(|k| k.1).unwrap_or_else(|| {
            let of = |f: &dyn Fn(f32, f32) -> Color32| rings[..=cut].iter().map(|&(rho, gain, _)| f(((rho - ar) / (r - ar)).clamp(0., 1.), gain)).collect::<Vec<_>>();
            let white = |v: f32| Color32::from_white_alpha((v.clamp(0., 1.) * 255.).round() as u8);
            let mut t = of(&|_, gain| {
                let g = (gain - 0.75) * 6.;
                Color32::from_rgb((12. + g) as u8, (12. + g) as u8, (14. + g) as u8)
            });
            t.extend(of(&|out, gain| white(gain.min(TOP) * (0.75 + 0.25 * out) / TOP)));
            t.extend(of(&|_, gain| white(gain.min(TOP) / TOP)));
            let t = p.ctx().load_texture("vinyl", egui::ColorImage::new([cut + 1, 3], t), egui::TextureOptions::LINEAR);
            p.ctx().data_mut(|d| d.insert_temp(id, (key, t.clone())));
            t
        });
        let lit = |k: f32| {
            let v: [f32; 3] = std::array::from_fn(|q| ((shine[q] * 0.85 + tint[q] * 0.15 - 12.) * k * TOP).clamp(0., 255.));
            Color32::from_rgba_premultiplied(v[0].round() as u8, v[1].round() as u8, v[2].round() as u8, 0) // (light alone: nothing under it covered)
        };
        let mut g = Mesh::with_texture(tex.id());
        for (row, col) in [&(|_, _| Color32::WHITE) as &dyn Fn(f32, f32) -> Color32, &|w, _| lit(w * 0.55), &|_, s| lit(s * 0.05)].into_iter().enumerate() {
            let o = g.vertices.len() as u32;
            for (i, &(w, s, v)) in round.iter().enumerate() {
                for (rho, u) in [(rings[0].0, 0.5), (rings[cut].0, cut as f32 + 0.5)] {
                    g.vertices.push(egui::epaint::Vertex { pos: c + v * rho, uv: pos2(u / (cut + 1) as f32, (row as f32 + 0.5) / 3.), color: col(w, s) });
                }
                let (a, b) = (o + 2 * i as u32, o + 2 * ((i as u32 + 1) % n));
                g.add_triangle(a, a + 1, b + 1);
                g.add_triangle(a, b + 1, b);
            }
        }
        p.add(Shape::mesh(g));
        rings.drain(..cut);
    }
    // (its room taken once, at its whole size: grown as it filled, it was moved several times over each frame)
    let (n, len) = (n as usize, rings.len());
    m.vertices.reserve_exact(n * (len + 1));
    m.indices.reserve_exact(n * len * 6);
    for &(rho, gain, rim) in &rings {
        let out = ((rho - ar) / (r - ar)).clamp(0., 1.);
        for &(w, s, v) in &round {
            let hl = (gain * (w * (0.75 + 0.25 * out) * 0.55 + s * 0.05) + rim * (0.1 + 0.35 * w)).min(1.);
            let groove = (gain - 0.75) * 6.;
            let rgb: [f32; 3] = std::array::from_fn(|k| {
                let lit = shine[k] * 0.85 + tint[k] * 0.15;
                [12., 12., 14.][k] + (lit - 12.) * hl + groove
            });
            m.colored_vertex(c + v * rho, Color32::from_rgb(rgb[0].clamp(0., 255.) as u8, rgb[1].clamp(0., 255.) as u8, rgb[2].clamp(0., 255.) as u8));
        }
    }
    for &(_, _, v) in &round {
        m.colored_vertex(c + v * (r + 0.5 * px), Color32::TRANSPARENT); // (the edge, smoothed over a pixel)
    }
    let n = n as u32;
    for b in 0..len as u32 {
        let (o, q) = (b * n, (b + 1) * n);
        for i in 0..n {
            let j = if i + 1 == n { 0 } else { i + 1 };
            m.indices.extend_from_slice(&[o + i, q + i, q + j, o + i, q + j, o + j]);
        }
    }
    p.add(Shape::mesh(m));
}

impl Ring {
    /// Classic: the record on a turntable at `c`, `r` its radius, the cover its label (`pic`), turning with it — no ring;
    /// the glow behind it breathing gently with the beat; the arm on it while a song plays (`on`), lifted and swung out to
    /// its rest beside it when it stops.
    #[allow(clippy::too_many_arguments)]
    fn classic(&mut self, p: &Painter, th: &Th, c: Pos2, r: f32, pic: Option<(egui::TextureId, Rect)>, on: bool, kick: f32, dt: f32, t: f64, ppp: f32) {
        let moving = crate::cursor::motion();
        self.deck.step(on, kick, dt, t, moving);
        let d = &self.deck;
        let px = 1. / ppp;
        let k = |al: f32| Color32::from_black_alpha((al.clamp(0., 1.) * 255.) as u8);
        let w = |al: f32| Color32::from_white_alpha((al.clamp(0., 1.) * 255.) as u8);
        // the glow behind the record, in the mood's colour, breathing with the beat (gently: a calm look); its shadow
        if !crate::smooth::software() {
            // (software graphics: neither — smooth::software)
            ui::disc(p, c, None, &[(r * 0.8, fade(th.a, 0.16 + d.calm * 0.16)), (r * (2. + d.calm * 0.08), Color32::TRANSPARENT)]);
            ui::disc(p, c + vec2(r * 0.04, r * 0.11), None, &[(0., k(0.6)), ((r - 40.).max(0.), k(0.6)), (r + 60., k(0.))]);
        }
        // the arm's rest, beside the record
        let rest = c + (PIVOT + dir(REST.to_radians()) * 0.62 * TUBE) * r;
        let qr = 0.03 * r;
        ui::disc(p, rest + SHADOW * r * 0.02, None, &[(0., k(0.5)), (qr * 1.7, k(0.))]);
        ui::disc(p, rest, None, &[(0., grey(52.)), (qr - 0.5 * px, grey(30.)), (qr + 0.5 * px, Color32::TRANSPARENT)]);
        lit_ring(p, rest, qr - px, px, w(0.35));

        // the record, and the cover its label, with the spindle through its hole
        let ar = r * 0.665;
        vinyl(p, c, r, ar, d.turn, th.a, px);
        if pic.is_none_or(|(tex, _)| crate::smooth::seen(tex) < 1.) {
            plain_label(p, th, c, ar, d.turn, ppp);
        }
        if let Some((tex, uv)) = pic {
            ui::disc(p, c, Some((tex, uv, d.turn, ar)), &[(0., Color32::WHITE), (ar - 0.5 * px, Color32::WHITE), (ar + 0.5 * px, Color32::TRANSPARENT)]);
        }
        ui::disc(p, c, None, &[(ar * 0.8, k(0.)), (ar - 0.5 * px, k(0.22)), (ar + 0.5 * px, k(0.))]);
        p.circle_stroke(c, ar, Stroke::new(px * 1.2, k(0.55)));
        let hr = (r * 0.026).max(2.5);
        ui::disc(p, c, None, &[(0., k(0.92)), (hr - 0.5 * px, k(0.92)), (hr + 0.5 * px, k(0.))]);
        let sr = hr * 0.62;
        ui::disc(p, c, None, &[(0., grey(150.)), (sr - 0.5 * px, grey(92.)), (sr + 0.5 * px, Color32::TRANSPARENT)]);
        ui::disc(p, c + dir(LIGHT) * sr * 0.35, None, &[(0., w(0.75)), (sr * 0.45, w(0.))]);

        // the arm's base: its shadow, its side (a little depth), its top lit from the upper left, a ring cut in it
        let pv = c + PIVOT * r;
        let rb = 0.15 * r;
        ui::disc(p, pv + SHADOW * r * 0.035, None, &[(0., k(0.55)), (rb * 0.85, k(0.45)), (rb * 1.45, k(0.))]);
        ui::disc(p, pv + vec2(0.4, 0.9) * r * 0.014, None, &[(0., grey(14.)), (rb - 0.5 * px, grey(12.)), (rb + 0.5 * px, Color32::TRANSPARENT)]);
        ui::disc(p, pv, None, &[(0., grey(58.)), (rb * 0.62, grey(47.)), (rb - 1.5 * px, grey(36.)), (rb - 0.5 * px, grey(30.)), (rb + 0.5 * px, Color32::TRANSPARENT)]);
        lit_ring(p, pv, rb - 1.5 * px, 1.5 * px, w(0.45));
        p.circle_stroke(pv, rb * 0.62, Stroke::new(px, k(0.55)));
        p.circle_stroke(pv, rb * 0.62 + px, Stroke::new(px, w(0.07)));

        // the arm: swung from its rest toward the record, a tiny wobble with the groove while it's down on it; lifted, a
        // touch nearer (bigger) and its shadow further off and softer
        let down = d.swing.x * (1. - d.lift.x);
        let a = (REST + (PLAY - REST) * d.swing.x + 0.25 * d.turn.sin() * down).to_radians();
        let s = 1. + 0.025 * d.lift.x;
        let tip = pv + dir(a) * TUBE * r * s;
        let ha = a + BEND.to_radians();
        let stylus = tip + dir(ha) * HEAD * r * s;
        let back = (pv - dir(a) * 0.075 * r, pv - dir(a) * 0.215 * r);
        let tw = (0.026 * r).max(2.5);
        let (hw0, hw1) = (0.045 * r, 0.075 * r);
        let off = SHADOW * r * (0.012 + 0.035 * d.lift.x);
        let blur = px + r * 0.012 * (1. + 2. * d.lift.x);
        let shadow = |al: f32| move |_: f32| k(al);
        bar(p, back.0 + off, back.1 + off, (0.09 * r, 0.09 * r), blur, &shadow(0.35));
        bar(p, pv + off, tip + off, (tw, tw), blur, &shadow(0.42 - 0.15 * d.lift.x));
        bar(p, tip + off, stylus + off, (hw0, hw1), blur, &shadow(0.5 - 0.18 * d.lift.x));
        // (the metals across their width: a silver tube, a dark weight, a graphite headshell, the cartridge darker)
        let silver = |u: f32| grey((128. + 42. * u + 100. * (-((u - 0.4) / 0.22).powi(2)).exp()) * (1. - 0.3 * u.powi(8)));
        let weight = |u: f32| grey(30. + 14. * u + 70. * (-((u - 0.35) / 0.25).powi(2)).exp());
        let graphite = |u: f32| grey(34. + 14. * u + 46. * (-((u - 0.45) / 0.2).powi(2)).exp());
        let cart = |u: f32| grey(22. + 10. * u + 30. * (-((u - 0.5) / 0.2).powi(2)).exp());
        bar(p, pv, back.0, (tw * 0.9, tw * 0.9), px, &silver);
        bar(p, back.0, back.1, (0.085 * r, 0.085 * r), px, &weight);
        bar(p, back.0 + dir(a) * -0.045 * r, back.0 + dir(a) * -0.05 * r, (0.086 * r, 0.086 * r), px, &|_| k(0.45)); // (a ring cut in it)
        bar(p, pv, tip, (tw, tw), px, &silver);
        bar(p, tip - dir(ha) * 0.01 * r, stylus, (hw0, hw1), px, &graphite);
        bar(p, tip + dir(ha) * HEAD * r * s * 0.42, stylus - dir(ha) * 0.006 * r, (0.058 * r, 0.064 * r), px, &cart);
        // (the finger lift, out from its side away from the record)
        let side = vec2(-dir(ha).y, dir(ha).x);
        let side = if side.dot(stylus - c) < 0. { -side } else { side };
        let lift_at = stylus - dir(ha) * 0.03 * r + side * hw1 * 0.4;
        bar(p, lift_at, lift_at + side * 0.075 * r * s, (0.014 * r, 0.011 * r), px, &silver);
        // (the stylus: a glint at the cartridge's front, on the groove)
        ui::disc(p, stylus + dir(ha) * 0.004 * r, None, &[(0., w(0.9)), ((0.008 * r).max(1.5 * px), w(0.))]);
        // the cap over the pivot
        let cr = 0.052 * r;
        ui::disc(p, pv, None, &[(0., grey(196.)), (cr * 0.6, grey(152.)), (cr - 0.5 * px, grey(104.)), (cr + 0.5 * px, Color32::TRANSPARENT)]);
        ui::disc(p, pv + dir(LIGHT) * cr * 0.35, None, &[(0., w(0.7)), (cr * 0.4, w(0.))]);
    }
}

impl App {
    /// (the tests' look: Classic's arm — 1 on the record, 0 at its rest —, its lift, the record's speed)
    pub(crate) fn cover_log(&self) -> Vec<String> {
        let d = &self.ring.deck;
        if self.beat() != "Classic" {
            return Vec::new();
        }
        vec![format!("   classic arm {:.2} | lift {:.2} | speed {:.2}", d.swing.x, d.lift.x, d.speed.x)]
    }

    /// What the stage shows of a song ("Lyrics" until some other is kept: its cover by itself, having no words yet).
    pub fn view(&self) -> &'static str {
        match self.store.get("netherflow.view") {
            "Cover" => "Cover",
            "Visualiser" => "Visualiser",
            _ => "Lyrics",
        }
    }

    /// The ring's look, as kept.
    pub fn beat(&self) -> &'static str {
        let v = self.store.get("netherflow.beat");
        BEATS.iter().copied().find(|b| *b == v).unwrap_or("Wave")
    }

    /// The Cover view in the stage `mid`: the record on the left and the song's name beside it (a window taller than
    /// 5 : 4 — the record over the name), the ring round the record.
    /// Home's Now playing pressed, at the user's word ("add a smooth transition or animation when i click on the now playing
    /// song in home screen so that the lyrics or the visualizer or the cover has a nice smooth transition"): its cover
    /// flies from its place there into the stage, on one soft critically damped spring (no swing past), drawn over it as
    /// the stage's view comes in under (smooth.rs's fade). Where the stage shows the cover, it grows into the record's
    /// label, its corners rounding into the label's circle, its shadow sinking into the record as it lands — the label
    /// itself shown as it gets there; where it shows the words or the Visualiser, it grows toward the middle and melts
    /// into them as they come. Less motion: none.
    pub fn np_fly(&mut self, c: &Cx, room: &mut u32, mid: Rect, stage: u8) {
        let id = egui::Id::unique("np-fly");
        let Some((from, _)) = c.ctx.data(|d| d.get_temp::<(Rect, f64)>(id)) else { return };
        let Some(k) = fly_k(&c.ctx, self.t) else {
            c.ctx.data_mut(|d| d.remove::<(Rect, f64)>(id));
            self.note(format!("now playing flew in | stage {stage}"));
            return;
        };
        // (the frame it's pressed in, home's still shown: from the next)
        let (Some(song), false) = (self.pl.current.clone(), self.home) else { return };
        let ss = |x: f32| {
            let x = x.clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        let land = c.ctx.data(|d| d.get_temp::<(Pos2, f32)>(egui::Id::unique("np-land"))).filter(|_| stage == 3);
        let (to, round, a) = match land {
            Some((cen, r)) => (Rect::from_center_size(cen, vec2(2. * r, 2. * r)), r, 1. - ss((k - 0.9) / 0.09)), // (melting into the label under it at the last)
            None => {
                let s = 0.42 * mid.width().min(mid.height());
                (Rect::from_center_size(mid.center(), vec2(s, s)), 0.08 * s, 1. - ss((k - 0.3) / 0.55))
            }
        };
        if k >= 1. || a <= 0. {
            c.ctx.data_mut(|d| d.remove::<(Rect, f64)>(id));
            self.note(format!("now playing flew in | stage {stage}"));
            return;
        }
        c.ctx.request_repaint();
        let r = Rect::from_min_max(from.min.lerp(to.min, k), from.max.lerp(to.max, k));
        let rad = 10. + (round - 10.) * k;
        // (a soft shadow under it as it lifts off home, sinking into the stage as it lands)
        let lift = (k * (1. - k) * 4.).min(1.);
        crate::pages::shadow(&c.p, r.shrink(r.width() * 0.04), 0.06 * r.width(), 0.08 * r.height(), 0.16 * r.height(), 0.4 * a * lift);
        match big_cover(&mut self.covers, &c.ctx, &song, room) {
            Some((tex, uv)) => {
                c.p.add(egui::epaint::RectShape::filled(r, rad, Color32::WHITE.gamma_multiply(a)).with_texture(level(&c.p, tex, uv, r.width()), uv));
            }
            None => {
                c.p.rect_filled(r, rad, c.th.hair().gamma_multiply(a));
            }
        }
    }

    pub fn cover_view(&mut self, c: &Cx, room: &mut u32, mid: Rect, live: Option<&[u8; 512]>, dt: f32) {
        let (p, th) = (c.p.clone(), c.th);
        let Some(song) = self.pl.current.clone() else { return };
        let (small, large, gone) = self.stage_rooms(mid); // (a phone's, with its controls and without: the words as they are with them, the record growing as they go)
        let (sw, sh) = (small.width(), small.height());
        let wide = sw / sh >= 1.25;
        let sub_words = [song.artist.as_str(), song.album.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ");
        let (max, line) = ((0.055 * sh).clamp(26., 54.), (0.036 * sh).clamp(16., 34.));
        // the name: as large as the stage gives, smaller while it would take more than two lines' room
        let words = |d: f32| {
            let tw = if wide { (sw - 1.76 * d - 0.02 * sw).min(0.92 * sw).min(680.) } else { (0.92 * sw).min(680.) }.max(80.);
            let mut size = max;
            let lay = |size: f32| {
                let t = txt(&song.title, size, Fam::Lyr(2), th.ink).ls(-0.01).lh(size * 1.05).wrap(tw);
                if wide { t.galley(&p) } else { t.center().galley(&p) }
            };
            let mut g = lay(size);
            while g.size().y > max * 2.45 && size > 6. {
                size *= 0.96;
                g = lay(size);
            }
            (g, tw)
        };
        // (the record a little smaller while the words need the room: at full size they ran down over the timeline)
        let base = |sh: f32| if wide { (0.54 * sh).min(0.32 * sw) } else { (0.40 * sh).min(0.54 * sw) };
        let mut fit = 1f32;
        let (d, g, tw, text_h) = loop {
            let d = base(sh) * fit;
            let (g, tw) = words(d);
            let text_h = g.size().y + 10. + 16.8 + 0.022 * sh + 2.3 * line;
            let need = if wide { (1.76 * d).max(text_h) } else { 1.76 * d + text_h };
            if fit <= 0.55 || need <= sh - 24. {
                break (d, g, tw, text_h);
            }
            fit -= 0.07;
        };
        let (d, tw) = if large.height() > sh {
            // (as far as the words beside it, or under it, leave it room)
            let used = g.size().x.max(lbl(&sub_words, th.ink).width(&p).min(tw));
            let most = if wide { 0.98 * sw - used } else { large.height() - 24. - text_h } / 1.76;
            let big = base(large.height()).min(most).max(d);
            (egui::lerp(d..=big, gone), if wide { tw.min(0.98 * sw - 1.76 * big) } else { tw })
        } else {
            (d, tw)
        };
        let (center, text_at) = if wide {
            (pos2(mid.left() + 0.88 * d, mid.center().y), pos2(mid.left() + 1.76 * d + 0.02 * sw, mid.center().y - text_h * 0.5))
        } else {
            let top = mid.center().y - (1.76 * d + text_h) * 0.5;
            (pos2(mid.center().x, top + 0.88 * d), pos2(mid.center().x, top + 1.76 * d))
        };
        let style = self.beat();
        if style == "Classic" {
            // (Classic: the record on a turntable, the cover its label, the arm on it while a song plays — no ring)
            let pic = big_cover(&mut self.covers, &c.ctx, &song, room);
            self.ring.classic(&p, &th, center, d * 0.5, pic, self.playing, c.kick, dt, self.flow, c.ppp);
        } else {
            let r = d * 0.5 * (1. + c.kick * 0.055); // (it grows with the beat, the ring with it)
            self.ring.draw(&p, &th, center, r, style, c.kick, live, dt, self.flow);

            // the record: its shadow, its grooves and the sheen that shows it turning; the cover on it stays upright
            let k = |al: f32| Color32::from_black_alpha((al * 255.) as u8);
            // (software graphics: plainer — no wide soft shadow, one groove for the many: smooth::software)
            let soft = crate::smooth::software();
            if !soft {
                ui::disc(&p, center + vec2(0., 30.), None, &[(0., k(0.6)), ((r - 40.).max(0.), k(0.6)), (r + 60., k(0.))]);
            }
            p.circle_filled(center, r, Color32::from_rgb(0x14, 0x11, 0x11));
            ui::grooves(&p, center, r);
            const N: u32 = 72;
            let mut m = Mesh::default();
            for rr in [0.7 * r, r] {
                for i in 0..N {
                    let f = i as f32 / N as f32;
                    let al = if f < 0.12 { 1. - f / 0.12 } else if f < 0.5 { (f - 0.12) / 0.38 } else if f < 0.62 { 1. - (f - 0.5) / 0.12 } else { 0. };
                    m.colored_vertex(center + dir((30f32 - 90.).to_radians() + f * TAU + self.spin[2]) * rr, Color32::from_white_alpha((al * 0.12 * 255.) as u8));
                }
            }
            for i in 0..N {
                let j = (i + 1) % N;
                m.add_triangle(i, N + i, N + j);
                m.add_triangle(i, N + j, j);
            }
            p.add(Shape::mesh(m));
            p.circle_stroke(center, r - 0.5, Stroke::new(1., Color32::from_white_alpha(30)));
            let ar = r * 0.76;
            let pic = big_cover(&mut self.covers, &c.ctx, &song, room);
            if pic.is_none_or(|(tex, _)| crate::smooth::seen(tex) < 1.) {
                plain_label(&p, &th, center, ar, 0., c.ppp);
            }
            // (home's Now playing cover flying in to be this label: it shows as that lands on it — np_fly)
            c.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("np-land"), (center, ar)));
            let la = fly_k(&c.ctx, self.t).map_or(1., |k| ((k - 0.86) / 0.12).clamp(0., 1.));
            if let Some((tex, uv)) = pic {
                let wt = Color32::WHITE.gamma_multiply(la);
                ui::disc(&p, center, Some((tex, uv, 0., ar)), &[(0., wt), (ar - 0.5, wt), (ar + 0.5, Color32::TRANSPARENT)]);
            }
            if !soft {
                ui::disc(&p, center, None, &[((ar - 40.).max(0.), k(0.)), (ar - 0.5, k(0.3)), (ar + 0.5, k(0.))]); // (software graphics: its plain dark edge alone)
            }
            p.circle_stroke(center, ar + 1., Stroke::new(2., k(0.45)));
            p.circle_filled(center, ar * 0.05, th.bg); // (the spindle hole)
            p.circle_stroke(center, ar * 0.05 + 1.5, Stroke::new(3., Color32::from_white_alpha(36)));
        }

        // the words: the song's name, who by and the album
        let sub = lbl(&sub_words, th.ink(0.6)).max(tw);
        if wide {
            p.galley(text_at, g.clone(), th.ink);
            sub.paint(&p, pos2(text_at.x, text_at.y + g.size().y + 10. + 8.4), egui::Align2::LEFT_CENTER);
        } else {
            p.galley(text_at, g.clone(), th.ink);
            sub.paint(&p, pos2(text_at.x, text_at.y + g.size().y + 10. + 8.4), egui::Align2::CENTER_CENTER);
        }
        // the line being sung, under them (lyrics.rs)
        self.lyrics_cover_line(c, pos2(text_at.x, text_at.y + g.size().y + 10. + 16.8 + 0.022 * sh), tw, line, wide);
    }
}

/// How far home's Now playing cover has flown into the stage (np_fly): None when none is flying — or with less motion.
fn fly_k(ctx: &egui::Context, now: f64) -> Option<f32> {
    let (_, t0) = ctx.data(|d| d.get_temp::<(Rect, f64)>(egui::Id::unique("np-fly")))?;
    let k = crate::motion::settle(now - t0, FLY);
    (crate::cursor::motion() && k < 1.).then_some(k)
}

/// The Now playing cover's flight into the stage: its spring's period (seconds; there in about 1.3 times this).
const FLY: f32 = 0.8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_hears_and_keeps_its_shape() {
        // the spokes go once round, clockwise from the top, the two sides mirrored
        assert!((spoke(0) + PI / 2. - PI / 128.).abs() < 1e-6 && (spoke(127) - spoke(0) - 127. * PI / 64.).abs() < 1e-5);
        assert_eq!((fold(0), fold(63), fold(64), fold(127)), (0, 63, 63, 0));
        assert!((band_hz(0) - 40.).abs() < 1e-3 && (band_hz(64) - 16000.).abs() < 1.);
        // a level curve is closed and smooth: every point at its radius
        let pts = curve(pos2(100., 100.), |_| 50., 0.3);
        assert_eq!(pts.len(), 384);
        assert!(pts.iter().all(|q| ((*q - pos2(100., 100.)).length() - 50.).abs() < 0.1));
        // a loud low end lifts the bass bands, silence lets them fall; nothing leaves 0…1
        let mut ring = Ring::new();
        let mut f = [0u8; 512];
        f[..12].fill(230);
        for i in 0..30 {
            ring.hear(Some(&f), 1. / 60., i as f64 / 60.);
        }
        assert!(ring.bands[4] > 0.2 && ring.bands[60] < 0.01, "{:?}", &ring.bands[..8]);
        let was = ring.bands[4];
        for i in 0..60 {
            ring.hear(None, 1. / 60., 1. + i as f64 / 60.);
        }
        assert!(ring.bands[4] < was * 0.1 && ring.bands.iter().all(|v| (0. ..=1.).contains(v)));
        assert_eq!(grad(&[(0., Color32::BLACK), (1., Color32::WHITE)], 0.5), Color32::from_rgb(128, 128, 128));
    }

    #[test]
    fn classics_arm_lifts_before_it_swings_and_sets_down() {
        let dt = 1. / 60.;
        let mut d = Deck::new();
        // shown with a song playing: the arm on the record at once, the record at speed
        d.step(true, 0., dt, 0., true);
        assert_eq!((d.swing.x, d.lift.x, d.speed.x), (1., 0., 1.));
        let mut t = 0f64;
        for on in [false, true] {
            // paused (then played): it lifts first, swings only lifted — never across the record low —, sets down at its
            // end, all in about a second; the record eases to a stop (back up to speed)
            let mut seen = Vec::new();
            for _ in 0..90 {
                t += dt as f64;
                d.step(on, 0., dt, t, true);
                seen.push((d.swing.x, d.lift.x));
            }
            let (from, to) = if on { (0., 1.) } else { (1., 0.) };
            assert!(seen[3].0 == from && seen[3].1 > 0.05, "lifting first: {:?}", &seen[..4]);
            assert!(seen.iter().all(|&(s, l)| (s - from).abs() < 0.06 || (s - to).abs() < 0.06 || l > 0.4), "never across it low: {seen:?}");
            assert!(seen.iter().position(|&(s, l)| s == to && l == 0.).is_some_and(|i| i < 75), "there and set down in 1.25 s: {seen:?}");
            assert!((d.speed.x - to).abs() < 0.01, "{}", d.speed.x);
        }
        // less motion: simply placed
        d.step(false, 0., dt, t + dt as f64, false);
        assert_eq!((d.swing.x, d.lift.x), (0., 0.));
        // the arm's rest and its head there clear of the record, its stylus on it in the outer grooves, never over the label
        let at = |deg: f32| {
            let tip = PIVOT + dir(deg.to_radians()) * TUBE;
            (tip, tip + dir((deg + BEND).to_radians()) * HEAD)
        };
        let (_, rest) = at(REST);
        let (tip, stylus) = at(PLAY);
        assert!((PIVOT + dir(REST.to_radians()) * 0.62 * TUBE).length() > 1.05 && rest.length() > 1.12);
        assert!((0.8..0.95).contains(&stylus.length()) && tip.length() > 0.8, "{} {}", stylus.length(), tip.length());
    }

    #[test]
    fn liquids_gloss_is_cut_where_it_leaves_the_liquid() {
        // a line just inside a round edge, moved up and left: it pokes out at the upper left — one stretch left inside,
        // both its ends on the edge itself, none of it past it
        let c = pos2(0., 0.);
        let edge = curve(c, |_| 100., 0.);
        let line: Vec<Pos2> = curve(c, |_| 98., 0.).into_iter().map(|q| q - vec2(3., 3.)).collect();
        let runs = clip_inside(c, &edge, &line).expect("part of it is outside");
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        for q in [run[0], run[run.len() - 1]] {
            assert!(((q - c).length() - 100.).abs() < 0.15, "cut on the edge: {q:?} at {}", (q - c).length());
        }
        // (outside where cos + sin < −0.643: 126° of the 360, so about 250 of its 384 points are left)
        assert!(run.iter().all(|q| (*q - c).length() < 100.15));
        assert!((240..260).contains(&run.len()), "{}", run.len());
        // (all of it inside: nothing cut)
        assert!(clip_inside(c, &edge, &curve(c, |_| 80., 0.)).is_none());
    }
    // (run by name, --ignored: what Classic's record costs to make, and every corner of it at a few turns, as a number
    // to compare two builds by: NF_OUT the file it's written to)
    #[test]
    #[ignore]
    fn bench_vinyl() {
        use std::hash::{Hash, Hasher};
        let ctx = egui::Context::default();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut took = std::time::Duration::ZERO;
        for k in 0..2000u32 {
            // (two sizes and two tints, held for runs of frames as on screen)
            let (r, tint) = ([310., 190.][(k / 500) as usize % 2], [Color32::from_rgb(200, 40, 60), Color32::from_rgb(30, 160, 220)][(k / 700) as usize % 2]);
            let out = ctx.run_ui(Default::default(), |ui| {
                let at = std::time::Instant::now();
                vinyl(ui.painter(), pos2(500., 400.), r, r * 0.665, k as f32 * 0.0581, tint, 1.);
                took += at.elapsed();
            });
            for s in &out.shapes {
                if let Shape::Mesh(m) = &s.shape {
                    m.indices.hash(&mut h);
                    for v in &m.vertices {
                        (v.pos.x.to_bits(), v.pos.y.to_bits(), v.color.to_array()).hash(&mut h);
                    }
                }
            }
        }
        let said = format!("record: {:.1} us a frame, corners {:016x}\n", took.as_secs_f64() * 1e6 / 2000., h.finish());
        std::fs::write(std::env::var("NF_OUT").unwrap(), said).unwrap();
    }
}
