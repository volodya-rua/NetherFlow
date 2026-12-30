// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The screen, as the app's own page lays it out (index.html's CSS, its pixels as points): the header (the name, the
// mood, the tools; the window's buttons), the stage (home's big line, or the song's message), the timeline (the
// spectrum), the bar (the transport and the ring round play, the song, the time, the volume), the queue's panel, the
// toast. Drawn every frame; what's pressed comes back as Acts, done after the frame is drawn.
use crate::model::Track;
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::smooth::{self, Look};
use crate::{gfx, icons, moods, tags, timeline, Act, App, Menu, Panel, View};
use eframe::egui::epaint::RectShape;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke};
use std::collections::HashMap;
use eframe::egui_wgpu::{self, wgpu};

const TAU: f32 = std::f32::consts::TAU;
/// Settings › Play button words: the ones that turn round it; Off: the button alone, and no bigger under the pointer (a phone's: Player.kt).
pub const WORDS: &str = "Play button words";
const BADGE: &str = "PLAY IT LOUD ✦ NETHERFLOW ✦ PLAY IT LOUD ✦ NETHERFLOW ✦";

/// Windows 11: the window's corners rounded (it has no frame of its own to round them). And its frames paced by the
/// screen (live, below): on the screen (`screen`) every one, off it (the tests' own 60 a second) while it's dragged or
/// resized.
#[cfg(windows)]
pub fn window_corners(cc: &eframe::CreationContext, screen: bool) {
    ALWAYS.store(screen, std::sync::atomic::Ordering::Relaxed);
    use eframe::egui_wgpu::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GWLP_WNDPROC};
    if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
        let hwnd = HWND(h.hwnd.get() as *mut _);
        let round = DWMWCP_ROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, std::mem::size_of_val(&round) as u32);
            let mut r = windows::Win32::Foundation::RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut r);
            SIZE.store((r.right as u32 & 0xffff) | (r.bottom as u32) << 16, std::sync::atomic::Ordering::Relaxed);
            WINIT_PROC.store(SetWindowLongPtrW(hwnd, GWLP_WNDPROC, live as *const () as isize), std::sync::atomic::Ordering::Relaxed);
        }
        crate::frame::icon(hwnd); // (NetherFlow's icon at each size Windows draws, as Windows' own frame has it)
        crate::frame::reframe(hwnd);
        pace(hwnd);
    }
}
#[cfg(windows)]
static WINIT_PROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
#[cfg(windows)]
static LOOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // (Windows' own loop for a drag or a resize)
#[cfg(windows)]
static TICKET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // (a frame may be drawn: the screen has refreshed since the last)
#[cfg(windows)]
static WANT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // (one was asked for meanwhile)
#[cfg(windows)]
static SIZE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); // (the size egui was last told: WM_SIZE's)
#[cfg(windows)]
static HELD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // (since when a frame's held for a size not told yet, ms)
#[cfg(windows)]
static ALWAYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // (every frame paced, not only in that loop: on the screen)
#[cfg(windows)]
static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
#[cfg(windows)]
static PACER: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
#[cfg(windows)]
const WM_TICK: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 7;

// The window dragged or resized (Windows' own loop, WM_ENTERSIZEMOVE to WM_EXITSIZEMOVE): its frames go on, the
// animations live, but one at each refresh of the screen at most, asked for by a thread that waits for each (DwmFlush) —
// egui drew one for every step of the pointer, each waiting for the screen, and the window lagged behind it. A step of
// a resize is lined up with the screen first, then drawn at once at its new size: the new size and its frame reach the
// screen together. Else Windows showed the last frame in the new size for a refresh or two (a step took three frames,
// each waiting for the screen), shrunk or blown up, with black or white round it.
// On the screen every frame is paced so, not only in that loop, and shown the moment it's drawn (main.rs: Mailbox):
// frames queued for the screen (vsync, two deep) had the window's thread wait for it — in a drag the window stood still
// a refresh at a time — and once one frame too many was in the queue during a resize, every frame after it reached the
// screen a refresh late, in the next step's size (up to half a fast resize's frames, off screen).
#[cfg(windows)]
unsafe extern "system" fn live(h: windows::Win32::Foundation::HWND, m: u32, w: windows::Win32::Foundation::WPARAM, l: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
    use std::sync::atomic::Ordering::Relaxed;
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::Graphics::Gdi::{RedrawWindow, RDW_INTERNALPAINT, RDW_NOINTERNALPAINT, RDW_UPDATENOW, RDW_VALIDATE};
    use windows::Win32::UI::WindowsAndMessaging::*;
    let winit = |m: u32| unsafe { CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(WINIT_PROC.load(Relaxed)), h, m, w, l) };
    crate::frame::colours(h, m, l); // (Windows' colours switched: the icon follows the taskbar's — frame.rs)
    if m == WM_NCCALCSIZE && w.0 != 0 {
        let asked = unsafe { (*(l.0 as *const NCCALCSIZE_PARAMS)).rgrc[0] };
        let r = winit(m);
        crate::frame::in_window(asked, l); // (the client inside the window, each frame's row on one of the screen's — frame.rs)
        return r;
    }
    if m == WM_SIZE {
        SIZE.store(l.0 as u32, Relaxed);
        HELD.store(0, Relaxed);
    }
    match m {
        WM_ENTERSIZEMOVE => {
            TICKET.store(true, Relaxed);
            LOOP.store(true, Relaxed);
            if let Some(t) = PACER.get() {
                t.unpark();
            }
        }
        WM_EXITSIZEMOVE => {
            LOOP.store(false, Relaxed);
            let _ = unsafe { RedrawWindow(Some(h), None, None, RDW_INTERNALPAINT) };
        }
        // (drawn now: a frame asked for the ordinary way waits till no input's waiting, and a fast drag never stops)
        WM_TICK => {
            let _ = unsafe { RedrawWindow(Some(h), None, None, RDW_INTERNALPAINT | RDW_UPDATENOW) };
            return LRESULT(0);
        }
        // (never drawn at a size egui hasn't been told yet — its frame would be laid out for the new size and drawn into
        // the old one: shrunk into a corner with black round it, or blown up and cut. Another program resizing the window
        // — Windows' own snapping, its keys — let a frame in between the new size and WM_SIZE, which draws it at once.
        // Held a quarter of a second at most, should WM_SIZE never come)
        WM_PAINT if {
            let mut r = windows::Win32::Foundation::RECT::default();
            let _ = unsafe { GetClientRect(h, &mut r) };
            let now = T0.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1;
            let held = HELD.load(Relaxed);
            if (r.right as u32 & 0xffff) | (r.bottom as u32) << 16 == SIZE.load(Relaxed) {
                HELD.store(0, Relaxed);
                false
            } else if held == 0 {
                HELD.store(now, Relaxed);
                true
            } else {
                now - held < 250
            }
        } =>
        {
            WANT.store(true, Relaxed);
            let _ = unsafe { RedrawWindow(Some(h), None, None, RDW_VALIDATE | RDW_NOINTERNALPAINT) };
            return LRESULT(0);
        }
        WM_PAINT if (LOOP.load(Relaxed) || ALWAYS.load(Relaxed)) && !TICKET.swap(false, Relaxed) => {
            WANT.store(true, Relaxed);
            if let Some(t) = PACER.get() {
                t.unpark();
            }
            let _ = unsafe { RedrawWindow(Some(h), None, None, RDW_VALIDATE | RDW_NOINTERNALPAINT) };
            return LRESULT(0);
        }
        WM_WINDOWPOSCHANGING if LOOP.load(Relaxed) && !unsafe { (*(l.0 as *const WINDOWPOS)).flags.contains(SWP_NOSIZE) } => {
            let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() };
        }
        WM_SIZE if LOOP.load(Relaxed) => {
            let r = winit(m);
            TICKET.store(false, Relaxed); // (that step's frame is this refresh's)
            return r;
        }
        // (its place changed, not its size: not told to egui, which would ask for a frame)
        WM_WINDOWPOSCHANGED if LOOP.load(Relaxed) && unsafe { (*(l.0 as *const WINDOWPOS)).flags.contains(SWP_NOSIZE) } => {
            return unsafe { DefWindowProcW(h, m, w, l) };
        }
        _ => {}
    }
    let r = winit(m);
    crate::frame::hold(h, m, l); // (the least size, after winit's own answer — frame.rs)
    r
}

// (the thread that waits for each refresh while the window's dragged or resized, or a frame's held for one — never sooner
// than 4 ms after the last, should Windows not be drawing: the screen asleep)
#[cfg(windows)]
fn pace(h: windows::Win32::Foundation::HWND) {
    use std::sync::atomic::Ordering::Relaxed;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    let h = h.0 as isize;
    let t = std::thread::spawn(move || {
        let mut last = std::time::Instant::now();
        loop {
            if !LOOP.load(Relaxed) && !WANT.load(Relaxed) {
                std::thread::park();
                continue;
            }
            if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
            if let Some(wait) = std::time::Duration::from_millis(4).checked_sub(last.elapsed()) {
                std::thread::sleep(wait);
            }
            last = std::time::Instant::now();
            TICKET.store(true, Relaxed);
            if WANT.swap(false, Relaxed) {
                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(HWND(h as *mut _)), WM_TICK, WPARAM(0), LPARAM(0)) };
            }
        }
    });
    let _ = PACER.set(t.thread().clone());
}
#[cfg(not(windows))]
pub fn window_corners(_: &eframe::CreationContext, _: bool) {}

// a song's cover as a picture (its middle square): a file's read from its tags the first time it's shown (one a frame),
// a pretend song's made up
pub type Covers = HashMap<String, Option<(CoverTex, Option<moods::Mood>, Thumb)>>;

/// A cover's picture and its smaller copies (LEVELS). On a PC: one texture on the card, the copies its mip levels, each
/// bound as a picture of its own — the same pixels sampled the same way as when each was a texture of its own, a quarter
/// as many textures for Windows and the card to keep track of. Where there's no card to reach (the unit tests, a phone):
/// egui's own textures, one each.
#[derive(Clone)]
pub struct CoverTex(std::sync::Arc<CoverIn>);
struct CoverIn {
    ids: Vec<egui::TextureId>, // (the picture, then its copies)
    size: [usize; 2],
    card: Option<(egui_wgpu::RenderState, wgpu::Texture)>,
    _egui: Vec<egui::TextureHandle>,
}
impl CoverTex {
    fn new(ctx: &egui::Context, mut pics: Vec<egui::ColorImage>) -> Self {
        let size = pics[0].size;
        // (a sliver so thin a copy would be nothing across: egui's way)
        let chain = pics.iter().enumerate().all(|(k, p)| p.size == [(size[0] >> k).max(1), (size[1] >> k).max(1)]);
        let rs = crate::intro::RS.get().filter(|rs| chain && !cfg!(target_os = "android") && size[0].max(size[1]) as u32 <= rs.device.limits().max_texture_dimension_2d);
        let Some(rs) = rs else {
            let _egui: Vec<_> = pics.drain(..).map(|p| ctx.load_texture("cover", p, egui::TextureOptions::LINEAR)).collect();
            return Self(std::sync::Arc::new(CoverIn { ids: _egui.iter().map(|t| t.id()).collect(), size, card: None, _egui }));
        };
        let tex = rs.device.create_texture(&card_texture("cover", size, pics.len() as u32, wgpu::TextureUsages::COPY_SRC));
        for (k, p) in pics.iter().enumerate() {
            let [w, h] = p.size.map(|v| v as u32);
            let at = wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: k as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All };
            rs.queue.write_texture(at, p.as_raw(), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * w), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        }
        let ids = rs.renderer.write().register_levels(&rs.device, &tex);
        Self(std::sync::Arc::new(CoverIn { ids, size, card: Some(((*rs).clone(), tex)), _egui: Vec::new() }))
    }
    pub fn id(&self) -> egui::TextureId {
        self.0.ids[0]
    }
    pub fn size(&self) -> [usize; 2] {
        self.0.size
    }
    pub fn size_vec2(&self) -> egui::Vec2 {
        vec2(self.0.size[0] as f32, self.0.size[1] as f32)
    }
    // (the picture's copy `id` as a texture of its own on the card: the Cover background's shader reads one — gfx.rs)
    fn alone(&self, id: egui::TextureId) -> Option<wgpu::Texture> {
        let Some((rs, tex)) = &self.0.card else {
            return crate::intro::RS.get()?.renderer.read().texture(&id)?.texture.clone();
        };
        let k = self.0.ids.iter().position(|x| *x == id)?;
        let size = [(self.0.size[0] >> k).max(1), (self.0.size[1] >> k).max(1)];
        let own = rs.device.create_texture(&card_texture("cover alone", size, 1, wgpu::TextureUsages::empty()));
        let mut enc = rs.device.create_command_encoder(&Default::default());
        let from = wgpu::TexelCopyTextureInfo { texture: tex, mip_level: k as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All };
        enc.copy_texture_to_texture(from, own.as_image_copy(), own.size());
        rs.queue.submit([enc.finish()]);
        Some(own)
    }
}
// (as egui makes its textures: renderer.rs)
fn card_texture(label: &str, [w, h]: [usize; 2], levels: u32, also: wgpu::TextureUsages) -> wgpu::TextureDescriptor<'_> {
    let size = wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 };
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | also;
    wgpu::TextureDescriptor { label: Some(label), size, mip_level_count: levels, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage, view_formats: &[] }
}

// A cover let go may still be in the frame being drawn (thin, part way through one): its bindings are freed a few frames
// later, as egui frees its own textures only after the frame.
static FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static GONE: std::sync::Mutex<Vec<(u64, egui_wgpu::RenderState, Vec<egui::TextureId>)>> = std::sync::Mutex::new(Vec::new());
impl Drop for CoverIn {
    fn drop(&mut self) {
        if let Some((rs, _)) = self.card.take() {
            GONE.lock().unwrap_or_else(|e| e.into_inner()).push((FRAME.load(std::sync::atomic::Ordering::Relaxed), rs, std::mem::take(&mut self.ids)));
        }
    }
}
fn let_go() {
    let now = FRAME.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    GONE.lock().unwrap_or_else(|e| e.into_inner()).retain(|(at, rs, ids)| {
        let keep = now < at + 4;
        if !keep {
            let mut r = rs.renderer.write();
            ids.iter().for_each(|id| r.free_texture(id));
        }
        keep
    });
}
/// A cover's small copy (48 across its longer side): what the Cover background blurs.
pub struct Thumb {
    quarters: [Color32; 4], // (its middle square's quarters, each its mean colour: cover_quarters)
    frost: Frost,                       // (its frosted copies, light to strong, kept as long as it is: FROSTS)
    from: Option<Src>,                  // (where its picture can be read again from, for copies made later: frost_want)
    tex: egui::TextureId,              // (the cover's own: its LEVELS entry let go with it)
}

// A cover's frosted copies, made only for one that can be drawn frosted: home's cards' and its Now playing's (FROSTY).
// Made for every cover, they took about 420 MB of textures for 500, or 80 MB as plain pixels.
type Frost = std::sync::Arc<std::sync::Mutex<Option<[egui::TextureHandle; 5]>>>;

/// Where a cover's picture was read from on this device: a saved song's own (saved.rs), one kept (COVER_DIR), a song
/// file's tags.
#[derive(Clone)]
pub(crate) enum Src {
    Saved(String),
    Kept(std::path::PathBuf),
    Tags(String),
}

impl Src {
    fn read(&self) -> Option<Vec<u8>> {
        match self {
            Src::Saved(id) => crate::saved::kept_cover(id),
            Src::Kept(f) => std::fs::read(f).ok(),
            Src::Tags(src) => tags::read(std::path::Path::new(src)).cover,
        }
    }
}

/// The covers that can be drawn frosted, by id (frost_want): theirs are made as they are.
static FROSTY: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);

fn frost_textures(ctx: &egui::Context, i: &egui::ColorImage) -> [egui::TextureHandle; 5] {
    FROSTS.map(|f| {
        let p = frosted(i, f);
        ctx.load_texture("frost", egui::ColorImage::from_rgb([p.width() as usize, p.height() as usize], p.as_raw()), egui::TextureOptions::LINEAR)
    })
}

// a cover made without them, its frosted copies made after all: from its picture read again, at the size it has
fn frost_again(ctx: &egui::Context, from: &Src, long: usize) -> Option<[egui::TextureHandle; 5]> {
    let im = at_most(crate::edges::pictures::decode(&from.read()?)?, long as u32).to_rgba8();
    Some(frost_textures(ctx, &egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im)))
}

// (asked of a thread of their own, ahead of the frame that draws them)
fn frost_later(ctx: &egui::Context, covers: &Covers, id: &str) {
    type Job = (Frost, Src, usize, egui::Context);
    static ASK: std::sync::OnceLock<std::sync::mpsc::Sender<Job>> = std::sync::OnceLock::new();
    let Some(Some((tex, _, th))) = covers.get(id) else { return };
    let Some(from) = th.from.clone().filter(|_| th.frost.lock().unwrap().is_none()) else { return };
    let tx = ASK.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        std::thread::spawn(move || {
            for (slot, from, long, ctx) in rx {
                if slot.lock().unwrap().is_some() {
                    continue; // (drawn meanwhile: made there)
                }
                if let Some(made) = frost_again(&ctx, &from, long) {
                    slot.lock().unwrap().get_or_insert(made);
                    ctx.request_repaint();
                }
            }
        });
        tx
    });
    let _ = tx.send((th.frost.clone(), from, tex.size()[0].max(tex.size()[1]), ctx.clone()));
}

/// These can be drawn frosted from now: a cover made already gets its copies on their thread, one still to be made has
/// them made with it (made; covers_in looks again as it's taken in).
pub(crate) fn frost_want<'a>(ctx: &egui::Context, covers: &Covers, ids: impl Iterator<Item = &'a str>) {
    let mut set = FROSTY.lock().unwrap_or_else(|e| e.into_inner());
    for id in ids {
        if !set.contains(id) {
            set.insert(id.to_string());
            frost_later(ctx, covers, id);
        }
    }
}

fn frosty(id: &str) -> bool {
    FROSTY.lock().unwrap_or_else(|e| e.into_inner()).contains(id)
}

// (a cover dropped — thin(), covers.remove, made again — takes its smaller copies' list with it: it was kept for every
// cover ever made)
impl Drop for Thumb {
    fn drop(&mut self) {
        LEVELS.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.tex);
    }
}

/// What the covers take on the graphics card, in MB: each with its smaller and frosted copies (warm.rs's log).
pub(crate) fn covers_mb(covers: &Covers) -> f32 {
    let px = |t: &egui::TextureHandle| t.size()[0] * t.size()[1];
    let own = |t: &CoverTex| (0..t.0.ids.len()).map(|k| (t.0.size[0] >> k).max(1) * (t.0.size[1] >> k).max(1)).sum::<usize>();
    let all: usize = covers.values().flatten().map(|(tex, _, th)| own(tex) + th.frost.lock().unwrap().iter().flatten().map(px).sum::<usize>()).sum();
    all as f32 * 4. / 1e6
}

/// A cover come in, frosted (FROSTS, light to strong): the glass at the foot of home's cards (carousel.rs), its blur
/// growing as it goes down. One not made yet (its song not foreseen: frost_want) is made here and now, never drawn
/// without. None: the cover's not here yet.
pub fn cover_frost(ctx: &egui::Context, covers: &Covers, id: &str) -> Option<[egui::TextureId; 5]> {
    let (tex, _, th) = covers.get(id)?.as_ref()?;
    let mut f = th.frost.lock().unwrap();
    if f.is_none() {
        *f = frost_again(ctx, th.from.as_ref()?, tex.size()[0].max(tex.size()[1]));
    }
    Some(f.as_ref()?.each_ref().map(|t| t.id()))
}

/// A cover's frosted copies, made once as it comes in, light to strong: how many across its longer side, how blurred
/// (a bell curve's width in its own pixels), how much fuller its colours (around their own lightness, as light through
/// coloured glass: never a grey film) and a hair of white — each about 1.65 times as blurred as the one before, on a
/// card the strongest about a sixth of its width: a pane of frosted glass in the cover's own colours, smooth however far
/// it's stretched.
pub const FROSTS: [(usize, f32, f32, f32); 5] = [(144, 1.15, 1.3, 0.), (120, 1.6, 1.4, 0.005), (96, 2.1, 1.5, 0.01), (72, 2.6, 1.6, 0.015), (56, 3.3, 1.7, 0.02)];
fn frosted(i: &egui::ColorImage, (n, blur, sat, white): (usize, f32, f32, f32)) -> image::RgbImage {
    let [w, h] = i.size;
    let (fw, fh) = ((n * w / w.max(h).max(1)).max(1), (n * h / w.max(h).max(1)).max(1));
    let px = image::RgbImage::from_raw(fw as u32, fh as u32, shrink(i, fw, fh).concat()).expect("its size");
    let mut b = image::imageops::fast_blur(&px, blur);
    for p in b.pixels_mut() {
        // (blurred first, then fuller: a blur's mixed colours come back vivid)
        let c = p.0.map(|v| v as f32);
        let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        p.0 = c.map(|v| {
            let v = (l + (v - l) * sat).clamp(0., 255.);
            (v + (255. - v) * white).round() as u8
        });
    }
    b
}

/// A cover come in, as it's drawn (its middle square) in quarters — top left, top right, bottom left, bottom right —
/// each its mean colour: what a 16 px blur leaves of it (a list's find row: pages.rs). None: not here yet.
pub fn cover_quarters(covers: &Covers, id: &str) -> Option<[Color32; 4]> {
    Some(covers.get(id)?.as_ref()?.2.quarters)
}

// (a cover's middle square in quarters, each its mean colour: read from its copy 48 across, w x h)
fn quarters(px: &[[u8; 3]], w: usize, h: usize) -> [Color32; 4] {
    let s = w.min(h);
    let (n, x0, y0) = ((s / 2).max(1), (w - s) / 2, (h - s) / 2);
    std::array::from_fn(|q| {
        let (qx, qy) = (x0 + q % 2 * (s / 2), y0 + q / 2 * (s / 2));
        let mut sum = [0u32; 3];
        for y in qy..qy + n {
            for p in &px[y * w + qx..y * w + qx + n] {
                sum = [sum[0] + p[0] as u32, sum[1] + p[1] as u32, sum[2] + p[2] as u32];
            }
        }
        let m = sum.map(|v| (v / (n * n) as u32) as u8);
        Color32::from_rgb(m[0], m[1], m[2])
    })
}

/// Each cover's smaller copies (by its picture: each half the one before, while 32 or more across), so one shown small
/// is drawn from a copy near its size: egui-wgpu makes no mipmaps, and a 300 cover drawn 56 across had its detail
/// sparkle into pixels. ponytail: an entry stays when its cover's dropped (a few bytes; ids are never reused).
static LEVELS: std::sync::LazyLock<std::sync::Mutex<HashMap<egui::TextureId, Vec<(usize, egui::TextureId)>>>> = std::sync::LazyLock::new(Default::default);

// (a picture shrunk to cw × ch: each cell the mean of its pixels)
fn shrink(i: &egui::ColorImage, cw: usize, ch: usize) -> Vec<[u8; 3]> {
    let [w, h] = i.size;
    (0..cw * ch)
        .map(|k| {
            let (x0, y0) = (k % cw * w / cw, k / cw * h / ch);
            let (x1, y1) = (((k % cw + 1) * w / cw).max(x0 + 1).min(w), ((k / cw + 1) * h / ch).max(y0 + 1).min(h));
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                for c in &i.pixels[y * w + x0..y * w + x1] {
                    sum = [sum[0] + c.r() as u32, sum[1] + c.g() as u32, sum[2] + c.b() as u32];
                }
            }
            sum.map(|v| (v / ((x1 - x0) * (y1 - y0)).max(1) as u32) as u8)
        })
        .collect()
}

// (CSS's ease-in-out, cubic-bezier(.42, 0, .58, 1): where along the curve x is, found by halving; then its y)
fn ease_in_out(x: f32) -> f32 {
    let b = |s: f32, p1: f32, p2: f32| 3. * (1. - s) * (1. - s) * s * p1 + 3. * (1. - s) * s * s * p2 + s * s * s;
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..20 {
        let m = (lo + hi) / 2.;
        if b(m, 0.42, 0.58) < x {
            lo = m;
        } else {
            hi = m;
        }
    }
    b((lo + hi) / 2., 0., 1.)
}
/// A CSS transition between off (0) and on (1): `secs` long on the page's cubic-bezier `curve`, on the real clock (egui's
/// own animations step by its guess of a frame's time). Turned back part way, it goes back from where it is over as much
/// of `secs` as it had come, as a browser turns a transition back: never a jump.
pub(crate) fn css(ctx: &egui::Context, id: egui::Id, on: bool, secs: f32, curve: crate::island::Curve) -> f32 {
    let (now, to) = (ctx.input(|i| i.time), if on { 1f32 } else { 0. });
    if !crate::cursor::motion() {
        return to; // (less motion: there at once)
    }
    // (from, to, when it began, how long it takes)
    let at = |(a, b, t0, d): (f32, f32, f64, f32)| if now - t0 >= d as f64 { b } else { a + (b - a) * crate::island::bez(curve, ((now - t0) / d as f64) as f32) };
    let was = ctx.data(|d| d.get_temp::<(f32, f32, f64, f32)>(id));
    let run = match was {
        Some(w) if w.1 != to => {
            let v = at(w);
            (v, to, now, secs * (to - v).abs().min(1.))
        }
        Some(w) => w,
        None => (to, to, now, 0.), // (the first frame it's seen in: where it is, as egui's own)
    };
    if was != Some(run) {
        ctx.data_mut(|d| d.insert_temp(id, run));
    }
    if now - run.2 < run.3 as f64 {
        ctx.request_repaint(); // (still on its way: the next frame asked for)
    }
    at(run)
}

/// The same for a value: from where it is to each new `to`, `secs` long on the curve (`now`: the app's clock).
pub(crate) fn css_to(ctx: &egui::Context, id: egui::Id, to: f32, secs: f32, curve: crate::island::Curve, now: f64) -> f32 {
    if !crate::cursor::motion() {
        return to;
    }
    let at = |(a, b, t0): (f32, f32, f64)| a + (b - a) * crate::island::bez(curve, ((now - t0) / secs as f64) as f32);
    let was = ctx.data(|d| d.get_temp::<(f32, f32, f64)>(id)).unwrap_or((to, to, now));
    let run = if was.1 != to { (at(was), to, now) } else { was };
    ctx.data_mut(|d| d.insert_temp(id, run));
    if now - run.2 < secs as f64 {
        ctx.request_repaint(); // (still on its way: the next frame asked for, as egui's own animations do)
    }
    at(run)
}

/// The header's tools by their names (Settings › Top buttons): each one's words.
pub(crate) fn nav_word(id: &str, full: bool) -> &'static str {
    match id {
        "nav-search" => "Search",
        "nav-voice" => "Voice",
        "nav-library" => "Library",
        "nav-together" => "Together",
        "nav-cast" => "Cast",
        "nav-settings" => "Settings",
        "nav-eq" => "Equalizer",
        _ if full => "Exit full screen",
        _ => "Full screen",
    }
}

/// A header tool's face in its box `b`: its icon, or its name in the label's face — `n` of the way from the one to the
/// other, the icon gone before the words come, and they only as the box has room for them (narrower, they'd run over
/// a neighbour's, the boxes still widening — or Full screen's words just turned to Exit full screen's).
#[allow(clippy::too_many_arguments)]
pub(crate) fn nav_face(p: &egui::Painter, icons: &mut icons::Icons, ic: &'static icons::Icon, size: f32, words: &str, b: Rect, n: f32, col: Color32) {
    if n < 0.5 {
        icons.paint(p, ic, b.center(), size, if n > 0. { fade(col, 1. - n / 0.5) } else { col });
    }
    if n > 0.5 {
        let room = (b.width() - lbl(words, col).w(500.).width(p)) / 28.; // (its 14 each side: there at last)
        let k = ((n - 0.5) / 0.5).min(room).clamp(0., 1.);
        if k > 0. {
            lbl(words, fade(col, k)).w(500.).paint(p, b.center(), Align2::CENTER_CENTER);
        }
    }
}

// (the header's tools as last drawn, for the tests' log: Settings › Top buttons' choice, how far their names are in, where
// the name ends, the mood's ends, the tools' ends, Settings' middle)
fn top_note(ctx: &egui::Context, v: &[f32; 8]) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("top-log"), *v));
}

