// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Where a song's words come from: EndVerse (the page's endverse.js), rule for rule, and how the page picks among what it
// finds (index.html's lyricsFor). The open lyrics database by the song's name, synced or plain; two public lyric services
// for word-by-word timing, the open AMLL TTML DB first (by the first one's song id); and the lyrics a music video's own
// page lists, timed to that very recording, with who provides them. Each asked by this device, for the song it plays,
// as anyone may ask it: no sign-in, no shared cache or index of anyone's, nothing kept on disk. Every request through
// net.rs, on the thread that asks (lyrics.rs starts it).
use super::timing::{digits, letters, row_head, timed_parts};
use crate::search::Yt;
use crate::{flow, net, search};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// The open database's answer (EndVerse's byName): its lyrics (LRC or plain), the length they were timed to, whose they
/// are, whether it's the database's own match by name, artist and length, and what kind it is.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub raw: String,
    pub dur: f64,
    pub src: String,
    pub exact: bool,
    pub instrumental: bool,
    pub kind: &'static str,
}

impl Found {
    fn none(kind: &'static str) -> Found {
        Found { kind, ..Default::default() }
    }
    /// No answer — not "none": the network down, or the database busy. Asked again.
    pub fn unsure(&self) -> bool {
        self.kind == "lyrics offline" || self.kind == "lyrics busy"
    }
}

/// Word timing (EndVerse's words): "yrc" (word by word), or line-timed LRC where neither service has more.
#[derive(Clone, Debug)]
pub struct Timed {
    pub raw: String,
    pub dur: f64,
    pub src: String,
    pub yrc: bool,
    pub amll: bool,
    pub extra: String, // (the AMLL entry's translations and backing vocals: ttml_to_yrc's rows, none elsewhere)
}

/// What a song is shown with: its lyrics (and, for word timing, the database's own lyrics as the guide to their words),
/// the length they were timed to, who provides them (YouTube Music's: "LyricFind"…), and YouTube Music's own timing of
/// the same recording to line them up to (start, words: see timing::align_to).
#[derive(Clone, Debug, Default)]
pub struct Pick {
    pub raw: String,
    pub yrc: bool,
    pub guide: String,
    pub kind: &'static str,
    pub src: String,
    pub instrumental: bool,
    pub unsure: bool,
    pub retry: bool,
    pub dur: f64,
    pub credit: String,
    pub refs: Vec<(f64, String)>,
    pub extra: String, // (word timing's translations and backing vocals, kept apart from raw: Timed's)
}

/// What was asked and answered in this run, by the question's own words, for asking once: a song's row (its mark), then that
/// song pressed, then saved, ask the same things. One on its way is waited for; no answer (an Err) is asked again.
struct Asked<T>(Mutex<HashMap<String, T>>, flow::Once<T>);

impl<T: Clone> Default for Asked<T> {
    fn default() -> Self {
        Asked(Default::default(), Default::default())
    }
}

impl<T: Clone> Asked<T> {
    fn ask(&self, k: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let had = || self.0.lock().unwrap().get(k).cloned();
        had().map_or_else(
            || {
                self.1.ask_for(5, k, || {
                    if let Some(x) = had() {
                        return Ok(x);
                    }
                    let x = f()?;
                    let mut m = self.0.lock().unwrap();
                    // ponytail: all of them let go at 200, not the oldest first (as lyrics.rs keeps songs' lyrics); a list in order when it matters
                    if m.len() >= 200 {
                        m.clear();
                    }
                    m.insert(k.to_string(), x.clone());
                    Ok(x)
                })
            },
            Ok,
        )
    }
}

/// "[mm:ss" somewhere in it: timed.
pub fn has_stamp(s: &str) -> bool {
    let b = s.as_bytes();
    (0..b.len()).any(|i| b[i] == b'[' && digits(b, i + 1).is_some_and(|j| b.get(j) == Some(&b':') && digits(b, j + 1).is_some()))
}

// ---------- the open lyrics database ----------

#[derive(Clone, Default, Debug)]
struct Hit {
    track: String,
    artist: String,
    dur: f64,
    inst: bool,
    synced: String,
    plain: String,
}

fn hit_of(v: &Value) -> Hit {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Hit { track: s("trackName"), artist: s("artistName"), dur: v["duration"].as_f64().unwrap_or(0.), inst: v["instrumental"].as_bool().unwrap_or(false), synced: s("syncedLyrics"), plain: s("plainLyrics") }
}

// a line without its one leading "[…]"
fn unstamp(l: &str) -> &str {
    let t = l.trim_start();
    match (t.starts_with('['), t.find(']')) {
        (true, Some(i)) => &t[i + 1..],
        _ => l,
    }
}

// An entry with a line or two of words for a whole song ("probe": someone's test), or none and not marked instrumental:
// not the song's lyrics — passed over, as if it weren't there.
fn real(h: &Hit) -> bool {
    let text = if h.synced.is_empty() { &h.plain } else { &h.synced };
    h.inst || text.split('\n').filter(|l| !unstamp(l).trim().is_empty()).count() >= 3
}

enum Fail {
    Busy,
    Offline,
}

/// The open lyrics database's own address.
pub const LRCLIB: &str = "https://lrclib.net/";

/// Whether a word-timing site is left alone just now, after it said no: nothing from it says nothing.
pub fn words_rest() -> bool {
    ["https://music.163.com/", "https://lyrics.kugou.com/"].iter().any(|u| !net::refused_for(u).is_zero())
}

// The database's answer to one question (search: its finds; get: the one, or none). Busy — it says "retry in a moment",
// or an error page — asked again five times, a little later each time (jittered); still busy, or the next try past
// `until` (a song's lookups share one: a row's, over at once, is asked once more all the same): Busy. The request itself
// failing: Offline, at once.
fn lrclib(path: &str, q: &[(&str, &str)], until: Instant) -> Result<Vec<Hit>, Fail> {
    let url = format!("{LRCLIB}api/{path}?{}", net::query(q));
    let mut k = 0u64;
    loop {
        // (it said when to come back, or rests from what nobody's waiting for: not asked before)
        let left = net::refused_for(&url);
        if !left.is_zero() {
            if Instant::now() + left > until {
                return Err(Fail::Busy);
            }
            std::thread::sleep(left);
        }
        if k > 0 {
            let jitter = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() % 400) as u64;
            let (pause, nobody) = (Duration::from_millis(350 * k + jitter), net::unwaited());
            if k > 5 || Instant::now() + pause > until && !(nobody && k == 1) {
                // (given up, and nobody waits for it: nor does any other row ask it, for a minute — twice as long each time; a
                // refusal rests by its own: net.rs)
                if nobody {
                    net::gave_up(net::host(LRCLIB), 60);
                }
                return Err(Fail::Busy);
            }
            std::thread::sleep(pause);
        }
        k += 1;
        let sent = Instant::now();
        let text = net::get(&url, &[]).map_err(|e| if e.starts_with("HTTP ") { Fail::Busy } else { Fail::Offline })?;
        let j: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if path == "search" {
            if let Some(a) = j.as_array() {
                return Ok(a.iter().map(hit_of).filter(real).collect());
            }
        } else if j["id"].is_number() {
            return Ok(Some(hit_of(&j)).filter(real).into_iter().collect());
        }
        // (400: a question it doesn't take — a song over an hour long —, not a site that's busy)
        if matches!(j["statusCode"].as_u64(), Some(400 | 404)) || j["name"] == "TrackNotFound" {
            return Ok(Vec::new());
        }
        // ("too many requests", and not till when: not asked again for this song)
        if net::refused_since(&url, sent) && net::refused_for(&url).is_zero() {
            return Err(Fail::Busy);
        }
    }
}

