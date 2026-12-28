// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A story's pictures, drawn for its options: everything that stays the same through its clip laid out once (Prep — the
// background, the cover's shadow, the title and the mark as one layer over it, each lyric line's words), then
// any moment of it drawn from that (Prep::draw): the picture is one moment, the video each of its frames. A scene
// background is drawn afresh for each frame, off the screen, by its own copy of the renderer's program (gfx::Small).
use super::{fit, line_at, one, rounded, words, Canvas, Data, Opts, Pen, Word, L};
use crate::gfx;
use eframe::egui::{self, Color32};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// A format's picture (its short side 1080): Story 9:16, Square, Wide 16:9.
pub fn size(format: &str) -> (usize, usize) {
    match format {
        "Square" => (1080, 1080),
        "Wide" => (1920, 1080),
        _ => (1080, 1920),
    }
}

/// Its video: the picture's size at 1080p, two thirds of it at 720p.
pub fn video_size(format: &str, hd: bool) -> (usize, usize) {
    let (w, h) = size(format);
    if hd {
        (w, h)
    } else {
        (w * 2 / 3, h * 2 / 3)
    }
}

/// RGBA rows, as the frames are drawn and the renderer reads them back.
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Frame {
    /// As the video's encoder takes them: BGRA.
    pub fn bgra(mut self) -> Vec<u8> {
        self.px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        self.px
    }
    // (a colour, premultiplied by its coverage k, laid over the pixel at x, y)
    fn over(&mut self, x: i64, y: i64, c: [f32; 3], k: f32) {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 || k <= 0. {
            return;
        }
        let d = &mut self.px[(y as usize * self.w + x as usize) * 4..][..3];
        for j in 0..3 {
            d[j] = ((c[j] + d[j] as f32 / 255. * (1. - k)).clamp(0., 1.) * 255. + 0.5) as u8;
        }
    }
}

// (rows of a picture worked on by every core at once: `f` given each band's first row and its bytes)
fn par(px: &mut [u8], w: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let per = (px.len() / (w * 4).max(1)).div_ceil(n).max(1);
    let at = super::place(None); // (its helpers where the caller is: a video's drawers behind the screen's work)
    std::thread::scope(|s| {
        for (i, c) in px.chunks_mut(per * w * 4).enumerate() {
            let f = &f;
            s.spawn(move || {
                super::place(Some(at));
                f(i * per, c)
            });
        }
    });
}

/// A background softened: blurred (a Gaussian of `blur` px, worked out on a copy small enough that it's the same
/// softness — a blur has no fine detail to lose) and dimmed toward black.
fn soften(px: &mut Vec<u8>, w: usize, h: usize, blur: f32, dim: f32) {
    if blur >= 0.5 {
        let f = (blur / 4.).floor().max(1.) as u32;
        let im = image::RgbaImage::from_raw(w as u32, h as u32, std::mem::take(px)).unwrap_or_default();
        let (sw, sh) = ((w as u32 / f).max(1), (h as u32 / f).max(1));
        let mut small = [0, 0, 0, 255].repeat((sw * sh) as usize);
        lay(&mut small, sw as usize, &im, (sw, sh), (0, 0), triangle, 1.);
        let soft = image::imageops::fast_blur(&image::RgbaImage::from_raw(sw, sh, small).unwrap_or_default(), blur / f as f32);
        *px = [0, 0, 0, 255].repeat(w * h);
        lay(px, w, &soft, (w as u32, h as u32), (0, 0), triangle, 1.);
    }
    if dim > 0. {
        let k = ((1. - dim) * 256.) as u32;
        par(px, w, |_, c| c.chunks_exact_mut(4).for_each(|p| (0..3).for_each(|j| p[j] = (p[j] as u32 * k >> 8) as u8)));
    }
}

// (the scene being drawn for stories, made once and kept: its program, numbers and pictures its own — the screen's
// renderer isn't touched, and this is held only for a frame at a time)
pub(super) static SCENE: Mutex<Option<(usize, gfx::Small)>> = Mutex::new(None);

/// Scene k's frame with g's numbers, at w × h: RGBA rows (None: no graphics card, or it can't make the scene).
pub fn scene_frame(k: usize, mut g: gfx::Globals, w: usize, h: usize) -> Option<Vec<u8>> {
    let mut s = SCENE.lock().unwrap_or_else(|e| e.into_inner());
    let rs = super::GPU.get()?; // (once it's ours: the card there is now)
    if s.as_ref().is_none_or(|x| x.0 != k) {
        *s = Some((k, gfx::Small::new(&rs.device, &rs.queue, k)?));
    }
    (g.res, g.bres) = ([w as f32, h as f32], [w as f32, h as f32]);
    s.as_mut()?.1.draw(&rs.device, &rs.queue, g)
}

/// What the background is: the scene drawn each frame (its place and its numbers, the clock at the clip's start), one
/// picture for the whole clip, or your picture or video moving (its frames as they come and the one showing, made for
/// the story; filled or fitted, where it sits).
pub enum Bg {
    Scene(usize, gfx::Globals),
    Still(Vec<u8>),
    Moving(std::cell::RefCell<(super::moving::Play<super::moving::Shot>, Vec<u8>)>, bool, f32),
}

/// The background picked, as the story draws it: (its kind for the log, the scene's name where it's one).
pub fn back_of(o: &Opts, app: &str) -> (&'static str, Option<&'static str>) {
    let pick = o.get("Background");
    let named = |n: &str| crate::settings::BACKGROUNDS.iter().copied().find(|b| *b == n);
    let scene = |n: &str| -> (&'static str, Option<&'static str>) {
        match named(n).filter(|b| gfx::scene(b).is_some() && super::GPU.get().is_some()) {
            Some(b) => ("scene", Some(b)),
            None => ("cover", None),
        }
    };
    match pick {
        "As the app" => match app {
            "Gradient" => ("gradient", None),
            "Pictures" => ("pictures", None),
            b if b == crate::extreme::mv::OWN => ("video", None),
            b if super::PLAIN.contains(&b) => ("cover", None),
            b => scene(b),
        },
        "Pictures" => ("pictures", None),
        b if b == crate::extreme::mv::OWN => ("video", None),
        "Cover" => ("cover", None),
        "Gradient" => ("gradient", None),
        "Colour" => ("colour", None),
        super::OWN if !o.get("Picture").is_empty() => ("picture", None),
        super::OWN => ("cover", None),
        b => scene(b),
    }
}

