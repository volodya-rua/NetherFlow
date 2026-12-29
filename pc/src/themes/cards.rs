// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The themes' cards on top of the mood menu (the page's skinCards and .skin-card): NetherFlow's own look and each
// theme, three to a row, each its own little picture — its colours, its pattern, its icon, its name in its own face;
// the one on ringed in the accent and glowing. A theme on: its note under them, in the moods' place.
use crate::icons::{Icon, P::*};
use crate::screen::Cx;
use crate::ui::{fade, rgb, txt, Fam};
use crate::{Act, App};
use eframe::egui::{self, epaint::RectShape, pos2, vec2, Color32, FontFamily, FontId, Galley, Painter, Pos2, Rect, Sense, Stroke, StrokeKind};
use std::sync::Arc;
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Point, Rect as KRect, RoundedRect, Shape as _, Stroke as KStroke};
use vello_cpu::peniko::{Extend, Gradient};

// (the page's SKIN_ICONS, 30 px in a 34 px box, stroke 1.7, round ends)
const fn i24(parts: &'static [crate::icons::P]) -> Icon {
    Icon { w: 24., h: 24., sw: 1.7, round: true, parts }
}
static STICKMAN: Icon = i24(&[FC(12., 4.8, 2.7), S("M12 7.5v7.2M12 14.7l-3.8 6.3M12 14.7l3.8 6.3M12 9.8L7.2 12.6M12 9.8l4.4-3.6")]);
static SPIDER: Icon = i24(&[S("M12 2v20M2 12h20M4.9 4.9l14.2 14.2M19.1 4.9 4.9 19.1"), S("m12 6.2 4.1 1.7 1.7 4.1-1.7 4.1-4.1 1.7-4.1-1.7L6.2 12l1.7-4.1z"), S("m12 9.4 1.8.8.8 1.8-.8 1.8-1.8.8-1.8-.8-.8-1.8.8-1.8z")]);
// (Blocks: a grass block, each face its own colour — an icon a face)
static B_TOP: Icon = i24(&[F("m12 3 8.5 4.6L12 12.2 3.5 7.6z")]);
static B_LEFT: Icon = i24(&[F("m3.5 7.6 8.5 4.6v9.3l-8.5-4.6z")]);
static B_RIGHT: Icon = i24(&[F("m20.5 7.6-8.5 4.6v9.3l8.5-4.6z")]);
static B_RIM: Icon = i24(&[F("m3.5 7.6 8.5 4.6 8.5-4.6v2.2L12 14.4 3.5 9.8z")]);
static TACTICAL: Icon = i24(&[S("M3.5 9V3.5H9M15 3.5h5.5V9M20.5 15v5.5H15M9 20.5H3.5V15"), F("m12 7.5 4.5 4.5-4.5 4.5L7.5 12z")]);
static OPS: Icon = i24(&[S("M12 2.5V9M12 15v6.5M2.5 12H9M15 12h6.5"), FC(12., 12., 1.3)]);
static REDLINE: Icon = i24(&[S("M3.5 17a8.5 8.5 0 1 1 17 0"), W("M17.2 9.6l1.2-1.2M12 5.5V4M6.8 9.6 5.6 8.4", 1.4), FC(12., 17., 1.5)]);
static NEEDLE: Icon = i24(&[W("m12 17 5.2-5", 2.)]);
// (Glass: a cut stone, the light through it in its colours)
static STONE: Icon = i24(&[S("M6.6 4h8.8l4.1 4.8-8.5 11L2.5 8.8z")]);
static CUTS: Icon = i24(&[W("M2.5 8.8h17M9.6 4 8.2 8.8 11 19.8l2.8-11L12.4 4", 1.)]);
static RAYS: [(Icon, u32); 3] = [(i24(&[W("m15.4 14.6 6 1.6", 1.3)]), 0xff5f7a), (i24(&[W("m14.9 15.4 5.4 3.4", 1.3)]), 0x8dffbf), (i24(&[W("m14.3 16.2 4.3 4.6", 1.3)]), 0x7fb2ff)];

