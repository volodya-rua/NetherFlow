// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Words turned round a ring (ui::ring: the play button's, a library tile's) as the page shows them: each letter's
// outline drawn at its own angle on the screen's pixels, as a browser draws turned letters — not egui's upright picture
// of it turned on the GPU, its pixels resampled (jagged and soft). One picture a ring, kept while it's still; while it
// turns, drawn again each frame (a few dozen letters, small) — on a phone drawn once and turned (spun).
use eframe::egui::{self, epaint::Galley, Color32, Pos2, Rect, TextureHandle, TextureOptions};
use skrifa::{outline::DrawSettings, prelude::*, MetadataProvider};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};
use vello_cpu::kurbo::{Affine, BezPath, Shape as _};

type Shape = Option<(BezPath, f32)>; // (a letter's outline, its baseline at 0, y up; the face's own nudge down, points)

#[derive(Default)]
struct Kept {
    rings: HashMap<u64, (u64, TextureHandle, u64)>, // (a ring's place: what its picture shows, the picture, the pass last shown)
    spun: HashMap<u64, (TextureHandle, f32, u64)>, // (spun's: its words, the picture, its side in points, the pass last shown)
    shapes: HashMap<(egui::FontFamily, char, u32, Vec<(u32, u32)>), Shape>,
    pass: u64,
    lights: Lights,
}

static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);

/// The graphics card gone (main.rs, forget): the pictures made for it.
#[cfg(target_os = "android")]
pub fn gone() {
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let _old = (std::mem::take(&mut k.rings), std::mem::take(&mut k.spun), std::mem::take(&mut k.lights));
}

/// The ring's letters, each laid out alone, with the point its middle goes to and its angle, drawn as one picture about
/// `c`; false (nothing drawn): a letter whose outline isn't to be had (egui's own way then).
pub fn ring(p: &egui::Painter, c: Pos2, letters: &[(Arc<Galley>, Pos2, f32)], col: Color32) -> bool {
    let ctx = p.ctx();
    let ppp = ctx.pixels_per_point();
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let pass = ctx.cumulative_pass_nr();
    if kept.pass != pass {
        kept.pass = pass;
        kept.rings.retain(|_, r| r.2 + 2 >= pass);
    }
    let reach = letters.iter().map(|(g, mid, _)| (*mid - c).length() + g.size().length() * 0.5).fold(0., f32::max) + 1.;
    let side = (2. * reach * ppp).ceil() as i32 + 2;
    let o = egui::vec2((c.x * ppp).floor() - (side / 2) as f32, (c.y * ppp).floor() - (side / 2) as f32);
    let mut what = std::collections::hash_map::DefaultHasher::new();
    let Some(paths) = paths(&mut kept, ctx, letters, ppp, |mid| mid.to_vec2() * ppp - o, &mut what) else { return false };
    let tf = ctx.global_style().visuals.text_options.color_transfer_function;
    format!("{tf:?}").hash(&mut what);
    let what = what.finish();
    let words: String = letters.iter().filter_map(|(g, ..)| g.rows.first()?.glyphs.first().map(|gl| gl.chr)).collect();
    let mut place = std::collections::hash_map::DefaultHasher::new();
    (words, (c.x * 0.25).round() as i32, (c.y * 0.25).round() as i32).hash(&mut place);
    let place = place.finish();
    let fresh = || {
        // (white, its coverage as the letters' own: the text's weight — fonts.rs, dwrite.rs)
        let mut img = drawn(side as u16, &paths);
        img.pixels.iter_mut().for_each(|px| *px = tf.to_atlas_color(*px));
        img
    };
    let tex = match kept.rings.get_mut(&place) {
        Some(r) if r.0 == what => {
            r.2 = pass;
            r.1.clone()
        }
        Some(r) => {
            r.1.set(fresh(), TextureOptions::LINEAR);
            (r.0, r.2) = (what, pass);
            r.1.clone()
        }
        None => {
            let t = ctx.load_texture("ring", fresh(), TextureOptions::LINEAR);
            kept.rings.insert(place, (what, t.clone(), pass));
            t
        }
    };
    let rect = Rect::from_min_size((o / ppp).to_pos2(), egui::vec2(side as f32, side as f32) / ppp);
    p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), col);
    true
}

