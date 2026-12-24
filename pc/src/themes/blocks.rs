// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Blocks: its world's heights for the scene (the page's blocksMap), and its timeline (XP: an experience bar).
use super::{word, Bar};
use crate::gfx::Pic;
use eframe::egui::{pos2, vec2, Color32};
use std::sync::{Arc, Once, OnceLock};

/// Its world's map for the scene (height_map): made once, on a thread of its own from the first time it's asked for — the
/// theme put on, picked or kept at the start (themes.rs) —, never in a frame's time (tens of ms, more on a phone). None
/// till it's there: the screen keeps its last picture meanwhile (gfx.rs's Backdrop.wait).
pub fn map() -> Option<Arc<Pic>> {
    static MAP: OnceLock<Arc<Pic>> = OnceLock::new();
    static BEGUN: Once = Once::new();
    BEGUN.call_once(|| _ = std::thread::spawn(|| MAP.set(Arc::new(height_map()))));
    MAP.get().cloned()
}

/// The ground's height at every column of a 256 × 256 patch that repeats without a seam (its noise wraps round: 8, 24
/// and 3 cells across it), worked out once rather than many times over for every pixel: its whole blocks in red, its
/// fraction in green — as the page's blocksMap makes it, number for number.
pub fn height_map() -> Pic {
    const N: usize = 256;
    let hash = |x: u32, y: u32, s: u32| {
        let h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(s.wrapping_mul(1442695041)).wrapping_mul(1274126177);
        let h = (h ^ (h >> 13)).wrapping_mul(1103515245);
        (h ^ (h >> 16)) as f64 / 4294967296.
    };
    let vn = |x: f64, y: f64, per: u32, s: u32| {
        let (ix, iy) = (x.floor(), y.floor());
        let (u, v) = (x - ix, y - iy);
        let (su, sv) = (u * u * (3. - 2. * u), v * v * (3. - 2. * v));
        let g = |i: u32, j: u32| hash((ix as u32 + i) % per, (iy as u32 + j) % per, s);
        (g(0, 0) * (1. - su) + g(1, 0) * su) * (1. - sv) + (g(0, 1) * (1. - su) + g(1, 1) * su) * sv
    };
    let mut rgba = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy, n) = (x as f64, y as f64, N as f64);
            let h = 2. + vn(fx * 8. / n, fy * 8. / n, 8, 1) * 16. + vn(fx * 24. / n, fy * 24. / n, 24, 2) * 5. + vn(fx * 3. / n, fy * 3. / n, 3, 3).powi(3) * 9.;
            let i = (y * N + x) * 4;
            rgba[i] = h.floor() as u8;
            rgba[i + 1] = ((h - h.floor()) * 255.).round() as u8;
            rgba[i + 3] = 255;
        }
    }
    // (and in blue the highest top — the ground's, or the sea's at 9 — within 4 columns every way: where a ray is over
    // it, the scene sends it on over that air in one leap, not block by block)
    let wrap = |v: usize, d: isize| (v as isize + d).rem_euclid(N as isize) as usize;
    let top: Vec<u8> = rgba.chunks(4).map(|c| c[0].max(9)).collect();
    let rows: Vec<u8> = (0..N * N).map(|i| (-4..=4).map(|d| top[i / N * N + wrap(i % N, d)]).max().unwrap()).collect();
    for i in 0..N * N {
        rgba[i * 4 + 2] = (-4..=4).map(|d| rows[wrap(i / N, d) * N + i % N]).max().unwrap();
    }
    // (and under it, the low sun's light worked out once for the whole patch — it never moves, nor do the hills — at 4 × 4
    // points a column: in red and green the height a point there must be over to see the sun past every hill (its
    // whole blocks, the rest), in blue how far under that the soft edge's dark begins and in alpha how tall that edge is
    // (sixteenths of a block) — what the scene marched toward the sun for at every pixel, read in one look)
    const S: usize = 4;
    const W: usize = N * S;
    let mut pic = vec![0u8; W * (N + W) * 4];
    for y in 0..N {
        pic[y * W * 4..][..N * 4].copy_from_slice(&rgba[y * N * 4..][..N * 4]);
    }
    let gr: Vec<f32> = rgba.chunks(4).map(|c| c[0] as f32).collect();
    let most = gr.iter().fold(0f32, |a, &b| a.max(b));
    let l = (0.58f32 * 0.58 + 0.3 * 0.3 + 0.76 * 0.76).sqrt();
    let (dx, dy, dz) = (-0.58 / l, 0.3 / l, 0.76 / l); // (the scene's SUN)
    let sun = |px: f32, pz: f32| -> [u8; 4] {
        let at = |x: i32, z: i32| gr[(z.rem_euclid(N as i32) * N as i32 + x.rem_euclid(N as i32)) as usize];
        let (mut cx, mut cz) = (px.floor() as i32, pz.floor() as i32);
        let (tx, tz) = (1. / dx.abs(), 1. / dz.abs());
        let mut nx = (px - cx as f32) * tx; // (the sun toward -x: the next column's edge that way)
        let mut nz = ((cz + 1) as f32 - pz) * tz;
        let (mut hard, mut y0, mut y1) = (at(cx, cz), f32::MIN, f32::MIN);
        loop {
            let t = if nx < nz { cx -= 1; nx += tx; nx - tx } else { cz += 1; nz += tz; nz - tz };
            let h = at(cx, cz) - dy * t; // (the ray, come into this column at t, over its ground from this height up)
            hard = hard.max(h);
            if t > 1. {
                y0 = y0.max(h);
                y1 = y1.max(h + t / 11.);
            }
            if most - dy * t <= y0 && most - (dy - 1. / 11.) * t <= y1 {
                break;
            }
        }
        let f = hard - hard.floor();
        [hard.floor() as u8, (f * 255.).round() as u8, ((hard - y0) * 16.).round().clamp(0., 255.) as u8, ((y1 - y0) * 16.).round().clamp(0., 255.) as u8]
    };
    std::thread::scope(|s| {
        let rows = pic[N * W * 4..].chunks_mut(W * 4 * 32);
        for (k, part) in rows.enumerate() {
            let sun = &sun;
            s.spawn(move || {
                for (j, row) in part.chunks_mut(W * 4).enumerate() {
                    let z = ((k * 32 + j) as f32 + 0.5) / S as f32;
                    for (i, px) in row.chunks_mut(4).enumerate() {
                        px.copy_from_slice(&sun((i as f32 + 0.5) / S as f32, z));
                    }
                }
            });
        }
    });
    Pic { id: 0xb10c_5000_0000_0003, w: W as u32, h: (N + W) as u32, rgba: pic }
}

