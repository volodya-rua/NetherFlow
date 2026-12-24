// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The race's pictures drawn here, as the page draws them on its canvases (race/race.js: nothing to download): the
// asphalt, the wet road's puddles, the ground close up, the map's colours under a circuit, the gantry's sign, and
// lettering (the circuit's caption). The same seeded random as the page's, so the same pictures. The small ones the page
// draws (kerbs, dashes, fence mesh, glows, smoke, shadows, the reflections' streaks) are worked out in the shader.
use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, Stroke};

/// A picture: w × h, RGBA, row 0 first.
pub struct Img {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// The page's seeded random (rnd: the same scenery every time).
pub struct Rnd(u64);
impl Rnd {
    pub fn new(seed: u64) -> Self {
        Rnd(seed)
    }
    pub fn next(&mut self) -> f64 {
        self.0 = self.0 * 16807 % 2147483647;
        self.0 as f64 / 2147483647.
    }
}

fn blend(px: &mut [u8], c: [f64; 3], a: f64) {
    for k in 0..3 {
        px[k] = (px[k] as f64 * (1. - a) + c[k] * a).round().clamp(0., 255.) as u8;
    }
}

fn rect(img: &mut Img, x: f64, y: f64, w: f64, h: f64, c: [f64; 3], a: f64) {
    let (x0, y0) = (x.round().max(0.) as u32, y.round().max(0.) as u32);
    let (x1, y1) = (((x + w).round() as u32).min(img.w), ((y + h).round() as u32).min(img.h));
    for yy in y0..y1 {
        for xx in x0..x1 {
            let i = ((yy * img.w + xx) * 4) as usize;
            blend(&mut img.rgba[i..i + 4], c, a);
        }
    }
}

/// Across the road (u: left edge to right edge) and 6 m along it; white lines at the edges (a colour).
pub fn asphalt(lines: bool) -> Img {
    let (w, h) = (512u32, 256u32);
    let mut r = Rnd::new(7);
    let mut img = Img { w, h, rgba: Vec::with_capacity((w * h * 4) as usize) };
    for _ in 0..w * h {
        let v = 34. + r.next() * 26. + if r.next() < 0.02 { 30. } else { 0. };
        let (a, b) = (v.round() as u8, (v + 2.).round() as u8);
        img.rgba.extend([a, a, b, 255]);
    }
    if lines {
        for x in [0.3, 0.62] {
            rect(&mut img, w as f64 * x, 0., w as f64 * 0.09, h as f64, [0.; 3], 0.18); // (rubber laid down on the racing lines)
        }
        let px = w as f64 / (super::track::HALF as f64 * 2.);
        rect(&mut img, px * 0.3, 0., px * 0.22, h as f64, [232.; 3], 1.);
        rect(&mut img, w as f64 - px * 0.52, 0., px * 0.22, h as f64, [232.; 3], 1.);
    }
    img
}

/// The wet road's roughness (green: puddles shine), 48 m along.
pub fn wet() -> Img {
    let (w, h) = (256u32, 256u32);
    let mut img = Img { w, h, rgba: [0, 150, 0, 255].repeat((w * h) as usize) };
    let mut r = Rnd::new(11);
    for _ in 0..40 {
        let (x, y, s) = (r.next() * w as f64, r.next() * h as f64, 10. + r.next() * 40.);
        for yy in (y - s).floor().max(0.) as u32..((y + s).ceil() as u32).min(h) {
            for xx in (x - s).floor().max(0.) as u32..((x + s).ceil() as u32).min(w) {
                let t = ((xx as f64 + 0.5 - x).hypot(yy as f64 + 0.5 - y) / s).min(1.);
                let i = ((yy * w + xx) * 4) as usize;
                blend(&mut img.rgba[i..i + 4], [0., 40. + 110. * t, 0.], 0.9 * (1. - t));
            }
        }
    }
    img
}

/// The ground close up: blades, stones, patches; repeating every 3 m (an amount, not a colour).
pub fn detail() -> Img {
    let (w, h) = (256u32, 256u32);
    let mut r = Rnd::new(23);
    let mut img = Img { w, h, rgba: Vec::with_capacity((w * h * 4) as usize) };
    for _ in 0..w * h {
        let v = (150. + (r.next() - 0.5) * 90.).round() as u8;
        img.rgba.extend([v, v, v, 255]);
    }
    for _ in 0..900 {
        let (x, y, l) = (r.next() * w as f64, r.next() * h as f64, 2. + r.next() * 7.);
        let (c, a) = if r.next() < 0.5 { ([40.; 3], 0.35) } else { ([255.; 3], 0.18) };
        let dx = (r.next() - 0.5) * 3.;
        let steps = l.ceil() as u32 * 2;
        let mut last = u32::MAX;
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            let (px, py) = ((x + dx * t).rem_euclid(w as f64) as u32, (y - l * t).rem_euclid(h as f64) as u32);
            let i = py * w + px;
            if i != last {
                blend(&mut img.rgba[(i * 4) as usize..(i * 4 + 4) as usize], c, a);
                last = i;
            }
        }
    }
    img
}

