// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Sync (Settings › Sync: the page's #syncPanel). Everywhere: the library — liked songs, playlists, saved albums, history
// and stats — the same on all of one's devices, on any network, with no account. One device makes a library code (16
// letters and numbers, and its QR code), the others are given it; a key made from the code seals it all here before it
// goes, and NetherFlow's relay (relay/worker.js, /l/) keeps only the latest sealed copy, which it can't read. A run (the
// page's lsRun): the relay's copy (unless unchanged), what changed here since the last run, the two made one and the
// library made that (the rules: sync/merge.rs), and the result sent if it's new. Once, with your phone: the swap over
// the Wi-Fi (the 12-number code) — this computer's side of it, a small server open for five minutes (main.js's).
// This file is that part's own — its presses, what its threads say back, what it remembers, and the places the rest of
// the app calls (main.rs, screen.rs, settings.rs).
//
// The relay is the person's real one: a test run reaches only the stand-in for it (net::ask goes where --net says), and
// the swap's server, in a test run, listens on 127.0.0.1 alone.
mod merge;
pub(crate) use merge::theirs;

use crate::pages::link;
use crate::people::draw::{code as draw_qr, name_in, pill};
use crate::people::{pack, qr};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{gfx, icons, net, App};
use eframe::egui::epaint::RectShape;
use eframe::egui::{self, pos2, vec2, Align2, Galley, Pos2, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const RELAY: &str = "https://netherflow-relay.netherflow.workers.dev/l/";
/// What's kept: Sync everywhere on (the page's LIBSYNC: { code, at, pushed, joining }), and beside the store, the copy
/// the last run left (the page keeps it in IndexedDB) with its code.
const LIBSYNC: &str = "netherflow.libsync";
const BASE: &str = "netherflow.libsync.base.json";
/// The swap's ports: the phone looks on these.
const PORTS: [u16; 3] = [47321, 47322, 47323];

/// What a press of this part's does: Act::Libsync(..) in a screen's `acts`, done in sync_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// Settings › Sync: its panel.
    Panel,
    /// Everywhere: Turn on (a test run may give its code), Join (a typed code), Sync now, and the three pressed twice —
    /// New code, Turn off, Delete everywhere; Scan a code.
    On(Option<String>),
    Join(String),
    Now,
    NewCode,
    Off,
    Delete,
    Scan,
    /// Once, with your phone: Show the QR code (a test run may give its 12 numbers), Cancel.
    SwapOpen(Option<String>),
    SwapCancel,
    /// (the tests only: this app as the phone — the swap's other side — with the computer at 127.0.0.1 on that port)
    SwapJoin(String, u16),
    /// (the tests only: the connection back, as the system says it — net.rs)
    Online,
}

