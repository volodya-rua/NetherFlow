// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The scene lab: a background drawn off the screen straight from its WGSL file, without the app — a change seen in a
// second, not a build. Its numbers are the app's own (screen.rs), its moods read from src/moods.rs, the same head.wgsl
// before it and tail.wgsl after. A sheet: one row a mood, one column a moment.
//   scene_lab <file.wgsl> <out.png> [--name "Black Hole"] [--moods Ember,Glacier] [--at 0,1,2] [--beat 0.7]
//             [--size 960x540] [--crop x,y,w,h] [--calm] [--qf 3] [--oct 7] [--cost] [--move] [--jumps 0,98]
//             [--mood 02060b,5ce9ff,3557ff,e8f5ff,1,1,1,1] [--words words.png]
// --jumps: 30 pictures a second from one time to another, and where one differs most from the one before it.
// --name: which "//# Name" section (none: the file's first; a file with no such line is one scene). --at: seconds the
// song has played. --cost: what a 1920 x 1080 frame costs the card. --move: how much the picture changes in a second.
// --mood: a mood of your own (page, two accents, ink; zoom, swirl, speed, glow), the sheet's first row. --words: a
// picture with clear parts laid over each cell (lyrics, to see whether they read).
use eframe::egui_wgpu::wgpu;
use std::path::Path;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct G {
    res: [f32; 2], bres: [f32; 2],
    c0: [f32; 4], c1: [f32; 4], c2: [f32; 4], f: [f32; 4], ink: [f32; 4],
    time: f32, kick: f32, bass: f32, mid: f32,
    high: f32, dither: f32, oct: f32, qf: f32,
    light: f32, calm: f32, grain: f32, gy: f32,
    ppp: f32, gt: f32, drift: f32, pic: f32,
    vstep: f32, vgo: f32, since: f32, vpad: f32,
}

const OFF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Mood { name: String, bg: u32, a: u32, b: u32, ink: u32, fx: [f32; 4] }

// (a line of moods.rs: Mood { name: "Ember", bg: 0x0b0503, a: …, b: …, ink: …, fx: [1., 1., 1., 1.] })
fn moods(src: &str) -> Vec<Mood> {
    let hex = |l: &str, k: &str| u32::from_str_radix(l.split(&format!(" {k}: 0x")).nth(1)?.get(..6)?, 16).ok();
    src.lines().filter(|l| l.trim_start().starts_with("Mood { name: \"")).filter_map(|l| {
        let fx: Vec<f32> = l.split("fx: [").nth(1)?.split(']').next()?.split(',').filter_map(|v| v.trim().trim_end_matches('.').parse().ok()).collect();
        Some(Mood { name: l.split('"').nth(1)?.into(), bg: hex(l, "bg")?, a: hex(l, "a")?, b: hex(l, "b")?, ink: hex(l, "ink")?, fx: fx.try_into().ok()? })
    }).collect()
}

