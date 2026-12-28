// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Extreme lyrics on the graphics card (wgsl/extreme.wgsl), as the page's WebGL: the atlas of a shot's words and letters
// (red their fill, green their outline, with smaller levels for a card seen far off), the emoji's 64 slots, the album
// cover; each frame the cards drawn into a picture of their own, its smaller levels made (the glow's), then — inside
// egui's own pass, over the backdrop and under everything else — that picture laid on the look's ground with the
// words' glow, and the emoji over that, crisp. Made the first time Extreme lyrics show, on a thread of their own.
use eframe::egui_wgpu::{self, wgpu};
use std::sync::Arc;

const SRC: &str = include_str!("../wgsl/extreme.wgsl");
/// The atlas's side (the page's: 4096, or the card's most).
pub const AW: u32 = 4096;
/// The emoji's slots: 8 by 8 of 256 px.
pub const EMO_SLOT: u32 = 256;
pub const EMO_PER: u32 = 8;
const LAYER: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const ATLAS: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
/// A card's corner: 18 numbers (see vs_card).
pub const VERT: usize = 18;
/// (how long making the passes took, the first time Extreme lyrics showed: ms — the log's; 0 till they're made)
pub static MADE_MS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Whether the passes are made (till then nothing's drawn, and what's to be sent waits: the emoji).
pub fn ready() -> bool {
    MADE_MS.load(std::sync::atomic::Ordering::Relaxed) > 0
}

/// The pass's numbers (U in extreme.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uni {
    pub r: [f32; 2],
    pub s: [f32; 2],
    pub c: [f32; 2],
    pub time: f32,
    pub kick: f32,
    pub burst: f32,
    pub ground: f32,
    pub seed: f32,
    pub glow: f32,
    pub invert: f32,
    pub flash: f32,
    pub vid: f32,
    /// (how dark the night ground lays over the backdrop: 0.3 today — Customize's Extreme darkening)
    pub dark: f32,
    pub col_a: [f32; 4],
    pub col_b: [f32; 4],
}

/// A shot's atlas, as drawn (two bytes a pixel, AW wide): `id` says which.
pub struct Sheet {
    pub id: u64,
    pub h: u32,
    pub px: Vec<u8>,
}

/// What's drawn this frame: the words' picture's size, the pass's numbers, the cards' corners (the words', then `ne`
/// of the emoji's), and what's new to send: a shot's atlas, emoji into their slots (256 x 256, RGBA, premultiplied),
/// the cover.
pub struct Frame {
    pub size: [u32; 2],
    pub u: Uni,
    pub v: Vec<f32>,
    pub ne: u32,
    pub sheet: Option<Arc<Sheet>>,
    pub emoji: Vec<(u32, Arc<Vec<u8>>)>,
    pub cover: Option<Arc<crate::gfx::Pic>>,
}

/// Kept with egui's renderer (main.rs puts it there): the screen's format, and the rest once it's first needed.
pub struct Gpu {
    pub(super) fmt: wgpu::TextureFormat,
    m: Option<Made>,
    job: Option<std::thread::JoinHandle<(Made, u32)>>,
}

struct Levels {
    tex: wgpu::Texture,
    all: wgpu::TextureView,
    // (each level, and a group reading the one above it)
    lv: Vec<wgpu::TextureView>,
    from: Vec<wgpu::BindGroup>,
}

struct Made {
    ls: wgpu::BindGroupLayout,
    lp: wgpu::BindGroupLayout,
    card_off: wgpu::RenderPipeline,
    card_scr: wgpu::RenderPipeline,
    film: wgpu::RenderPipeline,
    film_q: wgpu::RenderPipeline, // (the film into the panels' blurred copy: gfx.rs' Under)
    half: wgpu::RenderPipeline,
    half_rg: wgpu::RenderPipeline,
    ub: wgpu::Buffer,
    vb: wgpu::Buffer,
    sc: wgpu::Sampler,
    sm: wgpu::Sampler,
    atlas: Levels,
    emoji: Levels,
    cover: (u64, wgpu::TextureView),
    sheet: u64,
    g_cards: wgpu::BindGroup,
    layer: Option<([u32; 2], Levels, wgpu::BindGroup)>,
}

