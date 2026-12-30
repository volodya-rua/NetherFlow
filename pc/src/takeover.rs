// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The current app's library taken over (this app's own: the page has no such thing). NetherFlow as it's been on this
// computer — the page in the shell's own Chromium (its cef/Default), or in Electron's before that — keeps the library,
// history, follows, saved songs and settings in Chromium's storage: localStorage and IndexedDB, at the page's address
// (http://localhost:41739). When that's found here, the app asks, once (after "Before you press play"); Settings › Your
// other NetherFlow asks again any time. Only on yes is it read — from a copy, by hand
// (takeover/chromium.rs), the build used last of those there — and what means the same here taken in: liked songs,
// playlists (their songs in their order, their links), albums, what was played and searched lately, and the stats,
// through Sync's own adding (sync/merge.rs's swap_in: nothing here deleted, nothing twice); Autoplay's memory of what
// was heard; the uploads found for songs through netherflow.vids' own import; the artists, podcasts, books and concerts
// followed; saved songs whose files are there; the settings both apps have, where none is set here. Then what came over, and what couldn't, is said.
// Nothing there is ever written. This file is that part's own — its presses, what its thread says back, what it
// remembers, and the places the rest of the app calls (main.rs, screen.rs, settings.rs).
mod chromium;

use crate::artist::kept_key;
use crate::library::{track_from, track_json};
use crate::model::Track;
use crate::pages::{link, shadow};
use crate::people::draw::pill;
use crate::screen::Cx;
use crate::ui::{fade, lbl, txt, Fam};
use crate::{moods, settings, uploads, App};
use chromium::{Copy, Idb, BLOB};
use eframe::egui::{self, pos2, vec2, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The page's address in both builds (the shell's PORT, main.js's), as Chromium names what it keeps for it.
const ORIGIN: &str = "http://localhost:41739";
const IDB: &str = "http_localhost_41739";
/// The shell's folder (its identifier: tauri.conf.json), in the local app data; the Electron app's (its name — Lite's
/// is the same app), in the roaming one (the shell's handover.rs looks there too).
const SHELL: &str = "io.github.volodya-rua.netherflow.shell";
const ELECTRON: [&str; 2] = ["NetherFlow", "NetherFlow Lite"];
/// Asked by itself already: "no" (Not now), or when it was brought over (ms). Asked by itself once only.
const ASKED: &str = "netherflow.takeover";
/// Its Settings row (settings.rs, ROWS).
pub const ROW: &str = "Your other NetherFlow";

/// The settings both apps have, kept as words as the page keeps them: taken where none is set here (the theme, Extreme
/// lyrics' and Sing's voice level among them; Tactical's agent; the flash warning, once said) — and only
/// until it's been brought over once (Not now doesn't count): this app keeps some choices as nothing (Original loudness,
/// Best quality), so after that "none set here" may be one made here. Not
/// taken: the microphone's and voice control's (asked here again); Discord status and Liked songs offline (Off is kept
/// here as nothing: brought over, they'd be back On — friends seeing what plays, every liked song downloaded — so they're
/// asked here again too); the speakers (a device's name here, a browser's own id for it there); the terms and Count me
/// once (agreed to here); what's this device's own (its id, Sync's code, FlowStream's visitor); the backdrop's own steps
/// down (another way of drawing it); Glass's rows (the theme taken out at the user's word, 14 Dec); your pictures (not
/// brought over); and what only the page has. By style
/// comes with the equalizer (JSONS).
const WORDS: &[&str] = &[
    "agent", "align", "autohide", "autoplay", "bar", "beat", "bg", "bgbeat", "cursor", "customcolors", "edges", "edgesize", "edgestyle", "epspeed", "flashnote", "folders", "font", "hpstrength", "instant", "island", "islandglow", "jump", "kinemoji", "kinetic", "kinlook", "lanim", "loud", "loudsaid", "lsize", "mix", "mood", "picblur", "picdim", "picevery", "quality", "repeat", "rima", "rimb", "rimcolours", "rimglow", "rimmix", "rimmotion", "romanize", "setmode", "shuffle", "skin", "skinbg", "space", "synclists", "tgname", "theme", "uisize", "vedit", "view", "vis", "voice", "vol",
];
/// Room kept free on the drive the saved songs go to: the newest come while they fit, the rest are said.
const KEEP_FREE: u64 = 2 << 30;
/// And those this app keeps as JSON (the page as its text): taken where none is set here.
const JSONS: &[&str] = &["eq", "tools", "hp", "hpfav"];
/// And those that are a list of choices, one by one (eqsongs: a song's equalizer; libsort: a list's order; shares: the
/// short links made for lists, so one made there can be stopped here): those here win — and the page's come only while
/// there's room under the most this app keeps (most).
const CHOICES: &[&str] = &["eqsongs", "libsort", "shares"];

// the most this app keeps of a list of choices (eq.rs, people.rs, shows.rs): past it, its own next keeping drops some (by
// their names, not their age; eq.rs its oldest, the page's first) — so a takeover never takes it past them
fn most(k: &str) -> usize {
    match k {
        "netherflow.eqsongs" | "netherflow.shares" => 300,
        "netherflow.eppos" => 600,
        _ => usize::MAX,
    }
}

static AT: OnceLock<PathBuf> = OnceLock::new();

/// --current-app (the tests'): their stand-in for the folders the current app keeps its storage under — the local and
/// the roaming app data both — and no other.
pub fn flag(v: Option<String>) {
    if let Some(v) = v {
        let _ = AT.set(PathBuf::from(v));
    }
}

/// --current-app given: a test run, whatever else it's given (main.rs keeps nothing in the person's own store then).
pub fn given() -> bool {
    AT.get().is_some()
}

/// What a press of this part's does: Act::Takeover(..) in a screen's `acts`, done in takeover_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// The question (Settings' row; by itself at the start, once).
    Ask,
    /// Its answers: bring it over; not now.
    Yes,
    No,
    /// The box closed: what came said — or hidden while it's still coming (then said when it's done).
    Close,
}

