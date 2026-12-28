// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The Android app's Rust side: this same program, built as the app's own library (Cargo.toml's netherflow_android),
//! under the Kotlin app (android/). The screens are Kotlin's (phone.rs says what they show); this program's thread,
//! "core", runs the app and draws the backdrop and the player's stage on the picture behind them (a SurfaceView's) —
//! out of sight it draws nothing and the music goes on. The graphics card can fall over, or never answer — some phones'
//! do as another app is opened —: the app is kept apart from it (at_card), goes on without, and another's opened in its
//! place once it's looked at. Its store is in the app's own files folder; a test's words come from args.txt there, one
//! a line.
//! The bridge, both ways: `to_kotlin(kind, data)` calls Core.fromRust; Core.nativeSend(kind, data) lands in `take()`, the
//! core woken for it.
//! What the program writes (stdout, stderr: its eprintln!s, Rust's panics) goes to the system's log, tag NetherFlow.
use eframe::{egui, egui_wgpu, egui_wgpu::wgpu};
use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

static VM: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new(); // (and Kotlin's Core, its class)
static ARGS: OnceLock<Vec<String>> = OnceLock::new();
static CTX: OnceLock<egui::Context> = OnceLock::new();
static INBOX: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}
extern "C" {
    fn pipe(fds: *mut c_int) -> c_int;
    fn dup2(old: c_int, new: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, n: usize) -> isize;
}

/// A line in the system's log (adb logcat -s NetherFlow).
pub fn log(s: &str) {
    let Ok(t) = CString::new(s.replace('\0', " ")) else { return };
    unsafe { __android_log_write(4, c"NetherFlow".as_ptr(), t.as_ptr()) };
}

// (stdout and stderr: on Android nobody reads them — a pipe of their own, each line into the system's log)
fn catch_output() {
    let mut fds = [0 as c_int; 2];
    if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
        return;
    }
    unsafe {
        dup2(fds[1], 1);
        dup2(fds[1], 2);
    }
    let fd = fds[0];
    let _ = std::thread::Builder::new().name("log".into()).spawn(move || {
        let (mut buf, mut line) = ([0u8; 4096], Vec::new());
        loop {
            let n = unsafe { read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            for &b in &buf[..n as usize] {
                if b == b'\n' {
                    log(&String::from_utf8_lossy(&line));
                    line.clear();
                } else {
                    line.push(b);
                }
            }
        }
    });
}

/// The app begun (Core.kt, once in a process): `files`, its own folder; `ppp`, the screen's pixels in a point.
#[no_mangle]
pub extern "system" fn Java_io_github_volodya_1rua_netherflow_Core_nativeStart(mut env: JNIEnv, class: JClass, context: JObject, files: JString, ppp: f32) {
    catch_output();
    let (Ok(vm), Ok(class), Ok(context), Ok(files)) = (env.get_java_vm(), env.new_global_ref(&class), env.new_global_ref(&context), env.get_string(&files).map(String::from)) else { return };
    // (the crates that look for Java and the app by themselves: the sound's way out, the fonts)
    unsafe { ndk_context::initialize_android_context(vm.get_java_vm_pointer().cast(), context.as_raw().cast()) };
    std::mem::forget(context);
    let _ = VM.set((vm, class));
    let files = std::path::PathBuf::from(files);
    // (Android's temporary folder isn't an app's to write: its own cache folder, beside files)
    if let Some(cache) = files.parent().map(|p| p.join("cache")) {
        std::env::set_var("TMPDIR", cache);
    }
    std::env::set_var("HOME", &files);
    // (the person's own store where Windows keeps it, under LOCALAPPDATA — here the app's own files folder: files/
    // NetherFlow-Native, never a --profile, which the app takes for a test's)
    std::env::set_var("LOCALAPPDATA", &files);
    let mut a = vec!["netherflow".to_string()];
    if let Ok(t) = std::fs::read_to_string(files.join("args.txt")) {
        // (a word a line: spaces kept; NETHERFLOW_…=…: a test's own switch)
        for l in t.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match l.split_once('=').filter(|(k, _)| k.starts_with("NETHERFLOW_")) {
                Some((k, v)) => std::env::set_var(k, v),
                None => a.push(l.to_string()),
            }
        }
    }
    log(&format!("start: {}", a.join(" ")));
    netherflow_sound::media::set_hook(media); // (the phone's media controls: the song and its state, to the Kotlin side)
    let _ = ARGS.set(a);
    mail().ppp = ppp;
    let _ = crate::MAIN_AT.set(crate::epoch_ms());
    let _ = std::thread::Builder::new().name("core".into()).stack_size(16 << 20).spawn(core);
}

// What the core waits for: the picture behind the screens (Kotlin's SurfaceView), its size, and whether something woke it.
struct Mail {
    window: Option<Window>, // (one just come: not yet the core's)
    size: [u32; 2],
    ppp: f32,
    lost: bool, // (Android takes the picture back: Kotlin waits till the core has let go)
    woken: bool,
    pressed: bool, // (a finger's press: answered at once, not at the next picture)
    due: Option<Instant>, // (what egui asked for: a pass by then)
}
struct Window(std::ptr::NonNull<c_void>);
unsafe impl Send for Window {} // (a native window is any thread's)
static MAIL: Mutex<Mail> = Mutex::new(Mail { window: None, size: [0; 2], ppp: 2., lost: false, woken: false, pressed: false, due: None });
static RING: Condvar = Condvar::new();
fn mail() -> MutexGuard<'static, Mail> {
    lock(&MAIL)
}

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(w: *mut c_void);
}

/// The picture behind the screens come, or changed size; null: taken back — returns once the core draws there no more.
#[no_mangle]
pub extern "system" fn Java_io_github_volodya_1rua_netherflow_Core_nativeSurface(env: JNIEnv, _: JClass, surface: JObject, w: jni::sys::jint, h: jni::sys::jint, hz: f32) {
    HZ.store(hz.to_bits(), Relaxed);
    let mut m = mail();
    if surface.is_null() {
        drop(m.window.take().map(|w| unsafe { ANativeWindow_release(w.0.as_ptr()) }));
        (m.lost, m.woken, m.size) = (true, true, [0; 2]);
        SURFACE.store(false, Relaxed); // (a new one may come before the core has let this one go)
        RING.notify_all();
        drop(RING.wait_timeout_while(m, Duration::from_secs(4), |m| m.lost));
        return;
    }
    if m.size != [w as u32, h as u32] || !SURFACE.load(Relaxed) {
        if !SURFACE.swap(true, Relaxed) {
            m.window = std::ptr::NonNull::new(unsafe { ANativeWindow_fromSurface(env.get_raw().cast(), surface.as_raw().cast()) }).map(Window);
        }
        m.size = [w as u32, h as u32];
    }
    m.woken = true;
    RING.notify_all();
}
static SURFACE: AtomicBool = AtomicBool::new(false); // (Kotlin's picture is here, taken or to be taken by the core)
static HZ: AtomicU32 = AtomicU32::new(0); // (the screen's refreshes a second, as bits)

