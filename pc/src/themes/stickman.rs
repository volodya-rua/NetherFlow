// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Stickman: its timeline (the page's Pencil) — a line drawn by hand up to now, dotted after it, and a stick figure
// running along it (standing while paused): the same moves as the figures dancing in its scene.
use super::Bar;
use crate::ui::fade;
use eframe::egui::Color32;
use std::f32::consts::TAU;

pub(super) fn bar(o: &Bar) {
    let (px, y, run, now, a) = (o.px, o.mid + 7., o.live, o.now, o.a);
    o.dashed(px, o.w, y, 1.2, fade(o.i, 0.35), 1., 5.);
    // (the line boils, as the figures above it do)
    let seed = (now / 125.).floor();
    let mut pts = vec![(0., y)];
    let mut x = 4.;
    while x <= px {
        pts.push((x, y + (x * 0.37 + seed).sin() * 0.45 + (x * 0.11).sin() * 0.6));
        x += 4.;
    }
    if pts.len() > 1 {
        o.line(&pts, 1.7, Color32::from_rgb(0x2b, 0x29, 0x25));
    }
    // the runner (12 px tall)
    let s = 22.;
    let ph = if run { now / 330. } else { 0. };
    let sw = (ph * TAU).sin();
    let lb = |p: (f32, f32), ang: f32, len: f32| (p.0 + len * ang.sin(), p.1 + len * ang.cos());
    let hip = (px, y - s * (0.47 + if run { sw.abs() * 0.05 } else { 0. }));
    let nk = (hip.0 + if run { s * 0.1 } else { 0. }, hip.1 - s * 0.3);
    let l = if run { sw * 0.85 } else { 0.2 };
    let k1 = lb(hip, l, s * 0.26);
    let f1 = lb(k1, if run { l - 0.25 - (-sw).max(0.) * 1.2 } else { 0.2 }, s * 0.25);
    let k2 = lb(hip, -l, s * 0.26);
    let f2 = lb(k2, if run { -l - 0.25 - sw.max(0.) * 1.2 } else { -0.2 }, s * 0.25);
    let e1 = lb(nk, if run { -l * 0.9 } else { 0.3 }, s * 0.16);
    let h1 = lb(e1, if run { -l * 0.9 + 1.5 } else { 0.2 }, s * 0.15);
    let e2 = lb(nk, if run { l * 0.9 } else { -0.3 }, s * 0.16);
    let h2 = lb(e2, if run { l * 0.9 + 1.5 } else { -0.2 }, s * 0.15);
    for (p, q) in [(hip, nk), (nk, e1), (e1, h1), (nk, e2), (e2, h2), (hip, k1), (k1, f1), (hip, k2), (k2, f2)] {
        o.line(&[p, q], 2., a);
    }
    let hd = (nk.0 + (nk.0 - hip.0) * 0.35, nk.1 - s * 0.11);
    o.dot(hd.0, hd.1, s * 0.085, a);
    if run {
        // (speed lines)
        for dy in [-0.7, -0.45, -0.2] {
            o.line(&[(px - s * 0.9, y + dy * s), (px - s * 0.55, y + dy * s)], 1., fade(o.i, 0.3));
        }
    }
}
