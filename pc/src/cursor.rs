// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The cursor and the lyrics leaning to the mouse, as the page has them.
// The cursor (index.html's setCursors and its html cursor rule; Settings › Cursor, kept as netherflow.cursor): a sharp
// notched arrow, its fill running from the mood's first colour to its second, a white edge and a soft glow of the first
// round it; over anything to press, white at its tip and glowing brighter; an I-beam in text. "System": the computer's
// own. The system draws it, as it draws the page's (so it never lags, and isn't cut at the window's edge), from pictures
// made here at the screen's sharpness; at the window's edges (resizing), outside the window and while the controls are
// hidden, it's the system's own again, or none.
// The lyrics (the stage's .deck): turned toward the pointer, 3° at most each way, seen in the stage's perspective, eased
// over .4 s; only while NetherFlow is in front, and never where the computer asks for less motion.
use crate::App;
use eframe::egui::epaint::{ClippedShape, Primitive, Tessellator};
use eframe::egui::{self, emath::TSTransform, layers::ShapeIdx, pos2, vec2, Color32, CursorIcon, LayerId, Pos2, Rect, Shape};
use std::sync::Arc;
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, Shape as _, Stroke};

/// The page's two arrows' outline (a 24 px drawing; its tip, where it clicks, at 3.6, 2.6) and its I-beam (12, 12).
const TIP: &str = "M3.6 2.6 19.8 10.3c.8.4.7 1.2-.1 1.4l-6.6 1.9-2.3 6.6c-.3.8-1.1.8-1.4 0z";
const BEAM: &str = "M9 4.6h6M9 19.4h6M12 4.6v14.8";
const HOT: [[f32; 2]; 3] = [[3.6, 2.6], [3.6, 2.6], [12., 12.]];
const KINDS: [&str; 3] = ["arrow", "hand", "text"];

/// What it remembers while the app runs: App.cursor.
#[derive(Default)]
pub struct State {
    pics: [Option<Pic>; 3], // (each of the three, as last made: made again when the mood or the screen's sharpness changes)
    lean: Lean,
    decks: Vec<(LayerId, usize, usize, Rect, Rect)>, // (the lyrics drawn this frame: their shapes, the stage they're on, its clip)
    turned: usize,                             // (how many were turned, last frame: for the log)
    shown: String,                             // (what the system was given, last frame: for the log)
    said: usize,                               // (the tests' presses already logged)
}

struct Pic {
    key: (usize, u32, u32, u16),
    img: egui::CustomCursorImage,
    tex: Option<egui::TextureHandle>, // (off screen, the tests' pictures: the same picture drawn into the frame too)
}

/// The lean, as the page's transition runs it: from where it was to where it's aimed, over .4 s, eased out — aimed
/// afresh from wherever it is now each time the pointer moves. Degrees: [rotateY, rotateX].
#[derive(Default, Clone, Copy)]
struct Lean {
    from: [f32; 2],
    to: [f32; 2],
    at: f64,
}

impl Lean {
    fn now(&self, t: f64) -> [f32; 2] {
        let e = ease_out(((t - self.at) / 0.4) as f32);
        [0, 1].map(|i| self.from[i] * (1. - e) + self.to[i] * e)
    }
    fn aim(&mut self, to: [f32; 2], t: f64) {
        if to != self.to {
            (self.from, self.to, self.at) = (self.now(t), to, t);
        }
    }
}

// CSS's ease-out, cubic-bezier(0, 0, .58, 1): where along the curve x is (found by halving), then its y
fn ease_out(x: f32) -> f32 {
    let b = |s: f32, p1: f32, p2: f32| 3. * (1. - s) * (1. - s) * s * p1 + 3. * (1. - s) * s * s * p2 + s * s * s;
    if !(x > 0. && x < 1.) {
        return if x > 0. { 1. } else { 0. };
    }
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..20 {
        let m = (lo + hi) / 2.;
        if b(m, 0., 0.58) < x {
            lo = m;
        } else {
            hi = m;
        }
    }
    b((lo + hi) / 2., 0., 1.)
}

