// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The intro, at every start of the app (a test run's only where it asks) and from About's "Play the intro": about 7 s
// over the whole window, the app starting behind it. Every colour of it is the logo's own (its palette: PALETTES).
// Act 1, the logo spun out of light: glowing threads by the hundred, silk in a slow wind, are drawn into a whirl round a
// dark eye and lay themselves down as the grooves of a record; as the last of them are reeled in, black and crimson
// liquid lies about it in folds of satin; its rings close, its colours soak out through the grooves, it melts down into
// its drips and its drop, and it's the app's real logo, crisp; we go into its hole, its heat all about us; Act 2, "NetherFlow" in dark glass,
// huge and close, in a universe as the camera pulls back: near-black deep space full of small stars (the nearer passing
// quicker), the floor's fiery light low at its edges and along its horizon, faint beams rising from it, the name's
// faces catching that light; by day (6:00 - 17:59 on this computer's clock as it starts) every move the same in a lit
// room's colours, flooding from dark into its light as it pulls back, the name in dark glass; then it dissolves into
// the app. Its own pass (wgsl/intro.wgsl, after head.wgsl's noise: Act 1's program and Act 2's, made side by side) on
// its own clock, drawn over everything; the name's letters drawn here once (the face's outlines, as Extreme lyrics'
// are) into a picture the pass reads: crisp, and blurred three ways for its glass. Any key, click or tap skips it (a
// quarter of a second's fade); less motion: a calm 1.5 s one (the name coming up in the still universe); software
// graphics, or its program not made in 2 s: not shown. No sound: the app has none of its own. Tests: --intro (now),
// --intro-at <s> (its clock held, for pictures), --intro-first (a test run as a real start), --intro-day /
// --intro-night (whatever the clock says), --intro-palette <name> (in another of its palettes).
use crate::crash::Of;
use crate::gfx::Globals;
use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Settings › Opening animation (the user's word, 28 Dec: "give an option to skip the opening animation"), kept under KEY:
/// Off, the app opens straight on home, a phone's too; About's button and its key play it all the same.
pub const ROW: &str = "Opening animation";
pub const KEY: &str = "netherflow.intro";

const LEN: f32 = 7.1; // (wgsl/intro.wgsl: SHIFT, the logo's part longer than the 6.5 s had it)
const CALM: f32 = 1.5;
const SKIP: f32 = 0.25;
const WORD: &str = "NetherFlow";

static NOW: AtomicBool = AtomicBool::new(false);
static FIRST: AtomicBool = AtomicBool::new(false);
static AT: AtomicU32 = AtomicU32::new(u32::MAX); // (--intro-at's seconds, as bits; MAX: none)
pub(crate) static RS: Of<egui_wgpu::RenderState> = Of::new(); // (also the Cover background's way to a cover on the card: screen.rs)
static GPU: Of<Gpu> = Of::new();
static MAKING: AtomicBool = AtomicBool::new(false);
static SOFT: AtomicBool = AtomicBool::new(false); // (software graphics: never, unless a test asks)
static DOWN: AtomicBool = AtomicBool::new(false); // (I held down: input())
static DAY: AtomicU8 = AtomicU8::new(0); // (--intro-day 1, --intro-night 2; 0: the clock's)

struct St {
    asked: Option<Instant>, // (to play: dark till its program is made)
    t0: Option<Instant>,    // (its clock: from its first frame drawn)
    skip: Option<Instant>,
    calm: bool,
    day: bool,
    last: Option<Instant>, // (the frame before, and how many came quickly one after another: its clock starts on 3)
    steady: u32,
}
static ST: Mutex<St> = Mutex::new(St { asked: None, t0: None, skip: None, calm: false, day: false, last: None, steady: 0 });

fn st() -> std::sync::MutexGuard<'static, St> {
    ST.lock().unwrap_or_else(|e| e.into_inner())
}

/// --intro: played now (a test run too).
pub fn flag_now() {
    NOW.store(true, Relaxed);
}
/// --intro-at <secs>: played with its clock held there (pictures).
pub fn flag_at(v: Option<String>) {
    let s = v.and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.);
    AT.store(s.to_bits(), Relaxed);
    NOW.store(true, Relaxed);
}
/// --intro-first: a test run treated as a real start (the intro plays, as at every start).
pub fn flag_first() {
    FIRST.store(true, Relaxed);
}
/// --intro-day / --intro-night: by day or by night, whatever the clock says (tests, pictures).
pub fn flag_day(day: bool) {
    DAY.store(if day { 1 } else { 2 }, Relaxed);
}
/// --intro-palette <name>: in another of its palettes (tests, pictures).
pub fn flag_palette(v: Option<String>) {
    let _ = PALETTE.set(PALETTES.iter().position(|p| Some(p.0) == v.as_deref()).unwrap_or(0));
}
static PALETTE: OnceLock<usize> = OnceLock::new();
/// Its palettes, every colour of it made from the logo's own (wgsl/intro.wgsl's tables, at its end, by these names): the
/// first is the film's; each with its dark till the program's made — Act 1's ground, the calm one's by night and by day.
const PALETTES: [(&str, [[u8; 3]; 3]); 3] = [("molten", [[12, 4, 5], [16, 6, 7], [40, 14, 14]]), ("garnet", [[14, 3, 7], [18, 5, 10], [44, 14, 22]]), ("eclipse", [[7, 5, 6], [10, 9, 12], [30, 28, 34]])];
fn palette() -> usize {
    *PALETTE.get().unwrap_or(&0)
}

