// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Redline's race on the graphics card (wgsl/race.wgsl, wgsl/race-post.wgsl): its programs and its own pictures, made once
// on the loader's thread (the page's worker: making them froze the page for a second); a circuit's scenery and each car
// put on the card as they come; then each frame as three.js's composer draws the page's race — the scene four samples a
// pixel into a half-float picture (the sky, the scenery, the trees, the cars, then what's see-through and what glows),
// the bloom (only lights: the brightest, blurred five times over, each wider), the lens (speed blur, colour fringes,
// vignette, grain), ACES and the screen's colours, the page's darkening over it — into the backdrop's own picture
// (gfx.rs), faded in over what was there.
use super::glb::{Model, CV};
use super::paint::{self, Img};
use super::world::{Tree, World, TV, V};
use eframe::egui_wgpu::wgpu;
use std::sync::Mutex;
use wgpu::util::DeviceExt;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const OUT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm; // (the backdrop's picture: gfx.rs)
const INFO: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm; // (beside the scene: how smooth a wet surface is, a car)
const SAMPLES: u32 = 4;
pub const SCENE: &str = include_str!("../wgsl/race.wgsl");
pub const POST: &str = include_str!("../wgsl/race-post.wgsl");
const SLOT: u64 = 256; // (one step of a uniform read at an offset)
const PIECES: usize = 64; // (the cars' bodies and wheels, at most)
const GLOWS: usize = 40000;
const FXS: usize = 8192;
const KERNELS: [f32; 5] = [6., 10., 14., 18., 22.]; // (UnrealBloomPass's)
const FACTORS: [f32; 5] = [1., 0.55, 0.2, 0.06, 0.015]; // (the page's: a tight glow)

/// What every program reads each frame (F in race.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FrameU {
    pub vp: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    pub cam: [f32; 4],   // (w: the clock, s)
    pub right: [f32; 4], // (w: the light strips' strength)
    pub up: [f32; 4],    // (w: their dashes' scroll)
    pub fwd: [f32; 4],   // (w: tan of half the view's height)
    pub res: [f32; 4],   // (the picture's width and height, the points' scale and the smoke's)
    pub lamps: [[f32; 4]; 6],
    pub beam_p: [f32; 4], // (the hero's headlights: where, and w: on)
    pub beam_d: [f32; 4],
    pub pal_a: [f32; 4],
    pub pal_b: [f32; 4],
    pub cover: [f32; 4], // (the map's corner and size: the ground's colours)
}

/// A car's body or one of its wheels, this frame (P in race.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct PieceU {
    model: [[f32; 4]; 4],
    paint: [f32; 4],
    glow: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct MatU {
    base: [f32; 4],
    emis: [f32; 4],
    pbr: [f32; 4],
    more: [f32; 4],
    tt: [[f32; 4]; 4],
    tr: [[f32; 4]; 4],
}

/// A glow, a person in the crowd or a puff of smoke: where; 0 a sprite (its size in metres), 1 a point (three's points:
/// its size by how far), 2 smoke; its size; fogged (1) or not; its colour and how much.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Glow {
    pub p: [f32; 3],
    pub kind: f32,
    pub size: [f32; 2],
    pub fog: f32,
    pub _p: f32,
    pub c: [f32; 4],
}

