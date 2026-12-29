// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The backdrop and the panes, on the graphics card (wgsl/): each frame the backdrop is drawn into a texture (the
// quality's share of the window's size), a quarter-size blurred copy made from it, then — inside egui's own pass — the
// backdrop put on screen under everything, and each layer's panes over what's below them (a layer: the screen's own, or
// a panel opened over it), seeing both. One small program a background (a scene), made the first time it's shown, as the
// app's own are.
use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const MAX_PANES: usize = 256;
const OFF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
// (Glass's light: finer steps, for the darks it's lit up from — glass.wgsl)
const LIT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;

pub(crate) use crate::programs::HEAD;
use crate::programs::{more, TAIL, VIS};
const POST: &str = include_str!("wgsl/post.wgsl");
const GLASS: &str = include_str!("wgsl/glass.wgsl");
const PHONE: &str = include_str!("wgsl/phone.wgsl");
/// The Visualiser's looks (fs_v0 … in vis.wgsl), and how many bands of the music they're given.
pub use crate::programs::{LOOKS, SCENES};
pub const BANDS: usize = 64;
/// Tests (NETHERFLOW_WGSL = a pc/src/wgsl folder): the scenes' files read from there as they are now (MORE's, in its
/// order, and head.wgsl/tail.wgsl), so a background is drawn again without a build. Never set in the app.
fn more_now() -> Option<[String; 3]> {
    let d = std::path::PathBuf::from(std::env::var_os("NETHERFLOW_WGSL")?);
    let read = |f: &str| std::fs::read_to_string(d.join(f)).ok();
    let files = ["scenes", "scenes-word", "scenes-blue", "scenes-glow", "scenes-water", "scenes-forms", "scenes-space", "scenes-light", "scenes-depth", "scenes-wall", "themes"];
    let more = files.iter().map(|f| read(&format!("{f}.wgsl"))).collect::<Option<String>>()?;
    Some([read("head.wgsl")?, more, read("tail.wgsl")?])
}
// (scene k's name and whole program; scenes.wgsl's are all backgrounds: the corners darkened, the beat's breath — VIG —
// unless one says otherwise itself)
pub(crate) fn source(k: usize) -> (&'static str, String) {
    let now = more_now();
    let (name, src) = match SCENES.get(k) {
        Some(s) => (s.0, s.1.to_string()),
        None => {
            let name = more().nth(k - SCENES.len()).unwrap().0;
            let src = now.as_ref().and_then(|n| n[1].split("\n//# ").skip(1).filter_map(|s| s.split_once('\n')).find(|s| s.0.trim() == name).map(|s| s.1.to_string()));
            let src = src.unwrap_or_else(|| more().nth(k - SCENES.len()).unwrap().1.to_string());
            (name, crate::programs::vig(src))
        }
    };
    let (head, tail) = now.as_ref().map_or((HEAD, TAIL), |n| (n[0].as_str(), n[2].as_str()));
    // (MOTION: how fast a scene that asks may move - a tenth with less motion asked for: scenes-glow.wgsl)
    // (a phone's: able to end the picture itself, straight on the screen — phone.wgsl)
    let phone = crate::settings::phone_card();
    let (head, tail) = if phone { (tiled(head) + PHONE, tail.replace("return vec4f(col, 1.);", "return vec4f(ended(col, i.pos.xy), 1.);")) } else { (head.to_string(), tail.to_string()) };
    (name, crate::programs::assemble(&head, &src, &tail, crate::cursor::motion()))
}
// (a phone's: the smoke's noise with its corners' numbers read from the tile (grain), four at one look — worked out, they
// were two thirds of what a background costs its chip. The same numbers over the tile's 512 by 512, then over again)
pub(crate) fn tiled(head: &str) -> String {
    let Some((a, b)) = head.split_once("fn n(p: vec2f) -> f32 {").and_then(|(a, b)| Some((a, b.split_once("\n}")?.1))) else { return head.to_string() };
    format!("{a}{TILED}{b}")
}
const TILED: &str = "@group(0) @binding(6) var tile: texture_2d<f32>;
fn n(p: vec2f) -> f32 {
  let i = floor(p);
  var f = p - i;
  f = f * f * (3. - 2. * f);
  let t = textureGather(0, tile, smp, (i - 512. * floor(i / 512.) + 1.) / 513.);
  return mix(mix(t.w, t.z, f.x), mix(t.x, t.y, f.x), f.y);
}";
/// A scene's place by its name (SCENES, then scenes.wgsl's): none while it isn't built.
pub fn scene(name: &str) -> Option<usize> {
    let name = if name == crate::settings::SIDE { "Cover" } else { name }; // (Side by side: the Cover's own, its cover moved — side)
    let name = if name == crate::extreme::mv::OWN { "Gradient" } else { name }; // (Your video: over the Gradient — extreme/mv.rs)
    // (the names read out of the scenes' 370 KB of programs once, not at each ask: the background's name is asked for
    // many times a frame — settings.rs's kept_bg —, each once a walk through all of it)
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| SCENES.iter().map(|s| s.0).chain(more().map(|s| s.0)).collect()).iter().position(|n| *n == name)
}

/// Glass's program (glass.wgsl, after what it reads of post.wgsl); the tests', as it is now (NETHERFLOW_WGSL).
fn glass_now() -> String {
    let now = std::env::var("NETHERFLOW_WGSL").ok().and_then(|d| std::fs::read_to_string(std::path::Path::new(&d).join("glass.wgsl")).ok());
    format!("{HEAD}{POST}{}", now.as_deref().unwrap_or(GLASS))
}

fn name(k: usize) -> String {
    SCENES.iter().map(|s| s.0).chain(more().map(|s| s.0)).nth(k).unwrap_or_default().to_string()
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Globals {
    pub res: [f32; 2],
    pub bres: [f32; 2],
    pub c0: [f32; 4],
    pub c1: [f32; 4],
    pub c2: [f32; 4],
    pub f: [f32; 4],
    pub ink: [f32; 4],
    pub time: f32,
    pub kick: f32,
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub dither: f32,
    pub oct: f32,
    pub qf: f32,
    pub light: f32, // (the Cover background alone: how much of the sharp cover shows)
    pub calm: f32,
    pub grain: f32,
    pub gy: f32,
    pub ppp: f32,
    pub gt: f32,
    /// The Cover background alone: how far along its slow drift (0...1), and whether a cover's picture is bound (1) or
    /// the song has none (0).
    pub drift: f32,
    pub pic: f32,
    /// The Visualiser alone: the frame's length in sixtieths of a second (what each look does a frame, done this much:
    /// the same pace at any rate).
    pub vstep: f32,
    pub vgo: f32, // (the Visualiser's clock: 1, less as a pause stops it — paused.rs)
    /// The backdrop's clock (time) since this background came: Soul comes in OPEN (35 s) into its round, and every round begins there (scenes-space.wgsl).
    pub since: f32,
    /// The Cover background: how far left of the middle its cover sits, in the page's px (Side by side: a quarter of the
    /// window; Cover: none).
    pub side: f32,
    /// 1 when the frame is the app's own window (screen.rs), with its header and player over it; 0 the island, a story,
    /// the folder tiles, the setup (Soul fits between them only there).
    pub win: f32,
    /// A phone's backdrop (phone.wgsl): 1 where the scene's own pass ends it, straight on the screen; how far it's toned
    /// towards the page's colour (0 … 1). Glass (glass.wgsl): 1 over Extreme lyrics or a music video, eased.
    pub end: [f32; 3],
}

/// A pane: its rect in physical pixels (x, y, w, h); prm: corner radius (px), a number not read, its shadow (1 none of
/// its own; under 0 a bare frost: post.wgsl), kind (2 a panel, up to 2.4 as it fades); tint: a panel's colour and how
/// much of it lies over the backdrop.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Pane {
    pub rect: [f32; 4],
    pub prm: [f32; 4],
    pub tint: [f32; 4],
    /// The four boxes nearest it that it runs into (place.rs, place_grounds): their rects (none: 0 wide); then how softly (px) it
    /// runs into each of them, and they into one another (0-1 0-2 0-3 1-2, 1-3 2-3), and which of them are drawn before it (1 2 4 8).
    pub near: [[f32; 4]; 7],
}

/// What's drawn over the backdrop and under the panels — the music video, Extreme lyrics (extreme/mv.rs, gpu.rs) —:
/// drawn again, in the same order, over the blurred copy's quarter-size picture before it's softened, each frame it's
/// on screen, so a panel frosts what's under it, not the backdrop hidden behind it (the user's word, 22 Dec: the panels
/// over a music video were dark, smeared with the mood's colour). Its program draws into OFF; verts and n: its corners.
pub struct Under {
    pub pipe: wgpu::RenderPipeline,
    pub group: wgpu::BindGroup,
    pub verts: Option<wgpu::Buffer>,
    pub n: std::ops::Range<u32>,
}

/// A phone's frost (android.rs): while Kotlin has something frosted on screen — Settings › Frosted background, Frosted
/// panels — the blurred copy (what a panel frosts: the backdrop and what's Under) read back each time it's made again,
/// for Kotlin's panels to draw at their own place, glued to them as they move (Frost.kt). 0 nothing, 1 a panel or a plate,
/// 2 a page's sheet alone (Glass: its soft picture is all that's asked for).
pub static FROST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// … made from the screen's own picture as it's drawn (android.rs, where it can be read: frost_screen), not from the
/// backdrop's (frost).
pub static SCREEN_READ: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The Glass theme on a phone (screen.rs's draw), its panels drawn by Kotlin (Glass.kt): 1 Frost, 2 Clear, 3 Smoke, 0 off —
/// they show the screen's picture clear at their edges and deep in their bodies, as the computer's do (frost_screen).
pub static SHEET: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// (the blurred copy on its way to Kotlin: two buffers copied into in turn — each free 0, copied into 1, being read 2,
/// read 3, failed 4 — with the page's tone it was made under; its size and that of Glass's softer one after it, 0 for one
/// that isn't there; the pixels handed over)
#[cfg_attr(not(target_os = "android"), allow(dead_code))] // (android.rs alone makes and reads it)
struct Frost {
    size: [[u32; 2]; 2],
    slots: Vec<(wgpu::Buffer, std::sync::Arc<std::sync::atomic::AtomicU8>, [f32; 4])>,
    px: Vec<u8>,
}

// (a row's bytes as copied)
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn row(w: u32) -> u32 {
    (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

/// (from its prepare, each frame it's drawn: the panels' blurred copy made again, with it)
pub fn under(res: &mut egui_wgpu::CallbackResources, u: Under) {
    if let Some(g) = res.get_mut::<Gfx>() {
        g.under.push(u);
        g.blur_owed = true;
    }
}

/// The panels' frost on the computer (the user's word, 22 Dec: "only working for the background but not for the
/// lyrics"): what's under a layer of panels, just as it's drawn — the backdrop, the music video, Extreme lyrics, the app's
/// own words and pictures, never a dim (undimmed) — drawn again (smooth.rs's Redraw) into the window's own picture, over
/// what the layer below had (first: none), then made small and softened into that layer's blurred copy (soften), each
/// frame it's drawn. `keep`: the letters' atlas made anew this frame — not on the graphics card where this is drawn again
/// —: this layer's copy of the frame before kept, never one without the letters for a frame.
struct Frosting {
    r: crate::smooth::Redraw,
    first: bool,
    keep: bool,
}

/// The Glass theme on (themes/look.rs), where the graphics card draws: its panes drawn by glass.wgsl, each layer of them
/// over its own sharp picture of what's under it (Frosting), as well as the soft one.
pub static LENS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// … wanted, and its programs made (lens_ready): it's on with both (screen.rs, each frame) — till they are, and where a card
/// can't make them, the app looks as without the theme.
pub static LENS_WANT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static LENS_THERE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Three of Glass's programs, made on a thread of their own once it's on: none till they are, nor where a card can't make them.
#[derive(Default)]
struct Three {
    made: Option<Option<[wgpu::RenderPipeline; 3]>>,
    coming: Option<std::thread::JoinHandle<Option<[wgpu::RenderPipeline; 3]>>>,
}

impl Three {
    // (`want`ed: begun, taken once they're made; whether a frame more is to come for them)
    fn ready(&mut self, device: &wgpu::Device, want: bool, make: impl FnOnce(&wgpu::Device, &wgpu::ShaderModule) -> [wgpu::RenderPipeline; 3] + Send + 'static) -> bool {
        if want && self.made.is_none() && self.coming.is_none() {
            let device = device.clone();
            self.coming = Some(std::thread::spawn(move || {
                let all = || make(&device, &device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("glass"), source: wgpu::ShaderSource::Wgsl(glass_now().into()) }));
                let made = crate::crash::caught(&device, all).map_err(|e| crate::crash::write(&format!("graphics error, Glass not made: {e}"))).ok();
                save(&device);
                made
            }));
        }
        let more = self.coming.is_some();
        if self.coming.as_ref().is_some_and(|j| j.is_finished()) {
            self.made = self.coming.take().map(|j| j.join().ok().flatten());
        }
        more
    }
    fn get(&self) -> Option<&[wgpu::RenderPipeline; 3]> {
        self.made.as_ref()?.as_ref()
    }
}

impl egui_wgpu::CallbackTrait for Frosting {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, sd: &egui_wgpu::ScreenDescriptor, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let size = sd.size_in_pixels;
        let Some(g) = res.get_mut::<Gfx>().filter(|g| g.t.as_ref().is_some_and(|t| t.size == size)) else { return Vec::new() };
        let small = frost_size(size, sd.pixels_per_point);
        if self.keep && g.made < g.last_made && g.copies.get(g.made).is_some_and(|c| c.0 == small) {
            g.src_used = true;
            g.softened();
            return Vec::new();
        }
        if g.src.as_ref().is_none_or(|s| s.0 != size) {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            let tex = device.create_texture(&wgpu::TextureDescriptor { label: Some("under the panels"), size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: g.target, usage, view_formats: &[] });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            g.src = Some((size, view.clone(), g.group(device, &view, &view)));
        }
        g.src_used = true;
        let view = g.src.as_ref().unwrap().1.clone();
        self.r.draw(&view, size, self.first.then_some(wgpu::Color::BLACK), device, queue, enc, res);
        if let Some(g) = res.get_mut::<Gfx>() {
            let from = g.src.as_ref().unwrap().2.clone();
            g.soften(device, enc, g.made, small, &from, 0);
            if LENS.load(Relaxed) {
                g.deepen(device, enc, g.made, small);
                g.light(device, enc, Some(g.made));
            }
            g.softened();
        }
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, _rp: &mut wgpu::RenderPass<'static>, _res: &egui_wgpu::CallbackResources) {}
}

// (the panels' frost's small pictures: a quarter of the window's points — at 100 % a quarter of its pixels —, so a panel
// is as frosted at 150 % or 200 % and on a 4K screen as at 100 % on 1080p; a phone's (ppp 1): a quarter of its pixels)
fn frost_size(size: [u32; 2], ppp: f32) -> [u32; 2] {
    let k = 4. * ppp.max(0.25);
    size.map(|v| ((v as f32 / k) as u32).max(1))
}

/// The backdrop's dip to black as it changes under the page (screen.rs's veil: its black's alpha this frame, 0 none) —
/// the panels' frost dips with it, as with everything behind them but a dim (undimmed).
pub static VEIL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

// (`s` without the dims in it: the screen darkened under a dialog — a see-through rect over the whole window —, left out
// of the panels' frost, in groups too: a box over the dim frosts what's behind it as it is (the lead's word, 22 Dec: the
// Gallery's frost went from 60 to 16 with the dim in it) — but half of it for Glass: clear, it's seen in it. The veil
// isn't one: VEIL)
fn undimmed(s: &egui::Shape, win: egui::Rect, veil: u8) -> Option<egui::Shape> {
    match s {
        egui::Shape::Rect(r) if (1..255).contains(&r.fill.a()) && r.fill != egui::Color32::from_black_alpha(veil) && r.blur_width == 0. && r.stroke.is_empty() && r.brush.is_none() && r.rect.expand(0.5).contains_rect(win) => LENS.load(Relaxed).then(|| egui::Shape::rect_filled(r.rect, 0., r.fill.gamma_multiply(0.55))),
        egui::Shape::Vec(v) => Some(egui::Shape::Vec(v.iter().filter_map(|x| undimmed(x, win, veil)).collect())),
        s => Some(s.clone()),
    }
}

/// The panels' frost's way in (egui's, as a frame's shapes are handed over — on Windows and on Linux alike): just before
/// each shape with a frosted pane in it, what's drawn since the one before is put to be drawn again under it (Frosting).
pub struct Frosted;

impl egui::Plugin for Frosted {
    fn debug_name(&self) -> &'static str {
        "frost"
    }

    fn output_hook(&mut self, ctx: &egui::Context, out: &mut egui::FullOutput) {
        use crate::smooth::held;
        use egui::epaint::ClippedShape;
        if !out.shapes.iter().any(|s| held(&s.shape)) {
            return;
        }
        // (a group of shapes with a pane in it opened up: the pane on its own, what's before it in that group under it)
        fn open(s: ClippedShape, flat: &mut Vec<ClippedShape>) {
            match s.shape {
                egui::Shape::Vec(v) if v.iter().any(held) => {
                    for x in v {
                        open(ClippedShape { clip_rect: s.clip_rect, shape: x, transform_after_tessellation: s.transform_after_tessellation }, flat);
                    }
                }
                shape => flat.push(ClippedShape { shape, ..s }),
            }
        }
        let mut flat = Vec::with_capacity(out.shapes.len());
        for s in std::mem::take(&mut out.shapes) {
            open(s, &mut flat);
        }
        // (the letters' atlas made anew this frame: not on the graphics card yet where the shapes are drawn again)
        let fresh = out.textures_delta.set.iter().any(|(id, d)| *id == egui::TextureId::default() && d.iter().any(|d| d.pos.is_none() || d.texture.is_some()));
        let (win, veil) = (ctx.viewport_rect(), VEIL.load(Relaxed));
        // (a layer's: what's drawn since the layer below's panes — never those panes themselves, so a panel over a panel
        // is no darker there than anywhere: its frost has what's on the one below, blurred, not its tint and shadow over
        // it again — the user's word, 22 Dec: "show like everything below them rather than adding one after another")
        let (mut shapes, mut since) = (Vec::with_capacity(flat.len() + 2), 0);
        for s in flat {
            let pane = held(&s.shape);
            if pane {
                let under = shapes[since..].iter().filter_map(|c: &ClippedShape| Some(ClippedShape { clip_rect: c.clip_rect, shape: undimmed(&c.shape, win, veil)?, transform_after_tessellation: c.transform_after_tessellation })).collect();
                if let Some(r) = crate::smooth::redraw(ctx, under, out.pixels_per_point, fresh) {
                    // (its look the same frame to frame: what it draws is the shapes before it — Windows' own frame draws
                    // nothing again while they're the same: frame.rs)
                    shapes.push(ClippedShape::new(win, egui::Shape::Callback(crate::smooth::callback_panes(win, None, Some(0), Frosting { r, first: since == 0, keep: fresh }))));
                }
            }
            shapes.push(s);
            if pane {
                since = shapes.len();
            }
        }
        out.shapes = shapes;
    }
}

