// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Extreme lyrics' music video (the mood menu: Extreme lyrics › Music video), as the page's "the music video": when
//! the song has an official music video it plays under the words — its picture only, muted (the sound is the song's
//! own stream) — in step with the song when the two are the same length (to 6 s: the video's intro), else from a fifth
//! of the way in (past the logos) and straight on; slowly drifting, in its own colours (wgsl/mv.wgsl), fading in and
//! out over 0.6 s, over the backdrop and under the words, which then show over it with their own glow alone
//! (extreme.wgsl's vid) and leave the looks on paper out. Only while Extreme lyrics show: hidden, it waits where
//! it is; looked for as the song pressed is, and the next one's while this one plays (mv_ahead), so it's up as the
//! song begins; with the row Off nothing is looked for, fetched or drawn.
//!
//! Found as the page finds it (YouTube's search for "<artist> <song> official video": by the artist, named for the
//! song, said to be its video — not a lyric video, its audio, a visualizer… —, near the song's length), and more: said
//! so in other words and languages, or its upload on the artist's own video channel; the artist's own channel's first,
//! each tried in turn till one's stream can be had (one wanting a sign-in or an age check, or no plain address, passed
//! over), its stream
//! picked by FlowStream from the same answer as the sound's (flow::video: the plain addresses only) and fetched
//! through the app's own door a megabyte at a time (stream.rs); decoded by Windows' Media Foundation on a thread of its
//! own, a few frames ahead, each frame's two planes (NV12) sent to the graphics card; on screen each frame the newest
//! whose time has come — dropped when it's late, held when it's early, never drifting. Windows only (Media
//! Foundation). Linux: its AV1 stream decoded by rav1d (mv/lin.rs), the rest the same; elsewhere the row says it's not
//! built yet.
#![cfg_attr(not(windows), allow(dead_code))]
use crate::model::Track;
use crate::screen::Cx;
use crate::{flow, search, App};
use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};

const SRC: &str = include_str!("../wgsl/mv.wgsl");
/// Background › Your video (the user's word, 19 Dec: "option for custom video link for the background so that users can
/// put what ever video they want from only youtube"): the video of the link given, played as the music video is — its
/// picture only, round and round from its start, pausing and playing on with the music —, under everything, a little
/// dimmed so the words over it read; the song's own music video not looked for meanwhile. No longer a background in the
/// list (the user's word, 21 Dec: "remove the your video option"): kept for the Gallery's videos only (gallery.rs).
pub const OWN: &str = "Your video";
/// Its row, right under Extreme lyrics while they're on (and under Background while a Gallery video is it): a link given
/// plays behind the lyrics in place of each song's own video — the user's word, 21 Dec: "the video should only change
/// when i give a custom link" —; Reset, each song's own again.
pub const LINK: &str = "Video link";
pub(crate) const OWN_KEY: &str = "netherflow.ownvideo"; // (the Gallery's video as the background: its file)
pub(crate) const VLINK: &str = "netherflow.vlink"; // (the link behind Extreme lyrics: its video's id)

/// An old profile's Your video link (kept with the Gallery's file till 21 Dec): the link behind Extreme lyrics now.
pub(crate) fn link_moved(store: &mut crate::store::Store) {
    let v = store.get(OWN_KEY).to_string();
    if !v.is_empty() && !std::path::Path::new(&v).is_file() {
        store.set(VLINK, v);
        store.set(OWN_KEY, "");
    }
}

/// A video's id from its link — the video site's own addresses only: watch?v=, its short links, shorts, embed, live —,
/// or the id itself.
pub fn video_id(s: &str) -> Option<String> {
    let ok = |id: &str| (id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).then(|| id.to_string());
    let s = s.trim();
    if let Some(id) = ok(s) {
        return Some(id);
    }
    let (host, rest) = s.split_once("://").map_or(s, |x| x.1).split_once('/')?;
    let host = host.to_ascii_lowercase();
    let host = ["www.", "m.", "music."].iter().fold(host.as_str(), |h, p| h.strip_prefix(p).unwrap_or(h)).to_string();
    let mut parts = rest.split(['/', '?', '&', '#']);
    match host.as_str() {
        "youtu.be" => ok(parts.next()?),
        "youtube.com" | "youtube-nocookie.com" => match parts.next()? {
            "watch" => rest.split(['?', '&', '#']).find_map(|kv| kv.strip_prefix("v=")).and_then(ok),
            "shorts" | "embed" | "live" | "v" => ok(parts.next()?),
            _ => None,
        },
        _ => None,
    }
}
/// (the page's .vedit: its opacity over .6 s each way; a jump's dissolve too)
const FADE: f64 = 0.6;
/// (frames decoded ahead of the one showing)
const AHEAD: usize = 4;
/// The looks on paper: their ground would hide the video, so Mixed leaves them out while it shows (the page's KIN_PAPER).
pub const PAPER: [&str; 11] = ["sketch", "marker", "typewriter", "stack", "highlighter", "graffiti", "acid", "label", "collage", "strobe", "doodle"];

// ---------- finding it ----------

/// A song's official video, as the search found it: its id, its title, its length (the search's).
#[derive(Clone, Debug)]
pub struct Found {
    pub id: String,
    pub title: String,
    pub dur: f64,
}

// said to be the song's video: "official video" (a word or a few between: "official 4K video", "official HD music
// video"), "music video", "video song", "full video", "MV" or "M/V" — or as other languages say it ("video oficial",
// "videoclip", "clip officiel", "video ufficiale", "offizielles Musikvideo")
fn said_video(title: &str) -> bool {
    let t = title.to_lowercase();
    let w: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let near = |a: &str, b: &str, n: usize| w.iter().enumerate().any(|(i, x)| *x == a && w[i + 1..].iter().take(n).any(|y| *y == b));
    near("official", "video", 3) || near("music", "video", 1) || near("video", "song", 1) || near("full", "video", 1)
        || near("video", "oficial", 2) || near("vídeo", "oficial", 2) || near("video", "ufficiale", 1) || ["clip", "clipe"].iter().any(|c| near(c, "officiel", 1) || near(c, "oficial", 1))
        || w.iter().any(|x| matches!(*x, "mv" | "videoclip" | "musikvideo"))
        || alone(&t, "m/v")
}

// (a word on its own: what's either side of it no letter, digit or _ — a regular expression's \b)
fn alone(s: &str, w: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    s.match_indices(w).any(|(i, _)| !word(s[..i].chars().next_back()) && !word(s[i + w.len()..].chars().next()))
}

// something else of the song's: a lyric video, its audio, a visualizer, behind the scenes, the making of, a dance
// practice, a vertical cut (the song's own name aside: a song can be called "Audio")
fn something_else(title: &str, name: &str) -> bool {
    let t = title.to_lowercase().replacen(&name.to_lowercase(), "", 1);
    ["lyric", "audio", "visualiser", "visualizer", "behind the scenes", "making of", "dance practice", "vertical"].iter().any(|k| t.contains(k))
}

// (on the artist's own channel: its name has the first artist's in it)
fn own(v: &search::Yt, artist: &str) -> bool {
    let p = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let a = p(&search::first_artist(artist));
    a.chars().count() >= 2 && p(&v.channel).contains(&a)
}

/// How good a video is as the song's own (None: it isn't): 0 said to be its video, on the artist's own channel; 1 said
/// to be, elsewhere (a label's, a film's); 2 on the artist's own video channel (its name ending as such channels' do),
/// named for the song but not said to be its video (such a channel's uploads are videos: its lyric videos, audio and
/// visualizers say so, and are left out).
fn fits(v: &search::Yt, t: &Track, name: &str, fails: &HashSet<String>) -> Option<u8> {
    verdict(v, t, name, fails).ok()
}

// (a word with its doubled vowels said once: "paaro" is "paro", "pyaar" "pyar" — a name spelled as its video spells it
// or as the store does, many of the user's songs' case)
fn squeeze(w: &str) -> String {
    w.chars().fold(String::new(), |mut o, c| {
        if !(o.ends_with(c) && "aeiou".contains(c)) {
            o.push(c)
        }
        o
    })
}

// (named for the song, spelled the other way: each of its words there as it is, or as one of 4 letters or more that's
// the same but for a doubled vowel — never "good" for "god", "diner" for "dinner")
// ponytail: doubled vowels only; an English pair such as "lose" and "loose" still passes — such a video is ranked after
// every one named as it is (verdict), so it's only taken when the song has none of its own
fn spelt_so(have: &[String], want: &[String]) -> bool {
    let long = |w: &str| w.chars().count() >= 4;
    !want.is_empty() && want.iter().all(|w| have.contains(w) || (long(w) && have.iter().any(|h| h != w && long(h) && squeeze(h) == squeeze(w))))
}

// (fits, and why not: find_test's)
fn verdict(v: &search::Yt, t: &Track, name: &str, fails: &HashSet<String>) -> Result<u8, &'static str> {
    let m = crate::uploads::video_match(v, &t.artist, &t.title, "");
    let spelt = !m.named && spelt_so(&search::words(&format!("{} {}", v.title, v.channel)), &search::words(&search::clean(&t.title)));
    let named = m.named || spelt;
    let near = t.dur <= 0. || (t.dur - 20. ..=t.dur + 360.).contains(&v.dur);
    let why = [(!named, "not named for it"), (!m.by_artist, "not by its artist"), (m.other, "another version of it"), (!near, "not near its length"),
        (fails.contains(&v.id), "wouldn't play"), (something_else(&v.title, name), "a lyric video, its audio…")];
    if let Some(w) = why.iter().find(|w| w.0) {
        return Err(w.1);
    }
    let rank = match (said_video(&v.title), own(v, &t.artist)) {
        (true, true) => 0,
        (true, false) => 1,
        (false, true) if v.channel.to_lowercase().ends_with("vevo") => 2,
        _ => return Err("not said to be its video"),
    };
    Ok(rank + if spelt { 3 } else { 0 }) // (spelled the other way: after every one named as it is)
}

/// Why a song gets the video it does, or none (--find-video "artist | title | seconds"): the search's every answer and
/// what's made of it, then those that fit tried for their stream in turn, as look does — one search and three player's
/// answers at most.
pub fn find_test(arg: &str) -> i32 {
    let mut p = arg.split('|').map(str::trim);
    let (artist, title) = (p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string());
    let t = Track { artist, title, dur: p.next().and_then(|d| d.parse().ok()).unwrap_or(0.), ..Default::default() };
    let (first, name) = (search::first_artist(&t.artist).trim().to_string(), search::clean(&t.title));
    let q = format!("{first} {name} official video");
    let all = match search::yt_search(&q) {
        Ok(a) => a,
        Err(e) => {
            println!("search failed: {e}");
            return 1;
        }
    };
    println!("{q} | {} answers", all.len());
    let none = HashSet::new();
    let mut ok = Vec::new();
    for v in &all {
        let r = verdict(v, &t, &name, &none);
        println!("  {} | {} | {} | {:.0} s | {}", v.id, v.title, v.channel, v.dur, r.map_or_else(|w| w.to_string(), |k| format!("FITS {k}")));
        if let Ok(k) = r {
            ok.push((k, v.id.as_str()));
        }
    }
    ok.sort_by_key(|x| x.0);
    #[cfg(windows)]
    {
        let _mf = mf::On::start();
        for (_, id) in ok.iter().take(3) {
            match flow::video(id, 1080, 30, &mf::codecs()) {
                Ok(v) => {
                    println!("  stream {id} | {}x{} | {}", v.w, v.h, v.mime);
                    break;
                }
                Err(e) => println!("  no stream {id} | {e}"),
            }
        }
    }
    0
}

/// The song's official videos, best first (the page's mvFor, which takes the first): by its artist, named for it, said
/// to be its video — not a lyric video, its audio, a live take, a visualizer — near the song's length (a video can run
/// longer: an intro, a story); the artist's own channel's first. None: an empty list. `fails`: videos that wouldn't
/// play, passed over.
pub fn find(t: &Track, fails: &HashSet<String>) -> Result<Vec<Found>, String> {
    let (first, name) = (search::first_artist(&t.artist).trim().to_string(), search::clean(&t.title));
    let all = search::yt_search(&format!("{first} {name} official video"))?;
    let mut ok: Vec<(u8, Found)> = all.into_iter().filter_map(|v| Some((fits(&v, t, &name, fails)?, Found { id: v.id, title: v.title, dur: v.dur }))).collect();
    ok.sort_by_key(|x| x.0); // (stable: the search's own order within each)
    Ok(ok.into_iter().map(|x| x.1).collect())
}

/// A song's official video and its stream (as Extreme lyrics' Music video finds them: look), on the asker's thread —
/// for Download music videos (saved.rs). None: none could be had.
pub(crate) fn stream_for(t: &Track, height: u32) -> Result<Option<(Found, flow::Video)>, String> {
    #[cfg(any(windows, target_os = "linux", target_os = "android"))]
    return look(t, None, &HashSet::new(), height).map(|l| l.got);
    #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
    {
        let _ = (t, height);
        Ok(None)
    }
}

/// Background › Your video's stream (video `id`'s, as its background finds it: look), on the asker's thread — for a
/// story's background (story/draw.rs).
pub(crate) fn own_stream(id: &str) -> Result<flow::Video, String> {
    #[cfg(any(windows, target_os = "linux", target_os = "android"))]
    {
        let _mf = mf::On::start()?;
        flow::video(id, 1080, if mf::on_battery() { 30 } else { 60 }, &mf::codecs())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
    Err(format!("unplayable: videos are read on Windows ({id})"))
}

/// How far into its video the song starts, when the two are the same length (to 6 s: an intro's), so they keep in
/// step; None when they aren't (a video with a story before or after: no telling where the song is in it).
fn in_step(song: f64, video: f64) -> Option<f64> {
    (song > 0. && video > 0. && (video - song).abs() <= 6.).then(|| (video - song).max(0.))
}

// what looking for a song's video came to: its videos (best first), the first whose stream could be had and that
// stream (none: none could), and those passed over on the way with why — one whose player wants a sign-in or an age
// check, or gives no plain address, among them (FlowStream never does those: Legal's rule)
struct Looked {
    all: Vec<Found>,
    got: Option<(Found, flow::Video)>,
    passed: Vec<(String, String)>,
    /// (the sizes the one had has: flow::heights — none known for a file here)
    has: Vec<u32>,
    /// (its decoder, started the moment it was found, and from where)
    dec: Option<(Dec, f64)>,
}
impl Looked {
    // the one had opened where the song is (`pos`), as State::frame opens it: its first frame on its way already
    fn open(&mut self, t: &Track, pos: f64, door: u16) {
        if let Some((f, v)) = self.got.as_ref().filter(|_| t.dur > 0. && self.dec.is_none()) {
            let (step, first) = place(t.dur, f.dur, pos);
            self.dec = Some((begin(v, first, step.is_none(), door), first));
        }
    }
}

// where a video is with its song (`len` long) at `pos`: how far into it the song starts (in_step), and the place — not in
// step, a fifth of the way in, past the logos
fn place(len: f64, video: f64, pos: f64) -> (Option<f64>, f64) {
    let step = in_step(len, video);
    (step, step.map_or((video * 0.2).round(), |o| pos + o))
}

// a found video's decoder, on a thread of its own, from `first` on (`free`: not in step with the song)
fn begin(v: &flow::Video, first: f64, free: bool, door: u16) -> Dec {
    let sh: Sh = Arc::new((Mutex::new(Shared { want: first, seek: Some(first), fps: v.fps as f64, free, ..Default::default() }), Condvar::new()));
    #[cfg(any(windows, target_os = "linux", target_os = "android"))]
    {
        // (its own file here — saved with the song —: read from there, no door, no index needed)
        let here = !v.url.starts_with("http");
        let (url, real, sh) = (if here { v.url.clone() } else { crate::stream::address(door, &v.url, &v.mime) }, (!here).then(|| v.url.clone()), sh.clone());
        let _ = std::thread::Builder::new().name("music video".into()).spawn(move || mf::decode(&url, real.as_deref(), &sh));
    }
    let _ = door;
    Dec(sh)
}

// (on a thread of its own: the search, unless it's been made for the song already, then each video's stream in turn
// till one is had — no search again for each that can't be; the connection failing, or limited, stops there, as the
// search failing does: not kept, tried again with the song next time)
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
fn look(t: &Track, kept: Option<Vec<Found>>, fails: &HashSet<String>, height: u32) -> Result<Looked, String> {
    let all = match kept {
        Some(k) => k,
        None => find(t, fails)?,
    };
    let _mf = mf::On::start()?;
    let (fps, codecs) = (if mf::on_battery() { 30 } else { 60 }, mf::codecs());
    let mut passed = Vec::new();
    give_way(std::time::Instant::now());
    for f in all.iter().filter(|f| !fails.contains(&f.id)) {
        match flow::video(&f.id, height, fps, &codecs) {
            Ok(v) => return Ok(Looked { got: Some((f.clone(), v)), has: flow::heights(&f.id, &codecs), all, passed, dec: None }),
            Err(e) if matches!(flow::kind(&e), "network" | "limited") => return Err(e),
            Err(e) => passed.push((f.id.clone(), e)),
        }
    }
    Ok(Looked { all, got: None, passed, has: Vec::new(), dec: None })
}

// ---------- its frames ----------

/// A frame as Windows decoded it: its number (each one's own), its time in the video, its size, its brightness (a byte
/// a pixel) and its colour (U and V side by side at half the size: NV12), and whether it's coloured as older, smaller
/// videos are (BT.601).
pub struct Pic {
    pub n: u64,
    pub t: f64,
    pub w: u32,
    pub h: u32,
    pub y: Vec<u8>,
    pub uv: Vec<u8>,
    pub m601: bool,
    // (or its two planes on the graphics card, never copied to the processor — y and uv empty: mf::Kept)
    #[cfg(windows)]
    pub card: Option<mf::Kept>,
}
static PICS: AtomicU64 = AtomicU64::new(1);

// frames' planes let go, taken again by the next ones: no new memory asked of Windows for each frame (two frames' at
// most kept, all given back when a decoder ends)
#[cfg(windows)]
static SPARE: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());
#[cfg(windows)]
fn plane(n: usize) -> Vec<u8> {
    let mut s = SPARE.lock().unwrap();
    let mut v = s.iter().position(|v| v.capacity() == n).map_or_else(|| Vec::with_capacity(n), |k| s.swap_remove(k));
    v.clear();
    v
}
#[cfg(windows)]
impl Drop for Pic {
    fn drop(&mut self) {
        if let Some(k) = self.card.take() {
            return k.spare();
        }
        let mut s = SPARE.lock().unwrap();
        for v in [std::mem::take(&mut self.y), std::mem::take(&mut self.uv)] {
            if s.len() >= 4 {
                s.remove(0); // (the oldest: another size's, after a change of video)
            }
            s.push(v);
        }
    }
}

/// The number a frame of the tests' video carries along its top (16 blocks, white a one, the most significant first):
/// which frame it is, read back from what was decoded.
pub fn mark(p: &Pic) -> u32 {
    let y = (p.h / 16) as usize;
    #[cfg(windows)]
    let back = p.card.as_ref().map(|k| k.planes().0);
    #[cfg(windows)]
    let luma = back.as_ref().unwrap_or(&p.y);
    #[cfg(not(windows))]
    let luma = &p.y;
    (0..16).fold(0, |n, k| {
        let x = ((k as f32 + 0.5) / 16. * p.w as f32) as usize;
        (n << 1) | (luma.get(y * p.w as usize + x).copied().unwrap_or(0) > 128) as u32
    })
}

// what the decoder and the screen share: where the video should be (and, while the song plays, since when), a jump
// asked for, the frames decoded ahead (in time order), whether it's at its end, its length and frames a second, what
// went wrong, whether to stop; whether it's free of the song's time (not in step), and where such a one landed late;
// what the decoder has to say for the log (how long it took to open, to land a jump, to catch up)
#[derive(Default)]
struct Shared {
    want: f64,
    free: bool,
    landed: Option<f64>,
    log: Vec<String>,
    at: Option<std::time::Instant>,
    seek: Option<f64>,
    ready: VecDeque<Arc<Pic>>,
    ended: bool,
    dur: f64,
    fps: f64,
    err: Option<String>,
    stop: bool,
}
type Sh = Arc<(Mutex<Shared>, Condvar)>;

impl Shared {
    // where it should be by now: carried on from where the screen last said while the song plays (a quarter of a
    // second at most), so frames are decoded ahead of it however far apart the screen's frames are
    fn now(&self) -> f64 {
        self.want + self.at.map_or(0., |t| t.elapsed().as_secs_f64().min(0.25))
    }

    // the song playing, the screen drawing it
    fn live(&self) -> bool {
        self.at.is_some_and(|t| t.elapsed().as_secs_f64() < 0.25)
    }

    // fewer frames ahead of where it should be than there should be
    fn few(&self) -> bool {
        let want = self.now();
        !self.ended && self.ready.iter().filter(|p| p.t > want).count() < AHEAD
    }
}

// the decoder: stopped when it's let go (its thread ends after the frame it's reading)
struct Dec(Sh);
impl Drop for Dec {
    fn drop(&mut self) {
        self.0 .0.lock().unwrap().stop = true;
        self.0 .1.notify_all();
    }
}

/// Of the frames ready, the one to show at `want`: the newest whose time has come (those before it dropped).
fn take(ready: &mut VecDeque<Arc<Pic>>, want: f64) -> Option<Arc<Pic>> {
    let mut got = None;
    while ready.front().is_some_and(|p| p.t <= want + 1e-3) {
        got = ready.pop_front();
    }
    got
}

/// Whether to jump to `want` rather than decode on to it: it's behind the frame showing, or well past the newest
/// decoded (not near the video's end, where its last frame holds) — unless a jump's `landing` (till its first frame:
/// the decoder catches up by itself meanwhile, and a slow connection isn't sent jumping for ever).
fn jump(showing: Option<f64>, newest: Option<f64>, want: f64, frame: f64, dur: f64, landing: bool) -> bool {
    let Some(at) = newest.or(showing) else { return false };
    let back = showing.is_some_and(|s| want < s - (2. * frame).max(0.15));
    back || (!landing && want > at + 1.5 && (dur <= 0. || at < dur - 1.5))
}

// CSS's "ease" (cubic-bezier(.25, .1, .25, 1)): the page's transitions' own curve
fn ease(x: f64) -> f64 {
    let b = |t: f64, p1: f64, p2: f64| 3. * (1. - t) * (1. - t) * t * p1 + 3. * (1. - t) * t * t * p2 + t * t * t;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        if b(mid, 0.25, 0.25) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    b((lo + hi) / 2., 0.1, 1.)
}

// ---------- the part's state ----------

