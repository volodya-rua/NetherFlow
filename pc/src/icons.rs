// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's own icons: the same drawings as the page's (its SVG paths, strokes and fills), drawn here once at the size
// they're shown — in white, coloured as they're painted — and kept as pictures.
use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;
use vello_cpu::kurbo::{Affine, BezPath, Cap, Circle, Join, RoundedRect, Shape, Stroke};

/// A piece of an icon: S a stroked path, F a filled one; C a circle and R a rounded rect (x, y, w, h, radius), each
/// stroked (S…) or filled (F…); W a stroked path with a width of its own.
pub enum P {
    S(&'static str),
    F(&'static str),
    W(&'static str, f64),
    SC(f64, f64, f64),
    FC(f64, f64, f64),
    SR(f64, f64, f64, f64, f64),
    FR(f64, f64, f64, f64, f64),
}
use P::*;

/// An icon: its drawing's size (the SVG's viewBox), its strokes' width, whether their ends are round, its pieces.
pub struct Icon {
    pub w: f64,
    pub h: f64,
    pub sw: f64,
    pub round: bool,
    pub parts: &'static [P],
}

const fn i24(sw: f64, parts: &'static [P]) -> Icon {
    Icon { w: 24., h: 24., sw, round: true, parts }
}

// the header's (.nav-ico: 19 px, stroke 1.5)
pub static HOME: Icon = i24(1.5, &[S("M14.5 5.5L8 12l6.5 6.5")]);
pub static SEARCH: Icon = i24(1.5, &[SC(10.5, 10.5, 7.), S("M15.6 15.6L21 21M7.5 9.5v2M10.5 7.5v6M13.5 9v3")]);
pub static LIBRARY: Icon = i24(1.5, &[S("M14.5 5.16a7 7 0 0 1 0 13.68M14.5 7.76a4.5 4.5 0 0 1 0 8.48"), SR(2.5, 4.5, 12., 15., 1.5), S("M6 15.5h5")]);
pub static TOGETHER: Icon = i24(1.5, &[SC(9., 8., 3.2), S("M3 19.5c.6-3.3 3-5.2 6-5.2s5.4 1.9 6 5.2"), SC(17., 9., 2.5), S("M16.5 14.3c2.4.2 4.1 1.9 4.6 4.7")]);
pub static CAST: Icon = i24(1.5, &[SR(2.5, 4., 19., 13., 1.5), S("M8 20.5h8M10 8.6a3.2 3.2 0 0 1 0 3.8M13 7a6 6 0 0 1 0 7")]);
pub static SETTINGS: Icon = i24(
    1.5,
    &[
        S("M10.11 4.95 L10.65 2.39 A9.7 9.7 0 0 1 13.35 2.39 L13.89 4.95 A7.3 7.3 0 0 1 15.65 5.68 L17.84 4.25 A9.7 9.7 0 0 1 19.75 6.16 L18.32 8.35 A7.3 7.3 0 0 1 19.05 10.11 L21.61 10.65 A9.7 9.7 0 0 1 21.61 13.35 L19.05 13.89 A7.3 7.3 0 0 1 18.32 15.65 L19.75 17.84 A9.7 9.7 0 0 1 17.84 19.75 L15.65 18.32 A7.3 7.3 0 0 1 13.89 19.05 L13.35 21.61 A9.7 9.7 0 0 1 10.65 21.61 L10.11 19.05 A7.3 7.3 0 0 1 8.35 18.32 L6.16 19.75 A9.7 9.7 0 0 1 4.25 17.84 L5.68 15.65 A7.3 7.3 0 0 1 4.95 13.89 L2.39 13.35 A9.7 9.7 0 0 1 2.39 10.65 L4.95 10.11 A7.3 7.3 0 0 1 5.68 8.35 L4.25 6.16 A9.7 9.7 0 0 1 6.16 4.25 L8.35 5.68 A7.3 7.3 0 0 1 10.11 4.95Z"),
        SC(12., 12., 3.),
    ],
);
// (.fs-btn: 15 px, stroke 1.4, square ends, a 14-unit drawing)
pub static EQ: Icon = Icon { w: 14., h: 14., sw: 1.4, round: false, parts: &[S("M2 1v12M7 1v12M12 1v12"), W("M.5 9h3M5.5 4h3M10.5 7h3", 2.)] };
pub static FULL: Icon = Icon { w: 14., h: 14., sw: 1.4, round: false, parts: &[S("M1 5V1h4M9 1h4v4M13 9v4H9M5 13H1V9")] };
pub static FULL_EXIT: Icon = Icon { w: 14., h: 14., sw: 1.4, round: false, parts: &[S("M5 1v4H1M13 5H9V1M9 13V9h4M1 9h4v4")] };
// the logo: NO over LOGO, in the header's ink
#[allow(dead_code)] // (nothing here draws it since the record took its places; other lanes' branches still do)
pub static MARK: Icon = Icon {
    w: 376.,
    h: 234.,
    sw: 16.,
    round: true,
    parts: &[
        S("M108 92L108 8L162 92L162 8"),
        S("M268 50A37 42 0 1 1 194 50A37 42 0 1 1 268 50Z"),
        S("M8 142L8 226L50 226"),
        S("M156 184A37 42 0 1 1 82 184A37 42 0 1 1 156 184Z"),
        S("M248.8 151.8A37 42 0 1 0 261.9 187.7L232 187.7"),
        S("M368 184A37 42 0 1 1 294 184A37 42 0 1 1 368 184Z"),
    ],
};
// the window's own (10-unit drawings, 1 px lines)
pub static WIN_MIN: Icon = Icon { w: 10., h: 10., sw: 1., round: false, parts: &[S("M0 5.5h10")] };
pub static WIN_MAX: Icon = Icon { w: 10., h: 10., sw: 1., round: false, parts: &[SR(0.5, 0.5, 9., 9., 0.)] };
pub static WIN_RESTORE: Icon = Icon { w: 10., h: 10., sw: 1., round: false, parts: &[S("M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z")] };
pub static WIN_CLOSE: Icon = Icon { w: 10., h: 10., sw: 1., round: false, parts: &[S("M.5.5l9 9M9.5.5l-9 9")] };
// the player's (.skip: 14 px, filled; .jump: 22 px, stroke 1.5, the seconds written inside; .icon-btn: 16 px, filled)
pub static PREV: Icon = i24(0., &[F("M5 4h2.5v16H5zM20 4.8v14.4a1 1 0 0 1-1.5.86L8.6 13.3a1.5 1.5 0 0 1 0-2.6l9.9-6.76A1 1 0 0 1 20 4.8z")]);
pub static NEXT: Icon = i24(0., &[F("M16.5 4H19v16h-2.5zM4 4.8v14.4a1 1 0 0 0 1.5.86l9.9-6.76a1.5 1.5 0 0 0 0-2.6L5.5 3.94A1 1 0 0 0 4 4.8z")]);
pub static BACK10: Icon = i24(1.5, &[S("M5.2 9.2A7.6 7.6 0 1 1 4.4 13"), S("M4.2 4.6v4.9h4.9")]);
pub static FWD10: Icon = i24(1.5, &[S("M18.8 9.2A7.6 7.6 0 1 0 19.6 13"), S("M19.8 4.6v4.9h-4.9")]);
pub static PLAY: Icon = i24(0., &[F("M6 3.5v17a1 1 0 0 0 1.5.86l14-8.5a1 1 0 0 0 0-1.72l-14-8.5A1 1 0 0 0 6 3.5z")]);
pub static PAUSE: Icon = i24(0., &[FR(4., 3., 6., 18., 0.), FR(14., 3., 6., 18., 0.)]);
pub static SHUFFLE: Icon = i24(1.9, &[S("M3.5 7.5h3.2c1.5 0 2.9.8 3.7 2l2.9 4.5c.8 1.2 2.2 2 3.7 2h2.5M17.5 13l3 3-3 3M3.5 16h3.2c1.1 0 2.1-.4 2.8-1.1M14.4 9.1c.7-.7 1.7-1.1 2.8-1.1h2.3M17.5 5l3 3-3 3")]);
pub static REPEAT: Icon = i24(0., &[F("M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z")]);
pub static HEART: Icon = i24(2., &[S("M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z")]);
pub static HEART_ON: Icon = i24(2., &[F("M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z"), S("M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z")]);
pub static SING: Icon = i24(0., &[FR(9., 3., 6., 11., 3.), F("M5.5 11a6.5 6.5 0 0 0 13 0")]);
pub static SING_ON: Icon = i24(1.5, &[FR(9., 3., 6., 11., 3.), F("M5.5 11a6.5 6.5 0 0 0 13 0"), SR(9., 3., 6., 11., 3.), S("M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")]);
pub static QUEUE: Icon = i24(1.8, &[S("M4 6h12M4 11h12M4 16h7"), S("M15.5 14v7l5.5-3.5z")]);
pub static HEADPHONES: Icon = i24(1.8, &[S("M4.6 14.2v-2.4a7.4 7.4 0 0 1 14.8 0v2.4"), SR(3.2, 13.4, 4.2, 6.8, 1.9), SR(16.6, 13.4, 4.2, 6.8, 1.9)]);
pub static MORE: Icon = i24(0., &[FC(5., 12., 2.), FC(12., 12., 2.), FC(19., 12., 2.)]);
pub static VOL_HIGH: Icon = i24(1.8, &[F("M3.5 9.5h3.5l4.5-4.2v13.4L7 14.5H3.5z"), S("M15 9.2a4 4 0 0 1 0 5.6"), S("M17.6 6.6a7.6 7.6 0 0 1 0 10.8")]);
pub static VOL_LOW: Icon = i24(1.8, &[F("M3.5 9.5h3.5l4.5-4.2v13.4L7 14.5H3.5z"), S("M15 9.2a4 4 0 0 1 0 5.6")]);
pub static VOL_MUTE: Icon = i24(1.8, &[F("M3.5 9.5h3.5l4.5-4.2v13.4L7 14.5H3.5z"), S("M15.5 9.5l5 5M20.5 9.5l-5 5")]);
// the panels' (.ico: stroke 1.7; a row's grip 1.8)
pub static X: Icon = i24(1.7, &[S("M6 6l12 12M18 6L6 18")]);
pub static GRIP: Icon = i24(1.8, &[S("M5 8h14M5 12h14M5 16h14")]);
pub static NOTE: Icon = i24(1.7, &[S("M9 17.5V6.5l10-2v11"), SC(6.5, 17.5, 2.5), SC(16.5, 15.5, 2.5)]);
// the library's tiles and the menus' (the page's ICONS; a tile draws them finer: paint_w)
pub static LINE_HEART: Icon = i24(1.7, &[S("M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z")]);
pub static SHELF: Icon = i24(1.7, &[S("M5 4v16M9.5 4v16M14 4v16M16.5 4.8l3.6 14.6")]);
pub static DOWN: Icon = i24(1.7, &[S("M12 3.5v11M7 10l5 5 5-5M4.5 20h15")]);
pub static PLUS: Icon = i24(1.7, &[S("M12 5v14M5 12h14")]);
pub static MINUS: Icon = i24(1.7, &[S("M5 12h14")]);
pub static CHECK: Icon = i24(1.7, &[S("M5 12.5l4.5 4.5L19 7.5")]);
pub static BACK: Icon = i24(1.7, &[S("M14.5 5.5L8 12l6.5 6.5")]);
pub static CHART: Icon = i24(1.7, &[S("M4.5 20V11M10 20V5M15.5 20v-7M21 20H3")]);
pub static IMPORT: Icon = i24(1.7, &[S("M12 3.5v10M8 9.5l4 4 4-4"), S("M5 14.5v4a1.5 1.5 0 0 0 1.5 1.5h11a1.5 1.5 0 0 0 1.5-1.5v-4")]);
pub static MIC: Icon = i24(1.7, &[SR(9., 3., 6., 11., 3.), S("M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")]);
pub static SPEAKER: Icon = i24(1.7, &[S("M4 9.5h3.5L12 5.5v13l-4.5-4H4z"), S("M15.5 9.5a3.5 3.5 0 0 1 0 5M18 7a7 7 0 0 1 0 10")]);
pub static RADIO: Icon = i24(1.7, &[SC(12., 12., 1.8), S("M8.2 8.2a5.4 5.4 0 0 0 0 7.6M15.8 8.2a5.4 5.4 0 0 1 0 7.6M5.2 5.2a9.6 9.6 0 0 0 0 13.6M18.8 5.2a9.6 9.6 0 0 1 0 13.6")]); // (live radio: shows.rs's fourth page)
pub static MUTE: Icon = i24(1.7, &[S("M4 9.5h3.5L12 5.5v13l-4.5-4H4z"), S("M16 9.5l5 5M21 9.5l-5 5")]); // (the volume menu's Mute: volume.rs)
pub static BOOK: Icon = i24(1.7, &[S("M4 5.5c2.7-1.2 5.3-1.2 8 .5v13c-2.7-1.7-5.3-1.7-8-.5zM20 5.5c-2.7-1.2-5.3-1.2-8 .5v13c2.7-1.7 5.3-1.7 8-.5z")]);
pub static COMPASS: Icon = i24(1.7, &[SC(12., 12., 8.5), S("M15.5 8.5l-2 5-5 2 2-5z")]);
pub static GO: Icon = i24(0., &[F("M8 5.5v13l10.5-6.5z")]); // (the top result's round button)
pub static PLAY_NEXT: Icon = i24(1.7, &[S("M5 5.5v13l9.5-6.5z"), S("M18.5 5.5v13")]);
pub static CAR: Icon = i24(1.7, &[S("M4 16.5v-4l2-5.5h12l2 5.5v4M4 12.5h16M4 16.5h16M6.5 16.5v2M17.5 16.5v2"), SC(7.5, 14.5, 0.6), SC(16.5, 14.5, 0.6)]);
pub static QR: Icon = i24(1.7, &[S("M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h2.5v2.5H14zM17.5 17.5H20V20h-2.5zM14 20h1M20 14v1")]);
pub static FIND: Icon = i24(1.7, &[SC(10.5, 10.5, 6.), S("M15 15l5 5")]); // (a list's find box: the page's find)

/// An icon drawn px × (px · h / w) pixels, white on nothing (premultiplied); `own`: its strokes at another width.
pub(crate) fn draw(ic: &Icon, px: u32, own: Option<f64>) -> egui::ColorImage {
    let (w, h) = (px.max(1) as u16, ((px as f64 * ic.h / ic.w).round() as u16).max(1));
    let mut cx = vello_cpu::RenderContext::new(w, h);
    cx.set_transform(Affine::scale(w as f64 / ic.w));
    cx.set_paint(vello_cpu::color::palette::css::WHITE);
    let stroke = |sw: f64| {
        let s = Stroke::new(sw);
        if ic.round { s.with_caps(Cap::Round).with_join(Join::Round) } else { s.with_caps(Cap::Butt).with_join(Join::Miter) }
    };
    for p in ic.parts {
        let (path, sw): (BezPath, Option<f64>) = match *p {
            S(d) => (BezPath::from_svg(d).unwrap_or_default(), Some(own.unwrap_or(ic.sw))),
            W(d, sw) => (BezPath::from_svg(d).unwrap_or_default(), Some(sw)),
            F(d) => (BezPath::from_svg(d).unwrap_or_default(), None),
            SC(x, y, r) => (Circle::new((x, y), r).to_path(0.02), Some(own.unwrap_or(ic.sw))),
            FC(x, y, r) => (Circle::new((x, y), r).to_path(0.02), None),
            SR(x, y, w, h, r) => (RoundedRect::new(x, y, x + w, y + h, r).to_path(0.02), Some(own.unwrap_or(ic.sw))),
            FR(x, y, w, h, r) => (RoundedRect::new(x, y, x + w, y + h, r).to_path(0.02), None),
        };
        match sw {
            Some(sw) => {
                cx.set_stroke(stroke(sw));
                cx.stroke_path(&path);
            }
            None => cx.fill_path(&path),
        }
    }
    let mut pm = vello_cpu::Pixmap::new(w, h);
    cx.flush();
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], pm.data_as_u8_slice())
}

/// The icons as pictures, each kept at the sizes it's been shown at; and each one's size where it was drawn, this frame
/// and the last (an icon whose size is changing is moving).
#[derive(Default)]
pub struct Icons {
    made: HashMap<(usize, u32, u32), TextureHandle>,
    logo: HashMap<u32, TextureHandle>, // (the logo's picture, at each height in pixels it's been shown at)
    sizes: [HashMap<(usize, i32, i32), f32>; 2],
    pass: u64,
}

impl Icons {
    /// An icon painted `size` points wide about `c`, in a colour.
    pub fn paint(&mut self, p: &egui::Painter, ic: &'static Icon, c: Pos2, size: f32, col: Color32) {
        self.paint_w(p, ic, c, size, col, 0.);
    }