/// What its threads say back: sent as crate::Msg::Libsync(..), taken in sync_msg.
pub enum Msg {
    /// The library here asked for, to be made one with the relay's copy beside the screen's thread: which turning-on it's
    /// for, and the copy the last run left, read from its file (when none was held). None back: turned off, or another
    /// code, since.
    Take(u32, Option<Arc<Value>>, mpsc::Sender<Option<Here>>),
    /// … and made: which turning-on it's for, the merged copy, and — with something new from the other devices in it —
    /// the library it was made with (its print). Some(false) back: changed here since, so it's made again; None as above.
    Made(u32, Arc<Value>, Option<u64>, mpsc::Sender<Option<bool>>),
    /// A run done: which turning-on it was for, and how it went.
    Done(u32, Run),
    /// The swap: its server open, or not (another app has its ports).
    Opened(u32, Option<Opened>),
    /// A phone's library, opened (None: sealed with another code): this computer's, to send back, or why not.
    In(Option<Value>, mpsc::Sender<Result<Value, &'static str>>),
    /// (the tests' phone) What the computer sent back, by its name — or why not: 0 none found, 403 another code, else
    /// it didn't go through.
    Got(Result<(String, Value), u16>),
}

/// The library here as a run takes it: itself and its print, the copy the last run left, this device's stats, the
/// playlists edited together and this device's id.
pub struct Here {
    lib: crate::library::Library,
    print: u64,
    base: Option<Arc<Value>>,
    stats: Value,
    cols: HashMap<String, String>,
    me: String,
}

/// A run's end: the relay's copy as it is now and its version, when this device's was sent, how it went.
pub struct Run {
    remote: Option<Arc<Value>>,
    ver: u64,
    pushed: Option<i64>,
    end: End,
}

pub enum End {
    Done,
    Stop(&'static str),
    Failed(String),
    Dropped,
}

/// The swap's server, open: its code, its port, and the switch that closes it.
pub struct Opened {
    code: String,
    port: u16,
    host: String,
    stop: Arc<AtomicBool>,
}

#[derive(Clone)]
struct Ls {
    code: String,
    at: f64,
    pushed: f64,
    joining: bool,
}

#[derive(Default)]
enum Then {
    #[default]
    None,
    NewCode,
    Drop(String),
}

struct Sy {
    code: String,
    port: u16,
    addrs: Vec<String>,
    name: String,
    until: f64,
    close_at: Option<f64>,
    stop: Arc<AtomicBool>,
    qr: Vec<Vec<bool>>,
}

impl Sy {
    fn at(&self) -> String {
        format!("This computer: {} | {} | open for 5 minutes", self.name, if self.addrs.is_empty() { "no network".into() } else { self.addrs.join(", ") })
    }
}

/// What to do when the phone doesn't find it.
pub(crate) const FIRE: &str = if cfg!(windows) { " Not found? Set Wi-Fi to Private, allow NetherFlow in the firewall." } else { "" };

/// What it remembers while the app runs: App.libsync.
#[derive(Default)]
pub struct State {
    // Sync everywhere, on (as kept); the copy the last run left; the relay's copy and its version; a run going, one more
    // asked for meanwhile, the library being made a copy (not a change of its own); when the next run starts; which
    // turning-on runs are for; what to say under it; the code typed; a button pressed once of the three pressed twice
    // (1 New code, 2 Turn off, 3 Delete everywhere) and until when; what comes after a run (New code's steps); the
    // library's liked songs, playlists and albums as last seen; when the five-minute run was last; the connection's
    // comings back as last seen (net.rs); joined (told how much is here after the first run); the code's QR code; the
    // runs done (the tests' log)
    ls: Option<Ls>,
    base: Option<Arc<Value>>,
    remote: Option<Arc<Value>>,
    ver: u64,
    busy: bool,
    again: bool,
    applying: bool,
    timer: Option<f64>,
    gen: u32,
    say: String,
    code_in: String,
    sure: (u8, f64),
    then: Then,
    print: u64,
    every: f64,
    backs: u32,
    away: bool, // (the window minimised, as last seen: sync_window)
    joined: bool,
    qr: (String, Vec<Vec<bool>>),
    runs: u32,
    // the swap: open; being opened; which opening counts; what it says
    sy: Option<Sy>,
    opening: bool,
    sy_gen: u32,
    sy_status: String,
}

// a row of the panel, as the page's syncRender puts them one under another
enum Row {
    Head(&'static str),
    Note(Arc<Galley>),
    Start,
    Code,
    Qr(bool),
    Big(String),
    Now(&'static str),
    Off(&'static str, &'static str),
    Show,
    Cancel,
}

// the key, id and write token of a code: made once (200,000 rounds), as the page's lsKeyFor
fn keys(code: &str) -> Arc<merge::Keys> {
    static KEPT: Mutex<Option<Arc<merge::Keys>>> = Mutex::new(None);
    let mut k = KEPT.lock().unwrap();
    if let Some(x) = k.as_ref().filter(|x| x.code == code) {
        return x.clone();
    }
    let x = Arc::new(merge::lib_keys(code));
    *k = Some(x.clone());
    x
}

struct Job {
    gen: u32,
    code: String,
    joining: bool,
    remote: Option<Arc<Value>>,
    ver: u64,
    pushed: f64,
    file: Option<PathBuf>,
    read_base: bool,
}

// A run (lsRun), on a thread of its own: the relay's copy (unless it's the one held: 304), made one with the library here
// (a copy of it: thousands of songs held the window up a tenth of a second), and the result sent if it's new — another device's sent meanwhile (409): merged with that one
// and sent again, four tries at most.
fn run(j: Job, tx: &mpsc::Sender<crate::Msg>, ctx: &egui::Context) -> Run {
    let k = keys(&j.code);
    let url = format!("{RELAY}{}", k.id);
    let (mut remote, mut ver, mut joining) = (j.remote, j.ver, j.joining);
    let out = |remote, ver, end| Run { remote, ver, pushed: None, end };
    let mut kept = None;
    if j.read_base {
        let b: Option<Value> = j.file.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok());
        kept = b.filter(|b| b["code"] == j.code.as_str()).map(|mut b| Arc::new(b["S"].take()));
    }
    for _ in 0..4 {
        let have = ver.to_string();
        let head: Vec<(&str, &str)> = if remote.is_some() { vec![("X-Have", &have)] } else { vec![] };
        match net::ask("GET", &url, &head, &[], "X-Version", 20) {
            Err(e) => return out(remote, ver, End::Failed(e)),
            Ok((410, ..)) => return out(remote, ver, End::Stop("gone")),
            Ok((404, ..)) if joining => return out(remote, ver, End::Stop("nocode")),
            Ok((404, ..)) => (remote, ver) = (None, 0),
            Ok((304, ..)) => {}
            Ok((s, v, body)) if (200..300).contains(&s) => match merge::lib_open(&k.key, &body) {
                Some(x) => (remote, ver) = (Some(Arc::new(x)), v.parse().unwrap_or(0)),
                None => return out(remote, ver, End::Failed("unreadable".into())),
            },
            Ok((s, ..)) => return out(remote, ver, End::Failed(format!("relay {s}"))),
        }
        let made = loop {
            let (back, wait) = mpsc::channel();
            let _ = tx.send(crate::Msg::Libsync(Msg::Take(j.gen, kept.take(), back)));
            ctx.request_repaint();
            let Ok(Some(h)) = wait.recv() else { break None };
            let (now, null) = (crate::epoch_ms() as i64, Value::Null);
            let b = h.base.as_deref().unwrap_or(&null);
            let l = merge::stamp(b, &merge::view(&h.lib, b, &h.stats, &h.cols), now, &h.me);
            let m = Arc::new(merge::merge(remote.as_deref().unwrap_or(&null), &l, now));
            let new = merge::seen(&m, &h.me) != merge::seen(&l, &h.me);
            let (back, wait) = mpsc::channel();
            let _ = tx.send(crate::Msg::Libsync(Msg::Made(j.gen, m.clone(), new.then_some(h.print), back)));
            ctx.request_repaint();
            match wait.recv() {
                Ok(Some(false)) => std::thread::sleep(Duration::from_secs(1)), // (an import coming in, say)
                r => break r.ok().flatten().map(|_| (m, now)),
            }
        };
        let Some((m, now)) = made else { return out(remote, ver, End::Dropped) };
        joining = false;
        if let Some(f) = &j.file {
            let _ = std::fs::write(f, format!("{{\"code\":{},\"S\":{m}}}", json!(j.code)));
        }
        // (plays — history and stats — go with a change of the rest, or once an hour)
        if remote.as_ref().is_some_and(|r| merge::heavy(&m) == merge::heavy(r) && (merge::light(&m) == merge::light(r) || now as f64 - j.pushed < 3600e3)) {
            break;
        }
        let body = merge::lib_seal(&k.key, &m);
        if body.len() > 4 << 20 {
            return out(remote, ver, End::Failed("too big".into()));
        }
        match net::ask("PUT", &url, &[("Content-Type", "application/octet-stream"), ("X-Write", &k.write), ("X-Base", &ver.to_string())], &body, "X-Version", 60) {
            Err(e) => return out(remote, ver, End::Failed(e)),
            Ok((409, ..)) => continue,
            Ok((410, ..)) => return out(remote, ver, End::Stop("gone")),
            Ok((s, ..)) if !(200..300).contains(&s) => return out(remote, ver, End::Failed(if s == 413 { "too big".into() } else { format!("relay {s}") })),
            Ok((_, v, _)) => return Run { ver: v.parse().unwrap_or(ver + 1), remote: Some(m), pushed: Some(now), end: End::Done },
        }
    }
    out(remote, ver, End::Done)
}

// the copy of a code deleted at the relay (Delete everywhere; the old code's, after New code): its other devices stop
fn drop_copy(code: String) {
    std::thread::spawn(move || {
        let k = keys(&code);
        let _ = net::ask("DELETE", &format!("{RELAY}{}", k.id), &[("X-Write", &k.write)], &[], "", 20);
    });
}

// ---------- the swap's server (main.js's syncHandle): GET /nf-sync/hello says who answers — never this computer's own
// name, often its owner's; POST /nf-sync/swap is a phone's library, sealed, taken in on the screen's thread and this
// one's sent back sealed. Five wrong codes and it closes. Anyone on the Wi-Fi can knock: two at once at most (the rest
// closed at once), a minute each to send. ----------

// a request as the phone sends one (its length given): its method, its path and its body — None when it isn't one, its
// body is over 64 MB (a library with big imported playlists runs to megabytes), or it isn't all here by `until`
// ponytail: a body sent in chunks isn't read (the phone's HTTP gives its length); add when a client does
fn request(s: &mut TcpStream, until: Instant) -> Option<(String, String, Vec<u8>)> {
    let (mut buf, mut chunk) = (Vec::new(), [0u8; 16384]);
    let end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        let n = some(s, &mut chunk, until).filter(|_| buf.len() < 64 << 10)?;
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let mut lines = head.lines();
    let mut first = lines.next()?.split(' ');
    let (method, path) = (first.next()?.to_string(), first.next()?.to_string());
    let len: usize = lines.filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.trim().parse().ok()).unwrap_or(0);
    if len > 64_000_000 {
        return None;
    }
    let mut body = buf[end + 4..].to_vec();
    while body.len() < len {
        let n = some(s, &mut chunk, until)?;
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Some((method, path, body))
}

// what comes next of a request, by `until` at the latest (None: closed, or its time's up — a sender that slow only holds
// one of the two places)
fn some(s: &mut TcpStream, chunk: &mut [u8], until: Instant) -> Option<usize> {
    let left = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
    s.set_read_timeout(Some(left)).ok()?;
    s.read(chunk).ok().filter(|n| *n > 0)
}

fn answer(s: &mut TcpStream, code: u16, body: &str) {
    let why = match code {
        200 => "OK",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Gone",
    };
    let _ = write!(s, "HTTP/1.1 {code} {why}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn handle(mut s: TcpStream, key: Arc<Vec<u8>>, stop: Arc<AtomicBool>, fails: Arc<AtomicU32>, tx: mpsc::Sender<crate::Msg>, ctx: egui::Context) {
    let _ = s.set_nonblocking(false);
    let Some((method, path, body)) = request(&mut s, Instant::now() + Duration::from_secs(60)) else { return };
    let (code, out) = if method == "GET" && path == "/nf-sync/hello" {
        (200, r#"{"app":"NetherFlow","name":"your computer"}"#.to_string())
    } else if method != "POST" || path != "/nf-sync/swap" {
        (404, "{}".to_string())
    // (a try counted as a wrong code before it's tried, given back if it's right: two at once never make a sixth; one
    // turned away isn't counted)
    } else if stop.load(Relaxed) || fails.try_update(Relaxed, Relaxed, |f| (f < 5).then_some(f + 1)).is_err() {
        (410, "{}".to_string())
    } else {
        let x = merge::swap_open(&key, String::from_utf8_lossy(&body).trim());
        let (back, wait) = mpsc::channel();
        let _ = tx.send(crate::Msg::Libsync(Msg::In(x, back)));
        ctx.request_repaint();
        match wait.recv_timeout(Duration::from_secs(60)) {
            Ok(Ok(mine)) => {
                fails.fetch_sub(1, Relaxed);
                (200, json!({ "data": merge::swap_seal(&key, &mine) }).to_string())
            }
            r => {
                if fails.load(Relaxed) >= 5 {
                    stop.store(true, Relaxed);
                }
                (403, json!({ "error": if let Ok(Err(e)) = r { e } else { "refused" } }).to_string())
            }
        }
    };
    answer(&mut s, code, &out);
}

fn serve(l: TcpListener, key: Arc<Vec<u8>>, stop: Arc<AtomicBool>, tx: mpsc::Sender<crate::Msg>, ctx: egui::Context) {
    let (fails, busy) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
    let _ = l.set_nonblocking(true);
    while !stop.load(Relaxed) {
        match l.accept() {
            // (two at once at most — a phone asks one thing at a time —, more closed at once: each may hold 64 MB)
            Ok((s, _)) if busy.load(Relaxed) >= 2 => drop(s),
            Ok((s, _)) => {
                busy.fetch_add(1, Relaxed);
                let (key, stop, fails, busy, tx, ctx) = (key.clone(), stop.clone(), fails.clone(), busy.clone(), tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    handle(s, key, stop, fails, tx, ctx);
                    busy.fetch_sub(1, Relaxed);
                });
            }
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

// (the tests' phone: a request to the computer at 127.0.0.1 — its status and its body)
fn ask_local(port: u16, method: &str, path: &str, body: &[u8], secs: f64) -> Option<(u16, Vec<u8>)> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs_f64(secs.min(5.))).ok()?;
    s.set_read_timeout(Some(Duration::from_secs_f64(secs))).ok()?;
    write!(s, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).ok()?;
    s.write_all(body).ok()?;
    let mut all = Vec::new();
    s.read_to_end(&mut all).ok()?;
    let end = all.windows(4).position(|w| w == b"\r\n\r\n")?;
    let code = String::from_utf8_lossy(&all[..end]).split(' ').nth(1)?.parse().ok()?;
    Some((code, all[end + 4..].to_vec()))
}

// a home network's address (the page's LAN_IP: 10.x, 172.16–31.x, 192.168.x): only those go in the QR code
fn lan_ip(a: &str) -> bool {
    a.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| matches!(ip.octets(), [10, ..] | [192, 168, ..]) || matches!(ip.octets(), [172, y, ..] if (16..=31).contains(&y)))
}

// this computer's address on its network: the one its way to a home network leaves from (nothing is sent)
// ponytail: one address — the page lists every adapter's; the others when a computer on two networks needs them
fn lan() -> Vec<String> {
    std::net::UdpSocket::bind("0.0.0.0:0").and_then(|u| u.connect("10.254.254.254:9").and_then(|_| u.local_addr())).map(|a| a.ip().to_string()).into_iter().filter(|ip| ip != "0.0.0.0").collect()
}

// the page's .pill with an icon before its words (Show the QR code): the mood's colour, its words and icon in the page's
#[allow(clippy::too_many_arguments)]
fn pill_ic(ui: &mut egui::Ui, p: &egui::Painter, th: &Th, icons: &mut icons::Icons, id: &str, x: f32, cy: f32, words: &str) -> bool {
    let t = lbl(words, th.bg).w(500.);
    let r = Rect::from_min_size(pos2(x, cy - 19.4), vec2(t.width(p) + 64., 38.8));
    let hr = ui::hit(ui, id, r, words); // (the page's pills: no hover of their own)
    crate::themes::look::pill(p, th, r);
    icons.paint(p, &icons::QR, pos2(r.left() + 28., cy), 16., th.bg);
    t.paint(p, pos2(r.left() + 44., cy), Align2::LEFT_CENTER);
    hr.clicked()
}

impl App {
    /// A test run: the swap's server on 127.0.0.1 alone, and no computer's real name on the screen.
    fn sync_test(&self) -> bool {
        self.o.offscreen || self.o.demo || self.o.net.is_some() // (not --profile: the person's own app runs with one)
    }

    // this device's id among the person's devices (the page's netherflow.device): made once
    pub(crate) fn sync_device(&mut self) -> String {
        let id = self.store.get("netherflow.device");
        if !id.is_empty() {
            return id.to_string();
        }
        let id = pack::code("0123456789abcdefghijklmnopqrstuvwxyz", 8);
        self.store.set("netherflow.device", id.as_str());
        id
    }

    fn sync_base_file(&self) -> Option<PathBuf> {
        self.store.dir().map(|d| d.join(BASE))
    }

    // the library's liked songs, playlists (and which are edited together: Edit together and its Stop are told too, as
    // the page's saveLib tells every change) and albums, in a number: a change of it is a change to sync
    fn sync_print(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let (mut h, l, cols) = (std::collections::hash_map::DefaultHasher::new(), &self.lib, self.collab_codes());
        l.liked.len().hash(&mut h);
        for t in &l.liked {
            t.id.hash(&mut h);
        }
        for p in &l.playlists {
            (&p.id, &p.name, p.tracks.len(), cols.get(&p.id)).hash(&mut h);
            for t in &p.tracks {
                t.id.hash(&mut h);
            }
        }
        for a in &l.albums {
            crate::artist::kept_key(a).hash(&mut h);
        }
        h.finish()
    }

    fn sync_keep(&mut self) {
        let v = self.libsync.ls.as_ref().map_or(Value::Null, |l| {
            let mut v = json!({ "code": l.code, "at": l.at as i64 });
            if l.pushed > 0. {
                v["pushed"] = json!(l.pushed as i64);
            }
            if l.joining {
                v["joining"] = json!(true);
            }
            v
        });
        self.store.set(LIBSYNC, v);
    }

    // a run in `secs` (the page's lsSoon: the one waiting put off)
    fn sync_soon(&mut self, secs: f64) {
        if self.libsync.ls.is_some() {
            self.libsync.timer = Some(self.t + secs);
            self.ctx.request_repaint_after(Duration::from_secs_f64(secs));
        }
    }

    fn sync_run(&mut self) {
        let Some(ls) = self.libsync.ls.clone() else { return };
        if self.libsync.busy {
            self.libsync.again = true;
            return;
        }
        self.libsync.busy = true;
        let s = &self.libsync;
        let job = Job { gen: s.gen, code: ls.code, joining: ls.joining, remote: s.remote.clone(), ver: s.ver, pushed: ls.pushed, file: self.sync_base_file(), read_base: s.base.is_none() };
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let gen = job.gen;
            let r = run(job, &tx, &ctx);
            let _ = tx.send(crate::Msg::Libsync(Msg::Done(gen, r)));
            ctx.request_repaint();
        });
    }