// Background › Your video, got as the app's background gets it — its stream through the app's own door (flow keeps
// the answer while its addresses are good) —, played from its start; or why it can't be: offline, not found, or not
// opened within 20 s (never a story stuck making). Its size is read on a helper, the one open after that here.
// ponytail: Windows' own reader walks the stream from its start; a jump into it would want mv.rs's reading by parts.
fn own_video(d: &super::Data, w: usize, h: usize, live: &dyn Fn() -> bool) -> Result<super::moving::Play<super::moving::Shot>, String> {
    let id = d.mine[1].clone();
    if id.is_empty() {
        return Err("has no link: add one in the mood menu".into());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let door = d.door;
    std::thread::spawn(move || {
        // (one from the Gallery: a file here, read from there)
        let url = if std::path::Path::new(&id).is_file() { Ok(id) } else { crate::extreme::mv::own_stream(&id).map(|v| crate::stream::address(door, &v.url, &v.mime)) };
        let _ = tx.send(url.and_then(|u| super::moving::video_most(&u, w, h).map(|m| (u, m))));
    });
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let (url, most) = loop {
        match rx.recv_timeout(std::time::Duration::from_millis(250)) {
            Ok(Ok(x)) => break x,
            Ok(Err(e)) => {
                let why = match crate::flow::kind(&e) {
                    "network" => "couldn't load: no connection",
                    "limited" => "couldn't load: YouTube is slowing this connection down",
                    "unplayable" => "couldn't load: it won't play here",
                    _ => "couldn't be played",
                };
                return Err(why.into());
            }
            Err(_) if !live() => return Err("wasn't wanted any more".into()),
            Err(_) if std::time::Instant::now() >= end => return Err("couldn't load in time: slow connection".into()),
            Err(_) => {}
        }
    };
    Ok(super::moving::video_at(&url, most))
}

// The Gradient's: the mood's colours from the top right down, as the page's background is.
fn gradient(w: usize, h: usize, pal: [[f32; 4]; 4]) -> Vec<u8> {
    let [bg, a, b, _] = pal;
    let mix = |x: [f32; 4], y: [f32; 4], k: f32| std::array::from_fn::<f32, 3, _>(|i| ((x[i] * k + y[i] * (1. - k)) * 255.).round() / 255.);
    let stops = [(0., mix(a, bg, 0.26)), (0.55, [bg[0], bg[1], bg[2]]), (1., mix(b, bg, 0.2))];
    let (x0, y0, dx, dy) = (w as f32 * 0.68, 0., w as f32 * -0.36, h as f32);
    let mut px = vec![255u8; w * h * 4];
    par(&mut px, w, |top, c| {
        for (i, d) in c.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % w) as f32 + 0.5, (top + i / w) as f32 + 0.5);
            let t = (((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
            let s = if t < 0.55 { 0 } else { 1 };
            let k = (t - stops[s].0) / (stops[s + 1].0 - stops[s].0);
            for j in 0..3 {
                d[j] = ((stops[s].1[j] + (stops[s + 1].1[j] - stops[s].1[j]) * k) * 255.).round() as u8;
            }
        }
    });
    px
}

// The cover's: the page's colour with the cover over it — 1.3 times the frame's long side, a little above the top,
// blurred, more saturated, darker (worked out small, where the blur is 10).
fn cover_back(w: usize, h: usize, pal: [[f32; 4]; 4], art: Option<&image::RgbaImage>) -> Vec<u8> {
    let bg = pal[0];
    let mut c = Canvas::new(w, h);
    c.px.fill([bg[0], bg[1], bg[2], 1.]);
    if let Some(art) = art {
        let small = image::imageops::resize(art, 312, 312, image::imageops::FilterType::Triangle);
        let bl = image::imageops::blur(&image::DynamicImage::ImageRgba8(small).to_rgba32f(), 10.);
        let side = w.max(h) as f32 * 1.3;
        for i in 0..w * h {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            let Some(p) = image::imageops::sample_bilinear(&bl, (x + (side - w as f32) / 2.) / side, (y + h as f32 * 0.15) / side) else { continue };
            let [r, g, bb, al] = p.0;
            // (saturate(1.5), as CSS's matrix has it, then brightness(.6))
            let s = [1.3935 * r - 0.3575 * g - 0.036 * bb, -0.1065 * r + 1.1425 * g - 0.036 * bb, -0.1065 * r - 0.3575 * g + 1.464 * bb];
            c.over(i, s.map(|v| (v * 0.6).clamp(0., 1.) * al), al);
        }
    }
    c.px.iter().flat_map(|p| [p[0], p[1], p[2], 1.].map(|v| (v.clamp(0., 1.) * 255.).round() as u8)).collect()
}

// Your picture: filling the frame (cut to it, `at` saying where it sits up or down: 0 top, 1 bottom), or all of it
// fitting there over itself filling it, blurred and darker.
fn picture_back(w: usize, h: usize, im: &image::RgbaImage, fill: bool, at: f32) -> Vec<u8> {
    let (iw, ih) = (im.width() as f32, im.height() as f32);
    let place = |k: f32| -> (u32, u32, i64, i64) {
        let (sw, sh) = ((iw * k).round().max(1.) as u32, (ih * k).round().max(1.) as u32);
        (sw, sh, ((w as f32 - sw as f32) / 2.).round() as i64, ((h as f32 - sh as f32) * at).round() as i64)
    };
    let (sw, sh, x0, y0) = place((w as f32 / iw).max(h as f32 / ih));
    let mut px = [0, 0, 0, 255].repeat(w * h);
    lay(&mut px, w, im, (sw, sh), (x0, y0), catmull_rom, 2.);
    if !fill {
        soften(&mut px, w, h, w.min(h) as f32 * 0.04, 0.45);
        let (sw, sh, x0, y0) = place((w as f32 / iw).min(h as f32 / ih));
        lay(&mut px, w, im, (sw, sh), (x0, y0), lanczos3, 3.);
    }
    px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    px
}

// (the image crate's own filters: the triangle, Catmull-Rom's cubic, and Lanczos' windowed sinc of 3)
fn triangle(x: f32) -> f32 {
    (1. - x.abs()).max(0.)
}
fn catmull_rom(x: f32) -> f32 {
    let a = x.abs();
    (if a < 1. { 9. * a.powi(3) - 15. * a * a + 6. } else if a < 2. { -3. * a.powi(3) + 15. * a * a - 24. * a + 12. } else { 0. }) / 6.
}
fn lanczos3(x: f32) -> f32 {
    let sinc = |t: f32| if t == 0. { 1. } else { (t * std::f32::consts::PI).sin() / (t * std::f32::consts::PI) };
    if x.abs() < 3. { sinc(x) * sinc(x / 3.) } else { 0. }
}

// `im` made sw × sh and laid over the frame `px` (w across) at x0, y0, as the image crate's resize makes it (a separable
// filter: `k` its kernel, `r` its radius) and its overlay lays it — but only its part inside the frame worked out, on
// every core: a moving background's frame is made in a few milliseconds, not the tenths of a second of all of it
fn lay(px: &mut [u8], w: usize, im: &image::RgbaImage, (sw, sh): (u32, u32), (x0, y0): (i64, i64), k: fn(f32) -> f32, r: f32) {
    let h = px.len() / (w * 4).max(1);
    let (iw, ih) = (im.width() as usize, im.height() as usize);
    let (xa, xb) = (x0.clamp(0, w as i64) as usize, (x0 + sw as i64).clamp(0, w as i64) as usize);
    let (ya, yb) = (y0.clamp(0, h as i64) as usize, (y0 + sh as i64).clamp(0, h as i64) as usize);
    if xa >= xb || ya >= yb || iw == 0 || ih == 0 {
        return;
    }
    // (each of the frame's columns or rows it covers: the first of the picture's under it, and their weights)
    let taps = |n_in: usize, n_out: u32, o0: i64, from: usize, to: usize| -> Vec<(usize, Vec<f32>)> {
        let ratio = n_in as f32 / n_out as f32;
        let sc = ratio.max(1.);
        (from..to)
            .map(|o| {
                let c = ((o as i64 - o0) as f32 + 0.5) * ratio;
                let l = ((c - r * sc).floor() as i64).clamp(0, n_in as i64 - 1);
                let e = ((c + r * sc).ceil() as i64).clamp(l + 1, n_in as i64);
                let ws: Vec<f32> = (l..e).map(|i| k((i as f32 + 0.5 - c) / sc)).collect();
                let sum: f32 = ws.iter().sum();
                (l as usize, ws.into_iter().map(|x| x / sum).collect())
            })
            .collect()
    };
    let (cols, rows) = (taps(iw, sw, x0, xa, xb), taps(ih, sh, y0, ya, yb));
    // the picture's rows it needs, made the frame's width
    let (r0, r1) = (rows[0].0, rows.iter().map(|t| t.0 + t.1.len()).max().unwrap_or(0));
    let nx = xb - xa;
    let mut mid = vec![0f32; (r1 - r0) * nx * 4];
    let src = im.as_raw();
    let per = (r1 - r0).div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get()).min(8)).max(1);
    std::thread::scope(|s| {
        for (ci, band) in mid.chunks_mut(per * nx * 4).enumerate() {
            let cols = &cols;
            s.spawn(move || {
                for (j, row) in band.chunks_exact_mut(nx * 4).enumerate() {
                    let line = &src[(r0 + ci * per + j) * iw * 4..][..iw * 4];
                    for (d, (l, ws)) in row.chunks_exact_mut(4).zip(cols) {
                        for (t, wt) in ws.iter().enumerate() {
                            (0..4).for_each(|c| d[c] += line[(l + t) * 4 + c] as f32 * wt);
                        }
                    }
                }
            });
        }
    });
    // then the frame's rows, each laid over what's there
    par(&mut px[ya * w * 4..yb * w * 4], w, |top, band| {
        for (j, line) in band.chunks_exact_mut(w * 4).enumerate() {
            let (l, ws) = &rows[top + j];
            for (x, d) in line[xa * 4..xb * 4].chunks_exact_mut(4).enumerate() {
                let mut acc = [0f32; 4];
                for (t, wt) in ws.iter().enumerate() {
                    let m = &mid[((l - r0 + t) * nx + x) * 4..][..4];
                    (0..4).for_each(|c| acc[c] += m[c] * wt);
                }
                let a = acc[3].round().clamp(0., 255.) / 255.;
                (0..3).for_each(|c| d[c] = (acc[c].round().clamp(0., 255.) * a + d[c] as f32 * (1. - a)).round() as u8);
            }
        }
    });
}

/// A lyric line's words in one of its places in the block: its rows (each laid out, its width, which word each of its
/// glyphs is), their size, and how far apart their baselines are.
struct Role {
    rows: Vec<(Arc<egui::Galley>, f32, Vec<usize>)>,
    px: f32,
    step: f32,
}

impl Role {
    fn h(&self) -> f32 {
        self.rows.len() as f32 * self.step
    }
}

/// A line as the sung one (big, in the accent), as the one before (small, in the pair's italic) and as one after (small),
/// each word's place (its row, left and right) and time. (No glow under the sung line: a glow stuck on behind the
/// words, taken out 22 Dec — the line in the accent, as the page's story has it.)
struct Art {
    cur: Role,
    prev: Role,
    next: Role,
    words: Vec<(usize, f32, f32, f64, f64)>,
    rtl: bool, // (read right to left: its words from the right, the sweep running leftward)
}

/// The round cover: the cover's square at its diameter, its middle and radius.
struct Disc {
    img: image::RgbaImage,
    c: [f32; 2],
    r: f32,
}

/// A story laid out for its options at a size: all of it the same through the clip done once, each moment drawn from it.
pub struct Prep {
    pub w: usize,
    pub h: usize,
    s: f32,
    pub bg: Bg,
    /// What's said of your picture or video by its choice: that it moves in the video, or why it can't be shown.
    pub note: String,
    blur: f32,
    dim: f32,
    over: Vec<u8>, // (the layer over the background: premultiplied RGBA)
    disc: Option<Disc>,
    arts: BTreeMap<usize, Art>,
    atlas: egui::ColorImage,
    ppp: f32,
    // the lyrics: their lines, where the clip is on their clock, the style, how many lines, where the block sits
    ls: Vec<L>,
    at: Option<usize>,
    timed: bool,
    from: f64,
    len: f64,
    style: &'static str,
    n: usize,
    ax: f32,
    ak: f32,
    region: [f32; 2], // (the block's room: its top and bottom)
    a: [f32; 3],
    b: [f32; 3],
    ink: [f32; 3],
    bars: Option<[f32; 4]>,
    line: Option<[f32; 4]>,
}

