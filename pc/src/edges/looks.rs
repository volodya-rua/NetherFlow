// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The edges' looks, each the page's own canvas drawing (drawEdges, EDGE_HOOKS.Rim, EDGE_HOOKS.Trace) done again into
//! one mesh: lines with round joins and round ends, what lies between a side and a curve along it, dashes along the
//! screen's rounded frame, Rim's soft light. Where the page adds light to light ('lighter'), it's added here too, the
//! backdrop under it first darkened by as much as the page's layer covers it.

use crate::cover::add;
use crate::ui::{fade, mix, Th};
use eframe::egui::epaint::Mesh;
use eframe::egui::{pos2, vec2, Color32, Pos2, Rect, Vec2};
use std::f32::consts::{PI, TAU};

/// The page's EDGE_STYLES, in its order (Frame, Dots and Ripple taken out at the user's word, 22 Dec: a saved one shows Wave).
pub const LOOKS: &[&str] = &["Wave", "Bars", "Neon", "Glow", "Aurora", "Spikes", "Rim", "Trace"];
/// Rim's glows (the page's RIM_GLOWS, Soft, Medium, Bright): how far its wash reaches, how strong the wash is, the core.
pub const GLOWS: [(f32, f32, f32); 3] = [(0.65, 0.22, 0.8), (1., 0.4, 0.9), (1.45, 0.62, 1.)];

/// What a frame of the edges is given (the page's o): the bands heard and the slow ones, a beat this frame, the kick,
/// the clock (ms) and the frame's share of it (s).
pub struct Heard<'a> {
    pub bands: &'a [f32; 64],
    pub slow: &'a [f32; 64],
    pub beat: bool,
    pub kick: f32,
    pub now: f64,
    pub dt: f32,
}

/// Rim's own choices: still or with the music, its glow (0 Soft … 2 Bright), its two colours and how much of it is the first.
pub struct RimSet {
    pub still: bool,
    pub glow: usize,
    pub a: Color32,
    pub b: Color32,
    pub mix: f32,
}

/// What the looks remember from frame to frame (the page's edgeFx, trace and rimFx).
pub struct Fx {
    at: f32,                // (Trace: where its head is, a share of the way round)
    flare: f32,             // (Trace: a beat's flash, fading)
    went: f64,              // (Trace: how far its head has gone, in laps)
    clock: f64,             // (Trace: its own clock, s — still while it isn't drawn)
    pace: f32,              // (Trace: its speed, eased — 1 a lap in 2.4 s)
    lvl: f32,               // (Trace: its brightness, eased)
    tail: f32,              // (Trace: how long the light it lays lasts, s, eased)
    trail: std::collections::VecDeque<(f64, f64, f32)>, // (Trace: where its head was, when, how bright: the light behind it)
    rot: f32,               // (Rim: its colours' turn)
    pulse: f32,             // (Rim: a beat's swell)
    mask: Option<Mask>,
    env: [f32; 64],         // (the bands heard, eased: what every look moves with)
    kick: f32,              // (the kick, eased)
    swell: f32,             // (Rim, Trace: where a beat's swell is heading — it rises to it, then lets go slowly)
}

impl Default for Fx {
    fn default() -> Self {
        Self { at: 0.62, flare: 0., went: 0., clock: 0., pace: 0.85, lvl: 0.45, tail: 0.9, trail: Default::default(), rot: 0., pulse: 0., mask: None, env: [0.; 64], kick: 0., swell: 0. }
    }
}

