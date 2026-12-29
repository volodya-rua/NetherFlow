// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The island, notifications, and the controls that hide themselves.
// The island (Settings › Island; Windows): the song playing, in a small black island at the top middle of the screen, over
// every other app, while NetherFlow itself isn't in front — island/win.rs draws it, in a window of its own on a thread of
// its own. It's fed from the app's frames, as main.js fed the desktop helper: the song, where it is, the volume, the beat
// (seven bands of the spectrum, each against its own recent peak) and the mood's colour, ~30 times a second while it
// plays, twice a second otherwise; what's pressed on it comes back as the app's own presses. Settings › Island position,
// Ctrl+Alt+I from any app, or a long press on it move it. Settings › Island look: Floating (that pill, anywhere) or Edge
// (a black tab melting into the top, left or right edge of the screen, opening as the pointer rests on it).
// Notifications (island/toast.rs): Windows' own, under the app's name; clicked, the window comes up (notify below).
// Hide controls (Settings): while a song plays, the controls fade away after a few still seconds. screen.rs marks the
// header, the timeline and the bar, and the window's own buttons as it draws them (hide_mark): here they're faded and
// moved as the page's CSS moves them (hide_now), a thin line says how far the song's got (hide_trail), and a clear sheet
// over the window takes the press that brings them back (hide_shield).
use crate::model::Track;
use crate::{App, Panel};
use eframe::egui::{self, epaint, layers::ShapeIdx, pos2, Color32, Rect};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Island position's note under the Edge look (Settings).
pub const EDGE_NOTE: &str = "Drop it on an edge. Ctrl+Alt+I in any app: W top | A left | D right";

/// How long the island is held before it moves, in seconds (Settings › Hold to move): its thread reads it at each press.
pub static HOLD: AtomicU32 = AtomicU32::new(1);

pub(crate) mod edit;
mod scene;
#[cfg(windows)]
mod shape;
#[cfg(windows)]
mod svg;
#[cfg(windows)]
pub(crate) mod toast;
#[cfg(windows)]
pub(crate) mod video;
#[cfg(not(windows))]
mod video {
    pub fn keep(_: &std::path::Path, _: &std::path::Path, _: u128) -> Result<(std::path::PathBuf, std::path::PathBuf, image::DynamicImage), String> {
        Err("only on Windows".into())
    }
    pub fn let_go(_: &str) {}
    pub fn log() -> String {
        String::new()
    }
}
#[cfg(windows)]
mod win;
// (Linux: the desktop's own notifications over D-Bus, and SIGTERM heard — island/lin.rs)
#[cfg(target_os = "linux")]
pub(crate) mod lin;
#[cfg(not(windows))]
mod win {
    // (no island but on Windows: what's said to it goes nowhere)
    pub enum Msg {
        State(Option<super::Song>),
        Show(bool),
        Move(bool),
        Reset,
        Click(String),
        Shot(String),
        Hold,
        Probe(f32, f32),
        Look(bool, bool),
        Drop(f32, f32),
        Drag(Option<(f32, f32)>),
        Freeze(Option<f32>),
        Point(Option<(f32, f32)>),
        Game(Option<bool>),
        Ground(super::Ground),
    }
    pub fn post(_: Msg) {}
    pub fn hotkey_post() -> bool {
        false
    }
    pub fn front() -> Option<bool> {
        Some(false)
    }
}

/// The app's window wholly under another app's in front, as frame.rs last asked (it draws nothing then, and the app's
/// work goes on as minimised: main.rs's logic, the island's beat).
pub static COVERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The tests' cover:on / off — 1 covered, 2 not, in place of Windows' word; 0 Windows'.
pub static COVER_TEST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// … by Windows' own word: win.rs.
#[cfg(windows)]
pub fn covered(hwnd: isize) -> bool {
    hwnd != 0 && win::covered(windows::Win32::Foundation::HWND(hwnd as *mut _))
}
#[cfg(not(windows))]
pub fn covered(_: isize) -> bool {
    false
}

/// What a press of this part's does (the tests' island:… names).
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Press(String),   // (a control on the island, as the pointer presses it: pill, play, next, done…)
    Shot(String),    // (what the island shows, to a PNG)
    OvlShot(String), // (what the lyrics overlay drew, to a PNG: overlay.rs)
    Notify(String),  // (a notification with these words)
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Ask(String), // (Linux: one with Accept and Reject buttons, as Listen together's request has — their links test ones)
    Clicked(String), // (a notification clicked, by its tag)
    Move,            // (Ctrl+Alt+I's: moving it, or done)
    Hold,            // (the pill pressed and held, never let go: a long press moves it)
    Hotkey,          // (Ctrl+Alt+I's own message, posted to its thread as Windows posts it)
    Probe(f32, f32), // (would the pointer this far from the island's middle be its, or go through? "island cmd probe 1/0")
    Drop(f32, f32),  // (the Edge look being moved, let go this far across and down the main screen)
    Drag(Option<(f32, f32)>), // (the floating one held and dragged, its middle this far across and down the main screen; None: let go)
    Freeze(Option<f32>), // (the Edge look held this far open, for its pictures; None: let go)
    Front(Option<Option<bool>>), // (what's taken as in front — NetherFlow, another app, or the system's own on the way between two (None) — in place of what Windows says; None: Windows' own)
    Point(Option<(f32, f32)>), // (the pointer taken as this far from the island's middle, never the real one moved; None: the real one)
    Game(Option<bool>), // (a game taken as in front of the island — the pointer through it —, or none; None: Windows' own word)
}

/// The island's own ground (Settings › Island background): black (no colour, no picture), a colour (0 … 1 each), or a
/// picture's file filling it — as bright as Island brightness says (0.2 … 1). Drawn by win.rs's ground.
#[derive(Clone, Default, PartialEq)]
pub struct Ground {
    pub colour: Option<[f32; 3]>,
    pub pic: String,
    pub vid: String, // (Video: its file, in the place of its clear frame, `pic` — video.rs)
    pub bright: f32,
    pub crop: Crop, // (the picture's across — open, shut —: Island picture's editor, edit.rs)
    pub crop_v: Crop, // (and standing: the shut island up a side)
    /// Background: the scene (its place in gfx.rs's), the mood's colours and its look's numbers (c0, c1, c2, f, ink) and the
    /// quality's detail (octaves, effects, calm), as the app's own backdrop has them (screen.rs) — its beat aside.
    pub scene: Option<(usize, [[f32; 4]; 5], [f32; 3])>,
    pub stop: bool, // (it stands still while the song's paused: paused.rs)
    /// Island size (its scale), Island beat (0 bars, 1 a wave, 2 dots, 3 none), Island cover (0 rounded, 1 round, 2
    /// spinning).
    pub size: f32,
    pub beat: u8,
    pub cover: u8,
}

/// Island scene's choices: the app's own background, or one of the moving ones — every one but those drawn from what's
/// the app's alone (the cover, your pictures, your word) and the plain one.
pub(crate) const SCENES: &[&str] = &["As the app", "Smoke", "Afterglow", "Tide", "Glyph", "Beams", "Flare", "Glass Tiles", "Soul", "Folds", "Aurora", "Liquid", "Lava", "Rings", "Nebula", "Prism", "Silk", "Satin", "Black Hole", "Tunnel", "Kaleido", "Gyroid", "Mandala", "Fractal", "Julia", "Carving", "Cosmos", "Galaxy", "Ribbons", "Synapse", "Bloom", "Coral", "Deep Field", "Ridges", "Rosette", "ASCII Hands", "LED Stars", "Halftone"];

/// Island picture's crop: the picture's point at the island's middle (of its width, of its height), how much nearer it
/// is than just filling the island (1 … 5), its turn in degrees.
pub type Crop = [f32; 4];
/// (as a picture starts: its middle, just filling it, upright)
pub const NO_CROP: Crop = [0.5, 0.5, 1., 0.];

// (as kept: "u,v,zoom,turn"; none, or not that, as it starts)
/// How far a picture zooms, of just filling the island: out to a fifth (all of a tall photo in the wide island — its
/// soft copy round it), in to five times. The user's word, 15 Dec: "i can't go below 100% so fix that too".
pub const ZOOM: (f32, f32) = (0.2, 5.);

