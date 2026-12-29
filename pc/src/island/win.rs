// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The island's window: the desktop helper's island (desktop/src/island.rs), drawn the same way, now inside the app. What's
// playing, at the top middle of the screen over every other app, in island.html's design, part for part. Compact: a black
// pill as wide as the song needs (the cover, the song's name, seven bars beating with the music). Clicked, it
// springs open into the player: the cover, the song, the beat, the timeline, like, previous, play, next, repeat, the
// volume, NetherFlow; the pointer gone a moment, it closes. An optional glow in the mood's colour swells with the bass.
// Being moved (Settings › Island position, Ctrl+Alt+I, or held still a second — or Settings › Hold to move's seconds — the
// same hold carries it on): it gathers into a round drop, the cover in it, carried under the pointer and drawn out by
// its speed; let go, it flies to where it lands and spreads into its shape there. A click on it, Esc or Done: where it was.
// Settings › Island look's Edge: the same island as a black tab on the top, left or right edge of the screen, melting
// into it (shape.rs's Tab: flares curving into the edge, the far corners rounded); closed, a small cover and five bars
// beating, swelling a little with the pointer on it; clicked, it springs open into the player (the cover, the song, its
// artist, the line being sung, the beat, the timeline, like, previous, play, next, repeat), closed again by a click
// elsewhere or Esc. Only ever on those three edges: moved, it's dropped onto the nearest of them where it's let go; Ctrl+Alt+I
// asks where to go instead — the other two edges' keys (W top, A left, D right) — and pours it onto that one.
// Drawn with Direct2D in software into a layered window on a thread of its own, never taking the focus: only the island's
// own black shape takes the pointer (shape.rs) — near it, over its glow or shadow, presses, the wheel and the pointer go
// straight through to what's under it. Its place: the top middle of the main screen, or where it was
// dragged to (island.json beside the app's store), kept inside its screen. What it shows comes from the app's frames
// (island.rs's island_tick); what's pressed goes back through `back` as the app's own presses. A test run's island is
// made off the screen and never shown, never over everything else.
use super::shape::{self, Round, Seg, Side, Tab, FLARE};
use super::{bez, Curve, Song, EASE, HOLD};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

mod looks;

const W: f32 = 600.;
const H: f32 = 260.;
const TOP: f32 = 8.;
const OPEN_W: f32 = 380.;
const OPEN_H: f32 = 212.;
const VMAX: f32 = 230.; // (the floating island stood up on a side of its screen: at most this tall, its window's room)
const WM_NF: u32 = WM_APP + 1; // (the app said something: in the queue)
const WM_ART: u32 = WM_APP + 2; // (a cover came)
const WM_MOUSELEAVE: u32 = 0x02A3;
// the Edge look: its window on a side edge (on the top one, W × H), the tab closed and open (along the top edge × out)
const SW: f32 = 480.;
const SH: f32 = 300.;
const E_SHUT: (f32, f32) = (190., 30.);
const E_OPEN: (f32, f32) = (420., 150.);
const E_NAME: f32 = E_OPEN.0 - 84. - 46.; // (the room for the song's name, the beat beside it)
const ASK: f32 = 0.36; // (how far the Edge look opens to ask where to go)

// ---- what the app says ----
pub enum Msg {
    State(Option<Song>),
    Show(bool),
    Move(bool),
    Reset,
    Click(String), // (the tests: a control pressed, as by the pointer)
    Shot(String),  // (the tests: what's drawn, to a PNG)
    Hold,          // (the tests: the pill pressed and held, never let go)
    Probe(f32, f32), // (the tests: would the pointer this far from the island's middle be its, or go through?)
    Look(bool, bool), // (Edge or Floating; the user's pick — Edge from the top middle — or the start's)
    Drop(f32, f32),   // (the tests: being moved, let go this far across and down the main screen)
    Drag(Option<(f32, f32)>), // (the tests: held and dragged, its middle this far across and down the main screen; None: let go)
    Freeze(Option<f32>), // (the tests: the Edge look held this far open, for its pictures)
    Point(Option<(f32, f32)>), // (the tests: the pointer taken as resting this far from its middle; None: the real one)
    Game(Option<bool>),        // (the tests: a game taken as in front of it, or none; None: Windows' own word — game_front)
    Ground(super::Ground),     // (Settings › Island background, colour, picture, brightness: island.rs)
}

/// What a press on it says back to the app (main.js's "island-cmd"): its name, and a number for the sliders.
pub type Back = Box<dyn Fn(&str, Option<f64>)>;

// ---- the queue from the other threads (the app's frames; covers fetched) ----
/// A frame of its ground's video come (video.rs): drawn now, should nothing else on the island move.
pub(super) fn wake() {
    let h = HWND_.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_NF, WPARAM(0), LPARAM(0));
        }
    }
}

static HWND_: AtomicIsize = AtomicIsize::new(0);
static QUEUE: Mutex<Vec<Msg>> = Mutex::new(Vec::new());
static ARTS: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());

pub fn post(m: Msg) {
    let mut q = QUEUE.lock().unwrap();
    let h = HWND_.load(Relaxed);
    if h == 0 && matches!(m, Msg::State(_)) {
        q.retain(|x| !matches!(x, Msg::State(_))); // (no window yet: a song's frames, only the latest — its look kept)
    }
    q.push(m);
    if h == 0 {
        // (no window yet, or none to be had: the latest kept)
        let n = q.len();
        if n > 32 {
            q.drain(..n - 32);
        }
        return;
    }
    drop(q);
    unsafe {
        let _ = PostMessageW(Some(HWND(h as _)), WM_NF, WPARAM(0), LPARAM(0));
    }
}

// tabular figures in laid-out words (all their figures as wide: times that don't wiggle as they tick): their new width
unsafe fn tabular(dw: &IDWriteFactory, l: &IDWriteTextLayout, len: u32) -> Option<f32> {
    let t = dw.CreateTypography().ok()?;
    t.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 }).ok()?;
    l.SetTypography(&t, DWRITE_TEXT_RANGE { startPosition: 0, length: len }).ok()?;
    let mut m = DWRITE_TEXT_METRICS::default();
    l.GetMetrics(&mut m).ok()?;
    Some(m.widthIncludingTrailingWhitespace)
}

// ---- easing, as the CSS has it ----
const SPRING: Curve = (0.32, 1.22, 0.42, 1.); // (the island's size)
const POP: Curve = (0.32, 1.3, 0.42, 1.); // (coming back)
const PRESS: Curve = (0.3, 1.6, 0.5, 1.); // (a button pressed)
const FLOW: Curve = (0.45, 0., 0.55, 1.); // (the words through a turn: out as it draws in, in as it flows out)

// the floating island turning between across and upright, as water (the user's "smooth, rich, like a bubble or water"):
// drawn in to a round drop (PULL s, eased), then flowing out into its new shape on a spring that over-shoots a little —
// thinner across as it runs, a hair fatter as it settles — and wobbles still; done TURN s in
const PULL: f32 = 0.24;
const DROP: f32 = 44.;
const TURN: f32 = PULL + 6. / (0.6 * 15.);

/// Its size `e` s into a turn from `from` to `to` (width, height); its corners always half its narrower side (pill_r).
fn turn_size(e: f32, from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    if e < PULL {
        let k = smooth(0., PULL, e);
        return (from.0 + (DROP - from.0) * k, from.1 + (DROP - from.1) * k);
    }
    let q = shape::spring(e - PULL, 15., 0.6);
    let thin = 2.5 * (std::f32::consts::PI * q.clamp(0., 1.)).sin();
    let ax = |t: f32, cross: bool| DROP + (t - DROP) * q - if cross { thin } else { 0. };
    (ax(to.0, to.0 < to.1), ax(to.1, to.1 <= to.0))
}

/// Which side of its screen (its left and right, in pixels) a middle `cx` is within 300 of: -1 left, 1 right, 0 neither.
/// The side it's on now (`cur`) is left only 40 further out: hovering at the line never flips it to and fro.
fn side_of(cx: i32, left: i32, right: i32, s: f32, cur: i8) -> i8 {
    let near = |n: i8| ((if cur == n { 340. } else { 300. }) * s) as i32;
    if cx - left < near(-1) {
        -1
    } else if right - cx < near(1) {
        1
    } else {
        0
    }
}

/// Stood up by a side, `raw` in its window from its left: kept in its window (vx), and how far the window moves (px) so
/// the island stays where `raw` puts it
fn stand_in(raw: f32, s: f32) -> (f32, i32) {
    let k = raw.clamp(4., W - 40.);
    (k, ((raw - k) * s).round() as i32)
}

/// Its own drag (the pointer captured, the window moved by the island itself, a frame at a time — never the system's
/// move loop): the pointer on the screen (px), where it was pressed, and the farthest it has gone from there (px)
#[derive(Clone, Copy)]
struct Mv {
    org: (i32, i32), // (its window when it was taken: a test's posted pointer is from there)
    ptr: (f32, f32),
    p0: (f32, f32),
    far: f32,
    off: (f32, f32), // (the drop's middle from the pointer as it was taken: gone in PULL s, the pointer followed 1:1 all the while)
    t: Instant,
}

/// The island picked up to be moved (a long press, Move it): gathered into a round drop (DROP), carried with its middle
/// under the pointer, 1:1, drawn out along its way by its speed; let go, flown to where it lands on a spring and spread
/// into its shape there, its words last. On the screen (px): its shape when picked up (its middle; its size, in units),
/// its middle now, its speed (smoothed ~50 ms), the way it's drawn out and how far (blob_shape) with that spring's speed,
/// where it flies to once let go, its window's place there, and since when it spreads
#[derive(Clone, Copy)]
struct Blob {
    t0: Instant,
    from: (f32, f32, f32, f32),
    c: (f32, f32),
    v: (f32, f32),
    ang: f32,
    st: (f32, f32),
    fly: Option<(f32, f32)>,
    home: (i32, i32),
    spread: Option<Instant>,
    flown: f32, // (s flown: never a drop that stays one — blob_step)
    words: f32, // (spreading: how far its words have come — once come, they stay)
}

/// The drop's size `e` s after it was picked up from a `from` sized shape, drawn out `a` along its way (its area kept;
/// below 0, squashed): along its way, and across it
fn blob_shape(e: f32, from: (f32, f32), a: f32) -> (f32, f32) {
    let (w, h) = if e < TURN { turn_size(e, from, (DROP, DROP)) } else { (DROP, DROP) };
    let a = if e < PULL { 0. } else { a.clamp(-0.15, 0.4) };
    (w * (1. + a), h / (1. + a))
}

/// How far a `w` x `h` drop (its ends half round), turned `ang`, reaches from its middle: across, and up and down. Its
/// round ends, never the corners of a box round it — a turned round drop is as tall as ever (by a box's corners, one let
/// go at a slant was held short of its edge, and stayed a drop: 15 Dec)
fn reach(w: f32, h: f32, ang: f32) -> (f32, f32) {
    let (sn, cs) = ang.sin_cos();
    let (r, l) = (w.min(h) / 2., (w - h).abs() / 2.);
    if w >= h {
        (r + l * cs.abs(), r + l * sn.abs())
    } else {
        (r + l * sn.abs(), r + l * cs.abs())
    }
}

// a pointer pushed `d` past where it's held: how far it gives — never more than `c` (a rubber band)
fn rub(d: f32, c: f32) -> f32 {
    c * (1. - 1. / (d.max(0.) * 0.55 / c + 1.))
}

// `v` kept between `lo` and `hi`, giving a little (rub) past either; crossed limits (a screen narrower than it): its middle
fn hold_in(v: f32, lo: f32, hi: f32, c: f32) -> f32 {
    if hi < lo {
        (lo + hi) / 2.
    } else if v < lo {
        lo - rub(lo - v, c)
    } else if v > hi {
        hi + rub(v - hi, c)
    } else {
        v
    }
}

// one step of a spring (stiffness w², damping 2zw) from (x, v) toward `to`, `dt` s — in 4 ms steps, steady at any rate
fn spring_step(x: &mut f32, v: &mut f32, to: f32, w: f32, z: f32, dt: f32) {
    let n = (dt / 0.004).ceil().max(1.);
    let h = dt / n;
    for _ in 0..n as usize {
        *v += (w * w * (to - *x) - 2. * z * w * *v) * h;
        *x += *v * h;
    }
}

#[derive(Clone, Copy)]
struct Tw {
    from: f32,
    to: f32,
    t0: Instant,
    dur: f32,
    delay: f32,
    c: Curve,
}

// a spring from where it is to `to` (shape.rs's spring: quick, a hair past, settled)
#[derive(Clone, Copy)]
struct Sp {
    from: f32,
    to: f32,
    t0: Instant,
    delay: f32,
    w: f32,
    z: f32,
}

impl Sp {
    fn new(v: f32) -> Self {
        Self { from: v, to: v, t0: Instant::now(), delay: 0., w: 30., z: 0.8 }
    }
    fn get(&self) -> f32 {
        self.at(self.t0.elapsed().as_secs_f32())
    }
    // (`e` s after it set off; how fast it goes now, a share of its way a second)
    fn at(&self, e: f32) -> f32 {
        let e = e - self.delay;
        if e <= 0. {
            self.from
        } else if e >= 6. / (self.z * self.w) {
            self.to
        } else {
            self.from + (self.to - self.from) * shape::spring(e, self.w, self.z)
        }
    }
    fn vel(&self) -> f32 {
        let e = self.t0.elapsed().as_secs_f32();
        (self.at(e) - self.at(e - 0.01)) / 0.01
    }
    fn go(&mut self, to: f32, w: f32, z: f32, delay: f32) {
        if to != self.to {
            *self = Self { from: self.get(), to, t0: Instant::now(), delay, w, z };
        }
    }
    fn jump(&mut self, v: f32) {
        *self = Self::new(v);
    }
    fn busy(&self) -> bool {
        self.t0.elapsed().as_secs_f32() < self.delay + 6. / (self.z * self.w)
    }
}

/// The Edge look's open-ness as a drop of water has it: its reach out of the edge (`o`) leads, its width along the edge
/// (`a`) follows a moment later on a softer spring — the shape stretches toward where it goes and rounds back, a little
/// wobble between the two dying away (tab)
#[derive(Clone, Copy)]
struct Drop2 {
    o: Sp,
    a: Sp,
}

impl Drop2 {
    fn new(v: f32) -> Self {
        Self { o: Sp::new(v), a: Sp::new(v) }
    }
    fn go(&mut self, to: f32, w: f32, z: f32, delay: f32) {
        self.o.go(to, w, z, delay);
        self.a.go(to, w * 0.72, (z + 0.08).min(0.95), delay + 0.02);
    }
    fn jump(&mut self, v: f32) {
        *self = Self::new(v);
    }
    fn busy(&self) -> bool {
        self.o.busy() || self.a.busy()
    }
}

/// Seconds since `t` (not yet: 0; none: ever so long).
fn since(t: Option<Instant>) -> f32 {
    t.map_or(f32::MAX, |t| Instant::now().saturating_duration_since(t).as_secs_f32())
}

thread_local! {
    // (the closed Edge tab's name longer than its room: it glides, so the island goes on drawing - paused too)
    static NAME_GLIDES: std::cell::Cell<bool> = std::cell::Cell::new(false);
    // (words drawn this frame: the tests' count — none while it's a drop)
    static WORDS: std::cell::Cell<u32> = std::cell::Cell::new(0);
}