/// A frame of the edges in the look named, round the window `r` (`size`: the Edge size's factor; `aa`: a pixel, in
/// points): the page's drawEdges.
#[allow(clippy::too_many_arguments)]
pub fn draw(fx: &mut Fx, look: &str, r: Rect, th: &Th, size: f32, rim: &RimSet, o: &Heard, aa: f32) -> Mesh {
    // (what's heard, eased — up in about 60 ms, back down in about a third of a second: the edges breathe with the
    // music's energy rather than blink with each sample of it)
    let (up, down) = (ease(o.dt, 0.06), ease(o.dt, 0.35));
    for (e, &v) in fx.env.iter_mut().zip(o.bands) {
        *e += (v - *e) * if v > *e { up } else { down };
    }
    fx.kick += (o.kick - fx.kick) * if o.kick > fx.kick { up } else { down };
    let env = fx.env;
    let o = &Heard { bands: &env, slow: o.slow, beat: o.beat, kick: fx.kick, now: o.now, dt: o.dt };
    let (w, h) = (r.width(), r.height());
    let dd = w.min(h) * if w <= 720. { 0.1 } else { 0.07 } * size;
    let bass = (o.bands[0] + o.bands[1] + o.bands[2] + o.bands[3]) / 4.;
    let mids = o.slow[8..40].iter().sum::<f32>() / 32.;
    let mut pen = Pen { m: Mesh::default(), aa };
    let (a, b, ink) = (th.a, th.b, th.ink);
    let reach = |src: &[f32; 64], f: f32| {
        let src = *src;
        move |k: usize| dd * (0.04 + src[k] * 0.96) * f
    };
    match look {
        "Rim" => rim_look(&mut pen, fx, r, dd, size, bass, rim, o),
        "Trace" => trace(&mut pen, fx, r, th, dd, bass, mids, o),
        "Glow" => {
            // (each side lit from outside, deeper and brighter on the bass)
            let bass = (o.bands[0] + o.bands[1] + o.bands[2]) / 3.;
            let slow = o.slow.iter().sum::<f32>() / 64.;
            // (its light falling off softly, as light does: steep at the edge, a long faint tail inward)
            let deep = dd * (0.5 + bass * 1.6);
            let (lo, hi) = (0.05 + slow * 0.12, 0.16 + bass * 0.42);
            let stops = [(0., a, hi), (0.16, a, hi * 0.6), (0.36, mix(a, b, 0.6), hi * 0.26 + lo * 0.6), (0.62, b, lo * 0.5), (0.84, b, lo * 0.15), (1., b, 0.)];
            let cut: Vec<f32> = [0.08, 0.16, 0.26, 0.36, 0.48, 0.62, 0.8].iter().map(|k| deep * k).collect();
            for sd in sides(r) {
                pen.under(&sd, &[(0., deep), (sd.len, deep)], &cut, &|d| grad(&stops, d / deep));
            }
        }
        "Aurora" => {
            // (soft curtains of light, swaying in from the side, brighter as the music swells — thinning to the corners,
            // the sides' light not piling up there)
            let t = (o.now / 1000.) as f32;
            let swell = 0.45 + mids * 1.1 + bass * 0.5;
            for pass in 0..2 {
                for sd in sides(r) {
                    for (k, col, sp) in [(0., a, 0.5), (1., b, 0.8), (2., ink, 1.3)] {
                        let top = if k == 2. { 0.07 } else { 0.2 } * swell;
                        let pts: Vec<(f32, f32)> = (0..=48)
                            .map(|i| {
                                let u = i as f32 / 48.;
                                let sway = 0.5 + 0.4 * (u * 9. + t * sp + k * 2.1).sin() * (u * 3.3 - t * sp * 0.6 + k).sin();
                                (u * sd.len, dd * sway * (0.7 + mids * 1.1 + bass * 0.5) * (0.2 + 0.8 * (PI * u).sin()))
                            })
                            .collect();
                        let fall = dd * 1.7;
                        pen.under(&sd, &pts, &[fall], &|d| lit(col, top * (1. - d / fall).max(0.), pass));
                    }
                }
            }
        }
        _ => {
            for sd in sides(r) {
                match look {
                    "Spikes" => {
                        // (the spectrum as sharp spikes standing in from each side)
                        let n = (round(sd.len / 18.) as usize).max(24);
                        let wd = sd.len / n as f32;
                        let tip = reach(o.bands, 1.3);
                        let mut pts = vec![(0., 0.)];
                        for i in 0..n {
                            pts.push(((i as f32 + 0.5) * wd, tip(band(i, n))));
                            pts.push(((i + 1) as f32 * wd, 0.));
                        }
                        let (span, stops) = (dd * 1.3, [(0., a, 0.8), (1., b, 0.06)]);
                        pen.under(&sd, &pts, &[span * 0.25, span * 0.5, span * 0.75], &|d| grad(&stops, d / span));
                        let outline: Vec<Pos2> = pts.iter().map(|&(s, d)| sd.at(s, d)).collect();
                        pen.line(&outline, true, 1., |_| fade(ink, 0.45));
                    }
                    "Bars" => {
                        // (the spectrum, bass in the middle of each side, as bars standing in from it: a soft glow round
                        // them — wider than the gaps between, so laid as one, as the page's one stroke of them all is —
                        // then each bar, a bright core in it)
                        let n = (round(sd.len / 15.) as usize).max(24);
                        let bw = (sd.len / n as f32 * 0.34).max(2.);
                        let tall = reach(o.bands, 1.);
                        let bars: Vec<(f32, f32)> = (0..n).map(|i| ((i as f32 + 0.5) / n as f32 * sd.len, tall(band(i, n)))).collect();
                        pen.capsules(&sd, &bars, bw * 2., fade(b, 0.1));
                        for (wd, col) in [(bw * 2., fade(a, 0.32)), (bw, fade(a, 0.95)), ((bw * 0.3).max(1.), fade(ink, 0.55))] {
                            for &(s, hh) in &bars {
                                pen.line(&[sd.at(s, 0.), sd.at(s, hh)], false, wd, |_| col);
                            }
                        }
                    }
                    "Neon" => {
                        // (one line, glowing: no fill)
                        let line = sd.pts(&wave(sd.len, reach(o.bands, 1.)));
                        pen.line(&line, false, 16., |_| fade(a, 0.12));
                        pen.line(&line, false, 6., |_| fade(a, 0.4));
                        pen.line(&line, false, 1.6, |_| fade(ink, 0.95));
                        pen.line(&sd.pts(&wave(sd.len, reach(o.slow, 0.7))), false, 2., |_| fade(b, 0.55));
                    }
                    _ => {
                        // Wave: the ring's Wave layers, along the side
                        pen.under(&sd, &wave(sd.len, reach(o.slow, 1.3)), &[], &|_| fade(b, 0.1));
                        let crest = wave(sd.len, reach(o.bands, 1.));
                        pen.under(&sd, &crest, &[], &|_| fade(a, 0.22));
                        let line = sd.pts(&crest);
                        pen.line(&line, false, 8., |_| fade(a, 0.22));
                        pen.line(&line, false, 2., |_| a);
                        pen.line(&sd.pts(&wave(sd.len, reach(o.bands, 0.55))), false, 1., |_| fade(ink, 0.4));
                    }
                }
            }
        }
    }
    pen.m
}