/// Where the pointer is across the window aims the lyrics (the page's --mx and --my: -.5….5, to three places): 6° a
/// whole width, turning toward it.
fn aim(at: Pos2, win: Rect) -> [f32; 2] {
    let k = |v: f32| (v * 1000.).round() / 1000.;
    [k(at.x / win.width() - 0.5) * 6., k(at.y / win.height() - 0.5) * -6.]
}

/// A point of the lyrics turned as the page turns them: rotateY(ry) rotateX(rx) about the deck's middle `o`, seen
/// through the stage's perspective (1400 px, from its middle `po`).
fn turned(p: Pos2, o: Pos2, po: Pos2, [ry, rx]: [f32; 2]) -> Pos2 {
    let (sy, cy) = ry.to_radians().sin_cos();
    let (sx, cx) = rx.to_radians().sin_cos();
    let (x, y) = (p.x - o.x, p.y - o.y);
    let (y1, z1) = (y * cx, y * sx);
    let (x2, z2) = (x * cy + z1 * sy, -x * sy + z1 * cy);
    let k = 1400. / (1400. - z2);
    pos2(po.x + (o.x + x2 - po.x) * k, po.y + (o.y + y1 - po.y) * k)
}

/// Which of the page's cursors the system draws, for what's under the pointer (egui's icon for it: a button's hand,
/// a text box's I-beam; the window's edges' arrows and none while the controls are hidden stay as they are).
fn which(icon: CursorIcon, glow: bool) -> Option<usize> {
    match icon {
        _ if !glow => None,
        CursorIcon::Default => Some(0),
        CursorIcon::PointingHand => Some(1),
        CursorIcon::Text => Some(2),
        _ => None,
    }
}

/// The computer asks for no animations (Windows: Accessibility › Visual effects › Animation effects off — what the
/// page's prefers-reduced-motion reads): asked once, as the page reads it once. (Also the backdrop's grain-still:
/// screen.rs, edges/pictures.rs.) The tests' --less-motion asks it as if the setting were off: a test never changes it.
pub(crate) fn motion() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        if cfg!(test) {
            return true; // (unit tests never read this PC's own setting)
        }
        if std::env::args().any(|a| a == "--less-motion") {
            return false;
        }
        #[cfg(windows)]
        {
            use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
            let mut on = 1i32;
            unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut i32 as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.is_err() || on != 0
        }
        // ponytail: Linux's own setting (GNOME's enable-animations) isn't read: motion on there
        #[cfg(not(windows))]
        true
    })
}

/// A transition's length — none with less motion asked for (the page's prefers-reduced-motion: transition: none): a
/// millionth of a second, so a part divided by it is never 0 / 0.
pub(crate) fn secs(s: f32) -> f32 {
    if motion() { s } else { 1e-6 }
}

