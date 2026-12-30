// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Settings › Update (the page's updCheck, updGet and Update notifications): the newest release on GitHub looked at, and
// this app's own file in it (NetherFlow-<version>-windows-x64.exe) downloaded beside this one as <exe>.new a megabyte
// at a time, then checked: its size, and its SHA-256 against GitHub's digest of it, else its line in the release's
// SHA256SUMS. No checksum or a wrong one: refused and deleted, never run. A release that also has <that file>.br
// (tools/pack_br.js, less than half the size): that one downloaded, unpacked as it arrives, and the program it unpacks
// to checked the same way, never let past the plain file's size; anything wrong with it, the plain one, unsaid. "Restart to finish": this one renamed <exe>.old
// (Windows lets a running program's file be renamed), the new one given its name and started with the same arguments,
// this one closed; the .old deleted at the next start. Got but never restarted for: put in place the same way as the
// app closes, not started (the current app's helper's install on quit) — the next start is the new one. A release
// without that file (the current app's) has nothing for this one: "the latest". A folder that can't be written
// (Program Files), or Linux (always: pick_on): the release page instead. Android: its own APK (NetherFlow-<version>-android.apk, a TV's 32-bit one -android-tv.apk) downloaded into the
// app's cache and checked the same way, then given to Android's installer, which asks first and only takes one signed
// with the same key (MainActivity.install — as the current app's UpdatePlugin.apk).
// Quietly too: 12 s after the start, then every 3 hours, once in 20 hours at most, never offline — a newer one told once
// (netherflow.updtold): the system's notification while the window isn't in front and Update notifications is On, else
// a word in the app. The notification clicked: Settings (island.rs).
use crate::about::news::{self, News};
use crate::{net, App};
use eframe::egui;
use serde_json::Value;
use std::path::{Path, PathBuf};

const LATEST: &str = "https://api.github.com/repos/volodya-rua/NetherFlow/releases/latest";
const PAGE: &str = "https://github.com/volodya-rua/NetherFlow/releases/latest";
const MINE: &str = env!("CARGO_PKG_VERSION");
const HOUR: f64 = 3600.;
const STEP: u64 = 1 << 20; // (a megabyte a request, as the voice pack's)
const NO_SUM: &str = "the release can't be checked, so it wasn't downloaded";

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    next: String,
    url: String,
    size: u64,
    sha: Option<String>,  // (GitHub's digest of it)
    sums: Option<String>, // (else the release's SHA256SUMS, where its line is)
    packed: Option<(String, u64)>, // (the release's <file>.br, its address and size: smaller to get)
    news: Option<News>, // (what's new in it, out of the release's words)
}

#[derive(Clone, Debug, Default, PartialEq)]
enum St {
    #[default]
    Idle,
    Checking(bool), // (quiet: by itself)
    Latest,
    Ready(Found),
    Getting(Found, f32),
    Got(String, String), // (the version, and the SHA-256 it was checked against: read again before it's put in place)
    Place(String), // (a newer one, but this folder can't be written)
    Error(String),
}

pub struct State {
    st: St,
    next: f64, // (the quiet check's time, on the app's clock)
    show: bool, // (the notification clicked: the Update row brought into view when Settings next lays it out)
    settings: Option<f64>, // (Settings just opened: when its own look is due — the current app's 300 ms after it opens)
    was_open: bool,
    looked: bool, // (a look begun this run: a quiet one that failed leaves Idle, but has looked, as the current app's 'error')
    news: Option<News>, // (a newer one's, while one is out: Settings' box says them — about/news.rs)
}

