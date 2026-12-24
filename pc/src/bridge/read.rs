// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A playlist read from its link (the page's bridgethemusic.js, 0.6.0, kept as it is there). From a public playlist's,
// album's or song's link that its user pastes, the list's name and songs as the service's own public page and web
// player show them to anyone: nothing signed in, no account of the user's, no cookies, nothing kept but the last
// minute's answers. The passes it asks with are the anonymous ones each service's own public page hands every visitor.
//   YouTube / YouTube Music   a playlist's link (list=…, /browse/VL…), an album's (/browse/MPREb_…)
//   Spotify                   a playlist's, an album's, a song's (open.spotify.com/…, with or without /intl-xx/), the
//                             app's short link (spotify.link/…): its embed page's first 100, the rest by its web player's
//                             own question
//   Apple Music               a playlist's, an album's (music.apple.com/…): its page's first 100, the rest by its web
//                             player's own catalogue address
// ponytail: each service's public page or its web app's own API, read as they are now; if one reshapes, its branch
// below is the one spot to fix.
use crate::net::{self, UA};
use serde_json::json;
use std::collections::HashSet;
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
    let stop = |c: char| c.is_whitespace() || "<>\"'".contains(c);
    let found = s.match_indices("http").find_map(|(i, _)| {
        let r = &s[i + 4..];
        let r = r.strip_prefix("s://").or(r.strip_prefix("://"))?;
        let n = run(r, |c| !stop(c));
        (n > 0).then(|| &s[i..s.len() - r.len() + n])
    });
    found.unwrap_or(s.trim()).trim_end_matches([')', '.', ',', '!', '?', ']']).to_string()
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

/// A list read. partial: some of a long one couldn't be read just now (what came is kept; read again later). more
/// (a first read's): there is more of it than was asked for. song: a song's link — that song alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub name: String,
    pub from: &'static str,
    pub tracks: Vec<Song>,
    pub partial: bool,
    pub more: bool,
    pub song: bool,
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
    /// The id of the question Spotify's web player lists a playlist with: read from its script (4 MB) once, and kept.
    pub query: &'a Mutex<String>,
    /// The last minute's answers: a list's first 500, then all of it — nothing asked for twice.
    pub kept: &'a Kept,
}