/// Its line in the tests' log.
pub(crate) fn top_log(ctx: &egui::Context) -> Option<String> {
    let v = ctx.data(|d| d.get_temp::<[f32; 8]>(egui::Id::unique("top-log")))?;
    Some(format!("   top {} | names {:.2} | brand ..{:.0} | mood {:.0}..{:.0} | tools {:.0}..{:.0} | settings at {:.0}", if v[0] > 0. { "Names" } else { "Icons" }, v[1], v[2], v[3], v[4], v[5], v[6], v[7]))
}

// a picture as a cover: the texture, its colours (for the Auto mood: the whole picture shrunk to 20 x 20), its small copy
pub(crate) fn made(ctx: &egui::Context, i: egui::ColorImage, id: &str, from: Option<Src>) -> (CoverTex, Option<moods::Mood>, Thumb) {
    let [w, h] = i.size;
    let small = shrink(&i, 24, 24);
    let mood = moods::from_cover(&small);
    let (tw, th) = ((48 * w / w.max(h).max(1)).max(1), (48 * h / w.max(h).max(1)).max(1));
    let quarters = quarters(&shrink(&i, tw, th), tw, th);
    let (mut levels, mut lw, mut lh) = (Vec::new(), w / 2, h / 2);
    while lw.max(lh) >= 32 {
        levels.push(egui::ColorImage::from_rgb([lw, lh], &shrink(&i, lw, lh).concat()));
        (lw, lh) = (lw / 2, lh / 2);
    }
    // (one that can't be read again — made up, or a run that keeps none — has them made now)
    let frost = std::sync::Arc::new(std::sync::Mutex::new((from.is_none() || frosty(id)).then(|| frost_textures(ctx, &i))));
    let widths: Vec<usize> = levels.iter().map(|l| l.size[0]).collect();
    levels.insert(0, i);
    let tex = CoverTex::new(ctx, levels);
    LEVELS.lock().unwrap().insert(tex.id(), widths.into_iter().zip(tex.0.ids[1..].iter().copied()).collect());
    smooth::born(tex.id()); // (it fades in where it's first shown: smooth.rs)
    let id = tex.id();
    (tex, mood, Thumb { quarters, frost, from, tex: id })
}

/// A cover made no bigger than `most` across its longer side — never bigger than it came: with a box from twice the size
/// and more (quick, and fine there), with a tent when it's only a little bigger (a box there leaves seams).
pub(crate) fn at_most(im: image::DynamicImage, most: u32) -> image::DynamicImage {
    let long = im.width().max(im.height());
    if long <= most {
        im
    } else if long >= 2 * most {
        im.thumbnail(most, most)
    } else {
        im.resize(most, most, image::imageops::FilterType::Triangle)
    }
}

// covers from the internet (a found song's, an album's): asked for once, fetched and made small on four threads of
// their own, taken in as they come. Each is made there — its smaller and frosted copies too (made()), as a song file's
// is on its own thread (read_cover) — never on a frame: six a frame took 22-54 ms when a new row came
static GOT: std::sync::Mutex<Vec<(String, Option<(CoverTex, Option<moods::Mood>, Thumb)>)>> = std::sync::Mutex::new(Vec::new());
/// Where covers are kept between runs, as the page's sw.js keeps them: by address, the newest 4,000 (the oldest dropped
/// every 200 kept), never asked for again. None: a run with no profile (the tests'), nothing kept.
pub static COVER_DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
pub(crate) fn kept_at(url: &str) -> Option<std::path::PathBuf> {
    let name = url.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)); // (FNV-1a)
    Some(COVER_DIR.get()?.as_ref()?.join(format!("{name:016x}")))
}
/// The library's covers (warm.rs): kept for good — never among the oldest dropped past 4,000.
pub(crate) static KEEP: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<std::path::PathBuf>>> = std::sync::LazyLock::new(Default::default);
// (covers being fetched now, by the file they'll be kept in: one asked for again meanwhile — a page's and the start's
// warm-up alike — waits for it, never fetched twice)
static FETCHING: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<std::path::PathBuf>>> = std::sync::LazyLock::new(Default::default);
pub(crate) struct Fetching(std::path::PathBuf);
impl Drop for Fetching {
    fn drop(&mut self) {
        FETCHING.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
    }
}
/// The fetching of the cover kept at `at` taken on, till it's dropped; None: it's being fetched already.
pub(crate) fn fetching(at: &std::path::Path) -> Option<Fetching> {
    FETCHING.lock().unwrap_or_else(|e| e.into_inner()).insert(at.to_path_buf()).then(|| Fetching(at.to_path_buf()))
}
/// A cover kept from before (cover_bytes' first look), never asked of the internet: Song Wall's first picture (wall.rs).
pub fn cover_kept(urls: &str) -> Option<Vec<u8>> {
    std::fs::read(kept_at(&cover_plan(urls).first()?.0)?).ok()
}
/// The song playing's picture as the file it is, for the island: the one kept, else asked at its addresses in turn
/// (cover_plan, at once: its own thread) and kept — as the main window's are, so either finds the other's.
pub fn cover_bytes(urls: &str) -> Option<Vec<u8>> {
    cover_asked(urls, true).ok()
}
/// The same, or any song's (`now` false: not while its server rests); Err: none came — true: there's none at any of
/// them, false: they couldn't be asked.
pub(crate) fn cover_asked(urls: &str, now: bool) -> Result<Vec<u8>, bool> {
    let plan = cover_plan(urls);
    let at = kept_at(&plan.first().ok_or(true)?.0);
    cover_kept_at(&plan, at, now)
}
fn cover_kept_at(plan: &[(String, u64)], at: Option<std::path::PathBuf>, now: bool) -> Result<Vec<u8>, bool> {
    // (one being fetched already — the start's warm-up's: waited for, 10 s at most)
    let mut mine = None;
    for _ in 0..100 {
        if let Some(b) = at.as_ref().and_then(|f| std::fs::read(f).ok()) {
            return Ok(b);
        }
        mine = at.as_deref().map(fetching);
        if !matches!(mine, Some(None)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let (mut none, mut no) = (true, Vec::new()); // (no: the servers that have just said so — not asked for its other sizes)
    let mut ask = |u: &str| {
        if no.contains(&host_of(u)) || !may(u, now) {
            none = false;
            kept_back(u);
            return None;
        }
        let got = crate::net::bytes(u).map_err(|why| {
            none &= not_there(&why);
            if busy(&why) {
                rest(u, REST);
                kept_back(u);
                no.push(host_of(u));
            } else if no_more(u, &why) {
                no.push(host_of(u));
            }
        });
        got.ok().filter(|b| crate::edges::pictures::decode(b).is_some())
    };
    let (b, from) = plan.iter().find_map(|(u, _)| Some((ask(u)?, u))).ok_or(none)?;
    // (another server's, the cover's own not asked or busy: shown, not kept in its place)
    if let Some(f) = at.as_ref().filter(|_| none || host_of(from) == host_of(&plan[0].0)) {
        keep_cover(f, &b);
    }
    drop(mine);
    Ok(b)
}
pub(crate) fn keep_cover(at: &std::path::Path, b: &[u8]) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let Some(dir) = at.parent() else { return };
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(at, b);
    if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 200 == 199 {
        let keep = KEEP.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| !keep.contains(&e.path())).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        all.sort();
        for (_, f) in &all[..all.len().saturating_sub(4000)] {
            let _ = std::fs::remove_file(f);
        }
    }
}
/// Another address for a cover that didn't come, as the page's coverMissed asks first (coverTries): Apple's or Google's
/// a pixel smaller, YouTube's thumbnail without its signed extras or asked anew. None: no other.
fn cover_again(u: &str) -> Option<String> {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let less = |s: &str| s.parse::<u32>().ok().map(|n| n.saturating_sub(1));
    if let Some(i) = u.find("ytimg.com/") {
        return Some(match u.find('?') {
            Some(q) if q > i => u[..q].to_string(),
            _ => format!("{u}?nf=1"),
        });
    }
    if u.contains("googleusercontent.com/") {
        for (i, _) in u.match_indices('=') {
            let r = &u[i + 1..];
            if let Some(r) = r.strip_prefix('w') {
                let a = digits(r);
                let b = if a > 0 && r[a..].starts_with("-h") { digits(&r[a + 2..]) } else { 0 };
                if b > 0 {
                    return Some(format!("{}=w{}-h{}{}", &u[..i], less(&r[..a])?, less(&r[a + 2..a + 2 + b])?, &r[a + 2 + b..]));
                }
            } else if let Some(r) = r.strip_prefix('s').filter(|r| digits(r) > 0) {
                return Some(format!("{}=s{}{}", &u[..i], less(&r[..digits(r)])?, &r[digits(r)..]));
            }
        }
    }
    // (Apple's: …/300x300bb.jpg)
    u.match_indices('/').find_map(|(i, _)| {
        let r = &u[i + 1..];
        let a = digits(r);
        (a > 0 && r[a..].starts_with('x') && r[a + 1..].starts_with(&r[..a]) && r[2 * a + 1..].starts_with("bb.")).then(|| {
            let n = less(&r[..a]).unwrap_or(0);
            format!("{}/{n}x{n}{}", &u[..i], &r[2 * a + 1..])
        })
    })
}
/// Every other address for a cover that didn't come, in the order the page's coverMissed asks them (its coverTries):
/// the next one (cover_again), YouTube's thumbnail asked anew once more, Google's at 226 and 120 across, Apple's at 100,
/// YouTube's other thumbnails, Spotify's other sizes — none twice, and never its own.
fn cover_tries(u: &str) -> Vec<String> {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let put = |at: Option<(usize, usize)>, with: &str| at.map_or(String::new(), |(a, b)| format!("{}{with}{}", &u[..a], &u[b..]));
    // (Google's size, and what follows it up to the next / ? #: =w544-h544-l90-rj)
    let google = u.match_indices("=w").map(|(i, _)| i).find(|&i| {
        let r = &u[i + 2..];
        let a = digits(r);
        a > 0 && r[a..].starts_with("-h") && digits(&r[a + 2..]) > 0
    });
    let google = google.map(|i| (i, u[i..].find(['/', '?', '#']).map_or(u.len(), |j| i + j)));
    // (Apple's: /300x300bb.)
    let apple = u.match_indices('/').find_map(|(i, _)| {
        let r = &u[i + 1..];
        let a = digits(r);
        let b = if a > 0 && r[a..].starts_with('x') { digits(&r[a + 1..]) } else { 0 };
        (b > 0 && r[a + 1 + b..].starts_with("bb.")).then_some((i, i + a + b + 5))
    });
    // (YouTube's thumbnails: /hqdefault. and its kin; Spotify's size, in its picture's name)
    let thumb = ["/maxresdefault.", "/sddefault.", "/hqdefault.", "/mqdefault.", "/default."].iter().filter_map(|p| u.find(p).map(|i| (i, i + p.len()))).min();
    let spotify = u.find("i.scdn.co/image/ab67616d0000").map(|i| i + 28).filter(|&j| u.get(j..j + 4).is_some_and(|s| s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))).map(|j| (j, j + 4));
    let mut all = vec![cover_again(u).unwrap_or_default()];
    if u.contains("ytimg.com/") && !u.contains('?') {
        all.push(format!("{u}?nf=2"));
    }
    all.extend([put(google, "=w226-h226"), put(google, "=w120-h120"), put(apple, "/100x100bb."), put(thumb, "/hqdefault."), put(thumb, "/mqdefault."), put(thumb, "/default."), put(spotify, "1e02"), put(spotify, "4851")]);
    let mut seen = std::collections::HashSet::new();
    all.into_iter().filter(|x| !x.is_empty() && x != u && seen.insert(x.clone())).collect()
}
/// Every address a cover is asked at, in the page's order, with the wait before each (ms): its own; its other
/// addresses (cover_tries) 1.5 s on, then 3, 6, 12 and 20 s; then the row's other covers (the page's data-alt: the
/// full-size one, a YouTube song's own picture), each at once and then its own other addresses — none twice.
pub(crate) fn cover_plan(urls: &str) -> Vec<(String, u64)> {
    let mut plan: Vec<(String, u64)> = Vec::new();
    for u in urls.split(' ') {
        let mut k = 0;
        for x in std::iter::once(u.to_string()).chain(cover_tries(u)) {
            if !plan.iter().any(|p| p.0 == x) {
                plan.push((x, if k == 0 { 0 } else { (1500u64 << (k - 1).min(4)).min(20_000) }));
                k += 1;
            }
        }
    }
    plan
}

// a cover asked for: its id, its addresses (its own, and after a space each the row's other covers), its size, and
// which of cover_plan's tries it's at — and whether an address before it only couldn't be asked (its server busy…)
type Job = (String, String, u32, (usize, bool), egui::Context);

// Each image server's turn and rest: asked 300 ms apart at most when a cover is asked again, its turn half a minute
// ahead at most (the page's coverNext); one that said "too many" (429), or 500 and up, left alone for 10 minutes (the
// page's sw.js) — its covers asked for when that's over, in their turns.
fn hosts() -> &'static std::sync::Mutex<HashMap<String, (std::time::Instant, std::time::Instant)>> {
    static H: std::sync::OnceLock<std::sync::Mutex<HashMap<String, (std::time::Instant, std::time::Instant)>>> = std::sync::OnceLock::new();
    H.get_or_init(Default::default)
}
fn host_of(u: &str) -> String {
    u.split_once("://").map_or(u, |x| x.1).split(['/', '?', '#']).next().unwrap_or("").to_string()
}
fn turn(u: &str, wait: std::time::Duration) -> std::time::Instant {
    let now = std::time::Instant::now();
    let mut h = hosts().lock().unwrap();
    let (next, rest) = h.entry(host_of(u)).or_insert((now, now));
    let at = (now + wait).max(*rest).max((*next).min(now.max(*rest) + std::time::Duration::from_secs(30)));
    *next = at + std::time::Duration::from_millis(300);
    at
}
/// Its server left alone for `secs` from now, or as long as it already is (it's busy: REST, ten minutes).
pub(crate) fn rest(u: &str, secs: u64) {
    let now = std::time::Instant::now();
    let mut h = hosts().lock().unwrap();
    let till = &mut h.entry(host_of(u)).or_insert((now, now)).1;
    *till = (*till).max(now + std::time::Duration::from_secs(secs));
}
pub(crate) const REST: u64 = 600;
// Pictures a server has refused, by their addresses — each with its other sizes' (two sizes of one picture always share
// one of them) —: 2 or more, not asked of it again while it rests
static REFUSED: std::sync::LazyLock<std::sync::Mutex<HashMap<String, u8>>> = std::sync::LazyLock::new(Default::default);
fn sizes(u: &str) -> Vec<String> {
    let u = if u.contains("ytimg.com/") { u.split('?').next().unwrap_or(u) } else { u }; // (its thumbnails' signed extras apart)
    let mut all = cover_tries(u);
    all.push(u.into());
    all
}
/// It said "too many", or when to come back (net.rs: bytes): `said`, in how many seconds; None: it only
/// failed — once more is allowed.
pub(crate) fn refused(u: &str, said: Option<u64>) {
    let still = resting(u);
    rest(u, said.unwrap_or(0));
    let mut no = REFUSED.lock().unwrap();
    // (its server itself, while it rests: told to wait — all of that rest, whatever else of it only fails meanwhile —, or only failing)
    let n = no.entry(host_of(u)).or_default();
    *n = if said.is_some() { 2 } else if still { *n } else { 0 };
    for s in sizes(u) {
        let n = no.entry(s).or_default();
        *n = n.saturating_add(if said.is_some() { 2 } else { 1 });
    }
}
// When the next rest that keeps a cover from being asked for is over, and how many such have been
static KEPT_BACK: std::sync::Mutex<(Option<std::time::Instant>, u32)> = std::sync::Mutex::new((None, 0));
fn kept_back(u: &str) {
    let till = hosts().lock().unwrap().get(&host_of(u)).map(|h| h.1).filter(|t| *t > std::time::Instant::now());
    let mut k = KEPT_BACK.lock().unwrap();
    k.0 = k.0.into_iter().chain(till).min(); // (one still resting then is kept back anew)
}
/// How many times the servers' rests have ended with covers left to ask for: one more, and they're asked for now — the
/// phone's pictures (phone.rs), Song Wall's cards (wall.rs).
pub(crate) fn rests_over() -> u32 {
    let mut k = KEPT_BACK.lock().unwrap();
    if k.0.is_some_and(|t| t <= std::time::Instant::now()) {
        *k = (None, k.1.wrapping_add(1));
    }
    k.1
}
// a second 403 for one picture: its server's other sizes of it aren't asked for (after the first, one more is: a signed
// address's plain one is often there)
fn no_more(u: &str, why: &str) -> bool {
    let no = REFUSED.lock().unwrap();
    why == "HTTP 403" && sizes(u).iter().any(|s| no.get(s).is_some_and(|n| *n >= 2))
}
/// Whether a cover may be asked for at an address now: not while its server rests — but the song playing's (`now`), of
/// one that has only failed, not said to wait, till it has failed for that one too.
fn may(u: &str, now: bool) -> bool {
    !resting(u) || now && {
        let no = REFUSED.lock().unwrap();
        !sizes(u).iter().chain([&host_of(u)]).any(|s| no.get(s).is_some_and(|n| *n >= 2))
    }
}
pub(crate) fn resting(u: &str) -> bool {
    hosts().lock().unwrap().get(&host_of(u)).is_some_and(|h| h.1 > std::time::Instant::now())
}

// Covers that didn't come for want of an answer (offline a moment): asked for again when the internet's back — a cover
// that comes from it says so, and one of them is asked again every 30 s to see.
static MISSED: std::sync::Mutex<Vec<Job>> = std::sync::Mutex::new(Vec::new());
pub(crate) fn covers_back() {
    let back = std::mem::take(&mut *MISSED.lock().unwrap());
    for job in back {
        let at = turn(&job.1, std::time::Duration::ZERO);
        later(job, at);
    }
}

// the covers' timetable: a try sent to the four threads when it's due (the page's coverAsk)
fn later(job: Job, at: std::time::Instant) {
    static TT: std::sync::OnceLock<std::sync::mpsc::Sender<(std::time::Instant, Job)>> = std::sync::OnceLock::new();
    let tx = TT.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(std::time::Instant, Job)>();
        std::thread::spawn(move || {
            let (mut due, mut probed) = (Vec::<(std::time::Instant, Job)>::new(), std::time::Instant::now());
            loop {
                let now = std::time::Instant::now();
                let (go, wait): (Vec<_>, Vec<_>) = due.into_iter().partition(|x| x.0 <= now);
                due = wait;
                let probe = if now >= probed + std::time::Duration::from_secs(30) {
                    probed = now;
                    MISSED.lock().unwrap().pop()
                } else {
                    None
                };
                for (id, url, size, n, ctx) in go.into_iter().map(|x| x.1).chain(probe) {
                    ask_cover(id, url, size, n, ctx);
                }
                let next = due.iter().map(|x| x.0.saturating_duration_since(now)).min().unwrap_or(std::time::Duration::MAX);
                match rx.recv_timeout(next.min(std::time::Duration::from_secs(30))) {
                    Ok(x) => due.push(x),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        });
        tx
    });
    let _ = tx.send((at, job));
}

// The song playing's id: its cover is asked ahead of the rest, on a thread of its own, kept back by its server's rest only
// once that has refused it too (may), never by its turn, and kept when the others are dropped (thin) — the lyrics stage, the player, the Cover view, the island
// all show it, and a long list's covers asked first had it wait behind them (20 Dec: "Still … doesn't load properly")
static PLAYING: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub(crate) fn playing(id: &str) -> bool {
    let p = PLAYING.lock().unwrap();
    !p.is_empty() && id.trim_end_matches(" 600") == *p
}
// Covers that didn't come, by id: every address they were asked at, when to ask again (None: being asked now), how many
// times none came. One drawn again is asked again when that's come — 30 s, then twice as long each time, 16 min at most —
// or at once when it's drawn with an address it wasn't asked at (a song drawn bare before, or its YouTube match found
// since); never while it's being asked (two copies of one song with other addresses took turns asking every frame)
static TRIED: std::sync::LazyLock<std::sync::Mutex<HashMap<String, (String, Option<std::time::Instant>, u32)>>> = std::sync::LazyLock::new(Default::default);
fn want(covers: &Covers, id: &str, urls: &str) -> bool {
    let mut tried = TRIED.lock().unwrap();
    let ask = match covers.get(id) {
        None => true,
        Some(Some(_)) => false,
        Some(None) => tried.get(id).is_some_and(|e| e.1.is_some_and(|at| urls.split(' ').any(|u| !e.0.split(' ').any(|x| x == u)) || at <= std::time::Instant::now())),
    };
    if let (true, Some(e)) = (ask, tried.get_mut(id)) {
        for u in urls.split(' ').filter(|u| !e.0.split(' ').any(|x| x == *u)).collect::<Vec<_>>() {
            e.0 = format!("{} {u}", e.0).trim_start().to_string();
        }
        e.1 = None;
    }
    ask
}
fn missed(id: &str, urls: &str) {
    let mut tried = TRIED.lock().unwrap();
    let e = tried.entry(id.to_string()).or_insert((urls.to_string(), None, 0));
    e.2 += 1;
    e.1 = Some(std::time::Instant::now() + std::time::Duration::from_secs(15 << e.2.min(6)));
}
/// The library's covers made ready at the start (warm.rs), by id: never dropped by thin.
pub(crate) static READY: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);
/// … each as it's made there, till it's taken in (covers_in).
pub(crate) static WARMED: std::sync::Mutex<Vec<(String, (CoverTex, Option<moods::Mood>, Thumb))>> = std::sync::Mutex::new(Vec::new());
/// The graphics card gone (main.rs, forget): the covers made for it and not yet shown.
#[cfg(target_os = "android")]
pub fn gone() {
    crate::crash::aside((std::mem::take(&mut *GOT.lock().unwrap_or_else(|e| e.into_inner())), std::mem::take(&mut *WARMED.lock().unwrap_or_else(|e| e.into_inner()))));
}
/// Many covers (past 300, those made ready apart): all dropped but the song playing's and those (the rest read again as
/// they're shown).
fn thin(covers: &mut Covers) {
    if covers.len() <= 300 {
        return;
    }
    let ready = READY.lock().unwrap_or_else(|e| e.into_inner());
    if covers.len() > 300 + covers.keys().filter(|id| ready.contains(*id)).count() {
        covers.retain(|id, _| playing(id) || ready.contains(id) || id == NO_COVER_ID); // ponytail: every other cover dropped at once; an LRU if it shows
    }
}
/// Covers drawn since the last look with their picture, and without (warm.rs: a folder opened shows every one in its
/// first frame).
pub(crate) static DRAWN: [std::sync::atomic::AtomicU32; 2] = [std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0)];

fn ask_cover(id: String, url: String, size: u32, n: (usize, bool), ctx: egui::Context) {
    static ASK: std::sync::OnceLock<std::sync::mpsc::Sender<Job>> = std::sync::OnceLock::new();
    if playing(&id) {
        std::thread::spawn(move || fetch((id, url, size, n, ctx))); // (the song playing's: ahead of the list's)
        return;
    }
    let tx = ASK.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
        for _ in 0..4 {
            let rx = rx.clone();
            std::thread::spawn(move || {
                while let Ok(job) = { rx.lock().unwrap().recv() } {
                    fetch(job);
                }
            });
        }
        tx
    });
    let _ = tx.send((id, url, size, n, ctx));
}

fn fetch((id, url, size, (n, unsure), ctx): Job) {
    let plan = cover_plan(&url);
    let mut n = n.min(plan.len() - 1);
    let now = playing(&id);
    // (a song saved on this device: its own cover kept beside it, there with no internet too — saved.rs; then one kept
    // from before — neither waits for a server's rest)
    let read = |b: Vec<u8>| crate::edges::pictures::decode(&b).map(|im| (im, b)); // (a WebP too: Windows' own reader)
    let mut at = kept_at(&plan[0].0);
    let song = id.trim_end_matches(" 600");
    let mut got = crate::saved::kept_cover(song).and_then(read);
    let from_saved = got.is_some();
    got = got.or_else(|| at.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(read));
    // (before the terms are agreed to: asked for once they are — covers_back)
    if got.is_none() && !crate::net::agreed() {
        MISSED.lock().unwrap().push((id, url, size, (n, unsure), ctx));
        return;
    }
    // (its server left alone for now: asked when that's over, in its turn — the song playing's: at the next one that may be)
    let first = n;
    if got.is_none() {
        let end = if now { plan.len() } else { n + 1 };
        let Some(k) = (n..end).find(|&k| may(&plan[k].0, now)) else {
            let at = turn(&plan[n].0, std::time::Duration::ZERO);
            later((id, url, size, (n, unsure), ctx), at);
            return;
        };
        n = k;
    }
    let from = plan[n].0.clone();
    // (then the internet's, kept for next time — under its own address)
    let mut why = String::new();
    if got.is_none() {
        // (being fetched already — the start's warm-up's: read where it's kept once it's come, never asked twice)
        let mine = at.as_deref().map(fetching);
        if matches!(mine, Some(None)) {
            later((id, url, size, (n, unsure), ctx), std::time::Instant::now() + std::time::Duration::from_millis(300));
            return;
        }
        got = crate::net::bytes(&from).map_err(|e| why = e).ok().and_then(read);
        // (another server's, the cover's own not asked or busy: shown, not kept in its place)
        if (unsure || n > first) && host_of(&from) != host_of(&plan[0].0) {
            at = None;
        }
        if let (Some((_, b)), Some(f)) = (&got, &at) {
            keep_cover(f, b);
        }
        drop(mine);
        if got.is_some() {
            covers_back(); // (the internet answers: covers it didn't, asked for again)
        }
    }
    let unsure = unsure || n > first || !why.is_empty() && !not_there(&why);
    // (one that didn't come — its server busy, a moment offline, a size it hasn't got — asked for again at its other
    // addresses, a little later each time, then the row's other covers: cover_plan; none came for want of an answer:
    // asked for again when the internet's back)
    if got.is_none() && crate::net::on() {
        let mut k = n + 1;
        if busy(&why) {
            rest(&from, REST);
        }
        if busy(&why) && now || no_more(&from, &why) {
            k += plan.iter().skip(k).take_while(|p| host_of(&p.0) == host_of(&from)).count(); // (not its other sizes: another server's)
        }
        if let Some((next, wait)) = plan.get(k) {
            let wait = std::time::Duration::from_millis(*wait);
            let at = if now { std::time::Instant::now() + wait } else { turn(next, wait) };
            later((id, url, size, (k, unsure), ctx), at);
            return;
        }
        if !why.is_empty() && !why.starts_with("HTTP ") {
            MISSED.lock().unwrap().push((id.clone(), url.clone(), size, (0, false), ctx.clone()));
        }
    }
    if got.is_none() {
        missed(&id, &url);
        if !unsure {
            bare(&id, true);
        }
    }
    let img = got.map(|(im, _)| {
        let im = at_most(im, size).to_rgba8();
        let from = if from_saved { Some(Src::Saved(id.trim_end_matches(" 600").to_string())) } else { at.map(Src::Kept) };
        made(&ctx, egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im), &id, from)
    });
    GOT.lock().unwrap().push((id, img));
    ctx.request_repaint();
}

/// The covers that came since the last frame (from the internet, or read from song files), taken in: made already —
/// only those still wanted (one dropped since, by thin, is asked again when it's shown), and never over one come (a
/// none, or a second copy fading in over the one shown); and those made ready for the library (warm.rs), asked for yet
/// or not. `now`: the song playing's id — a new one's cover still coming (asked as a list's row, behind the others)
/// asked again on its own thread, ahead of them.
pub fn covers_in(ctx: &egui::Context, covers: &mut Covers, now: Option<&str>) {
    let now = now.unwrap_or("");
    let_go();
    let mut p = PLAYING.lock().unwrap();
    if *p != now {
        now.clone_into(&mut p);
        drop(p);
        for k in [now.to_string(), format!("{now} 600")] {
            if matches!(covers.get(&k), Some(None)) {
                covers.remove(&k);
            }
        }
    }
    let got = std::mem::take(&mut *GOT.lock().unwrap());
    for (id, img) in got {
        if let (Some(e), true) = (covers.get_mut(&id).filter(|e| e.is_none()), img.is_some()) {
            *e = img;
            if frosty(&id) {
                frost_later(ctx, covers, &id); // (wanted while it was being made)
            }
        }
    }
    for (id, m) in std::mem::take(&mut *WARMED.lock().unwrap_or_else(|e| e.into_inner())) {
        if !matches!(covers.get(&id), Some(Some(_))) {
            let wanted = frosty(&id);
            covers.insert(id.clone(), Some(m));
            if wanted {
                frost_later(ctx, covers, &id);
            }
        }
    }
}