// how far a name `over` px longer than its room has glided `t` s after it came: at rest 1.5 s, to its end at about 30 px
// a second (eased in and out), at rest 1.5 s, back, and again
fn glide(over: f32, t: f32) -> f32 {
    if over <= 0. {
        return 0.;
    }
    let go = (over / 30.).max(0.8);
    let u = t % (2. * (1.5 + go));
    let s = |x: f32| x * x * (3. - 2. * x);
    if u < 1.5 {
        0.
    } else if u < 1.5 + go {
        over * s((u - 1.5) / go)
    } else if u < 3. + go {
        over
    } else {
        over * (1. - s(((u - 3. - go) / go).min(1.)))
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Tw {
    fn new(v: f32) -> Self {
        Self { from: v, to: v, t0: Instant::now(), dur: 0., delay: 0., c: EASE }
    }
    fn get(&self) -> f32 {
        let e = self.t0.elapsed().as_secs_f32() - self.delay;
        if e <= 0. {
            self.from
        } else if e >= self.dur {
            self.to
        } else {
            self.from + (self.to - self.from) * bez(self.c, e / self.dur)
        }
    }
    fn go(&mut self, to: f32, dur: f32, delay: f32, c: Curve) {
        if to == self.to && self.busy() {
            return;
        }
        *self = Self { from: self.get(), to, t0: Instant::now(), dur, delay, c };
    }
    fn jump(&mut self, v: f32) {
        *self = Self::new(v);
    }
    fn busy(&self) -> bool {
        self.t0.elapsed().as_secs_f32() < self.delay + self.dur
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    None,
    Pill,
    Art,
    Like,
    Prev,
    Play,
    Next,
    Rep,
    Seek,
    Vol,
    Name,
    Done,
    Drag,
    Island,
}

struct Icons {
    like: ID2D1PathGeometry,
    prev: ID2D1PathGeometry,
    play: ID2D1PathGeometry,
    next: ID2D1PathGeometry,
    rep: ID2D1PathGeometry,
    low: ID2D1PathGeometry,
    high: ID2D1PathGeometry,
}

struct Ui {
    hwnd: HWND,
    scale: f32,
    pos: (i32, i32),
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    wic: IWICImagingFactory,
    rt: ID2D1DCRenderTarget,
    dc: HDC,
    dib: HBITMAP,
    bits: *mut u8,
    br: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    ic: Icons,
    family: String,
    back: Back,
    // what's playing
    song: Option<Song>,
    at: Instant,
    shown: bool,
    moving: bool,
    open: bool,
    // the animations
    vis: Tw,
    scl: Tw,
    w: Tw,
    h: Tw,
    r: Tw,
    pill: Tw,
    panel: Tw,
    // (the floating island by the left or right side of its screen, at the user's word ("when i take it the either of the
    // sides of left or right make it from horizontal to vertical but make it smooth"): stood up along it. How far its
    // words have turned (0 across, 1 down), how far it has gone to that side, which side (-1 left, 1 right: the last
    // one, kept while it goes back), whether it's there, and where in its window it stands there)
    vert: Tw,
    pin: Sp,
    vside: i8,
    von: bool,
    vx: f32,
    turn: Option<(Instant, f32, f32)>, // (turning between the two as water: since, and its size then — turn_size)
    dragging: bool,                    // (held and dragged: its shape follows where it is, under the pointer)
    mv: Option<Mv>,                    // (its own drag: mv_begin)
    blob: Option<Blob>,                // (picked up to be moved, a drop: pick_up)
    down: bool,                        // (the left button down on it: from its own messages, a test's posted ones too)
    logical: bool,                     // (a test run's island dragged: its place a pretend one on the screen, never sent)
    hov: Tw,
    prs: Tw,
    hov_out: (Hit, Tw), // (the control the pointer left: its highlight going, .2 s)
    prs_out: Hit,       // (the control let go of: back to its size on the press's own curve)
    hot: [Tw; 3],       // (the time's track, the volume's — 5 px to 7 — and NetherFlow's name — dim to white —, .2 s)
    lv: [f32; 7],
    last: Instant,
    shown_t: f64,
    // the song's words
    key: String,
    compact_w: f32,
    long: bool,
    tick0: Instant,
    l_title: Option<(IDWriteTextLayout, f32)>,
    l_name: Option<IDWriteTextLayout>,
    l_sub: Option<IDWriteTextLayout>,
    e_name: Option<IDWriteTextLayout>,
    e_name_w: f32,
    e_sub: Option<IDWriteTextLayout>,
    // (a new song while the Edge look is open: the last one's words and cover, fading out under the new ones; when
    // the new cover came)
    swap: Option<(Instant, Option<IDWriteTextLayout>, Option<IDWriteTextLayout>, Vec<(ID2D1Bitmap, ID2D1BitmapBrush)>)>,
    art_in: Instant,
    e_line: Option<(String, Option<IDWriteTextLayout>, Instant, Option<IDWriteTextLayout>)>, // (the line, when it came, the last one)
    // the Edge look: on, where (its edge, the place along it in the screen's pixels, the screen), how far open, poured
    // onto its edge, held for the tests' pictures, the pointer on it since, the window's surface size, the mover's place
    edge: bool,
    spot: Option<(Side, i32, [i32; 4])>,
    ks: Drop2,
    pour: Sp,
    gulp: Option<Instant>,  // (a wobble that dies away: a new song, landing on an edge — gulp)
    sheen: Option<Instant>, // (light sliding over it as it moves: draw_edge)
    ripple: Option<(Instant, f32)>, // (landed on an edge: two swells running out along its free side from where — water)
    freeze: Option<f32>,
    strip: Option<(String, u32, u32, Instant)>, // (the tests: its next frames, one picture each — island:shot:strip:<n>:<folder>)
    ask: bool,                                             // (the Edge look asking where to go: Ctrl+Alt+I — set_ask)
    askf: Tw,                                              // (its words, faded in)
    going: Option<(Instant, (Side, i32, [i32; 4]), f64)>,  // (drained into its edge, then poured onto that one: go_to)
    keys_on: u8,                                           // (the plain keys taken from Windows now: keys)
    was_down: bool,                                        // (a mouse button down at the last look: pointer)
    surf: (i32, i32),
    mover_at: Option<(i32, i32)>,
    // the cover
    art_url: String,
    art_bytes: Vec<u8>,
    art: Vec<(ID2D1Bitmap, ID2D1BitmapBrush)>, // (the cover whole, then in halves: art_decode; none yet, empty)
    // its ground (Settings › Island background): as the app says, its picture's file read, and that made for this surface
    ground: super::Ground,
    ground_bytes: Vec<u8>,
    ground_pic: Option<(ID2D1BitmapBrush, (f32, f32), [f32; 3], ID2D1BitmapBrush, (f32, f32))>, // (its brush, its size, its mean colour, its soft copy's brush and size: ground_decode)
    ground_vid: bool, // (that's its video's newest frame, no longer the picture kept of it: video_take)
    scene_px: Option<(ID2D1Bitmap, ID2D1BitmapBrush, (u32, u32))>, // (Background's newest frame, its brush, its size: scene_take)
    // the pointer
    hover: Hit,
    press: Hit,
    drag: Hit,
    drag_v: f32,
    seek_at: Instant, // (when the time being dragged last moved the song)
    inside: bool,
    close_at: Option<Instant>,
    tracking: bool,
    passing: bool, // (the window see-through for the pointer: it's off the island's shape)
    held_at: Option<(f32, f32)>, // (pressed here and held: half a second without moving and it's being moved)
    point: Option<(f32, f32)>,   // (the tests' pointer, this far from its middle: island:point)
    gaming: bool,                // (a game in front of it, as last looked: the pointer never its — game_front)
    game_test: Option<bool>,     // (the tests' word for that: island:game)
    // what the island itself changed, held till the app agrees (or a moment)
    hold_play: Option<(bool, Instant)>,
    hold_like: Option<(bool, Instant)>,
    hold_vol: Option<(f64, Instant)>,
    hold_t: Option<(f64, Instant, Instant)>,
    // its place
    file: Option<PathBuf>,
    offscreen: bool,
    saved: Option<(i32, i32)>,
    // kept between frames: the labels, the cover's brush, what was last drawn (in the screen's pixels)
    labels: RefCell<std::collections::HashMap<String, (IDWriteTextLayout, f32)>>,
    names: RefCell<Vec<(String, f32, (ID2D1Bitmap, f32, f32, f32, f32, f32))>>, // (the Edge tab's names as pictures: name_pic)
    fades: Option<(ID2D1LinearGradientBrush, ID2D1LinearGradientBrush)>,
    dirty: RECT,
    full: bool,
    // the song's time now
    t_now: f64,
}

fn union(a: &RECT, b: &RECT) -> RECT {
    if b.right <= b.left {
        return *a;
    }
    RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}
fn rr(x: f32, y: f32, w: f32, h: f32, r: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r }
}
fn mx(sx: f32, sy: f32, tx: f32, ty: f32) -> Matrix3x2 {
    Matrix3x2 { M11: sx, M12: 0., M21: 0., M22: sy, M31: tx, M32: ty }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn fmt(s: f64) -> String {
    if !s.is_finite() || s < 0. {
        return "0:00".into();
    }
    format!("{}:{:02}", (s / 60.).floor() as i64, (s % 60.).floor() as i64)
}
const DIM: [f32; 3] = [0.557, 0.557, 0.576]; // (#8e8e93)

// ---- where everything is, for a given size of the island ----
struct Lay {
    x0: f32,
    y0: f32,
    w: f32,
    h: f32,
}

impl Lay {
    fn art1(&self) -> D2D_RECT_F {
        rect(self.x0 + 8., self.y0 + 7., 22., 22.)
    }
    fn art2(&self) -> D2D_RECT_F {
        rect(self.x0 + 22., self.y0 + 18., 54., 54.)
    }
    fn seek(&self) -> D2D_RECT_F {
        rect(self.x0 + 66., self.y0 + 83., (self.w - 22. - 40. - 8. - 66.).max(0.), 14.)
    }
    fn ctl(&self, i: usize) -> D2D_RECT_F {
        let (l, r) = (self.x0 + 28., self.x0 + self.w - 28.);
        let gap = ((r - l) - 5. * 38.) / 4.;
        rect(l + i as f32 * (38. + gap), self.y0 + 108., 38., 38.)
    }
    fn vol(&self, name_w: f32) -> D2D_RECT_F {
        let right = self.x0 + self.w - 22. - name_w - 6. - 9. - 16. - 9.;
        rect(self.x0 + 47., self.y0 + 157., (right - self.x0 - 47.).max(0.), 14.)
    }
    fn name(&self, name_w: f32) -> D2D_RECT_F {
        rect(self.x0 + self.w - 22. - name_w - 6., self.y0 + 155., name_w + 6., 18.)
    }
}

// the Edge look's open panel (420 × 150): the cover, the timeline (the times at its two ends), the five controls
fn e_art(x0: f32, y0: f32) -> D2D_RECT_F {
    rect(x0 + 16., y0 + 16., 56., 56.)
}
fn e_seek(x0: f32, y0: f32) -> D2D_RECT_F {
    rect(x0 + 58., y0 + 85., E_OPEN.0 - 58. - 62., 14.)
}
fn e_ctl(x0: f32, y0: f32, i: usize) -> D2D_RECT_F {
    rect(x0 + E_OPEN.0 / 2. + (i as f32 - 2.) * 60. - 19., y0 + 105., 38., 38.)
}

fn inside(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

impl Ui {
    fn lay(&self) -> Lay {
        let (mut w, mut h) = self.size();
        let p = self.pin.get();
        if self.von && !self.open && crate::cursor::motion() {
            // (let go by a side and flowing to it: stretched along the way as it goes, squashed against it as it lands
            // — its spring's swing past taken by the shape, never past its place)
            let d = (self.vx - (W - 36.) / 2.).abs();
            let st = (self.pin.vel().abs() * d * 0.012).min(8.) - ((p - 1.).max(0.) * d * 0.5).min(8.);
            w += st;
            h -= 0.6 * st;
        }
        // (by a side: against it — closed, stood up; open, the player springing out of it)
        let at = |w: f32| {
            let c = (W - w) / 2.;
            let e = if self.vside < 0 { self.vx } else { self.vx + 36. - w };
            c + (e.clamp(0., (W - w).max(0.)) - c) * p.min(1.)
        };
        if self.spreading() {
            // (let go, the drop spreading into its shape: about its middle, where the drop landed)
            let (fw, fh) = (self.w.to, self.h.to);
            return Lay { x0: at(fw) + (fw - w) / 2., y0: TOP + (fh - h) / 2., w, h };
        }
        Lay { x0: at(w), y0: TOP, w, h }
    }

    fn spreading(&self) -> bool {
        self.blob.is_some_and(|b| b.spread.is_some())
    }

    // let go, the drop spreading into its shape: how far its words have come — only once its shape is within a tenth of
    // its size, never cut by it (blob_step keeps the most: once come, they stay as it wobbles still)
    fn words_k(&self) -> f32 {
        let k = if self.edge_on() {
            let (tab, f) = (self.tab(), self.tab_at(0., 0., 1., 0.));
            [tab.w / f.w, f.w / tab.w, tab.h / f.h, f.h / tab.h]
        } else {
            let l = self.lay();
            [l.w / self.w.to, self.w.to / l.w, l.h / self.h.to, self.h.to / l.h]
        };
        smooth(0.9, 0.99, k.into_iter().fold(1f32, f32::min))
    }

    // its size now: its own, or turning between across and upright (turn_size)
    fn size(&self) -> (f32, f32) {
        let to = (self.w.get(), self.h.get());
        match self.turn {
            Some((t0, fw, fh)) if t0.elapsed().as_secs_f32() < TURN => turn_size(t0.elapsed().as_secs_f32(), (fw, fh), to),
            _ => to,
        }
    }
    fn turning(&self) -> bool {
        self.turn.is_some_and(|t| t.0.elapsed().as_secs_f32() < TURN)
    }

    fn side(&self) -> Side {
        self.spot.map_or(Side::Top, |s| s.0)
    }
    fn edge_on(&self) -> bool {
        self.edge && !self.moving
    }
    // Island size
    fn zoom(&self) -> f32 {
        if self.ground.size > 0. { self.ground.size } else { 1. }
    }
    // its window, in its units: the Edge look on a side edge stands up
    fn dims(&self) -> (f32, f32) {
        if self.edge_on() && self.side() != Side::Top { (SW, SH) } else { (W, H) }
    }
    fn px(&self) -> (i32, i32) {
        let (w, h) = self.dims();
        ((w * self.scale).round() as i32, (h * self.scale).round() as i32)
    }

    // the Edge look's tab as it is now: closed → open (a hair past either way), grown out of its edge as it's poured on
    fn tab(&self) -> Tab {
        // (the pointer on it closed: it swells a hair — 3 deeper on every edge, never longer —, the hint that a click opens
        // it. Never a share of the way to open: on a side, open is 420 out, and that stood it 23 out from its edge — "when
        // I hover over it, slim", the user, 15 Dec)
        let hint = match (self.open || self.ask, self.hover, self.hov_out.0) {
            (false, Hit::Pill, _) => self.hov.get(),
            (false, _, Hit::Pill) => self.hov_out.1.get(),
            _ => 0.,
        };
        let out = if self.side() == Side::Top { E_OPEN.1 } else { E_OPEN.0 };
        let swell = |k: f32| k + 3. / (out - E_SHUT.1) * hint * (1. - k).max(0.);
        let (k, ka) = match self.freeze {
            Some(f) => (f, f),
            None => (swell(self.ks.o.get()), self.ks.a.get()),
        };
        self.tab_at(k, ka, self.pour.get(), self.gulp())
    }

    // ... `k` open (its width `ka`), poured `p` onto its edge, wobbling `g` — at rest, closed: 0, 0, 1, 0
    fn tab_at(&self, k: f32, ka: f32, p: f32, g: f32) -> Tab {
        let (dw, dh) = self.dims();
        let side = self.side();
        let (open_along, open_out) = if side == Side::Top { E_OPEN } else { (E_OPEN.1, E_OPEN.0) };
        // (poured on, it spreads from a drop's width — where it came — out along its edge, as water does; drained, back to it)
        let along = (E_SHUT.0 + (open_along - E_SHUT.0) * ka) * (0.23 + 0.77 * p) * (1. - g);
        let out = ((E_SHUT.1 + (open_out - E_SHUT.1) * k) * p * (1. + 1.5 * g)).max(0.);
        // (stretched — its reach ahead of its width, or behind —: its far corners rounder and its neck, where it meets the
        // edge, wider, as water's are; round again as the two meet)
        let st = (k - ka).abs().min(0.5);
        let r = 10. + 14. * k.clamp(0., 1.) + 12. * st;
        let (w, h) = if side == Side::Top { (along, out) } else { (out, along) };
        let (x, y) = match side {
            Side::Top => ((dw - w) / 2., 0.),
            Side::Left => (0., (dh - h) / 2.),
            Side::Right => (dw - w, (dh - h) / 2.),
        };
        Tab { side, x, y, w, h, r, fl: FLARE * (1. + 0.9 * st) }
    }

    /// A new song, or landing on an edge: a wobble that dies away (~1.4 s) — its reach up as its width draws in, and
    /// back, smaller each time. None with less motion asked for
    fn gulp(&self) -> f32 {
        let e = since(self.gulp);
        if e >= 1.4 || !crate::cursor::motion() {
            0.
        } else {
            (e * std::f32::consts::TAU * 2.2).sin() * (-e * 4.).exp() * 0.05
        }
    }

    /// The Edge look's own liquid moments still going: its wobble, the light sliding over it
    fn liquid(&self) -> bool {
        since(self.gulp) < 1.4 || since(self.sheen) < 1.1 || since(self.ripple.map(|r| r.0)) < 1.
    }

    // the open Edge panel's top left (its content laid out at its full size)
    fn ebox(&self) -> (f32, f32) {
        let (dw, dh) = self.dims();
        match self.side() {
            Side::Top => ((dw - E_OPEN.0) / 2., 0.),
            Side::Left => (0., (dh - E_OPEN.1) / 2.),
            Side::Right => (dw - E_OPEN.0, (dh - E_OPEN.1) / 2.),
        }
    }

    // its middle, in the window's units: the tab's, or the pill's
    fn centre(&self) -> (f32, f32) {
        if self.edge_on() {
            let t = self.tab();
            (t.x + t.w / 2., t.y + t.h / 2.)
        } else {
            let l = self.lay();
            (l.x0 + l.w / 2., l.y0 + l.h / 2.)
        }
    }

    fn text(&self, s: &str, size: f32, weight: DWRITE_FONT_WEIGHT, max_w: f32, trim: bool) -> Option<(IDWriteTextLayout, f32)> {
        unsafe {
            let f = self.dw.CreateTextFormat(&HSTRING::from(self.family.as_str()), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &HSTRING::from("en-us")).ok()?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if trim {
                let sign = self.dw.CreateEllipsisTrimmingSign(&f).ok();
                let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, sign.as_ref());
            }
            let l = self.dw.CreateTextLayout(&wide(s), &f, max_w, 40.).ok()?;
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut m);
            Some((l, m.widthIncludingTrailingWhitespace))
        }
    }

    // a short label (the times, NetherFlow, Done…), laid out once and kept
    fn label(&self, s: &str, size: f32, weight: DWRITE_FONT_WEIGHT) -> Option<(IDWriteTextLayout, f32)> {
        self.label_of(s, size, weight, false)
    }
    // ... tnum: its figures all as wide (the Edge look's times: they don't wiggle as they tick)
    fn label_of(&self, s: &str, size: f32, weight: DWRITE_FONT_WEIGHT, tnum: bool) -> Option<(IDWriteTextLayout, f32)> {
        let key = format!("{size}|{}|{tnum}|{s}", weight.0);
        if let Some(v) = self.labels.borrow().get(&key) {
            return Some(v.clone());
        }
        let mut v = self.text(s, size, weight, 400., false)?;
        if let Some(w) = unsafe { tnum.then(|| tabular(&self.dw, &v.0, s.encode_utf16().count() as u32)).flatten() } {
            v.1 = w;
        }
        let mut m = self.labels.borrow_mut();
        if m.len() > 200 {
            m.clear(); // (the times: a few hundred over a long song, then afresh)
        }
        m.insert(key, v.clone());
        Some(v)
    }

    // the closed Edge tab's song name as a picture of its own, drawn once (per name and screen scale) on the screen's
    // pixels, as crisp as words drawn straight: moved as one piece by any fraction of a pixel, never stepping a pixel at a
    // time nor its letters each snapped on their own (the glide's 0/1 px steps, turned words wobbling letter by letter).
    // Its words' width and line height, the margin round them, the picture's size (the window's units)
    unsafe fn name_pic(&self, n: &str) -> Option<(ID2D1Bitmap, f32, f32, f32, f32, f32)> {
        let s = self.scale;
        if let Some(v) = self.names.borrow().iter().find(|v| v.0 == n && v.1 == s) {
            return Some(v.2.clone());
        }
        let (l, w) = self.label(n, 12., DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
        let mut m = DWRITE_TEXT_METRICS::default();
        l.GetMetrics(&mut m).ok()?;
        let pad = 3. / s; // (3 px round the words: what overhangs their box, and the edges' see-through for the blend)
        let px = D2D_SIZE_U { width: ((w + 2. * pad) * s).ceil() as u32, height: ((m.height + 2. * pad) * s).ceil() as u32 };
        let pic = self.rt.CreateCompatibleRenderTarget(None, Some(&px), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE).ok()?;
        pic.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        if let Ok(p) = self.rt.GetTextRenderingParams() {
            pic.SetTextRenderingParams(&p);
        }
        let white = pic.CreateSolidColorBrush(&rgba(1., 1., 1., 1.), None).ok()?;
        pic.BeginDraw();
        pic.Clear(Some(&rgba(0., 0., 0., 0.)));
        pic.DrawTextLayout(Vector2 { X: pad, Y: pad }, &l, &white, D2D1_DRAW_TEXT_OPTIONS_NONE);
        pic.EndDraw(None, None).ok()?;
        let v = (pic.GetBitmap().ok()?, w, m.height, pad, px.width as f32 / s, px.height as f32 / s);
        let mut all = self.names.borrow_mut();
        if all.len() > 7 {
            all.remove(0); // (the last few: a song change cross-fades two)
        }
        all.push((n.to_string(), s, v.clone()));
        Some(v)
    }

    // a new song (or the same, renamed): its words laid out, the pill as wide as they need (150–340), long ones scroll
    fn words(&mut self) {
        let Some(s) = self.song.clone() else { return };
        let key = format!("{}\n{}", s.title, s.artist);
        if key == self.key {
            return;
        }
        let had = !std::mem::replace(&mut self.key, key).is_empty();
        if had && self.edge_on() && self.open {
            self.swap = Some((Instant::now(), self.e_name.take(), self.e_sub.take(), self.art.clone()));
        }
        if had && self.edge_on() {
            // (a new song: it takes it in — a wobble, the light sliding over it)
            self.gulp = Some(Instant::now());
            self.sheen = Some(Instant::now());
        }
        self.l_title = self.text(&s.title, 13., DWRITE_FONT_WEIGHT_SEMI_BOLD, 4000., false);
        self.l_name = self.text(&s.title, 15., DWRITE_FONT_WEIGHT_SEMI_BOLD, 222., true).map(|x| x.0);
        self.l_sub = self.text(&s.artist, 13., DWRITE_FONT_WEIGHT_NORMAL, 222., true).map(|x| x.0);
        (self.e_name, self.e_name_w) = self.text(&s.title, 15., DWRITE_FONT_WEIGHT_BOLD, 4000., false).map_or((None, 0.), |x| (Some(x.0), x.1));
        self.e_sub = self.text(&s.artist, 13., DWRITE_FONT_WEIGHT_NORMAL, E_OPEN.0 - 84. - 16., true).map(|x| x.0);
        let text = self.l_title.as_ref().map_or(0., |x| x.1); // (the song's name alone: never its artist — the user, 15 Dec)
        let need = 8. + 22. + 10. + text + 10. + 29. + 15.;
        self.compact_w = need.clamp(150., 340.).round();
        self.long = need > 340.;
        self.tick0 = Instant::now();
        self.resize();
    }

    fn resize(&mut self) {
        let stood = self.von && !self.open;
        if self.open && self.turning() {
            let (w, h) = self.size(); // (opened mid-turn: on from where it is)
            (self.w, self.h, self.turn) = (Tw::new(w), Tw::new(h), None);
        }
        let (w, h, r) = if self.open {
            (OPEN_W, OPEN_H, 42.)
        } else if stood {
            (36., self.compact_w.min(VMAX), 18.)
        } else {
            (self.compact_w, 36., 18.)
        };
        // (standing up: it draws in first, to a drop, and runs down the side after; lying down again, the other way
        // round — never the two at once, a box; a capsule all the way, its ends round: pill_r)
        let up = h > w && self.h.to <= self.w.to;
        let down = h < w && self.h.to > self.w.to;
        self.w.go(w, 0.5, if down { 0.12 } else { 0. }, SPRING);
        self.h.go(h, 0.5, if up { 0.12 } else { 0. }, SPRING);
        self.r.go(r, 0.5, 0., SPRING);
        self.vert.go(stood as u8 as f32, 0.64, 0., FLOW);
        // (dragged: under the pointer; let go by a side, to it — a spring that swings a hair past: lay's squash)
        let z = if crate::cursor::motion() { 0.6 } else { 1. };
        self.pin.go((self.von && !self.dragging) as u8 as f32, 12., z, 0.);
    }

    fn set_open(&mut self, on: bool) {
        if self.open == on {
            return;
        }
        self.open = on;
        self.close_at = None;
        self.shown_t = 0.;
        if on {
            self.set_ask(false);
        }
        if self.edge_on() {
            // (a quick spring, a hair past: ~.2 s open, ~.15 s closed; what's in it comes in after the shape starts, and
            // goes first. Less motion asked for: the plain fade, .12 s)
            // (open: its reach leads, a hair past and back, its width following — a drop drawn out of the edge; closed:
            // drawn back in, a little squash into the edge and up again. ~.5 s; light slides over it as it goes)
            let still = !crate::cursor::motion();
            match (on, still) {
                (_, true) => self.ks.go(on as u8 as f32, 400., 0.9, 0.),
                (true, _) => self.ks.go(1., 24., 0.6, 0.),
                (false, _) => self.ks.go(0., 30., 0.7, 0.04),
            }
            self.sheen = Some(Instant::now());
            // (closed, its small cover and beat back once it's drawn in and up again — never cut by the squash)
            let (d1, d2, wait) = if still { (0.12, 0.12, 0.) } else if on { (0.08, 0.14, 0.05) } else { (0.12, 0.08, 0.16) };
            self.pill.go(if on { 0. } else { 1. }, d1, if on { 0. } else { wait }, EASE);
            self.panel.go(if on { 1. } else { 0. }, d2, if on { wait } else { 0. }, EASE);
            return;
        }
        self.pill.go(if on { 0. } else { 1. }, 0.2, 0., EASE);
        self.panel.go(if on { 1. } else { 0. }, 0.25, if on { 0.14 } else { 0. }, EASE);
        self.resize();
    }

    fn playing(&self) -> bool {
        let real = self.song.as_ref().is_some_and(|s| s.playing);
        match self.hold_play {
            Some((v, until)) if v != real && Instant::now() < until => v,
            _ => real,
        }
    }
    fn liked(&self) -> bool {
        let real = self.song.as_ref().is_some_and(|s| s.liked);
        match self.hold_like {
            Some((v, until)) if v != real && Instant::now() < until => v,
            _ => real,
        }
    }
    fn vol(&self) -> f64 {
        if self.drag == Hit::Vol {
            return self.drag_v as f64;
        }
        let real = self.song.as_ref().map_or(1., |s| s.vol);
        match self.hold_vol {
            Some((v, until)) if (v - real).abs() > 0.01 && Instant::now() < until => v,
            _ => real,
        }
    }
    // the time running on between reports (never a hair back: they come in steps; a real jump back still shows)
    fn time(&mut self) -> f64 {
        let Some(s) = &self.song else { return 0. };
        let mut t = (s.t + if self.playing() { self.at.elapsed().as_secs_f64() } else { 0. }).clamp(0., s.dur.max(0.));
        if self.playing() && t < self.shown_t && self.shown_t - t < 1.5 {
            t = self.shown_t;
        }
        self.shown_t = t;
        t
    }

    // the drop picked up (pick_up): its middle in its window (units), and its size along its way and across it
    fn drop_now(&self) -> Option<(Blob, (f32, f32), (f32, f32))> {
        let b = self.blob.filter(|b| b.spread.is_none())?;
        let s = self.scale;
        let c = ((b.c.0 - self.pos.0 as f32) / s, (b.c.1 - self.pos.1 as f32) / s);
        Some((b, c, blob_shape(b.t0.elapsed().as_secs_f32(), (b.from.2, b.from.3), b.st.0)))
    }

    // its corners: closed and standing up by a side, or on its way to or from it, a capsule (its ends half round)
    fn pill_r(&self, l: &Lay) -> f32 {
        let half = 0.5 * l.w.min(l.h);
        if !self.open && (self.von || self.vert.get() > 0. || self.turning()) { half } else { self.r.get().min(half) }
    }

    // the island's own shape: only this takes the pointer
    fn shape(&self) -> Option<Round> {
        if !self.shown || self.vis.to == 0. {
            return None;
        }
        let l = self.lay();
        Some(Round { x: l.x0, y: l.y0, w: l.w, h: l.h, r: self.pill_r(&l) })
    }

    // the pointer here (in the window's units): the island's — on its shape, or pressed on it and not yet let go (a
    // slider dragged off it, a hold, the system's own dragging) — or through to what's under it
    fn takes(&self, x: f32, y: f32) -> bool {
        self.press != Hit::None || self.drag != Hit::None || unsafe { GetCapture() } == self.hwnd || self.on_shape(x, y)
    }

    fn on_shape(&self, x: f32, y: f32) -> bool {
        if self.gaming {
            return false; // (a game in front: the pointer goes through to it, never opening, lighting or carrying the island)
        }
        if let Some((_, c, _)) = self.drop_now() {
            self.shown && self.vis.to > 0. && (x - c.0).hypot(y - c.1) <= DROP / 2. + 2.
        } else if self.edge_on() {
            self.shown && self.vis.to > 0. && self.tab().takes(x, y)
        } else {
            self.shape().is_some_and(|s| shape::takes(&s, x, y))
        }
    }

    // ~30 times a second while it's out (WM_TIMER 4): where the pointer is, and the window see-through for it or not
    // (and the Edge look's opening: the pointer on it a moment)
    fn pointer(&mut self) -> bool {
        // (a game in front of it — or the pointer hidden, as a game hides it —: the pointer goes through, so a game's
        // clicks never land on the island; its own press or drag already under way goes on. Said once each way:
        // "island cmd game 1.00", 0.00)
        let g = self.game_test.unwrap_or_else(|| !self.offscreen && game_front(self.hwnd));
        if g != self.gaming {
            self.gaming = g;
            self.cmd("game", Some(g as u8 as f64));
        }
        let (x, y) = match self.point {
            Some((dx, dy)) => {
                let (cx, cy) = self.centre();
                (cx + dx, cy + dy)
            }
            None => {
                let mut p = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut p);
                }
                ((p.x - self.pos.0) as f32 / self.scale, (p.y - self.pos.1) as f32 / self.scale)
            }
        };
        self.through(!self.takes(x, y));
        // (onto it or off it, also when no move of the pointer's came to it — it was see-through a moment before)
        let (on, now) = (self.on_shape(x, y), Instant::now());
        let mut changed = false;
        if self.drag == Hit::None && on != self.inside {
            self.inside = on;
            if !on {
                self.hover_to(Hit::None);
            }
            // (open, it closes by itself a moment after the pointer's gone off it — the Edge look too, at the user's word,
            // 14 Dec: "it doesn't close by itself"; a click elsewhere or Esc still closes it at once)
            self.close_at = if !on && self.open { Some(now + Duration::from_millis(900)) } else { None };
            changed = true;
        }
        if self.point.is_some() && self.drag == Hit::None && on {
            // (the tests' pointer resting on it: what it's over lit, as a move of the real one's says — WM_MOUSEMOVE)
            let h = self.hit(x, y);
            changed |= h != self.hover;
            self.hover_to(h);
        }
        // (open, a press anywhere off it closes it — watched, never taken: the press goes on to what's under it)
        if self.edge_on() && (self.open || self.ask) && !self.offscreen {
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RBUTTON};
            let down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 };
            let pressed = down && !self.was_down;
            self.was_down = down;
            if pressed && !on {
                self.outside();
                return true;
            }
        }
        changed
    }

    /// A press off the Edge look, or Esc: open, it closes; asking where to go, it stays where it is.
    fn outside(&mut self) {
        if self.ask {
            self.set_ask(false);
        } else if self.open && self.edge_on() {
            self.set_open(false);
        }
    }

    /// The Edge look asked where to go (Ctrl+Alt+I): a little open — a drop swelling out of its edge —, the two other
    /// edges' keys in it; off again as it was (Esc, the shortcut again, a press elsewhere) or on its way (go_to)
    fn set_ask(&mut self, on: bool) {
        if on == self.ask || on && !(self.edge_on() && self.shown) {
            return; // (away, never asked: its keys would be taken from every app for an ask no one sees)
        }
        self.ask = on;
        let still = !crate::cursor::motion();
        if on {
            self.open = false;
            self.close_at = None;
            self.panel.go(0., 0.1, 0., EASE);
        }
        match (on, still) {
            (_, true) => self.ks.go(if on { ASK } else { 0. }, 400., 0.9, 0.),
            (true, _) => self.ks.go(ASK, 22., 0.62, 0.),
            (false, _) => self.ks.go(0., 30., 0.72, 0.05),
        }
        let (d, wait) = if still { (0.12, 0.) } else { (0.14, 0.06) };
        self.pill.go(if on { 0. } else { 1. }, d, if on { 0. } else { wait }, EASE);
        self.askf.go(if on { 1. } else { 0. }, d, if on { wait } else { 0. }, EASE);
        self.sheen = Some(Instant::now());
    }

    /// A key while it asks: to the top, the left or the right edge of the screen it's on, the middle of it — drained into
    /// its edge, then poured onto the new one; its own edge's key, or Esc: where it is
    fn key(&mut self, k: &str) {
        if k == "esc" && self.moving {
            return self.end_move(); // (being moved: it ends where it was)
        }
        if k == "esc" {
            return self.outside();
        }
        let Some(to) = (match k {
            "w" => Some(Side::Top),
            "a" => Some(Side::Left),
            "d" => Some(Side::Right),
            _ => None,
        }) else { return };
        if !self.ask || to == self.side() {
            return;
        }
        self.set_ask(false);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let mon = match self.spot {
                Some((_, _, m)) => MonitorFromRect(&RECT { left: m[0], top: m[1], right: m[2], bottom: m[3] }, MONITOR_DEFAULTTONEAREST),
                None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
            };
            let _ = GetMonitorInfoW(mon, &mut mi);
        }
        let (w, m) = (mi.rcWork, mi.rcMonitor);
        let (along, from) = if to == Side::Top { ((w.left + w.right) / 2, w.left) } else { ((w.top + w.bottom) / 2, w.top) };
        let spot = (to, along, [m.left, m.top, m.right, m.bottom]);
        if crate::cursor::motion() {
            self.pour.go(0., 24., 0.9, 0.08);
            self.going = Some((Instant::now(), spot, (along - from) as f64));
        } else {
            self.settle(Some(spot), Some((along - from) as f64));
        }
    }

    /// The plain keys it needs now, taken from Windows only while it needs them (keys): asking, the two other edges' and
    /// Esc; open, Esc
    fn want_keys(&self) -> u8 {
        if self.moving && self.blob.is_some() {
            8
        } else if !self.edge_on() {
            0
        } else if self.ask {
            let s = self.side();
            (if s != Side::Top { 1 } else { 0 }) | (if s != Side::Left { 2 } else { 0 }) | (if s != Side::Right { 4 } else { 0 }) | 8
        } else if self.open {
            8
        } else {
            0
        }
    }

    fn through(&mut self, on: bool) {
        if on == self.passing {
            return;
        }
        self.passing = on;
        unsafe {
            let (ex, t) = (GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE), WS_EX_TRANSPARENT.0 as isize);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex | t } else { ex & !t });
        }
    }

    fn hit(&self, x: f32, y: f32) -> Hit {
        if !self.on_shape(x, y) {
            return Hit::None;
        }
        let grow = |r: D2D_RECT_F| D2D_RECT_F { top: r.top - 4., bottom: r.bottom + 4., ..r };
        let ctl = [Hit::Like, Hit::Prev, Hit::Play, Hit::Next, Hit::Rep];
        if self.edge_on() {
            if self.ask {
                return Hit::Island; // (asking where to go: its keys answer)
            }
            if !self.open {
                return Hit::Pill;
            }
            if self.panel.get() < 0.5 {
                return Hit::Island;
            }
            let (x0, y0) = self.ebox();
            if let Some(i) = (0..5).find(|i| inside(&e_ctl(x0, y0, *i), x, y)) {
                return ctl[i];
            }
            return if inside(&e_art(x0, y0), x, y) {
                Hit::Art
            } else if inside(&grow(e_seek(x0, y0)), x, y) {
                Hit::Seek
            } else {
                Hit::Island
            };
        }
        let l = self.lay();
        if self.moving {
            return Hit::Drag; // (the drop: anywhere on it carries it)
        }
        if !self.open {
            return Hit::Pill;
        }
        if self.panel.get() < 0.5 {
            return Hit::Island;
        }
        let name_w = self.name_w();
        for (i, h) in ctl.iter().enumerate() {
            if inside(&l.ctl(i), x, y) {
                return *h;
            }
        }
        if inside(&l.art2(), x, y) {
            Hit::Art
        } else if inside(&grow(l.seek()), x, y) {
            Hit::Seek
        } else if inside(&grow(l.vol(name_w)), x, y) {
            Hit::Vol
        } else if inside(&l.name(name_w), x, y) {
            Hit::Name
        } else {
            Hit::Island
        }
    }

    fn name_w(&self) -> f32 {
        64.
    }

    fn cmd(&self, c: &str, v: Option<f64>) {
        (self.back)(c, v);
    }

    // pressed and held (anywhere on it but a slider, or Done while it's being moved): Settings › Hold to move's seconds on
    // (1 to 10; 1 till picked), unmoved, it's being moved (WM_TIMER 3) — a long press, as on a phone
    fn hold_start(&mut self, x: f32, y: f32) {
        self.held_at = Some((x, y));
        unsafe { SetTimer(Some(self.hwnd), 3, HOLD.load(Relaxed).clamp(1, 10) * 1000, None) };
    }
    fn hold_end(&mut self) {
        if self.held_at.take().is_some() {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), 3);
            }
        }
    }

    // a control pressed (and let go on it)
    fn press(&mut self, h: Hit) {
        match h {
            Hit::Pill => self.set_open(true),
            Hit::Art => self.set_open(false),
            Hit::Play => {
                let on = !self.playing();
                self.hold_play = Some((on, Instant::now() + Duration::from_millis(1500)));
                self.cmd("toggle", None);
            }
            Hit::Prev => self.cmd("prev", None),
            Hit::Next => {
                if self.song.as_ref().is_some_and(|s| s.next) {
                    self.cmd("next", None)
                }
            }
            Hit::Rep => self.cmd("repeat", None),
            Hit::Like => {
                let on = !self.liked();
                self.hold_like = Some((on, Instant::now() + Duration::from_millis(1000)));
                self.cmd("like", None);
            }
            Hit::Name => self.cmd("open", None),
            Hit::Done => self.cmd("move-done", None),
            _ => {}
        }
    }

    // the pointer onto another control, or off them all: the one it left fades as the new one comes (.2 s each, CSS's ease)
    fn hover_to(&mut self, hit: Hit) {
        if hit != self.hover {
            self.hov_out = (self.hover, Tw::new(self.hov.get()));
            self.hov_out.1.go(0., 0.2, 0., EASE);
            self.hover = hit;
            self.hov.jump(0.);
            self.hov.go(1., 0.2, 0., EASE);
        }
    }

    fn slider(&self, h: Hit, x: f32) -> f32 {
        let l = self.lay();
        let r = if self.edge_on() {
            let (x0, y0) = self.ebox();
            e_seek(x0, y0)
        } else if h == Hit::Seek {
            l.seek()
        } else {
            l.vol(self.name_w())
        };
        ((x - r.left) / (r.right - r.left).max(1.)).clamp(0., 1.)
    }

    fn animating(&self) -> bool {
        let tw = [&self.vis, &self.scl, &self.w, &self.h, &self.r, &self.pill, &self.panel, &self.vert, &self.hov, &self.prs, &self.hov_out.1, &self.hot[0], &self.hot[1], &self.hot[2], &self.askf];
        tw.iter().any(|t| t.busy())
            || self.ks.busy()
            || self.pin.busy()
            || self.turning()
            || self.pour.busy()
            || self.swap.is_some()
            || self.going.is_some()
            || self.liquid()
            || self.mv.is_some()
            || self.blob.is_some()
            || (self.vis.to > 0. && self.ground.scene.is_some() && !(self.ground.stop && super::scene::stopped())) // (Island background's Background: it moves)
            || (self.vis.to > 0. && (self.playing() || self.lv.iter().any(|v| *v > 0.01) || (self.long && !self.open && !self.edge_on()) || (self.open && self.edge_on() && self.e_name_w > E_NAME) || (!self.open && self.edge_on() && NAME_GLIDES.with(|g| g.get())) || self.close_at.is_some() || self.drag != Hit::None))
    }

    // ---- drawing: the whole window, then onto the screen ----
    fn paint(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.blob_step(dt);
        self.scene_take();
        self.video_take();
        for (k, on) in [(0, self.hover == Hit::Seek || self.drag == Hit::Seek), (1, self.hover == Hit::Vol || self.drag == Hit::Vol), (2, self.hover == Hit::Name)] {
            let to = if on { 1. } else { 0. };
            if self.hot[k].to != to {
                self.hot[k].go(to, 0.2, 0., EASE);
            }
        }
        // the beat, eased: up fast, down slow (as the CSS frames did, at 60 a second)
        let k60 = |f: f32| 1. - (1. - f).powf(dt * 60.);
        let playing = self.playing();
        let bars = self.song.as_ref().map(|s| s.bars).unwrap_or_default();
        for i in 0..7 {
            let v = if playing { bars[i] } else { 0. };
            self.lv[i] += (v - self.lv[i]) * k60(if v > self.lv[i] { 0.55 } else { 0.12 });
        }
        if self.turn.is_some() && !self.turning() {
            self.turn = None;
        }
        if let Some(c) = self.close_at {
            if now >= c {
                self.close_at = None;
                self.set_open(false);
            }
        }
        if self.going.is_some_and(|g| g.0.elapsed().as_secs_f32() > 0.26) {
            let (_, spot, said) = self.going.take().unwrap();
            self.settle(Some(spot), Some(said)); // (drained: poured onto its new edge)
        }
        let want = self.want_keys();
        if want != self.keys_on {
            self.keys_on = want;
            keys(want);
        }
        let t = self.time();
        self.t_now = t;
        let swapped = self.swap.as_ref().is_some_and(|w| {
            let e = w.0.elapsed().as_secs_f32();
            e > 2. || e > 0.3 && (self.art_url.is_empty() || !self.art.is_empty() && self.art_in.elapsed().as_secs_f32() > 0.25)
        });
        if swapped {
            self.swap = None;
        }
        // only where the island is, and where it was (its glow and shadow round it): cleared, drawn, sent to the screen
        let now_r = if self.edge_on() {
            // (the Edge look: its tab, its flares along the edge and the glow round them, 16 at its widest; its drop, on its
            // way or taken in, all the window: blob_step)
            let (t, m) = (self.tab(), 1.5 * FLARE + 18.);
            rect(t.x - m, t.y - m, t.w + 2. * m, t.h + 2. * m)
        } else {
            let (l, m) = (self.lay(), 26.);
            rect(l.x0 - m, 0., l.w + 2. * m, l.y0 + l.h + m)
        };
        let s = self.scale;
        let (pw, ph) = self.px();
        let px = RECT { left: ((now_r.left * s).floor() as i32).max(0), top: ((now_r.top * s).floor() as i32).max(0), right: ((now_r.right * s).ceil() as i32).min(pw), bottom: ((now_r.bottom * s).ceil() as i32).min(ph) };
        let dirty = if self.full { RECT { left: 0, top: 0, right: pw, bottom: ph } } else { union(&px, &self.dirty) };
        self.dirty = px;
        self.full = false;
        unsafe {
            let rt = &self.rt;
            WORDS.with(|w| w.set(0));
            rt.BeginDraw();
            rt.SetTransform(&Matrix3x2::identity());
            let d = rect(dirty.left as f32 / s, dirty.top as f32 / s, (dirty.right - dirty.left) as f32 / s, (dirty.bottom - dirty.top) as f32 / s);
            rt.PushAxisAlignedClip(&d, D2D1_ANTIALIAS_MODE_ALIASED);
            rt.Clear(Some(&rgba(0., 0., 0., 0.)));
            let vis = self.vis.get();
            if vis > 0.003 {
                self.draw(vis, t);
            }
            rt.PopAxisAlignedClip();
            let _ = rt.EndDraw(None, None);
        }
        self.present(&dirty);
        if let Some((dir, i, n, t0)) = self.strip.take() {
            // (and when each was drawn, from the ask, and its work in ms: times.txt beside them — the tests' measure of motion)
            // (and where the island was on the screen, its left, top, right and bottom in px — once a test's drag has put it on one)
            // (then the pointer carrying it, the drawn shape's middle on the screen, its size along and across (units),
            // the words drawn, its phase — 0 none, 1 a drop, 2 carried, 3 flying, 4 spreading —, its window's place)
            let s = self.scale;
            let (bx, (cx, cy), (dw, dh), ph) = if let Some((b, c, (w, h))) = self.drop_now() {
                let (ex, ey) = reach(w, h, b.ang);
                ((c.0 - ex, c.1 - ey, 2. * ex, 2. * ey), c, (w, h), if b.fly.is_some() { 3 } else if self.mv.is_some() { 2 } else { 1 })
            } else if self.edge_on() {
                let t = self.tab();
                ((t.x, t.y, t.w, t.h), (t.x + t.w / 2., t.y + t.h / 2.), (t.w, t.h), if self.spreading() { 4 } else { 0 })
            } else {
                let l = self.lay();
                ((l.x0, l.y0, l.w, l.h), (l.x0 + l.w / 2., l.y0 + l.h / 2.), (l.w, l.h), if self.spreading() { 4 } else { 0 })
            };
            let (x, y) = (self.pos.0 as f32 + bx.0 * s, self.pos.1 as f32 + bx.1 * s);
            let p = self.mv.map_or((-99999., -99999.), |m| m.ptr);
            let line = format!(
                "{i} {:.2} {:.2} {x:.0} {y:.0} {:.0} {:.0} {:.1} {:.1} {:.1} {:.1} {dw:.2} {dh:.2} {} {ph} {} {}\n",
                now.saturating_duration_since(t0).as_secs_f64() * 1000.,
                now.elapsed().as_secs_f64() * 1000.,
                x + bx.2 * s,
                y + bx.3 * s,
                p.0,
                p.1,
                self.pos.0 as f32 + cx * s,
                self.pos.1 as f32 + cy * s,
                WORDS.with(|w| w.get()),
                self.pos.0,
                self.pos.1
            );
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dir}/times.txt")).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
            let _ = self.shot(&format!("{dir}/strip-{i:02}.png"));
            if i + 1 < n {
                self.strip = Some((dir, i + 1, n, t0));
            }
        }
    }

    unsafe fn draw(&self, vis: f32, t: f64) {
        if let Some(d) = self.drop_now() {
            return self.draw_drop(d, vis);
        }
        if self.edge_on() {
            return self.draw_edge(vis, t);
        }
        let (rt, br) = (&self.rt, &self.br);
        let l = self.lay();
        let s = self.song.clone().unwrap_or_default();
        let a = s.a.unwrap_or([1., 0.29, 0.11]);
        let rad = self.pill_r(&l);
        // the whole island scaled about its middle as it comes and goes (.8 → 1)
        let sc = self.scl.get();
        let (cx, cy) = (l.x0 + l.w / 2., l.y0 + l.h / 2.);
        let base = mx(sc, sc, cx - cx * sc, cy - cy * sc);
        rt.SetTransform(&base);
        // its shadow (0 4px 12px, 45% black), then the glow (the mood's colour, swelling with the bass)
        let ring = |inflate: f32, up: f32, dy: f32, c: D2D1_COLOR_F| {
            br.SetColor(&c);
            rt.FillRoundedRectangle(&rr(l.x0 - inflate, l.y0 + dy - up, l.w + 2. * inflate, l.h + up + inflate, rad + inflate), br);
        };
        for i in (1..=6).rev() {
            let f = i as f32 / 6.;
            ring(f * 9., f * 9., 4., rgba(0., 0., 0., 0.075 * (1. - f).powf(1.3) * vis));
        }
        if s.glow && !self.moving {
            let kick = (self.lv[0] * 0.6 + self.lv[1] * 0.4).min(1.);
            let (reach, alpha) = (7. + kick * 9., 0.28 + kick * 0.47);
            for i in (1..=8).rev() {
                let f = i as f32 / 8.;
                ring(f * reach, f * reach.min(TOP), 0., rgba(a[0], a[1], a[2], alpha * 0.16 * (1. - f).powf(1.6) * vis));
            }
        }
        // the island, and everything in it clipped to it: to its rounded shape (a layer) while it changes size or fades,
        // else to its box alone, which costs next to nothing (everything in it keeps clear of its corners at rest)
        self.ground((l.x0, l.y0, l.w, l.h), vis, &|b| rt.FillRoundedRectangle(&rr(l.x0, l.y0, l.w, l.h, rad), b));
        let layered = vis < 0.999 || sc < 0.999 || self.w.busy() || self.h.busy() || self.r.busy() || self.turning() || self.pin.busy();
        let mut p = None;
        if layered {
            let (Ok(clip), Ok(layer)) = (self.d2d.CreateRoundedRectangleGeometry(&rr(l.x0, l.y0, l.w, l.h, rad)), rt.CreateLayer(None)) else { return };
            let lp = D2D1_LAYER_PARAMETERS {
                contentBounds: rect(l.x0, l.y0, l.w, l.h),
                geometricMask: std::mem::ManuallyDrop::new(clip.cast().ok()),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: vis,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            rt.PushLayer(&lp, &layer);
            p = Some(lp);
        } else {
            rt.PushAxisAlignedClip(&rect(l.x0, l.y0, l.w, l.h), D2D1_ANTIALIAS_MODE_ALIASED);
        }
        // (turning, at the user's "smooth and not glitchy": never an empty bubble. The cover rides the shape's top
        // corner the whole way — its place both across and stood up, the drop's middle between —; what's across, laid out
        // from that corner, fades as the shape draws in, and what's down fades in as it flows out: never a jump)
        let kv = self.vert.get();
        let (ho, vo) = (1. - smooth(0., 0.4, kv), smooth(0.4, 1., kv));
        let art = |o: f32| {
            let m = l.w.min(l.h);
            self.cover(rect(l.x0 + (m - 22.) / 2. + 1. - kv, l.y0 + (m - 22.) / 2., 22., 22.), 6., 0.16, o);
        };
        {
            // (let go, the drop spreading into its shape: its cover, round in its middle, gives way to what's in it — its
            // words only once its shape is within a tenth of its size, never cut by it. The cover glides to its own place
            // as the shape flows out — from the drop's middle to the shape's top corner, round to its own corners —, there
            // before the words come: the two one as they cross, never a jump; the drop's light going with it)
            let wk = if self.spreading() {
                let wk = self.blob.map_or(1., |b| b.words);
                let k = [l.w / self.w.to, self.w.to / l.w, l.h / self.h.to, self.h.to / l.h].into_iter().fold(1f32, f32::min);
                let (q, mm) = (smooth(0.3, 0.9, k), l.w.min(l.h));
                let m = mm - 10.;
                let (x, y) = (cx - m / 2., cy - m / 2.);
                let (tx, ty) = (l.x0 + (mm - 22.) / 2. + 1. - kv, l.y0 + (mm - 22.) / 2.);
                let (x, y, z) = (x + (tx - x) * q, y + (ty - y) * q, m + (22. - m) * q);
                if wk < 0.997 && m > 4. && !self.art.is_empty() {
                    self.cover(rect(x, y, z, z), z / 2. + (6. - z / 2.) * q, 0.16, vis); // (whole: in its place under its own as it comes)
                }
                if let Some(t) = self.blob.and_then(|b| b.spread) {
                    self.shine(x + z / 2., y + z / 2., z / 2. + 5., (1. - smooth(0., 0.15, t.elapsed().as_secs_f32())) * vis);
                }
                wk
            } else {
                1.
            };
            let pill = self.pill.get() * wk;
            if pill > 0.003 && kv == 0. && !self.turning() {
                self.draw_pill(&l, &s, pill, true);
            } else if pill > 0.003 {
                art(pill);
                if ho > 0.003 {
                    self.draw_pill(&Lay { x0: l.x0, y0: l.y0, w: self.compact_w, h: 36. }, &s, pill * ho, false);
                }
                if vo > 0.003 {
                    self.draw_vpill(l.x0, l.y0, &s, pill * vo);
                }
            }
            let panel = self.panel.get();
            if panel > 0.003 {
                self.draw_panel(&l, &s, a, panel, t);
            }
        }
        match p.as_mut() {
            Some(lp) => {
                rt.PopLayer();
                std::mem::ManuallyDrop::drop(&mut lp.geometricMask);
            }
            None => rt.PopAxisAlignedClip(),
        }
        rt.SetTransform(&Matrix3x2::identity());
    }

    unsafe fn fill(&self, r: D2D1_ROUNDED_RECT, c: [f32; 3], a: f32) {
        self.br.SetColor(&rgba(c[0], c[1], c[2], a));
        self.rt.FillRoundedRectangle(&r, &self.br);
    }

    /// Words: at rest, on the screen's own pixels (their place rounded to one), each line snapped to a row — crisp; while
    /// the island grows, shrinks or scales, where they fall, unsnapped — they glide with it, never stepping a row at a
    /// time (the shimmer small words had as the island moved)
    unsafe fn words_at(&self, l: &IDWriteTextLayout, x: f32, y: f32, c: [f32; 3], a: f32) {
        self.br.SetColor(&rgba(c[0], c[1], c[2], a));
        let mut m = Matrix3x2::identity();
        self.rt.GetTransform(&mut m);
        let still = m.M11 == 1. && m.M22 == 1. && m.M12 == 0. && m.M21 == 0. && !self.animating_shape();
        let (x, y, how) = if still {
            let s = self.scale;
            let snap = |v: f32, t: f32| ((v + t) * s).round() / s - t;
            (snap(x, m.M31), snap(y, m.M32), D2D1_DRAW_TEXT_OPTIONS_NONE)
        } else {
            (x, y, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP)
        };
        if a > 0.003 {
            WORDS.with(|w| w.set(w.get() + 1));
        }
        self.rt.DrawTextLayout(Vector2 { X: x, Y: y }, l, &self.br, how);
    }

    /// The island's shape on its way somewhere (its size, corners, its coming and going, the Edge look opening).
    fn animating_shape(&self) -> bool {
        [&self.vis, &self.scl, &self.w, &self.h, &self.r, &self.pill, &self.panel].iter().any(|t| t.busy()) || self.ks.busy() || self.turning() || self.pin.busy() || self.blob.is_some() || self.freeze.is_some_and(|f| f > 0. && f < 1.)
    }

    // the cover, cut to a square (as "cover" does), its corners rounded, a hairline round it
    unsafe fn cover(&self, r: D2D_RECT_F, rad: f32, line: f32, o: f32) {
        self.cover_in(r, rad, line, o, &self.art, true);
    }

    // (... of a given picture: the Edge look's open player, a new song's over the last one's, Island cover's way too —
    // it was a rounded square till the new one was in, then round)
    unsafe fn cover_in(&self, r: D2D_RECT_F, rad: f32, line: f32, o: f32, art: &[(ID2D1Bitmap, ID2D1BitmapBrush)], base: bool) {
        if self.ground.cover == 0 {
            return self.cover_of(r, rad, line, o, art, base);
        }
        // (Island cover: round — and Spinning, turning as the song plays, a turn each 8 seconds, a record's dark middle)
        let (w, cx, cy) = (r.right - r.left, (r.left + r.right) / 2., (r.top + r.bottom) / 2.);
        let mut cur = Matrix3x2::identity();
        self.rt.GetTransform(&mut cur);
        if self.ground.cover == 2 {
            self.rt.SetTransform(&(looks::rot((self.t_now * 45. % 360.) as f32, cx, cy) * cur));
        }
        self.cover_of(r, w / 2., line, o, art, base);
        self.rt.SetTransform(&cur);
        if self.ground.cover == 2 && w > 14. {
            self.br.SetColor(&rgba(0.05, 0.05, 0.06, o));
            self.rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: w * 0.09, radiusY: w * 0.09 }, &self.br);
        }
    }

    // (a given picture — the last song's, fading out under the new one —; `base`: the dark square under it too). Drawn
    // from the smallest of its halves still as big as it's shown, on the screen's pixels: never more than twice its size
    // sampled (a 300 px cover sampled into 20 sparkled, and shimmered as the island moved)
    unsafe fn cover_of(&self, r: D2D_RECT_F, rad: f32, line: f32, o: f32, art: &[(ID2D1Bitmap, ID2D1BitmapBrush)], base: bool) {
        let rrect = D2D1_ROUNDED_RECT { rect: r, radiusX: rad, radiusY: rad };
        if base {
            self.fill(rrect, [0.11, 0.11, 0.118], o);
        }
        let mut m = Matrix3x2::identity();
        self.rt.GetTransform(&mut m);
        let want = (r.right - r.left) * self.scale * m.M11.hypot(m.M12);
        let pick = art.iter().rev().find(|(b, _)| {
            let p = b.GetPixelSize();
            p.width.min(p.height) as f32 >= want
        });
        if let Some((b, bb)) = pick.or(art.first()) {
            let sz = b.GetSize();
            let side = sz.width.min(sz.height).max(1.);
            let k = (r.right - r.left) / side;
            let (ox, oy) = ((sz.width - side) / 2., (sz.height - side) / 2.);
            bb.SetTransform(&mx(k, k, r.left - ox * k, r.top - oy * k));
            bb.SetOpacity(o);
            self.rt.FillRoundedRectangle(&rrect, bb);
        }
        self.br.SetColor(&rgba(1., 1., 1., line * o));
        let inset = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 }, radiusX: rad - 0.5, radiusY: rad - 0.5 };
        self.rt.DrawRoundedRectangle(&inset, &self.br, 1., None);
    }

    unsafe fn bars(&self, x: f32, cy: f32, w: f32, gap: f32, h: f32, a: [f32; 3], o: f32) {
        self.beat_of(&[0, 1, 2, 3, 4, 5, 6], x, cy, w, gap, h, a, o);
    }

    // (Island beat: bars, one wave, columns of dots or none — of these bands, one beside another; both looks' own)
    #[allow(clippy::too_many_arguments)]
    unsafe fn beat_of(&self, bands: &[usize], x: f32, cy: f32, w: f32, gap: f32, h: f32, a: [f32; 3], o: f32) {
        match self.ground.beat {
            3 => {}
            1 => self.wave(x, cy, bands.len() as f32 * (w + gap) - gap, h, a, o),
            2 => {
                // (five dots a band, as far apart down as across — they were squeezed down, nearly touching —, lit from
                // the middle out as far as its bar would reach: each dot coming up and going as smoothly as a bar grows,
                // never on or off at a step — they jumped, or stood all lit; "fix the dots", the user, 22 Dec —; an unlit
                // one smaller and faint)
                let p = w + gap;
                for (i, &b) in bands.iter().enumerate() {
                    let reach = 2.5 * (0.15 + 0.85 * self.lv[b]);
                    for k in -2i32..=2 {
                        let lit = (reach + 0.5 - k.abs() as f32).clamp(0., 1.);
                        let r = w * 0.55 * (0.75 + 0.25 * lit);
                        let c = Vector2 { X: x + i as f32 * p + w / 2., Y: cy + k as f32 * p };
                        self.br.SetColor(&rgba(a[0], a[1], a[2], o * (0.22 + 0.78 * lit)));
                        self.rt.FillEllipse(&D2D1_ELLIPSE { point: c, radiusX: r, radiusY: r }, &self.br);
                    }
                }
            }
            _ => {
                for (i, &b) in bands.iter().enumerate() {
                    let bh = h * (0.15 + 0.85 * self.lv[b]);
                    self.fill(rr(x + i as f32 * (w + gap), cy - bh / 2., w, bh, w / 2.), a, o);
                }
            }
        }
    }

    unsafe fn draw_pill(&self, l: &Lay, s: &Song, o: f32, art: bool) {
        let a = s.a.unwrap_or([1., 0.29, 0.11]);
        if art {
            self.cover(l.art1(), 6., 0.16, o);
        }
        self.pill_words(l, o, self.long);
        self.bars(l.x0 + l.w - 15. - 29.5, l.y0 + 18., 2.5, 2., 16., a, o);
    }

    // the floating island stood up by a side: its cover at the top, upright; the song and its artist turned to read
    // down it (the pill's own words, the same way, its tops toward the screen's middle on the left); the beat at its foot,
    // seven bars across, one under another
    // (its cover, at (x0 + 7, y0 + 7), drawn by the caller: it stays through the turn)
    unsafe fn draw_vpill(&self, x0: f32, y0: f32, s: &Song, o: f32) {
        let a = s.a.unwrap_or([1., 0.29, 0.11]);
        let len = self.compact_w.min(VMAX);
        let cx = x0 + 18.;
        let (m, b) = self.quarter(x0, y0, len, self.vside > 0);
        self.rt.SetTransform(&m);
        // (on the right side read up it, its tops toward the middle too: its start by the cover, at the top, all the same)
        self.pill_words(&Lay { x0: if self.vside > 0 { 14.5 } else { 0. }, y0: 0., w: len, h: 36. }, o, self.long || self.compact_w > len);
        // (its beat, the pill's own a quarter turned: Island beat's way)
        let by = y0 + len - 15. - 29.5 / 2.;
        self.rt.SetTransform(&(looks::rot(90., cx, by) * b));
        self.bars(cx - 29.5 / 2., by, 2.5, 2., 16., a, o);
        self.rt.SetTransform(&b);
    }

    // a quarter turn, at (x0, y0), of what's laid out across `len` long and 36 high: read down it (the left side's), or
    // up it from its foot (the right's); and the transform it's on now, to go back to
    unsafe fn quarter(&self, x0: f32, y0: f32, len: f32, up: bool) -> (Matrix3x2, Matrix3x2) {
        let mut b = Matrix3x2::identity();
        self.rt.GetTransform(&mut b);
        let (r11, r12, r21, r22, r31, r32) = if up { (0., -1., 1., 0., x0, y0 + len) } else { (0., 1., -1., 0., x0 + 36., y0) };
        let m = Matrix3x2 {
            M11: r11 * b.M11 + r12 * b.M21,
            M12: r11 * b.M12 + r12 * b.M22,
            M21: r21 * b.M11 + r22 * b.M21,
            M22: r21 * b.M12 + r22 * b.M22,
            M31: r31 * b.M11 + r32 * b.M21 + b.M31,
            M32: r31 * b.M12 + r32 * b.M22 + b.M32,
        };
        (m, b)
    }

    unsafe fn pill_words(&self, l: &Lay, o: f32, long: bool) {
        // the song's name (never its artist: "why is it showing the singer name", the user, 15 Dec); too long, scrolling
        // (36 px a second), faded at the edges
        let (x, right) = (l.x0 + 40., l.x0 + l.w - 15. - 29.5 - 10.);
        if right > x {
            self.rt.PushAxisAlignedClip(&rect(x, l.y0, right - x, 36.), D2D1_ANTIALIAS_MODE_ALIASED);
            let tw = self.l_title.as_ref().map_or(0., |v| v.1);
            let one = tw;
            let shift = if long { (self.tick0.elapsed().as_secs_f32() * 36.) % (one + 36.) } else { 0. };
            for k in 0..if long { 2 } else { 1 } {
                let bx = x - shift + k as f32 * (one + 36.);
                if let Some((t, _)) = &self.l_title {
                    self.words_at(t, bx, l.y0 + 9., [1., 1., 1.], o);
                }
            }
            self.rt.PopAxisAlignedClip();
            if let (true, Some((fl, fr))) = (long, &self.fades) {
                // (the edges faded into the black: 8 px at the start, 14 at the end, as the CSS mask)
                for (g, from, to) in [(fl, x, x + 8.), (fr, right, right - 14.)] {
                    g.SetStartPoint(Vector2 { X: from, Y: 0. });
                    g.SetEndPoint(Vector2 { X: to, Y: 0. });
                    g.SetOpacity(o);
                    self.rt.FillRectangle(&rect(from.min(to), l.y0, (to - from).abs(), 36.), g);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn icon(&self, g: &ID2D1PathGeometry, cx: f32, cy: f32, size: f32, c: [f32; 3], o: f32, stroke: bool, fill: bool) {
        let k = size / 24.;
        let m = mx(k, k, cx - size / 2., cy - size / 2.);
        let mut cur = Matrix3x2::identity();
        self.rt.GetTransform(&mut cur);
        self.rt.SetTransform(&(m * cur));
        self.br.SetColor(&rgba(c[0], c[1], c[2], o));
        if fill {
            self.rt.FillGeometry(g, &self.br, None);
        }
        if stroke {
            self.rt.DrawGeometry(g, &self.br, 1.8, &self.round);
        }
        self.rt.SetTransform(&cur);
    }

    unsafe fn track(&self, r: D2D_RECT_F, p: f32, hot: f32, o: f32) {
        let th = 5. + 2. * hot;
        let cy = (r.top + r.bottom) / 2.;
        let w = r.right - r.left;
        self.fill(rr(r.left, cy - th / 2., w, th, 3.), [1., 1., 1.], 0.22 * o);
        if p > 0. {
            self.fill(rr(r.left, cy - th / 2., (w * p).max(th.min(w * p * 4.)), th, 3.), [1., 1., 1.], o);
        }
    }

    unsafe fn draw_panel(&self, l: &Lay, s: &Song, a: [f32; 3], o: f32, t: f64) {
        self.cover(l.art2(), 12., 0.14, o);
        if let Some(n) = &self.l_name {
            self.words_at(n, l.x0 + 88., l.y0 + 26., [1., 1., 1.], o);
        }
        if let Some(n) = &self.l_sub {
            self.words_at(n, l.x0 + 88., l.y0 + 46., DIM, o);
        }
        self.bars(l.x0 + l.w - 22. - 36., l.y0 + 45., 3., 2.5, 22., a, o);
        // the timeline
        let sk = l.seek();
        let p = if self.drag == Hit::Seek { self.drag_v as f64 } else if s.dur > 0. { t / s.dur } else { 0. };
        let shown = if self.drag == Hit::Seek { p * s.dur } else { t };
        self.track(sk, p as f32, self.hot[0].get(), o);
        let small = |txt: &str, x: f32, right: bool| {
            if let Some((tl, tw)) = self.label(txt, 11., DWRITE_FONT_WEIGHT_NORMAL) {
                self.words_at(&tl, if right { x - tw } else { x }, l.y0 + 83., DIM, o);
            }
        };
        small(&fmt(shown), l.x0 + 22., false);
        small(&format!("-{}", fmt(s.dur - shown)), l.x0 + l.w - 22., true);
        self.controls(|i| l.ctl(i), s, a, o);
        // the volume, and NetherFlow (opens the app)
        let nw = self.name_w();
        let vr = l.vol(nw);
        self.icon(&self.ic.low, l.x0 + 22. + 8., vr.top + 7., 16., DIM, o, false, true);
        self.track(vr, (self.vol() / 2.) as f32, self.hot[1].get(), o);
        self.icon(&self.ic.high, vr.right + 9. + 8., vr.top + 7., 16., DIM, o, false, true);
        if let Some((tl, _)) = self.label("NetherFlow", 11., DWRITE_FONT_WEIGHT_SEMI_BOLD) {
            let nr = l.name(nw);
            let k = self.hot[2].get();
            let c = DIM.map(|d| d + (1. - d) * k);
            self.words_at(&tl, nr.left + 6., nr.top + 2., c, o);
        }
    }

    // like, previous, play, next, repeat: in these places
    unsafe fn controls(&self, at: impl Fn(usize) -> D2D_RECT_F, s: &Song, a: [f32; 3], o: f32) {
        let press = self.prs.get();
        let liked = self.liked();
        let items: [(Hit, &ID2D1PathGeometry, f32, bool); 5] =
            [(Hit::Like, &self.ic.like, 18., true), (Hit::Prev, &self.ic.prev, 22., false), (Hit::Play, &self.ic.play, 30., false), (Hit::Next, &self.ic.next, 22., false), (Hit::Rep, &self.ic.rep, 18., true)];
        for (i, (h, g, size, small_icon)) in items.iter().enumerate() {
            let r = at(i);
            let (cx, cy) = ((r.left + r.right) / 2., (r.top + r.bottom) / 2.);
            let disabled = *h == Hit::Next && !s.next;
            let mut cur = Matrix3x2::identity();
            self.rt.GetTransform(&mut cur);
            if self.press == *h && self.hover == *h || self.press == Hit::None && self.prs_out == *h {
                let k = 1. - 0.12 * press;
                self.rt.SetTransform(&(mx(k, k, cx - cx * k, cy - cy * k) * cur));
            }
            let lit = if self.hover == *h { self.hov.get() } else if self.hov_out.0 == *h { self.hov_out.1.get() } else { 0. };
            if lit > 0. && !disabled {
                self.br.SetColor(&rgba(1., 1., 1., 0.1 * lit * o));
                self.rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: 19., radiusY: 19. }, &self.br);
            }
            let on = match h {
                Hit::Like => liked,
                Hit::Rep => s.repeat != "off",
                _ => true,
            };
            let op = o * if disabled { 0.3 } else if *small_icon && !on { 0.55 } else { 1. };
            let c = if *small_icon && on { a } else { [1., 1., 1.] };
            if *h == Hit::Play && self.playing() {
                // pause: two rounded bars (the CSS's rects, 30 px)
                let k = 30. / 24.;
                let (x0, y0) = (cx - 15., cy - 15.);
                for bx in [6., 14.] {
                    let r = rr(x0 + bx * k, y0 + 4.5 * k, 4. * k, 15. * k, 1.3 * k);
                    self.fill(r, [1., 1., 1.], op);
                }
            } else {
                self.icon(g, cx, cy, *size, c, op, *small_icon, !*small_icon || (*h == Hit::Like && on));
            }
            if *h == Hit::Rep && s.repeat == "one" {
                if let Some((tl, _)) = self.label("1", 8., DWRITE_FONT_WEIGHT_BOLD) {
                    self.words_at(&tl, r.right - 6. - 5., r.top + 4., a, op);
                }
            }
            self.rt.SetTransform(&cur);
        }
    }

    // ---- the Edge look ----
    // a tab's shape: closed (its black), or its free outline alone (the glow's)
    unsafe fn tab_path(&self, t: &Tab, closed: bool) -> Option<ID2D1PathGeometry> {
        let (start, segs) = t.outline();
        let v = |p: [f32; 2]| Vector2 { X: p[0], Y: p[1] };
        let g = self.d2d.CreatePathGeometry().ok()?;
        let k = g.Open().ok()?;
        k.BeginFigure(v(start), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
        for sg in &segs {
            match sg {
                Seg::Line(p) => k.AddLine(v(*p)),
                Seg::Cubic(c1, c2, p) => k.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(*c1), point2: v(*c2), point3: v(*p) }),
            }
        }
        k.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        k.Close().ok()?;
        Some(g)
    }

    unsafe fn draw_edge(&self, vis: f32, t: f64) {
        let (rt, br) = (&self.rt, &self.br);
        let s = self.song.clone().unwrap_or_default();
        let a = s.a.unwrap_or([1., 0.29, 0.11]);
        let tab = self.tab();
        // (too small to draw yet — poured on, its first frames —: the drop alone; never a frame with nothing on it)
        if tab.w < 1. || tab.h < 1. {
            self.water(&tab, vis);
            return;
        }
        let path = |closed: bool| self.tab_path(&tab, closed);
        let Some(black) = path(true) else {
            self.water(&tab, vis);
            return;
        };
        // the glow: along its free outline only (never along the edge), the mood's colour swelling with the bass
        if s.glow {
            if let Some(line) = path(false) {
                let kick = (self.lv[0] * 0.6 + self.lv[1] * 0.4).min(1.);
                let (reach, alpha) = (7. + kick * 9., 0.28 + kick * 0.47);
                for i in (1..=8).rev() {
                    let f = i as f32 / 8.;
                    br.SetColor(&rgba(a[0], a[1], a[2], alpha * 0.16 * (1. - f).powf(1.6) * vis));
                    rt.DrawGeometry(&line, br, 2. * f * reach, None); // (flat ends: it stops at the flares' tips, not on along the edge)
                }
            }
        }
        self.ground((tab.x, tab.y, tab.w, tab.h), vis, &|b| rt.FillGeometry(&black, b, None));
        self.water(&tab, vis);
        // light sliding over it as it moves (opened, closed, asked, a new song, poured on): a soft highlight on its free
        // rim, the mood's colour in its white, travelling from one end to the other, brightest midway, and a breath of it
        // inside — as on a drop of water
        let e = since(self.sheen);
        if e < 1.1 && crate::cursor::motion() {
            let f = e / 1.1;
            let pos = -0.15 + 1.3 * bez(EASE, f);
            let glow = (f * std::f32::consts::PI).sin() * vis;
            let (hx, hy) = match tab.side {
                Side::Top => (tab.x + tab.w * pos, tab.y + tab.h),
                Side::Left => (tab.x + tab.w, tab.y + tab.h * pos),
                Side::Right => (tab.x, tab.y + tab.h * pos),
            };
            let reach = 0.4 * tab.w.max(tab.h);
            let c = a.map(|v| 1. - 0.4 * (1. - v));
            let stops = [D2D1_GRADIENT_STOP { position: 0., color: rgba(c[0], c[1], c[2], 0.6 * glow) }, D2D1_GRADIENT_STOP { position: 1., color: rgba(c[0], c[1], c[2], 0.) }];
            if let Ok(sc) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { X: hx, Y: hy }, gradientOriginOffset: Vector2 { X: 0., Y: 0. }, radiusX: reach, radiusY: reach };
                if let (Ok(gb), Some(rim)) = (rt.CreateRadialGradientBrush(&props, None, &sc), path(false)) {
                    rt.DrawGeometry(&rim, &gb, 1.6, None);
                    gb.SetOpacity(0.16);
                    rt.FillGeometry(&black, &gb, None);
                }
            }
        }
        // what's in it, kept to its box: closed, a small cover and the beat (going as it opens); open, the player (coming
        // after the shape starts, from a little smaller)
        rt.PushAxisAlignedClip(&rect(tab.x, tab.y, tab.w, tab.h), D2D1_ANTIALIAS_MODE_ALIASED);
        let (shut, open) = match self.freeze {
            Some(f) => (1. - smooth(0., 0.3, f), smooth(0.6, 1., f)), // (as it goes in time: the shape ~95% open as what's in it is half in)
            None => (self.pill.get(), self.panel.get()),
        };
        if shut > 0.003 {
            let (x0, y0) = (tab.x, tab.y);
            if tab.side == Side::Top {
                self.cover(rect(x0 + 7., y0 + 5., 20., 20.), 5., 0.16, shut * vis);
                self.beat5(x0 + tab.w - 9. - 20.5, y0 + 15., 14., a, shut * vis);
            } else {
                self.cover(rect(x0 + 5., y0 + 7., 20., 20.), 5., 0.16, shut * vis);
                self.beat5(x0 + 15. - 10.25, y0 + tab.h - 9. - 7., 14., a, shut * vis);
            }
            // (the song's name beside the cover — the drop let go and poured on, only once the tab is nearly whole)
            let wk = if self.spreading() {
                self.blob.map_or(1., |b| b.words)
            } else {
                1.
            };
            self.edge_name(&tab, shut * vis * wk, t);
        }
        let ask = self.askf.get();
        if ask > 0.003 {
            // (asking where to go: the two other edges' keys, in the middle of it)
            let s = self.side();
            let opts: Vec<(&str, &str)> = [("W", "top", Side::Top), ("A", "left", Side::Left), ("D", "right", Side::Right)].into_iter().filter(|o| o.2 != s).map(|o| (o.0, o.1)).collect();
            let (cx, cy) = (tab.x + tab.w / 2., tab.y + tab.h / 2. + if s == Side::Top { 2. } else { 0. });
            let mut parts = vec![];
            for (i, (key, word)) in opts.iter().enumerate() {
                if i > 0 {
                    parts.push((self.label(" | ", 13., DWRITE_FONT_WEIGHT_NORMAL), DIM));
                }
                parts.push((self.label(key, 13., DWRITE_FONT_WEIGHT_BOLD), a));
                parts.push((self.label(&format!(" {word}"), 13., DWRITE_FONT_WEIGHT_SEMI_BOLD), [1., 1., 1.]));
            }
            let total: f32 = parts.iter().map(|p| p.0.as_ref().map_or(0., |l| l.1)).sum();
            if let Some((tl, tw)) = self.label("Move to", 11., DWRITE_FONT_WEIGHT_SEMI_BOLD) {
                self.words_at(&tl, cx - tw / 2., cy - 19., DIM, ask * vis);
            }
            let mut x = cx - total / 2.;
            for (l, c) in parts {
                if let Some((tl, tw)) = l {
                    self.words_at(&tl, x, cy - 2., c, ask * vis);
                    x += tw;
                }
            }
        }
        if open > 0.003 {
            let (x0, y0) = self.ebox();
            let k = 0.92 + 0.08 * open;
            let (cx, cy) = match tab.side {
                Side::Top => (x0 + E_OPEN.0 / 2., y0),
                Side::Left => (x0, y0 + E_OPEN.1 / 2.),
                Side::Right => (x0 + E_OPEN.0, y0 + E_OPEN.1 / 2.),
            };
            rt.SetTransform(&mx(k, k, cx - cx * k, cy - cy * k));
            self.edge_panel(x0, y0, &s, a, open * vis, t);
            rt.SetTransform(&Matrix3x2::identity());
        }
        rt.PopAxisAlignedClip();
    }

    // the closed tab's song name, beside its cover (the user's "it only shows the music cover image but no name"): along
    // the top edge in a line; on a side edge down the strip, turned to read from the cover on. One that fits sits there; a
    // longer one rests 1.5 s, glides to its end, rests, glides back, its ends fading into the black as it runs past them.
    // A new song's name comes in as the last one's goes (.3 s). It goes with the cover, 8 px after it on its middle line,
    // whatever the tab does — swells under the pointer, pours onto a new edge, wobbles, opens: how far it glides is the
    // tab's own at rest, so it never slides along as the tab grows or shrinks (14 Dec: "the name is not moving with the
    // music cover", "when it changes it's position the name glitches"). At rest on the screen's pixels — crisp —; on the
    // move, by fractions of one (name_pic: "the music name feels glitchy")
    unsafe fn edge_name(&self, tab: &Tab, o: f32, now: f64) {
        NAME_GLIDES.with(|g| g.set(false));
        thread_local! {
            // (the name shown, the one before it, since when, and since when that one glided: it goes on gliding as it
            // fades, never back to its start)
            // (... and the time beside each, the last shown: the one going fades with its own, never the new song's 0:00)
            static SHOWN: RefCell<(String, String, Instant, Instant)> = RefCell::new((String::new(), String::new(), Instant::now(), Instant::now()));
            static TIMES: RefCell<(String, String)> = RefCell::new((String::new(), String::new()));
        }
        let title = self.song.as_ref().map_or("", |s| s.title.as_str());
        let (name, was, at, was_at) = SHOWN.with(|c| {
            let mut c = c.borrow_mut();
            if c.0 != title {
                c.1 = std::mem::replace(&mut c.0, title.to_string());
                c.3 = std::mem::replace(&mut c.2, Instant::now());
                TIMES.with(|t| {
                    let mut t = t.borrow_mut();
                    t.1 = std::mem::take(&mut t.0);
                });
            }
            (c.0.clone(), c.1.clone(), c.2, c.3)
        });
        let top = tab.side == Side::Top;
        // (its room: after the cover, before the beat; across, the cover's middle line)
        let room_of = |t: &Tab| if top { (t.x + 35., t.x + t.w - 37.5) } else { (t.y + 35., t.y + t.h - 31.) };
        let mid = |t: &Tab| if top { t.y + 15. } else { t.x + 15. };
        let (from, to) = room_of(tab);
        let room = to - from;
        if room < 12. || o <= 0.003 {
            return;
        }
        // (the tab at rest: where the name sits on the screen's pixels, and how far a long one glides)
        let rest = self.tab_at(0., 0., 1., 0.);
        let (rest_from, rest_to) = room_of(&rest);
        let s = self.scale;
        let fix = |v: f32| (v * s).round() / s - v; // (from there onto the screen's pixels)
        let rt = &self.rt;
        rt.PushAxisAlignedClip(&if top { rect(from, tab.y, room, tab.h) } else { rect(tab.x, from, tab.w, room) }, D2D1_ANTIALIAS_MODE_ALIASED);
        let e = at.elapsed().as_secs_f32();
        let f = bez(EASE, (e / 0.3).min(1.));
        let mut ends = [0f32; 2];
        for (n, k, t) in [(was.as_str(), 1. - f, was_at.elapsed().as_secs_f32()), (name.as_str(), f, e)] {
            let Some((pic, w, lh, pad, pw, ph)) = (k > 0.003 && !n.is_empty()).then(|| self.name_pic(n)).flatten() else { continue };
            let over = (((w - (rest_to - rest_from)) * s).ceil() / s).max(0.); // (its far end on a pixel too)
            let shift = glide(over, t);
            // (a short name — "like HER", the user, 15 Dec: half its room or less, room beside it for its song's whole
            // length —: how far into the song, ticking, in grey after a bar; on a side read down from the name, as it is)
            let time = if n == name {
                let dur = self.song.as_ref().map_or(0., |s| s.dur);
                let fits = |txt: &str| self.label_of(txt, 12., DWRITE_FONT_WEIGHT_NORMAL, true).is_some_and(|l| w + l.1 <= rest_to - rest_from);
                let txt = if dur > 0. && w <= (rest_to - rest_from) / 2. && fits(&format!(" | {}", fmt(dur))) { format!(" | {}", fmt(now.min(dur))) } else { String::new() };
                TIMES.with(|c| c.borrow_mut().0 = txt.clone());
                txt
            } else {
                TIMES.with(|c| c.borrow().1.clone())
            };
            let tl = (!time.is_empty()).then(|| self.label_of(&time, 12., DWRITE_FONT_WEIGHT_NORMAL, true)).flatten();
            if n == name {
                let tw = tl.as_ref().map_or(0., |l| l.1); // (the time's too: faded at the room's end as the name is)
                ends = [(shift / 8.).min(1.), ((w + tw - room - shift) / 8.).clamp(0., 1.)];
                NAME_GLIDES.with(|g| g.set(over > 0.));
            }
            let along = from + fix(rest_from) - shift - pad;
            if o * k > 0.003 {
                WORDS.with(|w| w.set(w.get() + 1));
            }
            if top {
                let y = mid(tab) - lh / 2. + fix(mid(&rest) - lh / 2.);
                rt.DrawBitmap(&pic, Some(&rect(along, y - pad, pw, ph)), o * k, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                if let Some((tl, _)) = &tl {
                    self.words_at(tl, along + pad + w, y, DIM, o * k);
                }
            } else {
                // (turned a quarter, reading from the cover on: its line across the cover's middle)
                let x = mid(tab) + lh / 2. + fix(mid(&rest) + lh / 2.);
                rt.SetTransform(&Matrix3x2 { M11: 0., M12: 1., M21: -1., M22: 0., M31: x, M32: 0. });
                rt.DrawBitmap(&pic, Some(&rect(along, -pad, pw, ph)), o * k, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                if let Some((tl, _)) = &tl {
                    self.words_at(tl, ((along + pad + w) * s).round() / s, 0., DIM, o * k); // (turned too, its start on a pixel)
                }
                rt.SetTransform(&Matrix3x2::identity());
            }
        }
        rt.PopAxisAlignedClip();
        if let Some((fl, fr)) = &self.fades {
            for ((g, a, b), k) in [(fl, from, from + 8.), (fr, to, to - 8.)].into_iter().zip(ends) {
                if k <= 0.003 {
                    continue;
                }
                let (p, q) = if top { (Vector2 { X: a, Y: 0. }, Vector2 { X: b, Y: 0. }) } else { (Vector2 { X: 0., Y: a }, Vector2 { X: 0., Y: b }) };
                g.SetStartPoint(p);
                g.SetEndPoint(q);
                g.SetOpacity(o * k);
                rt.FillRectangle(&if top { rect(a.min(b), tab.y, 8., tab.h) } else { rect(tab.x, a.min(b), tab.w, 8.) }, g);
            }
        }
    }

    // the Edge look's beat: five bars (the bass, the low mids, the mids, the presence, the air), in the mood's colour —
    // or Island beat's wave, dots or none, as the floating one's (it drew bars whatever was picked)
    unsafe fn beat5(&self, x: f32, cy: f32, h: f32, a: [f32; 3], o: f32) {
        self.beat_of(&[0, 1, 3, 4, 6], x, cy, 2.5, 2., h, a, o);
    }

    unsafe fn edge_panel(&self, x0: f32, y0: f32, s: &Song, a: [f32; 3], o: f32, t: f64) {
        // a new song: its cover over the last one's as it comes, its words as the last one's go (.3 s)
        let f = self.swap.as_ref().map_or(1., |w| bez(EASE, (w.0.elapsed().as_secs_f32() / 0.3).min(1.)));
        match &self.swap {
            Some((_, on, os, oa)) => {
                self.cover_in(e_art(x0, y0), 10., 0.14, o, oa, true);
                let came = (self.art_in.elapsed().as_secs_f32() / 0.25).min(1.);
                self.cover_in(e_art(x0, y0), 10., 0.14, o * came, &self.art, false);
                for (l, y, c) in [(on, 17., [1., 1., 1.]), (os, 38., DIM)] {
                    if let Some(l) = l.as_ref().filter(|_| f < 1.) {
                        self.words_at(l, x0 + 84., y0 + y, c, o * (1. - f));
                    }
                }
            }
            None => self.cover(e_art(x0, y0), 10., 0.14, o),
        }
        // the song's name: too long, scrolling (36 px a second), faded at the edges, as the pill's
        if let Some(n) = &self.e_name {
            let (x, y) = (x0 + 84., y0 + 13.);
            if self.e_name_w > E_NAME {
                self.rt.PushAxisAlignedClip(&rect(x, y, E_NAME, 24.), D2D1_ANTIALIAS_MODE_ALIASED);
                let shift = (self.tick0.elapsed().as_secs_f32() * 36.) % (self.e_name_w + 36.);
                for k in 0..2 {
                    self.words_at(n, x - shift + k as f32 * (self.e_name_w + 36.), y0 + 17., [1., 1., 1.], o * f);
                }
                self.rt.PopAxisAlignedClip();
                if let Some((fl, fr)) = &self.fades {
                    for (g, from, to) in [(fl, x, x + 8.), (fr, x + E_NAME, x + E_NAME - 14.)] {
                        g.SetStartPoint(Vector2 { X: from, Y: 0. });
                        g.SetEndPoint(Vector2 { X: to, Y: 0. });
                        g.SetOpacity(o);
                        self.rt.FillRectangle(&rect(from.min(to), y, (to - from).abs(), 24.), g);
                    }
                }
            } else {
                self.words_at(n, x, y0 + 17., [1., 1., 1.], o * f);
            }
        }
        if let Some(n) = &self.e_sub {
            self.words_at(n, x0 + 84., y0 + 38., DIM, o * f);
        }
        if let Some((_, now, at, was)) = &self.e_line {
            // (the next line in as the last one goes, .25 s: never a snap)
            let f = bez(EASE, (at.elapsed().as_secs_f32() / 0.25).min(1.));
            for (n, k) in [(was.as_ref().filter(|_| f < 1.), 1. - f), (now.as_ref(), f)] {
                if let Some(n) = n {
                    self.words_at(n, x0 + 84., y0 + 57., [1., 1., 1.], 0.42 * o * k);
                }
            }
        }
        self.beat5(x0 + E_OPEN.0 - 18. - 20.5, y0 + 25., 14., a, o);
        let sk = e_seek(x0, y0);
        let p = if self.drag == Hit::Seek { self.drag_v as f64 } else if s.dur > 0. { t / s.dur } else { 0. };
        let shown = if self.drag == Hit::Seek { p * s.dur } else { t };
        self.track(D2D_RECT_F { top: sk.top + 1., bottom: sk.bottom - 1., ..sk }, p as f32, self.hot[0].get() * 0.5, o);
        let small = |txt: &str, x: f32, right: bool| {
            if let Some((tl, tw)) = self.label_of(txt, 11., DWRITE_FONT_WEIGHT_NORMAL, true) {
                self.words_at(&tl, if right { x - tw } else { x }, sk.top - 0.5, DIM, o);
            }
        };
        small(&fmt(shown), x0 + 18., false);
        small(&format!("-{}", fmt(s.dur - shown)), x0 + E_OPEN.0 - 18., true);
        self.controls(|i| e_ctl(x0, y0, i), s, a, o);
    }

    // the drop picked up (pick_up): a rounded shape — round at rest, drawn out along its way —, its corners half its
    // narrower side, its shadow under it, the song's cover round in it (nothing playing: plain); never any words
    // let go and flown here, the drop met by its edge as water meets water — from the pour's first frame (the tab still
    // nothing), as the flight's last frame left it: the drop (drawn out or squashed as it was, turned its way), the tab (a
    // hair inside its own outline, drawn as ever) and the neck between them one shape, a smooth union of their distances
    // drawn a pixel at a time (its edge smoothed by the distance); the drop's shadow, cover and light going with it as it's
    // taken in. And after it the ripple: two swells running out both ways along the tab's free side from where it met it,
    // smaller as they go, gone at its ends
    unsafe fn water(&self, tab: &Tab, vis: f32) {
        let (rt, br, sc) = (&self.rt, &self.br, self.scale);
        let drop = self.blob.filter(|b| b.spread.is_some()).map(|b| {
            let k = 1. - smooth(0., 1., self.pour.get());
            let a = b.st.0.clamp(-0.15, 0.4); // (as blob_shape draws it as it flies)
            (b.ang, k, ((b.c.0 - self.pos.0 as f32) / sc, (b.c.1 - self.pos.1 as f32) / sc), (DROP * k * (1. + a), DROP * k / (1. + a)))
        });
        let drop = drop.filter(|d| d.3 .0.min(d.3 .1) > 0.6);
        let (ts, u0) = self.ripple.map_or((f32::MAX, 0.), |(t, u)| (since(Some(t)), u));
        let amp = if crate::cursor::motion() && ts < 1. { 5. * (-ts / 0.3).exp() * (1. - (-ts / 0.04).exp()) } else { 0. };
        if drop.is_none() && amp < 0.05 {
            return;
        }
        let (ang, k, (cx, cy), (w, h)) = drop.unwrap_or((0., 0., (0., 0.), (0., 0.)));
        let (sn, cs) = ang.sin_cos();
        let turn = Matrix3x2 { M11: cs, M12: sn, M21: -sn, M22: cs, M31: cx - cx * cs + cy * sn, M32: cy - cx * sn - cy * cs };
        if drop.is_some() {
            rt.SetTransform(&turn);
            for i in (1..=6).rev() {
                let (f, inf) = (i as f32 / 6., i as f32 / 6. * 9.);
                br.SetColor(&rgba(0., 0., 0., 0.075 * (1. - f).powf(1.3) * vis * k));
                rt.FillRoundedRectangle(&rr(cx - w / 2. - inf, cy - h / 2. - inf + 4. * cs, w + 2. * inf, h + 2. * inf, w.min(h) / 2. + inf), br);
            }
            rt.SetTransform(&Matrix3x2::identity());
        }
        // (the tab as distances see it — u along its edge from its middle, v out from its edge —, run on past its edge out
        // of sight; its corners as its outline's)
        let (len, dep) = if tab.side == Side::Top { (tab.w, tab.h) } else { (tab.h, tab.w) };
        let a = len / 2.;
        let rc = tab.r.min(a).min(dep - tab.fl.min(dep * 0.45).max(0.)).max(0.);
        let uv = |x: f32, y: f32| match tab.side {
            Side::Top => (x - tab.x - tab.w / 2., y - tab.y),
            Side::Left => (y - tab.y - tab.h / 2., x - tab.x),
            Side::Right => (y - tab.y - tab.h / 2., tab.x + tab.w - x),
        };
        let run = 220. * ts.min(1.);
        let g = |x: f32| (-(x / 14.) * (x / 14.)).exp();
        let (hw, hh) = (w / 2., h / 2.);
        const K: f32 = 14.; // (how near the drop and the tab reach for each other: the neck)
        let field = |x: f32, y: f32| {
            let (u, v) = uv(x, y);
            let (qx, qy) = (u.abs() - (a - rc), (v - (dep - 40.) / 2.).abs() - ((dep + 40.) / 2. - rc));
            let mut d2 = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - rc + 0.6;
            if amp >= 0.05 {
                d2 -= amp * (g(u - u0 - run) + g(u - u0 + run)) * ((a - u.abs()) / 20.).clamp(0., 1.);
            }
            if drop.is_none() {
                return d2;
            }
            let (dx, dy) = (x - cx, y - cy);
            let (px, py) = ((dx * cs + dy * sn).abs(), (dy * cs - dx * sn).abs());
            let m = hw.min(hh);
            let (qx, qy) = (px - (hw - m), py - (hh - m));
            let d1 = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - m;
            let n = (K - (d1 - d2).abs()).max(0.) / K;
            d1.min(d2) - n * n * K / 4.
        };
        // (worked out only round the drop and its neck, and along the free side while the ripple runs)
        let mut bb = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut add = |q: [f32; 4]| bb = [bb[0].min(q[0]), bb[1].min(q[1]), bb[2].max(q[2]), bb[3].max(q[3])];
        if drop.is_some() {
            let e = hw.max(hh) + K + 2.;
            add([cx - e, cy - e, cx + e, cy + e]);
        }
        if amp >= 0.05 {
            add(match tab.side {
                Side::Top => [tab.x, tab.y + dep - 3., tab.x + tab.w, tab.y + dep + 7.],
                Side::Left => [tab.x + dep - 3., tab.y, tab.x + dep + 7., tab.y + tab.h],
                Side::Right => [tab.x + tab.w - dep - 7., tab.y, tab.x + tab.w - dep + 3., tab.y + tab.h],
            });
        }
        let (dw, dh) = self.dims();
        let (x0, y0) = ((bb[0] * sc).floor().max(0.) as i32, (bb[1] * sc).floor().max(0.) as i32);
        let (x1, y1) = ((bb[2] * sc).ceil().min(dw * sc) as i32, (bb[3] * sc).ceil().min(dh * sc) as i32);
        let (pw, ph) = (x1 - x0, y1 - y0);
        if pw > 0 && ph > 0 {
            let g = self.ground_rgb(); // (in its ground's colour — black, the island's own —, premultiplied)
            let mut px = vec![0u8; (pw * ph * 4) as usize];
            for j in 0..ph {
                let y = (y0 + j) as f32 / sc + 0.5 / sc;
                for i in 0..pw {
                    let x = (x0 + i) as f32 / sc + 0.5 / sc;
                    let a = ((0.5 - field(x, y) * sc).clamp(0., 1.) * vis * 255.).round();
                    let o = ((j * pw + i) * 4) as usize;
                    px[o..o + 4].copy_from_slice(&[(g[2] * a).round() as u8, (g[1] * a).round() as u8, (g[0] * a).round() as u8, a as u8]);
                }
            }
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96. * sc,
                dpiY: 96. * sc,
            };
            if let Ok(pic) = rt.CreateBitmap(D2D_SIZE_U { width: pw as u32, height: ph as u32 }, Some(px.as_ptr() as *const _), (pw * 4) as u32, &props) {
                let at = rect(x0 as f32 / sc, y0 as f32 / sc, pw as f32 / sc, ph as f32 / sc);
                rt.DrawBitmap(&pic, Some(&at), 1., D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
            }
        }
        if drop.is_some() {
            if self.song.is_some() && !self.art.is_empty() && w.min(h) > 12. {
                rt.SetTransform(&turn);
                let (cw, ch) = (w - 10., (h - 10.).min(w - 10.));
                self.cover(rect(cx - cw / 2., cy - ch / 2., cw, ch), cw.min(ch) / 2., 0.16, k * vis);
                rt.SetTransform(&Matrix3x2::identity());
            }
            self.shine(cx, cy, w.min(h) / 2., k * vis);
        }
    }

    // the light on a drop of water — a bubble's: a soft white spot up and to the left of its middle, as from a window,
    // tilted with its curve (on whatever it's drawn with: turned about its own middle, then as all else is)
    unsafe fn shine(&self, cx: f32, cy: f32, r: f32, o: f32) {
        if r < 4. || o < 0.01 {
            return;
        }
        let (rt, br) = (&self.rt, &self.br);
        let (x, y) = (cx - 0.36 * r, cy - 0.42 * r);
        let (sn, cs) = (-0.6f32).sin_cos();
        let mut m = Matrix3x2::identity();
        rt.GetTransform(&mut m);
        let q = [cs, sn, -sn, cs, x - x * cs + y * sn, y - x * sn - y * cs];
        rt.SetTransform(&Matrix3x2 {
            M11: q[0] * m.M11 + q[1] * m.M21,
            M12: q[0] * m.M12 + q[1] * m.M22,
            M21: q[2] * m.M11 + q[3] * m.M21,
            M22: q[2] * m.M12 + q[3] * m.M22,
            M31: q[4] * m.M11 + q[5] * m.M21 + m.M31,
            M32: q[4] * m.M12 + q[5] * m.M22 + m.M32,
        });
        for i in 0..4 {
            let f = 1. - i as f32 * 0.22;
            br.SetColor(&rgba(1., 1., 1., 0.05 * o));
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: 0.34 * r * f, radiusY: 0.2 * r * f }, br);
        }
        rt.SetTransform(&m);
    }

    unsafe fn draw_drop(&self, (b, (cx, cy), (w, h)): (Blob, (f32, f32), (f32, f32)), vis: f32) {
        let (rt, br) = (&self.rt, &self.br);
        let (sn, cs) = b.ang.sin_cos();
        rt.SetTransform(&Matrix3x2 { M11: cs, M12: sn, M21: -sn, M22: cs, M31: cx - cx * cs + cy * sn, M32: cy - cx * sn - cy * cs });
        let shape = |inflate: f32, dy: f32| rr(cx - w / 2. - inflate, cy - h / 2. - inflate + dy, w + 2. * inflate, h + 2. * inflate, w.min(h) / 2. + inflate);
        for i in (1..=6).rev() {
            let f = i as f32 / 6.;
            br.SetColor(&rgba(0., 0., 0., 0.075 * (1. - f).powf(1.3) * vis));
            rt.FillRoundedRectangle(&shape(f * 9., 4. * cs), br);
        }
        self.ground((cx - w / 2., cy - h / 2., w, h), vis, &|b| rt.FillRoundedRectangle(&shape(0., 0.), b));
        if self.song.is_some() && !self.art.is_empty() {
            let (cw, ch) = (w - 10., h - 10.);
            let ch = ch.min(cw); // (taller than wide — gathering from an upright one —: round in its middle, never stretched down it)
            let o = smooth(0., 0.1, b.t0.elapsed().as_secs_f32()) * vis;
            self.cover(rect(cx - cw / 2., cy - ch / 2., cw, ch), cw.min(ch) / 2., 0.16, o);
        }
        rt.SetTransform(&Matrix3x2::identity());
        self.shine(cx, cy, w.min(h) / 2., smooth(0.5 * PULL, PULL, b.t0.elapsed().as_secs_f32()) * vis);
    }

    // onto the screen: only the part that changed (`dirty`, in the screen's pixels) — and, moved or resized, its new place
    // and size in the same step as the picture drawn for them (moved first, the window showed its last picture at its new
    // place a moment: the tab from its old edge, its name the old way round, on the new one — "the name glitches"). Else
    // its place left as it is: never taken back from the system's own dragging, mid-drag
    fn present(&mut self, dirty: &RECT) {
        if self.offscreen {
            return; // (a test run's island: drawn for its pictures, never put on a screen)
        }
        unsafe {
            let (cx, cy) = self.px();
            let size = SIZE { cx, cy };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let (pos, src) = (POINT { x: self.pos.0, y: self.pos.1 }, POINT { x: 0, y: 0 });
            let info = UPDATELAYEREDWINDOWINFO {
                cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: HDC::default(),
                // (its place and size with every picture, moved or not: Windows took a picture sent without them as
                // nothing — the island stayed see-through on the user's screen, 14 Dec — and a move goes with its picture)
                pptDst: &pos,
                psize: &size,
                hdcSrc: self.dc,
                pptSrc: &src,
                crKey: COLORREF(0),
                pblend: &blend,
                dwFlags: ULW_ALPHA,
                prcDirty: dirty,
            };
            let _ = UpdateLayeredWindowIndirect(self.hwnd, &info);
        }
    }

    // ---- its place ----
    fn place(&mut self) {
        let (ww, wh) = self.px();
        if (ww, wh) != self.surf && !self.dc.is_invalid() {
            let _ = self.resurface(); // (the Edge look on a side stands up: its own size)
        }
        if self.offscreen && !self.logical {
            self.pos = (-4000, -4000);
            unsafe {
                let _ = SetWindowPos(self.hwnd, None, self.pos.0, self.pos.1, ww, wh, SWP_NOACTIVATE | SWP_NOZORDER);
            }
            self.full = true;
            return;
        }
        unsafe {
            if self.edge_on() {
                // (the Edge look: flush with its edge of its screen's work area — a taskbar on that side never covered —,
                // where it was put along it, kept whole and off the corners)
                let (mon, side, along) = match self.spot {
                    Some((sd, al, m)) => (MonitorFromRect(&RECT { left: m[0], top: m[1], right: m[2], bottom: m[3] }, MONITOR_DEFAULTTONEAREST), sd, Some(al)),
                    None => (MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), Side::Top, None),
                };
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(mon, &mut mi);
                let wa = mi.rcWork;
                let (half, gap) = self.edge_room();
                let mid = if side == Side::Top { (wa.left + wa.right) / 2 } else { (wa.top + wa.bottom) / 2 };
                let al = along.unwrap_or(mid);
                self.pos = match side {
                    Side::Top => (shape::keep(al, wa.left, wa.right, half.0, gap) - ww / 2, wa.top),
                    Side::Left => (wa.left, shape::keep(al, wa.top, wa.bottom, half.1, gap) - wh / 2),
                    Side::Right => (wa.right - ww, shape::keep(al, wa.top, wa.bottom, half.1, gap) - wh / 2),
                };
                self.put_on_top();
                return;
            }
            let at = if self.edge { self.mover_at } else { self.saved }; // (the Edge look being moved: the mover where it was)
            let mon = match at {
                Some((x, y)) => MonitorFromPoint(POINT { x: x + ww / 2, y: y + wh / 2 }, MONITOR_DEFAULTTONEAREST),
                None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
            };
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let b = mi.rcMonitor;
            self.pos = match at {
                // (kept on its screen: the window may hang a little off its sides, the open island never)
                Some((x, y)) => {
                    let side = ((W - 380.) / 2. * self.scale) as i32;
                    (x.clamp(b.left - side, (b.right - ww + side).max(b.left - side)), y.clamp(b.top, (b.bottom - wh).max(b.top)))
                }
                None => (b.left + (b.right - b.left - ww) / 2, b.top),
            };
            if self.edge || at.is_none() {
                self.set_side(0, self.vx);
            } else {
                self.by_side(&b);
                if self.von {
                    // (let go by a side within the line's 40 more, it still settles 12 in: its window moves, not it)
                    let raw = if self.vside < 0 { (b.left - self.pos.0) as f32 / self.scale + 12. } else { (b.right - self.pos.0) as f32 / self.scale - 48. };
                    self.pos.0 += stand_in(raw, self.scale).1;
                }
            }
        }
        self.put_on_top();
    }

    // its middle within 300 of a side of its screen (b): stood up along that side, 12 in from it — let go there, or
    // dragged there (mv_step: live, under the pointer till it's let go)
    fn by_side(&mut self, b: &RECT) {
        let s = self.scale;
        let side = side_of(self.cx(), b.left, b.right, s, if self.von { self.vside } else { 0 });
        let vx = if side < 0 { (b.left - self.pos.0) as f32 / s + 12. } else { (b.right - self.pos.0) as f32 / s - 48. };
        self.set_side(side, vx);
    }

    // where its side is judged from, on the screen: its window's middle
    fn cx(&self) -> i32 {
        self.pos.0 + (W / 2. * self.scale) as i32
    }

    // the floating island stood up by a side of its screen (-1 left, 1 right), its place in its window there; or not (0)
    // Never stood up now: across wherever it's let go, a side asked for taken as none ("i don't want the floating dynamic
    // island to be vertical", the user, 15 Dec)
    // ponytail: the upright island's own code (side_of, by_side, stand_in, draw_vpill, vert, pin) is unused since; take
    // it out when this file is next reworked
    fn set_side(&mut self, _side: i8, vx: f32) {
        let side: i8 = 0;
        if side != 0 {
            (self.vside, self.vx) = (side, vx.clamp(4., W - 40.));
        }
        if self.von != (side != 0) {
            self.von = side != 0;
            // (closed: turned as water — drawn in to a drop and flowed out the other way, turn_size; less motion asked
            // for, its size's own tween)
            let turn = !self.open && crate::cursor::motion();
            if turn {
                let (w, h) = self.size();
                self.turn = Some((Instant::now(), w, h));
            }
            self.resize();
            if turn {
                (self.w, self.h) = (Tw::new(self.w.to), Tw::new(self.h.to));
            }
        }
    }

    // its new place and size given with its next picture (present), all of it sent again; kept over everything else
    fn put_on_top(&mut self) {
        self.full = true;
        if self.offscreen {
            return;
        }
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    // picked up to be moved (a long press, Move it): the island, whatever its shape, gathers into a round drop about its
    // middle (blob_step) — its words and controls gone, never cut by the shape —; its window from now on the drop's own
    fn pick_up(&mut self) {
        if let Some(b) = self.blob.as_mut().filter(|b| b.spread.is_none()) {
            (b.fly, b.flown) = (None, 0.); // (taken again on its way: a drop still)
            return;
        }
        if self.offscreen && !self.logical {
            // (a test run's: its place a pretend one on the screen — the Edge look's as place has it, the floating one's the
            // main screen's top middle — never sent)
            self.logical = true;
            if self.edge {
                self.place();
            } else {
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                unsafe {
                    let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut mi);
                }
                let b = mi.rcMonitor;
                self.pos = (b.left + (b.right - b.left - self.px().0) / 2, b.top + (40. * self.scale) as i32);
            }
        }
        let s = self.scale;
        let (w, h) = if self.edge_on() {
            let t = self.tab();
            (t.w, t.h)
        } else {
            let l = self.lay();
            (l.w, l.h)
        };
        let (cx, cy) = self.centre();
        let c = (self.pos.0 as f32 + cx * s, self.pos.1 as f32 + cy * s);
        self.turn = None;
        self.blob = Some(Blob { t0: Instant::now(), from: (c.0, c.1, w.max(1.), h.max(1.)), c, v: (0., 0.), ang: 0., st: (0., 0.), fly: None, home: self.pos, spread: None, flown: 0., words: 0. });
        self.full = true;
    }

    // where the drop's middle goes for the pointer at p (px): there, kept DROP/2 + 12 in from its screen's sides, giving
    // those 12 like a rubber band
    fn aim(&self, p: (f32, f32)) -> (f32, f32) {
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: p.0 as i32, y: p.1 as i32 }, MONITOR_DEFAULTTONEAREST), &mut mi);
        }
        let (bd, r, g) = (mi.rcMonitor, DROP / 2. * self.scale, 12. * self.scale);
        let keep = |v: f32, lo: i32, hi: i32| hold_in(v, lo as f32 + r + g, hi as f32 - r - g, g);
        (keep(p.0, bd.left, bd.right), keep(p.1, bd.top, bd.bottom))
    }

    // taken to be carried (held long enough, or pressed on the drop) at (x, y) in its window: the pointer captured, and
    // from now on the drop's middle is the pointer's, its window moved by the island itself a frame at a time (blob_step)
    fn mv_begin(&mut self, x: f32, y: f32) {
        if self.mv.is_some() {
            return;
        }
        self.pick_up();
        let s = self.scale;
        let org = self.pos;
        let ptr = (org.0 as f32 + x * s, org.1 as f32 + y * s);
        let (a, c) = (self.aim(ptr), self.blob.map_or(ptr, |b| b.c));
        self.mv = Some(Mv { org, ptr, p0: ptr, far: 0., off: (c.0 - a.0, c.1 - a.1), t: Instant::now() });
        if self.offscreen {
            self.cmd(&format!("take {} {}", org.0, org.1), None); // (the tests: where their posted pointer is from)
        } else {
            unsafe { SetCapture(self.hwnd) }; // (a test run's never takes the pointer)
        }
    }

    // a frame of the drop: picked up, it gathers into a drop and glides under the pointer (PULL s, as a turn's pull);
    // carried, its middle is the pointer's, 1:1, kept whole on its screen (held 12 in, giving those 12 like a rubber band);
    // let go, it flies to where it lands on a spring (~.35 s) from its speed then, and spreads there (arrive). Drawn out
    // along its way by its speed (its window's own movement, smoothed ~50 ms); stopped, it swings back round, a hair
    // squashed, and wobbles still
    fn blob_step(&mut self, dt: f32) {
        let Some(mut b) = self.blob else { return };
        let (s, motion) = (self.scale, crate::cursor::motion());
        self.full = true;
        if let Some(t) = b.spread {
            self.pos = b.home;
            b.words = b.words.max(self.words_k()); // (its words, once come, stay: never gone again as it wobbles still)
            if self.edge && motion {
                // (on its way in still, as it flew — into its edge, sinking into it as it's taken in —, and wobbling back
                // round from where it met it, less and less: a bubble's)
                if let Some(to) = b.fly {
                    let (ex, ey) = match self.side() {
                        Side::Top => (0., -1.),
                        Side::Left => (-1., 0.),
                        Side::Right => (1., 0.),
                    };
                    let sink = smooth(0., 1., self.pour.get()) * DROP * 0.35 * s;
                    spring_step(&mut b.c.0, &mut b.v.0, to.0 + ex * sink, 17., 0.8, dt);
                    spring_step(&mut b.c.1, &mut b.v.1, to.1 + ey * sink, 17., 0.8, dt);
                }
                spring_step(&mut b.st.0, &mut b.st.1, 0., 22., 0.42, dt);
            }
            let done = if self.edge { !self.pour.busy() } else { !self.turning() };
            self.blob = if done || t.elapsed().as_secs_f32() > 1.5 { None } else { Some(b) };
            return;
        }
        let was = b.c;
        let e = b.t0.elapsed().as_secs_f32();
        // (never off its screen, whatever its shape now: its middle kept its reach in from each side)
        let whole = |b: &mut Blob| {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            unsafe {
                let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: b.c.0 as i32, y: b.c.1 as i32 }, MONITOR_DEFAULTTONEAREST), &mut mi);
            }
            let m = mi.rcMonitor;
            let (w, h) = blob_shape(e, (b.from.2, b.from.3), b.st.0);
            let (rx, ry) = reach(w, h, b.ang);
            for (c, v, lo, hi, r) in [(&mut b.c.0, &mut b.v.0, m.left, m.right, rx * s), (&mut b.c.1, &mut b.v.1, m.top, m.bottom, ry * s)] {
                let (lo, hi) = (lo as f32 + r, hi as f32 - r);
                if hi > lo && (*c < lo || *c > hi) {
                    *c = c.clamp(lo, hi);
                    *v = 0.;
                }
            }
        };
        if let Some(to) = b.fly {
            if motion {
                spring_step(&mut b.c.0, &mut b.v.0, to.0, 17., 0.8, dt);
                spring_step(&mut b.c.1, &mut b.v.1, to.1, 17., 0.8, dt);
                whole(&mut b);
            }
            // (there — or flown a second, held short of it whatever the reason: never a drop that stays one. The Edge
            // look met by its edge as it comes, a drop's half from where it lands, and poured on as it flies on in: never
            // slowed to a stop short of it first)
            b.flown += dt;
            let d = (b.c.0 - to.0).hypot(b.c.1 - to.1);
            let met = self.edge && motion && d < DROP / 2. * s;
            if !motion || d < 0.75 * s && b.v.0.hypot(b.v.1) < 60. * s || met || b.flown > 1. {
                if !met {
                    b.c = to;
                }
                self.arrive(&mut b);
                self.blob = Some(b);
                return;
            }
        } else {
            if let Some(m) = self.mv {
                // (where it was from the pointer as it was taken, gone in PULL s — the pointer followed 1:1 from the first
                // frame: never left behind it as it gathers)
                let aim = self.aim(m.ptr);
                let k = if motion { smooth(0., PULL, m.t.elapsed().as_secs_f32()) } else { 1. };
                b.c = (aim.0 + m.off.0 * (1. - k), aim.1 + m.off.1 * (1. - k));
            }
            let v = b.v;
            whole(&mut b);
            b.v = v; // (its speed measured from where it's drawn, next)
            if dt > 0. {
                let k = 1. - (-dt / 0.05).exp();
                b.v = (b.v.0 + ((b.c.0 - was.0) / dt - b.v.0) * k, b.v.1 + ((b.c.1 - was.1) / dt - b.v.1) * k);
            }
        }
        let sp = b.v.0.hypot(b.v.1) / s;
        if sp > 40. && e > PULL {
            b.ang = b.v.1.atan2(b.v.0); // (gathered: drawn out along its way — while it gathers, never turned)
        }
        if motion {
            let aim = if e > PULL { (sp * 0.00025).min(0.4) } else { 0. };
            spring_step(&mut b.st.0, &mut b.st.1, aim, 22., 0.42, dt);
        } else {
            b.st = (0., 0.);
        }
        let v = b.v;
        whole(&mut b); // (and as it's drawn now, turned and drawn out: whole on its screen)
        b.v = v;
        let (dw, dh) = self.dims();
        self.pos = ((b.c.0 - dw / 2. * s).round() as i32, (b.c.1 - dh / 2. * s).round() as i32);
        if self.px() != self.surf && !self.dc.is_invalid() {
            let _ = self.resurface();
        }
        self.blob = Some(b);
    }

    // the drop flown to where it lands: spread into its shape there — the Edge look poured onto its edge (welling out
    // of it a hair past, a wobble as it lands, light sliding over it), the floating one flowing out of the drop as a turn
    // does (turn_size); its words last
    fn arrive(&mut self, b: &mut Blob) {
        let now = Instant::now();
        b.spread = Some(now);
        let st = b.st;
        b.st = (0., 0.);
        self.pos = b.home;
        if self.px() != self.surf && !self.dc.is_invalid() {
            let _ = self.resurface();
        }
        if !crate::cursor::motion() {
            self.pour.jump(1.);
        } else if self.edge {
            self.pour.jump(0.);
            self.pour.go(1., 16., 0.72, 0.); // (as it pours on when it comes: a hair past)
            self.gulp = Some(now + Duration::from_millis(220));
            self.sheen = Some(now + Duration::from_millis(120));
            b.st = (st.0, st.1 - 3.5); // (drawn out as it flew still, and squashed along its way as it meets its edge)
            let ((dw, dh), sc) = (self.dims(), self.scale);
            let u0 = if self.side() == Side::Top { (b.c.0 - self.pos.0 as f32) / sc - dw / 2. } else { (b.c.1 - self.pos.1 as f32) / sc - dh / 2. };
            self.ripple = Some((now + Duration::from_millis(60), u0));
        } else {
            self.turn = Some((now.checked_sub(Duration::from_secs_f32(PULL)).unwrap_or(now), DROP, DROP));
        }
    }

    // its own drag let go: the Edge look onto the nearest edge under the drop's middle (drop_at), the floating one where
    // it was let go (land); pressed and let go without moving (under 4 px), it ends where it was
    fn mv_end(&mut self) {
        if self.mv.is_some() {
            self.blob_step(0.); // (the drop under the pointer as it is now, not at the last frame)
        }
        let Some(m) = self.mv.take() else { return };
        unsafe {
            let _ = ReleaseCapture();
        }
        if !self.moving {
            return;
        }
        let moved = m.far >= 4. * self.scale;
        if !self.edge {
            self.land(moved);
        } else if moved {
            let c = self.blob.map_or(m.ptr, |b| b.c);
            self.drop_at(c.0 as i32, c.1 as i32);
        } else {
            self.settle(self.spot, None);
        }
    }

    // the move ended without a drag (Esc, Done): where it was
    fn end_move(&mut self) {
        if self.mv.take().is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        if self.edge {
            self.settle(self.spot, None);
        } else {
            self.land(false);
        }
    }

    // the floating one let go (moved), or its move ended (not): across where the drop was let go — within 300 of the
    // left or right side, upright 12 in by it (place: by_side) —, or where it was; the drop flies there and spreads
    fn land(&mut self, moved: bool) {
        if std::mem::replace(&mut self.moving, false) {
            self.cmd("move-done", None);
        }
        let Some(mut b) = self.blob.filter(|b| b.fly.is_none() && b.spread.is_none()) else {
            self.resize();
            return;
        };
        let s = self.scale;
        self.open = false;
        if moved {
            self.saved = Some(((b.c.0 - W / 2. * s).round() as i32, (b.c.1 - (TOP + 18.) * s).round() as i32));
            self.place();
        } else {
            self.pos = b.home; // (where it was, as it was)
        }
        self.turn = None;
        self.resize();
        let (w, h, r, v) = (self.w.to, self.h.to, self.r.to, self.vert.to);
        (self.w, self.h, self.r, self.vert) = (Tw::new(w), Tw::new(h), Tw::new(r), Tw::new(v));
        self.pin.jump(self.pin.to);
        if moved {
            // (its middle where the drop was let go, up and down, kept on its screen as place keeps it)
            let l = self.lay();
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            unsafe {
                let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: b.c.0 as i32, y: b.c.1 as i32 }, MONITOR_DEFAULTTONEAREST), &mut mi);
            }
            let bd = mi.rcMonitor;
            let y = (b.c.1 - (l.y0 + l.h / 2.) * s).round() as i32;
            self.pos.1 = y.clamp(bd.top, (bd.bottom - self.px().1).max(bd.top));
            self.saved = Some(self.pos);
        }
        self.save();
        let l = self.lay();
        b.home = self.pos;
        b.fly = Some((self.pos.0 as f32 + (l.x0 + l.w / 2.) * s, self.pos.1 as f32 + (l.y0 + l.h / 2.) * s));
        self.blob = Some(b);
    }

    // island.json: the floating island's place, and the Edge look's (its edge, the place along it, its screen)
    fn save(&self) {
        let Some(f) = &self.file else { return };
        let mut v = json!({});
        if let Some((x, y)) = self.saved {
            v = json!({ "x": x, "y": y, "px": true });
        }
        if let Some((side, along, m)) = self.spot {
            v["side"] = side.name().into();
            v["along"] = along.into();
            v["screen"] = json!(m);
        }
        let _ = std::fs::write(f, v.to_string());
    }

    // how far the Edge look reaches from its middle along the top edge, and along a side (open or closed, with its
    // flares), and how far it's kept from the corners: in the screen's pixels
    fn edge_room(&self) -> ((i32, i32), i32) {
        let s = self.scale;
        ((((E_OPEN.0 / 2. + FLARE) * s).ceil() as i32, ((E_SHUT.0 / 2. + FLARE) * s).ceil() as i32), (24. * s).round() as i32)
    }

    // the Edge look let go at (x, y) on the screen: onto the nearest of the top, left and right edges of the screen
    // under it, where it was let go along that edge — poured on, a ~.3 s spring
    fn drop_at(&mut self, x: i32, y: i32) {
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut mi);
        }
        let (w, m) = (mi.rcWork, mi.rcMonitor);
        let (half, gap) = self.edge_room();
        let (side, along) = shape::snap([w.left, w.top, w.right, w.bottom], x, y, half, gap);
        self.settle(Some((side, along, [m.left, m.top, m.right, m.bottom])), Some((along - if side == Side::Top { w.left } else { w.top }) as f64));
    }

    // the Edge look put at spot (None: the top middle of the main screen) and poured on — being moved, that's its end;
    // said: its edge, and how far along it from the work area's start (the tests')
    fn settle(&mut self, spot: Option<(Side, i32, [i32; 4])>, said: Option<f64>) {
        self.spot = spot;
        let was = std::mem::replace(&mut self.moving, false);
        self.mover_at = None;
        self.open = false;
        self.ks.jump(0.);
        self.pill.jump(1.);
        self.panel.jump(0.);
        self.pour.jump(0.);
        if crate::cursor::motion() {
            // (poured on: welling up out of its edge a hair past, a wobble as it lands, light sliding over it)
            self.pour.go(1., 15., 0.62, 0.);
            self.gulp = Some(Instant::now() + Duration::from_millis(220));
            self.sheen = Some(Instant::now() + Duration::from_millis(120));
        } else {
            self.pour.jump(1.);
        }
        self.resize();
        self.place();
        if let Some(mut b) = self.blob.filter(|b| b.fly.is_none() && b.spread.is_none()) {
            // (being moved, the drop: flown onto it from where it is, then poured on — arrive)
            if self.mv.take().is_some() {
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            // (to the tab's middle, the drop whole on the screen: it pours in from there)
            let (t, s) = (self.tab_at(0., 0., 1., 0.), self.scale);
            let (m, r) = (spot.map_or([i32::MIN / 2, i32::MIN / 2, i32::MAX / 2, i32::MAX / 2], |p| p.2), DROP / 2. * s);
            let at = |v: f32, lo: i32, hi: i32| if hi as f32 - lo as f32 > 2. * r { v.clamp(lo as f32 + r, hi as f32 - r) } else { v };
            b.home = self.pos;
            b.fly = Some((at(self.pos.0 as f32 + (t.x + t.w / 2.) * s, m[0], m[2]), at(self.pos.1 as f32 + (t.y + t.h / 2.) * s, m[1], m[3])));
            self.blob = Some(b);
            self.pour.jump(0.);
            (self.gulp, self.sheen, self.ripple) = (None, None, None);
        }
        self.save();
        self.cmd(&format!("edge-{}", self.side().name()), said);
        if was {
            self.cmd("move-done", None);
        }
    }

    fn resurface(&mut self) -> windows::core::Result<()> {
        unsafe {
            if !self.dib.is_invalid() {
                let _ = DeleteObject(self.dib.into());
            }
            let (ww, wh) = self.px();
            self.surf = (ww, wh);
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: ww, biHeight: -wh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            self.dib = CreateDIBSection(Some(self.dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            self.bits = bits as *mut u8;
            SelectObject(self.dc, self.dib.into());
            self.rt.BindDC(self.dc, &RECT { left: 0, top: 0, right: ww, bottom: wh })?;
            self.rt.SetDpi(96. * self.scale, 96. * self.scale);
            self.art.clear(); // (made again for this surface)
            self.names.borrow_mut().clear();
            self.full = true;
            self.art_decode();
            self.ground_decode();
        }
        Ok(())
    }

    fn art_decode(&mut self) {
        if self.art_bytes.is_empty() {
            return;
        }
        unsafe {
            let go = || -> windows::core::Result<Vec<(ID2D1Bitmap, ID2D1BitmapBrush)>> {
                let st = self.wic.CreateStream()?;
                st.InitializeFromMemory(&self.art_bytes)?;
                let dec = self.wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
                let fr = dec.GetFrame(0)?;
                let cv = self.wic.CreateFormatConverter()?;
                cv.Initialize(&fr, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeMedianCut)?;
                // (the picture whole, then halves of it, each made from the one before with Fant's filter — every pixel
                // counted —, down to below the smallest the island shows it: cover_of. Decoded once and kept in memory:
                // each half read from the file afresh decoded it again each time — a big cover in a song's own file
                // held the island's frames up as a song came)
                let mut src: IWICBitmap = self.wic.CreateBitmapFromSource(&cv, WICBitmapCacheOnLoad)?;
                let (mut w, mut h) = (0, 0);
                src.GetSize(&mut w, &mut h)?;
                let mut out = vec![];
                loop {
                    let b = self.rt.CreateBitmapFromWicBitmap(&src, None)?;
                    out.push((b.clone(), self.rt.CreateBitmapBrush(&b, None, None)?));
                    if w.min(h) <= 12 {
                        return Ok(out);
                    }
                    (w, h) = (w.div_ceil(2), h.div_ceil(2));
                    let sc = self.wic.CreateBitmapScaler()?;
                    sc.Initialize(&src, w, h, WICBitmapInterpolationModeFant)?;
                    src = self.wic.CreateBitmapFromSource(&sc, WICBitmapCacheOnLoad)?;
                }
            };
            self.art = go().unwrap_or_default();
            self.art_in = Instant::now();
        }
    }

    // the island's picture, when it has one (Settings › Island picture), made for this surface: 1024 across its longer
    // side at most — the island is never that big —, with Fant's filter (every pixel counted); and its mean colour, the
    // whole of it to one pixel the same way (for the water: the drop poured on, its ripples)
    fn ground_decode(&mut self) {
        if self.ground_vid {
            return; // (its video's frame: the same on any surface)
        }
        self.ground_pic = None;
        if self.ground_bytes.is_empty() {
            return;
        }
        unsafe {
            let go = || -> windows::core::Result<(ID2D1BitmapBrush, (f32, f32), [f32; 3], ID2D1BitmapBrush, (f32, f32))> {
                let st = self.wic.CreateStream()?;
                st.InitializeFromMemory(&self.ground_bytes)?;
                let dec = self.wic.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
                let cv = self.wic.CreateFormatConverter()?;
                cv.Initialize(&dec.GetFrame(0)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeMedianCut)?;
                let whole: IWICBitmap = self.wic.CreateBitmapFromSource(&cv, WICBitmapCacheOnLoad)?;
                let (mut w, mut h) = (0, 0);
                whole.GetSize(&mut w, &mut h)?;
                let k = (1024. / w.max(h).max(1) as f64).min(1.);
                let (sw, sh) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
                let sc = self.wic.CreateBitmapScaler()?;
                sc.Initialize(&whole, sw, sh, WICBitmapInterpolationModeFant)?;
                let small: IWICBitmap = self.wic.CreateBitmapFromSource(&sc, WICBitmapCacheOnLoad)?;
                // (with a clear pixel all round: zoomed out, or past its box, its brush is clear there — its soft copy
                // showing — never its edge's pixels drawn out)
                let row = (sw + 2) * 4;
                let mut px = vec![0u8; (row * (sh + 2)) as usize];
                small.CopyPixels(std::ptr::null(), row, &mut px[row as usize + 4..])?;
                let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
                let b = self.rt.CreateBitmap(D2D_SIZE_U { width: sw + 2, height: sh + 2 }, Some(px.as_ptr() as *const _), row, &props)?;
                // (its soft copy: 24 across its longer side, drawn out smooth)
                let k = 24. / sw.max(sh) as f64;
                let soft = self.wic.CreateBitmapScaler()?;
                soft.Initialize(&small, ((sw as f64 * k).round() as u32).max(1), ((sh as f64 * k).round() as u32).max(1), WICBitmapInterpolationModeFant)?;
                let soft: IWICBitmap = self.wic.CreateBitmapFromSource(&soft, WICBitmapCacheOnLoad)?;
                let (mut fw, mut fh) = (0, 0);
                soft.GetSize(&mut fw, &mut fh)?;
                let sb = self.rt.CreateBitmapFromWicBitmap(&soft, None)?;
                let one = self.wic.CreateBitmapScaler()?;
                one.Initialize(&small, 1, 1, WICBitmapInterpolationModeFant)?;
                let mut px = [0u8; 4];
                one.CopyPixels(std::ptr::null(), 4, &mut px)?;
                let a = (px[3] as f32 / 255.).max(1e-3);
                let mean = [px[2], px[1], px[0]].map(|v| (v as f32 / 255. / a).min(1.));
                Ok((self.rt.CreateBitmapBrush(&b, None, None)?, (sw as f32, sh as f32), mean, self.rt.CreateBitmapBrush(&sb, None, None)?, (fw as f32, fh as f32)))
            };
            self.ground_pic = go().ok();
        }
    }

    // the island's shape filled with its ground (Settings › Island background — the user's word, 15 Dec: "add an option
    // to add custom colors, images as background for the dynamic islands and also the brightness of the image or the
    // colors"): black, its own; a colour; or a picture filling its box `bx` — moved, zoomed and turned as its editor
    // left it, never stretched, its brush's edges carried on where the shape runs past the box — each as bright as
    // Island brightness says, the picture darkened over it
    unsafe fn ground(&self, bx: (f32, f32, f32, f32), vis: f32, fill: &dyn Fn(&ID2D1Brush)) {
        let (br, k) = (&self.br, self.ground.bright.clamp(0.05, 1.));
        if let Some((s, pal, q)) = self.ground.scene {
            // (Background: drawn at the island's open size — standing on the sides —, the screen's pixels each, so its
            // shape changing never moves it; the next frame asked for as this one's drawn: scene.rs)
            let (fw, fh) = if self.edge { E_OPEN } else { (OPEN_W, OPEN_H) };
            let (fw, fh) = if bx.3 > bx.2 { (fh, fw) } else { (fw, fh) };
            super::scene::ask(s, pal, q, self.ground.stop, (fw * self.scale).round() as u32, (fh * self.scale).round() as u32, self.scale);
            if let Some((_, sb, (sw, sh))) = &self.scene_px {
                let (m, _) = super::crop_fit((*sw as f32, *sh as f32), bx, super::NO_CROP);
                sb.SetTransform(&Matrix3x2 { M11: m[0], M12: m[1], M21: m[2], M22: m[3], M31: m[4], M32: m[5] });
                sb.SetOpacity(vis);
                fill(sb);
                if k < 1. {
                    br.SetColor(&rgba(0., 0., 0., (1. - k) * vis));
                    fill(br);
                }
                return;
            }
        }
        if !self.ground.vid.is_empty() && self.vis.to > 0. {
            super::video::ask(&self.ground.vid, self.ground.stop); // (Video: its next frame, as this one's drawn)
        }
        if let Some((pb, (iw, ih), _, sb, (sw, sh))) = &self.ground_pic {
            // (moved, zoomed and turned as Island picture's editor left it — across, or standing up a side —: island.rs's
            // crop_fit; black under it, and its soft copy, where it doesn't fill the shape: zoomed out, or past its box)
            let crop = if bx.3 > bx.2 { self.ground.crop_v } else { self.ground.crop };
            br.SetColor(&rgba(0., 0., 0., vis));
            fill(br);
            let (m, _) = super::crop_fit((*sw, *sh), bx, [crop[0], crop[1], 1., crop[3]]);
            sb.SetTransform(&Matrix3x2 { M11: m[0], M12: m[1], M21: m[2], M22: m[3], M31: m[4], M32: m[5] });
            sb.SetOpacity(0.6 * vis);
            fill(sb);
            let (m, _) = super::crop_fit((*iw, *ih), bx, crop);
            // (its brush's picture a pixel in, its clear rim round it)
            pb.SetTransform(&Matrix3x2 { M11: m[0], M12: m[1], M21: m[2], M22: m[3], M31: m[4] - m[0] - m[2], M32: m[5] - m[1] - m[3] });
            pb.SetOpacity(vis);
            fill(pb);
            if k < 1. {
                br.SetColor(&rgba(0., 0., 0., (1. - k) * vis));
                fill(br);
            }
            return;
        }
        let c = self.ground.colour.map_or([0.; 3], |c| c.map(|v| v * k));
        br.SetColor(&rgba(c[0], c[1], c[2], vis));
        fill(br);
    }

    // Island background's Background: its newest frame (scene.rs) made a bitmap — the one there written over, at the
    // same size —, or none when it's not the ground
    fn scene_take(&mut self) {
        if self.ground.scene.is_none() {
            self.scene_px = None;
            return;
        }
        let Some((w, h, px)) = super::scene::take() else { return };
        unsafe {
            if !self.scene_px.as_ref().filter(|s| s.2 == (w, h)).is_some_and(|s| s.0.CopyFromMemory(None, px.as_ptr() as *const _, w * 4).is_ok()) {
                let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
                let b = self.rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), w * 4, &props).ok();
                self.scene_px = b.and_then(|b| Some((b.clone(), self.rt.CreateBitmapBrush(&b, None, None).ok()?, (w, h))));
            }
        }
    }

    // Island background's Video: its newest frame (video.rs) in its picture's place — the bitmaps there written over, at the
    // same size
    fn video_take(&mut self) {
        if self.ground.vid.is_empty() {
            return;
        }
        let Some(f) = super::video::take(&self.ground.vid) else { return };
        let (size, soft) = ((f.size.0 as f32, f.size.1 as f32), (f.soft_size.0 as f32, f.soft_size.1 as f32));
        unsafe {
            let over = |b: &ID2D1BitmapBrush, px: &[u8], w: u32| b.GetBitmap().is_ok_and(|b| b.CopyFromMemory(None, px.as_ptr() as *const _, w * 4).is_ok());
            if let Some(p) = self.ground_pic.as_mut().filter(|p| self.ground_vid && p.1 == size) {
                if over(&p.0, &f.px, f.size.0 + 2) && over(&p.3, &f.soft, f.soft_size.0) {
                    p.2 = f.mean;
                    return;
                }
            }
            let made = |px: &[u8], w: u32, h: u32| {
                let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
                self.rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), w * 4, &props).and_then(|b| self.rt.CreateBitmapBrush(&b, None, None)).ok()
            };
            if let (Some(b), Some(sb)) = (made(&f.px, f.size.0 + 2, f.size.1 + 2), made(&f.soft, f.soft_size.0, f.soft_size.1)) {
                (self.ground_pic, self.ground_vid) = (Some((b, size, f.mean, sb, soft)), true);
            }
        }
    }

    // its ground's colour as drawn: black, the colour, or the picture's mean — each as bright as it's drawn (Background:
    // its mood's three colours' mean)
    fn ground_rgb(&self) -> [f32; 3] {
        let k = self.ground.bright.clamp(0.05, 1.);
        if let Some((_, p, _)) = self.ground.scene {
            return [0, 1, 2].map(|i| (p[0][i] + p[1][i] + p[2][i]) / 3. * k);
        }
        self.ground_pic.as_ref().map(|p| p.2).or(self.ground.colour).map_or([0.; 3], |c| c.map(|v| v * k))
    }

    // the cover asked for: once per song, on a thread of its own (an address fetched, a file's own read, a pretend
    // song's made up: island.rs's art_bytes)
    fn want_art(&mut self) {
        let url = self.song.as_ref().map(|s| s.art.clone()).unwrap_or_default();
        if url == self.art_url {
            return;
        }
        self.art_url = url.clone();
        self.art.clear();
        self.art_bytes.clear();
        if url.is_empty() {
            return;
        }
        let h = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            // (none came: asked again in half a minute — an empty one forgets the address tried)
            let b = super::art_bytes(&url).unwrap_or_else(|| {
                std::thread::sleep(std::time::Duration::from_secs(30));
                Vec::new()
            });
            ARTS.lock().unwrap().push((url, b));
            unsafe {
                let _ = PostMessageW(Some(HWND(h as _)), WM_ART, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn shot(&self, file: &str) -> windows::core::Result<()> {
        unsafe {
            let (ww, wh) = self.px();
            let (ww, wh) = (ww as u32, wh as u32);
            let data = std::slice::from_raw_parts(self.bits, (ww * wh * 4) as usize);
            let bm = self.wic.CreateBitmapFromMemory(ww, wh, &GUID_WICPixelFormat32bppPBGRA, ww * 4, data)?;
            let st = self.wic.CreateStream()?;
            st.InitializeFromFilename(&HSTRING::from(file), 0x4000_0000)?; // (GENERIC_WRITE)
            let enc = self.wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            enc.Initialize(&st, WICBitmapEncoderNoCache)?;
            let mut fr = None;
            enc.CreateNewFrame(&mut fr, std::ptr::null_mut())?;
            let fr = fr.unwrap();
            fr.Initialize(None)?;
            fr.WriteSource(&bm, std::ptr::null())?;
            fr.Commit()?;
            enc.Commit()
        }
    }

    fn handle(&mut self, m: Msg) {
        match m {
            Msg::State(s) => {
                let now = Instant::now();
                // (just after a seek: the time it was sent to, running on, till the reports catch up)
                let mut s = s;
                if let (Some(st), Some((t, at, until))) = (s.as_mut(), self.hold_t) {
                    let want = t + at.elapsed().as_secs_f64();
                    if now < until && (st.t - want).abs() > 1.5 {
                        st.t = want;
                    } else {
                        self.hold_t = None;
                    }
                }
                let line = s.as_ref().map(|x| x.line.clone()).unwrap_or_default();
                if self.e_line.as_ref().is_none_or(|l| l.0 != line) {
                    let l = if line.is_empty() { None } else { self.text(&line, 12., DWRITE_FONT_WEIGHT_NORMAL, E_OPEN.0 - 84. - 16., true).map(|x| x.0) };
                    let was = self.e_line.take().and_then(|x| x.1);
                    self.e_line = Some((line, l, now, was));
                }
                self.song = s;
                self.at = now;
                self.words();
                self.want_art();
            }
            Msg::Show(on) => {
                if on == self.shown {
                    return;
                }
                self.shown = on;
                self.close_at = None;
                self.drag = Hit::None;
                self.hold_end(); // (coming or going mid-hold: no hold)
                // (coming back or going: closed, at once — the Edge look poured onto its edge as it comes)
                self.open = false;
                self.ask = false;
                self.askf.jump(0.);
                self.going = None;
                self.pill.jump(1.);
                self.panel.jump(0.);
                self.ks.jump(0.);
                if on && self.edge && crate::cursor::motion() {
                    self.pour.jump(0.);
                    self.pour.go(1., 16., 0.72, 0.);
                }
                let (w, h, r) = (self.compact_w, 36., 18.);
                self.w.jump(w);
                self.h.jump(h);
                self.r.jump(r);
                if on {
                    self.scl.jump(0.8);
                    self.scl.go(1., 0.45, 0., POP);
                    self.vis.go(1., 0.3, 0., EASE);
                    self.place();
                    unsafe { SetTimer(Some(self.hwnd), 4, 33, None) }; // (the pointer watched: see pointer)
                } else {
                    self.scl.go(0.8, 0.45, 0., POP);
                    self.vis.go(0., 0.3, 0., EASE);
                    unsafe {
                        let _ = KillTimer(Some(self.hwnd), 4);
                    }
                    self.through(true);
                }
            }
            Msg::Move(on) => {
                if on == self.moving {
                    return;
                }
                if !on {
                    return self.end_move(); // (Done: never dragged, so it stays where it was)
                }
                // (picked up: a drop where it was, carried once it's pressed on)
                self.set_open(false);
                (self.ask, self.going) = (false, None);
                self.askf.jump(0.);
                self.pick_up();
                self.moving = true;
            }
            Msg::Reset if self.edge && self.moving => self.settle(None, None), // (being moved: put there, the move done)
            Msg::Reset => {
                // (the top middle of the main screen, the look's own: the other look's place kept)
                if self.edge {
                    self.spot = None;
                } else {
                    self.saved = None;
                    self.set_side(0, self.vx);
                }
                self.save();
                self.place();
                if self.edge {
                    self.cmd("edge-top", None);
                }
            }
            Msg::Ground(g) => {
                if g.pic != self.ground.pic || g.vid != self.ground.vid {
                    self.ground_vid = false;
                    self.ground_bytes = if g.pic.is_empty() { Vec::new() } else { std::fs::read(&g.pic).unwrap_or_default() };
                    self.ground.pic = g.pic.clone();
                    self.ground_decode();
                }
                let rezoom = g.size != self.ground.size;
                self.ground = g;
                self.full = true;
                if rezoom {
                    // (Island size: the whole island drawn bigger or smaller — its window, its words, its pictures)
                    self.scale = unsafe { GetDpiForWindow(self.hwnd) } as f32 / 96. * self.zoom();
                    let _ = self.resurface();
                    self.place();
                }
            }
            Msg::Look(on, user) => {
                if on != self.edge {
                    self.edge = on;
                    self.open = false;
                    self.close_at = None;
                    self.ask = false;
                    self.askf.jump(0.);
                    self.going = None;
                    self.pill.jump(1.);
                    self.panel.jump(0.);
                    self.ks.jump(0.);
                    if on && user {
                        self.spot = None; // (to the Edge look: the top middle; back: where the floating one was)
                        self.save();
                    }
                    self.resize();
                    self.place();
                }
            }
            Msg::Drop(fx, fy) => {
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                unsafe {
                    let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut mi);
                }
                let w = mi.rcWork;
                let at = |a: i32, b: i32, f: f32| a + ((b - a) as f32 * f) as i32;
                if self.edge {
                    self.drop_at(at(w.left, w.right, fx), at(w.top, w.bottom, fy));
                } else {
                    // (the floating one let go by a side: across still — it's never stood up)
                    let side = if fx < 0.15 { -1 } else if fx > 0.85 { 1 } else { 0 };
                    self.set_side(side, if side < 0 { 12. } else { W - 48. });
                    self.cmd("side", Some(if self.von { self.vside as f64 } else { 0. }));
                }
            }
            Msg::Drag(at) if !self.edge => {
                // (the floating one held and dragged, its middle this far across the main screen — as WM_MOVING has
                // it, its window's own place off the screen kept —; None: let go, as keep_place)
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                unsafe {
                    let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut mi);
                }
                let b = mi.rcMonitor;
                match at {
                    Some((fx, _)) => {
                        if !self.dragging {
                            self.dragging = true;
                            self.pin.jump(0.);
                            self.resize();
                        }
                        let side = side_of(b.left + ((b.right - b.left) as f32 * fx) as i32, b.left, b.right, self.scale, if self.von { self.vside } else { 0 });
                        self.set_side(side, if side < 0 { 12. } else { W - 48. });
                    }
                    None => {
                        self.dragging = false;
                        self.resize();
                    }
                }
                self.cmd("side", Some(if self.von { self.vside as f64 } else { 0. }));
            }
            Msg::Drag(_) => {}
            Msg::Freeze(f) => self.freeze = f,
            Msg::Point(p) => {
                self.point = p;
                if self.shown {
                    self.pointer();
                }
            }
            Msg::Game(g) => {
                self.game_test = g;
                if self.shown {
                    self.pointer();
                }
            }
            Msg::Click(name) => {
                // (the plain keys taken while it asks or is open — keys —, the tests' too; Ctrl+Alt+I in the Edge look; a
                // press off it, the tests')
                if let Some(k) = name.strip_prefix("key-") {
                    return self.key(k);
                }
                match name.as_str() {
                    "ask" => return self.set_ask(!self.ask),
                    "outside" => return self.outside(),
                    _ => {}
                }
                let h = match name.as_str() {
                    "pill" => Hit::Pill,
                    "art" => Hit::Art,
                    "like" => Hit::Like,
                    "prev" => Hit::Prev,
                    "play" => Hit::Play,
                    "next" => Hit::Next,
                    "repeat" => Hit::Rep,
                    "name" => Hit::Name,
                    "done" => Hit::Done,
                    _ => Hit::None,
                };
                self.press(h);
            }
            Msg::Hold => {
                let l = self.lay();
                self.press = Hit::Pill;
                self.hold_start(l.x0 + l.w / 2., l.y0 + l.h / 2.);
            }
            Msg::Probe(dx, dy) => {
                let (cx, cy) = self.centre();
                let take = self.takes(cx + dx, cy + dy);
                self.cmd("probe", Some(take as u8 as f64));
            }
            Msg::Shot(f) if f.starts_with("strip:") => {
                let (n, dir) = f["strip:".len()..].split_once(':').unwrap_or(("0", ""));
                self.strip = Some((dir.to_string(), 0, n.parse().unwrap_or(0), Instant::now()));
                self.full = true;
            }
            Msg::Shot(f) => {
                // (the frames stop at rest: this one's drawn now, whatever was last sent to the screen)
                self.full = true;
                self.paint();
                let ok = self.shot(&f).is_ok();
                self.cmd("shot", Some(ok as u8 as f64));
            }
        }
    }
}

