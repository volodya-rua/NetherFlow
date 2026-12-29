// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// An artist's page and an album's (the page's #artistPage, its openArtist and openAlbum, to its own measurements): a
// line to go back by, the head — the picture, the line over the name, the name, Play all and what's beside it — and
// the songs; an artist's ten best known (then all of them) and their albums and singles, each opening its own page.
// Albums saved to the library, and the artists and albums songs were lately played from, are kept as the page keeps
// them. And Search's extras: what YouTube Music suggests under the box as it's typed, Up and Down through what can be
// pressed, and a playlist's Add songs (Search opened with a + on each song). This file is that part's own — its
// presses, what its threads say back, what it remembers, and the places the rest of the app calls (main.rs, screen.rs,
// pages.rs, settings.rs, find.rs).
use crate::model::Track;
use crate::pages::{link, shadow};
use crate::screen::{cover, cover_at, Cx};
use crate::search::{self, Album, Artist};
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{icons, App, Menu, View};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke, StrokeKind};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

// (the box's latest words, for a suggestion still waiting its turn on another thread: net.rs's guard)
static SUGGEST: AtomicU64 = AtomicU64::new(0);

/// A catalogue name that ends " - Single" or " - EP": what it is, and the name without it.
pub(crate) fn single_kind(name: &str) -> Option<(&'static str, &str)> {
    let l = name.to_ascii_lowercase();
    [(" - single", "Single"), (" - ep", "EP")].into_iter().find(|(e, _)| l.ends_with(e)).map(|(e, k)| (k, name[..name.len() - e.len()].trim_end()))
}

