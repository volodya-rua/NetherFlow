// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// More places a playlist comes from (Library › Import): ListenBrainz's and Audius's public lists by their link, each
// through its own documented open API (no key, nothing signed in); a playlist file (CSV, M3U, PLS, XSPF, JSPF, an
// iTunes library's XML, a plain list); a pasted list of "Artist - Song" lines; and several links pasted at once, each
// in turn. Every entry a file or a paste holds is kept: one that can't be taken apart is searched for by what it says.
use super::read::{self, Engine, List, Song, Url, J};
use super::{Act, Msg, Run};
use crate::{model::Track, net, App, View};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The Import page's line under its box.
pub(crate) const LINE: &str = "Links from Spotify, Apple Music, YouTube, ListenBrainz or Audius, a song list, or a file";
/// The kinds of file it opens (Windows' box's way of saying them).
const KINDS: &str = "*.csv;*.tsv;*.m3u;*.m3u8;*.pls;*.xspf;*.jspf;*.xml;*.txt";

#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    /// Open a file (the system's own box).
    Pick,
    /// These files (dropped on the window, or the tests' "importfile:<path>").
    Files(Vec<PathBuf>),
}

pub enum Got {
    Lists(Vec<List>),
    /// One of a paste's song links, looked up: its playlist, the link, its song.
    Song(String, String, Result<Track, String>),
    /// A file over MOST: not read.
    Big,
}

// ---------- ListenBrainz, Audius ----------

// (who asks, as ListenBrainz wants it said: the app and its page, nothing of the person's)
const APP: &str = concat!("NetherFlow/", env!("CARGO_PKG_VERSION"), " (https://github.com/volodya-rua/NetherFlow)");
/// The largest file read (a library of forty thousand songs); a larger one is said to be.
const MOST: u64 = 64 << 20;

enum Site<'a> {
    Brainz(&'a str),
    // a list's own id, or its page's link to be resolved to one
    Audius(Option<&'a str>),
}

fn site(u: &Url) -> Option<Site<'_>> {
    let seg: Vec<&str> = u.path.split('/').filter(|s| !s.is_empty()).collect();
    match (u.host.trim_start_matches("www."), seg.as_slice()) {
        ("listenbrainz.org", ["playlist", id, ..]) if id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') => Some(Site::Brainz(id)),
        ("audius.co", [_, "playlist" | "album", _]) => Some(Site::Audius(None)),
        ("api.audius.co", ["v1", "playlists", id, ..]) if id.chars().all(|c| c.is_ascii_alphanumeric()) => Some(Site::Audius(Some(id))),
        _ => None,
    }
}

pub(super) fn is_link(s: &str) -> bool {
    read::url(s).is_some_and(|u| site(&u).is_some())
}

/// A ListenBrainz or Audius link's list (None: neither's).
pub(super) fn read(e: &Engine, u: &Url, link: &str) -> Option<Result<List, String>> {
    let ask = |url: &str| (e.get)(url, &[("User-Agent", APP)]);
    Some(match site(u)? {
        // (a second between two of them at the least: ListenBrainz's own rule)
        Site::Brainz(id) => {
            static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            (e.nap)(last.map_or(0, |t| 1000u64.saturating_sub(t.elapsed().as_millis() as u64)));
            let to = format!("https://api.listenbrainz.org/1/playlist/{id}");
            let mut got = ask(&to);
            if got.as_ref().is_err_and(|e| e.contains("429")) {
                (e.nap)(11_000); // (told to slow down: it counts by ten seconds)
                got = ask(&to);
            }
            *last = Some(std::time::Instant::now());
            got
        }.and_then(|t| jspf(&t).map(|mut l| {
            l.from = "ListenBrainz";
            l
        }).ok_or_else(|| "ListenBrainz page changed".into())),
        Site::Audius(id) => audius(&ask, e.nap, id, link),
    })
}

fn audius(ask: &dyn Fn(&str) -> Result<String, String>, nap: &(dyn Fn(u64) + Sync), id: Option<&str>, link: &str) -> Result<List, String> {
    const API: &str = "https://api.audius.co/v1";
    let changed = || "Audius page changed".to_string();
    let head = match id {
        Some(id) => format!("{API}/playlists/{id}?app_name=NetherFlow"),
        None => format!("{API}/resolve?{}", net::query(&[("url", link), ("app_name", "NetherFlow")])),
    };
    let head = J::parse(&ask(&head)?).ok_or_else(changed)?;
    let p = &head["data"][0];
    let id = Some(p["id"].text()).filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric())).ok_or_else(changed)?;
    nap(1000);
    let all = J::parse(&ask(&format!("{API}/playlists/{id}/tracks?app_name=NetherFlow"))?).ok_or_else(changed)?;
    // (each stays Audius's own song and plays from there alone: one it keeps behind a gate, or has no more, is said not to
    // be in)
    let open = |t: &J| t["id"].yes() && t["title"].yes() && t["is_streamable"] != J::Bool(false) && !t["is_stream_gated"].yes() && !t["is_delete"].yes() && !t["is_unlisted"].yes();
    let (inn, out): (Vec<&J>, Vec<&J>) = all["data"].list().iter().partition(|t| open(t));
    let said = inn.len() + out.len();
    let mut gone: Vec<String> = out.iter().map(|t| if t["title"].yes() { format!("{} (not open on Audius)", t["title"].text()) } else { String::new() }).collect();
    let count = said.max(p["track_count"].n().clamp(0., 1e5) as usize);
    gone.resize(count - inn.len(), String::new());
    let tracks = inn.into_iter().map(|t| {
        let art = ["480x480", "1000x1000", "150x150"].iter().map(|k| t["artwork"][*k].s()).find(|a| a.starts_with("https://")).unwrap_or("");
        let id = t["id"].text();
        Song { title: t["title"].text(), artist: t["user"]["name"].s().into(), dur: t["duration"].n().max(0.) as u32, apple: format!("au:{id}"), art: art.into(), genre: t["genre"].s().into(), ..Default::default() }
    }).collect();
    Ok(List { name: Some(p["playlist_name"].text()).filter(|n| !n.is_empty()).unwrap_or("Audius playlist".into()), from: "Audius", all: count, tracks, gone, ..Default::default() })
}

// ---------- files and pasted text ----------

/// A file's words, whatever wrote it: UTF-8 (with its mark or not), UTF-16, else Windows' Western letters.
fn decode(b: &[u8]) -> String {
    let t = letters(b);
    if t.contains('\n') { t } else { t.replace('\r', "\n") } // (an old Mac's line ends)
}

fn letters(b: &[u8]) -> String {
    let wide = |b: &[u8], le: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    match b {
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        [0xFF, 0xFE, r @ ..] => wide(r, true),
        [0xFE, 0xFF, r @ ..] => wide(r, false),
        [a, 0, _, 0, ..] if *a != 0 => wide(b, true),
        _ => std::str::from_utf8(b).map(str::to_string).unwrap_or_else(|_| {
            const C1: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
            b.iter().map(|&c| if (0x80..0xA0).contains(&c) { C1.chars().nth(c as usize - 0x80).unwrap_or('?') } else { c as char }).collect()
        }),
    }
}

// "3:09", "1:02:03", "189", "189000" (ms) → seconds
fn length(s: &str, ms: bool) -> u32 {
    let s = s.trim();
    let n = if s.contains(':') { s.split(':').fold(0., |a, n| a * 60. + n.parse::<f64>().unwrap_or(0.)) } else { s.parse::<f64>().unwrap_or(0.) };
    (if ms || n > 30_000. { n / 1000. } else { n }).clamp(0., 1e6).round() as u32
}

fn song(artist: &str, title: &str, dur: u32) -> Song {
    Song { title: name_in(title), artist: name_in(artist), dur, ..Default::default() }
}

/// A name as a file or a paste has it, nothing of a path or an address in it (they can say whose computer it is): a path is
/// its file's name, an address is left out — in quotes or percent-written all the same.
fn name_in(s: &str) -> String {
    let l = without(&quotes(s), is_url);
    own_line(&file_in(&l).unwrap_or(l))
}

// a database's way of writing a quote, \' — only where no other backslash is there: a path has more
fn quotes(s: &str) -> String {
    let bare = s.replace("\\'", "'").replace("\\\"", "\"");
    if bare.contains('\\') { s.into() } else { bare }
}

// what's written, its links left out
fn own_line(s: &str) -> String {
    without(s, is_web)
}

// … the words that are `out`, and the dash that led to one ("Fen - Moon - https://…"); a column's end stays, and a name
// tight before an address ("Fen - Moon,https://…"; nothing of a path or a login: "jo,hunter2,https://…" is no name,
// "Fen,Moon,https://youtu.be/…" is)
fn without(s: &str, out: fn(&str) -> bool) -> String {
    if !s.split_whitespace().any(out) {
        return s.trim().into();
    }
    let s = &unlinked(s);
    let name = |w: &str| w.find("http").map(|i| w[..i].trim_end_matches([',', ';', '|', '(', ']', '<']).to_string()).filter(|h| !h.contains(['/', '\\', ':', '@', '%']) && (!h.contains([',', ';', '|']) || a_song(&w[h.len()..]))).unwrap_or_default();
    let of = |w: &str| if !out(w) { w.to_string() } else { let n = name(w); let end = if w.ends_with('\t') { "\t" } else if n.is_empty() { "" } else { " " }; n + end };
    let l: String = s.split_inclusive(char::is_whitespace).map(of).collect();
    l.trim_end_matches(|c: char| c.is_whitespace() || "-–—|:".contains(c)).trim().into()
}