/// The music video's own (kept in extreme.rs's State).
#[derive(Default)]
pub struct State {
    /// (its place: over the backdrop, under Extreme lyrics' — extreme_under)
    pub at: Option<egui::layers::ShapeIdx>,
    /// A frame of it is up (the page's ved.shown): the words' ground darkens over it, the looks on paper are left out.
    pub shown: bool,
    song: Option<String>,
    look: Option<mpsc::Receiver<Result<Looked, String>>>,
    kept: HashMap<String, Vec<Found>>,
    fails: HashSet<String>,
    /// (the song to come's video, looked for before it's on: ahead)
    ahead: Option<Ahead>,
    /// (the song pressed is on its way to the stage: extreme_soon; the song playing, since when, and whether it was
    /// pressed just after another; when what's to come is next seen to)
    soon: bool,
    on: (String, f64, bool),
    check: f64,
    found: Option<(Found, flow::Video)>,
    dec: Option<Dec>,
    step: Option<f64>,
    clock: f64,
    last: f64,
    pic: Option<Arc<Pic>>,
    cur: Option<f64>,
    seeking: Option<bool>,
    aim: Option<f64>,
    jumped: f64,
    cuts: u64,
    rel: f64,
    fade: f64,
    want: f64,
    pos: f64,
    /// (Video quality's height that didn't show here, this run — its stream taller than 1080 lines: its decoder failed,
    /// no frame in 8 s, or it fell behind the song —: 1080 asked for instead while it says this; the user's yes, 15 Dec)
    lower: Option<u32>,
    /// (the video that just went down to 1080, and where it was: on from there)
    again: Option<(String, f64)>,
    /// (playing Background › Your video's, not the song's)
    own: bool,
    /// (its planes may be on the card)
    held: bool,
    /// (frames put up so far: the tests' log)
    took: u32,
    /// (when the heap is handed back, after it's let go)
    trim: f64,
    /// The sizes the video now playing has (its lines, the tallest first; empty: not known — a file here), and whose
    /// they are (the song's id, or "own:" and Your video's): what Video quality offers (extreme.rs).
    pub has: (String, Vec<u32>),
}

// the song to come's video: its id, the height asked, the answer, and whether its decoder's been started
struct Ahead {
    id: String,
    height: u32,
    rx: mpsc::Receiver<Result<Looked, String>>,
    open: bool,
}

// an answer had already, as one still waited for
fn told(l: Looked) -> mpsc::Receiver<Result<Looked, String>> {
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(Ok(l));
    rx
}

impl State {
    // (the page's vedStop: nothing more fetched for it, hidden — its last frame fading out — and looked for afresh)
    fn stop(&mut self) {
        (self.song, self.look, self.found, self.dec, self.step, self.cur, self.seeking) = (None, None, None, None, None, None, None);
        self.shown = false;
    }

    // (a stream taller than 1080 lines that won't show here: the same video at 1080 instead, from where it was)
    fn fall_back(&mut self, asked: u32, h: u32, why: &str, notes: &mut Vec<String>) {
        notes.push(format!("mv {h} lines won't show here ({why}): 1080 instead"));
        let id = self.found.as_ref().map_or(String::new(), |f| f.0.id.clone());
        (self.lower, self.again) = (Some(asked), Some((id, self.clock)));
        self.stop();
    }

    // the song's video looked for on a thread of its own (the search unless it was made for the song before); `at`: its
    // decoder started the moment it's found, where the song is — there, and whether it's playing on —; none: nobody's
    // waiting for it yet (net::behind)
    fn start_look(&mut self, t: &Track, height: u32, what: &str, at: Option<(f64, bool)>, door: u16, notes: &mut Vec<String>) -> mpsc::Receiver<Result<Looked, String>> {
        let (tx, rx) = mpsc::channel();
        let kept = self.kept.get(&t.id).cloned();
        notes.push(format!("mv {what} {} | {} | height {height}", t.title, if kept.is_some() { "found before" } else { "searching" }));
        self.held = true;
        #[cfg(any(windows, target_os = "linux", target_os = "android"))]
        {
            let (song, fails, t0) = (t.clone(), self.fails.clone(), std::time::Instant::now());
            std::thread::spawn(move || {
                let look = || look(&song, kept, &fails, height);
                let _ = tx.send(match at {
                    Some((pos, on)) => look().map(|mut l| {
                        l.open(&song, pos + if on { t0.elapsed().as_secs_f64() } else { 0. }, door);
                        l
                    }),
                    None => crate::net::behind(look),
                });
            });
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
        drop((tx, kept, at, door));
        rx
    }

    // the song to come (mv_ahead): its video looked for now, as it would be once that song is on; `at`: it's nearly on, and
    // where in it it will be — its decoder started, so its first frame's there as it comes (the user's word, 21 Dec: "when
    // the smooth mix is make the next video also to load quickly")
    fn ahead(&mut self, t: &Track, asked: u32, at: Option<f64>, door: u16, notes: &mut Vec<String>) {
        let height = if self.lower == Some(asked) { 1080 } else { asked };
        if self.song.as_deref() == Some(t.id.as_str()) {
            return;
        }
        match self.ahead.as_mut().filter(|a| a.id == t.id && a.height == height) {
            None => {
                let rx = self.start_look(t, height, "looking ahead for", at.map(|p| (p, false)), door, notes);
                self.ahead = Some(Ahead { id: t.id.clone(), height, rx, open: at.is_some() });
            }
            Some(a) if !a.open => {
                if let Some((pos, Ok(Ok(mut l)))) = at.map(|p| (p, a.rx.try_recv())) {
                    l.open(t, pos, door);
                    (a.rx, a.open) = (told(l), true);
                }
            }
            _ => {}
        }
    }

    // each frame while it's on and a song is on the stage (the page's vedFrame): the song's video looked for, then kept
    // where it should be
    #[allow(clippy::too_many_arguments)]
    fn frame(&mut self, t: &Track, pos: f64, len: f64, now: f64, playing: bool, asked: u32, door: u16, saved: Option<(Found, flow::Video)>, notes: &mut Vec<String>) {
        let height = if self.lower == Some(asked) { 1080 } else { asked };
        if self.song.as_deref() != Some(t.id.as_str()) {
            // a new song: its video looked for (a little way in once found: past the logos)
            self.stop();
            // (what decodes and draws it made while it's looked for — not at the press: the card's driver being loaded then
            // would hold up the song's own start)
            self.held = true;
            Gpu::ready();
            #[cfg(windows)]
            mf::ready(height);
            let ahead = self.ahead.take(); // (looked for before its turn: taken up if it's this song's, else let go)
            self.song = Some(t.id.clone());
            if self.has.0 != t.id {
                self.has = (t.id.clone(), Vec::new()); // (another song's video: its sizes not known till it's found)
            }
            if let Some((f, v)) = saved {
                // (saved with the song — Download music videos —: its own file here, nothing looked for)
                notes.push(format!("mv from its download | {}", std::path::Path::new(&v.url).file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())));
                self.look = Some(told(Looked { all: vec![f.clone()], got: Some((f, v)), passed: Vec::new(), has: Vec::new(), dec: None }));
                return;
            }
            // (one that couldn't be looked for then — no connection, no room for it: now, as any)
            let ahead = ahead.filter(|a| a.id == t.id && a.height == height).and_then(|a| match a.rx.try_recv() {
                Ok(l) => l.ok().map(told),
                Err(e) => (e == mpsc::TryRecvError::Empty).then_some(a.rx),
            });
            if ahead.is_some() {
                notes.push(format!("mv looking for {} | looked for ahead | height {height}", t.title));
                self.look = ahead;
                return;
            }
            self.look = Some(self.start_look(t, height, "looking for", Some((pos, playing)), door, notes));
            return;
        }
        if let Some(r) = self.look.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.look = None;
            let l = match r {
                Ok(l) => l,
                Err(e) => {
                    notes.push(format!("mv search failed for {} | {e}", t.title));
                    return;
                }
            };
            for (id, e) in l.passed {
                // (no stream for it: passed over, the song's next video tried — the page's onerror)
                notes.push(format!("mv no stream {id} | {e}"));
                self.fails.insert(id);
            }
            self.kept.insert(t.id.clone(), l.all);
            self.has = (t.id.clone(), l.has);
            match l.got {
                Some((f, v)) => {
                    // its stream: decoded from where the song is in it, or a fifth of the way in
                    let (step, first) = place(if t.dur > 0. { t.dur } else { len }, f.dur, pos);
                    let back = self.again.take().filter(|a| a.0 == f.id && step.is_none()).map(|a| a.1); // (one gone down to 1080: on from where it was)
                    let first = back.unwrap_or(first);
                    self.step = step;
                    (self.clock, self.last, self.seeking, self.cur, self.aim, self.jumped) = (first, pos, Some(false), None, Some(first), now);
                    notes.push(format!("mv found {} | {} | {:.0} s | {}", f.id, f.title, f.dur, self.step.map_or(format!("not in step: from {first:.0} s"), |o| format!("in step +{o:.1} s"))));
                    notes.push(format!("mv stream {} | itag {} | {} | {}x{} | {} fps", f.id, v.itag, v.mime, v.w, v.h, v.fps));
                    // (its decoder started as it was found: caught up by itself, or — the song moved meanwhile — sent there)
                    let dec = match l.dec {
                        Some((d, at)) => {
                            if !(at - 0.1..at + 3.).contains(&first) {
                                let mut s = d.0 .0.lock().unwrap();
                                (s.seek, s.ended) = (Some(first), false);
                                s.ready.clear(); // (those from there: ahead of the song, they'd stand in its way)
                                drop(s);
                                d.0 .1.notify_all();
                            }
                            d
                        }
                        None => begin(&v, first, step.is_none(), door),
                    };
                    (self.dec, self.found) = (Some(dec), Some((f, v)));
                }
                None => notes.push(format!("mv none for {}", t.title)),
            }
        }
        let Some(dec) = &self.dec else {
            self.shown = false;
            return;
        };
        // where it should be: in step with the song, or carried on with it (its jumps not followed) from where it began
        let d = pos - self.last;
        self.last = pos;
        if playing && (0. ..0.5).contains(&d) {
            self.clock += d;
        }
        let sh = dec.0.clone();
        // (by its lines, as it was picked — a 1080 by 1920 one is 1080p —, and once only: one with nothing at 1080 or under
        // brings back its smallest again, so it isn't stepped down twice)
        let tall = self.found.as_ref().filter(|f| f.1.lines > 1080 && f.1.url.starts_with("http") && self.lower != Some(asked)).map(|f| f.1.lines);
        let mut s = sh.0.lock().unwrap();
        notes.append(&mut s.log);
        notes.append(&mut crate::stream::VIDEO_LOG.lock().unwrap());
        if let Some(t) = s.landed.take() {
            // (not in step, and its jump landed late — a slow connection: carried on from where it landed)
            (self.clock, self.aim) = (t, Some(t));
        }
        // (not in step, round again — the user, 15 Dec: "make it so that the video also loops too": the song started
        // over (Repeat one, or played from its start again), or the video's at its end with the song still on —: from
        // where it began, a fifth of the way in. One in step goes back with its song by itself)
        if self.step.is_none() && ((d < -2. && pos < 3.) || (s.dur > 1. && self.clock > s.dur - 0.25)) {
            self.clock = if self.own { 0. } else { ((if s.dur > 1. { s.dur } else { self.found.as_ref().map_or(0., |f| f.0.dur) }) * 0.2).round() };
        }
        let want = self.step.map_or(self.clock, |o| pos + o);
        (s.want, s.at) = (want, playing.then(std::time::Instant::now));
        if let Some(e) = s.err.take() {
            drop(s);
            if let Some(h) = tall {
                self.fall_back(asked, h, &e, notes);
                return;
            }
            // (it won't play: passed over, and the song's next video tried — from the list kept, no search again; its
            // download's own file that won't play: that file passed over, the same video streamed instead)
            let (id, here) = self.found.as_ref().map_or((String::new(), false), |f| (f.0.id.clone(), !f.1.url.starts_with("http")));
            notes.push(format!("mv failed {id}{} | {e}", if here { " (its download)" } else { "" }));
            self.fails.insert(if here { format!("file:{id}") } else { id });
            self.stop();
            return;
        }
        let frame = 1. / s.fps.max(1.);
        if self.seeking.is_some() && s.ended && s.ready.is_empty() {
            (self.seeking, self.rel) = (None, now); // (a jump past its end: the frame showing stays)
        }
        // (while a jump's under way, measured from where it's jumping to)
        let showing = if self.seeking.is_some() { self.aim } else { self.cur };
        let newest = s.ready.back().map(|p| p.t).or(showing);
        // (a jump under way is let land, however slow the connection — the decoder decodes on to where the song is
        // by itself; jumping again would start its fetching over, and on a slow one it never would land: the real
        // stream's first frame can take longer than the 3 s once given. Only the song moved meanwhile jumps it again,
        // or 20 s with no frame)
        let moved = (want - self.want).abs() > 0.5;
        if jump(showing, newest, want, frame, s.dur, self.seeking.is_some() && !moved && now - self.jumped < 20.) {
            if let Some(h) = tall.filter(|_| !moved && newest.is_some_and(|n| want > n + 1.5)) {
                drop(s);
                self.fall_back(asked, h, "it fell behind", notes);
                return;
            }
            // a jump (the song moved, or it's come back to the stage): the frame showing held till the new one's up
            notes.push(format!("mv jump {:.3} -> {want:.3}", showing.unwrap_or(0.)));
            (s.seek, s.ended) = (Some(want), false);
            s.ready.clear();
            (self.seeking, self.aim, self.jumped) = (Some(self.cur.is_some()), Some(want), now);
            self.cuts += 1;
        } else if self.cur.is_none() && self.fade > 0. {
            // (the last video's still fading out: this one's in after it, never a cut from one to the other — its first
            // frame's here by now. Those gone by meanwhile let go)
            while s.ready.get(1).is_some_and(|p| p.t <= want) {
                s.ready.pop_front();
            }
        } else if let Some(p) = take(&mut s.ready, want).filter(|p| want - p.t < 1.5 || s.ended) {
            // (a frame that's fallen far behind isn't shown — the song was moved meanwhile: the one showing holds)
            if self.cur.is_none() {
                notes.push(format!("mv first frame {:.3} s for {want:.3} | {}x{}", p.t, p.w, p.h));
            }
            if self.seeking.take() == Some(true) {
                self.rel = now; // (and dissolving away from now)
            }
            (self.cur, self.pic) = (Some(p.t), Some(p));
            self.took += 1;
        }
        let wake = s.seek.is_some() || s.few();
        drop(s);
        if wake {
            sh.1.notify_all(); // (it sleeps till then: wanted)
        }
        if let Some(h) = tall.filter(|_| self.cur.is_none() && now - self.jumped > 8.) {
            self.fall_back(asked, h, "no frame in 8 s", notes);
            return;
        }
        self.shown = self.cur.is_some();
        (self.want, self.pos) = (want, pos);
    }
}

impl App {
    /// How tall the music video is, as the mood menu's Video quality says: HD's 1080 lines unless picked — QHD's 1440
    /// and 4K's 2160 where the video has them, decoded on the processor here; Low's 480 (Download music videos' too).
    /// Before, the window's own height: 720 lines for a window 1032 tall, blown up 1.4 times.
    pub(crate) fn mv_height(&self) -> u32 {
        match self.store.get("netherflow.vq") {
            "Low" => 480,
            "QHD" => 1440,
            "4K" => 2160,
            _ => 1080,
        }
    }

    /// Each frame drawn (extreme_over, once it knows whether Extreme lyrics show): the music video kept and drawn.
    pub(super) fn mv_frame(&mut self, c: &Cx) {
        let Some(slot) = self.extreme.mv.at.take() else { return };
        let own = self.own_video(); // (Background › Your video: its video, on the app's own clock while the music plays)
        let on = cfg!(any(windows, target_os = "linux", target_os = "android")) && (own.is_some() || self.store.get("netherflow.vedit") != "Off" && self.extreme.shown);
        let (pos, len) = if own.is_some() { (self.flow, 0.) } else { self.clock() };
        // (Your video too pauses with the music and plays on with it — the user's word, 21 Dec: "the video plays even
        // when the music is paused")
        let (now, playing, door, motion) = (self.t, self.playing, self.door, super::motion());
        let height = self.mv_height();
        // (a new song's: its file here looked for once, not at each frame)
        let new = |id: &str| self.extreme.mv.song.as_deref() != Some(id);
        // (saved with the song — Download music videos —: its own file, as its stream is)
        let saved = self.pl.current.as_ref().filter(|t| on && own.is_none() && new(&t.id)).and_then(|t| self.saved_mv(t)).map(|(url, m)| {
            (Found { id: m.id, title: m.title, dur: m.dur }, flow::Video { url, itag: m.itag, mime: m.mime, w: m.w, h: m.h, fps: m.fps, lines: if m.w > 0 { m.w.min(m.h) } else { m.h } })
        });
        // (Your video from a file here — the Gallery's, gallery.rs —: read from there, as a saved one is)
        let saved = saved.or_else(|| own.clone().filter(|f| on && new(&format!("own:{f}")) && std::path::Path::new(f).is_file()).map(|f| (Found { id: f.clone(), title: OWN.into(), dur: 0. }, flow::Video { url: f, itag: 0, mime: "video/mp4".into(), w: 0, h: 0, fps: 30, lines: 0 })));
        let saved = saved.filter(|(f, _)| !self.extreme.mv.fails.contains(&format!("file:{}", f.id)));
        // (nobody's asked for one before the terms are agreed to: only a file here, or the one that's up already)
        let agreed = self.about_agreed();
        let on = on && (agreed || saved.is_some() || !new(&own.as_ref().map_or_else(|| self.pl.current.as_ref().map_or(String::new(), |t| t.id.clone()), |f| format!("own:{f}"))));
        // (Extreme lyrics Off, or the music video Off with no video of your own: nothing more kept — its decoder stopped,
        // its last frame gone once faded, its planes off the card; only merely hidden — another page, a song with no
        // words — it stays as it is, back at once)
        let idle = own.is_none() && (!self.extreme_on() || self.store.get("netherflow.vedit") == "Off");
        let mut notes = Vec::new();
        let under = self.background() == OWN && own.as_deref() == Some(self.store.get(OWN_KEY)); // (dimmed only as the background: behind Extreme lyrics, as the song's own)
        let next = self.mv_ahead(on && agreed && own.is_none(), pos, len).filter(|x| self.saved_mv(&x.0).is_none()); // (not one saved with it)
        let m = &mut self.extreme.mv;
        if let Some((t, at)) = &next {
            m.ahead(t, height, *at, door, &mut notes);
        }
        let mine = own.map(|id| {
            let t = Track { id: format!("own:{id}"), title: OWN.into(), ..Track::default() };
            m.kept.entry(t.id.clone()).or_insert_with(|| vec![Found { id, title: OWN.into(), dur: 0. }]); // (no search: the video itself)
            t
        });
        if m.own != mine.is_some() {
            m.stop();
            m.own = mine.is_some();
        }
        if idle {
            m.stop();
            m.ahead = None;
        }
        match mine.as_ref().or(self.pl.current.as_ref()).filter(|_| on) {
            Some(t) => m.frame(t, pos, len, now, playing, height, door, saved, &mut notes),
            None => m.shown = false,
        }
        // its opacity: toward 1 while a frame of it is up, toward 0 after, over .6 s each way
        m.fade = (m.fade + c.dt as f64 / FADE * if m.shown { 1. } else { -1. }).clamp(0., 1.);
        if m.fade == 0. && !m.shown && m.dec.is_none() {
            m.pic = None;
            if idle && std::mem::take(&mut m.held) {
                Gpu::let_go();
                m.trim = now + 2.; // (its decoder's thread ends a moment on, with what it held: the heap handed back then)
            }
        }
        if m.trim > 0. && now > m.trim {
            m.trim = 0.;
            #[cfg(windows)]
            SPARE.lock().unwrap().clear();
            #[cfg(windows)]
            mf::let_go();
            super::trim();
        }
        if let Some(p) = m.pic.clone().filter(|_| m.fade > 0.) {
            // a slow drift in and across (still, without motion)
            let live = if motion { 1. } else { 0. };
            let u = Uni {
                s: [c.w * c.ppp, c.h * c.ppp],
                vs: [p.w as f32, p.h as f32],
                off: [(0.012 * (now * 0.031).sin() * live) as f32, (0.01 * (now * 0.027).cos() * live) as f32],
                z: (1.06 + 0.02 * (now * 0.05).sin() * live) as f32,
                hold: if m.seeking == Some(true) { 1. } else { (1. - (now - m.rel) / FADE).max(0.) as f32 },
                fade: ease(m.fade) as f32,
                m601: p.m601 as u8 as f32,
                hs: [0.; 2],
                dim: if m.own && under { 0.4 } else { 0. },
                ..Uni::default()
            };
            m.held = true;
            c.p.set(slot, egui::Shape::Callback(crate::smooth::callback_no_pic(c.s, Draw { u, pic: p, cuts: m.cuts }))); // (painted again under the panels' frost: gfx.rs)
        }
        for n in notes {
            self.note(n);
        }
    }

    /// The song pressed is being found, or its sound's to come, and the lyrics are where it will be (screen.rs, phone.rs):
    /// its music video looked for meanwhile, not after.
    pub fn extreme_soon(&mut self) {
        self.extreme.mv.soon = self.extreme_on() && !self.home && self.store.get("netherflow.vedit") != "Off";
    }

    // the song to come, where its video isn't looked for yet, or its decoder's to be started, and — it's nearly on — where
    // in it it will be then: the one pressed, its sound on its way (one pressed right after another, skipping on: once
    // it's on, as before); the one a mix crosses into; or, this one on for 15 s, the one Next would play (`on`: this
    // one's own video is)
    fn mv_ahead(&mut self, on: bool, pos: f64, len: f64) -> Option<(Track, Option<f64>)> {
        let (now, m) = (self.t, &mut self.extreme.mv);
        let (soon, song) = (std::mem::take(&mut m.soon), self.pl.current.as_ref().map_or("", |t| t.id.as_str()));
        if m.on.0 != song {
            (m.on, m.check) = ((song.to_string(), now, now - m.on.1 < 1.5), 0.);
        }
        let found = |t: &Track| t.ep.is_empty() && !t.id.starts_with("rd:"); // (not an episode, nor a live station)
        if soon && !m.on.2 && !m.own && m.song.as_deref() != Some(song) && m.ahead.as_ref().is_none_or(|a| a.id != song || !a.open) {
            // (YouTube refusing: once it's on, not beside what the song itself asks — one check in eight seconds is let through)
            let t = self.pl.current.clone().filter(found)?;
            return (crate::net::on() && !self.about_wait() && !crate::net::limited()).then_some((t, Some(pos)));
        }
        if !on || !self.playing || now < m.check {
            return None;
        }
        m.check = now + 0.5;
        let (since, near) = (now - m.on.1, len > 0. && len - pos < 3.);
        if let Some((t, left)) = self.mix_next().cloned().zip(self.mix_left()) {
            return Some((t, (left < 3.).then(|| self.eng.p[1].now() + left.max(0.) - 0.1)));
        }
        if since < 15. || self.pl.repeat == crate::model::Repeat::One || crate::net::limited() || !crate::net::on() || self.tg_guest() {
            return None;
        }
        crate::ahead::next_of(&mut self.pl).filter(found).map(|t| (t, near.then_some(0.)))
    }

