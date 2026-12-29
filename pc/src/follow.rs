// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Artists followed and the smart playlists (the page's FOLLOWS, setFollow, checkReleases, smartLists, smartCards).
// An artist's page's Follow: kept on this device under the page's own key and shape ('netherflow.follows': [{ id, name,
// seen }]) — Explore reads it (explore.rs: "New from artists you follow and play", those artists first). Their new
// albums and singles are looked for a little after the app starts and every twelve hours — one request per artist to
// Apple's catalogue, never twice within six hours, not offline — and said: a message here, the system's notification.
// The smart playlists (Library): lists that fill themselves from what's played, liked and kept, made again each time
// they're opened (and once a second while the library shows them); each opens as a list's page — Play all, Shuffle,
// Save to Library, a song picked plays the list from it.
use crate::icons::{self, Icon, P::{S, SC}};
use crate::library::track_from;
use crate::model::Track;
use crate::pages::{link, shadow, vgrad};
use crate::screen::Cx;
use crate::search::{self, song_key, Artist};
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{net, App, Menu, View};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke, StrokeKind};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

const FOLLOWS: &str = "netherflow.follows";
const AT: &str = "netherflow.follows.at"; // (when new music was last looked for: the page's milliseconds, as words)
const HOUR: f64 = 3600.;

// the page's ico('clock') and ico('radio') (Late nights', On repeat's tiles)
static CLOCK: Icon = Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[SC(12., 12., 8.5), S("M12 7.5V12l3 2")] };
static RADIO: Icon = Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[SC(12., 12., 1.8), S("M8.6 15.4a4.8 4.8 0 0 1 0-6.8M15.4 8.6a4.8 4.8 0 0 1 0 6.8M5.8 18.2a8.8 8.8 0 0 1 0-12.4M18.2 5.8a8.8 8.8 0 0 1 0 12.4")] };

/// The smart playlists, in the page's order: id, icon, name, what it is.
pub(crate) static LISTS: [(&str, &Icon, &str, &str); 6] = [
    ("repeat", &RADIO, "On repeat", "What you've played most lately"),
    ("forgotten", &icons::LINE_HEART, "Forgotten favourites", "Songs you love that you haven't heard lately"),
    ("night", &CLOCK, "Late nights", "What you play after 10 at night"),
    ("liked", &icons::PLUS, "Recently liked", "The songs you liked last, newest first"),
    ("unplayed", &icons::NOTE, "Not played yet", "In your liked songs and playlists, never played"),
    ("top", &icons::CHART, "All-time top", "Your most played, ever"),
];

/// What a press of this part's does: Act::Follow(..) in a screen's `acts`, done in follow_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// An artist's page's Follow: followed — or, pressed on Following, not any more.
    Follow(Artist),
    /// A smart playlist's card: its page, the list made afresh.
    Open(&'static str),
    /// Save to Library: the smart playlist shown, as a playlist of the library's.
    Save,
    /// The tests' own: new music looked for now, as the timer would (followcheck); every follow's last look set back to
    /// a day, and when it was forgotten (followback:<day>) — what came out since is news.
    Check,
    Back(String),
}

/// What its threads say back.
pub enum Msg {
    /// An artist just followed: the day their newest album or single came out (what's out already isn't news).
    Seen(u64, String),
    /// New music looked for: then (the page's now), and each artist's albums and singles as they came — the newest
    /// first, one of each name: (its day, its name); one whose didn't come isn't there.
    Looked(String, Vec<(u64, Vec<(String, String)>)>),
}

/// What it remembers while the app runs: App.follow.
pub struct State {
    /// When new music is next looked for, on the app's clock: 30 s after it starts, then every 12 hours (the page's).
    next: f64,
    /// The smart playlist opened, and its songs as they were made then (a song picked plays from them).
    pub(crate) open: Option<(&'static str, std::rc::Rc<Vec<Track>>)>,
    /// The library's Smart playlists: when they were made, and each one's songs (LISTS' order).
    cards: (f64, Vec<Vec<Track>>),
    /// … and what they were made from (made: its stats, Autoplay's memory, the library's songs, the month): the same, not made again.
    from: u64,
    /// … made again on a thread of its own, the cards as they were shown meanwhile (what they're made from, its songs).
    making: Option<(u64, std::thread::JoinHandle<(u64, Vec<Vec<Track>>)>)>,
    /// … begun ahead of time, before the library first opens (once), and what they were made from.
    ahead: Option<std::thread::JoinHandle<(u64, Vec<Vec<Track>>)>>,
}

impl Default for State {
    fn default() -> Self {
        Self { next: 30., open: None, cards: (-9., Vec::new()), from: 0, making: None, ahead: None }
    }
}

/// An artist followed, as the page keeps one: Apple's id, the name, the day of the newest release already known.
#[derive(Clone, Debug, PartialEq)]
struct Follow {
    id: u64,
    name: String,
    seen: String,
}

/// A smart playlist's name, by its id (the player's "from": screen.rs).
pub fn smart_name(id: &str) -> Option<&'static str> {
    LISTS.iter().find(|l| l.0 == id).map(|l| l.2)
}

/// A moment as the page's toISOString: 2026-12-06T09:30:00.000Z.
fn iso(ms: u128) -> String {
    let (days, r) = ((ms / 86_400_000) as i64, (ms % 86_400_000) as u64);
    let z = days + 719_468; // (the calendar's own sums: Howard Hinnant's)
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", yoe + era * 400 + (m <= 2) as i64, r / 3_600_000, r / 60_000 % 60, r / 1000 % 60, r % 1000)
}

// the month before "2026-01": "2025-12"
fn month_before(mon: &str) -> String {
    let (y, m) = (mon.get(..4).and_then(|y| y.parse::<i32>().ok()).unwrap_or(1970), mon.get(5..7).and_then(|m| m.parse::<u32>().ok()).unwrap_or(1));
    if m <= 1 { format!("{:04}-12", y - 1) } else { format!("{y:04}-{:02}", m - 1) }
}