/// The cards, in the page's order: NetherFlow's own look, then the themes.
const CARDS: [&str; 8] = ["NetherFlow", "Stickman", "Spider", "Blocks", "Tactical", "Ops", "Redline", super::GLASS];

// a card's name: its face (a family built in), italic, size, letter spacing (ems), in capitals, colour; its icon's colour
fn look(k: usize) -> (&'static str, bool, f32, f32, bool, u32, u32) {
    match k {
        0 => ("Instrument Serif", true, 16., 0., false, 0xf2efe8, 0xf2efe8),
        1 => ("Permanent Marker", false, 14., 0., false, 0x1d1b18, 0x1d1b18),
        2 => ("Sedgwick Ave Display", false, 18., 0., false, 0xffffff, 0xffffff),
        3 => ("Press Start 2P", false, 8., 0.06, false, 0xf2efe8, 0xf2efe8),
        4 => ("Anton", false, 17., 0.06, true, 0xece8e1, 0xff4655),
        5 => ("Black Ops One", false, 14., 0.04, true, 0xf0a830, 0x4cff4c),
        6 => ("Unbounded", false, 12., 0.02, true, 0xffffff, 0xffffff),
        _ => ("Cormorant Garamond", true, 19., 0.01, false, 0xf3f6ff, 0xf3f6ff),
    }
}

// (words in a face of their own, whatever theme is on)
fn word(p: &Painter, s: &str, face: &str, italic: bool, size: f32, ls: f32, col: Color32) -> Arc<Galley> {
    let fam = FontFamily::Name(format!("face:{}:{face}", italic as u8).into());
    let f = egui::TextFormat { font_id: FontId::new(size, fam), color: col, extra_letter_spacing: ls * size, ..Default::default() };
    p.ctx().fonts_mut(|x| x.layout_job(egui::text::LayoutJob::single_section(s.to_string(), f)))
}

// (a card's round corners: Blocks and Tactical square, Ops and Redline 4, the rest 12)
fn corner(k: usize) -> f32 {
    match k {
        3 | 4 => 0.,
        5 | 6 => 4.,
        _ => 12.,
    }
}