/// The pass's program: head.wgsl's noise (a phone's from its tile), then wgsl/intro.wgsl with its palette's table alone.
/// A test's NETHERFLOW_WGSL (a pc/src/wgsl folder; never set in the app): both read from there as they are now, no build.
fn source(phone: bool, pal: usize) -> String {
    let dir = std::env::var_os("NETHERFLOW_WGSL").map(std::path::PathBuf::from);
    let read = |f: &str, built: &str| dir.as_ref().and_then(|d| std::fs::read_to_string(d.join(f)).ok()).unwrap_or_else(|| built.to_string());
    let head = read("head.wgsl", include_str!("wgsl/head.wgsl"));
    let film = read("intro.wgsl", include_str!("wgsl/intro.wgsl"));
    let mut parts = film.split("\n//# ");
    let top = parts.next().unwrap_or_default();
    let table = parts.filter_map(|s| s.split_once('\n')).find(|t| t.0.trim() == PALETTES[pal].0).map_or("", |t| t.1);
    format!("{}{top}\n{table}", if phone { crate::gfx::tiled(&head) } else { head })
}
// (by day from 6:00 to 17:59 on this computer's clock, as it starts: the lit room; else the universe)
fn by_day(hour: usize) -> bool {
    (6..18).contains(&hour)
}
fn held() -> Option<f32> {
    let b = AT.load(Relaxed);
    (b != u32::MAX).then(|| f32::from_bits(b))
}

/// As the app starts (App::new): it plays (see `plays`), the app starting behind it. `off`: Settings' word for it.
pub fn begin(rs: &egui_wgpu::RenderState, test: bool, off: bool) {
    RS.set(rs.clone());
    // (software graphics too, as on any graphics card — the user's word, 21 Dec: "Yes, full quality")
    if plays(NOW.load(Relaxed), test && !FIRST.load(Relaxed), off) {
        play_now();
    }
}

/// Whether the intro plays as the app starts: at every start but with Settings' Off, a test run's (--offscreen, --demo)
/// only where it asks (--intro).
fn plays(asked: bool, test: bool, off: bool) -> bool {
    asked || !(test || off)
}

/// About's "Play the intro", its key (I: AGAIN) and the start's: from its beginning, where it plays already too.
pub fn play_now() {
    if SOFT.load(Relaxed) && !NOW.load(Relaxed) {
        return;
    }
    // (a phone whose graphics are gone for now — main.rs, forget —: nothing to make it on, so none: not the dark in its place)
    if cfg!(target_os = "android") && RS.get().is_none() {
        return;
    }
    let mut s = st();
    *s = fresh();
    if GPU.get().is_none() && !MAKING.swap(true, Relaxed) {
        if let Some(rs) = RS.get() {
            GPU.make(move || Gpu::new(&rs.device, &rs.queue, rs.target_format, palette()));
        }
    }
}

/// The graphics card gone (main.rs, forget): what was made on it, and the film if it's on.
#[cfg(target_os = "android")]
pub fn gone() {
    RS.clear();
    GPU.clear();
    MAKING.store(false, Relaxed);
    st().asked = None;
}

fn fresh() -> St {
    let day = match DAY.load(Relaxed) {
        0 => by_day(crate::stats::now().1),
        d => d == 1,
    };
    St { asked: Some(Instant::now()), t0: None, skip: None, calm: !crate::cursor::motion(), day, last: None, steady: 0 }
}

/// The key that plays the start again (screen.rs, About's button beside it): I, nothing held with it.
pub const AGAIN: egui::Key = egui::Key::I;
fn again(e: &egui::Event) -> bool {
    matches!(e, egui::Event::Key { key: AGAIN, modifiers, .. } if !modifiers.any())
}

/// Whether it still covers the app — playing (or dark, its program being made) till the room starts to dissolve, not
/// skipped: home's parts held at their start till then, so they come in as it goes, at every start and each time it's
/// played again (pages.rs, home_in).
pub fn covers() -> bool {
    let s = st();
    let len = if s.calm { CALM } else { LEN };
    let t = held().unwrap_or(s.t0.map_or(0., |t| t.elapsed().as_secs_f32()));
    s.asked.is_some() && s.skip.is_none() && t < len - 0.6
}

/// Its line in the tests' log: on (playing, or waiting dark for its program), or off.
pub fn log() -> Vec<String> {
    let s = st();
    let at = s.t0.filter(|_| s.asked.is_some()).map_or(0., |t| t.elapsed().as_secs_f32());
    vec![format!("   intro {} | skipped {} | calm {} | at {at:.1} | day {}", if s.asked.is_some() { "on" } else { "off" }, s.skip.is_some(), s.calm, s.day)]
}

