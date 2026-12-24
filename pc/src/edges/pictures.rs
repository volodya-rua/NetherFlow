// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The Pictures background (the mood menu's Background › Pictures: the page's "the Pictures background"): your own
//! pictures behind everything, full screen, the next fading in over the last, slowly zooming. Kept on this device alone —
//! copies in the profile's folder (pictures/), never synced, never uploaded; a huge one shrunk first to MOST_KEPT px on
//! its long side. Its rows, under Background while it's on: Your pictures, Picture dim, Picture blur, Picture change. The
//! backdrop's "Pictures" scene (wgsl/scenes.wgsl) draws them, from a copy of the two on screen made here, on a thread of
//! its own, for the window as it is.

use super::Msg;
use crate::gfx;
use crate::settings::{Bgq, Kind, Row};
use crate::App;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};

mod avif;
#[cfg(not(windows))]
mod gif; // (a GIF without Windows: its own reader)

pub const DIMS: &[&str] = &["Off", "Low", "Medium", "High"];
const DIM_K: [f32; 4] = [0., 0.45, 0.7, 0.85]; // (Medium: a white sky dimmed to the Cover background's ~30 %)
pub const BLURS: &[&str] = &["Off", "Soft", "Strong"];
const BLUR_PX: [f32; 3] = [0., 8., 22.];
pub const EVERY: &[&str] = &["Each song", "Every 30 s", "Every 5 min", "Never"];
const EVERY_S: [f64; 4] = [0., 30., 300., 0.];
/// The kinds of picture Windows' box offers (the page's accept="image/*", as this computer reads them).
pub(crate) const PICTURES: &str = "*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.heic;*.heif;*.avif";
/// … and of a video (the island's: island.rs).
pub(crate) const VIDEOS: &str = "*.mp4;*.m4v;*.mov;*.webm;*.mkv;*.avi;*.wmv";
const FADE: f64 = 1.6; // (the next one's fade in over the last: CSS's ease)
const ZOOM: f64 = 34.; // (1.02 to 1.12 times its size, and back: CSS's ease-in-out each way)
const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.];
const EASE_IN_OUT: [f32; 4] = [0.42, 0., 0.58, 1.];

/// A picture on screen: when it came (its fade in from then), when its zoom began, the spot it zooms toward (0...1 across
/// and down its box).
#[derive(Clone, Copy)]
struct Shown {
    at: f64,
    zoom_at: f64,
    o: [f32; 2],
}

/// What a copy is made for: its size in texels, the blur in texels, and in the page's px.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Fit {
    w: u32,
    h: u32,
    sigma: f32,
    b: f32,
}

/// The Pictures background as it is (the page's pics, picAt and its <img>s).
#[derive(Default)]
pub struct Pics {
    list: Vec<PathBuf>, // (yours, in the order added: the copies kept here — with no profile, the files themselves)
    at: usize,          // (the one shown: the page's picAt)
    on: bool,           // (Pictures is the background)
    seen: bool,         // (and on screen: not the Visualiser in its place)
    zooming: bool,
    new: Option<Shown>,           // (the one coming in, or in)
    old: Option<Shown>,           // (and the one under it while it fades in)
    atlas: Option<Arc<gfx::Pic>>, // (the two, as the scene reads them)
    moving: Option<Moving>,       // (the one coming in, if it moves: its frames, as they're made)
    made: Fit,                    // (what they were made for)
    asked: (Fit, bool),           // (the copy being made: for what, and whether it's a new picture)
    tok: u64,                     // (the copy asked for last: an older one's answer is dropped)
    busy: bool,
    next: Option<usize>,  // (one to show, once the last has faded in)
    dim: (f32, f32, f64), // (Picture dim, eased: from, to, since — the page's 0.4 s)
    timer: f64,           // (when the next one comes: Every 30 s, Every 5 min)
    picking: bool,        // (Windows' file box is open)
    undo: Option<(Vec<(PathBuf, Vec<u8>)>, f64)>, // (Clear's Undo: what it cleared — each one's place, its bytes — until its toast goes)
}

/// CSS's cubic-bezier at x (0...1): where along the curve x is, found by halving; then its y.
fn bezier(x: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    let b = |s: f32, p1: f32, p2: f32| 3. * (1. - s) * (1. - s) * s * p1 + 3. * (1. - s) * s * s * p2 + s * s * s;
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..20 {
        let m = (lo + hi) / 2.;
        if b(m, x1, x2) < x.clamp(0., 1.) {
            lo = m;
        } else {
            hi = m;
        }
    }
    b((lo + hi) / 2., y1, y2)
}

/// The copy of a picture made for a window w × h (the page's px) at ppp, blurred b px: its box's (three blurs past each
/// edge, as the page's), a texel to a pixel of the screen — fewer when blurred, four across the blur's bell being smooth
/// enough, and then 2560 across at most (a sharp one is always the window's own size: a smaller copy was stretched and
/// soft on a 3440- or 3840-wide screen).
fn fit_for(w: f32, h: f32, ppp: f32, b: f32) -> Fit {
    let (dw, dh) = ((w + 6. * b) * ppp, (h + 6. * b) * ppp);
    let s = if b > 0. { (4. / (b * ppp)).min(1.).min(2560. / dw.max(dh).max(1.)) } else { 1. };
    Fit { w: (dw * s).round().max(1.) as u32, h: (dh * s).round().max(1.) as u32, sigma: b * ppp * s, b }
}

// A picture of more than MOST_READ bytes isn't read: the image crate's own limit, which its into_decoder() — as decode()
// reads — doesn't check, and Windows' own decoders don't keep to (its GIF one reads up to 2 GB): a crafted header — a
// PNG's of 65535 × 65535, 17 GB — can't ask for more.
const MOST_READ: u64 = 512 << 20;

/// A picture read as a browser shows it: a PNG or a JPEG turned as its camera said; a WebP, GIF, HEIC or AVIF by
/// Windows' own decoders, where this computer has them — a moving AVIF they can't read, its first frame (avif.rs).
pub(crate) fn decode(bytes: &[u8]) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    let Some(mut d) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok().and_then(|r| r.into_decoder().ok()) else {
        return decode_wic(bytes).or_else(|| avif::reel(&bytes.into(), MOST_SIDE)?.frames.next().map(|f| image::DynamicImage::ImageRgba8(f.0)));
    };
    if d.total_bytes() > MOST_READ {
        return None;
    }
    let turn = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut im = image::DynamicImage::from_decoder(d).ok()?;
    im.apply_orientation(turn);
    Some(im)
}

/// A kind the image crate isn't built to read here (WebP, GIF, HEIC, AVIF…), read by Windows' Imaging Component — its
/// first frame, straight colours (a moving one's frames: wic_reel()).
// ponytail: a HEIC's turn isn't read (the page's <img> turns it)
#[cfg(windows)]
fn decode_wic(bytes: &[u8]) -> Option<image::DynamicImage> {
    unsafe {
        let (wic, d) = wic_open(bytes)?;
        wic_px(&wic, &d.GetFrame(0).ok()?, MOST_READ / 4).map(image::DynamicImage::ImageRgba8)
    }
}
#[cfg(target_os = "android")] // (Android's own decoder: android.rs)
fn decode_wic(bytes: &[u8]) -> Option<image::DynamicImage> {
    let (w, h, px) = crate::android::picture(bytes, false)?;
    image::RgbaImage::from_raw(w, h, px).map(image::DynamicImage::ImageRgba8)
}
#[cfg(not(any(windows, target_os = "android")))]
fn decode_wic(bytes: &[u8]) -> Option<image::DynamicImage> {
    gif::reel(&bytes.into(), u32::MAX, true)?.frames.next().map(|f| image::DynamicImage::ImageRgba8(f.0)) // (a GIF: its first frame)
}

/// Windows' Imaging Component, and its decoder for these bytes (which must outlive it: it reads them where they are).
#[cfg(windows)]
unsafe fn wic_open(bytes: &[u8]) -> Option<(windows::Win32::Graphics::Imaging::IWICImagingFactory, windows::Win32::Graphics::Imaging::IWICBitmapDecoder)> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // (this thread's COM, if it hasn't one)
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
    let st = wic.CreateStream().ok()?;
    st.InitializeFromMemory(bytes).ok()?;
    let d = wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
    Some((wic, d))
}

/// A frame's pixels as they're stored, straight colours — None if it has none, or more than `most`.
#[cfg(windows)]
unsafe fn wic_px(wic: &windows::Win32::Graphics::Imaging::IWICImagingFactory, fr: &windows::Win32::Graphics::Imaging::IWICBitmapFrameDecode, most: u64) -> Option<image::RgbaImage> {
    use windows::Win32::Graphics::Imaging::*;
    let cv = wic.CreateFormatConverter().ok()?;
    cv.Initialize(fr, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeMedianCut).ok()?;
    let (mut w, mut h) = (0u32, 0u32);
    cv.GetSize(&mut w, &mut h).ok()?;
    if w == 0 || h == 0 || w as u64 * h as u64 > most {
        return None;
    }
    let mut px = vec![0u8; w as usize * h as usize * 4];
    cv.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
    image::RgbaImage::from_raw(w, h, px)
}

/// A moving picture read from its start — an animated PNG, a GIF, an animated WebP or AVIF: how many frames it says it has,
/// how many times it plays (0: for ever), and its frames — each whole, as a browser shows it then, with how long
/// it's shown (s) — read one at a time, as they're asked for.
struct Reel {
    n: usize,
    plays: u32,
    frames: Box<dyn Iterator<Item = (image::RgbaImage, f64)>>,
}

/// How long a frame that says `ms` is shown: as browsers show it, 10 ms or less a tenth of a second.
fn shown_for(ms: f64) -> f64 {
    if ms <= 10. { 0.1 } else { ms / 1000. }
}

/// A moving picture's reel. None: a still one, or one that can't be read.
fn reel(bytes: &Arc<[u8]>) -> Option<Reel> {
    reel_most(bytes, MOST_SIDE)
}
fn reel_most(bytes: &Arc<[u8]>, most: u32) -> Option<Reel> {
    apng(bytes, most).or_else(|| wic_reel(bytes, most)).or_else(|| avif::reel(bytes, most))
}