/// A card's picture behind its icon and name (its .sk-* background), w × h pixels at `s` pixels a point: drawn on the
/// processor once a size, as the page's CSS paints it (`square`: to its very corners). Premultiplied RGBA.
fn backdrop(k: usize, w: u16, h: u16, s: f64, square: bool) -> Vec<u8> {
    let (fw, fh) = (w as f64 / s, h as f64 / s); // (in the page's pixels)
    let col = |c: u32, a: f32| AlphaColor::<Srgb>::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, (a * 255.).round() as u8);
    let mut cx = vello_cpu::RenderContext::new(w, h);
    cx.set_transform(Affine::scale(s));
    let r = if square { 0. } else { corner(k) as f64 };
    let shape: BezPath = if k == 4 && !square {
        // (Tactical: two corners cut, top right and bottom left, 10 px)
        let mut b = BezPath::new();
        for (x, y) in [(0., 0.), (fw - 10., 0.), (fw, 10.), (fw, fh), (10., fh), (0., fh - 10.)] {
            if b.elements().is_empty() { b.move_to((x, y)) } else { b.line_to((x, y)) }
        }
        b.close_path();
        b
    } else {
        RoundedRect::new(0., 0., fw, fh, r).to_path(0.1)
    };
    cx.push_clip_layer(&shape);
    let all = KRect::new(0., 0., fw, fh);
    // (a CSS angle's gradient line across the box: from its start to its end)
    let line = |deg: f64| {
        let (sn, cs) = deg.to_radians().sin_cos();
        let half = (fw * sn.abs() + fh * cs.abs()) / 2.;
        let (c, d) = (Point::new(fw / 2., fh / 2.), (sn, -cs));
        ((c.x - d.0 * half, c.y - d.1 * half), (c.x + d.0 * half, c.y + d.1 * half))
    };
    let paint = |cx: &mut vello_cpu::RenderContext, g: Gradient| {
        cx.set_paint(g);
        cx.fill_rect(&all);
    };
    match k {
        0 => {
            cx.set_paint(col(0x120806, 1.));
            cx.fill_rect(&all);
            let r = ((0.7 * fw).powi(2) + (0.8 * fh).powi(2)).sqrt() as f32;
            paint(&mut cx, Gradient::new_radial((0.3 * fw, 0.2 * fh), r).with_stops([(0., col(0xff4a1c, 0.333)), (0.6, col(0xff4a1c, 0.))]));
        }
        1 => paint(&mut cx, Gradient::new_linear((0., 0.), (0., 10.)).with_extend(Extend::Repeat).with_stops([(0., col(0xf3efe4, 1.)), (0.9, col(0xf3efe4, 1.)), (0.9, col(0xb8c8e6, 1.)), (1., col(0xb8c8e6, 1.))])),
        2 => {
            paint(&mut cx, Gradient::new_linear((0., 0.), (0., fh)).with_stops([(0., col(0x170a2c, 1.)), (1., col(0x6b1460, 1.))]));
            // (the moon in its halo over a skyline of towers, as its scene)
            let (mx, my) = (0.7 * fw, 0.3 * fh);
            paint(&mut cx, Gradient::new_radial((mx, my), (0.45 * fh) as f32).with_stops([(0., col(0xc8d2ff, 0.35)), (1., col(0xc8d2ff, 0.))]));
            cx.set_paint(col(0xf4f0e6, 1.));
            cx.fill_path(&vello_cpu::kurbo::Circle::new((mx, my), 0.1 * fh).to_path(0.05));
            cx.set_paint(col(0x0b0614, 1.));
            let mut town = BezPath::new();
            let mut x = 0.;
            for i in 0..40 {
                let w = fw * (0.07 + 0.05 * ((i * 7 % 5) as f64 / 4.));
                town.extend(KRect::new(x, fh * (0.55 + 0.25 * ((i * 13 % 7) as f64 / 6.)), x + w - 1., fh).path_elements(0.1));
                x += w;
                if x > fw { break; }
            }
            cx.fill_path(&town);
        }
        3 => paint(&mut cx, Gradient::new_linear((0., 0.), (0., fh)).with_stops([(0., col(0xd9774f, 1.)), (0.7, col(0x6e4a6c, 1.)), (1., col(0x3d3a2a, 1.))])),
        4 => {
            let (a, b) = line(135.);
            paint(&mut cx, Gradient::new_linear(a, b).with_stops([(0., col(0x0f1923, 1.)), (0.6, col(0x0f1923, 1.)), (1., col(0x2a1a24, 1.))]));
        }
        5 => paint(&mut cx, Gradient::new_linear((0., 0.), (0., fh)).with_stops([(0., col(0x1b2733, 1.)), (1., col(0x4c3a2a, 1.))])),
        6 => {
            // (carbon: stripes at 45°, 2 px and 2 px; a red glow from below its right)
            let (d, p) = ((0.5f64).sqrt(), 4.);
            paint(&mut cx, Gradient::new_linear((0., fh), (d * p, fh - d * p)).with_extend(Extend::Repeat).with_stops([(0., col(0x17181c, 1.)), (0.5, col(0x17181c, 1.)), (0.5, col(0x0b0c0e, 1.)), (1., col(0x0b0c0e, 1.))]));
            let r = ((0.7 * fw).powi(2) + (1.2 * fh).powi(2)).sqrt() as f32;
            paint(&mut cx, Gradient::new_radial((0.7 * fw, 1.2 * fh), r).with_stops([(0., col(0xff1e2d, 0.4)), (0.6, col(0xff1e2d, 0.))]));
        }
        _ => {
            // (Glass, till its card is a real piece of it — theme_cards —, and where no graphics card draws: a band of
            // colours on near black, bent in a slab lying over it, its rim lit from the top left)
            let slab = RoundedRect::new(0.14 * fw, 0.12 * fh, 0.86 * fw, 0.88 * fh, 0.14 * fh).to_path(0.1);
            let band = |x: f64| Gradient::new_linear((x, 0.), (x + fw, fh)).with_stops([(0.2, col(0xff5f7a, 0.)), (0.38, col(0xff5f7a, 0.6)), (0.5, col(0x7fb2ff, 0.8)), (0.62, col(0x8dffbf, 0.6)), (0.8, col(0x8dffbf, 0.))]);
            for (x, lit) in [(0., 0.), (0.24 * fw, 0.07)] {
                if lit > 0. {
                    cx.push_clip_layer(&slab);
                }
                cx.set_paint(col(0x0a0c12, 1.));
                cx.fill_rect(&all);
                paint(&mut cx, band(x));
                cx.set_paint(col(0xffffff, lit));
                cx.fill_rect(&all);
            }
            cx.pop_layer();
            cx.set_stroke(KStroke::new(1.));
            cx.set_paint(Gradient::new_linear((0.14 * fw, 0.12 * fh), (0.86 * fw, 0.88 * fh)).with_stops([(0., col(0xffffff, 0.9)), (0.45, col(0xffffff, 0.15)), (1., col(0xffffff, 0.5))]));
            cx.stroke_path(&slab);
        }
    }
    cx.pop_layer();
    let mut pm = vello_cpu::Pixmap::new(w, h);
    cx.flush();
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    pm.data_as_u8_slice().to_vec()
}