/// A song file's cover, read from its tags and made on a thread of its own, one after another; it comes as a found
/// song's does (GOT), shown when it's come.
fn read_cover(id: String, src: String, big: u32, ctx: egui::Context) {
    type Job = (String, String, u32, egui::Context);
    static ASK: std::sync::OnceLock<std::sync::mpsc::Sender<Job>> = std::sync::OnceLock::new();
    let tx = ASK.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        std::thread::spawn(move || {
            for (id, src, big, ctx) in rx {
                // (a cover chosen for the song file comes first — ownsongs.rs —, then the file's own)
                let own = crate::saved::kept_cover(id.trim_end_matches(" 600"));
                let from = if own.is_some() { Src::Saved(id.trim_end_matches(" 600").to_string()) } else { Src::Tags(src.clone()) };
                let img = own.or_else(|| tags::read(std::path::Path::new(&src)).cover).and_then(|b| crate::edges::pictures::decode(&b)).map(|im| {
                    let im = at_most(im, big).to_rgba8();
                    made(&ctx, egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im), &id, Some(from))
                });
                if img.is_none() && !id.starts_with("q:") {
                    bare(&id, true); // (nothing in it, nor kept for it; an imported one's still being looked for)
                }
                GOT.lock().unwrap().push((id, img));
                ctx.request_repaint();
            }
        });
        tx
    });
    let _ = tx.send((id, src, big, ctx));
}

/// A found song's cover addresses, as it's asked for (cover): the catalogue's picture at 300 across; if it doesn't come,
/// the full-size one, then its YouTube upload's own picture — the page's row and its data-alt; a found song's match too,
/// once it's been looked for.
pub(crate) fn urls_of(t: &Track) -> String {
    let yt = crate::uploads::known_for(t, &[]).unwrap_or_default();
    let mut urls = vec![crate::search::art_url(&t.art, 300), t.art.clone(), if yt.is_empty() { String::new() } else { format!("https://i.ytimg.com/vi/{yt}/mqdefault.jpg") }];
    let mut seen = std::collections::HashSet::new();
    urls.retain(|u| !u.is_empty() && !u.contains(' ') && seen.insert(u.clone()));
    urls.join(" ")
}

/// The picture of a song that has none anywhere: NO COVER FOUND, drawn for the app.
pub(crate) const NO_COVER: &[u8] = include_bytes!("../assets/nocover.jpg");
// (… as a cover, one for all such songs, by this id)
const NO_COVER_ID: &str = " none";
// The songs with none: nothing in their file nor kept for them, no address known; or none of theirs had it.
static BARE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);
/// Whether a song has no picture anywhere, as it's found out (an imported one not found yet: once it's been looked for —
/// bridge.rs; one chosen for a song of your own: it has again).
pub(crate) fn bare(id: &str, none: bool) {
    let mut l = BARE.lock().unwrap();
    if none {
        l.insert(id.into());
    } else {
        l.remove(id);
    }
}
pub(crate) fn is_bare(id: &str) -> bool {
    BARE.lock().unwrap().contains(id)
}
/// Why a cover didn't come says there is none — its server doesn't have it —, not that it couldn't be asked for.
fn not_there(why: &str) -> bool {
    matches!(why, "HTTP 404" | "HTTP 410")
}
// … that its server has said "too many", or failed: it's left alone ten minutes (rest)
fn busy(why: &str) -> bool {
    why.strip_prefix("HTTP ").and_then(|c| c.parse::<u16>().ok()).is_some_and(|c| c == 429 || c >= 500)
}
fn no_cover(covers: &mut Covers, ctx: &egui::Context) -> Option<(egui::TextureId, Rect)> {
    if !covers.contains_key(NO_COVER_ID) {
        covers.insert(NO_COVER_ID.into(), None);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let img = crate::edges::pictures::decode(NO_COVER).map(|im| {
                let im = at_most(im, 600).to_rgba8(); // (as big as the Cover view shows it: its words stay sharp there)
                made(&ctx, egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im), NO_COVER_ID, None)
            });
            GOT.lock().unwrap().push((NO_COVER_ID.into(), img));
            ctx.request_repaint();
        });
    }
    had(covers, NO_COVER_ID)
}

pub fn cover(covers: &mut Covers, ctx: &egui::Context, t: &Track, room: &mut u32) -> Option<(egui::TextureId, Rect)> {
    if t.src.is_empty() && !matches!(covers.get(&t.id), Some(Some(_))) {
        // (the catalogue's picture, or its upload's own: asked for, shown when it comes)
        let urls = urls_of(t);
        if !urls.is_empty() && want(covers, &t.id, &urls) {
            if !covers.contains_key(&t.id) && !TRIED.lock().unwrap().get(&t.id).is_some_and(|e| e.2 > 0) {
                bare(&t.id, false); // (an imported song nobody had a cover of, played since: it has its upload's now — till that's not there either)
            }
            thin(covers);
            covers.insert(t.id.clone(), None);
            ask_cover(t.id.clone(), urls, 300, (0, false), ctx.clone());
        }
    }
    if !covers.contains_key(&t.id) {
        if *room == 0 {
            if !t.art.is_empty() || !t.src.is_empty() {
                DRAWN[1].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            return None;
        }
        *room -= 1;
        thin(covers);
        if t.src.is_empty() {
            TRIED.lock().unwrap().insert(t.id.clone(), (String::new(), Some(std::time::Instant::now()), 0)); // (drawn bare: asked for when it has a cover's address)
        }
        // (a file's as big as a found song's: 300 across, 600 for the Cover view's — its smaller copies made from that)
        let big = if t.id.ends_with(" 600") { 600 } else { 300 };
        let img = if let Some(n) = t.id.strip_prefix("demo:") {
            let k = n.parse::<f32>().unwrap_or(0.);
            let px: Vec<u8> = (0..96 * 96)
                .flat_map(|i| {
                    let (x, y) = ((i % 96) as f32 / 96., (i / 96) as f32 / 96.);
                    let d = ((x - 0.5).hypot(y - 0.56) * 9. - k).sin() * 0.5 + 0.5;
                    let hue = k * 0.9 + x * 1.2 + y * 0.6;
                    [(90. + 130. * (hue).sin().abs() * d) as u8, (40. + 150. * (hue + 2.1).sin().abs() * d) as u8, (70. + 160. * (hue + 4.2).sin().abs()) as u8, 255]
                })
                .collect();
            Some(egui::ColorImage::from_rgba_unmultiplied([96, 96], &px))
        } else {
            read_cover(t.id.clone(), t.src.clone(), big, ctx.clone()); // (none till it's come)
            None
        };
        covers.insert(t.id.clone(), img.map(|i| made(ctx, i, &t.id, None)));
    }
    let pic = had(covers, &t.id);
    if !t.art.is_empty() || !t.src.is_empty() {
        DRAWN[pic.is_none() as usize].fetch_add(1, std::sync::atomic::Ordering::Relaxed); // (one with a picture to show)
    }
    if pic.is_none() && !t.title.is_empty() && is_bare(&t.id) { no_cover(covers, ctx) } else { pic }
}

/// A cover that's in already, by its song's id (never asked for): its middle square.
pub fn had(covers: &Covers, id: &str) -> Option<(egui::TextureId, Rect)> {
    covers.get(id).and_then(Option::as_ref).map(|(tex, ..)| {
        let [w, h] = tex.size();
        let (w, h) = (w as f32, h as f32);
        let (cx, cy) = if w > h { ((1. - h / w) / 2., 0.) } else { (0., (1. - w / h) / 2.) };
        (tex.id(), Rect::from_min_max(pos2(cx, cy), pos2(1. - cx, 1. - cy)))
    })
}

/// The Cover view's own, bigger (600 across, as the page's player asks for it): a found song's asked for the first time
/// it's shown there, a file's read from its tags at that size; till it's come — or if it doesn't — the 300 one.
pub fn big_cover(covers: &mut Covers, ctx: &egui::Context, t: &Track, room: &mut u32) -> Option<(egui::TextureId, Rect)> {
    let file = !t.src.is_empty() && !t.id.starts_with("demo:"); // (a pretend song's is made up: its one size)
    let big = Track { id: format!("{} 600", t.id), src: if file { t.src.clone() } else { String::new() }, ..Default::default() };
    let url = crate::search::art_url(&t.art, 600);
    if t.src.is_empty() && !t.art.is_empty() && want(covers, &big.id, &url) {
        covers.insert(big.id.clone(), None);
        ask_cover(big.id.clone(), url, 600, (0, false), ctx.clone());
    }
    if covers.contains_key(&big.id) || file { cover(covers, ctx, &big, room) } else { None }.or_else(|| cover(covers, ctx, t, room))
}

/// A cover's copy for a box `w` across: the smallest still as many pixels across as it's shown (shrunk less than twice,
/// as a mipmap would); the picture itself when it has none smaller (LEVELS).
pub fn level(p: &egui::Painter, tex: egui::TextureId, uv: Rect, w: f32) -> egui::TextureId {
    let px = w * p.ctx().pixels_per_point();
    LEVELS.lock().unwrap().get(&tex).and_then(|l| l.iter().rev().find(|(lw, _)| *lw as f32 * uv.width() >= px).map(|l| l.1)).unwrap_or(tex)
}

// a cover in its rounded square: the picture, or the quiet fill the page gives a song without one
pub fn cover_at(p: &egui::Painter, th: &Th, r: Rect, radius: f32, pic: Option<(egui::TextureId, Rect)>) {
    cover_over(p, th, r, radius, None, pic);
}

/// The same over the picture it takes the place of (`was`: the same song's, under another id), which stays till this
/// one's all in.
pub fn cover_over(p: &egui::Painter, th: &Th, r: Rect, radius: f32, was: Option<(egui::TextureId, Rect)>, pic: Option<(egui::TextureId, Rect)>) {
    let draw = |(tex, uv): (egui::TextureId, Rect), a: f32| {
        p.add(RectShape::filled(r, radius, Color32::WHITE.gamma_multiply(a)).with_texture(level(p, tex, uv, r.width()), uv));
    };
    let a = pic.map_or(0., |x| smooth::seen(x.0)); // (one just come fades in where it is, over the quiet fill: smooth.rs)
    if a < 1. {
        match was {
            Some(x) => draw(x, 1.),
            None => {
                p.rect_filled(r, radius, th.hair());
            }
        }
    }
    if let Some(x) = pic {
        draw(x, a);
    }
}

/// A line of the queue's panel.
pub(crate) enum Item {
    Head(&'static str, Option<(&'static str, Act)>),
    Row { t: Track, play: Act, drop: Option<Act>, grip: Option<(bool, usize)> },
    Note(String),
}

/// The queue's rows as last drawn, for what moves, comes and goes from one frame to the next (its panel, below).
#[derive(Clone, Default)]
struct QAnim {
    frame: u64,                       // (the frame it was last drawn in)
    last: Vec<(String, Track, f32)>,  // (each row: its key — the song, and which time it's listed —, the song, where it was shown from the list's top)
    gone: Vec<(Track, f32, f64)>,     // (rows no longer listed: fading away where they were, since when)
    born: Vec<(String, f64)>,         // (rows that came while it was open: fading in, since when)
    s0: f32,                          // (the list's scroll as a row was taken by its handle)
    y0: f32,                          // (and where it was pressed: egui forgets that as it's let go)
}

/// What a frame's drawing is given: where to paint, the colours, the window's size, the page's side margin, the beat.
pub struct Cx {
    pub ctx: egui::Context,
    pub p: egui::Painter,
    pub th: Th,
    pub s: Rect,
    pub w: f32,
    pub h: f32,
    pub ppp: f32,
    pub pad: f32,
    pub kick: f32,
    pub dt: f32,
}

