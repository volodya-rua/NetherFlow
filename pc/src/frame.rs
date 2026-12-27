// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The window's own frame on Windows, in place of eframe's run_native: the window's thread only answers the window's
// messages — Windows' own loops for a drag or a resize among them — and never draws, so a drag never waits for a frame.
// A thread of its own runs egui (the app's ui(), unchanged) and draws, once at each refresh of the screen. What the
// window is told goes over to it; what egui asks of the window (the cursor, typing, the clipboard, a drag, minimise,
// full screen…) comes back. A step of a resize starts just after the compositor has made a frame: Windows puts the new
// size on, the frame drawn at it is presented straight after, and the window's thread waits for it (60 ms at most) —
// the compositor's next frame has both.
use eframe::egui::{self, ViewportCommand, ViewportId};
use eframe::egui_wgpu::{self, wgpu};
use egui_winit::winit;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

pub type Make = Box<dyn FnOnce(&eframe::CreationContext) -> Box<dyn eframe::App> + Send>;

/// What the drawing thread sends the window's: what egui asked of the window, and that it's done.
enum Ev {
    Out(egui::PlatformOutput, Vec<ViewportCommand>),
    Done,
}

/// What the two threads share. (Never held while egui's context is asked anything: egui calls the repaint callback,
/// which takes it, from inside its own lock.)
#[derive(Default)]
struct Mail {
    input: egui::RawInput,    // (what the window was told since the last frame)
    info: egui::ViewportInfo, // (the window as it is)
    new: bool,                // (something was told)
    due: Option<Instant>,     // (when egui wants its next frame)
    size: [u32; 2],           // (the size frames are drawn at, in pixels)
    step: u64,                // (sizes told)
    applied: u64,             // (the last of them Windows has put on the window)
    shown: u64,               // (the last of them a frame was presented at)
    ticks: u64,               // (the screen's refreshes)
    tick_at: Option<Instant>,
    flushes: u64,             // (the compositor's frames, as DwmFlush sees them)
    flush_at: Option<Instant>,
    made: u64,                // (the last step whose frame is made — laid out and tessellated —, not yet drawn: resized)
    running: bool,            // (the first frame is drawn)
    quit: bool,
    save: u64,                // (saves asked for: Windows ending the session, or going to sleep — save)
    saved: u64,               // (the last of them done)
    period: f32,              // (a refresh's length, as they've come — the step of a frame after a rest: draw)
    at_once: bool,            // (the next frame asked for at once in this one, or by its end: it follows as frames do)
    in_pass: bool,
    woken: bool,              // (… or between two, after a rest: something came — a song's event, an answer — and wakes it)
    painted: bool,            // (… asked at once while this one was drawn: a picture of its own still to make, gfx.rs — drawn)
    at: Option<Instant>,      // (when the last frame was begun, and the refresh it took: draw)
    taken: u64,
    covered: bool,            // (wholly under another app's window, as it found: draw)
}
fn mb() -> &'static (Mutex<Mail>, Condvar) {
    static MB: OnceLock<(Mutex<Mail>, Condvar)> = OnceLock::new();
    MB.get_or_init(Default::default)
}
fn mail() -> MutexGuard<'static, Mail> {
    mb().0.lock().unwrap_or_else(|e| e.into_inner())
}
fn ring() {
    mb().1.notify_all();
}

pub fn run(no: eframe::NativeOptions, make: Make) -> eframe::Result {
    let _ = LEAST.set(no.viewport.min_inner_size.map_or([0.; 2], |s| [s.x, s.y])); // (the caller's least size: least)
    let el = EventLoop::<Ev>::with_user_event().build().map_err(eframe::Error::WinitEventLoop)?;
    let mut r = Run { proxy: el.create_proxy(), no, make: Some(make), w: None, err: None, draw: None };
    el.run_app(&mut r).map_err(eframe::Error::WinitEventLoop)?;
    if let Some(d) = r.draw.take() {
        let _ = d.join(); // (done: it said so as its last act)
    }
    r.err.map_or(Ok(()), Err)
}

struct Run {
    no: eframe::NativeOptions,
    make: Option<Make>,
    proxy: EventLoopProxy<Ev>,
    w: Option<Win>,
    err: Option<eframe::Error>,
    draw: Option<std::thread::JoinHandle<()>>,
}

/// The window's thread's own: the window, egui-winit's state for it.
struct Win {
    window: Arc<Window>,
    state: egui_winit::State,
    ctx: egui::Context,
    info: egui::ViewportInfo,
}

impl Run {
    fn start(&mut self, el: &ActiveEventLoop, make: Make) -> eframe::Result<()> {
        // (egui as eframe sets it up)
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        ctx.options_mut(|o| o.max_passes = const { std::num::NonZeroUsize::new(2).unwrap() });
        ctx.add_font_provider(Arc::new(egui_system_font_provider::SystemFontProvider::new()));
        ctx.add_font_provider(Arc::new(crate::sysfonts::Faces)); // (Your PC's fonts' rows, read only as one shows: sysfonts.rs)
        // (the window: hidden till its first frame, no bigger than the biggest screen — Windows shows none bigger; a test
        // window as big as it's asked to be, as eframe leaves it: main.rs)
        let mut vp = self.no.viewport.clone();
        let big = el.available_monitors().map(|m| m.size().to_logical::<f32>(m.scale_factor())).fold(egui::Vec2::ZERO, |a, s| a.max(egui::vec2(s.width, s.height)));
        if let (Some(s), true) = (vp.inner_size, big.x > 0. && vp.clamp_size_to_monitor_size != Some(false)) {
            vp.inner_size = Some(s.min(big));
        }
        if let (Some(s), Some(m), true) = (vp.inner_size, el.primary_monitor(), self.no.centered && vp.maximized != Some(true)) {
            // (in the middle of the main screen, as eframe puts it: Setup)
            let (ms, mp) = (m.size().to_logical::<f32>(m.scale_factor()), m.position().to_logical::<f32>(m.scale_factor()));
            vp.position = Some(egui::pos2(mp.x + (ms.width - s.x) / 2., mp.y + (ms.height - s.y) / 2.));
        }
        if let Some(hook) = self.no.window_builder.take() {
            vp = hook(vp); // (the options' own say last, as eframe gives it: main.rs's start steps)
        }
        // (made at its own size, taken off the screen at once — cloak —, and only then maximized: winit maximizes a hidden
        // window by showing it for a moment, and it stood there white, a second before the app)
        let max = vp.maximized.take() == Some(true);
        let window = Arc::new(egui_winit::create_window(&ctx, el, &vp.with_visible(false)).map_err(eframe::Error::Winit)?);
        if let Ok(winit::raw_window_handle::RawWindowHandle::Win32(h)) = winit::raw_window_handle::HasWindowHandle::window_handle(&window).map(|h| h.as_raw()) {
            cloak(HWND(h.hwnd.get() as *mut _), true);
        }
        if max {
            window.set_maximized(true);
        }
        // (the graphics: eframe's own painter, given to the drawing thread. Frames presented as soon as they're drawn,
        // the newest shown at each refresh (DirectX's flip, sync interval 0 — never torn), one waiting at most)
        let mut cfg = self.no.wgpu_options.clone();
        if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut cfg.wgpu_setup {
            c.display_handle.get_or_insert_with(|| Box::new(el.owned_display_handle()));
        }
        let present_mode = if std::env::var_os("WGPU_BACKEND").is_none() { wgpu::PresentMode::Mailbox } else { wgpu::PresentMode::AutoVsync };
        cfg.surface = egui_wgpu::SurfaceConfig { present_mode, desired_maximum_frame_latency: Some(1) };
        let mut painter = pollster::block_on(egui_wgpu::winit::Painter::new(ctx.clone(), cfg, false, egui_wgpu::RendererOptions::default()));
        pollster::block_on(painter.set_window(ViewportId::ROOT, Some(window.clone()))).map_err(eframe::Error::Wgpu)?;
        let mut info = egui::ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &ctx, &window, true);
        let ppp = egui_winit::pixels_per_point(&ctx, &window);
        ctx.input_mut(|i| {
            i.raw.viewports.insert(ViewportId::ROOT, info.clone());
            i.pixels_per_point = ppp;
        });
        let mut state = egui_winit::State::new(ctx.clone(), ViewportId::ROOT, el, Some(window.scale_factor() as f32), el.system_theme(), painter.max_texture_side());
        // (Windows 11: the corners rounded — the window has no frame of its own to round them; its messages seen first
        // here: a resize step's; and NetherFlow's icon at each size Windows draws)
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
            use windows::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GWLP_WNDPROC};
            if let Ok(RawWindowHandle::Win32(h)) = window.window_handle().map(|h| h.as_raw()) {
                let hwnd = HWND(h.hwnd.get() as *mut _);
                let round = DWMWCP_ROUND;
                unsafe {
                    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, std::mem::size_of_val(&round) as u32);
                    WINIT_PROC.store(SetWindowLongPtrW(hwnd, GWLP_WNDPROC, step_proc as *const () as isize), Relaxed);
                }
                reframe(hwnd);
                icon(hwnd);
                // (cloaked — above —, then shown: on the taskbar at once, nothing of it on the screen till its first frame is —
                // uncloaked then: draw. Shown only after that frame, as before, Windows had lost it: white till the next)
                window.set_visible(true);
            }
        }
        {
            let s = window.inner_size();
            let mut m = mail();
            m.size = [s.width, s.height];
            m.input = state.take_egui_input(&window);
            m.info = info.clone();
            m.new = true;
        }
        ctx.set_repaint_observer(|r| {
            if r.delay.is_zero() && ASKING.load(Relaxed) {
                ASKED.store(true, Relaxed);
            }
        });
        ctx.set_request_repaint_callback(|r| {
            if let Some(at) = Instant::now().checked_add(r.delay) {
                let mut m = mail();
                m.due = Some(m.due.map_or(at, |d| d.min(at)));
                if r.delay.is_zero() {
                    if m.in_pass {
                        m.at_once = true;
                        m.painted |= PAINTING.load(Relaxed);
                    } else {
                        m.woken = true;
                    }
                }
                drop(m);
                ring();
            }
        });
        ticks();
        let (w, c, p) = (window.clone(), ctx.clone(), self.proxy.clone());
        let t = std::thread::Builder::new().name("frames".into()).spawn(move || {
            // (a panic there ends the app, as one in eframe's frame did: never a window left that nothing draws)
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw(w, c, painter, make, p))).is_err() {
                std::process::exit(101);
            }
        });
        self.draw = Some(t.map_err(|e| eframe::Error::AppCreation(Box::new(e)))?);
        self.w = Some(Win { window, state, ctx, info });
        Ok(())
    }
}