/// One of the page's cursors (0 the arrow, 1 over something to press, 2 the I-beam) in the mood's two colours, drawn
/// px × px as the page's SVG draws it (`hit`: its fill from white, its edge a little wider, its glow wider and whole).
/// Premultiplied RGBA.
fn picture(kind: usize, a: u32, b: u32, px: u16) -> Vec<u8> {
    let k = px as f64 / 24.;
    let col = |h: u32| AlphaColor::<Srgb>::from_rgba8((h >> 16) as u8, (h >> 8) as u8, h as u8, 255);
    let render = |n: u16, draw: &dyn Fn(&mut vello_cpu::RenderContext)| {
        let mut cx = vello_cpu::RenderContext::new(n, n);
        draw(&mut cx);
        let mut pm = vello_cpu::Pixmap::new(n, n);
        cx.flush();
        cx.render(&mut pm, &mut vello_cpu::Resources::new());
        pm.data_as_u8_slice().to_vec()
    };
    if kind == 2 {
        // the I-beam: dark, and light inside it, round at its ends
        let beam = BezPath::from_svg(BEAM).unwrap_or_default();
        return render(px, &|cx| {
            cx.set_transform(Affine::scale(k));
            for (w, c) in [(3.2, 0x0d0a0c), (1.4, 0xf6ede4)] {
                cx.set_stroke(Stroke::new(w).with_caps(Cap::Round));
                cx.set_paint(col(c));
                cx.stroke_path(&beam);
            }
        });
    }
    let hit = kind == 1;
    let tip = BezPath::from_svg(TIP).unwrap_or_default();
    // its glow: the arrow in the first colour, blurred (σ 1.1, 1.6 over something to press), at 80 % (all of it there) —
    // blurred with room round it, as the filter's own region has, then cut to the picture as the SVG cuts it
    let sigma = if hit { 1.6 } else { 1.1 } * k as f32;
    let pad = (3. * sigma).ceil() as u16 + 1;
    let n = px + 2 * pad;
    let shape = render(n, &|cx| {
        cx.set_transform(Affine::translate((pad as f64, pad as f64)) * Affine::scale(k));
        cx.set_paint(col(0xffffff));
        cx.fill_path(&tip);
    });
    let glow = blur(&shape.iter().skip(3).step_by(4).map(|&v| v as f32 / 255.).collect::<Vec<_>>(), n as usize, sigma);
    // the arrow: filled from the first colour (white over something to press) to the second, top left to bottom right
    // across its own box, edged in white
    let bb = tip.bounding_box();
    let arrow = render(px, &|cx| {
        cx.set_transform(Affine::scale(k));
        cx.set_paint(vello_cpu::peniko::Gradient::new_linear((0.1, 0.), (0.7, 1.)).with_stops([(0., col(if hit { 0xffffff } else { a })), (1., col(b))]));
        cx.set_paint_transform(Affine::new([bb.width(), 0., 0., bb.height(), bb.x0, bb.y0]));
        cx.fill_path(&tip);
        cx.set_paint_transform(Affine::IDENTITY);
        cx.set_paint(col(0xffffff));
        cx.set_stroke(Stroke::new(if hit { 1.25 } else { 1. }).with_join(Join::Round));
        cx.stroke_path(&tip);
    });
    // the arrow over its glow
    let (op, g) = (if hit { 1. } else { 0.8 }, [(a >> 16) as u8 as f32, (a >> 8) as u8 as f32, a as u8 as f32, 255.]);
    let mut out = arrow;
    for y in 0..px as usize {
        for x in 0..px as usize {
            let ga = op * glow[(y + pad as usize) * n as usize + x + pad as usize];
            let i = (y * px as usize + x) * 4;
            let rest = 1. - out[i + 3] as f32 / 255.;
            for c in 0..4 {
                out[i + c] = (out[i + c] as f32 + g[c] * ga * rest).round().min(255.) as u8;
            }
        }
    }
    out
}

// a square picture's coverage (n × n, 0…1) blurred as the page's feGaussianBlur blurs it: σ in pixels, nothing beyond
// its edges
fn blur(v: &[f32], n: usize, sigma: f32) -> Vec<f32> {
    let r = (3. * sigma).ceil() as isize;
    let w: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2. * sigma * sigma)).exp()).collect();
    let sum: f32 = w.iter().sum();
    let once = |from: &[f32], across: bool| -> Vec<f32> {
        (0..n * n)
            .map(|i| {
                let (x, y) = ((i % n) as isize, (i / n) as isize);
                (-r..=r)
                    .filter_map(|d| {
                        let (sx, sy) = if across { (x + d, y) } else { (x, y + d) };
                        (sx >= 0 && sy >= 0 && sx < n as isize && sy < n as isize).then(|| w[(d + r) as usize] * from[sy as usize * n + sx as usize])
                    })
                    .sum::<f32>()
                    / sum
            })
            .collect()
    };
    once(&once(v, true), false)
}