impl App {
    pub fn draw(&mut self, ui: &mut egui::Ui, dt: f32) -> Vec<Act> {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let mut acts: Vec<Act> = Vec::new();
        let s = ui.max_rect();
        let (w, h) = (s.width(), s.height());
        let ppp = ctx.pixels_per_point();
        crate::themes::look::FROST.store(self.frosted() && !self.still, std::sync::atomic::Ordering::Relaxed); // (Settings › Frosted panels, for every panel this frame: themes/look.rs)
        let glass = self.glass() && !self.still && !crate::settings::phone_card();
        gfx::LENS_WANT.store(glass, std::sync::atomic::Ordering::Relaxed);
        gfx::LENS.store(glass && gfx::LENS_THERE.load(std::sync::atomic::Ordering::Relaxed), std::sync::atomic::Ordering::Relaxed); // (Glass: themes/look.rs)
        crate::themes::look::KIND.store(self.glass_kind(), std::sync::atomic::Ordering::Relaxed);
        crate::themes::look::BOX.store(self.knob(crate::themes::look::SHAPE) == crate::themes::look::SHAPES[1], std::sync::atomic::Ordering::Relaxed); // (Settings › Button shape)
        let sheet = if self.glass() && crate::settings::phone_card() { 1 + self.glass_kind() } else { 0 }; // (a phone's: Glass.kt)
        if gfx::SHEET.swap(sheet, std::sync::atomic::Ordering::Relaxed) != sheet {
            gfx::COMING.store(true, std::sync::atomic::Ordering::Relaxed); // (its pictures anew, though nothing else on the screen moves)
        }
        let k60 = dt * 60.;
        let mut room = 1u32; // (covers read from files this frame)
        self.frost_ahead(&ctx); // (which covers can be drawn frosted: before any is made or taken in)
        covers_in(&ctx, &mut self.covers, self.pl.current.as_ref().map(|c| c.id.as_str()));
        self.warm_frame(); // (the frame before's covers, for the tests: warm.rs)
        self.flow_tick(); // (the clock of what moves by itself: paused.rs)
        self.fonts_chosen(); // (a lyrics font picked in Windows' box: fonts.rs)
        // (a box being typed in at the end of the last frame: an Esc that leaves it leaves only it — egui lets go of the box
        // on Esc before this frame's drawing, so it's asked of the last one)
        let was_typing = ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("typing-was"))).unwrap_or(false);

        // the mood: the one picked, or (Auto) the song's own: its cover's colours, or the mood its name picks; Mood swing:
        // every mood in turn, glided through by the clock, so slowly it never seems to change (moods.rs: swing)
        let pref = self.mood_pref();
        if pref == "Auto" {
            let cur = self.pl.current.as_ref();
            self.mood = cur.map_or(0, |c| moods::hash(&c.title) as usize % moods::AUTO); // (among the first 60 alone: moods.rs)
            self.auto = cur.and_then(|c| self.covers.get(&c.id)?.as_ref()?.1);
        } else if pref == moods::SWING_NAME {
            // (the exact clock while the backdrop moves, so its shapes glide too; a still one steps each two seconds, drawn
            // afresh at each: finer than the eye can tell at its pace)
            let still = self.bgq().still;
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(if still { 2. } else { 0.25 }));
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64());
            self.auto = Some(moods::swing(if still { (now / 2.).floor() * 2. } else { now }));
        } else if pref == "Custom" {
            self.auto = Some(self.custom_mood()); // (your own three colours: moods.rs)
        } else {
            self.auto = None;
        }
        // the colours — the backdrop's and every one on the screen — from where they are to the mood's over .6 s (the
        // user's "make it quicker": from .8), eased in and out (CSS's ease-in-out); a change during one carries on from
        // where it has got to
        let m = self.mood_now();
        crate::fonts::mood(m.a, m.b); // (the colour faces' palette: fonts.rs)
        let to = [ui::rgbf(m.bg), ui::rgbf(m.a), ui::rgbf(m.b), ui::rgbf(m.ink)];
        let tid = egui::Id::unique("mood-ease");
        type Ease = ([[f32; 4]; 4], [f32; 4], [[f32; 4]; 4], [f32; 4], f64);
        let (mut from, mut ffx, was, wfx, mut since) = ctx.data(|d| d.get_temp::<Ease>(tid)).unwrap_or((self.pal, self.fx, to, m.fx, f64::MIN));
        // (a new mood eased into; one that drifts — Mood swing — followed as it goes, the ease under way kept)
        let far = was.iter().flatten().zip(to.iter().flatten()).any(|(a, b)| (a - b).abs() > 0.02);
        if far || wfx.iter().zip(m.fx).any(|(a, b)| (a - b).abs() > 0.02) {
            (from, ffx, since) = (self.pal, self.fx, self.t);
        }
        ctx.data_mut(|d| d.insert_temp::<Ease>(tid, (from, ffx, to, m.fx, since)));
        let u = ((self.t - since) / 0.6).clamp(0., 1.) as f32;
        let e = ease_in_out(u);
        for c in 0..4 {
            for k in 0..4 {
                self.pal[c][k] = from[c][k] + (to[c][k] - from[c][k]) * e;
            }
            self.fx[c] = ffx[c] + (m.fx[c] - ffx[c]) * e;
        }
        if u < 1. {
            ctx.request_repaint();
        }
        let th = Th { bg: ui::col(self.pal[0]), a: ui::col(self.pal[1]), b: ui::col(self.pal[2]), ink: ui::col(self.pal[3]) };
        self.kbd_frame(&ctx, th.a); // (the keys: in with what opens, back when it closes — kbd.rs)

        // the beat, from what's being heard (the app's own sums: the low end against its own recent level)
        let live: Option<[u8; 512]> = self.flow_live();
        let bass = live.map_or(0., |f| f[2..12].iter().map(|&v| v as f32).sum::<f32>() / 2550.);
        let rate = |c: f32| 1. - (1. - c).powf(k60);
        self.bass_s += (bass - self.bass_s) * rate(if bass > self.bass_s { 0.5 } else { 0.1 });
        self.bass_avg += (self.bass_s - self.bass_avg) * rate(0.01);
        self.kick = ((self.bass_s - self.bass_avg * 0.92) * 5.).clamp(0., 1.);
        let kick = if live.is_some() { self.kick } else { 0. };
        // the backdrop's quality (the page's BGQ) and what it draws. One still picture — nothing in it moves, drawn afresh
        // only as the colours change — on software graphics (every pixel filled costs there: about ten frames a second at
        // 1280 × 800, whatever is drawn), at the quality's Off, and for the Gradient
        let (q, bg) = (self.bgq(), self.background());
        let bg = self.folderbg_frame(bg, dt); // (an open folder's own background, dipping to black to change: folderpics.rs)
        let bg = if bg == crate::extreme::mv::OWN { "Gradient" } else { bg }; // (Your video: over the Gradient — extreme/mv.rs)
        let frozen = self.still || q.still || bg == "Gradient";
        if !frozen {
            // (steady: livelier while playing — Tide as lively paused, the user's word; a background nearly still with less
            // motion — a theme's own scene keeps its pace)
            self.fx_t += dt * self.fx[2] * self.flow_k * (if self.playing || bg == "Tide" || self.flow_stops() { 1. } else { 0.35 }) * (if crate::cursor::motion() || self.theme().is_some() { 1. } else { 0.1 });
        }
        if let Some(at) = self.o.fxt {
            self.fx_t = at;
        }
        if self.playing {
            self.spin[0] += dt * TAU / 16.;
            self.spin[1] += dt * TAU / 7.;
            self.spin[2] += dt * TAU / 4.;
        }

        // the Cover background: the cover of the song playing — behind, its copy nearest a texel to 14 of the window's
        // px as it's spread (read softly by scenes.wgsl: a blur its shapes and colours read through — the user's word,
        // 15 Dec: "tooooooo blurred behind make it kinda visible but have a nice blur"; before, the one nearest 96
        // across, often 68: 37 px a texel), and in the middle the cover itself, sharp (the smallest
        // of its copies at least the size it's shown, so it never sparkles), both the card's own copies of it, nothing made
        // for it: taken once the card has it (a frame after it comes in), the ones before kept meanwhile, and again when the
        // window's size changes. A song without one, or none playing: the mood's own round glow
        let mut pic = None;
        let bg = if bg == crate::settings::SIDE && !self.side_by() { "Cover" } else { bg }; // (Extreme lyrics on: the Cover background's way)
        let side_by = bg == crate::settings::SIDE; // (Side by side: the cover at the left, the lyrics at the right)
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("side-by"), side_by)); // (for the stage: player)
        let own = if side_by { self.phone_side(w, h) } else { None }; // (a phone's: in its stage — phone.rs)
        if bg == "Cover" || side_by {
            if let Some(c) = &self.pl.current {
                cover(&mut self.covers, &ctx, c, &mut room);
                if let Some(Some((tex, _, thumb))) = self.covers.get(&c.id) {
                    let size = [w as u32, h as u32, side_by as u32]; // (and the layout: Extreme lyrics move Side by side's cover to the middle, at another size)
                    if self.cover_bg.as_ref().is_none_or(|(id, at, ..)| *id != c.id || *at != size) {
                        let side = own.map_or((0.78 * (h - 224.)).min(if side_by { 0.4 } else { 0.38 } * w).max(1.), |o| o[3]) * ppp; // (as scenes.wgsl's Cover shows it, in pixels)
                        let mut all = LEVELS.lock().unwrap().get(&tex.id()).cloned().unwrap_or_default();
                        all.insert(0, (tex.size()[0], tex.id())); // (the cover, then its copies, each half the one before)
                        let lv = all.iter().rev().find(|(lw, _)| *lw as f32 >= side).map_or(tex.id(), |l| l.1);
                        // (spread over the window's longer side 1.25 times, as scenes.wgsl's Cover spreads it)
                        let near = 1.25 * w.max(h) / 14.;
                        let soft = all.iter().min_by(|a, b| (a.0 as f32 / near).ln().abs().total_cmp(&(b.0 as f32 / near).ln().abs())).map_or(tex.id(), |l| l.1);
                        let rs = crate::intro::RS.get();
                        let (sharp, soft) = (tex.alone(lv), tex.alone(soft));
                        if sharp.is_some() || rs.is_none() || self.still {
                            // (which picture it is: the frame it was taken in — never two in one; its one pixel the cover's
                            // mean colour, shown where there's no card to read its copy from)
                            let m = thumb.quarters.iter().fold([0u32; 3], |a, q| [a[0] + q.r() as u32, a[1] + q.g() as u32, a[2] + q.b() as u32]).map(|v| (v / 4) as u8);
                            let key = gfx::Pic { id: self.fx_n as u64, w: 1, h: 1, rgba: vec![m[0], m[1], m[2], 255] };
                            self.cover_bg = Some((c.id.clone(), size, std::sync::Arc::new(key), sharp, soft));
                            self.drawn[0][0] = -1.;
                        } else {
                            ctx.request_repaint();
                        }
                    }
                    pic = self.cover_bg.as_ref().map(|x| x.2.clone());
                }
            }
        }
        if pic.is_none() && self.cover_bg.take().is_some() {
            self.drawn[0][0] = -1.; // (a still picture: drawn again without it)
        }
        let sharp = self.cover_bg.as_ref().and_then(|x| x.3.clone()).filter(|_| pic.is_some());
        let soft = self.cover_bg.as_ref().and_then(|x| x.4.clone()).filter(|_| pic.is_some());
        // (how bright the cover shows: eased toward what the stage wants — the stage's choice, a frame behind)
        let want = ctx.data(|d| d.get_temp::<f32>(egui::Id::unique("cover-want"))).unwrap_or(1.);
        let was = self.cover_k;
        self.cover_k += (want - self.cover_k) * (1. - (-dt / 0.28).exp());
        if (self.cover_k - want).abs() > 0.002 {
            ctx.request_repaint();
        }
        if (self.cover_k - was).abs() > 0.001 {
            self.drawn[0][0] = -1.; // (a still backdrop: drawn again while it eases)
        }
        // (its slow drift, 40 seconds out and 40 back: not on a still picture, at Low or with Windows' animations off, as the page)
        let drift = if (bg == "Cover" || side_by) && !frozen && q.name != "Low" && crate::cursor::motion() {
            let u = (self.o.fxt.map_or(self.flow, |t| t as f64) / 40. % 2.) as f32;
            ease_in_out(if u > 1. { 2. - u } else { u })
        } else {
            0.
        };

        // the backdrop, under everything: every frame, or every other at Low
        self.fx_n = self.fx_n.wrapping_add(1);
        let draw = if frozen || self.flow_k == 0. { self.soul_moved(bg) || self.pal.iter().zip(&self.drawn).any(|(a, b)| (0..3).any(|k| (a[k] - b[k]).abs() > 0.002)) } else { self.fx_n % (if crate::settings::phone_card() { self.phone_every(ppp) } else { q.every }) == 0 };
        let draw = draw && !self.drive_covers(); // (Drive mode over the whole window: the last one stays under it — trip.rs)
        if draw {
            self.drawn = self.pal;
        }
        // (the grain: the quality's — staying put on a still picture, at Low and with Windows' animations off; none on software
        // graphics, where the panels are plain too, or over the Gradient and Soul: their ground clean)
        let (kick_bg, gt) = if frozen { (0., 0.) } else { (kick, if q.name == "Low" || !crate::cursor::motion() { 0. } else { ((self.flow / 0.15) as u32 % 6) as f32 }) };
        let grain = if self.still || crate::settings::CLEAN.contains(&bg) { 0. } else { q.grain };
        // (the Background beat: the backdrop swelling and brightening with the bass, quick in and slow out)
        self.bg_kick += (if self.bg_beat() && !frozen { kick } else { 0. } - self.bg_kick) * rate(if kick > self.bg_kick { 0.5 } else { 0.1 });
        let mut globals = gfx::Globals { c0: self.pal[0], c1: self.pal[1], c2: self.pal[2], f: self.fx, ink: self.pal[3], time: self.fx_t + 40., kick: kick_bg, bass: self.bg_kick, calm: (!crate::cursor::motion()) as u8 as f32, dither: 0.006, oct: q.oct, qf: q.fx, grain, gy: -0.36, ppp, gt, drift, pic: pic.is_some() as u8 as f32 + sharp.is_some() as u8 as f32, light: self.cover_k, win: 1., ..Default::default() };
        if (bg == "Cover" || side_by) && !self.bg_beat() {
            globals.kick = 0.; // (the cover swells with the beat only when the Background beat is on)
        }
        if side_by {
            globals.side = w / 4.;
            if let Some([long, left, down, _]) = own {
                (globals.side, globals.vstep, globals.vgo) = (left, -long, down);
            }
        }
        let wait = self.themes_frame(bg, &mut pic, &mut globals, w, h); // (a theme's own scene: themes.rs)
        self.pictures_frame(bg, &mut pic, &mut globals, w, h, ppp); // (the Pictures background: your own — edges/pictures.rs)
        self.word_frame(bg, &mut pic, &mut globals, w, h, ppp); // (Soul: your word in the light — word.rs)
        self.wall_frame(bg, &mut pic, &mut globals); // (Song Wall: the songs you played — wall.rs)
        self.soul_frame(bg, &mut pic, &mut globals); // (Soul Lyrics: the song's — lyrics.rs)
        // the Visualiser, in the backdrop's place while a song is on the stage: given the music, its own clock, the kick. As
        // it comes or goes, the backdrop dims to black (.2 s), changes there and comes back (.35 s): a dip, never a cut —
        // the Visualiser begins from black itself; turned back half way, what was there comes back
        let want = self.view() == "Visualiser" && !self.home && self.pl.current.is_some();
        let veil_id = egui::Id::unique("vis-veil");
        let (mut shown, mut veil) = ctx.data(|d| d.get_temp::<(bool, f32)>(veil_id)).unwrap_or((want, 0.));
        let step = dt.clamp(0., crate::smooth::most() as f32);
        veil = if !crate::cursor::motion() {
            shown = want; // (less motion: changed at once, no dip)
            0.
        } else if shown != want {
            (veil + step / 0.2).min(1.)
        } else {
            (veil - step / 0.35).max(0.)
        };
        if veil >= 1. {
            shown = want;
        }
        ctx.data_mut(|d| d.insert_temp(veil_id, (shown, veil)));
        let veil = veil.max(self.folderbg_veil());
        let vis = if shown {
            let (pick, id) = (self.vis_pick(), self.pl.current.as_ref().map(|c| c.id.clone()));
            let look = self.vis.look(pick, id.as_deref());
            self.vis.k = self.flow_k;
            let heard = self.vis.hear(live.as_ref(), dt, !self.playing);
            (globals.time, globals.bass, globals.mid, globals.high, globals.kick) = (self.vis.t, heard.bass, heard.mid, heard.high, kick);
            (globals.vstep, globals.vgo) = (crate::vis::pace(dt) * self.flow_k, self.flow_k);
            Some((look, heard.row))
        } else {
            None
        };
        if vis.is_some() {
            self.drawn[0][0] = -1.; // (out of it, the backdrop is drawn again — even a still one)
        }
        self.check_speed(self.gap, vis.is_some() || !frozen);
        let q = &self.pictures_q(q, bg, vis.is_some()); // (your pictures: as sharp as the screen — edges/pictures.rs)
        let q = &self.word_q(q, bg, vis.is_some()); // (Soul too: its word is in it — word.rs)
        let q = &if (bg == "ASCII Hands" || bg == "ASCII Koi" || bg == crate::wall::NAME) && vis.is_none() { crate::settings::Bgq { res: 1., max_px: f32::INFINITY, dpr: f32::INFINITY, ..*q } } else { crate::settings::Bgq { ..*q } }; // (the ASCII ones: their characters need the window's own pixels, a softer copy stretched would blur them)
        // (a point of the screen counted as the quality's most pixels: a sharper screen's backdrop no sharper than soft light needs)
        let res = q.res * ppp.min(q.dpr) / ppp;
        let res = res * self.themes_scale(bg, q.name); // (a theme's heavy scene a little softer at Balanced and Low: themes.rs)
        // (a phone's: as few pixels a point as look the same, then stretched — settings.rs; its Visualiser two)
        let phone = crate::settings::phone_card();
        let res = if phone { (if vis.is_some() { 2. } else { self.phone_dots(bg) } / ppp).min(1.) } else { res };
        let res = if phone && res > 0.95 { 1. } else { res };
        globals.end[1] = self.phone_dim(&ctx, dt);
        globals.end[2] = css(&ctx, egui::Id::unique("glass-own-light"), self.extreme_covers() || bg == "Pictures", 0.4, crate::island::EASE); // (Glass over Extreme lyrics, a music video or one's own pictures: glass.wgsl)
        let (draw, res) = self.race_frame(&mut globals, draw, res, kick, vis.is_some(), w, h, ppp); // (Redline's race, drawn into the backdrop — race.rs)
        // (software graphics: the still picture at the window's own size, put on screen pixel for pixel — gfx.rs's still)
        // (… and the Visualiser at half the window's width and height, its look's work a quarter)
        let (res, max_px) = if self.still { (if vis.is_some() { 0.5 } else { 1. }, f32::INFINITY) } else { (res, q.max_px) };
        if phone && vis.is_none() && self.phone_plain() {
            // (the background picked, made under the page: there as the page goes)
            if let Some(rs) = crate::intro::RS.get() {
                if let Some(g) = rs.renderer.write().callback_resources.get_mut::<gfx::Gfx>() {
                    g.warm(&rs.device, gfx::scene(bg).unwrap_or(0));
                }
            }
            p.rect_filled(s, 0., th.bg); // (a phone's page has a ground of its own colour, as 1.6.5's: nothing drawn under it, nothing moving)
        } else {
            p.add(gfx::Layer::new(Some(gfx::Backdrop { scene: gfx::scene(bg).unwrap_or(0), globals, res, max_px: if phone { f32::INFINITY } else { max_px }, direct: self.phone_bare(), draw: draw || vis.is_some() && self.flow_k > 0., vis, pic, sharp: sharp.filter(|_| bg == "Cover" || side_by), soft: soft.filter(|_| bg == "Cover" || side_by), pick: matches!(self.panel, Some(Panel::Settings | Panel::Moods)), wait }), Vec::new()).callback(s));
        }
        if !(phone && vis.is_none() && self.phone_plain()) {
            self.race_tag(&ctx, &p, th, w, h, ppp); // (its circuit's name, as on television — never through a phone's page)
        }
        let dip = if veil > 0. { (255. * crate::island::bez(crate::island::EASE, veil)).round() as u8 } else { 0 };
        gfx::VEIL.store(dip, std::sync::atomic::Ordering::Relaxed); // (the panels' frost dips with it: gfx.rs)
        if veil > 0. {
            p.rect_filled(s, 0., Color32::from_black_alpha(dip));
            ctx.request_repaint();
        }
        if self.o.bare {
            return acts; // (--bare: the backdrop alone, to lay beside the page's own)
        }
        self.extreme_under(&p); // (Extreme lyrics: their place, over the backdrop and under everything else — extreme.rs)
        self.edges_under(&p); // (the screen's edges: their place, over the backdrop and under everything else — edges.rs)

        let pad = (w * 0.04).clamp(16., 56.);
        if crate::phone::on() {
            // (the phone's screens are Kotlin's, over this: only the stage is drawn here — phone.rs)
            self.phone_stage(ui, &Cx { ctx: ctx.clone(), p: p.clone(), th, s, w, h, ppp, pad, kick, dt }, &mut acts, &mut room);
            return acts;
        }

        // the window: dragged by its header, double-click to fill the screen, resized from its edges (none of it a place the
        // keys go: pressed and dragged, not Tabbed to — as the page's)
        let top = ui.interact(Rect::from_min_max(s.min, pos2(w, 58.)), egui::Id::unique("drag"), Sense::CLICK | Sense::DRAG);
        let gliding = self.gliding(); // (full screen gliding in or out: the window not dragged nor resized under it — main.rs)
        if top.drag_started() && !self.o.offscreen && !gliding {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if top.double_clicked() {
            acts.push(Act::Max);
        }
        if !self.maxed && !self.full && !gliding {
            use egui::{CursorIcon as C, ResizeDirection as D};
            let e = 6.;
            for (id, r, dir, cur) in [
                ("rz-n", Rect::from_min_max(s.min, pos2(s.max.x, s.min.y + e)), D::North, C::ResizeVertical),
                ("rz-s", Rect::from_min_max(pos2(s.min.x, s.max.y - e), s.max), D::South, C::ResizeVertical),
                ("rz-w", Rect::from_min_max(s.min, pos2(s.min.x + e, s.max.y)), D::West, C::ResizeHorizontal),
                ("rz-e", Rect::from_min_max(pos2(s.max.x - e, s.min.y), s.max), D::East, C::ResizeHorizontal),
                ("rz-nw", Rect::from_min_size(s.min, vec2(e * 2., e * 2.)), D::NorthWest, C::ResizeNwSe),
                ("rz-se", Rect::from_min_max(s.max - vec2(e * 2., e * 2.), s.max), D::SouthEast, C::ResizeNwSe),
                ("rz-ne", Rect::from_min_max(pos2(s.max.x - e * 2., s.min.y), pos2(s.max.x, s.min.y + e * 2.)), D::NorthEast, C::ResizeNeSw),
                ("rz-sw", Rect::from_min_max(pos2(s.min.x, s.max.y - e * 2.), pos2(s.min.x + e * 2., s.max.y)), D::SouthWest, C::ResizeNeSw),
            ] {
                let r = ui.interact(r, egui::Id::unique(id), Sense::DRAG);
                if r.hovered() || r.dragged() {
                    ctx.set_cursor_icon(cur);
                }
                if r.drag_started() && !self.o.offscreen {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                }
            }
        }

        // a page over the whole window (the library, a list), or the player; then what opens over either
        let cx = Cx { ctx: ctx.clone(), p: p.clone(), th, s, w, h, ppp, pad, kick, dt };
        self.edit_wheel(&ctx); // (a picture's editor open: island/edit.rs)
        let view_at = smooth::mark(ui); // (a page coming in, settling, as one layer; the player back: smooth.rs)
        match self.page.clone() {
            _ if self.drive_covers() => {} // (Drive mode over the whole window: nothing of either drawn under it — trip.rs)
            Some(View::Search) => self.find_page(ui, &cx, &mut acts, &mut room),
            Some(View::Artist(_) | View::Album(_)) => self.artist_page(ui, &cx, &mut acts, &mut room),
            Some(View::Explore) => self.explore_page(ui, &cx, &mut acts, &mut room),
            Some(View::Import) => self.bridge_page(ui, &cx, &mut acts, &mut room),
            Some(View::About) => self.about_page(ui, &cx, &mut acts, &mut room),
            Some(View::Podcasts | View::Audiobooks | View::Concerts | View::Radio) => self.shows_page(ui, &cx, &mut acts, &mut room),
            Some(View::Stats) => self.stats_page(ui, &cx, &mut acts, &mut room),
            Some(View::Smart(_)) => self.follow_page(ui, &cx, &mut acts, &mut room),
            Some(_) => self.page(ui, &cx, &mut acts, &mut room),
            None => self.player(ui, &cx, &mut acts, &mut room),
        }
        // (… and a page in place of another inside one: About's sections, a page over Explore, a show's, a period's)
        let inside = (self.about_shown(), self.explore_depth(), self.show_open(), self.stats_period());
        smooth::end(ui, "view", smooth::key(&(&self.page, self.drive_covers(), inside)), view_at, if self.page.is_none() { Look::Home } else { Look::Page });
        // (made ahead while nothing moves, so first openings don't make them in their first frame — smooth.rs: the mood
        // menu's cards' faces; the faces the queue's first rows' names need, a script's or the emoji's, as the queue was
        // then)
        smooth::ahead("cards", |k| self.theme_card_ahead(&p, k));
        smooth::ahead("queue", |k| {
            let Some(t) = self.pl.current.iter().chain(&self.pl.up_next).chain(self.pl.rest()).chain(self.radio_ahead()).nth(k) else { return false };
            txt(&t.title, 18., Fam::SerifI, th.ink).galley(&p);
            lbl(&t.artist, th.ink).galley(&p);
            k < 11 // (the twelve rows it shows first)
        });
        smooth::ahead("firsts", |k| self.first_words_ahead(&p, &th, w, h, pad, k)); // (Library's, Liked songs' and Search's first words)
        smooth::ahead("notes", |k| self.note_ahead(&cx, k)); // (Settings' and the mood menu's notes: settings.rs)
        // (what opens over either — a menu, a dialog, a sheet — grows in and fades away as one layer each: smooth.rs)
        let at = smooth::mark(ui);
        self.over(ui, &cx, &mut acts);
        smooth::pop(ui, "over", at, (self.menu.as_ref().map(|m| (&m.t.id, m.lists)), self.ask.is_some())); // (a menu's playlists, another song's)
        let at = smooth::mark(ui);
        self.saved_over(ui, &cx, &mut acts); // (Save for offline's question, With lyrics or Without lyrics: saved.rs)
        smooth::pop(ui, "saved", at, ());
        let at = smooth::mark(ui);
        self.island_edit(ui, &cx); // (Island picture's editor: island/edit.rs)
        smooth::pop(ui, "island-edit", at, ());
        let at = smooth::mark(ui);
        self.volume_over(ui, &cx, &mut acts); // (the small volume slider, by its button: volume.rs)
        smooth::pop(ui, "volume", at, ());
        let at = smooth::mark(ui);
        self.sounds_over(ui, &cx, &mut acts); // (the sound button's menu: sounds.rs)
        if !self.magazine(cx.w, cx.h) {
            smooth::pop(ui, "sounds", at, ()); // (the magazine's comes and goes in its own way: spread/quick.rs)
        }
        self.extreme_over(&cx);
        let at = smooth::mark(ui);
        self.trip_over(ui, &cx, &mut acts); // (Road trip's menu, and Drive mode over everything: trip.rs)
        smooth::pop(ui, "trip", at, ());
        let at = smooth::mark(ui);
        self.folderpics_over(ui, &cx, &mut acts); // (a library folder's menu: its own picture — folderpics.rs)
        smooth::pop(ui, "folderpics", at, ());
        let at = smooth::mark(ui);
        self.own_over(ui, &cx, &mut acts); // (a song file's editor, and what its threads said: ownsongs.rs)
        smooth::pop(ui, "own", at, self.own_open());
        self.edges_over(ui, &cx);
        self.voice_glow(&cx); // (the header's mic glowing, listening: as it is, not grown in — voice.rs)
        for (name, part) in [("voice", Self::voice_over as fn(&mut Self, &mut egui::Ui, &Cx, &mut Vec<Act>)), ("about", Self::about_over), ("insta", Self::insta_over), ("news", Self::news_over), ("people", Self::people_over), ("collab", Self::collab_over), ("story", Self::story_over), ("takeover", Self::takeover_over), ("scan", Self::scan_over)] {
            // (Listen together's reactions and share sheet: people/draw.rs; Mix with a friend's name box: collab.rs; Your
            // story: story.rs; Bring your library over?: takeover.rs)
            let at = smooth::mark(ui);
            part(self, ui, &cx, &mut acts);
            smooth::pop(ui, name, at, ());
        }
        let at = smooth::mark(ui);
        self.presets_over(ui, &cx, &mut acts); // (Share your settings, Add a code, Your presets: presets.rs)
        smooth::pop(ui, "presets", at, self.presets.dlg);
        self.gallery_over(ui, &cx); // (Gallery: the user's backgrounds, island pictures and themes from NFG — gallery.rs)
        self.pcfonts_over(ui, &cx); // (Settings › Lyrics font › Your PC's fonts…: sysfonts.rs)
        let at = smooth::mark(ui);
        self.picker(ui, &cx); // (the app's own colour picker, over every panel — Your story's colour too: picker.rs)
        smooth::pop(ui, "picker", at, ());
        self.trip_keys(&ctx, &mut acts); // (Drive mode's keys, after what opens over it: trip.rs)

        // ---------- the toast: a line said, gone in a few seconds ----------
        if let Some((words, from, until)) = &self.toast {
            // (the page's fade: in over .3 s, CSS's ease, from see-through and 30 % of its height lower; eased away at its
            // end: smooth.rs)
            let k = crate::island::bez(crate::island::EASE, ((self.t - from) / crate::cursor::secs(0.3) as f64).clamp(0., 1.) as f32).min(smooth::toast(self.t - from, until - self.t)); // (less motion: there at once, smooth.rs)
            let mut pt = p.clone();
            pt.multiply_opacity(k);
            let (fs, fw, ls, pad, lh) = crate::themes::look::toast_font(); // (a theme's own words and room: themes/look.rs)
            let say = |s: &str| txt(s, 10.5, Fam::Mono, th.bg).w(500.).ls(0.1).up().lh(14.175).galley(&p); // (500 10.5px/1.35)
            let g = txt(words, fs, Fam::Mono, th.bg).w(fw).ls(ls).up().lh(lh).wrap((w - 32. - 2. * pad).max(60.)).galley(&p);
            // (one with a button under its words, the page's .toast-act: Clear's Undo — edges/pictures.rs)
            let act = self.edges_toast_act(*until);
            let btn = act.as_ref().map(|(s, _)| say(s));
            let bh = btn.as_ref().map_or(0., |b| 9. + b.size().y + 12.);
            let size = vec2(g.size().x.max(btn.as_ref().map_or(0., |b| b.size().x + 28.)) + 2. * pad, g.size().y + 22. + bh);
            let r = Rect::from_min_size(pos2((w - size.x) * 0.5, h - 26. - size.y + (1. - k) * 0.3 * size.y), size);
            let gh = g.size().y;
            let round = if btn.is_some() { 18. } else { crate::themes::look::ends(r) }; // (.with-act; else a pill, on two lines too)
            if !crate::themes::look::toast(&pt, &th, r, round, &g, 1., pad) { // (a theme's own, faded with the rest: themes/look.rs)
            crate::pages::shadow(&pt, r, round, 16., 50., 0.5);
            pt.rect_filled(r, round, th.ink);
            pt.galley(pos2(r.center().x - g.size().x * 0.5, r.top() + 11.), g, th.bg);
            }
            let br = btn.map(|b| {
                let br = Rect::from_center_size(pos2(r.center().x, r.top() + 11. + gh + 9. + (b.size().y + 12.) * 0.5), b.size() + vec2(28., 12.));
                if !crate::themes::look::glass() || crate::themes::look::button(&pt, &th, br, crate::themes::look::B::Pill, false, 0., true).is_none() {
                    pt.rect_filled(br, crate::themes::look::ends(br), th.a);
                }
                pt.galley(br.center() - b.size() * 0.5, b, th.bg);
                br
            });
            if let (Some(br), Some((say, a))) = (br, act) {
                if ui::hit(ui, "toast-act", br, say).clicked() {
                    acts.push(a);
                }
            }
            if self.t >= *until {
                self.toast = None;
            }
        }

        // ---------- the window's own buttons, top right ----------
        let hide_win = self.hide_mark(ui); // (Hide controls: they fade away too — island.rs)
        let seen = 1. - self.full_k; // (full screen: they fade as the window glides there, and back as it glides out — main.rs)
        if seen > 0.001 && !cfg!(target_os = "android") {
            // (a phone's app has no window to minimize, maximize or close: none there)
            // (a box up that holds the keys — egui's modal layer, its sheet over all under it: they're pressed over it still, in
            // a layer of their own above it, as they were drawn over everything before)
            let boxed = ctx.memory(|m| m.top_modal_layer()).is_some();
            let ui = &mut ui.new_child(if boxed { egui::UiBuilder::new().layer_id(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("win-btns"))) } else { egui::UiBuilder::new() });
            for (i, (id, ic, label, a)) in [("win-min", &icons::WIN_MIN, "Minimize", Act::Min), ("win-max", if self.maxed { &icons::WIN_RESTORE } else { &icons::WIN_MAX }, "Maximize", Act::Max), ("win-close", &icons::WIN_CLOSE, "Close", Act::Close)].into_iter().enumerate() {
                let r = Rect::from_min_size(pos2(w - 138. + i as f32 * 46., 0.), vec2(46., 22.)); // (22 tall: ending where the header's tools begin, under them)
                let b = ui.interact(r, egui::Id::unique(id), Sense::click());
                ui::keyring(ui, &b, label);
                let on = css(&ctx, egui::Id::unique((id, "h")), b.hovered(), 0.2, crate::island::EASE); // (.winctl button: .2 s, CSS's ease)
                p.rect_filled(r, 0., if id == "win-close" { fade(Color32::from_rgb(0xe5, 0x48, 0x4d), on) } else { Color32::from_white_alpha((20. * on) as u8) }.gamma_multiply(seen));
                self.icons.paint(&p, ic, r.center(), 10., ui::mix(th.ink(0.65), Color32::WHITE, on).gamma_multiply(seen));
                if b.clicked() && !self.full {
                    acts.push(a);
                }
            }
        }
        self.hide_now(ui, hide_win, 0.);

        // ---------- the keys (not while a name is being typed, nor over a page: the page's top dialog). A control with the
        // keys (Tabbed to) takes Space and the arrows (egui's own: Space presses it, the arrows move the keys on); '/', '['
        // and ']' are their characters, as the page reads them — Shift or AltGr on many keyboards ----------
        self.kbd_end(&ctx, h); // (Page Up and Down; what has the keys: kbd.rs)
        let typing = self.ask.is_some() || self.page.is_some() || ctx.text_edit_focused();
        let held = ctx.memory(|m| m.focused()).is_some();
        let jump = self.jump() as f64;
        let pages = crate::swipe::arrows(&ctx); // (a panel's pages open: ← → swipe them — swipe.rs)
        ctx.input(|i| {
            use egui::Key::*;
            if typing {
                return;
            }
            for (k, a) in [
                (Space, Act::Toggle),
                (ArrowLeft, Act::Skip(-jump)),
                (ArrowRight, Act::Skip(jump)),
                (M, Act::Mood),
                (R, Act::Repeat),
                (Q, Act::Panel(Panel::Queue)),
                (F, Act::Full),
                (OpenBracket, Act::Sync(-0.1)),
                (CloseBracket, Act::Sync(0.1)),
                (Slash, Act::Open(View::Search)),
                (L, Act::Open(View::Library)),
                (V, Act::View),
            ] {
                let typed = matches!(k, OpenBracket | CloseBracket | Slash);
                if i.key_pressed(k) && (typed || !i.modifiers.any()) && !(held && matches!(k, Space | ArrowLeft | ArrowRight)) && !(pages && matches!(k, ArrowLeft | ArrowRight)) {
                    acts.push(a);
                }
            }
        });
        // (a panel's search line holding words: Esc clears them first — the panel stays; the next Esc closes, as before: pfind.rs)
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && crate::pfind::esc(&ctx, self.panel) {
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            // (Esc, one job a press, in this order: leave a box being typed in; close what's open — the name box, a menu, a
            // panel —; go back, one page a press, as Back goes (an artist's playlist: the artist's page), then home;
            // and with nothing left to go back from, leave full screen, gliding as F does (the user's "make the full
            // screen to exit when i click esc when i am on the home screen")
            let open = self.ask.is_some() || self.own_open() || self.menu.is_some() || self.panel.is_some() || self.page.is_some() || !(self.home || self.pl.current.is_none());
            if cfg!(target_os = "android") && !open && !was_typing && !self.full {
                // (the phone's Back with nothing left to close: the app goes to the background, as a phone's app does —
                // the music plays on: android.rs)
                #[cfg(target_os = "android")]
                crate::android::to_kotlin("leave", "");
            } else if self.full && !open && !was_typing {
                acts.push(Act::Full);
            } else if self.custom && self.panel == Some(Panel::Settings) && self.menu.is_none() && self.ask.is_none() && !self.own_open() {
                // (Customize: back to Settings, its search line cleared — as its Back goes, and the phone's)
                self.custom = false;
                crate::pfind::esc(&ctx, Some(Panel::Settings));
            } else {
                let closed = self.ask.is_some() || self.own_open() || self.menu.is_some() || self.panel.is_some();
                if self.ask.is_some() {
                    acts.push(Act::AskDone(false));
                }
                if self.own_open() {
                    acts.push(Act::Own(crate::ownsongs::Act::Done(false))); // (a song file's editor: closed, nothing saved — ownsongs.rs)
                }
                (self.menu, self.panel) = (None, None);
                if !closed {
                    acts.push(Act::Esc); // (what was open closed was this press's job: the page under it stays)
                }
            }
        }
        self.hide_shield(ui); // (Hide controls: hidden, a clear sheet over everything takes the first press — island.rs)
        let typing = ctx.text_edit_focused(); // (asked before data_mut: asked inside it, egui's lock is taken twice)
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("typing-was"), typing));
        acts
    }

    // the panel behind the controls or the icons (Frosted background: settings.rs, plates), put where `at` was kept for
    // it, `k` of it showing: the backdrop blurred under the page's colour, a hairline round it, as the panels have; running
    // into those near it (place.rs, Ground)
    fn plate(&self, c: &Cx, at: egui::layers::ShapeIdx, g: crate::place::Ground, rad: f32, k: f32) {
        let (r, k) = (g.r, k * g.op);
        if k <= 0. {
            return;
        }
        // (inside the window, 6 clear of its edges: a phone's whole panel, its corners and its hairline seen; its corners the
        // theme's own — square in Blocks and Tactical, 4 px in Ops, as their buttons')
        let r = r.intersect(Rect::from_min_max(pos2(6., 6.), pos2(c.w - 6., c.h - 6.)));
        let rad = match self.theme().map(|s| s.name) {
            Some("Blocks" | "Tactical") => 0.,
            Some("Ops") => 4.,
            _ => rad,
        };
        if self.still {
            c.p.set(at, RectShape::filled(r, rad, fade(c.th.bg, 0.92 * k)));
            return;
        }
        let px = |r: Rect| {
            let r = crate::themes::look::there(r);
            [r.min.x * c.ppp, r.min.y * c.ppp, r.width() * c.ppp, r.height() * c.ppp]
        };
        let mut tie = g.tie.map(|t| t.map(|v| v * c.ppp));
        tie[2][2] = g.tie[2][2]; // (no length: which are drawn first)
        let [n0, n1, n2, n3] = g.near.map(|n| n.map_or([0.; 4], px));
        let near = [n0, n1, n2, n3, tie[0], tie[1], tie[2]];
        let pane = gfx::Pane { near, ..crate::themes::look::frost_pane(px(r), rad * c.ppp, crate::island::hide_pane(1. - k * (1. - self.hide_k())), self.pal[0]) };
        c.p.set(at, gfx::Layer::new(None, vec![pane]).callback(c.s));
    }

    /// What the queue lists (its panel; the magazine's page of it: spread/queue.rs): the song playing, what you've added, the
    /// list from here on, what Autoplay has found.
    pub(crate) fn queue_items(&mut self) -> Vec<Item> {
        let mut items = Vec::new();
        let shuffled = self.pl.shuffling(); // (an episode's list: in its order, Shuffle on or not)
        let mut left = if shuffled { self.pl.shuffle_order(50) } else { Vec::new() };
        // (Autoplay's own at the end are listed under its head, while that's there: radio.rs)
        let auto = self.pl.current.is_some() && self.pl.repeat == crate::Repeat::Off;
        let theirs = if auto && self.radio_lists() { self.radio_tail().len() } else { 0 };
        let own = (if shuffled { self.pl.round_left() } else { self.pl.rest().len() }).saturating_sub(theirs);
        left.truncate(own);
        if let Some(c) = &self.pl.current {
            items.push(Item::Head("Now playing", None));
            items.push(Item::Row { t: c.clone(), play: Act::Panel(Panel::Queue), drop: None, grip: None });
        }
        if !self.pl.up_next.is_empty() {
            items.push(Item::Head("Next in queue", Some(("Clear", Act::ClearUp))));
            items.extend(self.pl.up_next.iter().enumerate().map(|(i, t)| Item::Row { t: t.clone(), play: Act::PlayUp(i), drop: Some(Act::DropUp(i)), grip: Some((true, i)) }));
        }
        if !left.is_empty() {
            items.push(Item::Head("Next from the list | shuffled", Some(("Shuffle off", Act::Shuffle))));
            for t in &left {
                let i = self.pl.queue.iter().position(|q| q.id == t.id).unwrap_or(0);
                items.push(Item::Row { t: t.clone(), play: Act::PlayRest(i), drop: None, grip: None });
            }
            if own > 50 {
                items.push(Item::Note(format!("Then {} more: every song once", own - 50)));
            }
        }
        if !shuffled && own > 0 {
            items.push(Item::Head("Next from the list", None));
            let at = self.pl.qi + 1;
            items.extend(self.pl.rest().iter().take(own.min(50)).enumerate().map(|(k, t)| Item::Row { t: t.clone(), play: Act::PlayRest(at + k), drop: Some(Act::DropRest(at + k)), grip: Some((false, at + k)) }));
            if self.experimental() && own > 50 {
                items.push(Item::Note(format!("Then {} more", own - 50)));
            }
        }
        let mut said = false;
        if auto {
            let (head, switch, rows, note) = self.radio_queue();
            said = !rows.is_empty() || note.is_some();
            items.push(Item::Head(head, Some(switch)));
            items.extend(rows.into_iter().map(|(t, play, drop)| Item::Row { t, play, drop, grip: None }));
            items.extend(note.map(|n| Item::Note(n.into())));
        }
        if self.pl.current.is_none() {
            items.push(Item::Note("Nothing playing yet. On any song, ⋯ › Add to queue.".into()));
        } else if self.pl.up_next.is_empty() && own == 0 && !said {
            items.push(Item::Note("Nothing up next. On any song, ⋯ › Add to queue.".into()));
        }
        items
    }

    // the player: the header, the stage, the timeline, the bar, the queue's panel
    fn player(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>, room_: &mut u32) {
        let (ctx, p, th, s, w, h, ppp, pad, kick) = (c.ctx.clone(), c.p.clone(), c.th, c.s, c.w, c.h, c.ppp, c.pad, c.kick);
        let mut room = *room_;
        let m = self.mood_now();
        let live: Option<[u8; 512]> = self.flow_live();
        let song = self.pl.current.is_some();
        let home = self.home || !song;
        let (t, d) = self.clock();
        let has_next = self.pl.has_next();
        // (where a press landed, for the panels' "a press outside closes it" — none while the colour picker is over them: a
        // press there is the picker's, Done and Cancel too, the panel staying under it — picker.rs)
        let pressed = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }).filter(|_| !crate::picker::is_open());
        self.themes_under(ui, c); // (Tactical's agent, under the rest: themes.rs)
        let spread = self.spread_on(w, h); // (the panel open is a page of the magazine: in the stage's place — spread.rs)
        self.spread_under(c);

        // ---------- the header: home and the name · the mood · the tools ----------
        let hide_top = self.hide_mark(ui); // (Hide controls: the header fades away upward — island.rs)
        crate::themes::look::hiding(self.hide_k(), -14.);
        let shade = th.shade();
        let up = ui::upright(w, h); // (a phone held upright: the tools on a row of their own under the name and the mood, as the page's phone styles)
        ui::scrim(&p, Rect::from_min_max(pos2(0., 0.), pos2(w, if up { 136. } else { 92. })), shade, 0.5, 0.); // (so the header's buttons read on a bright background too)
        // (the panels behind the icons and the controls — Frosted background —, each under what's drawn after it, its place known only then)
        let plates = css(&ctx, egui::Id::unique("plates"), self.plates(), 0.4, crate::island::EASE);
        let under = p.add(egui::Shape::Noop);
        let cy = 40.;
        let (hx0, hx1) = (pad, w - pad); // (the tools end as far in from the right as the logo starts from the left; the window's buttons above them, 22 tall)
        let mut x = hx0;
        // (the back arrow, as the page's .to-home: on the song's page and not in full screen; it grows in from nothing over
        // 0.4 s and fades in over 0.3, the name easing aside for it; under the pointer, the mood's colour)
        let shown = !home && !self.full;
        let grow_in = css(&ctx, egui::Id::unique("to-home-w"), shown, 0.4, (0.2, 0.8, 0.2, 1.));
        let seen = css(&ctx, egui::Id::unique("to-home-o"), shown, 0.3, crate::island::EASE);
        if grow_in > 0.001 {
            let c = pos2(x + 10. * grow_in, cy);
            let lit = if shown {
                let (r, _) = ui::round(ui, &th, "to-home", c, 36., "Back to the home screen (the song plays on)", true);
                let r = r.on_hover_text("Home");
                if r.clicked() {
                    acts.push(Act::Home(true));
                }
                css(&ctx, egui::Id::unique(("to-home", "h")), r.hovered(), 0.2, crate::island::EASE) // (round's own: the same)
            } else {
                0.
            };
            let clip = p.with_clip_rect(Rect::from_center_size(c, vec2(36. * grow_in, 36.)));
            self.icons.paint(&clip, &icons::HOME, c, 19., fade(ui::mix(th.ink, th.a, lit), seen));
            x += 34. * grow_in;
        }
        let named = self.app_name().to_string();
        let name = txt(&named, 28., Fam::SerifI, th.ink).ls(-0.01).el("brand");
        let fm = txt("FM", 9., Fam::Mono, th.a).w(500.).ls(0.15);
        // (the page's .brand: the mark, 11, the name, 11 and the sup's own 4, then FM)
        let brand = Rect::from_min_max(pos2(x, cy - 18.), pos2(x + 50. + name.width(&p) + 15. + fm.width(&p), cy + 18.));
        let br = ui::hit(ui, "brand", brand, &format!("About {}", self.app_name()));
        if let Some(t) = self.qpic.clone() {
            let s = vec2(t.aspect_ratio() * 36.4, 36.4);
            p.image(t.id(), Rect::from_center_size(pos2(x + 21., cy), s), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), egui::Color32::WHITE);
        } else {
            // (the logo, the melting record, in its own colours; under the pointer it never grows, at the user's word)
            self.icons.paint_logo(&p, pos2(x + 21., cy + 6.), 46.); // (its disc by the name's middle, the drips below)
        }
        let nr = name.paint(&p, pos2(x + 50., cy), Align2::LEFT_CENTER);
        fm.paint(&p, pos2(nr.right() + 15., cy + 1.), Align2::LEFT_CENTER); // (raised in the name's line, not centred in one of its own: where the page's sup is)
        if br.clicked() {
            acts.push(crate::about::open(""));
        }
        let wl = brand.right() - hx0;

        let nav: [(&str, &'static icons::Icon, f32, &str, Act); 6] = [
            ("nav-search", &icons::SEARCH, 19., "Search (/)", Act::Open(View::Search)),
            ("nav-library", &icons::LIBRARY, 19., "Library (L)", Act::Open(View::Library)),
            ("nav-together", &icons::TOGETHER, 19., "Listen together", Act::Panel(Panel::Together)),
            ("nav-settings", &icons::SETTINGS, 19., "Settings", Act::Panel(Panel::Settings)),
            ("nav-eq", &icons::EQ, 15., "Equalizer", Act::Panel(Panel::Eq)),
            ("nav-full", if self.full { &icons::FULL_EXIT } else { &icons::FULL }, 15., "Full screen (F)", Act::Full),
        ];
        let nav = self.voice_nav(nav); // (voice.rs: the mic after Search, as the page has it — Search one place further left; the others where they were)
        let before_cast = nav.iter().position(|n| n.0 == "nav-settings").unwrap_or(3); // (the buttons left of cast's: Search, the mic, Library, Listen together)
        let ids: Vec<&str> = nav.iter().take(before_cast).map(|n| n.0).chain(["nav-cast"]).chain(nav.iter().skip(before_cast).map(|n| n.0)).collect(); // (cast.rs: its button between Listen together and Settings)
        let kind = if self.theme().is_some() { "Theme" } else { "Mood" };
        let (ml, mn) = (lbl(kind, th.ink), lbl(m.name, ui::mix(th.a, th.ink, 0.4)).w(500.));
        // (the tools by their names in words — Settings › Top buttons, the user's "add an option which will show names
        // instead of logos for these buttons" —, where the window has room for them beside the name, the back arrow's room
        // counted so home and the song's page show the same, and the mood whole (a theme's round timer or dash at its
        // least), 48 apart from it; else their icons. Eased from the one to the other, each button's width and place, as
        // is a name's width when its words change: Full screen's)
        let full = self.full;
        let pill_w = |id: &str| lbl(nav_word(id, full), th.ink).w(500.).css_width(&p) + 28.; // (the words, 14 each side)
        let names = !up && self.top_names() && {
            let wt = ids.iter().map(|id| pill_w(id)).sum::<f32>() + 4. * (ids.len() - 1) as f32; // (4 between them: 32 between their words)
            let least = self.themes_hud_w(c, 0.).unwrap_or(24. + ml.css_width(&p) + 10. + mn.css_width(&p));
            hx1 - hx0 - (brand.width() + 34.) - wt >= least + 12. + 48.
        };
        let k = css(&ctx, egui::Id::unique("nav-names"), names, 0.4, crate::island::EASE);
        let now = ctx.input(|i| i.time);
        let widths: Vec<f32> = ids.iter().map(|id| if k > 0. { 36. + (css_to(&ctx, egui::Id::unique((*id, "nav-w")), pill_w(id), 0.4, crate::island::EASE, now) - 36.) * k } else { 36. }).collect();
        let n = widths.len().max(2) as f32;
        let rights = ui::from_right(&widths, hx1, if up { (hx1 - hx0 - 36. * n) / (n - 1.) } else { 12. - 8. * k }); // (12 between their discs, 4 between their names'; upright, spread across their own row, as the page's)
        let ty = if up { cy + 48. } else { cy };
        let boxes: Vec<Rect> = rights.iter().zip(&widths).map(|(r, bw)| Rect::from_min_max(pos2(r - bw, ty - 18.), pos2(*r, ty + 18.))).collect();
        self.plate(c, under, crate::place::Ground::alone(Rect::from_min_max(pos2(boxes[0].left() - 10., ty - 23.), pos2(hx1 + 10., ty + 23.))), 23., plates);
        let at = |id: &str| ids.iter().position(|x| *x == id).map_or(Rect::NOTHING, |i| boxes[i]);
        let (set_btn, eq_btn, together_btn) = (at("nav-settings"), at("nav-eq"), at("nav-together"));
        let mut cast_btn = Rect::NOTHING; // (cast.rs: its button, after Listen together's — drawn, and its place given to its panel)
        let wn = if up { 0. } else { hx1 - boxes[0].left() }; // (the tools, as wide as they are now — upright, on a row of their own)
        let apart = 12. + 36. * k; // (the mood from the tools: 12, or 48 from their names)
        // (the mood, made before the tools: Tab goes Home, About, the mood, then the tools, as the page's)
        let mood_btn = {
            // (a narrow window: the mood's name without its "Mood", as the page has it under 900 px, shortened if still too
            // long — not run under Search, a press there opening the moods: the tests' layout sweep, at 900 × 560)
            let fit = hx1 - hx0 - wl - wn - 36. - apart;
            let gap = 10.; // (the page's .mood: 10 between its parts)
            let words = if ml.css_width(&p) + gap + mn.css_width(&p) <= fit { vec![ml, mn] } else { let tr = mn.trail(); vec![mn.max(fit - tr)] }; // (widths as the page's: its spacing after the last letter in the room too)
            let wm = 24. + words.iter().map(|t| t.css_width(&p) + gap).sum::<f32>() - gap;
            // (a theme's round timer or dash in its place, in the room there is: themes.rs — one whose faces come or go as the
            // tools change between their icons and their names: faded out and in again, in the room it will have from
            // halfway, so that they come or go unseen)
            let swap = (k > 0. && k < 1.)
                .then(|| {
                    let n = ids.len() as f32;
                    [hx1 - hx0 - wl - 36. * n - 12. * (n - 1.) - 24., hx1 - hx0 - wl - ids.iter().map(|id| pill_w(id)).sum::<f32>() - 4. * (n - 1.) - 60.]
                })
                .filter(|e| self.themes_hud_w(c, e[0]).zip(self.themes_hud_w(c, e[1])).is_some_and(|(a, b)| (a - b).abs() > 0.5));
            let wm = self.themes_hud_w(c, swap.map_or(hx1 - hx0 - wl - wn - 12. - apart, |e| e[(k >= 0.5) as usize])).unwrap_or(wm);
            let lo = hx0 + wl + 12.;
            let mid = (hx0 + wl + hx1 - wn + 14. * k - wm) * 0.5; // (between the name and the tools' first words, as far from each)
            let mx = if up { (hx1 - 8. - wm).max(lo) } else { ((w - wm) * 0.5).clamp(lo, (hx1 - wn - apart - wm + (mid - (hx1 - wn - apart - wm)) * k).max(lo)) }; // (on the window's centre; pushed aside only where the tools need the room — by their icons, 12 from them; by their names, half way between the name and their first words, never nearer them than the name)
            let mr = ui::hit(ui, "mood", Rect::from_min_max(pos2(mx - 8., cy - 18.), pos2(mx + wm + 8., cy + 18.)), &format!("{kind} {}", m.name)).on_hover_text("Pick a mood (M cycles)"); // (the page's #mood: named by its words, its title)
            let hud = match swap {
                Some(_) => {
                    let mut p = c.p.clone();
                    p.multiply_opacity((1. - 2. * k).abs()); // (gone halfway)
                    self.themes_hud(&Cx { ctx: c.ctx.clone(), p, th: c.th, s: c.s, w: c.w, h: c.h, ppp: c.ppp, pad: c.pad, kick: c.kick, dt: c.dt }, pos2(mx, cy))
                }
                None => self.themes_hud(c, pos2(mx, cy)),
            };
            if !hud { ui::conic(&p, pos2(mx + 7., cy), 7., &[th.a, th.b, th.ink, th.a], self.spin[2]); }
            if !hud { ui::row(&p, pos2(mx + 24., cy), &words, gap); }
            if mr.clicked() {
                acts.push(Act::Panel(Panel::Moods));
            }
            mr.rect
        };
        for (i, (id, ic, size, label, a)) in nav.into_iter().enumerate() {
            if i == before_cast {
                cast_btn = self.cast_button(ui, c, acts, at("nav-cast"), k); // (made here: Tab goes to it after Listen together, as the page's)
            }
            let b = at(id);
            // (named as the page's buttons are, their title= words over them: the mic's title is what it's doing — voice.rs)
            let name = if id == "nav-voice" { "Voice: say a song, or what to do" } else { label };
            let r = ui::pill(ui, &th, id, b, name);
            let r = r.on_hover_text(label);
            // (the mic glowing, listening: its face drawn with its glow, where it is — voice.rs)
            if !(id == "nav-voice" && self.voice_at(b, k)) {
                nav_face(&p, &mut self.icons, ic, size, nav_word(id, full), b, k, if i == 0 { ui::mix(th.a, th.ink, 0.4) } else { th.ink }); // (Search in the mood's colour, lightened: the pure accent was lost on a violet picture)
            }
            if r.clicked() {
                acts.push(a);
            }
            if id == "nav-library" {
                self.saved_badge(&p, &th, pos2(b.right() + 5. + 2. * k, b.top() - 1. - 3. * k)); // (songs on their way here, counted in its corner: saved.rs — by its name, clear of its last letter)
            }
        }
        self.people_nav(&p, &th, together_btn, k); // (in a session: lit, how many listening — people/draw.rs)
        top_note(&ctx, &[self.top_names() as u8 as f32, k, hx0 + wl, mood_btn.left() + 8., mood_btn.right() - 8., hx1 - wn, hx1, set_btn.center().x]); // (the tests' log: top_log)
        self.hide_now(ui, hide_top, -14.);

        // ---------- the stage: home's big line, or the song — its cover, the ring round it (its lyrics come later) ----------
        let lift = if up { 110. } else if ui::low(h) { -56. } else { 0. }; // (the timeline over the song's row as far as "Play to carry on"'s oval goes round it: under the timeline, never over it) // (upright: the bar in three rows — the song, the transport, the time — and the timeline over them)
        let mid = Rect::from_min_max(pos2(pad, if up { 112. } else { 58. }), pos2(w - pad, if self.sing.on && !home && h < 750. { h - 210. - lift } else { h - 166. - lift })); // (short, with Sing on: its bar's top less 8 — sing.rs)
        let win = vec2(w, h);
        self.place_frame(&ctx, home); // (the song's page laid out your own way: its parts moved, sized, gone — place.rs)
        let mid = if home { self.place_home(mid, win) } else { self.place_room(crate::place::LYRICS, mid, win) };
        // (Side by side: the lyrics in the right half, the cover in the left)
        let side_by = ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("side-by"))).unwrap_or(false);
        let mid = if side_by && !home { Rect::from_min_max(pos2(mid.left().max(w / 2. + 12.), mid.top()), mid.max) } else { mid };
        let held = self.place_in(ui, crate::place::LYRICS, mid, win);
        let (stage_at, mut stage) = (smooth::mark(ui), 0); // (one view, or one song's, fading into another: smooth.rs)
        ctx.data_mut(|d| d.remove::<(egui::Pos2, f32)>(egui::Id::unique("np-land"))); // (the cover view's label, this frame: np_fly)
        if spread {
            stage = 60;
        } else if home {
            self.home_stage(ui, c, acts, &mut room, mid);
        } else if let Some(k) = self.paused_thing() {
            // (paused a while, and something of its own to show then: paused.rs — its cover, the Cover view's)
            // (Extreme lyrics' music video stays under it, held on its frame as the music is, never gone — the user's word,
            // 21 Dec: "make it so that the video also pauses instead of disappearing")
            self.extreme_bare();
            stage = 5 + crate::paused::THINGS.iter().position(|t| *t == k).unwrap_or(0) as u8;
            if k == "Cover" {
                stage = 3;
                if self.cover_bg.as_ref().is_none_or(|x| x.3.is_none()) {
                    self.place_record(ui, c, &mut room, mid, live.as_ref()); // (the record: a part of its own in Design — place.rs)
                }
            } else {
                self.paused_stage(c, &mut room, mid, k);
            }
        } else if self.view() == "Visualiser" {
            stage = 1; // (the Visualiser has the whole screen behind; its look is changed only in Settings › Show › Visualiser)
        } else if !self.stuck() && !self.status.starts_with('●') && !(self.eng.p[0].waiting && !self.eng.p[0].heard && self.resume.is_none() && self.pl.current.as_ref().is_none_or(|c| c.ep.is_empty())) {
            // (its lyrics: lyrics.rs. Its cover by itself where Settings > Show is Cover, or it has no timed words. Talk's
            // stage at once, while it opens too, as the page's epStage: lyrics/ep.rs)
            // (with the Cover background's own cover in the middle: no second one here, and its lyrics only where
            // Settings' Lyrics over the cover is On — the cover dimmed under them)
            stage = 2;
            let cov = self.cover_bg.as_ref().is_some_and(|x| x.3.is_some());
            if side_by && !cov {
                // (Side by side, the song's cover not here yet or none: its place kept, where scenes.wgsl draws it)
                let side = (0.78 * (h - 224.)).min(0.4 * w).max(1.);
                cover_at(&p, &th, Rect::from_center_size(pos2(w / 4., h / 2. - 54.), vec2(side, side)), 0.022 * side, None);
            }
            if (cov && !side_by && !self.cover_lyrics() && self.background() != crate::settings::SIDE) || self.view() == "Cover" || !self.lyrics_stage(ui, c, acts, &mut room, mid, live.as_ref()) {
                stage = 3;
                if !cov {
                    self.place_record(ui, c, &mut room, mid, live.as_ref()); // (the record: a part of its own in Design — place.rs)
                }
            }
        } else {
            stage = 4;
            if !self.stuck() && self.view() != "Cover" && (self.cover_lyrics() || self.cover_bg.is_none()) {
                self.extreme_soon();
            }
            let lean = self.lean_from(&p); // (it leans to the mouse, as the lyrics do: cursor.rs)
            let sz = (0.15 * w).clamp(40., 240.);
            // (the page's message for each: a song looked for, then found and its lyrics to come — or found, its sound to come
            // (only till it's first heard: a wait for it after that keeps the lyrics) —; offline — naming the song later in
            // the list that's saved here, if one is —; nothing to play)
            let later = if self.status.starts_with("◇ offline") { self.saved_ahead().map(|i| self.pl.queue[i].title.clone()) } else { None };
            let later = later.map(|l| format!("{} isn't saved. {l}, later in the list, is.", self.pl.current.as_ref().map_or("", |c| c.title.as_str())));
            let (big, small) = if !self.stuck() {
                ("Loading", if self.status.starts_with('●') { "finding the full song" } else if self.lyrics_asked() { "finding the lyrics" } else { "starting the sound" })
            } else if self.status.starts_with("◇ offline") {
                ("You're offline", later.as_deref().unwrap_or("this song isn't saved: saved songs play offline"))
            } else if self.status.contains("nothing playable") {
                ("No source", self.status.split_once(" | ").map_or("nothing playable for this one", |x| x.1)) // (or why: main.rs's song_failed)
            } else {
                ("Waiting", self.status.trim_start_matches(['◌', ' '])) // (the song's kept, and tried again by itself)
            };
            // (Side by side: in the words' half, no wider than it)
            let (pad, sz) = if side_by { (mid.left(), sz.min(100. * mid.width() / txt(big, 100., Fam::Lyr(0), th.a).ls(0.005).up().width(&p))) } else { (pad, sz) };
            let y = mid.center().y - (14. + 0.024 * h + 0.88 * sz) * 0.5;
            p.hline(pad..=pad + 34., y + 7., Stroke::new(1., th.a));
            lbl(small, th.a).max(mid.right() - pad - 46.).paint(&p, pos2(pad + 46., y + 7.), Align2::LEFT_CENTER);
            // (the page's ghost: its letters' outline alone, pulsing)
            let pulse = 0.15 + 0.85 * (0.5 - 0.5 * (self.t as f32 / 1.4 * std::f32::consts::PI).cos());
            txt(big, sz, Fam::Lyr(0), th.ink(pulse)).ls(0.005).up().ghost(&p, pos2(pad, y + 14. + 0.024 * h + 0.44 * sz), Align2::LEFT_CENTER);
            self.lean(&p, lean, mid);
        }
        // (home: its parts come in their own way — home_stage —, the view before fading out over them; what it shows
        // changed — Settings › Home, its folders, its daily lines: pages.rs's home_shows —: the same, home as it was receding)
        // (the Cover background's cover: full by itself on the stage, a faint ghost under words — lyrics, home's, a message)
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("cover-want"), if stage == 3 || (side_by && !home) { 1f32 } else { 0.3 })); // (Side by side's: whole beside its lyrics)
        smooth::end(ui, "stage", smooth::key(&(stage, self.pl.current.as_ref().map(|c| &c.id), if home { self.home_shows() } else { String::new() })), stage_at, if stage == 0 || stage == 60 { Look::Own } else { Look::Fade });
        self.np_fly(c, &mut room, mid, stage); // (home's Now playing cover, flying in over it: cover.rs)
        self.place_out(ui, held);

        // ---------- the timeline: the spectrum, what's played in the mood's colour ----------
        let hide_bot = self.hide_mark(ui); // (Hide controls: the timeline and the bar fade away downward — island.rs)
        crate::themes::look::hiding(self.hide_k(), 14.);
        ui::scrim(&p, Rect::from_min_max(pos2(0., h - 190. - lift), pos2(w, h)), shade, 0., 0.5); // (and the bar's)
        let under: [_; 24] = std::array::from_fn(|_| p.add(egui::Shape::Noop)); // (the panels behind the controls, under the timeline too: plate, once they're drawn — a piece put apart in Design has its own)
        let scrub = self.place_room(crate::place::TIMELINE, Rect::from_min_max(pos2(pad, h - 166. - lift), pos2(w - pad, h - 128. - lift)), win);
        let held = self.place_in(ui, crate::place::TIMELINE, scrub, win);
        let mut frac = if d > 0. { (t / d).clamp(0., 1.) as f32 } else { 0. };
        if song {
            let sk = ui.interact(crate::place::to(scrub), egui::Id::unique("seek"), Sense::click_and_drag());
            crate::cursor::hand(&sk); // (the page's hand over a slider: cursor.rs)
            // (with the keys, as the page's range: a thousandth of the song an arrow, a tenth Page Up and Down, Home and End)
            let by_keys = ui::slider_keys(ui, &sk, 0.001, 0.1);
            if by_keys != 0. {
                acts.push(Act::SeekTo((frac + by_keys).clamp(0., 1.) as f64));
            }
            ui::keyring(ui, &sk, "Seek");
            if let Some(at) = sk.interact_pointer_pos() {
                let f = ((at.x - scrub.left() - 8.) / (scrub.width() - 16.)).clamp(0., 1.);
                if sk.dragged() {
                    // (the song follows the pointer as it's dragged, as the page's oninput seeks: every 50 ms at most,
                    // once it's moved)
                    if self.scrub != Some(f) && self.scrub_at.elapsed() >= std::time::Duration::from_millis(50) {
                        self.scrub_at = std::time::Instant::now();
                        acts.push(Act::SeekTo(f as f64));
                    }
                    self.scrub = Some(f);
                }
                if sk.clicked() || sk.drag_stopped() {
                    acts.push(Act::SeekTo(f as f64));
                }
            }
            if !sk.dragged() && !sk.drag_stopped() {
                self.scrub = None;
            }
            frac = self.scrub.unwrap_or(frac);
        }
        // (its look — Settings › Timeline — drawn in timeline.rs; the music along it: the spectrum, bass on the left, over a
        // gentle idle wave)
        let (amp, speed) = if self.playing { (0.1, 260.) } else { (0.04, 900.) };
        let now = self.flow as f32 * 1000.;
        let level = |x: f32| {
            let heard = live.map_or(0., |f| (f[((x / scrub.width()).clamp(0., 1.).powf(1.5) * 380.) as usize] as f32 / 255.).powf(1.4));
            heard.max(amp * (1.2 + (x / 4. * 0.35 + now / speed).sin()))
        };
        let look = self.bar();
        let art = if look == "Vinyl" || look == "Film" { self.pl.current.as_ref().and_then(|c| { cover(&mut self.covers, &ctx, c, &mut room); had(&self.covers, &c.id) }) } else { None };
        let id = self.pl.current.as_ref().map_or("", |c| c.id.as_str());
        let parts = if look == "Chapters" { self.lyrics_parts(d) } else { Vec::new() }; // (its sections: the song map's rows)
        let still = self.line_still();
        self.tl.show(&p, &th, look, still, timeline::Now { r: scrub, frac, playing: self.playing, kick, ms: now, dt: c.dt, level: &level, dur: d, id, art, parts: &parts });
        let at = smooth::mark(ui);
        self.radio_bar(ui, &p, &th, scrub, acts); // (Repeat a part: its stretch on the timeline, its bar over it — radio.rs)
        smooth::pop(ui, "ab", at, ());
        self.place_out(ui, held);

        // ---------- the bar: the transport · the song · the time · the volume ----------
        let low = ui::low(h);
        let ring_k = if low { 0.62 } else { 1. }; // (sideways on a phone: the small play button)
        let by = if up { h - 84. } else if low { h - 38. } else { h - 68. };
        let gap = if up { (w - 2. * pad - 308.) / 6. } else { 0. }; // (upright: the transport spread across the width, as the page's)
        let mut x = pad;
        // (a window under 1280 wide, down to the least, 960: the bar's gaps, the volume slider and the song's name a little
        // smaller, step by step, so all of it still fits whole — at 1280 and over, as it always was)
        let fit = |small: f32, full: f32| small + (full - small) * ((w - 960.) / 320.).clamp(0., 1.);
        let held = self.place_in(ui, crate::place::BUTTONS, Rect::from_min_max(pos2(pad, by - 50.), pos2(if up { w - pad } else { pad + 322. }, by + 50.)), win);
        let has_art = self.pl.current.as_ref().and_then(|c| cover(&mut self.covers, &ctx, c, &mut room));
        let disc = self.pl.current.as_ref().and_then(|c| had(&self.covers, &c.id)); // (the play button's: its own alone, NO COVER FOUND can't be read there)
        let jump = self.jump();
        let (back_words, fwd_words) = (format!("Back {jump} seconds (←)"), format!("Forward {jump} seconds (→)")); // (the page's paintJump)
        for (id, ic, size, label, on, a) in [
            ("back10", &icons::BACK10, 22., back_words.as_str(), song, Act::Skip(-(jump as f64))),
            ("prev", &icons::PREV, 14., "Previous", song, Act::Prev),
            ("play", &icons::PLAY, 0., "", true, Act::Toggle),
            ("next", &icons::NEXT, 14., "Next", has_next, Act::Next),
            ("fwd10", &icons::FWD10, 22., fwd_words.as_str(), song, Act::Skip(jump as f64)),
        ] {
            let x0 = x;
            if id == "play" {
                // the ring's words turning round it, the disc in the mood's colour (the song's cover turning in it),
                // growing on the kick
                let c = pos2(x + 50., by);
                let hp = self.place_in(ui, crate::place::of(id), Rect::from_center_size(c, egui::Vec2::splat(100. * ring_k)), win); // (each button a part of its own in Design: place.rs)
                let r = ui::hit(ui, "play", Rect::from_center_size(c, egui::Vec2::splat(100. * ring_k)), "Play / pause");
                let words = self.knob(WORDS) != "Off";
                if !words {
                    self.place_ink(crate::place::of(id), Rect::from_center_size(c, egui::Vec2::splat(72. * ring_k))); // (the disc alone, at the most the beat makes of it, and a little)
                }
                if words {
                    ui::ring(&p, c, ring_k, &crate::q::swap(self.theme_badge().unwrap_or(BADGE), &self.qn), 8., th.ink, self.spin[0]);
                }
                // (the page's .core: 1.15 under the pointer, .88 held down — .45 s on its springy curve; the beat scales it all)
                let over = css_to(&ctx, egui::Id::unique("play-s"), if r.is_pointer_button_down_on() { 0.88 } else if r.hovered() && words { 1.15 } else { 1. }, 0.45, (0.3, 1.8, 0.5, 1.), self.t) * (1. + kick * 0.22);
                let over = over * ring_k;
                let cr = 27. * over;
                match disc {
                    _ if crate::themes::look::core(&p, &th, c, cr / 27., disc, self.spin[1]) => {} // (a theme's own shape: themes/look.rs)
                    Some((tex, uv)) => {
                        if smooth::seen(tex) < 1. {
                            p.circle_filled(c, cr, th.a); // (under a cover just come, fading in: smooth.rs)
                        }
                        ui::disc(&p, c, Some((tex, uv, self.spin[1], cr)), &[(0., Color32::WHITE), (cr - 0.5, Color32::WHITE), (cr + 0.5, Color32::TRANSPARENT)]);
                        let k = |a: f32| Color32::from_black_alpha((a * 255.) as u8);
                        ui::disc(&p, c, None, &[(0., k(0.6)), (cr * 0.4525, k(0.6)), (cr * 0.467, k(0.12)), (cr * 0.99, k(0.))]);
                    }
                    None => {
                        p.circle_filled(c, cr, th.a);
                    }
                }
                crate::themes::look::dome(&p, c, cr, 999.);
                self.icons.paint(&p, if self.playing { &icons::PAUSE } else { &icons::PLAY }, c, 16. * over, if disc.is_some() { Color32::WHITE } else { th.bg });
                self.themes_core(&p, c); // (Redline's rev counter: themes.rs)
                if r.clicked() {
                    acts.push(a);
                }
                self.place_out(ui, hp);
                x = x0 + fit(100., 102.) + gap;
                continue;
            }
            let c = pos2(x + 17., by);
            let hp = self.place_in(ui, crate::place::of(id), Rect::from_center_size(c, vec2(34., 34.)), win);
            let (r, col) = ui::round(ui, &th, id, c, 34., label, on);
            self.icons.paint(&p, ic, c, size, col);
            if size > 20. {
                txt(&jump.to_string(), 6.6, Fam::Mono, col).w(500.).ls(-0.04).paint(&p, pos2(c.x, c.y + 1.2), Align2::CENTER_CENTER);
            }
            if r.clicked() {
                acts.push(a);
            }
            self.place_out(ui, hp);
            x = x0 + fit(34., 36.) + gap;
        }
        let rep = self.pl.repeat;
        for (id, ic, label, on, a) in [
            ("shuffle", &icons::SHUFFLE, if self.pl.shuffle { "Shuffle: on" } else { "Shuffle: off" }, self.pl.shuffle, Act::Shuffle),
            ("repeat", &icons::REPEAT, ["Repeat: off (R)", "Repeat: all (R)", "Repeat: this song (R)"][rep as usize], rep != crate::Repeat::Off, Act::Repeat),
        ] {
            let c = pos2(x + 18., by);
            let hp = self.place_in(ui, crate::place::of(id), Rect::from_center_size(c, vec2(36., 36.)), win);
            let (r, col) = ui::round(ui, &th, id, c, 36., label, true);
            let col = if on { th.a } else { col };
            self.icons.paint(&p, ic, c, 16., col);
            if on {
                p.circle_filled(pos2(c.x, c.y + 13.5), 1.5, col);
            }
            if id == "repeat" && rep == crate::Repeat::One {
                txt("1", 8., Fam::Mono, col).w(500.).ls(0.).paint(&p, pos2(c.x + 11., c.y - 9.), Align2::CENTER_CENTER);
            }
            if r.clicked() {
                acts.push(a);
            }
            self.place_out(ui, hp);
            x += fit(36., 38.) + gap;
        }
        let now_l = if up { pad } else { x - 2. + fit(12., 24.) };
        let by = if up { h - 186. } else { by }; // (upright: the volume and the song on the row over the transport)
        self.place_out(ui, held);

        // (from the right: the volume, the time)
        let num = crate::volume::shown(self.vol); // (its number: every step the same change in loudness — volume.rs)
        let place = crate::volume::place(num); // (the slider: half to 100 %, half the booster)
        // (narrower than the least window — a bigger Interface size: no slider, as the page has it — room for the song's
        // name; its button and the wheel over it stay. From the least up, the slider: 48 wide there, 120 from 1280)
        let slider = w >= 959.5;
        let slw = fit(48., 120.);
        let ruler = self.ruler(); // (the volume's look: Settings › Volume slider)
        let vh = if ruler { 17. } else { 10. }; // (the ruler's room: volume.rs; Classic's line)
        let vr = Rect::from_min_max(pos2(w - pad - if slider { slw } else { 0. }, by - vh), pos2(w - pad, by + vh));
        let held = self.place_in(ui, crate::place::VOLUME, Rect::from_min_max(pos2(vr.left() - if slider { 40. } else { 36. }, by - 18.), pos2(vr.right(), by + 18.)), win);
        let pct = format!("Volume {}", crate::volume::pct(self.vol));
        if slider {
            let vs = ui.interact(crate::place::to(vr), egui::Id::unique("vol"), Sense::click_and_drag());
            crate::cursor::hand(&vs);
            if ruler {
                // (the ruler: held, its ticks go with the pointer; a press brings that tick under the needle — volume.rs)
                let x = vs.interact_pointer_pos().map(|at| crate::place::from_pos(at).x);
                let at = self.ruler_held(&ctx, &vs, x, vr.center().x, ctx.input(|i| i.stable_dt), acts);
                crate::volume::ruler(&p, &th, vr, at, 14., 9.5);
            } else {
                // (Classic, as it was: pressed or held, the volume where the pointer is, a whole number; a line — the ink
                // to 100 %, the mood's colour past it, faint after — and its dot)
                if let (true, Some(at)) = (vs.is_pointer_button_down_on(), vs.interact_pointer_pos()) {
                    let n = crate::volume::place_num(((crate::place::from_pos(at).x - vr.left() - 4.5) / (slw - 9.)).clamp(0., 1.) * 2.).round();
                    if n != num {
                        acts.push(Act::Vol(crate::volume::strength(n)));
                    }
                }
                let shown = if self.muted { 0. } else { place };
                let fill = vr.left() + slw * shown * 0.5;
                let line = |a: f32, b: f32, c: Color32| {
                    if b > a {
                        p.rect_filled(Rect::from_min_max(pos2(a, by - 0.5), pos2(b, by + 0.5)), 0., c);
                    }
                };
                line(vr.left(), fill.min(vr.left() + slw / 2.), th.ink);
                line(vr.left() + slw / 2., fill, th.a);
                line(fill, vr.right(), th.ink(0.2));
                let dot = pos2(vr.left() + 4.5 + (slw - 9.) * shown * 0.5, by);
                p.circle_filled(dot, 4.5, th.a);
                crate::themes::look::dome(&p, dot, 4.5, 999.);
            }
            // (with the keys, as the page's range: one an arrow, twenty Page Up and Down, its ends)
            let by_keys = ui::slider_keys(ui, &vs, 1., 20.);
            if by_keys != 0. {
                acts.push(Act::Vol(crate::volume::strength((num + by_keys).clamp(0., 300.))));
            }
            ui::keyring(ui, &vs, &pct);
        }
        let vc = pos2(vr.left() - if slider { 4. } else { 0. } - 18., by); // (no slider: the button at the edge, as the page's)
        let (r, col) = ui::round(ui, &th, "mute", vc, 36., if self.muted { "Unmute" } else { &pct }, true);
        let vi = if self.muted || self.vol == 0. { &icons::VOL_MUTE } else if num < 50. { &icons::VOL_LOW } else { &icons::VOL_HIGH };
        self.icons.paint(&p, vi, vc, 16., if self.vol > 1. && !self.muted { th.a } else { col });
        if !slider {
            self.volume_button(r.rect, r.clicked()); // (no slider in the bar: the button opens the small one — volume.rs)
        } else if r.clicked() {
            acts.push(Act::Mute);
        }
        // (the mouse wheel over it: 5 a notch, on through the booster)
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| crate::place::to(vr).union(r.rect).contains(at)) {
            self.wheel += ctx.input(|i| {
                i.events
                    .iter()
                    .map(|e| match e {
                        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => delta.y,
                        egui::Event::MouseWheel { delta, .. } => delta.y * 30.,
                        _ => 0.,
                    })
                    .sum::<f32>()
            });
            if self.wheel.abs() >= 30. {
                acts.push(Act::Vol(crate::volume::strength((((num / 5.).round() + self.wheel.signum()) * 5.).clamp(0., 300.))));
                self.wheel = 0.;
            }
        }

        self.place_out(ui, held);

        let time_r = vc.x - 18. - fit(12., 24.);
        let by = if up { h - 35.4 } else { by }; // (upright: the time and Sync on the last row, the one at each end)
        let (cur, dur) = (ui::mmss(t), ui::mmss(d));
        let sync = format!("sync {}{:.2}", if self.sync > 0. { "+" } else { "" }, self.sync);
        let sp = lbl(" ", th.ink).space(&p); // (the page's " / " between the two: a space each side)
        let tw = lbl(&cur, th.ink).css_width(&p) + sp + lbl("/", th.ink).css_width(&p) + sp + lbl(&dur, th.ink).width(&p);
        let sw = lbl(&sync, th.ink).width(&p);
        // (the time over Sync's row, the two on one middle, at the user's word ("make the time and the sync to be perfectly
        // on one another ... now the time is kinda to the right"): the middle where Sync's row at its widest — "sync +0.00",
        // − and + 20 wide, 8 from its words — ends where both ended; a long time never past that)
        let swide = lbl("sync +0.00", th.ink).width(&p).max(sw);
        let mid = if up { pad + tw / 2. } else { (time_r - (56. + swide) / 2.).min(time_r - tw / 2.) };
        let held = self.place_in(ui, crate::place::TIME, Rect::from_min_max(pos2((mid - tw / 2.).min(mid - (56. + swide) / 2.), by - 24.), pos2((mid + tw / 2.).max(mid + (56. + swide) / 2.), by + 24.)), win);
        let hc = self.place_in(ui, crate::place::CLOCK, Rect::from_center_size(pos2(mid, if up { by + 11.4 } else { by - 13. }), vec2(tw, 16.8)), win); // (the time and Sync, a part each in Design: place.rs)
        ui::row(&p, pos2(mid - tw / 2., if up { by + 11.4 } else { by - 13. }), &[lbl(&cur, th.ink), lbl("/", th.ink), lbl(&dur, th.ink(0.45))], sp);
        self.place_out(ui, hc);
        let nudge = th.ink(0.75);
        let mut nx = if up { w - pad - 56. - sw } else { mid - (56. + sw) / 2. };
        let time_l = (mid - tw / 2.).min(nx);
        let hs = self.place_in(ui, crate::place::SYNC, Rect::from_min_size(pos2(nx, by + 1.4), vec2(56. + sw, 20.)), win);
        for (id, sign, label, by_) in [("later", "−", "Show lyrics later", -0.1), ("sooner", "+", "Show lyrics sooner", 0.1)] {
            let c = pos2(nx + 10., by + 11.4);
            let r = ui::hit(ui, id, Rect::from_center_size(c, vec2(20., 20.)), label).on_hover_text("Lyrics early or late? Nudge them. Keys: [ and ]"); // (the page's .nudge title)
            // (the page's .nudge is all at 75 %: under the pointer, a button's ring and sign in the accent, at 75 % too — the
            // page's snaps there; here over .2 s, CSS's ease)
            let on = css(&ctx, egui::Id::unique((id, "h")), r.hovered(), 0.2, crate::island::EASE);
            let col = ui::mix(nudge, fade(th.a, 0.75), on);
            if let Some(k) = crate::themes::look::button(&p, &th, Rect::from_center_size(c, vec2(20., 20.)), crate::themes::look::B::Nudge, false, on, true) { k.words(&p, txt(sign, 10.5, Fam::Mono, col).ls(0.), c, Align2::CENTER_CENTER); } else { // (a theme's own: themes/look.rs)
            crate::themes::look::disc(&p, c, 9.5, Color32::TRANSPARENT, Stroke::new(1., ui::mix(fade(th.hair(), 0.75), col, on)));
            txt(sign, 10.5, Fam::Mono, col).ls(0.).paint(&p, c, Align2::CENTER_CENTER);
            }
            if r.clicked() {
                acts.push(Act::Sync(by_));
            }
            if id == "later" {
                lbl(&sync, nudge).paint(&p, pos2(nx + 28., by + 11.4), Align2::LEFT_CENTER);
            }
            nx += 28. + sw + 8.;
        }
        self.place_out(ui, hs);

        self.place_out(ui, held);

        // the song: its cover, its name, who's singing, what's happening; like, sing, the queue, more
        let by = if up { h - 186. } else { by };
        let now_r = if up { vc.x - 22. } else { time_l - fit(12., 24.) };
        let liked = self.pl.current.as_ref().is_some_and(|c| self.lib.is_liked(&c.id));
        let tune = self.pl.current.as_ref().is_some_and(|c| c.ep.is_empty()); // (an episode: no liking it, no song's options — the page's)
        let step = if slider { fit(30., 40.) } else { 27. }; // (five of them: closer in a small window, so the song's name keeps its room)
        let held = self.place_in(ui, crate::place::ACTIONS, Rect::from_min_max(pos2(now_r - 36. - 4. * step, by - 18.), pos2(now_r, by + 18.)), win);
        let mut queue_btn = Rect::NOTHING;
        // (from the right, 40 apart; made from the left, as the page's: Sound, Like, Sing, the queue, more — the order Tab goes)
        let sound = !self.sounds_on().is_empty();
        for (i, (id, ic, label, on, lit, a)) in [
            ("more", &icons::MORE, "Song options", tune, false, Act::MenuOff), // (its menu by the button, below: pages.rs's over())
            ("queue", &icons::QUEUE, "Queue (Q)", true, self.panel == Some(Panel::Queue), Act::Panel(Panel::Queue)),
            ("sing", if self.sing.on { &icons::SING_ON } else { &icons::SING }, "Sing: the voice turned down, the lyrics big", true, self.sing.on, Act::Sing(crate::sing::Act::Toggle)),
            ("like", if liked { &icons::HEART_ON } else { &icons::HEART }, if liked { "Remove from Liked songs" } else { "Add to Liked songs" }, tune, liked, Act::Like),
            ("sound", &icons::HEADPHONES, "Sound: 360 sound, Audio profile, Dream mode", true, sound, Act::Sounds), // (its menu by the button: sounds.rs)
        ]
        .into_iter()
        .enumerate()
        .rev()
        {
            let (c, d) = (pos2(now_r - 18. - step * i as f32, by), step.min(36.));
            let hp = self.place_in(ui, crate::place::of(id), Rect::from_center_size(c, vec2(d, d)), win); // (each a part of its own in Design: place.rs)
            let (r, col) = ui::round(ui, &th, id, c, d, label, on);
            if id == "sing" && lit {
                crate::pages::glow(&p, c, 12., 12., fade(th.a, 0.35)); // (Sing on: the mic glows, the page's drop-shadow)
            }
            // (Sing on, the page's .singb: the mic in the button's own colour, a line of the accent round it — sing.rs)
            let ring = id == "sing" && lit;
            self.icons.paint(&p, if ring { &icons::SING } else { ic }, c, 16., if lit && !ring { th.a } else { col });
            if ring {
                self.icons.paint(&p, &crate::sing::RING, c, 16., th.a);
            }
            if id == "queue" {
                queue_btn = r.rect;
            } else if id == "sound" {
                self.sounds_button(r.rect);
            }
            if r.clicked() {
                // (the song's options open by their button)
                acts.push(match (id, &self.pl.current) {
                    ("more", Some(t)) => Act::SongMenu(Menu { t: t.clone(), by: [r.rect.left(), r.rect.top(), r.rect.width(), r.rect.height()], list: None, lists: false }),
                    _ => a,
                });
            }
            self.place_out(ui, hp);
        }
        self.place_out(ui, held);
        // (moved, the song's name has a width of its own: not what the buttons beside it leave)
        let bx = if self.place_own(crate::place::SONG) { now_l + (0.26 * w).clamp(200., 420.) + if has_art.is_some() { 74. } else { 0. } } else { now_r - 36. - 4. * step };
        let held = self.place_in(ui, crate::place::SONG, Rect::from_min_max(pos2(now_l, by - 36.), pos2(bx, by + 36.)), win);
        let mut tx = now_l;
        let every = p.clone();
        if let Some((tex, uv)) = has_art {
            let cs = if up { 46. } else { 58. }; // (upright: 46, its margin 8 — the page's phone .now-cover)
            let at = Rect::from_min_size(pos2(tx, by - cs / 2.), vec2(cs, cs));
            let hc = self.place_in(ui, crate::place::COVER, at, win); // (the cover, the title, the artist and "from", a part each in Design: place.rs)
            // (a press: the other view — the page goes round Lyrics, Cover and Visualiser)
            let r = ui.interact(crate::place::to(at), egui::Id::unique("now-cover"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let to = self.lyrics_flip_name();
            ui::keyring(ui, &r, to);
            if r.clicked() {
                acts.push(Act::View);
            }
            // (the page's .now-cover: a soft shadow under it and a faint light edge; under the pointer a little bigger and
            // turned, on its springy .3 s)
            let k = css(&ctx, egui::Id::unique("now-cover-h"), r.hovered(), 0.3, (0.3, 1.6, 0.5, 1.));
            let rad = crate::themes::look::corner("now-cover", 4.); // (square in some themes: themes/look.rs)
            let (shown, turn, rad) = (Rect::from_center_size(at.center(), at.size() * (1. + 0.06 * k)), -2f32.to_radians() * k, rad * (1. + 0.06 * k));
            p.add(RectShape::filled(shown.translate(vec2(0., 10.)), rad, Color32::from_black_alpha(127)).with_blur_width(30.).with_angle(turn));
            p.add(RectShape::filled(shown, rad, th.hair()).with_angle(turn));
            p.add(RectShape::filled(shown, rad, Color32::WHITE.gamma_multiply(smooth::seen(tex))).with_texture(self::level(&p, tex, uv, shown.width() * crate::place::scale()), uv).with_angle(turn)); // (just come: fading in)
            p.add(RectShape::stroke(shown, rad, Stroke::new(1., Color32::from_white_alpha(18)), egui::StrokeKind::Outside).with_angle(turn));
            self.place_out(ui, hc);
            tx += cs + if up { 8. } else { 12. } + 4.; // (its margin, and the row's gap)
        }
        let room_w = (bx - tx).max(40.);
        let (title, artist) = self.pl.current.as_ref().map_or(("Silence, for now", "Nobody yet"), |c| (c.title.as_str(), if c.artist.is_empty() { "Unknown artist" } else { c.artist.as_str() })); // (the page's setNow)
        let song_words = (title.to_owned(), artist.to_owned()); // (a copy: the title and the artist each a part in Design, placed as they're drawn — place.rs)
        let (title, artist) = (song_words.0.as_str(), song_words.1.as_str());
        // (the last song, back as it was left: "Play to carry on from m:ss" — the page's words till Play, its at to the
        // second as the clock beside it reads it, the part of a second dropped (ui::mmss): rounded, 100.6 s said 1:41 by
        // a clock at 01:40 — on a line of its own under the artist's; once a song plays it fades, gone for the session
        // (resume is never back), the block gliding down to the cover's middle again. No "▶" in front: Windows drew it
        // as a blue emoji button — the user asked for it gone)
        let carry = match self.resume {
            Some(at) if self.status.is_empty() => Some(format!("Play to carry on{}", match at.max(0.) as u64 { s if s > 3 => format!(" from {}:{:02}", s / 60, s % 60), _ => String::new() })),
            _ => None,
        };
        let cid = egui::Id::unique("carry-line");
        let showing = carry.is_some();
        if let Some(s) = &carry {
            ctx.data_mut(|d| d.insert_temp(cid, s.clone()));
        }
        let cv = ctx.animate_bool_with_time(cid.with("on"), showing, crate::cursor::secs(0.3));
        let ck = cv * cv * (3. - 2. * cv);
        let carry = carry.or_else(|| ctx.data(|d| d.get_temp::<String>(cid))).filter(|_| ck > 0.);
        // (under 1280, a name a little too long for its room: its letters a little smaller, to 18 at the least, before "…")
        let fs = (0.028 * w).clamp(24., 38.) - fit(4., 0.);
        // (its tag after it, where it plays from and its quality — plays.rs —: as much of it said as leaves the name whole, at
        // 28 or more; by the shortest, a long name's letters smaller in a wide window too, till as much of it is seen as without)
        let wide = |fs: f32| txt(title, fs, Fam::SerifI, th.ink).ls(-0.015).el("title").width(&p); // (as it's drawn: some themes have it in capitals)
        let tw0 = wide(fs);
        // (while the carry line's words still go round the song: no tag in their way, the name as it is without one)
        let (tag_by, tag_to) = if carry.is_some() && self.carry_flies(&ctx) { (2, 0.) } else { self.tag_room(&p, room_w, tw0 * (28. / fs).min(1.), if w < 1280. { tw0 * 18. / fs } else { 0. }) };
        let tag_w = ctx.animate_value_with_time(egui::Id::unique("tag-room"), tag_to, crate::cursor::secs(0.35));
        let name_w = room_w - tag_w;
        let least = if w < 1280. { 18. } else { (fs * name_w / room_w).min(fs - (fs - 28.) * (tag_w / 60.).min(1.)) };
        // (twice: a theme may hold its letters' size)
        let fs = (0..2).fold(fs, |fs, _| match wide(fs) { t if t > name_w => (fs * name_w / t).max(least), _ => fs });
        let top = by - (fs + 2. + 8. + 16.8 + 16. * ck) * 0.5;
        let tt = txt(title, fs, Fam::SerifI, th.ink).ls(-0.015).el("title").max(name_w);
        let ht = self.place_in(ui, crate::place::TITLE, Rect::from_min_size(pos2(tx, top), vec2(tt.width(&p) + tag_w, fs)), win);
        // (a longer name than the last: the box behind it opens for it — the words come with it, never past its side)
        let edge = self.place_words().filter(|_| plates > 0.);
        let words = |wide: f32| match edge.map(|x| (x, ((x - tx) / wide.max(1.)).max(0.))) {
            Some((x, k)) if k < 0.97 => {
                let mut q = every.with_clip_rect(every.clip_rect().intersect(Rect::everything_left_of(x)));
                q.multiply_opacity(k.powi(4));
                q
            }
            _ => every.clone(),
        };
        let p = words(tt.width(&p));
        let title_r = tt.line(&p, pos2(tx, top), fs); // (its line as tall as its size: the letters where the page's are)
        let ink = tt.galley(&p).mesh_bounds;
        let mut q = words(title_r.width() + tag_w); // (as the box behind them opens for it, where it's just come)
        q.multiply_opacity(ctx.animate_bool_with_time(egui::Id::unique("tag-open"), tag_to > 0., crate::cursor::secs(0.35)));
        // (seen, and counted in the box behind them, only as far as its room is open: the two never wider than the song's own room)
        let open = title_r.right() + tag_w;
        q.set_clip_rect(q.clip_rect().intersect(Rect::everything_left_of(open + 2.)));
        let tag = if tag_w > 0. { self.tag(ui, &q, &th, tag_by, pos2(title_r.right() + 12., top + fs * 0.56)) } else { None };
        if ink.is_positive() {
            let mut ink = ink.translate(title_r.min.to_vec2());
            if let Some(t) = tag {
                ink = ink.union(t.with_max_x(t.right().min(open)));
            } else if self.plays.last.is_some() {
                ink.max.x = ink.max.x.max(open); // (its tag's room, while its sound is looked for: the box stands still)
            }
            self.place_ink(crate::place::TITLE, ink); // (its letters, accents and all, and its tag)
        }
        self.place_out(ui, ht);
        // (the artist, half the line at most; after it, 16 apart, "from" — the status (where the sound is from, the
        // song's lyrics: lyrics.rs) no longer here but beside "Now spinning" (stage.rs, the user's ask))
        // (where it was picked from — a list's name after the artist's, while the list's own songs play; a press opens it)
        let from = self.from.clone().filter(|_| !self.pl.from_up_next && self.pl.current.as_ref().is_some_and(|c| !self.radio_pick(&c.id) && self.pl.queue.iter().any(|q| q.id == c.id))).and_then(|v| {
            let name = match &v {
                View::Liked => "Liked songs".to_string(),
                View::Playlist(id) => self.lib.playlist(id)?.name.clone(),
                View::Search if !self.finder.picked.is_empty() => format!("\u{201c}{}\u{201d}", self.finder.picked),
                View::Library | View::Search | View::Import | View::About | View::Stats => return None,
                View::Podcasts | View::Audiobooks | View::Concerts | View::Radio => self.shows_from_name(&v)?, // (the show an episode was played from: shows.rs)
                View::Explore => self.explore_from()?, // (the list it was played from: explore.rs)
                View::Saved => "Downloads".to_string(),
                // ·
                View::Artist(_) | View::Album(_) => self.artist_name(&v).or_else(|| self.newest_from_name(&v))?, // (after a restart: as kept — newest.rs)
                View::Smart(id) => crate::follow::smart_name(id)?.to_string(),
            };
            Some((name, v))
        });
        let sy = top + fs + 10. + 8.4;
        let aw = alb(artist, th.ink).width(&p).min(room_w * if w < 1200. { 1. } else { 0.5 }); // (under 1200: the whole room — "from" after it shrinks first)
        let fw = alb("from", th.ink).css_width(&p) + alb(" ", th.ink).space(&p); // (a space after it, as the page's)
        let from_w = from.as_ref().map_or(0., |(name, _)| fw + alb(name, th.ink).css_width(&p) + 16.); // (16: its small arrow)
        let gaps = 16. * from.is_some() as u8 as f32;
        // (how much of "from" there's room for after an artist's `a`: short of it, it shrinks; under 1280 whole, or not there — never "FRO")
        let from_in = |a: f32| {
            let f = from_w * ((room_w - a - gaps) / from_w.max(1.)).clamp(0., 1.);
            if w < 1280. && f < from_w { 0. } else { f }
        };
        let p = words(aw + Some(from_in(aw)).filter(|f| *f > 1.).map_or(0., |f| gaps + f));
        // (the artist's own: a press opens their page, as the page's #artist — the ink, the accent under the pointer)
        let talk = self.pl.current.as_ref().and_then(Self::talk_words).map(|w| w.replacen("Go to", "open the", 1) + "'s page"); // (a show, a book, a concert: its own page)
        let named = match (artist.is_empty(), talk) { (true, _) => "Open artist page".to_string(), (false, Some(t)) => format!("{artist}: {t}"), (false, None) => format!("{artist}: open artist page") }; // (the page's label, and who it is)
        let ha = self.place_in(ui, crate::place::ARTIST, Rect::from_min_size(pos2(tx, sy - 8.4), vec2(aw, 16.8)), win);
        let ah = ui::hit(ui, "artist", Rect::from_min_size(pos2(tx, sy - 8.4), vec2(aw, 16.8)), &named);
        let on = ctx.animate_bool_with_time(egui::Id::unique("artist-h"), ah.hovered(), crate::cursor::secs(0.2));
        let ar = alb(artist, ui::mix(th.ink(0.55), th.a, on)).max(aw).paint(&p, pos2(tx, sy), Align2::LEFT_CENTER);
        if ah.clicked() {
            let mut go = Vec::new();
            if let Some(c) = &self.pl.current {
                self.artist_menu(c, &mut go); // (its Go to artist: artist.rs)
            }
            acts.extend(go.pop().map(|x| x.3));
        }
        self.place_out(ui, ha);
        let from_px = from_in(ar.width());
        let mut end = ar.right() + alb(artist, th.ink).trail(); // (16 after each one's width as the page's browser takes it)
        if let Some((name, v)) = from {
            let w = from_px;
            if w > 1. {
                // (a link back to the list it plays from — plain: its name in the mood's colour with a small arrow, brighter under
                // the pointer, a hand and "Go to the playlist"; a press opens the list scrolled to the song playing)
                let hint = match &v {
                    View::Album(_) => "Go to the album",
                    View::Artist(_) => "Go to the artist",
                    View::Search => "Go to the search",
                    View::Explore => "Go to the list",
                    View::Podcasts | View::Audiobooks | View::Concerts | View::Radio => "Go to the show",
                    _ => "Go to the playlist",
                };
                let hf = self.place_in(ui, crate::place::FROM, Rect::from_min_size(pos2(end + 16., ar.top() - 4.), vec2(w, ar.height() + 8.)), win);
                let r = ui::hit(ui, "from", Rect::from_min_size(pos2(end + 16., ar.top() - 4.), vec2(w, ar.height() + 8.)), &format!("{hint}: {name}")).on_hover_text(hint);
                let on = ctx.animate_bool_with_time(egui::Id::unique("from-h"), r.hovered(), crate::cursor::secs(0.2));
                let pf = p.with_clip_rect(p.clip_rect().intersect(crate::place::from(r.rect)));
                let ink = ui::mix(fade(th.a, 0.72), th.a, on);
                let nw = alb(&name, ink).css_width(&p).min((w - fw - 16.).max(0.));
                alb("from", ui::mix(th.ink(0.33), fade(th.a, 0.6), on)).paint(&pf, pos2(end + 16., sy), Align2::LEFT_CENTER); // (sy: the line's middle, as the artist's: its box is where its letters went)
                alb(&name, ink).max(nw + 0.5).paint(&pf, pos2(end + 16. + fw, sy), Align2::LEFT_CENTER);
                let ax = end + 16. + fw + nw + 9. + 2. * on;
                let st = Stroke::new(1.4, ink);
                pf.line_segment([pos2(ax - 2., sy - 3.5), pos2(ax + 1.5, sy)], st);
                pf.line_segment([pos2(ax + 1.5, sy), pos2(ax - 2., sy + 3.5)], st);
                end += 16. + w;
                if r.clicked() {
                    // (a search: it, run again; Explore's list: it, opened again; a list: opened at the song)
                    acts.push(if v == View::Search { Act::Find(self.finder.picked.clone()) } else if matches!(v, View::Podcasts | View::Audiobooks | View::Concerts | View::Radio) { Act::Shows(crate::shows::Act::Resume) } else if v == View::Explore { Act::Explore(crate::explore::Act::From) } else { self.newest_from_open(&v).unwrap_or(Act::OpenAt(v)) });
                }
                self.place_out(ui, hf);
            }
        }
        // (the carry line, under the artist's where the title starts: all its words while they fit, else shorter from the
        // front — the time last)
        let sy2 = sy + 16.;
        let says = carry.as_deref().map(|s| carry_says(s).into_iter().find(|x| alb(x, th.a).width(&p) <= room_w).unwrap_or_else(|| carry_says(s).pop().unwrap_or_default()));
        // (as it first shows, its words go round the song: a long oval round the cover, the song's name, the artist's and
        // the carry line — only as long as they are, never on towards the buttons (the user's ask), its right end gliding
        // when they change (a cover come in) — inside the bar, under the timeline, over the window's edge; then on round
        // its lower half and up into their line)
        let ends = tag.map_or(title_r.right(), |t| t.right()).max(end).max(tx + says.as_deref().map_or(0., |s| alb(s, th.a).width(&p)));
        let oval = carry_oval(if up { now_l + 6. } else { now_l }, by, ctx.animate_value_with_time(cid.with("oval"), ends, crate::cursor::secs(0.35)), bx);
        let p = every.clone();
        if let Some(s) = says {
            if self.carry_round(&p, oval, &s, pos2(tx, sy2), th.a.gamma_multiply(ck)) {
                self.place_ink(crate::place::SONG, oval);
            } else {
                let r = alb(&s, th.a.gamma_multiply(ck)).max(room_w + 0.5).paint(&p, pos2(tx, sy2), Align2::LEFT_CENTER); // (+0.5: its own width, never cut by a rounding)
                if showing {
                    self.place_ink(crate::place::SONG, r.expand2(vec2(8., 0.)));
                }
            }
        }
        self.place_out(ui, held);
        if plates > 0. {
            for (at, g) in under.into_iter().zip(self.place_grounds(&ctx, win, c.dt)) {
                self.plate(c, at, g, 28., plates);
            }
        } else {
            self.place_no_grounds();
        }
        let at = smooth::mark(ui);
        self.sing_bar(ui, c, acts); // (Sing's bar over the timeline while it's on: sing.rs)
        smooth::pop(ui, "sing", at, ());
        self.hide_now(ui, hide_bot, 14.);
        self.hide_trail(&p, &th, s, frac); // (and while they're away, a thin line for how far the song's got)

        self.place_design(ui, c); // (Settings › Layout › Design: the parts in their frames — place.rs)
        self.themes_over(&p, c); // (a theme's banners, sound effects, shift lights: themes.rs)
        self.kbd_into(&ctx); // (a panel opened from its button by a key: the keys go in with it, to its first control — kbd.rs)
        let panel_at = smooth::mark(ui); // (a panel grown in and faded away as one layer: smooth.rs)
        // ---------- the queue's panel: what plays next ----------
        if spread {
            let btn = match self.panel {
                Some(Panel::Settings) => set_btn,
                Some(Panel::Moods) => mood_btn,
                Some(Panel::Eq) => eq_btn,
                Some(Panel::Together) => together_btn,
                Some(Panel::Cast) => cast_btn,
                _ => Rect::NOTHING,
            };
            crate::themes::field(true);
            self.spread(ui, c, acts, &mut room, btn);
            crate::themes::field(false);
        } else if self.panel == Some(Panel::Queue) {
            let items = self.queue_items();
            let pw = 420f32.min(w - 32.);
            // (the page's .qpanel: 1 px of edge and 10 inside it; Back atop it (28.8); a head 12 over its words' 16.8, or its
            // link's 28.8, and 6 under — 2 only when first, and Back is; a row 52.6; a note 14 round its lines of 16.8,
            // wrapped; 2 between each)
            let heights: Vec<f32> = items
                .iter()
                .map(|it| match it {
                    Item::Head(_, act) => 12. + if act.is_some() { 28.8 } else { 16.8 } + 6.,
                    Item::Row { .. } => 52.6,
                    Item::Note(words) => 28. + txt(words, 10.5, Fam::Mono, th.ink(0.6)).ls(0.02).wrap(pw - 22. - 16.).lh(16.8).galley(&p).size().y,
                })
                .collect();
            let content = crate::settings::back_h() + heights.iter().sum::<f32>() + 2. * items.len() as f32;
            let view_h = content.min(ui::panel_max(w, h) - 22.);
            let panel = Rect::from_min_size(pos2(w - pad - pw, ui::panel_top(w, h)), vec2(pw, view_h + 22.));
            let view = panel.shrink(11.);
            // (pressed anywhere else: closed, as the page's panels are — the press still does what it lands on)
            if pressed.is_some_and(|at| !panel.contains(at) && !queue_btn.contains(at)) && self.drag.is_none() {
                self.panel = None;
            }
            let px_ = |r: Rect| [r.min.x * ppp, r.min.y * ppp, r.width() * ppp, r.height() * ppp];
            let own = crate::themes::look::panel(c, &p, panel, self.still); // (a theme's own panel, and the colours on it: themes/look.rs)
            let th = own.unwrap_or(th);
            if own.is_some() || crate::themes::look::frost(c, &p, panel, 18., 1.) {
            } else if self.still {
                // (software graphics: the panel plain — the page's colour and a hairline, no frosting to work out)
                p.rect_filled(panel, 18., ui::fade(th.bg, 0.96));
                p.rect_stroke(panel, 18., Stroke::new(1., th.ink(0.14)), egui::StrokeKind::Inside);
            } else {
                p.add(gfx::Layer::new(None, vec![gfx::Pane { rect: px_(panel), prm: [18. * ppp, 1., 0., 2.], tint: [self.pal[0][0], self.pal[0][1], self.pal[0][2], 0.72], ..Default::default() }]).callback(s)); // (the page's .moods: the page's colour at 72 %)
            }
            ui.interact(panel, egui::Id::unique("queue-panel"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses; not a place for the keys)
            let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| panel.contains(at));
            if over {
                self.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
            }
            self.scroll = self.scroll.clamp(0., (content - view_h).max(0.));
            let pc = p.with_clip_rect(view);
            let pointer = ctx.input(|i| i.pointer.interact_pos());
            let top = view.top() - self.scroll; // (the list's top, scrolled: rows' places are kept from it)
            let mut y = top;
            // (the page's Back at the list's top: it closes the queue)
            let keys = ui::keys_at(&ctx);
            if crate::settings::back(ui, &pc, &th, &mut self.icons, "q-back", pos2(view.left(), y), view, "Back: close Queue") {
                self.panel = None;
            }
            if ui::keys_came(&ctx, keys) {
                self.scroll += ui::into_view(Rect::from_min_size(pos2(view.left(), y), vec2(view.width(), crate::settings::back_h())), view);
            }
            y += crate::settings::back_h() + 2.;
            // the rows' motion (the page redraws its list at once): each row eased to its place as the page's .qrow moves,
            // .18 s on cubic-bezier(.2, .9, .3, 1) — one gone, those after it close up; a row that comes fades in, one
            // that goes fades away where it was (.25 s, .2 s). Just opened: all where they are. A row held by its handle
            // follows the pointer within its own list and the others make room, as the page's dragRow
            let qa_id = egui::Id::unique("queue-anim");
            let mut qa: QAnim = ctx.data(|d| d.get_temp(qa_id)).unwrap_or_default();
            let nr = ctx.cumulative_frame_nr();
            let fresh = qa.frame + 1 < nr;
            if fresh {
                (qa.last, qa.gone, qa.born) = (Vec::new(), Vec::new(), Vec::new());
            }
            qa.frame = nr;
            let keys: Vec<Option<String>> = items
                .iter()
                .scan(HashMap::<&str, usize>::new(), |seen, it| {
                    Some(match it {
                        Item::Row { t, .. } => {
                            let n = seen.entry(t.id.as_str()).or_insert(0);
                            *n += 1;
                            Some(format!("{}#{n}", t.id))
                        }
                        _ => None,
                    })
                })
                .collect();
            let now = self.t;
            let was: Vec<String> = qa.last.iter().map(|l| l.0.clone()).collect(); // (the rows drawn the frame before)
            for (key, t, at) in std::mem::take(&mut qa.last) {
                if !keys.iter().flatten().any(|k| *k == key) {
                    qa.gone.push((t, at, now));
                }
            }
            qa.gone.retain(|g| now - g.2 < 0.2);
            qa.born.retain(|b| now - b.1 < 0.25);
            if !qa.gone.is_empty() || !qa.born.is_empty() {
                ctx.request_repaint();
            }
            for (t, at, since) in qa.gone.clone() {
                // (a row gone: its cover and words, fading away where it was)
                let mut pg = pc.clone();
                pg.multiply_opacity(1. - crate::island::bez(crate::island::EASE, ((now - since) / 0.2) as f32));
                let r = Rect::from_min_size(pos2(view.left(), top + at), vec2(view.width(), 52.6));
                let pic = cover(&mut self.covers, &ctx, &t, &mut room);
                cover_at(&pg, &th, Rect::from_min_size(pos2(r.left() + 8., r.top() + 6.3), vec2(40., 40.)), 6., pic);
                txt(&t.title, 18., Fam::SerifI, th.ink).max(r.width() - 68.).paint(&pg, pos2(r.left() + 60., r.top() + 15.9), Align2::LEFT_CENTER);
                lbl(if t.artist.is_empty() { "Your music" } else { &t.artist }, th.ink(0.55)).max(r.width() - 68.).paint(&pg, pos2(r.left() + 60., r.top() + 38.2), Align2::LEFT_CENTER);
            }
            // (held by its handle: its list's rows, in order, by their handles' numbers; where it's held among them, and
            // where it would land — as far as the pointer's gone, in rows)
            const PITCH: f32 = 52.6 + 2.;
            let sect: Vec<usize> = items.iter().filter_map(|it| if let Item::Row { grip: Some((u, i)), .. } = it { (Some(*u) == self.drag.map(|d| d.0)).then_some(*i) } else { None }).collect();
            let held = self.drag.and_then(|(_, from)| sect.iter().position(|&i| i == from));
            let dy = held.map_or(0., |si| {
                let dy = ctx.input(|i| i.pointer.interact_pos().map_or(0., |p| p.y - qa.y0)) + self.scroll - qa.s0;
                dy.clamp(-(si as f32) * PITCH, (sect.len() - 1 - si) as f32 * PITCH)
            });
            let land = held.map(|si| (si as f32 + (dy / PITCH).round()) as usize);
            let mut lifted = None;
            for (k, ((it, ih), key)) in items.into_iter().zip(heights).zip(keys).enumerate() {
                let mut r = Rect::from_min_size(pos2(view.left(), y), vec2(view.width(), ih));
                y += ih + 2.;
                if let (Item::Row { t, grip, .. }, Some(key)) = (&it, &key) {
                    let at = r.top() - top;
                    let yid = egui::Id::unique(("qy", key.as_str()));
                    let mine = held.zip(grip.and_then(|(u, i)| (Some(u) == self.drag.map(|d| d.0)).then(|| sect.iter().position(|&x| x == i)).flatten()));
                    let new = !was.contains(key);
                    if new {
                        ctx.data_mut(|d| d.insert_temp(yid, (at, at, now - 1.))); // (where it is: never a glide from where it was another time)
                    }
                    let shown = match (mine, land) {
                        (Some((si, kk)), _) if si == kk => {
                            let at = at + dy; // (the one held: with the pointer, at once — and from there to its place once let go)
                            ctx.data_mut(|d| d.insert_temp(yid, (at, at, now - 1.)));
                            at
                        }
                        (Some((si, kk)), Some(to)) => css_to(&ctx, yid, at + if kk > si && kk <= to { -PITCH } else if kk < si && kk >= to { PITCH } else { 0. }, 0.18, (0.2, 0.9, 0.3, 1.), now),
                        _ => css_to(&ctx, yid, at, 0.18, (0.2, 0.9, 0.3, 1.), now),
                    };
                    r = r.translate(vec2(0., shown - at));
                    if new && !fresh {
                        qa.born.push((key.clone(), now)); // (one that wasn't there: fading in)
                    }
                    qa.last.push((key.clone(), t.clone(), shown));
                }
                let seen = r.intersect(view);
                // (what's in sight, and the row just past either edge, unseen: Tab reaches it, and given the keys it's
                // brought into view)
                if !r.intersect(view.expand2(vec2(0., 53.))).is_positive() {
                    continue;
                }
                let mut pc = pc.clone();
                if let Some(b) = key.as_ref().and_then(|key| qa.born.iter().find(|b| b.0 == *key)) {
                    pc.multiply_opacity(crate::island::bez(crate::island::EASE, ((now - b.1) / 0.25) as f32));
                }
                let lift = self.hide_mark(ui); // (the row held: drawn over the others, as the page's .dragging is)
                let keys = ui::keys_at(&ctx);
                match it {
                    Item::Head(words, act) => {
                        let ty = r.bottom() - 6. - if act.is_some() { 14.4 } else { 8.4 };
                        let head = lbl(words, th.a);
                        // (a phone: never under its button's words — shortened with "…" if it must be)
                        let head = match act { Some((say, _)) if up => head.max(r.width() - 16. - lbl(say, th.ink).width(&p) - 12.), _ => head };
                        head.line(&pc, pos2(r.left() + 8., ty - 8.4), 16.8); // (its letters where the page's are)
                        if let Some((say, a)) = act {
                            let b = lbl(say, th.ink);
                            let br = Rect::from_min_max(pos2(r.right() - 8. - b.width(&p), ty - 14.4), pos2(r.right() - 8., ty + 14.4)).intersect(view);
                            let hr = ui::hit(ui, &format!("qh{k}"), br, say);
                            // (.hist-h button: 55 %, whole under the pointer — the page's snaps; here .2 s, CSS's ease)
                            let ink = th.ink(0.55 + 0.45 * css(&ctx, egui::Id::unique(("qh-o", k)), hr.hovered(), 0.2, crate::island::EASE));
                            lbl(say, ink).paint(&pc, pos2(r.right() - 8., ty), Align2::RIGHT_CENTER);
                            // (the page's .link: its line a third of the word, the whole of it under the pointer — 0.5 s on
                            // (.7, 0, .2, 1); 1 px high, 1 over its box's foot)
                            let grow = css(&ctx, egui::Id::unique(("qh", k)), hr.hovered(), 0.5, (0.7, 0., 0.2, 1.));
                            pc.hline(br.left()..=br.left() + br.width() * (0.3 + 0.7 * grow), ty + 12.9, Stroke::new(1., ink));
                            if hr.clicked() {
                                acts.push(a);
                            }
                        }
                    }
                    Item::Note(words) => {
                        txt(&words, 10.5, Fam::Mono, th.ink(0.6)).ls(0.02).wrap(r.width() - 16.).lh(16.8).paint(&pc, pos2(r.left() + 8., r.top() + 14.), Align2::LEFT_TOP);
                    }
                    Item::Row { t, play, drop, grip } => {
                        let moving = grip.is_some() && self.drag == grip;
                        let ends = 8. + if drop.is_some() { 38. } else { 0. } + if grip.is_some() { 38. } else { 0. };
                        let pr = ui::hit(ui, &format!("qp{k}"), Rect::from_min_max(seen.min, pos2(r.right() - ends + 6., seen.max.y)), &format!("Play {}", t.title));
                        if !moving {
                            self.near(&pr, &t);
                        }
                        let hov = pointer.is_some_and(|at| seen.contains(at) && panel.contains(at));
                        // (the page's .qrow: the hairline under the pointer, 0.2 s; moved, lifted — the mood's colour in it and a
                        // shadow 10 down, 30 soft, at .5)
                        let lit = css(&ctx, egui::Id::unique(("qrow-h", k)), hov && !moving, 0.2, crate::island::EASE);
                        if moving {
                            // (as far in from the row's ends as it's soft, and at the list's foot down to the panel's: the row's as wide
                            // as its list, which cut it along a line)
                            ui::whole(&pc, r, r.expand2(vec2(0., 11.))).add(RectShape::filled(r.translate(vec2(0., 10.)).shrink2(vec2(15., 0.)), 10., Color32::from_black_alpha(127)).with_blur_width(30.));
                            if !crate::themes::look::piece(&pc, r, 10., fade(th.a, 0.25), 1., 1.) {
                                pc.rect_filled(r, 10., ui::mix(th.bg, th.a, 0.15));
                            }
                        } else if lit > 0. {
                            crate::themes::look::band(&pc, &th, r, 10., lit);
                        }
                        // (a 40 px cover in the middle of the row's 52.6: its name's line 19.8, 4, its artist's 16.8)
                        let pic = cover(&mut self.covers, &ctx, &t, &mut room);
                        cover_at(&pc, &th, Rect::from_min_size(pos2(r.left() + 8., r.top() + 6.3), vec2(40., 40.)), 6., pic);
                        let tw = r.width() - 60. - ends;
                        txt(&t.title, 18., Fam::SerifI, th.ink).max(tw).paint(&pc, pos2(r.left() + 60., r.top() + 15.9), Align2::LEFT_CENTER);
                        lbl(&t.artist, th.ink(0.55)).max(tw).paint(&pc, pos2(r.left() + 60., r.top() + 38.2), Align2::LEFT_CENTER);
                        if pr.clicked() {
                            acts.push(play);
                        }
                        let mut ex = r.right() - 18.;
                        if let Some(a) = drop {
                            let c = pos2(ex, r.center().y);
                            if view.contains(c) {
                                let (xr, col) = ui::round_in(ui, view, &th, &format!("qx{k}"), c, 36., &format!("Remove {} from the queue", t.title), true); // (pressed, and lit, only where it's seen: not on what's past the queue's edge)
                                self.icons.paint(&pc, &icons::X, c, 14., col);
                                if xr.clicked() {
                                    acts.push(a);
                                }
                            }
                            ex -= 38.;
                        }
                        if let Some((up, i)) = grip {
                            let c = pos2(ex, r.center().y);
                            if view.contains(c) {
                                let gr = ui.interact(Rect::from_center_size(c, vec2(36., 36.)).intersect(view), egui::Id::unique(("qg", up, t.id.as_str())), Sense::drag()); // (pressed only where it's seen: not on what's past the queue's edge)
                                let name = format!("Move {}: drag it, or up and down", t.title);
                                ui::keyring(ui, &gr, &name);
                                if gr.hovered() || gr.dragged() {
                                    ctx.set_cursor_icon(if gr.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                                }
                                // (the page's keys on the handle that has them: ↑ ↓ move its song a place in its part of the
                                // queue, the keys going with it — its id is the song's — and the row kept in view; egui's own
                                // move by the arrows put aside, as the library's handles have it: pages.rs)
                                if gr.has_focus() && self.drag.is_none() {
                                    let (u, dn) = ctx.input_mut(|k| (k.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), k.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)));
                                    if u || dn {
                                        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                                    }
                                    let (lo, hi) = if up { (0, self.pl.up_next.len()) } else { (self.pl.qi + 1, self.pl.queue.len()) };
                                    let to = if u { i.checked_sub(1).filter(|&j| j >= lo) } else if dn { Some(i + 1).filter(|&j| j < hi) } else { None };
                                    if let Some(to) = to {
                                        acts.push(Act::Move { up, from: i, to });
                                        self.scroll += ui::into_view(r.translate(vec2(0., (to as f32 - i as f32) * 54.6)), view);
                                    }
                                }
                                // (the page's .qgrip, an .icon-btn at .55: its 72 % ink at that, 16 px; under the pointer or
                                // moved, the whole ink on a hairline disc — 0.2 s, CSS's ease)
                                let on = css(&ctx, egui::Id::unique(("qg-h", up, t.id.as_str())), gr.hovered() || moving, 0.2, crate::island::EASE);
                                if on > 0. {
                                    if crate::themes::look::glass() {
                                        let r = Rect::from_center_size(c, vec2(36., 36.));
                                        crate::themes::look::band(&pc, &th, r, crate::themes::look::ends(r).min(18.), on);
                                    } else {
                                        crate::themes::look::disc(&pc, c, 18., fade(th.hair(), on), Stroke::NONE);
                                    }
                                }
                                self.icons.paint(&pc, &icons::GRIP, c, 16., th.ink(0.396 + 0.604 * on));
                                if gr.drag_started() {
                                    self.drag = Some((up, i));
                                    (qa.s0, qa.y0) = (self.scroll, ctx.input(|i| i.pointer.press_origin().map_or(c.y, |p| p.y)));
                                }
                            }
                        }
                        if moving {
                            lifted = Some((lift, self.hide_mark(ui)));
                        }
                    }
                }
                if ui::keys_came(&ctx, keys) {
                    self.scroll += ui::into_view(r, view); // (the keys came to it: brought into view)
                }
            }
            // the row held: over the others (what it drew moved to the end); let go, it lands where the others made room
            if let Some((from, to)) = lifted {
                ctx.graphics_mut(|g| {
                    let list = g.entry(ui.layer_id());
                    let mut moved = Vec::new();
                    for i in from.0..to.0 {
                        list.mutate_shape(egui::layers::ShapeIdx(i), |s| moved.push((s.clip_rect, std::mem::replace(&mut s.shape, egui::Shape::Noop))));
                    }
                    for (clip, s) in moved {
                        list.add(clip, s);
                    }
                });
            }
            if let (Some((up, from)), Some(to)) = (self.drag, land.and_then(|l| sect.get(l))) {
                if ctx.input(|i| i.pointer.any_released()) {
                    acts.push(Act::Move { up, from, to: *to });
                }
            }
            ctx.data_mut(|d| d.insert_temp(qa_id, qa));
            if ctx.input(|i| !i.pointer.any_down()) {
                self.drag = None;
            }
        } else {
            self.drag = None;
        }
        match self.panel.filter(|_| !spread) {
            Some(Panel::Settings) => self.settings(ui, c, acts, pressed, set_btn),
            Some(Panel::Moods) => self.settings(ui, c, acts, pressed, mood_btn),
            Some(Panel::Eq) => self.eq_panel(ui, c, acts, pressed, eq_btn),
            Some(Panel::Together) => self.people_panel(ui, c, acts, pressed, together_btn),
            Some(Panel::Cast) => self.cast_panel(ui, c, acts, pressed, cast_btn),
            Some(Panel::Sync) => self.sync_panel(ui, c, acts, pressed),
            _ => {}
        }
        smooth::end(ui, "panel", if self.panel.is_some() { smooth::key(&self.panel) | 1 } else { 0 }, panel_at, if self.magazine(w, h) { Look::Own } else { Look::Pop }); // (a page comes and goes in its own way)

        *room_ = room;
    }

    /// Whether the carry line's words still go round (carry_round, below), or are about to.
    fn carry_flies(&self, ctx: &egui::Context) -> bool {
        let t = ctx.data(|d| d.get_temp::<f64>(egui::Id::unique("carry-round"))).map_or(0., |t| self.t - t);
        let left = CARRY_END as f64 - t;
        if left > 0. {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        left > 0. && crate::cursor::motion()
    }

    /// The bar's "Play to carry on" as it first shows: its words three times round the long oval `o` (carry_lap), then on
    /// round its lower half, each letter up into its place in the line (its left middle at `at`) as it comes under it —
    /// carry_at. True while they're drawn so, the line itself not drawn. Once a session; `col` fading them as the line
    /// does. Less motion asked: just the line.
    fn carry_round(&self, p: &egui::Painter, o: Rect, words: &str, at: egui::Pos2, col: Color32) -> bool {
        let (ctx, id) = (p.ctx(), egui::Id::unique("carry-round"));
        if !crate::cursor::motion() {
            return false;
        }
        let t = (self.t - ctx.data_mut(|d| *d.get_temp_mut_or(id, self.t))) as f32; // (since it first showed)
        let (r, hl) = (o.height() * 0.5, (o.width() * 0.5 - o.height() * 0.5).max(0.));
        let len = 4. * hl + 2. * std::f32::consts::PI * r;
        let line = alb(words, col);
        let g = line.galley(p);
        if t >= CARRY_END || len < g.size().x + 60. || g.rows.len() != 1 {
            return false;
        }
        ctx.request_repaint(); // (only while it moves)
        let mut hidden = p.clone();
        hidden.set_invisible();
        let lr = line.paint(&hidden, at, Align2::LEFT_CENTER); // (where the line's letters sit: drawn nowhere)
        let row = &g.rows[0];
        let mids: Vec<(char, f32)> = row.glyphs.iter().filter(|gl| !gl.chr.is_whitespace()).map(|gl| (gl.chr, row.pos.x + gl.pos.x + gl.advance_width * 0.5)).collect();
        // (the whole line is what stops at the top, its middle at the oval's: every letter level on its straight top, none
        // bent round the end — the user's word, 21 Dec: "the play always is below ... never horizontally straight")
        let anchor = (mids.first().map_or(0., |m| m.1) + mids.last().map_or(0., |m| m.1)) * 0.5;
        let spot = |x: f32| pos2(lr.left() + x, lr.center().y) - o.center();
        let (d, k) = carry_lap(t, len);
        let d = d + mids.first().map_or(0., |m| carry_far(spot(m.1).x, m.1 - anchor, hl, r)) * k; // (the landing: till the first letter's in)
        let placed: Vec<_> = mids
            .iter()
            .map(|&(ch, x)| {
                let (off, turn) = carry_at(d + x - anchor, spot(x), hl, r, len);
                (lbl(&ch.to_string(), col).ls(0.).galley(p), o.center() + off, turn)
            })
            .collect();
        let fade = (t / 0.15).min(1.); // (fading in)
        if !crate::letters::ring(p, o.center(), &placed, col.gamma_multiply(fade)) {
            for (g, mid, a) in placed {
                let wh = g.size();
                p.add(egui::epaint::TextShape::new(mid - wh * 0.5, g, col).with_angle_and_anchor(a, Align2::CENTER_CENTER).with_opacity_factor(fade));
            }
        }
        true
    }
}

