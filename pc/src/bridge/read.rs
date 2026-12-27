// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A playlist read from its link (the page's bridgethemusic.js, 0.6.0, kept as it is there). From a public playlist's,
// album's or song's link that its user pastes, the list's name and songs as the service's own public page and web
// player show them to anyone: nothing signed in, no account of the user's, no cookies, nothing kept but the last
// minute's answers. The passes it asks with are the anonymous ones each service's own public page hands every visitor.
//   YouTube / YouTube Music   a playlist's link (list=…, /browse/VL…), an album's (/browse/MPREb_…)
//   Spotify                   a playlist's, an album's, a song's (open.spotify.com/…, with or without /intl-xx/), the
//                             app's short link (spotify.link/…): its embed page's first 100 at once, then all of a long
//                             one, with its albums and covers, by its web player's own question
//   Apple Music               a playlist's, an album's (music.apple.com/…): its page's first 300, the rest by its web
//                             player's own catalogue address
// Every row of the list comes, in its order: a song that's in it twice twice, a file of the listener's own by its name,
// a music video by its song. What the service names but has no more — or hides, telling only how many there are — is told
// too (List: all, gone), so an import can say what's missing and why.
// ponytail: each service's public page or its web app's own API, read as they are now; if one reshapes, its branch
// below is the one spot to fix.
use crate::net::{self, UA};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------- an answer's JSON, its names in the order they were written ----------
// (serde_json's own sorts an object's names; the page's engine walks an answer in the order it came — the first list's
// name, the first "next page" — so the answers are read by this small reader instead.)
#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}
static NONE: J = J::Null;

// a name that is a whole number, as JavaScript counts one (it lists those first, in their order)
fn index(k: &str) -> Option<u32> {
    k.parse::<u32>().ok().filter(|n| *n != u32::MAX && n.to_string() == k)
}

// a string's escapes read (a half of a pair alone: the mark for "unreadable", where the page would keep the half)
fn unescape(s: &str) -> Option<String> {
    let (b, mut i, mut out) = (s.as_bytes(), 0, String::with_capacity(s.len()));
    while i < b.len() {
        if b[i] != b'\\' {
            let n = s[i..].find('\\').unwrap_or(s.len() - i);
            out.push_str(&s[i..i + n]);
            i += n;
            continue;
        }
        let e = *b.get(i + 1)?;
        i += 2;
        match e {
            b'n' => out.push('\n'),
            b't' => out.push('\t'),
            b'r' => out.push('\r'),
            b'b' => out.push('\u{8}'),
            b'f' => out.push('\u{c}'),
            b'"' | b'\\' | b'/' => out.push(e as char),
            b'u' => {
                let hex = |at: usize| s.get(at..at + 4).and_then(|h| u32::from_str_radix(h, 16).ok());
                let mut cp = hex(i)?;
                i += 4;
                if (0xD800..0xDC00).contains(&cp) && s[i..].starts_with("\\u") {
                    if let Some(lo) = hex(i + 2).filter(|lo| (0xDC00..0xE000).contains(lo)) {
                        cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                        i += 6;
                    }
                }
                out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
            }
            _ => return None,
        }
    }
    Some(out)
}

impl J {
    pub fn parse(s: &str) -> Option<J> {
        let (b, mut i) = (s.as_bytes(), 0);
        let v = Self::value(s, b, &mut i, 0)?;
        Self::gap(b, &mut i);
        (i == b.len()).then_some(v)
    }
    fn gap(b: &[u8], i: &mut usize) {
        while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r') {
            *i += 1;
        }
    }
    fn string(s: &str, b: &[u8], i: &mut usize) -> Option<String> {
        let (from, mut plain) = (*i + 1, true);
        *i += 1;
        while *i < b.len() && b[*i] != b'"' {
            if b[*i] == b'\\' {
                plain = false;
                *i += 1;
            }
            *i += 1;
        }
        if *i >= b.len() {
            return None;
        }
        *i += 1;
        if plain { Some(s[from..*i - 1].to_string()) } else { unescape(&s[from..*i - 1]) }
    }
    // ponytail: an answer nested deeper than 256 is refused (none is: theirs go about 40 deep), so no answer can run
    // the thread out of room
    fn value(s: &str, b: &[u8], i: &mut usize, deep: u32) -> Option<J> {
        Self::gap(b, i);
        Some(match *b.get(*i)? {
            b'{' if deep < 256 => {
                *i += 1;
                let mut o: Vec<(String, J)> = Vec::new();
                loop {
                    Self::gap(b, i);
                    match *b.get(*i)? {
                        b'}' => break,
                        b',' if !o.is_empty() => {
                            *i += 1;
                            continue;
                        }
                        b'"' => {}
                        _ => return None,
                    }
                    let k = Self::string(s, b, i)?;
                    Self::gap(b, i);
                    if *b.get(*i)? != b':' {
                        return None;
                    }
                    *i += 1;
                    o.push((k, Self::value(s, b, i, deep + 1)?));
                }
                *i += 1;
                if o.iter().any(|x| index(&x.0).is_some()) {
                    o.sort_by_key(|x| index(&x.0).map_or((1, 0), |n| (0, n))); // (the rest stay as written: the sort keeps equals in place)
                }
                J::Obj(o)
            }
            b'[' if deep < 256 => {
                *i += 1;
                let mut a = Vec::new();
                loop {
                    Self::gap(b, i);
                    match *b.get(*i)? {
                        b']' => break,
                        b',' if !a.is_empty() => *i += 1,
                        _ => a.push(Self::value(s, b, i, deep + 1)?),
                    }
                }
                *i += 1;
                J::Arr(a)
            }
            b'"' => J::Str(Self::string(s, b, i)?),
            b't' if s[*i..].starts_with("true") => {
                *i += 4;
                J::Bool(true)
            }
            b'f' if s[*i..].starts_with("false") => {
                *i += 5;
                J::Bool(false)
            }
            b'n' if s[*i..].starts_with("null") => {
                *i += 4;
                J::Null
            }
            b'-' | b'0'..=b'9' => {
                let from = *i;
                while *i < b.len() && matches!(b[*i], b'+' | b'-' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    *i += 1;
                }
                J::Num(s[from..*i].parse().ok()?)
            }
            _ => return None,
        })
    }

    /// What an object holds under a name (nothing: Null) — the last, if the name was written twice.
    pub fn get(&self, k: &str) -> &J {
        match self {
            J::Obj(o) => o.iter().rev().find(|x| x.0 == k).map_or(&NONE, |x| &x.1),
            _ => &NONE,
        }
    }
    pub fn s(&self) -> &str {
        match self {
            J::Str(s) => s,
            _ => "",
        }
    }
    pub fn n(&self) -> f64 {
        match self {
            J::Num(n) => *n,
            _ => 0.,
        }
    }
    pub fn list(&self) -> &[J] {
        match self {
            J::Arr(a) => a,
            _ => &[],
        }
    }
    /// A string, or a number written as one (an id comes as either).
    pub fn text(&self) -> String {
        match self {
            J::Str(s) => s.clone(),
            J::Num(n) => n.to_string(),
            _ => String::new(),
        }
    }
    /// Whether it is something, as JavaScript counts it: not null, false, 0 or "".
    pub fn yes(&self) -> bool {
        match self {
            J::Null => false,
            J::Bool(b) => *b,
            J::Num(n) => *n != 0. && !n.is_nan(),
            J::Str(s) => !s.is_empty(),
            _ => true,
        }
    }
    /// The first thing of that name that is something: the object's own, else inside what it holds, in their order
    /// (the engine's find).
    pub fn find(&self, key: &str) -> &J {
        match self {
            J::Obj(o) => Some(self.get(key)).filter(|v| v.yes()).or_else(|| o.iter().map(|x| x.1.find(key)).find(|r| r.yes())).unwrap_or(&NONE),
            J::Arr(a) => a.iter().map(|v| v.find(key)).find(|r| r.yes()).unwrap_or(&NONE),
            _ => &NONE,
        }
    }
    /// Every object in it, the outer first, in the order written; `f` says whether to look inside the one it's shown.
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a J) -> bool) {
        match self {
            J::Obj(o) => {
                if f(self) {
                    o.iter().for_each(|x| x.1.walk(f));
                }
            }
            J::Arr(a) => a.iter().for_each(|x| x.walk(f)),
            _ => {}
        }
    }
    // what it holds down a path of names, taken out of it (the rest dropped)
    fn pluck(mut self, path: &[&str]) -> J {
        for k in path {
            self = match self {
                J::Obj(o) => o.into_iter().rev().find(|x| x.0 == *k).map_or(J::Null, |x| x.1),
                _ => J::Null,
            };
        }
        self
    }
}
impl std::ops::Index<&str> for J {
    type Output = J;
    fn index(&self, k: &str) -> &J {
        self.get(k)
    }
}
impl std::ops::Index<usize> for J {
    type Output = J;
    fn index(&self, i: usize) -> &J {
        self.list().get(i).unwrap_or(&NONE)
    }
}

// ---------- links ----------

// a letter, a digit or _ (the page's \w), and how long a text's start made of such letters is
fn wordy(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
fn idc(c: char) -> bool {
    wordy(c) || c == '-'
}
fn run(s: &str, ok: impl Fn(char) -> bool) -> usize {
    s.find(|c| !ok(c)).unwrap_or(s.len())
}
fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    Some(&s[i..i + s[i..].find(b)?])
}
// what follows http:// or https://, in small letters
fn after_scheme(s: &str) -> Option<String> {
    let low = s.to_ascii_lowercase();
    low.strip_prefix("https://").or(low.strip_prefix("http://")).map(str::to_string)
}

/// An address's parts: its host in small letters, its path, what follows its ?, and its # with what follows.
pub struct Url {
    pub host: String,
    pub path: String,
    pub query: String,
    pub hash: String,
}

pub fn url(link: &str) -> Option<Url> {
    let rest = ["https://", "http://"].iter().find_map(|s| link.get(..s.len()).filter(|h| h.eq_ignore_ascii_case(s)).map(|_| &link[s.len()..]))?;
    let (rest, hash) = rest.split_at(rest.find('#').unwrap_or(rest.len()));
    let (rest, query) = rest.split_at(rest.find('?').unwrap_or(rest.len()));
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = host.rsplit('@').next()?.split(':').next()?.to_ascii_lowercase();
    (!host.is_empty()).then(|| Url { host, path: if path.is_empty() { "/".into() } else { path.into() }, query: query.strip_prefix('?').unwrap_or("").into(), hash: hash.into() })
}

impl Url {
    /// A value of its query (list=…), as written there: None when it has none, or an empty one.
    pub fn param(&self, name: &str) -> Option<String> {
        let v = self.query.split('&').find_map(|p| p.split_once('=').filter(|x| x.0 == name).map(|x| x.1).or((p == name).then_some("")))?;
        let (b, mut out, mut i) = (v.as_bytes(), Vec::new(), 0);
        while i < b.len() {
            match (b[i], v.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
                (b'%', Some(x)) => {
                    out.push(x);
                    i += 3;
                }
                (c, _) => {
                    out.push(if c == b'+' { b' ' } else { c });
                    i += 1;
                }
            }
        }
        Some(String::from_utf8_lossy(&out).into_owned()).filter(|v| !v.is_empty())
    }
}

/// The link in what was pasted (the page's linkIn): the first address in it, without the full stop or the bracket that
/// ended its sentence.
pub fn link_in(s: &str) -> String {
    const ENDS: [char; 6] = [')', '.', ',', '!', '?', ']'];
    // (the app's own, wherever it is in it and however it's written, before any other; a session's hidden in another
    // site's address: that address whole, never the session's link taken out of it)
    if let Some(l) = crate::links::own(s) {
        return if l.is_empty() { crate::links::blanks(s).find(|w| crate::links::own(w).is_some()).unwrap_or(s.trim()).to_string() } else { l };
    }
    let stop = |c: char| c.is_whitespace() || "<>\"'".contains(c);
    let found = s.match_indices("http").find_map(|(i, _)| {
        let r = &s[i + 4..];
        let r = r.strip_prefix("s://").or(r.strip_prefix("://"))?;
        let n = run(r, |c| !stop(c));
        (n > 0).then(|| &s[i..s.len() - r.len() + n])
    });
    found.unwrap_or(s.trim()).trim_end_matches(ENDS).to_string()
}

