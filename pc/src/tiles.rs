// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! How the library's tiles look (Settings › Tiles): Classic (pages.rs's tile, as it always was), Folders (a real folder,
//! its front showing the background picked itself — live, in the mood's colours, each folder its own part of it; a
//! list's covers on its front edge to edge) or CD cases (a clear case, a disc
//! printed with the same in it). Every edge softened over a pixel, as egui's own shapes. Only the page grids' tiles and
//! lists: home's carousel, songs, artists and a list's own head keep their looks.

use crate::crash::Of;
use crate::gfx;
use crate::model::Track;
use crate::pages::{card_name, Card, Pic};
use crate::settings::{Kind, Row};
use crate::ui::{fade, mix, Th};
use crate::{icons, App};
use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Shape, Stroke, TextureId, Vec2};
use eframe::egui_wgpu::{self, wgpu};
use std::f32::consts::TAU;
use std::sync::Mutex;

pub const ROW: &str = "Tiles";
const LOOKS: &[&str] = &["Classic", "Folders", "CD cases"];
const NOTE: &str = "How the library's tiles and playlists look.";

/// The look now and, for .6 s after a change, the one before it and how far the change has come (eased): drawn
/// cross-faded.
pub fn fade_looks(ctx: &egui::Context, now: usize, t: f64) -> (usize, usize, f32) {
    let id = egui::Id::unique("tiles-look");
    let (_, was, at) = ctx.data_mut(|d| {
        let s = d.get_temp_mut_or(id, (now, now, f64::MIN));
        if s.0 != now {
            *s = (now, s.0, t);
        }
        *s
    });
    let k = ((t - at) / 0.6).clamp(0., 1.) as f32;
    if k < 1. {
        ctx.request_repaint();
    }
    (now, was, crate::pages::ease(k))
}

// ---------- the background, on the graphics card: every folder's part of it drawn in one pass into one picture ----------

const ATLAS: u32 = 2048;
const CELLS: usize = 64;

// (each cell: one folder's part of the background — the backdrop's own picture as drawn this frame (ta), so whatever is
// picked, and however it moves or changes, is what the folders show. n: the cells across, a cell's side in pixels, -,
// how many; c: its part's middle (x, y: the window's heights from its middle, y up — drawn a third nearer the middle,
// where the backdrop's light is), its width (below 0: mirrored), -)
const CELLS_WGSL: &str = r#"
struct Cells { n: vec4f, c: array<vec4f, 64> };
@group(0) @binding(4) var<uniform> cells: Cells;
@fragment fn fs_cells(i: VO) -> @location(0) vec4f {
  let cs = cells.n.y;
  let cell = floor(i.pos.xy / cs);
  let k = i32(cell.y * cells.n.x + cell.x);
  if (cell.x >= cells.n.x || k >= i32(cells.n.w)) { return vec4f(0., 0., 0., 1.); }
  let c = cells.c[k];
  let l = fract(i.pos.xy / cs) - .5;
  let s = vec2f(c.x * .7 + l.x * c.z, c.y * .7 - l.y * abs(c.z));
  let R = vec2f(textureDimensions(ta));
  let uv = clamp(vec2f(.5 + s.x * R.y / R.x, .5 - s.y), vec2f(0.), vec2f(1.));
  return vec4f(textureSampleLevel(ta, smp, uv, 0.).rgb, 1.);
}
"#;

struct Gpu {
    pipe: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    gbuf: wgpu::Buffer,
    cbuf: wgpu::Buffer,
}
static GPU: Of<Gpu> = Of::new();
static RS: Of<egui_wgpu::RenderState> = Of::new();

// the cells' picture, ATLAS square: made the first time a folder asks for its part, let go once none has for LET_GO —
// held from the start it was about 32 MB of the app's memory, with no folder in sight (the main line beside 13 Dec's)
struct Canvas {
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    id: TextureId,
    asked: std::time::Instant,
}
static CANVAS: Mutex<Option<Canvas>> = Mutex::new(None);
const LET_GO: std::time::Duration = std::time::Duration::from_secs(10);

// (the picture's id for egui, made if it isn't — a texture made and handed to egui at once, within the frame: nothing to
// wait for — and the thread that lets it go once no folder has asked for it for LET_GO. That thread never holds CANVAS
// while it waits for egui's renderer, held round Atlas::prepare, which takes CANVAS; the frame's own thread may: it
// paints too, never at once)
fn canvas() -> Option<TextureId> {
    let mut c = lock(&CANVAS);
    if c.is_none() {
        let rs = RS.get()?;
        let size = wgpu::Extent3d { width: ATLAS, height: ATLAS, depth_or_array_layers: 1 };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let tex = rs.device.create_texture(&wgpu::TextureDescriptor { label: Some("tiles"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage, view_formats: &[] });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let id = rs.renderer.write().register_native_texture(&rs.device, &view, wgpu::FilterMode::Linear);
        *c = Some(Canvas { _tex: tex, view, id, asked: std::time::Instant::now() });
        std::thread::spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let mut c = lock(&CANVAS);
            if c.as_ref().is_some_and(|c| c.asked.elapsed() < LET_GO) {
                continue;
            }
            let gone = c.take();
            drop(c);
            if let (Some(c), Some(rs)) = (gone, RS.get()) {
                rs.renderer.write().free_texture(&c.id);
            }
            return;
        });
    }
    let c = c.as_mut()?;
    c.asked = std::time::Instant::now();
    Some(c.id)
}

