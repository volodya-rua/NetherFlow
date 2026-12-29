// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Your stats (Library › Your stats), as the page counts and shows them. Counted every 5 s while a song plays: the time, by
// day, by hour of the day, by song, artist and genre (each by month), and a play when a song's had 30 s. Kept on this
// device under the page's own key and shape ('netherflow.stats': { mine, others } — others: the devices synced in, by
// their id, added up, never counted twice). Its page: the period's minutes, the numbers, the top songs and artists, when
// you listen. Its card: a picture for a story (1080 × 1920), saved in Pictures.
use crate::library::{track_from, track_json};
use crate::model::Track;
use crate::pages::link;
use crate::screen::Cx;
use crate::search::{artists_of, song_key};
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{App, Menu, View};
use eframe::egui::epaint::Mesh;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Shape, Stroke, StrokeKind};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

const KEY: &str = "netherflow.stats";
/// The periods, as the page names them.
const PERIODS: [(&str, &str); 3] = [("month", "This month"), ("year", "This year"), ("all", "All time")];

/// What a press of this part's does: Act::Stats(..) in a screen's `acts`, done in stats_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Period(&'static str), // (This month, This year, All time)
    Card,                 // (Save card)
    Play(usize),          // (one of the top songs: the top ten play from it)
    Open,                 // (the tests' "stats": its page opened)
    Listen(f64),          // (the tests' own "statslisten:secs": that much of the song playing counted at once, 5 s at a time)
}

/// What its threads say back: the card saved (where), or why not.
pub enum Msg {
    Saved(Result<PathBuf, String>),
}

/// What it remembers while the app runs: App.stats.
pub struct State {
    next: f64,            // (the app's clock: when the next 5 s are counted)
    heard: (String, f64), // (the song being counted and its seconds so far: a play at 30 — the page's statPlay)
    period: &'static str,
    making: bool,
    card: String, // (the last card: where it was saved, or why it wasn't — the tests' log)
    tip: String,  // (what the clock's bar under the pointer says — the tests' log)
    month: std::cell::RefCell<(u64, String, String)>, // (the library's tile: the stats' changes and the day it was counted for, its minutes)
    kept: std::cell::RefCell<Vec<(u64, String, String, std::rc::Rc<Totals>)>>, // (stats_for's: the stats' changes, the day, the period, its totals)
}

impl Default for State {
    fn default() -> Self {
        Self { next: 5., heard: (String::new(), 0.), period: "month", making: false, card: String::new(), tip: String::new(), month: Default::default(), kept: Default::default() }
    }
}

// ---------- the counting: the page's, on its own shapes ----------

/// Days since 1970-01-01 as the page's day key ("2026-12-06"), and back (the calendar's own sums: Howard Hinnant's).
fn key(z: i64) -> String {
    let z = z + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + (m <= 2) as i64)
}
fn day_no(k: &str) -> Option<i64> {
    let n = |a: usize, b: usize| k.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let y = y - (m <= 2) as i64;
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * if m > 2 { m - 3 } else { m + 9 } + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// Today where the person is (as the page's Date has it), and the hour.
pub(crate) fn now() -> (String, usize) {
    #[cfg(windows)]
    {
        // (the date and hour on this computer's clock, in the Gregorian calendar whatever the region's own: the invariant locale's)
        use windows::core::{w, PCWSTR};
        use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, ENUM_DATE_FORMATS_FLAGS, TIME_FORMAT_FLAGS};
        let (mut d, mut h) = ([0u16; 16], [0u16; 8]);
        let (nd, nh) = unsafe { (GetDateFormatEx(w!(""), ENUM_DATE_FORMATS_FLAGS(0), None, w!("yyyy'-'MM'-'dd"), Some(&mut d), PCWSTR::null()), GetTimeFormatEx(w!(""), TIME_FORMAT_FLAGS(0), None, w!("HH"), Some(&mut h))) };
        let s = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
        let (day, hour) = (s(&d, nd), s(&h, nh).parse::<usize>());
        if let (true, Ok(hour)) = (day_no(&day).is_some(), hour) {
            return (day, hour.min(23));
        }
    }
    // (elsewhere, and should Windows not answer, the day and hour where the person is — Linux's clock: local_ms)
    let secs = (crate::local_ms() / 1000) as i64;
    (key(secs.div_euclid(86_400)), (secs.rem_euclid(86_400) / 3600) as usize)
}

// (the part of the day a song is played in: morning, afternoon, evening, night — the time-of-day mix)
fn daypart(h: usize) -> usize {
    match h {
        5..=11 => 0,
        12..=16 => 1,
        17..=21 => 2,
        _ => 3,
    }
}

fn fresh() -> Value {
    json!({ "d": {}, "h": vec![0; 24], "songs": {}, "artists": {}, "genres": {} })
}

// (o[k], an object: made one if it isn't)
fn obj<'a>(o: &'a mut Value, k: &str) -> &'a mut Value {
    if !o[k].is_object() {
        o[k] = json!({});
    }
    &mut o[k]
}

// (x += s, kept a whole number while it is one)
fn plus(x: &mut Value, s: f64) {
    let n = x.as_f64().unwrap_or(0.) + s;
    *x = if n >= 0. && n.fract() == 0. && n < 9e15 { json!(n as u64) } else { json!(n) };
}

// a song as its stats keep it: the page's few fields (and a song file's place, so it can be played and its cover read)
fn record(t: &Track) -> Value {
    let mut r = track_json(t);
    if let Some(o) = r.as_object_mut() {
        o.retain(|k, _| ["trackId", "trackName", "artistName", "collectionName", "artworkUrl100", "ytId", "trackTimeMillis", "src"].contains(&k.as_str()));
    }
    r["kind"] = json!("song");
    page_id(&mut r);
    r
}

// a song's id as the page keeps it: a catalogue song's (its digits) a number — the page finds its liked songs and its
// saved ones by it, and a word finds none there (true: it was a word)
fn page_id(t: &mut Value) -> bool {
    let Some(k) = t["trackId"].as_str().and_then(|s| s.parse::<u64>().ok().filter(|k| k.to_string() == s && *k < 1 << 53)) else { return false };
    t["trackId"] = json!(k);
    true
}