/// When a place to pick a background was last open; none once what was made for it is let go (let_go).
static PICKED: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
/// Whether it's been shut long enough for that.
fn picked_long_ago() -> bool {
    PICKED.lock().unwrap().is_some_and(|t| t.elapsed() >= *PICK_REST)
}
/// How long that is (the tests': NETHERFLOW_PICK_REST).
static PICK_REST: std::sync::LazyLock<std::time::Duration> =
    std::sync::LazyLock::new(|| std::time::Duration::from_secs(std::env::var("NETHERFLOW_PICK_REST").ok().and_then(|v| v.parse().ok()).unwrap_or(30)));

/// A scene's program; that of its points, drawn over it, where it has any (vs_dots: Soul's dust, the Galaxy's stars)
/// and how many (its POINTS); and whether it reads the tile of numbers its noise comes from (head.wgsl's gnoise), or — with
/// points and without it — Soul's figures.
struct Made {
    pipe: wgpu::RenderPipeline,
    dots: Option<(wgpu::RenderPipeline, u32)>,
    grain: bool,
    cells: Option<(wgpu::RenderPipeline, std::sync::Arc<str>)>, // (a scene in characters: its cells' pass, and its source — cells_size)
}

impl Made {
    fn draw(&self, p: &mut wgpu::RenderPass<'_>) {
        p.set_pipeline(&self.pipe);
        p.draw(0..3, 0..1);
        if let Some((d, n)) = &self.dots {
            p.set_pipeline(d);
            p.draw(0..4, 0..*n);
        }
    }
}

pub struct Gfx {
    layout: wgpu::BindGroupLayout,
    pl: wgpu::PipelineLayout,
    scenes: Vec<Option<Made>>,
    souls: Option<wgpu::BindGroup>, // (Soul's figures, once it's been drawn)
    figures: Option<std::thread::JoinHandle<image::GrayImage>>, // (and while they're read)
    grain: Option<wgpu::BindGroup>, // (the tile of numbers, once a scene that reads it has been drawn)
    came: f32,                      // (when this background came, on the backdrop's clock)
    // (a scene this card couldn't make — its error in crash.log: Smoke drawn in its place, never a crash)
    bad: Vec<bool>,
    fell: Option<usize>, // (the one the last run fell over on: not made, as if bad, till one's picked — crash.rs)
    // (the scenes being made, each on a thread of its own — DirectX's compiler takes up to a fifth of a second over one; a
    // scene wanted before it's made is owed a frame, and the frames keep coming till it is)
    making: Vec<Option<std::thread::JoinHandle<Option<Made>>>>,
    owed: bool,
    late: bool, // (the start's background wasn't made in time: the page's plain colour meanwhile, then it melts in)
    // (every scene made ahead, one after another on a thread of its own, from the start's first frame: a background picked
    // for the first time then melts in at once — its program waited for, it had held the picture still for up to a few
    // tenths of a second, and leaving Soul a frame of 60 ms. Each scene taken once, by that thread or by the one wanting
    // it first)
    claimed: std::sync::Arc<Vec<std::sync::atomic::AtomicBool>>,
    ahead: Option<std::sync::Mutex<std::sync::mpsc::Receiver<(usize, Option<Made>)>>>,
    ctx: egui::Context,
    down: wgpu::RenderPipeline,
    blur_h: wgpu::RenderPipeline,
    blur_v: wgpu::RenderPipeline,
    blit: wgpu::RenderPipeline,
    plain: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    panes: wgpu::Buffer,
    sampler: wgpu::Sampler,
    t: Option<Targets>,
    used: u32,
    // the Visualiser: its programs (made when first shown), the music's bands as a row of pixels, its two pictures
    looks: Option<(Vec<Option<wgpu::RenderPipeline>>, wgpu::RenderPipeline, Option<wgpu::ShaderModule>)>, // (… and its WGSL's module, where not shipped)
    vis_made: Option<std::thread::JoinHandle<(Vec<wgpu::RenderPipeline>, wgpu::RenderPipeline, Option<wgpu::ShaderModule>)>>, // (… made ahead: warm_vis)
    spec: wgpu::Texture,
    feed: Option<Feed>,
    // the Cover background's picture, as the scene's pass reads it (and which one it is)
    pic: Option<(u64, wgpu::BindGroup)>,
    pid: Option<u64>, // (the Cover background's picture last drawn: a new one — the next song's cover — fades in)
    // a background changing: the scene last drawn, the change under way (Swap), the pass that melts the two together and
    // its own copy of the frame's numbers (its `drift`: how far along)
    last: Option<usize>,
    swap: Option<Swap>,
    mix: wgpu::RenderPipeline,
    mixg: wgpu::Buffer,
    still: Option<wgpu::RenderPipeline>, // (software graphics: the still picture put on screen pixel for pixel — fs_still)
    // a phone's: what puts its small picture on screen; or, this frame, the scene drawn straight there instead (and
    // whether it reads the song's cover) and the numbers it was last drawn with; the panels' blur owed till one's drawn
    screen: Option<wgpu::RenderPipeline>,
    straight: bool, // (the screen's own colours are the scenes' programs': straight can be)
    direct: Option<(usize, bool)>,
    kept: Globals,
    blur_owed: bool,
    under: Vec<Under>, // (this frame's, till the blur: Under)
    under_was: bool,   // (the last blur had some: the next made again, without them once they're gone)
    tile: Option<(wgpu::Texture, wgpu::TextureView)>, // (the noise's numbers, bound for every scene: tiled)
    tile_owed: bool,
    // a phone's frost (FROST): its buffers, whether it was on last frame, a blurred copy not yet copied out, the page's
    // tone this frame (its colour, how much of it lies over the backdrop: phone.wgsl)
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    frost: Option<Frost>,
    frost_was: bool,
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fresh: bool,
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    tone: [f32; 4],
    // the panels' frost on the computer (Frosting): the screen's format; the true Gaussian's two passes and what makes a
    // picture small for it (a phone's frost's too: frost_screen); the window's own picture of what's under the panels (its
    // size, its picture, what reads it), and whether the last frame drawn had one; the blurred copies made this frame —
    // one for each layer of panels, each kept till the frame's drawn: its size, its picture, what reads it — and how many,
    // and the last frame's; the Gaussian's halfway picture, at their size
    target: wgpu::TextureFormat,
    gauss: [wgpu::RenderPipeline; 3],
    phone: Three, // (a phone's Glass: its lights' programs — SHEET, glass.wgsl)
    src: Option<([u32; 2], wgpu::TextureView, wgpu::BindGroup)>,
    src_used: bool,
    copies: Vec<([u32; 2], wgpu::TextureView, wgpu::BindGroup)>,
    made: usize,
    last_made: usize,
    half: [Option<([u32; 2], wgpu::TextureView, wgpu::BindGroup)>; 2], // (… and the deep one's)
    // Glass (LENS): its programs, the panes' and its light's two (light); and what its panes read, a layer each: the light
    // under them; the backdrop's own softened one is old (a panel's frost came before it was made: softened)
    lens: Three,
    stale: bool,
    seen: Vec<Option<[wgpu::BindGroup; 2]>>, // (0 the backdrop's alone, then a layer each)
    lights: Vec<Option<([u32; 2], [wgpu::TextureView; 2])>>, // (… the light it's made from, soft and deep)
    back_lit: bool,                                          // (the backdrop's made this frame)
    deep: Vec<([u32; 2], wgpu::TextureView, wgpu::BindGroup)>, // (… and deep: each layer's soft copy softened again — deepen)
    mid: Vec<([u32; 2], wgpu::TextureView, wgpu::BindGroup)>, // (… and hardly soft: its small picture before it's softened)
    cells: Option<Cells>,
}

/// How long a background takes to melt into the next, from the new one's first frame (seconds; the user's "make it
/// quicker": .6, from 1.1).
pub const SWAP: f32 = 0.6;

/// A background changing: the backdrop's picture as it was the moment it changed, held (old); the new scene drawn alive
/// into nw; the two melted together into the backdrop's own picture (post.wgsl's fs_mix). A change during a change
/// holds the picture as it has got to, and melts that into the newest.
struct Swap {
    nw: wgpu::TextureView,
    g: wgpu::BindGroup,
    since: Option<std::time::Instant>,
    soft: bool, // (the next song's cover: the two simply crossfaded, over COVER_SWAP)
}

/// A phone's backdrop drawn so many times over in a picture: once, more only as the app learns what one costs these
/// graphics (android.rs); and the scene the last picture had, drawn straight on the screen (its place, from 1; 0: none).
pub static TIMES: AtomicU32 = AtomicU32::new(1);
pub static DREW: AtomicU32 = AtomicU32::new(0);
/// How many scenes' programs are held (the tests' log).
pub static HELD: AtomicU32 = AtomicU32::new(0);
/// A background still to come (its program being made, or it melting in): a phone's core draws on till it's there (android.rs).
pub static COMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How long the Cover background takes to crossfade into the next song's cover (seconds).
pub const COVER_SWAP: f32 = 0.9;

/// The Visualiser's two pictures, taking turns: each frame is drawn into one from the other (`at`: the last drawn).
struct Feed {
    bsize: [u32; 2],
    v: [wgpu::TextureView; 2],
    g: [wgpu::BindGroup; 2],
    at: usize,
}

struct Targets {
    size: [u32; 2],
    bsize: [u32; 2],
    bg: wgpu::TextureView,
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    g_bg: wgpu::BindGroup,
    g_down: wgpu::BindGroup,
    g_h: wgpu::BindGroup,
    g_v: wgpu::BindGroup,
    g_comp: wgpu::BindGroup,
}

const PANE_ATTRS: [wgpu::VertexAttribute; 10] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];

