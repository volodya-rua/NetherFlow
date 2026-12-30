// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Autoplay and a song's radio (index.html: autoFill, autoRank, autoQueue, autoSkipped, startRadio). When the list runs
// out, songs like the one playing carry on, as on YouTube Music: its radio for the song — YouTube Music's own "more like
// this", from what listeners play together (genre, mood, era, language) — then ranked here, for this listening:
//  · in the radios of the songs before it too, and above all of the song the listener chose (the last one that wasn't
//    Autoplay's): the feel they started, held to — not drifting off one song at a time
//  · in that song's language, from near its year
//  · not heard lately; no artist of the last few songs (the latest the most), nor the same album again
//  · songs they love that fit — liked ones, in the radios or by artists in them — one now and then, never two in a row
//  · what they do: an artist skipped early moves down, one liked or played through moves up (kept on this device). A
//    pick skipped early (Next) or taken out of the queue: not that song again, and less of its artist, in what's still to
//    be picked for the rest of this listening
//  · no remix, live take or sped-up edit after an original
// The seven it picked stay as they stand (30 Dec): one pressed plays now and the others still come, each song played moves
// them up by one and one more is picked at their end — from the chosen song's radio while that has some, then from the
// radio of the song playing. The first of them is in the queue, the rest wait (State.more). A song's radio (⋯ › Start
// radio): that song, then songs like it without end, whether Autoplay's on or not — till another list is played.
// Smooth mix (index.html: mixTick, mixPrepare, mixBegin, mixStep, mixAbort): 25 s before a found song's end, the next
// one's stream is found and put in the engine's other player, silent. With FADE seconds left — or at once if the song's
// gone quiet, or on a beat just before — the next starts and the two cross over, played by the engine itself frame by
// frame (sound/src/lib.rs: Mix): the next begun on the very frame the plan has, the outgoing's bass held till a beat near
// the middle and the incoming's let in there, the rest crossed equal power (together as loud as one), the outgoing's top
// let go as it leaves; as the song going out ends (its timeline full: mix_shown), the other player becomes the app's own and the app moves on to the next song. A pause, a seek, another song
// or the queue changing: the mix is dropped. The album's next track is readied the same way, Smooth mix or not, and
// starts the moment this one ends, with no fade. Readied and not begun, it starts at once if the song ends or Next is
// pressed.
// Repeat a part (the song playing's ⋯ › Repeat a part; index.html: abOpen, abTick, abPaint): the bit of a song you love,
// over and over — where it starts and ends set as it plays (Start, End: the moment they're pressed), shown on the
// timeline; till it's stopped or another song starts.
// A song that can't be had (main.rs's song_failed): waited for and tried again by itself, or passed over (then_of) — the
// music never ends at it while something else can play (28 Dec).
use crate::library::{track_from, track_json};
use crate::model::{Repeat, Track};
use crate::ui::{fade, lbl, mmss, Th};
use crate::{icons, net, search, uploads, App};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const KEY: &str = "netherflow.autoplay"; // ("Off", or nothing: on)
const MEM: &str = "netherflow.autoplay.mem";
const MIX: &str = "netherflow.mix"; // ("Off", or nothing: on)
const FADE: f64 = 8.;
const AHEAD: f64 = 45.; // (the next readied this long before a song's end: found, opened and both scans in before the mix)
const WAITING: usize = 7; // (Autoplay's songs to come, at the most)
const SOON: f64 = 20.; // (…in YouTube's rest after a refusal: asked for as late as this, once — quiet)

// (the page's own drawing for it, as the panels' icons are drawn: stroke 1.7)
static RADIO: icons::Icon = icons::Icon {
    w: 24.,
    h: 24.,
    sw: 1.7,
    round: true,
    parts: &[icons::P::SC(12., 12., 1.8), icons::P::S("M8.6 15.4a4.8 4.8 0 0 1 0-6.8M15.4 8.6a4.8 4.8 0 0 1 0 6.8M5.8 18.2a8.8 8.8 0 0 1 0-12.4M18.2 5.8a8.8 8.8 0 0 1 0 12.4")],
};
static LOOP: icons::Icon = icons::Icon {
    w: 24.,
    h: 24.,
    sw: 1.7,
    round: true,
    parts: &[icons::P::S("M4.5 12.5V11a3.5 3.5 0 0 1 3.5-3.5h11M19.5 11.5V13a3.5 3.5 0 0 1-3.5 3.5H5"), icons::P::S("M16 4.5l3 3-3 3M8 13.5l-3 3 3 3")],
};