    /// The video given: the link's behind Extreme lyrics (Music video On), else the Gallery's file as the background.
    pub(crate) fn own_video(&self) -> Option<String> {
        let link = self.store.get(VLINK);
        if !link.is_empty() && self.extreme.shown && self.store.get("netherflow.vedit") != "Off" {
            return Some(link.into());
        }
        Some(self.store.get(OWN_KEY).to_string()).filter(|v| !v.is_empty() && self.background() == OWN)
    }

    /// Its row (with Extreme lyrics on): Change asks for the link, Reset clears it.
    pub fn own_row(&self) -> Option<crate::settings::Row> {
        (self.store.get("netherflow.kinetic") == "On").then(|| self.link_row())
    }

    /// That row as it is with Extreme lyrics on or off (the pages keep its room under them either way: settings.rs).
    pub fn link_row(&self) -> crate::settings::Row {
        let id = self.store.get(VLINK);
        let off = if self.store.get("netherflow.vedit") == "Off" { " (with Music video On)" } else { "" };
        let note = if id.is_empty() {
            format!("Paste a video link to play behind the lyrics{off}, muted.")
        } else {
            format!("Playing {id}, muted, on loop{off}. Reset: each song's own video.")
        };
        crate::settings::Row { label: LINK, kind: crate::settings::Kind::Seg(&["Change", "Reset"]), cur: String::new(), note, live: true, soon: vec![] }
    }

    /// Its row pressed: Change asks for the link; Reset, none; anything else is the link itself (the tests' "set:Video
    /// link=…", as pasted in the box).
    pub fn own_set(&mut self, v: &str) {
        match v {
            "Change" => self.ask = Some(crate::Ask { title: LINK, action: "Save", value: self.store.get(VLINK).into(), song: None, rename: None, fresh: true }),
            "Reset" => self.store.set(VLINK, ""),
            _ => self.own_typed(v),
        }
    }

    /// The box's link saved (main.rs): its video's id kept — one that isn't a video's link said so, nothing changed.
    pub fn own_typed(&mut self, v: &str) {
        match video_id(v) {
            Some(id) => self.store.set(VLINK, id),
            None if v.trim().is_empty() => self.store.set(VLINK, ""),
            None => self.say("That isn't a video's link"),
        }
    }

    /// The row Off: nothing more fetched for it, and it fades away (the page's setVEdit).
    pub(super) fn mv_stop(&mut self) {
        self.extreme.mv.stop();
    }

    /// Its line in the tests' log: what it's doing; the video, its stream, in step or not; the frame showing (its
    /// number as the tests' video carries it, its time), where it should have been and the song then, how far off.
    pub(super) fn mv_log(&self) -> String {
        let m = &self.extreme.mv;
        let kept = m.song.as_ref().and_then(|s| m.kept.get(s));
        let state = if !cfg!(any(windows, target_os = "linux", target_os = "android")) {
            "not built"
        } else if !m.own && self.store.get("netherflow.vedit") == "Off" {
            "off"
        } else if !m.own && !self.extreme.shown {
            "hidden"
        } else if m.look.is_some() {
            "looking"
        } else if m.dec.is_none() {
            if kept.is_some_and(|k| k.iter().all(|f| m.fails.contains(&f.id))) { "none" } else { "no video" }
        } else if m.seeking.is_some() {
            "jumping"
        } else if m.shown {
            "showing"
        } else {
            "loading"
        };
        let mut l = format!("   mv {state} | fade {:.2}", ease(m.fade));
        if let Some((f, v)) = &m.found {
            l += &format!(" | {} {}x{} {} fps {} | {}", f.id, v.w, v.h, v.fps, v.mime.split("codecs=\"").nth(1).unwrap_or("").trim_end_matches('"'), m.step.map_or("not in step".into(), |o| format!("in step +{o:.1} s")));
            l += &format!(" | put up {}", m.took);
            if let (Some(p), Some(_)) = (&m.pic, m.cur) {
                let (k, fps) = (mark(p), v.fps.max(1) as f64);
                l += &format!(" | frame {k} ({:.3} s) pts {:.3} | for {:.3} (song {:.3}) | off {:.2} frames", k as f64 / fps, p.t, m.want, m.pos, (m.want - k as f64 / fps) * fps);
            }
        }
        l
    }
}

// ---------- on the graphics card ----------

/// The music video's numbers (U in mv.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Uni {
    s: [f32; 2],
    vs: [f32; 2],
    off: [f32; 2],
    z: f32,
    hold: f32,
    fade: f32,
    m601: f32,
    hs: [f32; 2],
    dim: f32, // (Your video's: its lighter parts toned down most, so the words over it read)
    q: [f32; 2], // (the panels' blurred copy's size, px: fs_frost — gfx.rs' Under)
    _pad: f32,
}

// a frame of it: its numbers, the frame showing, and how many jumps there have been (at each, the frame showing is
// held, dissolving into the next once it's up)
struct Draw {
    u: Uni,
    pic: Arc<Pic>,
    cuts: u64,
}

/// Kept with egui's renderer: made the first time the video shows (on a thread of its own, as Extreme lyrics' passes).
#[derive(Default)]
pub struct Gpu {
    m: Option<Made>,
    job: Option<std::thread::JoinHandle<Made>>,
}

impl Gpu {
    // its planes given back (the pipeline stays: small, slow to make) once it's been off and faded
    fn let_go() {
        let Some(rs) = crate::intro::RS.get() else { return };
        let mut r = rs.renderer.write();
        if let Some(m) = r.callback_resources.get_mut::<Gpu>().and_then(|g| g.m.as_mut()) {
            (m.sets, m.group, m.cur) = ([None, None], None, 0);
        }
    }

    // made while the first video is looked for, not once its first frame's to be drawn
    fn ready() {
        let Some(rs) = crate::intro::RS.get() else { return };
        let mut r = rs.renderer.write();
        if r.callback_resources.get::<Gpu>().is_none() {
            r.callback_resources.insert(Gpu::default());
        }
        if let Some(g) = r.callback_resources.get_mut::<Gpu>() {
            g.make(&rs.device, rs.target_format);
        }
    }

    fn make(&mut self, device: &wgpu::Device, fmt: wgpu::TextureFormat) {
        if self.m.is_none() && self.job.is_none() {
            let device = device.clone();
            self.job = Some(std::thread::spawn(move || Made::new(&device, fmt)));
        }
    }
}

// a frame's two planes on the card, and which frame's they hold
struct Planes {
    n: u64,
    w: u32,
    h: u32,
    tex: Option<(wgpu::Texture, wgpu::Texture)>, // (planes sent from the processor; a frame left on the card has none)
    yv: wgpu::TextureView,
    cv: wgpu::TextureView,
    _on_card: Option<Bound>,
}

// a frame left on the card, bound to be drawn: let go only once the card has done all that was asked of it, so the
// decoder never writes over a picture still being drawn
struct Bound(Option<Arc<Pic>>, wgpu::Queue);
impl Drop for Bound {
    fn drop(&mut self) {
        let p = self.0.take();
        self.1.on_submitted_work_done(move || drop(p));
    }
}

struct Made {
    pipe: wgpu::RenderPipeline,
    frost: wgpu::RenderPipeline, // (the same, into the panels' blurred copy: gfx.rs' Under)
    lay: wgpu::BindGroupLayout,
    ub: wgpu::Buffer,
    smp: wgpu::Sampler,
    // (two sets, taking turns at each jump: the one showing, the one held)
    sets: [Option<Planes>; 2],
    cur: usize,
    cuts: u64,
    group: Option<wgpu::BindGroup>,
}

impl Planes {
    fn new(device: &wgpu::Device, w: u32, h: u32) -> Self {
        let tex = |w: u32, h: u32, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("music video"),
                size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let (y, c) = (tex(w, h, wgpu::TextureFormat::R8Unorm), tex(w.div_ceil(2), h.div_ceil(2), wgpu::TextureFormat::Rg8Unorm));
        Self { n: 0, w, h, yv: y.create_view(&Default::default()), cv: c.create_view(&Default::default()), tex: Some((y, c)), _on_card: None }
    }

    // `p`'s planes in `set`: a frame left on the card as it is (its texture's two planes, read by the same shader),
    // else sent to the card. Whether the views are new (the bind group to be made again)
    fn put(set: &mut Option<Planes>, device: &wgpu::Device, queue: &wgpu::Queue, p: &Arc<Pic>) -> bool {
        #[cfg(windows)]
        if let Some((yv, cv)) = p.card.as_ref().and_then(|k| k.views(device)) {
            *set = Some(Planes { n: p.n, w: p.w, h: p.h, tex: None, yv, cv, _on_card: Some(Bound(Some(p.clone()), queue.clone())) });
            return true;
        }
        // (on the card but not to be had by this device: read back, and sent as the others are)
        #[cfg(windows)]
        let back = p.card.as_ref().map(|k| k.planes());
        #[cfg(windows)]
        let (py, uv) = back.as_ref().map_or((&p.y, &p.uv), |b| (&b.0, &b.1));
        #[cfg(not(windows))]
        let (py, uv) = (&p.y, &p.uv);
        let new = set.as_ref().is_none_or(|s| s.tex.is_none() || (s.w, s.h) != (p.w, p.h));
        if new {
            *set = Some(Planes::new(device, p.w, p.h));
        }
        let s = set.as_mut().unwrap();
        s.n = p.n;
        let Some((y, c)) = &s.tex else { return new };
        let send = |t: &wgpu::Texture, b: &[u8], w: u32, h: u32, bpp: u32| {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                b,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            )
        };
        send(y, py, p.w, p.h, 1);
        send(c, uv, p.w.div_ceil(2), p.h.div_ceil(2), 2);
        new
    }
}

impl Made {
    fn new(device: &wgpu::Device, fmt: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("music video"), source: wgpu::ShaderSource::Wgsl(SRC.into()) });
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let uni = wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let smp = wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let lay = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("music video"), entries: &[uni, smp, tex(2), tex(3), tex(4), tex(5)] });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&lay)], immediate_size: 0 });
        let premul = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
        };
        let mk = |fs: &str, format| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("music video"),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_full"), buffers: &[], compilation_options: Default::default() },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), targets: &[Some(wgpu::ColorTargetState { format, blend: Some(premul), write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (pipe, frost) = (mk("fs_video", fmt), mk("fs_frost", wgpu::TextureFormat::Rgba8Unorm));
        let ub = device.create_buffer(&wgpu::BufferDescriptor { label: Some("music video"), size: std::mem::size_of::<Uni>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let smp = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("music video"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        Self { pipe, frost, lay, ub, smp, sets: [None, None], cur: 0, cuts: 0, group: None }
    }
}

impl egui_wgpu::CallbackTrait for Draw {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, sd: &egui_wgpu::ScreenDescriptor, _enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let Some(fmt) = res.get::<super::gpu::Gpu>().map(|g| g.fmt) else { return Vec::new() };
        if res.get::<Gpu>().is_none() {
            res.insert(Gpu::default());
        }
        let Some(g) = res.get_mut::<Gpu>() else { return Vec::new() };
        g.make(device, fmt);
        if let Some(j) = g.job.take_if(|j| j.is_finished()) {
            g.m = j.join().ok();
        }
        let Some(m) = g.m.as_mut() else { return Vec::new() };
        // a jump: the frame showing held, the next ones into the other set
        if self.cuts != m.cuts {
            m.cuts = self.cuts;
            if m.sets[m.cur].is_some() {
                m.cur = 1 - m.cur;
                m.group = None;
            }
        }
        // a new frame: put on the card
        let p = &self.pic;
        if m.sets[m.cur].as_ref().is_none_or(|s| s.n != p.n) && Planes::put(&mut m.sets[m.cur], device, queue, p) {
            m.group = None;
        }
        // (the dissolve over: the frame held for it let go — made again at the next jump)
        if self.u.hold == 0. && m.sets[1 - m.cur].take().is_some() {
            m.group = None;
        }
        let (now, held) = (m.sets[m.cur].as_ref().unwrap(), m.sets[1 - m.cur].as_ref().or(m.sets[m.cur].as_ref()).unwrap());
        if m.group.is_none() {
            let e = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
            m.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("music video"),
                layout: &m.lay,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: m.ub.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&m.smp) },
                    e(2, &now.yv),
                    e(3, &now.cv),
                    e(4, &held.yv),
                    e(5, &held.cv),
                ],
            }));
        }
        let mut u = self.u;
        u.hs = [held.w as f32, held.h as f32];
        u.q = sd.size_in_pixels.map(|x| (x / 4).max(1) as f32); // (gfx.rs' quarter: fit)
        queue.write_buffer(&m.ub, 0, bytemuck::bytes_of(&u));
        // (under the panels too: they frost it — gfx.rs' Under)
        let under = crate::gfx::Under { pipe: m.frost.clone(), group: m.group.clone().unwrap(), verts: None, n: 0..3 };
        crate::gfx::under(res, under);
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        let Some(m) = res.get::<Gpu>().and_then(|g| g.m.as_ref()) else { return };
        let Some(group) = m.group.as_ref() else { return };
        rp.set_pipeline(&m.pipe);
        rp.set_bind_group(0, group, &[]);
        rp.draw(0..3, 0..1);
    }
}

// ---------- Windows' Media Foundation ----------

/// The tests' music video (--test-video <file>): 45 s of 1920 x 1080 at 30 frames a second, made with Windows' own
/// H.264 encoder into a fragmented MP4 as YouTube's are — each frame's number along its top in 16 blocks (white a one:
/// `mark` reads it back), a colour for each second, a bar crossing it each second. 0: made.
pub fn test_video(path: &str) -> i32 {
    #[cfg(windows)]
    let r = mf::encode_test(std::path::Path::new(path), 1920, 1080, 30, 45);
    #[cfg(not(windows))]
    let r: Result<(), String> = Err(format!("{path}: Media Foundation is Windows' own"));
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("netherflow: the test video: {e}");
            1
        }
    }
}

/// A music video's own index, where its stream has one — YouTube's fragmented MP4s open with their header (ftyp,
/// moov) and a sidx of their parts: where the header ends, each part's start (its time in s, its place in bytes) and
/// the last one's end in time. mf::decode opens a jump from the part it falls in, through the door (stream.rs's
/// skipping): Windows' own reader, asked to jump, walks the file a box at a time — a quarter of a megabyte asked for
/// each, over the internet ~40 of them, and Starboy's video never showed (15 Dec, a real run)
#[derive(Debug, PartialEq)]
pub(crate) struct Index {
    pub head: u64,
    pub parts: Vec<(f64, u64)>,
    pub end: f64,
    pub bytes: u64, // (where its last part ends)
}

impl Index {
    /// Which part a time falls in (the first, for a time before it)
    pub fn at(&self, t: f64) -> usize {
        self.parts.partition_point(|p| p.0 <= t).saturating_sub(1)
    }
}

pub(crate) fn index(b: &[u8]) -> Option<Index> {
    let n32 = |b: &[u8], at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as u64);
    let n64 = |b: &[u8], at: usize| Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?));
    let (mut at, mut head) = (0usize, None);
    while at + 8 <= b.len() {
        let (size, hdr) = match n32(b, at)? {
            1 => (n64(b, at + 8)?, 16),
            0 => return None,
            n => (n, 8),
        };
        if size < hdr {
            return None;
        }
        let end = at.checked_add(usize::try_from(size).ok()?)?;
        match &b[at + 4..at + 8] {
            b"moov" => head = Some(end as u64),
            b"sidx" => {
                let s = b.get(at + hdr as usize..end)?;
                let scale = n32(s, 8)?;
                let (mut t, first, p) = if *s.first()? == 0 { (n32(s, 12)?, n32(s, 16)?, 20) } else { (n64(s, 12)?, n64(s, 20)?, 28) };
                let count = u16::from_be_bytes(s.get(p + 2..p + 4)?.try_into().ok()?) as usize;
                let (mut off, mut parts) = (end as u64 + first, Vec::with_capacity(count));
                for k in 0..count {
                    let (size, dur) = (n32(s, p + 4 + 12 * k)?, n32(s, p + 8 + 12 * k)?);
                    if size >> 31 == 1 {
                        return None; // (a part that's an index of its own: not YouTube's kind)
                    }
                    parts.push((t as f64 / scale.max(1) as f64, off));
                    (t, off) = (t + dur, off + size);
                }
                return Some(Index { head: head?, parts, end: t as f64 / scale.max(1) as f64, bytes: off }).filter(|i| scale > 0 && !i.parts.is_empty());
            }
            _ => {}
        }
        at = end;
    }
    None
}

/// A fragmented MP4's video track, as its header (moov) says — YouTube's streams' (H.264), ffmpeg's —: its id, its
/// picture's size, its clock (ticks a second), its edit list's start (in its ticks: taken off each frame's time), each
/// NAL unit's length's bytes, its SPS and PPS (a start code before each), and a frame's duration and size where its
/// parts don't say (trex) — or a WebM's (webm())
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vid {
    pub id: u32,
    pub w: u32,
    pub h: u32,
    pub scale: u32,
    pub shift: i64,
    pub nal: usize,
    pub setup: Vec<u8>,
    pub defaults: (u32, u32),
    pub webm: i64, // (a WebM's clock: ns a tick of its blocks' times; 0, an MP4's)
}

/// One of a part's frames: when it's shown and for how long (in its track's ticks), and where its bytes are in the part
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sample {
    pub pts: i64,
    pub dur: i64,
    pub at: std::ops::Range<usize>,
}

/// Bytes a..=z of a music video, a megabyte of them at most, handed on as they come: how many came
pub(crate) type Fetch = Arc<dyn Fn(u64, u64, &mut dyn FnMut(&[u8])) -> Result<u64, String> + Send + Sync>;

// n bytes at k, big-endian
fn be(b: &[u8], k: usize, n: usize) -> Option<u64> {
    b.get(k..k.checked_add(n)?).map(|x| x.iter().fold(0, |a, &c| a << 8 | c as u64))
}

// the whole boxes in b: each one's name, what's in it, and where it starts
fn boxes(b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8], usize)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let (size, hdr) = match be(b, at, 4)? {
            1 => (be(b, at + 8, 8)?, 16),
            0 => ((b.len() - at) as u64, 8),
            n => (n, 8),
        };
        let end = at.checked_add(usize::try_from(size).ok()?).filter(|&e| size >= hdr as u64 && e <= b.len())?;
        let r = (&b[at + 4..at + 8], &b[at + hdr..end], at);
        at = end;
        Some(r)
    })
}

fn kid<'a>(b: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    boxes(b).find(|x| x.0 == name).map(|x| x.1)
}

/// The video track in a fragmented MP4's first bytes, H.264's only (AV1's is read by Windows' own reader)
pub(crate) fn track(head: &[u8]) -> Option<Vid> {
    let moov = kid(head, b"moov")?;
    let trex = |id: u32| kid(moov, b"mvex").and_then(|m| boxes(m).filter(|x| x.0 == b"trex").map(|x| x.1).find(|t| be(t, 4, 4) == Some(id as u64)));
    boxes(moov).filter(|x| x.0 == b"trak").find_map(|(_, trak, _)| {
        let mdia = kid(trak, b"mdia")?;
        if kid(mdia, b"hdlr")?.get(8..12)? != b"vide" {
            return None;
        }
        let (tkhd, mdhd) = (kid(trak, b"tkhd")?, kid(mdia, b"mdhd")?);
        let id = be(tkhd, if *tkhd.first()? == 1 { 20 } else { 12 }, 4)? as u32;
        let scale = be(mdhd, if *mdhd.first()? == 1 { 20 } else { 12 }, 4)? as u32;
        let stsd = kid(kid(kid(mdia, b"minf")?, b"stbl")?, b"stsd")?;
        let (kind, entry, _) = boxes(stsd.get(8..)?).next()?;
        if kind != b"avc1" && kind != b"avc3" {
            return None;
        }
        let c = kid(entry.get(78..)?, b"avcC")?;
        let mut setup = Vec::new();
        let mut k = 5;
        for mask in [0x1fu8, 0xff] {
            let n = *c.get(k)? & mask;
            k += 1;
            for _ in 0..n {
                let len = be(c, k, 2)? as usize;
                setup.extend_from_slice(&[0, 0, 0, 1]);
                setup.extend_from_slice(c.get(k + 2..k + 2 + len)?);
                k += 2 + len;
            }
        }
        // (its edit list: the first edit that shows some of it, from where in it)
        let shift = kid(trak, b"edts").and_then(|e| kid(e, b"elst")).and_then(|l| {
            let (v1, n) = (*l.first()? == 1, be(l, 4, 4)? as usize);
            (0..n.min(64)).find_map(|i| {
                let t = if v1 { be(l, 16 + 20 * i, 8)? as i64 } else { be(l, 12 + 12 * i, 4)? as u32 as i32 as i64 };
                (t >= 0).then_some(t)
            })
        });
        let d = trex(id).map_or((0, 0), |t| (be(t, 12, 4).unwrap_or(0) as u32, be(t, 16, 4).unwrap_or(0) as u32));
        Some(Vid { id, w: be(entry, 24, 2)? as u32, h: be(entry, 26, 2)? as u32, scale, shift: shift.unwrap_or(0), nal: (*c.get(4)? & 3) as usize + 1, setup, defaults: d, webm: 0 })
    })
}

// a WebM's element at k: its id, where what it holds starts, where that ends (None: it doesn't say)
#[cfg(windows)]
fn element(b: &[u8], k: usize) -> Option<(u64, usize, Option<usize>)> {
    let n = b.get(k)?.leading_zeros() as usize + 1;
    let l = b.get(k + n)?.leading_zeros() as usize + 1;
    if n > 4 || l > 8 {
        return None;
    }
    let (at, most) = (k + n + l, (1u64 << (7 * l)) - 1);
    let size = be(b, k + n, l)? & most;
    Some((be(b, k, n)?, at, if size == most { None } else { Some(at.checked_add(usize::try_from(size).ok()?)?) }))
}

// the whole elements in b, one after another: each one's id and what it holds
#[cfg(windows)]
fn elements(b: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    let mut k = 0;
    std::iter::from_fn(move || {
        let (id, at, end) = element(b, k)?;
        k = end?;
        Some((id, b.get(at..k)?))
    })
}