/// Trace (the user's video, 2026-11-01; richer and smoother at their word, 22 Dec): the screen's rim one hairline, all
/// but unseen, and the music's trace gliding round it anticlockwise about once every 2.4 s, quicker with the bass — a
/// white-hot head hugging the edge, its light blooming in, and behind it the light it laid down, fading softly over a
/// second or two (longer with the mids): brighter and wider where the music was louder, a beat a swell, its colour
/// cooling from the head through the mood's first colour to its second. The top's middle a little brighter as it goes
/// over. Its pace, brightness and length each eased towards the music, and the light behind it stays where it was
/// laid: nothing in it steps or jitters.
#[allow(clippy::too_many_arguments)]
fn trace(pen: &mut Pen, fx: &mut Fx, r: Rect, th: &Th, dd: f32, bass: f32, mids: f32, o: &Heard) {
    let path = frame(r, 1.5, 1e4);
    let lp = Loop::new(&path);
    let per = lp.total;
    let e = (bass * 1.2).min(1.);
    // (a beat: it swells to it in about 80 ms, then lets it go over half a second — never a flash)
    fx.swell = if o.beat { 1. } else { fx.swell * (-o.dt / 0.3).exp() };
    fx.flare += (fx.swell - fx.flare) * ease(o.dt, 0.08);
    let to = |x: &mut f32, v: f32, up: f32, down: f32| *x += (v - *x) * ease(o.dt, if v > *x { up } else { down });
    to(&mut fx.pace, 0.85 + e * 0.3 + mids * 0.12 + fx.flare * 0.12, 0.3, 0.8);
    to(&mut fx.lvl, (0.45 + e * 0.6 + mids * 0.3 + fx.flare * 0.45).min(1.5), 0.05, 0.3);
    to(&mut fx.tail, 0.9 + mids * 0.9 + e * 0.3, 0.5, 1.);
    let step = o.dt * fx.pace / 2.4;
    fx.at = (fx.at - step).rem_euclid(1.);
    fx.went += step as f64;
    fx.clock += o.dt as f64;
    fx.trail.push_back((fx.went, fx.clock, fx.lvl));
    while fx.trail.len() > 2 && fx.clock - fx.trail[1].1 > 4. {
        fx.trail.pop_front();
    }
    let (head, front, hot) = (fx.at * per, dd * 0.3, mix(th.a, th.ink, 0.65));
    let fx = &*fx;
    // (the light d behind the head — a little ahead of it, its soft front — and how far gone it is, 0 new … 1 faded;
    // None: further back than it has been)
    let laid = |d: f32| -> Option<(f32, f32)> {
        if d <= 0. {
            return Some((fx.lvl * smooth(-front, 0., d), 0.));
        }
        let want = fx.went - (d / per) as f64;
        let j = fx.trail.partition_point(|s| s.0 <= want);
        let ((w0, t0, l0), (w1, t1, l1)) = (*fx.trail.get(j.checked_sub(1)?)?, *fx.trail.get(j).unwrap_or(&fx.trail[j - 1]));
        let k = ((want - w0) / (w1 - w0).max(1e-12)).clamp(0., 1.);
        let x = (((fx.clock - (t0 + (t1 - t0) * k)) as f32) / fx.tail).clamp(0., 1.);
        Some(((l0 + (l1 - l0) * k as f32) * (1. - x) * (1. - x) * (1. - smooth(0.8, 0.95, d / per)), x))
    };
    // (where it's drawn: close together at the head, further apart down the fading tail, and every corner's own point)
    let mut ds: Vec<f32> = Vec::with_capacity(512);
    let mut d = -front;
    while d < per * 0.95 {
        ds.push(d);
        d += (2.5 + d.abs() * 0.012).min(per / 400.);
    }
    ds.extend(lp.at[..path.len()].iter().map(|&x| (x - head).rem_euclid(per)).flat_map(|d| [d, d - per]).filter(|&d| d > -front && d < per * 0.95));
    ds.sort_by(f32::total_cmp);
    ds.dedup_by(|x, y| (*x - *y).abs() < 0.05);
    let mut pts: Vec<(Pos2, f32, f32)> = Vec::with_capacity(ds.len());
    for &d in &ds {
        let Some((l, x)) = laid(d) else { break };
        pts.push((lp.point(head + d), l, x));
        if x >= 1. {
            break;
        }
    }
    pen.line(&path, true, 1., |_| fade(th.a, 0.04 + fx.lvl * 0.04)); // (the hairline)
    // its layers, widest and faintest first: the haze spilling in, the glow, the second colour's light (further in where
    // the music was louder), the light round the core, the core; each `sh` + `sl` × its light in from the edge
    let n = pts.len();
    let inward: Vec<Vec2> = (0..n).map(|i| (pts[(i + 1).min(n - 1)].0 - pts[i.saturating_sub(1)].0).normalized()).map(|d| vec2(-d.y, d.x)).collect();
    let cool = [(0., th.ink, 1.), (0.18, hot, 1.), (0.5, th.a, 1.), (1., th.b, 1.)];
    let layer = |pen: &mut Pen, wd: f32, least: f32, al: f32, (sh, sl): (f32, f32), soft: bool, col: &dyn Fn(f32) -> Color32| {
        let rib = pts.iter().zip(&inward).map(|(&(p, l, x), v)| (p + *v * (sh + sl * l.min(1.5)), (wd * (0.45 + 0.55 * l.min(1.))).max(least) * 0.5, shine(col(x), al * l)));
        pen.ribbon(&rib.collect::<Vec<_>>(), soft);
    };
    layer(pen, dd * 1.2, 0., 0.3, (dd * 0.28, 0.), true, &|x| mix(th.a, th.b, 0.35 + 0.65 * x));
    layer(pen, dd * 0.32, 0., 0.45, (dd * 0.05, 0.), true, &|x| mix(th.a, th.b, x * 0.8));
    layer(pen, dd * 0.09, 3., 0.45, (dd * 0.06, dd * 0.12), true, &|x| mix(th.b, th.ink, 0.25 * (1. - x)));
    layer(pen, dd * 0.09, 3., 0.85, (0., 0.), true, &|x| grad(&cool, 0.18 + x * 0.82));
    // (the top's middle, lit as the light passes over it)
    let top = r.center().x - path[0].x;
    if let Some((l, _)) = laid((top - head).rem_euclid(per)).filter(|v| v.0 > 0.004) {
        let s = per * 0.03;
        let glint = |wd: f32, al: f32, col: Color32| {
            let k = |i: i32| (1. - (i as f32 / 12. - 1.).powi(2)).powi(2);
            (0..=24).map(|i| (lp.point(top + (i as f32 / 12. - 1.) * s), wd * (0.4 + 0.6 * k(i)) * 0.5, shine(col, al * l * k(i)))).collect::<Vec<_>>()
        };
        pen.ribbon(&glint(dd * 0.3, 0.4, th.a), true);
        pen.ribbon(&glint(dd * 0.045, 0.5, hot), false);
    }
    layer(pen, dd * 0.026, 1.3, 1., (0., 0.), false, &|x| grad(&cool, x));
    // (the head's bloom)
    pen.glow(lp.point(head), dd * (0.9 + 0.4 * fx.flare), mix(th.a, th.ink, 0.4), 0.6 * fx.lvl.min(1.2));
}

/// A closed path measured: how far along it each of its points is, and its length.
struct Loop<'a> {
    pts: &'a [Pos2],
    at: Vec<f32>,
    total: f32,
}

impl<'a> Loop<'a> {
    fn new(pts: &'a [Pos2]) -> Self {
        let n = pts.len();
        let mut at = vec![0f32];
        for i in 0..n {
            at.push(at[i] + (pts[(i + 1) % n] - pts[i]).length());
        }
        Loop { pts, total: at[n].max(1e-3), at }
    }

