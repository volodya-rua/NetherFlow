// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The library's pictures got ready at the start (the user's word, 22 Dec: "load all the images and all when the user
//! starts the app so that when they open the images would be there for the folders and all"). Once the start's film
//! is over and the app has been up a moment, every cover the library shows — liked songs, Downloads, each playlist's
//! songs, the albums saved, what was played lately — is made sure of where covers are kept between runs (screen.rs's
//! COVER_DIR), and kept there for good: never asked of the internet again. And each folder's first screen — its card's
//! four first, then its rows in the order its page shows them — is made ready to draw, so a folder opened shows every
//! cover in its first frame.
//!
//! All on a thread of its own: one picture asked of the internet at a time, each server a quarter of a second apart at
//! least; one that says "too many" (429) or fails on its side is left alone for ten minutes (screen.rs's rest, as a
//! page's own asks are), its pictures asked when that's over; one that fails for good is never asked again this run.
//! Made ready one a frame at most, the thread busy a third of its time at most, so no frame waits for them. On the
//! phone the pictures are Kotlin's own (Images.kt): it is told which to make ready once they're kept here.
use crate::model::Track;
use crate::{screen, App, View};
use eframe::egui;
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How many covers are made ready to draw: about 0.5 MB each on the graphics card (300 across, with their smaller
/// copies; frosted ones only for home's: screen.rs) — 200 MB at most, on top of the 300 a page's own asks keep (screen.rs's thin).
const READY: usize = 400;
/// A folder's first screen: its rows (77 tall: nine on a 1080p screen, a few more for the wheel's first turn).
const ROWS: usize = 12;
/// Each picture server asked this far apart at least.
const GAP: Duration = Duration::from_millis(250);

/// A cover to make sure of: its song (its id among the covers, its picture's address, its file), the size it's asked
/// at (0: a row's, screen.rs's urls_of; else as the phone's pictures ask, phone.rs's cover_urls) and its addresses so
/// (none: a song file's own, made on the warm-up's thread); whether it's on a folder's first screen, and made ready.
struct Job {
    t: Track,
    px: u32,
    urls: String,
    first: bool,
    make: bool,
}
fn job(t: &Track, px: u32, first: bool) -> Job {
    let t = Track { id: t.id.clone(), art: t.art.clone(), src: t.src.clone(), yt: t.yt.clone(), ..Default::default() };
    Job { t, px, urls: String::new(), first, make: first && px == 0 && !crate::phone::on() }
}

// (the frames' side: never locked by the warm-up's thread)
struct St {
    clear: f64,  // (the app's time the start's film last covered it)
    jobs: usize, // (covers to make sure of, and to make ready)
    ready: usize,
    phone: Option<String>, // (what the phone's pictures make ready, said once it's kept here)
    drawn: String,         // (the page drawn last frame, and the one before: warm_frame)
    before: String,
}
static ST: Mutex<St> = Mutex::new(St { clear: 0., jobs: 0, ready: 0, phone: None, drawn: String::new(), before: String::new() });
fn st() -> std::sync::MutexGuard<'static, St> {
    ST.lock().unwrap_or_else(|e| e.into_inner())
}
// (the thread's side: how far it's come)
static BEGUN: AtomicBool = AtomicBool::new(false);
static FIRSTS: AtomicBool = AtomicBool::new(false); // (the first screens' all kept)
static DONE: AtomicBool = AtomicBool::new(false);
static MADE: AtomicUsize = AtomicUsize::new(0);
static KEPT: AtomicUsize = AtomicUsize::new(0);
static ASKED: AtomicUsize = AtomicUsize::new(0);
static FAILED: AtomicUsize = AtomicUsize::new(0);

// (a song with a picture of its own to show: a found song's address, or a song file; a pretend song's is made up)
fn has_pic(t: &Track) -> bool {
    (!t.art.is_empty() || !t.src.is_empty()) && !t.id.starts_with("demo:")
}

