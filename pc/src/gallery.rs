// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Gallery (the user's word, 20 Dec: backgrounds, island pictures and videos and whole themes they put up in their own
//! GitHub repo, NFG, for anyone to take straight from the app). The repo's list is one request to GitHub's API (its
//! tree, kept for ten minutes: GitHub allows sixty an hour), each file from raw.githubusercontent.com, one over 100 MB
//! from the repo's releases on github.com (with_big) — no other host, nothing of the user's sent. A file taken is kept
//! in the profile's gallery/ folder only when it came whole, at the
//! size the list says, and reads as what it should be; then it's used exactly as one chosen by hand would be (Pictures'
//! Choose…, Island picture's or video's Choose, a share code's Add and use). Its folders, as the repo's README says:
//! app-backgrounds/images, app-backgrounds/videos, dynamic-island/images, dynamic-island/videos, themes (a .txt holding
//! a share code), fonts (a .ttf, .otf or .woff2, its licence beside it as "<name>.license.txt" when there is one —
//! which fonts is the user's own choice, their word of 20 Dec), emoji (emoji fonts, kept as fonts are); a name is its file's
//! name without the kind; "<name>.preview.<jpg|png|webp>" beside it, its picture.

use crate::screen::Cx;
use crate::ui::fade;
use crate::App;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, Stroke, StrokeKind};
use eframe::epaint::text::{FontData, FontInsert, FontProvider};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

const TREE: &str = "https://api.github.com/repos/volodya-rua/NFG/git/trees/main?recursive=1";
const RAW: &str = "https://raw.githubusercontent.com/volodya-rua/NFG/main/";
const BIG: &str = "https://github.com/volodya-rua/NFG/releases/download/big-files/"; // (its files over 100 MB: with_big)
pub const FOLDERS: [&str; 7] = ["app-backgrounds/images", "app-backgrounds/videos", "dynamic-island/images", "dynamic-island/videos", "themes", "fonts", "emoji"];
const TABS: [(&str, &[usize]); 5] = [("Backgrounds", &[0, 1]), ("Island", &[2, 3]), ("Themes", &[4]), ("Fonts", &[5]), ("Emoji", &[6])];
const EMOJI: &str = "\u{1f600}\u{1f3b5}\u{1f525}\u{1f49c}\u{1f319}\u{1f3a7}\u{1f30a}\u{1f680}\u{2728}\u{1f60d}"; // (an emoji font's card: the first five of these it draws)
const FONTS: &[&str] = &["ttf", "otf", "woff2"];
const SAMPLE_MOST: u64 = 3 << 20; // (a font smaller than this fetched for its card's sample as the tab opens; bigger, on a tap)
const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "avif"];
const VIDEOS: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv"];
const MOST: u64 = 2 << 30; // (a file bigger than this is never taken: GitHub keeps none)
pub const ROW: &str = "Gallery"; // (its row in the mood menu, under Background)
const PICS: &str = "netherflow.gallerypics"; // (background pictures taken: "<path in the repo>\t<Pictures' copy>" a line)

/// One thing in the repo: its folder (FOLDERS), name, path there, size, and its preview's path.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub folder: usize,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub preview: Option<String>,
    pub license: Option<String>, // (a font's licence beside it: its path)
    pub big: Option<String>,     // (over 100 MB: its name among the repo's releases)
}

impl Item {
    fn video(&self) -> bool {
        self.folder == 1 || self.folder == 3
    }

    fn font(&self) -> bool {
        self.folder >= 5 // (a font for the lyrics, or an emoji font)
    }

    // a font over 100 MB with its picture beside it: its card shows that, never all of it read (250 MB) for a sample
    fn pictured(&self) -> bool {
        self.big.is_some() && self.preview.is_some()
    }

    // where it's downloaded from
    fn address(&self) -> String {
        self.big.as_ref().map_or_else(|| raw(&self.path), |b| format!("{BIG}{b}"))
    }
}

/// GitHub's list with each file over 100 MB in it as itself. Git takes none that big, so its folder has "<its name>.big"
/// in its place (the user's Uploader puts it there): a line saying where it is among the repo's releases, then its size
/// in bytes. One in the list of last time (`was`), its sum the same, isn't read again; the others eight side by side.
fn with_big(list: String, was: &str) -> String {
    let read = |t: &str| serde_json::from_str::<serde_json::Value>(t).unwrap_or_default();
    let (mut v, was) = (read(&list), read(was));
    let known: HashMap<(&str, &str), &serde_json::Value> = was["tree"].as_array().into_iter().flatten().filter(|e| e["big"].is_string()).filter_map(|e| Some(((e["path"].as_str()?, e["sha"].as_str()?), e))).collect();
    let mut new = Vec::new();
    for e in v.get_mut("tree").and_then(|t| t.as_array_mut()).into_iter().flatten() {
        let Some(path) = e["path"].as_str().and_then(|p| p.strip_suffix(".big")).map(String::from) else { continue };
        match known.get(&(&path, e["sha"].as_str().unwrap_or(""))) {
            Some(k) => *e = (*k).clone(),
            None => new.push((path, e)),
        }
    }
    for some in new.chunks_mut(8) {
        std::thread::scope(|s| {
            for (path, e) in some {
                s.spawn(move || {
                    let text = crate::net::get(&raw(&format!("{path}.big")), &[("User-Agent", "NetherFlow")]);
                    if let Some((name, size)) = text.ok().and_then(|t| big_of(&t)) {
                        **e = serde_json::json!({ "path": path, "type": "blob", "size": size, "big": name, "sha": e["sha"] });
                    }
                });
            }
        });
    }
    v.to_string()
}

// a ".big" read: the file's name among the releases (letters, digits and dots only: nothing that could lead elsewhere)
// and its size
fn big_of(text: &str) -> Option<(String, u64)> {
    let mut l = text.lines();
    let name = l.next()?.trim().rsplit('/').next()?;
    let size = l.next()?.split_whitespace().next()?.parse().ok()?;
    (!name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')).then(|| (name.to_string(), size))
}

/// GitHub's tree (its JSON) read into the things in the four folders and themes: READMEs, previews and kinds not
/// theirs left out, each preview paired with its own.
pub fn parse(json: &str) -> Vec<Item> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let blobs: Vec<(&str, u64, Option<&str>)> = v["tree"].as_array().into_iter().flatten().filter(|e| e["type"] == "blob").filter_map(|e| Some((e["path"].as_str()?, e["size"].as_u64().unwrap_or(0), e["big"].as_str()))).collect();
    let mut items: Vec<Item> = blobs
        .iter()
        .filter_map(|&(p, size, big)| {
            let (dir, file) = p.rsplit_once('/')?;
            let folder = FOLDERS.iter().position(|f| *f == dir)?;
            let (name, ext) = file.rsplit_once('.')?;
            let ext = ext.to_ascii_lowercase();
            let fits = match folder {
                0 | 2 => IMAGES.contains(&ext.as_str()),
                1 | 3 => VIDEOS.contains(&ext.as_str()),
                4 => ext == "txt",
                _ => FONTS.contains(&ext.as_str()),
            };
            // (a name Windows can't keep as a file — or one that could reach outside the gallery folder — left out)
            let bad = file.chars().any(|c| c.is_control() || "\\:*?\"<>|".contains(c)) || file.ends_with([' ', '.']) || name.starts_with('.');
            // (a font's licence, when one is beside it. Every font listed, those named as the user's own faces are too —
            // "ui-…", "Emoji" —: kept under another name, never in their place: fonts.rs's add)
            let license = Some(format!("{dir}/{name}.license.txt")).filter(|l| blobs.iter().any(|(q, ..)| q == l));
            if name.is_empty() || name.ends_with(".preview") || !fits || bad {
                return None;
            }
            let head = format!("{dir}/{name}.preview.");
            let preview = blobs.iter().find(|(q, ..)| q.strip_prefix(&head).is_some_and(|e| ["jpg", "jpeg", "png", "webp"].contains(&e.to_ascii_lowercase().as_str()))).map(|(q, ..)| q.to_string());
            Some(Item { folder, name: name.to_string(), path: p.to_string(), size, preview, license, big: big.map(String::from) })
        })
        .collect();
    items.sort_by_key(|i| (i.folder, i.name.to_lowercase()));
    items
}