// this frame's cells: the pass they're for, a cell's side, each one's part, the backdrop's numbers, the pass last drawn
struct Fr {
    nr: u64,
    cs: u32,
    cells: Vec<[f32; 4]>,
    g: gfx::Globals,
    drawn: u64,
}
static FRAME: Mutex<Fr> = Mutex::new(Fr { nr: u64::MAX, cs: 256, cells: Vec::new(), g: gfx::Globals { res: [0.; 2], bres: [0.; 2], c0: [0.; 4], c1: [0.; 4], c2: [0.; 4], f: [0.; 4], ink: [0.; 4], time: 0., kick: 0., bass: 0., mid: 0., high: 0., dither: 0., oct: 0., qf: 0., light: 0., calm: 0., grain: 0., gy: 0., ppp: 0., gt: 0., drift: 0., pic: 0., vstep: 0., vgo: 0., since: 0., side: 0., win: 0., end: [0.; 3] }, drawn: u64::MAX });

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The graphics card's door (App::new): the cells' program, made on a thread of its own — till it's made, the folders'
/// fronts are a plain deep shade; their picture when a folder first asks for it (canvas).
pub fn gpu(rs: &egui_wgpu::RenderState) {
    let rs = rs.clone();
    RS.set(rs.clone());
    GPU.make(move || {
        let src = format!("{}{CELLS_WGSL}", gfx::HEAD);
        let d = &rs.device;
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("tiles"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let fr = wgpu::ShaderStages::FRAGMENT;
        let ub = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let tx = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: fr, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tiles"),
            entries: &[ub(0), wgpu::BindGroupLayoutEntry { binding: 1, visibility: fr, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None }, tx(2), tx(3), ub(4)],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("tiles"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tiles"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_full"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_cells"), targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
            multiview_mask: None,
            cache: None,
        });
        let buf = |size: usize| d.create_buffer(&wgpu::BufferDescriptor { label: Some("tiles"), size: size as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let (gbuf, cbuf) = (buf(std::mem::size_of::<gfx::Globals>()), buf(16 * (1 + CELLS)));
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor { label: Some("tiles"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        Gpu { pipe, layout, sampler, gbuf, cbuf }
    });
}

/// The graphics card gone (main.rs, forget): what was made on it.
#[cfg(target_os = "android")]
pub fn gone() {
    GPU.clear();
    RS.clear();
    crate::crash::aside(lock(&CANVAS).take());
}

// (drawn before the frame: the cells asked for this frame, once)
struct Atlas;

impl egui_wgpu::CallbackTrait for Atlas {
    fn prepare(&self, d: &wgpu::Device, q: &wgpu::Queue, _: &egui_wgpu::ScreenDescriptor, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = GPU.get() else { return Vec::new() };
        let Some(bg) = res.get::<gfx::Gfx>().and_then(gfx::Gfx::picture_now) else { return Vec::new() }; // (drawn before this: gfx.rs)
        let mut f = lock(&FRAME);
        if f.cells.is_empty() || f.drawn == f.nr {
            return Vec::new(); // (none this frame: the picture keeps what it had — a page going still shows its own)
        }
        let cv = lock(&CANVAS);
        let Some(cv) = cv.as_ref() else { return Vec::new() };
        f.drawn = f.nr;
        let (cols, n) = (ATLAS / f.cs, f.cells.len() as u32);
        let mut g = f.g;
        g.res = [ATLAS as f32; 2];
        q.write_buffer(&gpu.gbuf, 0, bytemuck::bytes_of(&g));
        let mut c = vec![[cols as f32, f.cs as f32, 0., n as f32]];
        c.extend_from_slice(&f.cells);
        q.write_buffer(&gpu.cbuf, 0, bytemuck::cast_slice(&c));
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tiles"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &cv.view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_scissor_rect(0, 0, cols.min(n) * f.cs, n.div_ceil(cols) * f.cs);
        let tex = wgpu::BindingResource::TextureView(bg);
        let entries = [(0, gpu.gbuf.as_entire_binding()), (1, wgpu::BindingResource::Sampler(&gpu.sampler)), (2, tex.clone()), (3, tex), (4, gpu.cbuf.as_entire_binding())].map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("tiles"), layout: &gpu.layout, entries: &entries });
        rp.set_pipeline(&gpu.pipe);
        rp.set_bind_group(0, &group, &[]);
        rp.draw(0..3, 0..1);
        Vec::new()
    }

    fn paint(&self, _: egui::PaintCallbackInfo, _: &mut wgpu::RenderPass<'static>, _: &egui_wgpu::CallbackResources) {}
}

// a folder's own part of the scene: the k-th drawn on the page near the k-th of the picture's lights and shapes (so two
// side by side never look alike), and from its name (the same every time) a little nearer or farther, mirrored or not, a
// moment of its own
fn part(name: &str, k: usize) -> [f32; 4] {
    let mut s = crate::pages::sig(name) | 1;
    let mut r = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 40) as f32 / (1u64 << 24) as f32
    };
    const AT: [(f32, f32); 8] = [(-0.47, -0.12), (0.66, 0.36), (-0.72, 0.36), (0.12, -0.05), (0.72, -0.36), (-0.25, -0.38), (-0.72, -0.36), (0.4, 0.3)];
    let a = AT[k % AT.len()];
    let w = 0.45 + 0.35 * r();
    let (hx, hy) = (8. / 9. - w / 2., 0.5 - w / 2.);
    let (x, y) = ((a.0 + 0.16 * (r() - 0.5)).clamp(-hx, hx), (a.1 + 0.12 * (r() - 0.5)).clamp(-hy, hy));
    [x, y, if r() < 0.5 { -w } else { w }, 2. + 120. * r()]
}

// ---------- shapes, their edges soft ----------

// a rounded box's edge, clockwise from its top left (each corner in `n` steps)
pub(crate) fn rounded(r: Rect, rad: f32, n: usize) -> Vec<Pos2> {
    let mut out = Vec::new();
    for (c, a0) in [(r.left_top() + vec2(rad, rad), 0.5), (r.right_top() + vec2(-rad, rad), 0.75), (r.right_bottom() - vec2(rad, rad), 0.), (r.left_bottom() + vec2(rad, -rad), 0.25)] {
        for i in 0..=n {
            let a = (a0 + 0.25 * i as f32 / n as f32) * TAU;
            out.push(c + vec2(a.cos(), a.sin()) * rad);
        }
    }
    out
}

/// A soft ring in the mood's colour round a shape (`edge(d)`: its edge `d` points out), `a` from 0 to 1: a picture
/// file held over a folder, where it will land (folderpics.rs).
pub(crate) fn ring(p: &egui::Painter, col: Color32, a: f32, edge: impl Fn(f32) -> Vec<Pos2>) {
    if a < 0.01 {
        return;
    }
    for (d, w, k) in [(6., 7., 0.1), (3.5, 3.5, 0.22), (1.5, 1.5, 0.85)] {
        p.add(Shape::closed_line(edge(d), Stroke::new(w, fade(col, k * a))));
    }
}

// the edge with each side cut in steps too (so what's across it is sampled — and bends with it)
fn fine(pts: &[Pos2], step: f32) -> Vec<Pos2> {
    let mut out = Vec::new();
    for (i, a) in pts.iter().enumerate() {
        let b = pts[(i + 1) % pts.len()];
        let k = ((b - *a).length() / step).ceil().max(1.) as usize;
        for j in 0..k {
            out.push(*a + (b - *a) * (j as f32 / k as f32));
        }
    }
    out
}

// a shape's edge cut to a box (it stays convex where it was)
fn clip(poly: &[Pos2], r: Rect) -> Vec<Pos2> {
    let mut out = poly.to_vec();
    for (axis, lim, less) in [(0, r.min.x, false), (0, r.max.x, true), (1, r.min.y, false), (1, r.max.y, true)] {
        let inp = std::mem::take(&mut out);
        let inside = |p: Pos2| if less { p[axis] <= lim } else { p[axis] >= lim };
        for i in 0..inp.len() {
            let (a, b) = (inp[i], inp[(i + 1) % inp.len()]);
            if inside(a) {
                out.push(a);
            }
            if inside(a) != inside(b) {
                out.push(a + (b - a) * ((lim - a[axis]) / (b[axis] - a[axis])));
            }
        }
    }
    out
}

/// A shape filled: its edge (in its own space, round `mid`, which sees all of it) taken to the screen by `at`, each
/// point's colour and picture point from `paint`, in rings toward its middle (a picture bends with it) — its edge soft over
/// one pixel of the screen, as egui's own shapes are: never jagged, at rest or turning.
fn fill(p: &egui::Painter, tex: TextureId, edge: &[Pos2], mid: Pos2, rings: u32, at: &dyn Fn(Pos2) -> Pos2, paint: &dyn Fn(Pos2) -> (Color32, Pos2)) {
    let mut edge = edge.to_vec();
    edge.dedup_by(|a, b| (*a - *b).length_sq() < 1e-10);
    while edge.len() > 2 && (edge[0] - edge[edge.len() - 1]).length_sq() < 1e-10 {
        edge.pop();
    }
    let n = edge.len();
    if n < 3 {
        return;
    }
    let scr: Vec<Pos2> = edge.iter().map(|q| at(*q)).collect();
    let area: f32 = (0..n).map(|i| scr[i].x * scr[(i + 1) % n].y - scr[(i + 1) % n].x * scr[i].y).sum();
    let out = |u: Vec2| {
        let l = u.length().max(1e-6);
        vec2(u.y, -u.x) / l * area.signum()
    };
    let fw = 0.5 / p.pixels_per_point();
    let mut m = Mesh::with_texture(tex);
    let (c, u) = paint(mid);
    m.vertices.push(Vertex { pos: at(mid), uv: u, color: c });
    for k in 1..rings {
        let f = k as f32 / rings as f32;
        for e in &edge {
            let q = mid + (*e - mid) * f;
            let (c, u) = paint(q);
            m.vertices.push(Vertex { pos: at(q), uv: u, color: c });
        }
    }
    let at_edge: Vec<(Color32, Pos2, Vec2)> = (0..n)
        .map(|i| {
            let v = (out(scr[i] - scr[(i + n - 1) % n]) + out(scr[(i + 1) % n] - scr[i])) * 0.5;
            let (c, u) = paint(edge[i]);
            (c, u, v / v.length_sq().max(0.25))
        })
        .collect();
    for (i, (c, u, v)) in at_edge.iter().enumerate() {
        m.vertices.push(Vertex { pos: scr[i] - *v * fw, uv: *u, color: *c });
    }
    for (i, (_, u, v)) in at_edge.iter().enumerate() {
        m.vertices.push(Vertex { pos: scr[i] + *v * fw, uv: *u, color: Color32::TRANSPARENT });
    }
    let n = n as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    for k in 0..rings {
        let (o, q) = (1 + k * n, 1 + (k + 1) * n);
        for i in 0..n {
            let j = (i + 1) % n;
            m.add_triangle(o + i, q + i, q + j);
            m.add_triangle(o + i, q + j, o + j);
        }
    }
    p.add(Shape::mesh(m));
}

// a band of light or shade across x0..x1 (its own space), from y0 (c0) to y1 (c1), fading out at its two ends
#[allow(clippy::too_many_arguments)]
fn band(p: &egui::Painter, at: &dyn Fn(Pos2) -> Pos2, x0: f32, x1: f32, e: f32, y0: f32, y1: f32, c0: Color32, c1: Color32) {
    let mut m = Mesh::default();
    for (x, k) in [(x0, 0.), (x0 + e, 1.), (x1 - e, 1.), (x1, 0.)] {
        m.colored_vertex(at(pos2(x, y0)), c0.gamma_multiply(k));
        m.colored_vertex(at(pos2(x, y1)), c1.gamma_multiply(k));
    }
    for i in [0u32, 2, 4] {
        m.add_triangle(i, i + 1, i + 3);
        m.add_triangle(i, i + 3, i + 2);
    }
    p.add(Shape::mesh(m));
}

// a picture's points for a box of the shape's space: its middle, as much as the box's shape takes (cover-fitted)
fn fit(uv: Rect, b: Rect) -> impl Fn(Pos2) -> Pos2 {
    let a = b.width() / b.height().max(1e-6);
    let (w, h) = if a >= 1. { (uv.width(), uv.height() / a) } else { (uv.width() * a, uv.height()) };
    let u = Rect::from_center_size(uv.center(), vec2(w, h));
    move |q: Pos2| u.min + (q - b.min) / b.size() * u.size()
}

// a dashed closed edge
fn dashed(p: &egui::Painter, pts: &[Pos2], col: Color32) {
    let mut l = pts.to_vec();
    l.push(pts[0]);
    p.extend(Shape::dashed_line(&l, Stroke::new(1., col), 3., 3.));
}

// the folder's back with its tab, as one edge (clockwise from the tab's top left): the tab rounded at its top left,
// sloping down to the back's top as a real one does, the back's other corners round
fn back_edge(r: Rect, s: f32, rad: f32) -> Vec<Pos2> {
    let (top, bt, tr) = (r.top() + 0.012 * s, r.top() + 0.09 * s, 0.045 * s);
    let x = r.left() + 0.4 * s;
    let arc = |c: Pos2, rr: f32, a0: f32, out: &mut Vec<Pos2>| {
        for i in 0..=8 {
            let a = (a0 + 0.25 * i as f32 / 8.) * TAU;
            out.push(c + vec2(a.cos(), a.sin()) * rr);
        }
    };
    let mut e = Vec::new();
    arc(pos2(r.left() + tr, top + tr), tr, 0.5, &mut e);
    // (the slope: an S from the tab's top down to the back's)
    let (p0, p1, p2, p3) = (pos2(x - 0.03 * s, top), pos2(x + 0.02 * s, top), pos2(x + 0.035 * s, bt), pos2(x + 0.09 * s, bt));
    for i in 0..=12 {
        let t = i as f32 / 12.;
        let u = 1. - t;
        e.push((p0.to_vec2() * u * u * u + p1.to_vec2() * 3. * u * u * t + p2.to_vec2() * 3. * u * t * t + p3.to_vec2() * t * t * t).to_pos2());
    }
    arc(pos2(r.right() - rad, bt + rad), rad, 0.75, &mut e);
    arc(r.right_bottom() - vec2(rad, rad), rad, 0., &mut e);
    arc(pos2(r.left() + rad, r.bottom() - rad), rad, 0.25, &mut e);
    fine(&e, 0.08 * s)
}

impl App {
    /// The look picked: 0 Classic, 1 Folders (none kept; on a phone Classic, as 1.6.5's), 2 CD cases.
    pub fn tiles_look(&self) -> usize {
        LOOKS.iter().position(|l| *l == self.store.get("netherflow.tiles")).unwrap_or(self.tiles_none())
    }
    // (… with none kept)
    fn tiles_none(&self) -> usize {
        !crate::phone::on() as usize
    }

    /// Settings: the Tiles row, right under Theme.
    pub fn tiles_rows(&self, out: &mut Vec<Row>) {
        if let Some(i) = out.iter().position(|r| r.label == "Theme") {
            out.insert(i + 1, Row { label: ROW, kind: Kind::Seg(LOOKS), cur: LOOKS[self.tiles_look()].to_string(), note: NOTE.to_string(), live: true, soon: vec![] });
        }
    }

    pub fn tiles_set(&mut self, _: &egui::Context, label: &str, v: &str) -> bool {
        if label != ROW {
            return false;
        }
        if LOOKS.contains(&v) {
            self.store.set("netherflow.tiles", if v == LOOKS[self.tiles_none()] { "" } else { v });
        }
        true
    }

    /// A list's first four covers (one each), as they've come, and the first one's own colour (its mean).
    pub(crate) fn covers4(&mut self, ctx: &egui::Context, songs: &[Track], room: &mut u32) -> (Vec<(TextureId, Rect)>, Option<Color32>) {
        let (mut pics, mut tone): (Vec<(TextureId, Rect)>, Option<Color32>) = (Vec::new(), None);
        for t in songs.iter().take(12) {
            crate::screen::cover(&mut self.covers, ctx, t, room);
            if let Some(pic) = crate::screen::had(&self.covers, &t.id) {
                if tone.is_none() {
                    tone = crate::screen::cover_quarters(&self.covers, &t.id).map(|q| {
                        let m = |k: usize| (q.iter().map(|c| c[k] as u32).sum::<u32>() / 4) as u8;
                        Color32::from_rgb(m(0), m(1), m(2))
                    });
                }
                if !pics.iter().any(|x| x.0 == pic.0) {
                    pics.push(pic);
                }
            }
            if pics.len() == 4 {
                break;
            }
        }
        (pics, tone)
    }

    // a folder's part of the scene this frame: where it is in the scene's picture — none till its program is made, off
    // the page, or with every cell taken
    pub(crate) fn scene_cell(&self, ctx: &egui::Context, p: &egui::Painter, r: Rect, name: &str, still: bool) -> Option<(TextureId, Rect)> {
        GPU.get()?;
        if !r.intersects(p.clip_rect()) {
            return None;
        }
        let id = canvas()?;
        let mut f = lock(&FRAME);
        let nr = ctx.cumulative_pass_nr();
        if f.nr != nr {
            let q = self.bgq();
            let g = gfx::Globals { c0: self.pal[0], c1: self.pal[1], c2: self.pal[2], f: self.fx, ink: self.pal[3], time: if still { 40. } else { self.fx_t + 40. }, bass: if still { 0. } else { self.bg_kick }, calm: still as u8 as f32, dither: 0.006, oct: q.oct, qf: q.fx, ..Default::default() };
            let cs = ((r.width() * ctx.pixels_per_point() / 16.).ceil() * 16.).clamp(64., 512.) as u32;
            (f.nr, f.cs, f.g) = (nr, cs, g);
            f.cells.clear();
            p.add(crate::smooth::callback(r.intersect(p.clip_rect()), Atlas));
        }
        let cols = ATLAS / f.cs;
        if f.cells.len() >= CELLS || f.cells.len() as u32 >= cols * cols {
            return None;
        }
        let k = f.cells.len();
        f.cells.push(part(name, k));
        let cs = f.cs as f32;
        let k = k as u32;
        Some((id, Rect::from_min_size(pos2((k % cols) as f32 * cs, (k / cols) as f32 * cs), vec2(cs, cs)) / ATLAS as f32))
    }

    /// A grid's card picture in the Folders (1) or CD cases (2) look; false: one it keeps as it was (a song's, an
    /// artist's).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tile_look(&mut self, look: usize, ctx: &egui::Context, p: &egui::Painter, th: &Th, r: Rect, card: &Card, turn: f32, room: &mut u32) -> bool {
        let own = self.folder_pic(ctx, card, look, room); // (a place's own picture, as a list's covers are: folderpics.rs)
        let (icon, count, ghost, (pics, tone)) = match &card.pic {
            _ if own.is_some() => (&icons::NOTE, None, false, own.map_or((vec![], None), |(pic, tone)| (vec![pic], Some(tone)))),
            Pic::Tile(ic, _, n, ghost) => (*ic, n.clone(), *ghost, (vec![], None)),
            Pic::List(id) => {
                let (songs, n) = self.lib.playlist(id).map_or((Vec::new(), 0), |l| (l.tracks.iter().take(12).cloned().collect::<Vec<_>>(), l.tracks.len()));
                let got = self.covers4(ctx, &songs, room);
                (&icons::NOTE, if got.0.is_empty() { Some(n.to_string()) } else { None }, false, got)
            }
            Pic::Smart(songs, n, ic, _) => {
                let got = self.covers4(ctx, songs, room);
                (*ic, if got.0.is_empty() { Some(n.to_string()) } else { None }, false, got)
            }
            Pic::Song(_) | Pic::Round(_) => return false,
        };
        let still = !crate::cursor::motion() || self.bgq().still;
        let cell = if ghost || !pics.is_empty() { None } else { self.scene_cell(ctx, p, r, &card.name, still) };
        if cell.is_some() && !still {
            ctx.request_repaint();
        }
        let hover = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| r.expand(8.).contains(at)) && self.menu.is_none() && self.ask.is_none() && !self.folderpics_open();
        // (a picture file held over it, dragged: it lifts as under the pointer, a soft ring round its front — folderpics.rs)
        let held = self.folderpics_lit(ctx, card);
        let on = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("tile-tip", &card.name, look)), hover || held, crate::cursor::secs(0.55), crate::pages::spring);
        let ring = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("tile-held", &card.name, look)), held, crate::cursor::secs(0.25), crate::pages::ease);
        // (pressed: the front swings further down, its inside lit — and the page it opens grows out of it: smooth.rs;
        // back, it shrinks into it again as the folder closes)
        let (down, up) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.primary_released()));
        let press = ctx.animate_bool_with_time(egui::Id::unique(("tile-press", &card.name, look)), hover && (down || up), crate::cursor::secs(0.16));
        let print = Print { pics: &pics, tone, cell, ring };
        let s = r.width();
        let grown = if look == 1 {
            self.folder(p, th, r, icon, count.as_deref(), ghost, &print, on, press);
            (Rect::from_min_max(pos2(r.left(), r.bottom() - 0.8 * s), r.max), 0.055 * s)
        } else {
            let disc = self.case(p, th, r, icon, count.as_deref(), ghost, &print, on, turn);
            (disc, disc.width() / 2.)
        };
        if hover && up {
            crate::smooth::grow_from(grown.0, grown.1);
        }
        true
    }

    // an icon, small (as the classic tile's)
    fn tile_icon(&mut self, p: &egui::Painter, icon: &'static icons::Icon, c: Pos2, size: f32, col: Color32) {
        self.icons.paint_w(p, icon, c, size, col, 1.3);
    }

    // a folder: its back with the tab, the papers in it, its front (lower, in front) showing the scene's part or the
    // list's covers edge to edge — tipped forward by `on` (0 to 1, a little past on the spring)
    #[allow(clippy::too_many_arguments)]
    fn folder(&mut self, p: &egui::Painter, th: &Th, r: Rect, icon: &'static icons::Icon, count: Option<&str>, ghost: bool, print: &Print, on: f32, press: f32) {
        let s = r.width();
        let rad = 0.055 * s;
        let h = 0.8; // (the front's height, in the tile's widths)
        let front = Rect::from_min_max(pos2(r.left(), r.bottom() - h * s), r.max);
        // (tipped: turned about its foot toward you — its top lower, and wider as it comes nearer)
        let tip = 0.42 * on + 0.5 * press;
        let (cx, fb) = (front.center().x, front.bottom());
        let lean = move |q: Pos2| {
            let d = fb - q.y;
            pos2(cx + (q.x - cx) * (1. + 0.16 * tip.sin() * d / (h * s)), fb - d * tip.cos())
        };
        let at = move |q: Pos2| lean(front.min + q.to_vec2() * s);
        let same = |q: Pos2| q;
        let body_top = r.top() + 0.09 * s;
        let edge = fine(&rounded(Rect::from_min_size(Pos2::ZERO, vec2(1., h)), rad / s, 8), 0.05);
        let mid = pos2(0.5, 0.5 * h);
        if ghost {
            p.rect_filled(Rect::from_min_max(pos2(r.left(), body_top), r.max), rad, Color32::from_white_alpha(5));
            let tab = Rect::from_min_max(pos2(r.left(), r.top() + 0.012 * s), pos2(r.left() + 0.4 * s, body_top));
            let back = [tab.left_bottom() + vec2(0., 0.1 * s), tab.left_top() + vec2(0., 0.04 * s), tab.left_top() + vec2(0.04 * s, 0.), tab.right_top() - vec2(0.04 * s, 0.), tab.right_top() + vec2(0., 0.04 * s), pos2(tab.right(), body_top), pos2(r.right() - rad, body_top), pos2(r.right(), body_top + rad), pos2(r.right(), body_top + 0.2 * s)];
            p.extend(Shape::dashed_line(&back, Stroke::new(1., th.ink(0.22)), 3., 3.));
            let screen: Vec<Pos2> = edge.iter().map(|q| at(*q)).collect();
            fill(p, TextureId::default(), &edge, mid, 1, &at, &|_| (Color32::from_white_alpha(8), WHITE_UV));
            dashed(p, &screen, th.ink(0.3));
            self.tile_icon(p, icon, at(pos2(0.5, 0.5 * h)), 0.26 * s, th.a);
            return;
        }
        // the back and its tab: one shape, a deep shade of the scene's colour (a list's: its first cover's own), lit from
        // its top
        let deep = print.tone.map_or(mix(mix(th.a, th.bg, 0.45), Color32::BLACK, 0.3), |c| mix(c, Color32::BLACK, 0.45));
        let (hi, lo) = (mix(deep, Color32::WHITE, 0.06), mix(deep, Color32::BLACK, 0.45));
        let bm = pos2(r.center().x, (body_top + r.bottom()) / 2.);
        fill(p, TextureId::default(), &back_edge(r, s, rad), bm, 3, &same, &|q| (mix(hi, lo, ((q.y - r.top()) / s).clamp(0., 1.)), WHITE_UV));
        let lit = |y: f32, x0: f32, x1: f32, a: u8| band(p, &same, x0, x1, 0.03 * s, y, y + 1., Color32::from_white_alpha(a), Color32::from_white_alpha(a));
        lit(r.top() + 0.012 * s, r.left() + 0.03 * s, r.left() + 0.37 * s, 34);
        lit(body_top, r.left() + 0.49 * s, r.right() - rad, 24);
        // the papers in it: hidden at rest, seen as the front tips
        for (k, (dx, dy, col)) in [(0.05, 0.2, mix(Color32::from_gray(222), deep, 0.12)), (0.1, 0.225, mix(Color32::from_gray(245), deep, 0.06))].into_iter().enumerate() {
            let sheet = Rect::from_min_max(pos2(r.left() + dx * s, r.top() + dy * s), pos2(r.right() - (0.1 - 0.04 * k as f32) * s, r.bottom() - 0.06 * s));
            p.rect_filled(sheet, 0.02 * s, col);
        }
        // its inside lit as it opens (pressed); the front's shadow on what's behind it, above its top edge
        if press > 0.01 {
            let lit = mix(th.a, Color32::WHITE, 0.5);
            band(p, &same, r.left() + 0.03 * s, r.right() - 0.03 * s, 0.1 * s, body_top + 0.02 * s, r.bottom() - 0.1 * s, Color32::TRANSPARENT, fade(lit, 0.55 * press));
        }
        band(p, &at, 0., 1., 2. * rad / s, -0.045, 0., Color32::TRANSPARENT, Color32::from_black_alpha(110));
        // the front: soft light from its top, a little darker toward its foot (as the classic tiles' sheen)
        let shade = |q: Pos2| Color32::from_gray((255. * (1. - 0.32 * (q.y / h).clamp(0., 1.).powf(1.6))) as u8);
        self.print(p, &edge, mid, h, &at, print, deep, &shade, s);
        // its lip: light along its top edge, soft under it; a fine rim
        band(p, &at, 0., 1., 2. * rad / s, 0., 0.07, Color32::from_white_alpha(40), Color32::TRANSPARENT);
        p.add(Shape::line_segment([at(pos2(rad / s, 0.)), at(pos2(1. - rad / s, 0.))], Stroke::new(1.2, Color32::from_white_alpha(90))));
        p.add(Shape::closed_line(edge.iter().map(|q| at(*q)).collect(), Stroke::new(1., Color32::from_white_alpha(22))));
        ring(p, th.a, print.ring, |d| fine(&rounded(Rect::from_min_size(Pos2::ZERO, vec2(1., h)).expand(d / s), (rad + d) / s, 8), 0.05).into_iter().map(at).collect());
        if print.pics.is_empty() {
            self.tile_icon(p, icon, at(pos2(0.5, 0.47 * h)), 0.2 * s, mix(Color32::WHITE, th.a, 0.12));
        }
        if let Some(n) = count {
            card_name(n, th.ink).size(17.).lh(19.55).paint(p, at(pos2(0.07, h - 0.04)), Align2::LEFT_BOTTOM);
        }
    }

    // what's printed on a shape (its edge in a w × h space round `mid`, taken to the screen by `at`): the scene's part, or
    // the list's covers edge to edge (one, or four in a square with a hairline between), shaded by `shade`
    #[allow(clippy::too_many_arguments)]
    fn print(&self, p: &egui::Painter, edge: &[Pos2], mid: Pos2, h: f32, at: &dyn Fn(Pos2) -> Pos2, print: &Print, deep: Color32, shade: &dyn Fn(Pos2) -> Color32, s: f32) {
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(1., h));
        if let Some((tex, uv)) = print.cell {
            // (the cell's middle, the shape's own proportion)
            let u = fit(uv, whole);
            fill(p, tex, edge, mid, 6, at, &|q| (shade(q), u(q)));
            return;
        }
        if print.pics.is_empty() {
            let (a, b) = (mix(deep, Color32::WHITE, 0.08), mix(deep, Color32::BLACK, 0.2));
            fill(p, TextureId::default(), edge, mid, 4, at, &|q| (mix(a, b, q.y / h), WHITE_UV));
            return;
        }
        fill(p, TextureId::default(), edge, mid, 1, at, &|_| (mix(deep, Color32::BLACK, 0.4), WHITE_UV));
        let g = 1.5 / s; // (the hairline between four)
        let parts: Vec<Rect> = if print.pics.len() < 4 {
            vec![whole]
        } else {
            let (cx, cy) = (0.5, h / 2.);
            vec![
                Rect::from_min_max(pos2(0., 0.), pos2(cx - g / 2., cy - g / 2.)),
                Rect::from_min_max(pos2(cx + g / 2., 0.), pos2(1., cy - g / 2.)),
                Rect::from_min_max(pos2(0., cy + g / 2.), pos2(cx - g / 2., h)),
                Rect::from_min_max(pos2(cx + g / 2., cy + g / 2.), pos2(1., h)),
            ]
        };
        for (b, &(tex, uv)) in parts.iter().zip(print.pics) {
            // (its outer sides past the shape: cut by the shape's own edge there)
            let out = Rect::from_min_max(pos2(if b.min.x <= 0. { -1. } else { b.min.x }, if b.min.y <= 0. { -1. } else { b.min.y }), pos2(if b.max.x >= 1. { 2. } else { b.max.x }, if b.max.y >= h { h + 1. } else { b.max.y }));
            let poly = clip(edge, out);
            if poly.len() < 3 {
                continue;
            }
            let c = poly.iter().fold(Vec2::ZERO, |a, q| a + q.to_vec2()) / poly.len() as f32;
            let u = fit(uv, *b);
            let a = crate::smooth::seen(tex); // (just come: fading in)
            let tex = crate::screen::level(p, tex, uv, b.width() * s);
            fill(p, tex, &fine(&poly, 0.06), c.to_pos2(), 3, at, &|q| (shade(q).gamma_multiply(a), u(q)));
        }
    }

    // a CD case: clear plastic, its hinge on the left with its clips, the disc in it printed with the scene's part (or
    // the list's covers) — turning with the tile's turn, slid out to the right by `on`
    #[allow(clippy::too_many_arguments)]
    fn case(&mut self, p: &egui::Painter, th: &Th, r: Rect, icon: &'static icons::Icon, count: Option<&str>, ghost: bool, print: &Print, on: f32, turn: f32) -> Rect {
        let s = r.width();
        let rad = 0.03 * s;
        let hinge = 0.085 * s;
        // the case's back: dark clear plastic, its tray's frame
        p.rect_filled(r, rad, fade(mix(th.bg, Color32::BLACK, 0.55), 0.82));
        let tray = Rect::from_min_max(pos2(r.left() + hinge + 0.015 * s, r.top() + 0.035 * s), pos2(r.right() - 0.035 * s, r.bottom() - 0.035 * s));
        p.rect_stroke(tray, 0.02 * s, Stroke::new(1., Color32::from_white_alpha(26)), egui::StrokeKind::Inside);
        let dr = 0.5 * tray.height() - 0.01 * s;
        let c = pos2(tray.center().x + 0.13 * s * on, tray.center().y);
        let p = &crate::ui::whole(p, r, r.union(Rect::from_center_size(c, Vec2::splat(2. * dr)))); // (the disc slid out: whole at the list's edge — ui.rs)
        if ghost {
            let pts: Vec<Pos2> = (0..72).map(|i| c + Vec2::angled(i as f32 / 72. * TAU) * dr * 0.96).collect();
            dashed(p, &pts, th.ink(0.3));
            self.tile_icon(p, icon, c, 0.24 * s, th.a);
        } else {
            // the disc: printed edge to edge, turning
            let shadow: Vec<Pos2> = (0..96).map(|i| pos2(0.5, 0.5) + Vec2::angled(i as f32 / 96. * TAU) * 0.5).collect();
            fill(p, TextureId::default(), &shadow, pos2(0.5, 0.5), 1, &|q: Pos2| c + vec2(0., 0.015 * s) + (q - pos2(0.5, 0.5)) * 2. * dr, &|_| (Color32::from_black_alpha(70), WHITE_UV));
            let spin = turn * 0.35;
            let (cs, sn) = (spin.cos(), spin.sin());
            let at = move |q: Pos2| {
                let d = (q - pos2(0.5, 0.5)) * 2. * dr;
                c + vec2(d.x * cs - d.y * sn, d.x * sn + d.y * cs)
            };
            let deep = print.tone.map_or(mix(mix(th.a, th.bg, 0.45), Color32::BLACK, 0.3), |c| mix(c, Color32::BLACK, 0.45));
            let shade = |q: Pos2| Color32::from_gray((255. * (1. - 0.18 * q.y)) as u8);
            self.print(p, &shadow, pos2(0.5, 0.5), 1., &at, print, deep, &shade, 2. * dr);
            if print.pics.is_empty() {
                self.tile_icon(p, icon, c - vec2(0., 0.55 * dr), 0.15 * s, mix(Color32::WHITE, th.a, 0.12));
            }
            // its clear rim, its hub ring and the dark hole
            p.circle_stroke(c, dr - 0.5, Stroke::new(1., Color32::from_white_alpha(60)));
            p.circle_stroke(c, dr * 0.96, Stroke::new(1.5, Color32::from_white_alpha(22)));
            p.circle_filled(c, 0.21 * dr, Color32::from_black_alpha(60));
            p.circle_stroke(c, 0.21 * dr, Stroke::new(1., Color32::from_white_alpha(90)));
            p.circle_stroke(c, 0.15 * dr, Stroke::new(1., Color32::from_white_alpha(40)));
            p.circle_filled(c, 0.085 * dr, mix(th.bg, Color32::BLACK, 0.7));
            p.circle_stroke(c, 0.085 * dr, Stroke::new(1., Color32::from_white_alpha(35)));
        }
        // the plastic over it: the hinge and its clips, a soft sheen across, its bright edges
        let hs = Rect::from_min_max(r.min, pos2(r.left() + hinge, r.bottom()));
        p.add(egui::epaint::RectShape::filled(hs, egui::CornerRadius { nw: (rad) as u8, sw: (rad) as u8, ne: 0, se: 0 }, Color32::from_white_alpha(12)));
        p.vline(hs.right(), r.top() + 1.0..=r.bottom() - 1.0, Stroke::new(1., Color32::from_white_alpha(50)));
        p.vline(hs.left() + 0.035 * s, r.top() + 1.0..=r.bottom() - 1.0, Stroke::new(1., Color32::from_white_alpha(22)));
        for y in [r.top() + 0.05 * s, r.bottom() - 0.15 * s] {
            let clip = Rect::from_min_size(pos2(hs.left() + 0.018 * s, y), vec2(0.05 * s, 0.1 * s));
            p.rect_filled(clip, 0.012 * s, Color32::from_white_alpha(30));
            p.rect_stroke(clip, 0.012 * s, Stroke::new(1., Color32::from_white_alpha(80)), egui::StrokeKind::Inside);
        }
        let mut m = Mesh::default();
        for (k, a) in [(0.32, 0u8), (0.47, 26), (0.6, 0)] {
            m.colored_vertex(r.min + vec2(k * s, 0.), Color32::from_white_alpha(a));
            m.colored_vertex(r.min + vec2(0., k * s), Color32::from_white_alpha(a));
        }
        for i in [0u32, 2] {
            m.add_triangle(i, i + 1, i + 3);
            m.add_triangle(i, i + 3, i + 2);
        }
        p.add(Shape::mesh(m));
        p.rect_stroke(r, rad, Stroke::new(1., Color32::from_white_alpha(95)), egui::StrokeKind::Inside);
        p.rect_stroke(r.shrink(2.), rad, Stroke::new(1., Color32::from_white_alpha(20)), egui::StrokeKind::Inside);
        ring(p, th.a, print.ring, |d| rounded(r.expand(d), rad + d, 8));
        if let Some(n) = count {
            card_name(n, th.ink).size(17.).lh(19.55).paint(p, pos2(r.left() + hinge + 0.05 * s, r.bottom() - 0.04 * s), Align2::LEFT_BOTTOM);
        }
        Rect::from_center_size(c, vec2(2. * dr, 2. * dr)) // (the disc: what it opens grows out of it)
    }
}

