// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Redline: its timeline (the page's Lap) — the track, its sectors (the song's parts, the ones driven purple), the
// stretch driven in red, a chequered flag at the end and a car at now trailing light; the rev counter round the play
// button, its needle on the bass; fifteen shift lights over the header lighting up with it; and the dash in the mood
// button's place: the gear (up one every eighth of the song) and the speed, fifteen times a second.
// The race itself (3D, Extreme+) is race.rs: in the motorway's place once it's faded in (race_ready in themes.rs), the
// dash then on the race car's speed (race_kmh).
use super::{word, Bar};
use crate::screen::Cx;
use crate::timeline::halo;
use crate::ui::{fade, rgb};
use crate::App;
use eframe::egui::epaint::Mesh;
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};
use std::sync::Mutex;

// (the song map's rows on the song's clock, for the sectors: whose they are, and when each starts — set every frame)
static LAP: Mutex<(String, Vec<f64>)> = Mutex::new((String::new(), Vec::new()));

pub(super) fn bar(o: &Bar) {
    let (w, px, kick, a, i) = (o.w, o.px, o.kick, o.a, o.i);
    let y = o.mid + 3.;
    let dur = if o.dur > 0. { o.dur } else { 1. };
    // (the track: dark asphalt between two faint white lines)
    o.rect(0., y - 5., w, 10., Color32::from_black_alpha(110));
    o.rect(0., y - 5., w, 1., fade(i, 0.16));
    o.rect(0., y + 4., w, 1., fade(i, 0.1));
    o.rect(0., y - 2., w, 4., fade(i, 0.14));
    if px > 0. {
        halo(o.p, o.rc(0., y - 2., px, 4.), 0., a, 10.);
        let r = o.rc(0., y - 2., px, 4.);
        let mut m = Mesh::default();
        for (at, c) in [(r.left_top(), fade(a, 0.12)), (r.right_top(), a), (r.right_bottom(), a), (r.left_bottom(), fade(a, 0.12))] {
            m.colored_vertex(at, c);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        o.p.add(Shape::mesh(m));
    }
    // (sectors: each part of the song where it starts — purple once driven)
    if let Ok(lap) = LAP.lock() {
        if lap.0 == o.id {
            for t in &lap.1 {
                let x = (*t / dur * w as f64).round() as f32;
                if x > 3. && x < w - 16. {
                    o.rect(x - 1., y - 7., 2., 14., if x < px { rgb(0xb84dff) } else { fade(i, 0.45) });
                }
            }
        }
    }
    // (the chequered flag)
    for k in 0..4 {
        for j in 0..4 {
            o.rect(w - 12. + k as f32 * 3., y - 6. + j as f32 * 3., 3., 3., if (k + j) % 2 == 1 { Color32::WHITE } else { rgb(0x111111) });
        }
    }
    // (its trail)
    for k in 1..=6 {
        let k = k as f32;
        o.rect(px - 4. - k * (7. + if o.live { kick * 4. } else { 0. }), y - 1., 6., 2., fade(a, 0.36 - k * 0.05));
    }
    halo(o.p, Rect::from_center_size(o.at(px, y), vec2(10., 10.)), 5., a, 12. + kick * 10.);
    o.fill(&[(px + 7., y), (px - 5., y - 6.), (px - 2., y)], Color32::WHITE);
    o.fill(&[(px + 7., y), (px - 2., y), (px - 5., y + 6.)], Color32::WHITE);
}

/// The rev counter round the play button at `c` (the page's .tacho and .needle): a scale between 41 and 48.5 px out,
/// a tick every 26°, its last stretch red, from below the left round over the top to below the right; the needle on
/// `rev` (0…1), red from halfway out, glowing.
pub(super) fn tacho(p: &Painter, c: Pos2, rev: f32) {
    // (an angle on the dial, clockwise from straight up, in degrees: its start is 230°)
    let dir = |deg: f32| {
        let a = (deg - 90.).to_radians();
        vec2(a.cos(), a.sin())
    };
    let band = |from: f32, to: f32, col: Color32| {
        let n = ((to - from) / 2.).ceil().max(1.) as usize;
        let mut m = Mesh::default();
        for k in 0..=n {
            let d = dir(from + (to - from) * k as f32 / n as f32);
            m.colored_vertex(c + d * 41., col);
            m.colored_vertex(c + d * 48.5, col);
        }
        for k in 0..n as u32 {
            m.add_triangle(2 * k, 2 * k + 1, 2 * k + 3);
            m.add_triangle(2 * k, 2 * k + 3, 2 * k + 2);
        }
        p.add(Shape::mesh(m));
    };
    // (its bezel: a dark ring the scale sits in, a bright hairline round its outside, a faint one inside)
    let ring = |r: f32, w: f32, col: Color32| {
        p.circle_stroke(c, r, Stroke::new(w, col));
    };
    ring(45., 13., Color32::from_black_alpha(150));
    ring(51.5, 1., Color32::from_white_alpha(46));
    ring(38.5, 1., Color32::from_white_alpha(18));
    let mut d = 0.;
    while d <= 261.4 {
        band(-130. + d, -130. + d + 1.4, Color32::from_white_alpha(204));
        d += 26.;
    }
    band(-130. + 200., -130. + 260., rgb(0xff1e2d));
    // (the needle: straight down turned 50° and on round by the revs, 3 px wide, 47 px long)
    let a = (50. + rev.clamp(0., 1.) * 260.).to_radians();
    let down = vec2(-a.sin(), a.cos());
    let (from, to) = (c + down * 47. * 0.54, c + down * 47.);
    p.line_segment([from, to], Stroke::new(7., fade(rgb(0xff1e2d), 0.25)));
    p.line_segment([from, to], Stroke::new(3., rgb(0xff1e2d)));
    p.line_segment([from + (to - from) * 0.55, to], Stroke::new(1., rgb(0xffb0b6)));
}

/// The shift lights, fifteen across the top of the window, 7 px down: five green, five red, five blue, each lit as the
/// revs pass it (the page's .shift).
pub(super) fn lights(p: &Painter, c: &Cx, rev: f32) {
    let x0 = c.w * 0.5 - (15. * 9. + 14. * 5.) * 0.5;
    // (their housing: a black strip with rounded ends, a faint rim and a sheen along its top)
    let hous = Rect::from_min_max(pos2(x0 - 7., 1.), pos2(x0 + 14. * 14. + 9. + 7., 22.));
    p.add(eframe::egui::epaint::RectShape::filled(hous.translate(vec2(0., 3.)), 10.5, Color32::from_black_alpha(120)).with_blur_width(10.));
    p.rect_filled(hous, 10.5, rgb(0x08090b));
    p.rect_stroke(hous, 10.5, Stroke::new(1., Color32::from_white_alpha(28)), eframe::egui::StrokeKind::Inside);
    p.hline(hous.left() + 10.0..=hous.right() - 10., hous.top() + 1.5, Stroke::new(1., Color32::from_white_alpha(22)));
    for i in 0..15 {
        let col = rgb(if i < 5 { 0x2bff5a } else if i < 10 { 0xff2030 } else { 0x3d6bff });
        let op = ((rev * 15.5 - i as f32) * 1.4).clamp(0.1, 1.);
        let at = pos2(x0 + i as f32 * 14. + 4.5, 7. + 4.5);
        p.add(eframe::egui::epaint::RectShape::filled(Rect::from_center_size(at, vec2(13., 13.)), 6.5, fade(col, 0.6 * op)).with_blur_width(8.));
        p.circle_filled(at, 4.5, Color32::from_white_alpha(10));
        p.circle_filled(at, 4.5, fade(col, op));
        p.circle_filled(at - vec2(1.4, 1.4), 1.4, Color32::from_white_alpha((op * 150.) as u8));
    }
}

impl App {
    // (every frame: the needle on the bass; the gear and the speed fifteen times a second; the sectors where they are)
    pub(super) fn redline_tick(&mut self, now: f64, kick: f32, t: f64, dur: f64) {
        let bass = self.bass_s;
        let (rows, id) = (self.lyrics_sections().1, self.pl.current.as_ref().map_or(String::new(), |c| c.id.clone()));
        if let Ok(mut lap) = LAP.lock() {
            *lap = (id, rows);
        }
        let race = self.race_kmh();
        let x = &mut self.themes.extras;
        x.rev = if self.playing { (0.12 + bass * 0.95 + kick * 0.25).min(1.) } else { 0.06 };
        if now - x.dash_at < 0.066 {
            return;
        }
        x.dash_at = now;
        x.gear = if !self.playing || dur <= 0. { 0 } else { 1 + ((t / dur * 8.).floor() as u32).min(7) };
        x.kmh = (x.gear as f32 * 34. * (0.55 + x.rev * 0.55)).round() as u32;
        if let Some(k) = race {
            // (the race shown: the car on screen's speed, and its gear from that — one every 45 km/h, 1 to 7)
            (x.kmh, x.gear) = (k as u32, ((k / 45.).ceil() as u32).clamp(1, 7));
        }
    }

    /// The dash in the mood button's place (the page's .dash): the gear in the wide face in the accent, the speed in
    /// Orbitron, white, then KM/H, small. Drawn from `at` when given; how wide, always.
    pub(super) fn redline_dash(&self, c: &Cx, at: Option<Pos2>) -> f32 {
        let p = &c.p;
        let x = &self.themes.extras;
        let gear = if x.gear == 0 { "N".to_string() } else { x.gear.to_string() };
        let gg = word(p, &gear, "Unbounded", 24., 0., c.th.a);
        let gs = word(p, &x.kmh.to_string(), "Orbitron", 26., 0., Color32::WHITE);
        let gk = word(p, "KM/H", "Chakra Petch", 9., 0.14, fade(c.th.ink, 0.7));
        let zero = word(p, "0", "Orbitron", 26., 0., Color32::WHITE).size().x; // (its numbers at least 3.2 wide, as the page's ch)
        let (w0, w1) = (gg.size().x.max(word(p, "0", "Unbounded", 24., 0., c.th.a).size().x * 1.1), gs.size().x.max(zero * 3.2));
        let total = w0 + 9. + w1 + 9. + gk.size().x;
        let Some(at) = at else { return total };
        // (on one baseline: the numbers' bottoms, the small word's)
        let base = at.y + 10.;
        // (its plate: a slanted carbon-black panel behind it, a faint rim, the accent under the gear)
        let plate = Rect::from_min_max(pos2(at.x - 14., base - 26.), pos2(at.x + total + 14., base + 8.));
        let sl = |r: Rect| vec![pos2(r.left() + 8., r.top()), r.right_top(), pos2(r.right() - 8., r.bottom()), r.left_bottom()];
        let shape = |pts: Vec<Pos2>, col: Color32| p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        shape(sl(plate.translate(vec2(0., 4.))), Color32::from_black_alpha(90));
        shape(sl(plate), Color32::from_rgba_unmultiplied(8, 9, 11, 215));
        p.add(Shape::closed_line(sl(plate), Stroke::new(1., Color32::from_white_alpha(26))));
        shape(sl(Rect::from_min_max(pos2(plate.left() + 2., plate.bottom() - 3.), pos2(at.x + w0 + 6., plate.bottom()))), c.th.a);
        p.line_segment([pos2(at.x + w0 + 4.5, plate.top() + 7.), pos2(at.x + w0 + 1., plate.bottom() - 7.)], Stroke::new(1., Color32::from_white_alpha(30)));
        p.galley(pos2(at.x + (w0 - gg.size().x) * 0.5, base - gg.size().y * 0.82), gg, c.th.a);
        p.galley(pos2(at.x + w0 + 9. + w1 - gs.size().x, base - gs.size().y * 0.8), gs, Color32::WHITE);
        p.galley(pos2(at.x + w0 + 9. + w1 + 9., base - gk.size().y * 0.8), gk, Color32::WHITE);
        total
    }
}