// a credit split into its names: "A, B & C feat. D", "A: B", "A - B"
fn split_artists(s: &str) -> Vec<String> {
    let low = s.to_ascii_lowercase(); // (the same bytes: its places are the name's own)
    let seps = [",", "&", ":", " feat. ", " feat ", " x ", " - ", " – ", " — "];
    let (mut out, mut from, mut i) = (Vec::new(), 0, 0);
    while i < low.len() {
        match seps.iter().find(|x| low[i..].starts_with(**x)) {
            Some(x) => {
                out.push(s[from..i].to_string());
                i += x.len();
                from = i;
            }
            None => i += low[i..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out.push(s[from..].to_string());
    out
}

// "Song feat. X" → "Song": from the first " feat " or " ft. " on
fn cut_feat(s: &str) -> &str {
    let low = s.to_ascii_lowercase();
    let b = low.as_bytes();
    for i in 0..b.len() {
        if !b[i].is_ascii_whitespace() || (i > 0 && b[i - 1].is_ascii_whitespace()) {
            continue;
        }
        let mut j = i;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        for w in ["feat", "ft"] {
            if b[j..].starts_with(w.as_bytes()) {
                let mut k = j + w.len();
                if b.get(k) == Some(&b'.') {
                    k += 1;
                }
                if b.get(k).is_some_and(u8::is_ascii_whitespace) {
                    return &s[..i];
                }
            }
        }
    }
    s
}

// a song's name as two finds are compared by: bracketed bits, "- Remastered…" tails, "feat." credits, apostrophes and
// "&"/"and" aside
fn tn(x: &str) -> String {
    search::flat(&cut_feat(&search::clean(x)).replace(['\'', '’'], "").replace(" & ", " and "))
}

// (a translation of it: never its lyrics)
fn translated(s: &str) -> bool {
    let low = s.to_lowercase();
    ["translat", "traducci", "traducao", "traduçao", "traducão", "tradução", "übersetz", "traduzione", "terjemahan", "перевод", "翻译", "翻譯", "english version", "version en ingl", "versión en ingl"]
        .iter()
        .any(|w| low.contains(w))
}

// The versions a name says it is ("(Live)", "- Remix", "Acoustic"…): another version's entry has the words, not the timing.
const VERSIONS: &[&str] = &["live", "remixed", "remix", "acoustic", "unplugged", "instrumental", "karaoke", "slowed", "sped up", "reverb", "nightcore", "8d", "orchestral", "symphonic", "reprise", "lo-fi", "lofi", "demo"];
fn ver(s: &str) -> Vec<&'static str> {
    let low = s.to_lowercase();
    let b = low.as_bytes();
    let wordy = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        if i == 0 || !wordy(i - 1) {
            if let Some(v) = VERSIONS.iter().find(|v| b[i..].starts_with(v.as_bytes()) && !wordy(i + v.len())) {
                out.push(*v);
                i += v.len();
                continue;
            }
        }
        i += 1;
    }
    out
}

// another version's entry, for its words alone: no timing, not instrumental
fn words_only(h: &Hit) -> Hit {
    let plain = if h.plain.is_empty() { h.synced.split('\n').map(|l| if l.starts_with('[') { l.find(']').map_or(l, |i| l[i + 1..].strip_prefix(char::is_whitespace).unwrap_or(&l[i + 1..])) } else { l }).collect::<Vec<_>>().join("\n") } else { h.plain.clone() };
    Hit { inst: false, synced: String::new(), plain, ..h.clone() }
}

/// The open lyrics database, by the song's name: synced lyrics at the song's length if it has them, else its words.
/// alts: other ways its name may be written (tried when it isn't found by its own). A network failure: kind 'lyrics
/// offline'; the database busy throughout (`secs` for all of a song's questions; 0: each asked once): 'lyrics busy'. Asked
/// once a run (Asked).
pub fn by_name(artist: &str, title: &str, dur: f64, alts: &[String], secs: u64) -> Found {
    static ASKED: LazyLock<Asked<(Found, Vec<String>)>> = LazyLock::new(Default::default); // (with the other names it was looked for by: none when its own did)
    const BUSY: &str = "lyrics busy";
    let now = || by_name_now(artist, title, dur, alts, secs).map_err(|e| if matches!(e, Fail::Busy) { BUSY } else { "lyrics offline" }.to_string());
    let r = ASKED.ask(&format!("{artist}\n{title}\n{dur}"), now).and_then(|x| if x.1.is_empty() || x.1 == alts { Ok(x) } else { now() });
    r.map_or_else(|e| Found::none(if e == BUSY { BUSY } else { "lyrics offline" }), |x| x.0)
}

fn by_name_now(artist: &str, title: &str, dur: f64, alts: &[String], secs: u64) -> Result<(Found, Vec<String>), Fail> {
    let until = Instant::now() + Duration::from_secs(secs);
    let who = search::first_artist(artist).trim().to_string();
    // Is a find this song? Only if it has the song's name and one of its artists' names — or, under some other name, its
    // very length. Never just any song the search came up with: that's how another song's lyrics end up on this one.
    let by: Vec<String> = split_artists(artist).iter().map(|a| letters(a)).filter(|a| a.chars().count() > 2).collect();
    let by_artist = |h: &Hit| {
        let a = letters(&h.artist);
        a.chars().count() > 2 && by.iter().any(|b| a.contains(b.as_str()) || b.contains(a.as_str()))
    };
    let named = |h: &Hit, name: &str| {
        let n = tn(name);
        !n.is_empty() && tn(&h.track) == n
    };
    let near = |h: &Hit| dur == 0. || (h.dur - dur).abs() < 4.;
    let own = |h: &Hit| !translated(&format!("{} {}", h.track, h.artist)) || translated(title);
    let plain_ver = ver(&search::clean(title));
    let want: Vec<&str> = ver(title).into_iter().filter(|v| !plain_ver.contains(v)).collect();
    let same_ver = |h: &Hit| {
        let has = ver(&h.track);
        want.iter().all(|v| has.contains(v))
    };
    let closest = |a: &Hit, b: &Hit| (a.dur - dur).abs().total_cmp(&(b.dur - dur).abs());
    let rounded = (dur.round() as i64).to_string();
    let mut hit = if !artist.is_empty() && dur > 0. { lrclib("get", &[("artist_name", artist), ("track_name", title), ("duration", &rounded)], until)?.pop() } else { None };
    if hit.as_ref().is_some_and(|h| !own(h)) {
        hit = None;
    }
    let mut exact = hit.is_some(); // (the database's own exact match: name, artist and length)
    if let Some(h) = hit.clone().filter(|h| !same_ver(h)) {
        exact = false; // (another version of it: its words)
        hit = (!h.synced.is_empty() || !h.plain.is_empty()).then(|| words_only(&h));
    }
    // An entry marked instrumental is someone's say-so, so the others are looked at too.
    if hit.as_ref().is_none_or(|h| h.synced.is_empty()) {
        let name = search::clean(title);
        let mut q = vec![("track_name", name.as_str())];
        if !who.is_empty() {
            q.push(("artist_name", who.as_str()));
        }
        let mut hits: Vec<Hit> = lrclib("search", &q, until)?.into_iter().filter(|h| named(h, title) && by_artist(h) && own(h)).collect();
        // (the artist unknown to the database — a video channel's name, say: the song's name at its very length)
        if hits.is_empty() && dur > 0. {
            hits = lrclib("search", &[("q", name.as_str())], until)?.into_iter().filter(|h| named(h, title) && own(h) && (h.dur - dur).abs() < 3.).collect();
        }
        let mut sung: Vec<&Hit> = hits.iter().filter(|h| !h.inst && (!h.synced.is_empty() || !h.plain.is_empty())).collect();
        sung.sort_by(|a, b| closest(a, b));
        if let Some(best) = sung.iter().find(|h| !h.synced.is_empty() && near(h) && same_ver(h)) {
            hit = Some((*best).clone());
            exact = true;
        } else if !sung.is_empty() && hit.as_ref().is_none_or(|h| h.inst) {
            // (the same song at another length, or marked instrumental against all these: its words, not its timing)
            hit = Some(words_only(sung[0]));
            exact = false;
        } else if hit.is_none() {
            if let Some(inst) = hits.iter().find(|h| h.inst && near(h)) {
                hit = Some(inst.clone());
                exact = true;
            }
        }
    }
    // Not found by its name: by its other names — a find with that name, kept only at the song's length give or take a
    // few seconds (or by the same artist, give or take a minute). Each with the artist's name first, then alone.
    let lead = split_artists(artist).remove(0).trim().to_string();
    let other = hit.is_none() && dur > 0.;
    if other {
        'search: for alt in alts {
            let both = format!("{alt} {lead}").trim().to_string();
            let qs: Vec<&str> = if both == *alt { vec![alt.as_str()] } else { vec![both.as_str(), alt.as_str()] };
            let names: Vec<String> = by.iter().cloned().chain(alts.iter().filter(|a| *a != alt).map(|a| letters(a)).filter(|a| a.chars().count() > 2)).collect();
            for q in qs {
                let fits = |h: &Hit| named(h, alt) && own(h) && ((h.dur - dur).abs() < 4. || (names.iter().any(|a| letters(&h.artist).contains(a.as_str())) && (h.dur - dur).abs() < 60.));
                let mut hs: Vec<Hit> = lrclib("search", &[("q", q)], until)?.into_iter().filter(fits).collect();
                hs.sort_by(closest);
                let h0 = hs.iter().find(|h| !h.synced.is_empty() && same_ver(h)).or_else(|| hs.iter().find(|h| h.inst)).or_else(|| hs.iter().find(|h| !h.plain.is_empty() || !h.synced.is_empty()));
                hit = h0.map(|h| if !h.synced.is_empty() && !same_ver(h) { words_only(h) } else { h.clone() });
                if hit.is_some() {
                    break 'search;
                }
            }
        }
    }
    let found = match hit {
        Some(h) if h.inst => Found { raw: String::new(), dur: h.dur, src: format!("{} — {}", h.artist, h.track), exact, instrumental: true, kind: "instrumental" },
        Some(h) => {
            let kind = if h.synced.is_empty() { "plain lyrics" } else { "synced lyrics" };
            Found { raw: if h.synced.is_empty() { h.plain } else { h.synced }, dur: h.dur, src: format!("{} — {}", h.artist, h.track), exact, instrumental: false, kind }
        }
        None => Found { exact, ..Found::none("no lyrics found") },
    };
    Ok((found, if other { alts.to_vec() } else { Vec::new() }))
}