// each letter's outline and where it goes, put in what the picture shows; None: one whose outline isn't to be had
fn paths(kept: &mut Kept, ctx: &egui::Context, letters: &[(Arc<Galley>, Pos2, f32)], ppp: f32, to: impl Fn(Pos2) -> egui::Vec2, what: &mut impl Hasher) -> Option<Vec<(BezPath, Affine)>> {
    let mut paths = Vec::new();
    for (g, mid, angle) in letters {
        let (Some(row), Some(sec)) = (g.rows.first(), g.job.sections.first()) else { continue };
        let Some(gl) = row.glyphs.first().filter(|gl| !gl.chr.is_whitespace()) else { continue };
        let f = &sec.format;
        let key = (f.font_id.family.clone(), gl.chr, f.font_id.size.to_bits(), axes(&f.coords));
        if !kept.shapes.contains_key(&key) {
            let s = shape(ctx, &f.font_id, &f.coords, gl.chr);
            kept.shapes.insert(key.clone(), s);
        }
        let (path, dy) = kept.shapes[&key].clone()?;
        // (where egui puts the letter: its galley's middle at `mid`, turned about it — epaint's TextShape)
        let base = row.pos.to_vec2() + gl.pos.to_vec2() - g.rect.center().to_vec2() + egui::vec2(0., dy);
        let at = to(*mid);
        let a = Affine::translate((at.x as f64, at.y as f64)) * Affine::scale(ppp as f64) * Affine::rotate(*angle as f64) * Affine::translate((base.x as f64, base.y as f64)) * Affine::FLIP_Y;
        key.hash(what);
        a.as_coeffs().map(|v| v.to_bits()).hash(what);
        paths.push((path, a));
    }
    Some(paths)
}

// a square picture of them, white, `s` pixels a side
fn drawn(s: u16, paths: &[(BezPath, Affine)]) -> egui::ColorImage {
    let mut cx = vello_cpu::RenderContext::new(s, s);
    cx.set_paint(vello_cpu::color::palette::css::WHITE);
    for (path, a) in paths {
        cx.set_transform(*a);
        cx.fill_path(path);
    }
    let mut pm = vello_cpu::Pixmap::new(s, s);
    cx.flush();
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    egui::ColorImage::from_rgba_premultiplied([s as usize, s as usize], pm.data_as_u8_slice())
}

