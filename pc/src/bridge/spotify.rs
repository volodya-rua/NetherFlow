// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Library › Import › Everything from Spotify (the page's spotifyMove): liked songs, every playlist, saved albums, the
// artists and podcasts followed — from the person's own copy of their Spotify data (Spotify's "Download your data",
// Account data: the my_spotify_data.zip it emails them, or the .json files in it), asked for by them on Spotify's own
// site: no login or account of Spotify's here. The file is chosen only once they've agreed to what's used of it, each
// time (the user's wish, Legal's wording: the download holds far more than music). Read on this computer, never
// uploaded: only YourLibrary.json and Playlist*.json are opened — of a .zip, only its list of names is read to find them.
// Songs come in as a long playlist's do (waiting for the matcher: by name and artist); brought over again (a newer
// download), each list gets only the songs it hasn't. Then, slowly, in the background: each saved album imported from
// its Spotify link (as one pasted in), each artist followed (found in Apple's catalogue by the very name), each podcast
// (by its name and publisher).
// ponytail: the app closed before that's done — choose the file again: nothing is added twice

use super::scan::{buttons, dialog, para};
use super::{pending, read, song_key, Act, LIKED};
use crate::model::Track;
use crate::screen::Cx;
use crate::search::{contains, same_words};
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::App;
use eframe::egui::{self, pos2, Color32, CornerRadius, Rect};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// What a press of its dialog's does (Act::Spot).
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    /// Import's Everything from Spotify (the tests' "spotmove").
    Open,
    /// Choose the file: what's used of it, asked first ("spotpick").
    Choose,
    /// Don't continue ("spotno").
    No,
    /// I agree: bring my music over ("spotagree") — then Windows' own box.
    Agree,
    Close,
    /// Spotify's page: its privacy page, where the download is asked for, in the browser.
    Site,
    /// The files chosen (the box's, or the tests' "spotfiles:a.zip|b.json"): read only if they've just agreed.
    Files(Vec<PathBuf>),
}

/// What its threads say back.
pub enum Got {
    Picked(Vec<PathBuf>),
    /// The download's library (None: none of its files among those chosen); Err: couldn't be read.
    Read(Result<Option<Lib>, ()>),
    /// A pause over: the next of what's done in the background.
    Next,
    Artist(Option<crate::search::Artist>),
    Pod(Option<Value>),
}

/// A download's music: liked songs and each playlist's (name, artist, album), saved albums (their ids), the artists and
/// podcasts (name, publisher) followed.
#[derive(Default, Debug, PartialEq)]
pub struct Lib {
    liked: Vec<[String; 3]>,
    lists: Vec<(String, Vec<[String; 3]>)>,
    albums: Vec<String>,
    artists: Vec<String>,
    shows: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Spot {
    pub(super) open: Option<f64>, // (since when)
    ask: bool,                     // (what's used of it, asked: not the steps)
    agreed: bool,                  // (agreed just now: the files chosen next are read)
    stat: String,
    scroll: f32,
    busy: Option<Busy>,
}

// what's done in the background, while it's done
struct Busy {
    albums: VecDeque<String>,
    artists: VecDeque<String>,
    shows: VecDeque<(String, String)>,
    n: [usize; 3],
    followed: usize,
    podded: usize,
    now: Vec<String>,
}

const SITE: &str = "https://www.spotify.com/account/privacy/";

// one of the download's files that's its library (the page's SPOT_FILE): YourLibrary.json, Playlist1.json, Playlist2.json…
fn spot_file(name: &str) -> bool {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase();
    base == "yourlibrary.json" || base.strip_prefix("playlist").and_then(|r| r.strip_suffix(".json")).is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))
}