/// What its thread says back: sent as crate::Msg::Takeover(..), taken in takeover_msg.
pub enum Msg {
    /// What was read — or why nothing could be.
    Read(Result<Got, String>),
}

/// What was read: where from; the current app's localStorage (its names and values); its library; its saved songs whose
/// files were there (copied out), the names of those whose files weren't, and of those there was no room for; what
/// couldn't be read at all; how many pictures of your own it has for the background (not brought over: said); and the
/// copy (its folder goes with it).
pub struct Got {
    from: PathBuf,
    ls: HashMap<String, String>,
    lib: Value,
    songs: Vec<Song>,
    lost: Vec<String>,
    nofit: Vec<String>,
    notes: Vec<String>,
    why: Vec<String>, // (what the reader said of what it couldn't read, as it said it: the log's)
    pics: usize,
    _copy: Copy,
}

/// A saved song: the song, its file (in the copy), its kind, its cover's file, its upload and length, when it was saved.
struct Song {
    t: Track,
    file: PathBuf,
    ext: &'static str,
    cover: Option<PathBuf>,
    vid: String,
    dur: f64,
    at: u64,
    old: bool, // (saved the old way, recorded in real time: it can be saved again, the better way)
}

#[derive(Clone)]
enum Show {
    Ask,
    Busy,
    Done(String, String),
}

/// What it remembers while the app runs: App.takeover.
#[derive(Default)]
pub struct State {
    // where the current app's storage is (none: no question, no row); the box; being brought over; what happened last
    // (the tests' log)
    found: Vec<PathBuf>,
    shown: Option<Show>,
    busy: bool,
    last: String,
}

// each build's Chromium profile that's there: the shell's (cef/Default), Electron's — only a test's stand-in (with
// --current-app), and none at all in any other test run
fn profiles(test: bool) -> Vec<PathBuf> {
    let (local, roaming) = match AT.get() {
        Some(d) => (Some(d.clone()), Some(d.clone())),
        None if test => return Vec::new(),
        None => roots(cfg!(windows), &|k| std::env::var_os(k).map(PathBuf::from)),
    };
    let shell = local.map(|l| l.join(SHELL).join("cef").join("Default"));
    let electron = roaming.into_iter().flat_map(|r| ELECTRON.map(|n| r.join(n)));
    shell.into_iter().chain(electron).filter(|d| d.join("Local Storage").is_dir() || d.join("IndexedDB").is_dir()).collect()
}

// the folders the current app keeps its storage under, by its system's own rule (an empty variable as none): on Windows
// the local app data (the shell's) and the roaming (Electron's); on Linux Electron's alone — its XDG_CONFIG_HOME, else
// ~/.config, as Electron's appData is there (1.6.5's library in ~/.config/NetherFlow; the shell was never on Linux)
fn roots(windows: bool, env: &dyn Fn(&str) -> Option<PathBuf>) -> (Option<PathBuf>, Option<PathBuf>) {
    let env = |k: &str| env(k).filter(|p| !p.as_os_str().is_empty());
    if windows {
        (env("LOCALAPPDATA"), env("APPDATA"))
    } else {
        (None, env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config"))))
    }
}

// when a profile last changed what it keeps (its LevelDB folders' newest file): the build used last is the one read
fn newest(d: &Path) -> std::time::SystemTime {
    [d.join("Local Storage").join("leveldb"), d.join("IndexedDB").join(format!("{IDB}.indexeddb.leveldb"))]
        .iter()
        .flat_map(|f| std::fs::read_dir(f).into_iter().flatten().flatten())
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .max()
        .unwrap_or(std::time::UNIX_EPOCH)
}

// (the current app's mark of a song saved its old way, recorded in real time: its record's method isn't 'file' — its savedInfo's old)
fn recorded(v: &Value) -> bool {
    v["method"].as_str() != Some("file")
}

// a saved song's file's kind, as this app names its files: by the type it was kept with, else by its first bytes
fn ext(mime: &str, f: &Path, ep: bool) -> Option<&'static str> {
    let by_type = match mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "audio/webm" | "video/webm" => "webm",
        "audio/mp4" | "audio/x-m4a" | "audio/m4a" => "m4a",
        "video/mp4" => if ep { "mp4" } else { "m4a" },
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/aac" | "audio/x-aac" => "aac",
        "audio/ogg" | "application/ogg" => "ogg",
        "audio/opus" => "opus",
        "audio/wav" | "audio/x-wav" | "audio/wave" => "wav",
        "audio/flac" | "audio/x-flac" => "flac",
        _ => "",
    };
    if !by_type.is_empty() {
        return Some(by_type);
    }
    let mut h = [0u8; 12];
    let n = std::fs::File::open(f).and_then(|mut x| std::io::Read::read(&mut x, &mut h)).ok()?;
    let h = &h[..n];
    Some(if h.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        "webm"
    } else if h.get(4..8) == Some(b"ftyp") {
        "m4a"
    } else if h.starts_with(b"ID3") || h.first() == Some(&0xff) {
        "mp3"
    } else if h.starts_with(b"OggS") {
        "ogg"
    } else {
        return None;
    })
}

// Why a part couldn't be read, as a person says it: the reader's own few words as they are; a system's or the
// storage's own ("os error 32", "no CURRENT") as that it couldn't be opened — those in the log only (takeover why).
fn plain(e: &str) -> &str {
    match e {
        "not there" | "missing" | "it isn't there any more" | "it kept changing as it was read" | "it's in use: close the other NetherFlow and try again" => e,
        _ => "it couldn't be opened",
    }
}