/// A circuit's map data as the race needs it (maps/<key>.json).
#[derive(Default)]
pub struct Map {
    pub grid: Option<Grid>,
    pub areas: Vec<(u8, Vec<f32>)>,
    pub buildings: Vec<(f32, Vec<f32>, u8)>,
    pub barriers: Vec<(u8, Vec<f32>)>,
    pub roads: Vec<(f32, Vec<f32>)>,
    pub trees: Vec<f32>,
}
pub struct Grid {
    pub x0: f32,
    pub z0: f32,
    pub step: f32,
    pub nx: usize,
    pub nz: usize,
    pub h: Vec<f32>, // (decimetres)
}

impl Map {
    pub fn parse(b: &[u8]) -> Map {
        let Ok(j) = serde_json::from_slice::<serde_json::Value>(b) else { return Map::default() };
        let f = |v: &serde_json::Value| v.as_f64().unwrap_or(0.) as f32;
        let list = |v: &serde_json::Value| v.as_array().map(|a| a.iter().map(f).collect::<Vec<f32>>()).unwrap_or_default();
        let rows = |k: &str| j[k].as_array().cloned().unwrap_or_default();
        Map {
            grid: j.get("grid").map(|g| Grid { x0: f(&g["x0"]), z0: f(&g["z0"]), step: f(&g["step"]), nx: g["nx"].as_u64().unwrap_or(2) as usize, nz: g["nz"].as_u64().unwrap_or(2) as usize, h: list(&g["h"]) }),
            areas: rows("areas").iter().map(|a| (a[0].as_u64().unwrap_or(0) as u8, list(&a[1]))).collect(),
            buildings: rows("buildings").iter().map(|b| (f(&b[0]), list(&b[1]), b[2].as_u64().unwrap_or(0) as u8)).collect(),
            barriers: rows("barriers").iter().map(|b| (b[0].as_u64().unwrap_or(0) as u8, list(&b[1]))).collect(),
            roads: rows("roads").iter().map(|r| (f(&r[0]), list(&r[1]))).collect(),
            trees: list(&j["trees"]),
        }
    }
}

// the ground's colours, by what OpenStreetMap says covers it, and its roads
const COVER: [u32; 8] = [0x33412a, 0x1c2717, 0x3a4a2c, 0x4b4831, 0x857d6e, 0x38383b, 0x0f1d29, 0x3b3732];

fn rgb(h: u32) -> vello_cpu::color::AlphaColor<vello_cpu::color::Srgb> {
    vello_cpu::color::AlphaColor::from_rgba8((h >> 16) as u8, (h >> 8) as u8, h as u8, 255)
}

