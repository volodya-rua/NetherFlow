// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The lyrics overlay's window: a layered, topmost, click-through window across a screen (the main one unless picked
// otherwise), drawn with Direct2D in software (as the island is, island/win.rs) on a thread of its own: the line being
// sung in its font, faint, an edge to read on any background (soft and dark unless picked otherwise; and a soft backing,
// if picked), the words lit as they're sung, a line fainter under it, each line coming and going in the overlay's
// animation — all of it as Settings and Customize picked: its size, width, alignment, gap, colours, edge, backing,
// place and screen. It never takes the focus (no activate, never the pointer: HTTRANSPARENT) but while it's moved (then
// it's dragged as a window's title is — snapped, if picked — and where it's let go is told back), is no taskbar or
// Alt+Tab window (a tool window), and redraws only as something moves: a fade, or a word's light — about 60 a second
// then, none at rest. A test run's is made off the screen and never shown (its picture, to a PNG, is the test's).

use super::{across, box_h, box_need, by_word, covers, edge_copies, exact_at, exact_of, fit, hex, light, light_as, named, order, pick, rings, rows_more, snap, spans, spot_at, spring, top_of, win_w, word_end, Cur, Dropped, Look, Msg, Rows, ANIMS, EDGES, MOVED, SOFT, SOFT_NEXT, UNDER_POINTER};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

const WM_NF: u32 = WM_APP + 1; // (the app said something: in the queue)
const WM_SCREEN: u32 = WM_APP + 2; // (the main screen changed: placed again once the change is done)
const FADE: f32 = 0.3; // (seconds: a line in or out, the window in or out)
mod looks; // (Wave, Drift, Lens, Echo and Stretch: win/looks.rs)

static HWND_: AtomicIsize = AtomicIsize::new(0);
static MOVING: AtomicBool = AtomicBool::new(false); // (being moved: the pointer is its, to drag it)
static APP: AtomicIsize = AtomicIsize::new(0); // (NetherFlow's own window, once found: app_at)
static MON: AtomicIsize = AtomicIsize::new(0); // (the screen it's on, as last placed: full_front)
static MADE: AtomicU64 = AtomicU64::new(0); // (lines laid out so far: each one's own number, for the picture of its still parts)
static QUEUE: Mutex<Vec<Msg>> = Mutex::new(Vec::new());

pub fn post(m: Msg) {
    let mut q = QUEUE.lock().unwrap();
    q.push(m);
    if HWND_.load(Relaxed) == 0 && q.len() > 64 {
        q.drain(..32); // (no window to be had: only the latest kept)
    }
    drop(q);
    let h = HWND_.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_NF, WPARAM(0), LPARAM(0));
        }
    }
}

/// The window and its messages, on a thread of its own, for as long as the app runs. `said`: what goes in the test log.
pub fn start(offscreen: bool, said: Box<dyn Fn(String) + Send>) {
    let _ = std::thread::Builder::new().name("overlay".into()).spawn(move || {
        let _ = run(offscreen, said);
    });
}

// a line laid out: its words as DirectWrite has them, where each is, and the fainter line under it
struct Line {
    cur: Cur,
    layout: IDWriteTextLayout,
    next: Option<IDWriteTextLayout>,
    w: f32,
    h: f32,
    next_w: f32,
    next_h: f32,
    spans: Option<Vec<(u32, u32)>>,
    bg: Option<Box<Line>>, // (its backing vocals: a row of their own under it, as small as the line after, lit as sung)
    born: Instant,
    id: u64,
    ntop: f32, // (how far the next line's ink reaches above its own top: DirectWrite's overhang)
}

// How each part of a line is drawn: all of it, as it moves (All); its still parts alone, to be kept as a picture —
// its backing, its words' edge, and the next line if that's clear of the words (Still) —, or its backing alone (Bare:
// Pop's, where a word's popped up); or over that picture, the parts that move (Over: the light, Pop's words, and the
// next line unless the picture has it). At rest the picture saves drawing the edge's copies every frame: drawn by the
// same code on the same cleared surface, the frame comes out exactly as All draws it.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    All,
    Still(bool),
    Bare,
    Over(bool),
}

// the picture of a line's still parts at rest, and what it was made for
struct Cache {
    key: (u64, u32, [u32; 3], (i32, i32), u32, (u32, u32), Look),
    full: ID2D1Bitmap,
    bare: Option<ID2D1Bitmap>, // (Pop, with a backing: the backing alone)
    next: bool,                // (the next line's in it)
}

struct Custom {
    coll: IDWriteFontCollection,
    family: String,
    f5: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader, // (its own copy of the file: freed once taken off the factory)
}

impl Drop for Custom {
    fn drop(&mut self) {
        unsafe {
            let _ = self.f5.UnregisterFontFileLoader(&self.loader);
        }
    }
}

struct Ui {
    hwnd: HWND,
    dc: HDC,
    dib: HBITMAP,
    bits: *mut u8,
    rt: ID2D1DCRenderTarget,
    br: ID2D1SolidColorBrush,
    layer: ID2D1Layer, // (Outline's copies drawn together in it: edge())
    dw: IDWriteFactory,
    wic: IWICImagingFactory,
    said: Box<dyn Fn(String)>,
    offscreen: bool,
    look: Look,
    font: Option<Custom>,
    scale: f32,
    win: (f32, f32),    // (its size in its own units)
    px: (i32, i32),     // (and in pixels: the surface's)
    pos: (i32, i32),
    at: (i32, i32), // (where it is on the screen — a test run's too, which is off it)
    cur: Option<Line>,
    prev: Option<(Line, Instant)>,
    rows: Rows,                         // (Customize's for its lines: long ones, in turn, other scripts, two colours)
    wait: Option<Line>,                 // (in turn: the line coming, waiting on the other row)
    gone: Option<(Line, Instant, f32)>, // (in turn: one that waited and wasn't sung, going out — its row's top)
    flip: bool,                         // (in turn: the sung line on the lower row)
    prev_top: f32,                      // (in turn: the top of the row the line before was sung on)
    faces: RefCell<Vec<(&'static str, Option<Custom>)>>, // (other scripts' faces, each loaded once: Overlay other scripts)
    tall: f32,                          // (their room: the box grown for a line in a taller face — fit_faces())
    faced: f32,                         // (in turn: the tallest line in them, a row's room)
    vis: (f32, Instant, f32), // (how visible it was, since when, where it's going: 0 or 1)
    shown: bool,
    clock: (f64, Instant, bool),
    col: [f32; 3],
    timer: bool,
    moving: bool,
    real: bool, // (a line of the song's out: not the words shown while it's moved)
    mon: isize, // (the screen it's on)
    dropped: Option<(isize, (u32, u32), (i32, i32), (i32, i32))>, // (where it was last let go: the screen, its exact place there, its size, its top left)
    dragging: bool,                          // (in Windows' own loop for a drag)
    placed: ((i32, i32), (i32, i32), isize), // (where it was last placed, as the log said it)
    room: (f32, f32), // (the words' room across the window: its left and width — the whole window but for a strip across the screen)
    npx: (i32, i32),  // (the size in pixels of a window as wide as that room: its place's)
    lh: (f32, f32),   // (the line's and the next line's height as laid out: box_need)
    lh0: f32,         // (and the line's in its font, as measure() laid it out before a taller line grew lh: its rows' room as placed)
    ptr: (f32, Instant, f32), // (how much of its ink it keeps under the pointer, since when, where it's going: Overlay pointer fade)
    fake: Option<(f32, f32)>, // (the tests' pointer: that share of the way across and down it)
    over: bool,               // (the pointer over its words, as last looked)
    watch: bool,              // (the pointer looked at, a few times a second)
    cache: RefCell<Option<Cache>>,
    direct: bool, // (every part drawn as it moves, the picture not used: the tests' check that both come out the same)
    used: bool,   // (the last frame drawn over the picture)
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f))) // (a message inside another's handling: let be, as the island's)
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// grown `s` times and turned `deg` about `c`, then moved by `d`
fn turn(s: f32, deg: f32, c: (f32, f32), d: (f32, f32)) -> Matrix3x2 {
    let (sn, cs) = deg.to_radians().sin_cos();
    let (m11, m12, m21, m22) = (s * cs, s * sn, -s * sn, s * cs);
    Matrix3x2 { M11: m11, M12: m12, M21: m21, M22: m22, M31: c.0 - (c.0 * m11 + c.1 * m21) + d.0, M32: c.1 - (c.0 * m12 + c.1 * m22) + d.1 }
}

// a, then b
fn then(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        M11: a.M11 * b.M11 + a.M12 * b.M21,
        M12: a.M11 * b.M12 + a.M12 * b.M22,
        M21: a.M21 * b.M11 + a.M22 * b.M21,
        M22: a.M21 * b.M12 + a.M22 * b.M22,
        M31: a.M31 * b.M11 + a.M32 * b.M21 + b.M31,
        M32: a.M31 * b.M12 + a.M32 * b.M22 + b.M32,
    }
}

// the words shown while it's moved and no line is out
fn sample() -> Cur {
    Cur { text: "Drag the lyrics where you want them".into(), next: "Done in Settings when it's right".into(), ..Default::default() }
}

// a screen: its rectangle, its work area (less the taskbar), whether it's the main one, Windows' number for it
// (\\.\DISPLAY<n>)
struct Scr {
    mon: HMONITOR,
    r: RECT,
    work: RECT,
    main: bool,
    n: u32,
}

fn rect4(r: &RECT) -> (i32, i32, i32, i32) {
    (r.left, r.top, r.right, r.bottom)
}

// a screen's own word for itself
unsafe fn info(mon: HMONITOR) -> Option<Scr> {
    let mut mi = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
    GetMonitorInfoW(mon, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool().then(|| {
        let n = String::from_utf16_lossy(&mi.szDevice).chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(u32::MAX);
        let m = mi.monitorInfo;
        Scr { mon, r: m.rcMonitor, work: m.rcWork, main: m.dwFlags & MONITORINFOF_PRIMARY != 0, n }
    })
}

// the screens there are (none found: the main one)
unsafe fn screens() -> Vec<Scr> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> windows::core::BOOL {
        (*(l.0 as *mut Vec<HMONITOR>)).push(m);
        TRUE
    }
    let mut ms: Vec<HMONITOR> = Vec::new();
    let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut ms as *mut Vec<HMONITOR> as isize));
    let all: Vec<Scr> = ms.into_iter().filter_map(|m| info(m)).collect();
    if all.is_empty() {
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        return vec![info(m).unwrap_or(Scr { mon: m, r: RECT { right: 1920, bottom: 1080, ..Default::default() }, work: RECT { right: 1920, bottom: 1080, ..Default::default() }, main: true, n: 1 })];
    }
    all
}

// a window of NetherFlow's own that's shown and isn't a tool window (as this one and the island are): its main window
unsafe fn ours(h: HWND) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid)) != 0 && pid == std::process::id() && IsWindowVisible(h).as_bool() && GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize == 0 && GetWindow(h, GW_OWNER).is_err()
}

// the screen NetherFlow's own window is on (minimised: where it was), as a place in `all`; none while it's hidden
unsafe fn app_at(all: &[Scr]) -> Option<usize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        if ours(h) {
            *(l.0 as *mut isize) = h.0 as isize;
            return FALSE;
        }
        TRUE
    }
    let mut h = APP.load(Relaxed);
    if h == 0 || !ours(HWND(h as *mut _)) {
        h = 0;
        let _ = EnumWindows(Some(each), LPARAM(&mut h as *mut isize as isize));
        APP.store(h, Relaxed);
    }
    let m = (h != 0).then(|| MonitorFromWindow(HWND(h as *mut _), MONITOR_DEFAULTTONEAREST))?;
    all.iter().position(|s| s.mon == m)
}