// The app's thread: made with the first picture to draw on, then a pass whenever something moves, is pressed or comes —
// a frame at each refresh at most, each second one on a screen of 110 or more a second (what's drawn here drifts slowly;
// the screens over it, Kotlin's, move at the screen's own pace). Out of sight: ten passes a second, nothing drawn — a
// song's end starts the next, a media key is heard.
// What a background costs this phone's graphics, whichever they are, learnt once and kept (settings.rs: phone_learnt): at
// rest a phone slows its graphics down till they're just quick enough, and a picture then takes as long as it may — so it's
// drawn over and over for a tenth of a second, which has them at their quickest, and then as long again, timed.
#[derive(Default)]
struct Learn {
    step: u8,
}
impl Learn {
    // (this picture's work was handed over at `at`: is it one of the two? and the next to be one? `scene`: the background's
    // that isn't known yet. What it costs, once timed: ms, drawn so many times over)
    fn after(&mut self, scene: Option<u32>, rs: &egui_wgpu::RenderState, at: Instant) -> Option<(f32, u32)> {
        use crate::gfx::{DREW, TIMES};
        let n = TIMES.swap(1, Relaxed);
        if scene.is_none_or(|k| DREW.load(Relaxed) != k) {
            self.step = 0;
            return None;
        }
        if self.step == 0 {
            self.step = 1;
            TIMES.store(2, Relaxed);
            return None;
        }
        if rs.device.poll(soon()).is_err() {
            self.step = 0;
            return None;
        }
        let ms = at.elapsed().as_secs_f32() * 1e3 / n as f32;
        if self.step < 3 {
            self.step += 1;
            TIMES.store((90. / ms).ceil().clamp(2., 40.) as u32, Relaxed);
            return None;
        }
        self.step = 0;
        Some((ms, n))
    }
}

// The screens' own pictures first, this one behind them: a device whose work takes the lowest place in the graphics' queue
// (Vulkan's global priority), so a dear background holds up none of theirs. None where a phone has no such thing: the usual.
fn behind(instance: &wgpu::Instance, to: Option<&wgpu::Surface<'static>>, cfg: &egui_wgpu::WgpuConfiguration) -> Option<egui_wgpu::WgpuSetupExisting> {
    #[repr(C)]
    struct Place {
        kind: i32, // (VkDeviceQueueGlobalPriorityCreateInfo)
        next: *const c_void,
        place: i32,
    }
    let low = Place { kind: 1_000_174_000, next: std::ptr::null(), place: 128 }; // (low: 128, usual: 256)
    let egui_wgpu::WgpuSetup::CreateNew(s) = &cfg.wgpu_setup else { return None };
    let adapter = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN)).into_iter().find(|a| a.get_info().device_type != wgpu::DeviceType::Cpu && to.is_none_or(|s| a.is_surface_supported(s)))?;
    let want = (s.device_descriptor)(&adapter);
    let open = unsafe {
        let hal = adapter.as_hal::<wgpu::hal::api::Vulkan>()?;
        let name = [c"VK_KHR_global_priority", c"VK_EXT_global_priority"].into_iter().find(|n| hal.physical_device_capabilities().supports_extension(n))?;
        hal.open_with_callback(want.required_features, &want.required_limits, &want.memory_hints, Some(Box::new(|a| {
            a.extensions.push(name);
            a.queue_create_infos[0].p_next = std::ptr::from_ref(&low).cast();
        })))
    };
    let (device, queue) = unsafe { adapter.create_device_from_hal(open.ok()?, &want) }.ok()?;
    log("the graphics: behind the screens' own work");
    Some(egui_wgpu::WgpuSetupExisting { instance: instance.clone(), adapter, device, queue })
}

fn nice(n: c_int) {
    extern "C" {
        fn gettid() -> c_int;
        fn setpriority(which: c_int, who: u32, nice: c_int) -> c_int;
    }
    unsafe { setpriority(0, gettid() as u32, n) };
}
// (what it gives; None: it fell over)
fn caught<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

fn core() {
    nice(-4); // (Android's THREAD_PRIORITY_DISPLAY: under the screens' own thread)
    let o = crate::opts();
    crate::crash::init(crate::profile_dir(&o), false, o.software);
    crate::net::init(match o.net.as_deref() {
        Some("real") => None,
        Some(at) => Some(at.trim_end_matches('/').to_string()),
        None => (o.offscreen || o.demo).then(String::new),
    });
    let ctx = egui::Context::default();
    // (every script the app's own faces lack: the phone's own, as eframe does it on a computer)
    ctx.add_font_provider(std::sync::Arc::new(egui_system_font_provider::SystemFontProvider::new()));
    ctx.set_request_repaint_callback(|i| {
        let mut m = mail();
        let at = Instant::now() + i.delay.min(Duration::from_secs(3600));
        if m.due.is_none_or(|d| at < d) {
            m.due = Some(at);
            RING.notify_all();
        }
    });
    crate::Kept::ahead(crate::profile_dir(&o)); // (what's kept, read beside all this: main.rs)
    let card = caught(|| new_card(crate::graphics(&o))).unwrap_or_else(|| Err("they fell over".into())).map_err(|e| {
        log(&format!("no graphics: {e}"));
        give_back();
    });
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = card.as_ref().ok().map(|c| c.rs.clone());
    let mut app = crate::App::new(&cc, o);
    app.phone.room = card.as_ref().map_or(8.3, |c| c.room);
    drop(cc);
    watch();
    let t0 = Instant::now();
    run(Box::new(Life { app, ctx, t0, falls: 0, since: t0 }), card.ok(), 0);
}

// The graphics card, and what's drawn on: the picture behind the screens.
struct Card {
    on: Option<On>, // (first: it goes before its card does)
    rs: egui_wgpu::RenderState,
    stretch: bool,
    room: f32,
    none: u32, // (how many pictures running found no place to be drawn)
    fine: bool, // (one's been drawn, since the app was last out of sight)
}
fn new_card(mut cfg: egui_wgpu::WgpuConfiguration) -> Result<Card, String> {
    let instance = pollster::block_on(cfg.wgpu_setup.new_instance());
    // (the first picture waited for a moment: the card chosen is one that can draw there)
    drop(RING.wait_timeout_while(mail(), Duration::from_secs(3), |m| m.window.is_none()));
    let on = take_window(&instance);
    if let egui_wgpu::WgpuSetup::CreateNew(s) = &mut cfg.wgpu_setup {
        // (Vulkan where the phone has it, else OpenGL)
        s.native_adapter_selector = Some(std::sync::Arc::new(|all: &[wgpu::Adapter], to: Option<&wgpu::Surface<'_>>| {
            all.iter().filter(|a| to.is_none_or(|s| a.is_surface_supported(s))).max_by_key(|a| (a.get_info().backend == wgpu::Backend::Vulkan, a.get_info().device_type != wgpu::DeviceType::Cpu)).cloned().ok_or_else(|| "no graphics that can show the app".to_string())
        }));
    }
    let low = behind(&instance, on.as_ref().map(|s| &s.0), &cfg);
    let room = if low.is_some() { 12. } else { 8.3 };
    if let Some(low) = low {
        cfg.wgpu_setup = egui_wgpu::WgpuSetup::Existing(low);
    }
    let rs = pollster::block_on(egui_wgpu::RenderState::create(&cfg, &instance, on.as_ref().map(|s| &s.0), egui_wgpu::RendererOptions::default())).map_err(|e| e.to_string())?;
    // (Vulkan stretches a picture smaller than the screen over it by itself: OpenGL's would sit in its corner)
    let stretch = rs.adapter.get_info().backend == wgpu::Backend::Vulkan;
    Ok(Card { on, rs, stretch, room, none: 0, fine: false })
}
// (the card's work waited for: two seconds at the most)
pub fn soon() -> wgpu::PollType {
    wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(2)) }
}
/// The tests' (gpu:panic, gpu:hang): the next picture's drawing falls over, or doesn't answer for 40 s.
pub static TRY: AtomicU32 = AtomicU32::new(0);