impl Gpu {
    pub fn new(fmt: wgpu::TextureFormat) -> Self {
        Self { fmt, m: None, job: None }
    }

    /// Its passes and textures given back, made again when they next show (the atlas and the emoji sheet alone are 70 MB).
    pub fn let_go() {
        MADE_MS.store(0, std::sync::atomic::Ordering::Relaxed); // (an emoji's picture is sent once: not before they're made again)
        let Some(rs) = crate::intro::RS.get() else { return };
        let mut r = rs.renderer.write();
        if let Some(g) = r.callback_resources.get_mut::<Gpu>() {
            (g.m, g.job) = (None, None);
        }
    }
}

fn levels_of(w: u32, h: u32) -> u32 {
    32 - w.max(h).max(1).leading_zeros()
}

impl Made {
    fn new(device: &wgpu::Device, fmt: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("extreme"), source: wgpu::ShaderSource::Wgsl(SRC.into()) });
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let ty = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let uni = wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None };
        let smp = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let ls = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("extreme cards"), entries: &[uni, smp(1), smp(2), tex(3), tex(4), tex(5)] });
        let lp = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("extreme film"), entries: &[uni, smp(1), tex(6)] });
        let pls = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&ls)], immediate_size: 0 });
        let plp = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&lp)], immediate_size: 0 });
        let premul = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
        };
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x2, 3 => Float32x3, 4 => Float32x3, 5 => Float32x4, 6 => Float32];
        let vbl = [Some(wgpu::VertexBufferLayout { array_stride: (VERT * 4) as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })];
        let pipe = |pl: &wgpu::PipelineLayout, vs: &str, fs: &str, format, blend: bool, cards: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), buffers: if cards { &vbl } else { &[] }, compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: blend.then_some(premul), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let card_off = pipe(&pls, "vs_card", "fs_card", LAYER, true, true);
        let card_scr = pipe(&pls, "vs_card", "fs_card", fmt, true, true);
        let film = pipe(&plp, "vs_full", "fs_film", fmt, true, false);
        let film_q = pipe(&plp, "vs_full", "fs_film_q", LAYER, true, false); // (LAYER: gfx.rs' own too)
        let half = pipe(&plp, "vs_full", "fs_half", LAYER, false, false);
        let half_rg = pipe(&plp, "vs_full", "fs_half", ATLAS, false, false);
        let ub = device.create_buffer(&wgpu::BufferDescriptor { label: Some("extreme"), size: std::mem::size_of::<Uni>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let vb = Self::verts(device, 4096);
        let sc = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("extreme"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let sm = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("extreme cover"),
            address_mode_u: wgpu::AddressMode::MirrorRepeat,
            address_mode_v: wgpu::AddressMode::MirrorRepeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let atlas = Levels::new(device, &lp, &ub, &sc, AW, AW, levels_of(AW, AW), ATLAS);
        let emoji = Levels::new(device, &lp, &ub, &sc, EMO_SLOT * EMO_PER, EMO_SLOT * EMO_PER, levels_of(EMO_SLOT * EMO_PER, 1), LAYER);
        let cover = (u64::MAX, Self::plain(device, 1, 1).create_view(&Default::default()));
        let g_cards = cards_group(device, &ls, &ub, &sc, &sm, [&atlas.all, &emoji.all, &cover.1]);
        Self { ls, lp, card_off, card_scr, film, film_q, half, half_rg, ub, vb, sc, sm, atlas, emoji, cover, sheet: 0, g_cards, layer: None }
    }

    fn verts(device: &wgpu::Device, corners: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor { label: Some("extreme cards"), size: (corners * VERT * 4) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }

    fn plain(device: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
                label: Some("extreme cover"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: LAYER,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
    }

}

fn cards_group(device: &wgpu::Device, ls: &wgpu::BindGroupLayout, ub: &wgpu::Buffer, sc: &wgpu::Sampler, sm: &wgpu::Sampler, v: [&wgpu::TextureView; 3]) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: ls,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sc) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sm) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(v[0]) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(v[1]) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(v[2]) },
        ],
    })
}