/// Five seconds of `t` heard on `day` at `hour` (the page's count, every 5 s while a song plays), into what's kept.
/// `heard`: the song being counted and its seconds so far — a play when they reach 30.
pub fn count(v: &mut Value, t: &Track, day: &str, hour: usize, heard: &mut (String, f64)) {
    if !v["mine"].is_object() {
        *v = json!({ "mine": fresh(), "others": {} });
    }
    let (m, mon) = (&mut v["mine"], &day[..7]);
    plus(&mut obj(m, "d")[day], 5.);
    if m["h"].as_array().is_none_or(|h| h.len() != 24) {
        m["h"] = json!(vec![0; 24]);
    }
    plus(&mut m["h"][hour], 5.);
    let s = obj(obj(m, "songs"), &song_key(t));
    if s["t"].is_null() {
        *s = json!({ "t": record(t), "m": {}, "n": 0 });
    }
    plus(&mut obj(s, "m")[mon], 5.);
    if heard.0 != t.id {
        *heard = (t.id.clone(), 0.);
    }
    heard.1 += 5.;
    if heard.1 == 30. {
        plus(&mut s["n"], 1.);
    }
    if s["p"].as_array().is_none_or(|p| p.len() != 4) {
        s["p"] = json!(vec![0; 4]);
    }
    plus(&mut s["p"][daypart(hour)], 5.);
    for a in artists_of(&t.artist, false).iter().map(|a| a.trim()).filter(|a| !a.is_empty()).take(3) {
        plus(&mut obj(obj(m, "artists"), a)[mon], 5.);
    }
    if !t.genre.is_empty() {
        plus(&mut obj(obj(m, "genres"), &t.genre)[mon], 5.);
    }
}

/// What's kept stays small, as the page keeps it: past 600 songs, 400 artists, 80 genres, 800 days, the least listened go.
fn trim(m: &mut Value) {
    let weight = |x: &Value| x.as_f64().unwrap_or_else(|| x.get("m").unwrap_or(x).as_object().map_or(0., |o| o.values().filter_map(Value::as_f64).sum()));
    for (k, most) in [("songs", 600), ("artists", 400), ("genres", 80), ("d", 800)] {
        let Some(o) = m.get_mut(k).and_then(Value::as_object_mut).filter(|o| o.len() > most) else { continue };
        let mut by: Vec<(f64, String)> = o.iter().map(|(k, x)| (weight(x), k.clone())).collect();
        by.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, k) in by.into_iter().take(o.len() - most) {
            o.remove(&k);
        }
    }
}

/// Everything, added up across devices, for a period ("month", "year", "all") — the page's statsFor.
pub struct Totals {
    pub secs: f64,
    /// The period's days with a minute or more.
    pub days: usize,
    /// (a song, its seconds in the period, its plays), the most listened first.
    pub songs: Vec<(Track, f64, f64)>,
    pub artists: Vec<(String, f64)>,
    pub genres: Vec<(String, f64)>,
    /// When in the day, all time.
    pub hours: [f64; 24],
    /// Days in a row with a minute or more, to today or yesterday.
    pub streak: u32,
}

pub fn totals(v: &Value, period: &str, today: &str) -> Totals {
    let all = std::iter::once(&v["mine"]).chain(v["others"].as_object().into_iter().flat_map(|o| o.values()));
    let (mon, yr) = (today.get(..7).unwrap_or(""), today.get(..4).unwrap_or(""));
    let inp = |k: &str| period == "all" || k.starts_with(if period == "year" { yr } else { mon });
    let sum = |o: &Value| o.as_object().map_or(0., |o| o.iter().filter(|(k, _)| inp(k)).filter_map(|(_, x)| x.as_f64()).sum::<f64>());
    let mut songs = BTreeMap::<&str, (&Value, f64, f64, bool)>::new();
    let (mut artists, mut genres, mut days) = (BTreeMap::<String, f64>::new(), BTreeMap::<String, f64>::new(), BTreeMap::<&str, f64>::new());
    let mut hours = [0f64; 24];
    for (i, s) in all.enumerate() {
        for (k, x) in s["songs"].as_object().into_iter().flatten() {
            // (a song another device played and this one didn't: as Sync takes another device's — sync::theirs)
            let e = songs.entry(k.as_str()).or_insert((&x["t"], 0., 0., i > 0));
            e.1 += sum(&x["m"]);
            e.2 += x["n"].as_f64().unwrap_or(0.);
        }
        for (into, kind) in [(&mut artists, "artists"), (&mut genres, "genres")] {
            for (k, x) in s[kind].as_object().into_iter().flatten() {
                *into.entry(k.clone()).or_insert(0.) += sum(x);
            }
        }
        for (k, x) in s["d"].as_object().into_iter().flatten() {
            *days.entry(k.as_str()).or_insert(0.) += x.as_f64().unwrap_or(0.);
        }
        for (i, x) in s["h"].as_array().into_iter().flatten().take(24).enumerate() {
            hours[i] += x.as_f64().unwrap_or(0.);
        }
    }
    // (the most first; ponytail: a tie in the order of their names, not the order they came in — the app's JSON objects
    // keep no order)
    let top = |m: BTreeMap<String, f64>| {
        let mut l: Vec<(String, f64)> = m.into_iter().filter(|x| x.1 > 0.).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        l
    };
    let mut songs: Vec<(Track, f64, f64)> = songs.into_values().filter(|x| x.1 > 0.).filter_map(|(t, secs, n, other)| Some((if other { crate::sync::theirs(t)? } else { track_from(t)? }, secs, n))).collect();
    songs.sort_by(|a, b| b.1.total_cmp(&a.1));
    // (today not up to a minute yet: yesterday's run still counts)
    let mut streak = 0;
    if let Some(t0) = day_no(today) {
        for back in 0.. {
            if days.get(key(t0 - back).as_str()).copied().unwrap_or(0.) >= 60. {
                streak += 1;
            } else if streak > 0 || back > 0 {
                break;
            }
        }
    }
    let secs = days.iter().filter(|(k, _)| inp(k)).fold(0., |a, x| a + x.1); // (from 0: an empty sum of Rust's is -0)
    let days = days.iter().filter(|(k, v)| inp(k) && **v >= 60.).count();
    Totals { secs, days, songs, artists: top(artists), genres: top(genres), hours, streak }
}

/// "42 minutes", "1 minute".
pub fn minutes(s: f64) -> String {
    let m = fmt_mins(s);
    format!("{m} {}", unit(&m, "minutes"))
}

/// A number's word, for just one too: "1", "play".
pub fn unit<'a>(n: &str, w: &'a str) -> &'a str {
    if n == "1" { w.strip_suffix(['s', 'S']).unwrap_or(w) } else { w }
}