impl App {
    // (the cards' rows: each as tall as its tallest card — its padding, its icon, its name, Redline's small word; a name's
    // line its own size, Blocks' 1.4 of it, as the page's line-heights: the letters may stand out of it, as there)
    fn card_rows(&self) -> Vec<f32> {
        let name_h = |k: usize| look(k).2 * if k == 3 { 1.4 } else { 1. } + if k == 6 { 7. + 8. - 3. } else { 0. };
        CARDS.chunks(3).enumerate().map(|(r, row)| (0..row.len()).map(|i| 12. + 34. + 7. + name_h(r * 3 + i) + 9.).fold(0., f32::max)).collect()
    }

    /// How tall the cards are, `w` wide, with the note of the theme on under them (the mood menu leaves them that room).
    pub fn theme_cards_h(&self, p: &Painter, w: f32) -> f32 {
        let rows = self.card_rows();
        // (the note a grid item of its own: the menu's 2 between them)
        2. + rows.iter().sum::<f32>() + 6. * (rows.len() - 1) as f32 + 10. + 1. + 4. + self.theme_note(p, w).map_or(0., |g| 2. + 4. + g.size().y + 8.)
    }

    // (the theme on: its note, as the page's .skin-note says it)
    fn theme_note(&self, p: &Painter, w: f32) -> Option<Arc<Galley>> {
        let s = self.theme()?;
        let th = crate::ui::Th { bg: rgb(s.bg), a: rgb(s.a), b: rgb(s.b), ink: super::look::panel_ink().unwrap_or(rgb(s.ink)) }; // (in the panel's own ink: look.rs)
        Some(txt(&format!("{}. NetherFlow, above, brings back the moods.", s.note), 10.5, Fam::Mono, th.ink(0.75)).ls(0.02).lh(16.8).wrap(w - 16.).galley(p))
    }