impl Default for State {
    fn default() -> Self {
        Self { st: St::Idle, next: 12., show: false, settings: None, was_open: false, looked: false, news: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Quiet, // (updquiet: as the timer would)
    Swap(String), // (updswap:<sha>: "Restart to finish" for a .new with that SHA-256, whatever the row says)
}

pub enum Msg {
    Checked(bool, Result<Option<Found>, String>),
    Getting(f32),
    Got(Result<String, String>),
    Gone(PathBuf),
}

// a version newer than another, up to four numbers ("1.10.0" over "1.9.3"); one that isn't numbers is never newer
fn newer(a: &str, b: &str) -> bool {
    let nums = |s: &str| -> Option<Vec<u64>> { s.split('.').map(|p| p.parse().ok()).collect::<Option<Vec<_>>>().filter(|v| (1..=4).contains(&v.len())) };
    let (Some(x), Some(y)) = (nums(a), nums(b)) else { return false };
    (0..4).map(|i| (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0))).find(|(p, q)| p != q).is_some_and(|(p, q)| p > q)
}

fn asset(v: &str) -> String {
    // (Android: the phone's app is 64-bit ARM, the TV's 32-bit: each asks for its own)
    if cfg!(target_os = "android") { format!("NetherFlow-{v}-android{}.apk", if cfg!(target_arch = "arm") { "-tv" } else { "" }) } else { format!("NetherFlow-{v}-windows-x64.exe") }
}

// the latest release's answer: a newer one with this app's own file in it, or nothing to get
fn pick(v: &Value, mine: &str) -> Option<Found> {
    pick_on(v, mine, std::env::consts::OS)
}

// (Linux: a newer one only told of, its release page opened, never downloaded — a .deb is the system's to update, and
// the one program file a release has is Windows', which a Linux copy must never put in its own place)
fn pick_on(v: &Value, mine: &str, os: &str) -> Option<Found> {
    let next = v["tag_name"].as_str()?.trim_start_matches('v');
    if !newer(next, mine) {
        return None;
    }
    let news = v["body"].as_str().and_then(news::read);
    if os == "linux" {
        return Some(Found { next: next.to_string(), url: PAGE.to_string(), size: 0, sha: None, sums: None, packed: None, news });
    }
    let all = v["assets"].as_array()?;
    let a = all.iter().find(|a| a["name"].as_str() == Some(&asset(next)))?;
    let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase).filter(|h| is_hex(h));
    let sums = all.iter().find(|a| a["name"] == "SHA256SUMS").and_then(|a| a["browser_download_url"].as_str()).map(str::to_string);
    let size = a["size"].as_u64().filter(|n| *n > 0)?;
    let br = format!("{}.br", asset(next));
    let packed = all.iter().find(|a| a["name"].as_str() == Some(&br)).and_then(|a| Some((a["browser_download_url"].as_str()?.to_string(), a["size"].as_u64().filter(|n| *n > 0 && *n < size)?)));
    Some(Found { next: next.to_string(), url: a["browser_download_url"].as_str()?.to_string(), size, sha, sums, packed, news })
}

fn is_hex(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())
}

// its line in a SHA256SUMS ("<hex>  <name>", or " *<name>")
fn sum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        let (h, n) = (w.next()?, w.next()?);
        (n.trim_start_matches('*') == name && is_hex(h)).then(|| h.to_ascii_lowercase())
    })
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn here() -> Result<PathBuf, String> {
    #[cfg(target_os = "android")]
    return std::env::var_os("TMPDIR").map(|d| PathBuf::from(d).join("NetherFlow.apk")).ok_or_else(|| "no cache folder".to_string()); // (its .new: the APK got)
    #[cfg(not(target_os = "android"))]
    std::env::current_exe().map_err(|e| e.to_string())
}

fn beside(exe: &Path, ext: &str) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(ext);
    PathBuf::from(s)
}

fn mb(n: u64) -> String {
    let m = n as f64 / 1e6;
    if m >= 10. { format!("{m:.0} MB") } else { format!("{m:.1} MB") }
}

// (no connection, in whatever words the system had for it: said plainly, as the page's updErr)
fn plain(e: String) -> String {
    let l = e.to_lowercase();
    if ["internet", "resolve", "dns", "host", "connect", "refused", "timed out", "timeout", "network", "unreachable", "offline"].iter().any(|w| l.contains(w)) {
        "GitHub couldn't be reached (check the connection)".into()
    } else {
        sys(e)
    }
}

// a system error in plain words: Windows' own sentence without its number ("Access is denied. (os error 5)": "access is
// denied"); the app's own words as they are
fn sys(e: String) -> String {
    let Some((s, _)) = e.split_once(" (os error") else { return e };
    let mut c = s.trim_end_matches('.').chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

fn check() -> Result<Option<Found>, String> {
    let (code, _, b) = net::ask("GET", LATEST, &[("Accept", "application/vnd.github+json"), ("User-Agent", "NetherFlow")], &[], "", 15).map_err(plain)?;
    if code != 200 {
        return Err(format!("GitHub answered with an error (HTTP {code})"));
    }
    let v: Value = serde_json::from_slice(&b).map_err(|_| "GitHub's answer couldn't be read".to_string())?;
    Ok(pick(&v, MINE))
}

// the folder this one's in, written to (Program Files: not without asking Windows; Linux: never, see pick_on)
fn writable() -> Result<(), String> {
    if cfg!(target_os = "linux") {
        return Err("Linux updates from the release page".into());
    }
    let new = beside(&here()?, ".new");
    std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(&new).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&new);
    Ok(())
}

// downloaded beside this one as <exe>.new and checked; anything else deleted
fn fetch(f: &Found, seen: &dyn Fn(f32)) -> Result<String, String> {
    let sha = match (&f.sha, &f.sums) {
        (Some(s), _) => s.clone(),
        (None, Some(u)) => {
            let (code, _, b) = net::ask("GET", u, &[("User-Agent", "NetherFlow")], &[], "", 30).map_err(plain)?;
            sum_for(&String::from_utf8_lossy(&b), &asset(&f.next)).filter(|_| code == 200).ok_or(NO_SUM)?
        }
        _ => return Err(NO_SUM.into()),
    };
    download(&net::part, f, &sha, &beside(&here()?, ".new"), seen)?;
    Ok(sha)
}