// (the bar's "Play to carry on" as it comes: three laps round the song, each a rubber band — off fast, gliding slow to
// the top, where the whole line stops level with a little spring and a beat — then on round the lower half into the line below)
const CARRY_START: f32 = 0.25; // (at the top, fading in)
const CARRY_RUN: f32 = 0.85; // (a lap's run)
const CARRY_STOP: f32 = 0.55; // (its spring at the top, 0.4 s, and a beat)
const CARRY_RELAX: f32 = 1.1; // (on round, into the line)
const CARRY_END: f32 = CARRY_START + 3. * (CARRY_RUN + CARRY_STOP) + CARRY_RELAX;

/// The long oval the carry line goes round: from 18 before the song (`left`: the cover's, or its name's) to 24 past its
/// words (`ends`: the right of its name, the artist's and the carry line), never nearer the buttons (`bx`) than 4; 96
/// tall round the bar's middle `by`.
fn carry_oval(left: f32, by: f32, ends: f32, bx: f32) -> Rect {
    Rect::from_min_max(pos2(left - 18., by - 48.), pos2((ends + 24.).min(bx - 4.), by + 48.))
}

/// "Play to carry on from 1:41", and shorter from the front: "Carry on from 1:41", then "1:41" — the time always last.
/// The player's artist line (its "from" too) and the carry line under it: the page's label, marked for the user's own face
/// — theirs there alone, the rest in the app's own faces (fonts::own; the user's word, 15 Dec: "keep whatever font it
/// is for those 2 and use the normal font again").
fn alb(s: &str, col: Color32) -> ui::Txt<'_> {
    lbl(s, col).el("artist")
}

