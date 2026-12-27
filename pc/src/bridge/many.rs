// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The uploads of the imported lists' songs, found with few requests (bridge.rs's lookups). Every answer YouTube Music
// gives is checked against every song still waiting, and each request is the one that should answer for the most of them:
//   a song searched by its name: that song, now and then two — and its artist's page, linked in its row;
//   the radio of a song found: 50 songs that go with it, 6 of a real list's on average, and its next pages;
//   an artist's page, then the list its "Top songs" lead to: a hundred of their songs, nine in ten of those a list has.
// (Measured on a real public list, 26 Dec 2026: 131 of its 392 songs with 56 requests, where their names took 131.)
// How often YouTube is asked is net.rs's to say (in_turn: 260 requests in any hour, of any kind).
//
// What's read here is read for matches alone: nothing of a radio or an artist's list goes into the library or the queue.
// An answer that's empty, or in a shape not known, finds nothing, and nobody's told of it.
use super::{first_artist, fits_song, own_of, song_key};
use crate::model::Track;
use crate::search::{self, clean, runs, walk, words, Yt};
use crate::{flow, net, uploads};
use serde_json::{json, Value};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::time::Instant;

const LEAST: usize = 3; // (an artist's songs waiting, for their page and list to be asked for)
const SHARE: f64 = 0.45; // (songs those two requests find, each, for every song of the artist's waiting)
const GOOD: f64 = 1.5; // (songs a radio must bring, as they've gone lately, to go before a song's name)
// (whose songs aren't one artist's: no page of theirs asked for, and their songs last)
const NOBODY: &[&str] = &["", "various artists", "various"];

/// A request to YouTube Music.
#[derive(Clone, Debug, PartialEq)]
enum Ask {
    /// A song by its name: its id, the words.
    Song(String, String),
    /// The radio of a song found (its upload), and a radio's next page (its token).
    Radio(String),
    More(String),
    /// An artist's page, and the list of their songs it leads to: whose (first_artist's name), its address.
    Page(String, String),
    List(String, String),
}

impl Ask {
    // what it's known by, so nothing is asked twice in a run
    fn key(&self) -> &str {
        match self {
            Ask::Song(k, _) | Ask::Radio(k) | Ask::More(k) | Ask::Page(_, k) | Ask::List(_, k) => k,
        }
    }

    fn named(t: &Track) -> Self {
        Ask::Song(t.id.clone(), format!("{} {}", t.artist, clean(&t.title)).trim().to_string())
    }

    fn send(&self) -> Result<Value, String> {
        let (path, mut body) = match self {
            Ask::Song(_, q) => ("search", json!({ "query": q, "params": search::SONGS })),
            Ask::Radio(v) => ("next", json!({ "videoId": v, "playlistId": format!("RDAMVM{v}"), "isAudioOnly": true })),
            Ask::More(t) => ("next", json!({ "continuation": t })),
            Ask::Page(_, b) | Ask::List(_, b) => ("browse", json!({ "browseId": b })),
        };
        body["context"] = search::web_music();
        body["context"]["client"]["gl"] = search::country().into(); // (what plays in the person's own country)
        search::answered(search::ytm_post(path, body)?)
    }
}

// ---------- an answer, read ----------

#[derive(Default, Debug)]
struct Answer {
    /// Its songs, each with whether it's the label's own upload (YouTube Music's ATV).
    rows: Vec<(Yt, bool)>,
    /// The artists' pages it links, by the names on the links.
    pages: Vec<(String, String)>,
    /// A radio's next page; an artist's page: the list its "Top songs" lead to.
    next: Option<String>,
    /// A search's own word that there's nothing by that name ("No results found").
    no: bool,
}

fn read(j: &Value) -> Answer {
    let yt = |c: crate::radio::Cand| (Yt { id: c.id, title: c.title, artist: c.artist, album: c.album, dur: c.dur, art: c.art, ..Default::default() }, c.kind == "ATV");
    let mut a = Answer { rows: crate::radio::read_radio(j, "").0.into_iter().map(yt).collect(), ..Default::default() };
    walk(j, &mut |o| {
        a.no |= o.contains_key("messageRenderer");
        a.rows.extend(o.get("musicResponsiveListItemRenderer").and_then(row));
        if let (Some(name), Some(to)) = (o.get("text").and_then(Value::as_str), o.get("navigationEndpoint").map(|e| &e["browseEndpoint"])) {
            // (its "Live performances" lead to a page too, and a listener's of the same name isn't the artist's)
            let kind = to["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"].as_str();
            if let Some(id) = to["browseId"].as_str().filter(|id| id.starts_with("UC") && kind.is_none_or(|k| k == "MUSIC_PAGE_TYPE_ARTIST")) {
                a.pages.push((name.to_string(), id.to_string()));
            }
        }
        if a.next.is_none() {
            let list = o.get("musicShelfRenderer").and_then(|s| s["bottomEndpoint"]["browseEndpoint"]["browseId"].as_str()).filter(|b| b.starts_with("VL"));
            a.next = o.get("nextRadioContinuationData").and_then(|c| c["continuation"].as_str()).or(list).map(str::to_string);
        }
        true
    });
    a
}

// a song of a search's, or of an artist's list. Its length: the last of the line under its name — an album can be called
// "4:44" —, or in a column of its own at the end (a list's, whose third is its plays and fourth its album). None with no
// length (an artist's page's five), nor one closed to this country (greyed out).
fn row(r: &Value) -> Option<(Yt, bool)> {
    let text = |i: usize| &r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"];
    let (line, fixed) = (runs(text(1)), runs(&r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]));
    let len = line.split(" • ").chain([fixed.as_str()]).filter(|x| x.contains(':') && x.chars().all(|c| c.is_ascii_digit() || c == ':')).last()?;
    if r["musicItemRendererDisplayPolicy"].as_str().is_some_and(|p| p.ends_with("GREY_OUT")) {
        return None;
    }
    let album = (1..4).find_map(|i| text(i)["runs"].as_array()?.iter().find(|x| x["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str().is_some_and(|b| b.starts_with("MPRE")))?["text"].as_str());
    let art = r["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|t| t["url"].as_str()).map(|u| search::art_url(u, 544)).unwrap_or_default();
    let kind = text(0)["runs"][0]["navigationEndpoint"]["watchEndpoint"]["watchEndpointMusicSupportedConfigs"]["watchEndpointMusicConfig"]["musicVideoType"].as_str().unwrap_or("");
    let up = Yt { id: r["playlistItemData"]["videoId"].as_str()?.into(), title: runs(text(0)), artist: line.split(" • ").next().unwrap_or("").into(), album: album.unwrap_or("").into(), dur: search::secs(len), art, ..Default::default() };
    Some((up, kind.ends_with("_ATV")))
}

// a name's words, what's round it left out (clean): the songs waiting are known by them
fn name_of(title: &str) -> String {
    words(&clean(title)).join(" ")
}

// Of the rows that are the song (fits_song), the very one: another mix, a mono one or a later version only where nothing
// plainer is ("Jeremy", not "Jeremy (Brendan O'Brien Mix)") — the fewest words in one name and not in the other, a
// remaster's year, "Album Version", who else sings and the film it's from aside; then the nearest in length, more than 2 s
// apart; then the very name ("Rain", not "Rain (Album Version)"); then YouTube's own order.
fn best<'a>(rows: impl Iterator<Item = &'a Yt>, s: &Track) -> Option<&'a Yt> {
    let own = |t: &str| {
        let mut t = t.to_lowercase();
        // (up to the bracket's end or the next dash: a remix's name after them is the song's)
        for p in ["(feat", "[feat", "(ft", "[ft", " feat. ", " feat ", " ft. ", " ft ", " featuring ", "(from ", "[from ", "- from "] {
            if let Some(i) = t.find(p) {
                let r = &t[i + 1..];
                let end: &[char] = if p.starts_with(['(', '[']) { &[')', ']'] } else { &[')', ']', '(', '['] };
                let n = r.find(end).into_iter().chain(r.find(" - ")).min().map_or(t.len(), |n| i + 1 + n);
                t.replace_range(i..n, " ");
            }
        }
        words(&t).into_iter().filter(|w| !w.starts_with("remaster") && !matches!(w.as_str(), "album" | "original" | "single" | "version") && !(w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit()))).collect::<HashSet<_>>()
    };
    let all = |t: &str| words(t).into_iter().collect::<HashSet<_>>();
    let (mine, name) = (own(&s.title), all(&s.title));
    let off = |u: &Yt| (own(&u.title).symmetric_difference(&mine).count(), if u.dur == 0. || s.dur == 0. { 0 } else { (u.dur - s.dur).abs() as u32 / 3 }, all(&u.title).symmetric_difference(&name).count());
    rows.filter(|u| fits_song(&u.title, &u.artist, u.dur, s)).min_by_key(|u| off(u))
}

