// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! What went wrong, kept: crash.log in the app's data folder (the profile's), a line for each panic, graphics error and
//! lost graphics device — what it said, where, the graphics card and its driver, the window's size. A graphics error is
//! no longer a crash: wgpu's own handler ended the app on the first one (an older office PC's built-in graphics,
//! opening Settings); here it's written down, and the backdrop drawn still from then on (main.rs, gpu_trouble). A lost
//! device — a driver's reset — ends in a panic inside egui's drawing: written down, and the app started again (`again`).

use eframe::{egui, egui_wgpu::wgpu};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

static DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
static CARD: Mutex<String> = Mutex::new(String::new());
static SIZE: AtomicU64 = AtomicU64::new(0);
static ERRORS: AtomicU32 = AtomicU32::new(0);
static AGAIN: OnceLock<(bool, bool)> = OnceLock::new(); // (may start again: not in the tests; already on software graphics)
/// A graphics error since the app last looked (main.rs: the backdrop drawn still from then on).
pub static FAULT: AtomicBool = AtomicBool::new(false);
/// The graphics device lost (main.rs: the app starts again; a phone's opens another by itself, its music going on: android.rs).
pub static LOST: AtomicBool = AtomicBool::new(false);
/// How many graphics cards this run has let go of (a phone's alone).
pub static CARDS: AtomicU32 = AtomicU32::new(0);

/// Something made on the graphics card, for all to use: none till it's made, and once the card is gone; another in its
/// place when the next is opened.
pub struct Of<T>(std::sync::RwLock<Option<std::sync::Arc<T>>>);
impl<T: Send + Sync + 'static> Of<T> {
    pub const fn new() -> Self {
        Self(std::sync::RwLock::new(None))
    }
    pub fn get(&self) -> Option<std::sync::Arc<T>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn set(&self, t: T) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = Some(std::sync::Arc::new(t));
    }
    /// Made on a thread of its own (kept only if the card it was made on is still the one).
    pub fn make(&'static self, f: impl FnOnce() -> T + Send + 'static) {
        let n = CARDS.load(Relaxed);
        std::thread::spawn(move || {
            let t = f();
            if CARDS.load(Relaxed) == n {
                self.set(t);
            }
        });
    }
    #[cfg(any(target_os = "android", test))]
    pub fn clear(&self) {
        aside(self.0.write().unwrap_or_else(|e| e.into_inner()).take());
    }
}

/// Let go on a thread of its own: what was made on a card that's gone, whose driver may never be done with it.
#[cfg(any(target_os = "android", test))]
pub fn aside<T: Send + 'static>(t: T) {
    std::thread::spawn(move || drop(t));
}

/// The background on trial — the one wanted: its place, its name, whether trial.txt names it, and since when it's been drawn. Its
/// name stays in that file, in the profile, till it's been drawn 10 s or the app closes: a driver that falls over making
/// or drawing it takes the whole app with it, nothing said, and would again at every start (Soul, on a few PCs). A
/// device lost over a background in its first two minutes leaves its name there too.
static TRIAL: Mutex<Trial> = Mutex::new(Trial { k: usize::MAX, name: String::new(), kept: false, drawn: None });
struct Trial {
    k: usize,
    name: String,
    kept: bool,
    drawn: Option<std::time::Instant>,
}

fn trial_file() -> Option<std::path::PathBuf> {
    DIR.get().filter(|_| !cfg!(target_os = "android")).map(|d| d.join("trial.txt")) // (a phone ends apps as it likes)
}

/// Smoke is drawn in the place of the background the last run fell over on, till one is picked — the same one too, to try
/// it again (settings.rs, set) —, and still to be said (main.rs, gpu_trouble).
pub static FELL: AtomicBool = AtomicBool::new(false);
pub static TELL: AtomicBool = AtomicBool::new(false);

/// The background the last run fell over on: Smoke in its place, the pick kept (gfx.rs).
pub fn fell() -> Option<String> {
    let n = std::fs::read_to_string(trial_file()?).ok()?;
    FELL.store(true, Relaxed);
    TELL.store(true, Relaxed);
    write(&format!("the background {n} brought the app down last time: Smoke in its place"));
    Some(n)
}