/// ring() for a phone, whose processor has no time to draw the letters afresh at every frame's angle: the same outlines
/// drawn once, twice as fine as the screen, and that picture turned by `turn` on the graphics chip. Each of its pixels is
/// the mean of the two by two about it — a screen's pixel wide —, so a screen's pixel reads, wherever it lands, what the
/// letters cover of it: the same soft edge as drawn there. `key`: what the words look like; `letters`: them, unturned.
pub fn spun(p: &egui::Painter, c: Pos2, key: u64, letters: impl FnOnce() -> Vec<(Arc<Galley>, Pos2, f32)>, col: Color32, turn: f32) -> bool {
    let ctx = p.ctx();
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let pass = ctx.cumulative_pass_nr();
    let (tex, side) = match kept.spun.get_mut(&key) {
        Some(k) => {
            k.2 = pass;
            (k.0.id(), k.1)
        }
        None => {
            let letters = letters();
            let ppp = 2. * ctx.pixels_per_point();
            let reach = letters.iter().map(|(g, mid, _)| (*mid - c).length() + g.size().length() * 0.5).fold(0., f32::max) + 1.;
            let side = 2 * (reach * ppp).ceil() as usize + 4;
            // (half a pixel on: the mean below brings it back)
            let half = side as f32 * 0.5 + 0.5;
            let Some(paths) = paths(&mut kept, ctx, &letters, ppp, |mid| (mid - c) * ppp + egui::vec2(half, half), &mut std::collections::hash_map::DefaultHasher::new()) else { return false };
            let tf = ctx.global_style().visuals.text_options.color_transfer_function;
            let mut img = drawn(side as u16, &paths);
            for i in 0..img.pixels.len() {
                let at = |k: usize| img.pixels.get(k).map_or(0, |q| q.a() as u32);
                let a = ((at(i) + at(i + 1) + at(i + side) + at(i + side + 1) + 2) / 4) as u8;
                img.pixels[i] = tf.to_atlas_color(Color32::from_white_alpha(a));
            }
            let t = ctx.load_texture("ring", img, TextureOptions::LINEAR);
            let side = side as f32 / ppp;
            // (those not shown for a while let go: a list of them scrolled by comes back without a picture made again)
            kept.spun.retain(|_, k| k.2 + 600 >= pass);
            kept.spun.insert(key, (t.clone(), side, pass));
            (t.id(), side)
        }
    };
    let mut m = egui::Mesh::with_texture(tex);
    m.add_rect_with_uv(Rect::from_center_size(c, egui::vec2(side, side)), Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), col);
    m.rotate(egui::emath::Rot2::from_angle(turn), c);
    p.add(egui::Shape::mesh(m));
    true
}

// a face's variation, as a key
fn axes(c: &eframe::epaint::text::VariationCoords) -> Vec<(u32, u32)> {
    c.as_ref().iter().map(|(t, v)| (u32::from_be_bytes(t.to_be_bytes()), v.to_bits())).collect()
}

// The light round the letters of a lit pair (Neon's, Disco's…: fonts.rs's glow) — the page's drop-shadow(0 0 .1em), and the
// wide one round the word being sung, .4em: each letter's shape blurred once, small (a blur has nothing finer), all of them
// in one picture, and stretched to any size: soft along its strokes, one layer of drawing however wide (copies of the word
// round it: a hard edge, or dozens of layers).
const EM: f32 = 24.; // (pixels an em there; a wide one's a quarter of it)
const BLUR: f32 = 0.1 * EM; // (… and how far each is blurred: .1em, or .4)
const SIDE: usize = 512;
const ROW: usize = 48;

#[derive(Default)]
struct Lights {
    tex: Option<TextureHandle>,
    next: (usize, usize),
    at: HashMap<(egui::FontFamily, char, Vec<(u32, u32)>, bool), Option<(Rect, Rect)>>, // (where it goes about the letter's place on its baseline, ems; where it is in the picture)
}

impl Lights {
    fn cell(&mut self, ctx: &egui::Context, f: &egui::TextFormat, ch: char, wide: bool) -> Option<(Rect, Rect)> {
        let key = (f.font_id.family.clone(), ch, axes(&f.coords), wide);
        if let Some(c) = self.at.get(&key) {
            return *c;
        }
        let em = if wide { EM / 4. } else { EM };
        let made = shape(ctx, &egui::FontId::new(em, f.font_id.family.clone()), &f.coords, ch).filter(|s| !s.0.elements().is_empty()).map(|(path, dy)| {
            let (b, pad) = (path.bounding_box(), 3. * BLUR as f64);
            // (one too tall for its row, or too wide: smaller)
            let k = ((ROW - 2) as f64 / (b.height() + 2. * pad)).min((SIDE - 2) as f64 / (b.width() + 2. * pad)).min(1.);
            let [w, h] = [b.width(), b.height()].map(|x| ((x + 2. * pad) * k).ceil() as usize);
            let (n, s) = (w.max(h), BLUR * k as f32);
            let a = drawn(n as u16, &[(path, Affine::scale(k) * Affine::translate((pad - b.x0, pad + b.y1)) * Affine::FLIP_Y)]);
            let a = blur(&blur(&a.pixels.iter().map(|p| p.a() as f32).collect::<Vec<_>>(), n, s), n, s);
            let img = egui::ColorImage::new([w, h], (0..w * h).map(|i| Color32::from_white_alpha((a[i / w * n + i % w] + 0.5) as u8)).collect());
            if self.next.0 + w > SIDE {
                self.next = (0, self.next.1 + ROW);
            }
            if self.next.1 + ROW > SIDE {
                (self.tex, self.next) = (None, (0, 0)); // (full: begun anew)
                self.at.clear();
            }
            let (x, y) = self.next;
            self.next.0 += w + 1;
            self.tex.get_or_insert_with(|| ctx.load_texture("lights", egui::ColorImage::filled([SIDE; 2], Color32::TRANSPARENT), TextureOptions::LINEAR)).set_partial([x, y], img, TextureOptions::LINEAR);
            let (size, one) = (egui::vec2(w as f32, h as f32), SIDE as f32);
            (Rect::from_min_size(egui::pos2((b.x0 - pad) as f32 / em, (dy - (b.y1 + pad) as f32) / em), size / (em * k as f32)), Rect::from_min_size(egui::pos2(x as f32, y as f32) / one, size / one))
        });
        self.at.insert(key, made);
        made
    }
}

