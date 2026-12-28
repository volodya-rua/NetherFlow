// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Redline's races (the page's race/race.js, and "Redline's races" in its index.html): on Extreme+, a 3D race behind the
// lyrics — real circuits and what's round them from the map (assets/race/maps: OpenStreetMap's), real cars
// (assets/race/cars, each with its credit in cars.json) — drawn into the backdrop's own picture once a frame of it is
// made (till then the theme's own backdrop is the one seen), faded in over .6 s; each song its own circuit, its name up
// for a few seconds as on television. Loaded once, on a thread of its own (its programs and the cars on the graphics
// card: the page's worker), as a song plays with Redline on, or at once from Settings › 3D race; a song's circuit made
// on a thread too. The parts: track.rs (the lap), world.rs (what's round it), paint.rs (the pictures it's painted in),
// glb.rs (the cars' files), field.rs (the race and its film), gpu.rs (drawing it), dfg.rs (a table of three.js's).
mod dfg;
mod field;
mod glb;
mod gpu;
mod paint;
mod track;
mod world;

use crate::island::{bez, EASE};
use crate::settings::{Kind, Row};
use crate::{App, View};
use eframe::egui::{self, epaint::Vertex, pos2, Color32, Mesh};
use eframe::egui_wgpu::{self, wgpu};
use field::{Field, PACK};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

/// The circuits: their laps (tracks.json: name, country, length, points), in the page's order — a song's is picked by
/// its place here.
pub const TRACKS: &[u8] = include_bytes!("../assets/race/tracks.json");
pub const KEYS: [&str; 8] = ["spa", "monza", "suzuka", "interlagos", "nurburgring", "zandvoort", "imola", "redbullring"];
const MAPS: [&[u8]; 8] = [
    include_bytes!("../assets/race/maps/spa.json"),
    include_bytes!("../assets/race/maps/monza.json"),
    include_bytes!("../assets/race/maps/suzuka.json"),
    include_bytes!("../assets/race/maps/interlagos.json"),
    include_bytes!("../assets/race/maps/nurburgring.json"),
    include_bytes!("../assets/race/maps/zandvoort.json"),
    include_bytes!("../assets/race/maps/imola.json"),
    include_bytes!("../assets/race/maps/redbullring.json"),
];
// the cars, built in (the page downloads them once: here they come with the app) — only those cars.json lists
const CARS: &[u8] = include_bytes!("../assets/race/cars.json");
const FILES: [(&str, &[u8]); 5] = [
    ("porsche-930.glb", include_bytes!("../assets/race/cars/porsche-930.glb")),
    ("revuelto.glb", include_bytes!("../assets/race/cars/revuelto.glb")),
    ("hoonicorn.glb", include_bytes!("../assets/race/cars/hoonicorn.glb")),
    ("temerario.glb", include_bytes!("../assets/race/cars/temerario.glb")),
    ("m4-csl.glb", include_bytes!("../assets/race/cars/m4-csl.glb")),
];
// a second of a model on the track, in another colour (the page's)
const PAINTS: [u32; 7] = [0xb0101c, 0x0c3f94, 0xe6e6e6, 0x121212, 0xf06400, 0x0d4f2e, 0xe8b800];
const CREDIT: &str = "Map data © OpenStreetMap contributors";

/// A circuit's map (what's round it).
pub fn map(key: &str) -> Option<&'static [u8]> {
    KEYS.iter().position(|k| *k == key).map(|i| MAPS[i])
}
/// A car's file, by its name in cars.json.
pub fn car_file(name: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|f| f.0 == name).map(|f| f.1)
}
fn tracks() -> &'static serde_json::Value {
    static J: OnceLock<serde_json::Value> = OnceLock::new();
    J.get_or_init(|| serde_json::from_slice(TRACKS).unwrap_or_default())
}

static FLAG: OnceLock<String> = OnceLock::new();
/// --race <circuit>: the race on without the theme (the tests'), always on that circuit — or, given anything else, on
/// each song's own.
pub fn flag(v: Option<String>) {
    let _ = FLAG.set(v.unwrap_or_default());
}
fn forced() -> Option<&'static str> {
    KEYS.iter().copied().find(|k| FLAG.get().is_some_and(|f| f == k))
}

pub(crate) static GPU: crate::crash::Of<(wgpu::Device, wgpu::Queue)> = crate::crash::Of::new();
/// The graphics card the window draws with (main.rs, as the app starts): the race's programs and pictures are made on it.
pub fn gpu(rs: &egui_wgpu::RenderState) {
    GPU.set((rs.device.clone(), rs.queue.clone()));
}

// (a frame of the race for the backdrop to draw: made with the screen, drawn as the backdrop is — paint)
type Job = (Arc<Ready>, Arc<Live>, gpu::Scene);
static DRAW: Mutex<Option<Job>> = Mutex::new(None);

/// The graphics card gone (main.rs, forget): a frame made for it and not drawn yet goes with it.
#[cfg(target_os = "android")]
pub fn gone() {
    GPU.clear();
    crate::crash::aside(DRAW.lock().unwrap_or_else(|e| e.into_inner()).take());
}

/// gfx.rs's door: the race's frame, when there's one, drawn into the backdrop's picture over what's there.
pub fn paint(enc: &mut wgpu::CommandEncoder, out: &wgpu::TextureView) {
    let job = DRAW.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((r, l, s)) = job {
        r.gpu.draw(enc, &l.c, &r.cars, &s, out);
    }
}

/// What's known of a car model: its name, its size, its numbers (cars.json), its glows and its wheels (where, front,
/// how big).
struct Spec {
    name: String,
    len: f32,
    wid: f32,
    hgt: f32,
    power: f32,
    grip: f32,
    drift: bool,
    lamps: Vec<([f32; 3], bool)>,
    wheels: Vec<([f32; 3], bool, f32)>,
}

impl Spec {
    fn of(m: &glb::Model, cfg: &serde_json::Value) -> Spec {
        let num = |k: &str| cfg[k].as_f64().unwrap_or(0.97) as f32;
        Spec { name: m.name.clone(), len: m.len, wid: m.wid, hgt: m.hgt, power: num("perf"), grip: num("grip"), drift: cfg["style"] == "drift", lamps: m.lamps.clone(), wheels: m.wheels.iter().map(|w| (w.mid, w.front, w.r)).collect() }
    }
}