// a link in Markdown, "[Fen - Moon](https://…)": its words without their brackets, its address apart from them
fn unlinked(s: &str) -> String {
    let mut s = s.to_string();
    while let Some(e) = s.find("](http") {
        let mut deep = 1;
        let Some(a) = s[..e].rfind(|c: char| {
            deep += i32::from(c == ']') - i32::from(c == '[');
            deep == 0
        }) else { break };
        s = format!("{}{} {}", &s[..a], &s[a + 1..e], &s[e + 1..]);
    }
    s
}

fn a_song(w: &str) -> bool {
    let l = read::link_in(w);
    read::video_in(&l).is_some() || read::is_song_link(&l)
}

fn is_url(w: &str) -> bool {
    plain(w).contains("://")
}

// an address, or the start of one as browsers show it, without its scheme (known ends only: "Dr.Dre/Snoop" is a name); a
// host with its port, somebody's login or their mail
fn is_web(w: &str) -> bool {
    let w = plain(w).to_ascii_lowercase();
    let w = w.trim().trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
    let (h, path) = w.split_once('/').map_or((w, false), |x| (x.0, true));
    let (h, who, login) = h.rsplit_once('@').map_or((h, false, false), |x| (x.1, true, x.0.contains(':')));
    let (h, port) = h.split_once(':').unwrap_or((h, ""));
    let (h, port) = (h.trim_end_matches(|c: char| !c.is_ascii_alphanumeric()), port.trim_end_matches(|c: char| !c.is_ascii_digit()));
    let port = (3..6).contains(&port.len()) && port.bytes().all(|c| c.is_ascii_digit());
    let known = [".com", ".org", ".net", ".io", ".link", "youtu.be", "audius.co"].iter().any(|e| h.ends_with(e)) || h.parse::<std::net::Ipv4Addr>().is_ok();
    let host = h.rsplit_once('.').is_some_and(|x| !x.0.is_empty() && x.1.len() > 1 && x.1.bytes().all(|c| c.is_ascii_alphabetic()));
    is_url(w) || h.strip_prefix("www.").is_some_and(|r| r.contains('.')) || known && path || (known || host) && (port || who) || login
}

/// "%2FMusic%2FMoon.mp3" → "/Music/Moon.mp3" (a line's end or a tab written so: a space).
pub(crate) fn plain(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while i < b.len() {
        let c = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit())).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(c.map_or(b[i], |c| c.max(b' ')));
        i += if c.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

// a path's file name (None: it's no path)
fn file_in(s: &str) -> Option<String> {
    let bare = s.trim_matches(|c: char| c.is_whitespace() || "\"'“”‘’«»<>".contains(c));
    [bare.to_string(), plain(bare)].iter().find(|p| is_path(p)).map(|p| stem(p))
}

// a line's own numbering ("12. ", "3) ", "- ") taken off; and its length at its end ("(3:09)"), what's before it with it
fn tidy(line: &str) -> (&str, Option<(&str, u32)>) {
    let mut s = line.trim();
    let n = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if let Some(r) = s[n..].strip_prefix(['.', ')']).filter(|r| n > 0 && n < 6 && r.starts_with([' ', '\t'])) {
        s = r.trim_start();
    } else if let Some(r) = ["- ", "• ", "* "].iter().find_map(|p| s.strip_prefix(*p)) {
        s = r.trim_start();
    }
    let t = s.trim_end_matches([')', ']']);
    let at = t.rfind([' ', '(', '[', '\t']).map_or(0, |i| i + 1);
    let clock = &t[at..];
    let is_clock = clock.split_once(':').is_some_and(|(m, x)| !m.is_empty() && m.len() < 3 && x.len() == 2 && m.chars().chain(x.chars()).all(|c| c.is_ascii_digit()));
    let before = t[..at].trim_end_matches(['(', '[', ' ', '\t']);
    (s, (is_clock && !before.is_empty()).then(|| (before, length(clock, false))))
}

// "Artist - Song" (a long or short dash, or a tab, too); a line with none is all title
fn dashed(line: &str) -> Option<(&str, &str)> {
    [" - ", " – ", " — ", "\t"].iter().filter_map(|d| line.find(d).map(|i| (i, d.len()))).min().map(|(i, n)| (line[..i].trim(), line[i + n..].trim())).filter(|x| !x.0.is_empty() && !x.1.is_empty())
}

fn named(line: &str, dur: u32) -> Song {
    dashed(line).map_or_else(|| song("", line, dur), |(a, t)| song(a, t, dur))
}

// a file of sound's name
fn sound(s: &str) -> bool {
    s.trim_end().rsplit_once('.').is_some_and(|x| ["mp3", "flac", "m4a", "ogg", "opus", "wav", "aac", "wma", "aif", "aiff", "alac", "ape", "mp4", "mka", "webm", "wv", "oga", "m4b", "m4p", "mpc", "dsf", "dff", "tta", "mp2", "mkv"].contains(&x.1.to_ascii_lowercase().as_str()))
}

// a file's path: what's before its file's name can say whose computer it is. From a drive or a home, two folders deep, or
// a file of sound's — else a name with a slash in it ("AC\DC", "24/7", "/r/listentothis", "Metal \m/"), or an address:
// one word, its host first ("Fen - Moon www.x.example/a/Moon.mp3"; a folder named after a site isn't one)
fn is_path(s: &str) -> bool {
    let slash = ['/', '\\'];
    let root = s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.get(1..3).is_some_and(|x| x == ":/" || x == ":\\") || ["\\\\", "~/", "file:"].iter().any(|r| s.starts_with(r));
    let bare = s.replace("\\m/", " ");
    let deep = (bare.starts_with('/') || bare.contains('\\')) && bare.split(slash).filter(|p| !p.trim().is_empty()).count() > 2;
    let web = || {
        let mut w = s.split_whitespace().filter(|w| w.contains(slash));
        w.next().is_some_and(|w| s.trim_end().ends_with(w) && !w.starts_with(['[', '(', '{']) && is_web(w)) && w.next().is_none()
    };
    root || deep || sound(s) && s.contains(slash) && !web()
}

// what's taken of a line, to be searched by: of a file's path or an address its file's name alone, of a line in columns
// its first two (a number before them passed over) and its length at the end; a link beside a song's name left out
fn own_words(line: &str) -> String {
    let line = &quotes(line);
    let clock = |c: &str| c.contains(':') && c.chars().all(|c| c.is_ascii_digit() || c == ':');
    // (a file's name with no folder before it, too: a list of a folder's files — its number is the track's with a nought
    // before it, or a dot or a dash after: "21 Guns", "50 Cent" and "311 - Down" keep theirs)
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let of = |c: &str| {
        let c = file_in(tidy(c).0).unwrap_or_else(|| own_line(c));
        if !sound(&c) {
            return own_line(&c);
        }
        let track = c.starts_with('0') || digits(&c) < 3 && c[digits(&c)..].trim_start().starts_with(['.', '-', '–']);
        own_line(&if track { stem(&c) } else { c.rsplit_once('.').map_or(String::new(), |x| x.0.replace('_', " ")) })
    };
    let mut c: Vec<String> = without(line, is_url).split('\t').map(of).filter(|c| !c.is_empty()).collect();
    // (an address alone, or with only its line's number before it)
    let number = |c: &String| {
        let (r, l) = (&c[digits(c)..], line.trim_start());
        [".", ")", "•", "*"].contains(&r) || r.is_empty() && (line.contains('\t') || l[digits(l)..].trim_start().starts_with(['-', '–', '—', ':', '|']))
    };
    if c.len() < 2 && c.iter().all(number) && line.split_whitespace().any(is_web) {
        return line.split_whitespace().find(|w| w.contains("://")).map_or(String::new(), stem);
    }
    if c.len() > 2 && c[0].len() < 4 && c[0].bytes().all(|b| b.is_ascii_digit()) {
        c.remove(0);
    }
    if c.len() > 2 {
        let last = c.pop().filter(|c| clock(c));
        c.truncate(2);
        c.extend(last);
    }
    c.join("\t")
}