// a long list's pages: four asked at once (gentle: two, each 0.6 s after the last); first: about that many songs only
#[derive(Clone, Copy)]
struct Pace {
    pool: usize,
    gap: u64,
    first: usize,
}
const HEAD: usize = 500; // (a first read: a list's first songs, there at once)
const BROWSE: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";
const PLAYER: &str = "https://open.spotifycdn.com/cdn/build/web-player/web-player.";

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
    /// A playlist (or album, or song) from its link. first: 0 — all of it; 100 or fewer — its own page only, at once;
    /// more (to 500) — its first 500. gentle: more slowly, for a read nobody is waiting for.
    pub fn read(&self, link: &str, first: usize, gentle: bool) -> Result<List, String> {
        let pace = if gentle { Pace { pool: 2, gap: 600, first: first.min(HEAD) } } else { Pace { pool: 4, gap: 0, first: first.min(HEAD) } };
        self.read_at(link.trim(), pace)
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
        (0..3u64).find_map(|tries| {
            if tries > 0 {
                (self.nap)(2000 * tries);
            }
            f()
        })
    }
    // a long list's pages, a few asked at once, kept in their order: page(at) → its answer, or None (after its own tries)
    fn pages<T: Send>(&self, offsets: &[usize], pace: Pace, page: &(dyn Fn(usize) -> Option<T> + Sync)) -> Vec<Option<T>> {
        let got: Mutex<Vec<Option<T>>> = Mutex::new(offsets.iter().map(|_| None).collect());
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..pace.pool.min(offsets.len()) {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Relaxed);
                    if i >= offsets.len() {
                        break;
                    }
                    (self.nap)(pace.gap);
                    let v = page(offsets[i]);
                    got.lock().unwrap()[i] = v;
                });
            }
        });
        got.into_inner().unwrap()
    }
    // YouTube Music's own question (a list's page, an album's, the next page): its answer, read; key: kept for a minute
    fn browse(&self, key: Option<&str>, body: serde_json::Value) -> Option<J> {
        let ask = || {
            let t = (self.post)(BROWSE, &body.to_string(), &[("Content-Type", "application/json"), ("User-Agent", UA), ("Origin", "https://music.youtube.com"), ("Referer", "https://music.youtube.com/")])?;
            J::parse(&t).map(|_| t).ok_or_else(|| "not an answer".to_string())
        };
        self.retry(|| (match key { Some(k) => self.once(k, &ask), None => ask() }).ok().and_then(|t| J::parse(&t)))
    }

    // the id of the question Spotify's web player lists a playlist with: kept; fresh — Spotify said it's out of date
    fn spotify_query(&self, fresh: bool) -> Result<String, String> {
        let q = self.query.lock().unwrap().clone();
        if !fresh && !q.is_empty() {
            return Ok(q);
        }
        self.query.lock().unwrap().clear();
        let page = (self.get)("https://open.spotify.com/", &[("User-Agent", UA)])?;
        const ASKS: &str = "\"fetchPlaylistContents\",\"query\",\"";
        for (i, _) in page.match_indices(PLAYER) {
            let x = &page[i + PLAYER.len()..];
            let n = run(x, wordy);
            if n == 0 || !x[n..].starts_with(".js") {
                continue;
            }
            let js = (self.get)(&format!("{PLAYER}{}.js", &x[..n]), &[("User-Agent", UA)])?;
            let found = js.match_indices(ASKS).find_map(|(k, _)| js[k + ASKS.len()..].get(..65).filter(|h| h.is_char_boundary(64) && is_query(&h[..64]) && h.ends_with('"')).map(|h| h[..64].to_string()));
            if let Some(q) = found {
                *self.query.lock().unwrap() = q.clone();
                return Ok(q);
            }
        }
        Err("Spotify web player changed".into())
    }

    // a Spotify playlist past its embed's 100, by its web player's own question: (its songs, partial, more)
    fn spotify_contents(&self, id: &str, pass: &str, pace: Pace) -> Result<(Vec<Song>, bool, bool), String> {
        let mut query = self.spotify_query(false)?;
        let auth = format!("Bearer {pass}");
        let ask = |q: &str, at: usize, n: usize| {
            let body = json!({ "variables": { "uri": format!("spotify:playlist:{id}"), "offset": at, "limit": n }, "operationName": "fetchPlaylistContents", "extensions": { "persistedQuery": { "version": 1, "sha256Hash": q } } });
            (self.post)("https://api-partner.spotify.com/pathfinder/v2/query", &body.to_string(), &[("Authorization", &auth), ("Content-Type", "application/json;charset=UTF-8"), ("User-Agent", UA)])
        };
        // a page of it: its songs and how many the list has — or Err: Spotify says the question's id is out of date
        let page = |q: &str, at: usize, n: usize| -> Option<Result<(Vec<J>, usize), ()>> {
            self.retry(|| {
                let t = (if at == 0 && n == HEAD { self.once(&format!("spotify:{id}:{q}"), || ask(q, at, n)) } else { ask(q, at, n) }).ok()?;
                let head: String = t.chars().take(200).collect::<String>().to_lowercase();
                if head.contains("invalid query hash") || head.contains("persistedquerynotfound") {
                    return Some(Err(()));
                }
                let c = J::parse(&t)?.pluck(&["data", "playlistV2", "content"]);
                let total = c["totalCount"].n().clamp(0., 20000.) as usize;
                match c.pluck(&["items"]) {
                    J::Arr(items) => Some(Ok((items, total))),
                    _ => None,
                }
            })
        };
        // the first page (500: all a first read gives) says how long it is; the rest then a thousand at a time, four at
        // once (a page that won't come: the others kept, partial; one shorter than asked, before the end: the rest of it
        // a hundred at a time)
        let mut first = page(&query, 0, HEAD);
        if matches!(first, Some(Err(()))) {
            query = self.spotify_query(true)?; // (Spotify's player changed since: its id read again)
            first = page(&query, 0, HEAD);
        }
        let Some(Ok((first, total))) = first else { return Err("Spotify playlist unreadable".into()) };
        let songs = |items: &[J], out: &mut Vec<Song>| {
            for t in items.iter().map(|it| &it["itemV2"]["data"]).filter(|t| t["__typename"].s() == "Track" && t["name"].yes()) {
                let art = t["albumOfTrack"]["coverArt"]["sources"].list().iter().find(|x| x["width"].n() == 640.).map_or("", |x| x["url"].s());
                out.push(Song { title: t["name"].text(), artist: t["artists"]["items"][0]["profile"]["name"].s().into(), album: t["albumOfTrack"]["name"].s().into(), dur: whole(t["trackDuration"]["totalMilliseconds"].n()), art: art.into(), ..Default::default() });
            }
        };
        let mut out = Vec::new();
        songs(&first, &mut out);
        if pace.first > 0 {
            return Ok((out, false, first.len() < total));
        }
        let offsets: Vec<usize> = (first.len()..total).step_by(1000).collect();
        let rest = self.pages(&offsets, pace, &|at| page(&query, at, 1000));
        if rest.iter().any(|r| matches!(r, Some(Err(())))) {
            return Err("Spotify playlist unreadable".into());
        }
        let mut part = rest.iter().any(Option::is_none);
        for (k, c) in rest.into_iter().enumerate() {
            let Some(Ok((mut items, _))) = c else { continue };
            let want = 1000usize.min(total - offsets[k]);
            if items.len() < want {
                let more: Vec<usize> = (0..(want - items.len()).div_ceil(100)).map(|i| offsets[k] + items.len() + i * 100).collect();
                for x in self.pages(&more, pace, &|at| page(&query, at, 100)) {
                    match x {
                        Some(Ok((mut x, _))) => items.append(&mut x),
                        _ => part = true,
                    }
                }
            }
            songs(&items, &mut out);
        }
        Ok((out, part, false))
    }

    fn read_at(&self, link: &str, pace: Pace) -> Result<List, String> {
        let u = url(link).ok_or("not a playlist link")?;
        let host = u.host.as_str();
        let under = |site: &str| host == site || host.ends_with(&format!(".{site}"));
        let first = pace.first > 0;

        // ---------- the Spotify app's short link: its page names the playlist, or the song ----------
        if host == "spotify.link" || host == "spotify.app.link" {
            let page = (self.get)(link, &[("User-Agent", UA)])?;
            let named = page.match_indices("open.spotify.com/").find_map(|(i, _)| {
                let x = &page[i + 17..];
                let kind = ["playlist", "album", "track"].into_iter().find(|k| x.strip_prefix(k).is_some_and(|y| y.starts_with('/')))?;
                let id = &x[kind.len() + 1..];
                (run(id, |c| c.is_ascii_alphanumeric()) >= 22).then(|| format!("https://open.spotify.com/{kind}/{}", &id[..22]))
            });
            return self.read_at(&named.ok_or("not a playlist link")?, pace);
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
            let mut json = self.browse(Some(&format!("ytm:VL{id}")), json!({ "context": web_music(), "browseId": format!("VL{id}") })).ok_or("YouTube didn't answer: try again in a moment")?;
            let head = ["musicResponsiveHeaderRenderer", "musicDetailHeaderRenderer", "musicEditablePlaylistDetailHeaderRenderer"].iter().map(|k| json.find(k)).find(|h| h.yes()).unwrap_or(&NONE);
            let name = Some(runs(head.find("title"))).filter(|n| !n.is_empty());
            let (mut tracks, mut seen, mut partial, mut more) = (Vec::new(), HashSet::new(), false, false);
            // (every page of it: 200 at most, ~20,000 songs; a first read: up to five, ~500)
            for page in 0..200 {
                json.walk(&mut |o| {
                    let r = &o["musicResponsiveListItemRenderer"];
                    let vid = r["playlistItemData"]["videoId"].s();
                    if vid.is_empty() {
                        return true;
                    }
                    let col = |i: usize| runs(&r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]);
                    if seen.insert(vid.to_string()) {
                        let len = runs(&r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]);
                        tracks.push(Song { title: col(0), artist: col(1).split(" • ").next().unwrap_or("").to_string(), album: col(2), dur: secs(&len), yt: vid.into(), ..Default::default() });
                    }
                    false
                });
                let token = Some(json.find("continuationCommand")["token"].s()).filter(|t| !t.is_empty()).unwrap_or(json.find("nextContinuationData")["continuation"].s()).to_string();
                if first && (tracks.len() >= pace.first || page == 4) {
                    more = !token.is_empty();
                    break;
                }
                if token.is_empty() {
                    break;
                }
                (self.nap)(pace.gap);
                let key = format!("ytm:{token}");
                match self.browse(Some(&key).filter(|_| page < 4).map(String::as_str), json!({ "context": web_music(), "continuation": token })) {
                    Some(j) => json = j,
                    None => {
                        partial = true;
                        break;
                    }
                }
            }
            // (an album's list has no title of its own: the album its songs all share)
            let one = tracks.first().map(|t: &Song| t.album.clone()).filter(|a| !a.is_empty() && tracks.iter().all(|t| t.album == *a));
            return Ok(List { name: name.or(one).unwrap_or("YouTube playlist".into()), from: "YouTube", tracks, partial, more, song: false });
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
                return Ok(List { name: e["name"].text(), from: "Spotify", tracks: vec![song], partial: false, more: false, song: true });
            }
            if !e["trackList"].yes() {
                return Err("Spotify page changed".into());
            }
            let album = if kind == "album" { e["name"].s() } else { "" };
            let mut tracks: Vec<Song> = e["trackList"].list().iter().map(|t| Song { title: t["title"].text(), artist: t["subtitle"].s().split(',').next().unwrap_or("").trim().into(), album: album.into(), dur: whole(t["duration"].n()), ..Default::default() }).collect();
            let name = Some(e["name"].text()).filter(|n| !n.is_empty()).unwrap_or("Spotify playlist".into());
            let pass = st["settings"]["session"]["accessToken"].s();
            let long = kind == "playlist" && tracks.len() >= 100 && !pass.is_empty();
            let (mut partial, mut more) = (false, false);
            if first && pace.first <= 100 {
                return Ok(List { name, from: "Spotify", tracks, partial, more: long, song: false });
            }
            if long {
                // (past the embed's 100: the whole list — a first read: its first 500 — or the 100 if that fails)
                match self.spotify_contents(id, pass, pace) {
                    Ok((all, part, rest)) => {
                        if all.len() > tracks.len() {
                            (tracks, partial) = (all, part);
                        }
                        more = rest;
                    }
                    // (Spotify not answering just now: the 100, and the importer says to try again later)
                    Err(_) => {
                        self.query.lock().unwrap().clear();
                        (partial, more) = (!first, first);
                    }
                }
            }
            return Ok(List { name, from: "Spotify", tracks, partial, more, song: false });
        }

        // ---------- Apple Music ----------
        if under("apple.com") {
            let html = self.page_of(link)?;
            let j = between(&html, "<script type=\"application/json\" id=\"serialized-server-data\">", "</script>").and_then(J::parse).filter(J::yes).ok_or("Apple Music page changed")?;
            let (mut tracks, mut seen) = (Vec::new(), HashSet::new());
            j.walk(&mut |o| {
                let d = &o["contentDescriptor"];
                let id = if d["kind"].s() == "song" { d["identifiers"]["storeAdamID"].text() } else { String::new() };
                if id.is_empty() || !matches!(o["title"], J::Str(_)) {
                    return true;
                }
                if seen.insert(id.clone()) {
                    let artist = Some(o["artistName"].s()).filter(|a| !a.is_empty()).unwrap_or(o["subtitleLinks"][0]["title"].s());
                    tracks.push(Song { title: o["title"].s().into(), artist: artist.into(), dur: whole(o["duration"].n()), apple: id, album: o["tertiaryLinks"][0]["title"].s().into(), art: apple_art(o["artwork"]["dictionary"]["url"].s()), no: o["trackNumber"].n() as u32, ..Default::default() });
                }
                false
            });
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
            // (a playlist's link: its store's country and the list's own id)
            let seg: Vec<&str> = u.path.split('/').collect();
            let own = |s: &&str| s.strip_prefix("pl.").map(|x| run(x, |c| idc(c) || c == '.')).filter(|n| *n > 0).map(|n| s[..3 + n].to_string());
            let cc = seg.get(1).filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_lowercase()) && seg.get(2) == Some(&"playlist"));
            let pl = cc.and_then(|cc| seg.get(4).filter(|_| !seg[3].is_empty()).and_then(own).or_else(|| seg.get(3).and_then(own)).map(|id| (cc.to_string(), id)));
            if u.path.contains("/album/") {
                tracks.iter_mut().filter(|t| t.album.is_empty()).for_each(|t| t.album = name.clone()); // (an album's songs: its name)
            }
            let long = pl.is_some() && tracks.len() >= 100;
            if first && pace.first <= 100 {
                return Ok(List { name, from: "Apple Music", tracks, partial: false, more: long, song: false });
            }
            let (mut partial, mut more) = (false, false);
            if let Some((cc, pl)) = pl.filter(|_| long) {
                // (past the page's 100: Apple Music's web API, with its web player's own pass — in its script)
                let js = html.match_indices("/assets/index").find_map(|(i, _)| {
                    let x = &html[i..];
                    let x = &x[..run(x, |c| c != '"' && c != '\'')];
                    x.rfind(".js").filter(|k| *k >= 13).map(|k| &x[..k + 3])
                });
                let pass = js.and_then(|js| self.page_of(&format!("https://music.apple.com{js}")).ok()).and_then(|t| pass_in(&t).map(|p| format!("Bearer {p}")));
                partial = pass.is_none(); // (its script reshaped: the page's 100, and the importer says so)
                let end = if first { pace.first } else { 20000 };
                let mut done = false;
                if let Some(auth) = pass {
                    let ask = |at: usize| (self.get)(&format!("https://amp-api.music.apple.com/v1/catalog/{cc}/playlists/{pl}/tracks?offset={at}&limit=100"), &[("Authorization", &auth), ("Origin", "https://music.apple.com"), ("User-Agent", UA)]);
                    let page = |at: usize| -> Option<J> {
                        self.retry(|| {
                            let r = J::parse(&(if at < HEAD { self.once(&format!("apple:{pl}:{at}"), || ask(at)) } else { ask(at) }).ok()?)?;
                            if r["errors"].list().iter().any(|e| e["status"].s() == "404") {
                                return Some(J::Obj(vec![("data".into(), J::Arr(Vec::new()))])); // (404: past its end, no more)
                            }
                            r["data"].yes().then_some(r)
                        })
                    };
                    // (its length isn't said: four pages at a time, till one comes back short — a few asked past the end at most)
                    'apple: for at in (100..end).step_by(100 * pace.pool) {
                        let offsets: Vec<usize> = (0..pace.pool).map(|i| at + i * 100).filter(|o| *o < end).collect();
                        for r in self.pages(&offsets, pace, &page) {
                            let Some(r) = r else {
                                partial = true;
                                break 'apple;
                            };
                            for t in r["data"].list() {
                                let (a, id) = (&t["attributes"], t["id"].text());
                                if a["name"].yes() && seen.insert(id.clone()) {
                                    let genres = a["genreNames"].list();
                                    let genre = genres.iter().map(J::s).find(|g| *g != "Music").or(genres.first().map(J::s)).unwrap_or("");
                                    tracks.push(Song { title: a["name"].text(), artist: a["artistName"].s().into(), dur: whole(a["durationInMillis"].n()), apple: id, album: a["albumName"].s().into(), art: apple_art(a["artwork"]["url"].s()), preview: a["previews"][0]["url"].s().into(), genre: genre.into(), no: a["trackNumber"].n() as u32, disc: a["discNumber"].n() as u32, ..Default::default() });
                                }
                            }
                            if !r["next"].yes() {
                                done = true;
                                break 'apple;
                            }
                        }
                    }
                }
                more = first && !done; // (a first read: there's more past its 500 — or a page of them that didn't come: all of it read after)
            }
            return Ok(List { name, from: "Apple Music", tracks, partial: !first && partial, more, song: false });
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