/// The window's input, before the app sees it: while it plays, a press of any key, button or finger skips it, and
/// nothing reaches the app beneath (not even that press's release).
pub fn input(raw: &mut egui::RawInput) {
    // (I held down: Windows says it again and again, and each comes here as a fresh press — egui marks the repeats only
    // after this — so whether it's down is kept here, from its press to its release, the intro playing or not)
    let mut first = false;
    for e in &raw.events {
        match e {
            egui::Event::Key { key: AGAIN, pressed: true, .. } => first |= !DOWN.swap(true, Relaxed) && again(e),
            egui::Event::Key { key: AGAIN, pressed: false, .. } | egui::Event::WindowFocused(false) => DOWN.store(false, Relaxed),
            _ => {}
        }
    }
    let mut s = st();
    if s.asked.is_none() {
        return;
    }
    // (its own key, I, plays it from the beginning again — held down, its repeats do nothing; any other press skips it)
    let restart = first;
    let press = raw.events.iter().any(|e| !again(e) && matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::PointerButton { pressed: true, .. } | egui::Event::Touch { .. }));
    if restart {
        *s = fresh();
    } else if press && s.skip.is_none() {
        s.skip = Some(Instant::now());
    }
    raw.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::PointerButton { .. } | egui::Event::Touch { .. } | egui::Event::Text(_) | egui::Event::MouseWheel { .. } | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)));
}

/// Each frame, over everything (App::ui, after the screen): the pass. Gone at its
/// end; skipped (or never begun) where its program isn't made in 2 s.
pub fn draw(ctx: &egui::Context) {
    let mut s = st();
    let Some(asked) = s.asked else { return };
    let screen = ctx.viewport_rect();
    let layer = egui::LayerId::new(egui::Order::Debug, egui::Id::unique("intro"));
    let len = if s.calm { CALM } else { LEN };
    // (its clock starts once its program is made and three frames have come quickly, a 30th of a second apart at most:
    // the app's own start can hold a frame up, and the intro mustn't stutter at its first move)
    let now = Instant::now();
    let quick = s.last.is_some_and(|l| (now - l).as_secs_f32() < 1. / 30.);
    s.steady = if quick { s.steady + 1 } else { 0 };
    s.last = Some(now);
    let ready = s.t0.is_some() || (GPU.get().is_some() && (s.steady >= 3 || held().is_some()));
    // (the skip's fade: eased out, from wherever it was — the dark before it too)
    let gone = s.skip.map_or(0., |k| (k.elapsed().as_secs_f32() / SKIP).min(1.));
    if gone >= 1. {
        s.asked = None;
        return;
    }
    let a = 1. - gone * gone * (3. - 2. * gone);
    if !ready {
        if asked.elapsed().as_secs_f32() > if cfg!(target_os = "android") { 3.5 } else { 2.5 } && held().is_none() {
            s.asked = None; // (a slow computer, or a very slow start: the app as it is — a test's held picture waits)
            return;
        }
        // (dark till it's made: the ground Act 1 begins on, the calm one's by night and by day)
        let c = PALETTES[palette()].1[if !s.calm { 0 } else if s.day { 2 } else { 1 }];
        ctx.layer_painter(layer).rect_filled(screen, 0., egui::Color32::from_rgb(c[0], c[1], c[2]).gamma_multiply(a));
        ctx.request_repaint();
        return;
    }
    let t0 = *s.t0.get_or_insert_with(Instant::now);
    let t = held().unwrap_or(t0.elapsed().as_secs_f32());
    if held().is_none() && t >= len {
        s.asked = None;
        return;
    }
    let (calm, day) = (s.calm, s.day);
    drop(s);
    let p = ctx.layer_painter(layer);
    p.add(egui_wgpu::Callback::new_paint_callback(screen, Pass { t, a, calm, day }));
    // (over everything while it plays: nothing under it is hovered)
    egui::Area::new(egui::Id::unique("intro-over")).order(egui::Order::Debug).fixed_pos(screen.min).show(ctx, |ui| {
        ui.interact(screen, egui::Id::unique("intro-cover"), egui::Sense::hover());
    });
    ctx.request_repaint();
}

struct Gpu {
    pipes: [wgpu::RenderPipeline; 2], // (Act 1, Act 2 and the calm one)
    layout: wgpu::BindGroupLayout,
    buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    none: wgpu::TextureView,
    edge: wgpu::TextureView, // (how far each place is from the record's outline)
    tile: Option<wgpu::TextureView>,
    blank: wgpu::BindGroup,
    word: Mutex<Word>,
}

// (the name's picture and the record's, each with its size, and each act's group with its own)
type Pic = Option<(wgpu::TextureView, [f32; 2])>;
#[derive(Default)]
struct Word {
    w: u32,                                                  // (the window's width the name was drawn for)
    size: [u32; 2],                                          // (the record's, as asked for last)
    name: Pic,
    logo: Pic,
    made: [Option<wgpu::BindGroup>; 2],
    job: Option<std::thread::JoinHandle<Option<Mask>>>,      // (being drawn: the name, the record)
    ljob: Option<std::thread::JoinHandle<Option<Mask>>>,
}