/// A file's address on raw.githubusercontent.com: each part of its path as a word of an address.
fn raw(path: &str) -> String {
    RAW.to_string() + &path.split('/').map(crate::net::enc).collect::<Vec<_>>().join("/")
}

/// A size as people read it.
fn size_of(n: u64) -> String {
    match n {
        n if n >= 1 << 30 => format!("{:.1} GB", n as f64 / (1 << 30) as f64),
        n if n >= 1 << 20 => format!("{:.1} MB", n as f64 / (1 << 20) as f64),
        n => format!("{} KB", (n >> 10).max(1)),
    }
}

/// A font file's bytes as egui reads them (a .woff2 unpacked), if they read as a font.
fn font_bytes<'a>(b: &'a [u8], path: &str) -> Option<Cow<'a, [u8]>> {
    let v = if path.to_ascii_lowercase().ends_with(".woff2") { Cow::Owned(crate::fonts::woff2(b).ok()?) } else { Cow::Borrowed(b) };
    skrifa::FontRef::new(&v).ok()?;
    Some(v)
}

// The Fonts and Emoji tabs' samples: each font's own face, as a family "gal:<its path>" egui finds as it's first drawn —
// given to egui once (one rebuild of its fonts, as a tab first opens), each face added here as it's read; an emoji font's
// with the emoji it draws (none: its card says so) and whether they're pictures (in colour) or outlines (in the ink)
static SAMPLES: Mutex<Vec<(String, FontData, String, bool)>> = Mutex::new(Vec::new());
// fonts fetched or kept here that won't read as a font (their cards say so)
const NOT_WHAT: &str = "it wasn't what it should be";
static UNREADABLE: Mutex<Vec<String>> = Mutex::new(Vec::new());
static SAMPLED: AtomicBool = AtomicBool::new(false);
struct Samples;

impl FontProvider for Samples {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let FontFamily::Name(n) = family else { return Vec::new() };
        let Some(p) = n.strip_prefix("gal:") else { return Vec::new() };
        let s = SAMPLES.lock().unwrap_or_else(|e| e.into_inner());
        s.iter().filter(|(q, ..)| q == p).map(|(q, d, ..)| FontInsert { name: format!("gal:{q}"), data: d.clone(), families: Vec::new() }).collect()
    }
}

// a font read for its sample: its emoji row ("" for a font for the lyrics, or an emoji font that draws none), in colour
fn sampled(path: &str) -> Option<(String, bool)> {
    SAMPLES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(q, ..)| q == path).map(|s| (s.2.clone(), s.3))
}

fn unreadable(path: &str) -> bool {
    UNREADABLE.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|q| q == path)
}

// the emoji of EMOJI a font draws, five at most, and whether any is a picture (colour): each must have a picture of its
// own or an outline that isn't empty (an SVG one, or an empty glyph, egui can't draw)
fn emoji_row(b: &[u8]) -> (String, bool) {
    use skrifa::MetadataProvider;
    let Ok(f) = skrifa::FontRef::new(b) else { return (String::new(), false) };
    let size = skrifa::instance::Size::unscaled();
    let m = f.glyph_metrics(size, skrifa::instance::LocationRef::default());
    let (cg, bm) = (f.color_glyphs(), f.bitmap_strikes());
    let pic = |g| cg.get(g).is_some() || bm.glyph_for_size(size, g).is_some();
    let drawn = |g| pic(g) || m.bounds(g).is_some_and(|b| b.x_max > b.x_min && b.y_max > b.y_min);
    let gs: Vec<_> = EMOJI.chars().filter_map(|c| f.charmap().map(c).filter(|&g| drawn(g)).map(|g| (c, g))).take(5).collect();
    (gs.iter().map(|p| p.0).collect(), gs.iter().any(|p| pic(p.1)))
}

pub enum Msg {
    Listed(Result<String, String>),
    Licence(String, Result<String, String>),
    Got(String, Result<PathBuf, String>), // (a path in the repo: its file kept here, or why not)
    Thumb(String, Option<egui::ColorImage>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open(usize),
    Get(String), // (by its path in the repo: downloaded if it must be, then used; while downloading, stopped)
    Del(String), // (by its path: its file here deleted, unless it's in use)
    Licence(String), // (a font's licence shown, by the font's path)
    Sample(String), // (a font's card tapped: fetched and kept for its sample only, never used)
    Close,
}

struct Job {
    done: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    quiet: bool, // (a font fetched for its sample: kept, not used)
}

/// What the phone's sheet shows of the Gallery (gallery_shown).
pub(crate) struct Shown {
    pub tab: usize,
    pub tabs: Vec<&'static str>,
    pub empty: Option<(&'static str, String)>,
    pub cards: Vec<ShownCard>,
    pub licence: Option<(String, Option<String>)>,
}

/// One card: what it is, its size, whether it's kept here, how far it's coming (0..1), its picture's address.
pub(crate) struct ShownCard {
    pub path: String,
    pub name: String,
    pub what: &'static str,
    pub size: String,
    pub has: bool,
    pub busy: Option<f32>,
    pub pic: Option<String>,
    pub font: bool,
    pub licence: bool,
    pub bad: bool,
}

#[derive(Default)]
pub struct State {
    tab: Option<usize>,
    since: f64,
    items: Vec<Item>,
    got: Option<f64>, // (when the list came: kept ten minutes)
    asking: bool,
    offline: bool,
    jobs: HashMap<String, Job>,
    thumbs: HashMap<String, Option<egui::TextureHandle>>,
    pending: usize,      // (cards' pictures being fetched now: four at most)
    pic: Option<String>, // (a background picture being added to Pictures: its path in the repo, till Pictures says its copy)
    did: String,
    samples: HashSet<String>,                     // (fonts whose sample was asked for)
    licence: Option<(String, Option<String>)>,    // (the licence shown: its font's name, its text once come)
    licences: HashMap<String, String>,            // (licences read, by their font's path)
}

impl App {
    fn gallery_dir(&self) -> Option<PathBuf> {
        self.store.dir().map(|d| d.join("gallery"))
    }

    // where an item is kept here
    fn gallery_file(&self, it: &Item) -> Option<PathBuf> {
        self.gallery_dir().map(|d| d.join(it.path.replace('/', "~")))
    }

    fn gallery_has(&self, it: &Item) -> bool {
        self.gallery_file(it).and_then(|f| f.metadata().ok()).is_some_and(|m| m.len() == it.size)
    }