/// Each frame: background `k` is wanted (`name`: asked for only as it changes); `drawn`: it's been drawn.
pub fn trial(k: usize, drawn: bool, name: impl Fn() -> String) {
    let Some(f) = trial_file() else { return };
    let mut t = TRIAL.lock().unwrap_or_else(|e| e.into_inner());
    if t.k != k {
        *t = Trial { k, name: name(), kept: true, drawn: None };
        let _ = std::fs::write(&f, &t.name);
    }
    if drawn {
        t.drawn.get_or_insert_with(std::time::Instant::now);
    }
    if t.kept && t.drawn.is_some_and(|at| at.elapsed().as_secs() >= 10) {
        t.kept = false;
        let _ = std::fs::remove_file(f);
    }
}

/// The app closes as it should: nothing on trial.
pub fn trial_over() {
    let mut t = TRIAL.lock().unwrap_or_else(|e| e.into_inner());
    if let (true, Some(f)) = (std::mem::take(&mut t.kept), trial_file()) {
        let _ = std::fs::remove_file(f);
    }
}

/// At the start: where crash.log goes (none: the tests without a profile), whether a lost device may start the app
/// again (not off the screen: the tests), and the panic's line written before Rust's own — one from the graphics' own
/// code (egui's drawing, wgpu) is the card gone: the app started again.
pub fn init(dir: Option<std::path::PathBuf>, restart: bool, software: bool) {
    if let Some(d) = dir {
        let _ = DIR.set(d);
    }
    let _ = AGAIN.set((restart, software));
    let rust = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        // (a phone's app goes on after one: the first 50 are written, or one at every picture would fill the file)
        static N: AtomicU32 = AtomicU32::new(0);
        if cfg!(target_os = "android") && N.fetch_add(1, Relaxed) >= 50 {
            return;
        }
        // (only the drawing thread's: a builder thread's panic is caught by its join, and the app carries on)
        let card = restarts(p.location().map(|l| l.file()), std::thread::current().name());
        let then = if card { if again() { " -> started again" } else { " -> the graphics gone, not started again" } } else { "" };
        write(&format!("panic {}{then}", p.to_string().replace('\n', " ")));
        rust(p);
    }));
}

/// The app started again, with the same arguments, after the one before lets go (update.rs's wait_old) — on software
/// graphics if this was already a start after a lost device. False in the tests, or when it wouldn't start.
pub fn again() -> bool {
    static ONCE: AtomicBool = AtomicBool::new(false);
    {
        // (over a background in its first two minutes: its name left for the next start — and never taken back as this one closes)
        let mut t = TRIAL.lock().unwrap_or_else(|e| e.into_inner());
        if let (true, Some(f)) = (t.drawn.is_some_and(|at| at.elapsed().as_secs() < 120), trial_file()) {
            let _ = std::fs::write(f, &t.name);
            t.kept = false;
        }
    }
    let &(ok, soft) = AGAIN.get().unwrap_or(&(false, false));
    let lost_before = std::env::var_os("NETHERFLOW_GPU_LOST").is_some();
    if !ok || last(lost_before, soft) || ONCE.swap(true, Relaxed) {
        if ok && last(lost_before, soft) {
            write("giving up: already on software graphics after a lost device, not started again");
        }
        return false;
    }
    let mut c = std::process::Command::new(std::env::current_exe().unwrap_or_default());
    c.args(std::env::args_os().skip(1)).env("NETHERFLOW_RESTARTED", "1").env("NETHERFLOW_GPU_LOST", "1");
    if std::env::var_os("NETHERFLOW_GPU_LOST").is_some() && !soft {
        c.arg("--software");
    }
    c.spawn().is_ok()
}

/// A start already on software graphics after a lost device is the last one: no chain of starts, a window each time.
fn last(lost_before: bool, soft: bool) -> bool {
    lost_before && soft
}