// ---- the window ----
fn with<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

// the frames: one at every refresh of the screen while anything on it moves (opening, closing, coming, going, a press,
// a drag, the beat, the time), none at rest — a thread of their own waits for each refresh (DwmFlush) and asks for one.
// (Windows' timers come on its 15.6 ms tick, rounded up: asked for 16 ms they came every 31, for 33 every 47, and the
// island stuttered)
static RATE: AtomicIsize = AtomicIsize::new(0);
static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // (asked for, not yet drawn)
static PACER: std::sync::OnceLock<[std::thread::Thread; 2]> = std::sync::OnceLock::new();
const WM_FRAME: u32 = WM_APP + 3;
fn frame(_h: HWND, ms: u32) {
    if RATE.swap(ms as isize, Relaxed) == 0 && ms > 0 {
        for t in PACER.get().into_iter().flatten() {
            t.unpark();
        }
    }
}
fn pace(h: HWND) {
    let h = h.0 as isize;
    let t = std::thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            if RATE.load(Relaxed) == 0 {
                std::thread::park();
                continue;
            }
            // (the next refresh — never sooner than 4 ms after the last, should Windows not be drawing: the screen asleep)
            if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
                std::thread::sleep(Duration::from_millis(16));
            }
            if let Some(wait) = Duration::from_millis(4).checked_sub(last.elapsed()) {
                std::thread::sleep(wait);
            }
            last = Instant::now();
            ask(h);
        }
    });
    // (and 60 a second when the refreshes don't come — the screen asleep, a game over the whole screen: DwmFlush then
    // comes a few times a second, or never, and the beat and the time stood still — as the app's own frames do, frame.rs)
    let t2 = std::thread::spawn(move || loop {
        // (at rest too; back from it, the first look half a refresh on: as soon as ever)
        let mut us = 16_667;
        while RATE.load(Relaxed) == 0 {
            std::thread::park();
            us = 8_333;
        }
        std::thread::sleep(Duration::from_micros(us));
        if RATE.load(Relaxed) > 0 && now_ms().saturating_sub(ASKED_AT.load(Relaxed)) > 25 {
            ask(h);
        }
    });
    let _ = PACER.set([t.thread().clone(), t2.thread().clone()]);
}
static ASKED_AT: AtomicU64 = AtomicU64::new(0); // (when a frame was last asked for: now_ms)
fn now_ms() -> u64 {
    static T0: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_millis() as u64
}
// a frame asked for, unless one is already (a lost ask let go after a second: never the frames stopped for good)
fn ask(h: isize) {
    if RATE.load(Relaxed) > 0 && (!ASKED.swap(true, Relaxed) || now_ms().saturating_sub(ASKED_AT.load(Relaxed)) > 1000) {
        ASKED_AT.store(now_ms(), Relaxed);
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_FRAME, WPARAM(0), LPARAM(0));
        }
    }
}