/// A list of lines, one song each.
fn lines(text: &str) -> Vec<Song> {
    let own: Vec<String> = text.lines().filter(|l| !l.trim().is_empty()).map(own_words).collect();
    let bare = own.iter().filter(|l| l.trim().is_empty()).count(); // (an address alone, nothing to know a song by: told with the nameless, below)
    let text = own.join("\n");
    let all: Vec<_> = text.lines().filter(|l| !l.trim().is_empty()).map(tidy).filter(|l| !l.0.is_empty()).collect();
    // ("JAY-Z - 4:44": the song's name, unless most of the lines end so)
    const DASH: [char; 3] = ['-', '–', '—'];
    let ends = |x: &(&str, Option<(&str, u32)>)| x.1.is_some_and(|c| c.0.ends_with(DASH));
    let lengths = all.iter().filter(|x| ends(x)).count() * 2 > all.len();
    let all: Vec<(&str, u32)> = all.iter().map(|x| match x.1 {
        Some((l, d)) if !ends(x) => (l, d),
        Some((l, d)) if lengths && l.len() > 1 => (l.trim_end_matches(DASH).trim_end(), d),
        _ => (x.0, 0),
    }).filter(|l| !l.0.is_empty()).collect();
    // ("Title by Artist" only when most of the undashed lines say it: "Stand by Me" alone is a title)
    let plain: Vec<&str> = all.iter().map(|x| x.0).filter(|l| dashed(l).is_none()).collect();
    let n = plain.iter().filter(|l| l.contains(" by ")).count();
    let by = n >= 2 && n * 2 > plain.len();
    let mut out: Vec<Song> = all.iter().map(|&(l, d)| match l.rsplit_once(" by ").filter(|_| by && dashed(l).is_none()) {
        Some((t, a)) => song(a, t, d),
        None => named(l, d),
    }).collect();
    // (an export written "Song - Artist": its right side repeats, its left hardly ever)
    let both: Vec<&Song> = out.iter().filter(|s| !s.artist.is_empty()).collect();
    let kinds = |f: fn(&Song) -> &str| both.iter().map(|s| f(s).to_lowercase()).collect::<HashSet<_>>().len();
    if both.len() >= 6 && kinds(|s| &s.title) * 2 <= both.len() && kinds(|s| &s.artist) * 10 >= both.len() * 9 {
        out.iter_mut().filter(|s| !s.artist.is_empty()).for_each(|s| std::mem::swap(&mut s.artist, &mut s.title));
    }
    out.extend((0..bare).map(|_| Song::default()));
    out
}

// the rows with nothing to know a song by (an address alone) left out, and counted; a list with none left goes, its count
// kept with the first's
fn named_ones(mut out: Vec<List>) -> Vec<List> {
    let mut gone = 0;
    for l in &mut out {
        let n = l.tracks.len();
        l.tracks.retain(|s| !s.title.is_empty());
        l.gone.resize(l.gone.len() + n - l.tracks.len(), String::new());
        gone += if l.tracks.is_empty() { l.gone.len() } else { 0 };
    }
    out.retain(|l| !l.tracks.is_empty());
    if let Some(l) = out.first_mut() {
        l.gone.resize(l.gone.len() + gone, String::new());
    }
    out
}

// a path's or an address's file name, as a song's words: no folder, no kind, no track number. An address of anything but a
// file of sound says no song's name: a video's page, an id, somebody's own
fn stem(path: &str) -> String {
    let p = path.trim();
    let web = p.contains("://");
    // (never its host, nor a name and a password in it)
    let p = if web { p.split(['?', '#']).next().unwrap_or(p).rsplit_once("://").and_then(|x| x.1.split_once('/')).map_or("", |x| x.1) } else { p };
    let p = p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(p);
    // (a phone's own address of a file has its folders in its last part, percent-written)
    let p = if web { plain(p) } else { p.into() };
    let p = p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(&p).to_string();
    let p = if path.contains("content://") { p.rsplit(':').next().unwrap_or(&p).to_string() } else { p };
    if web && !sound(&p) && !p.contains(' ') && !path.contains("content://") && !path.contains("file://") {
        return String::new();
    }
    let p = p.rsplit_once('.').filter(|x| !x.0.is_empty() && x.1.len() <= 5).map_or(p.as_str(), |x| x.0).replace('_', " ");
    let n = p.len() - p.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = p[n..].trim_start_matches([' ', '.', '-']);
    if (1..=3).contains(&n) && rest.len() < p.len() - n && !rest.is_empty() { rest.to_string() } else { p.trim().to_string() }
}

// a song of a playlist file: what it says of it, else its file's name
fn entry(title: &str, path: &str, dur: u32) -> Song {
    let t = Some(name_in(title)).filter(|t| !t.is_empty()).unwrap_or_else(|| stem(path));
    named(&t, dur)
}

fn list(name: &str, tracks: Vec<Song>) -> List {
    List { name: name.to_string(), from: "a file", tracks, ..Default::default() }
}

fn m3u(text: &str, name: &str) -> Vec<List> {
    if text.contains("#EXT-X-") {
        return Vec::new(); // (a stream's own file, not a playlist)
    }
    let mut out = vec![list(name, Vec::new())];
    let mut info: Option<(u32, String)> = None;
    let mut artist = String::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(n) = l.strip_prefix("#PLAYLIST:") {
            if !out.last().unwrap().tracks.is_empty() {
                out.push(list(name, Vec::new()));
            }
            out.last_mut().unwrap().name = n.trim().to_string();
        } else if let Some(x) = l.strip_prefix("#EXTINF:") {
            let mut quoted = false;
            let comma = x.char_indices().find(|&(_, c)| {
                quoted ^= c == '"';
                c == ',' && !quoted
            });
            let (head, title) = comma.map_or((x, ""), |(i, _)| (&x[..i], &x[i + 1..]));
            // (the one before, its file's line missing: still a song)
            if let Some((dur, title)) = info.take().filter(|x| !x.1.trim().is_empty()) {
                out.last_mut().unwrap().tracks.push(entry(&title, "", dur));
            }
            info = Some((length(head.split_whitespace().next().unwrap_or(""), false), title.to_string()));
        } else if let Some(a) = l.strip_prefix("#EXTART:") {
            artist = name_in(a);
        } else if !l.starts_with('#') {
            let (dur, title) = info.take().unwrap_or_default();
            let mut s = entry(&title, l, dur);
            if s.artist.is_empty() {
                s.artist = std::mem::take(&mut artist);
            }
            out.last_mut().unwrap().tracks.push(s);
        }
    }
    // (a last #EXTINF with no line after it: still a song)
    if let Some((dur, title)) = info.filter(|x| !x.1.trim().is_empty()) {
        out.last_mut().unwrap().tracks.push(entry(&title, "", dur));
    }
    out
}

fn pls(text: &str, name: &str) -> Vec<List> {
    let mut at: std::collections::BTreeMap<u32, [String; 3]> = Default::default();
    for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
        let k = k.trim().to_ascii_lowercase();
        if let Some((i, n)) = ["file", "title", "length"].iter().enumerate().find_map(|(i, p)| Some((i, k.strip_prefix(p)?.parse::<u32>().ok()?))) {
            at.entry(n).or_default()[i] = v.trim().to_string();
        }
    }
    vec![list(name, at.values().map(|x| entry(&x[1], &x[0], length(&x[2], false))).collect())]
}

/// JSPF (ListenBrainz's own shape).
fn jspf(text: &str) -> Option<List> {
    let j = J::parse(text.trim())?;
    let p = &j["playlist"];
    let tracks = match &p["track"] {
        J::Arr(a) => a,
        _ => return None,
    };
    let tracks = tracks.iter().map(|t| {
        let loc = if t["location"].list().is_empty() { t["location"].text() } else { t["location"][0].text() };
        let title = t["title"].text();
        let mut s = if title.is_empty() { entry("", &loc, 0) } else { song("", &title, 0) };
        (s.dur, s.album) = (whole(t["duration"].n()), name_in(t["album"].s()));
        if t["creator"].yes() {
            s.artist = name_in(t["creator"].s());
        }
        // (with nothing but an address: no name, counted — named_ones)
        if s.title.is_empty() && (loc.is_empty() || !s.artist.is_empty()) {
            s.title = "Unknown song".into();
        }
        s
    }).collect();
    Some(List { name: Some(p["title"].text()).filter(|n| !n.is_empty()).unwrap_or("Playlist".into()), from: "a file", tracks, ..Default::default() })
}

fn whole(ms: f64) -> u32 {
    (ms / 1000.).round().clamp(0., 1e6) as u32
}

type Node<'a> = roxmltree::Node<'a, 'a>;

fn child<'a>(n: Node<'a>, tag: &str) -> Option<Node<'a>> {
    n.children().find(|c| c.tag_name().name() == tag)
}

// a plist <dict>'s keys and values
fn dict<'a>(n: Node<'a>) -> HashMap<&'a str, Node<'a>> {
    let els: Vec<Node<'a>> = n.children().filter(|c| c.is_element()).collect();
    els.chunks_exact(2).filter(|p| p[0].tag_name().name() == "key").filter_map(|p| Some((p[0].text()?, p[1]))).collect()
}