/// A corner of a trail (0), a light's reflection on the wet road or a headlight's beam in the haze (1), a car's shadow (2) or
/// its headlights' pool on the road (3).
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Fx {
    pub p: [f32; 3],
    pub kind: f32,
    pub c: [f32; 4],
    pub uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct PostU {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
    m: [[f32; 4]; 4],
}

/// A car to draw: which model, where (its matrix), its wheels', a twin's paint (w 1), its tail lights' glow.
pub struct DrawCar {
    pub model: usize,
    pub m: [[f32; 4]; 4],
    pub wheels: Vec<[[f32; 4]; 4]>,
    pub paint: [f32; 4],
    pub glow: f32,
}

/// The lens and the bloom this frame.
#[derive(Clone, Copy, Default)]
pub struct Lens {
    pub bloom: f32,
    pub blur: f32,
    pub ca: f32,
    pub time: f32,
    pub flash: f32,
}

/// Everything a frame draws.
pub struct Scene {
    pub size: [u32; 2],
    pub f: FrameU,
    pub cars: Vec<DrawCar>,
    pub add: Vec<Glow>,
    pub alpha: Vec<Glow>,
    pub fx_add: Vec<Fx>,
    pub fx_alpha: Vec<Fx>,
    pub lens: Lens,
    pub fade: f32,
    pub fresh: bool, // (false: the last picture again, fading out)
}

/// A circuit's scenery on the card.
pub struct Circuit {
    v: wgpu::Buffer,
    i: wgpu::Buffer,
    n: u32,
    fence: std::ops::Range<u32>,
    trees: [(wgpu::Buffer, Vec<Grove>); 2],
    g: wgpu::BindGroup,
}

/// The trees standing in one square of the ground (one kind's, side by side in its buffer), and the box round all of them.
pub struct Grove {
    pub range: std::ops::Range<u32>,
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

/// How far a tree's shape reaches from where it stands, at size 1: across (any way it's turned), down and up.
pub fn reach(shape: &[TV]) -> [f32; 3] {
    shape.iter().fold([0., f32::INFINITY, f32::NEG_INFINITY], |r, v| [r[0].max(v.p[0].hypot(v.p[2])), r[1].min(v.p[1]), r[2].max(v.p[1])])
}

/// One kind's trees cut into groves, a square of the ground each (squares in Z order, so neighbours sit side by side in
/// the buffer): the trees in that order, and the groves. Each grove's box holds every one of its trees whole.
pub fn groves(trees: &[Tree], reach: [f32; 3]) -> (Vec<Tree>, Vec<Grove>) {
    const SQUARE: f32 = 96.; // (metres)
    let (x0, z0) = trees.iter().fold((f32::INFINITY, f32::INFINITY), |m, t| (m.0.min(t.p[0]), m.1.min(t.p[2])));
    let spread = |v: u32| (0..16).fold(0u64, |k, b| k | (((v as u64 >> b) & 1) << (2 * b)));
    let key = |t: &Tree| spread(((t.p[0] - x0) / SQUARE) as u32) | spread(((t.p[2] - z0) / SQUARE) as u32) << 1;
    let mut sorted = trees.to_vec();
    sorted.sort_by_key(key);
    let mut out: Vec<Grove> = Vec::new();
    for (i, t) in sorted.iter().enumerate() {
        let (r, m) = (reach[0] * t.s[0].max(t.s[2]) + 0.05, 0.05);
        let (lo, hi) = ([t.p[0] - r, t.p[1] + reach[1] * t.s[1] - m, t.p[2] - r], [t.p[0] + r, t.p[1] + reach[2] * t.s[1] + m, t.p[2] + r]);
        match out.last_mut() {
            Some(g) if i > 0 && key(&sorted[i - 1]) == key(t) => {
                g.range.end += 1;
                g.lo = std::array::from_fn(|k| g.lo[k].min(lo[k]));
                g.hi = std::array::from_fn(|k| g.hi[k].max(hi[k]));
            }
            _ => out.push(Grove { range: i as u32..i as u32 + 1, lo, hi }),
        }
    }
    (sorted, out)
}

/// The view's six sides (its left, right, bottom, top, near and far), from its matrix: inside is where each is ≥ 0.
pub fn sides(vp: &[[f32; 4]; 4]) -> [[f32; 4]; 6] {
    let row = |r: usize| [vp[0][r], vp[1][r], vp[2][r], vp[3][r]];
    let (x, y, z, w) = (row(0), row(1), row(2), row(3));
    let add = |a: [f32; 4], b: [f32; 4], k: f32| [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k, a[3] + b[3] * k];
    [add(w, x, 1.), add(w, x, -1.), add(w, y, 1.), add(w, y, -1.), add(w, z, -1.), z] // (the depth reversed: near at z = w, far at 0)
}

/// Whether any of a box can be in the view (false only when it's wholly outside one of its sides).
pub fn seen(s: &[[f32; 4]; 6], lo: [f32; 3], hi: [f32; 3]) -> bool {
    s.iter().all(|p| p[0] * if p[0] > 0. { hi[0] } else { lo[0] } + p[1] * if p[1] > 0. { hi[1] } else { lo[1] } + p[2] * if p[2] > 0. { hi[2] } else { lo[2] } + p[3] >= 0.)
}

/// The trees the last frame drew, and how many there are (race.rs's log).
pub static TREES: [std::sync::atomic::AtomicU32; 2] = [std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0)];

/// A car's shape on the card: its parts (material, wheel, first index, how many, see-through) and materials.
pub struct Car {
    v: wgpu::Buffer,
    i: wgpu::Buffer,
    parts: Vec<(usize, Option<usize>, u32, u32, bool)>,
    mats: Vec<wgpu::BindGroup>,
}

struct Targets {
    size: [u32; 2],
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    hdr: wgpu::TextureView,
    info_msaa: wgpu::TextureView,
    info: wgpu::TextureView,
    mixed: wgpu::TextureView,
    bright: wgpu::TextureView,
    mips: Vec<([u32; 2], wgpu::TextureView, wgpu::TextureView)>, // (each blur's size, its across and its down pictures)
    g_bright: wgpu::BindGroup,
    g_blur: Vec<wgpu::BindGroup>,
    g_comp: wgpu::BindGroup,
    g_final: wgpu::BindGroup,
}

/// The race's programs and pictures, made once.
pub struct Gpu {
    dev: wgpu::Device,
    q: wgpu::Queue,
    fl: wgpu::BindGroupLayout,
    ml: wgpu::BindGroupLayout,
    xl: wgpu::BindGroupLayout,
    sky: wgpu::RenderPipeline,
    pre: wgpu::RenderPipeline,
    world: wgpu::RenderPipeline,
    fence: wgpu::RenderPipeline,
    tree: wgpu::RenderPipeline,
    car: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    glow_add: wgpu::RenderPipeline,
    glow_alpha: wgpu::RenderPipeline,
    fx_add: wgpu::RenderPipeline,
    fx_alpha: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    comp: wgpu::RenderPipeline,
    fin: wgpu::RenderPipeline,
    fbuf: wgpu::Buffer,
    pbuf: wgpu::Buffer,
    g_piece: wgpu::BindGroup,
    xbuf: wgpu::Buffer,
    gbuf: wgpu::Buffer,
    xfx: wgpu::Buffer,
    rep: wgpu::Sampler,
    lin: wgpu::Sampler,
    own: [wgpu::TextureView; 5], // (asphalt, asphalt without lines, wet, detail, the gantry's sign)
    white: wgpu::TextureView,
    flat: wgpu::TextureView,
    dfg: wgpu::TextureView, // (three's table of how surfaces shine: dfg.rs)
    shapes: [(wgpu::Buffer, u32); 2],
    reach: [[f32; 3]; 2],
    t: Mutex<Option<Targets>>,
    was: Mutex<Was>,
}

/// The last frame's camera (its matrix, where it was and its clock, which way it looked), for the lens's motion blur; and
/// what the lens was last given (its look from this view into the last frame's picture; tan of half the view's height,
/// how long the shutter's open over the time between the frames).
#[derive(Default)]
struct Was {
    vp: Option<[[f32; 4]; 4]>,
    cam: [f32; 4],
    fwd: [f32; 4],
    m: [[f32; 4]; 4],
    c: [f32; 4],
}

// (a times b, both by columns)
fn mul4(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    std::array::from_fn(|j| std::array::from_fn(|i| (0..4).map(|k| a[k][i] * b[j][k]).sum()))
}

fn tex_e(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    }
}
fn sampler_e(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None }
}
fn uniform_e(binding: u32, dynamic: bool, size: usize) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: wgpu::BufferSize::new(size as u64) },
        count: None,
    }
}

const V_ATTRS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Float32, 5 => Float32];
const TV_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
const TREE_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
const CV_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
const GLOW_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
const FX_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x2];

fn layout(stride: usize, step: wgpu::VertexStepMode, attributes: &[wgpu::VertexAttribute]) -> Option<wgpu::VertexBufferLayout<'_>> {
    Some(wgpu::VertexBufferLayout { array_stride: stride as u64, step_mode: step, attributes })
}