/// A .zip's files that are the library: their names and words. Only its list of names is read (from its end), then those
/// files alone — the rest of the download is never even loaded (what was agreed to). No ZIP64: Spotify's is a few MB.
fn zip_files(path: &Path) -> Option<Vec<(String, String)>> {
    let mut f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let mut at = |from: u64, n: usize| -> Option<Vec<u8>> {
        let mut b = vec![0u8; n];
        f.seek(SeekFrom::Start(from)).ok()?;
        f.read_exact(&mut b).ok()?;
        Some(b)
    };
    let le = |b: &[u8], i: usize, n: usize| b[i..i + n].iter().rev().fold(0u64, |v, &x| v << 8 | x as u64);
    let tail = at(size.saturating_sub(65557), size.min(65557) as usize)?; // (its end: the most a comment can take)
    let e = (0..=tail.len().checked_sub(22)?).rev().find(|&i| le(&tail, i, 4) == 0x06054b50)?;
    let cd = at(le(&tail, e + 16, 4), le(&tail, e + 12, 4).min(16 << 20) as usize)?;
    // (each file read once — a crafted zip's 65,535 names can all be one 64 MB bomb's —, and 128 MB read and unpacked in
    // all: Spotify's whole download is a few MB)
    let (mut out, mut i, mut seen, mut left) = (Vec::new(), 0, HashSet::new(), 128u64 << 20);
    for _ in 0..le(&tail, e + 10, 2) {
        if i + 46 > cd.len() || le(&cd, i, 4) != 0x02014b50 || left == 0 {
            break;
        }
        let (method, packed, full, nl, off) = (le(&cd, i + 10, 2), le(&cd, i + 20, 4), le(&cd, i + 24, 4), le(&cd, i + 28, 2) as usize, le(&cd, i + 42, 4));
        let name = String::from_utf8_lossy(cd.get(i + 46..i + 46 + nl)?).to_string();
        if spot_file(&name) && full < 64 << 20 && packed < 64 << 20 && seen.insert(off) {
            let h = at(off, 30)?;
            let data = at(off + 30 + le(&h, 26, 2) + le(&h, 28, 2), packed as usize)?;
            let text = match method {
                0 => String::from_utf8_lossy(&data).to_string(),
                8 => {
                    let mut s = String::new();
                    flate2::read::DeflateDecoder::new(&data[..]).take(64 << 20).read_to_string(&mut s).ok()?;
                    s
                }
                _ => String::new(),
            };
            left = left.saturating_sub(packed + text.len() as u64);
            out.push((name, text));
        }
        i += 46 + nl + (le(&cd, i + 30, 2) + le(&cd, i + 32, 2)) as usize;
    }
    Some(out)
}

/// The download's library, from the files chosen (the page's spotifyRead). None: none of its files among them.
fn spot_read(files: &[PathBuf]) -> Result<Option<Lib>, ()> {
    let mut texts = Vec::new();
    for f in files {
        let name = f.to_string_lossy().to_string();
        if name.to_ascii_lowercase().ends_with(".zip") {
            texts.extend(zip_files(f).ok_or(())?);
        } else if spot_file(&name) {
            texts.push((name, std::fs::read_to_string(f).map_err(|_| ())?));
        }
    }
    if texts.is_empty() {
        return Ok(None);
    }
    let s = |v: &Value| v.as_str().map_or(String::new(), |x| x.trim().chars().take(200).collect());
    let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let song = |t: &Value, a: &Value, b: &Value| Some([s(t), s(a), s(b)]).filter(|x| !x[0].is_empty());
    let mut x = Lib::default();
    for (name, text) in texts {
        let j: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| ())?;
        if name.to_ascii_lowercase().ends_with("yourlibrary.json") {
            x.liked.extend(arr(&j["tracks"]).iter().filter_map(|t| song(&t["track"], &t["artist"], &t["album"])));
            x.albums.extend(arr(&j["albums"]).iter().filter_map(|a| s(&a["uri"]).strip_prefix("spotify:album:").filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).map(str::to_string)));
            x.artists.extend(arr(&j["artists"]).iter().map(|a| s(&a["name"])).filter(|n| !n.is_empty()));
            x.shows.extend(arr(&j["shows"]).iter().map(|p| (s(&p["name"]), s(&p["publisher"]))).filter(|p| !p.0.is_empty()));
        } else {
            for pl in arr(&j["playlists"]) {
                let items = arr(&pl["items"]).iter().filter_map(|it| song(&it["track"]["trackName"], &it["track"]["artistName"], &it["track"]["albumName"])).collect();
                x.lists.push((s(&pl["name"]), items));
            }
        }
    }
    Ok(Some(x))
}