    /// The point x along it, gone round as often as need be.
    fn point(&self, x: f32) -> Pos2 {
        let n = self.pts.len();
        let x = x.rem_euclid(self.total);
        let i = self.at.partition_point(|&v| v <= x).clamp(1, n) - 1;
        self.pts[i] + (self.pts[(i + 1) % n] - self.pts[i]) * ((x - self.at[i]) / (self.at[i + 1] - self.at[i]).max(1e-6))
    }
}

/// Light laid over what's under it in one go: `a` of its colour added, what's under dimmed by half as much.
fn shine(c: Color32, a: f32) -> Color32 {
    let a = a.clamp(0., 1.);
    let f = |x: u8| (x as f32 * a).round() as u8;
    Color32::from_rgba_premultiplied(f(c.r()), f(c.g()), f(c.b()), (a * 127.5).round() as u8)
}

/// Rim: the screen's edges lit like a rim light — a soft band hugging all four, round the corners, its two colours
/// flowing round it. Music: it swells and brightens on the beat, the bass pushing the colours round; Still: a steady glow
/// breathing slowly. Its softness (two blurred frames, the core's and the wash's) is worked out once for a size and a
/// glow; each frame only its colours.
#[allow(clippy::too_many_arguments)]
fn rim_look(pen: &mut Pen, fx: &mut Fx, r: Rect, dd: f32, size: f32, bass: f32, set: &RimSet, o: &Heard) {
    let (w, h) = (r.width(), r.height());
    let g = GLOWS[set.glow.min(2)];
    let key = [w.round() as u32, h.round() as u32, dd.round() as u32, set.glow as u32];
    if fx.mask.as_ref().is_none_or(|m| m.key != key || m.at != r.min) {
        fx.mask = Some(Mask::new(r, dd, g.0, key));
    }
    let still = set.still;
    // (a beat: the rim swells to it in about 80 ms, eased, and lets it go over about half a second — a breath, not a blink)
    fx.swell = if still { 0. } else { (if o.beat { 0.5 + o.kick * 0.3 } else { 0. }).max(fx.swell * (-o.dt / 0.35).exp()) };
    fx.pulse += (fx.swell - fx.pulse) * ease(o.dt, 0.08);
    fx.rot += o.dt * if still { 0.035 } else { 0.08 + bass * 0.3 + fx.pulse * 0.6 }; // (~20 s a lap on a loud song; Still, three minutes)
    let lift = if still { 0.8 + 0.12 * ((o.now / 1250.) as f32).sin() } else { 0.58 + bass * 0.2 + o.kick * 0.2 + fx.pulse * 0.3 };
    // (the primary round p of the edge, blending into the secondary: the conic gradient's stops)
    let p = set.mix;
    let (q, s) = (p / 2., p.min(1. - p) * 0.45);
    let stops = [(0., set.a), (q - s, set.a), (q + s, set.b), (1. - q - s, set.b), (1. - q + s, set.a), (1., set.a)];
    let flow = |turn: f32| {
        let t = (turn - fx.rot / TAU).rem_euclid(1.);
        stops.windows(2).find(|x| t <= x[1].0).map_or(set.a, |x| mix(x[0].1, x[1].1, (t - x[0].0) / (x[1].0 - x[0].0).max(1e-6)))
    };
    let core = (g.2 * lift).min(1.) + fx.pulse * 0.6; // (the beat: the rim wider and brighter)
    // (the lyrics start inside the wash: the further it reaches, the softer, so their first letters stay easy to read)
    let wash = ((if w <= 720. { 0.6 } else { 1. }) / size).min(1.).min(g.1 * lift * (1. + fx.pulse * 0.7));
    let m = fx.mask.as_ref().expect("made just above");
    let base = pen.m.vertices.len() as u32;
    for k in 0..m.pts.len() {
        pen.m.colored_vertex(m.pts[k], fade(flow(m.turn[k]), (m.core[k] * core + m.wash[k] * wash).min(1.)));
    }
    pen.m.indices.extend(m.tris.iter().map(|i| base + i));
    // (the bezel's own crisp line)
    let c = r.center();
    let al = (0.35 + lift * 0.5).min(1.);
    pen.line(&frame(r, 1., 16.), true, 1.2 + fx.pulse * 1.4, |at| fade(flow(turn(at - c)), al));
}

/// Where round the screen's middle `v` points: a share of a turn, from the right, clockwise (the canvas's angles).
/// A step towards a target over `tau` s, for a frame `dt` long (the same feel at any frame rate).
fn ease(dt: f32, tau: f32) -> f32 {
    1. - (-dt / tau).exp()
}

/// 0 below `lo`, 1 above `hi`, eased between (its slope 0 at both ends).
fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let k = ((x - lo) / (hi - lo)).clamp(0., 1.);
    k * k * (3. - 2. * k)
}

fn turn(v: Vec2) -> f32 {
    (v.y.atan2(v.x) / TAU).rem_euclid(1.)
}

/// The page's rimMask, worked out rather than blurred: white light falling off inward from the window's rounded edge —
/// the outside of the rounded frame, blurred (σ: the canvas's shadowBlur ÷ 2) and laid twice, so full at the edge.
struct Mask {
    key: [u32; 4],
    at: Pos2,
    pts: Vec<Pos2>,
    core: Vec<f32>,
    wash: Vec<f32>,
    turn: Vec<f32>,
    tris: Vec<u32>,
}