// (a line's end on the lyrics' clock: the next one's start, 6 s after its own at most — the last: 4 s after)
fn end_of(ls: &[L], i: usize) -> f64 {
    let t = ls[i].t;
    ls.get(i + 1).map_or(t + 4., |n| n.t.min(t + 6.).max(t + 0.3))
}

/// Each word's time in a line, (start, end): the lyrics' own where they have one for every word, else the line's time
/// spread over them, each as long as its letters (and one more: the space after it).
pub fn word_times(words: &[&str], own: &[(f64, f64)], from: f64, to: f64) -> Vec<(f64, f64)> {
    if own.len() == words.len() && own.iter().all(|w| !w.0.is_nan()) {
        return own.iter().enumerate().map(|(i, w)| (w.0, if w.1.is_nan() { own.get(i + 1).map_or(to, |n| n.0) } else { w.1 })).collect();
    }
    let all: f64 = words.iter().map(|w| w.chars().count() as f64 + 1.).sum::<f64>().max(1.);
    let mut t = from;
    words
        .iter()
        .map(|w| {
            let d = (to - from) * (w.chars().count() as f64 + 1.) / all;
            t += d;
            (t - d, t)
        })
        .collect()
}

// (a glyph's place among its galley's words: how many words began before it, counted from `first`)
fn word_of(g: &egui::Galley, first: usize) -> Vec<usize> {
    let (mut wi, mut inside, mut any) = (first, false, false);
    let mut out = Vec::new();
    for row in &g.rows {
        for gl in &row.glyphs {
            if gl.chr.is_whitespace() {
                inside = false;
            } else {
                if !inside && any {
                    wi += 1;
                }
                (inside, any) = (true, true);
            }
            out.push(wi);
        }
    }
    out
}

// (where a galley's first baseline is, in its own points)
fn base(g: &egui::Galley) -> f32 {
    g.rows.first().and_then(|r| r.glyphs.first().map(|gl| r.pos.y + gl.pos.y)).unwrap_or(0.)
}

/// How a line's words are grown and placed as they're drawn: k times about c, then down by dy, at an opacity.
#[derive(Clone, Copy)]
struct Tf {
    k: f32,
    c: [f32; 2],
    dy: f32,
    a: f32,
}

impl Tf {
    fn of(a: f32) -> Tf {
        Tf { k: 1., c: [0.; 2], dy: 0., a }
    }
    fn to(&self, p: [f32; 2]) -> [f32; 2] {
        [self.c[0] + (p[0] - self.c[0]) * self.k, self.c[1] + (p[1] - self.c[1]) * self.k + self.dy]
    }
    fn back(&self, p: [f32; 2]) -> [f32; 2] {
        [(p[0] - self.c[0]) / self.k + self.c[0], (p[1] - self.dy - self.c[1]) / self.k + self.c[1]]
    }
}

// A galley's glyphs drawn into the frame from the text engine's own pictures, their baseline starting at `at`, grown
// as tf says (read between the picture's pixels then), each pixel's colour and opacity from `paint` (the glyph's place
// in the galley, the pixel's x before it was grown) — a colour glyph in its own colours.
fn blit(f: &mut Frame, atlas: &egui::ColorImage, ppp: f32, g: &egui::Galley, at: [f32; 2], tf: Tf, paint: &dyn Fn(usize, f32) -> [f32; 4]) {
    let aw = atlas.size[0];
    let b = base(g);
    let mut gi = 0;
    for row in &g.rows {
        for gl in &row.glyphs {
            let i = gi;
            gi += 1;
            let uv = gl.uv_rect;
            if uv.is_nothing() {
                continue;
            }
            let lt = row.pos + gl.pos.to_vec2() + uv.offset;
            let (x0, y0) = (at[0] + lt.x * ppp, at[1] + (lt.y - b) * ppp);
            let (tw, th) = ((uv.max[0] - uv.min[0]) as i64, (uv.max[1] - uv.min[1]) as i64);
            let tex = |tx: i64, ty: i64| -> [f32; 4] {
                if tx < 0 || ty < 0 || tx >= tw || ty >= th {
                    return [0.; 4];
                }
                let p = atlas.pixels[(uv.min[1] as usize + ty as usize) * aw + uv.min[0] as usize + tx as usize];
                [p.r(), p.g(), p.b(), p.a()].map(|v| v as f32 / 255.)
            };
            let mut put = |x: i64, y: i64, p: [f32; 4], xu: f32| {
                if p[3] <= 0. {
                    return;
                }
                let c = paint(i, xu);
                let k = p[3] * c[3] * tf.a;
                let src = if gl.is_color { [p[0], p[1], p[2]].map(|v| v * c[3] * tf.a) } else { [c[0] * k, c[1] * k, c[2] * k] };
                f.over(x, y, src, k);
            };
            if tf.k == 1. {
                let (ox, oy) = (x0.round() as i64, (y0 + tf.dy).round() as i64);
                for ty in 0..th {
                    for tx in 0..tw {
                        put(ox + tx, oy + ty, tex(tx, ty), x0 + tx as f32 + 0.5);
                    }
                }
            } else {
                let (p0, p1) = (tf.to([x0, y0]), tf.to([x0 + tw as f32, y0 + th as f32]));
                for oy in p0[1].floor() as i64..p1[1].ceil() as i64 {
                    for ox in p0[0].floor() as i64..p1[0].ceil() as i64 {
                        let q = tf.back([ox as f32 + 0.5, oy as f32 + 0.5]);
                        let (u, v) = (q[0] - x0 - 0.5, q[1] - y0 - 0.5);
                        let (iu, iv, fu, fv) = (u.floor() as i64, v.floor() as i64, u - u.floor(), v - v.floor());
                        let s: [f32; 4] = std::array::from_fn(|j| {
                            let (a, b, c, d) = (tex(iu, iv)[j], tex(iu + 1, iv)[j], tex(iu, iv + 1)[j], tex(iu + 1, iv + 1)[j]);
                            (a + (b - a) * fu) * (1. - fv) + (c + (d - c) * fu) * fv
                        });
                        put(ox, oy, s, q[0]);
                    }
                }
            }
        }
    }
}

// (a rounded box laid over the frame in a colour, its opacity by the row: `a`)
fn fill(f: &mut Frame, r: [f32; 4], rad: f32, c: [f32; 3], a: &dyn Fn(f32) -> f32) {
    for y in (r[1] - 1.).floor().max(0.) as i64..(r[1] + r[3] + 1.).ceil() as i64 {
        let k0 = a(y as f32 + 0.5);
        for x in (r[0] - 1.).floor().max(0.) as i64..(r[0] + r[2] + 1.).ceil() as i64 {
            let k = (0.5 - rounded(x as f32 + 0.5, y as f32 + 0.5, r, rad.min(r[2] / 2.).min(r[3] / 2.))).clamp(0., 1.) * k0;
            f.over(x, y, c.map(|v| v * k), k);
        }
    }
}