impl Gpu {
    fn new(d: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, pal: usize) -> Self {
        // (a phone's reads its smoke's numbers from the backgrounds' tile: gfx.rs, tiled)
        let phone = crate::settings::phone_card();
        let src = source(phone, pal);
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("intro"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let mut entries = vec![
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                tex(2),
                tex(3),
        ];
        if phone {
            entries.push(tex(6));
        }
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("intro"), entries: &entries });
        let tile = phone.then(|| crate::gfx::grain(d, queue, true));
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("intro"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let premul = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
        };
        // (two programs, Act 1's and Act 2's, made side by side: each about as quick to make as the one before them, so
        // the start's guard isn't reached)
        let make = |entry: &'static str| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("intro"),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_full"), buffers: &[], compilation_options: wgpu::PipelineCompilationOptions::default() },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(premul), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                multiview_mask: None,
                cache: crate::gfx::cached(d).as_ref(), // (kept between starts, like the backgrounds': gfx.rs)
            })
        };
        let pipes = std::thread::scope(|s| {
            let two = s.spawn(|| make("fs_act2"));
            let one = make("fs_act1");
            [one, two.join().unwrap_or_else(|e| std::panic::resume_unwind(e))]
        });
        crate::gfx::save(d);
        let buf = d.create_buffer(&wgpu::BufferDescriptor { label: Some("intro"), size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor { label: Some("intro"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let none = picture(d, queue, 1, 1, &[0; 4], wgpu::TextureFormat::Rgba8Unorm);
        let (ew, eh, px) = edge();
        let edge = picture(d, queue, ew, eh, &px, wgpu::TextureFormat::R16Float);
        let blank = group(d, &layout, &buf, &sampler, &none, &edge, tile.as_ref());
        Self { pipes, layout, buf, sampler, none, edge, blank, tile, word: Mutex::new(Word::default()) }
    }
}

fn picture(d: &wgpu::Device, q: &wgpu::Queue, w: u32, h: u32, px: &[u8], format: wgpu::TextureFormat) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let tex = d.create_texture(&wgpu::TextureDescriptor { label: Some("intro-name"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
    q.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        px,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(px.len() as u32 / h), rows_per_image: Some(h) },
        size,
    );
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn group(d: &wgpu::Device, layout: &wgpu::BindGroupLayout, buf: &wgpu::Buffer, sampler: &wgpu::Sampler, name: &wgpu::TextureView, logo: &wgpu::TextureView, tile: Option<&wgpu::TextureView>) -> wgpu::BindGroup {
    let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(name) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(logo) },
    ];
    entries.extend(tile.map(|t| wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(t) }));
    d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("intro"), layout, entries: &entries })
}