/// A game or a video full screen in front of the overlay's screen, by Windows' own word (Overlay over full screen): another
/// app's window in front over the whole of that screen — full screen or borderless —, never the desktop, the system's own
/// on the way between two apps, or a window maximized with its title bar (as the island's game_front)
pub fn full_front() -> bool {
    unsafe {
        let f = GetForegroundWindow();
        let mut pid = 0;
        if f.is_invalid() || GetWindowThreadProcessId(f, Some(&mut pid)) == 0 || pid == std::process::id() {
            return false;
        }
        let mut c = [0u16; 64];
        let n = GetClassNameW(f, &mut c).max(0) as usize;
        let class = String::from_utf16_lossy(&c[..n]);
        let passing = ["XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "TaskSwitcherWnd", "ForegroundStaging", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "WorkerW"];
        if passing.contains(&class.as_str()) || IsZoomed(f).as_bool() && GetWindowLongPtrW(f, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
            return false;
        }
        let mon = HMONITOR(MON.load(Relaxed) as *mut _);
        let mon = if mon.is_invalid() { MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST) } else { mon };
        let mut r = RECT::default();
        GetWindowRect(f, &mut r).is_ok() && info(mon).is_some_and(|s| covers(rect4(&r), rect4(&s.r)))
    }
}

// Overlay letter spacing: `share` of the letters' size `size` between each two, half before each letter and half after
// so the line keeps its middle; none, as laid out
unsafe fn track(l: &IDWriteTextLayout, n: u32, size: f32, share: f32) {
    if share != 0. {
        if let Ok(l1) = l.cast::<IDWriteTextLayout1>() {
            let t = size * share / 2.;
            let _ = l1.SetCharacterSpacing(t, t, 0., DWRITE_TEXT_RANGE { startPosition: 0, length: n });
        }
    }
}

unsafe fn custom(dw: &IDWriteFactory, data: &[u8]) -> Option<Custom> {
    let f5: IDWriteFactory5 = dw.cast().ok()?;
    let loader = f5.CreateInMemoryFontFileLoader().ok()?;
    f5.RegisterFontFileLoader(&loader).ok()?;
    let got = (|| {
        let file = loader.CreateInMemoryFontFileReference(&f5, data.as_ptr().cast(), data.len() as u32, None::<&windows::core::IUnknown>).ok()?;
        let sb = f5.CreateFontSetBuilder().ok()?;
        sb.AddFontFile(&file).ok()?;
        let coll = f5.CreateFontCollectionFromFontSet(&sb.CreateFontSet().ok()?).ok()?;
        let names = coll.GetFontFamily(0).ok()?.GetFamilyNames().ok()?;
        let n = names.GetStringLength(0).ok()? as usize;
        let mut buf = vec![0u16; n + 1];
        names.GetString(0, &mut buf).ok()?;
        Some((coll.cast().ok()?, String::from_utf16_lossy(&buf[..n])))
    })();
    match got {
        Some((coll, family)) => Some(Custom { coll, family, f5, loader }),
        None => {
            let _ = f5.UnregisterFontFileLoader(&loader);
            None
        }
    }
}

// a layout's rows shown (none past its height where it's cut, nor the empty one cut words leave): each one's top, height
// and first letter (in UTF-16 units)
unsafe fn rows(l: &IDWriteTextLayout) -> Vec<(f32, f32, u32)> {
    let mut n = 0u32;
    let _ = l.GetLineMetrics(None, &mut n);
    let mut lm = vec![DWRITE_LINE_METRICS::default(); n as usize];
    if n == 0 || l.GetLineMetrics(Some(&mut lm), &mut n).is_err() {
        return vec![];
    }
    let (mut top, mut at, max) = (0f32, 0u32, l.GetMaxHeight());
    lm.iter()
        .map(|m| {
            let r = (top, m.height, at);
            (top, at) = (top + m.height, at + m.length);
            r
        })
        .take_while(|r| r.0 == 0. || (r.1 > 0. && r.0 + r.1 <= max + 0.5))
        .collect()
}

// Overlay long lines › Wrap onto two rows, on a line laid out `size` big (`n` letters, in UTF-16 units) in a room `max`
// wide: None when it fits on one row; else on two — as big as two rows of it allow, down to fit()'s 55 % (past that
// cut, as one row is) —, each row aligned `align`: its size, width (its wider row's) and height
unsafe fn wrap_rows(l: &IDWriteTextLayout, n: u32, size: f32, spacing: f32, max: f32, align: DWRITE_TEXT_ALIGNMENT) -> Option<(f32, f32, f32)> {
    l.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP).ok()?;
    l.SetMaxWidth(max).ok()?;
    let mut m = DWRITE_TEXT_METRICS::default();
    l.GetMetrics(&mut m).ok()?;
    if m.lineCount < 2 {
        return None;
    }
    let mut s = size;
    while m.lineCount > 2 && s > size * 0.55 {
        s = (s * 0.95).max(size * 0.55);
        l.SetFontSize(s, DWRITE_TEXT_RANGE { startPosition: 0, length: n }).ok()?;
        track(l, n, s, spacing); // (its letters spaced as picked, at this size)
        l.GetMetrics(&mut m).ok()?;
    }
    let h: f32 = rows(l).iter().take(2).map(|r| r.1).sum();
    if m.lineCount > 2 {
        l.SetMaxHeight(h + 0.5).ok()?; // (cut past its second row)
    }
    l.SetTextAlignment(align).ok()?;
    let (w, lines) = ((m.width.ceil() + 1.).min(max), m.lineCount);
    l.SetMaxWidth(w).ok()?; // (as wide as its wider row, so each is aligned in it)
    l.GetMetrics(&mut m).ok()?;
    if m.lineCount != lines {
        l.SetMaxWidth(max).ok()?;
        return Some((s, max, h));
    }
    Some((s, w, h))
}

impl Ui {
    fn say(&self, s: String) {
        (self.said)(s);
    }

    // the lyrics' own font for words in Latin letters (and the like); other scripts the system's, which has them
    fn format(&self, size: f32, text: &str) -> Option<IDWriteTextFormat> {
        unsafe {
            let own = self.own_font(text);
            let (fam, coll, weight) = match own {
                Some(c) => (c.family.as_str(), Some(&c.coll), DWRITE_FONT_WEIGHT_NORMAL),
                None => ("Segoe UI Variable Display", None, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            };
            // (Overlay weight: today's as above, else the one picked — a face without it made so by DirectWrite)
            let weight = [weight, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_WEIGHT_BOLD][(self.look.weight as usize).min(3)];
            let f = self.dw.CreateTextFormat(&HSTRING::from(fam), coll, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &HSTRING::from("en-us")).ok()?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            // (a line read right to left runs right to left, a Latin word inside in its place; trailing is then the left edge, where draw() puts it)
            if crate::fonts::rtl(text) {
                let _ = f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
                let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
            }
            let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, self.dw.CreateEllipsisTrimmingSign(&f).ok().as_ref());
            Some(f)
        }
    }

    // a line laid out at `size` (the lines Settings' size sets), shrunk to stay on the window, trimmed past that — its
    // letters spaced as picked, at every size the same share of it
    fn layout(&self, text: &str, size: f32, max: f32, shrink: bool) -> Option<(IDWriteTextLayout, f32, f32)> {
        unsafe {
            let l = self.dw.CreateTextLayout(&wide(text), &self.format(size, text)?, 10000., size * 2.).ok()?;
            let n = text.encode_utf16().count() as u32;
            track(&l, n, size, self.look.spacing);
            let mut m = DWRITE_TEXT_METRICS::default();
            self.script_faces(&l, text);
            l.GetMetrics(&mut m).ok()?;
            if shrink {
                let s = fit(size, m.widthIncludingTrailingWhitespace, max);
                if s != size {
                    l.SetFontSize(s, DWRITE_TEXT_RANGE { startPosition: 0, length: text.encode_utf16().count() as u32 }).ok()?;
                    track(&l, n, s, self.look.spacing);
                }
            }
            l.SetMaxWidth(max).ok()?;
            l.GetMetrics(&mut m).ok()?;
            Some((l, m.widthIncludingTrailingWhitespace, m.height))
        }
    }

    fn make(&self, cur: Cur) -> Option<Line> {
        let (size, max) = (self.look.size, self.room.1 - 120.);
        // (All capitals: laid out in capitals, its words' times as they were; Whole line: no word light, lit whole)
        let up = |s: &str| if self.look.caps { s.to_uppercase() } else { s.to_string() };
        let (text, under) = (up(&cur.text), up(&cur.next));
        let (layout, w, h) = self.line(&text, size, max)?; // (on two rows where it's too long and that's picked)
        let next = if cur.next.is_empty() || !self.look.next { None } else { self.layout(&under, size * self.look.small, max, true) };
        let words: Vec<(String, f64, f64)> = cur.words.iter().map(|w| (up(&w.0), w.1, w.2)).collect();
        let sp = spans(&text, &words).filter(|_| !cur.words.is_empty() && by_word(self.look.light));
        let ntop = next.as_ref().and_then(|n| unsafe { n.0.GetOverhangMetrics() }.ok()).map_or(1e6, |o| o.top); // (not known: never clear)
        let bg = self.bg_row(&cur, max);
        let id = MADE.fetch_add(1, Relaxed);
        Some(Line { next_w: next.as_ref().map_or(0., |n| n.1), next_h: next.as_ref().map_or(0., |n| n.2), next: next.map(|n| n.0), spans: sp, bg, layout, w, h, cur, born: Instant::now(), id, ntop })
    }

    // a line's backing vocals as a line of their own (none while they're hidden, or it has none), each word lit as it's
    // sung — the line's own way: in capitals with it, lit word by word or whole as it is
    fn bg_row(&self, cur: &Cur, max: f32) -> Option<Box<Line>> {
        let first = cur.bg.first()?;
        let up = |s: &str| if self.look.caps { s.to_uppercase() } else { s.to_string() };
        let text = cur.bg.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ");
        let (layout, w, h) = self.layout(&up(&text), self.look.size * self.look.small, max, true)?;
        let words: Vec<(String, f64, f64)> = cur.bg.iter().map(|w| (up(&w.0), w.1, w.2)).collect();
        let sp = spans(&up(&text), &words).filter(|_| by_word(self.look.light));
        let row = Cur { t: first.1, end: cur.bg.last().map_or(f64::NAN, |w| w.2), words: cur.bg.clone(), text, ..Default::default() };
        Some(Box::new(Line { cur: row, layout, next: None, w, h, next_w: 0., next_h: 0., spans: sp, bg: None, born: Instant::now(), id: MADE.fetch_add(1, Relaxed), ntop: 1e6 }))
    }

    // the lines' heights at this look's size as DirectWrite lays them out (box_need): told before it's placed
    fn measure(&mut self) {
        let h = |s: f32| self.layout("Ag", s, 1e4, false).map_or(s * 1.3, |l| l.2);
        self.lh = (h(self.look.size), h(self.look.size * self.look.small));
        self.lh0 = self.lh.0;
    }

    // a line `w` wide's left and right edges across the window, as aligned in the words' room
    fn across(&self, w: f32) -> (f32, f32) {
        let (l, r) = across(self.room.1, w, self.look.align);
        (self.room.0 + l, self.room.0 + r)
    }

    // the lyrics' own font for a line: for words in Latin letters (and the like) — every line with Overlay other scripts
    // › The app's own (its other scripts' runs then in their own faces: script_faces()) —; none: the system's
    fn own_font(&self, text: &str) -> Option<&Custom> {
        self.font.as_ref().filter(|_| self.rows.faces.is_some() || crate::fonts::script(text).is_none())
    }

    // Overlay other scripts › The app's own: each run of another script in the face the lyrics draw it in; a script the
    // app has none for left to the system's
    unsafe fn script_faces(&self, l: &IDWriteTextLayout, text: &str) {
        let Some(faces) = self.rows.faces else { return };
        for (sc, start, length) in crate::fonts::runs(text) {
            let range = DWRITE_TEXT_RANGE { startPosition: start, length };
            if let Some(name) = faces[sc as usize] {
                self.face(name, |c| {
                    let _ = l.SetFontCollection(&c.coll, range);
                    let _ = l.SetFontFamilyName(&HSTRING::from(c.family.as_str()), range);
                });
            }
        }
    }

    // a face of the app's, in a collection of its own: loaded the first time, kept while it runs
    fn face<R>(&self, name: &'static str, f: impl FnOnce(&Custom) -> R) -> Option<R> {
        let mut all = self.faces.borrow_mut();
        if !all.iter().any(|x| x.0 == name) {
            let c = crate::fonts::opened(name).and_then(|d| unsafe { custom(&self.dw, (*d.font).as_ref()) });
            all.push((name, c));
        }
        all.iter().find(|x| x.0 == name).and_then(|x| x.1.as_ref()).map(f)
    }

