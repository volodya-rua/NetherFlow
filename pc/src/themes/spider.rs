// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Spider: its timeline (the page's Web) — a strand sagging from the start to now, a spider hanging off it, bobbing on
// the beat, the rest a dotted line yet to be spun; and its sound effects: on a big kick, a comic word in a burst pops up
// round the edges (never on the lyrics), one at a time, 1.8 s apart at the least.
use super::{bez, dice, keys, word, Bar};
use crate::screen::Cx;
use crate::ui::{fade, rgb};
use crate::App;
use eframe::egui::epaint::{Mesh, QuadraticBezierShape, TextShape};
use eframe::egui::{pos2, vec2, Align2, Color32, Painter, Pos2, Shape, Stroke};
use std::f32::consts::PI;

pub const SFX: [&str; 9] = ["POW!", "BAM!", "WHAM!", "ZAP!", "KRAK!", "BOOM!", "THWIP!", "SNAP!", "WHOOSH!"];

pub(super) fn bar(o: &Bar) {
    let (px, run, now, kick, i) = (o.px, o.live, o.now, o.kick, o.i);
    let y = o.mid - 6.;
    let sag = (px * 0.03).min(10.);
    o.dashed(px, o.w, y, 1., fade(i, 0.28), 2., 5.);
    let mut pts = vec![(0., y)];
    let mut x = 0.;
    while x <= px {
        pts.push((x, y + (PI * x / px.max(1.)).sin() * sag));
        x += 6.;
    }
    pts.push((px, y));
    o.line(&pts, 1.3, fade(i, 0.9));
    // (a few threads hanging off it)
    let mut x = 40.;
    while x < px - 10. {
        let yy = y + (PI * x / px).sin() * sag;
        o.line(&[(x, yy), (x + 6., yy + 7.), (x + 12., yy)], 0.8, fade(i, 0.35));
        x += 90.;
    }
    // the spider, on its thread
    let bob = if run { (now / 300.).sin() * 1.5 } else { 0. } + kick * 4.;
    let sy = y + 12. + bob;
    o.line(&[(px, y), (px, sy - 3.)], 1., fade(i, 0.8));
    for sd in [-1f32, 1.] {
        for k in 0..4 {
            let k = k as f32;
            let a = (k - 1.5) * 0.45;
            let wig = if run { (now / 90. + k * 2. + sd).sin() * 0.15 } else { 0. };
            let (kx, ky) = (px + sd * 5.5, sy - 1. + (k - 1.5) * 2.);
            let pts = [o.at(px + sd * 1.5, sy + (k - 1.5)), o.at(kx, ky - 3. + wig * 8.), o.at(px + sd * (8. + a.cos() * 2.), sy + 3. + (k - 1.5) * 2.2)];
            o.p.add(QuadraticBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::new(1.2, i)));
        }
    }
    o.dot(px, sy + 1.5, 3.6, i);
    o.dot(px, sy - 2.5, 2.2, i);
    o.dot(px, sy + 1.8, 1.4, o.a);
}

// (the burst behind a word: the page's star, as shares of its box)
const BURST: [(f32, f32); 16] = [(0.5, 0.), (0.6, 0.22), (0.86, 0.06), (0.76, 0.32), (1., 0.4), (0.79, 0.55), (0.96, 0.8), (0.68, 0.72), (0.6, 1.), (0.46, 0.78), (0.22, 0.96), (0.26, 0.7), (0., 0.66), (0.2, 0.5), (0.04, 0.24), (0.32, 0.28)];

/// A sound effect, `u` of the way through its 1.2 s: the word (Bagel Fat One, white, edged in black) in its burst, turned
/// by `turn` degrees, at `at` (its top left, as shares of the window), popping in and gone — a hard black shadow under both.
pub(super) fn sfx(p: &Painter, c: &Cx, words: &str, at: [f32; 2], turn: f32, col: u32, u: f32) {
    if !(0. ..1.).contains(&u) {
        return;
    }
    let ease = |s| bez(0.2, 1.7, 0.4, 1., s);
    let k = keys(&[(0., 0.), (0.18, 1.12), (0.3, 1.), (1., 1.06)], u, ease);
    let op = keys(&[(0., 0.), (0.18, 1.), (0.8, 1.), (1., 0.)], u, ease).clamp(0., 1.);
    if k <= 0.01 || op <= 0. {
        return;
    }
    let size = (0.042 * c.w).clamp(30., 58.);
    let g = word(p, words, "Bagel Fat One", size, 0., Color32::WHITE);
    // (its box: the word and its padding, .2em .3em; the burst out past it, 55 % of its height and 35 % of its width)
    let (bw, bh) = (g.size().x + 0.6 * size, g.size().y + 0.4 * size);
    let centre = pos2(at[0] * c.w + bw * 0.5, at[1] * c.h + bh * 0.5);
    let (sn, cs) = turn.to_radians().sin_cos();
    let place = |dx: f32, dy: f32, off: f32| centre + vec2((dx * cs - dy * sn) * k + off, (dx * sn + dy * cs) * k + off);
    let (ew, eh) = (bw * 1.7, bh * 2.1);
    let burst = |off: f32, fill: Color32| {
        let mut m = Mesh::default();
        m.colored_vertex(place(0., 0., off), fill);
        for (x, y) in BURST {
            m.colored_vertex(place((x - 0.5) * ew, (y - 0.5) * eh, off), fill);
        }
        for j in 0..16 {
            m.add_triangle(0, 1 + j, 1 + (j + 1) % 16);
        }
        p.add(Shape::mesh(m));
    };
    let black = fade(Color32::BLACK, op);
    burst(4., black);
    burst(0., fade(rgb(col), op));
    // (the word: its black edge — the stroke under the fill, .06 em, half of it showing — then white; its shadow first)
    let sized = word(p, words, "Bagel Fat One", size * k, 0., Color32::WHITE);
    let text = |at: Pos2, col: Color32| {
        p.add(TextShape::new(at - sized.size() * 0.5, sized.clone(), col).with_angle_and_anchor(turn.to_radians(), Align2::CENTER_CENTER));
    };
    let e = 0.03 * size * k;
    text(place(0., 0., 4.), black);
    for j in 0..8 {
        let a = j as f32 * PI / 4.;
        text(place(0., 0., 0.) + vec2(a.cos(), a.sin()) * e, black);
    }
    text(place(0., 0., 0.), fade(Color32::WHITE, op));
}

impl App {
    // (a big kick, playing, away from home, 1.8 s since the last: a word, round the edges)
    pub(super) fn spider_tick(&mut self, now: f64, kick: f32) {
        let x = &mut self.themes.extras;
        if kick > 0.82 && now - x.last_sfx > 1.8 && self.playing && !self.still && !self.home {
            x.last_sfx = now;
            let w = SFX[(dice(&mut x.seed) * SFX.len() as f32) as usize % SFX.len()];
            let left = dice(&mut x.seed) < 0.5;
            let at = [if left { 3. + dice(&mut x.seed) * 16. } else { 66. + dice(&mut x.seed) * 16. } / 100., (16. + dice(&mut x.seed) * 44.) / 100.];
            let turn = (dice(&mut x.seed) - 0.5) * 30.;
            let col = [0xffe14d, 0xff2d55, 0x2de2ff][(dice(&mut x.seed) * 3.) as usize % 3];
            x.sfx = Some((w, at, turn, col, now));
            if x.said.len() < 40 {
                x.said.push(w);
            }
        }
    }
}