fn tick(h: HWND) {
    let ms = with(|ui| {
        ui.paint();
        let fast = [&ui.vis, &ui.scl, &ui.w, &ui.h, &ui.r, &ui.pill, &ui.panel, &ui.vert, &ui.hov, &ui.prs, &ui.hov_out.1, &ui.hot[0], &ui.hot[1], &ui.hot[2], &ui.askf].iter().any(|t| t.busy()) || ui.ks.busy() || ui.pin.busy() || ui.turning() || ui.pour.busy() || ui.swap.is_some() || ui.going.is_some() || ui.liquid() || ui.drag != Hit::None || ui.mv.is_some() || ui.blob.is_some();
        if fast {
            16
        } else if ui.animating() {
            33
        } else {
            0
        }
    })
    .unwrap_or(0);
    frame(h, ms);
}

// something changed: drawn now if the frames have stopped, else by the next one
fn kick(h: HWND) {
    if RATE.load(Relaxed) == 0 {
        tick(h);
    }
}

// (back on top every couple of seconds while it's out: other always-on-top windows can come over it)
fn on_top() {
    with(|ui| {
        if ui.shown && !ui.offscreen {
            unsafe {
                let _ = SetWindowPos(ui.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    });
}

extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let pt = || ((l.0 & 0xffff) as i16 as f32, ((l.0 >> 16) & 0xffff) as i16 as f32);
    match msg {
        WM_NF => {
            let ms: Vec<Msg> = std::mem::take(&mut *QUEUE.lock().unwrap());
            for m in ms {
                with(|ui| ui.handle(m));
            }
            kick(h);
            LRESULT(0)
        }
        WM_ART => {
            let got: Vec<(String, Vec<u8>)> = std::mem::take(&mut *ARTS.lock().unwrap());
            with(|ui| {
                for (u, b) in got {
                    if u == ui.art_url && b.is_empty() {
                        ui.art_url.clear();
                    } else if u == ui.art_url {
                        ui.art_bytes = b;
                        ui.art_decode();
                    }
                }
            });
            kick(h);
            LRESULT(0)
        }
        WM_FRAME => {
            ASKED.store(false, Relaxed);
            tick(h);
            LRESULT(0)
        }
        WM_TIMER => {
            if w.0 == 2 {
                on_top();
            } else if w.0 == 4 {
                if with(|ui| ui.pointer()).unwrap_or(false) {
                    kick(h);
                }
            } else if w.0 == 3 {
                unsafe {
                    let _ = KillTimer(Some(h), 3);
                }
                // (held long enough, unmoved: being moved — a drop, the app told — and
                // the same hold drags it on, its own drag: mv_begin)
                let go = with(|ui| {
                    let Some(at) = ui.held_at.take().filter(|_| !ui.moving) else { return None };
                    ui.drag = Hit::None;
                    ui.prs_out = std::mem::replace(&mut ui.press, Hit::None);
                    ui.prs.go(0., 0.25, 0., PRESS);
                    ui.handle(Msg::Move(true));
                    ui.cmd("move", None);
                    ui.down.then_some(at) // (only while it's still held)
                })
                .flatten();
                if let Some((x, y)) = go {
                    with(|ui| ui.mv_begin(x, y));
                }
                kick(h);
            } else {
                tick(h);
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_SETCURSOR => {
            let hand = with(|ui| matches!(ui.hover, Hit::Art | Hit::Name | Hit::Done)).unwrap_or(false);
            unsafe {
                let _ = SetCursor(LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }).ok());
            }
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let (x, y) = pt();
            // (its own drag: only where the pointer is now, on the screen — the next frame follows it. A test's posted
            // pointer is from where its window was taken; the real one's, where the message says it was)
            let moved = with(|ui| {
                let off = ui.offscreen;
                ui.mv.as_mut().map(|m| {
                    m.ptr = if off {
                        (m.org.0 as f32 + x, m.org.1 as f32 + y)
                    } else {
                        let p = unsafe { GetMessagePos() };
                        ((p & 0xffff) as i16 as f32, ((p >> 16) & 0xffff) as i16 as f32)
                    };
                    m.far = m.far.max((m.ptr.0 - m.p0.0).hypot(m.ptr.1 - m.p0.1));
                })
            })
            .flatten()
            .is_some();
            if moved {
                kick(h);
                return LRESULT(0);
            }
            with(|ui| {
                let (x, y) = (x / ui.scale, y / ui.scale);
                if !ui.tracking {
                    ui.tracking = true;
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: ui.hwnd, dwHoverTime: 0 };
                    unsafe {
                        let _ = TrackMouseEvent(&mut t);
                    }
                }
                if ui.held_at.is_some_and(|(hx, hy)| (x - hx).hypot(y - hy) > 6.) {
                    ui.hold_end(); // (moved: a press, not a hold)
                }
                if ui.drag == Hit::Seek || ui.drag == Hit::Vol {
                    ui.drag_v = ui.slider(ui.drag, x) * if ui.drag == Hit::Vol { 2. } else { 1. };
                    if ui.drag == Hit::Vol {
                        ui.hold_vol = Some((ui.drag_v as f64, Instant::now() + Duration::from_millis(1200)));
                        ui.cmd("vol", Some(ui.drag_v as f64));
                    }
                    // (the song follows the pointer as the time's dragged, as the app's own timeline: every 50 ms at most)
                    if ui.drag == Hit::Seek && ui.seek_at.elapsed() >= Duration::from_millis(50) {
                        ui.seek_at = Instant::now();
                        ui.cmd("seek", Some(ui.drag_v as f64 * ui.song.as_ref().map_or(0., |s| s.dur)));
                    }
                    return;
                }
                let hit = ui.hit(x, y);
                ui.hover_to(hit);
                let isl = hit != Hit::None;
                if isl != ui.inside {
                    ui.inside = isl;
                    // (open, it closes by itself a moment after the pointer's gone off it — the Edge look too)
                    ui.close_at = if !isl && ui.open { Some(Instant::now() + Duration::from_millis(900)) } else { None };
                }
            });
            kick(h);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|ui| {
                ui.tracking = false;
                ui.hover_to(Hit::None);
                if ui.inside && ui.drag == Hit::None {
                    ui.inside = false;
                    if ui.open {
                        ui.close_at = Some(Instant::now() + Duration::from_millis(if ui.edge { 450 } else { 900 }));
                    }
                }
            });
            kick(h);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = pt();
            let hit = with(|ui| {
                let (x, y) = (x / ui.scale, y / ui.scale);
                ui.down = true;
                let hit = ui.hit(x, y);
                ui.press = hit;
                ui.prs.jump(0.);
                ui.prs.go(1., 0.25, 0., PRESS);
                if !matches!(hit, Hit::None | Hit::Seek | Hit::Vol | Hit::Drag | Hit::Done) {
                    ui.hold_start(x, y);
                }
                if hit == Hit::Seek || hit == Hit::Vol {
                    ui.drag = hit;
                    ui.drag_v = ui.slider(hit, x) * if hit == Hit::Vol { 2. } else { 1. };
                    if hit == Hit::Vol {
                        ui.hold_vol = Some((ui.drag_v as f64, Instant::now() + Duration::from_millis(1200)));
                        ui.cmd("vol", Some(ui.drag_v as f64));
                    }
                }
                if hit == Hit::Drag {
                    ui.mv_begin(x, y); // (being moved: held anywhere but Done — its own drag)
                }
                hit
            })
            .unwrap_or(Hit::None);
            if !matches!(hit, Hit::None | Hit::Drag) {
                unsafe { SetCapture(h) };
            }
            kick(h);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = pt();
            with(|ui| {
                let (x, y) = (x / ui.scale, y / ui.scale);
                ui.down = false;
                ui.mv_end();
                if ui.drag == Hit::Seek {
                    let t = ui.drag_v as f64 * ui.song.as_ref().map_or(0., |s| s.dur);
                    ui.hold_t = Some((t, Instant::now(), Instant::now() + Duration::from_millis(2500)));
                    if let Some(s) = ui.song.as_mut() {
                        s.t = t;
                    }
                    ui.at = Instant::now();
                    ui.shown_t = t;
                    ui.cmd("seek", Some(t));
                } else if ui.drag == Hit::None && ui.press != Hit::None && ui.hit(x, y) == ui.press {
                    let p = ui.press;
                    ui.press(p);
                }
                ui.hold_end();
                ui.drag = Hit::None;
                ui.prs_out = std::mem::replace(&mut ui.press, Hit::None);
                ui.prs.go(0., 0.25, 0., PRESS);
            });
            unsafe {
                let _ = ReleaseCapture();
            }
            kick(h);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            // (the pointer taken by something else mid-hold: no hold; mid-drag: let go there)
            with(|ui| {
                ui.hold_end();
                if l.0 != h.0 as isize {
                    ui.down = false;
                    ui.mv_end();
                }
            });
            kick(h);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (w.0 & 0xffff) as f32;
            with(|ui| {
                ui.scale = dpi / 96. * ui.zoom();
                let _ = ui.resurface();
                ui.place();
            });
            kick(h);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            with(|ui| ui.place());
            kick(h);
            LRESULT(0)
        }
        WM_SETTINGCHANGE if w.0 == SPI_SETWORKAREA.0 as usize => {
            with(|ui| ui.place()); // (the taskbar moved, resized or set to hide: flush with its edge's work area again)
            kick(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

/// The island's window and its messages, on the thread that calls it, for as long as the app runs. file: where its place
/// is kept (none: the tests'); offscreen: a test run's — made off the screen, never shown or put over everything else.
pub fn run(file: Option<PathBuf>, offscreen: bool, back: Back) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // (the pictures' WIC, on this thread)
        let inst = GetModuleHandleW(None)?;
        let class = HSTRING::from("NetherFlowNativeIsland");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: PCWSTR(class.as_ptr()), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if offscreen { WINDOW_EX_STYLE(0) } else { WS_EX_TOPMOST };
        let hwnd = CreateWindowExW(
            ex,
            &class,
            &HSTRING::from("NetherFlow island"),
            WS_POPUP,
            if offscreen { -4000 } else { 0 },
            if offscreen { -4000 } else { 0 },
            W as i32,
            H as i32,
            None,
            None,
            Some(inst.into()),
            None,
        )?;
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, // (no graphics card device: a few MB, not tens)
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.,
            dpiY: 96.,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt = d2d.CreateDCRenderTarget(&props)?;
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let br = rt.CreateSolidColorBrush(&rgba(1., 1., 1., 1.), None)?;
        // (a long song's words faded into the black at the pill's edges: black to nothing, placed as drawn)
        let stops = [D2D1_GRADIENT_STOP { position: 0., color: rgba(0., 0., 0., 1.) }, D2D1_GRADIENT_STOP { position: 1., color: rgba(0., 0., 0., 0.) }];
        let sc = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: 0., Y: 0. }, endPoint: Vector2 { X: 1., Y: 0. } };
        let fades = Some((rt.CreateLinearGradientBrush(&lp, None, &sc)?, rt.CreateLinearGradientBrush(&lp, None, &sc)?));
        let round = d2d.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10., dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0. },
            None,
        )?;
        let p = |d: &str, filled: bool| super::svg::path(&d2d, d, filled);
        let ic = Icons {
            like: p("M12 20.5s-7.5-4.6-7.5-10.2A4.3 4.3 0 0 1 12 7.6a4.3 4.3 0 0 1 7.5 2.7c0 5.6-7.5 10.2-7.5 10.2z", true)?,
            prev: p("M11.5 6.6v10.8c0 .8-.9 1.3-1.6.8L2.8 13a1.2 1.2 0 0 1 0-2l7.1-5.2c.7-.5 1.6 0 1.6.8zm10 0v10.8c0 .8-.9 1.3-1.6.8L12.8 13a1.2 1.2 0 0 1 0-2l7.1-5.2c.7-.5 1.6 0 1.6.8z", true)?,
            play: p("M7 4.8v14.4c0 .9 1 1.4 1.7.9l11-7.2a1.1 1.1 0 0 0 0-1.8l-11-7.2C8 3.4 7 3.9 7 4.8z", true)?,
            next: p("M12.5 6.6v10.8c0 .8.9 1.3 1.6.8l7.1-5.2a1.2 1.2 0 0 0 0-2l-7.1-5.2c-.7-.5-1.6 0-1.6.8zm-10 0v10.8c0 .8.9 1.3 1.6.8l7.1-5.2a1.2 1.2 0 0 0 0-2L4.1 5.8c-.7-.5-1.6 0-1.6.8z", true)?,
            rep: p("M17 2.5l3 3-3 3M4 11V9a3.5 3.5 0 0 1 3.5-3.5H20M7 21.5l-3-3 3-3M20 13v2a3.5 3.5 0 0 1-3.5 3.5H4", false)?,
            low: p("M4 9.5h3l4.5-4v13l-4.5-4H4z", true)?,
            high: p("M3 9.5h3l4.5-4v13l-4.5-4H3zM14 8.3a5 5 0 0 1 0 7.4l-1-1.1a3.5 3.5 0 0 0 0-5.2zM16.6 5.6a8.8 8.8 0 0 1 0 12.8l-1.1-1.1a7.3 7.3 0 0 0 0-10.6z", true)?,
        };
        // the type: Windows 11's Segoe UI Variable, else Segoe UI
        let family = {
            let mut c = None;
            let _ = dw.GetSystemFontCollection(&mut c, false);
            let (mut i, mut ok) = (0u32, windows::core::BOOL(0));
            c.and_then(|c| c.FindFamilyName(&HSTRING::from("Segoe UI Variable Display"), &mut i, &mut ok).ok()).filter(|_| ok.as_bool()).map_or("Segoe UI", |_| "Segoe UI Variable Display").to_string()
        };
        let saved = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| {
            let (x, y) = (v["x"].as_f64()?, v["y"].as_f64()?);
            // (the Electron island's file: its place in Windows' scaled units; ours, in the screen's own pixels)
            let k = if v["px"].as_bool() == Some(true) { 1. } else { GetDpiForWindow(hwnd) as f64 / 96. };
            Some(((x * k) as i32, (y * k) as i32))
        });
        // (the Edge look's place: its screen still there, as it was, or the top middle of the main screen)
        let spot = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| {
            let side = Side::from(v["side"].as_str()?)?;
            let m: Vec<i32> = v["screen"].as_array()?.iter().filter_map(|x| x.as_i64().map(|x| x as i32)).collect();
            let m: [i32; 4] = m.try_into().ok()?;
            let mon = MonitorFromRect(&RECT { left: m[0], top: m[1], right: m[2], bottom: m[3] }, MONITOR_DEFAULTTONULL);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let r = if mon.is_invalid() || !GetMonitorInfoW(mon, &mut mi).as_bool() { None } else { Some(mi.rcMonitor) }?;
            ([r.left, r.top, r.right, r.bottom] == m).then_some((side, v["along"].as_i64()? as i32, m))
        });
        let dc = CreateCompatibleDC(None);
        let ui = Ui {
            hwnd,
            scale: 1.,
            pos: (0, 0),
            d2d,
            dw,
            wic,
            rt,
            dc,
            dib: HBITMAP::default(),
            bits: std::ptr::null_mut(),
            br,
            round,
            ic,
            family,
            back,
            song: None,
            at: Instant::now(),
            shown: false,
            moving: false,
            open: false,
            vis: Tw::new(0.),
            scl: Tw::new(0.8),
            w: Tw::new(180.),
            h: Tw::new(36.),
            r: Tw::new(18.),
            pill: Tw::new(1.),
            panel: Tw::new(0.),
            vert: Tw::new(0.),
            pin: Sp::new(0.),
            vside: -1,
            von: false,
            vx: 12.,
            turn: None,
            dragging: false,
            mv: None,
            blob: None,
            down: false,
            logical: false,
            hov: Tw::new(0.),
            prs: Tw::new(0.),
            hov_out: (Hit::None, Tw::new(0.)),
            prs_out: Hit::None,
            hot: [Tw::new(0.); 3],
            lv: [0.; 7],
            last: Instant::now(),
            shown_t: 0.,
            key: String::new(),
            compact_w: 180.,
            long: false,
            tick0: Instant::now(),
            l_title: None,
            l_name: None,
            l_sub: None,
            e_name: None,
            e_name_w: 0.,
            e_sub: None,
            swap: None,
            art_in: Instant::now(),
            e_line: None,
            edge: false,
            spot,
            ks: Drop2::new(0.),
            pour: Sp::new(1.),
            gulp: None,
            sheen: None,
            ripple: None,
            freeze: None,
            strip: None,
            ask: false,
            askf: Tw::new(0.),
            going: None,
            keys_on: 0,
            was_down: false,
            surf: (0, 0),
            mover_at: None,
            art_url: String::new(),
            art_bytes: Vec::new(),
            art: Vec::new(),
            ground: super::Ground::default(),
            ground_bytes: Vec::new(),
            ground_pic: None,
            ground_vid: false,
            scene_px: None,
            hover: Hit::None,
            press: Hit::None,
            drag: Hit::None,
            drag_v: 0.,
            seek_at: Instant::now(),
            inside: false,
            close_at: None,
            tracking: false,
            passing: false,
            held_at: None,
            point: None,
            gaming: false,
            game_test: None,
            hold_play: None,
            hold_like: None,
            hold_vol: None,
            hold_t: None,
            file,
            offscreen,
            saved,
            labels: RefCell::new(std::collections::HashMap::new()),
            names: RefCell::new(Vec::new()),
            fades,
            dirty: RECT::default(),
            full: true,
            t_now: 0.,
        };
        UI.with(|u| *u.borrow_mut() = Some(ui));
        with(|ui| {
            ui.place();
            ui.scale = GetDpiForWindow(hwnd) as f32 / 96.;
            ui.place();
            let _ = ui.resurface();
            ui.paint();
            ui.through(true); // (nothing out yet: the pointer goes through)
        });
        if !offscreen {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetTimer(Some(hwnd), 2, 2000, None); // (back on top: see on_top)
        }
        HWND_.store(hwnd.0 as isize, Relaxed);
        pace(hwnd);
        if !QUEUE.lock().unwrap().is_empty() {
            let _ = PostMessageW(Some(hwnd), WM_NF, WPARAM(0), LPARAM(0));
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        HWND_.store(0, Relaxed);
        RATE.store(0, Relaxed); // (its frames' thread at rest for good)
        // (what the island drew with — Direct2D, DirectWrite, the pictures — let go here, while Windows' drawing is all
        // still there)
        UI.with(|u| u.borrow_mut().take());
    }
    Ok(())
}