/// Minutes as the page writes them: 42, 999, 1k, 1.3k.
pub fn fmt_mins(s: f64) -> String {
    let m = (s / 60.).round() as i64;
    if m < 1000 {
        return m.to_string();
    }
    // (the page's toFixed(1): the tenth nearest the number as it's stored; a true tie, upward)
    let k = if m % 1000 == 250 || m % 1000 == 750 { format!("{}.{}", m / 1000, m % 1000 / 100 + 1) } else { format!("{:.1}", m as f64 / 1000.) };
    format!("{}k", k.strip_suffix(".0").unwrap_or(&k))
}

// ---------- the card: 1080 × 1920, for a story ----------

/// The card, laid out: its words (laid out by the screen's own text engine, with its glyphs' pictures), the mood's two
/// colours, the top five songs (their covers are read on the card's own thread).
struct Card {
    a: [f32; 4],
    b: [f32; 4],
    words: Vec<(Arc<egui::Galley>, [f32; 2], f32)>, // (laid out; where its first line's baseline starts, in the card's pixels; how opaque)
    atlas: egui::ColorImage,
    ppp: f32,
    top: Vec<Track>,
}

const W: usize = 1080;
const H: usize = 1920;

// (a song's cover: a file's from its tags, a found song's from the internet at 300 — none for a pretend one)
fn cover_of(t: &Track) -> Option<image::RgbaImage> {
    let bytes = if !t.src.is_empty() {
        crate::tags::read(std::path::Path::new(&t.src)).cover?
    } else if !t.art.is_empty() && crate::net::on() {
        crate::net::bytes(&crate::search::art_url(&t.art, 300)).ok()?
    } else {
        return None;
    };
    Some(image::load_from_memory(&bytes).ok()?.to_rgba8())
}

impl Card {
    fn draw(&self, covers: &[Option<image::RgbaImage>]) -> image::RgbImage {
        let mut px = vec![[0f32; 3]; W * H];
        // (src: a colour times its coverage k; laid over what's there)
        let over = |d: &mut [f32; 3], src: [f32; 3], k: f32| {
            for i in 0..3 {
                d[i] = src[i] + d[i] * (1. - k);
            }
        };
        // the ground: dark, slanting from the top left to the foot's right
        let hex = |h: u32| [(h >> 16) as f32 / 255., (h >> 8 & 255) as f32 / 255., (h & 255) as f32 / 255.];
        let stops = [(0., hex(0x08060c)), (0.55, hex(0x150b14)), (1., hex(0x040305))];
        let (wf, hf) = (W as f32, H as f32);
        for (i, p) in px.iter_mut().enumerate() {
            let (x, y) = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
            let t = ((x * wf + y * hf) / (wf * wf + hf * hf)).clamp(0., 1.);
            let s = if t < 0.55 { 0 } else { 1 };
            let k = (t - stops[s].0) / (stops[s + 1].0 - stops[s].0);
            *p = std::array::from_fn(|c| stops[s].1[c] + (stops[s + 1].1[c] - stops[s].1[c]) * k);
        }
        // the mood's two glows, at a third of their strength: its first colour high on the left, its second low on the right
        for (cx, cy, r, col) in [(180f32, 260f32, 620f32, self.a), (940., 1500., 700., self.b)] {
            let (y0, y1) = (((cy - r) as usize).min(H), ((cy + r).ceil() as usize).min(H));
            for y in y0..y1 {
                for x in ((cx - r).max(0.) as usize)..((cx + r).ceil() as usize).min(W) {
                    let d = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / r).min(1.);
                    let k = 0.35 * (1. - d);
                    over(&mut px[y * W + x], [col[0] * k, col[1] * k, col[2] * k], k);
                }
            }
        }
        // the top songs' covers (120 square), or a faint square for one without
        for (i, c) in covers.iter().enumerate() {
            let (x0, y0) = (84, 720 + i * 150);
            let small = c.as_ref().map(|c| image::imageops::resize(c, 120, 120, image::imageops::FilterType::Triangle));
            for y in 0..120 {
                for x in 0..120 {
                    let (src, k) = match &small {
                        Some(s) => {
                            let p = s.get_pixel(x as u32, y as u32).0;
                            let k = p[3] as f32 / 255.;
                            ([p[0] as f32 / 255. * k, p[1] as f32 / 255. * k, p[2] as f32 / 255. * k], k)
                        }
                        None => ([0.1; 3], 0.1),
                    };
                    over(&mut px[(y0 + y) * W + x0 + x], src, k);
                }
            }
        }
        // the words: each glyph's picture from the text engine's own, in white (an emoji in its colours), at its opacity
        let aw = self.atlas.size[0];
        for (g, at, alpha) in &self.words {
            let base = g.rows.first().and_then(|r| r.glyphs.first().map(|gl| r.pos.y + gl.pos.y)).unwrap_or(0.);
            for row in &g.rows {
                for gl in &row.glyphs {
                    let uv = gl.uv_rect;
                    if uv.is_nothing() {
                        continue;
                    }
                    let lt = row.pos + gl.pos.to_vec2() + uv.offset;
                    let (x0, y0) = ((at[0] + lt.x * self.ppp).round() as i64, (at[1] + (lt.y - base) * self.ppp).round() as i64);
                    for ty in 0..(uv.max[1] - uv.min[1]) as i64 {
                        for tx in 0..(uv.max[0] - uv.min[0]) as i64 {
                            let (x, y) = (x0 + tx, y0 + ty);
                            if x < 0 || y < 0 || x >= W as i64 || y >= H as i64 {
                                continue;
                            }
                            let c = self.atlas.pixels[(uv.min[1] as usize + ty as usize) * aw + uv.min[0] as usize + tx as usize];
                            let k = c.a() as f32 / 255. * alpha;
                            if k > 0. {
                                over(&mut px[y as usize * W + x as usize], [c.r() as f32 / 255. * alpha, c.g() as f32 / 255. * alpha, c.b() as f32 / 255. * alpha], k);
                            }
                        }
                    }
                }
            }
        }
        let bytes = px.iter().flat_map(|p| p.map(|c| (c.clamp(0., 1.) * 255.).round() as u8)).collect();
        image::RgbImage::from_raw(W as u32, H as u32, bytes).unwrap_or_default()
    }
}

// A picture or video saved: where, said — on Android its own Pictures, where it's put now (Files.kt, gallery).
pub(crate) fn saved_to(p: &std::path::Path) -> String {
    #[cfg(target_os = "android")]
    if let Some(s) = p.to_str() {
        crate::android::to_kotlin("gallery", s);
        return "Saved to Pictures".into();
    }
    format!("Saved to {}", p.display())
}