fn film_group(device: &wgpu::Device, lp: &wgpu::BindGroupLayout, ub: &wgpu::Buffer, sc: &wgpu::Sampler, v: &wgpu::TextureView) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: lp,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sc) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(v) },
        ],
    })
}

impl Levels {
    #[allow(clippy::too_many_arguments)]
    fn new(device: &wgpu::Device, lp: &wgpu::BindGroupLayout, ub: &wgpu::Buffer, sc: &wgpu::Sampler, w: u32, h: u32, n: u32, format: wgpu::TextureFormat) -> Self {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("extreme"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: n,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let lv: Vec<_> = (0..n).map(|k| tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: k, mip_level_count: Some(1), ..Default::default() })).collect();
        let from = (1..n as usize).map(|k| film_group(device, lp, ub, sc, &lv[k - 1])).collect();
        Self { all: tex.create_view(&Default::default()), tex, lv, from }
    }

    // (each smaller level drawn from the one above it)
    fn make(&self, enc: &mut wgpu::CommandEncoder, half: &wgpu::RenderPipeline, upto: usize) {
        for k in 1..self.lv.len().min(upto) {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.lv[k],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(half);
            p.set_bind_group(0, &self.from[k - 1], &[]);
            p.draw(0..3, 0..1);
        }
    }
}