// What lives as long as the program does, whatever becomes of the card.
struct Life {
    app: crate::App,
    ctx: egui::Context,
    t0: Instant,
    falls: u32,     // (how many cards running were gone within a minute …
    since: Instant, // … of being opened, or tried: when)
}
struct Put(Box<Life>);
// SAFETY: one thread's at a time — the one that takes it out of the bay; the one it was taken from never ends (parked), so
// nothing it kept of the app's own is let go beside it
unsafe impl Send for Put {}
// … and where it waits while its core is at the card
struct Bay {
    turn: u32, // (which core has the app)
    n: u64,
    looks: u32, // (how long it may be there: watch)
    app: Option<Put>,
    idle: bool, // (the watcher sleeps, till it's there)
}
static BAY: Mutex<Bay> = Mutex::new(Bay { turn: 0, n: 0, looks: 0, app: None, idle: false });
static CAME: Condvar = Condvar::new();

// `f` done at the graphics card, where a phone's driver may fall over or never come back: the app waits in the bay for it.
// What it gave (None: it fell over); None: another core has the app since, this one is no more
fn at_card<T>(l: Box<Life>, me: u32, f: impl FnOnce() -> T) -> Option<(Box<Life>, Option<T>)> {
    at_card_for(DRAWING, l, me, f)
}
const DRAWING: u32 = 9; // (looks, 0.9 s apart: a picture is drawn in hundredths of a second)
const OPENING: u32 = 22; // (… a card's programs are all made as it's opened: seconds, on a slow phone)
fn at_card_for<T>(looks: u32, l: Box<Life>, me: u32, f: impl FnOnce() -> T) -> Option<(Box<Life>, Option<T>)> {
    {
        let mut b = lock(&BAY);
        (b.n, b.looks, b.app) = (b.n + 1, looks, Some(Put(l)));
        if std::mem::take(&mut b.idle) {
            CAME.notify_one();
        }
    }
    let t = caught(f);
    let mut b = lock(&BAY);
    if b.turn != me {
        return None;
    }
    b.app.take().map(|a| (a.0, t))
}
// The app's watcher, a thread of its own: asleep while the core isn't at the card — out of sight nothing wakes it —, else a
// look every 0.9 s. The core still at the same thing there after so many (DRAWING, OPENING) — its own looks counted, not the
// time: an app Android has frozen whole isn't one —, it won't come back: the app is taken from it, and goes on on this
// thread, with no card till one's opened
fn watch() {
    let it = std::thread::Builder::new().name("core".into()).stack_size(16 << 20).spawn(|| {
        let (l, me) = 'look: loop {
            let mut b = lock(&BAY);
            while b.app.is_none() {
                b.idle = true;
                b = CAME.wait(b).unwrap_or_else(|e| e.into_inner());
            }
            let (n, most) = (b.n, b.looks);
            drop(b);
            for k in 1.. {
                std::thread::sleep(Duration::from_millis(900));
                let mut b = lock(&BAY);
                if b.n != n || b.app.is_none() {
                    continue 'look;
                }
                if k >= most {
                    b.turn += 1;
                    break 'look (b.app.take().unwrap(), b.turn);
                }
            }
        };
        watch(); // (the next one's)
        crate::crash::write("the graphics don't answer: the app goes on without them");
        nice(-4);
        run(l.0, None, me)
    });
    if let Err(e) = it {
        log(&format!("no watcher: {e}"));
    }
}
// (a core that's no more: what it held of the card let go, if that comes back; the thread itself never ends — Put)
fn parked(card: Option<Card>) -> ! {
    egui::epaint::read_card_with(|| None); // (this thread's own hold on the letters' picture there)
    caught(|| drop(card));
    loop {
        std::thread::park();
    }
}