/// The race loaded: its programs and pictures, the cars on the card, each model's spec, the cars that didn't come and
/// why, the theme's two colours when it was (its light strips', its town glow's).
pub struct Ready {
    gpu: gpu::Gpu,
    cars: Vec<gpu::Car>,
    specs: Vec<Spec>,
    errors: Vec<String>,
    pal: [[f32; 4]; 2],
}

/// A circuit raced on: its lap, its scenery (on the card too), where round it the field was put.
pub struct Live {
    t: track::Track,
    w: world::World,
    c: gpu::Circuit,
    at: f32,
}

enum Load {
    Car(usize, usize),
    Ready(Arc<Ready>),
    Failed(String),
}

// the circuit's name, as on television: its lines (each picture and its baseline; the line's height, its baseline, how
// wide it's laid out — in points), for which song, since when
struct Line {
    tex: egui::TextureHandle,
    size: [f32; 2],
    base: f32,
    h: f32,
    at: f32,
    w: f32,
}
struct Tag {
    song: String,
    at: f64,
    lines: Vec<Line>,
}

/// The race's own memory (App::race).
pub struct State {
    on: bool,
    status: String, // (Settings › 3D race: what's happening, once it's begun)
    loading: bool,
    retry: f64, // (no cars last time: tried again after this, the app's clock)
    rx: Option<mpsc::Receiver<Load>>,
    ready: Option<Arc<Ready>>,
    field: Option<Field>,
    live: Option<Arc<Live>>,
    making: Option<mpsc::Receiver<Live>>,
    song: String,              // (whose circuit it is: the song's id)
    info: Option<&'static str>, // (its circuit, for the tag)
    tag: Option<Tag>,
    show: bool,
    fade: (f32, f32, f64), // (its opacity as the page's CSS has it: from, to, since when)
    kmh: Option<f32>,
    scale: f32, // (its picture's size: smaller while frames come too slowly)
    ema: f32,
    ema_at: f64,
    prev: f64,
    kind: Option<&'static str>, // (tests: the part of the song, as the lyrics would say it)
    drew: u64,
    last: [u32; 2],
}

impl Default for State {
    fn default() -> Self {
        State { on: false, status: String::new(), loading: false, retry: 0., rx: None, ready: None, field: None, live: None, making: None, song: String::new(), info: None, tag: None, show: false, fade: (0., 0., 0.), kmh: None, scale: 1., ema: 1. / 60., ema_at: 0., prev: 0., kind: None, drew: 0, last: [0, 0] }
    }
}