impl ApplicationHandler<Ev> for Run {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if let Some(make) = self.make.take() {
            if let Err(e) = self.start(el, make) {
                self.err = Some(e);
                el.exit();
            }
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        let Some(w) = &mut self.w else { return };
        match &ev {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                mail().quit = true;
                ring();
                return;
            }
            WindowEvent::RedrawRequested => return, // (nothing's drawn on this thread)
            WindowEvent::Resized(s) => resized([s.width, s.height], false),
            _ => {}
        }
        let r = w.state.on_window_event(&w.window, &ev);
        let pointer = matches!(ev, WindowEvent::CursorMoved { .. });
        if !pointer {
            egui_winit::update_viewport_info(&mut w.info, &w.ctx, &w.window, false);
        }
        w.tell(!pointer, r.repaint);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, ev: Ev) {
        let Some(w) = &mut self.w else { return };
        match ev {
            Ev::Done => el.exit(),
            Ev::Out(out, cmds) => {
                w.state.handle_platform_output_with_event_loop(&w.window, el, out);
                // (a full screen glide's asks, all in the order they were made — full screen on and off among its places: a
                // frame's asks taken with an earlier frame's never come before that frame's own — put)
                // (marked as being done in the same hold of the list as they're taken: put_on, looking between the two,
                // saw neither — the list empty, not yet marked — and let a frame start at the old size)
                let puts = {
                    let mut q = PUTS.lock().unwrap_or_else(|e| e.into_inner());
                    PUTTING.store(true, Relaxed);
                    std::mem::take(&mut *q)
                };
                let hwnd = HWND(ICONED.load(Relaxed) as *mut _);
                for p in puts {
                    trace(|| format!("put {p:?}"));
                    put_now(hwnd, p);
                }
                PUTTING.store(false, Relaxed);
                drop(mail()); // (the drawing thread waiting, not between its look and its wait: put_on)
                ring();
                if cmds.is_empty() {
                    return;
                }
                let mut acts = Vec::new();
                egui_winit::process_viewport_commands(&w.ctx, &mut w.info, cmds, &w.window, &mut acts);
                let mut told = false;
                for a in acts {
                    let e = match a {
                        egui_winit::ActionRequested::Cut => egui::Event::Cut,
                        egui_winit::ActionRequested::Copy => egui::Event::Copy,
                        egui_winit::ActionRequested::Paste => match w.state.clipboard_text() {
                            Some(t) if !t.is_empty() => egui::Event::Paste(t.replace("\r\n", "\n")),
                            _ => continue,
                        },
                        _ => continue,
                    };
                    w.state.egui_input_mut().events.push(e);
                    told = true;
                }
                w.tell(true, told);
            }
        }
    }
}

impl Win {
    /// What the window was told, over to the drawing thread.
    fn tell(&mut self, info: bool, new: bool) {
        let raw = self.state.take_egui_input(&self.window);
        let mut m = mail();
        m.input.hovered_files.clear(); // (each take has them all)
        m.input.append(raw);
        if info {
            m.info = self.info.clone();
        }
        m.new |= new;
        drop(m);
        if new {
            ring();
        }
    }
}

static WINIT_PROC: AtomicIsize = AtomicIsize::new(0);
// (a frame asked for at once by the app, or by egui for what it moves, while the app made this one — not egui's own
// second frame after one asked for, nor this frame's rest: draw)
static ASKING: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicBool = AtomicBool::new(false);
static PAINTING: AtomicBool = AtomicBool::new(false);
static ICONED: AtomicIsize = AtomicIsize::new(0); // (the window given its icon: the tests' check, icons)
static PIC: AtomicBool = AtomicBool::new(false);
static TASKBAR: AtomicU8 = AtomicU8::new(0); // (the tests' own taskbar colour once switched, 1 dark, 2 light: taskbar)
static WAKE: AtomicIsize = AtomicIsize::new(0); // (the watch's event: what Windows sets when Personalize is written, watch)
static WOKE: AtomicU64 = AtomicU64::new(0); // (the times the watch has put the icons on again)

/// A full screen glide's asks of the window (main.rs, motion.rs's Glide), done by the window's own thread as the frame
/// they came with is sent on: put at a rect (left, top, right, bottom: its outer one, in pixels) — its place and size in
/// one, a step as a drag's, the frame drawn at it shown with it; un-filled where it is, first (its placement kept); filled
/// again as it was — Windows' own animations off for each of those two changes (still); the taskbar told the window is full
/// screen — under it while it glides — or not; resting on the screen's whole, or off it (Whole).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Put {
    At([i32; 4]),
    Unmax([i32; 4]),
    Back,
    Mark(bool),
    Whole(bool),
}
static PUTS: Mutex<Vec<Put>> = Mutex::new(Vec::new());
static PUTTING: AtomicBool = AtomicBool::new(false); // (the window's thread doing them)
static WHOLE: Mutex<Option<[i32; 4]>> = Mutex::new(None); // (the screen's whole, while full screen rests on it: Put::Whole)
static LEFT: AtomicBool = AtomicBool::new(false); // (and the window moved off it since, by something else: left)
static PLACED: Mutex<Option<windows::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT>> = Mutex::new(None);