/// The covers in the order they're got: each folder's first screen (its card's four, then its rows as its page orders
/// them), a row of each folder at a time — READY of them made ready —; then every other song of every folder, kept only.
fn order<'a>(folders: &'a [(&'a [Track], Vec<Track>)]) -> Vec<(&'a Track, bool)> {
    let firsts: Vec<Vec<&Track>> = folders
        .iter()
        .map(|(kept, shown)| {
            let mut seen = HashSet::new();
            kept.iter().take(12).filter(|t| has_pic(t)).take(4).chain(shown.iter()).filter(|t| has_pic(t) && seen.insert(t.id.as_str())).collect()
        })
        .collect();
    let (mut out, mut seen) = (Vec::new(), HashSet::new());
    for d in 0..ROWS + 4 {
        for f in &firsts {
            if let Some(t) = f.get(d).filter(|t| seen.insert(t.id.as_str())) {
                out.push((*t, out.len() < READY));
            }
        }
    }
    for (kept, _) in folders {
        out.extend(kept.iter().filter(|t| has_pic(t) && seen.insert(t.id.as_str())).map(|t| (t, false)));
    }
    out
}

impl App {
    /// Each frame (main.rs's parts_tick): the warm-up begun once the start's film has been over a moment and the first
    /// frames are drawn.
    pub(crate) fn warm_tick(&mut self, ctx: &egui::Context) {
        if BEGUN.load(Relaxed) {
            return;
        }
        let mut s = st();
        if crate::intro::covers() {
            s.clear = self.t;
            return;
        }
        if self.t < 2.5_f64.max(s.clear + 1.5) || self.n < 30 {
            return;
        }
        BEGUN.store(true, Relaxed);
        drop(s);
        let jobs = self.warm_jobs();
        let mut s = st();
        (s.jobs, s.ready) = (jobs.len(), jobs.iter().filter(|j| j.make).count());
        drop(s);
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("covers-warm".into()).spawn(move || warm(jobs, ctx));
    }

    // every folder's songs: as kept (its card's), and its first screen as its page orders them
    fn warm_jobs(&self) -> Vec<Job> {
        let first = |v: &View, kept: &[Track]| -> Vec<Track> {
            let sort = self.sort_of(v);
            if sort == "Custom" { kept.iter().take(ROWS).cloned().collect() } else { crate::library::view(kept.to_vec(), "", sort, *v == View::Liked).into_iter().take(ROWS).collect() }
        };
        let (saved, albums) = (self.saved_list(), self.artist_saved().into_iter().map(|a| a.0).collect::<Vec<_>>());
        let mut folders: Vec<(&[Track], Vec<Track>)> = vec![(&self.lib.liked[..], first(&View::Liked, &self.lib.liked)), (&saved[..], first(&View::Saved, &saved))];
        folders.extend(self.lib.playlists.iter().map(|p| (&p.tracks[..], first(&View::Playlist(p.id.clone()), &p.tracks))));
        folders.extend(albums.iter().map(|t| (std::slice::from_ref(t), Vec::new())));
        folders.push((&self.lib.recent[..], self.lib.recent.clone()));
        let order = order(&folders);
        // (the phone: its rows' pictures and its cards' — Kotlin's own, from those kept here: phone.rs's art, faces)
        if crate::phone::on() {
            let rows: Vec<String> = order.iter().filter(|(_, make)| *make).map(|(t, _)| crate::phone::art(t)).collect();
            let faces: Vec<serde_json::Value> = folders.iter().map(|(kept, _)| crate::phone::pages::faces(kept)).collect();
            st().phone = Some(json!({ "rows": rows, "faces": faces }).to_string());
        }
        let mut jobs: Vec<Job> = order
            .into_iter()
            .filter(|(t, first)| (*first && !crate::phone::on()) || t.src.is_empty()) // (a song file's own: nothing to keep)
            .map(|(t, first)| job(t, 0, first))
            .collect();
        if crate::phone::on() {
            jobs.extend(phone_faces(&folders, (85. * self.ctx.pixels_per_point()).round() as u32));
        }
        // (those made already — home's, at the start — kept ready all the same, never made twice)
        let mut ready = screen::READY.lock().unwrap_or_else(|e| e.into_inner());
        for j in jobs.iter_mut().filter(|j| j.make) {
            ready.insert(j.t.id.clone());
            j.make = !matches!(self.covers.get(&j.t.id), Some(Some(_)));
        }
        jobs
    }

    /// Each frame as it's drawn (screen.rs's draw): the frame before's covers — for the tests, a page's first frame said:
    /// how many covers it drew with their picture, and without.
    pub(crate) fn warm_frame(&mut self) {
        let [shown, blank] = [0, 1].map(|i| screen::DRAWN[i].swap(0, Relaxed));
        if self.o.log.is_none() {
            return;
        }
        let page = format!("{:?}", self.page);
        let mut s = st();
        if s.drawn != s.before {
            self.note(format!("first frame of {}: covers {shown} with their picture, {blank} without", s.drawn));
        }
        s.before = std::mem::replace(&mut s.drawn, page);
    }

    /// Its line in the tests' log.
    pub(crate) fn warm_log(&self) -> Vec<String> {
        let s = st();
        vec![format!(
            "   warm {} | ready {} of {} | kept {} of {} | asked {} | failed {} | covers {} | {:.0} MB",
            if DONE.load(Relaxed) { "done" } else if BEGUN.load(Relaxed) { "on" } else { "waiting" },
            MADE.load(Relaxed),
            s.ready,
            KEPT.load(Relaxed),
            s.jobs,
            ASKED.load(Relaxed),
            FAILED.load(Relaxed),
            self.covers.len(),
            screen::covers_mb(&self.covers)
        )]
    }
}

// (the phone's cards' pictures, a size up from their rows' on many phones: a quarter of a 170 dp card is `px` across —
// phone.rs's cover_urls, as Kotlin asks for it — kept too)
fn phone_faces(folders: &[(&[Track], Vec<Track>)], px: u32) -> Vec<Job> {
    let mut out = Vec::new();
    for (kept, _) in folders {
        let mut seen = HashSet::new();
        // (as phone/pages.rs's faces picks them)
        for t in kept.iter().filter(|t| (!t.art.is_empty() || !t.src.is_empty()) && seen.insert(if t.art.is_empty() { t.id.as_str() } else { t.art.as_str() })).take(4).filter(|t| t.src.is_empty()) {
            out.push(job(t, px, true));
        }
    }
    out
}

/// What the phone's own pictures make ready (phone.rs's phone_out, once): said when the first screens' are kept here.
pub(crate) fn phone_list() -> Option<String> {
    if FIRSTS.load(Relaxed) { st().phone.take() } else { None }
}

// (a cover's picture from this device — one saved beside its song (saved.rs), a song file's own, one kept from before —;
// for one only kept, not made ready, that it's there is enough)
fn local(j: &Job) -> Option<(Vec<u8>, Option<screen::Src>)> {
    let at = j.urls.split(' ').next().and_then(screen::kept_at);
    if !j.make && at.as_ref().is_some_and(|f| f.exists()) {
        return Some((Vec::new(), None));
    }
    if let Some(b) = crate::saved::kept_cover(&j.t.id) {
        return Some((b, Some(screen::Src::Saved(j.t.id.clone()))));
    }
    if j.t.src.is_empty() {
        let at = at?;
        Some((std::fs::read(&at).ok()?, Some(screen::Src::Kept(at))))
    } else {
        Some((crate::tags::read(std::path::Path::new(&j.t.src)).cover?, Some(screen::Src::Tags(j.t.src.clone()))))
    }
}

enum Asked {
    Got(Vec<u8>),
    Again,   // (its server resting, or a page's ask fetching it: next round)
    Offline, // (no answer: the round's over)
    Gone,
}

// (a cover asked of the internet at its addresses in turn, each server in its turn — none that's resting —, kept)
fn ask(j: &Job, turns: &mut HashMap<String, Instant>) -> Asked {
    let Some(first) = j.urls.split(' ').next().filter(|u| !u.is_empty()) else { return Asked::Gone };
    let at = screen::kept_at(first);
    for u in j.urls.split(' ') {
        if screen::resting(u) {
            return Asked::Again;
        }
        let host = u.split_once("://").map_or(u, |x| x.1).split(['/', '?', '#']).next().unwrap_or("").to_string();
        if let Some(wait) = turns.get(&host).and_then(|t| t.checked_duration_since(Instant::now())) {
            std::thread::sleep(wait);
        }
        turns.insert(host, Instant::now() + GAP);
        let mine = at.as_deref().map(screen::fetching);
        if matches!(mine, Some(None)) {
            return Asked::Again; // (a page's ask has it: kept by the next round)
        }
        ASKED.fetch_add(1, Relaxed);
        match crate::net::bytes(u) {
            Ok(b) if crate::edges::pictures::decode(&b).is_some() => {
                if let Some(f) = &at {
                    screen::keep_cover(f, &b);
                }
                return Asked::Got(b);
            }
            Ok(_) => {}
            Err(e) => match e.strip_prefix("HTTP ").and_then(|c| c.parse::<u16>().ok()) {
                Some(c) if c == 429 || c >= 500 => {
                    screen::rest(u, screen::REST); // (ten minutes: a page's own asks wait too)
                    return Asked::Again;
                }
                Some(_) => {} // (not there at that address: the next)
                None => return Asked::Offline,
            },
        }
    }
    Asked::Gone
}

// the warm-up's thread: the covers made sure of in order, in rounds — those waiting for their server's rest, a page's
// ask or the internet, in the next round, half a minute on —, the first screens' made ready a few a frame
fn warm(mut jobs: Vec<Job>, ctx: egui::Context) {
    // (their addresses, and where each is kept: kept for good, never among the oldest dropped)
    let mut keep = screen::KEEP.lock().unwrap_or_else(|e| e.into_inner());
    for j in jobs.iter_mut().filter(|j| j.t.src.is_empty()) {
        j.urls = if j.px == 0 { screen::urls_of(&j.t) } else { crate::phone::cover_urls(&j.t.art, &crate::uploads::known_for(&j.t, &[]).unwrap_or_default(), j.px) };
        keep.extend(j.urls.split(' ').next().and_then(screen::kept_at));
    }
    drop(keep);
    let (firsts, rest): (Vec<Job>, Vec<Job>) = jobs.into_iter().partition(|j| j.first);
    let mut turns = HashMap::new();
    let mut later: Vec<Job> = Vec::new(); // (on mobile data: the first screens' not kept yet)
    for (k, queue) in [firsts, rest].into_iter().enumerate() {
        if k == 1 {
            FIRSTS.store(true, Relaxed);
            ctx.request_repaint();
        }
        let (mut queue, mut again): (VecDeque<Job>, Vec<Job>) = (std::mem::take(&mut later).into_iter().chain(queue).collect(), Vec::new());
        loop {
            let Some(job) = queue.pop_front() else {
                if again.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(30));
                queue = std::mem::take(&mut again).into();
                continue;
            };
            let got = match local(&job) {
                Some(found) => Some(found),
                None if job.urls.is_empty() || !crate::net::on() => None,
                // (a phone on mobile data: none asked for ahead — what's on the screen asks for its own —, the rest of
                // them once it's on Wi-Fi: looked at again every half a minute)
                None if crate::phone::metered() => {
                    if k == 0 {
                        later.push(job);
                    } else {
                        again.push(job);
                        again.extend(queue.drain(..));
                    }
                    continue;
                }
                None => match ask(&job, &mut turns) {
                    // (just fetched: kept where its address says, if covers are kept at all)
                    Asked::Got(b) => Some((b, job.urls.split(' ').next().and_then(screen::kept_at).map(screen::Src::Kept))),
                    Asked::Again => {
                        again.push(job);
                        continue;
                    }
                    Asked::Offline => {
                        again.push(job);
                        again.extend(queue.drain(..));
                        continue;
                    }
                    Asked::Gone => {
                        FAILED.fetch_add(1, Relaxed); // (never asked again this run)
                        None
                    }
                },
            };
            let Some((b, from)) = got else { continue };
            KEPT.fetch_add(1, Relaxed);
            if !job.make {
                continue;
            }
            let t0 = Instant::now();
            let Some(im) = crate::edges::pictures::decode(&b) else { continue };
            let im = screen::at_most(im, 300).to_rgba8();
            let m = screen::made(&ctx, egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im), &job.t.id, from);
            screen::WARMED.lock().unwrap_or_else(|e| e.into_inner()).push((job.t.id, m));
            MADE.fetch_add(1, Relaxed);
            ctx.request_repaint();
            // (busy a third of the time at most, one a frame at most — each frame takes it in, none while no frame's
            // drawn —, at the app's own priority: at the lowest, the frames waited on it while busy programs held it
            // back, 60 frames lost in 6 s)
            std::thread::sleep((t0.elapsed() * 2).max(Duration::from_millis(16)));
            while !screen::WARMED.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
    }
    DONE.store(true, Relaxed);
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str) -> Track {
        Track { id: id.into(), art: format!("https://is1-ssl.mzstatic.com/{id}/100x100bb.jpg"), ..Default::default() }
    }

    // the first screens first, a row of each folder at a time — a song in two folders once —, then the rest kept only
    #[test]
    fn first_screens_first_then_the_rest() {
        let a: Vec<Track> = (0..20).map(|i| song(&format!("a{i}"))).collect();
        let mut b: Vec<Track> = (0..3).map(|i| song(&format!("b{i}"))).collect();
        b.insert(1, Track { id: "bare".into(), ..Default::default() }); // (no picture: none to get)
        b.push(song("a0"));
        let shown_a: Vec<Track> = a.iter().rev().take(ROWS).cloned().collect(); // (its page's order: newest first)
        let folders = [(&a[..], shown_a), (&b[..], b.clone())];
        let o = order(&folders);
        let ids: Vec<&str> = o.iter().map(|(t, _)| t.id.as_str()).collect();
        assert_eq!(&ids[..6], ["a0", "b0", "a1", "b1", "a2", "b2"], "the cards' four, a folder at a time");
        assert!(!ids.contains(&"bare") && ids.iter().filter(|i| **i == "a0").count() == 1);
        assert_eq!(ids.len(), 23);
        let made: Vec<&str> = o.iter().filter(|x| x.1).map(|(t, _)| t.id.as_str()).collect();
        assert_eq!(made.len(), 4 + ROWS + 3, "a's four and its page's first screen, b's three");
        assert!(made.contains(&"a19") && made.contains(&"a8") && !made.contains(&"a7"), "a's page from its newest");
    }
}
