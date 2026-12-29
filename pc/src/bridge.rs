// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A playlist brought in from its link (Library › Import: the page's importPlaylist), and a link pasted into Search (its
// playSongLink). The list is read on a thread of its own (bridge/read.rs: the page's bridgethemusic.js) and every song
// lands at once, as the page lands them: Apple's and YouTube's as they are, the library's own where it has the song, the
// rest waiting (q: ids) — those play anyway, by their name, artist and length (uploads.rs). A long list: its first 100
// in at once, playable, then more of them as they come in.
// No song of it is left out: the playlist has what the service lists, in its order, one that's in the list twice there
// twice (placed), and what the service itself has no more is counted and told (gone_words). A list cut short — a page
// that didn't come, the app closed half-way — is read again by itself till all of it is in (bridge_rest).
// Every waiting song's cover comes from Apple's catalogue, in every list (one question every 5 s: the page's prepPump).
// Its YouTube Music entry is looked up ahead, those on the screen or coming up next first, then every other one in every
// list (the user's word, 19 Dec: "from that moment it should load each and every song with everything needed") — with few
// requests, each answering for as many of them as it can (bridge/many.rs), and never more than YouTube lets one home ask
// (net.rs's in_turn: 260 in any hour, kept between runs), so it never refuses this connection for it. What a list
// loading shows (its loader, its card's bar): bridge/load.rs. Imported lists kept in sync: bridge_auto. A QR code
// read from a picture: bridge/scan.rs; Everything from Spotify (the person's own download of their data):
// bridge/spotify.rs.
mod load;
mod many;
pub(crate) mod more;
mod read;
pub(crate) mod cam;
pub(crate) mod scan;
mod spotify;
pub(crate) use more::plain;
pub(crate) use scan::para; // (a dialog's words, .consent p: the voice questions and the share sheet's too)
use crate::model::Track;
use crate::eq::grouped;
use crate::pages::{field_look, link};
use crate::screen::Cx;
use crate::search::{self, clean, words, Yt};
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{icons, net, uploads, App, View};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke, StrokeKind};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a press of this part's does: Act::Bridge(..) in a screen's `acts`, done in bridge_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// The Import page opened (the tests' "importpage").
    Page,
    /// A link (what the box holds) read and made a playlist.
    Import(String),
    /// The imported playlists looked after now (the tests' "importauto": the pass that comes by itself — bridge_auto).
    Auto,
    /// Scan a QR code's dialog (bridge/scan.rs).
    Scan(scan::Do),
    /// Everything from Spotify's dialog (bridge/spotify.rs).
    Spot(spotify::Do),
    /// A link typed in Search, its pill pressed (Join this playlist, Import this playlist): opened.
    Link(String),
    /// A playlist an earlier version cut short: Finish import pressed (its link: the rest of its songs in — bridge_left).
    Finish(String),
    /// A playlist file, opened or dropped (bridge/more.rs).
    More(more::Do),
}

/// What its threads say back, taken in bridge_msg.
pub enum Msg {
    /// A list read: its import (by its link's key), whether it's only its songs so far (a long one's, the rest still
    /// coming), what came.
    Read(String, bool, Result<(Vec<Row>, read::List), String>),
    /// A song's link looked up: the song (Err: why not; "list" — it's a list's, imported then).
    Song(String, Result<Track, String>),
    /// Spotify's short link typed in Search, read: the search's number, the link, and its song (None: a list's, or no answer).
    Short(u64, String, Option<Track>),
    /// The lookups: what one brought (many.rs).
    Many(many::Got),
    /// A waiting song's cover from Apple's catalogue ("": Apple hasn't the song), for the list it was asked for.
    Cover(String, String, Result<String, String>),
    /// A list read only in part: read again now, by itself.
    Again(String),
    /// A pause is over: the lookups and the covers look again.
    Wake,
    /// Time the imported playlists were looked after (20 s after the start, then every hour: bridge_auto).
    Auto,
    Scan(scan::Got),
    Spot(spotify::Got),
    More(more::Got),
    /// An Act from a thread of its own (the file box's).
    Act(Act),
}

// an import going on: its link, its playlist (once it has one), and what it has done so far; auto: started by the pass
// that looks after the imported playlists (the next one read when it's done), sync: only what's new in it taken;
// moving: one of Everything from Spotify's albums (the next when it's done)
#[derive(Default)]
struct Run {
    link: String,
    p: Option<String>,
    again: bool,
    quiet: bool,
    opened: bool,
    auto: bool,
    sync: bool,
    moving: bool,
    /// The library's own songs, read once for all of its pieces.
    own: Option<Own>,
}

/// A list's songs put in its playlist (bridge_fill): those waiting for their lookup, how many of the list are in, how
/// many of those came now.
struct Filled {
    waiting: Vec<String>,
    all: usize,
    new: usize,
}

/// What it remembers while the app runs: App.bridge.
#[derive(Default)]
pub struct State {
    /// The Import page's box, what the line under it says, and whether the box takes the keys.
    pub q: String,
    pub(crate) stat: String,
    focus: bool,
    drawn: f64,
    runs: HashMap<String, Run>,
    /// Each imported playlist's own record, by its id: its link, what the list held as last read (seen: mark) and when
    /// (synced), whether it's cut short and how often its rest was asked for (cut, rest), its covers being got
    /// ({ miss }) — kept as netherflow.bridge.lists (the library's own record keeps a list's songs only).
    kept: serde_json::Map<String, Value>,
    // the lookups (many.rs): what they know; the songs on the screen or next, the latest last, and those with no more to
    // ask for in this run; whether the songs waiting are to be told again, all of them are looked up yet, there's nothing
    // to ask now; how many are left; at work, their pause
    plan: Arc<Mutex<many::Plan>>,
    want: Vec<Track>,
    tried: HashSet<String>,
    stale: bool,
    all: bool,
    idle: bool,
    left: usize,
    // (songs YouTube Music has nothing for, and those Apple has no cover of: not asked again — kept between runs)
    nofit: HashSet<String>,
    nocover: HashSet<String>,
    was: HashSet<String>,   // (… those an earlier version found none for: they say so, and are asked for once more)
    shown: HashSet<String>, // (imported songs drawn lately: their covers are asked for first)
    live: u32,
    wait: f64,
    misses: u32,
    hold: f64,
    // the covers: one asked, the next not before, Apple not answering
    prep_live: bool,
    prep_at: f64,
    prep_fails: u32,
    woke: f64,
    matched: usize,
    covers: usize,
    last: String,
    done: HashSet<String>, // (the imported playlists looked at in this pass of bridge_auto's)
    /// The songs opened from a YouTube song's link (the page's shared ones): shown as their cover, with no lyrics —
    /// lyrics.rs asks (the user's choice: a video's cut and the lyrics' timing don't agree).
    pub shared: HashSet<String>,
    // Import's two dialogs
    scan: scan::Scan,
    spot: spotify::Spot,
    /// The loader on the list open (bridge/load.rs).
    loader: Option<load::Loader>,
    /// The links of a paste still to be imported (bridge/more.rs); a song's being looked up, and when the next may go.
    links: VecDeque<String>,
    linking: bool,
    link_at: f64,
    /// Several lists being put in at once (more_in): the library's songs, looked at once for all of them.
    own: Option<Own>,
}

// ---------- a song in a list ----------

fn pending(t: &Track) -> bool {
    t.id.starts_with("q:")
}

// what a lookup needs of a song
fn bare(t: &Track) -> Track {
    Track { id: t.id.clone(), title: t.title.clone(), artist: t.artist.clone(), dur: t.dur, ..Default::default() }
}

/// Liked songs' own record among the imported lists' (`kept`): its covers being got, as the page's library.likedPrep.
const LIKED: &str = "liked";