/// The page's .range: the hand over a slider (the timeline, the volume), and while it's held.
pub fn hand(r: &egui::Response) {
    if r.hovered() || r.dragged() {
        r.ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
}

impl App {
    /// Settings › Cursor as kept: "System" (the computer's own pointer), else Glow.
    pub fn cursor_pref(&self) -> &'static str {
        if self.store.get("netherflow.cursor") == "System" { "System" } else { "Glow" }
    }

    /// Its row pressed: kept as the page keeps it ("System", or nothing for Glow).
    pub fn cursor_set(&mut self, v: &str) {
        self.store.set("netherflow.cursor", if v == "System" { "System" } else { "" });
    }

    /// The lyrics leaning to the mouse: what's drawn from here on is turned (pass it to lean, once the lyrics are drawn).
    pub fn lean_from(&self, p: &egui::Painter) -> usize {
        p.ctx().graphics(|g| g.get(p.layer_id()).map_or(0, |l| l.next_idx().0))
    }

    /// What was drawn since `from` turned toward the pointer, as the lyrics' deck on a stage `room` (the frame's end
    /// does it: cursor_frame).
    pub fn lean(&mut self, p: &egui::Painter, from: usize, room: Rect) {
        let to = self.lean_from(p);
        if to > from {
            self.cursor.decks.push((p.layer_id(), from, to, room, p.clip_rect()));
        }
    }

    /// Every frame, once everything is drawn (main.rs): the lyrics drawn turned toward the pointer; the cursor for what's
    /// under it handed to the system.
    pub fn cursor_frame(&mut self, ctx: &egui::Context) {
        // the pointer moved over the window, NetherFlow in front: the lyrics aimed afresh
        let (moved, focused, win) = ctx.input(|i| (i.events.iter().rev().find_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None }), i.focused, i.content_rect()));
        if let (Some(at), true, true) = (moved, focused, motion()) {
            self.cursor.lean.aim(aim(at, win), self.t);
        }
        let ang = self.cursor.lean.now(self.t);
        let decks = std::mem::take(&mut self.cursor.decks);
        self.cursor.turned = 0;
        if ang[0].abs() + ang[1].abs() > 1e-3 {
            for (layer, from, to, room, clip) in decks {
                self.cursor.turned += turn(ctx, layer, from, to, room, clip, ang);
            }
        }

        // the cursor: one of the page's three while it's Glow, for what's under the pointer (the system's own otherwise)
        let icon = ctx.output(|o| o.cursor_icon);
        let at = ctx.input(|i| i.pointer.hover_pos());
        let glow = self.cursor_pref() == "Glow";
        let kind = which(icon, glow);
        let shown = match (kind, at) {
            (_, None) => "-".to_string(),
            (Some(k), Some(at)) => {
                let m = self.mood_now();
                let ppp = ctx.pixels_per_point();
                let px = (24. * ctx.native_pixels_per_point().unwrap_or(ppp)).round().clamp(16., 128.) as u16;
                let key = (k, m.a, m.b, px);
                let pic = self.cursor.pics[k].take().filter(|p| p.key == key).unwrap_or_else(|| {
                    let (pm, hot24) = crate::themes::cursor(k, px).unwrap_or_else(|| (picture(k, m.a, m.b, px), HOT[k])); // (a theme's own: themes.rs; its colours are in the key)
                    // (the system takes it straight, not premultiplied)
                    let straight: Vec<u8> = pm.chunks(4).flat_map(|c| [0, 1, 2].map(|j| if c[3] == 0 { 0 } else { ((c[j] as u32 * 255 + c[3] as u32 / 2) / c[3] as u32).min(255) as u8 }).into_iter().chain([c[3]])).collect();
                    let hot = hot24.map(|v| (v * px as f32 / 24.).round() as u16);
                    let tex = self.o.offscreen.then(|| ctx.load_texture("cursor", egui::ColorImage::from_rgba_premultiplied([px as usize; 2], &pm), egui::TextureOptions::LINEAR));
                    Pic { key, img: egui::CustomCursorImage { rgba: Arc::from(straight), size: [px; 2], hotspot: hot }, tex }
                });
                ctx.set_cursor_image(Some(pic.img.clone()));
                // (a test's window is off screen, where nothing the system draws is seen: its pictures get it drawn in)
                if let Some(tex) = &pic.tex {
                    let [hx, hy] = pic.img.hotspot.map(|v| v as f32);
                    let min = pos2(((at.x * ppp).round() - hx) / ppp, ((at.y * ppp).round() - hy) / ppp);
                    ctx.debug_painter().image(tex.id(), Rect::from_min_size(min, vec2(px as f32, px as f32) / ppp), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
                }
                let s = format!("{} | at {:.0},{:.0} | {px} px, tip {},{}", KINDS[k], at.x, at.y, pic.img.hotspot[0], pic.img.hotspot[1]);
                self.cursor.pics[k] = Some(pic);
                s
            }
            (None, Some(at)) => format!("system {icon:?} | at {:.0},{:.0}", at.x, at.y),
        };
        if kind.is_none() || at.is_none() {
            ctx.set_cursor_image(None); // (it stays from frame to frame till it's taken away)
        }
        self.cursor.shown = shown;

        // (the tests: what it is after each press)
        if self.cursor.said != self.did {
            self.cursor.said = self.did;
            let l = self.cursor.lean;
            self.note(format!("   cursor {} | {} | lean {:.2} {:.2} to {:.2} {:.2} | turned {} | motion {}", self.cursor_pref(), self.cursor.shown, ang[0], ang[1], l.to[0], l.to[1], self.cursor.turned, motion()));
        }
    }
}