/// A moving picture's frames from its start, each with how long it's shown (s), read as they're asked for (a story's
/// background: story/moving.rs) — up to 4096 across, a 4K one too: a story makes one frame at a time. None: a still
/// one, a bigger one, or one that can't be read.
pub(crate) fn frames(bytes: &Arc<[u8]>) -> Option<Box<dyn Iterator<Item = (image::RgbaImage, f64)>>> {
    reel_most(bytes, 4096).map(|r| r.frames)
}

// A moving picture's frames are made as they're shown, one waiting at most — this is a music player's background, not a
// video editor: a big one is never held whole. When all of a round's frames, made for the screen, fit in MOST_BYTES
// they're kept, so a small one is read once.
const MOST_BYTES: usize = 64 << 20;
// (and one more than MOST_SIDE across shows still, its first frame — as keep() keeps one —: a crafted screen of 65535 ×
// 65535 would be 17 GB)
const MOST_SIDE: u32 = 2560;
// (a still one kept as big as a 4K screen, so it's sharp there: once 2560, and enlarged by the graphics card on a 3440- or
// 3840-wide window)
const MOST_KEPT: u32 = 3840;

/// A moving picture's frame made for the box `f` as it's about to be shown — in a few milliseconds, where a still one's
/// careful resizing (fit_one) takes tens: its middle, as much as covers the box (object-fit: cover), premultiplied, made
/// the box's size by averaging (each texel the mean of the pixels under it) — or, smaller than the box, left its own
/// size, the graphics card enlarging it —; blurred as asked.
fn fit_frame(im: &image::RgbaImage, f: Fit) -> image::RgbaImage {
    let (pw, ph) = im.dimensions();
    let k = (f.w as f32 / pw.max(1) as f32).max(f.h as f32 / ph.max(1) as f32); // (the box's texels to a pixel of the picture)
    let (cw, ch) = ((f.w as f32 / k).round().clamp(1., pw.max(1) as f32) as u32, (f.h as f32 / k).round().clamp(1., ph.max(1) as f32) as u32);
    let mut out = image::imageops::crop_imm(im, pw.saturating_sub(cw) / 2, ph.saturating_sub(ch) / 2, cw, ch).to_image();
    for p in out.pixels_mut().filter(|p| p[3] < 255) {
        let a = p[3] as u16;
        for c in 0..3 {
            p[c] = ((p[c] as u16 * a + 127) / 255) as u8;
        }
    }
    if k < 1. {
        out = image::imageops::thumbnail(&out, f.w, f.h);
    }
    if f.sigma > 0. {
        out = image::imageops::fast_blur(&out, f.sigma * out.width() as f32 / f.w.max(1) as f32);
    }
    out
}

/// An animated WebP's frame times (its ANMF chunks', ms) and its plays (its ANIM chunk's: 0, for ever) — Windows' decoder
/// gives its frames whole, but not their times. None: not an animated WebP.
fn webp_times(b: &[u8]) -> Option<(Vec<f64>, u32)> {
    if !(b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP")) {
        return None;
    }
    let (mut i, mut t, mut plays) = (12usize, Vec::new(), 0);
    while let Some(h) = b.get(i..).filter(|h| h.len() >= 8) {
        let n = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize;
        let body = &h[8..h.len().min(n.saturating_add(8))];
        match &h[..4] {
            b"ANIM" if body.len() >= 6 => plays = u16::from_le_bytes([body[4], body[5]]) as u32,
            b"ANMF" if body.len() >= 15 => t.push(u32::from_le_bytes([body[12], body[13], body[14], 0]) as f64),
            _ => {}
        }
        i = i.saturating_add(8).saturating_add(n).saturating_add(n & 1);
    }
    (t.len() > 1).then_some((t, plays))
}

/// A GIF or an animated WebP as a browser plays it, read by Windows' own decoders: as many times as it says (a GIF's
/// count is of times again: none, once). None: a still one, or one that can't be read.
#[cfg(windows)]
fn wic_reel(bytes: &Arc<[u8]>, most: u32) -> Option<Reel> {
    use windows::core::w;
    let gif = bytes.starts_with(b"GIF8");
    let times = webp_times(bytes);
    if !gif && times.is_none() {
        return None;
    }
    unsafe {
        let (wic, d) = wic_open(bytes)?;
        let n = d.GetFrameCount().ok()? as usize;
        if n < 2 {
            return None;
        }
        let (size, plays) = if gif {
            let g = d.GetMetadataQueryReader().ok()?;
            let count = matches!(meta(&g, w!("/appext/Application")).as_deref(), Some(b"NETSCAPE2.0" | b"ANIMEXTS1.0")).then(|| meta(&g, w!("/appext/Data"))).flatten();
            let plays = match count.as_deref() {
                Some([_, 1, lo, hi, ..]) => match u16::from_le_bytes([*lo, *hi]) as u32 {
                    0 => 0,
                    c => c + 1,
                },
                _ => 1,
            };
            ((meta_num(&g, w!("/logscrdesc/Width")), meta_num(&g, w!("/logscrdesc/Height"))), plays)
        } else {
            let (mut w, mut h) = (0u32, 0u32);
            d.GetFrame(0).ok()?.GetSize(&mut w, &mut h).ok()?;
            ((w, h), times.as_ref().map_or(0, |x| x.1))
        };
        if size.0 == 0 || size.1 == 0 || size.0.max(size.1) > most {
            return None;
        }
        let frames = Wic { wic, d, _bytes: bytes.clone(), i: 0, n, size, times: times.map(|x| x.0), canvas: image::RgbaImage::new(size.0, size.1), after: None };
        Some(Reel { n, plays, frames: Box::new(frames) })
    }
}
#[cfg(not(windows))]
fn wic_reel(bytes: &Arc<[u8]>, most: u32) -> Option<Reel> {
    gif::reel(bytes, most, false) // (a GIF; an animated WebP needs a reader this build hasn't)
}

/// A GIF's or an animated WebP's frames, read by Windows one at a time. Its WebP decoder gives each whole, its times read
/// from the file (webp_times). Its GIF decoder gives each as it's stored, a part of the picture: laid here over the last
/// where it isn't clear, once the last has been shown and put away as it says (2: its part cleared; 3: put back as it
/// was before it).
#[cfg(windows)]
struct Wic {
    wic: windows::Win32::Graphics::Imaging::IWICImagingFactory,
    d: windows::Win32::Graphics::Imaging::IWICBitmapDecoder,
    _bytes: Arc<[u8]>, // (its decoder reads them where they are: let go after it)
    i: usize,
    n: usize,
    size: (u32, u32),
    times: Option<Vec<f64>>, // (a WebP's frame times, ms; None: a GIF)
    canvas: image::RgbaImage,
    after: Option<(u32, [u32; 4], Option<image::RgbaImage>)>, // (the last frame's disposal, its part, what was under it)
}

#[cfg(windows)]
impl Iterator for Wic {
    type Item = (image::RgbaImage, f64);
    fn next(&mut self) -> Option<Self::Item> {
        use windows::core::w;
        if self.i >= self.n {
            return None;
        }
        match self.after.take() {
            Some((2, [x0, y0, w, h], _)) => {
                for y in y0..(y0 + h).min(self.canvas.height()) {
                    for x in x0..(x0 + w).min(self.canvas.width()) {
                        self.canvas.put_pixel(x, y, image::Rgba([0; 4]));
                    }
                }
            }
            Some((3, _, Some(b))) => self.canvas = b,
            _ => {}
        }
        let i = self.i;
        self.i += 1;
        unsafe {
            let fr = self.d.GetFrame(i as u32).ok()?;
            let im = wic_px(&self.wic, &fr, self.size.0 as u64 * self.size.1 as u64)?; // (a part bigger than the picture isn't one of its frames)
            if let Some(t) = &self.times {
                return Some((im, shown_for(t.get(i).copied().unwrap_or(100.))));
            }
            let r = fr.GetMetadataQueryReader().ok()?;
            let (x0, y0, disposal) = (meta_num(&r, w!("/imgdesc/Left")), meta_num(&r, w!("/imgdesc/Top")), meta_num(&r, w!("/grctlext/Disposal")));
            let before = (disposal == 3).then(|| self.canvas.clone());
            for (x, y, p) in im.enumerate_pixels() {
                if p[3] > 0 && x0 + x < self.canvas.width() && y0 + y < self.canvas.height() {
                    self.canvas.put_pixel(x0 + x, y0 + y, *p);
                }
            }
            self.after = Some((disposal, [x0, y0, im.width(), im.height()], before));
            Some((self.canvas.clone(), shown_for(meta_num(&r, w!("/grctlext/Delay")) as f64 * 10.)))
        }
    }
}

/// An animated PNG's count of frames and of plays (0: for ever), from its acTL chunk — before its picture, or it's a
/// still one (None).
fn apng_count(b: &[u8]) -> Option<(usize, u32)> {
    let mut i = b.starts_with(b"\x89PNG\r\n\x1a\n").then_some(8usize)?;
    while let Some(h) = b.get(i..i + 8) {
        let n = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
        match &h[4..] {
            b"acTL" => return b.get(i + 8..i + 16).map(|d| (u32::from_be_bytes([d[0], d[1], d[2], d[3]]) as usize, u32::from_be_bytes([d[4], d[5], d[6], d[7]]))),
            b"IDAT" => return None,
            _ => i = i.checked_add(12)?.checked_add(n)?,
        }
    }
    None
}

/// An animated PNG as a browser plays it — Windows' decoder gives its first frame only: its frames from the image crate,
/// each laid over the last as its own frame control says (blended or put in, its part cleared or put back after it; a
/// picture before the first frame control, not one of its frames, left out), as many times as it says. None: a still
/// PNG, or one that can't be read (a 16-bit one gives no frames: its first shows, still).
fn apng(bytes: &Arc<[u8]>, most: u32) -> Option<Reel> {
    use image::{AnimationDecoder, ImageDecoder};
    let (n, plays) = apng_count(bytes).filter(|x| x.0 > 1)?;
    let d = image::codecs::png::PngDecoder::new(std::io::Cursor::new(bytes.clone())).ok()?;
    let size = d.dimensions();
    if size.0.max(size.1) > most {
        return None;
    }
    let frames = d.apng().ok()?.into_frames().map_while(Result::ok).map(|f| {
        let (num, den) = f.delay().numer_denom_ms();
        (f.into_buffer(), shown_for(num as f64 / den.max(1) as f64))
    });
    Some(Reel { n, plays, frames: Box::new(frames) })
}