impl egui_wgpu::CallbackTrait for Frame {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, sd: &egui_wgpu::ScreenDescriptor, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let Some(g) = res.get_mut::<Gpu>() else { return Vec::new() };
        let fmt = g.fmt;
        // (the passes made on a thread of their own the first time they're wanted — on DirectX that's most of a second,
        // which here would hold every frame up — the frames going on without them meanwhile)
        if g.m.is_none() {
            match g.job.take() {
                Some(j) if j.is_finished() => {
                    let (m, ms) = j.join().expect("Extreme lyrics' passes");
                    g.m = Some(m);
                    MADE_MS.store(ms.max(1), std::sync::atomic::Ordering::Relaxed);
                }
                Some(j) => g.job = Some(j),
                None => {
                    let (device, t) = (device.clone(), std::time::Instant::now());
                    g.job = Some(std::thread::spawn(move || (Made::new(&device, fmt), t.elapsed().as_millis() as u32)));
                }
            }
        }
        let Some(m) = g.m.as_mut() else { return Vec::new() };
        // a new shot's atlas: its rows sent, its smaller levels made
        if let Some(s) = self.sheet.as_ref().filter(|s| s.id != m.sheet && s.h > 0) {
            m.sheet = s.id;
            let h = s.h.min(AW);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &m.atlas.tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &s.px[..(AW * 2 * h) as usize],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(AW * 2), rows_per_image: Some(h) },
                wgpu::Extent3d { width: AW, height: h, depth_or_array_layers: 1 },
            );
            m.atlas.make(enc, &m.half_rg, usize::MAX);
        }
        // the emoji into their slots
        for (slot, px) in &self.emoji {
            let (x, y) = (slot % EMO_PER * EMO_SLOT, slot / EMO_PER * EMO_SLOT);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &m.emoji.tex, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
                px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(EMO_SLOT * 4), rows_per_image: Some(EMO_SLOT) },
                wgpu::Extent3d { width: EMO_SLOT, height: EMO_SLOT, depth_or_array_layers: 1 },
            );
        }
        if !self.emoji.is_empty() {
            m.emoji.make(enc, &m.half, usize::MAX);
        }
        // the cover, when it's another
        if let Some(p) = self.cover.as_ref().filter(|p| p.id != m.cover.0 && p.w > 0 && p.h > 0) {
            let tex = Made::plain(device, p.w, p.h);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &p.rgba,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(p.w * 4), rows_per_image: Some(p.h) },
                wgpu::Extent3d { width: p.w, height: p.h, depth_or_array_layers: 1 },
            );
            m.cover = (p.id, tex.create_view(&Default::default()));
            m.g_cards = cards_group(device, &m.ls, &m.ub, &m.sc, &m.sm, [&m.atlas.all, &m.emoji.all, &m.cover.1]);
        }
        // the words' own picture, at this frame's size, with the film's smaller levels
        let [w, h] = [self.size[0].max(1), self.size[1].max(1)];
        if m.layer.as_ref().is_none_or(|l| l.0 != [w, h]) {
            let l = Levels::new(device, &m.lp, &m.ub, &m.sc, w, h, levels_of(w, h).min(6), LAYER);
            let gf = film_group(device, &m.lp, &m.ub, &m.sc, &l.all);
            m.layer = Some(([w, h], l, gf));
        }
        let mut u = self.u;
        u.s = [sd.size_in_pixels[0] as f32, sd.size_in_pixels[1] as f32];
        queue.write_buffer(&m.ub, 0, bytemuck::bytes_of(&u));
        let n = (self.v.len() / VERT) as u32;
        if (m.vb.size() as usize) < self.v.len() * 4 {
            m.vb = Made::verts(device, (n as usize * 2).next_power_of_two());
        }
        if n > 0 {
            queue.write_buffer(&m.vb, 0, bytemuck::cast_slice(&self.v));
        }
        let (_, l, _) = m.layer.as_ref().unwrap();
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("extreme cards"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &l.lv[0],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if n > self.ne {
                p.set_pipeline(&m.card_off);
                p.set_bind_group(0, &m.g_cards, &[]);
                p.set_vertex_buffer(0, m.vb.slice(..));
                p.draw(0..n - self.ne, 0..1);
            }
        }
        l.make(enc, &m.half, usize::MAX);
        // (under the panels too, as on screen — the words on their ground, then the emoji: they frost them, gfx.rs' Under)
        let film = crate::gfx::Under { pipe: m.film_q.clone(), group: m.layer.as_ref().unwrap().2.clone(), verts: None, n: 0..3 };
        let emoji = (self.ne > 0 && n >= self.ne).then(|| crate::gfx::Under { pipe: m.card_off.clone(), group: m.g_cards.clone(), verts: Some(m.vb.clone()), n: n - self.ne..n });
        for u in std::iter::once(film).chain(emoji) {
            crate::gfx::under(res, u);
        }
        Vec::new()
    }

    fn paint(&self, _info: eframe::egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        let Some(m) = res.get::<Gpu>().and_then(|g| g.m.as_ref()) else { return };
        let Some((_, _, gf)) = m.layer.as_ref() else { return };
        rp.set_pipeline(&m.film);
        rp.set_bind_group(0, gf, &[]);
        rp.draw(0..3, 0..1);
        // the emoji, over the words: crisp
        let n = (self.v.len() / VERT) as u32;
        if self.ne > 0 && n >= self.ne {
            rp.set_pipeline(&m.card_scr);
            rp.set_bind_group(0, &m.g_cards, &[]);
            rp.set_vertex_buffer(0, m.vb.slice(..));
            rp.draw(n - self.ne..n, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    // (a shader that isn't sound WGSL would stop the app the moment Extreme lyrics first show: found here instead)
    #[test]
    fn the_shader_is_sound_and_its_numbers_line_up() {
        let m = naga::front::wgsl::parse_str(SRC).unwrap_or_else(|e| panic!("{}", e.emit_to_string(SRC)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(std::mem::size_of::<Uni>(), 96);
        assert_eq!((levels_of(4096, 4096), levels_of(2048, 1), levels_of(1920, 1080), levels_of(1, 1)), (13, 12, 11, 1));
    }
}