// "3 albums", "1 album"
fn many(k: usize, w: &str) -> String {
    format!("{k} {w}{}", if k == 1 { "" } else { "s" })
}

// a song of the download's not matched yet (the page's pendingTrack: its id from its name and artist — no length known)
fn waiting(s: &[String; 3]) -> Track {
    Track { id: format!("q:{}", read::hash36(&format!("{}|{}|undefined", s[0], s[1]))), title: s[0].clone(), artist: s[1].clone(), album: s[2].clone(), ..Default::default() }
}

impl App {
    pub(super) fn spot_do(&mut self, d: Do) {
        let sp = &mut self.bridge.spot;
        match d {
            Do::Open => {
                if sp.busy.is_none() {
                    sp.stat.clear();
                }
                (sp.open, sp.ask, sp.agreed, sp.scroll) = (Some(self.t), false, false, 0.);
            }
            Do::Close => (sp.open, sp.agreed) = (None, false),
            Do::Choose => (sp.ask, sp.scroll) = (true, 0.),
            Do::No => (sp.ask, sp.scroll, sp.stat) = (false, 0., "Stopped: nothing was read.".into()),
            // (agreed: Windows' own box, on a thread of its own — never in a test run: off the screen, it would open on it)
            Do::Agree => {
                (sp.ask, sp.agreed, sp.scroll) = (false, true, 0.);
                if self.o.offscreen {
                    return self.say("Everything from Spotify: Windows' file box isn't opened in a test");
                }
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let files = crate::edges::file_box("Spotify's download", "*.zip;*.json");
                    let _ = tx.send(crate::Msg::Bridge(super::Msg::Spot(Got::Picked(files))));
                    ctx.request_repaint();
                });
            }
            Do::Site => self.open_link(SITE),
            Do::Files(files) => {
                if !std::mem::take(&mut sp.agreed) {
                    return self.note("spotify files not read: not agreed to".into());
                }
                if sp.busy.is_some() {
                    return self.spot_say("Already bringing your Spotify over");
                }
                self.spot_say("Reading it…");
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(crate::Msg::Bridge(super::Msg::Spot(Got::Read(spot_read(&files)))));
                    ctx.request_repaint();
                });
            }
        }
    }

    pub(super) fn spot_got(&mut self, g: Got) {
        match g {
            Got::Picked(files) if files.is_empty() => self.bridge.spot.agreed = false,
            Got::Picked(files) => self.spot_do(Do::Files(files)),
            Got::Read(Err(())) => self.spot_say("Couldn't read that file. Choose Spotify's my_spotify_data.zip."),
            Got::Read(Ok(None)) => self.spot_say("That isn't your Spotify library. Choose my_spotify_data.zip."),
            Got::Read(Ok(Some(x))) => self.spot_in(x),
            Got::Next => self.spot_next(),
            Got::Artist(a) => {
                if let Some(a) = a {
                    if !self.following(a.id) {
                        self.set_follow(&a, true);
                    }
                    if let Some(b) = self.bridge.spot.busy.as_mut() {
                        b.followed += 1;
                    }
                }
                self.spot_next();
            }
            Got::Pod(p) => {
                if let Some(p) = p {
                    // (followed as Podcasts' own Follow keeps it: shows.rs)
                    let mut pods = self.store.json("netherflow.pods").as_array().cloned().unwrap_or_default();
                    if !pods.iter().any(|x| x["feed"] == p["feed"]) {
                        pods.push(p);
                        self.store.set("netherflow.pods", Value::Array(pods));
                    }
                    if let Some(b) = self.bridge.spot.busy.as_mut() {
                        b.podded += 1;
                    }
                }
                self.spot_next();
            }
        }
    }

    // a line of its (the page's smSay): under its steps — and, the dialog closed, said
    fn spot_say(&mut self, m: &str) {
        self.note(format!("spotify said {m}"));
        self.bridge.spot.stat = m.into();
        if self.bridge.spot.open.is_none() {
            self.say(m);
        }
    }

    // the download's music into the library: liked songs and each playlist — a song the library has already, matched, is
    // that one (by its name and first artist); the rest wait for the matcher (a short list's every song matched now, a
    // long one's as they're seen), their covers come slowly — then the rest in the background
    fn spot_in(&mut self, x: Lib) {
        let mine: HashMap<String, Track> = self.lib.liked.iter().chain(self.lib.playlists.iter().flat_map(|p| &p.tracks)).filter(|t| !pending(t) && t.ep.is_empty()).map(|t| (song_key(&t.title, &t.artist), t.clone())).collect();
        // (into a list: the songs it hasn't — by their name and first artist —, once each; those added)
        let into = |list: &mut Vec<Track>, songs: &[[String; 3]]| -> Vec<Track> {
            let mut have: HashSet<String> = list.iter().map(|t| song_key(&t.title, &t.artist)).collect();
            let add: Vec<Track> = songs.iter().filter(|s| have.insert(song_key(&s[0], &s[1]))).map(|s| mine.get(&song_key(&s[0], &s[1])).cloned().unwrap_or_else(|| waiting(s))).collect();
            list.extend(add.iter().cloned());
            add
        };
        let liked = into(&mut self.lib.liked, &x.liked);
        // (20 or more of them with no cover: every one got, slowly, ahead — Liked songs' own record, the page's likedPrep;
        // fewer come as they're seen anyway)
        if liked.iter().filter(|t| self.prep_waits(t, &HashSet::new())).count() >= 20 {
            if let Some(r) = self.bridge.kept.entry(LIKED.to_string()).or_insert_with(|| json!({})).as_object_mut() {
                r.entry("prep").or_insert_with(|| json!({ "miss": [] }));
            }
        }
        let liked = liked.len();
        let (mut made, mut songs, mut names) = (0, 0, HashMap::new());
        for (name, items) in &x.lists {
            let name = if name.is_empty() { "Spotify playlist" } else { name.as_str() };
            let n = names.entry(name).or_insert(0);
            *n += 1;
            if items.is_empty() {
                continue;
            }
            // (two of the same name: each its own; brought over before: that one — Import's own record says which)
            let key = if *n > 1 { format!("{name} #{n}") } else { name.to_string() };
            let had = self.bridge.kept.iter().find(|(id, r)| r["spotify"] == key.as_str() && self.lib.playlist(id).is_some()).map(|x| x.0.clone());
            let id = had.unwrap_or_else(|| {
                made += 1;
                let id = self.lib.new_playlist(name, crate::epoch_ms());
                self.bridge.kept.entry(id.clone()).or_insert_with(|| json!({}))["spotify"] = json!(key);
                id
            });
            let Some(l) = self.lib.playlists.iter_mut().find(|l| l.id == id) else { continue };
            let add = into(&mut l.tracks, items);
            songs += add.len();
            let wait: Vec<String> = add.iter().filter(|t| pending(t)).map(|t| t.id.clone()).collect();
            if l.tracks.len() <= 200 {
                self.bridge.bulk.extend(wait.iter().cloned());
            }
            if let Some(r) = self.bridge.kept.get_mut(&id).and_then(Value::as_object_mut).filter(|_| wait.len() >= 20) {
                r.entry("prep").or_insert_with(|| json!({ "miss": [] })); // (and every cover, slowly)
            }
        }
        self.keep_lib();
        self.bridge_keep();
        self.bridge_match();
        self.bridge_prep();
        let now: Vec<String> = [(liked > 0).then(|| many(liked, "liked song")), (made > 0).then(|| many(made, "playlist")), (songs > 0 && made == 0).then(|| many(songs, "new song") + " in your playlists")].into_iter().flatten().collect();
        let n = [x.albums.len(), x.artists.len(), x.shows.len()];
        let later: Vec<String> = [(n[0] > 0).then(|| many(n[0], "album")), (n[1] > 0).then(|| many(n[1], "artist")), (n[2] > 0).then(|| many(n[2], "podcast"))].into_iter().flatten().collect();
        let now_s = if now.is_empty() { "nothing new".to_string() } else { now.join(", ") };
        let later_s = if later.is_empty() { String::new() } else { format!(". Still coming: {}", later.join(", ")) };
        self.spot_say(&format!("In your Library now: {now_s}{later_s}."));
        self.bridge.spot.busy = Some(Busy { albums: x.albums.into(), artists: x.artists.into(), shows: x.shows.into(), n, followed: 0, podded: 0, now });
        self.spot_next();
    }

    // the next of what's done in the background: an album imported (from its Spotify link, quietly, as one pasted in;
    // the next a second after it's in), an artist looked for in Apple's catalogue, a podcast in Apple's directory (one
    // every 3 s, as Apple likes it); all done: said
    fn spot_next(&mut self) {
        let Some(b) = self.bridge.spot.busy.as_mut() else { return };
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        let send = move |g: Got, after: u64| {
            std::thread::sleep(Duration::from_secs(after));
            let _ = tx.send(crate::Msg::Bridge(super::Msg::Spot(g)));
            ctx.request_repaint();
        };
        if let Some(a) = b.albums.pop_front() {
            let lk = format!("https://open.spotify.com/album/{a}");
            self.bridge_import_as(&lk, true, true);
            match self.bridge.runs.get_mut(&read::link_key(&read::link_in(&lk))) {
                Some(r) => r.moving = true, // (its end brings the next: bridge_msg)
                None => drop(std::thread::spawn(move || send(Got::Next, 1))),
            }
        } else if let Some(n) = b.artists.pop_front() {
            std::thread::spawn(move || {
                let found = crate::search::search_artists(&n, &Default::default()).into_iter().find(|a| same_words(&a.name, &n));
                send(Got::Artist(found), 3)
            });
        } else if let Some((name, by)) = b.shows.pop_front() {
            std::thread::spawn(move || {
                let fits = |p: &&Value| {
                    let (pn, pa) = (p["name"].as_str().unwrap_or(""), p["artist"].as_str().unwrap_or(""));
                    same_words(pn, &name) && (by.is_empty() || contains(pa, &by) || contains(&by, pa))
                };
                send(Got::Pod(crate::shows::pods_named(&name).ok().and_then(|l| l.iter().find(fits).cloned())), 3)
            });
        } else if let Some(b) = self.bridge.spot.busy.take().filter(|b| b.n.iter().any(|&k| k > 0)) {
            let mut all = b.now;
            all.extend([(b.n[0] > 0).then(|| many(b.n[0], "album")), (b.n[1] > 0).then(|| format!("following {} of {}", b.followed, many(b.n[1], "artist"))), (b.n[2] > 0).then(|| format!("{} of {}", b.podded, many(b.n[2], "podcast")))].into_iter().flatten());
            self.spot_say(&format!("Your Spotify is here: {}.", all.join(", ")));
        }
    }

    /// One of its albums in (bridge_msg, as that import ends): the next a second on.
    pub(super) fn spot_album_in(&mut self) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(1));
            let _ = tx.send(crate::Msg::Bridge(super::Msg::Spot(Got::Next)));
            ctx.request_repaint();
        });
    }

    /// Its line in the tests' log, once it's been opened.
    pub(super) fn spot_log(&self) -> Option<String> {
        let s = &self.bridge.spot;
        (s.open.is_some() || s.busy.is_some() || !s.stat.is_empty()).then(|| format!("   spotify open {} | ask {} | busy {} | stat {}", s.open.is_some(), s.ask, s.busy.is_some(), s.stat))
    }

    /// Its dialog over Import, while it's open (drawn last on its page): the three steps — or, Choose the file pressed,
    /// what's used of the download, asked first.
    pub(super) fn spot_ui(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, esc: bool) {
        let Some(since) = self.bridge.spot.open else { return };
        if esc {
            return acts.push(crate::Act::Bridge(Act::Spot(Do::Close)));
        }
        self.about_face(&c.ctx);
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        let iw = (w - 32.).min(560.) - 58.;
        // (a short window: smaller, as the page's under 700 px)
        let (fz, lh, fs, m1, m2) = if h <= 700. { (13., 13. * 1.55, 30., 6., 10.) } else { (14., 23.8, (0.05 * w).clamp(32., 46.), 10., 14.) };
        let (ask, stat) = (self.bridge.spot.ask, self.bridge.spot.stat.clone());
        let (p76, ink) = (th.ink(0.76), th.ink);
        // (its blocks: a paragraph, or a list's item with its number or bullet; each with the room after it)
        let mut blocks: Vec<(&str, Color32, &str, f32)> = if ask {
            vec![
                ("", p76, "Spotify's file holds far more than music: history, payments, messages.", 12.),
                ("", p76, "NetherFlow opens only two files in it:", 12.),
                ("•", ink, "*YourLibrary.json*: liked songs, albums, artists, podcasts", 0.),
                ("•", ink, "*Playlist1.json* (and more like it): your playlists", 12.),
                ("", p76, "Nothing else is opened or kept, and the file is never uploaded. Each song is then looked up online.", 12.),
            ]
        } else {
            vec![
                ("", p76, "Your liked songs, playlists, albums, artists and podcasts:", 12.),
                ("1.", ink, "On Spotify's site: *Privacy* › *Download your data* › *Account data*.", 0.),
                ("2.", ink, "Spotify emails a link in a few days: get *my_spotify_data.zip*.", 0.),
                ("3.", ink, "Choose that file here.", 12.),
                ("", fade(p76, 0.6), "Read on this device, never uploaded, and only your music. Each song is looked up online.", 12.),
            ]
        };
        if !ask && !stat.is_empty() {
            blocks.push(("", th.a, &stat, 12.));
        }
        let laid: Vec<(Option<Arc<egui::Galley>>, Arc<egui::Galley>, f32)> = blocks.iter().map(|&(mark, col, words, gap)| ((!mark.is_empty()).then(|| para(&ctx, mark, fz, lh, col, 60.)), para(&ctx, words, fz, lh, col, if mark.is_empty() { iw } else { iw - 22. }), gap)).collect();
        let kick = lbl("Everything from Spotify", th.a).lh(16.8).wrap(iw).galley(&c.p);
        let head = txt(if ask { "Only your music" } else { "Bring your Spotify here" }, fs, Fam::SerifI, ink).lh(fs).wrap(iw).galley(&c.p);
        // (its buttons 18 under the last words — the gaps meet, as the page's margins — in a band 14 taller)
        let body: f32 = laid.iter().map(|(_, g, gap)| g.size().y + gap).sum();
        let content = kick.size().y + m1 + head.size().y + m2 + body - 12. + 32. + 38.8;
        let mut scroll = self.bridge.spot.scroll;
        let ui = &mut self.kbd_modal(ui, "spot"); // (the page's modal dialog: the keys go in with it, its heading first)
        let (p, r, mut y) = dialog(ui, c, "spot", ((self.t - since) / 0.4) as f32, content, &mut scroll);
        self.bridge.spot.scroll = scroll;
        let x = r.left() + 29.;
        let (kh, hh) = (kick.size().y, head.size().y);
        p.galley(pos2(x, y), kick, th.a);
        y += kh + m1;
        ui::heading(ui, "spot-head", Rect::from_min_size(pos2(x, y), head.size()), head.text());
        p.galley(pos2(x, y), head, ink);
        y += hh + m2;
        for (mark, g, gap) in laid {
            let indent = mark.map_or(0., |m| {
                p.galley(pos2(x + 18. - m.size().x, y), m, ink); // (its number or bullet outside, as a browser's)
                22.
            });
            let gh = g.size().y;
            p.galley(pos2(x + indent, y), g, ink);
            y += gh + gap;
        }
        // its buttons stay at its foot, over what scrolls under them (the page's sticky .acts: its band's top fading in)
        let foot = (r.bottom() - 29. - 38.8).min(y - 12. + 32.);
        let band = Rect::from_min_max(pos2(r.left() + 1., foot - 14.), pos2(r.right() - 1., foot - 14. + 22.6));
        let mut m = egui::epaint::Mesh::default();
        for (at, col) in [(band.left_top(), Color32::TRANSPARENT), (band.right_top(), Color32::TRANSPARENT), (band.right_bottom(), th.bg), (band.left_bottom(), th.bg)] {
            m.colored_vertex(at, col);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(m);
        p.rect_filled(Rect::from_min_max(band.left_bottom(), pos2(r.right() - 1., r.bottom() - 1.)), CornerRadius { sw: 21, se: 21, ..CornerRadius::ZERO }, th.bg);
        let words: &[&str] = if ask { &["Don't continue", "I agree: bring my music over"] } else { &["Close", "Spotify's page", "Choose the file"] };
        let d = match (ask, buttons(ui, c, &p, r, foot, "spot", words)) {
            (_, None) => None,
            (true, Some(0)) => Some(Do::No),
            (true, Some(_)) => Some(Do::Agree),
            (false, Some(0)) => Some(Do::Close),
            (false, Some(1)) => Some(Do::Site),
            (false, Some(_)) => Some(Do::Choose),
        };
        acts.extend(d.map(|d| crate::Act::Bridge(Act::Spot(d))));
        if self.t - since < 0.45 {
            ctx.request_repaint(); // (fading in)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a download as Spotify makes it: its library's two files in a .zip among others never opened (made here)
    #[test]
    fn only_the_downloads_music_is_read() {
        assert!(spot_file("Spotify Account Data/YourLibrary.json") && spot_file("Playlist1.json") && spot_file("x/playlist12.JSON") && spot_file("Playlist.json"));
        assert!(!spot_file("Spotify Account Data/StreamingHistory_music_0.json") && !spot_file("Playlists.json") && !spot_file("Userdata.json") && !spot_file("Playlist1.json.txt"));
        let dir = std::env::temp_dir().join(format!("netherflow-spot-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let lib = r#"{"tracks":[{"artist":"The Testers","album":"Crystal Clear","track":"Crystal Clear","uri":"spotify:track:a"},{"artist":"","album":"","track":"  ","uri":"x"}],
            "albums":[{"artist":"The Testers","album":"Crystal Clear","uri":"spotify:album:roadalbum0000000000000"},{"uri":"spotify:album:../x"}],
            "artists":[{"name":"The Testers"}],"shows":[{"name":"Small Hours","publisher":"Night Radio"}]}"#;
        let lists = "\u{feff}{\"playlists\":[{\"name\":\"Road trip\",\"items\":[{\"track\":{\"trackName\":\"Night Drive\",\"artistName\":\"Neon\",\"albumName\":\"N\"}},{\"track\":null,\"episode\":{}}]}]}";
        // (a zip written by hand: one file stored, one deflated, one that's never read — its method one no zip has)
        let deflated = {
            let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            std::io::Write::write_all(&mut z, lists.as_bytes()).unwrap();
            z.finish().unwrap()
        };
        let files: [(&str, &[u8], u16, usize); 3] = [
            ("Spotify Account Data/YourLibrary.json", lib.as_bytes(), 0, lib.len()),
            ("Spotify Account Data/Playlist1.json", &deflated, 8, lists.len()),
            ("Spotify Account Data/SearchQueries.json", b"not read", 99, 8),
        ];
        let (mut zip, mut cd) = (Vec::new(), Vec::new());
        for (name, data, method, full) in files {
            let off = zip.len() as u32;
            let head = |central: bool| {
                let mut h = (if central { 0x02014b50u32 } else { 0x04034b50 }).to_le_bytes().to_vec();
                if central {
                    h.extend(20u16.to_le_bytes());
                }
                h.extend([20, 0, 0, 0]);
                h.extend(method.to_le_bytes());
                h.extend([0; 8]); // (time, date, crc)
                h.extend((data.len() as u32).to_le_bytes());
                h.extend((full as u32).to_le_bytes());
                h.extend((name.len() as u16).to_le_bytes());
                h.extend([0, 0]);
                if central {
                    h.extend([0; 10]); // (comment length, disk, its two attributes)
                    h.extend(off.to_le_bytes());
                }
                h.extend(name.as_bytes());
                h
            };
            zip.extend(head(false));
            zip.extend(data);
            cd.extend(head(true));
        }
        let at = zip.len() as u32;
        zip.extend(&cd);
        zip.extend(0x06054b50u32.to_le_bytes());
        zip.extend([0, 0, 0, 0, 3, 0, 3, 0]);
        zip.extend((cd.len() as u32).to_le_bytes());
        zip.extend(at.to_le_bytes());
        zip.extend([0, 0]);
        let z = dir.join("my_spotify_data.zip");
        std::fs::write(&z, &zip).unwrap();
        let x = spot_read(&[z]).unwrap().unwrap();
        let s3 = |a: &str, b: &str, c: &str| [a.to_string(), b.to_string(), c.to_string()];
        assert_eq!(x.liked, vec![s3("Crystal Clear", "The Testers", "Crystal Clear")], "a song with no name left out");
        assert_eq!(x.lists, vec![("Road trip".to_string(), vec![s3("Night Drive", "Neon", "N")])], "an episode in a playlist left out");
        assert_eq!((x.albums, x.artists, x.shows), (vec!["roadalbum0000000000000".to_string()], vec!["The Testers".to_string()], vec![("Small Hours".to_string(), "Night Radio".to_string())]));
        // (the .json files themselves; anything else: not the library; not JSON, or not a zip: couldn't be read)
        let (a, b) = (dir.join("YourLibrary.json"), dir.join("notes.txt"));
        std::fs::write(&a, lib).unwrap();
        std::fs::write(&b, "hello").unwrap();
        assert_eq!(spot_read(&[a.clone()]).unwrap().map(|x| x.liked.len()), Some(1));
        assert_eq!(spot_read(&[b]), Ok(None));
        std::fs::write(&a, "{ not json").unwrap();
        assert_eq!(spot_read(&[a]), Err(()));
        let notzip = dir.join("x.zip");
        std::fs::write(&notzip, "PK not a zip at all").unwrap();
        assert_eq!(spot_read(&[notzip]), Err(()));
        assert_eq!(spot_read(&[dir.join("gone.zip")]), Err(()), "a zip that isn't there");
        let _ = std::fs::remove_dir_all(&dir);
        // (a waiting song's id: the page's own, its length unknown)
        assert_eq!(waiting(&s3("Crystal Clear", "The Testers", "")).id, format!("q:{}", read::hash36("Crystal Clear|The Testers|undefined")));
        assert_eq!((many(1, "album"), many(3, "liked song")), ("1 album".to_string(), "3 liked songs".to_string()));
    }

    // A zip bomb: three files of 64 MB of spaces (64 KB packed each), and 65,532 more names all the first's — each read
    // once, and only as far as 128 MB: the first two (all 65,535 were read: 4 TB asked of the computer)
    #[test]
    fn a_zip_bomb_is_read_once_and_only_so_far() {
        let full = (64u32 << 20) - 1;
        let bomb = {
            let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
            std::io::Write::write_all(&mut z, &vec![b' '; full as usize]).unwrap();
            z.finish().unwrap()
        };
        let (mut zip, mut cd, mut at) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..65535usize {
            let f = if k < 3 { k } else { 0 };
            let name = format!("Playlist{f}.json");
            let mid = [&(bomb.len() as u32).to_le_bytes()[..], &full.to_le_bytes(), &(name.len() as u16).to_le_bytes(), &[0, 0]].concat(); // (packed, full, the name's length, no extra)
            if k < 3 {
                at.push(zip.len() as u32);
                zip.extend([&0x04034b50u32.to_le_bytes()[..], &[20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0], &mid, name.as_bytes(), &bomb].concat());
            }
            cd.extend([&0x02014b50u32.to_le_bytes()[..], &[20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0], &mid, &[0; 10], &at[f].to_le_bytes(), name.as_bytes()].concat());
        }
        let cd_at = zip.len() as u32;
        zip.extend([&cd[..], &0x06054b50u32.to_le_bytes(), &[0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff], &(cd.len() as u32).to_le_bytes(), &cd_at.to_le_bytes(), &[0, 0]].concat());
        let z = std::env::temp_dir().join(format!("netherflow-bomb-{}.zip", std::process::id()));
        std::fs::write(&z, &zip).unwrap();
        let t = std::time::Instant::now();
        let got = zip_files(&z);
        let _ = std::fs::remove_file(&z);
        let got: Vec<(String, usize)> = got.expect("read").into_iter().map(|(n, s)| (n, s.len())).collect();
        assert_eq!(got, [("Playlist0.json".to_string(), full as usize), ("Playlist1.json".to_string(), full as usize)]);
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    }
}