// (scene k's program, made on a thread of its own)
fn make(device: &wgpu::Device, pl: &wgpu::PipelineLayout, k: usize) -> std::thread::JoinHandle<Option<Made>> {
    let (device, pl) = (device.clone(), pl.clone());
    std::thread::spawn(move || {
        let made = build(&device, &pl, k);
        save(&device);
        made
    })
}

/// The tests' gpu:scenes — every scene but Smoke made as a card that can't would (its program without its fs_bg).
pub static BREAK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// (what a scene asks for: how many points it has, and the tile of numbers — head.wgsl's gnoise, where it's used)
fn asks(src: &str) -> (Option<u32>, bool) {
    (src.split_once("const POINTS: u32 = ").and_then(|s| s.1.split('u').next()?.parse().ok()), src.matches("gnoise(").count() > 1)
}

// (a scene drawn in characters (fs_cells): its cells' picture, five texels a cell — the grid as the scene's own
// ah_cs / ak_cs has it, one cell over for safety)
fn cells_size(src: &str, bres: [f32; 2]) -> [u32; 2] {
    let (ch, wide) = if src.contains("fn ak_cs(") { ((12. * bres[1] / 1080.).round_ties_even().max(6.), 0.6f32) } else { ((bres[1] / 96.).round_ties_even().max(8.), 0.7) };
    let cw = (ch * wide).round_ties_even();
    [((bres[0] / cw).ceil() as u32 + 1) * 5, (bres[1] / ch).ceil() as u32 + 1]
}

// (the cells' picture for a window of bres, made where it isn't that size's yet, and their pass into it)
struct Cells {
    size: [u32; 2],
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Cells {
    fn draw(at: &mut Option<Cells>, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, m: &Made, bres: [f32; 2], group: &wgpu::BindGroup, group_of: impl FnOnce(&wgpu::TextureView) -> wgpu::BindGroup) {
        let Some((pipe, src)) = &m.cells else { return };
        let size = cells_size(src, bres);
        if at.as_ref().is_none_or(|c| c.size != size) {
            let view = Gfx::texture(device, size[0], size[1]);
            *at = Some(Cells { size, group: group_of(&view), view });
        }
        pass(enc, &at.as_ref().unwrap().view, pipe, group);
    }
}

// (a scene's tables — "const PIC = array<u32, 176>(" — as the program's own, once: Linux's software graphics copied the whole
// of one at each look into it, and took minutes over Tide's, the app standing still meanwhile. The same numbers)
#[cfg(any(target_os = "linux", test))]
fn one_table(src: &str) -> String {
    let line = |l: &str| {
        let (name, rest) = l.strip_prefix("const ")?.split_once(" = array<")?;
        let (of, rest) = rest.split_once('(')?;
        Some(format!("var<private> {name}: array<{of} = array<{of}({rest}"))
    };
    src.lines().map(|l| line(l).unwrap_or_else(|| l.to_string()) + "\n").collect()
}

// (scene k's program: how long it took, with the tests' frame costs — NETHERFLOW_PERF. None where the card couldn't make it)
fn build(device: &wgpu::Device, pl: &wgpu::PipelineLayout, k: usize) -> Option<Made> {
    let at = std::time::Instant::now();
    let (name, mut src) = source(k);
    if k > 0 && BREAK.load(Relaxed) {
        src = src.replace("fn fs_bg(", "fn fs_broken(");
    }
    #[cfg(target_os = "linux")]
    if device.adapter_info().device_type == wgpu::DeviceType::Cpu {
        src = one_table(&src);
    }
    let (points, grain) = asks(&src);
    let of = |m: &[wgpu::ShaderModule]| {
        // (the kept programs': one module each — vs_full, fs_bg, then the points' two; WGSL's: one for all)
        let at = |i: usize| &m[i.min(m.len() - 1)];
        let cells = src.contains("fn fs_cells(").then(|| (pipe2(device, pl, (at(0), &m[m.len() - 1]), "vs_full", "fs_cells", OFF, false), std::sync::Arc::from(src.as_str())));
        Made { pipe: pipe2(device, pl, (at(0), at(1)), "vs_full", "fs_bg", OFF, false), dots: points.map(|n| (dots(device, pl, (at(2), at(3))), n)), grain, cells }
    };
    #[cfg(windows)]
    let ready = kept::modules(device, name, &src, points.is_some(), src.contains("fn fs_cells(")).and_then(|m| crate::crash::caught(device, || of(&m)).ok());
    #[cfg(not(windows))]
    let ready: Option<Made> = None;
    let p = match ready {
        Some(made) => Ok(made),
        None => crate::crash::caught(device, || of(&[device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(src.as_str().into()) })])),
    };
    if crate::perf::on() {
        eprintln!("scene {name} made in {:.0} ms", at.elapsed().as_secs_f32() * 1000.);
    }
    p.map_err(|e| crate::crash::write(&format!("graphics error, the background {name} not made: {e}"))).ok()
}

// (a scene's points: a square each, four corners, their light added to what's there)
fn dots(device: &wgpu::Device, pl: &wgpu::PipelineLayout, (vm, fm): (&wgpu::ShaderModule, &wgpu::ShaderModule)) -> wgpu::RenderPipeline {
    let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("dots"),
        layout: Some(pl),
        vertex: wgpu::VertexState { module: vm, entry_point: Some("vs_dots"), buffers: &[], compilation_options: wgpu::PipelineCompilationOptions::default() },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: fm,
            entry_point: Some("fs_dots"),
            targets: &[Some(wgpu::ColorTargetState { format: OFF, blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        multiview_mask: None,
        cache: cached(device).as_ref(),
    })
}

// (the profile's folder: what's compiled is kept in it between runs)
static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
pub fn keep(profile: std::path::PathBuf) {
    _ = DIR.set(profile);
}

// (Vulkan's cache of the programs it compiles — Linux, the phone —, kept in the profile's "vulkan.cache" and loaded at the
// next start; data of another card or driver is left unused by wgpu. With it, how much of it is saved)
static CACHE: std::sync::Mutex<Option<(wgpu::Device, wgpu::PipelineCache, usize)>> = std::sync::Mutex::new(None);
/// Another card, or none (main.rs: card_begin, forget): the last one's let go. (Two opened one after another can't be told
/// apart by `==`: each is the first of its own instance.)
pub fn gone() {
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}
pub(crate) fn cached(device: &wgpu::Device) -> Option<wgpu::PipelineCache> {
    if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
        return None;
    }
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, cache, _)) = c.as_ref().filter(|c| c.0 == *device) {
        return Some(cache.clone());
    }
    let data = std::fs::read(DIR.get()?.join("vulkan.cache")).ok();
    let len = data.as_ref().map_or(0, Vec::len);
    // (safe: the bytes are get_data's own, written whole — save —, and `fallback` starts an empty one where they don't suit)
    let cache = unsafe { device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor { label: Some("kept"), data: data.as_deref(), fallback: true }) };
    *c = Some((device.clone(), cache.clone(), len));
    Some(cache)
}
// (written where it has grown: aside and moved over, never half a file under its name)
pub(crate) fn save(device: &wgpu::Device) {
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let (Some((_, cache, len)), Some(dir)) = (c.as_mut().filter(|c| c.0 == *device), DIR.get()) else { return };
    let Some(data) = cache.get_data().filter(|d| d.len() != *len) else { return };
    let aside = dir.join(format!("vulkan.{}", std::process::id()));
    if std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&aside, &data)).and_then(|_| std::fs::rename(&aside, dir.join("vulkan.cache"))).is_ok() {
        *len = data.len();
    }
}

/// A scene's compiled programs kept between runs (Windows, DirectX 12: wgpu 30 has no pipeline cache there, and FXC's
/// work is most of what making a program costs — 30 s of a core for them all). naga writes the HLSL wgpu would from the
/// same layout (`layout`), FXC compiles it with wgpu's flags, the bytes are kept in the profile and given to DirectX as
/// they are. Anything amiss (no profile, an old card, a bad file): None, and the program is made from its WGSL.
#[cfg(windows)]
pub(crate) mod kept {
    use crate::programs;
    use eframe::wgpu;
    use std::hash::{Hash, Hasher};

    // (every program's code compiled as the app is built — build.rs, programs.rs —, inside the app: taken as it is, no naga,
    // no compiler, no file. Found by its whole WGSL: a changed or unshipped one — the tests' folder, a phone's rules — is
    // made below)
    include!(concat!(env!("OUT_DIR"), "/shipped.rs"));

    pub(super) fn shipped(src: &str, entry: &str) -> Option<&'static [u8]> {
        let key = programs::key(src, entry);
        SHIPPED.binary_search_by_key(&key, |s| s.0).ok().map(|i| SHIPPED[i].1)
    }

    fn module(device: &wgpu::Device, entry: &str, code: &[u8]) -> Option<wgpu::ShaderModule> {
        let points = [wgpu::PassthroughShaderEntryPoint { name: entry.into(), workgroup_size: (0, 0, 0) }];
        crate::crash::caught(device, || unsafe {
            device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough { label: Some(entry), entry_points: points.as_slice().into(), dxil: Some(code.into()), ..Default::default() })
        })
        .ok()
    }

    /// The Visualiser's two modules for `fs`, from the shipped code.
    pub(super) fn vis(device: &wgpu::Device, src: &str, fs: &str) -> Option<[wgpu::ShaderModule; 2]> {
        if !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS) {
            return None;
        }
        let of = |entry| module(device, entry, shipped(src, entry)?);
        Some([of("vs_full")?, of(fs)?])
    }

    pub(super) fn modules(device: &wgpu::Device, name: &str, src: &str, dots: bool, cells: bool) -> Option<Vec<wgpu::ShaderModule>> {
        if !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS) {
            return None;
        }
        let entries = programs::entries(dots, cells);
        if let Some(all) = entries.iter().map(|e| shipped(src, e.0)).collect::<Option<Vec<_>>>() {
            return entries.iter().zip(all).map(|(e, code)| module(device, e.0, code)).collect();
        }
        let dir = &super::DIR.get()?.join("programs");
        let (naga, info) = programs::parse(src)?;
        let options = programs::options(crate::settings::phone_card());
        entries
            .iter()
            .map(|&(entry, vertex, with)| {
                let (hlsl_src, real, target) = programs::hlsl(&naga, &info, &options, entry, vertex, with)?;
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (&hlsl_src, &real, target).hash(&mut h);
                let key = h.finish().to_le_bytes();
                let file = dir.join(format!("{name}-{entry}.bin"));
                let code = match std::fs::read(&file) {
                    Ok(b) if b.len() > 8 && b[..8] == key => b[8..].to_vec(),
                    _ => {
                        let code = programs::fxc(&hlsl_src, &real, target)?;
                        // (written aside and moved over: never half a file under its name)
                        let aside = file.with_extension(format!("{}", std::process::id()));
                        _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&aside, [&key[..], &code].concat())).and_then(|_| std::fs::rename(&aside, &file));
                        code
                    }
                };
                module(device, entry, &code)
            })
            .collect()
    }
}

/// The tile of numbers noise is read from (head.wgsl's gnoise): 512 a side, its first row and column again at its end.
pub(crate) fn grain(device: &wgpu::Device, queue: &wgpu::Queue, film: bool) -> wgpu::TextureView {
    let (t, v) = grain_tex(device);
    grain_fill(queue, &t, film);
    v
}
fn grain_tex(device: &wgpu::Device) -> (wgpu::Texture, wgpu::TextureView) {
    let size = wgpu::Extent3d { width: 513, height: 513, depth_or_array_layers: 1 };
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    let t = device.create_texture(&wgpu::TextureDescriptor { label: Some("numbers"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage, view_formats: &[] });
    let v = t.create_view(&wgpu::TextureViewDescriptor::default());
    (t, v)
}
fn grain_fill(queue: &wgpu::Queue, t: &wgpu::Texture, film: bool) {
    // (the start's film: its middle is 0, so the tile's second half holds the numbers of the cells -256 to -1)
    let cell = |v: u32| if film && v % 512 > 255 { (v % 512).wrapping_sub(512) } else { v % 512 };
    let at = |x: u32, y: u32| {
        let mut h = cell(x).wrapping_mul(1597334677) ^ cell(y).wrapping_mul(3812015801);
        for (s, m) in [(16, 2246822519), (13, 3266489917)] {
            h = (h ^ h >> s).wrapping_mul(m);
        }
        (h >> 24) as u8
    };
    let px: Vec<u8> = (0..513 * 513).map(|i| at(i % 513, i / 513)).collect();
    queue.write_texture(t.as_image_copy(), &px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(513), rows_per_image: None }, t.size());
}
// (the picture a scene reads)
fn read(device: &wgpu::Device, queue: &wgpu::Queue, m: &Made) -> wgpu::TextureView {
    match m {
        Made { grain: true, .. } => grain(device, queue, false),
        Made { dots: Some(_), .. } => souls(device, queue, &figures()),
        _ => Gfx::texture(device, 1, 1),
    }
}

/// Soul's figures and where its dust lies (assets/souls.png: tools/souls.py draws it, and says what's where).
fn figures() -> image::GrayImage {
    image::load_from_memory(include_bytes!("../assets/souls.png")).map(|i| i.to_luma8()).unwrap_or_else(|_| image::GrayImage::from_pixel(1, 1, image::Luma([255])))
}
fn souls(device: &wgpu::Device, queue: &wgpu::Queue, i: &image::GrayImage) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: i.width(), height: i.height(), depth_or_array_layers: 1 };
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    let tex = device.create_texture(&wgpu::TextureDescriptor { label: Some("souls"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage, view_formats: &[] });
    queue.write_texture(tex.as_image_copy(), i, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(i.width()), rows_per_image: None }, size);
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

// (the Visualiser's program with `fs`: from the shipped code, else from its WGSL, its module made once: `wgsl`)
fn vis_pipe(device: &wgpu::Device, pl: &wgpu::PipelineLayout, wgsl: &mut Option<wgpu::ShaderModule>, fs: &str) -> wgpu::RenderPipeline {
    let src = format!("{HEAD}{VIS}");
    #[cfg(windows)]
    if let Some([v, f]) = kept::vis(device, &src, fs) {
        if let Ok(p) = crate::crash::caught(device, || pipe2(device, pl, (&v, &f), "vs_full", fs, OFF, false)) {
            return p;
        }
    }
    let module = wgsl.get_or_insert_with(|| device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("vis"), source: wgpu::ShaderSource::Wgsl(src.into()) }));
    pipe(device, pl, module, "vs_full", fs, OFF, false)
}

