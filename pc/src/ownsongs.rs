// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Your own song files (the user's ask, 15 Dec: "add songs which are already downloaded on my device ... in the folders i
//! want ... change their name ... add the cover image and a ... link for that song so the app can get the lyrics too and
//! an option to download the lyrics").
//!
//! A song file goes into any folder (a playlist): "Add song files" on its page (Windows' own box), or files dropped on its
//! page or its card in the library. Its options (the three dots) have "Edit song" for a file: its title and artist, a
//! cover picture, a link to the song (a pasted one: the song as the service has it names it, and that name is what its
//! lyrics are looked for by — a file with no artist tag finds them too) and "Save lyrics", which keeps them with the song
//! on this device (as a saved song's are: they play with no internet). What's said of a file is kept by its id
//! (netherflow.ownsongs), so the same file in two folders is one song; its cover, and its lyrics, as files by its id in
//! the saved songs' folder.

use crate::model::Track;
use crate::pages::{field_look, link, shadow};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{icons, App, View};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const KEY: &str = "netherflow.ownsongs";
/// A cover's longer side as it's kept: the Cover view's.
const SIDE: u32 = 600;

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// "Add song files": Windows' box (the playlist's id).
    Pick(String),
    /// Files — or folders of them — for a playlist: the box's, dropped ones, the tests' "addfiles:<playlist>:<a;b>".
    Add(String, Vec<PathBuf>),
    /// The tests' "songdrop:<x>:<y>:<a;b>": files dropped there.
    Drop([f32; 2], Vec<PathBuf>),
    /// A file's options' "Edit song".
    Edit(Track),
    /// "Choose cover…": Windows' box; the tests' "own:cover:<picture>" (CoverFile).
    Cover,
    CoverFile(PathBuf),
    /// "Remove cover".
    NoCover,
    /// "Save lyrics".
    Lyrics,
    /// Save (true) or Cancel (false).
    Done(bool),
    /// The tests' typing into the editor's fields: "own:title:<words>", "own:artist:", "own:link:".
    Say(&'static str, String),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Lyr {
    Idle,
    Looking,
    Saved,
    Missing,
    Offline,
    Needs,
}

struct Editor {
    t: Track,
    title: String,
    artist: String,
    link: String,
    fresh: bool,
    lyr: Lyr,
}

#[derive(Default)]
pub struct State {
    edit: Option<Editor>,
    picking: bool,
    covers: u32, // (a cover changed: how many times — the editor's picture asked for again)
}

// what the threads say back
enum Done {
    Closed,
    Songs(String, Vec<Track>),
    Cover(String, bool),
    Link(String, String, Result<(String, String), String>),
    Lyrics(String, Lyr),
}
static DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());

fn done(d: Done) {
    DONE.lock().unwrap_or_else(|e| e.into_inner()).push(d);
}

/// What the file box lists (the player's kinds).
fn kinds() -> String {
    crate::tags::KINDS.iter().map(|k| format!("*.{k}")).collect::<Vec<_>>().join(";")
}

fn song_file(f: &Path) -> bool {
    f.is_dir() || f.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::tags::KINDS.contains(&e.to_lowercase().as_str()))
}

/// A picture kept as a song's cover: small, in the saved songs' folder by the song's id (a JPEG; a PNG when it has clear
/// parts). false: not a picture this computer reads, or nowhere to keep it.
fn keep_cover(id: &str, from: &Path) -> bool {
    let Some(to) = crate::saved::own_file(id, "cover") else { return false };
    let Some(im) = std::fs::read(from).ok().and_then(|b| crate::edges::read_picture(&b)) else { return false };
    let im = crate::screen::at_most(im, SIDE);
    let clear = im.color().has_alpha() && im.to_rgba8().pixels().any(|p| p[3] < 255);
    let mut out = std::io::Cursor::new(Vec::new());
    let ok = if clear { im.write_to(&mut out, image::ImageFormat::Png).is_ok() } else { image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&im.to_rgb8()).is_ok() };
    ok && std::fs::write(to, out.into_inner()).is_ok()
}

impl App {
    fn own_map(&self) -> serde_json::Map<String, Value> {
        self.store.json(KEY).as_object().cloned().unwrap_or_default()
    }