// `a` (n by n) blurred along its rows, `s` pixels of it, and laid on its side: twice, and it's blurred both ways
fn blur(a: &[f32], n: usize, s: f32) -> Vec<f32> {
    let r = (3. * s).ceil() as isize;
    let k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2. * s * s)).exp()).collect();
    let all: f32 = k.iter().sum();
    let at = |x: isize, y: usize| if x < 0 || x >= n as isize { 0. } else { a[y * n + x as usize] };
    (0..n * n).map(|i| (-r..=r).zip(&k).map(|(d, k)| at((i / n) as isize + d, i % n) * k).sum::<f32>() / all).collect()
}

/// That light of each of `g`'s letters — close, or `wide` —, put on `m` (a mesh with nothing else on it): its corners
/// through `at` (from the galley's own top left), coloured by `col` at their x in the galley.
pub fn light(ctx: &egui::Context, m: &mut egui::Mesh, g: &Galley, wide: bool, at: &dyn Fn(Pos2) -> Pos2, col: &dyn Fn(f32) -> Color32) {
    let Some(f) = g.job.sections.first().map(|s| &s.format) else { return };
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    for row in &g.rows {
        for gl in row.glyphs.iter().filter(|gl| !gl.uv_rect.is_nothing() && !gl.is_color) {
            let Some((r, uv)) = kept.lights.cell(ctx, f, gl.chr, wide) else { continue };
            let Some(tex) = kept.lights.tex.as_ref().map(|t| t.id()) else { continue };
            if m.is_empty() {
                m.texture_id = tex;
            } else if m.texture_id != tex {
                return; // (the picture begun anew half way: the rest of its light from the next frame)
            }
            let o = row.pos.to_vec2() + gl.pos.to_vec2();
            let k = m.vertices.len() as u32;
            for (p, uv) in [(r.left_top(), uv.left_top()), (r.right_top(), uv.right_top()), (r.left_bottom(), uv.left_bottom()), (r.right_bottom(), uv.right_bottom())] {
                let p = p * f.font_id.size + o;
                m.vertices.push(egui::epaint::Vertex { pos: at(p), uv, color: col(p.x) });
            }
            m.add_triangle(k, k + 1, k + 2);
            m.add_triangle(k + 2, k + 1, k + 3);
        }
    }
}

/// … on the painter at once, under what's drawn after it.
pub fn lit(p: &egui::Painter, g: &Galley, wide: bool, at: &dyn Fn(Pos2) -> Pos2, col: &dyn Fn(f32) -> Color32) {
    let mut m = egui::Mesh::default();
    light(p.ctx(), &mut m, g, wide, at, col);
    if !m.is_empty() {
        p.add(egui::Shape::mesh(m));
    }
}