/// What tells one list's link from another's (the page's linkKey): the same list, whatever the link's www., its last
/// slash or what a share added after a ?.
pub fn link_key(l: &str) -> String {
    let Some(u) = url(l) else { return l.to_string() };
    let host = u.host.strip_prefix("www.").or(u.host.strip_prefix("m.")).unwrap_or(&u.host);
    format!("{host}{}{}{}", u.path.trim_end_matches('/'), u.param("list").map_or(String::new(), |l| format!("?list={l}")), u.hash)
}

/// A playlist's or an album's link on YouTube, Spotify or Apple Music, or Spotify's short one (the page's PLAYLIST_LINK).
pub fn is_playlist_link(s: &str) -> bool {
    let Some(r) = after_scheme(s) else { return false };
    let line = &r[..run(&r, |c| !c.is_whitespace())];
    if super::more::is_link(s) {
        return true;
    }
    ["spotify.link/", "spotify.app.link/"].iter().any(|h| r.strip_prefix(*h).is_some_and(|x| x.starts_with(wordy)))
        || ["music.youtube.com", "www.youtube.com", "m.youtube.com", "youtube.com", "youtu.be", "open.spotify.com", "music.apple.com"]
            .iter()
            .any(|h| line.strip_prefix(*h).is_some_and(|x| ["list=", "/playlist/", "/album/", "/browse/vl", "/browse/mpreb_"].iter().any(|k| x.contains(*k))))
}

/// Spotify's short link, as Search reads it first (the page's /^https:\/\/spotify\.(app\.)?link\/\w/): a song's or a
/// list's — only reading it says which.
pub fn is_spotify_short(s: &str) -> bool {
    ["https://spotify.link/", "https://spotify.app.link/"].iter().any(|h| s.strip_prefix(*h).is_some_and(|x| x.starts_with(wordy)))
}

fn digits(x: &str) -> Option<&str> {
    Some(&x[..run(x, |c| c.is_ascii_digit())]).filter(|d| !d.is_empty())
}
// i=<digits> in a query: at its start, or after an &
fn song_in_query(q: &str) -> Option<&str> {
    let q = &q[..run(q, |c| !c.is_whitespace())];
    q.strip_prefix("i=").and_then(digits).or_else(|| q.match_indices("&i=").find_map(|(k, _)| digits(&q[k + 3..])))
}

/// A song's link on Spotify or Apple Music (the page's SONG_LINK).
pub fn is_song_link(s: &str) -> bool {
    let Some(r) = after_scheme(s) else { return false };
    if let Some(x) = r.strip_prefix("open.spotify.com/") {
        let x = match x.strip_prefix("intl-") {
            Some(y) => {
                let n = run(y, idc);
                if n == 0 || !y[n..].starts_with('/') {
                    return false;
                }
                &y[n + 1..]
            }
            None => x,
        };
        return x.strip_prefix("track/").is_some_and(|x| x.starts_with(wordy));
    }
    let Some(x) = r.strip_prefix("music.apple.com/") else { return false };
    let b = x.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_lowercase() || !b[1].is_ascii_lowercase() || b[2] != b'/' {
        return false;
    }
    let x = &x[3..];
    x.starts_with("song/") || x.strip_prefix("album/").is_some_and(|y| y[run(y, |c| !"?#".contains(c) && !c.is_whitespace())..].strip_prefix('?').is_some_and(|q| song_in_query(q).is_some()))
}

/// An Apple Music song's link: its store's country and the song's id (music.apple.com/us/song/name/123, or an album's
/// link with ?i=123).
pub fn apple_song(s: &str) -> Option<(String, String)> {
    let x = &s[s.find("music.apple.com/")? + 16..];
    let cc = x.get(..2).filter(|c| c.bytes().all(|b| b.is_ascii_lowercase()) && x[2..].starts_with('/'))?.to_string();
    let x = &x[3..];
    if let Some(y) = x.strip_prefix("song/") {
        let n = run(y, |c| !"/?#".contains(c));
        let id = (n > 0 && y[n..].starts_with('/')).then(|| digits(&y[n + 1..])).flatten().or_else(|| digits(y))?;
        return Some((cc, id.to_string()));
    }
    let y = x.strip_prefix("album/")?;
    let q = y[run(y, |c| !"?#".contains(c))..].strip_prefix('?')?;
    Some((cc, song_in_query(q)?.to_string()))
}

/// The video a YouTube link names (watch?v=, youtu.be/, shorts/, live/, embed/): the page's ytIdIn.
pub fn video_in(s: &str) -> Option<String> {
    let r = s.strip_prefix("https://").or(s.strip_prefix("http://"))?;
    let id = |x: &str| (run(x, idc) == 11).then(|| x[..11].to_string());
    let n = run(r, idc);
    let hosts = if n > 0 && r[n..].starts_with('.') { vec![&r[n + 1..], r] } else { vec![r] }; // (with a www. or music. before it, or none)
    for r in hosts {
        if let Some(v) = r.strip_prefix("youtu.be/").and_then(id) {
            return Some(v);
        }
        let Some(x) = r.strip_prefix("youtube.com/") else { continue };
        if let Some(v) = ["shorts/", "live/", "embed/"].iter().find_map(|p| x.strip_prefix(*p).and_then(id)) {
            return Some(v);
        }
        if let Some(q) = x.strip_prefix("watch?") {
            let q = &q[..run(q, |c| c != '#' && !c.is_whitespace())];
            if let Some(v) = q.strip_prefix("v=").and_then(id).or_else(|| q.match_indices("&v=").find_map(|(k, _)| id(&q[k + 3..]))) {
                return Some(v);
            }
        }
    }
    None
}

// ---------- a song not matched yet: its id ----------

/// The page's hash36: a text's letters folded into 32 bits (as JavaScript counts a letter: one past its plane by its
/// first half), written in base 36.
pub fn hash36(s: &str) -> String {
    let mut h: i32 = 0;
    for c in s.chars().map(|c| c as u32) {
        h = h.wrapping_mul(31).wrapping_add(if c > 0xFFFF { 0xD800 + ((c - 0x10000) >> 10) } else { c } as i32);
    }
    let (mut n, mut out) = (h as u32, Vec::new());
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// The id of a song that's in a list and not matched to the catalogue yet (the page's pendingTrack): q: and its name,
/// artist and length folded together — the same song, the same id, in this app and in the page's.
pub fn pending_id(title: &str, artist: &str, dur: u32) -> String {
    format!("q:{}", hash36(&format!("{title}|{artist}|{dur}")))
}

// ---------- the engine ----------

/// A song as a service's list names it. yt: its upload (a YouTube list's); apple: its id in Apple's catalogue, with
/// what Apple's pages say of it (its cover at 100 px, its preview, its genre); art: a Spotify song's cover, on
/// Spotify's own picture host.
// ponytail: Apple's release date isn't carried (the app's song has no place for it yet)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub dur: u32,
    pub yt: String,
    pub apple: String,
    pub art: String,
    pub preview: String,
    pub genre: String,
    pub no: u32, // (Apple's track and disc number, as the plugin's no and disc: 0, not given)
    pub disc: u32,
}

/// A list read. partial: some of it couldn't be read just now (what came is kept; read again later). more: its songs so
/// far, the rest still to come (Told). song: a song's link — that song alone. all: how many songs the service itself
/// counts in it (0: it hasn't said). gone: those of them it has no more, or that are no song — each as it's told to the
/// person, "" when the service gives no name either.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub name: String,
    pub from: &'static str,
    pub tracks: Vec<Song>,
    pub partial: bool,
    pub more: bool,
    pub song: bool,
    pub all: usize,
    pub gone: Vec<String>,
}

type Get<'a> = &'a (dyn Fn(&str, &[(&str, &str)]) -> Result<String, String> + Sync);
type Post<'a> = &'a (dyn Fn(&str, &str, &[(&str, &str)]) -> Result<String, String> + Sync);
pub type Kept = Mutex<Vec<(String, Instant, String)>>;

/// The reader, with the way it's given to ask (the app's own requests; a test's made-up ones).
pub struct Engine<'a> {
    pub get: Get<'a>,
    pub post: Post<'a>,
    /// A pause (ms): between a long list's pages when nobody waits, before a request is tried again.
    pub nap: &'a (dyn Fn(u64) + Sync),
    /// The id of the question Spotify's web player lists a playlist with: read from its script (4 MB) when Spotify no
    /// longer knows KNOWN, and kept.
    pub query: &'a Mutex<String>,
    /// The last minute's answers: a list imported again within it isn't asked for twice.
    pub kept: &'a Kept,
}

// a long list's pages: four asked at once (gentle: two, each 0.6 s after the last)
#[derive(Clone, Copy)]
struct Pace {
    pool: usize,
    gap: u64,
}

// A long list told as it comes in: its songs so far — its own page's at once, then from 500 on, then each time they're
// twice as many, so that what's done with them costs no more than twice the whole. false: that's enough of it.
struct Told<'a> {
    tell: &'a mut dyn FnMut(&List) -> bool,
    next: usize,
}
impl Told<'_> {
    fn on(&mut self, l: &mut List) -> bool {
        if l.tracks.len() < self.next {
            return true;
        }
        self.next = HEAD.max(2 * l.tracks.len());
        l.more = true;
        l.more = !(self.tell)(l);
        !l.more
    }
}
const HEAD: usize = 500; // (a list's first songs, there soon)
const APPLE: usize = 300; // (Apple's songs asked for at a time, as many as its own page shows)
const BROWSE: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";
const PLAYER: &str = "https://open.spotifycdn.com/cdn/build/web-player/web-player.";
const LISTS: &str = "fetchPlaylistContents";
const KNOWN: &str = "5c94045b048151be305a86df3e5c339309cbe07082e2f7975dbf14b055b06e6b"; // (that question's id, as its player had it on 26 Dec 2026)

fn web_music() -> serde_json::Value {
    json!({ "client": { "clientName": "WEB_REMIX", "clientVersion": "1.20250101.01.00", "hl": "en", "gl": "US" } })
}
fn runs(v: &J) -> String {
    v["runs"].list().iter().map(|x| x["text"].s()).collect()
}
// "1:02:03" → 3723
fn secs(t: &str) -> u32 {
    t.split(':').fold(0., |a, n| a * 60. + n.trim().parse::<f64>().unwrap_or(0.)).max(0.) as u32
}
fn whole(ms: f64) -> u32 {
    (ms / 1000.).round().max(0.) as u32
}
// "3,606 tracks" → 3606
fn count(t: &str) -> usize {
    t.chars().filter(char::is_ascii_digit).take(6).collect::<String>().parse().unwrap_or(0)
}
// Apple's cover address, its size left open ({w}x{h}bb.{f}): at 100 px, as Apple's own search gives it
fn apple_art(u: &str) -> String {
    let tails = ["", "bb", "{c}"].iter().flat_map(|a| [".{f}", ".jpg", ".png", ".webp"].iter().map(move |b| format!("/{{w}}x{{h}}{a}{b}")));
    let host = u.strip_prefix("https://").map(|r| &r[..r.find('/').unwrap_or(r.len())]).unwrap_or("");
    let ok = host.len() > ".mzstatic.com".len() && host.ends_with(".mzstatic.com") && host.chars().all(|c| idc(c) || c == '.');
    tails.filter(|_| ok).find_map(|t| u.strip_suffix(t.as_str()).filter(|x| x.len() > 9 + host.len()).map(|x| format!("{x}/100x100bb.jpg"))).unwrap_or_default()
}
// a Spotify cover's address, on Spotify's own picture host whichever of its hosts the page named
fn scdn(u: &str) -> String {
    let rest = u.strip_prefix("https://").and_then(|r| {
        let n = run(r, |c| idc(c) || c == '.');
        (n > 0).then(|| r[n..].strip_prefix("/image/")).flatten()
    });
    rest.map_or(u.to_string(), |r| format!("https://i.scdn.co/image/{r}"))
}
// &#39; &#x27; &lt; &gt; &quot; &apos; and, last, &amp;
fn entities(s: &str) -> String {
    let (mut out, mut r) = (String::new(), s);
    while let Some(i) = r.find("&#") {
        out.push_str(&r[..i]);
        let x = &r[i + 2..];
        let (radix, y) = x.strip_prefix(['x', 'X']).map_or((10, x), |y| (16, y));
        let n = run(y, |c| c.is_digit(radix));
        match (n > 0 && y[n..].starts_with(';')).then(|| u32::from_str_radix(&y[..n], radix).ok().and_then(char::from_u32)).flatten() {
            Some(c) => {
                out.push(c);
                r = &y[n + 1..];
            }
            None => {
                out.push_str("&#");
                r = x;
            }
        }
    }
    out.push_str(r);
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}
// the first playlistId in an album's answer that is the album's own list (OLAK5uy_…)
fn album_list(j: &J) -> Option<&str> {
    match j {
        J::Obj(o) => o.iter().find_map(|(k, v)| match v {
            J::Str(s) if k == "playlistId" && s.len() > 8 && s.starts_with("OLAK5uy_") && s.chars().all(idc) => Some(s.as_str()),
            _ => album_list(v),
        }),
        J::Arr(a) => a.iter().find_map(album_list),
        _ => None,
    }
}
// a pass as a web player's script carries one: three runs of letters with full stops between, the first beginning eyJ
fn pass_in(t: &str) -> Option<&str> {
    let mut past = 0; // (an "eyJ" inside a run already read can't begin one — its run ends where that one's did —: not read again, a crafted MB of them took hours)
    t.match_indices("eyJ").find_map(|(i, _)| {
        if i < past {
            return None;
        }
        let x = &t[i..];
        let a = 3 + run(&x[3..], idc);
        past = i + a;
        let b = run(x.get(a + 1..)?, idc);
        let c = run(x.get(a + 2 + b..)?, idc);
        (a > 3 && b > 0 && c > 0 && x[a..].starts_with('.') && x[a + 1 + b..].starts_with('.')).then(|| &x[..a + 2 + b + c])
    })
}