static HOTKEY_THREAD: AtomicU32 = AtomicU32::new(0);

/// Ctrl+Alt+I from any app (main.js's globalShortcut): `back` each time, on a thread of its own, from the app's start
/// (the island on or off, as main.js has it). `take`: asked of Windows — not in a test run, where the user's own
/// NetherFlow keeps it; while another program holds it (an earlier NetherFlow still closing, say), asked again every 2 s
/// till it's free. `said`: how that went, for the log. A WM_HOTKEY posted to the thread (hotkey_post: the tests') is the
/// key's own message.
pub fn hotkey(take: bool, said: impl Fn(String) + Send + 'static, back: impl Fn() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT};
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE); // (the thread's queue, there before anything's posted to it)
        HOTKEY_THREAD.store(GetCurrentThreadId(), Relaxed);
        let reg = || RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x49).is_ok();
        let mut got = !take || reg();
        said(format!("hotkey Ctrl+Alt+I {}", if !take { "not asked for (a test run)" } else if got { "taken" } else { "another program's: asked again every 2 s" }));
        let timer = if got { 0 } else { SetTimer(None, 0, 2000, None) };
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                WM_KEYS if take => {
                    use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
                    for (id, bit, vk) in [(2, 1, 0x57), (3, 2, 0x41), (4, 4, 0x44), (5, 8, 0x1B)] {
                        let _ = UnregisterHotKey(None, id);
                        if m.wParam.0 & bit != 0 {
                            let _ = RegisterHotKey(None, id, MOD_NOREPEAT, vk);
                        }
                    }
                }
                WM_HOTKEY => match m.wParam.0 {
                    2..=5 => post(Msg::Click(["key-w", "key-a", "key-d", "key-esc"][m.wParam.0 - 2].into())),
                    _ => back(),
                },
                WM_TIMER if !got && m.wParam.0 == timer => {
                    got = reg();
                    if got {
                        let _ = KillTimer(None, timer);
                        said("hotkey Ctrl+Alt+I taken".into());
                    }
                }
                _ => {}
            }
        }
    });
}