fn pipe(device: &wgpu::Device, pl: &wgpu::PipelineLayout, module: &wgpu::ShaderModule, vs: &str, fs: &str, format: wgpu::TextureFormat, panes: bool) -> wgpu::RenderPipeline {
    pipe2(device, pl, (module, module), vs, fs, format, panes)
}
fn pipe2(device: &wgpu::Device, pl: &wgpu::PipelineLayout, (vm, fm): (&wgpu::ShaderModule, &wgpu::ShaderModule), vs: &str, fs: &str, format: wgpu::TextureFormat, panes: bool) -> wgpu::RenderPipeline {
    let premul = wgpu::BlendState {
        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
    };
    let inst = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Pane>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &PANE_ATTRS })];
    let make = || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(pl),
        vertex: wgpu::VertexState { module: vm, entry_point: Some(vs), buffers: if panes { &inst } else { &[] }, compilation_options: wgpu::PipelineCompilationOptions::default() },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: fm,
            entry_point: Some(fs),
            targets: &[Some(wgpu::ColorTargetState { format, blend: if panes { Some(premul) } else { None }, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        multiview_mask: None,
        cache: cached(device).as_ref(),
    });
    // (the computer very busy, the graphics card's driver now and then can't make a program it makes every other time —
    // "Unspecified error", a start that fell over in the tests' layout sweep: once more, before it's that error)
    let scope = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let p = make();
    let failed = matches!(std::future::Future::poll(std::pin::pin!(scope.pop()), &mut std::task::Context::from_waker(std::task::Waker::noop())), std::task::Poll::Ready(Some(_)));
    if failed { make() } else { p }
}

