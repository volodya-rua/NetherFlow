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
use vello_cpu::kurbo::{Affine, BezPath};

type Shape = Option<(BezPath, f32)>; // (a letter's outline, its baseline at 0, y up; the face's own nudge down, points)

#[derive(Default)]
struct Kept {
    rings: HashMap<u64, (u64, TextureHandle, u64)>, // (a ring's place: what its picture shows, the picture, the pass last shown)
    spun: HashMap<u64, (TextureHandle, f32, u64)>, // (spun's: its words, the picture, its side in points, the pass last shown)
    shapes: HashMap<(egui::FontFamily, char, u32, Vec<(u32, u32)>), Shape>,
    pass: u64,
}

static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);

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
        let key = (f.font_id.family.clone(), gl.chr, f.font_id.size.to_bits(), f.coords.as_ref().iter().map(|(t, v)| (u32::from_be_bytes(t.to_be_bytes()), v.to_bits())).collect::<Vec<_>>());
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

/// A letter's outline as egui draws it: in the face egui takes it from (the family's first that has it), its size and
/// variation (the face's own, then the text's).
fn shape(ctx: &egui::Context, font: &egui::FontId, coords: &eframe::epaint::text::VariationCoords, ch: char) -> Shape {
    let name = ctx.fonts_mut(|f| f.characters(&font.family).get(&ch).and_then(|n| n.first().cloned()))?;
    let data = ctx.fonts(|f| f.definitions().font_data.get(&name).map(|d| (**d).clone()).or_else(|| f.discovered_fonts().iter().find(|i| i.name == name).map(|i| i.data.clone())))?;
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
