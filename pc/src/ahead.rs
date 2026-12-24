// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Songs found ahead (index.html: prefetchNext, as it is there). While a song plays, the song Next would play has its
// upload and stream found on a thread: fifteen seconds after the song's sound and lyrics are in (skipping on fast,
// nothing's looked up for nothing — and the next is still ready long before it's needed), and at once whenever the
// queue changes. Kept while its address is trusted; when that song comes it starts at once, nothing asked again. Only
// ever that one song; never while YouTube is limiting the connection, never one saved on this device or a file.
// Its best stream's first 256 KB come with it (Instant start: stream.rs), so it starts the moment it's played; and a
// song whose start is kept from before, its upload known, starts from that while its address is found.
// And while YouTube limits the connection, a song played is its preview now, and its full song later: looked for every
// 9 s, played from its start when it comes (index.html: fullLater).
// Audius (index.html: audiusFor): the artist's own upload of a song there, at 320 kbps, plays it — looked for alongside
// YouTube as a song loads (uploads::resolve) and for the next song ahead; only theirs, on their own verified account, by
// the song's very name, at its album recording's length, never a remix or a live take; through the app's door, its file
// fetched once; its stream failing, the song from YouTube.
use crate::model::{Player, Repeat, Track};
use crate::uploads::{self, Ready};
use crate::{flow, net, search, stream, App};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// What a press of this part's does: Act::Ahead(..) in a screen's `acts`, done in ahead_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// The tests' aheadnext:n — Search's nth result, as its ⋯ › Play next.
    PlayNext(Track),
    /// The tests' aheadfast — the next song looked for 1.5 s in, not 15 (the full song's 9 s stay: the guard's).
    Fast,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Ahead(..))` (then `ctx.request_repaint()`), taken in ahead_msg.
pub enum Msg {
    /// A song looked up ahead (which lookup it was, the song, the quality asked for): what to play for it, or why not.
    Found(u64, Track, &'static str, Result<Ready, String>),
    /// The preview playing's full song looked for (which load of it, the song): its stream there now, none of its
    /// uploads found (false), or why not.
    Later(u64, Track, Result<bool, String>),
}

// a song playing as its preview while YouTube limits the connection: its full song looked for (index.html: fullLater)
struct Later {
    load: u64,    // (the song load it's for: another since, and it's over)
    t: Track,
    at: f64,      // (the next look)
    left: u32,    // (looks left)
    asking: bool, // (one under way)
}

// the next song's stream, found: whose, at what quality, and what to play
struct Found {
    id: String,
    title: String,
    q: &'static str,
    r: Ready,
}

/// What it remembers while the app runs: App.ahead.
#[derive(Default)]
pub struct State {
    n: u64,               // (which lookup: an answer for an earlier one is dropped)
    found: Option<Found>, // (the next song's stream, found)
    looking: String,      // (the song being looked up: its name)
    sig: Option<u64>,     // (the queue as it was: changed, the next song is found at once)
    song: String,         // (the song playing: its id)
    armed: bool,          // (its fifteen seconds not begun: they begin once its sound and lyrics are in)
    due: Option<f64>,     // (when they're over)
    fast: bool,           // (the tests' aheadfast)
    handed: u32,          // (songs started from what was found ahead)
    limited_until: f64,   // (YouTube limiting the connection, seen: two minutes from then)
    meta: String,         // (the song playing whose kept start's description was kept: its upload)
    later: Option<Later>, // (the preview playing's full song, looked for)
    seen: u64,            // (the song load whose stream was seen: what it is, said as the page says it)
    said_limited: Option<f64>, // (YouTube limiting the connection, said: when — once in ten minutes)
}

/// The song Next would play now (index.html: nextUp): one added by hand first; shuffling, this go round's next — none at
/// its end (with Repeat all, Next draws another go round: which song starts it isn't known yet, so nothing's fetched for
/// a guess); else the list's next, or, with Repeat all at its end, its first.
pub fn next_of(pl: &mut Player) -> Option<Track> {
    if let Some(t) = pl.up_next.first() {
        return Some(t.clone());
    }
    if pl.shuffling() {
        return pl.shuffle_order().into_iter().next();
    }
    pl.queue.get(pl.qi + 1).or_else(|| pl.queue.first().filter(|_| pl.repeat == Repeat::All)).cloned()
}

// the queue as it stands — its songs, the place in it, shuffle: another, and the next song is found at once
fn sig(pl: &Player) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (pl.qi, pl.shuffling(), pl.up_next.len()).hash(&mut h);
    for t in pl.queue.iter().chain(&pl.up_next) {
        t.id.hash(&mut h);
    }
    h.finish()
}

/// The artist's own upload of a song on Audius (an open music platform, with a public API for apps): its MP3, at 320 kbps.
#[derive(Clone, Debug)]
pub struct Au {
    title: String,
    artist: String,
    verified: bool,
    pub dur: f64,
    pub url: String, // (its length and its stream: saved.rs saves it from there)
}

// what Audius had for each song this run (None: nothing that's the song), and the uploads whose stream failed
#[derive(Default)]
struct Aus {
    had: HashMap<String, Option<Au>>,
    bad: HashSet<String>,
}

fn aus() -> &'static Mutex<Aus> {
    static A: OnceLock<Mutex<Aus>> = OnceLock::new();
    A.get_or_init(Default::default)
}

// Audius's tracks for a search (lib.js: audius), asked with the app's name as its API asks: those it streams to anyone,
// not those behind a gate
fn audius_search(q: &str) -> Result<Vec<Au>, String> {
    let url = format!("https://api.audius.co/v1/tracks/search?{}", net::query(&[("query", q), ("app_name", "NetherFlow")]));
    let j: Value = serde_json::from_str(&net::get(&url, &[("User-Agent", net::UA)])?).map_err(|e| e.to_string())?;
    let open = |t: &&Value| t["is_streamable"] != false && t["is_stream_gated"] != true;
    Ok(j["data"].as_array().into_iter().flatten().filter(open).filter_map(|t| {
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        let id = t["id"].as_str().filter(|id| !id.is_empty())?;
        Some(Au { title: s(&t["title"]), artist: s(&t["user"]["name"]), verified: t["user"]["is_verified"] == true, dur: t["duration"].as_f64().unwrap_or(0.), url: format!("https://api.audius.co/v1/tracks/{}/stream?app_name=NetherFlow", net::enc(id)) })
    }).collect())
}

// "Artist - Song", "Artist: Song" on Audius: the song's name after the artist's (index.html: audiusFor's lead)
fn after_artist(title: &str, first: &str) -> String {
    let n = first.chars().count();
    if title.chars().take(n).collect::<String>().to_lowercase() != first.to_lowercase() {
        return title.to_string();
    }
    let rest: String = title.chars().skip(n).collect();
    rest.trim_start().strip_prefix(['-', '–', '—', ':']).map_or(title.to_string(), |r| r.trim_start().to_string())
}

// the one that's the song (index.html: audiusFor, Legal's conditions): on the artist's own verified account, by their
// very name; the song's very name; the album recording's length, within 2 s; not a remix, a live take or another version
fn audius_pick(list: &[Au], first: &str, name: &str, dur: f64) -> Option<Au> {
    let flat = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    list.iter().find(|a| a.verified && flat(&a.artist) == flat(first) && (a.dur - dur).abs() <= 2. && !search::is_modded_name(&a.title, "", "") && search::same_words(&search::clean(&after_artist(&a.title, first)), name)).cloned()
}

/// The artist's own upload of a song on Audius, when it's there (index.html: audiusFor): asked once a run for each song
/// — given up on after 2.5 s — and never for one found on YouTube; one whose stream failed, not again. None: none.
pub fn audius_for(t: &Track) -> Option<Au> {
    if !audius_asks(t) {
        return None;
    }
    let had = aus().lock().unwrap().had.get(&t.id).cloned();
    let a = match had {
        Some(a) => a,
        None => {
            // (asked this moment for the next song too: that one answer)
            static ASKING: OnceLock<flow::Once<Option<Au>>> = OnceLock::new();
            ASKING.get_or_init(Default::default).ask(&t.id, || {
                let had = aus().lock().unwrap().had.get(&t.id).cloned();
                if let Some(a) = had {
                    return Ok(a);
                }
                let (first, name) = (search::first_artist(&t.artist).trim().to_string(), search::clean(&t.title));
                let (tx, rx) = std::sync::mpsc::channel();
                let q = format!("{first} {name}");
                std::thread::spawn(move || {
                    let _ = tx.send(audius_search(&q));
                });
                let list = rx.recv_timeout(Duration::from_millis(2500)).ok().and_then(Result::ok).unwrap_or_default();
                let a = audius_pick(&list, &first, &name, t.dur);
                aus().lock().unwrap().had.insert(t.id.clone(), a.clone());
                Ok(a)
            })
            .ok()
            .flatten()
        }
    };
    a.filter(|a| !audius_bad(&a.url))
}

// a song Audius is asked about: not one found on YouTube (that very upload plays it), and one with a name, an artist
// and a length to know it by
fn audius_asks(t: &Track) -> bool {
    t.yt.is_empty() && t.dur > 0. && !search::first_artist(&t.artist).trim().is_empty() && !search::clean(&t.title).is_empty() && net::on()
}

/// Audius's answer for a song as it loads (uploads::resolve): known now — none for a song it isn't asked about, or what
/// it said before; or being asked, on a thread of its own, the answer to come on the channel.
pub fn audius_now(t: &Track) -> Result<Option<Au>, std::sync::mpsc::Receiver<Option<Au>>> {
    if !audius_asks(t) {
        return Ok(None);
    }
    let had = aus().lock().unwrap().had.get(&t.id).cloned();
    if let Some(a) = had {
        return Ok(a.filter(|a| !audius_bad(&a.url)));
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let song = t.clone();
    std::thread::spawn(move || {
        let _ = tx.send(audius_for(&song));
    });
    Err(rx)
}

/// What to play for it: its MP3 through the app's door (stream.rs fetches the file once — each ask is a play there).
pub fn audius_ready(door: u16, a: &Au) -> Ready {
    Ready { url: stream::address(door, &a.url, AUDIUS), vid: String::new(), itag: 0, mime: AUDIUS.into(), bitrate: 320_000, dur: a.dur, loud: 0., preview: None }
}
const AUDIUS: &str = "audio/mpeg";

/// An Audius upload whose stream failed (the door saw it): not played again this run — the song from YouTube instead
/// (index.html: playerError's audiusBad).
pub fn audius_failed(url: &str) {
    aus().lock().unwrap().bad.insert(url.to_string());
}

/// An Audius upload whose stream failed this run (not asked for again).
pub fn audius_bad(url: &str) -> bool {
    aus().lock().unwrap().bad.contains(url)
}

// a song's Audius upload known already (nothing to wait for): that's what plays it
fn audius_known(t: &Track) -> bool {
    let a = aus().lock().unwrap();
    a.had.get(&t.id).is_some_and(|x| x.as_ref().is_some_and(|x| !a.bad.contains(&x.url)))
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn ahead_start(&mut self) {
        stream::instant(self.store.dir().map(|d| d.join("heads")), self.instant_on());
    }

    pub fn ahead_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::PlayNext(t) => self.act(ctx, crate::Act::Enqueue(t, true)),
            Act::Fast => self.ahead.fast = true,
        }
    }

    pub fn ahead_msg(&mut self, m: Msg) {
        match m {
            Msg::Found(n, t, q, r) => {
                if n != self.ahead.n {
                    return; // (another song looked up since)
                }
                self.ahead.looking.clear();
                match r {
                    Ok(r) => {
                        self.note(format!("ahead found {} | {} | itag {} | {q}", t.title, r.vid, r.itag));
                        if q == "best" {
                            self.keep_meta(&r);
                        }
                        self.ahead.found = Some(Found { id: t.id, title: t.title, q, r });
                    }
                    Err(e) => self.note(format!("ahead not found {} | {e}", t.title)),
                }
            }
            Msg::Later(load, t, r) => {
                if load != self.load || !self.ahead.later.as_ref().is_some_and(|l| l.load == load) {
                    return; // (another song since, or this one again)
                }
                match r {
                    // (there now: played from its start, the preview over — FlowStream has its stream, nothing's asked again)
                    Ok(true) => {
                        self.ahead.later = None;
                        self.note(format!("ahead full song now {}", t.title));
                        self.say(format!("{}: the full song now", t.title));
                        self.start(t, 0.);
                    }
                    // (another reason than the limit: not looked for again)
                    Err(e) if flow::kind(&e) != "limited" => {
                        self.ahead.later = None;
                        self.note(format!("ahead full song later {} | {e}", t.title));
                    }
                    r => {
                        self.note(format!("ahead full song later {} | {}", t.title, r.as_ref().err().map_or("none of its uploads found", String::as_str)));
                        if r.is_err() {
                            self.note_limited();
                        }
                        let now = self.t;
                        if let Some(l) = self.ahead.later.as_mut() {
                            (l.asking, l.at, l.left) = (false, now + 9., l.left - 1);
                        }
                        self.ahead.later.take_if(|l| l.left == 0);
                    }
                }
            }
        }
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it.
    pub fn ahead_song(&mut self, t: &Track, _at: f64) {
        let st = &mut self.ahead;
        (st.song, st.armed, st.due) = (t.id.clone(), true, None);
        st.sig = Some(sig(&self.pl));
    }

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn ahead_row(&self, label: &str) -> Option<String> {
        match label {
            "Instant start" => Some(if self.instant_on() { "On" } else { "Off" }.into()),
            "Kept song starts" => Some(String::new()),
            _ => None,
        }
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn ahead_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            // (Off: the kept starts deleted, and none kept from now on — index.html: setInstant)
            "Instant start" => {
                self.store.set("netherflow.instant", if v == "Off" { "Off" } else { "" });
                stream::instant(self.store.dir().map(|d| d.join("heads")), v != "Off");
                if v == "Off" {
                    self.forget_kept();
                }
            }
            "Kept song starts" => {
                self.forget_kept();
                self.say("Cleared: songs start as usual till you play them again");
            }
            _ => return false,
        }
        true
    }

    // Settings › Instant start (index.html: instantOn — on till it's turned off)
    fn instant_on(&self) -> bool {
        self.store.get("netherflow.instant") != "Off"
    }

    // the kept starts deleted (index.html: forgetKept): what's kept to play one at once, and the starts themselves
    fn forget_kept(&mut self) {
        self.store.set("netherflow.kept", "");
        stream::forget_starts();
    }

    // what a song's kept start needs to play before its address is found — its kind of sound, loudness and length (and
    // its format and rate, after the page's three) — kept with Instant start on, the newest 100 (index.html: fsKeep)
    fn keep_meta(&mut self, r: &Ready) {
        if !self.instant_on() || r.vid.is_empty() {
            return;
        }
        let mut all: Vec<Value> = serde_json::from_str(self.store.get("netherflow.kept")).unwrap_or_default();
        all.retain(|e| e[0] != r.vid.as_str());
        all.push(json!([r.vid, [r.mime.split(';').next().unwrap_or("").trim(), r.loud, r.dur, r.itag, r.bitrate]]));
        let over = all.len().saturating_sub(100);
        all.drain(..over);
        self.store.set("netherflow.kept", serde_json::to_string(&all).unwrap_or_default());
    }

    // a song whose start is kept, and whose upload is known without asking: played from its start at once, its address
    // found meanwhile and handed over (index.html: fsStream's kept start) — Best only, the first try only
    fn kept_start(&mut self, t: &Track, q: &str) -> Option<Ready> {
        if q != "best" || !self.instant_on() || self.tries > 0 || !net::on() {
            return None;
        }
        let vid = uploads::known_for(t, self.uploads.get(&t.id).map_or(&[], |v| v.as_slice()))?;
        let all: Vec<Value> = serde_json::from_str(self.store.get("netherflow.kept")).ok()?;
        let k = &all.iter().find(|e| e[0] == vid.as_str())?[1];
        let mime = k[0].as_str().filter(|m| !m.is_empty())?.to_string();
        if !stream::has_start(&vid) {
            return None;
        }
        let (url, token) = stream::late_address(self.door, &mime, &vid);
        let id = vid.clone();
        std::thread::spawn(move || {
            let u = net::front(|| flow::audio(&id, "best", &crate::can_play())).map_or(String::new(), |s| s.url);
            stream::hand_over(&token, &u);
        });
        self.note(format!("ahead kept start {} | {vid}", t.title));
        let n = |i: usize| k[i].as_f64().unwrap_or(0.);
        Some(Ready { url, vid, itag: n(3) as u64, mime, bitrate: n(4) as u64, dur: n(2), loud: n(1), preview: None })
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    /// aheadnext:n — Search's nth result played next; aheadfast — the next song looked for 1.5 s in, not 15.
    pub fn ahead_named(&self, name: &str, arg: &str) -> Option<Act> {
        match name {
            "aheadnext" => Some(Act::PlayNext(self.finder.res.as_ref()?.list.get(arg.parse::<usize>().ok()?)?.clone())),
            "aheadfast" => Some(Act::Fast),
            _ => None,
        }
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn ahead_log(&self) -> Vec<String> {
        let found = self.ahead.found.as_ref().map_or("-", |f| f.title.as_str());
        let looking = if self.ahead.looking.is_empty() { "-" } else { self.ahead.looking.as_str() };
        let (kept, quick) = stream::starts_kept();
        vec![format!("   ahead found {found} | looking {looking} | handed {} | limited {} | instant {} | starts kept {kept} | quick starts {quick}", self.ahead.handed, self.ahead_limited(), self.instant_on())]
    }

    /// Every frame, after the threads' messages are taken and before anything is drawn (keep it quick: never wait here).
    pub fn ahead_tick(&mut self, ctx: &egui::Context) {
        // (the queue changed — a song added, taken out or moved, shuffle, Autoplay's picks: index.html's queueChanged)
        let now = sig(&self.pl);
        if self.ahead.sig.replace(now).is_some_and(|was| was != now) {
            self.look_ahead("the queue changed");
        }
        // (the song playing's best stream: what its kept start needs, kept — index.html: fsStream's fsKeep)
        if let Some(r) = self.fs.as_ref().filter(|f| f.vid != self.ahead.meta && f.preview.is_none() && f.url.contains("&id=")).cloned() {
            self.ahead.meta = r.vid.clone();
            self.keep_meta(&r);
        }
        // (the song's sound found, and its lyrics: fifteen seconds from then — playTrack's last line)
        let here = self.pl.current.as_ref().is_some_and(|c| c.id == self.ahead.song);
        if self.ahead.armed && here && self.fs.is_some() && !self.lyrics_busy() {
            self.ahead.armed = false;
            self.ahead.due = Some(self.t + if self.ahead.fast { 1.5 } else { 15. });
        }
        if let Some(d) = self.ahead.due {
            if self.t < d {
                ctx.request_repaint_after(Duration::from_secs_f64(d - self.t));
            } else {
                self.ahead.due = None;
                if here {
                    self.look_ahead("15 s in");
                }
            }
        }
        // (a song's stream found, once a load: the artist's own upload on Audius — said so; a preview because YouTube is
        // limiting the connection — said so, and its full song looked for every 9 s, the guard letting a check through
        // every 8, for a minute and a half: index.html's source, fullLater)
        // (Audius's by its own address: a podcast's MP3 through its door has no video either — shows.rs)
        let seen = self.fs.as_ref().filter(|_| self.ahead.seen != self.load).map(|f| (f.preview.as_deref() == Some(uploads::LATER), f.mime == AUDIUS && f.vid.is_empty() && f.url.contains("api.audius.co")));
        if let Some((later, au)) = seen {
            self.ahead.seen = self.load;
            if au {
                self.status = if self.pl.current.as_ref().is_some_and(|c| c.id.starts_with("au:")) { "◆ full song | from Audius" } else { "◆ full song | Audius 320 kbps" }.into(); // (a song of Audius's own catalogue: audius.rs)
            }
            if let Some(t) = self.pl.current.clone().filter(|_| later) {
                self.status = "◇ 30s preview | YouTube is slowing you down, full song soon".into();
                self.note_limited();
                self.ahead.later = Some(Later { load: self.load, t, at: self.t + 9., left: 10, asking: false });
            }
        }
        self.ahead.later.take_if(|l| l.load != self.load); // (another song since, or this one again)
        match self.ahead.later.as_ref().filter(|l| !l.asking).map(|l| l.at - self.t) {
            Some(d) if d > 0. => ctx.request_repaint_after(Duration::from_secs_f64(d)),
            Some(_) => self.full_later(),
            None => {}
        }
    }

    /// A found song about to load: its stream, if it was found ahead (load_song plays it at once). None: looked for now.
    pub fn ahead_ready(&mut self, t: &Track) -> Option<crate::uploads::Ready> {
        // (its artist's own upload on Audius, known already: that plays — load_song's thread has it at once)
        if audius_known(t) {
            return None;
        }
        let q = self.quality();
        if let Some(f) = self.ahead.found.take_if(|f| f.id == t.id && f.q == q) {
            // (its address not trusted any more: looked for afresh)
            if flow::trusted(&f.r.vid) {
                self.ahead.handed += 1;
                self.note(format!("ahead handed {} | {}", t.title, f.r.vid));
                return Some(f.r);
            }
        }
        self.kept_start(t, q)
    }

    // Sound › Quality, as the stream's asked for
    pub(crate) fn quality(&self) -> &'static str {
        match self.store.get("netherflow.quality") {
            "Auto" if crate::phone::metered() => "normal", // (a phone's: the best on Wi-Fi)
            "Normal" => "normal",
            "Data saver" => "low",
            _ => "best",
        }
    }

    // YouTube limiting this connection (index.html: ytLimited): its guard's own, or seen here in the last two minutes
    fn ahead_limited(&self) -> bool {
        net::limited() || self.t < self.ahead.limited_until
    }

    // YouTube limiting this connection, seen for the song playing (index.html: noteLimited): nothing looked up ahead for
    // two minutes from now; said once in ten minutes
    fn note_limited(&mut self) {
        self.ahead.limited_until = self.t + 120.;
        if self.ahead.said_limited.is_none_or(|s| self.t - s > 600.) {
            self.ahead.said_limited = Some(self.t);
            self.toast = Some(("YouTube is slowing you down for now: songs may start late.".into(), self.t, self.t + 9.));
        }
    }

    // the preview playing's full song looked for (index.html: fullLater's look): its upload, then its stream — FlowStream
    // keeps that for the play
    fn full_later(&mut self) {
        let Some(l) = self.ahead.later.as_mut() else { return };
        l.asking = true;
        let t = l.t.clone();
        self.note(format!("ahead full song later {} | looking", t.title));
        let (tx, ctx, load, q, known) = (self.tx.clone(), self.ctx.clone(), self.load, self.quality(), self.uploads.get(&t.id).cloned().unwrap_or_default());
        std::thread::spawn(move || {
            let r = uploads::videos_for(&t, &known).and_then(|v| match v.first() {
                Some(v) => flow::audio(&v.id, q, &crate::can_play()).map(|_| true),
                None => Ok(false),
            });
            let _ = tx.send(crate::Msg::Ahead(Msg::Later(load, t, r)));
            ctx.request_repaint();
        });
    }

    // the song's lyrics still being found (the lyrics part's own line says so)
    // ponytail: read from lyrics.rs's log line; a flag of its own once the parts are merged
    fn lyrics_busy(&self) -> bool {
        self.lyrics_log().first().is_some_and(|l| l.contains("| finding the lyrics |"))
    }

    // the song Next would play: its upload and stream found on a thread (index.html: prefetchNext) — not while YouTube
    // is limiting the connection, not a file or a song saved on this device, nothing again for one found already
    fn look_ahead(&mut self, why: &str) {
        if self.ahead_limited() || !net::on() {
            return;
        }
        let Some(n) = next_of(&mut self.pl) else { return };
        if !n.src.is_empty() || self.saved_file(&n).is_some() {
            return;
        }
        let q = self.quality();
        if self.ahead.found.as_ref().is_some_and(|f| f.id == n.id && f.q == q && flow::trusted(&f.r.vid)) {
            return;
        }
        self.ahead.n += 1;
        self.ahead.looking = n.title.clone();
        self.note(format!("ahead looking {} | {why}", n.title));
        let (tx, ctx, door, k, known) = (self.tx.clone(), self.ctx.clone(), self.door, self.ahead.n, self.uploads.get(&n.id).cloned().unwrap_or_default());
        // (its artist's own upload on Audius, looked for at the same moment: kept for when it plays)
        let song = n.clone();
        std::thread::spawn(move || audius_for(&song));
        std::thread::spawn(move || {
            // (its best upload's: the one it'd play — index.html: v[0]); the best stream's first 256 KB fetched too, a
            // quick start (index.html: /_fs/ahead)
            let r = uploads::videos_for(&n, &known).and_then(|v| {
                let v = v.into_iter().next().ok_or("not found on YouTube")?;
                let s = flow::audio(&v.id, q, &crate::can_play())?;
                Ok((s.url.clone(), uploads::ready(door, &v.id, q, s)))
            });
            let start = r.as_ref().ok().filter(|_| q == "best").map(|(u, r)| (r.vid.clone(), u.clone()));
            let _ = tx.send(crate::Msg::Ahead(Msg::Found(k, n, q, r.map(|x| x.1))));
            ctx.request_repaint();
            if let Some((vid, u)) = start {
                stream::fetch_start(&vid, &u);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(n: usize) -> Vec<Track> {
        (0..n).map(|i| Track { id: i.to_string(), title: format!("Song {i}"), ..Default::default() }).collect()
    }

    #[test]
    fn the_next_song_is_the_one_next_would_play() {
        let mut pl = Player::new(7);
        let id = |t: Option<Track>| t.map(|t| t.id);
        assert_eq!(id(next_of(&mut pl)), None, "nothing playing: nothing next");
        pl.play_list(&list(3), 1);
        assert_eq!(id(next_of(&mut pl)), Some("2".into()), "the list's next");
        pl.next();
        pl.next();
        assert_eq!(id(next_of(&mut pl)), None, "the list's end");
        pl.repeat = Repeat::All;
        assert_eq!(id(next_of(&mut pl)), Some("1".into()), "Repeat all: the list's first again (the list, from the song picked)");
        pl.enqueue(Track { id: "x".into(), ..Default::default() }, false);
        assert_eq!(id(next_of(&mut pl)), Some("x".into()), "a song added by hand first");
        let before = sig(&pl);
        pl.up_next.clear();
        assert_ne!(before, sig(&pl), "taken out again: the queue changed");
        // shuffling: what Next plays is what was found
        pl.set_shuffle(true);
        let ahead = id(next_of(&mut pl));
        assert_eq!(ahead, id(pl.next()));
        assert_eq!(id(next_of(&mut pl)), id(pl.next()));
        // a go round's end, with Repeat all: none — Next draws another go round, so nothing is fetched for a guess
        assert_eq!(id(next_of(&mut pl)), None);
        assert!(pl.next().is_some(), "Next: another go round");
    }

    #[test]
    fn only_the_artists_own_upload_on_audius_is_the_song() {
        let au = |title: &str, artist: &str, verified: bool, dur: f64| Au { title: title.into(), artist: artist.into(), verified, dur, url: format!("{title}|{artist}|{dur}") };
        let pick = |list: Vec<Au>| audius_pick(&list, "Crystal Fen", "Crystal Orchard", 212.).map(|a| a.url);
        // a fan's, one not on a verified account, a remix, a live take, another length, another song: none of them it
        let others = vec![au("Crystal Orchard", "Crystal Fen Fans", true, 212.), au("Crystal Orchard", "Crystal Fen", false, 212.), au("Crystal Orchard (Remix)", "Crystal Fen", true, 212.), au("Crystal Orchard - Live", "Crystal Fen", true, 212.), au("Crystal Orchard", "Crystal Fen", true, 230.), au("Crystal Orchards", "Crystal Fen", true, 212.)];
        assert_eq!(pick(others), None);
        // theirs, 2 s off at most, its name after theirs; their name however it's spaced or written
        assert_eq!(pick(vec![au("Crystal Orchard (Remix)", "Crystal Fen", true, 212.), au("CRYSTAL FEN – Crystal Orchard", "crystalfen", true, 214.)]), Some("CRYSTAL FEN – Crystal Orchard|crystalfen|214".into()));
        assert!(pick(vec![au("Crystal Fen: Crystal Orchard", "Crystal Fen", true, 211.)]).is_some());
        assert_eq!(after_artist("Crystal Fen Orchard", "Crystal Fen"), "Crystal Fen Orchard", "no dash after the artist's name: the name as it is");
    }
}