/// XSPF, or an iTunes / Apple Music library's XML.
fn xml(text: &str, name: &str) -> Vec<List> {
    // (a plist names Apple's DTD: that line is taken out, so none is ever read; one with rules of its own in it isn't one)
    let bare = match text.split_once("<!DOCTYPE").map(|(a, b)| (a, b.split_once('>'))) {
        None => std::borrow::Cow::Borrowed(text),
        Some((a, Some((dtd, b)))) if !dtd.contains('[') => format!("{a}{b}").into(),
        Some(_) => return Vec::new(),
    };
    let Ok(doc) = roxmltree::Document::parse(bare.trim()) else { return Vec::new() };
    let root = doc.root_element();
    let words = |n: Node, tag: &str| child(n, tag).and_then(|c| c.text()).unwrap_or("").trim().to_string();
    if root.tag_name().name() == "playlist" {
        let tracks = child(root, "trackList").into_iter().flat_map(|l| l.children()).filter(|t| t.tag_name().name() == "track").map(|t| {
            let (title, creator) = (words(t, "title"), words(t, "creator"));
            let mut s = if title.is_empty() { entry("", &words(t, "location"), 0) } else { song("", &title, 0) };
            (s.dur, s.album) = (whole(words(t, "duration").parse().unwrap_or(0.)), name_in(&words(t, "album")));
            if !creator.is_empty() {
                s.artist = name_in(&creator);
            }
            if s.title.is_empty() && !s.artist.is_empty() {
                s.title = "Unknown song".into();
            }
            s
        }).collect();
        let own = words(root, "title");
        return vec![list(if own.is_empty() { name } else { &own }, tracks)];
    }
    let Some(top) = child(root, "dict").map(dict) else { return Vec::new() };
    let text_of = |d: &HashMap<&str, Node>, k: &str| d.get(k).and_then(|n| n.text()).unwrap_or("").trim().to_string();
    let mut all: Vec<(String, Song)> = Vec::new();
    for (id, n) in top.get("Tracks").map(|t| dict(*t)).unwrap_or_default() {
        let d = dict(n);
        let num = |k: &str| text_of(&d, k).parse::<u32>().unwrap_or(0);
        let title = name_in(&text_of(&d, "Name"));
        let title = if title.is_empty() { name_in(&stem(&text_of(&d, "Location"))) } else { title };
        let artist = name_in(&text_of(&d, "Artist"));
        all.push((id.to_string(), Song { title: if title.is_empty() && !artist.is_empty() { "Unknown song".into() } else { title }, artist, album: name_in(&text_of(&d, "Album")), dur: whole(num("Total Time") as f64), no: num("Track Number"), disc: num("Disc Number"), ..Default::default() }));
    }
    all.sort_by_key(|x| x.0.parse::<u64>().unwrap_or(0));
    let by: HashMap<&str, &Song> = all.iter().map(|x| (x.0.as_str(), &x.1)).collect();
    let mut out = Vec::new();
    for p in top.get("Playlists").into_iter().flat_map(|a| a.children()).filter(|c| c.is_element()) {
        let d = dict(p);
        // (the library itself, Apple's own lists and folders: not the person's playlists)
        if ["Master", "Distinguished Kind", "Folder"].iter().any(|k| d.contains_key(k)) {
            continue;
        }
        let items: Vec<Option<Song>> = d.get("Playlist Items").into_iter().flat_map(|a| a.children()).filter(|c| c.is_element()).map(|i| by.get(text_of(&dict(i), "Track ID").as_str()).map(|s| (*s).clone())).collect();
        let nameless = items.iter().filter(|s| s.is_none()).count();
        if nameless < items.len() {
            let l = list(&text_of(&d, "Name"), items.into_iter().flatten().collect());
            out.push(List { gone: vec![String::new(); nameless], ..l });
        }
    }
    if out.is_empty() {
        out.push(list(name, all.into_iter().map(|x| x.1).collect()));
    }
    out
}

// a CSV's rows: quoted fields with their separators, quotes and line breaks
fn rows(text: &str, sep: char) -> Vec<Vec<String>> {
    let (mut out, mut row, mut cell, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => cell.push(it.next().unwrap()),
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => (quoted, cell) = (true, String::new()),
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                out.push(std::mem::take(&mut row));
            }
            '\r' if !quoted => {}
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        out.push(row);
    }
    out.retain(|r: &Vec<String>| r.iter().any(|c| !c.trim().is_empty()));
    out
}

fn cells(text: &str) -> Vec<Vec<String>> {
    let head: String = text.lines().take(3).collect::<Vec<_>>().join("\n");
    rows(text, *[';', '\t', ','].iter().max_by_key(|&&c| head.matches(c).count()).unwrap()) // (equal: the comma)
}

/// A CSV with its columns named (in any order). None: no column of song names in it.
fn csv(text: &str, name: &str) -> Option<Vec<List>> {
    let key = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let rows = cells(text);
    let find = |r: &[String], names: &[&str]| names.iter().find_map(|n| r.iter().position(|c| key(c) == *n));
    // (Shazam's file has a title line above its columns)
    let (at, title) = rows.iter().take(5).enumerate().filter(|(_, r)| r.len() > 1).find_map(|(i, r)| Some((i, find(r, &["trackname", "title", "songname", "songtitle", "song", "name", "track"])?)))?;
    let h = &rows[at];
    let artist = find(h, &["artistname", "artistnames", "artist", "artists", "trackartist", "creator", "author"]);
    let album = find(h, &["albumname", "album"]);
    let group = find(h, &["playlistname", "playlist"]);
    let dur = find(h, &["durationms", "trackdurationms", "duration", "length", "time"]);
    let ms = dur.is_some_and(|i| key(&h[i]).ends_with("ms"));
    let uris = find(h, &["trackuri"]).is_some(); // (Exportify: several artists in one cell)
    let mut out: Vec<List> = Vec::new();
    for r in &rows[at + 1..] {
        let cell = |i: Option<usize>| i.and_then(|i| r.get(i)).map_or("", |c| c.trim());
        let credit = cell(artist);
        let cut = credit.find(|c| c == ';' || uris && c == ',').map_or(credit, |i| &credit[..i]);
        let mut s = song(cut, cell(Some(title)), length(cell(dur), ms));
        s.album = name_in(cell(album));
        if s.title.is_empty() {
            // (a row with no name of a song: kept, searched by its artist and its album)
            s.title = [&*s.artist, &*s.album].into_iter().filter(|c| !c.is_empty()).collect::<Vec<_>>().join(" ");
            s.artist.clear();
        }
        let of = Some(cell(group)).filter(|g| !g.is_empty()).unwrap_or(name);
        let i = out.iter().position(|l| l.name == of).unwrap_or_else(|| {
            out.push(list(of, Vec::new()));
            out.len() - 1
        });
        // (one with nothing to know it by — its address alone: counted, and said)
        if !s.title.is_empty() {
            out[i].tracks.push(s);
        } else if r.iter().any(|c| !c.trim().is_empty()) {
            out[i].gone.push(String::new());
        }
    }
    Some(out)
}

/// The playlists in a file, by what it holds (its kind's name helps).
pub(crate) fn parse(bytes: &[u8], file: &str) -> Vec<List> {
    let text = decode(bytes);
    let (name, kind) = file.rsplit(['/', '\\']).next().unwrap_or(file).rsplit_once('.').unwrap_or((file, ""));
    let (kind, t) = (kind.to_ascii_lowercase(), text.trim_start());
    let out = if t.starts_with('<') {
        xml(t, name)
    } else if t.starts_with('{') {
        jspf(t).into_iter().collect()
    } else if t.get(..10).is_some_and(|h| h.eq_ignore_ascii_case("[playlist]")) {
        pls(t, name)
    } else if t.starts_with("#EXT") || kind.starts_with("m3u") {
        m3u(t, name)
    } else if matches!(kind.as_str(), "csv" | "tsv") {
        csv(t, name).unwrap_or_else(|| vec![list(name, lines(&cells(t).iter().map(|r| r.join("\t")).collect::<Vec<_>>().join("\n")))])
    } else {
        // (iTunes' and Music's own export as text: columns with tabs between them, named in its first line)
        t.lines().next().filter(|l| l.contains('\t')).and_then(|_| csv(t, name)).unwrap_or_else(|| vec![list(name, lines(t))])
    };
    named_ones(out)
}

/// A paste's links that can be brought in: lists', and single songs'.
fn links(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut lists, mut songs, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
    // (a session's link hidden in another site's address: that word left out whole, before a quote in it could cut the link free)
    let words = crate::links::blanks(text).filter(|w| crate::links::own(w).as_deref() != Some(""));
    for w in words.flat_map(|w| w.split(|c: char| c.is_whitespace() || "<>\"'".contains(c))).filter(|w| crate::links::in_it(w)) {
        let l = read::link_in(w);
        if !seen.insert(l.clone()) {
            continue;
        }
        if read::is_playlist_link(&l) || super::ours(&l) {
            lists.push(l);
        } else if read::video_in(&l).is_some() || read::is_song_link(&l) {
            songs.push(l);
        }
    }
    (lists, songs)
}

