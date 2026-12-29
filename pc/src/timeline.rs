// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The timeline under the stage (the page's drawSpec): where the song is, in one of twenty looks (Settings › Timeline),
//! each with a playhead of its own. level(x): the music's spectrum along the bar (bass on the left) over a gentle idle
//! wave — all there is while paused; kick: the beat right now (0…1). Drawn as the page's canvas draws them, line for
//! line; a canvas glow is here the same shape again, soft-edged, under the thing that glows.

use crate::cover::{add, dice};
use crate::ui::{self, fade, mix, txt, Fam, Th};
use crate::App;
use eframe::egui::epaint::{Mesh, RectShape, StrokeKind};
use eframe::egui::{pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2};
use std::f32::consts::{PI, TAU};

pub const BARS: &[&str] = &[
    "Spectrum", "Aurora", "Prism", "Constellation", "Fuse", "Skyline", "Liquid", "Chapters", "Vinyl", "Pulse", "Ribbon", "Ruler", "Comet", "String", "Arc", "Scope", "Brush", "Film", "Waveform",
];

/// What the looks remember from one frame to the next.
pub struct Timeline {
    hist: [f32; 512], // (Pulse: the beats of the song so far, by place; whose they are; the last frame's beat)
    song: String,
    kick: f32,
    stars: (f32, Vec<[f32; 4]>), // (Constellation, made for a width: x, y, size, twinkle)
    city: (f32, Vec<[f32; 4]>),  // (Skyline, made for a width: x, width, height, its windows' dice)
    sparks: Vec<[f32; 6]>,       // (Fuse: x, y, speed across and down, life left, colour — the accent 0, the ink 1)
    spin: f32,                   // (Vinyl)
    seed: u32,
    water: Water,                                   // (Liquid)
    modes: [[f32; 2]; 10],                          // (String: each of its modes' swing now, and a quarter-turn on)
    bolt: (f32, Vec<f32>, Vec<f32>, Vec<[f32; 2]>), // (Arc: when its path was made, the path, the one before, a fork)
    rec: ([f32; 512], String),                      // (Scope, Brush, Waveform: how loud the song was where it's been, whose)
    load: f32,                                      // (Brush: the music's strength now, eased — the paint laid never jumps)
}

/// A frame's facts: the bar's place, how far the song is (0…1), whether it plays, the beat, the clock (ms) and the
/// frame's share of it, the music along the bar, the song's length and which song, its cover (Vinyl).
pub struct Now<'a> {
    pub r: Rect,
    pub frac: f32,
    pub playing: bool,
    pub kick: f32,
    pub ms: f32,
    pub dt: f32,
    pub level: &'a dyn Fn(f32) -> f32,
    pub dur: f64,
    pub id: &'a str,
    pub art: Option<(TextureId, Rect)>,
    pub parts: &'a [(String, f64, f64, bool)], // (Chapters: the song map's rows — name, start, end in seconds, a break — lyrics.rs)
}