/// The name's picture: red its letters crisp, green / blue / alpha them blurred (the glass's bevel, its soft focus, its
/// glow), at the size it rests at in a window `w` wide.
struct Mask {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

fn mask(win_w: u32) -> Option<Mask> {
    use crate::extreme::raster::{Fnt, Fonts, WIDE};
    let mut fo = Fonts::default();
    let probe = fo.run(Fnt::Kf(&WIDE), WORD, 100.);
    let fs = 100. * 0.56 * win_w as f32 / (probe.ink.width() as f32).max(1.);
    let r = fo.run(Fnt::Kf(&WIDE), WORD, fs);
    let ink = r.ink;
    let ih = ink.height() as f32;
    let m = (ih * 1.1).ceil();
    let (w, h) = ((ink.width() as f32 + 2. * m).ceil() as u32, (ih + 2. * m).ceil() as u32);
    if w < 8 || h < 8 || w > 8000 || h > 4000 {
        return None;
    }
    let mut cx = vello_cpu::RenderContext::new(w as u16, h as u16);
    cx.set_paint(vello_cpu::color::palette::css::WHITE);
    cx.set_transform(vello_cpu::kurbo::Affine::translate((m as f64 - ink.x0, m as f64 - ink.y0)));
    cx.fill_path(&r.path);
    let mut pm = vello_cpu::Pixmap::new(w as u16, h as u16);
    cx.flush();
    cx.render(&mut pm, &mut vello_cpu::Resources::new());
    let a: Vec<f32> = pm.data_as_u8_slice().chunks_exact(4).map(|p| p[3] as f32 / 255.).collect();
    let (w_, h_) = (w as usize, h as usize);
    let (s, md, l) = (blur(&a, w_, h_, ih * 0.05), blur(&a, w_, h_, ih * 0.16), blur(&a, w_, h_, ih * 0.42));
    let px = (0..a.len()).flat_map(|i| [a[i], s[i], md[i], l[i]].map(|v| (v * 255.).round().clamp(0., 255.) as u8)).collect();
    Some(Mask { w, h, px })
}

/// The record's size in a window (px): 72 % of its height, or of its width by the record's own shape where that's less.
const PIC: [f32; 2] = [610., 1113.]; // (wgsl/intro.wgsl has it too)
fn fit(w: u32, h: u32) -> [u32; 2] {
    let t = (0.72 * h as f32).min(0.72 * w as f32 * PIC[1] / PIC[0]).max(8.);
    [(t * PIC[0] / PIC[1]).round() as u32, t.round() as u32]
}

/// The record (assets/record.jpg: the app's logo, half as large again as PIC, so a phone's and a 4K screen's is crisp too;
/// its colours times how much of it there is, which is record-a.png), at the size it's shown.
fn record([w, h]: [u32; 2]) -> Option<Mask> {
    let mut i = image::load_from_memory(include_bytes!("../assets/record.jpg")).ok()?.into_rgba8();
    let much = image::load_from_memory(include_bytes!("../assets/record-a.png")).ok()?.into_luma8();
    for (p, a) in i.pixels_mut().zip(much.pixels()) {
        *p = image::Rgba([p[0].min(a[0]), p[1].min(a[0]), p[2].min(a[0]), a[0]]);
    }
    Some(Mask { w, h, px: image::imageops::resize(&i, w, h, image::imageops::FilterType::CatmullRom).into_raw() })
}

/// How far each place is from the record's outline, in its own pixels, below 0 inside it (assets/record-edge.png, 1 of
/// its pixels 2 of the record's, 360 of them round it; tools/record.py makes both), as halves for the card.
fn edge() -> (u32, u32, Vec<u8>) {
    let Ok(i) = image::load_from_memory(include_bytes!("../assets/record-edge.png")) else { return (1, 1, vec![0; 2]) };
    let i = i.into_luma16();
    (i.width(), i.height(), i.pixels().flat_map(|p| half(p[0] as f32 / 32. - 600.).to_le_bytes()).collect())
}

// (a number as a half: of those here — under 1000, none so near 0 that it matters)
fn half(v: f32) -> u16 {
    let (b, e) = (v.to_bits(), ((v.to_bits() >> 23) & 255) as i32 - 112);
    if e <= 0 { 0 } else { ((b >> 16) & 0x8000) as u16 | (e as u16) << 10 | ((b >> 13) & 1023) as u16 }
}

// (a Gaussian, near enough: three box blurs each way)
fn blur(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let r = (((12. * sigma * sigma / 3. + 1.).sqrt() - 1.) / 2.).round().max(1.) as usize;
    let mut a = src.to_vec();
    let mut b = vec![0f32; a.len()];
    for _ in 0..3 {
        boxed(&a, &mut b, w, h, r, 1, w);
        boxed(&b, &mut a, h, w, r, w, 1);
    }
    a
}

// (one box pass along lines `n` long, `step` apart within a line, `next` from one line to the next)
fn boxed(src: &[f32], dst: &mut [f32], n: usize, lines: usize, r: usize, step: usize, next: usize) {
    let k = 1. / (2 * r + 1) as f32;
    for line in 0..lines {
        let at = |i: isize| -> f32 { if i < 0 || i >= n as isize { 0. } else { src[line * next + i as usize * step] } };
        let mut sum: f32 = (-(r as isize)..=r as isize).map(at).sum();
        for i in 0..n {
            dst[line * next + i * step] = sum * k;
            sum += at(i as isize + r as isize + 1) - at(i as isize - r as isize);
        }
    }
}

// (what's passed from the frame to the graphics card's callback)
struct Pass {
    t: f32,
    a: f32,
    calm: bool,
    day: bool,
}

impl Pass {
    // (its numbers in a window w x h: the name's picture's size, if it's there, scaled by k; whether the record's is)
    fn numbers(&self, w: u32, h: u32, name: Option<[f32; 2]>, k: f32, logo: bool) -> Globals {
        let (size, want) = (name.unwrap_or([1., 1.]), fit(w, h));
        Globals {
            res: [w as f32, h as f32],
            bres: [size[0] * k, size[1] * k],
            c0: [w as f32 * 0.5, h as f32 * 0.47, if name.is_some() { 1. } else { 0. }, if self.day { 1. } else { 0. }],
            c1: [want[0] as f32, want[1] as f32, if logo { 1. } else { 0. }, want[1] as f32 / PIC[1]],
            f: [self.a, 0., 0., 0.],
            time: self.t,
            calm: if self.calm { 1. } else { 0. },
            oct: 5.,
            ..Default::default()
        }
    }
}

impl egui_wgpu::CallbackTrait for Pass {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, sd: &egui_wgpu::ScreenDescriptor, _enc: &mut wgpu::CommandEncoder, _res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = GPU.get() else { return Vec::new() };
        let [w, h] = sd.size_in_pixels;
        let mut word = gpu.word.lock().unwrap_or_else(|e| e.into_inner());
        let mut new = false;
        for lg in [false, true] {
            let job = if lg { &mut word.ljob } else { &mut word.job };
            if job.as_ref().is_some_and(|j| j.is_finished()) {
                if let Some(m) = job.take().and_then(|j| j.join().ok()).flatten() {
                    let p = Some((picture(device, queue, m.w, m.h, &m.px, wgpu::TextureFormat::Rgba8Unorm), [m.w as f32, m.h as f32]));
                    *(if lg { &mut word.logo } else { &mut word.name }) = p;
                    new = true;
                }
            }
        }
        if new {
            let of = |p: &Pic| Some(group(device, &gpu.layout, &gpu.buf, &gpu.sampler, p.as_ref().map_or(&gpu.none, |p| &p.0), &gpu.edge, gpu.tile.as_ref()));
            word.made = [of(&word.logo), of(&word.name)];
        }
        // (drawn again for a window a twelfth wider or narrower: the letters stay crisp at rest; the record for any other size)
        if word.job.is_none() && (word.name.is_none() || (w as f32 - word.w as f32).abs() > word.w as f32 / 12.) {
            word.w = w;
            word.job = Some(std::thread::spawn(move || mask(w)));
        }
        let want = fit(w, h);
        if word.ljob.is_none() && !self.calm && (word.logo.is_none() || want != word.size) {
            word.size = want;
            word.ljob = Some(std::thread::spawn(move || record(want)));
        }
        // (a picture scaled to this window, where it was drawn for another: till it's drawn again)
        let g = self.numbers(w, h, word.name.as_ref().map(|m| m.1), w as f32 / word.w.max(1) as f32, word.logo.is_some());
        queue.write_buffer(&gpu.buf, 0, bytemuck::bytes_of(&g));
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, _res: &egui_wgpu::CallbackResources) {
        let Some(gpu) = GPU.get() else { return };
        let word = gpu.word.lock().unwrap_or_else(|e| e.into_inner());
        for (i, on) in shows(self.t, self.calm).into_iter().enumerate() {
            if on {
                rp.set_bind_group(0, word.made[i].as_ref().unwrap_or(&gpu.blank), &[]);
                rp.set_pipeline(&gpu.pipes[i]);
                rp.draw(0..3, 0..1);
            }
        }
    }
}