// ---------- word timing: two public lyric services, and the AMLL TTML DB ----------

fn json(url: &str, headers: &[(&str, &str)]) -> Option<Value> {
    if !net::refused_for(url).is_zero() {
        return None; // (it said when to come back)
    }
    serde_json::from_str(&net::get(url, headers).ok()?).ok()
}

// a name without its "(…)" and "[…]" bits
fn unbracket(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(i) = rest.find(['(', '[']) {
        match rest[i + 1..].find([')', ']']) {
            Some(j) => {
                out += rest[..i].trim_end();
                rest = &rest[i + 1 + j + 1..];
            }
            None => break,
        }
    }
    out + rest
}

fn norm(s: &str) -> String {
    search::words(&unbracket(s)).concat()
}

// the same song: one name the start of the other, as their letters
fn same_song(a: &str, b: &str) -> bool {
    let (a, b) = (norm(a), norm(b));
    !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a))
}

// a credit line at the top of a line-timed file ("作词 : …", "Composer: …")
const CREDIT: &[&str] = &["作词", "作曲", "编曲", "制作人", "制作", "混音", "母带", "和声", "吉他", "贝斯", "鼓", "弦乐", "lyricist", "composer", "producer", "arranger", "mixing", "mix", "mastering", "master", "lyrics", "music", "written by"];
fn credit(line: &str) -> bool {
    let mut s = line.trim_start();
    while s.starts_with('[') {
        match s.find(']') {
            Some(i) => s = &s[i + 1..],
            None => break,
        }
    }
    let s = s.trim_start().to_lowercase();
    CREDIT.iter().any(|w| s.starts_with(w) && s[w.len()..].trim_start().starts_with([':', '：']))
}