// The current app's storage, read (on a thread of its own: a library of saved songs is a lot to copy).
fn read(dirs: Vec<PathBuf>, base: &Path) -> Result<Got, String> {
    let from = dirs.into_iter().max_by_key(|d| newest(d)).ok_or("it isn't there any more")?;
    let copy = Copy::new(base).map_err(|e| e.to_string())?;
    let (mut notes, mut why) = (Vec::new(), Vec::new());
    let ls = match chromium::read_copied(&from.join("Local Storage").join("leveldb"), &copy, "ls") {
        Ok(kv) => chromium::local_storage(&kv, ORIGIN),
        Err(e) => {
            notes.push(format!("its settings, history and follows couldn't be read ({})", plain(&e)));
            why.push(e);
            HashMap::new()
        }
    };
    let idb_dir = from.join("IndexedDB");
    let blobs = idb_dir.join(format!("{IDB}.indexeddb.blob"));
    let idb = chromium::read_copied(&idb_dir.join(format!("{IDB}.indexeddb.leveldb")), &copy, "idb").map(Idb);
    // a record's file, copied out of its storage (None: it isn't there)
    let file = |db: u64, b: &chromium::Blob| -> Option<PathBuf> {
        let to = copy.dir().join(format!("blob-{db}-{}", b.n));
        chromium::copy_file(&chromium::blob_path(&blobs, db, b.n), &to).ok().map(|_| to)
    };
    let bytes = |db: u64, r: &chromium::Record, i: usize| r.blobs.get(i).and_then(|b| file(db, b)).and_then(|p| std::fs::read(p).ok());
    // the library: where the page keeps it (IndexedDB), else its copy in localStorage (while it fit there)
    let lib = idb.as_ref().ok().and_then(|i| {
        let db = i.db("netherflow-library")?;
        let rec = i.records(db, i.store(db, "kv")?).into_iter().find(|r| r.key == "netherflow.library")?;
        let v = chromium::value(&rec.bits, &|k| bytes(db, &rec, k)).ok()?;
        serde_json::from_str::<Value>(v.as_str()?).ok().filter(Value::is_object)
    });
    let lib = lib.or_else(|| ls.get("netherflow.library").and_then(|s| serde_json::from_str::<Value>(s).ok()).filter(Value::is_object)).unwrap_or_else(|| {
        notes.push("its library couldn't be read".into());
        Value::Null
    });
    // saved songs: only those whose files are there — the newest first, while they fit on the drive they're going to
    // (KEEP_FREE kept free there: a full drive stops this app's own saving, and the current app's, if it's open)
    let (mut songs, mut lost, mut nofit) = (Vec::new(), Vec::new(), Vec::new());
    match &idb {
        Err(e) => {
            notes.push(format!("its saved songs couldn't be read ({})", plain(e)));
            why.push(e.clone());
        }
        Ok(i) => {
            if let Some((db, os)) = i.db("netherflow").and_then(|db| Some((db, i.store(db, "offline")?))) {
                let size = |b: &chromium::Blob| std::fs::metadata(chromium::blob_path(&blobs, db, b.n)).map_or(0, |m| m.len()); // (no file: nothing to copy — said below)
                let mut all: Vec<(chromium::Record, Value, u64)> = i
                    .records(db, os)
                    .into_iter()
                    .map(|rec| {
                        let v = chromium::value(&rec.bits, &|k| bytes(db, &rec, k)).unwrap_or_default();
                        let need = ["audio", "cover"].iter().filter_map(|k| v[*k][BLOB].as_u64().and_then(|n| rec.blobs.get(n as usize))).map(size).sum();
                        (rec, v, need)
                    })
                    .collect();
                all.sort_by(|a, b| b.1["savedAt"].as_f64().unwrap_or(0.).total_cmp(&a.1["savedAt"].as_f64().unwrap_or(0.)));
                let mut room = chromium::free_bytes(copy.dir()).map_or(u64::MAX, |f| f.saturating_sub(KEEP_FREE));
                for (rec, v, need) in all {
                    let Some(t) = track_from(&v["track"]) else {
                        lost.push("one that didn't read".into());
                        continue;
                    };
                    if need > room {
                        nofit.push(t.title);
                        continue;
                    }
                    room -= need;
                    let kept = |k: &str| v[k][BLOB].as_u64().and_then(|n| rec.blobs.get(n as usize)).and_then(|b| Some((file(db, b)?, b.mime.clone())));
                    let Some((f, mime)) = kept("audio") else {
                        lost.push(t.title);
                        continue;
                    };
                    let mime = if mime.is_empty() { v["mime"].as_str().unwrap_or("").to_string() } else { mime };
                    match ext(&mime, &f, !t.ep.is_empty()) {
                        Some(x) => songs.push(Song { ext: x, file: f, cover: kept("cover").map(|c| c.0), vid: v["ytId"].as_str().unwrap_or("").into(), dur: v["dur"].as_f64().unwrap_or(t.dur), at: v["savedAt"].as_f64().unwrap_or(0.) as u64, old: recorded(&v), t }),
                        None => lost.push(t.title),
                    }
                }
            }
        }
    }
    let pics = idb.as_ref().ok().and_then(|i| {
        let db = i.db("netherflow-pictures")?;
        Some(i.records(db, i.store(db, "pics")?).len())
    });
    Ok(Got { from, ls, lib, songs, lost, nofit, notes, why, pics: pics.unwrap_or(0), _copy: copy })
}

// "a, b and c"
fn and(l: &[String]) -> String {
    match l {
        [] => String::new(),
        [a] => a.clone(),
        [a @ .., b] => format!("{} and {b}", a.join(", ")),
    }
}

// a list kept here and the page's made one: here's first, then the page's not here yet (by `id`) — and how many came
fn merged(mine: &Value, theirs: &Value, id: &str) -> (Value, usize) {
    let text = |v: &Value| v.as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_else(|| v.clone()); // (kept as text: read as that too)
    let mut a = text(mine).as_array().cloned().unwrap_or_default();
    let had: HashSet<String> = a.iter().map(|x| x[id].to_string()).collect();
    let more: Vec<Value> = text(theirs).as_array().into_iter().flatten().filter(|x| !x[id].is_null() && !had.contains(&x[id].to_string())).cloned().collect();
    let n = more.len();
    a.extend(more);
    (Value::Array(a), n)
}