pub(crate) fn crop_of(s: &str) -> Crop {
    let v: Vec<f32> = s.split([',', ';']).filter_map(|x| x.trim().parse().ok()).collect();
    match v[..] {
        [u, w, z, t] if v.iter().all(|x| x.is_finite()) => [u.clamp(0., 1.), w.clamp(0., 1.), z.clamp(ZOOM.0, ZOOM.1), t.rem_euclid(360.)],
        _ => NO_CROP,
    }
}

/// A crop as it's kept (none: as a picture starts).
pub(crate) fn crop_text(c: Crop) -> String {
    let v = format!("{:.4},{:.4},{:.3},{:.1}", c[0], c[1], c[2], c[3]);
    if v == "0.5000,0.5000,1.000,0.0" { String::new() } else { v }
}

/// Where Island picture's picture (its size in pixels) goes in a box `bx` (left, top, width, height), as its crop says:
/// the matrix from its pixels to the box's — x' = x m0 + y m2 + m4, y' = x m1 + y m3 + m5, Direct2D's order —, and the
/// point of it at the box's middle as it ends up. It always fills the box, turned any way — never a gap: just filling
/// it at zoom 1, its point kept from its edges as far as that needs (win.rs draws by it, edit.rs shows it by it).
pub fn crop_fit(img: (f32, f32), bx: (f32, f32, f32, f32), crop: Crop) -> ([f32; 6], (f32, f32)) {
    let (iw, ih) = (img.0.max(1.), img.1.max(1.));
    let (s, c) = crop[3].to_radians().sin_cos();
    // (the box turned back onto the picture: what of it the box takes, at its own scale)
    let (ew, eh) = (bx.2 * c.abs() + bx.3 * s.abs(), bx.2 * s.abs() + bx.3 * c.abs());
    let k = (ew / iw).max(eh / ih).max(1e-6) * crop[2].clamp(ZOOM.0, ZOOM.1);
    let keep = |u: f32, half: f32, all: f32| if 2. * half >= all { 0.5 * all } else { (u * all).clamp(half, all - half) };
    let (px, py) = (keep(crop[0], 0.5 * ew / k, iw), keep(crop[1], 0.5 * eh / k, ih));
    let (m0, m1, m2, m3) = (c * k, s * k, -s * k, c * k);
    let (cx, cy) = (bx.0 + 0.5 * bx.2, bx.1 + 0.5 * bx.3);
    ([m0, m1, m2, m3, cx - (px * m0 + py * m2), cy - (px * m1 + py * m3)], (px / iw, py / ih))
}

/// What its threads say back.
pub enum Msg {
    Colour(u32),               // (Island colour, picked in the app's picker: 0xRRGGBB)
    Picture(std::path::PathBuf, bool), // (Island picture — true: Island video —, chosen in Windows' file box)
    Edit(Option<(std::path::PathBuf, Option<std::path::PathBuf>)>, Result<image::RgbaImage, String>), // (Island picture read for its editor — with the copy kept of one just chosen, and the video it's of)
    Cmd(String, Option<f64>), // (a press on the island: main.js's "island-cmd" — its name, and the sliders' number)
    Hotkey,                   // (Ctrl+Alt+I, from any app)
    Clicked(String),          // (a notification clicked: its tag)
    Said(String),             // (for the log: Ctrl+Alt+I taken from Windows, or not)
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Cover(String, String), // (Linux: a song's cover written for the desktop's media controls — the song's id, its address)
}

/// What it remembers while the app runs: App.island.
#[derive(Default)]
pub struct State {
    on: bool,
    glow: bool,
    edge: bool, // (Settings › Island look: Edge)
    moving: bool,
    started: bool,
    shown: bool,
    had: bool,                     // (a song was last sent, not nothing)
    sent: Option<(Instant, bool)>, // (when it was, and whether it was playing then)
    peak: [f32; 7],
    last: Option<Song>,
    hide: Hide,
    edit: Option<edit::Edit>,    // (Island picture's editor, while it's open — or a folder's picture's: edit.rs)
    edit_wheel: f32,             // (the wheel's move this frame, the editor's while it's open)
    front: Option<Option<bool>>, // (the tests' island:front: what's in front, in place of Windows' own word — win::front)
    was_front: bool,             // (NetherFlow in front, as last decided)
    scene_told: Option<(Option<(usize, [[f32; 4]; 5], [f32; 3])>, bool)>, // (Island background's Background, and whether it or the Video stands still, as last told: island_tick)
}

#[cfg(target_os = "linux")]
impl Drop for State {
    fn drop(&mut self) {
        lin::cover_gone(); // (the app closing: the media controls' cover file with it)
    }
}

/// Hide controls' moment: away or not, the press that woke them, the wait, the fade.
#[derive(Default)]
struct Hide {
    idle: bool,
    waking: bool,
    wake_end: f64,
    since: f64,       // (when the wait began: the last touch, key or mouse move)
    bad: Option<f64>, // (away while they shouldn't be — paused, say: since when)
    was_playing: bool,
    at: Option<egui::Pos2>, // (where the pointer was last)
    from: f32,
    to: f32,
    t0: f64,
    k: f32, // (0: there … 1: gone)
}

/// What the island shows: main.js's island state, as the desktop helper read it.
#[derive(Clone, Default)]
pub struct Song {
    title: String,
    artist: String,
    art: String, // (which cover: art_key)
    playing: bool,
    t: f64,
    dur: f64,
    vol: f64, // (its slider's: 0 … 2, the booster the second half)
    repeat: &'static str,
    liked: bool,
    next: bool,
    bars: [f32; 7],
    glow: bool,
    a: Option<[f32; 3]>, // (the mood's colour)
    line: String,        // (the line being sung, "" none: the Edge look shows it)
}

/// A CSS cubic-bezier: x1, y1, x2, y2.
pub type Curve = (f32, f32, f32, f32);
/// CSS's `ease`.
pub const EASE: Curve = (0.25, 0.1, 0.25, 1.);

/// How far along a CSS cubic-bezier is, `x` of the way through its time.
pub fn bez((x1, y1, x2, y2): Curve, x: f32) -> f32 {
    let b = |t: f32, p1: f32, p2: f32| 3. * (1. - t) * (1. - t) * t * p1 + 3. * (1. - t) * t * t * p2 + t * t * t;
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let m = (lo + hi) / 2.;
        if b(m, x1, x2) < x {
            lo = m;
        } else {
            hi = m;
        }
    }
    b((lo + hi) / 2., y1, y2)
}

/// Hide controls `k` of the way: a frosted pane's kind (gfx.rs: 2 whole … 2.4 gone), gone by half way — where hide_now
/// takes the panes away, as it can't fade them once they're made: Sing's and Repeat a part's bars fade, never vanish.
pub fn hide_pane(k: f32) -> f32 {
    2. + 0.4 * (2. * k).min(1.)
}

/// The island's beat: seven bands of what's being heard (bass … treble, the page's EDGES over the spectrum's 512 bins,
/// 0 – 24 kHz), each against its own recent peak, which sinks slowly to a floor. Nothing heard: all at rest.
fn bars(live: Option<&[u8; 512]>, peak: &mut [f32; 7]) -> [f32; 7] {
    const EDGES: [f32; 8] = [40., 110., 260., 600., 1400., 3200., 7000., 16000.];
    const BIN: f32 = 24000. / 512.;
    let mut out = [0.; 7];
    for k in 0..7 {
        let v = live.map_or(0., |f| f[(EDGES[k] / BIN) as usize..=((EDGES[k + 1] / BIN).ceil() as usize).min(511)].iter().copied().max().unwrap_or(0) as f32 / 255.);
        peak[k] = v.max(peak[k] * 0.985).max(0.2);
        out[k] = if live.is_some() { ((v / peak[k]).powf(2.2).min(1.) * 1000.).round() / 1000. } else { 0. };
    }
    out
}

// NetherFlow in front, for the island: its window in use (by its own word, or Windows' — fg) and not minimised; the system's
// own in front between two apps (fg None): as it was
fn in_front(focused: bool, min: bool, fg: Option<bool>, was: bool) -> bool {
    !min && (focused || fg.unwrap_or(was))
}

