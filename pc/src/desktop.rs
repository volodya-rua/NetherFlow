// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The desktop's own: the screen kept on while a song plays (the page's keepAwake, the shell's awake()), and one NetherFlow
// at a time — a second start brings the open window forward and hands it its song files (the shell's show_running).
use crate::App;
use eframe::egui;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------- the screen kept on ----------
static AWAKE: AtomicBool = AtomicBool::new(false);
// (since when logic() has run with no ui() after it)
static UNDRAWN: Mutex<Option<Instant>> = Mutex::new(None);

/// ui() runs: the window's drawn, and on screen (keep_awake).
pub fn drawn() {
    *UNDRAWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

// (3 s of logic() alone: the window isn't on screen)
fn unseen(since: &mut Option<Instant>, now: Instant) -> bool {
    now.duration_since(*since.get_or_insert(now)) >= Duration::from_secs(3)
}

impl App {
    /// Every pass (main.rs's logic): on while a song plays or Drive mode is open, and the window is on screen — let go
    /// on pause, minimised, and at the end. Off screen (the tests) only said in the log: the real screen is never held.
    pub fn keep_awake(&mut self, ctx: &egui::Context) {
        let mut on = (self.playing || self.driving()) && ctx.input(|i| i.viewport().minimized != Some(true));
        // (Wayland never says a window is minimised: its frames are only held back, and eframe runs logic() alone — for 3 s,
        // and it's away. Looked at again each second while the screen's held: nothing else may run logic() there)
        if cfg!(target_os = "linux") && on {
            on = !unseen(&mut UNDRAWN.lock().unwrap_or_else(|e| e.into_inner()), Instant::now());
            if on {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
        self.awake(on);
    }

    pub fn awake(&mut self, on: bool) {
        if AWAKE.swap(on, Relaxed) == on {
            return;
        }
        if self.o.offscreen {
            self.note(format!("awake {on}"));
        } else {
            hold(on);
        }
    }

    /// Another start of NetherFlow handed this one its song files: the window brought forward (restored if minimised),
    /// the files played — as a drop on the window plays them.
    pub fn again(&mut self, files: Vec<PathBuf>) {
        if self.o.offscreen {
            self.note(format!("again shown | files {}", files.len())); // (the tests: never brought over what the user is doing)
        } else {
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        let mut songs = Vec::new();
        for f in files {
            match f.to_str().filter(|l| crate::links::is_link(l)) {
                Some(l) => self.link_given(&self.ctx.clone(), l),
                None => songs.push(f),
            }
        }
        if !songs.is_empty() {
            self.open(songs);
        }
    }

    /// Once, as the app starts: another start's word listened for (claim() took the profile's lock).
    pub fn again_start(&mut self) {
        let Some((l, token)) = HEAR.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let mut b = String::new();
                let _ = (&s).take(64 * 1024).read_to_string(&mut b);
                let mut lines = b.lines();
                if lines.next() == Some(token.as_str()) {
                    let _ = (&s).write_all(b"1"); // (the other start's answer: heard)
                    let _ = tx.send(crate::Msg::Again(lines.map(PathBuf::from).collect()));
                    ctx.request_repaint();
                }
            }
        });
    }
}

// Windows' own: for this thread (the window's, which lives as long as the app) — display and system kept on
#[cfg(windows)]
fn hold(on: bool) {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    // (ES_CONTINUOUS, with ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED while it's on)
    unsafe {
        SetThreadExecutionState(0x8000_0000 | if on { 0x3 } else { 0 });
    }
}
// (Linux: the desktop's own inhibit, over D-Bus — island/lin.rs — asked on a thread: the desktop may be slow to answer)
#[cfg(target_os = "linux")]
fn hold(_on: bool) {
    std::thread::spawn(|| {
        // (whatever's wanted by the time it's asked: a quick play and pause never left holding the screen)
        if let Err(e) = crate::island::lin::inhibit(AWAKE.load(Relaxed)) {
            eprintln!("screen kept on: {e}");
        }
    });
}
// (Android: its window's own flag — Core.kt)
#[cfg(target_os = "android")]
fn hold(on: bool) {
    crate::android::to_kotlin("awake", if on { "1" } else { "0" });
}
#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
fn hold(_on: bool) {}

// ---------- eframe's own frame at rest ----------
/// Linux's frame (and --old-frame) draws only what changes, by the rule of Windows' own (frame.rs): once nothing's asked
/// for and the frame is the same as the last — its shapes, its letters' and pictures' textures, its scale — for a second,
/// the next comes when it's asked for, when the window's told something, or after a second; one that changed, and they
/// come at each refresh again for a second more. Software graphics keep their own pace (main.rs's ui()).
pub struct Rest {
    last: Vec<egui::epaint::ClippedShape>,
    scale: f32,
    moved: f64,        // (when the picture last changed; the window's clock, as `was` and `due`)
    was: f64,          // (the frame before)
    due: f64,          // (when the next one was asked for)
    at_once: bool,     // (… at once: it follows as frames do)
    off: f64,          // (what egui's clock is behind by: the rests left out)
    period: f32,       // (a refresh's length, as frames have come)
    step: Option<f32>, // (this frame comes after a rest: a refresh's length)
}

// (the app's own part of a frame is running, and has asked for the next at once)
static ASKING: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicBool = AtomicBool::new(false);

impl Rest {
    /// Once, as the app starts, after the other plugins: the shapes it compares are the ones drawn.
    pub fn start(ctx: &egui::Context) {
        ctx.set_repaint_observer(|r| {
            if r.delay.is_zero() && ASKING.load(Relaxed) {
                ASKED.store(true, Relaxed);
            }
        });
        ctx.add_plugin(Rest { last: Vec::new(), scale: 0., moved: 0., was: 0., due: 0., at_once: true, off: 0., period: 1. / 60., step: None });
    }
}

impl egui::Plugin for Rest {
    fn debug_name(&self) -> &'static str {
        "rest"
    }

    // the clocks after a rest, put right as frame.rs puts them: what moves steps by a refresh's length, as it would have
    // with a frame at each refresh all along, never by the whole rest — unless the frame came by a clock
    fn input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        let now = raw.time.unwrap_or(self.was);
        // (the same time: this frame laid out a second time)
        if now != self.was {
            let gap = now - self.was;
            self.step = (!self.at_once).then_some(self.period);
            if self.at_once && gap < 0.05 {
                self.period += (gap as f32 - self.period) * 0.1;
            } else if !self.at_once && (now < self.due || !raw.events.is_empty()) {
                self.off += (gap - self.period as f64).max(0.);
            }
            self.was = now;
            crate::smooth::rest(self.step);
        }
        raw.time = Some(now - self.off);
        raw.predicted_dt = self.step.unwrap_or(raw.predicted_dt);
    }

    fn on_begin_pass(&mut self, _: &mut egui::Ui) {
        ASKED.store(false, Relaxed);
        ASKING.store(true, Relaxed);
    }

    fn on_end_pass(&mut self, _: &mut egui::Ui) {
        ASKING.store(false, Relaxed);
    }

    fn output_hook(&mut self, ctx: &egui::Context, out: &mut egui::FullOutput) {
        if ASKED.load(Relaxed) {
            (self.moved, self.last) = (self.was, Vec::new()); // (not compared: the frames come anyway)
        } else if !out.textures_delta.is_empty() || out.pixels_per_point != self.scale || !crate::smooth::same(&out.shapes, &self.last) {
            (self.moved, self.scale) = (self.was, out.pixels_per_point);
            self.last.clone_from(&out.shapes);
        }
        let rests = self.was - self.moved >= 1.;
        let most = Duration::from_secs(rests as u64);
        ctx.request_repaint_after(most);
        let wait = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(most, |v| v.repaint_delay.min(most));
        (self.at_once, self.due) = (wait.is_zero(), self.was + wait.as_secs_f64());
    }
}