// a list of choices kept here and the page's: those here win, the page's come while there's room under the most
// ponytail: past the most, which of the page's come is by their names (the store keeps no order); its newest first if
// that matters
fn choices(m: &mut Map<String, Value>, theirs: Map<String, Value>, most: usize) {
    for (a, b) in theirs {
        if m.len() >= most {
            break;
        }
        m.entry(a).or_insert(b);
    }
}

impl App {
    /// Once, as the app starts: is the current app's storage here — and if it's never been asked, the question (a library
    /// here already, from trying this app, too: it's asked once, whatever's here).
    pub fn takeover_start(&mut self) {
        let test = self.o.offscreen || self.o.demo || self.o.profile.is_some();
        chromium::sweep(&self.takeover_base()); // (a copy left by an app closed half-way through bringing it over)
        self.takeover.found = profiles(test);
        if !self.takeover.found.is_empty() && self.store.get(ASKED).is_empty() {
            self.takeover.shown = Some(Show::Ask);
            self.takeover.last = "asked by itself".into();
        }
    }

    // where its copies are made: beside the saved songs, on their drive (takeover/chromium.rs, Copy)
    fn takeover_base(&self) -> PathBuf {
        self.saved.dir.with_file_name("takeover-copy")
    }

    /// Settings shows its row only while the current app's storage is here.
    pub fn takeover_found(&self) -> bool {
        !self.takeover.found.is_empty()
    }