impl Engine<'_> {
    /// A playlist (or album, or song) from its link. gentle: more slowly, for a read nobody is waiting for. tell: a long
    /// one's songs so far, each time there are many more of them (Told); false: that's enough, no more of it is asked for.
    pub fn read(&self, link: &str, gentle: bool, tell: &mut dyn FnMut(&List) -> bool) -> Result<List, String> {
        let pace = if gentle { Pace { pool: 2, gap: 600 } } else { Pace { pool: 4, gap: 0 } };
        self.read_at(link.trim(), pace, &mut Told { tell, next: 0 })
    }

    // an answer asked for again within a minute is the first one's (a failed one is asked for again; one of more than 8 MB
    // too — 24 of them kept would fill the memory)
    fn once(&self, key: &str, f: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
        if let Some(x) = self.kept.lock().unwrap().iter().find(|x| x.0 == key && x.1.elapsed() < Duration::from_secs(60)) {
            return Ok(x.2.clone());
        }
        let v = f()?;
        if v.len() > 8 << 20 {
            return Ok(v);
        }
        let mut k = self.kept.lock().unwrap();
        k.retain(|x| x.0 != key && x.1.elapsed() < Duration::from_secs(60));
        k.push((key.to_string(), Instant::now(), v.clone()));
        if k.len() > 24 {
            k.remove(0);
        }
        Ok(v)
    }
    fn page_of(&self, url: &str) -> Result<String, String> {
        self.once(url, || (self.get)(url, &[("User-Agent", UA)]))
    }
    // three tries, 2 s then 4 s apart
    fn retry<T>(&self, f: impl Fn() -> Option<T>) -> Option<T> {
        f().or_else(|| self.again(&f))
    }
    fn again<T>(&self, f: impl Fn() -> Option<T>) -> Option<T> {
        [2000, 4000].iter().find_map(|ms| {
            (self.nap)(*ms);
            f()
        })
    }
    // a long list's pages, a few asked at once, the next as soon as one is in: page(at) → its answer, or None (after its
    // own tries). Each is taken in its place in the list, as soon as those before it are; take false: no more of them
    fn pages<T: Send>(&self, offsets: &[usize], pace: Pace, page: &(dyn Fn(usize) -> Option<T> + Sync), take: &mut dyn FnMut(Option<T>) -> bool) {
        let (next, (tx, rx)) = (AtomicUsize::new(0), std::sync::mpsc::channel());
        std::thread::scope(|s| {
            for _ in 0..pace.pool.min(offsets.len()) {
                let (tx, next) = (tx.clone(), &next);
                s.spawn(move || loop {
                    let i = next.fetch_add(1, Relaxed);
                    let Some(at) = offsets.get(i) else { break };
                    (self.nap)(pace.gap);
                    if tx.send((i, page(*at))).is_err() {
                        break; // (no more of them wanted)
                    }
                });
            }
            drop(tx);
            let (mut early, mut n) = (HashMap::new(), 0);
            'all: for (i, v) in rx {
                early.insert(i, v);
                while let Some(v) = early.remove(&n) {
                    n += 1;
                    if !take(v) {
                        break 'all;
                    }
                }
            }
        });
    }
    // YouTube Music's own question (a list's page, an album's, the next page): its answer, read; key: kept for a minute.
    // (An error of its own asked again — read as a page, it was one with no songs and no next: the end of the list.
    // Its "no" to a list that's private or gone, 4xx, is the answer.)
    fn browse(&self, key: Option<&str>, body: serde_json::Value) -> Option<J> {
        let got = std::cell::RefCell::new(None); // (read already, to see that it is an answer: not read twice)
        let ask = || {
            let t = (self.post)(BROWSE, &body.to_string(), &[("Content-Type", "application/json"), ("User-Agent", UA), ("Origin", "https://music.youtube.com"), ("Referer", "https://music.youtube.com/")])?;
            let no = |j: &J| j["error"].yes() && !(400. ..429.).contains(&j["error"]["code"].n());
            let j = J::parse(&t).filter(|j| !no(j)).ok_or_else(|| "not an answer".to_string())?;
            got.replace(Some(j));
            Ok(t)
        };
        let go = || {
            let t = (match key { Some(k) => self.once(k, &ask), None => ask() }).ok()?;
            got.take().or_else(|| J::parse(&t))
        };
        go().or_else(|| if net::limited() { None } else { self.again(go) }) // (YouTube refusing this connection: it would be refused again)
    }

    // the id of the question Spotify's web player lists a playlist with (`op`; an album's: not kept, one over 100 songs
    // is rare): the one kept, else KNOWN; fresh — Spotify said it's out of date
    fn spotify_query(&self, op: &str, fresh: bool) -> Result<String, String> {
        let keep = op == LISTS;
        let q = Some(self.query.lock().unwrap().clone()).filter(|q| !q.is_empty()).unwrap_or(KNOWN.into());
        if keep && !fresh && is_query(&q) {
            return Ok(q);
        }
        if keep {
            self.doubt();
        }
        let page = (self.get)("https://open.spotify.com/", &[("User-Agent", UA)])?;
        let asks = format!("\"{op}\",\"query\",\"");
        for (i, _) in page.match_indices(PLAYER) {
            let x = &page[i + PLAYER.len()..];
            let n = run(x, wordy);
            if n == 0 || !x[n..].starts_with(".js") {
                continue;
            }
            let js = (self.get)(&format!("{PLAYER}{}.js", &x[..n]), &[("User-Agent", UA)])?;
            let found = js.match_indices(&asks).find_map(|(k, _)| js[k + asks.len()..].get(..65).filter(|h| h.is_char_boundary(64) && is_query(&h[..64]) && h.ends_with('"')).map(|h| h[..64].to_string()));
            if let Some(q) = found {
                if keep {
                    *self.query.lock().unwrap() = q.clone();
                }
                return Ok(q);
            }
        }
        Err("Spotify web player changed".into())
    }

    // (the id known now may be out of date: read again from the player before the next list)
    fn doubt(&self) {
        *self.query.lock().unwrap() = "?".into();
    }

    // a Spotify playlist's rows, or an album's past its embed's 100, by its web player's own question: its songs, how
    // many it has, those gone from it; partial, more (`name`: the List's; `album`: one's cover)
    fn spotify_contents(&self, name: &str, album: Option<&str>, id: &str, pass: &str, pace: Pace, told: &mut Told) -> Result<List, String> {
        let (cover, album) = (album.unwrap_or(""), album.is_some());
        let (op, uri, at) = if album { ("queryAlbumTracks", format!("spotify:album:{id}"), ["data", "albumUnion", "tracksV2"]) } else { (LISTS, format!("spotify:playlist:{id}"), ["data", "playlistV2", "content"]) };
        let mut query = self.spotify_query(op, false)?;
        let auth = format!("Bearer {pass}");
        let ask = |q: &str, at: usize, n: usize| {
            let body = json!({ "variables": { "uri": uri, "offset": at, "limit": n }, "operationName": op, "extensions": { "persistedQuery": { "version": 1, "sha256Hash": q } } });
            (self.post)("https://api-partner.spotify.com/pathfinder/v2/query", &body.to_string(), &[("Authorization", &auth), ("Content-Type", "application/json;charset=UTF-8"), ("User-Agent", UA)])
        };
        // a page of it: its rows and how many the list has — or Err: Spotify says the question's id is out of date
        let one = |q: &str, from: usize, n: usize| -> Option<Result<(Vec<J>, usize), ()>> {
            let t = (if from < HEAD { self.once(&format!("spotify:{id}:{q}:{from}"), || ask(q, from, n)) } else { ask(q, from, n) }).ok()?;
            let head: String = t.chars().take(200).collect::<String>().to_lowercase();
            if head.contains("invalid query hash") || head.contains("persistedquerynotfound") {
                return Some(Err(()));
            }
            let c = J::parse(&t)?.pluck(&at);
            let total = c["totalCount"].n().clamp(0., 20000.) as usize;
            match c.pluck(&["items"]) {
                J::Arr(items) => Some(Ok((items, total))),
                _ => None,
            }
        };
        let page = |q: &str, from: usize, n: usize| self.retry(|| one(q, from, n));
        // the first 500, in two halves asked at once (a page takes its time by the song), say how long it is; the rest then
        // four at once, up to a thousand each and all as long, so the last isn't waited for alone (a page that won't come:
        // the others kept, partial; one shorter than asked, before the end: the rest of it a hundred at a time)
        let head = |q: &str| -> Option<Result<(Vec<J>, usize), ()>> {
            let (a, b) = std::thread::scope(|s| {
                let b = s.spawn(|| one(q, HEAD / 2, HEAD / 2)); // (asked once: a shorter list has nothing there, and isn't kept waiting)
                (page(q, 0, HEAD / 2), b.join().ok().flatten())
            });
            let (mut rows, total) = match a? {
                Ok(p) => p,
                Err(()) => return Some(Err(())),
            };
            if let Some(Ok((b, _))) = b.filter(|_| rows.len() == HEAD / 2) {
                rows.extend(b); // (else asked for again, with the rest)
            }
            Some(Ok((rows, total)))
        };
        let mut first = head(&query);
        if matches!(first, Some(Err(()))) {
            query = self.spotify_query(op, true)?; // (Spotify's player changed since: its id read again)
            first = head(&query);
        }
        let Some(Ok((first, total))) = first else { return Err("Spotify playlist unreadable".into()) };
        // (each row a song — a file of the listener's own by the names it has — or one Spotify has no more: its name
        // empty, or not a song at all, a podcast's episode)
        let row = |it: &J| -> Result<Song, String> {
            let t = if album { &it["track"] } else { &it["itemV2"]["data"] };
            let title = t["name"].text();
            match t["__typename"].s() {
                "LocalTrack" if !title.is_empty() => Ok(Song { title, artist: t["artistName"].s().into(), album: t["albumName"].s().into(), dur: whole(t["localTrackDuration"]["totalMilliseconds"].n()), ..Default::default() }),
                k if !title.is_empty() && (album || k == "Track") => {
                    let art = t["albumOfTrack"]["coverArt"]["sources"].list().iter().find(|x| x["width"].n() == 640.).map_or("", |x| x["url"].s());
                    let ms = t["trackDuration"]["totalMilliseconds"].n().max(t["duration"]["totalMilliseconds"].n());
                    let (of, art) = if album { (name, cover) } else { (t["albumOfTrack"]["name"].s(), art) };
                    Ok(Song { title, artist: t["artists"]["items"][0]["profile"]["name"].s().into(), album: of.into(), dur: whole(ms), art: art.into(), ..Default::default() })
                }
                k => Err(if title.is_empty() || k == "Track" { String::new() } else { format!("{title} (not a song)") }),
            }
        };
        let mut l = List { name: name.into(), from: "Spotify", all: total, ..Default::default() };
        let add = |items: &[J], l: &mut List| {
            for it in items {
                match row(it) {
                    Ok(s) => l.tracks.push(s),
                    Err(e) => l.gone.push(e),
                }
            }
        };
        add(&first, &mut l);
        let left = total.saturating_sub(first.len());
        if left == 0 || !told.on(&mut l) {
            return Ok(l);
        }
        let each = left.div_ceil(left.div_ceil(1000 * pace.pool) * pace.pool).max(300).next_multiple_of(100);
        let offsets: Vec<usize> = (first.len()..total).step_by(each).collect();
        let part = |at: usize| -> Option<Result<Vec<J>, ()>> {
            let mut rows = match page(&query, at, each)? {
                Ok(p) => p.0,
                Err(()) => return Some(Err(())),
            };
            while at + rows.len() < total.min(at + each) {
                match page(&query, at + rows.len(), 100) {
                    Some(Ok((more, _))) if !more.is_empty() => rows.extend(more),
                    _ => break,
                }
            }
            rows.truncate(each); // (never into the next one's: no song twice)
            Some(Ok(rows))
        };
        let mut old = false;
        self.pages(&offsets, pace, &part, &mut |c| {
            old = matches!(c, Some(Err(())));
            if let Some(Ok(rows)) = c {
                add(&rows, &mut l);
            }
            !old && (l.tracks.len() + l.gone.len() >= total || told.on(&mut l))
        });
        if old {
            self.doubt(); // (its player changed just now: what came is kept, and the rest read again later)
        }
        l.partial = !l.more && l.tracks.len() + l.gone.len() < total; // (a page that didn't come, or came short)
        Ok(l)
    }

    fn read_at(&self, link: &str, pace: Pace, told: &mut Told) -> Result<List, String> {
        let u = url(link).ok_or("not a playlist link")?;
        let host = u.host.as_str();
        let under = |site: &str| host == site || host.ends_with(&format!(".{site}"));

        if let Some(r) = super::more::read(self, &u, link) {
            return r; // (ListenBrainz, Audius: bridge/more.rs)
        }

        // ---------- the Spotify app's short link: its page names the playlist, or the song ----------
        if host == "spotify.link" || host == "spotify.app.link" {
            let page = (self.get)(link, &[("User-Agent", UA)])?;
            let named = page.match_indices("open.spotify.com/").find_map(|(i, _)| {
                let x = &page[i + 17..];
                let kind = ["playlist", "album", "track"].into_iter().find(|k| x.strip_prefix(k).is_some_and(|y| y.starts_with('/')))?;
                let id = &x[kind.len() + 1..];
                (run(id, |c| c.is_ascii_alphanumeric()) >= 22).then(|| format!("https://open.spotify.com/{kind}/{}", &id[..22]))
            });
            return self.read_at(&named.ok_or("not a playlist link")?, pace, told);
        }

        // ---------- YouTube, YouTube Music ----------
        if under("youtube.com") || host == "youtu.be" {
            let named = |before: &str| u.path.find(before).map(|i| &u.path[i + before.len()..]).map(|x| &x[..run(x, idc)]).filter(|x| !x.is_empty());
            let mut id = u.param("list").or_else(|| named("/browse/VL").map(str::to_string));
            if let Some(album) = named("/browse/MPREb_").map(|x| format!("MPREb_{x}")) {
                // (a YouTube Music album's own page: its list of songs)
                let a = self.browse(Some(&format!("ytm:{album}")), json!({ "context": web_music(), "browseId": album }));
                id = a.as_ref().and_then(album_list).map(str::to_string);
            }
            let id = id.ok_or("not a playlist link")?;
            let mut json = self.browse(Some(&format!("ytm:VL{id}")), json!({ "context": web_music(), "browseId": format!("VL{id}") })).ok_or(if net::limited() { "YouTube is slowing this connection down: try again in a few minutes" } else { "YouTube didn't answer: try again in a moment" })?;
            if json["error"].yes() {
                return Err("YouTube playlist unreadable".into()); // (private, or gone)
            }
            let head = ["musicResponsiveHeaderRenderer", "musicDetailHeaderRenderer", "musicEditablePlaylistDetailHeaderRenderer"].iter().map(|k| json.find(k)).find(|h| h.yes()).unwrap_or(&NONE);
            let name = runs(head.find("title"));
            // ("70K views • 3,606 tracks • 10 days": those it hides — deleted, made private — counted too)
            let all = runs(head.find("secondSubtitle")).split(" • ").find(|x| ["track", "song", "video"].iter().any(|w| x.trim_end_matches('s').ends_with(w))).map_or(0, count);
            let (mut l, mut tokens) = (List { from: "YouTube", all, ..Default::default() }, HashSet::new());
            // (every page of it: 200 at most, ~20,000 songs)
            for page in 0..200 {
                json.walk(&mut |o| {
                    let r = &o["musicResponsiveListItemRenderer"];
                    let col = |i: usize| runs(&r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]);
                    let (vid, title) = (r["playlistItemData"]["videoId"].s(), col(0));
                    if vid.is_empty() && title.is_empty() {
                        return true;
                    }
                    if ["Song deleted", "Deleted video", "Private video"].contains(&title.as_str()) {
                        l.gone.push(String::new());
                        return false;
                    }
                    // (a row with no upload of its own: found by its name, as another service's songs are)
                    let len = runs(&r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]);
                    l.tracks.push(Song { title, artist: col(1).split(" • ").next().unwrap_or("").to_string(), album: col(2), dur: secs(&len), yt: vid.into(), ..Default::default() });
                    false
                });
                let token = Some(json.find("continuationCommand")["token"].s()).filter(|t| !t.is_empty()).unwrap_or(json.find("nextContinuationData")["continuation"].s()).to_string();
                // (an album's list has no title of its own: the album its songs all share)
                let one = l.tracks.first().map(|t| t.album.as_str()).filter(|a| !a.is_empty() && l.tracks.iter().all(|t| t.album == *a));
                l.name = if name.is_empty() { one.unwrap_or("YouTube playlist") } else { &name }.to_string();
                if token.is_empty() || !told.on(&mut l) {
                    break;
                }
                (self.nap)(pace.gap);
                let key = format!("ytm:{token}");
                // (a page that says it's the next one of itself would be the same songs for ever)
                match self.browse(Some(&key).filter(|_| page < 4).map(String::as_str), json!({ "context": web_music(), "continuation": token })).filter(|j| !j["error"].yes() && tokens.insert(token)) {
                    Some(j) => json = j,
                    None => {
                        l.partial = true;
                        break;
                    }
                }
            }
            if !l.partial && !l.more {
                l.gone.resize(l.gone.len().max(all.saturating_sub(l.tracks.len())), String::new());
            }
            return Ok(l);
        }

        // ---------- Spotify ----------
        if under("spotify.com") {
            let (kind, id) = u
                .path
                .match_indices('/')
                .find_map(|(i, _)| {
                    let x = &u.path[i + 1..];
                    let kind = ["playlist", "album", "track"].into_iter().find(|k| x.strip_prefix(k).is_some_and(|y| y.starts_with('/')))?;
                    let id = &x[kind.len() + 1..];
                    Some((kind, &id[..run(id, |c| c.is_ascii_alphanumeric())])).filter(|x| !x.1.is_empty())
                })
                .ok_or("not a playlist link")?;
            let html = self.page_of(&format!("https://open.spotify.com/embed/{kind}/{id}"))?;
            let st = between(&html, "<script id=\"__NEXT_DATA__\" type=\"application/json\">", "</script>").and_then(J::parse).unwrap_or(J::Null).pluck(&["props", "pageProps", "state"]);
            let e = &st["data"]["entity"];
            // (a song's link: that song alone, its cover on Spotify's picture host, as a long list's are)
            if kind == "track" {
                if !e["name"].yes() {
                    return Err("Spotify page changed".into());
                }
                let art = e["visualIdentity"]["image"].list().iter().find(|x| x["maxWidth"].n() == 640.).map_or(String::new(), |x| scdn(x["url"].s()));
                let song = Song { title: e["name"].text(), artist: e["artists"][0]["name"].s().into(), dur: whole(e["duration"].n()), art, ..Default::default() };
                return Ok(List { name: e["name"].text(), from: "Spotify", tracks: vec![song], song: true, all: 1, ..Default::default() });
            }
            if !e["trackList"].yes() {
                return Err("Spotify page changed".into());
            }
            // (its embed's rows: 100 at most, a playlist's with no album and no cover; an album's: its own name and cover.
            // Its artists come as "A, B" — a no-break space after the comma, so "Earth, Wind & Fire" is one of them)
            let (album, name) = (kind == "album", Some(e["name"].text()).filter(|n| !n.is_empty()).unwrap_or("Spotify playlist".into()));
            let art = e["visualIdentity"]["image"].list().iter().find(|x| album && x["maxWidth"].n() == 640.).map_or(String::new(), |x| scdn(x["url"].s()));
            let mut l = List { name: name.clone(), from: "Spotify", ..Default::default() };
            for t in e["trackList"].list() {
                let (title, song) = (t["title"].text(), matches!(t["entityType"].s(), "" | "track"));
                if title.is_empty() || !song {
                    l.gone.push(if title.is_empty() { title } else { format!("{title} (not a song)") });
                    continue;
                }
                l.tracks.push(Song { title, artist: t["subtitle"].s().split(",\u{a0}").next().unwrap_or("").trim().into(), album: if album { name.clone() } else { String::new() }, dur: whole(t["duration"].n()), art: art.clone(), ..Default::default() });
            }
            let shown = l.tracks.len() + l.gone.len();
            let pass = st["settings"]["session"]["accessToken"].s();
            // (100 of them: there may be more, asked by its web player's question. A short list's page has all its songs)
            let cut = shown >= 100;
            l.all = if cut { 0 } else { shown };
            if cut && told.on(&mut l) {
                match self.spotify_contents(&name, album.then_some(&art), id, pass, pace, told) {
                    // (fewer than its embed showed: not the whole of it)
                    Ok(c) if c.tracks.len() + c.gone.len() >= shown => return Ok(c),
                    // (Spotify not answering just now: its embed's first 100, and the rest read again later)
                    _ => {
                        self.doubt();
                        l.partial = true;
                    }
                }
            }
            return Ok(l);
        }

        // ---------- Apple Music ----------
        if under("apple.com") {
            let html = self.page_of(link)?;
            let j = between(&html, "<script type=\"application/json\" id=\"serialized-server-data\">", "</script>").and_then(J::parse).filter(J::yes).ok_or("Apple Music page changed")?;
            // (the list's own rows, its "track-lockup"s: a song that's in it twice twice, a music video by its song, looked
            // up by its name. A page without them: every song on it, once. Its header says how many it has, up to the
            // page's own 300)
            let (mut own, mut any, mut seen, mut all, mut cover) = (Vec::new(), Vec::new(), HashSet::new(), 0, String::new());
            j.walk(&mut |o| {
                let (d, what) = (&o["contentDescriptor"], o["id"].s());
                let (kind, mine) = (d["kind"].s(), what.starts_with("track-lockup"));
                if what.starts_with("playlist-detail-header") || what.starts_with("album-detail-header") {
                    (all, cover) = (o["trackCount"].n().clamp(0., 1e5) as usize, apple_art(o["artwork"]["dictionary"]["url"].s()));
                }
                let id = if kind == "song" { d["identifiers"]["storeAdamID"].text() } else { String::new() };
                if id.is_empty() && !mine || !matches!(o["title"], J::Str(_)) {
                    return true;
                }
                let artist = Some(o["artistName"].s()).filter(|a| !a.is_empty()).unwrap_or(o["subtitleLinks"][0]["title"].s());
                let song = Song { title: o["title"].s().into(), artist: artist.into(), dur: whole(o["duration"].n()), apple: id.clone(), album: o["tertiaryLinks"][0]["title"].s().into(), art: apple_art(o["artwork"]["dictionary"]["url"].s()), no: o["trackNumber"].n() as u32, ..Default::default() };
                if mine {
                    own.push(song);
                } else if seen.insert(id) {
                    any.push(song);
                }
                false
            });
            let mut tracks = if own.is_empty() { any } else { own };
            // (its own clean name, apple:title; the page title's is "… by its curator - Apple Music")
            let title = || {
                let t = between(&html, "<title>", "</title>").filter(|t| !t.contains('<')).unwrap_or("");
                let t = t.strip_prefix('\u{200e}').unwrap_or(t);
                let cut = t.match_indices('-').find_map(|(i, _)| {
                    let (a, b) = (t[..i].trim_end(), t[i + 1..].trim_start());
                    (a.len() < i && b.len() < t.len() - i - 1 && ["Playlist", "Album", "Single", "EP"].iter().any(|w| b.starts_with(w))).then_some(a.len())
                });
                &t[..cut.unwrap_or(t.len())]
            };
            let name = between(&html, "<meta name=\"apple:title\" content=\"", "\"").filter(|n| !n.is_empty()).unwrap_or_else(title);
            let name = Some(entities(name).trim().to_string()).filter(|n| !n.is_empty()).unwrap_or("Apple Music playlist".into());
            // (a playlist's link, or an album's: its store's country and the list's own id)
            let seg: Vec<&str> = u.path.split('/').collect();
            let own = |s: &&str| s.strip_prefix("pl.").map(|x| run(x, |c| idc(c) || c == '.')).filter(|n| *n > 0).map(|n| s[..3 + n].to_string());
            let num = |s: &&str| Some(s.to_string()).filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
            let cc = seg.get(1).filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_lowercase()));
            let list = match (cc, seg.get(2)) {
                (Some(cc), Some(&"playlist")) => seg.get(4).filter(|_| !seg[3].is_empty()).and_then(own).or_else(|| seg.get(3).and_then(own)).map(|id| format!("{cc}/playlists/{id}")),
                (Some(cc), Some(&"album")) => seg.get(4).and_then(num).or_else(|| seg.get(3).and_then(num)).map(|id| format!("{cc}/albums/{id}")),
                _ => None,
            };
            let album = u.path.contains("/album/");
            // (an album's songs: its name, and its cover — its page's rows have none)
            let dress = |t: &mut Song| {
                if album && t.album.is_empty() {
                    t.album = name.clone();
                }
                if album && t.art.is_empty() {
                    t.art = cover.clone();
                }
            };
            tracks.iter_mut().for_each(dress);
            // (its page shows its first 300, and says where the rest of a longer one begins. One that doesn't say, full to its
            // 300 — its rows, or, one of them gone, the songs its header counts —, is asked past them all the same)
            let (rows, full) = (tracks.len(), |n: &usize| *n >= APPLE && *n % 100 == 0);
            // (another shelf's own next isn't the songs')
            let says = j.find("nextIntent")["url"].s().split_once("/tracks?").and_then(|x| digits(x.1.split_once("offset=")?.1)?.parse().ok());
            let from = says.or([rows, all.max(rows)].into_iter().find(full)).filter(|_| list.is_some());
            let gone = vec![String::new(); from.unwrap_or(all).saturating_sub(rows)];
            let mut l = List { name, from: "Apple Music", tracks, all: if from.is_some() { 0 } else { all.max(rows) }, gone, ..Default::default() };
            if let (Some(list), Some(from), true) = (list, from, from.is_none() || told.on(&mut l)) {
                // (past the page's: Apple Music's web API, with its web player's own pass — in its script)
                let js = html.match_indices("/assets/index").find_map(|(i, _)| {
                    let x = &html[i..];
                    let x = &x[..run(x, |c| c != '"' && c != '\'')];
                    x.rfind(".js").filter(|k| *k >= 13).map(|k| &x[..k + 3])
                });
                let pass = js.and_then(|js| self.page_of(&format!("https://music.apple.com{js}")).ok()).and_then(|t| pass_in(&t).map(|p| format!("Bearer {p}")));
                l.partial = pass.is_none(); // (its script reshaped: the page's 300, and the importer says so)
                if let Some(auth) = pass {
                    let ask = |at: usize, n: usize| (self.get)(&format!("https://amp-api.music.apple.com/v1/catalog/{list}/tracks?offset={at}&limit={n}"), &[("Authorization", &auth), ("Origin", "https://music.apple.com"), ("User-Agent", UA)]);
                    let some = |at: usize, n: usize| -> Option<J> {
                        self.retry(|| {
                            let r = J::parse(&(if at < HEAD { self.once(&format!("apple:{list}:{at}"), || ask(at, n)) } else { ask(at, n) }).ok()?)?;
                            if r["errors"].list().iter().any(|e| e["status"].s() == "404") {
                                return Some(J::Obj(vec![("data".into(), J::Arr(Vec::new()))])); // (404: past its end, no more)
                            }
                            r["data"].yes().then_some(r)
                        })
                    };
                    // a page of it, however many Apple sends at a time (where the next begins, it says): its songs, and
                    // whether there's more. (Its length isn't said: the next is asked for as each comes in, till one is the
                    // last — three asked past the end at most)
                    let end = AtomicUsize::new(20000);
                    let page = |at: usize| -> Option<(Vec<J>, bool)> {
                        let (mut rows, mut here) = (Vec::new(), at);
                        while at < end.load(Relaxed) {
                            let r = some(here, at + APPLE - here)?;
                            let next: Option<usize> = r["next"].s().split_once("offset=").and_then(|x| digits(x.1)?.parse().ok());
                            if let J::Arr(l) = r.pluck(&["data"]) {
                                rows.extend(l);
                            }
                            match next {
                                Some(n) if n > here && n < at + APPLE => here = n,
                                Some(_) => return Some((rows, true)),
                                None => {
                                    end.fetch_min(at, Relaxed);
                                }
                            }
                        }
                        Some((rows, false))
                    };
                    let (offsets, mut done): (Vec<usize>, _) = ((from..20000).step_by(APPLE).collect(), false);
                    self.pages(&offsets, pace, &page, &mut |r| {
                        let Some((r, on)) = r else {
                            l.partial = true;
                            return false;
                        };
                        for t in &r {
                            let a = &t["attributes"];
                            if !a["name"].yes() {
                                l.gone.push(String::new());
                                continue;
                            }
                            let genres = a["genreNames"].list();
                            let genre = genres.iter().map(J::s).find(|g| *g != "Music").or(genres.first().map(J::s)).unwrap_or("");
                            let apple = if t["type"].s() == "music-videos" { String::new() } else { t["id"].text() };
                            l.tracks.push(Song { title: a["name"].text(), artist: a["artistName"].s().into(), dur: whole(a["durationInMillis"].n()), apple, album: a["albumName"].s().into(), art: apple_art(a["artwork"]["url"].s()), preview: a["previews"][0]["url"].s().into(), genre: genre.into(), no: a["trackNumber"].n() as u32, disc: a["discNumber"].n() as u32, ..Default::default() });
                        }
                        done = !on;
                        on && told.on(&mut l)
                    });
                    if done {
                        l.all = l.tracks.len() + l.gone.len(); // (how long a long one is, only its end says)
                    }
                }
            }
            return Ok(l);
        }
        Err("not a YouTube, Spotify or Apple Music link".into())
    }
}