/// A WebM's video track, VP9's only, and its index, from its first bytes — YouTube's over 1080 lines: its cues are before
/// its first cluster, each cluster a part that starts with a key frame. Its times in tenths of a microsecond, as Windows'
/// own reader gives them (which asked for it a quarter of a megabyte at a time: 4K caught up with its song 5.7 s on)
#[cfg(windows)]
pub(crate) fn webm(b: &[u8]) -> Option<(Vid, Index)> {
    fn one(b: &[u8], id: u64) -> Option<&[u8]> {
        elements(b).find(|e| e.0 == id).map(|e| e.1)
    }
    let num = |b: &[u8], id: u64| one(b, id).and_then(|x| be(x, 0, x.len()));
    let (ebml, _, seg) = element(b, 0)?;
    let (segment, seg, end) = element(b, seg?)?;
    if (ebml, segment) != (0x1a45_dfa3, 0x1853_8067) {
        return None;
    }
    let top = b.get(seg..)?;
    let (info, tracks, cues) = (one(top, 0x1549_a966)?, one(top, 0x1654_ae6b)?, one(top, 0x1c53_bb6b)?);
    let t = elements(tracks).filter(|e| e.0 == 0xae).map(|e| e.1).find(|t| num(t, 0x83) == Some(1))?;
    if one(t, 0x86)? != b"V_VP9" || one(t, 0x6d80).is_some() {
        return None; // (another codec, or its blocks packed or locked)
    }
    let (v, id, tick, long) = (one(t, 0xe0)?, num(t, 0xd7)?, num(info, 0x2a_d7b1).unwrap_or(1_000_000), one(info, 0x4489)?);
    let secs = |x: f64| x * tick as f64 / 1e9;
    let long = if long.len() == 4 { f32::from_bits(be(long, 0, 4)? as u32) as f64 } else { f64::from_bits(be(long, 0, 8)?) };
    let mut parts = Vec::new();
    for c in elements(cues).filter(|e| e.0 == 0xbb).map(|e| e.1) {
        let p = elements(c).filter(|e| e.0 == 0xb7).map(|e| e.1).find(|p| num(p, 0xf7) == Some(id))?;
        parts.push((secs(num(c, 0xb3)? as f64), seg as u64 + num(p, 0xf1)?));
    }
    parts.dedup_by_key(|p| p.1);
    let ix = Index { head: parts.first()?.1, end: secs(long), parts, bytes: end? as u64 };
    let sound = tick > 0 && ix.parts.last()?.1 < ix.bytes && ix.parts.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1);
    let tr = Vid { id: id as u32, w: num(v, 0xb0)? as u32, h: num(v, 0xba)? as u32, scale: 10_000_000, shift: 0, nal: 0, setup: Vec::new(), defaults: ((num(t, 0x23_e383).unwrap_or(0) / 100) as u32, 0), webm: tick as i64 };
    sound.then_some((tr, ix))
}

// a WebM part's frames, those whole here: its clusters' blocks
#[cfg(windows)]
fn blocks(part: &[u8], tr: &Vid) -> Vec<Sample> {
    let (mut out, mut k, mut base) = (Vec::new(), 0, 0);
    while let Some((id, at, end)) = element(part, k) {
        if matches!(id, 0x1f43_b675 | 0xa0) {
            k = at; // (a cluster, or a block with more said of it: what it holds is next)
            continue;
        }
        let Some((end, x)) = end.and_then(|e| Some((e, part.get(at..e)?))) else { break };
        match id {
            0xe7 => base = be(x, 0, x.len()).unwrap_or(0) as i64,
            // (its track, its time from its cluster's, its flags — one frame in it, never several —, the frame)
            0xa3 | 0xa1 => {
                let n = x.first().map_or(8, |f| f.leading_zeros() as usize) + 1;
                let (Some(t), Some(0)) = (be(x, n, 2), x.get(n + 2).map(|f| f & 6)) else { break };
                if be(x, 0, n).is_some_and(|i| i & ((1u64 << (7 * n)) - 1) == tr.id as u64) {
                    out.push(Sample { pts: (base + t as u16 as i16 as i64) * tr.webm / 100, dur: tr.defaults.0 as i64, at: at + n + 3..end });
                }
            }
            _ => {}
        }
        k = end;
    }
    // (a track that doesn't say how long a frame is: till the next one)
    if tr.defaults.0 == 0 {
        for i in 1..out.len() {
            out[i - 1].dur = (out[i].pts - out[i - 1].pts).max(0);
        }
    }
    out
}

/// A part's frames — its moof (YouTube's and ffmpeg's: one traf, its runs) then its mdat —, the part `at` bytes into its
/// file (where a traf gives its data's place in the file) and `t0` seconds in (where it gives no time of its own); as
/// far as it's here (`part`, of its `whole` length): an MP4's moof says where its frames will be
pub(crate) fn samples(part: &[u8], whole: usize, tr: &Vid, at: u64, t0: f64) -> Vec<Sample> {
    #[cfg(windows)]
    if tr.webm > 0 {
        return blocks(part, tr);
    }
    let mut out = read(part, whole, tr, at, t0);
    // (the video's times, or counted from the part's own start: whichever its earliest frame is nearer — never told
    // from what the decoder gives back)
    let start = (t0 * tr.scale as f64).round() as i64;
    if out.iter().map(|s| s.pts).min().is_some_and(|m| m.abs() < (m - start).abs()) {
        out.iter_mut().for_each(|s| s.pts += start);
    }
    out
}

fn read(part: &[u8], whole: usize, tr: &Vid, at: u64, t0: f64) -> Vec<Sample> {
    let mut out = Vec::new();
    for (_, moof, start) in boxes(part).filter(|x| x.0 == b"moof") {
        for (_, traf, _) in boxes(moof).filter(|x| x.0 == b"traf") {
            let Some(h) = kid(traf, b"tfhd") else { continue };
            if be(h, 4, 4) != Some(tr.id as u64) {
                continue;
            }
            // (tfhd's own fields, those its flags say it has, in their order)
            let (f, mut k) = (be(h, 0, 4).unwrap_or(0) & 0xff_ffff, 8);
            let mut has = |bit: u64, n: usize| {
                (f & bit != 0)
                    .then(|| {
                        k += n;
                        be(h, k - n, n)
                    })
                    .flatten()
            };
            let base = has(0x1, 8).map_or(start as i64, |b| b as i64 - at as i64);
            has(0x2, 4);
            let (dur0, size0) = (has(0x8, 4).unwrap_or(tr.defaults.0 as u64), has(0x10, 4).unwrap_or(tr.defaults.1 as u64));
            let mut dts = kid(traf, b"tfdt").and_then(|t| be(t, 4, if t.first() == Some(&1) { 8 } else { 4 })).map_or((t0 * tr.scale as f64).round() as i64, |d| d as i64);
            let mut next = base; // (a run that says nothing of its place: just after the one before)
            for (_, run, _) in boxes(traf).filter(|x| x.0 == b"trun") {
                let (rf, n, mut k) = (be(run, 0, 4).unwrap_or(0) & 0xff_ffff, be(run, 4, 4).unwrap_or(0), 8);
                let mut field = |bit: u64| {
                    (rf & bit != 0)
                        .then(|| {
                            k += 4;
                            be(run, k - 4, 4)
                        })
                        .flatten()
                };
                let mut pos = field(0x1).map_or(next, |o| base + o as u32 as i32 as i64);
                field(0x4);
                for _ in 0..n {
                    let dur = field(0x100).unwrap_or(dur0) as i64;
                    let size = field(0x200).unwrap_or(size0) as i64;
                    field(0x400);
                    let cto = field(0x800).map_or(0, |c| c as u32 as i32 as i64);
                    let Some(z) = usize::try_from(pos + size).ok().filter(|&z| pos >= 0 && size > 0 && z <= whole) else { return out };
                    out.push(Sample { pts: dts + cto - tr.shift, dur, at: pos as usize..z });
                    (dts, pos) = (dts + dur, pos + size);
                }
                next = pos;
            }
        }
    }
    out
}

// an H.264 access unit with the codec's set-up (SPS and PPS) in it: after its delimiter where it starts with one, which
// has to stay first — set before it, Windows' decoder takes the set-up for a frame of its own, gives it the frame's
// time, and the frame itself comes out with none (0): late, or every frame after it a part's start ahead
pub(crate) fn set_up(b: &mut Vec<u8>, setup: &[u8]) {
    let at = match b.get(4) {
        Some(x) if x & 31 == 9 => b[4..].windows(4).position(|w| w == [0, 0, 0, 1]).map_or(b.len(), |k| k + 4),
        _ => 0,
    };
    b.splice(at..at, setup.iter().copied());
}

// an H.264 frame's NAL units, each after its length (n bytes, as MP4 has them), with a start code before each instead
// (as Windows' decoder reads them)
pub(crate) fn annexb(b: &[u8], n: usize, out: &mut Vec<u8>) {
    let mut k = 0;
    while let Some(len) = be(b, k, n) {
        let end = (k + n).saturating_add(len as usize).min(b.len());
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&b[k + n..end]);
        k = end;
    }
}

// the line left to a song's first bytes, while they come: nothing of a video's asked for, nor taken, 3 s at most (from `t0`)
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
fn give_way(t0: std::time::Instant) {
    while crate::stream::starting() && t0.elapsed().as_secs() < 3 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "android"))]
// bytes a..=z of the video, a megabyte at most (a long answer is slow in coming): from its address as the door gets
// them, each ask said in the door's log; or from its file
pub(crate) fn fetch(url: &str, door: bool) -> Fetch {
    let url = url.to_string();
    Arc::new(move |a: u64, z: u64, each: &mut dyn FnMut(&[u8])| -> Result<u64, String> {
        let z = z.min(a + (1 << 20) - 1);
        if !door {
            use std::io::{Read, Seek};
            let (mut f, mut out) = (std::fs::File::open(&url).map_err(|x| x.to_string())?, Vec::new());
            f.seek(std::io::SeekFrom::Start(a)).map_err(|x| x.to_string())?;
            f.take(z + 1 - a).read_to_end(&mut out).map_err(|x| x.to_string())?;
            each(&out);
            return Ok(out.len() as u64);
        }
        let (mut n, t0) = (0, std::time::Instant::now());
        give_way(t0);
        let (code, _, b) = crate::stream::video_part(&url, a, z, &mut |_, _, b| {
            each(b.get(n..).unwrap_or_default());
            n = b.len();
            give_way(t0);
        })?;
        if b.len() == 1 << 20 {
            QUICK.store(t0.elapsed().as_secs_f64() < 0.4, Ordering::Relaxed);
        }
        let mut l = crate::stream::VIDEO_LOG.lock().unwrap();
        if l.len() < 64 {
            l.push(format!("mv part {a}-{z} | {code} | {} bytes | {:.2} s", b.len(), t0.elapsed().as_secs_f64()));
        }
        drop(l);
        let b = match code {
            206 => &b[..],
            200 => b.get(a as usize..).unwrap_or_default(), // (a host that sends the whole of it whatever's asked)
            _ => return Err(format!("HTTP {code}")),
        };
        let b = &b[..b.len().min((z + 1 - a) as usize)];
        each(b.get(n..).unwrap_or_default());
        Ok(b.len() as u64)
    })
}

// (a video's last megabyte was quick to come: one connection doesn't fill such a line, two do — a slow one they'd only share)
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
static QUICK: AtomicBool = AtomicBool::new(false);

// a video's bytes from a place on, as they come: asked for a megabyte after another on a thread of its own, as far as it's
// told (`go`; and how far two of them at once), stopped when let go; how far they've come (`to`)
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
struct Coming {
    parts: mpsc::Receiver<Bytes>, // (each ask's, in turn)
    now: Option<Bytes>,
    go: mpsc::Sender<(u64, u64)>,
    to: Arc<AtomicU64>,
}
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
type Bytes = mpsc::Receiver<Result<Vec<u8>, String>>;
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
impl Coming {
    fn from(get: &Fetch, mut a: u64) -> Coming {
        let ((tx, parts), (go, till), to) = (mpsc::channel(), mpsc::channel::<(u64, u64)>(), Arc::new(AtomicU64::new(a)));
        let (get, come) = (get.clone(), to.clone());
        std::thread::spawn(move || {
            let mut other = None::<std::thread::JoinHandle<bool>>; // (the megabyte before, still coming)
            for (z, both) in till {
                while a < z {
                    let b = z.min(a + (1 << 20));
                    let ((out, part), get, come) = (mpsc::channel(), get.clone(), come.clone());
                    if tx.send(part).is_err() {
                        return;
                    }
                    let ask = move || {
                        let (mut at, mut wanted) = (a, true);
                        while at < b {
                            let r = get(at, b - 1, &mut |x| {
                                wanted &= x.is_empty() || out.send(Ok(x.to_vec())).is_ok();
                                come.fetch_add(x.len() as u64, Ordering::Relaxed);
                            });
                            match r {
                                Ok(n) if n > 0 && wanted => at += n,
                                r => {
                                    let _ = out.send(Err(r.err().unwrap_or("nothing came".into())));
                                    return false;
                                }
                            }
                        }
                        true
                    };
                    if other.is_none() && b < both && QUICK.load(Ordering::Relaxed) {
                        other = Some(std::thread::spawn(ask));
                    } else if !(ask() & other.take().is_none_or(|t| t.join().unwrap_or(false))) {
                        return;
                    }
                    a = b;
                }
            }
        });
        Coming { parts, now: None, go, to }
    }

    // its next bytes in turn, waited for if `wait`; None: no more will come (or, not waited for, none are here)
    fn next(&mut self, wait: bool) -> Option<Result<Vec<u8>, String>> {
        loop {
            if self.now.is_none() {
                self.now = if wait { self.parts.recv().ok() } else { self.parts.try_recv().ok() };
            }
            let part = self.now.as_ref()?;
            match if wait { part.recv().map_err(|x| x.into()) } else { part.try_recv() } {
                Ok(x) => return Some(x),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(_) => self.now = None, // (that megabyte's whole: on to the next)
            }
        }
    }
}

/// A video's frames in the order they're decoded, each as soon as its bytes are here: a part's first ones while the rest
/// of it is on its way, the next parts' bytes after them (ask)
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
pub(crate) struct Feed {
    pub tr: Vid,
    pub parts: Vec<(u64, u64, f64)>, // (each one's first byte, the one after its last, its time)
    get: Fetch,
    pub want: f64, // (where in it the song is, as a part's gone on from: what's before that comes two megabytes at once)
    pub k: usize,  // (the part being decoded)
    at: u64,      // (where in the video what's here starts)
    here: Vec<u8>,
    coming: Option<Coming>,
    till: u64, // (as far as it's been asked for)
    queue: VecDeque<Sample>,
    given: usize,
    pub done: u64, // (how far into the video its frames have been given)
    fresh: bool,
    /// Its frames a second, by its frames' own durations, once they're known
    pub fps: Option<f64>,
}
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
impl Feed {
    pub fn new(tr: &Vid, ix: &Index, get: &Fetch) -> Feed {
        let ends = ix.parts.iter().skip(1).map(|p| p.1).chain([ix.bytes]);
        let parts = ix.parts.iter().zip(ends).map(|(p, z)| (p.1, z, p.0)).collect();
        Feed { tr: tr.clone(), parts, get: get.clone(), want: 0., k: 0, at: 0, here: Vec::new(), coming: None, till: 0, queue: VecDeque::new(), given: 0, done: 0, fresh: true, fps: None }
    }

    /// A video opened: its first bytes read till `read` finds its track and its index in them — 64 KB at most, or, `near`
    /// its start, on into its first part in the same ask. None: not one read here; its index alone, if it has one
    pub fn open(get: &Fetch, near: bool, read: impl Fn(&[u8]) -> Option<(Vid, Index)>) -> (Option<Feed>, Option<Index>) {
        const HEAD: u64 = 1 << 16;
        let (mut b, mut found, mut coming, mut till) = (Vec::new(), None, None, HEAD);
        if near {
            let mut c = Coming::from(get, 0);
            till = 1 << 20;
            let _ = c.go.send((till, u64::MAX));
            while found.is_none() && b.len() < HEAD as usize {
                let Some(Ok(x)) = c.next(true) else { break };
                b.extend(x);
                found = read(&b);
            }
            coming = Some(c);
        } else {
            // (all of these read, so their connection's free for its part's ask)
            let _ = get(0, HEAD - 1, &mut |x| b.extend(x));
            found = read(&b);
        }
        match found {
            Some((tr, ix)) => (Some(Feed { here: b, coming, till, ..Feed::new(&tr, &ix, get) }), Some(ix)),
            None => (None, index(&b)),
        }
    }

    /// From part k on: what's here of it already is kept, and what's nearly here waited for
    pub fn go(&mut self, k: usize) {
        let (a, end) = (self.parts[k].0, self.at + self.here.len() as u64);
        let come = self.coming.as_ref().map_or(end, |c| c.to.load(Ordering::Relaxed));
        if a < self.at || a > come + (256 << 10) || a > self.till {
            (self.at, self.coming) = (a, None);
            self.here.clear();
        }
        (self.k, self.given, self.fresh, self.done) = (k, 0, true, a);
        self.queue.clear();
        self.trim();
        self.ask(true);
    }

    // what came long before the part let go: two parts are kept, 12 MB of them at most — a line sung again is here still
    fn trim(&mut self) {
        let a = self.parts[self.k].0;
        let from = self.parts[self.k.saturating_sub(2)..self.k].iter().map(|p| p.0).find(|p| a - p <= 12 << 20).unwrap_or(a);
        let early = from.saturating_sub(self.at).min(self.here.len() as u64);
        self.here.drain(..early as usize);
        self.at += early;
    }

    // its bytes asked for, two parts on but never more than 16 MB past what's been given: a jump a few seconds ahead is here
    // already (as far as Windows' own reader kept of a WebM); `new`: a part begun
    fn ask(&mut self, new: bool) {
        let end = self.parts[(self.k + 2).min(self.parts.len() - 1)].1;
        let z = Some((self.done + (16 << 20)) >> 20 << 20).filter(|z| *z < end).unwrap_or(end); // (in whole megabytes)
        if !new && z <= self.till {
            return;
        }
        // (two at once as far as the song is, and half as far again: it moves on meanwhile)
        let (a, e, t) = self.parts[self.k];
        let long = self.parts.get(self.k + 1).map_or(5., |p| p.2 - t);
        let both = a + ((e - a) as f64 * ((self.want - t) / long).clamp(0., 1.) * 1.5) as u64;
        if self.coming.as_ref().is_none_or(|c| c.go.send((z, both)).is_err()) && new {
            // (its fetch failed on the way: what came before that is kept, and it's asked for on from there)
            while let Some(Ok(x)) = self.coming.as_mut().and_then(|c| c.next(false)) {
                self.here.extend(x);
            }
            let c = Coming::from(&self.get, self.at + self.here.len() as u64);
            let _ = c.go.send((z, both));
            (self.coming, self.till) = (Some(c), 0);
        }
        self.till = self.till.max(z);
    }

    // (more of it, waited for)
    fn more(&mut self) -> Result<(), String> {
        let got = self.coming.as_mut().and_then(|c| c.next(true)).ok_or("its fetch fell over")??;
        // (room for the whole of its part, no more: not twice as much as it holds, as a Vec grows)
        let whole = (self.parts[self.k].1 - self.at).max((self.here.len() + got.len()) as u64);
        self.here.reserve_exact(whole as usize - self.here.len());
        self.here.extend(got);
        self.trim();
        Ok(())
    }

    /// Its next frame known of, if not all here yet: false at its end
    pub fn ready(&mut self) -> Result<bool, String> {
        while self.queue.is_empty() {
            let (a, z, t) = self.parts[self.k];
            let whole = (z - a) as usize;
            let part = self.here.get((a - self.at) as usize..).unwrap_or_default();
            let here = part.len().min(whole);
            let all = samples(&part[..here], whole, &self.tr, a, t);
            if all.len() > self.given {
                let mut d: Vec<i64> = all.iter().map(|s| s.dur).filter(|&d| d > 0).collect();
                d.sort_unstable();
                self.fps = d.get(d.len() / 2).map(|&m| self.tr.scale as f64 / m as f64).or(self.fps);
                self.queue = all[self.given..].to_vec().into();
                self.given = all.len();
            } else if here < whole {
                self.more()?;
            } else if self.given == 0 {
                return Err(format!("no frames in its part at {t:.1} s"));
            } else if self.k + 1 == self.parts.len() {
                return Ok(false);
            } else {
                self.go(self.k + 1);
            }
        }
        Ok(true)
    }

    /// Its next frame: when it's shown, how long, its bytes, and whether it's its part's first (a key frame); None after
    /// its last
    pub fn next(&mut self) -> Result<Option<(i64, i64, &[u8], bool)>, String> {
        if !self.ready()? {
            return Ok(None);
        }
        let s = self.queue.pop_front().ok_or("no frame")?;
        let a = self.parts[self.k].0;
        self.done = a + s.at.end as u64;
        while self.at + (self.here.len() as u64) < self.done {
            self.more()?;
        }
        self.ask(false);
        let at = (a - self.at) as usize;
        Ok(Some((s.pts, s.dur, &self.here[at + s.at.start..at + s.at.end], std::mem::take(&mut self.fresh))))
    }
}

// catching up with the song (it's at `want`; its bytes decoded as far as `given`, `speed` of them a second): the part to go
// on from instead — the song's own where it's past this one's end; the next where the song's there before the decoder would
// have caught up (or a third of a second from now: it takes about that to come). A part starts with a key frame: nothing
// before it is needed
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
fn sooner(parts: &[(u64, u64, f64)], k: usize, want: f64, given: u64, speed: Option<f64>) -> Option<usize> {
    let here = parts.partition_point(|p| p.2 <= want).saturating_sub(1);
    if here > k {
        return Some(here);
    }
    let ((a, z, from), next) = (parts[k], parts.get(k + 1)?.2);
    let rate = (z - a) as f64 / (next - from);
    let behind = a as f64 + rate * (want - from) - given as f64;
    (behind > (speed? - rate) * (next - want).max(0.3)).then_some(k + 1)
}