fn carry_says(s: &str) -> Vec<String> {
    let mut v = vec![s.to_string()];
    v.extend(s.strip_prefix("Play to c").map(|r| format!("C{r}")));
    v.extend(s.rsplit_once(" from ").map(|(_, t)| t.to_string()));
    v
}

/// A letter of the carry line `s` along the long oval (`hl`, `r`, `len` round: carry_lap's how far, plus its own place
/// in the words), its place in the line `spot` (both from the oval's middle): where it is and its turn. On the oval
/// (the line level at the top as each lap stops) till, past the third, it comes under its place on the bottom — from 60 px
/// before, it rises into it, turned upright. Never across the song's name: round the right end and under it.
fn carry_at(s: f32, spot: egui::Vec2, hl: f32, r: f32, len: f32) -> (egui::Vec2, f32) {
    use std::f32::consts::{PI, TAU};
    let (off, head) = oval_at(s, hl, r);
    let head = if head > PI + 0.01 { head - TAU } else { head }; // (going up the left end: the short way round)
    let under = 3. * len + 2. * hl + PI * r - spot.x; // (the bottom, under its place, the third time round)
    let q = (1. - (under - s) / 60.).clamp(0., 1.);
    let q = q * q * (3. - 2. * q);
    (off + (spot - off) * q, head * (1. - q))
}