pub fn put(p: Put) {
    let mut q = PUTS.lock().unwrap_or_else(|e| e.into_inner());
    if let (Put::At(_), Some(Put::At(_))) = (p, q.last()) {
        q.pop(); // (the newest place only)
    }
    q.push(p);
}

/// No asks on their way: a frame may start. (A glide's step on its way — its frame next, at its size: one started in
/// between, at the old, filled the frames' queue off the screen, and the step's own was shown a refresh late, the last
/// stretched to its size)
fn put_on() -> bool {
    let q = PUTS.lock().unwrap_or_else(|e| e.into_inner()); // (both read in one hold of the list: user_event)
    q.is_empty() && !PUTTING.load(Relaxed)
}

fn put_now(h: HWND, p: Put) {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GetWindowPlacement, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, GWL_STYLE, SET_WINDOW_POS_FLAGS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, WS_MAXIMIZE};
    let at = |r: [i32; 4], more: SET_WINDOW_POS_FLAGS| unsafe {
        let _ = SetWindowPos(h, None, r[0], r[1], r[2] - r[0], r[3] - r[1], SWP_NOZORDER | SWP_NOACTIVATE | more);
    };
    match p {
        Put::At(r) => at(r, SET_WINDOW_POS_FLAGS(0)),
        Put::Unmax(r) => unsafe {
            // (Windows' own animations off as it leaves filled: it played its restore over the glide's start — the
            // whole window faded out a quarter of a second, what's behind it in sight, then came back full screen at
            // once (the user's video, 15 Dec))
            still(h, true);
            let mut wp = windows::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT { length: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT>() as u32, ..Default::default() };
            if GetWindowPlacement(h, &mut wp).is_ok() {
                *PLACED.lock().unwrap_or_else(|e| e.into_inner()) = Some(wp);
            }
            // (its filled style taken off, as it is: the client stays on the work area, the window now free to move)
            SetWindowLongPtrW(h, GWL_STYLE, GetWindowLongPtrW(h, GWL_STYLE) & !(WS_MAXIMIZE.0 as isize));
            at(r, SWP_FRAMECHANGED);
        },
        Put::Back => {
            if let Some(wp) = PLACED.lock().unwrap_or_else(|e| e.into_inner()).take() {
                still(h, true);
                // (filled from where it is, straight there; then its own size to go back to put back while it's filled,
                // nothing moving. SetWindowPlacement alone took it by that smaller size on the way, and now and then a
                // frame of it showed (the user's video, 15 Dec))
                use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_MAXIMIZE};
                let _ = unsafe { ShowWindow(h, SW_MAXIMIZE) };
                let _ = unsafe { SetWindowPlacement(h, &wp) };
            }
        }
        Put::Mark(on) => unsafe {
            use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
            use windows::Win32::UI::Shell::{ITaskbarList2, TaskbarList};
            // (COM's on on this thread already: winit's drag and drop. None: the taskbar just stays over it till the end)
            if let Ok(t) = CoCreateInstance::<_, ITaskbarList2>(&TaskbarList, None, CLSCTX_ALL) {
                if t.HrInit().is_ok() {
                    let _ = t.MarkFullscreenWindow(h, on);
                }
            }
        },
        // (full screen is the glide's last place, and nothing else changes: winit's full screen took the window's frame off
        // there — its style changed, the frame worked out again — and Windows redrew the window, which blinked out a moment
        // just after the glide, and again as it left. Only what full screen needs: its corners square — Windows rounds
        // a window that isn't filled —, no line round it — Windows' own, a pixel wide, drawn round the whole screen —
        // and no edge to size it by (step_proc))
        Put::Whole(on) => unsafe {
            use windows::Win32::Foundation::RECT;
            use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND};
            use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            *WHOLE.lock().unwrap_or_else(|e| e.into_inner()) = on.then_some([r.left, r.top, r.right, r.bottom]);
            LEFT.store(false, Relaxed);
            let c = if on { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
            let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &c as *const _ as *const _, std::mem::size_of_val(&c) as u32);
            let b = if on { DWMWA_COLOR_NONE } else { DWMWA_COLOR_DEFAULT };
            let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &b as *const _ as *const _, 4);
        },
    }
}

/// Full screen left some other way since it came to rest (Windows' snap keys, another program — not minimised: back from
/// the taskbar it's full screen still)
pub fn left() -> bool {
    LEFT.load(Relaxed)
}

/// The window kept off the screen by the compositor (on), or let on it (off) — shown or not, as Windows has it: Run's
/// start, draw. (The trace says what the window was then: shown, cloaked.)
fn cloak(h: HWND, on: bool) {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAK, DWMWA_CLOAKED};
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    let b = on as i32; // (a BOOL)
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_CLOAK, &b as *const _ as *const _, 4) };
    trace(|| {
        let mut c = 0u32;
        let _ = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4) };
        format!("cloak {on}: shown {} cloaked {c}", unsafe { IsWindowVisible(h) }.as_bool())
    });
}

/// The timer that gives Windows' own animations back (still, step_proc).
const STILL: usize = 0x4e46;

/// Windows' own animations of the window — maximise, restore, minimise, show — off for a glide's two changes of its
/// state, each alone: un-filled where it is at the start (Put::Unmax), where Windows played its restore over the glide's
/// start (the window faded out, then came back full screen at once), and filled again where it already is at the end
/// (Put::Back), where Windows would play its maximise over the glide's end and the window seemed to close and open. On again a quarter of a second later, on the window's own thread (its timer: a frame
/// that's late, a glide dropped, the app put away or busy never leaves them off) — minimise, restore, maximise and
/// snapping keep them before, during and after full screen. (Gone with the window, if it closes first.)
fn still(h: HWND, off: bool) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
    use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
    let b = off as i32; // (a BOOL)
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &b as *const _ as *const _, 4) };
    if off {
        unsafe { SetTimer(Some(h), STILL, 250, None) };
    } else {
        let _ = unsafe { KillTimer(Some(h), STILL) };
    }
    trace(|| format!("animations {}", if off { "off" } else { "on" }));
}

/// What a full screen glide starts from: the main window's rect, its screen's whole and work area (left, top, right,
/// bottom, in pixels), and whether it's filled. (Read only, from any thread.)
pub fn rects() -> Option<([i32; 4], [i32; 4], [i32; 4], bool)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, GetWindowRect, IsZoomed, WINDOWPLACEMENT};
    let h = HWND(ICONED.load(Relaxed) as *mut _);
    let (mut w, mut mi) = (RECT::default(), MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() });
    let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let ok = unsafe { !h.0.is_null() && GetWindowRect(h, &mut w).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() && GetWindowPlacement(h, &mut wp).is_ok() };
    // (snapped to a side or a corner: Windows keeps another size to go back to, which leaving the real full screen puts
    // on for a moment — none, then: full screen at once, as before)
    let n = wp.rcNormalPosition;
    let ok = ok && (unsafe { IsZoomed(h) }.as_bool() || (n.right - n.left, n.bottom - n.top) == (w.right - w.left, w.bottom - w.top));
    let r = |r: RECT| [r.left, r.top, r.right, r.bottom];
    ok.then(|| (r(w), r(mi.rcMonitor), r(mi.rcWork), unsafe { IsZoomed(h) }.as_bool()))
}