// The app's passes, for as long as the program lives. `me`: which core this is; past the first, the app was taken from one
// that hung at its card
fn run(mut l: Box<Life>, mut card: Option<Card>, me: u32) -> ! {
    let (ctx, t0) = (l.ctx.clone(), l.t0);
    let mut frame = eframe::Frame::_new_kittest();
    let mut deltas = egui::TexturesDelta::default();
    let mut last = Instant::now() - Duration::from_secs(1);
    let mut learn = Learn::default();
    let (mut same, mut moved) = (Vec::<egui::epaint::ClippedShape>::new(), last);
    let (mut inset, mut film) = (0., None);
    let mut press = Vec::<egui::Event>::new(); // (a touch on the stage: down in one pass, up in the next)
    let mut cost: Cost = (0, 0., 0., 0., Instant::now());
    let mut line = None::<Instant>; // (out of sight: when the next line of the lyrics is sung, for the lock screen's)
    let mut todo = std::collections::VecDeque::<(String, String)>::new(); // (what Kotlin sent, not done yet)
    let mut stumbled = None::<Instant>; // (a pass that fell over)
    let mut side = 4096; // (the letters' picture grows to 4096 at most: 64 MB, here and on the card)
    let (mut fell, mut again) = (me > 0, Instant::now()); // (the card gone; when the next may be opened)
    'pass: loop {
        // The card gone — its device lost, or something at it fell over —: let go whole, with all that was made on it, its
        // memory back before the next is opened. The passes go on without, and the music with them
        if std::mem::take(&mut fell) | (card.is_some() && crate::crash::LOST.load(Relaxed)) {
            caught(|| l.app.forget());
            let old = card.take();
            match at_card(l, me, || drop(old)) {
                Some((b, _)) => l = b,
                None => parked(None),
            }
            give_back();
            crate::crash::LOST.store(false, Relaxed);
            deltas.set.retain(|_, d| d.first().is_some_and(|d| d.is_whole())); // (a part of a picture the next card hasn't)
            learn = Learn::default();
            l.falls = if l.since.elapsed() > Duration::from_secs(60) { 1 } else { l.falls + 1 };
            same.clear();
            again = Instant::now() + Duration::from_secs(if l.falls < 2 { 0 } else { 1 << (l.falls - 2).min(6) }); // (at once; then a second later, two, four… a minute)
            log(&format!("the graphics are gone ({}): the next in {:.0} s", l.falls, again.saturating_duration_since(Instant::now()).as_secs_f32()));
            mail().woken = true;
        }
        // (the picture taken back, or a new one; then a pass once one's wanted, no sooner than the pace)
        let (size, ppp, shown, early) = {
            let mut m = mail();
            loop {
                if m.lost {
                    drop(m);
                    if card.as_ref().is_some_and(|c| c.on.is_some()) {
                        let c = card.as_mut().unwrap();
                        // (in sight it was fine: should it fall over as the app's left, or come back to, that's no fault of the
                        // background's, and the next is opened at once)
                        if std::mem::take(&mut c.fine) {
                            l.falls = 0;
                        }
                        let done = at_card(l, me, || {
                            drop(c.on.take());
                            let _ = c.rs.device.poll(soon());
                        });
                        let Some((b, t)) = done else { parked(card) };
                        (l, fell) = (b, t.is_none());
                    }
                    drop_window();
                    m = mail();
                    m.lost = false;
                    RING.notify_all();
                    if fell {
                        drop(m);
                        continue 'pass;
                    }
                    continue;
                }
                if m.window.is_some() && card.as_ref().is_some_and(|c| c.on.is_none()) {
                    drop(m);
                    let c = card.as_mut().unwrap();
                    let Some((b, t)) = at_card(l, me, || {
                        c.on = take_window(&c.rs.instance);
                        c.on.is_some() || lock(&HELD).is_none()
                    }) else {
                        parked(card)
                    };
                    (l, fell) = (b, t != Some(true)); // (nothing to draw on made of it: a card opened anew)
                    if fell {
                        continue 'pass;
                    }
                    m = mail();
                    m.woken = true;
                    continue;
                }
                if card.is_none() && m.window.is_some() && SHOWN.load(Relaxed) && again <= Instant::now() {
                    drop(m);
                    let (cfg, first) = (crate::graphics(&l.app.o), crate::gfx::scene(l.app.background()).unwrap_or(0));
                    l.since = Instant::now();
                    let opened = at_card_for(OPENING, l, me, || {
                        let c = new_card(cfg)?;
                        let job = crate::App::card_begin(&c.rs, &ctx, first);
                        crate::App::card_ready(&c.rs, job);
                        crate::intro::RS.set(c.rs.clone());
                        Ok::<_, String>(c)
                    });
                    let Some((b, t)) = opened else { parked(None) };
                    l = b;
                    l.since = Instant::now();
                    match t.unwrap_or_else(|| Err("they fell over".into())) {
                        Ok(c) => {
                            (l.app.phone.room, side) = (c.room, c.rs.device.limits().max_texture_dimension_2d.min(4096) as usize);
                            // (a third time running: the background drawn still from then on, it may be what they fall over)
                            l.app.fault = l.falls > 2;
                            crate::crash::FAULT.store(false, Relaxed);
                            crate::gfx::COMING.store(true, Relaxed);
                            crate::crash::write("the graphics are opened again");
                            card = Some(c);
                        }
                        Err(e) => {
                            log(&format!("no graphics: {e}"));
                            fell = true;
                        }
                    }
                    continue 'pass;
                }
                let app = &l.app;
                let shown = card.as_ref().is_some_and(|c| c.on.is_some()) && SHOWN.load(Relaxed);
                // (each picture so many whole refreshes of the screen after the last, never an uneven step: 60 a second at
                // the most — a background alone, too dear for this phone's graphics at that, 30 —; nothing moving on a
                // page: looked at 20 times a second, or as something comes)
                let hz = f32::from_bits(HZ.load(Relaxed)).clamp(30., 240.);
                let bare = app.phone_bare() && !crate::intro::covers(); // (the start's film: 60, always)
                let pace = if bare && app.phone_slow(m.ppp) { 30. } else { 60. };
                let quiet = bare && !m.woken && moved.elapsed() > Duration::from_secs(1);
                let every = Duration::from_secs_f32(if !shown { 0.1 } else if quiet { 0.05 } else { (hz / pace - 0.1).ceil().max(1.) / hz });
                let now = Instant::now();
                let turn = last + every;
                let early = m.pressed && shown && now < turn; // (a press between two pictures: answered now, nothing drawn, the pictures' steps as even as before)
                let next = if early { now } else { turn };
                let sung = line.is_some_and(|l| l <= now); // (at its own moment, whatever the pace)
                if ((m.woken || m.due.is_some_and(|d| d <= now)) && next <= now) || sung {
                    (m.woken, m.due, m.pressed) = (false, None, false);
                    // (a line's, before its turn: the next turn stays where it was, so a press just after isn't late)
                    if !early && next <= now {
                        last = if now - next < every { next } else { now };
                    }
                    break (m.size, m.ppp, shown, early);
                }
                let until = if m.woken { next } else { m.due.map_or(now + Duration::from_secs(1), |d| d.max(next)) };
                let until = line.map_or(until, |l| until.min(l));
                m = RING.wait_timeout(m, until.saturating_duration_since(now)).unwrap_or_else(|e| e.into_inner()).0;
            }
        };
        let began = Instant::now();
        // (a frost read back since: to Kotlin, drawn or not this time)
        if shown {
            let rs = &card.as_ref().unwrap().rs;
            let Some((b, t)) = at_card(l, me, || frost_out(rs, &ctx)) else { parked(card) };
            (l, fell) = (b, t.is_none());
            if fell {
                continue;
            }
        }
        // (a pass that falls over isn't the app's end: said in its log, and the next goes on from there)
        let mut inside = false;
        let pass = caught(|| {
            let app = &mut l.app;
            let mut raw = egui::RawInput { time: Some(t0.elapsed().as_secs_f64()), predicted_dt: 1. / 60., focused: shown, max_texture_side: Some(side), ..Default::default() };
            // (where the stage is, first: with nothing but the backdrop to show, this picture is itself only as big as that
            // needs — settings.rs's phone_px —, all of it laid out in the same points, and the screen's own hardware stretches
            // it: not one of the screen's millions of pixels filled here)
            raw.events.append(&mut press);
            for (k, d) in take() {
                match k.as_str() {
                    "stage" | "line" | "hud" | "disc" | "dim" => app.phone_in(&ctx, &k, &d),
                    "touch" => {
                        let mut n = d.split(' ').filter_map(|x| x.parse::<f32>().ok());
                        let pos = egui::pos2(n.next().unwrap_or(0.), n.next().unwrap_or(0.));
                        let b = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                        raw.events.extend([egui::Event::PointerMoved(pos), b(true)]);
                        press.extend([b(false), egui::Event::PointerGone]);
                        mail().woken = true;
                    }
                    _ => todo.push_back((k, d)),
                }
            }
            let px = if size[0] > 0 { size } else { [1080, 2400] };
            app.phone.area = (px[0] * px[1]) as f32 / (ppp * ppp);
            let stretch = card.as_ref().is_some_and(|c| c.stretch);
            let own = app.phone_small(ppp).or_else(|| app.phone_film(ppp)).filter(|_| stretch).map_or(1., |k| (px[0] as f32 * k / ppp).round() / px[0] as f32);
            let want = if own < 1. { [(px[0] as f32 * own).round() as u32, (px[1] as f32 * own).round() as u32] } else { size };
            let points = ctx.zoom_factor() * ppp;
            raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(px[0] as f32, px[1] as f32) / points));
            raw.viewports.insert(egui::ViewportId::ROOT, egui::ViewportInfo { native_pixels_per_point: Some(ppp * own), minimized: Some(!shown), focused: Some(shown), ..Default::default() });
            eframe::App::raw_input_hook(app, &ctx, &mut raw);
            inside = true;
            let out = ctx.run_ui(raw, |ui| {
                while let Some((k, d)) = todo.pop_front() {
                    heard(app, ui.ctx(), &k, &d, &mut inset);
                }
                car_library(app);
                eframe::App::logic(app, ui.ctx(), &mut frame);
                eframe::App::ui(app, ui, &mut frame);
            });
            (out, want)
        });
        let Some((mut out, want)) = pass else {
            if let Some(mut o) = inside.then(|| caught(|| ctx.end_pass())).flatten() {
                deltas.append(std::mem::take(&mut o.textures_delta));
            }
            // (one after another: a second apart)
            let now = Instant::now();
            if stumbled.replace(now).is_some_and(|t| now - t < Duration::from_secs(10)) {
                last = now + Duration::from_secs(1);
            }
            line = None; // (a line's moment, past by now, would have it go on without a pause)
            mail().woken = true;
            continue;
        };
        line = l.app.phone_next_line().filter(|_| !shown).map(|d| Instant::now() + d);
        for c in std::mem::take(&mut out.platform_output.commands) {
            match c {
                egui::OutputCommand::CopyText(t) => drop(to_kotlin("copy", &t)),
                // (a picture: a PNG in the app's cache, lent from there — Files.kt)
                egui::OutputCommand::CopyImage(im) => drop(std::thread::spawn(move || {
                    let px: Vec<u8> = im.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                    if image::save_buffer(std::env::temp_dir().join("copied.png"), &px, im.size[0] as u32, im.size[1] as u32, image::ExtendedColorType::Rgba8).is_ok() {
                        to_kotlin("copypicture", "");
                    }
                })),
                _ => {}
            }
        }
        if out.viewport_output.values().flat_map(|v| &v.commands).any(|c| matches!(c, egui::ViewportCommand::Close)) {
            eframe::App::on_exit(&mut l.app);
            log("end");
            std::process::exit(0); // (a test's --quit)
        }
        deltas.append(std::mem::take(&mut out.textures_delta));
        // (the start's film: the screens over it wait till it goes)
        let on_film = crate::intro::covers();
        if std::mem::take(&mut l.app.phone.again) {
            film = None;
        }
        if film != Some(on_film) && (READY.load(Relaxed) || !on_film) {
            film = Some(on_film);
            to_kotlin("intro", if on_film { "1" } else { "0" });
        }
        if early {
            ctx.request_repaint(); // (its picture at its own turn; `deltas` keeps what's to be put on the card)
            continue;
        }
        // (nothing asked for and the same as the last: not drawn, and the next pass a second away)
        let there = card.as_ref().and_then(|c| c.on.as_ref()).map_or(want, |s| [s.1.width, s.1.height]);
        let still = !crate::gfx::COMING.swap(false, Relaxed) && deltas.is_empty() && crate::smooth::same(&out.shapes, &same) && want == there;
        if !still {
            (same, moved) = (out.shapes.clone(), began);
        }
        ctx.request_repaint_after(Duration::from_millis(if moved.elapsed() < Duration::from_secs(1) { 1 } else { 500 }));
        if !shown || size[0] == 0 || still && moved.elapsed() > Duration::from_millis(200) {
            continue;
        }
        let of = l.app.background();
        let scene = (l.app.phone_bare() && !l.app.phone_known()).then(|| crate::gfx::scene(of).map_or(0, |k| k as u32 + 1));
        let c = card.as_mut().unwrap();
        let Some((b, drawn)) = at_card(l, me, || draw(c, &ctx, &mut deltas, out.shapes, out.pixels_per_point, want, scene, &mut learn, &mut cost, began)) else { parked(card) };
        l = b;
        let Some(drawn) = drawn else {
            fell = true;
            continue;
        };
        let Some(learnt) = drawn else { continue };
        card.as_mut().unwrap().fine = true;
        if let Some((ms, n)) = learnt {
            l.app.phone_learnt(of, ms / (want[0] * want[1]) as f32 * 1e6);
            log(&format!("{of} costs {ms:.2} ms at {} x {} ({n} times over)", want[0], want[1]));
        }
        crate::smooth::DRAWN.fetch_add(1, Relaxed);
        if !READY.swap(true, Relaxed) {
            to_kotlin("drawn", ""); // (the first picture behind the screens is there)
        }
    }
}

