// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Explore (Library › Explore: the page's renderExplore, renderList, renderMood, makeMix, keptMix, newFromArtists, and
// lib.js's ytmExplore, ytmCharts, ytmMood, ytmAlbum): YouTube Music's own — this country's charts, new albums and
// singles, what's trending, its moods and genres (each a shelf of its playlists) — and, made here from what's played and
// liked, the mixes (Made for you) and what's new from the artists played. Each part asked on a thread of its own and
// drawn as it comes, kept 20 minutes (back and forth is instant). A chart, an album, a mix, a mood: a page of its own
// over Explore; Back (Esc) goes to where it was opened from. Nothing about what's played leaves the device: only the
// songs a mix is made from are looked up.
use crate::icons::{self, Icon, P::{S, SC}};
use crate::library::{track_from, track_json};
use crate::model::Track;
use crate::pages::{link, shadow, turning, vgrad};
use crate::screen::{cover, cover_at, Cx};
use crate::search::{self, Album, Yt};
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{net, uploads, App, Menu, View};
use eframe::egui::epaint::Mesh;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Shape, Stroke, StrokeKind};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The mixes kept for their week or day (the page's own key and shape: { weekly: { at, list }, … }).
const MADE: &str = "netherflow.made";
const DAYPARTS: [&str; 4] = ["Morning", "Afternoon", "Evening", "Late night"];
// (a kind of music where the store's genre says only "Music": the songs' language)
const LANG_NAME: [(&str, &str); 17] = [
    ("hi", "Hindi"), ("pa", "Punjabi"), ("ta", "Tamil"), ("te", "Telugu"), ("kn", "Kannada"), ("ml", "Malayalam"), ("bn", "Bengali"), ("mr", "Marathi"), ("gu", "Gujarati"),
    ("ko", "Korean"), ("ja", "Japanese"), ("zh", "Chinese"), ("es", "Spanish"), ("pt", "Portuguese"), ("fr", "French"), ("ar", "Arabic"), ("ru", "Russian"),
];
const DAY: u128 = 86_400_000;

// the page's ico('clock'), ico('radio') and ico('together') (its Made for you tiles)
static CLOCK: Icon = Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[SC(12., 12., 8.5), S("M12 7.5V12l3 2")] };
static RADIO: Icon = Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[SC(12., 12., 1.8), S("M8.6 15.4a4.8 4.8 0 0 1 0-6.8M15.4 8.6a4.8 4.8 0 0 1 0 6.8M5.8 18.2a8.8 8.8 0 0 1 0-12.4M18.2 5.8a8.8 8.8 0 0 1 0 12.4")] };
static FRIENDS: Icon = Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[SC(9., 8., 3.2), S("M3 19.5c.6-3.3 3-5.2 6-5.2s5.4 1.9 6 5.2"), SC(16.5, 9., 2.6), S("M16.8 14.3c2.3.2 3.9 1.8 4.4 4.4")] };

/// What a press of this part's does: Act::Explore(..) in a screen's `acts`, done in explore_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// The page itself (the library's Explore tile).
    Open,
    /// A card pressed: its page over Explore.
    Go(Sub),
    /// A song of the list shown, played with the list (on Explore itself: Trending's).
    Row(usize),
    Shuffle,
    /// Save to Library: the list shown, as a playlist of the library's.
    Save,
    /// Try again: everything but the mixes asked again.
    Again,
    /// Mix with a friend.
    Blend,
    /// The player's "from": the list played from, opened again by itself (Back closes it, as the page's).
    From,
}

/// A page over Explore: a list of songs (a chart, an album, a mix…), or a mood's or genre's playlists.
#[derive(Clone, PartialEq, Debug)]
pub enum Sub {
    List(Spec),
    Mood { params: String, title: String },
}

/// A list's page: the key it's kept under, the words over its name, its name and picture till it's come, where it's from.
#[derive(Clone, PartialEq, Debug)]
pub struct Spec {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) title: String,
    pub(crate) art: String,
    pub(crate) load: Load,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Load {
    Playlist(String),
    Album(String),
    Trending,
    Mix(&'static str),
    Weekly,
    Week,
    Daily(String),
}

/// What its threads say back: a part of the page come (or not), by its key; and a list to keep for its week or day (the
/// key it's kept under, the day it's for).
pub enum Msg {
    Got(String, Result<Data, String>, Option<(String, String)>),
}

/// One of YouTube Music's playlists or albums, as a card (an album's id: MPREb_…; its kind: Album, Single, EP).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Card {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) sub: String,
    pub(crate) art: String,
    pub(crate) kind: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mood {
    pub(crate) title: String,
    pub(crate) params: String,
    pub(crate) color: Option<Color32>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Songs {
    pub(crate) name: String,
    pub(crate) sub: String,
    pub(crate) art: String,
    pub(crate) tracks: Vec<Track>,
    pub(crate) empty: String,
}

/// A part of the page, come: Explore's own (new albums, moods, trending), shelves of playlists (the charts — `at`: the
/// country they're for — or a mood's page), new albums of the artists played (Apple's, with the day each came out),
/// a list of songs.
#[derive(Debug, PartialEq)]
pub enum Data {
    Explore { albums: Vec<Card>, moods: Vec<Mood>, trending: Vec<Track> },
    Shelves { at: String, title: String, groups: Vec<(String, Vec<Card>)> },
    Fresh(Vec<(Album, String)>),
    List(Songs),
}

/// What it remembers while the app runs: App.explore.
#[derive(Default)]
pub struct State {
    /// Each part by its key: when it came, and it (None: being asked).
    pub(crate) got: HashMap<String, (f64, Option<Result<Arc<Data>, String>>)>,
    /// The pages open over Explore, each with how far the one under it was scrolled; the first opened from the library.
    pub(crate) stack: Vec<(Sub, f32)>,
    lib: bool,
    /// The player's "from": the list songs were last played from (None: Explore itself, its Trending) and its name as
    /// its page showed it; opened again by it, how many pages were open then — Back there closes Explore.
    from: Option<(Option<Sub>, String)>,
    back: Option<usize>,
    /// How far each row of cards has been moved along.
    slid: HashMap<String, f32>,
    /// When Explore was last laid out: the part of the day, the last Monday and Friday, today; the kinds of music played most.
    when: (usize, String, String, String),
    kinds: Vec<(String, Vec<Track>)>,
}

// ---------- the dates (on this computer's clock) ----------

/// Days since 1970-01-01 → year, month, day (Howard Hinnant's civil_from_days).
pub(crate) fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub(crate) fn days_from(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((m as i64 + 9) % 12) + 2) / 5 + d as i64 - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn day_key(days: i64) -> String {
    let (y, m, d) = civil(days);
    format!("{y}-{m:02}-{d:02}")
}

/// The last Monday (wd 1) or Friday (5), today if it is one.
fn week_from(today: i64, wd: i64) -> String {
    let w = (today + 4).rem_euclid(7); // (1970-01-01 was a Thursday)
    day_key(today - (w - wd + 7) % 7)
}

/// Morning, afternoon, evening, late night. (The page's own says "Afternoon" from midnight to 5 a.m.: late night here.)
fn daypart(h: u32) -> usize {
    match h {
        5..=11 => 0,
        12..=16 => 1,
        17..=21 => 2,
        _ => 3,
    }
}

/// A moment as the page's toISOString: 2026-12-06T09:30:00.000Z.
fn iso(ms: u128) -> String {
    let (d, r) = ((ms / DAY) as i64, (ms % DAY) as u64);
    let (y, m, dd) = civil(d);
    format!("{y}-{m:02}-{dd:02}T{:02}:{:02}:{:02}.{:03}Z", r / 3_600_000, r / 60_000 % 60, r / 1000 % 60, r % 1000)
}

/// Today (days since 1970-01-01) and the hour, on this computer's clock.
pub(crate) fn local_now() -> (i64, u32) {
    #[cfg(windows)]
    {
        use windows::core::{w, PCWSTR};
        use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, ENUM_DATE_FORMATS_FLAGS, LOCALE_NAME_INVARIANT, TIME_FORMAT_FLAGS};
        let (mut d, mut h) = ([0u16; 16], [0u16; 8]);
        let nd = unsafe { GetDateFormatEx(LOCALE_NAME_INVARIANT, ENUM_DATE_FORMATS_FLAGS(0), None, w!("yyyy-MM-dd"), Some(&mut d), PCWSTR::null()) };
        let nh = unsafe { GetTimeFormatEx(LOCALE_NAME_INVARIANT, TIME_FORMAT_FLAGS(0), None, w!("HH"), Some(&mut h)) };
        let date = String::from_utf16_lossy(&d[..(nd.max(1) - 1) as usize]);
        let hour = String::from_utf16_lossy(&h[..(nh.max(1) - 1) as usize]).parse::<u32>().ok();
        let p: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
        if let (&[y, m, dd], Some(hour)) = (p.as_slice(), hour) {
            return (days_from(y, m as u32, dd as u32), hour);
        }
    }
    // (elsewhere the clock where the person is — Linux's: local_ms)
    let ms = crate::local_ms();
    ((ms / DAY) as i64, ((ms % DAY) / 3_600_000) as u32)
}

// ---------- YouTube Music's pages, read (lib.js's walks: if its pages reshape, these are the spots to fix) ----------

// (the web client's own words, for this country: its charts, its new music)
fn context() -> Value {
    let mut c = search::web_music();
    c["client"]["gl"] = json!(search::region());
    c
}

// (asked again a little later when it doesn't answer, or answers with its own fault: YouTube Music is slow now and then;
// its "no" — a playlist that's gone — said as it says it)
fn browse(body: Value) -> Result<Value, String> {
    for n in 0..3 {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(1500 * n));
        }
        match search::ytm_post("browse", body.clone()) {
            Ok(j) if j.get("error").is_none() => return Ok(j),
            Ok(j) if j["error"]["code"].as_u64().is_some_and(|c| c < 500) => return Err(j["error"]["message"].as_str().unwrap_or("YouTube Music said no").to_string()),
            _ => {}
        }
    }
    Err("YouTube Music didn't answer".into())
}

fn first_of<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(o) => o.get(key).filter(|x| !x.is_null()).or_else(|| o.values().find_map(|x| first_of(x, key))),
        Value::Array(a) => a.iter().find_map(|x| first_of(x, key)),
        _ => None,
    }
}