impl Gfx {
    pub fn new(device: &wgpu::Device, target: wgpu::TextureFormat, ctx: egui::Context, first: usize, soft: bool) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("post"), source: wgpu::ShaderSource::Wgsl(format!("{HEAD}{POST}").into()) });
        let layout = layout(device);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("gfx"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        // (the first background's program begun beside the seven below: on DirectX it takes the longest)
        let mut making: Vec<_> = (0..SCENES.len() + more().count()).map(|_| None).collect();
        let mut bad = vec![false; making.len()];
        let fell = crate::crash::fell().and_then(|n| scene(&n)).filter(|k| *k > 0);
        fell.map(|k| bad[k] = true);
        let first = if fell == Some(first) { 0 } else { first };
        if fell.is_none() {
            crate::crash::trial(first, false, || name(first));
        }
        making[first] = Some(make(device, &pl, first));
        let claimed = std::sync::Arc::new((0..making.len()).map(|k| std::sync::atomic::AtomicBool::new(k == first || Some(k) == fell)).collect::<Vec<_>>());
        // (the seven made side by side: on DirectX each is compiled on its own, and one after another they'd hold the start
        // up)
        let (pl_, m) = (&pl, &module);
        let ([down, blur_h, blur_v, blit, plain, glass, mix], gauss) = std::thread::scope(|s| {
            // (the panels' frost's Gaussian — Frosting; a phone's frost's: frost_screen)
            let gauss = ["fs_gauss_h", "fs_gauss_v", "fs_shrink"].map(|fs| s.spawn(move || pipe(device, pl_, m, "vs_full", fs, OFF, false)));
            let seven = [("vs_full", "fs_down", OFF, false), ("vs_full", "fs_blur_h", OFF, false), ("vs_full", "fs_blur_v", OFF, false),
             ("vs_full", "fs_blit", target, false), ("vs_full", "fs_plain", target, false), ("vs_glass", "fs_glass", target, true),
             ("vs_full", "fs_mix", OFF, false)]
                .map(|(vs, fs, format, panes)| s.spawn(move || pipe(device, pl_, m, vs, fs, format, panes)))
                .map(|j| j.join().unwrap());
            (seven, gauss.map(|j| j.join().unwrap()))
        });
        let ubuf = |label| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (globals, mixg) = (ubuf("globals"), ubuf("mix"));
        let panes = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("panes"),
            size: (MAX_PANES * std::mem::size_of::<Pane>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gfx"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let spec = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bands"),
            size: wgpu::Extent3d { width: BANDS as u32, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let still = soft.then(|| pipe(device, &pl, &module, "vs_full", "fs_still", target, false));
        let screen = crate::settings::phone_card().then(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("phone"), source: wgpu::ShaderSource::Wgsl((tiled(HEAD) + PHONE).into()) });
            pipe(device, &pl, &module, "vs_full", "fs_screen", target, false)
        });
        let tile = screen.is_some().then(|| grain_tex(device));
        save(device);
        Self { layout, pl, scenes: (0..SCENES.len() + more().count()).map(|_| None).collect(), bad, fell, making, owed: false, late: false, souls: None, figures: None, grain: None, came: 0., claimed, ahead: None, ctx, down, blur_h, blur_v, blit, plain, glass, globals, panes, sampler, t: None, used: 0, looks: None, vis_made: None, spec, feed: None, pic: None, pid: None, last: None, swap: None, mix, mixg, still, screen, straight: target == OFF, direct: None, kept: Globals::default(), blur_owed: false, under: Vec::new(), under_was: false, tile_owed: tile.is_some(), tile, frost: None, frost_was: false, fresh: false, tone: [0.; 4], target, gauss, phone: Three::default(), src: None, src_used: false, lens: Three::default(), stale: false, seen: Vec::new(), lights: Vec::new(), back_lit: false, deep: Vec::new(), mid: Vec::new(), copies: Vec::new(), made: 0, last_made: 0, half: [None, None], cells: None }
    }

    fn texture(device: &wgpu::Device, w: u32, h: u32) -> wgpu::TextureView {
        Self::texture_of(device, w, h, OFF)
    }
    fn texture_of(device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                // (a phone's blurred copy is read back: frost)
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | if cfg!(target_os = "android") { wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::empty() },
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    }

    // (the two pictures a pass reads)
    fn group(&self, device: &wgpu::Device, x: &wgpu::TextureView, y: &wgpu::TextureView) -> wgpu::BindGroup {
        self.group_of(device, &self.globals, x, y)
    }
    fn group_of(&self, device: &wgpu::Device, numbers: &wgpu::Buffer, x: &wgpu::TextureView, y: &wgpu::TextureView) -> wgpu::BindGroup {
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: numbers.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(x) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(y) },
        ];
        entries.extend(self.tile.as_ref().map(|t| wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&t.1) }));
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.layout, entries: &entries })
    }

    /// The Visualiser's programs, every look's and its glow's, made on a thread of their own once the first backdrop is
    /// drawn: its first frame then has nothing to make (the smooth part — a frame of 80 ms there before).
    fn warm_vis(&mut self, device: &wgpu::Device) {
        if self.looks.is_some() || self.vis_made.is_some() {
            return;
        }
        let (device, pl) = (device.clone(), self.pl.clone());
        self.vis_made = Some(std::thread::spawn(move || {
            let mut module = None;
            let vc = vis_pipe(&device, &pl, &mut module, "fs_vc");
            ((0..LOOKS).map(|k| vis_pipe(&device, &pl, &mut module, &format!("fs_v{k}"))).collect(), vc, module)
        }));
    }

    // (the Visualiser's look k and its glow: made ahead (warm_vis), or when first shown; its pictures: new and black at a
    // new size)
    fn vis(&mut self, device: &wgpu::Device, k: usize, bsize: [u32; 2]) {
        if self.looks.is_none() {
            self.looks = Some(match self.vis_made.take().and_then(|j| j.join().ok()) {
                Some((looks, vc, module)) => (looks.into_iter().map(Some).collect(), vc, module),
                None => {
                    let mut module = None;
                    let vc = vis_pipe(device, &self.pl, &mut module, "fs_vc");
                    ((0..LOOKS).map(|_| None).collect(), vc, module)
                }
            });
        }
        let (looks, _, module) = self.looks.as_mut().unwrap();
        if looks[k].is_none() {
            looks[k] = Some(vis_pipe(device, &self.pl, module, &format!("fs_v{k}")));
        }
        if self.feed.as_ref().is_none_or(|f| f.bsize != bsize) {
            let v = [Self::texture(device, bsize[0], bsize[1]), Self::texture(device, bsize[0], bsize[1])];
            let s = self.spec.create_view(&wgpu::TextureViewDescriptor::default());
            let g = [self.group(device, &v[0], &s), self.group(device, &v[1], &s)];
            self.feed = Some(Feed { bsize, v, g, at: 0 });
        }
    }

    // (a scene's picture, on the graphics card — the Cover background's the card's own copy of the cover, sent nothing)
    fn picture(&self, device: &wgpu::Device, queue: &wgpu::Queue, p: &Pic, soft: Option<&wgpu::Texture>, sharp: Option<&wgpu::Texture>) -> wgpu::BindGroup {
        if let Some(t) = soft {
            let (v, s) = (t.create_view(&wgpu::TextureViewDescriptor::default()), sharp.map(|t| t.create_view(&wgpu::TextureViewDescriptor::default())));
            return self.group(device, &v, s.as_ref().unwrap_or(&v));
        }
        let size = wgpu::Extent3d { width: p.w, height: p.h, depth_or_array_layers: 1 };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cover"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &p.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(p.w * 4), rows_per_image: Some(p.h) },
            size,
        );
        let v = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let s = sharp.map(|t| t.create_view(&wgpu::TextureViewDescriptor::default()));
        self.group(device, &v, s.as_ref().unwrap_or(&v))
    }

    // (a scene's program: made ahead (warm_all), or on a thread of its own the first time it's wanted — the screen keeping
    // its last picture meanwhile — or waited for, where there's no last picture to keep)
    fn scene(&mut self, device: &wgpu::Device, k: usize, wait: bool) -> Option<&Made> {
        self.ready(device, k, wait).and_then(|k| self.scenes[k].as_ref())
    }

    // (scene k's place in `scenes` once it's made — Smoke's where the card couldn't make k)
    fn ready(&mut self, device: &wgpu::Device, k: usize, wait: bool) -> Option<usize> {
        if self.scenes[k].is_none() && !self.bad[k] {
            self.warm(device, k);
            if wait || self.making[k].as_ref().is_some_and(|j| j.is_finished()) {
                if let Some(j) = self.making[k].take() {
                    match j.join() {
                        Ok(Some(p)) => self.scenes[k] = Some(p),
                        _ => self.bad[k] = true,
                    }
                }
            }
            // (the ones made ahead so far; waited for, this one: the thread making them has it)
            while self.scenes[k].is_none() && !self.bad[k] {
                let Some(rx) = &self.ahead else { break };
                let rx = rx.lock().unwrap_or_else(|e| e.into_inner());
                let Some((j, p)) = (if wait { rx.recv().ok() } else { rx.try_recv().ok() }) else { break };
                drop(rx);
                match p {
                    Some(p) => _ = self.scenes[j].get_or_insert(p),
                    None => self.bad[j] = true,
                }
            }
        }
        match (self.scenes[k].is_some(), self.bad[k]) {
            (true, _) => Some(k),
            (false, true) if k > 0 => self.ready(device, 0, wait),
            _ => None,
        }
    }

    // (whether scene `i` has what it reads: Soul's figures, the first time, on a thread of their own — eight million
    // numbers to unpack, a few frames' time — the screen keeping its last picture meanwhile)
    fn figured(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, i: usize) -> bool {
        if self.scenes[i].as_ref().is_some_and(|m| m.grain) {
            if self.grain.is_none() {
                let v = grain(device, queue, false);
                self.grain = Some(self.group(device, &v, &v));
            }
            return true;
        }
        if self.souls.is_some() || self.scenes[i].as_ref().is_none_or(|m| m.dots.is_none()) {
            return true;
        }
        if !self.figures.get_or_insert_with(|| std::thread::spawn(figures)).is_finished() {
            return false;
        }
        let i = self.figures.take().and_then(|j| j.join().ok()).unwrap_or_else(figures);
        let v = souls(device, queue, &i);
        self.souls = Some(self.group(device, &v, &v));
        true
    }

    // (the start's background: waited for a moment only — most are made by then, and the heaviest (Coral, Soul) held the
    // app's first frame for one to two seconds; not again at a new window size meanwhile)
    fn soon(&mut self, device: &wgpu::Device, k: usize) -> Option<usize> {
        let at = std::time::Instant::now();
        loop {
            let made = self.ready(device, k, false);
            if made.is_some() || self.late || at.elapsed().as_millis() > 250 {
                return made;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Starts making scene `k`'s program, where it isn't made or being made (the first background's: while the app starts).
    pub fn warm(&mut self, device: &wgpu::Device, k: usize) {
        if self.scenes[k].is_none() && self.making[k].is_none() && !self.claimed[k].swap(true, Relaxed) {
            self.making[k] = Some(make(device, &self.pl, k));
        }
    }

    // every scene's program made ahead, one after another on a thread of its own, from the first time a place to pick one
    // is open (Backdrop's `pick`) — not from the first frame: there it was 1.5-4 s of a core's work in the first seconds,
    // and every program held, picked or not. One picked before its turn gets a thread of its own at once (scene, warm):
    // it waits for its own program only, never the queue
    fn warm_all(&mut self, device: &wgpu::Device) {
        if self.ahead.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (device, pl, claimed) = (device.clone(), self.pl.clone(), self.claimed.clone());
        std::thread::spawn(move || {
            // (the lowest of the app's threads: made in the processor's spare moments, never in the way of the screen, the
            // song or a game — a pick before its turn has a thread of its own at its usual place: scene, warm)
            #[cfg(windows)]
            unsafe {
                use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
            }
            #[cfg(target_os = "android")]
            crate::android::least();
            #[cfg(target_os = "linux")]
            unsafe {
                extern "C" {
                    fn setpriority(which: i32, who: u32, nice: i32) -> i32;
                }
                setpriority(0, 0, 19); // (Linux's 0, 0: this thread alone)
            }
            // (the themes' first, in their cards' order: the menu opens on their page, and Spider's city alone takes
            // some 3 s to make where Windows has only its older compiler: one picked there is then ready, or nearly;
            // then the backgrounds, in theirs)
            let themes: Vec<usize> = crate::themes::SKINS.iter().filter_map(|s| scene(s.name)).collect();
            let all = themes.iter().copied().chain((0..claimed.len()).filter(|k| !themes.contains(k)));
            for k in all.filter(|k| Some(*k) != scene(crate::q::SCENE)) {
                if !claimed[k].swap(true, Relaxed) && tx.send((k, build(&device, &pl, k))).is_err() {
                    return;
                }
            }
            save(&device);
        });
        self.ahead = Some(std::sync::Mutex::new(rx));
    }

    /// A place to pick a background shut a while: every program but the one on screen (`k`'s) let go, some 13 MB of a PC's
    /// memory. The next time one opens they're made again as the first — from what the card's driver kept of them.
    fn let_go(&mut self, k: usize) {
        self.ahead = None; // (the thread still making them ends with the one it's on)
        for j in (0..self.scenes.len()).filter(|j| *j != k && (*j > 0 || !self.bad[k])) {
            self.scenes[j] = None;
        }
        if self.scenes.iter().flatten().all(|m| m.dots.is_none()) {
            self.souls = None;
        }
        let taken = |j: usize| self.scenes[j].is_some() || self.making[j].is_some() || self.bad[j];
        self.claimed = std::sync::Arc::new((0..self.scenes.len()).map(|j| taken(j).into()).collect());
    }

    /// A phone's frost (FROST) where the screen's own picture can't be read (frost_screen, else), once the frame's all
    /// prepared — what's under the panels known (Under) —: the blurred copy made if it's owed, and a new one copied out to
    /// be read back (frost_out). Off: its buffers let go.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn frost(device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources, ppp: f32) {
        let Some(g) = res.get_mut::<Gfx>() else { return };
        if !g.frosting() {
            return;
        }
        if g.blur_owed {
            g.blur(enc);
        }
        let tone = g.tone;
        if let (true, Some(t)) = (SHEET.load(Relaxed) > 0, &g.t) {
            let (a, size) = (t.a.clone(), t.size);
            return Self::frost_screen(device, enc, res, &a, size, ppp, tone); // (Glass: its lights, from the backdrop alone)
        }
        let Some((a, size)) = g.t.as_ref().map(|t| (t.a.clone(), t.size.map(|v| (v / 4).max(1)))) else { return };
        g.send(device, enc, [(a.clone(), size), (a, [0; 2])], tone);
    }

    /// A phone's frost from the screen's own picture, once the frame's drawn on it (android.rs: SCREEN_READ) — all Rust
    /// draws behind Kotlin's screens: the backdrop as it's toned, the lyrics and their looks, the music video, Extreme
    /// lyrics (the user's word, 22 Dec: the frost "only working for the background but not for the lyrics") —: made a
    /// quarter of its size and softened by the computer's true Gaussian (soften: never blocky), copied out to be read back
    /// (frost_out) each frame it's drawn. `ppp`: the picture's own pixels a point; `tone`: the page's, where it isn't in it
    /// already (frost).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn frost_screen(device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources, screen: &wgpu::TextureView, size: [u32; 2], ppp: f32, tone: [f32; 4]) {
        let Some(g) = res.get_mut::<Gfx>() else { return };
        if !g.frosting() {
            return;
        }
        let from = g.group(device, screen, screen);
        g.fresh = true;
        let Some([rim, all, through]) = g.phone.get().filter(|_| SHEET.load(Relaxed) > 0).cloned() else {
            let small = size.map(|v| (v / 4).max(1));
            g.soften(device, enc, 0, small, &from, 0);
            let a = g.copies[0].1.clone();
            return g.send(device, enc, [(a.clone(), small), (a, [0; 2])], tone);
        };
        // (Glass (SHEET): the two pictures its panes there are painted with, their colours in them already (glass.wgsl): the
        // light at their sides, and their body's — Clear's what's behind, as good as clear —; a page alone: its body's alone)
        let points = size.map(|v| v as f32 / ppp);
        let [clear, soft, deep] = [0.5, 0.37, 0.25].map(|k| [0, 1].map(|i| ((points[i] * k).round() as u32).clamp(1, size[i])));
        g.soften(device, enc, 0, soft, &from, 0);
        g.deepen(device, enc, 0, soft);
        let see = SHEET.load(Relaxed) == 2;
        let body = if see { clear } else { deep };
        g.copy(device, 1, soft);
        g.copy(device, 2, body);
        if see {
            g.copy(device, 3, clear);
            pass(enc, &g.copies[3].1, &g.gauss[2], &from);
        }
        let by = |k: usize| g.group(device, &g.copies[k].1, &g.deep[0].1);
        pass(enc, &g.copies[1].1, &rim, &by(0));
        pass(enc, &g.copies[2].1, if see { &through } else { &all }, &by(if see { 3 } else { 0 }));
        let [a, b] = [1, 2].map(|k| g.copies[k].1.clone());
        g.send(device, enc, [(a, if FROST.load(Relaxed) == 2 { [0; 2] } else { soft }), (b, body)], tone);
    }

    // (a phone's frost wanted: else its buffers let go)
    fn frosting(&mut self) -> bool {
        let on = FROST.load(Relaxed) > 0;
        if !on {
            self.frost = None;
        }
        on
    }

    // (… each of `from`'s first so many pixels copied out, one after the other, to a buffer of its own, to be read back, when
    // it's new — and the page's tone to go over it)
    fn send(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, from: [(wgpu::TextureView, [u32; 2]); 2], tone: [f32; 4]) {
        let size = [from[0].1, from[1].1];
        if self.frost.as_ref().is_none_or(|f| f.size != size) {
            let all: u64 = size.iter().map(|s| (row(s[0]) * s[1]) as u64).sum();
            let slot = || (device.create_buffer(&wgpu::BufferDescriptor { label: Some("frost"), size: all, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false }), Default::default(), [0.; 4]);
            self.frost = Some(Frost { size, slots: vec![slot(), slot()], px: Vec::new() });
            self.fresh = true;
        }
        let Some(f) = self.frost.as_mut() else { return };
        // (both still on their way: this one at the next frame)
        let Some(s) = f.slots.iter_mut().find(|s| s.1.load(Relaxed) == 0).filter(|_| self.fresh) else { return };
        self.fresh = false;
        let mut at = 0;
        for (t, [w, h]) in from.iter().filter(|f| f.1[0] > 0) {
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo { texture: t.texture(), mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyBufferInfo { buffer: &s.0, layout: wgpu::TexelCopyBufferLayout { offset: at, bytes_per_row: Some(row(*w)), rows_per_image: Some(*h) } },
                wgpu::Extent3d { width: *w, height: *h, depth_or_array_layers: 1 },
            );
            at += (row(*w) * h) as u64;
        }
        s.1.store(1, Relaxed);
        s.2 = tone;
    }

    /// A phone's frost read back (frost), after the frame's handed over: each copy the card has finished given to `send`
    /// (their sizes, their pixels as RGBA, one after the other, the page's tone over them); true while one's still on its way,
    /// for a pass to come.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn frost_out(device: &wgpu::Device, res: &mut egui_wgpu::CallbackResources, send: impl Fn([[u32; 2]; 2], &mut Vec<u8>, [f32; 4])) -> bool { // (send may keep the pixels, leaving another picture's to be written over)
        let Some(Frost { size, slots, px }) = res.get_mut::<Gfx>().and_then(|g| g.frost.as_mut()) else { return false };
        for s in slots.iter() {
            if s.1.compare_exchange(1, 2, Relaxed, Relaxed).is_ok() {
                let st = s.1.clone();
                s.0.slice(..).map_async(wgpu::MapMode::Read, move |r| st.store(if r.is_ok() { 3 } else { 4 }, Relaxed));
            }
        }
        let _ = device.poll(wgpu::PollType::Poll);
        let mut owed = false;
        for s in slots.iter() {
            match s.1.load(Relaxed) {
                2 => owed = true,
                3 => {
                    let read = s.0.slice(..).get_mapped_range().map(|m| {
                        px.clear();
                        let mut at = 0;
                        for [w, h] in *size {
                            for _ in 0..h {
                                px.extend_from_slice(&m[at..at + w as usize * 4]);
                                at += row(w) as usize;
                            }
                        }
                    });
                    s.0.unmap();
                    s.1.store(0, Relaxed);
                    if read.is_ok() {
                        for c in px.chunks_exact_mut(4) {
                            c[3] = 255; // (whole: what's drawn over the backdrop may leave it less than opaque)
                        }
                        send(*size, px, s.2);
                    }
                }
                4 => s.1.store(0, Relaxed),
                _ => {}
            }
        }
        owed
    }

    /// The backdrop's picture as it's drawn (the folders' fronts show their own parts of it: tiles.rs).
    pub fn picture_now(&self) -> Option<&wgpu::TextureView> {
        self.t.as_ref().map(|t| &t.bg)
    }

    // (the backdrop's quarter-size copy, what's over it and under the panels drawn over that (Under), softened: what a
    // panel frosts)
    fn blur(&mut self, enc: &mut wgpu::CommandEncoder) {
        (self.blur_owed, self.stale) = (false, false);
        let Some(t) = &self.t else { return };
        pass(enc, &t.a, &self.down, &t.g_down);
        self.under_was = !self.under.is_empty();
        if self.under_was {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("under the panels"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.a, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for u in self.under.drain(..) {
                p.set_pipeline(&u.pipe);
                p.set_bind_group(0, &u.group, &[]);
                if let Some(v) = &u.verts {
                    p.set_vertex_buffer(0, v.slice(..));
                }
                p.draw(u.n, 0..1);
            }
        }
        // (a phone's: the computer's true Gaussian, never blocky — its frost where the screen can't be read: frost)
        let [h, v] = if cfg!(target_os = "android") { [&self.gauss[0], &self.gauss[1]] } else { [&self.blur_h, &self.blur_v] };
        pass(enc, &t.b, h, &t.g_h);
        pass(enc, &t.a, v, &t.g_v);
        self.fresh = true;
    }

    // (the panels' frost, once what's under a layer of them is drawn into the window's own picture (src: Frosting) — a
    // phone's, once the frame's on the screen (frost_screen) —: what `from` reads made `size` into copy `k` — that
    // layer's, kept till the frame's drawn — and softened by a true Gaussian; `i`: which halfway picture (1: deepen's))
    fn soften(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, k: usize, size: [u32; 2], from: &wgpu::BindGroup, i: usize) {
        self.copy(device, k, size);
        if self.half[i].as_ref().is_none_or(|c| c.0 != size) {
            self.half[i] = Some(self.sized(device, size));
        }
        if i == 0 && LENS.load(Relaxed) {
            std::mem::swap(&mut self.copies, &mut self.mid);
            self.copy(device, k, size);
            std::mem::swap(&mut self.copies, &mut self.mid);
        }
        let ([h, v, shrink], Some(half), c) = (&self.gauss, &self.half[i], &self.copies[k]) else { return };
        // (Glass sees it before it's softened too, for its edges: kept)
        let small = if i == 0 && LENS.load(Relaxed) { &self.mid[k] } else { c };
        pass(enc, &small.1, shrink, from);
        pass(enc, &half.1, h, &small.2);
        pass(enc, &c.1, v, &half.2);
    }

    // (a picture of that size, and what reads it; copy `k` made anew where it isn't of it)
    fn sized(&self, device: &wgpu::Device, size: [u32; 2]) -> ([u32; 2], wgpu::TextureView, wgpu::BindGroup) {
        let a = Self::texture(device, size[0], size[1]);
        (size, a.clone(), self.group(device, &a, &a))
    }
    fn copy(&mut self, device: &wgpu::Device, k: usize, size: [u32; 2]) {
        while self.copies.len() <= k || self.copies[k].0 != size {
            let c = self.sized(device, size);
            match self.copies.get_mut(k) {
                Some(x) => *x = c,
                None => self.copies.push(c),
            }
        }
    }

    // (… and that layer's soft copy made smaller and softened once more, 36 px of the window's in all: what's left of a
    // thing's light well behind a frosted pane, no edge of it seen — Glass's body, glass.wgsl's td)
    fn deepen(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, k: usize, size: [u32; 2]) {
        let from = self.copies[k].2.clone();
        std::mem::swap(&mut self.copies, &mut self.deep);
        self.soften(device, enc, k, size.map(|v| (v * 2 / 7).max(1)), &from, 1);
        std::mem::swap(&mut self.copies, &mut self.deep);
    }

    // (Glass's light behind layer `k` — none: the backdrop's alone —, soft and deep: glass.wgsl's fs_near and fs_far, once a
    // frame, so its panes read each once or twice)
    fn light(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, k: Option<usize>) {
        let (Some([_, near, far]), Some(t)) = (self.lens.get().cloned(), &self.t) else { return };
        let back = || (t.a.clone(), self.group(device, &t.a, &t.a));
        let (soft, deep, mid, size) = match k {
            Some(k) => (self.copies[k].1.clone(), self.deep[k].2.clone(), self.mid[k].1.clone(), self.copies[k].0),
            None => (back().0, back().1, back().0, t.size.map(|v| (v / 4).max(1))),
        };
        let from = self.group(device, &soft, &soft);
        let i = k.map_or(0, |k| k + 1);
        self.lights.resize_with(self.lights.len().max(i + 1), || None);
        self.seen.resize_with(self.seen.len().max(i + 1), || None);
        let l = self.lights[i].take().filter(|l| l.0 == size).unwrap_or_else(|| (size, [(); 2].map(|_| Self::texture_of(device, size[0], size[1], LIT))));
        pass(enc, &l.1[0], &near, &from);
        pass(enc, &l.1[1], &far, &deep);
        self.seen[i] = Some([self.group(device, &l.1[0], &soft), self.group(device, &l.1[1], &mid)]);
        self.lights[i] = Some(l);
    }
    // (what layer `k`'s panes read; none made: the backdrop's own)
    fn lit(&self, k: u32) -> Option<&[wgpu::BindGroup; 2]> {
        self.seen.get(k.checked_add(1)? as usize)?.as_ref()
    }

    // (a layer's frost made — or, the letters' atlas made anew, the frame before's kept: Frosting)
    fn softened(&mut self) {
        self.made += 1;
        self.stale |= std::mem::take(&mut self.blur_owed); // (made, with what's under: the old one isn't — blur)
        self.under.clear();
    }

    // (Glass's programs: begun once it's on, or could be picked — then a pick is glass at once —; a phone's own: frost_screen)
    fn lens_ready(&mut self, device: &wgpu::Device, pick: bool) {
        let (target, one, two) = (self.target, self.pl.clone(), self.layout.clone());
        let more = if crate::settings::phone_card() {
            self.phone.ready(device, SHEET.load(Relaxed) > 0, move |d, m| ["fs_rim", "fs_body", "fs_clear"].map(|fs| pipe(d, &one, m, "vs_full", fs, OFF, false)))
        } else {
            self.lens.ready(device, LENS_WANT.load(Relaxed) || pick, move |d, m| {
                let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("glass"), bind_group_layouts: &[Some(&two); 2], immediate_size: 0 });
                [pipe(d, &pl, m, "vs_lens", "fs_lens", target, true), pipe(d, &one, m, "vs_full", "fs_near", LIT, false), pipe(d, &one, m, "vs_full", "fs_far", LIT, false)]
            })
        };
        if more {
            self.ctx.request_repaint();
        }
        LENS_THERE.store(self.lens.get().is_some(), Relaxed);
    }

    // (the textures follow the window's size, the backdrop's its own)
    fn fit(&mut self, device: &wgpu::Device, size: [u32; 2], bsize: [u32; 2]) {
        if self.t.as_ref().is_some_and(|t| t.size == size && t.bsize == bsize) {
            return;
        }
        let mk = |w: u32, h: u32| Self::texture(device, w, h);
        let (bg, a, b) = (mk(bsize[0], bsize[1]), mk(size[0] / 4, size[1] / 4), mk(size[0] / 4, size[1] / 4));
        self.swap = None; // (a new size: nothing held to melt from)
        self.t = Some(self.targets(device, size, bsize, bg, a, b));
    }

    // (what a scene's program reads: the tile of numbers, the figures, the song's cover or its owner's picture, or nothing)
    // (before a scene drawn in characters is painted or drawn on the screen: its cells' pass — `reads` then gives its
    // own picture of them)
    fn cells_pass(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, i: usize, pic: bool, bres: [f32; 2]) {
        let mut cells = self.cells.take();
        if let Some(m) = self.scenes[i].as_ref() {
            Cells::draw(&mut cells, device, enc, m, bres, self.inputs(m, pic), |v| self.group(device, v, v));
        }
        self.cells = cells;
    }

    fn reads(&self, m: &Made, pic: bool) -> &wgpu::BindGroup {
        self.cells.as_ref().filter(|_| m.cells.is_some()).map_or_else(|| self.inputs(m, pic), |c| &c.group)
    }

    fn inputs(&self, m: &Made, pic: bool) -> &wgpu::BindGroup {
        let none = &self.t.as_ref().unwrap().g_bg;
        if m.grain { self.grain.as_ref().unwrap() } else if m.dots.is_some() { self.souls.as_ref().unwrap() } else if pic { self.pic.as_ref().map_or(none, |x| &x.1) } else { none }
    }

    fn targets(&self, device: &wgpu::Device, size: [u32; 2], bsize: [u32; 2], bg: wgpu::TextureView, a: wgpu::TextureView, b: wgpu::TextureView) -> Targets {
        let group = |x: &wgpu::TextureView, y: &wgpu::TextureView| self.group(device, x, y);
        // (each pass samples what the one before drew, never what it draws into)
        Targets { size, bsize, g_bg: group(&a, &b), g_down: group(&bg, &b), g_h: group(&a, &bg), g_v: group(&b, &bg), g_comp: group(&bg, &a), bg, a, b }
    }

    // a background changing: the backdrop's picture as it is now held (a change under way: as far as it has got), the new
    // scene to be drawn into a picture of its own, and the backdrop's own picture made anew to melt the two into — at the
    // new one's size (bsize: Soul and your pictures are drawn sharper; the held one is read whatever its size)
    fn begin_swap(&mut self, device: &wgpu::Device, bsize: [u32; 2]) {
        let Some(t) = self.t.take() else { return };
        let mk = || Self::texture(device, bsize[0], bsize[1]);
        let nw = self.swap.take().filter(|_| t.bsize == bsize).map_or_else(mk, |s| s.nw);
        let g = self.group_of(device, &self.mixg, &t.bg, &nw);
        self.t = Some(self.targets(device, t.size, bsize, mk(), t.a, t.b));
        self.swap = Some(Swap { nw, g, since: None, soft: false });
    }
}