/// How much further than three rounds the words go to land: till their first letter (`lead`: its place in the words,
/// from their middle; `x`: its place in the line, from the oval's middle) is in.
fn carry_far(x: f32, lead: f32, hl: f32, r: f32) -> f32 {
    2. * hl + std::f32::consts::PI * r - x - lead
}

/// `t` s in: how far round the oval (`len` round) the time is (0: at the top), and how far back into the line the
/// words are (0 to 1).
fn carry_lap(t: f32, len: f32) -> (f32, f32) {
    let (v, z, w) = (360f32, 0.3f32, 24f32); // (the speed it comes to the top with, px/s; its spring's damping and pace)
    let wd = w * (1. - z * z).sqrt();
    let t = t - CARRY_START;
    if t <= 0. {
        return (0., 0.);
    }
    let lap = (t / (CARRY_RUN + CARRY_STOP)).floor();
    if lap >= 3. {
        let u = ((t - 3. * (CARRY_RUN + CARRY_STOP)) / CARRY_RELAX).min(1.);
        return (3. * len, 1. - (1. - u).powi(3));
    }
    let s = t - lap * (CARRY_RUN + CARRY_STOP);
    if s < CARRY_RUN {
        // (a cubic ease-out with a little straight in it: off fast, slowing, still moving at `v` as it gets there)
        let (u, k) = (s / CARRY_RUN, (v * CARRY_RUN / len).min(0.5));
        return ((lap + (1. - k) * (1. - (1. - u).powi(3)) + k * u) * len, 0.);
    }
    let s = s - CARRY_RUN; // (a damped spring from there at `v`: past the top a little, back, still)
    ((lap + 1.) * len + v / wd * (-z * w * s).exp() * (wd * s).sin(), 0.)
}

