// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Songs saved on this device, played with no internet (the page's "Save for offline" and its Downloads). A song's own
// audio is fetched whole from its upload's stream, just as it's served and as the app plays it — the best there is, a
// megabyte at a time — and written beside the store, in the profile's folder: saved/<the song's id>.webm (or .m4a),
// its cover and lyrics beside it. Nothing is recorded and nothing is made again in another kind; an upload that's gone, or that
// asks for an age check, isn't saved, and the app says why. Three come at once, as on the page, the next two looked up
// meanwhile (Line); a song is saved the moment its sound is whole, and its lyrics join it when they come; a batch says how
// it went once, at its end. What's saved is kept as a list in the store ('netherflow.saved': the page keeps its own in
// IndexedDB), what was still to come under the page's own 'netherflow.dlpending', carried on at the next start.
// This file is that part's own — its presses, what its threads say back, what it remembers, and the places the rest of
// the app calls (main.rs, screen.rs, pages.rs, settings.rs).
use crate::library::{track_from, track_json};
use crate::model::Track;
use crate::screen::{cover, cover_at, Cx};
use crate::search::{self, Yt};
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{flow, icons, net, stream, uploads, App, View};
use eframe::egui::epaint::RectShape;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Stroke};
use serde_json::{json, Value};
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const AT_ONCE: usize = 3; // (the page's DL_AT_ONCE: many more, and their host starts to slow them down)
// (the songs after those whose upload and address are found meanwhile: their bytes start the moment a place is free. Two,
// so one of the three questions YouTube is asked at once — net.rs — is left for a song pressed)
const AHEAD: usize = 2;
const PART: u64 = 1 << 20;
const KEPT: &str = "netherflow.saved";
const PENDING: &str = "netherflow.dlpending";
const LIKED: &str = "netherflow.likedoff";
/// Songs that couldn't be saved (an upload that's gone, an age check…): Liked songs offline doesn't try them by itself
/// again — at every start it did, and said so each time (the user's word, 22 Dec: "it won't download the same song over
/// and over when the app starts"). Save or Download all still tries them.
const FAILS: &str = "netherflow.dlfailed";
// (a download carried on from where it got to: its last bytes asked again with the rest, and compared)
const SAME: u64 = 64 << 10;