fn rgb(c: u32) -> [f32; 4] { [(c >> 16 & 255) as f32 / 255., (c >> 8 & 255) as f32 / 255., (c & 255) as f32 / 255., 1.] }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let has = |k: &str| args.iter().any(|a| a == k);
    let (Some(file), Some(out)) = (args.first(), args.get(1)) else { eprintln!("scene_lab <file.wgsl> <out.png> [--name N] [--moods A,B] [--at 0,1,2] …"); std::process::exit(2) };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_else(|e| { eprintln!("{}: {e}", p.display()); std::process::exit(2) }).replace("\r\n", "\n");
    let whole = format!("\n{}", read(Path::new(file)));
    let secs: Vec<(&str, &str)> = whole.split("\n//# ").skip(1).filter_map(|s| s.split_once('\n')).collect();
    let name = opt("--name");
    let body = match &name {
        Some(n) => secs.iter().find(|s| s.0.trim() == n).map(|s| s.1).unwrap_or_else(|| { eprintln!("no section //# {n}: {:?}", secs.iter().map(|s| s.0).collect::<Vec<_>>()); std::process::exit(2) }),
        None => secs.first().map_or(whole.as_str(), |s| s.1),
    };
    let vig = if body.contains("const VIG") { "" } else { "const VIG = true;\n" };
    let src = format!("{}const MOTION = 1.;\n{vig}{body}{}", read(&root.join("wgsl/head.wgsl")), read(&root.join("wgsl/tail.wgsl")));
    let grain = src.matches("gnoise(").count() > 1; // (it reads the tile of numbers: head.wgsl's gnoise)
    let points = src.split_once("const POINTS: u32 = ").and_then(|s| s.1.split('u').next()?.parse::<u32>().ok());
    let all = moods(&read(&root.join("moods.rs")));
    let own = opt("--mood").map(|v| {
        let p: Vec<&str> = v.split(',').map(str::trim).collect();
        let c = |i: usize| p.get(i).and_then(|x| u32::from_str_radix(x, 16).ok()).unwrap_or(0);
        Mood { name: "own".into(), bg: c(0), a: c(1), b: c(2), ink: c(3), fx: [4, 5, 6, 7].map(|i| p.get(i).and_then(|x| x.parse().ok()).unwrap_or(1.)) }
    });
    let want = opt("--moods").unwrap_or(if own.is_some() { String::new() } else { "Ember".into() });
    let picks: Vec<&Mood> = own.iter().chain(want.split(',').filter(|n| !n.trim().is_empty()).map(|n| all.iter().find(|m| m.name == n.trim()).unwrap_or_else(|| { eprintln!("no mood {n}"); std::process::exit(2) }))).collect();
    let at: Vec<f32> = opt("--at").unwrap_or("0".into()).split(',').filter_map(|v| v.trim().parse().ok()).collect();
    let pair = |s: String| s.split_once('x').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))).unwrap_or((960, 540));
    let (w, h) = pair(opt("--size").unwrap_or("960x540".into()));
    let num = |k: &str, d: f32| opt(k).and_then(|v| v.parse().ok()).unwrap_or(d);

    let mut idesc = wgpu::InstanceDescriptor::new_without_display_handle();
    if cfg!(windows) { idesc.backends = wgpu::Backends::DX12; }
    let inst = wgpu::Instance::new(idesc);
    let adapter = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("a graphics card");
    let stamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
    let (dev, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: stamps, ..Default::default() })).expect("the card's device");

    let tex_entry = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
    let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[
        wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
        wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        tex_entry(2), tex_entry(3),
    ] });
    let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    // (a program that isn't sound: its error said in full, with its line, never a crash)
    let made = std::time::Instant::now();
    let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
    let inner = dev.push_error_scope(wgpu::ErrorFilter::Internal);
    let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scene"), source: wgpu::ShaderSource::Wgsl(src.into()) });
    let pipe = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("scene"), layout: Some(&pl),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_full"), buffers: &[], compilation_options: Default::default() },
        primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_bg"), targets: &[Some(wgpu::ColorTargetState { format: OFF, blend: None, write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
        multiview_mask: None, cache: None,
    });
    // (a scene with points of its own over it: Soul II's dust)
    let dots = points.map(|n| {
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        (dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dots"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_dots"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() }, depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_dots"), targets: &[Some(wgpu::ColorTargetState { format: OFF, blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
            multiview_mask: None, cache: None,
        }), n)
    });
    let errs = [pollster::block_on(inner.pop()), pollster::block_on(scope.pop())];
    if let Some(e) = errs.iter().flatten().next() {
        eprintln!("NOT SOUND (lines count from head.wgsl's first):\n{e}");
        std::process::exit(1);
    }
    println!("made in {:.0} ms | {}", made.elapsed().as_secs_f32() * 1000., adapter.get_info().name);

    let ubuf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<G>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let smp = dev.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
    let target = |w, h| dev.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: OFF, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
    let blank = target(1, 1).create_view(&Default::default());
    // (what it reads, as gfx.rs's read(): the tile of numbers its noise comes from, or Soul II's figures)
    let souls = (grain || dots.is_some()).then(|| {
        let at = |x: u32, y: u32| {
            let mut h = (x % 512).wrapping_mul(1597334677) ^ (y % 512).wrapping_mul(3812015801);
            for (s, m) in [(16, 2246822519), (13, 3266489917)] {
                h = (h ^ h >> s).wrapping_mul(m);
            }
            (h >> 24) as u8
        };
        let i = if grain { image::GrayImage::from_fn(513, 513, |x, y| image::Luma([at(x, y)])) } else { image::open(root.join("../assets/souls.png")).expect("assets/souls.png (tools/souls.py makes it)").to_luma8() };
        let size = wgpu::Extent3d { width: i.width(), height: i.height(), depth_or_array_layers: 1 };
        let t = dev.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        queue.write_texture(t.as_image_copy(), &i, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(i.width()), rows_per_image: None }, size);
        t.create_view(&Default::default())
    });
    let group = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &[
        wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&smp) },
        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(souls.as_ref().unwrap_or(&blank)) },
        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&blank) },
    ] });
    let (beat, qf, oct, calm) = (num("--beat", 0.), num("--qf", 3.), num("--oct", 7.), has("--calm") as u8 as f32);
    let globals = |m: &Mood, t: f32, w: u32, h: u32| G {
        res: [w as f32, h as f32], bres: [w as f32, h as f32], c0: rgb(m.bg), c1: rgb(m.a), c2: rgb(m.b), f: m.fx, ink: rgb(m.ink),
        time: 40. + t * m.fx[2], since: t * m.fx[2], kick: beat, bass: beat, dither: 0.006, oct, qf, calm, gy: -0.36, ppp: 1., ..Default::default()
    };
    let draw = |g: G, w: u32, h: u32| -> image::RgbaImage {
        queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&g));
        let tex = target(w, h);
        let row = (w * 4).div_ceil(256) * 256;
        let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &tex.create_view(&Default::default()), &pipe, dots.as_ref(), &group, None);
        enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } }, tex.size());
        queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = dev.poll(wgpu::PollType::wait_indefinitely());
        let data = buf.slice(..).get_mapped_range().expect("the picture read back");
        let px = (0..h as usize).flat_map(|y| data[y * row as usize..][..w as usize * 4].iter().copied()).collect();
        image::RgbaImage::from_raw(w, h, px).unwrap()
    };

    let crop: Option<Vec<u32>> = opt("--crop").map(|c| c.split(',').filter_map(|v| v.trim().parse().ok()).collect());
    let words = opt("--words").map(|p| image::open(&p).unwrap_or_else(|e| { eprintln!("{p}: {e}"); std::process::exit(2) }).to_rgba8());
    let words = words.map(|i| { // (its height the window's, in its middle)
        let ww = i.width() * h / i.height();
        image::imageops::resize(&i, ww, h, image::imageops::FilterType::Triangle)
    });
    let cut = |mut im: image::RgbaImage| { if let Some(i) = &words { image::imageops::overlay(&mut im, i, (w as i64 - i.width() as i64) / 2, 0); } im };
    let cut = |im: image::RgbaImage| match crop.as_deref() { Some(&[x, y, cw, ch]) => image::imageops::crop_imm(&cut(im), x, y, cw, ch).to_image(), _ => cut(im) };
    let cells: Vec<image::RgbaImage> = picks.iter().flat_map(|m| at.iter().map(|t| cut(draw(globals(m, *t, w, h), w, h))).collect::<Vec<_>>()).collect();
    let (cw, ch) = cells[0].dimensions();
    let gap = if cells.len() > 1 { 4 } else { 0 };
    let mut sheet = image::RgbaImage::from_pixel((cw + gap) * at.len() as u32 - gap, (ch + gap) * picks.len() as u32 - gap, image::Rgba([90, 90, 90, 255]));
    for (i, c) in cells.iter().enumerate() {
        image::imageops::replace(&mut sheet, c, (i as u32 % at.len() as u32 * (cw + gap)) as i64, (i as u32 / at.len() as u32 * (ch + gap)) as i64);
    }
    sheet.save(out).expect("the picture written");
    println!("{out}: {} x {} | rows {} | columns {at:?}", sheet.width(), sheet.height(), picks.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", "));

    if has("--move") {
        // (the mean change of a pixel, 0-255, between two frames a second apart — playing, and paused at 0.35 of its pace)
        let m = picks[0];
        let dif = |a: f32, b: f32| { let (x, y) = (draw(globals(m, a, 480, 270), 480, 270), draw(globals(m, b, 480, 270), 480, 270)); x.iter().zip(y.iter()).map(|(p, q)| p.abs_diff(*q) as f64).sum::<f64>() / (480. * 270. * 3.) };
        let mean = |s: f32| (0..6).map(|i| dif(i as f32 * 1.7, i as f32 * 1.7 + s)).sum::<f64>() / 6.;
        println!("moves: {:.2} a second playing | {:.2} paused", mean(1.), mean(0.35));
    }
    if let Some(v) = opt("--jumps") {
        // (from a to b, 30 pictures a second: the greatest changes from one to the next against the ones about them — a cut
        // or a thing that comes out of nowhere stands out, whatever moves doesn't)
        let (a, b) = v.split_once(',').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?))).unwrap_or((0., 10.));
        let mut was: Option<image::RgbaImage> = None;
        let d: Vec<f32> = (0..((b - a) * 30.) as u32).map(|i| {
            let im = draw(globals(picks[0], a + i as f32 / 30., 480, 270), 480, 270);
            let d = was.as_ref().map_or(0., |w| w.iter().zip(im.iter()).map(|(p, q)| p.abs_diff(*q) as f64).sum::<f64>() / (480. * 270. * 3.)) as f32;
            was = Some(im);
            d
        }).collect();
        let about = |i: usize| { let mut v = d[i.saturating_sub(8).max(1)..(i + 9).min(d.len())].to_vec(); v.sort_by(f32::total_cmp); v[v.len() / 2] };
        let mut top: Vec<(f32, usize)> = (1..d.len()).map(|i| (d[i] / (about(i) + 0.05), i)).collect();
        top.sort_by(|x, y| y.0.total_cmp(&x.0));
        println!("jumps, {a} to {b} s: {}", top.iter().take(6).map(|(k, i)| format!("{:.2} s x{k:.2} ({:.2})", a + *i as f32 / 30., d[*i])).collect::<Vec<_>>().join(" | "));
        println!("a second's change, every 2 s: {}", d.chunks(60).map(|c| format!("{:.1}", c.iter().sum::<f32>() / c.len() as f32 * 30.)).collect::<Vec<_>>().join(" "));
    }
    if has("--cost") {
        // (a frame after another at 1920 x 1080, each timed by the card's own clock: the least, the card shared with others)
        let Some(qs) = (!stamps.is_empty()).then(|| dev.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 2 })) else { println!("no clock on this card"); return };
        let res = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let back = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let view = target(1920, 1080).create_view(&Default::default());
        let mut ms: Vec<f32> = (0..90).map(|i| {
            queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&globals(picks[0], at[0] + i as f32 * 0.3, 1920, 1080)));
            let mut enc = dev.create_command_encoder(&Default::default());
            pass(&mut enc, &view, &pipe, dots.as_ref(), &group, Some(&qs));
            enc.resolve_query_set(&qs, 0..2, &res, 0);
            enc.copy_buffer_to_buffer(&res, 0, &back, 0, 16);
            queue.submit([enc.finish()]);
            back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            let _ = dev.poll(wgpu::PollType::wait_indefinitely());
            let v: [u64; 2] = { let d = back.slice(..).get_mapped_range().expect("the clock read back"); bytemuck::pod_read_unaligned(&d) };
            back.unmap();
            v[1].wrapping_sub(v[0]) as f32 * queue.get_timestamp_period() / 1e6
        }).collect();
        ms.sort_by(f32::total_cmp);
        println!("cost at 1920 x 1080: least {:.2} ms | median {:.2} ms", ms[0], ms[ms.len() / 2]);
    }
}

fn pass(enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, dots: Option<&(wgpu::RenderPipeline, u32)>, group: &wgpu::BindGroup, qs: Option<&wgpu::QuerySet>) {
    let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
        depth_stencil_attachment: None,
        timestamp_writes: qs.map(|q| wgpu::RenderPassTimestampWrites { query_set: q, beginning_of_pass_write_index: Some(0), end_of_pass_write_index: Some(1) }),
        occlusion_query_set: None,
        multiview_mask: None,
    });
    rp.set_pipeline(pipe);
    rp.set_bind_group(0, group, &[]);
    rp.draw(0..3, 0..1);
    if let Some(d) = dots {
        rp.set_pipeline(&d.0);
        rp.draw(0..4, 0..d.1);
    }
}