// (all smart_of reads, as one number: the stats' and Autoplay's memory's changes, the liked and kept songs, the month)
fn smart_from<'a>(stats: u64, mem: u64, liked: &'a [Track], kept: impl Iterator<Item = &'a Track>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (stats, mem, months()).hash(&mut h);
    for t in liked.iter().chain(kept) {
        (&t.id, &t.title, &t.artist, &t.art, &t.genre, t.dur.to_bits()).hash(&mut h);
    }
    liked.len().hash(&mut h);
    h.finish()
}

// The library's first Smart playlists: what follow_tick made on a thread ahead of time, even from stats since changed (a
// song playing changes them every 5 s: made on the drawing thread for that, the library's first opening stood still
// 60 ms with a big library) — made again on a thread at once, then; `make`, here, only when none were made ahead.
// With the lists, what they were made from.
fn first_cards<T>(ahead: Option<(u64, T)>, make: impl FnOnce() -> (T, u64)) -> (T, u64) {
    ahead.map_or_else(make, |(from, l)| (l, from))
}

/// This month and the one before, on this computer's clock (the page's monthKey of now, and of a month back).
fn months() -> (String, String) {
    #[cfg(windows)]
    let mon = {
        use windows::core::{w, PCWSTR};
        use windows::Win32::Globalization::{GetDateFormatEx, ENUM_DATE_FORMATS_FLAGS, LOCALE_NAME_INVARIANT};
        let mut d = [0u16; 16];
        let n = unsafe { GetDateFormatEx(LOCALE_NAME_INVARIANT, ENUM_DATE_FORMATS_FLAGS(0), None, w!("yyyy-MM"), Some(&mut d), PCWSTR::null()) };
        String::from_utf16_lossy(&d[..(n.max(1) - 1) as usize])
    };
    #[cfg(not(windows))]
    let mon = String::new();
    // (elsewhere, or Windows not answering, the month where the person is — Linux's clock: local_ms)
    let mon = if mon.len() == 7 { mon } else { iso(crate::local_ms())[..7].to_string() };
    let prev = month_before(&mon);
    (mon, prev)
}

/// An artist's albums and singles as the page's artistAlbums has them: the newest first, one of each name — (the day
/// it came out, its name).
fn albums(list: &[Value]) -> Vec<(String, String)> {
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let mut l: Vec<(String, String)> = list.iter().filter(|a| a["wrapperType"] == "collection").map(|a| (s(a, "releaseDate"), s(a, "collectionName"))).collect();
    l.sort_by(|a, b| b.0.cmp(&a.0));
    let mut seen = HashSet::new();
    l.retain(|a| seen.insert(search::flat(&a.1)));
    l
}

// (Apple's list of them, asked as the artist's page and Explore ask it: one answer, kept for the session, serves all three)
fn lookup(id: u64) -> Result<Vec<(String, String)>, String> {
    search::itunes("lookup", &[("id", &id.to_string()), ("entity", "album"), ("limit", "100")]).map(|l| albums(&l))
}

/// What came out since each artist's last look (the page's checkReleases): each followed artist in turn, their newest
/// first — out by `now`, after what was seen — and each one's seen moved on to the newest of it.
fn releases(follows: &mut [Follow], found: &[(u64, Vec<(String, String)>)], now: &str) -> Vec<(String, String)> {
    let mut news = Vec::new();
    for f in follows.iter_mut() {
        let Some((_, albums)) = found.iter().find(|x| x.0 == f.id) else { continue };
        let out: Vec<&(String, String)> = albums.iter().filter(|(day, _)| !day.is_empty() && *day > f.seen && day.as_str() <= now).collect();
        news.extend(out.iter().map(|(_, name)| (f.name.clone(), name.clone())));
        if let Some(day) = out.iter().map(|x| &x.0).max() {
            f.seen = day.clone();
        }
    }
    news
}

/// What's said of it: the first, and how many more.
fn news_words(news: &[(String, String)]) -> Option<String> {
    let (who, what) = news.first()?;
    Some(format!("New from {who}: {what}{}", if news.len() > 1 { format!(" (and {} more)", news.len() - 1) } else { String::new() }))
}

/// A list's songs counted as the page counts them: "12 songs", "1 song · 2 episodes".
fn counted(l: &[Track]) -> String {
    let e = l.iter().filter(|t| !t.ep.is_empty()).count();
    let s = l.len() - e;
    let n = |k: usize, w: &str| format!("{k} {w}{}", if k == 1 { "" } else { "s" });
    [(s > 0 || e == 0).then(|| n(s, "song")), (e > 0).then(|| n(e, "episode"))].into_iter().flatten().collect::<Vec<_>>().join(" | ")
}

/// What a card's or the sleeve's picture is made of: a song for each cover, in order (the page's mosaic counts covers,
/// not songs — two of one album are one picture).
fn faces(l: &[Track]) -> Vec<Track> {
    let mut seen = HashSet::new();
    l.iter().filter(|t| seen.insert(if t.art.is_empty() { &t.id } else { &t.art })).take(12).cloned().collect()
}

/// One song as every device's stats have it, added up (the page's playedSongs): its plays, its seconds by month and by
/// part of the day (morning, afternoon, evening, night).
struct Played {
    t: Track,
    n: f64,
    m: HashMap<String, f64>,
    p: [f64; 4],
}

/// What the smart playlists are made from (the page's smartLists): every song played, on every device, by its key; the
/// liked songs (the newest first); the playlists' songs; the songs heard lately (the latest first: 150 of them); this
/// month and the one before.
// the smart playlists `ids`, made from the stats, Autoplay's memory, the liked songs and those kept in playlists
fn smart_of(stats: &Value, mem: &Value, liked: &[Track], kept: Vec<&Track>, ids: &[&str]) -> Vec<Vec<Track>> {
    let mem = mem.as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or_else(|| mem.clone()); // (Autoplay's memory: radio.rs)
    let heard: Vec<String> = mem["heard"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let made = Made::new(stats, liked, kept, &heard, months());
    ids.iter().map(|id| made.list(id)).collect()
}

struct Made<'a> {
    played: Vec<Played>,
    at: HashMap<String, usize>,
    liked: &'a [Track],
    kept: Vec<&'a Track>,
    heard: HashSet<&'a str>,
    mon: String,
    prev: String,
}