const fn blend(dst: wgpu::BlendFactor) -> wgpu::BlendState {
    // (three.js's: the colour by its alpha over what's there — or added, for what glows)
    wgpu::BlendState {
        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: dst, operation: wgpu::BlendOperation::Add },
        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
    }
}
const OVER: wgpu::BlendState = blend(wgpu::BlendFactor::OneMinusSrcAlpha);
const ADD: wgpu::BlendState = blend(wgpu::BlendFactor::One);

#[allow(clippy::too_many_arguments)]
fn pipe(dev: &wgpu::Device, pl: &wgpu::PipelineLayout, m: &wgpu::ShaderModule, vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>], format: wgpu::TextureFormat, samples: u32, blend: Option<wgpu::BlendState>, depth: Option<(bool, wgpu::CompareFunction)>) -> wgpu::RenderPipeline {
    let scene = samples == SAMPLES;
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(pl),
        vertex: wgpu::VertexState { module: m, entry_point: Some(vs), buffers, compilation_options: Default::default() },
        primitive: wgpu::PrimitiveState::default(), // (nothing culled: walls, fences and strips are seen from both sides)
        depth_stencil: depth.map(|(write, cmp)| wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() }),
        multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
        // (fs_depth: nearest depth only, no colour — the scenery's first pass. The scene's own: its picture's alpha how far
        // each pixel is, and beside it how smooth a wet surface is and whether it's a car — written by what's solid only)
        fragment: Some(wgpu::FragmentState {
            module: m,
            entry_point: Some(fs),
            targets: &[
                Some(wgpu::ColorTargetState { format, blend, write_mask: if fs == "fs_depth" { wgpu::ColorWrites::empty() } else if scene && blend.is_some() { wgpu::ColorWrites::COLOR } else { wgpu::ColorWrites::ALL } }),
                Some(wgpu::ColorTargetState { format: INFO, blend: None, write_mask: if fs == "fs_depth" || blend.is_some() { wgpu::ColorWrites::empty() } else { wgpu::ColorWrites::ALL } }),
            ][..if scene { 2 } else { 1 }],
            compilation_options: Default::default(),
        }),
        multiview_mask: None,
        cache: None,
    })
}

// a picture on the card, with its smaller copies (a colour's averaged as light)
fn picture(dev: &wgpu::Device, q: &wgpu::Queue, img: &Img, srgb: bool) -> wgpu::TextureView {
    let chain = paint::mips(img, srgb);
    let data: Vec<u8> = chain.iter().flat_map(|m| m.rgba.iter().copied()).collect();
    dev.create_texture_with_data(
        q,
        &wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: img.w, height: img.h, depth_or_array_layers: 1 },
            mip_level_count: chain.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &data,
    )
    .create_view(&wgpu::TextureViewDescriptor::default())
}

fn target(dev: &wgpu::Device, size: [u32; 2], format: wgpu::TextureFormat, samples: u32) -> wgpu::TextureView {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
    .create_view(&wgpu::TextureViewDescriptor::default())
}

fn buffer<T: bytemuck::Pod>(dev: &wgpu::Device, data: &[T], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    // (never empty: a buffer of nothing can't be bound)
    let bytes: &[u8] = bytemuck::cast_slice(data);
    let pad = [0u8; 64];
    dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: if bytes.is_empty() { &pad } else { bytes }, usage })
}