static LEAST: OnceLock<[f32; 2]> = OnceLock::new();
/// The window's least size in pixels: its caller's (run's options; main.rs's MIN with eframe's frame) at the window's DPI, never bigger than the work area of the screen
/// it's on (a small screen's window still fits it)
pub fn least(h: HWND) -> (i32, i32) {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    let k = match unsafe { GetDpiForWindow(h) } {
        0 => 1.,
        d => d as f32 / 96.,
    };
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let work = if unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) }.as_bool() { (mi.rcWork.right - mi.rcWork.left, mi.rcWork.bottom - mi.rcWork.top) } else { (i32::MAX, i32::MAX) };
    let min = LEAST.get().copied().unwrap_or(crate::MIN);
    (((min[0] * k).round() as i32).min(work.0), ((min[1] * k).round() as i32).min(work.1))
}

/// (the tests' check: " | least <w>x<h>", the main window's, in pixels)
pub fn least_said() -> String {
    let (w, h) = least(HWND(ICONED.load(Relaxed) as *mut _));
    format!(" | least {w}x{h}")
}

/// The least size held, with either frame (step_proc, screen.rs's live; after winit has answered): in Windows' own drag,
/// which asks for it (WM_GETMINMAXINFO), and in whatever else sizes the window — Windows' snapping and its keys,
/// another program, the app — whose sizes Windows' own answer to WM_WINDOWPOSCHANGING holds to it, an answer winit gives
/// itself without. Never while minimised; filled and full screen are no smaller than the work area. (The least is the
/// client's: the window a row taller, the row under its client — in_window.)
pub fn hold(h: HWND, m: u32, l: LPARAM) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, MINMAXINFO, SWP_NOSIZE, WINDOWPOS, WM_GETMINMAXINFO, WM_WINDOWPOSCHANGING};
    let window = || {
        let (x, y) = least(h);
        (x, y + 1)
    };
    if m == WM_GETMINMAXINFO {
        let (x, y) = window();
        unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x, y } };
    } else if m == WM_WINDOWPOSCHANGING {
        let p = unsafe { &mut *(l.0 as *mut WINDOWPOS) };
        if !p.flags.contains(SWP_NOSIZE) && !unsafe { IsIconic(h) }.as_bool() {
            let (x, y) = window();
            (p.cx, p.cy) = (p.cx.max(x), p.cy.max(y));
        }
    }
}

/// NetherFlow's icon on a window in the taskbar's colour — white on a dark one, black on a light one — at the sizes
/// Windows draws it, the taskbar's (big) and the window's own (small): the exe's own (build.rs), Windows choosing among
/// its sizes; egui's way gives one picture, as the small one only. This frame's window, and eframe's (screen.rs); again
/// when Windows' colours change (colours, watch)
pub fn icon(hwnd: HWND) {
    use windows::core::PCWSTR;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{LoadImageW, IMAGE_ICON, LR_DEFAULTCOLOR};
    ICONED.store(hwnd.0 as isize, Relaxed);
    static WATCH: std::sync::Once = std::sync::Once::new();
    WATCH.call_once(watch);
    if PIC.load(Relaxed) {
        return; // (another picture on it now: icon_pic)
    }
    let Ok(exe) = (unsafe { GetModuleHandleW(PCWSTR::null()) }) else { return };
    let id = if dark() { 2 } else { 1 }; // (the exe's icons: 1 black, 2 white)
    set_icons(hwnd, |s| unsafe { LoadImageW(Some(exe.into()), PCWSTR(id as _), IMAGE_ICON, s, s, LR_DEFAULTCOLOR).ok().map(|h| h.0) });
}

// the window's big icon (the taskbar's, Alt+Tab's) and small one (its title's), each made at its size by `make`; the
// ones it had destroyed — always ours: on Windows egui gives the window none (main.rs)
fn set_icons(hwnd: HWND, make: impl Fn(i32) -> Option<*mut core::ffi::c_void>) {
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetSystemMetrics, SendMessageW, HICON, ICON_BIG, ICON_SMALL, SM_CXICON, SM_CXSMICON, WM_SETICON};
    for (kind, size) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
        unsafe {
            if let Some(h) = make(GetSystemMetrics(size)) {
                let old = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(h as isize)));
                if old.0 != 0 {
                    let _ = DestroyIcon(HICON(old.0 as *mut _));
                }
            }
        }
    }
}

/// The window's icons made from `pic`, big and small; none: NetherFlow's again.
pub fn icon_pic(pic: Option<&image::RgbaImage>) {
    use windows::Win32::UI::WindowsAndMessaging::CreateIcon;
    PIC.store(pic.is_some(), Relaxed);
    let hwnd = HWND(ICONED.load(Relaxed) as *mut _);
    match pic {
        _ if hwnd.0.is_null() => {}
        None => icon(hwnd),
        Some(pic) => set_icons(hwnd, |s| {
            let i = image::imageops::resize(pic, s as u32, s as u32, image::imageops::FilterType::Lanczos3);
            let bgra: Vec<u8> = i.pixels().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            let mask = vec![0u8; (s as usize).div_ceil(16) * 2 * s as usize]; // (all shown: the colours' own alpha says how)
            unsafe { CreateIcon(None, s, s, 1, 32, mask.as_ptr(), bgra.as_ptr()).ok().map(|h| h.0) }
        }),
    }
}

/// The taskbar dark? Windows' "Choose your mode": SystemUsesLightTheme 0, the taskbar's and Start's colours dark; 1, or
/// none, light. Only read — in tests NETHERFLOW_TASKBAR=dark|light, or their own switch, stands in for it: a test never
/// changes Windows' colours
fn dark() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    match (TASKBAR.load(Relaxed), std::env::var("NETHERFLOW_TASKBAR").as_deref()) {
        (1, _) | (0, Ok("dark")) => return true,
        (2, _) | (0, Ok("light")) => return false,
        _ => {}
    }
    let (mut light, mut n) = (1u32, 4u32);
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut u32 as *mut _), Some(&mut n)) };
    light == 0
}

/// Windows' colours switched (WM_SETTINGCHANGE, "ImmersiveColorSet" — light or dark mode, the accent): the icons again, in
/// the taskbar's colour now. Both frames' windows' messages pass here first (step_proc; screen.rs, live)
pub fn colours(h: HWND, m: u32, l: LPARAM) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE;
    if m == WM_SETTINGCHANGE && l.0 != 0 && unsafe { PCWSTR(l.0 as *const u16).to_string() }.is_ok_and(|s| s == "ImmersiveColorSet") {
        icon(h);
    }
}

/// Windows' "Choose your mode" watched where Windows keeps it (Personalize, only read; RegNotifyChangeKeyValue, as
/// Chromium watches it): the icons put on again at each change there, Windows' message or not — "ImmersiveColorSet"
/// can come before the value is written, and the icons were then put on again in the old colour, and stayed so. On a
/// thread of its own, from the first icon on
fn watch() {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_QUERY_VALUE, REG_NOTIFY_CHANGE_LAST_SET};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
    std::thread::spawn(|| unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), None, KEY_NOTIFY | KEY_QUERY_VALUE, &mut key).is_err() {
            return; // (the message alone, then: colours)
        }
        let Ok(ev) = CreateEventW(None, false, false, None) else { return };
        WAKE.store(ev.0 as isize, Relaxed);
        let arm = || RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, Some(ev), true).is_ok();
        let mut armed = arm();
        while armed {
            WaitForSingleObject(ev, INFINITE);
            armed = arm(); // (watched again before it's read: a value written just after — Windows writes two — wakes it again)
            icon(HWND(ICONED.load(Relaxed) as *mut _));
            WOKE.fetch_add(1, Relaxed);
        }
    });
}