/// A letter's outline as egui draws it: in the face egui takes it from (the family's first that has it), its size and
/// variation (the face's own, then the text's).
fn shape(ctx: &egui::Context, font: &egui::FontId, coords: &eframe::epaint::text::VariationCoords, ch: char) -> Shape {
    let name = ctx.fonts_mut(|f| f.characters(&font.family).get(&ch).and_then(|n| n.first().cloned()))?;
    let data = ctx.fonts(|f| f.definitions().font_data.get(&name).map(|d| (**d).clone()).or_else(|| f.discovered_fonts().iter().find(|i| i.name == name).map(|i| i.data.clone()))).or_else(|| crate::fonts::known(&name))?;
    let bytes: &[u8] = (*data.font).as_ref();
    let face = FontRef::from_index(bytes, data.index).ok()?;
    let id = face.charmap().map(ch)?;
    let size = font.size * data.tweak.scale;
    let at = face.axes().location(data.tweak.coords.as_ref().iter().chain(coords.as_ref()));
    let mut pen = Pen(BezPath::new());
    face.outline_glyphs().get(id)?.draw(DrawSettings::unhinted(Size::new(size), &at), &mut pen).ok()?;
    Some((pen.0, size * data.tweak.y_offset_factor + data.tweak.y_offset))
}

struct Pen(BezPath);

impl skrifa::outline::OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((x as f64, y as f64));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((x as f64, y as f64));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.quad_to((cx as f64, cy as f64), (x as f64, y as f64));
    }
    fn curve_to(&mut self, c0x: f32, c0y: f32, c1x: f32, c1y: f32, x: f32, y: f32) {
        self.0.curve_to((c0x as f64, c0y as f64), (c1x as f64, c1y as f64), (x as f64, y as f64));
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a lit font's light: a letter's four corners each, about it and past its edges; the blur soft, even and losing nothing
    #[test]
    fn a_letters_light_is_soft_and_round_it() {
        let mut a = vec![0f32; 21 * 21];
        a[10 * 21 + 10] = 255.;
        let b = blur(&blur(&a, 21, 2.4), 21, 2.4);
        assert!((b.iter().sum::<f32>() - 255.).abs() < 1. && (b[10 * 21 + 7] - b[7 * 21 + 10]).abs() < 1e-3 && b[10 * 21 + 10] > b[10 * 21 + 12] && b[10 * 21 + 12] > b[10 * 21 + 15]);
        let (ctx, mut m, mut at) = (egui::Context::default(), egui::Mesh::default(), Rect::NOTHING);
        let _ = ctx.run_ui(Default::default(), |ui| {
            let g = ui.painter().layout_no_wrap("Hi".into(), egui::FontId::proportional(40.), Color32::WHITE);
            light(ui.ctx(), &mut m, &g, false, &|q| q, &|_| Color32::RED);
            at = g.mesh_bounds;
        });
        let r = m.calc_bounds();
        assert_eq!((m.vertices.len(), m.indices.len()), (8, 12));
        assert!(r.contains_rect(at) && (at.left() - r.left() - 12.).abs() < 3. && (r.bottom() - at.bottom() - 12.).abs() < 3., "{r:?} round {at:?}");
        // (a lyrics face, given to egui by a provider: its letters too)
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let mut m = egui::Mesh::default();
        let _ = ctx.run_ui(Default::default(), |ui| {
            let f = egui::FontId::new(90., egui::FontFamily::Name("lyr 2 0 0".into()));
            let g = ui.painter().layout_no_wrap("river".into(), f, Color32::WHITE);
            light(ui.ctx(), &mut m, &g, false, &|q| q, &|_| Color32::RED);
            let close = m.calc_bounds();
            light(ui.ctx(), &mut m, &g, true, &|q| q, &|_| Color32::RED);
            assert!((close.left() - m.calc_bounds().left() - 81.).abs() < 6.); // (the wide one: .9em further)
        });
        assert_eq!(m.vertices.len(), 40);
    }
}