// (a test's: pictures, their work here, the wait for a place to draw, the graphics' own)
type Cost = (u32, f32, f32, f32, Instant);

// This pass's picture, drawn and shown. None: there was no place for it this time; else what its background costs, if
// that's been learnt with it (Learn)
#[allow(clippy::too_many_arguments)]
fn draw(c: &mut Card, ctx: &egui::Context, deltas: &mut egui::TexturesDelta, shapes: Vec<egui::epaint::ClippedShape>, ppp: f32, want: [u32; 2], scene: Option<u32>, learn: &mut Learn, cost: &mut Cost, began: Instant) -> Option<Option<(f32, u32)>> {
    match TRY.swap(0, Relaxed) {
        1 => panic!("forced by the tests, drawing"),
        2 => std::thread::sleep(Duration::from_secs(40)),
        _ => {}
    }
    let rs = &c.rs;
    let (surface, conf, _) = c.on.as_mut()?;
    if conf.format != rs.target_format || [conf.width, conf.height] != want {
        (conf.format, conf.width, conf.height) = (rs.target_format, want[0], want[1]);
        // (Kotlin's frost made from the picture on the screen, where it can be read: gfx.rs, frost_screen)
        let read = !conf.format.is_srgb() && surface.get_capabilities(&rs.adapter).usages.contains(wgpu::TextureUsages::TEXTURE_BINDING);
        conf.usage = if read { wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING } else { wgpu::TextureUsages::RENDER_ATTACHMENT };
        crate::gfx::SCREEN_READ.store(read, Relaxed);
        surface.configure(&rs.device, conf);
    }
    let read = conf.usage.contains(wgpu::TextureUsages::TEXTURE_BINDING);
    let prims = ctx.tessellate(shapes, ppp);
    let mut enc = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("egui") });
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: want, pixels_per_point: ppp };
    let mut r = rs.renderer.write();
    for (id, l) in deltas.set.drain() {
        for d in l {
            r.update_texture(&rs.device, &rs.queue, id, &d);
        }
    }
    let mut cmds = r.update_buffers(&rs.device, &rs.queue, &mut enc, &prims, &screen);
    if !read {
        crate::gfx::Gfx::frost(&rs.device, &mut enc, &mut r.callback_resources); // (Kotlin's frosted panels: Frost.kt)
    }
    drop(r);
    worked(began.elapsed().as_secs_f32());
    cost.1 += began.elapsed().as_secs_f32();
    let asked = Instant::now();
    let pic = match surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
        no => {
            cmds.push(enc.finish()); // (what it holds still done: the frost's copy, read back next — frost_out)
            rs.queue.submit(cmds);
            // (Validation: the last configure didn't take, and nothing's to be had of it till one does)
            if matches!(no, wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Validation) {
                conf.format = wgpu::TextureFormat::Rgba16Float; // (made again at the next pass)
                c.none += 1;
                if c.none > 3 {
                    // (that didn't help: another made of the same window)
                    c.none = 0;
                    drop(c.on.take());
                    give_back();
                }
            }
            return None;
        }
    };
    c.none = 0;
    {
        let view = pic.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store }, depth_slice: None })],
            ..Default::default()
        });
        rs.renderer.read().render(&mut pass.forget_lifetime(), &prims, &screen);
        if read {
            crate::gfx::Gfx::frost_screen(&rs.device, &mut enc, &mut rs.renderer.write().callback_resources, &view, want); // (Kotlin's frosted panels: Frost.kt)
        }
    }
    cost.2 += asked.elapsed().as_secs_f32();
    cmds.push(enc.finish());
    rs.queue.submit(cmds);
    frost_out(rs, ctx);
    let at = Instant::now();
    let learnt = learn.after(scene, rs, at);
    if crate::perf::on() {
        let _ = rs.device.poll(soon());
        cost.3 += at.elapsed().as_secs_f32();
    }
    rs.queue.present(pic);
    cost.0 += 1;
    if cost.4.elapsed().as_secs_f32() >= 1. {
        let n = cost.0 as f32;
        log(&format!("core {:.1} fps | work {:.1} ms | wait {:.1} ms | graphics {:.1} ms | {} x {}", n / cost.4.elapsed().as_secs_f32(), cost.1 / n * 1e3, cost.2 / n * 1e3, cost.3 / n * 1e3, conf.width, conf.height));
        *cost = (0, 0., 0., 0., Instant::now());
    }
    for id in deltas.free.drain() {
        rs.renderer.write().free_texture(&id);
    }
    Some(learnt)
}
static READY: AtomicBool = AtomicBool::new(false);