/// What a press of this part's does: Act::Saved(..) in a screen's `acts`, done in saved_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// Save for offline: these songs, with their lyrics (a road trip's, liked songs saved by themselves, an episode's).
    Save(Vec<Track>),
    /// Save for offline pressed (a song's options): the page's question first — With lyrics or Without lyrics.
    Ask(Vec<Track>),
    /// Its answer: the songs asked about saved with their lyrics, or without them.
    Lyrics(bool),
    /// A list's Download all: the question, for whatever of it isn't on this device yet.
    SaveAll(View),
    /// A list's Stop: its songs still on their way aren't saved after all.
    StopAll(View),
    /// Cancel saving: that song.
    Cancel(String),
    /// Remove download: that song's copy here.
    Remove(String),
    /// Save again, better quality: a song saved the old way, saved again the real way, in place of its old copy.
    Again(String),
    /// The Downloads page (the tests' `saved`).
    Open,
    /// (the tests' `minute`: the once-a-minute look — what waits for the internet, liked songs not saved yet — now)
    Minute,
    /// (a line of a song's options that only says how far its saving is)
    Nothing,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Saved(..))` (then `ctx.request_repaint()`), taken in saved_msg.
pub enum Msg {
    /// A song's saving is over: which try of it, and how it went.
    Done(u64, End),
    /// A song's lyrics looked for (its id), to keep with it: Some(None) when there are none; None: nobody answered.
    Lyrics(String, Option<Option<String>>),
    /// The first stream has come past its first megabyte (Line): the next songs are looked up.
    Sure,
    /// A minute's gone by: what waits for the internet is tried, liked songs are saved by themselves.
    Minute,
    /// Files that are exact copies of another saved song's (tidy): each, and the one kept in its place.
    Copies(Vec<(String, String)>),
}

/// How a song's saving went.
pub enum End {
    /// All of it came: where it was written (and its cover), the name its file takes, its bytes, its upload and its
    /// length there.
    Whole { part: PathBuf, cover: Option<PathBuf>, file: String, size: u64, vid: String, off: String, dur: f64, mv: Option<(PathBuf, Mv)> },
    /// Its upload is saved here already, for another of the user's songs (the same song liked twice, under two names):
    /// that file plays it too — nothing downloaded. Its own cover.
    Same { file: String, vid: String, dur: f64, cover: Option<PathBuf> },
    Stopped,
    /// No internet, or YouTube limiting this connection: it waits, and carries on when it's back.
    NoNet,
    /// Its own site said "too many requests": it waits for that.
    Busy,
    /// It couldn't be saved: why, in the page's own words.
    Failed(String),
}

/// A song saved here: the song, its file's name in the folder, the bytes it takes, when it was saved, the upload it
/// came from and its length there; Audius's track as "au" and its id when it came from there (the page's offKey: what
/// the lyrics' Sync is kept under — saved_off).
struct Kept {
    t: Track,
    file: String,
    size: u64,
    at: u64,
    vid: String,
    off: String,
    dur: f64,
    mv: Option<Mv>,
    old: bool, // (the current app's, saved its old way — recorded in real time, it can stutter: Save again, better quality)
    due: bool, // (its lyrics are still to come: being looked for, or — the app closed meanwhile — once more at its next start)
}

/// A saved song's music video, saved with it (Settings › Download music videos — the user's word, 15 Dec: "add a new
/// option in the downloads too if the user wants to download the video or not"): its file here, beside the song's, and
/// what it is — Extreme lyrics' Music video plays it from there, no connection needed (extreme/mv.rs).
#[derive(Clone, Debug, PartialEq)]
pub struct Mv {
    pub file: String,
    pub id: String,
    pub title: String,
    pub dur: f64,
    pub itag: u64,
    pub mime: String,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
}

/// Settings › Download music videos (Off as it starts).
const VIDEOS: &str = "netherflow.dlvideo";

/// A song on its way here: which try of it this is (the answer of one given up is dropped), how much of it has come
/// (in thousandths), the word that stops it, and whether it has a place its bytes come in (Line).
struct Job {
    n: u64,
    t: Track,
    got: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    on: Arc<AtomicBool>,
    again: bool, // (it waited for the internet and is tried by itself, a minute on: still none isn't said twice)
    lyrics: bool, // (its lyrics kept with it: the page's withLyrics)
    words: Option<Option<String>>, // (those, or that there are none: found before its sound was whole)
    upgrade: bool, // (saved again in place of its old copy: Save again, better quality)
    many: bool, // (a song — an episode asks nothing of YouTube — of more than a few pressed at once, left by a run before, or refused once: it waits for room in the hour — net::room_in)
    busy: bool, // (End::Busy: its own site is what it waits for)
}

/// The places songs' bytes come in, AT_ONCE of them. A song looked up ahead waits here for its own: the first in line goes
/// on the moment one is free.
#[derive(Default)]
struct Line {
    places: Mutex<(usize, BTreeSet<u64>)>, // (how many are taken; who waits)
    free: Condvar,
    till: AtomicU64, // (a song pressed isn't heard yet: till when — ms of the clock — the next bytes here wait for it)
    sure: AtomicBool, // (a stream has come past its first megabyte, where one YouTube doesn't trust stops — flow::refused —: songs looked up now aren't looked up for nothing)
}

impl Line {
    // a song's place given up, once: its bytes are in, its thread's over, or it's stopped (its thread, waiting on a host, may
    // see that much later)
    fn leave(&self, on: &AtomicBool) {
        if on.swap(false, Relaxed) {
            self.places.lock().unwrap().0 -= 1;
            self.free.notify_all();
        }
    }
}

// a song's place there, its own till it's given up (its thread over: Drop)
struct Seat {
    line: Arc<Line>,
    n: u64,
    stop: Arc<AtomicBool>,
    on: Arc<AtomicBool>,
}

impl Seat {
    // the line left to a song pressed, till it's heard (saved_tick)
    fn give_way(&self) {
        while (crate::epoch_ms() as u64) < self.line.till.load(Relaxed) && !self.stop.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    // waited for, in its turn (one it has: at once); false: the song was stopped meanwhile
    fn take(&self) -> bool {
        let mut p = self.line.places.lock().unwrap();
        p.1.insert(self.n);
        while !self.on.load(Relaxed) && !self.stop.load(Relaxed) && (p.0 >= AT_ONCE || p.1.first() != Some(&self.n)) {
            p = self.line.free.wait_timeout(p, Duration::from_millis(250)).unwrap().0; // (its stop isn't told here: looked at now and then)
        }
        p.1.remove(&self.n);
        let go = !self.stop.load(Relaxed);
        if go && !self.on.swap(true, Relaxed) {
            p.0 += 1;
        }
        self.line.free.notify_all(); // (the next in line looks again)
        drop(p);
        self.give_way();
        go
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.line.leave(&self.on);
    }
}

/// Save for offline's question, open (the page's saveChoice): for which songs, by which button, and the song's options
/// it came from (Back goes to them).
struct Ask {
    songs: Vec<Track>,
    by: Rect,
    back: Option<crate::Menu>,
}

// its two answers' notes (the page's .mi-note)
pub(crate) const NOTES: [&str; 2] = ["Music, cover and lyrics, all offline.", "Music and cover only."];
// (the page's 'lines' icon: With lyrics)
static LINES: icons::Icon = icons::Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[icons::P::S("M4 7h16M4 12h16M4 17h9"), icons::P::SC(18., 17., 1.6)] };

/// What it remembers while the app runs: App.saved.
#[derive(Default)]
pub struct State {
    pub(crate) dir: PathBuf,
    list: Vec<Kept>, // (the newest first, as their page lists them)
    ids: HashSet<String>,
    // (the page's dl: those coming now, those waiting their turn, those waiting for the internet; and what came and
    // what didn't since it was last idle)
    cur: Vec<Job>,
    queue: VecDeque<Job>,
    waiting: Vec<Job>,
    line: Arc<Line>,
    left: Vec<u64>, // (the jobs written down as still to come, in their order: saved_left)
    asked: HashSet<String>, // (the songs whose lyrics are being looked for: three at a time)
    mute: HashMap<String, u32>, // (those nobody answered for, how often this run, one left over from the run before having had one: looked for again after the others, one at a time, five times at most)
    lull: (f64, u32), // (nobody answered: none looked for again till then — a minute, twice as long each time)
    news: bool, // (one more waits than saved_idle last said)
    loaded: (u64, f64), // (the song pressed last — which load of the app's — and where it began)
    done: Vec<String>,
    failed: Vec<(String, String)>,
    tries: u64,
    liked_tried: HashSet<String>, // (liked songs saved by themselves: each tried once a run)
    fails: HashSet<String>,       // (those that couldn't be saved, kept: FAILS)
    swept: bool,
    last: String, // (the tests' log: what happened last)
    ask: Option<Ask>,
    held: bool, // (the rest of a long list waiting for room in YouTube's hour: said once)
}

impl State {
    // every song on its way here, in the page's order: coming now (0), waiting its turn (1: the first of them looked up
    // meanwhile), waiting for the internet (2)
    fn jobs(&self) -> impl Iterator<Item = (u8, &Job)> {
        let ahead = |i: usize, j: &Job| i >= AT_ONCE && !j.on.load(Relaxed) && j.got.load(Relaxed) == 0;
        self.cur.iter().enumerate().map(move |(i, j)| (u8::from(ahead(i, j)), j)).chain(self.queue.iter().map(|j| (1, j))).chain(self.waiting.iter().map(|j| (2, j)))
    }

    /// Songs coming now, or their lyrics: their share grows with no word of it to the window, which draws on while they come
    /// (main.rs), and a phone stays awake for them (mood.rs).
    pub fn coming(&self) -> bool {
        !self.cur.is_empty() || !self.asked.is_empty()
    }

    /// Songs waiting for the internet, one of them tried each minute, or for room in YouTube's hour: the computer doesn't
    /// fall asleep on them (mood.rs) — on one whose own site refused it twice, it does.
    pub fn waits(&self) -> bool {
        self.waiting.iter().any(|j| !(j.busy && j.again)) || !self.queue.is_empty()
    }

    fn job(&self, id: &str) -> Option<(u8, &Job)> {
        self.jobs().find(|(_, j)| j.t.id == id)
    }

    /// Saved on this device (the page's saved.has: what plays with no internet — main.rs).
    pub fn has(&self, id: &str) -> bool {
        self.ids.contains(id)
    }
}

/// A song's file here, named by its id: small letters, digits and "-" as they are, every other byte as _XX — never a
/// path, a drive or a dot, and two ids that differ only by their capitals are never one file (Windows reads names so).
fn name_of(id: &str) -> String {
    id.bytes().map(|b| if b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' { (b as char).to_string() } else { format!("_{b:02X}") }).collect()
}

// (a kept song's mark: its lyrics still to come)
const DUE: &str = "lyricsDue";

fn kept_json(k: &Kept) -> Value {
    let mut v = json!({ "track": track_json(&k.t), "file": k.file, "size": k.size, "savedAt": k.at, "ytId": k.vid, "offKey": k.off, "dur": k.dur });
    if let Some(m) = &k.mv {
        v["mv"] = json!({ "file": m.file, "id": m.id, "title": m.title, "dur": m.dur, "itag": m.itag, "mime": m.mime, "w": m.w, "h": m.h, "fps": m.fps });
    }
    if k.old {
        v["old"] = json!(true);
    }
    if k.due {
        v[DUE] = json!(true);
    }
    v
}

// (its video read back: only under the name this app gives it — the song's own, then .mv.mp4 or .mv.webm)
fn mv_from(v: &Value, name: &str) -> Option<Mv> {
    let file = v["file"].as_str().filter(|f| [format!("{name}.mv.mp4"), format!("{name}.mv.webm")].iter().any(|x| x == f))?.to_string();
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let n = |k: &str| v[k].as_u64().unwrap_or(0);
    Some(Mv { file, id: s("id"), title: s("title"), dur: v["dur"].as_f64().unwrap_or(0.), itag: n("itag"), mime: s("mime"), w: n("w") as u32, h: n("h") as u32, fps: n("fps") as u32 })
}

// (a name as this app gives a song's file: name_of's letters only — never a path, a drive or a dot)
fn named(n: &str) -> bool {
    !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

// (the kinds a song's file is kept as: an episode's own; .mp3, an Audius upload's)
fn kinds_of(t: &Track) -> &'static [&'static str] {
    if t.ep.is_empty() { &["webm", "m4a", "mp3"] } else { EP_KINDS }
}

// (read back: only a found song, and only under a name this app gives a song's file — its own, or another of its songs'
// that has the same upload: kept once for both — never a path to somewhere else)
// (a copy that isn't the song — 1.6.7 and before took an upload of any length for it, an hour's mix, a piece of it —: `old`, so
// Save again is offered for it)
fn kept_from(v: &Value) -> Option<Kept> {
    let t = track_from(&v["track"]).filter(|t| t.src.is_empty() && !t.id.is_empty())?;
    let name = name_of(&t.id);
    let kinds = kinds_of(&t);
    let file = v["file"].as_str().filter(|f| f.rsplit_once('.').is_some_and(|(n, x)| named(n) && kinds.contains(&x)))?.to_string();
    let mut k = Kept { t, file, size: v["size"].as_u64().unwrap_or(0), at: v["savedAt"].as_u64().unwrap_or(0), vid: v["ytId"].as_str().unwrap_or("").into(), off: v["offKey"].as_str().unwrap_or("").into(), dur: v["dur"].as_f64().unwrap_or(0.), mv: mv_from(&v["mv"], &name), old: v["old"] == true, due: v[DUE] == true };
    k.old |= k.wrong();
    Some(k)
}

impl Kept {
    fn wrong(&self) -> bool {
        self.t.ep.is_empty() && uploads::wrong_length(self.dur, self.t.dur)
    }
}

// a download still to come, kept as the page's DL_PENDING keeps it: the song, and whether its lyrics are kept with it
// (Save for offline's answer, still the answer after a restart)
fn pending_json(j: &Job) -> Value {
    json!({ "t": track_json(&j.t), "withLyrics": j.lyrics, "upgrade": j.upgrade })
}
fn pending_from(v: &Value) -> Option<(Track, bool)> {
    Some((track_from(&v["t"])?, v["withLyrics"] == true))
}

// of the jobs written down, which are still there: none said when others are since, or in another order
fn stay(was: &[u64], now: &[u64]) -> Option<Vec<bool>> {
    let mut rest = now.iter().peekable();
    let stays = was.iter().map(|n| rest.next_if_eq(&n).is_some()).collect();
    rest.peek().is_none().then_some(stays)
}

// what a download of its own site's asks, but for a song (YouTube's, Audius's): the site — the host its address names, and
// its show: many shows' files are reached through one counter's host
fn site(t: &Track) -> Option<String> {
    (!t.ep.is_empty()).then(|| format!("{}\n{}\n{}", net::host(&t.ep), t.artist, t.album))
}
// whether that site rests still, by what it said of this file, or its host of all of them
fn rests(j: &Job) -> bool {
    net::behind(|| !net::refused_for(&j.t.ep).is_zero() || site(&j.t).is_some_and(|s| !net::refused_for(&s).is_zero()))
}

/// A size as the page says it: "12 MB", "1.4 GB".
fn mb(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1} GB", n as f64 / 1e9)
    } else {
        format!("{} MB", ((n as f64 / 1e6).round() as u64).max(1))
    }
}

// how far a song's come, as the page says it ("" for one whose length isn't known)
fn pct(t: &Track, got: u32) -> String {
    if t.dur > 0. {
        format!("{}%", ((got as f32 / 10.).round() as u32).min(99))
    } else {
        String::new()
    }
}

// a song on its way here: the line under its name
fn words_of(k: u8, j: &Job) -> String {
    match (k, j.got.load(Relaxed)) {
        (0, 1000..) => "Finishing".into(),
        (0, got) => format!("Downloading | {}", Some(pct(&j.t, got)).filter(|p| !p.is_empty()).unwrap_or("starting".into())),
        (1, _) if j.upgrade => "Waiting | downloading again in better quality".into(),
        _ => match net::room_in().filter(|_| !j.busy && j.many) {
            Some(s) => format!("{} | goes on in {} min", waits_for(false, true), (s / 60.).ceil().max(1.)),
            None if k == 2 => waits_for(j.busy, j.many).into(),
            None => "Waiting".into(),
        },
    }
}

// what a song that couldn't be asked for waits for: its own site (`busy`: Job's), YouTube (the hour full, or its rest after a
// refusal: `song` — an episode asks nothing of it), or the internet
fn waits_for(busy: bool, song: bool) -> &'static str {
    if busy {
        "Waiting for its site"
    } else if song && net::room_in().is_some() {
        "Waiting for YouTube"
    } else if no_net() {
        "Waiting for the internet"
    } else {
        "Waiting for an answer"
    }
}

// whether it's the internet that's gone, by the system's word or the last request's (else somebody didn't answer, or only in part)
fn no_net() -> bool {
    !net::online() || net::nothing()
}

// a failure's words without its kind ("unplayable: Video unavailable": "Video unavailable") — what the page says
// after "Couldn't save X: "
fn said(e: &str) -> String {
    e.split_once(": ").map_or(e, |x| x.1).to_string()
}

// a list's Download all button: how far it's got, in the page's words
fn all_words(n: usize, done: usize, going: usize) -> String {
    let left = n.saturating_sub(done + going);
    if going > 0 {
        format!("Downloading | {done} of {n}")
    } else if left == 0 {
        "All downloaded".into()
    } else if done > 0 {
        format!("Download {left} more")
    } else {
        "Download all".into()
    }
}

// a batch is over: how it went, said once (none: nothing came and nothing failed)
fn how_it_went(done: &[String], failed: &[(String, String)]) -> Option<String> {
    match (done, failed) {
        ([], []) => None,
        ([one], []) => Some(format!("Saved for offline: {one}")),
        ([], [(name, why)]) => Some(format!("Couldn't save {name}: {why}")),
        _ => {
            let came = (!done.is_empty()).then(|| format!("Saved {} for offline", crate::ui::many(done.len(), "song")));
            let not = failed.first().map(|(_, why)| format!("{} couldn't be saved ({why})", failed.len()));
            Some(came.into_iter().chain(not).collect::<Vec<_>>().join(" | "))
        }
    }
}

fn disk(e: std::io::Error) -> End {
    End::Failed(if e.kind() == std::io::ErrorKind::StorageFull { "the device is full".into() } else { e.to_string() })
}

// (a test with no profile: a folder of this run's own in the system's temp one — those that runs of an hour and more
// ago left there are cleared)
fn temp_folder() -> PathBuf {
    let all = std::env::temp_dir().join("netherflow-native-saved");
    for d in std::fs::read_dir(&all).into_iter().flatten().flatten() {
        if d.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|age| age.as_secs() > 3600) {
            let _ = std::fs::remove_dir_all(d.path());
        }
    }
    all.join(std::process::id().to_string())
}

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// A saved song's own cover, from this device (a cover asked for looks here first: it shows with no internet too).
pub fn kept_cover(id: &str) -> Option<Vec<u8>> {
    std::fs::read(DIR.get()?.join(format!("{}.cover", name_of(id)))).ok()
}

/// A file in the saved songs' folder by a song's id and kind (cover, lyrics): where a song file's own cover and lyrics are kept
/// (ownsongs.rs); the folder is made. None: there is no such folder yet.
pub fn own_file(id: &str, ext: &str) -> Option<PathBuf> {
    let d = DIR.get()?;
    std::fs::create_dir_all(d).ok()?;
    Some(d.join(format!("{}.{ext}", name_of(id))))
}

/// A saved song's own lyrics, kept with it (lyrics.rs: played with it, internet or not).
pub fn kept_lyrics(id: &str) -> Option<String> {
    std::fs::read_to_string(DIR.get()?.join(format!("{}.lyrics", name_of(id)))).ok()
}

// What a song's download left, to carry on from: "<file>.<its try>.part" (a run's own, written by that try alone) as
// "<file>.part" — the app closed or the internet went part-way (sweep, give_up).
fn left_of(part: &Path) -> PathBuf {
    let name = part.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = name.strip_suffix(".part").unwrap_or(&name);
    let stem = stem.rsplit_once('.').filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map_or(stem, |x| x.0);
    part.with_file_name(format!("{stem}.part"))
}

// a try given up: what it wrote kept to carry on from when it waits for the internet (left_of), else deleted
fn give_up(part: &Path, e: &End) {
    if !matches!(e, End::NoNet | End::Busy) || std::fs::rename(part, left_of(part)).is_err() {
        let _ = std::fs::remove_file(part);
    }
}

// (why a podcast's host, or an archive's, won't send a file: its no is a no — not asked again)
const REFUSED: &str = "its host won't give it";

// A stream's every byte into a file, a megabyte at a time (one long answer comes at the song's own speed); how many
// came. Only what the stream's own host sends is written: nothing is recorded, nothing is changed. `again`: its address
// asked for afresh (an upload's: they're good for hours, not for ever). What a try before left (left_of) is carried on
// from, not fetched again: its first megabyte asked from a little before where it got to, and those bytes compared — not
// the same stream's (another upload since, a file cut short), it begins afresh. `came`: how much has, of how much.
fn whole(url: &str, to: &Path, came: &dyn Fn(u64, u64), stop: &AtomicBool, again: &dyn Fn() -> Option<String>) -> Result<u64, End> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let no = || End::Failed("it didn't download".into());
    let left = left_of(to);
    let mut f = if left != to && std::fs::rename(&left, to).is_ok() { std::fs::OpenOptions::new().read(true).write(true).open(to) } else { std::fs::File::create(to) }.map_err(disk)?;
    let mut at = f.seek(SeekFrom::End(0)).map_err(disk)?;
    let (mut url, mut size, mut asked, mut check) = (url.to_string(), None, 0, at > 0);
    loop {
        if stop.load(Relaxed) {
            return Err(End::Stopped);
        }
        let from = if check { at.saturating_sub(SAME) } else { at };
        let got_part = stream::part_again(&url, from, from + PART - 1);
        if check && got_part.as_ref().is_err_and(|e| e.starts_with("HTTP ")) {
            // (nothing there, where what was left ends: another stream's — afresh)
            (check, at) = (false, 0);
            f.set_len(0).and_then(|_| f.seek(SeekFrom::Start(0))).map_err(disk)?;
            continue;
        }
        // (no answer at all: the internet's gone, and it waits; an answer that isn't the stream: this upload won't come)
        let (code, all, b) = got_part.map_err(|e| if e.starts_with("HTTP ") { no() } else { End::NoNet })?;
        // ("too many requests": never asked again now — YouTube limiting this connection, the song waits with the rest; its own
        // site, for that alone)
        if code == 429 {
            return Err(if url.contains(".googlevideo.com/") { End::NoNet } else { End::Busy });
        }
        // (its address gone partway, or refused from its first byte — YouTube doesn't trust the visitor id it was found
        // with: flow::refused —: the same upload's asked for anew, as playing does (stream.rs: part_anew), and the rest
        // fetched from where it got to — the next upload might be another version of the song. Once; three times where it's
        // the id, a new one being refused too now and then; and where no id does, YouTube rests, and the song waits)
        if matches!(code, 403 | 404 | 410) {
            let id = code == 403 && url.contains(".googlevideo.com/");
            if id && flow::in_vain() {
                net::rest();
                return Err(End::NoNet);
            }
            if asked < if id { 3 } else { 1 } {
                if let Some(u) = again() {
                    (url, asked) = (u, asked + 1);
                    continue;
                }
            }
            if code == 403 && !id {
                return Err(End::Failed(REFUSED.into()));
            }
        }
        let mut b = &b[..];
        let first = std::mem::take(&mut check);
        if first {
            // (its bytes up to where it got to, as this answer has them — one sent whole has them from its start; of one that
            // stopped before them, a kilobyte at least: on from there)
            let (skip, n) = (if code == 200 { from as usize } else { 0 }, (at - from) as usize);
            let n = if code == 206 && b.len() >= 1 << 10 { n.min(b.len()) } else { n };
            let mut was = vec![0; n];
            let ok = matches!(code, 200 | 206) && b.len() >= skip + n && f.seek(SeekFrom::Start(from)).and_then(|_| f.read_exact(&mut was)).is_ok() && b[skip..skip + n] == was[..];
            if !ok {
                at = 0;
                f.set_len(0).and_then(|_| f.seek(SeekFrom::Start(0))).map_err(disk)?;
                continue;
            }
            at = from + n as u64;
            f.seek(SeekFrom::Start(at)).map_err(disk)?;
            b = &b[skip + n..];
            if b.is_empty() {
                if all.is_some_and(|t| at >= t) {
                    break; // (it had all come)
                }
                continue;
            }
        }
        if !(code == 206 || (code == 200 && (from == 0 || first))) || b.is_empty() || size.zip(all).is_some_and(|(s, a)| s != a) {
            return Err(no()); // (and one that isn't the same stream's length any more: another file)
        }
        size = size.or(all);
        f.write_all(b).map_err(disk)?;
        at += b.len() as u64;
        let total = all.unwrap_or(0);
        if code == 200 {
            // (sent whole, in one answer)
            if at < total {
                return Err(End::Failed("it didn't arrive whole".into()));
            }
            break;
        }
        if total == 0 {
            return Err(no());
        }
        if at >= total {
            break;
        }
        came(at, total);
    }
    came(at, at);
    f.sync_all().map_err(disk)?;
    Ok(at)
}

// A song saved, on a thread of its own (the page's saveOne and downloadSong): its uploads, as the app finds them to
// play; the first of them (three at most; none of them opens: four more, looked for further as playing it does) whose
// stream comes whole — always the best there is, whatever Sound › Quality says —, its bytes once it has a place for
// them (`seat`). An upload that's gone, or that asks for an age check, is
// never got round: the next one, or the song isn't saved and says why. An upload saved here already for another of the
// user's songs (`have`: each one's upload, file and length) isn't downloaded again: that file plays this song too.
fn fetch(t: &Track, known: &[Yt], dir: &Path, seat: &Seat, came: &dyn Fn(u64, u64), video: Option<u32>, have: &[(String, String, f64)]) -> End {
    if !net::on() {
        return End::NoNet;
    }
    if !t.ep.is_empty() {
        return episode(t, dir, seat, came);
    }
    let same = |id: &str| {
        let (vid, file, dur) = have.iter().find(|h| h.0 == id && dir.join(&h.1).is_file())?;
        Some(End::Same { file: file.clone(), vid: vid.clone(), dur: *dur, cover: None })
    };
    if let Some(e) = uploads::found(t, known).first().and_then(|v| same(&v.id)) {
        return e;
    }
    // (the artist's own upload on Audius when it's there — ahead.rs: the page's audiusFor —; else YouTube's best)
    if let Some(a) = crate::ahead::audius_for(t) {
        return fetch_audius(t, &a, dir, seat, came);
    }
    let vids = match uploads::videos_for(t, known) {
        Ok(v) if v.is_empty() => return End::Failed("it isn't on YouTube".into()),
        Ok(v) => v,
        Err(_) => return End::NoNet, // (nobody answered, or YouTube is limiting this connection)
    };
    if let Err(e) = std::fs::create_dir_all(dir) {
        return disk(e);
    }
    let can = crate::can_play(); // (only a kind this computer plays)
    let name = name_of(&t.id);
    let mut last = End::Failed("it didn't download".into());
    let (mut todo, mut tried, mut opened) = (vids.into_iter().take(3).collect::<std::collections::VecDeque<_>>(), Vec::new(), false);
    let mut further = false;
    loop {
        let Some(v) = todo.pop_front() else {
            if further || opened {
                break;
            }
            further = true;
            match uploads::others(t, &tried) {
                Ok(v) => todo.extend(v.into_iter().take(4)),
                Err(e) if flow::kind(&e) == "shape" => break,
                Err(_) => return End::NoNet,
            }
            continue;
        };
        tried.push(v.clone());
        if seat.stop.load(Relaxed) {
            return End::Stopped;
        }
        if let Some(e) = same(&v.id) {
            return e;
        }
        // (its address found, its place waited for — and its address as it is then: kept, or asked for anew where YouTube has
        // stopped trusting what it was found with meanwhile, flow::refused)
        let find = || flow::audio(&v.id, "best", &can);
        let found = find();
        if found.is_ok() && !seat.take() {
            return End::Stopped;
        }
        let s = match found.and_then(|_| find()) {
            Ok(s) => s,
            Err(e) => match flow::kind(&e) {
                "network" | "limited" => return End::NoNet, // (another would be refused the same way)
                _ => {
                    last = End::Failed(said(&e));
                    continue;
                }
            },
        };
        if !stream::host_ok(&s.url) {
            continue; // (only from the streams' own hosts, as the app's door to them)
        }
        opened = true;
        let file = format!("{name}.{}", if s.mime.contains("webm") { "webm" } else { "m4a" });
        let part = dir.join(format!("{file}.{}.part", seat.n));
        let again = || {
            flow::forget(&v.id);
            find().ok().filter(|a| a.itag == s.itag && stream::host_ok(&a.url)).map(|a| a.url)
        };
        match whole(&s.url, &part, came, &seat.stop, &again) {
            Ok(size) => {
                let dur = [s.dur, v.dur, t.dur].into_iter().find(|d| *d > 0.).unwrap_or(0.);
                let mv = video.and_then(|h| save_mv(t, dir, &name, seat, h)); // (Download music videos On: its video too)
                return End::Whole { part, size, cover: None, file, vid: v.id.clone(), off: String::new(), dur, mv };
            }
            Err(e) => {
                give_up(&part, &e);
                if matches!(e, End::Stopped | End::NoNet | End::Busy) {
                    return e;
                }
                flow::forget(&v.id); // (its address may have stopped working: asked anew next time)
                last = e;
            }
        }
    }
    if net::limited_playing() || net::resting() { End::NoNet } else { last } // (YouTube limiting this connection meanwhile: no fault of the song's)
}

// A saved song's music video (Settings › Download music videos): found as Extreme lyrics' Music video finds it — the
// song's official video, no taller than Video quality says —, then fetched whole as the song was, from the streams' own
// hosts only. None: none found, or it didn't come whole — the song is saved all the same, its video streamed as before.
fn save_mv(t: &Track, dir: &Path, name: &str, seat: &Seat, height: u32) -> Option<(PathBuf, Mv)> {
    let (f, v) = crate::extreme::mv::stream_for(t, height).ok().flatten()?;
    if !stream::host_ok(&v.url) || seat.stop.load(Relaxed) {
        return None;
    }
    let ext = if v.mime.contains("webm") { "webm" } else { "mp4" };
    let part = dir.join(format!("{name}.mv.{ext}.{}.part", seat.n));
    let again = || {
        flow::forget(&f.id);
        crate::extreme::mv::stream_for(t, height).ok().flatten().filter(|(g, w)| g.id == f.id && w.itag == v.itag && stream::host_ok(&w.url)).map(|x| x.1.url)
    };
    match whole(&v.url, &part, &|_, _| seat.give_way(), &seat.stop, &again) {
        Ok(_) => Some((part, Mv { file: format!("{name}.mv.{ext}"), id: f.id, title: f.title, dur: f.dur, itag: v.itag, mime: v.mime, w: v.w, h: v.h, fps: v.fps })),
        Err(_) => {
            let _ = std::fs::remove_file(&part);
            None
        }
    }
}

// A song saved from Audius (the page's fetchAudius): the artist's own upload's file, straight from there — its own MP3,
// 320 kbps, a megabyte at a time. Audius not sending it: not saved, and why.
fn fetch_audius(t: &Track, a: &crate::ahead::Au, dir: &Path, seat: &Seat, came: &dyn Fn(u64, u64)) -> End {
    if let Err(e) = std::fs::create_dir_all(dir) {
        return disk(e);
    }
    if !seat.take() {
        return End::Stopped;
    }
    let file = format!("{}.mp3", name_of(&t.id));
    let part = dir.join(format!("{file}.{}.part", seat.n));
    match whole(&a.url, &part, came, &seat.stop, &|| None) {
        Ok(size) => End::Whole { part, size, cover: None, file, vid: String::new(), off: crate::lyrics::au_key(&a.url), dur: if a.dur > 0. { a.dur } else { t.dur }, mv: None },
        Err(e) => {
            give_up(&part, &e);
            if let End::Failed(_) = e { End::Failed("Audius didn't send it".into()) } else { e }
        }
    }
}

// a saved song's cover, to keep beside it (one that doesn't come: saved without it)
fn cover_of(t: &Track) -> Option<Vec<u8>> {
    let u = search::art_url(&t.art, 600);
    crate::screen::cover_kept(&u).or_else(|| if u.is_empty() || crate::screen::resting(&u) { None } else { net::bytes(&u).ok() })
}

// An episode, a book's chapter, a concert's song (the page's fetchEpisode): its own file from its own host, whole —
// tried twice more, 3 s and then 6 s on, when its host stops or fails (not when it says no); a page sent in its place isn't kept. No
// lyrics; a concert the Archive keeps for streaming only is never saved.
// (the kinds an episode's file is kept as, by its address's ending — else mp3)
const EP_KINDS: &[&str] = &["mp3", "m4a", "mp4", "aac", "ogg", "oga", "opus", "wav", "flac"];

fn episode(t: &Track, dir: &Path, seat: &Seat, came: &dyn Fn(u64, u64)) -> End {
    if t.no_save {
        return End::Failed("kept for streaming only: it can't be saved".into());
    }
    if let Err(e) = std::fs::create_dir_all(dir) {
        return disk(e);
    }
    let (began, show) = (Instant::now(), site(t).unwrap_or_default());
    if !seat.take() {
        return End::Stopped;
    }
    // (its site said "too many requests" to another while this one waited for its turn — or the host its show's files are led
    // to, noted by the show below: net.rs notes such a no by the one address —: not asked)
    if net::refused_since(&t.ep, began) || net::refused_since(&show, began) {
        return End::Busy;
    }
    let ext = t.ep.split(['?', '#']).next().and_then(|u| u.rsplit('/').next()?.rsplit_once('.')).map(|(_, x)| x.to_ascii_lowercase());
    let file = format!("{}.{}", name_of(&t.id), ext.filter(|x| EP_KINDS.contains(&x.as_str())).unwrap_or_else(|| "mp3".into()));
    let part = dir.join(format!("{file}.{}.part", seat.n));
    let mut tries = 0;
    let size = loop {
        let sent = Instant::now();
        match whole(&t.ep, &part, came, &seat.stop, &|| None) {
            Ok(size) => {
                net::answered(&show, sent);
                break size;
            }
            Err(e) => {
                give_up(&part, &e);
                if matches!(e, End::Busy) {
                    net::said_no(&show, net::told_for(&t.ep).as_deref(), 600);
                }
                if matches!(e, End::Stopped | End::NoNet | End::Busy) || matches!(&e, End::Failed(why) if why == REFUSED) || tries == 2 {
                    return e;
                }
                tries += 1;
                came(0, 1);
                for _ in 0..30 * tries {
                    if seat.stop.load(Relaxed) {
                        return End::Stopped;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    };
    // (its host's page — an error's, a sign-in's — in its place: not the audio)
    let mut head = [0u8; 64];
    let k = std::fs::File::open(&part).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
    if size < 1000 || head[..k].iter().find(|b| !b.is_ascii_whitespace()).is_some_and(|b| matches!(b, b'<' | b'{')) {
        let _ = std::fs::remove_file(&part);
        return End::Failed("its host sent a page, not the audio".into());
    }
    End::Whole { part, size, cover: None, file, vid: String::new(), off: String::new(), dur: t.dur, mv: None }
}

// a file's bytes (0: it isn't there)
fn len(f: &Path) -> u64 {
    std::fs::metadata(f).map_or(0, |m| m.len())
}

// A song's copy in place (Whole, Same), its own cover and lyrics beside it: listed, the newest first — an old copy of it
// (saved again) gone, unless another of its songs plays that file too.
fn place(s: &mut State, k: Kept, upgrade: bool, cover: Option<PathBuf>, lyrics: Option<String>) {
    let (name, title) = (name_of(&k.t.id), k.t.title.clone());
    let t = k.t.clone();
    if let Some(c) = cover {
        let _ = std::fs::rename(c, s.dir.join(format!("{name}.cover")));
    }
    if let Some(l) = lyrics {
        let _ = std::fs::write(s.dir.join(format!("{name}.lyrics")), l);
    }
    s.ids.insert(k.t.id.clone());
    s.fails.remove(&k.t.id);
    if let Some(i) = s.list.iter().position(|o| o.t.id == k.t.id) {
        let o = s.list.remove(i);
        if o.file != k.file && !s.list.iter().any(|x| x.file == o.file) {
            let _ = std::fs::remove_file(s.dir.join(&o.file));
        }
        if let Some(m) = o.mv.filter(|m| k.mv.as_ref().is_none_or(|n| n.file != m.file)) {
            let _ = std::fs::remove_file(s.dir.join(&m.file));
        }
    }
    s.list.insert(0, k);
    if !upgrade {
        s.done.push(title.clone()); // (saved again: said as it began, not again here — the page's way)
    }
    s.last = format!("{title} whole");
    s.queue.extend(s.waiting.extract_if(.., |j| !j.busy || site(&j.t).is_some() && site(&j.t) == site(&t) && !rests(j))); // (one came: the internet's there — those that waited for it go on, and its own site's others)
}

// A song's file already here whole, though the list doesn't have it — the app closed after it came, before the list was
// written down: listed as it is, not fetched again. None: none here.
fn here(dir: &Path, t: &Track) -> Option<Kept> {
    let name = name_of(&t.id);
    let file = kinds_of(t).iter().map(|x| format!("{name}.{x}")).find(|f| dir.join(f).is_file())?;
    let m = std::fs::metadata(dir.join(&file)).ok()?;
    let cover = std::fs::metadata(dir.join(format!("{name}.cover"))).map_or(0, |c| c.len());
    let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
    Some(Kept { t: t.clone(), file, size: m.len() + cover, at, vid: uploads::known_for(t, &[]).unwrap_or_default(), off: String::new(), dur: t.dur, mv: None, old: false, due: false })
}

// Files that are exact copies of another one saved here (one upload saved for two songs — liked twice, under two names,
// before 22 Dec): each, and the one kept in its place. Only files the list names (`files`: each song's upload and file,
// the newest first), only of the same upload, and only byte for byte the same; the oldest of them kept.
fn copies(dir: &Path, files: &[(String, String)]) -> Vec<(String, String)> {
    let same = |a: &str, b: &str| {
        let len = |f: &str| std::fs::metadata(dir.join(f)).map(|m| m.len()).ok();
        len(a).is_some() && len(a) == len(b) && std::fs::read(dir.join(a)).ok().zip(std::fs::read(dir.join(b)).ok()).is_some_and(|(x, y)| x == y)
    };
    let mut out = Vec::new();
    let mut kept: Vec<(&str, &str)> = Vec::new(); // (upload, file: one of each found so far)
    for (vid, file) in files.iter().rev().map(|(v, f)| (v.as_str(), f.as_str())) {
        if vid.is_empty() || kept.iter().any(|k| k.1 == file) || out.iter().any(|o: &(String, String)| o.0 == file) {
            continue;
        }
        match kept.iter().find(|k| k.0 == vid && same(k.1, file)) {
            Some(k) => out.push((file.to_string(), k.1.to_string())),
            None => kept.push((vid, file)),
        }
    }
    out
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store), what was still to come carries on.
    pub fn saved_start(&mut self) {
        let dir = self.store.dir().map_or_else(temp_folder, |d| d.join("saved"));
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        let _ = DIR.set(dir.clone());
        let mut ids = HashSet::new();
        let list: Vec<Kept> = self.store.json(KEPT).as_array().map(|a| a.iter().filter_map(kept_from).filter(|k| ids.insert(k.t.id.clone())).collect()).unwrap_or_default();
        self.saved.mute = list.iter().filter(|k| k.due).map(|k| (k.t.id.clone(), 1)).collect();
        (self.saved.dir, self.saved.list, self.saved.ids) = (dir, list, ids);
        self.saved.fails = self.store.json(FAILS).as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
        self.saved_tidy();
        let left: Vec<(Track, bool)> = self.store.json(PENDING).as_array().map(|a| a.iter().filter_map(pending_from).collect()).unwrap_or_default();
        // (one being saved again when the app closed: saved again still — the page's upgrade, kept with what's to come)
        let again: Vec<String> = self.store.json(PENDING).as_array().into_iter().flatten().filter(|v| v["upgrade"] == true).filter_map(|v| v["t"]["id"].as_str().map(String::from)).collect();
        self.saved_queue(left, false);
        for id in again {
            self.saved_again(&id, false);
        }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(60));
            if tx.send(crate::Msg::Saved(Msg::Minute)).is_err() {
                return;
            }
            ctx.request_repaint();
        });
    }

    pub fn saved_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Save(songs) => {
                self.menu = None;
                self.saved_save(songs, true);
            }
            Act::Ask(songs) => self.saved_ask(ctx, songs),
            Act::Lyrics(with) => {
                if let Some(a) = self.saved.ask.take() {
                    self.saved_save(a.songs, with);
                }
            }
            Act::SaveAll(v) => self.saved_ask(ctx, self.list_of(&v)),
            Act::StopAll(v) => self.saved_cancel(self.list_of(&v).into_iter().map(|t| t.id).collect()),
            Act::Cancel(id) => {
                self.menu = None;
                self.saved_cancel(HashSet::from([id]));
            }
            Act::Remove(id) => {
                self.menu = None;
                self.saved_remove(&id);
            }
            Act::Again(id) => {
                self.menu = None;
                if let Some(t) = self.saved_again(&id, true) {
                    self.say(format!("Saving {t} again"));
                }
            }
            Act::Open => self.act(ctx, crate::Act::Open(View::Saved)),
            Act::Minute => self.saved_msg(Msg::Minute),
            Act::Nothing => {}
        }
    }

    pub fn saved_msg(&mut self, m: Msg) {
        match m {
            Msg::Done(n, mut end) => {
                let Some(i) = self.saved.cur.iter().position(|j| j.n == n) else {
                    // (stopped meanwhile: what it had written is dropped — never a file another song plays)
                    match end {
                        End::Whole { part, cover, mv, .. } => {
                            let _ = std::fs::remove_file(part);
                            let _ = cover.map(std::fs::remove_file);
                            let _ = mv.map(|m| std::fs::remove_file(m.0));
                        }
                        End::Same { cover, .. } => drop(cover.map(std::fs::remove_file)),
                        _ => {}
                    }
                    return;
                };
                let job = self.saved.cur.remove(i);
                let s = &mut self.saved;
                let title = job.t.title.clone();
                let at = crate::epoch_ms() as u64;
                // (its upload saved for another of the user's songs as it came: that file plays this one too — no second copy)
                if let End::Whole { part, cover, size, vid, dur, mv, .. } = &mut end {
                    if let Some(k) = s.list.iter().find(|k| !k.old && !vid.is_empty() && k.vid == *vid && k.t.id != job.t.id && len(&s.dir.join(&k.file)) == *size) {
                        let _ = std::fs::remove_file(part);
                        let _ = mv.take().map(|m| std::fs::remove_file(m.0));
                        end = End::Same { file: k.file.clone(), vid: k.vid.clone(), dur: *dur, cover: cover.take() };
                    }
                }
                match end {
                    // (whole: only now does it take its name — a file half-written is never played)
                    End::Whole { part, cover, file, size, vid, off, dur, mv } => {
                        // (saved again, its old file another song's too: that one's left as it is)
                        let file = if s.list.iter().any(|k| k.file == file && k.t.id != job.t.id) { file.replacen('.', "_.", 1) } else { file };
                        match std::fs::rename(&part, s.dir.join(&file)) {
                        Ok(()) => {
                            // (its video, saved with it: named as the song's; its bytes and its cover's counted with the song's)
                            let mv = mv.and_then(|(p, m)| match std::fs::rename(&p, s.dir.join(&m.file)) {
                                Ok(()) => Some(m),
                                Err(_) => {
                                    let _ = std::fs::remove_file(p);
                                    None
                                }
                            });
                            let size = size + cover.as_deref().map_or(0, len) + mv.as_ref().map_or(0, |m| len(&s.dir.join(&m.file)));
                            place(s, Kept { t: job.t, file, size, at, vid, off, dur, mv, old: false, due: job.lyrics && job.words.is_none() }, job.upgrade, cover, job.words.flatten());
                            self.saved_new();
                        }
                        Err(e) => {
                            let _ = std::fs::remove_file(part);
                            let _ = cover.map(std::fs::remove_file);
                            let _ = mv.map(|m| std::fs::remove_file(m.0));
                            s.last = format!("{title} failed: {e}");
                            s.failed.push((title, e.to_string()));
                        }
                        }
                    }
                    // (its upload saved here already, for another of the user's songs: that file is this one's too)
                    End::Same { file, vid, dur, cover } => {
                        let size = len(&s.dir.join(&file)) + cover.as_deref().map_or(0, len);
                        place(s, Kept { t: job.t, file, size, at, vid, off: String::new(), dur, mv: None, old: false, due: job.lyrics && job.words.is_none() }, job.upgrade, cover, job.words.flatten());
                        self.saved_new();
                    }
                    end @ (End::NoNet | End::Busy) => {
                        let busy = matches!(end, End::Busy);
                        s.news |= !job.again;
                        job.got.store(0, Relaxed);
                        s.last = format!("{title} {}", waits_for(busy, job.t.ep.is_empty()).replacen("Waiting", "waits", 1));
                        if net::resting() {
                            s.queue.iter_mut().for_each(|j| j.many = j.t.ep.is_empty()); // (YouTube refused: the songs pressed before that wait with it)
                        }
                        if busy && site(&job.t).is_some() {
                            // (its site's others in line wait with it: none of them is asked meanwhile)
                            let (held, on): (VecDeque<Job>, _) = std::mem::take(&mut s.queue).into_iter().partition(|j| site(&j.t) == site(&job.t) || site(&j.t).is_some() && rests(j));
                            s.queue = on;
                            s.waiting.extend(held.into_iter().map(|j| Job { busy: true, again: true, ..j }));
                        }
                        s.waiting.push(Job { many: job.t.ep.is_empty(), busy, words: job.words.filter(Option::is_some), ..job }); // (no lyrics found says little with no internet: looked for again)
                    }
                    End::Failed(why) => {
                        s.last = format!("{title} failed: {why}");
                        if !job.upgrade {
                            // (not tried by itself again: FAILS — unless it was the device that was full)
                            if why != "the device is full" {
                                s.fails.insert(job.t.id.clone());
                            }
                            s.failed.push((title, why)); // (saved again and failed: its old copy's still there, as the page leaves it)
                            self.saved_keep();
                        }
                    }
                    End::Stopped => {}
                }
                self.saved_idle();
                self.saved_pump();
                self.keep_pace(); // (what YouTube was asked, or its refusal: the app started again goes on from there)
            }
            Msg::Lyrics(id, found) => {
                let s = &mut self.saved;
                s.asked.remove(&id);
                // (nobody answered: still to come — Msg::Minute, and at the next start)
                let Some(found) = found else {
                    if !net::offline() && !net::nothing() {
                        *s.mute.entry(id).or_default() += 1;
                        if self.t >= s.lull.0 {
                            s.lull = (self.t + f64::from(60u32 << s.lull.1.min(6)), s.lull.1 + 1);
                        }
                    }
                    return;
                };
                s.lull = (0., 0);
                if let Some(j) = s.cur.iter_mut().find(|j| j.lyrics && j.t.id == id) {
                    j.words = Some(found); // (its sound's still coming: beside it once it's here)
                } else if let Some(k) = s.list.iter_mut().find(|k| k.due && k.t.id == id) {
                    k.due = false;
                    if let Some(l) = found {
                        let _ = std::fs::write(s.dir.join(format!("{}.lyrics", name_of(&id))), l);
                    }
                    // (its mark alone taken off, where it's kept: saved_keep writes every song's down anew)
                    self.store.edit(KEPT, |v| {
                        if let Some(k) = v.as_array_mut().into_iter().flatten().find(|k| k["track"]["trackId"] == id.as_str()).and_then(Value::as_object_mut) {
                            k.remove(DUE);
                        }
                    });
                }
                self.saved_lyrics();
            }
            Msg::Sure => self.saved_pump(),
            Msg::Minute => {
                self.saved_lyrics(); // (those the internet was away for)
                // (nothing's waiting but for its own busy site: that holds no liked song up, nor do they hold it up)
                let busy = self.saved.waiting.iter().all(|j| j.busy);
                if busy {
                    self.saved_liked();
                }
                let s = &mut self.saved;
                // (what waits for the internet, or for YouTube once it has rested after a refusal — nothing is asked of it
                // meanwhile: one of them tried — if it comes, the rest follow)
                let room = net::room_in().is_none();
                if let Some(i) = s.waiting.iter().position(|j| !j.busy && (room || !j.many)).filter(|_| s.queue.is_empty() && s.cur.is_empty()) {
                    let j = s.waiting.remove(i);
                    s.queue.push_back(Job { again: true, ..j });
                }
                // (those whose own site was busy go on once its rest is over, whatever else is coming: one of each site's — if it
                // comes, the rest follow (place). A song's, that Audius refused: from YouTube, at once)
                let mut shut: HashSet<String> = s.waiting.iter().filter(|j| j.busy && rests(j)).filter_map(|j| site(&j.t)).collect();
                let over: Vec<Job> = s.waiting.extract_if(.., |j| j.busy && site(&j.t).is_none_or(|x| shut.insert(x))).collect();
                over.into_iter().rev().for_each(|j| s.queue.push_front(Job { again: true, ..j }));
                if !s.queue.is_empty() {
                    self.saved_pump(); // (those that waited for room in YouTube's hour, too)
                }
            }
            Msg::Copies(same) => {
                // (each copy's songs play the file kept from now on, and the copy goes — only while both are still as the
                // look found them: listed, there, the same size)
                let s = &mut self.saved;
                let (mut n, mut freed) = (0, 0);
                for (copy, keep) in same {
                    let len = |f: &str| std::fs::metadata(s.dir.join(f)).map(|m| m.len()).ok();
                    let size = len(&copy);
                    if size.is_none() || size != len(&keep) || !s.list.iter().any(|k| k.file == keep) || std::fs::remove_file(s.dir.join(&copy)).is_err() {
                        continue;
                    }
                    for k in s.list.iter_mut().filter(|k| k.file == copy) {
                        k.file = keep.clone();
                    }
                    (n, freed) = (n + 1, freed + size.unwrap_or(0));
                }
                if n > 0 {
                    s.last = format!("{n} copies tidied | {}", mb(freed));
                    self.saved_keep();
                }
            }
        }
    }

    // songs put in line to be saved, each with its lyrics or not — those that aren't here yet and aren't on their way,
    // none twice; the names of those that were (also the current app's own still to come, taken over: takeover.rs).
    // pressed: just now, not left by a run before
    pub(crate) fn saved_queue(&mut self, songs: Vec<(Track, bool)>, pressed: bool) -> Vec<String> {
        let s = &mut self.saved;
        let mut seen: HashSet<String> = s.jobs().map(|(_, j)| j.t.id.clone()).collect();
        let (mut fresh, mut found, many) = (Vec::new(), false, !pressed || songs.len() > 5);
        for (t, lyrics) in songs {
            // (a song file is on this device already; a concert kept for streaming only is never saved)
            if t.src.is_empty() && !t.no_save && !t.id.is_empty() && !s.ids.contains(&t.id) && seen.insert(t.id.clone()) {
                if let Some(k) = here(&s.dir, &t) {
                    let due = lyrics && t.ep.is_empty() && !s.dir.join(format!("{}.lyrics", name_of(&t.id))).is_file();
                    s.ids.insert(t.id);
                    s.list.insert(0, Kept { due, ..k });
                    found = true;
                    continue;
                }
                s.tries += 1;
                s.mute.remove(&t.id); // (its lyrics looked for afresh)
                fresh.push(t.title.clone());
                let song = t.ep.is_empty(); // (an episode has no lyrics, and asks nothing of YouTube)
                s.queue.push_back(Job { n: s.tries, t, got: Default::default(), stop: Default::default(), on: Default::default(), again: false, lyrics: lyrics && song, words: None, upgrade: false, many: many && song, busy: false });
            }
        }
        if found {
            self.saved_keep();
        }
        self.saved_pump();
        fresh
    }

    // the page's saveChoice: its question by the button pressed — a song's options' by theirs, in their place
    fn saved_ask(&mut self, ctx: &egui::Context, songs: Vec<Track>) {
        // (while it's read: what the first songs' downloads ask before anything else — fetch; not for your own files, an
        // episode, or a song that can't be saved)
        for t in songs.iter().filter(|t| t.src.is_empty() && t.ep.is_empty() && !t.no_save && !self.saved.ids.contains(&t.id)).take(AT_ONCE).cloned() {
            std::thread::spawn(move || (crate::ahead::audius_for(&t), crate::can_play()));
        }
        let back = self.menu.take();
        let by = back.as_ref().map(|m| Rect::from_min_size(pos2(m.by[0], m.by[1]), vec2(m.by[2], m.by[3])));
        let by = by.or_else(|| ctx.interaction_snapshot(|i| i.clicked).and_then(|id| ctx.read_response(id)).map(|r| r.rect));
        // (a test's press: at the window's top middle)
        let by = by.unwrap_or_else(|| Rect::from_center_size(pos2(ctx.input(|i| i.content_rect()).center().x, 120.), egui::Vec2::ZERO));
        self.saved.ask = Some(Ask { songs, by, back });
    }

    // the page's Save again, better quality: a song saved the old way, put in line as a new one is (fetch: the app's real
    // download, never a recording), with its lyrics if it kept them; its old copy plays till the new one is whole
    fn saved_again(&mut self, id: &str, pressed: bool) -> Option<String> {
        let s = &mut self.saved;
        let k = s.list.iter().find(|k| k.t.id == id && k.old)?;
        if s.job(id).is_some() {
            return None;
        }
        let (t, lyrics) = (k.t.clone(), k.due || s.dir.join(format!("{}.lyrics", name_of(id))).is_file());
        s.tries += 1;
        let title = t.title.clone();
        s.queue.push_back(Job { n: s.tries, t, got: Default::default(), stop: Default::default(), on: Default::default(), again: false, lyrics, words: None, upgrade: true, many: !pressed, busy: false });
        self.saved_pump();
        Some(title)
    }

    // the page's saveOffline
    fn saved_save(&mut self, songs: Vec<Track>, lyrics: bool) {
        let fresh = self.saved_queue(songs.into_iter().map(|t| (t, lyrics)).collect(), true);
        self.say(match fresh.as_slice() {
            [] => "Already saved".to_string(),
            [one] => format!("Downloading {one}"),
            all => format!("Downloading {} songs", all.len()),
        });
    }

    // the page's pumpDl: three at once, each on a thread of its own — and the next ones looked up meanwhile (AHEAD), once
    // their streams are sure to come; what's still to come is kept for the next start
    fn saved_pump(&mut self) {
        if !self.about_agreed() {
            return; // (nothing's asked of anyone before the terms are agreed to: saved_agreed)
        }
        if !self.saved.swept && !self.saved.queue.is_empty() {
            // (what a run before left half-written — it closed mid-way: a song's still to come is carried on from it
            // (whole's left_of), the rest deleted)
            self.saved.swept = true;
            let coming: HashSet<String> = self.saved.jobs().map(|(_, j)| name_of(&j.t.id)).collect();
            for f in std::fs::read_dir(&self.saved.dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "part")) {
                let left = left_of(&f);
                let name = left.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                let song = name.split('.').next().is_some_and(|n| coming.contains(n)) && !name.contains(".cover.");
                if !song || (left != f && std::fs::rename(&f, &left).is_err()) {
                    let _ = std::fs::remove_file(f);
                }
            }
        }
        // (the uploads saved here: one saved for another song too isn't downloaded again — fetch)
        let have: Arc<Vec<(String, String, f64)>> = Arc::new(self.saved.list.iter().filter(|k| !k.old && !k.vid.is_empty()).map(|k| (k.vid.clone(), k.file.clone(), k.dur)).collect());
        if self.saved.cur.is_empty() {
            self.saved.line.sure.store(false, Relaxed);
        }
        let most = AT_ONCE + if self.saved.line.sure.load(Relaxed) { AHEAD } else { 0 };
        while self.saved.cur.len() < most {
            // (the hour full, or YouTube resting: one of a long list waits — it would be refused, and so would what's played —
            // and a song or a few pressed since go at once)
            let i = if net::room_in().is_none() { Some(0) } else { self.saved.queue.iter().position(|j| !j.many) };
            let Some(job) = i.and_then(|i| self.saved.queue.remove(i)) else { break };
            self.saved.held = false;
            let (tx, ctx, t, dir, n, got, again) = (self.tx.clone(), self.ctx.clone(), job.t.clone(), self.saved.dir.clone(), job.n, job.got.clone(), job.again);
            let seat = Seat { line: self.saved.line.clone(), n, stop: job.stop.clone(), on: job.on.clone() };
            let known = self.uploads.get(&t.id).cloned().unwrap_or_default();
            let video = (self.store.get(VIDEOS) == "On").then(|| self.mv_height()); // (Download music videos: at Video quality's size)
            let have = if job.upgrade { Arc::default() } else { have.clone() }; // (saved again, better quality: downloaded)
            self.saved.cur.push(job);
            std::thread::spawn(move || {
                let pic: OnceCell<std::sync::mpsc::Receiver<Option<Vec<u8>>>> = OnceCell::new();
                let came = |at: u64, all: u64| {
                    got.store((at * 1000 / all) as u32, Relaxed);
                    if at >= all && video.is_none() {
                        seat.line.leave(&seat.on); // (the next song's bytes; its video, saved with it, comes in its place too)
                    }
                    if (1..all).contains(&at) {
                        // (its cover asked for as it comes, on a thread of its own)
                        pic.get_or_init(|| {
                            let (tx, rx) = std::sync::mpsc::channel();
                            let t = t.clone();
                            std::thread::spawn(move || tx.send(cover_of(&t)));
                            rx
                        });
                    }
                    if (at > PART || at >= all) && !seat.line.sure.swap(true, Relaxed) {
                        let _ = tx.send(crate::Msg::Saved(Msg::Sure));
                        ctx.request_repaint();
                    }
                    if at < all {
                        seat.give_way();
                    }
                };
                let song = || fetch(&t, &known, &dir, &seat, &came, video, &have);
                let mut end = if again { net::behind(song) } else { net::saving(song) };
                if let End::Whole { cover, .. } | End::Same { cover, .. } = &mut end {
                    // (one that hasn't come 8 s after its song won't: saved without it)
                    let b = pic.into_inner().map_or_else(|| cover_of(&t), |p| p.recv_timeout(Duration::from_secs(8)).ok().flatten());
                    let to = dir.join(format!("{}.cover.{n}.part", name_of(&t.id)));
                    *cover = b.filter(|b| std::fs::write(&to, b).is_ok()).map(|_| to);
                }
                let _ = tx.send(crate::Msg::Saved(Msg::Done(n, end)));
                ctx.request_repaint();
            });
        }
        net::LEAVE.store(if self.saved.queue.is_empty() { 0 } else { 2 }, Relaxed); // (what one song asks: its search, its address)
        self.saved_lyrics();
        self.saved_left();
        if self.saved.cur.is_empty() && !self.saved.queue.is_empty() {
            net::leave_room(); // (the lookups, which take every turn that comes free, leave them some)
            if !std::mem::replace(&mut self.saved.held, true) {
                self.say(if net::resting() { "YouTube is slowing this connection down: the rest follow by themselves while the app is open" } else { "NetherFlow spaces its requests to YouTube: the rest follow by themselves while it's open" });
            }
        }
    }

    // what's still to come, kept for the next start — a song that came, or was stopped: its record alone taken out (thousands
    // of them written anew at each song held the window up)
    fn saved_left(&mut self) {
        let now: Vec<u64> = self.saved.jobs().map(|(_, j)| j.n).collect();
        let was = std::mem::replace(&mut self.saved.left, now.clone());
        match stay(&was, &now) {
            Some(stays) if !now.is_empty() => {
                if stays.contains(&false) {
                    let mut stays = stays.into_iter();
                    self.store.edit(PENDING, |v| {
                        if let Some(a) = v.as_array_mut() {
                            a.retain(|_| stays.next() != Some(false));
                        }
                    });
                }
            }
            _ => {
                let left: Vec<Value> = self.saved.jobs().map(|(_, j)| pending_json(j)).collect();
                self.store.set(PENDING, if left.is_empty() { Value::Null } else { Value::Array(left) });
            }
        }
    }

    /// Each frame: a song just pressed has the line to itself till it's heard (its clock goes on), for 3 s at most — the songs
    /// coming here ask for no more bytes meanwhile (give_way).
    pub fn saved_tick(&mut self) {
        let (at, s) = (self.eng.p[0].t, &mut self.saved);
        if s.loaded.0 != self.load {
            s.loaded = (self.load, at);
            s.line.till.store(crate::epoch_ms() as u64 + 3000, Relaxed);
        } else if at != s.loaded.1 || !self.playing {
            s.line.till.store(0, Relaxed);
        }
    }

    /// The terms agreed to: what a run before left to save goes on.
    pub fn saved_agreed(&mut self) {
        self.saved_pump();
        self.saved_lyrics();
    }

    // the lyrics still to find of songs that are here or coming, three songs' at a time (one tried again by itself: once it's
    // here, not at every try). Nothing waits for them: they join their song when they come (Msg::Lyrics)
    fn saved_lyrics(&mut self) {
        if !self.about_agreed() {
            return;
        }
        let s = &mut self.saved;
        while s.asked.len() < AT_ONCE && !net::offline() && !crate::lyrics::rests() {
            let coming = s.cur.iter().filter(|j| j.lyrics && !j.again && j.words.is_none()).map(|j| &j.t);
            let mute = |t: &Track| s.mute.get(&t.id).copied().unwrap_or(0);
            let Some(t) = s.list.iter().rev().filter(|k| k.due).map(|k| &k.t).chain(coming).filter(|t| !s.asked.contains(&t.id) && mute(t) < 5).min_by_key(|t| mute(t)).cloned() else { return };
            let again = mute(&t) > 0;
            if again && (self.t < s.lull.0 || !s.asked.is_empty() || crate::lyrics::words_rest()) {
                return;
            }
            s.asked.insert(t.id.clone());
            let upload = self.uploads.get(&t.id).and_then(|y| y.first()).map_or(String::new(), |y| y.title.clone());
            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                let look = || std::panic::catch_unwind(|| crate::lyrics::to_keep(&t, &upload)).unwrap_or(Some(None));
                let found = if again { net::behind(look) } else { look() };
                let _ = tx.send(crate::Msg::Saved(Msg::Lyrics(t.id, found)));
                ctx.request_repaint();
            });
        }
    }

    // nothing more is coming: how the batch went, said once — and what waits for the internet
    fn saved_idle(&mut self) {
        let s = &mut self.saved;
        if !s.cur.is_empty() || !s.queue.is_empty() {
            return;
        }
        let (done, failed, waiting) = (std::mem::take(&mut s.done), std::mem::take(&mut s.failed), s.waiting.len());
        let (busy, song, news) = (s.waiting.iter().all(|j| j.busy), s.waiting.iter().any(|j| !j.busy && j.many), std::mem::take(&mut s.news));
        if let Some(words) = how_it_went(&done, &failed) {
            self.say(words);
        }
        if waiting > 0 && news {
            let (them, by, its) = if waiting > 1 { (format!("{waiting} downloads carry"), "themselves", "Their") } else { ("the download carries".to_string(), "itself", "Its") };
            self.say(if busy { format!("{its} site is busy just now: {them} on by {by}") } else if song && net::room_in().is_some() { format!("YouTube is slowing this connection down: {them} on by {by}") } else if no_net() { format!("No internet: {them} on when it's back") } else { format!("No answer yet: {them} on by {by}") });
        }
    }

    // the page's cancelSave: not saved after all (one coming now is stopped where it is)
    fn saved_cancel(&mut self, ids: HashSet<String>) {
        let s = &mut self.saved;
        s.queue.retain(|j| !ids.contains(&j.t.id));
        s.waiting.retain(|j| !ids.contains(&j.t.id));
        s.cur.retain(|j| {
            let stop = ids.contains(&j.t.id);
            j.stop.store(stop, Relaxed);
            if stop {
                s.line.leave(&j.on);
            }
            !stop
        });
        // (what one had left to carry on from goes with it)
        let names: HashSet<String> = ids.iter().map(|id| name_of(id)).collect();
        for f in std::fs::read_dir(&s.dir).into_iter().flatten().flatten().map(|e| e.path()) {
            let name = f.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
            if name.ends_with(".part") && name.split('.').next().is_some_and(|n| names.contains(n)) {
                let _ = std::fs::remove_file(f);
            }
        }
        self.saved_idle();
        self.saved_pump();
    }

    // the page's removeSaved
    fn saved_remove(&mut self, id: &str) {
        if self.saved.job(id).is_some() {
            self.saved_cancel(HashSet::from([id.to_string()])); // (being saved again: stopped, or it would come back)
        }
        let s = &mut self.saved;
        let Some(i) = s.list.iter().position(|k| k.t.id == id) else { return };
        let k = s.list.remove(i);
        s.ids.remove(id);
        if !s.list.iter().any(|o| o.file == k.file) {
            let _ = std::fs::remove_file(s.dir.join(&k.file)); // (another of its songs plays the same file: kept for that one)
        }
        if let Some(m) = &k.mv {
            let _ = std::fs::remove_file(s.dir.join(&m.file)); // (its video, saved with it)
        }
        let _ = std::fs::remove_file(s.dir.join(format!("{}.cover", name_of(id))));
        let _ = std::fs::remove_file(s.dir.join(format!("{}.lyrics", name_of(id))));
        s.last = format!("{} removed", k.t.title);
        self.saved_keep();
        self.say("Download removed");
    }

    // the song just come here (place) written down, an old copy's record gone: as saved_keep writes them all
    fn saved_new(&mut self) {
        let Some((id, new)) = self.saved.list.first().map(|k| (k.t.id.clone(), kept_json(k))) else { return };
        self.store.edit(KEPT, |v| {
            let old = std::mem::take(v);
            let old = if let Value::Array(a) = old { a } else { Vec::new() };
            *v = std::iter::once(new).chain(old.into_iter().filter(|k| k["track"]["trackId"] != id.as_str())).collect();
        });
        self.saved_fails();
    }

    fn saved_keep(&mut self) {
        let list: Vec<Value> = self.saved.list.iter().map(kept_json).collect();
        self.store.set(KEPT, if list.is_empty() { Value::Null } else { Value::Array(list) });
        self.saved_fails();
    }

    fn saved_fails(&mut self) {
        // (those that couldn't be saved, of the liked songs still liked and not saved since)
        let liked: HashSet<&str> = self.lib.liked.iter().map(|t| t.id.as_str()).collect();
        let mut fails: Vec<&String> = self.saved.fails.iter().filter(|id| liked.contains(id.as_str()) && !self.saved.ids.contains(*id)).collect();
        fails.sort();
        self.store.set(FAILS, if fails.is_empty() { Value::Null } else { json!(fails) });
    }

    // the saved songs' copies of one another, looked for on a thread of their own as the app starts (copies)
    fn saved_tidy(&mut self) {
        let files: Vec<(String, String)> = self.saved.list.iter().filter(|k| !k.old).map(|k| (k.vid.clone(), k.file.clone())).collect();
        let (dir, tx, ctx) = (self.saved.dir.clone(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let same = copies(&dir, &files);
            if !same.is_empty() && tx.send(crate::Msg::Saved(Msg::Copies(same))).is_ok() {
                ctx.request_repaint();
            }
        });
    }

    // the page's autoSaveLiked: a few liked songs at a time, when nothing else is coming or waiting its turn (and there's
    // an internet)
    fn saved_liked(&mut self) {
        let s = &self.saved;
        if self.store.get(LIKED) != "On" || !self.about_agreed() || crate::phone::metered() || !net::on() || !net::room() || !s.cur.is_empty() || !s.queue.is_empty() {
            return;
        }
        let next: Vec<Track> = self.lib.liked.iter().filter(|t| t.src.is_empty() && !s.ids.contains(&t.id) && !s.liked_tried.contains(&t.id) && !s.fails.contains(&t.id)).take(3).cloned().collect();
        if !next.is_empty() {
            self.saved.liked_tried.extend(next.iter().map(|t| t.id.clone()));
            self.saved_save(next, true);
        }
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it.
    pub fn saved_song(&mut self, t: &Track, _at: f64) {
        if !t.src.is_empty() || !self.saved.ids.contains(&t.id) {
            return;
        }
        if self.saved_file(t).is_some() {
            if t.ep.is_empty() {
                self.status = "◆ saved on this device".into(); // (an episode's own says so: shows.rs)
            }
        } else if !self.saved_here(t) {
            // (its file is gone — cleared by hand: forgotten, and it streams, as the page plays one whose storage was cleared;
            // its music video's file with it, else left there uncounted)
            if let Some(m) = self.saved.list.iter().find(|k| k.t.id == t.id).and_then(|k| k.mv.as_ref()) {
                let _ = std::fs::remove_file(self.saved.dir.join(&m.file));
            }
            self.saved.list.retain(|k| k.t.id != t.id);
            self.saved.ids.remove(&t.id);
            self.saved_keep();
        }
    }

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn saved_row(&self, label: &str) -> Option<String> {
        match label {
            "Liked songs offline" => Some(if self.store.get(LIKED) == "On" { "On" } else { "Off" }.to_string()),
            "Download music videos" if cfg!(any(windows, target_os = "linux", target_os = "android")) => Some(if self.store.get(VIDEOS) == "On" { "On" } else { "Off" }.to_string()),
            _ => None,
        }
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn saved_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        if label == "Download music videos" && cfg!(any(windows, target_os = "linux", target_os = "android")) {
            self.store.set(VIDEOS, if v == "On" { "On" } else { "" }); // (the songs downloaded from now on)
            return true;
        }
        if label != "Liked songs offline" {
            return false;
        }
        self.store.set(LIKED, if v == "On" { "On" } else { "" });
        self.saved_liked();
        true
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    /// save:n (Search's nth song, with its lyrics), saveall (the list open: its question) and stopsave, withlyrics and
    /// nolyrics (the question's answers), unsave:n (the nth saved song) or unsave:Name (the saved song of that name),
    /// saved (its page), saveagain:Name (the saved song of that name, saved the old way: Save again, better quality),
    /// minute (the once-a-minute look, now).
    pub fn saved_named(&self, name: &str, arg: &str) -> Option<Act> {
        let n = arg.parse::<usize>().unwrap_or(0);
        Some(match name {
            "save" => Act::Save(vec![self.finder.res.as_ref()?.list.get(n)?.clone()]),
            "saveall" => Act::SaveAll(self.page.clone()?),
            "withlyrics" | "nolyrics" => Act::Lyrics(name == "withlyrics"),
            "stopsave" => Act::StopAll(self.page.clone()?),
            "unsave" => Act::Remove(if arg.parse::<usize>().is_ok() { self.saved.list.get(n) } else { self.saved.list.iter().find(|k| k.t.title == arg) }?.t.id.clone()),
            "saved" => Act::Open,
            "minute" => Act::Minute,
            "saveagain" => Act::Again(self.saved.list.iter().find(|k| k.t.title == arg)?.t.id.clone()),
            _ => return None,
        })
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn saved_log(&self) -> Vec<String> {
        let s = &self.saved;
        // (its question open: for how many songs, by which button, whether Back goes to a song's options)
        let ask = s.ask.as_ref().map(|a| format!("   saved ask {} songs | by {:.0},{:.0} | back {}", a.songs.len(), a.by.center().x, a.by.center().y, a.back.is_some()));
        if s.list.is_empty() && s.last.is_empty() && s.jobs().next().is_none() {
            return ask.into_iter().collect();
        }
        // (a list's page open: what its Download all button says)
        let all = self.page.as_ref().filter(|v| matches!(v, View::Liked | View::Playlist(_))).map_or(String::new(), |v| format!(" | button {}", self.saved_all(v, &self.list_of(v)).0));
        let n = |k: u8| s.jobs().filter(|j| j.0 == k).count();
        let line = format!("   saved {} | {} | downloading {} | queued {} | waiting {}{all}", s.list.len(), if s.last.is_empty() { "-" } else { &s.last }, n(0), n(1), n(2));
        std::iter::once(line).chain(ask).collect()
    }

    // a song's copy saved on this device, its file there
    fn copy_of(&self, t: &Track) -> Option<(&Kept, String)> {
        if !self.saved.ids.contains(&t.id) {
            return None;
        }
        let k = self.saved.list.iter().find(|k| k.t.id == t.id)?;
        let f = self.saved.dir.join(&k.file);
        f.is_file().then(|| (k, f.to_string_lossy().into_owned()))
    }

    /// A song's saved on this device: the song itself, or a copy that isn't (what plays: saved_file).
    pub fn saved_here(&self, t: &Track) -> bool {
        self.copy_of(t).is_some()
    }

    /// A found song's own file on this device, where it has been saved (None: it streams). Asked before a stream is.
    pub fn saved_file(&self, t: &Track) -> Option<String> {
        // (a copy that isn't the song: the song itself streams while there's an internet)
        self.copy_of(t).filter(|(k, _)| !k.wrong() || net::offline()).map(|x| x.1)
    }

    /// A saved song's music video, saved with it, where its file is here (None: none, or gone): extreme/mv.rs plays it.
    pub fn saved_mv(&self, t: &Track) -> Option<(String, Mv)> {
        let m = self.saved.list.iter().find(|k| k.t.id == t.id)?.mv.clone()?;
        let f = self.saved.dir.join(&m.file);
        f.is_file().then(|| (f.to_string_lossy().into_owned(), m))
    }

    /// A song saved here: the upload its copy is of ("" not one of YouTube's) and its length (the lyrics part: YouTube
    /// Music's lyrics of it, for that length). None: not saved here.
    pub fn saved_upload(&self, t: &Track) -> Option<(String, f64)> {
        self.saved_file(t)?;
        self.saved.list.iter().find(|k| k.t.id == t.id).map(|k| (k.vid.clone(), k.dur))
    }

    /// What the lyrics' Sync is kept under for a song played from its saved copy (the page's rec.offKey || rec.ytId):
    /// Audius's track, else its upload; "" for none.
    pub fn saved_off(&self, t: &Track) -> String {
        self.saved.list.iter().find(|k| k.t.id == t.id).map(|k| if k.off.is_empty() { k.vid.clone() } else { k.off.clone() }).unwrap_or_default()
    }

    /// (takeover.rs) A song the current app saved, kept here as if saved here: its file (and cover) moved in under this
    /// app's name for it, in its place by when it was saved. False: not one this app keeps (or here already).
    #[allow(clippy::too_many_arguments)]
    pub fn saved_take(&mut self, t: Track, file: &Path, ext: &str, cover: Option<&Path>, vid: String, dur: f64, at: u64, old: bool) -> bool {
        let kinds = kinds_of(&t);
        if !t.src.is_empty() || t.id.is_empty() || self.saved.ids.contains(&t.id) || !kinds.contains(&ext) {
            return false;
        }
        let (dir, name) = (self.saved.dir.clone(), name_of(&t.id));
        let _ = std::fs::create_dir_all(&dir);
        let moved = |a: &Path, b: &Path| std::fs::rename(a, b).is_ok() || std::fs::copy(a, b).is_ok();
        let to = format!("{name}.{ext}");
        if !moved(file, &dir.join(&to)) {
            return false;
        }
        if let Some(c) = cover {
            moved(c, &dir.join(format!("{name}.cover")));
        }
        let size = [dir.join(&to), dir.join(format!("{name}.cover"))].iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum();
        self.saved.ids.insert(t.id.clone());
        let i = self.saved.list.iter().position(|k| k.at < at).unwrap_or(self.saved.list.len());
        // (the current app's record's offKey isn't brought over: an Audius song of its keeps no Sync here)
        self.saved.list.insert(i, Kept { t, file: to, size, at, vid, off: String::new(), dur, mv: None, old, due: false });
        self.saved_keep();
        true
    }

    /// The saved songs, as their page lists them (View::Saved: drawn by pages.rs as Liked songs is).
    pub fn saved_list(&self) -> Vec<Track> {
        self.saved.list.iter().map(|k| k.t.clone()).collect()
    }

    /// Whether `l` is that list as it stands (nothing copied: main.rs asks it every frame its page shows).
    pub fn saved_is(&self, l: &[Track]) -> bool {
        l.len() == self.saved.list.len() && l.iter().zip(&self.saved.list).all(|(t, k)| *t == k.t)
    }

    /// How many songs are saved here; and the line under the library's Downloads tile ("3 songs · 12 MB").
    pub fn saved_n(&self) -> usize {
        self.saved.list.len()
    }
    pub fn saved_sub(&self) -> String {
        let n = self.saved_n();
        format!("{}{}", crate::ui::many(n, "song"), if n > 0 { format!(" | {}", self.saved_mb()) } else { String::new() })
    }
    /// What they take on this device, as the page says it ("12 MB").
    pub fn saved_mb(&self) -> String {
        // (counted again only when the list has changed: its page asks every frame)
        thread_local!(static MB: std::cell::RefCell<(Option<u64>, String)> = const { std::cell::RefCell::new((None, String::new())) });
        let rev = Some(self.store.rev(KEPT)).filter(|_| !self.saved.list.is_empty());
        if let Some(s) = MB.with_borrow(|m| (m.0.is_some() && m.0 == rev).then(|| m.1.clone())) {
            return s;
        }
        // (a file two songs play, counted once)
        let mut files = std::collections::HashMap::new();
        for k in &self.saved.list {
            let n = files.entry(k.file.as_str()).or_insert(0);
            *n = k.size.max(*n);
        }
        let s = mb(files.values().sum());
        MB.set((rev, s.clone()));
        s
    }

    /// A song's options (the three dots): this part's entries, added to `items` (icon, words, what's at the right, press).
    pub fn saved_menu(&self, t: &Track, items: &mut Vec<(&'static icons::Icon, String, String, crate::Act)>) {
        if !t.src.is_empty() || t.no_save {
            return; // (a song file: it's on this device already; a concert kept for streaming only: never saved)
        }
        let s = &self.saved;
        let press = crate::Act::Saved;
        let job = s.job(&t.id).map(|(k, j)| match k {
            0 => ("Downloading…", pct(&j.t, j.got.load(Relaxed))),
            1 => ("Waiting to download", String::new()),
            _ => (waits_for(j.busy, j.many), String::new()),
        });
        if s.ids.contains(&t.id) {
            if let Some((words, far)) = job {
                items.push((&icons::DOWN, words.into(), far, press(Act::Nothing))); // (saved again: how far)
            } else if s.list.iter().any(|k| k.t.id == t.id && k.old) {
                items.push((&icons::DOWN, "Save again, better quality".into(), String::new(), press(Act::Again(t.id.clone()))));
            }
            items.push((&icons::X, "Remove download".into(), String::new(), press(Act::Remove(t.id.clone()))));
        } else if let Some((words, far)) = job {
            items.push((&icons::DOWN, words.into(), far, press(Act::Nothing)));
            items.push((&icons::X, "Cancel saving".into(), String::new(), press(Act::Cancel(t.id.clone()))));
        } else {
            items.push((&icons::DOWN, "Save for offline".into(), "›".into(), press(Act::Ask(vec![t.clone()]))));
        }
    }

    /// Save for offline's question, for the phone's sheet: Some when it's open, with the options it came from.
    pub(crate) fn saved_asking(&self) -> Option<Option<crate::Menu>> {
        self.saved.ask.as_ref().map(|a| a.back.clone())
    }
    pub(crate) fn saved_ask_shut(&mut self) {
        self.saved.ask = None;
    }

    /// Save for offline's question, by the button that asked it (the page's saveChoice in its showMenu, drawn as a song's
    /// options are — pages.rs): Back (when it came from a song's options), With lyrics and Without lyrics, each with its
    /// note. Pressed anywhere else, or Esc: shut.
    pub fn saved_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        if self.menu.is_some() {
            self.saved.ask = None; // (a song's options opened: one menu at a time, as the page's)
        }
        let Some((by, back)) = self.saved.ask.as_ref().map(|a| (a.by, a.back.clone())) else { return };
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        let mw = (w - 16.).min(300.);
        let notes = NOTES.map(|n| txt(n, 10.5, Fam::Mono, th.ink(0.5)).ls(0.02).lh(16.8).wrap(mw - 16. - 50.).galley(&c.p));
        // (its rows: an item 37.6 tall, a note under it — 2 above, 8 below —, 2 between each)
        let mut rows: Vec<(&'static icons::Icon, &str, Option<Arc<egui::Galley>>, crate::Act)> = Vec::new();
        if let Some(m) = back {
            rows.push((&icons::BACK, "Back", None, crate::Act::SongMenu(m)));
        }
        let [with, without] = notes;
        rows.push((&LINES, "With lyrics", Some(with), crate::Act::Saved(Act::Lyrics(true))));
        rows.push((&icons::NOTE, "Without lyrics", Some(without), crate::Act::Saved(Act::Lyrics(false))));
        let mh = 16. - 2. + rows.iter().map(|r| 39.6 + r.2.as_ref().map_or(0., |g| 2. + g.size().y + 8. + 2.)).sum::<f32>();
        let left = (by.right() - mw).min(w - mw - 8.).max(8.);
        let top = if by.bottom() + 6. + mh <= h - 8. { by.bottom() + 6. } else { (by.top() - 6. - mh).max(8.) };
        let r = Rect::from_min_size(pos2(left, top), vec2(mw, mh));
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if esc || ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }).is_some_and(|at| !r.contains(at) && !by.contains(at)) {
            self.saved.ask = None;
            return;
        }
        let p = c.p.clone(); // (it comes in as one layer: smooth.rs)
        if !crate::themes::look::frost(c, &p, r, 16., 1.) {
            crate::pages::shadow(&p, r, 16., 30., 80., 0.6);
            p.rect_filled(r, 16., fade(th.bg, 0.96));
            p.rect_stroke(r, 16., Stroke::new(1., th.hair()), egui::StrokeKind::Inside);
        }
        let ui = &mut self.kbd_modal(ui, "save-ask"); // (the keys in with it, to its first choice, and back on its button as it shuts: kbd.rs)
        ui.interact(r, egui::Id::unique("save-ask"), egui::Sense::CLICK | egui::Sense::DRAG); // (nothing under it takes its presses)
        let mut y = r.top() + 8.;
        for (i, (ic, words, note, act)) in rows.into_iter().enumerate() {
            let ir = Rect::from_min_size(pos2(r.left() + 8., y), vec2(mw - 16., 37.6));
            y += 39.6;
            let hr = ui::hit(ui, &format!("save-ask{i}"), ir, words);
            let on = ctx.animate_bool_with_time(egui::Id::unique(("save-ask-h", i)), hr.hovered(), crate::cursor::secs(0.2));
            let ink = crate::pages::menu_row(&p, &th, ir, on);
            self.icons.paint(&p, ic, pos2(ir.left() + 19., ir.center().y), 16., ink);
            txt(words, 11., Fam::Mono, th.ink).max(ir.width() - 50.).paint(&p, pos2(ir.left() + 40., ir.center().y), Align2::LEFT_CENTER);
            if let Some(g) = note {
                let gh = g.size().y;
                p.galley(pos2(ir.left() + 40., y + 2.), g, th.ink(0.5));
                y += 2. + gh + 8. + 2.;
            }
            if hr.clicked() {
                self.saved.ask = self.saved.ask.take().filter(|_| matches!(act, crate::Act::Saved(_))); // (Back: shut, the song's options in its place)
                acts.push(act);
            }
        }
    }

    /// An episode row's save button (shows.rs, the page's epRow): while it downloads, how far (a press stops it); once
    /// saved here, a tick (a press removes it); else the arrow (a press saves it).
    pub fn saved_button(&self, t: &Track) -> (Option<String>, bool, crate::Act) {
        let s = &self.saved;
        if let Some((_, j)) = s.job(&t.id) {
            let far = pct(&j.t, j.got.load(Relaxed));
            return (Some(if far.is_empty() { "…".into() } else { far }), false, crate::Act::Saved(Act::Cancel(t.id.clone())));
        }
        let kept = s.ids.contains(&t.id);
        (None, kept, crate::Act::Saved(if kept { Act::Remove(t.id.clone()) } else { Act::Save(vec![t.clone()]) }))
    }

    /// A list's Download all button (pages.rs): its words — how far it's got — its press, and, while some of its songs
    /// are on their way, Stop's.
    pub fn saved_all(&self, v: &View, songs: &[Track]) -> (String, crate::Act, Option<crate::Act>) {
        let s = &self.saved;
        let on_way: HashSet<&str> = s.jobs().map(|(_, j)| j.t.id.as_str()).collect();
        let done = songs.iter().filter(|t| !t.src.is_empty() || s.ids.contains(&t.id)).count();
        let going = songs.iter().filter(|t| on_way.contains(t.id.as_str())).count();
        let press = if done + going < songs.len() { Act::SaveAll(v.clone()) } else { Act::Nothing };
        (all_words(songs.len(), done, going), crate::Act::Saved(press), (going > 0).then(|| crate::Act::Saved(Act::StopAll(v.clone()))))
    }

    /// A song's row: the ↓ before its second line when it's saved on this device (the page's .offmark), `at` its left
    /// and its middle. How much room it took.
    pub fn saved_mark(&self, pl: &egui::Painter, t: &Track, at: Pos2, col: Color32) -> f32 {
        if !self.saved.ids.contains(&t.id) {
            return 0.;
        }
        txt("↓", 10., Fam::Mono, col).ls(0.1).paint(pl, at, Align2::LEFT_CENTER).width() + 6.
    }

    /// The header's Library button: how many songs are on their way here, in its corner (the page's #dlCount) — `at`
    /// its top right — breathing as the page's does.
    pub fn saved_badge(&self, p: &egui::Painter, th: &Th, at: Pos2) {
        let n = self.saved.jobs().count();
        if n == 0 {
            return;
        }
        let (words, k) = (n.to_string(), 0.15 + 0.85 * (0.5 - 0.5 * (self.t as f32 * std::f32::consts::PI).cos()));
        let t = lbl(&words, fade(th.bg, k)).w(500.);
        let r = Rect::from_min_max(pos2(at.x - t.width(p) - 12., at.y), pos2(at.x, at.y + 18.8));
        p.rect_filled(r, 999., fade(th.a, k));
        t.paint(p, r.center(), Align2::CENTER_CENTER);
    }

    /// The songs on their way here, as the page's rows of them: "Downloading now" at the top of a list's page (the
    /// Downloads one, or one with a song among them), "Downloading" at the foot of the library's front. Each its cover,
    /// its name, how far it's come, and a ✕ that stops it. Back: how tall they came out (`top`: where they start).
    #[allow(clippy::too_many_arguments)]
    pub fn saved_rows(&mut self, ui: &mut egui::Ui, c: &Cx, pl: &egui::Painter, list: Rect, top: f32, inner: f32, songs: &[Track], acts: &mut Vec<crate::Act>, room: &mut u32) -> f32 {
        let s = &self.saved;
        if s.jobs().next().is_none() {
            return 0.;
        }
        let front = self.page == Some(View::Library);
        if !front && self.page != Some(View::Saved) {
            let on_way: HashSet<&str> = s.jobs().map(|(_, j)| j.t.id.as_str()).collect();
            if !songs.iter().any(|t| on_way.contains(t.id.as_str())) {
                return 0.;
            }
        }
        let (ctx, th) = (c.ctx.clone(), c.th);
        lbl(if front { "Downloading" } else { "Downloading now" }, th.a).paint(pl, pos2(list.left() + 12., top + 26.4), Align2::LEFT_CENTER);
        // (the page's .dlrow: 10 above and under, a cover of 56 or the words if they're taller, a hairline)
        let fs = (0.022 * c.w).clamp(20., 28.);
        let words_h = 1.05 * fs + 5. + 16.8 + 9. + 2.;
        let rh = 10. + words_h.max(56.) + 10. + 1.;
        let (y0, n) = (top + 42.8, s.jobs().count());
        let seen = |i: usize| y0 + (i + 1) as f32 * rh > list.top() && y0 + i as f32 * rh < list.bottom();
        let rows: Vec<(usize, Track, String, f32)> = s.jobs().enumerate().filter(|(i, _)| seen(*i)).map(|(i, (k, j))| (i, j.t.clone(), words_of(k, j), if j.t.dur > 0. { j.got.load(Relaxed) as f32 / 1000. } else { 0. })).collect();
        for (i, t, words, far) in rows {
            let r = Rect::from_min_size(pos2(list.left(), y0 + i as f32 * rh), vec2(inner, rh));
            pl.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1., th.hair()));
            let mid = r.top() + (rh - 1.) * 0.5;
            let pic = cover(&mut self.covers, &ctx, &t, room);
            cover_at(pl, &th, Rect::from_min_size(pos2(r.left() + 12., mid - 28.), vec2(56., 56.)), 3., pic);
            let (x, tw, ty) = (r.left() + 86., (inner - 86. - 66.).max(20.), mid - words_h * 0.5);
            txt(&t.title, fs, Fam::SerifI, th.ink).max(tw).paint(pl, pos2(x, ty + 0.525 * fs), Align2::LEFT_CENTER);
            lbl(&words, th.ink(0.6)).max(tw).paint(pl, pos2(x, ty + 1.05 * fs + 5. + 8.4), Align2::LEFT_CENTER);
            // (how far it's come: a thin bar, moved over a second and glowing in the mood's colour, as the page's)
            let bar = Rect::from_min_size(pos2(x, ty + 1.05 * fs + 5. + 16.8 + 9.), vec2(tw, 2.));
            pl.rect_filled(bar, 0., th.hair());
            let k = ctx.animate_value_with_time(egui::Id::unique(("dl-bar", &t.id)), far, crate::cursor::secs(1.));
            if k > 0. {
                let came = Rect::from_min_size(bar.min, vec2(tw * k, 2.));
                pl.add(RectShape::filled(came.expand(4.), 4., fade(th.a, 0.45)).with_blur_width(10.));
                pl.rect_filled(came, 0., th.a);
            }
            let xc = pos2(r.right() - 30., mid);
            if list.contains(xc) {
                let (xr, col) = ui::round_in(ui, list, &th, &format!("dl-x{}", t.id), xc, 36., &format!("Cancel saving {}", t.title), true); // (pressed, and lit, only where it's seen: not on what's past the list's edge)
                self.icons.paint(pl, &icons::X, xc, 16., col);
                if xr.clicked() {
                    acts.push(crate::Act::Saved(Act::Cancel(t.id.clone())));
                }
            }
        }
        42.8 + n as f32 * rh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // what waits for the internet isn't coming: the window doesn't draw on for it (main.rs)
    #[test]
    fn a_song_waiting_for_the_internet_waits_and_is_not_coming() {
        let mut s = State::default();
        s.waiting.push(Job { n: 1, t: Track::default(), got: Default::default(), stop: Default::default(), on: Default::default(), again: false, lyrics: false, words: None, upgrade: false, many: false, busy: false });
        assert!(s.waits() && !s.coming());
        // (its own site refused it twice: the computer may fall asleep on it)
        (s.waiting[0].busy, s.waiting[0].again) = (true, true);
        assert!(!s.waits());
    }

    #[test]
    fn a_saved_song_is_kept_under_a_name_of_its_own_and_said_in_the_pages_words() {
        // its file: named by its id, with nothing in the name that could lead out of the folder
        assert_eq!((name_of("1001"), name_of("yt:dQw4-_x"), name_of("../..\\x.y")), ("1001".to_string(), "yt_3Ad_51w4-_5Fx".to_string(), "_2E_2E_2F_2E_2E_5Cx_2Ey".to_string()));
        assert_ne!(name_of("yt:abc").to_lowercase(), name_of("yt:ABC").to_lowercase());
        // kept and read back as it was
        let t = Track { id: "yt:abc".into(), title: "A song".into(), artist: "Somebody".into(), dur: 200., yt: "abc".into(), ..Default::default() };
        let v = kept_json(&Kept { t: t.clone(), file: "yt_3Aabc.webm".into(), size: 3_400_000, at: 1_700_000_000_000, vid: "abc".into(), off: "auQ9".into(), dur: 201., mv: None, old: false, due: false });
        let back = kept_from(&v).unwrap();
        // (the current app's, saved its old way: the mark kept with it, so Save again, better quality stays offered)
        assert!(!back.old && v.get("old").is_none());
        assert!(kept_from(&kept_json(&Kept { old: true, ..kept_from(&v).unwrap() })).unwrap().old);
        // (its lyrics still to come: so after a restart too)
        assert!(!back.due && v.get(DUE).is_none() && kept_from(&kept_json(&Kept { due: true, ..kept_from(&v).unwrap() })).unwrap().due);
        assert_eq!((back.t, back.file.as_str(), back.size, back.at, back.vid.as_str(), back.off.as_str(), back.dur, back.mv), (t.clone(), "yt_3Aabc.webm", 3_400_000, 1_700_000_000_000, "abc", "auQ9", 201., None));
        // its music video (Download music videos) kept with it, and read back only under the song's own name
        let mv = Mv { file: "yt_3Aabc.mv.mp4".into(), id: "vid0000001".into(), title: "Somebody - A song (Official Video)".into(), dur: 204., itag: 137, mime: "video/mp4".into(), w: 1920, h: 1080, fps: 30 };
        let with = kept_json(&Kept { mv: Some(mv.clone()), ..kept_from(&v).unwrap() });
        assert_eq!(kept_from(&with).unwrap().mv, Some(mv));
        for bad in ["..\\yt_3Aabc.mv.mp4", "yt_3Aabc.mv.exe", "other.mv.mp4", "yt_3Aabc.webm"] {
            let mut w = with.clone();
            w["mv"]["file"] = json!(bad);
            assert_eq!(kept_from(&w).map(|k| k.mv), Some(None), "{bad}");
        }
        // one whose file isn't named as this app names one (a path to somewhere else, another kind of file), and a song
        // file's: left out — another of its songs' file (the same upload, saved once for both) is kept
        for bad in ["..\\..\\yt_3Aabc.webm", "C:\\Windows\\yt_3Aabc.webm", "/etc/yt_3Aabc.m4a", "saved/yt_3Aabc.m4a", "yt_3Aabc.exe", "yt_3Aabc", "a.b.webm", ".webm", ""] {
            let mut v = v.clone();
            v["file"] = json!(bad);
            assert!(kept_from(&v).is_none(), "{bad}");
        }
        let mut shared = v.clone();
        shared["file"] = json!("1001.webm");
        assert_eq!(kept_from(&shared).map(|k| k.file), Some("1001.webm".to_string()));
        let mut file = v.clone();
        file["track"]["src"] = json!("C:\\Music\\a.mp3");
        assert!(kept_from(&file).is_none());
        // the page's words: sizes, how far a song's come, a list's button, how a batch went, why one couldn't be saved
        assert_eq!((mb(400_000), mb(12_345_678), mb(1_449_000_000)), ("1 MB".to_string(), "12 MB".to_string(), "1.4 GB".to_string()));
        let job = |dur: f64, got: u32| Job { n: 1, t: Track { dur, ..Default::default() }, got: Arc::new(AtomicU32::new(got)), stop: Default::default(), on: Default::default(), again: false, lyrics: true, words: None, upgrade: false, many: false, busy: false };
        assert_eq!((words_of(0, &job(200., 0)), words_of(0, &job(200., 424)), words_of(0, &job(200., 999)), words_of(0, &job(0., 424)), words_of(0, &job(200., 1000))), ("Downloading | 0%".to_string(), "Downloading | 42%".to_string(), "Downloading | 99%".to_string(), "Downloading | starting".to_string(), "Finishing".to_string()));
        assert_eq!(words_of(1, &job(200., 0)), "Waiting");
        assert_eq!(words_of(2, &job(200., 0)), if no_net() { "Waiting for the internet" } else { "Waiting for an answer" });
        assert_eq!(words_of(2, &Job { busy: true, ..job(200., 0) }), "Waiting for its site");
        assert_eq!(words_of(1, &Job { upgrade: true, ..job(200., 0) }), "Waiting | downloading again in better quality");
        assert_eq!((all_words(3, 0, 0), all_words(3, 1, 0), all_words(3, 1, 2), all_words(3, 3, 0)), ("Download all".to_string(), "Download 2 more".to_string(), "Downloading | 1 of 3".to_string(), "All downloaded".to_string()));
        let (a, b, why) = ("A".to_string(), "B".to_string(), ("C".to_string(), "Video unavailable".to_string()));
        assert_eq!(how_it_went(&[], &[]), None);
        assert_eq!(how_it_went(&[a.clone()], &[]).unwrap(), "Saved for offline: A");
        assert_eq!(how_it_went(&[], &[why.clone()]).unwrap(), "Couldn't save C: Video unavailable");
        assert_eq!(how_it_went(&[a.clone(), b], &[]).unwrap(), "Saved 2 songs for offline");
        assert_eq!(how_it_went(&[a], &[why.clone(), why]).unwrap(), "Saved 1 song for offline | 2 couldn't be saved (Video unavailable)");
        assert_eq!((said("unplayable: Video unavailable"), said("blocked: Sign in to confirm your age"), said("it didn't download")), ("Video unavailable".to_string(), "Sign in to confirm your age".to_string(), "it didn't download".to_string()));
    }

    #[test]
    fn with_lyrics_or_without_is_still_the_answer_after_a_restart() {
        // a download still to come, kept and read back: with its lyrics, or without them (the question's two answers)
        let t = Track { id: "yt:abc".into(), title: "A song".into(), artist: "Somebody".into(), dur: 200., yt: "abc".into(), ..Default::default() };
        let job = |lyrics| Job { n: 1, t: t.clone(), got: Default::default(), stop: Default::default(), on: Default::default(), again: false, lyrics, words: None, upgrade: false, many: false, busy: false };
        assert_eq!(pending_from(&pending_json(&job(true))), Some((t.clone(), true)));
        assert_eq!(pending_from(&pending_json(&job(false))), Some((t.clone(), false)));
        // (one being saved again, better quality: kept as that, so it's saved again after a restart too)
        assert!(pending_json(&Job { upgrade: true, ..job(true) })["upgrade"] == true && pending_json(&job(true))["upgrade"] == false);
        // (one the page kept with no answer in it: without, as the page reads it; one with no song: left out)
        assert_eq!(pending_from(&json!({ "t": track_json(&t) })), Some((t, false)));
        assert_eq!(pending_from(&json!({ "withLyrics": true })), None);
    }

    // an upload's address gone partway through its download: the same upload asked for anew, once, and the rest fetched
    // from where it got to — not the next upload, which may be another version of the song
    #[test]
    fn an_address_gone_partway_is_asked_anew_and_the_rest_fetched() {
        use crate::stream::fake;
        let (old, new) = ("https://rr9---gone.googlevideo.com/videoplayback?gone=old", "https://rr9---gone.googlevideo.com/videoplayback?gone=new");
        let b: Vec<u8> = (0..3u32 << 19).map(|i| (i % 241) as u8).collect();
        let (b1, b2) = (b.clone(), b.clone());
        fake::host(old, move |r, s| {
            if r.starts_with("bytes=0-") {
                return fake::ranged(&b1, r, s);
            }
            let _ = std::io::Write::write_all(s, b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        });
        fake::host(new, move |r, s| fake::ranged(&b2, r, s));
        let to = std::env::temp_dir().join(format!("netherflow-playfix-gone-{}.part", std::process::id()));
        let (came, stop) = (|_: u64, _: u64| {}, AtomicBool::new(false));
        let size = whole(old, &to, &came, &stop, &|| Some(new.to_string()));
        let kept = std::fs::read(&to).unwrap_or_default();
        assert!(matches!(size, Ok(n) if n == b.len() as u64) && kept == b, "{} of {}", kept.len(), b.len());
        assert!(whole(old, &to, &came, &stop, &|| None).is_err(), "none to ask: not saved from this upload, as before");
        // (refused from its very first byte: asked anew too — again and again refused, it isn't saved, and nothing more is asked)
        let never = "https://rr9---gone.googlevideo.com/videoplayback?gone=never";
        fake::host(never, |_, s| drop(std::io::Write::write_all(s, b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        assert!(matches!(whole(never, &to, &came, &stop, &|| Some(new.to_string())), Ok(n) if n == b.len() as u64), "refused at its start: its new address");
        let n = AtomicU32::new(0);
        assert!(whole(never, &to, &came, &stop, &|| { n.fetch_add(1, Relaxed); Some(never.to_string()) }).is_err());
        assert_eq!(n.load(Relaxed), 3, "asked anew three times (a new id's refused too now and then), no more");
        let _ = std::fs::remove_file(&to);
    }

    // a download the app closed in the middle of is carried on from where it got to — its last 64 KB asked again and
    // compared, the rest fetched once — and one that isn't the same stream's begins afresh
    #[test]
    fn a_download_left_partway_carries_on_from_where_it_got_to() {
        use crate::stream::fake;
        assert_eq!(left_of(Path::new("d/X.webm.12.part")), Path::new("d/X.webm.part"));
        assert_eq!(left_of(Path::new("d/X.webm.part")), Path::new("d/X.webm.part"));
        assert_eq!(left_of(Path::new("d/X.cover.3.part")), Path::new("d/X.cover.part"));
        assert_eq!(left_of(Path::new("d/gone-123.part")), Path::new("d/gone-123.part"));
        let b: Vec<u8> = (0..3u32 << 19).map(|i| (i * 7 % 251) as u8).collect();
        let dir = std::env::temp_dir().join(format!("netherflow-left-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let stop = AtomicBool::new(false);
        let case = |k: &str, left: &[u8]| {
            let url = format!("https://rr9---left.googlevideo.com/videoplayback?left={k}");
            let (b1, cut) = (b.clone(), AtomicBool::new(k == "cut"));
            fake::host(&url, move |r, s| match r.strip_prefix("bytes=").and_then(|x| x.split('-').next()?.parse::<u64>().ok()) {
                // (the whole promised, 2,000 bytes sent, hung up)
                Some(a) if cut.swap(false, Relaxed) => {
                    let (a, all) = (a as usize, b1.len());
                    let _ = std::io::Write::write_all(s, format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{}/{all}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", all - 1, all - a).as_bytes());
                    let _ = std::io::Write::write_all(s, &b1[a..a + 2000]);
                }
                Some(a) if a >= b1.len() as u64 => drop(std::io::Write::write_all(s, b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")),
                _ => fake::ranged(&b1, r, s),
            });
            std::fs::write(dir.join("X.webm.part"), left).unwrap();
            let to = dir.join("X.webm.7.part");
            let size = whole(&url, &to, &|_, _| {}, &stop, &|| None);
            let kept = std::fs::read(&to).unwrap_or_default();
            assert!(matches!(size, Ok(n) if n == b.len() as u64) && kept == b, "{k}: {} of {}", kept.len(), b.len());
            assert!(!dir.join("X.webm.part").exists(), "{k}: what was left is the download's own now");
            let _ = std::fs::remove_file(&to);
            fake::asked(&url)
        };
        let at = 700_000u64 - SAME;
        assert_eq!(case("same", &b[..700_000]), [format!("bytes={at}-{}", at + PART - 1)], "only the rest, in one megabyte");
        assert_eq!(case("whole", &b), [format!("bytes={}-{}", b.len() as u64 - SAME, b.len() as u64 - SAME + PART - 1)], "all there: nothing more");
        assert_eq!(case("cut", &b[..700_000]), [format!("bytes={at}-{}", at + PART - 1), format!("bytes={}-{}", at + 2000, at + 1999 + PART)], "its answer cut short: on from there");
        let other = case("other", &vec![0xAA; 700_000]);
        assert_eq!(other[1..], [format!("bytes=0-{}", PART - 1), format!("bytes={PART}-{}", 2 * PART - 1)], "another stream's: afresh");
        assert_eq!(case("longer", &vec![1; 2 << 20]).last(), Some(&format!("bytes={PART}-{}", 2 * PART - 1)), "longer than the stream: afresh");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // a stream that stands still part-way (its host gives nothing more, and doesn't hang up): what came of it kept, the rest
    // asked for from there on a new connection — soon, and once
    #[test]
    fn a_stream_that_stands_still_is_gone_on_with_from_where_it_got_to() {
        use crate::stream::fake;
        let url = "https://rr9---still.googlevideo.com/videoplayback?still=1";
        let b: Vec<u8> = (0..3u32 << 19).map(|i| (i % 239) as u8).collect();
        let (b1, still) = (b.clone(), AtomicBool::new(true));
        fake::host(url, move |r, s| {
            if !still.swap(false, Relaxed) {
                return fake::ranged(&b1, r, s);
            }
            let _ = std::io::Write::write_all(s, format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {PART}\r\n\r\n", PART - 1, b1.len()).as_bytes());
            let _ = std::io::Write::write_all(s, &b1[..300_000]);
            std::thread::sleep(Duration::from_secs(20));
        });
        let to = std::env::temp_dir().join(format!("netherflow-still-{}.part", std::process::id()));
        let (t0, far) = (std::time::Instant::now(), std::cell::RefCell::new(Vec::new()));
        let size = whole(url, &to, &|at, all| far.borrow_mut().push((at, all)), &AtomicBool::new(false), &|| None);
        let all = b.len() as u64;
        assert!(matches!(size, Ok(n) if n == all) && std::fs::read(&to).unwrap_or_default() == b);
        assert_eq!(fake::asked(url), [format!("bytes=0-{}", PART - 1), format!("bytes=300000-{}", 300_000 + PART - 1), format!("bytes={}-{}", 300_000 + PART, 300_000 + 2 * PART - 1)]);
        assert_eq!(far.into_inner(), [(300_000, all), (300_000 + PART, all), (all, all)], "how far it's come, told at each part");
        assert!(t0.elapsed() < Duration::from_secs(8), "{:?}", t0.elapsed());
        let _ = std::fs::remove_file(&to);
    }

    // the record of what's still to come: what came, or was stopped, taken out of it; written anew when there are others, or
    // in another order
    #[test]
    fn what_came_is_taken_out_of_what_is_left() {
        assert_eq!(stay(&[1, 2, 3, 4], &[1, 3, 4]), Some(vec![true, false, true, true]));
        assert_eq!((stay(&[1, 2], &[]), stay(&[1, 2], &[1, 2])), (Some(vec![false; 2]), Some(vec![true; 2])));
        assert_eq!((stay(&[1, 2], &[2, 1]), stay(&[1], &[1, 2]), stay(&[], &[1])), (None, None, None));
    }

    // the places songs' bytes come in: three of them, the first in line given the next one free, one stopped as it waits
    // out of the line
    #[test]
    fn a_place_in_the_line_goes_to_the_first_waiting() {
        let line = Arc::new(Line::default());
        let seat = |n: u64| Seat { line: line.clone(), n, stop: Default::default(), on: Default::default() };
        let mut had: Vec<Seat> = (1..=3).map(seat).collect();
        assert!(had.iter().all(Seat::take) && had[0].take() && line.places.lock().unwrap().0 == 3, "one it has: at once, and no second one");
        let (tx, rx) = std::sync::mpsc::channel();
        let waits: Vec<(Arc<AtomicBool>, std::thread::JoinHandle<()>)> = [6, 4, 5].map(|n| {
            let (s, tx) = (seat(n), tx.clone());
            (s.stop.clone(), std::thread::spawn(move || {
                let _ = tx.send((n, s.take()));
                std::thread::sleep(Duration::from_millis(100));
            }))
        }).into();
        while line.places.lock().unwrap().1.len() < 3 {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no place free: none goes on");
        waits[1].0.store(true, Relaxed);
        assert_eq!(rx.recv(), Ok((4, false)), "stopped as it waited");
        line.leave(&had[0].on); // (its song stopped, its thread not over yet: given up once)
        assert_eq!((rx.recv(), rx.recv()), (Ok((5, true)), Ok((6, true))), "the first in line, then the next as its place is given up");
        waits.into_iter().for_each(|w| w.1.join().unwrap());
        drop(had);
        // (a song pressed: the bytes that come next wait till it's heard — a stopped song's thread doesn't)
        let t0 = std::time::Instant::now();
        line.till.store(crate::epoch_ms() as u64 + 300, Relaxed);
        assert!(seat(7).take() && t0.elapsed() > Duration::from_millis(250), "{:?}", t0.elapsed());
        line.till.store(crate::epoch_ms() as u64 + 60_000, Relaxed);
        let s = seat(8);
        s.stop.store(true, Relaxed);
        assert!(!s.take() && t0.elapsed() < Duration::from_secs(20));
        drop(s);
        assert_eq!(*line.places.lock().unwrap(), (0, BTreeSet::new()));
    }

    // an episode in line for a place while its site says "too many requests" to another of its — or a host its show's files are
    // led to, which net.rs notes by that one's address alone —: that site isn't asked for it
    #[test]
    fn a_busy_site_is_not_asked_for_what_waited_in_line() {
        let (line, url) = (Arc::new(Line::default()), "https://line.example/two.mp3");
        let seat = |n: u64| Seat { line: line.clone(), n, stop: Default::default(), on: Default::default() };
        let dir = std::env::temp_dir().join(format!("netherflow-line-{}", std::process::id()));
        let ep = |id: &str, ep: &str| Track { id: id.into(), ep: ep.into(), artist: "The Show".into(), ..Default::default() };
        let one = "https://line.example/one.mp3";
        stream::fake::host(one, |_, s| drop(std::io::Write::write_all(s, b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        let show = site(&ep("ep:one", one)).unwrap();
        for by_show in [false, true] {
            let had: Vec<Seat> = (1..=3).map(seat).collect();
            assert!(had.iter().all(Seat::take));
            let (s, to, t) = (seat(4), dir.clone(), ep("ep:two", url));
            let waits = std::thread::spawn(move || matches!(episode(&t, &to, &s, &|_, _| {}), End::Busy));
            while line.places.lock().unwrap().1.is_empty() {
                std::thread::sleep(Duration::from_millis(5));
            }
            net::said_no(if by_show { &show } else { "line.example" }, None, 600);
            drop(had);
            assert!(waits.join().unwrap() && stream::fake::asked(url).is_empty(), "{:?}", stream::fake::asked(url));
        }
        let t0 = Instant::now();
        assert!(matches!(episode(&ep("ep:one", one), &dir, &seat(5), &|_, _| {}), End::Busy) && net::refused_since(&show, t0));
        // (one that says when to come back: its show rests as long, not the ten minutes of one that doesn't)
        let soon = "https://soon.example/one.mp3";
        stream::fake::host(soon, |_, s| drop(std::io::Write::write_all(s, b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 30\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        let t = ep("ep:soon", soon);
        assert!(matches!(episode(&t, &dir, &seat(6), &|_, _| {}), End::Busy));
        let left = net::behind(|| net::refused_for(&site(&t).unwrap())).as_secs_f64();
        assert!((20. ..=30.).contains(&left), "{left}");
        // (its site answers what's asked later: over — not what was sent before it said no, nor within the time it said itself)
        let rest = |s: &str| net::behind(|| !net::refused_for(s).is_zero());
        net::said_no("a show", None, 600);
        net::answered("a show", t0);
        assert!(rest("a show"));
        net::answered("a show", Instant::now());
        net::answered(&site(&t).unwrap(), Instant::now());
        assert!(!rest("a show") && rest(&site(&t).unwrap()));
        let _ = std::fs::remove_dir_all(dir);
    }

    // an episode its host says no to: asked for once, not twice more
    #[test]
    fn a_refused_episode_is_asked_for_once() {
        let url = "https://refused.example/one.mp3";
        stream::fake::host(url, |_, s| drop(std::io::Write::write_all(s, b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        let dir = std::env::temp_dir().join(format!("netherflow-refused-{}", std::process::id()));
        let t = Track { id: "ep:refused".into(), ep: url.into(), artist: "The Show".into(), ..Default::default() };
        let seat = Seat { line: Default::default(), n: 1, stop: Default::default(), on: Default::default() };
        assert!(matches!(episode(&t, &dir, &seat, &|_, _| {}), End::Failed(_)));
        assert_eq!(stream::fake::asked(url).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    // the saved files that are copies of one another: only of the same upload, only byte for byte, the oldest kept
    #[test]
    fn copies_of_one_upload_are_found_byte_for_byte_and_the_oldest_kept() {
        let dir = std::env::temp_dir().join(format!("netherflow-copies-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let x: Vec<u8> = (0..300_000u32).map(|i| (i % 253) as u8).collect();
        let mut y = x.clone();
        y[150_000] ^= 1;
        for (f, b) in [("a.webm", &x), ("b.webm", &x), ("c.webm", &y), ("d.webm", &x), ("e.webm", &x)] {
            std::fs::write(dir.join(f), b).unwrap();
        }
        let list: Vec<(String, String)> = [("v1", "b.webm"), ("v1", "c.webm"), ("v2", "d.webm"), ("", "e.webm"), ("v1", "gone.webm"), ("v1", "a.webm"), ("v1", "a.webm")].iter().map(|(v, f)| (v.to_string(), f.to_string())).collect();
        assert_eq!(copies(&dir, &list), [("b.webm".to_string(), "a.webm".to_string())]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