fn word_ok(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn mood_ok(p: &str) -> bool {
    let b = p.trim_end_matches('=');
    p.len() - b.len() <= 2 && (8..=120).contains(&b.len()) && word_ok(b)
}
fn album_ok(id: &str) -> bool {
    id.strip_prefix("MPREb_").is_some_and(|r| (4..=40).contains(&r.len()) && word_ok(r))
}

/// A cover's address, asked big (YouTube Music's small "=w60-h60-l90-rj" at its end).
fn art_of(o: &Value) -> String {
    let list = o["musicThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array().or(o["thumbnails"].as_array());
    let url = list.and_then(|a| a.last()).and_then(|t| t["url"].as_str()).unwrap_or("");
    let sized = |s: &str| {
        let a = s.bytes().take_while(u8::is_ascii_digit).count();
        let Some(rest) = s[a..].strip_prefix("-h").filter(|_| a > 0) else { return false };
        let b = rest.bytes().take_while(u8::is_ascii_digit).count();
        b > 0 && word_ok(&rest[b..])
    };
    match url.rfind("=w") {
        Some(i) if sized(&url[i + 2..]) => format!("{}=w544-h544-l90-rj", &url[..i]),
        _ => url.to_string(),
    }
}

/// A page's shelves: each one's name and what's on it.
fn shelves(j: &Value) -> Vec<(String, Vec<Value>)> {
    let mut out = Vec::new();
    search::walk(j, &mut |o| {
        let Some(sh) = o.get("musicCarouselShelfRenderer").or_else(|| o.get("gridRenderer")) else { return true };
        let mut title = search::runs(&sh["header"]["musicCarouselShelfBasicHeaderRenderer"]["title"]);
        if title.is_empty() {
            title = search::runs(&sh["header"]["gridHeaderRenderer"]["title"]);
        }
        out.push((title, sh["contents"].as_array().or(sh["items"].as_array()).cloned().unwrap_or_default()));
        false
    });
    out
}

fn two_row(c: &Value) -> Option<Card> {
    let t = c.get("musicTwoRowItemRenderer")?;
    let id = t["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str().unwrap_or("").to_string();
    Some(Card { id, title: search::runs(&t["title"]), sub: search::runs(&t["subtitle"]), art: art_of(&t["thumbnailRenderer"]), kind: String::new() })
}

// a shelf's playlists (VL…), by their own ids
fn lists_of(items: &[Value]) -> Vec<Card> {
    items.iter().filter_map(two_row).filter_map(|mut t| (t.id.len() > 2 && t.id.starts_with("VL") && word_ok(&t.id[2..])).then(|| { t.id.drain(..2); t })).collect()
}

/// Explore's page: new albums and singles, the moods and genres, what's trending.
fn explore_from(j: &Value) -> Result<Data, String> {
    let (mut albums, mut moods, mut trending) = (Vec::new(), Vec::new(), Vec::new());
    for (_, items) in shelves(j) {
        for c in &items {
            if let Some(mut t) = two_row(c).filter(|t| t.id.starts_with("MPREb_")) {
                let parts: Vec<&str> = t.sub.split(" • ").collect();
                let by = parts[1..].join(" • ");
                let (kind, artist) = if by.is_empty() { ("Album".to_string(), parts[0].to_string()) } else { (parts[0].to_string(), by) };
                t.sub = format!("{kind} | {artist}");
                t.kind = kind;
                albums.push(t);
                continue;
            }
            let n = &c["musicNavigationButtonRenderer"];
            let be = &n["clickCommand"]["browseEndpoint"];
            if let Some(params) = be["params"].as_str().filter(|_| be["browseId"] == "FEmusic_moods_and_genres_category") {
                let stripe = &n["solid"]["leftStripeColor"];
                let color = stripe.as_u64().or_else(|| stripe.as_f64().map(|f| f as u64)).filter(|&c| c != 0).map(|c| ui::rgb((c & 0xff_ffff) as u32));
                moods.push(Mood { title: search::runs(&n["buttonText"]), params: params.into(), color });
                continue;
            }
            let r = &c["musicResponsiveListItemRenderer"];
            if let Some(id) = r["playlistItemData"]["videoId"].as_str().filter(|id| id.len() == 11 && word_ok(id)) {
                let col = |i: usize| search::runs(&r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]);
                let by = col(1);
                trending.push(search::ytm_track(&Yt { id: id.into(), title: col(0), artist: by.split(" • ").next().unwrap_or("").into(), art: art_of(&r["thumbnail"]), ..Default::default() }));
            }
        }
    }
    if albums.is_empty() && moods.is_empty() && trending.is_empty() {
        return Err("YouTube Music explore page changed".into());
    }
    Ok(Data::Explore { albums, moods, trending })
}

/// The charts: their playlists by group ("Top songs", "Trending"…), and the country YouTube Music gave them for.
fn charts_from(j: &Value) -> Result<Data, String> {
    let mut groups: Vec<(String, Vec<Card>)> = Vec::new();
    for (title, items) in shelves(j) {
        for l in lists_of(&items) {
            match groups.iter_mut().find(|g| g.0 == title) {
                Some(g) => g.1.push(l),
                None => groups.push((title.clone(), vec![l])),
            }
        }
    }
    if groups.is_empty() {
        return Err("YouTube Music charts changed".into());
    }
    let at = first_of(j, "musicSortFilterButtonRenderer").map(|b| search::runs(&b["title"])).unwrap_or_default();
    Ok(Data::Shelves { at, title: String::new(), groups })
}

/// A mood's or genre's page: YouTube Music's playlists for it, in its shelves.
fn mood_from(j: &Value) -> Result<Data, String> {
    let groups: Vec<(String, Vec<Card>)> = shelves(j).into_iter().map(|(t, items)| (t, lists_of(&items))).filter(|g| !g.1.is_empty()).collect();
    if groups.is_empty() {
        return Err("YouTube Music mood page changed".into());
    }
    Ok(Data::Shelves { at: String::new(), title: first_of(j, "musicHeaderRenderer").map(|h| search::runs(&h["title"])).unwrap_or_default(), groups })
}

/// An album's page: its name, "Album · artist · year", cover, songs.
fn album_from(j: &Value) -> Result<Songs, String> {
    let h = first_of(j, "musicResponsiveHeaderRenderer").or_else(|| first_of(j, "musicDetailHeaderRenderer")).unwrap_or(&Value::Null);
    let sub = search::runs(&h["subtitle"]);
    let sub: Vec<&str> = sub.split(" • ").collect();
    let mut artist = search::runs(&h["straplineTextOne"]);
    if artist.is_empty() {
        artist = sub.get(1).unwrap_or(&"").to_string();
    }
    let (title, art) = (search::runs(&h["title"]), art_of(&h["thumbnail"]));
    let mut tracks = Vec::new();
    search::walk(j, &mut |o| {
        let Some(r) = o.get("musicResponsiveListItemRenderer") else { return true };
        let Some(v) = r["playlistItemData"]["videoId"].as_str() else { return true };
        let col = |i: usize| search::runs(&r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]);
        let by = col(1);
        let dur = search::secs(&search::runs(&r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]));
        tracks.push(search::ytm_track(&Yt { id: v.into(), title: col(0), artist: if by.is_empty() { artist.clone() } else { by }, album: title.clone(), dur, art: art.clone(), ..Default::default() }));
        false
    });
    tracks.iter_mut().zip(1..).for_each(|(t, k)| t.no = k); // (its order: the page's trackNumber i + 1 — an album's next track joined with no gap, radio.rs)
    if tracks.is_empty() {
        return Err("YouTube Music album page changed".into());
    }
    let kind = if sub[0].is_empty() { "Album" } else { sub[0] };
    let year = sub.iter().find(|x| x.len() == 4 && x.bytes().all(|b| b.is_ascii_digit())).copied().unwrap_or("");
    let line: Vec<&str> = [kind, artist.as_str(), year].into_iter().filter(|x| !x.is_empty()).collect();
    Ok(Songs { name: title, sub: line.join(" | "), art, tracks, empty: String::new() })
}

/// A page of a playlist's songs taken in (each once); the token its next page is asked with.
fn page_songs(j: &Value, seen: &mut HashSet<String>, out: &mut Vec<Track>) -> Option<String> {
    search::walk(j, &mut |o| {
        let Some(r) = o.get("musicResponsiveListItemRenderer") else { return true };
        let Some(v) = r["playlistItemData"]["videoId"].as_str() else { return true };
        if seen.insert(v.to_string()) {
            let col = |i: usize| search::runs(&r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]);
            let by = col(1);
            let dur = search::secs(&search::runs(&r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]));
            out.push(search::ytm_track(&Yt { id: v.into(), title: col(0), artist: by.split(" • ").next().unwrap_or("").into(), album: col(2), dur, art: format!("https://i.ytimg.com/vi/{v}/hqdefault.jpg"), ..Default::default() }));
        }
        false
    });
    first_of(j, "continuationCommand").and_then(|c| c["token"].as_str()).or_else(|| first_of(j, "nextContinuationData").and_then(|c| c["continuation"].as_str())).map(str::to_string)
}

/// One of YouTube Music's playlists (a chart, a mood's): its name and songs, page after page.
fn playlist(id: &str) -> Result<Data, String> {
    let mut j = browse(json!({ "context": context(), "browseId": format!("VL{id}") }))?;
    let head = ["musicResponsiveHeaderRenderer", "musicDetailHeaderRenderer", "musicEditablePlaylistDetailHeaderRenderer"].iter().find_map(|k| first_of(&j, k));
    let name = head.and_then(|h| first_of(h, "title")).map(search::runs).unwrap_or_default();
    let (mut tracks, mut seen) = (Vec::new(), HashSet::new());
    // ponytail: ten pages (about a thousand songs) at most; a chart is one or two
    for _ in 0..10 {
        let Some(token) = page_songs(&j, &mut seen, &mut tracks) else { break };
        match browse(json!({ "context": context(), "continuation": token })) {
            Ok(next) => j = next,
            Err(_) => break, // (what came is shown)
        }
    }
    Ok(Data::List(Songs { name, tracks, ..Default::default() }))
}

// "1.2M views" (a music video's byline says that where a song's says its album)
fn views(s: &str) -> bool {
    let l = s.trim().to_lowercase();
    let Some((n, w)) = l.rsplit_once(' ') else { return false };
    let n = n.trim_end();
    let n = n.strip_suffix(['k', 'm', 'b']).unwrap_or(n).trim_end();
    matches!(w, "view" | "views" | "play" | "plays") && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

/// A song's radio as YouTube Music has it (what its Autoplay plays after it), the song itself left out.
// ponytail: the radio part's own reader (radio.rs) can take its place once both are in
fn radio_from(j: &Value, seed: &str) -> Vec<Track> {
    let (mut out, mut seen) = (Vec::new(), HashSet::new());
    search::walk(j, &mut |o| {
        let Some(v) = o.get("playlistPanelVideoRenderer") else { return true };
        let (Some(id), Some(len)) = (v["videoId"].as_str(), v["lengthText"]["runs"][0]["text"].as_str()) else { return false };
        if id != seed && seen.insert(id.to_string()) {
            let by = search::runs(&v["longBylineText"]);
            let by: Vec<&str> = by.split(" • ").collect();
            let art = v["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|t| t["url"].as_str()).map(|u| search::art_url(u, 544)).unwrap_or_default();
            let album = if by.len() > 2 && !views(by[1]) { by[1] } else { "" };
            out.push(search::ytm_track(&Yt { id: id.into(), title: search::runs(&v["title"]), artist: by[0].into(), album: album.into(), dur: search::secs(len), art, ..Default::default() }));
        }
        false
    });
    out
}

fn radio(id: &str) -> Result<Vec<Track>, String> {
    let j = search::ytm_post("next", json!({ "context": search::web_music(), "videoId": id, "playlistId": format!("RDAMVM{id}"), "isAudioOnly": true }))?;
    Ok(radio_from(&search::answered(j)?, id))
}

// ---------- the mixes ----------

/// What a mix is made from: its kind (mine, new, now, daily), the songs it's made from, the songs it knows already
/// (for "new": none of those), how much each artist is liked (Autoplay's), its name and line.
struct MixJob {
    kind: &'static str,
    seeds: Vec<Track>,
    known: HashSet<String>,
    taste: HashMap<String, f64>,
    name: String,
    sub: String,
}

fn shuffled(l: &[Track], n: usize, rng: &mut u64) -> Vec<Track> {
    let mut v: Vec<Track> = l.iter().take(n).cloned().collect();
    for i in (1..v.len()).rev() {
        *rng ^= *rng << 13;
        *rng ^= *rng >> 7;
        *rng ^= *rng << 17;
        v.swap(i, (*rng % (i as u64 + 1)) as usize);
    }
    v.truncate(5);
    v
}

/// A mix from the songs picked and their radios: each radio in turn (the artists liked most first in each), every song
/// once, 1 to 10 minutes long, no remixes or covers; "new" only songs never played or kept; the others with the picked
/// songs among them (one every six). Forty at most.
fn mix_from(kind: &str, pick: &[Track], radios: Vec<Vec<Track>>, known: &HashSet<String>, taste: &HashMap<String, f64>) -> Vec<Track> {
    let liked = |t: &Track| taste.get(&search::flat(&search::first_artist(&t.artist))).copied().unwrap_or(0.);
    let mut taken: HashSet<String> = if kind != "new" { pick.iter().map(search::song_key).collect() } else { HashSet::new() };
    let lists: Vec<Vec<Track>> = radios
        .into_iter()
        .map(|r| {
            let mut l: Vec<Track> = r.into_iter().filter(|t| !search::is_modded(t) && (60. ..=600.).contains(&t.dur) && (kind != "new" || !known.contains(&search::song_key(t)))).collect();
            l.sort_by(|x, y| liked(y).total_cmp(&liked(x)));
            l
        })
        .collect();
    let mut out: Vec<Track> = Vec::new();
    let mut i = 0;
    while out.len() < 40 && lists.iter().any(|l| i < l.len()) {
        for t in lists.iter().filter_map(|l| l.get(i)) {
            if taken.insert(search::song_key(t)) {
                out.push(t.clone());
            }
        }
        i += 1;
    }
    if kind != "new" {
        for (i, t) in pick.iter().enumerate() {
            out.insert((i * 6).min(out.len()), t.clone());
        }
    }
    out.truncate(40);
    out
}

fn make_mix(m: MixJob) -> Result<Data, String> {
    if m.seeds.is_empty() {
        return Ok(Data::List(Songs { name: m.name, empty: "Your mixes come from songs you play and like.".into(), ..Default::default() }));
    }
    let mut rng = crate::epoch_ms() as u64 | 1;
    let pick = match m.kind {
        "new" => shuffled(&m.seeds, 30, &mut rng),
        "now" => shuffled(&m.seeds, 10, &mut rng),
        "daily" => shuffled(&m.seeds, 12, &mut rng),
        _ => m.seeds.iter().take(5).cloned().collect(),
    };
    // (each song's own upload, and its radio: all at once)
    let of = |t: &Track| match uploads::videos_for(t, &[]) {
        Ok(v) => v.first().map_or(Ok(Vec::new()), |x| radio(&x.id)),
        Err(e) if e == uploads::NONE || t.id.starts_with("au:") => Ok(Vec::new()), // (not on YouTube, or Audius's own: it has no radio)
        Err(e) => Err(e),
    };
    let radios: Vec<Result<Vec<Track>, String>> = std::thread::scope(|s| {
        let hs: Vec<_> = pick.iter().map(|t| s.spawn(move || of(t))).collect();
        hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Ok(Vec::new()))).collect()
    });
    let lost = radios.iter().any(Result::is_err);
    let tracks = mix_from(m.kind, &pick, radios.into_iter().map(Result::unwrap_or_default).collect(), &m.known, &m.taste);
    if tracks.is_empty() && lost {
        return Err("YouTube Music didn't answer".into());
    }
    Ok(Data::List(Songs { name: m.name, sub: m.sub, tracks, empty: "Nothing found for this mix yet. Play and like more songs, and it fills up.".into(), ..Default::default() }))
}

