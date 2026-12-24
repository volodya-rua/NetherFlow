// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Ops: its timeline (the page's Ops) — a dark rail, the part played glowing in the accent, ten sectors, the music in
// small bars along it, a white playhead and a marker under it; the round timer up top between the two teams' scores
// (the song's place in the list, the list's length), five players a side; and the round banners, full width: a team's
// win in a chorus, the teams in turn, and near the end of a long song its final seconds, once.
use super::{word, Bar};
use crate::screen::Cx;
use crate::timeline::halo;
use crate::ui::{fade, rgb};
use crate::App;
use eframe::egui::epaint::Mesh;
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

pub(super) fn bar(o: &Bar) {
    let (w, px, kick, a, i) = (o.w, o.px, o.kick, o.a, o.i);
    let (h, y0) = (4., o.mid - 2.);
    o.rect(0., y0 - 2., w, h + 4., Color32::from_black_alpha(115));
    o.p.rect_stroke(o.rc(0.5, y0 - 1.5, w - 1., h + 3.), 0., Stroke::new(1., Color32::from_white_alpha(36)), StrokeKind::Middle);
    if px > 1. {
        halo(o.p, o.rc(1., y0, px - 1., h), 0., a, 6. + kick * 8.);
        o.rect(1., y0, px - 1., h, a);
    }
    for k in 1..10 {
        o.rect((w * k as f32 / 10.).round(), y0 - 1., 1., h + 2., Color32::from_black_alpha(153));
    }
    let mut x = 0.;
    while x < w {
        let lv = (o.level)(x);
        if lv >= 0.1 {
            o.rect(x, y0 - 3. - lv * 9., 2., lv * 9., if x < px { fade(a, 0.55) } else { fade(i, 0.18) });
        }
        x += 5.;
    }
    o.rect(px - 1., y0 - 6., 2., h + 12., Color32::WHITE);
    o.fill(&[(px - 4., o.h - 2.), (px + 4., o.h - 2.), (px, o.h - 7.)], a);
}

/// A round banner `u` of the way through its 2.7 s (the page's .rbanner in Ops): its words across the whole window, 9 %
/// down, on a band fading out at its ends — blue, orange (`kind` 3) or red (the bomb, 4).
pub(super) fn banner(p: &Painter, c: &Cx, words: &str, kind: u8, u: f32) {
    let (op, k, ty) = super::tactical::banner_motion(u);
    if op <= 0. {
        return;
    }
    let size = (0.036 * c.w).clamp(24., 46.);
    let g = word(p, words, "Chakra Petch", size * k, 0.1, Color32::WHITE);
    let band_h = (size + 40.) * k;
    let top = 0.09 * c.h + ty + (size + 40.) * (1. - k) * 0.5;
    let col = match kind {
        3 => Color32::from_rgba_unmultiplied(222, 155, 53, 230),
        4 => Color32::from_rgba_unmultiplied(190, 35, 35, 235),
        _ => Color32::from_rgba_unmultiplied(93, 121, 174, 224),
    };
    // (transparent, the colour from 18 % to 82 %, transparent)
    let (x0, x1) = (c.w * 0.5 - c.w * 0.5 * k, c.w * 0.5 + c.w * 0.5 * k);
    let xs = [x0, x0 + (x1 - x0) * 0.18, x0 + (x1 - x0) * 0.82, x1];
    let cols = [Color32::TRANSPARENT, fade(col, op), fade(col, op), Color32::TRANSPARENT];
    let mut m = Mesh::default();
    for (x, cl) in xs.iter().zip(cols) {
        m.colored_vertex(pos2(*x, top), cl);
        m.colored_vertex(pos2(*x, top + band_h), cl);
    }
    for j in 0..3 {
        let b = j as u32 * 2;
        m.add_triangle(b, b + 1, b + 3);
        m.add_triangle(b, b + 3, b + 2);
    }
    p.add(Shape::mesh(m));
    // (a bright line along its top and its foot, fading out with it, and a darker shade across its lower half)
    for (y, hh, cl) in [(top, 2., fade(Color32::WHITE, 0.55 * op)), (top + band_h - 2., 2., fade(Color32::WHITE, 0.3 * op)), (top + band_h * 0.55, band_h * 0.45 - 2., fade(Color32::BLACK, 0.22 * op))] {
        let mut m = Mesh::default();
        for (x, c) in xs.iter().zip([Color32::TRANSPARENT, cl, cl, Color32::TRANSPARENT]) {
            m.colored_vertex(pos2(*x, y), c);
            m.colored_vertex(pos2(*x, y + hh), c);
        }
        for j in 0..3 {
            let b = j as u32 * 2;
            m.add_triangle(b, b + 1, b + 3);
            m.add_triangle(b, b + 3, b + 2);
        }
        p.add(Shape::mesh(m));
    }
    let at = pos2(c.w * 0.5 - g.size().x * 0.5, top + band_h * 0.5 - g.size().y * 0.5);
    p.galley(at + vec2(0., 2.), word(p, words, "Chakra Petch", size * k, 0.1, fade(Color32::BLACK, 0.4 * op)), Color32::BLACK);
    p.galley(at, word(p, words, "Chakra Petch", size * k, 0.1, fade(Color32::WHITE, op)), Color32::WHITE);
}