impl Gpu {
    pub fn new(dev: wgpu::Device, q: wgpu::Queue) -> Gpu {
        let fl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("race"),
            entries: &[uniform_e(0, false, std::mem::size_of::<FrameU>()), sampler_e(1), tex_e(2), tex_e(3), tex_e(4), tex_e(5), tex_e(6), tex_e(7), sampler_e(8), tex_e(9)],
        });
        let pl_ = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("race piece"), entries: &[uniform_e(0, true, std::mem::size_of::<PieceU>())] });
        let ml = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("race material"), entries: &[uniform_e(0, false, std::mem::size_of::<MatU>()), tex_e(1), tex_e(2), tex_e(3), tex_e(4)] });
        let xl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("race post"),
            entries: &[uniform_e(0, true, std::mem::size_of::<PostU>()), sampler_e(1), tex_e(2), tex_e(3), tex_e(4), tex_e(5), tex_e(6), tex_e(7), tex_e(8)],
        });
        let scene_l = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&fl)], immediate_size: 0 });
        let car_l = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&fl), Some(&pl_), Some(&ml)], immediate_size: 0 });
        let post_l = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&xl)], immediate_size: 0 });
        let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("race"), source: wgpu::ShaderSource::Wgsl(SCENE.into()) });
        let pm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("race post"), source: wgpu::ShaderSource::Wgsl(POST.into()) });
        use wgpu::CompareFunction::{Greater, GreaterEqual};
        use wgpu::VertexStepMode::{Instance, Vertex};
        let (solid, see, laid) = (Some((true, Greater)), Some((false, Greater)), Some((false, GreaterEqual))); // (laid: drawn where its depth's laid already, or nothing's there)
        let vl = [layout(std::mem::size_of::<V>(), Vertex, &V_ATTRS)];
        let tl = [layout(std::mem::size_of::<TV>(), Vertex, &TV_ATTRS), layout(std::mem::size_of::<Tree>(), Instance, &TREE_ATTRS)];
        let cl = [layout(std::mem::size_of::<CV>(), Vertex, &CV_ATTRS)];
        let gl = [layout(std::mem::size_of::<Glow>(), Instance, &GLOW_ATTRS)];
        let xfl = [layout(std::mem::size_of::<Fx>(), Vertex, &FX_ATTRS)];
        let sp = |vs, fs, b: &[Option<wgpu::VertexBufferLayout>], bl, d| pipe(&dev, &scene_l, &sm, vs, fs, b, HDR, SAMPLES, bl, d);
        // (the scenery: its depth first, then each pixel shaded once, for its nearest surface only; the trees as they come
        // (their thousands of small shapes cost more to draw twice than a depth pass saves); the sky last, only where
        // nothing's drawn — the same picture as drawing them over each other)
        let sky = sp("vs_sky", "fs_sky", &[], None, laid);
        let pre = sp("vs_world", "fs_depth", &vl, None, solid);
        let world = sp("vs_world", "fs_world", &vl, None, laid);
        let fence = sp("vs_world", "fs_fence", &vl, None, solid);
        let tree = sp("vs_tree", "fs_world", &tl, None, solid);
        let glow_add = sp("vs_glow", "fs_glow", &gl, Some(ADD), see);
        let glow_alpha = sp("vs_glow", "fs_glow", &gl, Some(OVER), see);
        let fx_add = sp("vs_fx", "fs_fx", &xfl, Some(ADD), see);
        let fx_alpha = sp("vs_fx", "fs_fx", &xfl, Some(OVER), see);
        let car = pipe(&dev, &car_l, &sm, "vs_car", "fs_car", &cl, HDR, SAMPLES, None, solid);
        let glass = pipe(&dev, &car_l, &sm, "vs_car", "fs_glass", &cl, HDR, SAMPLES, Some(OVER), solid);
        let pp = |fs, format, bl| pipe(&dev, &post_l, &pm, "vs", fs, &[], format, 1, bl, None);
        let (bright, blur, comp, fin) = (pp("fs_bright", HDR, None), pp("fs_blur", HDR, None), pp("fs_comp", HDR, None), pp("fs_final", OUT, Some(OVER)));
        let fbuf = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("race frame"), size: std::mem::size_of::<FrameU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let pbuf = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("race pieces"), size: PIECES as u64 * SLOT, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let xbuf = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("race post"), size: 16 * SLOT, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let gbuf = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("race glows"), size: (GLOWS * std::mem::size_of::<Glow>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let xfx = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("race fx"), size: (FXS * std::mem::size_of::<Fx>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let g_piece = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pl_,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &pbuf, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<PieceU>() as u64) }) }],
        });
        let rep = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("race repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8, // (the page's)
            ..Default::default()
        });
        let lin = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("race clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let own = [
            picture(&dev, &q, &paint::asphalt(true), true),
            picture(&dev, &q, &paint::asphalt(false), true),
            picture(&dev, &q, &paint::wet(), false),
            picture(&dev, &q, &paint::detail(), false),
            picture(&dev, &q, &paint::sign(), true),
        ];
        let one = |px: [u8; 4], srgb| picture(&dev, &q, &Img { w: 1, h: 1, rgba: px.to_vec() }, srgb);
        let (white, flat) = (one([255; 4], false), one([128, 128, 255, 255], false));
        let dfg = dev
            .create_texture_with_data(
                &q,
                &wgpu::TextureDescriptor {
                    label: Some("race dfg"),
                    size: wgpu::Extent3d { width: 16, height: 16, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rg16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                bytemuck::cast_slice(&super::dfg::DFG),
            )
            .create_view(&wgpu::TextureViewDescriptor::default());
        let made = super::world::tree_shapes();
        let reach = [reach(&made[0]), reach(&made[1])];
        let shapes = made.map(|s| (buffer(&dev, &s, wgpu::BufferUsages::VERTEX), s.len() as u32));
        Gpu { fl, ml, xl, sky, pre, world, fence, tree, car, glass, glow_add, glow_alpha, fx_add, fx_alpha, bright, blur, comp, fin, fbuf, pbuf, g_piece, xbuf, gbuf, xfx, rep, lin, own, white, flat, dfg, shapes, reach, t: Mutex::new(None), was: Mutex::new(Was::default()), dev, q }
    }

    /// A circuit's scenery, its ground's colours (the map's), on the card.
    pub fn circuit(&self, w: &World, cover: &Img) -> Circuit {
        let cover = picture(&self.dev, &self.q, cover, true);
        let o = &self.own;
        let g = self.dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("race circuit"),
            layout: &self.fl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.fbuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.rep) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&o[0]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&o[1]) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&o[2]) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&o[3]) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&cover) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&o[4]) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(&self.lin) },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&self.dfg) },
            ],
        });
        Circuit {
            v: buffer(&self.dev, &w.verts, wgpu::BufferUsages::VERTEX),
            i: buffer(&self.dev, &w.idx, wgpu::BufferUsages::INDEX),
            n: w.idx.len() as u32,
            fence: w.fence.clone(),
            trees: std::array::from_fn(|k| {
                let (sorted, gs) = groves(&w.trees[k], self.reach[k]);
                (buffer(&self.dev, &sorted, wgpu::BufferUsages::VERTEX), gs)
            }),
            g,
        }
    }

    /// A car on the card: its shape and pictures taken from the model (what's left of it: its lamps, wheels, size).
    pub fn car(&self, m: &mut Model) -> Car {
        let texs: Vec<wgpu::TextureView> = std::mem::take(&mut m.texs).into_iter().map(|t| picture(&self.dev, &self.q, &Img { w: t.w, h: t.h, rgba: t.rgba }, t.srgb)).collect();
        let mats = m
            .mats
            .iter()
            .map(|mt| {
                let mut u = MatU {
                    base: mt.base,
                    emis: [mt.emissive[0], mt.emissive[1], mt.emissive[2], mt.spec],
                    pbr: [mt.metal, mt.rough, mt.clearcoat, mt.cc_rough],
                    more: [mt.normal, mt.paint as u8 as f32, mt.rear as u8 as f32, mt.double as u8 as f32],
                    ..Default::default()
                };
                let mut views: [&wgpu::TextureView; 4] = [&self.white, &self.white, &self.flat, &self.white];
                for (k, t) in mt.tex.iter().enumerate() {
                    match t.and_then(|(s, x)| Some((texs.get(s)?, x))) {
                        Some((v, x)) => {
                            views[k] = v;
                            u.tt[k] = [x[0], x[1], x[2], x[3]];
                            u.tr[k] = [x[4], x[5], 1., 0.];
                        }
                        None => (u.tt[k], u.tr[k]) = ([0., 0., 1., 1.], [1., 0., 0., 0.]),
                    }
                }
                let ub = buffer(&self.dev, &[u], wgpu::BufferUsages::UNIFORM);
                self.dev.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &self.ml,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(views[0]) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(views[1]) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(views[2]) },
                        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(views[3]) },
                    ],
                })
            })
            .collect();
        let car = Car {
            v: buffer(&self.dev, &m.verts, wgpu::BufferUsages::VERTEX),
            i: buffer(&self.dev, &m.idx, wgpu::BufferUsages::INDEX),
            parts: m.parts.iter().map(|p| (p.mat, p.wheel, p.first, p.count, m.mats[p.mat].blend)).collect(),
            mats,
        };
        (m.verts, m.idx) = (Vec::new(), Vec::new());
        car
    }

    // (the pictures a frame is drawn through, the race's own size)
    fn fit(&self, size: [u32; 2]) -> std::sync::MutexGuard<'_, Option<Targets>> {
        let mut t = self.t.lock().unwrap_or_else(|e| e.into_inner());
        if t.as_ref().is_some_and(|t| t.size == size) {
            return t;
        }
        let d = &self.dev;
        let (msaa, depth, hdr, mixed) = (target(d, size, HDR, SAMPLES), target(d, size, DEPTH, SAMPLES), target(d, size, HDR, 1), target(d, size, HDR, 1));
        let (info_msaa, info) = (target(d, size, INFO, SAMPLES), target(d, size, INFO, 1));
        let half = |s: [u32; 2]| [((s[0] as f32 / 2.).round() as u32).max(1), ((s[1] as f32 / 2.).round() as u32).max(1)];
        let b0 = half(size);
        let bright = target(d, b0, HDR, 1);
        let mut mips = Vec::new();
        let mut s = b0;
        for _ in 0..5 {
            mips.push((s, target(d, s, HDR, 1), target(d, s, HDR, 1)));
            s = half(s);
        }
        let group = |v: [&wgpu::TextureView; 6]| {
            let x = &info;
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.xl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.xbuf, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<PostU>() as u64) }) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.lin) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(v[0]) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(v[1]) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(v[2]) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(v[3]) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(v[4]) },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(v[5]) },
                    wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(x) },
                ],
            })
        };
        let one = |v: &wgpu::TextureView| group([v, v, v, v, v, v]);
        let mut g_blur = Vec::new();
        for i in 0..5 {
            g_blur.push(one(if i == 0 { &bright } else { &mips[i - 1].2 }));
            g_blur.push(one(&mips[i].1));
        }
        let g_comp = group([&hdr, &mips[0].2, &mips[1].2, &mips[2].2, &mips[3].2, &mips[4].2]);
        let (g_bright, g_final) = (one(&hdr), one(&mixed));
        *t = Some(Targets { size, msaa, depth, hdr, info_msaa, info, mixed, bright, mips, g_bright, g_blur, g_comp, g_final });
        t
    }

    /// A frame drawn: the race into its own pictures, then into `out` (the backdrop's picture), over what's there.
    pub fn draw(&self, enc: &mut wgpu::CommandEncoder, c: &Circuit, cars: &[Car], s: &Scene, out: &wgpu::TextureView) {
        let q = &self.q;
        if !s.fresh && self.t.lock().map_or(true, |t| t.as_ref().is_none_or(|t| t.size != s.size)) {
            return; // (no last picture of this size to fade out)
        }
        let guard = self.fit(s.size);
        let Some(t) = guard.as_ref() else { return };
        // the post passes' numbers: the bright pass, each blur, the bloom's sum, the lens
        let mut post = vec![PostU::default(); 13];
        post[0].a = [1.6, 0.01, 0., 0.]; // (UnrealBloomPass's threshold and its smoothing)
        for (i, (size, ..)) in t.mips.iter().enumerate() {
            let inv = [1. / size[0] as f32, 1. / size[1] as f32];
            post[1 + 2 * i] = PostU { a: [inv[0], inv[1], 1., 0.], b: [KERNELS[i], 0., 0., 0.], ..Default::default() };
            post[2 + 2 * i] = PostU { a: [inv[0], inv[1], 0., 1.], b: [KERNELS[i], 0., 0., 0.], ..Default::default() };
        }
        // (the wet road's mirror: tan of half the view's height, up in the view's own axes; the view's axes to the world's)
        let v = &s.f.view;
        let mut back = [[0f32; 4]; 4];
        for i in 0..3 {
            for j in 0..3 {
                back[j][i] = v[i][j];
            }
            back[3][i] = -(0..3).map(|k| v[i][k] * v[3][k]).sum::<f32>();
        }
        back[3][3] = 1.;
        post[11] = PostU { a: [s.lens.bloom, s.f.fwd[3], 0., 0.], b: [FACTORS[0], FACTORS[1], FACTORS[2], FACTORS[3]], c: [FACTORS[4], 0., 0., 0.], d: [v[1][0], v[1][1], v[1][2], 0.], ..Default::default() };
        // (the lens's motion blur: this view into the last frame's picture, and how long the shutter's open — the old
        // blur's strength, as long as the camera moved as a camera does; a cut to another shot, none)
        let mut was = self.was.lock().unwrap_or_else(|e| e.into_inner());
        if s.fresh {
            let dt = s.f.cam[3] - was.cam[3];
            let moved = (0..3).map(|k| (s.f.cam[k] - was.cam[k]).powi(2)).sum::<f32>().sqrt();
            let turned = (0..3).map(|k| s.f.fwd[k] * was.fwd[k]).sum::<f32>();
            let (m, k) = match was.vp {
                Some(vp) if dt > 1e-4 && dt < 0.1 && moved < 12. && turned > 0.9 => (mul4(&vp, &back), s.lens.blur * 0.05 / dt),
                _ => (Default::default(), 0.),
            };
            *was = Was { vp: Some(s.f.vp), cam: s.f.cam, fwd: s.f.fwd, m, c: [s.f.fwd[3], k, 0., 0.] };
        }
        post[12] = PostU { a: [0., s.lens.ca, 0.55, s.lens.time], b: [0.06, s.lens.flash, s.fade, 0.], c: was.c, m: was.m, ..Default::default() };
        drop(was);
        let mut bytes = vec![0u8; 13 * SLOT as usize];
        for (k, p) in post.iter().enumerate() {
            bytes[k * SLOT as usize..k * SLOT as usize + std::mem::size_of::<PostU>()].copy_from_slice(bytemuck::bytes_of(p));
        }
        q.write_buffer(&self.xbuf, 0, &bytes);
        let full = |enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, p: &wgpu::RenderPipeline, g: &wgpu::BindGroup, slot: u32, load: bool| {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: if load { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) }, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_pipeline(p);
            rp.set_bind_group(0, g, &[slot * SLOT as u32]);
            rp.draw(0..3, 0..1);
        };
        if s.fresh {
            q.write_buffer(&self.fbuf, 0, bytemuck::bytes_of(&s.f));
            // the cars' bodies and wheels, each in its own step of the pieces' buffer
            let mut pieces = vec![0u8; PIECES * SLOT as usize];
            let mut at = Vec::new(); // (each car's first piece)
            let mut k = 0;
            for dc in &s.cars {
                at.push(k);
                for m in std::iter::once(&dc.m).chain(&dc.wheels) {
                    if k < PIECES {
                        let u = PieceU { model: *m, paint: dc.paint, glow: [dc.glow, 0., 0., 0.] };
                        pieces[k * SLOT as usize..k * SLOT as usize + std::mem::size_of::<PieceU>()].copy_from_slice(bytemuck::bytes_of(&u));
                    }
                    k += 1;
                }
            }
            q.write_buffer(&self.pbuf, 0, &pieces[..(k.min(PIECES).max(1)) * SLOT as usize]);
            let (na, nb) = (s.alpha.len().min(GLOWS), s.add.len().min(GLOWS - s.alpha.len().min(GLOWS)));
            if na + nb > 0 {
                q.write_buffer(&self.gbuf, 0, bytemuck::cast_slice(&s.alpha[..na]));
                q.write_buffer(&self.gbuf, (na * std::mem::size_of::<Glow>()) as u64, bytemuck::cast_slice(&s.add[..nb]));
            }
            let (xa, xb) = (s.fx_alpha.len().min(FXS), s.fx_add.len().min(FXS - s.fx_alpha.len().min(FXS)));
            if xa + xb > 0 {
                q.write_buffer(&self.xfx, 0, bytemuck::cast_slice(&s.fx_alpha[..xa]));
                q.write_buffer(&self.xfx, (xa * std::mem::size_of::<Fx>()) as u64, bytemuck::cast_slice(&s.fx_add[..xb]));
            }
            {
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("race"),
                    color_attachments: &[
                        Some(wgpu::RenderPassColorAttachment {
                            view: &t.msaa,
                            depth_slice: None,
                            resolve_target: Some(&t.hdr),
                            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.012, g: 0.013, b: 0.02, a: 8192. }), store: wgpu::StoreOp::Discard },
                        }),
                        Some(wgpu::RenderPassColorAttachment { view: &t.info_msaa, depth_slice: None, resolve_target: Some(&t.info), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard } }),
                    ],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                rp.set_bind_group(0, &c.g, &[]);
                // the scenery: how near first (no colour), then shaded, each pixel once; the catch fencing, the trees —
                // only the groves whose box reaches into the view (a tree wholly outside it draws no pixel: the same
                // picture), neighbours seen together drawn as one
                let trees = |rp: &mut wgpu::RenderPass, p: &wgpu::RenderPipeline| {
                    rp.set_pipeline(p);
                    let view = sides(&s.f.vp);
                    let (mut drawn, mut all) = (0, 0);
                    for (k, (b, gs)) in c.trees.iter().enumerate() {
                        rp.set_vertex_buffer(0, self.shapes[k].0.slice(..));
                        rp.set_vertex_buffer(1, b.slice(..));
                        let mut run: Option<std::ops::Range<u32>> = None;
                        for g in gs {
                            all += g.range.len();
                            if !seen(&view, g.lo, g.hi) {
                                continue;
                            }
                            drawn += g.range.len();
                            match &mut run {
                                Some(r) if r.end == g.range.start => r.end = g.range.end,
                                _ => {
                                    if let Some(r) = run.replace(g.range.clone()) {
                                        rp.draw(0..self.shapes[k].1, r);
                                    }
                                }
                            }
                        }
                        if let Some(r) = run {
                            rp.draw(0..self.shapes[k].1, r);
                        }
                    }
                    TREES[0].store(drawn as u32, std::sync::atomic::Ordering::Relaxed);
                    TREES[1].store(all as u32, std::sync::atomic::Ordering::Relaxed);
                };
                let world = |rp: &mut wgpu::RenderPass, p: &wgpu::RenderPipeline| {
                    rp.set_pipeline(p);
                    rp.set_vertex_buffer(0, c.v.slice(..));
                    rp.set_index_buffer(c.i.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..c.fence.start, 0, 0..1);
                    rp.draw_indexed(c.fence.end..c.n, 0, 0..1);
                };
                world(&mut rp, &self.pre);
                world(&mut rp, &self.world);
                if !c.fence.is_empty() {
                    rp.set_pipeline(&self.fence);
                    rp.draw_indexed(c.fence.clone(), 0, 0..1);
                }
                trees(&mut rp, &self.tree);
                // the cars (what's see-through after their shadows)
                let cars_pass = |rp: &mut wgpu::RenderPass, see: bool| {
                    for (dc, &first) in s.cars.iter().zip(&at) {
                        let Some(car) = cars.get(dc.model) else { continue };
                        rp.set_vertex_buffer(0, car.v.slice(..));
                        rp.set_index_buffer(car.i.slice(..), wgpu::IndexFormat::Uint32);
                        for &(mat, wheel, from, n, blend) in &car.parts {
                            let piece = first + wheel.map_or(0, |w| 1 + w);
                            if blend != see || piece >= PIECES || wheel.is_some_and(|w| w >= dc.wheels.len()) {
                                continue;
                            }
                            rp.set_bind_group(1, &self.g_piece, &[piece as u32 * SLOT as u32]);
                            rp.set_bind_group(2, &car.mats[mat], &[]);
                            rp.draw_indexed(from..from + n, 0, 0..1);
                        }
                    }
                };
                rp.set_pipeline(&self.car);
                cars_pass(&mut rp, false);
                // the night sky, where nothing's in front of it
                rp.set_pipeline(&self.sky);
                rp.draw(0..3, 0..1);
                rp.set_vertex_buffer(0, self.xfx.slice(..));
                if xa > 0 {
                    rp.set_pipeline(&self.fx_alpha);
                    rp.draw(0..xa as u32, 0..1);
                }
                rp.set_pipeline(&self.glass);
                cars_pass(&mut rp, true);
                // the crowd and the smoke; then what glows: the trails and the reflections, the lights, the sparks
                rp.set_vertex_buffer(0, self.gbuf.slice(..));
                if na > 0 {
                    rp.set_pipeline(&self.glow_alpha);
                    rp.draw(0..6, 0..na as u32);
                }
                if xb > 0 {
                    rp.set_vertex_buffer(0, self.xfx.slice(..));
                    rp.set_pipeline(&self.fx_add);
                    rp.draw(xa as u32..(xa + xb) as u32, 0..1);
                }
                if nb > 0 {
                    rp.set_vertex_buffer(0, self.gbuf.slice(..));
                    rp.set_pipeline(&self.glow_add);
                    rp.draw(0..6, na as u32..(na + nb) as u32);
                }
            }
            // the bloom: the brightest at half size, blurred five times, each half the last; summed over the picture
            full(enc, &t.bright, &self.bright, &t.g_bright, 0, false);
            for i in 0..5 {
                full(enc, &t.mips[i].1, &self.blur, &t.g_blur[2 * i], 1 + 2 * i as u32, false);
                full(enc, &t.mips[i].2, &self.blur, &t.g_blur[2 * i + 1], 2 + 2 * i as u32, false);
            }
            full(enc, &t.mixed, &self.comp, &t.g_comp, 11, false);
        }
        // the lens, ACES, the screen's colours: over the backdrop's picture
        full(enc, out, &self.fin, &t.g_final, 12, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    // (a program that isn't sound WGSL would stop the app the moment the race loads: found here instead)
    #[test]
    fn the_race_programs_are_sound() {
        for (name, src) in [("race", SCENE), ("race post", POST)] {
            let m = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
    }

    // (Monza built; its field raced `frames` sixtieths of a second on, filmed by `shot`, and the clock then (ms): race.rs's
    // own test's way)
    fn monza() -> (super::super::track::Track, super::super::world::World, super::super::paint::Map) {
        use super::super::*;
        let j: serde_json::Value = serde_json::from_slice(TRACKS).unwrap();
        let tr = &j["tracks"]["monza"];
        let pts: Vec<f64> = tr["pts"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let mut t = track::sample(&pts, tr["len"].as_f64().unwrap());
        let m = paint::Map::parse(map("monza").unwrap());
        let w = world::build("monza", &mut t, &m);
        (t, w, m)
    }
    fn raced(t: &super::super::track::Track, w: &super::super::world::World, specs: &[super::super::Spec], shot: &'static str, frames: usize) -> (super::super::field::Field, f64) {
        let mut f = super::super::field_of(specs, 7);
        f.track(t);
        f.place(t, t.len * 0.3);
        f.crowd = w.crowd.iter().map(|c| c.1).collect();
        f.shot.want = Some(shot);
        let mut now = 1000.;
        for _ in 0..frames {
            now += 1000. / 60.;
            f.frame(t, w, now, true, 0.6, 0.6, true, "flow", &|k| specs.get(k).map_or(Vec::new(), |s| s.lamps.clone()));
        }
        (f, now)
    }

    // (a line said, and kept in NF_OUT/trees.txt where that's given)
    fn say(line: String) {
        println!("{line}");
        if let Ok(d) = std::env::var("NF_OUT") {
            use std::io::Write;
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(std::path::Path::new(&d).join("trees.txt")).and_then(|mut f| writeln!(f, "{line}"));
        }
    }

    // (only the trees in view drawn: every tree that reaches into a frame's view is in a grove drawn — its foot or its
    // top in the view puts its grove in — and a good share of the circuit's left out)
    #[test]
    fn the_trees_out_of_view_are_left_out() {
        use super::super::*;
        let specs = vec![Spec::of(&glb::stand_in(), &serde_json::json!({"perf": 0.9, "grip": 0.9}))];
        let shapes = world::tree_shapes();
        let (t, w, _) = monza();
        for shot in ["chase", "heli", "orbit"] {
            let (f, now) = raced(&t, &w, &specs, shot, 240);
            let s = scene(&f, &w, &specs, [[1., 0., 0., 1.]; 2], [1280, 800], now, 0.6, "flow", 1.);
            let view = sides(&s.f.vp);
            let (mut drawn, mut all, mut runs) = (0, 0, 0);
            for k in 0..2 {
                let r = reach(&shapes[k]);
                let (sorted, gs) = groves(&w.trees[k], r);
                assert_eq!(sorted.len(), w.trees[k].len());
                assert_eq!(gs.last().map_or(0, |g| g.range.end) as usize, sorted.len(), "every tree in a grove");
                let mut last_end = u32::MAX;
                for g in &gs {
                    for t in &sorted[g.range.start as usize..g.range.end as usize] {
                        let inside = |p: [f32; 3]| {
                            let c: Vec<f32> = (0..4).map(|row| (0..4).map(|i| s.f.vp[i][row] * [p[0], p[1], p[2], 1.][i]).sum()).collect();
                            c[3] > 0. && c[0].abs() <= c[3] && c[1].abs() <= c[3] && c[2] >= 0. && c[2] <= c[3]
                        };
                        let top = [t.p[0], t.p[1] + r[2] * t.s[1], t.p[2]];
                        assert!(!(inside(t.p) || inside(top)) || seen(&view, g.lo, g.hi), "a tree in view at {:?} left out ({shot})", t.p);
                        assert!((0..3).all(|i| g.lo[i] <= t.p[i] && t.p[i] <= g.hi[i]));
                    }
                    all += g.range.len();
                    if seen(&view, g.lo, g.hi) {
                        drawn += g.range.len();
                        runs += (g.range.start != last_end) as usize;
                        last_end = g.range.end;
                    }
                }
            }
            say(format!("{shot}: trees drawn {drawn} of {all}, in {runs} draws ({} groves)", groves(&w.trees[0], reach(&shapes[0])).1.len() + groves(&w.trees[1], reach(&shapes[1])).1.len()));
            assert!(drawn * 4 < all * 3, "{shot}: {drawn} of {all} drawn");
        }
    }

    // (by hand only — cargo test -- --ignored --nocapture trees_left_out_same_picture: the real cars on Monza drawn on the
    // card at the same moment, just after the frame before it, with every tree (in the circuit's own order, as before) and
    // with only the groves in view, pixel for pixel the same; what a whole race frame costs each way, NF_REPS frames back
    // to back (fastest of 3 tries); NF_OUT: the pictures)
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn trees_left_out_same_picture() {
        use super::super::*;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })).unwrap();
        let (dev, q) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let g = Gpu::new(dev.clone(), q.clone());
        let list: Vec<serde_json::Value> = serde_json::from_slice(CARS).unwrap();
        let (mut cars, mut specs) = (Vec::new(), Vec::new());
        for cfg in &list {
            let mut m = glb::model(cfg["name"].as_str().unwrap(), car_file(cfg["file"].as_str().unwrap()).unwrap(), cfg["len"].as_f64().unwrap_or(4.5) as f32).unwrap();
            specs.push(Spec::of(&m, cfg));
            cars.push(g.car(&mut m));
        }
        let (t, w, m) = monza();
        let culled = g.circuit(&w, &paint::cover(&m, w.x0, w.z0, w.sx, w.sz));
        let every = |k: usize| Grove { range: 0..w.trees[k].len() as u32, lo: [-1e30; 3], hi: [1e30; 3] };
        let before = Circuit { v: culled.v.clone(), i: culled.i.clone(), n: culled.n, fence: culled.fence.clone(), trees: std::array::from_fn(|k| (buffer(&dev, &w.trees[k], wgpu::BufferUsages::VERTEX), vec![every(k)])), g: culled.g.clone() };
        let (wd, ht) = (1600u32, 900u32);
        let out = dev.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: wd, height: ht, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: OUT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
        let view = out.create_view(&wgpu::TextureViewDescriptor::default());
        let read = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (wd * ht * 4) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let reps: u32 = std::env::var("NF_REPS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
        for (shot, frames) in [("chase", 300), ("heli", 420), ("orbit", 540), ("low", 660)] {
            let pal = [[1., 0.12, 0.18, 1.], [0.2, 0.5, 1., 1.]];
            let (f0, now0) = raced(&t, &w, &specs, shot, frames - 1);
            let s0 = scene(&f0, &w, &specs, pal, [wd, ht], now0, 0.6, "flow", 1.);
            let (f, now) = raced(&t, &w, &specs, shot, frames);
            let s = scene(&f, &w, &specs, pal, [wd, ht], now, 0.6, "flow", 1.);
            let after = || *g.was.lock().unwrap() = Was { vp: Some(s0.f.vp), cam: s0.f.cam, fwd: s0.f.fwd, ..Default::default() }; // (the frame before this one just drawn)
            let shoot = |c: &Circuit| {
                let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
                after();
                g.draw(&mut enc, c, &cars, &s, &view);
                enc.copy_texture_to_buffer(out.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &read, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wd * 4), rows_per_image: None } }, out.size());
                q.submit([enc.finish()]);
                read.slice(..).map_async(wgpu::MapMode::Read, |_| ());
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                let px = read.slice(..).get_mapped_range().unwrap().to_vec();
                read.unmap();
                (px, TREES[0].load(std::sync::atomic::Ordering::Relaxed))
            };
            let cost = |c: &Circuit| {
                (0..3)
                    .map(|_| {
                        let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
                        for _ in 0..reps {
                            after();
                            g.draw(&mut enc, c, &cars, &s, &view);
                        }
                        let at = std::time::Instant::now();
                        q.submit([enc.finish()]);
                        dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                        at.elapsed().as_secs_f32() * 1000. / reps as f32
                    })
                    .fold(f32::INFINITY, f32::min)
            };
            let ((a, na), (b, nb)) = (shoot(&before), shoot(&culled));
            let differ = a.iter().zip(&b).filter(|(x, y)| x != y).count();
            let worst = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
            let (ca, cb, ca2, cb2) = (cost(&before), cost(&culled), cost(&before), cost(&culled));
            say(format!("{shot}: trees drawn {na} -> {nb} | values that differ {differ} of {}, by {worst} at most | a race frame {:.2} ms -> {:.2} ms", a.len(), ca.min(ca2), cb.min(cb2)));
            if let Ok(d) = std::env::var("NF_OUT") {
                for (name, px) in [("all", &a), ("culled", &b)] {
                    image::RgbaImage::from_raw(wd, ht, px.clone()).unwrap().save(std::path::Path::new(&d).join(format!("{shot}-{name}.png"))).unwrap();
                }
            }
            // (two trees' leaves at exactly the same depth: the one drawn last shows, and the card doesn't always keep the
            // same order between separate draws — one step of 255 at a pixel or two, run to run; a tree left out is far more)
            assert!(worst <= 2 && differ < 64, "{shot}: the picture changed ({differ} values, by {worst} at most)");
        }
    }

    // (what the programs read is laid out as they read it)
    #[test]
    fn the_shapes_match_the_programs() {
        assert_eq!(std::mem::size_of::<V>(), 52);
        assert_eq!(std::mem::size_of::<TV>(), 36);
        assert_eq!(std::mem::size_of::<Tree>(), 48);
        assert_eq!(std::mem::size_of::<CV>(), 32);
        assert_eq!(std::mem::size_of::<Glow>(), 48);
        assert_eq!(std::mem::size_of::<Fx>(), 40);
        assert_eq!(std::mem::size_of::<FrameU>(), 384);
        assert_eq!(std::mem::size_of::<PieceU>(), 96);
        assert_eq!(std::mem::size_of::<MatU>(), 192);
        assert_eq!(std::mem::size_of::<PostU>(), 128);
    }
}