    /// The cards drawn from (x0, y), `w` wide, in the panel's `view`; a press picks one (as Settings › Theme does). Back:
    /// how tall they are.
    #[allow(clippy::too_many_arguments)]
    pub fn theme_cards(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>, pc: &Painter, view: Rect, x0: f32, y: f32, w: f32) -> f32 {
        let (ctx, th, ppp) = (c.ctx.clone(), c.th, c.ppp);
        let rows = self.card_rows();
        let cw = (w - 12.) / 3.;
        let on = self.theme_name();
        let mut ry = y + 2.;
        for (r, rh) in rows.iter().enumerate() {
            for i in 0..3 {
                let k = r * 3 + i;
                let Some(name) = CARDS.get(k) else { break };
                let b = Rect::from_min_size(pos2(x0 + i as f32 * (cw + 6.), ry), vec2(cw, *rh));
                let seen = b.intersect(view);
                if !seen.is_positive() {
                    continue;
                }
                let picked = *name == on;
                // (its words: the page's SKINS note — NetherFlow's, its moods), as the page's title over the card too
                let note = Self::theme_says(name);
                let hr = ui.interact(seen, egui::Id::unique(("skin-card", k)), Sense::click()).on_hover_text(note);
                crate::ui::keyring(ui, &hr, name);
                if hr.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let lift = crate::screen::css(&ctx, egui::Id::unique(("skin-card-h", k)), hr.hovered(), 0.2, (0.3, 1.6, 0.5, 1.)) * 2.; // (the page's .skin-card: 0.2 s on (.3, 1.6, .5, 1))
                let (at, b) = (b, b.translate(vec2(0., -lift)));
                let pc = &crate::ui::whole(pc, at, b); // (lifted: whole, never cut at the menu's top — ui.rs)
                let round = corner(k);
                if picked {
                    crate::ui::whole(pc, b, b.expand(9.)).add(RectShape::filled(b, round, fade(th.a, 0.35)).with_blur_width(18.)); // (its glow: whole over the list's top)
                }
                // its picture, made once a size
                let (pw, ph) = ((b.width() * ppp).round().max(1.) as u16, (b.height() * ppp).round().max(1.) as u16);
                let cards = &mut self.themes.cards;
                let tex = match cards.iter().position(|x| x.0 == k && x.1 == [pw, ph]) {
                    Some(j) => cards[j].2.id(),
                    None => {
                        cards.retain(|x| x.0 != k);
                        let img = egui::ColorImage::from_rgba_premultiplied([pw as usize, ph as usize], &backdrop(k, pw, ph, ppp as f64, false));
                        let t = ctx.load_texture("skin-card", img, egui::TextureOptions::LINEAR);
                        let id = t.id();
                        cards.push((k, [pw, ph], t));
                        id
                    }
                };
                pc.image(tex, Rect::from_min_size(crate::icons::snap(b.min, ppp), vec2(pw as f32, ph as f32) / ppp), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); // (each of its pixels on one of the screen's)
                let real = k == 7 && !self.still; // (Glass: a piece of it, over your own background)
                if real {
                    super::look::sample(pc, b, round, lift * 0.5);
                }
                let (stroke, width) = if picked { (th.a, 2.) } else { (Color32::from_white_alpha(26), 1.) };
                if real && !picked {
                    // (its own rim)
                } else if k != 4 {
                    pc.rect_stroke(b, round, Stroke::new(width, stroke), StrokeKind::Inside);
                } else {
                    let cut = [(0., 0.), (b.width() - 10., 0.), (b.width(), 10.), (b.width(), b.height()), (10., b.height()), (0., b.height() - 10.)].map(|(x, y)| b.min + vec2(x, y));
                    pc.add(egui::Shape::closed_line(cut.to_vec(), Stroke::new(width, stroke)));
                }
                // its icon, 30 px in a 34 px box 12 px from its top
                let (face, it, size, ls, up, ncol, _) = look(k);
                let ic = pos2(b.center().x, b.top() + 12. + 17.);
                self.card_icon(pc, k, ic, 1.);
                // its name, 7 px under it (Redline's small word under that)
                let shown = if up { name.to_uppercase() } else { name.to_string() };
                let ny = b.top() + 12. + 34. + 7.;
                let g = word(pc, &shown, face, it, size, ls, rgb(ncol));
                let at = pos2(b.center().x - g.size().x * 0.5, ny + (size * if k == 3 { 1.4 } else { 1. } - g.size().y) * 0.5);
                match k {
                    2 => pc.galley(at + vec2(2., 2.), word(pc, &shown, face, it, size, ls, Color32::BLACK), Color32::BLACK),
                    3 => pc.galley(at + vec2(1., 1.), word(pc, &shown, face, it, size, ls, rgb(0x3f3f3f)), rgb(0x3f3f3f)),
                    _ => {}
                }
                pc.galley(at, g.clone(), rgb(ncol));
                if k == 6 {
                    // (7 under the name's line, pulled 3 up: a line 8 high, the word in its middle)
                    let small = word(pc, "Extreme+", "Chakra Petch", false, 8., 0.14, rgb(0xff1e2d));
                    pc.galley(pos2(b.center().x - small.size().x * 0.5, ny + size + 4. + (8. - small.size().y) * 0.5), small, rgb(0xff1e2d));
                }
                if hr.clicked() {
                    acts.push(Act::Set("Theme", name.to_string()));
                }
            }
            ry += rh + 6.;
        }
        let line_y = ry - 6. + 10. + 0.5;
        if !self.glass() { // (its row right under them has its own: settings.rs)
            pc.hline(x0..=x0 + w, line_y, Stroke::new(1., fade(super::look::panel_ink().unwrap_or(th.ink), 0.14))); // (a light panel's own ink: look.rs)
        }
        let mut hgt = line_y + 0.5 + 4. - y;
        if let Some(g) = self.theme_note(pc, w) {
            pc.galley(pos2(x0 + 8., y + hgt + 2. + 4.), g.clone(), th.ink(0.75));
            hgt += 2. + 4. + g.size().y + 8.;
        }
        hgt
    }