/// Plain keys taken from Windows for a moment, by Ctrl+Alt+I's thread (hotkey) — W (bit 1), A (2), D (4), Esc (8) —, the
/// rest given back: only while the Edge look asks where to go, or is open. Never in a test run (its keys come as
/// island:key-…)
const WM_KEYS: u32 = WM_APP + 7;
fn keys(bits: u8) {
    let t = HOTKEY_THREAD.load(Relaxed);
    if t != 0 {
        let _ = unsafe { PostThreadMessageW(t, WM_KEYS, WPARAM(bits as usize), LPARAM(0)) };
    }
}

/// The tests: Ctrl+Alt+I's own message (WM_HOTKEY, its id, Ctrl+Alt and I), posted to the key's thread as Windows posts it.
pub fn hotkey_post() -> bool {
    let t = HOTKEY_THREAD.load(Relaxed);
    t != 0 && unsafe { PostThreadMessageW(t, WM_HOTKEY, WPARAM(1), LPARAM((0x49 << 16) | 0x0003)) }.is_ok()
}

/// What's in front by Windows' own word: Some(true) one of this app's own windows, never the island (the app's own focus
/// flags can be out of step with it: they read "not in front" once the island had been dragged — drag); Some(false)
/// another app's; None the system's own on the way between two — Alt+Tab's switcher, Task View, the taskbar — or nothing
pub fn front() -> Option<bool> {
    unsafe {
        let f = GetForegroundWindow();
        let mut pid = 0;
        if f.is_invalid() {
            return None;
        }
        if GetWindowThreadProcessId(f, Some(&mut pid)) != 0 && pid == std::process::id() {
            return Some(f.0 as isize != HWND_.load(Relaxed));
        }
        let mut c = [0u16; 64];
        let n = GetClassNameW(f, &mut c).max(0) as usize;
        if passing(&String::from_utf16_lossy(&c[..n])) { None } else { Some(false) }
    }
}