    // turned on here (a new code) or joined (another device's), as the page's lsStart
    fn sync_begin(&mut self, code: String, made: bool) {
        let s = &mut self.libsync;
        s.ls = Some(Ls { code, at: 0., pushed: 0., joining: !made });
        (s.base, s.remote, s.ver, s.joined, s.then, s.timer) = (None, None, 0, !made, Then::None, None);
        s.gen += 1;
        s.say = if made { String::new() } else { "Joining…".into() };
        self.sync_keep();
        self.sync_run();
    }

    // off here (lsStop): turned off, or the code gone at the relay, or no library has it
    fn sync_stop(&mut self, why: &str) {
        let s = &mut self.libsync;
        (s.ls, s.base, s.remote, s.ver, s.timer, s.then, s.joined) = (None, None, None, 0, None, Then::None, false);
        s.gen += 1;
        s.say = match why {
            "gone" => "Changed on another device: type its new code to sync",
            "nocode" => "No library has that code: check it on your other device.",
            _ => "",
        }
        .into();
        self.sync_keep();
        if let Some(f) = self.sync_base_file() {
            let _ = std::fs::remove_file(f);
        }
        if !why.is_empty() {
            self.toast = Some((self.libsync.say.clone(), self.t, self.t + 7.));
        }
    }