impl Prep {
    /// The story laid out at w × h (its format's size, or its video's): the words by the screen's text engine, every
    /// layer that stays. None: stopped (`live` false) or nothing to draw on.
    pub fn new(o: &Opts, d: &Data, ctx: &egui::Context, w: usize, h: usize, live: &dyn Fn() -> bool) -> Option<Prep> {
        let fmt = o.get("Format");
        let (dw, _) = size(fmt);
        let s = w as f32 / dw as f32;
        let (wf, hf) = (w as f32, h as f32);
        let fk = match fmt {
            "Square" => 0.8,
            "Wide" => 0.85,
            _ => 1.,
        };
        let pen = Pen { p: egui::Painter::new(ctx.clone(), egui::LayerId::background(), egui::Rect::EVERYTHING), ppp: ctx.pixels_per_point() };
        let [_, a, b, ink] = d.pal;
        let col = |c: [f32; 4], k: f32| [c[0], c[1], c[2], k];
        let rgb = |c: [f32; 4]| [c[0], c[1], c[2]];
        let cover = if d.art.is_none() && o.get("Cover") == "Record" { "Big" } else { o.get("Cover") }; // (no cover to turn: a square)
        let wide = fmt == "Wide" && cover != "Off";
        // the columns: the whole width less its sides — Wide with its cover, the right part beside it
        let (x0, x1) = if wide { (1000. * s, wf - 100. * s) } else { (70. * s, wf - 70. * s) };
        let cw = x1 - x0;
        let ak = match o.get("Alignment") {
            "Left" => 0.,
            "Right" => 1.,
            _ => 0.5,
        };
        let ax = x0 + cw * ak;
        // the foot: the beat bars and the timeline under everything
        let line = o.on("Timeline").then(|| [x0.min(70. * s), hf - 58. * s, (x1.max(wf - 70. * s) - x0.min(70. * s)), 4. * s]);
        let bars_h = 120. * s;
        let foot = hf - 50. * s - if line.is_some() { 36. * s } else { 0. };
        let bars = o.on("Beat bars").then(|| [70. * s, foot - bars_h, wf - 140. * s, bars_h]);
        let (top, bottom) = {
            let t = [250., 170., 170.]; // (the mark always shown: the room it takes)
            let k = match fmt {
                "Square" => 1,
                "Wide" => 2,
                _ => 0,
            };
            (t[k] * s, foot - if bars.is_some() { bars_h + 30. * s } else { 0. })
        };

        // the lyrics: each line the clip shows, in each place it's shown in, in the pair picked
        let k = crate::fonts::pair_k(o.get("Font"));
        let pair = crate::fonts::pair_of(k);
        let n = o.get("Lines").parse::<usize>().unwrap_or(3).clamp(1, 4);
        let m0 = [0.75, 1., 1.25, 1.5][["Small", "Medium", "Large", "Huge"].iter().position(|x| *x == o.get("Size")).unwrap_or(1)] * fk * s;
        let lyr = |t: &str, px: f32, role: u8| -> Arc<egui::Galley> {
            pen.p.layout_job(egui::text::LayoutJob::simple_singleline(t.to_string(), egui::FontId::new(px / pen.ppp, crate::fonts::family_k(k, role, t)), Color32::WHITE))
        };
        let up = |t: &str| if pair.script { t.to_string() } else { t.to_uppercase() };
        // (a row of a line read right to left, as the app's lyrics show it: its words turned round, the first on the
        // right — each word's own letters the shaper sets right to left, joined)
        let turn = |t: &str, rtl: bool| if rtl { t.split(' ').rev().collect::<Vec<_>>().join(" ") } else { t.to_string() };
        let say = |i: usize| crate::roman::shown(&d.ls[i].text).into_owned();
        let fps = 30.;
        let frames = ((o.to - o.from) * fps).round().max(1.) as usize;
        let shown: std::collections::BTreeSet<usize> = if o.on("Lyrics") { (0..frames).filter_map(|i| line_at(&d.ls, d.at, d.timed, o.from + d.shift + i as f64 / fps)).collect() } else { Default::default() };
        let need: std::collections::BTreeSet<usize> = shown.iter().flat_map(|&i| i.saturating_sub(1)..(i + 3).min(d.ls.len())).collect();
        let step = pair.lh.max(1.02) * 1.04;
        // (the lines laid out at size m, and the block's tallest: the room it's given — None: stopped)
        let lay = |m: f32| -> Option<(BTreeMap<usize, Art>, f32)> {
            let mut arts = BTreeMap::new();
            for &i in &need {
                if !live() {
                    return None;
                }
                let line = up(&say(i));
                let rtl = crate::fonts::rtl(&line);
                let w100 = |t: &str| lyr(t, 100., 0).size().x * pen.ppp;
                let (cs, rows) = fit(&line, 84. * m, 40. * m, cw, 3, &w100);
                let mut first = 0;
                let cur_rows: Vec<_> = rows
                    .iter()
                    .map(|r| {
                        let g = lyr(&turn(r, rtl), cs, 0);
                        let n = r.split_whitespace().count();
                        let wo: Vec<usize> = word_of(&g, first).into_iter().map(|w| if rtl { (2 * first + n).saturating_sub(w + 1).max(first) } else { w }).collect();
                        first += n;
                        (g.clone(), g.size().x * pen.ppp, wo)
                    })
                    .collect();
                let role = |t: String, px: f32, r: u8| {
                    let t = one(&t, cw, &|x| lyr(x, px, r).size().x * pen.ppp);
                    let g = lyr(&turn(&t, crate::fonts::rtl(&t)), px, r);
                    Role { rows: vec![(g.clone(), g.size().x * pen.ppp, Vec::new())], px, step: px * 1.45 }
                };
                let ws: Vec<&str> = line.split_whitespace().collect();
                let own: Vec<(f64, f64)> = d.ls[i].words.clone();
                let times = if d.timed { word_times(&ws, &own, d.ls[i].t, end_of(&d.ls, i)) } else { word_times(&ws, &[], o.from + d.shift, o.to + d.shift) };
                // (each word's row, left and right, from its glyphs)
                let mut words: Vec<(usize, f32, f32, f64, f64)> = times.iter().map(|t| (0, f32::MAX, f32::MIN, t.0, t.1)).collect();
                for (ri, (g, _, wo)) in cur_rows.iter().enumerate() {
                    let mut gi = 0;
                    for row in &g.rows {
                        for gl in &row.glyphs {
                            if let Some(w) = wo.get(gi).and_then(|&x| words.get_mut(x)) {
                                if !gl.chr.is_whitespace() {
                                    (w.0, w.1, w.2) = (ri, w.1.min(gl.pos.x * pen.ppp), w.2.max((gl.pos.x + gl.advance_width) * pen.ppp));
                                }
                            }
                            gi += 1;
                        }
                    }
                }
                let cur = Role { rows: cur_rows, px: cs, step: cs * step };
                arts.insert(i, Art { cur, prev: role(say(i), 36. * m, 2), next: role(up(&say(i)), 32. * m, 0), words, rtl });
            }
            let block_h = shown.iter().map(|&i| block(&arts, &d.ls, i, n).1).fold(0f32, f32::max);
            Some((arts, block_h))
        };
        let mut m = m0;
        let (mut arts, mut block_h) = lay(m)?;

        // the overlay: darker toward the lyrics, the grain, the cover and its shadow, the mark, the title and artist
        let mut c = Canvas::new(w, h);
        let place = o.get("Place");
        for y in 0..h {
            let t = (y as f32 + 0.5) / hf;
            let t = match place {
                "Top" => 1. - t,
                "Middle" => 0.5 + (t - 0.5).abs(),
                _ => t,
            };
            let k = if t < 0.5 { 0.1 + 0.1 * t / 0.5 } else { 0.2 + 0.58 * (t - 0.5) / 0.5 };
            for x in 0..w {
                c.over(y * w + x, [d.pal[0][0] * k, d.pal[0][1] * k, d.pal[0][2] * k], k);
            }
        }
        // (the grain: 160 px of noise, tiled, at 5 %)
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let grain: Vec<f32> = (0..160 * 160)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed >> 40) as f32 / (1u64 << 24) as f32
            })
            .collect();
        let gs = (160. * s).round().max(1.) as usize;
        for y in 0..h {
            for x in 0..w {
                let v = grain[(y % gs) * 160 / gs * 160 + (x % gs) * 160 / gs] * 0.05;
                c.over(y * w + x, [v; 3], 0.05);
            }
        }
        if !live() {
            return None;
        }
        // the words over it: the mark, then the title block's (laid out first: their height places everything)
        let mut base = Vec::new();
        {
            let (ms, my) = (64. * fk * s, [150., 100., 100.][["Story", "Square", "Wide"].iter().position(|x| *x == fmt).unwrap_or(0)] * s);
            let mf = super::serif(ms);
            let nw = pen.width("NetherFlow", mf);
            pen.put(&mut base, "NetherFlow", mf, wf / 2. - 14. * s, my, col(ink, 1.), 0.5);
            pen.put(&mut base, "FM", super::mono(500., 22. * fk * s, 0.), wf / 2. - 14. * s + nw / 2. + 8. * s, my - 32. * fk * s, col(a, 1.), 0.);
        }
        let title = o.on("Title and artist").then(|| {
            let (ts, tl) = fit(&d.t.title, 104. * fk * s, 56. * fk * s, cw, 2, &pen.w100(crate::ui::Fam::SerifI));
            (ts, tl.clone(), (22. + 14. + 56. + 12.) * fk * s + tl.len() as f32 * ts * 1.02)
        });
        // the cover's size, and the stack — cover, title, lyrics in the order Place puts them — spread down its room
        let room = bottom - top;
        let mut cs = match (fmt, cover) {
            (_, "Off") => 0.,
            ("Square", "Small") => 240.,
            ("Square", _) => 420.,
            ("Wide", "Small") => 420.,
            ("Wide", _) => 700.,
            (_, "Small") => 380.,
            _ => 680.,
        } * s;
        if wide {
            cs = cs.min(room); // (beside the words: inside the room as well)
        }
        let th = title.as_ref().map_or(0., |t| t.2);
        let min_gap = 36. * s;
        let sum = |v: &[(char, f32)]| v.iter().map(|x| x.1).sum::<f32>();
        // (too tall for its room: the cover smaller first, to 200 px — then the lyrics, till the stack fits)
        let col_items = loop {
            let lh = if shown.is_empty() { 0. } else { block_h + 40. * s };
            let mut col_items: Vec<(char, f32)> = match place {
                "Top" => vec![('l', lh), ('c', cs), ('t', th)],
                "Middle" => vec![('c', cs), ('l', lh), ('t', th)],
                _ => vec![('c', cs), ('t', th), ('l', lh)],
            };
            if wide {
                col_items.retain(|x| x.0 != 'c');
                if place == "Top" {
                    col_items.reverse();
                }
            }
            col_items.retain(|x| x.1 > 0.);
            if !wide && cs > 0. && sum(&col_items) + min_gap * (col_items.len() + 1) as f32 > room {
                let over = sum(&col_items) + min_gap * (col_items.len() + 1) as f32 - room;
                cs = (cs - over).max(200. * s);
                col_items.iter_mut().filter(|x| x.0 == 'c').for_each(|x| x.1 = cs);
            }
            let over = sum(&col_items) + min_gap * 0.5 * (col_items.len() + 1) as f32 - room;
            if over <= 0. || lh <= 0. || m < m0 * 0.3 {
                break col_items;
            }
            m *= ((lh - over) / lh).clamp(0.5, 0.95);
            (arts, block_h) = lay(m)?;
        };
        let gap = ((room - sum(&col_items)) / (col_items.len() + 1) as f32).max(min_gap * 0.5);
        let mut y = top + gap;
        let (mut cover_y, mut title_y, mut lyr_y) = (0., 0., top);
        for (what, hh) in &col_items {
            match what {
                'c' => cover_y = y,
                't' => title_y = y,
                _ => lyr_y = y,
            }
            y += hh + gap;
        }
        let (cx, cy) = if wide { (520. * s, (top + bottom) / 2. - cs / 2.) } else { (wf / 2., cover_y) };
        let cx0 = cx - cs / 2.;
        if let Some((ts, tl, _)) = &title {
            let mut y = title_y + 22. * fk * s;
            pen.put(&mut base, if d.cur { "NOW PLAYING" } else { "ON REPEAT" }, super::mono(500., 26. * fk * s, 8. * fk * s), ax, y, col(a, 1.), ak);
            y += 14. * fk * s;
            for l in tl {
                y += ts * 1.02;
                pen.put(&mut base, l, super::serif(*ts), ax, y, col(ink, 1.), ak);
            }
            let by = [d.t.artist.as_str(), d.t.album.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" | ").to_uppercase();
            let f = super::mono(300., 27. * fk * s, 5. * fk * s);
            y += 56. * fk * s;
            pen.put(&mut base, &one(&by, cw, &|x| pen.width(x, f)), f, ax, y, col(ink, 0.72), ak);
        }
        // the cover's soft shadow (worked out at a quarter of the size, a little below it): round for the record
        let round = cover == "Record";
        let rr = if round { cs / 2. } else { 26. * s * cs / (680. * s).max(1.) };
        if cs > 0. {
            let q = 4.;
            let mask = image::ImageBuffer::from_fn((w as f32 / q) as u32, (h as f32 / q) as u32, |x, y| image::Luma([(0.5 - rounded(x as f32 + 0.5, y as f32 + 0.5, [cx0 / q, (cy + 44. * s) / q, cs / q, cs / q], rr / q)).clamp(0., 1.)]));
            let mask = image::imageops::blur(&mask, 55. * s / q);
            for i in 0..w * h {
                let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
                let k = 0.55 * image::imageops::sample_bilinear(&mask, x / wf, y / hf).map_or(0., |p| p.0[0]);
                if k > 0.001 {
                    c.over(i, [0.; 3], k);
                }
            }
        }
        let side = cs.round().max(1.) as u32;
        let sq = d.art.as_ref().filter(|_| cs > 0.).map(|art| {
            let m = art.width().min(art.height());
            let cut = image::imageops::crop_imm(art, (art.width() - m) / 2, (art.height() - m) / 2, m, m).to_image();
            image::imageops::resize(&cut, side, side, image::imageops::FilterType::Lanczos3)
        });
        let disc = if round { sq.clone().map(|img| Disc { img, c: [cx0 + cs / 2., cy + cs / 2.], r: cs / 2. }) } else { None };
        if cs > 0. && !round {
            // a square cut from its middle, in rounded corners — or, with none, the mood's two colours and the title's
            // first letter; its hairline: 1.5 px of white at 12 %
            let (x0i, y0i) = (cx0.round() as usize, cy.round() as usize);
            for y in y0i..(y0i + side as usize).min(h) {
                for x in x0i..(x0i + side as usize).min(w) {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let cov = (0.5 - rounded(fx, fy, [x0i as f32, y0i as f32, cs, cs], rr)).clamp(0., 1.);
                    if cov <= 0. {
                        continue;
                    }
                    let (cl, kk) = match &sq {
                        Some(sq) => {
                            let p = sq.get_pixel((x - x0i).min(side as usize - 1) as u32, (y - y0i).min(side as usize - 1) as u32).0;
                            let kk = p[3] as f32 / 255. * cov;
                            ([p[0], p[1], p[2]].map(|v| v as f32 / 255. * kk), kk)
                        }
                        None => {
                            let t = ((fx - x0i as f32) + (fy - y0i as f32)) / (2. * cs);
                            (std::array::from_fn(|j| (a[j] + (b[j] - a[j]) * t) * cov), cov)
                        }
                    };
                    c.over(y * w + x, cl, kk);
                }
            }
            for y in y0i.saturating_sub(2)..(y0i + side as usize + 2).min(h) {
                for x in x0i.saturating_sub(2)..(x0i + side as usize + 2).min(w) {
                    let dd = rounded(x as f32 + 0.5, y as f32 + 0.5, [x0i as f32 + 0.75, y0i as f32 + 0.75, cs - 1.5, cs - 1.5], rr);
                    let kk = 0.12 * (1.25 - dd.abs()).clamp(0., 1.);
                    if kk > 0. {
                        c.over(y * w + x, [kk; 3], kk);
                    }
                }
            }
            if sq.is_none() {
                let first = d.t.title.chars().next().map_or("♪".to_string(), String::from);
                let g = pen.galley(&first, super::serif(360. * cs / (680. * s).max(1.) * s));
                let mid = g.rows.first().and_then(|r| r.glyphs.first()).map_or(0., |gl| (gl.font_ascent - gl.font_height / 2.) * pen.ppp);
                base.push(Word { g: g.clone(), at: [cx0 + cs / 2. - g.size().x * pen.ppp / 2., cy + cs / 2. + mid], col: col(ink, 0.9) });
            }
        }
        // (the glyphs' pictures, as they are now that every word is laid out)
        let atlas = ctx.fonts(|f| f.image());
        words(&mut c, &base, &atlas, pen.ppp, 0.);
        let over: Vec<u8> = c.px.iter().flat_map(|p| p.map(|v| (v.clamp(0., 1.) * 255.).round() as u8)).collect();
        if !live() {
            return None;
        }
        // the background: the scene, drawn each frame, or one picture
        let (kind, scene) = back_of(o, d.app_bg);
        let blur = o.num("Blur") * 0.4 * s;
        let dim = o.num("Dim") / 100.;
        let mut note = String::new();
        let bg = match (kind, scene.and_then(gfx::scene)) {
            ("scene", Some(k)) => Bg::Scene(k, gfx::Globals { c0: d.pal[0], c1: d.pal[1], c2: d.pal[2], f: d.fx, ink: d.pal[3], time: d.fx_t + 40., dither: 0.006, oct: 7., qf: 3., gy: -0.36, ppp: s, ..Default::default() }),
            ("gradient", _) => Bg::Still(gradient(w, h, d.pal)),
            ("colour", _) => {
                let x = crate::moods::hex_of(o.get("Colour")).unwrap_or(0x101010);
                Bg::Still([(x >> 16) as u8, (x >> 8) as u8, x as u8, 255].repeat(w * h))
            }
            ("picture" | "pictures" | "video", _) => {
                // (the app's own, as the app shows it: filling the frame; else as you've set it)
                let own = o.get("Background") != "As the app";
                let (fill, at) = (!own || o.get("Fit") == "Fill", if own { [0., 0.5, 1.][["Top", "Middle", "Bottom"].iter().position(|x| *x == o.get("Position")).unwrap_or(1)] } else { 0.5 });
                let (who, path) = match kind {
                    "picture" => ("That file", o.get("Picture")),
                    "pictures" => ("Your picture", d.mine[0].as_str()),
                    _ => ("Your video", ""),
                };
                // (one that moves: its first frame read now — it's shown — the rest as the video's made)
                let opened = match kind {
                    "video" => own_video(d, w, h, live).map(Some),
                    _ if path.is_empty() => Err("isn't set up: add it in the mood menu".into()),
                    _ => super::moving::open(path, w, h),
                };
                let shown = match opened {
                    Ok(Some(mut play)) => play.at(0.).and_then(|f| f()).map(|im| {
                        let mut px = picture_back(w, h, &im, fill, at);
                        soften(&mut px, w, h, blur, dim);
                        note = "It moves in the video. The picture shows its first frame.".into();
                        Bg::Moving(std::cell::RefCell::new((play, px)), fill, at)
                    }).ok_or_else(|| "couldn't be played".to_string()),
                    Ok(None) => std::fs::read(path).ok().and_then(|b| crate::edges::read_picture(&b)).map(|im| Bg::Still(picture_back(w, h, &im.to_rgba8(), fill, at))).ok_or_else(|| "couldn't be opened".to_string()),
                    Err(e) => Err(e),
                };
                shown.unwrap_or_else(|why| {
                    note = format!("{who} {why}. The cover shows instead.");
                    Bg::Still(cover_back(w, h, d.pal, d.art.as_ref()))
                })
            }
            _ => Bg::Still(cover_back(w, h, d.pal, d.art.as_ref())),
        };
        let bg = match bg {
            Bg::Still(mut px) => {
                soften(&mut px, w, h, blur, dim);
                Bg::Still(px)
            }
            sc => sc,
        };
        Some(Prep {
            w,
            h,
            s,
            bg,
            note,
            blur,
            dim,
            over,
            disc,
            arts,
            atlas,
            ppp: pen.ppp,
            ls: d.ls.clone(),
            at: d.at,
            timed: d.timed,
            from: o.from + d.shift,
            len: o.to - o.from,
            style: ["Fade", "Word by word", "Karaoke", "Pop"].into_iter().find(|x| *x == o.get("Style")).unwrap_or("Fade"),
            n,
            ax,
            ak,
            region: [lyr_y + 20. * s, lyr_y + 20. * s + block_h],
            a: rgb(a),
            b: rgb(b),
            ink: rgb(ink),
            bars,
            line,
        })
    }

    /// The scene's frame at `t` seconds into the clip (softened as asked) — None for a still background.
    pub fn scene_at(&self, t: f64) -> Option<Vec<u8>> {
        match &self.bg {
            Bg::Scene(k, g) => {
                let mut px = scene_frame(*k, gfx::Globals { time: g.time + t as f32, ..*g }, self.w, self.h)?;
                soften(&mut px, self.w, self.h, self.blur, self.dim);
                Some(px)
            }
            // (your picture or video: its frame then, made for the story only when it's a new one)
            Bg::Moving(m, fill, at) => {
                let mut m = m.borrow_mut();
                if let Some(im) = m.0.at(t).and_then(|f| f()) {
                    m.1 = picture_back(self.w, self.h, &im, *fill, *at);
                    soften(&mut m.1, self.w, self.h, self.blur, self.dim);
                }
                Some(m.1.clone())
            }
            Bg::Still(_) => None,
        }
    }

    /// A scene background's frames, `n` of them at `fps` from the clip's start, as scene_at draws them — dealt between
    /// `p` drawers, each with its own copy of the scene's program, to draw on threads of their own ahead of the rest of
    /// each frame: drawer j has frames j, j + p, j + 2p… (None: the background isn't a scene).
    #[allow(clippy::type_complexity)]
    pub fn scenes(&self, fps: f64, n: usize, p: usize) -> Option<Vec<Box<dyn Iterator<Item = Option<Vec<u8>>> + Send>>> {
        let Bg::Scene(k, g) = self.bg else { return None };
        let (w, h, blur, dim) = (self.w, self.h, self.blur, self.dim);
        Some(
            (0..p)
                .map(|j| {
                    let (mut own, mut on) = (None::<gfx::Small>, None);
                    Box::new((j..n).step_by(p).map(move |i| {
                        let rs = super::GPU.get();
                        // (a phone's graphics gone since — main.rs, forget —: given up, never a video black from there on)
                        assert!(on.as_ref().is_none_or(|on| rs.as_ref().is_some_and(|rs| std::sync::Arc::ptr_eq(on, rs))), "the graphics it was made on are gone");
                        let rs = rs?;
                        if own.is_none() {
                            (own, on) = (gfx::Small::new(&rs.device, &rs.queue, k), Some(rs.clone()));
                        }
                        let mut g = gfx::Globals { time: g.time + (i as f64 / fps) as f32, ..g };
                        (g.res, g.bres) = ([w as f32, h as f32], [w as f32, h as f32]);
                        let mut px = own.as_mut()?.draw(&rs.device, &rs.queue, g)?;
                        soften(&mut px, w, h, blur, dim);
                        Some(px)
                    })) as Box<dyn Iterator<Item = Option<Vec<u8>>> + Send>
                })
                .collect(),
        )
    }

    /// The moment `t` seconds into the clip: over its background (`bg`: the scene's frame then; else the still one),
    /// with the beat bars at `levels`. `still`: the picture's — every line in, a sung line part sung.
    pub fn draw(&self, t: f64, still: bool, bg: Option<Vec<u8>>, levels: &[f32]) -> Frame {
        let px = match (&self.bg, bg) {
            (_, Some(px)) => px,
            (Bg::Still(px), None) => px.clone(),
            (Bg::Scene(..) | Bg::Moving(..), None) => vec![0, 0, 0, 255].repeat(self.w * self.h),
        };
        let mut f = Frame { w: self.w, h: self.h, px };
        let over = &self.over;
        let w = self.w;
        par(&mut f.px, w, |top, c| {
            let o = &over[top * w * 4..][..c.len()];
            for (d, s) in c.chunks_exact_mut(4).zip(o.chunks_exact(4)) {
                let k = 255 - s[3] as u32;
                for j in 0..3 {
                    d[j] = (s[j] as u32 + (d[j] as u32 * k + 127) / 255).min(255) as u8;
                }
            }
        });
        if let Some(dc) = &self.disc {
            self.record(&mut f, dc, t as f32 * std::f32::consts::TAU * 0.2);
        }
        self.lyrics(&mut f, t, still);
        let s = self.s;
        if let Some(r) = self.bars {
            let n = levels.len().max(1);
            let bw = r[2] / n as f32;
            for (i, lv) in levels.iter().enumerate() {
                let hh = (lv * r[3]).max(4. * s);
                let br = [r[0] + i as f32 * bw + bw * 0.19, r[1] + r[3] - hh, bw * 0.62, hh];
                let cl: [f32; 3] = std::array::from_fn(|j| self.a[j] + (self.b[j] - self.a[j]) * i as f32 / n as f32);
                fill(&mut f, [br[0] - 3. * s, br[1] - 3. * s, br[2] + 6. * s, br[3] + 3. * s], br[2], cl, &|_| 0.12);
                fill(&mut f, br, br[2] / 2., cl, &|y| 0.35 + 0.6 * (1. - (y - br[1]) / hh).clamp(0., 1.));
            }
        }
        if let Some(r) = self.line {
            let p = (t / self.len.max(0.01)).clamp(0., 1.) as f32;
            fill(&mut f, r, r[3] / 2., self.ink, &|_| 0.18);
            fill(&mut f, [r[0], r[1], r[2] * p, r[3]], r[3] / 2., self.a, &|_| 0.95);
            let (hx, hy) = (r[0] + r[2] * p, r[1] + r[3] / 2.);
            fill(&mut f, [hx - 16. * s, hy - 16. * s, 32. * s, 32. * s], 16. * s, self.a, &|_| 0.16);
            fill(&mut f, [hx - 6. * s, hy - 6. * s, 12. * s, 12. * s], 6. * s, self.a, &|_| 1.);
        }
        f
    }

    // The record: the cover round, turned by `turn` (read where each pixel was before it turned), a vinyl rim with its
    // grooves, a light that stays where it is as it turns, and the hole in the middle.
    fn record(&self, f: &mut Frame, dc: &Disc, turn: f32) {
        let (cs, sn) = ((-turn).cos(), (-turn).sin());
        let side = dc.img.width() as i64;
        let tex = |x: i64, y: i64| -> [f32; 4] {
            let p = dc.img.get_pixel(x.clamp(0, side - 1) as u32, y.clamp(0, side - 1) as u32).0;
            p.map(|v| v as f32 / 255.)
        };
        let r = dc.r;
        for y in (dc.c[1] - r - 1.).floor() as i64..(dc.c[1] + r + 1.).ceil() as i64 {
            for x in (dc.c[0] - r - 1.).floor() as i64..(dc.c[0] + r + 1.).ceil() as i64 {
                let (dx, dy) = (x as f32 + 0.5 - dc.c[0], y as f32 + 0.5 - dc.c[1]);
                let dist = dx.hypot(dy);
                let cov = (r - dist + 0.5).clamp(0., 1.);
                if cov <= 0. {
                    continue;
                }
                let (u, v) = (dx * cs - dy * sn + r - 0.5, dx * sn + dy * cs + r - 0.5);
                let (iu, iv, fu, fv) = (u.floor() as i64, v.floor() as i64, u - u.floor(), v - v.floor());
                let p: [f32; 4] = std::array::from_fn(|j| {
                    let (a, b, c, d) = (tex(iu, iv)[j], tex(iu + 1, iv)[j], tex(iu, iv + 1)[j], tex(iu + 1, iv + 1)[j]);
                    (a + (b - a) * fu) * (1. - fv) + (c + (d - c) * fu) * fv
                });
                let rr = dist / r;
                let mut cl = [p[0], p[1], p[2]];
                let groove = 0.05 * (0.5 + 0.5 * (dist / self.s * 0.9).sin());
                let rim = ((rr - 0.925) / 0.015).clamp(0., 1.);
                let light = 0.13 * (2. * (dy.atan2(dx) - 0.7)).cos().max(0.).powi(6);
                for j in 0..3 {
                    cl[j] = cl[j] * (1. - groove) * (1. - rim) + (0.03 + 0.03 * groove * 10.) * rim;
                    cl[j] += light * (1. - cl[j]);
                }
                if rr < 0.05 {
                    let e = ((0.05 - rr) / 0.012).clamp(0., 1.);
                    cl = std::array::from_fn(|j| cl[j] * (1. - e) + 0.02 * e);
                } else if rr < 0.062 {
                    cl = cl.map(|c| c + 0.25 * (1. - c));
                }
                f.over(x, y, cl.map(|c| c * cov), cov);
            }
        }
    }

    // The lyrics at `t`: the block of lines from the one sung (the one before it, the ones after), coming in as the
    // style has it — Fade: the whole block fading in over .3 s as the one before fades out; Word by word: each word
    // lighting as it's sung; Karaoke: a colour sweeping through the line; Pop: the sung line springing in.
    fn lyrics(&self, f: &mut Frame, t: f64, still: bool) {
        let lt = self.from + t;
        let Some(i) = (if self.timed { line_at(&self.ls, self.at, true, lt) } else { self.at }) else { return };
        if !self.arts.contains_key(&i) {
            return;
        }
        // (when it came, in the clip: one there from the start came before it, and is all in)
        let since = if self.timed && !still { self.ls[i].t - self.from } else { -1. };
        let age = (t - since) as f32;
        let old = (since > 0.).then(|| line_at(&self.ls, self.at, true, self.from + since - 0.001)).flatten().filter(|o| *o != i && self.arts.contains_key(o));
        // (the sung line's clock: the picture's part sung — an untimed line's words spread over the clip, so its clock's)
        let lt = match (self.timed, still) {
            (true, true) => self.ls[i].t + 0.6 * (end_of(&self.ls, i) - self.ls[i].t),
            (true, false) => lt,
            (false, _) => self.from + if still { 0.6 * self.len } else { t },
        };
        let pop = self.style == "Pop";
        let fade = if since < 0. { 1. } else { (age / 0.3).clamp(0., 1.) };
        if let Some(o) = old.filter(|_| fade < 1.) {
            let k = if pop { (age / 0.25).clamp(0., 1.) } else { fade };
            self.block(f, o, 1. - k, if pop { 1. - 0.08 * k } else { 1. }, 1., f64::INFINITY);
        }
        let (ka, kk) = if pop && since >= 0. {
            let tau = age.max(0.);
            ((tau / 0.12).clamp(0., 1.), 1. - 0.4 * (-tau / 0.12).exp() * (tau * 14.).cos())
        } else {
            (fade, 1.)
        };
        self.block(f, i, fade, kk, ka, lt);
    }

    // Line i's block at opacity `a`, the sung line grown `k` times at opacity `ka`, its words lit by `lt` on the lyrics'
    // clock (INFINITY: all of them).
    fn block(&self, f: &mut Frame, i: usize, a: f32, k: f32, ka: f32, lt: f64) {
        let (roles, bh) = block(&self.arts, &self.ls, i, self.n);
        let mut y = (self.region[0] + self.region[1]) / 2. - bh / 2.;
        let art = &self.arts[&i];
        let lit_word = |w: &(usize, f32, f32, f64, f64)| ((lt - w.3) / (w.4 - w.3).clamp(0.08, 0.35)).clamp(0., 1.) as f32;
        // (the sweep: the word being sung and how far through it — on its row, from its left to its right, or its right
        // to its left in a line read so; a word cut by "…" has no place, and is passed over)
        let sweep = art.words.iter().rev().filter(|w| w.1 <= w.2).find(|w| w.3 <= lt).map(|w| {
            let p = ((lt - w.3) / (w.4 - w.3).max(0.01)).clamp(0., 1.) as f32;
            (w.0, if art.rtl { w.2 - (w.2 - w.1) * p } else { w.1 + (w.2 - w.1) * p })
        });
        for (j, kind) in roles {
            let Some(ar) = self.arts.get(&j) else { continue };
            let r = match kind {
                0 => &ar.prev,
                1 => &ar.cur,
                _ => &ar.next,
            };
            let top = y;
            y += r.h() + r.px * 0.35;
            if kind != 1 {
                let c = if kind == 0 { 0.5 } else { 0.45 };
                for (ri, (g, gw, _)) in r.rows.iter().enumerate() {
                    let at = [self.ax - gw * self.ak, top + (ri as f32 + 0.8) * r.step];
                    blit(f, &self.atlas, self.ppp, g, at, Tf::of(a * c), &|_, _| [self.ink[0], self.ink[1], self.ink[2], 1.]);
                }
                continue;
            }
            let rw = r.rows.iter().map(|x| x.1).fold(0f32, f32::max);
            let tf = Tf { k, c: [self.ax - rw * self.ak + rw / 2., top + r.h() / 2.], dy: 0., a: a.min(ka) };
            for (ri, (g, gw, wo)) in r.rows.iter().enumerate() {
                let x0 = self.ax - gw * self.ak;
                let at = [x0, top + (ri as f32 + 0.8) * r.step];
                let words = &ar.words;
                let paint = |gi: usize, x: f32| -> [f32; 4] {
                    let lit = match self.style {
                        "Word by word" => wo.get(gi).and_then(|w| words.get(*w)).map_or(1., lit_word),
                        "Karaoke" => match sweep {
                            Some((sr, _)) if ri < sr => 1.,
                            Some((sr, sx)) if ri == sr => ((x0 + sx - x) * if art.rtl { -1. } else { 1. } / (18. * self.s) + 0.5).clamp(0., 1.),
                            _ => 0.,
                        },
                        _ => 1.,
                    };
                    let (lo, la) = if self.style == "Karaoke" { (0.6, 0.6) } else { (0.75, 0.38) };
                    let c: [f32; 3] = std::array::from_fn(|j| self.ink[j] * lo + (self.a[j] - self.ink[j] * lo) * lit);
                    [c[0], c[1], c[2], la + (1. - la) * lit]
                };
                blit(f, &self.atlas, self.ppp, g, at, tf, &paint);
            }
        }
    }
}