/// New albums and singles (out since `since`) of the artists named: Apple's, the newest first, 24 at most.
fn fresh(names: &[String], since: &str) -> Vec<(Album, String)> {
    let found: Vec<Vec<Value>> = std::thread::scope(|s| {
        let hs: Vec<_> = names
            .iter()
            .map(|n| {
                s.spawn(move || {
                    let failed = std::sync::atomic::AtomicBool::new(false);
                    let Some(a) = search::search_artists(n, &failed).into_iter().find(|a| search::same_words(&a.name, n)) else { return Vec::new() };
                    search::itunes("lookup", &[("id", &a.id.to_string()), ("entity", "album"), ("limit", "100")]).unwrap_or_default()
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    newest(found, since)
}

/// Of each artist's albums and singles as Apple lists them, what's come out since then: one of each name (its newest,
/// as an artist's page has them), each album once, the newest first, 24 at most.
fn newest(found: Vec<Vec<Value>>, since: &str) -> Vec<(Album, String)> {
    let (mut out, mut ids) = (Vec::new(), HashSet::new());
    for list in found {
        let mut l: Vec<(Album, String)> = list.iter().filter(|v| v["wrapperType"] == "collection").map(|v| (search::album(v), v["releaseDate"].as_str().unwrap_or("").to_string())).collect();
        l.sort_by(|a, b| b.1.cmp(&a.1));
        let mut names = HashSet::new();
        out.extend(l.into_iter().filter(|x| names.insert(search::flat(&x.0.name))).filter(|x| x.1.as_str() > since && ids.insert(x.0.id)));
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out.truncate(24);
    out
}

/// New this week: the first songs of what the artists played put out in the last two weeks (a single whole).
fn new_this_week(names: &[String]) -> Songs {
    let now = crate::epoch_ms();
    let since = iso(now - 14 * DAY);
    let albums: Vec<Album> = fresh(names, &iso(now - 120 * DAY)).into_iter().filter(|x| x.1 > since).take(12).map(|x| x.0).collect();
    let lists: Vec<Vec<Track>> = std::thread::scope(|s| {
        let hs: Vec<_> = albums.iter().map(|a| s.spawn(move || search::album_songs(a).unwrap_or_default())).collect();
        hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    Songs {
        name: "New this week".into(),
        sub: "The latest from your artists | new every Friday".into(),
        tracks: lists.iter().flat_map(|l| l.iter().take(3)).filter(|t| !search::is_modded(t)).take(30).cloned().collect(),
        empty: "Nothing new lately. Follow artists to see their new songs.".into(),
        ..Default::default()
    }
}

/// The songs played at a part of the day, the most first, on every device synced in (the page's playedAround: the
/// stats' own count of each song's time by part of the day, 'netherflow.stats' — stats.rs).
fn played_around(v: &Value, part: usize) -> Vec<Track> {
    let mut m: HashMap<&str, (&Value, f64)> = HashMap::new();
    for st in std::iter::once(&v["mine"]).chain(v["others"].as_object().into_iter().flat_map(|o| o.values())) {
        for (k, x) in st["songs"].as_object().into_iter().flatten() {
            if let Some(secs) = x["p"][part].as_f64().filter(|s| *s > 0.) {
                let e = m.entry(k.as_str()).or_insert((&x["t"], 0.));
                (e.0, e.1) = (&x["t"], e.1 + secs);
            }
        }
    }
    let mut l: Vec<(&Value, f64)> = m.into_values().collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1));
    l.into_iter().filter_map(|(t, _)| track_from(t)).filter(|t| !t.title.is_empty()).collect()
}

/// The kinds of music played most: each song's genre (the store's), or its language where that's all it says; three
/// at most, of three songs or more.
fn taste_kinds(taste: &[Track]) -> Vec<(String, Vec<Track>)> {
    let mut g: Vec<(String, Vec<Track>)> = Vec::new();
    for t in taste.iter().take(300) {
        let k = if !t.genre.is_empty() && t.genre != "Music" { t.genre.clone() } else { LANG_NAME.iter().find(|x| x.0 == uploads::song_lang(t)).map_or(String::new(), |x| x.1.to_string()) };
        if k.is_empty() {
            continue;
        }
        match g.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1.push(t.clone()),
            None => g.push((k, vec![t.clone()])),
        }
    }
    g.retain(|x| x.1.len() >= 3);
    g.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    g.truncate(3);
    g
}

fn mix_name(kind: &str, part: usize) -> String {
    match kind {
        "now" => format!("{} mix", DAYPARTS[part]),
        "mine" => "Your mix".into(),
        _ => "Discover".into(),
    }
}

// ---------- what's asked on a thread ----------

enum Job {
    Explore,
    Charts,
    Fresh(Vec<String>),
    Mood(String),
    Playlist(String),
    Album(String),
    Mix(MixJob),
    Week(Vec<String>),
}

impl Job {
    fn run(self) -> Result<Data, String> {
        match self {
            Job::Explore => explore_from(&browse(json!({ "context": context(), "browseId": "FEmusic_explore" }))?),
            Job::Charts => charts_from(&browse(json!({ "context": context(), "browseId": "FEmusic_charts", "formData": { "selectedValues": [search::region()] } }))?),
            Job::Fresh(names) => Ok(Data::Fresh(fresh(&names, &iso(crate::epoch_ms() - 120 * DAY)))),
            Job::Mood(p) if mood_ok(&p) => mood_from(&browse(json!({ "context": context(), "browseId": "FEmusic_moods_and_genres_category", "params": p }))?),
            Job::Mood(_) => Err("not a mood".into()),
            Job::Playlist(id) => playlist(&id),
            Job::Album(id) if album_ok(&id) => album_from(&browse(json!({ "context": context(), "browseId": id }))?).map(Data::List),
            Job::Album(_) => Err("not an album".into()),
            Job::Mix(m) => make_mix(m),
            Job::Week(names) => Ok(Data::List(new_this_week(&names))),
        }
    }
}

// ---------- the page's pieces ----------

/// What a card shows over its name: a tile (its icon, the words round it), a cover (YouTube Music's, with the page's
/// sheen), or an album's plain cover (Apple's).
pub(crate) enum Pic {
    Tile(&'static Icon, String),
    Art(String),
    Album(String),
}

pub(crate) struct XCard {
    pub(crate) pic: Pic,
    pub(crate) name: String,
    pub(crate) sub: String,
    pub(crate) act: crate::Act,
}

/// The big picture beside a page's name: a tile, a cover, or its songs' covers (a tile when they have none).
enum Sleeve {
    Tile(&'static Icon, String),
    Art(String),
    Songs(Vec<Track>, String),
}

enum B {
    Pill,
    Ghost(Option<&'static Icon>),
}

/// Where a page's list is being laid out: cut at the list, its box, its width inside the scroll bar, how far down, and a
/// count for the ids of what's in it more than once.
struct L {
    pl: egui::Painter,
    list: Rect,
    inner: f32,
    y: f32,
    n: usize,
}

// a cover from an address: as a song's (screen.rs keeps covers by their song)
fn pic_track(url: &str) -> Track {
    Track { id: format!("xa:{url}"), art: url.to_string(), ..Default::default() }
}

pub(crate) fn fail_words(e: &str) -> String {
    if net::on() && !net::offline() && !net::unreached(e) { format!("Couldn't load it ({}).", e.chars().take(80).collect::<String>()) } else { "You're offline: Explore needs the internet.".into() }
}

pub(crate) fn go(s: Spec) -> crate::Act {
    crate::Act::Explore(Act::Go(Sub::List(s)))
}
pub(crate) fn pl_spec(l: &Card, label: &str) -> Spec {
    Spec { key: format!("pl:{}", l.id), label: label.into(), title: l.title.clone(), art: l.art.clone(), load: Load::Playlist(l.id.clone()) }
}
pub(crate) fn album_spec(a: &Card) -> Spec {
    Spec { key: format!("album:{}", a.id), label: if a.kind.is_empty() { "Album".into() } else { a.kind.clone() }, title: a.title.clone(), art: a.art.clone(), load: Load::Album(a.id.clone()) }
}
pub(crate) fn trending_spec() -> Spec {
    Spec { key: "trending".into(), label: "Trending".into(), title: "Trending".into(), art: String::new(), load: Load::Trending }
}

/// One of YouTube Music's albums or playlists as the page keeps it ({ k: "yt", key: "album:<id>" | "pl:<id>", label,
/// title, art }: an album saved to the library, the list songs were last played from), opened again as its list's page
/// (the page's openKept: its openYtAlbum, its openYtList).
pub fn kept_list(r: &Value) -> Option<Act> {
    let key = r["key"].as_str()?;
    let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
    let (load, label) = match key.split_once(':')? {
        ("album", id) => (Load::Album(id.into()), "Album"),
        ("pl", id) => (Load::Playlist(id.into()), "Playlist"),
        _ => return None,
    };
    let label = if s("label").is_empty() { label.into() } else { s("label") };
    Some(Act::Go(Sub::List(Spec { key: key.into(), label, title: s("title"), art: s("art"), load })))
}

// where a line of nothing (yet) sits: the box it's in — over it, in from its side, under it — and how wide that lets it
// be. Explore's shelves are the page's .albums.strip (10 over in the library, 12 in, 22 under), its moods a grid whose
// first column it takes (4 over, 8 under); the rest plain boxes
#[derive(Clone, Copy)]
struct In(f32, f32, f32, f32);

impl L {
    fn plain(&self) -> In {
        In(0., 0., 0., self.inner)
    }
    fn strip(&self) -> In {
        In(10., 12., 22., self.inner - 24.)
    }
    fn moods(&self) -> In {
        let cols = ((self.inner + 8.) / 158.).floor().max(1.);
        In(4., 0., 8., (self.inner - 8. * (cols - 1.)) / cols)
    }
}

fn quad(m: &mut Mesh, x0: f32, x1: f32, y0: f32, y1: f32, c0: Color32, c1: Color32) {
    let i = m.vertices.len() as u32;
    for (x, y, c) in [(x0, y0, c0), (x1, y0, c1), (x1, y1, c1), (x0, y1, c0)] {
        m.colored_vertex(pos2(x, y), c);
    }
    m.add_triangle(i, i + 1, i + 2);
    m.add_triangle(i, i + 2, i + 3);
}

// a mood's button: its colour from the left, gone by 70 % of the way (the page's gradient, at 22 %), and a stripe of it
// down its left side — inside its rounded corners (in bands two pixels tall where they curve)
fn mood_fill(p: &egui::Painter, r: Rect, col: Color32) {
    const R: f32 = 10.;
    let x70 = r.left() + 0.7 * r.width();
    let tint = |x: f32| fade(col, 0.22 * (1. - (x - r.left()) / (x70 - r.left())).clamp(0., 1.));
    let band = |m: &mut Mesh, y0: f32, y1: f32, inset: f32| {
        let xl = r.left() + inset;
        quad(m, xl, x70, y0, y1, tint(xl), tint(x70));
        if xl < r.left() + 4. {
            quad(m, xl, r.left() + 4., y0, y1, col, col);
        }
    };
    let mut m = Mesh::default();
    for i in 0..5 {
        let (a, b) = (2. * i as f32, 2. * i as f32 + 2.);
        let d = R - (a + b) * 0.5;
        let inset = R - (R * R - d * d).sqrt();
        band(&mut m, r.top() + a, r.top() + b, inset);
        band(&mut m, r.bottom() - b, r.bottom() - a, inset);
    }
    band(&mut m, r.top() + R, r.bottom() - R, 0.);
    p.add(Shape::mesh(m));
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn explore_start(&mut self) {}

    /// How many pages are open over Explore: one opened or closed comes in or goes as a page does (smooth.rs)
    pub(crate) fn explore_depth(&self) -> usize {
        self.explore.stack.len()
    }

    pub fn explore_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Open => {
                (self.explore.stack, self.explore.lib, self.explore.back) = (Vec::new(), false, None);
                self.act(ctx, crate::Act::Open(View::Explore));
                self.explore_fill();
            }
            Act::Go(sub) => {
                if self.page != Some(View::Explore) {
                    self.explore.stack.clear();
                    self.explore.lib = self.page == Some(View::Library); // (an album saved there: Back goes back there, as the page's)
                    self.explore.back = None;
                    self.act(ctx, crate::Act::Open(View::Explore));
                }
                self.explore.stack.push((sub, self.page_scroll));
                self.page_scroll = 0.;
                self.explore_fill();
            }
            Act::Row(i) => {
                if let Some(t) = self.x_list().and_then(|l| Some((l.get(i)?.clone(), l))) {
                    self.act(ctx, crate::Act::PlaySong(t.0, t.1));
                    self.x_from(); // (not a search's: this list's)
                }
            }
            Act::Shuffle => {
                if let Some(l) = self.x_list().filter(|l| !l.is_empty()) {
                    self.pl.set_shuffle(true);
                    self.store.set("netherflow.shuffle", "On");
                    let i = (crate::epoch_ms() % l.len() as u128) as usize;
                    self.act(ctx, crate::Act::PlaySong(l[i].clone(), l));
                    self.x_from();
                }
            }
            Act::Save => {
                let Some((Sub::List(spec), _)) = self.explore.stack.last() else { return };
                let Some(Ok(d)) = self.x_got(&spec.key) else { return };
                let Data::List(s) = &*d else { return };
                if spec.key.starts_with("album:") {
                    // (an album: saved as itself, in Library › Albums — or taken out again: the page's saveAlbum)
                    let r = json!({ "k": "yt", "key": spec.key, "label": spec.label, "title": if s.name.is_empty() { &spec.title } else { &s.name }, "art": if s.art.is_empty() { &spec.art } else { &s.art } });
                    return self.save_album(r);
                }
                let id = self.lib.new_playlist(if s.name.is_empty() { &spec.title } else { &s.name }, crate::epoch_ms());
                self.lib.add(&id, &s.tracks);
                // (one of YouTube Music's playlists: its link kept with it, as the page's src — Kept in sync reads it
                // again, and that link imported again fills this one: bridge.rs)
                if let Load::Playlist(list) = &spec.load {
                    let src = format!("https://music.youtube.com/playlist?list={list}");
                    if let Some(p) = self.lib.playlists.iter_mut().find(|p| p.id == id) {
                        p.src = src.clone();
                    }
                    self.bridge_source(&id, &src);
                }
                self.keep_lib();
                self.act(ctx, crate::Act::Open(View::Playlist(id)));
            }
            Act::Again => {
                self.explore.got.retain(|k, _| k.starts_with("mix:"));
                self.explore_fill();
            }
            Act::Blend => self.collab_blend_ask(), // (your name asked for, then your link: collab.rs)
            Act::From => {
                let Some((at, _)) = self.explore.from.clone() else { return };
                self.explore.stack = at.into_iter().map(|s| (s, 0.)).collect();
                (self.explore.lib, self.explore.back) = (false, Some(self.explore.stack.len()));
                self.act(ctx, crate::Act::Open(View::Explore));
                self.explore_fill();
            }
        }
    }

    pub fn explore_msg(&mut self, m: Msg) {
        let Msg::Got(key, r, keep) = m;
        // (a list for its week or day: kept, the same all week — or day — as the big apps keep theirs)
        if let (Ok(Data::List(s)), Some((mk, at))) = (&r, &keep) {
            if !s.tracks.is_empty() {
                let mut made = self.x_kept();
                made[mk.as_str()] = json!({ "at": at, "list": { "name": s.name, "sub": s.sub, "tracks": s.tracks.iter().map(track_json).collect::<Vec<_>>(), "empty": s.empty } });
                self.store.set(MADE, made);
            }
        }
        let ok = r.is_ok();
        self.explore.got.insert(key.clone(), (self.t, Some(r.map(Arc::new))));
        if ok && key == "explore" {
            self.x_trending();
        }
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it.
    pub fn explore_song(&mut self, _t: &Track, _at: f64) {}

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn explore_row(&self, _label: &str) -> Option<String> {
        None
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn explore_set(&mut self, _ctx: &egui::Context, _label: &str, _v: &str) -> bool {
        false
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    /// explore · xmix:n (Made for you's nth) · xchart:n · xalbum:n · xmood:n · xlist:n (a mood page's nth playlist) ·
    /// xtrend (All … trending) · xrow:n · xshuffle · xsave · xagain · xkept:n
    pub fn explore_named(&self, name: &str, arg: &str) -> Option<Act> {
        let n: usize = arg.parse().unwrap_or(0);
        let goto = |s: Spec| Some(Act::Go(Sub::List(s)));
        match name {
            "explore" => Some(Act::Open),
            "xmix" => match self.x_made().into_iter().nth(n)?.act {
                crate::Act::Explore(a) => Some(a),
                _ => None,
            },
            "xchart" => match &*self.x_got("charts")?.ok()? {
                Data::Shelves { groups, .. } => goto(pl_spec(groups.iter().flat_map(|g| &g.1).nth(n)?, "Chart")),
                _ => None,
            },
            "xalbum" => match &*self.x_got("explore")?.ok()? {
                Data::Explore { albums, .. } => goto(album_spec(albums.get(n)?)),
                _ => None,
            },
            "xmood" => match &*self.x_got("explore")?.ok()? {
                Data::Explore { moods, .. } => moods.get(n).map(|m| Act::Go(Sub::Mood { params: m.params.clone(), title: m.title.clone() })),
                _ => None,
            },
            "xlist" => {
                let Some((Sub::Mood { params, .. }, _)) = self.explore.stack.last() else { return None };
                match &*self.x_got(&format!("mood:{params}"))?.ok()? {
                    Data::Shelves { groups, .. } => goto(pl_spec(groups.iter().flat_map(|g| &g.1).nth(n)?, "Playlist")),
                    _ => None,
                }
            }
            "xtrend" => goto(trending_spec()),
            "xrow" => Some(Act::Row(n)),
            "xshuffle" => Some(Act::Shuffle),
            "xsave" => Some(Act::Save),
            "xkept" => kept_list(self.lib.albums.get(n)?), // (the nth album saved to the library, one of YouTube Music's)
            "xagain" => Some(Act::Again),
            "xfrom" => Some(Act::From), // (the player's "from" pressed, songs played from Explore)
            _ => None,
        }
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn explore_log(&self) -> Vec<String> {
        let mut out: Vec<String> = self.explore_from().map(|name| format!("   playing from {name}")).into_iter().collect();
        if self.page != Some(View::Explore) {
            return out;
        }
        let st = |key: &str, n: &dyn Fn(&Data) -> usize| match self.explore.got.get(key) {
            Some((_, Some(Ok(d)))) => n(d).to_string(),
            Some((_, Some(Err(_)))) => "failed".into(),
            _ => "loading".into(),
        };
        let said = |keys: &[&str]| {
            keys.iter()
                .find_map(|k| match self.explore.got.get(*k) {
                    Some((_, Some(Err(e)))) => Some(format!(" | said {}", fail_words(e))),
                    _ => None,
                })
                .unwrap_or_default()
        };
        let lists = |d: &Data| if let Data::Shelves { groups, .. } = d { groups.iter().map(|g| g.1.len()).sum() } else { 0 };
        let line = match self.explore.stack.last() {
            None => format!(
                "explore sections 6 | made {} | fresh {} | charts {} | albums {} | trending {} | moods {}{}",
                self.x_made().len(),
                st("fresh", &|d| if let Data::Fresh(v) = d { v.len() } else { 0 }),
                st("charts", &lists),
                st("explore", &|d| if let Data::Explore { albums, .. } = d { albums.len() } else { 0 }),
                st("explore", &|d| if let Data::Explore { trending, .. } = d { trending.len() } else { 0 }),
                st("explore", &|d| if let Data::Explore { moods, .. } = d { moods.len() } else { 0 }),
                said(&["fresh", "charts", "explore"])
            ),
            Some((Sub::Mood { params, title }, _)) => {
                let k = format!("mood:{params}");
                format!("explore mood {title} | groups {} | lists {}{}", st(&k, &|d| if let Data::Shelves { groups, .. } = d { groups.len() } else { 0 }), st(&k, &lists), said(&[&k]))
            }
            Some((Sub::List(spec), _)) => {
                let k = self.x_key(spec);
                format!("explore list {} | {} | songs {}{}", self.x_name(spec), spec.label, st(k, &|d| if let Data::List(s) = d { s.tracks.len() } else { 0 }), said(&[k]))
            }
        };
        out.push(line);
        // (a list's line under its name — a mix's says what it's made from)
        if let Some((Sub::List(spec), _)) = self.explore.stack.last() {
            if let Some(Ok(d)) = self.x_got(self.x_key(spec)) {
                if let Data::List(s) = &*d {
                    out.extend((!s.sub.is_empty()).then(|| format!("   explore sub {}", s.sub)));
                }
            }
        }
        out
    }

    /// The player's "from" for songs played from Explore (App.from: View::Explore): the list's name, as its page showed
    /// it — Explore itself: Explore (screen.rs).
    pub fn explore_from(&self) -> Option<String> {
        (self.from == Some(View::Explore)).then(|| self.explore.from.as_ref().map(|f| f.1.clone())).flatten()
    }

    /// That list as it's kept with the last song (newest.rs): one of YouTube Music's own playlists or albums, as the
    /// page's here() keeps it ({ k: "yt", key, label, title, art }). A mix, Trending, a week's or a day's list, made on
    /// the spot: none, as the page's.
    pub fn explore_keep(&self) -> Option<Value> {
        let (Some(Sub::List(s)), name) = self.explore.from.as_ref()? else { return None };
        matches!(s.load, Load::Playlist(_) | Load::Album(_)).then(|| json!({ "k": "yt", "key": s.key, "label": s.label, "title": name, "art": s.art }))
    }

    /// … and back after a restart (newest.rs, as the app starts): the player's "from" names it again, and opens it.
    pub fn explore_kept(&mut self, r: &Value) -> Option<View> {
        let Act::Go(sub) = kept_list(r)? else { return None };
        self.explore.from = Some((Some(sub), r["title"].as_str()?.to_string()));
        Some(View::Explore)
    }

    /// Back from a page over Explore: the page under it, where it was scrolled to; from Explore itself, the library.
    /// Opened by the player's "from": closed, as the page's.
    pub fn explore_back(&mut self) -> Option<View> {
        if self.explore.back == Some(self.explore.stack.len()) {
            self.explore.back = None;
            return None;
        }
        match self.explore.stack.pop() {
            Some((_, scroll)) => {
                self.page_scroll = scroll;
                if self.explore.stack.is_empty() && std::mem::take(&mut self.explore.lib) {
                    return Some(View::Library);
                }
                self.explore_fill();
                Some(View::Explore)
            }
            None => Some(View::Library),
        }
    }

    // ---------- what it's made from ----------

    // a part as it is: None while it's asked (or never was)
    pub(crate) fn x_got(&self, key: &str) -> Option<Result<Arc<Data>, String>> {
        self.explore.got.get(key)?.1.clone()
    }

    // a list's part: Trending's are Explore's own until they're there
    pub(crate) fn x_key<'a>(&self, spec: &'a Spec) -> &'a str {
        if spec.load == Load::Trending && !self.explore.got.contains_key("trending") { "explore" } else { &spec.key }
    }

    // a list's name as its page shows it: its own once it's come, the card's till then
    pub(crate) fn x_name(&self, spec: &Spec) -> String {
        match self.x_got(self.x_key(spec)) {
            Some(Ok(d)) => match &*d {
                Data::List(s) if !s.name.is_empty() => s.name.clone(),
                _ => spec.title.clone(),
            },
            _ => spec.title.clone(),
        }
    }

    // songs played from the page shown: it, for the player's "from" (the page's here(): its name then, and opened again)
    pub(crate) fn x_from(&mut self) {
        let at = self.explore.stack.last().map(|s| s.0.clone());
        let name = match &at {
            Some(Sub::List(spec)) => self.x_name(spec),
            _ => "Explore".to_string(),
        };
        (self.from, self.explore.from) = (Some(View::Explore), Some((at, name)));
    }

    // the songs of the list shown (on Explore itself: Trending's)
    pub(crate) fn x_list(&self) -> Option<Vec<Track>> {
        let d = match self.explore.stack.last() {
            None => self.x_got("explore")?.ok()?,
            Some((Sub::List(spec), _)) => self.x_got(&spec.key)?.ok()?,
            Some(_) => return None,
        };
        match &*d {
            Data::Explore { trending, .. } => Some(trending.clone()),
            Data::List(s) => Some(s.tracks.clone()),
            _ => None,
        }
    }

    // Trending's own page: the songs Explore came with
    fn x_trending(&mut self) {
        let open = self.explore.stack.iter().any(|(s, _)| matches!(s, Sub::List(Spec { load: Load::Trending, .. })));
        if !open || self.explore.got.contains_key("trending") {
            return;
        }
        if let Some(Ok(d)) = self.x_got("explore") {
            if let Data::Explore { trending, .. } = &*d {
                let s = Songs { name: "Trending".into(), tracks: trending.clone(), ..Default::default() };
                self.explore.got.insert("trending".into(), (self.t, Some(Ok(Arc::new(Data::List(s))))));
            }
        }
    }

    // what you love (the page's myTaste): the most played, then the liked songs — once each (collab.rs's, as Mix with a
    // friend has it)
    fn x_taste(&self) -> Vec<Track> {
        self.collab_taste()
    }

    // a value kept by the page as words (JSON in a string), or as it is
    fn x_json(&self, key: &str) -> Value {
        match self.store.json(key) {
            Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
            v => v.clone(),
        }
    }

    fn x_kept(&self) -> Value {
        Some(self.x_json(MADE)).filter(Value::is_object).unwrap_or_else(|| json!({}))
    }

    // the artists followed (an artist's page: Follow)
    pub(crate) fn x_follows(&self) -> Vec<String> {
        self.x_json("netherflow.follows").as_array().map(|a| a.iter().filter_map(|x| Some(x["name"].as_str()?.to_string())).collect()).unwrap_or_default()
    }

    // the artists whose new music is looked for: followed, played most, liked (ten, or as many as are followed — the
    // page's newFromArtists)
    fn x_names(&self) -> Vec<String> {
        let follows = self.x_follows();
        let n = follows.len().max(10);
        let mut seen = HashSet::new();
        let all = self.stats_for("all");
        let played = all.artists.iter().map(|a| a.0.clone());
        let liked = self.lib.liked.iter().map(|t| search::first_artist(&t.artist).trim().to_string());
        follows.into_iter().chain(played).chain(liked).filter(|s| !s.is_empty() && seen.insert(s.clone())).take(n).collect()
    }

    fn x_mix(&self, kind: &'static str, only: Option<Vec<Track>>, name: &str, sub: &str) -> MixJob {
        let mut seeds = only.unwrap_or_else(|| self.x_taste());
        // (the time of day's mix: made from what's played at this time of day once it's learnt it — three songs or more —,
        // till then from your taste)
        let around = if kind == "now" && !seeds.is_empty() { played_around(self.store.json("netherflow.stats"), self.explore.when.0) } else { Vec::new() };
        let learnt = around.len() >= 3;
        if learnt {
            seeds = around;
        }
        // (Autoplay's memory: the songs heard, how much each artist is liked)
        let mem = self.x_json("netherflow.autoplay.mem");
        let mut known: HashSet<String> = seeds.iter().map(search::song_key).collect();
        known.extend(self.lib.playlists.iter().flat_map(|p| p.tracks.iter().map(search::song_key)));
        known.extend(mem["heard"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)));
        let taste = mem["taste"].as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect()).unwrap_or_default();
        let sub = match (sub, kind) {
            ("", "now") if learnt => "What you play at this hour, and more like it",
            ("", "now") => "Your most played for now: it learns as you listen",
            ("", "mine") => "Your most played, and more like them",
            ("", _) => "Songs you haven't played, like the ones you love",
            (s, _) => s,
        };
        MixJob { kind, seeds, known, taste, name: if name.is_empty() { mix_name(kind, self.explore.when.0) } else { name.into() }, sub: sub.into() }
    }

    // a part asked for, unless it's being asked or came in the last 20 minutes (a list kept for its week or day: as kept)
    fn x_want(&mut self, key: &str, job: Job, keep: Option<(String, String)>) {
        match self.explore.got.get(key) {
            Some((_, None)) => return,
            Some((at, Some(Ok(_)))) if self.t - at < 1200. => return,
            _ => {}
        }
        if let Some((mk, at)) = &keep {
            let made = self.x_kept();
            let e = &made[mk.as_str()];
            let tracks: Vec<Track> = e["list"]["tracks"].as_array().map(|a| a.iter().filter_map(track_from).collect()).unwrap_or_default();
            if e["at"].as_str() == Some(at.as_str()) && !tracks.is_empty() {
                let s = |k: &str| e["list"][k].as_str().unwrap_or("").to_string();
                let list = Songs { name: s("name"), sub: s("sub"), art: String::new(), tracks, empty: s("empty") };
                self.explore.got.insert(key.into(), (self.t, Some(Ok(Arc::new(Data::List(list))))));
                return;
            }
        }
        if !net::on() {
            self.explore.got.insert(key.into(), (self.t, Some(Err("offline".into()))));
            return;
        }
        self.explore.got.insert(key.into(), (self.t, None));
        let (tx, ctx, key) = (self.tx.clone(), self.ctx.clone(), key.to_string());
        std::thread::spawn(net::as_here(move || {
            let r = job.run();
            let _ = tx.send(crate::Msg::Explore(Msg::Got(key, r, keep)));
            ctx.request_repaint();
        }));
    }

    // what the page itself asks for — only pointed at (net::behind), its lists alone: the new music of the artists played is
    // twenty questions to Apple and more
    pub(crate) fn x_first(&mut self) {
        self.x_want("explore", Job::Explore, None);
        self.x_want("charts", Job::Charts, None);
        if !net::unwaited() {
            let names = self.x_names();
            self.x_want("fresh", Job::Fresh(names), None);
        }
    }

    // the page shown, its parts asked for (what failed: again)
    pub(crate) fn explore_fill(&mut self) {
        let (days, hour) = local_now();
        self.explore.when = (daypart(hour), week_from(days, 1), week_from(days, 5), day_key(days));
        self.explore.kinds = taste_kinds(&self.x_taste());
        match self.explore.stack.last().map(|x| x.0.clone()) {
            None => self.x_first(),
            Some(Sub::Mood { params, .. }) => self.x_want(&format!("mood:{params}"), Job::Mood(params.clone()), None),
            Some(Sub::List(spec)) => {
                let w = self.explore.when.clone();
                let (job, keep) = match &spec.load {
                    Load::Playlist(id) => (Job::Playlist(id.clone()), None),
                    Load::Album(id) => (Job::Album(id.clone()), None),
                    Load::Trending => {
                        self.x_want("explore", Job::Explore, None);
                        return self.x_trending();
                    }
                    Load::Mix(kind) => (Job::Mix(self.x_mix(kind, None, "", "")), None),
                    Load::Weekly => (Job::Mix(self.x_mix("new", None, "Weekly picks", "New to you, like what you love | new every Monday")), Some(("weekly".to_string(), w.1))),
                    Load::Week => (Job::Week(self.x_names()), Some(("fresh".to_string(), w.2))),
                    Load::Daily(kind) => {
                        let songs = self.explore.kinds.iter().find(|x| x.0 == *kind).map(|x| x.1.clone()).unwrap_or_default();
                        let job = self.x_mix("daily", Some(songs), &format!("Today's mix | {kind}"), &format!("{kind}: your own and more like them | new every day"));
                        (Job::Mix(job), Some((format!("daily:{kind}"), w.3)))
                    }
                };
                self.x_want(&spec.key, job, keep);
            }
        }
    }

    // Made for you's cards: the mixes, the lists kept for their week or day, one for each kind of music played most, and
    // a mix with a friend
    pub(crate) fn x_made(&self) -> Vec<XCard> {
        let (part, w1, w5, day) = &self.explore.when;
        let now = mix_name("now", *part);
        let card = |ic: &'static Icon, ring: &str, name: &str, sub: &str, act: crate::Act| XCard { pic: Pic::Tile(ic, ring.into()), name: name.into(), sub: sub.into(), act };
        let list = |key: String, title: &str, load: Load| go(Spec { key, label: "Made for you".into(), title: title.into(), art: String::new(), load });
        let mut v = vec![
            card(&icons::LINE_HEART, "Your mix", "Your mix", "Your most played, and more like them", list("mix:mine".into(), "Your mix", Load::Mix("mine"))),
            card(&icons::COMPASS, "Discover", "Discover", "New to you, like what you love", list("mix:new".into(), "Discover", Load::Mix("new"))),
            card(&CLOCK, &now, &now, "What you play at this hour", list(format!("mix:now:{part}"), &now, Load::Mix("now"))),
            card(&icons::COMPASS, "Weekly picks", "Weekly picks", "Songs new to you | new every Monday", list(format!("made:weekly:{w1}"), "Weekly picks", Load::Weekly)),
            card(&RADIO, "New this week", "New this week", "From your artists | new every Friday", list(format!("made:fresh:{w5}"), "New this week", Load::Week)),
        ];
        for (kind, _) in &self.explore.kinds {
            let name = format!("Today's mix | {kind}");
            v.push(card(&RADIO, &format!("Today's {kind}"), &name, &format!("{kind} | new every day"), list(format!("made:daily:{kind}:{day}"), &name, Load::Daily(kind.clone()))));
        }
        v.push(card(&FRIENDS, "Mix with a friend", "Mix with a friend", "Your taste and a friend's, in one playlist", crate::Act::Explore(Act::Blend)));
        v
    }

    // ---------- the page ----------

    /// Its page (View::Explore), over the whole window: Explore itself, or the page opened over it.
    pub fn explore_page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, room: &mut u32) {
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        // the page's colour over the backdrop, as the library's
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        vgrad(&p, c.s, fade(th.bg, 0.3), fade(th.bg, 0.55));

        // ---------- what this page is: the words over its name, its name, the line over it, its picture, buttons ----------
        let sub = self.explore.stack.last().map(|x| x.0.clone());
        let (kind, name, line, sleeve, btns) = match &sub {
            None => ("Explore".to_string(), "Explore".to_string(), "Charts, new music, moods | mixes from what you play".to_string(), Sleeve::Tile(&icons::COMPASS, "Explore".into()), Vec::new()),
            Some(Sub::Mood { params, title }) => {
                let line = match self.x_got(&format!("mood:{params}")) {
                    None => "Loading…".to_string(),
                    Some(Ok(d)) => match &*d {
                        Data::Shelves { groups, .. } => format!("{} | by YouTube Music", crate::ui::many(groups.iter().map(|g| g.1.len()).sum(), "playlist")),
                        _ => String::new(),
                    },
                    Some(Err(_)) => String::new(),
                };
                ("Moods & genres".to_string(), title.clone(), line, Sleeve::Tile(&icons::COMPASS, title.clone()), Vec::new())
            }
            Some(Sub::List(spec)) => {
                let waiting = if spec.art.is_empty() { Sleeve::Tile(&icons::NOTE, spec.title.clone()) } else { Sleeve::Art(spec.art.clone()) };
                match self.x_got(self.x_key(spec)) {
                    None => (spec.label.clone(), spec.title.clone(), "Loading…".to_string(), waiting, Vec::new()),
                    Some(Ok(d)) if matches!(&*d, Data::List(_)) => {
                        let Data::List(s) = &*d else { unreachable!() };
                        let n = s.tracks.len();
                        let mins = (s.tracks.iter().map(|t| t.dur).sum::<f64>() / 60.).round();
                        let line = if !s.sub.is_empty() { s.sub.clone() } else if mins > 0. { format!("{} | {mins} min", crate::ui::many(n, "song")) } else { crate::ui::many(n, "song") };
                        let art = if s.art.is_empty() { spec.art.clone() } else { s.art.clone() };
                        let sleeve = if art.is_empty() { Sleeve::Songs(s.tracks.clone(), spec.title.clone()) } else { Sleeve::Art(art) };
                        let mut b: Vec<(B, String, crate::Act)> = Vec::new();
                        if n > 0 {
                            b.push((B::Pill, "Play all".into(), crate::Act::Explore(Act::Row(0))));
                            b.push((B::Ghost(None), "Shuffle".into(), crate::Act::Explore(Act::Shuffle)));
                            // (an album: Save album, or Saved — kept as itself, the page's paintSave; a list: a playlist of the library's)
                            b.push(match spec.key.starts_with("album:").then(|| self.lib.albums.iter().any(|x| crate::artist::kept_key(x) == format!("yt:{}", spec.key))) {
                                Some(on) => (B::Ghost(Some(if on { &icons::CHECK } else { &icons::PLUS })), if on { "Saved" } else { "Save album" }.into(), crate::Act::Explore(Act::Save)),
                                None => (B::Ghost(Some(&icons::PLUS)), "Save to Library".into(), crate::Act::Explore(Act::Save)),
                            });
                            b.push((B::Ghost(Some(&icons::CAR)), "Road trip".into(), crate::Act::Trip(crate::trip::Act::Songs(if s.name.is_empty() { spec.title.clone() } else { s.name.clone() }, s.tracks.clone())))); // (trip.rs)
                        }
                        (spec.label.clone(), if s.name.is_empty() { spec.title.clone() } else { s.name.clone() }, line, sleeve, b)
                    }
                    Some(_) => (spec.label.clone(), spec.title.clone(), String::new(), waiting, Vec::new()),
                }
            }
        };
        let top = self.x_head(ui, c, &p, &kind, &name, &line, sleeve, btns, acts, room);

        // ---------- its list: scrolled by the wheel ----------
        let list = Rect::from_min_max(pos2(pad, top), pos2(w - pad, h - 18.));
        if !crate::themes::look::frost(c, &p, list, 0., 1.) {
            p.rect_filled(list, 0., fade(th.bg, 0.35)); // (the page's .lib .results: a tint of its own over the backdrop)
        }
        p.hline(list.x_range(), top + 0.5, Stroke::new(1., th.hair()));
        let mut l = L { pl: p.with_clip_rect(list.intersect(p.clip_rect())), list, inner: crate::pages::rows_room(&ctx, "x", list), y: list.top() + 1. - self.page_scroll, n: 0 };
        let y0 = l.y;
        if self.menu.is_none() && self.ask.is_none() && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| list.contains(at)) {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let plain = l.plain();
        // (its songs laid out as they come — Trending's, a list's: they come in, song_row)
        let (id, got) = match &sub {
            None => (String::new(), self.x_got("explore").is_some()),
            Some(Sub::List(spec)) => (spec.key.clone(), self.x_got(self.x_key(spec)).is_some()),
            Some(Sub::Mood { params, .. }) => (params.clone(), false),
        };
        crate::pages::rows_at(&ctx, "x", crate::pages::sig((id, got)), self.t, self.page_at);
        match &sub {
            None => self.x_front(ui, c, &mut l, acts, room),
            Some(Sub::Mood { params, .. }) => match self.x_got(&format!("mood:{params}")) {
                None => self.x_note(&mut l, &th, "Loading…", plain),
                Some(Err(e)) => self.x_fail(ui, c, &mut l, &e, acts, plain),
                Some(Ok(d)) => {
                    if let Data::Shelves { groups, .. } = &*d {
                        for (i, (g, ls)) in groups.iter().enumerate() {
                            self.x_title(&mut l, &th, g);
                            let cards = ls.iter().map(|x| XCard { pic: Pic::Art(x.art.clone()), name: x.title.clone(), sub: x.sub.strip_prefix("Playlist • ").unwrap_or(&x.sub).to_string(), act: go(pl_spec(x, "Playlist")) }).collect();
                            self.x_strip(ui, c, &mut l, &format!("m{params}{i}"), cards, acts, room);
                        }
                    }
                }
            },
            Some(Sub::List(spec)) => match self.x_got(self.x_key(spec)) {
                None => self.x_note(&mut l, &th, "Loading…", plain),
                Some(Err(e)) => self.x_fail(ui, c, &mut l, &e, acts, plain),
                Some(Ok(d)) => {
                    if let Data::List(s) = &*d {
                        if s.tracks.is_empty() {
                            self.x_note(&mut l, &th, if s.empty.is_empty() { "Nothing in it right now." } else { &s.empty }, plain);
                        } else {
                            self.x_rows(ui, c, &mut l, &s.tracks, s.tracks.len(), acts, room);
                        }
                    }
                }
            },
        }
        // (how far it goes: the wheel stops at its end; a thin bar in the mood's colour says where)
        crate::pages::scroll_bar(ui, &p, &th, "x", list, l.y - y0, &mut self.page_scroll);
    }

    // Explore itself: Made for you, what's new from the artists played, the charts, new albums and singles, Trending, moods
    fn x_front(&mut self, ui: &mut egui::Ui, c: &Cx, l: &mut L, acts: &mut Vec<crate::Act>, room: &mut u32) {
        let th = c.th;
        self.x_title(l, &th, "Made for you");
        let mine = self.x_made();
        self.x_strip(ui, c, l, "mine", mine, acts, room);

        self.x_title(l, &th, if self.x_follows().is_empty() { "New from artists you play" } else { "New from artists you follow and play" });
        let (plain, strip, grid) = (l.plain(), l.strip(), l.moods());
        match self.x_got("fresh") {
            None => self.x_note(l, &th, "Loading…", strip),
            Some(Err(e)) => self.x_fail(ui, c, l, &e, acts, strip),
            Some(Ok(d)) => match &*d {
                Data::Fresh(v) if !v.is_empty() => {
                    // (an album: its own page, as Search's open — artist.rs)
                    let cards = v
                        .iter()
                        .map(|(a, day)| {
                            let by: Vec<&str> = [a.artist.as_str(), &day[..day.len().min(4)]].into_iter().filter(|x| !x.is_empty()).collect();
                            XCard { pic: Pic::Album(a.art.clone()), name: a.name.clone(), sub: by.join(" | "), act: crate::Act::Artist(crate::artist::Act::Album(a.clone())) }
                        })
                        .collect();
                    self.x_strip(ui, c, l, "fresh", cards, acts, room);
                }
                _ => self.x_note(l, &th, "New albums from artists you play show up here.", strip),
            },
        }

        self.x_title(l, &th, "Charts");
        match self.x_got("charts") {
            None => self.x_note(l, &th, "Loading…", plain),
            Some(Err(e)) => self.x_fail(ui, c, l, &e, acts, plain),
            Some(Ok(d)) => {
                if let Data::Shelves { at, groups, .. } = &*d {
                    for (i, (g, ls)) in groups.iter().enumerate() {
                        self.x_group(l, &th, &if at.is_empty() { g.clone() } else { format!("{g} | {at}") });
                        let cards = ls.iter().map(|x| XCard { pic: Pic::Art(x.art.clone()), name: x.title.clone(), sub: x.sub.clone(), act: go(pl_spec(x, "Chart")) }).collect();
                        self.x_strip(ui, c, l, &format!("c{i}"), cards, acts, room);
                    }
                }
            }
        }

        let ex = self.x_got("explore");
        for (head, part) in [("New albums & singles", 0), ("Trending", 1), ("Moods & genres", 2)] {
            self.x_title(l, &th, head);
            let at = [strip, plain, grid][part]; // (the shelf's own box: a strip, a plain one, the moods' grid)
            let d = match &ex {
                None => {
                    self.x_note(l, &th, "Loading…", at);
                    continue;
                }
                Some(Err(e)) => {
                    self.x_fail(ui, c, l, e, acts, at);
                    continue;
                }
                Some(Ok(d)) => d.clone(),
            };
            let Data::Explore { albums, moods, trending } = &*d else { continue };
            match part {
                0 => {
                    let cards = albums.iter().map(|a| XCard { pic: Pic::Art(a.art.clone()), name: a.title.clone(), sub: a.sub.clone(), act: go(album_spec(a)) }).collect();
                    self.x_strip(ui, c, l, "albums", cards, acts, room);
                }
                1 => {
                    self.x_rows(ui, c, l, trending, 10, acts, room);
                    if trending.len() > 10 {
                        let words = format!("All {} trending", trending.len());
                        let r = Rect::from_min_size(pos2(l.list.left(), l.y + 10.), vec2(lbl(&words, th.a).w(500.).width(&l.pl) + 32., 36.8));
                        if self.x_ghost(ui, &th, &l.pl, r, "x-more", &words, None) {
                            acts.push(go(trending_spec()));
                        }
                        l.y += 10. + 36.8 + 4.;
                    }
                }
                _ => self.x_moods(ui, c, l, moods, acts),
            }
        }
    }

    // the top line, then the head: the sleeve with its record, the line over the name, the name, its buttons (the library
    // page's own layout, pages.rs); where the list starts
    #[allow(clippy::too_many_arguments)]
    fn x_head(&mut self, ui: &mut egui::Ui, c: &Cx, p: &egui::Painter, kind: &str, name: &str, line: &str, sleeve: Sleeve, btns: Vec<(B, String, crate::Act)>, acts: &mut Vec<crate::Act>, room: &mut u32) -> f32 {
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        let back = link(ui, p, "x-back", pos2(pad, 36.4), "← Back", th.ink);
        let esc = lbl("esc", th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(crate::Act::Back);
        }
        crate::ui::kind(p, lbl(kind, th.ink(0.5)), w, c.h, pad, self.full_k);

        let art = (0.17 * w).clamp(104., 200.);
        let x0 = pad + art * 1.45 + (0.03 * w).clamp(16., 36.);
        let colw = (w - pad - x0).max(120.);
        let fs = (0.08 * w).clamp(40., 116.);
        let lines = ui::poster_lines(p, &name.to_uppercase(), fs, colw);
        let name_h = lines.len().max(1) as f32 * 0.92 * fs;
        // (the buttons: side by side, 18 apart, on as many rows as they need)
        let mut place: Vec<(f32, usize, f32, f32)> = Vec::new();
        let mut rows: Vec<f32> = vec![0.];
        let mut x = 0.;
        for (b, words, _) in &btns {
            let tw = lbl(words, th.ink).w(500.).width(p); // (a pill's words, outlined or not: 500)
            let (bw, bh) = match b {
                B::Pill => (tw + 40., 38.8),
                B::Ghost(ic) => (tw + 32. + if ic.is_some() { 23. } else { 0. }, 36.8),
            };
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
        let sl = Rect::from_min_size(pos2(pad, head_top + head_h - art), vec2(art, art));
        self.vinyl(p, &th, pos2(sl.center().x + 0.92 * art * 0.45, sl.center().y), 0.46 * art);
        shadow(p, sl, 6., 30., 70., 0.6);
        let turn = self.t as f32 * std::f32::consts::TAU / 30.;
        match sleeve {
            Sleeve::Tile(ic, ring) => self.tile(p, &th, sl, ic, &ring, None, false, turn, None),
            Sleeve::Art(url) => {
                if !self.art(&ctx, p, sl, &[pic_track(&url)], room) {
                    p.rect_filled(sl, 6., th.hair());
                }
            }
            Sleeve::Songs(ts, title) => {
                if !self.art(&ctx, p, sl, &ts, room) {
                    self.tile(p, &th, sl, &icons::NOTE, &title, None, false, turn, None);
                }
            }
        }
        p.hline(x0..=x0 + 34., ty + 8.4, Stroke::new(1., th.a));
        lbl(line, th.a).max(colw - 46.).paint(p, pos2(x0 + 46., ty + 8.4), Align2::LEFT_CENTER);
        ui::poster(p, pos2(x0, ty + 16.8 + sub_gap), &lines, fs, th.ink, 0.92);
        let by = ty + 16.8 + sub_gap + name_h + 14.;
        for (i, ((b, words, act), (bx, row, bw, bh))) in btns.into_iter().zip(place).enumerate() {
            let top = by + rows[..row].iter().sum::<f32>() + 18. * row as f32 + (rows[row] - bh) * 0.5;
            let r = Rect::from_min_size(pos2(x0 + bx, top), vec2(bw, bh));
            let id = format!("x-b{i}");
            let hit = match b {
                B::Pill => {
                    let hr = ui::hit(ui, &id, r, &words);
                    crate::pages::pill(p, &th, r, &words);
                    hr.clicked()
                }
                B::Ghost(ic) => self.x_ghost(ui, &th, p, r, &id, &words, ic),
            };
            if hit {
                acts.push(act);
            }
        }
        head_top + head_h + 14.
    }

    // a section's name (the page's .hist-h)
    fn x_title(&self, l: &mut L, th: &Th, words: &str) {
        lbl(words, th.a).paint(&l.pl, pos2(l.list.left() + 12., l.y + 26.4), Align2::LEFT_CENTER);
        l.y += 42.8;
    }

    // a chart's group (the page's .x-group: smaller, quieter)
    fn x_group(&self, l: &mut L, th: &Th, words: &str) {
        lbl(words, th.ink(0.6)).size(10.).paint(&l.pl, pos2(l.list.left() + 12., l.y + 14. + 8.), Align2::LEFT_CENTER);
        l.y += 14. + 16. + 2.;
    }

    // a line where there's nothing (yet): the page's p.empty, its margins too, in the box it's in
    fn x_note(&self, l: &mut L, th: &Th, words: &str, at: In) {
        let In(top, side, under, w) = at;
        l.y += top + crate::pages::empty_note(&l.pl, th, pos2(l.list.left() + side, l.y + top), w, words) + under;
    }

    // what went wrong, and Try again (the page's .x-fail: its words — p.empty, no margins — and 14 after them the
    // button, under them, 14 down, when there's no room beside them), in the box it's in
    #[allow(clippy::too_many_arguments)]
    fn x_fail(&mut self, ui: &mut egui::Ui, c: &Cx, l: &mut L, e: &str, acts: &mut Vec<crate::Act>, at: In) {
        let th = c.th;
        let In(top, side, under, w) = at;
        let (x, y) = (l.list.left() + side, l.y + top);
        let words = fail_words(e);
        let t = txt(&words, 12., Fam::Mono, th.ink(0.55)).ls(0.02).lh(19.2);
        let one = t.width(&l.pl) + 24.;
        let g = t.wrap(w - 24.).galley(&l.pl);
        let ph = 52. + g.size().y.max(19.2);
        l.pl.galley(pos2(x + 12., y + 26.), g, th.ink(0.55));
        let bw = lbl("Try again", th.a).w(500.).width(&l.pl) + 32.;
        let beside = one + 14. + bw <= w;
        let b = if beside { Rect::from_min_size(pos2(x + one + 14., y + ph * 0.5 - 18.4), vec2(bw, 36.8)) } else { Rect::from_min_size(pos2(x, y + ph + 14.), vec2(bw, 36.8)) };
        l.n += 1;
        if self.x_ghost(ui, &th, &l.pl, b, &format!("x-again{}", l.n), "Try again", None) {
            acts.push(crate::Act::Explore(Act::Again));
        }
        l.y += top + if beside { ph } else { ph + 14. + 36.8 } + under;
    }

    // the page's .pill.ghost (pages.rs), pressed where it's seen — out of sight, Tab still reaches it, and given the keys
    // it's brought into view: whether it was pressed
    #[allow(clippy::too_many_arguments)]
    fn x_ghost(&mut self, ui: &mut egui::Ui, th: &Th, p: &egui::Painter, r: Rect, id: &str, words: &str, ic: Option<&'static Icon>) -> bool {
        let keys = ui::keys_at(ui.ctx());
        let hr = ui::hit(ui, id, r.intersect(p.clip_rect()), words);
        if ui::keys_came(ui.ctx(), keys) {
            self.page_scroll += ui::into_view(r, p.clip_rect());
        }
        self.ghost(p, th, r, ic, words);
        hr.clicked()
    }

    // songs, one under another (the library's rows), `n` at most
    #[allow(clippy::too_many_arguments)]
    fn x_rows(&mut self, ui: &mut egui::Ui, c: &Cx, l: &mut L, songs: &[Track], n: usize, acts: &mut Vec<crate::Act>, room: &mut u32) {
        for (i, t) in songs.iter().take(n).enumerate() {
            let r = Rect::from_min_size(pos2(l.list.left(), l.y), vec2(l.inner, 77.));
            l.y += 77.;
            // (what's in sight, and the row just past either edge, unseen: Tab reaches it, brought into view — pages.rs)
            if !r.intersect(l.list.expand2(vec2(0., 78.))).is_positive() {
                continue;
            }
            let keys = ui::keys_at(&c.ctx);
            let (hit, more, _) = self.song_row(ui, c, &l.pl, l.list, r, &format!("x-row{i}"), i + 1, t, 0., false, false, room);
            if ui::keys_came(&c.ctx, keys) {
                self.page_scroll += ui::into_view(r, l.list);
            }
            if hit {
                acts.push(crate::Act::Explore(Act::Row(i)));
            }
            if let Some(by) = more {
                acts.push(crate::Act::SongMenu(Menu { t: t.clone(), by, list: None, lists: false }));
            }
        }
    }

    // a row of cards (the page's .albums.strip: 150 wide, side by side, cut at the list's edge), moved along by a
    // sideways wheel (or Shift and the wheel)
    #[allow(clippy::too_many_arguments)]
    fn x_strip(&mut self, ui: &mut egui::Ui, c: &Cx, l: &mut L, id: &str, cards: Vec<XCard>, acts: &mut Vec<crate::Act>, room: &mut u32) {
        let (ctx, th) = (c.ctx.clone(), c.th);
        let (cw, pw) = (150., 134.);
        let names: Vec<_> = cards.iter().map(|x| crate::pages::card_name(&x.name, th.ink).wrap(pw).galley(&l.pl)).collect();
        let subs: Vec<_> = cards.iter().map(|x| txt(&x.sub, 9.5, Fam::Mono, th.ink(0.5)).ls(0.1).up().lh(15.2).wrap(pw).galley(&l.pl)).collect();
        let rh = (0..cards.len()).map(|i| 8. + pw + 6. + ui::css_h(&names[i]).max(19.55) + 6. + ui::css_h(&subs[i]).max(15.2) + 8.).fold(0., f32::max);
        let top = l.y + 10.; // (the library's .albums: 10 over them)
        l.y = top + rh + 22.;
        let band = Rect::from_min_max(pos2(l.list.left(), top), pos2(l.list.left() + l.inner, top + rh));
        let clip = band.intersect(l.list);
        // (in sight, and a strip or a card just past an edge, unseen: Tab reaches it, brought into view)
        let near = band.expand2(vec2(cw + 10., 0.)).intersect(l.list.expand2(vec2(0., rh + 32.)));
        if !near.is_positive() {
            return;
        }
        let most = (cards.len() as f32 * (cw + 10.) - 10. + 24. - l.inner).max(0.);
        let mut at = self.explore.slid.get(id).copied().unwrap_or(0.);
        at = at.clamp(0., most);
        self.explore.slid.insert(id.to_string(), at);
        let pc = l.pl.with_clip_rect(clip);
        for (i, card) in cards.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(l.list.left() + 12. + i as f32 * (cw + 10.) - at, top), vec2(cw, rh));
            let seen = r.intersect(clip);
            if !r.intersect(near).is_positive() {
                continue;
            }
            let key = format!("x-{id}-{i}");
            let keys = ui::keys_at(&ctx);
            let hr = ui::hit(ui, &key, seen, &card.name);
            self.near_page(&hr, || card.act.clone());
            if ui::keys_came(&ctx, keys) {
                self.page_scroll += ui::into_view(r, l.list);
                let side = (r.right() - band.right()).max(0.) - (band.left() - r.left()).max(0.);
                self.explore.slid.insert(id.to_string(), (at + side).clamp(0., most));
            }
            let on = ctx.animate_bool_with_time_and_easing(egui::Id::unique((&key, "h")), hr.hovered(), crate::cursor::secs(0.2), crate::pages::ease);
            crate::themes::look::band(&pc, &th, r, 10., on);
            let pic = Rect::from_min_size(r.min + vec2(8., 8.), vec2(pw, pw));
            match &card.pic {
                Pic::Tile(ic, ring) => {
                    shadow(&pc, pic, 6., 16., 40., 0.45);
                    let turn = turning(&ctx, &key, hr.hovered());
                    self.tile(&pc, &th, pic, ic, ring, None, false, turn, None);
                }
                Pic::Art(url) => {
                    shadow(&pc, pic, 6., 16., 40., 0.45);
                    if !self.art(&ctx, &pc, pic, &[pic_track(url)], room) {
                        pc.rect_filled(pic, 6., th.hair());
                    }
                }
                Pic::Album(url) => {
                    let got = cover(&mut self.covers, &ctx, &pic_track(url), room);
                    cover_at(&pc, &th, pic, 4., got);
                }
            }
            pc.galley(pos2(pic.left(), ui::css_top(&names[i], pic.bottom() + 6., None)), names[i].clone(), th.ink); // (the letters where the page's are)
            pc.galley(pos2(pic.left(), ui::css_top(&subs[i], pic.bottom() + 6. + ui::css_h(&names[i]).max(19.55) + 6., None)), subs[i].clone(), th.ink(0.5));
            if hr.clicked() {
                acts.push(card.act);
            }
        }
        // (arrows at its ends, the wheel, a drag: hrow.rs; the wheel's up and down it took was the page's too, this frame)
        let mut o = self.explore.slid.get(id).copied().unwrap_or(0.);
        self.page_scroll += crate::hrow::run(ui, &th, &format!("x-{id}"), clip, top + 8. + 0.5 * pw, &mut o, most, self.menu.is_none() && self.ask.is_none(), 1.);
        self.explore.slid.insert(id.to_string(), o);
    }

    // the moods and genres: a grid of buttons in YouTube Music's own colours (the page's .x-moods, 150 wide at least)
    fn x_moods(&mut self, ui: &mut egui::Ui, c: &Cx, l: &mut L, moods: &[Mood], acts: &mut Vec<crate::Act>) {
        let (ctx, th) = (c.ctx.clone(), c.th);
        let cols = (((l.inner + 8.) / 158.).floor() as usize).max(1);
        let cw = (l.inner - 8. * (cols - 1) as f32) / cols as f32;
        let mut y = l.y + 4.;
        for (ri, row) in moods.chunks(cols).enumerate() {
            let gs: Vec<_> = row.iter().map(|m| txt(&m.title, 12., Fam::Mono, th.ink).ls(0.06).up().w(500.).lh(14.4).wrap(cw - 34.).galley(&l.pl)).collect();
            let rh = gs.iter().map(|g| 34. + g.size().y.max(14.4)).fold(0., f32::max);
            for (i, (m, g)) in row.iter().zip(gs).enumerate() {
                let r = Rect::from_min_size(pos2(l.list.left() + i as f32 * (cw + 8.), y), vec2(cw, rh));
                let seen = r.intersect(l.list);
                if !r.intersect(l.list.expand2(vec2(0., rh + 8.))).is_positive() {
                    continue;
                }
                let key = format!("x-mood{}", ri * cols + i);
                let keys = ui::keys_at(&ctx);
                let hr = ui::hit(ui, &key, seen, &m.title);
                if ui::keys_came(&ctx, keys) {
                    self.page_scroll += ui::into_view(r, l.list);
                }
                let on = ctx.animate_bool_with_time_and_easing(egui::Id::unique((&key, "h")), hr.hovered(), crate::cursor::secs(0.2), crate::pages::ease);
                let (at, r) = (r, r.translate(vec2(0., -on)));
                let pl = ui::whole(&l.pl, at, r); // (lifted: whole, never cut at the list's top — ui.rs)
                let col = m.color.unwrap_or(th.a);
                if !crate::themes::look::piece(&pl, r, 10., fade(col, 0.45), on, 1.) {
                    mood_fill(&pl, r, col);
                    pl.rect_stroke(r, 10., Stroke::new(1., ui::mix(th.hair(), col, on)), StrokeKind::Inside);
                }
                pl.galley(pos2(r.left() + 19., r.top() + 17.), g, th.ink);
                if hr.clicked() {
                    acts.push(crate::Act::Explore(Act::Go(Sub::Mood { params: m.params.clone(), title: m.title.clone() })));
                }
            }
            y += rh + 8.;
        }
        l.y = y + 8. - if moods.is_empty() { 0. } else { 8. };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, title: &str, artist: &str, dur: f64) -> Track {
        Track { id: format!("yt:{id}"), yt: id.into(), title: title.into(), artist: artist.into(), album: "A".into(), dur, ..Default::default() }
    }

    #[test]
    fn the_days_weeks_and_parts_of_the_day() {
        for d in [-1, 0, 59, 365, 11_016, 20_428, 20_793] {
            let (y, m, dd) = civil(d);
            assert_eq!(days_from(y, m, dd), d);
        }
        assert_eq!(day_key(0), "1970-01-01");
        let sunday = days_from(2026, 12, 6);
        assert_eq!(day_key(sunday), "2026-12-06");
        assert_eq!(week_from(sunday, 1), "2026-11-30"); // (Weekly picks: from the last Monday)
        assert_eq!(week_from(sunday, 5), "2026-12-04"); // (New this week: from the last Friday)
        assert_eq!(week_from(days_from(2026, 11, 30), 1), "2026-11-30"); // (a Monday: today)
        assert_eq!(week_from(days_from(2024, 3, 1), 5), "2024-03-01"); // (a Friday, after a leap day)
        assert_eq!([4, 5, 11, 12, 16, 17, 21, 22, 23, 0].map(daypart), [3, 0, 0, 1, 1, 2, 2, 3, 3, 3]);
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(1_765_013_405_123), "2025-12-06T09:30:05.123Z");
        // (Apple's release dates, held against it as words: later, earlier)
        let dec1 = iso(days_from(2026, 12, 1) as u128 * DAY);
        assert_eq!(dec1, "2026-12-01T00:00:00.000Z");
        assert!("2026-12-01T08:00:00Z" > dec1.as_str() && "2026-11-30T08:00:00Z" < dec1.as_str());
    }

    #[test]
    fn a_mix_takes_each_radio_in_turn() {
        let a = song("aaaaaaaaaaa", "Alpha", "One", 200.);
        let b = song("bbbbbbbbbbb", "Beta", "Two", 200.);
        let r1 = vec![song("r1a", "Red", "Three", 180.), song("r1b", "Rose", "Four", 190.), song("r1c", "Rust (Remix)", "Five", 200.), song("r1d", "Ruby", "Six", 30.)];
        let r2 = vec![song("r2a", "Red", "Three", 181.), song("r2b", "Rain", "Seven", 240.), song("r2c", "Alpha", "One", 200.)];
        let none = HashSet::new();
        let taste = HashMap::new();
        // mine: the radios in turn (a song once, no remix, not too short), the picked songs among them every six
        let out: Vec<String> = mix_from("mine", &[a.clone(), b.clone()], vec![r1.clone(), r2.clone()], &none, &taste).into_iter().map(|t| t.title).collect();
        assert_eq!(out, ["Alpha", "Red", "Rose", "Rain", "Beta"]);
        // new: none of the picked, nor anything known
        let known: HashSet<String> = [search::song_key(&r1[1])].into();
        let out: Vec<String> = mix_from("new", &[a.clone()], vec![r1.clone(), r2.clone()], &known, &taste).into_iter().map(|t| t.title).collect();
        assert_eq!(out, ["Red", "Rain", "Alpha"]);
        // the artists liked most come first in each radio
        let taste: HashMap<String, f64> = [("four".to_string(), 3.)].into();
        let out: Vec<String> = mix_from("new", &[], vec![r1], &none, &taste).into_iter().map(|t| t.title).collect();
        assert_eq!(out, ["Rose", "Red"]);
        // forty at most
        let many: Vec<Track> = (0..60).map(|i| song(&format!("m{i:02}"), &format!("Song {i}"), &format!("Artist {i}"), 200.)).collect();
        assert_eq!(mix_from("mine", &[a], vec![many], &none, &HashMap::new()).len(), 40);
    }

    #[test]
    fn what_is_played_at_each_part_of_the_day() {
        let t = |n: &str| json!({ "trackId": n, "trackName": n, "artistName": "A" });
        let v = json!({
            "mine": { "songs": { "a|a": { "t": t("a"), "p": [0, 50, 0, 0] }, "b|a": { "t": t("b"), "p": [0, 30, 0, 0] }, "c|a": { "t": t("c"), "p": [90, 0, 0, 0] }, "x|a": { "t": { "trackName": "x" }, "p": [0, 99, 0, 0] } } },
            "others": { "phone": { "songs": { "b|a": { "t": t("b"), "p": [0, 40, 0, 0] } } } }
        });
        let at = |part| played_around(&v, part).into_iter().map(|t| t.title).collect::<Vec<_>>();
        assert_eq!(at(1), ["b", "a"]); // (b: 30 here and 40 on the phone; x: no id, not a song kept)
        assert_eq!(at(0), ["c"]);
        assert!(at(3).is_empty() && played_around(&json!({}), 1).is_empty());
    }

    #[test]
    fn the_kinds_of_music_played_most() {
        let mut list: Vec<Track> = (0..4).map(|i| Track { title: format!("Song {i}"), genre: "Pop".into(), ..Default::default() }).collect();
        list.extend((0..3).map(|i| Track { title: format!("गीत {i}"), genre: "Music".into(), ..Default::default() }));
        list.extend((0..2).map(|i| Track { title: format!("Rock {i}"), genre: "Rock".into(), ..Default::default() }));
        let k: Vec<(String, usize)> = taste_kinds(&list).into_iter().map(|x| (x.0, x.1.len())).collect();
        assert_eq!(k, [("Pop".to_string(), 4), ("Hindi".to_string(), 3)]);
    }

    #[test]
    fn new_from_the_artists_played() {
        let al = |id: u64, name: &str, day: &str| json!({ "wrapperType": "collection", "collectionId": id, "collectionName": name, "artistName": "A", "releaseDate": day });
        // (too old; a name twice — its newest kept; one album under two artists; the newest first)
        let found = vec![
            vec![json!({ "wrapperType": "artist", "artistId": 7 }), al(1, "Old", "2026-01-01T08:00:00Z"), al(3, "Glass", "2026-11-01T08:00:00Z"), al(2, "Glass", "2026-11-20T08:00:00Z"), al(4, "Tide", "2026-12-04T08:00:00Z")],
            vec![al(4, "Tide", "2026-12-04T08:00:00Z"), al(5, "Moon", "2026-10-01T08:00:00Z")],
        ];
        let got: Vec<(u64, String)> = newest(found, "2026-08-08T00:00:00.000Z").into_iter().map(|x| (x.0.id, x.1)).collect();
        assert_eq!(got.iter().map(|x| x.0).collect::<Vec<_>>(), [4, 2, 5]);
        assert_eq!(got[0].1, "2026-12-04T08:00:00Z");
    }

    #[test]
    fn the_pages_read() {
        let runs = |s: &str| json!({ "runs": [{ "text": s }] });
        let thumb = |u: &str| json!({ "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": "x" }, { "url": u }] } } });
        let two = |id: &str, t: &str, s: &str| json!({ "musicTwoRowItemRenderer": { "title": runs(t), "subtitle": runs(s), "navigationEndpoint": { "browseEndpoint": { "browseId": id } }, "thumbnailRenderer": thumb("https://lh3.googleusercontent.com/abc=w226-h226-l90-rj") } });
        let shelf = |t: &str, items: Value| json!({ "musicCarouselShelfRenderer": { "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": runs(t) } }, "contents": items } });
        let item = |v: &str, cols: &[&str], len: &str| json!({ "musicResponsiveListItemRenderer": { "playlistItemData": { "videoId": v }, "flexColumns": cols.iter().map(|c| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": runs(c) } })).collect::<Vec<_>>(), "fixedColumns": [{ "musicResponsiveListItemFixedColumnRenderer": { "text": runs(len) } }], "thumbnail": thumb("https://i.ytimg.com/vi/x/hq.jpg") } });
        let page = |shelves: Value| json!({ "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": { "content": { "sectionListRenderer": { "contents": shelves } } } }] } } });

        // Explore: an album (its kind, its artist), a single with no kind said, a mood with its colour, a trending song
        let mood = json!({ "musicNavigationButtonRenderer": { "buttonText": runs("Chill"), "solid": { "leftStripeColor": 4_283_215_696u64 }, "clickCommand": { "browseEndpoint": { "browseId": "FEmusic_moods_and_genres_category", "params": "ggMPOg1uX1JOQWZFeDByc2Jm" } } } });
        let j = page(json!([shelf("New albums & singles", json!([two("MPREb_abcd1234", "Glass", "EP • The Testers"), two("MPREb_efgh5678", "Moon", "Lumen Vale")])), shelf("Moods & genres", json!([mood])), shelf("Trending", json!([item("vid00001001", &["Crystal Clear", "The Testers • 1.2M views"], "")]))]));
        let Ok(Data::Explore { albums, moods, trending }) = explore_from(&j) else { panic!() };
        assert_eq!((albums[0].kind.as_str(), albums[0].sub.as_str(), albums[1].sub.as_str()), ("EP", "EP | The Testers", "Album | Lumen Vale"));
        assert_eq!(albums[0].art, "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj");
        assert_eq!((moods[0].title.as_str(), moods[0].color), ("Chill", Some(ui::rgb(0x4CAF50))));
        assert_eq!((trending[0].id.as_str(), trending[0].artist.as_str()), ("yt:vid00001001", "The Testers"));
        assert!(explore_from(&json!({})).is_err());

        // the charts: grouped by their shelf (an artist's card left out), the country they're for
        let j = page(json!([shelf("Top songs", json!([two("VLPLtop01", "Top 100", "Chart"), two("UCartist", "An artist", "")])), shelf("Trending", json!([two("VLPLtrend", "Trending 20", "Chart")])), { "musicSortFilterButtonRenderer": { "title": runs("India") } }]));
        let Ok(Data::Shelves { at, groups, .. }) = charts_from(&j) else { panic!() };
        assert_eq!(at, "India");
        assert_eq!(groups.iter().map(|g| (g.0.as_str(), g.1.len())).collect::<Vec<_>>(), [("Top songs", 1), ("Trending", 1)]);
        assert_eq!(groups[0].1[0].id, "PLtop01");

        // an album: its header, its songs (the album's artist where a song names none)
        let j = json!({ "header": { "musicResponsiveHeaderRenderer": { "title": runs("Glass"), "subtitle": runs("EP • 2025"), "straplineTextOne": runs("The Testers"), "thumbnail": thumb("https://lh3.googleusercontent.com/g=w60-h60-l90-rj") } }, "contents": [item("vid00001003", &["Glass Harbour", ""], "3:21"), item("vid00001004", &["Tide", "Guest"], "3:07")] });
        let s = album_from(&j).unwrap();
        assert_eq!((s.name.as_str(), s.sub.as_str()), ("Glass", "EP | The Testers | 2025"));
        assert_eq!((s.tracks[0].artist.as_str(), s.tracks[0].dur, s.tracks[0].album.as_str(), s.tracks[1].artist.as_str()), ("The Testers", 201., "Glass", "Guest"));

        // a playlist's page: its songs once each, and the token for the next
        let j = json!({ "contents": [item("vid1", &["One", "A • 1M views", "Alb"], "4:00"), item("vid1", &["One", "A", ""], "4:00"), item("vid2", &["Two", "B", ""], "1:00:00")], "x": { "continuationItemRenderer": { "continuationEndpoint": { "continuationCommand": { "token": "next1" } } } } });
        let (mut seen, mut out) = (HashSet::new(), Vec::new());
        assert_eq!(page_songs(&j, &mut seen, &mut out).as_deref(), Some("next1"));
        assert_eq!(out.iter().map(|t| (t.title.as_str(), t.artist.as_str(), t.dur)).collect::<Vec<_>>(), [("One", "A", 240.), ("Two", "B", 3600.)]);
        assert_eq!(out[0].art, "https://i.ytimg.com/vi/vid1/hqdefault.jpg");

        // a radio: the song itself left out, a music video's views not taken for its album
        let panel = |v: &str, t: &str, by: &str| json!({ "playlistPanelVideoRenderer": { "videoId": v, "title": runs(t), "longBylineText": runs(by), "lengthText": runs("3:30") } });
        let j = json!({ "contents": [panel("seed", "Seed", "A • B • 2020"), panel("v2", "Two", "Art • 12M views • 2019"), panel("v3", "Three", "Art2 • Album • 2021"), panel("v2", "Two", "Art")] });
        let r = radio_from(&j, "seed");
        assert_eq!(r.iter().map(|t| (t.title.as_str(), t.album.as_str())).collect::<Vec<_>>(), [("Two", "YouTube Music"), ("Three", "Album")]);
        assert!(views("1.2M views") && views("850 plays") && !views("Greatest Hits") && !views("views"));
        assert!(mood_ok("ggMPOg1uX1JOQWZFeDByc2Jm") && mood_ok("ggMPOg1uX1JOQWZF==") && !mood_ok("short") && !mood_ok("bad params here"));
        assert!(album_ok("MPREb_abcd1234") && !album_ok("MPREb_ab") && !album_ok("VLPL123"));
    }
}