/// A value of a picture's or a frame's, by its name in Windows' metadata: a number's bytes (least first), or a list of
/// bytes.
#[cfg(windows)]
unsafe fn meta(r: &windows::Win32::Graphics::Imaging::IWICMetadataQueryReader, name: windows::core::PCWSTR) -> Option<Vec<u8>> {
    use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PROPVARIANT};
    use windows::Win32::System::Variant::{VARENUM, VT_UI1, VT_UI2, VT_VECTOR};
    let mut v = PROPVARIANT::default();
    r.GetMetadataByName(name, &mut v).ok()?;
    let a = &v.Anonymous.Anonymous;
    let out = match a.vt {
        VT_UI1 => Some(vec![a.Anonymous.bVal]),
        VT_UI2 => Some(a.Anonymous.uiVal.to_le_bytes().to_vec()),
        t if t == VARENUM(VT_VECTOR.0 | VT_UI1.0) && !a.Anonymous.caub.pElems.is_null() => Some(std::slice::from_raw_parts(a.Anonymous.caub.pElems, a.Anonymous.caub.cElems as usize).to_vec()),
        _ => None,
    };
    let _ = PropVariantClear(&mut v);
    out
}

/// …as a number (none: 0).
#[cfg(windows)]
unsafe fn meta_num(r: &windows::Win32::Graphics::Imaging::IWICMetadataQueryReader, name: windows::core::PCWSTR) -> u32 {
    meta(r, name).map_or(0, |b| b.iter().rev().fold(0u32, |a, x| a << 8 | *x as u32))
}

/// A moving picture's frame, made for the scene: its picture (the one it fades in over above it while that shows), how
/// long it's shown (s), its place (the round, the frame), whether all its round's frames are kept, the box it was made
/// for, and what the picture says of itself (its frames, its plays).
pub struct Shot {
    pic: Arc<gfx::Pic>,
    secs: f64,
    at: (u32, usize),
    kept: bool,
    fit: Fit,
    n: usize,
    plays: u32,
}

/// What a moving picture's thread and the screen share: the box its frames are made for (the window's, as it changes),
/// and how many frames it has made.
struct Share {
    fit: Mutex<Fit>,
    made: AtomicU64,
}

// (each frame's picture for the graphics card is one of its own: never the same as another's)
static FRAME_ID: AtomicU64 = AtomicU64::new(3 << 48);

/// A moving picture played, on a thread of its own, from `from` (a round, a frame in it): each frame made for the box
/// shared (as the window is now) once the one before it has been taken for the screen — one waiting at most, so a big one
/// is never held whole, and none read while none are taken (minimised) —, the one it fades in over (`under`) above it
/// for as long as that can show (FADE); round and round as many times as it plays, the last then staying. When all of
/// a round's frames fit in `most` bytes they're kept and played again from there: a small one is read once. It ends
/// when its frames aren't wanted any more (another picture, the background left).
fn play(bytes: Arc<[u8]>, share: Arc<Share>, mut under: Option<Arc<gfx::Pic>>, from: (u32, usize), most: usize, tx: SyncSender<Shot>) {
    let Some(first) = reel(&bytes) else { return };
    let (n, plays) = (first.n, first.plays);
    let (mut first, (mut round, mut skip)) = (Some(first), from);
    let fit = || *share.fit.lock().unwrap_or_else(|e| e.into_inner());
    let (mut t, mut half) = (0., None::<((u32, u32), Vec<u8>)>); // (its time so far; the one under it, made the frames' size)
    let mut send = |fr: &image::RgbaImage, f: Fit, secs: f64, at: (u32, usize), kept: bool| {
        let ((w, h), len) = (fr.dimensions(), fr.as_raw().len());
        if t >= FADE {
            (under, half) = (None, None); // (faded in by now: the one under it shows no more)
        }
        let mut rgba = vec![0; 2 * len];
        if let Some(u) = &under {
            if half.as_ref().is_none_or(|x| x.0 != (w, h)) {
                half = Some(((w, h), under_half(Some(u), w, h)));
            }
            if let Some((_, px)) = &half {
                rgba[..len].copy_from_slice(px);
            }
        }
        rgba[len..].copy_from_slice(fr.as_raw());
        t += secs;
        share.made.fetch_add(1, Relaxed);
        let pic = Arc::new(gfx::Pic { id: FRAME_ID.fetch_add(1, Relaxed), w, h: 2 * h, rgba });
        tx.send(Shot { pic, secs, at, kept, fit: f, n, plays }).is_ok()
    };
    let mut all: Option<(Fit, Vec<(image::RgbaImage, f64)>)> = None;
    'rounds: loop {
        let mut k = 0; // (this round's frames)
        if let Some((af, a)) = all.take() {
            for (i, (fr, secs)) in a.iter().enumerate().skip(skip) {
                if fit() != af {
                    skip = i; // (the box changed: read again, on from this frame)
                    continue 'rounds;
                }
                if !send(fr, af, *secs, (round, i), true) {
                    return;
                }
            }
            k = a.len();
            all = Some((af, a));
        } else {
            let Some(r) = first.take().or_else(|| reel(&bytes)) else { return };
            let (mut keep, mut kf) = (None, Fit::default());
            for (i, (im, secs)) in r.frames.enumerate() {
                k = i + 1;
                if i < skip {
                    continue; // (made again mid-play: on from the frame it was at)
                }
                let f = fit();
                let fr = fit_frame(&im, f);
                if i == 0 {
                    (keep, kf) = ((n.saturating_mul(fr.as_raw().len()) <= most).then(Vec::new), f);
                }
                if f != kf {
                    keep = None; // (the box changed mid-round)
                }
                if !send(&fr, f, secs, (round, i), keep.is_some()) {
                    return;
                }
                if let Some(v) = &mut keep {
                    v.push((fr, secs));
                }
            }
            all = keep.filter(|v| v.len() == k && k > 1).map(|v| (kf, v));
        }
        skip = 0;
        round += 1;
        if k < 2 || plays > 0 && round >= plays {
            return; // (played out — or a round of one frame, which doesn't move: the one on screen stays)
        }
    }
}

/// A moving picture on screen: its frames as they're made (play()), and its own clock — going on only while it's on
/// screen, so minimised (or under the Visualiser) it stands still, and its thread with it.
pub struct Moving {
    rx: Receiver<Shot>,
    share: Arc<Share>,
    shown: u64, // (frames taken for the screen)
    n: usize,
    plays: u32,
    kept: bool,
    at: (u32, usize), // (the round and the frame on screen)
    clock: f64,
    due: f64,         // (when the frame on screen ends, by its clock)
    pass: (u64, f64), // (the app's pass it was last on screen in, and when)
}

impl Moving {
    /// A moving picture's frames begun on a thread of their own, from `from`: the first of them once it's made, the rest
    /// to come. None: it doesn't move, or can't be read.
    fn start(bytes: Arc<[u8]>, f: Fit, under: Option<Arc<gfx::Pic>>, from: (u32, usize)) -> Option<(Arc<gfx::Pic>, Moving)> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let share = Arc::new(Share { fit: Mutex::new(f), made: AtomicU64::new(0) });
        let s = share.clone();
        std::thread::spawn(move || play(bytes, s, under, from, MOST_BYTES, tx));
        let s = rx.recv().ok()?;
        Some((s.pic, Moving { rx, share, shown: 1, n: s.n, plays: s.plays, kept: s.kept, at: s.at, clock: 0., due: s.secs, pass: (0, 0.) }))
    }

    /// The box its frames are made for from now on (the window resized, the blur changed). False: its thread has ended
    /// (played out), and it's made again.
    fn refit(&self, f: Fit) -> bool {
        *self.share.fit.lock().unwrap_or_else(|e| e.into_inner()) = f;
        Arc::strong_count(&self.share) > 1
    }

    /// The app's pass `pass`, at `now` (s), with it on screen: its clock on by the time since the pass before — none if
    /// that one didn't show it (minimised, under the Visualiser) —, and the frame due now, if it's been made (late by its
    /// own time or more — its thread slow —, the frames timed on from now). Played out: its last for good.
    fn tick(&mut self, pass: u64, now: f64) -> Option<Shot> {
        if self.pass.0 + 1 == pass {
            self.clock += now - self.pass.1;
        }
        self.pass = (pass, now);
        if self.clock < self.due {
            return None;
        }
        match self.rx.try_recv() {
            Ok(s) => {
                self.due = if self.clock - self.due >= s.secs { self.clock } else { self.due } + s.secs;
                (self.at, self.kept, self.shown) = (s.at, s.kept, self.shown + 1);
                Some(s)
            }
            Err(TryRecvError::Empty) => None, // (not made yet: shown as soon as it is)
            Err(TryRecvError::Disconnected) => {
                self.due = f64::INFINITY;
                None
            }
        }
    }
}

/// The one a picture fades in over, made its size (w × h): `under`'s lower half — clear where there's none.
fn under_half(under: Option<&gfx::Pic>, w: u32, h: u32) -> Vec<u8> {
    match under.and_then(|u| image::RgbaImage::from_raw(u.w, u.h / 2, u.rgba[u.rgba.len() / 2..].to_vec())) {
        Some(u) if u.dimensions() == (w, h) => u.into_raw(),
        Some(u) => image::imageops::resize(&u, w, h, image::imageops::FilterType::Triangle).into_raw(),
        None => vec![0; w as usize * h as usize * 4],
    }
}