// ---------- what to ask next ----------

/// What the lookups know in this run: the songs waiting, the artists' pages met, what has been asked and what's to come.
pub struct Plan {
    /// The songs waiting (None: found since), as they were given; by their ids, by their names' words (name_of) and by
    /// their first artists.
    songs: Vec<Option<Track>>,
    at: HashMap<String, usize>,
    name: HashMap<String, Vec<usize>>,
    whose: HashMap<String, Vec<usize>>,
    /// On the screen or playing next, the latest last; those of them there's no need to ask for; and whether the others
    /// are looked up yet.
    first: Vec<String>,
    over: Vec<String>,
    all: bool,
    /// Asked in this run, by its key; on its way, by its key, and whose it is.
    asked: HashSet<String>,
    busy: HashMap<String, String>,
    /// The songs just answered for, and when: the app may still count them as waiting, their answer not read there yet.
    just: HashMap<String, Instant>,
    /// Artists' pages by their names, as they were met (two artists can have one name: the first three); those whose
    /// list was read.
    pages: HashMap<String, Vec<String>>,
    done: HashSet<String>,
    lists: VecDeque<(String, String)>,
    /// Radios' next pages, the songs found (whose radios may come), and how many songs a radio has brought lately.
    more: Vec<String>,
    seeds: Vec<String>,
    luck: f64,
}

impl Default for Plan {
    fn default() -> Self {
        Self { songs: Vec::new(), at: HashMap::new(), name: HashMap::new(), whose: HashMap::new(), first: Vec::new(), over: Vec::new(), all: false, asked: HashSet::new(), busy: HashMap::new(), just: HashMap::new(), pages: HashMap::new(), done: HashSet::new(), lists: VecDeque::new(), more: Vec::new(), seeds: Vec::new(), luck: 2. }
    }
}

/// What the app tells the lookups with each.
#[derive(Default)]
pub struct News {
    /// The songs waiting, when they've changed (their ids, names, artists and lengths), each with whether it's to be
    /// looked for by its name — not one YouTube Music is known not to have.
    pub songs: Option<Vec<(Track, bool)>>,
    /// The library's songs found already, told with those: one waiting that's among them is found there, with nothing asked.
    pub have: Vec<Track>,
    /// Those on the screen or playing next, the latest last; and whether the others are looked up too.
    pub first: Vec<Track>,
    pub all: bool,
}

/// What one lookup brought: the songs found, by their ids; the one looked for by its name that YouTube Music hasn't;
/// those of the app's `first` with no more to ask for; how many are still to look for; how it went.
#[derive(Debug)]
pub struct Got {
    pub found: Vec<(String, Track)>,
    pub none: Option<String>,
    pub over: Vec<String>,
    pub left: usize,
    pub how: How,
}

#[derive(Debug, PartialEq)]
pub enum How {
    Asked,
    /// Nothing to ask now: all looked up, or what's left waits for an answer on its way.
    Nothing,
    /// Not yet: in how many seconds to see again.
    Later(f64),
    /// No answer, or one with nothing in it: why.
    Failed(String),
}

impl Plan {
    fn news(&mut self, n: News) -> Vec<(String, Track)> {
        let mut own = Vec::new();
        if let Some(list) = n.songs {
            (self.songs, self.at, self.name, self.whose) = Default::default();
            let mut by: HashMap<String, Vec<&Track>> = HashMap::new();
            for t in &n.have {
                by.entry(song_key(&t.title, &t.artist)).or_default().push(t);
            }
            for (t, ask) in list {
                if let Some(m) = by.get(&song_key(&t.title, &t.artist)).and_then(|l| own_of(l.iter().copied(), &t)) {
                    own.push((t.id, m.clone()));
                    continue;
                }
                if !ask || self.just.get(&t.id).is_some_and(|at| at.elapsed().as_secs() < 3) {
                    self.asked.insert(t.id.clone());
                } else if !self.busy.contains_key(&t.id) {
                    self.asked.remove(&t.id); // (imported again: looked for anew)
                }
                self.add(t);
            }
        }
        self.first = n.first.iter().map(|t| t.id.clone()).collect();
        for t in n.first {
            if !self.at.contains_key(&t.id) {
                self.add(t); // (in the library since the others were told)
            }
        }
        self.all |= n.all;
        own
    }

    fn add(&mut self, t: Track) {
        let name = name_of(&t.title);
        if name.is_empty() {
            return; // (nothing in it to look for: "…")
        }
        let i = self.songs.len();
        self.name.entry(name).or_default().push(i);
        self.whose.entry(first_artist(&t.artist)).or_default().push(i);
        self.at.insert(t.id.clone(), i);
        self.songs.push(Some(t));
    }

    fn got(&mut self, found: Vec<(String, Track)>, none: Option<String>, how: How) -> Got {
        Got { found, none, over: std::mem::take(&mut self.over), left: self.left(), how }
    }

    // a song waiting that hasn't been asked for by its name
    fn waits(&self, i: usize) -> Option<&Track> {
        self.songs[i].as_ref().filter(|t| !self.asked.contains(&t.id))
    }
    fn left(&self) -> usize {
        self.at.values().filter(|i| self.waits(**i).is_some()).count()
    }