/// A game in front of the island, by Windows' own word: another app's window in front over the whole of the island's
/// screen — a game, full screen or borderless; a video or a slideshow full screen —, never the desktop, the system's own
/// on the way between two apps, or a window maximized with its title bar (a taskbar that hides itself lets those cover
/// the screen too); or the pointer hidden, as a game hides it while it's played, full screen or not (hidden, never
/// "suppressed": a finger or a pen on a touch screen still reaches the island)
pub fn game_front(island: HWND) -> bool {
    unsafe {
        let mut ci = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut ci).is_ok() && ci.flags.0 == 0 {
            return true;
        }
        let f = GetForegroundWindow();
        let mut pid = 0;
        if f.is_invalid() || GetWindowThreadProcessId(f, Some(&mut pid)) == 0 || pid == std::process::id() {
            return false;
        }
        let mut c = [0u16; 64];
        let n = GetClassNameW(f, &mut c).max(0) as usize;
        let class = String::from_utf16_lossy(&c[..n]);
        if passing(&class) || class == "Progman" || class == "WorkerW" {
            return false;
        }
        let m = MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut r = RECT::default();
        let titled_max = IsZoomed(f).as_bool() && GetWindowLongPtrW(f, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        m == MonitorFromWindow(island, MONITOR_DEFAULTTONEAREST) && GetMonitorInfoW(m, &mut mi).as_bool() && GetWindowRect(f, &mut r).is_ok() && full_over(r, mi.rcMonitor, titled_max)
    }
}