fn clear<'a>(enc: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView, c: wgpu::Color) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(c), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn pass(enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, group: &wgpu::BindGroup) {
    let mut p = clear(enc, view, wgpu::Color::BLACK);
    p.set_pipeline(pipe);
    p.set_bind_group(0, group, &[]);
    p.draw(0..3, 0..1);
}

// (a scene, its points over it)
fn paint(enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, made: &Made, group: &wgpu::BindGroup) {
    let mut p = clear(enc, view, wgpu::Color::BLACK);
    p.set_bind_group(0, group, &[]);
    made.draw(&mut p);
}

// what every pass reads: its numbers, a sampler, two pictures
fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, // (a scene's points read where they start: vs_dots)
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    };
    let mut entries = vec![
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        },
        wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        tex(2),
        tex(3),
    ];
    if crate::settings::phone_card() {
        entries.push(tex(6)); // (a phone's noise reads its numbers from the tile: tiled)
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("gfx"), entries: &entries })
}

/// One background drawn small, off the screen, a frame at a time — the island's ground (island/scene.rs), on a thread of
/// its own: its own program, numbers, picture and copy, made once; the screen's not touched.
pub struct Small {
    pipe: Made,
    globals: wgpu::Buffer,
    group: wgpu::BindGroup,
    at: Option<(wgpu::Texture, wgpu::Buffer)>,
    cells: Option<Cells>,
    // (to make a cells' picture's group)
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    tile: Option<wgpu::TextureView>,
}

impl Small {
    /// Scene k's (None where the card can't make it).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, k: usize) -> Option<Self> {
        let layout = layout(device);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("small"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipe = build(device, &pl, k)?;
        let globals = device.create_buffer(&wgpu::BufferDescriptor { label: Some("small"), size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("small"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let blank = read(device, queue, &pipe);
        let tile = crate::settings::phone_card().then(|| grain(device, queue, false));
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&blank) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&blank) },
        ];
        entries.extend(tile.as_ref().map(|t| wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(t) }));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("small"), layout: &layout, entries: &entries });
        Some(Self { pipe, globals, group, at: None, cells: None, layout, sampler, tile })
    }

    // (a frame of it into `view`, with the numbers written: its cells' pass first, where it has one)
    fn frame(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, bres: [f32; 2]) {
        let Self { pipe, globals, group, cells, layout, sampler, tile, .. } = self;
        Cells::draw(cells, device, enc, pipe, bres, group, |v| {
            let mut entries = vec![
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(v) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(v) },
            ];
            entries.extend(tile.as_ref().map(|t| wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(t) }));
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("small"), layout, entries: &entries })
        });
        paint(enc, view, pipe, cells.as_ref().map_or(group, |c| &c.group));
    }

    /// A frame with g's numbers, at its size (g.res), read back as RGBA rows — waited for: on a thread of its own. Its
    /// picture and copy made again only when the size changes.
    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, g: Globals) -> Option<Vec<u8>> {
        let [w, h] = [g.res[0] as u32, g.res[1] as u32];
        let size = wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 };
        let row = (size.width * 4).div_ceil(256) * 256; // (a copy's rows: whole 256 bytes each)
        if self.at.as_ref().is_none_or(|(t, _)| t.size() != size) {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
            let tex = device.create_texture(&wgpu::TextureDescriptor { label: Some("small"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: OFF, usage, view_formats: &[] });
            let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("small"), size: (row * size.height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            self.at = Some((tex, buf));
        }
        let (tex, buf) = self.at.clone()?;
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&Globals { since: g.time, ..g }));
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("small") });
        self.frame(device, &mut enc, &tex.create_view(&wgpu::TextureViewDescriptor::default()), g.bres);
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(size.height) };
        enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout }, size);
        queue.submit([enc.finish()]);
        // (looked at every millisecond, never waited on: a wait holds the device, and the screen's own frames with it,
        // till the card is done)
        let (tx, rx) = std::sync::mpsc::channel();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r.is_ok());
        });
        loop {
            let _ = device.poll(wgpu::PollType::Poll);
            match rx.try_recv() {
                Ok(true) => break,
                Err(std::sync::mpsc::TryRecvError::Empty) => std::thread::sleep(std::time::Duration::from_millis(1)),
                _ => return None,
            }
        }
        let out = {
            let data = buf.slice(..).get_mapped_range().ok()?;
            (0..size.height as usize).flat_map(|y| data[y * row as usize..][..size.width as usize * 4].iter().copied()).collect()
        };
        buf.unmap();
        Some(out)
    }
}

/// What the backdrop is this frame: its scene (a place in SCENES), its numbers, the share of the window's pixels it's
/// drawn at (the quality's), and whether to draw it afresh (false: the last one stays — a still one, or nothing moved).
pub struct Backdrop {
    pub scene: usize,
    pub globals: Globals,
    pub res: f32,
    pub max_px: f32,
    /// A phone's page with nothing else of this side's over it: the scene drawn straight on the screen, where it's drawn
    /// at the screen's own pixels.
    pub direct: bool,
    pub draw: bool,
    /// The Visualiser in the backdrop's place: its look and the music's bands (bass first).
    pub vis: Option<(usize, [u8; BANDS])>,
    /// A scene's own picture, when it has one (the Cover background's: which cover it is — its pixels the card's own soft
    /// copy, `soft`, where there's a card).
    pub pic: Option<std::sync::Arc<Pic>>,
    /// The Cover background's cover itself, sharp: the card's own copy of it (egui's), read as the scene's second picture.
    pub sharp: Option<wgpu::Texture>,
    /// The Cover background's soft one behind it: the card's copy of the cover nearest 96 across, read as its first.
    pub soft: Option<wgpu::Texture>,
    /// A place to pick a background or a theme is open (Settings, the mood menu): every scene's program made ahead.
    pub pick: bool,
    /// The scene's own picture still being made (Blocks' world: themes/blocks.rs): it isn't drawn till it's there — as
    /// with a program not made yet, the one before goes on meanwhile, or at the start the plain colour.
    pub wait: bool,
}

/// A small picture for a scene to read: `id` says which (a new one is sent to the graphics card, the same one isn't).
pub struct Pic {
    pub id: u64,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// A layer of a frame: the first has the backdrop and is added to the painter before anything else; a later one (a panel
/// open over the screen) only its panes, drawn over what egui drew before it.
pub struct Layer {
    pub backdrop: Option<Backdrop>,
    pub panes: Vec<Pane>,
    at: AtomicU32,
    copy: AtomicU32, // (the panels' frost its panes read: the last made before it — Frosting; none, the backdrop's own blur)
}

impl Layer {
    pub fn new(backdrop: Option<Backdrop>, panes: Vec<Pane>) -> Self {
        if backdrop.as_ref().is_some_and(|b| b.draw) {
            crate::perf::moved(); // (the card's clock read for this frame: perf.rs, the Background quality's own pick)
        }
        crate::layout::panes(|| panes.iter().filter(|p| p.prm[3] == 2. && p.tint[3] >= 0.6 && p.prm[1] < 4.).map(|p| p.rect).collect()); // (the tests' layout sweep: what a panel covers — layout.rs)
        Self { backdrop, panes, at: AtomicU32::new(0), copy: AtomicU32::new(u32::MAX) }
    }
    pub fn callback(self, rect: egui::Rect) -> egui::PaintCallback {
        // (a layer that opens or closes draws its panes into its picture too, shaped as they are from its first frame — what
        // they cover and their corners: smooth.rs)
        let r = self.panes.iter().map(|p| egui::Rect::from_min_size(egui::pos2(p.rect[0], p.rect[1]), egui::vec2(p.rect[2], p.rect[3]))).reduce(egui::Rect::union);
        let rad = self.panes.iter().max_by(|a, b| (a.rect[2] * a.rect[3]).total_cmp(&(b.rect[2] * b.rect[3]))).map(|p| p.prm[0]); // (the biggest's)
        let panes = r.zip(rad).filter(|_| self.backdrop.is_none() && self.panes.iter().any(|p| p.prm[1] < 4.)).map(|(r, rad)| ([r.min.x, r.min.y, r.width(), r.height()], rad));
        // (what it draws as a number — the same picture, the same number: Windows' own frame draws nothing again while
        // nothing changes, frame.rs. None for a backdrop drawn afresh — it moves, or its colours do —, the Visualiser, and once
        // for what's to be let go: let_go)
        let look = self.backdrop.as_ref().is_none_or(|b| !b.draw && b.vis.is_none() && !picked_long_ago()).then(|| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            bytemuck::cast_slice::<Pane, u8>(&self.panes).hash(&mut h);
            if let Some(b) = &self.backdrop {
                (b.scene, b.res.to_bits(), b.max_px.to_bits(), b.pic.as_ref().map(|p| p.id), bytemuck::bytes_of(&b.globals)).hash(&mut h);
            }
            h.finish()
        });
        crate::smooth::callback_panes(rect, panes, look, self)
    }
}