/// The copy of a picture for the scene: fitted to its box as object-fit: cover fits it — a moving one's frame of `from`,
/// its others to come (Moving) —; above it in the one picture, the one it fades in over (`under`'s lower half, made its
/// size). None: it couldn't be read. (and whether the one under it is there)
fn make(path: &Path, f: Fit, under: Option<Arc<gfx::Pic>>, id: u64, from: (u32, usize)) -> Option<(Arc<gfx::Pic>, bool, Option<Moving>)> {
    let bytes: Arc<[u8]> = std::fs::read(path).ok()?.into();
    let both = under.is_some();
    let moves = apng_count(&bytes).is_some_and(|x| x.0 > 1) || bytes.starts_with(b"GIF8") || webp_times(&bytes).is_some() || avif::moves(&bytes);
    if let Some((pic, m)) = moves.then(|| Moving::start(bytes.clone(), f, under.clone(), from)).flatten() {
        return Some((pic, both, Some(m)));
    }
    let low = fit_one(decode(&bytes)?.into_rgba8(), f);
    let mut rgba = under_half(under.as_deref(), f.w, f.h);
    rgba.extend_from_slice(&low);
    Some((Arc::new(gfx::Pic { id, w: f.w, h: 2 * f.h, rgba }), both, None))
}

/// A picture (or a frame) fitted to its box as object-fit: cover fits it (the middle of it, as much as covers the box),
/// premultiplied (its clear parts show the page's colour, as the <img>'s own background), blurred as asked.
fn fit_one(mut im: image::RgbaImage, f: Fit) -> Vec<u8> {
    for p in im.pixels_mut() {
        let a = p[3] as u16;
        for c in 0..3 {
            p[c] = ((p[c] as u16 * a + 127) / 255) as u8;
        }
    }
    let (pw, ph) = (im.width() as f32, im.height() as f32);
    let k = (f.w as f32 / pw).max(f.h as f32 / ph);
    let (cw, ch) = ((f.w as f32 / k).round().clamp(1., pw.max(1.)), (f.h as f32 / k).round().clamp(1., ph.max(1.)));
    let part = image::imageops::crop_imm(&im, ((pw - cw) / 2.).round() as u32, ((ph - ch) / 2.).round() as u32, cw as u32, ch as u32).to_image();
    let mut fit = image::imageops::resize(&part, f.w, f.h, image::imageops::FilterType::CatmullRom);
    if f.sigma > 0. {
        fit = image::imageops::fast_blur(&fit, f.sigma);
    }
    fit.into_raw()
}

/// The pictures kept in a folder, in the order they were added (their names count up).
fn listed(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| ["png", "jpg", "gif", "webp", "avif"].iter().any(|k| e == *k))).collect();
    v.sort();
    v
}

/// Your pictures added (the page's picAdd): each read, a huge one shrunk to MOST_KEPT px on its long side (a JPEG, or a PNG
/// when it has clear parts), kept in the profile's folder numbered on from the last — all of them or, if one can't be
/// written, none; with no profile (the tests), the files themselves. What was kept, how many couldn't be opened, and
/// whether keeping them failed.
fn keep(files: Vec<PathBuf>, dir: Option<PathBuf>) -> (Vec<PathBuf>, usize, bool) {
    let mut n = dir.as_deref().map_or(0, |d| listed(d).iter().filter_map(|p| p.file_stem()?.to_str()?.parse::<u64>().ok()).max().unwrap_or(0));
    let (mut kept, mut bad) = (Vec::new(), 0);
    for f in files {
        let Some((bytes, im)) = std::fs::read(&f).ok().and_then(|b| decode(&b).map(|im| (b, im))) else {
            bad += 1;
            continue;
        };
        let Some(d) = &dir else {
            kept.push(f);
            continue;
        };
        n += 1;
        let big = im.width().max(im.height()) > MOST_KEPT;
        // (a huge one shrunk — a moving one to its first frame, as the page's —; one of another kind — a still WebP, HEIC,
        // AVIF — kept as a PNG or a JPEG too; a GIF, an animated WebP, PNG or AVIF kept as it is, to move)
        let kind = match image::guess_format(&bytes) {
            Ok(image::ImageFormat::Png) => "png",
            Ok(image::ImageFormat::Jpeg) => "jpg",
            Ok(image::ImageFormat::Gif) => "gif",
            _ if webp_times(&bytes).is_some() => "webp",
            _ if avif::moves(&bytes) => "avif",
            _ => "",
        };
        let ok = if big || kind.is_empty() {
            let small = if big { im.resize(MOST_KEPT, MOST_KEPT, image::imageops::FilterType::Lanczos3) } else { im };
            if small.as_rgba8().map_or(small.color().has_alpha(), |p| p.pixels().any(|x| x[3] < 255)) {
                let to = d.join(format!("{n:06}.png"));
                (std::fs::create_dir_all(d).is_ok() && small.save_with_format(&to, image::ImageFormat::Png).is_ok()).then_some(to)
            } else {
                let to = d.join(format!("{n:06}.jpg"));
                let out = std::fs::create_dir_all(d).and_then(|_| std::fs::File::create(&to));
                out.ok().and_then(|o| image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(o), 90).encode_image(&small.to_rgb8()).ok()).map(|_| to)
            }
        } else {
            let to = d.join(format!("{n:06}.{kind}"));
            (std::fs::create_dir_all(d).is_ok() && std::fs::write(&to, &bytes).is_ok()).then_some(to)
        };
        match ok {
            Some(to) => kept.push(to),
            None => {
                for k in &kept {
                    let _ = std::fs::remove_file(k);
                }
                return (Vec::new(), bad, true);
            }
        }
    }
    (kept, bad, false)
}

/// Where a picture zooms toward: 10 to 90 % across and down its box, a spot of its own.
fn spot(n: u64) -> [f32; 2] {
    let mut x = (n ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)) | 1;
    let mut r = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 40) as f32 / (1u64 << 24) as f32
    };
    [0.1 + 0.8 * r(), 0.1 + 0.8 * r()]
}

/// Windows' own box for opening files: of one kind (its name, its patterns: "*.png;*.jpg"), as many as you like. The
/// ones picked.
#[cfg(windows)]
pub(crate) fn file_box(name: &str, spec: &str) -> Vec<PathBuf> {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let out = unsafe { picked(name, spec) }.unwrap_or_default(); // (closed with none picked: an error, and none)
    if com {
        unsafe { CoUninitialize() };
    }
    out
}
#[cfg(windows)]
unsafe fn picked(name: &str, spec: &str) -> windows::core::Result<Vec<PathBuf>> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
    let (name, spec) = (HSTRING::from(name), HSTRING::from(spec));
    d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }])?;
    d.Show(None)?;
    let items = d.GetResults()?;
    let mut out = Vec::new();
    for i in 0..items.GetCount()? {
        let name = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
        if let Ok(s) = name.to_string() {
            out.push(PathBuf::from(s));
        }
        CoTaskMemFree(Some(name.0 as *const _));
    }
    Ok(out)
}
// (Linux: the desktop's own box, the XDG portal's — island/lin.rs)
#[cfg(target_os = "linux")]
pub(crate) fn file_box(name: &str, spec: &str) -> Vec<PathBuf> {
    crate::island::lin::open_files(name, spec)
}
// (Android: its own file box, what's picked copied into the app's folder — Files.kt)
#[cfg(target_os = "android")]
pub(crate) fn file_box(_: &str, spec: &str) -> Vec<PathBuf> {
    crate::android::pick(spec)
}
#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
pub(crate) fn file_box(_: &str, _: &str) -> Vec<PathBuf> {
    Vec::new()
}

impl App {
    /// (the start) Your pictures kept here, and the one last shown.
    pub(super) fn pictures_start(&mut self) {
        if let Some(d) = self.store.dir() {
            self.edges.pics.list = listed(&d.join("pictures"));
        }
        self.edges.pics.at = self.store.get("netherflow.picat").parse().unwrap_or(0);
    }

    /// The picture Pictures shows now, if you've any (a story's background: story.rs).
    pub(crate) fn picture_now(&self) -> Option<String> {
        let p = &self.edges.pics;
        p.list.get(p.at).or(p.list.first()).map(|f| f.to_string_lossy().into_owned())
    }

    fn pic_k(&self, key: &str, names: &[&str], or: usize) -> usize {
        names.iter().position(|n| *n == self.store.get(key)).unwrap_or(or)
    }
    fn pic_dim(&self) -> usize {
        self.pic_k("netherflow.picdim", DIMS, 2)
    }
    fn pic_blur(&self) -> usize {
        self.pic_k("netherflow.picblur", BLURS, 0)
    }
    fn pic_every(&self) -> usize {
        self.pic_k("netherflow.picevery", EVERY, 0)
    }
    fn pic_dim_now(&self) -> f32 {
        let (from, to, since) = self.edges.pics.dim;
        from + (to - from) * bezier(((self.t - since) / 0.4) as f32, EASE)
    }