// The first: its "yrc" word timing (the AMLL TTML DB's for the same song id first), or its line-timed lyrics without the
// credit lines at the top. The same artist, the same song, at the same length (±3 s). `spare`: words()'s.
fn netease(artist: &str, title: &str, dur: f64, spare: &AtomicBool) -> Option<Timed> {
    let h = [("User-Agent", net::UA), ("Referer", "https://music.163.com/")];
    let found = json(&format!("https://music.163.com/api/cloudsearch/pc?{}", net::query(&[("s", &format!("{title} {artist}")), ("type", "1"), ("limit", "10")])), &h)?;
    let who = artist.to_lowercase();
    let hit = found["result"]["songs"].as_array()?.iter().find(|x| {
        let by = x["ar"].as_array().is_some_and(|ar| {
            ar.iter().any(|a| {
                let n = a["name"].as_str().unwrap_or("").to_lowercase();
                n.encode_utf16().count() > 1 && (who.contains(&n) || n.contains(&who))
            })
        });
        by && same_song(x["name"].as_str().unwrap_or(""), title) && (dur == 0. || (x["dt"].as_f64().unwrap_or(0.) / 1000. - dur).abs() < 3.)
    })?;
    let id = hit["id"].as_u64()?;
    let names = hit["ar"].as_array().map(|ar| ar.iter().filter_map(|a| a["name"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let (name, d) = (hit["name"].as_str().unwrap_or(""), hit["dt"].as_f64().unwrap_or(0.) / 1000.);
    let own = move || json(&format!("https://music.163.com/api/song/lyric/v1?id={id}&lv=0&yv=0"), &h);
    let (open, mut beside) = (apart(move || amll(id)), None);
    let (open, extra) = loop {
        match open.recv_timeout(Duration::from_millis(20)) {
            Err(RecvTimeoutError::Timeout) if beside.is_none() && spare.load(Relaxed) => beside = Some(apart(own)),
            Err(RecvTimeoutError::Timeout) => {}
            x => break x.unwrap_or_default(),
        }
    };
    if !open.is_empty() {
        return Some(Timed { raw: open, dur: d, src: format!("{names} — {name} (AMLL)"), yrc: true, amll: true, extra });
    }
    let l = beside.map_or_else(own, |l| l.recv().ok().flatten())?;
    let src = format!("{names} — {name} (NetEase)");
    if let Some(y) = l["yrc"]["lyric"].as_str().filter(|y| !y.is_empty()) {
        return Some(Timed { raw: y.to_string(), dur: d, src, yrc: true, amll: false, extra: String::new() });
    }
    let lrc = l["lrc"]["lyric"].as_str().unwrap_or("").split('\n').filter(|x| !credit(x)).collect::<Vec<_>>().join("\n");
    (has_stamp(&lrc) && !lrc.contains("纯音乐")).then_some(Timed { raw: lrc, dur: d, src, yrc: false, amll: false, extra: String::new() }) // (none for an instrumental)
}

// "00:12.345" → 12345 (ms); "1:02:03.5", "12.5s" too
fn ttml_ms(t: &str) -> i64 {
    let lead = |x: &str| {
        let x = x.trim();
        let n = x.char_indices().take_while(|(i, c)| c.is_ascii_digit() || *c == '.' || (*i == 0 && (*c == '-' || *c == '+'))).count();
        x[..n].parse::<f64>().unwrap_or(0.)
    };
    (t.trim().split(':').fold(0., |n, x| n * 60. + lead(x)) * 1000.).round() as i64
}

/// One AMLL TTML entry → "yrc" word timing (the shape the first service gives), and its lines' translations and
/// background vocals as rows of their own (timing::parse_yrc reads them, by their line's start; the rest skip them):
/// "[t<line ms>,<length>]words", "[b<line ms>,<length>](start,length,0)word…". Each sung word is a <span begin end>;
/// background vocals (a ttm:role x-bg span: their words timed spans in it) and translations (x-translation: an English
/// one, else the first) aren't sung words — the background vocals of a line of nothing else go with the line before. A
/// gap between two words' spans is kept as the space it is. Not a TTML (a 404 page): none.
pub fn ttml_to_yrc(ttml: &str) -> (String, String) {
    let b = ttml.as_bytes();
    if !(0..b.len()).any(|i| b[i..].starts_with(b"<tt") && b.get(i + 3).is_some_and(|c| *c == b'>' || c.is_ascii_whitespace())) {
        return Default::default();
    }
    let Ok(doc) = roxmltree::Document::parse(ttml) else { return Default::default() };
    let (mut out, mut extra, mut last) = (Vec::new(), Vec::new(), None);
    for p in doc.descendants().filter(|n| n.has_tag_name("p")) {
        let (Some(a), Some(z)) = (p.attribute("begin"), p.attribute("end")) else { continue };
        let (ls, le) = (ttml_ms(a), ttml_ms(z));
        if le <= ls {
            continue;
        }
        let words = ttml_words(p);
        let role = |r: &'static str| p.children().filter(move |n| n.has_tag_name("span") && n.attributes().any(|a| a.name() == "role" && a.value() == r));
        let bg = role("x-bg").map(|n| ttml_words(n).trim_end().to_string()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        let trs: Vec<(bool, String)> = role("x-translation").map(|n| (n.attributes().any(|a| a.name() == "lang" && a.value().starts_with("en")), n.descendants().filter_map(|d| d.text().filter(|_| d.is_text())).collect::<String>())).collect();
        let tr = trs.iter().find(|t| t.0).or(trs.first()).map_or("", |t| t.1.trim());
        let head = format!("{ls},{}]", le.saturating_sub(ls));
        if !words.is_empty() {
            out.push(format!("[{head}") + words.trim_end());
            last = Some(head.clone());
        }
        if let Some(h) = last.as_ref().filter(|_| !bg.is_empty()) {
            extra.push(format!("[b{h}") + bg.trim_end());
        }
        if !words.is_empty() && !tr.is_empty() {
            extra.push(format!("[t{head}{}", tr.replace(['\n', '\r'], " ")));
        }
    }
    (out.join("\n"), extra.join("\n"))
}

// a TTML element's timed words (its own <span begin end> children, nothing with a ttm:role): "(start,length,0)word …"
fn ttml_words(p: roxmltree::Node) -> String {
    let mut words: Vec<String> = Vec::new();
    for n in p.children() {
        if n.is_text() {
            if let (Some(w), Some(t)) = (words.last_mut(), n.text()) {
                if !t.is_empty() && t.chars().all(char::is_whitespace) && !w.ends_with(' ') {
                    w.push(' ');
                }
            }
            continue;
        }
        if !n.has_tag_name("span") || n.attributes().any(|a| a.name() == "role") {
            continue;
        }
        let (Some(wb), Some(we)) = (n.attribute("begin"), n.attribute("end")) else { continue };
        let text: String = n.descendants().filter_map(|d| d.text().filter(|_| d.is_text())).collect();
        if text.is_empty() {
            continue;
        }
        let (ws, we) = (ttml_ms(wb), ttml_ms(we));
        words.push(format!("({ws},{},0){text}", we.saturating_sub(ws).max(0)));
    }
    words.concat()
}

// The open AMLL TTML DB's word timing for the first service's song id: only an entry timed word by word (one with each
// line's words in one piece is timed by the line, and the services' word timing is better then) — and its translations
// and backing vocals (ttml_to_yrc).
fn amll(id: u64) -> (String, String) {
    let url = format!("https://raw.githubusercontent.com/amll-dev/amll-ttml-db/refs/heads/main/ncm-lyrics/{id}.ttml");
    let t = if net::refused_for(&url).is_zero() { net::get(&url, &[("User-Agent", net::UA)]).unwrap_or_default() } else { String::new() };
    let (yrc, extra) = if t.len() <= 1_000_000 { ttml_to_yrc(&t) } else { Default::default() }; // (an outside file: its size capped)
    let lines: Vec<&str> = yrc.split('\n').filter(|l| !l.is_empty()).collect();
    let many = lines.iter().filter(|l| timed_parts(l, b'(', b')').len() > 1).count();
    if !lines.is_empty() && many * 2 >= lines.len() {
        (yrc, extra)
    } else {
        Default::default()
    }
}

// The second's lyric files come packed: a fixed, published XOR key over zlib-compressed text, after four bytes of
// header (a file format, read as its own app reads it).
const KRC_KEY: [u8; 16] = [64, 71, 97, 119, 94, 50, 116, 71, 81, 54, 49, 45, 206, 210, 110, 105];
pub fn krc_text(content: &str) -> Option<String> {
    use base64::Engine;
    let b = base64::engine::general_purpose::STANDARD.decode(content.trim()).ok()?;
    let x: Vec<u8> = b.get(4..)?.iter().enumerate().map(|(i, c)| c ^ KRC_KEY[i % 16]).collect();
    let mut s = String::new();
    flate2::read::ZlibDecoder::new(&x[..]).take(4 << 20).read_to_string(&mut s).ok()?; // (4 MB at most)
    Some(s)
}

/// krc "[lineMs,durMs]<fromLineStartMs,durMs,0>word…" → yrc "[lineMs,durMs](songMs,durMs,0)word…". The top has lines
/// that aren't sung ("Title - Artist", "Lyrics by：…", or filler timing: every word the same length): left out.
pub fn krc_to_yrc(krc: &str) -> String {
    let mut opening = true;
    let mut out = Vec::new();
    for row in krc.split('\n') {
        let Some((at, len, rest)) = row_head(row.strip_suffix('\r').unwrap_or(row)) else { continue };
        let ws = timed_parts(rest, b'<', b'>');
        let text: String = ws.iter().map(|w| w.2).collect();
        if opening && (text.contains(" - ") || text.contains([':', '：']) || (ws.len() > 1 && ws.iter().all(|w| w.1 == ws[0].1))) {
            continue;
        }
        opening = false;
        out.push(format!("[{at},{len}]") + &ws.iter().map(|(o, l, t)| format!("({},{l},0){t}", at.saturating_add(*o))).collect::<String>());
    }
    out.join("\n")
}

fn kugou(artist: &str, title: &str, dur: f64) -> Option<Timed> {
    let h = [("User-Agent", net::UA)];
    let first = search::first_artist(artist).trim().to_string(); // (its search only finds "Artist - Title" with one artist)
    let name = search::clean(title);
    let ms = ((dur * 1000.).round() as i64).to_string();
    let s = json(&format!("https://lyrics.kugou.com/search?{}", net::query(&[("ver", "1"), ("man", "yes"), ("client", "pc"), ("keyword", &format!("{first} - {name}")), ("duration", &ms), ("hash", "")])), &h)?;
    let hit = s["candidates"].as_array()?.iter().find(|x| same_song(x["song"].as_str().unwrap_or(""), &name) && norm(x["singer"].as_str().unwrap_or("")).contains(&norm(&first)) && (dur == 0. || (x["duration"].as_f64().unwrap_or(0.) / 1000. - dur).abs() < 3.))?;
    let plain = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    let d = json(&format!("https://lyrics.kugou.com/download?{}", net::query(&[("ver", "1"), ("client", "pc"), ("id", &plain(&hit["id"])), ("accesskey", &plain(&hit["accesskey"])), ("fmt", "krc"), ("charset", "utf8")])), &h)?;
    let yrc = krc_to_yrc(&krc_text(d["content"].as_str().filter(|c| !c.is_empty())?)?);
    let src = format!("{} — {} (Kugou)", hit["singer"].as_str().unwrap_or(""), hit["song"].as_str().unwrap_or(""));
    (!yrc.is_empty()).then(|| Timed { raw: yrc, dur: hit["duration"].as_f64().unwrap_or(0.) / 1000., src, yrc: true, amll: false, extra: String::new() })
}

// asked on a thread of its own
fn apart<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = channel();
    std::thread::spawn(net::as_here(move || tx.send(f())));
    rx
}

/// Word-by-word timing: both services asked at once, 6 s each at most (once one has answered word-timed at the song's
/// very length, the other gets half a second more, not the rest of its time). The AMLL entry wins — open and hand-made: it's
/// the answer the moment it's in —, then the word timing closest in length, then line-timed lyrics. Asked once a run (Asked),
/// unless there was none. `spare`: one request that may turn out not to be needed is allowed (lyrics.rs) — the first
/// service's own timing, asked beside the AMLL entry and not after it.
pub fn words(artist: &str, title: &str, dur: f64, spare: &Arc<AtomicBool>) -> Option<Timed> {
    static ASKED: LazyLock<Asked<Timed>> = LazyLock::new(Default::default);
    let dur = dur.round();
    if words_rest() {
        return words_now(artist, title, dur, spare); // (one of them not asked just now: not the run's answer)
    }
    ASKED.ask(&format!("{artist}\n{title}\n{dur}"), || words_now(artist, title, dur, spare).ok_or_else(String::new)).ok()
}

fn words_now(artist: &str, title: &str, dur: f64, spare: &Arc<AtomicBool>) -> Option<Timed> {
    let (tx, rx) = channel();
    for k in 0..2 {
        let (tx, a, t, spare) = (tx.clone(), artist.to_string(), title.to_string(), spare.clone());
        std::thread::spawn(net::as_here(move || {
            let _ = tx.send(if k == 0 { netease(&a, &t, dur, &spare) } else { kugou(&a, &t, dur) });
        }));
    }
    drop(tx);
    let (mut until, mut soon, mut found) = (Instant::now() + Duration::from_secs(6), false, Vec::new());
    for _ in 0..2 {
        let Ok(x) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) else { break };
        if let Some(x) = x {
            if x.yrc && x.amll {
                return Some(x);
            }
            if x.yrc && (dur == 0. || (x.dur - dur).abs() < 1.) && !soon {
                soon = true;
                until = until.min(Instant::now() + Duration::from_millis(500));
            }
            found.push(x);
        }
    }
    let fit = |a: &Timed, b: &Timed| (a.dur - dur).abs().total_cmp(&(b.dur - dur).abs());
    found.sort_by(fit);
    found.iter().find(|x| x.yrc).or_else(|| found.first()).cloned()
}

// ---------- the lyrics a music video's page lists (EndVerse's forVideo) ----------

/// YouTube Music's lyrics of an upload: its timed lines (start, end, words) or its plain words, and who provides them
/// (the page's "Source: …", shown with them). None found: all empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    pub lines: Vec<(f64, f64, String)>,
    pub plain: String,
    pub source: String,
}

// the first value under a key that passes `test`, depth first (EndVerse's find; an array's items are tested too)
fn find_in<'a>(v: &'a Value, test: &dyn Fn(&str, &Value) -> bool) -> Option<&'a Value> {
    let hit = |k: &str, x: &'a Value| if test(k, x) { Some(x) } else { find_in(x, test) };
    match v {
        Value::Object(o) => o.iter().find_map(|(k, x)| hit(k, x)),
        Value::Array(a) => a.iter().find_map(|x| hit("", x)),
        _ => None,
    }
}