impl<'a> Made<'a> {
    fn new(stats: &Value, liked: &'a [Track], kept: Vec<&'a Track>, heard: &'a [String], (mon, prev): (String, String)) -> Self {
        let (mut played, mut at) = (Vec::<Played>::new(), HashMap::new());
        for (d, st) in std::iter::once(&stats["mine"]).chain(stats["others"].as_object().into_iter().flat_map(|o| o.values())).enumerate() {
            for (k, v) in st["songs"].as_object().into_iter().flatten() {
                if v["t"]["trackName"].as_str().is_none_or(str::is_empty) || v["t"]["kind"] == "episode" {
                    continue;
                }
                let i = match at.get(k) {
                    Some(&i) => i,
                    None => {
                        // (a song only another device played: as Sync takes another device's — sync::theirs)
                        let Some(t) = (if d > 0 { crate::sync::theirs(&v["t"]) } else { track_from(&v["t"]) }) else { continue };
                        played.push(Played { t, n: 0., m: HashMap::new(), p: [0.; 4] });
                        at.insert(k.clone(), played.len() - 1);
                        played.len() - 1
                    }
                };
                let x = &mut played[i];
                x.n += v["n"].as_f64().unwrap_or(0.);
                for (mo, secs) in v["m"].as_object().into_iter().flatten() {
                    *x.m.entry(mo.clone()).or_insert(0.) += secs.as_f64().unwrap_or(0.);
                }
                for (j, secs) in v["p"].as_array().into_iter().flatten().take(4).enumerate() {
                    x.p[j] += secs.as_f64().unwrap_or(0.);
                }
            }
        }
        Self { played, at, liked, kept, heard: heard.iter().take(150).map(String::as_str).collect(), mon, prev }
    }

    fn secs(&self, x: &Played, mon: &str) -> f64 {
        x.m.get(mon).copied().unwrap_or(0.)
    }

    // a song's own, by its key
    fn of(&self, k: &str) -> Option<&Played> {
        self.at.get(k).map(|&i| &self.played[i])
    }

    // the songs played that pass, the most first by `by` (a tie: as they came)
    fn top(&self, pass: impl Fn(&Played) -> bool, by: impl Fn(&Played) -> f64) -> Vec<Track> {
        let mut l: Vec<&Played> = self.played.iter().filter(|x| pass(x)).collect();
        l.sort_by(|a, b| by(b).total_cmp(&by(a)));
        l.into_iter().map(|x| x.t.clone()).collect()
    }

    /// A smart playlist's songs, by its id: each song once (by its key), 50 at most (Not played yet: 100).
    fn list(&self, id: &str) -> Vec<Track> {
        let lately = |x: &Played| self.secs(x, &self.mon) + 0.5 * self.secs(x, &self.prev);
        let (l, most) = match id {
            "repeat" => (self.top(|x| x.n >= 2. && lately(x) >= 120., &lately), 50),
            "forgotten" => {
                // (played before, never lately — never at all: Not played yet), the liked first among equals
                let liked: HashSet<String> = self.liked.iter().map(song_key).collect();
                let mut l: Vec<(f64, Track)> = self
                    .liked
                    .iter()
                    .cloned()
                    .chain(self.top(|x| x.n >= 5., |x| x.n))
                    .filter_map(|t| {
                        let k = song_key(&t);
                        let x = self.of(&k)?;
                        let gone = x.n > 0. && !self.heard.contains(k.as_str()) && self.secs(x, &self.mon) + self.secs(x, &self.prev) == 0.;
                        gone.then(|| (x.n + if liked.contains(&k) { 5. } else { 0. }, t))
                    })
                    .collect();
                l.sort_by(|a, b| b.0.total_cmp(&a.0));
                (l.into_iter().map(|x| x.1).collect(), 50)
            }
            "night" => (self.top(|x| x.p[3] >= 90. && x.p[3] >= 0.5 * x.p.iter().sum::<f64>(), |x| x.p[3]), 50),
            "liked" => (self.liked.to_vec(), 50),
            "unplayed" => {
                let never = |t: &&Track| {
                    let k = song_key(t);
                    !t.title.is_empty() && t.ep.is_empty() && self.of(&k).is_none_or(|x| x.n == 0.) && !self.heard.contains(k.as_str())
                };
                (self.liked.iter().chain(self.kept.iter().copied()).filter(never).cloned().collect(), 100)
            }
            "top" => (self.top(|x| x.n >= 3., |x| x.m.values().sum()), 50),
            _ => (Vec::new(), 0),
        };
        let mut seen = HashSet::new();
        let mut l: Vec<Track> = l.into_iter().filter(|t| seen.insert(song_key(t))).take(most).collect();
        l.shrink_to_fit(); // (collected in place: it would hold room for every song looked through — 5 MB with 3000 liked)
        l
    }
}

impl App {
    // ---------- the artists followed ----------

    // as kept (the page keeps them as words: read as those too)
    fn follows(&self) -> Vec<Follow> {
        let v = self.store.json(FOLLOWS);
        let v = v.as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or_else(|| v.clone());
        let one = |x: &Value| Some(Follow { id: x["id"].as_u64()?, name: x["name"].as_str().unwrap_or("").into(), seen: x["seen"].as_str().unwrap_or("").into() });
        v.as_array().map(|a| a.iter().filter_map(one).collect()).unwrap_or_default()
    }

    fn keep_follows(&mut self, l: &[Follow]) {
        let v: Vec<Value> = l.iter().map(|f| json!({ "id": f.id, "name": f.name, "seen": f.seen })).collect();
        self.store.set(FOLLOWS, if v.is_empty() { Value::Null } else { Value::Array(v) });
    }

    pub(crate) fn following(&self, id: u64) -> bool {
        self.follows().iter().any(|f| f.id == id)
    }

    /// The artist's page's Follow (artist.rs, in the shape of its buttons: an outlined one): Following once they're followed.
    pub fn follow_btn(&self, a: &Artist) -> (u8, Option<&'static Icon>, String, crate::Act) {
        (1, None, if self.following(a.id) { "Following" } else { "Follow" }.into(), crate::Act::Follow(Act::Follow(a.clone())))
    }