// (line i's block: its places — the line before (0), the sung one (1), the ones after (2) — for n lines, and its height)
fn block(arts: &BTreeMap<usize, Art>, ls: &[L], i: usize, n: usize) -> (Vec<(usize, u8)>, f32) {
    let mut v = Vec::new();
    if n >= 3 && i > 0 {
        v.push((i - 1, 0));
    }
    v.push((i, 1));
    for j in 1..n.saturating_sub(if n >= 3 { 1 } else { 0 }) {
        if i + j < ls.len() {
            v.push((i + j, 2));
        }
    }
    let h = v
        .iter()
        .filter_map(|(j, k)| {
            let a = arts.get(j)?;
            let r = match k {
                0 => &a.prev,
                1 => &a.cur,
                _ => &a.next,
            };
            Some(r.h() + r.px * 0.35)
        })
        .sum();
    (v, h)
}

/// The beat bars' levels through a clip: for each frame (fps a second), n bands from 60 Hz to 12 kHz of the sound
/// around it, each rising at once and falling over half a second.
pub fn bands(pcm: &[[f32; 2]], rate: u32, fps: f64, frames: usize, n: usize) -> Vec<Vec<f32>> {
    const N: usize = 1024;
    let coef: Vec<f32> = (0..n).map(|k| 2. * (std::f32::consts::TAU * 60. * 200f32.powf(k as f32 / (n - 1).max(1) as f32) / rate as f32).cos()).collect();
    let hann: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos()).collect();
    let fall = (2. / fps) as f32;
    let mut was = vec![0f32; n];
    (0..frames)
        .map(|i| {
            let mid = (i as f64 / fps * rate as f64) as usize;
            let s0 = mid.saturating_sub(N / 2);
            for (k, c) in coef.iter().enumerate() {
                let (mut a, mut b) = (0f32, 0f32);
                for j in 0..N {
                    let x = pcm.get(s0 + j).map_or(0., |p| (p[0] + p[1]) * 0.5) * hann[j];
                    (a, b) = (x + c * a - b, a);
                }
                let mag = (a * a + b * b - c * a * b).max(0.).sqrt() * 4. / N as f32;
                let lv = ((20. * (mag + 1e-9).log10() + 58.) / 48.).clamp(0., 1.);
                was[k] = if lv > was[k] { was[k] + (lv - was[k]) * 0.7 } else { (was[k] - fall).max(lv) };
            }
            was.clone()
        })
        .collect()
}