/// What a press of this part's does: Act::Artist(..) in a screen's `acts`, done in artist_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// An artist's page opened: who (a name is enough), and a picture of theirs when one's known.
    Artist(Artist, String),
    /// An album's page opened.
    Album(Album),
    /// "Show all N songs", on an artist's page.
    All,
    /// The album on show saved to the library, or taken out of it again.
    Save,
    /// A playlist's "Add songs": Search opened to add songs to it.
    AddSongs(String),
    /// A song's + while adding: put in that playlist, or (it's in) taken out again.
    Plus(Track),
    /// One of the suggestions under Search's box pressed: searched for.
    Sugg(String),
    /// A found song's "Open on YouTube": its page there, in the default browser.
    Source(Track),
    /// An artist's page's Radio: their best-known song's radio.
    Radio,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Artist(..))` (then `ctx.request_repaint()`), taken in artist_msg.
pub enum Msg {
    /// A page's songs and albums, fetched: whose (the page's key), the artist when they were found by their name, and
    /// — it didn't come — why.
    Got { key: String, artist: Option<Artist>, songs: Vec<Track>, albums: Vec<Album>, fail: Option<String> },
    /// What YouTube Music suggests for what was typed: which ask it answers, and for what.
    Sugg(u64, String, search::Suggested),
    /// A song's page on YouTube, once its upload was looked for: opened.
    Source(String),
}

// (the page's own drawing for Open on YouTube, as the menu's icons are drawn: stroke 1.7)
static OUT: icons::Icon = icons::Icon {
    w: 24.,
    h: 24.,
    sw: 1.7,
    round: true,
    parts: &[icons::P::S("M13.5 4.5H19.5V10.5M19.5 4.5L11 13"), icons::P::S("M17.5 14v4.5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1H10")],
};

/// What a page shows, asked of the catalogue: an artist's songs and albums together, an album's songs — asked before,
/// it's kept (search.rs: itunes) —; the artist when they were found by their name, and why it didn't come.
pub(crate) fn asked(mut a: Artist, album: Option<&Album>) -> (Option<Artist>, Vec<Track>, Vec<Album>, Option<String>) {
    let lost = format!("Couldn't load this {}: try again in a moment", if album.is_some() { "album" } else { "artist" });
    if let Some(al) = album {
        return search::album_songs(al).map_or_else(|_| (None, Vec::new(), Vec::new(), Some(lost)), |s| (None, s, Vec::new(), None));
    }
    let mut found = None;
    if a.id == 0 {
        // (known by a song only: the catalogue's artist that song has)
        let failed = std::sync::atomic::AtomicBool::new(false);
        match search::artist_of_song(&a.hint, &a.name, &failed).filter(|_| !a.name.trim().is_empty()) {
            Some(x) => (a, found) = (x.clone(), Some(x)),
            None => return (None, Vec::new(), Vec::new(), Some(if failed.into_inner() { lost } else { "This artist isn't in the catalog".into() })),
        }
    }
    let (s, al) = std::thread::scope(|sc| {
        let h = sc.spawn(|| search::artist_songs(&a));
        let al = search::artist_albums(&a);
        (h.join().unwrap_or_else(|_| Err(String::new())), al)
    });
    // (one of the two didn't come: the other is shown; neither: said)
    let fail = (s.is_err() && al.is_err()).then_some(lost);
    // (the catalogue's own name for them — a song's "A & B" is the page of A — from the lookup just kept)
    let found = found.or_else(|| search::artist_lookup(a.id).ok().map(|x| x.0));
    (found, s.unwrap_or_default(), al.unwrap_or_default(), fail)
}

/// A page opened this run: whose it is, and what was fetched for it.
#[derive(Default)]
pub(crate) struct Page {
    /// The artist; an album's page: the album's.
    pub(crate) artist: Artist,
    /// Some: it's an album's page.
    pub(crate) album: Option<Album>,
    /// A picture known before anything's fetched (one of an artist's covers; the album's own).
    pub(crate) art: String,
    pub(crate) songs: Vec<Track>,
    pub(crate) albums: Vec<Album>,
    /// The line beside its buttons.
    pub(crate) stat: String,
    /// 0: not asked for yet, 1: being fetched, 2: here, 3: it didn't come (asked for again when it's opened again).
    pub(crate) load: u8,
    /// An artist's: all their songs shown, not the first ten.
    pub(crate) all: bool,
    /// Where Back goes (none: the page closes), and how far that page was scrolled.
    pub(crate) came: Option<View>,
    pub(crate) back_at: f32,
}

/// What it remembers while the app runs: App.artist.
#[derive(Default)]
pub struct State {
    /// The pages opened this run, by "artist:<id>" or "album:<id>": there at once when opened again.
    pages: HashMap<String, Page>,
    /// When the page last opened by a press of this part's began to show (another time: it was opened by its name alone).
    wipe: f64,
    /// Search's suggestions: those shown, when they came (they fade in), how far their row was moved along; the newest
    /// ask (an older one's answer is dropped), one due (typed: asked 120 ms after the last letter), the answers kept;
    /// what the box held when it was last typed in (changed another way — a recent search pressed — they go).
    pub(crate) sugg: Vec<String>,
    sugg_at: f64,
    sugg_x: f32,
    sugg_gen: u64,
    sugg_due: bool,
    /// The ask still without an answer (0: none).
    sugg_out: u64,
    pub(crate) sugg_kept: HashMap<String, search::Suggested>,
    typed: String,
    /// Search's pressable things this frame, in order (their names, boxes, and whether they're in its list): what Up and
    /// Down go through; and its box's name.
    stops: Vec<(egui::Id, Rect, bool)>,
    field: Option<egui::Id>,
    /// The stop Up or Down last went to: it keeps the keys with Settings › Keyboard focus Off too (kbd.rs).
    pub(crate) keyed: Option<egui::Id>,
    /// Add songs: the playlist songs are being added to, and the frame Search (or a page opened from it) last showed.
    adding: Option<String>,
    adding_n: u64,
    adding_t: f64, // (the phone's pages: when they last held it)
}

// a page's name among the others
fn key(v: &View) -> Option<String> {
    match v {
        View::Artist(id) => Some(format!("artist:{id}")),
        View::Album(id) => Some(format!("album:{id}")),
        _ => None,
    }
}

// (an artist known by name only — a song from somewhere else than the catalogue: looked for by it)
fn artist_view(a: &Artist) -> View {
    View::Artist(if a.id > 0 { a.id.to_string() } else { format!("n:{}", search::flat(&a.name)) })
}

/// A kept list's own name among the others (the page's keptKey): its kind, then what tells it apart — a playlist's
/// id, a list's at YouTube, an album's number, an artist's — or its title.
pub fn kept_key(r: &Value) -> String {
    let one = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let id = one(&r["id"]).or_else(|| one(&r["key"])).or_else(|| one(&r["a"]["collectionId"])).or_else(|| one(&r["a"]["artistId"])).or_else(|| one(&r["title"]));
    format!("{}:{}", r["k"].as_str().unwrap_or(""), id.unwrap_or_default())
}

// An album kept (saved, or played from): its picture, its name, its artist (one of the music catalog's: what it is), the press
// that opens it.
fn album_card(r: &Value) -> (Track, String, String, crate::Act) {
    let title = r["title"].as_str().unwrap_or("").to_string();
    match r["k"].as_str() {
        Some("album") => {
            let a = search::album(&r["a"]);
            (Track { id: format!("album:{}", a.id), art: a.art.clone(), ..Default::default() }, title, a.artist.clone(), crate::Act::Artist(Act::Album(a)))
        }
        // (one from the music catalog's own album page: shown as the page shows them, opened again as Explore's)
        _ => (Track { id: format!("kept:{}", kept_key(r)), art: r["art"].as_str().unwrap_or("").into(), ..Default::default() }, title, r["label"].as_str().unwrap_or("Album").into(), crate::explore::kept_list(r).map_or(crate::Act::MenuOff, crate::Act::Explore)),
    }
}

// Home's "Albums"' records: the albums among the lists played from (newest first), then those saved; each once, ten at most.
fn home_albums<'a>(played: &'a [Value], saved: &'a [Value]) -> Vec<&'a Value> {
    let album = |r: &&Value| r["k"] == "album" || (r["k"] == "yt" && r["key"].as_str().is_some_and(|k| k.starts_with("album:")));
    let mut once = std::collections::HashSet::new();
    played.iter().filter(album).chain(saved).filter(|r| once.insert(kept_key(r))).take(10).collect()
}

// An album as the page keeps one (the catalogue's own names for what its page opens from): read back by search::album.
fn album_json(a: &Album) -> Value {
    json!({ "collectionId": a.id, "collectionName": a.name, "artistName": a.artist, "artistId": a.artist_id, "artworkUrl100": a.art, "releaseDate": a.year, "trackCount": a.count })
}

// A kept record put first among the others, once: the lists songs were lately played from (the page's rememberList).
fn put_first(list: &mut Vec<Value>, r: Value, most: usize) {
    let k = kept_key(&r);
    list.retain(|x| kept_key(x) != k);
    list.insert(0, r);
    list.truncate(most);
}

// Saved, or — it was — taken out again; true: it's saved now, the newest first (the page's saveAlbum).
fn toggle(list: &mut Vec<Value>, r: Value) -> bool {
    let k = kept_key(&r);
    let was = list.iter().any(|x| kept_key(x) == k);
    list.retain(|x| kept_key(x) != k);
    if !was {
        list.insert(0, r);
    }
    !was
}

// Up and Down through what can be pressed (n of them, in order; the box before the first): from `at` (None: the box
// has the keys) to — Some(None) the box, Some(Some(i)) the ith; None: nowhere to go
fn step(at: Option<usize>, n: usize, down: bool) -> Option<Option<usize>> {
    match at {
        _ if n == 0 => None,
        None if down => Some(Some(0)),
        None => None,
        Some(i) if down => Some(Some((i + 1).min(n - 1))),
        Some(0) => Some(None),
        Some(i) => Some(Some(i - 1)),
    }
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn artist_start(&mut self) {}

    pub fn artist_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Artist(a, art) => self.open_page(ctx, artist_view(&a), Page { artist: a, art, ..Default::default() }),
            Act::Album(al) => self.open_page(ctx, View::Album(al.id.to_string()), Page { artist: Artist { id: al.artist_id, name: al.artist.clone(), ..Default::default() }, art: al.art.clone(), album: Some(al), ..Default::default() }),
            Act::All => {
                if let Some(p) = self.page.as_ref().and_then(key).and_then(|k| self.artist.pages.get_mut(&k)) {
                    p.all = true;
                }
            }
            Act::Save => {
                let Some(al) = self.page.as_ref().and_then(key).and_then(|k| self.artist.pages.get(&k)).and_then(|p| p.album.clone()) else { return };
                self.save_album(json!({ "k": "album", "a": album_json(&al), "title": al.name }));
            }
            Act::AddSongs(id) => {
                (self.artist.adding, self.artist.adding_n, self.artist.adding_t) = (Some(id), self.n, self.t);
                self.act(ctx, crate::Act::Open(View::Search));
                self.page_at = self.t; // (it opens as it does from home: the playlist's page closed under it)
            }
            Act::Plus(t) => {
                let Some(id) = self.adding().cloned() else { return };
                let has = self.lib.playlist(&id).is_some_and(|p| p.tracks.iter().any(|x| x.id == t.id));
                self.act(ctx, if has { crate::Act::RemoveFrom(id, t.id) } else { crate::Act::AddTo(id, t) });
            }
            Act::Sugg(s) => {
                self.sugg_off();
                if let Some(id) = self.artist.field {
                    ctx.memory_mut(|m| m.request_focus(id)); // (the box has the keys again, its caret at the end: find_frame)
                }
                self.act(ctx, crate::Act::Find(s));
            }
            Act::Source(t) => self.source(t),
            // (the page's artist Radio: startRadio(songs[0], their name) — radio.rs's own start, said as theirs)
            Act::Radio => {
                let Some(pg) = self.page.as_ref().and_then(key).and_then(|k| self.artist.pages.get(&k)) else { return };
                let (Some(t), name) = (pg.songs.first().cloned(), pg.artist.name.clone()) else { return };
                self.radio_act(ctx, crate::radio::Act::Start(t));
                self.say(format!("Radio: {name}, and songs like it"));
            }
        }
    }

    // A song's page on YouTube (the page's openSource): its upload — the one it was found as, its saved copy's, the one
    // playing — else the first looked for (on a thread), else a search for it there; the song playing, from where it is.
    fn source(&mut self, t: Track) {
        self.menu = None;
        let (now, cur) = (self.clock().0, self.pl.current.as_ref().is_some_and(|c| c.id == t.id));
        let at = if cur && now > 5. { format!("&t={}s", now.floor()) } else { String::new() };
        let saved = self.store.json("netherflow.saved").as_array().into_iter().flatten().find(|r| crate::library::track_from(&r["track"]).is_some_and(|x| x.id == t.id)).and_then(|r| r["ytId"].as_str()).unwrap_or("").to_string();
        let playing = self.fs.as_ref().filter(|_| cur).map_or(String::new(), |f| f.vid.clone());
        let search = format!("https://www.youtube.com/results?search_query={}", crate::net::enc(&format!("{} {}", t.artist, t.title)));
        match [t.yt.clone(), saved, playing].into_iter().find(|v| !v.is_empty()) {
            Some(id) => self.open_link(&format!("https://www.youtube.com/watch?v={id}{at}")),
            None if !crate::net::on() => self.open_link(&search),
            None => {
                let (tx, ctx, known) = (self.tx.clone(), self.ctx.clone(), self.uploads.get(&t.id).cloned().unwrap_or_default());
                std::thread::spawn(move || {
                    let url = match crate::uploads::videos_for(&t, &known).ok().and_then(|v| v.into_iter().next()) {
                        Some(v) => format!("https://www.youtube.com/watch?v={}{at}", v.id),
                        None => search,
                    };
                    let _ = tx.send(crate::Msg::Artist(Msg::Source(url)));
                    ctx.request_repaint();
                });
            }
        }
    }

    /// The default browser opened at an address (the page's openExternal). A test run (off screen, its pretend songs,
    /// a profile or an internet of its own) only says so in its log: never a browser.
    pub fn open_link(&self, url: &str) {
        if self.o.offscreen || self.o.demo || self.o.net.is_some() { // (not --profile: the person's own app runs with one)
            return self.note(format!("open {url}"));
        }
        #[cfg(windows)]
        unsafe {
            use windows::core::{w, HSTRING, PCWSTR};
            windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
        }
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        #[cfg(target_os = "android")]
        crate::android::open(url); // (the phone opens it: android.rs)
    }

    // One of these pages opened, over whatever's open: there at once with what's known, the rest asked for as it's drawn.
    fn open_page(&mut self, ctx: &egui::Context, v: View, new: Page) {
        let Some(k) = key(&v) else { return };
        let (came, back_at) = self.under(matches!(v, View::Album(_)));
        if self.artist.pages.len() >= 40 {
            // ponytail: every other page forgotten when there are many (asked for again when opened); the oldest alone if it shows
            let keep: Vec<String> = [came.as_ref(), self.from.as_ref()].into_iter().flatten().filter_map(key).collect();
            self.artist.pages.retain(|k, _| keep.contains(k));
        }
        let p = self.artist.pages.entry(k).or_default();
        if p.load == 0 || p.load == 3 {
            *p = new; // (not fetched yet, or it didn't come: asked for as the page is drawn)
        }
        (p.came, p.back_at, p.all) = (came, back_at, false);
        let over = !matches!(self.page, Some(View::Artist(_) | View::Album(_)));
        self.act(ctx, crate::Act::Open(v));
        if over {
            self.page_at = self.t; // (opened over what was open, as the page's is; from one of these to another, not afresh)
        }
        self.artist.wipe = self.page_at;
    }

    // What's under these pages, and how far it was scrolled — where Back goes: from an album opened on its artist's page,
    // that page; from anything else, what the first of them was opened from (never another artist's or album's page, so
    // Back can't go round in circles).
    fn under(&self, to_album: bool) -> (Option<View>, f32) {
        let (mut v, mut at) = (self.page.clone(), self.page_scroll);
        if to_album && matches!(v, Some(View::Artist(_))) {
            return (v, at);
        }
        for _ in 0..4 {
            let Some(p) = v.as_ref().and_then(key).and_then(|k| self.artist.pages.get(&k)) else { break };
            (v, at) = (p.came.clone(), p.back_at);
        }
        (v.filter(|v| key(v).is_none()), at)
    }

    // A page's songs asked for, on a thread of its own: an artist's songs and albums together, an album's songs. No
    // internet: said at once.
    fn fetch(&self, key: &str, pg: &mut Page) {
        let what = if pg.album.is_some() { "album" } else { "artist" };
        if !crate::net::on() {
            (pg.load, pg.stat) = (3, format!("You're offline: {what}s need the internet"));
            return;
        }
        (pg.load, pg.stat) = (1, "● loading".into());
        let (tx, ctx, key, a, album) = (self.tx.clone(), self.ctx.clone(), key.to_string(), pg.artist.clone(), pg.album.clone());
        std::thread::spawn(move || {
            let (artist, songs, albums, fail) = asked(a, album.as_ref());
            let _ = tx.send(crate::Msg::Artist(Msg::Got { key, artist, songs, albums, fail }));
            ctx.request_repaint();
        });
    }

    pub fn artist_msg(&mut self, m: Msg) {
        match m {
            Msg::Got { key, artist, songs, albums, fail } => {
                let Some(pg) = self.artist.pages.get_mut(&key) else { return };
                if let Some(a) = artist {
                    pg.artist = a;
                }
                match fail {
                    Some(why) => (pg.load, pg.stat) = (3, why),
                    None => {
                        if pg.album.is_some() {
                            pg.stat = crate::ui::many(songs.len(), "song");
                        } else {
                            let singles = albums.iter().filter(|a| single_kind(&a.name).is_some()).count();
                            let part = |n: usize, one: &str, many: &str| if n == 0 { None } else { Some(format!("{n} {}", if n == 1 { one } else { many })) };
                            pg.stat = [Some(crate::ui::many(songs.len(), "song")), part(albums.len() - singles, "album", "albums"), part(singles, "single or EP", "singles & EPs")].into_iter().flatten().collect::<Vec<_>>().join(" | ");
                            // (an artist's picture: their newest album's cover, or their best known song's; their genre: that song's)
                            if let Some(art) = albums.first().map(|a| &a.art).into_iter().chain(songs.first().map(|s| &s.art)).find(|a| !a.is_empty()) {
                                pg.art = art.clone();
                            }
                            if pg.artist.genre.is_empty() {
                                pg.artist.genre = songs.first().map_or(String::new(), |s| s.genre.clone());
                            }
                        }
                        (pg.songs, pg.albums, pg.load) = (songs, albums, 2);
                    }
                }
                let line = format!("got {key} | songs {} | albums {} | {}", pg.songs.len(), pg.albums.len(), pg.stat);
                self.note(line);
            }
            Msg::Sugg(gen, q, list) => {
                if !list.words.is_empty() {
                    // (the page keeps the answers that had something in them, for the session)
                    if self.artist.sugg_kept.len() > 300 {
                        self.artist.sugg_kept.clear();
                    }
                    self.artist.sugg_kept.insert(q.clone(), list.clone());
                }
                if gen == self.artist.sugg_gen {
                    self.artist.sugg_out = 0;
                    let ctx = self.ctx.clone();
                    self.sugg_show(&ctx, &q, list);
                }
            }
            Msg::Source(url) => self.open_link(&url),
        }
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it.
    pub fn artist_song(&mut self, _t: &Track, _at: f64) {
        // (one picked while adding songs to a playlist closed Search: back to that playlist, as the page goes back to it)
        if self.page.is_none() && self.adding().is_some() {
            if let Some(v) = self.adding_done() {
                let ctx = self.ctx.clone();
                self.act(&ctx, crate::Act::Open(v));
            }
        }
    }

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn artist_row(&self, _label: &str) -> Option<String> {
        None
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn artist_set(&mut self, _ctx: &egui::Context, _label: &str, _v: &str) -> bool {
        false
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    /// artist:n and album:n — the nth artist, the nth album of the search's results (on an artist's page: of theirs);
    /// goartist — "Go to artist" of the song whose options are open, or of the one playing; showall, savealbum;
    /// jump:n — the nth of home's "Albums"; savedalbum:n — the nth album saved to the library;
    /// addsongs:n — the nth playlist's Add songs; plus:n — the + of the nth song of the search's list; sugg:n — the nth
    /// suggestion under Search's box; source, source:n — Open on YouTube.
    pub fn artist_named(&self, name: &str, arg: &str) -> Option<Act> {
        let n = arg.parse::<usize>().unwrap_or(0);
        let here = self.page.as_ref().and_then(key).and_then(|k| self.artist.pages.get(&k));
        let mine = |a: crate::Act| match a {
            crate::Act::Artist(a) => Some(a),
            _ => None,
        };
        Some(match name {
            "artist" => {
                let r = self.finder.res.as_ref()?;
                let a = r.artists.get(n)?.clone();
                let art = r.songs_all.iter().find(|s| s.artist_id == a.id && !s.art.is_empty()).map_or(String::new(), |s| s.art.clone());
                Act::Artist(a, art)
            }
            "album" => Act::Album(match here.filter(|p| p.album.is_none()) {
                Some(p) => p.albums.get(n)?.clone(),
                None => self.finder.res.as_ref()?.albums.get(n)?.clone(),
            }),
            "goartist" => {
                let t = self.menu.as_ref().map(|m| m.t.clone()).or_else(|| self.pl.current.clone())?;
                Act::Artist(Artist::of(&t), t.art)
            }
            "showall" => Act::All,
            "savealbum" => Act::Save,
            "jump" => mine(self.artist_home().into_iter().nth(n)?.3)?,
            "savedalbum" => mine(self.artist_saved().into_iter().nth(n)?.3)?,
            "addsongs" => Act::AddSongs(self.lib.playlists.get(n)?.id.clone()),
            "plus" => Act::Plus(self.finder.res.as_ref()?.list.get(n)?.clone()),
            "sugg" => Act::Sugg(self.artist.sugg.get(n)?.clone()),
            // (source: Open on YouTube of the song whose options are open, or of the one playing; source:n of the nth found)
            "source" if arg.is_empty() => Act::Source(self.menu.as_ref().map(|m| m.t.clone()).or_else(|| self.pl.current.clone())?),
            "source" => Act::Source(self.finder.res.as_ref()?.list.get(n)?.clone()),
            _ => return None,
        })
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn artist_log(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(p) = self.page.as_ref().and_then(key).and_then(|k| self.artist.pages.get(&k)) {
            // (where the keys are: the nth of what can be pressed, or nowhere)
            let f = self.ctx.memory(|m| m.focused());
            let keys = format!("keys {} of {}", f.and_then(|f| self.artist.stops.iter().position(|s| s.0 == f)).map_or("-".into(), |i| i.to_string()), self.artist.stops.len());
            out.push(match &p.album {
                Some(al) => format!("   album {} | songs {} | saved {} | {} | back to {:?} | {keys}", al.name, p.songs.len(), self.album_saved(al), p.stat, p.came),
                None => format!("   artist {} | songs {} | albums {} | all {} | {} | {} | back to {:?} | {keys}", p.artist.name, p.songs.len(), p.albums.len(), p.all, p.artist.genre, p.stat, p.came),
            });
        }
        if self.page == Some(View::Search) {
            // (where the keys are: the box, the nth of what can be pressed, or nowhere)
            let f = self.ctx.memory(|m| m.focused());
            let at = if f.is_some() && f == self.artist.field { "box".to_string() } else { f.and_then(|f| self.artist.stops.iter().position(|s| s.0 == f)).map_or("-".into(), |i| i.to_string()) };
            let adding = self.adding().and_then(|id| self.lib.playlist(id)).map_or("-", |p| p.name.as_str());
            out.push(format!("   suggest {:?} | keys {at} of {} | adding {adding}", self.artist.sugg, self.artist.stops.len()));
        }
        if let Some(name) = self.from.as_ref().and_then(|v| self.artist_name(v)) {
            out.push(format!("   playing from {name}"));
        }
        let kept = |list: &[Value]| list.iter().filter(|r| matches!(r["k"].as_str(), Some("artist" | "album" | "yt"))).map(|r| format!("{} {}", r["k"].as_str().unwrap_or(""), r["title"].as_str().unwrap_or(""))).collect::<Vec<_>>();
        let (albums, played) = (kept(&self.lib.albums), kept(&self.lib.lists));
        if !albums.is_empty() || !played.is_empty() {
            out.push(format!("   albums saved {albums:?} | played from {played:?}"));
        }
        out
    }

    /// An album saved to the library, or (it was) taken out of it again — the catalogue's, or one of YouTube Music's
    /// (explore.rs): the page's saveAlbum, said as it says it.
    pub(crate) fn save_album(&mut self, r: Value) {
        let name = r["title"].as_str().unwrap_or("").to_string();
        let on = toggle(&mut self.lib.albums, r);
        self.keep_lib();
        self.say(if on { format!("{name}: saved to your Library") } else { format!("{name}: out of your Library") });
    }

    pub(crate) fn album_saved(&self, al: &Album) -> bool {
        let k = format!("album:{}", al.id);
        self.lib.albums.iter().any(|x| kept_key(x) == k)
    }

    /// The phone's page of View::Artist or View::Album: its data taken out (put back with artist_give), asked for if it isn't here.
    pub(crate) fn artist_take(&mut self, view: &View) -> Option<(String, Page)> {
        let key = key(view)?;
        let mut pg = self.artist.pages.remove(&key)?;
        if self.artist.wipe != self.page_at {
            self.artist.wipe = self.page_at;
            (pg.came, pg.all) = (None, false);
            if pg.load == 3 {
                pg.load = 0;
            }
        }
        if pg.load == 0 {
            self.fetch(&key, &mut pg);
        }
        Some((key, pg))
    }
    pub(crate) fn artist_give(&mut self, key: String, pg: Page) {
        self.artist.pages.insert(key, pg);
    }

    /// The page of View::Artist(id) or View::Album(id), over the whole window (as find.rs draws Search's).
    pub fn artist_page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, room: &mut u32) {
        let Some(view) = self.page.clone() else { return };
        let Some(key) = key(&view) else { return };
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        // (taken out while it's drawn — the rows need the whole app — and put back at the end)
        let Some(mut pg) = self.artist.pages.remove(&key) else { return acts.push(crate::Act::Back) };
        if self.artist.wipe != self.page_at {
            // (opened by its name alone — the player's "from": Back closes it; one that didn't come is asked for again)
            self.artist.wipe = self.page_at;
            (pg.came, pg.all) = (None, false);
            if pg.load == 3 {
                pg.load = 0;
            }
        }
        self.keep_adding(); // (opened from Search while adding songs: its songs have a + too)
        self.artist.stops.clear(); // (what Up and Down go through, as Search's: laid out afresh)
        if pg.load == 0 {
            self.fetch(&key, &mut pg);
        }
        // the page's own colour over everything
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        if !crate::themes::look::slab(&p, &th, c.s, 0., 1.) {
            p.rect_filled(c.s, 0., th.bg);
        }

        // ---------- the top line: back (Esc), the kind of page ----------
        let back = link(ui, &p, "ap-back", pos2(pad, 36.4), "← Back", th.ink);
        let esc = lbl("esc", th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(&p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(&p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(crate::Act::Back);
        }
        let album = pg.album.clone();
        crate::ui::kind(&p, lbl(if album.is_some() { "Album" } else { "Artist" }, th.ink(0.5)), w, c.h, pad, self.full_k);

        // ---------- the head: the picture (an artist's round, an album's its sleeve), the line over the name, the name, its buttons ----------
        let n = pg.songs.len();
        let (name, sub) = match &album {
            Some(al) => (al.name.clone(), [al.artist.as_str(), al.year.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ")),
            None => {
                // (their genre, and the years they have released in)
                let years: Vec<&str> = pg.albums.iter().map(|a| a.year.as_str()).filter(|y| y.len() == 4).collect();
                let span = match (years.iter().min(), years.iter().max()) {
                    (Some(a), Some(b)) if a == b => a.to_string(),
                    (Some(a), Some(b)) => format!("{a} to {b}"),
                    _ => String::new(),
                };
                (pg.artist.name.clone(), [pg.artist.genre.clone(), span].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | "))
            }
        };
        // (each: 0 a filled pill, 1 an outlined one — its icon before its words — 2 plain words)
        let mut btns: Vec<(u8, Option<&'static icons::Icon>, String, crate::Act)> = Vec::new();
        if n > 0 {
            btns.push((0, None, "Play all".into(), crate::Act::PlayList(view.clone(), 0)));
        }
        if n > 1 {
            btns.push((1, None, "Shuffle".into(), crate::Act::ShuffleList(view.clone())));
        }
        match &album {
            Some(al) => {
                let on = self.album_saved(al);
                btns.push((1, Some(if on { &icons::CHECK } else { &icons::PLUS }), if on { "Saved" } else { "Save album" }.into(), crate::Act::Artist(Act::Save)));
            }
            None => {
                if n > 0 {
                    btns.push((1, None, "Radio".into(), crate::Act::Artist(Act::Radio)));
                }
                if pg.load == 2 && pg.artist.id > 0 {
                    btns.push(self.follow_btn(&pg.artist)); // (Follow, Following: follow.rs)
                }
            }
        }
        btns.push((2, None, pg.stat.clone(), crate::Act::MenuOff));
        let art = (0.17 * w).clamp(104., 200.);
        let x0 = pad + art + (0.03 * w).clamp(16., 36.);
        let colw = (w - pad - x0).max(120.);
        let fs = (0.08 * w).clamp(40., 116.);
        let lines = ui::poster_lines(&p, &name.to_uppercase(), fs, colw);
        let name_h = lines.len().max(1) as f32 * 0.92 * fs;
        // (the buttons: side by side, 18 apart, on as many rows as they need)
        let mut place: Vec<(f32, usize, f32, f32)> = Vec::new();
        let mut rows: Vec<f32> = vec![0.];
        let mut x = 0.;
        for (kind, ic, words, _) in &btns {
            let tw = lbl(words, th.ink).w(if *kind == 2 { 300. } else { 500. }).width(&p); // (a pill's words, outlined or not: 500)
            let (bw, bh) = match kind {
                0 => (tw + 40., 38.8),
                1 => (tw + 32. + if ic.is_some() { 23. } else { 0. }, 36.8),
                _ => (tw, 16.8),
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
        let pic = Rect::from_min_size(pos2(pad, head_top + head_h - art), vec2(art, art));
        let radius = if album.is_some() { 6. } else { art * 0.5 };
        shadow(&p, pic, radius, 30., 70., 0.6);
        // ponytail: the head's picture at the cards' size (300 px; the page asks for 600): its own when a sharp screen shows it soft
        let got = if pg.art.is_empty() { None } else { cover(&mut self.covers, &ctx, &Track { id: match &album { Some(al) => format!("album:{}", al.id), None => format!("ap:{}", pg.art) }, art: pg.art.clone(), ..Default::default() }, room) };
        cover_at(&p, &th, pic, radius, got);
        p.hline(x0..=x0 + 34., ty + 8.4, Stroke::new(1., th.a));
        lbl(&sub, th.a).max(colw - 46.).paint(&p, pos2(x0 + 46., ty + 8.4), Align2::LEFT_CENTER);
        ui::poster(&p, pos2(x0, ty + 16.8 + sub_gap), &lines, fs, th.ink, 0.92);
        let by = ty + 16.8 + sub_gap + name_h + 14.;
        for (i, ((kind, ic, words, act), (bx, row, bw, bh))) in btns.into_iter().zip(place).enumerate() {
            let top = by + rows[..row].iter().sum::<f32>() + 18. * row as f32 + (rows[row] - bh) * 0.5;
            let r = Rect::from_min_size(pos2(x0 + bx, top), vec2(bw, bh));
            if kind == 2 {
                lbl(&words, th.ink).paint(&p, r.left_center(), Align2::LEFT_CENTER);
                continue;
            }
            let id = format!("ap-b{i}");
            self.stop(&id, r, true);
            let hr = ui::hit(ui, &id, r, &words);
            if kind == 0 {
                crate::pages::pill(&p, &th, r, &words);
            } else {
                self.ghost(&p, &th, r, ic, &words);
            }
            if let (crate::Act::PlayList(..), Some(t)) = (&act, pg.songs.first()) {
                self.near(&hr, t);
            }
            if hr.clicked() {
                acts.push(act);
            }
        }

        // ---------- its songs, and an artist's albums and singles — scrolled by the wheel ----------
        let top = head_top + head_h + 14.;
        let list = Rect::from_min_max(pos2(pad, top), pos2(w - pad, h - 18.));
        p.hline(list.x_range(), top + 0.5, Stroke::new(1., th.hair()));
        let pl = p.with_clip_rect(list.intersect(p.clip_rect()));
        let inner = crate::pages::rows_room(&ctx, "ap", list); // (the scroll bar's room, once there's one)
        if self.menu.is_none() && self.ask.is_none() && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| list.contains(at)) {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let mut y = list.top() + 1. - self.page_scroll;
        let y0 = y;
        let left = list.left();
        let shown = if album.is_some() || pg.all { n } else { n.min(10) };
        // (laid out once its songs are in: they come in — song_row)
        crate::pages::rows_at(&ctx, "ap", crate::pages::sig((&key, n, pg.albums.len())), self.t, self.page_at);
        if album.is_none() && n > 0 {
            lbl("Popular", th.a).paint(&pl, pos2(left + 12., y + 26.4), Align2::LEFT_CENTER);
            y += 42.8;
        }
        let shift = self.plus_room();
        for (i, t) in pg.songs.iter().take(shown).enumerate() {
            let r = Rect::from_min_size(pos2(left, y), vec2(inner, 77.));
            y += 77.;
            let key = format!("ap{i}");
            self.stop(&key, r, true);
            // (in sight, and the row just past either edge, unseen: Tab reaches it, brought into view — keys)
            if !r.intersects(list.expand2(vec2(0., 78.))) {
                continue;
            }
            let (hit, more, _) = self.song_row(ui, c, &pl, list, r, &key, i + 1, t, shift, false, false, room);
            if hit {
                acts.push(crate::Act::PlayList(view.clone(), i)); // (the whole list from it, as a playlist's)
            }
            if let Some(by) = more {
                acts.push(crate::Act::SongMenu(Menu { t: t.clone(), by, list: None, lists: false }));
            }
            self.plus(ui, &th, &pl, list, r, &key, t, acts);
        }
        if n > shown {
            self.stop("ap-more", Rect::from_min_size(pos2(left + 12., y + 8.), vec2(1., 28.8)), true);
            if list.expand2(vec2(0., 78.)).y_range().contains(y + 8. + 14.4) && link(ui, &pl, "ap-more", pos2(left + 12., y + 8. + 14.4), &format!("Show all {n} songs"), th.ink).clicked() {
                acts.push(crate::Act::Artist(Act::All));
            }
            y += 8. + 28.8 + 12.;
        }
        // (albums, then singles and EPs, each its own row of covers)
        let (albs, sing): (Vec<&Album>, Vec<&Album>) = pg.albums.iter().partition(|a| single_kind(&a.name).is_none());
        let mut base = 0;
        for (head, set) in [("Albums", albs), ("Singles & EPs", sing)].into_iter().filter(|s| !s.1.is_empty()) {
            lbl(head, th.a).paint(&pl, pos2(left + 12., y + 26.4), Align2::LEFT_CENTER);
            y += 42.8 + 6.;
            // (as many columns as fit, each 146 wide at least, 10 apart)
            let room_w = inner - 24.;
            let cols = (((room_w + 10.) / 156.).floor() as usize).max(1);
            let cw = (room_w - 10. * (cols - 1) as f32) / cols as f32;
            for (ri, row) in set.chunks(cols).enumerate() {
                // (each as tall as its row's tallest)
                let names: Vec<_> = row.iter().map(|a| crate::pages::card_name(single_kind(&a.name).map_or(a.name.as_str(), |k| k.1), th.ink).wrap(cw - 16.).galley(&pl)).collect();
                let subs: Vec<_> = row.iter().map(|a| {
                    let sub = [a.year.clone(), match single_kind(&a.name) { Some((k, _)) => k.to_string(), None if a.count > 0 => crate::ui::many(a.count as usize, "song"), None => String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ");
                    txt(&sub, 9.5, Fam::Mono, th.ink(0.5)).ls(0.1).up().lh(15.2).wrap(cw - 16.).galley(&pl)
                }).collect();
                let row_h = (0..row.len()).map(|k| 8. + (cw - 16.) + 6. + ui::css_h(&names[k]) + 6. + ui::css_h(&subs[k]).max(15.2) + 8.).fold(0., f32::max);
                for (ci, a) in row.iter().enumerate() {
                    let i = base + ri * cols + ci;
                    let r = Rect::from_min_size(pos2(left + 12. + ci as f32 * (cw + 10.), y), vec2(cw, row_h));
                    self.stop(&format!("ap-album{i}"), r, true);
                    if !r.intersects(list.expand2(vec2(0., row_h + 10.))) {
                        continue;
                    }
                    let hr = ui::hit(ui, &format!("ap-album{i}"), r.intersect(list), &a.name);
                    let over = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("ap-album-h", i)), hr.hovered() || hr.has_focus(), crate::cursor::secs(0.2), crate::pages::ease);
                    crate::themes::look::band(&pl, &th, r, 10., over);
                    let pic = Rect::from_min_size(r.min + vec2(8., 8.), vec2(cw - 16., cw - 16.));
                    let art = cover(&mut self.covers, &ctx, &Track { id: format!("album:{}", a.id), art: a.art.clone(), ..Default::default() }, room);
                    cover_at(&pl, &th, pic, 4., art);
                    pl.galley(pos2(pic.left(), ui::css_top(&names[ci], pic.bottom() + 6., None)), names[ci].clone(), th.ink); // (the letters where the page's are)
                    pl.galley(pos2(pic.left(), ui::css_top(&subs[ci], pic.bottom() + 6. + ui::css_h(&names[ci]) + 6., None)), subs[ci].clone(), th.ink(0.5));
                    let go = || crate::Act::Artist(Act::Album((*a).clone()));
                    self.near_page(&hr, go);
                    if hr.clicked() {
                        acts.push(go());
                    }
                }
                y += row_h + 10.;
            }
            y += 22. - 10.;
            base += set.len();
        }
        // (how far it goes: the wheel stops at its end; a thin bar in the mood's colour says where)
        crate::pages::scroll_bar(ui, &p, &th, "ap", list, y - y0, &mut self.page_scroll);
        self.artist.pages.insert(key, pg);
        self.keys(&ctx, None, list); // (Up and Down through its buttons, songs and albums, as Search's)
    }

    /// That page's songs: what Play all and a pressed row play (Act::PlayList(view, n)).
    pub fn artist_list(&self, v: &View) -> Vec<Track> {
        key(v).and_then(|k| self.artist.pages.get(&k)).map_or(Vec::new(), |p| p.songs.clone())
    }

    /// Its name, for the player's "from" (None: none shown).
    pub fn artist_name(&self, v: &View) -> Option<String> {
        let p = self.artist.pages.get(&key(v)?)?;
        Some(p.album.as_ref().map_or_else(|| p.artist.name.clone(), |al| al.name.clone()))
    }

    /// Where Back goes from it: the page it was opened from (none: it closes), shown where it was.
    pub fn artist_back(&mut self, v: View) -> Option<View> {
        let p = self.artist.pages.get(&key(&v)?)?;
        let to = p.came.clone()?;
        self.page_scroll = p.back_at;
        Some(to)
    }

    /// Songs were played from it: kept first among the lists played from, as the page keeps an artist or an album there
    /// ({ k, a, title, cover } — the cover the played song's); an album, first on home's "Albums" (artist_home).
    pub fn artist_played(&mut self, v: &View) {
        let Some(p) = key(v).and_then(|k| self.artist.pages.get(&k)) else { return };
        let cover = self.pl.current.as_ref().map_or(String::new(), |t| search::art_url(&t.art, 300));
        let r = match &p.album {
            Some(al) => json!({ "k": "album", "a": album_json(al), "title": al.name, "cover": cover }),
            None => json!({ "k": "artist", "a": { "artistId": p.artist.id, "artistName": p.artist.name, "primaryGenreName": p.artist.genre }, "title": p.artist.name, "cover": cover }),
        };
        put_first(&mut self.lib.lists, r, 10);
    }

    /// One of the lists songs were played from, on home's row in a narrow window (pages.rs): an artist or an album — its
    /// picture (an artist's is round), its name, what it is, and the press that opens it. None: some other kind of list.
    pub fn artist_card(&self, r: &Value) -> Option<(Track, bool, String, String, crate::Act)> {
        let cover = r["cover"].as_str().unwrap_or("").to_string();
        let (round, sub, act) = match r["k"].as_str()? {
            "artist" => (true, "Artist", Act::Artist(search::artist(&r["a"]), cover.clone())),
            "album" => (false, "Album", Act::Album(search::album(&r["a"]))),
            _ => return None, // (one of YouTube Music's lists: with the part that opens them)
        };
        Some((Track { id: format!("kept:{}", kept_key(r)), art: cover, ..Default::default() }, round, r["title"].as_str()?.to_string(), sub.into(), crate::Act::Artist(act)))
    }

    /// The library's "Albums" (pages.rs): each album saved — its picture, its name, its artist, the press that opens it.
    pub fn artist_saved(&self) -> Vec<(Track, String, String, crate::Act)> {
        self.lib.albums.iter().map(album_card).collect()
    }

    /// Home's "Albums" (pages.rs), at the user's word ("instead of the jump back in make it to Albums"): the albums songs
    /// were played from, the newest first, then those saved to the library — each once, ten at most —, under each name
    /// its artist where it's known, else "Album".
    pub fn artist_home(&self) -> Vec<(Track, String, String, crate::Act)> {
        let card = |r: &Value| {
            let (t, name, by, act) = album_card(r);
            (t, name, if r["k"] == "album" && !by.is_empty() { by } else { "Album".into() }, act)
        };
        home_albums(&self.lib.lists, &self.lib.albums).into_iter().map(card).collect()
    }

    /// The library's line under its name (pages.rs): how many albums are saved, when there are some.
    pub fn artist_albums_note(&self) -> String {
        if self.lib.albums.is_empty() { String::new() } else { format!(" | {}", crate::ui::many(self.lib.albums.len(), "album")) }
    }

    /// A song's options (the three dots): this part's entries, added to `items` (icon, words, what's at the right, press).
    pub fn artist_menu(&self, t: &Track, items: &mut Vec<(&'static icons::Icon, String, String, crate::Act)>) {
        // (an episode, a chapter, a concert's song: its show's page — a show has no artist page in the catalogue, it was empty)
        if let Some(words) = Self::talk_words(t) {
            items.push((&icons::MIC, words.into(), String::new(), crate::Act::Shows(crate::shows::Act::Player(t.clone()))));
            return;
        }
        items.push((&icons::MIC, "Go to artist".into(), String::new(), crate::Act::Artist(Act::Artist(Artist::of(t), t.art.clone()))));
    }

    /// A found song's options, after Start radio (pages.rs): Open on YouTube, as the page words it.
    pub fn artist_source_menu(&self, t: &Track, items: &mut Vec<(&'static icons::Icon, String, String, crate::Act)>) {
        if t.src.is_empty() {
            items.push((&OUT, "Open on YouTube".into(), String::new(), crate::Act::Artist(Act::Source(t.clone()))));
        }
    }

    // ---------- Search's extras (find.rs calls these) ----------

    /// The playlist songs are being added to (its Add songs), while Search — or a page opened from it — is still up.
    pub(crate) fn adding(&self) -> Option<&String> {
        self.artist.adding.as_ref().filter(|_| self.n <= self.artist.adding_n + 1 || (crate::phone::on() && self.t - self.artist.adding_t < 2.))
    }

    /// The phone's pages (built twice a second, not each frame): Search and what's over it keep Add songs on while they are.
    pub(crate) fn adding_hold(&mut self) {
        if self.adding().is_some() {
            self.artist.adding_t = self.t;
        }
    }

    // (Search, or a page over it, drawn: still adding; anything else came in between: not any more)
    fn keep_adding(&mut self) {
        if self.adding().is_some() {
            self.artist.adding_n = self.n;
        } else {
            self.artist.adding = None;
        }
    }

    /// Search left while adding songs (Back, a song played, another page opened): that playlist's page again, if it's still there.
    pub(crate) fn adding_done(&mut self) -> Option<View> {
        let id = self.adding().cloned();
        self.artist.adding = None;
        id.filter(|id| self.lib.playlist(id).is_some()).map(View::Playlist)
    }

    /// Room at a song row's end for its + while adding (song_row's shift: the page's row keeps 104 at its right, not 58).
    pub(crate) fn plus_room(&self) -> f32 {
        if self.adding().is_some() { 46. } else { 0. }
    }

    /// While adding songs to a playlist: a song row's + (the page's .radd, just before its ⋯) — a ✓ on the mood's
    /// colour once the song is in it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plus(&mut self, ui: &mut egui::Ui, th: &Th, pl: &egui::Painter, clip: Rect, r: Rect, key: &str, t: &Track, acts: &mut Vec<crate::Act>) {
        let Some(p) = self.adding().and_then(|id| self.lib.playlist(id)) else { return };
        let (has, name) = (p.tracks.iter().any(|x| x.id == t.id), p.name.clone());
        let c = pos2(r.right() - 72., r.top() + 38.5);
        let words = if has { format!("Take {} out of {name}", t.title) } else { format!("Add {} to {name}", t.title) };
        let (hr, col) = ui::round_in(ui, clip, th, &format!("{key}-add"), c, 36., &words, true); // (pressed, and lit, only where it's seen: not on what's past the list's edge — Tab reaches it there too, with its row)
        if clip.contains(c) {
            let ink = crate::themes::look::bead(pl, th, Rect::from_center_size(c, vec2(36., 36.)), has, 0., true).unwrap_or_else(|| {
                if has {
                    crate::themes::look::disc(pl, c, 18., th.a, Stroke::NONE);
                } else {
                    crate::themes::look::disc(pl, c, 17.5, egui::Color32::TRANSPARENT, Stroke::new(1., th.hair()));
                }
                if has { th.bg } else { col }
            });
            self.icons.paint(pl, if has { &icons::CHECK } else { &icons::PLUS }, c, 16., ink);
        }
        if hr.clicked() {
            acts.push(crate::Act::Artist(Act::Plus(t.clone())));
        }
    }

    /// The line under Search's box while adding songs: what it's for, then the search's own line once it's done.
    pub(crate) fn adding_stat(&self, stat: String, history: bool) -> String {
        let Some(p) = self.adding().and_then(|id| self.lib.playlist(id)) else { return stat };
        if history {
            format!("Adding to {}: search, then + on any song", p.name)
        } else if self.finder.res.as_ref().is_some_and(|r| !r.quick && r.stat == stat) {
            format!("Adding to {} | {stat}", p.name)
        } else {
            stat
        }
    }

    /// Search is drawn (find.rs, first thing): what can be pressed is laid out afresh, Add songs is still on, and a
    /// suggestion that's due is asked for.
    pub(crate) fn find_frame(&mut self) {
        self.artist.stops.clear();
        self.keep_adding();
        if self.finder.q != self.artist.typed {
            // (the box changed by something else than typing — a suggestion or a recent search pressed: what was suggested
            // goes, and the caret's at the end, as a page's box has it)
            self.artist.typed = self.finder.q.clone();
            self.sugg_off();
            if let Some(id) = self.artist.field {
                self.caret(id, false);
            }
        }
        if !self.artist.sugg_due {
            return;
        }
        if self.t - self.finder.typed_at < 0.12 {
            self.ctx.request_repaint_after(std::time::Duration::from_millis(40));
            return;
        }
        self.artist.sugg_due = false;
        self.artist.sugg_gen += 1;
        SUGGEST.store(self.artist.sugg_gen, Relaxed);
        let (gen, q) = (self.artist.sugg_gen, self.finder.q.trim().to_lowercase());
        if let Some(list) = self.artist.sugg_kept.get(&q).cloned() {
            let ctx = self.ctx.clone();
            return self.sugg_show(&ctx, &q, list);
        }
        if !crate::net::on() {
            return;
        }
        self.artist.sugg_out = gen;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let list = match search::suggest(&q, &|| SUGGEST.load(Relaxed) != gen) {
                Err(e) if e == crate::net::STALE => return, // (never asked: not kept as "nothing suggested")
                r => r.unwrap_or_default(), // (none came: none shown)
            };
            let _ = tx.send(crate::Msg::Artist(Msg::Sugg(gen, q, list)));
            ctx.request_repaint();
        });
    }

    /// Search's box (find.rs): its caret put after what it holds — or (all) what it holds picked out, as the page's
    /// openSearch does: typing replaces it.
    pub(crate) fn caret(&self, id: egui::Id, all: bool) {
        let (q, mut s) = (&self.finder.q, egui::TextEdit::load_state(&self.ctx, id).unwrap_or_default());
        s.cursor.set_char_range(Some(if all { egui::text::CCursorRange::select_all_str(q) } else { egui::text::CCursorRange::one(egui::text::CCursor::end_of_str(q)) }));
        s.store(&self.ctx, id);
    }

    /// Search's box typed in (find.rs): what YouTube Music suggests is asked for 120 ms after the last letter; the box
    /// emptied, none.
    pub(crate) fn sugg_typed(&mut self) {
        self.artist.typed = self.finder.q.clone();
        self.artist.sugg_gen += 1; // (an answer still coming is for words since changed)
        SUGGEST.store(self.artist.sugg_gen, Relaxed); // (and one still waiting its turn isn't asked)
        // (nor for a link: it's opened, and a friend's name and code can be in it)
        self.artist.sugg_due = !self.finder.q.trim().is_empty() && !crate::links::in_it(&self.finder.q);
        if !self.artist.sugg_due {
            self.sugg_off();
        }
    }

    /// The suggestions gone, and any still coming dropped (Enter, one pressed, the box emptied).
    pub(crate) fn sugg_off(&mut self) {
        (self.artist.sugg, self.artist.sugg_due, self.artist.sugg_x) = (Vec::new(), false, 0.);
        self.artist.sugg_gen += 1;
        SUGGEST.store(self.artist.sugg_gen, Relaxed);
    }

    // what came, shown: six at most, not the words typed themselves
    // (and searched for, if the box still waits for another letter: the songs suggested for it are on the screen now)
    fn sugg_show(&mut self, ctx: &egui::Context, q: &str, list: search::Suggested) {
        self.artist.sugg = list.words.into_iter().filter(|s| !search::same_words(s, q)).take(6).collect();
        (self.artist.sugg_at, self.artist.sugg_x) = (self.t, 0.);
        if self.finder.q != self.finder.sent && self.finder.q.trim().to_lowercase() == q {
            let q = self.finder.q.clone();
            self.find_now(ctx, &q);
        }
    }

    /// What's typed is a whole name that YouTube Music has just suggested (for its first letters): nothing more to wait
    /// for before it's searched for.
    pub(crate) fn sugg_whole(&self) -> bool {
        let q = self.finder.q.trim().to_lowercase();
        !q.is_empty() && self.artist.sugg_kept.iter().any(|(k, l)| q.starts_with(k.as_str()) && l.words.contains(&q))
    }

    /// What's suggested for these very words is on its way: it says whether they're a whole name, so what's searched for
    /// waits for it (a moment: find.rs).
    pub(crate) fn sugg_wait(&self) -> bool {
        self.artist.sugg_out > 0 && self.artist.sugg_out == self.artist.sugg_gen
    }

    /// The suggestions under the line that says how Search is going (the page's .sugg: a row of chips 10 under it, each
    /// fading in a little after the one before, the wheel moving the row along when it's wider than the window, its
    /// end fading out); how much room they took.
    pub(crate) fn sugg_row(&mut self, ui: &mut egui::Ui, c: &Cx, p: &egui::Painter, top: f32, acts: &mut Vec<crate::Act>) -> f32 {
        if self.artist.sugg.is_empty() {
            return 0.;
        }
        let (th, w, pad) = (c.th, c.w, c.pad);
        let row = Rect::from_min_max(pos2(pad, top + 10.), pos2(w - pad, top + 40.));
        let mut x = pad - self.artist.sugg_x;
        for (i, s) in self.artist.sugg.clone().into_iter().enumerate() {
            let k = if crate::cursor::motion() { (((self.t - self.artist.sugg_at) as f32 - 0.03 * i as f32) / 0.35).clamp(0., 1.) } else { 1. };
            let k = k * k * (3. - 2. * k);
            let mut pc = p.with_clip_rect(row.intersect(p.clip_rect()));
            pc.set_opacity(k);
            let id = format!("sugg{i}");
            let (r, hit) = crate::find::chip(ui, &pc, &th, row, &id, pos2(x, top + 10. + 9. * (1. - k)), &s, 16., (13., 6.), false);
            self.stop(&id, r, false);
            x = r.right() + 8.;
            if hit {
                acts.push(crate::Act::Artist(Act::Sugg(s)));
            }
        }
        let most = (x - 8. + self.artist.sugg_x - row.right()).max(0.);
        self.artist.sugg_x = self.artist.sugg_x.clamp(0., most);
        if most > 0. {
            // (the page's mask: the row's last eighth fading out — there's more to the side; nothing under it, nothing to fade)
            let f = Rect::from_min_max(pos2(row.right() - 0.12 * row.width(), row.top()), row.max);
            let mut m = egui::epaint::Mesh::default();
            for (at, a) in [(f.left_top(), 0.), (f.right_top(), 1.), (f.right_bottom(), 1.), (f.left_bottom(), 0.)] {
                m.colored_vertex(at, fade(th.bg, a));
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(egui::Shape::mesh(m));
        }
        let mut o = self.artist.sugg_x;
        crate::hrow::run(ui, &th, "sugg", row, row.center().y, &mut o, most, self.menu.is_none(), 1.); // (arrows at its ends, the wheel, a drag: hrow.rs — over the fading end)
        self.artist.sugg_x = o;
        40.
    }

    /// One of Search's pressable things, as it's laid out (find.rs): what Up and Down go through, in order (`inside`:
    /// it's in the scrolled list; not: a suggestion).
    pub(crate) fn stop(&mut self, id: &str, r: Rect, inside: bool) {
        self.artist.stops.push((egui::Id::unique(id), r, inside));
    }

    /// Search's keys (find.rs, once its results are laid out): Down from the box to the first of what can be pressed —
    /// the suggestions, then the results — Up and Down through them, Up from the first back to the box; the one gone
    /// to is brought into view. Enter presses the one that has the keys (egui's own: Enter on what has the focus).
    pub(crate) fn find_keys(&mut self, ctx: &egui::Context, field: egui::Id, list: Rect) {
        self.artist.field = Some(field);
        self.keys(ctx, Some(field), list);
    }

    // Up and Down through the stops laid out this frame, from the box (`field`) — an artist's or album's page has none:
    // from the keys being nowhere, Down to its first, and Up from its first stays there
    fn keys(&mut self, ctx: &egui::Context, field: Option<egui::Id>, list: Rect) {
        let (down, up) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp)));
        if !(down || up) || self.menu.is_some() || self.ask.is_some() {
            // (Tab or Shift+Tab to one of them: brought into view as the arrows bring theirs)
            let came = ctx.memory(|m| m.focused().filter(|&f| !m.had_focus_last_frame(f)));
            if let Some(&s) = came.and_then(|f| self.artist.stops.iter().find(|s| s.0 == f)) {
                self.stop_seen(s, list);
            }
            return;
        }
        // (the arrows go through the list only, as the current app's: Search's suggestions are left to Tab)
        let order: Vec<usize> = (0..self.artist.stops.len()).filter(|&i| self.artist.stops[i].2).collect();
        let f = ctx.memory(|m| m.focused());
        let at = f.and_then(|f| order.iter().position(|&i| self.artist.stops[i].0 == f));
        if f != field && at.is_none() {
            return; // (the keys are on something else: egui's own way; Search's are nowhere: that too)
        }
        let Some(to) = step(at, order.len(), down).map(|t| t.map(|k| order[k])) else { return };
        self.artist.keyed = to.map(|i| self.artist.stops[i].0);
        let id = self.artist.keyed.or(field);
        ctx.memory_mut(|m| {
            if let Some(id) = id {
                m.request_focus(id);
            }
            m.move_focus(egui::FocusDirection::None); // (egui's own move, by where things are, put aside: a row and its ⋯ tie)
        });
        if let Some(s) = to.map(|i| self.artist.stops[i]) {
            self.stop_seen(s, list);
        }
    }

    // a stop brought into view: the list scrolled to it, or the suggestions moved along
    fn stop_seen(&mut self, (_, r, inside): (egui::Id, Rect, bool), list: Rect) {
        if inside {
            if r.top() < list.top() {
                self.page_scroll -= list.top() - r.top();
            } else if r.bottom() > list.bottom() {
                self.page_scroll += r.bottom() - list.bottom();
            }
        } else if r.right() > list.right() {
            self.artist.sugg_x += r.right() - list.right();
        } else if r.left() < list.left() {
            self.artist.sugg_x -= list.left() - r.left();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_as_the_page_keeps_them() {
        // each kind of list by the page's own key: its kind, then the first it has of id, key, the album's number, the artist's, the title
        assert_eq!(kept_key(&json!({ "k": "liked" })), "liked:");
        assert_eq!(kept_key(&json!({ "k": "playlist", "id": "pabc" })), "playlist:pabc");
        assert_eq!(kept_key(&json!({ "k": "yt", "key": "pl:xyz", "title": "A list" })), "yt:pl:xyz");
        assert_eq!(kept_key(&json!({ "k": "album", "a": { "collectionId": 9001, "artistId": 501 }, "title": "Crystal Clear" })), "album:9001");
        assert_eq!(kept_key(&json!({ "k": "artist", "a": { "artistId": 501 }, "title": "The Testers" })), "artist:501");
        assert_eq!(kept_key(&json!({ "k": "artist", "a": {}, "title": "Somebody" })), "artist:Somebody");

        // an album kept in the catalogue's own names, and read back whole (the page reads the year off releaseDate's first four)
        let al = Album { id: 9001, name: "Crystal Clear".into(), artist: "The Testers".into(), artist_id: 501, art: "https://x/100x100bb.jpg".into(), year: "2024".into(), count: 11 };
        let j = album_json(&al);
        assert_eq!((j["collectionId"].as_u64(), j["collectionName"].as_str(), j["artistName"].as_str(), j["trackCount"].as_u64()), (Some(9001), Some("Crystal Clear"), Some("The Testers"), Some(11)));
        assert_eq!(search::album(&j), al);
        assert_eq!(search::album(&json!({ "collectionId": 7, "collectionName": "X", "releaseDate": "2019-03-01T12:00:00Z" })).year, "2019", "the page's own record, as Apple gave it");

        // saved: the newest first, each once; pressed again: out
        let rec = |id: u64, title: &str| json!({ "k": "album", "a": { "collectionId": id }, "title": title });
        let mut saved = vec![json!({ "k": "yt", "key": "al:abc", "title": "Kept from the page" })];
        assert!(toggle(&mut saved, rec(1, "One")) && toggle(&mut saved, rec(2, "Two")));
        assert_eq!(saved.iter().map(kept_key).collect::<Vec<_>>(), ["album:2", "album:1", "yt:al:abc"]);
        assert!(!toggle(&mut saved, rec(1, "One, named anew")), "the same album, whatever its record says besides");
        assert_eq!(saved.iter().map(kept_key).collect::<Vec<_>>(), ["album:2", "yt:al:abc"], "the others stay as they came");

        // the lists played from: the last played from first, once, ten kept — the other kinds' records left as they are
        let mut lists = vec![json!({ "k": "liked" }), json!({ "k": "playlist", "id": "p1" })];
        put_first(&mut lists, json!({ "k": "artist", "a": { "artistId": 501 }, "title": "The Testers", "cover": "a" }), 10);
        put_first(&mut lists, rec(9001, "Crystal Clear"), 10);
        put_first(&mut lists, json!({ "k": "artist", "a": { "artistId": 501 }, "title": "The Testers", "cover": "b" }), 10);
        assert_eq!(lists.iter().map(kept_key).collect::<Vec<_>>(), ["artist:501", "album:9001", "liked:", "playlist:p1"]);
        assert_eq!(lists[0]["cover"], "b", "the newer record is the one kept");
        for n in 0..12 {
            put_first(&mut lists, rec(n, "x"), 10);
        }
        assert_eq!((lists.len(), kept_key(&lists[0])), (10, "album:11".to_string()));

        // home's "Albums": the albums played from first — not the artists, the playlists, the music catalog's playlists —,
        // then those saved; each once, ten at most
        let played = [json!({ "k": "artist", "a": { "artistId": 501 }, "title": "The Testers" }), rec(7, "Seven"), json!({ "k": "playlist", "id": "p1" }), json!({ "k": "yt", "key": "pl:x", "title": "A list" }), json!({ "k": "yt", "key": "album:y", "title": "Y" }), rec(8, "Eight")];
        let saved = [rec(8, "Eight"), rec(9, "Nine")];
        assert_eq!(home_albums(&played, &saved).into_iter().map(kept_key).collect::<Vec<_>>(), ["album:7", "yt:album:y", "album:8", "album:9"]);
        assert_eq!(home_albums(&lists, &saved).len(), 10, "ten at most");

        // an artist by number, or — a song from outside the catalogue — by name
        assert_eq!(single_kind("Glass Harbour - Single"), Some(("Single", "Glass Harbour")));
        assert_eq!(single_kind("Night Drive - EP"), Some(("EP", "Night Drive")));
        assert_eq!(single_kind("Crystal Clear"), None);
        assert_eq!(artist_view(&Artist { id: 501, name: "The Testers".into(), ..Default::default() }), View::Artist("501".into()));
        assert_eq!(artist_view(&Artist { id: 0, name: "The  Testers!".into(), ..Default::default() }), artist_view(&Artist { id: 0, name: "the testers".into(), ..Default::default() }));
    }

    #[test]
    fn up_and_down_through_search() {
        // (None: the box; three things can be pressed)
        assert_eq!(step(None, 3, true), Some(Some(0)), "Down from the box: the first");
        assert_eq!(step(None, 3, false), None, "Up from the box: nowhere");
        assert_eq!(step(Some(0), 3, true), Some(Some(1)));
        assert_eq!(step(Some(2), 3, true), Some(Some(2)), "the last stays the last");
        assert_eq!(step(Some(2), 3, false), Some(Some(1)));
        assert_eq!(step(Some(0), 3, false), Some(None), "Up from the first: back to the box");
        assert_eq!(step(None, 0, true), None, "nothing to go to");
    }
}