    /// Followed, or not any more (the page's setFollow). Followed: what's out already isn't news — from now (as an
    /// imported Spotify library's artists are: nothing more asked); the artist's page's Follow, from their newest
    /// album or single (follow_act).
    pub fn set_follow(&mut self, a: &Artist, on: bool) {
        let mut l = self.follows();
        l.retain(|f| f.id != a.id);
        if on {
            l.push(Follow { id: a.id, name: a.name.clone(), seen: iso(crate::epoch_ms()) });
        }
        self.keep_follows(&l);
    }

    // new music looked for (the page's checkReleases): not with nobody followed, offline, or within six hours of the
    // last look; each artist's albums asked for in turn, on a thread of its own
    fn follow_look(&mut self) {
        let l = self.follows();
        let (now, last) = (crate::epoch_ms(), self.store.get(AT).parse::<f64>().unwrap_or(0.));
        let why = if l.is_empty() { "nobody followed" } else if !net::on() { "offline" } else if now as f64 - last < 6. * HOUR * 1000. { "looked within six hours" } else { "" };
        if !why.is_empty() {
            return self.note(format!("follow look skipped: {why}"));
        }
        self.store.set(AT, now.to_string());
        self.note(format!("follow look at {:.0} s: {} artists", self.t, l.len()));
        let (tx, ctx, day) = (self.tx.clone(), self.ctx.clone(), iso(now));
        std::thread::spawn(move || {
            // (Apple says not so fast: the others at the next look — what's new since their last one is found then)
            let found = l.iter().filter_map(|f| if net::apple_rest() > 0. { None } else { Some((f.id, lookup(f.id).ok()?)) }).collect();
            let _ = tx.send(crate::Msg::Follow(Msg::Looked(day, found)));
            ctx.request_repaint();
        });
    }

    // ---------- the smart playlists ----------

    /// Smart playlists' songs, made now from what's kept (each one's make(), in the page's smartLists).
    fn smart(&self, ids: &[&str]) -> Vec<Vec<Track>> {
        let kept = self.lib.playlists.iter().flat_map(|p| &p.tracks).collect();
        smart_of(self.store.json("netherflow.stats"), self.store.json("netherflow.autoplay.mem"), &self.lib.liked, kept, ids)
    }

    fn smart_from(&self) -> u64 {
        smart_from(self.store.rev("netherflow.stats"), self.store.rev("netherflow.autoplay.mem"), &self.lib.liked, self.lib.playlists.iter().flat_map(|p| &p.tracks))
    }

    // (every smart playlist made on a thread of its own, from a copy of what's kept — and what that was, as one number)
    fn smart_job(&self) -> std::thread::JoinHandle<(u64, Vec<Vec<Track>>)> {
        let (stats, mem, liked) = (self.store.shared("netherflow.stats"), self.store.shared("netherflow.autoplay.mem"), self.lib.liked.clone());
        let revs = (self.store.rev("netherflow.stats"), self.store.rev("netherflow.autoplay.mem"));
        let kept: Vec<Track> = self.lib.playlists.iter().flat_map(|p| p.tracks.iter().cloned()).collect();
        std::thread::spawn(move || (smart_from(revs.0, revs.1, &liked, kept.iter()), smart_of(&stats, &mem, &liked, kept.iter().collect(), &LISTS.iter().map(|l| l.0).collect::<Vec<_>>())))
    }

    /// A smart playlist's songs (main.rs: a list's songs): as its page made them when it opened, or made now.
    pub fn smart_list(&self, id: &str) -> Vec<Track> {
        match &self.follow.open {
            Some((k, l)) if *k == id => l.to_vec(),
            _ => self.smart(&[id]).pop().unwrap_or_default(),
        }
    }

    /// The library's Smart playlists (pages.rs): those with songs — a song for each of its covers (its picture), how many, its
    /// icon and name, the line under it, its page. Made again once a second while the library shows them.
    pub fn follow_cards(&mut self) -> Vec<(Vec<Track>, usize, &'static Icon, &'static str, String, crate::Act)> {
        // (looked at once a second, made again only when what they're made from has changed: made each second, it was
        // 20-35 ms of the frame with a big library and its stats — a stutter every second while the library showed)
        if self.t - self.follow.cards.0 >= 1. {
            let from = self.smart_from();
            if self.follow.cards.0 < 0. {
                // (the first time: at once, as the library opens)
                let ahead = self.follow.ahead.take().and_then(|j| j.join().ok());
                (self.follow.cards.1, self.follow.from) = first_cards(ahead, || (self.smart(&LISTS.iter().map(|l| l.0).collect::<Vec<_>>()), from));
            }
            if from != self.follow.from && self.follow.making.is_none() {
                // (a song playing changes its stats every 5 s: made again on a thread of its own from a copy, shown when made)
                self.follow.making = Some((from, self.smart_job()));
            }
            self.follow.cards.0 = self.t;
        }
        if self.follow.making.as_ref().is_some_and(|j| j.1.is_finished()) {
            let (from, job) = self.follow.making.take().unwrap();
            if let Ok((_, l)) = job.join() {
                (self.follow.cards.1, self.follow.from) = (l, from);
            }
        }
        let card = |&(id, ic, name, line): &(&'static str, &'static Icon, &'static str, &'static str), l: &Vec<Track>| (faces(l), l.len(), ic, name, format!("{} | {line}", counted(l)), crate::Act::Follow(Act::Open(id)));
        LISTS.iter().zip(&self.follow.cards.1).filter(|x| !x.1.is_empty()).map(|(x, l)| card(x, l)).collect()
    }

    // ---------- the doors the app calls ----------