// the decoder's wait: a frame wanted (fewer than a few ahead of where it should be), or a jump, its place; None: stopped
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
fn wanted(sh: &Sh) -> Option<Option<f64>> {
    let mut s = sh.0.lock().unwrap();
    loop {
        if s.stop {
            return None;
        }
        if s.seek.is_some() || s.few() {
            return Some(s.seek.take());
        }
        // (asleep till the song has got to where the next one's wanted; or the screen says so: paused, at its end, not
        // drawn)
        let next = s.ready.len().checked_sub(AHEAD).filter(|_| !s.ended && s.live()).map(|k| s.ready[k].t - s.now());
        s = match next {
            Some(t) => sh.1.wait_timeout(s, std::time::Duration::from_secs_f64(t.max(1e-3))).unwrap().0,
            None => sh.1.wait(s).unwrap(),
        };
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))] // (Android: the same reader — rav1d is Rust, the phone's own decoder not needed)
mod lin;
#[cfg(any(target_os = "linux", target_os = "android"))]
use lin as mf;
#[cfg(windows)]
mod mf {
    use super::{fetch, sooner, wanted, Feed, Index, Pic, Sh, Vid, PICS};
    use eframe::egui_wgpu::wgpu;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use windows::core::{Interface, GUID, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, LUID};
    use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
    use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGIResource1, DXGI_SHARED_RESOURCE_READ};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
    use windows::Win32::System::Com::{CoIncrementMTAUsage, CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VT_I8;

    fn e(x: windows::core::Error) -> String {
        x.message().to_string()
    }

    /// Media Foundation started on this thread (COM too), and stopped when it's dropped.
    pub struct On;
    impl On {
        pub fn start() -> Result<On, String> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                MFStartup(0x0002_0070, 0).map_err(e)?; // (MF_VERSION, the whole of it)
            }
            Ok(On)
        }
    }
    impl Drop for On {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
            }
        }
    }

    /// On battery (the page's: 30 frames a second then, else 60).
    pub fn on_battery() -> bool {
        #[repr(C)]
        struct Power {
            ac: u8,
            flags: u8,
            percent: u8,
            saver: u8,
            life: u32,
            full: u32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemPowerStatus(s: *mut Power) -> i32;
        }
        let mut p = Power { ac: 255, flags: 0, percent: 0, saver: 0, life: 0, full: 0 };
        unsafe { GetSystemPowerStatus(&mut p) != 0 && p.ac == 0 }
    }

    /// The kinds of video this computer decodes, the lightest first: Windows' own H.264, then VP9 and AV1 where their
    /// decoders are installed (the page asks the browser which it decodes with little power; here each is decoded on
    /// the processor, where H.264 is by far the lightest).
    pub fn codecs() -> Vec<&'static str> {
        // (asked of Windows once: 0.1 s, at every song)
        static HAS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
        if let Some(h) = HAS.get() {
            return h.clone();
        }
        let has = |sub: GUID| unsafe {
            let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: sub };
            let (mut all, mut n) = (std::ptr::null_mut(), 0u32);
            let flags = MFT_ENUM_FLAG(MFT_ENUM_FLAG_SYNCMFT.0 | MFT_ENUM_FLAG_ASYNCMFT.0 | MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_LOCALMFT.0 | MFT_ENUM_FLAG_SORTANDFILTER.0);
            let ok = MFTEnumEx(MFT_CATEGORY_VIDEO_DECODER, flags, Some(&input), None, &mut all, &mut n).is_ok();
            for k in 0..n as usize {
                drop(std::ptr::read(all.add(k)));
            }
            if !all.is_null() {
                CoTaskMemFree(Some(all as _));
            }
            ok && n > 0
        };
        let all: Vec<_> = [("avc1", MFVideoFormat_H264), ("vp9", MFVideoFormat_VP90), ("av01", MFVideoFormat_AV1)].into_iter().filter(|x| has(x.1)).map(|x| x.0).collect();
        if !all.is_empty() {
            let _ = HAS.set(all.clone());
        }
        all
    }

    // (a media type: its kind and subtype, then its numbers)
    unsafe fn kind(major: &GUID, sub: &GUID, n32: &[(&GUID, u32)], n64: &[(&GUID, u64)]) -> Result<IMFMediaType, String> {
        let t = MFCreateMediaType().map_err(e)?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, major).map_err(e)?;
        t.SetGUID(&MF_MT_SUBTYPE, sub).map_err(e)?;
        for (k, v) in n32 {
            t.SetUINT32(*k, *v).map_err(e)?;
        }
        for (k, v) in n64 {
            t.SetUINT64(*k, *v).map_err(e)?;
        }
        Ok(t)
    }

    /// The graphics card's own video decoder (DXVA, through Media Foundation): its frames stay on the card, not in the
    /// process, and each is read back into the same two planes the processor's decoder gives — video decodes bit for bit,
    /// so the same picture, coloured by the app's own numbers as before (never Windows' video processor). A video the card
    /// can't decode (or no card with a decoder: the software one has none) is the processor's, as before.
    #[derive(Clone)]
    pub struct Card {
        dev: ID3D11Device,
        ctx: ID3D11DeviceContext,
        man: IMFDXGIDeviceManager,
        fence: Option<ID3D11Fence>, // (what it's been asked, done: none on a Windows without them)
        share: bool,                // (its frames left on the card for the screen: the screen's device is on this card too)
    }

    // the card's device, kept from one video to the next (with Media Foundation, whose it is): made while the first is
    // looked for — 0.4 s, the decoders' first start 0.2 more —, let go with the last
    struct Kit(Option<Card>, #[allow(dead_code)] On);
    unsafe impl Send for Kit {}
    static KIT: std::sync::Mutex<Option<Kit>> = std::sync::Mutex::new(None);
    fn kit() -> Option<Card> {
        let mut k = KIT.lock().unwrap();
        // (none had, or its card gone since — a driver put in anew —: tried again at each video, as when each made its own)
        if k.as_ref().and_then(|k| k.0.as_ref()).is_none_or(|c| unsafe { c.dev.GetDeviceRemovedReason() }.is_err()) {
            // (what it made outlives the thread that made it)
            static STAY: std::sync::Once = std::sync::Once::new();
            STAY.call_once(|| {
                let _ = unsafe { CoIncrementMTAUsage() };
            });
            *k = On::start().ok().map(|on| Kit(Card::new(screens_card()).ok(), on));
        }
        k.as_ref()?.0.clone()
    }

    /// A video about to be looked for, `height` lines at most: what will decode it made meanwhile, on a thread of its own.
    pub fn ready(height: u32) {
        if KIT.try_lock().is_ok_and(|k| k.is_none()) {
            std::thread::spawn(move || {
                let (_on, card) = (On::start(), kit());
                codecs();
                let webm = (height > 1080) as i64;
                let _ = unsafe { decoder(&Vid { id: 1, w: 1920, h: 1080, scale: 1, shift: 0, nal: 4, setup: Vec::new(), defaults: (0, 0), webm }, card.as_ref()) };
            });
        }
    }

    /// No more videos: what was kept for the next let go (on a thread of its own: a device takes a moment).
    pub fn let_go() {
        std::thread::spawn(|| {
            KEPT.lock().unwrap().clear();
            *KIT.lock().unwrap() = None;
        });
    }

    /// A decoded frame left on the card: a texture of the frame's own size that both Direct3D 11 (which decodes) and 12
    /// (which draws) see, its two planes the decoder's own bytes.
    pub struct Kept {
        card: Card,
        tex: ID3D11Texture2D,
        handle: HANDLE,
        w: u32,
        h: u32,
        views: std::sync::OnceLock<Option<(wgpu::TextureView, wgpu::TextureView)>>,
    }
    // (a Direct3D 11 device is free-threaded, its context made safe between threads: Card::new)
    unsafe impl Send for Kept {}
    unsafe impl Sync for Kept {}
    impl Drop for Kept {
        fn drop(&mut self) {
            let _ = unsafe { CloseHandle(self.handle) };
        }
    }

    // textures let go, taken again by the next frames (as SPARE's planes)
    pub static KEPT: std::sync::Mutex<Vec<Kept>> = std::sync::Mutex::new(Vec::new());

    /// The screen's card, where its device can read a decoder's frames (Direct3D 12 with NV12 textures): its number.
    fn screens_card() -> Option<LUID> {
        let rs = crate::intro::RS.get()?;
        luid(&rs.device)
    }
    pub fn luid(device: &wgpu::Device) -> Option<LUID> {
        if !device.features().contains(wgpu::Features::TEXTURE_FORMAT_NV12) {
            return None;
        }
        let hal = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() }?;
        Some(unsafe { hal.raw_device().GetAdapterLuid() })
    }

    impl Kept {
        pub fn spare(self) {
            let mut s = KEPT.lock().unwrap();
            if s.len() >= 3 {
                s.remove(0);
            }
            s.push(self);
        }

        fn new(card: &Card, w: u32, h: u32) -> Result<Kept, String> {
            {
                let mut s = KEPT.lock().unwrap();
                if let Some(k) = s.iter().position(|k| (k.w, k.h) == (w, h) && k.card.dev == card.dev) {
                    return Ok(s.remove(k));
                }
            }
            let d = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_NV12,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: (D3D11_RESOURCE_MISC_SHARED.0 | D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0) as u32,
            };
            unsafe {
                let mut t = None;
                card.dev.CreateTexture2D(&d, None, Some(&mut t)).map_err(e)?;
                let tex = t.ok_or("no texture")?;
                let handle = tex.cast::<IDXGIResource1>().map_err(e)?.CreateSharedHandle(None, DXGI_SHARED_RESOURCE_READ.0, PCWSTR::null()).map_err(e)?;
                Ok(Kept { card: card.clone(), tex, handle, w, h, views: Default::default() })
            }
        }

        /// Its brightness and colour as the screen's device reads them (its first use opens it there, then kept).
        pub fn views(&self, device: &wgpu::Device) -> Option<(wgpu::TextureView, wgpu::TextureView)> {
            self.views
                .get_or_init(|| unsafe {
                    let mut r = None::<ID3D12Resource>;
                    device.as_hal::<wgpu::hal::api::Dx12>()?.raw_device().OpenSharedHandle(self.handle, &mut r).ok()?;
                    let size = wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 };
                    let hal = wgpu::hal::dx12::Device::texture_from_raw(r?, wgpu::TextureFormat::NV12, wgpu::TextureDimension::D2, size, 1, 1);
                    let desc = wgpu::TextureDescriptor { label: Some("music video's frame"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::NV12, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] };
                    // (left in Direct3D's common state for Direct3D 11: read by a shader, it's promoted and falls back by itself)
                    let t = device.create_texture_from_hal::<wgpu::hal::api::Dx12>(hal, &desc, wgpu::TextureUses::RESOURCE);
                    let view = |format, aspect| t.create_view(&wgpu::TextureViewDescriptor { format: Some(format), aspect, ..Default::default() });
                    Some((view(wgpu::TextureFormat::R8Unorm, wgpu::TextureAspect::Plane0), view(wgpu::TextureFormat::Rg8Unorm, wgpu::TextureAspect::Plane1)))
                })
                .clone()
        }

        /// Its two planes copied back to the processor (the tests' frame number; a device that can't open it).
        pub fn planes(&self) -> (Vec<u8>, Vec<u8>) {
            let (w, h) = (self.w as usize, self.h as usize);
            let (mut y, mut uv) = (Vec::new(), Vec::new());
            let got = unsafe {
                self.card.copy_out(&self.tex, 0, &mut None, |p, pitch, tall| {
                    for r in 0..h {
                        y.extend_from_slice(std::slice::from_raw_parts(p.add(r * pitch), w));
                    }
                    for r in 0..h / 2 {
                        uv.extend_from_slice(std::slice::from_raw_parts(p.add((tall + r) * pitch), w));
                    }
                })
            };
            if got.is_err() {
                (y, uv) = (vec![0; w * h], vec![128; w * h / 2]);
            }
            (y, uv)
        }
    }

    impl Card {
        /// `screen`: the screen's card (luid), its frames left on it where that's the decoding one too.
        pub fn new(screen: Option<LUID>) -> Result<Card, String> {
            unsafe {
                let (mut d, mut c) = (None::<ID3D11Device>, None::<ID3D11DeviceContext>);
                D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)).map_err(e)?;
                let (dev, ctx) = (d.ok_or("no card")?, c.ok_or("no card")?);
                let _ = dev.cast::<ID3D11Multithread>().map_err(e)?.SetMultithreadProtected(true);
                let (mut n, mut m) = (0, None);
                MFCreateDXGIDeviceManager(&mut n, &mut m).map_err(e)?;
                let man = m.ok_or("no card")?;
                man.ResetDevice(&dev, n).map_err(e)?;
                let same = screen.is_some_and(|s| {
                    let at = dev.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.GetDesc());
                    at.is_ok_and(|d| (d.AdapterLuid.LowPart, d.AdapterLuid.HighPart) == (s.LowPart, s.HighPart))
                });
                let fence = || -> Option<ID3D11Fence> {
                    let mut f = None;
                    dev.cast::<ID3D11Device5>().ok()?.CreateFence(0, D3D11_FENCE_FLAG_NONE, &mut f).ok()?;
                    f
                };
                let fence = fence();
                Ok(Card { dev, ctx, man, share: same && fence.is_some(), fence })
            }
        }

        // whether its decoder takes this kind of video at this size (8 bits a colour, as YouTube's plain ones are)
        fn can(&self, sub: GUID, w: u32, h: u32) -> bool {
            let profile = match sub {
                x if x == MFVideoFormat_H264 => D3D11_DECODER_PROFILE_H264_VLD_NOFGT,
                x if x == MFVideoFormat_VP90 => D3D11_DECODER_PROFILE_VP9_VLD_PROFILE0,
                x if x == MFVideoFormat_AV1 => D3D11_DECODER_PROFILE_AV1_VLD_PROFILE0,
                _ => return false,
            };
            unsafe {
                let Ok(v) = self.dev.cast::<ID3D11VideoDevice>() else { return false };
                let d = D3D11_VIDEO_DECODER_DESC { Guid: profile, SampleWidth: w, SampleHeight: h, OutputFormat: DXGI_FORMAT_NV12 };
                v.CheckVideoDecoderFormat(&profile, DXGI_FORMAT_NV12).is_ok_and(|x| x.as_bool()) && v.GetVideoDecoderConfigCount(&d).is_ok_and(|n| n > 0)
            }
        }

        // a decoded sample's texture (one of the decoder's own, and which slice of it)
        unsafe fn texture(buf: &IMFDXGIBuffer) -> Result<(ID3D11Texture2D, u32), String> {
            let mut tex = None::<ID3D11Texture2D>;
            buf.GetResource(&ID3D11Texture2D::IID, &mut tex as *mut _ as *mut _).map_err(e)?;
            let tex = tex.ok_or("no texture")?;
            let mut d = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut d);
            if d.Format != DXGI_FORMAT_NV12 {
                return Err("the card's frame isn't NV12".into());
            }
            Ok((tex, buf.GetSubresourceIndex().map_err(e)?))
        }

        // its picture (from x, y; w by h) copied into a texture the screen's device reads too, and waited for — the
        // decoder's thread does, the screen's never
        unsafe fn keep(&self, buf: &IMFDXGIBuffer, x: u32, y: u32, w: u32, h: u32) -> Result<Kept, String> {
            let (tex, at) = Card::texture(buf)?;
            let k = Kept::new(self, w, h)?;
            let part = D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 };
            self.ctx.CopySubresourceRegion(&k.tex, 0, 0, 0, 0, &tex, at, Some(&part));
            self.done(0)?;
            Ok(k)
        }

        // what it's been asked waited for, all but the last few
        unsafe fn done(&self, but: u64) -> Result<(), String> {
            static AT: AtomicU64 = AtomicU64::new(8);
            let Some(fence) = &self.fence else { return Ok(()) };
            let v = AT.fetch_add(1, Ordering::Relaxed);
            self.ctx.cast::<ID3D11DeviceContext4>().map_err(e)?.Signal(fence, v).map_err(e)?;
            self.ctx.Flush();
            // (no event: the call itself waits)
            fence.SetEventOnCompletion(v - but, HANDLE::default()).map_err(e)
        }

        // a texture copied where the processor reads it — `stage`, made to its size and kept —, and its rows handed to
        // `f`: the first of them, a row's length, and the rows it's tall (the colour's rows start after those)
        unsafe fn copy_out<R>(&self, tex: &ID3D11Texture2D, at: u32, stage: &mut Option<(ID3D11Texture2D, u32, u32)>, f: impl FnOnce(*const u8, usize, usize) -> R) -> Result<R, String> {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut d);
            if stage.as_ref().is_none_or(|s| (s.1, s.2) != (d.Width, d.Height)) {
                let to = D3D11_TEXTURE2D_DESC { MipLevels: 1, ArraySize: 1, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..d };
                let mut t = None;
                self.dev.CreateTexture2D(&to, None, Some(&mut t)).map_err(e)?;
                *stage = Some((t.ok_or("no texture")?, d.Width, d.Height));
            }
            let to = &stage.as_ref().ok_or("no texture")?.0;
            self.ctx.CopySubresourceRegion(to, 0, 0, 0, 0, tex, at, None);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(to, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(e)?;
            let r = f(m.pData as *const u8, m.RowPitch as usize, d.Height as usize);
            self.ctx.Unmap(to, 0);
            Ok(r)
        }
    }

    // a video's frames, as its decoder gives them: its size and where its picture is in what's decoded (a 1080-line
    // video is decoded 1088 tall), its rows' length, its frames a second, its colours
    // where its frames come from: Windows' own file reader, or its parts read here (Parts)
    enum Src {
        Mf(IMFSourceReader),
        Parts(Box<Parts>),
    }

    struct Reader {
        src: Src,
        // (Windows' reader opened from one of its parts on: that part's time — its frames' times counted from it, or
        // from 0, as it keeps a part's own time or doesn't: `shift`, told by its first frame. The parts read here give
        // the video's times already: samples())
        base: f64,
        shift: Option<f64>,
        v: u32,
        aw: u32,
        ah: u32,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        stride: u32,
        fps: f64,
        m601: bool,
        card: Option<Card>, // (decoding on the graphics card)
        stage: Option<(ID3D11Texture2D, u32, u32)>,
    }

    impl Reader {
        unsafe fn open(url: &str, base: f64, card: Option<&Card>) -> Result<(Reader, f64), String> {
            let h = HSTRING::from(url);
            let a = match card {
                Some(c) => {
                    let mut a: Option<IMFAttributes> = None;
                    MFCreateAttributes(&mut a, 2).map_err(e)?;
                    let a = a.ok_or("no attributes")?;
                    a.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &c.man).map_err(e)?;
                    Some(a)
                }
                None => None,
            };
            let r = MFCreateSourceReaderFromURL(PCWSTR(h.as_ptr()), a.as_ref()).map_err(e)?;
            let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(e)?;
            r.SetStreamSelection(v, true).map_err(e)?;
            if let Some(c) = card {
                let n = r.GetNativeMediaType(v, 0).map_err(e)?;
                let size = n.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e)?;
                if !c.can(n.GetGUID(&MF_MT_SUBTYPE).map_err(e)?, (size >> 32) as u32, size as u32) {
                    return Reader::open(url, base, None);
                }
            }
            r.SetCurrentMediaType(v, None, &kind(&MFMediaType_Video, &MFVideoFormat_NV12, &[], &[])?).map_err(|x| format!("no decoder gives its frames: {}", e(x)))?;
            let dur = r.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).map(|p| p.Anonymous.Anonymous.Anonymous.uhVal as f64 / 1e7).unwrap_or(0.);
            let t = r.GetCurrentMediaType(v).map_err(e)?;
            let mut me = Reader { src: Src::Mf(r), base, shift: None, v, aw: 0, ah: 0, x: 0, y: 0, w: 0, h: 0, stride: 0, fps: 30., m601: false, card: card.cloned(), stage: None };
            me.format(&t)?;
            Ok((me, dur))
        }

        // a video from its part k on, read here (`from`, taken) and decoded by Windows' own decoder
        unsafe fn parts(from: &mut Option<Feed>, k: usize, card: Option<&Card>) -> Result<Reader, String> {
            let f = from.as_mut().ok_or("not read here")?;
            f.go(k); // (its bytes come while the decoder's made)
            let card = card.filter(|c| c.can(kind_of(&f.tr), f.tr.w, f.tr.h));
            let mft = decoder(&f.tr, card)?;
            let t = mft.GetOutputCurrentType(0).map_err(e)?;
            f.ready()?; // (its first frame known of before it's said to be open: its frames' durations)
            let (fps, from) = (f.fps.unwrap_or(30.), from.take().ok_or("not read here")?);
            let mut me = Reader { src: Src::Parts(Box::new(Parts { mft, from, drained: false })), base: 0., shift: Some(0.), v: 0, aw: 0, ah: 0, x: 0, y: 0, w: 0, h: 0, stride: 0, fps, m601: false, card: card.cloned(), stage: None };
            me.format(&t)?;
            Ok(me)
        }

        // its parts, where they're read here
        fn here(&mut self) -> Option<&mut Parts> {
            match &mut self.src {
                Src::Parts(p) => Some(p),
                Src::Mf(_) => None,
            }
        }

        unsafe fn format(&mut self, t: &IMFMediaType) -> Result<(), String> {
            let size = t.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e)?;
            (self.aw, self.ah) = ((size >> 32) as u32, size as u32);
            let mut b = [0u8; std::mem::size_of::<MFVideoArea>()];
            let (x, y, w, h) = match t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut b, None) {
                Ok(()) => {
                    let a: MFVideoArea = std::ptr::read_unaligned(b.as_ptr() as *const MFVideoArea);
                    (a.OffsetX.value.max(0) as u32, a.OffsetY.value.max(0) as u32, a.Area.cx.max(0) as u32, a.Area.cy.max(0) as u32)
                }
                Err(_) => (0, 0, self.aw, self.ah),
            };
            // (even, and inside what's decoded: its colour comes a pixel for two)
            (self.x, self.y) = (x & !1, y & !1);
            (self.w, self.h) = (w.min(self.aw - self.x) & !1, h.min(self.ah - self.y) & !1);
            self.stride = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(self.aw, |s| (s as i32).unsigned_abs()).max(self.aw);
            if let Src::Mf(_) = &self.src {
                // (the parts read here: from their frames' own durations — the decoder's word may be missing)
                self.fps = t.GetUINT64(&MF_MT_FRAME_RATE).ok().filter(|r| (*r as u32) > 0).map_or(30., |r| (r >> 32) as f64 / (r as u32) as f64);
            }
            self.m601 = t.GetUINT32(&MF_MT_YUV_MATRIX).map_or(self.h < 720, |m| m == MFVideoTransferMatrix_BT601.0 as u32);
            if self.w == 0 || self.h == 0 {
                return Err("a picture with no size".into());
            }
            Ok(())
        }

        unsafe fn seek(&self, t: f64) -> Result<(), String> {
            let pv = PROPVARIANT {
                Anonymous: PROPVARIANT_0 {
                    Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_I8, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { hVal: (t * 1e7) as i64 } }),
                },
            };
            match &self.src {
                Src::Mf(r) => r.SetCurrentPosition(&GUID::zeroed(), &pv).map_err(e),
                Src::Parts(_) => Ok(()), // (never asked: Parts::go)
            }
        }

        // the next frame as it's decoded, and its time: None at the end
        unsafe fn next(&mut self) -> Result<Option<(IMFSample, f64)>, String> {
            loop {
                let (s, changed, ts) = match &mut self.src {
                    Src::Mf(r) => {
                        let (mut flags, mut ts) = (0u32, 0i64);
                        let mut s: Option<IMFSample> = None;
                        r.ReadSample(self.v, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut s)).map_err(e)?;
                        if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                            return Err("its stream failed".into());
                        }
                        let changed = match flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                            true => Some(r.GetCurrentMediaType(self.v).map_err(e)?),
                            false => None,
                        };
                        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                            return Ok(None);
                        }
                        (s, changed, ts)
                    }
                    Src::Parts(p) => match p.frame()? {
                        Some((s, changed)) => {
                            let ts = s.GetSampleTime().map_err(e)?;
                            (Some(s), changed, ts)
                        }
                        None => return Ok(None),
                    },
                };
                if let Src::Parts(p) = &self.src {
                    self.fps = p.from.fps.unwrap_or(self.fps);
                }
                if let Some(t) = changed {
                    self.format(&t)?;
                }
                let Some(s) = s else { continue };
                let t = ts as f64 / 1e7;
                return Ok(Some((s, t + *self.shift.get_or_insert(if t + 1. < self.base { self.base } else { 0. }))));
            }
        }

        // a frame's picture copied out (the part that shows, its rows packed), its time `t`
        unsafe fn pic(&mut self, s: &IMFSample, t: f64) -> Result<Pic, String> {
            let (x, y, w, h, ah) = (self.x as usize, self.y as usize, self.w as usize, self.h as usize, self.ah as usize);
            // (on the card: read straight from its texture — or, for the screen's own card, left there)
            let on_card = self.card.as_ref().and_then(|c| Some((c, s.GetBufferByIndex(0).ok()?.cast::<IMFDXGIBuffer>().ok()?)));
            let kept = on_card.as_ref().filter(|(c, _)| c.share).and_then(|(c, b)| c.keep(b, x as u32, y as u32, self.w, self.h).ok());
            let (mut py, mut uv) = match kept {
                Some(_) => (Vec::new(), Vec::new()),
                None => (super::plane(w * h), super::plane(w * h / 2)),
            };
            // (its two planes, the part that shows: `tall` rows of brightness, then the colour's)
            let mut rows = |p: *const u8, pitch: usize, tall: usize| {
                for r in 0..h {
                    py.extend_from_slice(std::slice::from_raw_parts(p.add((y + r) * pitch + x), w));
                }
                for r in 0..h / 2 {
                    uv.extend_from_slice(std::slice::from_raw_parts(p.add(pitch * tall + (y / 2 + r) * pitch + x), w));
                }
            };
            if kept.is_some() {
            } else if let Some((c, b)) = on_card {
                let (tex, at) = Card::texture(&b)?;
                c.copy_out(&tex, at, &mut self.stage, rows)?;
            } else {
                let buf = s.ConvertToContiguousBuffer().map_err(e)?;
                // (a picture in rows of its own length — its two planes one after the other, the colour's from the
                // decoded height on)
                let (mut p, mut pitch, two) = (std::ptr::null_mut::<u8>(), 0i32, buf.cast::<IMF2DBuffer>().ok());
                match &two {
                    Some(b2) => b2.Lock2D(&mut p, &mut pitch).map_err(e)?,
                    None => {
                        buf.Lock(&mut p, None, None).map_err(e)?;
                        pitch = self.stride as i32;
                    }
                }
                rows(p, pitch.unsigned_abs() as usize, ah);
                match &two {
                    Some(b2) => b2.Unlock2D().map_err(e)?,
                    None => buf.Unlock().map_err(e)?,
                }
            }
            Ok(Pic { n: PICS.fetch_add(1, Ordering::Relaxed), t, w: self.w, h: self.h, y: py, uv, m601: self.m601, card: kept })
        }
    }

    fn kind_of(tr: &Vid) -> GUID {
        if tr.webm > 0 { MFVideoFormat_VP90 } else { MFVideoFormat_H264 }
    }

    // Windows' own H.264 or VP9 decoder by itself — no file reader in front of it —, its frames as NV12
    unsafe fn decoder(tr: &Vid, card: Option<&Card>) -> Result<IMFTransform, String> {
        let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: kind_of(tr) };
        let (mut all, mut n) = (std::ptr::null_mut(), 0u32);
        let flags = MFT_ENUM_FLAG(MFT_ENUM_FLAG_SYNCMFT.0 | MFT_ENUM_FLAG_LOCALMFT.0 | MFT_ENUM_FLAG_SORTANDFILTER.0);
        MFTEnumEx(MFT_CATEGORY_VIDEO_DECODER, flags, Some(&input), None, &mut all, &mut n).map_err(e)?;
        let found: Vec<Option<IMFActivate>> = (0..n as usize).map(|k| std::ptr::read(all.add(k))).collect();
        if !all.is_null() {
            CoTaskMemFree(Some(all as _));
        }
        let mft = found.iter().flatten().find_map(|a| a.ActivateObject::<IMFTransform>().ok()).ok_or("no decoder for it")?;
        // (eight threads at most: it takes one for each of the computer's, each holding a frame — 300 MB more at 4K on
        // sixteen — and decodes no faster past these; the same frames)
        if let Ok(a) = mft.GetAttributes() {
            let n = std::thread::available_parallelism().map_or(8, |n| n.get().min(8));
            let _ = a.SetUINT32(&CODECAPI_AVDecNumWorkerThreads, n as u32);
        }
        if let Some(c) = card {
            mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, c.man.as_raw() as usize).map_err(e)?;
        }
        let size = (tr.w as u64) << 32 | tr.h as u64;
        mft.SetInputType(0, &kind(&MFMediaType_Video, &kind_of(tr), &[(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)], &[(&MF_MT_FRAME_SIZE, size)])?, 0).map_err(e)?;
        nv12(&mft)?;
        mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).map_err(e)?;
        mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).map_err(e)?;
        Ok(mft)
    }

    // its frames as NV12 (set again when its stream changes)
    unsafe fn nv12(mft: &IMFTransform) -> Result<(), String> {
        let mut k = 0;
        loop {
            let t = mft.GetOutputAvailableType(0, k).map_err(|x| format!("the decoder gives no NV12 ({})", e(x)))?;
            if t.GetGUID(&MF_MT_SUBTYPE).ok() == Some(MFVideoFormat_NV12) {
                return mft.SetOutputType(0, &t, 0).map_err(e);
            }
            k += 1;
        }
    }

    // a video's parts read here (Feed) and decoded by Windows' own decoder: never Windows' own file reader, which walked
    // YouTube's a part at a time
    struct Parts {
        mft: IMFTransform,
        from: Feed,
        drained: bool,
    }

    impl Parts {
        // on from its part k: the decoder emptied of what it was on
        unsafe fn go(&mut self, k: usize) -> Result<(), String> {
            self.mft.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0).map_err(e)?;
            self.drained = false;
            self.from.go(k);
            Ok(())
        }

        // one frame's bytes to the decoder; at the end, the decoder told to give what it still has. False: nothing left
        unsafe fn feed(&mut self) -> Result<bool, String> {
            let (nal, scale) = (self.from.tr.nal, self.from.tr.scale.max(1) as i64);
            let setup = if self.from.fresh { self.from.tr.setup.clone() } else { Vec::new() };
            let Some((pts, dur, b, first)) = self.from.next()? else {
                if std::mem::replace(&mut self.drained, true) {
                    return Ok(false);
                }
                self.mft.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0).map_err(e)?;
                return Ok(true);
            };
            let tick = |x: i64| x * 10_000_000 / scale;
            // (VP9 as it is: a part's first, a key frame of 8 bits a colour, as the decoder's are asked for)
            if nal == 0 {
                if first && b.first().is_none_or(|x| x & 0xfc != 0x80) {
                    return Err("its part doesn't start with a key frame".into());
                }
                self.mft.ProcessInput(0, &sample(b, tick(pts), tick(dur))?, 0).map_err(e)?;
                return Ok(true);
            }
            let mut u = Vec::with_capacity(b.len() + setup.len() + 64);
            super::annexb(b, nal, &mut u);
            if first {
                super::set_up(&mut u, &setup); // (a part's first frame, a key frame: the codec's set-up with it)
            }
            self.mft.ProcessInput(0, &sample(&u, tick(pts), tick(dur))?, 0).map_err(e)?;
            Ok(true)
        }

        // the next frame decoded, and its media type when that changed; None at the end
        unsafe fn frame(&mut self) -> Result<Option<(IMFSample, Option<IMFMediaType>)>, String> {
            let mut changed = None;
            loop {
                let info = self.mft.GetOutputStreamInfo(0).map_err(e)?;
                let mine = match info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0 {
                    true => None,
                    false => {
                        let s = MFCreateSample().map_err(e)?;
                        s.AddBuffer(&MFCreateMemoryBuffer(info.cbSize.max(1)).map_err(e)?).map_err(e)?;
                        Some(s)
                    }
                };
                let mut out = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: std::mem::ManuallyDrop::new(mine), dwStatus: 0, pEvents: std::mem::ManuallyDrop::new(None) }];
                let mut status = 0u32;
                let r = self.mft.ProcessOutput(0, &mut out, &mut status);
                let (got, _events) = (std::mem::ManuallyDrop::take(&mut out[0].pSample), std::mem::ManuallyDrop::take(&mut out[0].pEvents));
                match r {
                    Ok(()) => {
                        if let Some(s) = got {
                            return Ok(Some((s, changed)));
                        }
                    }
                    Err(x) if x.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                        nv12(&self.mft)?;
                        changed = Some(self.mft.GetOutputCurrentType(0).map_err(e)?);
                    }
                    Err(x) if x.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => {
                        if !self.feed()? {
                            return Ok(None);
                        }
                    }
                    Err(x) => return Err(e(x)),
                }
            }
        }
    }

    // the videos read here: H.264 in a fragmented MP4, VP9 in a WebM — their track and index
    fn kinds(b: &[u8]) -> Option<(Vid, Index)> {
        super::track(b).zip(super::index(b)).or_else(|| super::webm(b))
    }

    // a video opened, at `t` where it has an index, and said in the log
    fn open(url: &str, sh: &Sh, ix: Option<&Index>, feed: &mut Option<Feed>, t: Option<f64>, card: Option<&Card>) -> Result<(Reader, f64), String> {
        let t0 = std::time::Instant::now();
        let part = ix.zip(t).map(|(ix, t)| (ix, ix.at(t)));
        let mut with = |card: Option<&Card>| -> Result<(Reader, f64), String> {
            Ok(match part {
                Some((ix, k)) if feed.is_some() => (unsafe { Reader::parts(feed, k, card)? }, ix.end),
                Some((ix, k)) => unsafe { Reader::open(&format!("{url}&i={}&x={}", ix.head, ix.parts[k].1), ix.parts[k].0, card)? },
                None => unsafe { Reader::open(url, 0., card)? },
            })
        };
        // (the card's decoder that won't open it: the processor's, as before)
        let (r, dur) = with(card).or_else(|x| if card.is_some() { with(None) } else { Err(x) })?;
        let dur = if dur > 0. { dur } else { ix.map_or(0., |ix| ix.end) };
        opened(sh, &r, dur, part.map(|(ix, k)| ix.parts[k].0), t0);
        Ok((r, dur))
    }

    fn opened(sh: &Sh, r: &Reader, dur: f64, part: Option<f64>, t0: std::time::Instant) {
        let mut s = sh.0.lock().unwrap();
        (s.dur, s.fps) = (dur, r.fps);
        let here = if matches!(r.src, Src::Parts(_)) { " | read here" } else { "" };
        let from = part.map_or(String::new(), |t| format!(" | from its part at {t:.1} s{here}"));
        let by = if r.card.is_some() { " | the card's decoder" } else { "" };
        s.log.push(format!("mv opened in {:.2} s | {dur:.0} s long{from}{by}", t0.elapsed().as_secs_f64()));
    }

    /// The decoder's thread: the video opened at its address (the app's own door to its stream), then frames decoded
    /// a few ahead of where it should be, a jump made when it's asked for — the frames before the place it jumped to
    /// (from the key frame before it) and those already late not kept.
    pub fn decode(url: &str, real: Option<&str>, sh: &Sh) {
        let lock = &sh.0;
        let r = (|| -> Result<(), String> {
            let _mf = On::start()?;
            // (its first bytes — from its address, or its file —: its index and its video track, where it's a
            // fragmented MP4 or a WebM as YouTube's are. Each jump then goes on from the part it falls in, its frames
            // read here as they come and decoded by Windows' own decoder: Windows' own file reader walked such a file
            // a part at a time — ~40 asks over the internet, and Starboy's video never showed, 15 Dec, two real runs.
            // An index without a track — AV1 —: opened from its part through the door's skipping, a stream's only)
            let get = fetch(real.unwrap_or(url), real.is_some());
            let near = lock.lock().unwrap().seek.is_some_and(|t| t < 5.);
            let (mut feed, ix) = Feed::open(&get, near, kinds);
            let mut ix = ix.filter(|_| feed.is_some() || real.is_some());
            let mut card = kit();
            // (with an index, opened at its first jump — there always is one, frame()'s first place —: from that part on)
            let (mut v, mut dur) = match ix.as_ref() {
                Some(ix) => (None, ix.end),
                None => open(url, sh, None, &mut feed, None, card.as_ref()).map(|(r, d)| (Some(r), d))?,
            };
            let (mut from, mut late, mut fresh) = (f64::NEG_INFINITY, None::<(IMFSample, f64)>, false);
            let (mut sought, mut lands) = (None::<(f64, std::time::Instant)>, None::<std::time::Instant>);
            let mut ran = None::<(u64, std::time::Instant)>; // (catching up: since when, and from where in its bytes)
            let mut any = false; // (a frame had of it at all)
            let mut run = 0u32; // (frames since the last jump)
            while let Some(seek) = wanted(sh) {
                if let Some(t) = seek {
                    let (t, t0) = (if dur > 3. { t.min(dur - 3.) } else { t }.max(0.), std::time::Instant::now());
                    (late, run) = (None, 0);
                    if let Some(f) = v.as_mut().and_then(Reader::here).map(|p| &mut p.from).or(feed.as_mut()) {
                        f.want = t;
                    }
                    match (v.as_mut().and_then(Reader::here), &ix) {
                        // (read here: the same decoder, on from the part it falls in)
                        (Some(p), Some(ix)) => {
                            let k = ix.at(t);
                            unsafe { p.go(k)? };
                            opened(sh, v.as_ref().unwrap(), dur, Some(ix.parts[k].0), t0);
                        }
                        (None, Some(ix)) => (v, dur) = open(url, sh, Some(ix), &mut feed, Some(t), card.as_ref()).map(|(r, d)| (Some(r), d))?,
                        (_, None) => {
                            if v.is_none() {
                                (v, dur) = open(url, sh, None, &mut feed, None, card.as_ref()).map(|(r, d)| (Some(r), d))?;
                            }
                            if let Some(r) = v.as_ref() {
                                unsafe { r.seek(t)? };
                            }
                        }
                    }
                    let fps = v.as_ref().map_or(30., |r| r.fps);
                    (from, fresh, ran) = (t - 1. / fps, true, None);
                    (sought, lands) = (Some((t, std::time::Instant::now())), Some(std::time::Instant::now()));
                    continue;
                }
                let r = match v.as_mut() {
                    Some(r) => r,
                    None => v.insert(open(url, sh, None, &mut feed, None, card.as_ref())?.0),
                };
                let fps = r.fps;
                let mut got = unsafe { r.next() };
                let mut pic = Ok(None);
                if let Ok(Some((f, t))) = &got {
                    any = true;
                    run += 1;
                    if let Some(c) = r.card.as_ref().filter(|_| run == 130) {
                        crate::island::video::settle(&c.dev); // (some seconds in: sooner, it set as much aside again)
                    }
                    let (f, t) = (f.clone(), *t);
                    let mut s = lock.lock().unwrap();
                    if s.seek.is_some() {
                        continue; // (a jump asked for meanwhile: this one's from before it)
                    }
                    if let Some((to, at)) = sought.take() {
                        s.log.push(format!("mv decoded {t:.2} for a jump to {to:.2} in {:.2} s", at.elapsed().as_secs_f64()));
                    }
                    // (one that's late: its picture not copied out — and, so slow to catch up that the song is at the next
                    // part first — 4K, a slow connection —, on from there: its key frame's up as the song comes to it)
                    if !(fresh && s.free) && (t < from || t < s.now() - 1. / fps) {
                        let (want, live) = (s.now(), s.live());
                        drop(s);
                        late = Some((f, t));
                        // (never more than a few of them under way: left to run ahead of the card, its decoder takes 50 MB more)
                        if let Some(c) = &r.card {
                            let _ = unsafe { c.done(3) };
                        }
                        if let Some(p) = r.here().filter(|_| live) {
                            let (b, at) = *ran.get_or_insert_with(|| (p.from.done, std::time::Instant::now()));
                            let speed = Some(at.elapsed().as_secs_f64()).filter(|s| *s > 0.2).map(|s| (p.from.done - b) as f64 / s);
                            if let Some(k) = sooner(&p.from.parts, p.from.k, want, p.from.done, speed) {
                                (late, ran, p.from.want) = (None, None, want);
                                unsafe { p.go(k)? };
                            }
                        }
                        continue;
                    }
                    drop(s);
                    pic = unsafe { r.pic(&f, t) }.map(Some);
                    if let Err(x) = &pic {
                        got = Err(x.clone());
                    }
                }
                // (nothing had of one read here that isn't as YouTube's are: Windows' own reader. The card's decoder gave
                // up, or gave nothing at all: the processor's from where it should be. Its end with no frame had of it at
                // all — a download's file cut short: Windows' reader opens what's left, its length from its header —: one
                // that won't play, passed over — never waited on for ever)
                if got.is_err() || !any {
                    let why = got.err().unwrap_or("no frame".into());
                    let webm = r.here().is_some_and(|p| p.from.tr.webm > 0);
                    if webm && !any {
                        (v, feed, ix) = (None, None, None);
                    } else if r.card.is_some() {
                        lock.lock().unwrap().log.push(format!("mv the card's decoder gave up ({why}): the processor's"));
                        (card, late) = (None, None);
                        *KIT.lock().unwrap() = None; // (made anew for the next video)
                        feed = match v.take().map(|r| r.src) {
                            Some(Src::Parts(p)) => Some(p.from),
                            _ => None,
                        };
                    } else {
                        return Err(if any { why } else { "no frames in it".into() });
                    }
                    let mut s = lock.lock().unwrap();
                    let want = s.want;
                    s.seek.get_or_insert(want);
                    continue;
                }
                // (its end: the last frame kept, if none after a jump was)
                let end = got.is_ok_and(|g| g.is_none());
                if end && lock.lock().unwrap().ready.is_empty() {
                    pic = late.take().map(|(f, t)| unsafe { r.pic(&f, t) }).transpose();
                }
                let mut s = lock.lock().unwrap();
                if s.seek.is_some() {
                    continue;
                }
                s.ended |= end;
                let Some(p) = pic.unwrap_or(None) else { continue };
                if end {
                    // (as it is, however late)
                } else if fresh && s.free {
                    // (one not in step shows the first frame after its jump wherever that is — the screen carries on
                    // from it — instead of decoding on to where the song's got to meanwhile, which a slow connection
                    // makes long)
                    if p.t < s.now() - 1. / fps {
                        (s.landed, s.want) = (Some(p.t), p.t);
                    }
                    lands = None;
                } else {
                    if let Some(at) = lands.take() {
                        s.log.push(format!("mv caught up at {:.2} in {:.2} s", p.t, at.elapsed().as_secs_f64()));
                    }
                    if p.t <= s.want {
                        let want = s.want;
                        s.ready.retain(|q| q.t > want); // (the ones before it: late now)
                    }
                }
                fresh = false;
                s.ready.push_back(Arc::new(p));
            }
            Ok(())
        })();
        // (its frames ahead let go with it, and the spare planes they leave)
        lock.lock().unwrap().ready.clear();
        super::SPARE.lock().unwrap().clear();
        KEPT.lock().unwrap().clear();
        if let Err(x) = r {
            lock.lock().unwrap().err = Some(x);
        }
    }

    // (a frame of `bytes`, at `t` for `d`, in tenths of a microsecond)
    unsafe fn sample(bytes: &[u8], t: i64, d: i64) -> Result<IMFSample, String> {
        let b = MFCreateMemoryBuffer(bytes.len() as u32).map_err(e)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None).map_err(e)?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        b.Unlock().map_err(e)?;
        b.SetCurrentLength(bytes.len() as u32).map_err(e)?;
        let s = MFCreateSample().map_err(e)?;
        s.AddBuffer(&b).map_err(e)?;
        s.SetSampleTime(t).map_err(e)?;
        s.SetSampleDuration(d).map_err(e)?;
        Ok(s)
    }

    /// The card's decoder against the processor's — a WebM's by Windows' own reader, read here on the card —, the whole of
    /// each file: every frame's two planes, time, size and colours the same. How many frames of each the card decoded (0:
    /// it can't decode that one).
    #[cfg(test)]
    pub fn same_both_ways(path: &str, screen: Option<LUID>, mut both: impl FnMut(&Arc<Pic>, &Arc<Pic>)) -> u32 {
        let _mf = On::start().unwrap();
        let card = Card::new(screen).unwrap();
        let open = |card: Option<&Card>| unsafe {
            let mut feed = Feed::open(&fetch(path, false), false, kinds).0.filter(|f| f.tr.webm == 0 || card.is_some());
            if feed.is_some() { Reader::parts(&mut feed, 0, card).unwrap() } else { Reader::open(path, 0., card).unwrap().0 }
        };
        let (mut a, mut b) = (open(None), open(Some(&card)));
        if b.card.is_none() {
            return 0;
        }
        let mut n = 0;
        loop {
            let next = |r: &mut Reader| unsafe { r.next().unwrap().map(|(f, t)| Arc::new(r.pic(&f, t).unwrap())) };
            let (x, y) = match (next(&mut a), next(&mut b)) {
                (Some(x), Some(y)) => (x, y),
                (x, y) => {
                    assert!(x.is_none() && y.is_none(), "{path}: one ended at frame {n} before the other");
                    return n;
                }
            };
            assert_eq!((x.t, x.w, x.h, x.m601), (y.t, y.w, y.h, y.m601), "{path}: frame {n}");
            assert_eq!(y.card.is_some(), screen.is_some(), "{path}: frame {n} not where it should be");
            let back = y.card.as_ref().map(|k| k.planes());
            let (py, puv) = back.as_ref().map_or((&y.y, &y.uv), |b| (&b.0, &b.1));
            assert!(x.y == *py, "{path}: frame {n}'s brightness differs in {} bytes", x.y.iter().zip(py).filter(|p| p.0 != p.1).count());
            assert!(x.uv == *puv, "{path}: frame {n}'s colour differs in {} bytes", x.uv.iter().zip(puv).filter(|p| p.0 != p.1).count());
            both(&x, &y);
            n += 1;
        }
    }

    /// Every frame a reader of a marked video gives, after jumps all over it, carries its time's own number (but for the
    /// file's own delay): how many frames were looked at, and the first few that didn't (their number, their time's).
    #[cfg(test)]
    pub fn marked_after_jumps(path: &str, fps: f64, len: f64, on_card: bool, jumps: u32) -> (u32, Vec<(u32, u32, f64)>) {
        let _mf = On::start().unwrap();
        let card = on_card.then(|| Card::new(None).unwrap());
        let (mut feed, ix) = Feed::open(&fetch(path, false), false, kinds);
        let mut r = unsafe { if feed.is_some() { Reader::parts(&mut feed, 0, card.as_ref()).unwrap() } else { Reader::open(path, 0., card.as_ref()).unwrap().0 } };
        assert_eq!(r.card.is_some(), on_card, "{path}: the card can't decode it");
        let (mut n, mut bad, mut off) = (0, Vec::new(), None);
        for j in 0..jumps {
            // (all over it, forward and back)
            let t = (j as f64 * 0.618_034).fract() * (len - 3.).max(0.);
            match r.here() {
                Some(p) => unsafe { p.go(ix.as_ref().unwrap().at(t)).unwrap() },
                None => unsafe { r.seek(t).unwrap() },
            }
            let (mut after, mut last) = (0, None);
            // (on to where it was asked, and a few past it — some jumps read on much further, the song's own way)
            while after < if j % 7 == 0 { 90 } else { 6 } {
                let Some((f, t0)) = (unsafe { r.next().unwrap() }) else { break };
                let p = unsafe { r.pic(&f, t0).unwrap() };
                n += 1;
                let (k, want) = (super::mark(&p), (p.t * fps).round() as u32);
                // (a file's own delay, the same all through it: B-frames' in a plain MP4, which Windows' reader keeps)
                if (want as i64 - k as i64 != *off.get_or_insert(want as i64 - k as i64) || last.replace(k).is_some_and(|l| l + 1 != k)) && bad.len() < 8 {
                    bad.push((k, want, t));
                }
                after += (p.t >= t) as u32;
            }
        }
        (n, bad)
    }

    /// Frame `i` of the tests' video, as NV12: its number in 16 blocks along the top eighth (white a one), under them
    /// a colour for its second and a white bar a second across, and along the bottom a band of noise (so the video
    /// takes as much room as a real one: as many parts fetched, as much to decode).
    pub fn test_frame(i: u32, w: u32, h: u32, fps: u32) -> Vec<u8> {
        let (w, h) = (w as usize, h as usize);
        let mut b = vec![0u8; w * h * 3 / 2];
        // (the second's colour: round the wheel, in a studio's levels as BT.709 has them)
        let hue = ((i / fps) as f32 * 0.137).fract();
        let c = |k: f32| ((hue + k) * std::f32::consts::TAU).cos() * 0.35 + 0.5;
        let (r, g, bl) = (c(0.), c(2. / 3.), c(1. / 3.));
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
        let (yy, u, v) = ((16. + 219. * l) as u8, (128. + 224. * (bl - l) / 1.8556) as u8, (128. + 224. * (r - l) / 1.5748) as u8);
        let (band, bar, bw) = (h / 8, (i % fps) as usize * w / fps as usize, (w / 48).max(2));
        for (y, row) in b[..w * h].chunks_exact_mut(w).enumerate() {
            if y < band {
                for (x, px) in row.iter_mut().enumerate() {
                    *px = if (i >> (15 - x * 16 / w)) & 1 == 1 { 235 } else { 16 };
                }
            } else if y >= h * 5 / 8 {
                let mut r = (i.wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B)) | 1;
                for px in row.iter_mut() {
                    (r ^= r << 13, r ^= r >> 17, r ^= r << 5);
                    *px = 16 + (r % 220) as u8;
                }
            } else {
                row.fill(yy);
                row[bar..(bar + bw).min(w)].fill(235);
            }
        }
        for (y, row) in b[w * h..].chunks_exact_mut(w).enumerate() {
            for (x, px) in row.chunks_exact_mut(2).enumerate() {
                let plain = y * 2 < band || (bar..bar + bw).contains(&(x * 2));
                px.copy_from_slice(&if plain { [128, 128] } else { [u, v] });
            }
        }
        b
    }

    /// The tests' video written to `path`: `secs` seconds of w x h at `fps`, H.264 at 4 Mbit/s, a key frame every two
    /// seconds, in a fragmented MP4 (as YouTube's are) — or, named .m4v, a plain one: the fragments Windows makes don't
    /// say their time, and its own reader, jumping about in them on a busy computer, can miss some in its count.
    pub fn encode_test(path: &std::path::Path, w: u32, h: u32, fps: u32, secs: u32) -> Result<(), String> {
        let _mf = On::start()?;
        unsafe {
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 2).map_err(e)?;
            let attrs = attrs.ok_or("no attributes")?;
            attrs.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1).map_err(e)?;
            let plain = path.extension().is_some_and(|x| x == "m4v");
            attrs.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, if plain { &MFTranscodeContainerType_MPEG4 } else { &MFTranscodeContainerType_FMPEG4 }).map_err(e)?;
            let hp = HSTRING::from(path.to_string_lossy().as_ref());
            let sw = MFCreateSinkWriterFromURL(PCWSTR(hp.as_ptr()), None::<&IMFByteStream>, &attrs).map_err(e)?;
            let pic = [(&MF_MT_FRAME_SIZE, ((w as u64) << 32) | h as u64), (&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1), (&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)];
            let prog = MFVideoInterlace_Progressive.0 as u32;
            let v = sw.AddStream(&kind(&MFMediaType_Video, &MFVideoFormat_H264, &[(&MF_MT_AVG_BITRATE, 4_000_000), (&MF_MT_INTERLACE_MODE, prog), (&MF_MT_MAX_KEYFRAME_SPACING, fps * 2)], &pic)?).map_err(e)?;
            sw.SetInputMediaType(v, &kind(&MFMediaType_Video, &MFVideoFormat_NV12, &[(&MF_MT_INTERLACE_MODE, prog), (&MF_MT_DEFAULT_STRIDE, w)], &pic)?, None::<&IMFAttributes>).map_err(e)?;
            sw.BeginWriting().map_err(e)?;
            let tick = |i: u32| (i as u64 * 10_000_000 / fps as u64) as i64;
            let r = (0..secs * fps).try_for_each(|i| sw.WriteSample(v, &sample(&test_frame(i, w, h, fps), tick(i), tick(i + 1) - tick(i))?).map_err(e));
            // (stopped or failed part-way: the file finished all the same, so it isn't left open)
            let done = sw.Finalize().map_err(e);
            r.and(done)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A video's link read as the video site's addresses have it: its id, or none for any other place.
    #[test]
    fn a_link_gives_its_video() {
        for l in ["https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=x", "youtu.be/dQw4w9WgXcQ?t=3", "https://m.youtube.com/shorts/dQw4w9WgXcQ", "https://music.youtube.com/watch?feature=share&v=dQw4w9WgXcQ", "  dQw4w9WgXcQ ", "https://www.youtube.com/embed/dQw4w9WgXcQ"] {
            assert_eq!(video_id(l).as_deref(), Some("dQw4w9WgXcQ"), "{l}");
        }
        for l in ["https://example.com/watch?v=dQw4w9WgXcQ", "https://www.youtube.com/@someone", "hello", "https://youtu.be/short"] {
            assert_eq!(video_id(l), None, "{l}");
        }
    }
    use wgpu::naga;

    // (a shader that isn't sound WGSL would stop the app the moment the video first shows: found here instead)
    #[test]
    fn the_shader_is_sound_and_its_numbers_line_up() {
        let m = naga::front::wgsl::parse_str(SRC).unwrap_or_else(|e| panic!("{}", e.emit_to_string(SRC)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(std::mem::size_of::<Uni>(), 64); // (mv.wgsl's U: 16 numbers)
        assert!((ease(0.) - 0.).abs() < 1e-6 && (ease(1.) - 1.).abs() < 1e-6 && (ease(0.5) - 0.8024).abs() < 2e-3, "CSS's ease: {}", ease(0.5));
    }

    #[test]
    fn the_official_video_and_not_another() {
        let t = Track { id: "1001".into(), title: "Crystal Clear".into(), artist: "The Testers".into(), dur: 215., ..Default::default() };
        let v = |id: &str, title: &str, channel: &str, dur: f64| search::Yt { id: id.into(), title: title.into(), channel: channel.into(), dur, ..Default::default() };
        let none = HashSet::new();
        let ok = |y: &search::Yt| fits(y, &t, "Crystal Clear", &none).is_some();
        assert!(ok(&v("a0000000001", "The Testers - Crystal Clear (Official Video)", "The Testers", 218.)));
        assert!(ok(&v("a0000000002", "Crystal Clear [M/V]", "The Testers", 230.)) && ok(&v("a0000000003", "THE TESTERS — CRYSTAL CLEAR (Official   Music Video)", "TheTestersVEVO", 300.)));
        assert!(!ok(&v("a0000000004", "The Testers - Crystal Clear (Official Lyric Video)", "The Testers", 215.)), "a lyric video");
        assert!(!ok(&v("a0000000005", "The Testers - Crystal Clear (Official Audio)", "The Testers", 215.)) && !ok(&v("a0000000006", "The Testers - Crystal Clear (Live) Official Video", "The Testers", 215.)), "its audio, a live take");
        assert!(!ok(&v("a0000000007", "Crystal Clear (Official Video)", "A Fan", 215.)), "not by the artist");
        assert!(!ok(&v("a0000000008", "The Testers - Crystal Clear (Official Video)", "The Testers", 190.)) && !ok(&v("a0000000009", "The Testers - Crystal Clear (Official Video)", "The Testers", 580.)), "too short, too long");
        assert!(!ok(&v("a0000000010", "The Testers - Crystal Clear", "The Testers", 215.)) && !ok(&v("a0000000011", "Crystal Clear MVP highlights", "The Testers", 215.)), "not said to be its video (an MVP isn't an MV)");
        let failed: HashSet<String> = ["a0000000001".to_string()].into();
        assert!(fits(&v("a0000000001", "The Testers - Crystal Clear (Official Video)", "The Testers", 218.), &t, "Crystal Clear", &failed).is_none(), "one that wouldn't play: passed over");
        // said so in other words and languages
        for title in ["Crystal Clear (Official 4K Video)", "Crystal Clear (Official HD Music Video)", "Crystal Clear (Video Oficial)", "Crystal Clear [Clip Officiel]", "Crystal Clear (Offizielles Musikvideo)", "Crystal Clear | Videoclip"] {
            assert!(ok(&v("a0000000012", &format!("The Testers - {title}"), "The Testers", 220.)), "{title}");
        }
        // the artist's own video channel's upload not said to be the video: taken, after those said to be; not their
        // audio, a visualizer, nor another channel's plain upload
        let rank = |id, title, ch, dur| fits(&v(id, title, ch, dur), &t, "Crystal Clear", &none);
        assert_eq!(rank("a0000000013", "The Testers - Crystal Clear", "TheTestersVEVO", 222.), Some(2));
        assert_eq!((rank("a0000000014", "The Testers - Crystal Clear (Official Audio)", "TheTestersVEVO", 215.), rank("a0000000015", "The Testers - Crystal Clear (Official Visualizer)", "TheTestersVEVO", 215.)), (None, None));
        assert_eq!(rank("a0000000016", "The Testers - Crystal Clear", "Big Label Records", 222.), None);
        // the artist's own channel's first, then a label's
        assert_eq!((rank("a0000000017", "The Testers - Crystal Clear (Official Video)", "TheTestersVEVO", 219.), rank("a0000000018", "The Testers - Crystal Clear (Official Video)", "Big Label Records", 219.)), (Some(0), Some(1)));
        assert_eq!((in_step(215., 218.), in_step(215., 212.), in_step(215., 222.), in_step(0., 218.)), (Some(3.), Some(0.), None, None));
        // a name spelled with a letter doubled, or not ("Paro", its video "Paaro"): the same song's; another name isn't
        let paro = Track { id: "1002".into(), title: "Paro".into(), artist: "Aditya Rikhari & UNPLG'd".into(), dur: 171., ..Default::default() };
        assert_eq!(fits(&v("a0000000019", "Aditya Rikhari - Paaro (Official Music Video)", "Aditya Rikhari", 175.), &paro, "Paro", &none), Some(3), "after one named as it is");
        assert!(fits(&v("a0000000020", "Aditya Rikhari - Pyaar (Official Music Video)", "Aditya Rikhari", 175.), &paro, "Paro", &none).is_none());
        // (never another song of theirs whose name is this one's but for a doubled letter: short words, consonants)
        let god = Track { id: "1003".into(), title: "God".into(), artist: "The Testers".into(), dur: 200., ..Default::default() };
        assert!(fits(&v("a0000000021", "The Testers - Good (Official Video)", "The Testers", 205.), &god, "God", &none).is_none());
        let diner = Track { id: "1004".into(), title: "Diner".into(), artist: "The Testers".into(), dur: 200., ..Default::default() };
        assert!(fits(&v("a0000000022", "The Testers - Dinner (Official Video)", "The Testers", 205.), &diner, "Diner", &none).is_none());
    }

    #[test]
    fn the_frame_shown_is_the_newest_whose_time_has_come() {
        let pic = |t: f64| Arc::new(Pic { n: 0, t, w: 2, h: 2, y: vec![0; 4], uv: vec![0; 2], m601: false, #[cfg(windows)] card: None });
        let mut q: VecDeque<_> = [0.0, 1. / 30., 2. / 30., 3. / 30.].into_iter().map(pic).collect();
        assert!(take(&mut q, -0.01).is_none() && q.len() == 4, "early: none (the one showing held)");
        assert_eq!((take(&mut q, 0.07).map(|p| p.t), q.len()), (Some(2. / 30.), 1), "late: the newest due, those before it dropped");
        let f = 1. / 30.;
        assert!(!jump(Some(10.), Some(10.1), 10.05, f, 60., false) && !jump(Some(10.), Some(10.1), 9.95, f, 60., false), "the song's clock wobbling: held, not jumped");
        assert!(jump(Some(10.), Some(10.1), 9., f, 60., false) && jump(Some(10.), Some(10.1), 12., f, 60., false), "back, or well ahead: a jump");
        assert!(!jump(Some(10.), Some(10.1), 12., f, 60., true) && jump(Some(10.), Some(10.1), 9., f, 60., true), "a jump landing: caught up by decoding on, unless it's back");
        assert!(!jump(Some(58.9), Some(59.), 70., f, 60., false), "past its end: its last frame holds");
    }

    // a video made with Windows' own encoder, read back by the decoder's own thread from the file: each frame shown
    // a fragmented MP4's index (YouTube's streams): where its header ends, each part's time and place
    #[test]
    fn a_fragmented_videos_index_read() {
        fn boxed(kind: &[u8], body: &[u8], b: &mut Vec<u8>) {
            b.extend(((body.len() + 8) as u32).to_be_bytes());
            b.extend(kind);
            b.extend(body);
        }
        let mut b = Vec::new();
        boxed(b"ftyp", &[0; 8], &mut b);
        boxed(b"moov", &[0; 16], &mut b);
        // (version 0, reference 1, 1000 a second, the earliest at 0, its first part 8 bytes past it; three parts)
        let mut s = vec![0, 0, 0, 0, 0, 0, 0, 1];
        s.extend(1000u32.to_be_bytes());
        s.extend(0u32.to_be_bytes());
        s.extend(8u32.to_be_bytes());
        s.extend([0, 0, 0, 3]);
        for (size, dur) in [(500u32, 5000u32), (400, 5000), (300, 2500)] {
            s.extend(size.to_be_bytes());
            s.extend(dur.to_be_bytes());
            s.extend(0x9000_0000u32.to_be_bytes());
        }
        boxed(b"sidx", &s, &mut b);
        let e = b.len() as u64;
        let i = index(&b).unwrap();
        assert_eq!((i.head, i.end, i.bytes), (40, 12.5, e + 1208));
        assert_eq!(i.parts, vec![(0., e + 8), (5., e + 508), (10., e + 908)]);
        assert_eq!((i.at(-1.), i.at(7.), i.at(99.)), (0, 1, 2));
        assert!(index(&b[..30]).is_none(), "no index in what's read: none");
    }

    // a fragmented MP4's video track and a part's frames, as read here (YouTube's streams — mf's Parts): its SPS and
    // PPS, its edit list's start taken off, a traf giving its data's place in the whole file, frames shown out of the
    // order they're decoded in, each one's bytes with start codes
    #[test]
    fn a_fragmented_videos_frames_read() {
        fn boxed(kind: &[u8], body: &[u8]) -> Vec<u8> {
            [&((body.len() + 8) as u32).to_be_bytes()[..], kind, body].concat()
        }
        let n = |v: u32| v.to_be_bytes();
        let avcc = boxed(b"avcC", &[1, 100, 0, 40, 0xff, 0xe1, 0, 2, 7, 1, 1, 0, 1, 8]);
        let mut entry = vec![0u8; 78];
        entry[24..28].copy_from_slice(&[7, 128, 4, 56]); // (1920 by 1080)
        entry.extend(&avcc);
        let stsd = boxed(b"stsd", &[&[0u8; 4][..], &n(1), &boxed(b"avc1", &entry)].concat());
        let hdlr = boxed(b"hdlr", &[&[0u8; 8][..], &b"vide"[..], &[0u8; 12][..]].concat());
        let mdia = boxed(b"mdia", &[boxed(b"mdhd", &[&[0u8; 12][..], &n(90000), &n(0)].concat()), hdlr, boxed(b"minf", &boxed(b"stbl", &stsd))].concat());
        let elst = boxed(b"elst", &[&[0u8; 4][..], &n(1), &n(1000), &n(3000), &n(0x10000)].concat());
        let trak = boxed(b"trak", &[boxed(b"tkhd", &[&[0u8; 12][..], &n(7)].concat()), boxed(b"edts", &elst), mdia].concat());
        let trex = boxed(b"trex", &[&[0u8; 4][..], &n(7), &n(1), &n(3000), &n(0), &n(0)].concat());
        let moov = boxed(b"moov", &[trak, boxed(b"mvex", &trex)].concat());
        let tr = track(&moov).unwrap();
        assert_eq!((tr.id, tr.w, tr.h, tr.scale, tr.shift, tr.nal, tr.defaults), (7, 1920, 1080, 90000, 3000, 4, (3000, 0)));
        assert_eq!(tr.setup, vec![0, 0, 0, 1, 7, 1, 0, 0, 0, 1, 8]);
        // (the part 5000 bytes into its file, its data 104 bytes into it: after its moof, 96 bytes, and mdat's header)
        let tfhd = boxed(b"tfhd", &[&n(1)[..], &n(7), &5104u64.to_be_bytes()].concat());
        let tfdt = boxed(b"tfdt", &[&[1u8, 0, 0, 0][..], &450000u64.to_be_bytes()].concat());
        let trun = boxed(b"trun", &[&n(0xa01)[..], &n(2), &n(0), &n(6), &n(6000), &n(5), &n(0)].concat());
        let moof = boxed(b"moof", &boxed(b"traf", &[tfhd, tfdt, trun].concat()));
        assert_eq!(moof.len(), 96);
        let part = [moof, boxed(b"mdat", &[0, 0, 0, 2, 0x65, 0x88, 0, 0, 0, 1, 0x41])].concat();
        let s = samples(&part, part.len(), &tr, 5000, 5.);
        assert_eq!(s, vec![Sample { pts: 453000, dur: 3000, at: 104..110 }, Sample { pts: 450000, dur: 3000, at: 110..115 }]);
        let mut b = Vec::new();
        annexb(&part[104..115], 4, &mut b);
        assert_eq!(b, vec![0, 0, 0, 1, 0x65, 0x88, 0, 0, 0, 1, 0x41]);
        // (the codec's set-up: first, but never before the access unit's delimiter)
        for (unit, with) in [(&[0, 0, 0, 1, 0x65][..], &[0, 0, 0, 1, 7, 0, 0, 0, 1, 0x65][..]), (&[0, 0, 0, 1, 9, 16, 0, 0, 0, 1, 0x65], &[0, 0, 0, 1, 9, 16, 0, 0, 0, 1, 7, 0, 0, 0, 1, 0x65])] {
            let mut u = unit.to_vec();
            set_up(&mut u, &[0, 0, 0, 1, 7]);
            assert_eq!(u, with);
        }
        // (the same part 100 s in, its times counted from its own start: the video's all the same)
        let pts: Vec<i64> = samples(&part, part.len(), &tr, 5000, 100.).iter().map(|s| s.pts).collect();
        assert_eq!(pts, vec![453000 + 9_000_000, 450000 + 9_000_000]);
        assert!(track(&moov[..60]).is_none() && samples(&part[..100], 100, &tr, 5000, 5.).is_empty(), "cut short: nothing read");
        assert_eq!(samples(&part[..100], part.len(), &tr, 5000, 5.), s, "its frames' places known as soon as its moof is here");
    }

    // a WebM (YouTube's over 1080 lines, VP9) read here: its track, its index from its cues, each cluster a part — and its
    // frames given as their bytes come, not once their part's all here; a part gone back to, and one gone on to
    #[cfg(windows)]
    #[test]
    fn a_webms_frames_read_as_they_come() {
        let el = |id: u32, body: &[u8]| [&id.to_be_bytes()[(id.leading_zeros() / 8) as usize..], &(0x0100_0000_0000_0000 | body.len() as u64).to_be_bytes(), body].concat();
        let n = |id: u32, v: u32| el(id, &v.to_be_bytes());
        let info = el(0x1549_a966, &[n(0x2a_d7b1, 1_000_000), el(0x4489, &10_000f64.to_be_bytes())].concat());
        let video = el(0xe0, &[n(0xb0, 2560), n(0xba, 1440)].concat());
        let tracks = el(0x1654_ae6b, &el(0xae, &[n(0xd7, 1), n(0x83, 1), el(0x86, b"V_VP9"), n(0x23_e383, 40_000_000), video].concat()));
        // (two of its frames in each part, the second in a group: at 0 and 40 ms, and 5 s on from those)
        let part = |t: u32, k: u8| el(0x1f43_b675, &[n(0xe7, t), el(0xa3, &[0x81, 0, 0, 0x80, 0x82, k]), el(0xa0, &el(0xa1, &[0x81, 0, 40, 0, 0x86, k]))].concat());
        let (a, b) = (part(0, 1), part(5000, 2));
        let cue = |t: u32, at: usize| el(0xbb, &[n(0xb3, t), el(0xb7, &[n(0xf7, 1), n(0xf1, at as u32)].concat())].concat());
        let cues = |at: usize| el(0x1c53_bb6b, &[cue(0, at), cue(5000, at + a.len())].concat());
        let first = info.len() + tracks.len() + cues(0).len();
        let file = [el(0x1a45_dfa3, &[]), el(0x1853_8067, &[info, tracks, cues(first), a.clone(), b.clone()].concat())].concat();
        let (tr, ix) = webm(&file[..file.len() - a.len() - b.len()]).unwrap();
        let head = file.len() - a.len() - b.len();
        assert_eq!((tr.id, tr.w, tr.h, tr.defaults.0, tr.webm), (1, 2560, 1440, 400_000, 1_000_000));
        assert_eq!(ix, Index { head: head as u64, parts: vec![(0., head as u64), (5., (head + a.len()) as u64)], end: 10., bytes: file.len() as u64 });
        assert!(webm(&file[..head - 1]).is_none(), "its cues not whole yet");
        // (handed on 7 bytes at a time; the first part's last 7 not till its first frame has been given)
        let (go, gate) = mpsc::channel::<()>();
        let (gate, held, src) = (Mutex::new(gate), head + a.len() - 7, file.clone());
        let get: Fetch = Arc::new(move |a, z, each| {
            for k in (a as usize..=z as usize).step_by(7) {
                if (k..k + 7).contains(&held) {
                    let _ = gate.lock().unwrap().recv_timeout(std::time::Duration::from_secs(3));
                }
                each(&src[k..(k + 7).min(z as usize + 1)]);
            }
            Ok(z + 1 - a)
        });
        let (f, _) = Feed::open(&get, true, |b| webm(b).map(|(tr, ix)| (tr, Index { bytes: ix.bytes, ..ix })));
        let mut f = f.unwrap();
        f.go(0);
        let t0 = std::time::Instant::now();
        assert_eq!(f.next(), Ok(Some((0, 400_000, &[0x82, 1][..], true))));
        assert!(t0.elapsed().as_secs_f64() < 2., "its first frame waited for the rest of its part");
        go.send(()).unwrap();
        assert_eq!(f.next(), Ok(Some((400_000, 400_000, &[0x86, 1][..], false))));
        assert_eq!(f.next(), Ok(Some((50_000_000, 400_000, &[0x82, 2][..], true))));
        assert_eq!(f.next(), Ok(Some((50_400_000, 400_000, &[0x86, 2][..], false))));
        assert_eq!(f.next(), Ok(None));
        assert_eq!(f.fps, Some(25.));
        drop(go);
        for (k, t) in [(0, 0), (1, 50_000_000), (1, 50_000_000)] {
            f.go(k);
            assert_eq!(f.next().map(|x| x.map(|x| (x.0, x.3))), Ok(Some((t, true))));
        }
    }

    // a video's bytes asked for two parts on, 16 MB at most, and kept two parts back, 12 MB at most: a jump into them asks
    // for none again, one past them for its own part's; one that failed is asked for again with the next part, alone
    #[cfg(any(windows, target_os = "linux", target_os = "android"))]
    #[test]
    fn a_videos_bytes_are_asked_for_once() {
        let (asked, bad) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicU64::new(99))); // (the megabyte that fails, once)
        let (log, lost) = (asked.clone(), bad.clone());
        let get: Fetch = Arc::new(move |a, z, each| {
            let z = z.min(a + (1 << 20) - 1);
            log.lock().unwrap().push((a, z + 1));
            if a >> 20 == lost.load(Ordering::Relaxed) {
                lost.store(99, Ordering::Relaxed);
                return Err("lost".into());
            }
            each(&vec![(a >> 20) as u8; (z + 1 - a) as usize]);
            Ok(z + 1 - a)
        });
        let tr = Vid { id: 1, w: 1920, h: 1080, scale: 1, shift: 0, nal: 4, setup: Vec::new(), defaults: (0, 0), webm: 0 };
        let feed = |mb: u64| Feed::new(&tr, &Index { head: 0, parts: (0..8).map(|k| (5. * k as f64, k * mb << 20)).collect(), end: 40., bytes: 8 * mb << 20 }, &get);
        // (the megabytes asked for next, once `n` of them have been)
        let next = |n: usize| {
            let t0 = std::time::Instant::now();
            while asked.lock().unwrap().len() < n && t0.elapsed().as_secs_f64() < 3. {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
            std::mem::take(&mut *asked.lock().unwrap()).into_iter().map(|x: (u64, u64)| (x.0 >> 20, x.1 >> 20)).collect::<Vec<_>>()
        };
        // (the megabyte its part's first byte is of, once it's here)
        let first = |f: &mut Feed| loop {
            match f.here.get((f.parts[f.k].0 - f.at) as usize) {
                Some(b) => return *b,
                None => f.more().unwrap(),
            }
        };
        let mut f = feed(1);
        f.go(0);
        assert_eq!((next(3), first(&mut f)), (vec![(0, 1), (1, 2), (2, 3)], 0), "two parts on");
        f.go(2);
        assert_eq!((next(2), first(&mut f)), (vec![(3, 4), (4, 5)], 2), "here already: only what's after it");
        f.go(0);
        assert_eq!((next(0), first(&mut f)), (vec![], 0), "back: here still");
        f.go(5);
        assert_eq!((next(3), first(&mut f)), (vec![(5, 6), (6, 7), (7, 8)], 5), "on again");
        assert_eq!((f.at >> 20, f.here.len() >> 20), (3, 3), "two parts kept before it");
        f.go(1);
        assert_eq!((next(3), first(&mut f)), (vec![(1, 2), (2, 3), (3, 4)], 1), "further back: asked for anew");
        f.go(7);
        assert_eq!((next(1), first(&mut f)), (vec![(7, 8)], 7), "further on");
        bad.store(4, Ordering::Relaxed);
        let mut f = feed(1);
        f.go(2);
        assert_eq!(next(3), [(2, 3), (3, 4), (4, 5)]);
        f.go(3);
        assert_eq!((next(2), first(&mut f)), (vec![(4, 5), (5, 6)], 3), "what came before it failed is kept");
        let mut f = feed(11);
        f.go(2);
        assert_eq!(next(16).last(), Some(&(37, 38)), "16 MB at most");
        (f.at, f.here) = (0, vec![0; 23 << 20]);
        f.trim();
        assert_eq!(f.at >> 20, 11, "12 MB of what's before it at most");
        let mut f = feed(11);
        f.go(0);
        assert_eq!(next(16).last(), Some(&(15, 16)));
        f.done = (1 << 20) + 5;
        f.ask(false);
        assert_eq!(next(1), [(16, 17)], "a megabyte at a time");
    }

    // far behind the song, on a quick line: two megabytes at once as far as it is, and in turn all the same
    #[cfg(any(windows, target_os = "linux", target_os = "android"))]
    #[test]
    fn a_video_far_behind_comes_two_megabytes_at_once() {
        let (log, now) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicU64::new(0)));
        let (asked, under) = (log.clone(), now.clone());
        let get: Fetch = Arc::new(move |a, z, each| {
            asked.lock().unwrap().push((a >> 20, under.fetch_add(1, Ordering::SeqCst)));
            // (every other one there first)
            std::thread::sleep(std::time::Duration::from_millis(if (a >> 20) % 2 == 0 { 60 } else { 20 }));
            each(&vec![(a >> 20) as u8; (z + 1 - a) as usize]);
            under.fetch_sub(1, Ordering::SeqCst);
            Ok(z + 1 - a)
        });
        let tr = Vid { id: 1, w: 3840, h: 2160, scale: 1, shift: 0, nal: 0, setup: Vec::new(), defaults: (0, 0), webm: 1 };
        let mut f = Feed::new(&tr, &Index { head: 0, parts: vec![(0., 0), (5., 12 << 20)], end: 10., bytes: 24 << 20 }, &get);
        QUICK.store(true, Ordering::Relaxed);
        f.want = 2.; // (4.8 MB in, 7.2 with the half more)
        f.go(0);
        while f.here.len() < 12 << 20 {
            f.more().unwrap();
        }
        assert!(f.here.iter().enumerate().all(|(i, &b)| b == (i >> 20) as u8), "in turn");
        let l = log.lock().unwrap().clone();
        assert!(l.iter().take(8).any(|x| x.1 == 1) && l.iter().all(|x| x.1 < 2), "two at once at most, and as far as the song's: {l:?}");
        assert!(l.iter().filter(|x| x.0 > 8).all(|x| x.1 == 0), "one after another from there: {l:?}");
    }

    // so far behind the song that it's at another part's start first: on from there; near enough, caught up with
    #[test]
    fn a_part_gone_on_from_where_its_sooner() {
        // (a megabyte a second of it, each part 5 s; `given` and the speed in megabytes)
        let parts = [(0, 5_000_000, 0.), (5_000_000, 10_000_000, 5.), (10_000_000, 15_000_000, 10.)];
        let at = |k, want, given: f64, speed: f64| sooner(&parts, k, want, (given * 1e6) as u64, Some(speed * 1e6));
        assert_eq!(at(0, 7., 1., 9.), Some(1), "past this part's end: the song's own");
        assert_eq!(at(0, 4., 1., 2.), Some(1), "3 MB behind, a megabyte a second gained: the next part's a second on");
        assert_eq!(at(0, 4., 1., 3.9), Some(1), "there just after the next part's start: from its start, its bytes spared");
        assert_eq!(at(0, 4., 1., 6.), None, "3 MB behind, 5 a second gained: soon there");
        assert_eq!(at(0, 4., 1., 0.5), Some(1), "never caught up with at that speed");
        assert_eq!(sooner(&parts, 0, 4., 0, None), None, "not told yet how quick it is");
        assert_eq!(at(2, 14., 11., 0.5), None, "none after the last");
    }

    // is the one asked for (its number, read from its picture, at its time), after a jump back too
    #[cfg(windows)]
    #[test]
    fn decoded_in_step_from_a_video_windows_made() {
        let path = std::env::temp_dir().join(format!("netherflow-mv-test-{}.mp4", std::process::id()));
        mf::encode_test(&path, 320, 180, 30, 4).unwrap();
        let sh: Sh = Arc::new((Mutex::new(Shared { want: 2., seek: Some(2.), fps: 30., ..Default::default() }), Condvar::new()));
        let job = {
            let (sh, url) = (sh.clone(), path.to_string_lossy().into_owned());
            std::thread::spawn(move || mf::decode(&url, None, &sh))
        };
        let at = |want: f64| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                let mut s = sh.0.lock().unwrap();
                s.want = want;
                assert!(s.err.is_none(), "{:?}", s.err);
                if let Some(p) = take(&mut s.ready, want) {
                    if p.t > want - 1. / 30. {
                        sh.1.notify_all();
                        return p;
                    }
                }
                sh.1.notify_all();
                drop(s);
                assert!(std::time::Instant::now() < until, "no frame for {want}");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let p = at(2.);
        assert_eq!((mark(&p), (p.t * 30.).round() as u32, p.w, p.h), (60, 60, 320, 180), "the frame for 2 s: the 60th");
        assert_eq!(mark(&at(2.51)), 75);
        {
            let mut s = sh.0.lock().unwrap();
            (s.seek, s.want) = (Some(0.5), 0.5);
            s.ready.clear();
        }
        assert_eq!(mark(&at(0.5)), 15, "after a jump back: the 15th");
        let dur = sh.0.lock().unwrap().dur;
        assert!((dur - 4.).abs() < 0.1, "its length: {dur}");
        sh.0.lock().unwrap().stop = true;
        sh.1.notify_all();
        job.join().unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_cut_short_is_one_that_wont_play() {
        // (a download's video cut short — the review's find, 15 Dec —: Windows' own reader opens what's left of it, its
        // length from its header, and has no frame in it: said to be one that won't play, so it's passed over and the
        // video streamed instead — never waited on for ever)
        let path = std::env::temp_dir().join(format!("netherflow-mv-cut-{}.mp4", std::process::id()));
        mf::encode_test(&path, 320, 180, 30, 4).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..4096]).unwrap();
        let sh: Sh = Arc::new((Mutex::new(Shared { want: 2., seek: Some(2.), fps: 30., ..Default::default() }), Condvar::new()));
        let job = {
            let (sh, url) = (sh.clone(), path.to_string_lossy().into_owned());
            std::thread::spawn(move || mf::decode(&url, None, &sh))
        };
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20); // (a busy computer takes over five)
        let err = loop {
            let s = sh.0.lock().unwrap();
            if s.err.is_some() || std::time::Instant::now() > until {
                break (s.err.clone(), s.ended, s.ready.len(), s.log.clone());
            }
            drop(s);
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        sh.0.lock().unwrap().stop = true;
        sh.1.notify_all();
        let _ = job.join();
        let _ = std::fs::remove_file(path);
        assert!(err.0.is_some(), "no word it won't play: ended {} | frames {} | {:?}", err.1, err.2, err.3);
    }

    // the graphics card's decoder gives the processor's frames, bit for bit: the tests' H.264 video, and any others
    // named in NETHERFLOW_MV_CLIPS (";" between them)
    #[cfg(windows)]
    #[test]
    fn the_cards_frames_are_the_processors() {
        if mf::Card::new(None).is_err() {
            return;
        }
        let path = std::env::temp_dir().join(format!("netherflow-mv-card-{}.mp4", std::process::id()));
        mf::encode_test(&path, 1280, 720, 30, 4).unwrap();
        let more = std::env::var("NETHERFLOW_MV_CLIPS").unwrap_or_default();
        for p in std::iter::once(path.to_string_lossy().as_ref()).chain(more.split(';').filter(|p| !p.is_empty())) {
            let n = mf::same_both_ways(p, None, |_, _| {});
            // (and left on the card, as the screen takes them: the same planes, and the same picture drawn)
            drawn_the_same(p);
            println!("card = processor | {n} frames | {p}");
        }
        let _ = std::fs::remove_file(path);
    }

    // every frame of `path` drawn by the video's own shader, once from the processor's planes and once from the card's
    // own texture: every byte of the picture the same, at the video's own size and zoomed and drifting on a smaller one
    #[cfg(windows)]
    fn drawn_the_same(path: &str) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let limits = wgpu::Limits { max_texture_dimension_2d: 8192, ..Default::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: wgpu::Features::TEXTURE_FORMAT_NV12, required_limits: limits, ..Default::default() })).unwrap();
        let screen = mf::luid(&device);
        assert!(screen.is_some(), "no card to leave frames on");
        let m = Made::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let (mut sets, mut drawn) = ([None::<Planes>, None], 0u32);
        let n = mf::same_both_ways(path, screen, |x, y| {
            let small = [(x.w * 2 / 3) as f32, (x.h * 2 / 3) as f32];
            for (size, z, off) in [([x.w as f32, x.h as f32], 1., [0., 0.]), (small, 1.0731, [0.0113, 0.0087])] {
                let shot: Vec<Vec<u8>> = [x, y]
                    .into_iter()
                    .enumerate()
                    .map(|(k, p)| {
                        if sets[k].as_ref().is_none_or(|s| s.n != p.n) {
                            Planes::put(&mut sets[k], &device, &queue, p);
                        }
                        let s = sets[k].as_ref().unwrap();
                        assert_eq!(s.tex.is_none(), k == 1, "the card's frame wasn't opened by the screen's device");
                        let u = Uni { s: size, vs: [p.w as f32, p.h as f32], off, z, fade: 1., m601: p.m601 as u8 as f32, ..Uni::default() };
                        shoot(&device, &queue, &m, s, u)
                    })
                    .collect();
                let differ = shot[0].iter().zip(&shot[1]).filter(|p| p.0 != p.1).count();
                assert!(differ == 0 && shot[0].iter().any(|b| *b > 0), "{path}: frame {drawn}: {differ} bytes of the picture differ");
            }
            drawn += 1;
        });
        assert!(n > 0, "{path}: the card can't decode it");
        println!("card's texture = processor's planes, drawn | {n} frames | {path}");
    }

    #[cfg(windows)]
    fn shoot(device: &wgpu::Device, queue: &wgpu::Queue, m: &Made, s: &Planes, u: Uni) -> Vec<u8> {
        let (w, h) = (u.s[0] as u32, u.s[1] as u32);
        let e = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &m.lay,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: m.ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&m.smp) }, e(2, &s.yv), e(3, &s.cv), e(4, &s.yv), e(5, &s.cv)],
        });
        queue.write_buffer(&m.ub, 0, bytemuck::bytes_of(&u));
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let to = device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
        let row = (w * 4).next_multiple_of(256);
        let out = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let view = to.create_view(&Default::default());
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            rp.set_pipeline(&m.pipe);
            rp.set_bind_group(0, &group, &[]);
            rp.draw(0..3, 0..1);
        }
        enc.copy_texture_to_buffer(to.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &out, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } }, size);
        queue.submit([enc.finish()]);
        out.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let got = out.slice(..).get_mapped_range().unwrap().to_vec();
        got
    }

    // after a jump the frame given is its time's own, on the card as on the processor: the tests' H.264 video, and any
    // other marked ones (30 frames a second) named in NETHERFLOW_MV_MARKED (";" between them)
    #[cfg(windows)]
    #[test]
    fn jumps_give_each_time_its_own_frame() {
        let path = std::env::temp_dir().join(format!("netherflow-mv-jumps-{}.m4v", std::process::id()));
        mf::encode_test(&path, 1280, 720, 30, 20).unwrap();
        let more = std::env::var("NETHERFLOW_MV_MARKED").unwrap_or_default();
        for p in std::iter::once(path.to_string_lossy().as_ref()).chain(more.split(';').filter(|p| !p.is_empty())) {
            for on_card in [false, true] {
                if on_card && mf::Card::new(None).is_err() {
                    continue;
                }
                let (n, bad) = mf::marked_after_jumps(p, 30., 20., on_card, 60);
                println!("jumps | card {on_card} | {n} frames | wrong {bad:?} | {p}");
                assert!(n > 300 && bad.is_empty(), "{p}: card {on_card}: (number, its time's, jumped to) {bad:?}");
            }
        }
        let _ = std::fs::remove_file(path);
    }

    // a fragmented MP4 (ffmpeg's, one fragment each two seconds) with its index made anew: `groups` fragments to a
    // part (the last group taken again till the end); `own`: each part's times counted from its own start
    #[cfg(windows)]
    fn regrouped(src: &[u8], groups: &[usize], own: bool) -> Vec<u8> {
        let n32 = |b: &[u8], at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        let find = |b: &[u8], name: &[u8]| b.windows(4).position(|w| w == name).unwrap() - 4;
        let (mut at, mut head, mut frags) = (0, Vec::new(), Vec::<Vec<u8>>::new());
        while at + 8 <= src.len() {
            let n = n32(src, at);
            match &src[at + 4..at + 8] {
                b"ftyp" | b"moov" => head.extend_from_slice(&src[at..at + n]),
                b"moof" => frags.push(src[at..at + n].to_vec()),
                b"mdat" => frags.last_mut().unwrap().extend_from_slice(&src[at..at + n]),
                _ => {}
            }
            at += n;
        }
        let scale = track(src).unwrap().scale;
        // (where each fragment's tfdt has its time: version 1, eight bytes)
        let tfdt = |f: &[u8]| {
            let k = find(f, b"tfdt") + 12;
            assert_eq!(f[k - 4], 1);
            (k, u64::from_be_bytes(f[k..k + 8].try_into().unwrap()))
        };
        let times: Vec<u64> = frags.iter().map(|f| tfdt(f).1).collect();
        let end = (index(src).unwrap().end * scale as f64).round() as u64;
        let (mut body, mut refs, mut k, mut g) = (Vec::new(), Vec::new(), 0, 0);
        while k < frags.len() {
            let z = (k + groups[g.min(groups.len() - 1)]).min(frags.len());
            let from = body.len();
            for f in &mut frags[k..z] {
                if own {
                    let (p, t) = tfdt(f);
                    f[p..p + 8].copy_from_slice(&(t - times[k]).to_be_bytes());
                }
                body.extend_from_slice(f);
            }
            let dur = times.get(z).copied().unwrap_or(end) - times[k];
            refs.extend([(body.len() - from) as u32, dur as u32, 0x9000_0000].map(u32::to_be_bytes).concat());
            (k, g) = (z, g + 1);
        }
        let mut x = [0, 1, scale, 0, 0].map(u32::to_be_bytes).concat();
        x.extend([0, 0]);
        x.extend((g as u16).to_be_bytes());
        x.extend(refs);
        head.extend(((x.len() + 8) as u32).to_be_bytes());
        head.extend(b"sidx");
        head.extend(x);
        head.extend(body);
        head
    }

    // YouTube's kind, its parts indexed (and the same frames whole): deep jumps forward and back give every frame, each
    // with its time's own number — parts carrying the video's times or counted from their own start, shorter and longer
    // than their start's time, on the card as on the processor. Where ffmpeg is on this computer
    #[cfg(windows)]
    #[test]
    fn indexed_parts_give_each_time_its_own_frame() {
        let dir = std::env::temp_dir();
        let [plain, frag, made] = ["plain.m4v", "frag.mp4", "made.mp4"].map(|n| dir.join(format!("netherflow-mv-parts-{}-{n}", std::process::id())));
        mf::encode_test(&plain, 640, 360, 30, 20).unwrap();
        let ran = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(&plain).args(["-c", "copy", "-f", "mp4", "-movflags", "+dash+global_sidx", "-frag_duration", "2000000"]).arg(&frag).status();
        if !ran.is_ok_and(|s| s.success()) {
            println!("no ffmpeg: not run");
            let _ = std::fs::remove_file(&plain);
            return;
        }
        let src = std::fs::read(&frag).unwrap();
        let mut wrong = Vec::new();
        // (the same clip whole)
        for on_card in [false, true] {
            if !on_card || mf::Card::new(None).is_ok() {
                let (n, bad) = mf::marked_after_jumps(plain.to_str().unwrap(), 30., 20., on_card, 60);
                println!("whole | card {on_card} | {n} frames | wrong {bad:?}");
                if n <= 300 || !bad.is_empty() {
                    wrong.push((&[][..], false, on_card, n, bad));
                }
            }
        }
        // (parts of 2 s; then one at 2 s that's 10 s long, and more longer than their start)
        for groups in [&[1][..], &[1, 5, 1, 3][..]] {
            for own in [false, true] {
                std::fs::write(&made, regrouped(&src, groups, own)).unwrap();
                for on_card in [false, true] {
                    if on_card && mf::Card::new(None).is_err() {
                        continue;
                    }
                    let (n, bad) = mf::marked_after_jumps(made.to_str().unwrap(), 30., 20., on_card, 60);
                    println!("parts {groups:?} | own times {own} | card {on_card} | {n} frames | wrong {bad:?}");
                    if n <= 300 || !bad.is_empty() {
                        wrong.push((groups, own, on_card, n, bad));
                    }
                }
            }
        }
        for p in [plain, frag, made] {
            let _ = std::fs::remove_file(p);
        }
        assert!(wrong.is_empty(), "(parts, own times, card, frames, (number, its time's, jumped to)): {wrong:?}");
    }

    // Linux: the AV1 one (tests/make_av1_mv.py's, at NETHERFLOW_MV_AV1) decoded by rav1d — the frame asked for, at its
    // size and time, a picture in it, after a jump back too; its length from its index
    #[cfg(target_os = "linux")]
    #[test]
    fn decoded_in_step_from_an_av1_video() {
        let path = std::env::var("NETHERFLOW_MV_AV1").expect("NETHERFLOW_MV_AV1: make one with tests/make_av1_mv.py");
        let sh: Sh = Arc::new((Mutex::new(Shared { want: 2., seek: Some(2.), fps: 24., ..Default::default() }), Condvar::new()));
        let job = {
            let sh = sh.clone();
            std::thread::spawn(move || mf::decode(&path, None, &sh))
        };
        let at = |want: f64| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
            loop {
                let mut s = sh.0.lock().unwrap();
                s.want = want;
                assert!(s.err.is_none(), "{:?}", s.err);
                if let Some(p) = take(&mut s.ready, want) {
                    if p.t > want - 1. / 24. {
                        sh.1.notify_all();
                        return p;
                    }
                }
                sh.1.notify_all();
                drop(s);
                assert!(std::time::Instant::now() < until, "no frame for {want}");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let p = at(2.);
        assert_eq!((p.w, p.h, p.y.len(), p.uv.len()), (1920, 1080, 1920 * 1080, 1920 * 540));
        assert!((p.t - 2.).abs() < 1. / 24. + 1e-6, "the frame for 2 s: {}", p.t);
        let (lo, hi) = (p.y.iter().min().unwrap(), p.y.iter().max().unwrap());
        assert!(hi - lo > 64, "a picture in it: {lo}..{hi}");
        assert!((at(3.).t - 3.).abs() < 1. / 24. + 1e-6);
        {
            let mut s = sh.0.lock().unwrap();
            (s.seek, s.want) = (Some(0.5), 0.5);
            s.ready.clear();
        }
        assert!((at(0.5).t - 0.5).abs() < 1. / 24. + 1e-6, "after a jump back");
        let (dur, log) = { let s = sh.0.lock().unwrap(); (s.dur, s.log.clone()) };
        assert!((dur - 44.).abs() < 0.1, "its length: {dur}");
        println!("{}", log.join("\n"));
        sh.0.lock().unwrap().stop = true;
        sh.1.notify_all();
        let _ = job.join();
    }
}