// the volume as a slider shows it (the island's, the bar's, the small one's — volume.rs): its number, every step the
// same change in loudness, to 100 the first half, the booster's 300 the second
pub fn vol_at(v: f32) -> f32 {
    crate::volume::place(crate::volume::num(v))
}
pub fn vol_of(s: f32) -> f32 {
    crate::volume::strength(crate::volume::place_num(s))
}

// which cover the island shows: the song (a pretend one's is made up, a file's read from its tags, a saved song's kept
// beside it), and the catalogue's address where it has one
fn art_key(t: &Track) -> String {
    format!("{}\n{}", t.id, if t.art.is_empty() { String::new() } else { crate::search::art_url(&t.art, 300) })
}

/// The cover's picture for the island (its own thread asks; on Linux, the desktop's media controls'): as the file it is,
/// PNG or JPEG.
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
pub(crate) fn art_bytes(key: &str) -> Option<Vec<u8>> {
    let (id, url) = key.split_once('\n').unwrap_or((key, ""));
    if let Some(n) = id.strip_prefix("demo:") {
        if let Some(f) = std::env::var_os("NETHERFLOW_ISLAND_ART") {
            return std::fs::read(f).ok(); // (the tests' own picture in its place: a big, fine one, to see it drawn small)
        }
        // (the pretend songs' covers, made up as screen.rs's cover() makes them)
        let k = n.parse::<f32>().unwrap_or(0.);
        let px: Vec<u8> = (0..96 * 96)
            .flat_map(|i| {
                let (x, y) = ((i % 96) as f32 / 96., (i / 96) as f32 / 96.);
                let d = ((x - 0.5).hypot(y - 0.56) * 9. - k).sin() * 0.5 + 0.5;
                let hue = k * 0.9 + x * 1.2 + y * 0.6;
                [(90. + 130. * (hue).sin().abs() * d) as u8, (40. + 150. * (hue + 2.1).sin().abs() * d) as u8, (70. + 160. * (hue + 4.2).sin().abs()) as u8, 255]
            })
            .collect();
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_raw(96, 96, px)?.write_to(&mut png, image::ImageFormat::Png).ok()?;
        return Some(png.into_inner());
    }
    if let Some(f) = id.strip_prefix("file:") {
        return crate::tags::read(std::path::Path::new(f)).cover;
    }
    crate::saved::kept_cover(id).or_else(|| if url.is_empty() { None } else { crate::screen::cover_bytes(url) }) // (kept between runs, its other addresses: screen.rs)
}