    /// Gallery opened at a tab (0 backgrounds, 1 the island, 2 themes, 3 fonts, 4 emoji): the list asked for if it's older than ten minutes.
    pub(crate) fn gallery_open(&mut self, tab: usize) {
        if self.gallery.jobs.is_empty() {
            // (what a download left when the app was closed on it: up to 2 GB)
            for f in self.gallery_dir().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "part")) {
                let _ = std::fs::remove_file(f);
            }
        }
        let g = &mut self.gallery;
        (g.tab, g.since) = (Some(tab.min(TABS.len() - 1)), self.t);
        if g.asking || g.got.is_some_and(|at| self.t - at < 600.) {
            return;
        }
        g.asking = true;
        // (the list of last time shows at once, while today's comes)
        let was = self.store.dir().and_then(|d| std::fs::read_to_string(d.join("gallery").join("tree.json")).ok()).unwrap_or_default();
        if g.items.is_empty() && !crate::net::offline() {
            g.items = parse(&was);
        }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = crate::net::get(TREE, &[("User-Agent", "NetherFlow"), ("Accept", "application/vnd.github+json")]);
            let r = r.and_then(|t| if t.contains("\"tree\"") { Ok(with_big(t, &was)) } else { Err("no list".into()) });
            let _ = tx.send(crate::Msg::Gallery(Msg::Listed(r)));
            ctx.request_repaint();
        });
    }

    pub fn gallery_msg(&mut self, m: Msg) {
        match m {
            Msg::Listed(r) => {
                let g = &mut self.gallery;
                g.asking = false;
                let saved = self.store.dir().map(|d| d.join("gallery").join("tree.json"));
                match r {
                    Ok(t) => {
                        (g.items, g.got, g.offline) = (parse(&t), Some(self.t), false);
                        if let Some(f) = saved {
                            let _ = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(f, t));
                        }
                    }
                    Err(e) => {
                        // (offline: what's kept here still listed, from the list last seen)
                        let items = saved.and_then(|f| std::fs::read_to_string(f).ok()).map(|t| parse(&t)).unwrap_or_default();
                        self.gallery.items = items.into_iter().filter(|it| self.gallery_has(it)).collect();
                        self.gallery.offline = true;
                        self.note(format!("gallery list: {e}"));
                    }
                }
                self.gallery.did = format!("listed {}", self.gallery.items.len());
            }
            Msg::Licence(path, r) => {
                let r_ok = r.is_ok();
                let text = r.unwrap_or_else(|e| format!("The licence couldn't be read ({e})."));
                if let Some((name, t @ None)) = &mut self.gallery.licence {
                    if self.gallery.items.iter().any(|i| i.path == path && i.name == *name) {
                        *t = Some(text.clone());
                    }
                }
                if r_ok {
                    self.gallery.licences.insert(path, text); // (a failed read asked again next time)
                }
            }
            Msg::Got(path, r) => {
                let quiet = self.gallery.jobs.remove(&path).is_some_and(|j| j.quiet);
                let it = self.gallery.items.iter().find(|i| i.path == path).cloned();
                match (r, it) {
                    (Ok(_), Some(it)) if quiet => self.gallery.did = format!("sample {}", it.name),
                    (Ok(f), Some(it)) => {
                        self.gallery.did = format!("got {}", it.name);
                        self.gallery_use(&it, f);
                    }
                    (Err(e), _) if e == "stopped" => self.gallery.did = format!("stopped {path}"),
                    (Err(e), _) if quiet => {
                        // (nobody asked: no toast; one that came whole but isn't a font: its card says so)
                        if e == NOT_WHAT {
                            UNREADABLE.lock().unwrap_or_else(|e| e.into_inner()).push(path.clone());
                        }
                        self.gallery.did = format!("failed {path}: {e}");
                    }
                    (Err(e), _) => {
                        self.gallery.did = format!("failed {path}: {e}");
                        self.say(format!("Gallery: that couldn't be downloaded ({e})"));
                    }
                    _ => {}
                }
            }
            Msg::Thumb(path, img) => {
                self.gallery.pending -= 1;
                let tex = img.map(|im| self.ctx.load_texture(format!("gallery-{path}"), im, egui::TextureOptions::LINEAR));
                self.gallery.thumbs.insert(path, tex);
            }
        }
    }

    // a kept file used as one chosen by hand would be
    fn gallery_use(&mut self, it: &Item, f: PathBuf) {
        let ctx = self.ctx.clone();
        match it.folder {
            0 => {
                // (taken before: the copy Pictures kept of it shown again, never a second copy)
                let copy = self.store.get(PICS).lines().find_map(|l| l.split_once('\t').filter(|(a, _)| *a == it.path).map(|(_, b)| PathBuf::from(b)));
                if !copy.is_some_and(|c| self.pictures_show(&c)) {
                    self.gallery.pic = Some(it.path.clone());
                    self.pictures_add(vec![f]);
                }
                self.set(&ctx, "Background", "Pictures".into());
                self.note(format!("gallery set background picture {}", it.name));
            }
            1 => {
                // (Your video, from this file: played as a link's video is — extreme/mv.rs)
                self.store.set(crate::extreme::mv::OWN_KEY, f.to_string_lossy().into_owned());
                self.set(&ctx, "Background", crate::extreme::mv::OWN.into());
                self.note(format!("gallery set background video {}", it.name));
            }
            2 | 3 => {
                self.gallery.tab = None; // (the island's editor opens over the app, as Choose's does: not under the Gallery)
                self.island_pick(Some(f), it.folder == 3);
                self.note(format!("gallery set island {} {}", if it.folder == 3 { "video" } else { "picture" }, it.name));
            }
            4 => {
                let code = std::fs::read_to_string(&f).unwrap_or_default();
                self.presets_import(&ctx, code.trim());
                self.note(format!("gallery imported theme {}", it.name));
            }
            5 => {
                // (a font for the lyrics: kept in the profile's fonts folder as a font chosen by hand is — one named as
                // the user's own faces are under another name —, then picked as Settings' Lyrics font would pick it: fonts.rs)
                let file = it.path.rsplit('/').next().unwrap_or_default();
                match crate::fonts::add(&f, file) {
                    Ok(own) => {
                        let on = self.fonts_set(&ctx, "Lyrics font", &own);
                        self.note(format!("gallery font kept {} | lyrics font set {on}", own.trim_start_matches("own:")));
                    }
                    Err(e) => self.say(format!("Gallery: that font couldn't be kept ({e})")),
                }
            }
            _ => {
                // (an emoji font: kept in the profile's fonts/emoji folder — the same file there: that one; another of its
                // name: a free name —, then the app's emoji: fonts.rs)
                let file = it.path.rsplit('/').next().unwrap_or_default();
                // (any font is the user's to pick, one with no emoji too — their word of 20 Dec: Windows' own draws what it
                // lacks; only a file that isn't a font is refused)
                if !mapped(&f).is_ok_and(|b| font_bytes(&b, file).is_some()) {
                    self.note(format!("gallery emoji refused {file}"));
                    return self.say("Gallery: that file isn't a font");
                }
                match self.store.dir().ok_or_else(|| "no profile".to_string()).and_then(|d| keep(&f, &d.join("fonts").join("emoji"), file)) {
                    Ok(name) => {
                        let on = self.emoji_set(&ctx, &format!("own:{name}"));
                        self.note(format!("gallery emoji kept {name} | emoji set {on}"));
                        if !on {
                            self.say("Gallery: the app couldn't use that font for its emoji");
                        }
                    }
                    Err(e) => self.say(format!("Gallery: that font couldn't be kept ({e})")),
                }
            }
        }
    }

    /// Pictures' copy of what it was given (pictures.rs, once kept): remembered for a background picture from here.
    pub(crate) fn gallery_kept(&mut self, copy: Option<&PathBuf>) {
        if let (Some(path), Some(c)) = (self.gallery.pic.take(), copy) {
            let mut v: Vec<String> = self.store.get(PICS).lines().filter(|l| !l.starts_with(&format!("{path}\t"))).map(String::from).collect();
            v.push(format!("{path}\t{}", c.to_string_lossy()));
            self.store.set(PICS, v.join("\n"));
        }
    }

    fn gallery_get(&mut self, path: &str) {
        let Some(it) = self.gallery.items.iter().find(|i| i.path == path).cloned() else {
            return self.note(format!("gallery: no {path:?}"));
        };
        if let Some(j) = self.gallery.jobs.get_mut(&it.path) {
            if j.quiet {
                return j.quiet = false; // (a sample's fetch, tapped: used once it's come)
            }
            return j.stop.store(true, Relaxed);
        }
        let Some(to) = self.gallery_file(&it) else { return };
        if self.gallery_has(&it) {
            return self.gallery_use(&it, to);
        }
        self.gallery_fetch(it, to, false);
    }

    // an item downloaded to `to`, then used (quiet: only kept, a font's sample)
    fn gallery_fetch(&mut self, it: Item, to: PathBuf, quiet: bool) {
        let (done, stop) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)));
        self.gallery.jobs.insert(it.path.clone(), Job { done: done.clone(), stop: stop.clone(), quiet });
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let part = PathBuf::from(format!("{}.part", to.display()));
            let r = save(&it.address(), &part, MOST.min(it.size), |n| {
                done.store(n, Relaxed);
                ctx.request_repaint();
                !stop.load(Relaxed)
            });
            let r = r.and_then(|b| {
                // (kept only whole, at the list's size, and reading as what it should be)
                let good = b.len() as u64 == it.size
                    && match it.folder {
                        0 | 2 => crate::edges::read_picture(&b).is_some(),
                        1 | 3 => b.get(4..8).is_some_and(|k| [b"ftyp", b"moov", b"wide", b"mdat", b"free"].iter().any(|m| k == *m)) || b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]),
                        4 => crate::presets::read(String::from_utf8_lossy(&b).trim()).is_ok(),
                        _ => font_bytes(&b, &it.path).is_some(),
                    };
                drop(b); // (let go of: Windows renames no file that's mapped)
                if !good {
                    return Err(NOT_WHAT.to_string());
                }
                std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
                Ok(to)
            });
            if r.is_err() {
                let _ = std::fs::remove_file(&part);
            }
            let _ = tx.send(crate::Msg::Gallery(Msg::Got(it.path, r)));
            ctx.request_repaint();
        });
    }

    pub fn gallery_act(&mut self, a: Act) {
        match a {
            Act::Open(t) => self.gallery_open(t),
            Act::Get(n) => self.gallery_get(&n),
            Act::Del(path) => {
                let Some(it) = self.gallery.items.iter().find(|i| i.path == path).cloned() else { return };
                let Some(f) = self.gallery_file(&it) else { return };
                // (a video the island or Your video plays from right here: kept till another is picked)
                if ["netherflow.islandvid", crate::extreme::mv::OWN_KEY].iter().any(|k| std::path::Path::new(self.store.get(k)) == f) {
                    self.gallery.did = format!("in use {}", it.name);
                    return self.say(format!("\u{201c}{}\u{201d} is playing now: pick another first to delete it", it.name));
                }
                match std::fs::remove_file(&f) {
                    Ok(()) => self.gallery.did = format!("deleted {}", it.name),
                    Err(e) => self.say(format!("Gallery: that couldn't be deleted ({e})")),
                }
            }
            Act::Licence(path) => {
                let Some(it) = self.gallery.items.iter().find(|i| i.path == path).cloned() else { return };
                let Some(lp) = it.license.clone() else { return };
                self.gallery.licence = Some((it.name.clone(), self.gallery.licences.get(&path).cloned()));
                if self.gallery.licence.as_ref().is_some_and(|l| l.1.is_none()) {
                    let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                    std::thread::spawn(move || {
                        let r = crate::net::fetch(&raw(&lp), 1 << 20, |_| true).map(|b| String::from_utf8_lossy(&b).trim().to_string());
                        let _ = tx.send(crate::Msg::Gallery(Msg::Licence(path, r)));
                        ctx.request_repaint();
                    });
                }
            }
            Act::Sample(path) => {
                let Some(it) = self.gallery.items.iter().find(|i| i.path == path).cloned() else { return };
                if let Some(to) = self.gallery_file(&it).filter(|_| !self.gallery_has(&it) && !self.gallery.jobs.contains_key(&path)) {
                    self.gallery.samples.insert(path);
                    self.gallery_fetch(it, to, true);
                }
            }
            Act::Close => self.gallery.tab = None,
        }
    }

    // a font card's sample face: its family once read — a kept file read now, one under 3 MB fetched (kept) first
    fn gallery_sample(&mut self, it: &Item) -> Option<(FontFamily, String, bool)> {
        if it.pictured() {
            return None;
        }
        if let Some((row, colour)) = sampled(&it.path) {
            return Some((FontFamily::Name(format!("gal:{}", it.path).into()), row, colour));
        }
        if self.gallery.jobs.contains_key(&it.path) {
            return None;
        }
        // (each asked for once: "read:<path>" a kept file being read, "<path>" a fetch for it)
        match self.gallery_file(it).filter(|_| self.gallery_has(it)) {
            Some(f) if self.gallery.samples.insert(format!("read:{}", it.path)) => {
                let (path, ctx, emoji) = (it.path.clone(), self.ctx.clone(), it.folder == 6);
                std::thread::spawn(move || {
                    if let Some(b) = std::fs::read(f).ok().and_then(|b| font_bytes(&b, &path).map(Cow::into_owned)) {
                        let (row, colour) = if emoji { emoji_row(&b) } else { (String::new(), false) };
                        SAMPLES.lock().unwrap_or_else(|e| e.into_inner()).push((path, FontData::from_owned(b), row, colour));
                    } else {
                        UNREADABLE.lock().unwrap_or_else(|e| e.into_inner()).push(path);
                    }
                    ctx.request_repaint();
                });
            }
            // (not from the last time's list: its size may be another by now, and the font taken for a broken one)
            None if !self.gallery.asking && it.size < SAMPLE_MOST && self.gallery.samples.insert(it.path.clone()) => {
                if let Some(to) = self.gallery_file(it) {
                    self.gallery_fetch(it.clone(), to, true);
                }
            }
            _ => {}
        }
        None
    }

    /// The tests' presses: gallery:<tab>, galleryget:<name>, gallerydel:<name>, gallerylicence:<name>, gallerysample:<name> (a
    /// name in the tab open), galleryclose.
    pub fn gallery_named(&self, name: &str, arg: &str) -> Option<Act> {
        let path = || {
            let tab = self.gallery.tab.unwrap_or(0);
            self.gallery.items.iter().find(|i| i.name == arg && TABS[tab].1.contains(&i.folder)).map_or(arg.to_string(), |i| i.path.clone())
        };
        Some(match name {
            "gallery" => Act::Open(arg.parse().ok()?),
            "galleryget" => Act::Get(path()),
            "gallerydel" => Act::Del(path()),
            "gallerylicence" => Act::Licence(path()),
            "gallerysample" => Act::Sample(path()),
            "galleryclose" => Act::Close,
            _ => return None,
        })
    }

    pub fn gallery_log(&self) -> Vec<String> {
        let g = &self.gallery;
        let kept = g.items.iter().filter(|i| self.gallery_has(i)).count();
        let fonts: Vec<&str> = g.items.iter().filter(|i| i.folder == 5).map(|i| i.name.as_str()).collect();
        let samples = g.items.iter().filter(|i| sampled(&i.path).is_some()).count();
        // (each emoji font: how many emoji its card draws, "-" not read yet, "x" not a font)
        let count = |i: &Item| if unreadable(&i.path) { "x".into() } else { sampled(&i.path).map_or("-".into(), |r| r.0.chars().count().to_string()) };
        let emoji: Vec<String> = g.items.iter().filter(|i| i.folder == 6).map(|i| format!("{} {}", i.name, count(i))).collect();
        let lic = g.licence.as_ref().map_or("-".to_string(), |(n, t)| format!("{n} {}", t.as_deref().map_or(0, str::len)));
        vec![
            format!("   gallery tab {:?} | items {} | kept {kept} | loading {} | offline {} | jobs {} | did {}", g.tab, g.items.len(), g.asking, g.offline, g.jobs.len(), if g.did.is_empty() { "-" } else { &g.did }),
            format!("   gallery fonts {} | samples {samples} | licence {lic}", if fonts.is_empty() { "-".to_string() } else { fonts.join(", ") }),
            format!("   gallery emoji {}", if emoji.is_empty() { "-".to_string() } else { emoji.join(", ") }),
        ]
    }

    // a card's picture: its preview (kept on disk once fetched), or an image itself, or a downloaded video's first clear
    // frame — read from here when it can be, else fetched once its card shows, four at a time; offline, what's kept here
    fn gallery_thumb(&mut self, it: &Item) -> Option<egui::TextureHandle> {
        let kept = self.gallery_file(it).filter(|_| self.gallery_has(it));
        let src = it.preview.clone().or_else(|| match (it.video(), &kept) {
            (false, _) if it.folder < 4 => Some(it.path.clone()),
            (true, Some(_)) => Some(format!("still:{}", it.path)),
            _ => None,
        })?;
        if let Some(t) = self.gallery.thumbs.get(&src) {
            return t.clone();
        }
        if self.gallery.pending >= 4 {
            return None; // (asked for on a later frame)
        }
        self.gallery.pending += 1;
        self.gallery.thumbs.insert(src.clone(), None);
        let cache = it.preview.as_ref().and_then(|p| self.gallery_dir().map(|d| d.join("previews").join(p.replace('/', "~"))));
        let (vid, src2, tx, ctx) = (it.video(), src.clone(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let here = |f: &Option<PathBuf>| f.as_ref().and_then(|f| std::fs::read(f).ok());
            let fetched = || {
                if src2.starts_with("still:") {
                    return None; // (a downloaded video's frame: nothing to fetch)
                }
                let b = crate::net::fetch(&raw(&src2), 32 << 20, |_| true).ok()?;
                if let Some(c) = &cache {
                    let _ = std::fs::create_dir_all(c.parent().unwrap()).and_then(|_| std::fs::write(c, &b));
                }
                Some(b)
            };
            let pic = |b: Vec<u8>| crate::edges::read_picture(&b);
            let mut im = here(&cache).or_else(|| if vid { None } else { here(&kept).filter(|_| cache.is_none()) }).or_else(fetched).and_then(pic);
            if im.is_none() && !vid {
                im = here(&kept).and_then(pic);
            }
            #[cfg(windows)]
            if im.is_none() && vid {
                im = kept.and_then(|f| crate::island::video::still(&f.to_string_lossy()).ok());
            }
            let img = im.map(|im| {
                let im = im.resize_to_fill(640, 400, image::imageops::FilterType::Triangle).to_rgba8();
                egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im)
            });
            let _ = tx.send(crate::Msg::Gallery(Msg::Thumb(src, img)));
            ctx.request_repaint();
        });
        None
    }

    /// The Gallery, over everything: its tabs, a grid of cards (picture, name, size), a ring while one downloads.
    /// What the phone's sheet shows: the tab open, the tabs, why there's nothing, the cards of the tab, a licence open.
    pub(crate) fn gallery_shown(&self) -> Option<Shown> {
        let tab = self.gallery.tab?;
        let g = &self.gallery;
        let cards: Vec<ShownCard> = g
            .items
            .iter()
            .filter(|i| TABS[tab].1.contains(&i.folder))
            .map(|it| ShownCard {
                path: it.path.clone(),
                name: it.name.clone(),
                what: match it.folder {
                    1 | 3 => "Video",
                    4 => "Theme",
                    5 => "Font",
                    6 => "Emoji",
                    _ => "Picture",
                },
                size: size_of(it.size),
                has: self.gallery_has(it),
                busy: g.jobs.get(&it.path).filter(|j| !j.quiet).map(|j| (j.done.load(Relaxed) as f32 / it.size.max(1) as f32).clamp(0., 1.)),
                pic: it.preview.as_deref().or(if !it.video() && it.folder < 4 { Some(it.path.as_str()) } else { None }).map(raw),
                font: it.font(),
                licence: it.font() && it.license.is_some(),
                bad: it.font() && unreadable(&it.path),
            })
            .collect();
        let empty = cards.is_empty().then(|| {
            if g.asking {
                ("Looking\u{2026}", String::new())
            } else if g.offline {
                ("You're offline", "Your downloads show here. The rest when you're online.".to_string())
            } else {
                ("Nothing here yet", "New ones show up here as soon as they're added.".to_string())
            }
        });
        Some(Shown { tab, tabs: TABS.iter().map(|t| t.0).collect(), empty, cards, licence: g.licence.clone() })
    }

    /// Back on the Gallery: its licence first, then it.
    pub(crate) fn gallery_back(&mut self) -> bool {
        if self.gallery.tab.is_none() {
            return false;
        }
        if self.gallery.licence.take().is_none() {
            self.gallery.tab = None;
        }
        true
    }

    pub fn gallery_over(&mut self, ui: &mut egui::Ui, c: &Cx) {
        let Some(tab) = self.gallery.tab else { return };
        let ui = &mut self.kbd_modal(ui, "gallery");
        let ctx = c.ctx.clone();
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if self.gallery.licence.take().is_none() {
                self.gallery.tab = None;
            }
            return;
        }
        if tab >= 3 && !SAMPLED.swap(true, Relaxed) {
            ctx.add_font_provider(Arc::new(Samples)); // (the fonts' samples: egui's fonts rebuilt this once)
        }
        let k = if crate::cursor::motion() { crate::island::bez(crate::island::EASE, ((self.t - self.gallery.since) / 0.4).clamp(0., 1.) as f32) } else { 1. };
        if k < 1. || !self.gallery.jobs.is_empty() || self.gallery.asking {
            ctx.request_repaint();
        }
        let (bw, bh) = ((c.w - 80.).min(1180.), (c.h - 80.).min(780.));
        let (r, th) = self.dlg_box(ui, c, bw, bh);
        let p = ui.painter().with_clip_rect(r);
        let serif = |s: f32| FontId::new(s, egui::FontFamily::Name("serif-i".into()));
        p.text(r.left_top() + vec2(40., 34.), Align2::LEFT_TOP, "Gallery", serif(34.), fade(th.ink, k));
        // (the tabs, ' | ' between them; the one open in the mood's colour)
        let mut x = r.left() + 44.;
        for (i, (name, _)) in TABS.iter().enumerate() {
            if i > 0 {
                let g = p.text(pos2(x, r.top() + 92.), Align2::LEFT_TOP, " | ", FontId::proportional(15.), th.ink(0.3 * k));
                x = g.right();
            }
            let on = i == tab;
            let g = p.text(pos2(x, r.top() + 92.), Align2::LEFT_TOP, *name, FontId::proportional(15.), if on { fade(th.a, k) } else { th.ink(0.62 * k) });
            if ui.interact(g.expand(6.), egui::Id::unique(("gallery-tab", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.gallery.tab = Some(i);
            }
            x = g.right();
        }
        // (the close mark)
        let xr = Rect::from_center_size(pos2(r.right() - 40., r.top() + 50.), vec2(28., 28.));
        let hov = ui.interact(xr, egui::Id::unique("gallery-x"), Sense::click());
        let col = th.ink(if hov.hovered() { 0.9 } else { 0.5 } * k);
        for s in [-1., 1.] {
            p.line_segment([xr.center() + vec2(-7., -7. * s), xr.center() + vec2(7., 7. * s)], Stroke::new(1.4, col));
        }
        if hov.clicked() {
            self.gallery.tab = None;
        }
        let area = Rect::from_min_max(pos2(r.left() + 40., r.top() + 132.), pos2(r.right() - 40., r.bottom() - 28.));
        let items: Vec<Item> = self.gallery.items.iter().filter(|i| TABS[tab].1.contains(&i.folder)).cloned().collect();
        if items.is_empty() {
            let (big, small) = if self.gallery.asking {
                ("Looking\u{2026}", String::new())
            } else if self.gallery.offline {
                ("You're offline", "Your downloads show here. The rest when you're online.".to_string())
            } else {
                ("Nothing here yet", "New ones show up here as soon as they're added.".to_string())
            };
            p.text(area.center() - vec2(0., 14.), Align2::CENTER_CENTER, big, serif(28.), th.ink(0.8 * k));
            p.text(area.center() + vec2(0., 22.), Align2::CENTER_CENTER, small, FontId::proportional(14.), th.ink(0.45 * k));
            return;
        }
        let cols = ((area.width() + 20.) / 260.).floor().max(1.) as usize;
        let cw = (area.width() - 20. * (cols - 1) as f32) / cols as f32;
        let ch = cw * 0.625;
        let rowh = ch + 58.;
        let mut acts = Vec::new();
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let wheel = self.gallery.licence.is_none(); // (the licence open over the cards: the wheel is its, not theirs)
        egui::ScrollArea::vertical().id_salt("gallery-scroll").scroll_source(egui::scroll_area::ScrollSource { mouse_wheel: wheel, ..Default::default() }).show(&mut inner, |ui| {
            let rows = items.len().div_ceil(cols);
            let (all, _) = ui.allocate_exact_size(vec2(area.width(), rows as f32 * rowh), Sense::hover());
            let clip = ui.clip_rect();
            for (n, it) in items.iter().enumerate() {
                let at = all.left_top() + vec2((n % cols) as f32 * (cw + 20.), (n / cols) as f32 * rowh);
                let card = Rect::from_min_size(at, vec2(cw, ch));
                if !clip.intersects(card.expand2(vec2(0., 60.))) {
                    continue; // (off screen: no picture asked for)
                }
                let resp = ui.interact(card, egui::Id::unique(("gallery-card", &it.path)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                // (the pointer over the card, its Delete too: hovered() would say no over Delete, and it would blink)
                let over = resp.contains_pointer();
                let lift = ui.ctx().animate_bool(resp.id, over);
                let (at, card) = (card, card.translate(vec2(0., -3. * lift)));
                let pp = &crate::ui::whole(ui.painter(), at, card); // (lifted: whole, never cut at the list's top — ui.rs)
                let glass = crate::themes::look::piece(pp, card, 14., Color32::TRANSPARENT, lift, k);
                if !glass {
                    pp.rect_filled(card, 14., fade(th.ink, 0.06 * k));
                }
                let sample = if it.font() { self.gallery_sample(it) } else { None };
                if let Some((fam, row, colour)) = sample {
                    pp.rect_filled(card, 14., fade(th.b, 0.16 * k));
                    let cp = pp.with_clip_rect(card.shrink(12.));
                    if it.folder == 6 && row.is_empty() {
                        // (an emoji font none of whose emoji can be drawn here: said plainly, never a blank card)
                        cp.text(card.center() - vec2(0., 10.), Align2::CENTER_CENTER, &it.name, serif(26.), fade(th.ink, 0.7 * k));
                        cp.text(card.center() + vec2(0., 22.), Align2::CENTER_CENTER, "No emoji to show", FontId::proportional(13.), th.ink(0.5 * k));
                    } else if it.folder == 6 {
                        // (an emoji font: a row of emoji drawn in it, each in its own even place across the card)
                        let (size, n) = ((cw / 9.).clamp(24., 38.), row.chars().count() as f32);
                        let step = (card.width() * 0.84 / n).min(size * 1.7);
                        for (i, e) in row.chars().enumerate() {
                            let at = card.center() + vec2((i as f32 - (n - 1.) / 2.) * step, 0.);
                            // (pictures in their own colours; outlines in the ink, seen on a light page too)
                            cp.text(at, Align2::CENTER_CENTER, e, FontId::new(size, fam.clone()), if colour { fade(Color32::WHITE, k) } else { fade(th.ink, 0.92 * k) });
                        }
                    } else {
                        // (a font: its name and a line drawn in it)
                        cp.text(card.center() - vec2(0., 12.), Align2::CENTER_CENTER, &it.name, FontId::new((cw / 9.).clamp(22., 34.), fam.clone()), fade(th.ink, 0.92 * k));
                        cp.text(card.center() + vec2(0., 26.), Align2::CENTER_CENTER, "The quick lyrics hum along", FontId::new(15., fam), th.ink(0.6 * k));
                    }
                } else if let Some(tex) = self.gallery_thumb(it) {
                    pp.add(egui::Shape::Rect(egui::epaint::RectShape::filled(card, 14., fade(Color32::WHITE, k)).with_texture(tex.id(), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)))));
                    if it.video() {
                        // (a video's picture: a small film mark in its corner)
                        let m = card.left_top() + vec2(20., 20.);
                        pp.circle_filled(m, 11., fade(Color32::BLACK, 0.55 * k));
                        pp.add(egui::Shape::convex_polygon(vec![m + vec2(-3., -5.), m + vec2(-3., 5.), m + vec2(5.5, 0.)], fade(Color32::WHITE, 0.9 * k), Stroke::NONE));
                    }
                } else {
                    // (no picture: the mood's two colours, quiet, and a mark for what it is)
                    pp.rect_filled(card, 14., fade(th.b, 0.16 * k));
                    let m = card.center();
                    if it.video() {
                        let t = [m + vec2(-9., -12.), m + vec2(-9., 12.), m + vec2(13., 0.)];
                        pp.add(egui::Shape::convex_polygon(t.to_vec(), fade(th.ink, 0.7 * k), Stroke::NONE));
                        pp.circle_stroke(m + vec2(1., 0.), 26., Stroke::new(1.2, fade(th.ink, 0.35 * k)));
                    } else {
                        let mark = match it.folder {
                            4 => "Aa",
                            5 | 6 => &it.name, // (a big font not fetched yet: its name in the app's face)
                            _ => "",
                        };
                        pp.with_clip_rect(card.shrink(12.)).text(m, Align2::CENTER_CENTER, mark, serif(if it.font() { 30. } else { 40. }), fade(th.ink, 0.7 * k));
                        // (fetched but not a font: said so, never a tap that does nothing)
                        let hint = if it.font() && unreadable(&it.path) { "This font can't be read" } else if it.folder == 6 { "Tap to see its emoji" } else { "" };
                        pp.text(m + vec2(0., 32.), Align2::CENTER_CENTER, hint, FontId::proportional(12.), th.ink(0.45 * k));
                    }
                }
                let has = self.gallery_has(it);
                if over || !glass {
                    pp.rect_stroke(card, 14., Stroke::new(1., if over { fade(th.a, 0.9 * k) } else { th.ink(0.12 * k) }), StrokeKind::Inside);
                }
                if let Some(j) = self.gallery.jobs.get(&it.path).filter(|j| !j.quiet) {
                    // (downloading: the card dimmed, a ring of the mood's colour filling round)
                    let f = (j.done.load(Relaxed) as f32 / it.size.max(1) as f32).clamp(0., 1.);
                    pp.rect_filled(card, 14., fade(Color32::BLACK, 0.45 * k));
                    let m = card.center();
                    pp.circle_stroke(m, 22., Stroke::new(3., fade(Color32::WHITE, 0.18 * k)));
                    let pts: Vec<_> = (0..=64).map(|i| i as f32 / 64. * f).map(|a| m + 22. * vec2((a * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2).cos(), (a * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2).sin())).collect();
                    pp.add(egui::Shape::line(pts, Stroke::new(3., fade(th.a, k))));
                    pp.text(m + vec2(0., 40.), Align2::CENTER_CENTER, format!("{:.0} %  ·  Stop", f * 100.), FontId::proportional(12.), fade(Color32::WHITE, 0.85 * k));
                } else if has {
                    // (kept here: a small mark, and on hover a way to delete it)
                    let d = card.right_top() + vec2(-18., 18.);
                    pp.circle_filled(d, 11., fade(Color32::BLACK, 0.55 * k));
                    pp.line_segment([d + vec2(-4.5, 0.5), d + vec2(-1.2, 3.8)], Stroke::new(1.6, fade(th.a, k)));
                    pp.line_segment([d + vec2(-1.2, 3.8), d + vec2(5., -3.5)], Stroke::new(1.6, fade(th.a, k)));
                    if over {
                        let dr = Rect::from_min_size(card.left_bottom() + vec2(10., -30.), vec2(64., 22.));
                        let del = ui.interact(dr, egui::Id::unique(("gallery-del", &it.path)), Sense::click());
                        let pp = ui.painter();
                        pp.rect_filled(dr, crate::themes::look::ends(dr).min(11.), fade(Color32::BLACK, if del.hovered() { 0.75 } else { 0.55 } * k));
                        pp.text(dr.center(), Align2::CENTER_CENTER, "Delete", FontId::proportional(12.), fade(Color32::WHITE, 0.9 * k));
                        if del.clicked() {
                            acts.push(Act::Del(it.path.clone()));
                            continue;
                        }
                    }
                }
                let pp = ui.painter();
                // (a font's licence, when one is beside it: to read, at the right of its name — the name kept clear of it)
                let lw = if it.font() && it.license.is_some() { 64. } else { 0. };
                pp.with_clip_rect(Rect::from_min_size(card.left_bottom(), vec2(cw - lw, 34.))).text(card.left_bottom() + vec2(2., 12.), Align2::LEFT_TOP, &it.name, FontId::proportional(15.), th.ink(0.92 * k));
                let what = match it.folder {
                    1 | 3 => "Video",
                    4 => "Theme",
                    5 => "Font",
                    6 => "Emoji",
                    _ => "Picture",
                };
                // (kept here: said so when it fits — the card's mark says it too)
                let mut note = format!("{what} | {}{}", size_of(it.size), if has { " | On this device" } else { "" });
                if pp.layout_no_wrap(note.clone(), FontId::proportional(12.), Color32::WHITE).size().x > cw - 2. {
                    note = format!("{what} | {}", size_of(it.size));
                }
                pp.with_clip_rect(Rect::from_min_size(card.left_bottom(), vec2(cw, 54.))).text(card.left_bottom() + vec2(2., 34.), Align2::LEFT_TOP, note, FontId::proportional(12.), th.ink(0.45 * k));
                if it.font() {
                    // (a font: its licence to read, and what a tap does)
                    if lw > 0. {
                        let lr = pp.text(card.right_bottom() + vec2(-2., 14.), Align2::RIGHT_TOP, "Licence", FontId::proportional(12.), th.ink(0.6 * k));
                        let l = ui.interact(lr.expand(4.), egui::Id::unique(("gallery-lic", &it.path)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                        if l.hovered() {
                            ui.painter().line_segment([lr.left_bottom() + vec2(0., 1.), lr.right_bottom() + vec2(0., 1.)], Stroke::new(1., th.ink(0.6 * k)));
                        }
                        if l.clicked() {
                            acts.push(Act::Licence(it.path.clone()));
                        }
                    }
                    let none = unreadable(&it.path);
                    if over && !none {
                        // (its own button: a tap on the card only shows the font, this one picks it; none on one that isn't a font)
                        let label = if it.folder == 6 { "Use for emoji" } else { "Use for lyrics" };
                        let w = ui.painter().layout_no_wrap(label.into(), FontId::proportional(12.), Color32::WHITE).size().x + 24.;
                        let ur = Rect::from_min_size(card.right_bottom() + vec2(-10. - w, -32.), vec2(w, 22.));
                        let u = ui.interact(ur, egui::Id::unique(("gallery-use", &it.path)), Sense::click());
                        let pp = ui.painter();
                        pp.rect_filled(ur, crate::themes::look::ends(ur).min(11.), fade(Color32::BLACK, if u.hovered() { 0.75 } else { 0.55 } * k));
                        pp.text(ur.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.), fade(Color32::WHITE, 0.9 * k));
                        if u.clicked() {
                            acts.push(Act::Get(it.path.clone()));
                            continue;
                        }
                    }
                }
                if resp.clicked() {
                    acts.push(if it.font() && !it.pictured() { Act::Sample(it.path.clone()) } else { Act::Get(it.path.clone()) });
                }
            }
        });
        for a in acts {
            self.gallery_act(a);
        }
        self.gallery_licence(ui, r, &th, k);
    }

    // a font's licence over the Gallery: its words, scrolled; Esc, its close mark or a click outside closes it
    fn gallery_licence(&mut self, ui: &mut egui::Ui, r: Rect, th: &crate::ui::Th, k: f32) {
        let Some((name, text)) = self.gallery.licence.clone() else { return };
        let shade = ui.interact(r, egui::Id::unique("gallery-lic-shade"), Sense::click());
        ui.painter().rect_filled(r, 18., fade(Color32::BLACK, 0.55 * k));
        let b = Rect::from_center_size(r.center(), vec2((r.width() - 80.).min(640.), (r.height() - 80.).min(560.)));
        let p = ui.painter();
        p.rect_filled(b, 16., th.bg);
        p.rect_stroke(b, 16., Stroke::new(1., th.ink(0.12 * k)), StrokeKind::Inside);
        p.text(b.left_top() + vec2(28., 24.), Align2::LEFT_TOP, format!("{name} | Licence"), FontId::new(22., egui::FontFamily::Name("serif-i".into())), fade(th.ink, k));
        let xr = Rect::from_center_size(pos2(b.right() - 32., b.top() + 36.), vec2(28., 28.));
        let x = ui.interact(xr, egui::Id::unique("gallery-lic-x"), Sense::click());
        for s in [-1., 1.] {
            ui.painter().line_segment([xr.center() + vec2(-6., -6. * s), xr.center() + vec2(6., 6. * s)], Stroke::new(1.4, th.ink(if x.hovered() { 0.9 } else { 0.5 } * k)));
        }
        let area = Rect::from_min_max(b.left_top() + vec2(28., 72.), b.right_bottom() - vec2(28., 24.));
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(area));
        egui::ScrollArea::vertical().id_salt("gallery-lic-scroll").show(&mut inner, |ui| {
            ui.set_width(area.width());
            let t = text.as_deref().unwrap_or("Looking\u{2026}");
            ui.label(egui::RichText::new(t).size(13.).color(th.ink(0.75 * k)).family(egui::FontFamily::Monospace));
        });
        let outside = shade.clicked() && !ui.ctx().pointer_interact_pos().is_some_and(|q| b.contains(q));
        if x.clicked() || outside {
            self.gallery.licence = None;
        }
    }
}