// the songs a list's covers are got for, still waiting: not matched yet, no cover, not saved here, not one Apple hasn't
// (its record's miss) — the page's prepWaits
fn miss_of(prep: &Value) -> HashSet<String> {
    prep["miss"].as_array().map_or(HashSet::new(), |a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
}

// the songs Apple's catalogue has no cover of
const BARE: &str = "netherflow.bridge.bare";
const WAS: &str = "netherflow.bridge.nocover"; // (till 1.6.10, looked for less well)

// the pace: seconds between two covers asked (the page's PREP_GAP, "kept a knob": the tests' NETHERFLOW_PREP_GAP)
fn prep_gap() -> f64 {
    static GAP: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *GAP.get_or_init(|| std::env::var("NETHERFLOW_PREP_GAP").ok().and_then(|s| s.parse().ok()).filter(|s: &f64| *s > 0.).unwrap_or(5.))
}

// a list cut short: seconds till its rest is asked for again, twice as long each time (the tests' NETHERFLOW_REST_GAP)
fn rest_gap() -> f64 {
    static GAP: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *GAP.get_or_init(|| std::env::var("NETHERFLOW_REST_GAP").ok().and_then(|s| s.parse().ok()).filter(|s: &f64| *s > 0.).unwrap_or(30.))
}

// a kept list of ids, as a set (at most 8,000 kept)
fn ids_of(v: &Value) -> HashSet<String> {
    v.as_array().map_or(HashSet::new(), |a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
}

/// The first artist a credit names, as its words ("A, B & C feat. D": "a"): the page's firstArtist.
pub(crate) fn first_artist(a: &str) -> String {
    let low = a.to_ascii_lowercase(); // (the same bytes: its places are the name's own)
    let cut = [",", "&", " and ", " feat. ", " feat ", " x "].iter().filter_map(|s| low.find(s)).min().unwrap_or(a.len());
    words(&a[..cut]).join(" ")
}

/// A song by its name and first artist (the page's songKey): the same song, however a service writes it.
fn song_key(title: &str, artist: &str) -> String {
    format!("{}|{}", words(&clean(title)).join(" "), first_artist(artist))
}

/// Whether a catalogue's song is the one a list names (the page's fitsSong): its name (or the name with more after it),
/// its first artist (however it's written: near_name), its length within 8 s, and the same version — a remix for a remix,
/// never a cover.
fn fits_song(title: &str, artist: &str, dur: f64, s: &Track) -> bool {
    if s.dur != 0. && dur != 0. && (dur - s.dur).abs() > 8. {
        return false; // (first: the names of most needn't be read)
    }
    let (a, b, who) = (words(&clean(title)).join(" "), words(&clean(&s.title)).join(" "), first_artist(&s.artist));
    let (vw, sw): (Vec<String>, HashSet<String>) = (words(title), words(&s.title).into_iter().collect());
    !a.is_empty()
        && (a == b || a.starts_with(&format!("{b} ")) || b.starts_with(&format!("{a} ")))
        && (who.is_empty() || format!(" {} ", words(artist).join(" ")).contains(&format!(" {who} ")) || search::artists_of(artist, true).iter().any(|a| near_name(a, &who)))
        && !uploads::versions_of(&s.title).iter().any(|w| !vw.contains(w))
        && !vw.iter().any(|w| uploads::other_word(w) && !sw.contains(w))
        && !(uploads::said_other(title) && !uploads::said_other(&s.title))
}

/// A song not matched yet (the page's pendingTrack): its id from its name, artist and length; a Spotify song's cover on
/// it, straight from Spotify's own picture host (Legal: only on songs imported, never kept on disk), an Apple music
/// video's from Apple's.
fn pending_track(s: &read::Song) -> Track {
    let spotify = s.art.strip_prefix("https://i.scdn.co/image/").is_some_and(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    let apple = s.art.strip_prefix("https://").and_then(|x| x.split('/').next()).is_some_and(|h| h.ends_with(".mzstatic.com"));
    Track { id: read::pending_id(&s.title, &s.artist, s.dur), title: s.title.clone(), artist: s.artist.clone(), album: s.album.clone(), dur: s.dur as f64, art: if spotify || apple { s.art.clone() } else { String::new() }, ..Default::default() }
}

/// What a song of a list is known by from one read of it to the next: "=" and its upload's id, Apple's, or its own (by
/// its name, artist and length: the track's that waits for it). (An earlier version's, without the "=", is its songKey's.)
fn mark(s: &read::Song, waits: &Track) -> String {
    format!("={}", [s.yt.as_str(), s.apple.as_str(), &waits.id[2..]].into_iter().find(|x| !x.is_empty()).unwrap_or_default())
}

/// A song of a list as the app has it: its mark, its name's key (song_key), its track as its service describes it (Apple's
/// and YouTube's say enough), and the one that waits for its look-up. Made on the thread that read the list: ten thousand
/// of them are too long for a frame.
pub struct Row {
    mark: String,
    key: String,
    is: Option<Track>,
    waits: Track,
}

// ponytail: Apple's songs taken as its pages describe them; the page's lookup of those without a cover or a preview isn't
// made (one without a cover waits, as any other song)
fn rows(l: &read::List) -> Vec<Row> {
    let is = |s: &read::Song| match () {
        _ if !s.apple.is_empty() && (!s.art.is_empty() || s.apple.starts_with("au:")) => Some(apple_track(s)),
        _ if !s.yt.is_empty() => Some(search::ytm_track(&Yt { id: s.yt.clone(), title: s.title.clone(), artist: s.artist.clone(), album: s.album.clone(), dur: s.dur as f64, art: format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", s.yt), ..Default::default() })),
        _ => None,
    };
    l.tracks.iter().map(|s| (s, pending_track(s))).map(|(s, waits)| Row { mark: mark(s, &waits), key: song_key(&s.title, &s.artist), is: is(s), waits }).collect()
}

/// Where a song of a list just read goes in its playlist: it's there already (its place), it's new (after how many of the
/// songs there), or it was taken out here since the list's last read, and stays out.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Put {
    Was(usize),
    New(usize),
    Out,
}

/// A list's songs, each put in the playlist that has `base`: found there by one of the ids it can have here, else by its
/// name, artist and length — each song there taken once, so one that's in the list twice is there twice — else new,
/// right after the one before it in the list (`end`: after all of them). A row: its ids, the song as the list has it,
/// whether the list had it at its last read.
fn placed(base: &[Track], rows: &[(Vec<String>, Track, bool)], end: bool) -> Vec<Put> {
    let first = |t: &str| words(&clean(t)).into_iter().next().unwrap_or_default();
    let mut free: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (i, t) in base.iter().enumerate() {
        free.entry(&t.id).or_default().push_back(i);
    }
    let mut at: Vec<Option<usize>> = rows.iter().map(|(ids, ..)| ids.iter().find_map(|id| free.get_mut(id.as_str())?.pop_front())).collect();
    // (the rest by their names — matched since under YouTube Music's own, or the service writes them another way now —:
    // the very name first, then one that fits)
    let mut rest: Vec<usize> = free.into_values().flatten().collect();
    rest.sort_unstable();
    let mut left: HashMap<String, Vec<usize>> = HashMap::new();
    for i in rest {
        left.entry(first(&base[i].title)).or_default().push(i);
    }
    if !left.is_empty() {
        for ((_, s, _), a) in rows.iter().zip(&mut at).filter(|(_, a)| a.is_none()) {
            let Some(l) = left.get_mut(&first(&s.title)) else { continue };
            let fits = |i: &usize| fits_song(&base[*i].title, &base[*i].artist, base[*i].dur, s);
            let k = l.iter().position(|i| fits(i) && words(&base[*i].title) == words(&s.title)).or_else(|| l.iter().position(fits));
            *a = k.map(|k| l.remove(k));
        }
    }
    let mut here = if end { base.len() } else { 0 };
    (rows.iter().zip(at))
        .map(|((.., had), a)| match a {
            Some(i) => {
                here = if end { here } else { i + 1 };
                Put::Was(i)
            }
            None if *had => Put::Out,
            None => Put::New(here),
        })
        .collect()
}

/// The library's own songs by their names (song_key), for an import's: one it has already is that one.
struct Own(HashMap<String, Vec<Track>>);

impl Own {
    fn of(lib: &crate::library::Library) -> Self {
        let mut m: HashMap<String, Vec<Track>> = HashMap::new();
        for t in lib.liked.iter().chain(lib.playlists.iter().flat_map(|x| &x.tracks)).filter(|t| !pending(t) && t.ep.is_empty()) {
            m.entry(song_key(&t.title, &t.artist)).or_default().push(t.clone());
        }
        Own(m)
    }

    /// The library's own for `t` (`key`: its song_key) — that very version of it (fits_song) —, else `t`.
    fn or(&self, key: &str, t: Track) -> Track {
        self.0.get(key).and_then(|l| l.iter().find(|h| fits_song(&h.title, &h.artist, h.dur, &t))).cloned().unwrap_or(t)
    }
}

/// The song `s` waits for, if it's among `l` already found: that very version of it, by that artist.
fn own_of<'a>(mut l: impl Iterator<Item = &'a Track>, s: &Track) -> Option<&'a Track> {
    let key = song_key(&s.title, &s.artist);
    // (its name's first word looked for in each name first: a library's thousands needn't all be read closer)
    let first = key.split([' ', '|']).next().unwrap_or("").as_bytes();
    let has = |t: &Track| !t.title.is_ascii() || !first.is_empty() && t.title.as_bytes().windows(first.len()).any(|w| w.eq_ignore_ascii_case(first));
    l.find(|t| !pending(t) && t.ep.is_empty() && has(t) && fits_song(&t.title, &t.artist, t.dur, s) && song_key(&t.title, &t.artist) == key)
}

/// "3 songs are in", "1 song is in": the words after how many.
fn are_in(n: usize) -> &'static str {
    if n == 1 { "song is in" } else { "songs are in" }
}

/// What a list names that didn't come in, and why: " | the other 222 are gone from YouTube", " | the other 3: Daily talk
/// (not a song), 2 gone from Spotify". (read.rs's gone: "" for one the service has no name of any more.)
fn gone_words(gone: &[String], from: &str) -> String {
    let named: Vec<&str> = gone.iter().map(String::as_str).filter(|g| !g.is_empty()).collect();
    let (n, all) = (grouped(gone.len() - named.len()), grouped(gone.len()));
    let mut l: Vec<String> = named.iter().take(3).map(|g| g.to_string()).collect();
    l.extend((named.len() > 3).then(|| format!("{} more", named.len() - 3)));
    match (gone.len(), named.len()) {
        (0, _) => String::new(),
        (1, 0) => format!(" | the other one is gone from {from}"),
        (_, 0) => format!(" | the other {n} are gone from {from}"),
        _ => {
            l.extend((gone.len() > named.len()).then(|| format!("{n} gone from {from}")));
            format!(" | the other {all}: {}", l.join(", "))
        }
    }
}

/// An Apple song as Apple's pages describe it (its cover, album, preview, genre, track and disc number), not looked up
/// again.
fn apple_track(s: &read::Song) -> Track {
    Track { no_save: s.apple.starts_with("au:"), id: s.apple.clone(), title: s.title.clone(), artist: s.artist.clone(), album: s.album.clone(), dur: s.dur as f64, art: s.art.clone(), preview: s.preview.clone(), genre: s.genre.clone(), no: s.no, disc: s.disc, ..Default::default() }
}

/// A YouTube song's link (the page's playLink): the song as YouTube Music has it. A music video, or anyone's upload
/// (most links shared from YouTube are): the song itself instead, its album recording — its own cover, and the best
/// sound; none found: the upload as it is.
fn shared_song(id: &str) -> Result<Track, String> {
    let v = crate::radio::song(id).ok().flatten().ok_or_else(|| "Couldn't open that song: YouTube didn't answer".to_string())?;
    let want = Track { title: v.title.clone(), artist: v.artist.clone(), ..Default::default() };
    let song = if v.kind == "ATV" { None } else { search::yt_music(format!("{} {}", v.artist, clean(&v.title)).trim()).ok().and_then(|(l, _)| l.into_iter().find(|x| fits_song(&x.title, &x.artist, x.dur, &want))) };
    Ok(song.map_or_else(|| v.track(), |x| search::ytm_track(&x)))
}
/// A single song's link in what was pasted: the link itself; none if it isn't one.
pub(crate) fn song_link(term: &str) -> Option<String> {
    let lk = read::link_in(term);
    (read::video_in(&lk).is_some() || read::is_song_link(&lk)).then_some(lk)
}


/// The song a music service's link names (a single song's: the page's playSongLink), as that service has it:
/// the very recording, or its name, artist and length. Err: why not (on a thread — it asks the net).
pub(crate) fn song_of_link(link: &str) -> Result<Track, String> {
    const APPLE: &str = "Couldn't open that song from Apple Music";
    if let Some(v) = read::video_in(link) {
        return shared_song(&v);
    }
    match read::apple_song(link) {
        Some((cc, id)) => {
            search::asked();
            itunes("lookup", &[("id", &id), ("country", &cc)]).ok().and_then(|l| l.iter().find_map(itunes_song)).ok_or_else(|| APPLE.to_string())
        }
        None => match read::read(link, false, &mut |_| false) {
            Ok(pl) if pl.song && pl.tracks.first().is_some_and(|t| !t.title.is_empty()) => Ok(pending_track(&pl.tracks[0])),
            Ok(pl) if !pl.tracks.is_empty() => Err("list".into()),
            _ => Err("Couldn't open that song: Spotify didn't answer".into()),
        },
    }
}

// Apple's public catalogue (itunes.apple.com), as the app's search asks it
fn itunes(path: &str, params: &[(&str, &str)]) -> Result<Vec<Value>, String> {
    let mut all = vec![("media", "music")];
    if !params.iter().any(|p| p.0 == "country") {
        all.push(("country", search::country()));
    }
    all.extend_from_slice(params);
    let t = net::get(&format!("https://itunes.apple.com/{path}?{}", net::query(&all)), &[])?;
    Ok(serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())?["results"].as_array().cloned().unwrap_or_default())
}

fn itunes_song(v: &Value) -> Option<Track> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    (v["wrapperType"] == "track").then(|| Track { id: v["trackId"].as_u64().unwrap_or(0).to_string(), title: s("trackName"), artist: s("artistName"), album: s("collectionName"), dur: v["trackTimeMillis"].as_f64().unwrap_or(0.) / 1000., art: s("artworkUrl100"), preview: s("previewUrl"), artist_id: v["artistId"].as_u64().unwrap_or(0), genre: s("primaryGenreName"), ..Default::default() })
}

const LATER: &str = "later";
/// A song's cover as Apple's catalogue has the very song ("": not there): the page's coverFind, asked by all its artists in the
/// store where the person is; not there: by the first of them in the US one (as the app's search goes on), then by its name
/// alone, for a store that writes its artist otherwise (alone) — each as long after as another song would be, the person's
/// own searches first. Nowhere: another version's (cover_near). Err(LATER): not now — a phone's off Wi-Fi, or Apple rests.
fn cover_find(t: &Track) -> Result<String, String> {
    let (first, home) = (search::first_artist(&t.artist), search::country());
    let mut asks = vec![(t.artist.trim(), home, "10"), (first.trim(), "US", "10"), ("", home, "50")];
    asks.dedup();
    let mut got: Vec<Track> = Vec::new();
    for (i, (who, store, most)) in asks.into_iter().enumerate() {
        let term: String = format!("{who} {}", clean(&t.title)).trim().chars().take(120).collect();
        if term.is_empty() {
            break; // (a song with no name)
        }
        if i > 0 {
            std::thread::sleep(Duration::from_secs_f64(prep_gap()));
            while let Some(ago) = search::asked_ago().filter(|ago| *ago < 8.) {
                std::thread::sleep(Duration::from_secs_f64((8. - ago).max(0.1)));
            }
        }
        if crate::phone::metered() || net::apple_rest() > 0. {
            return Err(LATER.into());
        }
        let list = itunes("search", &[("term", &term), ("entity", "song"), ("limit", most), ("country", store)])?;
        got.extend(list.iter().filter_map(itunes_song).filter(|x| !x.art.is_empty() && (most == "10" || alone(x, t))));
        if let Some(x) = got.iter().find(|x| cover_fits(x, t)) {
            return Ok(x.art.clone());
        }
    }
    Ok(cover_near(&got, t).map_or(String::new(), |x| x.art.clone()))
}

/// Whether a song found by its name alone may be the one a list names: a longer word of one's artist in the other's, a letter
/// off at most ("Vetui Sundara": "Veturi Sundararama Murthy"), or a film's song (by its singer there, by its composer in the
/// list). Any other of that name, even as long, is somebody else's (measured: 3 of 3, of a film 11 of 11 the song itself).
fn alone(x: &Track, t: &Track) -> bool {
    let long = |s: &str| words(s).into_iter().filter(|w| w.chars().count() > 3).collect::<Vec<_>>();
    long(&x.artist).iter().any(|a| long(&t.artist).iter().any(|b| near_name(a, b))) || x.album.contains("Soundtrack") || x.title.contains("(From \"")
}

/// The song in another version, for its picture's sake when the very one isn't there: the same name but for what says which
/// version — a letter off in a longer word only at its own length — by one of its artists; the nearest in length.
fn cover_near<'a>(l: &'a [Track], t: &Track) -> Option<&'a Track> {
    let name = |s: &str| words(&clean(s)).into_iter().filter(|w| !["mix", "edit"].contains(&w.as_str()) && !uploads::other_word(w)).collect::<Vec<_>>().join(" ");
    let who = |s: &str| search::artists_of(s, true);
    let by = |a: &str, b: &str| near_name(a, b) && (words(a).len() > 1 || words(a) == words(b)); // (Adela isn't Adele)
    let (n, far) = (name(&t.title), |x: &Track| (x.dur - t.dur).abs());
    l.iter()
        .filter(|x| !n.is_empty() && (name(&x.title) == n || x.dur > 0. && far(x) < 3. && near_name(&name(&x.title), &n)))
        .filter(|x| who(&x.artist).iter().any(|a| who(&t.artist).iter().any(|b| by(a, b))))
        .min_by_key(|x| if t.dur > 0. { (far(x) * 10.) as i64 } else { 0 })
}

/// Whether a catalogue's song is the one a list names, for its picture's sake: as fits_song has it — or by the very name,
/// by any of the artists the list has, or by another of its credits (a film song's singer where the list has its composer)
/// at its very length.
fn cover_fits(x: &Track, t: &Track) -> bool {
    let who = |s: &str| search::artists_of(s, true);
    let name = |s: &str| words(s.split_once(" (From ").map_or(s, |x| x.0));
    fits_song(&x.title, &x.artist, x.dur, t)
        || fits_song(&x.title, &t.artist, x.dur, t)
            && words(&clean(&x.title)) == words(&clean(&t.title))
            && (who(&x.artist).iter().any(|a| who(&t.artist).iter().any(|b| near_name(a, b))) || x.dur > 0. && (x.dur - t.dur).abs() < 0.6 && name(&x.title) == name(&t.title))
}