// ---------- one NetherFlow at a time ----------
// Per profile folder: its file `instance.lock` held locked while the app runs (let go by Windows even if it falls over),
// and beside it `instance`, the port and word another start reaches it at (this computer only).
static LOCK: Mutex<Option<std::fs::File>> = Mutex::new(None);
static HEAR: Mutex<Option<(TcpListener, String)>> = Mutex::new(None);

/// Before any window: this profile's lock taken (true: start), or the copy already open told and its files handed
/// over (false: this start ends).
pub fn claim(dir: &Path, files: &[PathBuf], offscreen: bool) -> bool {
    let _ = std::fs::create_dir_all(dir);
    let Ok(f) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("instance.lock")) else { return true };
    if !matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)) {
        if let Ok(l) = TcpListener::bind("127.0.0.1:0") {
            let token = format!("{:x}{:x}", crate::epoch_ms(), std::process::id());
            if let Ok(a) = l.local_addr() {
                let _ = std::fs::write(dir.join("instance"), format!("{} {token}", a.port()));
                *HEAR.lock().unwrap_or_else(|e| e.into_inner()) = Some((l, token));
            }
        }
        *LOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
        return true;
    }
    // (the open copy may be a moment from listening yet: tried for 5 s)
    let mut msg = String::new();
    for f in files {
        // (a netherflow:// link as it is: links.rs)
        let l = f.to_string_lossy();
        msg += &format!("\n{}", if crate::links::is_link(&l) { l.into_owned() } else { std::path::absolute(f).unwrap_or_else(|_| f.clone()).display().to_string() });
    }
    #[cfg(windows)]
    unsafe {
        // (this start was given the foreground: the open copy may take it)
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::ASFW_ANY);
    }
    for _ in 0..50 {
        let said = std::fs::read_to_string(dir.join("instance")).unwrap_or_default();
        if let Some((port, token)) = said.split_once(' ') {
            if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port.parse().unwrap_or(0))) {
                // (shown only once it answers: the shell's show_running and its 204)
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
                let mut b = [0; 1];
                if s.write_all(format!("{token}{msg}").as_bytes()).and_then(|_| s.shutdown(std::net::Shutdown::Write)).and_then(|_| s.read_exact(&mut b)).is_ok() {
                    return false;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    message("NetherFlow is open but not answering. Close it, then try again.", offscreen);
    false
}

// a word to the user before any window (the shell's desktop::message) — the tests: only said, nothing over the screen
fn message(t: &str, offscreen: bool) {
    #[cfg(windows)]
    if !offscreen {
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
        unsafe { MessageBoxW(None, &windows::core::HSTRING::from(t), &windows::core::HSTRING::from("NetherFlow"), MB_OK | MB_ICONINFORMATION) };
        return;
    }
    let _ = offscreen;
    eprintln!("netherflow: {t}");
}

/// Let go as the app ends.
pub fn release() {
    LOCK.lock().unwrap_or_else(|e| e.into_inner()).take();
}

#[cfg(test)]
mod tests {
    use super::*;

    // a minimised window on Wayland: away once logic() has run 3 s with nothing drawn, back as soon as it's drawn
    #[test]
    fn a_window_not_drawn_for_3_s_is_away() {
        let (t, mut since) = (Instant::now(), None);
        let at = |ms| t + Duration::from_millis(ms);
        assert!(!unseen(&mut since, at(0)) && !unseen(&mut since, at(2900)) && unseen(&mut since, at(3000)));
        since = None;
        assert!(!unseen(&mut since, at(4000)));
    }

    // eframe's own frame: at each refresh while its picture changes or the app asks, and for a second after; then one a
    // second. After a rest egui's clock goes on by a refresh when the window's told something, and by the real time when
    // the frame came by a clock
    #[test]
    fn eframes_frame_rests_when_nothing_moves() {
        let ctx = egui::Context::default();
        Rest::start(&ctx);
        let next = std::sync::Arc::new(Mutex::new(Duration::MAX));
        let n = next.clone();
        ctx.set_request_repaint_callback(move |r| {
            let mut n = n.lock().unwrap();
            *n = (*n).min(r.delay);
        });
        // (a frame at `t`: a box `w` across, the app asking for the next at once or not, the pointer moved or not — egui's
        // clock and its step, and how long till the next frame)
        let frame = |t: f64, w: f32, ask: bool, told: bool| {
            *next.lock().unwrap() = Duration::MAX;
            let events = if told { vec![egui::Event::PointerMoved(egui::pos2(300., 300.))] } else { vec![] };
            let mut clock = (0., 0.);
            let _ = ctx.run_ui(egui::RawInput { time: Some(t), events, ..Default::default() }, |ui| {
                clock = ui.ctx().input(|i| (i.time, i.stable_dt));
                ui.painter().rect_filled(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 10.)), 0., egui::Color32::RED);
                if ask {
                    ui.ctx().request_repaint();
                }
            });
            (clock.0, clock.1, next.lock().unwrap().as_secs_f64())
        };
        let hz = 1. / 60.;
        let near = |a: f64, b: f64| (a - b).abs() < 0.002;
        let run = |from: f64, w: f32, ask: bool| (1..=120).map(|k| frame(from + k as f64 * hz, w, ask, false).2).collect::<Vec<_>>();
        let waits = run(0., 10., false);
        assert!(waits[..55].iter().all(|w| *w == 0.) && waits[70..].iter().all(|w| *w == 1.), "still for a second, then a frame a second: {waits:?}");
        let (t, _, wait) = frame(3., 10., false, false);
        assert!(near(t, 3.) && wait == 1., "come by the clock: the real time ({t}), and resting on ({wait})");
        let (t, dt, _) = frame(3.4, 10., false, true);
        assert!(near(t, 3. + hz) && near(dt as f64, hz), "the pointer after a rest: a refresh on, not the rest: {t} {dt}");
        assert_eq!(frame(3.4 + hz, 20., false, false).2, 0., "a changed picture: the next at once");
        assert!(run(3.42, 20., true).iter().all(|w| *w == 0.), "the app asking: at each refresh, the picture the same");
        let waits = run(5.5, 20., false);
        assert!(waits[..55].iter().all(|w| *w == 0.) && *waits.last().unwrap() == 1., "asked no more: at rest again after a second: {waits:?}");
    }
}