    // the faces a line is drawn in, as the log says them: its font's, then each other script's own ("system" where the
    // app has none)
    fn face_log(&self, text: &str) -> String {
        let mut v = vec![self.own_font(text).map_or("Segoe UI Variable Display".to_string(), |c| c.family.clone())];
        for (sc, _, _) in self.rows.faces.map_or(vec![], |_| crate::fonts::runs(text)) {
            let f = self.rows.faces.and_then(|f| f[sc as usize]).and_then(|n| self.face(n, |c| c.family.clone())).unwrap_or_else(|| "system".into());
            if !v.contains(&f) {
                v.push(f);
            }
        }
        v.join(" + ")
    }

    // the sung line laid out: on two rows where it's too long for one and Overlay long lines says so, else as ever
    fn line(&self, text: &str, size: f32, max: f32) -> Option<(IDWriteTextLayout, f32, f32)> {
        self.two_rows(text, size, max).or_else(|| self.layout(text, size, max, true))
    }

    // Overlay long lines › Wrap onto two rows: a line too long for its room at its size, on two rows (wrap_rows), each
    // aligned as the lines are — the other way round in a line read right to left
    fn two_rows(&self, text: &str, size: f32, max: f32) -> Option<(IDWriteTextLayout, f32, f32)> {
        if !self.rows.wrap {
            return None;
        }
        unsafe {
            let l = self.dw.CreateTextLayout(&wide(text), &self.format(size, text)?, max, 1e6).ok()?;
            let n = text.encode_utf16().count() as u32;
            track(&l, n, size, self.look.spacing);
            self.script_faces(&l, text);
            let (a, rtl) = (self.look.align, crate::fonts::rtl(text));
            let (lead, trail) = if rtl { (DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_ALIGNMENT_LEADING) } else { (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING) };
            let align = if a < 0.25 { lead } else if a > 0.75 { trail } else { DWRITE_TEXT_ALIGNMENT_CENTER };
            let (_, w, h) = wrap_rows(&l, n, size, self.look.spacing, max, align)?;
            Some((l, w, h))
        }
    }

    // in turn: the top of the sung line's row (the lower one's: slot()); else the top
    fn top(&self) -> f32 {
        if self.rows.turn && self.flip {
            self.slot()
        } else {
            0.
        }
    }

    // in turn: how far down the lower row is — the sung line's room (two rows, wrapped), its backing vocals' and the gap
    fn slot(&self) -> f32 {
        ((if self.rows.wrap { 2. } else { 1. }) * self.lh.0).max(self.faced) + self.look.gap + super::bg_h(&self.look)
    }

    // Overlay other scripts › The app's own: a face taller than the lyrics' font (Nastaliq's about twice as tall) — the box
    // grown once a line needs it, to hold that line and the one under it (in turn: both rows, each as tall as the tallest
    // line yet), and kept so till the lines are laid out afresh or it's out of sight (kick()). (Once 3A's measured heights
    // are in, they do this.) It grows downward, every line where it was (place(), top_of()); where it must go up to stay
    // on the screen (or keeps its exact place there in proportion), the lines going out stay where they were.
    fn fit_faces(&mut self) {
        if self.rows.faces.is_none() || self.dragging {
            return;
        }
        self.faced = [self.cur.as_ref(), self.wait.as_ref()].iter().flatten().fold(self.faced, |m, l| m.max(l.h));
        let Some(l) = &self.cur else { return };
        let words = if self.rows.turn { self.slot() + self.faced } else { l.h + l.next.as_ref().map_or(0., |_| self.look.gap + l.next_h) };
        let more = 12. + words + 4. - self.win.1;
        if more > 0.5 {
            self.tall += more;
            let top = self.at.1;
            self.place();
            let up = (top - self.at.1) as f32 / self.scale; // (how far its top went up: to stay on the screen, or at its exact place)
            self.prev_top += up;
            if let Some(g) = &mut self.gone {
                g.2 += up;
            }
        }
    }

    fn now(&self) -> f64 {
        self.clock.0 + if self.clock.2 { self.clock.1.elapsed().as_secs_f64() } else { 0. }
    }

    fn vis_now(&self) -> f32 {
        let (from, at, to) = self.vis;
        from + (to - from) * smooth(at.elapsed().as_secs_f32() / FADE)
    }

    fn set_vis(&mut self, to: f32) {
        if self.vis.2 != to {
            self.vis = (self.vis_now(), Instant::now(), to);
        }
    }

    // how much of its ink it keeps now under the pointer (Overlay pointer fade: going there in a fade, as it comes and goes)
    fn ptr_now(&self) -> f32 {
        let (from, at, to) = self.ptr;
        let t = at.elapsed().as_secs_f32() / FADE;
        if t >= 1. { to } else { from + (to - from) * smooth(t) }
    }

    // the pointer over its words or not (the tests' own, or Windows' — never read in a test run), a few times a second
    // while it's out and Overlay pointer fade is On: it fades to UNDER_POINTER while it is, back as it goes. True: it
    // changed
    fn point(&mut self) -> bool {
        let over = self.look.pointer && self.shown && !self.moving && self.hit(self.pointer());
        if over == self.over {
            return false;
        }
        self.over = over;
        self.ptr = (self.ptr_now(), Instant::now(), if over { UNDER_POINTER } else { 1. });
        self.say(format!("overlay pointer {}", over as u8));
        true
    }

    // where the pointer is, in the window's own units
    fn pointer(&self) -> Option<(f32, f32)> {
        if let Some((fx, fy)) = self.fake {
            return Some((fx * self.win.0, fy * self.win.1));
        }
        let mut p = POINT::default();
        (!self.offscreen && unsafe { GetCursorPos(&mut p) }.is_ok()).then(|| ((p.x - self.pos.0) as f32 / self.scale, (p.y - self.pos.1) as f32 / self.scale))
    }

    // a place over its words (and their backing): the line's, the next one's
    fn hit(&self, p: Option<(f32, f32)>) -> bool {
        let (Some((x, y)), Some(l)) = (p, &self.cur) else { return false };
        let lk = &self.look;
        let wait = self.wait.as_ref().filter(|_| self.rows.turn);
        let w = l.w.max(l.next_w).max(l.bg.as_ref().map_or(0., |b| b.w)).max(wait.map_or(0., |w| w.w));
        let (left, right) = if lk.backing && lk.shape == 3 { (0., self.win.0) } else { self.across(w) };
        let room = if lk.backing { lk.pad + 8. } else { 6. };
        let bottom = 12. + self.top() + l.h + l.bg.as_ref().map_or(0., |b| 0.5 * lk.gap + b.h) + if l.next.is_some() { lk.gap + l.next_h } else { 0. };
        let bottom = wait.map_or(bottom, |w| bottom.max(12. + self.slot() + w.h));
        x >= left - room && x <= right + room && y >= 12. - room.min(10.) && y <= bottom + room.min(10.)
    }