    /// The same, its strokes `sw` wide (in its drawing's own units; 0: as it's drawn).
    /// Still, as a browser shows an SVG: its box on whole pixels, the drawing made for it, each of its pixels on one of
    /// the screen's (in between, the picture was blurred by the half pixel it sat off). Growing or shrinking (a hover,
    /// the beat), its exact size, smoothly: drawn a pixel larger and shown a little smaller.
    pub fn paint_w(&mut self, p: &egui::Painter, ic: &'static Icon, c: Pos2, size: f32, col: Color32, sw: f32) {
        let (ctx, big) = (p.ctx(), crate::place::scale()); // (in a part of the song's page that's sized: drawn for its size there — place.rs)
        let ppp = ctx.pixels_per_point() * big;
        if ctx.cumulative_pass_nr() != self.pass {
            self.pass = ctx.cumulative_pass_nr();
            self.sizes.swap(0, 1);
            self.sizes[0].clear();
        }
        let site = (ic as *const Icon as usize, (c.x * 0.25).round() as i32, (c.y * 0.25).round() as i32);
        let moving = self.sizes[1].get(&site).is_some_and(|was| (was - size).abs() > 1e-3);
        self.sizes[0].insert(site, size);
        let px = if moving { (size * ppp).ceil() } else { (size * ppp).round() }.max(1.) as u32;
        let key = (ic as *const Icon as usize, px, (sw * 100.) as u32);
        let t = self.made.entry(key).or_insert_with(|| ctx.load_texture("icon", draw(ic, px, Some(sw as f64).filter(|w| *w > 0.)), TextureOptions::LINEAR));
        let [tw, th] = t.size();
        let uv = Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.));
        if moving {
            p.image(t.id(), Rect::from_center_size(c, egui::vec2(size, size * th as f32 / tw as f32)), uv, col);
        } else {
            let wh = egui::vec2(tw as f32, th as f32) / ppp;
            let at = if big == 1. { snap(c - wh * 0.5, ppp) } else { crate::place::from_pos(snap(crate::place::to_pos(c - wh * 0.5), ppp / big)) };
            p.image(t.id(), Rect::from_min_size(at, wh), uv, col);
        }
    }
}