// A file's bytes straight to the disk as they come (it may be 2 GB), `size` of them and one more at most, `each` told how
// many so far and stopping it when it says false; then the file as it stands there, mapped, not read in. No limit on the
// whole of it: thirty seconds on each read (net.rs's open).
fn save(url: &str, to: &Path, size: u64, mut each: impl FnMut(u64) -> bool) -> Result<memmap2::Mmap, String> {
    use std::io::{Read, Write};
    let e = |e: std::io::Error| e.to_string();
    let (code, _, from) = crate::net::open(url, None, false)?;
    if code != 200 {
        return Err(format!("HTTP {code}"));
    }
    std::fs::create_dir_all(to.parent().unwrap()).map_err(e)?;
    let mut out = std::fs::File::create(to).map_err(e)?;
    let (mut from, mut buf, mut n) = (from.take(size + 1), vec![0u8; 64 << 10], 0);
    loop {
        let k = from.read(&mut buf).map_err(e)?;
        if k == 0 {
            break;
        }
        out.write_all(&buf[..k]).map_err(e)?;
        n += k as u64;
        if !each(n) {
            return Err("stopped".into());
        }
    }
    drop(out);
    mapped(to)
}

// A file as it stands on the disk, its bytes mapped, not read in
fn mapped(f: &Path) -> Result<memmap2::Mmap, String> {
    // SAFETY: only read, and nobody writes to a file of the Gallery's once it's there
    std::fs::File::open(f).and_then(|f| unsafe { memmap2::Mmap::map(&f) }).map_err(|e| e.to_string())
}