impl Mask {
    fn new(r: Rect, dd: f32, reach: f32, key: [u32; 4]) -> Self {
        let (w, h) = (r.width(), r.height());
        // (the page's blurs are D × .14 and D × .6 × reach at half size: the same in its pixels, twice as wide here;
        // its corners, frame()'s at half size: twice as round here)
        let (sc, sw) = (dd * 0.14, dd * 0.6 * reach);
        let rad = (w.min(h) * 0.04).clamp(4., 28.);
        // the mesh's lines: close together by each side, where the light falls off fast; every 32 px between
        let lines = |len: f32| {
            let e = (4. * sw.max(sc)).min(len / 2.);
            let mut v: Vec<f32> = (0..=24).flat_map(|k| [e * (k as f32 / 24.).powi(2), len - e * (k as f32 / 24.).powi(2)]).collect();
            let n = ((len - 2. * e) / 32.).ceil() as usize;
            v.extend((1..n).map(|k| e + (len - 2. * e) * k as f32 / n as f32));
            v.sort_by(f32::total_cmp);
            v.dedup_by(|x, y| (*x - *y).abs() < 0.05);
            v
        };
        let (xs, ys) = (lines(w), lines(h));
        let cells = corner_cells(rad);
        let mut m = Mask { key, at: r.min, pts: Vec::new(), core: Vec::new(), wash: Vec::new(), turn: Vec::new(), tris: Vec::new() };
        for &y in &ys {
            for &x in &xs {
                m.pts.push(r.min + vec2(x, y));
                m.core.push(light(x, y, w, h, sc, &cells));
                m.wash.push(light(x, y, w, h, sw, &cells));
                m.turn.push(turn(vec2(x - w / 2., y - h / 2.)));
            }
        }
        let nx = xs.len() as u32;
        for j in 0..ys.len() as u32 - 1 {
            for i in 0..nx - 1 {
                let q = [j * nx + i, j * nx + i + 1, (j + 1) * nx + i + 1, (j + 1) * nx + i];
                if q.iter().any(|&k| m.core[k as usize].max(m.wash[k as usize]) > 0.001) {
                    m.tris.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
                }
            }
        }
        m
    }
}

/// The rounded corner's own bit of the frame — the corner square outside its quarter circle — as small squares (where,
/// how much of each), the top-left's (the others mirror it).
fn corner_cells(rad: f32) -> Vec<(f32, f32, f32)> {
    const N: usize = 8;
    let c = rad / N as f32;
    let mut out = Vec::new();
    for j in 0..N {
        for i in 0..N {
            // (how much of the small square lies outside the circle: 4 × 4 looks)
            let mut n = 0;
            for v in 0..4 {
                for u in 0..4 {
                    let (x, y) = ((i as f32 + (u as f32 + 0.5) / 4.) * c, (j as f32 + (v as f32 + 0.5) / 4.) * c);
                    n += ((x - rad).powi(2) + (y - rad).powi(2) > rad * rad) as u32;
                }
            }
            if n > 0 {
                out.push(((i as f32 + 0.5) * c, (j as f32 + 0.5) * c, n as f32 / 16. * c * c));
            }
        }
    }
    out
}

/// How much of the rim's light lies at (x, y) in a w × h window, for a blur σ: the frame round the rounded window,
/// blurred, twice over (so full at the edge itself).
fn light(x: f32, y: f32, w: f32, h: f32, s: f32, cells: &[(f32, f32, f32)]) -> f32 {
    let mut inside = (phi(x / s) - phi((x - w) / s)) * (phi(y / s) - phi((y - h) / s));
    // (less the four corners' bits, which are frame, not window)
    let k = 1. / (TAU * s * s);
    for (cx, cy) in [(x, y), (w - x, y), (x, h - y), (w - x, h - y)] {
        if cx < 6. * s + 30. && cy < 6. * s + 30. {
            inside -= cells.iter().map(|&(u, v, area)| area * k * (-((cx - u).powi(2) + (cy - v).powi(2)) / (2. * s * s)).exp()).sum::<f32>();
        }
    }
    (2. * (1. - inside)).clamp(0., 1.)
}

/// The normal distribution's share below x.
fn phi(x: f32) -> f32 {
    0.5 * (1. + erf(x / std::f32::consts::SQRT_2))
}

/// The error function (Abramowitz and Stegun 7.1.26: within 1.5e-7).
fn erf(x: f32) -> f32 {
    let t = 1. / (1. + 0.3275911 * x.abs());
    let y = 1. - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-x * x).exp();
    y.copysign(x)
}

/// Light added (the page's 'lighter'): the backdrop first darkened by as much as it covers (pass 0), then its colour
/// added (pass 1).
fn lit(c: Color32, a: f32, pass: u8) -> Color32 {
    if pass == 0 {
        Color32::from_black_alpha((a.clamp(0., 1.) * 255.).round() as u8)
    } else {
        add(c, a)
    }
}

/// A gradient's colour at x — the canvas's: between two stops, the colour and its alpha each run straight from one to
/// the other — its stops (where, colour, alpha) in order.
fn grad(stops: &[(f32, Color32, f32)], x: f32) -> Color32 {
    let (first, last) = (stops[0], stops[stops.len() - 1]);
    if x <= first.0 {
        return fade(first.1, first.2);
    }
    for s in stops.windows(2) {
        if x <= s[1].0 {
            let f = (x - s[0].0) / (s[1].0 - s[0].0).max(1e-6);
            return fade(mix(s[0].1, s[1].1, f), s[0].2 + (s[1].2 - s[0].2) * f);
        }
    }
    fade(last.1, last.2)
}

/// JavaScript's Math.round (halves up).
fn round(x: f32) -> f32 {
    (x + 0.5).floor()
}

/// Of n along a side, i's band of the spectrum: the bass in the middle, the treble at both corners.
fn band(i: usize, n: usize) -> usize {
    round((((i as f32 + 0.5) / n as f32) - 0.5).abs() * 126.).min(63.) as usize
}

/// A side of the screen (the page's sides: the bottom, the top, the left, the right): `s` along it, `d` in from it.
#[derive(Clone, Copy)]
struct Side {
    o: Pos2,
    s: Vec2,
    d: Vec2,
    len: f32,
}

impl Side {
    fn at(&self, s: f32, d: f32) -> Pos2 {
        self.o + self.s * s + self.d * d
    }
    fn pts(&self, sd: &[(f32, f32)]) -> Vec<Pos2> {
        sd.iter().map(|&(s, d)| self.at(s, d)).collect()
    }
}

fn sides(r: Rect) -> [Side; 4] {
    let (w, h) = (r.width(), r.height());
    [
        Side { o: r.left_bottom(), s: vec2(1., 0.), d: vec2(0., -1.), len: w },
        Side { o: r.right_top(), s: vec2(-1., 0.), d: vec2(0., 1.), len: w },
        Side { o: r.left_top(), s: vec2(0., 1.), d: vec2(1., 0.), len: h },
        Side { o: r.right_top(), s: vec2(0., 1.), d: vec2(-1., 0.), len: h },
    ]
}