// The logo's big picture (assets/logo.png, premultiplied), opened once: by the start, ahead of its first use (main.rs: Kept)
pub fn logo() -> Option<&'static image::RgbaImage> {
    static BIG: std::sync::OnceLock<Option<image::RgbaImage>> = std::sync::OnceLock::new();
    let big = BIG.get_or_init(|| {
        image::load_from_memory(include_bytes!("../assets/logo.png")).ok().map(|i| {
            let mut i = i.to_rgba8();
            for px in i.pixels_mut() {
                let a = px[3] as u32;
                for k in 0..3 {
                    px[k] = ((px[k] as u32 * a + 127) / 255) as u8;
                }
            }
            i
        })
    });
    big.as_ref()
}

impl Icons {
    /// NetherFlow's logo, the melting record, in its own colours (assets/logo.png: the record alone, see-through),
    /// painted `h` points tall about `c`. Made at each height it's shown at, from the big picture, scaled down well
    /// (premultiplied, so its see-through edge has no dark fringe), and put on whole pixels: crisp at 1080p and 4K.
    pub fn paint_logo(&mut self, p: &egui::Painter, c: Pos2, h: f32) {
        let Some(big) = logo() else { return };
        let ctx = p.ctx();
        let ppp = ctx.pixels_per_point();
        let ph = (h * ppp).round().max(1.) as u32;
        let pw = (ph as f32 * big.width() as f32 / big.height() as f32).round().max(1.) as u32;
        let t = self.logo.entry(ph).or_insert_with(|| {
            let mut s = image::imageops::resize(big, pw, ph, image::imageops::FilterType::Lanczos3);
            for px in s.pixels_mut() {
                let a = px[3];
                for k in 0..3 {
                    px[k] = px[k].min(a);
                }
            }
            ctx.load_texture("logo", egui::ColorImage::from_rgba_premultiplied([pw as usize, ph as usize], s.as_raw()), TextureOptions::LINEAR)
        });
        let wh = egui::vec2(pw as f32, ph as f32) / ppp;
        p.image(t.id(), Rect::from_min_size(snap(c - wh * 0.5, ppp), wh), Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)), Color32::WHITE);
    }
}

/// A point put on the screen's pixel grid (its nearest corner of a pixel).
pub fn snap(at: Pos2, ppp: f32) -> Pos2 {
    egui::pos2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp)
}