    /// A frame of the backdrop while Pictures is the background (screen.rs, as it's laid): picked or left; the one on
    /// screen and the one fading out from under it, for the scene; the next asked for once the last has faded in; the one
    /// there made again for a new size or blur; the dim eased.
    pub fn pictures_frame(&mut self, bg: &str, pic: &mut Option<Arc<gfx::Pic>>, g: &mut gfx::Globals, w: f32, h: f32, ppp: f32) {
        let (now, t) = (self.flow, self.t); // (a pause may stop them going round, a fade never: paused.rs)
        if self.edges.pics.undo.as_ref().is_some_and(|u| t > u.1) {
            self.edges.pics.undo = None; // (Clear's toast gone: what it cleared, let go)
        }
        let on = bg == "Pictures";
        if on != self.edges.pics.on {
            // (picked or left, whichever way: left, it's gone, its memory with it; picked, the one last shown fades in)
            self.edges.pics.on = on;
            self.pics_drop();
            if on {
                let d = DIM_K[self.pic_dim()];
                self.edges.pics.dim = (d, d, t);
                self.pics_plan();
                if !self.edges.pics.list.is_empty() {
                    self.edges.pics.next = Some(self.edges.pics.at);
                } else if self.panel == Some(crate::Panel::Moods) {
                    self.pictures_pick(); // (just picked in the mood menu, with none kept yet: Windows' own box at once)
                }
            }
        }
        if !on {
            return;
        }
        let q = self.bgq();
        let (zoom, frozen) = (!(self.still || q.still || q.name == "Low" || !crate::cursor::motion()), self.still || q.still); // (the page's grain-still: no zoom at Off or Low, or with Windows' animations off)
        let seen = !(self.view() == "Visualiser" && !self.home && self.pl.current.is_some());
        let (fit, every, beat, dim) = (fit_for(w, h, ppp, BLUR_PX[self.pic_blur()]), EVERY_S[self.pic_every()], self.bg_beat(), self.pic_dim_now());
        let p = &mut self.edges.pics;
        // (under the Visualiser it isn't shown; shown again, the one on screen fades in and zooms afresh, as the page's
        // <img> does when its box is shown again)
        if seen && !p.seen {
            if let Some(s) = &mut p.new {
                (s.at, s.zoom_at) = (now, now);
            }
            p.old = None;
        }
        p.seen = seen;
        if zoom != p.zooming {
            p.zooming = zoom;
            for s in [&mut p.new, &mut p.old].into_iter().flatten() {
                s.zoom_at = now; // (the zoom begun afresh, as the page's animation)
            }
        }
        // Picture change, every so often: the next
        if every > 0. && p.list.len() > 1 && now >= p.timer {
            p.timer = now + every;
            p.next = Some(p.at + 1);
        }
        let fading = p.new.is_some_and(|s| now - s.at < FADE);
        if !fading {
            p.old = None;
        }
        if fading || p.busy || p.next.is_some() {
            self.flow_hold = self.flow_hold.max(t + 0.3);
        }
        // (the one there for a new size or blur: made again — a moving one's next frames made for it, unless it's played out)
        let ask = match (p.busy, p.next.filter(|_| !fading)) {
            (true, _) => None,
            (false, Some(i)) => Some((i, true)),
            (false, None) => (p.atlas.is_some() && p.made != fit && !p.moving.as_ref().is_some_and(|m| m.refit(fit))).then_some((p.at, false)),
        };
        if let Some((i, fresh)) = ask {
            if fresh {
                self.edges.pics.next = None;
            }
            self.pics_ask(i, fit, fresh);
        }
        if seen {
            self.pics_move(now);
        }
        // for the scene (f: the one coming in — its spot, its zoom, how far in; c0.w, c1.w, c2.w: the one under it, its
        // zoom 0 for none; drift: the blur; calm: the dim)
        let p = &self.edges.pics;
        let z = |s: &Shown| {
            let u = (now - s.zoom_at) / ZOOM % 2.;
            if zoom { 1.02 + 0.1 * bezier((if u > 1. { 2. - u } else { u }) as f32, EASE_IN_OUT) } else { 1. }
        };
        *pic = p.atlas.clone().filter(|_| p.new.is_some());
        if let (Some(n), true) = (p.new, pic.is_some()) {
            g.f = [n.o[0], n.o[1], z(&n), bezier(((now - n.at) / FADE) as f32, EASE)];
            let o = p.old.map_or([0.; 3], |o| [o.o[0], o.o[1], z(&o)]);
            (g.c0[3], g.c1[3], g.c2[3]) = (o[0], o[1], o[2]);
        }
        (g.pic, g.drift, g.calm) = (pic.is_some() as u8 as f32, p.made.b, dim);
        if !beat {
            g.kick = 0.; // (it swells with the beat only when the Background beat is on, as the cover does)
        }
        if frozen && (fading || t - p.dim.2 < 0.4) {
            self.drawn[0][0] = -1.; // (a still backdrop: drawn again while it fades)
        }
    }

    /// The backdrop's quality while your pictures are on screen: drawn as sharp as the screen, as the page's <img>; the
    /// rest of the quality as it is.
    pub fn pictures_q(&self, q: &Bgq, bg: &str, vis: bool) -> Bgq {
        if bg == "Pictures" && !vis {
            Bgq { res: 1., max_px: f32::INFINITY, dpr: f32::INFINITY, ..*q }
        } else {
            Bgq { ..*q }
        }
    }