/// The map's colours under a circuit (2048 × 2048, row 0 at z0): its areas, its roads, a grain over them.
pub fn cover(m: &Map, x0: f32, z0: f32, sx: f32, sz: f32) -> Img {
    let n = 2048u16;
    let mut cx = vello_cpu::RenderContext::new(n, n);
    cx.set_transform(Affine::scale_non_uniform(n as f64 / sx as f64, n as f64 / sz as f64) * Affine::translate((-x0 as f64, -z0 as f64)));
    let path = |p: &[f32], close: bool| {
        let mut b = BezPath::new();
        for (i, q) in p.chunks_exact(2).enumerate() {
            if i == 0 {
                b.move_to((q[0] as f64, q[1] as f64));
            } else {
                b.line_to((q[0] as f64, q[1] as f64));
            }
        }
        if close {
            b.close_path();
        }
        b
    };
    cx.set_paint(rgb(COVER[0]));
    cx.fill_rect(&vello_cpu::kurbo::Rect::new(x0 as f64 - 1., z0 as f64 - 1., (x0 + sx) as f64 + 1., (z0 + sz) as f64 + 1.));
    for (cls, p) in &m.areas {
        cx.set_paint(rgb(COVER[(*cls as usize).min(7)]));
        cx.fill_path(&path(p, true));
    }
    cx.set_paint(rgb(0x2b2b2f));
    for (w, p) in &m.roads {
        cx.set_stroke(Stroke::new(*w as f64).with_caps(Cap::Round).with_join(Join::Round));
        cx.stroke_path(&path(p, false));
    }
    let mut pm = vello_cpu::Pixmap::new(n, n);
    cx.flush();
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    let mut img = Img { w: n as u32, h: n as u32, rgba: pm.data_as_u8_slice().to_vec() };
    let mut r = Rnd::new(5); // (grain: no field one flat colour)
    for _ in 0..90000 {
        let (c, a) = if r.next() < 0.5 { ([0.; 3], 0.14) } else { ([255.; 3], 0.05) };
        let (x, y, w, h) = (r.next() * n as f64, r.next() * n as f64, 1. + r.next() * 3., 1. + r.next() * 3.);
        rect(&mut img, x, y, w, h, c, a);
    }
    img
}

/// Lettering in a face (TrueType or WOFF2 bytes): its outline at px pixels, letter-spaced, the baseline at y = 0, and
/// how wide it is (the face's ascent and descent too, for placing it).
pub fn words(face: &[u8], px: f32, s: &str, spacing: f32) -> Option<(BezPath, f64, f64, f64)> {
    use skrifa::instance::{LocationRef, Size};
    use skrifa::MetadataProvider;
    let owned;
    let data = if face.starts_with(b"wOF2") {
        owned = crate::fonts::woff2(face).ok()?;
        &owned[..]
    } else {
        face
    };
    let font = skrifa::FontRef::new(data).ok()?;
    let (size, loc) = (Size::new(px), LocationRef::default());
    let (map, outlines, gm, m) = (font.charmap(), font.outline_glyphs(), font.glyph_metrics(size, loc), font.metrics(size, loc));
    struct Pen(BezPath, f64);
    impl skrifa::outline::OutlinePen for Pen {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.move_to((x as f64 + self.1, -y as f64));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.line_to((x as f64 + self.1, -y as f64));
        }
        fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
            self.0.quad_to((a as f64 + self.1, -b as f64), (x as f64 + self.1, -y as f64));
        }
        fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
            self.0.curve_to((a as f64 + self.1, -b as f64), (c as f64 + self.1, -d as f64), (x as f64 + self.1, -y as f64));
        }
        fn close(&mut self) {
            self.0.close_path();
        }
    }
    let mut pen = Pen(BezPath::new(), 0.);
    for ch in s.chars() {
        let Some(g) = map.map(ch) else { continue };
        if let Some(o) = outlines.get(g) {
            let _ = o.draw((size, loc), &mut pen);
        }
        pen.1 += gm.advance_width(g).unwrap_or(0.) as f64 + spacing as f64;
    }
    let w = pen.1 - if s.is_empty() { 0. } else { spacing as f64 };
    Some((pen.0, w, m.ascent as f64, m.descent as f64))
}

/// Lettering alone on a clear picture (white, premultiplied): px high, letter-spaced; its baseline where the face's
/// ascent puts it, a pixel to spare round it.
pub fn lettering(face: &[u8], px: f32, s: &str, spacing: f32) -> Option<Img> {
    let (path, w, asc, desc) = words(face, px, s, spacing)?;
    let (iw, ih) = ((w.ceil() as u16).saturating_add(4).max(1), ((asc - desc).ceil() as u16).saturating_add(4).max(1));
    let mut cx = vello_cpu::RenderContext::new(iw, ih);
    cx.set_transform(Affine::translate((2., 2. + asc)));
    cx.set_paint(vello_cpu::color::palette::css::WHITE);
    cx.fill_path(&path);
    let mut pm = vello_cpu::Pixmap::new(iw, ih);
    cx.flush();
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    Some(Img { w: iw as u32, h: ih as u32, rgba: pm.data_as_u8_slice().to_vec() })
}