    pub fn takeover_act(&mut self, _ctx: &egui::Context, a: Act) {
        let asking = matches!(self.takeover.shown, Some(Show::Ask));
        match a {
            Act::Ask if !self.takeover.busy && !self.takeover.found.is_empty() => {
                self.panel = None; // (Settings gives way to it)
                self.takeover.shown = Some(Show::Ask);
                self.takeover.last = "asked".into();
            }
            Act::Yes if asking => {
                (self.takeover.busy, self.takeover.shown) = (true, Some(Show::Busy));
                self.takeover.last = "bringing it over".into();
                let (dirs, base, tx, ctx) = (self.takeover.found.clone(), self.takeover_base(), self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let r = read(dirs, &base);
                    if tx.send(crate::Msg::Takeover(Msg::Read(r))).is_ok() {
                        ctx.request_repaint();
                    }
                });
            }
            Act::No if asking => {
                self.takeover.shown = None;
                self.takeover.last = "not now".into();
                if self.store.get(ASKED).is_empty() {
                    self.store.set(ASKED, "no");
                }
            }
            Act::Close if !asking => self.takeover.shown = None,
            _ => {}
        }
    }

    pub fn takeover_msg(&mut self, m: Msg) {
        let Msg::Read(r) = m;
        self.takeover.busy = false;
        let (head, words) = match r {
            Ok(g) => {
                let ctx = self.ctx.clone();
                self.takeover_apply(&ctx, g)
            }
            Err(e) => {
                self.note(format!("takeover why {e}"));
                ("It couldn't be brought over".to_string(), format!("Your other NetherFlow couldn't be read: {}. Nothing changed.", plain(&e)))
            }
        };
        self.takeover.last = format!("{head}: {words}");
        match self.takeover.shown {
            Some(_) => self.takeover.shown = Some(Show::Done(head, words)),
            None => self.say(words), // (hidden while it came: said)
        }
    }

    // What was read, taken in; the box's headline and words back.
    fn takeover_apply(&mut self, ctx: &egui::Context, g: Got) -> (String, String) {
        let ls = &g.ls;
        let parse = |k: &str| ls.get(k).and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or(Value::Null);
        // the history's searches and the lists songs were picked from (its songs come with the rest, below)
        let hist = parse("netherflow.history");
        let terms0 = self.lib.terms.len();
        for s in hist["terms"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if self.lib.terms.len() < 8 && !self.lib.terms.iter().any(|x| x.to_lowercase() == s.to_lowercase()) {
                self.lib.terms.push(s.to_string());
            }
        }
        for r in hist["lists"].as_array().into_iter().flatten().filter(|r| r.is_object()) {
            if self.lib.lists.len() < 10 && !self.lib.lists.iter().any(|x| kept_key(x) == kept_key(r)) {
                self.lib.lists.push(r.clone());
            }
        }
        let terms = self.lib.terms.len() - terms0;
        // liked songs, playlists, albums, the songs played lately and the stats (under the current app's own id, as a
        // device synced with: never counted twice), as Sync adds another device's
        let st = parse("netherflow.stats");
        let x = json!({ "liked": g.lib["liked"], "playlists": g.lib["playlists"], "albums": g.lib["albums"], "hist": hist["tracks"], "stats": { "dev": ls.get("netherflow.device"), "mine": st["mine"], "others": st["others"] } });
        let (albums0, recent0, stats0) = (self.lib.albums.len(), self.lib.recent.len(), self.store.json("netherflow.stats").clone());
        let me = self.sync_device();
        let (liked, lists) = self.swap_take(&x, &me);
        let (albums, recent, stats) = (self.lib.albums.len() - albums0, self.lib.recent.len().saturating_sub(recent0), *self.store.json("netherflow.stats") != stats0);
        // a playlist's link (where it was imported from, or a shared one's) — and an imported one's own record, so it's
        // kept in sync from there as the page kept it
        let mut recs = Map::new();
        for p in g.lib["playlists"].as_array().into_iter().flatten() {
            let (Some(id), Some(src)) = (p["id"].as_str(), p["src"].as_str().filter(|s| !s.is_empty())) else { continue };
            if let Some(q) = self.lib.playlists.iter_mut().find(|q| q.id == id && q.src.is_empty()) {
                q.src = src.to_string();
            }
            if p["collab"].as_str().is_none_or(str::is_empty) && crate::people::share::after_hash(src).is_none() {
                let mut r = json!({ "src": src });
                for k in ["seen", "synced", "rest", "left"].into_iter().filter(|k| !p[*k].is_null()) {
                    r[k] = p[k].clone();
                }
                recs.insert(id.to_string(), r);
            }
        }
        self.bridge_take(recs);
        self.keep_lib();
        // a playlist edited together there: edited together here too, not a copy of its own — what the page keeps with
        // it (its code, each song's adds and removals, its name's) kept with it here, where collab.rs reads it, and its
        // connection made now (one joined here already, under another id: that one's left as it is — its copy came over
        // as a playlist of its own)
        let mut kept = std::sync::Arc::unwrap_or_clone(self.store.shared("netherflow.library")); // (made from its words: not copied again)
        let mut joined = 0;
        let codes = self.collab_codes();
        for p in g.lib["playlists"].as_array().into_iter().flatten().filter(|p| p["collab"].as_str().is_some_and(|c| !c.is_empty() && !codes.values().any(|x| x == c))) {
            if let Some(q) = kept["playlists"].as_array_mut().into_iter().flatten().find(|q| q["id"] == p["id"] && q["collab"].is_null()) {
                for k in ["collab", "ops", "nameAt", "nameSeen"] {
                    q[k] = p[k].clone();
                }
                joined += 1;
            }
        }
        if joined > 0 {
            self.store.set("netherflow.library", kept);
            self.collab_start();
        }
        // the artists, podcasts, books and concerts followed, and where each episode was left
        let mut follows = [0; 4];
        for (n, (k, id)) in follows.iter_mut().zip([("follows", "id"), ("pods", "feed"), ("books", "id"), ("lives", "id")]) {
            let k = format!("netherflow.{k}");
            let (v, more) = merged(self.store.json(&k), &parse(&k), id);
            if more > 0 {
                self.store.set(&k, v);
            }
            *n = more;
        }
        // the settings both apps have, where none is set here — till it's been brought over once (WORDS)
        let first = matches!(self.store.get(ASKED), "" | "no");
        let mut set = 0;
        for k in WORDS.iter().filter(|_| first) {
            let k = format!("netherflow.{k}");
            if let Some(v) = ls.get(&k).filter(|v| !v.is_empty() && self.store.json(&k).is_null()) {
                if k == "netherflow.vol" && !v.parse::<f32>().is_ok_and(|x| x > 0.) {
                    continue; // (a volume of nothing isn't taken: this app would start silent — its own stays)
                }
                self.store.set(&k, v.as_str());
                set += 1;
            }
        }
        for k in JSONS {
            let k = format!("netherflow.{k}");
            let v = parse(&k);
            if !v.is_null() && self.store.json(&k).is_null() {
                self.store.set(&k, v);
                set += 1;
                if k == "netherflow.eq" {
                    // (its By style with it: this app sets its own at every start, so it'd never come by itself)
                    if let Some(a) = ls.get("netherflow.eqauto").filter(|a| *a == "On" || *a == "Off") {
                        self.store.set("netherflow.eqauto", a.as_str());
                    }
                }
            }
        }
        // the lyrics timed by listening, each song's (netherflow.lt.<the song>, its lines' starts: lyrics/listen.rs), where
        // that song's aren't here
        for k in ls.keys().filter(|k| k.starts_with("netherflow.lt.")) {
            let v = parse(k);
            if v.is_array() && self.store.json(k).is_null() {
                self.store.set(k, v);
            }
        }
        for k in CHOICES.iter().chain(&["eppos"]) {
            let k = format!("netherflow.{k}");
            let Value::Object(theirs) = parse(&k) else { continue };
            let mut m = self.store.json(&k).as_object().cloned().unwrap_or_default();
            let n = m.len();
            choices(&mut m, theirs, most(&k));
            if m.len() > n {
                self.store.set(&k, Value::Object(m));
                set += usize::from(k != "netherflow.eppos" && k != "netherflow.shares");
            }
        }
        // Autoplay's memory (the songs heard lately, the artists played more): here's first, then the page's
        let theirs = parse("netherflow.autoplay.mem");
        if theirs.is_object() {
            let v = self.store.json("netherflow.autoplay.mem");
            let mut m = v.as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or_else(|| v.clone());
            if !m.is_object() {
                m = json!({});
            }
            let mut heard = m["heard"].as_array().cloned().unwrap_or_default();
            let more: Vec<Value> = theirs["heard"].as_array().into_iter().flatten().filter(|x| !heard.contains(x)).cloned().collect();
            heard.extend(more);
            heard.truncate(200);
            let mut taste = m["taste"].as_object().cloned().unwrap_or_default();
            for (k, x) in theirs["taste"].as_object().into_iter().flatten() {
                taste.entry(k.clone()).or_insert_with(|| x.clone());
            }
            (m["heard"], m["taste"]) = (Value::Array(heard), Value::Object(taste));
            self.store.set("netherflow.autoplay.mem", m);
        }
        // the uploads found for songs (a replay starts at once): those found here kept with them, the newest 3,000
        if let Some(theirs) = parse("netherflow.vids").as_array() {
            if let Some(v) = uploads::kept_changed() {
                self.store.set("netherflow.vids", v);
            }
            let mine = self.store.json("netherflow.vids").as_array().cloned().unwrap_or_default();
            let id = |x: &Value| x[0].as_str().map_or_else(|| x[0].to_string(), str::to_string);
            let have: HashSet<String> = mine.iter().map(id).collect();
            let mut all: Vec<Value> = theirs.iter().filter(|x| !have.contains(&id(x))).cloned().collect();
            all.extend(mine);
            all.drain(..all.len().saturating_sub(3000));
            let all = Value::Array(all);
            uploads::kept_load(&all);
            self.store.set("netherflow.vids", all);
        }
        // saved songs: moved here out of the copy, kept as if saved here
        let (mut saved, lost, mut failed) = (0, g.lost, Vec::new());
        for s in g.songs {
            if self.saved_here(&s.t) {
                continue; // (saved here already)
            }
            let title = s.t.title.clone();
            if self.saved_take(s.t, &s.file, s.ext, s.cover.as_deref(), s.vid, s.dur, s.at, s.old) {
                saved += 1;
            } else {
                failed.push(title);
            }
        }
        // downloads still to come there (the page's DL_PENDING): they carry on here, with their lyrics or without as asked
        let pending: Vec<(Track, bool)> = parse("netherflow.dlpending").as_array().into_iter().flatten().filter_map(|j| Some((track_from(&j["t"])?, j["withLyrics"] == true))).collect();
        let dl = self.saved_queue(pending, false).len();
        // the last song and its list, and where it was picked from (the page's LAST and LASTQ) — with its shuffle's go
        // round (SHUF): Play carries on there, where nothing's kept here yet
        if self.store.json("netherflow.last").is_null() {
            if let Some((v, r)) = self.takeover_last(&parse("netherflow.last"), &parse("netherflow.lastq"), &parse("netherflow.shufround"), &g.lib) {
                self.store.set("netherflow.last", v);
                self.store.set("netherflow.shufround", r);
            }
        }
        self.takeover_settings(ctx);
        // (when it was brought over — kept only once the library came: if it couldn't be read, asked again)
        let lib = !g.lib.is_null();
        if lib {
            self.store.set(ASKED, crate::epoch_ms().to_string());
        }
        self.note(format!("takeover done | liked {liked} | lists {lists} | albums {albums} | recent {recent} | terms {terms} | artists {} | pods {} | books {} | lives {} | saved {saved} | lost {} | settings {set} | notes {} | from {} | failed {} | nofit {} | dl {dl} | stats {stats} | joined {joined} | pics {}", follows[0], follows[1], follows[2], follows[3], lost.len(), g.notes.len(), g.from.display(), failed.len(), g.nofit.len(), g.pics));
        // said: what came, what couldn't
        let n = |k: usize, one: &str, many: &str| (k > 0).then(|| format!("{k} {}", if k == 1 { one } else { many }));
        let came: Vec<String> = [
            n(liked, "liked song", "liked songs"),
            n(lists, "playlist", "playlists"),
            n(albums, "album", "albums"),
            n(recent, "song played lately", "songs played lately"),
            stats.then(|| "your stats".to_string()),
            n(terms, "search", "searches"),
            n(follows[0], "artist followed", "artists followed"),
            n(follows[1], "podcast", "podcasts"),
            n(follows[2], "audiobook", "audiobooks"),
            n(follows[3], "concert", "concerts"),
            n(saved, "saved song", "saved songs"),
            n(dl, "song still to save", "songs still to save"),
            n(set, "setting", "settings"),
        ]
        .into_iter()
        .flatten()
        .collect();
        // what couldn't come, each as it was: no file there, not kept here, no room for it, not read at all
        let some = |l: &[String]| and(&l.iter().take(3).cloned().chain((l.len() > 3).then(|| format!("{} more", l.len() - 3))).collect::<Vec<_>>());
        let songs = |k: usize| n(k, "saved song", "saved songs").unwrap_or_default();
        let mut more = String::new();
        if !lost.is_empty() {
            more += &format!(" {} couldn't come: {} ({}).", songs(lost.len()), if lost.len() == 1 { "its file wasn't found" } else { "their files weren't found" }, some(&lost));
        }
        if !failed.is_empty() {
            more += &format!(" {} couldn't be copied here ({}).", songs(failed.len()), some(&failed));
        }
        if !g.nofit.is_empty() {
            more += &format!(" {} didn't fit: the disk is nearly full ({}).", songs(g.nofit.len()), some(&g.nofit));
        }
        if g.pics > 0 {
            more += &format!(" Your background {} didn't come over: add {} in the mood menu.", if g.pics == 1 { "picture" } else { "pictures" }, if g.pics == 1 { "it" } else { "them" });
        }
        for e in &g.why {
            self.note(format!("takeover why {e}"));
        }
        for e in &g.notes {
            more += &format!(" {}{}.", e[..1].to_uppercase(), &e[1..]);
        }
        // the speakers picked there: kept as its browser's own code for them, which names no speaker here (the page
        // never kept their name) — so Default here, and said, till they're picked here
        if ls.get("netherflow.sink").is_some_and(|s| !s.is_empty()) && self.store.get("netherflow.sink").is_empty() {
            more += " Pick your speakers again in Equalizer › Play on.";
        }
        let words = match (came.is_empty(), more.is_empty()) {
            (true, true) => "Everything NetherFlow had on this computer is here already.".to_string(),
            (true, false) => more.trim_start().to_string(),
            (false, _) => format!("From your other NetherFlow: {}.{more}", and(&came)),
        };
        // the headline: never that it's all here when its library couldn't be read
        (if !lib { "It couldn't all be brought over" } else if came.is_empty() { "Nothing new to bring over" } else { "Your library is here" }.to_string(), words)
    }

    // The page's last song and its list (LAST: { t, at }; LASTQ: { p, ids — or l, spans, extra —, f }) as this app keeps
    // them (newest.rs): its songs found among those brought over; a list without the song in it, the song alone, as the
    // page has it. And its shuffle's go round (SHUF: { key, heard, order }), where it's that list's (the page's queueBack),
    // as model.rs keeps one: under the list's first song (the page's, a playlist's under its id), its songs' ids as words
    // (the page's catalogue songs' are numbers) — else none. None: no last song there.
    fn takeover_last(&self, last: &Value, q: &Value, r: &Value, lib: &Value) -> Option<(Value, Value)> {
        let t = track_from(&last["t"])?;
        let id = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
        let src = match q["l"].as_str() {
            Some("p") => lib["playlists"].as_array().into_iter().flatten().find(|p| p["id"] == q["p"]).and_then(|p| p["tracks"].as_array()),
            Some("liked") => lib["liked"].as_array(),
            _ => None,
        };
        let ids: Vec<String> = match (q["ids"].as_array(), src) {
            (Some(ids), _) => ids.iter().map(id).collect(),
            // (a long one, as stretches of that list, then the songs that weren't in it)
            (None, Some(src)) => {
                let one = |s: &Value| Some((s[0].as_u64()? as usize, s[1].as_u64()? as usize));
                let spans = q["spans"].as_array().into_iter().flatten().filter_map(one).flat_map(|(a, b)| src.get(a..=b.min(src.len().saturating_sub(1))).unwrap_or_default());
                spans.map(|s| id(&s["trackId"])).chain(q["extra"].as_array().into_iter().flatten().map(id)).collect()
            }
            _ => Vec::new(),
        };
        let saved = self.saved_list();
        let mut have: HashMap<&str, &Track> = self.lib.liked.iter().chain(self.lib.playlists.iter().flat_map(|p| &p.tracks)).chain(&self.lib.recent).chain(&saved).map(|x| (x.id.as_str(), x)).collect();
        have.entry(t.id.as_str()).or_insert(&t); // (as brought over first: a saved one's file with it)
        let list: Vec<&Track> = ids.iter().filter_map(|i| have.get(i.as_str()).copied()).collect();
        let found = list.iter().any(|x| x.id == t.id);
        let list = if found { list } else { vec![&t] };
        let p = q["p"].as_str().filter(|p| !p.is_empty() && lib["playlists"].as_array().into_iter().flatten().any(|x| x["id"] == *p));
        let key = p.map_or_else(|| ids.first().cloned().unwrap_or_default(), |p| format!("p:{p}"));
        let words = |v: &Value| v.as_array().into_iter().flatten().map(id).collect::<Vec<_>>();
        let round = if found && r["key"].as_str() == Some(key.as_str()) { json!({ "key": list[0].id, "heard": words(&r["heard"]), "order": words(&r["order"]) }) } else { Value::Null };
        let f = &q["f"];
        let v = match f["keep"]["k"].as_str() {
            Some(k @ ("liked" | "saved")) => k.to_string(),
            Some("playlist") if self.lib.playlist(f["keep"]["id"].as_str().unwrap_or("")).is_none() => String::new(), // (deleted since: no "from")
            Some("playlist" | "artist" | "album") => kept_key(&f["keep"]),
            _ if f["q"].as_str().is_some_and(|s| !s.is_empty()) => "search".into(),
            _ => String::new(),
        };
        let f = match v.as_str() {
            "" => Value::Null,
            "search" => json!({ "v": v, "q": f["q"] }),
            _ => json!({ "v": v }),
        };
        Some((json!({ "id": t.id, "at": last["at"].as_f64().unwrap_or(0.), "f": f, "q": list.into_iter().map(track_json).collect::<Vec<_>>() }), round))
    }

    // what's read once as the app starts, read again: the settings just taken in, in force now
    fn takeover_settings(&mut self, ctx: &egui::Context) {
        ctx.set_zoom_factor(settings::zoom(self.ui_size()));
        self.folders = self.store.get("netherflow.folders") == "On";
        self.mood = moods::kept(self.store.get("netherflow.mood"));
        if let Ok(v) = self.store.get("netherflow.vol").parse::<f32>() {
            self.vol = v.clamp(0., 3.);
            self.apply_volume();
        }
        self.pl.repeat = crate::model::Repeat::from(self.store.get("netherflow.repeat"));
        let shuffle = self.store.get("netherflow.shuffle") == "On";
        if shuffle != self.pl.shuffle {
            self.radio_shuffle(shuffle);
        }
        crate::fonts::pick(self.store.get("netherflow.font"));
        self.sorts = self.store.json("netherflow.libsort").as_object().cloned().unwrap_or_default();
        self.roman_start();
        self.radio_start();
        self.eq_start();
        self.island_start();
        self.ovl_start();
        self.themes_start(); // (or one of the six themes: themes.rs)
        self.ahead_start(); // (Instant start: ahead.rs)
        if !self.store.get("netherflow.tgname").is_empty() {
            self.people_start(); // (the name Listen together shows: people.rs — none taken, the one made at the start stays)
        }
        self.drawn[0][0] = -1.; // (a still backdrop drawn afresh: its theme, background or mood may be another now)
    }

    /// Its Settings row (settings.rs, ROWS): one button, Bring over.
    pub fn takeover_row(&self, label: &str) -> Option<String> {
        (label == ROW).then(String::new)
    }

    /// Its row pressed: the question.
    pub fn takeover_set(&mut self, ctx: &egui::Context, label: &str, _v: &str) -> bool {
        if label != ROW {
            return false;
        }
        self.takeover_act(ctx, Act::Ask);
        true
    }

    /// The tests' --do names of this part's: takeover:ask|yes|no|close.
    pub fn takeover_named(&self, name: &str, arg: &str) -> Option<Act> {
        if name != "takeover" {
            return None;
        }
        Some(match arg {
            "ask" => Act::Ask,
            "yes" => Act::Yes,
            "no" => Act::No,
            "close" => Act::Close,
            _ => return None,
        })
    }

    /// Its line in the tests' log, written after each --do step.
    pub fn takeover_log(&self) -> Vec<String> {
        let s = &self.takeover;
        if s.found.is_empty() && s.last.is_empty() {
            return Vec::new();
        }
        let box_ = match &s.shown {
            None => "-",
            Some(Show::Ask) => "asking",
            Some(Show::Busy) => "busy",
            Some(Show::Done(..)) => "said",
        };
        vec![format!("   takeover {box_} | found {} | busy {} | {}", s.found.len(), s.busy, if s.last.is_empty() { "-" } else { &s.last })]
    }

    /// The box (over everything, once "Before you press play" is agreed to): the question, then while it comes, then
    /// what came. It fades in, .4 s; Esc is Not now (or closes it); nothing under it takes a press or a key.
    pub fn takeover_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let Some(show) = self.takeover.shown.clone() else { return };
        if !self.about_agreed() || self.insta_due() || self.news_due() {
            return; // (one at a time: about.rs)
        }
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        let p = c.p.clone(); // (it comes in as one layer: smooth.rs)
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if esc {
            acts.push(crate::Act::Takeover(if matches!(show, Show::Ask) { Act::No } else { Act::Close }));
        }
        // (the page's modal dialog: the keys go in with it, its first button first; nothing behind takes them or a Tab)
        let ui = &mut self.kbd_modal(ui, "takeover");
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("takeover-behind"), Sense::CLICK | Sense::DRAG);
        const ASK: &str = "Your likes, playlists and settings from your other NetherFlow, added here. Nothing there changes.";
        const BUSY: &str = "Saved songs take longer: their files come too.";
        let (head, words, buttons): (&str, &str, Vec<(&str, Act, bool)>) = match &show {
            Show::Ask => ("Bring your library over?", ASK, vec![("Not now", Act::No, true), ("Bring it over", Act::Yes, false)]),
            Show::Busy => ("Bringing it over…", BUSY, vec![("Hide", Act::Close, true)]),
            Show::Done(head, words) => (head.as_str(), words.as_str(), vec![("Done", Act::Close, false)]),
        };
        // the box: 560 wide at most, in the middle; its kicker, its headline, its words, its buttons at the right
        let bw = (w - 32.).min(560.);
        let iw = bw - 56.;
        let hg = txt(head, 30., Fam::SerifI, th.ink).lh(34.).wrap(iw).galley(&p);
        let wg = txt(words, 14., Fam::Mono, th.ink(0.76)).lh(23.8).wrap(iw).galley(&p);
        let inner = 16.8 + 10. + hg.size().y + 14. + wg.size().y + 22. + 38.8;
        let r = Rect::from_min_size(pos2((w - bw) * 0.5, ((h - inner - 56.) * 0.5).max(14.)), vec2(bw, inner + 56.));
        if !crate::themes::look::frost(c, &p, r, 22., 1.) {
            shadow(&p, r, 22., 40., 120., 0.7);
            p.rect_filled(r, 22., th.bg);
            p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        let (x0, mut y) = (r.left() + 28., r.top() + 28.);
        let kick = lbl("Your library", th.a);
        kick.paint(&p, pos2(x0, y + 8.4), egui::Align2::LEFT_CENTER);
        y += 16.8 + 10.;
        p.galley(pos2(x0, y), hg.clone(), th.ink);
        y += hg.size().y + 14.;
        p.galley(pos2(x0, y), wg.clone(), th.ink(0.76));
        y += wg.size().y + 22.;
        let cy = y + 19.4;
        let mut right = r.right() - 28.;
        let mut xs: Vec<f32> = buttons.iter().rev().map(|(words, _, quiet)| {
            right -= if *quiet { lbl(words, th.ink).width(&p) } else { lbl(words, th.bg).w(500.).css_width(&p) + 40. };
            let x = right;
            right -= 24.;
            x
        }).collect();
        xs.reverse();
        // (made left to right, as Tab goes through them: Not now first)
        for ((words, a, quiet), x) in buttons.iter().zip(xs) {
            let id = format!("takeover-{words}");
            let pressed = if *quiet { link(ui, &p, &id, pos2(x, cy), words, th.ink).clicked() } else { pill(ui, &p, &th, &id, x, cy, words, false, None).1 };
            if pressed {
                acts.push(crate::Act::Takeover(a.clone()));
            }
        }
        // (what's left of the keys is no one's behind it)
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_the_current_app_keeps_it_on_each_system() {
        let with = |vars: &[(&str, &str)]| {
            let m: HashMap<String, PathBuf> = vars.iter().map(|(k, v)| (k.to_string(), PathBuf::from(v))).collect();
            move |k: &str| m.get(k).cloned()
        };
        let (l, r) = (PathBuf::from(r"C:\U\AppData\Local"), PathBuf::from(r"C:\U\AppData\Roaming"));
        let win = with(&[("LOCALAPPDATA", r"C:\U\AppData\Local"), ("APPDATA", r"C:\U\AppData\Roaming"), ("HOME", "/home/u")]);
        assert_eq!(roots(true, &win), (Some(l), Some(r)));
        // Linux: Electron's own rule — its XDG_CONFIG_HOME, else ~/.config (an empty one as none); never the shell's
        assert_eq!(roots(false, &with(&[("HOME", "/home/u")])), (None, Some(PathBuf::from("/home/u/.config"))));
        assert_eq!(roots(false, &with(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "")])), (None, Some(PathBuf::from("/home/u/.config"))));
        assert_eq!(roots(false, &with(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "/home/u/cfg")])), (None, Some(PathBuf::from("/home/u/cfg"))));
        assert_eq!(roots(false, &with(&[])), (None, None));
        assert_eq!(roots(true, &with(&[("HOME", "/home/u")])), (None, None), "Windows: never a home's .config");
    }

    #[test]
    fn a_song_saved_the_old_way_keeps_its_mark() {
        assert!(!recorded(&serde_json::json!({ "method": "file" })));
        assert!(recorded(&serde_json::json!({ "method": "rec" })) && recorded(&serde_json::json!({})));
    }

    #[test]
    fn the_choices_brought_over_stop_at_the_most_kept_here() {
        let some = |p: &str, n: usize| (0..n).map(|i| (format!("{p}{i:03}"), json!(i))).collect::<Map<String, Value>>();
        assert_eq!([most("netherflow.eqsongs"), most("netherflow.shares"), most("netherflow.eppos"), most("netherflow.libsort")], [300, 300, 600, usize::MAX]);
        let mut m = some("here", 2);
        m.insert("page000".into(), json!("mine"));
        choices(&mut m, some("page", 700), 300);
        assert_eq!((m.len(), &m["page000"], &m["here001"]), (300, &json!("mine"), &json!(1)), "here's kept, the page's to the most");
        let mut full = some("here", 300);
        choices(&mut full, some("page", 5), 300);
        assert!(full.len() == 300 && !full.contains_key("page000"), "none past it");
    }
}