    // pressed twice within three seconds (the page's twice): the first press asks
    fn sync_twice(&mut self, k: u8) -> bool {
        let s = &mut self.libsync;
        let sure = s.sure.0 == k && self.t < s.sure.1;
        s.sure = if sure { (0, 0.) } else { (k, self.t + 3.) };
        sure
    }

    // the library made the copy, its other devices' stats kept for Your stats — not a change of its own to sync
    fn sync_apply(&mut self, m: &Value, me: &str) {
        let own = merge::own_songs(&self.lib); // (what the copy doesn't carry: just below)
        let others = merge::apply(&mut self.lib, m, me);
        merge::own_back(&mut self.lib, own); // (this device's own songs — song files' — never in it: where they were)
        self.collab_synced(m); // (a playlist edited together there: joined here too; stopped there: left here — collab.rs)
        if !others.is_empty() {
            let mut st = self.store.json("netherflow.stats").clone();
            merge::stats_with(&mut st, others);
            self.store.set("netherflow.stats", st);
        }
        self.libsync.applying = true;
        self.keep_lib();
        self.libsync.applying = false;
        self.libsync.print = self.sync_print();
    }

    // all of the library a copy has, in a number: the same, nothing of it changed since
    fn sync_whole(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.lib.print(), self.sync_print()).hash(&mut h);
        self.lib.recent.iter().for_each(|t| t.id.hash(&mut h));
        Value::from(self.lib.lists.clone()).to_string().hash(&mut h);
        h.finish()
    }

    // the library, for a run to make one with the relay's copy
    fn sync_take(&mut self, gen: u32, kept: Option<Arc<Value>>) -> Option<Here> {
        if gen != self.libsync.gen || self.libsync.ls.is_none() {
            return None;
        }
        if self.libsync.base.is_none() {
            self.libsync.base = kept;
        }
        let mine = &self.store.json("netherflow.stats")["mine"];
        let stats = if mine.is_object() { mine.clone() } else { merge::fresh_stats() };
        Some(Here { lib: self.lib.clone(), print: self.sync_whole(), base: self.libsync.base.clone(), stats, cols: self.collab_codes(), me: self.sync_device() })
    }

    // … made one. Nothing new from the other devices: what's changed here meanwhile is the next run's to tell. Something
    // new: the library made it, unless it's changed meanwhile (that would be undone)
    fn sync_made(&mut self, gen: u32, m: Arc<Value>, of: Option<u64>) -> Option<bool> {
        if gen != self.libsync.gen || self.libsync.ls.is_none() {
            return None;
        }
        if let Some(print) = of {
            if print != self.sync_whole() {
                return Some(false);
            }
            let me = self.sync_device();
            self.sync_apply(&m, &me);
        }
        self.libsync.base = Some(m);
        if let Some(ls) = &mut self.libsync.ls {
            ls.joining = false;
        }
        self.sync_keep();
        Some(true)
    }

    fn sync_done(&mut self, gen: u32, r: Run) {
        let s = &mut self.libsync;
        (s.busy, s.runs) = (false, s.runs + 1);
        if gen == s.gen && s.ls.is_some() {
            (s.remote, s.ver) = (r.remote, r.ver);
            let joined = std::mem::take(&mut s.joined);
            if let (Some(p), Some(ls)) = (r.pushed, &mut s.ls) {
                ls.pushed = p as f64;
            }
            match r.end {
                End::Done => {
                    if let Some(ls) = &mut s.ls {
                        ls.at = crate::epoch_ms() as f64;
                    }
                    s.say.clear();
                    self.sync_keep();
                    if joined {
                        self.say(format!("Synced everywhere: {} and {} here", crate::ui::many(self.lib.liked.len(), "liked song"), crate::ui::many(self.lib.playlists.len(), "playlist")));
                    }
                }
                End::Stop(why) => self.sync_stop(why),
                // ponytail: "offline" only where there's no internet at all (a test run's); a real failure is the relay's
                End::Failed(e) => {
                    s.say = (if e.contains("too big") {
                        "Your library is too big to sync (over 4 MB)"
                    } else if e == "offline" {
                        "Offline: it syncs when you're back online"
                    } else {
                        "Couldn't connect: it tries again in a few minutes"
                    })
                    .into()
                }
                End::Dropped => {}
            }
            // New code's steps (lsNewCode): the library as it is, under a new code; then the old copy deleted, so a lost
            // device stops
            match std::mem::take(&mut self.libsync.then) {
                Then::NewCode => {
                    if let Some(old) = self.libsync.ls.as_ref().map(|l| l.code.clone()) {
                        let base = self.libsync.base.clone(); // (kept: what changed since is still told apart)
                        self.sync_begin(pack::code(merge::LIB_ABC, 16), true);
                        (self.libsync.base, self.libsync.then) = (base, Then::Drop(old));
                    }
                }
                Then::Drop(old) => {
                    drop_copy(old);
                    self.say("New code: give it to your other devices");
                }
                Then::None => {}
            }
        }
        if std::mem::take(&mut self.libsync.again) {
            self.sync_soon(1.);
        }
    }

    // ---------- the swap ----------

    // open for five minutes, a code on the screen (the page's syncHost; main.js's sync-open)
    fn swap_open(&mut self, code: Option<String>) {
        if self.libsync.opening {
            return;
        }
        self.swap_close();
        let code = code.filter(|c| c.len() == 12 && c.bytes().all(|b| b.is_ascii_digit())).unwrap_or_else(|| pack::random(48).chunks(4).map(|b| char::from(b'0' + (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) % 10) as u8)).collect());
        let s = &mut self.libsync;
        (s.opening, s.sy_gen) = (true, s.sy_gen + 1);
        // (another address: for testing, as main.js's)
        let host = std::env::var("NETHERFLOW_SYNC_HOST").unwrap_or_else(|_| if self.sync_test() { "127.0.0.1" } else { "0.0.0.0" }.into());
        let (tx, ctx, gen) = (self.tx.clone(), self.ctx.clone(), self.libsync.sy_gen);
        std::thread::spawn(move || {
            let key = Arc::new(merge::swap_key(&code));
            let Some(l) = PORTS.iter().find_map(|p| TcpListener::bind((host.as_str(), *p)).ok()) else {
                let _ = tx.send(crate::Msg::Libsync(Msg::Opened(gen, None)));
                return ctx.request_repaint();
            };
            let (port, stop) = (l.local_addr().map_or(0, |a| a.port()), Arc::new(AtomicBool::new(false)));
            let _ = tx.send(crate::Msg::Libsync(Msg::Opened(gen, Some(Opened { code, port, host, stop: stop.clone() }))));
            ctx.request_repaint();
            serve(l, key, stop, tx, ctx);
        });
    }

