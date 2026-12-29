// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Podcasts, audiobooks and live concerts (Library › Podcasts, Audiobooks, Live concerts), as the page has them (its
// renderPods, renderShow, renderBooks, renderBook, renderLives, renderConcert): shows from Apple's podcast directory (its
// search and its top chart) with their episodes from each show's own feed; audiobooks from LibriVox, as the Internet
// Archive keeps them; live concerts from the Internet Archive's Live Music Archive only (its collection etree: Legal's
// rule), each with its band, its date and the Archive's credit line. They play through the app's own door (stream.rs),
// from where you left off (netherflow.eppos), a concert's songs from their start; the shows followed, the books begun
// and the concerts played are kept on this device (netherflow.pods, .books, .lives), in the page's own shapes.
// At the speed picked (netherflow.epspeed: the sound engine keeps the pitch), a concert's songs at their own. A
// concert's own page on the Archive, and its licence, open in the browser (the show's own terms are there). An episode
// saved for offline: saved.rs; the stage while talk plays: lyrics/ep.rs.
use crate::model::Track;
use crate::pages::{field_look, link, shadow, vgrad};
use crate::screen::{cover, Cx};
use crate::trip::{bez, ease};
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{icons, net, search, stream, App, View};
use eframe::egui::epaint::RectShape;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Stroke, StrokeKind};
use eframe::epaint::text::VariationCoords;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

const PODS: &str = "netherflow.pods";
const BOOKS: &str = "netherflow.books";
const LIVES: &str = "netherflow.lives";
const STATIONS: &str = "netherflow.stations";
const EPPOS: &str = "netherflow.eppos";
const ARCHIVE: &str = "https://archive.org";
pub(crate) const LMA: &str = "the Internet Archive Live Music Archive";
const SPEEDS: [f64; 6] = [0.8, 1., 1.25, 1.5, 1.75, 2.];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Which of the three pages: where what's kept of it is, its icon.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    Pods,
    Books,
    Lives,
    Radio, // (live radio: stations.rs)
}

impl Kind {
    pub(crate) fn of(v: &View) -> Option<Kind> {
        match v {
            View::Podcasts => Some(Kind::Pods),
            View::Audiobooks => Some(Kind::Books),
            View::Concerts => Some(Kind::Lives),
            View::Radio => Some(Kind::Radio),
            _ => None,
        }
    }
    pub(crate) fn view(self) -> View {
        match self {
            Kind::Pods => View::Podcasts,
            Kind::Books => View::Audiobooks,
            Kind::Lives => View::Concerts,
            Kind::Radio => View::Radio,
        }
    }
    // which a talk track is of, by its id's start (a podcast's episode, an audiobook's chapter, a concert's song)
    fn of_track(t: &Track) -> Option<Kind> {
        Some(match t.id.get(..3)? {
            "ep:" => Kind::Pods,
            "bk:" => Kind::Books,
            "lv:" => Kind::Lives,
            "rd:" => Kind::Radio,
            _ => return None,
        })
    }
    fn key(self) -> &'static str {
        [PODS, BOOKS, LIVES, STATIONS][self as usize]
    }
    pub(crate) fn icon(self) -> &'static icons::Icon {
        [&icons::MIC, &icons::BOOK, &icons::SPEAKER, &icons::RADIO][self as usize]
    }
}

/// Which card or episode a press opens or plays ("": none), for ahead.rs's look at what the pointer rests on.
pub(crate) fn near_id(a: &Act) -> String {
    match a {
        Act::Pick(v) | Act::Lives(_, Some(v)) | Act::Radio(_, Some(v)) => format!("show {}{}", s(v, "feed"), str_of(&v["id"])),
        Act::Open(v) => format!("shows {v:?}"),
        Act::Play(l, i) => l.get(*i).map_or(String::new(), |e| e.t.id.clone()),
        _ => String::new(),
    }
}

fn find_key(kind: Kind, term: &str) -> String {
    format!("{}:{term}", ["podfind", "bookfind", "livefind", "radiofind"][kind as usize])
}

fn top_key(kind: Kind) -> &'static str {
    ["pods:top", "books:top", "lives:top", "radio:top"][kind as usize]
}

/// An episode, a chapter, a concert's song: its track (its sound's address in `ep`, what it's about in `about`), and what
/// its row shows besides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ep {
    pub t: Track,
    pub pic: String,  // (its row's picture: its own before the show's)
    pub when: i64,    // (seconds since 1970; 0: not said)
    pub mime: String, // (what its feed says it is)
}

/// A show (a book, a concert) and what plays of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Show {
    pub name: String,
    pub by: String,
    pub art: String,
    pub about: String,
    pub eps: Arc<Vec<Ep>>,
    pub place: String, // (a concert's: venue · place · date)
    pub licence: String,
    pub stream_only: bool,
}

/// What a request brought: cards (shows, books, concerts), or one show with its episodes.
#[derive(Clone, Debug)]
pub enum Got {
    Cards(Arc<Vec<Value>>),
    Songs(Arc<Vec<Track>>), // (Audius's tracks for Search: audius.rs)
    Show(Arc<Show>),
}