    fn own_put(&mut self, id: &str, entry: Option<Value>) {
        let mut m = self.own_map();
        match entry {
            Some(e) => m.insert(id.to_string(), e),
            None => m.remove(id),
        };
        self.store.set(KEY, if m.is_empty() { Value::Null } else { Value::Object(m) });
    }

    /// What was said of a song file, as it comes in (added, dropped, played): its own title and artist.
    pub(crate) fn own_apply(&self, t: &mut Track) {
        let Some(e) = self.store.json(KEY).get(&t.id) else { return };
        for (k, to) in [("title", &mut t.title), ("artist", &mut t.artist)] {
            if let Some(s) = e[k].as_str().filter(|s| !s.is_empty()) {
                *to = s.to_string();
            }
        }
    }

    /// The song as its lyrics are looked for: a file with a link read says its real title and artist (lyrics.rs).
    pub(crate) fn own_names(&self, t: &Track) -> Track {
        let mut t = t.clone();
        if let Some(by) = self.store.json(KEY).get(&t.id).and_then(|e| e["by"].as_array()) {
            if let (Some(a), Some(n)) = (by.first().and_then(Value::as_str), by.get(1).and_then(Value::as_str)) {
                (t.artist, t.title) = (a.to_string(), n.to_string());
            }
        }
        t
    }

    /// The song's new name wherever it is: every folder, Liked songs, lately played, the queue and what plays.
    fn own_mirror(&mut self, id: &str, title: &str, artist: &str) {
        let set = |t: &mut Track| {
            if t.id == id {
                (t.title, t.artist) = (title.to_string(), artist.to_string());
            }
        };
        self.lib.playlists.iter_mut().flat_map(|l| l.tracks.iter_mut()).for_each(set);
        self.lib.liked.iter_mut().chain(self.lib.recent.iter_mut()).for_each(set);
        self.pl.current.iter_mut().chain(self.pl.queue.iter_mut()).chain(self.pl.up_next.iter_mut()).for_each(set);
    }

    /// A song file's cover and lyrics, kept: it shows them now.
    fn own_refresh(&mut self, id: &str, lyrics: bool) {
        self.covers.remove(id);
        self.covers.remove(&format!("{id} 600"));
        self.cover_bg = None;
        self.drawn[0][0] = -1.;
        self.own.covers += 1;
        if let Some(c) = self.pl.current.clone().filter(|c| lyrics && c.id == id) {
            self.lyrics_song(&c, 0.); // (its lyrics looked for again: by what's said of it now)
        }
    }

    /// The playlist a drop at this point is for: the open playlist's page, or a playlist's folder in the library.
    pub(crate) fn own_target(&self, ctx: &egui::Context, at: Option<egui::Pos2>) -> Option<String> {
        match &self.page {
            Some(View::Playlist(id)) => Some(id.clone()),
            Some(View::Library) => self.folderpics_list_at(ctx, at?),
            _ => None,
        }
    }

    /// Song files dropped on the window (main.rs): the playlist they're dropped on takes them, instead of playing.
    pub(crate) fn own_drop(&mut self, ctx: &egui::Context, files: &[PathBuf]) -> Vec<PathBuf> {
        let (songs, rest): (Vec<PathBuf>, Vec<PathBuf>) = files.iter().cloned().partition(|f| song_file(f));
        let target = if songs.is_empty() { None } else { self.own_target(ctx, crate::folderpics::pointer(ctx)) };
        match target {
            Some(id) => {
                self.own_act(ctx, Act::Add(id, songs));
                rest
            }
            None => files.to_vec(),
        }
    }

    pub(crate) fn own_open(&self) -> bool {
        self.own.edit.is_some()
    }