/// (the tests' own switch of the taskbar's colour, told the window as Windows tells it — through its messages, as a real
/// switch comes; a time limit, as this frame's window answers on a thread of its own. `late`: the message first, while
/// the colour read is still the old one, then the new one written — the watch is woken as Windows wakes it — and waited
/// for, a second at most)
pub fn taskbar(dark: bool, late: bool) {
    use windows::core::w;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::SetEvent;
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_NORMAL, WM_SETTINGCHANGE};
    let hwnd = HWND(ICONED.load(Relaxed) as *mut _);
    let tell = || unsafe { SendMessageTimeoutW(hwnd, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_NORMAL, 2000, None) };
    if late {
        tell();
    }
    TASKBAR.store(if dark { 1 } else { 2 }, Relaxed);
    if !late {
        tell();
        return;
    }
    let (woke, t) = (WOKE.load(Relaxed), Instant::now());
    let _ = unsafe { SetEvent(HANDLE(WAKE.load(Relaxed) as *mut _)) };
    while WOKE.load(Relaxed) == woke && t.elapsed() < Duration::from_secs(1) {
        // (the icons it sends taken in meanwhile: with eframe's frame this is the window's own thread)
        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::PeekMessageW(&mut msg, None, 0, 0, windows::Win32::UI::WindowsAndMessaging::PM_NOREMOVE) };
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// (the tests' check: the window's two icons as Windows gives them out — "big <width> small <width> <colour>", in
/// pixels, 0 for none; the colour their ink's, white or black, "mixed" when the two differ)
pub fn icons() -> String {
    use windows::Win32::Graphics::Gdi::{DeleteObject, GetBitmapBits, GetObjectW, BITMAP};
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, SendMessageW, HICON, ICONINFO, ICON_BIG, ICON_SMALL, WM_GETICON};
    let hwnd = HWND(ICONED.load(Relaxed) as *mut _);
    let read = |kind: u32| unsafe {
        let h = SendMessageW(hwnd, WM_GETICON, Some(WPARAM(kind as usize)), None).0;
        let mut ii = ICONINFO::default();
        if h == 0 || GetIconInfo(HICON(h as *mut _), &mut ii).is_err() {
            return (0, "none");
        }
        let mut bm = BITMAP::default();
        GetObjectW(ii.hbmColor.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut BITMAP as *mut _));
        // (the ink: its pixels' brightness against how much each shows — 255 against at most 255 when white, as their
        // colours are kept whole or by how much they show; nothing when black)
        let mut px = vec![0u8; (bm.bmWidthBytes * bm.bmHeight).max(0) as usize];
        GetBitmapBits(ii.hbmColor, px.len() as i32, px.as_mut_ptr() as *mut _);
        let (mut ink, mut shown) = (0u64, 0u64);
        for p in px.chunks_exact(4).filter(|p| bm.bmBitsPixel == 32 && p[3] > 0) {
            ink += (p[0] as u64 + p[1] as u64 + p[2] as u64) / 3;
            shown += p[3] as u64;
        }
        let _ = (DeleteObject(ii.hbmColor.into()), DeleteObject(ii.hbmMask.into()));
        (bm.bmWidth, if shown == 0 { "none" } else if ink * 2 > shown { "white" } else { "black" })
    };
    let ((big, a), (small, b)) = (read(ICON_BIG), read(ICON_SMALL));
    format!("big {big} small {small} {}", if a == b { a } else { "mixed" })
}

/// The window's messages, before winit has them: a resize step's new size as Windows works it out (WM_NCCALCSIZE), and
/// Windows having put it on (WM_WINDOWPOSCHANGED), which waits for the frame drawn at it.
unsafe extern "system" fn step_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallWindowProcW, IsIconic, NCCALCSIZE_PARAMS, PBT_APMSUSPEND, WINDOWPOS, WM_ENDSESSION, WM_NCCALCSIZE, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_WINDOWPOSCHANGED, WNDPROC};
    colours(h, m, l); // (Windows' colours switched: the icon follows the taskbar's)
    if m == WM_QUERYENDSESSION || (m == WM_ENDSESSION && w.0 != 0) || (m == WM_POWERBROADCAST && w.0 == PBT_APMSUSPEND as usize) {
        save(); // (Windows ending the session, or the PC going to sleep: what waits to be written, written now)
    }
    let mut k = 0; // (the step put on now)
    if m == windows::Win32::UI::WindowsAndMessaging::WM_NCHITTEST && WHOLE.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return LRESULT(windows::Win32::UI::WindowsAndMessaging::HTCLIENT as isize); // (full screen: no edge to size it by)
    }
    if m == WM_WINDOWPOSCHANGED {
        let whole = *WHOLE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = whole {
            use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
            let mut r = windows::Win32::Foundation::RECT::default();
            if unsafe { !IsIconic(h).as_bool() && GetWindowRect(h, &mut r).is_ok() } && [r.left, r.top, r.right, r.bottom] != s {
                LEFT.store(true, Relaxed);
            }
        }
        trace(|| {
            let p = unsafe { &*(l.0 as *const WINDOWPOS) };
            format!("applied {}x{}", p.cx, p.cy)
        });
        let mut g = mail();
        if g.applied < g.step {
            (g.applied, k) = (g.step, g.step);
            drop(g);
            ring();
        }
    }
    said(m, w, l);
    if m == windows::Win32::UI::WindowsAndMessaging::WM_TIMER && w.0 == STILL {
        still(h, false); // (Windows' own animations back on: still)
        return LRESULT(0);
    }
    let asked = (m == WM_NCCALCSIZE && w.0 != 0).then(|| unsafe { (*(l.0 as *const NCCALCSIZE_PARAMS)).rgrc[0] });
    let r = unsafe { CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(WINIT_PROC.load(Relaxed)), h, m, w, l) };
    hold(h, m, l); // (the least size, after winit's own answer)
    if let Some(a) = asked {
        in_window(a, l);
    }
    if k > 0 {
        let t = Instant::now();
        let late = mb().1.wait_timeout_while(mail(), Duration::from_millis(33), |g| g.shown < k && !g.quit).map_or(true, |r| r.1.timed_out());
        trace(|| format!("step {k} waited {:.1} ms{}", t.elapsed().as_secs_f64() * 1000., if late { " TIMED OUT" } else { "" }));
    }
    if m == WM_NCCALCSIZE && w.0 != 0 && !unsafe { IsIconic(h) }.as_bool() {
        let c = unsafe { (*(l.0 as *const NCCALCSIZE_PARAMS)).rgrc[0] }; // (the client's new place, as winit left it)
        resized([(c.right - c.left).max(0) as u32, (c.bottom - c.top).max(0) as u32], true);
    }
    r
}

/// (the trace, NETHERFLOW_TRACE: what Windows does to the window — shown or hidden, placed with which flags, its style, its
/// size's kind — so a test sees full screen's way in and out never hide, minimise or restore it)
fn said(m: u32, w: WPARAM, l: LPARAM) {
    use windows::Win32::UI::WindowsAndMessaging::{STYLESTRUCT, WINDOWPOS, WM_SHOWWINDOW, WM_SIZE, WM_STYLECHANGED, WM_SYSCOMMAND, WM_WINDOWPOSCHANGED, WM_WINDOWPOSCHANGING};
    match m {
        WM_SHOWWINDOW => trace(|| format!("msg SHOWWINDOW {} {}", w.0, l.0)),
        WM_WINDOWPOSCHANGING | WM_WINDOWPOSCHANGED => trace(|| {
            let p = unsafe { &*(l.0 as *const WINDOWPOS) };
            format!("msg {} {},{} {}x{} flags {:#x}", if m == WM_WINDOWPOSCHANGING { "POSCHANGING" } else { "POSCHANGED" }, p.x, p.y, p.cx, p.cy, p.flags.0)
        }),
        WM_STYLECHANGED => trace(|| {
            let s = unsafe { &*(l.0 as *const STYLESTRUCT) };
            format!("msg STYLECHANGED {} {:#x} -> {:#x}", w.0 as i32, s.styleOld, s.styleNew)
        }),
        WM_SIZE => trace(|| format!("msg SIZE {} {}x{}", w.0, l.0 & 0xffff, (l.0 >> 16) & 0xffff)),
        WM_SYSCOMMAND => trace(|| format!("msg SYSCOMMAND {:#x}", w.0 & 0xfff0)),
        _ => {}
    }
}