    pub fn follow_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Follow(a) => {
                let on = !self.following(a.id);
                self.set_follow(&a, on);
                if on {
                    // (the page's gives setFollow the artist's albums: the day of their newest, once Apple's list of
                    // them is read — the artist's page has just asked for it: there at once —, now till then)
                    let (tx, ctx, id) = (self.tx.clone(), ctx.clone(), a.id);
                    std::thread::spawn(move || {
                        if let Some(day) = lookup(id).ok().and_then(|l| l.into_iter().map(|x| x.0).max()).filter(|d| !d.is_empty()) {
                            let _ = tx.send(crate::Msg::Follow(Msg::Seen(id, day)));
                            ctx.request_repaint();
                        }
                    });
                }
                self.say(if on { format!("Following {}: you'll hear about their new music", a.name) } else { format!("Not following {}", a.name) });
            }
            Act::Open(id) => {
                self.follow.open = Some((id, self.smart(&[id]).pop().unwrap_or_default().into()));
                self.act(ctx, crate::Act::Open(View::Smart(id)));
            }
            Act::Save => {
                let Some(View::Smart(id)) = self.page.clone() else { return };
                let songs = self.smart_list(id);
                let list = self.lib.new_playlist(smart_name(id).unwrap_or_default(), crate::epoch_ms());
                if let Some((fresh, name)) = self.lib.add(&list, &songs) {
                    self.keep_lib();
                    self.say(if fresh > 0 { format!("Added to {name}") } else { format!("Already in {name}") });
                }
                self.act(ctx, crate::Act::Open(View::Playlist(list)));
            }
            Act::Check => self.follow_look(),
            Act::Back(day) => {
                let mut l = self.follows();
                for f in &mut l {
                    f.seen = day.clone();
                }
                self.keep_follows(&l);
                self.store.set(AT, "");
            }
        }
    }

    pub fn follow_msg(&mut self, m: Msg) {
        match m {
            Msg::Seen(id, day) => {
                let mut l = self.follows();
                if let Some(f) = l.iter_mut().find(|f| f.id == id) {
                    f.seen = day;
                    self.keep_follows(&l);
                }
            }
            Msg::Looked(now, found) => {
                let mut l = self.follows();
                let news = releases(&mut l, &found, &now);
                self.keep_follows(&l);
                self.note(format!("follow looked: {} of {} artists answered, {} new", found.len(), l.len(), news.len()));
                if let Some(said) = news_words(&news) {
                    self.toast = Some((format!("{said} | in Explore"), self.t, self.t + 6.));
                    self.note(format!("follow said {said} | in Explore"));
                    self.notify("NetherFlow", &said, "follow"); // (island.rs: Windows' own; a test's goes to its log)
                }
            }
        }
    }

    /// Every frame: new music looked for when it's time — 30 s after the app starts, then every 12 hours.
    pub fn follow_tick(&mut self, ctx: &egui::Context) {
        // (the library's Smart playlists begun on a thread 2 s in, before it first opens: shown at once then, its frame
        // spared the 30 ms of making them — follow_cards)
        if self.follow.cards.0 < 0. && self.follow.ahead.is_none() && self.t >= 2. {
            self.follow.ahead = Some(self.smart_job());
        }
        if self.t < self.follow.next {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.follow.next - self.t)); // (on time, even with nothing moving)
            return;
        }
        if !self.about_agreed() || net::apple_rest() > 0. {
            return; // (looked for as the terms are agreed to, and as Apple's rest is over)
        }
        self.follow.next = if self.follow.next < 12. * HOUR { 12. * HOUR } else { self.follow.next + 12. * HOUR };
        self.follow_look();
    }

    /// The tests' --do names: follow (the artist's page's Follow, as pressed), followcheck (new music looked for now, as
    /// the timer would), followback:<day> (every follow's last look set back to that day, and when it was forgotten),
    /// smart:<id> (a smart playlist's card: repeat, forgotten, night, liked, unplayed, top), smartsave (Save to Library).
    pub fn follow_named(&self, name: &str, arg: &str) -> Option<Act> {
        Some(match name {
            "follow" => {
                let v = self.page.as_ref()?;
                let View::Artist(id) = v else { return None };
                Act::Follow(Artist { id: id.parse().ok()?, name: self.artist_name(v)?, genre: String::new(), hint: String::new() })
            }
            "followcheck" => Act::Check,
            "followback" => Act::Back(arg.to_string()),
            "smart" => Act::Open(LISTS.iter().find(|l| l.0 == arg)?.0),
            "smartsave" => Act::Save,
            _ => return None,
        })
    }

    /// Its lines in the tests' log: the artists followed (on an artist's page: its button); the library's smart
    /// playlists; a smart playlist's page.
    pub fn follow_log(&self) -> Vec<String> {
        let mut out = Vec::new();
        let l = self.follows();
        let artist = match &self.page {
            Some(View::Artist(id)) => id.parse::<u64>().ok(),
            _ => None,
        };
        if !l.is_empty() || artist.is_some() {
            let button = artist.map_or(String::new(), |id| format!(" | button {}", if self.following(id) { "Following" } else { "Follow" }));
            let looked = if self.store.get(AT).is_empty() { "never" } else { "lately" };
            out.push(format!("   follows {:?} | seen {:?} | looked {looked}{button}", l.iter().map(|f| &f.name).collect::<Vec<_>>(), l.iter().map(|f| &f.seen).collect::<Vec<_>>()));
        }
        match self.page {
            Some(View::Library) => {
                let ids: Vec<&str> = LISTS.iter().map(|l| l.0).collect();
                let shown: Vec<String> = LISTS.iter().zip(self.smart(&ids)).filter(|x| !x.1.is_empty()).map(|(x, l)| format!("{} {}", x.2, l.len())).collect();
                out.push(format!("   smart {}", if shown.is_empty() { "-".to_string() } else { shown.join(" | ") }));
            }
            Some(View::Smart(id)) => {
                let l = self.smart_list(id);
                out.push(format!("   smart page {} | songs {} | {}", smart_name(id).unwrap_or("-"), l.len(), l.iter().take(10).map(|t| t.title.as_str()).collect::<Vec<_>>().join(", ")));
            }
            _ => {}
        }
        out
    }

    /// A smart playlist's page (View::Smart), over the whole window: a list's page as the library draws one (pages.rs) —
    /// "Smart playlist", its name, what it is and that it fills itself, its songs' covers on the sleeve, Play all,
    /// Shuffle, Save to Library, Road trip — and its songs.
    pub fn follow_page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, room: &mut u32) {
        let Some(View::Smart(id)) = self.page.clone() else { return };
        let Some(&(_, _, name, line)) = LISTS.iter().find(|l| l.0 == id) else { return };
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        if self.follow.open.as_ref().is_none_or(|o| o.0 != id) {
            // (opened another way than by its card — the player's "from": made now, and kept while it's open)
            self.follow.open = Some((id, self.smart(&[id]).pop().unwrap_or_default().into()));
        }
        let songs = self.follow.open.as_ref().map(|o| o.1.clone()).unwrap_or_default(); // (shared, not copied: every frame)
        // the page's colour over the backdrop, 30 % at its top to 55 % at its foot
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        vgrad(&p, c.s, fade(th.bg, 0.3), fade(th.bg, 0.55));

        // ---------- the top line: back (Esc), the kind of page ----------
        let back = link(ui, &p, "sm-back", pos2(pad, 36.4), "← Back", th.ink);
        let esc = lbl("esc", th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(&p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(&p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(crate::Act::Back);
        }
        crate::ui::kind(&p, lbl("Smart playlist", th.ink(0.5)), w, c.h, pad, self.full_k);

        // ---------- the head: the sleeve with its record, the line over the name, the name, its buttons (the first a
        // filled pill, the others outlined) ----------
        let btns: Vec<(Option<&'static Icon>, &str, crate::Act)> = if songs.is_empty() {
            Vec::new()
        } else {
            vec![
                (None, "Play all", crate::Act::PlayList(View::Smart(id), 0)),
                (None, "Shuffle", crate::Act::ShuffleList(View::Smart(id))),
                (Some(&icons::PLUS), "Save to Library", crate::Act::Follow(Act::Save)),
                (Some(&icons::CAR), "Road trip", crate::Act::Trip(crate::trip::Act::Songs(name.to_string(), songs.to_vec()))), // (trip.rs)
            ]
        };
        let art = (0.17 * w).clamp(104., 200.);
        let x0 = pad + art * 1.45 + (0.03 * w).clamp(16., 36.);
        let colw = (w - pad - x0).max(120.);
        let fs = (0.08 * w).clamp(40., 116.);
        let lines = ui::poster_lines(&p, &name.to_uppercase(), fs, colw);
        let name_h = lines.len().max(1) as f32 * 0.92 * fs;
        // (the buttons: side by side, 18 apart, on as many rows as they need)
        let mut place: Vec<(f32, usize, f32, f32)> = Vec::new();
        let mut rows: Vec<f32> = vec![0.];
        let mut x = 0.;
        for (i, (ic, words, _)) in btns.iter().enumerate() {
            let tw = lbl(words, th.ink).w(500.).width(&p);
            let (bw, bh) = if i == 0 { (tw + 40., 38.8) } else { (tw + 32. + if ic.is_some() { 23. } else { 0. }, 36.8) };
            if x > 0. && x + bw > colw {
                x = 0.;
                rows.push(0.);
            }
            let row = rows.len() - 1;
            rows[row] = rows[row].max(bh);
            place.push((x, row, bw, bh));
            x += bw + 18.;
        }
        let btns_h = rows.iter().sum::<f32>() + 18. * (rows.len() - 1) as f32;
        let sub_gap = (0.024 * h).max(6.);
        let text_h = 16.8 + sub_gap + name_h + 14. + btns_h;
        let head_top = 64.8 + 0.015 * h;
        let head_h = art.max(text_h);
        let ty = head_top + head_h - text_h;
        let sleeve = Rect::from_min_size(pos2(pad, head_top + head_h - art), vec2(art, art));
        self.vinyl(&p, &th, pos2(sleeve.center().x + 0.92 * art * 0.45, sleeve.center().y), 0.46 * art);
        shadow(&p, sleeve, 6., 30., 70., 0.6);
        if !self.art(&ctx, &p, sleeve, &faces(&songs), room) {
            self.tile(&p, &th, sleeve, &icons::NOTE, name, None, false, self.t as f32 * TAU / 30., None);
        }
        p.hline(x0..=x0 + 34., ty + 8.4, Stroke::new(1., th.a));
        lbl(&format!("{line} | fills itself"), th.a).max(colw - 46.).paint(&p, pos2(x0 + 46., ty + 8.4), Align2::LEFT_CENTER);
        ui::poster(&p, pos2(x0, ty + 16.8 + sub_gap), &lines, fs, th.ink, 0.92);
        let by = ty + 16.8 + sub_gap + name_h + 14.;
        for (i, ((ic, words, act), (bx, row, bw, bh))) in btns.into_iter().zip(place).enumerate() {
            let top = by + rows[..row].iter().sum::<f32>() + 18. * row as f32 + (rows[row] - bh) * 0.5;
            let r = Rect::from_min_size(pos2(x0 + bx, top), vec2(bw, bh));
            let key = format!("sm-b{i}");
            let hr = ui::hit(ui, &key, r, words);
            // (the page's .pill and .pill.ghost: their words 500, the ghost's 14 in — after its icon, 8 on —, and nothing
            // on a hover)
            if i == 0 {
                lbl(words, crate::themes::look::pill(&p, &th, r)).w(500.).paint(&p, r.center(), Align2::CENTER_CENTER);
            } else {
                let ink = crate::themes::look::ghost(&p, &th, r);
                let mut tx = r.left() + 14.;
                if let Some(ic) = ic {
                    self.icons.paint(&p, ic, pos2(tx + 7.5, r.center().y), 15., ink);
                    tx += 23.;
                }
                lbl(words, ink).w(500.).paint(&p, pos2(tx, r.center().y), Align2::LEFT_CENTER);
            }
            if hr.clicked() {
                acts.push(act);
            }
        }

        // ---------- its songs, scrolled by the wheel ----------
        let top = head_top + head_h + 14.;
        let list = Rect::from_min_max(pos2(pad, top), pos2(w - pad, h - 18.));
        p.hline(list.x_range(), top + 0.5, Stroke::new(1., th.hair()));
        let pl = p.with_clip_rect(list.intersect(p.clip_rect()));
        let inner = list.width() - 10.; // (the scroll bar's room)
        if self.menu.is_none() && self.ask.is_none() && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| list.contains(at)) {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let mut y = list.top() + 1. - self.page_scroll;
        let y0 = y;
        if songs.is_empty() {
            // (the page's p.empty: 26 above and below its line, inside its 12 px margins)
            txt("Nothing in it right now.", 12., Fam::Mono, th.ink(0.55)).ls(0.02).paint(&pl, pos2(list.left() + 12., y + 12. + 26. + 9.6), Align2::LEFT_CENTER);
            y += 12. + 71.2 + 12.;
        }
        for (i, t) in songs.iter().enumerate() {
            let r = Rect::from_min_size(pos2(list.left(), y), vec2(inner, 77.));
            y += 77.;
            // (in sight, and the row just past either edge, unseen: Tab reaches it, brought into view — pages.rs)
            if !r.intersect(list.expand2(vec2(0., 78.))).is_positive() {
                continue;
            }
            let keys = ui::keys_at(&ctx);
            let (hit, more, _) = self.song_row(ui, c, &pl, list, r, &format!("sm-row{i}"), i + 1, t, 0., false, false, room);
            if ui::keys_came(&ctx, keys) {
                self.page_scroll += ui::into_view(r, list);
            }
            if hit {
                acts.push(crate::Act::PlayList(View::Smart(id), i));
            }
            if let Some(by) = more {
                acts.push(crate::Act::SongMenu(Menu { t: t.clone(), by, list: None, lists: false }));
            }
        }
        // (how far it goes: the wheel stops at its end; a thin bar in the mood's colour says where)
        let content = y - y0;
        let most = (content - list.height() + 1.).max(0.);
        self.page_scroll = self.page_scroll.clamp(0., most);
        if most > 0. {
            let track = list.height() - 28.;
            let len = (track * list.height() / content).max(24.);
            let at = list.top() + 14. + (track - len) * self.page_scroll / most;
            p.rect_filled(Rect::from_min_size(pos2(list.right() - 7., at), vec2(4., len)), 2., fade(th.a, 0.45));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::track_json;

    fn song(id: u32, title: &str, artist: &str) -> Track {
        Track { id: id.to_string(), title: title.into(), artist: artist.into(), dur: 200., ..Default::default() }
    }

    // a smart list holds room for its own songs, not for every song it looked through
    #[test]
    fn a_smart_list_keeps_no_spare_room() {
        let liked: Vec<Track> = (0..3000).map(|i| song(i, "Song", &format!("Artist {i}"))).collect();
        for (id, n) in [("liked", 50), ("unplayed", 100)] {
            let l = Made::new(&Value::Null, &liked, Vec::new(), &[], months()).list(id);
            assert_eq!(l.len(), n);
            assert!(l.capacity() < 2 * n, "{id}: room for {}", l.capacity());
        }
    }

    // the library's first opening with a song playing (stats changed since follow_tick's thread made the lists): the
    // ones made ahead shown at once, never made again on the drawing thread; their own number kept, so they're made
    // anew on a thread
    #[test]
    fn the_first_opening_never_waits_for_lists_made_ahead() {
        assert_eq!(first_cards(Some((1, "ahead")), || unreachable!()), ("ahead", 1));
        assert_eq!(first_cards(None, || ("here", 2)), ("here", 2));
    }

    // a song as the stats keep it: its record, plays, seconds by month, by part of the day
    fn rec(t: &Track, n: u32, m: &[(&str, u32)], p: [u32; 4]) -> Value {
        json!({ "t": track_json(t), "n": n, "m": Value::Object(m.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()), "p": p })
    }

    fn titles(l: &[Track]) -> Vec<&str> {
        l.iter().map(|t| t.title.as_str()).collect()
    }

    #[test]
    fn the_smart_playlists_fill_as_the_page_fills_them() {
        let (mon, prev, old) = ("2026-12", "2026-11", "2025-01");
        let s = [
            song(1001, "Crystal Clear", "The Testers"),
            song(1003, "Glass Harbour", "The Testers"),
            song(1004, "Tide and Tether", "The Testers"),
            song(1005, "Clear Water", "The Testers"),
            song(1006, "Night Drive", "Neon & the 808s"),
            song(1008, "Midnight Circuit", "Neon & the 808s"),
            song(1009, "Neon Rain", "Neon & the 808s"),
            song(1011, "Harbour Lights", "Lumen Vale"),
            song(1012, "Clear Skies Over the Harbour", "Lumen Vale"),
            song(1100, "Crystal Garden", "Crystal Fen"),
        ];
        let k = |i: usize| song_key(&s[i]);
        let mut mine = serde_json::Map::new();
        for (i, n, m, p) in [
            (0, 4, vec![(mon, 600)], [200, 200, 100, 100]),
            (4, 2, vec![(mon, 100), (prev, 100)], [0, 0, 200, 0]),
            (5, 1, vec![(mon, 210)], [0, 0, 10, 200]),
            (6, 1, vec![(mon, 95)], [0, 0, 0, 95]),
            (7, 3, vec![(old, 500)], [500, 0, 0, 0]),
            (8, 6, vec![(old, 900)], [0, 900, 0, 0]),
            (9, 0, vec![(mon, 20)], [20, 0, 0, 0]),
        ] {
            mine.insert(k(i), rec(&s[i], n, &m, p));
        }
        // (talk is left out, and a record without a name)
        let ep = Track { ep: "https://x/ep.mp3".into(), ..song(7001, "An episode", "A show") };
        mine.insert("an episode|a show".into(), json!({ "t": { "trackId": 7001, "trackName": "An episode", "kind": "episode" }, "n": 9, "m": { mon: 999 }, "p": [0, 0, 0, 999] }));
        mine.insert("x".into(), json!({ "t": { "trackId": 7002 }, "n": 9, "m": { mon: 999 }, "p": [0, 0, 0, 999] }));
        // (another device's, added up: Crystal Clear's fifth play)
        let stats = json!({ "mine": { "songs": mine }, "others": { "phone": { "songs": { k(0): rec(&s[0], 1, &[(mon, 60)], [0, 0, 0, 0]) } } } });
        let liked = vec![s[1].clone(), s[7].clone(), s[2].clone(), s[0].clone()];
        let mix = vec![s[3].clone(), s[9].clone(), s[0].clone()];
        let heard = vec![k(2), k(4)];
        let made = Made::new(&stats, &liked, mix.iter().collect(), &heard, (mon.into(), prev.into()));
        assert_eq!(titles(&made.list("repeat")), ["Crystal Clear", "Night Drive"], "two plays or more, and two minutes lately (last month's at half)");
        assert_eq!(titles(&made.list("forgotten")), ["Harbour Lights", "Clear Skies Over the Harbour"], "played before, not lately nor heard; the liked first among equals");
        assert_eq!(titles(&made.list("night")), ["Midnight Circuit", "Neon Rain"], "half of it or more at night, a minute and a half at least");
        assert_eq!(titles(&made.list("liked")), ["Glass Harbour", "Harbour Lights", "Tide and Tether", "Crystal Clear"]);
        assert_eq!(titles(&made.list("unplayed")), ["Glass Harbour", "Clear Water", "Crystal Garden"], "liked or kept, never played nor heard");
        assert_eq!(titles(&made.list("top")), ["Clear Skies Over the Harbour", "Crystal Clear", "Harbour Lights"], "three plays or more, by all their time");
        // 50 at most, Not played yet 100; each song once
        let many: Vec<Track> = (0..130).map(|i| song(i, &format!("Song {i}"), "Somebody")).collect();
        let twice: Vec<&Track> = many.iter().chain(&many).collect();
        let made = Made::new(&json!({}), &many, twice, &[], (mon.into(), prev.into()));
        assert_eq!((made.list("liked").len(), made.list("unplayed").len(), made.list("repeat").len()), (50, 100, 0));
        // the cards' line
        assert_eq!((counted(&s[..2]), counted(&s[..1]), counted(&[s[0].clone(), ep]), counted(&[])), ("2 songs".into(), "1 song".into(), "1 song | 1 episode".into(), "0 songs".into()));
        assert_eq!((smart_name("night"), smart_name("nope")), (Some("Late nights"), None));
        // the picture: a song for each cover (two of one album, one picture; one without a cover, its own)
        let art = |t: &Track, a: &str| Track { art: a.into(), ..t.clone() };
        assert_eq!(titles(&faces(&[art(&s[0], "a.jpg"), art(&s[1], "a.jpg"), art(&s[2], "b.jpg"), s[3].clone(), s[4].clone()])), ["Crystal Clear", "Tide and Tether", "Clear Water", "Night Drive"]);
    }

    #[test]
    fn new_music_is_what_came_out_since_the_last_look() {
        let f = |id: u64, name: &str, seen: &str| Follow { id, name: name.into(), seen: seen.into() };
        let mut follows = vec![f(502, "Neon & the 808s", "2019-06-01T00:00:00.000Z"), f(505, "Crystal Fen", "2021-01-01T00:00:00.000Z"), f(501, "The Testers", "2000-01-01T00:00:00.000Z")];
        let a = |day: &str, name: &str| (day.to_string(), name.to_string());
        // (Apple's, as artistAlbums has them: the newest first, one of each name — one not out yet among them)
        let list = |l: &[(&str, &str)]| l.iter().map(|(d, n)| json!({ "wrapperType": "collection", "releaseDate": d, "collectionName": n })).collect::<Vec<_>>();
        let mut neon = list(&[("2019-03-01T12:00:00Z", "Crystal Nights"), ("2027-03-01T12:00:00Z", "Not Out Yet"), ("2023-03-01T12:00:00Z", "Night Drive"), ("2020-05-01T12:00:00Z", "Neon Days"), ("2021-01-01T12:00:00Z", "Night drive!")]);
        neon.insert(0, json!({ "wrapperType": "artist", "artistName": "Neon & the 808s" }));
        assert_eq!(albums(&neon), [a("2027-03-01T12:00:00Z", "Not Out Yet"), a("2023-03-01T12:00:00Z", "Night Drive"), a("2020-05-01T12:00:00Z", "Neon Days"), a("2019-03-01T12:00:00Z", "Crystal Nights")]);
        // (The Testers' didn't come: nothing said of them, what they've seen as it was)
        let found = vec![(502, albums(&neon)), (505, albums(&list(&[("2020-03-01T12:00:00Z", "Crystal Fen")])))];
        let now = "2026-12-06T09:30:00.000Z";
        let news = releases(&mut follows, &found, now);
        assert_eq!(news, [a("Neon & the 808s", "Night Drive"), a("Neon & the 808s", "Neon Days")]);
        assert_eq!(follows.iter().map(|f| f.seen.as_str()).collect::<Vec<_>>(), ["2023-03-01T12:00:00Z", "2021-01-01T00:00:00.000Z", "2000-01-01T00:00:00.000Z"]);
        assert_eq!(news_words(&news).as_deref(), Some("New from Neon & the 808s: Night Drive (and 1 more)"));
        assert_eq!(news_words(&news[1..]).as_deref(), Some("New from Neon & the 808s: Neon Days"));
        assert_eq!(news_words(&[]), None);
        // looked again: nothing new — and the one not out yet is news the day it's out
        assert!(releases(&mut follows, &found, now).is_empty());
        assert_eq!(releases(&mut follows, &found, "2027-03-02T00:00:00.000Z"), [a("Neon & the 808s", "Not Out Yet")]);
    }

    #[test]
    fn days_and_months_as_the_page_writes_them() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(951_782_400_000), "2000-02-29T00:00:00.000Z");
        assert_eq!(iso(1_000_000_000_123), "2001-09-09T01:46:40.123Z");
        assert_eq!((month_before("2026-12"), month_before("2026-01")), ("2026-11".to_string(), "2025-12".to_string()));
        let (mon, prev) = months();
        assert!(mon.len() == 7 && prev < mon, "{mon} {prev}");
    }
}