/// What a press (or a test's step) does: Load now; a circuit (the field put a third of the way round); a shot, a car
/// to film, the part of the song — each kept till another (none: the film's own).
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Load,
    Track(&'static str),
    Shot(Option<&'static str>),
    Hero(Option<usize>),
    Kind(Option<&'static str>),
}

fn lin(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
fn hex(h: u32) -> [f32; 3] {
    [lin((h >> 16 & 255) as f32 / 255.), lin((h >> 8 & 255) as f32 / 255.), lin((h & 255) as f32 / 255.)]
}
fn c01(x: f32) -> f32 {
    x.clamp(0., 1.)
}

// the song's id as the page sums it (each character's first UTF-16 unit): its circuit, and where round it the field is
fn hsh(key: &str) -> u32 {
    key.chars().fold(0u32, |h, ch| h.wrapping_mul(31).wrapping_add(ch.encode_utf16(&mut [0; 2])[0] as u32))
}

// the loader (the page's create): the programs, then each car as cars.json lists them, onto the card
fn load(tx: mpsc::Sender<Load>, ctx: egui::Context, pal: [[f32; 4]; 2]) {
    let say = |m: Load| {
        let _ = tx.send(m);
        ctx.request_repaint();
    };
    let Some((dev, q)) = GPU.get().map(|g| (*g).clone()) else { return say(Load::Failed("no graphics card to draw it on".into())) };
    let gpu = gpu::Gpu::new(dev, q);
    let list: Vec<serde_json::Value> = serde_json::from_slice(CARS).unwrap_or_default();
    let (mut cars, mut specs, mut errors) = (Vec::new(), Vec::new(), Vec::new());
    for cfg in &list {
        let file = cfg["file"].as_str().unwrap_or_default();
        let name = cfg["name"].as_str().unwrap_or(file);
        let len = cfg["len"].as_f64().unwrap_or(4.5) as f32;
        match car_file(file).ok_or_else(|| "not built in".to_string()).and_then(|b| glb::model(name, b, len)) {
            Ok(mut m) => {
                say(Load::Car(specs.len() + 1, list.len()));
                specs.push(Spec::of(&m, cfg));
                cars.push(gpu.car(&mut m));
            }
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    if specs.is_empty() {
        // (the same reason for each said once)
        let mut why: Vec<&str> = Vec::new();
        for e in &errors {
            let r = e.split_once(": ").map_or(e.as_str(), |x| x.1);
            if !why.contains(&r) {
                why.push(r);
            }
        }
        return say(Load::Failed(format!("the cars: {}", if why.is_empty() { "none listed".to_string() } else { why.join(" | ") })));
    }
    say(Load::Ready(Arc::new(Ready { gpu, cars, specs, errors, pal })));
}

// a circuit made (the page's build): its lap, what's round it, its ground's colours, onto the card
fn make(r: Arc<Ready>, key: &'static str, at: f32, tx: mpsc::Sender<Live>, ctx: egui::Context) {
    let tr = &tracks()["tracks"][key];
    let pts: Vec<f64> = tr["pts"].as_array().map(|a| a.iter().filter_map(|v| v.as_f64()).collect()).unwrap_or_default();
    let mut t = track::sample(&pts, tr["len"].as_f64().unwrap_or(0.));
    let m = paint::Map::parse(map(key).unwrap_or_default());
    let w = world::build(key, &mut t, &m);
    let cover = paint::cover(&m, w.x0, w.z0, w.sx, w.sz);
    let c = r.gpu.circuit(&w, &cover);
    let _ = tx.send(Live { t, w, c, at });
    ctx.request_repaint();
}

// the field: the models in turn, then a second of the first ones in the page's other colours
fn field_of(specs: &[Spec], seed: u64) -> Field {
    let cars = (0..PACK)
        .map(|k| {
            let m = k % specs.len();
            let s = &specs[m];
            field::Car::new(m, &s.name, s.len, s.wid, s.hgt, s.power, s.grip, s.drift, s.wheels.iter().map(|w| w.2).collect(), k, (k >= specs.len()).then(|| hex(PAINTS[k % PAINTS.len()])))
        })
        .collect();
    Field::new(cars, seed)
}

type V3 = [f32; 3];
type M4 = [[f32; 4]; 4];
fn add(a: V3, b: V3, k: f32) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dist(a: V3, b: V3) -> f32 {
    let d = add(a, b, -1.);
    dot(d, d).sqrt()
}
fn mul(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|c| std::array::from_fn(|r| (0..4).map(|k| a[k][r] * b[c][k]).sum()))
}
fn placed(p: V3, r: [[f32; 3]; 3]) -> M4 {
    [[r[0][0], r[0][1], r[0][2], 0.], [r[1][0], r[1][1], r[1][2], 0.], [r[2][0], r[2][1], r[2][2], 0.], [p[0], p[1], p[2], 1.]]
}

// A frame for the card (the page's lights, its sprites and points, its trails and reflections, its composer's numbers):
// the camera, the cars and their wheels, what glows, the lens. `fade`: how far faded in.
#[allow(clippy::too_many_arguments)]
fn scene(f: &Field, w: &world::World, specs: &[Spec], pal: [[f32; 4]; 2], size: [u32; 2], now: f64, kick: f32, kind: &str, fade: f32) -> gpu::Scene {
    let cam = &f.cam;
    // three's lookAt: the camera's back, right and up
    let mut z = add(cam.p, cam.look, -1.);
    if dot(z, z) < 1e-12 {
        z = [0., 0., 1.];
    }
    let mut z = world::norm(z);
    if dot(cross(cam.up, z), cross(cam.up, z)) < 1e-12 {
        z = world::norm(add(z, [1e-4, 0., 1e-4], 1.));
    }
    let x = world::norm(cross(cam.up, z));
    let y = cross(z, x);
    let view: M4 = [[x[0], y[0], z[0], 0.], [x[1], y[1], z[1], 0.], [x[2], y[2], z[2], 0.], [-dot(x, cam.p), -dot(y, cam.p), -dot(z, cam.p), 1.]];
    let (near, far) = (0.1, 7000.);
    let tan = (cam.fov.to_radians() / 2.).tan();
    let aspect = size[0] as f32 / size[1].max(1) as f32;
    let (a, b) = (near / (far - near), near * far / (far - near)); // (the depth reversed: near 1, far 0)
    let proj: M4 = [[1. / tan / aspect, 0., 0., 0.], [0., 1. / tan, 0., 0.], [0., 0., a, -1.], [0., 0., b, 0.]];
    let hero = &f.cars[f.shot.hero.min(f.cars.len() - 1)];
    let hr = field::euler(hero.rot);
    let fw = field::rotate(&hr, [0., 0., 1.]);
    let beam_p = add(add(hero.pos, fw, hero.len / 2.), [0., hero.hgt * 0.45, 0.], 1.);
    let beam_d = world::norm(add(beam_p, add(hero.pos, fw, 30.), -1.));
    let mut fu = gpu::FrameU {
        vp: mul(&proj, &view),
        view,
        cam: [cam.p[0], cam.p[1], cam.p[2], f.clock as f32],
        right: [x[0], x[1], x[2], 2.2 + kick * 6.],
        up: [y[0], y[1], y[2], f.led_off.rem_euclid(1.)],
        fwd: [-z[0], -z[1], -z[2], tan],
        res: [size[0] as f32, size[1] as f32, size[1] as f32 / 2., size[1] as f32 * 0.55],
        beam_p: [beam_p[0], beam_p[1], beam_p[2], 1.],
        beam_d: [beam_d[0], beam_d[1], beam_d[2], 0.],
        pal_a: pal[0],
        pal_b: pal[1],
        cover: [w.x0, w.z0, w.sx, w.sz],
        ..Default::default()
    };
    for (k, p) in f.lamps.iter().enumerate() {
        fu.lamps[k] = [p[0], p[1], p[2], 1.];
    }
    let g = |p: V3, kind: f32, size: [f32; 2], fog: bool, c: [f32; 4]| gpu::Glow { p, kind, size, fog: fog as u8 as f32, _p: 0., c };
    let (mut add_g, mut alpha_g) = (Vec::new(), Vec::new());
    // the floodlights' glows, the start lights (one more on each beat of a build), the crowd, the smoke, the sparks
    add_g.extend(w.dots.iter().map(|p| g(*p, 1., [5., 5.], false, [2.2, 2.05, 1.8, 1.])));
    add_g.extend(w.starts.iter().take(f.start_n).map(|p| g(*p, 0., [1.5, 1.5], true, [9., 0.25, 0.2, 1.])));
    alpha_g.extend(w.crowd.iter().zip(&f.crowd).map(|((p, _), c)| g(*p, 1., [0.7, 0.7], true, [c[0], c[1], c[2], 1.])));
    alpha_g.extend(f.puffs.iter().filter(|x| x.2 < 1.).map(|(p, _, age)| g(*p, 2., [0.6 + age * 2.4, 0.], false, [0.14, 0.15, 0.17, (1. - age) * (1. - age) * 0.035])));
    add_g.extend(f.sparks.iter().filter(|x| x.2 > 0.).map(|(p, ..)| g(*p, 1., [0.22, 0.22], true, [9., 3.6, 0.9, 1.])));
    // the cars: each where it is, its wheels turning (the front ones steering), its lamps, its shadow, its reflections
    let (mut cars, mut fx_add, mut fx_alpha) = (Vec::new(), Vec::new(), Vec::new());
    let quad = |out: &mut Vec<gpu::Fx>, kind: f32, v: [(V3, [f32; 4], [f32; 2]); 4]| {
        for i in [0, 1, 2, 0, 2, 3] {
            out.push(gpu::Fx { p: v[i].0, kind, c: v[i].1, uv: v[i].2 });
        }
    };
    let mut wet = 0;
    for c in &f.cars {
        let Some(s) = specs.get(c.model) else { continue };
        let r = field::euler(c.rot);
        let m = placed(c.pos, r);
        let on = |p: V3| add(c.pos, field::rotate(&r, p), 1.);
        let wheels = s
            .wheels
            .iter()
            .enumerate()
            .map(|(i, (mid, front, _))| {
                let (sy, cy) = if *front { c.steer.sin_cos() } else { (0., 1.) };
                let (sx, cx) = c.spin.get(i).copied().unwrap_or(0.).sin_cos();
                mul(&m, &placed(*mid, [[cy, 0., -sy], [sx * sy, cx, sx * cy], [cx * sy, -sx, cx * cy]]))
            })
            .collect();
        let paint = c.paint.map_or([0.; 4], |p| [p[0], p[1], p[2], 1.]);
        cars.push(gpu::DrawCar { model: c.model, m, wheels, paint, glow: if c.braking { 4. } else { 1.2 } });
        for (lp, front) in &s.lamps {
            let p = on(*lp);
            let op = c01((dist(p, cam.p) - 1.2) / 4.); // (a glow right by the lens would white the picture out)
            let (col, sz) = if *front { ([3.2, 3.4, 3.8], 0.38) } else { ([4. * if c.braking { 2.4 } else { 1. }, 0.15 * if c.braking { 2.4 } else { 1. }, 0.18 * if c.braking { 2.4 } else { 1. }], 0.32) };
            add_g.push(g(p, 0., [sz, sz], true, [col[0], col[1], col[2], op]));
            // its reflection: down on the road, stretched toward the camera
            if wet < PACK * 4 {
                wet += 1;
                let (dx, dz) = (cam.p[0] - p[0], cam.p[2] - p[2]);
                let yaw = dx.atan2(dz);
                let (ww, ll) = (if *front { 0.9 } else { 0.7 }, (if *front { 9. } else { 6.5f32 }).min(dx.hypot(dz) * 0.45));
                let (sw, cw) = yaw.sin_cos();
                let (across, along) = ([cw, 0., -sw], [sw, 0., cw]);
                let o = [p[0], c.pos[1] + 0.06, p[2]];
                let col = if *front { [0.9, 1., 1.2, 1.] } else { [1.4, 0.08, 0.1, 1.] };
                let at = |u: f32, v: f32| (add(add(o, across, (u - 0.5) * ww), along, v * ll), col, [u, v]);
                quad(&mut fx_add, 1., [at(0., 0.), at(1., 0.), at(1., 1.), at(0., 1.)]);
            }
        }
        // its headlights: a pool of light on the road ahead (the hero's own beam already lights its road), a faint beam
        // in the night haze, and, turned toward the camera, a glare with a soft bloom round each lamp
        let fw = field::rotate(&r, [0., 0., 1.]);
        let nose = on([0., 0., c.len / 2.]);
        let to_cam = add(cam.p, nose, -1.);
        let face = c01(dot(fw, to_cam) / dot(to_cam, to_cam).sqrt().max(1e-3));
        if !std::ptr::eq(c, hero) {
            let side = [fw[2], 0., -fw[0]];
            let at = |u: f32, v: f32| {
                let w = 2. + v * 6.;
                (add(add(on([0., 0.06, c.len / 2.]), side, (u - 0.5) * w), fw, v * 24.), [0.5, 0.55, 0.62, 1.], [u, v])
            };
            quad(&mut fx_add, 3., [at(0., 0.), at(1., 0.), at(1., 1.), at(0., 1.)]);
        }
        let bp = on([0., c.hgt * 0.4, c.len / 2.]);
        let bs = cross(fw, add(cam.p, bp, -1.));
        let bl = dot(bs, bs).sqrt();
        if bl > 1e-3 {
            let bs = [bs[0] / bl, bs[1] / bl, bs[2] / bl];
            let at = |u: f32, v: f32| (add(add(bp, bs, (u - 0.5) * (1.4 + v * 5.)), fw, v * 22.), [0.05, 0.055, 0.07, 1.], [u, v]);
            quad(&mut fx_add, 1., [at(0., 0.), at(1., 0.), at(1., 1.), at(0., 1.)]);
        }
        for (lp, front) in &s.lamps {
            if *front && face > 0.5 {
                let p = on(*lp);
                let k = ((face - 0.5) * 2.).powi(3) * c01((dist(p, cam.p) - 3.) / 12.);
                add_g.push(g(p, 0., [3.2, 3.2], true, [0.55, 0.6, 0.75, k]));
            }
        }
        // an anamorphic lens's streak across the headlights; a flame from the exhaust as it lifts off
        if let Some((lp, _)) = s.lamps.first() {
            add_g.push(g(on([0., lp[1], lp[2]]), 0., [6., 0.12], true, [0.5, 1.1, 2.2, 1.]));
        }
        if now - c.pop_at < 70. {
            add_g.push(g(on([0., 0.35, -c.len / 2. - 0.15]), 0., [0.6, 0.6], true, [6., 2.6, 0.8, 1.]));
        }
        let corner = |u: f32, v: f32| (on([(u - 0.5) * c.wid * 1.5, 0.05, (v - 0.5) * c.len * 1.25]), [0., 0., 0., 1.], [u, v]);
        quad(&mut fx_alpha, 2., [corner(0., 0.), corner(1., 0.), corner(1., 1.), corner(0., 1.)]);
    }
    // the light trails: a thin ribbon facing the camera through each tail light's last places, bright in the middle and
    // fading behind the car (about three pixels wide however near, so never a stripe), and its blurred mirror in the wet road
    const TRAIL: usize = 40;
    for c in &f.cars {
        let road = c.pos[1];
        for tr in &c.trail {
            let n = tr.len().min(TRAIL);
            for (mirror, (wk, ak)) in [(false, (1., 1.)), (true, (2.6, 0.3))] {
                let at = |i: usize| {
                    let p = tr[i.min(n - 1)];
                    if mirror { [p[0], 2. * road - p[1], p[2]] } else { p }
                };
                let vert = |i: usize| {
                    let (p, q) = (at(i), at(i + 1));
                    let side = cross(add(q, p, -1.), add(cam.p, p, -1.));
                    let sl = dot(side, side).sqrt();
                    let side = if sl > 1e-9 { [side[0] / sl, side[1] / sl, side[2] / sl] } else { [0.; 3] }; // (three's: none where it has no way)
                    let k = i as f32 / n.max(2) as f32;
                    let d = dist(p, cam.p);
                    let a = (1. - k).powf(1.5) * if i + 1 < n { 1. } else { 0. } * 3.2 * ak * c01((d - 4.) / 10.);
                    let s = (d * 0.0032).min(0.06) * wk * (1. - k * 0.5);
                    ([add(p, side, s), add(p, side, -s)], [a, a * 0.05, a * 0.07, 1.])
                };
                for i in 0..n.saturating_sub(1) {
                    let ((p0, c0), (p1, c1)) = (vert(i), vert(i + 1));
                    quad(&mut fx_add, 0., [(p0[0], c0, [0., 0.]), (p0[1], c0, [1., 0.]), (p1[1], c1, [1., 1.]), (p1[0], c1, [0., 1.])]);
                }
            }
        }
    }
    // the composer's numbers (bloom, then the lens)
    let drop = kind == "drop";
    let punch = 1. - c01(((now - f.shot.at) / 300.) as f32);
    let lens = gpu::Lens {
        bloom: 0.5 + kick * 0.45 + if drop { 0.2 } else { 0. },
        blur: (if drop { 0.05 + kick * 0.06 } else { 0.015 }) * c01(hero.v / 60.) * if f.ts > 0.5 { 1. } else { 0.2 } + if matches!(f.shot.kind, "wheel" | "low") { 0.03 } else { 0. },
        ca: 0.003 + kick * 0.006 + punch * if drop { 0.01 } else { 0. },
        time: (now % 1000.) as f32,
        flash: f.flash,
    };
    add_g.iter_mut().for_each(|x| x.fog *= 2.); // (added glows take the fog alone: the air behind already glows)
    gpu::Scene { size, f: fu, cars, add: add_g, alpha: alpha_g, fx_add, fx_alpha, lens, fade, fresh: true }
}

impl App {
    fn race_on(&self) -> bool {
        // (carOn: Redline at Extreme+ on a computer — or the tests' flag)
        FLAG.get().is_some() || self.store.get("netherflow.skin") == "Redline" && self.bgq().name == "Extreme+"
    }

    fn race_alpha(&self, now: f64) -> f32 {
        let (a, b, at) = self.race.fade;
        a + (b - a) * bez(EASE, (((now - at) / 0.6) as f32).clamp(0., 1.))
    }

    fn race_show(&mut self, on: bool, now: f64) {
        if self.race.show != on {
            self.race.fade = (self.race_alpha(now), on as u8 as f32, now);
            self.race.show = on;
        }
    }

    // (raceLoad) once: the programs and the cars, on a thread of their own
    fn race_load(&mut self) {
        if self.race.ready.is_some() || self.race.loading {
            return;
        }
        self.race.loading = true;
        self.race.status = "Loading the race…".into();
        let (tx, rx) = mpsc::channel();
        self.race.rx = Some(rx);
        let (ctx, m) = (self.ctx.clone(), self.mood_now());
        let pal = [hex(m.a), hex(m.b)].map(|c| [c[0], c[1], c[2], 1.]);
        std::thread::spawn(move || load(tx, ctx, pal));
    }

    // a circuit for the field: made on a thread (the last one raced on till it's ready), or this one again — the field
    // put somewhere else round it
    fn race_circuit(&mut self, key: &'static str, at: f32) {
        let Some(r) = self.race.ready.clone() else { return };
        if let (Some(l), None) = (self.race.live.as_ref(), self.race.making.as_ref()) {
            if l.w.key == key {
                if let Some(f) = self.race.field.as_mut() {
                    f.place(&l.t, at * l.t.len);
                    f.clock = 0.;
                }
                return;
            }
        }
        let (tx, rx) = mpsc::channel();
        self.race.making = Some(rx);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || make(r, key, at, tx, ctx));
    }

    // what the threads have to say
    fn race_poll(&mut self) {
        loop {
            let Some(m) = self.race.rx.as_ref().map(|rx| rx.try_recv()) else { break };
            match m {
                Ok(Load::Car(n, all)) => self.race.status = format!("Loading the cars: {n} of {all}…"),
                Ok(Load::Ready(r)) => {
                    let f = field_of(&r.specs, crate::epoch_ms() as u64);
                    let mut names: Vec<&str> = f.cars.iter().map(|c| c.name.as_str()).collect();
                    names.sort();
                    names.dedup();
                    let didnt = if r.errors.is_empty() { String::new() } else { format!(" (didn't load: {})", r.errors.join(" | ")) };
                    self.race.status = format!("Ready: {} cars on 8 circuits{didnt}. It shows as a song plays.", names.len());
                    (self.race.field, self.race.ready, self.race.loading, self.race.rx) = (Some(f), Some(r), false, None);
                    break;
                }
                Ok(Load::Failed(e)) => self.race_failed(e),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => self.race_failed("the race didn't start".into()),
            }
        }
        match self.race.making.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(l)) => {
                if let Some(f) = self.race.field.as_mut() {
                    f.track(&l.t);
                    f.place(&l.t, l.at * l.t.len);
                    f.clock = 0.;
                    f.crowd = l.w.crowd.iter().map(|c| c.1).collect();
                }
                (self.race.live, self.race.making) = (Some(Arc::new(l)), None);
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => self.race.making = None,
            _ => {}
        }
    }

    // the part of the song the lyrics are in (the page's songPart): a chorus (drop), its build, a verse (flow), a break
    // (no words) — by the song map's rows (lyrics.rs); a verse without timed lines
    fn race_part(&self) -> &'static str {
        let (t, dur) = self.clock();
        let Some((name, .., brk)) = self.lyrics_parts(dur).into_iter().filter(|p| p.1 <= t).last() else { return "flow" };
        let n = name.to_lowercase();
        let has = |w: [&str; 3]| w.iter().any(|w| n.contains(w));
        if brk {
            "break"
        } else if has(["pre", "build", "bridge"]) {
            "build"
        } else if has(["chorus", "hook", "drop"]) {
            "drop"
        } else {
            "flow"
        }
    }

    // no cars this time: tried again in a while, what went wrong said in Settings
    fn race_failed(&mut self, e: String) {
        (self.race.loading, self.race.rx, self.race.retry) = (false, None, self.t + 20.);
        self.race.status = format!("Couldn't load: {e}");
    }

    /// Each frame, as the backdrop's made ready (screen.rs): the race (raceFrame) — loaded, the song's circuit, a frame
    /// of it for the backdrop to draw — while it's on and the stage can be seen (no full page over it, not the
    /// Visualiser, a song); faded out over its last frame otherwise. Says whether the backdrop's drawn afresh and its
    /// share of the window's pixels while the race is seen (the page's: 1.5 a point at most), its grain left to it.
    #[allow(clippy::too_many_arguments)]
    pub fn race_frame(&mut self, gl: &mut crate::gfx::Globals, draw: bool, res: f32, kick: f32, vis: bool, w: f32, h: f32, ppp: f32) -> (bool, f32) {
        let now = self.t;
        self.race_poll();
        self.race.on = self.race_on();
        // (a full page over it, or Drive mode's solid screen over the whole window: nothing of it drawn under that — trip.rs)
        let covered = self.drive_covers() || matches!(self.page, Some(View::Search | View::Artist(_) | View::Album(_) | View::About)) || self.folder_bg().is_some() || self.soul_in(true); // (Lyrics animation's Soul: its own background — lyrics.rs) (a folder's own background over the theme's race: folderpics.rs)
        let song = self.pl.current.as_ref().map(|c| c.id.clone());
        let mut fresh = None;
        match song {
            Some(id) if self.race.on && !covered && !vis => {
                if self.race.ready.is_none() {
                    if now > self.race.retry {
                        self.race_load();
                    }
                } else {
                    if self.race.song != id {
                        // a song: its circuit (the same each time it plays), the field somewhere round it
                        let k = hsh(&id);
                        let key = forced().unwrap_or(KEYS[k as usize % KEYS.len()]);
                        self.race_circuit(key, (k % 997) as f32 / 997.);
                        (self.race.song, self.race.info) = (id, Some(key));
                    }
                    let kind = self.race.kind.unwrap_or_else(|| self.race_part());
                    if let (Some(r), Some(l), Some(f)) = (self.race.ready.clone(), self.race.live.clone(), self.race.field.as_mut()) {
                        let energy = (self.bass_s * 1.4).min(1.);
                        let v = f.frame(&l.t, &l.w, self.flow * 1000., true, kick, energy, self.playing, kind, &|m| r.specs.get(m).map_or(Vec::new(), |s| s.lamps.clone()));
                        self.race.kmh = v.map(|v| (v * 3.6).round());
                        fresh = v.map(|_| (r, l, kind));
                    }
                }
            }
            _ => self.race_show(false, now),
        }
        if let Some((r, l, kind)) = fresh {
            self.race_show(true, now); // (once a race is drawn: till then the theme's own backdrop)
            // the picture's size: smaller while frames come too slowly, back up when there's room
            let dt = (now - self.race.prev).clamp(0., 0.05) as f32;
            self.race.prev = now;
            self.race.ema += (dt - self.race.ema) * 0.05;
            if now - self.race.ema_at > 2. {
                self.race.ema_at = now;
                if self.race.ema > 1. / 48. && self.race.scale > 0.55 {
                    self.race.scale -= 0.1;
                } else if self.race.ema < 1. / 70. && self.race.scale < 1. {
                    self.race.scale = (self.race.scale + 0.05).min(1.);
                }
            }
            let k = ppp.min(1.5) * self.race.scale;
            let size = [((w * k) as u32).max(1), ((h * k) as u32).max(1)];
            let s = scene(self.race.field.as_ref().unwrap(), &l.w, &r.specs, r.pal, size, now * 1000., kick, kind, self.race_alpha(now));
            if !self.phone_plain() {
                *DRAW.lock().unwrap_or_else(|e| e.into_inner()) = Some((r, l, s));
            }
            (self.race.drew, self.race.last) = (self.race.drew + 1, size);
        } else {
            self.race.prev = now;
        }
        let a = self.race_alpha(now);
        if a <= 0. {
            return (draw, res);
        }
        if !self.race.show {
            // (out of sight: its last frame, fading)
            if let (Some(r), Some(l)) = (self.race.ready.clone(), self.race.live.clone()) {
                let s = gpu::Scene { size: self.race.last, f: Default::default(), cars: Vec::new(), add: Vec::new(), alpha: Vec::new(), fx_add: Vec::new(), fx_alpha: Vec::new(), lens: Default::default(), fade: a, fresh: false };
                *DRAW.lock().unwrap_or_else(|e| e.into_inner()) = Some((r, l, s));
            }
        }
        gl.grain *= 1. - a; // (the race's own grain over it, not the backdrop's)
        (true, ppp.min(1.5) / ppp)
    }

    /// The circuit's name as a race comes on, as on television (the page's .race-tag): over the backdrop, under
    /// everything else, for 4.2 s.
    pub fn race_tag(&mut self, ctx: &egui::Context, p: &egui::Painter, th: crate::ui::Th, w: f32, h: f32, ppp: f32) {
        let now = self.t;
        if self.race.show && self.race.tag.as_ref().is_none_or(|t| t.song != self.race.song) {
            if let Some(key) = self.race.info {
                self.race.tag = Some(Tag { song: self.race.song.clone(), at: now, lines: tag_lines(ctx, key, w, ppp) });
            }
        }
        let Some(t) = &self.race.tag else { return };
        let e = (now - t.at) as f32;
        if e < 4.6 {
            ctx.request_repaint(); // (on a phone's plain page nothing else moves: its fade from the first frame)
        }
        let op = if e < 4.2 { bez(EASE, (e / 0.4).min(1.)) } else { 1. - bez(EASE, ((e - 4.2) / 0.4).min(1.)) } * self.race_alpha(now);
        if op <= 0.002 || t.lines.is_empty() {
            return;
        }
        // laid out as the page's grid: a gap of 6 between the lines, its padding, its border; leaning, 30 back
        let cw = t.lines.iter().map(|l| l.w).fold(0., f32::max);
        let ch = t.lines.iter().map(|l| l.h).sum::<f32>() + 6. * (t.lines.len() - 1) as f32;
        let (bw, bh) = (5. + 16. + cw + 22., 10. + ch + 12.);
        let (x0, y0) = (w * 0.05, h - h * 0.17 - bh);
        let mid = pos2(x0 + bw / 2., y0 + bh / 2.);
        let lean = (-10f32).to_radians().tan();
        let at = |x: f32, y: f32| pos2(x - 30. + lean * (y - mid.y), y);
        // (under the race's darkening, as the page's .race::after lies over it)
        let (u, v) = (mid.x / w, mid.y / h);
        let dark = (1. - 0.3 * (1. - ((u - 0.35) / 0.7).hypot((v - 0.5) / 0.6) / 0.75).max(0.)) * (1. - 0.5 * ((v - 0.6) / 0.4).clamp(0., 1.));
        let col = |c: [u8; 3], a: f32| Color32::from_rgba_unmultiplied((c[0] as f32 * dark) as u8, (c[1] as f32 * dark) as u8, (c[2] as f32 * dark) as u8, (a * op * 255.).round() as u8);
        let quad = |m: &mut Mesh, r: [f32; 4], c: [Color32; 4], uv: [f32; 4]| {
            let n = m.vertices.len() as u32;
            for (k, (x, y)) in [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])].into_iter().enumerate() {
                let (s, tt) = ([uv[0], uv[2], uv[2], uv[0]][k], [uv[1], uv[1], uv[3], uv[3]][k]);
                m.vertices.push(Vertex { pos: at(x, y), uv: if uv == [0.; 4] { egui::epaint::WHITE_UV } else { pos2(s, tt) }, color: c[k] });
            }
            m.indices.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
        };
        let mut back = Mesh::default();
        let (dim, clear) = (col([6, 7, 8], 0.82), col([6, 7, 8], 0.));
        quad(&mut back, [x0, y0, x0 + bw, y0 + bh], [dim, clear, clear, dim], [0.; 4]);
        let a = th.a;
        quad(&mut back, [x0, y0, x0 + 5., y0 + bh], [col([a.r(), a.g(), a.b()], 1.); 4], [0.; 4]);
        p.add(egui::Shape::mesh(back));
        let mut y = y0 + 10.;
        let b = th.b;
        for (k, l) in t.lines.iter().enumerate() {
            let c = match k {
                0 => col([255; 3], 1.),
                1 => col([b.r(), b.g(), b.b()], 1.),
                _ => col([255; 3], 0.55),
            };
            let (lx, ly) = (x0 + 5. + 16. - 2. / ppp, y + l.at - l.base);
            let mut m = Mesh::with_texture(l.tex.id());
            quad(&mut m, [lx, ly, lx + l.size[0], ly + l.size[1]], [c; 4], [0., 0., 1., 1.]);
            p.add(egui::Shape::mesh(m));
            y += l.h + 6.;
        }
    }

    /// Settings › 3D race, under Theme in Redline (or with --race): what's happening, Load now while it isn't loaded.
    pub fn race_rows(&self, out: &mut Vec<Row>) {
        if !(FLAG.get().is_some() || self.store.get("netherflow.skin") == "Redline") {
            return;
        }
        let Some(i) = out.iter().position(|r| r.label == "Theme") else { return };
        let note = if !self.race.status.is_empty() {
            self.race.status.clone()
        } else if self.bgq().name == "Extreme+" {
            "Loads as a song plays, or now.".to_string()
        } else {
            "With Redline on Extreme+.".to_string()
        };
        let kind = if self.race.ready.is_some() { Kind::Seg(&[]) } else { Kind::Pill(if self.race.loading { "Loading…" } else { "Load now" }) };
        out.insert(i + 1, Row { label: "3D race", kind, cur: String::new(), note, live: !self.race.loading, soon: vec![] });
    }

    /// Its row's press (Load now): loaded at once.
    pub fn race_set(&mut self, _ctx: &egui::Context, label: &str, _v: &str) -> bool {
        if label != "3D race" {
            return false;
        }
        self.race.retry = 0.;
        self.race_load();
        true
    }

    pub fn race_act(&mut self, _ctx: &egui::Context, a: Act) {
        match a {
            Act::Load => {
                self.race.retry = 0.;
                self.race_load();
            }
            Act::Track(key) => self.race_circuit(key, 0.3),
            Act::Shot(s) => {
                if let Some(f) = self.race.field.as_mut() {
                    f.shot.want = s;
                    if s.is_some() {
                        f.shot.at = -1e9; // (now)
                    }
                }
            }
            Act::Hero(n) => {
                if let Some(f) = self.race.field.as_mut() {
                    f.shot.want_hero = n;
                }
            }
            Act::Kind(k) => self.race.kind = k,
        }
    }

    /// The tests' --do names: raceload; race:<circuit>; raceshot:<shot> (none: the film's own); racehero:<n>;
    /// racekind:<drop|build|flow|break>.
    pub fn race_named(&self, name: &str, arg: &str) -> Option<Act> {
        match name {
            "raceload" => Some(Act::Load),
            "race" => KEYS.iter().copied().find(|k| *k == arg).map(Act::Track),
            "raceshot" => Some(Act::Shot(field::KINDS.iter().copied().find(|k| *k == arg))),
            "racehero" => Some(Act::Hero(arg.parse().ok())),
            "racekind" => Some(Act::Kind(["drop", "build", "flow", "break"].into_iter().find(|k| *k == arg))),
            _ => None,
        }
    }

    /// Its lines in the tests' log, after each --do step: what it's doing, its cars, its circuit, its film.
    pub fn race_log(&self) -> Vec<String> {
        let r = &self.race;
        if !r.on && r.status.is_empty() {
            return Vec::new();
        }
        let row = self.setting_rows().into_iter().find(|x| x.label == "3D race").map_or("-".to_string(), |x| x.note);
        // (the fade to two places, then unrounded: the themes' door opens above 0.999 of it — smoke-left-l.sh compares that)
        let a = self.race_alpha(self.t);
        let mut out = vec![format!("   race {} | on {} | shown {} | fade {a:.2} ({a}) | row {row}", if r.status.is_empty() { "-" } else { &r.status }, r.on, r.show)];
        if let (Some(rd), Some(f)) = (&r.ready, &r.field) {
            let names: Vec<&str> = f.cars.iter().map(|c| c.name.as_str()).collect();
            let wheels: Vec<usize> = rd.specs.iter().map(|s| s.wheels.len()).collect();
            let lamps: Vec<usize> = rd.specs.iter().map(|s| s.lamps.len()).collect();
            out.push(format!("   race cars {} | {} | wheels {wheels:?} | lamps {lamps:?}", f.cars.len(), names.join(" · ")));
        }
        if let Some(l) = &r.live {
            out.push(format!("   race track {} | {}", l.w.key, l.w.said));
            let n = |k: usize| gpu::TREES[k].load(std::sync::atomic::Ordering::Relaxed);
            out.push(format!("   race trees drawn {} of {}", n(0), n(1)));
        }
        if let (Some(f), Some(_)) = (&r.field, &r.live) {
            let hero = &f.cars[f.shot.hero.min(f.cars.len() - 1)];
            out.push(format!(
                "   race shot {} | part {} | hero {} | kmh {} | overtakes {} | swaps {} | drew {} | scale {:.2} | size {}x{} | tag {}",
                f.shot.kind,
                r.kind.unwrap_or_else(|| self.race_part()),
                hero.name,
                r.kmh.map_or("-".to_string(), |k| k.to_string()),
                f.overtakes,
                f.swaps,
                r.drew,
                r.scale,
                r.last[0],
                r.last[1],
                r.tag.as_ref().map_or(0, |t| t.lines.len())
            ));
        }
        out
    }

    /// The themes' door (Redline): whether the race covers the backdrop — drawn and faded right in. Till then the
    /// theme's own backdrop is the one seen under it (its night motorway), as on the page.
    pub fn race_drawn(&self) -> bool {
        self.race.show && self.race_alpha(self.t) > 0.999
    }

    /// The car on screen's speed this frame (the page's race.kmh: Redline's speedometer), while the race is shown.
    pub fn race_kmh(&self) -> Option<f32> {
        self.race.kmh.filter(|_| self.race.show)
    }
}