/// Windows ending the session (shut down, restart, sign out: WM_QUERYENDSESSION, then WM_ENDSESSION) or the PC going to
/// sleep: what waits to be written (store.json, 30 s after a change) written now by the app, on the drawing thread, and
/// this one waits for it — 4 s at most, Windows' own wait being 5: once WM_ENDSESSION is answered, the process can be
/// ended at any moment. (eframe's frame, --old-frame: none — its app runs on its window's own thread, out of reach of the
/// window's messages, and winit gives these to no hook: its msg_hook sees posted messages, these are sent. There a
/// shutdown still loses what changed in the last 30 s.)
fn save() {
    let mut m = mail();
    m.save += 1;
    let n = m.save;
    drop(m);
    ring();
    let _ = mb().1.wait_timeout_while(mail(), Duration::from_secs(4), |m| m.saved < n);
}

/// (App::save's storage: none — the app keeps its own, store.rs; eframe's isn't made, its persistence off)
struct Nothing;
impl eframe::Storage for Nothing {
    fn get_string(&self, _: &str) -> Option<String> {
        None
    }
    fn set_string(&mut self, _: &str, _: String) {}
    fn remove_string(&mut self, _: &str) {}
    fn flush(&mut self) {}
}

/// The client kept inside the window (WM_NCCALCSIZE, after winit's: `asked` the window's new place). winit keeps
/// Windows' shadow round a frameless window by moving its client a pixel down, bottom too: its last row lay past the
/// window's, and the compositor squeezed every frame into the rows it shows — each row resampled, text and icons
/// blurred, most in the middle (1080 rows into 1079: a frame's row 540 half on each of two). The client now ends
/// where the window does, a row shorter, each of a frame's rows on one of the screen's. (Maximised or full screen:
/// winit's own place, untouched.)
pub fn in_window(asked: windows::Win32::Foundation::RECT, l: LPARAM) {
    use windows::Win32::UI::WindowsAndMessaging::NCCALCSIZE_PARAMS;
    let c = unsafe { &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0] };
    if c.top == asked.top + 1 && c.bottom == asked.bottom + 1 {
        c.bottom = asked.bottom;
    }
}

/// The window's client worked out again (once its procedure's in: in_window), for the first time too; and the window a
/// row taller, so its client is the size it was asked to be (a test's 1280x800 too) — that row not held to the least
/// (SWP_NOSENDCHANGING: hold), the start's size kept as asked, as before (a test's 900x560 too).
pub fn reframe(hwnd: HWND) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect, IsZoomed, SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSENDCHANGING, SWP_NOSIZE, SWP_NOZORDER};
    let _ = unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    let (mut w, mut c) = (RECT::default(), RECT::default());
    if unsafe { GetWindowRect(hwnd, &mut w).is_ok() && GetClientRect(hwnd, &mut c).is_ok() && !IsZoomed(hwnd).as_bool() } && c.bottom == w.bottom - w.top - 1 {
        let _ = unsafe { SetWindowPos(hwnd, None, 0, 0, w.right - w.left, w.bottom - w.top + 1, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING) };
    }
}

/// A new size: frames are drawn at it from now on. A step of a resize (`wait`: Windows is about to put it on — a drag's,
/// the full screen glide's) has its frame made first — laid out and tessellated, at the new size —, then the size is put
/// on just after the compositor's frame (at once when one has only just been), and the frame drawn and presented once
/// it's on: the compositor takes the window's size and what's ready a few ms before each refresh, and both are in well
/// before that. (A frame presented before its size was on showed, when the compositor came in between, cut to the old
/// size with black round it; one presented after the compositor's next, the last frame stretched: the size went on
/// before its frame was made, and a frame that took long to make — 9 ms, the glide's ends — missed it, off screen 1 to 3
/// a glide.)
fn resized(s: [u32; 2], wait: bool) {
    if s[0] < 64 || s[1] < 64 {
        return; // (minimised, or on its way)
    }
    let mut m = mail();
    if m.size == s {
        return;
    }
    let wait = wait && m.running;
    m.size = s;
    m.step += 1;
    let k = m.step;
    if !wait {
        m.applied = k; // (on already, or nothing on the screen yet)
    }
    drop(m);
    ring();
    trace(|| format!("announce {k} {}x{}{}", s[0], s[1], if wait { "" } else { " (told)" }));
    if wait {
        let m = mb().1.wait_timeout_while(mail(), Duration::from_millis(50), |m| m.made < k && !m.quit).unwrap_or_else(|e| e.into_inner()).0;
        // (the compositor's frame just gone: 5 ms of its 16 since, the frame's drawing — 3 ms, and the graphics card's —
        // still fits before the next)
        if m.flush_at.is_none_or(|t| t.elapsed() > Duration::from_millis(5)) {
            let n = m.flushes;
            drop(mb().1.wait_timeout_while(m, Duration::from_millis(25), |m| m.flushes == n && !m.quit));
        }
        trace(|| format!("put on {k}"));
    }
}

/// When the drawing thread next has something to do (None: not till it's told) — what the refreshes are counted for. Now,
/// too, while a frame's being made and till a refresh has come after it: the first after a rest is then begun at once.
fn wanted(m: &Mail) -> Option<Instant> {
    if m.quit || m.in_pass || m.step > m.shown || m.ticks <= m.taken {
        return Some(Instant::now());
    }
    // (out of sight, its passes are this far apart: draw's away)
    let hold = m.at.map(|t| t + Duration::from_millis(if m.info.minimized == Some(true) { 100 } else if m.covered { 33 } else { 0 }));
    let due = if m.new { Some(Instant::now()) } else { m.due };
    due.map(|d| hold.map_or(d, |h| d.max(h)))
}

/// Nothing to count the refreshes for: asleep till two of them before a frame's wanted, or till something comes. (Whether
/// it slept.)
fn doze() -> bool {
    let (mut m, mut slept) = (mail(), false);
    loop {
        let wait = match wanted(&m) {
            Some(t) => match t.checked_duration_since(Instant::now() + Duration::from_millis(33)) {
                Some(w) if !w.is_zero() => w,
                _ => return slept,
            },
            None => Duration::from_secs(3600),
        };
        slept = true;
        m = mb().1.wait_timeout(m, wait).unwrap_or_else(|e| e.into_inner()).0;
    }
}

