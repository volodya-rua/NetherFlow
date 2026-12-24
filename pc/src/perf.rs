// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What a frame costs, for the tests (NETHERFLOW_PERF set, with --log): each frame's own work on the processor — from the
// end of the app's wait for its 60 a second to the next frame, the drawing and the hand-over to the card included — and,
// where the graphics card can stamp its own clock, the card's work: from the backdrop's first pass to the end of egui's.
// At each --do step the frames since the step before are summed in the log: their least, median, 90th percentile and most
// (the least: the card shared with other programs — a game, say — the closest to what this one alone costs).
use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("NETHERFLOW_PERF").is_some())
}

/// NETHERFLOW_HEAVY, a test's: a phone's backdrop drawn so many times over a frame, as if its graphics were that much weaker.
pub fn heavy() -> u32 {
    static N: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("NETHERFLOW_HEAVY").ok().and_then(|v| v.parse().ok()).unwrap_or(1))
}

const STAMPS: wgpu::Features = wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS).union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES);

/// What the card is asked for: its clock, where it has one — the tests' frame costs, and the Background quality's own
/// pick by what a moving backdrop's frame costs the card (card_ms: settings.rs's check_speed).
pub fn features(a: &wgpu::Adapter) -> wgpu::Features {
    // (outside the tests only on the graphics built into the processor: a graphics card of its own asked for nothing new)
    // (nor a phone's: android.rs measures there)
    let want = on() || a.get_info().device_type == wgpu::DeviceType::IntegratedGpu && !cfg!(target_os = "android");
    if want && a.features().contains(STAMPS) { STAMPS } else { wgpu::Features::empty() }
}

// (the card's time for each frame whose backdrop moved, since check_speed last asked; the graphics built into the
// processor — no card of its own; and this frame's backdrop moving: its last stamp then put down outside the tests too)
static CARD: Mutex<Vec<f32>> = Mutex::new(Vec::new());
static BUILT_IN: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicBool = AtomicBool::new(false);

/// The graphics built into the processor, not a graphics card of its own (the Background quality starts lower there).
pub fn built_in() -> bool {
    BUILT_IN.load(Relaxed)
}

/// This frame's backdrop is drawn afresh (gfx.rs's Layer): the card's clock read for it.
pub fn moved() {
    MOVED.store(true, Relaxed);
}

/// The samples so far let go (check_speed: a pause, a step, a new page — none judged later).
pub fn card_ms_clear() {
    CARD.lock().unwrap().clear();
}

/// The card's median time a frame (ms) over the moving frames since the last ask: none without a clock, or under 5 frames.
pub fn card_ms() -> Option<f32> {
    let mut c = CARD.lock().unwrap();
    if c.len() < 5 {
        return None;
    }
    let mut v = std::mem::take(&mut *c);
    v.sort_by(f32::total_cmp);
    Some(v[v.len() / 2])
}

struct Seen {
    cpu: Vec<f32>,
    gpu: Vec<f32>,
    last: Option<Instant>,
}
static SEEN: Mutex<Seen> = Mutex::new(Seen { cpu: Vec::new(), gpu: Vec::new(), last: None });

/// A frame begins its own work (`entered`: when the app's frame began, before its wait): the one before ended then.
pub fn frame(entered: Instant) {
    if on() {
        let mut s = SEEN.lock().unwrap();
        if let Some(l) = s.last {
            s.cpu.push(entered.duration_since(l).as_secs_f32() * 1000.);
        }
        s.last = Some(Instant::now());
    }
}

/// The frames since the last step, summed (the tests' log).
pub fn log(q: &str) -> Vec<String> {
    if !on() {
        return Vec::new();
    }
    let mut s = SEEN.lock().unwrap();
    let (cpu, gpu) = (std::mem::take(&mut s.cpu), std::mem::take(&mut s.gpu));
    vec![format!("   perf {} frames | cpu {} | gpu {} | q {q}", cpu.len(), stats(cpu), stats(gpu))]
}

fn stats(mut v: Vec<f32>) -> String {
    if v.is_empty() {
        return "-".into();
    }
    v.sort_by(f32::total_cmp);
    let at = |q: f32| v[((v.len() - 1) as f32 * q).round() as usize];
    format!("{:.2} {:.2} {:.2} {:.2} ms", v[0], at(0.5), at(0.9), v[v.len() - 1])
}

// ---------- the card's clock: two stamps a frame, in one of 8 slots, read back a few frames later ----------
const N: usize = 8;

pub struct Gpu {
    qs: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: Vec<wgpu::Buffer>,
    stage: [u8; N], // (0 free, 1 both stamps asked for, 2 copied out in this frame's work, 3 being read back)
    mapped: Vec<Arc<AtomicBool>>,
    cur: Option<usize>,
    ending: bool,
    period: f32,
}