    /// Card k's name laid out as the menu lays it out — its face opened before the menu first opens (smooth.rs: that frame
    /// was 20 ms with the cards' faces opened in it). False past the last card.
    pub fn theme_card_ahead(&self, p: &Painter, k: usize) -> bool {
        let Some(name) = CARDS.get(k) else { return false };
        let (face, it, size, ls, up, ncol, _) = look(k);
        word(p, &if up { name.to_uppercase() } else { name.to_string() }, face, it, size, ls, rgb(ncol));
        if k == 6 {
            word(p, "Extreme+", "Chakra Petch", false, 8., 0.14, rgb(0xff1e2d));
        }
        true
    }

    /// Card k's picture alone, to its very corners, `s` pixels a point (the mood menu as a page: spread/moods.rs).
    pub(crate) fn theme_picture(ctx: &egui::Context, k: usize, [w, h]: [u16; 2], s: f64) -> egui::TextureHandle {
        ctx.load_texture("skin-card", egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &backdrop(k, w, h, s, true)), egui::TextureOptions::LINEAR)
    }

    /// A card's icon, `s` times its size (Spider's with a red shadow, Blocks' a face a colour, Redline's needle red).
    pub(crate) fn card_icon(&mut self, p: &Painter, k: usize, c: Pos2, s: f32) {
        let (ic, col) = (&mut self.icons, rgb(look(k).6));
        match k {
            0 => ic.paint_logo(p, c - vec2(0., 3. * s), 34. * s), // (NetherFlow's own: the logo, in its own colours; up a little, its drips clear of the name)
            1 => ic.paint(p, &STICKMAN, c, 30. * s, col),
            2 => {
                ic.paint(p, &SPIDER, c + vec2(2., 2.) * s, 30. * s, rgb(0xff2d55));
                ic.paint(p, &SPIDER, c, 30. * s, col);
            }
            3 => {
                for (part, h) in [(&B_TOP, 0x74b83c), (&B_LEFT, 0x8a5a2c), (&B_RIGHT, 0x664020), (&B_RIM, 0x5c9a2c)] {
                    ic.paint(p, part, c, 30. * s, rgb(h));
                }
            }
            4 => ic.paint(p, &TACTICAL, c, 30. * s, col),
            5 => ic.paint(p, &OPS, c, 30. * s, col),
            6 => {
                ic.paint(p, &REDLINE, c, 30. * s, col);
                ic.paint(p, &NEEDLE, c, 30. * s, rgb(0xff1e2d));
            }
            _ => {
                ic.paint(p, &CUTS, c, 30. * s, fade(col, 0.55));
                ic.paint(p, &STONE, c, 30. * s, col);
                for (ray, h) in &RAYS {
                    ic.paint(p, ray, c, 30. * s, rgb(*h));
                }
            }
        }
    }
}

/// The cards' own state: their pictures (by card and size).
pub type Made = Vec<(usize, [u16; 2], egui::TextureHandle)>;

#[cfg(test)]
mod tests {
    // the cards, the mood page's and Settings' Theme go by one another's places: the same names, in the same order
    #[test]
    fn the_cards_are_the_themes() {
        assert_eq!(super::CARDS.as_slice(), crate::settings::theme_names());
        assert!(super::CARDS.iter().skip(1).all(|n| *n == super::super::GLASS || super::super::SKINS.iter().any(|s| s.name == *n)));
    }
}