// net::part's shape: (status, the whole length if told, the bytes from..=to)
type Part<'a> = &'a dyn Fn(&str, u64, u64) -> Result<(u16, Option<u64>, Vec<u8>), String>;

// the packed one first, when the release has it; anything wrong with it: the plain one, in the same press
fn download(part: Part, f: &Found, sha: &str, new: &Path, seen: &dyn Fn(f32)) -> Result<(), String> {
    if let Some((url, size)) = &f.packed {
        if get(part, url, *size, true, f.size, sha, new, seen).is_ok() {
            return Ok(());
        }
    }
    get(part, &f.url, f.size, false, f.size, sha, new, seen).map_err(|e| {
        let _ = std::fs::remove_file(new);
        format!("{}, so it was deleted", sys(e))
    })
}

// the program as it's written into <exe>.new: counted and hashed, never past the size it has to be
struct Out {
    file: std::fs::File,
    hash: ring::digest::Context,
    n: u64,
    most: u64,
}

impl std::io::Write for Out {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if b.len() as u64 > self.most - self.n {
            return Err(std::io::Error::other("the download was the wrong size"));
        }
        self.file.write_all(b)?;
        self.hash.update(b);
        self.n += b.len() as u64;
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

// one of the release's two files got (`size` bytes of it) into `new`, unpacked on the way if it's the packed one; the
// program that makes checked: its size (`whole`) and its SHA-256
#[allow(clippy::too_many_arguments)]
fn get(part: Part, url: &str, size: u64, packed: bool, whole: u64, sha: &str, new: &Path, seen: &dyn Fn(f32)) -> Result<(), String> {
    use std::io::Write;
    let file = std::fs::File::create(new).map_err(|e| e.to_string())?;
    let mut out = Out { file, hash: ring::digest::Context::new(&ring::digest::SHA256), n: 0, most: whole };
    if packed {
        let mut z = brotli_decompressor::DecompressorWriter::new(out, 1 << 16);
        ranges(part, url, size, seen, &mut |b| z.write_all(b))?;
        out = z.into_inner().map_err(|_| "the download was cut short".to_string())?;
    } else {
        ranges(part, url, size, seen, &mut |b| out.write_all(b))?;
    }
    if out.n != whole {
        return Err("the download was the wrong size".into());
    }
    if hex(out.hash.finish().as_ref()) != sha {
        return Err("the download wasn't the right file".into());
    }
    Ok(())
}

// `size` bytes of a file, a megabyte a request, each handed on as it comes; `seen`: how much of it has
fn ranges(part: Part, url: &str, size: u64, seen: &dyn Fn(f32), take: &mut dyn FnMut(&[u8]) -> std::io::Result<()>) -> Result<(), String> {
    let mut n = 0u64;
    while n < size {
        let (code, all, b) = part(url, n, (n + STEP).min(size) - 1).map_err(plain)?;
        if !(code == 206 || code == 200 && n == 0) || b.is_empty() || all.is_some_and(|a| a != size) {
            return Err(format!("the download stopped (HTTP {code})"));
        }
        take(&b).map_err(|e| e.to_string())?;
        n += b.len() as u64;
        seen((n as f64 / size as f64) as f32);
        if code == 200 {
            break; // (the whole of it at once)
        }
    }
    if n != size {
        return Err("the download was the wrong size".into());
    }
    Ok(())
}

// a file's SHA-256, read from the disk
fn file_sha(p: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = ring::digest::Context::new(&ring::digest::SHA256);
    let mut b = vec![0u8; STEP as usize];
    loop {
        let n = f.read(&mut b).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(hex(h.finish().as_ref()));
        }
        h.update(&b[..n]);
    }
}

// this one renamed <exe>.old, the new one given its name (each step undone if the next fails) — only the file that was
// checked: the .new read again first, and anything else in its place (changed since, by whatever) deleted, never run
fn swap(sha: &str) -> Result<PathBuf, String> {
    let exe = here()?;
    let (old, new) = (beside(&exe, ".old"), beside(&exe, ".new"));
    if !new.is_file() {
        return Err("there's no new one to put in place".into());
    }
    if !file_sha(&new).is_ok_and(|h| !sha.is_empty() && h.eq_ignore_ascii_case(sha)) {
        let _ = std::fs::remove_file(&new);
        return Err("the new file didn't match, so it was deleted".into());
    }
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(e.to_string());
    }
    Ok(exe)
}

/// A start that's an update's restart: the one before it let go of the profile first (15 s at most), so this one
/// doesn't hand itself over to it (desktop.rs's claim).
pub fn wait_old(dir: &Path) {
    if std::env::var_os("NETHERFLOW_RESTARTED").is_none() {
        return;
    }
    std::env::remove_var("NETHERFLOW_RESTARTED");
    for _ in 0..150 {
        match std::fs::OpenOptions::new().write(true).open(dir.join("instance.lock")) {
            Ok(f) if !matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)) => return,
            Err(_) => return,
            _ => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
}