impl egui_wgpu::CallbackTrait for Layer {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, sd: &egui_wgpu::ScreenDescriptor, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        if self.backdrop.is_some() {
            crate::perf::begin(enc, res); // (the tests' frame costs: the card's first stamp — perf.rs)
        }
        let Some(gfx) = res.get_mut::<Gfx>() else { return Vec::new() };
        if let Some(b) = &self.backdrop {
            gfx.used = 0;
            gfx.under.clear(); // (this frame's come after it: Under)
            gfx.last_made = std::mem::take(&mut gfx.made); // (the panels' frost: this frame's copies come after it — Frosting)
            let lit = std::mem::take(&mut gfx.back_lit);
            if !std::mem::take(&mut gfx.src_used) {
                gfx.src = None; // (nothing frosted last frame: the window's own picture let go till something is)
                if !lit {
                    gfx.seen.clear();
                    gfx.lights.clear();
                }
            }
            if !LENS.load(Relaxed) {
                gfx.seen.clear(); // (the theme's card alone is glass then, over the backdrop; the rest of what Glass keeps let go)
                gfx.lights.truncate(1);
                gfx.mid.clear();
                if SHEET.load(Relaxed) == 0 {
                    gfx.deep.clear();
                    gfx.half[1] = None;
                }
            }
            gfx.lens_ready(device, b.pick);
            if std::mem::take(&mut gfx.under_was) {
                gfx.blur_owed = true; // (what was over the backdrop may be gone: frosted again, without it)
            }
            if let Some(k) = gfx.fell.filter(|k| *k != b.scene || !crate::crash::FELL.load(Relaxed)) {
                gfx.fell = None; // (one picked, the same or another: the one it fell over on may be tried again)
                gfx.bad[k] = false;
                gfx.claimed[k].store(false, Relaxed);
            }
            if gfx.fell.is_none() {
                crate::crash::trial(b.scene, gfx.last == Some(b.scene) && !gfx.owed, || name(b.scene));
            }
            if let (true, Some(t)) = (std::mem::take(&mut gfx.tile_owed), &gfx.tile) {
                grain_fill(queue, &t.0, false);
            }
            // (never on a phone: 40 programs made while Settings is open held its screens up, and stayed in its memory. The
            // one picked is made then, the background before it showing till it's there)
            if b.pick && !cfg!(target_os = "android") {
                gfx.warm_all(device); // (a pick then melts in on its next frame: f5a5937)
            }
            if b.pick {
                *PICKED.lock().unwrap() = Some(std::time::Instant::now());
            } else if picked_long_ago() && gfx.last == Some(b.scene) && gfx.swap.is_none() && !gfx.owed && (gfx.scene(device, b.scene, false).is_some() || gfx.bad[b.scene] && gfx.bad[0]) {
                *PICKED.lock().unwrap() = None;
                gfx.let_go(b.scene);
            }
            HELD.store(gfx.scenes.iter().flatten().count() as u32, Relaxed);
            let [w, h] = sd.size_in_pixels;
            // (the quality's share of the window, no more pixels than its cap — but a background never fewer than the window's
            // own: a smaller copy stretched over it was blurred on a big, sharp or scaled screen, and at Balanced and Low —
            // the app's own pick on most laptops. The lower steps keep their other savings)
            let k = (b.res * (b.max_px / (w as f32 * h as f32 * b.res * b.res).max(1.)).sqrt().min(1.)).min(2.);
            let k = if b.vis.is_none() && gfx.screen.is_none() { k.max(1.) } else { k };
            let bsize = [((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1)];
            // (a new background in the same window: the picture as it is held, to melt into the new one — not at the start,
            // nor at a new window size: nothing to melt from. Its own size (Soul's) melts too: before, a cut and a wait)
            let mut changed = gfx.last.is_some_and(|l| l != b.scene);
            let same = b.vis.is_none() && gfx.t.as_ref().is_some_and(|t| t.size == [w, h]);
            // (one picked before its program is made — before it's made ahead, or with no place to pick open: the one before goes on
            // alive till it is, then melts into it; never a still picture meanwhile. Not from a picture's own scene, Cover's
            // or yours: the picture is the new one's)
            let mut now = b.scene;
            if let Some(l) = gfx.last.filter(|l| changed && same && b.pic.is_none() && ![scene("Cover"), scene("Pictures"), scene(crate::wall::NAME)].contains(&Some(*l))) {
                if b.wait || gfx.scene(device, b.scene, false).is_none() {
                    (now, changed) = (l, false);
                    gfx.ctx.request_repaint();
                }
            }
            // (the start's, made at last: it melts in over the plain colour)
            if gfx.late && same && !changed && !b.wait && gfx.scene(device, now, false).is_some() {
                gfx.late = false;
                gfx.begin_swap(device, bsize);
            }
            // (the next song's cover on the Cover background: crossfaded, as a change of background melts)
            let pid = b.pic.as_ref().map(|p| p.id);
            let mut song = !changed && b.scene == scene("Cover").unwrap_or(usize::MAX) && gfx.last == Some(b.scene) && gfx.pid != pid && pid.is_some();
            // (a phone's, till now drawn straight on the screen: this once into its own picture, just as it was, for the new
            // one to melt from at the next frame)
            let was = gfx.direct.take();
            DREW.store(0, Relaxed);
            let held = was.filter(|_| same && (changed || song));
            if let (Some(_), Some(l)) = (held, gfx.last) {
                (now, changed, song) = (l, false, false);
                gfx.ctx.request_repaint();
            } else {
                gfx.pid = pid;
            }
            if (changed || song) && same {
                gfx.begin_swap(device, bsize);
                if let Some(s) = gfx.swap.as_mut() {
                    s.soft = song;
                }
            }
            let fresh = gfx.t.as_ref().is_none_or(|t| t.size != [w, h] || t.bsize != bsize);
            gfx.fit(device, [w, h], bsize);
            let mut gl = if held.is_some() { gfx.kept } else { b.globals };
            if gfx.last != Some(now) {
                gfx.came = gl.time;
            }
            gl.since = (gl.time - gfx.came).max(0.);
            gl.res = [w as f32, h as f32];
            gl.bres = [bsize[0] as f32, bsize[1] as f32];
            // (a phone's frost come on: its blurred copy made at once, whatever was made before)
            let frost = FROST.load(Relaxed) > 0;
            if frost && !gfx.frost_was {
                gfx.blur_owed = true;
            }
            // (the page's tone changed under a still backdrop — home to a song, a page opening under a sheet —: the same
            // blurred copy sent again, under the new tone)
            let tone = [gl.c0[0], gl.c0[1], gl.c0[2], gl.end[1]];
            if frost && tone != gfx.tone {
                gfx.fresh = true;
            }
            (gfx.frost_was, gfx.tone) = (frost, tone);
            // (owed — a scene not made in time — is taken every frame: left over while the backdrop is drawn every frame,
            // its blurred copy was never made again, and the panels frosted the scene before it)
            let owed = std::mem::take(&mut gfx.owed);
            let redo = b.draw || fresh || owed || changed || gfx.swap.is_some() || was.is_some(); // (straight on the screen: nothing of it kept, so each time)
            let straight = b.direct && gfx.straight && b.vis.is_none() && bsize == [w, h] && held.is_none() && gfx.swap.is_none() && !(frost && !SCREEN_READ.load(Relaxed)); // (frosted from the backdrop: its own picture, for the blurred copy — frost)
            queue.write_buffer(&gfx.globals, 0, bytemuck::bytes_of(&gl));
            if redo {
                if b.vis.is_some() {
                    gfx.swap = None; // (under the Visualiser a background's change isn't seen: none to melt)
                    gfx.last = Some(b.scene);
                }
                if let Some((look, bands)) = &b.vis {
                    // this frame over the last, the look's own way, into the other picture; then its glow, as the backdrop
                    gfx.vis(device, *look, bsize);
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &gfx.spec, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                        bands,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(BANDS as u32), rows_per_image: Some(1) },
                        wgpu::Extent3d { width: BANDS as u32, height: 1, depth_or_array_layers: 1 },
                    );
                    let (looks, vc, _) = gfx.looks.as_ref().unwrap();
                    let f = gfx.feed.as_mut().unwrap();
                    let was = f.at;
                    f.at ^= 1;
                    pass(enc, &f.v[f.at], looks[*look].as_ref().unwrap(), &f.g[was]);
                    pass(enc, &gfx.t.as_ref().unwrap().bg, vc, &f.g[f.at]);
                } else {
                    gfx.feed = None; // (the Visualiser begins again from black the next time)
                    if let Some(p) = b.pic.as_ref().filter(|p| held.is_none() && gfx.pic.as_ref().is_none_or(|x| x.0 != p.id)) {
                        gfx.pic = Some((p.id, gfx.picture(device, queue, p, b.soft.as_ref(), b.sharp.as_ref())));
                        crate::wall::SENT.store(p.id, std::sync::atomic::Ordering::Relaxed); // (Song Wall lets its own copy go)
                    }
                    gfx.last = Some(now);
                    let first = fresh && gfx.swap.is_none();
                    let i = if b.wait && now == b.scene { None } else if first { gfx.soon(device, now) } else { gfx.ready(device, now, false) };
                    if let Some(i) = i.filter(|&i| gfx.figured(device, queue, i)) {
                        gfx.late = false;
                        let pic = held.map_or(b.pic.is_some(), |d| d.1);
                        gfx.cells_pass(device, enc, i, pic, gl.bres);
                        let m = gfx.scenes[i].as_ref().unwrap();
                        let to = gfx.swap.as_ref().map_or(&gfx.t.as_ref().unwrap().bg, |s| &s.nw);
                        for _ in straight as u32..crate::perf::heavy() * TIMES.load(Relaxed) {
                            paint(enc, to, m, gfx.reads(m, pic));
                        }
                        if straight {
                            (gfx.direct, gfx.kept) = (Some((i, pic)), gl); // (in the screen's own pass: paint, below)
                            DREW.store(i as u32 + 1, Relaxed);
                            queue.write_buffer(&gfx.globals, 0, bytemuck::bytes_of(&Globals { end: [1., gl.end[1], gl.end[2]], ..gl }));
                        }
                        gfx.warm_vis(device); // (the Visualiser's programs, begun now the start's own is made)
                        if let Some(s) = gfx.swap.as_mut() {
                            s.since.get_or_insert_with(std::time::Instant::now); // (its clock from the new one's first frame)
                        }
                    } else if !(gfx.bad[now] && gfx.bad[0]) {
                        // (not made yet: the last picture stays, and the next frames look again — not when neither it nor
                        // Smoke can be made: then none)
                        gfx.owed = true;
                        gfx.ctx.request_repaint();
                        if first {
                            let [r, g, b, _] = gl.c0.map(f64::from);
                            clear(enc, &gfx.t.as_ref().unwrap().bg, wgpu::Color { r, g, b, a: 1. });
                            gfx.late = true;
                        }
                    }
                    if let Some(s) = &gfx.swap {
                        // the two melted together (held as it was till the new one's first frame), less motion: faded
                        let k = s.since.map_or(0., |at| at.elapsed().as_secs_f32() / if s.soft { COVER_SWAP } else { SWAP }).min(1.);
                        queue.write_buffer(&gfx.mixg, 0, bytemuck::bytes_of(&Globals { drift: k, calm: if s.soft { 1. } else { gl.calm }, ..gl }));
                        pass(enc, &gfx.t.as_ref().unwrap().bg, &gfx.mix, &s.g);
                        if k >= 1. {
                            gfx.swap = None; // (the last frame was the new one alone: from the next, drawn straight in)
                        }
                        gfx.ctx.request_repaint();
                    }
                    crate::race::paint(enc, &gfx.t.as_ref().unwrap().bg); // (Redline's race over it, faded in — race.rs)
                }
                if !gfx.owed || gfx.late {
                    gfx.blur_owed = true; // (made for the first panel to frost, once what's under it is drawn too: Under)
                }
            }
            COMING.store(now != b.scene || gfx.owed || gfx.swap.is_some() || gfx.phone.coming.is_some(), Relaxed);
        }
        let n = self.panes.len().min(MAX_PANES - gfx.used as usize);
        self.at.store(gfx.used, Relaxed);
        self.copy.store(gfx.made.checked_sub(1).map_or(u32::MAX, |k| k as u32), Relaxed);
        if n > 0 && gfx.blur_owed {
            gfx.blur(enc); // (only for a panel to frost, the first of the frame: then what's under it is known — Under)
        }
        if n > 0 && self.panes[0].prm[1] >= 3. && gfx.lit(self.copy.load(Relaxed)).is_none() && !std::mem::replace(&mut gfx.back_lit, true) {
            if gfx.stale {
                gfx.blur(enc);
            }
            gfx.light(device, enc, None); // (glass over no panel, or the theme's card: over the backdrop's own light)
        }
        if n > 0 {
            queue.write_buffer(&gfx.panes, gfx.used as u64 * std::mem::size_of::<Pane>() as u64, bytemuck::cast_slice(&self.panes[..n]));
            gfx.used += n as u32;
        }
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        let Some(gfx) = res.get::<Gfx>() else { return };
        let Some(t) = gfx.t.as_ref() else { return };
        rp.set_bind_group(0, &t.g_comp, &[]);
        if let Some(b) = &self.backdrop {
            if let Some((m, pic)) = gfx.direct.and_then(|(i, pic)| gfx.scenes[i].as_ref().zip(Some(pic))) {
                if !crate::intro::covers() { // (the start's film all over it: made ready under it, not drawn where nobody sees it)
                    rp.set_bind_group(0, gfx.reads(m, pic), &[]);
                    m.draw(rp);
                }
            } else {
                rp.set_pipeline(if let Some(s) = &gfx.screen { s } else if b.globals.grain > 0. { &gfx.blit } else { gfx.still.as_ref().unwrap_or(&gfx.plain) });
                rp.draw(0..3, 0..1);
            }
            rp.set_bind_group(0, &t.g_comp, &[]);
        }
        let at = self.at.load(Relaxed);
        let n = (self.panes.len() as u32).min(MAX_PANES as u32 - at);
        if n > 0 {
            let k = self.copy.load(Relaxed) as usize;
            let of = self.panes[0].prm[1]; // (3 and over: Glass's — glass.wgsl; 4 and 5, a button's and a dome, drawn by it alone)
            match gfx.lens.get().filter(|_| of >= 3.) {
                Some([lens, ..]) => {
                    let Some(seen) = gfx.lit(k as u32).or_else(|| gfx.seen.first()?.as_ref()) else { return };
                    rp.set_bind_group(0, &seen[0], &[]);
                    rp.set_bind_group(1, &seen[1], &[]);
                    rp.set_pipeline(lens);
                }
                None if (4. ..6.).contains(&of) => return,
                None => {
                    rp.set_bind_group(0, gfx.copies.get(k).map_or(&t.g_comp, |c| &c.2), &[]);
                    rp.set_pipeline(&gfx.glass);
                }
            }
            rp.set_vertex_buffer(0, gfx.panes.slice(..));
            rp.draw(0..6, at..at + n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    // (what's shipped is byte for byte what naga and the compiler make from the app's own source now, for every program; and,
    // with NF_KEPT = a profile's "programs" folder written by an earlier build, what that build compiled and kept)
    #[cfg(windows)]
    #[test]
    fn shipped_is_what_is_made() {
        use crate::programs;
        let kept_dir = std::env::var_os("NF_KEPT").map(std::path::PathBuf::from);
        let (mut all, mut old) = (0, 0);
        let mut check = |name: &str, src: &str, entries: &[(&str, bool, &str)]| {
            let (m, info) = programs::parse(src).unwrap();
            for &(entry, vertex, with) in entries {
                let (h, real, target) = programs::hlsl(&m, &info, &programs::options(false), entry, vertex, with).unwrap();
                let ours = super::kept::shipped(src, entry).unwrap_or_else(|| panic!("{name}-{entry}: not shipped"));
                assert!(programs::fxc(&h, &real, target).unwrap() == ours, "{name}-{entry}: other bytes");
                all += 1;
                if let Some(b) = kept_dir.as_ref().and_then(|d| std::fs::read(d.join(format!("{name}-{entry}.bin"))).ok()) {
                    assert!(b[8..] == *ours, "{name}-{entry}: not the earlier build's bytes");
                    old += 1;
                }
            }
        };
        for k in 0..SCENES.len() + more().count() {
            let (name, src) = source(k);
            check(name, &src, &programs::entries(asks(&src).0.is_some(), src.contains("fn fs_cells(")));
        }
        let vis: Vec<String> = (0..LOOKS).map(|k| format!("fs_v{k}")).collect();
        let entries: Vec<_> = [("vs_full", true, "fs_vc"), ("fs_vc", false, "")].into_iter().chain(vis.iter().map(|f| (f.as_str(), false, ""))).collect();
        check("vis", &format!("{HEAD}{VIS}"), &entries);
        println!("shipped: {all} programs checked, {old} against the earlier build's");
    }

    // (the Visualiser's looks drawn from the shipped code and from their WGSL, as wgpu makes it: the same pixels)
    #[cfg(windows)]
    #[test]
    fn shipped_visualiser_draws_the_same() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else { return };
        let required_features = adapter.features() & wgpu::Features::PASSTHROUGH_SHADERS;
        assert!(!required_features.is_empty());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features, ..Default::default() })).unwrap();
        let layout = layout(&device);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let (w, h) = (640u32, 360u32);
        let g = Globals { res: [640., 360.], bres: [640., 360.], c0: [0.05, 0.04, 0.08, 1.], c1: [0.9, 0.35, 0.2, 1.], c2: [0.3, 0.5, 1., 1.], f: [1.; 4], ink: [0.95; 4], time: 37.25, kick: 0.4, bass: 0.35, mid: 0.3, high: 0.2, dither: 1. / 255., oct: 7., qf: 3., ppp: 1., vstep: 1., vgo: 1., win: 1., ..Default::default() };
        let globals = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        queue.write_buffer(&globals, 0, bytemuck::bytes_of(&g));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        // (what they read: the tile of numbers, as both pictures — something in every place)
        let read = grain(&device, &queue, false);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&read) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&read) },
        ] });
        let row = (w * 4).div_ceil(256) * 256;
        let draw = |p: &wgpu::RenderPipeline| {
            let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
            let tex = device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: OFF, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
            let buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            let mut enc = device.create_command_encoder(&Default::default());
            pass(&mut enc, &tex.create_view(&Default::default()), p, &group);
            enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, size);
            queue.submit([enc.finish()]);
            buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let px = buf.slice(..).get_mapped_range().unwrap().to_vec();
            px
        };
        let src = format!("{HEAD}{VIS}");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(src.as_str().into()) });
        for fs in (0..LOOKS).map(|k| format!("fs_v{k}")).chain(["fs_vc".into()]) {
            assert!(super::kept::vis(&device, &src, &fs).is_some(), "{fs}: not shipped");
            let (a, b) = (draw(&vis_pipe(&device, &pl, &mut None, &fs)), draw(&pipe(&device, &pl, &module, "vs_full", &fs, OFF, false)));
            assert!(a.iter().any(|&v| v != 0), "{fs}: nothing drawn");
            assert_eq!(a.iter().zip(&b).filter(|(a, b)| a != b).count(), 0, "{fs}: other pixels");
        }
    }

    // (a scene that isn't sound WGSL would stop the app the moment it's first shown: found here instead, by name)
    #[test]
    fn every_scene_and_look_is_sound() {
        let sound = |name: &str, src: &str| {
            let m = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        };
        let n = SCENES.len() + more().count();
        for k in 0..n {
            let (name, src) = source(k);
            sound(name, &src);
            let one = one_table(&src);
            assert!(!one.contains("\nconst PIC = array<"), "{name}: its table, once");
            assert!(name != "Tide" || one.contains("\nvar<private> PIC: array<u32, 176> = array<u32, 176>(\n"));
            sound(name, &one);
            assert_eq!(scene(name), Some(k), "{name}: no name twice");
            let (points, grain) = asks(&src);
            assert_eq!(points.is_some(), src.contains("fn vs_dots("), "{name}: points, and how many");
            assert!(!(grain && src.contains("textureLoad(ta")), "{name}: the tile of numbers, or the figures: one picture only");
        }
        assert!(n > SCENES.len(), "scenes.wgsl's backgrounds are found");
        // (Soul's points: as many as are drawn, and its figures where it reads them — a body's middle inside its outline,
        // the first point near the middle of its bones)
        let src = source(scene("Soul").unwrap()).1;
        assert!(src.contains("const DOTS = 8192u;") && asks(&src) == (Some(5 * 8192), false));
        let i = image::load_from_memory(include_bytes!("../assets/souls.png")).unwrap().to_luma8();
        assert_eq!(i.dimensions(), (2048, 3856));
        assert!(i.get_pixel(160, 100)[0] < 100 && i.get_pixel(4, 4)[0] > 250);
        assert!([0, 2].iter().all(|&x| (i.get_pixel(x, 1440)[0] as i32 - 128).abs() < 12));
        sound("the Visualiser", &format!("{HEAD}{VIS}"));
        sound("the panes", &format!("{HEAD}{POST}")); // (made as the app starts: a fault there would stop it)
        sound("Glass", &glass_now());
        sound("a phone's", &(tiled(HEAD) + PHONE));
        assert!(TAIL.contains("return vec4f(col, 1.);"), "where a phone's ends: source");
    }

    // (by hand only — NETHERFLOW_PHONE=2.625 cargo test -- --ignored small_is_as_good: a phone's backdrop worked out at so
    // many pixels a point and stretched over NF_W x NF_H (1080 x 2400), against the same drawn at the screen's own, on the
    // card NF_ADAPTER names, both seen as an eye sees them at a phone's distance (its pixels two by two: 40 to a degree;
    // NF_NEAR=1 each on its own): how near (dB: over 40 no eye tells them apart), the most unlike place (a dozen of the
    // screen's pixels a side: its mean difference, of 255), what each costs — the numbers settings.rs's phone_px stands
    // on. NF_OUT: the pictures)
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn small_is_as_good() {
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
        assert!(crate::settings::phone_card(), "NETHERFLOW_PHONE sets a phone's rules");
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let want = env("NF_ADAPTER", "").to_lowercase(); // (a part of a card's name; none: a separate card)
        let all = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12));
        let adapter = all.iter().find(|a| if want.is_empty() { a.get_info().device_type == wgpu::DeviceType::DiscreteGpu } else { a.get_info().name.to_lowercase().contains(&want) }).or(all.first()).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let (w, h): (u32, u32) = (env("NF_W", "1080").parse().unwrap(), env("NF_H", "2400").parse().unwrap());
        let (only, reps) = (std::env::var("NF_ONLY").ok(), env("NF_REPS", "4").parse::<u32>().unwrap());
        let near = std::env::var_os("NF_NEAR").is_some();
        let steps: Vec<f32> = env("NF_PX", "0.6 0.9 1.25 1.5 2").split(' ').map(|v| v.parse().unwrap()).collect();
        println!("adapter {:?} | {w} x {h}", adapter.get_info().name);
        let g = |time: f32, w: u32, h: u32, ppp: f32| Globals {
            res: [w as f32, h as f32], bres: [w as f32, h as f32], c0: [0.05, 0.04, 0.08, 1.], c1: [0.9, 0.35, 0.2, 1.], c2: [0.3, 0.5, 1., 1.], f: [1.; 4], ink: [0.95, 0.95, 0.95, 1.],
            time, kick: 0.2, bass: 0.2, mid: 0.2, high: 0.1, dither: 0.006, oct: 6., qf: 2., ppp, drift: 0.3, vstep: 1., vgo: 1., win: 1., ..Default::default()
        };
        for k in 0..SCENES.len() + more().count() {
            let name = source(k).0;
            if only.as_ref().is_some_and(|o| !o.split('|').any(|n| n == name)) {
                continue;
            }
            let Some(mut s) = Small::new(&device, &queue, k) else { continue };
            let now = env("NF_T", "37.25").parse::<f32>().unwrap();
            let mut at = |px: f32| {
                let (sw, sh) = ((w as f32 * px / 2.625).round() as u32, (h as f32 * px / 2.625).round() as u32);
                let g = Globals { since: now, ..g(now, sw, sh, px) };
                let pic = s.draw(&device, &queue, g).unwrap();
                let tex = Gfx::texture(&device, sw, sh);
                let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
                for _ in 0..reps {
                    super::paint(&mut enc, &tex, &s.pipe, &s.group);
                }
                let at = std::time::Instant::now();
                queue.submit([enc.finish()]);
                device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                let ms = at.elapsed().as_secs_f32() * 1000. / reps as f32;
                let pic = image::RgbaImage::from_raw(sw, sh, pic).unwrap();
                let up = if sw == w { pic } else { image::imageops::resize(&pic, w, h, image::imageops::FilterType::Triangle) };
                (if near { up } else { image::imageops::thumbnail(&up, w / 2, h / 2) }, ms)
            };
            let (whole, ms) = at(2.625);
            let mut line = format!("{name:<14} {ms:6.2} ms");
            for &px in &steps {
                let (up, ms) = at(px);
                let (mut sq, mut worst) = (0f64, 0f64);
                let (w, h, n) = (up.width(), up.height(), if near { 12 } else { 6 });
                for by in 0..h / n {
                    for bx in 0..w / n {
                        let mut sum = [0f64; 3];
                        for (x, y) in (0..n * n).map(|i| (bx * n + i % n, by * n + i / n)) {
                            let (a, b) = (up.get_pixel(x, y), whole.get_pixel(x, y));
                            for c in 0..3 {
                                let d = a[c] as f64 - b[c] as f64;
                                sq += d * d;
                                sum[c] += d.abs();
                            }
                        }
                        worst = sum.iter().fold(worst, |m, s| m.max(s / (n * n) as f64));
                    }
                }
                let db = 10. * (255f64 * 255. / (sq / ((w / n * n) as f64 * (h / n * n) as f64 * 3.)).max(1e-9)).log10();
                line += &format!(" | {px} {db:4.1} dB {worst:4.1} {ms:5.2}");
                if let Ok(d) = std::env::var("NF_OUT") {
                    std::fs::create_dir_all(&d).unwrap();
                    up.save(std::path::Path::new(&d).join(format!("{name}-{px}.png"))).unwrap();
                    whole.save(std::path::Path::new(&d).join(format!("{name}-whole.png"))).unwrap();
                }
            }
            println!("{line}");
        }
    }

    // (by hand only — cargo test -- --ignored bench: every background drawn off the screen at a pinned moment, what a frame
    // of it costs (NF_W x NF_H, default 3840 x 2160: Extreme's at 1920 x 1080; NF_WARP=1 the processor's drawing, WARP),
    // and its picture at 1920 x 1080 written to NF_OUT/<k>.raw — or, where one is there already, compared with it pixel
    // for pixel: the largest difference in any channel. NETHERFLOW_WGSL draws a changed program without a build)
    #[cfg(windows)] // (pollster, its wait for the card, is Windows' frame's alone)
    #[test]
    #[ignore]
    fn bench() {
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
        let warp = std::env::var_os("NF_WARP").is_some();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: warp, compatible_surface: None, apply_limit_buckets: false })).unwrap();
        let adapter = std::env::var("NF_ADAPTER").ok().and_then(|want| pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12)).into_iter().find(|a| a.get_info().name.to_lowercase().contains(&want))).unwrap_or(adapter);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let (w, h): (u32, u32) = (env("NF_W", "3840").parse().unwrap(), env("NF_H", "2160").parse().unwrap());
        let out = std::path::PathBuf::from(env("NF_OUT", "bench"));
        std::fs::create_dir_all(&out).unwrap();
        let only = std::env::var("NF_ONLY").ok();
        let reps: u32 = env("NF_REPS", if warp { "1" } else { "20" }).parse().unwrap();
        let g = |w: u32, h: u32| Globals {
            res: [w as f32, h as f32],
            bres: [w as f32, h as f32],
            c0: [0.05, 0.04, 0.08, 1.],
            c1: [0.9, 0.35, 0.2, 1.],
            c2: [0.3, 0.5, 1., 1.],
            f: [1., 1., 1., 1.],
            ink: [0.95, 0.95, 0.95, 1.],
            time: env("NF_T", "37.25").parse().unwrap(),
            kick: 0.4,
            bass: 0.35,
            mid: 0.3,
            high: 0.2,
            dither: 1. / 255.,
            oct: env("NF_OCT", "7").parse().unwrap(),
            qf: env("NF_QF", "3").parse().unwrap(),
            ppp: env("NF_PPP", "1").parse().unwrap(),
            end: [env("NF_P0", "0").parse().unwrap(), 0., 0.],
            grain: env("NF_GRAIN", "0").parse().unwrap(),
            drift: 0.3,
            vstep: 1.,
            vgo: 1.,
            win: 1.,
            ..Default::default()
        };
        println!("adapter {:?} | {w} x {h}", adapter.get_info().name);
        for k in 0..SCENES.len() + more().count() {
            let name = source(k).0;
            if only.as_ref().is_some_and(|o| !o.split('|').any(|n| n == name)) {
                continue;
            }
            let Some(mut s) = Small::new(&device, &queue, k) else { continue };
            // the cost: reps frames at w x h, one after another, waited for
            let tex = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: OFF, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            queue.write_buffer(&s.globals, 0, bytemuck::bytes_of(&Globals { since: env("NF_T", "37.25").parse().unwrap(), ..g(w, h) }));
            let mut frame = |n: u32| {
                let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
                for _ in 0..n {
                    s.frame(&device, &mut enc, &view, g(w, h).bres);
                }
                let at = std::time::Instant::now();
                queue.submit([enc.finish()]);
                device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                at.elapsed().as_secs_f32() * 1000. / n as f32
            };
            frame(1);
            let ms = frame(reps);
            // the picture
            let px = s.draw(&device, &queue, Globals { since: env("NF_T", "37.25").parse().unwrap(), ..g(env("NF_PW", "1920").parse().unwrap(), env("NF_PH", "1080").parse().unwrap()) }).unwrap();
            let f = out.join(format!("{k}.raw"));
            let diff = std::fs::read(&f).ok().map(|o| o.iter().zip(&px).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0) as i32 + if o.len() == px.len() { 0 } else { 1000 });
            let n = diff.map(|_| std::fs::read(&f).unwrap().iter().zip(&px).filter(|(a, b)| a != b).count());
            if diff.is_none() {
                std::fs::write(&f, &px).unwrap();
            }
            println!("{name:<12} | {ms:8.2} ms | diff {} ({} values)", diff.map_or("-".into(), |d| d.to_string()), n.unwrap_or(0));
        }
    }
}