fn is_query(q: &str) -> bool {
    q.len() == 64 && q.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------- the app's own reading ----------

static QUERY: Mutex<String> = Mutex::new(String::new());
static KEPT: Kept = Mutex::new(Vec::new());

/// Spotify's query id as its player gave it ("" when it wasn't read: kept between runs by the app, its 4 MB aren't read
/// again), and what was kept given back as the app starts.
pub fn query_kept() -> String {
    Some(QUERY.lock().unwrap().clone()).filter(|q| is_query(q)).unwrap_or_default()
}
pub fn set_query(q: &str) {
    if is_query(q) {
        *QUERY.lock().unwrap() = q.to_string();
    }
}

/// A list read by the app's own requests (net.rs: no cookies, nothing signed in) — YouTube's at the listener's pace
/// kept there; the others given a minute each: a megabyte's page on a slow line was cut off before, and its list said
/// to be private.
pub fn read(link: &str, gentle: bool, tell: &mut dyn FnMut(&List) -> bool) -> Result<List, String> {
    fn ask(url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<String, String> {
        (if url.starts_with("https://music.youtube.com/") { net::text(url, headers, body) } else { net::long(url, headers, body) }).map_err(|e| format!("network: {e}"))
    }
    let nap = |ms: u64| std::thread::sleep(Duration::from_millis(ms));
    // (a long Apple list's page in: its web player's script is read next, and the line to the address the rest is asked of
    // made meanwhile, nothing asked on it yet)
    let tell = &mut |l: &List| {
        if l.from == "Apple Music" && l.tracks.len() <= APPLE {
            net::ready(&["amp-api.music.apple.com"]);
        }
        tell(l)
    };
    Engine { get: &|u, h| ask(u, h, None), post: &|u, b, h| ask(u, h, Some(b)), nap: &nap, query: &QUERY, kept: &KEPT }.read(link, gentle, tell)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn an_answer_is_read_in_the_order_it_was_written() {
        let j = J::parse(r#" {"b":{"token":""},"a":[{"x":{"token":"first"}},{"token":"second"}],"10":1,"9":{"token":"nine"},"s":"a\u00e9\ud83d\udd25\n\"q\" \ud83d","n":-12.5e1,"t":true,"z":null} "#).unwrap();
        let names: Vec<&str> = match &j {
            J::Obj(o) => o.iter().map(|x| x.0.as_str()).collect(),
            _ => Vec::new(),
        };
        assert_eq!(names, ["9", "10", "b", "a", "s", "n", "t", "z"], "whole-number names first, the rest as written");
        assert_eq!((j.find("token").s(), j["a"].find("token").s(), j["b"].find("token").yes()), ("nine", "first", false), "the first that is something");
        assert_eq!((j["s"].s(), j["n"].n(), j["t"].yes(), j["z"].yes(), j["nothing"]["at"][3].yes()), ("aé🔥\n\"q\" \u{FFFD}", -125., true, false, false));
        let mut seen = Vec::new();
        j.walk(&mut |o| {
            seen.push(o["token"].s());
            !o["token"].yes()
        });
        assert_eq!(seen, ["", "nine", "", "", "first", "second"]);
        assert!(J::parse("{\"a\":1} x").is_none() && J::parse("[1,2").is_none() && J::parse(&"[".repeat(400)).is_none() && J::parse("").is_none());
    }

    #[test]
    fn links_are_told_apart_as_the_page_tells_them() {
        let lists = [
            "https://music.youtube.com/playlist?list=PL123",
            "https://www.youtube.com/playlist?list=PL123&si=x",
            "https://youtube.com/watch?v=abcdefghijk&list=PL1",
            "https://m.youtube.com/playlist?list=PL1",
            "https://youtu.be/abcdefghijk?list=PL1",
            "https://music.youtube.com/browse/VLPL123",
            "https://music.youtube.com/browse/MPREb_abc",
            "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc",
            "https://open.spotify.com/intl-de/album/4aawyAB9vmqN3uQ7FjRGTy",
            "HTTPS://OPEN.SPOTIFY.COM/album/x",
            "https://music.apple.com/us/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb",
            "https://music.apple.com/in/album/some-album/1440833098",
            "https://spotify.link/AbCdEf",
            "https://spotify.app.link/AbCdEf",
        ];
        for l in lists {
            assert!(is_playlist_link(l), "{l}");
        }
        for l in ["https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl", "https://example.com/playlist/x", "music.youtube.com/playlist?list=PL1", "https://music.youtube.com/watch?v=abcdefghijk", "https://spotify.link/", "crystal clear", "https://open.spotify.com/artist/x"] {
            assert!(!is_playlist_link(l), "{l}");
        }
        for l in ["https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl?si=x", "https://open.spotify.com/intl-fr/track/11dFghVXANMlKmJXsNCbNl", "https://music.apple.com/us/song/crystal-clear/1001", "https://music.apple.com/us/album/crystal-clear/9001?i=1001", "https://music.apple.com/gb/album/x/9001?l=en&i=1001"] {
            assert!(is_song_link(l), "{l}");
        }
        for l in ["https://open.spotify.com/playlist/x", "https://music.apple.com/us/album/crystal-clear/9001", "https://music.apple.com/us/album/x/9001?i=", "https://music.apple.com/usa/song/x/1", "https://open.spotify.com/intl-/track/x"] {
            assert!(!is_song_link(l), "{l}");
        }
        assert_eq!(apple_song("https://music.apple.com/us/song/crystal-clear/1001"), Some(("us".into(), "1001".into())));
        assert_eq!(apple_song("https://music.apple.com/gb/album/x/9001?l=en&i=1003"), Some(("gb".into(), "1003".into())));
        assert_eq!(apple_song("https://music.apple.com/us/song/1001?x"), Some(("us".into(), "1001".into())));
        assert_eq!(apple_song("https://music.apple.com/us/album/x/9001"), None);
        let id = "dQw4w9WgXcQ";
        for l in ["https://www.youtube.com/watch?v=dQw4w9WgXcQ", "https://youtu.be/dQw4w9WgXcQ?t=3", "https://music.youtube.com/watch?list=PL1&v=dQw4w9WgXcQ&x=1", "https://youtube.com/shorts/dQw4w9WgXcQ", "https://www.youtube.com/live/dQw4w9WgXcQ#x", "http://www.youtube.com/embed/dQw4w9WgXcQ"] {
            assert_eq!(video_in(l).as_deref(), Some(id), "{l}");
        }
        for l in ["https://www.youtube.com/watch?v=dQw4w9WgXcQQ", "https://www.youtube.com/watch?v=short", "https://www.youtube.com/playlist?list=PL1", "https://vimeo.com/watch?v=dQw4w9WgXcQ", "https://a.b.youtube.com/watch?v=dQw4w9WgXcQ"] {
            assert_eq!(video_in(l), None, "{l}");
        }
        // the link in what was pasted, and what tells one list from another
        assert_eq!(link_in("Listen: https://open.spotify.com/playlist/abc?si=1). And more"), "https://open.spotify.com/playlist/abc?si=1");
        assert_eq!(link_in("  crystal clear!  "), "crystal clear");
        // (the app's own, however it's written, before any other: opened, never searched for)
        for t in ["https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "http://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ.", "https://youtu.be/dQw4w9WgXcQ (with me: volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ)"] {
            assert_eq!(link_in(t), "https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", "{t}");
        }
        assert_eq!(link_in("https://youtu.be/dQw4w9WgXcQ or netherflow://song/1001."), "netherflow://song/1001");
        assert_eq!(link_key("https://www.youtube.com/playlist/?list=PL1&si=x#frag"), "youtube.com/playlist?list=PL1#frag");
        assert_eq!(link_key("https://open.spotify.com/playlist/abc/?si=1"), link_key("https://OPEN.spotify.com/playlist/abc"));
        assert_eq!(link_key("not a link"), "not a link");
        // Apple's cover at 100 px, Spotify's on its own picture host, a name's entities
        assert_eq!(apple_art("https://is1-ssl.mzstatic.com/image/thumb/Music/9001/{w}x{h}bb.{f}"), "https://is1-ssl.mzstatic.com/image/thumb/Music/9001/100x100bb.jpg");
        assert_eq!(apple_art("https://is1-ssl.mzstatic.com/image/thumb/Music/9001/{w}x{h}{c}.jpg"), "https://is1-ssl.mzstatic.com/image/thumb/Music/9001/100x100bb.jpg");
        assert_eq!((apple_art("https://evil.example/x/{w}x{h}bb.jpg"), apple_art("https://a.mzstatic.com/{w}x{h}bb.jpg"), apple_art("")), (String::new(), String::new(), String::new()));
        assert_eq!(scdn("https://image-cdn-ak.spotifycdn.com/image/ab67616d0000b273abc"), "https://i.scdn.co/image/ab67616d0000b273abc");
        assert_eq!(entities("Rock &amp; Roll &#39;n&#x27; &lt;more&gt; &amp;lt; &#zz;"), "Rock & Roll 'n' <more> &lt; &#zz;");
        assert_eq!(pass_in("x=\"eyJhbGciOi-J9.eyJpc3MiOiJ_.sig-part\";"), Some("eyJhbGciOi-J9.eyJpc3MiOiJ_.sig-part"));
    }

    #[test]
    fn a_waiting_songs_id_is_the_pages_own() {
        // (worked out with the page's own hash36 and pendingTrack, run as they are in index.html)
        assert_eq!(pending_id("Crystal Clear", "The Testers", 215), "q:bm59ra");
        assert_eq!(pending_id("नया गीत", "परीक्षक", 275), "q:1wly7iy");
        assert_eq!(pending_id("Fire 🔥 (Remix)", "DJ 𝄞", 0), "q:kdrmq7");
        assert_eq!(pending_id("", "", 0), "q:2my8");
        assert_eq!(pending_id("A much longer name of a song that goes on and on, to wrap the number round many times over", "Somebody & the Others", 3723), "q:1j062oa");
        assert_eq!(hash36("crystal clear|the testers"), "1nkg7d8");
    }

    // ---------- made-up services, answering in the shapes the real ones do: a list of n songs ----------
    fn song(i: usize) -> (String, String, u32) {
        (format!("Song {i}"), format!("Artist {}", i % 7), 180 + (i % 100) as u32)
    }
    // a row of the list: a song (by its number), a file of the listener's own (Spotify), a music video (Apple) or a row
    // with no upload (YouTube), one the service has no more, and one that's no song
    #[derive(Clone, Copy, PartialEq)]
    enum Row {
        Song(usize),
        Own(usize),
        Gone,
        Talk,
    }
    struct Fake {
        rows: Vec<Row>,
        hidden: usize,      // (songs YouTube counts and doesn't show)
        no: Option<String>, // (a page that doesn't come: what its asking holds)
        asked: Mutex<Vec<String>>,
        query: Mutex<String>,
        kept: Kept,
    }
    fn fake_of(rows: Vec<Row>) -> Fake {
        Fake { rows, hidden: 0, no: None, asked: Mutex::new(Vec::new()), query: Mutex::new(String::new()), kept: Mutex::new(Vec::new()) }
    }
    fn fake(n: usize) -> Fake {
        fake_of((0..n).map(Row::Song).collect())
    }
    impl Fake {
        // (first: so many songs of it are enough; 0: all of it)
        fn read(&self, link: &str, first: usize) -> Result<List, String> {
            self.told(link, &mut |l| first == 0 || l.tracks.len() < first)
        }
        fn told(&self, link: &str, tell: &mut dyn FnMut(&List) -> bool) -> Result<List, String> {
            Engine { get: &|u, _| self.get(u), post: &|u, b, _| self.post(u, b), nap: &|_| {}, query: &self.query, kept: &self.kept }.read(link, false, tell)
        }
        fn asked(&self, what: &str) -> usize {
            self.asked.lock().unwrap().iter().filter(|a| a.contains(what)).count()
        }
        fn get(&self, url: &str) -> Result<String, String> {
            self.asked.lock().unwrap().push(format!("GET {url}"));
            if self.no.as_ref().is_some_and(|x| url.contains(x)) {
                return Err("no answer".into());
            }
            let n = self.rows.len();
            let next_data = |entity: Value| format!("<html><body><script id=\"__NEXT_DATA__\" type=\"application/json\">{}</script></body></html>", json!({ "props": { "pageProps": { "state": { "data": { "entity": entity }, "settings": { "session": { "accessToken": "anon-pass" } } } } } }));
            let list: Vec<Value> = (self.rows.iter().take(100))
                .map(|r| match *r {
                    Row::Song(i) | Row::Own(i) => json!({ "title": song(i).0, "subtitle": format!("{},\u{a0}Somebody Else", song(i).1), "duration": song(i).2 * 1000, "entityType": "track" }),
                    Row::Gone => json!({ "title": "", "subtitle": "", "duration": 0, "entityType": "track" }),
                    Row::Talk => json!({ "title": "Daily talk", "subtitle": "A show", "duration": 1800000, "entityType": "episode" }),
                })
                .collect();
            Ok(match url {
                "https://open.spotify.com/embed/playlist/37i9dQZF1DXcBWIGoYBM5M" => next_data(json!({ "type": "playlist", "name": "Road songs", "trackList": list })),
                "https://open.spotify.com/embed/album/4aawyAB9vmqN3uQ7FjRGTy" => next_data(json!({ "type": "album", "name": "The Album", "trackList": list, "visualIdentity": { "image": [{ "maxWidth": 640, "url": "https://image-cdn-ak.spotifycdn.com/image/ab67616d0000b273a1b" }] } })),
                "https://open.spotify.com/embed/track/11dFghVXANMlKmJXsNCbNl" => next_data(json!({ "type": "track", "name": "Crystal Clear", "artists": [{ "name": "The Testers" }], "duration": 215000,
                    "visualIdentity": { "image": [{ "maxWidth": 300, "url": "https://image-cdn-ak.spotifycdn.com/image/small" }, { "maxWidth": 640, "url": "https://image-cdn-ak.spotifycdn.com/image/ab67616d0000b273abc" }] } })),
                "https://open.spotify.com/embed/playlist/private0000000000000000" => "<html><body>Page not found</body></html>".into(),
                "https://spotify.link/AbCdEf" => "<html><a href=\"https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl?si=1\">Open</a></html>".into(),
                "https://open.spotify.com/" => format!("<script src=\"{PLAYER}4f2a_9b.js\"></script>"),
                "https://open.spotifycdn.com/cdn/build/web-player/web-player.4f2a_9b.js" => format!("…(\"queryAlbumTracks\",\"query\",\"{}\")…(\"fetchPlaylistContents\",\"query\",\"{}\")…", "b".repeat(64), "a".repeat(64)),
                "https://music.apple.com/assets/index~8a6f0f4c.js" => "const t=\"eyJhbGciOiJFUzI1NiJ9.eyJpc3MiOiJBTVBXZWJQbGF5In0.sig-na_ture\";".into(),
                u if u.starts_with("https://music.apple.com/us/") => {
                    let album = u.contains("/album/");
                    let items: Vec<Value> = (self.rows.iter().take(300).enumerate())
                        .filter_map(|(k, r)| {
                            let (i, kind) = match *r {
                                Row::Song(i) => (i, "song"),
                                Row::Own(i) => (i, "musicVideo"),
                                _ => return None,
                            };
                            let mut o = json!({ "id": format!("track-lockup - pl.u-road - {}", 5000 + i), "contentDescriptor": { "kind": kind, "identifiers": { "storeAdamID": format!("{}", 5000 + i) } }, "title": song(i).0, "artistName": song(i).1, "duration": song(i).2 * 1000, "trackNumber": k + 1 });
                            if !album {
                                o["artwork"] = json!({ "dictionary": { "url": format!("https://is1-ssl.mzstatic.com/image/thumb/Music/{i}/{{w}}x{{h}}bb.{{f}}") } });
                                o["tertiaryLinks"] = json!([{ "title": format!("Album {}", i % 3) }]);
                            }
                            Some(o)
                        })
                        .collect();
                    let header = json!({ "id": if album { "album-detail-header - 9001" } else { "playlist-detail-header - pl.u-road" }, "title": "not a song", "contentDescriptor": { "kind": "playlist" }, "trackCount": n.min(300), "artwork": { "dictionary": { "url": "https://is1-ssl.mzstatic.com/image/thumb/Music/whole/{w}x{h}bb.{f}" } } });
                    let other = json!({ "id": "video-lockup - 1", "contentDescriptor": { "kind": "musicVideo", "identifiers": { "storeAdamID": "1" } }, "title": "A video beside it" });
                    let mut data = json!({ "data": [{ "data": { "sections": [{ "items": [header] }, { "items": items }, { "items": [other] }] } }] });
                    if n > 300 {
                        data["data"][0]["data"]["nextIntent"] = json!({ "$kind": "PlaylistPaginationIntent", "url": "/v1/catalog/us/playlists/pl.u-road/tracks?l=en-US&offset=300" });
                    }
                    let head = if album { "<title>\u{200e}The Album - Album by The Testers - Apple Music</title>" } else { "<meta name=\"apple:title\" content=\"Road songs &amp; more\"><title>\u{200e}Road songs &amp; more by Somebody - Apple Music</title>" };
                    format!("<html><head>{head}<script type=\"module\" src=\"/assets/index~8a6f0f4c.js\"></script></head><body><script type=\"application/json\" id=\"serialized-server-data\">{data}</script></body></html>")
                }
                u if u.starts_with("https://amp-api.music.apple.com/v1/catalog/us/playlists/pl.u-road/tracks?offset=") => {
                    let at: usize = between(u, "offset=", "&").unwrap().parse().unwrap();
                    if at >= n {
                        return Ok(json!({ "errors": [{ "status": "404" }] }).to_string());
                    }
                    // (never more than 80 at a time, however many are asked for)
                    let to = n.min(at + u.rsplit("limit=").next().unwrap().parse::<usize>().unwrap().min(80));
                    let data: Vec<Value> = (self.rows[at..to].iter())
                        .map(|r| match *r {
                            Row::Song(i) | Row::Own(i) => json!({ "id": format!("{}", 5000 + i), "type": if *r == Row::Song(i) { "songs" } else { "music-videos" }, "attributes": { "name": song(i).0, "artistName": song(i).1, "durationInMillis": song(i).2 * 1000, "albumName": format!("Album {}", i % 3),
                                "artwork": { "url": format!("https://is1-ssl.mzstatic.com/image/thumb/Music/{i}/{{w}}x{{h}}bb.jpg") }, "previews": [{ "url": format!("https://audio-ssl.itunes.apple.com/preview/{i}.m4a") }], "genreNames": ["Music", "Pop"] } }),
                            _ => json!({ "id": "1", "type": "songs" }),
                        })
                        .collect();
                    let mut r = json!({ "data": data });
                    if to < n {
                        r["next"] = json!(format!("/v1/catalog/us/playlists/pl.u-road/tracks?offset={to}"));
                    }
                    r.to_string()
                }
                _ => return Err(format!("the test has no {url}")),
            })
        }
        fn post(&self, url: &str, body: &str) -> Result<String, String> {
            let b: Value = serde_json::from_str(body).unwrap();
            let n = self.rows.len();
            if url == "https://api-partner.spotify.com/pathfinder/v2/query" {
                let (at, limit) = (b["variables"]["offset"].as_u64().unwrap() as usize, b["variables"]["limit"].as_u64().unwrap() as usize);
                let asked = format!("POST spotify {at} {limit}");
                self.asked.lock().unwrap().push(asked.clone());
                let album = b["operationName"] == "queryAlbumTracks";
                assert_eq!((b["variables"]["uri"].as_str(), b["operationName"].as_str()), if album { (Some("spotify:album:4aawyAB9vmqN3uQ7FjRGTy"), Some("queryAlbumTracks")) } else { (Some("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M"), Some("fetchPlaylistContents")) });
                if b["extensions"]["persistedQuery"]["sha256Hash"] != if album { "b" } else { "a" }.repeat(64) || self.no.as_ref() == Some(&format!("old {asked}")) {
                    return Ok(json!({ "errors": [{ "message": "PersistedQueryNotFound" }] }).to_string());
                }
                if self.no.as_ref() == Some(&asked) {
                    return Err("no answer".into());
                }
                // (a page never longer than 700: one asked for 1,000 comes back short, and the rest of it is asked for by hundreds)
                let rows = &self.rows[at.min(n)..n.min(at + limit.min(700))];
                if album {
                    let items: Vec<Value> = rows.iter().map(|r| match *r { Row::Song(i) => json!({ "uid": "x", "track": { "name": song(i).0, "artists": { "items": [{ "profile": { "name": song(i).1 } }] }, "duration": { "totalMilliseconds": song(i).2 * 1000 } } }), _ => json!({}) }).collect();
                    return Ok(json!({ "data": { "albumUnion": { "tracksV2": { "totalCount": n, "items": items } } } }).to_string());
                }
                let items: Vec<Value> = rows
                    .iter()
                    .map(|r| match *r {
                        Row::Song(i) => json!({ "__typename": "Track", "name": song(i).0, "artists": { "items": [{ "profile": { "name": song(i).1 } }] }, "trackDuration": { "totalMilliseconds": song(i).2 * 1000 },
                            "albumOfTrack": { "name": format!("Album {}", i % 3), "coverArt": { "sources": [{ "url": "https://i.scdn.co/image/small", "width": 300 }, { "url": format!("https://i.scdn.co/image/ab67616d0000b273{i:04}"), "width": 640 }] } } }),
                        Row::Own(i) => json!({ "__typename": "LocalTrack", "name": song(i).0, "artistName": song(i).1, "albumName": "My files", "localTrackDuration": { "totalMilliseconds": song(i).2 * 1000 } }),
                        Row::Gone => json!({ "__typename": "Track", "name": "", "playability": { "reason": "COUNTRY_RESTRICTED" } }),
                        Row::Talk => json!({ "__typename": "Episode", "name": "Daily talk" }),
                    })
                    .map(|d| json!({ "itemV2": { "data": d } }))
                    .collect();
                return Ok(json!({ "data": { "playlistV2": { "content": { "totalCount": n, "items": items } } } }).to_string());
            }
            assert_eq!(url, BROWSE);
            let key = b["browseId"].as_str().or(b["continuation"].as_str()).unwrap().to_string();
            self.asked.lock().unwrap().push(format!("POST ytm {key}"));
            if self.no.as_ref() == Some(&key) {
                return Ok(json!({ "error": { "code": 503, "message": "The service is unavailable" } }).to_string());
            }
            if key == "VLPLprivate" {
                return Ok(json!({ "error": { "code": 404, "message": "Requested entity was not found." } }).to_string());
            }
            if key == "MPREb_album1" {
                return Ok(json!({ "contents": { "x": { "playlistId": "PLother" }, "y": [{ "musicPlayButtonRenderer": { "playNavigationEndpoint": { "watchEndpoint": { "playlistId": "OLAK5uy_album1" } } } }] } }).to_string());
            }
            let album = key == "VLOLAK5uy_album1";
            let from: usize = key.strip_prefix("next").map_or(0, |k| k.parse().unwrap());
            let col = |s: String| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": s }] } } });
            let mut items: Vec<Value> = (self.rows[from.min(n)..n.min(from + 100)].iter())
                .map(|r| {
                    let (Row::Song(i) | Row::Own(i)) = *r else { return json!({ "musicResponsiveListItemRenderer": { "flexColumns": [col("Song deleted".into()), col(String::new())] } }) };
                    let mut o = json!({ "flexColumns": [col(song(i).0), col(format!("{} • 1.2M plays", song(i).1)), col(if album { "The Album".into() } else { format!("Album {}", i % 3) })],
                        "fixedColumns": [{ "musicResponsiveListItemFixedColumnRenderer": { "text": { "runs": [{ "text": format!("{}:{:02}", song(i).2 / 60, song(i).2 % 60) }] } } }] });
                    if *r == Row::Song(i) {
                        o["playlistItemData"] = json!({ "videoId": format!("vid{i:08}") });
                    }
                    json!({ "musicResponsiveListItemRenderer": o })
                })
                .collect();
            if from + 100 < n {
                items.push(json!({ "continuationItemRenderer": { "continuationEndpoint": { "continuationCommand": { "token": format!("next{}", from + 100) } } } }));
            }
            Ok(if from > 0 {
                json!({ "onResponseReceivedActions": [{ "appendContinuationItemsAction": { "continuationItems": items } }] })
            } else {
                let head = if album { json!({}) } else { json!({ "musicResponsiveHeaderRenderer": { "title": { "runs": [{ "text": "Road " }, { "text": "songs" }] }, "secondSubtitle": { "runs": [{ "text": "70K views" }, { "text": " • " }, { "text": format!("{} tracks", n + self.hidden) }, { "text": " • " }, { "text": "10 days" }] } } }) };
                json!({ "contents": { "twoColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": { "content": { "sectionListRenderer": { "contents": [head] } } } }], "secondaryContents": { "sectionListRenderer": { "contents": [{ "musicPlaylistShelfRenderer": { "contents": items } }] } } } } })
            }
            .to_string())
        }
    }

    #[test]
    fn a_list_of_uploads_is_read_page_by_page() {
        for link in ["https://music.youtube.com/playlist?list=PLroad&si=abc", "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PLroad", "https://music.youtube.com/browse/VLPLroad"] {
            let f = fake(30);
            let l = f.read(link, 0).unwrap();
            assert_eq!((l.name.as_str(), l.from, l.tracks.len(), l.partial, l.more, l.song), ("Road songs", "YouTube", 30, false, false, false), "{link}");
            assert_eq!(l.tracks[1], Song { title: "Song 1".into(), artist: "Artist 1".into(), album: "Album 1".into(), dur: 181, yt: "vid00000001".into(), ..Default::default() });
            assert_eq!(*f.asked.lock().unwrap(), ["POST ytm VLPLroad"]);
        }
        // a long one: all of it; its first 100; its first 500 — and what a first read asked for isn't asked for twice
        let f = fake(250);
        let l = f.read("https://music.youtube.com/playlist?list=PLroad", 100).unwrap();
        assert_eq!((l.tracks.len(), l.more, f.asked.lock().unwrap().len()), (100, true, 1));
        let l = f.read("https://music.youtube.com/playlist?list=PLroad", 500).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.partial), (250, false, false));
        let l = f.read("https://music.youtube.com/playlist?list=PLroad", 0).unwrap();
        assert_eq!((l.tracks.len(), l.tracks[249].yt.as_str(), l.more), (250, "vid00000249", false));
        assert_eq!(*f.asked.lock().unwrap(), ["POST ytm VLPLroad", "POST ytm next100", "POST ytm next200"]);
        // an album's page: its own list, named by the album its songs share
        let f = fake(12);
        let l = f.read("https://music.youtube.com/browse/MPREb_album1", 0).unwrap();
        assert_eq!((l.name.as_str(), l.tracks.len(), l.tracks[0].album.as_str()), ("The Album", 12, "The Album"));
        assert_eq!(*f.asked.lock().unwrap(), ["POST ytm MPREb_album1", "POST ytm VLOLAK5uy_album1"]);
        assert_eq!(f.read("https://music.youtube.com/watch?v=dQw4w9WgXcQ", 0).unwrap_err(), "not a playlist link");
        assert_eq!(f.read("https://music.youtube.com/playlist?list=PLprivate", 0).unwrap_err(), "YouTube playlist unreadable");
    }

    // every service: the songs in as many as it counts, in its order, one that's in the list twice there twice, one with
    // nothing but its name there too; what it has no more, or what's no song, counted and told
    #[test]
    fn no_song_of_a_list_is_lost() {
        use Row::*;
        let mut rows: Vec<Row> = (0..730).map(Song).collect();
        (rows[3], rows[40], rows[41], rows[90], rows[650]) = (Own(903), Song(7), Song(7), Gone, Song(12));
        rows.extend([Talk, Gone, Own(904)]);
        let want = |yes: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| yes(r)).map(|r| if let Song(i) | Own(i) = r { song(*i).0 } else { String::new() }).collect::<Vec<_>>();
        let songs = want(&|r| matches!(r, Song(_) | Own(_)));
        assert_eq!(songs.len(), 730);
        for link in ["https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M", "https://music.youtube.com/playlist?list=PLroad"] {
            let f = Fake { hidden: 5, ..fake_of(rows.clone()) };
            for first in [100, 500, 0] {
                let l = f.read(link, first).unwrap();
                let got: Vec<&str> = l.tracks.iter().map(|t| t.title.as_str()).collect();
                assert_eq!(got, &songs[..got.len()], "{link} {first}");
                if first == 0 {
                    let (all, gone) = if l.from == "Spotify" { (733, vec!["", "Daily talk (not a song)", ""]) } else { (738, vec![""; 8]) };
                    assert_eq!((l.tracks.len(), l.all, l.partial, l.more), (730, all, false, false), "{link}");
                    assert_eq!((l.gone.as_slice(), l.all), (gone.iter().map(|s| s.to_string()).collect::<Vec<_>>().as_slice(), l.tracks.len() + l.gone.len()), "{link}");
                    let own = l.tracks.iter().filter(|t| t.title == "Song 903").collect::<Vec<_>>();
                    assert_eq!((own.len(), own[0].yt.as_str(), own[0].dur), (1, "", 183), "one with no upload, or a file of the listener's own: by its name");
                }
            }
        }
        // Apple: its page's first 300, the rest by its own address; a music video by its name, with no song's id
        let f = fake_of(rows.iter().copied().filter(|r| *r != Talk).collect());
        for first in [100, 500, 0] {
            let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", first).unwrap();
            let got: Vec<&str> = l.tracks.iter().map(|t| t.title.as_str()).collect();
            assert_eq!(got, &songs[..got.len()], "{first}");
            assert_eq!(l.tracks[3].apple, "", "a music video");
            if first == 0 {
                assert_eq!((l.tracks.len(), l.gone.len(), l.all, l.partial, l.more), (730, 2, 732, false, false), "one gone from its page, one from its address");
            }
        }
        assert_eq!((count("3,606 tracks"), count("1 song"), count("")), (3606, 1, 0));
    }

    // a page of the list that doesn't come: what did is kept, and it says it isn't whole
    #[test]
    fn a_list_cut_short_says_so() {
        for (link, no) in [("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M", "POST spotify 800 300"), ("https://music.youtube.com/playlist?list=PLroad", "next600"), ("https://music.apple.com/us/playlist/road-songs/pl.u-road", "offset=600&")] {
            let l = Fake { no: Some(no.into()), ..fake(1350) }.read(link, 0).unwrap();
            assert!(l.partial && l.gone.is_empty() && l.tracks.len() >= 500 && l.tracks.len() < 1350, "{link}: {} songs, partial {}", l.tracks.len(), l.partial);
        }
        // (Spotify's player changed half-way: what came before is kept, and its id read again for the rest)
        let f = Fake { no: Some("old POST spotify 800 300".into()), ..fake(1350) };
        let l = f.read("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M", 0).unwrap();
        assert_eq!((l.tracks.len(), l.partial, l.all, f.query.lock().unwrap().as_str()), (800, true, 1350, "?"));
    }

    #[test]
    fn a_spotify_list_album_and_song_are_read() {
        let f = fake(30);
        let l = f.read("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc", 0).unwrap();
        assert_eq!((l.name.as_str(), l.from, l.tracks.len(), l.partial, l.more, l.all), ("Road songs", "Spotify", 30, false, false, 30));
        assert_eq!(l.tracks[2], Song { title: "Song 2".into(), artist: "Artist 2".into(), dur: 182, ..Default::default() });
        assert_eq!(*f.asked.lock().unwrap(), ["GET https://open.spotify.com/embed/playlist/37i9dQZF1DXcBWIGoYBM5M"], "a short one: its own page, nothing else");
        let l = f.read("https://open.spotify.com/intl-de/album/4aawyAB9vmqN3uQ7FjRGTy", 100).unwrap();
        assert_eq!((l.name.as_str(), l.tracks.len(), l.tracks[0].album.as_str(), l.more, l.all), ("The Album", 30, "The Album", false, 30));
        assert_eq!(l.tracks[29].art, "https://i.scdn.co/image/ab67616d0000b273a1b", "an album's songs: its cover");
        // (an album of more than its page's 100: the rest by its web player's question)
        let l = fake(130).read("https://open.spotify.com/album/4aawyAB9vmqN3uQ7FjRGTy", 0).unwrap();
        assert_eq!((l.tracks.len(), l.all, l.partial, l.tracks[129].title.as_str(), l.tracks[129].album.as_str(), l.tracks[129].dur), (130, 130, false, "Song 129", "The Album", 209));
        // a song's link, and the app's short one
        for link in ["https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl?si=x", "https://spotify.link/AbCdEf"] {
            let l = f.read(link, 1).unwrap();
            assert_eq!((l.song, l.name.as_str(), l.from), (true, "Crystal Clear", "Spotify"), "{link}");
            assert_eq!(l.tracks, [Song { title: "Crystal Clear".into(), artist: "The Testers".into(), dur: 215, art: "https://i.scdn.co/image/ab67616d0000b273abc".into(), ..Default::default() }]);
        }
        assert_eq!(f.read("https://open.spotify.com/playlist/private0000000000000000", 0).unwrap_err(), "Spotify page changed");
        assert_eq!(f.read("https://open.spotify.com/artist/abc", 0).unwrap_err(), "not a playlist link");
        assert_eq!(f.read("https://example.com/playlist/abc", 0).unwrap_err(), "not a YouTube, Spotify or Apple Music link");
    }

    #[test]
    fn a_long_spotify_list_is_read_past_its_first_hundred() {
        let link = "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M";
        let f = fake(1350);
        *f.query.lock().unwrap() = "0".repeat(64); // (kept from an older player: Spotify says so, and it's read again)
        let l = f.read(link, 100).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.partial, f.asked("POST")), (100, true, false, 0), "its first 100: its own page only");
        let l = f.read(link, 500).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.partial), (500, true, false));
        assert_eq!(l.tracks[499], Song { title: "Song 499".into(), artist: "Artist 2".into(), album: "Album 1".into(), dur: 279, art: "https://i.scdn.co/image/ab67616d0000b2730499".into(), ..Default::default() });
        assert_eq!(*f.query.lock().unwrap(), "a".repeat(64));
        let l = f.read(link, 0).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.partial), (1350, false, false));
        assert!(l.tracks.iter().enumerate().all(|(i, t)| t.title == format!("Song {i}")), "in the list's own order");
        // (its page, the player's page and script once each; the first 500, in halves, twice — the first time with the old
        // id; then the 850 left, four at once)
        assert_eq!((f.asked("GET https://open.spotify.com/embed/"), f.asked("GET https://open.spotify.com/ ") + f.asked("web-player"), f.asked("POST spotify 0 250"), f.asked("POST spotify 250 250")), (1, 1, 2, 2));
        assert_eq!(([500, 800, 1100].map(|at| f.asked(&format!("POST spotify {at} 300"))), f.asked("POST")), ([1; 3], 7));
        // (a half that doesn't come: asked for again, with the rest)
        let f = Fake { no: Some("POST spotify 250 250".into()), ..fake(1350) };
        let l = f.read(link, 0).unwrap();
        assert!(!l.partial && l.tracks.len() == 1350 && l.tracks.iter().enumerate().all(|(i, t)| t.title == format!("Song {i}")));
        // (a list that ends before that half, and no answer there: asked once, nothing waits for another try)
        let f = Fake { no: Some("POST spotify 250 250".into()), query: Mutex::new("a".repeat(64)), ..fake(130) };
        assert_eq!((f.read(link, 0).map(|l| (l.tracks.len(), l.partial)), f.asked("POST spotify 250 250")), (Ok((130, false)), 1));
        // (a longer one's pages, longer than it sends at a time: the rest of each by hundreds, in its place)
        let f = fake(3500);
        let l = f.read(link, 0).unwrap();
        assert!(!l.partial && l.tracks.len() == 3500 && l.tracks.iter().enumerate().all(|(i, t)| t.title == format!("Song {i}")));
        assert_eq!((f.asked("POST spotify 500 800"), f.asked("POST spotify 1200 100"), f.asked("POST spotify 2900 800")), (1, 1, 1));
        // (the id known today: neither the player's page nor its script is read. One doubted: they are)
        let f = fake(130);
        for (kept, read) in [("a".repeat(64), 0), (String::new(), 1), ("?".into(), 2)] {
            *f.query.lock().unwrap() = kept;
            assert_eq!(f.read(link, 0).unwrap().tracks.len(), 130);
            assert_eq!(f.asked("web-player"), read);
        }
        assert!(is_query(KNOWN));
    }

    // a long list is told as it comes in — its own page's songs, 500 of them, then each time twice as many —, always the
    // beginning of it, in its order, whatever page is late; and told that's enough, no more is asked for
    #[test]
    fn a_long_list_is_told_as_it_comes() {
        for (link, want) in [("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M", [100, 500, 1200, 2600]), ("https://music.youtube.com/playlist?list=PLroad", [100, 500, 1000, 2000]), ("https://music.apple.com/us/playlist/road-songs/pl.u-road", [300, 600, 1200, 2400])] {
            let (f, mut told) = (fake(3000), Vec::new());
            let l = f.told(link, &mut |l| {
                assert!(l.more && l.tracks.iter().enumerate().all(|(i, t)| t.title == format!("Song {i}")), "{link}");
                told.push(l.tracks.len());
                true
            });
            let l = l.unwrap();
            assert_eq!((told.as_slice(), l.tracks.len(), l.more, l.partial), (&want[..], 3000, false, false), "{link}");
            let (f, mut told) = (fake(3000), 0);
            let l = f.told(link, &mut |_| {
                told += 1;
                false
            });
            assert_eq!((told, l.unwrap().tracks.len(), f.asked.lock().unwrap().len()), (1, want[0], 1), "{link}");
        }
        // (the first page the last to come: nothing before it is taken)
        let (e, mut got) = (fake(0), Vec::new());
        let e = Engine { get: &|_, _| Err(String::new()), post: &|_, _, _| Err(String::new()), nap: &|_| {}, query: &e.query, kept: &e.kept };
        let page = |at: usize| {
            std::thread::sleep(Duration::from_millis(if at == 0 { 60 } else { 5 }));
            (at != 3).then_some(at)
        };
        e.pages(&[0, 1, 2, 3, 4, 5, 6, 7], Pace { pool: 4, gap: 0 }, &page, &mut |p| {
            got.push(p);
            p != Some(6)
        });
        assert_eq!(got, [Some(0), Some(1), Some(2), None, Some(4), Some(5), Some(6)]);
    }

    #[test]
    fn an_apple_list_and_album_are_read() {
        let f = fake(30);
        let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 0).unwrap();
        assert_eq!((l.name.as_str(), l.from, l.tracks.len(), l.partial, l.more), ("Road songs & more", "Apple Music", 30, false, false));
        assert_eq!(l.tracks[4], Song { title: "Song 4".into(), artist: "Artist 4".into(), album: "Album 1".into(), dur: 184, apple: "5004".into(), art: "https://is1-ssl.mzstatic.com/image/thumb/Music/4/100x100bb.jpg".into(), no: 5, ..Default::default() });
        assert_eq!(f.asked.lock().unwrap().len(), 1, "a short one: its own page, nothing else");
        let l = f.read("https://music.apple.com/us/album/the-album/9001", 0).unwrap();
        assert_eq!((l.name.as_str(), l.tracks.len(), l.tracks[7].album.as_str(), l.tracks[7].art.as_str()), ("The Album", 30, "The Album", "https://is1-ssl.mzstatic.com/image/thumb/Music/whole/100x100bb.jpg"));
        // up to its page's 300: its page alone, that's all there are
        // (and so are a round number of them: a longer list's page says where the rest begins)
        for n in [230, 200, 100] {
            let f = fake(n);
            let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 0).unwrap();
            assert_eq!((l.tracks.len(), l.more, l.all, f.asked.lock().unwrap().len()), (n, false, n, 1));
        }
        // a long one: its web player's own address, as many at a time as it sends
        let f = fake(430);
        let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 100).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.all, f.asked.lock().unwrap().len()), (300, true, 0, 1));
        let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 500).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.partial), (430, false, false));
        let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 0).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.partial, l.all), (430, false, false, 430));
        assert_eq!(l.tracks[429], Song { title: "Song 429".into(), artist: "Artist 2".into(), album: "Album 0".into(), dur: 209, apple: "5429".into(), art: "https://is1-ssl.mzstatic.com/image/thumb/Music/429/100x100bb.jpg".into(), preview: "https://audio-ssl.itunes.apple.com/preview/429.m4a".into(), genre: "Pop".into(), ..Default::default() });
        assert_eq!((f.asked("GET https://music.apple.com/us/"), f.asked("index~8a6f0f4c.js"), f.asked("offset=300&"), f.asked("offset=380&")), (1, 1, 1, 1), "nothing asked for twice within a minute");
        // (one of exactly 300, whose page doesn't say: whether there's more, its own address says)
        let l = fake(300).read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 0).unwrap();
        assert_eq!((l.tracks.len(), l.partial, l.all), (300, false, 300));
    }

    // A page of a MB of "eyJ" — a pass's start, never ended — is looked through at once (each was read to its end:
    // hours); an answer of more than 8 MB isn't kept for the minute (24 of them filled the memory): asked for again
    #[test]
    fn crafted_answers_are_read_at_once_and_not_kept() {
        let t = Instant::now();
        assert_eq!(pass_in(&"eyJ".repeat(1 << 20)), None);
        assert_eq!(pass_in(&format!("{}x eyJa.b.c", "eyJ".repeat(1 << 20))), Some("eyJa.b.c"));
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
        let (query, kept, asked) = (Mutex::new(String::new()), Kept::default(), AtomicUsize::new(0));
        let e = Engine { get: &|_, _| Ok(String::new()), post: &|_, _, _| Ok(String::new()), nap: &|_| {}, query: &query, kept: &kept };
        for size in [9 << 20, 9 << 20, 10, 10] {
            let got = e.once(&format!("{}", size > 10), || {
                asked.fetch_add(1, Relaxed);
                Ok("x".repeat(size))
            });
            assert_eq!(got.map(|x| x.len()), Ok(size));
        }
        assert_eq!(asked.into_inner(), 3, "the huge one asked for twice, the small one once");
    }
}

#[cfg(test)]
#[path = "timing.rs"]
mod timing; // (measuring the reader on real links: ignored)