// (winit's Android part asks for this by name, for a NativeActivity: there's none here, so it's never called)
#[no_mangle]
pub extern "C" fn android_main() {}

// (the native window the core draws on: kept till it's taken back)
static HELD: Mutex<Option<Window>> = Mutex::new(None);
type On = (wgpu::Surface<'static>, wgpu::SurfaceConfiguration, ());
fn take_window(instance: &wgpu::Instance) -> Option<On> {
    use wgpu::rwh::{AndroidNdkWindowHandle, RawWindowHandle};
    let mut m = mail();
    let w = m.window.take()?;
    let size = m.size;
    drop(m);
    let h = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(w.0));
    *lock(&HELD) = Some(w);
    let s = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(wgpu::rwh::AndroidDisplayHandle::new().into()), raw_window_handle: h }) };
    match s {
        Ok(s) => Some((s, wgpu::SurfaceConfiguration { usage: wgpu::TextureUsages::RENDER_ATTACHMENT, format: wgpu::TextureFormat::Rgba16Float, width: size[0], height: size[1], present_mode: wgpu::PresentMode::AutoVsync, desired_maximum_frame_latency: 2, alpha_mode: wgpu::CompositeAlphaMode::Auto, view_formats: vec![], color_space: Default::default() }, ())),
        Err(e) => {
            log(&format!("the picture behind the screens: {e}"));
            None
        }
    }
}
fn drop_window() {
    if let Some(w) = lock(&HELD).take() {
        unsafe { ANativeWindow_release(w.0.as_ptr()) };
    }
}
// (for the card opened next, while it's still Kotlin's and no other has come)
fn give_back() {
    let Some(w) = lock(&HELD).take() else { return };
    let mut m = mail();
    if m.window.is_none() && !m.lost && SURFACE.load(Relaxed) {
        m.window = Some(w);
    } else {
        unsafe { ANativeWindow_release(w.0.as_ptr()) };
    }
}

// What Kotlin sent, done in the core's own pass.
fn heard(app: &mut crate::App, ctx: &egui::Context, k: &str, d: &str, _inset: &mut f32) {
    if k == "shown" {
        app.eng.send(serde_json::json!({ "op": "away", "on": d == "0" })); // (out of sight: no spectrum made for nobody — sound/src/lib.rs, full)
    }
    match k {
        "link" => {
            let ok = app.people_open_shared(ctx, d); // (a shared song, playlist or session: people.rs)
            if !ok && !d.is_empty() {
                // (anything else shared to the app — YouTube's, Spotify's or Apple Music's link, words —: as put in Search)
                app.phone_in(ctx, "do", "tab:search");
                app.phone_in(ctx, "do", &format!("find:={d}"));
                app.phone.low = app.page.is_some(); // (none: a song's link, it plays)
            }
            log(&format!("link {ok}"));
        }
        "shown" if d == "0" => {
            // (out of sight, Android may end the app at any moment with no close of its own: what's kept, written now)
            app.keep(true);
            app.store.tick(true);
        }
        // (something frosted on screen, or nothing now: Frost.kt — its blurred copy made at once)
        "frost" => {
            crate::gfx::FROST.store(d == "1", Relaxed);
            if d != "1" {
                *lock(&FROSTED) = Default::default();
            }
            crate::gfx::COMING.store(true, Relaxed);
            return; // (nothing the screens say)
        }
        // (these say themselves whether the pages are looked at again: phone.rs)
        "do" | "scrub" => return app.phone_in(ctx, k, d),
        "installer" => app.update_android(d),
        "tv" => {
            crate::phone::TV.store(true, Relaxed);
            crate::phone::DEAF.store(d == "deaf", Relaxed);
        }
        "voice" => crate::voice::android_heard(d),
        "car" => app.car_ask(d),
        "gallery" => {
            if let Some(why) = d.strip_prefix("failed ") {
                app.say(format!("Couldn't save it: {why}"));
            }
        }
        "picked" => {
            if let Some(tx) = lock(&PICKED).take() {
                let _ = tx.send(d.lines().map(Into::into).collect());
            }
        }
        _ => app.phone_in(ctx, k, d),
    }
    app.phone.due = true;
}

/// A song's cover for Kotlin's own pictures, as a file's bytes (phone.rs, cover_file); null: none.
#[no_mangle]
pub extern "system" fn Java_io_github_volodya_1rua_netherflow_Core_nativeCover<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, art: JString<'a>, px: jni::sys::jint) -> JObject<'a> {
    let Ok(a) = env.get_string(&art).map(String::from) else { return JObject::null() };
    match crate::phone::cover_file(&a, px).and_then(|b| env.byte_array_from_slice(&b).ok()) {
        Some(b) => b.into(),
        None => JObject::null(),
    }
}