// the tag's three lines: the circuit's name (Unbounded 900, clamp(22px, 3.4vw, 46px), its line as high as the letters),
// its country and length (Chakra Petch 12px, spaced .22em; ponytail: the page's 700 is Chakra's 500 here, the one built
// in), the map's credit (10px, .06em)
fn tag_lines(ctx: &egui::Context, key: &str, w: f32, ppp: f32) -> Vec<Line> {
    let tr = &tracks()["tracks"][key];
    let name = tr["name"].as_str().unwrap_or(key).to_uppercase();
    let km = format!("{} | {:.3} KM", tr["country"].as_str().unwrap_or_default().to_uppercase(), tr["len"].as_f64().unwrap_or(0.) / 1000.);
    let big = (w * 0.034).clamp(22., 46.);
    let lines = [(paint::UNBOUNDED, big, name, 0.02, Some(big)), (paint::CHAKRA, 12., km, 0.22, None), (paint::CHAKRA, 10., CREDIT.to_string(), 0.06, None)];
    lines
        .into_iter()
        .filter_map(|(face, px, s, em, lh)| {
            let (dpx, ls) = (px * ppp, em * px * ppp);
            let (_, lw, asc, desc) = paint::words(face, dpx, &s, ls)?;
            let img = paint::lettering(face, dpx, &s, ls)?;
            let tex = ctx.load_texture("race tag", egui::ColorImage::from_rgba_premultiplied([img.w as usize, img.h as usize], &img.rgba), egui::TextureOptions::LINEAR);
            let (a, d) = (asc as f32 / ppp, -desc as f32 / ppp);
            let h = lh.unwrap_or(a + d);
            Some(Line { tex, size: [img.w as f32 / ppp, img.h as f32 / ppp], base: (2. + asc as f32) / ppp, h, at: (h - (a + d)) / 2. + a, w: (lw as f32 + ls) / ppp })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_has_the_pages_circuit() {
        // (the page's sum: the same circuit for the same song, as the page picks it)
        assert_eq!(hsh(""), 0);
        assert_eq!(hsh("ab"), 97 * 31 + 98);
        assert_eq!(hsh("é"), 233);
        assert_eq!(hsh("😀"), 0xd83d); // (its first UTF-16 unit, as charCodeAt(0) has it)
        assert_eq!(hsh("abcdefghijklmnop"), "abcdefghijklmnop".bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)));
        assert!(KEYS.iter().all(|k| map(k).is_some()) && tracks()["tracks"].as_object().is_some_and(|t| t.len() == 8 && KEYS.iter().all(|k| t.contains_key(*k))));
        let list: Vec<serde_json::Value> = serde_json::from_slice(CARS).unwrap();
        // (every car under CC BY 4.0, but the Hoonicorn, kept under exactly its own licence: the user's word, 25 Dec)
        assert!(list.iter().all(|c| car_file(c["file"].as_str().unwrap()).is_some()
            && c["license"] == (if c["file"] == "hoonicorn.glb" { "CC-BY-NC-SA-4.0" } else { "CC-BY-4.0" })
            && c["by"].is_string()));
    }

    #[test]
    fn a_frame_of_the_race_has_everything_in_it() {
        // (the stand-in car on Monza: the field of six, a frame's camera, cars, wheels, glows, trails and shadows)
        let j: serde_json::Value = serde_json::from_slice(TRACKS).unwrap();
        let tr = &j["tracks"]["monza"];
        let pts: Vec<f64> = tr["pts"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let mut t = track::sample(&pts, tr["len"].as_f64().unwrap());
        let m = paint::Map::parse(map("monza").unwrap());
        let w = world::build("monza", &mut t, &m);
        let specs = vec![Spec::of(&glb::stand_in(), &serde_json::json!({"perf": 0.9, "grip": 0.9}))];
        let mut f = field_of(&specs, 7);
        f.track(&t);
        f.place(&t, t.len * 0.3);
        f.crowd = w.crowd.iter().map(|c| c.1).collect();
        f.shot.want = Some("chase"); // (filmed from behind: the hero in the middle of the picture)
        let mut now = 1000.;
        for _ in 0..240 {
            now += 1000. / 60.;
            f.frame(&t, &w, now, true, 0.6, 0.6, true, "drop", &|_| specs[0].lamps.clone());
        }
        let s = scene(&f, &w, &specs, [[1., 0., 0., 1.]; 2], [1280, 800], now, 0.6, "drop", 1.);
        assert_eq!(s.cars.len(), PACK);
        assert!(s.cars.iter().all(|c| c.wheels.len() == 4));
        assert!(s.cars.iter().skip(1).all(|c| c.paint[3] == 1.), "the twins: their own colours");
        assert_eq!(s.fx_alpha.len(), PACK * 6, "a shadow under each car");
        assert!(s.fx_add.len() > PACK * 4 * 6, "trails and reflections");
        assert!(s.add.len() > w.dots.len() + PACK * 4 && s.alpha.len() >= w.crowd.len());
        // (the hero in the picture: in front of the camera, inside its view)
        let hero = &f.cars[f.shot.hero];
        let p = [hero.pos[0], hero.pos[1] + 0.6, hero.pos[2], 1.];
        let c: Vec<f32> = (0..4).map(|r| (0..4).map(|k| s.f.vp[k][r] * p[k]).sum()).collect();
        assert!(c[3] > 0. && (c[0] / c[3]).abs() < 1.2 && (c[1] / c[3]).abs() < 1.2, "the hero at {:?} ({})", c, f.shot.kind);
        assert!(c[2] / c[3] > 0. && c[2] / c[3] < 1., "its depth, reversed");
        assert!(s.lens.bloom > 0.5 && s.lens.ca > 0.003);
    }
}