// what a front or a disc shows: a list's covers (and the first one's colour), or the scene's part
struct Print<'a> {
    pics: &'a [(TextureId, Rect)],
    tone: Option<Color32>,
    cell: Option<(TextureId, Rect)>,
    ring: f32, // (a picture file held over it, 0 to 1: its soft ring — folderpics.rs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_folder_its_own_part_of_the_scene_inside_it_and_edges_cut_right() {
        let (a, b, c) = (part("Explore", 0), part("Explore", 0), part("Podcasts", 1));
        assert_eq!(a, b);
        assert_ne!(a, c);
        for name in ["Explore", "Podcasts", "Audiobooks", "Live concerts", "Radio", "Liked songs", "Downloads", "Your stats", "A", "Road songs"] {
            let [x, y, w, t] = part(name, name.len());
            assert!(x.abs() + w.abs() / 2. <= 8. / 9. + 1e-4 && y.abs() + w.abs() / 2. <= 0.5 + 1e-4 && t >= 2., "{name}: its part inside the window, its haze in");
        }
        // (the cells' program: sound WGSL, or the app would stop the moment a folder is first shown)
        let src = format!("{}{CELLS_WGSL}", gfx::HEAD);
        let m = wgpu::naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
        wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::all()).validate(&m).unwrap();
        // (a rounded front cut in quarters: each inside its box, and together as big as it)
        let edge = rounded(Rect::from_min_size(Pos2::ZERO, vec2(1., 0.8)), 0.05, 8);
        let area = |p: &[Pos2]| (0..p.len()).map(|i| p[i].x * p[(i + 1) % p.len()].y - p[(i + 1) % p.len()].x * p[i].y).sum::<f32>() / 2.;
        let quarters: f32 = [(0., 0.), (0.5, 0.), (0., 0.4), (0.5, 0.4)].iter().map(|&(x, y)| area(&clip(&edge, Rect::from_min_size(pos2(x, y), vec2(0.5, 0.4))))).sum();
        assert!((quarters - area(&edge)).abs() < 1e-4);
        assert_eq!(LOOKS[1], "Folders"); // (none kept: Folders)
    }
}