/// A point of a long oval — straight `hl` each side of its middle, round ends of radius `r` — `s` along it clockwise
/// from the top's middle: where, from the oval's middle, and which way it's going there.
fn oval_at(s: f32, hl: f32, r: f32) -> (egui::Vec2, f32) {
    use std::f32::consts::PI;
    let s = s.rem_euclid(4. * hl + 2. * PI * r);
    if s < hl {
        return (vec2(s, -r), 0.);
    }
    let s = s - hl;
    if s < PI * r {
        let a = s / r - PI / 2.;
        return (vec2(hl + r * a.cos(), r * a.sin()), a + PI / 2.);
    }
    let s = s - PI * r;
    if s < 2. * hl {
        return (vec2(hl - s, r), PI);
    }
    let s = s - 2. * hl;
    if s < PI * r {
        let a = s / r + PI / 2.;
        return (vec2(-hl + r * a.cos(), r * a.sin()), a + PI / 2.);
    }
    (vec2(-hl + s - PI * r, -r), 0.)
}

#[cfg(test)]
mod tests {
    // a cover's list of smaller copies (LEVELS) goes with the cover: it was kept for every cover ever made
    #[test]
    fn a_dropped_cover_takes_its_levels_with_it() {
        use super::*;
        let ctx = egui::Context::default();
        let (tex, _, thumb) = made(&ctx, egui::ColorImage::filled([128, 128], Color32::RED), "a", None);
        let id = tex.id();
        assert_eq!(LEVELS.lock().unwrap().get(&id).map(Vec::len), Some(2), "64 and 32 across");
        drop(thumb);
        assert!(!LEVELS.lock().unwrap().contains_key(&id));
    }

    // a cover that can't be drawn frosted takes no frosted copies; drawn so all the same, they're made there and then from
    // its picture read again, and kept; one foreseen has them as it's made
    #[test]
    fn frosted_copies_only_for_covers_drawn_so() {
        use super::*;
        let ctx = egui::Context::default();
        let file = std::env::temp_dir().join(format!("nf-frost-test-{}.png", std::process::id()));
        image::RgbImage::from_pixel(300, 300, image::Rgb([255, 0, 0])).save(&file).unwrap();
        let mut covers = Covers::new();
        covers.insert("a".into(), Some(made(&ctx, egui::ColorImage::filled([300, 300], Color32::RED), "a", Some(Src::Kept(file.clone())))));
        let n = || ctx.tex_manager().read().num_allocated();
        let (before, mb) = (n(), covers_mb(&covers));
        let ids = cover_frost(&ctx, &covers, "a").unwrap();
        assert_eq!((n() - before, cover_frost(&ctx, &covers, "a")), (5, Some(ids)));
        assert_eq!(n() - before, 5);
        assert!(covers_mb(&covers) > mb + 0.2);
        frost_want(&ctx, &covers, ["b"].into_iter());
        let before = n();
        covers.insert("b".into(), Some(made(&ctx, egui::ColorImage::filled([300, 300], Color32::RED), "b", Some(Src::Kept(file.clone())))));
        assert!(covers["b"].as_ref().unwrap().2.frost.lock().unwrap().is_some() && n() - before == 9, "with the cover and its three smaller copies");
        // (one made already, foreseen since: its copies come from their own thread)
        covers.insert("c".into(), Some(made(&ctx, egui::ColorImage::filled([300, 300], Color32::RED), "c", Some(Src::Kept(file.clone())))));
        frost_want(&ctx, &covers, ["c"].into_iter());
        let slot = covers["c"].as_ref().unwrap().2.frost.clone();
        assert!((0..500).any(|_| slot.lock().unwrap().is_some() || { std::thread::sleep(std::time::Duration::from_millis(10)); false }), "made on their thread");
        covers.clear();
        let _ = std::fs::remove_file(file);
    }

    // a server that says "too many" is asked once, not for every size it has; and not again for a list's while it rests
    #[test]
    fn a_busy_server_is_not_asked_for_the_other_sizes() {
        use super::*;
        let urls = "https://pics.example/a/300x300bb.jpg https://pics.example/a/100x100bb.jpg";
        let (own, big) = (urls.replace("/a/", "/b/"), "https://pics.example/b/600x600bb.jpg");
        for (u, _) in [urls, &own, big].iter().flat_map(|u| cover_plan(u)) {
            crate::stream::fake::host(&u, |_, s| drop(std::io::Write::write_all(s, b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1200\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        }
        let asked = |urls: &str| cover_plan(urls).iter().map(|(u, _)| crate::stream::fake::asked(u).len()).sum::<usize>();
        assert!(cover_plan(urls).len() > 2);
        assert_eq!((cover_asked(urls, false), asked(urls)), (Err(false), 1));
        assert_eq!((cover_asked(urls, false), asked(urls)), (Err(false), 1));
        assert_eq!((cover_asked(&own, true), cover_asked(big, true), asked(&own) + asked(big)), (Err(false), Err(false), 0), "told to wait: not even the song playing's");
        let no = "https://no.example/c/300x300bb.jpg";
        for (u, _) in cover_plan(no) {
            crate::stream::fake::host(&u, |_, s| drop(std::io::Write::write_all(s, b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        }
        assert!(cover_plan(no).len() > 2);
        assert_eq!((cover_asked(no, true), asked(no), resting(no)), (Err(false), 2, false), "a second 403: none of its other sizes");
        let yt = |s: &str| format!("https://i.ytimg.com/vi/abcdefghijk/{s}");
        assert!(may(&yt("default.jpg"), true));
        rest(&yt("default.jpg"), 60);
        refused(&yt("hqdefault.jpg?sqp=x"), None);
        assert!(may(&yt("default.jpg"), true) && !may(&yt("default.jpg"), false), "only failing: once more, for the song playing");
        refused(&yt("mqdefault.jpg"), None);
        assert!(!["hqdefault.jpg", "default.jpg?nf=1", "maxresdefault.jpg", "mqdefault.jpg"].iter().any(|s| may(&yt(s), true)) && may("https://i.ytimg.com/vi/zzzzzzzzzzz/default.jpg", true));
        let told = |s: &str| format!("https://told.example/{s}.jpg");
        refused(&told("a"), Some(60));
        refused(&told("b"), None);
        assert!(!may(&told("c"), true), "told to wait, then another of its pictures only fails: still told to wait");
        let rests = turn(urls, std::time::Duration::ZERO).duration_since(std::time::Instant::now()).as_secs();
        assert!((1190..=1200).contains(&rests), "as long as it said itself: {rests}");
    }

    // the cover's own server busy: another's picture is shown, never kept as its own (it was, for good) — but kept when the
    // own one is really gone; and what couldn't be asked for is said once the rest is over
    #[test]
    fn a_stand_in_is_not_kept_as_the_covers_own() {
        use super::*;
        let at = std::env::temp_dir().join(format!("nf-cover-test-{}", std::process::id()));
        let say = |url: &str, head: &'static str, body: &'static [u8]| {
            crate::stream::fake::host(url, move |_, s| drop(std::io::Write::write_all(s, &[format!("HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes(), body].concat())));
        };
        say("https://thumbs.example/t/9.jpg", "200 OK", NO_COVER);
        for (own, head, kept) in [("https://busyone.example/a/9.jpg", "503 Busy", false), ("https://goneone.example/a/9.jpg", "404 Not Found", true)] {
            say(own, head, b"");
            let got = cover_kept_at(&cover_plan(&format!("{own} https://thumbs.example/t/9.jpg")), Some(at.clone()), false);
            assert_eq!((got.is_ok(), at.exists()), (true, kept), "{own}");
            let _ = std::fs::remove_file(&at);
        }
        assert!(KEPT_BACK.lock().unwrap().0.is_some_and(|t| t > std::time::Instant::now()));
    }

    // The song playing's cover (20 Dec): never stuck once it didn't come, kept when the many are dropped, taken in
    // only while it's wanted. (One test: the song playing is one for the whole run.)
    #[test]
    fn playing_cover_never_stuck_nor_dropped() {
        use super::*;
        let mut covers = Covers::new();
        covers_in(&egui::Context::default(), &mut covers, Some("q:15a7z4x"));
        assert!(playing("q:15a7z4x") && playing("q:15a7z4x 600") && !playing("q:other"));
        // (asked once: asked again only when it hasn't come, and then not till its wait's over)
        let (id, a) = ("q:15a7z4x", "https://is1-ssl.mzstatic.com/a/300x300bb.jpg");
        assert!(want(&covers, id, a));
        covers.insert(id.into(), None);
        assert!(!want(&covers, id, a), "asked once while it's coming");
        missed(id, a);
        assert!(!want(&covers, id, a), "not at once after it didn't come");
        TRIED.lock().unwrap().get_mut(id).unwrap().1 = Some(std::time::Instant::now());
        assert!(want(&covers, id, a), "asked again when its wait's over");
        assert!(!want(&covers, id, a), "and only once");
        // (other addresses since — its YouTube match found: asked at them at once once the last ask's over, never twice
        // at a time; two copies with other addresses don't take turns: each address asked once)
        let b = format!("{a} https://i.ytimg.com/vi/x/mqdefault.jpg");
        assert!(!want(&covers, id, &b), "not while it's being asked");
        missed(id, a);
        assert!(want(&covers, id, &b));
        missed(id, &b);
        assert!(!want(&covers, id, a) && !want(&covers, id, &b), "both copies' addresses tried: wait");
        // (drawn bare first, then with its cover's address: asked)
        let bare = "q:drawn-bare";
        covers.insert(bare.into(), None);
        TRIED.lock().unwrap().insert(bare.into(), (String::new(), Some(std::time::Instant::now()), 0));
        assert!(want(&covers, bare, a));
        // (many covers: all dropped but the song playing's, both sizes)
        covers.insert("q:15a7z4x 600".into(), None);
        for i in 0..400 {
            covers.insert(format!("row{i}"), None);
        }
        thin(&mut covers);
        let mut left: Vec<_> = covers.keys().cloned().collect();
        left.sort();
        assert_eq!(left, ["q:15a7z4x", "q:15a7z4x 600"]);
        // (a cover come for one dropped meanwhile isn't taken in; the song playing's is)
        let ctx = egui::Context::default();
        let pic = || Some(made(&ctx, egui::ColorImage::new([4, 4], vec![egui::Color32::RED; 16]), "x", None));
        GOT.lock().unwrap().extend([("row7".to_string(), pic()), (id.to_string(), pic())]);
        covers_in(&ctx, &mut covers, Some(id));
        assert!(!covers.contains_key("row7") && matches!(covers.get(id), Some(Some(_))));
        // (a none come after — a bare copy's, a failed job's: the cover stays)
        GOT.lock().unwrap().push((id.to_string(), None));
        covers_in(&ctx, &mut covers, Some(id));
        assert!(matches!(covers.get(id), Some(Some(_))), "a none never over one come");
        // (a song played whose cover's still coming — asked as a list's row, behind the others: asked again ahead of them)
        covers.insert("q:row535".into(), None);
        covers_in(&ctx, &mut covers, Some("q:row535"));
        assert!(!covers.contains_key("q:row535") && playing("q:row535"));
        assert!(want(&covers, "q:row535", a), "asked again, on its own thread");
    }

    #[test]
    fn carry_oval_goes_round_the_song_only() {
        use super::carry_oval;
        let o = carry_oval(400., 950., 630., 1016.); // (a short name: the carry line the longest, ending at 630)
        assert_eq!((o.left(), o.right(), o.top(), o.bottom()), (382., 654., 902., 998.)); // (24 past it, not on to the buttons)
        assert_eq!(carry_oval(400., 950., 1100., 1016.).right(), 1012.); // (a long one: never past the buttons)
    }

    #[test]
    fn carry_line_lands_below_round_the_lower_half() {
        use super::{carry_at, carry_far, carry_says, oval_at};
        use egui::vec2;
        assert_eq!(carry_says("Play to carry on from 1:41"), ["Play to carry on from 1:41", "Carry on from 1:41", "1:41"]);
        assert_eq!(carry_says("Play to carry on"), ["Play to carry on", "Carry on"]);
        // (an oval round a song, its letters 8 apart, their middle at 96 — what stops level at the top; their line 32
        // under the oval's middle, from 120 left of it — under the artist's)
        let (hl, r) = (300., 48.);
        let len = 4. * hl + 2. * std::f32::consts::PI * r;
        let xs: Vec<f32> = (0..24).map(|i| 4. + 8. * i as f32).collect();
        let anchor = 96.;
        let spot = |x: f32| vec2(-120. + x, 32.);
        // (the three laps: every letter on the oval, as before)
        for j in 0..=600 {
            let d = (3. * len + 15.) * j as f32 / 600.;
            for &x in &xs {
                assert!((carry_at(d + x - anchor, spot(x), hl, r, len).0 - oval_at(d + x - anchor, hl, r).0).length() < 1e-3);
            }
        }
        // (the landing: on round the oval, or between its bottom and their place — never up across the song's name —
        // with no jumps; at its end each letter in its place, upright)
        let far = carry_far(spot(xs[0]).x, xs[0] - anchor, hl, r);
        let mut was: Vec<(egui::Vec2, f32)> = Vec::new();
        for j in 0..=400 {
            let d = 3. * len + far * j as f32 / 400.;
            let now: Vec<_> = xs.iter().map(|&x| carry_at(d + x - anchor, spot(x), hl, r, len)).collect();
            for (i, (&(at, _), &x)) in now.iter().zip(&xs).enumerate() {
                assert!((at - oval_at(d + x - anchor, hl, r).0).length() < 1e-3 || at.y >= 32. - 1e-3, "step {j} letter {i}: {at:?}");
                assert!(was.get(i).is_none_or(|w| (at - w.0).length() < 12.), "step {j} letter {i}: a jump");
            }
            was = now;
        }
        for (w, &x) in was.iter().zip(&xs) {
            assert!((w.0 - spot(x)).length() < 1e-3 && w.1.abs() < 1e-4, "{w:?} for {x}");
        }
    }
    use super::*;

    #[test]
    fn carry_on_goes_round_three_times_and_springs_at_the_top() {
        let len = 1100.;
        assert_eq!(carry_lap(0., len), (0., 0.));
        let lap = CARRY_RUN + CARRY_STOP;
        for i in 0..3 {
            let t0 = CARRY_START + i as f32 * lap;
            // (off fast, gliding slow: the first tenth of the run goes far further than the last)
            let at = |u: f32| carry_lap(t0 + u * CARRY_RUN, len).0;
            assert!(at(0.1) - at(0.) > 5. * (at(1.) - at(0.9)), "lap {i}: fast then slow");
            assert!((at(1.) - (i + 1) as f32 * len).abs() < 0.5, "lap {i}: the time at the top");
            // (the spring: past the top by a few px, then back, still by the beat — and no jump into it)
            let top = (i + 1) as f32 * len;
            let past = (1..40).map(|k| carry_lap(t0 + CARRY_RUN + k as f32 * 0.01, len).0 - top).fold(f32::MIN, f32::max);
            assert!(past > 4. && past < 15., "lap {i}: overshoot {past}");
            assert!((carry_lap(t0 + CARRY_RUN + 0.001, len).0 - carry_lap(t0 + CARRY_RUN - 0.001, len).0).abs() < 2.);
            assert!((carry_lap(t0 + CARRY_RUN + 0.4, len).0 - top).abs() < 1.5, "lap {i}: settled");
        }
        assert_eq!(carry_lap(CARRY_END - CARRY_RELAX, len).1, 0.);
        assert_eq!(carry_lap(CARRY_END, len), (3. * len, 1.));
        // (the oval: its top's middle first, its points a step apart where its arc says, all the way round)
        let (hl, r) = (200., 48.);
        assert_eq!(oval_at(0., hl, r), (vec2(0., -r), 0.));
        let n = 2000;
        let full = 4. * hl + 2. * std::f32::consts::PI * r;
        for k in 0..n {
            let (a, b) = (oval_at(k as f32 * full / n as f32, hl, r).0, oval_at((k + 1) as f32 * full / n as f32, hl, r).0);
            assert!(((b - a).length() - full / n as f32).abs() < 0.01, "step {k}");
        }
        assert!((oval_at(hl + std::f32::consts::PI * r * 0.5, hl, r).0 - vec2(hl + r, 0.)).length() < 0.01); // (the right end)
    }

    #[test]
    fn a_cover_frosted_is_small_fuller_and_smooth() {
        fn frosted(i: &egui::ColorImage, f: (usize, f32, f32, f32)) -> egui::ColorImage {
            let b = super::frosted(i, f);
            egui::ColorImage::from_rgb([b.width() as usize, b.height() as usize], b.as_raw())
        }
        // a cover 300 across, black on its left half and white on its right: its strongest frost 56 across, the black
        // still near black (a hair of white, no grey film), the step between them spread over many of its pixels (no hard
        // edge left to show stretched)
        let px: Vec<Color32> = (0..300 * 300).map(|i| if i % 300 < 150 { Color32::BLACK } else { Color32::WHITE }).collect();
        let f = frosted(&egui::ColorImage::new([300, 300], px), FROSTS[4]);
        assert_eq!(f.size, [56, 56]);
        let row: Vec<i32> = (0..56).map(|x| f.pixels[28 * 56 + x].r() as i32).collect();
        assert!(row[0] <= 6 && row[55] == 255, "{} {}", row[0], row[55]);
        let steepest = row.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        assert!(steepest < 45, "a hard edge left: {steepest} a pixel");
        // a muted red comes out a fuller red, about as light: its colours lifted around their own lightness
        let lum = |c: Color32| 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
        let red = Color32::from_rgb(150, 90, 90);
        let g = frosted(&egui::ColorImage::filled([200, 200], red), FROSTS[4]).pixels[20 * 56 + 20];
        assert!(g.r() as i32 - g.g() as i32 >= 95 && g.g() == g.b(), "{g:?}");
        assert!((lum(g) - lum(red)).abs() < 8., "{} {}", lum(g), lum(red));
        // a wide one keeps its shape
        assert_eq!(frosted(&egui::ColorImage::filled([320, 180], Color32::GRAY), FROSTS[4]).size, [56, 31]);
        // the lighter copies: bigger, less blurred, less full and less white, each about 1.65 times as blurred as the one
        // before (in the card's own width), so the glass's blur grows smoothly as it goes down
        for k in 0..4 {
            let ((n0, b0, s0, w0), (n1, b1, s1, w1)) = (FROSTS[k], FROSTS[k + 1]);
            let ratio = (b1 / n1 as f32) / (b0 / n0 as f32);
            assert!(n0 > n1 && s0 < s1 && w0 < w1 && w1 <= 0.02 && (1.5..=1.8).contains(&ratio), "{k}: {ratio}");
        }
    }

    #[test]
    fn a_covers_quarters_are_its_middle_squares() {
        // a wide cover: its middle square's four quarters red, green, blue and white, grey bands either side left out
        let (w, h) = (64, 48);
        let px: Vec<[u8; 3]> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                match (x < 8 || x >= 56, x < 32, y < 24) {
                    (true, ..) => [128, 128, 128],
                    (_, true, true) => [255, 0, 0],
                    (_, false, true) => [0, 255, 0],
                    (_, true, false) => [0, 0, 255],
                    _ => [255, 255, 255],
                }
            })
            .collect();
        assert_eq!(quarters(&px, w, h), [Color32::RED, Color32::GREEN, Color32::BLUE, Color32::WHITE]);
        // the drift eases as CSS's ease-in-out does
        assert!(ease_in_out(0.) < 0.001 && (ease_in_out(0.5) - 0.5).abs() < 0.001 && ease_in_out(1.) > 0.999 && (ease_in_out(0.25) - 0.129).abs() < 0.002);
    }

    // a hover's transition, on the app's clock: turned back part way, it goes back from where it is, over as much of its
    // time as it had come — never a jump (here on a straight line: cubic-bezier(0, 0, 1, 1))
    #[test]
    fn a_hover_turned_back_goes_back_from_where_it_is() {
        let ctx = egui::Context::default();
        let at = |t: f64, on: bool| {
            let mut v = -1.;
            let _ = ctx.run_ui(egui::RawInput { time: Some(t), ..Default::default() }, |_| v = css(&ctx, egui::Id::new("h"), on, 0.2, (0., 0., 1., 1.)));
            v
        };
        for (t, on, want) in [(0., false, 0.), (0.1, true, 0.), (0.2, true, 0.5), (0.2, false, 0.5), (0.25, false, 0.25), (0.31, false, 0.), (1., true, 0.), (1.1, true, 0.5), (1.3, true, 1.)] {
            let got = at(t, on);
            assert!((got - want).abs() < 1e-3, "at {t} s ({on}): {got}, not {want}");
        }
    }

    #[test]
    fn a_cover_that_didnt_come_is_asked_for_at_the_pages_next_address() {
        let again = |u: &str| cover_again(u).unwrap_or_default();
        assert_eq!(again("https://is1-ssl.mzstatic.com/image/thumb/Music/9001/300x300bb.jpg"), "https://is1-ssl.mzstatic.com/image/thumb/Music/9001/299x299bb.jpg");
        assert_eq!(again("https://lh3.googleusercontent.com/x=w544-h544-l90-rj"), "https://lh3.googleusercontent.com/x=w543-h543-l90-rj");
        assert_eq!(again("https://lh3.googleusercontent.com/x=s120"), "https://lh3.googleusercontent.com/x=s119");
        assert_eq!(again("https://i.ytimg.com/vi/abc/hqdefault.jpg?sqp=-oay&rs=AOn4"), "https://i.ytimg.com/vi/abc/hqdefault.jpg");
        assert_eq!(again("https://i.ytimg.com/vi/abc/hqdefault.jpg"), "https://i.ytimg.com/vi/abc/hqdefault.jpg?nf=1");
        assert_eq!(cover_again("https://is1-ssl.mzstatic.com/image/thumb/Music/9001/300x200bb.jpg"), None);
        assert_eq!(cover_again("https://example.com/cover.png"), None);
    }

    #[test]
    fn a_cover_is_tried_at_every_other_address_the_page_tries_and_its_server_kept_polite() {
        assert_eq!(cover_tries("https://is1-ssl.mzstatic.com/image/thumb/Music/9001/300x300bb.jpg"), ["https://is1-ssl.mzstatic.com/image/thumb/Music/9001/299x299bb.jpg", "https://is1-ssl.mzstatic.com/image/thumb/Music/9001/100x100bb.jpg"]);
        assert_eq!(cover_tries("https://lh3.googleusercontent.com/x=w300-h300-l90-rj"), ["https://lh3.googleusercontent.com/x=w299-h299-l90-rj", "https://lh3.googleusercontent.com/x=w226-h226", "https://lh3.googleusercontent.com/x=w120-h120"]);
        assert_eq!(cover_tries("https://yt3.ggpht.com/x=w300-h300-l90-rj"), ["https://yt3.ggpht.com/x=w226-h226", "https://yt3.ggpht.com/x=w120-h120"]);
        assert_eq!(cover_tries("https://i.ytimg.com/vi/abc/hqdefault.jpg"), ["https://i.ytimg.com/vi/abc/hqdefault.jpg?nf=1", "https://i.ytimg.com/vi/abc/hqdefault.jpg?nf=2", "https://i.ytimg.com/vi/abc/mqdefault.jpg", "https://i.ytimg.com/vi/abc/default.jpg"]);
        assert_eq!(cover_tries("https://i.ytimg.com/vi/abc/maxresdefault.jpg?sqp=x"), ["https://i.ytimg.com/vi/abc/maxresdefault.jpg", "https://i.ytimg.com/vi/abc/hqdefault.jpg?sqp=x", "https://i.ytimg.com/vi/abc/mqdefault.jpg?sqp=x", "https://i.ytimg.com/vi/abc/default.jpg?sqp=x"]);
        assert_eq!(cover_tries("https://i.scdn.co/image/ab67616d0000b273c0ffee"), ["https://i.scdn.co/image/ab67616d00001e02c0ffee", "https://i.scdn.co/image/ab67616d00004851c0ffee"]);
        assert!(cover_tries("https://example.com/cover.png").is_empty());
        // (and then the row's other covers, each at once — none asked twice)
        let plan = cover_plan("https://yt4.ggpht.com/x=w300-h300-l90-rj https://yt4.ggpht.com/x=w544-h544-l90-rj https://i.ytimg.com/vi/abc/mqdefault.jpg");
        let at = |u: &str, ms: u64| (u.to_string(), ms);
        assert_eq!(plan[..5], [at("https://yt4.ggpht.com/x=w300-h300-l90-rj", 0), at("https://yt4.ggpht.com/x=w226-h226", 1500), at("https://yt4.ggpht.com/x=w120-h120", 3000), at("https://yt4.ggpht.com/x=w544-h544-l90-rj", 0), at("https://i.ytimg.com/vi/abc/mqdefault.jpg", 0)]);
        assert_eq!(plan[5..].iter().map(|x| x.1).collect::<Vec<_>>(), [1500, 3000, 6000, 12000]);
        // a server asked again 300 ms apart at most; one that said "too many": left alone for 10 minutes
        let (now, s) = (std::time::Instant::now(), std::time::Duration::from_secs);
        let (a, b) = (turn("https://polite.test/a", s(0)), turn("https://polite.test/b", s(0)));
        assert!(b.duration_since(a) >= std::time::Duration::from_millis(300) && b < now + s(1));
        assert!(!resting("https://busy.test/a"));
        rest("https://busy.test/a", REST);
        assert!(resting("https://busy.test/b") && turn("https://busy.test/b", s(1)) >= now + s(600) && !resting("https://polite.test/c"));
    }
}