// a word for the row's button, made once and kept (Settings' Kind::Pill keeps a &'static str): a hundred and a few
fn keep(s: String) -> &'static str {
    static ALL: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = all.iter().find(|k| **k == s) {
        return k;
    }
    let k: &'static str = Box::leak(s.into_boxed_str());
    all.push(k);
    k
}

/// Settings opened: whether to look again (the current app's rule: never looked this run, or "up to date" over an hour ago).
fn on_open(st: &St, looked: bool, now_ms: f64, last_ms: f64) -> bool {
    match st {
        St::Idle => !looked,
        St::Latest => now_ms - last_ms > HOUR * 1000.,
        _ => false,
    }
}

impl App {
    /// At the start: the one before an update deleted, once it's let go (it may still be closing).
    pub fn update_start(&mut self) {
        let Ok(old) = here().map(|e| beside(&e, ".old")) else { return };
        if !old.exists() {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            for _ in 0..80 {
                if std::fs::remove_file(&old).is_ok() || !old.exists() {
                    let _ = tx.send(crate::Msg::Update(Msg::Gone(old)));
                    ctx.request_repaint();
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        });
    }

    /// Every frame: the quiet check when it's time.
    pub fn update_tick(&mut self, ctx: &egui::Context) {
        if self.o.demo {
            return; // (the pretend songs' runs — every other part's tests — never look by themselves: their stand-in's requests stay as they were)
        }
        // (Settings opened: looked for again 300 ms later, as the current app does — if it never looked this run, or its
        // last "up to date" is over an hour old)
        let open = self.panel == Some(crate::Panel::Settings);
        if open && !self.update.was_open {
            self.update.settings = Some(self.t + 0.3);
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
        self.update.was_open = open;
        if self.update.settings.is_some_and(|at| self.t >= at) {
            self.update.settings = None;
            let last = self.store.get("netherflow.updchecked").parse::<f64>().unwrap_or(0.);
            if on_open(&self.update.st, self.update.looked, crate::epoch_ms() as f64, last) {
                self.update_check(false);
            }
        }
        if self.t < self.update.next {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.update.next - self.t)); // (on time, even with nothing moving)
            return;
        }
        self.update.next = self.t + 3. * HOUR;
        self.update_daily();
    }

    // (once in 20 hours at most, quietly; offline: not tried)
    fn update_daily(&mut self) {
        let last = self.store.get("netherflow.updchecked").parse::<f64>().unwrap_or(0.);
        if !net::online() || (crate::epoch_ms() as f64 - last) < 20. * HOUR * 1000. {
            return self.note(format!("update quiet check skipped: {}", if net::online() { "checked within 20 hours" } else { "offline" }));
        }
        self.update_check(true);
    }

