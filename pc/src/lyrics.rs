// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The lyrics: where they come from (fetch.rs: EndVerse, as the page has it), read and timed (timing.rs), and the stage's
// lines and words. This file is that part's own — its presses, what its threads say back, what it remembers, and the
// places the rest of the app calls (main.rs, screen.rs, pages.rs, settings.rs, find.rs, cover.rs).
pub(crate) mod anim;
mod ep;
mod fetch;
mod listen;
mod words;
mod stage;
mod timing;
#[cfg(windows)]
pub(crate) use timing::LEAD; // (the overlay's Echo: its line comes in this long before its first word)

/// The background behind Lyrics animation's Soul (lyrics/anim/soul.rs): never one to pick.
pub const SOUL: &str = anim::soul::SCENE;

use crate::model::Track;
use crate::screen::Cx;
use crate::search::Yt;
use crate::{net, App};
use eframe::egui;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};
use timing::{Line, Row, Sec};

/// What a press of this part's does: Act::Lyrics(..) in a screen's `acts`, done in lyrics_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// A row of the song map pressed: the song from there, a moment before its first line.
    Seek(f64),
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Lyrics(..))` (then `ctx.request_repaint()`), taken in lyrics_msg.
pub enum Msg {
    /// A song's lyrics found: which ask they answer, what was found, and whether it's the early answer (the open
    /// database's own exact match, shown before the word timing is in).
    Got(u64, Arc<Lyr>, bool),
    /// Whether a song has lyrics, for its row's mark (lyrics_mark): its id, and "synced", "plain" or "none" — "" when
    /// the database didn't answer.
    Mark(String, &'static str),
    /// Plain lyrics timed by listening: the voice pack's answer (lyrics/listen.rs).
    Timed(listen::Done),
    /// A song's lines timed by the word: the voice pack's answer (lyrics/words.rs).
    Worded(words::Done),
}

/// What it remembers while the app runs: App.lyrics.
#[derive(Default)]
pub struct State {
    song: String,           // (whose lyrics these are: the song's id)
    load: u64,              // (which ask: an answer for an earlier song is dropped)
    now: Arc<AtomicU64>,    // (the same, for the threads: one asking again leaves off once another song plays)
    asking: bool,           // (the lyrics being found)
    lyr: Option<Arc<Lyr>>,  // (what was found)
    of: u64,                // (…for which ask: the song before's stay on the stage till this one's are in)
    kept: HashMap<String, Arc<Lyr>>, // (each song's found lyrics, for this run: a song played again has them at once)
    got: f64,               // (when they came: the song map fades in)
    skip: Option<String>,   // (a song with no timed words whose words were asked for all the same: V, the bar's cover)
    on: (Shows, u64, usize, Option<usize>), // (what the stage shows — which song's, which lyrics, which line: its entrance plays when it changes)
    since: f64,
    whole: bool,            // (that line is made for the whole screen, a phone's controls gone: whole())
    map_y: f32,             // (the song map, scrolled)
    sheet_y: f32,           // (the words not timed to the song, scrolled; the wheel last on them)
    wheel_at: f64,
    // (whether a song has lyrics, for its row, by its id: "synced", "plain", "none" with when that came; "" waiting its
    // turn or being asked, "?" no answer — with when its row was last drawn. The rows waiting, the latest shown last,
    // with their upload's title; how many are being asked; the times rows were last drawn: the frame before, this one)
    marks: HashMap<String, (&'static str, f64)>,
    knew: HashMap<String, f64>, // (those asked again that had words alone: their mark stays meanwhile, and since when)
    wait: Vec<(Track, String)>,
    marking: usize,
    drawn: (f64, f64),
    rests: (bool, bool),    // (the database, a word-timing site, left alone after it said no: no row asks it — woken: over, as of this pass)
    woken: bool,
    anim: anim::State,      // (Settings › Lyrics animation: the look's own, frame to frame — lyrics/anim.rs)
    soul: (f64, (u64, f32, f32)), // (its Soul's light, as last asked: soul_moved)
    plays: Option<mpsc::Sender<Plays>>, // (the thread finding the song's lyrics, waiting to be told what plays)
    told: Option<Told>,                 // (what plays, once its sound is found: for the status line)
    words: words::State,    // (their words timed too — lyrics/words.rs)
    listen: listen::State,  // (plain lyrics timed by listening — lyrics/listen.rs)
    top: u64,               // (the last ask's number: the song's, or the next one's asked ahead)
    ahead: Option<Ahead>,   // (the next song's lyrics, found as it's readied: lyrics_ahead)
}

/// The song that's really next, its lyrics found ahead (lyrics_ahead): whose, from which sound (sound_of), which ask, the
/// ask's own "still wanted", what came (all of it, and surely: done), and what plays of it.
struct Ahead {
    song: String,
    title: String,
    sound: String,
    load: u64,
    now: Arc<AtomicU64>,
    lyr: Option<Arc<Lyr>>,
    done: bool,
    told: Told,
}

// the sound a song's lyrics were found for: its upload, or its address (Audius's); "" its own file or copy saved here
fn sound_of(r: Option<&crate::uploads::Ready>) -> String {
    r.map_or(String::new(), |r| if r.vid.is_empty() { r.url.clone() } else { r.vid.clone() })
}

// The song's lyrics as they're now had put on the stage. The same song's again (its words' times in, or lined up better):
// what shows the same goes on, not over again — the intro with the same first words, the sheet with the same ones, the song
// map with the same rows.
fn put(st: &mut State, l: Arc<Lyr>, at: f64) {
    let was = st.lyr.as_ref().filter(|_| st.of == st.load);
    if !was.is_some_and(|w| w.rows.iter().map(|r| (&r.name, &r.tag)).eq(l.rows.iter().map(|r| (&r.name, &r.tag)))) {
        st.got = at; // (the song map fades in)
    }
    if let Some(w) = was.filter(|w| (st.on.1, st.on.2, st.on.3) == (st.load, Arc::as_ptr(w) as usize, None)) {
        let n = if st.on.0 == Shows::Lines { 1 } else { usize::MAX };
        if w.lines.iter().take(n).map(|x| &x.text).eq(l.lines.iter().take(n).map(|x| &x.text)) {
            st.on.2 = Arc::as_ptr(&l) as usize;
        }
    }
    (st.lyr, st.of) = (Some(l), st.load);
}

// a song's found lyrics kept for this run (lyrics_msg)
fn keep_lyr(st: &mut State, id: String, lyr: Arc<Lyr>) {
    // ponytail: all of them let go at 200 songs, not the oldest first; a list in order when it matters
    if st.kept.len() >= 200 {
        st.kept.clear();
    }
    st.kept.insert(id, lyr);
}

/// What plays of a song, once its sound is found — the page's lyrics(playing, vid, others): the length that plays (that
/// upload is the lyrics' clock; 0: not known), the upload that plays (YouTube Music's lyrics of
/// it), and the song's other uploads found (its twin's).
#[derive(Default)]
struct Plays {
    len: f64,
    vid: Option<Yt>,
    others: Vec<Yt>,
}

/// The same, for the status line: played from the copy saved here, and the length of the upload that streams (how far
/// it runs from the lyrics' own: 0, none).
#[derive(Clone, Copy)]
struct Told {
    saved: bool,
    len: f64,
}

/// What the stage shows of the song (Settings › Show at Lyrics).
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Shows {
    /// Its cover by itself: no timed words (the page's autoCover), none asked for.
    #[default]
    Cover,
    Loading,
    /// No words, and why (asked for all the same).
    Message,
    /// Words not timed to the song, to read along.
    Sheet,
    /// The timed lines, the one being sung large (before the first: the intro).
    Lines,
    /// Talk — a podcast's episode, a book's chapter, a concert's song: what it is, its name, what it's about (lyrics/ep.rs).
    Episode,
}

const NONE: &str = "no lyrics found for this one";
const OFFLINE: &str = "you're offline: no lyrics till you're back";
const BUSY_LAST: &str = "the lyrics site is busy: play it again in a while";
// Settings › Lyrics size's names from before (the page's LSIZE), as Customize's sizes (knobs/lyrics.rs) — the tests' log
// keeps them (Extra small's 62 %, off the slider's steps: lyrics_size); Lyrics alignment, as the page keeps it
const SIZES: [(&str, &str); 3] = [("Small", "80"), ("Normal", "100"), ("Large", "125")];
const ALIGNS: [(&str, f32); 3] = [("Left", 0.), ("Center", 0.5), ("Right", 1.)];

/// A song's words as the stage has them (the page's setLines): its lines (the timed ones in the order they're sung, or
/// plain ones), whether they're timed, and by the word anywhere, what kind they are, whose, what's said when there are
/// none, the pace its words are sung at, its sections and the song map's rows; who provides them (shown with them) and
/// the length they were timed to; how far listening moved them to fit the song (None: not listened to yet: words.rs).
#[derive(Clone)]
pub struct Lyr {
    pub lines: Vec<Line>,
    pub synced: bool,
    pub words: bool,
    pub kind: String,
    pub src: String,
    pub note: &'static str,
    pub pace: f64,
    pub secs: Vec<Sec>,
    pub rows: Vec<Row>,
    keep: bool, // (an answer, not a failure: kept for the song)
    credit: String,
    dur: f64,
    shift: OnceLock<f64>,
}

impl Lyr {
    // refs: YouTube Music's timing of the same recording, to line timed lines up to (timing::align_to)
    #[allow(clippy::too_many_arguments)]
    fn new(raw: &str, yrc: bool, guide: &str, kind: &str, src: &str, note: &'static str, keep: bool, refs: &[(f64, String)]) -> Lyr {
        let parsed = if yrc { timing::merge_timed(timing::parse_yrc(raw, guide), guide) } else { timing::parse_lyrics(raw) };
        let synced = parsed.iter().any(Line::timed);
        let mut lines: Vec<Line> = parsed.into_iter().filter(|l| if synced { l.timed() } else { !l.text.is_empty() }).collect();
        if synced && !refs.is_empty() {
            timing::align_to(&mut lines, refs);
        }
        let secs = if synced { timing::label_sections(&mut lines) } else { Vec::new() };
        let rows = if synced && !lines.is_empty() { timing::map_rows(&lines, &secs) } else { Vec::new() };
        Lyr { pace: timing::pace_of(&lines), words: lines.iter().any(|l| !l.words.is_empty()), synced, secs, rows, lines, kind: kind.into(), src: src.into(), note, keep, credit: String::new(), dur: 0., shift: OnceLock::new() }
    }

    // the same lyrics, each line `by[i]` seconds later (< 0: sooner), its words with it, as listening found them to fit
    // the song (words.rs: the whole mix, or where the voice alone comes in); the first line's move counted as their shift
    // (ident stays theirs)
    fn moved(&self, by: &[f64]) -> Lyr {
        let mut l = self.clone();
        for (x, &by) in l.lines.iter_mut().zip(by) {
            (x.t, x.end) = (x.t + by, x.end + by);
            for w in x.words.iter_mut().chain(&mut x.bg) {
                (w.t, w.e) = (w.t + by, w.e + by);
            }
        }
        l.rows = timing::map_rows(&l.lines, &l.secs);
        l.shift = OnceLock::from(self.shift() + by.first().copied().unwrap_or(0.));
        l
    }

    fn shift(&self) -> f64 {
        self.shift.get().copied().unwrap_or(0.)
    }

    // these lyrics told apart from others for the song: how many lines, and where the first starts by their own timing
    // (hundredths of a second)
    fn ident(&self) -> (usize, i64) {
        (self.lines.len(), self.lines.first().map_or(0, |l| ((l.t - self.shift()) * 100.).round() as i64))
    }

    // nothing found, surely: no answer that failed
    fn none(&self) -> bool {
        self.lines.is_empty() && self.note == NONE
    }

    // what was picked; last: asked again already (a busy site then says so)
    fn of(p: &fetch::Pick, last: bool) -> Lyr {
        let note = if p.instrumental {
            "an instrumental: no words to sing along to"
        } else if p.unsure && p.raw.is_empty() {
            if p.kind == "lyrics offline" {
                OFFLINE
            } else if last {
                BUSY_LAST
            } else {
                "the lyrics site is busy: trying again in a moment"
            }
        } else {
            NONE
        };
        let mut l = Lyr::new(&with_extra(&p.raw, &p.extra), p.yrc, &p.guide, p.kind, &p.src, note, !p.unsure && !p.retry && (!p.raw.is_empty() || p.instrumental), &p.refs);
        (l.credit, l.dur) = (p.credit.clone(), p.dur);
        l
    }
}

// YouTube Music's lyrics of the upload that plays (and of its twin), asked on a thread of their own the moment it's
// known; waited for 5 s at most, so they never hold the lyrics up for long (the page's lyricsFor) → the lyrics, and the
// upload they're of (none in time, or no answer: none — and whether that's so). `ahead`: nobody waits for them (net.rs), and
// with no turn to spare at that moment they're left to the song's own start
fn theirs(p: &Plays, ahead: bool) -> impl FnOnce() -> (fetch::Listed, Option<Yt>, bool) {
    let (tx, rx) = mpsc::channel();
    let none = p.vid.is_none();
    if let Some(v) = p.vid.clone() {
        let (others, len) = (p.others.clone(), p.len);
        std::thread::spawn(move || {
            let ask = || fetch::listed_for(&v, &others, len);
            let _ = tx.send(if !ahead { ask() } else if net::idle() { net::behind(ask) } else { Err(String::new()) });
        });
    }
    let until = Instant::now() + Duration::from_secs(5);
    move || match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
        Ok(Ok((l, by))) => (l, Some(by), true),
        _ => (fetch::Listed::default(), None, none),
    }
}

// A song's lyrics looked for (on a thread of their own): the open database by its name and the word timing at once, as
// the song starts; then, told what plays once its sound is found (lyrics_tick), YouTube Music's lyrics of that upload.
// The database's own exact match shown as soon as it's in, when it's timed to the length that plays (or that isn't
// known), and its words' times as soon as they are; the whole answer when everything is
// — for that length (the database asked again with it, when its lyrics were timed to a recording more than 2 s off),
// checked against YouTube Music's. The database busy or out of reach (or busy while another source stood in for it):
// asked once more 6 s later, shown if found then. `ahead`: for the next song — not the whole answer if YouTube Music's
// couldn't be had. `up`: its stream's still being looked for (what's known of its uploads): the page of the best one that
// says where YouTube Music's lyrics of it are is asked now, and not once the stream's found.
#[allow(clippy::too_many_arguments)]
fn ask(t: Track, upload: String, load: u64, now: Arc<AtomicU64>, plays: mpsc::Receiver<Plays>, ahead: bool, up: Option<Vec<Yt>>, tx: mpsc::Sender<crate::Msg>, ctx: egui::Context) {
    let (first, spare) = (Arc::new(OnceLock::new()), Arc::new(AtomicBool::new(false)));
    if let Some(up) = up {
        let (t, now, first) = (t.clone(), now.clone(), first.clone());
        std::thread::spawn(move || {
            let v = net::front(|| crate::uploads::videos_for(&t, &up)).unwrap_or_default();
            if let Some(v) = v.first().filter(|v| now.load(Ordering::Relaxed) == load && first.set(v.id.clone()).is_ok()) {
                let _ = fetch::tab(&v.id);
            }
        });
    }
    let send = |l: Lyr, early: bool| {
        let _ = tx.send(crate::Msg::Lyrics(Msg::Got(load, Arc::new(l), early)));
        ctx.request_repaint();
    };
    let again = || {
        std::thread::sleep(Duration::from_secs(6));
        now.load(Ordering::Relaxed) == load // (no other song since)
    };
    let (a, n, d) = (t.artist.as_str(), t.title.as_str(), t.dur);
    let alts = fetch::alts(n, a, &upload);
    let theirs = |p: &Plays| {
        spare.store(!ahead && to_spare(&first, p.vid.as_ref()), Ordering::Relaxed);
        theirs(p, ahead)
    };
    look(&t, &upload, &alts, plays, ahead, |d| fetch::by_name(a, n, d, &alts, 15), || fetch::words(a, n, d, &spare), theirs, again, send);
}

// Whether the song may still have a request that turns out not to be needed (one at most), what plays now known: yes, unless
// the page asked for as it began (`first`) is another upload's. Not asked yet: it isn't any more.
fn to_spare(first: &OnceLock<String>, plays: Option<&Yt>) -> bool {
    let id = first.get_or_init(String::new);
    id.is_empty() || plays.is_some_and(|v| v.id == *id)
}

// ask's own order, whoever answers (the tests' answers come in any)
#[allow(clippy::too_many_arguments)]
fn look<L: FnOnce() -> (fetch::Listed, Option<Yt>, bool)>(
    t: &Track, upload: &str, alts: &[String], plays: mpsc::Receiver<Plays>, ahead: bool,
    by_name: impl Fn(f64) -> fetch::Found + Sync, words: impl Fn() -> Option<fetch::Timed> + Sync, theirs: impl Fn(&Plays) -> L, again: impl Fn() -> bool, send: impl Fn(Lyr, bool),
) {
    let (a, d) = (t.artist.as_str(), t.dur);
    // (the database said "too many requests" to this look, and not till when: not asked again for it)
    let began = Instant::now();
    let no = || net::refused_untold(fetch::LRCLIB, began);
    std::thread::scope(|s| {
        let w = s.spawn(net::as_here(&words));
        let f = s.spawn(net::as_here(|| by_name(d)));
        let Ok(p) = plays.recv() else { return }; // (another song since: let go)
        let listed = theirs(&p);
        // (the song's language, as its names — or the upload that plays — say)
        let upload = p.vid.as_ref().map_or(upload, |v| if v.title.is_empty() { upload } else { v.title.as_str() });
        let want = match crate::uploads::song_lang(t) {
            "" => crate::uploads::tag_lang(upload),
            l => l,
        };
        let f = f.join().unwrap_or_default();
        let certain = f.exact && fetch::has_stamp(&f.raw) && !(p.len > 0. && f.dur > 0. && (p.len - f.dur).abs() > 2.);
        let soon = w.is_finished(); // (their words' times are in already: shown with them, once)
        if certain && !soon {
            send(Lyr::new(&f.raw, false, "", f.kind, &f.src, NONE, false, &[]), true);
        }
        let for_length = |f: fetch::Found| if f.unsure() && no() { f } else { fetch::for_length(f, d, p.len, || by_name(p.len)) };
        let mut found = for_length(f);
        let mut timed = w.join().ok().flatten();
        let ours = fetch::pick(&found, timed.clone(), a, d, p.len, alts, want);
        if certain && (soon && !ours.raw.is_empty() || ours.yrc) {
            send(Lyr { keep: false, ..Lyr::of(&ours, false) }, true);
        }
        let (y, by, sure) = listed();
        let first = fetch::with_listed(ours, &y, by.as_ref(), want);
        send(Lyr::of(&first, false), ahead && (!sure || fetch::words_rest())); // (a site not asked just now: asked as it plays)
        if !(first.unsure && first.raw.is_empty() || first.retry) || !again() {
            return;
        }
        if found.unsure() && !no() {
            found = for_length(by_name(d));
        }
        // (by itself, this time: a word-timing site that has said no isn't asked, by the song's other names neither — pick)
        if timed.is_none() {
            timed = net::behind(&words);
        }
        let (y, by, _) = theirs(&p)();
        let again = fetch::with_listed(net::behind(|| fetch::pick(&found, timed, a, d, p.len, alts, want)), &y, by.as_ref(), want);
        if !(first.retry && (again.retry || again.raw.is_empty())) {
            send(Lyr::of(&again, true), false);
        }
    });
}

// Does a song have lyrics, for its row (the page's lyricsKind): the open database by its name; the word timing when it
// has no timed lines there. No answer from it: "" (asked again when its row is shown anew). Nobody's waiting for it (behind):
// each site asked once, and none that said no.
fn mark(t: Track, upload: String, tx: std::sync::mpsc::Sender<crate::Msg>, ctx: egui::Context) {
    let (a, n, d) = (t.artist.as_str(), t.title.as_str(), t.dur);
    let l = fetch::by_name(a, n, d, &fetch::alts(n, a, &upload), 0);
    let k = if l.unsure() {
        ""
    } else if l.instrumental {
        "none"
    } else if l.kind == "synced lyrics" || fetch::words(a, n, d, &Default::default()).is_some() {
        "synced"
    } else if fetch::words_rest() {
        if l.raw.is_empty() { "" } else { "plain?" } // (they may have it timed: not known, or its words alone till they answer again)
    } else if !l.raw.is_empty() {
        "plain"
    } else {
        "none"
    };
    let _ = tx.send(crate::Msg::Lyrics(Msg::Mark(t.id, k)));
    ctx.request_repaint();
}

/// A song's lines looked for now, on the caller's own thread, once (story.rs: a story of a song that isn't playing, as
/// the page's storyLines asks fetchLyrics): (when, words) — NaN when they aren't timed; none for a pretend song, a file
/// with no artist, or offline.
pub fn lines_now(t: &Track, upload: &str) -> Vec<(f64, String)> {
    if t.id.starts_with("demo:") || t.title.trim().is_empty() || t.artist.trim().is_empty() || !net::on() {
        return Vec::new();
    }
    let (a, n, d) = (t.artist.as_str(), t.title.as_str(), t.dur);
    let alts = fetch::alts(n, a, upload);
    let want = match crate::uploads::song_lang(t) {
        "" => crate::uploads::tag_lang(upload), // (the song's language, as ask finds it)
        l => l,
    };
    let (found, timed) = std::thread::scope(|s| {
        let w = s.spawn(|| fetch::words(a, n, d, &Default::default()));
        (fetch::by_name(a, n, d, &alts, 15), w.join().ok().flatten())
    });
    Lyr::of(&fetch::pick(&found, timed, a, d, d, &alts, want), true).lines.into_iter().map(|l| (l.t, l.text)).collect() // (nothing plays here: the catalogue's length is the one timed to)
}

/// A song's lyrics to keep with it on this device (saved.rs: the page's "with its lyrics"), looked for as when it plays
/// (once, no second try): what lyrics_song reads back, as JSON — Some(None): there are none. None: nobody answered, or the
/// database was busy (something found elsewhere or not): to be asked again.
pub fn to_keep(t: &Track, upload: &str) -> Option<Option<String>> {
    let (a, n, d) = (t.artist.as_str(), t.title.as_str(), t.dur);
    if a.trim().is_empty() || n.trim().is_empty() {
        return Some(None);
    }
    if !net::on() {
        return None;
    }
    let alts = fetch::alts(n, a, upload);
    let want = match crate::uploads::song_lang(t) {
        "" => crate::uploads::tag_lang(upload),
        l => l,
    };
    let (found, timed) = std::thread::scope(|s| {
        let w = s.spawn(net::as_here(|| fetch::words(a, n, d, &Default::default())));
        (fetch::by_name(a, n, d, &alts, if net::unwaited() { 0 } else { 15 }), w.join().ok().flatten())
    });
    let p = fetch::pick(&found, timed, a, d, d, &alts, want); // (its sound still downloading: the catalogue's length is the one timed to)
    (!p.unsure && !p.retry).then(|| (!p.raw.is_empty()).then(|| serde_json::json!({ "raw": p.raw, "yrc": p.yrc, "guide": p.guide, "kind": p.kind, "src": p.src, "extra": p.extra }).to_string()))
}

/// The open lyrics database is left alone just now by all that nobody's waiting for (net.rs).
pub fn rests() -> bool {
    !net::behind(|| net::refused_for(fetch::LRCLIB)).is_zero()
}

/// … and a word-timing site.
pub fn words_rest() -> bool {
    net::behind(fetch::words_rest)
}

// word timing with its translations and backing vocals after it (fetch::ttml_to_yrc's rows: timing::parse_yrc reads them)
fn with_extra(raw: &str, extra: &str) -> String {
    if extra.is_empty() { raw.to_string() } else { format!("{raw}\n{extra}") }
}

// a song's lyrics as to_keep kept them (one kept before translations were: without them, as it always read)
fn kept(v: &serde_json::Value) -> Lyr {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Lyr::new(&with_extra(&s("raw"), &s("extra")), v["yrc"].as_bool().unwrap_or(false), &s("guide"), &s("kind"), &s("src"), NONE, true, &[])
}

/// The upload a found song's stream is of, as the page keys the bar's Sync by it (`netherflow.off.<this>`): YouTube's
/// video, or Audius's track as "au" and its id (the page's 'au' + au.id); "" for any other.
pub fn off_upload(r: &crate::uploads::Ready) -> String {
    if !r.vid.is_empty() {
        return r.vid.clone();
    }
    au_key(&r.url)
}

/// Audius's track in an address as the page keys its Sync: "au" and its id; "" for any other address. Audius's own
/// (…/v1/tracks/<id>/stream, a saved song's: saved.rs) or the app's door's for it, which carries that one encoded.
pub fn au_key(url: &str) -> String {
    let url = url.replace("%2F", "/");
    let id = url.split_once("api.audius.co/v1/tracks/").and_then(|(_, rest)| rest.split('/').next()).unwrap_or("");
    if id.is_empty() { String::new() } else { format!("au{id}") }
}

// the line the lyrics overlay shows at `now` (its place in `ls`): the one being sung — none before the first, `wait`
// seconds after it ended (none: never), and over a break's blank line none at once (`breaks`, Overlay between lines'
// Hide) or still the one sung before it
fn ovl_line(ls: &[Line], now: f64, wait: Option<f64>, breaks: bool) -> Option<usize> {
    let mut i = timing::line_at(ls, now)?;
    let blank = |k: usize| ls[k].text.trim().is_empty();
    while blank(i) && !breaks {
        i = i.checked_sub(1)?;
    }
    let end = ls[i].end;
    (!blank(i) && wait.is_none_or(|w| !(end.is_finite() && now > end + w))).then_some(i)
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn lyrics_start(&mut self) {}

    pub fn lyrics_act(&mut self, _ctx: &egui::Context, a: Act) {
        match a {
            Act::Seek(t) => self.seek(t),
        }
    }

    pub fn lyrics_msg(&mut self, m: Msg) {
        let (load, lyr, early) = match m {
            Msg::Got(load, lyr, early) => (load, lyr, early),
            Msg::Mark(id, k) => {
                self.lyrics.marking -= 1;
                let knew = if k.is_empty() { None } else { self.lyrics.knew.remove(&id) };
                self.lyrics.marks.insert(id, (if k.is_empty() { "?" } else { k }, knew.filter(|_| k.starts_with("plain")).unwrap_or(self.t)));
                return;
            }
            Msg::Timed(d) => return self.lyrics_timed(d),
            Msg::Worded(d) => return self.lyrics_worded(d),
        };
        // (the next song's, asked ahead: for its start — lyrics_song)
        if let Some(a) = self.lyrics.ahead.as_mut().filter(|a| a.load == load) {
            a.done |= !early && (lyr.keep || lyr.none());
            a.lyr = Some(lyr.clone());
            if !early {
                let (said, song) = (format!("lyrics ahead ready {} | {} | {} lines", a.title, lyr.kind, lyr.lines.len()), a.song.clone());
                if lyr.keep {
                    keep_lyr(&mut self.lyrics, song, lyr);
                }
                self.note(said);
            }
            return;
        }
        if load != self.lyrics.load {
            return;
        }
        // (its words' times come while a line's sung: with the whole answer, so that line comes in anew once, not twice)
        let sung = lyr.synced && timing::line_at(&lyr.lines, self.lyrics_now()).is_some();
        let (at, st) = (self.t, &mut self.lyrics);
        if early && sung && st.of == load {
            return;
        }
        if !early {
            st.asking = false;
            if lyr.keep {
                keep_lyr(st, st.song.clone(), lyr.clone());
            }
        }
        put(st, lyr, at);
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it: its lyrics looked for (by its name and
    /// artist: the tests' pretend songs, and a file with no artist, have none), or the ones found for it before.
    pub fn lyrics_song(&mut self, t: &Track, _at: f64) {
        let t = &self.own_names(t); // (a song file with a link read: the song's real name and artist — ownsongs.rs)
        let (at, agreed) = (self.t, self.about_agreed());
        let st = &mut self.lyrics;
        st.top += 1;
        st.load = st.top;
        st.now.store(st.load, Ordering::Relaxed);
        st.song = t.id.clone();
        st.asking = false;
        let was = std::mem::replace(&mut st.got, at);
        (st.plays, st.told) = (None, None); // (a thread waiting to be told what played before: let go)
        // (the song that was readied next, its lyrics found ahead from the same sound: shown with its name, at once. Not
        // all in yet, or not surely: the rest asked for as any song's — what's on its way waited for, not asked twice:
        // fetch.rs's Asked)
        let ahead = st.ahead.take_if(|a| a.song == t.id);
        if let Some(a) = &ahead {
            a.now.store(u64::MAX, Ordering::Relaxed);
        }
        let ahead = ahead.filter(|a| a.sound == sound_of(self.fs.as_ref()));
        if let Some(a) = &ahead {
            let how = if a.done { "ready" } else if a.lyr.is_some() { "first answer" } else { "not in yet" };
            self.note(format!("lyrics ahead shown {} | {how} | at {at:.3}", t.title));
        }
        let known = self.lyrics_known(t);
        let st = &mut self.lyrics;
        let (l, told, done) = ahead.map_or((None, None, false), |a| (a.lyr, Some(a.told), a.done));
        if known.is_some() || done {
            (st.lyr, st.of, st.told) = (known.unwrap_or(l), st.load, told);
            return;
        }
        if l.is_some() {
            (st.lyr, st.of) = (l, st.load);
        }
        // (a file, a link or a media key started it under the terms' sheet: no one's asked anything yet — lyrics_agreed —, and
        // the song before it takes its lyrics along)
        if !agreed {
            st.lyr = st.lyr.take().filter(|_| st.of == st.load);
            return;
        }
        st.asking = true;
        let (told, plays) = mpsc::channel();
        st.plays = Some(told);
        let up = self.uploads.get(&t.id).cloned().unwrap_or_default();
        let upload = up.first().map_or(String::new(), |y| y.title.clone());
        let (song, load, now, tx, ctx) = (t.clone(), st.load, st.now.clone(), self.tx.clone(), self.ctx.clone());
        // (its stream being looked for — not for songs passed by one after another, nor while YouTube limits us)
        let up = (self.status == "● loading" && !net::limited() && at - was > 1.).then_some(up);
        std::thread::spawn(move || ask(song, upload, load, now, plays, false, up, tx, ctx));
    }

    /// The terms agreed to: the lyrics of the song that started under their sheet asked for now.
    pub fn lyrics_agreed(&mut self) {
        let st = &self.lyrics;
        if let Some(c) = self.pl.current.clone().filter(|c| c.id == st.song && !st.asking && st.of != st.load) {
            self.lyrics_song(&c, 0.);
        }
    }

    /// What lyrics a song has without asking (lyrics_song): none for talk, a shared song's cover, the ones found before
    /// or saved with it, none for a pretend song or a file with no artist, offline — or None: they're to be asked.
    fn lyrics_known(&self, t: &Track) -> Option<Option<Arc<Lyr>>> {
        if !t.ep.is_empty() {
            return Some(None); // (talk: no lyrics looked for, as the page's playEpisode — the stage shows it: lyrics/ep.rs)
        }
        // (opened from a YouTube song's link — bridge.rs: the page's shared song —: its cover, no lyrics)
        if self.bridge.shared.contains(&t.id) {
            return Some(Some(Arc::new(Lyr::new("", false, "", "its cover", "", "shared from YouTube: its cover, no lyrics", false, &[]))));
        }
        if let Some(l) = self.lyrics.kept.get(&t.id) {
            return Some(Some(l.clone()));
        }
        if t.id.starts_with("demo:") || t.title.trim().is_empty() || t.artist.trim().is_empty() {
            return Some(Some(Arc::new(Lyr::new("", false, "", "no lyrics found", "", NONE, false, &[]))));
        }
        // (saved on this device with its lyrics — to_keep —: those, internet or not, as the page's playSaved plays them)
        if let Some(v) = crate::saved::kept_lyrics(&t.id).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) {
            return Some(Some(Arc::new(kept(&v))));
        }
        if !net::on() {
            // (saved here without them: said so, as the page's playSaved)
            let (kind, note) = if self.saved_file(t).is_some() { ("lyrics weren't saved", "saved without lyrics") } else { ("lyrics offline", OFFLINE) };
            return Some(Some(Arc::new(Lyr::new("", false, "", kind, "", note, false, &[]))));
        }
        None
    }

    /// The song that's really next, as its stream is found (ahead.rs), or it's readied in the other player (radio.rs:
    /// Smooth mix, an album's next track): its lyrics found ahead, just as lyrics_song finds them, from that sound — so as
    /// it starts its name, cover and lyrics all change at once.
    pub fn lyrics_ahead(&mut self, t: &Track, r: &crate::uploads::Ready) {
        if !self.about_agreed() {
            return; // (a file or a saved song next, under the terms' sheet: asked for as it plays, once they're agreed to)
        }
        let t = &self.own_names(t);
        // (its own file or copy saved here plays as such — main.rs's load_song —, else the stream readied)
        let file = !t.src.is_empty() || self.saved_file(t).filter(|_| t.ep.is_empty()).is_some();
        let sound = sound_of((!file).then_some(r));
        if self.lyrics.ahead.as_ref().is_some_and(|a| a.song == t.id && a.sound == sound) {
            return; // (found already, or being)
        }
        if let Some(a) = self.lyrics.ahead.take() {
            a.now.store(u64::MAX, Ordering::Relaxed); // (one asked before: let go)
        }
        if self.lyrics_known(t).is_some() {
            return;
        }
        let Some((p, told)) = self.plays_of(t, (!file).then_some(r)) else { return };
        let upload = self.uploads.get(&t.id).and_then(|u| u.first()).map_or(String::new(), |y| y.title.clone());
        let st = &mut self.lyrics;
        st.top += 1;
        let (load, now) = (st.top, Arc::new(AtomicU64::new(st.top)));
        st.ahead = Some(Ahead { song: t.id.clone(), title: t.title.clone(), sound, load, now: now.clone(), lyr: None, done: false, told });
        let (tell, plays) = mpsc::channel();
        let _ = tell.send(p);
        self.note(format!("lyrics ahead asked {} | {}", t.title, t.artist));
        let (t, tx, ctx) = (t.clone(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || net::behind(|| ask(t, upload, load, now, plays, true, None, tx, ctx)));
    }

    /// Each frame (main.rs's parts_tick): what plays of the song, once its sound is found — a stream (the full song from
    /// an upload, or from Audius), its own file, or its copy saved here — told to the thread finding its
    /// lyrics (the length they're for, the upload whose YouTube Music lyrics are asked), and kept for the status line.
    /// Nothing playable yet (loading, or none): asked again the next frame.
    pub fn lyrics_tick(&mut self, _ctx: &egui::Context) {
        if self.lyrics.told.is_some() {
            return;
        }
        let Some(t) = self.pl.current.as_ref().filter(|c| c.id == self.lyrics.song) else { return };
        let Some((p, told)) = self.plays_of(t, self.fs.as_ref().or_else(|| self.cast_ready())) else { return };
        self.lyrics.told = Some(told);
        if let Some(tx) = self.lyrics.plays.take() {
            let _ = tx.send(p);
        }
    }

    // what plays of a song (lyrics_tick, lyrics_ahead): its stream r, its own file, or its copy saved here — None: nothing yet
    fn plays_of(&self, t: &Track, r: Option<&crate::uploads::Ready>) -> Option<(Plays, Told)> {
        Some(if let Some(r) = r {
            let others = crate::uploads::found(t, self.uploads.get(&t.id).map_or(&[][..], |v| v));
            if r.vid.is_empty() {
                // (Audius's: YouTube Music's lyrics of the label's upload, for their words, not their timing — an
                // episode's: none)
                let vid = others.first().filter(|_| r.url.contains("api.audius.co")).map(|v| Yt { channel: "Audius".into(), ..v.clone() });
                (Plays { len: r.dur, vid, others }, Told { saved: false, len: 0. })
            } else {
                let mut v = others.iter().find(|v| v.id == r.vid).cloned().unwrap_or_else(|| Yt { id: r.vid.clone(), ..Default::default() });
                if r.dur > 0. {
                    v.dur = r.dur; // (what plays: that upload's own length)
                }
                let len = v.dur;
                (Plays { len, vid: Some(v), others }, Told { saved: false, len })
            }
        } else if !t.src.is_empty() {
            (Plays { len: t.dur, ..Default::default() }, Told { saved: false, len: 0. })
        } else if let Some((vid, len)) = self.saved_upload(t) {
            let vid = (!vid.is_empty()).then(|| Yt { id: vid, ..Default::default() });
            (Plays { len, vid, ..Default::default() }, Told { saved: true, len: 0. })
        } else {
            return None;
        })
    }

    /// The status line as it's shown (screen.rs; the page's playTrack and show): where the song's sound is from, and
    /// once that's found, its lyrics — being found, or what kind they are, who provides them ("by LyricFind"), and how
    /// far the upload that plays runs from the recording they were timed to. A file's own sound, and an episode: as is.
    pub fn lyrics_status(&self) -> String {
        let s = &self.status;
        let (Some(told), Some(cur)) = (self.lyrics.told, self.pl.current.as_ref()) else { return s.clone() };
        if cur.id != self.lyrics.song || !cur.ep.is_empty() {
            return s.clone();
        }
        let source = if told.saved && s.is_empty() { "◆ saved on this device" } else { s.as_str() };
        if source.is_empty() {
            return String::new();
        }
        let Some(l) = self.lyrics_here() else {
            return if self.lyrics.asking && !told.saved { format!("{source} | finding lyrics…") } else { source.to_string() };
        };
        let unsure = (l.kind == "lyrics offline" || l.kind == "lyrics busy") && l.lines.is_empty();
        let kind = if unsure && net::on() {
            (if l.note == BUSY_LAST { "the lyrics site is busy" } else { "lyrics site busy, trying again" }).to_string()
        } else {
            l.kind.clone()
        };
        let by = if l.credit.is_empty() { String::new() } else { format!(" by {}", l.credit) };
        let gap = if told.len > 0. && l.dur > 0. { (told.len - l.dur + 0.5).floor() } else { 0. }; // (rounded as the page rounds)
        let off = if gap.abs() > 3. { format!(" | this upload runs {}s {}, nudge sync if off", gap.abs(), if gap > 0. { "longer" } else { "shorter" }) } else { String::new() };
        format!("{source} | {kind}{by}{off}")
    }

    /// A song's row: whether it has lyrics, a small mark before its second line (the page's .lyb: Lyrics, Unsynced
    /// lyrics, No lyrics) — `at` its left and middle, `ink` the line's colour, `acc` the mood's there. How much room it
    /// took.
    pub fn lyrics_mark(&mut self, pl: &egui::Painter, t: &Track, at: egui::Pos2, ink: egui::Color32, acc: egui::Color32) -> f32 {
        let now = self.t;
        let Some((k, since)) = self.lyrics_has(t) else { return 0. };
        let (words, col) = match k {
            "synced" => ("Lyrics", acc),
            "plain" => ("Unsynced lyrics", ink),
            _ => ("No lyrics", ink),
        };
        let show = if crate::cursor::motion() { ((now - since) / 0.4).clamp(0., 1.) as f32 } else { 1. }; // (it fades in)
        if show < 1. {
            pl.ctx().request_repaint();
        }
        let col = crate::ui::fade(col, 0.55 * show);
        let t = crate::ui::txt(words, 9., crate::ui::Fam::Mono, col).ls(0.1).up();
        // (the page's is a span in its row's line: its letters on that line's baseline — the row's 10 px words' — and its
        // box round them, 1 + 1 above their 9 and 2 + 1 + 1 under)
        let w = t.paint(pl, egui::pos2(at.x + 6., at.y + 1.2), egui::Align2::LEFT_CENTER).width() + t.trail(); // (its width as the page's: the spacing after its last letter too)
        let r = egui::Rect::from_min_max(egui::pos2(at.x + 0.5, at.y - 6.5), egui::pos2(at.x + w + 11.5, at.y + 7.5));
        if k == "none" {
            // (dashed, round its corners)
            let c = [(r.right_top() + egui::vec2(-4., 4.), -90f32), (r.right_bottom() + egui::vec2(-4., -4.), 0.), (r.left_bottom() + egui::vec2(4., -4.), 90.), (r.left_top() + egui::vec2(4., 4.), 180.)];
            let mut pts: Vec<egui::Pos2> = c.iter().flat_map(|&(o, a)| (0..4).map(move |j| o + egui::Vec2::angled((a + 30. * j as f32).to_radians()) * 4.)).collect();
            pts.push(pts[0]);
            pl.extend(egui::Shape::dashed_line(&pts, egui::Stroke::new(1., col), 3., 3.));
        } else {
            pl.rect_stroke(r, 4., egui::Stroke::new(1., col), egui::StrokeKind::Middle);
        }
        w + 12. + 8.
    }

    /// The phone's rows on the screen (phone.rs: its own screens draw the marks): each song's, by its id, once it's known.
    pub fn lyrics_marks(&mut self, l: &[Track]) -> serde_json::Value {
        l.iter().filter_map(|t| Some((t.id.clone(), self.lyrics_has(t)?.0.into()))).collect::<serde_json::Map<_, _>>().into()
    }

    // Whether a song has lyrics — "synced", "plain", "none" —, and since when that's known. Looked up as its row shows (asked
    // at each pass it does), three at a time, the latest shown first; one passed by before its turn, when it's back; kept
    // for the run (the page's lyricsKind). None: not known yet; the tests' pretend songs, a file with no artist, no
    // connection, or the terms not agreed to yet (a shared list is shown under their sheet).
    fn lyrics_has(&mut self, t: &Track) -> Option<(&'static str, f64)> {
        if t.id.starts_with("demo:") || t.title.trim().is_empty() || t.artist.trim().is_empty() || !net::on() || !self.about_agreed() {
            return None;
        }
        // (a found song shown by its upload till now, the store's from here on: its mark is the same one, not asked again)
        let id = self.finder.stand_in.get(&t.id).unwrap_or(&t.id);
        let now = self.t;
        let st = &mut self.lyrics;
        if st.drawn.1 != now {
            st.drawn = (st.drawn.1, now);
            let rests = (rests(), words_rest());
            let was = std::mem::replace(&mut st.rests, rests);
            st.woken = was.0 && !rests.0 || was.1 && !rests.1;
        }
        let ask = match st.marks.get_mut(id) {
            Some(m) => {
                // (no answer, and its row shown anew — not while a word-timing site rests: that's what's missing —, or a rest over: asked again)
                let again = m.0 == "?" && (now - m.1 > 1. && !st.rests.1 || st.woken) || m.0 == "plain?" && !st.rests.1;
                if again && m.0 == "plain?" {
                    st.knew.insert(id.clone(), m.1);
                }
                if m.0.is_empty() || m.0 == "?" || again {
                    *m = (if again { "" } else { m.0 }, now);
                }
                again
            }
            None => st.marks.insert(id.clone(), ("", now)).is_none(),
        };
        if ask {
            st.wait.push((Track { id: id.clone(), ..t.clone() }, self.uploads.get(&t.id).and_then(|u| u.first()).map_or(String::new(), |y| y.title.clone())));
        }
        while st.marking < 3 && !st.rests.0 {
            let Some((s, upload)) = st.wait.pop() else { break };
            match st.marks.get(&s.id) {
                Some(m) if m.0.is_empty() && m.1 >= st.drawn.0 => {
                    st.marking += 1;
                    let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                    std::thread::spawn(move || net::behind(|| mark(s, upload, tx, ctx)));
                }
                Some(m) if m.0.is_empty() => _ = st.marks.remove(&s.id), // (passed by before its turn: asked when it's back)
                _ => {}
            }
        }
        let m = st.marks.get(id).map(|m| (m.0.trim_end_matches('?'), m.1)).filter(|m| !m.0.is_empty());
        m.or_else(|| Some(("plain", *st.knew.get(id)?)))
    }

    /// The song playing's lyrics still being found (the stage's Loading says so: screen.rs).
    pub fn lyrics_asked(&self) -> bool {
        self.lyrics_shows() == Shows::Loading
    }

    // the song playing's lyrics, if they're its own and found
    fn lyrics_here(&self) -> Option<&Arc<Lyr>> {
        let cur = self.pl.current.as_ref()?;
        self.lyrics.lyr.as_ref().filter(|_| self.lyrics.song == cur.id)
    }

    // …and found for this start of it: not the song before's, still on the stage till they are
    fn lyrics_own(&self) -> Option<&Arc<Lyr>> {
        self.lyrics_here().filter(|_| self.lyrics.of == self.lyrics.load)
    }

    /// The line being sung now (the island's Edge look shows it): "" with no timed lyrics, or before the first line.
    pub fn lyrics_line_now(&self) -> String {
        self.lyrics_here().filter(|l| l.synced).and_then(|l| timing::line_at(&l.lines, self.lyrics_now()).map(|i| l.lines[i].text.clone())).unwrap_or_default()
    }

    /// The lyrics overlay's moment (overlay.rs): the line being sung with its words' times, and what's under it
    /// (`second`, Overlay next line: 0 the line after it, 1 the same line in Latin letters — the line itself as written
    /// then —, 2 the one sung before it, 3 its translation, 4 none: the line after it all the same, as ever), its backing
    /// vocals while Backing vocals is Small; None without timed lines, before the first, `wait` seconds after a line's
    /// end or at a break (ovl_line).
    pub fn lyrics_overlay(&self, second: u8, wait: Option<f64>, breaks: bool) -> Option<crate::overlay::Cur> {
        let l = self.lyrics_here().filter(|l| l.synced)?;
        let i = ovl_line(&l.lines, self.lyrics_now(), wait, breaks)?;
        let ln = &l.lines[i];
        let roman = second == 1;
        let shown = |t: &str| if roman { t.to_string() } else { crate::roman::shown(t).into_owned() };
        let words = ln.words.iter().map(|w| (if roman { w.w.clone() } else { crate::roman::shown_word(&ln.text, &w.w).into_owned() }, w.t, w.e)).collect();
        let next = match second {
            1 => crate::roman::line(&ln.text).unwrap_or_default(),
            2 => l.lines[..i].iter().rev().find(|p| !p.text.trim().is_empty()).map_or(String::new(), |p| shown(&p.text)),
            3 => ln.tr.clone(),
            _ => l.lines.get(i + 1).map_or(String::new(), |n| shown(&n.text)),
        };
        // (its backing vocals as its words are: as written over a Romanised line, else romanized by their own letters, as
        // the song page has them — stage/under.rs)
        let bg = if self.knob("Backing vocals") == "Small" {
            let all = ln.bg.iter().map(|w| w.w.as_str()).collect::<Vec<_>>().join(" ");
            ln.bg.iter().map(|w| (if roman { w.w.clone() } else { crate::roman::shown_word(&all, &w.w).into_owned() }, w.t, w.e)).collect()
        } else {
            Vec::new()
        };
        Some(crate::overlay::Cur { text: shown(&ln.text), t: ln.t, end: ln.end, words, next, bg })
    }

    /// The lyrics' clock (the song's, moved by Sync), for the overlay.
    pub fn lyrics_clock(&self) -> f64 {
        self.lyrics_now()
    }

    // the lyrics' clock: the song's, moved by the bar's Sync (+ sooner)
    fn lyrics_now(&self) -> f64 {
        self.clock().0 + self.sync as f64
    }

    /// The bar's Sync moved (− later, + sooner; [ and ]), as the page's setOffset: kept for the upload playing under
    /// the page's own key, since the gap is the upload's; a song with none (a file, an episode) keeps
    /// nothing.
    pub fn sync_by(&mut self, by: f32) {
        self.sync = ((self.sync + by) * 100.).round() / 100.;
        if !self.off_key.is_empty() {
            let v = if self.sync == 0. { String::new() } else { self.sync.to_string() };
            self.store.set(&self.off_key, v);
        }
        self.note(format!("sync {:+.2} | kept {}", self.sync, if self.off_key.is_empty() { "-" } else { &self.off_key }));
    }

    /// The upload a song plays from, known (the page's loadOffset): its own Sync back, none for one never moved —
    /// "" a song with no upload of its own. A new song starts at none till then.
    pub fn sync_for(&mut self, upload: &str) {
        let key = if upload.is_empty() { String::new() } else { format!("netherflow.off.{upload}") };
        if key == self.off_key && !key.is_empty() {
            return; // (the same upload again — the song asked for again at a new quality, say)
        }
        self.sync = self.store.get(&key).parse::<f32>().unwrap_or(0.);
        self.note(format!("sync {:+.2} | for {}", self.sync, if key.is_empty() { "-" } else { &key }));
        self.off_key = key;
    }

    /// The section being sung (its place and name), and when each row of the song map starts on the song's clock: for
    /// the themes' banners and Redline's lap (themes.rs). None, and none, without timed lines.
    pub fn lyrics_sections(&self) -> (Option<(usize, String)>, Vec<f64>) {
        let Some(l) = self.lyrics_here().filter(|l| l.synced) else { return (None, Vec::new()) };
        let sec = timing::line_at(&l.lines, self.lyrics_now()).and_then(|i| l.lines[i].sec).and_then(|s| Some((s, l.secs.get(s)?.name.clone())));
        (sec, l.rows.iter().map(|r| r.t - self.sync as f64).collect())
    }

    /// The song map's rows for the timeline's Chapters (the page's mapRows there): each one's name (and tag), its start
    /// and end on the song's clock (Sync taken off), whether it's a break — none without timed lines.
    pub fn lyrics_parts(&self, dur: f64) -> Vec<(String, f64, f64, bool)> {
        let Some(l) = self.lyrics_here() else { return Vec::new() };
        let (last, s) = (l.lines.last().map_or(0., |x| x.t) + 4., self.sync as f64);
        let end = |k: usize| l.rows.get(k + 1).map_or(last.max(dur), |r| r.t);
        l.rows.iter().enumerate().map(|(k, r)| (if r.tag.is_empty() { r.name.clone() } else { format!("{} {}", r.name, r.tag) }, r.t - s, end(k) - s, r.brk)).collect()
    }

    /// A story's lyrics (story.rs): the song playing's own as the stage has them, and the line being sung now (None
    /// before the first, or not timed to what plays) — or a song's found for it earlier this run; None: to be looked for.
    pub fn lyrics_story(&self, t: &Track) -> Option<(Vec<(f64, String, Vec<(f64, f64)>)>, Option<usize>)> {
        let cur = self.pl.current.as_ref().is_some_and(|c| c.id == t.id);
        let l = if cur { self.lyrics_here() } else { self.lyrics.kept.get(&t.id) }.filter(|l| l.keep || !l.lines.is_empty())?;
        let at = if cur && l.synced { timing::line_at(&l.lines, self.lyrics_now()) } else { None };
        Some((l.lines.iter().map(|x| (x.t, x.text.clone(), x.words.iter().map(|w| (w.t, w.e)).collect())).collect(), at)) // (each word's own times, where they're known)
    }

    // what the stage shows of the song playing, Show being Lyrics: its timed lines; else its cover by itself, unless
    // its words were asked for (its plain words, or why there are none); while they're found, it says so
    /// Lyrics animation's NFF picked: its words are the only ones on the stage (the user's word, 17 Dec: "when this is
    /// selected as lyrics animation make no other lyrics show") — but while Extreme lyrics are on they show in its place, as
    /// with every other Lyrics animation (the user's word, 21 Dec: "when the lyrics animations is NFF the extreme lyrics
    /// never even come").
    pub fn soul_on(&self) -> bool {
        anim::pick(&self.store) == "NFF" && !self.extreme_on()
    }

    /// Whether the stage has the Soul background behind it now, whatever's picked: Lyrics animation's Soul, its words the
    /// song's — while timed words are there.
    /// `was`: it has been, and stays while the next song's words are found.
    pub fn soul_in(&self, was: bool) -> bool {
        self.soul_on() && !self.home && self.view() == "Lyrics" && match self.lyrics_shows() {
            Shows::Lines => true,
            Shows::Loading => was,
            _ => false,
        }
    }

    /// That background's frame (screen.rs): its light as it is at this moment of the song (none on software graphics, its
    /// picture a still one).
    pub fn soul_frame(&self, bg: &str, pic: &mut Option<Arc<crate::gfx::Pic>>, g: &mut crate::gfx::Globals) {
        if bg == SOUL {
            let key = self.lyrics_here().filter(|_| !self.still).map_or(0, |l| Arc::as_ptr(l) as usize);
            // (paused: its light fades away softly, never stopped mid-pour; back as it plays)
            let rest = if self.playing { 0. } else { 1. };
            if anim::soul::frame(key, self.lyrics_now(), rest, self.t, pic, g) {
                self.ctx.request_repaint();
            }
        }
    }

    /// Whether that light has moved on since last asked: a background that's still, or stopped, is drawn again (screen.rs).
    pub fn soul_moved(&mut self, bg: &str) -> bool {
        let is = (self.lyrics_now(), anim::soul::is());
        bg == SOUL && !self.still && std::mem::replace(&mut self.lyrics.soul, is) != is
    }

    fn lyrics_shows(&self) -> Shows {
        let Some(cur) = self.pl.current.as_ref() else { return Shows::Cover };
        if !cur.ep.is_empty() {
            return Shows::Episode;
        }
        let Some(l) = self.lyrics_here() else {
            return if self.lyrics.asking && self.lyrics.song == cur.id { Shows::Loading } else { Shows::Cover };
        };
        if l.synced {
            Shows::Lines
        } else if self.lyrics.skip.as_deref() != Some(cur.id.as_str()) {
            Shows::Cover
        } else if l.lines.iter().any(|x| !x.text.is_empty()) {
            Shows::Sheet
        } else {
            Shows::Message
        }
    }

    // where V goes from here — the page's flipView: Lyrics, Cover, Visualiser in turn —, and whether the song's plain words
    // are asked for with it. With no timed words the round is as long: its cover by itself, its words (or why there are
    // none), the Visualiser (the user's word, 28 Dec: it only went between the first two) — but for one whose words aren't
    // looked for yet, left from last time and waiting for Play: its cover and the Visualiser
    fn flip_to(&self) -> (&'static str, bool) {
        match (self.view(), self.lyrics_shows()) {
            ("Cover", _) => ("Visualiser", false),
            ("Visualiser", _) => ("Lyrics", false),
            (_, Shows::Cover) if self.lyrics_here().is_some() => ("Lyrics", true),
            (_, Shows::Cover | Shows::Sheet | Shows::Message) => ("Visualiser", false),
            _ => ("Cover", false),
        }
    }

    /// V, or the bar's cover pressed (main.rs, Act::View; a phone's: Player.kt).
    pub fn lyrics_flip(&mut self, ctx: &egui::Context) {
        let (to, words) = self.flip_to();
        self.lyrics.skip = self.pl.current.as_ref().filter(|_| words).map(|c| c.id.clone()); // (this song's alone)
        self.set(ctx, "Show", to.to_string());
    }

    /// What V does now, for the bar's cover (screen.rs): the page's words for it.
    pub fn lyrics_flip_name(&self) -> &'static str {
        match self.flip_to() {
            ("Visualiser", _) => "Show the visualiser (V)",
            ("Lyrics", words) if words || self.lyrics_shows() != Shows::Cover => "Show the lyrics (V)",
            _ => "Show the cover (V)",
        }
    }

    // Settings › Lyrics size and Lyrics alignment, as kept (the page's keys: Normal and Left kept as nothing) — the size
    // any from 40 to 200 % since Customize took it over, the names from before read as theirs (knobs/lyrics.rs): its name
    // where it has one, and how big
    fn lyrics_size(&self) -> (String, f32) {
        if self.store.get("netherflow.lsize") == "Extra small" {
            return ("Extra small".into(), 0.62); // (kept by its old name: 62 % as it was, the slider showing its nearest step)
        }
        let v = self.knob("Lyrics size");
        (SIZES.iter().find(|s| s.1 == v).map_or_else(|| format!("{v}%"), |s| s.0.to_string()), v.parse::<f32>().unwrap_or(100.) / 100.)
    }

    /// Customize › Lyrics as it's in force (knobs/lyrics.rs): what the stage's words are drawn with (stage::Lk).
    fn lyrics_look(&self) -> stage::Lk {
        let yours = self.knob("Lyrics colours") == "Yours";
        stage::Lk::of(|l| self.knob(l), self.knob_rgb("Lyrics colour to come").filter(|_| yours).map(crate::ui::rgb))
    }

    /// The words' colours as Customize › Lyrics colours has them: the mood's (today), white, or your own — the sung
    /// words yours, the accent yours too where picked (words still to come: stage::come).
    fn lyrics_th(&self, th: crate::ui::Th) -> crate::ui::Th {
        match self.knob("Lyrics colours").as_str() {
            "White" => crate::ui::Th { ink: egui::Color32::WHITE, a: egui::Color32::WHITE, ..th },
            "Yours" => crate::ui::Th { ink: self.knob_rgb("Lyrics colours").map_or(th.ink, crate::ui::rgb), a: self.knob_rgb("Lyrics accent colour").map_or(th.a, crate::ui::rgb), ..th },
            _ => th,
        }
    }

    fn lyrics_align(&self) -> (&'static str, f32) {
        let v = self.store.get("netherflow.align");
        ALIGNS.iter().copied().find(|a| a.0 == v).unwrap_or(ALIGNS[0])
    }

    /// Settings › Song parts in force: when none is picked Full, on a phone Off (the user's word, 23 Dec: "Song parts =
    /// off (only for mobile)"; a TV's as 1.6.5's). Each pick is kept by its name, so this never turns one.
    fn song_parts(&self) -> &'static str {
        let v = self.store.get("netherflow.parts");
        stage::PARTS.iter().copied().find(|p| *p == v).unwrap_or(if crate::phone::on() && !crate::phone::tv() { "Off" } else { stage::PARTS[0] })
    }

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn lyrics_row(&self, label: &str) -> Option<String> {
        match label {
            "Lyrics alignment" => Some(self.lyrics_align().0.to_string()),
            "Lyrics animation" => Some(anim::pick(&self.store).to_string()),
            "Song parts" => Some(self.song_parts().to_string()),
            _ => None,
        }
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn lyrics_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            "Lyrics alignment" if ALIGNS.iter().any(|a| a.0 == v) => self.store.set("netherflow.align", if v == "Left" { "" } else { v }),
            "Lyrics animation" if anim::keep(&mut self.store, v) => {}
            "Song parts" if stage::PARTS.contains(&v) => self.store.set("netherflow.parts", v),
            _ => return false,
        }
        true
    }

    /// The cover view's line (cover.rs): the line being sung, under the song's name — timed lyrics only. `at`: its
    /// top (its left, or its middle when the words are centred), `max`: its size at most.
    pub fn lyrics_cover_line(&self, c: &Cx, at: egui::Pos2, tw: f32, max: f32, wide: bool) {
        let Some(l) = self.lyrics_here().filter(|l| l.synced) else { return };
        if let Some(i) = timing::line_at(&l.lines, self.lyrics_now()) {
            stage::cover_line(&c.p, c.th, at, tw, max, wide, &l.lines[i].text);
        }
    }

    /// The same line as words, as it's shown (Romanize lyrics: roman.rs) — Drive mode's line (trip.rs); "" for none.
    pub fn lyrics_line(&self) -> String {
        let Some(l) = self.lyrics_here().filter(|l| l.synced) else { return String::new() };
        timing::line_at(&l.lines, self.lyrics_now()).map_or(String::new(), |i| crate::roman::shown(&l.lines[i].text).into_owned())
    }

    /// How long till lyrics_line says the next line, by the song's own speed; None while the song stands still, or with no
    /// line to come.
    pub fn lyrics_next_line(&self) -> Option<std::time::Duration> {
        let l = self.lyrics_here().filter(|l| l.synced && self.playing && !self.eng.p[0].waiting)?;
        let w = timing::next_line_in(&l.lines, self.lyrics_now())?;
        Some(std::time::Duration::from_secs_f64(w / self.eng.p[0].r.max(0.25) + 0.02)) // (a touch after: the clock runs a few hundredths behind)
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    /// section:n — the song map's nth row pressed.
    pub fn lyrics_named(&self, name: &str, arg: &str) -> Option<Act> {
        match name {
            "section" => {
                let r = self.lyrics_here()?.rows.get(arg.parse::<usize>().ok()?)?;
                Some(Act::Seek((r.t - 0.4).max(0.)))
            }
            _ => None,
        }
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them): the song's lyrics — what
    /// kind, how many lines, timed by the word or not, whose —, the line being sung, what the stage shows of them, and
    /// the two Settings rows.
    pub fn lyrics_log(&self) -> Vec<String> {
        // (and the rows' marks: each song's id and whether it has lyrics — "?" no answer)
        let mut marks: Vec<String> = self.lyrics.marks.iter().filter(|m| !m.1 .0.is_empty()).map(|(id, m)| format!("{id} {}", m.0)).collect();
        marks.sort();
        let marks = (!marks.is_empty()).then(|| format!("   lyrics marks {}", marks.join(" | ")));
        // (and the status line as it's shown, once what plays is known)
        let status = self.lyrics.told.map(|_| format!("   lyrics status {}", self.lyrics_status()));
        let look = format!("   lyricslook {} | {}", self.knob("Lyrics colours"), self.lyrics_look().log()); // (Customize › Lyrics)
        self.lyrics_log_song().into_iter().chain(status).chain(marks).chain(self.listen_log()).chain(self.words_log()).chain(self.fit_log()).chain([look]).collect() // (the song's first: ahead.rs reads it)
    }

    fn lyrics_log_song(&self) -> Vec<String> {
        let rows = format!("size {} | align {}", self.lyrics_size().0, self.lyrics_align().0);
        let rows = format!("{rows} | {} | view {}", anim::log(&self.lyrics.anim, &self.store), self.view());
        let Some(cur) = self.pl.current.as_ref() else { return vec![format!("   lyrics - | {rows}")] };
        if !cur.ep.is_empty() {
            let (head, about) = ep::words(cur);
            return vec![format!("   lyrics {} | shows episode | {head} | {about} | {rows}", cur.title)];
        }
        let Some(l) = self.lyrics_here() else {
            return vec![format!("   lyrics {} | {} | {rows}", cur.title, if self.lyrics.asking { "finding the lyrics" } else { "none asked for" })];
        };
        let at = if l.synced { timing::line_at(&l.lines, self.lyrics_now()) } else { None };
        let line = at.map_or("-".to_string(), |i| format!("{i} {:?}", l.lines[i].text));
        // (Romanize lyrics on: the line being sung as the stage has its words; else the first, as the intro and the words
        // not timed to the song show it — roman.rs)
        let line = match at {
            _ if !crate::roman::on() => line,
            Some(i) => format!("{line} shown {:?}", timing::deck(&l.lines, i, self.clock().1, l.pace).words.join(" ")),
            None => format!("{line} shown {:?}", crate::roman::shown(l.lines.first().map_or("", |x| x.text.as_str()))),
        };
        let src = if l.src.is_empty() { "-" } else { l.src.as_str() };
        let shows = match self.lyrics_shows() {
            Shows::Lines if at.is_none() => "intro".to_string(),
            s => format!("{s:?}").to_lowercase(),
        };
        vec![format!("   lyrics {} | {} | lines {} | words {} | from {src} | line {line} | shows {shows} | {rows}", cur.title, l.kind, l.lines.len(), l.words), self.under_log(l, at)]
    }

    // the tests' log: Translation line and Backing vocals as picked, how many lines have each, and the sung line's
    fn under_log(&self, l: &Lyr, at: Option<usize>) -> String {
        let (tr, bg) = at.map_or_else(Default::default, |i| (l.lines[i].tr.clone(), l.lines[i].bg.iter().map(|w| w.w.as_str()).collect::<Vec<_>>().join(" ")));
        let (ntr, nbg) = (l.lines.iter().filter(|x| !x.tr.is_empty()).count(), l.lines.iter().filter(|x| !x.bg.is_empty()).count());
        format!("   lyricsunder translation {} | backing {} | lines {ntr} {nbg} | tr {tr:?} | bg {bg:?}", self.knob("Translation line"), self.knob("Backing vocals"))
    }

    /// Whether a line of the song's words is being sung now, or its first is to come (Settings' pages show it: spread/settings.rs).
    pub(crate) fn sung_now(&self) -> bool {
        self.lyrics_shows() == Shows::Lines && !self.extreme_on()
    }

    /// The stage while a song plays and Settings > Show isn't Cover: its lyrics drawn in `mid` (`live`: the engine's
    /// spectrum). false: it has none to show — the cover view is drawn there instead, as before.
    pub fn lyrics_stage(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, room: &mut u32, mid: egui::Rect, _live: Option<&[u8; 512]>) -> bool {
        stage::set_lk(self.lyrics_look()); // (Customize › Lyrics, for this frame's words)
        let Some(song) = self.pl.current.clone() else { return false };
        let shows = self.lyrics_shows();
        if shows == Shows::Cover {
            return self.extreme_bare(); // (no timed words: its cover by itself — or its music video, once one's up: extreme.rs)
        }
        let lyr = self.lyrics_here().cloned();
        let (t, dur) = (self.lyrics_now(), self.clock().1);
        let idx = lyr.as_ref().filter(|_| shows == Shows::Lines).and_then(|l| timing::line_at(&l.lines, t));
        let kin = self.extreme_line(t, lyr.as_deref().filter(|_| shows == Shows::Lines), idx, |i, l| { let d = timing::deck(&l.lines, i, dur, l.pace); (d.words, d.times) }); // (Extreme lyrics: the stage's moment, to extreme.rs)
        // (what's on the stage: its entrance plays again when it changes — another line, other lyrics)
        let on = (shows, self.lyrics.load, lyr.as_ref().map_or(0, |l| Arc::as_ptr(l) as usize), idx);
        // (a line keeps the room it came in — its size and where it breaks never change as a phone's controls go or come back —,
        // the next one has all there is then)
        let (small, large, gone) = self.stage_rooms(mid);
        self.lyrics.whole = whole(self.lyrics.whole, on != self.lyrics.on, gone);
        if on != self.lyrics.on {
            if on.2 != self.lyrics.on.2 {
                (self.lyrics.sheet_y, self.lyrics.wheel_at) = (0., f64::NEG_INFINITY);
            }
            self.lyrics.on = on;
            self.lyrics.since = self.flow;
            self.flow_for(1.5); // (paused, and its moment moved: its entrance still comes — paused.rs)
        }
        if shows == Shows::Loading {
            self.flow_for(0.5);
        }
        // (Horizontal layout's Classic: the sung line alone over the controls — Player.kt —, the ones beside it once they've gone)
        let over = self.phone.stage[5];
        let kit = if self.lyrics.whole { egui::lerp(over..=1., gone) } else { over };
        let near = if crate::ui::low(c.h) { 0. } else { kit };
        // (…and with no look of the lyrics' picked, 1.6.5's: that line large — Shell.kt's classic())
        let old = crate::phone::on() && !crate::phone::tv() && c.w > c.h && self.own_classic() && !self.side_by() && self.store.get("netherflow.lanim").is_empty();
        let mut s = stage::Stage { near, kit, p: c.p.clone(), th: c.th, win: egui::vec2(c.w, c.h), room: if self.lyrics.whole { large } else { small }, now: mid, least: small.size(), ls: self.sing_ls(self.lyrics_size().1) * self.place_ls(), al: self.lyrics_align().1, t, since: if crate::cursor::motion() { (self.flow - self.lyrics.since) as f32 } else { 1e4 } }; // (less motion: each entrance done)
        let mut lean = self.lean_from(&s.p); // (the deck leans to the mouse: cursor.rs)
        let mut fills = None; // (a line that keeps its room, if that's what's drawn: how much of it it may fill)
        stage::under::set(self.knob("Translation line") == "Under the line", self.knob("Backing vocals") == "Small", lyr.as_ref(), idx); // (the sung line's translation and backing vocals)
        match (shows, lyr) {
            (Shows::Lines, Some(l)) => {
                // the song map beside them; the line being sung (before the first one, the intro)
                let first = l.lines[0].t;
                let ip = if first > 0. { (t / first).clamp(0., 1.) as f32 } else { 1. };
                let show = (((self.t - self.lyrics.got) / 0.8) as f32).min(if crate::phone::tv() { self.phone.line[4] } else { 1. }); // (a TV's goes with the hidden controls: 1.6.5's)
                // (a layout of its own that gives the lyrics about half the page: the lines have all of it — place.rs)
                let parts = self.song_parts(); // (Settings › Song parts)
                // (a phone held upright: the map over the lines, in the stage's top quarter, the lines the whole width under it
                // — the page's phone .mid)
                let up = crate::ui::upright(c.w, c.h);
                let strip = if up { egui::Rect::from_min_max(mid.min, egui::pos2(mid.max.x, mid.min.y + if crate::phone::on() { 52. } else { (0.26 * mid.height()).round() })) } else { mid };
                let shown = if near < 1. || self.lyrics.whole { near.min(c.ctx.animate_value_with_time(egui::Id::unique("lyr-map-near"), near, 0.4)) } else { 1. };
                let w = if mid.width() < 0.55 * c.w || parts == "Off" || near <= 0. { 0. } else { stage::map(ui, &s, &l, idx, ip, dur, strip, &mut self.lyrics.map_y, show.min(shown), self.panel.is_none(), parts, acts) };
                let beside = if self.lyrics.whole { 1. } else { over };
                for r in [&mut s.room, &mut s.now] {
                    if w > 0. && up {
                        r.min.y += strip.height() + 16.;
                    } else if w > 0. {
                        r.max.x -= (w + 48.) * beside;
                    }
                }
                if w > 0. && up {
                    s.least.y -= strip.height() + 16.;
                } else if w > 0. {
                    s.least.x -= (w + 48.) * beside;
                }
                lean = self.lean_from(&s.p); // (not the map)
                s.th = self.lyrics_th(s.th); // (the words in Customize › Lyrics colours: the map keeps the mood's)
                match idx {
                    None => {
                        let art = crate::screen::cover(&mut self.covers, &c.ctx, &song, room);
                        stage::intro(&s.at(s.middle()), &song, art, first, &l.lines[0].text, (t / 3.5 % 1.) as f32 * std::f32::consts::TAU, &self.lyrics_status(), crate::phone::on() && self.side_by());
                    }
                    Some(i) if !kin && !old && anim::draw(&mut self.lyrics.anim, &s, &l, i, dur, c, self.flow, &self.store) => {
                        fills = anim::fills(&self.store);
                        if self.soul_in(false) {
                            lean = self.lean_from(&s.p); // (the light's the backdrop's: the words stay over it)
                        }
                    } // (Extreme lyrics on: Classic under them, as the page's useLanim)
                    Some(i) => {
                        let look = stage::LOOKS.iter().find(|x| x.0 == self.store.get("netherflow.lanim")).unwrap_or(&stage::LOOKS[0]).1;
                        // (each of Extreme lyrics' groups laid out once: in the room there is or will be)
                        let its = if gone > 0. && gone < 1. { if self.phone_hides() { large } else { small } } else { mid };
                        let its = egui::Rect::from_min_max(egui::pos2(its.min.x, its.min.y + s.now.min.y - mid.min.y), egui::pos2(its.max.x + s.now.max.x - mid.max.x, its.max.y));
                        let look = if self.extreme_deck(&mut s.p, its) { stage::LOOKS[0].1 } else { look }; // (Extreme lyrics on: Classic, as the page's useLanim, and hidden under them — extreme.rs)
                        fills = Some((0.72, false));
                        look(&s, &timing::deck(&l.lines, i, dur, l.pace));
                    }
                }
            }
            (Shows::Sheet, Some(l)) => {
                // (they could be timed by listening, but Lyrics timing's files aren't here: the head says so, and a press on
                // it opens that row — voice.rs)
                let hint = l.lines.len() >= 4 && self.lyr_hint() && self.heard().is_some();
                let head = if hint { format!("{} | Time them: Settings › Lyrics timing", self.listen_head()) } else { self.listen_head().to_string() };
                let words: Vec<&str> = l.lines.iter().map(|x| x.text.as_str()).filter(|x| !x.is_empty()).collect();
                let frac = (dur > 0.).then(|| (self.clock().0 / dur) as f32);
                s.th = self.lyrics_th(s.th); // (Customize › Lyrics colours)
                s.room = s.now; // (a column to read along: as much of it as there's room for this moment)
                let hr = stage::sheet(ui, &s, &words, &head, frac, &mut self.lyrics.sheet_y, &mut self.lyrics.wheel_at, self.t);
                if hint && hr.is_positive() && crate::ui::hit(ui, "lyr-hint", hr, "Time them: Settings › Lyrics timing").clicked() {
                    acts.push(crate::Act::Voice(crate::voice::Act::LyrHint));
                }
                lean = self.lean_from(&s.p); // (nor the sheet)
            }
            (Shows::Message, Some(l)) => stage::message(&s.at(s.middle()), "No words", l.note),
            (Shows::Episode, _) => ep::draw(&s.at(s.middle()), &song),
            _ => stage::message(&s.at(s.middle()), "Loading", "finding the lyrics"),
        }
        // (made for the whole screen, and the controls coming back: the line as it is, out of their way)
        if let Some((share, middle)) = fills.filter(|_| self.lyrics.whole && gone < 1.) {
            let share = if c.h <= 400. { 1. } else { share }; // (a phone sideways: it may fill it all)
            let k = (s.least.y / (share * s.room.height())).min(1.);
            s.into_now(lean, egui::lerp(k..=1., gone), middle);
        }
        self.lean(&s.p, lean, s.room);
        true
    }
}

/// Whether the line on the stage has the whole screen (`was`: as the one before did): settled as a line comes in (`new`), by
/// whether a phone's controls are there or gone (`gone`, 0 … 1) — while they're on their way, as the one before, which still leaves.
fn whole(was: bool, new: bool, gone: f32) -> bool {
    if new && (gone <= 0. || gone >= 1.) { gone >= 1. } else { was }
}

#[cfg(test)]
mod whole_tests {
    use super::whole;

    // a line stays as it came in while the controls go and come back; the next one has what there is then
    #[test]
    fn a_line_keeps_its_room() {
        let mut w = false;
        let mut said = Vec::new();
        // (new line?, how far the controls have gone)
        for (new, gone) in [(true, 0.), (false, 0.4), (false, 1.), (true, 1.), (false, 0.5), (false, 0.), (true, 0.), (false, 0.3), (true, 0.6), (false, 1.), (true, 1.), (true, 0.2), (true, 0.)] {
            w = whole(w, new, gone);
            said.push(w);
        }
        assert_eq!(said, [false, false, false, true, true, true, false, false, false, false, true, true, false]);
    }
}

#[cfg(test)]
mod ovl_tests {
    use super::{ovl_line, Line};

    // the overlay's line: the one being sung, none before the first. Today's (Hide): 4 s after its end none, at a
    // break's blank line none at once; Hide after: as long after its end as picked, a break or not; Never hide: the one
    // sung before a break stays
    #[test]
    fn the_overlay_line_and_its_wait() {
        let mut ls = vec![Line::new(10., "one"), Line::new(13., "two"), Line::new(20., " "), Line::new(30., "three")];
        (ls[0].end, ls[1].end) = (12.5, 15.);
        assert_eq!([5., 11., 14., 18.9, 19.1, 25.].map(|t| ovl_line(&ls, t, Some(4.), true)), [None, Some(0), Some(1), Some(1), None, None]);
        assert_eq!([16.5, 15.5, 25., 29.5].map(|t| ovl_line(&ls, t, Some(1.), false)), [None, Some(1), None, None]);
        assert_eq!([25., 29.5, 31.].map(|t| ovl_line(&ls, t, Some(15.), false)), [Some(1), Some(1), Some(3)]);
        assert_eq!([5., 19.1, 25., 31.].map(|t| ovl_line(&ls, t, None, false)), [None, Some(1), Some(1), Some(3)]);
        assert_eq!(ovl_line(&[Line::new(1., "")], 2., None, false), None);
    }
}

#[cfg(test)]
mod kept_tests {
    use super::*;

    // a song's lyrics kept on this device before translations were (no "extra") read as they always did; kept with
    // them, its lines carry them — the backing vocals moved with their line as listening fits it to the song
    #[test]
    fn old_kept_lyrics_still_read() {
        let raw = "[1000,2000](1000,500,0)Hola (1500,500,0)amigo\n[3000,1000](3000,500,0)Adios";
        let old = serde_json::json!({ "raw": raw, "yrc": true, "guide": "", "kind": "word-synced lyrics", "src": "x" });
        let new = serde_json::json!({ "raw": raw, "yrc": true, "guide": "", "kind": "word-synced lyrics", "src": "x", "extra": "[t1000,2000]Hello friend\n[b1000,2000](2500,400,0)(oh)" });
        let (a, b) = (kept(&old), kept(&new));
        let key = |l: &Lyr| (l.kind.clone(), l.synced, l.words, l.lines.iter().map(|x| (x.text.clone(), x.t, x.end, x.words.clone())).collect::<Vec<_>>());
        assert_eq!(key(&a), key(&Lyr::new(raw, true, "", "word-synced lyrics", "x", NONE, true, &[])));
        assert_eq!(key(&a), key(&b));
        assert!(a.lines.iter().all(|x| x.tr.is_empty() && x.bg.is_empty()));
        assert_eq!((b.lines[0].tr.as_str(), b.lines[0].bg.len(), b.lines[1].tr.as_str()), ("Hello friend", 1, ""));
        let m = b.moved(&[0.5, 0.5]);
        assert_eq!((m.lines[0].words[0].t, m.lines[0].bg[0].t, m.lines[0].tr.as_str()), (1.5, 3., "Hello friend"));
        assert_eq!((with_extra("a", ""), with_extra("a", "b")), ("a".to_string(), "a\nb".to_string()));
    }
}

#[cfg(test)]
mod look_tests {
    use super::*;

    const LINES: &str = "[00:10.00]Morning light is on the water\n[00:14.00]Every window turns to gold\n[00:18.00]Hold the day before it closes";

    fn key(l: &Lyr) -> String {
        format!("{:?}", (&l.kind, &l.src, &l.credit, l.keep, l.words, l.lines.iter().map(|x| (&x.text, x.t, &x.words)).collect::<Vec<_>>()))
    }

    // the same answers in any order, however late each is: the same lyrics in the end, as the rules pick them with every
    // answer in; before them, only the database's own match, then its words' times
    #[test]
    fn the_same_answers_in_any_order_are_the_same_lyrics() {
        let word = |t: u64, l: &str| l.split(' ').enumerate().map(|(i, w)| format!("({},400,0){w} ", t + 400 * i as u64)).collect::<String>();
        let yrc = [(10050, "Morning light is on the water"), (14050, "Every window turns to gold"), (18050, "Hold the day before it closes")].map(|(t, l)| format!("[{t},3000]{}", word(t, l).trim_end())).join("\n");
        let found = |exact, dur, kind| fetch::Found { raw: if dur > 0. { LINES.into() } else { String::new() }, dur, src: format!("db {dur}"), exact, instrumental: false, kind };
        let timed = Some(fetch::Timed { raw: yrc, dur: 200., src: "words".into(), yrc: true, amll: false, extra: String::new() });
        let listed = fetch::Listed { lines: fetch_lines(LINES, 0.3), plain: String::new(), source: "LyricFind".into() };
        let (none, vid) = (fetch::Listed::default(), Yt { id: "vid00000001".into(), channel: "Them - Topic".into(), dur: 200., ..Default::default() });
        // (what the database has, and for the length that plays; the word timing; YouTube Music's; that length: 0 not known; how many come first)
        let cases = [
            (found(true, 200., "synced lyrics"), timed.clone(), &listed, 200., 1..=2),
            (found(true, 200., "synced lyrics"), None, &listed, 200., 1..=1),
            (found(false, 200., "synced lyrics"), timed.clone(), &listed, 200., 0..=0),
            (found(true, 200., "synced lyrics"), timed.clone(), &none, 210., 0..=0),
            (found(false, 0., "no lyrics found"), None, &listed, 200., 0..=0),
            (found(true, 200., "synced lyrics"), timed.clone(), &none, 0., 1..=2),
        ];
        let t = Track { title: "Morning".into(), artist: "Them".into(), dur: 200., ..Default::default() };
        for (i, (f, w, l, len, early)) in cases.iter().enumerate() {
            let at = |d: f64| if d == 200. { f.clone() } else { found(true, d, "synced lyrics") };
            let by = (*len > 0.).then(|| vid.clone());
            let best = fetch::for_length(f.clone(), 200., *len, || at(*len));
            let want = key(&Lyr::of(&fetch::with_listed(fetch::pick(&best, w.clone(), "Them", 200., *len, &[], ""), l, by.as_ref(), ""), false));
            for o in 0..24 {
                let mut left = vec![0, 1, 2, 3];
                let late = [o / 6, o % 6 / 2, o % 2, 0].map(|k| left.remove(k));
                let wait = |k: usize| std::thread::sleep(Duration::from_millis(6 * late[k]));
                let got = std::cell::RefCell::new(Vec::new());
                let (tell, plays) = mpsc::channel();
                std::thread::scope(|s| {
                    let (wait, by) = (&wait, &by);
                    s.spawn(move || {
                        wait(0);
                        let _ = tell.send(Plays { len: *len, vid: by.clone(), others: Vec::new() });
                    });
                    let theirs = |_: &Plays| {
                        move || {
                            wait(3);
                            ((*l).clone(), by.clone(), true)
                        }
                    };
                    let by_name = |d| {
                        wait(1);
                        at(d)
                    };
                    let words = || {
                        wait(2);
                        w.clone()
                    };
                    look(&t, "", &[], plays, false, by_name, words, theirs, || false, |l, early| got.borrow_mut().push((key(&l), l.words, early)));
                });
                let mut got = got.into_inner();
                let last = got.pop().unwrap();
                assert_eq!((&last.0, last.2), (&want, false), "case {i}, order {late:?}");
                assert!(early.contains(&got.len()) && got.iter().all(|g| g.2) && got.windows(2).all(|g| !g[0].1 && g[1].1), "case {i}, order {late:?}: {got:?}");
            }
        }
    }

    // the second look, six seconds on: the database asked again when it was only busy — though the rows' marks gave up on it
    // meanwhile — or named a time that's over by then; neither then nor for the upload's own length when it said "too many
    // requests" and no time
    #[test]
    fn the_second_look_leaves_a_site_that_said_no() {
        let t = Track { id: "1".into(), title: "Two Looks".into(), artist: "The Testers".into(), dur: 100., ..Default::default() };
        for (no, asks) in [(None, 3), (Some(None), 1), (Some(Some("1")), 3)] {
            let (asked, got) = (std::sync::Mutex::new(0), std::cell::RefCell::new(Vec::new()));
            let (tx, plays) = mpsc::channel();
            tx.send(Plays { len: 130., vid: None, others: Vec::new() }).unwrap();
            let by_name = |_: f64| {
                let mut k = asked.lock().unwrap();
                *k += 1;
                if *k > 2 {
                    return fetch::Found { raw: LINES.into(), dur: 130., src: "x".into(), exact: true, instrumental: false, kind: "synced lyrics" };
                }
                match no {
                    Some(after) => net::said_no(net::host(fetch::LRCLIB), after, 600),
                    None => net::gave_up(net::host(fetch::LRCLIB), 60),
                }
                fetch::Found { kind: "lyrics busy", ..Default::default() }
            };
            let none = |_: &Plays| || (fetch::Listed::default(), None, true);
            let again = || {
                std::thread::sleep(std::time::Duration::from_millis(if no == Some(Some("1")) { 1100 } else { 0 }));
                true
            };
            look(&t, "", &[], plays, false, by_name, || None, none, again, |l, _| got.borrow_mut().push(!l.lines.is_empty()));
            assert_eq!((*asked.lock().unwrap(), got.into_inner().last()), (asks, Some(&(asks > 1))), "{no:?}");
        }
    }

    // one request at most that turns out not to be needed: another asked beside it only once the first is what plays, or
    // was never asked — and never is then
    #[test]
    fn one_request_too_many_at_most() {
        let v = |id: &str| Yt { id: id.into(), ..Default::default() };
        let asked = OnceLock::from("a".to_string());
        assert_eq!([Some(v("a")), Some(v("b")), None].map(|p| to_spare(&asked, p.as_ref())), [true, false, false]);
        let not = OnceLock::new();
        assert!(to_spare(&not, Some(&v("b"))) && not.set("a".into()).is_err());
    }

    fn fetch_lines(lrc: &str, by: f64) -> Vec<(f64, f64, String)> {
        timing::parse_lyrics(lrc).into_iter().map(|l| (l.t + by, l.t + by + 3., l.text)).collect()
    }

    // the same song's lyrics again: the intro with the same first words goes on, the song map with the same rows; other
    // words, or another song's, come in anew
    #[test]
    fn what_says_the_same_goes_on() {
        let l = |raw: &str| Arc::new(Lyr::new(raw, false, "", "synced lyrics", "x", NONE, true, &[]));
        let (a, b, c) = (l(LINES), l(&LINES.replace("[00:1", "[00:2")), l(&LINES.replace("Morning", "Evening")));
        let at = |l: &Arc<Lyr>| Arc::as_ptr(l) as usize;
        let mut st = State { load: 5, ..Default::default() };
        put(&mut st, a.clone(), 1.);
        st.on = (Shows::Lines, 5, at(&a), None);
        put(&mut st, b.clone(), 2.);
        assert_eq!((st.on.2, st.got, st.of), (at(&b), 1., 5));
        put(&mut st, c, 3.);
        assert_eq!(st.on.2, at(&b));
        st.load = 6;
        put(&mut st, a, 4.);
        assert_eq!((st.on.2, st.got, st.of), (at(&b), 4., 6));
    }
}

#[cfg(test)]
mod sync_tests {
    use super::{au_key, off_upload};
    use crate::uploads::Ready;

    fn ready(url: &str, vid: &str) -> Ready {
        Ready { url: url.into(), vid: vid.into(), itag: 0, mime: String::new(), bitrate: 0, dur: 0., loud: 0. }
    }

    #[test]
    fn the_sync_is_kept_by_the_upload_as_the_page_keys_it() {
        assert_eq!(off_upload(&ready("http://127.0.0.1:9/_fs/media?k=a&u=x", "vid00001001")), "vid00001001");
        let au = crate::stream::address(9, "https://api.audius.co/v1/tracks/Q9xzw/stream?app_name=NetherFlow", "audio/mpeg");
        assert_eq!(off_upload(&ready(&au, "")), "auQ9xzw", "Audius: 'au' and its own id, as the page's");
        let other = crate::stream::address(9, "https://media.example/a.mp3", "audio/mpeg");
        assert_eq!(off_upload(&ready(&other, "")), "");
        // (a song saved from Audius: its record keeps Audius's own address's track, as the page's offKey)
        assert_eq!(au_key("https://api.audius.co/v1/tracks/Q9xzw/stream?app_name=NetherFlow"), "auQ9xzw");
    }
}