    pub(crate) fn own_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Pick(id) => {
                if self.o.offscreen {
                    return self.say("Add song files: Windows' file box isn't opened in a test");
                }
                if std::mem::replace(&mut self.own.picking, true) {
                    return;
                }
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let files = crate::edges::file_box("Songs", &kinds());
                    done(Done::Closed);
                    if !files.is_empty() {
                        Self::own_read(id, files);
                    }
                    ctx.request_repaint();
                });
            }
            Act::Add(id, files) => {
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    Self::own_read(id, files);
                    ctx.request_repaint();
                });
            }
            Act::Drop([x, y], files) => match self.own_target(ctx, Some(egui::pos2(x, y))) {
                Some(id) => self.own_act(ctx, Act::Add(id, files.into_iter().filter(|f| song_file(f)).collect())),
                None => self.note("songdrop on no folder".into()),
            },
            Act::Edit(t) => {
                self.menu = None;
                let e = self.own_map().get(&t.id).cloned().unwrap_or_default();
                let s = |k: &str, or: &str| e[k].as_str().filter(|x| !x.is_empty()).unwrap_or(or).to_string();
                let lyr = if crate::saved::kept_lyrics(&t.id).is_some() { Lyr::Saved } else { Lyr::Idle };
                self.own.edit = Some(Editor { title: s("title", &t.title), artist: s("artist", &t.artist), link: s("link", ""), t, fresh: true, lyr });
            }
            Act::Say(what, v) => {
                if let Some(e) = &mut self.own.edit {
                    match what {
                        "title" => e.title = v,
                        "artist" => e.artist = v,
                        _ => e.link = v,
                    }
                } else {
                    self.note(format!("own: no song being edited ({what})"));
                }
            }
            Act::Cover => {
                let Some(id) = self.own.edit.as_ref().map(|e| e.t.id.clone()) else { return };
                if self.o.offscreen {
                    return self.say("Choose cover: Windows' file box isn't opened in a test");
                }
                if std::mem::replace(&mut self.own.picking, true) {
                    return;
                }
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let f = crate::edges::file_box("Pictures", crate::edges::PICTURES).into_iter().next();
                    done(Done::Closed);
                    if let Some(f) = f {
                        done(Done::Cover(id.clone(), keep_cover(&id, &f)));
                    }
                    ctx.request_repaint();
                });
            }
            Act::CoverFile(f) => {
                let Some(id) = self.own.edit.as_ref().map(|e| e.t.id.clone()) else { return };
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    done(Done::Cover(id.clone(), keep_cover(&id, &f)));
                    ctx.request_repaint();
                });
            }
            Act::NoCover => {
                if let Some(id) = self.own.edit.as_ref().map(|e| e.t.id.clone()) {
                    if let Some(p) = crate::saved::own_file(&id, "cover") {
                        let _ = std::fs::remove_file(p);
                    }
                    self.own_refresh(&id, false);
                    self.note(format!("own cover removed {id}"));
                }
            }
            Act::Lyrics => self.own_lyrics(ctx),
            Act::Done(false) => self.own.edit = None,
            Act::Done(true) => self.own_save(ctx),
        }
    }

    /// Files read on a thread: each one's tags (its name, artist, length), added to the playlist as they were all read.
    fn own_read(id: String, files: Vec<PathBuf>) {
        let mut all = Vec::new();
        for f in &files {
            crate::songs(f, &mut all);
        }
        let tracks = all
            .iter()
            .map(|f| {
                let g = crate::tags::read(f);
                let src = f.to_string_lossy().into_owned();
                Track { id: format!("file:{src}"), title: g.title, artist: g.artist, album: g.album, src, dur: g.dur, ..Default::default() }
            })
            .collect();
        done(Done::Songs(id, tracks));
    }

    // Save: its title and artist everywhere, its link read (a song's, by a service: what it names the song)
    fn own_save(&mut self, _ctx: &egui::Context) {
        let Some(e) = self.own.edit.take() else { return };
        let typed = e.link.trim();
        let link = if typed.is_empty() { None } else { crate::bridge::song_link(typed) };
        if !typed.is_empty() && link.is_none() {
            self.say("That isn't a link to a song");
            self.own.edit = Some(e);
            return;
        }
        let id = e.t.id.clone();
        let (title, artist) = (e.title.trim().to_string(), e.artist.trim().to_string());
        let title = if title.is_empty() { e.t.title.clone() } else { title };
        let old = self.own_map().get(&id).cloned().unwrap_or_default();
        // (a link read already, and not changed: its names stay)
        let keep_by = link.is_some() && old["link"].as_str() == link.as_deref();
        let mut entry = json!({ "title": title, "artist": artist });
        if let Some(l) = &link {
            entry["link"] = json!(l);
            if keep_by {
                entry["by"] = old["by"].clone();
            }
        }
        self.own_put(&id, Some(entry));
        self.own_mirror(&id, &title, &artist);
        self.keep_lib();
        self.say("Song saved");
        self.note(format!("own saved {id} | {title} | {artist} | link {}", link.as_deref().unwrap_or("-")));
        match link.filter(|_| !keep_by) {
            Some(l) => {
                let ctx = self.ctx.clone();
                std::thread::spawn(move || {
                    let r = crate::bridge::song_of_link(&l).map(|t| (t.artist, t.title));
                    done(Done::Link(id, l, r));
                    ctx.request_repaint();
                });
            }
            None => self.own_refresh(&id, true),
        }
    }

    // Save lyrics: looked for by what the song is called (its link's name when it has one), kept with it
    fn own_lyrics(&mut self, ctx: &egui::Context) {
        let Some(e) = &mut self.own.edit else { return };
        if e.lyr == Lyr::Looking {
            return;
        }
        let (id, dur, typed, mut artist, mut title) = (e.t.id.clone(), e.t.dur, e.link.trim().to_string(), e.artist.trim().to_string(), e.title.trim().to_string());
        let link = crate::bridge::song_link(&typed).filter(|_| !typed.is_empty());
        let by = self.store.json(KEY).get(&id).filter(|m| m["link"].as_str() == link.as_deref()).and_then(|m| m["by"].as_array()).and_then(|b| Some((b.first()?.as_str()?.to_string(), b.get(1)?.as_str()?.to_string())));
        if let Some((a, n)) = by.clone() {
            (artist, title) = (a, n);
        }
        if let Some(e) = &mut self.own.edit {
            e.lyr = Lyr::Looking;
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let (Some(l), None) = (&link, &by) {
                match crate::bridge::song_of_link(l) {
                    Ok(t) => (artist, title) = (t.artist, t.title),
                    Err(m) => done(Done::Link(id.clone(), l.clone(), Err(m))),
                }
            }
            let r = if artist.is_empty() || title.is_empty() {
                Lyr::Needs
            } else if !crate::net::on() {
                Lyr::Offline
            } else {
                match crate::lyrics::to_keep(&Track { id: id.clone(), title, artist, dur, ..Default::default() }, "") {
                    Some(j) => crate::saved::own_file(&id, "lyrics").filter(|p| std::fs::write(p, j).is_ok()).map_or(Lyr::Missing, |_| Lyr::Saved),
                    None => Lyr::Missing,
                }
            };
            done(Done::Lyrics(id, r));
            ctx.request_repaint();
        });
    }

    /// The tests' presses: "addfiles:<playlist's name>:<files, a;b>", "songdrop:<x>:<y>:<files>", "editsong:<title>" (the
    /// song with that title in a folder, Liked songs or what plays), "own:title:<words>", "own:artist:", "own:link:",
    /// "own:cover:<picture>", "own:nocover", "own:lyrics", "own:save", "own:cancel".
    pub(crate) fn own_named(&self, name: &str, arg: &str) -> Option<Act> {
        let files = |s: &str| s.split(';').map(PathBuf::from).collect::<Vec<_>>();
        Some(match name {
            "addfiles" => {
                let (list, fs) = arg.split_once(':')?;
                let id = self.lib.playlists.iter().find(|l| l.name == list).map_or(format!("none:{list}"), |l| l.id.clone());
                Act::Add(id, files(fs))
            }
            "songdrop" => {
                let mut a = arg.splitn(3, ':');
                Act::Drop([a.next()?.parse().ok()?, a.next()?.parse().ok()?], files(a.next()?))
            }
            "editsong" => {
                let all = self.lib.playlists.iter().flat_map(|l| &l.tracks).chain(&self.lib.liked).chain(&self.lib.recent).chain(&self.pl.current);
                Act::Edit(all.into_iter().find(|t| t.title == arg).cloned()?)
            }
            "own" => {
                let (verb, v) = arg.split_once(':').unwrap_or((arg, ""));
                match verb {
                    "title" => Act::Say("title", v.into()),
                    "artist" => Act::Say("artist", v.into()),
                    "link" => Act::Say("link", v.into()),
                    "cover" => Act::CoverFile(v.into()),
                    "nocover" => Act::NoCover,
                    "lyrics" => Act::Lyrics,
                    "save" => Act::Done(true),
                    "cancel" => Act::Done(false),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    pub(crate) fn own_log(&self) -> Vec<String> {
        let e = self.own.edit.as_ref().map_or("-".to_string(), |e| format!("{} | {} | {} | lyrics {:?}", e.title, e.artist, e.link, e.lyr));
        vec![format!("   own {} songs | editing {e} | covers {}", self.own_map().len(), self.own.covers)]
    }

    /// A song file's "Edit song" in its options (pages.rs).
    pub(crate) fn own_menu(&self, t: &Track, items: &mut Vec<(&'static icons::Icon, String, String, crate::Act)>) {
        if t.id.starts_with("file:") {
            items.push((&icons::PLUS, "Edit song".into(), String::new(), crate::Act::Own(Act::Edit(t.clone()))));
        }
    }

    /// The editor as the phone shows it: the song, its title, artist and link, what became of Save lyrics (words, dim).
    pub(crate) fn own_view(&self) -> Option<(Track, String, String, String, &'static str, bool)> {
        let e = self.own.edit.as_ref()?;
        let (words, dim) = match e.lyr {
            Lyr::Idle => ("Kept with the song, offline too", true),
            Lyr::Looking => ("Looking for them…", true),
            Lyr::Saved => ("Saved with this song", false),
            Lyr::Missing => ("No lyrics found for it", true),
            Lyr::Offline => ("No internet to look on", true),
            Lyr::Needs => ("Add its artist, or a link to it, first", true),
        };
        Some((e.t.clone(), e.title.clone(), e.artist.clone(), e.link.clone(), words, dim))
    }

    /// Over the rest, each frame (screen.rs): what the threads said taken in; the editor's box, if it's open.
    pub fn own_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        self.own_take();
        self.own_box(ui, c, acts);
    }

    /// What the threads said, taken in (the phone: no frame draws the box, this alone is asked).
    pub(crate) fn own_take(&mut self) {
        let said: Vec<Done> = std::mem::take(&mut *DONE.lock().unwrap_or_else(|e| e.into_inner()));
        for d in said {
            match d {
                Done::Closed => self.own.picking = false,
                Done::Songs(list, tracks) => {
                    let mut tracks = tracks;
                    tracks.iter_mut().for_each(|t| self.own_apply(t));
                    let n = tracks.len();
                    match (n, self.lib.add(&list, &tracks)) {
                        (_, Some((new, name))) if new > 0 => {
                            self.keep_lib();
                            self.say(format!("Added {new} song{} to {name}", if new == 1 { "" } else { "s" }));
                            self.note(format!("own added {new} of {n} to {name}"));
                        }
                        (0, Some((_, name))) => {
                            self.say(format!("No song files there to add to {name}"));
                            self.note("own added 0".into());
                        }
                        (_, Some((_, name))) => {
                            self.say(format!("Already in {name}"));
                            self.note(format!("own added 0 of {n} (already in)"));
                        }
                        _ => self.note(format!("own no playlist {list}")),
                    }
                }
                Done::Cover(id, ok) => {
                    if ok {
                        self.own_refresh(&id, false);
                        self.note(format!("own cover kept {id}"));
                    } else {
                        self.say("That picture couldn't be opened");
                        self.note("own cover unreadable".into());
                    }
                }
                Done::Link(id, link, r) => match r {
                    Ok((artist, title)) => {
                        let mut e = self.own_map().get(&id).cloned().unwrap_or_else(|| json!({}));
                        if e["link"].as_str().is_none_or(|l| l == link) {
                            e["link"] = json!(link);
                            e["by"] = json!([artist, title]);
                            self.own_put(&id, Some(e));
                            self.note(format!("own link read {title} | {artist}"));
                            self.say(format!("Link read: {title} by {artist}"));
                            self.own_refresh(&id, true);
                        }
                    }
                    Err(m) => {
                        self.note(format!("own link unread {m}"));
                        self.say("Couldn't read that link");
                    }
                },
                Done::Lyrics(id, r) => {
                    if let Some(e) = self.own.edit.as_mut().filter(|e| e.t.id == id) {
                        e.lyr = r;
                    }
                    self.note(format!("own lyrics {r:?} {id}"));
                    if r == Lyr::Saved {
                        self.own_refresh(&id, true);
                    }
                }
            }
        }
    }

    fn own_box(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let Some(mut e) = self.own.edit.take() else {
            c.ctx.data_mut(|d| d.remove::<f64>(egui::Id::unique("own-at")));
            return;
        };
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        // (it fades in as the name box does, .4 s, CSS's ease)
        let t = self.t;
        let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(egui::Id::unique("own-at"), || t));
        let k = if !crate::cursor::motion() { 1. } else { crate::island::bez(crate::island::EASE, ((t - since) / 0.4).clamp(0., 1.) as f32) };
        let mut p = c.p.clone();
        p.multiply_opacity(k);
        let ui = &mut self.kbd_modal(ui, "own");
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("own-behind"), Sense::CLICK | Sense::DRAG);
        // ---------- the box: 560 wide at most, its 1 px border and 29 in from it ----------
        let pad = 29.;
        let bw = (w - 32.).min(560.);
        let (cov, gap) = (112., 24.);
        let bh = pad + 16.8 + 18. + cov + 8. + 28.8 + 16. + 14. + 32. + 20. + 38.8 + 24. + 38.8 + pad;
        let r = Rect::from_min_size(pos2((w - bw) * 0.5, ((h - bh) * 0.3).max(14.)), vec2(bw, bh));
        if !crate::themes::look::frost(c, &p, r, 22., 1.) {
            shadow(&p, r, 22., 40., 120., 0.7);
            p.rect_filled(r, 22., th.bg);
            p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        lbl("Edit song", th.a).paint(&p, pos2(r.left() + pad, r.top() + pad + 8.4), Align2::LEFT_CENTER);
        let y0 = r.top() + pad + 16.8 + 18.;
        // the cover: the song's now (kept one, or the file's own), the quiet fill when it has none
        let mut room = 1;
        let pic = crate::screen::cover(&mut self.covers, &ctx, &e.t, &mut room);
        let cr = Rect::from_min_size(pos2(r.left() + pad, y0), vec2(cov, cov));
        shadow(&p, cr, 8., 10., 24., 0.5);
        crate::screen::cover_at(&p, &th, cr, 8., pic);
        // its fields, right of it: a small label over each, a line under it in the mood's colour while it has the keys
        let fx = cr.right() + gap;
        let fw = r.right() - pad - fx;
        let font = egui::FontId::new(20., egui::FontFamily::Name("serif-i".into()));
        let mut entered = false;
        let fid = |n: &str| egui::Id::unique(("own-field", n));
        let mut field = |ui: &mut egui::Ui, label: &str, hint: &str, y: f32, x: f32, wd: f32, val: &mut String, n: &str, limit: usize| {
            lbl(label, th.ink(0.5)).paint(&p, pos2(x, y + 6.), Align2::LEFT_CENTER);
            let at = Rect::from_min_size(pos2(x, y + 16.), vec2(wd, 26.));
            let id = fid(n);
            let lit = ctx.memory(|m| m.has_focus(id));
            p.hline(at.x_range(), at.bottom() + 5.5, Stroke::new(1., if lit { th.a } else { th.ink(0.25) }));
            let typed = ui
                .scope(|ui| {
                    field_look(ui, &th);
                    ui.put(
                        at,
                        egui::TextEdit::singleline(val)
                            .id(id)
                            .font(font.clone())
                            .text_color(th.ink)
                            .char_limit(limit)
                            .frame(egui::Frame::NONE)
                            .margin(egui::Margin::ZERO)
                            .hint_text(egui::RichText::new(hint).font(font.clone()).color(th.ink(0.3))),
                    )
                })
                .inner;
            if typed.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                entered = true;
            }
        };
        if e.fresh {
            // (just opened: the keys are its first field's, its words selected: typing replaces them)
            e.fresh = false;
            let id = fid("title");
            ctx.memory_mut(|m| m.request_focus(id));
            let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(e.title.chars().count()))));
            st.store(&ctx, id);
        }
        field(ui, "Title", "Its name", y0, fx, fw, &mut e.title, "title", 120);
        field(ui, "Artist", "Who made it", y0 + 56., fx, fw, &mut e.artist, "artist", 120);
        // the cover's two links, under the fields
        let ly = y0 + cov + 16.;
        let a = link(ui, &p, "own-cover", pos2(fx, ly), "Choose cover…", th.ink);
        let cw = lbl("Choose cover…", th.ink).css_width(&p);
        let b = link(ui, &p, "own-nocover", pos2(fx + cw + 24., ly), "Remove cover", th.ink(0.6));
        if a.clicked() {
            acts.push(crate::Act::Own(Act::Cover));
        }
        if b.clicked() {
            acts.push(crate::Act::Own(Act::NoCover));
        }
        // the song's link, under them all
        let ky = y0 + cov + 8. + 28.8 + 16.;
        field(ui, "A link to this song", "Paste it: the app finds its lyrics by it", ky, r.left() + pad, bw - 2. * pad, &mut e.link, "link", 300);
        // Save lyrics, and what became of it
        let sy = ky + 14. + 32. + 20.;
        let lw = lbl("Save lyrics", th.a).w(500.).css_width(&p) + 32. + 23.;
        let sr = Rect::from_min_size(pos2(r.left() + pad, sy), vec2(lw, 36.8));
        let sh = ui::hit(ui, "own-lyrics", sr, "Save lyrics");
        self.ghost(&p, &th, sr, Some(&icons::DOWN), "Save lyrics");
        let (words, dim) = match e.lyr {
            Lyr::Idle => ("Kept with the song, offline too", true),
            Lyr::Looking => ("Looking for them…", true),
            Lyr::Saved => ("Saved with this song", false),
            Lyr::Missing => ("No lyrics found for it", true),
            Lyr::Offline => ("No internet to look on", true),
            Lyr::Needs => ("Add its artist, or a link to it, first", true),
        };
        if e.lyr == Lyr::Looking {
            ctx.request_repaint();
        }
        lbl(words, if dim { th.ink(0.5) } else { th.a }).max(r.right() - pad - sr.right() - 16.).paint(&p, pos2(sr.right() + 16., sr.center().y), Align2::LEFT_CENTER);
        if sh.clicked() {
            acts.push(crate::Act::Own(Act::Lyrics));
        }
        // its buttons, from the right: Save, Cancel
        let ok = lbl("Save", th.bg).w(500.);
        let okr = Rect::from_min_size(pos2(r.right() - pad - ok.css_width(&p) - 40., r.bottom() - pad - 38.8), vec2(ok.css_width(&p) + 40., 38.8));
        let cw = lbl("Cancel", th.ink).width(&p);
        let cancel = link(ui, &p, "own-cancel", pos2(okr.left() - 24. - cw, okr.center().y), "Cancel", th.ink);
        let okh = ui::hit(ui, "own-ok", okr, "Save");
        p.rect_filled(okr, 999., th.a);
        ok.paint(&p, okr.center(), Align2::CENTER_CENTER);
        self.own.edit = Some(e);
        let _ = txt; // (the page's serif face is the fields' own font above)
        let _ = Fam::SerifI;
        if cancel.clicked() {
            acts.push(crate::Act::Own(Act::Done(false)));
        } else if okh.clicked() || entered {
            acts.push(crate::Act::Own(Act::Done(true)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_is_kept_small_and_only_a_picture_is() {
        // (a song's cover: a picture made small, as the Cover view keeps one; not a picture, nothing)
        assert!(song_file(Path::new("a.MP3")) && song_file(Path::new("x.flac")));
        assert!(!song_file(Path::new("notes.txt")) && !song_file(Path::new("cover.png")));
        assert!(kinds().starts_with("*.mp3;") && !kinds().contains(".."));
        assert!(!keep_cover("file:C:/x.mp3", Path::new("no-such-picture.png")));
    }
}