/// The page's wave(): a smooth curve along a side through its 65 points — band k's reach `d(k)` in from it — as
/// (s, d) points: from the first point straight to the middle of the first gap, then a bend round each point to the
/// middle of the next gap, and straight on to the last.
fn wave(len: f32, d: impl Fn(usize) -> f32) -> Vec<(f32, f32)> {
    const N: usize = 64;
    let p = |i: usize| (i as f32 / N as f32 * len, d(round(((i as f32 / N as f32) - 0.5).abs() * 126.).min(63.) as usize));
    let mut out = vec![p(0)];
    let mut from = p(0);
    for i in 1..=N {
        let (c, q) = (p(i - 1), p(i));
        let to = ((c.0 + q.0) * 0.5, (c.1 + q.1) * 0.5);
        for t in [0.25f32, 0.5, 0.75, 1.] {
            let u = 1. - t;
            out.push((u * u * from.0 + 2. * u * t * c.0 + t * t * to.0, u * u * from.1 + 2. * u * t * c.1 + t * t * to.1));
        }
        from = to;
    }
    out.push(p(N));
    out
}

/// The page's frame(s): the screen's rounded frame s in from its sides.
fn frame(r: Rect, s: f32, step: f32) -> Vec<Pos2> {
    let (w, h) = (r.width(), r.height());
    let rad = (28f32.min(w.min(h) * 0.04) - s * 0.3).max(4.);
    rrect(Rect::from_min_size(r.min + vec2(s, s), vec2(w - 2. * s, h - 2. * s)), rad, step)
}

/// The canvas's roundRect as points — from the top edge just past the top-left corner, clockwise — its straight edges
/// cut every `step` (for a colour that changes along them).
fn rrect(b: Rect, rad: f32, step: f32) -> Vec<Pos2> {
    let rad = rad.min(b.width() * 0.5).min(b.height() * 0.5).max(0.);
    let mut out = vec![pos2(b.min.x + rad, b.min.y)];
    let k = ((rad * PI / 2. / 3.).ceil() as usize).max(2);
    for (c, a0) in [(pos2(b.max.x - rad, b.min.y + rad), -PI / 2.), (pos2(b.max.x - rad, b.max.y - rad), 0.), (pos2(b.min.x + rad, b.max.y - rad), PI / 2.), (pos2(b.min.x + rad, b.min.y + rad), PI)] {
        let (from, to) = (*out.last().unwrap_or(&c), c + Vec2::angled(a0) * rad);
        let n = ((to - from).length() / step).ceil().max(1.) as usize;
        out.extend((1..=n).map(|j| from + (to - from) * (j as f32 / n as f32)));
        out.extend((1..=k).map(|j| c + Vec2::angled(a0 + PI / 2. * j as f32 / k as f32) * rad));
    }
    out.pop(); // (the last corner ends where it began)
    out
}

/// What draws: one mesh, shape after shape in the page's order; `aa`, a pixel (the soft rim every shape gets).
struct Pen {
    m: Mesh,
    aa: f32,
}

impl Pen {
    /// A line through `pts` (closed: on round to its start), `w` wide, with round joins and, open, round ends — the
    /// page's lineJoin and lineCap — as one piece, its sides softened over a pixel; `col(at)`: its colour there.
    fn line(&mut self, pts: &[Pos2], closed: bool, w: f32, col: impl Fn(Pos2) -> Color32) {
        let mut p: Vec<Pos2> = Vec::with_capacity(pts.len());
        for &q in pts {
            if p.last().is_none_or(|l: &Pos2| (q - *l).length_sq() > 1e-6) {
                p.push(q);
            }
        }
        if closed && p.len() > 2 && (p[0] - p[p.len() - 1]).length_sq() <= 1e-6 {
            p.pop();
        }
        let n = p.len();
        if n < 2 || w <= 0. {
            return;
        }
        let aa = self.aa;
        // (thinner than a pixel: a pixel wide, as faint as it's thin)
        let (hw, k) = if w < aa { (aa * 0.5, w / aa) } else { (w * 0.5, 1.) };
        let (inn, out) = ((hw - aa * 0.5).max(0.), hw + aa * 0.5);
        let side = |a: Pos2, b: Pos2| {
            let d = (b - a).normalized();
            vec2(-d.y, d.x)
        };
        // each point's way across: the two sides' meeting (a mitre, never more than twice the width out)
        let nrm: Vec<Vec2> = (0..n)
            .map(|i| {
                let prev = if i > 0 { Some(side(p[i - 1], p[i])) } else if closed { Some(side(p[n - 1], p[0])) } else { None };
                let next = if i + 1 < n { Some(side(p[i], p[i + 1])) } else if closed { Some(side(p[n - 1], p[0])) } else { None };
                match (prev, next) {
                    (Some(a), Some(b)) => {
                        let s = a + b;
                        let l2 = s.length_sq();
                        if l2 < 1e-4 {
                            a
                        } else {
                            let v = s * (2. / l2);
                            if v.length() > 2. { v.normalized() * 2. } else { v }
                        }
                    }
                    (Some(a), None) | (None, Some(a)) => a,
                    _ => Vec2::ZERO,
                }
            })
            .collect();
        let m = &mut self.m;
        let base = m.vertices.len() as u32;
        let cols: Vec<Color32> = p.iter().map(|&q| col(q).gamma_multiply(k)).collect();
        for i in 0..n {
            let (q, v, c) = (p[i], nrm[i], cols[i]);
            m.colored_vertex(q - v * out, Color32::TRANSPARENT);
            m.colored_vertex(q - v * inn, c);
            m.colored_vertex(q + v * inn, c);
            m.colored_vertex(q + v * out, Color32::TRANSPARENT);
        }
        let quads = |m: &mut Mesh, a: u32, b: u32| {
            for q in 0..3 {
                m.add_triangle(a + q, a + q + 1, b + q + 1);
                m.add_triangle(a + q, b + q + 1, b + q);
            }
        };
        for i in 0..n as u32 - 1 {
            quads(m, base + 4 * i, base + 4 * (i + 1));
        }
        if closed {
            quads(m, base + 4 * (n as u32 - 1), base);
        } else {
            // the round ends: half a disc beyond each, sharing the line's own corners
            let first = (p[0], nrm[0], (p[0] - p[1]).normalized(), cols[0], base);
            let last = (p[n - 1], nrm[n - 1], (p[n - 1] - p[n - 2]).normalized(), cols[n - 1], base + 4 * (n as u32 - 1));
            for (q, v, u, c, b) in [first, last] {
                let kk = ((out * 1.5).ceil() as u32).clamp(3, 24);
                let mid = m.vertices.len() as u32;
                m.colored_vertex(q, c);
                let (mut pi, mut po) = (b + 1, b);
                for j in 1..=kk {
                    let (ni, no) = if j == kk {
                        (b + 2, b + 3)
                    } else {
                        let th = PI * j as f32 / kk as f32;
                        let d = -v * th.cos() + u * th.sin();
                        let i0 = m.vertices.len() as u32;
                        m.colored_vertex(q + d * inn, c);
                        m.colored_vertex(q + d * out, Color32::TRANSPARENT);
                        (i0, i0 + 1)
                    };
                    m.add_triangle(mid, pi, ni);
                    m.add_triangle(pi, po, no);
                    m.add_triangle(pi, no, ni);
                    (pi, po) = (ni, no);
                }
            }
        }
    }