/// The program's words, as std::env::args gives them on a computer (opts in main.rs reads them).
pub fn args() -> Vec<String> {
    ARGS.get().cloned().unwrap_or_else(|| vec!["netherflow".into()])
}

/// The window's context: what the Kotlin side sends wakes it. The bridge says hello as the app starts.
pub fn ready(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
    to_kotlin("hello", env!("CARGO_PKG_VERSION"));
}

/// What the Kotlin side has sent since the last look, oldest first (the Kotlin side's parts read it).
pub fn take() -> Vec<(String, String)> {
    std::mem::take(&mut *INBOX.lock().unwrap_or_else(|e| e.into_inner()))
}

/// To the Kotlin side: Core.fromRust(kind, data), on the calling thread (Kotlin moves to its own as it needs).
pub fn to_kotlin(kind: &str, data: &str) -> bool {
    let Some((vm, class)) = VM.get() else { return false };
    let Ok(mut env) = vm.attach_current_thread_permanently() else { return false };
    let r = (|| -> jni::errors::Result<()> {
        let (k, d) = (env.new_string(kind)?, env.new_string(data)?);
        env.call_static_method(class_of(class), "fromRust", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&k), JValue::Object(&d)])?;
        env.delete_local_ref(k)?;
        env.delete_local_ref(d)?;
        Ok(())
    })();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe(); // (into the system's log)
        let _ = env.exception_clear();
    }
    if let Err(e) = &r {
        log(&format!("to Kotlin {kind}: {e}"));
    }
    r.is_ok()
}
// The frost Rust has read back (gfx.rs, frost_out) to Core.frost — its pixels lent, copied there before it returns —, and
// another pass soon while one's still on its way.
static FROSTED: std::sync::Mutex<([u32; 2], [f32; 4], Vec<u8>)> = std::sync::Mutex::new(([0; 2], [0.; 4], Vec::new())); // (what Kotlin was last handed)
fn frost_out(rs: &egui_wgpu::RenderState, ctx: &egui::Context) {
    let mut r = rs.renderer.write();
    let owed = crate::gfx::Gfx::frost_out(&rs.device, &mut r.callback_resources, |size, px, tone| {
        let Some((vm, class)) = VM.get() else { return };
        // (the very picture Kotlin has already: nothing to hand over, and its screen isn't drawn again for it)
        let mut last = lock(&FROSTED);
        if last.0 == size && last.1 == tone && last.2 == *px {
            return;
        }
        let Ok(mut env) = vm.attach_current_thread_permanently() else { return };
        let r = (|| -> jni::errors::Result<()> {
            // SAFETY: px outlives the call, and Kotlin copies it out before returning
            let b = unsafe { env.new_direct_byte_buffer(px.as_ptr() as *mut u8, px.len()) }?;
            let [w, h] = size.map(|x| x as i32);
            let took = env.call_static_method(class_of(class), "frost", "(Ljava/nio/ByteBuffer;IIFFFF)Z", &[JValue::Object(&*b), JValue::Int(w), JValue::Int(h), JValue::Float(tone[0]), JValue::Float(tone[1]), JValue::Float(tone[2]), JValue::Float(tone[3])])?.z()?;
            if took {
                last.0 = size;
                last.1 = tone;
                std::mem::swap(&mut last.2, px); // (kept by trade, not copied: the next is written over the old one)
            }
            env.delete_local_ref(b)
        })();
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        if let Err(e) = r {
            log(&format!("to Kotlin frost: {e}"));
        }
    });
    drop(r);
    if owed {
        ctx.request_repaint();
    }
}

fn class_of(g: &GlobalRef) -> &JClass<'static> {
    // SAFETY: Core's class, kept as a global reference for the process's life; a JClass is a JObject's own layout
    unsafe { &*(g.as_obj() as *const JObject<'static> as *const JClass<'static>) }
}

#[no_mangle]
pub extern "system" fn Java_io_github_volodya_1rua_netherflow_Core_nativeSend(mut env: JNIEnv, _: JClass, kind: JString, data: JString) {
    let (Ok(k), Ok(d)) = (env.get_string(&kind).map(String::from), env.get_string(&data).map(String::from)) else { return };
    if !(k == "stage" || k == "line" || k == "voice" && d.starts_with("level")) { // (many a second)
        // (a route names what's connected, a link maybe a friend and their code, a box what's typed in it — a session's or
        // Sync's code: nobody else's)
        let said = if k == "route" || k == "link" { "" } else { d.split('=').next().unwrap_or("") };
        log(&format!("from Kotlin: {k} {}", said.chars().take(120).collect::<String>()));
    }
    match (k.as_str(), d.split_once(' ')) {
        // (a press on the phone's media controls, the notification's or the lock screen's: as a computer's media key)
        ("key", Some((name, t))) => netherflow_sound::media::key(name, t.parse().unwrap_or(0.)),
        ("key", None) => netherflow_sound::media::key(&d, 0.),
        ("shown", _) => SHOWN.store(d == "1", Relaxed),
        _ => {}
    }
    let press = k == "do" && !d.contains('=') && !d.starts_with("vol:"); // (a slider's many: at the pictures' pace)
    INBOX.lock().unwrap_or_else(|e| e.into_inner()).push((k, d));
    let mut m = mail();
    (m.woken, m.pressed) = (true, m.pressed || press);
    drop(m);
    RING.notify_all();
}

/// The calling thread the least of the app's (nice 19): its work done on a slow core, in spare moments only.
pub fn least() {
    nice(19);
}

// The thread the app draws on, told to Android for what it is: its frames are the display's (a plain thread is often put
// on the phone's small slow cores, at half their speed) — and, on Android 13 and later, how long each frame's work took
// against a 120th of a second (its performance hints), so the cores run as fast as smooth frames need and no faster.
// Called on that thread with each frame's work, in seconds. (libandroid's by name: Android 12 and before haven't them)
pub fn worked(secs: f32) {
    extern "C" {
        fn gettid() -> c_int;
        fn setpriority(which: c_int, who: u32, nice: c_int) -> c_int;
        fn dlopen(lib: *const c_char, how: c_int) -> *mut c_void;
        fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    type Report = unsafe extern "C" fn(*mut c_void, i64) -> c_int;
    thread_local!(static HINTS: Option<(Report, *mut c_void)> = unsafe {
        let me = gettid();
        let nice = setpriority(0, me as u32, -8); // (PRIO_PROCESS; -8: Android's THREAD_PRIORITY_URGENT_DISPLAY)
        let lib = dlopen(c"libandroid.so".as_ptr(), 2);
        let f = |n: &std::ffi::CStr| Some(dlsym(lib, n.as_ptr())).filter(|p| !p.is_null());
        let got = f(c"APerformanceHint_getManager").zip(f(c"APerformanceHint_createSession")).zip(f(c"APerformanceHint_reportActualWorkDuration")).and_then(|((m, s), r)| {
            let manager = std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> *mut c_void>(m)();
            let new = std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, *const i32, usize, i64) -> *mut c_void>(s);
            let session = if manager.is_null() { manager } else { new(manager, &me, 1, 1_000_000_000 / 120) };
            (!session.is_null()).then(|| (std::mem::transmute::<*mut c_void, Report>(r), session))
        });
        log(&format!("the drawing thread: the display's priority {}, performance hints {}", nice == 0, got.is_some()));
        got
    });
    HINTS.with(|h| if let Some((report, session)) = h { unsafe { report(*session, (secs.max(1e-5) as f64 * 1e9) as i64) }; });
}