/// One artist's name written two ways ("The Jackson 5": "Jackson 5"): a "The" or a "Ms." more, a letter of a longer word
/// another, missing or too many.
fn near_name(a: &str, b: &str) -> bool {
    let said = |s: &str| words(s).into_iter().filter(|w| !["the", "ms", "mr", "mrs", "dr", "dj"].contains(&w.as_str())).collect::<Vec<_>>();
    let near = |x: &String, y: &String| {
        let (x, y): (Vec<char>, Vec<char>) = (x.chars().collect(), y.chars().collect());
        let k = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
        x == y || x.len().min(y.len()) > 4 && (x.get(k + 1..) == y.get(k + 1..) || x.get(k + 1..) == y.get(k..) || x.get(k..) == y.get(k + 1..))
    };
    let (a, b) = (said(a), said(b));
    !a.is_empty() && a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| near(x, y))
}

// what a failed read says, as the page says it: so a person can do something about it
fn read_error(m: &str) -> String {
    let low = m.to_lowercase();
    if m == "empty" {
        "That playlist looks empty (or private)".into()
    } else if low.contains("429") {
        "Too many lists read just now: try again in a minute".into()
    } else if ["fetch failed", "failed to fetch", "timeout", "network", "enotfound", "econn", "eai_again"].iter().any(|x| low.contains(x)) {
        "Couldn't connect: check your internet".into()
    } else if low.contains("page changed") || low.contains("unreadable") || m == "not a playlist link" || m.is_empty() {
        "Couldn't read that playlist: it may be private".into()
    } else {
        format!("Couldn't read that playlist: {m}")
    }
}

// a list of YouTube's: read again by itself only while YouTube has room for it (net::room)
fn of_youtube(link: &str) -> bool {
    link.contains("youtube.com/")
}

// a link of the app's own page (the page's SHARE_LINK): a list shared from NetherFlow, a song's own, one made together,
// a Listen together session's — people.rs reads them
fn ours(link: &str) -> bool {
    crate::links::own(link).is_some()
}

/// The one in what was typed or pasted: opened, never asked for — a friend's name and code are in it.
pub fn own_link(term: &str) -> Option<String> {
    Some(read::link_in(term)).filter(|l| ours(l))
}

// an imported list's record, read back (the store, or the current app's): one that isn't an object isn't one, and its
// covers still to get ("prep") are an object or gone — written into, either stopped the app at its next import
fn record_ok(r: &mut Value) -> bool {
    let Some(o) = r.as_object_mut() else { return false };
    o.retain(|k, v| k != "prep" || v.is_object());
    true
}

/// A song an earlier version kept in a list's left (the reader's own shape, as the page kept it): what isn't what it
/// should be — an upload's id, Apple's, a picture's or a preview's address — left out.
fn left_song(v: &Value) -> read::Song {
    let s = |k: &str| match &v[k] {
        Value::String(x) => x.chars().filter(|c| !c.is_control()).take(300).collect(),
        Value::Number(x) => x.to_string(),
        _ => String::new(),
    };
    let n = |k: &str| v[k].as_f64().filter(|x| x.is_finite()).map_or(0, |x| x.clamp(0., 1e6).round() as u32);
    let web = |x: String| if x.starts_with("https://") { x } else { String::new() };
    let (yt, apple) = (s("yt"), s("apple"));
    read::Song {
        title: s("title"),
        artist: s("artist"),
        album: s("album"),
        dur: n("dur"),
        yt: if yt.len() == 11 && yt.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') { yt } else { String::new() },
        apple: if !apple.is_empty() && apple.bytes().all(|c| c.is_ascii_digit()) { apple } else { String::new() },
        art: web(s("art")),
        preview: web(s("preview")),
        genre: s("genre"),
        no: n("no"),
        disc: n("disc"),
    }
}

/// A link typed in Search, said as the page's runSearch says it: what it is (the line under the box), what can be done
/// with it, and the pill that does it (bridge_link, at its press). None: not one of those — a single song's link plays
/// at once, and a Listen together session's is joined at once (bridge_link, from find_now: the page has no words for them).
pub fn link_words(term: &str) -> Option<[&'static str; 3]> {
    use crate::people::share::{kind, Kind};
    let lk = read::link_in(term);
    Some(match kind(&lk) {
        _ if read::video_in(&lk).is_some() || read::is_song_link(&lk) => return None,
        Some(Kind::Collab(_)) => ["A playlist you edit together", "It goes in your Library. Changes show for everyone.", "Join this playlist"],
        Some(Kind::Short(..) | Kind::Long(_)) => ["A playlist link", "Shared from NetherFlow, as a playlist in your Library", "Import this playlist"],
        None if read::is_playlist_link(&lk) => ["A playlist link", "Its songs become a playlist in your Library", "Import this playlist"],
        _ => return None,
    })
}

/// A song's own NetherFlow link (the one-song link, "o":1: the song in the link itself): it plays at once from Search
/// too, as the page's runSearch reads it (a short link isn't read for it there: Import, as any list's).
pub fn own_song(term: &str) -> bool {
    use crate::people::share;
    let lk = read::link_in(term);
    matches!(share::kind(&lk), Some(share::Kind::Long(_))) && share::read(&lk).is_ok_and(|r| r.one)
}

/// The line under Search's box while Spotify's short link is read (the page's): no pill under it till it's known.
pub const OPENING: &str = "● opening the link";

impl App {
    // a cover found for a song: the copies playing and to come get it too (the stage, the player and the Cover view draw
    // those, not the list's)
    fn playing_art(&mut self, id: &str, art: &str) {
        for t in self.pl.current.iter_mut().chain(self.pl.queue.iter_mut()).chain(self.pl.up_next.iter_mut()).filter(|t| t.id == id && t.art.is_empty()) {
            t.art = art.to_string();
        }
    }