    /// An open line through `pts` (where, half its width there, its colour there): crisp, its sides softened over a
    /// pixel, or `soft`, its light falling off from its middle to nothing at its sides as a glow's does; no ends of its
    /// own (what's drawn with it fades out at both).
    fn ribbon(&mut self, pts: &[(Pos2, f32, Color32)], soft: bool) {
        // (across it: where, a share of its half width, and how much of its light)
        const SOFT: [(f32, f32); 7] = [(-1., 0.), (-0.6, 0.18), (-0.25, 0.7), (0., 1.), (0.25, 0.7), (0.6, 0.18), (1., 0.)];
        let n = pts.len();
        if n < 2 {
            return;
        }
        let aa = self.aa;
        let m = &mut self.m;
        let base = m.vertices.len() as u32;
        let k = if soft { SOFT.len() } else { 4 } as u32;
        for i in 0..n {
            let (q, hw, c) = pts[i];
            // (the way across: square to the line through its two neighbours)
            let d = (pts[(i + 1).min(n - 1)].0 - pts[i.saturating_sub(1)].0).normalized();
            let v = vec2(-d.y, d.x);
            if soft {
                let hw = hw.max(aa);
                for (t, f) in SOFT {
                    m.colored_vertex(q + v * (t * hw), c.gamma_multiply(f));
                }
                continue;
            }
            // (thinner than a pixel: a pixel wide, as faint as it's thin)
            let (hw, c) = if hw * 2. < aa { (aa * 0.5, c.gamma_multiply(hw * 2. / aa)) } else { (hw, c) };
            let (inn, out) = ((hw - aa * 0.5).max(0.), hw + aa * 0.5);
            m.colored_vertex(q - v * out, Color32::TRANSPARENT);
            m.colored_vertex(q - v * inn, c);
            m.colored_vertex(q + v * inn, c);
            m.colored_vertex(q + v * out, Color32::TRANSPARENT);
        }
        for i in 0..n as u32 - 1 {
            let (a, b) = (base + k * i, base + k * (i + 1));
            for q in 0..k - 1 {
                m.add_triangle(a + q, a + q + 1, b + q + 1);
                m.add_triangle(a + q, b + q + 1, b + q);
            }
        }
    }

    /// A soft round light at `c`, `r` out: strongest at its middle, falling off as light does (`a` of `col` there).
    fn glow(&mut self, c: Pos2, r: f32, col: Color32, a: f32) {
        const K: [f32; 6] = [0.12, 0.26, 0.42, 0.6, 0.8, 1.];
        let n = ((r * 0.6).ceil() as u32).clamp(24, 64);
        let m = &mut self.m;
        let b = m.vertices.len() as u32;
        m.colored_vertex(c, shine(col, a));
        for k in K {
            let c2 = shine(col, a * (-4. * k * k).exp() * (1. - k));
            for i in 0..n {
                m.colored_vertex(c + Vec2::angled(i as f32 / n as f32 * TAU) * r * k, c2);
            }
        }
        for i in 0..n {
            let j = (i + 1) % n;
            m.add_triangle(b, b + 1 + i, b + 1 + j);
            for ring in 0..K.len() as u32 - 1 {
                let (p, q) = (b + 1 + ring * n, b + 1 + (ring + 1) * n);
                m.add_triangle(p + i, p + j, q + j);
                m.add_triangle(p + i, q + j, q + i);
            }
        }
    }