/// Its timeline (the page's XP): a groove cut in dark slate, its rim lit gold along the top; the part played a run of
/// green blocks, each lit at its top and shaded at its foot (brighter and glowing on the kick); and the level — the
/// song's minutes so far — on a gold-rimmed slate block riding the played part's end.
pub(super) fn bar(o: &Bar) {
    let (w, px, kick) = (o.w, o.px, o.kick);
    let (h, y0) = (8., (o.mid + 4.).round());
    let rgb = |c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let (gold, slate) = (rgb(0xffd23f), rgb(0x0e0b09));
    o.rect(0., y0 + 3., w, h + 2., Color32::from_black_alpha(120));
    o.rect(0., y0 - 1., w, h + 2., slate);
    o.rect(0., y0 - 1., w, 1., Color32::from_rgba_unmultiplied(255, 210, 63, 90));
    o.rect(1., y0, w - 2., h, rgb(0x2a231d));
    o.rect(1., y0, w - 2., 2., Color32::from_black_alpha(110));
    if px > 1. {
        crate::timeline::halo(o.p, o.rc(1., y0, px - 1., h), 0., rgb(0x7ed321), 6. + kick * 10.);
        // (blocks as wide as the bar is tall and then some, a dark pixel between each)
        let cell = 12f32;
        let mut x = 1.;
        while x < px {
            let cw = (cell - 1.).min(px - x);
            o.rect(x, y0, cw, h, rgb(if kick > 0.5 { 0x9be83c } else { 0x6cbf1c }));
            o.rect(x, y0, cw, 2., Color32::from_white_alpha(80));
            o.rect(x, y0 + h - 2., cw, 2., Color32::from_black_alpha(70));
            o.rect(x, y0 + 2., cw.min(2.), 2., Color32::from_white_alpha(60));
            x += cell;
        }
    }
    let lvl = ((o.t / 60.).floor() as i64).to_string();
    let g = word(o.p, &lvl, "Press Start 2P", 10., 0., gold);
    let (bw, bh) = (g.size().x + 10., 16.);
    let bx = (px - bw * 0.5).clamp(0., (w - bw).max(0.));
    let by = y0 - bh - 5.;
    o.rect(bx + 2., by + 3., bw, bh, Color32::from_black_alpha(120));
    o.rect(bx, by, bw, bh, slate);
    o.rect(bx + 1., by + 1., bw - 2., bh - 2., rgb(0x3a3129));
    o.rect(bx + 1., by + 1., bw - 2., 1., gold);
    o.rect(bx + 1., by + bh - 2., bw - 2., 1., Color32::from_black_alpha(140));
    let at = o.at(bx + bw * 0.5, by + bh * 0.5) - g.size() * 0.5 + vec2(0., 1.);
    o.p.galley(at + vec2(1., 1.), word(o.p, &lvl, "Press Start 2P", 10., 0., Color32::BLACK), Color32::BLACK);
    o.p.galley(pos2(at.x, at.y), g, gold);
}