// The song and its state, from the sound engine, to the Kotlin side's media session (its notification and the lock
// screen's controls): the cover got by the app's own net (a test's stand-in too), into a file there for Kotlin.
fn media(m: netherflow_sound::media::Msg) {
    use netherflow_sound::media::Msg;
    match m {
        Msg::Meta { title, artist, album, art } => {
            let mut file = String::new();
            if let (false, Some(dir)) = (art.is_empty(), std::env::var_os("TMPDIR")) {
                let f = std::path::Path::new(&dir).join("cover");
                // (the cover as it's kept here, asked of the internet only once: screen.rs)
                match crate::screen::cover_bytes(&art).ok_or_else(|| "none".to_string()).and_then(|b| std::fs::write(&f, b).map_err(|e| e.to_string())) {
                    Ok(()) => file = f.to_string_lossy().into_owned(),
                    Err(e) => log(&format!("cover: {e}")),
                }
            }
            to_kotlin("meta", &serde_json::json!({ "title": title, "artist": artist, "album": album, "art": file }).to_string());
        }
        Msg::State { status, t, d } => {
            to_kotlin("state", &format!("{status} {t:.3} {d:.3}"));
        }
        Msg::Kick(k) => {
            to_kotlin("kick", &format!("{k:.2}"));
        }
    }
}

// A song that's waited for, told from here: the engine, empty or played out, has no word of it. on: it plays by itself as
// soon as it can (the phone's own controls say Pause) — with no internet, the phone may sleep till that's back; else paused
// in that wait, or not tried again (they say Play).
// tv: it's a TV's song.
pub fn waits(on: bool, t: f64, d: f64, tv: bool) {
    let word = if !on { "stays" } else if crate::net::offline() { "offline" } else { "waits" };
    to_kotlin("state", &format!("1 {t:.3} {d:.3} {word}{}", if tv { " tv" } else { "" }));
}

/// A TV plays the song (cast.rs): the phone's own engine, empty meanwhile, has no word of it — till waits' next.
pub fn on_tv(playing: bool, t: f64, d: f64) {
    to_kotlin("state", &format!("{} {t:.3} {d:.3} tv", 1 + playing as u8));
}

/// The first song after the app opened, told as it's pressed — the app still in sight: looked for a while, and the app behind
/// another by then, Android lets no service start, and the song played with no controls, till the phone froze the app. (Its
/// cover comes with the engine's word; not the first: Kotlin passes over it.)
pub fn first(s: &crate::model::Track, t: f64) {
    to_kotlin("meta", &serde_json::json!({ "title": s.title, "artist": s.artist, "album": s.album, "first": format!("1 {t:.3} {:.3} waits", s.dur) }).to_string());
}

static SHOWN: AtomicBool = AtomicBool::new(true); // (in sight)

// Android Auto: the library as the car shows it — liked songs, recently played and the playlists, 500 songs of each at
// most, each [id, title, artist] —, sent when it changes, three seconds after (not at every save)
static CAR: Mutex<Option<Instant>> = Mutex::new(None);
pub fn car_stale() {
    lock(&CAR).get_or_insert_with(Instant::now);
}
fn car_library(app: &crate::App) {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if !ONCE.swap(true, Relaxed) {
        car_stale();
    }
    if !lock(&CAR).is_some_and(|t| t.elapsed().as_secs() >= 3) {
        return;
    }
    *lock(&CAR) = None;
    let songs = |l: &[crate::model::Track]| l.iter().filter(|t| t.ep.is_empty()).take(500).map(|t| serde_json::json!([t.id, t.title, t.artist])).collect::<Vec<_>>();
    let l = &app.lib;
    let pls: Vec<_> = l.playlists.iter().take(100).map(|p| serde_json::json!({ "id": p.id, "name": p.name, "tracks": songs(&p.tracks) })).collect();
    to_kotlin("library", &serde_json::json!({ "liked": songs(&l.liked), "recent": songs(&l.recent), "playlists": pls }).to_string());
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A picture the image crate isn't built to read here (WebP, GIF, HEIC…) read by Android's own decoder (BitmapFactory,
/// Core.picture): its first frame, RGBA — `premul`: its colours multiplied by their cover, as a graphics card
/// takes them. Width, height and the pixels.
pub fn picture(bytes: &[u8], premul: bool) -> Option<(u32, u32, Vec<u8>)> {
    let v = answer("picture", "([BZ)[B", bytes, JValue::Bool(premul as u8))??;
    let (w, h) = (u32::from_be_bytes(v.get(0..4)?.try_into().ok()?), u32::from_be_bytes(v.get(4..8)?.try_into().ok()?));
    (v.len() as u64 == 8 + w as u64 * h as u64 * 4).then(|| (w, h, v[8..].to_vec()))
}

/// A story's video, step by step (story/droid.rs; Core.story says which step's which): None if it's done, else
/// what it says.
pub fn story(op: i32, bytes: &[u8], at: i64) -> Result<Option<Vec<u8>>, String> {
    answer("story", "([BJ)[B", bytes, JValue::Long(at << 8 | op as i64)).ok_or("Android didn't answer".into())
}

/// The files picked in Android's own file box (Files.kt), copied into the app's own folder; none if it's closed. Waits
/// for them: for a thread of its own, as Windows' box is.
pub fn pick(spec: &str) -> Vec<std::path::PathBuf> {
    let (tx, rx) = std::sync::mpsc::channel();
    *PICKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx); // (one waiting before it: let go, with none)
    to_kotlin("pick", spec);
    rx.recv().unwrap_or_default()
}
static PICKED: Mutex<Option<std::sync::mpsc::Sender<Vec<std::path::PathBuf>>>> = Mutex::new(None);

// (one of Core's own that takes bytes and a number, and answers with bytes or null)
fn answer(name: &str, sig: &str, bytes: &[u8], n: JValue) -> Option<Option<Vec<u8>>> {
    let (vm, class) = VM.get()?;
    let mut env = vm.attach_current_thread_permanently().ok()?;
    let r = (|| -> jni::errors::Result<Option<Vec<u8>>> {
        let b = env.byte_array_from_slice(bytes)?;
        let out = env.call_static_method(class_of(class), name, sig, &[JValue::Object(&b), n])?.l()?;
        env.delete_local_ref(b)?;
        if out.is_null() {
            return Ok(None);
        }
        let out = JByteArray::from(out);
        let v = env.convert_byte_array(&out)?;
        env.delete_local_ref(out)?; // (a thread that asks for each picture of a video never goes back to Java, which would let them go)
        Ok(Some(v))
    })();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    r.ok()
}

/// Links: opened by the phone (its browser, or the app that takes them).
pub fn open(url: &str) {
    to_kotlin("open", url);
}