    /// The next request (None: nothing to ask now), marked as on its way.
    fn next(&mut self) -> Option<Ask> {
        let mut ask = self.pick()?;
        // (one that has its upload by now, found as it played: no need to)
        while let Ask::Song(id, _) = &ask {
            if uploads::known_for(&Track { id: id.clone(), ..Default::default() }, &[]).is_none() {
                break;
            }
            self.asked.insert(id.clone());
            ask = self.pick()?;
        }
        let whose = match &ask {
            Ask::Song(id, _) => self.at.get(id).and_then(|&i| self.songs[i].as_ref()).map(|t| first_artist(&t.artist)),
            Ask::Page(who, _) | Ask::List(who, _) => Some(who.clone()),
            _ => None,
        };
        self.asked.insert(ask.key().to_string());
        self.busy.insert(ask.key().to_string(), whose.unwrap_or_default());
        Some(ask)
    }

    fn pick(&mut self) -> Option<Ask> {
        // the songs on the screen or playing next: each by its name, the latest first
        while let Some(id) = self.first.pop() {
            if let Some(t) = self.at.get(&id).and_then(|&i| self.waits(i)) {
                return Some(Ask::named(t));
            }
            if !self.busy.contains_key(&id) {
                self.over.push(id);
            }
        }
        if !self.all {
            return None;
        }
        // each artist's songs still to look for: the most first
        let mut left: Vec<(usize, usize, &String)> = self.whose.iter().map(|(who, l)| (l.iter().filter(|i| self.waits(**i).is_some()).count(), l[0], who)).filter(|x| x.0 > 0).collect();
        if left.is_empty() {
            return None; // (none: no radio or list asked for them)
        }
        // an artist's list, its page just read
        if let Some((who, list)) = self.lists.pop_front() {
            return Some(Ask::List(who, list));
        }
        left.sort_unstable_by_key(|&(n, at, who)| (NOBODY.contains(&who.as_str()), Reverse(n), at));
        while self.seeds.last().is_some_and(|s| self.asked.contains(s)) {
            self.seeds.pop();
        }
        let radio = self.luck >= GOOD && !(self.more.is_empty() && self.seeds.is_empty());
        // the artist whose page and list should find more a request than a radio, or than a name
        let least = if radio { self.luck } else { 1. };
        let page = |who: &String| self.pages.get(who).filter(|_| !self.done.contains(who) && !NOBODY.contains(&who.as_str()))?.iter().find(|p| !self.asked.contains(*p)).cloned();
        if let Some((who, page)) = left.iter().take_while(|x| x.0 >= LEAST && x.0 as f64 * SHARE >= least).find_map(|x| Some((x.2.clone(), page(x.2)?))) {
            self.done.insert(who.clone());
            return Some(Ask::Page(who, page));
        }
        // a radio's next page, or the latest song found's radio
        if radio {
            return self.more.pop().map(Ask::More).or_else(|| self.seeds.pop().map(Ask::Radio));
        }
        // a song by its name, of the artist with the most (none of theirs on its way: its answer may have them all)
        let next = left.iter().filter(|x| !self.busy.values().any(|b| b == x.2)).find_map(|x| self.whose[x.2].iter().find_map(|&i| self.waits(i)));
        next.map(Ask::named)
    }

    /// A request that wasn't sent, or wasn't answered: to be asked again.
    fn back(&mut self, ask: Ask) {
        self.asked.remove(ask.key());
        self.busy.remove(ask.key());
        match ask {
            Ask::Song(..) => {}
            Ask::Radio(id) => self.seeds.push(id),
            Ask::More(t) => self.more.push(t),
            Ask::Page(who, _) => {
                self.done.remove(&who);
            }
            Ask::List(who, list) => self.lists.push_front((who, list)),
        }
    }

    /// An answer read: the waiting songs it has — each the best of its rows (best) by that very name and that artist (one
    /// more or one less word and it's another song: "Love Me", "Love Me Tender"), the label's own alone from a radio or an
    /// artist's list —, and the one looked for by its name that isn't there. (An answer with no songs in it says nothing
    /// of that, unless in so many words: it may have changed its shape.)
    fn took(&mut self, ask: &Ask, a: Answer) -> (Vec<(String, Track)>, Option<String>) {
        self.busy.remove(ask.key());
        for (name, id) in a.pages {
            let l = self.pages.entry(first_artist(&name)).or_default();
            if l.len() < 3 && !l.contains(&id) {
                l.push(id);
            }
        }
        let by_name = matches!(ask, Ask::Song(..));
        let mut found = Vec::new();
        let rows: Vec<(String, &Yt)> = a.rows.iter().filter(|r| by_name || r.1).map(|r| (name_of(&r.0.title), &r.0)).collect();
        for (name, _) in &rows {
            for &i in self.name.get(name).into_iter().flatten() {
                // (one with no artist's name could be anybody's: by its own search alone, below)
                let up = self.songs[i].as_ref().filter(|s| !first_artist(&s.artist).is_empty()).and_then(|s| best(rows.iter().filter(|r| r.0 == *name).map(|r| r.1), s));
                if let Some(up) = up {
                    found.extend(self.songs[i].take().map(|s| (s.id, search::ytm_track(up))));
                }
            }
        }
        // (the one looked for by its name: by that very name, else as near as fits_song lets it be; else a pasted list's
        // "Song - Artist", its two halves the other way round)
        if let Ask::Song(id, _) = ask {
            if let Some((i, s)) = self.at.get(id).and_then(|&i| Some((i, self.songs[i].as_ref()?))) {
                let turned = Track { title: s.artist.clone(), artist: s.title.clone(), ..s.clone() };
                let one = |s: &Track, very: bool| best(a.rows.iter().map(|r| &r.0).filter(|u| !very || name_of(&u.title) == name_of(&s.title)), s);
                if let Some(up) = one(s, true).or_else(|| one(s, false)).or_else(|| one(&turned, true)) {
                    found.push((id.clone(), search::ytm_track(up)));
                    self.songs[i] = None;
                }
            }
        }
        self.seeds.extend(found.iter().map(|f| f.1.yt.clone()));
        let (k, mut none) = (found.len(), None);
        match ask {
            Ask::Song(id, _) => {
                self.over.push(id.clone());
                // (its radio may bring as many as radios did at first — fewer once most of the songs are found: with two
                // in five of them left or more it's 2, as the plan has it, and at the end their names take fewer requests)
                if k > 0 {
                    self.luck = (5. * self.left() as f64 / self.at.len() as f64).min(2.);
                }
                none = self.at.get(id).filter(|&&i| (a.no || !a.rows.is_empty()) && self.songs[i].is_some()).map(|_| id.clone());
            }
            Ask::Radio(_) | Ask::More(_) => {
                self.luck = (self.luck + k as f64) / 2.;
                self.more.extend(a.next.filter(|t| k >= 2 && !self.asked.contains(t)));
            }
            // (no list on it, or none of theirs in it: another artist's of the same name, if one is known)
            Ask::Page(who, _) => match a.next.filter(|l| !self.asked.contains(l)) {
                Some(l) => self.lists.push_back((who.clone(), l)),
                None => {
                    self.done.remove(who);
                }
            },
            Ask::List(who, _) => {
                if k == 0 {
                    self.done.remove(who);
                }
            }
        }
        self.just.retain(|_, at| at.elapsed().as_secs() < 3);
        self.just.extend(found.iter().map(|f| &f.0).chain(&none).map(|id| (id.clone(), Instant::now())));
        (found, none)
    }
}