    fn swap_close(&mut self) {
        if let Some(sy) = self.libsync.sy.take() {
            sy.stop.store(true, Relaxed);
        }
        (self.libsync.opening, self.libsync.sy_gen) = (false, self.libsync.sy_gen + 1);
    }

    fn swap_opened(&mut self, gen: u32, o: Option<Opened>) {
        self.libsync.opening = false;
        match o {
            Some(o) if gen == self.libsync.sy_gen => {
                let test = self.sync_test();
                let addrs = if test || o.host != "0.0.0.0" { vec![o.host] } else { lan() };
                // (on this computer's screen only: its name, as Windows has it — a test run's never)
                let name = if test { "TEST-PC".into() } else { std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok()).map_or("this computer".into(), |n| n.trim().to_string()) };
                let text = format!("netherflow-sync:1/{}/{}/{}", o.code, o.port, addrs.iter().filter(|a| lan_ip(a)).cloned().collect::<Vec<_>>().join(","));
                self.libsync.sy = Some(Sy { qr: qr::qr(&text).unwrap_or_default(), code: o.code, port: o.port, addrs, name, until: self.t + 300., close_at: None, stop: o.stop });
                self.libsync.sy_status.clear();
            }
            Some(o) => o.stop.store(true, Relaxed), // (cancelled meanwhile)
            None => self.libsync.sy_status = "Couldn't open the sync: try again".into(),
        }
    }

    // what the other device sent, added in; how many liked songs and playlists were new
    pub(crate) fn swap_take(&mut self, x: &Value, me: &str) -> (usize, usize) {
        let mut st = self.store.json("netherflow.stats").clone();
        let got = merge::swap_in(&mut self.lib, x, &mut st, me);
        self.store.set("netherflow.stats", st);
        self.keep_lib();
        got
    }

    // a phone's library come in (the page's onSyncIn): taken in, this computer's sent back, closed a moment later
    fn swap_in(&mut self, x: Option<Value>, back: mpsc::Sender<Result<Value, &'static str>>) {
        if self.libsync.sy.is_none() {
            let _ = back.send(Err("closed"));
            return;
        }
        let Some(x) = x else {
            let _ = back.send(Err("wrong code"));
            self.libsync.sy_status = "A phone tried a code that isn't this one".into();
            return;
        };
        let me = self.sync_device();
        let got = self.swap_take(&x, &me);
        let _ = back.send(Ok(merge::swap_out(&self.lib, self.store.json("netherflow.stats"), &me, "your computer")));
        let words = merge::said(x["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("your phone"), got);
        self.libsync.sy_status = words.clone();
        self.say(words);
        if let Some(sy) = &mut self.libsync.sy {
            sy.close_at = Some(self.t + 1.5);
        }
    }

    // (the tests' phone, the page's syncJoin: the computer said hello at 127.0.0.1, then the swap)
    fn swap_join(&mut self, typed: &str, port: u16) {
        let code: String = typed.chars().filter(char::is_ascii_digit).collect();
        if code.len() != 12 {
            self.libsync.sy_status = (if code.len() == 6 { "That code is from an older NetherFlow: update the computer" } else { "The code on the computer has 12 numbers" }).into();
            return;
        }
        self.libsync.sy_status = "Looking for your computer…".into();
        let me = self.sync_device();
        let out = merge::swap_out(&self.lib, self.store.json("netherflow.stats"), &me, "your phone");
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let key = merge::swap_key(&code);
            let got = (|| {
                let (s, b) = ask_local(port, "GET", "/nf-sync/hello", b"", 0.9).ok_or(0u16)?;
                let hi: Value = serde_json::from_slice(&b).unwrap_or_default();
                if s != 200 || hi["app"] != "NetherFlow" {
                    return Err(0);
                }
                let (s, b) = ask_local(port, "POST", "/nf-sync/swap", merge::swap_seal(&key, &out).as_bytes(), 90.).ok_or(1u16)?;
                if s == 403 {
                    return Err(403);
                }
                let d: Value = serde_json::from_slice(&b).unwrap_or_default();
                let x = d["data"].as_str().filter(|_| s == 200).and_then(|data| merge::swap_open(&key, data)).ok_or(1u16)?;
                Ok((hi["name"].as_str().unwrap_or("your computer").to_string(), x))
            })();
            let _ = tx.send(crate::Msg::Libsync(Msg::Got(got)));
            ctx.request_repaint();
        });
    }

    // ---------- the places the app calls ----------

    /// Once, as the app starts: Sync everywhere as kept, a run soon after (the page's, once its library is read).
    pub fn sync_start(&mut self) {
        let kept = self.store.json(LIBSYNC);
        self.libsync.ls = kept["code"].as_str().and_then(merge::lib_read).map(|code| Ls { code, at: kept["at"].as_f64().unwrap_or(0.), pushed: kept["pushed"].as_f64().unwrap_or(0.), joining: kept["joining"] == true });
        self.libsync.print = self.sync_print();
        self.sync_soon(2.5);
        let ctx = self.ctx.clone();
        net::watch(move || ctx.request_repaint()); // (the connection coming back: a run, as below)
    }

    /// The library was just kept (main.rs's keep_lib): a change of its liked songs, playlists or albums is synced
    /// everywhere in a few seconds, as the page's saveLib has it (what's played lately goes with the next run).
    pub fn sync_saved(&mut self) {
        if self.libsync.applying || self.libsync.ls.is_none() {
            return;
        }
        let p = self.sync_print();
        if p != self.libsync.print {
            self.libsync.print = p;
            self.sync_soon(4.);
        }
    }

    pub fn sync_act(&mut self, _ctx: &egui::Context, a: Act) {
        match a {
            Act::Panel => (self.panel, self.scroll) = (Some(crate::Panel::Sync), 0.),
            Act::On(code) => {
                let code = code.and_then(|c| merge::lib_read(&c)).unwrap_or_else(|| pack::code(merge::LIB_ABC, 16));
                self.sync_begin(code, true);
            }
            Act::Join(typed) => match merge::lib_read(&typed) {
                Some(code) => {
                    self.libsync.code_in.clear(); // (the field empty again, should it come back: turned off)
                    self.sync_begin(code, false)
                }
                None => self.libsync.say = "That isn't a library code: 16 letters and numbers.".into(),
            },
            Act::Now => self.sync_soon(0.),
            Act::NewCode => {
                if self.libsync.ls.is_some() && self.sync_twice(1) {
                    self.libsync.then = Then::NewCode;
                    self.sync_run();
                }
            }
            Act::Off => {
                if self.libsync.ls.is_some() && self.sync_twice(2) {
                    self.sync_stop("");
                }
            }
            Act::Delete => {
                if let Some(code) = self.libsync.ls.as_ref().map(|l| l.code.clone()).filter(|_| self.sync_twice(3)) {
                    drop_copy(code);
                    self.sync_stop("");
                    self.say("Sync everywhere is off, and its copy deleted");
                }
            }
            Act::Scan => self.scan_do(crate::bridge::scan::Do::Open(crate::bridge::scan::Mode::Library)), // (the page's openScan('library'))
            Act::SwapOpen(code) => self.swap_open(code),
            Act::SwapCancel => {
                self.swap_close();
                self.libsync.sy_status.clear();
            }
            Act::SwapJoin(code, port) => self.swap_join(&code, port),
            Act::Online => net::back(),
        }
    }

    pub fn sync_msg(&mut self, m: Msg) {
        match m {
            Msg::Take(gen, kept, back) => _ = back.send(self.sync_take(gen, kept)),
            Msg::Made(gen, m, of, back) => _ = back.send(self.sync_made(gen, m, of)),
            Msg::Done(gen, r) => self.sync_done(gen, r),
            Msg::Opened(gen, o) => self.swap_opened(gen, o),
            Msg::In(x, back) => self.swap_in(x, back),
            Msg::Got(r) => {
                self.libsync.sy_status = match r {
                    Ok((name, x)) => {
                        let me = self.sync_device();
                        let words = merge::said(&name, self.swap_take(&x, &me));
                        self.say(words.clone());
                        words
                    }
                    Err(403) => "Wrong code: check the computer's screen".into(),
                    Err(0) => "No computer found. Same Wi-Fi on both? Code still showing?".into(),
                    Err(_) => "The sync didn't go through: try again".into(),
                }
            }
        }
    }

    /// Every frame: a run when one is due, every five minutes besides (the page's, while it's on the screen), and a second
    /// after the connection comes back (the page's "online": lsSoon(1000)); the swap closed after five minutes, a moment
    /// after a phone synced, or after five wrong codes.
    pub fn sync_tick(&mut self, _ctx: &egui::Context) {
        if !self.about_agreed() {
            return; // (new terms not agreed to yet: nothing's sent; what's due goes once they are)
        }
        if self.libsync.ls.is_some() && !self.libsync.away && self.t - self.libsync.every >= 300. {
            self.libsync.every = self.t;
            self.sync_soon(0.);
        }
        let backs = net::backs();
        if backs != std::mem::replace(&mut self.libsync.backs, backs) {
            self.sync_soon(1.);
        }
        if self.libsync.timer.is_some_and(|at| self.t >= at) {
            self.libsync.timer = None;
            self.sync_run();
        }
        let Some(sy) = &self.libsync.sy else { return };
        if self.t >= sy.until {
            self.swap_close();
            self.libsync.sy_status = "The sync closed (5 minutes)".into();
        } else if sy.close_at.is_some_and(|c| self.t >= c) || sy.stop.load(Relaxed) {
            self.swap_close();
        }
    }

    /// Before every frame, and alone while the window's minimised (eframe runs no ui then: main.rs's logic): the window
    /// going and coming back, as the page's visibilitychange — minimised, a run now, what's changed here sent first;
    /// back, one in 0.3 s, what's new. ponytail: minimised, that run ends only once the window's shown again (its merge
    /// is the screen's), so then it's the one run, both ways; sent as it goes needs the ui to run while minimised.
    pub fn sync_window(&mut self, ctx: &egui::Context) {
        let away = ctx.input(|i| i.viewport().minimized == Some(true));
        if away != std::mem::replace(&mut self.libsync.away, away) && self.libsync.ls.is_some() {
            self.sync_soon(if away { 0. } else { 0.3 });
        }
    }

    /// Its Settings row (settings.rs, ROWS): Sync — On, or Set up.
    pub fn sync_row(&self, label: &str) -> Option<String> {
        (label == "Sync").then(|| if self.libsync.ls.is_some() { "On" } else { "" }.into())
    }

    /// The row's one button says what's on: On, or Set up.
    pub fn sync_rows(&self, out: &mut [crate::settings::Row]) {
        if let Some(r) = out.iter_mut().find(|r| r.label == "Sync").filter(|_| self.libsync.ls.is_some()) {
            r.kind = crate::settings::Kind::Seg(&["On"]);
        }
    }

    /// Its row pressed: Settings gives way to its panel.
    pub fn sync_set(&mut self, ctx: &egui::Context, label: &str, _v: &str) -> bool {
        if label != "Sync" {
            return false;
        }
        self.sync_act(ctx, Act::Panel);
        true
    }

    /// The tests' --do names of this part's (`name:arg`): syncpanel; sync:on[=code]|join=code|now|new|off|delete|scan;
    /// swap:open[=12 numbers]|cancel|join=12 numbers[@port]; online (the connection back).
    pub fn sync_named(&self, name: &str, arg: &str) -> Option<Act> {
        let (verb, val) = arg.split_once('=').unwrap_or((arg, ""));
        Some(match (name, verb) {
            ("syncpanel", _) => Act::Panel,
            ("online", _) => Act::Online,
            ("sync", "on") => Act::On(Some(val.to_string()).filter(|v| !v.is_empty())),
            ("sync", "join") => Act::Join(val.to_string()),
            ("sync", "now") => Act::Now,
            ("sync", "new") => Act::NewCode,
            ("sync", "off") => Act::Off,
            ("sync", "delete") => Act::Delete,
            ("sync", "scan") => Act::Scan,
            ("swap", "open") => Act::SwapOpen(Some(val.to_string()).filter(|v| !v.is_empty())),
            ("swap", "cancel") => Act::SwapCancel,
            ("swap", "join") => {
                let (code, port) = val.split_once('@').unwrap_or((val, "47321"));
                Act::SwapJoin(code.to_string(), port.parse().ok()?)
            }
            _ => return None,
        })
    }

    /// Sync everywhere for the phone's sheet: on — the code as it's read out, its text for a QR code, how it's going —,
    /// what's said under it, and which of the three pressed twice waits for its second press (1 New code, 2 Turn off,
    /// 3 Delete everywhere; 0: none).
    pub(crate) fn sync_phone(&self) -> (Option<(String, String, String)>, String, u8) {
        let (t, now, s) = (self.t, crate::epoch_ms() as f64, &self.libsync);
        let on = s.ls.as_ref().map(|ls| {
            let status = if s.busy {
                "Syncing…".into()
            } else if !s.say.is_empty() {
                s.say.clone()
            } else if ls.at > 0. {
                format!("Synced {}", merge::ago(now - ls.at))
            } else {
                "Not synced yet".into()
            };
            (merge::groups(&ls.code, 4, "-"), format!("netherflow-library:1/{}", ls.code), status)
        });
        (on, s.say.clone(), if t < s.sure.1 { s.sure.0 } else { 0 })
    }

    /// For its page (spread/sync.rs): the other devices that have synced, the last played on first — how long in all
    /// (seconds), and how long ago. One that has gone since is still among them: their listening is kept for good. None: not
    /// known yet (nothing synced since it was turned on).
    pub(crate) fn sync_others(&self) -> Option<Vec<(f64, String)>> {
        let (me, now) = (self.store.get("netherflow.device"), crate::epoch_ms() as f64);
        let all = self.libsync.base.as_ref()?["stats"].as_object();
        let days = |s: &Value| s["d"].as_object().into_iter().flatten().filter_map(|d| d.1.as_f64()).sum::<f64>();
        let mut all: Vec<(f64, f64)> = all.into_iter().flatten().filter(|(id, _)| *id != me).map(|(_, e)| (e[0].as_f64().unwrap_or(0.), days(&e[1]))).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        Some(all.into_iter().map(|(at, secs)| (secs, merge::ago(now - at))).collect())
    }

    /// … whether a code typed there is being looked for, and the line it's typed on.
    pub(crate) fn sync_joining(&self) -> bool {
        self.libsync.busy && self.libsync.ls.as_ref().is_some_and(|l| l.joining)
    }
    pub(crate) fn sync_typed(&mut self) -> &mut String {
        &mut self.libsync.code_in
    }

    /// … the swap, while it's open: its code in threes, and this computer as a phone finds it; what's said of it.
    pub(crate) fn swap_page(&self) -> (Option<(String, String)>, String) {
        let s = &self.libsync;
        (s.sy.as_ref().map(|sy| (merge::groups(&sy.code, 3, " "), sy.at())), s.sy_status.clone())
    }
    pub(crate) fn swap_qr(&self) -> Vec<Vec<bool>> {
        self.libsync.sy.as_ref().map_or_else(Vec::new, |sy| sy.qr.clone())
    }

    /// Its lines in the tests' log, written after each --do step.
    pub fn sync_log(&self) -> Vec<String> {
        let s = &self.libsync;
        let dash = |x: &str| if x.is_empty() { "-".to_string() } else { x.to_string() };
        vec![
            format!("   sync {} | busy {} | synced {} | ver {} | runs {} | say {}", s.ls.as_ref().map_or("off".into(), |l| merge::groups(&l.code, 4, "-")), s.busy, s.ls.as_ref().is_some_and(|l| l.at > 0.), s.ver, s.runs, dash(&s.say)),
            format!("   swap {} | status {}", s.sy.as_ref().map_or("closed".into(), |y| format!("open {} port {} on {}", merge::groups(&y.code, 3, " "), y.port, y.addrs.join(","))), dash(&s.sy_status)),
        ]
    }

    /// Its panel (Panel::Sync: the page's #syncPanel, a .moods.textp.qpanel popover), under the header at the right, as
    /// Listen together's is, moved by the wheel, closed by a press anywhere else; in it, what the page's syncRender
    /// shows on a computer. `pressed`: where a press landed this frame.
    pub fn sync_panel(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, pressed: Option<Pos2>) {
        let (ctx, mut p, th, w, h, ppp) = (c.ctx.clone(), c.p.clone(), c.th, c.w, c.h, c.ppp);
        let o = crate::settings::shown(&ctx, "sync", self.t); // (coming in, as the page's panels: all of it faded)
        p.multiply_opacity(o);
        let pw = 420f32.min(w - 32.);
        let fs = (0.06 * w).clamp(28., 40.); // (.name-in)
        let field = 13. + fs * 1.15;
        let side = 210f32.min(0.62 * w); // (.sync-qr)
        if let Some(ls) = &self.libsync.ls {
            let text = format!("netherflow-library:1/{}", ls.code);
            if self.libsync.qr.0 != text {
                self.libsync.qr = (text.clone(), qr::qr(&text).unwrap_or_default());
            }
        }
        let (t, now, s) = (self.t, crate::epoch_ms() as f64, &self.libsync);
        let twice = |k: u8, ask: &'static str, words: &'static str| if s.sure.0 == k && t < s.sure.1 { ask } else { words };
        // (its rows for a width inside its border and padding: the page's syncRender)
        let build = |iw: f32| {
            let note = |words: &str| Row::Note(txt(words, 10.5, Fam::Mono, th.ink(0.6)).ls(0.02).lh(16.8).wrap(iw - 16.).galley(&p));
            let mut rows = vec![Row::Head("Everywhere")];
            match &s.ls {
                None => {
                    rows.extend([note("Your library on all your devices, sent encrypted. No account."), Row::Start, Row::Code]);
                    if !s.say.is_empty() {
                        rows.push(note(&s.say));
                    }
                }
                Some(ls) => {
                    let status = if s.busy {
                        "Syncing…".into()
                    } else if !s.say.is_empty() {
                        s.say.clone()
                    } else if ls.at > 0. {
                        format!("Synced {}", merge::ago(now - ls.at))
                    } else {
                        "Not synced yet".into()
                    };
                    rows.extend([Row::Qr(false), Row::Big(merge::groups(&ls.code, 4, "-")), note("On your other devices: Settings › Sync, then scan or type this.")]);
                    rows.extend([Row::Now(twice(1, "Tap again: the old code stops", "New code")), Row::Off(twice(2, "Tap again to stop here", "Turn off"), twice(3, "Tap again: off everywhere", "Delete everywhere")), note(&status)]);
                }
            }
            rows.push(Row::Head("Once, with your phone"));
            match &s.sy {
                Some(sy) => {
                    rows.extend([Row::Qr(true), Row::Big(merge::groups(&sy.code, 3, " ")), note(&format!("On your phone: Settings › Sync, then scan or type this. Same Wi-Fi on both.{FIRE}")), note(&sy.at()), Row::Cancel]);
                }
                None => rows.extend([note("Swap your library with your phone. It never leaves your Wi-Fi."), Row::Show]),
            }
            if !s.sy_status.is_empty() {
                rows.push(note(&s.sy_status));
            }
            rows
        };
        // (.hist-h's 12 above it: Back is the panel's first, so no heading is its first child)
        let tall = |r: &Row| match r {
            Row::Head(_) => 34.8,
            Row::Note(g) => 28. + g.size().y,
            Row::Start | Row::Show => 50.8,
            Row::Code => 12. + field,
            Row::Qr(_) => 10. + side,
            Row::Big(_) => 58.,
            Row::Now(_) | Row::Cancel => 48.8,
            Row::Off(..) => 40.8,
        };
        // (Back, then each row 2 under the last — the panel's grid gap; one that scrolls is its bar's 10 narrower)
        let all = |rows: &[Row]| crate::settings::back_h() + rows.iter().map(|r| 2. + tall(r)).sum::<f32>();
        let (mut iw, mut rows) = (pw - 22., build(pw - 22.));
        if all(&rows) + 22. > crate::ui::panel_max(w, h) {
            (iw, rows) = (pw - 32., build(pw - 32.));
        }
        let content = all(&rows);
        let panel = Rect::from_min_size(pos2(w - c.pad - pw, crate::ui::panel_top(w, h)), vec2(pw, (content + 22.).min(crate::ui::panel_max(w, h))));
        let view = panel.shrink(1.);
        if pressed.is_some_and(|at| !panel.contains(at)) {
            self.panel = None;
        }
        if crate::themes::look::frost(c, &p, panel, 18., o) {
        } else if self.still {
            p.rect_filled(panel, 18., fade(th.bg, 0.96));
            p.rect_stroke(panel, 18., Stroke::new(1., th.ink(0.14)), StrokeKind::Inside);
        } else {
            let px = [panel.min.x * ppp, panel.min.y * ppp, panel.width() * ppp, panel.height() * ppp];
            p.add(gfx::Layer::new(None, vec![gfx::Pane { rect: px, prm: [18. * ppp, 1., 0., 2. + 0.4 * (1. - o)], tint: [self.pal[0][0], self.pal[0][1], self.pal[0][2], 0.72], ..Default::default() }]).callback(c.s));
        }
        ui.interact(panel, egui::Id::unique("sync-panel"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| panel.contains(at)) {
            self.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.scroll = self.scroll.clamp(0., (content + 22. - panel.height()).max(0.));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
        inside.set_clip_rect(view);
        inside.multiply_opacity(o);
        let ui = &mut inside;
        let pc = ui.painter().clone();
        let (x0, mut y) = (panel.left() + 11., panel.top() + 11. - self.scroll);
        let keys = ui::keys_at(&ctx);
        if crate::settings::back(ui, &pc, &th, &mut self.icons, "sync-back", pos2(x0, y), view, "Back: close Sync") {
            self.panel = None;
        }
        if ui::keys_came(&ctx, keys) {
            self.scroll += ui::into_view(Rect::from_min_size(pos2(x0, y), vec2(iw, crate::settings::back_h())), view);
        }
        y += crate::settings::back_h();
        let say = crate::Act::Libsync;
        // (every row, in sight or not — a few: Tab reaches each, past a tall one too (a QR code), brought into view as
        // Listen together's are)
        for r in rows {
            let top = y + 2.;
            y = top + tall(&r);
            let keys = ui::keys_at(&ctx);
            match r {
                Row::Head(words) => {
                    lbl(words, th.a).paint(&pc, pos2(x0 + 8., top + 20.4), Align2::LEFT_CENTER);
                }
                Row::Note(g) => {
                    pc.galley(pos2(x0 + 8., top + 14.), g, th.ink(0.6));
                }
                Row::Start => {
                    let (r, on) = pill(ui, &pc, &th, "sync-on", x0 + 12., top + 25.4, "Turn on", false, None);
                    if on {
                        acts.push(say(Act::On(None)));
                    }
                    if pill(ui, &pc, &th, "sync-scan", r.right() + 10., top + 25.4, "Scan a code", true, Some((&mut self.icons, &icons::QR))).1 {
                        acts.push(say(Act::Scan));
                    }
                }
                // (a code typed, then Join beside it; Enter joins too)
                Row::Code => {
                    let jw = lbl("Join", th.a).w(500.).width(&pc) + 32.;
                    let r = Rect::from_min_size(pos2(x0 + 12., top + 6.), vec2(iw - 34. - jw, field));
                    let resp = name_in(ui, &th, r, &mut self.libsync.code_in, "Or type its code", 24, fs, "The library code");
                    let enter = resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                    if pill(ui, &pc, &th, "sync-join", r.right() + 10., r.center().y, "Join", true, None).1 || enter {
                        acts.push(say(Act::Join(self.libsync.code_in.clone())));
                    }
                }
                // (.sync-qr: in the middle, its hairline, a glow of the mood's colour under it)
                Row::Qr(swap) => {
                    let q = Rect::from_min_size(pos2(x0 + (iw - side) * 0.5, top + 4.), vec2(side, side));
                    pc.add(RectShape::filled(q.translate(vec2(0., 14.)), 14., fade(th.a, 0.24)).with_blur_width(48.));
                    let s = &self.libsync;
                    draw_qr(&pc, q, if swap { s.sy.as_ref().map_or(&[][..], |y| &y.qr[..]) } else { &s.qr.1[..] }, 14.);
                    pc.rect_stroke(q, 14., Stroke::new(1., th.hair()), StrokeKind::Outside);
                }
                // (.tg-code b: the code big; smaller when it wouldn't fit, as the page's fitCode)
                Row::Big(words) => {
                    let tt = txt(&words, 46., Fam::Poster, th.a).ls(0.08);
                    let tw = tt.width(&pc);
                    let tt = if tw > iw - 28. { tt.size(46. * (iw - 28.) / tw) } else { tt };
                    tt.paint(&pc, pos2(x0 + 14., top + 29.), Align2::LEFT_CENTER);
                }
                Row::Now(fresh) => {
                    let (r, on) = pill(ui, &pc, &th, "sync-now", x0 + 12., top + 24.4, "Sync now", true, None);
                    if on {
                        acts.push(say(Act::Now));
                    }
                    if pill(ui, &pc, &th, "sync-new", r.right() + 10., top + 24.4, fresh, true, None).1 {
                        acts.push(say(Act::NewCode));
                    }
                }
                Row::Off(off, del) => {
                    if link(ui, &pc, "sync-off", pos2(x0 + 12., top + 20.4), off, th.ink).clicked() {
                        acts.push(say(Act::Off));
                    }
                    if link(ui, &pc, "sync-delete", pos2(x0 + 22. + lbl(off, th.ink).width(&pc), top + 20.4), del, th.a).clicked() {
                        acts.push(say(Act::Delete));
                    }
                }
                Row::Show => {
                    if pill_ic(ui, &pc, &th, &mut self.icons, "sync-show", x0 + 12., top + 25.4, "Show the QR code") {
                        acts.push(say(Act::SwapOpen(None)));
                    }
                }
                Row::Cancel => {
                    if pill(ui, &pc, &th, "sync-cancel", x0 + 12., top + 24.4, "Cancel", true, None).1 {
                        acts.push(say(Act::SwapCancel));
                    }
                }
            }
            if ui::keys_came(&ctx, keys) {
                self.scroll += ui::into_view(Rect::from_min_max(pos2(x0, top), pos2(x0 + iw, y)), view);
            }
        }
        crate::settings::bar(ui, &p, &th, panel, content + 20., &mut self.scroll);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // fifty wrong codes at once from the Wi-Fi, then more one after another: two handled at a time, the rest closed at
    // once; five wrong codes tried in all — never a sixth, however many came together —, then it closes; nothing fell over
    #[test]
    fn a_flood_of_wrong_codes() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (stop, (tx, rx)) = (Arc::new(AtomicBool::new(false)), mpsc::channel());
        let still = stop.clone();
        std::thread::spawn(move || serve(l, Arc::new(vec![7; 32]), still, tx, egui::Context::default()));
        // (the screen's thread: each library opened — none, every code wrong — and refused, as swap_in refuses it)
        let screen = std::thread::spawn(move || {
            let mut n = 0;
            for m in rx {
                if let crate::Msg::Libsync(Msg::In(x, back)) = m {
                    assert!(x.is_none());
                    n += 1;
                    let _ = back.send(Err("wrong code"));
                }
            }
            n
        });
        let post = move || ask_local(port, "POST", "/nf-sync/swap", b"not a library sealed with this code", 10.).map(|r| r.0);
        let came: Vec<Option<u16>> = (0..50).map(|_| std::thread::spawn(post)).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect();
        let mut wrong = came.iter().filter(|c| **c == Some(403)).count();
        for _ in 0..500 {
            if stop.load(Relaxed) {
                break;
            }
            match post() {
                Some(403) => wrong += 1,
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(20)), // (both places still taken a moment)
            }
        }
        assert!(stop.load(Relaxed), "closed after five wrong codes");
        assert_eq!(wrong, 5, "five answered as wrong codes, no more (the fifty at once: {came:?})");
        assert_eq!(screen.join().unwrap(), 5, "five libraries came to be opened, no more");
    }

    // a sender that slow only holds its place till its minute's up (here a moment)
    #[test]
    fn a_slow_sender_runs_out_of_time() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        c.write_all(b"POST /nf-sync/swap HTTP/1.1\r\nContent-Length: 10\r\n\r\nabc").unwrap();
        let (mut s, _) = l.accept().unwrap();
        let t0 = Instant::now();
        assert!(request(&mut s, t0 + Duration::from_millis(300)).is_none());
        assert!(t0.elapsed() < Duration::from_secs(3), "{:?}", t0.elapsed());
    }
}