pub const UNBOUNDED: &[u8] = include_bytes!("../../assets/fonts/Unbounded-900-latin.woff2");
pub const CHAKRA: &[u8] = include_bytes!("../../assets/fonts/ChakraPetch-500-latin.woff2");

/// The gantry's sign (1024 × 80, a colour).
pub fn sign() -> Img {
    let (w, h) = (1024u16, 80u16);
    let mut cx = vello_cpu::RenderContext::new(w, h);
    cx.set_paint(rgb(0x07080a));
    cx.fill_rect(&vello_cpu::kurbo::Rect::new(0., 0., w as f64, h as f64));
    cx.set_paint(rgb(0xff1e2d));
    cx.fill_rect(&vello_cpu::kurbo::Rect::new(0., 0., w as f64, 6.));
    cx.fill_rect(&vello_cpu::kurbo::Rect::new(0., h as f64 - 6., w as f64, h as f64));
    if let Some((path, tw, asc, desc)) = words(UNBOUNDED, 46., "NETHERFLOW  |  REDLINE", 0.) {
        cx.set_paint(rgb(0xf5f6f7));
        cx.set_transform(Affine::translate((w as f64 / 2. - tw / 2., h as f64 / 2. + 2. + (asc + desc) / 2.))); // (centred; the middle of the em box on the middle, as the page's textBaseline)
        cx.fill_path(&path);
    }
    let mut pm = vello_cpu::Pixmap::new(w, h);
    cx.flush();
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    Img { w: w as u32, h: h as u32, rgba: pm.data_as_u8_slice().to_vec() }
}

/// A picture's mipmaps, each half the last (a box filter), down to 1 × 1: for sharp-but-calm textures far off. `srgb`:
/// averaged as light, not as numbers.
pub fn mips(img: &Img, srgb: bool) -> Vec<Img> {
    let lin = |v: u8| if srgb { (v as f32 / 255.).powf(2.2) } else { v as f32 / 255. };
    let enc = |v: f32| (if srgb { v.max(0.).powf(1. / 2.2) } else { v } * 255.).round().clamp(0., 255.) as u8;
    let mut out = vec![Img { w: img.w, h: img.h, rgba: img.rgba.clone() }];
    while out.last().is_some_and(|m| m.w > 1 || m.h > 1) {
        let m = out.last().unwrap();
        let (w, h) = ((m.w / 2).max(1), (m.h / 2).max(1));
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let mut s = [0f32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((x * 2 + dx).min(m.w - 1), (y * 2 + dy).min(m.h - 1));
                    let i = ((sy * m.w + sx) * 4) as usize;
                    for k in 0..4 {
                        s[k] += if k < 3 { lin(m.rgba[i + k]) } else { m.rgba[i + k] as f32 / 255. };
                    }
                }
                rgba.extend([enc(s[0] / 4.), enc(s[1] / 4.), enc(s[2] / 4.), (s[3] / 4. * 255.).round() as u8]);
            }
        }
        out.push(Img { w, h, rgba });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seeded_random_is_the_pages() {
        let mut r = Rnd::new(7);
        let a = r.next();
        assert!((a - 117649. / 2147483647.).abs() < 1e-15); // (7 · 16807)
        let b = r.next();
        assert!((b - (117649u64 * 16807 % 2147483647) as f64 / 2147483647.).abs() < 1e-15);
    }

    #[test]
    fn the_sign_is_lettered() {
        let s = sign();
        let lit = s.rgba.chunks_exact(4).filter(|p| p[0] > 200 && p[1] > 200).count();
        assert!(lit > 3000, "{lit} light pixels: the words weren't drawn");
        assert_eq!(&s.rgba[0..3], &[0xff, 0x1e, 0x2d]); // (the red bar along the top)
    }
}