// The Pictures folder (Windows' own: wherever the person keeps it, OneDrive's included).
#[cfg(windows)]
pub(crate) fn pictures() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}
#[cfg(not(windows))]
pub(crate) fn pictures() -> Option<PathBuf> {
    // (the desktop's own Pictures folder — XDG_PICTURES_DIR in ~/.config/user-dirs.dirs, in the person's language — else ~/Pictures)
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let cfg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let own = std::fs::read_to_string(cfg.join("user-dirs.dirs")).ok().and_then(|t| {
        let v = t.lines().find_map(|l| l.trim().strip_prefix("XDG_PICTURES_DIR="))?.trim_matches('"').to_string();
        Some(v.strip_prefix("$HOME").map_or_else(|| PathBuf::from(&v), |r| home.join(r.trim_start_matches('/'))))
    });
    Some(own.filter(|p| p != &home).unwrap_or_else(|| home.join("Pictures")))
}

impl App {
    /// Once, as the app starts: songs counted before their ids were kept as the page keeps them (record's page_id) put
    /// right, this device's and those synced in; the rest is read where it's needed (self.store).
    pub fn stats_start(&mut self) {
        let mut v = self.store.json(KEY).clone();
        let mut n = 0;
        for (k, x) in v.as_object_mut().into_iter().flatten() {
            let devs: Vec<&mut Value> = match k.as_str() {
                "mine" => vec![x],
                "others" => x.as_object_mut().into_iter().flat_map(|o| o.values_mut()).collect(),
                _ => Vec::new(),
            };
            for s in devs.into_iter().filter_map(|m| m.get_mut("songs")?.as_object_mut()).flat_map(|o| o.values_mut()) {
                n += s.get_mut("t").map_or(0, |t| usize::from(page_id(t)));
            }
        }
        if n > 0 {
            self.store.set(KEY, v);
        }
    }