/// What a press of this part's does: Act::Radio(..) in a screen's `acts`, done in radio_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// Autoplay's switch (the queue's "Turn on" / "Turn off").
    Auto(bool),
    /// A song's radio: it, then songs like it.
    Start(Track),
    /// One of Autoplay's songs waiting (the queue shows them), pressed: it plays now, the others still come.
    Spare(usize),
    /// A pick of Autoplay's taken out — of the queue (its place there), or of those waiting: another's picked at the end.
    Drop(usize),
    DropSpare(usize),
    /// Repeat a part, on the song playing (its Start and End still to set) — or stopped.
    Part(bool),
    /// Its bar's Start and End: where the song is now (End: the part then plays over and over).
    PartStart,
    PartEnd,
    /// Paused while nothing plays yet (a media key, a headset, a call, the sleep timer's end): the song waited for stays
    /// paused, it doesn't start by itself any more — Play tries it once more.
    Stay,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Radio(..))` (then `ctx.request_repaint()`), taken in radio_msg.
pub enum Msg {
    /// A lookup's answer. n: which lookup; of: the song it's for; seed: that one's own upload ("": none known); seeds: the radios to rank
    /// from, the song's own first; origin: the chosen song's; got: the radios that came (whose, its songs, the year
    /// of the song itself); spare: the artist's own songs, where the song's radio said nothing; why: YouTube couldn't be
    /// asked for some of it (uploads::REFUSED, or no_answer's — "": it was).
    Fill { n: u64, of: String, seed: String, seeds: Vec<String>, origin: String, got: Vec<(String, Vec<Cand>, u32)>, spare: Vec<Cand>, why: String },
    /// Smooth mix: the next song's stream, found (n: which readying asked).
    Mixed { n: u64, r: Result<uploads::Ready, String> },
}

/// A radio's song: its upload, and what YouTube Music says of it. kind: ATV (the label's album recording), OMV (its
/// music video), UGC (anyone's upload). lib: one of the listener's own instead; fav: one they love.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Cand {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: u32,
    pub dur: f64,
    pub art: String,
    pub kind: String,
    pub lib: Option<Track>,
    pub fav: bool,
}

impl Cand {
    /// As a song of the app's: the upload is the song — or the listener's own, as their library has it.
    pub fn track(&self) -> Track {
        self.lib.clone().unwrap_or_else(|| search::ytm_track(&search::Yt { id: self.id.clone(), title: self.title.clone(), artist: self.artist.clone(), album: self.album.clone(), dur: self.dur, art: self.art.clone(), ..Default::default() }))
    }
}

/// What's kept between runs (as the page keeps it): the songs heard, the latest first (200 at most), and each artist's
/// standing — up for a like or a pick played through, down for a pick skipped early.
#[derive(Default)]
pub struct Mem {
    pub heard: Vec<String>,
    pub taste: HashMap<String, f64>,
}

/// A song Autoplay picked. own: its own radio's seed, once that's asked for (what it's turned down with, if it's
/// skipped); fav: one of the listener's own.
#[derive(Clone, Default)]
struct Pick {
    own: String,
    fav: bool,
}

/// What it remembers while the app runs: App.radio.
#[derive(Default)]
pub struct State {
    on: bool,
    /// A song's radio is on: that song's id (the queue is it, and Autoplay's picks after it).
    station: Option<String>,
    starting: bool,
    mem: Mem,
    /// The radios that came, by the upload they're of.
    got: HashMap<String, Vec<Cand>>,
    /// The radios ranked from (the last song's asked for first); the song the listener chose, and its radio's seed. back:
    /// that radio is asked for again, before any other's (after a restart).
    seeds: Vec<String>,
    past: Vec<String>, // (the list before's: what a song goes on from that YouTube knows nothing like, nor its artist)
    origin: Option<Track>,
    origin_seed: String,
    back: bool,
    /// Songs not to pick again, artists to pick less: for this listening.
    nope: HashSet<String>,
    cold: HashMap<String, f64>,
    /// Autoplay's own in the queue (by their ids), and those waiting to join it, in their order.
    items: HashMap<String, Pick>,
    more: Vec<(Track, Pick)>,
    /// A song's year, by its id: its radio says it (the catalogue's songs here don't carry one).
    years: HashMap<String, u32>,
    /// The queue's songs when it was last looked at (a song that wasn't there is another list's), and which list it was.
    known: HashSet<String>,
    list: u64,
    /// The song playing as this part last saw it start; where it was at the last frame, and how long it is.
    now: Option<Track>,
    at: (f64, f64),
    /// Its next song is still to look for — once its own upload is known (waits: that comes with its stream).
    want: bool,
    waits: bool,
    /// The lookup in flight (which), and how many there have been.
    pending: Option<u64>,
    n: u64,
    /// Its next is wanted, and not found yet: Next was pressed as this one plays on (true), or this one is over (false). It
    /// starts as soon as it's found, if this one's still as it was.
    pub go: Option<bool>,
    /// Paused in that wait, this one over: Play goes on with it.
    held: bool,
    /// Since when nothing sounds and a song starts by itself, by the calendar's clock (radio_tick) — through its tries too,
    /// till one's really heard (main.rs, cast.rs) or something's pressed.
    pub since: Option<std::time::SystemTime>,
    /// Its next that YouTube couldn't be asked for (it limits this connection, or no answer): when it's looked for again —
    /// or once the connection's back (its comings back counted then: not after a refusal, cuts) —, how often it was since this
    /// one ended, and the status line before it said so.
    look: Option<(f64, Option<u32>)>,
    looks: usize,
    was: Option<String>,
    said: String,
    /// Smooth mix: on (Settings), and the mix readied or under way.
    smooth: bool,
    mix: Mix,
    /// The song to come that gave no sound as it was readied: not again while this one plays.
    dud: String,
    /// Repeat a part: the song it's on, where the part starts and ends (each, once set).
    ab: Option<(String, Option<f64>, Option<f64>)>,
    /// A song that can't be had: when (the app's clock) it's tried again by itself, which, from where — or, no place told,
    /// when it's passed over; the tries so far.
    again: Option<(f64, String, Option<f64>)>,
    tries: usize,
    tried: f64, // (when it first couldn't be had, by the app's clock)
    drops: u32, // (an episode's or a station's waits in a row: Own)
    pub told: u32, // (its host's own word on the next one, seconds: main.rs)
    backs: Option<u32>, // (the connection's comings back counted then: back since, it's tried at once — not after a refusal, cuts)
    /// That try being begun, by itself: nobody's press (a station's address is the one it had: stations.rs).
    pub alone: bool,
    asked: u32, // (YouTube's answers as this try of it began: net.rs)
    pub from: f64, // (where the last wait was from)
    passed: bool, // (the last song that couldn't be had was passed over)
    /// A song waiting for the internet (main.rs: offline_wait): the connection's comings back counted then, which,
    /// from where.
    wait: Option<(u32, String, f64)>,
}

/// What's done about a song that can't be had just now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    /// Tried again by itself, in so many seconds.
    Again(u32),
    /// On to the next one, in so many (0: at once).
    On(u32),
    /// Left to a press.
    Stop,
}

/// What that hangs on: `row`, the songs in a row that couldn't be had, this one too; `n`, how often this one was tried
/// again; `next`, a song follows it in the list; `more`, Autoplay finds one after it; `answered`, YouTube answered
/// something at this very try; `own`, an episode's or a station's.
#[derive(Default)]
struct Failed {
    row: u32,
    n: usize,
    next: bool,
    more: bool,
    answered: bool,
    own: Option<Own>,
}

/// An episode's or a station's own host: whether it's to be tried within the minute (it gave some sound this time, or the line
/// here reaches nobody), how long it has been tried (seconds), the waits so far (sound or none between), and what it said to wait
/// itself (seconds).
#[derive(Clone, Copy, Default)]
struct Own {
    near: bool,
    secs: f64,
    waits: u32,
    told: u32,
}

/// So many songs in a row that couldn't be had, nothing heard to its end between them: it isn't the songs. None is gone on
/// to after it: this one's tried a few times more, then left to a press (Legal, 28 Dec: a list and Autoplay have no end, and
/// a phone left alone would ask YouTube all night).
pub const ROW: u32 = 10;

// YouTube limiting this connection: any other song would go the same way, so this one's kept — tried again after 10 s, 20 s
// and 40 s, then each minute for an hour, then it's left to a press.
// No answer, a line that broke off: soon, then each minute for an hour too (a phone's kept awake for it), none skipped — but
// YouTube answering all the while, four tries over, it's this song's own stream or one of the searches: on to the next.
// An episode's or a station's own host, a small one maybe, giving no answer or breaking off: each wait twice the one before it,
// a minute at most in the first ten (it's back most often by then, and heard again soon), then eight, by its tries since its
// last sound (where it does give some, or nobody's reached at all: by the breaks so far, a minute at most), for an hour from its
// last sound
// (Legal, 28 Dec: it was asked 130 times) — or as long as it says itself: looked at each eight minutes (a phone's service lives
// ten through a wait), asked by the door only once that's over (stream.rs: through).
// Anything else is the song's own: on to the next at once. A third in a row, and it may not be the songs: this one once more
// after a while, longer with each song after it, then on all the same — a list never ends at three of them (28 Dec: it
// did, whatever came after). Not on YouTube at all: not asked again; five of those in a row at once, then slower (each
// takes a handful of searches: many of them, and YouTube limits this connection). None to go on to: 10 s, 20 s, 40 s, a
// minute, a minute
fn then_of(why: &str, f: &Failed) -> Then {
    let others = (f.next || f.more) && f.row < ROW;
    if why == uploads::REFUSED {
        return if f.n < 63 { Then::Again(*[10, 20, 40].get(f.n).unwrap_or(&60)) } else { Then::Stop };
    }
    if uploads::no_answer(why) {
        return match f.own {
            _ if others && f.answered && f.n >= 3 => Then::On(0),
            Some(o) if o.secs < 3600. => {
                let secs = if o.near { (3u32 << o.waits.min(8)).min(60) } else { (3u32 << f.n.min(8)).min(if o.secs < 600. { 60 } else { 480 }) };
                Then::Again(secs.max(o.told.min(480)))
            }
            None if f.n < 65 => Then::Again(*[3, 5, 10, 20, 40].get(f.n).unwrap_or(&60)),
            _ => Then::Stop,
        };
    }
    let wait = |from: u32| [10, 20, 40, 60][(f.row.max(from) - from).min(3) as usize];
    if why == uploads::NONE {
        return if !others { Then::Stop } else if f.next && f.row > 5 { Then::On(wait(6)) } else { Then::On(0) };
    }
    if others {
        return if f.n > 0 || f.next && f.row < 3 { Then::On(0) } else { Then::Again(wait(3)) };
    }
    [10, 20, 40, 60, 60].get(f.n).map_or(Then::Stop, |s| Then::Again(*s))
}

// the connection's comings back so far, for a wait one of them ends (back) — none for one after YouTube's refusal: another
// network is no way round it, that wait runs out (but where the internet itself has gone since: said to be waited for)
fn cuts(why: &str) -> Option<u32> {
    (why != uploads::REFUSED || net::offline()).then(net::backs)
}
fn back(then: Option<u32>) -> bool {
    then.is_some_and(|n| n != net::backs())
}

impl State {
    /// No song starts by itself any more; the one that waited, where it would have from.
    pub fn let_go(&mut self) -> Option<f64> {
        (self.go, self.look, self.held, self.told) = (None, None, false, 0);
        let (a, w) = (self.again.take(), self.wait.take());
        a.map(|a| a.2.unwrap_or(0.)).or(w.map(|w| w.2))
    }
}

/// The song to come, readied in the engine's other player and faded in. of: the song it comes after (its id; none:
/// nothing readied); n: which readying; ready: its stream, put in the other player (ready to begin once the engine knows
/// its length); fade: FADE, or 0 for the album's next track. Under way: since when (the app's clock), whether the song
/// coming in is the app's own yet, how long the music's been near silent, and the song's place at the last frame (a
/// seek is told by a jump).
#[derive(Default)]
struct Mix {
    of: String,
    next: Option<Track>,
    n: u64,
    ready: Option<uploads::Ready>,
    fade: f64,
    on: bool,
    t0: f64,
    end: f64, // (the song going out's time where the mix ends: its timeline full there — mix_shown)
    tl: (f64, f64, f64), // (its timeline as shown through the mix: the last fraction, the biggest step on, the biggest back — the hand-over's note, for the tests)
    swapped: bool,
    quiet: f64,
    last: Option<(f64, f64)>,
    levels: (f64, f64), // (the song going out's level and the one coming in's — Loudness, Levelled: each its own, eq.rs)
    scans: [Option<Value>; 2], // (what the engine heard of the song going out's last part and the one coming in's first: scan.rs)
    plan: Option<Plan>,
}

/// A mix worked out from the two scans: when (the song going out's time) the one coming in begins, how long they cross,
/// where in it it begins (past its silent start), whether the one going out is already fading by itself (kept at full
/// until its own fade is nearly done), and the incoming's loudness against the outgoing's (1 by the mix's end).
#[derive(Clone, Debug)]
struct Plan {
    target: f64,
    len: f64,
    lead: f64,
    keep: bool,
    c0: f64,
    beat: bool,
    // (where in the mix the bass swaps, 0 … 1, and over how much of it: a beat — or half a second)
    xs: f64,
    w: f64,
}

/// The mix from what the scans heard: it ends where the song going out really ends (its sound, not the silence after
/// it); one that fades by itself is crossed over its own fade, one that stops short over 5 s, any other over FADE; the
/// song coming in begins past its silent start, and on a beat of the one going out where their tempos are within 2 %.
fn mix_plan(o: &Value, i: &Value, now: f64, d: f64) -> Option<Plan> {
    let f = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.);
    if o["silent"] == true || i["silent"] == true || f(o, "rms") <= 0. || f(i, "rms") <= 0. {
        return None;
    }
    let end = f(o, "end").min(d);
    if end - now < 4. {
        return None; // (nothing left to cross over: the usual way)
    }
    let fade = (end - f(o, "fade")).max(0.);
    let (len0, keep) = if fade >= 2.5 { ((fade + 1.).clamp(4., 10.), true) } else if f(o, "last") > 0.4 * f(o, "rms") { (5., false) } else { (FADE, false) };
    let s0 = (f(i, "lead") - 0.04).clamp(0., 10.);
    let mut target = (end - len0).max(now + 0.5);
    let (mut po, mut pi, mut beat, bo) = (f(o, "per"), f(i, "per"), false, f(o, "beat"));
    if po > 0. && pi > 0. && f(o, "conf") > 0.25 && f(i, "conf") > 0.25 {
        // (a tempo twice the other's: every other beat of the quicker)
        let r = po / pi;
        if (1.9..2.1).contains(&r) {
            pi *= 2.;
        } else if (0.48..0.53).contains(&r) {
            po *= 2.;
        }
        if (po / pi - 1.).abs() < 0.02 {
            // (the incoming's beat nearest the mix's middle lands on one of the outgoing's: the two beats a hair apart
            // at the start and at the end, never more than a hair across the mix)
            let bi = f(i, "beat");
            let off = bi + ((s0 + len0 / 2. - bi) / pi).round().max(0.) * pi - s0;
            let t = bo + ((target + off - bo) / po).round() * po - off;
            if t >= now + 0.5 && (3.5..=12.5).contains(&(end - t)) {
                (target, beat) = (t, true);
            }
        }
    }
    let len = (end - target).clamp(3., 12.);
    // (the bass swapped on the outgoing's beat nearest the mix's middle, over a beat; with no beat, at its middle)
    let (xs, w) = if beat { (((bo + ((target + len / 2. - bo) / po).round() * po - target) / len).clamp(0.3, 0.7), (po / len).clamp(0.03, 0.2)) } else { (0.5, (0.5 / len).clamp(0.03, 0.2)) };
    Some(Plan { target, len, lead: s0, keep, c0: (f(o, "rms") / f(i, "rms")).clamp(0.75, 1.2), beat, xs, w })
}

// A song about to end: SOON of it left at most — not one whose part goes round (Repeat a part), nor of a length not known.
fn ending(t: f64, d: f64, repeats: bool) -> bool {
    !repeats && d > 0. && d - t < SOON
}

// The cross with no plan (a scan not in, or the next come late): over what's left of the song going out, FADE at most —
// never a cut, however late.
fn cross_len(left: f64) -> f64 {
    FADE.min(left - 0.1).max(0.5)
}

// The song going out's place as shown in a mix of len seconds ending at its time end: what's left after end taken up
// across the mix, so it shows d as the mix ends. (`app`: where the app's own time says it is — its sound late, it's
// shown on by that, so it's full as the mix's time is up)
fn shown(t: f64, app: f64, d: f64, end: f64, len: f64) -> f64 {
    let t = t.max(app);
    let x = ((t - (end - len)) / len).clamp(0., 1.);
    (t + (d - end).max(0.) * x).min(d)
}

// ---------- reading the names, as the page reads them ----------

// an artist's own name in a credit: the first one named
fn art_key(artist: &str) -> String {
    search::flat(&search::first_artist(artist))
}

// everyone credited: the artists, and anyone featured in the title ("… (feat. X)")
fn arts_of(title: &str, artist: &str) -> Vec<String> {
    let low = title.to_lowercase();
    let mut feat: Vec<String> = Vec::new();
    'find: for (i, _) in low.match_indices(['(', '[']) {
        for p in ["feat. ", "feat ", "ft. ", "ft "] {
            if let Some(r) = low[i + 1..].strip_prefix(p) {
                let names = &r[..r.find([')', ']']).unwrap_or(r.len())];
                if !names.is_empty() {
                    feat = names.replace(" and ", ",").split([',', '&']).map(str::to_string).collect();
                    break 'find;
                }
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    for x in search::artists_of(artist, true).into_iter().chain(feat) {
        let w = search::flat(&x);
        if !w.is_empty() && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

// (Marathi and Urdu sung are close kin of Hindi: not told apart — as uploads.rs has it)
fn same_lang(a: &str, b: &str) -> bool {
    fn n(x: &str) -> &str {
        if matches!(x, "mr" | "ur") { "hi" } else { x }
    }
    n(a) == n(b)
}

// "1.2M views", "12,345 plays": a music video's count, where an album's name would be
fn is_count(s: &str) -> bool {
    let low = s.to_lowercase();
    let Some(n) = ["views", "view", "plays", "play"].iter().find_map(|w| low.strip_suffix(w)) else { return false };
    let t = n.trim_end();
    if t.len() == n.len() {
        return false; // (a gap before the word)
    }
    let t = t.strip_suffix(['k', 'm', 'b']).unwrap_or(t).trim_end();
    !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

// a video upload's title — "Song Full Video | Film | Cast", "Lyrical Video Song": a mess, its sound a video's mix
fn video_said(title: &str) -> bool {
    let t = title.to_lowercase();
    let c: Vec<char> = t.chars().collect();
    c.windows(3).any(|w| w[1] == '|' && w[0].is_whitespace() && w[2].is_whitespace()) || ["lyrical", "video song", "full video", "official video", "official music video", "lyric video"].iter().any(|w| t.contains(w))
}

// a number from 0 to 1, by chance (the seeds std gives its own hash maps: no crate for it)
fn chance() -> f64 {
    use std::hash::{BuildHasher, Hasher};
    (std::collections::hash_map::RandomState::new().build_hasher().finish() % 10_000) as f64 / 10_000.
}

// one of the best few, at random (the same song needn't always lead to the same next one): which of n, for a chance r
fn pick_at(n: usize, r: f64) -> usize {
    (if r < 0.6 { 0 } else if r < 0.85 { 1 } else { 2 }).min(n.saturating_sub(1))
}

// ---------- YouTube Music's radio for a song ----------

/// YouTube Music's radio for a song (its "next" for it: what it would play after — songs alike in genre, mood, era and
/// language, by what listeners play together): each the label's own upload where there is one. With it: the year of
/// the song itself (it comes first there, and is left out here).
// ponytail: YouTube Music's own web API; if it reshapes its answer, read_radio below is the one spot to fix.
pub fn radio(id: &str) -> Result<(Vec<Cand>, u32), String> {
    let j = search::ytm_post("next", json!({ "context": search::web_music(), "videoId": id, "playlistId": format!("RDAMVM{id}"), "isAudioOnly": true }))?;
    Ok(read_radio(&j, id))
}

/// A song by its upload's id (a YouTube link pasted — bridge.rs): its name, artist, album, length, cover and kind, as
/// the first song of its radio has them (the page's ytmSong). None: YouTube Music doesn't know it.
pub fn song(id: &str) -> Result<Option<Cand>, String> {
    let j = search::ytm_post("next", json!({ "context": search::web_music(), "videoId": id, "playlistId": format!("RDAMVM{id}"), "isAudioOnly": true }))?;
    Ok(read_radio(&j, "").0.into_iter().find(|c| c.id == id))
}

pub(crate) fn read_radio(j: &Value, id: &str) -> (Vec<Cand>, u32) {
    let (mut out, mut seen, mut year) = (Vec::new(), HashSet::new(), 0);
    search::walk(j, &mut |o| {
        let Some(v) = o.get("playlistPanelVideoRenderer") else { return true };
        let Some(vid) = v["videoId"].as_str() else { return true };
        let line = search::runs(&v["longBylineText"]);
        let by: Vec<&str> = line.split(" • ").collect();
        let len = v["lengthText"]["runs"][0]["text"].as_str().unwrap_or("");
        if len.is_empty() || !seen.insert(vid.to_string()) {
            return false;
        }
        let y = by.iter().find(|x| x.len() == 4 && x.bytes().all(|b| b.is_ascii_digit())).and_then(|x| x.parse().ok()).unwrap_or(0);
        if vid == id {
            year = y;
            return false;
        }
        out.push(Cand {
            id: vid.into(),
            title: search::runs(&v["title"]),
            artist: by[0].into(),
            album: if by.len() > 2 && !is_count(by[1]) { by[1].into() } else { String::new() },
            year: y,
            dur: search::secs(len),
            art: v["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|t| t["url"].as_str()).map(|u| search::art_url(u, 544)).unwrap_or_default(),
            kind: v["navigationEndpoint"]["watchEndpoint"]["watchEndpointMusicSupportedConfigs"]["watchEndpointMusicConfig"]["musicVideoType"].as_str().unwrap_or("").replace("MUSIC_VIDEO_TYPE_", ""),
            ..Default::default()
        });
        false
    });
    (out, year)
}

// A song's next looked for, on a thread of its own: its upload where it isn't known yet (the one it plays, so its
// version's language and feel carry on), then the radios not yet here — all asked at once, as the page asks them.
fn look_up(t: &Track, seed: String, before: Vec<String>, origin: String, have: &HashSet<String>, known: &[search::Yt], n: u64) -> Msg {
    let cant = |e: String| match crate::flow::kind(&e) {
        "limited" => uploads::REFUSED.to_string(),
        "shape" => e, // (an answer, an error of YouTube's: not waited for an hour)
        _ => format!("network: {e}"),
    };
    let mut why = String::new();
    let seed = if seed.is_empty() {
        let v = uploads::videos_for(t, known).unwrap_or_else(|e| {
            why = if t.id.starts_with("au:") { String::new() } else { cant(e) }; // (Audius's own: no upload to look for)
            Vec::new()
        });
        v.into_iter().next().map_or(String::new(), |v| v.id)
    } else {
        seed
    };
    let origin = if origin.is_empty() { seed.clone() } else { origin };
    if seed.is_empty() && !why.is_empty() {
        return Msg::Fill { n, of: t.id.clone(), seed, seeds: Vec::new(), origin, got: Vec::new(), spare: Vec::new(), why };
    }
    // (none, and nothing wrong — Audius's own, or not on YouTube —: on from the songs before it, or by its artist)
    let mut seeds = vec![seed.clone()];
    seeds.extend(before.into_iter().filter(|s| *s != seed));
    seeds.extend(Some(origin.clone()).filter(|_| seed.is_empty()));
    seeds.retain(|s| !s.is_empty());
    seeds.truncate(3);
    let mut ask: Vec<&String> = seeds.iter().collect();
    if !ask.contains(&&origin) {
        ask.push(&origin);
    }
    ask.retain(|id| !id.is_empty() && !have.contains(*id));
    let said: Vec<Result<_, String>> = std::thread::scope(|sc| {
        let hs: Vec<_> = ask.iter().map(|id| sc.spawn(net::as_here(move || radio(id).map(|(l, y)| ((*id).clone(), l, y))))).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let mut got: Vec<(String, Vec<Cand>, u32)> = Vec::new();
    for r in said {
        match r {
            Ok(g) => got.push(g),
            Err(e) if why != uploads::REFUSED => why = cant(e),
            Err(_) => {}
        }
    }
    // (the song's radio not answering: the artist's own songs, not silence)
    let silent = !have.contains(&seed) && !got.iter().any(|g| g.0 == seed && !g.1.is_empty());
    let spare = if silent {
        let l = search::yt_music(if t.artist.is_empty() { &t.title } else { &t.artist }).unwrap_or_else(|e| {
            if why != uploads::REFUSED {
                why = cant(e);
            }
            Default::default()
        });
        l.0.into_iter().map(|y| Cand { id: y.id, title: y.title, artist: y.artist, album: y.album, dur: y.dur, art: y.art, ..Default::default() }).collect()
    } else {
        Vec::new()
    };
    Msg::Fill { n, of: t.id.clone(), seed, seeds, origin, got, spare, why }
}

// ---------- the ranking ----------

/// What the ranking looks at. played: the list as it plays, to the last song in it; fam_w: what a song the listener
/// loves is worth now — the most when none of the last two picks was one, nothing right after one.
pub struct Look<'a> {
    pub played: &'a [&'a Track],
    pub up_next: &'a [Track],
    pub mem: &'a Mem,
    pub nope: &'a HashSet<String>,
    pub cold: &'a HashMap<String, f64>,
    pub origin: Option<&'a Track>,
    pub years: &'a HashMap<String, u32>,
    pub liked: &'a [Track],
    pub fam_w: f64,
}

/// The radios' songs, best first (see the top of this file). rf: the song it carries on from; lists: its radio, then
/// those of the songs before it; o: the radio of the song the listener chose, where that isn't the first of them.
/// heard_to: how many of the songs heard lately are left out (0: only this listening's are).
pub fn rank(l: &Look, rf: &Track, lists: &[Vec<Cand>], o: Option<&[Cand]>, heard_to: usize) -> Vec<Cand> {
    let Some((cur, before)) = lists.split_first() else { return Vec::new() };
    let key = |c: &Cand| search::song_key(&c.track());
    let heard: HashSet<String> = l.mem.heard.iter().take(heard_to).cloned().chain(l.played.iter().map(|t| search::song_key(t))).chain(l.up_next.iter().map(search::song_key)).chain(l.nope.iter().cloned()).collect();
    let from = l.origin.unwrap_or(rf);
    let lang = match uploads::song_lang(from) {
        "" => uploads::song_lang(rf),
        x => x,
    };
    let yr = |t: &Track| l.years.get(&t.id).copied().unwrap_or(0);
    let year = if yr(from) > 0 { yr(from) } else { yr(rf) };
    let modded = search::is_modded(from);
    // (the last few songs' artists: the latest the most — the last two only if nothing else will do)
    let mut near: HashMap<String, f64> = HashMap::new();
    for (i, s) in l.played.iter().rev().take(8).enumerate() {
        for a in arts_of(&s.title, &s.artist) {
            *near.entry(a).or_default() += [30., 20., 10., 7., 5., 3., 2., 1.5][i];
        }
    }
    let album = rf.album.to_lowercase();
    let before: Vec<HashSet<String>> = before.iter().map(|b| b.iter().map(key).collect()).collect();
    let in_o: Option<HashSet<String>> = o.map(|o| o.iter().map(key).collect());
    // ponytail: the songs they love are the liked ones; those played three times or more join them when Your stats is built
    let favs: HashSet<String> = l.liked.iter().filter(|t| !t.title.is_empty()).map(search::song_key).collect();
    let (mut by_art, mut listed): (HashMap<String, usize>, HashSet<String>) = Default::default();
    for c in lists.iter().flatten() {
        let a = art_key(&c.artist);
        if !a.is_empty() {
            *by_art.entry(a).or_default() += 1;
        }
        listed.insert(key(c));
    }
    let mut all: Vec<(Cand, f64)> = cur.iter().enumerate().map(|(i, c)| (c.clone(), 10. * (1. - i as f64 / cur.len() as f64))).collect();
    // (and theirs by the radios' artists, though not in them)
    if l.fam_w > 0. {
        let mut had = HashSet::new();
        for t in l.liked.iter().filter(|t| !t.title.is_empty()) {
            let (k, n) = (search::song_key(t), by_art.get(&art_key(&t.artist)).copied().unwrap_or(0));
            if n > 0 && !listed.contains(&k) && had.insert(k) {
                all.push((Cand { id: t.yt.clone(), title: t.title.clone(), artist: t.artist.clone(), album: t.album.clone(), year: yr(t), dur: if t.dur > 0. { t.dur } else { 200. }, art: t.art.clone(), kind: "ATV".into(), lib: Some(t.clone()), fav: false }, 3. + n.min(3) as f64));
            }
        }
    }
    let mut out: Vec<(Cand, f64)> = all
        .into_iter()
        .filter_map(|(mut c, mut score)| {
            let s = Track { title: c.title.clone(), artist: c.artist.clone(), album: c.album.clone(), ..Default::default() };
            let (k, a, cl) = (search::song_key(&s), art_key(&c.artist), uploads::song_lang(&s));
            if heard.contains(&k) || c.dur < 60. || c.dur > 600. {
                return None;
            }
            c.fav = favs.contains(&k);
            score += 3. * before.iter().filter(|b| b.contains(&k)).count() as f64;
            if in_o.as_ref().is_some_and(|o| o.contains(&k)) {
                score += 3.; // (the chosen song's radio: its feel the most)
            }
            if !lang.is_empty() && !cl.is_empty() && !same_lang(lang, cl) {
                score -= 8.;
            }
            if year > 0 && c.year > 0 {
                score -= (year.abs_diff(c.year) as f64 / 4.).min(3.);
            }
            score -= arts_of(&c.title, &c.artist).iter().map(|x| near.get(x).copied().unwrap_or(0.)).fold(0., f64::max); // (featured too: no one twice running)
            if !album.is_empty() && c.album.to_lowercase() == album {
                score -= 2.;
            }
            score += l.mem.taste.get(&a).copied().unwrap_or(0.) + l.cold.get(&a).copied().unwrap_or(0.);
            if c.fav {
                score += 5. * l.fam_w;
            }
            if !modded && search::is_modded(&s) {
                score -= 10.;
            }
            // (the label's album recording over a video upload)
            if !c.kind.is_empty() && c.kind != "ATV" {
                score -= if c.kind == "OMV" { 2. } else { 6. };
            }
            if video_said(&c.title) {
                score -= 6.;
            }
            Some((c, score))
        })
        .collect();
    out.sort_by(|x, y| y.1.total_cmp(&x.1));
    out.into_iter().map(|x| x.0).collect()
}

// which of the ranked songs comes next in the list, for a chance r: one of the best three that go there — by no artist of its
// last three songs, and no loved one within two of another (last: their artists, whether they're loved); none does: the best
fn next_fit(ranked: &[Cand], last: &[(Vec<String>, bool)], r: f64) -> usize {
    let (near, loved) = (&last[last.len().saturating_sub(3)..], last.iter().rev().take(2).any(|x| x.1));
    let fits = |c: &Cand| !(c.fav && loved) && !arts_of(&c.title, &c.artist).iter().any(|a| near.iter().any(|x| x.0.contains(a)));
    let at: Vec<usize> = (0..ranked.len()).filter(|&i| fits(&ranked[i])).take(3).collect();
    at.get(pick_at(at.len(), r)).copied().unwrap_or(0)
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn radio_start(&mut self) {
        self.radio.on = self.store.get(KEY) != "Off";
        self.radio.smooth = self.store.get(MIX) != "Off";
        let v = self.store.json(MEM);
        let v = v.as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or_else(|| v.clone()); // (the page keeps it as text: read as that too)
        self.radio.mem.heard = v["heard"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
        self.radio.mem.taste = v["taste"].as_object().map(|o| o.iter().filter_map(|(k, x)| Some((k.clone(), x.as_f64()?))).collect()).unwrap_or_default();
    }

    pub fn radio_act(&mut self, _ctx: &egui::Context, a: Act) {
        match a {
            Act::Auto(on) => self.autoplay(on),
            // (that song, then songs like it without end — Autoplay's picks, whether Autoplay's on or not)
            Act::Start(t) => {
                self.pl.up_next.clear();
                if let Some(t) = self.pl.play_list(&[t], 0) {
                    (self.radio.station, self.radio.starting) = (Some(t.id.clone()), true);
                    (self.page, self.menu, self.from) = (None, None, None);
                    let words = format!("Radio: {}, and songs like it", t.title);
                    self.start(t, 0.);
                    self.say(words);
                }
            }
            // (right after the song playing: all the others still come, as they stand)
            Act::Spare(k) => {
                if k < self.radio.more.len() {
                    let (t, p) = self.radio.more.remove(k);
                    let i = self.queue_in(self.pl.qi + 1, t, p);
                    if let Some(t) = self.pl.play_at(i) {
                        self.start(t, 0.);
                    }
                }
            }
            Act::Drop(_) | Act::DropSpare(_) => {
                let t = match a {
                    Act::Drop(i) if i != self.pl.qi && self.pl.queue.get(i).is_some_and(|t| self.radio_pick(&t.id)) => self.queue_out(i),
                    Act::DropSpare(k) if k < self.radio.more.len() => self.radio.more.remove(k).0,
                    _ => return,
                };
                self.turned_down(&t);
                self.taste(&t, -2.);
                self.fill();
            }
            // (Repeat a part: index.html abOpen, abStop, and its bar's Start and End)
            Act::Part(on) => {
                self.menu = None;
                self.radio.ab = self.pl.current.as_ref().filter(|_| on).map(|c| (c.id.clone(), None, None));
                match (&self.radio.ab, on) {
                    (Some(_), _) => self.toast = Some((crate::phone::or_tv("Tap Start, then End, to mark the part", "Press Start, then End, to mark the part").into(), self.t, self.t + 5.)),
                    (None, false) => self.say("Repeating the part: off"),
                    (None, true) => {} // (no song playing)
                }
            }
            Act::PartStart => {
                let t = self.clock().0;
                if let Some((_, a, b)) = &mut self.radio.ab {
                    *a = Some(t);
                    *b = b.filter(|b| *b >= t + 1.);
                }
            }
            Act::PartEnd => {
                let (t, d) = self.clock();
                let Some((_, a, b)) = &mut self.radio.ab else { return };
                let from = *a.get_or_insert(0.);
                let to = t.max(from + 1.).min(if d > 0. { d - 0.4 } else { f64::INFINITY });
                *b = Some(to);
                self.seek(from);
                self.say(format!("Repeating {} to {}", mmss(from), mmss(to)));
            }
            Act::Stay => {
                let (next, (t, d)) = (self.radio.go == Some(false), self.clock());
                let waited = self.radio.let_go().is_some();
                if next && t > d - 2. {
                    // (this one over, its next waited for: Play goes on waiting — a call's end too: it once played this one over)
                    self.radio.held = true;
                    self.status.clear();
                    self.phone_waits(false);
                } else if waited || next {
                    self.stay(t); // (paused part-way as Next was pressed: from there)
                } else {
                    return;
                }
                self.tg_hold();
            }
        }
    }

    pub fn radio_msg(&mut self, m: Msg) {
        match m {
            Msg::Fill { n, of, seed, seeds, origin, got, spare, why } => {
                let year = got.iter().find(|g| g.0 == seed).map_or(0, |g| g.2);
                for (id, list, _) in got {
                    if !list.is_empty() {
                        self.radio.got.insert(id, list);
                    }
                }
                if self.radio.pending != Some(n) {
                    return; // (another list since)
                }
                self.radio.pending = None;
                // (past 100 songs' radios, ~20 KB each: only those in use kept — this answer's and the ones ranked from
                // till it's put in —, the rest asked again if they're wanted. Here alone: no lookup is under way then, so
                // none has left out one it was told was here)
                if self.radio.got.len() > 100 {
                    let (mine, o) = (&self.radio.seeds, &self.radio.origin_seed);
                    self.radio.got.retain(|id, _| seeds.contains(id) || *id == origin || mine.contains(id) || id == o);
                }
                let Some(t) = self.pl.current.clone() else { return };
                let none = seeds.is_empty() && spare.is_empty();
                let quiet = self.quiet(); // (asked in earnest as this one ends)
                if none && !why.is_empty() {
                    if !self.pl.has_next() && self.carries() && !quiet {
                        self.offline_pick(&t); // (its own upload couldn't be asked for: what's saved)
                    }
                    return self.carry_on(&why);
                }
                if year > 0 {
                    self.radio.years.insert(of.clone(), year);
                }
                // (a pick's own radio: what it's turned down with, if it's skipped)
                if let Some(p) = self.radio.items.get_mut(&of) {
                    p.own = seed.clone();
                }
                if !none {
                    (self.radio.seeds, self.radio.origin_seed) = (seeds, origin);
                } else if self.radio.seeds.is_empty() {
                    self.radio.seeds = self.radio.past.clone(); // (a song and an artist YouTube has none of: on with the radio there was)
                }
                if self.carries() && !self.own_left() {
                    let (mut lists, o) = self.radios(true);
                    if lists[0].is_empty() {
                        lists[0] = spare;
                    }
                    if let Some(i) = lists.iter().position(|l| !l.is_empty()).filter(|_| lists[0].is_empty()) {
                        lists.swap(0, i);
                    }
                    if lists.iter().all(|l| l.is_empty()) {
                        if !quiet && !self.pl.has_next() {
                            self.offline_pick(&t); // (no answer from YouTube Music: what's saved)
                        }
                    } else {
                        self.top_up(&lists, o.as_deref(), true);
                    }
                }
                self.carry_on(&why);
            }
            // (into the other player, silent, its start loaded; nothing found: played as usual, after)
            Msg::Mixed { n, r } => {
                if self.radio.mix.n != n || self.radio.mix.of.is_empty() {
                    return; // (dropped since)
                }
                let r = match r {
                    Ok(r) => r,
                    Err(why) => return self.note(format!("mix next wouldn't load | {why}")),
                };
                // (to be joined at this one's end, no fade: at the level it plays at, begun by the engine itself the
                // moment this one ends — not for a guest in Listen together, whose next is the host's)
                let join = self.radio.mix.fade == 0. && !self.tg_next(true);
                let level = if self.muted || !join { 0. } else { self.vol.min(1.) as f64 * self.eq_level_of(r.loud) as f64 };
                self.eng.send(json!({ "op": "vol", "id": 1, "v": level }));
                self.eng.play_src(1, &r.url, 0.);
                self.eng.play(1, false);
                self.eng.then(join);
                self.eng.other_failed = false;
                self.note(format!("mix readied {} | itag {} | fade {}", self.radio.mix.next.as_ref().map_or("-", |t| t.title.as_str()), r.itag, self.radio.mix.fade));
                // (Smooth mix: both songs listened through for the mix — the one going out from its last 45 s, the one coming in from its start)
                if self.radio.mix.fade > 0. {
                    let (d, out) = (self.eng.p[0].d, self.eng.src_of(0));
                    self.eng.send(json!({ "op": "scan", "k": n, "w": "out", "url": out, "from": (d - 45.).max(0.), "len": 60 }));
                    self.eng.send(json!({ "op": "scan", "k": n, "w": "in", "url": r.url, "from": 0, "len": 24 }));
                }
                // (its lyrics found now, so they change with its name at the hand-over — lyrics.rs)
                if let Some(t) = self.radio.mix.next.clone() {
                    self.lyrics_ahead(&t, &r);
                }
                self.radio.mix.ready = Some(r);
            }
        }
    }

    /// What the engine heard of one song's part (scan.rs): once both are in, the mix is worked out, and the song
    /// coming in put where its sound starts.
    pub fn mix_scan(&mut self, v: Value) {
        let m = &mut self.radio.mix;
        if v["k"].as_u64() != Some(m.n) || m.of.is_empty() || m.on {
            return;
        }
        let w = (v["w"] == "in") as usize;
        m.scans[w] = Some(v);
        let (Some(o), Some(i)) = (m.scans[0].clone(), m.scans[1].clone()) else { return };
        let (now, d) = (self.eng.p[0].now(), self.eng.p[0].d);
        let plan = mix_plan(&o, &i, now, d);
        self.note(format!(
            "mix plan | {} | end {:.1} fade {:.1} | bpm {:.0} {:.0} | lead {:.2}",
            plan.as_ref().map_or("none".into(), |p| format!("at {:.2} for {:.1} s{}{} lead {:.2} level {:.2}", p.target, p.len, if p.keep { " keeps" } else { "" }, if p.beat { " on a beat" } else { "" }, p.lead, p.c0)),
            o["end"].as_f64().unwrap_or(0.),
            o["fade"].as_f64().unwrap_or(0.),
            60. / o["per"].as_f64().filter(|p| *p > 0.).unwrap_or(f64::INFINITY),
            60. / i["per"].as_f64().filter(|p| *p > 0.).unwrap_or(f64::INFINITY),
            i["lead"].as_f64().unwrap_or(0.),
        ));
        if let Some(p) = &plan {
            if p.lead > 0.15 {
                self.eng.seek(1, p.lead); // (its silent start passed, while it waits)
            }
        }
        self.radio.mix.plan = plan;
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it: heard (so not picked again soon); one the
    /// listener chose, where Autoplay carries on from; the one leaving, if Autoplay picked it: skipped early, a little
    /// less of its artist from now on; played through, a little more.
    pub fn radio_song(&mut self, t: &Track, _at: f64) {
        if self.radio.now.as_ref().is_none_or(|n| n.id != t.id) {
            (self.radio.tries, self.radio.drops) = (0, 0); // (another song: its own tries)
        }
        self.radio.asked = net::answers();
        if let Some(prev) = self.radio.now.take().filter(|p| p.id != t.id && self.radio.items.contains_key(&p.id)) {
            let (at, d) = self.radio.at;
            if d > 0. && at < 30f64.min(d * 0.4) {
                self.taste(&prev, -3.);
            } else if d > 0. && at > d * 0.8 {
                self.taste(&prev, 1.);
            }
        }
        // (another list played: what Autoplay had put in the last one is no longer its, and a radio is over)
        let starting = std::mem::take(&mut self.radio.starting);
        let new = std::mem::replace(&mut self.radio.list, self.pl.lists) != self.pl.lists || self.pl.queue.iter().any(|q| !self.radio.known.contains(&q.id)); // (or songs added to it: an import's — bridge.rs)
        if new {
            self.radio.items.clear();
            self.radio.more.clear();
            if !starting {
                self.radio.station = None;
            }
        }
        if new || self.radio.known.len() != self.pl.queue.len() {
            self.radio.known = self.pl.queue.iter().map(|q| q.id.clone()).collect(); // (the same list: as it is)
        }
        self.radio.items.retain(|id, _| self.radio.known.contains(id));
        self.radio.more.retain(|(m, _)| m.id != t.id);
        // (the song its picks follow: the listener's last before them — one added by hand or gone back to since changes none, nor
        // does a file or an episode added by hand while they're looked for)
        if self.radio.items.is_empty() && self.radio.more.is_empty() && !(self.pl.from_up_next && !(t.src.is_empty() && t.ep.is_empty())) {
            self.radio.origin = Some(t.clone());
            let was = std::mem::take(&mut self.radio.seeds);
            if !was.is_empty() {
                self.radio.past = was;
            }
            self.radio.origin_seed.clear();
            (self.radio.pending, self.radio.back) = (None, false);
        }
        let k = search::song_key(t);
        self.radio.mem.heard.retain(|x| *x != k);
        self.radio.mem.heard.insert(0, k);
        self.keep_mem();
        (self.radio.now, self.radio.at) = (Some(t.clone()), (0., 0.));
        self.radio.dud.clear();
        (self.radio.go, self.radio.look, self.radio.was) = (None, None, None);
        (self.radio.want, self.radio.waits) = (true, t.src.is_empty() && t.yt.is_empty() && self.saved_file(t).is_none());
        self.advance();
    }

    /// Every frame, after what the engine and the threads had to say: where the song is (what a skip or its end says
    /// of it), and its next looked for once its own upload is known.
    pub fn radio_tick(&mut self, ctx: &egui::Context) {
        self.mix_tick(ctx);
        if self.playing {
            // (Play pressed on it while its next is waited for: it isn't over any more, and none cuts in once it's paused again)
            self.unsay();
            (self.radio.go, self.radio.held) = (self.radio.go.filter(|g| *g), false);
        }
        // nothing starts by itself an hour and a half after the sound stopped — by the calendar's clock: the app's own stands
        // still while a phone or a computer sleeps, and the music began in the night as the connection came back
        // (a try sets it playing before anything's heard: the time goes on through it)
        if self.radio_waiting() {
            if self.radio.since.get_or_insert_with(std::time::SystemTime::now).elapsed().is_ok_and(|e| e.as_secs() > 5400) {
                self.radio_act(ctx, Act::Stay);
            }
        } else if !self.playing {
            self.radio.since = None;
        }
        // a song that can't be had: tried again when its wait is over, or passed over, if it's still the one on the stage and
        // nobody's played it since; its tries forgotten once a song plays (index.html: songFailed's timer)
        // (or this one has played on ten seconds: a line that breaks off again is waited for afresh, not a minute at once — the
        // growing waits of an episode's or a station's host forgotten after a minute)
        let on = if self.playing && self.fs.is_some() { self.clock().0 - self.radio.from } else { 0. };
        if self.trouble == 0 || on > 10. {
            self.radio.tries = 0;
        }
        if self.trouble == 0 || on > 60. {
            self.radio.drops = 0;
        }
        // (and one waiting for the internet, as soon as the connection's back — index.html: trouble.wait. Neither while its
        // next is looked for: Next was pressed on it)
        let next = self.radio.go.is_some();
        if let Some((_, id, _)) = self.radio.wait.clone().filter(|w| !next && w.0 != net::backs()) {
            (self.radio.wait, self.radio.tries, self.radio.drops) = (None, 0, 0);
            self.once_more(&id);
        }
        if let Some((when, id, at)) = self.radio.again.clone().filter(|_| !next) {
            // (the connection back meanwhile: tried at once, not at the end of a long wait)
            let back = back(self.radio.backs);
            if self.t < when && (at.is_none() || !back) {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(when - self.t));
            } else {
                self.radio.again = None;
                if back {
                    (self.radio.tries, self.radio.drops) = (0, 0);
                }
                match at {
                    Some(_) => self.once_more(&id),
                    None if self.waited_for(&id) => self.go_on(uploads::NONE),
                    None => {}
                }
            }
        }
        // Repeat a part (index.html: abTick): back to its start the moment its end's reached, or the song's taken out
        // of it; another song, and it's over
        if let Some((id, a, b)) = self.radio.ab.clone() {
            if self.pl.current.as_ref().is_none_or(|c| c.id != id) {
                self.radio.ab = None;
            } else if let (Some(a), Some(b)) = (a, b) {
                let t = self.clock().0;
                if t >= b || t < a - 1. {
                    self.seek(a);
                } else if crate::phone::on() {
                    // (a phone out of sight passes four times a second: one at the part's end, so it goes round on time)
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(((b - t) / self.eng.p[0].r.max(0.25)).max(0.02)));
                }
            }
        }
        // (YouTube couldn't be asked for its next: asked again as its time comes, the connection's back, or another's put in
        // the queue — nobody waiting for it yet: not in YouTube's rest. A song only put back, too: Next pressed on it)
        if let Some((when, backs)) = self.radio.look.filter(|_| self.playing || self.radio.go.is_some()) {
            let yet = self.t < when && !back(backs) || self.quiet();
            if yet && !self.pl.has_next() {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64((when - self.t).max(1.)));
            } else {
                if self.radio.go == Some(false) {
                    self.phone_waits(true); // (kept awake for it: the wait for the internet let the phone sleep)
                }
                self.fill();
            }
        }
        if self.resume.is_some() || !self.radio.now.as_ref().zip(self.pl.current.as_ref()).is_some_and(|(a, b)| a.id == b.id) {
            return;
        }
        self.radio.at = (self.eng.p[0].now(), self.eng.p[0].d);
        if self.radio.want && (!self.radio.waits || self.fs.is_some() || self.cast_ready().is_some()) {
            self.fill();
        }
    }

    /// Next pressed on a pick of Autoplay's, early on: turned down, for what's still to be picked — the list goes on as it stands.
    pub fn radio_skipped(&mut self) {
        let Some(t) = self.pl.current.clone() else { return };
        let Some(p) = self.radio.items.get(&t.id).cloned() else { return };
        let (at, d) = (self.eng.p[0].now(), self.eng.p[0].d);
        if self.resume.is_some() || d <= 0. || at >= 30f64.min(d * 0.4) {
            return;
        }
        self.turned_down(&t);
        let own = if p.own.is_empty() { t.yt.clone() } else { p.own };
        self.radio.seeds.retain(|s| *s != own);
    }

    /// The list's end, or Next pressed on its last song: the one Autoplay looked up as this one started; if that came to
    /// nothing (no connection just then, YouTube Music slow to answer), looked up again now — and started as soon as it's
    /// found. Next pressed: this one plays on till then, never paused for it (28 Dec: a quick second Next stopped the music).
    pub fn radio_ended(&mut self) {
        if !self.carries() {
            return;
        }
        (self.radio.go, self.radio.looks, self.radio.held) = (Some(self.playing), 0, false);
        if !self.playing {
            self.phone_waits(true); // (till one's found, or none: carry_on)
        }
        // (under the terms' sheet: on with a song saved here, which asks nobody)
        if let Some(t) = self.pl.current.clone().filter(|_| !self.about_agreed()) {
            self.offline_pick(&t);
            if self.pl.has_next() {
                return self.carry_on("");
            }
        }
        if self.radio.pending.is_none() {
            self.fill();
        }
        if self.radio.go == Some(true) {
            self.say("Finding the next song…");
        }
    }

    /// Paused while its next was waited for (Stay), this one over: Play goes on with that wait — moved back since, it plays
    /// from there.
    pub fn radio_held(&self) -> bool {
        let (t, d) = self.clock();
        self.radio.held && !self.playing && t > d - 2. && self.carries() && !self.tg_guest()
    }

    // still the song on the stage, and nobody's played it or paused it since
    fn waited_for(&self, id: &str) -> bool {
        self.pl.current.as_ref().is_some_and(|c| c.id == id) && !self.playing && self.resume.is_none()
    }

    // a song waited for till now, tried again by itself from where it stands (moved meanwhile: from there) — home, if that's
    // what's shown, stays
    fn once_more(&mut self, id: &str) {
        if let Some(t) = self.pl.current.clone().filter(|_| self.waited_for(id)) {
            let (home, at) = (self.home, self.clock().0);
            self.phone_waits(true); // (kept awake while it's tried)
            self.radio.alone = true;
            self.start(t, at);
            (self.radio.alone, self.home) = (false, home);
            if !id.starts_with("rd:") {
                self.radio.from = self.clock().0; // (moved while it waited: from there)
            }
        }
    }

    // whether Autoplay goes on after the song playing (a file's tags may name nothing a catalogue knows: no list begins with
    // one, but in a list that's there it's a song like the others; an episode or a station: no songs like it are looked for,
    // none follows it — as in the page. One of those added by hand: as after the list's song it stands after)
    pub fn carries(&self) -> bool {
        let r = &self.radio;
        let goes = |t: &Track| t.ep.is_empty() && (t.src.is_empty() || !r.items.is_empty() || !r.more.is_empty());
        (self.pl.current.as_ref().is_some_and(goes) || self.pl.listed().is_some_and(goes)) && self.radio_lists()
    }

    /// The song playing can't be had just now (main.rs: song_failed): what's done about it (then_of), its wait begun here —
    /// tried again from `at`. `held`: none is gone on to, whatever follows.
    pub fn radio_then(&mut self, why: &str, at: f64, held: bool) -> Then {
        // (a live station begins anew each time, its clock at 0)
        let at = if self.pl.current.as_ref().is_some_and(|c| c.id.starts_with("rd:")) { 0. } else { at };
        let passed = std::mem::take(&mut self.radio.passed); // (the one before it passed over: one more in the row, whatever the reason)
        if self.trouble == 0 || passed {
            self.trouble += 1;
        }
        // (a guest in Listen together goes on to none: its Next is everyone's, and the host's next starts here too. Nor does a
        // list gone all round — Repeat all — with not one of it to be had)
        let held = held || self.tg_guest();
        let round = self.pl.up_next.is_empty() && self.trouble as usize > self.pl.queue.len();
        if self.radio.tries == 0 {
            self.radio.tried = self.t;
        }
        let near = self.clock().0 > self.radio.from + 1. || net::nothing();
        let own = Own { near, secs: self.t - self.radio.tried, waits: self.radio.drops, told: std::mem::take(&mut self.radio.told) };
        let own = self.pl.current.as_ref().is_some_and(|c| !c.ep.is_empty()).then_some(own);
        let f = Failed { row: self.trouble, n: self.radio.tries, next: !held && !round && self.pl.has_next(), more: !held && self.carries(), answered: net::answers() != self.radio.asked, own };
        let then = then_of(why, &f);
        self.radio.passed = matches!(then, Then::On(_));
        self.radio.again = None;
        let (secs, at) = match then {
            Then::Again(s) => (s, Some(at)),
            Then::On(s) if s > 0 => (s, None),
            _ => {
                self.radio.tries = 0;
                return then;
            }
        };
        self.radio.tries += 1;
        self.radio.drops += 1;
        (self.radio.from, self.radio.backs) = (at.unwrap_or(0.), cuts(why));
        self.radio.again = self.pl.current.as_ref().map(|c| (self.t + secs as f64, c.id.clone(), at));
        then
    }

    /// The song playing waits for the internet, from `at` (main.rs: offline_wait): started again when the connection's
    /// back, if it's still the one on the stage and nobody's played it since.
    pub fn radio_wait(&mut self, at: f64) {
        self.radio.wait = self.pl.current.as_ref().map(|c| (net::backs(), c.id.clone(), at));
        // (a computer whose system says so wrongly never says it's back: tried each minute too, as after no answer. Not a
        // phone: it sleeps through this wait)
        if net::on() && !crate::phone::on() {
            self.radio.backs = Some(net::backs());
            self.radio.again = self.radio.wait.clone().map(|(_, id, at)| (self.t + 60., id, Some(at)));
        }
    }

    /// Nothing plays, and a song starts by itself: the one on the stage, tried again (radio_then) or once the internet's
    /// back (radio_wait), or Autoplay's next after the list's end (radio_ended).
    pub fn radio_waiting(&self) -> bool {
        let r = &self.radio;
        !self.playing && (r.go == Some(false) || r.again.is_some() || r.wait.is_some())
    }

    /// A like, or one taken back: more of that artist from Autoplay, or less.
    pub fn radio_liked(&mut self, t: &Track, on: bool) {
        self.taste(t, if on { 3. } else { -2. });
    }

    /// Autoplay put this song in the queue.
    pub fn radio_pick(&self, id: &str) -> bool {
        self.radio.items.contains_key(id)
    }

    /// Whether the queue's Autoplay part lists its songs (radio_queue): it's on, or a song's radio is, and nothing repeats.
    pub fn radio_lists(&self) -> bool {
        (self.radio.on || self.station()) && self.pl.repeat == Repeat::Off
    }

    /// The queue panel's Autoplay part, as the page lists it: its head and the switch beside it; its songs to come, in the
    /// order they play (a press plays one now, ✕ takes it out: the others stay); or a line saying what it will do.
    #[allow(clippy::type_complexity)]
    pub fn radio_queue(&self) -> (&'static str, (&'static str, crate::Act), Vec<(Track, crate::Act, Option<crate::Act>)>, Option<&'static str>) {
        let on = self.radio.on || self.station();
        let mut rows = Vec::new();
        if on {
            rows.extend(self.radio_tail().into_iter().map(|i| (self.pl.queue[i].clone(), crate::Act::PlayRest(i), Some(crate::Act::Radio(Act::Drop(i))))));
            rows.extend(self.radio.more.iter().enumerate().map(|(k, (t, _))| (t.clone(), crate::Act::Radio(Act::Spare(k)), Some(crate::Act::Radio(Act::DropSpare(k))))));
        }
        let mine = self.own_left() || !self.pl.up_next.is_empty();
        let note = (on && rows.is_empty()).then_some(if self.tg_guest() {
            "What plays next comes from the session's host."
        } else if mine { "When the list ends, songs like the last one carry on." } else { "Finding songs like this one…" });
        (if on { "Autoplay | songs like this" } else { "Autoplay is off" }, (if on { "Turn off" } else { "Turn on" }, crate::Act::Radio(Act::Auto(!on))), rows, note)
    }

    /// Autoplay's songs in the queue that its part lists, by their places: those after the last of the listener's own (one
    /// before that stands among theirs, in the order they play).
    pub fn radio_tail(&self) -> Vec<usize> {
        self.pl.last_to_come(|id| self.radio_pick(id))
    }

    /// Autoplay's songs waiting to join the queue, as its panel lists them (none while a list or a song repeats).
    pub fn radio_ahead(&self) -> impl Iterator<Item = &Track> {
        self.radio.more.iter().map(|m| &m.0).filter(|_| self.pl.repeat == Repeat::Off)
    }

    /// Autoplay's list as it's kept with the last song (newest.rs), so it's the same after a restart: which of the queue's
    /// songs are its own, those waiting, the song they follow and that one's upload, and whose radio is on. Null: it has none.
    pub fn radio_keep(&self) -> Value {
        let r = &self.radio;
        if r.items.is_empty() && r.more.is_empty() && r.station.is_none() {
            return Value::Null;
        }
        json!({ "i": r.items.keys().collect::<Vec<_>>(), "m": r.more.iter().map(|m| track_json(&m.0)).collect::<Vec<_>>(), "o": r.origin.as_ref().map(track_json), "s": r.origin_seed, "r": r.station })
    }

    /// … taken up again as the app starts, the queue back already.
    pub fn radio_back(&mut self, v: &Value) {
        let known: HashSet<String> = self.pl.queue.iter().map(|q| q.id.clone()).collect();
        let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
        let r = &mut self.radio;
        r.items = list("i").iter().filter_map(|x| x.as_str().filter(|x| known.contains(*x)).map(|x| (x.to_string(), Pick::default()))).collect();
        r.more = list("m").iter().filter_map(track_from).filter(|t| !known.contains(&t.id)).take(WAITING).map(|t| (t, Pick::default())).collect();
        r.station = v["r"].as_str().map(String::from);
        if r.items.is_empty() && r.more.is_empty() && r.station.is_none() {
            return;
        }
        (r.known, r.list) = (known, self.pl.lists);
        (r.origin, r.origin_seed) = (track_from(&v["o"]), v["s"].as_str().unwrap_or("").to_string());
        r.back = r.origin.is_some() && !r.origin_seed.is_empty();
        r.seeds = Some(r.origin_seed.clone()).filter(|_| r.back).into_iter().collect();
    }

    /// A song of the queue pressed: its place now — one of Autoplay's from further down is moved up to it, so those before it still come.
    pub fn radio_up(&mut self, i: usize) -> usize {
        let to = self.pl.qi + 1;
        if i <= to || self.pl.queue.get(i).is_none_or(|t| !self.radio_pick(&t.id)) {
            return i;
        }
        let t = self.pl.queue.remove(i);
        self.pl.queue.insert(to, t);
        to
    }

    /// A song added by hand: one Autoplay had waiting too comes once, there.
    pub fn radio_added(&mut self) {
        let by: HashSet<String> = self.pl.up_next.iter().map(search::song_key).collect();
        let n = self.radio.more.len();
        self.radio.more.retain(|m| !by.contains(&search::song_key(&m.0)));
        let i = self.pl.to_come().map(|i| (i, &self.pl.queue[i])).find(|(_, t)| self.radio_pick(&t.id) && by.contains(&search::song_key(t))).map(|x| x.0);
        if let Some(i) = i {
            self.queue_out(i);
        }
        if i.is_some() || n != self.radio.more.len() {
            self.fill();
        }
    }

    /// What follows the song playing may be up to Autoplay now (Repeat off again, the list's last songs taken out): its next looked for.
    pub fn radio_look(&mut self) {
        self.radio.want = true;
    }

    /// Shuffle on or off (its button, a word said): what's played of Autoplay's list stays played.
    pub fn radio_shuffle(&mut self, on: bool) {
        if on == self.pl.shuffle {
            return; // (a word said: as it is already)
        }
        if self.radio.items.is_empty() {
            self.pl.set_shuffle(on);
        } else {
            self.pl.shuffle_onward(on);
        }
    }

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn radio_row(&self, label: &str) -> Option<String> {
        match label {
            "Autoplay" => Some(if self.radio.on { "On" } else { "Off" }.into()),
            "Smooth mix" => Some(if self.radio.smooth { "On" } else { "Off" }.into()),
            _ => None,
        }
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn radio_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            "Autoplay" => self.autoplay(v == "On"),
            "Smooth mix" => {
                self.radio.smooth = v == "On";
                self.store.set(MIX, if self.radio.smooth { "" } else { "Off" });
                if !self.radio.smooth {
                    self.mix_drop("dropped: Smooth mix off");
                }
            }
            _ => return false,
        }
        true
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    /// radio: the radio of the song playing (radio:n — of the search's nth song); autoplay: the queue's switch;
    /// spare:n: the nth of its songs waiting; droppick: its pick after the song playing taken out, dropspare:n: one of those waiting; part:
    /// Repeat a part on (or off), partstart and partend its bar's Start and End.
    pub fn radio_named(&self, name: &str, arg: &str) -> Option<Act> {
        let n = arg.parse::<usize>().unwrap_or(0);
        Some(match name {
            "radio" if arg.is_empty() => Act::Start(self.pl.current.clone()?),
            "radio" => Act::Start(self.finder.res.as_ref()?.list.get(n)?.clone()),
            "autoplay" => Act::Auto(!self.radio.on),
            "spare" => Act::Spare(n),
            "droppick" => Act::Drop(self.pl.qi + 1),
            "dropspare" => Act::DropSpare(n),
            "part" => Act::Part(self.radio.ab.is_none()),
            "partstart" => Act::PartStart,
            "partend" => Act::PartEnd,
            _ => return None,
        })
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn radio_log(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.radio.said.is_empty() {
            out.push(format!("   {} | autoplay {} | station {}", self.radio.said, self.radio.on, self.station()));
        }
        if self.panel == Some(crate::Panel::Queue) && self.pl.current.is_some() && self.pl.repeat == Repeat::Off {
            let (head, switch, rows, note) = self.radio_queue();
            out.push(format!("   queue {head} | {} | rows {} | first {} | note {}", switch.0, rows.len(), rows.first().map_or("-", |r| r.0.title.as_str()), note.unwrap_or("-")));
            out.push(format!("   queue list {}", rows.iter().map(|r| r.0.title.as_str()).collect::<Vec<_>>().join(" / ")));
        }
        if let Some((_, a, b)) = &self.radio.ab {
            let at = |x: &Option<f64>| x.map_or("-".into(), |x| format!("{x:.1}"));
            out.push(format!("   part {} to {} | its bar {} over the timeline", at(a), at(b), self.ab_up()));
        }
        out
    }

    // (Repeat a part's bar: its foot 8 over the timeline, 44 over Sing's bar)
    fn ab_up(&self) -> f32 {
        if self.sing.on && !self.home { 44. } else { 8. }
    }

    /// A song's options (the three dots): this part's entries, added to `items` (icon, words, what's at the right, press).
    pub fn radio_menu(&self, t: &Track, items: &mut Vec<(&'static icons::Icon, String, String, crate::Act)>) {
        if self.pl.current.as_ref().is_some_and(|c| c.id == t.id) && !t.id.starts_with("rd:") {
            let on = self.radio.ab.as_ref().is_some_and(|ab| ab.0 == t.id);
            items.push((&LOOP, if on { "Stop repeating the part" } else { "Repeat a part" }.into(), String::new(), crate::Act::Radio(Act::Part(!on))));
        }
        // (a song file has no radio: see fill)
        if t.src.is_empty() {
            items.push((&RADIO, "Start radio".into(), String::new(), crate::Act::Radio(Act::Start(t.clone()))));
        }
    }

    /// Repeat a part, on the song playing: where it starts and ends (each, once set). None: not on.
    pub(crate) fn radio_part(&self) -> Option<(Option<f64>, Option<f64>)> {
        self.radio.ab.as_ref().filter(|ab| self.pl.current.as_ref().is_some_and(|c| c.id == ab.0)).map(|ab| (ab.1, ab.2))
    }

    /// Repeat a part on the player (screen.rs, once the timeline `scrub` is drawn; index.html: abPaint, .ab-bar,
    /// .ab-range): the part's stretch on the timeline, and over the timeline its bar — its name, Start, End, stop.
    pub fn radio_bar(&mut self, ui: &mut egui::Ui, p: &egui::Painter, th: &Th, scrub: Rect, acts: &mut Vec<crate::Act>) {
        // (the bar grows in as it's shown and shrinks away as it goes, its pane too: smooth.rs, by screen.rs)
        let Some((_, a, b)) = self.radio.ab.clone().filter(|ab| self.pl.current.as_ref().is_some_and(|c| c.id == ab.0)) else { return };
        let (t, d) = self.clock();
        // (its stretch: from Start to End — to where the song is, till End's pressed)
        if let Some(a) = a.filter(|_| d > 0.) {
            let x = |s: f64| scrub.left() + 8. + (scrub.width() - 16.) * (s / d).clamp(0., 1.) as f32;
            let r = Rect::from_min_max(pos2(x(a), scrub.top() + 5.), pos2(x(a.max(b.unwrap_or(t))), scrub.bottom() - 5.));
            p.rect_filled(r, 3., fade(th.a, 0.2));
            for e in [r.left() + 1., r.right() - 1.] {
                p.vline(e, r.y_range(), Stroke::new(2., th.a));
            }
        }
        if self.spread.on.is_some() {
            return; // (a page reaches down to the timeline: spread.rs)
        }
        let name = lbl("Repeat a part", th.a);
        let pills = [(a.map_or("Start here".into(), |a| format!("Start {}", mmss(a))), Act::PartStart, "ab-a"), (b.map_or("End here".into(), |b| format!("End {}", mmss(b))), Act::PartEnd, "ab-b")];
        let ws: Vec<f32> = pills.iter().map(|x| lbl(&x.0, th.a).w(500.).width(p) + 32.).collect();
        // (the page's .ab-bar: its 1 px border round 5 6 5 14 of padding, the pills — .pill.ghost's own padding, 10 18 10 14,
        // after .ab-bar .pill's —, 36.8 tall, so 48.8 in all)
        let bar = Rect::from_center_size(pos2(scrub.center().x, scrub.top() - self.ab_up() - 24.4), vec2(1. + 14. + name.width(p) + 8. + ws[0] + 8. + ws[1] + 8. + 36. + 6. + 1., 48.8));
        // (frosted, as the queue's panel is — the page's blur; on software graphics, plain)
        if !crate::themes::look::glass() {
            crate::pages::shadow(&p, bar, 24.4, 14., 40., 0.5);
        }
        if self.still {
            p.rect_filled(bar, 24.4, fade(th.bg, 0.92));
        } else {
            let (k, bg, at) = (ui.ctx().pixels_per_point(), self.pal[0], crate::themes::look::there(bar));
            let (rect, kind) = ([at.min.x * k, at.min.y * k, at.width() * k, at.height() * k], crate::island::hide_pane(self.hide_k()));
            let pane = if crate::themes::look::glass() { crate::themes::look::frost_pane(rect, 24.4 * k, kind, bg) } else { crate::gfx::Pane { rect, prm: [24.4 * k, 1., 0., kind], tint: [bg[0], bg[1], bg[2], 0.8], ..Default::default() } };
            p.add(crate::gfx::Layer::new(None, vec![pane]).callback(ui.max_rect()));
        }
        if !crate::themes::look::glass() {
            p.rect_stroke(bar, 24.4, Stroke::new(1., th.hair()), egui::StrokeKind::Inside);
        }
        ui.interact(bar, egui::Id::unique("ab-bar"), egui::Sense::CLICK); // (nothing under it takes its presses)
        let cy = bar.center().y;
        let mut x = name.paint(&p, pos2(bar.left() + 15., cy), Align2::LEFT_CENTER).right() + 8.;
        for ((words, act, id), w) in pills.into_iter().zip(ws) {
            let r = Rect::from_min_size(pos2(x, cy - 18.4), vec2(w, 36.8));
            let ink = crate::themes::look::bead(&p, &th, r, false, 0., true).unwrap_or_else(|| {
                p.rect_stroke(r, crate::themes::look::ends(r).min(18.4), Stroke::new(1., th.a), egui::StrokeKind::Inside);
                th.a
            });
            lbl(&words, ink).w(500.).paint(&p, pos2(r.left() + 14., cy), Align2::LEFT_CENTER);
            if crate::ui::hit(ui, id, r, &words).clicked() {
                acts.push(crate::Act::Radio(act));
            }
            x = r.right() + 8.;
        }
        // (stop: an icon button, its ✕ the page's .ico — the mood's colour, always)
        let (xr, _) = crate::ui::round(ui, th, "ab-x", pos2(x + 18., cy), 36., "Stop repeating the part", true);
        self.icons.paint(&p, &icons::X, pos2(x + 18., cy), 16., th.a);
        if xr.clicked() {
            acts.push(crate::Act::Radio(Act::Part(false)));
        }
    }

    // ---------- Autoplay ----------

    fn autoplay(&mut self, on: bool) {
        self.radio.on = on;
        self.store.set(KEY, if on { "" } else { "Off" });
        if on {
            return self.fill();
        }
        // (off: what it had to come goes with it, and a radio is over)
        let out: Vec<usize> = self.pl.to_come().filter(|&i| self.radio_pick(&self.pl.queue[i].id)).collect();
        for i in out.into_iter().rev() {
            self.queue_out(i);
        }
        self.radio.more.clear();
        self.radio.station = None;
        self.fill(); // (its next not waited for any more)
    }

    // a song's radio is playing: the queue is that song, and Autoplay's picks after it — till another list is played
    fn station(&self) -> bool {
        self.radio.station.as_ref().is_some_and(|root| self.pl.queue.first().is_some_and(|q| q.id == *root) && self.pl.queue.iter().skip(1).all(|q| self.radio.items.contains_key(&q.id)))
    }

    fn taste(&mut self, t: &Track, by: f64) {
        let k = art_key(&t.artist);
        if !k.is_empty() {
            let v = self.radio.mem.taste.entry(k).or_default();
            *v = (*v + by).clamp(-8., 6.);
            self.keep_mem();
        }
    }

    // a pick turned down (skipped early, taken out of the queue): not again, and less of its artist, this listening
    fn turned_down(&mut self, t: &Track) {
        if !self.radio.nope.insert(search::song_key(t)) {
            return; // (already, as Next was pressed: said again as its next starts)
        }
        let a = art_key(&t.artist);
        if !a.is_empty() {
            let v = self.radio.cold.entry(a).or_default();
            *v = (*v - 4.).max(-10.);
        }
    }

    // what's remembered, kept: the last 200 songs heard, the 300 artists whose standing says the most
    fn keep_mem(&mut self) {
        let m = &mut self.radio.mem;
        m.heard.truncate(200);
        let mut taste: Vec<(String, f64)> = m.taste.iter().filter(|x| x.1.abs() > 0.2).map(|(k, v)| (k.clone(), *v)).collect();
        taste.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        taste.truncate(300);
        m.taste = taste.into_iter().collect();
        self.store.set(MEM, json!({ "heard": m.heard, "taste": m.taste }));
    }

    // YouTube rests after a refusal, and nobody waits for the next song yet: no one's asked for it (Legal, 28 Dec) till this one's
    // about to end — then as its end would, a little sooner: no gap between the two
    fn quiet(&self) -> bool {
        let (t, d) = self.clock();
        self.radio.go.is_none() && net::resting() && !ending(t, d, self.repeats())
    }

    // a part of the song playing goes round: its end doesn't come
    fn repeats(&self) -> bool {
        self.radio.ab.as_ref().is_some_and(|ab| ab.2.is_some())
    }

    // whether songs of the listener's own list are still to come (Autoplay's begin after them)
    fn own_left(&self) -> bool {
        self.pl.to_come().any(|i| !self.radio_pick(&self.pl.queue[i].id))
    }

    // one of Autoplay's own put in the queue, at its place there (told); or taken out
    fn queue_in(&mut self, i: usize, t: Track, p: Pick) -> usize {
        let i = i.min(self.pl.queue.len());
        self.radio.known.insert(t.id.clone());
        self.radio.items.insert(t.id.clone(), p);
        self.pl.queue.insert(i, t);
        i
    }

    fn queue_out(&mut self, i: usize) -> Track {
        if i < self.pl.qi {
            self.pl.qi -= 1;
        }
        let t = self.pl.queue.remove(i);
        self.radio.items.remove(&t.id);
        t
    }

    // Nothing of the list follows the song playing: the first of Autoplay's songs waiting joins the queue, the others stay as
    // they stand
    fn advance(&mut self) {
        if self.radio_lists() && !self.tg_guest() && self.pl.to_come().next().is_none() {
            self.step_in(self.pl.queue.len());
        }
    }

    // the first of Autoplay's songs waiting that can play now, put in the queue there (no connection, or the terms not agreed to
    // yet: one saved here; a song file: not for a TV)
    fn step_in(&mut self, i: usize) -> Option<usize> {
        let (here, tv) = (net::offline() || !self.about_agreed(), self.casting());
        let k = self.radio.more.iter().position(|(t, _)| if t.src.is_empty() { !here || self.saved.has(&t.id) } else { !tv })?;
        let (t, p) = self.radio.more.remove(k);
        Some(self.queue_in(i, t, p))
    }

    /// No connection, one of Autoplay's songs playing, and nothing to come in the queue is saved here: the first of those
    /// waiting that is, or one picked from what's saved, right after it — its place (main.rs: offline_wait, offline_skip).
    pub fn radio_saved(&mut self) -> Option<usize> {
        let t = self.pl.current.clone().filter(|t| self.radio_pick(&t.id) && self.carries() && !self.tg_guest())?;
        self.step_in(self.pl.qi + 1).or_else(|| self.offline_pick(&t))
    }

    // Once nothing of the listener's own list is to come: Autoplay's songs, topped up at their end — from the radios that are
    // here; those run low, the song playing's own is asked for. A song the listener chose: the radios begun from it (and
    // the two played before it, where their uploads are known: no lookups for them).
    fn fill(&mut self) {
        (self.radio.want, self.radio.look) = (false, None);
        self.advance();
        // ponytail: a song file begins no list (carries); looked up by its names when someone asks for it
        let t = self.pl.current.clone().filter(|_| self.carries() && !self.own_left());
        let Some(t) = t else { return self.carry_on("") };
        // (nobody's asked for it before the terms are agreed to, nor for a guest in Listen together, whose next is the host's:
        // looked for as that's over)
        if !self.about_agreed() || self.tg_guest() {
            self.radio.want = true;
            return;
        }
        if net::offline() {
            if !self.pl.has_next() {
                self.offline_pick(&t); // (no connection: from what's saved — and the song's end, waiting on this, moves on)
            }
            return self.carry_on("network: offline");
        }
        let (lists, o) = self.radios(false);
        if self.top_up(&lists, o.as_deref(), false) || self.radio.go.is_some() && self.pl.has_next() {
            return self.carry_on("");
        }
        if self.radio.pending.is_some() {
            return; // (asked for already, by the song before: topped up as that comes)
        }
        // (after a restart: the radio of the song they follow, alone — the list goes on as it did; an own file plays, or an
        // episode added by hand: that one too, its own names asked of nobody)
        let (back, file) = (std::mem::take(&mut self.radio.back), !(t.src.is_empty() && t.ep.is_empty()));
        let (t, seed, before) = match self.radio.origin.clone().filter(|o| back || file && o.src.is_empty()) {
            Some(o) => (o, self.radio.origin_seed.clone(), Vec::new()),
            None if file => return self.carry_on(""),
            None => {
                let seed = if t.yt.is_empty() { self.fs.as_ref().or_else(|| self.cast_ready()).map_or(String::new(), |f| f.vid.clone()) } else { t.yt.clone() }; // (a TV's: cast.rs has it)
                let (qi, len) = (self.pl.qi.min(self.pl.queue.len()), self.pl.queue.len());
                let before = if self.radio.origin_seed.is_empty() { self.pl.queue[qi.saturating_sub(2).min(len)..qi].iter().rev().map(|q| q.yt.clone()).filter(|y| !y.is_empty()).collect() } else { self.radio.seeds.clone() };
                (t, seed, before)
            }
        };
        let origin = self.radio.origin_seed.clone();
        let have: HashSet<String> = self.radio.got.keys().cloned().collect();
        let known = self.uploads.get(&t.id).cloned().unwrap_or_default();
        self.radio.n += 1;
        self.radio.pending = Some(self.radio.n);
        let (tx, ctx, n) = (self.tx.clone(), self.ctx.clone(), self.radio.n);
        // (nobody waits for it yet, and YouTube rests after a refusal: from what's kept, or once that's over — radio_tick)
        let quiet = self.quiet();
        std::thread::spawn(move || {
            let go = || look_up(&t, seed, before, origin, &have, &known, n);
            let _ = tx.send(crate::Msg::Radio(if quiet { net::behind(go) } else { go() }));
            ctx.request_repaint();
        });
    }

    // the radios to rank from — the song playing's, those before it, the chosen song's (all: the ones that said
    // nothing too) — and the chosen song's apart, where it isn't the first of them
    fn radios(&self, all: bool) -> (Vec<Vec<Cand>>, Option<Vec<Cand>>) {
        let r = &self.radio;
        let mut ids = r.seeds.clone();
        if !ids.contains(&r.origin_seed) {
            ids.push(r.origin_seed.clone());
        }
        let got: Vec<(&String, Vec<Cand>)> = ids.iter().map(|id| (id, r.got.get(id).cloned().unwrap_or_default())).filter(|x| all || !x.1.is_empty()).collect();
        let o = r.got.get(&r.origin_seed).filter(|_| got.first().is_some_and(|x| *x.0 != r.origin_seed)).cloned();
        (got.into_iter().map(|x| x.1).collect(), o)
    }

    // a radio's song as one of the queue's, marked Autoplay's own
    fn as_pick(&mut self, c: &Cand) -> (Track, Pick) {
        let t = c.track();
        if c.year > 0 {
            self.radio.years.insert(t.id.clone(), c.year);
        }
        (t, Pick { own: String::new(), fav: c.fav })
    }

    // Autoplay's list topped up from these radios, at its end alone, till WAITING are to come: one of the best few each time,
    // at random, spread out (next_fit) — `last`: there's no other radio to ask, so songs heard lately too, if none would be to
    // come. False: they ran out before that.
    fn top_up(&mut self, lists: &[Vec<Cand>], o: Option<&[Cand]>, last: bool) -> bool {
        let ahead: Vec<usize> = self.pl.to_come().collect();
        let room = WAITING.saturating_sub(ahead.len() + self.radio.more.len());
        let Some(cur) = self.pl.current.as_ref().filter(|_| room > 0) else { return true };
        let (pl, r) = (&self.pl, &self.radio);
        // (the list as it plays: what has been, the song playing, what's to come)
        let to: HashSet<usize> = ahead.iter().copied().collect();
        let been = pl.queue.iter().enumerate().filter(|(i, t)| !to.contains(i) && t.id != cur.id).map(|x| x.1);
        let list: Vec<&Track> = been.chain([cur]).chain(ahead.iter().map(|&i| &pl.queue[i])).chain(r.more.iter().map(|m| &m.0)).collect();
        // (the last two picks: was one of them a song they love?)
        let loved = |t: &Track| r.items.get(&t.id).or_else(|| r.more.iter().find(|m| m.0.id == t.id).map(|m| &m.1)).map(|p| p.fav);
        let fam_w = match list.iter().rev().filter_map(|t| loved(t)).take(2).collect::<Vec<_>>().as_slice() {
            [true, ..] => 0.,
            [_, true] => 0.5,
            _ => 1.,
        };
        let look = Look { played: &list, up_next: &pl.up_next, mem: &r.mem, nope: &r.nope, cold: &r.cold, origin: r.origin.as_ref(), years: &r.years, liked: &self.lib.liked, fam_w };
        let rf = list.last().copied().unwrap_or(cur);
        let mut ranked = rank(&look, rf, lists, o, 80);
        if ranked.is_empty() && last && ahead.is_empty() && r.more.is_empty() {
            ranked = rank(&look, rf, lists, o, 0); // (all of them heard lately)
        }
        let mut had: HashSet<String> = HashSet::new();
        ranked.retain(|c| {
            let t = c.track();
            had.insert(search::song_key(&t)) && !list.iter().any(|q| q.id == t.id) // (a song is in the list once)
        });
        let mut tail: Vec<(Vec<String>, bool)> = list.iter().rev().take(3).rev().map(|t| (arts_of(&t.title, &t.artist), loved(t) == Some(true))).collect();
        let mut new = Vec::new();
        while new.len() < room && !ranked.is_empty() {
            let c = ranked.remove(next_fit(&ranked, &tail, chance()));
            tail.push((arts_of(&c.title, &c.artist), c.fav));
            new.push(c);
        }
        if !new.is_empty() {
            self.radio.said = format!("radio from {} | added {}", r.origin.as_ref().unwrap_or(cur).title, new.len());
        }
        for c in &new {
            let p = self.as_pick(c);
            self.radio.more.push(p);
        }
        self.advance();
        new.len() == room
    }

    // No connection (a tunnel, a road trip's end): the next song from what's saved on this device — the song
    // playing's artist and language first, then the listener's taste; nothing heard lately, nothing in the list already, no
    // episode. Right after it; its place
    fn offline_pick(&mut self, t: &Track) -> Option<usize> {
        let heard: HashSet<String> = self.radio.mem.heard.iter().take(80).cloned().chain(self.pl.queue.iter().map(search::song_key)).collect();
        let (lang, a) = (uploads::song_lang(t), art_key(&t.artist));
        let score = |s: &Track| {
            let (sa, sl) = (art_key(&s.artist), uploads::song_lang(s));
            (if sa == a { 3. } else { 0. }) + (if !lang.is_empty() && same_lang(if sl.is_empty() { lang } else { sl }, lang) { 2. } else { 0. }) + self.radio.mem.taste.get(&sa).copied().unwrap_or(0.) + chance() * 2.
        };
        let pool = self.saved_list().into_iter().filter(|s| !s.title.is_empty() && s.ep.is_empty() && !heard.contains(&search::song_key(s)) && !self.pl.queue.iter().any(|q| q.id == s.id));
        let (_, pick) = pool.map(|s| (score(&s), s)).max_by(|x, y| x.0.total_cmp(&y.0))?;
        self.radio.said = format!("radio from {} | added 1 | saved on this device", t.title);
        let k = search::song_key(&pick);
        self.radio.more.retain(|m| search::song_key(&m.0) != k); // (one waiting too: it comes once)
        Some(self.queue_in(self.pl.qi + 1, pick, Pick::default()))
    }

    // What a look for its next came to, that one waited for (go): it starts. None,
    // as YouTube couldn't be asked (`why`): looked for again — each minute as this one plays on; once it's over, at a
    // song's own waits (then_of), said so, for an hour
    fn carry_on(&mut self, why: &str) {
        let go = self.radio.go.take().filter(|g| *g == self.playing); // (paused since, or set going again: none starts)
        if self.pl.has_next() {
            if go.is_some() {
                self.next(false);
            }
            return;
        }
        let over = go == Some(false);
        let wait = match why {
            "" => None,
            _ if !over => (why == uploads::REFUSED || uploads::no_answer(why)).then_some(60),
            _ => match then_of(why, &Failed { row: 1, n: self.radio.looks, next: false, more: false, ..Default::default() }) {
                Then::Again(s) => Some(s),
                _ => None,
            },
        };
        if let Some(s) = wait {
            self.note(format!("radio none yet | {why} | again in {s} s"));
            // (YouTube resting: as this one's about to end, however soon that is)
            let when = if !over && self.quiet() { self.t } else { self.t + s as f64 };
            self.radio.look = Some((when, cuts(why)));
        }
        match (over, wait) {
            (true, Some(s)) => {
                (self.radio.go, self.radio.looks) = (go, self.radio.looks + 1);
                let line = if net::offline() { crate::OFFLINE.into() } else { crate::waiting(why, "trying again", s) };
                let was = std::mem::replace(&mut self.status, line);
                self.radio.was.get_or_insert(was);
                self.phone_waits(true);
            }
            (true, None) => {
                self.unsay();
                self.phone_waits(self.radio_waiting()); // (nothing starts by itself any more — but this one, if it's still tried again)
            }
            _ if go.is_some() => self.say("The next song isn't found yet, so this one plays on"),
            _ => {}
        }
    }

    // the status line as it was before it said that its next is waited for
    fn unsay(&mut self) {
        if let Some(was) = self.radio.was.take().filter(|_| self.status.starts_with('◌')) {
            self.status = was;
        }
    }

    // the phone's own controls told: a song starts by itself as soon as it can, or none does
    pub fn phone_waits(&self, on: bool) {
        #[cfg(target_os = "android")]
        {
            let (at, d) = self.clock();
            crate::android::waits(on, at, d, self.casting());
        }
        #[cfg(not(target_os = "android"))]
        let _ = on;
    }

    // ---------- Smooth mix, and an album's next track with no gap ----------

    /// A found song about to load (load_song): playing already if it's the one readied in the other player — that
    /// player made the app's own, its stream given back. Halfway through a mix, the song going out fades on there; not
    /// that far (the song ended, Next pressed, an album's next track) it's let go, and the next plays at once at full.
    /// Another song: the mix dropped, and None (loaded as usual).
    pub fn radio_mixed(&mut self, t: &Track) -> Option<uploads::Ready> {
        let m = &self.radio.mix;
        let same = m.next.as_ref().is_some_and(|n| n.id == t.id);
        if !(same && m.ready.is_some() && self.eng.p[1].d > 0. && !self.eng.other_failed) {
            self.mix_drop(if same { "dropped: not ready" } else { "dropped: another song" });
            return None;
        }
        let half = m.on && self.t - m.t0 >= m.fade / 2.;
        self.eng.swap();
        let r = self.radio.mix.ready.take();
        if half {
            (self.radio.mix.swapped, self.radio.mix.last) = (true, None);
        } else {
            self.mix_drop("joined at once");
            // (at its own level from the start, as it was readied — eq.rs's Levelled: the stream it is isn't the app's yet)
            let level = if self.muted { 0. } else { self.vol.min(1.) as f64 * r.as_ref().map_or(1., |r| self.eq_level_of(r.loud) as f64) };
            self.eng.send(json!({ "op": "vol", "id": 0, "v": level }));
            self.eng.play(0, true);
        }
        r
    }

    // Every frame (index.html: mixTick): a mix under way stepped on. Near a found song's end, the song Next would play
    // readied in the other player — for Smooth mix, or as the album's next track (gapless, Smooth mix or not) — then
    // begun: with FADE seconds left, or on a beat just before, or at once where the music's gone quiet
    fn mix_tick(&mut self, ctx: &egui::Context) {
        let (t, d) = (self.eng.p[0].now(), self.eng.p[0].d);
        // (a guest in Listen together: what comes next is the host's — its own pick was mixed in at each song's end, and its
        // hand-over skipped the host's next song for everyone: 28 Dec)
        let guest = self.tg_guest();
        // (the next one heard already, and another is to play now — Shuffle, Play next or Repeat one pressed, its row dropped —:
        // this song plays to its end, the new next after it. It was cut off at the hand-over, the other loaded only then: 30 Dec)
        let changed = self.mix_out() && (self.pl.repeat == Repeat::One || self.next_up().map(|n| n.id) != self.mix_next().map(|n| n.id.clone()));
        let m = &mut self.radio.mix;
        // (a seek: the song's place jumped — back, or on further than the time since)
        let sought = m.last.is_some_and(|(p, at)| t < p - 0.5 || t > p + (self.t - at) + 1.5);
        m.last = Some((t, self.t));
        if !m.of.is_empty() && (sought || guest || changed || !self.playing || (m.ready.is_some() && self.eng.other_failed)) {
            // (paused, or the next not opening, the song going out shown ahead of its sound — mix_shown: its sound moved
            // there, so the timeline stays where it was, never back)
            let out = !sought && m.on && !m.swapped;
            let s = out.then(|| self.mix_shown(t, d)).filter(|s| *s > t + 0.05);
            if let Some(n) = self.radio.mix.next.as_ref().filter(|_| self.radio.mix.ready.is_some() && self.eng.other_failed) {
                self.radio.dud = n.id.clone();
            }
            self.mix_drop(if sought || !self.playing { "dropped: paused or moved" } else if changed { "dropped: the queue changed" } else { "dropped: the next wouldn't open" });
            if let Some(s) = s {
                self.eng.seek(0, s.min((d - 0.05).max(0.)));
            }
            return;
        }
        if m.on {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return self.mix_step();
        }
        let left = d - t;
        let Some(cur) = self.pl.current.clone().filter(|c| left < AHEAD && !guest && self.playing && self.resume.is_none() && !self.sing.on && (self.fs.is_some() || self.file_of(c).is_some())) else { return }; // (singing: one song at a time — sing.rs)
        ctx.request_repaint_after(std::time::Duration::from_millis(50)); // (a beat caught near the end)
        let next = self.next_up();
        let gapless = self.album_next(&cur, next.as_ref());
        // (another song since, or the queue changed: readied again, for the new next; Repeat one: none)
        if !self.radio.mix.of.is_empty() && (self.radio.mix.of != cur.id || self.radio.mix.next.as_ref().map(|n| &n.id) != next.as_ref().map(|n| &n.id) || self.pl.repeat == Repeat::One) {
            self.mix_drop("dropped: the queue changed");
        }
        let m = &self.radio.mix;
        if m.of.is_empty() {
            // (a song file, or one saved on this device: played as usual, after; nothing while a part of this one
            // repeats; and no episode, this one or the next: its own sound at its own speed, as the
            // page's mix leaves them; one to be asked for in YouTube's rest: as this one's about to end — quiet)
            let fits = |n: &Track| n.id != self.radio.dud && n.ep.is_empty() && cur.ep.is_empty() && !self.repeats() && (net::on() && self.about_agreed() && !self.quiet() || self.file_of(n).is_some());
            // (Autoplay's pick too, Smooth mix or not: with it off, joined the moment this one ends, as an album's next is)
            let join = gapless || !self.radio.smooth;
            if let Some(n) = next.filter(|n| (self.radio.smooth || gapless || self.radio_pick(&n.id)) && d > 40. && left > 1. && self.pl.repeat != Repeat::One && fits(n)) {
                self.mix_ready(&cur, n, join);
            }
            return;
        }
        if m.ready.is_none() || self.eng.p[1].d <= 0. || m.fade == 0. {
            return; // (its start not in yet; the album's next: the moment this one ends — radio_mixed)
        }
        if let Some(p) = &m.plan {
            // (told to the engine a moment before its moment: it begins the song coming in on the very frame the plan has,
            // the beat where it was worked out to — however late a frame of the app's comes)
            let wait = p.target - t - 0.25;
            if wait > 0. {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait.clamp(0.01, 0.05)));
                return;
            }
            return self.mix_begin(left);
        }
        // (no plan: the music (nearly) silent for a second and a half in the last 25 s: a quiet ending, skipped — its
        // reach as before the next was readied earlier; the level is after the volume, so muted reads as quiet too)
        let level = self.eng.live().map_or(1., |s| s.iter().map(|&v| v as f64).sum::<f64>() / 512. / 255.);
        let quiet = if level < 0.03 { m.quiet + self.gap as f64 } else { 0. };
        self.radio.mix.quiet = quiet;
        if (quiet > 1.5 && left < 25.) || left <= FADE - 0.4 || (left <= FADE + 0.4 && self.kick > 0.5) {
            self.mix_begin(left);
        }
    }

    // the song Next would play now (index.html: nextUp)
    fn next_up(&mut self) -> Option<Track> {
        let pl = &mut self.pl;
        if let Some(t) = pl.up_next.first() {
            return Some(t.clone());
        }
        if pl.shuffling() {
            let n = pl.shuffle_next();
            return n.or_else(|| pl.round_next().filter(|_| pl.repeat == Repeat::All)); // (a go round's end, Repeat all: the next round's first, drawn ahead)
        }
        pl.queue.get(pl.qi + 1).or_else(|| pl.queue.first().filter(|_| pl.repeat == Repeat::All)).cloned()
    }

    // the album's next track, as the list plays it (index.html: albumNext): the same album, the next number on the
    // same disc (one not known is the first)
    fn album_next(&self, a: &Track, b: Option<&Track>) -> bool {
        b.is_some_and(|b| !a.album.is_empty() && a.album == b.album && a.no > 0 && b.no == a.no + 1 && a.disc.max(1) == b.disc.max(1))
    }

    // the next song's stream looked for, to ready in the other player (index.html: mixPrepare)
    fn mix_ready(&mut self, cur: &Track, next: Track, join: bool) {
        self.radio.n += 1;
        let n = self.radio.n;
        self.radio.mix = Mix { of: cur.id.clone(), next: Some(next.clone()), n, fade: if join { 0. } else { FADE }, ..Default::default() };
        let q = self.quality();
        // (a song file, or one saved on this device: its own sound, ready at once)
        if let Some(url) = self.file_of(&next) {
            let r = uploads::Ready { url, vid: String::new(), itag: 0, mime: String::new(), bitrate: 0, dur: next.dur, loud: 0. };
            return self.radio_msg(Msg::Mixed { n, r: Ok(r) });
        }
        let (tx, ctx, door, known) = (self.tx.clone(), self.ctx.clone(), self.door, self.uploads.get(&next.id).cloned().unwrap_or_default());
        std::thread::spawn(move || {
            let r = uploads::resolve(&next, &known, q, &crate::can_play(), door, &|| true);
            let _ = tx.send(crate::Msg::Radio(Msg::Mixed { n, r }));
            ctx.request_repaint();
        });
    }

    // the next begins in the other player, from silence (index.html: mixBegin)
    fn mix_begin(&mut self, left: f64) {
        let (wait, how) = match &self.radio.mix.plan {
            Some(p) => ((p.target - self.eng.p[0].now()).max(0.), json!({ "at": p.target, "len": p.len, "keep": p.keep, "c0": p.c0, "xs": p.xs, "w": p.w })),
            // (no plan — a scan not in, or the next come late: crossed equal power over what's left of this one, FADE at most)
            None => {
                let len = cross_len(left);
                (0., json!({ "at": -1, "len": len, "xs": 0.5, "w": (0.5 / len).clamp(0.03, 0.2) }))
            }
        };
        (self.radio.mix.on, self.radio.mix.t0, self.radio.mix.fade) = (true, self.t + wait, how["len"].as_f64().unwrap_or(FADE));
        let now = self.eng.p[0].now(); // (begun late, past the plan's moment: the engine crosses from where it is)
        let at = how["at"].as_f64().filter(|a| *a >= 0.).map_or(now, |a| a.max(now));
        let d = self.eng.p[0].d;
        self.radio.mix.end = if d > 0. { (at + self.radio.mix.fade).min(d) } else { at + self.radio.mix.fade };
        let (t, d) = self.clock();
        self.radio.mix.tl = (t / d.max(0.01), 0., 0.);
        self.radio.mix.levels = (self.eq_level() as f64, self.radio.mix.ready.as_ref().map_or(1., |r| self.eq_level_of(r.loud) as f64)); // (the page's outLevel, mixLevel)
        self.mix_step(); // (each at its own level first)
        self.eng.mix(how);
        self.note(format!("mix begins {} | {left:.1} s left | for {:.1} s | levels {:.3} {:.3}", self.radio.mix.next.as_ref().map_or("-", |t| t.title.as_str()), self.radio.mix.fade, self.radio.mix.levels.0, self.radio.mix.levels.1));
        self.mix_step();
    }

    // the mix under way, crossed over by the engine (mix_begin) — each player kept at its own loudness, the volume as
    // the user sets it (index.html: mixStep). As the song going out ends, its timeline full (mix_shown), the app moves
    // on to the next song (its stream already playing: radio_mixed); at the mix's end the one gone out is let go
    fn mix_step(&mut self) {
        let m = &self.radio.mix;
        let x = (self.t - m.t0) / m.fade;
        let level = if self.muted { 0. } else { self.vol.min(1.) as f64 };
        let (out, inn) = (m.swapped as usize, !m.swapped as usize);
        self.eng.send(json!({ "op": "vol", "id": out, "v": level * m.levels.0 }));
        self.eng.send(json!({ "op": "vol", "id": inn, "v": level * m.levels.1 }));
        if !m.swapped {
            let (t, d) = self.clock();
            let (f, tl) = (t / d.max(0.01), &mut self.radio.mix.tl);
            *tl = (f, tl.1.max(f - tl.0), tl.2.max(tl.0 - f));
        }
        let m = &self.radio.mix;
        if (x >= 1. || self.eng.p[0].now() >= m.end) && !m.swapped {
            self.mix_hand();
        } else if x >= 1. {
            self.mix_drop("done");
        }
    }

    /// The mix's hand-over: the song going out ended (its timeline full), the app on to the next — mix_step, or the
    /// engine's word that it ended, whichever comes first.
    pub(crate) fn mix_hand(&mut self) {
        self.trouble = 0; // (it played to its end: main.rs)
        let (t, d) = self.clock();
        let (f, tl) = (t / d.max(0.01), self.radio.mix.tl);
        let tl = (f, tl.1.max(f - tl.0), tl.2.max(tl.0 - f));
        self.note(format!("mix hands over | timeline {:.4} | biggest step {:.2} s | back {:.2} s", tl.0, tl.1 * d, tl.2 * d));
        self.media_box_at(t, d); // (Windows' media box full too, as the next takes over)
        self.next(true); // (its end, nobody's press of Next: the one mixed in taken out of the queue meanwhile, say)
    }

    /// Windows' media box (the engine's smtc.rs) shows the app's own timeline while a mix's song going out is shown
    /// ahead of its sound (mix_shown): told twice a second, on from there by the engine; after, its player's own time.
    pub(crate) fn media_box(&mut self) {
        if self.mix_out() {
            if self.t - self.eng.boxed >= 0.5 {
                let (t, d) = self.clock();
                self.media_box_at(t, d);
            }
        } else if self.eng.boxed > 0. {
            self.eng.boxed = 0.;
            self.eng.send(json!({ "op": "shown" }));
            self.note("media box | its player's own time".into());
        }
    }

    fn media_box_at(&mut self, t: f64, d: f64) {
        self.eng.boxed = self.t.max(1e-6);
        self.eng.send(json!({ "op": "shown", "t": t, "d": d }));
        self.note(format!("media box | {t:.2} / {d:.2}"));
    }

    /// A song's own sound on this PC — a song file, or a found song saved here (an episode plays its own way): its path.
    fn file_of(&self, t: &Track) -> Option<String> {
        Some(t.src.clone()).filter(|s| !s.is_empty()).or_else(|| self.saved_file(t)).filter(|_| t.ep.is_empty())
    }

    /// Where a mix's song going out shows itself (clock): on at its own pace, and whatever the mix leaves out after it
    /// (a silent ending) taken up as the mix goes — its timeline full the moment the next takes over, never a jump.
    pub(crate) fn mix_shown(&self, t: f64, d: f64) -> f64 {
        let m = &self.radio.mix;
        // (its sound late — a stream waiting, frames run late —: shown on by the app's own time, so it's full as the mix's time
        // is up and hands over)
        if m.on && !m.swapped && m.fade > 0. { shown(t, m.end - m.fade + (self.t - m.t0), d, m.end, m.fade) } else { t }
    }

    /// A mix under way, the song going out still the app's own.
    pub(crate) fn mix_out(&self) -> bool {
        self.radio.mix.on && !self.radio.mix.swapped
    }

    /// A mix under way (Smooth mix crossing into the next song: mood.rs's End of song takes its hand-over as the song's end).
    pub(crate) fn mixing(&self) -> bool {
        self.radio.mix.on
    }

    /// The song a mix under way crosses into (mv.rs: its music video looked for ahead).
    pub(crate) fn mix_next(&self) -> Option<&Track> {
        self.radio.mix.next.as_ref().filter(|_| self.radio.mix.on)
    }

    /// How long till that mix hands over to it, in the sound's own time: its timeline is shown running ahead (mix_shown).
    pub(crate) fn mix_left(&self) -> Option<f64> {
        let m = &self.radio.mix;
        (m.on && !m.swapped).then(|| (m.end - self.eng.p[0].now()).min(m.fade - (self.t - m.t0)))
    }

    // the mix let go (index.html: mixAbort): the other player emptied, the song playing at its own volume again
    fn mix_drop(&mut self, why: &str) {
        if self.radio.mix.of.is_empty() {
            return;
        }
        self.note(format!("mix {why}"));
        self.radio.mix = Mix::default();
        self.eng.then(false);
        self.eng.send(json!({ "op": "unmix" })); // (the song playing whole again, over 0.3 s)
        // (paused: the song coming in fades out with it — not cut short)
        if self.playing {
            self.eng.send(json!({ "op": "stop", "id": 1 }));
        } else {
            self.eng.press(1, false);
        }
        self.apply_volume();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // what a scan says of a song's part (scan.rs)
    fn heard(end: f64, fade: f64, last: f64, per: f64, beat: f64, lead: f64) -> Value {
        json!({ "end": end, "fade": fade, "last": last, "rms": 0.2, "per": per, "beat": beat, "conf": 0.8, "lead": lead })
    }

    // a pause while a song's waited for: nothing's left to start it by itself, and where it was is known
    #[test]
    fn a_wait_let_go_starts_nothing_by_itself() {
        let mut s = State { go: Some(false), look: Some((9., Some(0))), again: Some((60., "yt:a".into(), Some(42.))), ..Default::default() };
        assert_eq!(s.let_go(), Some(42.));
        s.again = Some((60., "yt:a".into(), None)); // (about to be passed over: Play tries it once more, from its start)
        assert_eq!(s.let_go(), Some(0.));
        s.wait = Some((1, "yt:a".into(), 7.));
        assert_eq!(s.let_go(), Some(7.));
        assert!(s.go.is_none() && s.look.is_none() && s.again.is_none() && s.wait.is_none() && s.let_go().is_none());
    }

    // the one song there is, tried again soon — while YouTube limits the connection, for an hour and no longer
    #[test]
    fn a_song_is_tried_again_soon() {
        let all = |why: &str| {
            let at = |n: usize| then_of(why, &Failed { row: 1, n, next: false, more: false, answered: true, own: None });
            (0..200).map_while(|n| if let Then::Again(s) = at(n) { Some(s) } else { None }).collect::<Vec<_>>()
        };
        let (refused, line, other) = (all(uploads::REFUSED), all("network: timeout"), all("couldn't load it"));
        assert_eq!((&refused[..5], refused.iter().sum::<u32>()), (&[10, 20, 40, 60, 60][..], 3670));
        assert_eq!((&line[..7], line.iter().sum::<u32>()), (&[3, 5, 10, 20, 40, 60, 60][..], 3678));
        assert_eq!(other, [10, 20, 40, 60, 60]);
        assert!(all(uploads::NONE).is_empty());
    }

    // …and with another to go on to, the music never ends at one that can't be had (28 Dec: a third in a row ended it)
    #[test]
    fn a_song_that_cant_be_had_is_passed_over() {
        let then = |why: &str, row: u32, n: usize| then_of(why, &Failed { row, n, next: true, more: true, answered: true, own: None });
        for why in ["couldn't load it", "wouldn't load", "wouldn't play"] {
            assert_eq!((then(why, 1, 0), then(why, 2, 0)), (Then::On(0), Then::On(0)));
            let waits = (3..9).map(|row| (then(why, row, 0), then(why, row, 1))).collect::<Vec<_>>();
            assert_eq!(waits, [10, 20, 40, 60, 60, 60].map(|s| (Then::Again(s), Then::On(0))));
        }
        assert_eq!((1..10).map(|row| then(uploads::NONE, row, 0)).collect::<Vec<_>>(), [0, 0, 0, 0, 0, 10, 20, 40, 60].map(Then::On));
        // (the list's last: one more try, then Autoplay's next — none of YouTube's: at once)
        let last = |why: &str, n: usize| then_of(why, &Failed { row: 1, n, next: false, more: true, answered: true, own: None });
        assert_eq!((last("couldn't load it", 0), last("couldn't load it", 1), last(uploads::NONE, 0)), (Then::Again(10), Then::On(0), Then::On(0)));
        // (no answer: this song waited for, none gone on to — unless YouTube answers and it still can't be had)
        let line = |n: usize, answered: bool| then_of("network: timeout", &Failed { row: 1, n, next: true, more: true, answered, own: None });
        assert!((0..200).all(|n| !matches!(line(n, false), Then::On(_))));
        assert_eq!((0..4).map(|n| line(n, true)).collect::<Vec<_>>(), [Then::Again(3), Then::Again(5), Then::Again(10), Then::On(0)]);
        // (YouTube limiting the connection: none is gone on to, ever)
        assert!((0..200).all(|n| !matches!(then(uploads::REFUSED, 5, n), Then::On(_))));
    }

    // …but not for ever: every song failing, whatever the reason, it ends by itself at the tenth (Legal, 28 Dec: a list and
    // Autoplay have no end) — an hour at the most where YouTube says wait or nothing answers
    #[test]
    fn a_walk_over_songs_that_cant_be_had_ends() {
        for (next, more) in [(true, true), (true, false), (false, true)] {
            for (why, most) in [("couldn't load it", 25), ("wouldn't load", 25), ("wouldn't play", 25), (uploads::NONE, 10), ("network: timeout", 110), (uploads::REFUSED, 64)] {
                let (mut row, mut n, mut tries, mut secs) = (1, 0, 0, 0);
                loop {
                    tries += 1;
                    assert!(tries <= most && secs < 4600, "{why}: song {row}, {tries} tries, {secs} s");
                    match then_of(why, &Failed { row, n, next, more, answered: true, own: None }) {
                        Then::Again(s) => (n, secs) = (n + 1, secs + s),
                        Then::On(s) => (row, n, secs) = (row + 1, 0, secs + s),
                        Then::Stop => break,
                    }
                }
                assert_eq!(row, if why == uploads::REFUSED { 1 } else { ROW }, "{why}");
            }
        }
    }

    // …and an episode's or a station's own host is asked a few times in its hour, not by the hundred: one that gives nothing,
    // and one that breaks off after a quarter of a minute each time
    #[test]
    fn a_small_host_is_asked_less_and_less_often() {
        // (in an hour: how often it's tried, and whether it's given up then — the tries, and their hour, forgotten after ten
        // seconds of sound: radio_tick)
        let tries = |plays: f64| {
            let (mut n, mut waits, mut secs, mut since) = (0, 0, 0., 0.);
            while secs < 3600. {
                let o = Own { near: plays > 1., secs: secs - since, waits, told: 0 };
                let Then::Again(s) = then_of("network: timeout", &Failed { row: 1, n, own: Some(o), ..Default::default() }) else { panic!("given up at {secs} s") };
                assert!(s <= if plays > 1. || secs - since < 600. { 60 } else { 480 });
                (n, waits, secs) = (n + 1, waits + 1, secs + s as f64 + plays);
                if plays > 10. {
                    (n, since) = (0, secs);
                }
            }
            (waits, matches!(then_of("network: timeout", &Failed { row: 1, n, own: Some(Own { near: plays > 1., secs: secs - since, waits, told: 0 }), ..Default::default() }), Then::Stop))
        };
        assert_eq!((tries(0.), tries(15.)), ((21, true), (51, false)));
        // (it says when to come back: not sooner — a long one in steps)
        let told = |told: u32| then_of("network: timeout", &Failed { own: Some(Own { told, ..Default::default() }), ..Default::default() });
        assert_eq!((told(20), told(1800)), (Then::Again(20), Then::Again(480)));
        // (one that broke off eight times in a row, and gives nothing this once: by the tries since its last sound)
        assert_eq!(then_of("network: timeout", &Failed { n: 1, own: Some(Own { waits: 9, ..Default::default() }), ..Default::default() }), Then::Again(6));
        // (what the next song is asked for by in YouTube's rest: this one's last 20 s, and no part of it going round)
        assert!(ending(81., 100., false) && !ending(79., 100., false) && !ending(81., 100., true) && !ending(5., 0., false));
    }

    #[test]
    fn with_no_plan_the_songs_still_cross_over_what_is_left() {
        assert_eq!(cross_len(30.), FADE);
        assert!((cross_len(4.3) - 4.2).abs() < 1e-9);
        assert_eq!(cross_len(0.2), 0.5);
    }

    #[test]
    fn the_song_going_out_shows_full_as_the_mix_ends() {
        // (a 200 s song whose mix ends at 190 over 8 s: its own pace till the mix, then on to 200 by 190, never back)
        let mut last = 0.;
        for i in 0..=1900 {
            let t = i as f64 / 10.;
            let s = shown(t, 0., 200., 190., 8.);
            assert!(s >= last && s - last <= 0.1 * (1. + 10. / 8.) + 1e-9, "{t} {s} {last}");
            last = s;
        }
        assert!((shown(190., 0., 200., 190., 8.) - 200.).abs() < 1e-9 && shown(100., 0., 200., 190., 8.) == 100.);
        // (its sound late, 3 s behind the app's time as the mix's time is up: shown by the app's time, full)
        assert_eq!(shown(187., 190., 200., 190., 8.), 200.);
        assert_eq!(shown(185., 184., 200., 190., 8.), shown(185., 0., 200., 190., 8.)); // (on time: by its sound)
        // (one whose mix ends at its very end: shown as it is)
        assert_eq!(shown(198., 0., 200., 200., 8.), 198.);
    }

    #[test]
    fn the_mix_follows_the_songs_own_ending_and_beat() {
        // fades out by itself over 10 s, ends in silence at 200: crossed over its own fade, the incoming past its silent start
        let p = mix_plan(&heard(200., 190., 0.01, 0.5, 199.8, 0.), &heard(0., 0., 0.2, 0.5, 1.3, 1.3), 170., 215.).unwrap();
        assert!(p.keep && (p.len - 10.).abs() < 0.3 && (p.lead - 1.26).abs() < 1e-9, "{p:?}");
        // (the incoming's beat nearest the mix's middle — its 6.3 s — falls on a beat of the outgoing's, those of 199.8 + n/2)
        assert!(p.beat, "{p:?}");
        let mid = p.target + 6.3 - p.lead;
        let off = (mid - 199.8).rem_euclid(0.5);
        assert!(off < 0.01 || off > 0.49, "{off} {p:?}");
        // one that stops short at full level: 5 s; tempos far apart: no beat; a silent one: the usual way
        let q = mix_plan(&heard(200., 200., 0.2, 0.5, 199.8, 0.), &heard(0., 0., 0.2, 0.4, 1.3, 0.), 170., 200.).unwrap();
        assert!(!q.keep && !q.beat && (q.len - 5.).abs() < 0.01 && (q.target - 195.).abs() < 1e-9, "{q:?}");
        let mut quiet = heard(0., 0., 0., 0., 0., 0.);
        quiet["silent"] = json!(true);
        assert!(mix_plan(&heard(200., 190., 0.01, 0.5, 199.8, 0.), &quiet, 170., 215.).is_none());
    }


    // song n of a made-up catalogue: nine artists, thirteen albums
    fn c(n: usize) -> Cand {
        Cand { id: format!("v{n:010}"), title: format!("Song {n}"), artist: format!("Artist {}", n % 9), album: format!("Album {}", n % 13), year: 2015 + (n % 9) as u32, dur: 200., kind: "ATV".into(), ..Default::default() }
    }
    fn key(n: usize) -> String {
        search::song_key(&c(n).track())
    }

    #[test]
    fn the_names_are_read_as_the_page_reads_them() {
        assert_eq!(art_key("Néon & the 808s feat. Somebody"), "neon");
        assert_eq!(arts_of("A Song (feat. Third One & A Fourth)", "First One, Second ft. Fifth"), ["first one", "second", "fifth", "third one", "a fourth"]);
        assert_eq!(arts_of("A Song [Live] (ft. X and Y)", "Z"), ["z", "x", "y"]);
        assert!(is_count("1.2M views") && is_count("12,345 plays") && is_count("3 K views") && !is_count("Album views") && !is_count("1989") && !is_count("Views"));
        assert!(video_said("Song Full Video | Film | Cast") && video_said("A Lyrical Song") && video_said("Song (Official Music Video)") && !video_said("A|B") && !video_said("Video Games"));
        assert_eq!([pick_at(5, 0.), pick_at(5, 0.59), pick_at(5, 0.6), pick_at(5, 0.84), pick_at(5, 0.85), pick_at(2, 0.99), pick_at(1, 0.7)], [0, 0, 1, 1, 2, 1, 0]);
        for _ in 0..50 {
            assert!((0. ..1.).contains(&chance()));
        }
    }

    #[test]
    fn a_radio_is_read_from_youtube_musics_next() {
        let item = |id: &str, title: &str, by: &[&str], len: &str, kind: &str| {
            json!({ "playlistPanelVideoRenderer": { "title": { "runs": [{ "text": title }] }, "longBylineText": { "runs": by.iter().map(|t| json!({ "text": t })).collect::<Vec<_>>() },
                "thumbnail": { "thumbnails": [{ "url": format!("https://lh3.googleusercontent.com/{id}=w60-h60-l90-rj") }, { "url": format!("https://lh3.googleusercontent.com/{id}=w120-h120-l90-rj") }] },
                "lengthText": { "runs": [{ "text": len }] }, "videoId": id,
                "navigationEndpoint": { "watchEndpoint": { "videoId": id, "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": kind } } } } } })
        };
        let j = json!({ "contents": { "singleColumnMusicWatchNextResultsRenderer": { "tabbedRenderer": { "watchNextTabbedResultsRenderer": { "tabs": [{ "tabRenderer": { "content": { "musicQueueRenderer": { "content": { "playlistPanelRenderer": { "contents": [
            item("seed0000001", "The Song", &["An Artist", " • ", "Its Album", " • ", "2019"], "3:35", "MUSIC_VIDEO_TYPE_ATV"),
            item("other000001", "Another (feat. Someone)", &["Someone Else", " & ", "A Friend", " • ", "Their Album", " • ", "2021"], "4:01", "MUSIC_VIDEO_TYPE_ATV"),
            item("video000001", "A Video", &["A Band", " • ", "1.2M views", " • ", "34K likes"], "1:05:10", "MUSIC_VIDEO_TYPE_OMV"),
            item("other000001", "Another, again", &["Someone Else"], "4:01", "MUSIC_VIDEO_TYPE_ATV"),
            item("nolength001", "No length", &["Nobody"], "", ""),
        ] } } } } } }] } } } } });
        // the song itself is left out (its year kept), an upload is there once, one with no length isn't
        let (list, year) = read_radio(&j, "seed0000001");
        assert_eq!(year, 2019);
        assert_eq!(list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["other000001", "video000001"]);
        assert_eq!(list[0], Cand { id: "other000001".into(), title: "Another (feat. Someone)".into(), artist: "Someone Else & A Friend".into(), album: "Their Album".into(), year: 2021, dur: 241., art: "https://lh3.googleusercontent.com/other000001=w544-h544-l90-rj".into(), kind: "ATV".into(), lib: None, fav: false });
        // (a video's views aren't an album's name)
        assert_eq!((list[1].album.as_str(), list[1].year, list[1].dur, list[1].kind.as_str()), ("", 0, 3910., "OMV"));
        assert_eq!(list[0].track().id, "yt:other000001");
        assert_eq!((list[1].track().yt.as_str(), list[1].track().album.as_str()), ("video000001", "YouTube Music"));
    }

    #[test]
    fn the_next_song_is_one_not_heard_and_never_the_song_itself() {
        let me = c(0).track();
        // its radio as it comes, with what must never be picked from it: the song itself, one too short, one too long
        let mut list: Vec<Cand> = (0..12).map(c).collect();
        list.push(Cand { dur: 45., ..c(30) });
        list.push(Cand { dur: 900., ..c(31) });
        list.insert(1, Cand { title: "Song 40 (Remix)".into(), ..c(40) });
        let mem = Mem { heard: vec![key(3)], ..Default::default() };
        let (nope, cold, years) = (HashSet::from([key(4)]), HashMap::new(), HashMap::new());
        let (before, up) = (c(5).track(), [c(6).track()]);
        let look = Look { played: &[&before, &me], up_next: &up, mem: &mem, nope: &nope, cold: &cold, origin: Some(&me), years: &years, liked: &[], fam_w: 1. };
        let got = rank(&look, &me, &[list.clone()], None, 80);
        let ids: Vec<String> = got.iter().map(|x| x.id.clone()).collect();
        // not: itself (0), heard lately (3), turned down (4), played before it (5), added by hand (6), 45 s, 15 min
        for n in [0, 3, 4, 5, 6, 30, 31] {
            assert!(!ids.contains(&c(n).id), "song {n} came back");
        }
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
        assert_eq!(ids.len(), 8);
        // as the radio has them — but a remix of something after an original falls behind, and the artist of the
        // song playing (9: the same one again) comes last of all
        assert_eq!(ids[0], c(1).id);
        assert!(ids.iter().position(|x| *x == c(40).id) > ids.iter().position(|x| *x == c(11).id));
        assert_eq!(ids.last(), Some(&c(9).id));
        // an artist turned down this listening, and one skipped early before: behind the others
        let cold = HashMap::from([(art_key(&c(1).artist), -5.)]);
        let mem = Mem { heard: vec![key(3)], taste: HashMap::from([(art_key(&c(2).artist), -6.)]) };
        let got = rank(&Look { mem: &mem, cold: &cold, ..look }, &me, &[list.clone()], None, 80);
        assert_eq!(got[0].id, c(7).id);
        // in the radios of the songs before it too: ahead; in the chosen song's: ahead of one before it in this radio
        let place = |got: &[Cand], n: usize| got.iter().position(|x| x.id == c(n).id).unwrap();
        let got = rank(&look, &me, &[list.clone(), vec![c(10)], vec![c(10)], vec![c(10)]], Some(&[c(8)]), 80);
        assert!(place(&got, 10) == 0 && place(&got, 8) < place(&got, 7));
        // songs they love: one of theirs by an artist of the radio, though not in it, as their library has it — and
        // one that is in it, marked; both ahead of the rest. Right after another of theirs: none of that
        let liked = [Track { id: "77".into(), ..c(19).track() }, c(7).track()];
        let got = rank(&Look { liked: &liked, ..look }, &me, &[list.clone()], None, 80);
        assert_eq!(got[0].lib.as_ref().map(|t| t.id.as_str()), Some("77"));
        assert!(place(&got, 7) == 1 && got[1].fav && got[1].lib.is_none());
        let got = rank(&Look { liked: &liked, fam_w: 0., ..look }, &me, &[list.clone()], None, 80);
        assert!(got[0].id == c(1).id && !got.iter().any(|x| x.lib.is_some()));
        // all of it heard lately: still something — but never what this listening has played
        let mem = Mem { heard: list.iter().map(|c| search::song_key(&c.track())).collect(), ..Default::default() };
        assert!(rank(&Look { mem: &mem, ..look }, &me, &[list.clone()], None, 80).is_empty());
        let got = rank(&Look { mem: &mem, ..look }, &me, &[list], None, 0);
        assert!(!got.is_empty() && got.iter().all(|x| ![c(0).id, c(4).id, c(5).id, c(6).id].contains(&x.id)));
    }

    #[test]
    fn a_list_of_picks_is_spread_out() {
        // ranked with one artist's five songs first, then four others' — two of them loved: each time by none of the last three
        // artists, a loved one never within two of another, whatever the chance says; and nothing but that artist left: theirs
        for r in [0., 0.7, 0.99] {
            let by = |a: &str, n: usize, fav: bool| Cand { id: format!("{a}{n}"), title: format!("Song {a}{n}"), artist: a.into(), fav, ..Default::default() };
            let mut ranked: Vec<Cand> = (0..5).map(|n| by("One", n, false)).chain((0..3).flat_map(|n| [by("Two", n, n < 2), by("Three", n, n < 2), by("Four", n, false), by("Five", n, false)])).collect();
            let mut list = vec![(vec!["one".to_string()], false)];
            for n in 0..13 {
                let c = ranked.remove(next_fit(&ranked, &list, r));
                let a = arts_of(&c.title, &c.artist);
                assert!(n > 8 || !list.iter().rev().take(3).any(|x| x.0 == a), "{n}: {a:?} after {list:?}");
                assert!(n > 8 || !c.fav || !list.iter().rev().take(2).any(|x| x.1), "{n}: two loved ones near each other");
                list.push((a, c.fav));
            }
            assert_eq!(next_fit(&[by("One", 9, false)], &[(vec!["one".into()], false)], r), 0);
        }
    }

    #[test]
    fn a_row_of_stations_never_plays_a_song_twice() {
        // 300 songs, each one's radio the 25 after it: forty songs on from the first, each picked from the last one's
        // radio as Autoplay picks (one of the best three), nothing has played twice and none follows its own artist
        let radio_of = |n: usize| -> Vec<Cand> { (1..=25).map(|k| c((n + k) % 300)).collect() };
        let (mut at, mut queue, mut mem) = (0, vec![c(0).track()], Mem { heard: vec![key(0)], ..Default::default() });
        let (nope, cold, years) = (HashSet::new(), HashMap::new(), HashMap::new());
        for step in 0..40 {
            let rf = queue.last().unwrap().clone();
            let ranked = rank(&Look { played: &queue.iter().collect::<Vec<_>>(), up_next: &[], mem: &mem, nope: &nope, cold: &cold, origin: Some(&queue[0]), years: &years, liked: &[], fam_w: 1. }, &rf, &[radio_of(at)], None, 80);
            let pick = &ranked[pick_at(ranked.len(), [0.1, 0.7, 0.9][step % 3])];
            let t = pick.track();
            assert!(queue.iter().all(|q| search::song_key(q) != search::song_key(&t)), "{} played twice", t.title);
            assert_ne!(art_key(&t.artist), art_key(&rf.artist));
            at = pick.id[1..].parse().unwrap();
            mem.heard.insert(0, search::song_key(&t));
            queue.push(t);
        }
    }
}