// (each act only while it shows — Act 1 till we're through the record, Act 2 from as it comes in over it: the times in
// wgsl/intro.wgsl, fs_act1 / fs_act2, SHIFT)
fn shows(t: f32, calm: bool) -> [bool; 2] {
    let tz = t - 0.6;
    [!calm && tz < 3.3, calm || tz > 2.95]
}

/// What a million pixels of it cost these graphics at their quickest (ms), the dearer of its acts: drawn out of sight,
/// over and over for a tenth of a second or two, once its programs are made (None: not yet). A phone's, learnt once as its
/// backgrounds' are (phone.rs: phone_film).
#[cfg(target_os = "android")]
pub fn cost() -> Option<f32> {
    let (rs, gpu) = (RS.get()?, GPU.get()?);
    let (w, h) = (270u32, 585u32);
    let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let view = rs.device.create_texture(&wgpu::TextureDescriptor { label: Some("intro-cost"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: rs.target_format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] }).create_view(&Default::default());
    let run = |act: usize, t: f32, n: u32| -> Option<f32> {
        let (fw, fh) = (w as f32, h as f32);
        let g = Globals { res: [fw, fh], bres: [fw * 0.65, fw * 0.25], c0: [fw * 0.5, fh * 0.47, 1., 0.], c1: [fh * 0.30, fh * 0.56, 1., fh * 0.56 / PIC[1]], f: [1., 0., 0., 0.], time: t, oct: 5., ..Default::default() };
        rs.queue.write_buffer(&gpu.buf, 0, bytemuck::bytes_of(&g));
        let mut enc = rs.device.create_command_encoder(&Default::default());
        for _ in 0..n {
            let ops = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store };
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("intro-cost"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops, depth_slice: None })], ..Default::default() });
            p.set_pipeline(&gpu.pipes[act]);
            p.set_bind_group(0, &gpu.blank, &[]);
            p.draw(0..3, 0..1);
        }
        let at = Instant::now();
        rs.queue.submit([enc.finish()]);
        rs.device.poll(crate::android::soon()).ok()?; // (no answer: not known)
        Some(at.elapsed().as_secs_f32() * 1e3 / n as f32)
    };
    let n = (80. / run(1, 5.2, 2)?).ceil().clamp(2., 60.) as u32;
    run(1, 5.2, n)?; // (the graphics at their quickest from here on)
    // (its dearest moments: the silk, the threads reeled in off the satin, the name)
    let ms = [run(0, 0.3, n.div_ceil(3))?, run(0, 1.4, n.div_ceil(3))?, run(1, 5.2, n.div_ceil(3))?];
    crate::android::log(&format!("the film's moments: {:.1?} ms a million pixels", ms.map(|ms| ms / (w * h) as f32 * 1e6)));
    let ms = ms.into_iter().fold(0., f32::max);
    Some(ms / (w * h) as f32 * 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_shader_is_sound() {
        // (in each palette, a PC's and a phone's: each palette's table there, the same names in each)
        let names = |pal: usize| -> Vec<&str> {
            let table = include_str!("wgsl/intro.wgsl").split("\n//# ").find(|t| t.starts_with(PALETTES[pal].0)).expect("its table");
            table.lines().filter_map(|l| l.strip_prefix("const ")?.split(' ').next()).collect()
        };
        for pal in 0..PALETTES.len() {
            assert_eq!(names(pal), names(0), "{}", PALETTES[pal].0);
            for phone in [false, true] {
                let src = source(phone, pal);
                let m = eframe::egui_wgpu::wgpu::naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("intro: {}", e.emit_to_string(&src)));
                eframe::egui_wgpu::wgpu::naga::valid::Validator::new(eframe::egui_wgpu::wgpu::naga::valid::ValidationFlags::all(), eframe::egui_wgpu::wgpu::naga::valid::Capabilities::all()).validate(&m).unwrap();
            }
        }
    }

    // (by hand: cargo test -- --ignored intro::tests::cost — what a frame of it costs these graphics at 1920 x 1080 at its
    // dearest moments, by night and by day, each palette's: drawn out of sight with the real record and name. A test's
    // NETHERFLOW_WGSL draws a changed program without a build)
    #[cfg(windows)] // (pollster, its wait for the card, is Windows' frame's alone)
    #[test]
    #[ignore]
    fn cost() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })).unwrap();
        let (d, q) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let (w, h, format) = (1920, 1080, wgpu::TextureFormat::Bgra8Unorm);
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let view = d.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] }).create_view(&Default::default());
        let (name, logo) = (mask(w).unwrap(), record(fit(w, h)).unwrap());
        println!("adapter {:?} | {w} x {h} | ms a frame", adapter.get_info().name);
        for pal in 0..PALETTES.len() {
            let gpu = Gpu::new(&d, &q, format, pal);
            let mut line = format!("{:<8}", PALETTES[pal].0);
            let pics = [&logo, &name].map(|m| picture(&d, &q, m.w, m.h, &m.px, wgpu::TextureFormat::Rgba8Unorm));
            let groups = pics.each_ref().map(|p| group(&d, &gpu.layout, &gpu.buf, &gpu.sampler, p, &gpu.edge, None));
            for (act, t, day) in [(0, 0.9, false), (0, 1.9, false), (0, 2.9, false), (0, 3.5, false), (1, 4.4, false), (1, 5.2, false), (1, 4.4, true), (1, 5.2, true)] {
                let g = Pass { t, a: 1., calm: false, day }.numbers(w, h, Some([name.w as f32, name.h as f32]), 1., true);
                q.write_buffer(&gpu.buf, 0, bytemuck::bytes_of(&g));
                let frames = |n: u32| {
                    let mut enc = d.create_command_encoder(&Default::default());
                    for _ in 0..n {
                        let ops = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store };
                        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops, depth_slice: None })], ..Default::default() });
                        p.set_pipeline(&gpu.pipes[act]);
                        p.set_bind_group(0, &groups[act], &[]);
                        p.draw(0..3, 0..1);
                    }
                    let at = Instant::now();
                    q.submit([enc.finish()]);
                    let _ = d.poll(wgpu::PollType::wait_indefinitely());
                    at.elapsed().as_secs_f32() * 1e3 / n as f32
                };
                frames(20);
                // (the quickest of five runs: the graphics busy with something else now and then)
                let ms = (0..5).map(|_| frames(40)).fold(f32::MAX, f32::min);
                line += &format!(" | {}{t}: {ms:.3}", if day { "day " } else { "" });
            }
            println!("{line}");
        }
    }

    // (by hand: NETHERFLOW_FILM=<folder> cargo test -- --ignored intro::tests::film — the film as it plays, 60 pictures a
    // second, drawn out of sight over black (the app's place) as paint() draws it: by night, by day, and the calm one by
    // night and by day, each a folder of them in <folder>. NETHERFLOW_FILM_SIZE=WxH (1920x1080), NETHERFLOW_PHONE=2.625 a
    // phone's, NETHERFLOW_WGSL another program without a build; NETHERFLOW_FILM_PART=<pictures a second>,<from>,<to> only
    // the night's between those seconds)
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn film() {
        let out = std::path::PathBuf::from(std::env::var_os("NETHERFLOW_FILM").expect("NETHERFLOW_FILM=<folder>"));
        let size = std::env::var("NETHERFLOW_FILM_SIZE").unwrap_or_else(|_| "1920x1080".into());
        let (w, h): (u32, u32) = size.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).expect("WxH");
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })).unwrap();
        let (d, q) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let gpu = Gpu::new(&d, &q, format, palette());
        let (name, logo) = (mask(w).unwrap(), record(fit(w, h)).unwrap());
        let pics = [&logo, &name].map(|m| picture(&d, &q, m.w, m.h, &m.px, wgpu::TextureFormat::Rgba8Unorm));
        let groups = pics.each_ref().map(|p| group(&d, &gpu.layout, &gpu.buf, &gpu.sampler, p, &gpu.edge, gpu.tile.as_ref()));
        let ext = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let tex = d.create_texture(&wgpu::TextureDescriptor { label: None, size: ext, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
        let view = tex.create_view(&Default::default());
        let row = (w * 4).div_ceil(256) * 256;
        let buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let part: Vec<f32> = std::env::var("NETHERFLOW_FILM_PART").map_or(Vec::new(), |v| v.split(',').filter_map(|x| x.parse().ok()).collect());
        let whole = [("night", false, false), ("day", false, true), ("calm-night", true, false), ("calm-day", true, true)];
        for (dir, calm, day) in whole.into_iter().take(if part.len() == 3 { 1 } else { 4 }) {
            std::fs::create_dir_all(out.join(dir)).unwrap();
            let (fps, from, to) = if let [f, a, b] = part[..] { (f, a, b) } else { (60., 0., if calm { CALM } else { LEN }) };
            for i in 0..((to - from) * fps).round() as u32 {
                let pass = Pass { t: from + i as f32 / fps, a: 1., calm, day };
                q.write_buffer(&gpu.buf, 0, bytemuck::bytes_of(&pass.numbers(w, h, Some([name.w as f32, name.h as f32]), 1., true)));
                let mut enc = d.create_command_encoder(&Default::default());
                {
                    let ops = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store };
                    let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops, depth_slice: None })], ..Default::default() });
                    for (act, on) in shows(pass.t, calm).into_iter().enumerate() {
                        if on {
                            p.set_pipeline(&gpu.pipes[act]);
                            p.set_bind_group(0, &groups[act], &[]);
                            p.draw(0..3, 0..1);
                        }
                    }
                }
                let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) };
                enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout }, ext);
                q.submit([enc.finish()]);
                buf.slice(..).map_async(wgpu::MapMode::Read, |_| ());
                let _ = d.poll(wgpu::PollType::wait_indefinitely());
                let rgb: Vec<u8> = {
                    let data = buf.slice(..).get_mapped_range().expect("read back");
                    (0..h as usize).flat_map(|y| data[y * row as usize..][..w as usize * 4].chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>()).collect()
                };
                buf.unmap();
                image::save_buffer(out.join(dir).join(format!("{i:04}.png")), &rgb, w, h, image::ExtendedColorType::Rgb8).unwrap();
            }
        }
    }

    #[test]
    fn it_plays_at_every_start_but_a_test_runs() {
        // (a real start: always — nothing about the profile asked; a test run, or software graphics: only where asked)
        assert!(plays(false, false, false));
        assert!(!plays(false, true, false) && plays(true, true, false));
        assert!(!plays(false, false, true) && plays(true, false, true));
    }

    #[test]
    fn its_key_plays_it_again_from_the_start_and_any_other_skips_it() {
        // (as the window gives them: a key held down is a press again and again, none marked a repeat — egui does that later)
        let key = |key, pressed, modifiers| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        let (none, wait) = (egui::Modifiers::NONE, || std::thread::sleep(std::time::Duration::from_millis(5)));
        let feed = |e: egui::Event| {
            let mut raw = egui::RawInput { events: vec![e], ..Default::default() };
            input(&mut raw);
            assert!(raw.events.is_empty(), "nothing reaches the app beneath while it plays");
        };
        DOWN.store(false, Relaxed);
        play_now();
        let first = st().asked;
        wait();
        feed(key(AGAIN, true, none)); // (I: from its beginning again, not skipped)
        let s = st().asked;
        assert!(s.is_some() && s != first && st().skip.is_none());
        wait();
        feed(key(AGAIN, true, none)); // (I held down: its repeats neither skip nor restart, till it's let go)
        feed(key(AGAIN, true, none));
        assert!(st().asked == s && st().skip.is_none());
        feed(key(AGAIN, false, none));
        feed(key(AGAIN, true, egui::Modifiers::SHIFT)); // (Shift+I is another press: skipped)
        feed(key(AGAIN, false, egui::Modifiers::SHIFT));
        assert!(st().skip.is_some());
        feed(key(AGAIN, true, none)); // (skipping, I plays it again)
        assert!(st().skip.is_none() && covers());
        feed(key(AGAIN, false, none));
        feed(key(egui::Key::Space, true, none));
        assert!(st().skip.is_some() && !covers());
        // (I held from home — its first press played it, screen.rs —: its repeats once it plays do nothing either)
        *st() = St { asked: None, t0: None, skip: None, calm: false, day: false, last: None, steady: 0 };
        let mut raw = egui::RawInput { events: vec![key(AGAIN, true, none)], ..Default::default() };
        input(&mut raw);
        assert_eq!(raw.events.len(), 1, "not playing: the app has it");
        play_now();
        let s = st().asked;
        wait();
        feed(key(AGAIN, true, none));
        assert!(st().asked == s);
        feed(key(AGAIN, false, none));
        *st() = St { asked: None, t0: None, skip: None, calm: false, day: false, last: None, steady: 0 };
    }

    #[test]
    fn by_day_from_six_till_six() {
        assert!(!by_day(0) && !by_day(5) && by_day(6) && by_day(12) && by_day(17) && !by_day(18) && !by_day(23));
    }

    #[test]
    fn a_blur_keeps_what_it_spreads() {
        let mut a = vec![0f32; 64 * 64];
        a[32 * 64 + 32] = 1.;
        let b = blur(&a, 64, 64, 3.);
        let sum: f32 = b.iter().sum();
        assert!((sum - 1.).abs() < 1e-3, "{sum}");
        assert!(b[32 * 64 + 32] < 0.1 && b[32 * 64 + 32] > b[32 * 64 + 36]);
    }

    #[test]
    fn its_logo_is_the_real_record() {
        // (as large as it's shown, never cut off; whole, and clear round it)
        for (w, h) in [(1920, 1080), (1080, 2400), (960, 600), (3840, 2160)] {
            let f = fit(w, h);
            assert!(f[0] < w && f[1] < h && f[1] > f[0], "{f:?}");
        }
        let m = record([343, 626]).expect("there");
        assert_eq!((m.w, m.h, m.px.len()), (343, 626, 343 * 626 * 4));
        let at = |x: usize, y: usize| m.px[(y * 343 + x) * 4 + 3];
        assert!(at(100, 120) == 255 && at(2, 2) == 0 && at(2, 620) == 0);
    }

    #[test]
    fn its_outline_is_the_records() {
        // (below 0 inside the record, above it outside, none on its edge: its left one is 3 px in at its widest)
        let (w, h, px) = edge();
        assert_eq!((w, h), (665, 916));
        let un = |b: u16| f32::from_bits(((b as u32 & 0x8000) << 16) | (((b as u32 >> 10) & 31) + 112) << 23 | (b as u32 & 1023) << 13);
        let at = |x: u32, y: u32| un(u16::from_le_bytes(px[((((y + 360) / 2) * w + (x + 360) / 2) * 2) as usize..][..2].try_into().unwrap()));
        assert!(at(305, 325) < -290. && at(3, 325).abs() < 3. && at(605, 1000) > 100., "{} {} {}", at(305, 325), at(3, 325), at(605, 1000));
        for v in [-304.5f32, -1.25, 0.5, 3., 783.] {
            assert_eq!(un(half(v)), v);
        }
    }
}