/// The screen's refreshes, counted while frames are wanted: a frame is drawn at most once each.
fn ticks() {
    fn tick(m: &mut Mail) {
        let now = Instant::now();
        if let Some(g) = m.tick_at.map(|t| now.duration_since(t).as_secs_f32()).filter(|g| *g < 0.05) {
            m.period = if m.period > 0. { m.period * 0.9 + g * 0.1 } else { g };
        }
        m.ticks += 1;
        m.tick_at = Some(now);
    }
    // (as Windows' compositor makes them; one that comes back at once is no refresh — nothing was waiting. The first after
    // a rest can be near: begun anywhere between two)
    std::thread::spawn(|| loop {
        let least = Duration::from_micros(if doze() { 200 } else { 3000 });
        let t = Instant::now();
        let real = unsafe { DwmFlush() }.is_ok() && t.elapsed() >= least;
        if !real {
            std::thread::sleep(Duration::from_millis(16).saturating_sub(t.elapsed()));
        }
        let mut m = mail();
        if m.quit {
            break;
        }
        if real {
            trace(|| "flush".into());
            m.flushes += 1;
            m.flush_at = Some(Instant::now());
            tick(&mut m);
            drop(m);
            ring();
        }
    });
    // (and 60 a second when they don't come: the screen asleep, where they come 4 to 8 a second, or none — looked for since
    // the last rest's end)
    std::thread::spawn(|| {
        let mut since = Instant::now();
        loop {
            if doze() {
                since = Instant::now();
            }
            std::thread::sleep(Duration::from_micros(16_667));
            let mut m = mail();
            if m.quit {
                break;
            }
            let ago = |t: Option<Instant>, ms| t.is_none_or(|t| t.elapsed() > Duration::from_millis(ms));
            if ago(m.flush_at, 25) && ago(m.tick_at, 12) && ago(Some(since), 25) {
                tick(&mut m);
                drop(m);
                ring();
            }
        }
    });
}

/// The drawing thread: the app made and run here, a frame at each refresh when egui wants one, and at once for a
/// resize step.
fn draw(window: Arc<Window>, ctx: egui::Context, mut painter: egui_wgpu::winit::Painter, make: Make, proxy: EventLoopProxy<Ev>) {
    let rs = painter.render_state();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = rs.clone();
    let mut app = make(&cc);
    drop(cc);
    let mut frame = eframe::Frame::_new_kittest();
    frame.wgpu_render_state = rs;
    let t0 = Instant::now();
    let (mut tick, mut drawn, mut first, mut at) = (0, [0u32; 2], true, t0);
    let mut deltas = egui::TexturesDelta::default();
    let mut ahead_of_card = None; // (software graphics: the frame before the last handed over — below)
    // (at rest: software graphics drawn as before — a few frames a second, main.rs; the last frame's shapes, when it
    // last changed, the frame before's clock and egui's own clock's lead on it — rest)
    let soft = painter.render_state().is_some_and(|r| r.adapter.get_info().device_type == wgpu::DeviceType::Cpu);
    let (mut last, mut moved, mut was, mut off, mut scale) = (Vec::<egui::epaint::ClippedShape>::new(), t0, 0f64, 0f64, 0f32);
    // (wholly under another app's window in front — a game full screen or borderless, a video full screen, a maximized
    // window —: nothing of it to see, so nothing drawn, as minimised — the card left to the game; what the app does goes
    // on, 30 times a second at most: the island's beat. Asked of Windows once a pass; off the screen (the tests) never:
    // island/win.rs's covered)
    let (mut covered, on_screen) = (false, !std::env::args().any(|a| a == "--offscreen"));
    if std::env::var_os("NETHERFLOW_COVER").is_some_and(|v| v == "on") {
        crate::island::COVER_TEST.store(1, Relaxed); // (the tests: covered from the first pass on, till a cover:off press)
    }
    loop {
        let (mut raw, info, size, step, ahead, rested, woken, told, period, painted) = {
            let mut m = mail();
            // (minimised: nothing drawn, and 10 a second at most — eframe's pace for a hidden window, whose app's logic()
            // it runs: a song's end or a media key is still heard)
            let ready = |m: &Mail| {
                let away = m.info.minimized == Some(true) && at.elapsed() < Duration::from_millis(100) || covered && at.elapsed() < Duration::from_millis(33);
                m.quit || m.save > m.saved || m.step > m.shown || !away && m.ticks > tick && (m.new || m.due.is_some_and(|d| d <= Instant::now())) && put_on()
            };
            while !ready(&m) {
                m = mb().1.wait(m).unwrap_or_else(|e| e.into_inner());
            }
            if m.quit {
                break;
            }
            if m.save > m.saved {
                let n = m.save;
                drop(m);
                app.save(&mut Nothing); // (Windows ending the session, or going to sleep: save — between two frames)
                mail().saved = n;
                ring();
                continue;
            }
            at = Instant::now();
            tick = m.ticks;
            (m.at, m.taken) = (Some(at), tick);
            let told = std::mem::take(&mut m.new);
            m.due = None;
            let (rested, woken) = (!std::mem::take(&mut m.at_once), std::mem::take(&mut m.woken));
            m.in_pass = true;
            let period = if m.period > 0. { m.period } else { 1. / 60. };
            (m.input.take(), m.info.clone(), m.size, m.step, m.step > m.shown, rested, woken, told, period, std::mem::take(&mut m.painted))
        };
        let ppp = ctx.zoom_factor() * info.native_pixels_per_point.unwrap_or(1.);
        covered = match crate::island::COVER_TEST.load(Relaxed) {
            1 => true,
            2 => false,
            _ => on_screen && crate::island::covered(ICONED.load(Relaxed)),
        };
        crate::island::COVERED.store(covered, Relaxed);
        let minimized = info.minimized == Some(true) || covered;
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32) / ppp));
        raw.viewport_id = ViewportId::ROOT;
        raw.viewports.insert(ViewportId::ROOT, info);
        // (the frame after a rest — none drawn while nothing moved, below —: what moves steps by a refresh's length, as it
        // would have with a frame at each refresh all along, never by the whole rest — egui's clock leaves out the rest
        // when the window's told something or woken, and its guess of a frame's length is a refresh's; the app's own
        // clock is the real one: smooth.rs's rested. One asked for by a clock — what egui waits for itself, a word's end —
        // keeps the real time)
        let now = t0.elapsed().as_secs_f64();
        let rested = rested && !soft; // (software graphics: as before)
        if rested && (told || woken) {
            off += (now - was - period as f64).max(0.);
        }
        was = now;
        raw.time = Some(now - off);
        if rested {
            raw.predicted_dt = period;
        }
        crate::smooth::rest(rested.then_some(period));
        app.raw_input_hook(&ctx, &mut raw);
        let out = ctx.run_ui(raw, |ui| {
            (ASKING.store(true, Relaxed), ASKED.store(false, Relaxed));
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
            ASKING.store(false, Relaxed);
        });
        let (mut shots, mut cmds, mut quit) = (Vec::new(), Vec::new(), false);
        for c in out.viewport_output.into_values().flat_map(|v| v.commands) {
            match c {
                ViewportCommand::Screenshot(s) => shots.push(s),
                ViewportCommand::Close => quit = true,
                c => cmds.push(c),
            }
        }
        // (lighter at rest: nothing asked for and this frame the same as the last — its shapes, its letters' and pictures'
        // textures, its scale —, it isn't drawn, and the window rests: no frame made till one's asked for, the window's
        // told something, or a second's gone by — what changes on time with no ask of its own shows by then. One that
        // changed: the next made and drawn for a second more, as frames were all along)
        let mut fresh = true;
        if !minimized && !soft {
            let asked = ASKED.load(Relaxed);
            let same = !asked && out.textures_delta.is_empty() && out.pixels_per_point == scale && crate::smooth::same(&out.shapes, &last);
            if asked {
                (moved, last) = (Instant::now(), Vec::new()); // (not compared: the frames come anyway)
            } else if !same {
                (moved, scale) = (Instant::now(), out.pixels_per_point);
                last.clone_from(&out.shapes);
            }
            // (… drawn still when the last, as it was drawn, asked for this one at once — a picture of the backdrop's own
            // still to make, gfx.rs)
            fresh = !(same && !painted && shots.is_empty() && !ahead && size == drawn);
            if moved.elapsed() < Duration::from_secs(1) {
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        } else {
            last = Vec::new();
        }
        deltas.append(out.textures_delta);
        let draws = (!minimized || !shots.is_empty()) && fresh;
        let prims = if draws { ctx.tessellate(out.shapes, out.pixels_per_point) } else { Vec::new() };
        trace(|| format!("made {step}"));
        // (the frames' size changed only now, just before the first at it — before a step's size is put on: the frames'
        // own resize takes a few ms)
        if draws && size != drawn {
            if let (Some(w), Some(h)) = (NonZeroU32::new(size[0]), NonZeroU32::new(size[1])) {
                painter.on_window_resized(ViewportId::ROOT, w, h);
            }
            drawn = size;
        }
        let waited = Instant::now();
        if ahead {
            // (a step's frame made: its size put on now — resized —, and the frame presented once Windows has — its
            // WM_WINDOWPOSCHANGED says so)
            mail().made = step;
            ring();
            let _ = mb().1.wait_timeout_while(mail(), Duration::from_millis(60), |m| m.applied < step && !m.quit);
        }
        let waited = waited.elapsed();
        if draws {
            crate::smooth::DRAWN.fetch_add(1, Relaxed);
            let clear = app.clear_color(&ctx.global_style().visuals);
            PAINTING.store(true, Relaxed);
            painter.paint_and_update_textures(ViewportId::ROOT, out.pixels_per_point, clear, &prims, &mut deltas, shots, &window);
            PAINTING.store(false, Relaxed);
            trace(|| format!("presented {step} {}x{}{}", size[0], size[1], if ahead { " (step)" } else { "" }));
        }
        crate::smooth::made(at.elapsed().saturating_sub(waited).as_secs_f32()); // (the tests' meter: the frame's making — smooth.rs)
        {
            let mut m = mail();
            m.shown = step;
            m.running = true;
            m.quit |= quit;
            m.in_pass = false;
            m.covered = covered;
        }
        ring();
        // (software graphics: nothing held the frames back — shown with no wait, they were made far faster than the
        // processor could draw them, and each one still to be drawn kept its pictures and numbers in the app's memory,
        // growing by hundreds of MB, the screen tens of seconds behind. The next is made once the one before this is
        // drawn; a card holds them back itself. The window's thread told first: never kept waiting by it)
        if let Some(rs) = painter.render_state().filter(|_| soft && draws) {
            if let Some(before) = ahead_of_card.replace(rs.queue.submit([])) {
                let _ = rs.device.poll(wgpu::PollType::Wait { submission_index: Some(before), timeout: None });
            }
        }
        if uncloak(&mut first, draws) {
            // (the first frame on the screen: the graphics card done with it, the compositor's next frame past — it's in
            // there —, then the window uncloaked: start)
            if let Some(rs) = painter.render_state() {
                let _ = rs.device.poll(wgpu::PollType::wait_indefinitely());
            }
            let _ = unsafe { DwmFlush() };
            cloak(HWND(ICONED.load(Relaxed) as *mut _), false);
        }
        let _ = proxy.send_event(Ev::Out(out.platform_output, cmds));
    }
    app.on_exit();
    mail().saved = u64::MAX; // (all written: a save asked for since, or still to be, waits no more)
    ring();
    drop(app);
    drop(painter);
    let _ = proxy.send_event(Ev::Done);
}