// (a canvas shadow: the shape again, soft-edged, under it)
pub(crate) fn halo(p: &Painter, r: Rect, round: f32, c: Color32, blur: f32) {
    p.add(RectShape::filled(r.expand(blur * 0.15), round + blur * 0.15, fade(c, 0.6)).with_blur_width(blur));
}
// (a box — a dot, with its corners as round as it is wide — and its glow: the colour, how far)
fn bar(p: &Painter, r: Rect, round: f32, col: Color32, glow: Option<(Color32, f32)>) {
    if let Some((g, b)) = glow {
        halo(p, r, round, g, b);
    }
    p.rect_filled(r, round, col);
}
// (a line, and its glow: itself twice more underneath, wide and faint)
pub(crate) fn lit(p: &Painter, pts: Vec<Pos2>, width: f32, col: Color32, glow: Option<(Color32, f32)>) {
    if let Some((g, b)) = glow {
        p.add(Shape::line(pts.clone(), Stroke::new(width + b, fade(g, 0.1))));
        p.add(Shape::line(pts.clone(), Stroke::new(width + b * 0.45, fade(g, 0.22))));
    }
    p.add(Shape::line(pts, Stroke::new(width, col)));
}
// (four corners, each its own colour)
fn quad(p: &Painter, pts: [Pos2; 4], cols: [Color32; 4]) {
    let mut m = Mesh::default();
    for (at, c) in pts.into_iter().zip(cols) {
        m.colored_vertex(at, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}
// (a soft band drawn a column at a time — its top, middle and bottom, the middle's colour and the edges' — joined to the
// column before)
fn column(m: &mut Mesh, top: Pos2, mid: Pos2, bot: Pos2, c: Color32, edge: Color32) {
    let i = m.vertices.len() as u32;
    m.colored_vertex(top, edge);
    m.colored_vertex(mid, c);
    m.colored_vertex(bot, edge);
    if i >= 3 {
        for [a, b, c] in [[i - 3, i - 2, i + 1], [i - 3, i + 1, i], [i - 2, i - 1, i + 2], [i - 2, i + 2, i + 1]] {
            m.add_triangle(a, b, c);
        }
    }
}
/// Brush's paint at `t` along the bar (0 to 1): the bins the playhead has laid, and from the start of the one it's
/// laying on, that one's paint — never a bin still to come, so the head never sinks and pops back.
fn brush_ink(rec: &[f32; 512], frac: f32, t: f32) -> f32 {
    let bi = ((frac * 512.) as usize).min(511);
    let f = t.clamp(0., 1.) * 511.;
    if f >= bi as f32 {
        return rec[bi];
    }
    let i = f as usize;
    rec[i] + (rec[i + 1] - rec[i]) * (f - i as f32)
}

// (a number 0…1 fixed for `i`: the dust's places, the waveform's sketch)
fn hash(i: u32) -> f32 {
    (i.wrapping_mul(2_654_435_761).rotate_right(13).wrapping_mul(2_246_822_519) >> 8) as f32 / (1u32 << 24) as f32
}
// (CSS's hsl(): hue in degrees, the rest 0…1)
fn hsl(h: f32, s: f32, l: f32) -> Color32 {
    let a = s * l.min(1. - l);
    let f = |n: f32| {
        let k = (n + h / 30.) % 12.;
        ((l - a * (k - 3.).min(9. - k).clamp(-1., 1.)) * 255.) as u8
    };
    Color32::from_rgb(f(0.), f(8.), f(4.))
}
// (Chapters: the parts along a bar `w` wide — each one's name, its two ends, whether it's a break — and the one `px` is
// in, as the page's; one nameless part the whole way when there's no map)
fn chapters(parts: &[(String, f64, f64, bool)], dur: f64, w: f32, px: f32) -> (Vec<(&str, f32, f32, bool)>, usize) {
    let x = |t: f64| (t / dur.max(1.)) as f32 * w;
    let mut v: Vec<_> = parts.iter().map(|(name, t, e, brk)| (name.as_str(), x(*t).max(0.), x(*e).min(w), *brk)).collect();
    if v.is_empty() {
        v.push(("", 0., w, false));
    }
    let cur = v.iter().position(|c| px >= c.1 && px < c.2).unwrap_or(v.len() - 1);
    (v, cur)
}

/// Liquid's water: a height field along the bar — each column's rise over the still level (px, up) and its speed — moved
/// by the wave equation, with surface tension (the short ripples stiffer and quicker), damping and a little viscosity
/// (the short ones die first). It fills to the playhead, the glass at its left and the playhead its two walls; a push of
/// the window tilts what the walls hold, so the water sloshes.
#[derive(Default)]
struct Water {
    h: Vec<f32>,
    v: Vec<f32>,
    acc: Vec<f32>,
    dx: f32,
    end: usize,                // (the columns holding water: those before the playhead)
    left: f32,                 // (time not yet stepped)
    frac: f32,
    kick: f32,
    tilt: f32,                 // (the slope the window's push asks of the surface)
    win: Option<(Pos2, Vec2)>, // (the window's place last frame, and its speed)
    song: String,
}

const WAVE: f32 = 230.; // (the waves' speed, px/s)
const TENSION: f32 = 520.; // (surface tension: how stiff the shortest ripples are, 1/s²)
const STEP: f32 = 1. / 240.;

impl Water {
    /// Columns about 4 px apart for a bar `w` wide; a new width starts still.
    fn fit(&mut self, w: f32) {
        let n = ((w / 4.).round() as usize).clamp(3, 480);
        if self.h.len() != n {
            (self.h, self.v, self.acc) = (vec![0.; n], vec![0.; n], vec![0.; n]);
        }
        self.dx = w / (n - 1) as f32;
    }
    /// A drop landing at `x` (px), `s` hard, `wide` px across — its volume taken from the rest, so the level holds.
    fn poke(&mut self, x: f32, s: f32, wide: f32) {
        let n = self.end.max(1);
        let mut sum = 0.;
        for i in 0..n {
            let d = (i as f32 * self.dx - x) / wide;
            let k = s * (-d * d).exp();
            self.v[i] -= k;
            sum += k;
        }
        for v in &mut self.v[..n] {
            *v += sum / n as f32;
        }
    }
    /// The water `dt` s on: fixed small steps (symplectic Euler), the walls mirrors tilted by the window's push.
    fn run(&mut self, dt: f32) {
        let n = self.end;
        for i in n..self.h.len() {
            (self.h[i], self.v[i]) = (0., 0.);
        }
        if n < 3 {
            return;
        }
        let (dx, s) = (self.dx, self.tilt);
        let (c2, damp) = (WAVE * WAVE / (dx * dx), (-1.1 * STEP).exp());
        self.left = (self.left + dt.min(0.05)).min(0.05);
        while self.left >= STEP {
            self.left -= STEP;
            let h = &self.h;
            // (past the walls: the surface mirrored, leaning as the push asks)
            // (mirrored half a column out, so no water is made or lost at a wall)
            let g = |i: isize| -> f32 {
                if i < 0 {
                    h[(-i - 1) as usize] + (2 * i + 1) as f32 * dx * s
                } else if i >= n as isize {
                    let k = i - n as isize + 1;
                    h[n - k as usize] + (2 * k - 1) as f32 * dx * s
                } else {
                    h[i as usize]
                }
            };
            for i in 0..n {
                let k = i as isize;
                let (l, r, hh) = (g(k - 1), g(k + 1), h[i]);
                let bend = g(k - 2) - 4. * l + 6. * hh - 4. * r + g(k + 2);
                let vl = self.v[i.saturating_sub(1)];
                let vr = self.v[(i + 1).min(n - 1)];
                self.acc[i] = c2 * (l + r - 2. * hh) - TENSION * bend + 14. * (vl + vr - 2. * self.v[i]);
            }
            for i in 0..n {
                self.v[i] = (self.v[i] + self.acc[i] * STEP) * damp;
                self.h[i] = (self.h[i] + self.v[i] * STEP).clamp(-6., 6.);
            }
        }
    }
    /// The surface's rise at `x` px along the bar.
    fn at(&self, x: f32) -> f32 {
        let f = (x / self.dx).max(0.);
        let i = (f as usize).min(self.h.len() - 1);
        let j = (i + 1).min(self.end.max(1) - 1).min(self.h.len() - 1);
        self.h[i] + (self.h[j] - self.h[i]) * (f - i as f32).min(1.)
    }
}

impl Timeline {
    pub fn new() -> Self {
        Self {
            hist: [0.; 512],
            song: String::new(),
            kick: 0.,
            stars: (0., Vec::new()),
            city: (0., Vec::new()),
            sparks: Vec::new(),
            spin: 0.,
            seed: 0x2545_f491,
            water: Water::default(),
            modes: [[0.; 2]; 10],
            bolt: (0., Vec::new(), Vec::new(), Vec::new()),
            rec: ([0.; 512], String::new()),
            load: 0.,
        }
    }

    fn rnd(&mut self) -> f32 {
        dice(&mut self.seed)
    }

    /// `draw` — or, `still` (App::line_still), its shapes kept, drawn afresh only when it would look different: drawn each
    /// frame, its idle wave (Fuse's sparks, Ribbon's sway) kept the window drawing with nothing else moving, and a phone's
    /// home awake.
    pub fn show(&mut self, p: &Painter, th: &Th, style: &str, still: bool, n: Now) {
        use crate::smooth;
        use eframe::egui;
        let key = still.then(|| smooth::key(&(n.frac, n.r, p.clip_rect(), p.opacity(), th.a, th.b, th.ink, style, n.dur, n.id, n.art.map(|a| (a, smooth::seen(a.0))), n.parts)));
        let (ctx, kept, layer) = (p.ctx().clone(), egui::Id::unique("timeline-still"), p.layer_id());
        type Kept = (u64, Vec<egui::epaint::ClippedShape>);
        match key.zip(ctx.data(|m| m.get_temp::<Kept>(kept))).filter(|(k, c)| c.0 == *k) {
            Some((_, (_, shapes))) => ctx.graphics_mut(|g| {
                let l = g.entry(layer);
                for s in shapes {
                    l.add(s.clip_rect, s.shape);
                }
            }),
            None => {
                let from = ctx.graphics(|g| g.get(layer).map_or(0, |l| l.next_idx().0));
                self.draw(p, th, style, n);
                let shapes = key.map(|k| (k, ctx.graphics(|g| g.get(layer).map_or(Vec::new(), |l| l.all_entries().skip(from).cloned().collect()))));
                ctx.data_mut(|m| match shapes {
                    Some(s) => drop(m.insert_temp::<Kept>(kept, s)),
                    None => m.remove::<Kept>(kept),
                });
            }
        }
    }

    pub fn draw(&mut self, p: &Painter, th: &Th, style: &str, n: Now) {
        // (the page's canvas: nothing of it outside its own box — but Fuse's sparks, flying up over the stage: free)
        let (free, p) = (p, &p.with_clip_rect(n.r.intersect(p.clip_rect())));
        let (w, h) = (n.r.width(), n.r.height());
        let (mid, px) = (h / 2., n.frac * w);
        let o = n.r.min.to_vec2();
        let at = |x: f32, y: f32| pos2(x, y) + o;
        let rc = |x: f32, y: f32, rw: f32, rh: f32| Rect::from_min_size(at(x, y), vec2(rw.max(0.), rh.max(0.)));
        let sq = |x: f32, y: f32, r: f32| Rect::from_center_size(at(x, y), vec2(2. * r, 2. * r));
        let (a, b, ink, kick, now, live, level) = (th.a, th.b, th.ink, n.kick, n.ms, n.playing, n.level);
        let white = Color32::from_white_alpha;
        let loud = || (0..8).map(|i| level(w * (i as f32 + 0.5) / 8.)).sum::<f32>() / 8.; // (the music's whole strength now)
        // (Scope, Brush, Waveform: how loud the song was where the playhead passed, kept for the song)
        if matches!(style, "Scope" | "Brush" | "Waveform") {
            if self.rec.1 != n.id {
                self.rec = ([0.; 512], n.id.to_string());
            }
            if live {
                let bi = ((n.frac * 512.) as usize).min(511);
                let v = (loud() * 0.8 + kick * 0.3).min(1.);
                self.load += (v - self.load) * (1. - (-n.dt / 0.09).exp());
                // (Brush: its bin holds the eased level as it is now, so the head reads the same paint it lays)
                self.rec.0[bi] = if style == "Brush" { self.load } else { self.rec.0[bi].max(v) };
            }
        }
        let rec = self.rec.0;
        let rec_at = |x: f32| {
            let f = (x / w.max(1.)).clamp(0., 1.) * 511.;
            let i = f as usize;
            rec[i] + (rec[(i + 1).min(511)] - rec[i]) * (f - i as f32)
        };
        match style {
            // a glass tube filling with water: a real surface (the wave equation, with surface tension), rippling on each
            // beat and where the song is moved to, sloshing when the window is pushed; lit from above, the light
            // catching its surface and gathering on the bottom under each crest
            "Liquid" => {
                let (lh, y0) = (12., mid - 6.);
                let tube = rc(0.5, y0, w - 1., lh);
                p.rect_filled(tube, 6., th.ink(0.05));
                let (r1, r2, r3) = (self.rnd(), self.rnd(), self.rnd());
                let wa = &mut self.water;
                wa.fit(w);
                let nose = 4f32.min(px / 2.); // (the water's front, rounded as a slug of it in a tube is)
                if wa.song != n.id {
                    // (a new song: the tube empties, the water still)
                    wa.song = n.id.to_string();
                    wa.h.fill(0.);
                    wa.v.fill(0.);
                    wa.frac = n.frac;
                }
                wa.end = if px - nose < 0. { 0 } else { (((px - nose) / wa.dx) as usize + 1).min(wa.h.len()) };
                let jump = (n.frac - wa.frac) * n.dur as f32;
                if jump.abs() > 1.5 {
                    // (moved along the song: a surge from the new front)
                    wa.poke(px - 8., -45., 6.); // (the water arriving: ripples running back from the front)
                }
                wa.frac = n.frac;
                if live {
                    if kick > 0.3 && kick - wa.kick > 0.12 {
                        wa.poke((0.1 + 0.85 * r1) * px, 25. + 45. * kick, 4. + 5. * r2); // (a beat: a drop somewhere in it)
                    }
                    wa.poke(px - 6. - r3 * 14., (r2 - 0.5) * level(px) * 9. * n.dt * 60., 3.); // (the music stirring its front)
                }
                wa.kick = kick;
                // (the window pushed: what the walls hold leans against the push, then sloshes back)
                if let Some(o) = p.ctx().input(|i| i.viewport().outer_rect).map(|r| r.min) {
                    let dt = n.dt.max(1e-3);
                    let (vel, push) = wa.win.map_or((Vec2::ZERO, 0.), |(was, v0)| ((o - was) / dt, ((o - was) / dt - v0).x / dt));
                    wa.win = Some((o, vel));
                    let want = (-push / 30_000.).clamp(-1., 1.) * 2.5 / px.max(30.); // (at most 2.5 px higher at one end)
                    wa.tilt += (want - wa.tilt) * (1. - (-dt / 0.06).exp());
                }
                wa.run(n.dt);
                if wa.v[..wa.end].iter().map(|v| v.abs()).sum::<f32>() > 1. || wa.tilt.abs() > 1e-4 {
                    p.ctx().request_repaint(); // (still moving while paused: it settles by itself)
                }
                if px > 1. {
                    let wa = &self.water;
                    let rest = y0 + 3.5;
                    let tint = |x: f32| mix(fade(b, 0.85), fade(a, 0.95), (x / px).min(1.));
                    // (the glass's inside, half its height at x: round at both ends)
                    let inside = |x: f32| {
                        let (e, r) = ((x - 1.).min(w - 1. - x), 5.5f32);
                        if e <= 0. { 0. } else { (r * r - (r - e).max(0.).powi(2)).sqrt() }
                    };
                    // (along it: each column's place and rise, then the front's round nose)
                    let mut xs: Vec<(f32, f32)> = (0..wa.end).map(|i| ((i as f32 * wa.dx).max(1.), 0.)).collect();
                    let x0 = px - nose;
                    xs.extend((1..=6).map(|j| {
                        let t = j as f32 / 6. * PI / 2.;
                        (x0 + nose * t.sin(), nose * (1. - t.cos()))
                    }));
                    let curve = |x: f32| {
                        let i = (x / wa.dx) as usize;
                        let (l, r) = (wa.at((i.max(1) - 1) as f32 * wa.dx), wa.at((i + 1) as f32 * wa.dx));
                        let c = wa.at(x);
                        ((l - c) - (c - r)) / (wa.dx * wa.dx) // (its bend: under a crest, the light focused)
                    };
                    let mut m = Mesh::default();
                    let mut glint = Mesh::default();
                    let mut top = Vec::with_capacity(xs.len());
                    for &(x, drop) in &xs {
                        let hh = inside(x);
                        let bot = mid + hh - 0.3 - drop;
                        let surf = ((rest - wa.at(x)).max(mid - hh + 0.3) + drop).min(bot);
                        let t = tint(x);
                        m.colored_vertex(at(x, surf), mix(t, white(255), 0.3));
                        m.colored_vertex(at(x, (surf + 1.8).min(bot)), t);
                        m.colored_vertex(at(x, bot), mix(t, Color32::BLACK, 0.4)); // (deeper, darker)
                        let focus = (-curve(x) * 12.).clamp(0., 1.) * (1. - drop / nose.max(1.));
                        glint.colored_vertex(at(x, (bot - 2.6).max(surf)), Color32::TRANSPARENT);
                        glint.colored_vertex(at(x, bot), white((focus * 140.) as u8));
                        top.push(at(x, surf));
                    }
                    for k in 0..xs.len().saturating_sub(1) as u32 {
                        let (i, j) = (3 * k, 3 * k + 3);
                        for r in 0..2 {
                            m.add_triangle(i + r, j + r, j + r + 1);
                            m.add_triangle(i + r, j + r + 1, i + r + 1);
                        }
                        let (i, j) = (2 * k, 2 * k + 2);
                        glint.add_triangle(i, j, j + 1);
                        glint.add_triangle(i, j + 1, i + 1);
                    }
                    // its glow, through the glass just ahead of it
                    let ahead = [fade(a, 0.4), Color32::TRANSPARENT, Color32::TRANSPARENT, fade(a, 0.4)];
                    quad(&p.with_clip_rect(tube.intersect(p.clip_rect())), [at(px, y0), at(px + 10., y0), at(px + 10., y0 + lh), at(px, y0 + lh)], ahead);
                    p.add(Shape::mesh(m));
                    p.add(Shape::mesh(glint));
                    // (its surface catching the light: brightest where it faces the glow ahead)
                    let spec: Vec<f32> = (0..wa.end.max(1)).map(|i| ((0.5 - (wa.at((i + 1) as f32 * wa.dx) - wa.at((i.max(1) - 1) as f32 * wa.dx)) / (2. * wa.dx) * 5.).clamp(0., 1.)).powi(2)).collect();
                    let (ox, dx) = (o.x, wa.dx);
                    p.add(Shape::line(top, eframe::egui::epaint::PathStroke::new_uv(1.1, move |_, q| {
                        let s = spec[(((q.x - ox) / dx).round().max(0.) as usize).min(spec.len() - 1)];
                        Color32::from_white_alpha((45. + 150. * s) as u8)
                    })));
                    // (no bubbles drifting in it: clutter, taken out 22 Dec)
                }
                p.rect_stroke(tube, 6., Stroke::new(1., th.ink(0.22)), StrokeKind::Middle);
                p.rect_filled(rc(6., y0 + 1., w - 12., 1.), 0., white(26)); // the glass's own shine
            }
            // the song in its sections (intro, verse, chorus…: the song map's rows), each filling as it plays, the one
            // playing named above it — one part when it has no map
            "Chapters" => {
                let (ty, gap) = (mid + 5., 3.);
                let (parts, cur) = chapters(n.parts, n.dur, w, px);
                let last = parts.len() - 1;
                let start = |k: usize| parts[k].1 + if k == 0 { 0. } else { gap / 2. };
                for (k, c) in parts.iter().enumerate() {
                    let x0 = start(k);
                    let (cw, hh) = ((c.2 - if k == last { 0. } else { gap / 2. } - x0).max(2.), if k == cur { 6. } else { 4. });
                    p.rect_filled(rc(x0, ty - hh / 2., cw, hh), hh / 2., th.ink(if c.3 { 0.08 } else { 0.16 }));
                    let fill = (px - x0).clamp(0., cw);
                    if fill > 0. {
                        bar(p, rc(x0, ty - hh / 2., fill.max(hh), hh), hh / 2., if c.3 { fade(a, 0.45) } else { a }, (k == cur).then_some((a, 10.)));
                    }
                }
                if !parts[cur].0.is_empty() {
                    let g = txt(parts[cur].0, 9., Fam::Mono, a).w(500.).ls(1.5 / 9.).up().galley(p);
                    let base = g.rows.first().map_or(7., |r| r.pos.y + r.glyphs.first().map_or(7., |x| x.pos.y));
                    let lx = start(cur).max(0.).min(w - g.size().x);
                    p.galley(at(lx, ty - 9. - base), g, a);
                }
                bar(p, sq(px, ty, 3.5 + kick), 3.5 + kick, ink, Some((a, 12. + kick * 10.)));
            }
            // a groove, and riding it a little record with the song's cover, spinning while it plays
            "Vinyl" => {
                p.rect_filled(rc(0., mid - 2., w, 1.), 0., th.ink(0.16));
                p.rect_filled(rc(0., mid + 1., w, 1.), 0., th.ink(0.16));
                if px > 0. {
                    bar(p, rc(0., mid - 1., px, 2.), 0., a, None); // (no glow, at the user's word)
                }
                let r = 15f32.min(h / 2. - 2.);
                let c = at(px.clamp(r + 1., (w - r - 1.).max(r + 1.)), mid);
                if live {
                    self.spin += 0.035 * n.dt * 60.; // (about 33 turns a minute)
                }
                let black = Color32::from_rgb(0x0d, 0x0c, 0x0e);
                bar(p, Rect::from_center_size(c, vec2(2. * r, 2. * r)), r, black, None);
                for groove in [r * 0.93, r * 0.82] {
                    p.circle_stroke(c, groove, Stroke::new(0.8, white(18)));
                }
                match n.art {
                    Some((tex, uv)) => {
                        if crate::smooth::seen(tex) < 1. {
                            p.circle_filled(c, r * 0.7, a); // (under a cover just come, fading in: smooth.rs)
                        }
                        ui::disc(p, c, Some((tex, uv, self.spin, r * 0.7)), &[(0., Color32::WHITE), (r * 0.7 - 0.5, Color32::WHITE), (r * 0.7 + 0.5, Color32::TRANSPARENT)])
                    }
                    None => {
                        p.circle_filled(c, r * 0.7, a);
                    }
                }
                p.circle_filled(c, 1.3, black); // the spindle hole
                let glint = (0..=8).map(|k| c + vec2((-2.4 + 0.1 * k as f32).cos(), (-2.4 + 0.1 * k as f32).sin()) * (r - 1.5)).collect();
                p.add(Shape::line(glint, Stroke::new(1.2, white(56))));
                p.circle_stroke(c, r, Stroke::new(1., fade(a, 0.7)));
            }
            // a heartbeat trace: a spike for each beat of the song as it played, a live blip at the head
            "Pulse" => {
                if self.song != n.id {
                    self.song = n.id.to_string();
                    self.hist = [0.; 512];
                }
                let nb = self.hist.len();
                let bi = ((n.frac * nb as f32) as usize).min(nb - 1);
                if live && kick > 0.3 && kick - self.kick > 0.12 {
                    self.hist[bi] = self.hist[bi].max(kick); // (a beat landing: one spike)
                }
                self.kick = kick;
                p.rect_filled(rc(px + 10., mid - 0.6, w - px - 10., 1.2), 0., th.ink(0.2));
                let mut pts = vec![at(0., mid)];
                for (i, &e) in self.hist[..bi].iter().enumerate() {
                    if e > 0.08 {
                        let (x, sp) = (i as f32 / nb as f32 * w, e * h * 0.42);
                        pts.extend([at(x, mid), at(x + 0.7, mid - sp), at(x + 1.5, mid + sp * 0.45), at(x + 2.1, mid)]);
                    }
                }
                let sp = (0.25 + kick) * h * 0.38; // (now)
                pts.extend([at(px - 9., mid), at(px - 6., mid - sp * 0.25), at(px - 4.5, mid), at(px - 3., mid - sp), at(px - 1., mid + sp * 0.5), at(px, mid)]);
                lit(p, pts, 1.4, a, Some((a, 8.)));
                bar(p, sq(px, mid, 2.6), 2.6, ink, Some((a, 14. + kick * 10.)));
            }
            // two strands twisting round each other, swelling with the music
            "Ribbon" => {
                let ph = now / 650.;
                let amp = |x: f32| (3.5 + level(x) * 9.) * (x * 0.045 - ph).sin();
                for played in [false, true] {
                    let (x0, x1) = if played { (0., px) } else { (px, w) };
                    if x1 - x0 < 1. {
                        continue;
                    }
                    let p = &p.with_clip_rect(rc(x0, 0., x1 - x0, h).intersect(p.clip_rect()));
                    let mut x = (x0 / 10.).floor() * 10.;
                    while x < x1 {
                        p.line_segment([at(x, mid - amp(x)), at(x, mid + amp(x))], Stroke::new(1., fade(th.ink, if played { 0.3 } else { 0.09 })));
                        x += 10.;
                    }
                    for (sign, col) in [(1., a), (-1., b)] {
                        let pts = (0..).map(|k| x0 + 3. * k as f32).take_while(|x| *x <= x1 + 3.).map(|x| at(x, mid + sign * amp(x))).collect();
                        if played {
                            lit(p, pts, 1.8, col, Some((col, 6.)));
                        } else {
                            lit(p, pts, 1.1, th.ink(0.2), None);
                        }
                    }
                }
                halo(p, sq(px, mid, 5.), 5., a, 14. + kick * 10.);
                p.add(Shape::convex_polygon(vec![at(px, mid - 6.), at(px + 4., mid), at(px, mid + 6.), at(px - 4., mid)], ink, Stroke::NONE));
            }
            // a studio ruler: ticks, a mark and the time at every minute, an editor's playhead
            "Ruler" => {
                let base = h - 7.;
                let (mut x, mut i) = (0., 0);
                while x < w {
                    let tick = if i % 10 == 0 { 11. } else if i % 5 == 0 { 7. } else { 4. } * if (x - px).abs() < 30. { 1. + level(x) * 0.8 } else { 1. };
                    p.rect_filled(rc(x, base - tick, 1., tick), 0., if x < px { a } else { th.ink(0.28) });
                    x += 6.;
                    i += 1;
                }
                p.rect_filled(rc(0., base, w, 1.), 0., th.ink(0.2));
                p.rect_filled(rc(0., base - 0.25, px, 1.5), 0., a);
                let mut m = 1.;
                while n.dur > 60. && m * 60. < n.dur - 10. {
                    let x = (m * 60. / n.dur) as f32 * w;
                    let col = if x < px { a } else { th.ink(0.5) };
                    txt(&format!("{m}:00"), 8., Fam::Mono, col).w(500.).ls(0.).paint(p, at(x + 3., 5.5), Align2::LEFT_CENTER);
                    p.rect_filled(rc(x, 1., 1., base - 1.), 0., col);
                    m += 1.;
                }
                bar(p, rc(px - 0.75, 4., 1.5, h - 4.), 0., ink, Some((a, 10. + kick * 10.)));
                p.add(Shape::convex_polygon(vec![at(px - 5., 0.), at(px + 5., 0.), at(px, 6.)], ink, Stroke::NONE));
            }
            // the song so far as northern lights: curtains of light rising off the bar, as tall as the music there, folding
            // and shimmering; the playhead a pillar of light; ahead, a faint line
            "Aurora" => {
                let (base, ph) = (h - 5., now / 1100.);
                p.rect_filled(rc(px, base, w - px, 1.), 0., th.ink(0.14));
                // (light added to light; every curtain a cut of the page's one gradient, from the bar up: the first accent,
                // the second by half-way, gone at the top)
                let mut m = Mesh::default();
                let mut x = 0.;
                while x < px {
                    let fold = 0.5 + 0.5 * (x * 0.023 + ph * 1.3).sin() * (x * 0.0061 - ph * 0.8).cos();
                    let ray = 0.55 + 0.45 * (x * 0.9 + ph * 7.).sin();
                    let hh = base.min((7. + level(x) * (h - 8.) * 1.4) * (0.45 + 0.55 * fold));
                    let al = ((0.32 + 0.6 * fold) * ray).min(1.);
                    let tint = |y: f32| {
                        let k = (base - y) / base;
                        if k < 0.5 { mix(add(a, 0.95 * al), add(b, 0.6 * al), k * 2.) } else { mix(add(b, 0.6 * al), add(b, 0.), k * 2. - 1.) }
                    };
                    let v = m.vertices.len() as u32;
                    for y in [base, (base - hh).max(base / 2.), base - hh] {
                        m.colored_vertex(at(x, y), tint(y));
                        m.colored_vertex(at(x + 1.6, y), tint(y));
                    }
                    for k in [v, v + 2] {
                        m.add_triangle(k, k + 1, k + 3);
                        m.add_triangle(k, k + 3, k + 2);
                    }
                    x += 2.;
                }
                p.add(Shape::mesh(m));
                bar(p, rc(0., base, px, 1.2), 0., a, Some((a, 10.)));
                bar(p, rc(px - 1., 2., 2., h - 4.), 0., ink, Some((a, 16. + kick * 10.)));
            }
            // the song so far a beam of white light; at the playhead a glass prism splits it into a fan of colour spreading
            // ahead, each colour as bright as its part of the music (red the bass … violet the treble)
            "Prism" => {
                let kx = px.clamp(10., (w - 10.).max(10.));
                let fan = (w - kx).min(80. + level(w * 0.3) * 110. + kick * 40.).max(3.);
                p.extend(Shape::dashed_line(&[at(kx + fan, mid), at(w.max(kx + fan), mid)], Stroke::new(1., th.ink(0.14)), 2., 5.));
                bar(p, rc(0., mid - 0.8, kx - 6., 1.6), 0., th.ink(0.9), Some((ink, 8.)));
                for (i, hue) in [0., 28., 52., 125., 195., 235., 275.].into_iter().enumerate() {
                    let v = level(w * (i as f32 + 0.5) / 7.);
                    let (y1, wd) = (mid + (i as f32 - 3.) * h * 0.13 * (1. + kick * 0.25), 1.4 + v * 2.);
                    let c = add(hsl(hue, 0.95, 0.64), (0.45 + v * 0.55) * (1. - 3. / fan));
                    quad(p, [at(kx + 3., mid - 0.8), at(kx + fan, y1 - wd), at(kx + fan, y1 + wd), at(kx + 3., mid + 0.8)], [c, Color32::TRANSPARENT, Color32::TRANSPARENT, c]);
                }
                let r3 = 9. + kick * 2.; // (the prism: a little glass triangle)
                halo(p, sq(kx, mid, r3 * 0.6), r3 * 0.6, a, 12. + kick * 10.);
                let glass = vec![at(kx, mid - r3), at(kx + r3 * 0.87, mid + r3 * 0.5), at(kx - r3 * 0.87, mid + r3 * 0.5)];
                p.add(Shape::convex_polygon(glass, th.ink(0.16), Stroke::new(1.2, th.ink(0.85))));
            }
            // stars along the bar: those the song has passed light up and join into a constellation, twinkling with the
            // music there; the line reaches on to the playhead, a bright star
            "Constellation" => {
                if self.stars.0 != w {
                    self.stars = (w, Vec::new());
                    let mut x = 6. + self.rnd() * 10.;
                    while x < w - 4. {
                        let star = [x, 6. + self.rnd() * (h - 12.), 0.7 + self.rnd() * 1.1, self.rnd() * TAU];
                        self.stars.1.push(star);
                        x += 12. + self.rnd() * 22.;
                    }
                }
                let stars = &self.stars.1;
                let (last, next) = (stars.iter().rev().find(|s| s[0] <= px), stars.iter().find(|s| s[0] > px));
                let hy = match (last, next) {
                    (Some(l), Some(nx)) => l[1] + (nx[1] - l[1]) * (px - l[0]) / (nx[0] - l[0]),
                    (Some(l), None) => l[1],
                    _ => mid,
                };
                let mut pts: Vec<Pos2> = stars.iter().take_while(|s| s[0] <= px).map(|s| at(s[0], s[1])).collect();
                if !pts.is_empty() {
                    pts.push(at(px, hy));
                    lit(p, pts, 1., fade(a, 0.6), Some((a, 6.)));
                }
                for s in stars {
                    if s[0] <= px {
                        let (lv, tw) = (level(s[0]), 0.6 + 0.4 * (now / 380. * (1. + s[2]) + s[3]).sin());
                        let r = s[2] * (1. + lv * 1.3) * tw + 0.4;
                        bar(p, sq(s[0], s[1], r), r, ink, Some((a, 6. + lv * 12.)));
                    } else {
                        p.circle_filled(at(s[0], s[1]), s[2] * 0.65, th.ink(0.28));
                    }
                }
                // (the head: a plain bright star — no glow, no rays: the user's word, 15 Dec —, whole at the bar's ends too)
                let rr = 3. + kick * 2.5;
                bar(free, sq(px, hy, rr * 0.75), rr * 0.75, ink, None);
            }
            // a burning fuse: the braided cord ahead; the playhead its spark, spitting sparks (more on the beat); behind it
            // the burnt part, glowing hot near the spark and cooling to ash
            "Fuse" => {
                p.rect_filled(rc(px, mid - 1.1, w - px, 2.2), 0., th.ink(0.26));
                let mut x = (px / 5.).ceil() * 5.;
                while x < w {
                    p.line_segment([at(x, mid + 1.7), at(x + 2.5, mid - 1.7)], Stroke::new(1., th.ink(0.45)));
                    x += 5.;
                }
                if px > 0. {
                    // (ash, then over its last 240 px the second accent and the first, at the spark)
                    let g0 = (px - 240.).max(0.);
                    let stops = [(0., th.ink(0.12)), (0.6, fade(b, 0.75)), (1., a)];
                    halo(p, rc(g0 + (px - g0) * 0.5, mid - 1., (px - g0) * 0.5, 2.), 0., a, 6.);
                    p.rect_filled(rc(0., mid - 1., g0, 2.), 0., stops[0].1);
                    for k in 0..2 {
                        let (s0, s1) = (stops[k], stops[k + 1]);
                        let (xa, xb) = (g0 + (px - g0) * s0.0, g0 + (px - g0) * s1.0);
                        quad(p, [at(xa, mid - 1.), at(xb, mid - 1.), at(xb, mid + 1.), at(xa, mid + 1.)], [s0.1, s1.1, s1.1, s0.1]);
                    }
                }
                if live {
                    for _ in 0..(1. + kick * 9.).ceil() as usize {
                        let (ang, v) = (-PI / 2. + (self.rnd() - 0.5) * 2.8, 25. + self.rnd() * 55. * (1. + kick));
                        let spark = [px, mid, ang.cos() * v - 15., ang.sin() * v, 1., (self.rnd() * 2.).floor()];
                        self.sparks.push(spark);
                    }
                }
                let dt = n.dt.min(0.05);
                for q in &mut self.sparks {
                    q[3] += 150. * dt;
                    q[0] += q[2] * dt;
                    q[1] += q[3] * dt;
                    q[4] -= dt * 1.7;
                    if q[4] > 0. {
                        // (never cut off by the bar's top: the user's word, 15 Dec — "the sparkels get cut off by an
                        // invisible line of top")
                        free.line_segment([at(q[0], q[1]), at(q[0] - q[2] * 0.035, q[1] - q[3] * 0.035)], Stroke::new(1.2, add(if q[5] < 0.5 { a } else { ink }, q[4])));
                    }
                }
                self.sparks.retain(|q| q[4] > 0. && q[1] < h + 4.);
                let over = self.sparks.len().saturating_sub(260);
                self.sparks.drain(..over);
                let r = 2.6 + kick * 1.5 + self.rnd() * 0.8;
                bar(p, sq(px, mid, r), r, Color32::WHITE, Some((a, 16. + kick * 14.)));
            }
            // a city at night along the bar: the part the song has passed lit up window by window, more of them on when the
            // music's louder there; at the playhead a searchlight sweeping the sky
            "Skyline" => {
                if self.city.0 != w {
                    self.city = (w, Vec::new());
                    let mut x = 0.;
                    while x < w {
                        let bw = 6. + (self.rnd() * 10.).floor();
                        let tower = [x, bw, 8. + (self.rnd() * (h - 13.)).floor(), self.rnd() * 100.];
                        self.city.1.push(tower);
                        x += bw + 1.;
                    }
                }
                let base = h - 1.;
                let (sweep, len) = ((now / 1100.).sin() * 0.55 - kick * 0.25, h * 1.7);
                let far = |da: f32| at(px + (sweep + da).sin() * len, base - (sweep + da).cos() * len);
                quad(p, [at(px - 1.5, base), far(-0.17), far(0.17), at(px + 1.5, base)], [fade(a, 0.6), Color32::TRANSPARENT, Color32::TRANSPARENT, fade(a, 0.6)]);
                for c in &self.city.1 {
                    let (bx, bw, top, on) = (c[0], c[1], base - c[2], c[0] < px);
                    p.rect_filled(rc(bx, top, bw, c[2]), 0., th.ink(if on { 0.1 } else { 0.055 }));
                    p.rect_filled(rc(bx, top, bw, 1.), 0., th.ink(if on { 0.32 } else { 0.14 })); // (its roofline)
                    if !on {
                        continue;
                    }
                    let lv = level(bx);
                    let mut wy = top + 3.;
                    while wy < base - 2. {
                        let mut wx = bx + 1.5;
                        while wx < (bx + bw - 1.5).min(px) {
                            let r = (((c[3] + wx * 12.9898 + wy * 78.233) as f64).sin() * 43758.5453).abs().fract() as f32; // (this window: on or off)
                            if r >= 0.5 - lv * 0.35 {
                                p.rect_filled(rc(wx, wy, 1.4, 1.6), 0., fade(if r > 0.86 { b } else { a }, 0.5 + 0.5 * lv));
                            }
                            wx += 3.;
                        }
                        wy += 3.5;
                    }
                }
                bar(p, sq(px, base - 1., 2.2 + kick), 2.2 + kick, ink, Some((a, 12. + kick * 10.)));
            }
            // a comet: its head at the playhead, a tail of light streaming back over the song so far — wider where the
            // music's louder (no sparks shed, no dust ahead, no rays on the beat: clutter, taken out 22 Dec); ahead, a faint
            // line, so the song's length still shows
            "Comet" => {
                p.rect_filled(rc(px, mid - 0.5, (w - px).max(0.), 1.), 0., th.ink(0.14));
                if px > 1. {
                    p.rect_filled(rc(0., mid - 0.5, px, 1.), 0., fade(a, 0.22)); // (the way it came)
                    let len = (170. + 70. * kick).min(px);
                    let (mut glow, mut core) = (Mesh::default(), Mesh::default());
                    let mut x = px - len;
                    loop {
                        let t = ((x - (px - len)) / len.max(1.)).clamp(0., 1.);
                        let y = mid + (x * 0.035 - now / 260.).sin() * (1. - t) * 3.5 * (0.4 + level(x));
                        let r = (0.3 + 3.2 * t.powf(1.6)) * (1. + 0.5 * level(x));
                        let c = add(mix(b, a, t), 0.15 + 0.85 * t.powf(1.3));
                        column(&mut glow, at(x, y - 2.8 * r), at(x, y), at(x, y + 2.8 * r), c.gamma_multiply(0.3), Color32::TRANSPARENT);
                        column(&mut core, at(x, y - r), at(x, y), at(x, y + r), c, Color32::TRANSPARENT);
                        if x >= px {
                            break;
                        }
                        x = (x + 3.).min(px);
                    }
                    p.add(Shape::mesh(glow));
                    p.add(Shape::mesh(core));
                }
                halo(p, sq(px, mid, 4.), 4., a, 18. + kick * 14.);
                p.circle_filled(at(px, mid), 2.2 + kick * 1.2, Color32::WHITE);
            }
            // a string plucked where the song is on each beat: its modes ringing and dying away as a real string's do
            // (slowed so they're seen), the part the song has passed lit; frets along it, closer and closer, as a guitar's
            "String" => {
                if live && kick > 0.3 && kick - self.kick > 0.12 {
                    let f = (px / w.max(1.)).clamp(0.02, 0.98);
                    for (k, m) in self.modes.iter_mut().enumerate() {
                        let k = k as f32 + 1.;
                        m[0] += kick * h * 0.28 * (k * PI * f).sin() / k.powf(1.2);
                    }
                }
                self.kick = kick;
                let dt = n.dt.min(0.05);
                for (k, m) in self.modes.iter_mut().enumerate() {
                    let k = k as f32 + 1.;
                    let ((s, c), d) = ((7.5 * k * dt).sin_cos(), (-(0.7 + 0.22 * k) * dt).exp());
                    *m = [(m[0] * c - m[1] * s) * d, (m[0] * s + m[1] * c) * d];
                }
                let modes = self.modes;
                let y = |x: f32| mid + modes.iter().enumerate().map(|(k, m)| m[0] * ((k as f32 + 1.) * PI * x / w.max(1.)).sin()).sum::<f32>().clamp(-(mid - 2.), mid - 2.);
                let mut f = 1.;
                while w * 1.6 * (1. - 0.5f32.powf(f / 12.)) < w - 6. {
                    p.rect_filled(rc(w * 1.6 * (1. - 0.5f32.powf(f / 12.)), 4., 1., h - 8.), 0., th.ink(0.07));
                    f += 1.;
                }
                p.rect_filled(rc(0., 3., 2.5, h - 6.), 1., th.ink(0.35)); // (the nut)
                p.rect_filled(rc(w - 2.5, 3., 2.5, h - 6.), 1., th.ink(0.35)); // (the bridge)
                let pts = |x0: f32, x1: f32| (0..).map(|k| x0 + 3. * k as f32).take_while(|x| *x < x1).chain([x1]).map(|x| at(x, y(x))).collect::<Vec<_>>();
                if px > 1. {
                    lit(p, pts(0., px), 1.6, a, Some((a, 7.)));
                }
                if px < w - 1. {
                    lit(p, pts(px, w), 1., th.ink(0.32), None);
                }
                bar(p, sq(px, y(px), 2.3 + kick), 2.3 + kick, ink, Some((a, 12. + kick * 10.)));
            }
            // an electric arc from the bar's start to the playhead, crackling: its path made afresh every few hundredths of
            // a second (the one before faintly still there), a fork now and then, wilder on each beat; ahead, a dashed wire
            "Arc" => {
                let edge = live && kick > 0.3 && kick - self.kick > 0.12;
                self.kick = kick;
                const N: usize = 128; // (its path's pieces)
                if self.bolt.1.is_empty() || !(0. ..55.).contains(&(now - self.bolt.0)) || edge {
                    let mut o = vec![0.; N + 1];
                    let mut st = vec![(0usize, N, 2.2f32)];
                    while let Some((lo, hi, s)) = st.pop() {
                        if hi - lo >= 2 {
                            let m = (lo + hi) / 2;
                            o[m] = (o[lo] + o[hi]) / 2. + (self.rnd() - 0.5) * s;
                            st.extend([(lo, m, s * 0.62), (m, hi, s * 0.62)]);
                        }
                    }
                    let mut fork = Vec::new();
                    if self.rnd() < 0.55 {
                        let s = N / 5 + (self.rnd() * (N / 2) as f32) as usize;
                        let (mut f, mut v, up) = (s as f32 / N as f32, o[s], if self.rnd() < 0.5 { -1. } else { 1. });
                        for _ in 0..7 {
                            fork.push([f, v]);
                            (f, v) = (f + 0.01 + self.rnd() * 0.012, v + up * (0.1 + self.rnd() * 0.25));
                        }
                    }
                    let old = std::mem::take(&mut self.bolt.1);
                    self.bolt = (now, o, old, fork);
                }
                let amp = h * 0.34 * (0.6 + 0.6 * kick);
                let pt = |f: f32, v: f32| at(px * f, (mid + v * amp).clamp(2., h - 2.));
                let path = |o: &[f32]| o.iter().enumerate().map(|(i, v)| pt(i as f32 / N as f32, *v)).collect::<Vec<_>>();
                let mut x = px + 6.;
                while x < w {
                    p.rect_filled(rc(x, mid - 0.5, 4., 1.), 0., th.ink(0.14));
                    x += 9.;
                }
                if px > 2. {
                    if self.bolt.2.len() == N + 1 {
                        lit(p, path(&self.bolt.2), 0.8, fade(b, 0.45), None);
                    }
                    lit(p, path(&self.bolt.1), 1.3, Color32::WHITE, Some((a, 8. + kick * 6.)));
                    if self.bolt.3.len() > 1 {
                        lit(p, self.bolt.3.iter().map(|q| pt(q[0], q[1])).collect(), 0.8, fade(a, 0.75), Some((a, 4.)));
                    }
                }
                bar(p, sq(2., mid, 2.), 2., th.ink(0.4), None);
                halo(p, sq(px, mid, 4.), 4., a, 16. + kick * 12.);
                p.circle_filled(at(px, mid), 2.6 + kick, Color32::WHITE);
                p.circle_stroke(at(px, mid), 4.5, Stroke::new(1., fade(a, 0.8)));
            }
            // an oscilloscope: the music the song has passed through traced in phosphor, as wide as it was loud, the trace
            // fading the further behind the beam it is; the scope's faint grid; ahead, the beam's flat line
            "Scope" => {
                for i in 1..16 {
                    p.rect_filled(rc(w * i as f32 / 16., 2., 1., h - 4.), 0., th.ink(0.05));
                }
                for f in [0.25, 0.75] {
                    p.rect_filled(rc(0., h * f, w, 1.), 0., th.ink(0.04));
                }
                p.rect_filled(rc(px, mid - 0.5, w - px, 1.), 0., th.ink(0.16));
                let wave = |x: f32, e: f32| mid + (x * 0.62 + (x * 0.071).sin() * 2.).sin() * e * h * 0.42;
                let (beam, l, c) = ((px - 18.).max(0.), loud(), (now * 0.012) % TAU);
                let mut x0 = 0.;
                while x0 < beam {
                    let x1 = (x0 + 24.).min(beam);
                    let mut pts: Vec<Pos2> = (0..).map(|k| x0 + 1.5 * k as f32).take_while(|x| *x < x1).map(|x| at(x, wave(x, rec_at(x)))).collect();
                    pts.push(at(x1, wave(x1, rec_at(x1))));
                    let age = (-(px - x1) / 240.).exp();
                    lit(p, pts, 1.1, fade(a, 0.2 + 0.8 * age), (age > 0.35).then_some((a, 6. * age)));
                    x0 = x1;
                }
                // (the beam's last stretch: the music now, its shape moving under it)
                let live_at = |x: f32| {
                    let k = ((x - beam) / (px - beam).max(1.)).clamp(0., 1.);
                    wave(x + c * k / 0.62, rec_at(x) + (l - rec_at(x)).max(0.) * k)
                };
                if px > 0. {
                    let pts = (0..=12).map(|k| beam + (px - beam) * k as f32 / 12.).map(|x| at(x, live_at(x))).collect();
                    lit(p, pts, 1.3, ink, Some((a, 8. + kick * 6.)));
                }
                halo(p, sq(px, live_at(px), 3.), 3., a, 12. + kick * 10.);
                p.circle_filled(at(px, live_at(px)), 1.8 + kick * 0.8, Color32::WHITE);
            }
            // an ink brush painting the song so far: its stroke as wide as the music was loud where it passed, laid by
            // bristles — each its own streak, the paint gathered at the wet rim, dry-brush breaks where it was quiet and
            // as each load of paint runs out —, its grain fixed to the paper; still wet and glossy near the head, where
            // the ink pools in a bead; ahead, the pencil line it follows
            "Brush" => {
                // (smooth noise fixed to the place along the bar: the paint's grain stays where it was laid)
                let vn = |s: u32, x: f32| {
                    let i = x.floor();
                    let f = x - i;
                    let at = |k: f32| hash((k as i32 as u32).wrapping_add(s.wrapping_mul(0x9e37_79b9)));
                    at(i) + (at(i + 1.) - at(i)) * f * f * (3. - 2. * f)
                };
                let cy = |x: f32| mid + (x * 0.011 + 1.3).sin() * 2.2 + (x * 0.043).sin() * 0.8;
                let ew = |x: f32| {
                    let e = |x: f32| brush_ink(&rec, n.frac, x / w.max(1.));
                    (e(x - 5.) + e(x) * 2. + e(x + 5.)) / 4.
                };
                let hw = |x: f32| (1.2 + ew(x) * h * 0.34) * (0.35 + 0.65 * (x / 14.).clamp(0., 1.));
                let hue = |x: f32| mix(a, b, 0.5 + 0.3 * (x * 0.004).sin());
                // (ahead: the pencil line, its graphite grain on a fixed 3 px grid, coming in just past the head)
                let mut m = Mesh::default();
                let mut x = px + 3.;
                while x < w + 3. {
                    let y = cy(x);
                    let k = ((x - px - 3.) / 10.).clamp(0., 1.);
                    column(&mut m, at(x, y - 0.9), at(x, y), at(x, y + 0.9), th.ink((0.07 + 0.1 * vn(7, x / 2.5)) * k), Color32::TRANSPARENT);
                    x = (x / 3.).floor() * 3. + 3.;
                }
                p.add(Shape::mesh(m));
                if px > 1. {
                    // (the stroke: a column every 1.5 px from the paper's own grid, the head's at the playhead itself —
                    // rows across it, its bristles, between a soft edge above and below)
                    const K: u32 = 12;
                    let mut m = Mesh::default();
                    let (mut x, mut cols) = (0f32, 0u32);
                    loop {
                        let (y, r, c, e) = (cy(x), hw(x), hue(x), ew(x));
                        let wet = (-(px - x) / 50.).exp();
                        let q = (x / 270. + 0.35).fract(); // (the brush's load running out, then dipped again — fading in, no cut)
                        let run = (q - 0.6).max(0.) / 0.4 * ((1. - q) / 0.06).min(1.);
                        let dry = 0.55 * (1. - e).powi(3) + 0.3 * run * run * (3. - 2. * run);
                        let up = r * (1. + 0.14 * (vn(40, x / 5.) - 0.5) + 0.08 * (vn(41, x / 1.6) - 0.5));
                        let dn = r * (1. + 0.14 * (vn(42, x / 5.) - 0.5) + 0.08 * (vn(43, x / 1.6) - 0.5));
                        m.colored_vertex(at(x, y - up - 0.8), Color32::TRANSPARENT);
                        for j in 0..=K {
                            let f = -1. + 2. * j as f32 / K as f32;
                            let keep = ((vn(100 + j, x / 16. + j as f32 * 2.3) - dry - 0.22 * f.abs().powi(3)) / 0.12 + 0.5).clamp(0., 1.);
                            let tone = (0.7 + 0.3 * f.powi(4)) * (0.82 + 0.18 * vn(200 + j, x / 7.)) * (0.9 + 0.1 * wet);
                            m.colored_vertex(at(x, y + f * if f < 0. { up } else { dn }), fade(c, tone * keep));
                        }
                        m.colored_vertex(at(x, y + dn + 0.8), Color32::TRANSPARENT);
                        if cols > 0 {
                            let (i, j) = ((cols - 1) * (K + 3), cols * (K + 3));
                            for k in 0..K + 2 {
                                m.add_triangle(i + k, j + k, j + k + 1);
                                m.add_triangle(i + k, j + k + 1, i + k + 1);
                            }
                        }
                        cols += 1;
                        if x >= px {
                            break;
                        }
                        x = (x + 1.5).min(px);
                    }
                    p.add(Shape::mesh(m));
                    // (the wet paint's sheen along its top, drying away behind the head)
                    let mut g = Mesh::default();
                    let mut x = ((px - 160.) / 1.5).floor().max(0.) * 1.5;
                    loop {
                        let (y, r) = (cy(x), hw(x));
                        let s = (-(px - x) / 40.).exp() * (0.55 + 0.45 * vn(300, x / 6.));
                        column(&mut g, at(x, y - r * 0.64), at(x, y - r * 0.47), at(x, y - r * 0.3), white((s * 70.) as u8), Color32::TRANSPARENT);
                        if x >= px {
                            break;
                        }
                        x = (x + 1.5).min(px);
                    }
                    p.add(Shape::mesh(g));
                    // (the ink pooling at the head: deepest in its middle, its back running into the stroke, swelling with the music; a glint)
                    let (y, c) = (cy(px), hue(px));
                    let r = hw(px).max(2.) * (1. + 0.12 * self.load);
                    let (cx, rx, ry) = (px - r * 0.2, r * 0.55 + 2.2, r * 1.08 + 0.6);
                    let mut m = Mesh::default();
                    m.colored_vertex(at(cx, y), mix(c, Color32::BLACK, 0.2));
                    const S: u32 = 36;
                    for i in 0..S {
                        let (s, co) = (i as f32 / S as f32 * TAU).sin_cos();
                        m.colored_vertex(at(cx + co * rx, y + s * ry), fade(c, 1. + co.min(0.)));
                        m.colored_vertex(at(cx + co * (rx + 0.8), y + s * (ry + 0.8)), Color32::TRANSPARENT);
                        let (k, l) = (1 + 2 * i, 1 + 2 * ((i + 1) % S));
                        m.add_triangle(0, k, l);
                        m.add_triangle(k, l, l + 1);
                        m.add_triangle(k, l + 1, k + 1);
                    }
                    p.add(Shape::mesh(m));
                    p.circle_filled(at(cx + rx * 0.25, y - ry * 0.5), 0.5 + r * 0.05, white(90));
                }
            }
            // a strip of 35 mm film running through the gate as the song plays: sprocket holes along both edges, eight a
            // frame, the frames the song's cover; the film past the gate developed — its frames in full colour, the edge
            // print come up on it —, the film to come raw, a faint latent picture; the gate at the playhead, lit
            "Film" => {
                let run = (n.frac as f64 * n.dur.max(1.) * 9.) as f32; // (9 px a second of the song)
                let band = (h * 0.2).clamp(5., 8.);
                let fh = (h - 2. * band).max(2.);
                let fw = fh * 1.5;
                let pitch = fw + 2.;
                let (perf, hh) = (pitch / 8., band * 0.5);
                p.rect_filled(rc(0., 0., w, h), 2., mix(mix(th.bg, Color32::BLACK, 0.6), a, 0.05)); // (the film base)
                let uv = n.art.map(|(tex, uv)| (tex, Rect::from_center_size(uv.center(), vec2(uv.width(), uv.height() / 1.5))));
                let strip = |p: &Painter, played: bool| {
                    let mut k = (run / pitch).floor() as i32 - 1;
                    loop {
                        let x = k as f32 * pitch - run;
                        if x > w {
                            break;
                        }
                        for i in 0..8 {
                            let hx = x + (i as f32 + 0.5) * perf - perf * 0.275;
                            for hy in [band * 0.14, h - band * 0.14 - hh] {
                                p.rect_filled(rc(hx, hy, perf * 0.55, hh), 0.6, fade(th.ink, if played { 0.3 } else { 0.13 }));
                            }
                        }
                        let r = rc(x + 1., band, fw, fh);
                        if played {
                            match uv {
                                Some((tex, uv)) => drop(p.add(RectShape::filled(r, 1.2, Color32::WHITE).with_texture(tex, uv))),
                                None => quad(p, [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], [a, b, b, a]),
                            }
                            // (the lens's fall-off to the frame's edges)
                            let (o, i) = (r, r.shrink2(vec2(fw * 0.22, fh * 0.22)));
                            let v = Color32::from_black_alpha(80);
                            let t = Color32::TRANSPARENT;
                            quad(p, [o.left_top(), o.right_top(), i.right_top(), i.left_top()], [v, v, t, t]);
                            quad(p, [o.right_top(), o.right_bottom(), i.right_bottom(), i.right_top()], [v, v, t, t]);
                            quad(p, [o.right_bottom(), o.left_bottom(), i.left_bottom(), i.right_bottom()], [v, v, t, t]);
                            quad(p, [o.left_bottom(), o.left_top(), i.left_top(), i.left_bottom()], [v, v, t, t]);
                            // (the edge print: a code under the top holes, the frame's mark over the bottom ones)
                            let (ty, th_) = (band * 0.14 + hh + 0.6, (band * 0.86 - hh - 1.2).max(0.6));
                            for i in 0..9u32 {
                                let bw = if hash((k as u32).wrapping_mul(16).wrapping_add(i)) > 0.5 { 1.1 } else { 0.5 };
                                p.rect_filled(rc(x + 4. + i as f32 * 1.7, ty, bw, th_), 0., fade(a, 0.55));
                            }
                            let by = h - ty - th_;
                            p.add(Shape::convex_polygon(vec![at(x + 4., by), at(x + 4. + th_, by + th_ / 2.), at(x + 4., by + th_)], fade(a, 0.55), Stroke::NONE));
                            for (dx, dw) in [(7., 2.4), (10.5, 1.2), (fw * 0.55, 2.4), (fw * 0.55 + 3.5, 1.2)] {
                                p.rect_filled(rc(x + dx, by, dw, th_), 0., fade(a, 0.55));
                            }
                        } else {
                            p.rect_filled(r, 1.2, th.ink(0.04));
                            if let Some((tex, uv)) = uv {
                                p.add(RectShape::filled(r, 1.2, Color32::from_gray(48)).with_texture(tex, uv));
                            }
                        }
                        k += 1;
                    }
                };
                // (the split at the gate exact to the pixel's part: clips land on whole device pixels, so the pixel it
                // falls in gets the raw film over the developed by how much of it is still to come)
                let s = p.pixels_per_point();
                let (lo, hi) = (((o.x + px) * s).floor() / s - o.x, ((o.x + px) * s).ceil() / s - o.x);
                strip(&p.with_clip_rect(rc(0., 0., hi, h).intersect(p.clip_rect())), true);
                strip(&p.with_clip_rect(rc(hi, 0., w - hi, h).intersect(p.clip_rect())), false);
                if hi > lo {
                    let mut q = p.with_clip_rect(rc(lo, 0., hi - lo, h).intersect(p.clip_rect()));
                    q.multiply_opacity((hi - px) * s);
                    strip(&q, false);
                }
                // (the gate: the lamp through it, its frame, a mark at the exact playhead above and below)
                let g = Rect::from_center_size(at(px, band + fh / 2.), vec2(fw + 3., fh + 3.));
                p.rect_filled(g.shrink(1.5), 1.2, white(14));
                p.rect_stroke(g, 1.8, Stroke::new(1.2, ink), StrokeKind::Middle);
                for y in [0., h - 2.5] {
                    p.rect_filled(rc(px - 0.6, y, 1.2, 2.5), 0.6, ink);
                }
            }
            // the song's waveform as it's heard, bar by bar — the part to come a quiet sketch of one, or as it was heard
            // when the song is moved back —; the playhead a line of light
            "Waveform" => {
                let mut x = 1.;
                while x < w {
                    let e = rec_at(x);
                    let (e, col) = if x < px {
                        (e, mix(a, b, x / w))
                    } else if e > 0.01 {
                        (e, th.ink(0.3))
                    } else {
                        (0.06 + 0.3 * (0.5 + 0.5 * (x * 0.021).sin() * (x * 0.0053 + 1.).cos()) * (0.4 + 0.6 * hash(x as u32 / 4)), th.ink(0.13))
                    };
                    let up = 1.5 + e * (mid - 4.);
                    p.rect_filled(rc(x - 1., mid - up, 2.2, up), 1.1, col);
                    p.rect_filled(rc(x - 1., mid + 1., 2.2, up * 0.45), 1.1, fade(col, 0.45));
                    x += 4.;
                }
                bar(p, rc(px - 0.75, 1., 1.5, h - 2.), 0., ink, Some((a, 12. + kick * 8.)));
            }
            s if crate::themes::BARS.contains(&s) => crate::themes::draw_bar(p, th, s, &n), // (a theme's own: themes.rs)
            // Spectrum: thin bars of the music, a glowing line for now
            _ => {
                let mut x = 0.;
                while x < w {
                    let bh = 2. + level(x) * (h - 4.);
                    p.rect_filled(rc(x, (h - bh) / 2., 1.5, bh), 0., if x < px { a } else { th.ink(0.22) });
                    x += 4.;
                }
                bar(p, rc(px - 1., 0., 2., h), 0., ink, Some((a, 14.)));
            }
        }
    }
}

impl App {
    /// The timeline's look, as kept (the page's own place for it: '' is Spectrum).
    pub fn bar(&self) -> &'static str {
        if let Some(b) = self.theme_bar() {
            return b; // (a theme's own while it's on: themes.rs)
        }
        let v = self.store.get("netherflow.bar");
        BARS.iter().copied().find(|b| *b == v).unwrap_or("Spectrum")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    #[test]
    fn every_look_draws_and_the_pulse_keeps_its_beats() {
        let ctx = egui::Context::default();
        let th = Th { bg: Color32::BLACK, a: Color32::RED, b: Color32::YELLOW, ink: Color32::WHITE };
        let mut tl = Timeline::new();
        let map = [("Intro", 0., 5.), ("Verse 1", 5., 12.), ("Instrumental", 12., 14.), ("Chorus", 14., 24.)].map(|(n, t, e)| (n.to_string(), t, e, n == "Instrumental"));
        let _ = ctx.run_pass(egui::RawInput::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for style in BARS {
                // (the song not begun; in its middle, a beat landing; at its very end; a bar too narrow for anything; paused)
                for (w, frac, playing, kick) in [(1200., 0., false, 0.), (1200., 0.4, true, 0.2), (1200., 0.4, true, 0.9), (1200., 1., true, 1.), (9., 0.5, true, 0.5), (300., 0.999, false, 0.)] {
                    let r = Rect::from_min_size(pos2(40., 600.), vec2(w, 38.));
                    tl.draw(&p, &th, style, Now { r, frac, playing, kick, ms: 12345., dt: 1. / 60., level: &|x| (x * 0.01).sin().abs(), dur: 24., id: "a", art: None, parts: &map });
                }
            }
        });
        // (Pulse: the beat that landed at 40 % of the song left one spike there, and nowhere else)
        assert!(tl.hist[(0.4 * 512.) as usize] > 0.8 && tl.hist.iter().filter(|e| **e > 0.).count() == 1);
        assert!(!tl.stars.1.is_empty() && !tl.city.1.is_empty() && tl.sparks.len() <= 260);
        // (the String rang after the beat; how loud the song was at 40 % kept for Scope, Brush and Waveform)
        assert!(tl.modes.iter().any(|m| m[0].abs() > 0.01) && tl.rec.0[(0.4 * 512.) as usize] > 0.);
        assert_eq!(hsl(0., 1., 0.5), Color32::from_rgb(255, 0, 0));
    }

    // Brush playing a 3-minute song on a 1180 px bar, 60 frames a second, the music swelling and falling: around its
    // head, each frame the paint changes no more than the eased level itself did — no sinking and popping back as the
    // playhead crosses each of the 512 places it keeps
    #[test]
    fn brushs_head_never_pops() {
        let ctx = egui::Context::default();
        let th = Th { bg: Color32::BLACK, a: Color32::RED, b: Color32::YELLOW, ink: Color32::WHITE };
        let mut tl = Timeline::new();
        let (w, dur, dt) = (1180f32, 180f32, 1. / 60.);
        let (mut last, mut last_load, mut worst) = (Vec::<f32>::new(), 0f32, 0f32);
        let _ = ctx.run_pass(egui::RawInput::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for f in 0..1500 {
                let frac = f as f32 * dt / dur;
                let amp = 0.55 + 0.35 * (f as f32 / 40.).sin();
                let r = Rect::from_min_size(pos2(40., 600.), vec2(w, 38.));
                tl.draw(&p, &th, "Brush", Now { r, frac, playing: true, kick: 0., ms: f as f32 * 16.7, dt, level: &|_| amp, dur: dur as f64, id: "a", art: None, parts: &[] });
                let px = frac * w;
                let now: Vec<f32> = (0..48).map(|k| brush_ink(&tl.rec.0, frac, ((px / 0.5).floor() * 0.5 + (k as f32 - 24.) * 0.5) / w)).collect();
                if f > 10 && px > 12. {
                    // (the same places on the paper: the grid moves on by one step when the head does)
                    let step = ((px / 0.5).floor() - ((px - dt / dur * w) / 0.5).floor()) as usize;
                    let jump = (0..48 - step).map(|k| (now[k] - last[k + step]).abs()).fold(0f32, f32::max);
                    worst = worst.max(jump - (tl.load - last_load).abs());
                }
                (last, last_load) = (now, tl.load);
            }
        });
        assert!(worst < 1e-4, "the head moved {worst} more than the music did");
    }

    // Chapters: the song map's rows along the bar, the one playing found (a break too, and the last at the very end); no
    // map, one part
    #[test]
    fn chapters_lay_the_song_map_along_the_bar() {
        let map = [("Intro", 0., 10.), ("Verse 1", 10., 40.), ("Instrumental", 40., 50.), ("Chorus", 50., 100.)].map(|(n, t, e)| (n.to_string(), t, e, n == "Instrumental"));
        let (v, cur) = chapters(&map, 100., 1000., 450.);
        assert_eq!((cur, v[2].0, v[2].3), (2, "Instrumental", true));
        assert_eq!(v.iter().map(|c| (c.1, c.2)).collect::<Vec<_>>(), [(0., 100.), (100., 400.), (400., 500.), (500., 1000.)]);
        assert_eq!(chapters(&map, 100., 1000., 1000.).1, 3);
        assert_eq!(chapters(&[], 100., 1000., 10.), (vec![("", 0., 1000., false)], 0));
    }

    // Liquid's water: a drop neither makes nor loses water, its ripples spread and settle; the window pushed, the
    // surface leans against it and sloshes back
    #[test]
    fn the_water_moves_as_water() {
        let mut wa = Water::default();
        wa.fit(1100.);
        wa.end = 100;
        wa.poke(200., 60., 6.);
        let sum = |wa: &Water| wa.h[..wa.end].iter().sum::<f32>();
        let peak = |wa: &Water| wa.h[..wa.end].iter().fold(0f32, |m, v| m.max(v.abs()));
        for _ in 0..10 {
            wa.run(1. / 60.);
        }
        assert!(peak(&wa) > 0.3 && sum(&wa).abs() < 1e-2, "a drop ripples, the level kept");
        assert!(wa.h[150 / 4] < -0.05 || wa.h[150 / 4] > 0.05, "its ring reaches 50 px off");
        for _ in 0..600 {
            wa.run(1. / 60.);
        }
        assert!(peak(&wa) < 0.1, "it settles: {}", peak(&wa));
        wa.tilt = 0.004;
        for _ in 0..30 {
            wa.run(1. / 60.);
        }
        assert!(wa.h[wa.end - 1] > wa.h[0], "leaning with the push");
        assert!(sum(&wa).abs() < 1e-2);
    }
}