    /// The period the page shows: another comes in as a page does (smooth.rs)
    pub(crate) fn stats_period(&self) -> &'static str {
        self.stats.period
    }

    /// Everything counted, added up for a period ("month", "year", "all"): what the page, the card and the library's tile
    /// show.
    // (added up again only when the stats, the day or the period change: the page asked for it three times a frame)
    pub fn stats_for(&self, period: &str) -> std::rc::Rc<Totals> {
        let (rev, day) = (self.store.rev(KEY), now().0);
        let mut k = self.stats.kept.borrow_mut();
        k.retain(|x| x.0 == rev && x.1 == day);
        if let Some(x) = k.iter().find(|x| x.2 == period) {
            return x.3.clone();
        }
        let t = std::rc::Rc::new(totals(self.store.json(KEY), period, &day));
        k.push((rev, day, period.to_string(), t.clone()));
        t
    }

    /// The library's tile: this month's minutes.
    pub fn stats_month(&self) -> String {
        // (counted again only when the stats or the day change: every frame it was a millisecond of the library's)
        let (rev, day) = (self.store.rev(KEY), now().0);
        let mut m = self.stats.month.borrow_mut();
        if m.0 != rev || m.1 != day || m.2.is_empty() {
            *m = (rev, day.clone(), fmt_mins(totals(self.store.json(KEY), "month", &day).secs));
        }
        m.2.clone()
    }

    /// Every frame: every 5 s, the song playing counted (the page's interval) — not while it loads, is paused or stuck.
    pub fn stats_tick(&mut self) {
        if self.t < self.stats.next {
            return;
        }
        // (5 s apart as a clock keeps them: a late frame doesn't put the next back; after a long stop, from now)
        self.stats.next = if self.t - self.stats.next > 5. { self.t + 5. } else { self.stats.next + 5. };
        let Some(t) = self.pl.current.clone() else { return };
        if self.playing && self.resume.is_none() && !self.status.starts_with("● loading") && !self.stuck() {
            self.stats_heard(&t);
        }
    }

    // five seconds of a song counted, and kept (the pretend songs only in the tests: they aren't remembered elsewhere either;
    // your music's stats: talk not counted — a podcast's episode, a book's chapter, a concert's song, as the page has it)
    fn stats_heard(&mut self, t: &Track) {
        if !t.ep.is_empty() || t.id.starts_with("demo:") && !self.o.offscreen {
            return;
        }
        let (day, hour) = now();
        let heard = &mut self.stats.heard;
        self.store.edit(KEY, |v| {
            count(v, t, &day, hour, heard);
            trim(&mut v["mine"]);
        });
    }

    pub fn stats_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Period(k) => self.stats.period = k,
            Act::Card => self.stats_card(ctx),
            // (a top song: the top ten play from it, as a list's row does — the page closes, the player shows it)
            Act::Play(i) => {
                let list: Vec<Track> = self.stats_for(self.stats.period).songs.iter().take(10).map(|x| x.0.clone()).collect();
                if let Some(t) = self.pl.play_list(&list, i) {
                    (self.page, self.menu, self.from) = (None, None, None);
                    self.start(t, 0.);
                }
            }
            Act::Open => self.act(ctx, crate::Act::Open(View::Stats)),
            Act::Listen(secs) => {
                if let Some(t) = self.pl.current.clone() {
                    for _ in 0..(secs / 5.) as u32 {
                        self.stats_heard(&t);
                    }
                }
            }
        }
    }

    pub fn stats_msg(&mut self, m: Msg) {
        match m {
            Msg::Saved(r) => {
                self.stats.making = false;
                match r {
                    Ok(path) => {
                        self.stats.card = path.display().to_string();
                        self.say(saved_to(&path));
                    }
                    Err(e) => {
                        self.stats.card = format!("not saved: {e}");
                        self.say(format!("Couldn't save the card: {e}"));
                    }
                }
            }
        }
    }

    /// A song starts: nothing to do — the count reads the song playing, and a new song's 30 s start when it changes.
    pub fn stats_song(&mut self, _t: &Track, _at: f64) {}

    /// It has no Settings rows.
    pub fn stats_row(&self, _label: &str) -> Option<String> {
        None
    }

    pub fn stats_set(&mut self, _ctx: &egui::Context, _label: &str, _v: &str) -> bool {
        false
    }

    /// The tests' --do names: "stats" (its page), "statsperiod:year", "statscard", "statsplay:n" (a top song), and
    /// "statslisten:secs" — the tests' own: that many seconds of the song playing counted at once.
    pub fn stats_named(&self, name: &str, arg: &str) -> Option<Act> {
        Some(match name {
            "stats" => Act::Open,
            "statsperiod" => Act::Period(PERIODS.iter().find(|p| p.0 == arg)?.0),
            "statscard" => Act::Card,
            "statsplay" => Act::Play(arg.parse().ok()?),
            "statslisten" => Act::Listen(arg.parse().ok()?),
            _ => return None,
        })
    }

    /// Its line in the tests' log: in the library and on its page, and once a card's been asked for.
    pub fn stats_log(&self) -> Vec<String> {
        if !matches!(self.page, Some(View::Library | View::Stats)) && self.stats.card.is_empty() && !self.stats.making {
            return Vec::new();
        }
        let p = self.stats.period;
        let s = self.stats_for(p);
        let card = if self.stats.making { "making" } else if self.stats.card.is_empty() { "-" } else { &self.stats.card };
        let tip = Some(format!("   stats clock {}", self.stats.tip)).filter(|_| !self.stats.tip.is_empty() && self.page == Some(View::Stats));
        tip.into_iter().chain([format!(
            "   stats {p} {} min | plays {} | days {} | streak {} | top {} | artists {} | top artist {} | genres {} | card {card}",
            fmt_mins(s.secs),
            s.songs.iter().fold(0., |a, x| a + x.2),
            s.days,
            s.streak,
            s.songs.first().map_or("-", |x| x.0.title.as_str()),
            s.artists.len(),
            s.artists.first().map_or("-", |x| x.0.as_str()),
            s.genres.len(),
        )])
        .collect()
    }

    // Save card: its words laid out here, by the screen's own text engine (every script and emoji as the screen draws
    // them); the covers read and the picture drawn and saved on a thread of its own — in Pictures, named as the page names it
    fn stats_card(&mut self, ctx: &egui::Context) {
        if self.stats.making {
            return;
        }
        let period = self.stats.period;
        let name = PERIODS.iter().find(|x| x.0 == period).map_or("This month", |x| x.1);
        let s = self.stats_for(period);
        let ppp = ctx.pixels_per_point();
        let p = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
        let mut words = Vec::new();
        // (the canvas's fillText: words in a face, its size in pixels and weight, from a baseline's left, cut to a width with "…")
        let mut put = |s: &str, fam: Fam, size: f32, weight: f32, at: [f32; 2], alpha: f32, cut: f32| {
            let g = txt(s, size / ppp, fam, Color32::WHITE).ls(0.).w(weight).max(cut / ppp).galley(&p);
            words.push((g, at, alpha));
        };
        put(&format!("NETHERFLOW | {}", name.to_uppercase()), Fam::Mono, 30., 600., [80., 140.], 0.7, f32::INFINITY);
        put(&fmt_mins(s.secs), Fam::Poster, 260., 400., [70., 420.], 1., f32::INFINITY);
        put(&format!("{} LISTENED", unit(&fmt_mins(s.secs), "MINUTES")), Fam::Mono, 40., 600., [84., 490.], 1., f32::INFINITY);
        let streak = if s.streak > 1 { format!(" | {}-DAY STREAK", s.streak) } else { String::new() };
        let genre = s.genres.first().map_or(String::new(), |g| format!(" | {}", g.0.to_uppercase()));
        put(&format!("{}{streak}{genre}", crate::ui::many(s.days, "day").to_uppercase()), Fam::Mono, 34., 600., [84., 550.], 0.75, f32::INFINITY);
        put("TOP SONGS", Fam::Mono, 30., 600., [84., 680.], 1., f32::INFINITY);
        let top: Vec<Track> = s.songs.iter().take(5).map(|x| x.0.clone()).collect();
        for (i, t) in top.iter().enumerate() {
            let y = 720. + i as f32 * 150.;
            put(&t.title, Fam::Poster, 54., 400., [236., y + 62.], 1., 780.);
            put(&t.artist.to_uppercase(), Fam::Mono, 30., 500., [238., y + 106.], 0.65, 780.);
        }
        put("TOP ARTISTS", Fam::Mono, 30., 600., [84., 1530.], 1., f32::INFINITY);
        for (i, (n, _)) in s.artists.iter().take(3).enumerate() {
            put(&format!("{}. {n}", i + 1), Fam::Poster, 64., 400., [84., 1610. + i as f32 * 84.], 1., 900.);
        }
        // (the glyphs' pictures, as they are now that every word above is laid out)
        let card = Card { a: self.pal[1], b: self.pal[2], words, atlas: ctx.fonts(|f| f.image()), ppp, top };
        // (a test run: in its own folder, never the person's Pictures)
        let dir = if self.o.offscreen || self.o.demo { Some(self.o.profile.clone().unwrap_or_else(std::env::temp_dir)) } else { pictures() };
        let file = format!("netherflow-stats-{period}");
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.stats.making = true;
        std::thread::spawn(move || {
            let covers: Vec<_> = card.top.iter().map(cover_of).collect();
            let r = (|| -> Result<PathBuf, String> {
                let dir = dir.ok_or("there's no Pictures folder")?;
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                // (a card already there is kept: the new one beside it, numbered as a browser numbers a download)
                let path = (0..).map(|n| dir.join(if n == 0 { format!("{file}.png") } else { format!("{file} ({n}).png") })).find(|p| !p.exists()).unwrap_or_default();
                card.draw(&covers).save(&path).map_err(|e| e.to_string())?;
                Ok(path)
            })();
            let _ = tx.send(crate::Msg::Stats(Msg::Saved(r)));
            ctx.request_repaint();
        });
    }

    /// Its page (View::Stats): a library page — the sleeve and its record, the minutes over the period's name, the
    /// periods and Save card; under them the numbers, the top songs (each plays when pressed), the top artists and
    /// genres, and when you listen.
    pub fn stats_page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, room: &mut u32) {
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        let period = self.stats.period;
        let s = self.stats_for(period);
        // the page's colour over the backdrop, 30 % at its top to 55 % at its foot
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        grad(&p, c.s, fade(th.bg, 0.3), fade(th.bg, 0.55), 0.);

        // ---------- the top line: back (Esc), the kind of page ----------
        let back = link(ui, &p, "stats-back", pos2(pad, 36.4), "← Back", th.ink);
        let esc = lbl("esc", th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(&p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(&p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(crate::Act::Back);
        }
        crate::ui::kind(&p, lbl("Your stats", th.ink(0.5)), w, c.h, pad, self.full_k);

        // ---------- the head, a list's: the sleeve, the minutes over the period's name, the periods and Save card ----------
        let name = PERIODS.iter().find(|x| x.0 == period).map_or("This month", |x| x.1);
        let sub = format!("{} | {}{}", minutes(s.secs), crate::ui::many(s.days, "day"), if s.streak > 1 { format!(" | a {}-day streak", s.streak) } else { String::new() });
        // (0: the period shown, a pill; 1: the other two, outlined; 2: Save card, a link)
        let mut btns: Vec<(usize, &str, Act)> = PERIODS.iter().map(|&(k, n)| (if k == period { 0 } else { 1 }, n, Act::Period(k))).collect();
        btns.push((2, "Save card", Act::Card));
        let art = (0.17 * w).clamp(104., 200.);
        let x0 = pad + art * 1.45 + (0.03 * w).clamp(16., 36.);
        let colw = (w - pad - x0).max(120.);
        let fs = (0.08 * w).clamp(40., 116.);
        let lines = ui::poster_lines(&p, &name.to_uppercase(), fs, colw);
        let name_h = lines.len().max(1) as f32 * 0.92 * fs;
        // (the buttons: side by side, 18 apart, on as many rows as they need)
        let (mut place, mut rows, mut x) = (Vec::new(), vec![0f32], 0f32);
        for (kind, words, _) in &btns {
            let tw = lbl(words, th.ink).w(if *kind == 2 { 300. } else { 500. }).css_width(&p); // (.pill and .pill.ghost: 500)
            let (bw, bh) = [(tw + 40., 38.8), (tw + 32., 36.8), (tw, 28.8)][*kind];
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
        self.stats_sleeve(&p, &th, Rect::from_min_size(pos2(pad, head_top + head_h - art), vec2(art, art)));
        p.hline(x0..=x0 + 34., ty + 8.4, Stroke::new(1., th.a));
        lbl(&sub, th.a).max(colw - 46.).paint(&p, pos2(x0 + 46., ty + 8.4), Align2::LEFT_CENTER);
        ui::poster(&p, pos2(x0, ty + 16.8 + sub_gap), &lines, fs, th.ink, 0.92);
        let by = ty + 16.8 + sub_gap + name_h + 14.;
        for (i, ((kind, words, act), (bx, row, bw, bh))) in btns.into_iter().zip(place).enumerate() {
            let top = by + rows[..row].iter().sum::<f32>() + 18. * row as f32 + (rows[row] - bh) * 0.5;
            let r = Rect::from_min_size(pos2(x0 + bx, top), vec2(bw, bh));
            let id = format!("stats-b{i}");
            // (no change under the pointer, as the page's pills: the words 20 in from a pill's left, 14 from an outline's)
            let hit = if kind == 2 {
                link(ui, &p, &id, r.left_center(), words, th.ink)
            } else {
                let hr = ui::hit(ui, &id, r, words);
                if kind == 0 {
                    lbl(words, crate::themes::look::pill(&p, &th, r)).w(500.).paint(&p, pos2(r.left() + 20., r.center().y), Align2::LEFT_CENTER);
                } else {
                    lbl(words, crate::themes::look::ghost(&p, &th, r)).w(500.).paint(&p, pos2(r.left() + 14., r.center().y), Align2::LEFT_CENTER);
                }
                hr
            };
            if hit.clicked() {
                acts.push(crate::Act::Stats(act));
            }
        }

        // ---------- the list: the numbers, the top songs, artists and genres, when you listen — scrolled by the wheel ----------
        let top = head_top + head_h + 14.;
        let list = Rect::from_min_max(pos2(pad, top), pos2(w - pad, h - 18.));
        if !crate::themes::look::frost(c, &p, list, 0., 1.) {
            p.rect_filled(list, 0., fade(th.bg, 0.35)); // (.lib .results: the page's colour, 35 %)
        }
        p.hline(list.x_range(), top + 0.5, Stroke::new(1., th.hair()));
        let pl = p.with_clip_rect(list.intersect(p.clip_rect()));
        let inner = list.width() - 10.; // (the scroll bar's room)
        if self.menu.is_none() && self.ask.is_none() && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| list.contains(at)) {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let (left, x1) = (list.left() + 12., list.left() + inner - 12.); // (each block's own 12 at its sides)
        let mut y = list.top() + 1. - self.page_scroll;
        let y0 = y;
        let head = |y: &mut f32, words: &str| {
            lbl(words, th.a).paint(&pl, pos2(left, *y + 26.4), Align2::LEFT_CENTER);
            *y += 42.8;
        };
        if s.secs <= 0. {
            self.stats.tip.clear();
            // (.empty, a p: its 1 em margins kept inside the list, 26 of padding over and under)
            let r = txt("Nothing yet. It counts as you listen.", 12., Fam::Mono, th.ink(0.55)).ls(0.02).lh(19.2).wrap(x1 - left).paint(&pl, pos2(left, y + 12. + 26.), Align2::LEFT_TOP);
            y += r.height() + 2. * (12. + 26.);
        } else {
            // the numbers: side by side while each has 120 (the page's auto-fit grid), each in the poster's face
            let plays = s.songs.iter().fold(0., |a, x| a + x.2);
            let nums = [(fmt_mins(s.secs), "minutes"), (plays.to_string(), "plays"), (s.artists.len().to_string(), "artists"), (s.streak.to_string(), "day streak")];
            let cols = (((x1 - left + 10.) / 130.).floor() as usize).clamp(1, nums.len());
            let bw = (x1 - left - 10. * (cols - 1) as f32) / cols as f32;
            let nf = (0.05 * w).clamp(30., 48.);
            let bh = 2. + 28. + nf + 17.6;
            y += 8.;
            for (i, (n, l)) in nums.iter().enumerate() {
                let r = Rect::from_min_size(pos2(left + (i % cols) as f32 * (bw + 10.), y + (i / cols) as f32 * (bh + 10.)), vec2(bw, bh));
                if !crate::themes::look::piece(&pl, r, 14., fade(th.a, 0.09), 0., 1.) {
                    pl.rect_filled(r, 14., fade(th.a, 0.09));
                    pl.rect_stroke(r, 14., Stroke::new(1., th.hair()), StrokeKind::Inside);
                }
                txt(n, nf, Fam::Poster, th.ink).paint(&pl, pos2(r.left() + 15., r.top() + 15. + nf * 0.5), Align2::LEFT_CENTER);
                lbl(unit(n, l), th.ink(0.6)).size(10.).paint(&pl, pos2(r.left() + 15., r.top() + 15. + nf + 8.8), Align2::LEFT_CENTER);
            }
            let n_rows = nums.len().div_ceil(cols);
            y += n_rows as f32 * bh + (n_rows - 1) as f32 * 10. + 18.;

            // the top ten songs, as a list's rows, each with its minutes after its album
            head(&mut y, "Top songs");
            for (i, (t, secs, _)) in s.songs.iter().take(10).enumerate() {
                let r = Rect::from_min_size(pos2(list.left(), y), vec2(inner, 77.));
                y += 77.;
                // (in sight, and the row just past either edge, unseen: Tab reaches it, brought into view — pages.rs)
                if !r.intersect(list.expand2(vec2(0., 78.))).is_positive() {
                    continue;
                }
                let keys = ui::keys_at(&ctx);
                let shown = Track { album: format!("{} | {} min", if t.album.is_empty() { "Single" } else { &t.album }, fmt_mins(*secs)), ..t.clone() };
                let (hit, more, _) = self.song_row(ui, c, &pl, list, r, &format!("st-row{i}"), i + 1, &shown, 0., false, false, room);
                if ui::keys_came(&ctx, keys) {
                    self.page_scroll += ui::into_view(r, list);
                }
                if hit {
                    acts.push(crate::Act::Stats(Act::Play(i)));
                }
                if let Some(by) = more {
                    acts.push(crate::Act::SongMenu(Menu { t: t.clone(), by, list: None, lists: false }));
                }
            }

            // the top artists and genres: bars as long as their minutes, against the first's
            for (title, bars, most) in [("Top artists", &s.artists, 8), ("Top genres", &s.genres, 6)] {
                let Some(max) = bars.first().map(|b| b.1) else { continue };
                head(&mut y, title);
                y += 4.;
                for (name, v) in bars.iter().take(most) {
                    let r = Rect::from_min_size(pos2(left, y), vec2(x1 - left, 37.6));
                    y += 41.6;
                    if !r.intersect(list).is_positive() {
                        continue;
                    }
                    let fw = r.width() * (v / max) as f32;
                    pl.rect_filled(Rect::from_min_size(r.min, vec2(fw, r.height())), 10f32.min(fw / 2.), fade(th.a, 0.22));
                    let mr = lbl(&format!("{} min", fmt_mins(*v)), th.ink(0.65)).paint(&pl, pos2(r.right() - 12., r.center().y), Align2::RIGHT_CENTER);
                    txt(name, 11., Fam::Mono, th.ink).w(600.).max(mr.left() - 12. - r.left() - 12.).paint(&pl, pos2(r.left() + 12., r.center().y), Align2::LEFT_CENTER);
                }
            }

            // when you listen: the day's 24 hours as bars, the most listened one full height; a bar under the pointer says
            // its hour and minutes (the page's title on it), beside the pointer as a browser's tip is
            head(&mut y, "When you listen");
            y += 6.;
            let hmax = s.hours.iter().copied().fold(1., f64::max);
            let bw = (x1 - left - 23. * 3.) / 24.;
            let at = ctx.input(|i| i.pointer.hover_pos()).filter(|at| list.contains(*at) && self.menu.is_none() && self.ask.is_none());
            let mut tip = None;
            for (i, v) in s.hours.iter().enumerate() {
                let bh = (90. * (v / hmax) as f32).max(2.);
                let bx = left + i as f32 * (bw + 3.);
                let bar = Rect::from_min_max(pos2(bx, y + 90. - bh), pos2(bx + bw, y + 90.));
                grad(&pl, bar, fade(ui::mix(th.a, th.ink, 0.6), 0.85), fade(th.a, 0.85), 3.);
                if let Some(at) = at.filter(|at| bar.contains(*at)) {
                    tip = Some((format!("{i:02}:00 | {} min", fmt_mins(*v)), at));
                }
            }
            y += 94.;
            for (i, hour) in ["00", "06", "12", "18", "24"].into_iter().enumerate() {
                let t = lbl(hour, th.ink(0.5)).size(9.);
                let tw = t.width(&pl);
                t.paint(&pl, pos2(left + i as f32 * (x1 - left - tw) / 4., y + 7.2), Align2::LEFT_CENTER);
            }
            y += 14.4 + 20.;
            if let Some((words, at)) = &tip {
                let t = txt(words, 11., Fam::Mono, th.ink);
                let r = Rect::from_min_size(*at + vec2(10., 18.), vec2(t.width(&p) + 14., 22.));
                let r = r.translate(vec2((w - 4. - r.right()).min(0.), 0.)); // (kept in the window)
                p.rect_filled(r, 4., th.bg);
                p.rect_stroke(r, 4., Stroke::new(1., th.hair()), StrokeKind::Inside);
                t.paint(&p, r.center(), Align2::CENTER_CENTER);
            }
            self.stats.tip = tip.map_or(String::new(), |x| x.0);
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
}

// a box filled from one colour at its top to another at its foot, its top corners rounded by `r` (the clock's bars:
// the page's gradient "to top")
fn grad(p: &egui::Painter, b: Rect, top: Color32, bottom: Color32, r: f32) {
    let r = r.min(b.height()).min(b.width() / 2.).max(0.);
    let col = |y: f32| ui::mix(top, bottom, (y - b.top()) / b.height().max(0.01));
    let mut pts = vec![b.left_bottom(), b.right_bottom()];
    for (cx, from) in [(b.right() - r, 0.), (b.left() + r, 0.5)] {
        for k in 0..=6 {
            let a = (from + k as f32 / 12.) * std::f32::consts::PI;
            pts.push(pos2(cx + r * a.cos(), b.top() + r - r * a.sin()));
        }
    }
    let mut m = Mesh::default();
    m.colored_vertex(b.center(), col(b.center().y));
    for q in &pts {
        m.colored_vertex(*q, col(q.y));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, title: &str, artist: &str, genre: &str) -> Track {
        Track { id: id.into(), title: title.into(), artist: artist.into(), genre: genre.into(), dur: 200., ..Default::default() }
    }

    #[test]
    fn a_catalogue_songs_id_is_a_number_as_the_page_keeps_it() {
        let id = |s: &str| record(&song(s, "A", "B", ""))["trackId"].clone();
        assert_eq!(["1001", "yt:dQw4w9WgXcQ", "file:C:/a.mp3", "007", "9007199254740993"].map(id), [json!(1001), json!("yt:dQw4w9WgXcQ"), json!("file:C:/a.mp3"), json!("007"), json!("9007199254740993")]);
        // (counted before: put right once — stats_start)
        let mut t = json!({ "trackId": "1001" });
        assert!(page_id(&mut t) && t["trackId"] == 1001 && !page_id(&mut t));
    }

    #[test]
    fn days_minutes_and_their_words() {
        assert_eq!((key(0), day_no("1970-01-01")), ("1970-01-01".to_string(), Some(0)));
        assert_eq!(day_no("2024-03-01").unwrap() - day_no("2024-02-28").unwrap(), 2, "a leap year's 29 February");
        for k in ["1999-12-31", "2000-02-29", "2026-12-06", "2100-03-01"] {
            assert_eq!(key(day_no(k).unwrap()), k);
        }
        assert_eq!(day_no("soon"), None);
        assert_eq!([5, 11, 12, 17, 22, 4].map(daypart), [0, 0, 1, 2, 3, 3]);
        // (as the page writes them: Math.round, then toFixed(1) past a thousand)
        let mins = [0., 89., 90., 59_940., 59_970., 75_000., 105_000., 117_000., 600_000.].map(fmt_mins);
        assert_eq!(mins, ["0", "1", "2", "999", "1k", "1.3k", "1.8k", "1.9k", "10k"]);
    }

    #[test]
    fn counting_and_the_periods() {
        let (a, b) = (song("1", "Crystal Clear (Remix)", "The Testers & Friend", "Pop"), song("2", "Night drive", "Neon", ""));
        let (mut v, mut heard) = (Value::Null, (String::new(), 0.));
        for _ in 0..7 {
            count(&mut v, &a, "2026-12-05", 21, &mut heard); // (35 s: a play at 30)
        }
        for _ in 0..12 {
            count(&mut v, &b, "2026-12-06", 9, &mut heard); // (60 s: a play)
        }
        for _ in 0..12 {
            count(&mut v, &b, "2026-11-30", 23, &mut heard); // (the same song on: no second play)
        }
        let m = &v["mine"];
        assert_eq!((m["d"]["2026-12-05"].as_u64(), m["d"]["2026-12-06"].as_u64(), m["h"][21].as_u64(), m["h"][23].as_u64()), (Some(35), Some(60), Some(35), Some(60)));
        let sa = &m["songs"][song_key(&a)];
        assert_eq!((sa["n"].as_u64(), sa["m"]["2026-12"].as_u64(), sa["t"]["kind"].as_str(), sa["p"][2].as_u64()), (Some(1), Some(35), Some("song"), Some(35)));
        assert_eq!((m["songs"][song_key(&b)]["n"].as_u64(), m["artists"]["Friend"]["2026-12"].as_u64(), m["genres"]["Pop"]["2026-12"].as_u64()), (Some(1), Some(35), Some(35)));
        // another device's, synced in: added up with this one's
        v["others"]["phone"] = json!({ "d": { "2026-12-01": 120 }, "h": [0, 0, 0, 0, 0, 0, 0, 0, 0, 120], "artists": { "The Testers": { "2026-12": 120 } }, "genres": {} });
        v["others"]["phone"]["songs"][song_key(&a)] = json!({ "t": { "trackId": 9, "trackName": "Crystal Clear" }, "m": { "2026-12": 120 }, "n": 2 });
        let s = totals(&v, "month", "2026-12-06");
        assert_eq!((s.secs, s.days, s.streak), (35. + 60. + 120., 2, 1), "this month: 5 Dec under a minute; today one");
        assert_eq!((s.songs.len(), s.songs[0].0.title.as_str(), s.songs[0].1, s.songs[0].2), (2, "Crystal Clear (Remix)", 155., 3.), "this device's song, both devices' time and plays");
        assert_eq!((s.artists[0].clone(), s.artists.len(), s.genres.len(), s.hours[9]), (("The Testers".to_string(), 155.), 3, 1, 180.));
        let y = totals(&v, "year", "2026-12-06");
        assert_eq!((y.secs, y.days, y.songs[1].1), (275., 3, 120.), "this year: 30 Nov too");
        assert_eq!(totals(&v, "all", "2027-01-02").secs, 275.);
        let next = totals(&v, "month", "2027-01-02");
        assert_eq!((next.secs, next.songs.len(), next.streak), (0., 0, 0), "a new month starts empty");
        // a streak: days in a row with a minute; today not yet — yesterday's run still counts
        let mut w = Value::Null;
        for d in ["2026-11-29", "2026-11-30", "2026-12-01", "2026-12-02"] {
            for _ in 0..12 {
                count(&mut w, &b, d, 12, &mut heard);
            }
        }
        assert_eq!([totals(&w, "all", "2026-12-02").streak, totals(&w, "all", "2026-12-03").streak, totals(&w, "all", "2026-12-04").streak], [4, 4, 0]);
        // what's kept stays small: the least listened go first
        let mut many = json!({ "songs": {} });
        for i in 0..605 {
            many["songs"][format!("s{i:03}")] = json!({ "m": { "2026-12": i } });
        }
        trim(&mut many);
        assert_eq!((many["songs"].as_object().unwrap().len(), many["songs"]["s004"].is_null(), many["songs"]["s005"].is_object()), (600, true, true));
        // what isn't the page's shape starts afresh, as the page does
        let mut bad = json!("broken");
        count(&mut bad, &a, "2026-12-06", 0, &mut heard);
        assert_eq!(bad["mine"]["d"]["2026-12-06"].as_u64(), Some(5));
    }

    // another device's songs as Your stats shows them: never with a place of that device's — its src, a song file's id
    // (a row's cover would open it) —; this device's own song file keeps its place
    #[test]
    fn another_devices_songs_bring_no_place() {
        let mut v = json!({ "mine": { "songs": {} }, "others": { "phone": { "songs": {} } } });
        v["others"]["phone"]["songs"]["a"] = json!({ "t": { "trackId": 9, "trackName": "Crystal Clear", "src": r"\\host.invalid\s\a.mp3" }, "m": { "2026-12": 120 }, "n": 2 });
        v["others"]["phone"]["songs"]["b"] = json!({ "t": { "trackId": r"file:\\host.invalid\s\b.mp3", "trackName": "A file", "src": r"\\host.invalid\s\b.mp3" }, "m": { "2026-12": 60 }, "n": 1 });
        v["mine"]["songs"]["c"] = json!({ "t": { "trackId": "file:C:/Music/c.mp3", "trackName": "Mine", "src": "C:/Music/c.mp3" }, "m": { "2026-12": 30 }, "n": 1 });
        let t = totals(&v, "all", "2026-12-06");
        let songs: Vec<(&str, &str)> = t.songs.iter().map(|s| (s.0.id.as_str(), s.0.src.as_str())).collect();
        assert_eq!(songs, [("9", ""), ("file:C:/Music/c.mp3", "C:/Music/c.mp3")]);
    }
}