// What the lyrics page answered: its timed lines (none empty or "♪"), else its plain words; who provides them.
fn listed_of(j: &Value) -> Listed {
    let source = find_in(j, &|_, v| v.as_str().and_then(|s| s.strip_prefix("Source: ")).is_some_and(|s| !s.is_empty())).and_then(Value::as_str).map_or(String::new(), |s| s["Source: ".len()..].to_string());
    if let Some(timed) = find_in(j, &|k, _| k == "timedLyricsData").and_then(Value::as_array) {
        let ms = |c: &Value, k: &str| c[k].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| c[k].as_f64()).unwrap_or(f64::NAN) / 1000.;
        let lines: Vec<(f64, f64, String)> = timed
            .iter()
            .filter(|l| l["cueRange"].is_object())
            .map(|l| (ms(&l["cueRange"], "startTimeMilliseconds"), ms(&l["cueRange"], "endTimeMilliseconds"), l["lyricLine"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")))
            .filter(|l| !l.2.is_empty() && l.2 != "♪")
            .collect();
        if !lines.is_empty() {
            return Listed { lines, plain: String::new(), source };
        }
    }
    let plain = find_in(j, &|k, _| k == "musicDescriptionShelfRenderer").map_or(String::new(), |m| search::runs(&m["description"]));
    if plain.is_empty() {
        Listed::default()
    } else {
        Listed { lines: Vec::new(), plain, source }
    }
}

// asked once more half a second later after a stray error page or a blip
fn twice(f: &dyn Fn() -> Result<Value, String>) -> Result<Value, String> {
    f().or_else(|_| {
        std::thread::sleep(Duration::from_millis(500));
        f()
    })
}

/// The lyrics tab's id from an upload's "next" page ("": it has none), asked once a run: as its song's pressed (lyrics.rs),
/// or once it's known to be what plays (for_video). Not a video's id: none.
pub fn tab(id: &str) -> Result<String, String> {
    static ASKED: LazyLock<Asked<String>> = LazyLock::new(Default::default);
    if id.len() != 11 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Ok(String::new());
    }
    ASKED.ask(id, || {
        let next = search::answered(twice(&|| search::ytm_post("next", json!({ "context": search::web_music(), "videoId": id, "isAudioOnly": true })))?)?;
        Ok(find_in(&next, &|k, v| k == "browseId" && v.as_str().is_some_and(|s| s.starts_with("MPLY"))).and_then(Value::as_str).unwrap_or("").to_string())
    })
}

// The lyrics behind a video's lyrics tab, asked as the music app that's given their timing.
fn listed_now(id: &str) -> Result<Listed, String> {
    let browse = tab(id)?;
    if browse.is_empty() {
        return Ok(Listed::default());
    }
    let app = json!({ "context": { "client": { "clientName": "ANDROID_MUSIC", "clientVersion": "7.21.50", "androidSdkVersion": 30, "hl": "en", "gl": "US" } }, "browseId": browse }).to_string();
    let head = [("Content-Type", "application/json"), ("User-Agent", "com.google.android.apps.youtube.music/7.21.50 (Linux; U; Android 11) gzip"), ("Origin", "https://music.youtube.com"), ("Referer", "https://music.youtube.com/")];
    let j = twice(&|| net::text("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false", &head, Some(&app)).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())))?;
    Ok(listed_of(&search::answered(j)?))
}

/// YouTube Music's lyrics of an upload (EndVerse's forVideo): asked once a run (Asked); no answer (Err), asked again the next
/// time.
pub fn for_video(id: &str) -> Result<Listed, String> {
    static ASKED: LazyLock<Asked<Listed>> = LazyLock::new(Default::default);
    ASKED.ask(id, || listed_now(id))
}

/// The same recording's other upload (the page's twinOf): another "- Topic" one of the song — a single's and its
/// album's —, by the same name, at the length of the "- Topic" upload that plays (`len`, a second either way): its timed
/// lyrics are this one's.
pub fn twin_of<'a>(v: &Yt, list: &'a [Yt], len: f64) -> Option<&'a Yt> {
    if !v.channel.ends_with(" - Topic") {
        return None;
    }
    list.iter().find(|c| c.id != v.id && c.channel == v.channel && c.title == v.title && (c.dur - len).abs() <= 1.)
}

/// YouTube Music's lyrics of the upload that plays; none timed there, its twin's — one more lookup at most (the page's
/// ytmOf) → the lyrics, and the upload they're of. No answer: Err.
pub fn listed_for(vid: &Yt, others: &[Yt], len: f64) -> Result<(Listed, Yt), String> {
    let y = for_video(&vid.id);
    if let Some(tw) = twin_of(vid, others, len).filter(|_| y.as_ref().map_or(true, |y| y.lines.is_empty())) {
        if let Some(z) = for_video(&tw.id).ok().filter(|z| !z.lines.is_empty()) {
            return Ok((z, tw.clone()));
        }
    }
    y.map(|y| (y, vid.clone()))
}

// timed lines as LRC (the page's lrcOf)
fn lrc_of(ls: &[(f64, f64, String)]) -> String {
    ls.iter().map(|(t, _, x)| format!("[{:02}:{:05.2}]{x}", (t / 60.).floor() as u64, t % 60.)).collect::<Vec<_>>().join("\n")
}

/// The lyrics found by the song's name, checked against YouTube Music's for the very upload that plays (`vid`: the
/// upload they're of), the page's withYtm. Theirs are timed by hand to that upload's own recording. Ours the same
/// words: ours stay (often word by word), with theirs as the timing to line ours up to (refs) — only for the label's
/// upload ("- Topic") or one whose channel isn't known: a music video runs to its own cut — and as the guide to word
/// timing that had none. Ours only plain, or none, or another song's words: theirs. Two languages: the song's, if its
/// names say which (`want`); else theirs, which go with the very audio that plays.
pub fn with_listed(lyr: Pick, y: &Listed, vid: Option<&Yt>, want: &str) -> Pick {
    let lrc = lrc_of(&y.lines);
    let text = if lrc.is_empty() { y.plain.clone() } else { lrc.clone() };
    if text.is_empty() {
        return lyr;
    }
    let theirs = Pick { raw: text.clone(), dur: vid.map_or(0., |v| v.dur), src: "YouTube Music".into(), credit: y.source.clone(), kind: if lrc.is_empty() { "plain lyrics" } else { "synced lyrics" }, ..Default::default() };
    let ours = if lyr.instrumental { "" } else { lyr.raw.as_str() };
    if ours.is_empty() {
        return theirs;
    }
    let same = crate::uploads::same_lang;
    let (lo, lt) = (lang_of(ours), lang_of(&text));
    if !lo.is_empty() && !lt.is_empty() && !same(lo, lt) {
        return if !want.is_empty() && same(lo, want) && !same(lt, want) { lyr } else { theirs };
    }
    // (the same language in two scripts — Devanagari and Latin letters, say: ours, as they are)
    if !search::same_script(&text, ours) {
        return lyr;
    }
    if shared_phrases(&text, ours) < 0.2 {
        return theirs; // (ours some other song's: a mislabelled entry)
    }
    if !lyr.yrc && !has_stamp(ours) {
        return if lrc.is_empty() { lyr } else { theirs };
    }
    let own = vid.is_none_or(|v| v.channel.is_empty() || v.channel.ends_with(" - Topic"));
    let refs = if own && !lrc.is_empty() { y.lines.iter().map(|l| (l.0, l.2.clone())).collect() } else { Vec::new() };
    let guide = if lyr.yrc && lyr.guide.is_empty() && !lrc.is_empty() { lrc } else { lyr.guide.clone() };
    Pick { refs, guide, ..lyr }
}

// ---------- the page's choice among them (index.html: lyricsFor) ----------

/// The open database's answer for the length that plays (the page's pick): timed to a recording more than 2 s off it,
/// asked again with that length (`ask`), and that answer taken when it's the closer. (The very length the song was
/// asked with, to the second: the same answer — EndVerse would have it kept —, not asked again.)
pub fn for_length(lyr: Found, dur: f64, playing: f64, ask: impl FnOnce() -> Found) -> Found {
    let base = if lyr.dur > 0. { lyr.dur } else { dur };
    if playing <= 0. || (base - playing).abs() <= 2. || playing.round() == dur.round() {
        return lyr;
    }
    let alt = ask();
    if !alt.raw.is_empty() && (alt.dur - playing).abs() < (base - playing).abs() {
        alt
    } else {
        lyr
    }
}