/// The shapes `from`..`to` of a layer turned (`ang`: degrees, [rotateY, rotateX]) as the lyrics' deck on a stage `room`:
/// each made into its triangles and those moved — and a shape's own clip (a word being sung is lit in bands) moved with
/// it, as it's seen at the shape's middle; the stage's own clip (`base`) stays, as the page's stage isn't turned. How
/// many were turned, back.
fn turn(ctx: &egui::Context, layer: LayerId, from: usize, to: usize, room: Rect, base: Rect, ang: [f32; 2]) -> usize {
    // (the deck: as wide as the stage, 1500 at most, from its left, in its middle; the perspective from the stage's middle)
    let o = pos2(room.left() + room.width().min(1500.) * 0.5, room.center().y);
    let f = |p: Pos2| turned(p, o, room.center(), ang);
    let mut tess = Tessellator::new(ctx.pixels_per_point(), ctx.options(|o| o.tessellation_options), ctx.fonts(|f| f.font_image_size()), vec![]);
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        let to = to.min(list.next_idx().0);
        for i in from..to {
            list.mutate_shape(ShapeIdx(i), |cs| {
                let shape = std::mem::replace(&mut cs.shape, Shape::Noop);
                let mid = Some(shape.visual_bounding_rect()).filter(|r| r.is_finite()).map_or(o, |r| r.center());
                let mut out = Vec::new();
                tess.tessellate_clipped_shape(ClippedShape { clip_rect: cs.clip_rect, shape, transform_after_tessellation: cs.transform_after_tessellation }, &mut out);
                cs.shape = Shape::Vec(
                    out.into_iter()
                        .map(|cp| match cp.primitive {
                            Primitive::Mesh(mut m) => {
                                m.vertices.iter_mut().for_each(|v| v.pos = f(v.pos));
                                Shape::mesh(m)
                            }
                            Primitive::Callback(cb) => Shape::Callback(cb),
                        })
                        .collect(),
                );
                cs.transform_after_tessellation = TSTransform::IDENTITY;
                // (a side of the shape's own clip moves as the deck does where the shape is; the stage's stay)
                let c = cs.clip_rect;
                let side = |v: f32, stage: f32, at: f32| if v == stage || !v.is_finite() { v } else { at };
                cs.clip_rect = Rect::from_min_max(
                    pos2(side(c.min.x, base.min.x, f(pos2(c.min.x, mid.y)).x), side(c.min.y, base.min.y, f(pos2(mid.x, c.min.y)).y)),
                    pos2(side(c.max.x, base.max.x, f(pos2(c.max.x, mid.y)).x), side(c.max.y, base.max.y, f(pos2(mid.x, c.max.y)).y)),
                );
            });
        }
        to.saturating_sub(from)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // a pixel of a picture px across: its premultiplied colour and coverage
    fn at(pm: &[u8], px: u16, x: usize, y: usize) -> [u8; 4] {
        let i = (y * px as usize + x) * 4;
        [pm[i], pm[i + 1], pm[i + 2], pm[i + 3]]
    }

    #[test]
    fn the_pages_cursors() {
        let (a, b) = (0xff4a1c, 0x5ce9ff);
        // the arrow at the page's 2x: inside it, whole, between the two colours; at its tip the first; its glow round it
        let arrow = picture(0, a, b, 48);
        assert_eq!(arrow.len(), 48 * 48 * 4);
        let mid = at(&arrow, 48, 22, 24);
        assert_eq!(mid[3], 255, "{mid:?}");
        assert!(mid[0] > 0x5c && mid[2] > 0x1c && mid[2] < 0xff, "a mix of the two: {mid:?}");
        let tip = at(&arrow, 48, 11, 9);
        assert!(tip[3] == 255 && tip[0] > 200 && tip[2] < 140, "the first colour by the tip: {tip:?}");
        let out = at(&arrow, 48, 6, 12); // (left of its edge, outside it and its white line)
        assert!(out[3] > 0 && out[3] < 160 && out[0] > out[2], "its glow, faint, in the first colour: {out:?}");
        // over something to press: white by the tip, the glow wider and stronger
        let hand = picture(1, a, b, 48);
        let tip = at(&hand, 48, 11, 9);
        assert!(tip.iter().all(|&v| v > 225), "white by the tip: {tip:?}");
        assert!(at(&hand, 48, 6, 12)[3] > out[3], "it glows more");
        // the I-beam: light in its middle, dark round that, nothing beyond
        let beam = picture(2, a, b, 48);
        assert_eq!(at(&beam, 48, 23, 24), [0xf6, 0xed, 0xe4, 255]);
        let dark = at(&beam, 48, 21, 24);
        assert!(dark[3] == 255 && dark[0] < 20, "{dark:?}");
        assert_eq!(at(&beam, 48, 18, 24)[3], 0);
        // what the system is given: one of them for the page's three kinds, the system's own for the rest or System
        assert_eq!([CursorIcon::Default, CursorIcon::PointingHand, CursorIcon::Text].map(|i| which(i, true)), [Some(0), Some(1), Some(2)]);
        assert_eq!([which(CursorIcon::ResizeHorizontal, true), which(CursorIcon::None, true), which(CursorIcon::Grab, true), which(CursorIcon::Default, false)], [None; 4]);
    }

    #[test]
    fn the_lyrics_lean_as_the_page_turns_them() {
        let (o, win) = (pos2(640., 300.), Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.)));
        // aimed: 6° a window's width, toward the pointer; the middle, none
        assert_eq!(aim(pos2(1280., 800.), win), [3., -3.]);
        assert_eq!(aim(pos2(640., 400.), win), [0., 0.]);
        // not turned: where it was
        assert_eq!(turned(pos2(100., 50.), o, o, [0., 0.]), pos2(100., 50.));
        // turned 3° toward the right: its right side farther (nearer the middle), its left nearer, both moved left
        let (r, l) = (turned(pos2(1240., 300.), o, o, [3., 0.]), turned(pos2(40., 300.), o, o, [3., 0.]));
        assert!((r.x - (640. + 586.0)).abs() < 0.5 && (l.x - (640. - 612.9)).abs() < 0.5, "{r:?} {l:?}");
        // toward the bottom: its top nearer (larger), its bottom farther
        let (t, b) = (turned(pos2(640., 0.), o, o, [0., -3.]), turned(pos2(640., 600.), o, o, [0., -3.]));
        assert!(300. - t.y > 300. && b.y - 300. < 300., "{t:?} {b:?}");
        // eased out over .4 s; moved again on its way, it goes on from where it is
        let mut lean = Lean::default();
        lean.aim([3., -3.], 10.);
        assert_eq!(lean.now(10.), [0., 0.]);
        let half = lean.now(10.2)[0];
        assert!(half > 1.5 && half < 3., "past half way at half the time: {half}");
        assert_eq!(lean.now(10.4), [3., -3.]);
        lean.aim([-3., 0.], 10.2);
        assert!((lean.now(10.2)[0] - half).abs() < 1e-5 && lean.now(10.6) == [-3., 0.]);
        // aimed where it already is: nothing starts again
        let was = lean.at;
        lean.aim([-3., 0.], 11.);
        assert_eq!(lean.at, was);
    }
}