    /// Picture i's copy for the screen, made on a thread of its own: a new one (fading in over the one there), or the
    /// one there made again (a new size, a new blur).
    fn pics_ask(&mut self, i: usize, fit: Fit, fresh: bool) {
        let p = &mut self.edges.pics;
        if p.list.is_empty() {
            return;
        }
        p.at = i % p.list.len();
        (p.tok, p.busy, p.asked) = (p.tok + 1, true, (fit, fresh));
        let (path, tok, under) = (p.list[p.at].clone(), p.tok, p.atlas.clone().filter(|_| fresh && p.new.is_some()));
        // (a moving one made again — played out, its thread gone —: on from its frame)
        // ponytail: its frames up to there are read again (a long one: a while); keep its last frame's own if that shows
        let from = p.moving.as_ref().filter(|_| !fresh).map_or((0, 0), |m| m.at);
        self.store.set("netherflow.picat", if p.at == 0 { String::new() } else { p.at.to_string() });
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let made = make(&path, fit, under, (1 << 48) + tok, from);
            let _ = tx.send(crate::Msg::Edges(Msg::Made(tok, made)));
            ctx.request_repaint();
        });
    }

    /// A moving one on screen: its next frame once it's due (Moving::tick), put in the scene's picture — drawn again with
    /// it —, and a frame drawn when the one after is due.
    fn pics_move(&mut self, now: f64) {
        let n = self.n;
        let p = &mut self.edges.pics;
        let Some(m) = &mut p.moving else { return };
        let shot = m.tick(n, now);
        if m.due.is_finite() {
            self.ctx.request_repaint_after(std::time::Duration::from_secs_f64((m.due - m.clock).max(1. / 60.)));
        }
        if let Some(s) = shot {
            (p.atlas, p.made) = (Some(s.pic), s.fit);
            self.drawn[0][0] = -1.; // (a still backdrop: drawn again with it)
        }
    }

    /// A copy made (Msg::Made): on screen — a new one fading in over the one there, or the one there as it was.
    pub(super) fn pictures_made(&mut self, tok: u64, made: Option<(Arc<gfx::Pic>, bool, Option<Moving>)>) {
        let now = self.flow;
        let p = &mut self.edges.pics;
        if tok != p.tok {
            return; // (another asked for since, or the background left)
        }
        p.busy = false;
        let (fit, fresh) = p.asked;
        let Some((atlas, both, moves)) = made else {
            if !fresh {
                p.made = fit; // (the one there unreadable now: not asked for again till the size changes)
            }
            return; // (unreadable: the one there stays, as the page's)
        };
        if fresh {
            p.old = p.new.filter(|_| both);
            p.new = Some(Shown { at: now, zoom_at: now, o: spot(tok) });
        } else {
            p.old = None; // ponytail: made again mid-fade (a resize), the one under it goes at once
        }
        // ponytail: a moving one fading out from under the next stands at the frame it was at (the page's keeps moving
        // for its 1.6 s fade)
        (p.made, p.atlas, p.moving) = (fit, Some(atlas), moves);
        if let Some(m) = &mut p.moving {
            m.pass = (self.n, now); // (its clock from now)
        }
        self.drawn[0][0] = -1.; // (a still backdrop: drawn again with it)
    }

    /// None shown (the page's picDrop): the mood's gradient, nothing being made.
    fn pics_drop(&mut self) {
        let p = &mut self.edges.pics;
        (p.tok, p.busy, p.new, p.old, p.atlas, p.next, p.moving) = (p.tok + 1, false, None, None, None, None, None);
        self.drawn[0][0] = -1.;
    }

    /// Picture change, every so often: the next that long from now (the page's picPlan).
    fn pics_plan(&mut self) {
        self.edges.pics.timer = self.flow + EVERY_S[self.pic_every()];
    }

    /// (a song begins) Picture change, Each song: the next.
    pub(super) fn pictures_song(&mut self) {
        let each = self.pic_every() == 0;
        let p = &mut self.edges.pics;
        if p.on && each && p.list.len() > 1 {
            p.next = Some(p.at + 1);
        }
    }

    /// Windows' own box, to choose your pictures (the page opens the system's picker): on a thread of its own, the app
    /// carrying on meanwhile; one at a time. Never in a test run (off the screen, a box would open on it).
    pub(super) fn pictures_pick(&mut self) {
        if self.o.offscreen {
            self.say("Your pictures: Windows' file box isn't opened in a test");
            return;
        }
        if std::mem::replace(&mut self.edges.pics.picking, true) {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let files = file_box("Pictures", PICTURES);
            let _ = tx.send(crate::Msg::Edges(Msg::Picked(files)));
            ctx.request_repaint();
        });
    }

    /// Pictures given to keep (Windows' box, or the tests' --do pictures:a.png|b.png), read and kept on a thread of their
    /// own — one at a time, one picture's memory at once.
    pub(crate) fn pictures_add(&mut self, files: Vec<PathBuf>) {
        self.edges.pics.picking = false;
        if files.is_empty() {
            return;
        }
        let n = files.len();
        self.toast = Some((if n > 1 { format!("Adding {n} pictures…") } else { "Adding your picture…".to_string() }, self.t, self.t + 30.));
        let (dir, tx, ctx) = (self.store.dir().map(|d| d.join("pictures")), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let (kept, bad, failed) = keep(files, dir);
            let _ = tx.send(crate::Msg::Edges(Msg::Added(kept, bad, failed)));
            ctx.request_repaint();
        });
    }

    /// Pictures kept (Msg::Added): the first of them shown, in the page's words.
    pub(super) fn pictures_added(&mut self, kept: Vec<PathBuf>, bad: usize, failed: bool) {
        if failed {
            return self.say("Couldn't keep the pictures on this device: is it full?");
        }
        if kept.is_empty() {
            return self.say(if bad > 1 { "Those pictures couldn't be opened here" } else { "That picture couldn't be opened here" });
        }
        let ok = kept.len();
        self.gallery_kept(kept.first()); // (one from the Gallery: its copy remembered, gallery.rs)
        let p = &mut self.edges.pics;
        if p.on {
            p.next = Some(p.list.len());
        }
        p.list.extend(kept);
        self.pics_plan();
        self.say(format!("{} added{}, kept on this device only", if ok > 1 { format!("{ok} pictures") } else { "Your picture".to_string() }, if bad > 0 { format!(" ({bad} couldn't be opened)") } else { String::new() }));
    }

    /// One of yours, kept here already, shown next (the Gallery's, taken again: gallery.rs). False: it isn't kept.
    pub(crate) fn pictures_show(&mut self, f: &Path) -> bool {
        let p = &mut self.edges.pics;
        let Some(i) = p.list.iter().position(|x| x == f) else { return false };
        if p.on {
            p.next = Some(i);
        } else {
            p.at = i;
            self.store.set("netherflow.picat", if i == 0 { String::new() } else { i.to_string() });
        }
        true
    }

    /// Clear: the copies kept here deleted — with no profile, your own files were only shown, and are never touched;
    /// its toast offers Undo for its 6 s, as the page's (what was cleared held till then).
    fn pictures_clear(&mut self) {
        let here = self.store.dir().map(|d| d.join("pictures"));
        let list = std::mem::take(&mut self.edges.pics.list);
        let ours = |f: &PathBuf| here.as_deref().is_some_and(|d| f.parent() == Some(d));
        let old: Vec<(PathBuf, Vec<u8>)> = list.iter().map(|f| (f.clone(), if ours(f) { std::fs::read(f).unwrap_or_default() } else { Vec::new() })).collect();
        let left: Vec<PathBuf> = list.into_iter().filter(|f| ours(f) && std::fs::remove_file(f).is_err() && f.exists()).collect();
        if !left.is_empty() {
            self.edges.pics.list = left;
            return self.say("Couldn't clear the pictures");
        }
        self.edges.pics.at = 0;
        self.store.set("netherflow.picat", "");
        self.pics_drop();
        self.pics_plan();
        let n = old.len();
        self.toast = Some((if n > 1 { "Your pictures are cleared from this device" } else { "Your picture is cleared from this device" }.to_string(), self.t, self.t + 6.));
        self.edges.pics.undo = Some((old, self.t + 6.));
    }

    /// Undo, on Clear's toast (the page's picSave of what it cleared): those pictures kept here again, the first of
    /// them shown — or none, if they can't be written, and it says so.
    pub(super) fn pictures_undo(&mut self) {
        let Some((old, _)) = self.edges.pics.undo.take() else { return };
        self.toast = None;
        let (mut back, mut wrote) = (Vec::new(), Vec::new());
        for (f, b) in old {
            if !b.is_empty() {
                if f.parent().map_or(true, |d| std::fs::create_dir_all(d).and_then(|_| std::fs::write(&f, &b)).is_err()) {
                    for w in wrote {
                        let _ = std::fs::remove_file(w);
                    }
                    return self.say("Couldn't bring them back");
                }
                wrote.push(f.clone());
            }
            back.push(f);
        }
        let p = &mut self.edges.pics;
        if p.on {
            p.next = Some(p.list.len());
        }
        p.list.extend(back);
        self.pics_plan();
    }

    /// The toast's button while it's Clear's (screen.rs draws it: the page's .toast-act): Undo.
    pub fn edges_toast_act(&self, until: f64) -> Option<(&'static str, crate::Act)> {
        self.edges.pics.undo.as_ref().filter(|u| u.1 == until).map(|_| ("Undo", crate::Act::Edges(super::Act::Undo)))
    }

    /// A choice on one of its rows (false: not one of them).
    pub(super) fn pictures_set(&mut self, label: &str, v: &str) -> bool {
        let (key, names, def) = match label {
            "Your pictures" => {
                if v == "Gallery" {
                    self.gallery_open(0); // (the user's own backgrounds, to take: gallery.rs)
                } else if v == "Clear" {
                    self.pictures_clear();
                } else {
                    self.pictures_pick();
                }
                return true;
            }
            "Picture dim" => ("netherflow.picdim", DIMS, "Medium"),
            "Picture blur" => ("netherflow.picblur", BLURS, "Off"), // (the one there made again, by the next frame)
            "Picture change" => ("netherflow.picevery", EVERY, "Each song"),
            _ => return false,
        };
        if !names.contains(&v) {
            return false;
        }
        let was = self.pic_dim_now();
        self.store.set(key, if v == def { "" } else { v });
        match label {
            "Picture dim" => self.edges.pics.dim = (was, DIM_K[self.pic_dim()], self.t),
            "Picture change" => self.pics_plan(),
            _ => {}
        }
        true
    }

    /// The mood menu's rows, with your pictures' own under Background while it's Pictures (the page's MOOD_HOOKS row).
    pub fn pictures_rows(&self, mut rows: Vec<Row>) -> Vec<Row> {
        if self.background() != "Pictures" {
            return rows;
        }
        let n = self.edges.pics.list.len();
        let row = |label: &'static str, names: &'static [&'static str], cur: &str, note: String| Row { label, kind: Kind::Seg(names), cur: cur.to_string(), note, live: true, soon: vec![] };
        let choose: &'static [&'static str] = if n > 0 { &["Choose…", "Gallery", "Clear"] } else { &["Choose…", "Gallery"] };
        let kept = if n > 0 { format!("{n} kept") } else { "Kept".to_string() };
        let mine = [
            Some(row("Your pictures", choose, "", format!("{kept} on this device only, never uploaded or synced."))),
            Some(row("Picture dim", DIMS, DIMS[self.pic_dim()], "Darker, so the lyrics stay easy to read.".to_string())),
            Some(row("Picture blur", BLURS, BLURS[self.pic_blur()], "The picture out of focus, behind the words.".to_string())),
            (n > 1).then(|| row("Picture change", EVERY, EVERY[self.pic_every()], "When the next picture fades in.".to_string())),
        ];
        let at = rows.iter().position(|r| r.label == "Background").map_or(0, |i| i + 1);
        rows.splice(at..at, mine.into_iter().flatten());
        rows
    }

    /// Its line in the tests' log: how many are kept, whether it's the background, which is shown, its rows; a moving
    /// one's frames (how many, their size, how many times they play, the one shown; how many its thread has made and the
    /// screen has shown, and whether they're all kept or made as they're shown; its own clock: how long it's been shown).
    pub(super) fn pictures_log(&self) -> String {
        let p = &self.edges.pics;
        let moving = p.moving.as_ref().zip(p.atlas.as_ref()).map_or(String::new(), |(m, a)| {
            let kept = if m.kept { "all kept" } else { "made as shown" };
            format!(" | frames {} of {}x{} plays {} | frame {} | made {} | shown {} | {kept} | clock {:.2}", m.n, a.w, a.h / 2, m.plays, m.at.1, m.share.made.load(Relaxed), m.shown, m.clock)
        });
        format!(
            "   pictures {} | on {} | at {} | shown {} | dim {} | blur {} | change {}{moving}",
            p.list.len(),
            p.on,
            p.at,
            p.new.is_some() && p.atlas.is_some(),
            DIMS[self.pic_dim()],
            BLURS[self.pic_blur()],
            EVERY[self.pic_every()]
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_fits_and_fades_as_the_pages() {
        // (CSS's curves: ease-in-out halfway is halfway; ease is past it)
        assert!((bezier(0.5, EASE_IN_OUT) - 0.5).abs() < 1e-4 && (bezier(0., EASE)).abs() < 1e-4 && (bezier(1., EASE) - 1.).abs() < 1e-4);
        assert!((bezier(0.5, EASE) - 0.8024).abs() < 2e-3);
        // (sharp: a texel a pixel; blurred: the box three blurs past each edge, four texels across the blur's bell)
        assert_eq!(fit_for(1280., 800., 1., 0.), Fit { w: 1280, h: 800, sigma: 0., b: 0. });
        let f = fit_for(1280., 800., 1., 8.);
        assert_eq!((f.w, f.h, f.sigma), (664, 424, 4.));
        assert!(fit_for(3840., 2160., 1., 0.).w == 3840, "a sharp one is the window's own size, a 4K one too");
        assert!(fit_for(3840., 2160., 2., 8.).w <= 2560, "a blurred one never more than 2560 across");
        // (a wide picture in a tall box: its middle, the box's shape; premultiplied; the one under it kept above)
        let dir = std::env::temp_dir().join(format!("netherflow-pics-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let at = dir.join("wide.png");
        let mut im = image::RgbaImage::new(40, 10);
        for (x, _, p) in im.enumerate_pixels_mut() {
            *p = image::Rgba(if x < 15 { [255, 0, 0, 255] } else if x < 25 { [0, 255, 0, 128] } else { [0, 0, 255, 255] });
        }
        im.save(&at).unwrap();
        let (one, _, _) = make(&at, Fit { w: 10, h: 20, sigma: 0., b: 0. }, None, 1, (0, 0)).unwrap();
        assert_eq!((one.w, one.h, one.rgba.len()), (10, 40, 10 * 40 * 4));
        let px = |p: &gfx::Pic, x: usize, y: usize| p.rgba[(y * p.w as usize + x) * 4..][..4].to_vec();
        assert_eq!(px(&one, 5, 30), [0, 128, 0, 128], "the middle (green, half clear), premultiplied");
        assert_eq!(px(&one, 5, 5), [0, 0, 0, 0], "nothing under it yet");
        let (two, both, _) = make(&at, Fit { w: 10, h: 20, sigma: 0., b: 0. }, Some(one), 2, (0, 0)).unwrap();
        assert!(both && px(&two, 5, 10) == [0, 128, 0, 128], "the last one above it");
        // (kept: copied as they are, numbered on; one that isn't a picture counted, not kept)
        let bad = dir.join("not.png");
        std::fs::write(&bad, b"not a picture").unwrap();
        let (kept, n_bad, failed) = keep(vec![at.clone(), bad, at.clone()], Some(dir.join("kept")));
        assert_eq!((kept.len(), n_bad, failed), (2, 1, false));
        assert_eq!(listed(&dir.join("kept")), kept);
        assert!(kept[1].ends_with("000002.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // a WebP, a GIF and an AVIF (red on the left, blue on the right) read by Windows' own decoders — kept as a PNG or a
    // JPEG, as the profile's folder lists them (an AVIF under 16 pixels a side isn't read by Windows' HEIF decoder)
    #[cfg(windows)]
    #[test]
    fn other_kinds_of_picture_are_read_by_windows() {
        let kinds = [("webp", &include_bytes!("../../tests/pic.webp")[..], (8, 6)), ("gif", include_bytes!("../../tests/pic.gif"), (8, 6)), ("avif", include_bytes!("../../tests/pic.avif"), (16, 16))];
        for (kind, bytes, size) in kinds {
            let im = decode(bytes).unwrap_or_else(|| panic!("{kind}: not read")).into_rgba8();
            let near = |p: &image::Rgba<u8>, c: [u8; 3]| p.0[..3].iter().zip(c).all(|(a, b)| a.abs_diff(b) < 48) && p[3] == 255; // (an AVIF is lossy: near enough)
            let (w, h) = im.dimensions();
            assert!((w, h) == size && near(im.get_pixel(w / 8, h / 2), [255, 0, 0]) && near(im.get_pixel(w - 1 - w / 8, h / 2), [0, 0, 255]), "{kind}: {w}x{h} {:?}", im.get_pixel(w / 8, h / 2));
        }
        let dir = std::env::temp_dir().join(format!("netherflow-kinds-{}", std::process::id()));
        let at = dir.join("pic.webp");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(&at, include_bytes!("../../tests/pic.webp")).unwrap();
        let (kept, bad, failed) = keep(vec![at], Some(dir.join("kept")));
        assert!(!failed && bad == 0 && kept.len() == 1 && kept[0].ends_with("000001.jpg"), "{kept:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_moving_pictures_frames_are_made_as_shown_and_timed_by_its_own_clock() {
        // (made for the box as it's shown: a big one averaged down to the box's size; a small one its own pixels, the
        // graphics card enlarging it — premultiplied, blurred with it)
        let big = image::RgbaImage::from_pixel(1920, 1080, image::Rgba([200, 100, 50, 255]));
        let fr = fit_frame(&big, Fit { w: 1280, h: 800, sigma: 0., b: 0. });
        assert_eq!((fr.dimensions(), fr.get_pixel(640, 400).0), ((1280, 800), [200, 100, 50, 255]));
        let small = image::RgbaImage::from_pixel(12, 8, image::Rgba([255, 0, 0, 128]));
        let fr = fit_frame(&small, Fit { w: 1280, h: 800, sigma: 8., b: 8. });
        assert_eq!((fr.dimensions(), fr.get_pixel(6, 4).0), ((12, 8), [128, 0, 0, 128]));
        // (each frame for its own time, by its own clock — on only while it's on screen: a gap in the passes, minimised,
        // stops it —; late, the frames timed on from then; played out, its last for good)
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        for (k, secs) in [(1, 0.5), (2, 0.125), (3, 0.125)] {
            let pic = Arc::new(gfx::Pic { id: k as u64, w: 1, h: 2, rgba: vec![0; 8] });
            tx.send(Shot { pic, secs, at: (0, k), kept: true, fit: Fit::default(), n: 4, plays: 1 }).unwrap();
        }
        drop(tx);
        let share = Arc::new(Share { fit: Mutex::new(Fit::default()), made: AtomicU64::new(4) });
        let mut m = Moving { rx, share, shown: 1, n: 4, plays: 1, kept: true, at: (0, 0), clock: 0., due: 0.25, pass: (10, 5.) };
        let mut at = |pass: u64, now: f64| m.tick(pass, now).map(|s| s.at.1);
        assert_eq!(at(11, 5.125), None, "its first frame for its 0.25 s");
        assert_eq!(at(12, 5.25), Some(1));
        assert_eq!(at(20, 9.), None, "minimised for 3.75 s: its clock stood still");
        assert_eq!(at(21, 9.5), Some(2), "on again: 0.5 s later");
        assert_eq!(at(22, 11.5), Some(3), "2 s late: the next, timed from now");
        assert_eq!(at(23, 11.5625), None);
        assert_eq!(at(24, 11.625), None, "played out");
        assert!(m.due == f64::INFINITY && m.at == (0, 3) && m.shown == 4);
        // (an animated WebP's own times and plays; a still one, or not one: none)
        assert_eq!(webp_times(include_bytes!("../../tests/pic-moving.webp")), Some((vec![100., 250., 400.], 3)));
        assert_eq!(webp_times(include_bytes!("../../tests/pic.webp")), None);
        assert_eq!(webp_times(b"RIFF\x04\x00\x00\x00WEBPANMF\xff\xff\xff\xff"), None, "a chunk longer than the file");
    }

    // tests/pic-moving.gif (12 x 8: red | blue; a green square — its corner clear — cleared after it; a white one; a
    // yellow corner put back after it; a black dot), read by Windows' decoder and laid as a browser lays it; and
    // tests/pic-moving.webp (Windows gives its frames whole); both kept as they are, to move
    #[cfg(windows)]
    #[test]
    fn a_gif_and_an_animated_webp_move_as_a_browser_plays_them() {
        let gif: Arc<[u8]> = include_bytes!("../../tests/pic-moving.gif")[..].into();
        let rl = wic_reel(&gif, MOST_SIDE).expect("read");
        assert_eq!((rl.n, rl.plays), (5, 0));
        let frames: Vec<_> = rl.frames.collect();
        assert!(frames.len() == 5 && frames.iter().map(|f| f.1).zip([0.1, 0.2, 0.1, 0.1, 0.3]).all(|(a, b)| (a - b).abs() < 1e-9), "10 ms or less shown 100 ms");
        let px = |k: usize, x: u32, y: u32| frames[k].0.get_pixel(x, y).0;
        let (r, b, g, w, y, k, clear) = ([255, 0, 0, 255], [0, 0, 255, 255], [0, 200, 0, 255], [255; 4], [255, 220, 0, 255], [0, 0, 0, 255], [0; 4]);
        assert_eq!([px(0, 0, 3), px(0, 6, 3)], [r, b]);
        assert_eq!([px(1, 6, 3), px(1, 9, 5), px(1, 0, 3)], [g, b, r], "a part laid at its place, its clear pixel leaving what's under it");
        assert_eq!([px(2, 6, 3), px(2, 9, 5), px(2, 0, 0), px(2, 5, 3)], [clear, clear, w, r], "the green's place cleared after it");
        assert_eq!(px(3, 10, 6), y);
        assert_eq!([px(4, 10, 6), px(4, 0, 7), px(4, 0, 0)], [b, k, w], "the yellow put back as it was before it");
        // (a count of n plays n + 1 times; none, once)
        let at = gif.windows(13).position(|x| x == b"NETSCAPE2.0\x03\x01").unwrap() + 13;
        let mut twice = gif.to_vec();
        twice[at] = 2;
        assert_eq!(wic_reel(&twice.into(), MOST_SIDE).unwrap().plays, 3);
        let mut once = gif.to_vec();
        once[at - 13..at - 2].copy_from_slice(b"SOMEONE_1.0"); // (another program's block, not a count)
        assert_eq!(wic_reel(&once.into(), MOST_SIDE).unwrap().plays, 1);
        // (the WebP: whole frames, its own times)
        let webp: Arc<[u8]> = include_bytes!("../../tests/pic-moving.webp")[..].into();
        let rl = wic_reel(&webp, MOST_SIDE).expect("read");
        assert_eq!((rl.n, rl.plays), (3, 3));
        let frames: Vec<_> = rl.frames.collect();
        let wpx = |k: usize, x: u32, y: u32| frames[k].0.get_pixel(x, y).0;
        assert!(frames.len() == 3 && frames[2].0.width() == 32 && (frames[1].1 - 0.25).abs() < 1e-9);
        assert_eq!([wpx(2, 22, 12), wpx(2, 3, 3), wpx(2, 0, 0)], [[0, 255, 0, 255], [0, 0, 255, 255], [255, 0, 0, 255]]);
        assert!(wic_reel(&include_bytes!("../../tests/pic.gif")[..].into(), MOST_SIDE).is_none(), "a still GIF doesn't move");
        // (made: its first frame below the one it fades in over — made its size —, its others to come; kept as it is)
        let dir = std::env::temp_dir().join(format!("netherflow-moving-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let (g, wp) = (dir.join("a.gif"), dir.join("b.webp"));
        std::fs::write(&g, &gif).unwrap();
        std::fs::write(&wp, &webp).unwrap();
        let under = gfx::Pic { id: 1, w: 4, h: 4, rgba: [[9u8; 4]; 16].concat() };
        let (pic, both, moves) = make(&g, Fit { w: 1280, h: 800, sigma: 0., b: 0. }, Some(Arc::new(under)), 2, (0, 0)).unwrap();
        assert!(both && moves.is_some_and(|m| m.n == 5));
        assert_eq!((pic.w, pic.h, &pic.rgba[..4], &pic.rgba[pic.rgba.len() / 2..][..4]), (12, 16, &[9u8; 4][..], &r[..]));
        let (kept, bad, failed) = keep(vec![g, wp], Some(dir.join("kept")));
        assert!(!failed && bad == 0, "{kept:?}");
        assert!(kept[0].ends_with("000001.gif") && kept[1].ends_with("000002.webp") && listed(&dir.join("kept")) == kept, "{kept:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // tests/pic-moving.png, an animated PNG (12 x 8, the GIF's frames: red | blue; a green square — its corner clear —
    // blended over, cleared after it; a white one; a yellow corner put back after it; a black dot; played twice; its
    // times 1/10 s, none, 1/5 s, 5/0 s — 5/100 —, 3/10 s), laid as a browser lays it; a still PNG doesn't move
    #[test]
    fn an_animated_png_moves_as_a_browser_plays_it() {
        let png: Arc<[u8]> = include_bytes!("../../tests/pic-moving.png")[..].into();
        let rl = apng(&png, MOST_SIDE).expect("read");
        assert_eq!((rl.n, rl.plays), (5, 2));
        let frames: Vec<_> = rl.frames.collect();
        assert!(frames.len() == 5 && frames.iter().map(|f| f.1).zip([0.1, 0.1, 0.2, 0.05, 0.3]).all(|(a, b)| (a - b).abs() < 1e-9), "none shown 100 ms");
        let px = |k: usize, x: u32, y: u32| frames[k].0.get_pixel(x, y).0;
        let (r, b, g, w, y, k, clear) = ([255, 0, 0, 255], [0, 0, 255, 255], [0, 200, 0, 255], [255; 4], [255, 220, 0, 255], [0, 0, 0, 255], [0; 4]);
        assert_eq!([px(0, 0, 3), px(0, 6, 3)], [r, b]);
        assert_eq!([px(1, 6, 3), px(1, 8, 5), px(1, 0, 3)], [g, b, r], "blended over: its clear pixel leaves what's under it");
        assert_eq!([px(2, 6, 3), px(2, 8, 5), px(2, 0, 0), px(2, 4, 3)], [clear, clear, w, r], "the green's place cleared after it");
        assert_eq!(px(3, 10, 6), y);
        assert_eq!([px(4, 10, 6), px(4, 0, 7), px(4, 0, 0)], [b, k, w], "the yellow put back as it was before it");
        let still: Arc<[u8]> = include_bytes!("../../tests/pic-qr.png")[..].into();
        assert!(apng_count(&still).is_none() && apng(&still, MOST_SIDE).is_none(), "a still PNG doesn't move");
        assert!(apng_count(b"\x89PNG\r\n\x1a\n\xff\xff\xff\xffIHDR").is_none(), "a chunk longer than the file");
        // (played on a thread of its own as it's shown: twice round, a small one's frames all kept; made again mid-play,
        // on from its frame)
        let share = Arc::new(Share { fit: Mutex::new(Fit { w: 1280, h: 800, sigma: 0., b: 0. }), made: AtomicU64::new(0) });
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let (bytes, s) = (png.clone(), share.clone());
        std::thread::spawn(move || play(bytes, s, None, (0, 0), MOST_BYTES, tx));
        let shots: Vec<_> = rx.iter().map(|s| (s.at, s.kept, s.pic.w, s.pic.h)).collect();
        assert!(shots.len() == 10 && shots.iter().enumerate().all(|(i, s)| s.0 == ((i / 5) as u32, i % 5) && s.1 && (s.2, s.3) == (12, 16)), "{shots:?}");
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let bytes = png.clone();
        std::thread::spawn(move || play(bytes, share, None, (1, 3), MOST_BYTES, tx));
        assert_eq!(rx.iter().map(|s| s.at).collect::<Vec<_>>(), [(1, 3), (1, 4)]);
        // (made: its first frame, its others to come; kept as it is, to move)
        let dir = std::env::temp_dir().join(format!("netherflow-apng-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let at = dir.join("a.png");
        std::fs::write(&at, &png).unwrap();
        let (pic, _, moves) = make(&at, Fit { w: 1280, h: 800, sigma: 0., b: 0. }, None, 1, (0, 0)).unwrap();
        assert!(moves.is_some_and(|m| m.n == 5 && m.plays == 2) && (pic.w, pic.h) == (12, 16));
        let (kept, bad, failed) = keep(vec![at], Some(dir.join("kept")));
        assert!(!failed && bad == 0 && kept[0].ends_with("000001.png") && std::fs::read(&kept[0]).unwrap() == png[..], "{kept:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A GIF made here: its screen sw × sh, then frames of the sizes given, each at its corner, shown 1/10 s, its data one
    // red pixel (Windows makes the rest clear)
    fn gif_made(sw: u16, sh: u16, frames: &[(u16, u16)]) -> Vec<u8> {
        let mut b = [&b"GIF89a"[..], &sw.to_le_bytes(), &sh.to_le_bytes(), &[0x80, 0, 0, 255, 0, 0, 0, 0, 255]].concat();
        for (w, h) in frames {
            b.extend([&[0x21, 0xf9, 4, 0, 10, 0, 0, 0, 0x2c, 0, 0, 0, 0][..], &w.to_le_bytes(), &h.to_le_bytes(), &[0, 2, 2, 0x44, 0x01, 0]].concat());
        }
        b.push(0x3b);
        b
    }

    // A PNG made here, side × side, clear: animated when frames > 1 (each after the first a red pixel at its corner, shown
    // 1/10 s); its picture's data cut at 64 rows (a huge one is never read whole)
    fn png_made(side: u32, frames: u32) -> Vec<u8> {
        fn chunk(b: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
            let mut crc = flate2::Crc::new();
            crc.update(kind);
            crc.update(data);
            b.extend([&(data.len() as u32).to_be_bytes()[..], kind, data, &crc.sum().to_be_bytes()].concat());
        }
        let z = |raw: &[u8]| {
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
            std::io::Write::write_all(&mut e, raw).unwrap();
            e.finish().unwrap()
        };
        let fctl = |seq: u32, w: u32| [&seq.to_be_bytes()[..], &w.to_be_bytes(), &w.to_be_bytes(), &[0; 8], &[0, 1, 0, 10, 0, 0]].concat();
        let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
        chunk(&mut b, b"IHDR", &[&side.to_be_bytes()[..], &side.to_be_bytes(), &[8, 6, 0, 0, 0]].concat());
        if frames > 1 {
            chunk(&mut b, b"acTL", &[frames.to_be_bytes(), 0u32.to_be_bytes()].concat());
            chunk(&mut b, b"fcTL", &fctl(0, side));
        }
        chunk(&mut b, b"IDAT", &z(&vec![0; (1 + side as usize * 4) * side.min(64) as usize]));
        let px = z(&[0, 255, 0, 0, 255]);
        for k in 1..frames {
            chunk(&mut b, b"fcTL", &fctl(2 * k - 1, 1));
            chunk(&mut b, b"fdAT", &[&(2 * k).to_be_bytes()[..], &px].concat());
        }
        chunk(&mut b, b"IEND", &[]);
        b
    }

    // A PNG that says it's 65535 × 65535, still or moving, isn't read — at once (17 GB were asked of the computer: the
    // app gone); and a picture of no size fits as a clear one
    #[test]
    fn a_picture_whose_header_asks_for_gigabytes_isnt_read() {
        let t = std::time::Instant::now();
        for frames in [1, 2] {
            let png: Arc<[u8]> = png_made(65535, frames).into();
            assert!(decode(&png).is_none() && apng(&png, MOST_SIDE).is_none(), "{frames}");
        }
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
        assert_eq!(fit_one(image::RgbaImage::new(0, 0), Fit { w: 4, h: 4, sigma: 0., b: 0. }), vec![0; 64]);
    }

    // A GIF whose frame says it's 20,000 × 20,000 (as big as Windows reads one: from about 23,000 it refuses them itself)
    // isn't read — 1.6 GB were asked of the computer; one of 1 × 1 frames on a screen of 65535 × 65535 shows still, its
    // first frame (its screen was made: 17 GB) — each at once
    #[cfg(windows)]
    #[test]
    fn a_gif_too_big_to_read_or_move() {
        let t = std::time::Instant::now();
        let fit = Fit { w: 64, h: 64, sigma: 0., b: 0. };
        let (big, wide) = (gif_made(20000, 20000, &[(20000, 20000)]), gif_made(65535, 65535, &[(1, 1), (1, 1)]));
        unsafe {
            let (mut w, mut h) = (0, 0);
            wic_open(&big).unwrap().1.GetFrame(0).unwrap().GetSize(&mut w, &mut h).unwrap();
            assert_eq!((w, h, wic_open(&wide).unwrap().1.GetFrameCount().unwrap()), (20000, 20000, 2), "as Windows reads them");
        }
        assert!(decode(&big).is_none());
        assert!(wic_reel(&wide.clone().into(), MOST_SIDE).is_none(), "too big to move");
        assert!(frames(&wide.clone().into()).is_none(), "too big to move in a story too");
        let uhd: Arc<[u8]> = gif_made(3840, 2160, &[(1, 1), (1, 1)]).into();
        assert!(reel(&uhd).is_none() && frames(&uhd).expect("a 4K one moves in a story").count() == 2);
        let at = std::env::temp_dir().join(format!("netherflow-wide-{}.gif", std::process::id()));
        std::fs::write(&at, &wide).unwrap();
        let made = make(&at, fit, None, 1, (0, 0));
        let _ = std::fs::remove_file(&at);
        let (pic, _, moves) = made.expect("shown still");
        assert!(moves.is_none() && (pic.w, pic.h) == (64, 128));
        assert_eq!(decode(&wide).map(|im| im.into_rgba8().into_raw()), Some(vec![255, 0, 0, 255]), "its first frame");
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    }

    // An animated PNG of a million frames (64 × 64, the rest a pixel each) plays at once, made as it's shown: never read
    // whole, never more than one frame waiting; made for the box as it changes; the one under it above it only while it
    // can show (FADE)
    #[test]
    fn a_million_frame_animated_png_is_made_as_its_shown() {
        let png: Arc<[u8]> = png_made(64, 1_000_000).into();
        let t = std::time::Instant::now();
        let rl = reel(&png).expect("read");
        assert_eq!((rl.n, rl.plays), (1_000_000, 0));
        let share = Arc::new(Share { fit: Mutex::new(Fit { w: 64, h: 64, sigma: 0., b: 0. }), made: AtomicU64::new(0) });
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let under = Arc::new(gfx::Pic { id: 1, w: 4, h: 8, rgba: [[9u8; 4]; 32].concat() });
        let s = share.clone();
        let th = std::thread::spawn(move || play(png, s, Some(under), (0, 0), MOST_BYTES, tx));
        let mut sizes = Vec::new();
        for k in 0..200 {
            let shot = rx.recv().unwrap();
            assert!(shot.at == (0, k) && !shot.kept && (shot.secs - 0.1).abs() < 1e-9, "{k}");
            assert!(share.made.load(Relaxed) <= k as u64 + 3, "one waiting at most");
            if k < 15 || k > 16 {
                assert_eq!(&shot.pic.rgba[..4], if k < 15 { [9u8; 4] } else { [0; 4] }, "{k}: the one under it, while it shows");
            }
            sizes.push(shot.pic.w);
            if k == 100 {
                *share.fit.lock().unwrap() = Fit { w: 32, h: 32, sigma: 0., b: 0. };
            }
        }
        assert!(sizes[..101].iter().all(|w| *w == 64) && sizes[104..].iter().all(|w| *w == 32), "made for the new box");
        drop(rx);
        th.join().unwrap();
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    }
}