/// One lookup, on a thread of its own: the next request picked, asked in its turn, its answer read.
pub fn one(plan: &Mutex<Plan>, news: News) -> Got {
    step(plan, news, |a| net::in_turn(|| a.send()))
}

fn step(plan: &Mutex<Plan>, news: News, ask: impl FnOnce(&Ask) -> Result<Result<Value, String>, f64>) -> Got {
    let plan = || plan.lock().unwrap_or_else(|e| e.into_inner());
    let a = {
        let mut p = plan();
        let own = p.news(news);
        if !own.is_empty() {
            return p.got(own, None, How::Later(0.));
        }
        match p.next() {
            Some(a) => a,
            None => return p.got(Vec::new(), None, How::Nothing),
        }
    };
    let r = match ask(&a) {
        Ok(Ok(j)) => Ok(read(&j)),
        Ok(Err(e)) if flow::kind(&e) == "shape" => Ok(Answer::default()), // (an answer that isn't one)
        Ok(Err(e)) => Err(How::Failed(e)),
        Err(wait) => Err(How::Later(wait)),
    };
    let mut p = plan();
    match r {
        Ok(x) => {
            // (nothing in it at all: not asked for again in this run; several of those in a row, and the app waits a while)
            let how = if x.rows.is_empty() && x.pages.is_empty() && x.next.is_none() && !x.no { How::Failed("shape: nothing in it".into()) } else { How::Asked };
            let (found, none) = p.took(&a, x);
            p.got(found, none, how)
        }
        Err(how) => {
            p.back(a);
            p.got(Vec::new(), None, how)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---------- YouTube Music's answers, in the shapes it gives (26 Dec 2026), of made-up songs ----------

    struct S {
        id: String,
        title: String,
        artist: String,
        page: String,
        dur: u32,
    }
    fn len(s: &S) -> String {
        format!("{}:{:02}", s.dur / 60, s.dur % 60)
    }
    fn linked(text: &str, page: &str, kind: &str) -> Value {
        json!({ "text": text, "navigationEndpoint": { "browseEndpoint": { "browseId": page, "browseEndpointContextSupportedConfigs": { "browseEndpointContextMusicConfig": { "pageType": format!("MUSIC_PAGE_TYPE_{kind}") } } } } })
    }
    fn dot() -> Value {
        json!({ "text": " • " })
    }
    fn thumb() -> Value {
        json!({ "thumbnails": [{ "url": "https://yt3.googleusercontent.com/x=w60-h60-l90-rj" }, { "url": "https://yt3.googleusercontent.com/x=w120-h120-l90-rj" }] })
    }
    fn item(s: &S, kind: &str, cols: Vec<Vec<Value>>, fixed: Option<String>) -> Value {
        let watch = json!({ "watchEndpoint": { "videoId": s.id, "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": format!("MUSIC_VIDEO_TYPE_{kind}") } } } });
        let cols: Vec<Value> = std::iter::once(vec![json!({ "text": s.title, "navigationEndpoint": watch })]).chain(cols).map(|r| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": r } } })).collect();
        let mut r = json!({ "playlistItemData": { "videoId": s.id }, "thumbnail": { "musicThumbnailRenderer": { "thumbnail": thumb() } }, "flexColumns": cols });
        if let Some(l) = fixed {
            r["fixedColumns"] = json!([{ "musicResponsiveListItemFixedColumnRenderer": { "text": { "runs": [{ "text": l }] } } }]);
        }
        json!({ "musicResponsiveListItemRenderer": r })
    }
    fn who(s: &S) -> Value {
        if s.page.is_empty() { json!({ "text": s.artist }) } else { linked(&s.artist, &s.page, "ARTIST") }
    }
    fn searched(l: &[&S]) -> Value {
        let rows: Vec<Value> = l.iter().map(|s| item(s, "ATV", vec![vec![who(s), dot(), linked("Its Album", "MPREb_x", "ALBUM"), dot(), json!({ "text": len(s) })], vec![json!({ "text": "3M plays" })]], None)).collect();
        json!({ "contents": { "tabbedSearchResultsRenderer": { "tabs": [{ "tabRenderer": { "content": { "sectionListRenderer": { "contents": [{ "musicShelfRenderer": { "contents": rows } }] } } } }] } } })
    }
    fn listed(l: &[&S], kind: &str) -> Value {
        let rows: Vec<Value> = l.iter().map(|s| item(s, kind, vec![vec![who(s)], vec![json!({ "text": "616M plays" })], vec![linked("Its Album", "MPREb_x", "ALBUM")]], Some(len(s)))).collect();
        json!({ "contents": { "twoColumnBrowseResultsRenderer": { "secondaryContents": { "sectionListRenderer": { "contents": [{ "musicPlaylistShelfRenderer": { "contents": rows } }] } } } } })
    }
    fn paged(name: &str, top: &[&S], list: &str) -> Value {
        let rows: Vec<Value> = top.iter().map(|s| item(s, "ATV", vec![vec![who(s)], vec![json!({ "text": "616M plays" })]], None)).collect();
        let to = json!({ "browseEndpoint": { "browseId": list, "browseEndpointContextSupportedConfigs": { "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_PLAYLIST" } } } });
        let mut shelf = json!({ "title": { "runs": [{ "text": "Top songs", "navigationEndpoint": to }] }, "contents": rows });
        if !list.is_empty() {
            shelf["bottomEndpoint"] = to;
        }
        let like = json!({ "musicCarouselShelfRenderer": { "contents": [{ "musicTwoRowItemRenderer": { "title": { "runs": [linked("Somebody Alike", "UCalike", "ARTIST")] } } }, { "x": { "runs": [linked(name, "UClistener", "USER_CHANNEL")] } }] } });
        json!({ "header": { "musicImmersiveHeaderRenderer": { "title": { "runs": [{ "text": name }] } } }, "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": { "content": { "sectionListRenderer": { "contents": [{ "musicShelfRenderer": shelf }, like] } } } }] } } })
    }
    fn radioed(l: &[&S], kind: &str, next: &str) -> Value {
        let rows: Vec<Value> = l.iter().map(|s| json!({ "playlistPanelVideoRenderer": { "title": { "runs": [{ "text": s.title }] }, "longBylineText": { "runs": [who(s), dot(), linked("Its Album", "MPREb_x", "ALBUM"), dot(), { "text": "1987" }] }, "lengthText": { "runs": [{ "text": len(s) }] }, "thumbnail": thumb(), "videoId": s.id,
            "navigationEndpoint": { "watchEndpoint": { "watchEndpointMusicSupportedConfigs": { "watchEndpointMusicConfig": { "musicVideoType": format!("MUSIC_VIDEO_TYPE_{kind}") } } } } } })).collect();
        json!({ "continuationContents": { "playlistPanelContinuation": { "contents": rows, "continuations": [{ "nextRadioContinuationData": { "continuation": next } }] } } })
    }

    fn s(id: &str, title: &str, artist: &str, page: &str, dur: u32) -> S {
        S { id: id.into(), title: title.into(), artist: artist.into(), page: page.into(), dur }
    }
    fn t(id: &str, title: &str, artist: &str, dur: f64) -> Track {
        Track { id: format!("q:{id}"), title: title.into(), artist: artist.into(), dur, ..Default::default() }
    }
    fn told(list: &[Track]) -> News {
        News { songs: Some(list.iter().map(|t| (t.clone(), true)).collect()), all: true, ..Default::default() }
    }
    fn plan(list: &[Track]) -> Plan {
        let mut p = Plan::default();
        p.news(told(list));
        p
    }
    fn ids(f: &[(String, Track)]) -> Vec<(&str, &str)> {
        f.iter().map(|(id, t)| (id.as_str(), t.yt.as_str())).collect()
    }

    // a song found for one list is found again for another, by the name another service has for it, with nothing asked; its
    // live take isn't it
    #[test]
    fn a_song_the_library_has_is_found_there() {
        let up = Track { id: "yt:upload00001".into(), yt: "upload00001".into(), ..t("", "Harbour", "Neon & Son", 201.) };
        let news = News { have: vec![up], ..told(&[t("a", "Harbour", "Neon & Son", 200.), t("b", "Harbour (Live)", "Neon & Son", 200.)]) };
        let g = step(&Mutex::new(Plan::default()), news, |a| panic!("asked {a:?}"));
        assert_eq!((ids(&g.found), g.left, g.how), (vec![("q:a", "upload00001")], 1, How::Later(0.)));
    }

    // the song itself, not another mix of it in the same answer, wherever that stands (a real list's, 26 Dec: "Jeremy
    // (Brendan O'Brien Mix)", and the 2022 take of "November Rain"); the mix where the list names it, or nothing else is there
    #[test]
    fn the_plain_song_before_another_mix() {
        let all = [
            s("jeremy_mix1", "Jeremy (Brendan O'Brien Mix)", "The Testers", "UCtesters", 318),
            s("jeremy_mono", "Jeremy (Mono)", "The Testers", "UCtesters", 318),
            s("jeremy_long", "Jeremy", "The Testers", "UCtesters", 325),
            s("jeremy_own1", "Jeremy (2009 Remaster) [feat. Ana]", "The Testers", "UCtesters", 319),
            s("onlymix0001", "Harbour (Night Mix)", "The Testers", "UCtesters", 200),
            s("rain_album1", "Rain (Album Version)", "The Testers", "UCtesters", 200),
            s("rain_demo01", "Rain (Demo)", "The Testers", "UCtesters", 200),
            s("tere_film01", "Tere (From \"Darr\")", "The Testers", "UCtesters", 200),
            s("tere_jhank1", "Tere (Jhankar)", "The Testers", "UCtesters", 200),
            s("closer_r3h1", "Closer (R3HAB Remix) [feat. Ana]", "The Testers", "UCtesters", 200),
            s("closer_tmas", "Closer (feat. Ana) [T-Mass Remix]", "The Testers", "UCtesters", 200),
        ];
        let rows = || all.iter().collect::<Vec<_>>();
        let found = |t: Track| plan(&[t.clone()]).took(&Ask::named(&t), read(&searched(&rows()))).0.first().map(|f| f.1.yt.clone()).unwrap_or_default();
        assert_eq!(found(t("a", "Jeremy", "The Testers", 319.)), "jeremy_own1");
        assert_eq!(found(t("b", "Jeremy - 2009 Remaster", "The Testers", 0.)), "jeremy_long", "no length said: the first of the plain ones");
        assert_eq!(found(t("c", "Jeremy (Brendan O'Brien Mix)", "The Testers", 319.)), "jeremy_mix1");
        assert_eq!(found(t("d", "Harbour", "The Testers", 200.)), "onlymix0001");
        assert_eq!((found(t("e", "Rain", "The Testers", 200.)), found(t("f", "Tere", "The Testers", 200.))), ("rain_album1".into(), "tere_film01".into()));
        assert_eq!(found(t("g", "Closer (feat. Ana) - R3HAB Remix", "The Testers", 200.)), "closer_r3h1");
        assert_eq!(found(t("h", "Closer (feat. Ana) - T-Mass Remix", "The Testers", 200.)), "closer_tmas");
        assert_eq!(found(t("i", "Closer feat. Ana (T-Mass Remix)", "The Testers", 200.)), "closer_tmas", "a remix's name after a feat. with no bracket of its own");
        assert_eq!(found(t("j", "Tere (From \"Darr\")", "The Testers", 200.)), "tere_film01", "the film's own, where the list names the film");
        // (the same from a radio, where it's found by its name among the songs waiting)
        let l = [t("a", "Jeremy", "The Testers", 319.), t("d", "Harbour", "The Testers", 200.)];
        assert_eq!(ids(&plan(&l).took(&Ask::Radio("x".into()), read(&radioed(&rows(), "ATV", ""))).0), [("q:a", "jeremy_own1"), ("q:d", "onlymix0001")]);
    }

    #[test]
    fn the_four_answers_are_read() {
        let (a, b) = (s("upload00001", "4:44", "The Testers", "UCtesters", 285), s("upload00002", "Harbour (feat. Ana)", "Neon & Son", "UCneon", 3725));
        let x = read(&searched(&[&a, &b]));
        let up = Yt { id: "upload00001".into(), title: "4:44".into(), artist: "The Testers".into(), album: "Its Album".into(), dur: 285., art: "https://yt3.googleusercontent.com/x=w544-h544-l90-rj".into(), ..Default::default() };
        assert_eq!((format!("{:?}", x.rows[0]), x.rows[1].0.dur, x.rows.len()), (format!("{:?}", (up.clone(), true)), 3725., 2));
        assert_eq!(x.pages, [("The Testers".to_string(), "UCtesters".to_string()), ("Neon & Son".into(), "UCneon".into())]);
        // (a list's length is in a column of its own, its album in the fourth, its plays in the third)
        let x = read(&listed(&[&a], "ATV"));
        assert_eq!((format!("{:?}", x.rows), x.next), (format!("{:?}", [(up.clone(), true)]), None));
        assert!(!read(&listed(&[&a], "UGC")).rows[0].1);
        // (an artist's page: its list, the pages of artists alike, not a listener's of that name; its five songs have no length)
        let x = read(&paged("The Testers", &[&a, &b], "VLOLAK5uy_list"));
        assert_eq!((x.rows.len(), x.next.as_deref()), (0, Some("VLOLAK5uy_list")));
        assert!(x.pages.contains(&("Somebody Alike".into(), "UCalike".into())) && !x.pages.iter().any(|p| p.1 == "UClistener"));
        assert_eq!(read(&paged("The Testers", &[&a], "")).next, None);
        let x = read(&radioed(&[&a, &b], "ATV", "token"));
        assert_eq!((format!("{:?}", x.rows[0]), x.pages.len(), x.next.as_deref()), (format!("{:?}", (up, true)), 2, Some("token")));
        // (closed to this country: no song of it; nothing at all in what isn't an answer)
        let mut grey = searched(&[&a]);
        grey["contents"]["tabbedSearchResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0]["musicShelfRenderer"]["contents"][0]["musicResponsiveListItemRenderer"]["musicItemRendererDisplayPolicy"] = json!("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT");
        assert!(read(&grey).rows.is_empty());
        for bad in [json!(null), json!([]), json!({ "contents": "x" }), json!({ "musicResponsiveListItemRenderer": { "flexColumns": 5 } }), json!({ "nextRadioContinuationData": 1 })] {
            let x = read(&bad);
            assert!(x.rows.is_empty() && x.pages.is_empty() && x.next.is_none(), "{bad}");
        }
    }

    // every waiting song is checked against every row: each gets the one nearest its name, one upload serves two entries of the
    // same song, the names in any script; a radio's and a list's only when it's the label's own
    #[test]
    fn an_answer_is_checked_against_every_song() {
        let songs = [t("a", "Crystal Clear", "The Testers", 215.), t("b", "Crystal Clear - 2024 Remaster", "The Testers, Ana", 216.), t("c", "नया गीत", "परीक्षक", 275.), t("d", "Harbour", "Simon & Son", 200.), t("e", "…", "Nobody", 100.), t("f", "Crystal Clear (Live)", "The Testers", 215.)];
        let rows = [s("up1", "Crystal Clear (Album Version)", "The Testers", "UC1", 214), s("up2", "Crystal Clear", "The Testers", "UC1", 215), s("up3", "नया गीत", "परीक्षक", "UC2", 275), s("up4", "Harbour", "Simon & Son", "UC3", 203), s("up5", "Harbour", "Somebody", "UC4", 200)];
        let rows: Vec<&S> = rows.iter().collect();
        let mut p = plan(&songs);
        assert_eq!(p.left(), 5, "one with nothing in its name is never asked for");
        let (found, none) = p.took(&Ask::Radio("x".into()), read(&radioed(&rows, "ATV", "")));
        assert_eq!((ids(&found), none), (vec![("q:a", "up2"), ("q:b", "up2"), ("q:c", "up3"), ("q:d", "up4")], None));
        assert_eq!((found[0].1.id.as_str(), found[0].1.album.as_str(), p.left()), ("yt:up2", "Its Album", 1), "the live take isn't the studio's");
        let mut p = plan(&songs);
        assert!(p.took(&Ask::More("x".into()), read(&radioed(&rows, "OMV", ""))).0.is_empty() && p.took(&Ask::List("simon".into(), "VL".into()), read(&listed(&rows, "UGC"))).0.is_empty());
        assert_eq!(p.took(&Ask::List("simon".into(), "VL".into()), read(&listed(&rows, "ATV"))).0.len(), 4);
        assert_eq!(p.pages["simon"], ["UC3"], "an artist's page by the name the waiting songs are kept under");
    }

    // an answer read as another list comes in: the app, not told yet, has its songs waiting still — not asked for again
    #[test]
    fn what_was_just_answered_isnt_asked_again() {
        let songs = [t("a", "Harbour", "Neon & Son", 200.), t("b", "Tide", "Ana", 200.), t("c", "Alone", "Cy", 200.)];
        let mut p = plan(&songs);
        let up = [s("up1", "Harbour", "Neon & Son", "UC1", 200), s("up2", "Other", "Ana", "UC2", 90)];
        let by = |p: &mut Plan, id: &str, u| (p.next(), p.took(&Ask::Song(id.into(), String::new()), read(&searched(&[u]))));
        assert_eq!(ids(&by(&mut p, "q:a", &up[0]).1 .0), [("q:a", "up1")]);
        assert_eq!(by(&mut p, "q:b", &up[1]).1 .1.as_deref(), Some("q:b"));
        p.news(told(&songs));
        p.seeds.clear();
        assert_eq!((p.left(), p.next().map(|a| a.key().to_string()).as_deref(), p.next()), (1, Some("q:c"), None));
        // (imported again later on: looked for anew)
        p.just.clear();
        p.news(told(&songs[..2]));
        assert_eq!(p.left(), 2);
    }

    // a song is never put in place of another that's nearly called so: by that very name and artist from any answer; from
    // its own search the very name first, then one with more after it, and a list pasted "Song - Artist" the other way round
    #[test]
    fn a_near_name_is_another_song() {
        let songs = [t("a", "Love Me", "Ana", 163.), t("b", "I Can", "Nas", 0.), t("c", "Hello", "", 0.), t("d", "Ben Sol", "Night Lights", 0.)];
        let rows = [s("up1", "Love Me Tender", "Ana", "UC1", 161), s("up2", "I Can See", "Nas", "UC2", 200), s("up3", "I Can", "Johnny Nash", "UC3", 200), s("up4", "Hello", "Anybody", "UC4", 200), s("up5", "Hello, Goodbye", "Anybody", "UC4", 200), s("up6", "Night Lights", "Ben Sol", "UC5", 200)];
        let rows: Vec<&S> = rows.iter().collect();
        let mut p = plan(&songs);
        assert!(p.took(&Ask::Radio("x".into()), read(&radioed(&rows, "ATV", ""))).0.is_empty());
        let by = |p: &mut Plan, id: &str, l: &[&S]| p.took(&Ask::Song(id.into(), String::new()), read(&searched(l)));
        assert_eq!(ids(&by(&mut p, "q:c", &[rows[4], rows[3]]).0), [("q:c", "up4")], "the very name first, though it's lower down");
        assert_eq!(ids(&by(&mut p, "q:a", &rows).0), [("q:a", "up1")], "its own search has nothing nearer: as ever");
        assert_eq!(by(&mut p, "q:b", &rows[2..3]).1.as_deref(), Some("q:b"), "another artist, whose name only holds the letters");
        let (found, _) = by(&mut p, "q:d", &rows);
        assert_eq!((ids(&found), found[0].1.title.as_str(), found[0].1.artist.as_str()), (vec![("q:d", "up6")], "Night Lights", "Ben Sol"));
        assert_eq!(p.left(), 1, "only the other artist's is left");
    }

    // the order: the songs on the screen or next by name; then an artist's page and list, a radio and its pages, or the
    // next name, whichever should find the most
    #[test]
    fn the_next_request_is_the_one_for_the_most_songs() {
        let mut songs: Vec<Track> = (0..6).map(|i| t(&format!("a{i}"), &format!("Tide {i}"), "Ana", 200.)).collect();
        songs.extend((0..3).map(|i| t(&format!("b{i}"), &format!("Rain {i}"), "Ben & Co", 200.)));
        songs.extend((0..9).map(|i| t(&format!("v{i}"), &format!("Night {i}"), "Various Artists", 200.)));
        songs.push(t("c", "Alone", "Cy", 200.));
        let mut p = Plan::default();
        let first = [songs[18].clone(), t("new", "Newer", "Dee", 200.), songs[7].clone()].to_vec();
        p.news(News { first: first.clone(), all: false, ..told(&songs) });
        // (only what's on the screen till the others are let go: the latest first, one not known of too)
        assert_eq!((p.next(), p.next(), p.next()), (Some(Ask::Song("q:b1".into(), "Ben & Co Rain 1".into())), Some(Ask::Song("q:new".into(), "Dee Newer".into())), Some(Ask::Song("q:c".into(), "Cy Alone".into()))));
        p.news(News { first, ..Default::default() });
        assert_eq!((p.next(), p.over.len()), (None, 0), "all three on their way");
        assert!(p.took(&Ask::Song("q:new".into(), String::new()), read(&searched(&[&s("new", "Newer", "Dee", "UCdee", 200)]))).0.len() == 1 && p.over == ["q:new"], "and that one needs no more asking");
        p.seeds.clear();
        p.news(News { all: true, ..Default::default() });
        // (by name: the artist with the most first, and no second song of an artist's while one is on its way — the
        // songs of nobody in particular last)
        let ana = Ask::Song("q:a0".into(), "Ana Tide 0".into());
        assert_eq!((p.next(), p.next().map(|a| a.key().to_string())), (Some(ana.clone()), Some("q:v0".into())));
        // found, with its artist's page: 5 left, 2.25 a request, more than the radios' 2
        let up = s("tide0", "Tide 0", "Ana", "UCana", 200);
        assert_eq!(ids(&p.took(&ana, read(&searched(&[&up]))).0), [("q:a0", "tide0")]);
        let page = Ask::Page("ana".into(), "UCana".into());
        assert_eq!(p.next(), Some(page.clone()));
        // (its list isn't here yet: the song found's radio meanwhile, 2 being more than a name's 1)
        assert_eq!(p.next(), Some(Ask::Radio("tide0".into())));
        p.took(&page, read(&paged("Ana", &[&up], "VLana")));
        let list = Ask::List("ana".into(), "VLana".into());
        assert_eq!(p.next(), Some(list.clone()));
        // (three of them in the list, shorter than the artist's songs: the rest by name, never the list again)
        let l: Vec<S> = (1..4).map(|i| s(&format!("tide{i}"), &format!("Tide {i}"), "Ana", "UCana", 201)).collect();
        assert_eq!(p.took(&list, read(&listed(&l.iter().collect::<Vec<_>>(), "ATV"))).0.len(), 3);
        // the radio brought five: its next page; that one nothing: 1.75, and then the latest found's radio; nothing: by name
        let more: Vec<S> = (0..5).map(|i| s(&format!("x{i}"), &format!("Night {i}"), "Various Artists", "", 200)).collect();
        p.took(&Ask::Radio("tide0".into()), read(&radioed(&more.iter().collect::<Vec<_>>(), "ATV", "page2")));
        assert_eq!((p.luck, p.next()), (3.5, Some(Ask::More("page2".into()))));
        p.took(&Ask::More("page2".into()), read(&radioed(&[], "ATV", "page3")));
        assert_eq!((p.luck, p.next()), (1.75, Some(Ask::Radio("x4".into()))));
        p.took(&Ask::Radio("x4".into()), read(&radioed(&[], "ATV", "page3")));
        assert_eq!(p.next(), Some(Ask::Song("q:a4".into(), "Ana Tide 4".into())));
        // not answered: asked again; answered with other songs: that one isn't there, the others may be
        p.back(Ask::Song("q:a4".into(), String::new()));
        assert_eq!(p.next().map(|a| a.key().to_string()).as_deref(), Some("q:a4"));
        let (found, none) = p.took(&Ask::Song("q:a4".into(), String::new()), read(&searched(&[&s("y", "Other", "Ana", "UCana", 90)])));
        assert_eq!((found.len(), none.as_deref()), (0, Some("q:a4")));
        // (an answer with no songs in it says nothing of the song asked for — but in words)
        let a = p.next().unwrap();
        assert_eq!((a.key(), p.took(&a, Answer::default()).1), ("q:a5", None));
        let none = json!({ "sectionListRenderer": { "contents": [{ "itemSectionRenderer": { "contents": [{ "messageRenderer": { "text": { "runs": [{ "text": "No results found" }] } } }] } }] } });
        assert_eq!(p.took(&a, read(&none)).1.as_deref(), Some("q:a5"));
    }

    // two artists of one name: the other's page only when the first gave nothing; a page with no list leads nowhere; and
    // what's asked is never asked again, till a list is imported again
    #[test]
    fn nothing_is_asked_twice() {
        let songs: Vec<Track> = (0..4).map(|i| t(&format!("a{i}"), &format!("Tide {i}"), "Ana", 200.)).collect();
        let mut p = plan(&songs);
        p.luck = 0.;
        p.pages.insert("ana".into(), vec!["UCnolist".into(), "UCother".into(), "UCana".into()]);
        let mut asked = Vec::new();
        while let Some(a) = p.next() {
            asked.push(a.key().to_string());
            let answer = match a.key() {
                "UCnolist" => paged("Ana", &[], ""),
                "UCother" => paged("Ana", &[], "VLother"),
                "UCana" => paged("Ana", &[], "VLana"),
                "VLother" => listed(&[&s("z", "Another", "Ana", "UCother", 100)], "ATV"),
                _ => json!({}),
            };
            p.took(&a, read(&answer));
            assert!(asked.len() < 20, "{asked:?}");
        }
        assert_eq!(asked, ["UCnolist", "UCother", "VLother", "UCana", "VLana", "q:a0", "q:a1", "q:a2", "q:a3"]);
        assert_eq!((p.left(), p.next()), (0, None));
        let again = songs.into_iter().enumerate().map(|(i, t)| (t, i == 2)).collect();
        p.news(News { songs: Some(again), ..Default::default() });
        assert_eq!((p.left(), p.next().map(|a| a.key().to_string()), p.next()), (1, Some("q:a2".into()), None));
    }

    // a lookup's step: its turn not come, no answer, an answer that isn't one — each as it should be told
    #[test]
    fn a_lookup_says_how_it_went() {
        let m = Mutex::new(Plan::default());
        let news = || told(&[t("a", "Tide", "Ana", 200.)]);
        let how = |n: News, r: Result<Result<Value, String>, f64>| step(&m, n, |_| r.clone());
        assert_eq!((how(news(), Err(30.)).how, how(News::default(), Ok(Err("limited: x".into()))).how), (How::Later(30.), How::Failed("limited: x".into())));
        let g = how(News::default(), Ok(Err("shape: YouTube Music said no".into())));
        assert_eq!((g.how, g.none, g.over, g.left), (How::Failed("shape: nothing in it".into()), None, vec!["q:a".to_string()], 0));
        assert_eq!(how(News::default(), Err(1.)).how, How::Nothing);
        let g = how(news(), Ok(Ok(searched(&[&s("up", "Tide", "Ana", "UCana", 201)]))));
        assert_eq!((g.how, ids(&g.found), g.left), (How::Asked, vec![("q:a", "up")], 0));
    }

    // two lists of 263 and 129 songs, out of a made-up catalogue of 600 by 150 artists, 30 of them not there (a radio as
    // sparing as real ones: nine of the catalogue's in its first page, four in the next): all of them looked up within the
    // hour's requests, far fewer than there are songs, only those not there said to be so
    #[test]
    fn two_lists_take_few_requests() {
        let by = |i: usize| if i % 2 == 0 { i / 2 % 30 } else { 30 + i / 2 % 120 }; // (30 artists with ten songs, 120 with two or three)
        let all: Vec<S> = (0..600usize).map(|i| s(&format!("up{i:07}"), &format!("{} {i}", ["Tide", "Rain", "Night", "Glass", "Paper"][i % 5]), &format!("Artist {}", by(i)), &format!("UC{}", by(i)), 150 + (i % 90) as u32)).collect();
        let there = |x: &&S| x.id[2..].parse::<usize>().unwrap() % 20 != 7;
        assert_eq!(all.iter().filter(|x| !there(x)).count(), 30);
        let list: Vec<Track> = (0..392usize).map(|k| &all[k * 7 % 600]).map(|x| t(&x.id, &x.title, &x.artist, f64::from(x.dur))).collect();
        let gone = (0..392usize).map(|k| &all[k * 7 % 600]).filter(|x| !there(x)).count();
        let other: Vec<S> = (0..50).map(|i| s(&format!("other{i:04}"), &format!("Elsewhere {i}"), "Somebody Else", "UCelse", 200)).collect();
        let youtube = |a: &Ask| -> Value {
            let near = |id: &str, at: usize| -> Vec<&S> {
                let (id, of) = (id[2..].parse::<usize>().unwrap(), if at == 0 { 0..9 } else { 5 + 4 * at..9 + 4 * at });
                of.map(|k| &all[(id + 1 + k * 11) % 600]).filter(there).chain(&other).take(50).collect()
            };
            match a {
                Ask::Song(_, q) => {
                    let has = |x: &&S| words(q).iter().filter(|w| words(&format!("{} {}", x.title, x.artist)).contains(w)).count() >= 3;
                    searched(&all.iter().filter(has).filter(there).chain(&other).take(20).collect::<Vec<_>>())
                }
                Ask::Radio(id) => radioed(&near(id, 0), "ATV", &format!("{id}|1")),
                Ask::More(m) => {
                    let (id, at) = (&m[..9], m[10..].parse::<usize>().unwrap());
                    radioed(&near(id, at), "ATV", &format!("{id}|{}", at + 1))
                }
                Ask::Page(_, p) => paged("x", &[], &format!("VL{p}")),
                Ask::List(_, l) => listed(&all.iter().filter(there).filter(|x| x.page == l[2..]).collect::<Vec<_>>(), "ATV"),
            }
        };
        let (m, mut news, mut asked, mut found, mut none) = (Mutex::new(Plan::default()), told(&list), HashSet::new(), HashMap::new(), HashSet::new());
        let mut most = 0; // (found with the first 200)
        loop {
            let g = step(&m, std::mem::take(&mut news), |a| {
                assert!(asked.insert(a.key().to_string()), "asked twice: {a:?}");
                Ok(Ok(youtube(a)))
            });
            if g.how == How::Nothing {
                break;
            }
            found.extend(g.found.into_iter().map(|(id, t)| (id, t.yt)));
            none.extend(g.none);
            if asked.len() <= 200 {
                most = found.len();
            }
        }
        println!("392 songs: {} found, {} not there, {} requests; {most} found with the first 200", found.len(), none.len(), asked.len());
        assert!(found.iter().all(|(id, yt)| id[2..] == *yt), "each its own upload");
        assert_eq!((found.len(), none.len()), (392 - gone, gone));
        assert!(asked.len() <= net::HOUR && most > 320, "{} requests, {most} found with the first 200", asked.len());
    }

    // (by hand: answers kept from a real run, in a folder in their order, and a list's songs — name, artist, album, seconds
    // by tabs —: how many of them the answers hold)
    #[test]
    #[ignore = "NETHERFLOW_MANY=<folder of .json> NETHERFLOW_MANY_LIST=<list.tsv>"]
    fn the_songs_real_answers_hold() {
        let (dir, tsv) = (std::env::var("NETHERFLOW_MANY").unwrap(), std::fs::read_to_string(std::env::var("NETHERFLOW_MANY_LIST").unwrap()).unwrap());
        let list: Vec<Track> = tsv.lines().take(392).enumerate().map(|(i, l)| (i, l.split('\t').collect::<Vec<_>>())).map(|(i, c)| t(&i.to_string(), c[0], c[1], c[3].parse().unwrap_or(0.))).collect();
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        let (mut p, mut each) = (plan(&list), std::collections::BTreeMap::<&str, (usize, usize)>::new());
        for f in &files {
            let j: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            let has = |k: &str| {
                let mut yes = false;
                walk(&j, &mut |o| {
                    yes |= o.contains_key(k);
                    !yes
                });
                yes
            };
            let (k, ask) = match () {
                () if has("tabbedSearchResultsRenderer") => ("song", Ask::Song("x".into(), String::new())),
                () if has("playlistPanelContinuation") => ("more", Ask::More("x".into())),
                () if has("playlistPanelRenderer") => ("radio", Ask::Radio("x".into())),
                () if has("musicPlaylistShelfRenderer") => ("list", Ask::List("x".into(), "x".into())),
                () => ("page", Ask::Page("x".into(), "x".into())),
            };
            let n = p.took(&ask, read(&j)).0.len();
            let e = each.entry(k).or_default();
            *e = (e.0 + 1, e.1 + n);
        }
        println!("{} of {} songs in {} answers | (answers, songs) of each kind {each:?} | {} artists' pages, {} lists", each.values().map(|e| e.1).sum::<usize>(), list.len(), files.len(), p.pages.len(), p.lists.len());
        assert!(each.values().any(|e| e.1 > 0));
    }

    // quick for a library of 5,000 waiting songs: what's known of them made, and a hundred rows checked against them all
    #[test]
    fn five_thousand_songs_are_checked_quickly() {
        let name = |i: usize| format!("Word{} Song {i}", i % 40);
        let list: Vec<Track> = (0..5000usize).map(|i| t(&i.to_string(), &format!("{} (feat. Someone) - Remaster", name(i)), &format!("Artist {} & Friends", i % 900), 200. + (i % 60) as f64)).collect();
        let rows: Vec<S> = (0..100usize).map(|k| k * 49).map(|i| s(&format!("up{i}"), &name(i), &format!("Artist {}", i % 900), "UC", 200 + (i % 60) as u32)).collect();
        let j = listed(&rows.iter().collect::<Vec<_>>(), "ATV");
        let t0 = std::time::Instant::now();
        let mut p = plan(&list);
        let made = t0.elapsed();
        let n = p.took(&Ask::List("x".into(), "VLx".into()), read(&j)).0.len();
        let next = p.next();
        println!("5,000 songs: made in {made:?}, a hundred rows checked and the next picked in {:?}", t0.elapsed() - made);
        assert!(n == 100 && next.is_some());
        assert!(t0.elapsed().as_millis() < 3000, "{:?}", t0.elapsed());
    }
}
