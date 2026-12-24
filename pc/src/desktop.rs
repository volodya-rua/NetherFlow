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

// ---------- the screen kept on ----------
static AWAKE: AtomicBool = AtomicBool::new(false);

impl App {
    /// Every pass (main.rs's logic): on while a song plays or Drive mode is open, and the window is on screen — let go
    /// on pause, minimised, and at the end. Off screen (the tests) only said in the log: the real screen is never held.
    pub fn keep_awake(&mut self, ctx: &egui::Context) {
        let on = (self.playing || self.driving()) && ctx.input(|i| i.viewport().minimized != Some(true));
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
                Some(l) => self.open_nf_link(l),
                None => crate::songs(&f, &mut songs),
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