/// What a press of this part's does: Act::Shows(..) in a screen's `acts`, done in shows_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Open(View),               // (one of the three pages, as it is when opened)
    Find(String),             // (its find box: these words, searched at once)
    Lives(String, Option<Value>), // (Search's strip: Library › Live concerts, these words searched — or a concert of it opened)
    Radio(String, Option<Value>), // (Search's Radio strip: Library › Radio, these words searched — or a station of it opened)
    Pick(Value),              // (a card: its show, book or concert, opened over the list)
    Play(Arc<Vec<Ep>>, usize), // (an episode: the list it's in, from it — the page closed)
    Resume,                    // (the player's "from" link: the show an episode plays from, opened again at that episode)
    Follow,
    Keep, // (the book open: in Your books, or out)
    Again,
    About,
    Archive, // (the concert open: its page on the Internet Archive, in the browser)
    Licence, // (…its licence)
    Save(Track), // (an episode's save button: saved, stopped or removed — saved.rs)
    Speed,       // (Speed 1×: the next speed)
    Player(Track), // (the player's artist line, or an episode's options: its show's page — not an artist's, which a show is not — Back goes to the player)
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Shows(..))`, taken in shows_msg.
pub enum Msg {
    Tick, // (a second gone: where the episode playing is, kept now and then)
    Got(String, Result<Got, String>),
}

/// What it remembers while the app runs: App.shows.
#[derive(Default)]
pub struct State {
    pub(crate) q: String, // (the find box; when it last changed; what was searched for — the box can be ahead of it)
    typed_at: f64,
    sent: String,
    ahead: HashSet<String>, // (those of got asked for ahead, still on their way)
    got: HashMap<String, (f64, Option<Result<Got, String>>)>, // (what was asked, when, and what came: the page's xGet)
    pub(crate) open: Option<Value>,                                      // (a show's card: its page, over the list)
    home: bool,                                               // (opened from Search's strip: Back goes to the library — the page's from: libView)
    player: bool,                                             // (the show open came from the player: Back goes to it)
    about: bool,                                              // (its about: all of it)
    strips: HashMap<String, f32>,                             // (how far each row of cards has been moved along)
    rows_at: Option<f64>,                                     // (when the episodes' rows came: they fade in from then)
    now: Option<Now>,
    played: Option<(View, Value, String)>, // (the show the episode playing was picked from: its list's page, its card, its title — the player's "from")
}

// the episode playing: where it was at the last tick, its length, whether it was playing, when it was last kept
struct Now {
    id: String,
    t: f64,
    d: f64,
    was: bool,
    kept: f64,
    done: bool,
    live: bool,
}

// what a page is made of, top to bottom
pub(crate) struct Sleeve {
    pub(crate) art: String,
    pub(crate) icon: &'static icons::Icon,
    pub(crate) label: String,
}

pub(crate) struct Head {
    pub(crate) kind: &'static str,
    pub(crate) name: String,
    pub(crate) sub: String,
    pub(crate) sleeve: Sleeve,
    pub(crate) btns: Vec<(bool, String, Act)>, // (a pill, or a ghost; its words; its press)
}

pub(crate) struct Card {
    pub(crate) name: String,
    pub(crate) sub: String,
    pub(crate) pic: Sleeve,
    pub(crate) act: Act,
}

pub(crate) enum Block {
    Find(&'static str),
    Section(String),
    Words(String, bool), // (in a row of cards, or not: the page's p.empty in an .albums.strip, or on its own)
    Fail(String, bool),
    Strip(&'static str, Vec<Card>),
    About(String),
    Credit(String),
    Rows(Arc<Vec<Ep>>, bool),
}

// ---------- the app's door (stream.rs): open for the episodes handed to it ----------
static DOOR: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Whether the app's door may fetch this: an episode's (chapter's, concert song's) address handed to it here (the last 50),
/// on the internet (the page's server's `outside`).
// ponytail: a host's redirects are followed wherever they lead (ureq's own); the page's server checks each hop — that,
// if it matters
pub fn door_ok(url: &str) -> bool {
    outside(url) && DOOR.lock().is_ok_and(|d| d.iter().any(|u| u == url))
}

pub(crate) fn door_open(url: &str) {
    if let Ok(mut d) = DOOR.lock() {
        if !d.iter().any(|u| u == url) {
            d.push(url.to_string());
            if d.len() > 50 {
                d.remove(0);
            }
        }
    }
}

// an address on the internet, not this computer's or its network's (the page's server's `outside`, as it reads: the
// host's name, not where it leads; also where a synced episode's picture may come from: sync/merge.rs's theirs)
pub(crate) fn outside(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { return false };
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or("");
    let host = if auth.starts_with('[') { auth } else { auth.split(':').next().unwrap_or("") }.to_ascii_lowercase();
    let lan172 = host.strip_prefix("172.").and_then(|r| r.split_once('.')).and_then(|(n, _)| n.parse::<u8>().ok()).is_some_and(|n| (16..=31).contains(&n));
    let inside = host.starts_with("localhost") || [".localhost", ".local", ".internal"].iter().any(|x| host.contains(x)) || ["127.", "10.", "192.168.", "169.254.", "0.", "["].iter().any(|x| host.starts_with(x));
    !(inside || lan172 || host.bytes().all(|b| b.is_ascii_digit()))
}

// what the sound is, for the sound engine (its feed's word for it first, else its name's ending)
fn mime_of(ty: &str, url: &str) -> &'static str {
    match kind_of(ty, url) {
        "" => "audio/mpeg",
        m => m,
    }
}

/// The same for what's said of it (plays.rs): "" where neither tells.
pub fn kind_of(ty: &str, url: &str) -> &'static str {
    let ty = ty.to_ascii_lowercase();
    if ty.contains("mpeg") || ty.contains("mp3") {
        return "audio/mpeg";
    } else if ty.contains("m4a") || ty.contains("mp4") {
        return "audio/mp4";
    } else if ty.contains("aac") {
        return "audio/aac";
    } else if ty.contains("ogg") || ty.contains("opus") {
        return "audio/ogg";
    }
    match url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase().rsplit('.').next().unwrap_or("") {
        "m4a" | "m4b" | "mp4" => "audio/mp4",
        "aac" => "audio/aac",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "mp3" | "mpga" => "audio/mpeg",
        _ => "",
    }
}

// (the status line's speed, as the page's: " · 1.5×", nothing at 1×)
fn times(v: f64) -> String {
    if v != 1. { format!(" | {v}×") } else { String::new() }
}

fn kind_words(id: &str) -> String {
    if id.starts_with("bk:") {
        "audiobook".into()
    } else if id.starts_with("lv:") {
        format!("live concert | from {LMA}")
    } else {
        "podcast".into()
    }
}

fn credit(stream_only: bool) -> String {
    format!("From {LMA}{}", if stream_only { " | streaming only: the band keeps it off downloads" } else { "" })
}

pub(crate) fn fail_words(e: &str) -> String {
    if e == "offline" || !net::on() || net::offline() || net::unreached(e) {
        "You're offline: this page needs the internet.".into()
    } else {
        format!("Couldn't load it ({}).", e.chars().take(80).collect::<String>())
    }
}

// ---------- words, times, a picture's address ----------
pub(crate) fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

// a value as the page's String(x || '') has it
fn str_of(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null | Value::Bool(false) => String::new(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a.iter().map(str_of).collect::<Vec<_>>().join(","),
        x => x.to_string(),
    }
}

// the first of a field the Archive gives as one or as several ([].concat(x || '')[0] || '')
fn first(v: &Value) -> String {
    match v {
        Value::Array(a) => a.first().map(str_of).unwrap_or_default(),
        x => str_of(x),
    }
}

fn live_text(v: &Value) -> String {
    plain_text(&first(v))
}

pub(crate) fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn ms(secs: f64) -> f64 {
    (secs * 1000.).round() / 1000.
}

pub(crate) fn https_only(u: &str) -> String {
    if u.starts_with("https://") { u.to_string() } else { String::new() }
}

pub(crate) fn join(parts: &[String]) -> String {
    parts.iter().filter(|x| !x.is_empty()).map(String::as_str).collect::<Vec<_>>().join(" | ")
}

/// The page's epHash: FNV-1a over each character's first UTF-16 unit, in base 36.
pub fn ep_hash(s: &str) -> String {
    let mut h: u32 = 2166136261;
    for c in s.chars() {
        let mut b = [0u16; 2];
        h = (h ^ c.encode_utf16(&mut b)[0] as u32).wrapping_mul(16777619);
    }
    let mut out = Vec::new();
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(h % 36) as usize]);
        h /= 36;
        if h == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// "3906.1", "65:06", "1:05:06": seconds (the page's hms).
pub fn hms(d: &str) -> f64 {
    d.trim().split(':').fold(0., |a, n| a * 60. + n.trim().parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(0.))
}

/// Words with no HTML: its tags gone, its &…; read, its spaces one (the page's plainText).
pub fn plain_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut cs = s.chars().peekable();
    while let Some(c) = cs.next() {
        if c == '<' && cs.peek().is_some_and(|n| n.is_ascii_alphabetic() || matches!(n, '/' | '!' | '?')) {
            for n in cs.by_ref() {
                if n == '>' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    entities(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest[1..].find(|c: char| c == ';' || c == '&' || c.is_whitespace()).map(|j| j + 1);
        match end.filter(|&j| rest.as_bytes()[j] == b';').and_then(|j| Some((entity(&rest[1..j])?, j))) {
            Some((c, j)) => {
                out.push(c);
                rest = &rest[j + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

fn entity(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let v = match n.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => n.parse().ok()?,
        };
        return char::from_u32(v);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "rsquo" => '\u{2019}',
        "lsquo" => '\u{2018}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "mdash" => '\u{2014}',
        "ndash" => '\u{2013}',
        "hellip" => '\u{2026}',
        "copy" => '\u{a9}',
        _ => return None,
    })
}

// days since 1970-01-01, and back (H. Hinnant's)
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

fn civil(z: i64) -> (i64, usize, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m as usize, doy - (153 * mp + 2) / 5 + 1)
}

/// A feed's date ("Fri, 28 Nov 2025 02:30:00 +0000", or "2025-11-28T02:30:00Z"): seconds since 1970, 0 when it can't be read.
pub fn when(s: &str) -> i64 {
    fn clock(t: &str) -> Option<i64> {
        let v: Vec<i64> = t.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
        (!v.is_empty() && v.len() <= 3).then(|| v[0] * 3600 + v.get(1).unwrap_or(&0) * 60 + v.get(2).unwrap_or(&0))
    }
    fn zone(z: &str) -> i64 {
        let (sign, n) = match z.as_bytes().first() {
            Some(b'+') => (1, &z[1..]),
            Some(b'-') => (-1, &z[1..]),
            _ => return 3600 * [("EST", -5), ("EDT", -4), ("CST", -6), ("CDT", -5), ("MST", -7), ("MDT", -6), ("PST", -8), ("PDT", -7)].iter().find(|x| x.0 == z).map_or(0, |x| x.1),
        };
        let n: i64 = n.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
        sign * (n / 100 * 3600 + n % 100 * 60)
    }
    let s = s.trim();
    if s.as_bytes().get(4) == Some(&b'-') {
        let num = |r: std::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<i64>().ok());
        let (Some(y), Some(m), Some(d)) = (num(0..4), num(5..7), num(8..10)) else { return 0 };
        let rest = s.get(10..).unwrap_or("").trim_start_matches(['T', ' ']);
        let at = rest.find(['Z', '+', '-']).unwrap_or(rest.len());
        let t = clock(rest[..at].split('.').next().unwrap_or("")).unwrap_or(0);
        return days(y, m, d) * 86400 + t - if rest[at..].starts_with('Z') { 0 } else { zone(&rest[at..]) };
    }
    let mut p: Vec<&str> = s.split(|c: char| c == ',' || c.is_whitespace()).filter(|x| !x.is_empty()).collect();
    if p.first().is_some_and(|x| x.chars().all(|c| c.is_ascii_alphabetic())) {
        p.remove(0);
    }
    if p.len() < 3 {
        return 0;
    }
    let d: i64 = p[0].parse().unwrap_or(0);
    let m = MONTHS.iter().position(|x| p[1].get(..3).is_some_and(|w| w.eq_ignore_ascii_case(x)));
    let mut y: i64 = p[2].parse().unwrap_or(0);
    if (0..100).contains(&y) {
        y += if y < 50 { 2000 } else { 1900 };
    }
    match m {
        Some(m) if d > 0 => days(y, m as i64 + 1, d) * 86400 + p.get(3).and_then(|x| clock(x)).unwrap_or(0) - p.get(4).map_or(0, |x| zone(x)),
        _ => 0,
    }
}

// a day as a row says it: "28 Nov", with its year when it isn't this one's
pub(crate) fn day(t: i64, this_year: i64) -> String {
    let (y, m, d) = civil(t.div_euclid(86400));
    if y == this_year { format!("{d} {}", MONTHS[m - 1]) } else { format!("{d} {} {y}", MONTHS[m - 1]) }
}

pub(crate) fn this_year() -> i64 {
    civil(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) / 86400).0
}

/// An Apple picture's address with its first "<w>x<h>bb" as 600x600bb (they come in any size asked).
pub fn sized(a: &str) -> String {
    let b = a.as_bytes();
    for i in 1..b.len() {
        if b[i] != b'x' || !b[i - 1].is_ascii_digit() {
            continue;
        }
        let mut j = i + 1;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > i + 1 && a[j..].starts_with("bb") {
            let mut k = i;
            while k > 0 && b[k - 1].is_ascii_digit() {
                k -= 1;
            }
            return format!("{}600x600bb{}", &a[..k], &a[j + 2..]);
        }
    }
    a.to_string()
}

// a search's words: letters, digits and spaces only (the page's terms, for the Archive's search)
fn terms(q: &str) -> String {
    q.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { ' ' }).collect::<String>().trim().to_string()
}

fn dec(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    let hex = |c: Option<&u8>| c.and_then(|&c| (c as char).to_digit(16));
    while i < b.len() {
        match (b[i], hex(b.get(i + 1)), hex(b.get(i + 2))) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

// a book's or a concert's id, from its file's address (https://archive.org/download/<id>/…)
fn archive_id(url: &str) -> String {
    url.strip_prefix("https://archive.org/download/").and_then(|r| r.split('/').next()).map(dec).unwrap_or_default()
}

fn file_url(id: &str, name: &str) -> String {
    format!("{ARCHIVE}/download/{}/{}", net::enc(id), name.split('/').map(net::enc).collect::<Vec<_>>().join("/"))
}

fn art_track(a: &str) -> Track {
    Track { id: format!("art:{a}"), art: a.to_string(), ..Default::default() }
}

fn card(kind: Kind, v: &Value) -> Card {
    let (name, sub) = match kind {
        Kind::Pods => (s(v, "name"), s(v, "artist").to_string()),
        Kind::Books => (s(v, "title"), s(v, "author").to_string()),
        Kind::Lives => (s(v, "band"), ["venue", "place", "date"].iter().map(|k| s(v, k)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" | ")),
        Kind::Radio => (s(v, "name"), s(v, "sub").to_string()),
    };
    Card { name: name.to_string(), sub, pic: Sleeve { art: s(v, "art").to_string(), icon: kind.icon(), label: name.to_string() }, act: Act::Pick(v.clone()) }
}

// how far a card's ring has turned: it turns while the pointer's on its card (as pages.rs's cards)
fn turning(ctx: &egui::Context, key: &str, on: bool) -> f32 {
    let step = if on { ctx.input(|i| i.stable_dt) * TAU / 30. } else { 0. };
    ctx.data_mut(|d| {
        let a = d.get_temp_mut_or(egui::Id::unique((key, "t")), 0f32);
        *a += step;
        *a
    })
}

// ---------- what's asked of the internet (each on a thread of its own, every request through net::*) ----------
fn fetch(key: &str, extra: &str) -> Result<Got, String> {
    let (what, arg) = key.split_once(':').unwrap_or((key, ""));
    match what {
        "pods" => pod_top(),
        "podfind" => pod_search(arg),
        "books" => book_search(""),
        "bookfind" => book_search(arg),
        "lives" => live_search("", 30),
        "livefind" => live_search(arg, 40),
        "liveof" => live_search(arg, 12), // (Search's strip: an artist's)
        "radio" => crate::stations::search("", 30),
        "radiofind" => crate::stations::search(arg, 40),
        "station" => crate::stations::show_of(extra),
        "audius" => crate::audius::search(arg).map(|l| Got::Songs(Arc::new(l))),
        "feed" => feed_of(arg, extra),
        "book" => book_of(arg),
        "concert" => concert_of(arg),
        _ => Err("not one of its own".into()),
    }
}

fn json_of(url: &str, headers: &[(&str, &str)], who: &str) -> Result<Value, String> {
    let body = net::get(url, headers)?;
    serde_json::from_str(&body).map_err(|_| format!("{who} didn't answer"))
}

// Apple's directory (the page's itunes()): its answer's results, asked once more when the first try fails — not when it says no
fn itunes(path: &str, pairs: &[(&str, &str)]) -> Result<Vec<Value>, String> {
    search::asked();
    let mut all = vec![("media", "podcast"), ("country", search::country())];
    all.extend_from_slice(pairs);
    let url = format!("https://itunes.apple.com/{path}?{}", net::query(&all));
    let j = json_of(&url, &[], "Apple").or_else(|e| if e.starts_with("HTTP ") { Err(e) } else { json_of(&url, &[], "Apple") })?;
    Ok(j["results"].as_array().cloned().unwrap_or_default())
}

// a show as the page keeps it: { id, feed, name, artist, art, genre }
fn pod_of(p: &Value) -> Value {
    let art = [s(p, "artworkUrl600"), s(p, "artworkUrl100")].into_iter().find(|x| !x.is_empty()).unwrap_or("");
    json!({ "id": p["collectionId"], "feed": s(p, "feedUrl"), "name": s(p, "collectionName"), "artist": s(p, "artistName"), "art": sized(art), "genre": s(p, "primaryGenreName") })
}

/// Apple's podcasts by a name, each as the page keeps a followed one (Import's Everything from Spotify: the shows
/// followed there, found here — bridge/spotify.rs).
pub(crate) fn pods_named(term: &str) -> Result<Vec<Value>, String> {
    pod_search(term).map(|g| if let Got::Cards(l) = g { l.to_vec() } else { Vec::new() })
}

fn pod_search(term: &str) -> Result<Got, String> {
    let l = itunes("search", &[("entity", "podcast"), ("term", term), ("limit", "30")])?;
    Ok(Got::Cards(Arc::new(l.iter().filter(|p| !s(p, "feedUrl").is_empty()).map(pod_of).collect())))
}

// Apple's chart for this country: its older feed first, its newer one when that doesn't answer; then each show's entry
fn pod_top() -> Result<Got, String> {
    let cc = search::country().to_lowercase();
    let mut ids: Vec<u64> = json_of(&format!("https://itunes.apple.com/{cc}/rss/toppodcasts/limit=50/json"), &[], "Apple")
        .ok()
        .and_then(|j| j["feed"]["entry"].as_array().map(|l| l.iter().filter_map(|e| s(&e["id"]["attributes"], "im:id").parse().ok()).filter(|&n| n > 0).collect()))
        .unwrap_or_default();
    if ids.is_empty() {
        let cc = if cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_lowercase()) { cc } else { "us".into() };
        let j = json_of(&format!("https://rss.marketingtools.apple.com/api/v2/{cc}/podcasts/top/50/podcasts.json"), &[("User-Agent", net::UA)], "Apple's chart").map_err(|e| if e == "offline" { e } else { "Apple's chart didn't answer".into() })?;
        ids = j["feed"]["results"].as_array().map(|l| l.iter().filter_map(|x| s(x, "id").parse().ok()).collect()).unwrap_or_default();
    }
    let list = ids.iter().take(50).map(u64::to_string).collect::<Vec<_>>().join(",");
    let found = itunes("lookup", &[("entity", "podcast"), ("id", list.as_str())])?;
    let shows = ids.iter().filter_map(|id| found.iter().find(|f| f["collectionId"].as_u64() == Some(*id))).filter(|f| !s(f, "feedUrl").is_empty()).map(pod_of);
    Ok(Got::Cards(Arc::new(shows.collect())))
}

fn feed_of(url: &str, apple: &str) -> Result<Got, String> {
    if !outside(url) {
        return Err("not a feed address".into());
    }
    let ask = |most: usize| {
        let (mut at, mut n, mut cut) = (0, 0, false);
        let mut b = net::till(url, &[("User-Agent", "NetherFlow/1 (podcasts)"), ("Accept", "application/rss+xml, application/xml, text/xml, */*")], |b| {
            cut = upto(b, &mut at, &mut n, most);
            cut
        })
        .map_err(|e| (e, false))?;
        if cut {
            b.truncate(at);
            b.extend_from_slice(b"</channel></rss>");
        }
        read_feed(&String::from_utf8_lossy(&b), apple).map_err(|e| (e, cut))
    };
    // (cut short it doesn't read as one: the whole of it)
    ask(NEWEST).or_else(|(e, cut)| if cut && e == NO_FEED { ask(usize::MAX) } else { Err((e, cut)) }).map(|s| Got::Show(Arc::new(s))).map_err(|e| e.0)
}

const NEWEST: usize = 400; // (as many of a show's episodes as its page has)
const NO_FEED: &str = "that isn't a podcast feed";

// Has as much of a feed come as its page has: `most` items (`n` of them ended so far, the last of them at `at`), its own
// name before them? The rest isn't waited for: a feed may hold every episode there ever was, 13 MB and more.
fn upto(b: &[u8], at: &mut usize, n: &mut usize, most: usize) -> bool {
    let find = |b: &[u8], w: &[u8]| b.windows(w.len()).position(|x| x == w);
    while *n < most {
        let Some(i) = find(&b[*at..], b"</item>") else {
            *at = (*at).max(b.len().saturating_sub(6));
            return false;
        };
        (*at, *n) = (*at + i + 7, *n + 1);
    }
    find(b, b"<item").is_some_and(|i| find(&b[..i], b"<title").is_some())
}

// an element of a feed by its name as the page asks for it ("title", "itunes:image": the iTunes namespace's)
fn is(n: &roxmltree::Node, q: &str) -> bool {
    let t = n.tag_name();
    n.is_element()
        && match q.strip_prefix("itunes:") {
            Some(local) => t.name() == local && t.namespace().is_some_and(|u| u.to_ascii_lowercase().contains("itunes.com/dtds/podcast")),
            None => t.name() == q && t.namespace().is_none(),
        }
}

fn kid<'a, 'i>(e: roxmltree::Node<'a, 'i>, q: &str) -> Option<roxmltree::Node<'a, 'i>> {
    e.children().find(|c| is(c, q))
}

// its words, all of them (textContent), trimmed
fn kid_text(e: roxmltree::Node, q: &str) -> String {
    kid(e, q).map_or(String::new(), |k| k.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<String>().trim().to_string())
}

/// A podcast's feed read as the page reads it (its feedOf): the show, and of its newest 400 items those that are sound.
/// apple: Apple's own picture of the show, which its episodes take first.
pub fn read_feed(xml: &str, apple: &str) -> Result<Show, String> {
    let bad = || NO_FEED.to_string();
    let doc = roxmltree::Document::parse_with_options(xml, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|_| bad())?;
    let ch = doc.descendants().find(|n| is(n, "channel")).ok_or_else(bad)?;
    let name = Some(kid_text(ch, "title")).filter(|x| !x.is_empty()).unwrap_or_else(|| "Podcast".into());
    let by = kid_text(ch, "itunes:author");
    let image = https_only(kid(ch, "itunes:image").and_then(|i| i.attribute("href")).unwrap_or(""));
    let art = if image.is_empty() { https_only(&kid(ch, "image").map_or(String::new(), |i| kid_text(i, "url"))) } else { image };
    let lead = apple.strip_prefix("https://").and_then(|r| r.split_once('/')).is_some_and(|(h, _)| h.ends_with(".mzstatic.com") && h.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)));
    let lead = if lead { apple } else { "" };
    let mut eps = Vec::new();
    for it in ch.descendants().filter(|n| is(n, "item")).take(NEWEST) {
        let Some(enc) = kid(it, "enclosure") else { continue };
        let (src, ty) = (enc.attribute("url").unwrap_or(""), enc.attribute("type").unwrap_or(""));
        let sound = format!("{ty}{src}").to_lowercase();
        if !(src.starts_with("http://") || src.starts_with("https://")) || !["audio", "mpeg", "mp3", "m4a", "aac", "ogg", "opus"].iter().any(|k| sound.contains(k)) {
            continue; // (a video's, or no address: not an episode it can play)
        }
        let guid = kid_text(it, "guid");
        let own = https_only(kid(it, "itunes:image").and_then(|i| i.attribute("href")).unwrap_or(""));
        let pick = |l: [&str; 3]| l.into_iter().find(|x| !x.is_empty()).unwrap_or("").to_string();
        let summary = kid_text(it, "itunes:summary");
        let about = cut(&plain_text(&if summary.is_empty() { kid_text(it, "description") } else { summary }), 300);
        let t = Track {
            id: format!("ep:{}", ep_hash(if guid.is_empty() { src } else { &guid })),
            title: Some(kid_text(it, "title")).filter(|x| !x.is_empty()).unwrap_or_else(|| "Episode".into()),
            artist: name.clone(),
            album: if by.is_empty() { name.clone() } else { by.clone() },
            art: pick([lead, &own, &art]),
            dur: ms(hms(&kid_text(it, "itunes:duration"))),
            ep: src.to_string(),
            about,
            ..Default::default()
        };
        eps.push(Ep { t, pic: pick([&own, lead, &art]), when: when(&kid_text(it, "pubDate")), mime: ty.to_string() });
    }
    Ok(Show { about: cut(&plain_text(&kid_text(ch, "description")), 500), name, by, art, eps: Arc::new(eps), ..Default::default() })
}

// the Archive's search (advancedsearch), its most listened first
fn archive_search(query: &str, fields: &[&str], rows: u32) -> Result<Vec<Value>, String> {
    let fl: String = fields.iter().map(|f| format!("&fl%5B%5D={f}")).collect();
    let url = format!("{ARCHIVE}/advancedsearch.php?q={}{fl}&sort%5B%5D=downloads+desc&rows={rows}&output=json", net::enc(query));
    Ok(json_of(&url, &[], "the Internet Archive")?["response"]["docs"].as_array().cloned().unwrap_or_default())
}

// LibriVox's books at the Internet Archive (the page's bookSearch): the most listened, or those whose title or author has
// the words — collections and one-file copies left out
fn book_search(q: &str) -> Result<Got, String> {
    let t = terms(q);
    let query = format!("collection:librivoxaudio AND mediatype:audio{}", if t.is_empty() { String::new() } else { format!(" AND (title:({t}) OR creator:({t}))") });
    let docs = archive_search(&query, &["identifier", "title", "creator"], 40)?;
    let books = docs.iter().filter(|d| {
        let id = s(d, "identifier").to_lowercase();
        !id.is_empty() && !id.contains("collection") && !id.contains("m4b")
    });
    Ok(Got::Cards(Arc::new(books.map(|d| json!({ "id": s(d, "identifier"), "title": str_of(&d["title"]), "author": first(&d["creator"]), "art": format!("{ARCHIVE}/services/img/{}", s(d, "identifier")) })).collect())))
}

// the Live Music Archive's shows (the page's liveSearch): the most listened, or a band's
fn live_search(q: &str, rows: u32) -> Result<Got, String> {
    let t = terms(q);
    let query = format!("collection:etree AND mediatype:etree{}", if t.is_empty() { String::new() } else { format!(" AND creator:({t})") });
    let docs = archive_search(&query, &["identifier", "creator", "date", "venue", "coverage"], rows)?;
    let shows = docs.iter().filter(|d| !s(d, "identifier").is_empty());
    Ok(Got::Cards(Arc::new(shows.map(|d| json!({ "id": s(d, "identifier"), "band": live_text(&d["creator"]), "date": cut(&str_of(&d["date"]), 10), "venue": live_text(&d["venue"]), "place": live_text(&d["coverage"]), "art": "" })).collect())))
}

// a file's number in its item ("3/12", "03"); none, last
fn track_no(x: &Value) -> u64 {
    let n: String = str_of(&x["track"]).split('/').next().unwrap_or("").trim().chars().take_while(char::is_ascii_digit).collect();
    n.parse().ok().filter(|&n| n > 0).unwrap_or(1_000_000)
}

fn in_order(files: &mut [&Value]) {
    files.sort_by(|a, b| track_no(a).cmp(&track_no(b)).then_with(|| s(a, "name").cmp(s(b, "name"))));
}

fn book_of(id: &str) -> Result<Got, String> {
    let j = json_of(&format!("{ARCHIVE}/metadata/{}", net::enc(id)), &[], "the Internet Archive")?;
    Ok(Got::Show(Arc::new(book_from(id, &j))))
}

/// A book as the Archive's metadata has it (the page's bookOf): its chapters in order, its 64 kbps copies (else its VBR).
pub fn book_from(id: &str, j: &Value) -> Show {
    let (m, files) = (&j["metadata"], j["files"].as_array().cloned().unwrap_or_default());
    let form = ["64Kbps MP3", "VBR MP3"].into_iter().find(|f| files.iter().any(|x| s(x, "format") == *f));
    let mut ch: Vec<&Value> = files.iter().filter(|x| form.map_or_else(|| s(x, "name").to_lowercase().ends_with(".mp3"), |f| s(x, "format") == f)).collect();
    in_order(&mut ch);
    // (its cover: its own picture by its download address, else the item's tile)
    let pic = files.iter().find(|x| s(x, "format") == "JPEG" && !s(x, "name").to_lowercase().contains("_thumb")).or_else(|| files.iter().find(|x| s(x, "format") == "Item Tile"));
    let title = plain_text(&Some(first(&m["title"])).filter(|x| !x.is_empty()).unwrap_or_else(|| id.to_string()));
    let author = plain_text(&first(&m["creator"]));
    let art = pic.map_or_else(|| format!("{ARCHIVE}/services/img/{id}"), |p| format!("{ARCHIVE}/download/{}/{}", net::enc(id), net::enc(s(p, "name"))));
    let eps = ch.iter().enumerate().map(|(i, x)| {
        let name = s(x, "name");
        let t = Track {
            id: format!("bk:{}", ep_hash(&format!("{id}/{name}"))),
            title: Some(plain_text(&str_of(&x["title"]))).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Chapter {}", i + 1)),
            artist: author.clone(),
            album: title.clone(),
            art: art.clone(),
            dur: ms(hms(&str_of(&x["length"]))),
            ep: file_url(id, name),
            ..Default::default()
        };
        Ep { t, mime: "audio/mpeg".into(), ..Default::default() }
    });
    let eps = Arc::new(eps.collect());
    Show { about: cut(&plain_text(&first(&m["description"])), 500), name: title, by: author, art, eps, ..Default::default() }
}

fn concert_of(id: &str) -> Result<Got, String> {
    let j = json_of(&format!("{ARCHIVE}/metadata/{}", net::enc(id)), &[], "the Internet Archive")?;
    Ok(Got::Show(Arc::new(concert_from(id, &j))))
}

/// A concert as the Archive's metadata has it (the page's concertOf): its songs in order (those it keeps back left out),
/// where and when, its licence, and whether the band keeps it for streaming only.
pub fn concert_from(id: &str, j: &Value) -> Show {
    let (m, files) = (&j["metadata"], j["files"].as_array().cloned().unwrap_or_default());
    let form = ["VBR MP3", "MP3", "Ogg Vorbis"].into_iter().find(|f| files.iter().any(|x| s(x, "format") == *f));
    let mut songs: Vec<&Value> = files.iter().filter(|x| form.is_some_and(|f| s(x, "format") == f) && str_of(&x["private"]) != "true").collect();
    in_order(&mut songs);
    let band = live_text(&m["creator"]);
    let place = join(&[live_text(&m["venue"]), live_text(&m["coverage"]), cut(&live_text(&m["date"]), 10)]);
    let licence = Some(live_text(&m["licenseurl"])).filter(|l| l.starts_with("http://") || l.starts_with("https://")).unwrap_or_default();
    let stream_only = str_of(&m["access-restricted-item"]) == "true";
    let eps = songs.iter().map(|x| {
        let name = s(x, "name");
        let bare = name.rfind('.').filter(|&i| i + 1 < name.len() && name[i + 1..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).map_or(name, |i| &name[..i]);
        let t = Track {
            id: format!("lv:{}", ep_hash(&format!("{id}/{name}"))),
            title: Some(plain_text(&str_of(&x["title"]))).filter(|t| !t.is_empty()).unwrap_or_else(|| bare.to_string()),
            artist: band.clone(),
            album: if place.is_empty() { "Live".into() } else { place.clone() },
            dur: ms(hms(&str_of(&x["length"]))),
            ep: file_url(id, name),
            no_save: stream_only, // (never saved here, by any way: saved.rs)
            ..Default::default()
        };
        Ep { t, mime: if form == Some("Ogg Vorbis") { "audio/ogg" } else { "audio/mpeg" }.into(), ..Default::default() }
    });
    let eps = Arc::new(eps.collect());
    Show { about: cut(&plain_text(&first(&m["description"])), 500), stream_only, name: band, place, licence, eps, ..Default::default() }
}

impl App {
    /// Once, as the app starts: a clock that says every second has gone (where the episode playing is: kept now and then).
    pub fn shows_start(&mut self) {
        let tx = self.tx.clone();
        let _ = std::thread::Builder::new().name("shows clock".into()).spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if tx.send(crate::Msg::Shows(Msg::Tick)).is_err() {
                return; // (the app's gone)
            }
        });
    }

    pub fn shows_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Open(v) => {
                let st = &mut self.shows;
                (st.open, st.about, st.home, st.player) = (None, false, false, false);
                st.q.clear();
                st.sent.clear();
                st.strips.clear();
                st.rows_at = None;
                st.got.retain(|_, x| !matches!(x.1, Some(Err(_)))); // (what failed: asked again)
                self.act(ctx, crate::Act::Open(v));
            }
            Act::Find(q) => (self.shows.q, self.shows.sent, self.shows.typed_at) = (q.clone(), q, self.t),
            Act::Lives(q, pick) => {
                self.shows_act(ctx, Act::Open(View::Concerts));
                self.shows.home = pick.is_some();
                self.shows_act(ctx, pick.map_or(Act::Find(q), Act::Pick));
            }
            Act::Radio(q, pick) => {
                self.shows_act(ctx, Act::Open(View::Radio));
                self.shows.home = pick.is_some();
                self.shows_act(ctx, pick.map_or(Act::Find(q), Act::Pick));
            }
            // (a talk track's show: its list opened, the show over it — a podcast's by the feed its episode was read from, else
            // the one followed by that name, else its name searched; a book's and a concert's by the id in its sound's address)
            Act::Player(t) => {
                let Some(kind) = Kind::of_track(&t) else { return };
                let card = self.talk_card(kind, &t);
                self.shows_act(ctx, Act::Open(kind.view()));
                match card {
                    Some(v) => self.shows_act(ctx, Act::Pick(v)),
                    None => self.shows_act(ctx, Act::Find(t.artist.clone())),
                }
                self.shows.player = true;
            }
            Act::Pick(v) => {
                if let Some(kind) = self.page.as_ref().and_then(Kind::of) {
                    let (key, _) = self.open_key(kind, &v);
                    if matches!(self.shows.got.get(&key), Some((_, Some(Err(_))))) {
                        self.shows.got.remove(&key);
                    }
                }
                (self.shows.open, self.shows.about, self.shows.rows_at, self.page_scroll) = (Some(v), false, None, 0.);
                self.shows.player = false; // (a card pressed: Back goes to its list)
            }
            // (an episode picked: its list plays from it, and the page closes — the player shows it, as the page has it)
            Act::Play(eps, i) => {
                let list: Vec<Track> = eps.iter().map(|e| e.t.clone()).collect();
                if let Some(t) = self.pl.play_list(&list, i) {
                    // (kept as the player's "from": the show's page, as it was opened — Resume)
                    self.shows.played = self.open_show().map(|(_, v, sh)| (self.page.clone().unwrap_or(View::Podcasts), v, sh.name.clone()));
                    (self.menu, self.from) = (None, self.shows.played.as_ref().map(|p| p.0.clone()));
                    self.start_page(t, 0.);
                }
            }
            // (the "from" link: that show's page again, scrolled to the episode playing — as a list's is, pages.rs)
            Act::Resume => {
                if let Some((view, v, _)) = self.shows.played.clone() {
                    self.shows_act(ctx, Act::Open(view));
                    self.shows_act(ctx, Act::Pick(v));
                    self.to_song = self.pl.current.as_ref().map(|c| c.id.clone());
                }
            }
            Act::Follow => {
                let Some((_, v, sh)) = self.open_show() else { return };
                let mut pods = self.kept(Kind::Pods);
                let feed = s(&v, "feed");
                if pods.iter().any(|x| s(x, "feed") == feed) {
                    pods.retain(|x| s(x, "feed") != feed);
                } else {
                    let mut p = v.clone();
                    p["name"] = json!(sh.name);
                    if !sh.art.is_empty() {
                        p["art"] = json!(sh.art);
                    }
                    if !sh.by.is_empty() {
                        p["artist"] = json!(sh.by);
                    }
                    pods.insert(0, p);
                }
                self.store.set(PODS, Value::Array(pods));
            }
            Act::Keep => {
                let Some((kind, v, sh)) = self.open_show() else { return };
                // (a station: in Your stations, or out — its card as it came)
                if kind == Kind::Radio {
                    let mut l = self.kept(kind);
                    let id = s(&v, "id");
                    if l.iter().any(|x| s(x, "id") == id) {
                        l.retain(|x| s(x, "id") != id);
                    } else {
                        l.insert(0, v.clone());
                    }
                    l.truncate(50);
                    return self.store.set(STATIONS, Value::Array(l));
                }
                let mut books = self.kept(Kind::Books);
                let id = s(&v, "id");
                if books.iter().any(|x| s(x, "id") == id) {
                    books.retain(|x| s(x, "id") != id);
                } else {
                    books.insert(0, json!({ "id": id, "title": sh.name, "author": sh.by, "art": sh.art }));
                }
                books.truncate(50);
                self.store.set(BOOKS, Value::Array(books));
            }
            Act::Again => self.shows.got.clear(),
            Act::About => self.shows.about = !self.shows.about,
            // (the page's openExternal: the default browser, at the Archive's page for it or its licence's)
            Act::Archive => {
                if let Some((_, v, _)) = self.open_show() {
                    self.open_link(&format!("{ARCHIVE}/details/{}", net::enc(s(&v, "id"))));
                }
            }
            Act::Licence => {
                if let Some((_, _, sh)) = self.open_show().filter(|x| !x.2.licence.is_empty()) {
                    self.open_link(&sh.licence); // (an http or https address only: concert_from)
                }
            }
            Act::Save(t) => {
                if let crate::Act::Saved(a) = self.saved_button(&t).2 {
                    self.saved_act(ctx, a);
                }
            }
            // (the page's setEpSpeed: the next of its speeds, kept; the episode playing goes at it at once, its pitch
            // kept — a concert's songs at their own)
            Act::Speed => {
                let v = SPEEDS[(SPEEDS.iter().position(|&x| x == self.ep_speed()).unwrap_or(1) + 1) % SPEEDS.len()];
                self.store.set("netherflow.epspeed", if v == 1. { String::new() } else { v.to_string() });
                if let Some(c) = self.pl.current.clone().filter(|c| !c.ep.is_empty() && !c.id.starts_with("lv:")) {
                    self.eng.send(json!({ "op": "rate", "id": 0, "v": v }));
                    self.status = format!("◆ {}{}", kind_words(&c.id), times(v));
                }
            }
        }
    }

    pub fn shows_msg(&mut self, m: Msg) {
        match m {
            Msg::Tick => self.ep_tick(),
            Msg::Got(key, r) => {
                let said = match &r {
                    Ok(Got::Cards(l)) => format!("{} found", l.len()),
                    Ok(Got::Show(sh)) => format!("{:?} | {} to play", sh.name, sh.eps.len()),
                    Ok(Got::Songs(l)) => format!("{} found", l.len()),
                    Err(e) => format!("failed {e}"),
                };
                self.note(format!("shows {key} | {said}"));
                self.shows.ahead.remove(&key);
                if let Some(x) = self.shows.got.get_mut(&key).filter(|x| !matches!(x.1, Some(Ok(_)))) {
                    x.1 = Some(r);
                }
            }
        }
    }

    /// A card or an episode about to be pressed (ahead.rs: near_act): a show's, a book's or a concert's page asked for as
    /// the press asks it — not on a phone's paid data, a show's list can be megabytes —; an episode's lines made. The sound
    /// of none of them is asked for before it plays, its host counts that as a listen; a station's, not even the line.
    pub(crate) fn shows_near(&mut self, a: Act) {
        let (kind, v) = match a {
            Act::Pick(v) => (self.page.as_ref().and_then(Kind::of), v),
            Act::Lives(_, Some(v)) => (Some(Kind::Lives), v),
            // (the library's tile: what its page asks for first)
            Act::Open(v) => {
                if let Some(key) = Kind::of(&v).map(top_key).filter(|k| !self.shows.got.contains_key(*k)) {
                    if self.page_room() {
                        self.note(format!("ahead page {key}"));
                        self.want(key, "");
                    }
                }
                return;
            }
            Act::Play(l, i) => return l.get(i).into_iter().for_each(|e| net::ready(&net::way(&e.t.ep))),
            _ => return,
        };
        let Some(kind) = kind.filter(|k| *k != Kind::Radio) else { return };
        let (key, extra) = self.open_key(kind, &v);
        if !self.shows.got.contains_key(&key) && !crate::phone::metered() && self.page_room() {
            self.note(format!("ahead page {key}"));
            self.want(&key, &extra);
        }
    }

    /// A song starts: the episode before is kept where it was left; a book begun goes into Your books, a concert played
    /// first in Your concerts (the page's playEpisode).
    pub fn shows_song(&mut self, t: &Track, at: f64) {
        if let Some(n) = self.shows.now.take() {
            if n.id != t.id && !n.live {
                self.ep_keep(&n.id, n.t, n.d > 0. && n.t >= n.d - 2.);
            }
        }
        if t.ep.is_empty() {
            return;
        }
        let live = t.id.starts_with("lv:") || t.id.starts_with("rd:"); // (a station has no place to be kept at)
        self.shows.now = Some(Now { id: t.id.clone(), t: at, d: t.dur, was: true, kept: self.t, done: false, live });
        let show = archive_id(&t.ep);
        if t.id.starts_with("bk:") && !show.is_empty() {
            let mut books = self.kept(Kind::Books);
            if !books.iter().any(|b| s(b, "id") == show) {
                books.insert(0, json!({ "id": show, "title": t.album, "author": t.artist, "art": t.art }));
                books.truncate(50);
                self.store.set(BOOKS, Value::Array(books));
            }
        }
        if live && !show.is_empty() {
            let mut lives = self.kept(Kind::Lives);
            if lives.first().is_none_or(|c| s(c, "id") != show) {
                lives.retain(|c| s(c, "id") != show);
                lives.insert(0, json!({ "id": show, "band": t.artist, "venue": t.album, "art": t.art }));
                lives.truncate(30);
                self.store.set(LIVES, Value::Array(lives));
            }
        }
    }

    /// An episode's sound (main.rs's load_song: a song with no file): its copy saved on this device, or through the app's
    /// own door — from where it was left, a concert's songs from their start. False: not an episode, or neither saved
    /// nor any internet (the song's own way then, which says it's offline).
    pub(crate) fn shows_load(&mut self, t: &Track, at: f64) -> bool {
        if t.ep.is_empty() {
            return false;
        }
        let file = self.saved_file(t);
        if file.is_none() && !net::on() {
            return false;
        }
        let kept = self.ep_pos(&t.id);
        let at = if t.id.starts_with("lv:") { 0. } else if at > 0. { at } else if kept > 0. && (t.dur <= 0. || kept < t.dur - 15.) { kept } else { 0. };
        let speed = if t.id.starts_with("lv:") { 1. } else { self.ep_speed() }; // (a concert's songs at their own speed)
        if let Some(f) = file {
            // (saved here: its own file, as the page's playEpisode plays the kept one)
            self.eng.play_src(0, &f, at);
            self.eng.send(json!({ "op": "rate", "id": 0, "v": speed }));
            self.status = format!("◆ {} | saved{}{}", kind_words(&t.id), times(speed), if at > 0. { format!(" | from {}", ui::mmss(at)) } else { String::new() });
            self.note(format!("episode {} | {} | from {at:.0} | saved | {f}", t.title, kind_words(&t.id)));
            return true;
        }
        let said = self.shows.got.values().find_map(|x| match &x.1 {
            Some(Ok(Got::Show(sh))) => sh.eps.iter().find(|e| e.t.ep == t.ep).map(|e| e.mime.clone()),
            _ => None,
        });
        let said = said.unwrap_or_default();
        let mime = mime_of(&said, &t.ep);
        door_open(&t.ep);
        let url = stream::address(self.door, &t.ep, mime);
        self.eng.play_src(0, &url, at);
        self.eng.send(json!({ "op": "rate", "id": 0, "v": speed }));
        self.fs = Some(crate::uploads::Ready { url, vid: String::new(), itag: 0, mime: kind_of(&said, &t.ep).into(), bitrate: 0, dur: t.dur, loud: 0. });
        self.status = format!("◆ {}{}{}", kind_words(&t.id), times(speed), if at > 0. { format!(" | from {}", ui::mmss(at)) } else { String::new() });
        self.note(format!("episode {} | {} | from {at:.0} | {mime} | {}", t.title, kind_words(&t.id), t.ep));
        true
    }

    /// The player's "from" for an episode: its show's title, while it's the show the episode was played from.
    pub(crate) fn shows_from_name(&self, v: &View) -> Option<String> {
        self.shows.played.as_ref().filter(|p| p.0 == *v && !p.2.is_empty()).map(|p| p.2.clone())
    }

    /// Whether a show's page is open over its list: it comes in and goes as a page does (smooth.rs)
    pub(crate) fn show_open(&self) -> bool {
        self.shows.open.is_some()
    }

    /// The words of a talk track's way to its show, in its options and on the player's artist line (None: not a talk
    /// track — a song's artist has a page of their own in the catalogue, a show has none).
    pub fn talk_words(t: &Track) -> Option<&'static str> {
        Some(["Go to show", "Go to book", "Go to concert", "Go to station"][Kind::of_track(t)? as usize])
    }

    // the card of the show a talk track is of, as a list's card is: a book's and a concert's from the id in its sound's
    // address; a podcast's from the feed it was read from (the shows asked for in this run), else the one followed by that name
    fn talk_card(&self, kind: Kind, t: &Track) -> Option<Value> {
        match kind {
            Kind::Books | Kind::Lives => {
                let id = archive_id(&t.ep);
                if id.is_empty() {
                    return None;
                }
                Some(if kind == Kind::Books { json!({ "id": id, "title": t.album, "author": t.artist, "art": t.art }) } else { json!({ "id": id, "band": t.artist, "venue": t.album, "art": t.art }) })
            }
            Kind::Radio => Some(crate::stations::card_of(t)),
            Kind::Pods => {
                let read = self.shows.got.iter().find_map(|(k, x)| match (&x.1, k.strip_prefix("feed:")) {
                    (Some(Ok(Got::Show(sh))), Some(feed)) if sh.eps.iter().any(|e| e.t.id == t.id) => Some(json!({ "feed": feed, "name": sh.name, "artist": sh.by, "art": sh.art })),
                    _ => None,
                });
                read.or_else(|| self.kept(Kind::Pods).into_iter().find(|p| s(p, "name") == t.artist))
            }
        }
    }

    /// Back (Esc) on one of its pages: a show open over its list closes — the list as it opens, its find box empty (the
    /// page draws it afresh); the list goes back to the library.
    pub(crate) fn shows_back(&mut self, v: View) -> Option<View> {
        if std::mem::take(&mut self.shows.player) {
            // (the show opened from the player — or its name searched in the list, when it wasn't known: the player again)
            let st = &mut self.shows;
            (st.open, st.about, st.rows_at) = (None, false, None);
            st.q.clear();
            st.sent.clear();
            return None;
        }
        match self.shows.open.take() {
            Some(_) => {
                let st = &mut self.shows;
                (st.about, st.rows_at) = (false, None);
                st.q.clear();
                st.sent.clear();
                Some(if std::mem::take(&mut st.home) { View::Library } else { v })
            }
            None => Some(View::Library),
        }
    }

    /// The library's tiles for the three (pages.rs): what a press opens, how many are kept (its count), the words under it.
    pub(crate) fn shows_tile(&self, name: &str) -> Option<(crate::Act, Option<String>, String)> {
        let (kind, view, sub) = match name {
            "Podcasts" => (Kind::Pods, View::Podcasts, None),
            "Audiobooks" => (Kind::Books, View::Audiobooks, Some("Free classics, read by volunteers")),
            "Live concerts" => (Kind::Lives, View::Concerts, Some("Free shows, most taped by fans")),
            "Radio" => (Kind::Radio, View::Radio, Some("Live stations from around the world")),
            _ => return None,
        };
        let n = self.kept(kind).len();
        let sub = sub.map_or_else(|| if n > 0 { format!("{n} followed") } else { "Shows, from where you left off".into() }, str::to_string);
        Some((crate::Act::Shows(Act::Open(view)), (n > 0).then(|| n.to_string()), sub))
    }

    /// A Settings row of this part's: none.
    pub fn shows_row(&self, _label: &str) -> Option<String> {
        None
    }

    pub fn shows_set(&mut self, _ctx: &egui::Context, _label: &str, _v: &str) -> bool {
        false
    }

    /// The tests' --do names: podcasts, audiobooks, concerts, stations (a page); showfind:<words>; showfound:n, showmine:n, showtop:n
    /// (a card); showep:n, shownew:n (an episode played); showgo (the first button); goshow ("Go to show"); showfollow, showkeep, showabout,
    /// showagain, showspeed, showsave, showarchive, showlicence.
    pub fn shows_named(&self, name: &str, arg: &str) -> Option<Act> {
        let n = arg.parse::<usize>().unwrap_or(0);
        let kind = self.page.as_ref().and_then(Kind::of);
        let cards = |key: &str| -> Option<Value> {
            match self.shows.got.get(key)?.1.as_ref()? {
                Ok(Got::Cards(l)) => l.get(n).cloned(),
                _ => None,
            }
        };
        Some(match name {
            "podcasts" => Act::Open(View::Podcasts),
            "audiobooks" => Act::Open(View::Audiobooks),
            "concerts" => Act::Open(View::Concerts),
            "stations" => Act::Open(View::Radio),
            "showfind" => Act::Find(arg.to_string()),
            "showfound" => Act::Pick(cards(&find_key(kind?, &self.shows.sent))?),
            "showtop" => Act::Pick(cards(top_key(kind?))?),
            "showmine" => Act::Pick(self.kept(kind?).get(n)?.clone()),
            "showep" => {
                let (_, _, sh) = self.open_show()?;
                (n < sh.eps.len()).then(|| Act::Play(sh.eps.clone(), n))?
            }
            "shownew" => {
                let l = self.fresh()?;
                (n < l.len()).then(|| Act::Play(Arc::new(l), n))?
            }
            // (goshow: "Go to show" of the episode whose options are open, or of the one playing — the player's artist line)
            "goshow" => Act::Player(self.menu.as_ref().map(|m| m.t.clone()).or_else(|| self.pl.current.clone())?),
            "showgo" => {
                let (k, _, sh) = self.open_show()?;
                Act::Play(sh.eps.clone(), self.go(k, &sh)?.1)
            }
            "showfollow" => Act::Follow,
            "showkeep" => Act::Keep,
            "showabout" => Act::About,
            "showagain" => Act::Again,
            "showspeed" => Act::Speed,
            "showarchive" => Act::Archive,
            "showlicence" => Act::Licence,
            "showsave" => {
                let (_, _, sh) = self.open_show()?;
                Act::Save(sh.eps.get(n).filter(|_| !sh.stream_only)?.t.clone())
            }
            _ => return None,
        })
    }

    /// Its lines in the tests' log: the page open (what it shows), and the episode playing (where it is, where it's kept).
    pub fn shows_log(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(kind) = self.page.as_ref().and_then(Kind::of) {
            let got = |key: &str| {
                self.shows.got.get(key).map_or("-".to_string(), |x| match &x.1 {
                    None => "loading".into(),
                    Some(Ok(Got::Cards(l))) => l.len().to_string(),
                    Some(Ok(Got::Songs(l))) => l.len().to_string(),
                    Some(Ok(Got::Show(sh))) => sh.eps.len().to_string(),
                    Some(Err(e)) => fail_words(e),
                })
            };
            match &self.shows.open {
                None => {
                    let found = if self.shows.sent.trim().is_empty() { "-".into() } else { got(&find_key(kind, &self.shows.sent)) };
                    let mine = self.kept(kind).len();
                    let new = if kind == Kind::Pods && mine > 0 { self.fresh().map_or("loading".into(), |l| l.len().to_string()) } else { "-".into() };
                    out.push(format!("   shows {} | find {:?} | found {found} | mine {mine} | new {new} | top {}", ["Podcasts", "Audiobooks", "Live concerts", "Radio"][kind as usize], self.shows.sent, got(top_key(kind))));
                }
                Some(v) => {
                    let (key, _) = self.open_key(kind, v);
                    let word = ["podcast", "audiobook", "concert", "station"][kind as usize];
                    match self.shows.got.get(&key).and_then(|x| x.1.as_ref()) {
                        Some(Ok(Got::Show(sh))) => {
                            let go = self.go(kind, sh).map_or("-".into(), |(w, i)| format!("{w} ({})", i + 1));
                            let more = match kind {
                                Kind::Pods => format!("following {}", self.kept(kind).iter().any(|x| s(x, "feed") == s(v, "feed"))),
                                Kind::Books => format!("in your books {}", self.kept(kind).iter().any(|x| s(x, "id") == s(v, "id"))),
                                Kind::Lives => format!("{} | {} | licence {}", sh.place, credit(sh.stream_only), !sh.licence.is_empty()),
                                Kind::Radio => format!("kept {}", self.kept(kind).iter().any(|x| s(x, "id") == s(v, "id"))),
                            };
                            out.push(format!("   {word} {:?} | {} {} | go {go} | {more}", sh.name, ["episodes", "chapters", "songs", "streams"][kind as usize], sh.eps.len()));
                        }
                        r => out.push(format!("   {word} {:?} | {}", v, r.map_or("loading".into(), |r| r.as_ref().err().map_or("?".into(), |e| fail_words(e))))),
                    }
                }
            }
        }
        if let Some(c) = self.pl.current.as_ref().filter(|c| !c.ep.is_empty()) {
            let kept = self.store.json(EPPOS).get(&c.id).map_or("-".to_string(), Value::to_string);
            let (word, of) = if c.id.starts_with("bk:") { ("audiobook", &c.album) } else if c.id.starts_with("lv:") { ("concert", &c.artist) } else if c.id.starts_with("rd:") { ("station", &c.title) } else { ("podcast", &c.artist) };
            out.push(format!("   episode {:?} | {word} {of:?} | {} of {} | at {:.1} | kept {kept}", c.title, self.pl.qi + 1, self.pl.queue.len(), self.clock().0));
        }
        out
    }

    // ---------- what's kept ----------
    fn kept(&self, kind: Kind) -> Vec<Value> {
        self.store.json(kind.key()).as_array().cloned().unwrap_or_default()
    }

    // where an episode was left: seconds, -1 played to the end, 0 not begun
    pub(crate) fn ep_pos(&self, id: &str) -> f64 {
        self.store.json(EPPOS).get(id).and_then(Value::as_f64).unwrap_or(0.)
    }

    // kept where it was left (the page's epKeep): not before 5 s in, and one played to the end stays so till 30 s into it
    // again; 600 at most
    fn ep_keep(&mut self, id: &str, at: f64, done: bool) {
        let at = if done { -1 } else { at.max(0.).floor() as i64 };
        if !done && (at < 5 || self.ep_pos(id) == -1. && at < 30) {
            return;
        }
        let mut m = self.store.json(EPPOS).as_object().cloned().unwrap_or_default();
        m.insert(id.to_string(), json!(at));
        // ponytail: past 600 the first by name go, not the oldest (the store keeps no order); a date beside each if it matters
        while m.len() > 600 {
            let Some(k) = m.keys().find(|k| *k != id).cloned() else { break };
            m.remove(&k);
        }
        self.store.set(EPPOS, Value::Object(m));
    }

    // each second: the episode playing kept every 10 s while it plays, when it's paused, and at its end (played)
    fn ep_tick(&mut self) {
        let Some(n) = &self.shows.now else { return };
        if n.live || self.pl.current.as_ref().is_none_or(|c| c.id != n.id) {
            return;
        }
        let (id, was, kept, done) = (n.id.clone(), n.was, n.kept, n.done);
        let ((t, d), playing) = (self.clock(), self.playing);
        let end = d > 0. && t >= d - 1.;
        let mut kept_at = kept;
        if end && !done {
            self.ep_keep(&id, t, true);
        } else if !end && ((playing && self.t - kept >= 10.) || (was && !playing)) {
            self.ep_keep(&id, t, false);
            kept_at = self.t;
        }
        if let Some(n) = &mut self.shows.now {
            (n.t, n.d, n.was, n.kept, n.done) = (t, d, playing, kept_at, end); // (heard back from its end: played to it again later, kept as played again)
        }
    }

    fn ep_speed(&self) -> f64 {
        self.store.get("netherflow.epspeed").parse::<f64>().ok().filter(|v| SPEEDS.contains(v)).unwrap_or(1.)
    }

    // the open one's first button: its words, and which it plays (an episode begun, else the first not played to the end;
    // a concert from its first song)
    fn go(&self, kind: Kind, sh: &Show) -> Option<(&'static str, usize)> {
        if sh.eps.is_empty() {
            return None;
        }
        if kind == Kind::Lives {
            return Some(("Play the show", 0));
        }
        if kind == Kind::Radio {
            return Some(("Listen live", 0));
        }
        let pos = |e: &Ep| self.ep_pos(&e.t.id);
        let next = sh.eps.iter().position(|e| pos(e) > 0.).or_else(|| sh.eps.iter().position(|e| pos(e) != -1.)).unwrap_or(0);
        let begun = pos(&sh.eps[next]) > 0.;
        Some(match kind {
            Kind::Pods => (if begun { "Continue" } else { "Play latest" }, next),
            _ => (if begun || next != 0 { "Continue" } else { "Start listening" }, next),
        })
    }

    // what a card opens: what's asked for it, and (a show) Apple's picture of it
    fn open_key(&self, kind: Kind, v: &Value) -> (String, String) {
        match kind {
            Kind::Pods => {
                let feed = s(v, "feed");
                let art = Some(s(v, "art")).filter(|a| !a.is_empty()).map(str::to_string).unwrap_or_else(|| self.kept(Kind::Pods).iter().find(|p| s(p, "feed") == feed).map_or(String::new(), |p| s(p, "art").to_string()));
                (format!("feed:{feed}"), art)
            }
            Kind::Books => (format!("book:{}", s(v, "id")), String::new()),
            Kind::Lives => (format!("concert:{}", s(v, "id")), String::new()),
            Kind::Radio => (format!("station:{}", s(v, "id")), v.to_string()), // (what it's made from: no ask of the internet)
        }
    }

    // the show open over its page, once it has come
    fn open_show(&self) -> Option<(Kind, Value, Arc<Show>)> {
        let kind = self.page.as_ref().and_then(Kind::of)?;
        let v = self.shows.open.clone()?;
        let (key, _) = self.open_key(kind, &v);
        match self.shows.got.get(&key)?.1.as_ref()? {
            Ok(Got::Show(sh)) => Some((kind, v, sh.clone())),
            _ => None,
        }
    }

    // what a request brings, asked once (again after 20 minutes, as the page's xGet keeps it; what failed: when its page is
    // opened again, or Try again) — None while it comes
    fn want(&mut self, key: &str, extra: &str) -> Option<Result<Got, String>> {
        // (asked for ahead, and a second and a half on its way now that it's wanted: asked for once more alongside, as
        // what's pressed is — net.rs; Apple's lists never)
        let ahead = net::unwaited();
        let slow = !ahead && !key.starts_with("pod") && self.shows.got.get(key).is_some_and(|x| x.1.is_none() && self.t - x.0 > 1.5) && self.shows.ahead.remove(key);
        let fresh = !slow && self.shows.got.get(key).is_some_and(|x| x.1.is_none() || self.t - x.0 < 1200.);
        if !fresh {
            let t = self.t;
            if self.shows.got.len() > 50 {
                self.shows.got.retain(|_, x| x.1.is_none() || t - x.0 < 1200.); // (answers past 20 minutes: asked again if wanted)
            }
            if net::on() {
                if ahead {
                    self.shows.ahead.insert(key.to_string());
                }
                self.shows.got.insert(key.to_string(), (self.t, None));
                let (tx, ctx, key, extra) = (self.tx.clone(), self.ctx.clone(), key.to_string(), extra.to_string());
                std::thread::spawn(net::as_here(move || {
                    let r = fetch(&key, &extra);
                    let _ = tx.send(crate::Msg::Shows(Msg::Got(key, r)));
                    ctx.request_repaint();
                }));
            } else {
                self.shows.got.insert(key.to_string(), (self.t, Some(Err("offline".into()))));
            }
        }
        self.shows.got.get(key).and_then(|x| x.1.clone())
    }

    // the newest episodes of the shows followed (the first 12, each one's newest 5): the newest 15 (None: their feeds
    // coming — one that takes over three seconds isn't waited for, its episodes join the others when it's here)
    fn fresh(&self) -> Option<Vec<Ep>> {
        let (mut all, mut late) = (Vec::new(), false);
        for p in self.kept(Kind::Pods).iter().take(12) {
            match self.shows.got.get(&format!("feed:{}", s(p, "feed"))) {
                Some((_, Some(Ok(Got::Show(sh))))) => all.extend(sh.eps.iter().take(5).cloned()),
                Some((_, Some(_))) => {}
                Some((at, None)) if self.t - at >= 3. => late = true,
                _ => {
                    self.ctx.request_repaint_after(std::time::Duration::from_millis(500));
                    return None;
                }
            }
        }
        if late && all.is_empty() {
            return None;
        }
        all.sort_by(|a, b| b.when.cmp(&a.when));
        all.truncate(15);
        Some(all)
    }

    // ---------- the pages ----------
    // a list page (the page's renderPods, renderBooks, renderLives): its find box, what it found, what's kept, the most
    // listened
    pub(crate) fn list_blocks(&mut self, kind: Kind) -> (Head, Vec<Block>) {
        let kept = self.kept(kind);
        let (name, sub, hint, none, mine, empty) = match kind {
            Kind::Pods => ("Podcasts", format!("{} followed | from Apple's podcast directory", kept.len()), "Find a show", "No show of that name.", "Your shows", "Follow a show and it's here, with its new episodes."),
            Kind::Books => ("Audiobooks", "Free, read by volunteers | LibriVox".into(), "A book or an author", "No book of that name.", "Your books", "Books you start stay here, where you left off."),
            Kind::Lives => ("Live concerts", format!("Free, most of them taped by fans | from {LMA}"), "A band or an artist", "No concerts by that name.", "Your concerts", "The concerts you play are kept here."),
            Kind::Radio => ("Radio", format!("{} kept | live, from radio-browser.info", kept.len()), "A station, tag:jazz or country:IN", "No station of that name.", "Your stations", "Keep a station and it's here."),
        };
        let cards = |l: &[Value]| l.iter().map(|v| card(kind, v)).collect::<Vec<_>>();
        let mut b = vec![Block::Find(hint)];
        if let Some(own) = crate::bridge::own_link(&self.shows.sent) {
            self.shows.q.clear();
            self.shows.sent.clear();
            self.people_open_shared(&self.ctx.clone(), &own);
        }
        let term = self.shows.sent.clone();
        // (what it found: a row of cards, there — its padding — even with nothing in it)
        b.push(if term.trim().is_empty() {
            Block::Strip("found", Vec::new())
        } else {
            match self.want(&find_key(kind, &term), "") {
                None => Block::Words("Searching…".into(), true),
                Some(Ok(Got::Cards(l))) if !l.is_empty() => Block::Strip("found", cards(&l)),
                Some(Ok(_)) => Block::Words(none.into(), true),
                Some(Err(e)) => Block::Fail(e, true),
            }
        });
        b.push(Block::Section(mine.into()));
        b.push(if kept.is_empty() { Block::Words(empty.into(), true) } else { Block::Strip("mine", cards(&kept)) });
        if kind == Kind::Pods && !kept.is_empty() {
            for p in kept.iter().take(12) {
                self.want(&format!("feed:{}", s(p, "feed")), s(p, "art"));
            }
            b.push(Block::Section("New episodes".into()));
            b.push(match self.fresh() {
                None => Block::Words("Loading…".into(), false),
                Some(l) if l.is_empty() => Block::Words("Nothing new.".into(), false),
                Some(l) => Block::Rows(Arc::new(l), true),
            });
        }
        b.push(Block::Section(match kind { Kind::Pods => format!("Top podcasts | {}", search::country()), Kind::Radio => "Popular stations".into(), _ => "Most listened".into() }));
        b.push(match self.want(top_key(kind), "") {
            None => Block::Words("Loading…".into(), true),
            Some(Ok(Got::Cards(l))) => Block::Strip("top", cards(&l)),
            Some(Ok(_)) => Block::Strip("top", Vec::new()),
            Some(Err(e)) => Block::Fail(e, true),
        });
        if kind == Kind::Radio {
            b.push(Block::Section("By genre".into()));
            b.push(Block::Strip("tags", crate::stations::TAGS.iter().map(|t| Card { name: t.to_string(), sub: "genre".into(), pic: Sleeve { art: String::new(), icon: kind.icon(), label: t.to_string() }, act: Act::Find(format!("tag:{}", t.to_lowercase())) }).collect()));
            b.push(Block::Section("By country".into()));
            b.push(Block::Strip("lands", crate::stations::LANDS.iter().map(|(n, c)| Card { name: n.to_string(), sub: "country".into(), pic: Sleeve { art: String::new(), icon: kind.icon(), label: n.to_string() }, act: Act::Find(format!("country:{c}")) }).collect()));
        }
        (Head { kind: name, name: name.into(), sub, sleeve: Sleeve { art: String::new(), icon: kind.icon(), label: name.into() }, btns: Vec::new() }, b)
    }

    // a show's (a book's, a concert's) page, opened over its list (the page's renderShow, renderBook, renderConcert)
    pub(crate) fn show_blocks(&mut self, kind: Kind, v: &Value) -> (Head, Vec<Block>) {
        let (key, extra) = self.open_key(kind, v);
        let got = self.want(&key, &extra);
        let (word, fallback, field) = [("Podcast", "Podcast", "name"), ("Audiobook", "Audiobook", "title"), ("Live concert", "Live concert", "band"), ("Live radio", "Live radio", "name")][kind as usize];
        let name = Some(s(v, field)).filter(|x| !x.is_empty()).unwrap_or(fallback).to_string();
        let sleeve = Sleeve { art: s(v, "art").to_string(), icon: kind.icon(), label: if kind == Kind::Lives { "Live".into() } else { name.clone() } };
        let sh = match got {
            Some(Ok(Got::Show(sh))) => sh,
            Some(Err(e)) => return (Head { kind: word, name, sub: String::new(), sleeve, btns: Vec::new() }, vec![Block::Fail(e, false)]),
            _ => return (Head { kind: word, name, sub: "Loading…".into(), sleeve, btns: Vec::new() }, vec![Block::Words("Loading…".into(), false)]),
        };
        let n = sh.eps.len();
        let mins = (sh.eps.iter().map(|e| e.t.dur).sum::<f64>() / 60.).round() as i64;
        let mut btns: Vec<(bool, String, Act)> = Vec::new();
        if let Some((words, i)) = self.go(kind, &sh) {
            btns.push((true, words.into(), Act::Play(sh.eps.clone(), i)));
        }
        let speed = format!("Speed {}×", self.ep_speed());
        let mut b = Vec::new();
        let (name, sub, art) = match kind {
            Kind::Pods => {
                let following = self.kept(Kind::Pods).iter().any(|x| s(x, "feed") == s(v, "feed"));
                btns.push((!following, if following { "Following" } else { "Follow" }.into(), Act::Follow));
                btns.push((false, speed, Act::Speed));
                (sh.name.clone(), join(&[sh.by.clone(), crate::ui::many(n, "episode")]), if sh.art.is_empty() { s(v, "art").to_string() } else { sh.art.clone() })
            }
            Kind::Books => {
                let had = self.kept(Kind::Books).iter().any(|x| s(x, "id") == s(v, "id"));
                btns.push((false, if had { "Remove from Your books" } else { "Add to Your books" }.into(), Act::Keep));
                btns.push((false, speed, Act::Speed));
                let len = if mins > 0 { format!("{} h {} min", mins / 60, mins % 60) } else { String::new() };
                (sh.name.clone(), join(&[sh.by.clone(), crate::ui::many(n, "chapter"), len]), sh.art.clone())
            }
            Kind::Radio => {
                let had = self.kept(kind).iter().any(|x| s(x, "id") == s(v, "id"));
                btns.push((false, if had { "Remove from Your stations" } else { "Keep this station" }.into(), Act::Keep));
                b.push(Block::Credit(format!("Live radio | from {}", crate::stations::CREDIT)));
                (sh.name.clone(), sh.by.clone(), sh.art.clone())
            }
            Kind::Lives => {
                btns.push((false, "On the Internet Archive".into(), Act::Archive));
                if !sh.licence.is_empty() {
                    btns.push((false, "Licence".into(), Act::Licence));
                }
                b.push(Block::Credit(credit(sh.stream_only)));
                let len = if mins >= 60 { format!("{} h {} min", mins / 60, mins % 60) } else if mins > 0 { format!("{mins} min") } else { String::new() };
                (if sh.name.is_empty() { fallback.into() } else { sh.name.clone() }, join(&[sh.place.clone(), crate::ui::many(n, "song"), len]), sh.art.clone())
            }
        };
        if !sh.about.is_empty() {
            b.push(Block::About(sh.about.clone()));
        }
        b.push(if n > 0 { Block::Rows(sh.eps.clone(), !sh.stream_only) } else { Block::Words(["No playable episodes in its feed.", "No chapters it can play.", "No recording of it that plays here.", "No stream it can play."][kind as usize].into(), false) });
        let label = name.clone();
        (Head { kind: word, name, sub, sleeve: Sleeve { art, icon: kind.icon(), label }, btns }, b)
    }

    /// Its pages (View::Podcasts, View::Audiobooks, View::Concerts), over the whole window, laid out as the library's
    /// (pages.rs): the top line, the head with its sleeve and record, then what's in it — scrolled by the wheel.
    pub fn shows_page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, room: &mut u32) {
        let Some(kind) = self.page.as_ref().and_then(Kind::of) else { return };
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        // (the find box: searched a moment after the last letter, as Search is)
        if self.shows.q != self.shows.sent && self.t - self.shows.typed_at >= 0.28 {
            self.shows.sent = self.shows.q.clone();
        }
        let (head, blocks) = match self.shows.open.clone() {
            Some(v) => self.show_blocks(kind, &v),
            None => self.list_blocks(kind),
        };
        // the page's colour over the backdrop, as the library's pages have
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        vgrad(&p, c.s, fade(th.bg, 0.3), fade(th.bg, 0.55));
        let top = self.shows_head(ui, c, &p, &head, acts, room);

        // ---------- what's in it, scrolled by the wheel ----------
        let list = Rect::from_min_max(pos2(pad, top), pos2(w - pad, h - 18.));
        // (Frosted panels, Glass: on a ground of it, as the library's lists; its words clear of its edges)
        let side = if crate::themes::look::frost(c, &p, list, 0., 1.) { 12. } else { 0. };
        p.hline(list.x_range(), top + 0.5, Stroke::new(1., th.hair()));
        let pl = p.with_clip_rect(list.intersect(p.clip_rect()));
        let inner = list.width() - 10.; // (the scroll bar's room)
        if self.menu.is_none() && self.ask.is_none() && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| list.contains(at)) {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let mut y = list.top() + 1. - self.page_scroll;
        let y0 = y;
        let wide = (txt("0", 13., Fam::Mono, th.ink).width(&pl) * 70.).min(inner - 2. * side); // (70ch: an about's width at most)
        // (the bottom margin of the block above: the page's paragraphs' margins collapse with the next one's — the larger)
        let mut mb = 0f32;
        for (bi, b) in blocks.into_iter().enumerate() {
            let above = std::mem::take(&mut mb);
            let gap = |mt: f32| mt.max(above) - above;
            match b {
                // (the page's .hp-q.x-q: its line in the mood's colour, the mono face at 15 px — a field's own letter
                // spacing, none)
                Block::Find(hint) => {
                    let field = Rect::from_min_size(pos2(list.left() + side, y + 6.), vec2(inner - 2. * side, 35.));
                    // (out of sight too: Tab reaches it, and given the keys it's brought into view)
                    {
                        let keys = ui::keys_at(&ctx);
                        let ink = th.ink;
                        let mut look = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _w: f32| {
                            let mut f = TextFormat { font_id: FontId::new(15., FontFamily::Proportional), color: ink, ..Default::default() };
                            f.coords = VariationCoords::new([(b"wght", 400.)]);
                            ui.fonts_mut(|fo| fo.layout_job(LayoutJob::single_section(text.as_str().to_string(), f)))
                        };
                        let resp = ui
                            .scope(|ui| {
                                ui.set_clip_rect(list.intersect(ui.clip_rect()));
                                field_look(ui, &th);
                                let font = FontId::new(15., FontFamily::Proportional);
                                let edit = egui::TextEdit::singleline(&mut self.shows.q).font(font.clone()).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(field.width()).hint_text(egui::RichText::new(hint).font(font).color(th.ink(0.45))).layouter(&mut look);
                                ui.put(Rect::from_min_size(field.min + vec2(0., 8.), vec2(field.width(), 19.)), edit)
                            })
                            .inner;
                        if ctx.memory(|m| m.has_focus(resp.id)) {
                            // (what the keyboard's log calls the field, by the list it finds in)
                            let name = match hint { "Find a show" => "Find a podcast", "A book or an author" => "Find an audiobook", "A station, tag:jazz or country:IN" => "Find radio", _ => "Find live concerts" };
                            ui::keys_note(&ctx, &resp, name); // (no ring round a field, as the page's, but what has the keys all the same)
                        }
                        if ui::keys_came(&ctx, keys) {
                            self.page_scroll += ui::into_view(field, list);
                        }
                        if resp.changed() {
                            self.shows.typed_at = self.t;
                        }
                        pl.hline(field.x_range(), field.bottom() - 0.5, Stroke::new(1., th.a));
                    }
                    y += 6. + 35. + 4.;
                }
                Block::Section(t) => {
                    lbl(&t, th.a).paint(&pl, pos2(list.left() + 12., y + 26.4), Align2::LEFT_CENTER);
                    y += 42.8;
                }
                // (the page's p.empty: its line 26 under its top and over its foot, 12 in — in a row of cards, inside the
                // row's padding, 10 above, 22 below and 12 in, with its 12 px margins; on its own, they collapse)
                Block::Words(t, strip) => {
                    let (x, top) = if strip { (24., y + 10. + 12.) } else { (12., y + gap(12.)) };
                    txt(&t, 12., Fam::Mono, th.ink(0.55)).ls(0.02).max(inner - 2. * x).paint(&pl, pos2(list.left() + x, top + 35.6), Align2::LEFT_CENTER);
                    y = top + 71.2 + if strip { 12. + 22. } else { 12. };
                    mb = if strip { 0. } else { 12. };
                }
                // (what went wrong, and Try again beside it: the page's .x-fail — its words with no margins, in a row of cards
                // inside the row's padding)
                Block::Fail(e, strip) => {
                    let (x, top) = if strip { (24., y + 10.) } else { (12., y) };
                    let tr = txt(&fail_words(&e), 12., Fam::Mono, th.ink(0.55)).ls(0.02).max(inner - x - 178.).paint(&pl, pos2(list.left() + x, top + 35.6), Align2::LEFT_CENTER);
                    // (a ghost pill: its words 500, 14 in — and nothing on a hover)
                    let br = Rect::from_min_size(pos2(tr.right() + 12. + 14., top + 35.6 - 18.4), vec2(lbl("Try again", th.a).w(500.).width(&pl) + 32., 36.8));
                    // (pressed where it's seen; out of sight, Tab still reaches it, and given the keys it's brought into view)
                    let keys = ui::keys_at(&ctx);
                    let hr = ui::hit(ui, &format!("shows-again{bi}"), br.intersect(list), "Try again");
                    if ui::keys_came(&ctx, keys) {
                        self.page_scroll += ui::into_view(br, list);
                    }
                    let ink = crate::themes::look::ghost(&pl, &th, br);
                    lbl("Try again", ink).w(500.).paint(&pl, pos2(br.left() + 14., br.center().y), Align2::LEFT_CENTER);
                    if hr.clicked() {
                        acts.push(crate::Act::Shows(Act::Again));
                    }
                    y = top + 71.2 + if strip { 22. } else { 0. };
                }
                // (a row of cards: with none, its padding still there)
                Block::Strip(id, cards) => {
                    y += if cards.is_empty() { 10. + 22. } else { self.shows_strip(ui, c, &pl, list, y, inner, id, cards, acts, room) };
                }
                // (what a show is about: four lines, all of it on a press — the page's .x-about)
                Block::About(a) => {
                    let mut f = TextFormat { font_id: FontId::new(13., FontFamily::Proportional), color: th.ink(0.7), extra_letter_spacing: 0.39, line_height: Some(20.15), ..Default::default() };
                    f.coords = VariationCoords::new([(b"wght", 300.)]);
                    let mut job = LayoutJob::single_section(a, f);
                    job.wrap = TextWrapping { max_width: wide, max_rows: if self.shows.about { usize::MAX } else { 4 }, break_anywhere: false, overflow_character: Some('…') };
                    let g = pl.ctx().fonts_mut(|fo| fo.layout_job(job));
                    let r = Rect::from_min_size(pos2(list.left() + side, y + gap(4.)), g.size());
                    let keys = ui::keys_at(&ctx);
                    if ui::hit(ui, "shows-about", r.intersect(list), "Show all").on_hover_text("Show all").clicked() {
                        acts.push(crate::Act::Shows(Act::About));
                    }
                    if ui::keys_came(&ctx, keys) {
                        self.page_scroll += ui::into_view(r, list);
                    }
                    pl.galley(r.min, g, th.ink(0.7));
                    y = r.bottom() + 14.;
                    mb = 14.;
                }
                // (where a concert's from: the Archive's credit line, Legal's condition — the page's .x-about.lbl: the
                // label's case and spacing, the about's size and lines)
                Block::Credit(t) => {
                    let g = lbl(&t, th.ink(0.7)).size(13.).lh(20.15).wrap(wide).galley(&pl);
                    let (top, gh) = (y + gap(4.), g.size().y.max(20.15));
                    pl.galley(pos2(list.left() + side, top), g, th.ink(0.7));
                    y = top + gh + 14.;
                    mb = 14.;
                }
                Block::Rows(eps, save) => {
                    // (they fade in as they come, .5 s, from 30 % of their height below: the page's .ritem, its fade)
                    let k = ease(((self.t - *self.shows.rows_at.get_or_insert(self.t)) / crate::cursor::secs(0.5) as f64) as f32);
                    let mut pf = pl.clone();
                    pf.multiply_opacity(k);
                    for (i, e) in eps.iter().enumerate() {
                        let r = Rect::from_min_size(pos2(list.left(), y + 23.1 * (1. - k)), vec2(inner, 77.));
                        y += 77.;
                        // (opened from the player's "from" link: scrolled so the episode playing is in the middle — once)
                        if self.to_song.as_deref() == Some(e.t.id.as_str()) {
                            self.to_song = None;
                            self.page_scroll = (self.page_scroll + r.center().y - list.center().y).max(0.);
                            ctx.request_repaint();
                        }
                        // (in sight, and the row just past either edge, unseen: Tab reaches it, brought into view — pages.rs)
                        if !r.intersect(list.expand2(vec2(0., 78.))).is_positive() {
                            continue;
                        }
                        let keys = ui::keys_at(&ctx);
                        let (go, keep) = self.ep_row(ui, c, &pf, list, r, &format!("shows-r{bi}-{i}"), i + 1, e, save, room);
                        if ui::keys_came(&ctx, keys) {
                            self.page_scroll += ui::into_view(r, list);
                        }
                        if go {
                            acts.push(crate::Act::Shows(Act::Play(eps.clone(), i)));
                        }
                        if keep {
                            acts.push(self.saved_button(&e.t).2);
                        }
                    }
                }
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

    // the top line (back, Esc, the kind of page) and the head: the sleeve with its record, the line over the name, the
    // name, its buttons — as pages.rs lays out the library's; where the list starts, back
    fn shows_head(&mut self, ui: &mut egui::Ui, c: &Cx, p: &egui::Painter, hd: &Head, acts: &mut Vec<crate::Act>, room: &mut u32) -> f32 {
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        let back = link(ui, p, "shows-back", pos2(pad, 36.4), "← Back", th.ink);
        let esc = lbl("esc", th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(crate::Act::Back);
        }
        crate::ui::kind(p, lbl(hd.kind, th.ink(0.5)), w, c.h, pad, self.full_k);
        let art = (0.17 * w).clamp(104., 200.);
        let x0 = pad + art * 1.45 + (0.03 * w).clamp(16., 36.);
        let colw = (w - pad - x0).max(120.);
        let fs = (0.08 * w).clamp(40., 116.);
        let lines = ui::poster_lines(p, &hd.name.to_uppercase(), fs, colw);
        let name_h = lines.len().max(1) as f32 * 0.92 * fs;
        // (the buttons: side by side, 18 apart, on as many rows as they need)
        let mut place: Vec<(f32, usize, f32, f32)> = Vec::new();
        let mut rows: Vec<f32> = vec![0.];
        let mut x = 0.;
        for (pill, words, _) in &hd.btns {
            let tw = lbl(words, th.ink).w(500.).width(p);
            let (bw, bh) = if *pill { (tw + 40., 38.8) } else { (tw + 32., 36.8) };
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
        self.vinyl(p, &th, pos2(sleeve.center().x + 0.92 * art * 0.45, sleeve.center().y), 0.46 * art);
        shadow(p, sleeve, 6., 30., 70., 0.6);
        self.sleeve(&ctx, p, &th, sleeve, &hd.sleeve, self.t as f32 * TAU / 30., room);
        p.hline(x0..=x0 + 34., ty + 8.4, Stroke::new(1., th.a));
        lbl(&hd.sub, th.a).max(colw - 46.).paint(p, pos2(x0 + 46., ty + 8.4), Align2::LEFT_CENTER);
        ui::poster(p, pos2(x0, ty + 16.8 + sub_gap), &lines, fs, th.ink, 0.92);
        let by = ty + 16.8 + sub_gap + name_h + 14.;
        for (i, ((pill, words, act), (bx, row, bw, bh))) in hd.btns.iter().zip(place).enumerate() {
            let top = by + rows[..row].iter().sum::<f32>() + 18. * row as f32 + (rows[row] - bh) * 0.5;
            let r = Rect::from_min_size(pos2(x0 + bx, top), vec2(bw, bh));
            let id = format!("shows-b{i}");
            let hr = ui::hit(ui, &id, r, words);
            // (the page's .pill and .pill.ghost: their words 500 — the ghost's 14 in —, and nothing on a hover)
            if *pill {
                lbl(words, crate::themes::look::pill(p, &th, r)).w(500.).paint(p, r.center(), Align2::CENTER_CENTER);
            } else {
                lbl(words, crate::themes::look::ghost(p, &th, r)).w(500.).paint(p, pos2(r.left() + 14., r.center().y), Align2::LEFT_CENTER);
            }
            if hr.clicked() {
                acts.push(crate::Act::Shows(act.clone()));
            }
            self.near_page(&hr, || crate::Act::Shows(act.clone()));
        }
        head_top + head_h + 14.
    }

    // a picture in its square: the cover from its address (with the library's sheen), else a tile with its icon
    #[allow(clippy::too_many_arguments)]
    fn sleeve(&mut self, ctx: &egui::Context, p: &egui::Painter, th: &Th, r: Rect, s: &Sleeve, turn: f32, room: &mut u32) {
        if s.art.is_empty() || !self.art(ctx, p, r, &[art_track(&s.art)], room) {
            self.tile(p, th, r, s.icon, &s.label, None, false, turn, None);
        }
    }

    // a row of cards (the page's .albums.strip: 150 wide, moved along sideways); how tall it came out
    #[allow(clippy::too_many_arguments)]
    fn shows_strip(&mut self, ui: &mut egui::Ui, c: &Cx, pl: &egui::Painter, list: Rect, y: f32, inner: f32, id: &str, cards: Vec<Card>, acts: &mut Vec<crate::Act>, room: &mut u32) -> f32 {
        let (ctx, th) = (c.ctx.clone(), c.th);
        let cw = 150.;
        let names: Vec<_> = cards.iter().map(|k| txt(&k.name, 17., Fam::SerifI, th.ink).wrap(cw - 16.).galley(pl)).collect();
        let subs: Vec<_> = cards.iter().map(|k| txt(&k.sub, 9.5, Fam::Mono, th.ink(0.5)).ls(0.1).up().wrap(cw - 16.).galley(pl)).collect();
        let rh = (0..cards.len()).map(|i| 8. + cw - 16. + 6. + names[i].size().y.max(19.5) + 6. + subs[i].rows.len().max(1) as f32 * 15.2 + 8.).fold(0., f32::max);
        // (its padding: 10 above — the library's .lib .albums —, 22 below, 12 in)
        let band = Rect::from_min_size(pos2(list.left(), y), vec2(inner, 10. + rh + 22.));
        let clip = band.intersect(list);
        // (in sight, and a strip or a card just past an edge, unseen: Tab reaches it, brought into view)
        let near = band.expand2(vec2(cw + 10., 0.)).intersect(list.expand2(vec2(0., band.height())));
        // (a sideways wheel, or Shift and the wheel, moves it along)
        let most = (24. + cards.len() as f32 * (cw + 10.) - 10. - inner).max(0.);
        let off = self.shows.strips.entry(id.to_string()).or_insert(0.);
        *off = off.clamp(0., most);
        let off = *off;
        let ps = pl.with_clip_rect(clip.intersect(pl.clip_rect()));
        for (i, card) in cards.iter().enumerate() {
            let r = Rect::from_min_size(pos2(list.left() + 12. + i as f32 * (cw + 10.) - off, y + 10.), vec2(cw, rh));
            let seen = r.intersect(clip);
            if !r.intersect(near).is_positive() {
                continue;
            }
            let key = format!("shows-{id}{i}");
            let keys = ui::keys_at(&ctx);
            let hr = ui::hit(ui, &key, seen, &card.name);
            if ui::keys_came(&ctx, keys) {
                self.page_scroll += ui::into_view(r, list);
                let side = (r.right() - band.right()).max(0.) - (band.left() - r.left()).max(0.);
                self.shows.strips.insert(id.to_string(), (off + side).clamp(0., most));
            }
            let on = ctx.animate_bool_with_time_and_easing(egui::Id::unique((&key, "h")), hr.hovered(), crate::cursor::secs(0.2), ease); // (.album's background, .2 s)
            crate::themes::look::band(&ps, &th, r, 10., on);
            let pic = Rect::from_min_size(r.min + vec2(8., 8.), vec2(cw - 16., cw - 16.));
            shadow(&ps, pic, 6., 16., 40., 0.45);
            let turn = turning(&ctx, &key, hr.hovered());
            self.sleeve(&ctx, &ps, &th, pic, &card.pic, turn, room);
            ps.galley(pos2(pic.left(), pic.bottom() + 6.), names[i].clone(), th.ink);
            ps.galley(pos2(pic.left(), pic.bottom() + 6. + names[i].size().y.max(19.5) + 7.), subs[i].clone(), th.ink(0.5));
            if hr.clicked() {
                acts.push(crate::Act::Shows(card.act.clone()));
            }
            self.near_page(&hr, || crate::Act::Shows(card.act.clone()));
        }
        // (arrows at its ends, the wheel, a drag: hrow.rs; the wheel's up and down it took was the page's too, this frame)
        let mut o = self.shows.strips.get(id).copied().unwrap_or(0.);
        self.page_scroll += crate::hrow::run(ui, &th, &format!("shows-{id}"), clip, y + 10. + 8. + 0.5 * (cw - 16.), &mut o, most, self.menu.is_none() && self.ask.is_none(), 1.);
        self.shows.strips.insert(id.to_string(), o);
        10. + rh + 22.
    }

    /// An episode's row (77 tall, as a song's in pages.rs): its number, picture, name; when, and how long is left (or
    /// played: the row dimmed); its length; a line under it as far as it's been heard; the button to save it. Back: it
    /// was pressed; its save button was.
    #[allow(clippy::too_many_arguments)]
    fn ep_row(&mut self, ui: &mut egui::Ui, c: &Cx, pl: &egui::Painter, clip: Rect, r: Rect, key: &str, n: usize, e: &Ep, save: bool, room: &mut u32) -> (bool, bool) {
        let (ctx, th, w) = (c.ctx.clone(), c.th, c.w);
        let fs = (0.022 * w).clamp(20., 30.);
        let (pos, total) = (self.ep_pos(&e.t.id), e.t.dur);
        let k = if pos < 0. { 0.5 } else { 1. };
        let hr = ui::hit(ui, key, r.intersect(clip), &format!("Play {}", e.t.title));
        self.near_page(&hr, || crate::Act::Shows(Act::Play(Arc::new(vec![e.clone()]), 0)));
        // (on a hover its colours change in .25 s, eased, and it moves in 14 in .4 s, quick then settling: the page's .row)
        let on = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("shows-row-h", key)), hr.hovered(), crate::cursor::secs(0.25), ease);
        let slide = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("shows-row-s", key)), hr.hovered(), crate::cursor::secs(0.4), |x| bez(0.2, 0.9, 0.2, 1., x));
        pl.rect_filled(Rect::from_min_max(r.min, r.max - vec2(0., 1.)), 0., fade(th.a, on * k));
        pl.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1., th.hair()));
        let ink = fade(ui::mix(th.ink, th.bg, on), k);
        let x = r.left() + 12. + 14. * slide;
        let cy = r.top() + 38.;
        txt(&format!("{n:02}"), 11., Fam::Mono, fade(ui::mix(th.a, th.bg, on), k)).paint(pl, pos2(x, cy), Align2::LEFT_CENTER);
        let pr = Rect::from_min_size(pos2(x + 52., r.top() + 10.), vec2(56., 56.));
        let art = if e.pic.is_empty() { &e.t.art } else { &e.pic };
        match if art.is_empty() { None } else { cover(&mut self.covers, &ctx, &art_track(art), room) } {
            Some((tex, uv)) => {
                pl.add(RectShape::filled(pr, 3., Color32::WHITE.gamma_multiply(k)).with_texture(crate::screen::level(&pl, tex, uv, pr.width()), uv));
            }
            None => {
                pl.rect_filled(pr, 3., fade(th.hair(), k));
            }
        }
        let len = if total > 0. { ui::mmss(total) } else { String::new() };
        let lw = txt(&len, 11., Fam::Mono, ink).width(pl);
        txt(&len, 11., Fam::Mono, fade(ink, 0.5)).paint(pl, pos2(r.right() - 58., cy), Align2::RIGHT_CENTER);
        let tx = x + 126.;
        let tw = (r.right() - 58. - lw - 18. - tx).max(20.);
        let left = if pos < 0. { "played".to_string() } else if pos > 0. && total > 0. { format!("{} min left", ((total - pos) / 60.).round().max(1.)) } else { String::new() };
        let small = join(&[if e.when > 0 { day(e.when, this_year()) } else { String::new() }, left]);
        // (its name, and the line 5 under it — 16 tall, or none with no words —, together in the middle of the row's 56)
        let top = r.top() + 10. + (56. - 1.05 * fs - if small.is_empty() { 5. } else { 21. }) * 0.5;
        txt(&e.t.title, fs, Fam::SerifI, ink).ls(-0.01).max(tw).paint(pl, pos2(tx, top + 0.525 * fs), Align2::LEFT_CENTER);
        txt(&small, 10., Fam::Mono, fade(ink, 0.55)).ls(0.1).up().max(tw).paint(pl, pos2(tx, top + 1.05 * fs + 13.), Align2::LEFT_CENTER);
        // (how far it's been heard: the page's .ep-row::after, 2 tall at the foot of the row's inside, over its line)
        if pos > 0. && total > 0. {
            pl.rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() - 3.), vec2(r.width() * (pos / total).min(1.) as f32, 2.)), 0., th.a);
        }
        // (save it for offline; while it downloads, how far — a press stops it; saved, a tick — a press removes it: saved.rs)
        let mut keep = false;
        let mc = pos2(r.right() - 28., r.top() + 38.5);
        if save {
            let (far, kept, _) = self.saved_button(&e.t);
            let say = if far.is_some() { "Stop saving" } else if kept { "Remove from this device:" } else { "Save for offline:" };
            let (mr, col) = ui::round_in(ui, clip, &th, &format!("{key}-save"), mc, 36., &format!("{say} {}", e.t.title), true); // (pressed, and lit, only where it's seen: not on what's past the list's edge — Tab reaches it there too, with its row)
            let mr = mr.on_hover_text(if far.is_some() { "Stop saving" } else if kept { "Saved on this device (tap to remove)" } else { "Save for offline" }); // (the page's title)
            match far {
                _ if !clip.contains(mc) => {}
                Some(far) => {
                    txt(&far, 10., Fam::Mono, ui::mix(col, th.bg, on)).ls(0.).paint(pl, mc, Align2::CENTER_CENTER);
                }
                None => self.icons.paint(pl, if kept { &icons::CHECK } else { &icons::DOWN }, mc, 16., th.a), // (the page's .ico: its stroke the mood's colour, always)
            }
            keep = mr.clicked();
        }
        (hr.clicked(), keep)
    }
}

// ---------- Search's strip (find.rs): the live concerts of the artist found by the name typed ----------
impl App {
    // their concerts come (asked for by the artist's own name, never the words typed: Legal's) — those whose band is that
    // artist (the page's liveOf); None while they come
    fn concerts_got(&self, name: &str) -> Option<Vec<Value>> {
        let flat = |x: &str| search::words(x).into_iter().filter(|w| w != "the").collect::<Vec<_>>().join(" ");
        match self.shows.got.get(&format!("liveof:{name}"))?.1.as_ref()? {
            Ok(Got::Cards(l)) => Some(l.iter().filter(|c| flat(s(c, "band")) == flat(name)).cloned().collect()),
            _ => Some(Vec::new()),
        }
    }

    /// The artist found by the name typed: their concerts at the Live Music Archive, asked for once — none while they come,
    /// or when it has none.
    pub(crate) fn concerts_of(&mut self, name: &str) -> Vec<Value> {
        self.want(&format!("liveof:{name}"), "");
        self.concerts_got(name).unwrap_or_default()
    }

    /// Their row of cards in Search's results: a press opens the concert (Back: the library, as the page's from: libView). How tall, back.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn concerts_strip(&mut self, ui: &mut egui::Ui, c: &Cx, pl: &egui::Painter, list: Rect, y: f32, inner: f32, l: &[Value], term: &str, acts: &mut Vec<crate::Act>, room: &mut u32) -> f32 {
        let cards = l.iter().map(|v| Card { act: Act::Lives(term.to_string(), Some(v.clone())), ..card(Kind::Lives, v) }).collect();
        self.shows_strip(ui, c, pl, list, y, inner, "search", cards, acts, room)
    }

    /// Search's catalogues beside the songs: the stations named by the words typed (cards of the Radio strip) and Audius's
    /// tracks for them, each asked once for the words — none while they come, or when there are none.
    pub(crate) fn catalog_hits(&mut self, term: Option<&str>) -> (Vec<Value>, Vec<Track>) {
        let Some(term) = term.filter(|t| !t.trim().is_empty()) else { return Default::default() };
        let stations = match self.want(&find_key(Kind::Radio, term), "") {
            Some(Ok(Got::Cards(l))) => l.iter().take(12).cloned().collect(),
            _ => Vec::new(),
        };
        let songs = match self.want(&format!("audius:{term}"), "") {
            Some(Ok(Got::Songs(l))) => l.iter().take(10).cloned().collect(),
            _ => Vec::new(),
        };
        (stations, songs)
    }

    /// The Radio strip in Search's results: a press opens the station's page (Back: the library).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stations_strip(&mut self, ui: &mut egui::Ui, c: &Cx, pl: &egui::Painter, list: Rect, y: f32, inner: f32, l: &[Value], term: &str, acts: &mut Vec<crate::Act>, room: &mut u32) -> f32 {
        let cards = l.iter().map(|v| Card { act: Act::Radio(term.to_string(), Some(v.clone())), ..card(Kind::Radio, v) }).collect();
        self.shows_strip(ui, c, pl, list, y, inner, "searchradio", cards, acts, room)
    }

    /// The tests' --do names: searchlive:n (a card of the strip), searchliveall (its All).
    pub fn search_live_named(&self, name: &str, arg: &str) -> Option<Act> {
        let r = self.finder.res.as_ref().filter(|_| self.page == Some(View::Search))?;
        let l = self.concerts_got(&r.exact.as_ref()?.name)?;
        match name {
            "searchlive" => Some(Act::Lives(r.term.clone(), Some(l.get(arg.parse::<usize>().ok()?)?.clone()))),
            "searchliveall" => (!l.is_empty()).then(|| Act::Lives(r.term.clone(), None)),
            _ => None,
        }
    }

    /// The tests' --do names: searchradio:n (a card of the Radio strip), searchradioall (its All), searchau:n (an Audius song played).
    pub fn search_catalog_named(&self, name: &str, arg: &str) -> Option<crate::Act> {
        let r = self.finder.res.as_ref().filter(|_| self.page == Some(View::Search))?;
        let n = arg.parse::<usize>().unwrap_or(0);
        match (name, self.shows.got.get(&find_key(Kind::Radio, &r.term)).and_then(|x| x.1.as_ref()), self.shows.got.get(&format!("audius:{}", r.term)).and_then(|x| x.1.as_ref())) {
            ("searchradio", Some(Ok(Got::Cards(l))), _) => Some(crate::Act::Shows(Act::Radio(r.term.clone(), Some(l.get(n)?.clone())))),
            ("searchradioall", ..) => Some(crate::Act::Shows(Act::Radio(r.term.clone(), None))),
            ("searchau", _, Some(Ok(Got::Songs(l)))) => {
                let t = l.get(n)?.clone();
                Some(crate::Act::PlaySong(t.clone(), vec![t]))
            }
            _ => None,
        }
    }

    /// Its line in the tests' log: how many Audius songs and radio stations the words typed found.
    pub fn search_catalog_log(&self) -> Option<String> {
        let r = self.finder.res.as_ref().filter(|r| !r.quick)?;
        let n = |key: String| match self.shows.got.get(&key)?.1.as_ref()? {
            Ok(Got::Cards(l)) => Some(l.len()),
            Ok(Got::Songs(l)) => Some(l.len()),
            _ => None,
        };
        let say = |k: Option<usize>| k.map_or("-".to_string(), |k| k.to_string());
        Some(format!("   search catalogs {:?} | audius {} | radio {}", r.term, say(n(format!("audius:{}", r.term))), say(n(find_key(Kind::Radio, &r.term)))))
    }

    /// Its line in the tests' log: the strip's cards, by band and date.
    pub fn search_live_log(&self) -> Option<String> {
        let r = self.finder.res.as_ref().filter(|r| !r.quick)?;
        let l = self.concerts_got(&r.exact.as_ref()?.name)?;
        Some(format!("   search live {} | {}", l.len(), l.iter().map(|c| format!("{} {}", s(c, "band"), s(c, "date"))).collect::<Vec<_>>().join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // an episode, a chapter, a concert's song go to their show's page from the player (a show has no artist page in the
    // catalogue: it came up empty); a song doesn't
    // a feed with more episodes than its page has is read as far as those, whatever comes after them; one that says its
    // own name after its episodes, to its end
    #[test]
    fn a_long_feed_is_read_as_far_as_its_page_has_it() {
        use std::io::Write;
        let item = |i: usize| format!("<item><title>E{i}</title><guid>g{i}</guid><enclosure url=\"https://m.example/{i}.mp3\" type=\"audio/mpeg\"/></item>");
        let many: String = (0..450).map(item).collect();
        for (at, body) in [("early", format!("<rss><channel><title>Long show</title>{many}<item><<broken")), ("late", format!("<rss><channel>{many}<title>Long show</title></channel></rss>"))] {
            let url = format!("https://feeds.example.org/{at}.xml");
            crate::stream::fake::host(&url, move |_, s| {
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
            let Ok(Got::Show(sh)) = feed_of(&url, "") else { panic!("{at}") };
            assert_eq!((sh.name.as_str(), sh.eps.len(), sh.eps[399].t.title.as_str()), ("Long show", 400, "E399"), "{at}");
            assert_eq!(crate::stream::fake::asked(&url).len(), 1, "{at}");
        }
    }

    #[test]
    fn talk_goes_to_its_show() {
        let t = |id: &str| Track { id: id.into(), ..Default::default() };
        assert_eq!(App::talk_words(&t("ep:1")), Some("Go to show"));
        assert_eq!(App::talk_words(&t("bk:1")), Some("Go to book"));
        assert_eq!(App::talk_words(&t("lv:1")), Some("Go to concert"));
        assert_eq!(App::talk_words(&t("1234")), None);
        assert_eq!(App::talk_words(&t("")), None);
        assert_eq!(App::talk_words(&t("é")), None, "an id shorter than a prefix, or cut inside a letter");
        assert_eq!(Kind::of_track(&t("bk:9")).map(Kind::view), Some(View::Audiobooks));
        let book = Track { ep: "https://archive.org/download/madeup_voyage_1901_librivox/madeup_01_author_64kb.mp3".into(), album: "The Made-up Voyage".into(), artist: "Anne Author".into(), ..t("bk:1") };
        assert_eq!(archive_id(&book.ep), "madeup_voyage_1901_librivox");
    }

    #[test]
    fn a_feed_is_read_as_the_page_reads_it() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel><title>Made-up show</title><itunes:author>Nobody &amp; Co</itunes:author>
<description>&lt;p&gt;A made-up show about society &amp;amp; culture.&lt;/p&gt;</description>
<itunes:image href="https://feeds.example/show.jpg"/><image><url>https://feeds.example/small.jpg</url></image>
<item><title>Episode 12: Endings</title><guid isPermaLink="false">made-up-show-12</guid>
<pubDate>Fri, 28 Nov 2025 02:30:00 +0000</pubDate><itunes:duration>1:40</itunes:duration>
<description><![CDATA[<p>What happens in episode 12 &amp; why it matters.</p>]]></description>
<enclosure url="https://media.example/12.mp3" length="801234" type="audio/mpeg"/></item>
<item><title>A video</title><guid>v</guid><enclosure url="https://media.example/v.mp4" type="video/mp4"/></item>
<item><title>Show notes only</title></item>
<item><guid></guid><itunes:image href="http://insecure.example/x.jpg"/><itunes:duration>01:05:06</itunes:duration><enclosure url="http://media.example/11.m4a" type=""/></item>
</channel></rss>"#;
        let sh = read_feed(xml, "").unwrap();
        assert_eq!((sh.name.as_str(), sh.by.as_str(), sh.about.as_str(), sh.art.as_str()), ("Made-up show", "Nobody & Co", "A made-up show about society & culture.", "https://feeds.example/show.jpg"));
        assert_eq!(sh.eps.len(), 2); // (the video, and the one with no sound: not episodes it can play)
        let e = &sh.eps[0];
        assert_eq!((e.t.id.as_str(), e.t.title.as_str(), e.t.artist.as_str(), e.t.album.as_str(), e.t.dur, e.t.ep.as_str()), ("ep:1ny2s64", "Episode 12: Endings", "Made-up show", "Nobody & Co", 100., "https://media.example/12.mp3"));
        assert_eq!((e.when, e.t.about.as_str(), e.t.art.as_str(), mime_of(&e.mime, &e.t.ep)), (1764297000, "What happens in episode 12 & why it matters.", "https://feeds.example/show.jpg", "audio/mpeg"));
        // (no guid: its address, hashed; no title: "Episode"; a picture not on https: not used; its kind from its name)
        let e = &sh.eps[1];
        assert_eq!((e.t.id.clone(), e.t.title.as_str(), e.t.dur, e.pic.as_str(), mime_of(&e.mime, &e.t.ep)), (format!("ep:{}", ep_hash("http://media.example/11.m4a")), "Episode", 3906., "https://feeds.example/show.jpg", "audio/mp4"));
        // (Apple's own picture of the show, when there is one, comes first)
        let apple = "https://is1-ssl.mzstatic.com/image/thumb/Podcasts/1/600x600bb.jpg";
        assert_eq!(read_feed(xml, apple).unwrap().eps[0].t.art, apple);
        assert_eq!(read_feed(xml, "https://evil.example/x.mzstatic.com/a.jpg").unwrap().eps[0].t.art, "https://feeds.example/show.jpg");
        assert_eq!(read_feed("<html><body>Not found</body></html>", "").unwrap_err(), "that isn't a podcast feed");
        assert_eq!(read_feed("not xml at all <", "").unwrap_err(), "that isn't a podcast feed");
    }

    #[test]
    fn a_book_and_a_concert_as_the_archive_lists_them() {
        let j = json!({ "metadata": { "title": "The Made-up Voyage", "creator": ["Anne Author", "B"], "description": "<p>A <b>made-up</b> book.</p>" }, "files": [
            { "name": "v_02_64kb.mp3", "format": "64Kbps MP3", "length": "01:40", "track": "2/2", "title": "Chapter 2" },
            { "name": "v_01_64kb.mp3", "format": "64Kbps MP3", "length": "100.08", "track": "1/2" },
            { "name": "v_01.mp3", "format": "VBR MP3", "track": "1" },
            { "name": "cover_thumb.jpg", "format": "JPEG Thumb" }, { "name": "my cover.jpg", "format": "JPEG" } ] });
        let b = book_from("voyage_1901", &j);
        assert_eq!((b.name.as_str(), b.by.as_str(), b.about.as_str(), b.art.as_str()), ("The Made-up Voyage", "Anne Author", "A made-up book.", "https://archive.org/download/voyage_1901/my%20cover.jpg"));
        let got: Vec<_> = b.eps.iter().map(|e| (e.t.title.as_str(), e.t.dur, e.t.ep.as_str(), e.t.album.as_str())).collect();
        assert_eq!(got, [("Chapter 1", 100.08, "https://archive.org/download/voyage_1901/v_01_64kb.mp3", "The Made-up Voyage"), ("Chapter 2", 100., "https://archive.org/download/voyage_1901/v_02_64kb.mp3", "The Made-up Voyage")]);
        assert_eq!(b.eps[0].t.id, format!("bk:{}", ep_hash("voyage_1901/v_01_64kb.mp3")));
        let j = json!({ "metadata": { "creator": "The Stand-ins", "date": "2001-06-15", "venue": "Pretend Hall", "coverage": "Nowhere, NY", "licenseurl": "https://creativecommons.org/licenses/by-nc-sa/4.0/", "access-restricted-item": "true" }, "files": [
            { "name": "s.flac", "format": "Flac" }, { "name": "st02.mp3", "format": "VBR MP3", "track": "02", "length": "100.10" },
            { "name": "st01.mp3", "format": "VBR MP3", "track": "01", "title": "Opening Jam" }, { "name": "st99.mp3", "format": "VBR MP3", "track": "99", "private": "true" } ] });
        let c = concert_from("standins2001", &j);
        assert_eq!((c.name.as_str(), c.place.as_str(), c.stream_only, c.licence.as_str()), ("The Stand-ins", "Pretend Hall | Nowhere, NY | 2001-06-15", true, "https://creativecommons.org/licenses/by-nc-sa/4.0/"));
        let got: Vec<_> = c.eps.iter().map(|e| (e.t.title.as_str(), e.t.artist.as_str(), e.t.album.as_str())).collect();
        assert_eq!(got, [("Opening Jam", "The Stand-ins", "Pretend Hall | Nowhere, NY | 2001-06-15"), ("st02", "The Stand-ins", "Pretend Hall | Nowhere, NY | 2001-06-15")]);
        assert_eq!(archive_id(&c.eps[0].t.ep), "standins2001");
    }

    #[test]
    fn the_pages_hash_times_and_words() {
        let h = ["made-up-show-12", "madeup_voyage_1901_librivox/madeup_01_author_64kb.mp3", "standins2001-06-15.sbd.flac16/standins2001-06-15t01.mp3", "xé😀y", ""].map(ep_hash);
        assert_eq!(h, ["1ny2s64", "1e6mhpc", "1ikuzpr", "4jxm04", "ztntfp"]); // (as the page's epHash gives them)
        assert_eq!(["3906.1", "65:06", "1:05:06", "", "abc", "01:40"].map(hms), [3906.1, 3906., 3906., 0., 0., 100.]);
        assert_eq!(["Fri, 28 Nov 2025 02:30:00 +0000", "Wed, 1 Jan 2025 10:00:00 -0500", "2025-11-28T02:30:00Z", "soon"].map(when), [1764297000, 1735743600, 1764297000, 0]);
        assert_eq!((day(1764297000, 2025), day(1764297000, 2026)), ("28 Nov".to_string(), "28 Nov 2025".to_string()));
        assert_eq!(plain_text("<p>A &amp; B</p>\n  <b>bold</b>&nbsp;x &#233;&#x41; a < b &unknown;"), "A & B bold x éA a < b &unknown;");
        assert_eq!(sized("https://is1-ssl.mzstatic.com/image/thumb/Podcasts/a/100x100bb.jpg"), "https://is1-ssl.mzstatic.com/image/thumb/Podcasts/a/600x600bb.jpg");
        assert_eq!((terms("AC/DC: live!"), mime_of("", "https://x.example/a.M4A?x=1"), archive_id("https://archive.org/download/a%20b/c.mp3")), ("AC DC  live".to_string(), "audio/mp4", "a b".to_string()));
    }

    #[test]
    fn the_door_opens_only_for_an_episode_handed_to_it() {
        let ep = "https://media.standin.example/door-test/1.mp3";
        assert!(!door_ok(ep));
        door_open(ep);
        assert!(door_ok(ep) && !door_ok("https://media.standin.example/door-test/2.mp3"));
        for bad in ["http://localhost:8080/x.mp3", "http://127.0.0.1/x.mp3", "http://192.168.1.4/x.mp3", "http://172.20.0.1/x.mp3", "http://router.local/x.mp3", "http://[::1]/x.mp3", "http://2130706433/x.mp3", "file:///c:/x.mp3"] {
            door_open(bad);
            assert!(!door_ok(bad), "{bad}");
        }
        assert!(outside("http://172.32.0.1/x") && outside("https://archive.org/download/x/y.mp3"));
    }
}