impl App {
    /// The round timer in the mood button's place (the page's .hud in Ops): five players, the blue team's score, the time
    /// left in the song (red under 30 s), the orange team's, five players. Drawn from `at` (its left, the header's
    /// middle) when given; how wide, always.
    pub(super) fn ops_hud(&self, c: &Cx, at: Option<Pos2>) -> f32 {
        let p = &c.p;
        let (t, dur) = self.clock();
        let left = (dur - t).max(0.);
        let timer = format!("{}:{:02}", (left / 60.).floor() as i64, (left % 60.).floor() as i64);
        let low = dur > 0. && left < 30.;
        let (sl, sr) = ((if self.pl.queue.is_empty() { 0 } else { self.pl.qi + 1 }).to_string(), self.pl.queue.len().to_string());

        let gt = word(p, &timer, "Chakra Petch", 20., 0., if low { rgb(0xff5a4a) } else { Color32::WHITE });
        let (gl, gr) = (word(p, &sl, "Chakra Petch", 19., 0., Color32::WHITE), word(p, &sr, "Chakra Petch", 19., 0., Color32::WHITE));
        let (lw, tw, rw) = ((gl.size().x + 12.).max(34.), (gt.size().x + 24.).max(76.), (gr.size().x + 12.).max(34.));
        // (the players: none in a small window, as the page has it, nor where they'd cover the header's tools)
        let faces = !(c.w <= 720. || c.h <= 400.) && lw + tw + rw + 12. + 2. * (5. * 14. + 4. * 3. + 6.) <= self.themes.room;
        let team_w = if faces { 5. * 14. + 4. * 3. + 6. } else { 0. };
        let total = team_w * 2. + lw + 6. + tw + 6. + rw;
        let Some(at) = at else { return total };
        let mut x = at.x;
        let y = at.y;
        let players = |x0: f32, col: Color32| {
            for k in 0..5 {
                let r = Rect::from_min_size(pos2(x0 + k as f32 * 17., y - 9.), vec2(14., 18.));
                p.rect_filled(r, 2., col);
                let q = r.shrink2(vec2(1., 1.));
                super::look::vfill(p, &[q.left_top(), q.right_top(), pos2(q.right(), q.center().y), pos2(q.left(), q.center().y)], q, Color32::from_white_alpha(46), Color32::TRANSPARENT);
                p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 3.), r.max), 2., Color32::from_black_alpha(77));
            }
        };
        if faces {
            players(x, Color32::from_rgba_unmultiplied(93, 121, 174, 191));
            x += team_w;
        }
        // (each box lit from above, a lip of light along its top, a dark foot, a soft shadow under it)
        let pill = |x0: f32, wd: f32, g: &std::sync::Arc<eframe::egui::Galley>, bg: Color32, hgt: f32| {
            let r = Rect::from_min_size(pos2(x0, y - hgt * 0.5), vec2(wd, hgt));
            crate::pages::shadow(p, r, 3., 3., 10., 0.45);
            p.rect_filled(r, 3., bg);
            let up = Rect::from_min_max(r.min + vec2(1., 1.), pos2(r.right() - 1., r.center().y));
            super::look::vfill(p, &[up.left_top(), up.right_top(), up.right_bottom(), up.left_bottom()], up, Color32::from_white_alpha(34), Color32::TRANSPARENT);
            p.hline(r.left() + 2.0..=r.right() - 2., r.top() + 0.5, Stroke::new(1., Color32::from_white_alpha(70)));
            p.hline(r.left() + 2.0..=r.right() - 2., r.bottom() - 0.5, Stroke::new(1., Color32::from_black_alpha(110)));
            let sh = Color32::from_black_alpha(120);
            p.add(eframe::egui::epaint::TextShape::new(r.center() - g.size() * 0.5 + vec2(0., 1.), g.clone(), sh).with_override_text_color(sh));
            p.galley(r.center() - g.size() * 0.5, g.clone(), Color32::WHITE);
        };
        pill(x, lw, &gl, rgb(0x5d79ae), gl.size().y.max(19.) + 8.);
        x += lw + 6.;
        pill(x, tw, &gt, Color32::from_black_alpha(140), gt.size().y.max(20.) + 11.);
        x += tw + 6.;
        pill(x, rw, &gr, rgb(0xde9b35), gr.size().y.max(19.) + 8.);
        x += rw + 6.;
        if faces {
            players(x, Color32::from_rgba_unmultiplied(222, 155, 53, 204));
        }
        total
    }
}