    /// Once, as the app starts: Spotify's query id and each imported list's record read back; covers still to get, on
    /// from where they were (after 15 s, as the page).
    pub fn bridge_start(&mut self) {
        read::set_query(self.store.get("netherflow.bridge.spotifyQuery"));
        self.bridge.kept = self.store.json("netherflow.bridge.lists").as_object().cloned().unwrap_or_default();
        self.bridge.kept.retain(|id, r| record_ok(r) && (id == LIKED || self.lib.playlist(id).is_some())); // (a playlist deleted since: its record goes too)
        (self.bridge.nofit, self.bridge.nocover) = (ids_of(self.store.json("netherflow.bridge.nofit")), ids_of(self.store.json(BARE)));
        let mut was = ids_of(self.store.json(WAS));
        if !was.is_empty() {
            self.lib.liked.iter().chain(self.lib.playlists.iter().flat_map(|p| &p.tracks)).filter(|t| pending(t) && !t.art.is_empty()).for_each(|t| drop(was.remove(&t.id)));
        }
        self.bridge.was = was;
        self.bridge.nocover.iter().chain(&self.bridge.was).for_each(|id| crate::screen::bare(id, true));
        self.bridge_wake(15.); // (every list's covers looked at 15 s after the start — an import's at once)
        // (the imported playlists looked after by themselves: 20 s after the start, then every hour — the page's autoImports)
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(20));
            while tx.send(crate::Msg::Bridge(Msg::Auto)).is_ok() {
                ctx.request_repaint();
                std::thread::sleep(Duration::from_secs(3600));
            }
        });
    }

    pub fn bridge_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Page => {
                self.act(ctx, crate::Act::Open(View::Import));
                self.bridge.focus = true;
                if self.bridge.runs.is_empty() {
                    (self.bridge.q, self.bridge.stat) = (String::new(), String::new()); // (opened afresh, as the page's box: empty)
                }
            }
            Act::Import(link) => {
                self.bridge.q = link.clone();
                if !self.more_text(&link) {
                    self.bridge_import(&link, false);
                }
            }
            Act::More(d) => self.more_act(d),
            Act::Auto => self.bridge_auto(),
            Act::Scan(d) => self.scan_do(d),
            Act::Spot(d) => self.spot_do(d),
            Act::Link(link) => {
                self.bridge_link(ctx, &link);
            }
            Act::Finish(link) => self.bridge_import(&link, false),
        }
    }

    pub fn bridge_msg(&mut self, m: Msg) {
        match m {
            Msg::Read(key, part, r) => {
                let q = read::query_kept(); // (Spotify's query id, learnt from its player: kept, its 4 MB not read again)
                if !q.is_empty() && q != self.store.get("netherflow.bridge.spotifyQuery") {
                    self.store.set("netherflow.bridge.spotifyQuery", q);
                }
                let (auto, moving) = self.bridge.runs.get(&key).map_or((false, false), |r| (r.auto, r.moving));
                self.bridge_read(key.clone(), part, r);
                if !self.bridge.runs.contains_key(&key) {
                    // (that one done: the next, one at a time)
                    if auto {
                        self.bridge_next();
                    }
                    if moving {
                        self.spot_album_in();
                    }
                    self.more_next();
                }
            }
            Msg::Scan(g) => self.scan_got(g),
            Msg::More(g) => self.more_got(g),
            Msg::Act(a) => self.bridge_act(&self.ctx.clone(), a),
            Msg::Spot(g) => self.spot_got(g),
            Msg::Song(link, r) => match r {
                Ok(t) => {
                    if read::video_in(&link).is_some() {
                        self.bridge.shared.insert(t.id.clone()); // (a YouTube song's link: its cover, no lyrics)
                    }
                    if let Some(t) = self.pl.play_list(&[t], 0) {
                        (self.menu, self.from) = (None, None);
                        if !crate::phone::on() {
                            self.page = None; // (a phone's stays under its player — people_read)
                        }
                        self.start(t, 0.);
                        self.phone.open = crate::phone::on() && self.open_player(); // (what the link opened: a phone's player, up over the page)
                    }
                }
                Err(e) if e == "list" => self.bridge_import(&link, false),
                Err(e) => self.bridge_say(false, e),
            },
            // (Spotify's short link from Search, read: a song's plays — the box emptied, Search closed —, a list's is said
            // as any other's, its pill under it; typed on meanwhile, or the box emptied by another link opened: nothing)
            Msg::Short(gen, link, t) => {
                if self.finder.live.load(std::sync::atomic::Ordering::Relaxed) != gen || read::link_in(&self.finder.sent) != link {
                    return;
                }
                match t {
                    Some(t) => {
                        (self.finder.q, self.finder.sent) = (String::new(), String::new());
                        self.bridge_msg(Msg::Song(link, Ok(t)));
                    }
                    None => self.finder.stat = link_words(&link).map_or(String::new(), |w| w[0].into()),
                }
            }
            Msg::Many(g) => {
                let b = &mut self.bridge;
                (b.live, b.left, b.idle) = (b.live.saturating_sub(1), g.left, g.how == many::How::Nothing);
                b.want.retain(|t| !g.over.contains(&t.id));
                b.tried.extend(g.over);
                match g.how {
                    many::How::Asked => b.misses = 0,
                    many::How::Nothing => {}
                    many::How::Later(s) => b.wait = self.t + s.min(600.),
                    // (no answer: asked again — after a longer pause each time from the third in a row on)
                    many::How::Failed(_) => {
                        b.misses += 1;
                        if b.misses >= 3 {
                            b.wait = self.t + 600f64.min(15. * 2f64.powi(b.misses as i32 - 3));
                        }
                    }
                }
                if let Some(id) = g.none {
                    self.bridge_none(false, id); // (not there: it stays in its list, and is looked for wider when it's played — uploads.rs)
                }
                self.bridge_place(g.found);
                self.keep_pace(); // (YouTube's pace, kept between runs)
                self.bridge_match();
                self.bridge_prep(); // (a list with every cover in now: said)
            }
            Msg::Cover(list, id, r) => {
                self.bridge.prep_live = false;
                if self.t > self.bridge.prep_at {
                    self.bridge.prep_at = self.t + prep_gap(); // (asked in the US store too: the next song's as long after that)
                }
                match r {
                    Ok(art) if !art.is_empty() => {
                        self.bridge.prep_fails = 0;
                        self.bridge.covers += 1;
                        self.covers.remove(&id); // (drawn bare before: its picture asked for now)
                        crate::screen::bare(&id, false);
                        if self.bridge.was.remove(&id) {
                            self.bridge_looked(true);
                        }
                        for l in std::iter::once(&mut self.lib.liked).chain(self.lib.playlists.iter_mut().map(|p| &mut p.tracks)) {
                            for t in l.iter_mut().filter(|t| t.id == id && t.art.is_empty()) {
                                t.art = art.clone();
                            }
                        }
                        self.playing_art(&id, &art);
                        self.keep_lib();
                    }
                    Ok(_) => {
                        self.bridge.prep_fails = 0;
                        if let Some(miss) = self.bridge.kept.get_mut(&list).and_then(|r| r.get_mut("prep")?.get_mut("miss")?.as_array_mut()) {
                            miss.push(json!(id)); // (Apple hasn't it: not asked for again — it gets its cover when it's matched)
                        }
                        self.bridge_keep();
                        self.bridge_none(true, id);
                    }
                    Err(e) if e == LATER => {} // (bridge_prep waits for that)
                    // (Apple not answering, or asking for a pause: a longer one each time)
                    Err(_) => {
                        self.bridge.prep_fails += 1;
                        self.bridge.prep_at = self.t + 600f64.min(30. * 2f64.powi(self.bridge.prep_fails as i32));
                    }
                }
                self.bridge_prep();
            }
            // (no connection, or YouTube resting: looked at again in a while)
            Msg::Again(link) if !net::on() => self.bridge_again(link, 300.),
            Msg::Again(link) if of_youtube(&link) && !net::room() => {
                net::leave_room();
                self.bridge_again(link, 300.);
            }
            Msg::Again(link) => self.bridge_import(&link, true),
            Msg::Wake => {
                self.bridge.woke = 0.;
                self.bridge_match();
                self.bridge_prep();
                self.more_link();
            }
            Msg::Auto => self.bridge_auto(),
        }
    }

    /// A song starts: the lookups step aside a few seconds (its own search goes first), and the imported songs coming up
    /// next — those that really play next: shuffling, its own order — are looked up first, so they start at once (the
    /// page's wantNext).
    pub fn bridge_song(&mut self, _t: &Track, _at: f64) {
        self.bridge.hold = self.t + 6.;
        let next = if self.pl.shuffling() { self.pl.shuffle_order(10) } else { self.pl.queue.iter().skip(self.pl.qi + 1).take(10).cloned().collect() };
        let next: Vec<Track> = self.pl.up_next.iter().chain(&next).take(10).filter(|x| pending(x)).map(bare).collect();
        if !next.is_empty() {
            self.bridge_want(next.into_iter().rev().collect());
        }
    }

    /// A Settings row of this part's: "Imported playlists" — Kept in sync (each one read again once a day for its new
    /// songs: bridge_auto) or As imported (never read again); kept as the page keeps it (netherflow.synclists: "Off").
    pub fn bridge_row(&self, label: &str) -> Option<String> {
        (label == "Imported playlists").then(|| if self.store.get("netherflow.synclists") != "Off" { "Kept in sync" } else { "As imported" }.to_string())
    }

    pub fn bridge_set(&mut self, ctx: &egui::Context, label: &str, v: &str) -> bool {
        let _ = ctx;
        if label != "Imported playlists" {
            return false;
        }
        self.store.set("netherflow.synclists", if v == "Kept in sync" { "" } else { "Off" });
        if v == "Kept in sync" {
            self.bridge_auto();
        }
        true
    }

    /// The tests' --do names: "importpage" (the Import page), "import:<link>" (that link imported), "importauto" (the
    /// imported playlists looked after now, as they are 20 s after the start and every hour); Scan a QR code: "scan",
    /// "scanpic:<picture>" (as if chosen in Windows' box), "scanclose"; Everything from Spotify: "spotmove", "spotpick"
    /// (Choose the file), "spotno", "spotagree", "spotfiles:<a.zip|b.json>" (as if chosen), "spotclose".
    pub fn bridge_named(&self, name: &str, arg: &str) -> Option<Act> {
        Some(match name {
            "importpage" => Act::Page,
            "import" => Act::Import(arg.to_string()),
            "importauto" => Act::Auto,
            "importfile" => Act::More(more::Do::Files(arg.split('|').map(Into::into).collect())),
            "importfinish" => match &self.page {
                Some(View::Playlist(id)) => self.bridge_finish(id)?.1,
                _ => return None,
            },
            "scan" => Act::Scan(scan::Do::Open(scan::Mode::Music)),
            "scanpic" => Act::Scan(scan::Do::File(arg.into())),
            "scanclose" => Act::Scan(scan::Do::Close),
            "spotmove" => Act::Spot(spotify::Do::Open),
            "spotpick" => Act::Spot(spotify::Do::Choose),
            "spotno" => Act::Spot(spotify::Do::No),
            "spotagree" => Act::Spot(spotify::Do::Agree),
            "spotfiles" => Act::Spot(spotify::Do::Files(arg.split('|').map(Into::into).collect())),
            "spotclose" => Act::Spot(spotify::Do::Close),
            _ => return None,
        })
    }

    /// Its lines in the tests' log: how it's going, the last list imported, and its two dialogs'.
    pub fn bridge_log(&self) -> Vec<String> {
        let b = &self.bridge;
        let mut out = Vec::new();
        if !(b.stat.is_empty() && b.last.is_empty() && b.runs.is_empty() && b.matched == 0) {
            out.push(format!("   bridge stat {} | reading {} | waiting {} | matched {} | covers {}", b.stat, b.runs.len(), b.left, b.matched, b.covers));
        }
        if !b.last.is_empty() {
            out.push(format!("   {}", b.last));
        }
        if let Some((words, _)) = self.page.as_ref().and_then(|v| if let View::Playlist(id) = v { self.bridge_finish(id) } else { None }) {
            out.push(format!("   bridge pill {words}"));
        }
        out.extend(self.load_log());
        out.extend(self.scan_log());
        out.extend(self.spot_log());
        out
    }

    // ---------- an import ----------

    // a line the page would toast: said, and shown under the Import page's box (quiet: by itself — nothing said)
    fn bridge_say(&mut self, quiet: bool, words: String) {
        if !quiet {
            self.note(format!("bridge said {words}")); // (the tests' log: each line, however soon the next comes)
            self.bridge.stat = words.clone();
            self.say(words);
        }
    }

    fn bridge_keep(&mut self) {
        let lists = Value::Object(self.bridge.kept.clone());
        self.store.set("netherflow.bridge.lists", lists);
    }

    /// A playlist made from a list of the internet's (Explore's Save to Library: the page's p.src): its link kept as an
    /// import's — read again by Kept in sync, and filled again when that link is imported.
    pub fn bridge_source(&mut self, id: &str, link: &str) {
        let seen: Vec<String> = self.lib.playlist(id).map_or(Vec::new(), |l| l.tracks.iter().map(|t| format!("={}", t.id.trim_start_matches("yt:").trim_start_matches("q:"))).collect());
        let rec = self.bridge.kept.entry(id.to_string()).or_insert_with(|| json!({}));
        (rec["src"], rec["seen"]) = (json!(link), json!(seen)); // (all of it is there: what's taken out from now on stays out)
        self.bridge_keep();
    }

    /// (takeover.rs) The current app's records of its imported playlists, for those here that have none.
    pub fn bridge_take(&mut self, recs: serde_json::Map<String, Value>) {
        for (id, mut r) in recs {
            if self.lib.playlist(&id).is_some() && record_ok(&mut r) {
                self.bridge.kept.entry(id).or_insert(r);
            }
        }
        self.bridge_keep();
    }

    /// A playlist (or album) imported from its link (the page's importPlaylistNow): imported from it before — into
    /// that one again, the songs it lacks; someone waiting — a long list's first 100 at once, its first 500 a moment
    /// after, then more as they're read. quiet: by itself, in the background (a list the service stopped sending).
    fn bridge_import(&mut self, link: &str, quiet: bool) {
        self.bridge_import_as(link, quiet, !quiet);
    }

    /// make: a playlist made for it, even quietly (Everything from Spotify's albums, in the background); not: a list
    /// read again by itself whose playlist is gone isn't made again.
    fn bridge_import_as(&mut self, link: &str, quiet: bool, make: bool) {
        let link = read::link_in(link);
        if link.is_empty() {
            return;
        }
        if ours(&link) {
            if !quiet {
                self.people_open_shared(&self.ctx.clone(), &link);
            }
            return;
        }
        if !quiet && (read::is_song_link(&link) || read::video_in(&link).is_some()) {
            return self.bridge_play(link); // (a song's link: it plays)
        }
        if !read::is_playlist_link(&link) {
            return self.bridge_say(quiet, "That isn't a playlist link NetherFlow can read".into());
        }
        let key = read::link_key(&link);
        if self.bridge.runs.contains_key(&key) {
            return self.bridge_say(quiet, "Already importing that playlist".into());
        }
        let p = self.bridge.kept.iter().find(|(id, r)| r["src"].as_str().is_some_and(|s| read::link_key(s) == key) && self.lib.playlist(id).is_some()).map(|x| x.0.clone());
        // (one an earlier version cut short: just its songs left, nothing read — the page's leftOnly)
        if let Some(id) = p.as_ref().filter(|id| self.bridge.kept[id.as_str()]["left"].as_array().is_some_and(|a| !a.is_empty())) {
            return self.bridge_left(&key, &link, &id.clone(), quiet);
        }
        if !net::on() {
            return self.bridge_say(quiet, "Couldn't connect: check your internet".into());
        }
        if p.is_none() && !make {
            return; // (its rest read again by itself, but the playlist is gone: not made again)
        }
        let (again, mut opened) = (p.is_some(), false);
        if let (Some(id), false) = (&p, quiet) {
            // (imported before: it's there already, all of it — open at once, the list read meanwhile for what's new)
            opened = true;
            let name = self.lib.playlist(id).map_or(String::new(), |l| l.name.clone());
            let ctx = self.ctx.clone();
            self.act(&ctx, crate::Act::Open(View::Playlist(id.clone())));
            self.bridge_say(false, format!("{name}: looking for new songs in it…"));
        } else {
            self.bridge_say(quiet, "Reading the playlist…".into());
        }
        self.bridge.runs.insert(key.clone(), Run { link: link.clone(), p, again, quiet, opened, ..Default::default() });
        let (tx, ctx, heads) = (self.tx.clone(), self.ctx.clone(), !quiet && !again);
        std::thread::spawn(move || {
            let send = |part, r: Result<read::List, String>| {
                let _ = tx.send(crate::Msg::Bridge(Msg::Read(key.clone(), part, r.map(|l| (rows(&l), l)))));
                ctx.request_repaint();
            };
            let mut tell = |l: &read::List| {
                if heads {
                    send(true, Ok(l.clone()));
                }
                true
            };
            let mut go = || read::read(&link, quiet, &mut tell);
            let r = if quiet { net::behind(go) } else { go() };
            send(false, r);
        });
    }

    // a list read, or as much of it as has come (part: a long one's songs so far, the rest on its way)
    fn bridge_read(&mut self, key: String, part: bool, r: Result<(Vec<Row>, read::List), String>) {
        let Some(run) = self.bridge.runs.get(&key) else { return };
        let (quiet, had) = (run.quiet, run.p.as_ref().and_then(|id| self.lib.playlist(id)).map_or(0, |l| l.tracks.len()));
        // (the service's own name for it, as it's said and as the playlist's: on one line, 80 letters at most)
        let r = r.map(|(rows, mut pl)| {
            pl.name = pl.name.chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().into();
            (rows, pl)
        });
        let r = match r {
            // (a long list's first 100, its first 500, then twice as many each time: in at once, playable, the rest on its way)
            Ok((rows, pl)) if part => {
                let Some(id) = (if pl.tracks.is_empty() { None } else { self.bridge_fill(&key, &pl, rows, true, false) }).and_then(|_| self.bridge.runs.get(&key)?.p.clone()) else { return };
                // (a short list's: all its songs are in, only their covers and albums to come. Else cut short till all of it
                // is in: the app closed now, the rest comes at its next start)
                let whole = pl.all > 0 && pl.tracks.len() + pl.gone.len() >= pl.all;
                if !whole {
                    self.bridge.kept[&id]["cut"] = json!(true);
                    self.bridge_keep();
                }
                if !self.bridge.runs.get_mut(&key).is_none_or(|r| std::mem::replace(&mut r.opened, true)) {
                    let ctx = self.ctx.clone();
                    self.act(&ctx, crate::Act::Open(View::Playlist(id)));
                }
                let of = if pl.all > 0 { format!(" of {}", grouped(pl.all)) } else { String::new() };
                if had < 500 {
                    self.bridge_say(quiet, format!("{}: {}{of} {} ready to play{}", pl.name, grouped(pl.tracks.len()), if pl.all.max(pl.tracks.len()) == 1 { "song" } else { "songs" }, if whole { "" } else { " | the rest on its way" }));
                } // (those after: its loader's number grows — bridge/load.rs)
                return;
            }
            Ok((_, pl)) if pl.tracks.is_empty() => Err("empty".to_string()),
            r => r,
        };
        let cut = |b: &State, id: &str| b.kept.get(id).is_some_and(|r| r["cut"] == true);
        let (rows, pl) = match r {
            Ok(x) => x,
            Err(e) => {
                let run = self.bridge.runs.remove(&key).unwrap();
                // (some of its songs in already: kept, and the rest read again by itself, a little later each time)
                if let Some(l) = run.p.as_ref().filter(|id| cut(&self.bridge, id)).and_then(|id| self.lib.playlist(id)) {
                    let (id, words) = (l.id.clone(), format!("{}: {} {} | the rest comes by itself", l.name, grouped(l.tracks.len()), are_in(l.tracks.len())));
                    self.bridge_rest(&id, &run.link);
                    return self.bridge_say(quiet, words);
                }
                return self.bridge_say(quiet, read_error(&e));
            }
        };
        // (a Spotify short link to a song: it plays)
        if pl.song && !pl.tracks[0].title.is_empty() {
            let run = self.bridge.runs.remove(&key).unwrap();
            if !quiet {
                self.bridge_say(false, "Opening the song…".into());
                let _ = self.tx.send(crate::Msg::Bridge(Msg::Song(run.link, Ok(pending_track(&pl.tracks[0])))));
            }
            return;
        }
        let got = self.bridge_fill(&key, &pl, rows, pl.partial, false);
        let run = self.bridge.runs.remove(&key).unwrap();
        let (Some(got), Some(id)) = (got, run.p.clone()) else { return }; // (deleted while it was read: not brought back)
        let was_cut = cut(&self.bridge, &id);
        self.bridge.kept[&id]["synced"] = json!(crate::epoch_ms() as u64); // (read today)
        // (imported again: every song of it still waiting looked for anew)
        if !quiet && run.again {
            for w in &got.waiting {
                self.bridge.tried.remove(w);
                self.bridge.nofit.remove(w);
            }
            if let Some(prep) = self.bridge.kept.get_mut(&id).and_then(|r| r.get_mut("prep")) {
                prep["miss"] = json!([]);
            }
        }
        self.bridge_look();
        // (every list's covers come slowly ahead (bridge_prep); 20 or more bare songs: said how far, and when all are in)
        let (name, n, bare) = self.lib.playlist(&id).map_or((String::new(), 0, 0), |l| (l.name.clone(), l.tracks.len(), l.tracks.iter().filter(|t| pending(t) && t.art.is_empty()).count()));
        let rec = &mut self.bridge.kept[&id];
        if rec["prep"].is_null() && bare >= 20 {
            rec["prep"] = json!({ "miss": [] });
        }
        // (the service stopped sending the rest: read again by itself)
        if pl.partial {
            self.bridge_rest(&id, &run.link);
        } else if let Some(r) = rec.as_object_mut() {
            r.remove("rest");
            r.remove("cut");
        }
        self.bridge_keep();
        self.bridge_prep();
        self.bridge.last = format!("import {:?} | {n} songs | from {}", pl.name, pl.from);
        self.note(format!("bridge {}", self.bridge.last));
        let added = format!("{} new song{} added", grouped(got.new), if got.new == 1 { "" } else { "s" });
        if run.sync {
            if got.new > 0 {
                self.bridge_say(false, format!("{name}: {added}")); // (kept in sync: said only when there's something new)
            }
            return;
        }
        // (how many of its songs are in, and what became of the others)
        let all = pl.all.max(pl.tracks.len() + pl.gone.len());
        let in_ = grouped(if pl.partial { got.all.max(n.min(pl.all)) } else { got.all });
        let mut words = if pl.partial && pl.all == 0 { format!("{in_} {}", are_in(got.all)) } else { format!("{in_} of {} {}", grouped(all), are_in(all)) };
        words += &if pl.partial { " | the rest comes by itself".into() } else { gone_words(&pl.gone, pl.from) };
        if run.again && !quiet {
            words = format!("{} | {words}", if got.new > 0 { added } else { "nothing new in it".into() });
        }
        self.bridge_say(quiet && !(was_cut && !pl.partial), format!("{name}: {words}")); // (its rest come by itself, all of it: said)
        if let Some(t) = self.toast.as_mut().filter(|_| !pl.gone.is_empty()) {
            t.2 += 3.; // (what's missing: longer to read)
        }
        if !quiet && !run.opened {
            let ctx = self.ctx.clone();
            self.act(&ctx, crate::Act::Open(View::Playlist(id)));
        }
    }

    /// A playlist an earlier version cut short (its record's left: the songs it hadn't got to, as the service listed
    /// them, brought over by the takeover): its pill's words and press. None: not one.
    pub(crate) fn bridge_finish(&self, id: &str) -> Option<(String, Act)> {
        let r = self.bridge.kept.get(id)?;
        let n = r["left"].as_array().map_or(0, Vec::len);
        let src = r["src"].as_str().filter(|_| n > 0)?;
        Some((format!("Finish import | {n} left"), Act::Finish(src.to_string())))
    }

    // its songs left, in now — at the end of it, matched as any import's are — and the left gone (the page's leftOnly
    // fill): nothing read again
    fn bridge_left(&mut self, key: &str, link: &str, id: &str, quiet: bool) {
        let Some(name) = self.lib.playlist(id).map(|l| l.name.clone()) else { return };
        let tracks = self.bridge.kept[id]["left"].as_array().into_iter().flatten().map(left_song).collect();
        let pl = read::List { name: name.clone(), tracks, ..Default::default() };
        self.bridge.runs.insert(key.to_string(), Run { link: link.to_string(), p: Some(id.to_string()), quiet, opened: true, ..Default::default() });
        let got = self.bridge_fill(key, &pl, rows(&pl), true, true);
        self.bridge.runs.remove(key);
        let Some(got) = got else { return self.bridge_say(quiet, "None of its songs could be found here".into()) };
        if let Some(r) = self.bridge.kept.get_mut(id).and_then(Value::as_object_mut) {
            r.remove("left");
            r.remove("rest");
        }
        self.bridge_look();
        let (n, bare) = self.lib.playlist(id).map_or((0, 0), |l| (l.tracks.len(), l.tracks.iter().filter(|t| pending(t) && t.art.is_empty()).count()));
        let rec = self.bridge.kept.entry(id.to_string()).or_insert_with(|| json!({}));
        if rec["prep"].is_null() && bare >= 20 {
            rec["prep"] = json!({ "miss": [] });
        }
        self.bridge_keep();
        self.bridge_prep();
        self.bridge_say(quiet, format!("{name}: {0} of {0} {1}", grouped(n), are_in(n)));
    }

    // a list cut short: its rest read again by itself — 30 s from now, then 1, 2, 4… minutes; after eight tries with the
    // look after the imported playlists, at each start and once a day (bridge_next) —, till all of it is in
    fn bridge_rest(&mut self, id: &str, link: &str) {
        let rec = self.bridge.kept.entry(id.to_string()).or_insert_with(|| json!({}));
        let rest = rec["rest"].as_u64().unwrap_or(0) + 1;
        (rec["rest"], rec["cut"]) = (json!(rest), json!(true));
        self.bridge_keep();
        if rest <= 8 {
            self.bridge_again(link.to_string(), rest_gap() * 2f64.powi(rest as i32 - 1));
        }
    }

    fn bridge_again(&self, link: String, secs: f64) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs_f64(secs));
            let _ = tx.send(crate::Msg::Bridge(Msg::Again(link)));
            ctx.request_repaint();
        });
    }

    /// The imported playlists, looked after by themselves (20 s after the start, then every hour, and as Settings' Kept
    /// in sync is turned on: the page's autoImports): one cut short — the service stopped sending, the app closed before
    /// the rest came —, read again; and, kept in sync, each one's link read again once a day — gently, one at a time —
    /// for the songs new in it since it was last read (one taken out here stays out: bridge_fill). And every song still
    /// waiting looked up.
    // ponytail: not when the connection comes back (the page's 'online'): the next hour's pass
    pub(crate) fn bridge_auto(&mut self) {
        if !net::on() || !self.about_agreed() {
            return; // (the terms agreed to: about.rs begins it)
        }
        self.bridge.done.clear();
        self.bridge_next();
        self.bridge_look();
        self.more_link();
    }

    // the next imported playlist due a read in this pass (one at a time: the next when it's done)
    fn bridge_next(&mut self) {
        if !net::on() || self.bridge.runs.values().any(|r| r.auto) {
            return;
        }
        let (sync, now, room) = (self.store.get("netherflow.synclists") != "Off", crate::epoch_ms() as u64, net::room());
        loop {
            let due = self.bridge.kept.iter().filter(|(id, _)| !self.bridge.done.contains(*id) && self.lib.playlist(id).is_some()).find_map(|(id, r)| {
                let (src, rest, old) = (r["src"].as_str()?, r["rest"].as_u64().unwrap_or(0), now.saturating_sub(r["synced"].as_u64().unwrap_or(0)) > 86_400_000);
                // (cut short — or an import never read whole, an earlier version closed as it came in: no marks, no day —; an
                // earlier version's Finish import)
                let half = r["seen"].is_null() && r["synced"].is_null() && self.lib.playlist(id).is_some_and(|l| l.src.is_empty());
                let cut = r["cut"] == true || rest > 0 || half || r["left"].as_array().is_some_and(|a| !a.is_empty());
                if !(cut && rest <= 8 || (cut || sync) && old) {
                    return None;
                }
                if !room && of_youtube(src) {
                    net::leave_room();
                    return None;
                }
                Some((id.clone(), src.to_string(), !cut))
            });
            let Some((id, src, sync)) = due else { return };
            self.bridge.done.insert(id.clone());
            let key = read::link_key(&read::link_in(&src));
            if self.bridge.runs.contains_key(&key) {
                continue; // (being read already)
            }
            let rec = &mut self.bridge.kept[&id];
            rec["synced"] = json!(now); // (tried today: not again till tomorrow, read or not)
            if !sync {
                rec["cut"] = json!(true);
            }
            self.bridge_keep();
            self.bridge_import(&src, true);
            if let Some(r) = self.bridge.runs.get_mut(&key) {
                (r.auto, r.sync) = (true, sync);
                return;
            }
        }
    }

    /// Into the library: every song of a list read, in its order (placed) — Apple's and YouTube's as they are, the rest
    /// the library's own when it has that very song (its name, first artist, length and version), else waiting. Those
    /// there already keep their place, one still waiting gets what's known of it now; one taken out here since the last
    /// read stays out, unless the person imports it again. `part`: only some of the list (a long one's first songs, a
    /// page that didn't come); `end`: put after all the songs there. None: no song at all, or the playlist deleted
    /// while it was read.
    fn bridge_fill(&mut self, key: &str, pl: &read::List, rows: Vec<Row>, part: bool, end: bool) -> Option<Filled> {
        // (`whole`: what was taken out here comes back too — asked for again by the person, or left by an earlier version)
        let (link, p, whole, sync) = self.bridge.runs.get(key).map(|r| (r.link.clone(), r.p.clone(), end || r.again && !r.quiet, r.sync))?;
        let base: Vec<Track> = match &p {
            Some(id) => self.lib.playlist(id)?.tracks.clone(),
            None => Vec::new(),
        };
        // (what the list held at its last read, as many times; an earlier version's marks say a song's name alone, and
        // its other versions, which it left out, had the same: out only when no song of that name is here)
        let seen: Vec<String> = p.as_ref().and_then(|id| self.bridge.kept.get(id)?["seen"].as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        // (kept in sync, with no marks yet — saved from Explore by an earlier version —: what's new in it is from now on)
        let none = sync && p.as_ref().is_some_and(|id| self.bridge.kept.get(id).is_none_or(|r| r["seen"].is_null()));
        let old: HashSet<&str> = seen.iter().map(String::as_str).filter(|m| !m.starts_with('=')).collect();
        let here: HashSet<String> = if old.is_empty() { HashSet::new() } else { base.iter().map(|t| song_key(&t.title, &t.artist)).collect() };
        let mut held: HashMap<&str, usize> = HashMap::new();
        for m in &seen {
            *held.entry(m).or_default() += 1;
        }
        let (mut marks, mut out, mut fresh) = (Vec::with_capacity(rows.len()), Vec::with_capacity(rows.len()), Vec::new()); // (fresh: marks it hadn't at its last read)
        let rows: Vec<(Vec<String>, Track, bool)> = (rows.into_iter())
            .map(|Row { mark: m, key: k, is: x, waits: t }| {
                let mut ids: Vec<String> = x.iter().map(|x| x.id.clone()).chain([t.id.clone()]).collect();
                if x.is_none() {
                    ids.extend(uploads::known_for(&t, &[]).map(|v| format!("yt:{v}"))); // (what it was matched to since)
                }
                let had = match held.get_mut(m.as_str()).filter(|n| **n > 0) {
                    Some(n) => {
                        *n -= 1;
                        true
                    }
                    None => {
                        fresh.push(m.clone());
                        !old.is_empty() && old.contains(read::hash36(&k).as_str()) && !here.contains(&k)
                    }
                };
                marks.push(m);
                out.push((x, k));
                (ids, t, (had || none) && !whole)
            })
            .collect();
        let puts = placed(&base, &rows, end);
        let bare: HashSet<String> = base.iter().filter(|x| x.art.is_empty()).map(|x| x.id.clone()).collect();
        let mut own = self.bridge.own.take(); // (one of several lists: more_in keeps them all in the end)
        let several = own.is_some();
        own = own.or_else(|| self.bridge.runs.get_mut(key)?.own.take());
        let (mut waiting, mut new, mut all) = (Vec::new(), Vec::new(), 0);
        // (each song with its place: the playlist's own, then the new ones after it)
        let mut t: Vec<((usize, usize), Track)> = base.into_iter().enumerate().map(|(i, x)| ((i + 1, 0), x)).collect();
        for (j, (((x, k), (_, mine, _)), put)) in out.into_iter().zip(rows).zip(puts).enumerate() {
            all += usize::from(put != Put::Out);
            if put == Put::Out || matches!(put, Put::Was(i) if !pending(&t[i].1) || self.saved_here(&t[i].1)) {
                continue;
            }
            let m = x.unwrap_or_else(|| own.get_or_insert_with(|| Own::of(&self.lib)).or(&k, mine));
            let k = match put {
                Put::Was(i) if pending(&m) => {
                    // (still waiting: the cover and the album it hadn't)
                    let x = &mut t[i].1;
                    for (a, b) in [(&mut x.art, m.art), (&mut x.album, m.album)] {
                        if a.is_empty() {
                            *a = b;
                        }
                    }
                    i
                }
                Put::Was(i) => {
                    t[i].1 = m;
                    i
                }
                Put::New(here) => {
                    new.push(m.clone());
                    t.push(((here, j + 1), m));
                    t.len() - 1
                }
                Put::Out => continue,
            };
            if pending(&t[k].1) {
                waiting.push(t[k].1.id.clone());
            }
        }
        if t.is_empty() {
            return None;
        }
        t.sort_by_key(|x| x.0);
        let t: Vec<Track> = t.into_iter().map(|x| x.1).collect();
        let none = self.bridge.nocover.len() + self.bridge.was.len();
        for x in t.iter().filter(|x| !x.art.is_empty() && bare.contains(&x.id)) {
            self.covers.remove(&x.id); // (a cover it has now, drawn bare before: asked for)
            self.playing_art(&x.id, &x.art);
            if self.bridge.nocover.remove(&x.id) | self.bridge.was.remove(&x.id) {
                crate::screen::bare(&x.id, false);
            }
        }
        if self.bridge.nocover.len() + self.bridge.was.len() < none {
            self.bridge_looked(true);
        }
        let id = p.unwrap_or_else(|| self.lib.new_playlist(&pl.name, crate::epoch_ms()));
        // (played from as it fills in: what's new joins the queue — shuffling, among the songs to pick)
        let new_ = new.len();
        if self.from.as_ref() == Some(&View::Playlist(id.clone())) {
            self.pl.queue.extend(new);
        }
        if let Some(l) = self.lib.playlists.iter_mut().find(|l| l.id == id) {
            l.tracks = t;
        }
        // (its link kept: imported again, it's this one that's filled; and what it held, to tell what's new in it from
        // what was taken out here — read in part, what it held before too)
        let seen = if part { seen.into_iter().chain(fresh).collect() } else { marks };
        let rec = self.bridge.kept.entry(id.clone()).or_insert_with(|| json!({}));
        (rec["src"], rec["seen"]) = (json!(link), json!(seen));
        if several {
            self.bridge.own = own.take();
        }
        if let Some(r) = self.bridge.runs.get_mut(key) {
            (r.p, r.own) = (Some(id), own);
        }
        if !several {
            self.keep_lib();
            self.bridge_keep();
            self.store.soon();
        }
        Some(Filled { waiting, all, new: new_ })
    }

    // ---------- a song's link: it plays (the page's playSongLink) ----------

    fn bridge_play(&mut self, link: String) {
        self.bridge_say(false, "Opening the song…".into());
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = song_of_link(&link);
            let _ = tx.send(crate::Msg::Bridge(Msg::Song(link, r)));
            ctx.request_repaint();
        });
    }

    /// A list's link typed in Search (find_now, its search's number): Spotify's short one read first, as the page's
    /// runSearch reads it — a song's plays at once (Msg::Short); anything else as it is.
    pub fn bridge_short(&mut self, gen: u64, term: &str) {
        let lk = read::link_in(term);
        if !read::is_spotify_short(&lk) {
            return;
        }
        self.finder.stat = OPENING.into();
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let t = read::read(&lk, false, &mut |_| false).ok().filter(|pl| pl.song).and_then(|pl| pl.tracks.first().filter(|t| !t.title.is_empty()).map(pending_track));
            let _ = tx.send(crate::Msg::Bridge(Msg::Short(gen, lk, t)));
            ctx.request_repaint();
        });
    }

    /// A link from Search — a single song's or a session's typed, or its pill pressed (link_words). true: it is a link
    /// this part reads (a playlist's, an album's, a song's, a shared list's) and it has taken it, the box emptied. A song's
    /// plays, Search closed; a list's opens Import, being read.
    pub fn bridge_link(&mut self, ctx: &egui::Context, term: &str) -> bool {
        let lk = read::link_in(term);
        let song = read::video_in(&lk).is_some() || read::is_song_link(&lk);
        if !song && !read::is_playlist_link(&lk) && !ours(&lk) {
            return false;
        }
        (self.finder.q, self.finder.sent) = (String::new(), String::new()); // (the search box emptied: never searched for)
        if song {
            (self.page, self.menu) = (None, None);
            self.bridge_play(lk);
        } else if ours(&lk) {
            // (one of the app's own links: Search closed, as the page's "Import this playlist" closes it — a list read
            // and opened, a song's own played, a session joined)
            (self.page, self.menu) = (None, None);
            self.people_open_shared(ctx, &lk);
        } else {
            self.act(ctx, crate::Act::Open(View::Import));
            self.bridge.q = lk.clone();
            self.bridge_import(&lk, false);
        }
        true
    }

    // ---------- the lookups (many.rs) ----------

    /// A song drawn in a row (song_row; the phone's, by its cover asked for): one not matched yet is wanted now — the
    /// latest first.
    pub fn bridge_seen(&mut self, id: &str) {
        let b = &mut self.bridge;
        if id.starts_with("q:") && !b.shown.contains(id) {
            if b.shown.len() > 60 {
                b.shown.clear(); // (scrolled past: those still there are drawn again)
            }
            b.shown.insert(id.to_string());
        }
        if id.starts_with("q:") && !b.tried.contains(id) && !b.nofit.contains(id) && !b.want.iter().any(|x| x.id == id) {
            let t = std::iter::once(&self.lib.liked).chain(self.lib.playlists.iter().map(|p| &p.tracks)).flatten().find(|t| t.id == id).map(bare);
            self.bridge_want(t.into_iter().collect());
        }
    }

    fn bridge_want(&mut self, l: Vec<Track>) {
        let b = &mut self.bridge;
        b.want.retain(|x| !l.iter().any(|t| t.id == x.id));
        let had = b.want.len();
        b.want.extend(l.into_iter().filter(|t| !b.tried.contains(&t.id) && !b.nofit.contains(&t.id)));
        if b.want.len() == had {
            return;
        }
        b.want.drain(..b.want.len().saturating_sub(40)); // (what was scrolled past long ago: found with all the others)
        b.idle = false;
        self.bridge_match();
    }

    // every song waiting in the library is looked up from now on (an import's just in; the pass that looks after them)
    fn bridge_look(&mut self) {
        (self.bridge.stale, self.bridge.all, self.bridge.idle) = (true, true, false);
        self.bridge_match();
    }

    // two at a time, a song starting first: what's on the screen or next, then whatever finds the most of all the others
    // (many.rs) — as often as YouTube lets them (net.rs)
    fn bridge_match(&mut self) {
        if !net::on() || !self.about_agreed() {
            return;
        }
        // (a list just in goes to the lookups at once, also while they wait for their hour: a song the library has already
        // is put in place with nothing asked)
        let until = if self.bridge.stale { self.bridge.hold } else { self.bridge.wait.max(self.bridge.hold) };
        if self.t < until {
            return self.bridge_wake(until);
        }
        while self.bridge.live < 2 && !self.bridge.idle && (self.bridge.stale || self.t >= self.bridge.wait) {
            // (each song waiting, once, and whether it's to be looked for by its name: one YouTube Music hasn't isn't)
            let all = || self.lib.liked.iter().chain(self.lib.playlists.iter().flat_map(|l| &l.tracks));
            let (b, mut had) = (&self.bridge, HashSet::new());
            let songs: Option<Vec<(Track, bool)>> = b.stale.then(|| all().filter(|t| pending(t) && had.insert(&t.id)).map(|t| (bare(t), !b.nofit.contains(&t.id) && !b.tried.contains(&t.id))).collect());
            // (and those found already, for other lists: the same song isn't looked up again — only those whose names begin
            // as one waiting does, so a library's thousands aren't all copied)
            let begins = |t: &Track| t.title.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty()).unwrap_or("").to_lowercase();
            let want: HashSet<String> = songs.iter().flatten().map(|(t, _)| begins(t)).collect();
            let have = if want.is_empty() { Vec::new() } else { all().filter(|t| !pending(t) && t.ep.is_empty() && want.contains(&begins(t))).cloned().collect() };
            let b = &mut self.bridge;
            (b.live, b.stale) = (b.live + 1, false);
            let news = many::News { songs, have, first: b.want.clone(), all: b.all };
            let (plan, tx, ctx) = (b.plan.clone(), self.tx.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(crate::Msg::Bridge(Msg::Many(many::one(&plan, news))));
                ctx.request_repaint();
            });
        }
    }

    // the songs an answer found, put in place in one go wherever they are (the playlists, each time one's there; Liked
    // songs, unless they have it by that id already: it stays as it is then), each upload kept: for when it plays, and so
    // it's never looked up again. One saved offline as it is: left so
    fn bridge_place(&mut self, found: Vec<(String, Track)>) {
        let mut put = HashMap::new();
        for (id, m) in found {
            if !m.yt.is_empty() {
                uploads::keep(&id, Yt { id: m.yt.clone(), dur: m.dur, ..Default::default() });
            }
            if !self.saved_here(&Track { id: id.clone(), ..Default::default() }) {
                put.insert(id, m);
            }
        }
        if put.is_empty() {
            return;
        }
        let ids: HashSet<&str> = put.values().map(|m| m.id.as_str()).collect();
        let (mut had, mut here): (HashSet<String>, HashSet<&str>) = (self.lib.liked.iter().filter(|t| ids.contains(t.id.as_str())).map(|t| t.id.clone()).collect(), HashSet::new());
        let lists = std::iter::once((&mut self.lib.liked, true)).chain(self.lib.playlists.iter_mut().map(|p| (&mut p.tracks, false)));
        for (t, liked) in lists.flat_map(|(l, liked)| l.iter_mut().map(move |t| (t, liked))) {
            let Some((id, m)) = put.get_key_value(&t.id) else { continue };
            here.insert(id);
            if !liked || had.insert(m.id.clone()) {
                *t = m.clone();
            }
        }
        self.bridge.stale |= here.len() < put.len(); // (one gone from the library since: those still waiting told again)
        self.bridge.matched += put.len();
        self.keep_lib();
    }

    // ---------- a big list's covers (the page's prepPump) ----------

    // a list whose covers are got: its name and songs (Liked songs: LIKED)
    fn prep_list(&self, id: &str) -> Option<(String, &[Track])> {
        if id == LIKED {
            return Some(("Liked songs".into(), &self.lib.liked));
        }
        self.lib.playlist(id).map(|l| (l.name.clone(), &l.tracks[..]))
    }

    // a song still waiting for its cover (the page's prepWaits)
    fn prep_waits(&self, t: &Track, miss: &HashSet<String>) -> bool {
        pending(t) && t.art.is_empty() && !miss.contains(&t.id) && !self.bridge.nocover.contains(&t.id) && !self.saved_here(t)
    }

    // a song YouTube Music had nothing for (cover: Apple had no cover of it): kept, so it isn't asked for again
    fn bridge_none(&mut self, cover: bool, id: String) {
        if cover {
            crate::screen::bare(&id, true); // (looked for: its rows may say so)
            self.bridge.was.remove(&id);
        }
        let set = if cover { &mut self.bridge.nocover } else { &mut self.bridge.nofit };
        if set.insert(id) {
            self.bridge_looked(cover);
        }
    }
    fn bridge_looked(&mut self, cover: bool) {
        let (set, key) = if cover { (&self.bridge.nocover, BARE) } else { (&self.bridge.nofit, "netherflow.bridge.nofit") };
        let mut all: Vec<&String> = set.iter().collect();
        all.sort();
        let keep: Vec<&String> = all.into_iter().rev().take(8000).collect();
        self.store.set(key, json!(keep));
        if cover {
            self.store.set(WAS, json!(self.bridge.was));
        }
    }

    // one at a time, every 5 s, none for 8 s after the app last asked Apple for itself — a search, an artist's page,
    // Explore's lists — as the page's itunesAt (Apple's room is the person's first), nor while it rests; the songs on the
    // screen first, then those never asked for (a new list's), then the others, Liked songs before the lists, as the page's
    // prepTargets; a list done: said
    fn bridge_prep(&mut self) {
        if self.bridge.prep_live || !net::on() {
            return;
        }
        if !self.about_agreed() {
            return self.bridge_wake(self.t + 5.); // (once the terms are agreed to)
        }
        if crate::phone::metered() {
            return self.bridge_wake(self.t + 60.); // (a phone's: on Wi-Fi alone)
        }
        let lists: Vec<String> = std::iter::once(LIKED.to_string()).chain(self.lib.playlists.iter().map(|p| p.id.clone())).collect();
        let had = |a: &Self, id: &str| a.bridge.kept.get(id).map_or_else(HashSet::new, |r| miss_of(&r["prep"]));
        for id in &lists {
            let miss = had(self, id);
            let left = self.prep_list(id).map(|(name, l)| (name, l.iter().any(|t| self.prep_waits(t, &miss))));
            if left.as_ref().is_some_and(|l| l.1) {
                continue;
            }
            // (every cover in — or the list's gone: said, and it's done)
            let Some(r) = self.bridge.kept.get_mut(id).and_then(Value::as_object_mut).filter(|r| r.contains_key("prep")) else { continue };
            r.remove("prep");
            self.bridge_keep();
            if let Some((name, _)) = left {
                self.bridge_say(false, format!("{name}: every cover in{}", match miss.len() { 0 => String::new(), 1 => " (one song gets its cover when played)".into(), n => format!(" ({n} get theirs when played)") }));
            }
        }
        let at = self.bridge.prep_at.max(search::asked_ago().map_or(0., |ago| self.t + 8. - ago)).max(self.t + net::apple_rest());
        if self.t < at {
            return self.bridge_wake(at);
        }
        let first: [fn(&State, &str) -> bool; 3] = [|b, id| b.shown.contains(id), |b, id| !b.was.contains(id), |_, _| true];
        let next = first.iter().find_map(|f| {
            lists.iter().find_map(|id| {
                let miss = had(self, id);
                self.prep_list(id)?.1.iter().find(|t| pending(t) && f(&self.bridge, &t.id) && self.prep_waits(t, &miss)).map(|t| (id.clone(), t.clone()))
            })
        });
        if let Some((id, t)) = next {
            self.prep_ask(id, t);
        }
    }
    fn prep_ask(&mut self, id: String, t: Track) {
        (self.bridge.prep_live, self.bridge.prep_at) = (true, self.t + prep_gap());
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = cover_find(&t);
            let _ = tx.send(crate::Msg::Bridge(Msg::Cover(id, t.id.clone(), r)));
            ctx.request_repaint();
        });
    }

    // the matcher and the covers looked at again at `at` (one wait at a time: the sooner kept)
    fn bridge_wake(&mut self, at: f64) {
        if self.bridge.woke > self.t && self.bridge.woke <= at + 0.05 {
            return;
        }
        self.bridge.woke = at;
        let (tx, ctx, ms) = (self.tx.clone(), self.ctx.clone(), ((at - self.t).max(0.) * 1000.) as u64 + 50);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            let _ = tx.send(crate::Msg::Bridge(Msg::Wake));
            ctx.request_repaint();
        });
    }

    // ---------- its page ----------

    /// Its page (View::Import), over the whole window, laid out as Search's: Back, the box a link is pasted into (a
    /// poster's letters), the line that says how it's going, the Import button and the other ways in (their dialogs over
    /// it: Scan a QR code, Everything from Spotify).
    pub fn bridge_page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, _room: &mut u32) {
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        // (one of its dialogs open: nothing under it takes a key — Esc closes it)
        let over = self.bridge.scan.open.is_some() || self.bridge.spot.open.is_some();
        let shut = over && scan::keys(&ctx);
        let fresh = self.t - self.bridge.drawn > 0.25; // (just opened: the box takes the keys)
        self.bridge.drawn = self.t;
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        if !crate::themes::look::slab(&p, &th, c.s, 0., 1.) {
            p.rect_filled(c.s, 0., th.bg);
        }

        // ---------- the top line ----------
        let back = link(ui, &p, "imp-back", pos2(pad, 36.4), "← Back", th.ink);
        let esc = lbl("esc", th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(&p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(&p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(crate::Act::Back);
        }
        crate::ui::kind(&p, lbl("Import", th.ink(0.5)), w, c.h, pad, self.full_k);

        // ---------- the box: a poster's letters, smaller once something's in it ----------
        let typed = !self.bridge.q.trim().is_empty();
        let fs = if typed { (0.05 * w).clamp(30., 72.) } else { (0.10 * w).clamp(44., 160.) };
        let top = 64.8 + if typed { 0.01 } else { 0.04 } * h;
        let font = egui::FontId::new(fs, egui::FontFamily::Name("poster".into()));
        let ink = th.ink;
        // (as tall as the face's own line, .08em under it, then its line: Search's, find.rs)
        let lh = ui.fonts_mut(|f| f.layout_no_wrap("A".into(), font.clone(), ink)).rows.first().and_then(|r| r.glyphs.first()).map_or(1.08 * fs, |g| g.font_ascent.round() + (g.font_height - g.font_ascent).round());
        let field = Rect::from_min_size(pos2(pad, top), vec2(w - 2. * pad, lh));
        // (shown in capitals, kept as pasted: a link's letters are its own)
        let mut capitals = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
            let up: String = text.as_str().chars().map(|ch| { let mut u = ch.to_uppercase(); match (u.next(), u.next()) { (Some(a), None) => a, _ => ch } }).collect();
            let format = egui::TextFormat { font_id: egui::FontId::new(fs, egui::FontFamily::Name("poster".into())), color: ink, extra_letter_spacing: 0.01 * fs, line_height: Some(lh), ..Default::default() };
            ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section(up, format)))
        };
        let hint = egui::text::LayoutJob::single_section("PASTE A LINK".into(), egui::TextFormat { font_id: font.clone(), color: th.ink(0.16), extra_letter_spacing: 0.01 * fs, line_height: Some(lh), ..Default::default() });
        if !over {
            self.more_paste(&ctx);
        }
        let resp = ui
            .scope(|ui| {
                field_look(ui, &th);
                ui.set_clip_rect(p.clip_rect());
                let edit = egui::TextEdit::singleline(&mut self.bridge.q).font(font.clone()).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(field.width()).hint_text(hint).layouter(&mut capitals);
                ui.put(field, edit)
            })
            .inner;
        if over {
            resp.surrender_focus();
        } else if std::mem::take(&mut self.bridge.focus) || fresh {
            resp.request_focus();
        }
        let enter = resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
        let line = field.bottom() + 0.08 * fs;
        p.hline(pad..=w - pad, line + 0.5, Stroke::new(1., if resp.has_focus() { th.a } else { th.hair() }));

        // ---------- how it's going ----------
        let stat = if self.bridge.stat.is_empty() { more::LINE } else { self.bridge.stat.as_str() };
        lbl(stat, th.a).max(w - 2. * pad).paint(&p, pos2(pad, line + 14. + 8.4), Align2::LEFT_CENTER);

        // ---------- Import, and the other ways in ----------
        let y = line + 14. + 16.8 + 14.;
        p.hline(pad..=w - pad, y + 0.5, Stroke::new(1., th.hair()));
        let mut x = pad + 12.;
        let by = y + 22.;
        let btns: [(Option<&'static icons::Icon>, &str, Option<crate::Act>); 4] = [
            (None, "Import", typed.then(|| crate::Act::Bridge(Act::Import(self.bridge.q.clone())))),
            (Some(&icons::QR), "Scan a QR code", Some(crate::Act::Bridge(Act::Scan(scan::Do::Open(scan::Mode::Music))))),
            (Some(&icons::LINE_HEART), "Everything from Spotify", Some(crate::Act::Bridge(Act::Spot(spotify::Do::Open)))),
            (Some(&icons::PLUS), "Open a file", Some(crate::Act::Bridge(Act::More(more::Do::Pick)))),
        ];
        for (i, (ic, words, act)) in btns.into_iter().enumerate() {
            let pill = ic.is_none();
            let tw = lbl(words, th.ink).w(if pill { 500. } else { 300. }).width(&p);
            let r = Rect::from_min_size(pos2(x, by + if pill { 0. } else { 1. }), if pill { vec2(tw + 40., 38.8) } else { vec2(tw + 55., 36.8) });
            x = r.right() + 18.;
            let id = format!("imp-b{i}");
            let hr = ui::hit(ui, &id, r, words);
            let on = ctx.animate_bool_with_time(egui::Id::unique((&id, "h")), hr.hovered(), crate::cursor::secs(0.2));
            if pill {
                // (the page's pill: the mood's colour, dim until there's a link to import)
                let ink = crate::themes::look::bead(&p, &th, r, true, on, typed).unwrap_or_else(|| {
                    p.rect_filled(r, crate::themes::look::ends(r), fade(ui::mix(th.a, th.ink, 0.18 * on), if typed { 1. } else { 0.35 }));
                    th.bg
                });
                lbl(words, ink).w(500.).paint(&p, r.center(), Align2::CENTER_CENTER);
            } else {
                let ink = crate::themes::look::bead(&p, &th, r, false, on, true).unwrap_or_else(|| {
                    p.rect_filled(r, crate::themes::look::ends(r), fade(th.a, 0.14 * on));
                    p.rect_stroke(r, crate::themes::look::ends(r), Stroke::new(1., th.a), StrokeKind::Inside);
                    th.a
                });
                if let Some(ic) = ic {
                    self.icons.paint(&p, ic, pos2(r.left() + 21.5, r.center().y), 15., ink);
                }
                lbl(words, ink).paint(&p, pos2(r.left() + 37., r.center().y), Align2::LEFT_CENTER);
            }
            if hr.clicked() {
                acts.extend(act);
            }
        }
        if enter && typed {
            acts.push(crate::Act::Bridge(Act::Import(self.bridge.q.clone())));
        }
        txt("Its songs become a playlist in your Library", 12., Fam::Mono, th.ink(0.55)).ls(0.02).max(w - 2. * pad - 24.).paint(&p, pos2(pad + 12., by + 38.8 + 26. + 9.6), Align2::LEFT_CENTER);
        self.scan_ui(ui, c, acts, shut);
        self.spot_ui(ui, c, acts, shut);
        if over {
            scan::keys_done(&ctx); // (one of its dialogs open: what's left of the keys is no one's behind it)
        }
    }

    /// The scanner over any other page or the player: opened from Listen together's "Scan the code" or Settings › Sync's
    /// "Scan a code" (Import's is drawn on its page).
    pub fn scan_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        if self.bridge.scan.open.is_some() && self.page != Some(View::Import) {
            let shut = scan::keys(&c.ctx);
            self.scan_ui(ui, c, acts, shut);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a song an earlier version left: as it kept it, what's wrong in it left out
    #[test]
    fn a_song_left_is_read_as_it_was_kept() {
        let s = left_song(&json!({ "title": "Left behind", "artist": "The Testers", "dur": 200.4, "apple": 1440833001u64, "yt": "dQw4w9WgXcQ", "art": "https://is1-ssl.mzstatic.com/a.jpg" }));
        assert_eq!((s.title.as_str(), s.artist.as_str(), s.dur, s.apple.as_str(), s.yt.as_str(), s.art.as_str()), ("Left behind", "The Testers", 200, "1440833001", "dQw4w9WgXcQ", "https://is1-ssl.mzstatic.com/a.jpg"));
        let bad = left_song(&json!({ "title": "x", "dur": -5, "apple": "../1", "yt": "../../x", "art": "file:///c:/a.jpg", "preview": "http://192.168.1.1/a.m4a" }));
        assert_eq!((bad.dur, bad.apple.as_str(), bad.yt.as_str(), bad.art.as_str(), bad.preview.as_str()), (0, "", "", "", ""));
    }

    // Search's pill for a playlist edited together, as the page's runSearch has it (its COLLAB_LINK: the whole link, any
    // case): for the link, one in a pasted message too — never for plain words, nor a code on its own (searched for)
    #[test]
    fn a_link_to_a_playlist_edited_together_gets_its_pill() {
        let join = Some(["A playlist you edit together", "It goes in your Library. Changes show for everyone.", "Join this playlist"]);
        assert_eq!(link_words("https://volodya-rua.github.io/NetherFlow/p/#e.M7C7FRKKJGJ5XAU5"), join);
        assert_eq!(link_words("Join Night songs with me https://volodya-rua.github.io/NetherFlow/p/#e.M7C7FRKKJGJ5XAU5!"), join);
        assert_eq!(link_words("https://volodya-rua.github.io/netherflow/p#E.m7c7frkkjgj5xau5"), join);
        for plain in ["crystal", "M7C7FRKKJGJ5XAU5", "e.M7C7FRKKJGJ5XAU5", "https://volodya-rua.github.io/NetherFlow/p/#t.ABCDEFGHJ"] {
            assert_eq!(link_words(plain), None, "{plain}");
        }
    }

    // a single song's link plays at once from Search, as the page's runSearch has it: no words, no pill — YouTube's (one
    // carrying its radio list too), Spotify's, Apple Music's (an album's with ?i=), a song's own NetherFlow link; Spotify's
    // short link read first (its pill once it's known to be a list's)
    #[test]
    fn a_songs_link_plays_at_once() {
        for l in ["https://youtu.be/vid00001003", "https://music.youtube.com/watch?v=vid00001003&list=RDAMVMvid00001003", "https://open.spotify.com/track/crystalclear0000000000", "https://music.apple.com/us/album/crystal-clear/9001?i=1001"] {
            assert_eq!(link_words(l), None, "{l}");
        }
        use crate::people::share;
        let song = [Track { id: "1003".into(), title: "Glass Harbour".into(), ..Default::default() }];
        let (one, list) = (share::long_link(&share::packed("Glass Harbour", "US", &song, ",\"o\":1")), share::long_link(&share::packed("Mine", "US", &song, "")));
        assert!(own_song(&format!("Listen on NetherFlow: {one}")) && !own_song(&list) && link_words(&list).is_some(), "a list of one song isn't a song's own link");
        assert!(read::is_spotify_short("https://spotify.link/AbCdEf") && read::is_spotify_short("https://spotify.app.link/AbCdEf"));
        assert!(!read::is_spotify_short("https://spotify.link/") && !read::is_spotify_short("http://spotify.link/AbCdEf") && !read::is_spotify_short("https://open.spotify.com/playlist/x"));
        assert_eq!(link_words("https://spotify.link/AbCdEf").map(|w| w[2]), Some("Import this playlist"));
    }

    #[test]
    fn a_song_is_known_by_its_name_and_first_artist() {
        assert_eq!(first_artist("Neon & the 808s"), "neon");
        assert_eq!(first_artist("A, B and C"), "a");
        assert_eq!(first_artist("Somebody feat. Else"), "somebody");
        assert_eq!((first_artist("DJ Snake x MC Y"), first_artist("DJ X x MC Y")), ("dj snake".into(), "dj".into()), "the page's split: at the first \" x \"");
        assert_eq!(first_artist(""), "");
        assert_eq!(song_key("Crystal Clear (Remix) - 2024", "The Testers, Others"), "crystal clear|the testers");
        let s = Track { title: "Crystal Clear".into(), artist: "The Testers".into(), dur: 215., ..Default::default() };
        assert!(fits_song("Crystal Clear", "The Testers", 216., &s));
        assert!(fits_song("Crystal Clear (2024 Remaster)", "The Testers & Friends", 0., &s), "more after the name, the first artist in the credit");
        assert!(!fits_song("Crystal Clear", "The Testers", 230., &s), "nine seconds longer: another recording");
        assert!(!fits_song("Crystal Clear (Live)", "The Testers", 215., &s), "a live take for the studio one");
        assert!(!fits_song("Crystal Clearwater", "The Testers", 215., &s) && !fits_song("Crystal Clear", "Somebody", 215., &s));
        assert!(fits_song("Crystal Clear", "Testers", 215., &s) && fits_song("Crystal Clear", "Friends, The Testors", 215., &s), "its artist's name written a little otherwise");
        let remix = Track { title: "Crystal Clear (Remix)".into(), ..s.clone() };
        assert!(!fits_song("Crystal Clear", "The Testers", 215., &remix), "the original for the remix");
        // (its picture: by the artist's name written otherwise too, by another of its credits at its very length alone)
        let a = |title: &str, artist: &str, dur: f64| Track { title: title.into(), artist: artist.into(), dur, ..Default::default() };
        let fits = |x: &Track, t: &Track| cover_fits(x, t);
        assert!(fits(&a("Who's Lovin' You", "Jackson 5", 243.), &a("Who's Lovin' You", "The Jackson 5", 0.)) && fits(&a("Ex-Factor", "Lauryn Hill", 327.), &a("Ex-Factor", "Ms. Lauryn Hill", 0.)));
        assert!(fits(&a("Samjhawan", "Jawad Ahmed, Sharib Toshi & Arijit Singh", 269.2), &a("Samjhawan", "Jawad Ahmad", 269.)) && fits(&a("Aaj Se Teri (From \"Padman\")", "Arijit Singh", 312.2), &a("Aaj Se Teri", "Amit Trivedi", 312.)));
        assert!(!fits(&a("Know You Miss Me", "Fancy", 324.), &a("Know You Miss Me", "Ayparia", 325.)));
        assert!(!fits(&a("Take Me to Church (Glee Cast Version)", "Glee Cast", 244.2), &a("Take me to Church", "YAB\u{d8}II", 244.)) && !fits(&a("Stay", "Rihanna", 240.), &a("Stay", "Zedd", 0.)) && !fits(&a("Hello", "Adele", 295.), &a("Hello", "Adela", 100.)));
        // (… or another version of it by the same artist, never somebody else's song of that name)
        let near = |x: Track, t: &Track| cover_near(&[x], t).is_some();
        assert!(near(a("Evare Nuvvu Lofi Mix (From \"Rajubhai\")", "Yuvan Shankar Raja & Harish Raghavendra", 283.5), &a("Evare Nuvvu", "Yuvan Shankar Raja", 251.)) && near(a("Miss You (Argy Remix)", "Oliver Tree & Robin Schulz", 175.7), &a("Miss You - Sped Up Version", "Oliver Tree", 172.)));
        assert!(near(a("Chor Bazaari", "Pritam, Neeraj Shridhar & Sunidhi Chauhan", 257.4), &a("Chor Bazari (From \"Love Aaj Kal \")", "Neeraj Shridhar", 257.)) && !near(a("Lovers", "Some Body", 200.), &a("Lover", "Some Body", 180.)));
        assert!(!near(a("Hello", "Adele", 295.), &a("Hello", "Adela", 100.)) && !near(a("SugarCrash! (Originally Performed By ElyOtto) [Karaoke]", "Singer's Edge Karaoke", 81.6), &a("SugarCrash!", "ElyOtto", 80.)));
        // (… and by its name alone, never another's of that name and length)
        let who = |x: &str, t: &str| alone(&a("Song", x, 200.), &a("Song", t, 200.));
        assert!(who("Sowmya", "Sowmya Raoh") && who("Veturi Sundararama Murthy, S.P. Balasubrahmanyam", "Vetui Sundara") && who("Sreeram & Malathi", "Sreerama Chandra"));
        assert!(!who("Neon Jungle", "YAB\u{d8}II") && !who("WRMF", "BLAZE VORTEX") && !who("The Band", "The Who"));
        let film = Track { album: "Varsham (Original Motion Picture Soundtrack)".into(), ..a("Mellaga", "S.P. Charan & Sumangali", 320.) };
        assert!(alone(&film, &a("Mellaga", "Devi Sri Prasad", 320.)) && alone(&a("Gala Gala (From \"Raw\")", "K. Vedaa", 245.2), &a("Gala Gala", "Dhinesh Kanagara Thinam", 245.)));
        // a waiting song's cover: Spotify's own, from its picture host only
        let song = |art: &str| read::Song { title: "Crystal Clear".into(), artist: "The Testers".into(), dur: 215, art: art.into(), ..Default::default() };
        assert_eq!(pending_track(&song("https://i.scdn.co/image/ab67616d0000b273abc")).art, "https://i.scdn.co/image/ab67616d0000b273abc");
        assert_eq!(pending_track(&song("https://evil.example/image/x")).art, "");
        assert_eq!(pending_track(&song("https://i.scdn.co/image/a/b")).art, "");
        assert_eq!((pending_track(&song("")).id.as_str(), pending_track(&song("")).dur), ("q:bm59ra", 215.));
        // what a failed read says
        assert_eq!(read_error("network: offline"), "Couldn't connect: check your internet");
        assert_eq!(read_error("network: http status: 429"), "Too many lists read just now: try again in a minute");
        assert_eq!(read_error("Spotify page changed"), "Couldn't read that playlist: it may be private");
        assert_eq!(read_error("YouTube didn't answer: try again in a moment"), "Couldn't read that playlist: YouTube didn't answer: try again in a moment");
    }

    // Apple rests as long as it says, ten minutes at least: no cover's asked of it then
    #[test]
    fn no_cover_is_asked_while_apple_rests() {
        net::apple_no(Some("1200"));
        net::apple_no(None); // (said again, without a time: the longer one holds)
        assert!(net::apple_rest() > 1190. && !net::apple_room());
        let t = Track { title: "A Song".into(), artist: "Somebody".into(), ..Default::default() };
        assert_eq!(cover_find(&t), Err(LATER.to_string()));
    }

    // songs of real lists that had no cover, on Apple's own answers to what cover_find asks (NETHERFLOW_COVERS: a folder of
    // them, never in the repo): how many have one now, and whose
    #[test]
    #[ignore]
    fn songs_without_a_cover_get_theirs() {
        let Ok(dir) = std::env::var("NETHERFLOW_COVERS") else { return };
        let song = |v: &Value, k: [&str; 4]| Track { title: v[k[0]].as_str().unwrap_or("").into(), artist: v[k[1]].as_str().unwrap_or("").into(), dur: v[k[2]].as_f64().unwrap_or(0.) / 1000., art: v[k[3]].as_str().unwrap_or("").into(), album: v["collectionName"].as_str().unwrap_or("").into(), ..Default::default() };
        let (mut n, mut strict, mut got) = (0, 0, 0);
        let dirs: Vec<&std::path::Path> = dir.split(';').map(std::path::Path::new).collect(); // (this store's answers, the US one's, by the name alone)
        for f in std::fs::read_dir(dirs[0]).unwrap().flatten() {
            let v: Vec<Value> = dirs.iter().filter_map(|d| serde_json::from_slice(&std::fs::read(d.join(f.file_name())).ok()?).ok()).collect();
            let t = song(&v[0]["song"], ["title", "artist", "ms", "-"]);
            let of = |v: &Value| v["got"].as_array().unwrap().iter().map(|x| song(x, ["trackName", "artistName", "trackTimeMillis", "artworkUrl100"])).filter(|x| !x.art.is_empty()).collect::<Vec<Track>>();
            let list: Vec<Track> = v.iter().flat_map(|v| of(v).into_iter().filter(|x| v["alone"].is_null() || alone(x, &t))).collect(); // (alone: asked by its name alone)
            n += 1;
            strict += list.iter().any(|x| fits_song(&x.title, &x.artist, x.dur, &t)) as u32;
            let fits = list.iter().find(|x| cover_fits(x, &t));
            if let Some(x) = fits.or_else(|| cover_near(&list, &t)) {
                got += 1;
                println!("{}{} | {} | {:.1}  <-  {} | {} | {:.1}", if fits.is_some() { "" } else { "(near) " }, t.title, t.artist, t.dur, x.title, x.artist, x.dur);
            }
        }
        println!("{got} of {n} (as before: {strict})");
    }

    // ---------- every song of a list in its place, as many times as the list has it ----------
    fn listed(l: &[(&str, &str, u32)]) -> Vec<read::Song> {
        l.iter().map(|(t, a, d)| read::Song { title: (*t).into(), artist: (*a).into(), dur: *d, ..Default::default() }).collect()
    }
    fn matched(id: &str, title: &str, artist: &str, dur: f64) -> Track {
        Track { id: format!("yt:{id}"), yt: id.into(), title: title.into(), artist: artist.into(), dur, ..Default::default() }
    }
    fn mark(s: &read::Song) -> String {
        super::mark(s, &pending_track(s))
    }
    fn row(s: &read::Song, had: bool) -> (Vec<String>, Track, bool) {
        let t = pending_track(s);
        (vec![t.id.clone()], t, had)
    }

    #[test]
    fn every_song_of_a_list_goes_in_its_place() {
        use Put::*;
        let songs = listed(&[("One", "A", 200), ("Two", "B", 180), ("One", "A", 200), ("One (Live)", "A", 204), ("Two (Remix)", "B", 181), ("", "C", 0)]);
        let rows = |had: bool| songs.iter().map(|s| row(s, had)).collect::<Vec<_>>();
        assert_eq!(placed(&[], &rows(false), false), [New(0); 6], "all of them, a song that's there twice twice, each version of one its own");
        // its first two in, one of them looked up since (under YouTube Music's own name for it): the others after them
        let base = [matched("x1", "One (2024 Remaster)", "A, Somebody", 203.), pending_track(&songs[1])];
        assert_eq!(placed(&base, &rows(false), false), [Was(0), Was(1), New(2), New(2), New(2), New(2)]);
        // read again, all of it in: nothing new — in the person's own order too
        let all: Vec<Track> = [5, 4, 3, 2, 1, 0].iter().map(|&i: &usize| pending_track(&songs[i])).collect();
        assert!(placed(&all, &rows(false), false).iter().all(|p| matches!(p, Was(_))));
        // new ones of the service's: right after the one before them, the first of all at the top
        let now = listed(&[("New", "D", 90), ("One", "A", 200), ("Newer", "D", 91), ("Two", "B", 180)]);
        let base: Vec<Track> = now.iter().skip(1).step_by(2).map(pending_track).collect();
        let r: Vec<_> = now.iter().map(|s| row(s, false)).collect();
        assert_eq!(placed(&base, &r, false), [New(0), Was(0), New(1), Was(1)]);
        assert_eq!(placed(&base, &r, true), [New(2), Was(0), New(2), Was(1)], "left by an earlier version: at the end");
        // taken out here since the last read: it stays out
        assert_eq!(placed(&base[..1], &now.iter().map(|s| row(s, s.title != "Newer")).collect::<Vec<_>>(), false), [Out, Was(0), New(1), Out]);
        // a long list matched long ago, none of its ids known any more: every one found, in no time
        let many: Vec<read::Song> = (0..5000).map(|i| read::Song { title: format!("Song {i} (feat. Guest)"), artist: format!("Artist {}", i % 90), dur: 100 + i % 200, ..Default::default() }).collect();
        let base: Vec<Track> = many.iter().enumerate().map(|(i, s)| matched(&i.to_string(), &s.title, &s.artist, f64::from(s.dur) + 2.)).collect();
        let r: Vec<_> = many.iter().map(|s| row(s, false)).collect();
        let t0 = std::time::Instant::now();
        assert!(placed(&base, &r, false).iter().enumerate().all(|(i, p)| *p == Was(i)));
        // (and a song found for one list is found again for another, its version and length its own: no second look-up)
        for (i, s) in many.iter().enumerate().step_by(100) {
            assert_eq!(own_of(base.iter(), &pending_track(s)).map(|t| t.yt.as_str()), Some(i.to_string().as_str()));
        }
        assert!(own_of(base.iter(), &pending_track(&read::Song { title: "Song 7 (Live)".into(), artist: "Artist 7".into(), dur: 107, ..Default::default() })).is_none());
        assert!(own_of(base.iter().chain(&[matched("x", "Beyonc\u{e9} \u{2014} Halo", "Q", 200.)]), &pending_track(&read::Song { title: "Beyonce Halo".into(), artist: "Q".into(), dur: 201, ..Default::default() })).is_some());
        assert!(t0.elapsed().as_secs() < 20, "{:?}", t0.elapsed());
    }

    #[test]
    fn a_song_of_a_list_keeps_its_mark() {
        let s = read::Song { title: "One".into(), artist: "A".into(), dur: 200, ..Default::default() };
        assert_eq!(format!("q:{}", &mark(&s)[1..]), pending_track(&s).id);
        assert_eq!(mark(&read::Song { yt: "x1".into(), ..s.clone() }), "=x1");
        assert_eq!(mark(&read::Song { apple: "77".into(), ..s }), "=77");
    }

    // what a service names and has no more is said, by its name where it has one
    #[test]
    fn what_a_list_lacks_is_said() {
        let g = |l: &[&str]| gone_words(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>(), "Spotify");
        assert_eq!(g(&[]), "");
        assert_eq!(g(&[""]), " | the other one is gone from Spotify");
        assert_eq!(g(&["", ""]), " | the other 2 are gone from Spotify");
        assert_eq!(g(&["Daily talk (not a song)"]), " | the other 1: Daily talk (not a song)");
        assert_eq!(g(&["A (not a song)", "", "B (not a song)", "C (not a song)", "D (not a song)", ""]), " | the other 6: A (not a song), B (not a song), C (not a song), 1 more, 2 gone from Spotify");
    }

    // the library's own song for a list's: that very version only
    #[test]
    fn the_librarys_own_song_is_the_very_one() {
        let mut lib = crate::library::Library::default();
        lib.liked = vec![matched("live", "One (Live)", "A", 201.), matched("one", "One", "A", 200.)];
        let own = Own::of(&lib);
        let of = |t: &str, d: u32| own.or(&song_key(t, "A"), pending_track(&listed(&[(t, "A", d)])[0])).id;
        assert_eq!((of("One", 200), of("One (Live)", 201)), ("yt:one".into(), "yt:live".into()));
        assert!(of("One (Remix)", 200).starts_with("q:") && of("One", 260).starts_with("q:") && of("Two", 200).starts_with("q:"));
    }

    // an imported list's record read back broken: one that isn't an object isn't one; its covers still to get ("prep")
    // not an object, gone (written into, either stopped the app: tests/smoke-safe.sh imports one again)
    #[test]
    fn a_broken_import_record_is_mended() {
        let mut r = json!({ "src": "x", "prep": "broken" });
        assert!(record_ok(&mut r) && r == json!({ "src": "x" }));
        assert!(!record_ok(&mut json!("broken")) && record_ok(&mut json!({ "prep": { "miss": [] } })));
    }
}