    fn update_check(&mut self, quiet: bool) {
        if matches!(self.update.st, St::Checking(_) | St::Getting(..) | St::Got(..)) {
            return;
        }
        self.update.st = St::Checking(quiet);
        self.update.looked = true;
        self.note(format!("update checking{}", if quiet { " quietly" } else { "" }));
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = check();
            let _ = tx.send(crate::Msg::Update(Msg::Checked(quiet, r)));
            ctx.request_repaint();
        });
    }

    // the row's button: what it says, done
    fn update_press(&mut self, ctx: &egui::Context) {
        match self.update.st.clone() {
            St::Checking(_) | St::Getting(..) => {}
            St::Ready(f) => {
                self.note(format!("update getting {}", f.next));
                self.update.st = St::Getting(f.clone(), 0.);
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let say = |m| {
                        let _ = tx.send(crate::Msg::Update(m));
                        ctx.request_repaint();
                    };
                    let r = fetch(&f, &|x| say(Msg::Getting(x)));
                    say(Msg::Got(r));
                });
            }
            St::Got(_, sha) => self.update_swap(ctx, &sha),
            St::Place(..) => self.open_link(PAGE),
            _ => self.update_check(false),
        }
    }

    // "Restart to finish": the new one in place, started with the same arguments, this one closed
    fn update_swap(&mut self, ctx: &egui::Context, sha: &str) {
        #[cfg(target_os = "android")]
        {
            // (Android: the APK checked again, then Android's installer asked — it says what came of it: update_android)
            let _ = ctx;
            let apk = here().map(|e| beside(&e, ".new"));
            match apk {
                Ok(p) if file_sha(&p).is_ok_and(|h| !sha.is_empty() && h.eq_ignore_ascii_case(sha)) => {
                    self.note("update handed to Android's installer".into());
                    crate::android::to_kotlin("install", &p.to_string_lossy());
                }
                _ => {
                    if let Ok(p) = apk {
                        let _ = std::fs::remove_file(p);
                    }
                    self.update.st = St::Error("the APK didn't match, so it was deleted".into());
                }
            }
            return;
        }
        let r = swap(sha).and_then(|exe| {
            std::process::Command::new(&exe).args(std::env::args_os().skip(1)).env("NETHERFLOW_RESTARTED", "1").spawn().map_err(|e| {
                // (it wouldn't start: this one back in its place, the new one kept beside it)
                let _ = std::fs::rename(&exe, beside(&exe, ".new"));
                let _ = std::fs::rename(beside(&exe, ".old"), &exe);
                e.to_string()
            })
        });
        match r {
            Ok(_) => {
                self.note("update swapped: restarting".into());
                self.update.st = St::Idle; // (in place: nothing left to put in as it closes)
                self.act(ctx, crate::Act::Close);
            }
            Err(e) => {
                self.note(format!("update swap failed: {e}"));
                self.update.st = St::Error(format!("it couldn't be put in place ({})", sys(e))); // (the system's number: the log's, not the row's)
            }
        }
    }

    /// As the app closes (on_exit): one got and checked but never restarted for, put in place as "Restart to finish"
    /// puts it — only the file that was checked (swap reads it again) — and not started: the next start is the new one.
    pub fn update_quit(&mut self) {
        if cfg!(target_os = "android") {
            return; // (nothing's put in place without Android's installer, which asks)
        }
        let St::Got(next, sha) = self.update.st.clone() else { return };
        match swap(&sha) {
            Ok(_) => self.note(format!("update {next} put in place as the app closed")),
            Err(e) => self.note(format!("update not put in place as the app closed: {e}")),
        }
    }

    pub fn update_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Quiet => self.update_daily(),
            Act::Swap(sha) => self.update_swap(ctx, &sha),
        }
    }

    pub fn update_msg(&mut self, m: Msg) {
        match m {
            Msg::Checked(quiet, r) => {
                if r.is_ok() {
                    self.store.set("netherflow.updchecked", crate::epoch_ms().to_string()); // (one that couldn't reach GitHub: asked again next start)
                }
                if let Ok(f) = &r {
                    self.update.news = f.as_ref().and_then(|f| f.news.clone());
                }
                self.update.st = match r {
                    Err(e) if quiet => {
                        self.note(format!("update quiet check failed: {e}")); // (nobody asked: nothing said)
                        St::Idle
                    }
                    Err(e) => {
                        self.note(format!("update error: {e}"));
                        St::Error(e)
                    }
                    Ok(None) => {
                        self.note(format!("update latest ({MINE})"));
                        St::Latest
                    }
                    Ok(Some(f)) => {
                        self.note(format!("update found {} ({} bytes, {})", f.next, f.size, if f.sha.is_some() { "digest" } else if f.sums.is_some() { "SHA256SUMS" } else { "no checksum" }));
                        if quiet && self.store.get("netherflow.updtold") != f.next {
                            self.update_tell(&f.next);
                        }
                        match writable() {
                            Ok(()) => St::Ready(f),
                            Err(why) => {
                                self.note(format!("update can't write beside it: {why}")); // (the system's words: the log's, not the row's)
                                St::Place(f.next)
                            }
                        }
                    }
                };
            }
            Msg::Getting(x) => {
                if let St::Getting(_, g) = &mut self.update.st {
                    *g = x.max(0.001);
                }
            }
            Msg::Got(r) => {
                let St::Getting(f, _) = self.update.st.clone() else { return };
                self.update.st = match r {
                    Ok(sha) => {
                        self.note(format!("update got {}: size and SHA-256 checked", f.next));
                        St::Got(f.next, sha)
                    }
                    Err(e) => {
                        self.note(format!("update refused: {e}"));
                        St::Error(e)
                    }
                };
            }
            Msg::Gone(p) => self.note(format!("update old deleted: {}", p.display())),
        }
    }

    // a newer one, said once: the system's notification while the window isn't in front (Update notifications On), else here
    fn update_tell(&mut self, next: &str) {
        self.store.set("netherflow.updtold", next);
        let front = self.ctx.input(|i| i.viewport().focused == Some(true) && i.viewport().minimized != Some(true));
        if self.store.get("netherflow.updnotify") != "Off" && !front && !crate::phone::tv() { // (a TV has no row to turn it off by)
            self.notify(&format!("NetherFlow {next} is out"), "Click to update it in Settings", "update"); // (island.rs; clicked: Settings)
        } else {
            let said = format!("NetherFlow {next} is out | Settings › Update");
            self.note(format!("update said {said}"));
            self.toast = Some((said, self.t, self.t + 6.));
        }
    }

    /// What's new in the newer version that's out, if one is (about/news.rs).
    pub(crate) fn update_news(&self) -> Option<&News> {
        self.update.news.as_ref()
    }

    /// The Update row's button, as things stand.
    pub fn update_pill(&self) -> &'static str {
        match &self.update.st {
            St::Idle => "Check for updates",
            St::Checking(_) => "Checking…",
            St::Latest => "Check again",
            St::Ready(f) => keep(format!("Get NetherFlow {} ({})", f.next, mb(f.packed.as_ref().map_or(f.size, |p| p.1)))), // (what is downloaded: the packed one, if there is one)
            St::Getting(_, g) => keep(format!("Getting… {}%", (g * 100.).round() as u32)),
            St::Got(..) if cfg!(target_os = "android") => "Install",
            St::Got(..) => "Restart to finish",
            St::Place(..) => "Open the release page",
            St::Error(_) => "Try again",
        }
    }

    /// The Update row's words, as things stand (the page's, where they fit).
    pub fn update_note(&self) -> String {
        let has = format!("You have NetherFlow {MINE}. ");
        match &self.update.st {
            St::Idle => has + "Updates come from GitHub.",
            St::Checking(_) => has + "Looking for a newer one…",
            St::Latest => format!("You have the latest ({MINE})."),
            St::Ready(f) => format!("NetherFlow {} is out (you have {MINE}). Everything stays.", f.next),
            St::Getting(f, _) => format!("Downloading NetherFlow {}…", f.next),
            St::Got(..) if cfg!(target_os = "android") => "Downloaded and checked. Press Install.".into(),
            St::Got(..) => "Downloaded and checked. Restart to finish.".into(),
            St::Place(next) if cfg!(target_os = "linux") => format!("NetherFlow {next} is out. Get it from the release page."),
            St::Place(next) => format!("NetherFlow {next} is out. It can't update in this folder."),
            St::Error(e) => has + &format!("Couldn't update: {e}."),
        }
    }

    /// Android's installer, on the APK given it (MainActivity.install): "allow" (Android's page to let NetherFlow install
    /// apps was opened: Install again once it's on), "asked" (its own box is up), "done", "failed <why>".
    #[cfg(target_os = "android")]
    pub fn update_android(&mut self, said: &str) {
        self.note(format!("update installer {said}"));
        let (k, why) = said.split_once(' ').unwrap_or((said, ""));
        match k {
            "allow" => self.toast = Some(("Allow NetherFlow to install apps, then press Install again".into(), self.t, self.t + 8.)),
            "failed" => self.update.st = St::Error(format!("Android didn't install it ({why})")),
            _ => {}
        }
    }

    /// The notification clicked (island.rs): Settings opened at the Update row (the page's openUpdate).
    pub fn update_show(&mut self) {
        self.update.show = true;
    }

    /// Settings laying out a row: the Update row brought into view, once, when the notification asked for it.
    pub fn update_into_view(&mut self, label: &str) -> bool {
        label == "Update" && std::mem::take(&mut self.update.show)
    }

    pub fn update_row(&self, label: &str) -> Option<String> {
        match label {
            "Update" => Some(String::new()),
            "Update notifications" => Some(if self.store.get("netherflow.updnotify") == "Off" { "Off" } else { "On" }.to_string()),
            _ => None,
        }
    }

    pub fn update_set(&mut self, ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            "Update" => self.update_press(ctx),
            "Update notifications" => self.store.set("netherflow.updnotify", if v == "Off" { "Off" } else { "" }),
            _ => return false,
        }
        true
    }

    /// The tests' --do names: updquiet (the quiet check, as the timer would), updswap:<sha> ("Restart to finish" for a
    /// .new with that SHA-256).
    pub fn update_named(&self, name: &str, arg: &str) -> Option<Act> {
        match name {
            "updquiet" => Some(Act::Quiet),
            "updswap" => Some(Act::Swap(arg.to_string())),
            _ => None,
        }
    }

    /// Its line in the tests' log: the row's button and words (once it's asked, or Settings is open).
    pub fn update_log(&self) -> Vec<String> {
        if self.update.st == St::Idle && self.panel != Some(crate::Panel::Settings) {
            return Vec::new();
        }
        vec![format!("   update {} | {}", self.update_pill(), self.update_note())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_opened_looks_as_the_current_app() {
        let now = 1e13;
        assert!(on_open(&St::Idle, false, now, now), "never looked this run");
        assert!(!on_open(&St::Idle, true, now, 0.), "a quiet look that failed: not again");
        assert!(on_open(&St::Latest, true, now, now - HOUR * 1000. - 1.), "up to date over an hour ago");
        assert!(!on_open(&St::Latest, true, now, now - HOUR * 1000. + 5.), "up to date within the hour");
        assert!(!on_open(&St::Checking(true), true, now, 0.) && !on_open(&St::Error("x".into()), true, now, 0.));
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("1.10.0", "1.9.3") && newer("0.2.1", "0.2") && newer("1.2.3.4", "1.2.3") && newer("2", "1.9.9.9"));
        assert!(!newer("0.2.0", "0.2.0") && !newer("0.2", "0.2.0") && !newer("1.9.3", "1.10.0"));
        assert!(!newer("2.0-beta", "0.2.0") && !newer("", "0.2.0") && !newer("1.2.3.4.5", "0.2.0"), "not a version: never newer");
    }

    #[test]
    fn only_a_release_with_this_apps_own_file() {
        let rel = |tag: &str, assets: Value| json!({ "tag_name": tag, "assets": assets });
        let exe = |v: &str, digest: Value| json!({ "name": asset(v), "size": 1234, "browser_download_url": format!("https://example.invalid/{v}.exe"), "digest": digest });
        let sha = "AB".repeat(32);
        let f = pick(&rel("v9.1.0", json!([exe("9.1.0", json!(format!("sha256:{sha}")))])), "0.2.0").unwrap();
        assert_eq!((f.next.as_str(), f.size, f.sha.as_deref(), f.sums), ("9.1.0", 1234, Some("ab".repeat(32).as_str()), None));
        // (what's new in it: out of the release's words, where they say so)
        let mut said = rel("v9.1.0", json!([exe("9.1.0", Value::Null)]));
        assert_eq!(pick(&said, "0.2.0").unwrap().news, None);
        said["body"] = json!("## What's new in 9.1.0\r\n\r\n### Fixed\r\n\r\n- **A thing:** works");
        assert_eq!(pick(&said, "0.2.0").unwrap().news.map(|n| (n.v, n.parts)), Some(("9.1.0".into(), vec![("Fixed".into(), vec![("A thing".into(), "Works.".into())])])));
        // (today's 1.6.5: the current app's files only — nothing for this one)
        assert_eq!(pick(&rel("v1.6.5", json!([{ "name": "NetherFlow-Setup-1.6.5.exe", "size": 9, "browser_download_url": "x" }])), "0.2.0"), None);
        assert_eq!(pick(&rel("v0.2.0", json!([exe("0.2.0", Value::Null)])), "0.2.0"), None, "the same version: nothing to get");
        assert_eq!(pick(&rel("v9.1.0", json!([exe("9.0.0", Value::Null)])), "0.2.0"), None, "another version's file isn't it");
        // (no digest: the release's SHA256SUMS)
        let f = pick(&rel("9.1.0", json!([exe("9.1.0", Value::Null), { "name": "SHA256SUMS", "size": 99, "browser_download_url": "https://example.invalid/SHA256SUMS" }])), "0.2.0").unwrap();
        assert_eq!((f.sha, f.sums.as_deref()), (None, Some("https://example.invalid/SHA256SUMS")));
        // (the packed one beside it, taken only when it's the smaller)
        let br = |n: u64| json!({ "name": format!("{}.br", asset("9.1.0")), "size": n, "browser_download_url": "https://example.invalid/br" });
        let packed = |n: u64| pick(&rel("9.1.0", json!([br(n), exe("9.1.0", Value::Null)])), "0.2.0").unwrap().packed;
        assert_eq!((packed(99), packed(1234)), (Some(("https://example.invalid/br".to_string(), 99)), None));
        assert_eq!(pick(&rel("9.1.0", json!([exe("9.1.0", json!("md5:abc"))])), "0.2.0").unwrap().sha, None, "a digest that isn't SHA-256 isn't one");
        // Linux: told of a newer one, never given the Windows file (the release page instead)
        let l = pick_on(&rel("v9.1.0", json!([exe("9.1.0", Value::Null)])), "0.2.0", "linux").unwrap();
        assert!(l.next == "9.1.0" && l.url == PAGE && l.size == 0 && l.sha.is_none() && l.sums.is_none());
        assert_eq!(pick_on(&rel("v0.2.0", json!([exe("0.2.0", Value::Null)])), "0.2.0", "linux"), None);
    }

    #[test]
    fn the_packed_one_and_else_the_plain_one() {
        // (a made-up program, and it packed by Node's zlib as tools/pack_br.js packs: quality 11, a 16 MB window)
        let program = b"NetherFlow, a made-up program. ".repeat(3000);
        let packed: &[u8] = &[95, 71, 107, 129, 223, 145, 96, 199, 32, 107, 152, 34, 160, 251, 107, 16, 167, 50, 52, 29, 6, 71, 87, 167, 90, 228, 90, 146, 78, 100, 57, 76, 187, 112, 197, 77, 65, 137, 117, 203, 40, 160, 118, 0, 122, 92, 44, 0];
        // ...one a line longer (more than it may unpack to), and one as long that isn't it
        let longer: &[u8] = &[95, 84, 107, 129, 223, 153, 96, 199, 72, 56, 91, 209, 157, 107, 24, 229, 91, 152, 83, 183, 193, 209, 213, 169, 50, 180, 6, 105, 113, 147, 3, 27, 112, 2, 158, 39, 18, 78, 32, 183, 11, 87, 220, 20, 148, 164, 46, 163, 140, 186, 3, 208, 199, 197, 2, 24, 1, 91, 12, 0];
        let other: &[u8] = &[95, 71, 107, 129, 223, 145, 96, 199, 154, 172, 49, 57, 36, 126, 214, 101, 104, 110, 117, 26, 196, 41, 12, 78, 182, 200, 209, 181, 36, 157, 200, 242, 152, 118, 225, 138, 155, 130, 146, 88, 42, 163, 132, 250, 1, 104, 113, 177, 0, 1];
        let sha = hex(ring::digest::digest(&ring::digest::SHA256, &program).as_ref());
        let new = std::env::temp_dir().join(format!("netherflow-packed-{}.new", std::process::id()));
        // the release's two files served as asked; None: no such file (404). Gives what came of it and what was asked
        let run = |br: Option<Option<&[u8]>>, plain: &[u8]| {
            let size = br.map(|b| b.map_or(10, |b| b.len() as u64));
            let f = Found { next: "9.1.0".into(), url: "exe".into(), size: program.len() as u64, sha: None, sums: None, packed: size.map(|n| ("br".into(), n)), news: None };
            let asked = std::cell::RefCell::new(Vec::new());
            let part = |url: &str, from: u64, to: u64| {
                asked.borrow_mut().push(url.to_string());
                let file = if url == "br" { br.flatten() } else { Some(plain) };
                Ok(match file {
                    Some(b) => (206, Some(b.len() as u64), b[from as usize..(to as usize + 1).min(b.len())].to_vec()),
                    None => (404, None, b"Not Found".to_vec()),
                })
            };
            let seen = std::cell::Cell::new(0.);
            let r = download(&part, &f, &sha, &new, &|x| seen.set(x));
            let got = std::fs::read(&new).ok();
            if r.is_ok() {
                assert!(got.as_deref() == Some(&program[..]) && seen.get() == 1., "what was got is the program");
            } else {
                assert!(got.is_none(), "a refused one is deleted");
            }
            (r, asked.into_inner().join(" "))
        };
        assert_eq!(run(Some(Some(packed)), &program), (Ok(()), "br".into()), "the packed one alone");
        assert_eq!(run(None, &program), (Ok(()), "exe".into()), "no packed one in the release");
        for (br, why) in [
            (None, "listed but not there"),
            (Some(&packed[..packed.len() - 3]), "cut short"),
            (Some(longer), "unpacks to more than the program's size"),
            (Some(other), "unpacks to another program"),
            (Some(&program[..100]), "not Brotli at all"),
        ] {
            assert_eq!(run(Some(br), &program), (Ok(()), "br exe".into()), "{why}: the plain one");
        }
        let mut wrong = program.clone();
        wrong[0] ^= 1;
        assert_eq!(run(Some(Some(other)), &wrong), (Err("the download wasn't the right file, so it was deleted".into()), "br exe".into()), "both wrong: refused");
        // (the cap: not a byte past the program's size reaches the disk)
        let part = |_: &str, _: u64, _: u64| Ok((206, Some(longer.len() as u64), longer.to_vec()));
        assert!(get(&part, "br", longer.len() as u64, true, program.len() as u64, &sha, &new, &|_| {}).is_err());
        assert!(std::fs::metadata(&new).unwrap().len() <= program.len() as u64);
        let _ = std::fs::remove_file(&new);
    }

    #[test]
    fn checksums_and_sha256() {
        let a = "a".repeat(64);
        let sums = format!("{}  NetherFlow-Setup-9.1.0.exe\n{}  *NetherFlow-9.1.0-windows-x64.exe\nnot a line\n", "b".repeat(64), a.to_uppercase());
        assert_eq!(sum_for(&sums, "NetherFlow-9.1.0-windows-x64.exe"), Some(a));
        assert_eq!(sum_for(&sums, "NetherFlow-9.2.0-windows-x64.exe"), None);
        assert_eq!(sum_for("xyz  NetherFlow-9.1.0-windows-x64.exe", "NetherFlow-9.1.0-windows-x64.exe"), None, "not a SHA-256");
        // (SHA-256's own test vectors: FIPS 180-2's "abc", and nothing)
        assert_eq!(hex(ring::digest::digest(&ring::digest::SHA256, b"abc").as_ref()), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(ring::digest::digest(&ring::digest::SHA256, b"").as_ref()), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        let p = std::env::temp_dir().join(format!("netherflow-file-sha-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        let got = file_sha(&p);
        let _ = std::fs::remove_file(&p);
        assert_eq!(got.unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", "a file's SHA-256, read from the disk");
        assert_eq!((mb(12_345_678), mb(2_500_000)), ("12 MB".to_string(), "2.5 MB".to_string()));
        assert_eq!(plain("io: Connection refused (os error 10061)".into()), "GitHub couldn't be reached (check the connection)");
        assert_eq!(sys("The process cannot access the file because it is being used by another process. (os error 32)".into()), "the process cannot access the file because it is being used by another process");
        assert_eq!(sys("GitHub answered with an error (HTTP 403)".into()), "GitHub answered with an error (HTTP 403)", "the app's own words as they are");
        assert_eq!(keep("Getting… 5%".into()) as *const str, keep("Getting… 5%".into()) as *const str, "kept once");
    }
}