/// Made as the app starts, where the card has a clock (callback_resources).
pub fn gpu(rs: &egui_wgpu::RenderState) {
    BUILT_IN.store(rs.adapter.get_info().device_type == wgpu::DeviceType::IntegratedGpu, Relaxed);
    if !rs.device.features().contains(STAMPS) {
        return;
    }
    let d = &rs.device;
    let buf = |size, usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some("perf"), size, usage, mapped_at_creation: false });
    let g = Gpu {
        qs: d.create_query_set(&wgpu::QuerySetDescriptor { label: Some("perf"), ty: wgpu::QueryType::Timestamp, count: 2 * N as u32 }),
        resolve: buf(256 * N as u64, wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
        read: (0..N).map(|_| buf(16, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST)).collect(),
        stage: [0; N],
        mapped: (0..N).map(|_| Arc::new(AtomicBool::new(false))).collect(),
        cur: None,
        ending: false,
        period: rs.queue.get_timestamp_period(),
    };
    rs.renderer.write().callback_resources.insert(g);
}

/// The frame's work on the card begins (the backdrop's prepare, before its first pass): what came back is read, what was
/// copied out last frame is asked back, last frame's stamps are copied out, and this frame's first stamp is put down.
pub fn begin(enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) {
    let Some(g) = res.get_mut::<Gpu>() else { return };
    for s in 0..N {
        if g.stage[s] == 3 && g.mapped[s].swap(false, Relaxed) {
            if let Ok(v) = g.read[s].slice(..).get_mapped_range() {
                let t = |i: usize| u64::from_le_bytes(v[i * 8..i * 8 + 8].try_into().unwrap());
                if t(1) > t(0) {
                    let ms = ((t(1) - t(0)) as f64 * g.period as f64 / 1e6) as f32;
                    if on() {
                        SEEN.lock().unwrap().gpu.push(ms);
                    }
                    let mut c = CARD.lock().unwrap();
                    if c.len() < 1000 {
                        c.push(ms);
                    }
                }
            }
            g.read[s].unmap();
            g.stage[s] = 0;
        } else if g.stage[s] == 2 {
            let flag = g.mapped[s].clone();
            g.read[s].slice(..).map_async(wgpu::MapMode::Read, move |r| flag.store(r.is_ok(), Relaxed));
            g.stage[s] = 3;
        }
    }
    if let Some(c) = g.cur.take().filter(|c| g.stage[*c] == 1) {
        enc.resolve_query_set(&g.qs, 2 * c as u32..2 * c as u32 + 2, &g.resolve, 256 * c as u64);
        enc.copy_buffer_to_buffer(&g.resolve, 256 * c as u64, &g.read[c], 0, 16);
        g.stage[c] = 2;
    }
    g.cur = (0..N).find(|s| g.stage[*s] == 0);
    if let Some(c) = g.cur {
        enc.write_timestamp(&g.qs, 2 * c as u32);
    }
}

// (the frame's last thing drawn: its second stamp, after everything egui drew)
struct End;

impl egui_wgpu::CallbackTrait for End {
    fn prepare(&self, _: &wgpu::Device, _: &wgpu::Queue, _: &egui_wgpu::ScreenDescriptor, _: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        if let Some(g) = res.get_mut::<Gpu>() {
            g.ending = g.cur.is_some();
            if let Some(c) = g.cur {
                g.stage[c] = 1;
            }
        }
        Vec::new()
    }
    fn paint(&self, _: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        if let Some((c, g)) = res.get::<Gpu>().and_then(|g| g.cur.filter(|_| g.ending).map(|c| (c, g))) {
            rp.write_timestamp(&g.qs, 2 * c as u32 + 1);
        }
    }
}

/// After the frame is drawn: its last stamp's place, on top of everything (an empty pixel's paint).
pub fn end(ctx: &egui::Context) {
    // (outside the tests only on the built-in graphics, on a frame drawn anyway: a still one stays the same picture —
    // frame.rs draws none again)
    let moved = MOVED.swap(false, Relaxed);
    if moved && built_in() || on() && (moved || !cfg!(target_os = "android")) {
        let r = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1., 1.));
        ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::unique("perf"))).add(egui_wgpu::Callback::new_paint_callback(r, End));
    }
}

#[cfg(test)]
mod tests {
    // the summary: least, median, 90th percentile and most, whatever order the frames came in
    #[test]
    fn stats_are_ordered() {
        assert_eq!(super::stats(vec![5., 1., 3., 2., 4.]), "1.00 3.00 5.00 5.00 ms");
        assert_eq!(super::stats(Vec::new()), "-");
    }
}