    /// What lies between a side's edge and a curve along it ((s, d) points, s growing), filled: `col(d)` its colour d in
    /// (the page's gradients run straight in from the edge; `cut`: depths where the colour is worked out exactly — a
    /// gradient's stops and a few between), the curve's side softened over a pixel.
    fn under(&mut self, sd: &Side, pts: &[(f32, f32)], cut: &[f32], col: &dyn Fn(f32) -> Color32) {
        let m = &mut self.m;
        for w in pts.windows(2) {
            let ((s0, d0), (s1, d1)) = (w[0], w[1]);
            let (d0, d1) = (d0.max(0.), d1.max(0.));
            if s1 <= s0 || d0.max(d1) <= 0. {
                continue;
            }
            // (the column cut into bands of depth, each its own piece: the colour exact at every cut)
            let mut lo = 0.;
            for hi in cut.iter().copied().filter(|&c| c > 0.).chain([f32::INFINITY]) {
                if lo >= d0.max(d1) {
                    break;
                }
                let poly = clip(&clip(&[(s0, 0.), (s1, 0.), (s1, d1), (s0, d0)], lo, false), hi, true);
                if poly.len() >= 3 {
                    let b = m.vertices.len() as u32;
                    for &(s, d) in &poly {
                        m.colored_vertex(sd.at(s, d), col(d));
                    }
                    for k in 1..poly.len() as u32 - 1 {
                        m.add_triangle(b, b + k, b + k + 1);
                    }
                }
                lo = hi;
            }
        }
        for w in pts.windows(2) {
            let ((s0, d0), (s1, d1)) = (w[0], w[1]);
            if d0.max(d1) <= 0. {
                continue;
            }
            let t = vec2(s1 - s0, d1 - d0).normalized();
            let n = (sd.s * -t.y + sd.d * t.x) * self.aa;
            let (p0, p1) = (sd.at(s0, d0.max(0.)), sd.at(s1, d1.max(0.)));
            let b = m.vertices.len() as u32;
            m.colored_vertex(p0, col(d0.max(0.)));
            m.colored_vertex(p1, col(d1.max(0.)));
            m.colored_vertex(p1 + n, Color32::TRANSPARENT);
            m.colored_vertex(p0 + n, Color32::TRANSPARENT);
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b, b + 2, b + 3);
        }
    }

    /// Bars standing in from a side ((where along it, how tall)), `r` round at their ends, as one shape where they
    /// overlap: what lies under the highest of them at each point along the side.
    fn capsules(&mut self, sd: &Side, bars: &[(f32, f32)], r: f32, col: Color32) {
        let (n, gap) = (bars.len(), sd.len / bars.len().max(1) as f32);
        let pts: Vec<(f32, f32)> = (0..=sd.len.ceil() as usize)
            .map(|i| {
                let s = (i as f32).min(sd.len);
                let lo = ((s - r) / gap - 0.5).floor().max(0.) as usize;
                let hi = (((s + r) / gap - 0.5).ceil().max(0.) as usize).min(n.saturating_sub(1));
                let top = (lo..=hi).filter_map(|k| bars.get(k)).filter(|(c, _)| (s - c).abs() < r).map(|&(c, hh)| hh + (r * r - (s - c) * (s - c)).sqrt()).fold(0f32, f32::max);
                (s, top)
            })
            .collect();
        self.under(sd, &pts, &[], &|_| col);
    }
}

/// A polygon ((s, d) points) cut at depth `at`: what's below it (`below`) or above it kept.
fn clip(poly: &[(f32, f32)], at: f32, below: bool) -> Vec<(f32, f32)> {
    let inside = |p: (f32, f32)| if below { p.1 <= at } else { p.1 >= at };
    let mut out = Vec::with_capacity(poly.len() + 2);
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        if inside(p) {
            out.push(p);
        }
        if inside(p) != inside(q) {
            let t = (at - p.1) / (q.1 - p.1);
            out.push((p.0 + (q.0 - p.0) * t, at));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_maths() {
        // the spectrum along a side: the bass in the middle, the treble at both corners (as the page rounds)
        assert_eq!((band(0, 24), band(11, 24), band(12, 24), band(23, 24)), (60, 3, 3, 60));
        let wv = wave(640., |k| k as f32);
        assert_eq!((wv[0], *wv.last().unwrap()), ((0., 63.), (640., 63.)));
        assert!(wv.windows(2).all(|p| p[1].0 >= p[0].0), "a wave runs along its side, never back");
        assert!(wv.iter().any(|p| p.1 < 1.), "and dips to the bass's reach in the middle");
        // the frame: a closed rounded rectangle, from just past its top-left corner, clockwise
        let r = Rect::from_min_size(Pos2::ZERO, vec2(400., 300.));
        let f = frame(r, 2., 1e4);
        assert!((f[0] - pos2(13.4, 2.)).length() < 1e-4, "{:?}", f[0]);
        let len: f32 = (0..f.len()).map(|i| (f[(i + 1) % f.len()] - f[i]).length()).sum();
        let rad = 12. - 0.6;
        assert!((len - (2. * (396. + 296.) - 8. * rad + TAU * rad)).abs() < 0.5, "its length {len}");
        // a loop measured: a point so far along it, gone round as often as need be
        let sq = [pos2(0., 0.), pos2(100., 0.), pos2(100., 100.), pos2(0., 100.)];
        let lp = Loop::new(&sq);
        assert_eq!((lp.total, lp.point(250.), lp.point(-25.), lp.point(425.)), (400., pos2(50., 100.), pos2(0., 25.), pos2(25., 0.)));
        // Trace, two seconds of a steady song at 60 a second: its head brightest, the light behind it fading as it goes,
        // drawn, and moved as far as its pace says (anticlockwise: back along the path)
        let th = Th { bg: Color32::BLACK, a: Color32::from_rgb(120, 140, 255), b: Color32::from_rgb(255, 90, 180), ink: Color32::WHITE };
        let (bands, set) = ([0.5f32; 64], RimSet { still: false, glow: 1, a: th.a, b: th.b, mix: 0.5 });
        let mut fx = Fx::default();
        let m = (0..120)
            .map(|k| draw(&mut fx, "Trace", r, &th, 1., &set, &Heard { bands: &bands, slow: &bands, beat: k % 30 == 0, kick: 0.3, now: k as f64 * 16.7, dt: 1. / 60. }, 1.))
            .last()
            .unwrap();
        assert!(m.vertices.len() > 400 && m.vertices.iter().all(|v| v.pos.x.is_finite() && v.pos.y.is_finite()), "{}", m.vertices.len());
        assert!(fx.went > 0.6 && fx.went < 1.2 && (fx.at - (0.62 - fx.went as f32).rem_euclid(1.)).abs() < 1e-3, "{} {}", fx.went, fx.at);
        // Rim's light: full at the edge, half a σ in still strong, gone deep inside
        let cells = corner_cells(28.);
        let at = |x: f32, y: f32| light(x, y, 1280., 800., 8., &cells);
        assert!((at(640., 0.) - 1.).abs() < 1e-3 && at(640., 4.) > 0.6 && at(640., 40.) < 1e-3, "{} {} {}", at(640., 0.), at(640., 4.), at(640., 40.));
        assert!(at(5., 5.) > at(640., 5.), "a corner is lit from two sides");
        assert!((phi(0.) - 0.5).abs() < 1e-6 && (phi(1.) - 0.841_344_7).abs() < 1e-5);
        // a gradient between two colours: the canvas's, colour and alpha each running straight
        let g = grad(&[(0., Color32::RED, 1.), (1., Color32::BLUE, 0.)], 0.5);
        assert_eq!(g, Color32::from_rgba_premultiplied(64, 0, 64, 128));
    }
}