/// The window uncloaked at the first pass that drew a frame, never at one that drew none (minimised, or under another
/// app's window): it would be on the screen empty — white — till the next.
fn uncloak(first: &mut bool, draws: bool) -> bool {
    draws && std::mem::take(first)
}

/// For the resize tests (NETHERFLOW_TRACE=<file>): what each step and frame did, and when — in seconds by Windows'
/// performance counter, the probe's clock too (tools/resize-test's timeline.py puts the two together).
fn trace(l: impl FnOnce() -> String) {
    use std::io::Write;
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    static F: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();
    if let Some(f) = F.get_or_init(|| std::env::var_os("NETHERFLOW_TRACE").and_then(|p| std::fs::File::create(p).ok()).map(Mutex::new)) {
        let (mut c, mut q) = (0, 1);
        let _ = unsafe { (QueryPerformanceCounter(&mut c), QueryPerformanceFrequency(&mut q)) };
        let _ = writeln!(f.lock().unwrap_or_else(|e| e.into_inner()), "{:.6} {}", c as f64 / q as f64, l());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a window cloaked, then shown, is shown but never on the screen; uncloaked from another thread (the drawing
    // thread's, at its first frame) it's on it — a plain window far off the screen, never seen
    #[test]
    fn the_window_is_cloaked_till_its_first_frame() {
        use windows::core::w;
        use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, IsWindowVisible, ShowWindow, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WS_POPUP};
        let cloaked = |h: HWND| {
            let mut c = 0u32;
            let _ = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4) };
            c != 0
        };
        let h = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, -4000, -4000, 200, 100, None, None, None, None) }.unwrap();
        cloak(h, true);
        let _ = unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
        assert!(unsafe { IsWindowVisible(h) }.as_bool() && cloaked(h));
        let raw = h.0 as isize;
        std::thread::spawn(move || cloak(HWND(raw as *mut _), false)).join().unwrap();
        assert!(!cloaked(h));
        let _ = unsafe { DestroyWindow(h) };
    }

    // the refreshes are counted only for a frame that's wanted: now while something came, a frame's made, a size waits or
    // none has come since the last frame; at rest at the time asked for, or not at all; minimised or covered, no sooner
    // than its next pass
    #[test]
    fn refreshes_are_counted_only_for_a_frame() {
        let began = Instant::now();
        let ms = |t: Option<Instant>| t.map(|t| t.saturating_duration_since(began).as_millis());
        let soon = |m: &Mail| ms(wanted(m)).is_some_and(|d| d < 900);
        let rest = |f: fn(&mut Mail)| {
            let mut m = Mail { ticks: 8, taken: 7, at: Some(began), ..Default::default() };
            f(&mut m);
            m
        };
        assert_eq!(ms(wanted(&rest(|_| {}))), None);
        let now: [fn(&mut Mail); 5] = [|m| m.new = true, |m| m.in_pass = true, |m| m.step = 1, |m| m.taken = 8, |m| m.quit = true];
        assert!(now.iter().all(|f| soon(&rest(*f))));
        let mut m = rest(|_| {});
        m.due = Some(began + Duration::from_secs(1));
        assert_eq!(ms(wanted(&m)), Some(1000));
        (m.new, m.covered, m.at) = (true, true, Some(began + Duration::from_secs(9)));
        assert_eq!(ms(wanted(&m)), Some(9033));
        m.info.minimized = Some(true);
        assert_eq!(ms(wanted(&m)), Some(9100));
    }

    // the window uncloaked once, at the first pass that drew — passes that drew nothing before it (covered, minimised)
    // leave it cloaked
    #[test]
    fn the_window_is_uncloaked_at_its_first_drawn_frame() {
        let mut first = true;
        let passes = [false, false, true, true, false, true].map(|d| uncloak(&mut first, d));
        assert_eq!(passes, [false, false, true, false, false, false]);
    }

    // a full screen glide's asks keep their order across frames — its last place, full screen on, then off, the way back
    // — however many frames' asks the window's thread takes at once; only places side by side fold into the newest
    #[test]
    fn the_glides_asks_keep_their_order() {
        let take = || std::mem::take(&mut *PUTS.lock().unwrap());
        take();
        let (a, b, c) = ([0, 0, 1800, 1000], [0, 0, 1920, 1080], [0, 0, 1880, 1060]);
        for p in [Put::At(a), Put::At(b), Put::Whole(true), Put::Whole(false), Put::Mark(true), Put::At(c)] {
            put(p);
        }
        assert_eq!(take(), [Put::At(b), Put::Whole(true), Put::Whole(false), Put::Mark(true), Put::At(c)]);
    }
}