    // the window's size and place for what's picked: as wide as Overlay width says, on the screen Overlay screen picks,
    // across its middle near its top, middle or bottom — or at its exact place there (exactly where it was let go, while
    // that's the place picked) —; or, kept so by an older version, its middle at the spot, on the screen there (that
    // spot then told back once as its exact place, to be kept so)
    fn place(&mut self) {
        unsafe {
            let all = screens();
            let list: Vec<(bool, u32)> = all.iter().map(|s| (s.main, s.n)).collect();
            let app = if self.look.screen == 1 { app_at(&all) } else { None };
            let old = self.look.spot.filter(|_| self.look.place == 3);
            let i = match old {
                Some((x, y)) => {
                    let m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY);
                    all.iter().position(|s| s.mon == m).unwrap_or_else(|| pick(&list, 0, None))
                }
                None => pick(&list, self.look.screen, app),
            };
            let (mon, r) = (all[i].mon, rect4(&all[i].r));
            let mut dpi = (0u32, 0u32);
            let k = if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi.0, &mut dpi.1).is_ok() && dpi.0 > 0 { dpi.0 } else { GetDpiForWindow(self.hwnd) };
            let k = (k as f32 / 96.).max(1.);
            let (mw, mh) = (((r.2 - r.0) as f32 / k).max(640.), ((r.3 - r.1) as f32 / k).max(480.));
            // (its rows' room — a line on two rows, lines in turn: the box grown, from its top or its bottom as placed —,
            // each row as tall as its font's; its lines' own heights, where they need more room than that — another
            // script's —, and taller faces' room: the window grown downward, placed as it was, as far as it stays whole
            // above the taskbar: top_of(), fit_faces())
            let bg = super::bg_h(&self.look) * if self.rows.turn { 2. } else { 1. }; // (in turn: under either row)
            let (w, h) = (win_w(mw, self.look.width), box_h(&self.look) + bg + rows_more(&self.rows, self.lh0, self.look.size * self.look.small * 1.3));
            let hh = h.max(box_need(&self.look, self.lh.0, self.lh.1) + bg + rows_more(&self.rows, self.lh.0, self.lh.1)) + self.tall;
            let px = ((w * k).ceil() as i32, (hh * k).ceil() as i32);
            let at = (self.look.at.0 * 100.).round() as u32;
            let at = (at, (self.look.at.1 * 100.).round() as u32);
            self.at = match (old, self.look.place) {
                (Some(c), _) => spot_at(c, r, px),
                (None, 3) => match self.dropped {
                    Some((m, a, size, pos)) if (m, a, size) == (mon.0 as isize, at, px) => pos,
                    _ => exact_at(self.look.at, r, px),
                },
                _ => {
                    let wk = &all[i].work; // (the screen's room for windows: above the taskbar)
                    let work = ((wk.top - r.1) as f32 / k, (wk.bottom - r.1) as f32 / k);
                    (r.0 + ((r.2 - r.0) - px.0) / 2, r.1 + (top_of(self.look.place, mh, h, hh - h, work) * k) as i32)
                }
            };
            // (Strip across the screen: the window the whole screen wide, the words' room where the window would be)
            let strip = self.look.backing && self.look.shape == 3 && !self.moving;
            let (pos, wpx) = if strip { ((r.0, self.at.1), (r.2 - r.0, px.1)) } else { (self.at, px) };
            self.pos = if self.offscreen { (-4000, -4000) } else { pos };
            let _ = SetWindowPos(self.hwnd, None, self.pos.0, self.pos.1, wpx.0, wpx.1, SWP_NOACTIVATE | SWP_NOZORDER);
            if (wpx, k) != (self.px, self.scale) || self.dib.is_invalid() {
                (self.win, self.px, self.scale) = ((if strip { wpx.0 as f32 / k } else { w }, hh), wpx, k);
                let _ = self.resurface();
            }
            (self.room, self.npx) = (if strip { ((self.at.0 - r.0) as f32 / k, w) } else { (0., self.win.0) }, px);
            self.mon = mon.0 as isize;
            MON.store(self.mon, Relaxed);
            if (self.at, wpx, self.mon) != self.placed {
                self.placed = (self.at, wpx, self.mon);
                let nth = order(&list).iter().position(|&j| j == i).unwrap_or(0) + 1;
                let strip = if strip { format!(" | strip {}", wpx.0) } else { String::new() };
                self.say(format!("overlay placed {},{} | {}x{} | screen {nth} of {}{strip}", self.at.0, self.at.1, px.0, px.1, all.len()));
            }
            if old.is_some() && named(&list, i, self.look.screen, app).is_some() {
                if let Some(d) = self.keep(self.at, mon) {
                    self.say(format!("overlay kept as {d}"));
                }
            }
        }
    }

    // let go with its top left at `pos` on screen `mon` (or an older version's spot, there): kept from now on as its
    // exact place on that screen — remembered too, so it stays exactly there while that's the place picked —, or on a
    // screen past the third as its middle by the pixels; told back to the app to keep. None: that screen's gone.
    unsafe fn keep(&mut self, pos: (i32, i32), mon: HMONITOR) -> Option<Dropped> {
        let all = screens();
        let list: Vec<(bool, u32)> = all.iter().map(|s| (s.main, s.n)).collect();
        let i = all.iter().position(|s| s.mon == mon)?;
        let app = if self.look.screen == 1 { app_at(&all) } else { None };
        let d = match named(&list, i, self.look.screen, app) {
            Some(scr) => {
                let (x, y) = exact_of(pos, rect4(&all[i].r), self.npx);
                self.dropped = Some((mon.0 as isize, (x, y), self.npx, pos));
                (self.look.screen, self.look.at, self.look.spot) = (scr, (x as f32 / 100., y as f32 / 100.), None);
                Dropped::At(scr, x, y)
            }
            None => {
                let c = (pos.0 + self.npx.0 / 2, pos.1 + self.npx.1 / 2);
                self.look.spot = Some(c);
                Dropped::Px(c.0, c.1)
            }
        };
        self.look.place = 3;
        *MOVED.lock().unwrap_or_else(|e| e.into_inner()) = Some(d);
        Some(d)
    }

    // the rectangle it's being dragged to, snapped onto the screen's middle lines and edges (Overlay snap: snap()), 12
    // apart at most
    fn snapped(&self, r: &mut RECT) {
        if !self.look.snap {
            return;
        }
        unsafe {
            let Some(s) = info(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST)) else { return };
            let (dx, dy) = snap(rect4(r), rect4(&s.r), rect4(&s.work), (12. * self.scale).round() as i32);
            (r.left, r.right, r.top, r.bottom) = (r.left + dx, r.right + dx, r.top + dy, r.bottom + dy);
        }
    }

    fn resurface(&mut self) -> windows::core::Result<()> {
        unsafe {
            let (ww, wh) = self.px;
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: ww, biHeight: -wh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(self.dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(self.dc, dib.into()); // (the old one out of the DC first: GDI won't delete a bitmap still in one)
            if !self.dib.is_invalid() {
                let _ = DeleteObject(self.dib.into());
            }
            (self.dib, self.bits) = (dib, bits as *mut u8);
            self.rt.BindDC(self.dc, &RECT { left: 0, top: 0, right: ww, bottom: wh })?;
            self.rt.SetDpi(96. * self.scale, 96. * self.scale);
        }
        Ok(())
    }

    // the layouts again (the size, or the font, changed)
    fn relay(&mut self) {
        let again = |ui: &Ui, l: Line| ui.make(l.cur);
        self.cur = self.cur.take().and_then(|l| again(self, l));
        self.prev = None;
        self.gone = None;
        self.waiting();
        if std::mem::take(&mut self.tall) + std::mem::take(&mut self.faced) > 0. {
            self.place(); // (the room taller faces took, made again for these lines)
        }
        self.fit_faces();
    }

    // Overlay lines in turn: the sung line alone on its row (the line after it not under it), the line after it waiting
    // on the other row, as big — all of it still to come —; none past the last line
    fn waiting(&mut self) {
        self.wait = None;
        if !self.rows.turn {
            return;
        }
        let Some(c) = &mut self.cur else { return };
        (c.next, c.next_w, c.next_h) = (None, 0., 0.);
        let next = c.cur.next.clone();
        if !next.trim().is_empty() {
            self.wait = self.make(Cur { words: vec![(next.clone(), f64::INFINITY, f64::INFINITY)], text: next, ..Default::default() });
        }
    }

    // Overlay lines in turn, as a line comes: the one waiting is sung where it waited, the next one waiting where the last
    // one was; any other (the first, a seek's) is sung on the top row, the next one under it — the ones they take the
    // place of going out where they were
    fn turn(&mut self) {
        if !self.rows.turn {
            self.prev_top = 0.;
            return;
        }
        let (was, other) = (self.top(), if self.flip { 0. } else { self.slot() });
        self.prev_top = was;
        let waited = self.wait.take();
        if matches!((&waited, &self.cur), (Some(w), Some(c)) if w.cur.text == c.cur.text) {
            if let (Some(w), Some(c)) = (&waited, &mut self.cur) {
                c.born = w.born; // (it was there: lit now, where it waited)
            }
            self.flip = !self.flip;
        } else {
            self.flip = false;
            if self.vis_now() > 0.05 {
                self.gone = waited.map(|w| (w, Instant::now(), other));
            }
        }
        self.waiting();
        self.say(format!("overlay turn {} | waiting {}", self.flip as u8, self.wait.as_ref().map_or("-", |w| w.cur.text.as_str())));
    }

    fn handle(&mut self, m: Msg) {
        match m {
            Msg::Look(l) => {
                let laid = |k: &Look| (k.size, k.next, k.small, k.spacing, k.weight, k.caps, k.light);
                let rows_align = self.rows.wrap && l.align != self.look.align; // (a line on two rows has its rows aligned in it: two_rows())
                let (again, was) = (laid(&l) != laid(&self.look) || rows_align, self.room.1);
                self.look = l;
                if !l.pointer && self.over {
                    self.point(); // (Overlay pointer fade turned Off: back as it was)
                }
                self.measure();
                self.place();
                if again || self.room.1 != was {
                    self.relay(); // (the lines' sizes, type or light, their rows' alignment, or their room, changed)
                }
                if let Some(s) = super::frost::want(l.frost && l.backing, self.hwnd, self.offscreen) {
                    self.say(s); // (Overlay frost: its window made right under this one, or taken away)
                }
                let align = if l.align < 0.25 { "left" } else if l.align > 0.75 { "right" } else { "centre" };
                let own = |c: Option<[f32; 3]>| c.map_or("same".to_string(), hex);
                let pc = |x: f32| (x * 100.).round();
                self.say(format!(
                    "overlay look {} | ink {:.2} | place {} | next {} | backing {} | white {} | size {} | width {}% | align {align} | gap {} | small {}% | sung {} | dim {}% {} | nink {}% {} | edge {} {} {} | box {} {}% {} {} | {} | {}",
                    ANIMS[(l.anim as usize).min(ANIMS.len() - 1)],
                    l.ink,
                    l.place,
                    l.next,
                    l.backing,
                    l.white,
                    l.size,
                    pc(l.width),
                    l.gap,
                    pc(l.small),
                    l.sung,
                    pc(l.dim),
                    own(l.dim_rgb),
                    pc(l.nink),
                    own(l.next_rgb),
                    EDGES[(l.edge as usize).min(EDGES.len() - 1)].to_lowercase(),
                    hex(l.edge_rgb),
                    l.edge_w,
                    l.back,
                    pc(l.see),
                    l.corner,
                    l.pad,
                    l.place_log(),
                    l.type_log()
                ));
            }
            Msg::Rows(r) => {
                let again = (r.wrap, r.turn, r.faces) != (self.rows.wrap, self.rows.turn, self.rows.faces);
                self.rows = r;
                self.flip &= r.turn;
                self.place();
                if again {
                    self.relay(); // (the lines laid out again: their rows, their faces)
                }
                let two = r.two.map_or("off".to_string(), |(a, b)| format!("{a} {b}"));
                self.say(format!("overlay lines {} | turn {} | scripts {} | two {two}", if r.wrap { "wrap" } else { "shrink" }, if r.turn { "on" } else { "off" }, if r.faces.is_some() { "own" } else { "segoe" }));
            }
            Msg::Move(on) => {
                // (the pointer its, to drag it — the words shown while no line is out —, or through it again)
                self.moving = on;
                MOVING.store(on, Relaxed);
                unsafe {
                    let (ex, t) = (GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE), WS_EX_TRANSPARENT.0 as isize);
                    SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex & !t } else { ex | t });
                }
                if on {
                    if !self.real || self.cur.is_none() {
                        self.cur = self.make(sample());
                    }
                    self.place();
                    self.set_vis(1.);
                } else if !self.real {
                    self.set_vis(0.);
                }
                if !on && self.look.backing && self.look.shape == 3 {
                    self.place(); // (moved, its strip across the screen again)
                }
                self.say(format!("overlay moving {}", on as u8));
            }
            Msg::Font(f) => {
                let old = std::mem::replace(&mut self.font, f.and_then(|(d, _)| unsafe { custom(&self.dw, &d) }));
                self.relay();
                drop(old); // (after the lines are laid out again: none still uses its font)
                let lh = self.lh;
                self.measure();
                if self.lh != lh && !self.dragging {
                    self.place(); // (its lines' heights in this font: room made for them)
                }
            }
            Msg::Clock(t, playing, col) => {
                self.clock = (t, Instant::now(), playing);
                self.col = col;
                // (on NetherFlow's screen: after its window, should that have gone to another)
                if self.look.screen == 1 && self.shown && !self.dragging && self.look.spot.is_none() {
                    let all = unsafe { screens() };
                    if unsafe { app_at(&all) }.is_some_and(|i| all[i].mon.0 as isize != self.mon) {
                        self.place();
                    }
                }
            }
            Msg::Line(None) if self.moving => {
                self.real = false;
                self.cur = self.make(sample());
            }
            Msg::Line(None) => {
                self.real = false;
                self.set_vis(0.);
            }
            Msg::Line(Some(c)) => {
                self.real = true;
                let mut up = 0.;
                if self.vis.2 == 0. || !self.shown {
                    self.place();
                }
                let line = self.make(c);
                if let Some(l) = &line {
                    let n = unsafe { rows(&l.layout) }.len().clamp(1, 2);
                    self.say(format!("overlay rows {n} | face {}", self.face_log(&l.cur.text)));
                    let under = if l.next.is_some() { l.cur.next.as_str() } else { "-" };
                    let bg = l.bg.as_ref().map_or("-".to_string(), |b| format!("{} {}", b.cur.words.len(), b.cur.text));
                    self.say(format!("overlay line {} | words {} | light {} | size {:.0}x{:.0} | next {} | under {under} | bg {bg}", l.cur.text, l.cur.words.len(), l.spans.is_some(), l.w, l.h, !l.cur.next.is_empty()));
                    // (a line taller than its font's own — another script's —: room made for it, the window grown downward;
                    // a line on two rows, each row as tall)
                    let row = l.h / n as f32;
                    if (row > self.lh.0 + 0.5 || l.next_h > self.lh.1 + 0.5) && !self.dragging {
                        self.lh = (self.lh.0.max(row), self.lh.1.max(l.next_h));
                        let top = self.at.1;
                        self.place();
                        up = (top - self.at.1) as f32 / self.scale; // (how far its top went up to stay on the screen: fit_faces())
                    }
                }
                if let Some(old) = std::mem::replace(&mut self.cur, line) {
                    if self.vis_now() > 0.05 {
                        self.prev = Some((old, Instant::now()));
                    }
                }
                self.set_vis(1.);
                self.turn();
                self.prev_top += up; // (the lines going out where they were)
                if let Some(g) = &mut self.gone {
                    g.2 += up;
                }
                self.fit_faces();
            }
            Msg::Drop((fx, fy)) => unsafe {
                // (the tests': let go with its middle there on the main screen, as if dragged — off the screen all the same)
                let s = info(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY));
                let Some(s) = s else { return };
                let (r, px) = (rect4(&s.r), self.npx);
                let c = (r.0 + ((r.2 - r.0) as f32 * fx) as i32, r.1 + ((r.3 - r.1) as f32 * fy) as i32);
                self.at = (c.0 - px.0 / 2, c.1 - px.1 / 2);
                if let Some(d) = self.keep(self.at, s.mon) {
                    self.say(format!("overlay moved {},{} | {d}", c.0, c.1));
                }
            },
            Msg::Shot(f) => {
                // (the picture is of it at rest: faded in whatever just came)
                let past = Instant::now().checked_sub(std::time::Duration::from_secs(1)).unwrap_or_else(Instant::now);
                if self.vis.2 == 1. {
                    self.vis = (1., past, 1.);
                }
                if let Some(w) = &mut self.wait {
                    (w.born, self.gone) = (past, None);
                }
                if let Some(l) = &mut self.cur {
                    l.born = past;
                }
                if let Some(p) = &mut self.prev {
                    p.1 = past;
                }
                self.ptr = (self.ptr.2, past, self.ptr.2);
                let clock = self.clock;
                self.clock = (self.now(), Instant::now(), false); // (the light where it is, while it's drawn)
                self.paint();
                let ok = self.shot(&f).is_ok();
                if let Some(s) = super::frost::said(self.shown) {
                    self.say(s); // (Overlay frost: its boxes as this picture's backing has them)
                }
                // (and drawn again without the picture of its still parts: the same to the pixel, or how many aren't; how
                // long each took)
                let same = if self.used && !self.bits.is_null() {
                    let n = (self.px.0 * self.px.1 * 4) as usize;
                    let a = unsafe { std::slice::from_raw_parts(self.bits, n) }.to_vec();
                    self.direct = true;
                    let t = Instant::now();
                    self.paint();
                    let all = t.elapsed().as_secs_f64() * 1000.;
                    self.direct = false;
                    let b = unsafe { std::slice::from_raw_parts(self.bits, n) };
                    let diff = a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x != y).count();
                    let t = Instant::now();
                    self.paint();
                    let over = t.elapsed().as_secs_f64() * 1000.;
                    let same = if diff == 0 { "same".to_string() } else { format!("{diff} px differ") };
                    format!(" | still {same} | {over:.1} ms over it, {all:.1} ms all of it")
                } else {
                    String::new()
                };
                self.clock = clock;
                self.say(format!("overlay shot {} {} | {}x{} | at {},{}{same}", if ok { "ok" } else { "failed" }, f, self.px.0, self.px.1, self.pos.0, self.pos.1));
            }
            Msg::Point(p) => {
                self.fake = p;
                self.point();
            }
        }
    }

    // where the light has got to on a line, as places across it: lit up to the first, dim from the second — one place
    // with a sharp edge —, and the fade's two ends between them (Overlay sweep edge Soft) (None: the whole line is lit) —
    // across each word in the line's direction: leftward in a line read right to left; each word whole as it starts,
    // word by word (Overlay highlight)
    fn lit_x(&self, l: &Line, left: f32) -> Option<(f32, f32, f32, f32)> {
        let sp = l.spans.as_ref()?;
        let at = |p: u32, end: bool| unsafe {
            let (mut x, mut y, mut m) = (0f32, 0f32, DWRITE_HIT_TEST_METRICS::default());
            let _ = l.layout.HitTestTextPosition(p, end.into(), &mut x, &mut y, &mut m);
            x
        };
        let rtl = crate::fonts::rtl(&l.cur.text);
        Some(match light_as(self.look.light, &l.cur.words, l.cur.end, self.now()) {
            None if rtl => (left + l.w + 40., left + l.w + 40., 0., 0.),
            None => (left - 40., left - 40., 0., 0.),
            Some((i, f)) => {
                // (the word's two edges in the line's order, so a word of the other direction never dims while sung)
                let (s, n) = sp[i];
                let (a, b) = (at(s, false), at(s + n - 1, true));
                let (p, q) = if rtl { (a.max(b), a.min(b)) } else { (a.min(b), a.max(b)) };
                if !self.look.soft {
                    let x = left + p + (q - p) * f;
                    (x, x, x, x)
                } else {
                    // (a soft edge as the song page's lyrics have it: a fifth of the word wide — a quarter of the line's size
                    // at least —, the word dim as it starts and lit as it ends; the fade on that word alone, the words
                    // before it lit and those after it dim)
                    let soft = (0.18 * (q - p).abs()).max(0.25 * l.h / 1.3) * if rtl { -1. } else { 1. };
                    let x = left + p - soft + (q - p + soft) * f;
                    let word = |v: f32| v.clamp(left + p.min(q), left + p.max(q));
                    (word(x), word(x + soft), x, x + soft)
                }
            }
        })
    }

    // the words' edge under them (Overlay text edge, its colour and width): edge_copies()'s copies, each drawn by `text`
    // moved by its offset — `soft`, `share`: the line's own soft edge —; Outline's in a layer, at the words' strength
    unsafe fn edge(&self, a: f32, soft: &[(f32, f32)], share: f32, text: impl Fn(f32, f32)) {
        let (copies, layer) = edge_copies(self.look.edge, self.look.edge_w, soft, share);
        let c = self.look.edge_rgb;
        if layer {
            let all = D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 };
            self.rt.PushLayer(&D2D1_LAYER_PARAMETERS { contentBounds: all, maskTransform: Matrix3x2::identity(), opacity: a, ..Default::default() }, &self.layer);
        }
        for (dx, dy, k) in copies {
            self.br.SetColor(&rgba(c[0], c[1], c[2], if layer { k } else { k * a }));
            text(dx, dy);
        }
        if layer {
            self.rt.PopLayer();
        }
    }

    // Outline and Shadow from the words' own shapes (shape.rs): `t` laid out with its top left at `at`. False for the
    // other edges, or a line whose shapes couldn't be had: its copies then (edge())
    unsafe fn shaped(&self, t: &IDWriteTextLayout, at: (f32, f32), a: f32) -> bool {
        super::shape::edge(&self.rt, &self.br, &self.look, self.scale, t, at, a)
    }

    // the line's words' edge between `cut` across and `band` down, moved `ox` across (Overlay text edge)
    unsafe fn line_edge(&self, l: &Line, x: f32, y: f32, a: f32, cut: (f32, f32), band: (f32, f32), ox: f32) {
        let (rt, br) = (&self.rt, &self.br);
        rt.PushAxisAlignedClip(&D2D_RECT_F { left: cut.0 + ox, top: band.0, right: cut.1 + ox, bottom: band.1 }, D2D1_ANTIALIAS_MODE_ALIASED);
        if !self.shaped(&l.layout, (x + ox, y), a) {
            self.edge(a, &SOFT.1, SOFT.0, |dx, dy| rt.DrawTextLayout(Vector2 { X: x + ox + dx, Y: y + dy }, &l.layout, br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP));
        }
        rt.PopAxisAlignedClip();
    }

    // the line's words between `cut.0` and `cut.1` across and `band` down, moved `ox` across: their edge (`edge`), then
    // lit up to `lit` (the light's places across: lit to the first, dim from the second, a fade between them when its
    // edge is soft; a line read right to left lit from the right) and the words still to sing past it, dimmer (in their
    // own colour, if one's picked)
    #[allow(clippy::too_many_arguments)]
    unsafe fn words(&self, l: &Line, x: f32, y: f32, a: f32, ink: [f32; 3], lit: Option<(f32, f32, f32, f32)>, cut: (f32, f32), band: (f32, f32), ox: f32, edge: bool) {
        if let Some(rows) = self.split(l, y, lit, band) {
            for (lit, band) in rows {
                self.words(l, x, y, a, ink, lit, cut, band, ox, edge);
            }
            return;
        }
        let (rt, br) = (&self.rt, &self.br);
        let text = |dx: f32, dy: f32| rt.DrawTextLayout(Vector2 { X: x + ox + dx, Y: y + dy }, &l.layout, br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
        let clip = |from: f32, to: f32| rt.PushAxisAlignedClip(&D2D_RECT_F { left: from + ox, top: band.0, right: to + ox, bottom: band.1 }, D2D1_ANTIALIAS_MODE_ALIASED);
        if cut.0 >= cut.1 {
            return;
        }
        if edge {
            self.line_edge(l, x, y, a, cut, band, ox);
        }
        // (Overlay two colours › Gradient: the sung words from one colour to the other across the line)
        let grad = self.rows.two.filter(|_| ink == self.look.sung.of(self.col)).and_then(|(p, q)| self.gradient(p.of(self.col), q.of(self.col), x + ox, x + ox + l.w));
        let part = |from: f32, to: f32, c: [f32; 3], k: f32| {
            let (from, to) = (from.max(cut.0), to.min(cut.1));
            if from < to {
                br.SetColor(&rgba(c[0], c[1], c[2], a * k));
                clip(from, to);
                match grad.as_ref().filter(|_| c == ink) {
                    Some(g) => {
                        g.SetOpacity(a * k);
                        rt.DrawTextLayout(Vector2 { X: x + ox, Y: y }, &l.layout, g, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
                    }
                    None => text(0., 0.),
                }
                rt.PopAxisAlignedClip();
            }
        };
        // (Overlay sweep edge Soft: between the two, the words in a fade from the lit colour at `g.0` to the dim one at `g.1`)
        let ramp = |from: f32, to: f32, g: (f32, f32), c0: [f32; 3], c1: [f32; 3], k1: f32| {
            let (l0, r0) = (from.min(to).max(cut.0), from.max(to).min(cut.1));
            if l0 < r0 {
                let stops = [D2D1_GRADIENT_STOP { position: 0., color: rgba(c0[0], c0[1], c0[2], a) }, D2D1_GRADIENT_STOP { position: 1., color: rgba(c1[0], c1[1], c1[2], a * k1) }];
                let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: g.0 + ox, Y: 0. }, endPoint: Vector2 { X: g.1 + ox, Y: 0. } };
                if let Ok(g) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).and_then(|sc| rt.CreateLinearGradientBrush(&lp, None, &sc)) {
                    clip(l0, r0);
                    rt.DrawTextLayout(Vector2 { X: x + ox, Y: y }, &l.layout, &g, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
                    rt.PopAxisAlignedClip();
                }
            }
        };
        let (lo, hi, dim) = (x - 30., x + l.w + 30., self.look.dim_rgb.unwrap_or(ink));
        match lit {
            None => part(lo, hi, ink, 1.),
            Some((la, lb, ga, gb)) if crate::fonts::rtl(&l.cur.text) => {
                part(lo, lb, dim, self.look.dim);
                ramp(la, lb, (ga, gb), ink, dim, self.look.dim);
                part(la, hi, ink, 1.);
            }
            Some((la, lb, ga, gb)) => {
                part(lb, hi, dim, self.look.dim);
                ramp(la, lb, (ga, gb), ink, dim, self.look.dim);
                part(lo, la, ink, 1.);
            }
        }
    }

    // a line on two rows (Overlay long lines): each row drawn on its own, lit as far as the light has got — the rows before
    // its row lit whole, those after it all still to come —; None: one row, or a band in one (drawn as it is)
    fn split(&self, l: &Line, y: f32, lit: Option<(f32, f32, f32, f32)>, band: (f32, f32)) -> Option<Vec<(Option<(f32, f32, f32, f32)>, (f32, f32))>> {
        let lx = lit.filter(|_| self.rows.wrap)?;
        let rows = unsafe { rows(&l.layout) };
        if rows.len() < 2 {
            return None;
        }
        let at = l.spans.as_ref().zip(light(&l.cur.words, l.cur.end, self.now())).map_or(0, |(sp, (i, _))| rows.iter().rposition(|r| r.2 <= sp[i].0).unwrap_or(0));
        let far = if crate::fonts::rtl(&l.cur.text) { f32::INFINITY } else { f32::NEG_INFINITY };
        let rest = Some((far, far, 0., 0.)); // (lit_x's before the first word: all of it still to come)
        let out: Vec<_> = self.bands(l, y, band).into_iter().enumerate().filter(|(_, (b, _))| b.0 < b.1).map(|(i, (b, _))| (if i < at { None } else if i == at { lit } else { rest }, b)).collect();
        (out != [(Some(lx), band)]).then_some(out)
    }

    // a line's rows down the window, each its own part of `band` (one row: all of it), with its top in the line
    fn bands(&self, l: &Line, y: f32, band: (f32, f32)) -> Vec<((f32, f32), f32)> {
        let rows = if self.rows.wrap { unsafe { rows(&l.layout) } } else { vec![] };
        if rows.len() < 2 {
            return vec![(band, 0.)];
        }
        let last = rows.len() - 1;
        let edge = |i: usize, r: &(f32, f32, u32)| (if i == 0 { band.0 } else { (y + r.0).max(band.0) }, if i == last { band.1 } else { (y + r.0 + r.1).min(band.1) });
        rows.iter().enumerate().map(|(i, r)| (edge(i, r), r.0)).collect()
    }

    // a brush from `c0` at `from` across to `c1` at `to`
    unsafe fn gradient(&self, c0: [f32; 3], c1: [f32; 3], from: f32, to: f32) -> Option<ID2D1LinearGradientBrush> {
        let stops = [D2D1_GRADIENT_STOP { position: 0., color: rgba(c0[0], c0[1], c0[2], 1.) }, D2D1_GRADIENT_STOP { position: 1., color: rgba(c1[0], c1[1], c1[2], 1.) }];
        let sc = self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
        self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: from, Y: 0. }, endPoint: Vector2 { X: to, Y: 0. } }, None, &sc).ok()
    }

    // Pop: the words popped up now — the one being sung and the one before it, as it settles back —: each one's edges
    // across, how far up it is (its spring: 0 … 1.1), and its row's top and height (a line on two rows)
    fn popped(&self, l: &Line, x: f32) -> Vec<(f32, f32, f32, f32, f32)> {
        let (Some(sp), now) = (l.spans.as_ref(), self.now()) else { return vec![] };
        let Some((i, _)) = light(&l.cur.words, l.cur.end, now) else { return vec![] };
        let at = |p: u32, end: bool| unsafe {
            let (mut x, mut y, mut m) = (0f32, 0f32, DWRITE_HIT_TEST_METRICS::default());
            let _ = l.layout.HitTestTextPosition(p, end.into(), &mut x, &mut y, &mut m);
            x
        };
        let rows = if self.rows.wrap { unsafe { rows(&l.layout) } } else { vec![] };
        let row = |p: u32| rows.iter().rev().find(|r| r.2 <= p).filter(|_| rows.len() > 1).map_or((0., l.h), |r| (r.0, r.1));
        let mut v: Vec<(f32, f32, f32, f32, f32)> = (i.saturating_sub(1)..=i)
            .filter_map(|j| {
                let p = spring(now - l.cur.words[j].1) - spring(now - word_end(&l.cur.words, l.cur.end, j));
                let (s, n) = sp[j];
                let ((a, b), (t, h)) = ((at(s, false), at(s + n.max(1) - 1, true)), row(s));
                (p > 0.01).then_some((x + a.min(b), x + a.max(b), p, t, h))
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0)); // (left to right: a line read right to left has them the other way)
        v
    }

    // one line — its backing, its edge, its words still to come dim and the ones sung lit, the line after it — as the
    // overlay's animation moves it (as far as Overlay animation strength takes it, in the same time): `k` how far it has
    // come in (0 … 1), or (`out`) how far it has gone; all of it, or the parts `mode` says
    unsafe fn draw(&self, l: &Line, y: f32, a: f32, k: f32, out: bool, mode: Mode) {
        let lk = &self.look;
        let ink = lk.sung.of(self.col);
        if looks::line(self, l, y, a, k, out, ink) {
            return; // (one of the five that move each word: drawn there)
        }
        let anim = ANIMS[(lk.anim as usize).min(ANIMS.len() - 1)];
        let (e, far) = (smooth(k), lk.strength);
        // (its own move, about its middle: across, down, how big, how much of it shows)
        let (dx, dy, sc, al) = match (anim, out) {
            ("Scroll", false) => (0., (l.h + lk.gap) * (1. - e) * far, 1. + (0.55 + 0.45 * e - 1.) * far, 0.42 + 0.58 * e), // (up from the next line's place, growing to its size)
            ("Scroll", true) => (0., -0.8 * l.h * e * far, 1. - 0.3 * e * far, 1. - e),
            ("Smear", false) => (-0.3 * l.w * (1. - k).powi(3) * far, 0., 1., e), // (in from the side out of its smear, sharpening as it lands)
            ("Smear", true) => (0.3 * l.w * k.powi(3) * far, 0., 1., 1. - e),
            ("Glitch", _) => (0., 0., 1., if out { 1. - e } else { e }), // (cut in strips: below)
            (_, false) => (0., 10. * (1. - e) * far, 1., e), // (Classic, Pop: up into its place)
            (_, true) => (0., -10. * e * far, 1., 1. - e),
        };
        let a = a * al;
        if a <= 0.002 {
            return;
        }
        let (rt, br) = (&self.rt, &self.br);
        let x = self.across(l.w).0.round();
        let mid = self.room.0 + self.room.1 / 2. + (lk.align - 0.5) * (self.room.1 - l.w - 120.); // (the line's middle: its room's, in the middle)
        let m = turn(sc, 0., (mid, y + l.h / 2.), (dx, dy));
        let ny = y + l.h + lk.gap;
        let (by, ny) = (y + l.h + 0.5 * lk.gap, ny + l.bg.as_ref().map_or(0., |b| b.h + 0.5 * lk.gap)); // (its backing vocals under it, the line after under them)
        let (band, whole, lit) = ((y - 6., y + l.h + 8.), (x - 30., x + l.w + 30.), self.lit_x(l, x));
        let pops = if anim == "Pop" { self.popped(l, x) } else { vec![] };
        // (over the picture of its still parts: that first, as it was drawn — or all of it, where that can't stand in)
        let mode = match mode {
            Mode::Over(_) if !self.blit(&pops, whole, l.h / 1.3) => Mode::All,
            other => other,
        };
        rt.SetTransform(&m);
        let over = matches!(mode, Mode::Over(_)); // (over the picture of its still parts, which has the backing: Overlay frost's box only marked)
        if !self.rows.turn && (!over || super::frost::marking()) {
            super::frost::dry(over, || self.backing(l, y, ny, a)); // (in turn: one behind both rows — turned())
        }
        match mode {
            Mode::Bare => {}
            Mode::Still(next) => {
                self.line_edge(l, x, y, a, whole, band, 0.);
                if next {
                    self.next_line(l, ny, a, ink);
                }
            }
            Mode::All | Mode::Over(_) => {
                let edge = mode == Mode::All; // (over the picture, its words' edge is in it)
                // (Smear: the trail it leaves, behind it, the faster the longer)
                if anim == "Smear" && k < 1. {
                    let len = 0.25 * l.w * far * if out { k * k } else { (1. - k) * (1. - k) };
                    for j in (1..=6).rev() {
                        let f = j as f32 / 6.;
                        self.words(l, x, y, a * 0.4 * (1. - 0.85 * f), ink, None, whole, band, -len * f, false);
                    }
                }
                let g = if anim == "Glitch" { if out { e } else { 1. - e } } else { 0. };
                if g > 0.01 {
                    // (Glitch: its colours split, and cut in strips thrown sideways — new throws 30 times a second — as it comes and goes)
                    let fr = (k * FADE * 30.) as u32;
                    let rnd = |i: u32| {
                        let h = (fr.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(0x85EB_CA6B) ^ l.cur.text.len() as u32).wrapping_mul(0xC2B2_AE35);
                        (h >> 8) as f32 / (1u32 << 24) as f32 * 2. - 1.
                    };
                    for (c, s) in [([1., 0.25, 0.35], 1.), ([0.25, 0.9, 1.], -1.)] {
                        self.words(l, x, y, a * 0.5 * g, c, None, whole, band, s * 7. * g * far, false);
                    }
                    let bh = (band.1 - band.0) / 5.;
                    for i in 0..5u32 {
                        let ox = if rnd(i + 7).abs() > 0.35 { rnd(i) * 0.12 * l.w * g * far } else { 0. };
                        self.words(l, x, y, a, ink, lit, whole, (band.0 + bh * i as f32, band.0 + bh * (i + 1) as f32), ox, true);
                    }
                } else if !pops.is_empty() {
                    // (Pop: the rest as ever, round the words popped; each of those springing up a size and tipped, on a tile
                    // of the mood's colour (or the one picked: Overlay Pop tile), and back — a line on two rows: each row round
                    // its own)
                    let bands = self.bands(l, y, band);
                    for &(band, top) in &bands {
                        let mut from = whole.0;
                        for &(wl, wr, _, _, h) in pops.iter().filter(|p| p.3 == top) {
                            let em = h / 1.3;
                            self.words(l, x, y, a, ink, lit, (from, wl - 0.02 * em), band, 0., edge);
                            from = wr + 0.02 * em;
                        }
                        self.words(l, x, y, a, ink, lit, (from, whole.1), band, 0., edge);
                    }
                    let tile = lk.tile.unwrap_or(if lk.white { [1.; 3] } else { self.col });
                    let on = if 0.299 * tile[0] + 0.587 * tile[1] + 0.114 * tile[2] > 0.6 { [0.; 3] } else { [1.; 3] };
                    for &(wl, wr, p, t, h) in &pops {
                        let (q, em, band) = (p.clamp(0., 1.), h / 1.3, bands.iter().find(|b| b.1 == t).map_or(band, |b| b.0));
                        rt.SetTransform(&then(&turn(1. + 0.1 * p * far, -2.5 * q * far, ((wl + wr) / 2., y + t + h * 0.52), (0., 0.)), &m));
                        br.SetColor(&rgba(tile[0], tile[1], tile[2], a * q));
                        let rect = D2D_RECT_F { left: wl - 0.14 * em, top: y + t + 0.1 * h, right: wr + 0.14 * em, bottom: y + t + 0.96 * h };
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: 0.12 * em, radiusY: 0.12 * em }, br);
                        let c = [ink[0] + (on[0] - ink[0]) * q, ink[1] + (on[1] - ink[1]) * q, ink[2] + (on[2] - ink[2]) * q];
                        self.words(l, x, y, a, c, None, (wl - 0.02 * em, wr + 0.02 * em), band, 0., q < 0.6);
                    }
                    rt.SetTransform(&m);
                } else {
                    self.words(l, x, y, a, ink, lit, whole, band, 0., edge);
                }
                // (its backing vocals, smaller, under it: lit as each is sung, as the line is — drawn whole each frame, its edge
                // too, after the line's words as ever: never in the picture of the still parts)
                if let Some(b) = &l.bg {
                    let bx = self.across(b.w).0.round();
                    self.words(b, bx, by, a, ink, self.lit_x(b, bx), (bx - 30., bx + b.w + 30.), (by - 6., by + b.h + 8.), 0., true);
                }
                if mode != Mode::Over(true) {
                    self.next_line(l, ny, a, ink);
                }
            }
        }
        rt.SetTransform(&turn(1., 0., (0., 0.), (0., 0.)));
    }

    // a soft backing behind both lines, dark unless picked otherwise: rings a little apart, for a soft edge — one box round
    // both, a box round each, a pill, or a strip across the whole screen (Overlay backing shape)
    unsafe fn backing(&self, l: &Line, y: f32, ny: f32, a: f32) {
        let lk = &self.look;
        if !lk.backing {
            return;
        }
        // (the line, its backing vocals' row under it — draw()'s —, the line after it)
        let mut rows = vec![(l.w, y, y + l.h)];
        if let Some(b) = &l.bg {
            let by = y + l.h + 0.5 * lk.gap;
            rows.push((b.w, by, by + b.h));
        }
        if l.next.is_some() {
            rows.push((l.next_w, ny, ny + l.next_h));
        }
        self.backing_rows(&rows, a);
    }

    // … round rows of words, each its width, top and bottom, the top one first (Overlay lines in turn: both rows)
    unsafe fn backing_rows(&self, rows: &[(f32, f32, f32)], a: f32) {
        let lk = &self.look;
        let (rt, br) = (&self.rt, &self.br);
        let w = rows.iter().fold(0f32, |m, r| m.max(r.0));
        let (y, bottom) = (rows[0].1, rows.iter().fold(rows[0].2, |m, r| m.max(r.2)));
        let ((left, right), c, ra) = (self.across(w), lk.back.of(self.col), rings(lk.see));
        // (a pill's round ends half its height, the words kept clear of them as far as the window lets them)
        let half = (bottom - y + 4.) / 2.;
        let room = (left - self.room.0).min(self.room.0 + self.room.1 - right) - 9.;
        let pad = if lk.shape == 2 { (lk.pad + 0.3 * half).min(room.max(lk.pad)) } else { lk.pad };
        let each = if lk.shape == 1 && rows.len() > 1 { rt.GetFactory().ok() } else { None };
        if super::frost::marking() {
            // (Overlay frost: the box itself, its first ring, in its shape — a box round each line, a pill, the strip
            // across the whole window —, as much of it as shows of the backing's own at rest)
            let ring = |l: f32, t: f32, r: f32, b: f32| D2D_RECT_F { left: l - pad, top: t - 2., right: r + pad, bottom: b + 2. };
            let boxes: Vec<(D2D_RECT_F, f32)> = match lk.shape {
                1 if rows.len() > 1 => rows.iter().map(|&(w, top, bottom)| (ring(self.across(w).0, top, self.across(w).1, bottom), lk.corner)).collect(),
                2 => vec![(ring(left, y, right, bottom), half)],
                3 => vec![(D2D_RECT_F { left: -1e5, right: 1e5, ..ring(left, y, right, bottom) }, 0.)],
                _ => vec![(ring(left, y, right, bottom), lk.corner)],
            };
            if super::frost::mark(rt, &boxes, a / lk.ink, self.scale, self.win) {
                return; // (only marked: the picture of the line's still parts has it drawn)
            }
        }
        for i in 0..5 {
            let g = i as f32 * 2.;
            br.SetColor(&rgba(c[0], c[1], c[2], ra[i] * a));
            let rect = D2D_RECT_F { left: left - pad - g, top: y - 2. - g, right: right + pad + g, bottom: bottom + 2. + g };
            let r = lk.corner + g;
            match (lk.shape, &each) {
                (1, Some(f)) => {
                    // (a box round each line, as one shape: where their soft edges meet, never darker)
                    let boxed = |&(w, top, bottom): &(f32, f32, f32)| {
                        let (left, right) = self.across(w);
                        let rect = D2D_RECT_F { left: left - pad - g, top: top - 2. - g, right: right + pad + g, bottom: bottom + 2. + g };
                        f.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect, radiusX: r, radiusY: r }).ok().map(ID2D1Geometry::from)
                    };
                    if let Ok(both) = f.CreateGeometryGroup(D2D1_FILL_MODE_WINDING, &rows.iter().map(boxed).collect::<Vec<_>>()) {
                        rt.FillGeometry(&both, br, None);
                    }
                }
                (2, _) => rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: half + g, radiusY: half + g }, br),
                (3, _) => rt.FillRectangle(&D2D_RECT_F { left: -1e5, right: 1e5, ..rect }, br),
                _ => rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: r, radiusY: r }, br),
            }
        }
    }

    // the line after it, fainter, smaller, under it: its own edge, in its own colour if one's picked
    unsafe fn next_line(&self, l: &Line, ny: f32, a: f32, ink: [f32; 3]) {
        let Some(n) = &l.next else { return };
        let (rt, br) = (&self.rt, &self.br);
        let nx = self.across(l.next_w).0.round();
        if !self.shaped(n, (nx, ny), a) {
            self.edge(a, &SOFT_NEXT.1, SOFT_NEXT.0, |dx, dy| rt.DrawTextLayout(Vector2 { X: nx + dx, Y: ny + dy }, n, br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP));
        }
        let c = self.look.next_rgb.unwrap_or(ink);
        br.SetColor(&rgba(c[0], c[1], c[2], a * self.look.nink));
        rt.DrawTextLayout(Vector2 { X: nx, Y: ny }, n, br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
    }

    // The picture of a line's still parts at rest — its backing, its words' edge, and the next line where that's clear of
    // the words (Pop's: its backing alone too) —, made once for each line and look, so a frame at rest draws over it the
    // parts that move: the edge's copies (Overlay text edge) are most of the drawing, more the bigger and wider they are.
    // Drawn by the same code onto the same cleared surface, it's put back exactly as it was drawn: the frame is the same
    // to the pixel (the tests check it: "overlay shot … | still same").
    fn still(&self, l: &Line, a: f32) -> bool {
        let key = (l.id, a.to_bits(), self.col.map(f32::to_bits), self.px, self.scale.to_bits(), (self.room.0.to_bits(), self.room.1.to_bits()), self.look);
        if self.cache.borrow().as_ref().is_some_and(|c| c.key == key) {
            return true;
        }
        let lk = &self.look;
        let pop = ANIMS[(lk.anim as usize).min(ANIMS.len() - 1)] == "Pop";
        // (the next line's ink, its edge's too, rows clear below the line's words: they're drawn down to its band)
        let up = -edge_copies(lk.edge, lk.edge_w, &SOFT_NEXT.1, SOFT_NEXT.0).0.iter().fold(0f32, |m, c| m.min(c.1));
        let ny = 12. + l.h + lk.gap;
        // (a line with its backing vocals under it: the next line drawn after them, as ever — never in the picture)
        let next = !pop && l.next.is_some() && l.bg.is_none() && ((ny - l.ntop - up - 2.) * self.scale).floor() >= ((12. + l.h + 8.) * self.scale).ceil() + 1.;
        let full = self.picture(l, a, Mode::Still(next));
        let bare = if pop && lk.backing { self.picture(l, a, Mode::Bare) } else { None };
        let made = full.filter(|_| bare.is_some() || !(pop && lk.backing)).map(|full| Cache { key, full, bare, next });
        let ok = made.is_some();
        *self.cache.borrow_mut() = made;
        ok
    }

    // `mode`'s parts of the line at rest, as a picture
    fn picture(&self, l: &Line, a: f32, mode: Mode) -> Option<ID2D1Bitmap> {
        unsafe {
            self.rt.BeginDraw();
            self.rt.Clear(Some(&rgba(0., 0., 0., 0.)));
            self.draw(l, 12., a, 1., false, mode);
            self.rt.EndDraw(None, None).ok()?;
            let _ = GdiFlush();
            let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96. * self.scale, dpiY: 96. * self.scale };
            let size = D2D_SIZE_U { width: self.px.0 as u32, height: self.px.1 as u32 };
            (!self.bits.is_null()).then_some(())?;
            self.rt.CreateBitmap(size, Some(self.bits as *const _), (self.px.0 * 4) as u32, &props).ok()
        }
    }

    // the picture of the line's still parts, put back as it was drawn (each pixel once, onto the cleared surface): where
    // Pop's words have popped up, the one of its backing alone (they have no edge there as they spring). False: it can't
    // stand in (none, or Pop's words overlapping)
    unsafe fn blit(&self, pops: &[(f32, f32, f32, f32, f32)], whole: (f32, f32), em: f32) -> bool {
        let cache = self.cache.borrow();
        let Some(c) = cache.as_ref() else { return false };
        let rt = &self.rt;
        rt.SetTransform(&turn(1., 0., (0., 0.), (0., 0.)));
        let put = |b: &ID2D1Bitmap, from: f32, to: f32| {
            if from < to {
                rt.PushAxisAlignedClip(&D2D_RECT_F { left: from, top: -1e5, right: to, bottom: 1e5 }, D2D1_ANTIALIAS_MODE_ALIASED);
                rt.DrawBitmap(b, None, 1., D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
                rt.PopAxisAlignedClip();
            }
        };
        if pops.is_empty() {
            rt.DrawBitmap(&c.full, None, 1., D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
            return true;
        }
        // (the stretches between them, as draw() cuts the words there; each must start past the one before)
        let mut gaps = vec![];
        let mut from = whole.0;
        for &(wl, wr, ..) in pops {
            gaps.push((from, wl - 0.02 * em));
            from = wr + 0.02 * em;
        }
        gaps.push((from, whole.1));
        gaps.retain(|g| g.0 < g.1);
        if gaps.windows(2).any(|w| w[1].0 < w[0].1) {
            return false;
        }
        let mut last = -1e5;
        for &(g0, g1) in &gaps {
            if let Some(b) = &c.bare {
                put(b, last, g0);
            }
            put(&c.full, g0, g1);
            last = g1;
        }
        if let Some(b) = &c.bare {
            put(b, last, 1e5);
        }
        true
    }

    // Overlay lines in turn: one backing behind both rows (in its shape), the line gone going out where it waited, the
    // one coming waiting on the other row (not the words shown while it's moved)
    unsafe fn turned(&self, a: f32) {
        if !self.rows.turn {
            return;
        }
        let (top, wt) = (self.top(), if self.flip { 0. } else { self.slot() });
        let wait = self.wait.as_ref().filter(|_| self.real || !self.moving);
        if self.look.backing && !looks::moving(&self.look) {
            let mut rows = vec![]; // (Wave, Drift, Lens, Echo and Stretch: each line its own backing — looks.rs)
            if let Some(l) = &self.cur {
                rows.push((l.w, 12. + top, 12. + top + l.h));
                if let Some(b) = &l.bg {
                    let by = 12. + top + l.h + 0.5 * self.look.gap; // (its backing vocals under it: draw()'s)
                    rows.push((b.w, by, by + b.h));
                }
            }
            if let Some(l) = wait {
                rows.push((l.w, 12. + wt, 12. + wt + l.h));
            }
            rows.sort_by(|p, q| p.1.total_cmp(&q.1));
            if !rows.is_empty() {
                self.backing_rows(&rows, a);
            }
        }
        if let Some((g, t0, gt)) = &self.gone {
            let k = t0.elapsed().as_secs_f32() / FADE;
            if k < 1. {
                self.draw(g, 12. + gt, a, k, true, Mode::All);
            }
        }
        if let Some(w) = wait {
            self.draw(w, 12. + wt, a, (w.born.elapsed().as_secs_f32() / FADE).min(1.), false, Mode::All);
        }
    }

    fn paint(&mut self) {
        let v = self.vis_now();
        let a = self.look.ink * v * self.ptr_now();
        // (at rest — nothing coming or going, fading or being moved —: drawn over the picture of its still parts)
        let rest = |t: Instant| t.elapsed().as_secs_f32() >= FADE;
        let calm = !self.direct && !self.moving && !self.rows.wrap && !self.rows.turn && !looks::moving(&self.look) && rest(self.vis.1) && rest(self.ptr.1) && self.prev.as_ref().is_none_or(|p| rest(p.1));
        self.used = calm && self.cur.as_ref().is_some_and(|l| rest(l.born) && self.still(l, a));
        super::frost::begin(); // (Overlay frost: the backings' boxes this frame draws, marked: backing_rows)
        unsafe {
            self.rt.BeginDraw();
            self.rt.Clear(Some(&rgba(0., 0., 0., 0.)));
            if self.moving {
                // (being moved: its box, faint, to take hold of — the whole of it the pointer's)
                let rr = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: 1., top: 1., right: self.win.0 - 1., bottom: self.win.1 - 1. }, radiusX: 14., radiusY: 14. };
                self.br.SetColor(&rgba(0., 0., 0., 0.28 * v));
                self.rt.FillRoundedRectangle(&rr, &self.br);
                self.br.SetColor(&rgba(1., 1., 1., 0.5 * v));
                self.rt.DrawRoundedRectangle(&rr, &self.br, 1., None);
            }
            if let (true, Some(l)) = (self.used, &self.cur) {
                let next = self.cache.borrow().as_ref().is_some_and(|c| c.next);
                self.draw(l, 12., a, 1., false, Mode::Over(next));
            } else {
                self.turned(a);
                if let Some((p, t0)) = &self.prev {
                    let k = t0.elapsed().as_secs_f32() / FADE;
                    if k < 1. {
                        self.draw(p, 12. + self.prev_top, a, k, true, Mode::All);
                    }
                }
                if let Some(l) = &self.cur {
                    self.draw(l, 12. + self.top(), a, (l.born.elapsed().as_secs_f32() / FADE).min(1.), false, Mode::All);
                }
            }
            let _ = self.rt.EndDraw(None, None);
        }
        if let Some(s) = super::frost::end(self.shown) {
            self.say(s); // (Overlay frost: how it is, once its boxes stop changing — or a step of composition's failed: no frost)
        }
        self.present();
    }

    // onto the screen (never in a test run)
    fn present(&self) {
        if self.offscreen || !self.shown {
            return;
        }
        unsafe {
            let size = SIZE { cx: self.px.0, cy: self.px.1 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let src = POINT { x: 0, y: 0 };
            let info = UPDATELAYEREDWINDOWINFO {
                cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: HDC::default(),
                pptDst: std::ptr::null(), // (where it is: placed by place(), or being dragged — never pulled back mid-drag)
                psize: &size,
                hdcSrc: self.dc,
                pptSrc: &src,
                crKey: COLORREF(0),
                pblend: &blend,
                dwFlags: ULW_ALPHA,
                prcDirty: std::ptr::null(),
            };
            let _ = UpdateLayeredWindowIndirect(self.hwnd, &info);
        }
    }

    fn shot(&self, file: &str) -> windows::core::Result<()> {
        unsafe {
            let (ww, wh) = (self.px.0 as u32, self.px.1 as u32);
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

    // let go where it was dragged: there from now on (keep), on the screen most of it is on, and told to the app to keep
    fn moved(&mut self) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut r);
            (self.pos, self.at) = ((r.left, r.top), (r.left, r.top));
            let c = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            match self.keep(self.pos, MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST)) {
                Some(d) => self.say(format!("overlay moved {},{} | {d}", c.0, c.1)),
                None => self.say(format!("overlay moved {},{}", c.0, c.1)),
            }
        }
    }

    // something's moving: a fade (till it's taken away, once faded out: a paint that ends past the fade's end, paused —
    // no light to keep the timer —, left it shown and still), or the light through a line being sung
    fn busy(&self) -> bool {
        let fading = self.vis_now() != self.vis.2 || (self.shown && self.vis.2 == 0.) || self.cur.as_ref().is_some_and(|l| l.born.elapsed().as_secs_f32() < FADE) || self.prev.as_ref().is_some_and(|p| p.1.elapsed().as_secs_f32() < FADE);
        let going = |l: &Line| l.spans.is_some() && self.now() < l.cur.words.last().map_or(0., |w| w.1) + 2.;
        let lit = self.clock.2 && self.cur.as_ref().is_some_and(|l| going(l) || l.bg.as_deref().is_some_and(going)); // (its backing vocals' light too)
        fading || lit || self.ptr_now() != self.ptr.2
    }

    // drawn as things stand; the window shown or taken away as it fades in or out, the 60-a-second timer kept only while needed
    fn kick(&mut self) {
        // (another frame wanted as things stood before this one was drawn: a fade that ends while it's drawn gets one more,
        // its last — taken away, or drawn as it ends —, never stopped a few ms short with the window left up, unseen)
        let b = self.busy();
        let b = b || looks::busy(self); // (Wave, Drift, Lens, Echo and Stretch: their words move all the while)
        let (v, to) = (self.vis_now(), self.vis.2);
        if to == 0. && v <= 0.003 {
            if self.shown {
                self.shown = false;
                self.cur = None;
                self.prev = None;
                *self.cache.borrow_mut() = None;
                (self.wait, self.gone) = (None, None);
                let lh = self.lh;
                self.measure();
                if std::mem::take(&mut self.tall) + std::mem::take(&mut self.faced) > 0. || self.lh != lh {
                    self.place(); // (the room taller lines and faces took, given back while nothing shows: the next lines fitted afresh)
                }
                if !self.offscreen {
                    unsafe {
                        let _ = ShowWindow(self.hwnd, SW_HIDE);
                        let _ = KillTimer(Some(self.hwnd), 2);
                    }
                }
                self.say("overlay shown 0".into());
                self.point(); // (and no longer under the pointer)
            }
        } else {
            if !self.shown {
                self.shown = true;
                if !self.offscreen {
                    unsafe {
                        let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                        let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                        SetTimer(Some(self.hwnd), 2, 2000, None); // (back on top: another topmost window may have taken it)
                    }
                }
                self.say(format!("overlay shown 1 | at {},{} | {}x{} | place {},{}", self.pos.0, self.pos.1, self.px.0, self.px.1, self.at.0, self.at.1));
            }
            self.paint();
        }
        let watch = self.shown && self.look.pointer;
        if watch != self.watch {
            self.watch = watch;
            unsafe {
                if watch {
                    SetTimer(Some(self.hwnd), 3, 200, None); // (the pointer looked at five times a second)
                } else {
                    let _ = KillTimer(Some(self.hwnd), 3);
                }
            }
        }
        if b != self.timer {
            self.timer = b;
            unsafe {
                if b {
                    SetTimer(Some(self.hwnd), 1, 16, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), 1);
                }
            }
        }
        if !self.shown {
            if let Some(s) = super::frost::hidden() {
                self.say(s); // (Overlay frost: hidden with this window, said once)
            }
        }
    }
}

extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NF => {
            let ms: Vec<Msg> = std::mem::take(&mut *QUEUE.lock().unwrap());
            with(|ui| {
                for m in ms {
                    ui.handle(m);
                }
                ui.kick();
            });
            LRESULT(0)
        }
        WM_TIMER if w.0 == 1 => {
            with(|ui| ui.kick());
            LRESULT(0)
        }
        WM_TIMER if w.0 == 3 => {
            // (the pointer over its words or not: Overlay pointer fade)
            with(|ui| {
                if ui.point() {
                    ui.kick();
                }
            });
            LRESULT(0)
        }
        WM_TIMER if w.0 == 2 => {
            let _ = with(|ui| unsafe { SetWindowPos(ui.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) });
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            // (the main screen's size or scaling changed: placed and drawn again for it — after, as placing it can move it
            // onto another screen, whose own change comes inside that move)
            let _ = unsafe { PostMessageW(Some(h), WM_SCREEN, WPARAM(0), LPARAM(0)) };
            LRESULT(0)
        }
        WM_SCREEN => {
            with(|ui| {
                if ui.dragging {
                    return; // (being dragged: placed as it's let go)
                }
                let w = ui.win;
                ui.place();
                if ui.win != w {
                    ui.relay();
                }
                ui.kick();
            });
            LRESULT(0)
        }
        WM_NCHITTEST if MOVING.load(Relaxed) => LRESULT(2), // (HTCAPTION, being moved: dragged as a window by its title)
        WM_NCHITTEST => LRESULT(-1), // (HTTRANSPARENT: the pointer goes on to what's under it)
        WM_SETCURSOR if MOVING.load(Relaxed) => {
            unsafe {
                if let Ok(c) = LoadCursorW(None, IDC_SIZEALL) {
                    SetCursor(Some(c));
                }
            }
            LRESULT(1)
        }
        WM_MOVING if MOVING.load(Relaxed) => {
            with(|ui| ui.snapped(unsafe { &mut *(l.0 as *mut RECT) })); // (dragged: snapped, if picked)
            LRESULT(1)
        }
        WM_ENTERSIZEMOVE => {
            with(|ui| ui.dragging = true);
            LRESULT(0)
        }
        WM_EXITSIZEMOVE => {
            with(|ui| {
                ui.dragging = false;
                ui.moved();
            });
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_WINDOWPOSCHANGED => {
            super::frost::follow(h); // (Overlay frost: its window right under this one, at its place and size, shown as it is — placed, dragged or put back on top)
            unsafe { DefWindowProcW(h, msg, w, l) }
        }
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

fn run(offscreen: bool, said: Box<dyn Fn(String) + Send>) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // (the picture's WIC, on this thread)
        let inst = GetModuleHandleW(None)?;
        let class = HSTRING::from("NetherFlowNativeOverlay");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() });
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if offscreen { WINDOW_EX_STYLE(0) } else { WS_EX_TOPMOST };
        let (x, y) = if offscreen { (-4000, -4000) } else { (0, 0) };
        let hwnd = CreateWindowExW(ex, &class, &HSTRING::from("NetherFlow lyrics"), WS_POPUP, x, y, 16, 16, None, None, Some(inst.into()), None)?;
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
        let layer = rt.CreateLayer(None)?;
        let ui = Ui {
            hwnd,
            dc: CreateCompatibleDC(None),
            dib: HBITMAP::default(),
            bits: std::ptr::null_mut(),
            rt,
            br,
            layer,
            dw,
            wic,
            said,
            offscreen,
            look: Look::default(),
            font: None,
            scale: 1.,
            win: (0., 0.),
            px: (0, 0),
            pos: (0, 0),
            at: (0, 0),
            cur: None,
            prev: None,
            rows: Rows::default(),
            wait: None,
            gone: None,
            flip: false,
            prev_top: 0.,
            faces: RefCell::new(Vec::new()),
            tall: 0.,
            faced: 0.,
            vis: (0., Instant::now(), 0.),
            shown: false,
            clock: (0., Instant::now(), false),
            col: [1., 1., 1.],
            timer: false,
            moving: false,
            real: false,
            mon: 0,
            dropped: None,
            dragging: false,
            placed: ((0, 0), (0, 0), 0),
            room: (0., 0.),
            npx: (0, 0),
            lh: (0., 0.),
            lh0: 0.,
            ptr: (1., Instant::now(), 1.),
            fake: None,
            over: false,
            watch: false,
            cache: RefCell::new(None),
            direct: false,
            used: false,
        };
        UI.with(|u| *u.borrow_mut() = Some(ui));
        with(|ui| ui.place());
        HWND_.store(hwnd.0 as isize, Relaxed);
        if !QUEUE.lock().unwrap().is_empty() {
            let _ = PostMessageW(Some(hwnd), WM_NF, WPARAM(0), LPARAM(0));
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        HWND_.store(0, Relaxed);
        UI.with(|u| u.borrow_mut().take());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_loader_taken_off_when_dropped() {
        let Ok(data) = std::fs::read("C:/Windows/Fonts/arial.ttf") else { return };
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            let c = custom(&dw, &data).expect("font loaded");
            assert!(!c.family.is_empty());
            let (f5, loader) = (c.f5.clone(), c.loader.clone());
            assert!(f5.RegisterFontFileLoader(&loader).is_err()); // (still on: registered once)
            drop(c);
            assert!(f5.RegisterFontFileLoader(&loader).is_ok()); // (taken off by the drop)
            let _ = f5.UnregisterFontFileLoader(&loader);
        }
    }

    // letter spacing as DirectWrite lays the line out: a fifth of the size more for each letter at +20 %, a twentieth
    // less at −5 %, none as it was; and a spaced line too wide shrunk to its room as any other (fit())
    #[test]
    fn letter_spacing() {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            let f = dw.CreateTextFormat(&HSTRING::from("Segoe UI"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 40., &HSTRING::from("en-us")).unwrap();
            let width = |share: f32| {
                let l = dw.CreateTextLayout(&wide("Spacing"), &f, 10000., 80.).unwrap();
                track(&l, 7, 40., share);
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m).unwrap();
                m.widthIncludingTrailingWhitespace
            };
            let (none, wide, tight) = (width(0.), width(0.2), width(-0.05));
            assert!((wide - none - 7. * 0.2 * 40.).abs() < 0.5, "{none} {wide}");
            assert!((none - tight - 7. * 0.05 * 40.).abs() < 0.5, "{none} {tight}");
            assert_eq!(fit(40., wide, none), 40. * (none / wide));
            assert_eq!(fit(40., tight, none), 40.);
        }
    }

    // a line too long for its room on two rows, as big as two of it allow — at its size, or smaller, down to 55 % (then
    // cut after its second row) —, as wide as its wider row; one that fits as it was
    #[test]
    fn long_lines_on_two_rows() {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            let f = dw.CreateTextFormat(&HSTRING::from("Segoe UI"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 40., &HSTRING::from("en-us")).unwrap();
            let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, dw.CreateEllipsisTrimmingSign(&f).ok().as_ref());
            let wrap = |t: &str, max: f32| {
                let l = dw.CreateTextLayout(&wide(t), &f, max, 1e6).unwrap();
                let got = wrap_rows(&l, t.encode_utf16().count() as u32, 40., 0., max, DWRITE_TEXT_ALIGNMENT_CENTER);
                let mut m = DWRITE_TEXT_METRICS::default();
                let _ = l.GetMetrics(&mut m);
                println!("{t:.20}: lines {} height {} of {}", m.lineCount, m.height, l.GetMaxHeight());
                (got, rows(&l))
            };
            let (none, one) = wrap("Crystal clear", 600.);
            assert!(none.is_none() && one.len() == 1);
            let (two, r) = wrap("Crystal clear, crystal clear, every word I sing", 600.);
            let (s, w, h) = two.unwrap();
            println!("two rows: {s} {w} {h} {r:?}");
            assert!(s == 40. && r.len() == 2 && w <= 600. && w > 300. && (h - r[0].1 - r[1].1).abs() < 0.01 && r[1].0 == r[0].1);
            let (smaller, r) = wrap("Crystal clear, crystal clear, every word I sing is ringing here, hold the light", 600.);
            let (s, _, _) = smaller.unwrap();
            println!("smaller: {s} {r:?}");
            assert!(s < 40. && s >= 22. && r.len() == 2);
            let long = "Crystal clear, crystal clear, every word I sing is ringing here, hold the light and hold it near, crystal clear, crystal clear, paper boats along the silver stream";
            let (cut, r) = wrap(long, 600.);
            let (s, w, h) = cut.unwrap();
            println!("cut: {s} {w} {h} {r:?}");
            assert!((s - 22.).abs() < 0.01 && w <= 600. && r.len() == 2 && (h - r[0].1 - r[1].1).abs() < 0.01, "55 %, then cut after two rows");
        }
    }
}