// A file kept in `dir` under `file`'s name — the same bytes there already: that one; another file of its name: a free
// name ("<name> 2.ttf") —, the name it's kept under given back. The same file under a second name where it can be (an
// emoji font may be 250 MB), else a copy.
fn keep(from: &Path, dir: &Path, file: &str) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (stem, ext) = file.rsplit_once('.').unwrap_or((file, "ttf"));
    let len = |f: &Path| f.metadata().ok().map(|m| m.len());
    for n in 1.. {
        let name = if n == 1 { file.to_string() } else { format!("{stem} {n}.{ext}") };
        let to = dir.join(&name);
        if !to.exists() {
            let kept = std::fs::hard_link(from, &to).or_else(|_| std::fs::copy(from, &to).map(|_| ()));
            return kept.map(|_| name).map_err(|e| {
                let _ = std::fs::remove_file(&to); // (half a copy: no room left)
                e.to_string()
            });
        }
        if len(from) == len(&to) && mapped(from).ok().zip(mapped(&to).ok()).is_some_and(|(a, b)| *a == *b) {
            return Ok(name);
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_tree() {
        let t = r#"{"sha":"x","tree":[
            {"path":"README.md","type":"blob","size":10},
            {"path":"app-backgrounds","type":"tree"},
            {"path":"app-backgrounds/images/README.md","type":"blob","size":5},
            {"path":"app-backgrounds/images/Dusk.png","type":"blob","size":100},
            {"path":"app-backgrounds/images/Dusk.preview.jpg","type":"blob","size":20},
            {"path":"app-backgrounds/images/notes.pdf","type":"blob","size":20},
            {"path":"app-backgrounds/images/..\\..\\x.png","type":"blob","size":20},
            {"path":"app-backgrounds/images/Night: drive.png","type":"blob","size":20},
            {"path":"app-backgrounds/videos/Neon rain.mp4","type":"blob","size":3000},
            {"path":"dynamic-island/images/Moon.webp","type":"blob","size":50},
            {"path":"dynamic-island/videos/Wave.webm","type":"blob","size":60},
            {"path":"dynamic-island/videos/Wave.preview.png","type":"blob","size":6},
            {"path":"themes/Night drive.txt","type":"blob","size":300},
            {"path":"themes/Night drive.preview.webp","type":"blob","size":30},
            {"path":"fonts/Aster.woff2","type":"blob","size":40},
            {"path":"fonts/Aster.license.txt","type":"blob","size":4},
            {"path":"fonts/Aster.preview.png","type":"blob","size":4},
            {"path":"fonts/Bare.ttf","type":"blob","size":40},
            {"path":"fonts/ui-Take.ttf","type":"blob","size":40},
            {"path":"fonts/ui-Take.license.txt","type":"blob","size":4},
            {"path":"fonts/Odd?.otf","type":"blob","size":40},
            {"path":"fonts/Odd?.license.txt","type":"blob","size":4},
            {"path":"fonts/Note.pdf","type":"blob","size":4},
            {"path":"fonts/Note.license.txt","type":"blob","size":4},
            {"path":"fonts/Emoji.ttf","type":"blob","size":40},
            {"path":"emoji/Twemoji.ttf","type":"blob","size":40},
            {"path":"emoji/Twemoji.license.txt","type":"blob","size":4},
            {"path":"emoji/Twemoji.preview.png","type":"blob","size":4},
            {"path":"emoji/Note.txt","type":"blob","size":4},
            {"path":"emoji/Whole set.ttf","type":"blob","size":249580208,"big":"0a0b.ttf"},
            {"path":"emoji/Whole set.preview.png","type":"blob","size":4},
            {"path":"emoji/Unread.ttf.big","type":"blob","size":160},
            {"path":"other/x.png","type":"blob","size":1}]}"#;
        let got = parse(t);
        let names: Vec<_> = got.iter().map(|i| (i.folder, i.name.as_str(), i.preview.as_deref())).collect();
        assert_eq!(
            names,
            [
                (0, "Dusk", Some("app-backgrounds/images/Dusk.preview.jpg")),
                (1, "Neon rain", None),
                (2, "Moon", None),
                (3, "Wave", Some("dynamic-island/videos/Wave.preview.png")),
                (4, "Night drive", Some("themes/Night drive.preview.webp")),
                (5, "Aster", Some("fonts/Aster.preview.png")),
                (5, "Bare", None),
                (5, "Emoji", None),
                (5, "ui-Take", None),
                (6, "Twemoji", Some("emoji/Twemoji.preview.png")),
                (6, "Whole set", Some("emoji/Whole set.preview.png"))
            ]
        );
        // (a font with its licence beside it or without one, the user's word of 20 Dec; every font, those named as the
        // user's own faces are too (kept under another name: fonts.rs); never a bad name)
        assert_eq!(got[5].license.as_deref(), Some("fonts/Aster.license.txt"));
        assert_eq!(got[8].license.as_deref(), Some("fonts/ui-Take.license.txt"));
        assert_eq!(got[9].license.as_deref(), Some("emoji/Twemoji.license.txt"));
        assert!(got[..5].iter().all(|i| i.license.is_none()) && got[6].license.is_none());
        assert_eq!(got[1].size, 3000);
        assert_eq!(raw(&got[1].path), "https://raw.githubusercontent.com/volodya-rua/NFG/main/app-backgrounds/videos/Neon%20rain.mp4");
        assert!(parse("not json").is_empty());
        // (one over 100 MB: from the repo's releases, its card its picture; what its ".big" says, and what is no such thing)
        assert_eq!((got[10].address().as_str(), got[10].pictured(), size_of(got[10].size).as_str()), ("https://github.com/volodya-rua/NFG/releases/download/big-files/0a0b.ttf", true, "238.0 MB"));
        assert_eq!((got[9].address(), got[9].pictured(), size_of(3 << 29).as_str()), (raw("emoji/Twemoji.ttf"), false, "1.5 GB"));
        assert_eq!(big_of("https://github.com/volodya-rua/NFG/releases/download/big-files/0a0b.ttf\r\n249580208 bytes: over 100 MB\r\n"), Some(("0a0b.ttf".into(), 249580208)));
        for no in ["", "404: Not Found", "a/b/\n12\n", "a/..%2f..%2fx.ttf\n12\n", "a/x.ttf?y=z\n12\n", "a/x.ttf\nmany\n"] {
            assert_eq!(big_of(no), None, "{no:?}");
        }
        assert_eq!(with_big("[1]".into(), ""), "[1]");
        // (known from the last list: not read again — no internet here —; changed since: its ".big" left as it is)
        let list = |sha: &str| format!(r#"{{"tree":[{{"path":"fonts/B.ttf.big","sha":"{sha}","size":9,"type":"blob"}}]}}"#);
        let was = r#"{"tree":[{"path":"fonts/B.ttf","type":"blob","size":249580208,"big":"0a0b.ttf","sha":"1"}]}"#;
        let same = parse(&with_big(list("1"), was));
        assert_eq!((same.len(), same[0].name.as_str(), same[0].size), (1, "B", 249580208));
        // (what reads as a font: a Windows face, a .woff2 unpacked; not a picture's bytes)
        if let Ok(b) = std::fs::read("C:/Windows/Fonts/georgia.ttf") {
            assert!(font_bytes(&b, "fonts/G.ttf").is_some());
            assert!(font_bytes(&b, "fonts/G.woff2").is_none());
        }
        assert!(font_bytes(b"\x89PNG\r\n", "fonts/G.ttf").is_none());
        // (an emoji font's row: Windows' colour emoji draw five, in colour; its outline emoji, outlines; a face of letters, none)
        if let (Ok(e), Ok(c), Ok(o)) = (std::fs::read("C:/Windows/Fonts/seguiemj.ttf"), std::fs::read("C:/Windows/Fonts/consola.ttf"), std::fs::read("C:/Windows/Fonts/seguisym.ttf")) {
            let (row, colour) = emoji_row(&e);
            assert!(row.chars().count() == 5 && colour);
            assert_eq!(emoji_row(&c), (String::new(), false));
            let (row, colour) = emoji_row(&o);
            assert!(!row.is_empty() && !colour, "{row}");
        }
    }

    #[test]
    fn gallery_keeps_a_file_once() {
        let d = std::env::temp_dir().join(format!("nf-gal-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::write(&a, b"one").unwrap();
        std::fs::write(&b, b"two").unwrap();
        let to = d.join("fonts").join("emoji");
        assert_eq!(keep(&a, &to, "Tw.ttf").unwrap(), "Tw.ttf");
        assert_eq!(keep(&a, &to, "Tw.ttf").unwrap(), "Tw.ttf", "the same bytes: that one");
        assert_eq!(keep(&b, &to, "Tw.ttf").unwrap(), "Tw 2.ttf", "another of its name: a free name");
        assert_eq!(std::fs::read(to.join("Tw.ttf")).unwrap(), b"one");
        // (the one in use, mapped as the app's emoji are, doesn't keep the Gallery's from being deleted)
        let used = mapped(&to.join("Tw.ttf")).unwrap();
        std::fs::remove_file(&a).unwrap();
        assert_eq!(&used[..], b"one");
        drop(used);
        let _ = std::fs::remove_dir_all(&d);
    }
}