/// The bars at rest, for the picture: a gentle hill of them.
pub fn rest(n: usize) -> Vec<f32> {
    (0..n).map(|i| 0.18 + 0.5 * (std::f32::consts::PI * (i as f32 + 0.5) / n as f32).sin().powi(2) * (0.75 + 0.25 * (i as f32 * 1.7).sin())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // your picture laid on the frame, its part in it alone: as the image crate's resize and overlay make all of it —
    // bigger and smaller, cut at every side, Catmull-Rom and Lanczos
    #[test]
    fn a_picture_laid_as_the_image_crate_lays_it() {
        let im = image::RgbaImage::from_fn(37, 23, |x, y| image::Rgba([(x * 7 + y * 3) as u8, (x * y) as u8, ((x ^ y) * 9) as u8, 255]));
        for ((sw, sh), (x0, y0), (k, r, f)) in [
            ((150, 93), (-20, -11), (catmull_rom as fn(f32) -> f32, 2., image::imageops::FilterType::CatmullRom)),
            ((20, 12), (5, 3), (catmull_rom, 2., image::imageops::FilterType::CatmullRom)),
            ((90, 56), (-7, 10), (lanczos3, 3., image::imageops::FilterType::Lanczos3)),
            ((64, 48), (0, 0), (triangle, 1., image::imageops::FilterType::Triangle)),
            ((9, 6), (0, 0), (triangle, 1., image::imageops::FilterType::Triangle)),
        ] {
            let (w, h) = (64usize, 48usize);
            let mut px = [0, 0, 0, 255].repeat(w * h);
            lay(&mut px, w, &im, (sw, sh), (x0, y0), k, r);
            let mut out = image::RgbaImage::from_pixel(w as u32, h as u32, image::Rgba([0, 0, 0, 255]));
            image::imageops::overlay(&mut out, &image::imageops::resize(&im, sw, sh, f), x0, y0);
            let most = px.iter().zip(out.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
            assert!(most <= 1, "{sw}x{sh} at {x0},{y0}: off by {most}");
        }
    }

    #[test]
    fn the_formats_sizes() {
        assert_eq!(size("Story"), (1080, 1920));
        assert_eq!(size("Square"), (1080, 1080));
        assert_eq!(size("Wide"), (1920, 1080));
        assert_eq!(video_size("Story", false), (720, 1280));
        assert_eq!(video_size("Square", false), (720, 720));
        assert_eq!(video_size("Wide", false), (1280, 720));
        assert_eq!(video_size("Wide", true), (1920, 1080));
    }

    #[test]
    fn word_timing_spread() {
        // the lyrics' own, where every word has one (an end not said: the next word's start, the last the line's end)
        let own = [(1., 1.4), (1.5, f64::NAN), (2.2, f64::NAN)];
        assert_eq!(word_times(&["a", "bb", "c"], &own, 1., 3.), vec![(1., 1.4), (1.5, 2.2), (2.2, 3.)]);
        // else the line's time spread over them by their letters (and a space each)
        let t = word_times(&["a", "bbb", "c"], &[], 10., 18.);
        assert_eq!(t.len(), 3);
        assert!((t[0].0 - 10.).abs() < 1e-9 && (t[0].1 - 12.).abs() < 1e-9 && (t[1].1 - 16.).abs() < 1e-9 && (t[2].1 - 18.).abs() < 1e-9);
        // a word missing its time: spread
        assert_eq!(word_times(&["a", "b"], &[(1., 2.)], 0., 4.), vec![(0., 2.), (2., 4.)]);
    }

    // (a story's data for the tests: six long lines — timed 4 s apart, or not — no cover, the Gradient's colours)
    fn data(timed: bool) -> Data {
        let words = "every colour running clear again through the night we never wanted to end at all";
        let t = crate::model::Track { title: "A title long enough to need two rows of its own".into(), artist: "The Testers".into(), album: "Crystal".into(), ..Default::default() };
        let ls = (0..6).map(|i| L { t: if timed { i as f64 * 4. } else { f64::NAN }, text: words.into(), words: Vec::new() }).collect();
        let pal = [[0.3, 0.25, 0.35, 1.], [0.9, 0.4, 0.6, 1.], [0.4, 0.6, 0.9, 1.], [1.; 4]];
        Data { t, cur: true, art: None, ls, at: Some(0), timed, len: 200., shift: 0., pal, fx: [0.; 4], fx_t: 0., app_bg: "Gradient", mine: Default::default(), door: 0, src: super::super::Src::Not("") }
    }
    fn ctx() -> egui::Context {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None);
        let _ = ctx.run_pass(egui::RawInput::default(), |_| {});
        ctx
    }
    fn opts(v: &[(&str, &str)]) -> Opts {
        let mut o = Opts::kept(&serde_json::Value::Null);
        for (k, x) in v {
            assert!(o.set(k, x), "{k}={x}");
        }
        o
    }

    // the worst case: the biggest lyrics, 4 lines of 3 rows, the title, the mark, the beat bars and the timeline — the
    // stack inside its room at every format, never over the bars or off the picture
    #[test]
    fn the_stack_stays_in_its_room() {
        let (ctx, d) = (ctx(), data(true));
        for fmt in ["Story", "Square", "Wide"] {
            for (big, lines) in [("Huge", "4"), ("Large", "4"), ("Medium", "3")] {
                let o = opts(&[("Format", fmt), ("Size", big), ("Lines", lines), ("Beat bars", "On"), ("Timeline", "On"), ("Background", "Gradient")]);
                let (w, h) = size(fmt);
                let p = Prep::new(&o, &d, &ctx, w, h, &|| true).unwrap();
                let bars = p.bars.unwrap();
                assert!(p.region[0] > 0. && p.region[1] + 20. <= bars[1] - 30. + 0.5, "{fmt} {big} {lines}: lyrics {:?}, bars at {}", p.region, bars[1]);
            }
        }
    }

    // untimed lyrics, Word by word and Karaoke: the words spread over the clip — no black box where the sung line is,
    // in the picture or in the video's frames (as dark as Fade's, give or take the words' own light)
    #[test]
    fn untimed_lines_light_as_timed_ones() {
        let (ctx, d) = (ctx(), data(false));
        let dark = |style: &str, t: f64, still: bool| {
            let p = Prep::new(&opts(&[("Style", style), ("Background", "Gradient"), ("Cover", "Off")]), &d, &ctx, 540, 960, &|| true).unwrap();
            p.draw(t, still, None, &rest(24)).px.chunks_exact(4).filter(|c| c[..3].iter().all(|v| *v < 8)).count()
        };
        let fade = dark("Fade", 0., true);
        for (style, t, still) in [("Word by word", 0., true), ("Karaoke", 0., true), ("Word by word", 7., false), ("Karaoke", 7., false), ("Karaoke", 14.9, false)] {
            assert!(dark(style, t, still) <= fade + 50, "{style} at {t}: {} dark pixels, Fade {fade}", dark(style, t, still));
        }
    }

    // which background the story takes: the app's Pictures and Your video, as the app's or picked — offered only once
    // they're set up; your picture moving, the cover with why when there's none
    #[test]
    fn which_background() {
        let k = |pick: &str, app: &str| back_of(&opts(&[("Background", pick)]), app).0;
        assert_eq!([k("As the app", "Pictures"), k("As the app", "Your video"), k("As the app", "Gradient"), k("As the app", "Cover")], ["pictures", "video", "gradient", "cover"]);
        assert_eq!([k("Pictures", "Gradient"), k("Your video", "Pictures"), k("Cover", "Pictures")], ["pictures", "video", "cover"]);
        let backs = |a: &str, b: &str| super::super::backs(&[a.into(), b.into()]);
        assert!(!backs("", "").contains(&"Pictures") && !backs("", "").contains(&"Your video"));
        assert!(backs("C:/a.png", "").contains(&"Pictures") && !backs("C:/a.png", "").contains(&"Your video") && backs("", "abcdefghijk").contains(&"Your video"));
        let (ctx, mut d) = (ctx(), data(true));
        let prep = |d: &Data, pick: &str| Prep::new(&opts(&[("Background", pick)]), d, &ctx, 270, 480, &|| true).unwrap();
        let p = prep(&d, "Pictures");
        assert!(matches!(p.bg, Bg::Still(_)) && p.note.starts_with("Your picture isn't set up"), "{}", p.note);
        let p = prep(&d, "Your video");
        assert!(matches!(p.bg, Bg::Still(_)) && p.note.starts_with("Your video has no link"), "{}", p.note);
        d.mine[0] = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pic-moving.gif").into();
        d.app_bg = "Pictures";
        for pick in ["Pictures", "As the app"] {
            assert!(matches!(prep(&d, pick).bg, Bg::Moving(..)), "{pick}");
        }
    }

    // a line read right to left (Hebrew, Arabic): its words from the right, the first sung the rightmost on its row, and
    // Karaoke's light coming in from the right, moving leftward; a Latin line the other way round
    #[test]
    fn right_to_left_lines_light_from_the_right() {
        let ctx = ctx();
        for (text, rtl) in [("שלום עולם יפה", true), ("مرحبا بالعالم الجميل", true), ("hello wide world", false)] {
            let mut d = data(true);
            d.ls.iter_mut().for_each(|l| l.text = text.into());
            let p = Prep::new(&opts(&[("Style", "Karaoke"), ("Background", "Gradient"), ("Cover", "Off")]), &d, &ctx, 540, 960, &|| true).unwrap();
            let ws = &p.arts[&0].words;
            assert!(p.arts[&0].rtl == rtl && ws.len() == 3 && ws.iter().all(|w| w.0 == 0 && w.1 < w.2), "{text}: {ws:?}");
            assert!(ws.windows(2).all(|x| (x[0].1 > x[1].2) == rtl && (x[0].2 < x[1].1) == !rtl), "{text}: words out of order {ws:?}");
            // (where the light changed from one moment to the next, across: its middle)
            let moved = |t0: f64, t1: f64| {
                let (a, b) = (p.draw(t0, false, None, &rest(24)).px, p.draw(t1, false, None, &rest(24)).px);
                let xs: Vec<usize> = (0..a.len() / 4).filter(|i| (0..3).map(|j| a[i * 4 + j].abs_diff(b[i * 4 + j]) as u32).sum::<u32>() > 90).map(|i| i % 540).collect();
                assert!(xs.len() > 20, "{text}: nothing lit between {t0} and {t1}");
                xs.iter().sum::<usize>() as f32 / xs.len() as f32
            };
            let (early, late) = (moved(0.5, 0.8), moved(2.6, 2.9));
            assert!((early > late) == rtl && (early > 270.) == rtl, "{text}: the light at {early}, then {late}");
        }
    }

    #[test]
    fn bars_follow_the_sound() {
        // a 1 kHz tone: its band high, a far one low; silence after it falls
        let tone: Vec<[f32; 2]> = (0..48_000).map(|i| [(i as f32 * std::f32::consts::TAU * 1000. / 48_000.).sin() * 0.5; 2]).chain(std::iter::repeat_n([0.; 2], 48_000)).collect();
        let b = bands(&tone, 48_000, 30., 60, 24);
        let near = (0..24).min_by_key(|k| ((60. * 200f32.powf(*k as f32 / 23.)).ln() - 1000f32.ln()).abs().to_bits()).unwrap();
        assert!(b[15][near] > 0.8 && b[15][0] < 0.3, "{:?}", b[15]);
        assert!(b[59][near] < b[15][near]);
    }
}