#[cfg(test)]
mod tests {
    // the world's heights: from 2 blocks to 32, the sea (under 9) and hills over 20 both in it, and seamless — a column
    // past the edge is the first again (its noise wraps)
    #[test]
    fn the_world_is_whole() {
        let m = super::height_map();
        let px = |x: usize, y: usize| &m.rgba[(y * m.w as usize + x) * 4..][..4];
        let hs: Vec<f32> = (0..256 * 256).map(|i| px(i % 256, i / 256)).map(|c| c[0] as f32 + c[1] as f32 / 255.).collect();
        let (lo, hi) = hs.iter().fold((f32::MAX, 0f32), |a, &h| (a.0.min(h), a.1.max(h)));
        assert!(lo >= 2. && hi <= 32., "{lo} … {hi}");
        assert!(hs.iter().any(|&h| h < 9.) && hs.iter().any(|&h| h > 20.), "{lo} … {hi}");
        let step = |a: f32, b: f32| (a - b).abs();
        assert!((0..256).all(|y| step(hs[y * 256], hs[y * 256 + 255]) < 1.5), "a seam where the patch repeats");
        // the highest top near each column: never under any of the 9 × 9 about it (round the patch's edges too)
        let (top, near) = (|x: usize, y: usize| px(x % 256, y % 256)[0].max(9), |x: usize, y: usize| px(x, y)[2]);
        for (x, y) in [(0, 0), (3, 250), (128, 77), (255, 255), (40, 4), (201, 130)] {
            let most = (0..9).flat_map(|i| (0..9).map(move |j| (i, j))).map(|(i, j)| top(x + 252 + i, y + 252 + j)).max().unwrap();
            assert_eq!(near(x, y), most, "at {x},{y}");
        }
        // the sun's light under it: a point must be at least on its own column's ground to see the sun, and of the 4 × 4
        // points a column both some in a hill's shadow and some lit
        let sun = |x: usize, y: usize| px(x, 256 + y)[0] as f32 + px(x, 256 + y)[1] as f32 / 255.;
        assert!((0..1024 * 1024).step_by(97).all(|i| sun(i % 1024, i / 1024) + 0.01 >= px(i % 1024 / 4, i / 1024 / 4)[0] as f32));
        let shaded = (0..1024 * 1024).filter(|i| sun(i % 1024, i / 1024) > px(i % 1024 / 4, i / 1024 / 4)[0] as f32 + 0.5).count();
        assert!(shaded > 1024 * 1024 / 20 && shaded < 1024 * 1024 * 3 / 4, "{shaded} in shadow");
    }

    // the scene's map: made on a thread of its own, there soon after it's first asked for, the same one ever after
    #[test]
    fn the_map_comes_once() {
        let at = std::time::Instant::now();
        let m = loop {
            if let Some(m) = super::map() {
                break m;
            }
            assert!(at.elapsed().as_secs() < 30, "never made");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(std::sync::Arc::ptr_eq(&m, &super::map().unwrap()));
        assert_eq!(m.rgba, super::height_map().rgba);
    }
}