/// Spotify's query id as it's known now (kept between runs by the app: its 4 MB player isn't read again), and what was
/// kept given back as the app starts.
pub fn query_kept() -> String {
    QUERY.lock().unwrap().clone()
}
pub fn set_query(q: &str) {
    if is_query(q) {
        *QUERY.lock().unwrap() = q.to_string();
    }
}

/// A list read by the app's own requests (net.rs: no cookies, nothing signed in) — YouTube's at the listener's pace
/// kept there; the others given a minute each: a megabyte's page on a slow line was cut off before, and its list said
/// to be private.
pub fn read(link: &str, first: usize, gentle: bool) -> Result<List, String> {
    fn ask(url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<String, String> {
        (if url.starts_with("https://music.youtube.com/") { net::text(url, headers, body) } else { net::long(url, headers, body) }).map_err(|e| format!("network: {e}"))
    }
    let nap = |ms: u64| std::thread::sleep(Duration::from_millis(ms));
    Engine { get: &|u, h| ask(u, h, None), post: &|u, b, h| ask(u, h, Some(b)), nap: &nap, query: &QUERY, kept: &KEPT }.read(link, first, gentle)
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
    struct Fake {
        n: usize,
        asked: Mutex<Vec<String>>,
        query: Mutex<String>,
        kept: Kept,
    }
    fn fake(n: usize) -> Fake {
        Fake { n, asked: Mutex::new(Vec::new()), query: Mutex::new(String::new()), kept: Mutex::new(Vec::new()) }
    }
    impl Fake {
        fn read(&self, link: &str, first: usize) -> Result<List, String> {
            Engine { get: &|u, _| self.get(u), post: &|u, b, _| self.post(u, b), nap: &|_| {}, query: &self.query, kept: &self.kept }.read(link, first, false)
        }
        fn asked(&self, what: &str) -> usize {
            self.asked.lock().unwrap().iter().filter(|a| a.contains(what)).count()
        }
        fn get(&self, url: &str) -> Result<String, String> {
            self.asked.lock().unwrap().push(format!("GET {url}"));
            let n = self.n;
            let next_data = |entity: Value| format!("<html><body><script id=\"__NEXT_DATA__\" type=\"application/json\">{}</script></body></html>", json!({ "props": { "pageProps": { "state": { "data": { "entity": entity }, "settings": { "session": { "accessToken": "anon-pass" } } } } } }));
            let list: Vec<Value> = (0..n.min(100)).map(|i| json!({ "title": song(i).0, "subtitle": format!("{}, Somebody Else", song(i).1), "duration": song(i).2 * 1000 })).collect();
            Ok(match url {
                "https://open.spotify.com/embed/playlist/37i9dQZF1DXcBWIGoYBM5M" => next_data(json!({ "type": "playlist", "name": "Road songs", "trackList": list })),
                "https://open.spotify.com/embed/album/4aawyAB9vmqN3uQ7FjRGTy" => next_data(json!({ "type": "album", "name": "The Album", "trackList": list })),
                "https://open.spotify.com/embed/track/11dFghVXANMlKmJXsNCbNl" => next_data(json!({ "type": "track", "name": "Crystal Clear", "artists": [{ "name": "The Testers" }], "duration": 215000,
                    "visualIdentity": { "image": [{ "maxWidth": 300, "url": "https://image-cdn-ak.spotifycdn.com/image/small" }, { "maxWidth": 640, "url": "https://image-cdn-ak.spotifycdn.com/image/ab67616d0000b273abc" }] } })),
                "https://open.spotify.com/embed/playlist/private0000000000000000" => "<html><body>Page not found</body></html>".into(),
                "https://spotify.link/AbCdEf" => "<html><a href=\"https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl?si=1\">Open</a></html>".into(),
                "https://open.spotify.com/" => format!("<script src=\"{PLAYER}4f2a_9b.js\"></script>"),
                "https://open.spotifycdn.com/cdn/build/web-player/web-player.4f2a_9b.js" => format!("…(\"fetchPlaylistContents\",\"query\",\"{}\")…", "a".repeat(64)),
                "https://music.apple.com/assets/index~8a6f0f4c.js" => "const t=\"eyJhbGciOiJFUzI1NiJ9.eyJpc3MiOiJBTVBXZWJQbGF5In0.sig-na_ture\";".into(),
                u if u.starts_with("https://music.apple.com/us/") => {
                    let album = u.contains("/album/");
                    let items: Vec<Value> = (0..n.min(100))
                        .map(|i| {
                            let mut o = json!({ "contentDescriptor": { "kind": "song", "identifiers": { "storeAdamID": format!("{}", 5000 + i) } }, "title": song(i).0, "artistName": song(i).1, "duration": song(i).2 * 1000,
                                "artwork": { "dictionary": { "url": format!("https://is1-ssl.mzstatic.com/image/thumb/Music/{i}/{{w}}x{{h}}bb.{{f}}") } }, "trackNumber": i + 1 });
                            if !album {
                                o["tertiaryLinks"] = json!([{ "title": format!("Album {}", i % 3) }]);
                            }
                            o
                        })
                        .collect();
                    let data = json!([{ "data": { "sections": [{ "items": [{ "contentDescriptor": { "kind": "playlist" }, "title": "not a song" }] }, { "items": items }, { "items": [items.first()] }] } }]);
                    let head = if album { "<title>\u{200e}The Album - Album by The Testers - Apple Music</title>" } else { "<meta name=\"apple:title\" content=\"Road songs &amp; more\"><title>\u{200e}Road songs &amp; more by Somebody - Apple Music</title>" };
                    format!("<html><head>{head}<script type=\"module\" src=\"/assets/index~8a6f0f4c.js\"></script></head><body><script type=\"application/json\" id=\"serialized-server-data\">{data}</script></body></html>")
                }
                u if u.starts_with("https://amp-api.music.apple.com/v1/catalog/us/playlists/pl.u-road/tracks?offset=") => {
                    let at: usize = between(u, "offset=", "&").unwrap().parse().unwrap();
                    if at >= n {
                        return Ok(json!({ "errors": [{ "status": "404" }] }).to_string());
                    }
                    let data: Vec<Value> = (at..n.min(at + 100))
                        .map(|i| json!({ "id": format!("{}", 5000 + i), "attributes": { "name": song(i).0, "artistName": song(i).1, "durationInMillis": song(i).2 * 1000, "albumName": format!("Album {}", i % 3),
                            "artwork": { "url": format!("https://is1-ssl.mzstatic.com/image/thumb/Music/{i}/{{w}}x{{h}}bb.jpg") }, "previews": [{ "url": format!("https://audio-ssl.itunes.apple.com/preview/{i}.m4a") }], "genreNames": ["Music", "Pop"] } }))
                        .collect();
                    let mut r = json!({ "data": data });
                    if at + 100 < n {
                        r["next"] = json!(format!("/v1/catalog/us/playlists/pl.u-road/tracks?offset={}", at + 100));
                    }
                    r.to_string()
                }
                _ => return Err(format!("the test has no {url}")),
            })
        }
        fn post(&self, url: &str, body: &str) -> Result<String, String> {
            let b: Value = serde_json::from_str(body).unwrap();
            let n = self.n;
            if url == "https://api-partner.spotify.com/pathfinder/v2/query" {
                let (at, limit) = (b["variables"]["offset"].as_u64().unwrap() as usize, b["variables"]["limit"].as_u64().unwrap() as usize);
                self.asked.lock().unwrap().push(format!("POST spotify {at} {limit}"));
                assert_eq!((b["variables"]["uri"].as_str(), b["operationName"].as_str()), (Some("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M"), Some("fetchPlaylistContents")));
                if b["extensions"]["persistedQuery"]["sha256Hash"] != "a".repeat(64) {
                    return Ok(json!({ "errors": [{ "message": "PersistedQueryNotFound" }] }).to_string());
                }
                // (a page never longer than 700: one asked for 1,000 comes back short, and the rest of it is asked for by hundreds)
                let items: Vec<Value> = (at..n.min(at + limit.min(700)))
                    .map(|i| json!({ "itemV2": { "data": { "__typename": "Track", "name": song(i).0, "artists": { "items": [{ "profile": { "name": song(i).1 } }] }, "trackDuration": { "totalMilliseconds": song(i).2 * 1000 },
                        "albumOfTrack": { "name": format!("Album {}", i % 3), "coverArt": { "sources": [{ "url": "https://i.scdn.co/image/small", "width": 300 }, { "url": format!("https://i.scdn.co/image/ab67616d0000b273{i:04}"), "width": 640 }] } } } } }))
                    .collect();
                return Ok(json!({ "data": { "playlistV2": { "content": { "totalCount": n, "items": items } } } }).to_string());
            }
            assert_eq!(url, BROWSE);
            let key = b["browseId"].as_str().or(b["continuation"].as_str()).unwrap().to_string();
            self.asked.lock().unwrap().push(format!("POST ytm {key}"));
            if key == "MPREb_album1" {
                return Ok(json!({ "contents": { "x": { "playlistId": "PLother" }, "y": [{ "musicPlayButtonRenderer": { "playNavigationEndpoint": { "watchEndpoint": { "playlistId": "OLAK5uy_album1" } } } }] } }).to_string());
            }
            let album = key == "VLOLAK5uy_album1";
            let from: usize = key.strip_prefix("next").map_or(0, |k| k.parse().unwrap());
            let col = |s: String| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": s }] } } });
            let mut items: Vec<Value> = (from..n.min(from + 100))
                .map(|i| json!({ "musicResponsiveListItemRenderer": { "playlistItemData": { "videoId": format!("vid{i:08}") }, "flexColumns": [col(song(i).0), col(format!("{} • 1.2M plays", song(i).1)), col(if album { "The Album".into() } else { format!("Album {}", i % 3) })],
                    "fixedColumns": [{ "musicResponsiveListItemFixedColumnRenderer": { "text": { "runs": [{ "text": format!("{}:{:02}", song(i).2 / 60, song(i).2 % 60) }] } } }] } }))
                .collect();
            if from + 100 < n {
                items.push(json!({ "continuationItemRenderer": { "continuationEndpoint": { "continuationCommand": { "token": format!("next{}", from + 100) } } } }));
            }
            Ok(if from > 0 {
                json!({ "onResponseReceivedActions": [{ "appendContinuationItemsAction": { "continuationItems": items } }] })
            } else {
                let head = if album { json!({}) } else { json!({ "musicResponsiveHeaderRenderer": { "title": { "runs": [{ "text": "Road " }, { "text": "songs" }] } } }) };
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
    }

    #[test]
    fn a_spotify_list_album_and_song_are_read() {
        let f = fake(30);
        let l = f.read("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc", 0).unwrap();
        assert_eq!((l.name.as_str(), l.from, l.tracks.len(), l.partial, l.more), ("Road songs", "Spotify", 30, false, false));
        assert_eq!(l.tracks[2], Song { title: "Song 2".into(), artist: "Artist 2".into(), dur: 182, ..Default::default() });
        assert_eq!(*f.asked.lock().unwrap(), ["GET https://open.spotify.com/embed/playlist/37i9dQZF1DXcBWIGoYBM5M"], "a short one: its own page, nothing else");
        let l = f.read("https://open.spotify.com/intl-de/album/4aawyAB9vmqN3uQ7FjRGTy", 100).unwrap();
        assert_eq!((l.name.as_str(), l.tracks.len(), l.tracks[0].album.as_str(), l.more), ("The Album", 30, "The Album", false));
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
        // (its page, the player's page and script once each; the first 500 twice — the first time with the old id; then
        // a thousand — 700 came — and the 150 left by hundreds)
        assert_eq!((f.asked("GET https://open.spotify.com/embed/"), f.asked("GET https://open.spotify.com/ ") + f.asked("web-player"), f.asked("POST spotify 0 500")), (1, 1, 2));
        assert_eq!((f.asked("POST spotify 500 1000"), f.asked("POST spotify 1200 100"), f.asked("POST spotify 1300 100"), f.asked("POST")), (1, 1, 1, 5));
    }

    #[test]
    fn an_apple_list_and_album_are_read() {
        let f = fake(30);
        let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 0).unwrap();
        assert_eq!((l.name.as_str(), l.from, l.tracks.len(), l.partial, l.more), ("Road songs & more", "Apple Music", 30, false, false));
        assert_eq!(l.tracks[4], Song { title: "Song 4".into(), artist: "Artist 4".into(), album: "Album 1".into(), dur: 184, apple: "5004".into(), art: "https://is1-ssl.mzstatic.com/image/thumb/Music/4/100x100bb.jpg".into(), no: 5, ..Default::default() });
        assert_eq!(f.asked.lock().unwrap().len(), 1, "a short one: its own page, nothing else");
        let l = f.read("https://music.apple.com/us/album/the-album/9001", 0).unwrap();
        assert_eq!((l.name.as_str(), l.tracks.len(), l.tracks[7].album.as_str()), ("The Album", 30, "The Album"));
        // a long one: the page's 100, then its web player's own address, a hundred at a time
        let f = fake(230);
        let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 100).unwrap();
        assert_eq!((l.tracks.len(), l.more, f.asked.lock().unwrap().len()), (100, true, 1));
        let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 500).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.partial), (230, false, false));
        let l = f.read("https://music.apple.com/us/playlist/road-songs/pl.u-road", 0).unwrap();
        assert_eq!((l.tracks.len(), l.more, l.partial), (230, false, false));
        assert_eq!(l.tracks[229], Song { title: "Song 229".into(), artist: "Artist 5".into(), album: "Album 1".into(), dur: 209, apple: "5229".into(), art: "https://is1-ssl.mzstatic.com/image/thumb/Music/229/100x100bb.jpg".into(), preview: "https://audio-ssl.itunes.apple.com/preview/229.m4a".into(), genre: "Pop".into(), ..Default::default() });
        assert_eq!((f.asked("GET https://music.apple.com/us/"), f.asked("index~8a6f0f4c.js"), f.asked("offset=100&"), f.asked("offset=200&")), (1, 1, 1, 1), "nothing asked for twice within a minute");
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