/// The app's own window wholly under another app's window in front — a game full screen or borderless, a video full
/// screen, a maximized window over the whole of it —: nothing of it to be seen (frame.rs draws nothing then, as
/// minimised). Never under the desktop, the system's own on the way between two apps, a window of this app's own, one
/// that lets what's under it through (layered), one not shown (cloaked: another desktop's) or minimised, nor while the
/// app's window is kept on top of others.
pub fn covered(me: HWND) -> bool {
    unsafe {
        let f = GetForegroundWindow();
        let mut pid = 0;
        if f.is_invalid() || f == me || GetWindowThreadProcessId(f, Some(&mut pid)) == 0 || pid == std::process::id() {
            return false;
        }
        let ex = |h: HWND| GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex(me) & WS_EX_TOPMOST.0 != 0 || ex(f) & WS_EX_LAYERED.0 != 0 || !IsWindowVisible(f).as_bool() || IsIconic(f).as_bool() {
            return false;
        }
        let mut c = [0u16; 64];
        let n = GetClassNameW(f, &mut c).max(0) as usize;
        let class = String::from_utf16_lossy(&c[..n]);
        if passing(&class) || class == "Progman" || class == "WorkerW" {
            return false;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(f, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4).is_ok() && cloaked != 0 {
            return false;
        }
        matches!((seen(f), seen(me)), (Some(a), Some(b)) if full_over(a, b, false))
    }
}

// (a window's rect as it's seen: its frame's bounds, the resize border Windows keeps unseen round it left out)
unsafe fn seen(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let size = std::mem::size_of::<RECT>() as u32;
    (DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut _, size).is_ok() || GetWindowRect(h, &mut r).is_ok()).then_some(r)
}

// (a window over the whole of its screen, but for one maximized with its title bar — or over the whole of another
// window: covered)
fn full_over(r: RECT, screen: RECT, titled_max: bool) -> bool {
    !titled_max && r.left <= screen.left && r.top <= screen.top && r.right >= screen.right && r.bottom >= screen.bottom
}

// (the system's windows in front for a moment on the way from one app to another, by their class: Alt+Tab's switcher and
// Task View — this Windows' and the last one's —, the window it switches through, the taskbar)
fn passing(class: &str) -> bool {
    ["XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "TaskSwitcherWnd", "ForegroundStaging", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class)
}

#[cfg(test)]
mod tests {
    use super::*;

    // a game's window over the whole of its screen, borderless or a little past it, is a game in front; a window short of
    // the screen anywhere (the taskbar's room left), or maximized with its title bar, never
    #[test]
    fn a_window_over_the_whole_screen_is_a_game_in_front() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let screen = r(0, 0, 1920, 1080);
        assert!(full_over(r(0, 0, 1920, 1080), screen, false));
        assert!(full_over(r(-8, -8, 1928, 1088), screen, false));
        assert!(!full_over(r(-8, -8, 1928, 1088), screen, true)); // (maximized, its title bar: a taskbar hiding itself)
        assert!(!full_over(r(-8, -8, 1928, 1040), screen, false)); // (the taskbar's room left)
        assert!(!full_over(r(0, 0, 1919, 1080), screen, false));
        let second = r(1920, 0, 4480, 1440); // (a second screen, to the right)
        assert!(full_over(r(1920, 0, 4480, 1440), second, false));
        assert!(!full_over(r(0, 0, 1920, 1080), second, false));
    }

    // its own drag: held inside its limits, giving at most `c` past them however far it's pushed; its follow settles
    #[test]
    fn drag_held_on_screen_and_follows() {
        assert_eq!(hold_in(50., 0., 100., 12.), 50.);
        for d in [1., 10., 100., 10_000.] {
            let v = hold_in(-d, 0., 100., 12.);
            assert!(v < 0. && v > -12., "{d} → {v}");
            assert!(hold_in(100. + d, 0., 100., 12.) < 112.);
        }
        assert_eq!(hold_in(5., 10., 0., 12.), 5.); // (crossed limits: its middle)
        let (mut x, mut v) = (0., 0.);
        spring_step(&mut x, &mut v, 100., 24., 0.82, 0.05);
        assert!(x > 0. && x < 100.); // (a moment behind)
        spring_step(&mut x, &mut v, 100., 24., 0.82, 1.);
        assert!((x - 100.).abs() < 0.5);
    }

    // the turn as water: from where it was, drawn in to a round drop, out to its new shape a hair past and back, never
    // thinner than the cover needs; the side rule: 300 from either side
    #[test]
    fn turn_draws_in_to_a_drop_and_flows_out() {
        let (from, to) = ((230., 36.), (36., 200.));
        assert_eq!(turn_size(0., from, to), from);
        let d = turn_size(PULL, from, to);
        assert!((d.0 - DROP).abs() < 0.01 && (d.1 - DROP).abs() < 0.01);
        let f: Vec<(f32, f32)> = (0..=100).map(|i| turn_size(TURN * i as f32 / 100., from, to)).collect();
        assert!(f.iter().all(|s| s.0.min(s.1) > 33.));
        assert!(f.iter().any(|s| s.1 > 205.)); // (a hair past)
        let end = f[100];
        assert!((end.0 - 36.).abs() < 1. && (end.1 - 200.).abs() < 2.);
        assert_eq!((side_of(100, 0, 1920, 1., 0), side_of(960, 0, 1920, 1., 0), side_of(1700, 0, 1920, 1., 0)), (-1, 0, 1));
        // (hovering at the 300 line: in at 299, and stays in at 301 and 320 till 340; out, it stays out at 301)
        let mut cur = 0;
        let seen: Vec<i8> = [299, 301, 320, 301, 299, 320, 339].iter().map(|&x| { cur = side_of(x, 0, 1920, 1., cur); cur }).collect();
        assert_eq!(seen, [-1; 7]);
        assert_eq!((side_of(341, 0, 1920, 1., -1), side_of(301, 0, 1920, 1., 0), side_of(1920 - 320, 0, 1920, 1., 1)), (0, 0, 1));
        // (let go upright with its window's middle 320 from a side, at 1x and 1.5x: it settles 12 in, both sides)
        for s in [1., 1.5] {
            let pos = 320 - (W / 2. * s) as i32;
            let (k, d) = stand_in((0 - pos) as f32 / s + 12., s);
            assert!(((pos + d) as f32 + k * s - 12. * s).abs() <= 1.);
            let pos = 1920 - 320 - (W / 2. * s) as i32;
            let (k, d) = stand_in((1920 - pos) as f32 / s - 48., s);
            assert!(((pos + d) as f32 + (k + 36.) * s - (1920. - 12. * s)).abs() <= 1.);
        }
    }

    // the drop picked up: from any shape drawn in to a round drop (corners half its narrower side), then round at rest;
    // drawn out at a fling no more than 1.4 long, its area kept; squashed a little at most as it swings back
    #[test]
    fn drop_gathers_round_and_draws_out() {
        for from in [(190., 30.), (30., 190.), (230., 36.)] {
            assert_eq!(blob_shape(0., from, 0.3), from);
            let d = blob_shape(PULL, from, 0.);
            assert!((d.0 - DROP).abs() < 0.01 && (d.1 - DROP).abs() < 0.01);
            assert_eq!(blob_shape(TURN, from, 0.), (DROP, DROP));
            let (l, w) = blob_shape(TURN, from, 9.);
            assert!(l <= 1.45 * DROP && (l * w - DROP * DROP).abs() < 0.5);
            let (l, w) = blob_shape(TURN, from, -9.);
            assert!(l >= 0.8 * DROP && w <= 1.2 * DROP);
        }
    }

    // the Edge tab's long name: at rest 1.5 s, out to its end, at rest, back, and round again — never past either end; one
    // that fits never moves
    #[test]
    fn edge_name_glides_and_rests() {
        let go = 60. / 30.;
        assert_eq!(glide(0., 2.), 0.);
        assert_eq!(glide(60., 1.), 0.);
        assert_eq!(glide(60., 1.5 + go + 1.), 60.);
        assert_eq!(glide(60., 2. * (1.5 + go) + 1.), 0.);
        assert!((0..400).map(|i| glide(60., i as f32 * 0.05)).all(|x| (0. ..=60.).contains(&x)));
    }

    // before its window's there (a slow start): a song's frames keep only their latest, never pushing its look out
    #[test]
    fn look_kept_before_window() {
        assert_eq!(HWND_.load(Relaxed), 0);
        QUEUE.lock().unwrap().clear();
        post(Msg::Look(true, false));
        for _ in 0..100 {
            post(Msg::State(None));
        }
        let q = std::mem::take(&mut *QUEUE.lock().unwrap());
        assert!(q.len() == 2 && matches!(q[0], Msg::Look(true, false)) && matches!(q[1], Msg::State(None)));
    }

    // Alt+Tab's switcher, Task View and the taskbar are passing; an app's window, a folder's window among them, is not
    #[test]
    fn switcher_is_passing() {
        assert!(passing("XamlExplorerHostIslandWindow") && passing("MultitaskingViewFrame") && passing("Shell_TrayWnd"));
        assert!(!passing("CabinetWClass") && !passing("Chrome_WidgetWin_1") && !passing(""));
    }

    // the Edge look's times: "1:11" as wide as "0:00" (Segoe UI Variable's own 1 is narrower than its other figures)
    #[test]
    fn times_tabular() {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            let f = dw.CreateTextFormat(&HSTRING::from("Segoe UI Variable Display"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 11., &HSTRING::from("en-us")).unwrap();
            let w = |s: &str| tabular(&dw, &dw.CreateTextLayout(&wide(s), &f, 400., 40.).unwrap(), s.encode_utf16().count() as u32).unwrap();
            assert!((w("-1:11") - w("-0:00")).abs() < 0.01, "{} {}", w("-1:11"), w("-0:00"));
        }
    }
}