impl App {
    /// What was pasted or typed, when it's more than one link: several links, or a list of songs. false: not that (one
    /// link, or words) — the import goes its usual way.
    pub(super) fn more_text(&mut self, text: &str) -> bool {
        let (lists, songs) = links(text);
        if lists.len() + songs.len() > 1 {
            self.bridge.q.clear();
            self.bridge.links.extend(lists);
            if !songs.is_empty() {
                self.more_songs(songs);
            }
            self.more_next();
            return true;
        }
        // (addresses the app can't read among them: a list only when two of its lines at least name an artist and a song)
        let own = lines(text);
        if lists.is_empty() && songs.is_empty() && (!text.contains("://") || own.iter().filter(|s| !s.artist.is_empty()).count() > 1) && text.trim().lines().filter(|l| !l.trim().is_empty()).count() > 1 {
            self.bridge.q.clear();
            let mut l = list("Pasted songs", own);
            l.from = "a paste";
            self.more_in(named_ones(vec![l]));
            return true;
        }
        false
    }

    /// A paste of several lines into Import's box, taken whole (the box is one line: it would run them together).
    pub(super) fn more_paste(&mut self, ctx: &egui::Context) {
        let mut got = None;
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Paste(t) if t.trim().contains('\n') => {
                    got = Some(t.clone());
                    false
                }
                _ => true,
            })
        });
        if let Some(t) = got {
            if !self.more_text(&t) {
                self.bridge.q = t.split_whitespace().collect::<Vec<_>>().join(" ");
            }
        }
    }

    // the next pasted link, once the one before is in
    pub(super) fn more_next(&mut self) {
        while !self.bridge.runs.values().any(|r| !r.quiet) {
            let Some(l) = self.bridge.links.pop_front() else { return };
            self.bridge_import(&l, false);
        }
    }

    // single songs' links: a playlist of them, there at once, each song in it as it's found. The links still to do are kept
    // with it (links; lost: those nothing came for, tried twice more): the app closed meanwhile, on at its next start
    fn more_songs(&mut self, links: Vec<String>) {
        let id = self.lib.new_playlist("Pasted songs", crate::epoch_ms());
        self.bridge_say(false, format!("Looking up {}…", crate::ui::many(links.len(), "song")));
        self.bridge.kept.insert(id.clone(), json!({ "of": links.len(), "links": links, "lost": [] }));
        self.keep_lib();
        self.bridge_keep();
        self.store.soon();
        self.act(&self.ctx.clone(), crate::Act::Open(View::Playlist(id)));
        self.more_link();
    }

    // the next of those links: one at a time, a second apart, one of YouTube's only while its hour has room
    pub(super) fn more_link(&mut self) {
        let left = |r: &Value| r["links"].as_array().is_some_and(|l| !l.is_empty());
        if self.bridge.linking || !self.about_agreed() || !self.bridge.kept.values().any(left) {
            return; // (the terms agreed to: bridge_auto goes on with them)
        }
        let at = if net::on() { self.bridge.link_at } else { self.t + 60. };
        if self.t < at {
            return self.bridge_wake(at);
        }
        let room = net::room();
        let next = self.bridge.kept.iter().find_map(|(id, r)| {
            let l = r["links"].as_array()?.iter().filter_map(Value::as_str).find(|l| room || read::video_in(l).is_none())?;
            Some((id.clone(), l.to_string()))
        });
        let Some((id, link)) = next else {
            net::leave_room();
            return self.bridge_wake(self.t + 60.);
        };
        self.bridge.linking = true;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = net::behind(|| super::song_of_link(&link));
            let _ = tx.send(crate::Msg::Bridge(Msg::More(Got::Song(id, link, r))));
            ctx.request_repaint();
        });
    }

    fn more_song(&mut self, id: String, link: String, r: Result<Track, String>) {
        (self.bridge.linking, self.bridge.link_at) = (false, self.t + 1.);
        let (Some(p), Some(rec)) = (self.lib.playlists.iter_mut().find(|p| p.id == id), self.bridge.kept.get_mut(&id)) else {
            self.bridge.kept.remove(&id); // (its playlist deleted meanwhile)
            return self.more_link();
        };
        let list = |k: &str| rec[k].as_array().cloned().unwrap_or_default();
        let (mut links, mut lost) = (list("links"), list("lost"));
        links.retain(|l| *l != link);
        match r {
            Ok(t) if !p.tracks.iter().any(|x| x.id == t.id) => {
                if self.from.as_ref() == Some(&View::Playlist(id.clone())) {
                    self.pl.queue.push(t.clone()); // (played from as it fills in)
                }
                p.tracks.push(t);
            }
            Ok(_) => {}
            Err(e) if e == "list" => self.bridge.links.push_back(link),
            Err(_) => lost.push(json!(link)),
        }
        let of = rec["of"].as_u64().unwrap_or(0) as usize;
        let mut words = format!("{}: {} of {} {} in", p.name, super::grouped(p.tracks.len()), super::grouped(of), if of == 1 { "song is" } else { "songs are" });
        let (pass, over) = (rec["pass"].as_u64().unwrap_or(0), links.is_empty());
        let again = over && !lost.is_empty() && pass < 2;
        if again {
            self.bridge.link_at = self.t + 300. * (pass + 1) as f64;
            words += &format!(" | {} more tried again in a while", lost.len());
            (links, rec["pass"]) = (std::mem::take(&mut lost), json!(pass + 1));
        } else if over && !lost.is_empty() {
            let named: Vec<&str> = lost.iter().filter_map(Value::as_str).map(|l| l.trim_start_matches("https://")).take(3).collect();
            words += &format!(" | couldn't open {}: {}{}", lost.len(), named.join(", "), if lost.len() > 3 { "…" } else { "" });
        }
        let n = links.len();
        (rec["links"], rec["lost"]) = (json!(links), json!(lost));
        if over && !again {
            ["links", "lost", "of", "pass"].iter().for_each(|k| drop(rec.as_object_mut().map(|r| r.remove(*k))));
        }
        if over {
            self.bridge_say(false, words);
        } else {
            self.bridge.stat = words;
        }
        if over || n % 10 == 0 {
            self.keep_lib();
            self.bridge_keep();
            self.bridge_look();
        }
        self.more_next();
        self.more_link();
    }

    pub(super) fn more_act(&mut self, d: Do) {
        match d {
            Do::Pick => {
                if self.o.offscreen {
                    return self.say("Import: the file box isn't opened in a test");
                }
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let files = crate::edges::file_box("Playlists", KINDS);
                    if !files.is_empty() {
                        let _ = tx.send(crate::Msg::Bridge(Msg::Act(Act::More(Do::Files(files)))));
                        ctx.request_repaint();
                    }
                });
            }
            Do::Files(files) => {
                self.bridge_say(false, "Reading the file…".into());
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let big = files.iter().any(|f| std::fs::metadata(f).is_ok_and(|m| m.len() > MOST));
                    let got = if big { Got::Big } else { Got::Lists(files.iter().filter_map(|f| Some(parse(&std::fs::read(f).ok()?, &f.to_string_lossy()))).flatten().collect()) };
                    // (on a phone what's picked is copied into the app's own folder to be read: read, it goes)
                    for f in files.iter().filter(|f| cfg!(target_os = "android") && f.parent().and_then(Path::parent).is_some_and(|d| d.ends_with("picked"))) {
                        let _ = std::fs::remove_file(f);
                        let _ = f.parent().map(std::fs::remove_dir);
                    }
                    let _ = tx.send(crate::Msg::Bridge(Msg::More(got)));
                    ctx.request_repaint();
                });
            }
        }
    }

    /// A playlist file dropped on the window: imported (false: not one).
    pub fn more_drop(&mut self, f: &Path) -> bool {
        let ok = f.extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.split(';').any(|k| k[2..].eq_ignore_ascii_case(e)));
        if ok {
            self.act(&self.ctx.clone(), crate::Act::Open(View::Import));
            self.more_act(Do::Files(vec![f.to_path_buf()]));
        }
        ok
    }

    pub(super) fn more_got(&mut self, g: Got) {
        match g {
            Got::Big => self.bridge_say(false, "That file is too big: 64 MB at most".into()),
            Got::Lists(l) if l.is_empty() => self.bridge_say(false, "No songs found in that file".into()),
            Got::Lists(l) => self.more_in(l),
            Got::Song(id, link, r) => self.more_song(id, link, r),
        }
    }

    // lists read from a file or a paste, into the library: a playlist each, as a link's (nothing to read them again from)
    fn more_in(&mut self, lists: Vec<List>) {
        let (mut last, mut n, mut made) = (None, 0, 0);
        let nameless: usize = lists.iter().map(|l| l.gone.len()).sum();
        self.bridge.own = Some(super::Own::of(&self.lib)); // (a file of a hundred playlists: the library read and kept once)
        for (i, mut pl) in lists.into_iter().enumerate() {
            pl.name = name_in(&pl.name).chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().into();
            if pl.name.is_empty() {
                pl.name = "Playlist".into();
            }
            let key = format!("file:{i}");
            self.bridge.runs.insert(key.clone(), Run { link: key.clone(), opened: true, ..Default::default() });
            let got = self.bridge_fill(&key, &pl, super::rows(&pl), false, false);
            let Some((got, id)) = got.zip(self.bridge.runs.remove(&key).and_then(|r| r.p)) else { continue };
            let bare = self.lib.playlist(&id).map_or(0, |l| l.tracks.iter().filter(|t| super::pending(t) && t.art.is_empty()).count());
            n += got.all;
            made += 1;
            if let Some(r) = self.bridge.kept.get_mut(&id).and_then(|r| r.as_object_mut()) {
                r.remove("src");
                if bare >= 20 {
                    r.insert("prep".into(), json!({ "miss": [] }));
                }
            }
            self.note(format!("bridge import {:?} | {} songs | from {}", pl.name, pl.tracks.len(), pl.from));
            last = Some((id, pl.name));
        }
        self.bridge.own = None;
        let Some((id, name)) = last else { return self.bridge_say(false, "No songs found in that".into()) };
        self.keep_lib();
        self.bridge_look();
        self.bridge_keep();
        self.store.soon();
        self.bridge_prep();
        self.act(&self.ctx.clone(), crate::Act::Open(View::Playlist(id)));
        let songs = if n == 1 { "1 song".into() } else { format!("{n} songs") };
        let rest = match nameless { 0 => String::new(), 1 => " | 1 row had no song's name".into(), k => format!(" | {k} rows had no song's name") };
        self.bridge_say(false, if made > 1 { format!("Imported {made} playlists: {songs}, ready to play{rest}") } else { format!("Imported {name}: {songs}, ready to play{rest}") });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn said(l: &[Song]) -> Vec<(&str, &str, u32)> {
        l.iter().map(|s| (s.artist.as_str(), s.title.as_str(), s.dur)).collect()
    }
    fn one(file: &str, text: &str) -> List {
        let mut l = parse(text.as_bytes(), file);
        assert_eq!(l.len(), 1, "{file}: {l:?}");
        l.remove(0)
    }

    #[test]
    fn csv_files_of_every_maker() {
        // Exportify
        let l = one("road.csv", "\"Track URI\",\"Track Name\",\"Album Name\",\"Artist Name(s)\",\"Duration (ms)\"\n\"spotify:track:x\",\"Glass \"\"Harbour\"\", live\",\"Tides\",\"Fen,Other\",\"213573\"\n");
        assert_eq!(said(&l.tracks), [("Fen", "Glass \"Harbour\", live", 214)]);
        assert_eq!((l.name.as_str(), l.tracks[0].album.as_str()), ("road", "Tides"));
        // TuneMyMusic: several playlists in one file
        let l = parse("Track name,Artist name,Album,Playlist name,Type,ISRC\nOne,A,X,Road,Playlist,\nTwo,B,Y,Night,Playlist,\nThree,C,Z,Road,Playlist,\n".as_bytes(), "my.csv");
        assert_eq!(l.iter().map(|l| (l.name.as_str(), l.tracks.len())).collect::<Vec<_>>(), [("Road", 2), ("Night", 1)]);
        // Soundiiz (semicolons), Shazam (a title line first), columns in another order, a row with no name
        assert_eq!(said(&one("s.csv", "title;artist;album;isrc\nनया गीत;परीक्षक;;\n;Only Artist;;\n").tracks), [("परीक्षक", "नया गीत", 0), ("", "Only Artist", 0)]);
        assert_eq!(said(&one("shazamlibrary.csv", "Shazam Library\nIndex,TagTime,Title,Artist,URL,TrackKey\n1,2026-01-01,Moon,Fen,https://x,9\n").tracks), [("Fen", "Moon", 0)]);
        assert_eq!(said(&one("o.csv", "Artist,Time,Song\n\"Tyler, The Creator\",3:09,Moon\n").tracks), [("Tyler, The Creator", "Moon", 189)]);
        // iTunes' own export as text, an old Mac's line ends
        assert_eq!(said(&one("Road.txt", "Name\tArtist\tComposer\tAlbum\tTime\rMoon\tFen\tX\tTides\t189\rSun\tBo\t\t\t62\r").tracks), [("Fen", "Moon", 189), ("Bo", "Sun", 62)]);
        // no columns named: each line a song, its first two alone
        assert_eq!(said(&one("n.csv", "Fen,Moon\nBo,Sun\n").tracks), [("Fen", "Moon", 0), ("Bo", "Sun", 0)]);
        assert_eq!(said(&one("n.csv", "1,Fen,Moon,my own note,C:/Users/jo/x.mp3,3:09\n2,Bo,Sun,another,D:/y.mp3,1:02\n").tracks), [("Fen", "Moon", 189), ("Bo", "Sun", 62)]);
        assert_eq!(said(&one("s.csv", "title;artist;album;note\n;Fen;Tides;my own note\n").tracks), [("", "Fen Tides", 0)]);
        // a row with its address alone: left out, and counted; one with nothing in it isn't one
        let l = one("e.csv", "Track URI,Track Name,Artist Name(s)\nspotify:track:x,Moon,Fen\nspotify:track:y,,\n,,\n");
        assert_eq!((said(&l.tracks), l.gone.len()), (vec![("Fen", "Moon", 0)], 1));
    }

    #[test]
    fn letters_of_any_encoding() {
        let text = "Björk - Café";
        for bytes in [text.as_bytes().to_vec(), [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(), std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect(), text.chars().map(|c| c as u8).collect()] {
            assert_eq!(said(&parse(&bytes, "a.txt")[0].tracks), [("Björk", "Café", 0)]);
        }
        assert_eq!(decode(&[0x93, b'a', 0x94]), "“a”");
    }

    #[test]
    fn m3u_pls_xspf_jspf() {
        let l = one("a.m3u8", "#EXTM3U\n#PLAYLIST:Road\n#EXTINF:189,Fen - Moon\nC:\\Music\\x.mp3\n#EXTINF:-1 tvg-id=\"a,b\",Night Song\nhttp://h/y.mp3\nD:\\m\\07 - Bo_-_Sun.flac\nhttps://h/z/Caf%C3%A9.mp3?x=1\n#EXTINF:5,Last - One\n");
        assert_eq!(l.name, "Road");
        assert_eq!(said(&l.tracks), [("Fen", "Moon", 189), ("", "Night Song", 0), ("Bo", "Sun", 0), ("", "Café", 0), ("Last", "One", 5)]);
        assert!(parse(b"#EXTM3U\n#EXT-X-VERSION:3\nseg.ts\n", "s.m3u8").is_empty());
        let l = one("mix.pls", "[playlist]\nFile2=b/Bo - Sun.mp3\nFile1=a.mp3\nTitle1=Fen - Moon\nLength1=189\nNumberOfEntries=2\nVersion=2\n");
        assert_eq!(said(&l.tracks), [("Fen", "Moon", 189), ("Bo", "Sun", 0)]);
        let l = one("a.xspf", "<?xml version=\"1.0\"?><playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\"><title>Road &amp; Rail</title><trackList><track><title>Moon - Pt 2</title><creator>Fen</creator><album>Tides</album><duration>189000</duration></track><track><location>file:///m/Bo%20-%20Sun.mp3</location></track></trackList></playlist>");
        assert_eq!((l.name.as_str(), l.tracks[0].album.as_str()), ("Road & Rail", "Tides"));
        assert_eq!(said(&l.tracks), [("Fen", "Moon - Pt 2", 189), ("Bo", "Sun", 0)]);
        let l = one("a.jspf", r#"{"playlist":{"title":"Road","track":[{"title":"Moon","creator":"Fen","album":"Tides","duration":189000},{"title":"Sun"}]}}"#);
        assert_eq!(said(&l.tracks), [("Fen", "Moon", 189), ("", "Sun", 0)]);
    }

    #[test]
    fn an_itunes_librarys_playlists() {
        let t = |id: u32, name: &str| format!("<key>{id}</key><dict><key>Track ID</key><integer>{id}</integer><key>Name</key><string>{name}</string><key>Artist</key><string>Fen</string><key>Total Time</key><integer>189000</integer></dict>");
        let p = |name: &str, extra: &str, ids: &[u32]| format!("<dict><key>Name</key><string>{name}</string>{extra}<key>Playlist Items</key><array>{}</array></dict>", ids.iter().map(|i| format!("<dict><key>Track ID</key><integer>{i}</integer></dict>")).collect::<String>());
        let head = "<?xml version=\"1.0\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist version=\"1.0\"><dict><key>Tracks</key><dict>";
        let lib = format!("{head}{}{}</dict><key>Playlists</key><array>{}{}{}{}</array></dict></plist>", t(1, "Moon"), t(2, "Sun"), p("Library", "<key>Master</key><true/>", &[1, 2]), p("Music", "<key>Distinguished Kind</key><integer>4</integer>", &[1]), p("Road", "", &[2, 1]), p("Night", "", &[2]));
        let l = parse(lib.as_bytes(), "Library.xml");
        assert_eq!(l.iter().map(|l| (l.name.as_str(), said(&l.tracks))).collect::<Vec<_>>(), [("Road", vec![("Fen", "Sun", 189), ("Fen", "Moon", 189)]), ("Night", vec![("Fen", "Sun", 189)])]);
    }

    // a file's own rules for how it's to be read (what an "entity" stands for, a file or an address to load) are never
    // followed: such a file isn't read at all
    #[test]
    fn nothing_a_file_names_is_loaded() {
        let x = |dtd: &str| format!("<?xml version=\"1.0\"?>{dtd}<playlist><trackList><track><title>&a;Moon</title></track></trackList></playlist>");
        for dtd in ["<!DOCTYPE playlist [<!ENTITY a SYSTEM \"file:///c:/secret.txt\">]>", "<!DOCTYPE playlist [<!ENTITY a \"words\">]>", "<!DOCTYPE playlist SYSTEM \"https://x.example/a.dtd\">", ""] {
            assert!(parse(x(dtd).as_bytes(), "a.xspf").is_empty(), "{dtd}");
        }
        assert_eq!(said(&one("a.xspf", &x("").replace("&a;", "")).tracks), [("", "Moon", 0)]);
    }

    #[test]
    fn pasted_lines() {
        let l = lines("1. Fen - Moon (3:09)\n\n2) Bo – Sun\n- Cy — Sky [1:02]\nJust A Title\nStand by Me\n99 Red Things\n");
        assert_eq!(said(&l), [("Fen", "Moon", 189), ("Bo", "Sun", 0), ("Cy", "Sky", 62), ("", "Just A Title", 0), ("", "Stand by Me", 0), ("", "99 Red Things", 0)]);
        assert_eq!(said(&lines("Moon by Fen\nSun by Bo\n")), [("Fen", "Moon", 0), ("Bo", "Sun", 0)]);
        // a title that's a clock time; a list where every line ends in its length
        assert_eq!(said(&lines("JAY-Z - 4:44\nThe Who – 5:15 (4:20)\nFen - Moon\n")), [("JAY-Z", "4:44", 0), ("The Who", "5:15", 260), ("Fen", "Moon", 0)]);
        assert_eq!(said(&lines("Moon - 3:09\nSun - 1:02\nFen - Sky - 2:00\n")), [("", "Moon", 189), ("", "Sun", 62), ("Fen", "Sky", 120)]);
        // written "Song - Artist": the side that repeats is the artist
        let swapped: String = (0..8).map(|i| format!("Song {i} - Fen\n")).collect();
        assert_eq!(said(&lines(&swapped))[3], ("Fen", "Song 3", 0));
        let (lists, songs) = links("Two: https://open.spotify.com/playlist/abc?si=1\nhttps://listenbrainz.org/playlist/a3497989-92b4-4e9c-802f-3085812efa23, https://youtu.be/dQw4w9WgXcQ https://open.spotify.com/playlist/abc?si=1 https://example.com/x");
        assert_eq!((lists.len(), songs.len()), (2, 1));
    }

    // (the last review, 26 Dec) lists of links, of a folder's files, folders named after sites, names with slashes
    #[test]
    fn a_line_is_read_as_what_it_is() {
        for (line, want) in [
            // folders and files named after a site
            ("D:\\Music\\Fen - Tides [www.torrents.ru]\\01 - Moon.mp3", ("", "Moon")),
            ("/sdcard/Music/Fen - Tides [www.torrents.ru]/01 - Moon.mp3", ("", "Moon")),
            ("Music/Fen [www.torrents.ru]/01 - Moon.mp3", ("", "Moon")),
            ("/home/jo/Jo Bloggs mp3site.com/Moon.mp3", ("", "Moon")),
            ("D:\\Music\\Fen - Moon [www.torrents.ru].mp3", ("Fen", "Moon")),
            // a list of a folder's files
            ("01 - Moon.mp3", ("", "Moon")),
            ("3. Fen - Moon.flac", ("Fen", "Moon")),
            ("12 - Moon.wv", ("", "Moon")),
            ("21 Guns.mp3", ("", "21 Guns")),
            ("311 - Down.mp3", ("311", "Down")),
            ("50 Cent - In Da Club.mp3", ("50 Cent", "In Da Club")),
            ("Fen\\01 - Moon.wv", ("", "Moon")),
            ("file:///C:/Users/jo/http/Moon.mp3", ("", "Moon")),
            // links beside a song, before or after it, as columns too
            ("Fen [www.x.com]\tMoon", ("Fen", "Moon")),
            ("Fen\tMoon\thttps://youtu.be/dQw4w9WgXcQ", ("Fen", "Moon")),
            ("Fen - Moon - https://youtu.be/dQw4w9WgXcQ", ("Fen", "Moon")),
            ("https://youtu.be/dQw4w9WgXcQ - Fen - Moon", ("Fen", "Moon")),
            ("Fen - Moon (https://youtu.be/dQw4w9WgXcQ)", ("Fen", "Moon")),
            ("[Fen - Moon](https://youtu.be/dQw4w9WgXcQ)", ("Fen", "Moon")),
            ("[Fen - Moon [Live]](https://x.example/a) 3:09", ("Fen", "Moon [Live]")),
            ("Fen - Moon www.x.example/a/Moon.mp3", ("Fen", "Moon")),
            ("Fen - Moon,https://youtu.be/dQw4w9WgXcQ", ("Fen", "Moon")),
            ("Fen - Moon;https://youtu.be/dQw4w9WgXcQ 3:09", ("Fen", "Moon")),
            ("Fen,Moon,https://youtu.be/dQw4w9WgXcQ", ("", "Fen,Moon")),
            // (folders named after a site are folders — Legal, 26 Dec)
            ("Fen - Tides [www.torrents.ru]/01 - Moon.mp3", ("", "Moon")),
            ("Fen - Tides [www.torrents.ru]/Moon.mp3", ("", "Moon")),
            ("mp3site.com/Jo Bloggs/Moon.mp3", ("", "Moon")),
            ("Jo's Drive - jo@gmail.com/My Music/Moon.mp3", ("", "Moon")),
            ("99 https://youtu.be/dQw4w9WgXcQ", ("", "99")),
            // a quote as a database writes it
            ("Queen - Don\\'t Stop Me Now", ("Queen", "Don't Stop Me Now")),
            // names with a slash, a dot or an @ of their own
            ("Kevon - 24/7", ("Kevon", "24/7")),
            ("24/7", ("", "24/7")),
            ("AC\\DC - Thunder", ("AC\\DC", "Thunder")),
            ("Alan Jackson - www.memory", ("Alan Jackson", "www.memory")),
            ("Fen - Moon@Night", ("Fen", "Moon@Night")),
            ("Bo - 5/4/3/2/1", ("Bo", "5/4/3/2/1")),
            ("Bo - Psalm 119:105", ("Bo", "Psalm 119:105")),
            ("Bo - Dr.Dre/Snoop", ("Bo", "Dr.Dre/Snoop")),
            ("https://h.example/z/Caf%C3%A9.mp3?x=1", ("", "Café")),
            ("2. https://h.example/Fen%20-%20Moon", ("Fen", "Moon")),
            // a line's end written in a path: still one line
            ("%2Fmusic%2Fjo%2FMoon%0ASun.mp3", ("", "Moon Sun")),
        ] {
            let l = lines(line);
            assert_eq!((l.len(), l[0].artist.as_str(), l[0].title.as_str()), (1, want.0, want.1), "{line}");
        }
        // an address that says no song's name: counted, never searched for
        for line in ["jo,hunter2,https://example.com/login", "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl", "https://soundcloud.com/jo-smith", "1. https://youtu.be/dQw4w9WgXcQ", "- https://youtu.be/dQw4w9WgXcQ", "1 - https://youtu.be/dQw4w9WgXcQ", "https://youtu.be/dQw4w9WgXcQ -", "jo:secret@nas:8000/stream", "7\thttps://youtu.be/dQw4w9WgXcQ", "jo:secret@radio.example.com:8000/", "radio.example.fm:8000/stream", "192.168.1.5:8000/stream", "jo@example.com", "www.x.example"] {
            let l = lines(line);
            assert_eq!((l.len(), l[0].title.as_str(), l[0].artist.as_str()), (1, "", ""), "{line}");
        }
        // (two lines given, one with a line's end in it: neither lost, nothing counted below nothing)
        assert_eq!(said(&lines("%2Fmusic%2Fjo%2FMoon%0ASun.mp3\nFen - Tide\n")), [("", "Moon Sun", 0), ("Fen", "Tide", 0)]);
        // a playlist's own name keeps its slashes
        for n in ["/r/listentothis", "/mu/ essentials", "Metal \\m/", "\\m/ Metal \\m/", "Metal \\m/ 2024", "Rock & Roll", "AC\\DC", "24/7"] {
            assert_eq!(name_in(n), n);
        }
        // an #EXTINF whose file's line is missing; a radio's address with no name in a file of any kind
        assert_eq!(said(&one("a.m3u", "#EXTM3U\n#EXTINF:189,Fen - Moon\n#D:\\Music\\Moon.mp3\n#EXTINF:62,Bo - Sun\nb.mp3\n").tracks), [("Fen", "Moon", 189), ("Bo", "Sun", 62)]);
        let l = one("a.xspf", "<playlist><trackList><track><title>Moon</title><creator>Fen</creator></track><track><location>http://jo:secret@radio.example.com:8000/</location></track></trackList></playlist>");
        assert_eq!((said(&l.tracks), l.gone.len()), (vec![("Fen", "Moon", 0)], 1));
        // the app's own link among the lines of a paste, without its https://
        assert_eq!(links("Join me on NetherFlow:\nvolodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ").0, ["https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ"]);
        // (hidden in another site's address, behind a quote or an odd blank, beside a list's own: only the list)
        for hidden in ["https://evil.example/?x=\"https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ\"", "https://evil.example/?x=<https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ>", "https://evil.example/\u{a0}https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ"] {
            assert_eq!(links(&format!("https://open.spotify.com/playlist/abc {hidden}")).0, ["https://open.spotify.com/playlist/abc"], "{hidden}");
        }
    }

    // a path says whose computer it is, a table's other columns whatever else: neither is ever searched for
    #[test]
    fn only_the_songs_own_words_are_taken() {
        let l = lines("C:\\Users\\Jo Bloggs\\Music\\Fen - Moon.mp3\n2. /home/jo/Bo - Sun.flac\n~/m/Cy - Sky\nfile:///D:/jo/Di%20-%20Sea.mp3\njo/music/Ed - Air.ogg\nAC/DC - Thunder\nFen - Tide https://youtu.be/dQw4w9WgXcQ\nFy\tFire\tan album\tmy own note\t3:09\n");
        assert_eq!(said(&l), [("Fen", "Moon", 0), ("Bo", "Sun", 0), ("Cy", "Sky", 0), ("Di", "Sea", 0), ("Ed", "Air", 0), ("AC/DC", "Thunder", 0), ("Fen", "Tide", 0), ("Fy", "Fire", 189)]);
    }

    // … nor in a name itself, in any kind of file or in a paste: quoted, percent-written, a phone's own address, a link
    // beside it (Legal, 26 Dec)
    #[test]
    fn no_path_or_address_in_any_name() {
        for (given, want) in [
            ("\"/home/jo/Music/Fen - Moon.mp3\"", "Fen - Moon"),
            ("C:\\Users\\jo\\Moon.flac", "Moon"),
            ("%2Fhome%2Fjo%2FMoon.mp3", "Moon"),
            ("file:///home/jo/Moon.mp3", ""),
            ("content://com.android.externalstorage.documents/document/primary%3AMusic%2Fjo%2FMoon.mp3", ""),
            ("Moon https://x.example/u/jo", "Moon"),
            ("Moon https%3A%2F%2Fx.example%2Fu%2Fjo", "Moon"),
            ("Moon www.x.example/u/jo", "Moon"),
            ("volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ", ""),
            ("Don\\'t Stop Me Now", "Don't Stop Me Now"),
            ("C:\\Users\\jo\\'Til.mp3", "'Til"),
            ("Dr.Dre/Snoop", "Dr.Dre/Snoop"),
            ("100% Pure Love", "100% Pure Love"),
            ("AC/DC", "AC/DC"),
            ("\"Heroes\"", "\"Heroes\""),
        ] {
            assert_eq!(name_in(given), want, "{given}");
        }
        // (a radio's bare address: its host, a name and password in it, never a song's name; the row counted)
        assert_eq!([stem("http://jo:secret@radio.example.com:8000/"), stem("http://192.168.1.5:8000"), stem("http://a.example http://jo:secret@b.example:80")], ["", "", ""]);
        for (text, file, gone) in [("#EXTM3U\nhttp://jo:secret@radio.example.com:8000/\n#EXTINF:5,Fen - Moon\nhttp://x.example/1\n", "r.m3u", 1), ("Fen - Moon\nhttp://jo:secret@radio.example.com:8000\nsoundcloud.com/jo-smith/moon\n", "r.txt", 2)] {
            let l = one(file, text);
            assert_eq!((l.tracks.len(), l.tracks[0].title.as_str(), l.gone.len()), (1, "Moon", gone), "{file}");
        }
        let phone = "content://com.android.externalstorage.documents/document/primary%3Ajo%2FFen%20-%20Moon.mp3";
        let home = "/home/jo/Fen - Moon.mp3";
        let (x, js) = (|t: &str| format!("<?xml version=\"1.0\"?><playlist><trackList><track>{t}</track></trackList></playlist>"), |t: &str| format!(r#"{{"playlist":{{"title":"Road","track":[{{{t}}}]}}}}"#));
        for (text, file) in [
            (format!("\"{home}\"\n"), "a.txt"),
            (format!("#EXTM3U\n#EXTINF:5,{home}\n{phone}\n"), "a.m3u8"),
            (format!("#EXTM3U\n{phone}\n"), "b.m3u8"),
            (format!("#EXTM3U\n#EXTART:{home}\n{home}\n"), "c.m3u8"),
            (format!("[playlist]\nFile1={phone}\nTitle1={home}\nNumberOfEntries=1\n"), "a.pls"),
            (format!("title,artist,album\n{home},{phone},{home}\n"), "a.csv"),
            (format!("title,artist,album\n,,{home}\n"), "b.csv"),
            (x(&format!("<title>{home}</title><creator>{home}</creator><album>{home}</album>")), "a.xspf"),
            (x(&format!("<location>{phone}</location>")), "b.xspf"),
            (js(&format!(r#""title":"{home}","creator":"{phone}","album":"{home}""#)), "a.jspf"),
        ] {
            let l = one(file, &text);
            let all: String = l.tracks.iter().map(|s| format!("{} | {} | {}\n", s.artist, s.title, s.album)).collect();
            assert!(!l.tracks.is_empty() && !["home", "jo", "://", "primary", "%2F", "/"].iter().any(|w| all.contains(w)) && all.contains("Moon"), "{file}: {all}");
        }
    }

    #[test]
    fn listenbrainz_and_audius_links_are_read() {
        let asked = Mutex::new(Vec::<String>::new());
        let get = |u: &str, _: &[(&str, &str)]| {
            asked.lock().unwrap().push(u.to_string());
            Ok(if u.contains("listenbrainz") {
                r#"{"playlist":{"title":"Weekly","creator":"x","track":[{"title":"Moon","creator":"Fen","album":"Tides","duration":189000,"identifier":["https://musicbrainz.org/recording/x"]},{"title":"Sun","creator":"Bo"}]}}"#.to_string()
            } else if u.contains("/tracks?") {
                r#"{"data":[{"id":"AbC","title":"Moon","duration":201,"genre":"Lo-Fi","user":{"name":"Fen"},"artwork":{"480x480":"https://x.example/480.jpg"}},{"id":"Gate","title":"Gated","is_stream_gated":true,"user":{"name":"Fen"}}]}"#.into()
            } else {
                r#"{"data":[{"id":"nqZmb","playlist_name":"Night drive","track_count":3}]}"#.into()
            })
        };
        let (query, kept) = (Mutex::new(String::new()), read::Kept::default());
        let e = Engine { get: &get, post: &|_, _, _| Err("no".into()), nap: &|_| {}, query: &query, kept: &kept };
        let l = e.read("https://listenbrainz.org/playlist/a3497989-92b4-4e9c-802f-3085812efa23/", false, &mut |_| true).unwrap();
        assert_eq!((l.name.as_str(), l.from, said(&l.tracks)), ("Weekly", "ListenBrainz", vec![("Fen", "Moon", 189), ("Bo", "Sun", 0)]));
        let l = e.read("https://audius.co/fen/playlist/night-drive-1", false, &mut |_| true).unwrap();
        assert_eq!((l.name.as_str(), l.from, said(&l.tracks)), ("Night drive", "Audius", vec![("Fen", "Moon", 201)]));
        assert_eq!((l.tracks[0].apple.as_str(), l.tracks[0].art.as_str()), ("au:AbC", "https://x.example/480.jpg"));
        assert_eq!((l.all, l.gone.as_slice()), (3, ["Gated (not open on Audius)".to_string(), String::new()].as_slice())); // (one more counted than listed)
        let a = asked.lock().unwrap();
        assert!(a[1].starts_with("https://api.audius.co/v1/resolve?url=https%3A%2F%2Faudius.co") && a[2].ends_with("/playlists/nqZmb/tracks?app_name=NetherFlow"), "{a:?}");
        for l in ["https://listenbrainz.org/playlist/a3497989-92b4-4e9c-802f-3085812efa23", "https://audius.co/fen/album/tides-2", "https://api.audius.co/v1/playlists/nqZmb/tracks?app_name=x"] {
            assert!(read::is_playlist_link(l), "{l}");
        }
        assert!(!read::is_playlist_link("https://audius.co/fen/moon-1") && !read::is_playlist_link("https://listenbrainz.org/user/x/"));
    }

    // the real services, one public list each (asked by hand: cargo test real_ -- --ignored --nocapture; NF_LINK: a link)
    #[test]
    #[ignore]
    fn real_public_list() {
        let link = std::env::var("NF_LINK").expect("NF_LINK");
        let t = std::time::Instant::now();
        let l = read::read(&link, false, &mut |_| true).unwrap();
        println!("{} | {:?} | {} songs | {} with au: id | {} ms", l.from, l.name, l.tracks.len(), l.tracks.iter().filter(|s| s.apple.starts_with("au:")).count(), t.elapsed().as_millis());
    }
}