/// Island look, size, beat and cover: where each is kept, and its first choice (kept as nothing).
fn island_key(label: &str) -> (&'static str, &'static str) {
    match label {
        "Island size" => ("netherflow.islandsize", "Normal"),
        "Island beat" => ("netherflow.islandbeat", "Bars"),
        "Island cover" => ("netherflow.islandcover", "Rounded"),
        _ => ("netherflow.islandlook", "Floating"),
    }
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn island_start(&mut self) {
        self.island.on = self.store.get("netherflow.island") != "Off";
        self.island.glow = self.store.get("netherflow.islandglow") != "Off";
        #[cfg(target_os = "linux")]
        lin::close_on_term(self.ctx.clone());
        // (Dots, Heat map and Bubble taken out at the user's word, 21 Dec: "remove the dots and the thermal one", "remove
        // the bubble dynamic island style too" — any of them kept, the island floats as its plain pill)
        if ["Dots", "Heat map", "Bubble"].contains(&self.store.get("netherflow.islandlook")) {
            self.store.set("netherflow.islandlook", "");
        }
        self.island.edge = self.store.get("netherflow.islandlook") == "Edge";
        HOLD.store(self.island_hold(), Relaxed);
        self.island.peak = [0.25; 7];
        if self.island.on {
            self.island_open();
        }
        // Ctrl+Alt+I from any app, from the start (the island on or off, as main.js has it); a test run's isn't asked of
        // Windows (the user's own NetherFlow keeps it), but its message comes all the same (island:hotkey)
        #[cfg(windows)]
        {
            let (tx, ctx, tx2) = (self.tx.clone(), self.ctx.clone(), self.tx.clone());
            let said = move |s: String| {
                let _ = tx2.send(crate::Msg::Island(Msg::Said(s)));
            };
            win::hotkey(!self.o.offscreen && !self.o.demo, said, move || {
                let _ = tx.send(crate::Msg::Island(Msg::Hotkey));
                ctx.request_repaint();
            });
        }
    }

    // the island's window, made once (a test run's off the screen and never shown)
    fn island_open(&mut self) {
        #[cfg(windows)]
        {
            if std::mem::replace(&mut self.island.started, true) {
                return;
            }
            let (tx, ctx, off) = (self.tx.clone(), self.ctx.clone(), self.o.offscreen);
            // (where it was dragged to: island.json, beside what the app keeps)
            let file = self.store.dir().filter(|_| !off).map(|d| d.join("island.json"));
            let _ = std::thread::Builder::new().name("island".into()).spawn(move || {
                let back: win::Back = Box::new(move |c: &str, v: Option<f64>| {
                    let _ = tx.send(crate::Msg::Island(Msg::Cmd(c.to_string(), v)));
                    ctx.request_repaint();
                });
                let _ = win::run(file, off, back);
            });
            win::post(win::Msg::Look(self.island.edge, false)); // (its look, as it starts: where it was kept)
            win::post(win::Msg::Ground(self.island_ground())); // (its ground, as kept)
        }
    }

    // being moved (Settings › Island position, Ctrl+Alt+I, Done on it): out wherever NetherFlow is, held to be dragged
    fn island_move(&mut self, on: bool) {
        self.island_open();
        if self.island.moving != on && self.island.started {
            self.island.moving = on;
            win::post(win::Msg::Move(on));
        }
    }

    // NetherFlow brought up (the island's NetherFlow, a notification clicked) — never in a test run: the focus stays put
    fn island_front(&mut self, ctx: &egui::Context) {
        self.note("island front".into());
        if !self.o.offscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// A notification of the system's own (the page's two: a newer NetherFlow is out, while the window isn't in front;
    /// something new from an artist followed): Windows' toast, under the app's name. Clicked, the window comes up, and
    /// `tag` says what for ("update": Settings). A test run's is written to its log, never shown.
    pub fn notify(&mut self, title: &str, body: &str, tag: &str) {
        let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
        let (title, body) = (crate::q::swap(if title.is_empty() { "NetherFlow" } else { title }, &self.qn), crate::q::swap(body, &self.qn));
        let (title, body, tag) = (cut(&title, 120), cut(&body, 300), cut(tag, 40));
        self.note(format!("notify {title} | {body} | {tag}"));
        if self.o.offscreen || self.o.demo {
            return;
        }
        #[cfg(windows)]
        {
            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                let clicked = move |tag: String| {
                    let _ = tx.send(crate::Msg::Island(Msg::Clicked(tag)));
                    ctx.request_repaint();
                };
                if let Err(e) = toast::show(&title, &body, &tag, clicked) {
                    eprintln!("notification: {e}");
                }
            });
        }
        #[cfg(target_os = "android")]
        crate::android::to_kotlin("notify", &serde_json::json!({ "t": title, "s": body, "tag": tag }).to_string());
        #[cfg(target_os = "linux")]
        std::thread::spawn(move || {
            let _ = &tag; // (a click is the desktop's there: lin.rs)
            if let Err(e) = lin::show(&title, &body) {
                eprintln!("notification: {e}");
            }
        });
    }

    pub fn island_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Press(name) => win::post(win::Msg::Click(name)),
            Act::Shot(path) => win::post(win::Msg::Shot(path)),
            Act::OvlShot(path) => self.ovl_shot(path),
            Act::Notify(words) => self.notify("NetherFlow", &words, "test"),
            Act::Ask(_words) => {
                #[cfg(target_os = "linux")]
                {
                    let acts = [("Accept", "netherflow://knock/accept/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef".to_string()), ("Reject", "netherflow://knock/reject/0123456789abcdef0123456789abcdef/0123456789abcdef0123456789abcdef".to_string())];
                    let (tx, c2) = (self.tx.clone(), ctx.clone());
                    let on = move |link: String| {
                        let _ = tx.send(crate::Msg::Again(vec![link.into()]));
                        c2.request_repaint();
                    };
                    let r = lin::ask("NetherFlow", &_words, &acts, "test", 25., on);
                    self.note(format!("ask {_words} | {r:?}"));
                }
            }
            Act::Clicked(tag) => self.island_msg(Msg::Clicked(tag)),
            Act::Move => {
                let on = !self.island.moving;
                self.island_move(on);
            }
            Act::Hold => {
                self.island_open();
                win::post(win::Msg::Hold);
            }
            Act::Probe(dx, dy) => win::post(win::Msg::Probe(dx, dy)),
            Act::Drop(fx, fy) => win::post(win::Msg::Drop(fx, fy)),
            Act::Drag(at) => win::post(win::Msg::Drag(at)),
            Act::Freeze(f) => win::post(win::Msg::Freeze(f)),
            Act::Front(f) => self.island.front = f,
            Act::Point(p) => win::post(win::Msg::Point(p)),
            Act::Game(g) => win::post(win::Msg::Game(g)),
            Act::Hotkey => {
                if !win::hotkey_post() {
                    self.note("island hotkey: no thread to post to".into());
                }
            }
        }
        ctx.request_repaint();
    }

    pub fn island_msg(&mut self, m: Msg) {
        let ctx = self.ctx.clone();
        match m {
            Msg::Cmd(c, v) => {
                self.note(format!("island cmd {c}{}", v.map_or(String::new(), |v| format!(" {v:.2}"))));
                let d = self.clock().1;
                let a = match c.as_str() {
                    "toggle" => crate::Act::Toggle,
                    "next" => crate::Act::Next,
                    "prev" => crate::Act::Prev,
                    "repeat" => crate::Act::Repeat,
                    "like" => crate::Act::Like,
                    // (seconds in: kept off the very end, as the page keeps it)
                    "seek" if d > 0. => crate::Act::SeekTo(v.unwrap_or(0.).clamp(0., (d - 0.5).max(0.)) / d),
                    "vol" => crate::Act::Vol(vol_of(v.unwrap_or(1.).clamp(0., 2.) as f32)),
                    "open" => return self.island_front(&ctx),
                    "move-done" => return self.island_move(false),
                    "move" => return self.island_move(true), // (held on it: a long press)
                    _ => return, // ("shot": said in the log above)
                };
                self.act(&ctx, a);
            }
            Msg::Hotkey => {
                self.note("island hotkey".into());
                if self.island.edge && !self.island.moving && self.island.shown {
                    // (the Edge look, out: asked where to go — the two other edges' keys —, or not asked any more. Away —
                    // NetherFlow in front, nothing playing —, the mover as before: an ask no one sees took W, A, D and Esc
                    // from every app)
                    self.island_open();
                    win::post(win::Msg::Click("ask".into()));
                } else {
                    let on = !self.island.moving;
                    self.island_move(on);
                }
            }
            Msg::Said(s) => self.note(s),
            Msg::Colour(x) => {
                self.store.set("netherflow.islandcol", format!("#{x:06x}"));
                self.store.set("netherflow.islandbg", "Colour");
                win::post(win::Msg::Ground(self.island_ground()));
            }
            Msg::Picture(p, vid) => self.island_pick(Some(p), vid),
            Msg::Edit(kept, r) => {
                if let Some((to, vid)) = kept {
                    // (one just chosen: in the old one's place — its file gone —, from its middle, filling it, upright)
                    self.store.set("netherflow.islandbg", if vid.is_some() { "Video" } else { "Picture" });
                    let old = self.island_keep(if vid.is_some() { "netherflow.islandvidpic" } else { "netherflow.islandpic" }, &to, &to);
                    if let Some(old) = old {
                        let _ = std::fs::remove_file(old);
                    }
                    let old = vid.and_then(|v| self.island_keep("netherflow.islandvid", &v, &to));
                    self.store.set(self.island_crop_key(false), "");
                    self.store.set(self.island_crop_key(true), "");
                    win::post(win::Msg::Ground(self.island_ground()));
                    if let Some(old) = old {
                        // (a video playing has its file open: let go first, and tried again for a moment)
                        std::thread::spawn(move || {
                            for _ in 0..50 {
                                video::let_go(&old.to_string_lossy());
                                if std::fs::remove_file(&old).is_ok() || !old.exists() {
                                    break;
                                }
                                std::thread::sleep(Duration::from_millis(100));
                            }
                        });
                    }
                }
                match r {
                    Ok(img) => self.island_edit_show(img), // (then to be moved, zoomed and turned as it should be: edit.rs)
                    Err(e) => self.say(e),
                }
            }
            Msg::Clicked(tag) => {
                self.note(format!("notify clicked {tag}"));
                self.island_front(&ctx);
                // (a newer NetherFlow: Settings, at the Update row — update.rs)
                if tag == "update" {
                    self.update_show();
                    if self.panel != Some(Panel::Settings) {
                        self.act(&ctx, crate::Act::Panel(Panel::Settings));
                    }
                }
            }
            // (Linux: the song's cover, as a file, for the desktop's media controls — the song still the one playing)
            Msg::Cover(id, url) => {
                let Some(c) = self.pl.current.as_ref().filter(|c| c.id == id) else { return };
                self.eng.send(serde_json::json!({ "op": "meta", "title": c.title, "artist": c.artist, "album": c.album, "art": url }));
                self.note(format!("island cover {url}"));
            }
        }
    }

    /// A song starts: the island told at once.
    pub fn island_song(&mut self, _t: &Track, _at: f64) {
        self.island.sent = None;
        // (Linux: its cover, the one the island shows, written as a file for the desktop's media controls — a file's,
        // a pretend or saved song's too, where an address alone left them blank)
        #[cfg(target_os = "linux")]
        {
            let (key, id, tx, ctx) = (art_key(_t), _t.id.clone(), self.tx.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                if let Some(url) = art_bytes(&key).and_then(|b| lin::cover(&b)) {
                    let _ = tx.send(crate::Msg::Island(Msg::Cover(id, url)));
                    ctx.request_repaint();
                }
            });
        }
    }

    /// A Settings row of this part's: its choice in force (Island position: two buttons, neither lit). The island's rows
    /// only on Windows.
    pub fn island_row(&self, label: &str) -> Option<String> {
        let on = |b: bool| if b { "On" } else { "Off" }.to_string();
        match label {
            "Hide controls" => Some(self.hide_mode().to_string()),
            "Island" if cfg!(windows) => Some(on(self.island.on)),
            "Island glow" if cfg!(windows) => Some(on(self.island.glow)),
            "Island look" | "Island size" | "Island beat" | "Island cover" if cfg!(windows) => {
                let (key, first) = island_key(label);
                Some(Some(self.store.get(key)).filter(|v| !v.is_empty()).unwrap_or(first).to_string())
            }
            "Island background" if cfg!(windows) => Some(self.island_bg().to_string()),
            "Island colour" | "Island picture" | "Island video" if cfg!(windows) => Some(String::new()), // (a button: Pick, Choose)
            "Island scene" if cfg!(windows) => Some(crate::settings::bg_named(self.store.get("netherflow.islandscene")).filter(|n| SCENES[1..].contains(n)).unwrap_or("As the app").to_string()),
            "Island brightness" if cfg!(windows) => Some(format!("{}%", self.island_bright())),
            "Island position" if cfg!(windows) => Some(String::new()),
            "Hold to move" if cfg!(windows) => Some(self.island_hold().to_string()),
            _ => None,
        }
    }

    /// Settings › Island background: Black (as it starts), Colour, Picture, Video or Background.
    fn island_bg(&self) -> &'static str {
        match self.store.get("netherflow.islandbg") {
            "Colour" => "Colour",
            "Picture" => "Picture",
            "Video" => "Video",
            "Background" => "Background",
            _ => "Black",
        }
    }

    /// Settings › Island brightness, in % (20 to 100; 60 when none is kept).
    fn island_bright(&self) -> u32 {
        self.store.get("netherflow.islandbright").parse::<u32>().map_or(60, |n| n.clamp(20, 100))
    }

    /// The island's ground as kept: what win.rs draws it with (Ground).
    fn island_ground(&self) -> Ground {
        let bg = self.island_bg();
        let colour = crate::moods::hex_of(self.store.get("netherflow.islandcol")).filter(|_| bg == "Colour").map(|x| [x >> 16, x >> 8 & 255, x & 255].map(|v| v as f32 / 255.));
        let (pic, vid) = match bg {
            "Picture" => (self.store.get("netherflow.islandpic").to_string(), String::new()),
            "Video" => (self.store.get("netherflow.islandvidpic").to_string(), self.store.get("netherflow.islandvid").to_string()),
            _ => Default::default(),
        };
        let scene = (bg == "Background").then(|| self.island_scene());
        let pick = |key: &str, of: &[&str]| of.iter().position(|v| *v == self.store.get(key)).unwrap_or(0) as u8;
        Ground {
            colour,
            pic,
            vid,
            bright: self.island_bright() as f32 / 100.,
            crop: self.island_crop(false),
            crop_v: self.island_crop(true),
            scene,
            stop: self.flow_stopped(),
            size: [1., 0.85, 1.2][pick("netherflow.islandsize", &["", "Small", "Large"]) as usize],
            beat: pick("netherflow.islandbeat", &["", "Wave", "Dots", "Off"]),
            cover: pick("netherflow.islandcover", &["", "Round", "Spinning"]),
        }
    }

    /// Settings › Island scene, as the island draws it: its place among the scenes ("As the app": the app's background,
    /// Smoke where that's one of its own), the mood's colours, the quality's detail.
    fn island_scene(&self) -> (usize, [[f32; 4]; 5], [f32; 3]) {
        let pick = crate::settings::bg_named(self.store.get("netherflow.islandscene")).filter(|n| SCENES[1..].contains(n)).unwrap_or(self.background());
        let k = Some(pick).filter(|n| SCENES[1..].contains(n)).and_then(crate::gfx::scene).unwrap_or(0);
        let q = self.bgq();
        (k, [self.pal[0], self.pal[1], self.pal[2], self.fx, self.pal[3]], [q.oct, q.fx, (!crate::cursor::motion()) as u8 as f32])
    }

    /// What the island's editor has: its picture, or its video while that's the ground.
    fn island_ours(&self) -> &'static str {
        if self.island_bg() == "Video" { "Island video" } else { "Island picture" }
    }

    // (each its own crop)
    fn island_crop_key(&self, stand: bool) -> &'static str {
        match (self.island_bg() == "Video", stand) {
            (false, false) => "netherflow.islandcrop",
            (false, true) => "netherflow.islandcropv",
            (true, false) => "netherflow.islandvidcrop",
            (true, true) => "netherflow.islandvidcropv",
        }
    }

    // a file kept under its key: the one before, when it was a copy of the app's own (beside `by`) — to be removed
    fn island_keep(&mut self, key: &str, to: &std::path::Path, by: &std::path::Path) -> Option<std::path::PathBuf> {
        let old = std::path::PathBuf::from(self.store.get(key));
        self.store.set(key, to.to_string_lossy().into_owned());
        Some(old).filter(|o| o != to && o.parent() == by.parent() && o.file_name().is_some_and(|n| n.to_string_lossy().starts_with("island-")))
    }

    /// Island picture's crop across, or standing, as kept (edit.rs changes it) — Island video's own while that's the ground.
    pub(crate) fn island_crop(&self, stand: bool) -> Crop {
        crop_of(self.store.get(self.island_crop_key(stand)))
    }

    /// Island picture's crop across, or standing, changed: kept, and the island on the screen drawn with it.
    pub(crate) fn island_crop_set(&mut self, c: Crop, stand: bool) {
        let key = self.island_crop_key(stand);
        let v = crop_text(c);
        if v == self.store.get(key) {
            return; // (the same, as far as it's kept: the island not drawn again for nothing)
        }
        self.store.set(key, v);
        win::post(win::Msg::Ground(self.island_ground()));
    }

    /// The dot on Island colour's button: the colour picked (settings.rs).
    pub fn island_dot(&self) -> Option<egui::Color32> {
        crate::moods::hex_of(self.store.get("netherflow.islandcol")).map(|x| egui::Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8))
    }

    // Island picture: the one chosen (the tests: its file given) copied in beside what the app keeps — the island shows
    // the copy, the one chosen free to go — the copy before gone; none given, Windows' file box (never in a test).
    // `vid`: Island video, the same
    pub(crate) fn island_pick(&mut self, path: Option<std::path::PathBuf>, vid: bool) {
        let what = if vid { "Island video" } else { "Island picture" };
        let Some(src) = path else {
            if self.o.offscreen {
                return self.say(format!("{what}: Windows' file box isn't opened in a test"));
            }
            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                let (name, kinds) = if vid { ("Videos", crate::edges::VIDEOS) } else { ("Pictures", crate::edges::PICTURES) };
                if let Some(p) = crate::edges::file_box(name, kinds).into_iter().next() {
                    let _ = tx.send(crate::Msg::Island(Msg::Picture(p, vid)));
                    ctx.request_repaint();
                }
            });
            return;
        };
        let Some(dir) = self.store.dir().map(std::path::PathBuf::from) else { return };
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let to = dir.join(format!("island-{stamp}.png")); // (a name of its own each time: the island reads a new one)
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            if vid {
                let msg = match video::keep(&src, &dir, stamp) {
                    Ok((v, still, img)) => Msg::Edit(Some((still, Some(v))), Ok(edit::for_editor(img))),
                    Err(e) => Msg::Edit(None, Err(format!("{what}: {e}"))),
                };
                let _ = tx.send(crate::Msg::Island(msg));
                return ctx.request_repaint();
            }
            // (kept as the editor shows it — upright as the camera stood: a phone photo's EXIF turn —, 2048 across its
            // longer side at most (the island draws 1024, the editor 1600), as a PNG, which Windows' own reader always
            // reads: the island and its editor see the same picture, an AVIF too. On a thread: a big photo takes a moment)
            let msg = match std::fs::read(&src).ok().and_then(|b| crate::edges::read_picture(&b)) {
                None => Msg::Edit(None, Err(format!("{what}: it couldn't be read"))),
                Some(img) => {
                    let img = if img.width().max(img.height()) > 2048 { img.resize(2048, 2048, image::imageops::FilterType::Lanczos3) } else { img };
                    let kept = if img.color().has_alpha() { img.to_rgba8().save_with_format(&to, image::ImageFormat::Png) } else { img.to_rgb8().save_with_format(&to, image::ImageFormat::Png) };
                    match kept {
                        Ok(()) => Msg::Edit(Some((to, None)), Ok(edit::for_editor(img))),
                        Err(e) => Msg::Edit(None, Err(format!("{what}: it couldn't be kept ({e})"))),
                    }
                }
            };
            let _ = tx.send(crate::Msg::Island(msg));
            ctx.request_repaint();
        });
    }

    /// How many seconds the island is held before it moves (1 to 10; 1 when none is kept).
    fn island_hold(&self) -> u32 {
        self.store.get("netherflow.islandhold").parse::<f64>().map_or(1, |n| n.round().clamp(1., 10.) as u32)
    }

    /// Settings' rows (settings.rs): Island position's first button says Done while the island is being moved.
    pub fn island_rows(&self, out: &mut [crate::settings::Row]) {
        if let Some(r) = out.iter_mut().find(|r| r.label == "Island position") {
            if self.island.moving {
                r.kind = crate::settings::Kind::Seg(&["Done", "Top middle"]);
            }
            if self.island.edge {
                r.note = EDGE_NOTE.into(); // (its words follow the look)
            }
        }
    }

    /// A choice pressed on one of its rows: done and kept (the page's keys and values).
    pub fn island_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            "Hide controls" if ["Off", "Full screen", "On"].contains(&v) => {
                self.store.set("netherflow.autohide", v);
                (self.island.hide.idle, self.island.hide.since) = (false, self.t); // (back, the wait from now)
            }
            "Island" if cfg!(windows) => {
                self.island.on = v == "On";
                self.store.set("netherflow.island", if self.island.on { "" } else { "Off" });
                if self.island.on {
                    self.island_open();
                }
            }
            "Island look" if cfg!(windows) && ["Floating", "Edge"].contains(&v) => {
                self.island.edge = v == "Edge";
                self.store.set("netherflow.islandlook", if v == "Floating" { "" } else { v });
                win::post(win::Msg::Look(self.island.edge, true)); // (moved at once: to the top middle, or where it floated)
                win::post(win::Msg::Ground(self.island_ground())); // (and its ground again)
            }
            "Island size" | "Island beat" | "Island cover" if cfg!(windows) => {
                let (key, first) = island_key(label);
                self.store.set(key, if v == first { "" } else { v });
                win::post(win::Msg::Ground(self.island_ground()));
            }
            "Island glow" if cfg!(windows) => {
                self.island.glow = v == "On";
                self.store.set("netherflow.islandglow", if self.island.glow { "" } else { "Off" });
                self.island.sent = None;
            }
            "Island position" if cfg!(windows) => {
                if v == "Top middle" {
                    win::post(win::Msg::Reset);
                } else {
                    let on = !self.island.moving; // (Move it, or Done)
                    self.island_move(on);
                }
            }
            "Island scene" if cfg!(windows) && SCENES.contains(&v) => {
                self.store.set("netherflow.islandscene", if v == "As the app" { "" } else { v });
                win::post(win::Msg::Ground(self.island_ground()));
            }
            "Island background" if cfg!(windows) && ["Black", "Colour", "Picture", "Video", "Background"].contains(&v) => {
                self.store.set("netherflow.islandbg", if v == "Black" { "" } else { v });
                if v == "Colour" && crate::moods::hex_of(self.store.get("netherflow.islandcol")).is_none() {
                    // (none picked yet: the mood's colour of the moment, kept, to start from)
                    let a = self.pal[1].map(|c| (c.clamp(0., 1.) * 255.).round() as u32);
                    self.store.set("netherflow.islandcol", format!("#{:06x}", a[0] << 16 | a[1] << 8 | a[2]));
                }
                if v == "Picture" && self.store.get("netherflow.islandpic").is_empty() || v == "Video" && self.store.get("netherflow.islandvid").is_empty() {
                    self.island_pick(None, v == "Video"); // (none chosen yet: Windows' file box at once)
                }
                win::post(win::Msg::Ground(self.island_ground()));
            }
            "Island colour" if cfg!(windows) => match v.strip_prefix("Pick=").and_then(crate::moods::hex_of) {
                Some(x) => self.island_msg(Msg::Colour(x)), // (the tests: the colour given, no box)
                None => {
                    // (the app's own picker: picker.rs)
                    // (none picked yet: from the mood's colour of the moment)
                    let mood = self.pal[1].map(|c| (c.clamp(0., 1.) * 255.).round() as u32);
                    let now = crate::moods::hex_of(self.store.get("netherflow.islandcol")).unwrap_or(mood[0] << 16 | mood[1] << 8 | mood[2]);
                    self.pick_colour("Island colour", now, |x| crate::Msg::Island(Msg::Colour(x)));
                }
            },
            "Island picture" | "Island video" if cfg!(windows) => match v {
                "Gallery" => self.gallery_open(1), // (island pictures and videos to take: gallery.rs)
                "Edit" => self.island_edit_open(), // (moved, zoomed, turned in the island's shape: edit.rs)
                _ => match v.strip_prefix("Crop=") {
                    Some(c) => self.island_crop_set(crop_of(c), false), // (the tests: a crop given, as the editor would leave it)
                    None => self.island_pick(v.strip_prefix("Choose=").map(std::path::PathBuf::from), label == "Island video"),
                },
            },
            "Island brightness" if cfg!(windows) && v.ends_with('%') => {
                let n = v.trim_end_matches('%').parse::<u32>().unwrap_or(60).clamp(20, 100);
                self.store.set("netherflow.islandbright", if n == 60 { String::new() } else { n.to_string() });
                win::post(win::Msg::Ground(self.island_ground()));
            }
            "Hold to move" if cfg!(windows) => {
                let n = v.parse::<u32>().unwrap_or(1).clamp(1, 10);
                self.store.set("netherflow.islandhold", if n == 1 { String::new() } else { n.to_string() });
                HOLD.store(n, Relaxed); // (the next press's)
            }
            _ => return false,
        }
        true
    }

    /// The tests' names: island:<control> (pill, art, like, prev, play, next, repeat, name, done — pressed on it),
    /// island:shot:<png>, island:notify:<words>, island:clicked:<tag>, island:move, island:hold (the pill held: a long
    /// press), island:hotkey (Ctrl+Alt+I's message, to the key's own thread), island:drop:<x>:<y> (the Edge look being
    /// moved, let go that share of the way across and down the main screen), island:drag:<x>:<y> (the floating one held and
    /// dragged, its middle that share of the way across and down; anything else: let go), island:freeze:<0…1> (the Edge look held
    /// that far open, for a picture; anything else lets go), island:probe:<dx>:<dy> (would the pointer
    /// that far from the island's middle be the island's: "island cmd probe 1.00", or through to what's under it: 0.00),
    /// island:front:<1|0|passing> (NetherFlow taken as in front — a test window never is —, another app, or the system's
    /// own on the way between two, Alt+Tab's switcher; anything else: Windows' own), island:point:<dx>:<dy> (the
    /// pointer taken as resting that far from the island's middle; anything else: the real one, never moved),
    /// island:game:<1|0> (a game taken as in front of the island — every pointer through it —, or none; anything else:
    /// Windows' own word).
    pub fn island_named(&self, name: &str, arg: &str) -> Option<Act> {
        if name != "island" {
            return None;
        }
        let (what, rest) = arg.split_once(':').unwrap_or((arg, ""));
        Some(match what {
            "shot" => Act::Shot(rest.to_string()),
            "ovlshot" => Act::OvlShot(rest.to_string()),
            "notify" => Act::Notify(rest.to_string()),
            "ask" => Act::Ask(rest.to_string()),
            "clicked" => Act::Clicked(rest.to_string()),
            "move" => Act::Move,
            "hold" => Act::Hold,
            "hotkey" => Act::Hotkey,
            "drop" => {
                let (x, y) = rest.split_once(':')?;
                Act::Drop(x.parse().ok()?, y.parse().ok()?)
            }
            "drag" => Act::Drag(rest.split_once(':').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))),
            "freeze" => Act::Freeze(rest.parse().ok()),
            "front" => Act::Front(match rest {
                "1" => Some(Some(true)),
                "0" => Some(Some(false)),
                "passing" => Some(None),
                _ => None,
            }),
            "point" => Act::Point(rest.split_once(':').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))),
            "game" => Act::Game(match rest {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            }),
            "probe" => {
                let (x, y) = rest.split_once(':')?;
                Act::Probe(x.parse().ok()?, y.parse().ok()?)
            }
            "pill" | "art" | "like" | "prev" | "play" | "next" | "repeat" | "name" | "done" | "outside" | "key-w" | "key-a" | "key-d" | "key-esc" => Act::Press(what.to_string()),
            _ => return None,
        })
    }

    /// Its lines in the tests' log: the controls (hidden or not, how far faded), and what the island was last told.
    pub fn island_log(&self) -> Vec<String> {
        let (s, h) = (&self.island, &self.island.hide);
        let mut out = vec![format!("   hide {} | idle {} | op {:.2} | shield {}", self.hide_mode(), h.idle, 1. - h.k, h.idle || h.waking)];
        if cfg!(windows) {
            let on = if s.on { "On" } else { "Off" };
            let song = s.last.as_ref().filter(|_| s.had).map_or("-".to_string(), |x| {
                let beat = if x.bars.iter().any(|b| *b > 0.01) { "on" } else { "off" };
                // (and the seven summed, and when they were sent: the tests see them move)
                format!("{} | by {} | playing {} | t {:.1} / {:.1} | vol {:.2} | repeat {} | liked {} | next {} | beat {beat} {:.3} @{:.0}", x.title, x.artist, x.playing, x.t, x.dur, x.vol, x.repeat, x.liked, x.next, x.bars.iter().sum::<f32>(), s.sent.map_or(0., |(at, _)| at.elapsed().as_secs_f64() * 1000.))
            });
            // (the play button's turn: its ring's words, the cover in it — screen.rs)
            let g = self.island_ground();
            let ground = match (g.colour, g.pic.is_empty()) {
                _ if g.scene.is_some() => format!("scene {} {}%", self.island_row("Island scene").unwrap_or_default(), self.island_bright()),
                (Some(c), _) => format!("colour #{:02x}{:02x}{:02x} {}%", (c[0] * 255.).round() as u8, (c[1] * 255.).round() as u8, (c[2] * 255.).round() as u8, self.island_bright()),
                (None, false) => format!(
                    "{} {} {}% | crop {:.2},{:.2} {:.2}x {:.0}°{}",
                    if g.vid.is_empty() { "picture" } else { "video" },
                    std::path::Path::new(if g.vid.is_empty() { &g.pic } else { &g.vid }).file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                    self.island_bright(),
                    g.crop[0],
                    g.crop[1],
                    g.crop[2],
                    g.crop[3],
                    if g.vid.is_empty() { String::new() } else { format!(" | {}", video::log()) }
                ),
                _ => "black".to_string(),
            };
            out.push(format!("   island {on} | glow {} | shown {} | moving {} | song {song} | turn {:.3} {:.3} | look {} | ground {ground}", s.glow, s.shown, s.moving, self.spin[0], self.spin[1], if s.edge { "Edge" } else { "Floating" }));
        }
        out
    }

    /// Every frame, before anything is drawn: Hide controls' moment, and the island fed.
    pub fn island_tick(&mut self, ctx: &egui::Context) {
        // (Island background's Background in the mood's colours as they change — a song's cover, a mood picked —: told;
        // and a Video, as a pause stops it)
        let bg = self.island_bg();
        if cfg!(windows) && ["Background", "Video"].contains(&bg) && self.island.started {
            let s = Some(((bg == "Background").then(|| self.island_scene()), self.flow_stopped()));
            if s != self.island.scene_told {
                self.island.scene_told = s;
                win::post(win::Msg::Ground(self.island_ground()));
            }
        }
        self.hide_tick(ctx);
        self.island_feed(ctx);
    }

    /// NetherFlow's own window in front, as the island decides it (the tests' island:front taken too); `was`: as it was last
    /// decided, kept while the system's own is between two apps (overlay.rs).
    pub(crate) fn nf_front(&self, ctx: &egui::Context, was: bool) -> bool {
        let (focused, min, fg) = match self.island.front {
            Some(fg) => (false, false, fg),
            None => ctx.input(|i| (i.viewport().focused == Some(true), i.viewport().minimized == Some(true), win::front())),
        };
        in_front(focused, min, fg, was)
    }

    fn island_feed(&mut self, ctx: &egui::Context) {
        if !self.island.started {
            return;
        }
        // (there while NetherFlow isn't in front — its window not the one in use, or minimised — or while it's moved. In use
        // by its own word or Windows': the two once out of step, the tab stayed out over NetherFlow — 14 Dec, "even when
        // i am in nether flow the edge dynamic island is still there". The system's own in front on the way between two
        // apps — Alt+Tab's switcher, the taskbar —: as it was, never out over NetherFlow as Alt+Tab is pressed on it, 15
        // Dec, "when i alt + tab on nether flow even then the dynamic island is shown"; out once another app's in front)
        let (focused, min, fg) = match self.island.front {
            Some(fg) => (false, false, fg),
            None => ctx.input(|i| (i.viewport().focused == Some(true), i.viewport().minimized == Some(true), win::front())),
        };
        let front = in_front(focused, min, fg, self.island.was_front);
        self.island.was_front = front;
        let has = self.island.on && self.pl.current.is_some();
        let want = self.island.moving || (has && !front);
        if want != self.island.shown {
            self.island.shown = want;
            win::post(win::Msg::Show(want));
        }
        if !has {
            if std::mem::take(&mut self.island.had) {
                self.island.sent = None;
                win::post(win::Msg::State(None));
            }
            return;
        }
        // (~30 times a second; NetherFlow in front, or paused — nothing moving: twice a second is plenty; played or paused: at once.
        // Minimised, the app's frames come four a second: the island's beat wants its thirty)
        let playing = self.playing;
        if want && playing && (ctx.input(|i| i.viewport().minimized == Some(true)) || COVERED.load(std::sync::atomic::Ordering::Relaxed)) {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        let every = Duration::from_millis(if front || !playing { 500 } else { 33 });
        if self.island.sent.is_some_and(|(at, p)| p == playing && at.elapsed() < every) {
            return;
        }
        self.island.sent = Some((Instant::now(), playing));
        self.island.had = true;
        let loud = self.flow_heard.filter(|_| std::env::var_os("NETHERFLOW_LOUD").is_some()); // (the tests' pretend music: paused.rs)
        let bars = bars(if playing { loud.as_ref().or(self.eng.live()) } else { None }, &mut self.island.peak);
        let (t, dur) = self.clock();
        let next = self.pl.has_next();
        let Some(c) = &self.pl.current else { return };
        let s = Song {
            title: c.title.clone(),
            artist: if c.artist.is_empty() { "Unknown artist".into() } else { c.artist.clone() }, // (the page's: the player bar's words)
            art: art_key(c),
            playing,
            t,
            dur,
            vol: if self.muted { 0. } else { vol_at(self.vol) as f64 },
            repeat: self.pl.repeat.name(),
            liked: self.lib.is_liked(&c.id),
            next,
            bars,
            glow: self.island.glow,
            a: Some([self.pal[1][0], self.pal[1][1], self.pal[1][2]]),
            line: self.lyrics_line_now(),
        };
        self.island.last = Some(s.clone());
        win::post(win::Msg::State(Some(s)));
    }

    // ---------- Hide controls ----------

    /// Settings › Hide controls: Off, Full screen (till one's picked: only in full screen and the Visualiser) or On.
    /// Hide controls for a phone's player (Kotlin fades them): 0 never, 1 where the song fills the screen, 2 whenever one plays.
    pub fn hides(&self) -> u8 {
        match self.hide_mode() {
            "Off" => 0,
            "On" => 2,
            _ => 1,
        }
    }

    fn hide_mode(&self) -> &'static str {
        match self.store.get("netherflow.autohide") {
            "Off" => "Off",
            "On" => "On",
            _ if crate::phone::tv() => "On", // (watched from across the room, the remote put down: 1.6.5's)
            _ => "Full screen",
        }
    }

    // (they may go: in full screen or the Visualiser — not Off —, or while a song plays — On —; a song on the stage, not home)
    fn hide_ok(&self) -> bool {
        let m = self.hide_mode();
        (m != "Off" && (self.full || self.view() == "Visualiser") || m == "On" && self.playing) && self.pl.current.is_some() && !self.home && !self.place_designing()
    }

    // the page's wake and rest: any mouse move, press, wheel or key brings them back, and they go after 2.6 still seconds
    // (not over anything open — a panel, a menu, a page —, nor with a button held); a press while they're away only brings
    // them back (the shield takes it) and keeps them pressable from half a second after it's let go; paused (On), back in
    // a moment. Faded over .7 s each way, as the page's transition.
    fn hide_tick(&mut self, ctx: &egui::Context) {
        let t = self.t;
        let ok = self.hide_ok();
        let open = self.panel.is_some() || self.page.is_some() || self.menu.is_some() || self.sounds.open || self.ask.is_some();
        let last = self.island.hide.at;
        let (stir, at, down, pressed) = ctx.input(|i| {
            use egui::Event as E;
            let (mut stir, mut at) = (false, last);
            for e in &i.events {
                match e {
                    // (a move is one that goes somewhere: Windows also says the mouse moved when it hasn't, a browser doesn't)
                    E::PointerMoved(p) => stir |= at.replace(*p) != Some(*p),
                    E::PointerButton { .. } | E::MouseWheel { .. } | E::Key { .. } | E::Text(_) | E::Touch { .. } => stir = true,
                    _ => {}
                }
            }
            (stir, at, i.pointer.any_down(), i.pointer.any_pressed())
        });
        let playing = self.playing;
        let h = &mut self.island.hide;
        h.at = at;
        if h.idle && pressed {
            h.waking = true;
        }
        if h.waking {
            if down {
                h.wake_end = t + 0.5;
            } else if t >= h.wake_end {
                h.waking = false;
            }
        }
        let played = playing && !std::mem::replace(&mut h.was_playing, playing);
        if stir || (played && !h.idle) {
            (h.idle, h.since) = (false, t);
        }
        if h.idle && !ok {
            if t - *h.bad.get_or_insert(t) >= 0.8 {
                (h.idle, h.since) = (false, t);
            }
        } else {
            h.bad = None;
        }
        if !ok || open || down {
            if !h.idle {
                h.since = t;
            }
        } else if !h.idle && t - h.since >= 2.6 {
            h.idle = true;
        }
        // (with nothing moving the window rests — no frame drawn till one's asked for: frame.rs —; they still go on time,
        // and come back on time)
        if ok && !open && !down && !h.idle {
            ctx.request_repaint_after(Duration::from_secs_f64((h.since + 2.6 - t).max(0.)));
        }
        if let Some(b) = h.bad.filter(|_| h.idle) {
            ctx.request_repaint_after(Duration::from_secs_f64((b + 0.8 - t).max(0.)));
        }
        let to = if h.idle { 1. } else { 0. };
        if to != h.to {
            (h.from, h.to, h.t0) = (h.k, to, t);
        }
        h.k = if crate::cursor::motion() { h.from + (h.to - h.from) * bez(EASE, ((t - h.t0) / 0.7).clamp(0., 1.) as f32) } else { h.to };
        if h.k != h.to {
            ctx.request_repaint();
        }
    }

    /// Hide controls (main.rs, raw_input_hook: before egui's own keys): hidden, going round by Tab with the keys on a
    /// control, a key only brings them back — the page's first key, as a first tap (the media and volume keys aren't
    /// egui's: Windows' own, they work unseen). Any other time it brings them back and acts (hide_tick).
    /// ponytail: any control with the keys counts as hidden (the page: only in its header, bar, map, Sing's bar, window
    /// buttons) — the stage has nothing else to Tab to.
    pub fn hide_first_key(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let t = self.t;
        let h = &mut self.island.hide;
        if !h.idle || !crate::ui::tabbing(ctx) || ctx.memory(|m| m.focused()).is_none() {
            return;
        }
        let n = raw.events.len();
        raw.events.retain(|e| !matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)));
        if raw.events.len() != n {
            (h.idle, h.since) = (false, t);
        }
    }

    /// Hide controls (screen.rs, before a part that fades): where it begins in what's drawn.
    pub fn hide_mark(&self, ui: &egui::Ui) -> ShapeIdx {
        ui.ctx().graphics(|g| g.get(ui.layer_id()).map_or(ShapeIdx(0), |l| l.next_idx()))
    }

    /// Hide controls: how far they've gone (0 there … 1 gone).
    pub fn hide_k(&self) -> f32 {
        self.island.hide.k
    }

    /// Hide controls (screen.rs, after it): what was drawn since `from`, faded as the controls go and moved `dy` (the page's
    /// header 14 px up, its bar 14 px down, the window's buttons where they are).
    pub fn hide_now(&self, ui: &egui::Ui, from: ShapeIdx, dy: f32) {
        crate::themes::look::hiding(0., 0.);
        let k = self.island.hide.k;
        if k <= 0. {
            return;
        }
        let op = 1. - k;
        let tf = egui::emath::TSTransform::from_translation(egui::vec2(0., dy * k));
        ui.ctx().graphics_mut(|g| {
            let list = g.entry(ui.layer_id());
            let end = list.next_idx();
            for i in from.0..end.0 {
                list.mutate_shape(ShapeIdx(i), |s| {
                    // ponytail: a frosted pane (the graphics card's: it can't be faded) is there till half way, then gone —
                    // and where it goes already (look.rs, there)
                    if matches!(s.shape, egui::Shape::Callback(_)) {
                        if op < 0.5 {
                            s.shape = egui::Shape::Noop;
                        }
                        s.clip_rect = tf * s.clip_rect;
                        return;
                    }
                    epaint::shape_transform::adjust_colors(&mut s.shape, move |c| {
                        if *c != Color32::PLACEHOLDER {
                            *c = c.gamma_multiply(op);
                        }
                    });
                    s.transform(tf);
                });
            }
        });
    }

    /// Hide controls (screen.rs): while they're away, a thin line along the window's foot for how far the song's got, in
    /// the mood's colours (the page's .trail: 2 px, the second accent to the first, glowing).
    pub fn hide_trail(&self, p: &egui::Painter, th: &crate::ui::Th, s: Rect, frac: f32) {
        let k = 0.85 * self.island.hide.k;
        if k <= 0. || self.home || self.pl.current.is_none() {
            return;
        }
        let r = Rect::from_min_max(pos2(s.left(), s.bottom() - 2.), pos2(s.left() + s.width() * frac.clamp(0., 1.), s.bottom()));
        p.add(epaint::RectShape::filled(r, 0., th.a.gamma_multiply(k)).with_blur_width(10.));
        let (b, a) = (th.b.gamma_multiply(k), th.a.gamma_multiply(k));
        let mut m = egui::Mesh::default();
        for (at, c) in [(r.left_top(), b), (r.right_top(), a), (r.right_bottom(), a), (r.left_bottom(), b)] {
            m.colored_vertex(at, c);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(m);
    }

    /// Hide controls (screen.rs, last): hidden, nothing under them can be pressed or hovered — a clear sheet over the
    /// window takes the pointer and hides its arrow, till the press that brings them back is over.
    pub fn hide_shield(&self, ui: &egui::Ui) {
        let h = &self.island.hide;
        if h.idle || h.waking {
            let r = ui.interact(ui.max_rect(), egui::Id::unique("hide-shield"), egui::Sense::CLICK | egui::Sense::DRAG);
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beat_against_its_own_peak() {
        let mut peak = [0.25; 7];
        // (a loud bass, the rest quiet: the bass bar full, its peak at its level; a quiet band stays low)
        let mut f = [2u8; 512];
        f[1] = 255;
        let b = bars(Some(&f), &mut peak);
        assert_eq!(b[0], 1.);
        assert_eq!(peak[0], 1.);
        assert!(b[3] < 0.01, "{b:?}");
        // (nothing heard: all still, the peaks sinking slowly to their floor)
        let b = bars(None, &mut peak);
        assert_eq!(b, [0.; 7]);
        assert!((peak[0] - 0.985).abs() < 1e-6);
        for _ in 0..500 {
            bars(None, &mut peak);
        }
        assert_eq!(peak[0], 0.2);
    }

    #[test]
    fn the_volume_as_its_slider_shows_it() {
        for v in [0., 0.5, 1., 1.6, 3.] {
            assert!((vol_of(vol_at(v)) - v).abs() < 1e-5, "{v}");
        }
        assert_eq!(vol_at(3.), 2.);
    }

    #[test]
    fn ease_as_the_css_has_it() {
        assert!(bez(EASE, 0.).abs() < 1e-4);
        assert!((bez(EASE, 1.) - 1.).abs() < 1e-4);
        // (CSS's ease, half way through its time: about 80 % of the way)
        assert!((bez(EASE, 0.5) - 0.8024).abs() < 0.002, "{}", bez(EASE, 0.5));
    }

    // NetherFlow in front by its window's word or Windows', never minimised; Alt+Tab's switcher or the taskbar in front
    // (None) keeps what was: pressed on NetherFlow, the island stays away; on the way from another app, it stays out
    #[test]
    fn in_front_through_the_switcher() {
        assert!(in_front(true, false, Some(false), false) && in_front(false, false, Some(true), false));
        assert!(!in_front(true, true, Some(true), true) && !in_front(false, false, Some(false), true));
        assert!(in_front(false, false, None, true) && !in_front(false, false, None, false) && !in_front(false, true, None, true));
    }
}