// the timing out of lyrics: "[…]", "<…>", "(123,456)" and "(123,456,0)" each a gap
fn untimed(raw: &str) -> String {
    let (b, mut out, mut i) = (raw.as_bytes(), Vec::new(), 0);
    let mut none = [usize::MAX; 2]; // (from where there's no "]", no ">" to the end: not looked for again — a crafted MB of "[" took hours)
    while i < b.len() {
        let close = match b[i] {
            c @ (b'[' | b'<') => {
                let (k, to) = if c == b'[' { (0, ']') } else { (1, '>') };
                let z = if i < none[k] { raw[i..].find(to).map(|j| i + j) } else { None };
                if z.is_none() {
                    none[k] = none[k].min(i);
                }
                z
            }
            b'(' => digits(b, i + 1).filter(|&a| b.get(a) == Some(&b',')).and_then(|a| digits(b, a + 1)).and_then(|z| match b.get(z) {
                Some(b')') => Some(z),
                Some(b',') => digits(b, z + 1).filter(|&y| b.get(y) == Some(&b')')),
                _ => None,
            }),
            _ => None,
        };
        match close {
            Some(z) => {
                out.push(b' ');
                i = z + 1;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// How alike two lyrics are: the share of the shorter one's word pairs ("I've got", "got money"…) that the other has
/// too. The same song's lyrics from two sources share most of theirs; two songs, hardly any.
pub fn shared_phrases(a: &str, b: &str) -> f64 {
    let pairs = |raw: &str| -> HashSet<String> { search::words(&untimed(raw)).windows(2).map(|p| format!("{} {}", p[0], p[1])).collect() };
    let (a, b) = (pairs(a), pairs(b));
    if a.is_empty() || b.is_empty() {
        return 1.;
    }
    a.intersection(&b).count() as f64 / a.len().min(b.len()) as f64
}

// each language's commonest words in Latin letters (the page's LATIN_LANG: Hindi's, Punjabi's… as they're written there)
const LATIN_LANG: [(&str, &str); 12] = [
    ("en", "the and you i me my to a in is it of that your on for with be but don't i'm it's we so all love baby oh can just know like what when this now never yeah got want go up out get"),
    ("es", "que de la el y no me te lo en mi tu yo se por con para una un es si amor como más pero cuando todo quiero bebé eres está las los del al sin"),
    ("pt", "que de não eu você é o a e do da meu minha pra com um uma se mais te amor tudo quando vou nós sem"),
    ("fr", "je tu le la les et de un une est pas que qui dans mon ma moi toi on nous vous c'est j'ai plus pour avec amour ne"),
    ("de", "ich du der die das und nicht ist ein eine mich dich mir dir wir es zu in mit auf liebe nur noch"),
    ("it", "che di il la e non mi ti io tu un una per con sei è amore come ma quando sono del"),
    ("hi", "hai hain main mein tu tum mera meri mere tera teri tere dil ki ka ke ko se na nahi kya ho jo yeh ye woh wo hum aur bhi jab tak pyaar pyar kar raha rahi gaya mujhe tujhe kyun kabhi sab koi abhi saath zindagi ishq tujhko mujhko"),
    ("pa", "tenu mainu menu ni nu di da de je ve hun kardi kudi sohni naal vich gal ae aa hoya jatt yaar sajna kithe kiven ohdi taan vi rabb"),
    ("ta", "naan nee en un unnai ennai illa illai pola enna kadhal nenjam kannu vaa po oru ithu athu irukku"),
    ("te", "nenu nuvvu naa ninnu nannu emi enti ledu kaadu prema manasu okka inka ika ani antu chusi unna"),
    ("ko", "nan neo naega neoreul sarang uri geu nae dasi jigeum hana neon nal"),
    ("ja", "watashi boku kimi no wa ga wo ni de mo kono sono ai kokoro sora dake naru nai iru yo ne"),
];

/// The language lyrics are in (the page's langOf): a script of its own; in Latin letters, the language whose common
/// words they're most of (a tenth of them at least, well ahead of the next; a word in several lists counts a share in
/// each). "" when it isn't clear, or under 8 words.
pub fn lang_of(raw: &str) -> &'static str {
    let s = untimed(raw);
    let k = crate::uploads::script_lang(&s);
    if !k.is_empty() {
        return k;
    }
    let low = s.to_lowercase();
    let ws: Vec<&str> = low.split(|c: char| !c.is_alphabetic() && c != '\'').filter(|w| !w.is_empty()).collect();
    if ws.len() < 8 {
        return "";
    }
    let has = |list: &str, w: &str| list.split(' ').any(|x| x == w);
    let share = |w: &str| 1. / LATIN_LANG.iter().filter(|l| has(l.1, w)).count() as f64;
    let mut sc: Vec<(&'static str, f64)> = LATIN_LANG.iter().map(|l| (l.0, ws.iter().filter(|w| has(l.1, w)).map(|w| share(w)).sum())).collect();
    sc.sort_by(|a, b| b.1.total_cmp(&a.1));
    if sc[0].1 / ws.len() as f64 > 0.1 && sc[0].1 > sc[1].1 * 1.4 {
        sc[0].0
    } else {
        ""
    }
}

// a name's parts: "Lyricist - Song | Film | Singer" → each
fn title_parts(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let mut out = vec![String::new()];
    for i in 0..c.len() {
        let dash = "-–—".contains(c[i]) && i > 0 && c[i - 1].is_whitespace() && c.get(i + 1).is_some_and(|x| x.is_whitespace());
        if dash || "|/:".contains(c[i]) {
            out.push(String::new());
        } else {
            out.last_mut().unwrap().push(c[i]);
        }
    }
    out
}

// words of an upload's title that aren't the song's name ("Official", "Lyrics", "4K"…)
const NAME_JUNK: &[&str] = &["official", "music", "lyrics", "lyrical", "lyric", "full", "video", "audio", "visualizer", "hd", "4k", "song", "new", "latest"];

/// Other ways a song's name may be written, for when its lyrics aren't found by the one it came with: uploads name
/// songs every which way ("295 SIDHU MOOSE WALA", "Lyricist - Song | Film | Singer"…). Each part of its upload's title,
/// and the name with the artist's taken out — six at most.
pub fn alts(title: &str, artist: &str, upload: &str) -> Vec<String> {
    let names: Vec<String> = split_artists(artist).into_iter().map(|a| a.trim().to_string()).filter(|a| a.chars().count() > 1).collect();
    let strip = |x: &str| {
        names.iter().fold(x.to_string(), |v, a| {
            let (low, al) = (v.to_ascii_lowercase(), a.to_ascii_lowercase());
            let mut out = String::new();
            let mut i = 0;
            while let Some(j) = low[i..].find(&al) {
                out += &v[i..i + j];
                out.push(' ');
                i += j + al.len();
            }
            out + &v[i..]
        })
    };
    let mut out: Vec<String> = Vec::new();
    let mut add = |x: &str| {
        let c = search::clean(x);
        let (low, b) = (c.to_ascii_lowercase(), c.as_bytes());
        let wordy = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
        let (mut kept, mut i) = (String::new(), 0);
        while i < c.len() {
            if i == 0 || !wordy(i - 1) {
                if let Some(j) = NAME_JUNK.iter().find(|j| low.as_bytes()[i..].starts_with(j.as_bytes()) && !wordy(i + j.len())) {
                    kept.push(' ');
                    i += j.len();
                    continue;
                }
            }
            let ch = c[i..].chars().next().unwrap();
            kept.push(if ch.is_alphanumeric() || ch == '\'' || ch == ' ' { ch } else { ' ' });
            i += ch.len_utf8();
        }
        let x = kept.split_whitespace().collect::<Vec<_>>().join(" ");
        if x.chars().count() > 1 && x.to_lowercase() != title.to_lowercase() && !out.contains(&x) {
            out.push(x);
        }
    };
    add(&strip(title));
    for part in title_parts(upload) {
        add(&part);
        add(&strip(&part));
    }
    out.truncate(6);
    out
}

/// The lyrics a song is shown with, from the database's answer (`lyr`) and the word timing (`w`). An instrumental: none
/// (anything else found for it is some other song's). Nothing anywhere by its name: the word timing by its other names
/// (two). Two sources with two different songs' words: the one matched exactly by name, artist and length. Word timing
/// wins whenever it fits as well (the database's lyrics then the guide to its words); line-timed lyrics from there only
/// when the database has none. The database busy and something found elsewhere: shown, and asked again (retry). Lyrics
/// in another language than the song's (`want`, as its names or its upload's say: a translation, another language's
/// version of a film song): not its own. `playing`: the length of what plays (that upload is the clock; 0: not known);
/// `dur`: the catalogue's.
pub fn pick(lyr: &Found, w: Option<Timed>, artist: &str, dur: f64, playing: f64, alts: &[String], want: &str) -> Pick {
    let from = |f: &Found| Pick { raw: f.raw.clone(), dur: f.dur, kind: f.kind, src: f.src.clone(), instrumental: f.instrumental, unsure: f.unsure(), ..Default::default() };
    if lyr.instrumental {
        return from(lyr);
    }
    let busy = lyr.unsure();
    let off = |raw: &str| !want.is_empty() && !raw.is_empty() && matches!(lang_of(raw), l if !l.is_empty() && !crate::uploads::same_lang(l, want));
    let (mut lyr, mut w) = (lyr.clone(), w.filter(|x| !off(&x.raw)));
    if off(&lyr.raw) {
        lyr = Found::none("no lyrics found");
    }
    if lyr.raw.is_empty() && w.is_none() {
        w = alts.iter().take(2).find_map(|name| words(artist, name, dur, &Default::default()).filter(|x| !off(&x.raw)));
    }
    if let Some(x) = w.as_ref().filter(|_| !lyr.raw.is_empty()) {
        if search::same_script(&x.raw, &lyr.raw) && shared_phrases(&x.raw, &lyr.raw) < 0.2 {
            if lyr.exact {
                w = None;
            } else {
                lyr = Found::none("no lyrics found");
            }
        }
    }
    let base = if lyr.dur > 0. { lyr.dur } else { dur };
    let mut out = from(&lyr);
    // (word timing always; timed lines in place of none — or of the database's plain words, the same song's in the same
    // letters: timed beats plain, 19 Dec)
    let plain = !lyr.raw.is_empty() && !has_stamp(&lyr.raw);
    if let Some(x) = w.filter(|x| (x.yrc || lyr.raw.is_empty() || plain && search::same_script(&x.raw, &lyr.raw)) && (playing <= 0. || (x.dur - playing).abs() <= 2f64.max((base - playing).abs()))) {
        let guide = if x.yrc { lyr.raw.clone() } else { String::new() };
        out = Pick { raw: x.raw, yrc: x.yrc, guide, kind: if x.yrc { "word-synced lyrics" } else { "synced lyrics" }, src: x.src, dur: x.dur, extra: x.extra, ..Default::default() };
    }
    out.retry = busy && !out.raw.is_empty();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    // the same question is asked once a run, its answer kept; no answer isn't one: asked again
    #[test]
    fn the_same_question_is_asked_once() {
        let (a, n) = (Asked::<u32>::default(), std::cell::Cell::new(0));
        let ask = |k: &str, r: Result<u32, &str>| {
            a.ask(k, || {
                n.set(n.get() + 1);
                r.map_err(String::from)
            })
        };
        assert_eq!((ask("a", Err("busy")), n.get()), (Err("busy".into()), 1));
        assert_eq!((ask("a", Ok(7)), ask("a", Ok(8)), n.get()), (Ok(7), Ok(7), 2));
        assert_eq!((ask("b", Ok(9)), n.get()), (Ok(9), 3));
    }

    #[test]
    fn a_packed_krc_file_is_read_as_its_app_reads_it() {
        let krc = "[id:$00000000]\r\n[ar:The Testers]\r\n[0,1500]<0,500,0>The Testers<500,500,0> - <1000,500,0>Crystal Clear\r\n[8000,2400]<0,600,0>Morning <600,500,0>light\r\n[12000,900]<0,400,0>Hel<400,500,0>lo";
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(krc.as_bytes()).unwrap();
        let packed: Vec<u8> = b"krc1".iter().copied().chain(z.finish().unwrap().iter().enumerate().map(|(i, c)| c ^ KRC_KEY[i % 16])).collect();
        use base64::Engine;
        let text = krc_text(&base64::engine::general_purpose::STANDARD.encode(packed)).unwrap();
        assert_eq!(text, krc);
        // (the opening "Artist - Title" line left out; each word's time from the song's start)
        assert_eq!(krc_to_yrc(&text), "[8000,2400](8000,600,0)Morning (8600,500,0)light\n[12000,900](12000,400,0)Hel(12400,500,0)lo");
        assert!(krc_text("not base64 at all!").is_none());
    }

    #[test]
    fn a_ttml_entry_is_read_word_by_word() {
        let ttml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><div>
<p begin="00:08.300" end="00:10.900"><span begin="00:08.300" end="00:08.700">Morning</span> <span begin="00:08.700" end="00:09.100">light</span><span ttm:role="x-bg"><span begin="00:09.200" end="00:09.600">(ooh)</span></span><span ttm:role="x-translation" xml:lang="fr">Lumière</span></p>
<p begin="1:02.5" end="1:03"><span begin="1:02.5" end="1:03">Rock &amp; roll</span></p>
<p begin="00:20.000" end="00:19.000"><span begin="00:20.000" end="00:20.500">Backwards</span></p>
</div></body></tt>"#;
        // (the sung words as ever; the background vocals and the translation kept apart, by their line's start)
        assert_eq!(ttml_to_yrc(ttml), ("[8300,2600](8300,400,0)Morning (8700,400,0)light\n[62500,500](62500,500,0)Rock & roll".to_string(), "[b8300,2600](9200,400,0)(ooh)\n[t8300,2600]Lumière".to_string()));
        assert_eq!(ttml_to_yrc("404: Not Found"), Default::default());
        // an English translation before another; a background vocal's own translation never the line's; the background
        // vocals of a line of nothing else with the line before
        let ttml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><div>
<p begin="00:01.000" end="00:03.000"><span begin="00:01.000" end="00:02.000">Hola</span> <span ttm:role="x-bg"><span begin="00:02.000" end="00:02.400">(oh</span> <span begin="00:02.400" end="00:02.900">oh)</span><span ttm:role="x-translation" xml:lang="en">(not this)</span></span><span ttm:role="x-translation" xml:lang="zh-CN">你好</span><span ttm:role="x-translation" xml:lang="en-US">Hello</span></p>
<p begin="00:03.000" end="00:04.000"><span ttm:role="x-bg"><span begin="00:03.100" end="00:03.600">(yeah)</span></span></p>
</div></body></tt>"#;
        assert_eq!(ttml_to_yrc(ttml).1, "[b1000,2000](2000,400,0)(oh (2400,500,0)oh)\n[t1000,2000]Hello\n[b1000,2000](3100,500,0)(yeah)");
        assert_eq!((ttml_ms("01:02.345"), ttml_ms("12.5s"), ttml_ms("1:00:00")), (62345, 12500, 3_600_000));
    }

    #[test]
    fn finds_are_told_apart_as_endverse_tells_them() {
        assert_eq!(tn("Crystal Clear (feat. Someone) - Remastered 2011"), "crystal clear");
        assert_eq!(tn("Rock & Roll feat. X"), tn("Rock and Roll"));
        assert_eq!(tn("Don’t Stop"), "dont stop");
        assert_eq!((ver("Night Drive (Live)"), ver("Lively"), ver("Song - Lo-Fi Remixed")), (vec!["live"], vec![], vec!["lo-fi", "remixed"]));
        assert!(translated("Tum Hi Ho (English Translation)") && !translated("Tum Hi Ho"));
        assert_eq!(split_artists("A, B & C feat. D - E"), ["A", " B ", " C", "D", "E"]);
        let h = |synced: &str, plain: &str| Hit { synced: synced.into(), plain: plain.into(), ..Default::default() };
        assert!(!real(&h("[00:01.00] one\n[00:02.00] two\n[00:03.00]", "")) && real(&h("", "one\ntwo\nthree")) && real(&Hit { inst: true, ..Default::default() }));
        assert_eq!(words_only(&h("[00:01.00] One\n[00:02.00]Two", "")).plain, "One\nTwo");
        assert!(credit("[00:00.00]作词 : 某人") && credit("Composer: Someone") && !credit("[00:12.00] Music is all I need"));
        assert!(has_stamp("x\n[01:02.03] y") && !has_stamp("[ar:Someone]"));
        assert!(same_song("Crystal Clear (Live)", "crystal clear") && !same_song("Clear", "Crystal"));
    }

    #[test]
    fn the_page_picks_among_its_finds() {
        let lrc = "[00:01.00] walking down the road again\n[00:04.00] nothing more to say tonight\n[00:07.00] under silver skies we go";
        let found = Found { raw: lrc.into(), dur: 215., src: "The Testers — Crystal Clear".into(), exact: true, kind: "synced lyrics", ..Default::default() };
        let yrc = "[1000,2000](1000,300,0)walking (1300,300,0)down (1600,300,0)the (1900,300,0)road (2200,300,0)again";
        let w = Timed { raw: yrc.into(), dur: 215., src: "The Testers — Crystal Clear (AMLL)".into(), yrc: true, amll: true, extra: String::new() };
        let p = pick(&found, Some(w.clone()), "The Testers", 215., 215., &[], "");
        assert_eq!((p.kind, p.guide.as_str(), p.retry), ("word-synced lyrics", lrc, false));
        // another song's words on the word source: the exact match stays
        let other = Timed { raw: "[1000,900](1000,300,0)completely (1300,300,0)different (1600,300,0)words (1900,300,0)here".into(), ..w.clone() };
        assert_eq!(pick(&found, Some(other), "The Testers", 215., 215., &[], "").kind, "synced lyrics");
        // the database busy, the word source found: shown, and asked again
        let busy = pick(&Found::none("lyrics busy"), Some(w), "The Testers", 215., 215., &[], "");
        assert!(busy.retry && busy.yrc && !busy.unsure);
        assert!(shared_phrases(lrc, yrc) > 0.2 && shared_phrases("", yrc) == 1.);
        // the database's words plain, the same song's lines timed elsewhere: those (timed beats plain)
        let plain = Found { raw: lrc.replace("[00:01.00] ", "").replace("[00:04.00] ", "").replace("[00:07.00] ", ""), dur: 215., exact: true, kind: "plain lyrics", ..Default::default() };
        let lines = Timed { raw: lrc.into(), dur: 215., src: "The Testers — Crystal Clear (NetEase)".into(), yrc: false, amll: false, extra: String::new() };
        assert_eq!((pick(&plain, Some(lines), "The Testers", 215., 215., &[], "").kind), "synced lyrics");
        assert_eq!(alts("Crystal Clear The Testers", "The Testers", "The Testers - Crystal Clear (Official Video) | 4K"), ["Crystal Clear", "The Testers"]);
    }

    #[test]
    fn lyrics_in_another_language_than_the_songs_are_not_its() {
        // (the page's own samples)
        let samples = [
            ("I left my keys on the train again, so you brought the spare ones and we both laughed about it on the way home", "en"),
            ("Subah ki chai thandi ho gayi, main kitaab mein kho gaya, aur tum khidki ke paas hanste rahe", "hi"),
            ("सुबह की चाय ठंडी हो गई, मैं किताब में खो गया, और तुम खिड़की के पास हँसते रहे", "hi"),
            ("Uno-dos-tres, la lluvia cae en la calle, y yo espero el autobús con mi paraguas nuevo", "es"),
            ("아침에 버스를 놓쳐서 우산을 들고 천천히 걸어갔어요", "ko"),
            ("雨の日は 本を読む", "ja"),
            ("Yaar main pind di gali vich turda haan, mainu chaa naal ghar di yaad aayi", "pa"),
            ("[00:01.00] one two three", ""),
        ];
        for (s, l) in samples {
            assert_eq!(lang_of(s), l, "{s}");
        }
        // a Hindi song's English translation, found by its name: not its lyrics — its own words (in Latin letters) instead
        let english = "[00:01.00] I took the early bus to the market today\n[00:04.00] The bread was warm, and the coffee was cheap\n[00:07.00] We sat by the window and talked about nothing at all";
        let found = Found { raw: english.into(), dur: 215., exact: true, kind: "synced lyrics", ..Default::default() };
        let hindi = Timed { raw: "[1000,4000](1000,300,0)main (1300,300,0)subah (1600,300,0)ki (1900,300,0)chai (2200,300,0)ke (2500,300,0)saath (2800,300,0)baitha, (3100,300,0)kitaab (3400,300,0)padhi (3700,300,0)aur (4000,300,0)so (4300,300,0)gaya".into(), dur: 215., src: "x".into(), yrc: true, amll: false, extra: String::new() };
        let p = pick(&found, Some(hindi.clone()), "A", 215., 215., &[], "hi");
        assert_eq!((p.kind, p.guide.as_str()), ("word-synced lyrics", ""));
        assert_eq!(pick(&found, None, "A", 215., 215., &[], "hi").kind, "no lyrics found");
        // the song's language not said, or English: the English stay
        assert_eq!((pick(&found, None, "A", 215., 215., &[], "").kind, pick(&found, None, "A", 215., 215., &[], "en").kind), ("synced lyrics", "synced lyrics"));
        // Marathi's songs are sung in Hindi's words too
        assert_eq!(pick(&Found { raw: hindi.raw, ..found }, None, "A", 215., 215., &[], "mr").kind, "synced lyrics");
    }

    #[test]
    fn the_music_pages_lyrics_are_read_as_endverse_reads_them() {
        // (the music app's answer: its timed lines — a "♪" and an empty one left out — and the credit under them)
        let j = json!({ "contents": { "sectionListRenderer": { "contents": [{ "musicDescriptionShelfRenderer": { "description": { "runs": [{ "text": "Wires humming" }] }, "footer": { "runs": [{ "text": "Source: LyricFind" }] } } }] } },
            "elementRenderer": { "timedLyricsModel": { "lyricsData": { "timedLyricsData": [
                { "lyricLine": "Wires  humming in the dark", "cueRange": { "startTimeMilliseconds": "5000", "endTimeMilliseconds": "8900" } },
                { "lyricLine": "♪", "cueRange": { "startTimeMilliseconds": "9000", "endTimeMilliseconds": "12000" } },
                { "lyricLine": "", "cueRange": { "startTimeMilliseconds": "12000", "endTimeMilliseconds": "13000" } },
                { "lyricLine": "Every signal finds its mark", "cueRange": { "startTimeMilliseconds": "73250", "endTimeMilliseconds": "76000" } },
                { "lyricLine": "no cue" } ] } } } });
        let l = listed_of(&j);
        assert_eq!((l.lines.len(), l.source.as_str()), (2, "LyricFind"));
        assert_eq!(lrc_of(&l.lines), "[00:05.00]Wires humming in the dark\n[01:13.25]Every signal finds its mark");
        // (the web app's answer: the plain words only)
        let p = listed_of(&json!({ "a": [{ "musicDescriptionShelfRenderer": { "description": { "runs": [{ "text": "One\n" }, { "text": "Two" }] } } }, { "text": "Source: Musixmatch" }] }));
        assert_eq!(p, Listed { lines: vec![], plain: "One\nTwo".into(), source: "Musixmatch".into() });
        assert_eq!(listed_of(&json!({ "contents": {} })), Listed::default());
        assert_eq!(for_video("not an id"), Ok(Listed::default()));
        // the twin: another "- Topic" upload of the same name and channel, at the length that plays
        let up = |id: &str, ch: &str, title: &str, dur: f64| Yt { id: id.into(), channel: ch.into(), title: title.into(), dur, ..Default::default() };
        let list = [up("a", "Them - Topic", "Song", 200.), up("b", "Them - Topic", "Song (Live)", 200.), up("c", "Them - Topic", "Song", 203.), up("d", "Them - Topic", "Song", 200.8)];
        assert_eq!(twin_of(&list[0], &list, 200.).map(|x| x.id.as_str()), Some("d"));
        assert!(twin_of(&up("a", "Them", "Song", 200.), &list, 200.).is_none());
    }

    #[test]
    fn theirs_are_weighed_against_ours_as_the_page_weighs_them() {
        let lines = |sh: f64| vec![(5. + sh, 0., "walking down the road again".to_string()), (9. + sh, 0., "nothing more to say tonight".to_string()), (13. + sh, 0., "under silver skies we go".to_string())];
        let theirs = Listed { lines: lines(2.), plain: String::new(), source: "LyricFind".into() };
        let topic = Yt { id: "v".into(), channel: "The Testers - Topic".into(), dur: 219., ..Default::default() };
        let ours = |raw: &str| Pick { raw: raw.into(), kind: "synced lyrics", src: "ours".into(), dur: 215.2, ..Default::default() };
        // none of ours: theirs, with who provides them
        let p = with_listed(Pick::default(), &theirs, Some(&topic), "");
        assert_eq!((p.src.as_str(), p.credit.as_str(), p.kind, p.dur), ("YouTube Music", "LyricFind", "synced lyrics", 219.));
        // ours timed, the same words: ours stay, lined up to theirs on the label's upload — not on a music video
        let lrc = lrc_of(&lines(0.));
        let p = with_listed(ours(&lrc), &theirs, Some(&topic), "");
        assert_eq!((p.src.as_str(), p.refs.len(), p.credit.as_str()), ("ours", 3, ""));
        assert!(with_listed(ours(&lrc), &theirs, Some(&Yt { channel: "TheTestersVEVO".into(), ..topic.clone() }), "").refs.is_empty());
        // ours plain: their timed ones; ours another song's words: theirs
        assert_eq!(with_listed(ours("walking down the road again\nnothing more to say tonight\nunder silver skies we go"), &theirs, Some(&topic), "").src, "YouTube Music");
        assert_eq!(with_listed(ours("[00:01.00] completely different words here\n[00:04.00] and more of them again"), &theirs, Some(&topic), "").src, "YouTube Music");
        // theirs plain, ours timed: ours, as they are; nothing of theirs: ours
        let plain = Listed { lines: vec![], plain: "walking down the road again\nnothing more to say tonight".into(), source: String::new() };
        assert_eq!(with_listed(ours(&lrc), &plain, Some(&topic), "").refs.len(), 0);
        assert_eq!(with_listed(ours(&lrc), &Listed::default(), Some(&topic), "").raw, lrc);
        // the length that plays: asked again only when the lyrics are timed more than 2 s off it — and not with the very
        // length asked with; the closer answer taken
        let f = |dur: f64| Found { raw: "x".into(), dur, kind: "synced lyrics", ..Default::default() };
        assert_eq!(for_length(f(215.), 215., 230., || f(229.)).dur, 229.);
        assert_eq!(for_length(f(215.), 215., 230., || f(250.)).dur, 215.);
        assert_eq!(for_length(f(215.), 215., 230., || Found::none("no lyrics found")).dur, 215.);
        assert_eq!(for_length(f(228.5), 215., 230., || unreachable!()).dur, 228.5);
        assert_eq!(for_length(f(211.), 215., 215.2, || unreachable!()).dur, 211.);
        assert_eq!(for_length(f(215.), 215., 0., || unreachable!()).dur, 215.);
        // word timing at another length than what plays: the database's lyrics instead
        let w = Timed { raw: "[1000,2000](1000,300,0)walking (1300,300,0)down".into(), dur: 215., src: "w".into(), yrc: true, amll: false, extra: String::new() };
        let db = Found { raw: lrc.clone(), dur: 230., exact: true, kind: "synced lyrics", ..Default::default() };
        assert_eq!(pick(&db, Some(w.clone()), "A", 215., 230., &[], "").kind, "synced lyrics");
        assert_eq!(pick(&db, Some(w), "A", 215., 0., &[], "").kind, "word-synced lyrics");
    }

    // Lyrics of brackets alone — a MB of "[" or "<", nothing closing them — are read at once (each looked for its closing
    // one to the end: hours), the timing still taken out as before; and times past the largest number stay the largest
    // (they wrapped round)
    #[test]
    fn bracket_only_lyrics_are_read_at_once() {
        let t = std::time::Instant::now();
        for c in ["[", "<"] {
            let s = c.repeat(1 << 20);
            assert!(untimed(&s) == s, "{c}");
        }
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
        assert_eq!(untimed("a [x] b <y> c (1,2) d (1,2,0)e [f"), "a   b   c   d  e [f");
        let ttml = r#"<tt><body><div><p begin="-1s" end="99999999999999999999s"><span begin="-1s" end="99999999999999999999s">a</span></p></div></body></tt>"#;
        assert_eq!(ttml_to_yrc(ttml).0, "[-1000,9223372036854775807](-1000,9223372036854775807,0)a");
        assert_eq!(krc_to_yrc("[18446744073709551615,5]<5,5,0>a"), "[18446744073709551615,5](18446744073709551615,5,0)a");
    }
}