/// A panic that starts the app again: from the graphics' own code, on the thread that draws the window (frame.rs's
/// "frames", or eframe's on the main one) — never a background program's builder (gfx.rs), whose panic is caught.
fn restarts(file: Option<&str>, thread: Option<&str>) -> bool {
    file.is_some_and(|f| f.contains("wgpu")) && matches!(thread, Some("main" | "frames"))
}

/// The window's size in pixels (each frame: cheap).
pub fn size(w: f32, h: f32) {
    SIZE.store((w as u64) << 32 | h as u64, Relaxed);
}

/// The line written: what, the card, the window. To stderr as well.
pub fn write(what: &str) {
    let s = SIZE.load(Relaxed);
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let line = format!("{at} | {what} | graphics {} | window {}x{}\n", CARD.lock().unwrap_or_else(|e| e.into_inner()), s >> 32, s & 0xffff_ffff);
    eprint!("netherflow: {line}");
    if let Some(d) = DIR.get() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("crash.log")) {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

/// The device's errors written down, never a panic (the first 20 to the file: one each frame would fill it), and its loss.
pub fn watch(device: &wgpu::Device, info: &wgpu::AdapterInfo, ctx: egui::Context) {
    *CARD.lock().unwrap_or_else(|e| e.into_inner()) = format!("{} (driver {} {}, {:?})", info.name, info.driver, info.driver_info, info.backend);
    let (c, n) = (ctx.clone(), CARDS.load(Relaxed));
    device.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| {
        if CARDS.load(Relaxed) != n {
            return; // (a card that's gone)
        }
        if ERRORS.fetch_add(1, Relaxed) < 20 {
            write(&format!("graphics error {}", e.to_string().replace('\n', " ")));
        }
        FAULT.store(true, Relaxed);
        c.request_repaint();
    }));
    device.set_device_lost_callback(move |why, msg| {
        if CARDS.load(Relaxed) != n {
            return;
        }
        write(&format!("graphics device lost ({why:?}) {msg}"));
        LOST.store(true, Relaxed);
        ctx.request_repaint();
    });
}

/// `f`'s graphics errors caught (each kind), where a plainer way can stand in: what the first said, when it made one.
pub fn caught<T>(device: &wgpu::Device, f: impl FnOnce() -> T) -> Result<T, String> {
    let scopes = [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Internal].map(|k| device.push_error_scope(k));
    let t = f();
    let mut bad = None;
    for s in scopes.into_iter().rev() {
        if let std::task::Poll::Ready(Some(e)) = std::future::Future::poll(std::pin::pin!(s.pop()), &mut std::task::Context::from_waker(std::task::Waker::noop())) {
            bad = Some(e.to_string().replace('\n', " "));
        }
    }
    bad.map_or(Ok(t), Err)
}

#[cfg(test)]
mod tests {
    #[test]
    fn restart_once_and_drawing_thread_only() {
        assert!(!super::last(true, false) && !super::last(false, true) && super::last(true, true));
        assert!(super::restarts(Some("egui-wgpu/src/renderer.rs"), Some("main")) && super::restarts(Some("wgpu/x.rs"), Some("frames")));
        assert!(!super::restarts(Some("wgpu/src/backend.rs"), Some("gfx-warm")) && !super::restarts(Some("wgpu/x.rs"), None));
        assert!(!super::restarts(Some("src/screen.rs"), Some("main")));
    }

    // what's made on a card that has gone meanwhile isn't kept for the next one
    #[test]
    fn made_on_the_card_there_is() {
        static A: super::Of<u32> = super::Of::new();
        static B: super::Of<u32> = super::Of::new();
        let until = |ok: &dyn Fn() -> bool| (0..200).any(|_| ok() || { std::thread::sleep(std::time::Duration::from_millis(10)); false });
        A.make(|| 1);
        assert!(until(&|| A.get().as_deref() == Some(&1)));
        A.clear();
        assert!(A.get().is_none());
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        B.make(move || { let _ = rx.recv(); 2 });
        super::CARDS.fetch_add(1, super::Relaxed);
        tx.send(()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(60));
        assert!(B.get().is_none());
    }
}
