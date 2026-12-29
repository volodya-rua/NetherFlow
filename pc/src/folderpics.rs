// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Your own picture on a library folder (the user's ask, 13 Dec: "add an option to set custom images for the folders"):
//! a folder that is a place — Discover's, Liked songs, Downloads, Your stats, every playlist and smart playlist; never
//! the dashed ones that do something (New playlist, Import) — right-clicked: "Choose a picture…" (Windows' own box, the
//! pictures the app reads) and, once it has one, "Edit picture…" — the island's own editor: moved, zoomed, turned — and
//! "Remove picture"; or a picture file dropped on it. Kept in the profile's folder-pics (which folder has which: the store's netherflow.folderpics); shown as
//! a list's covers are — on the folder's front edge to edge, its back a deep shade of the picture's own colour, printed
//! on the CD, a classic tile's picture (tiles.rs, pages.rs). A picture gone: the folder as it was.

use crate::pages::{shadow, Card, Pic};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{icons, App};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, TextureId};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const KEY: &str = "netherflow.folderpics";
const DIR: &str = "folder-pics";
/// Which folder has which of the app's backgrounds, by the same keys.
const KEYB: &str = "netherflow.folderbgs";
/// How each folder's picture is cut (moved, zoomed, turned: island/edit.rs's editor), by the same keys — none: its middle.
const KEYC: &str = "netherflow.foldercrops";
/// A picture's side as it's drawn: a cover's big one (the Cover view's).
const SIDE: u32 = 600;
/// Its longer side as it's kept, to be cut from (as sharp as the editor shows it).
const KEPT: u32 = 1600;
/// What can be dropped on a folder (the box's own list: edges.rs's PICTURES).
const KINDS: [&str; 9] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "heic", "heif", "avif"];

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// "Choose a picture…": Windows' own box (the folder's key).
    Pick(String),
    /// A picture for it: the box's, one dropped on it, the tests' "folderpic:<name>:<file>".
    Set(String, PathBuf),
    /// "Edit picture…": moved, zoomed and turned, in the same editor as the island's (the tests' "folderedit:<name>").
    Edit(String),
    /// "Remove picture" (the tests' "folderpic:<name>:-").
    Clear(String),
    /// The tests' "folderdrop:<x>:<y>:<picture>": a file dropped there.
    Drop([f32; 2], PathBuf),
    /// The tests' "folderhover:<x>:<y>:<file>": a file held over the window there, dragged ("folderhover:-": no more).
    Hover(Option<([f32; 2], PathBuf)>),
    /// "Choose a background…": the menu's second page, the app's backgrounds.
    Backs,
    /// "Back" on that page.
    BackPage,
    /// A background for it (one of the app's, by name), or none: the folder shows the app's own (the tests'
    /// "folderbg:<name>:<background>", "folderbg:<name>:-").
    Bg(String, Option<String>),
}

#[derive(Default)]
pub struct State {
    menu: Option<(String, String, String, Pos2)>, // (the folder right-clicked: its key, name and line, where)
    spots: Vec<(Rect, String, String)>,          // (the library's folders as last laid: where, key, name)
    spots_nr: u64,
    shown: Vec<String>, // (the folders drawn with their picture, that frame: the tests' log)
    shown_nr: u64,
    picking: bool,
    drag: Option<(Pos2, PathBuf)>, // (the tests' folderhover: a file held there)
    held: (u64, Option<Pos2>),     // (where a picture file is held over the window, dragged — that frame's)
    lit: (u64, String),            // (the folder it's held over, lit — that frame's: its key)
    lit_name: (u64, String),       // (and its name: the tests' log)
    bgs: bool,                     // (the menu's second page: the backgrounds)
    ov: Option<&'static str>,      // (the folder's background as it's drawn: it dips to black to change — folderbg_frame)
    veil: f32,                     // (how far that dip is: 0 none, 1 black)
    scroll: f32,                   // (the background list's)
    live: Option<Live>,            // (the folder whose picture is in the editor, as it's cut now)
}

/// A folder's picture in the editor (island/edit.rs): its key, its card for the folder drawn beside it, the picture in its
/// sizes (each half the one before) to be cut from.
pub(crate) struct Edited {
    key: String,
    card: Card,
    from: Vec<image::RgbaImage>,
}

// (its picture as it's cut while it's edited, its colour; after, till the one kept is ready to draw)
struct Live {
    key: String,
    tex: egui::TextureHandle,
    tone: Color32,
    open: bool,
}

// (what the threads say back: Windows' box closed; a folder's picture kept — its file — or not readable)
enum Done {
    Closed,
    Kept(String, String),
    Edit(String, Vec<image::RgbaImage>), // (a folder's picture read for its editor)
    Bad(String),
}
static DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());
// (folders' pictures read and made ready to draw on their threads: their place in the covers, and the picture)
type Made = (crate::screen::CoverTex, Option<crate::moods::Mood>, crate::screen::Thumb);
static READ: Mutex<Vec<(String, Made)>> = Mutex::new(Vec::new());

/// A card's folder, if it's a place that can have a picture of its own.
pub(crate) fn key(card: &Card) -> Option<String> {
    match &card.pic {
        Pic::Tile(_, "Downloads", _, false) => Some("tile:Saved offline".into()), // (home's card of it: the library's folder)
        Pic::Tile(_, ring, _, false) => Some(format!("tile:{ring}")),
        Pic::List(id) => Some(format!("list:{id}")),
        Pic::Smart(.., ring) => Some(format!("smart:{ring}")),
        _ => None, // (the dashed ones that do something; a song's, an artist's)
    }
}

/// A page's folder, as the library keys it (a place's tile, a list, a smart playlist): the places' own pages too — Explore,
/// the three shows' (a show open in them as well), Your stats. None: a page that is no folder.
fn view_key(v: &crate::View) -> Option<String> {
    use crate::View;
    Some(match v {
        View::Liked => "tile:Liked songs".to_string(),
        View::Saved => "tile:Saved offline".to_string(),
        View::Playlist(id) => format!("list:{id}"),
        View::Smart(id) => format!("smart:{}", crate::follow::LISTS.iter().find(|l| l.0 == *id)?.2),
        View::Explore => "tile:Explore".to_string(),
        View::Podcasts => "tile:Podcasts".to_string(),
        View::Audiobooks => "tile:Audiobooks".to_string(),
        View::Concerts => "tile:Live concerts".to_string(),
        View::Radio => "tile:Radio".to_string(),
        View::Stats => "tile:Your stats".to_string(),
        _ => return None,
    })
}

/// A background a folder can have: one of the app's own that is built — not the ones that need something else (Pictures
/// is yours, Cover is the song's, GoFlow is your word).
fn choosable(b: &str) -> bool {
    !["Pictures", crate::wall::NAME, "Cover", crate::settings::SIDE, crate::extreme::mv::OWN, "GoFlow"].contains(&b) && crate::gfx::scene(b).is_some()
}

/// A picture read, made small and kept in the profile's folder: its file's name there (no profile — the tests' runs
/// without one —: the file itself, as it is). None: not a picture this computer reads, or not kept.
pub(crate) fn keep(from: &Path, dir: Option<&Path>, side: u32) -> Option<String> {
    let im = crate::edges::read_picture(&std::fs::read(from).ok()?)?;
    let Some(dir) = dir else { return Some(from.to_string_lossy().into_owned()) };
    let im = crate::screen::at_most(im, side);
    let clear = im.color().has_alpha() && im.to_rgba8().pixels().any(|p| p[3] < 255);
    let name = format!("{}.{}", crate::epoch_ms(), if clear { "png" } else { "jpg" });
    std::fs::create_dir_all(dir).ok()?;
    let to = dir.join(&name);
    if clear {
        im.save_with_format(&to, image::ImageFormat::Png).ok()?;
    } else {
        let f = std::io::BufWriter::new(std::fs::File::create(&to).ok()?);
        image::codecs::jpeg::JpegEncoder::new_with_quality(f, 92).encode_image(&im.to_rgb8()).ok()?;
    }
    Some(name)
}

/// The places' tiles, as their keys name them.
const TILES: &[&str] = &["Liked songs", "Saved offline", "Explore", "Podcasts", "Audiobooks", "Live concerts", "Radio", "Your stats"];
/// (the folder drawn beside the editor: its card's name)
const BESIDE: &str = "folder-edit";
const WHOLE: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));

/// A folder's shape in each look of Settings › Tiles, one wide: how high its picture is, and how round its corners — the
/// classic tile, the folder's front, the CD.
pub(crate) fn shape(look: usize) -> (f32, f32) {
    [(1., 0.04), (0.8, 0.055), (1., 0.5)][look.min(2)]
}

/// A picture and its smaller copies, each half the one before.
fn sizes(img: image::RgbaImage) -> Vec<image::RgbaImage> {
    let mut v = vec![img];
    while v[v.len() - 1].width().max(v[v.len() - 1].height()) > 64 {
        let l = &v[v.len() - 1];
        v.push(image::imageops::thumbnail(l, (l.width() / 2).max(1), (l.height() / 2).max(1)));
    }
    v
}
fn read_sizes(at: &Path) -> Option<Vec<image::RgbaImage>> {
    let im = crate::edges::read_picture(&std::fs::read(at).ok()?)?;
    Some(sizes(crate::screen::at_most(im, KEPT).to_rgba8()))
}

// a picture's colour at a point of it, between its pixels; past its edge, its edge's
fn at_point(im: &image::RgbaImage, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = im.dimensions();
    let (x, y) = ((x - 0.5).clamp(0., w as f32 - 1.), (y - 0.5).clamp(0., h as f32 - 1.));
    let (x0, y0) = (x as u32, y as u32);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let [a, b, c, d] = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| im.get_pixel(x, y).0);
    std::array::from_fn(|i| (a[i] as f32 * (1. - fx) + b[i] as f32 * fx) * (1. - fy) + (c[i] as f32 * (1. - fx) + d[i] as f32 * fx) * fy)
}

/// A folder's picture as its crop cuts it: a square `side` across, the crop fitting its middle `h` (the folder's front is
/// lower than it's wide: shape). Where the picture doesn't reach — zoomed out —, its soft copy goes round it, as on the
/// island; a picture with clear parts has none (the folder's own colour shows through it).
fn cut(from: &[image::RgbaImage], crop: crate::island::Crop, h: f32, side: usize) -> egui::ColorImage {
    let s = side as f32;
    let bx = (0., (1. - h) / 2. * s, s, h * s);
    let full = (from[0].width() as f32, from[0].height() as f32);
    let soft = &from[from.len() - 1];
    // (where a point of the square is in a picture: the crop's fit undone)
    let back = |size: (f32, f32), crop| {
        let (m, _) = crate::island::crop_fit(size, bx, crop);
        let k2 = (m[0] * m[0] + m[1] * m[1]).max(1e-12);
        (k2.sqrt(), move |x: f32, y: f32| ((m[0] * (x - m[4]) + m[1] * (y - m[5])) / k2, (m[0] * (y - m[5]) - m[1] * (x - m[4])) / k2))
    };
    let (k, p) = back(full, crop);
    let (_, q) = back((soft.width() as f32, soft.height() as f32), [crop[0], crop[1], 1., crop[3]]);
    // (the smallest of its copies still as sharp as it's drawn)
    let l = from.iter().rev().find(|l| l.width() as f32 / full.0 >= k).unwrap_or(&from[0]);
    let lk = (l.width() as f32 / full.0, l.height() as f32 / full.1);
    let clear = soft.pixels().any(|p| p[3] < 250);
    let mut out = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let (u, v) = p(x, y);
            let on = (u.min(v).min(full.0 - u).min(full.1 - v) * k + 0.5).clamp(0., 1.);
            let mut c = if on > 0. { at_point(l, u * lk.0, v * lk.1) } else { [0.; 4] };
            if clear {
                c[3] *= on;
            } else if on < 1. {
                let (u, v) = q(x, y);
                let b = at_point(soft, u, v);
                c = std::array::from_fn(|i| c[i] * on + b[i] * if i < 3 { 0.6 } else { 1. } * (1. - on));
            }
            out.push(Color32::from_rgba_unmultiplied(c[0] as u8, c[1] as u8, c[2] as u8, (c[3] + 0.5) as u8));
        }
    }
    egui::ColorImage::new([side, side], out)
}

/// A folder's key whose folder is gone: a playlist deleted, a smart playlist this app doesn't have (the places' tiles
/// are always there).
fn gone(k: &str, list: impl Fn(&str) -> bool) -> bool {
    match k.split_once(':') {
        Some(("list", id)) => !list(id),
        Some(("smart", name)) => !crate::follow::LISTS.iter().any(|l| l.2 == name),
        _ => false,
    }
}

/// A file that's a picture by its name (what can be dropped on a folder).
fn picture(f: &Path) -> bool {
    f.extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.contains(&e.to_lowercase().as_str()))
}

/// A kept picture's name that is a bare file's (so letting it go never reaches out of folder-pics).
pub(crate) fn bare(name: &str) -> bool {
    Path::new(name).file_name().is_some_and(|f| f == name)
}

/// Where the pointer is in the window, in its points (a file dropped: winit doesn't say where).
#[cfg(windows)]
pub(crate) fn pointer(ctx: &egui::Context) -> Option<Pos2> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetCursorPos, GetWindowThreadProcessId, WindowFromPoint, GA_ROOT};
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p).ok()?;
        let w = GetAncestor(WindowFromPoint(p), GA_ROOT);
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid as *mut u32));
        if pid != std::process::id() || !ScreenToClient(w, &mut p).as_bool() {
            return None;
        }
    }
    Some(pos2(p.x as f32, p.y as f32) / ctx.pixels_per_point())
}
#[cfg(not(windows))]
pub(crate) fn pointer(ctx: &egui::Context) -> Option<Pos2> {
    ctx.input(|i| i.pointer.latest_pos())
}

impl App {
    fn fpics(&self) -> serde_json::Map<String, Value> {
        self.store.json(KEY).as_object().cloned().unwrap_or_default()
    }
    fn fpics_dir(&self) -> Option<PathBuf> {
        self.store.dir().map(|d| d.join(DIR))
    }

    /// A folder's own picture as it's drawn (its middle square, as a cover's) and its colour (its mean); none: it has
    /// none, it can't be read, or it's still on its way (the folder as it was meanwhile). Read when first shown, a few a
    /// frame (`room`), on a thread of its own — read, made small and made ready to draw there, never on a frame —, then
    /// faded in where it's shown, as a cover is (smooth.rs). Cut as its crop says, to the shape of the look it's drawn in
    /// (`look`: Settings › Tiles); while it's in the editor, as it's cut there.
    pub(crate) fn folder_pic(&mut self, ctx: &egui::Context, card: &Card, look: usize, room: &mut u32) -> Option<((TextureId, Rect), Color32)> {
        let k = key(card)?;
        let file = self.store.json(KEY).get(&k)?.as_str()?.to_string();
        let crop = self.store.json(KEYC).get(&k).and_then(Value::as_str).unwrap_or("").to_string();
        let h = shape(look).0;
        let id = format!("folderpic:{file}:{h}:{crop}");
        if let Some(l) = self.fpics.live.as_ref().filter(|l| l.key == k && (l.open || !matches!(self.covers.get(&id), Some(Some(_))))) {
            let (pic, tone, open) = ((l.tex.id(), WHOLE), l.tone, l.open);
            self.fpics_shown(ctx, &card.name);
            if !open {
                self.own_picture(ctx, &id, self.fpics_file(&file), Some((crate::island::crop_of(&crop), h)), room);
            }
            return Some((pic, tone));
        }
        self.own_picture(ctx, &id, self.fpics_file(&file), Some((crate::island::crop_of(&crop), h)), room);
        let (tex, ..) = self.covers.get(&id)?.as_ref()?;
        let [w, h] = tex.size().map(|v| v as f32);
        let (cx, cy) = if w > h { ((1. - h / w) / 2., 0.) } else { (0., (1. - w / h) / 2.) };
        let pic = (tex.id(), Rect::from_min_max(pos2(cx, cy), pos2(1. - cx, 1. - cy)));
        let q = crate::screen::cover_quarters(&self.covers, &id)?;
        let m = |k: usize| (q.iter().map(|c| c[k] as u32).sum::<u32>() / 4) as u8;
        self.fpics_shown(ctx, &card.name);
        Some((pic, Color32::from_rgb(m(0), m(1), m(2))))
    }

    // (a folder drawn with its own picture this frame: the tests' log — not the one beside the editor)
    fn fpics_shown(&mut self, ctx: &egui::Context, name: &str) {
        let nr = ctx.cumulative_pass_nr();
        if self.fpics.shown_nr != nr {
            (self.fpics.shown_nr, self.fpics.shown) = (nr, Vec::new());
        }
        if name != BESIDE && !self.fpics.shown.iter().any(|n| n == name) {
            self.fpics.shown.push(name.to_string());
        }
    }

    /// One of your own pictures read, the first time it's asked for (a few a frame: `room`), on a thread of its own — cut
    /// for a folder (`how`: its crop, how high its shape is), or as it is, 1920 across at most, and made ready to draw
    /// there, never on a frame —, into the covers as `id`.
    pub(crate) fn own_picture(&mut self, ctx: &egui::Context, id: &str, at: PathBuf, how: Option<(crate::island::Crop, f32)>, room: &mut u32) {
        if self.covers.contains_key(id) || *room == 0 {
            return;
        }
        *room -= 1;
        self.covers.insert(id.to_string(), None);
        let (ctx, id) = (ctx.clone(), id.to_string());
        std::thread::spawn(move || {
            let img = match how {
                Some((crop, h)) => read_sizes(&at).map(|from| cut(&from, crop, h, SIDE as usize)),
                None => std::fs::read(at).ok().and_then(|b| crate::edges::read_picture(&b)).map(|im| {
                    let im = crate::screen::at_most(im, 1920).to_rgba8();
                    egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im)
                }),
            };
            if let Some(i) = img {
                let made = crate::screen::made(&ctx, i, &id, None);
                READ.lock().unwrap_or_else(|e| e.into_inner()).push((id, made));
                ctx.request_repaint();
            }
        });
    }

    /// Whether a folder's menu is open (the folders under it don't tip: tiles.rs).
    pub(crate) fn folderpics_open(&self) -> bool {
        self.fpics.menu.is_some() || self.fpics.live.as_ref().is_some_and(|l| l.open)
    }

    // ---------- its picture in the editor (island/edit.rs): moved, zoomed, turned ----------

    // a folder's picture read for the editor, on a thread: opened as it comes (folderpics_over)
    fn fpics_edit(&self, k: &str) {
        let Some(file) = self.fpics().get(k).and_then(Value::as_str).map(str::to_string) else { return };
        let (at, k, ctx) = (self.fpics_file(&file), k.to_string(), self.ctx.clone());
        std::thread::spawn(move || {
            if let Some(from) = read_sizes(&at) {
                DONE.lock().unwrap_or_else(|e| e.into_inner()).push(Done::Edit(k, from));
                ctx.request_repaint();
            }
        });
    }
    fn fpics_edit_show(&mut self, k: String, from: Vec<image::RgbaImage>) {
        if self.fpics().get(&k).is_none() {
            return;
        }
        // (a card of that folder's, as the library's: only its key and its picture are drawn from it)
        let (kind, name) = k.split_once(':').unwrap_or(("", ""));
        let pic = match kind {
            "list" => Pic::List(name.to_string()),
            "smart" => Pic::Smart(Vec::new(), 0, &icons::NOTE, crate::follow::LISTS.iter().find(|l| l.2 == name).map_or("", |l| l.2)),
            _ => Pic::Tile(&icons::NOTE, TILES.iter().copied().find(|t| *t == name).unwrap_or(""), None, false),
        };
        let crop = crate::island::crop_of(self.store.json(KEYC).get(&k).and_then(Value::as_str).unwrap_or(""));
        let e = Edited { card: Card { pic, name: BESIDE.into(), sub: String::new(), act: crate::Act::Next }, key: k, from };
        self.folderpics_live(&e, crop);
        self.note(format!("folder edit open | {} | {}x{}", e.key, e.from[0].width(), e.from[0].height()));
        let big = e.from[0].clone();
        self.edit_show(&big, [crop; 2], Some(e));
    }
    /// The folder's picture as it's cut now, each time it changes: the one drawn on it meanwhile.
    pub(crate) fn folderpics_live(&mut self, e: &Edited, crop: crate::island::Crop) {
        let img = cut(&e.from, crop, shape(self.tiles_look()).0, 256);
        let n = img.pixels.len() as u32 / 7 + 1;
        let sum = img.pixels.iter().step_by(7).fold([0u32; 3], |a, c| [a[0] + c.r() as u32, a[1] + c.g() as u32, a[2] + c.b() as u32]);
        let tone = Color32::from_rgb((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8);
        match self.fpics.live.as_mut().filter(|l| l.key == e.key) {
            Some(l) => {
                l.tex.set(img, egui::TextureOptions::LINEAR);
                (l.tone, l.open) = (tone, true);
            }
            None => self.fpics.live = Some(Live { key: e.key.clone(), tex: self.ctx.load_texture("folder-edit", img, egui::TextureOptions::LINEAR), tone, open: true }),
        }
    }
    /// The folder itself, as it will be, beside the editor's frame.
    pub(crate) fn folderpics_tile(&mut self, ctx: &egui::Context, p: &egui::Painter, th: &crate::ui::Th, r: Rect, e: &Edited) {
        let look = self.tiles_look();
        if look == 0 || !self.tile_look(look, ctx, p, th, r, &e.card, 0., &mut 1) {
            self.pic_classic(ctx, p, th, r, &e.card, 0., false, &mut 1);
        }
    }
    /// Done: its crop kept.
    pub(crate) fn folderpics_edited(&mut self, e: Edited, crop: crate::island::Crop) {
        self.fpics_crop_put(&e.key, crate::island::crop_text(crop));
        if let Some(l) = &mut self.fpics.live {
            l.open = false; // (drawn on till the one kept is ready)
        }
        self.note(format!("folder edit done | {} | {:.2},{:.2} {:.2}x {:.0}°", e.key, crop[0], crop[1], crop[2], crop[3]));
    }
    fn fpics_crop_put(&mut self, k: &str, v: String) {
        let mut map = self.store.json(KEYC).as_object().cloned().unwrap_or_default();
        if v.is_empty() {
            map.remove(k);
        } else {
            map.insert(k.to_string(), Value::String(v));
        }
        self.store.set(KEYC, if map.is_empty() { Value::Null } else { Value::Object(map) });
    }
    // where a folder's picture is kept (no profile: the file itself)
    fn fpics_file(&self, file: &str) -> PathBuf {
        self.fpics_dir().map_or_else(|| PathBuf::from(file), |d| d.join(file))
    }

    /// A library card as it's laid (pages.rs): where its folder is, for a drop; right-clicked, its menu at the pointer.
    pub(crate) fn folderpics_card(&mut self, ctx: &egui::Context, r: Rect, card: &Card, hr: &egui::Response) {
        let Some(k) = key(card) else { return };
        let nr = ctx.cumulative_pass_nr();
        if self.fpics.spots_nr != nr {
            (self.fpics.spots_nr, self.fpics.spots) = (nr, Vec::new());
        }
        if self.folderpics_held(ctx).is_some_and(|at| r.contains(at)) {
            (self.fpics.lit, self.fpics.lit_name) = ((nr, k.clone()), (nr, card.name.clone()));
        }
        self.fpics.spots.push((r, k.clone(), card.name.clone()));
        if hr.secondary_clicked() {
            let at = hr.interact_pointer_pos().unwrap_or(r.center());
            self.fpics.menu = Some((k, card.name.clone(), card.sub.clone(), at));
            self.fpics.bgs = false;
        }
    }

    /// Where a picture file is held over the library, dragged (none: no picture is, or it's another page). Windows sends
    /// the window no moves while a file is dragged over it, so where it is is asked of Windows (as a drop's is) each
    /// frame while one is held — and frames asked for meanwhile, so the folder lit follows it.
    fn folderpics_held(&mut self, ctx: &egui::Context) -> Option<Pos2> {
        let nr = ctx.cumulative_pass_nr();
        if self.fpics.held.0 != nr {
            let at = match &self.fpics.drag {
                Some((at, f)) => picture(f).then_some(*at),
                None => ctx.input(|i| i.raw.hovered_files.iter().any(|f| f.path.as_deref().is_some_and(picture))).then(|| pointer(ctx)).flatten(),
            };
            if at.is_some() {
                ctx.request_repaint();
            }
            self.fpics.held = (nr, at.filter(|_| self.page == Some(crate::View::Library)));
        }
        self.fpics.held.1
    }

    /// Whether a picture file is held over this folder this frame (laid just before: folderpics_card) — it lights up
    /// as under the pointer, with a soft ring in the mood's colour round its front (tiles.rs, pages.rs).
    pub(crate) fn folderpics_lit(&self, ctx: &egui::Context, card: &Card) -> bool {
        self.fpics.lit.0 == ctx.cumulative_pass_nr() && key(card).is_some_and(|k| k == self.fpics.lit.1)
    }

    /// The playlist whose folder is at this point of the library (laid just now), for song files dropped on it.
    pub(crate) fn folderpics_list_at(&self, ctx: &egui::Context, at: Pos2) -> Option<String> {
        let fresh = ctx.cumulative_pass_nr() <= self.fpics.spots_nr + 2;
        self.fpics.spots.iter().find(|s| fresh && s.0.contains(at)).and_then(|s| s.1.strip_prefix("list:").map(str::to_string))
    }

    /// Song files dropped on the window (main.rs): a picture dropped on one of the library's folders is that folder's.
    pub(crate) fn folderpics_drop(&mut self, ctx: &egui::Context, f: &Path) -> bool {
        let Some(at) = picture(f).then(|| pointer(ctx)).flatten() else { return false };
        self.folderpics_drop_at(ctx, at, f)
    }
    fn folderpics_drop_at(&mut self, ctx: &egui::Context, at: Pos2, f: &Path) -> bool {
        let fresh = ctx.cumulative_pass_nr() <= self.fpics.spots_nr + 2 && self.page == Some(crate::View::Library);
        let Some(k) = self.fpics.spots.iter().find(|s| fresh && s.0.contains(at)).map(|s| s.1.clone()) else { return false };
        self.folderpics_act(ctx, Act::Set(k, f.to_path_buf()));
        true
    }

    /// The tests' presses: "folderpic:<folder's name>:<picture>" (as if chosen in Windows' box), "folderpic:<name>:-"
    /// (Remove picture), "folderdrop:<x>:<y>:<picture>" (a file dropped there) — the folders as the library last laid them.
    pub(crate) fn folderpics_named(&self, name: &str, arg: &str) -> Option<Act> {
        if name == "folderhover" {
            if arg == "-" {
                return Some(Act::Hover(None));
            }
            let mut a = arg.splitn(3, ':');
            return Some(Act::Hover(Some(([a.next()?.parse().ok()?, a.next()?.parse().ok()?], a.next()?.into()))));
        }
        if name == "folderdrop" {
            let mut a = arg.splitn(3, ':');
            return Some(Act::Drop([a.next()?.parse().ok()?, a.next()?.parse().ok()?], a.next()?.into()));
        }
        if name == "folderbg" {
            let (folder, bg) = arg.split_once(':')?;
            let k = self.fpics.spots.iter().find(|s| s.2 == folder).map(|s| s.1.clone()).unwrap_or_else(|| format!("none:{folder}"));
            return Some(Act::Bg(k, (bg != "-").then(|| bg.to_string())));
        }
        if name == "folderedit" {
            return self.fpics.spots.iter().find(|s| s.2 == arg).map(|s| Act::Edit(s.1.clone()));
        }
        if name != "folderpic" {
            return None;
        }
        let (folder, file) = arg.split_once(':')?;
        let k = self.fpics.spots.iter().find(|s| s.2 == folder).map(|s| s.1.clone()).unwrap_or_else(|| format!("none:{folder}"));
        Some(if file == "-" { Act::Clear(k) } else { Act::Set(k, file.into()) })
    }

    pub(crate) fn folderpics_act(&mut self, ctx: &egui::Context, a: Act) {
        if matches!(a, Act::Backs | Act::BackPage) {
            (self.fpics.bgs, self.fpics.scroll) = (a == Act::Backs, 0.); // (the menu stays: its second page, or its first)
            return;
        }
        self.fpics.menu = None;
        match a {
            Act::Backs => {}
            Act::BackPage => {}
            Act::Bg(k, v) => {
                if k.starts_with("none:") {
                    return self.note(format!("folderbg no folder {}", &k[5..]));
                }
                self.fpics_bg_put(&k, v.filter(|b| choosable(b)));
            }
            Act::Pick(k) => {
                if self.o.offscreen {
                    return self.say("Choose a picture: Windows' file box isn't opened in a test");
                }
                if std::mem::replace(&mut self.fpics.picking, true) {
                    return;
                }
                let (dir, ctx) = (self.fpics_dir(), ctx.clone());
                std::thread::spawn(move || {
                    let f = crate::edges::file_box("Pictures", crate::edges::PICTURES).into_iter().next();
                    let done = f.map(|f| match keep(&f, dir.as_deref(), KEPT) {
                        Some(name) => Done::Kept(k, name),
                        None => Done::Bad(k),
                    });
                    DONE.lock().unwrap_or_else(|e| e.into_inner()).extend([Some(Done::Closed), done].into_iter().flatten());
                    ctx.request_repaint();
                });
            }
            Act::Set(k, f) => {
                if k.starts_with("none:") {
                    return self.note(format!("folderpic no folder {}", &k[5..]));
                }
                let (dir, ctx) = (self.fpics_dir(), ctx.clone());
                std::thread::spawn(move || {
                    let done = match keep(&f, dir.as_deref(), KEPT) {
                        Some(name) => Done::Kept(k, name),
                        None => Done::Bad(k),
                    };
                    DONE.lock().unwrap_or_else(|e| e.into_inner()).push(done);
                    ctx.request_repaint();
                });
            }
            Act::Edit(k) => self.fpics_edit(&k),
            Act::Clear(k) => self.fpics_put(&k, None),
            Act::Hover(h) => self.fpics.drag = h.map(|([x, y], f)| (pos2(x, y), f)),
            Act::Drop([x, y], f) => {
                if !self.folderpics_drop_at(ctx, pos2(x, y), &f) {
                    self.note("folderpic dropped on no folder".into());
                }
            }
        }
    }

    // a folder's picture now (none: as it was) — the one before it let go, its file with it
    fn fpics_put(&mut self, k: &str, file: Option<String>) {
        let mut map = self.fpics();
        let old = match file {
            Some(f) => map.insert(k.to_string(), Value::String(f)),
            None => map.remove(k),
        };
        if let Some(old) = old.as_ref().and_then(Value::as_str) {
            let was = format!("folderpic:{old}:");
            self.covers.retain(|id, _| !id.starts_with(&was));
            self.fpics_rm(old);
        }
        self.fpics_crop_put(k, String::new()); // (a new picture starts at its middle)
        self.fpics.live = None;
        self.store.set(KEY, if map.is_empty() { Value::Null } else { Value::Object(map) });
    }

    fn fpics_bgs(&self) -> serde_json::Map<String, Value> {
        self.store.json(KEYB).as_object().cloned().unwrap_or_default()
    }

    // a folder's background now (none: the app's own again)
    fn fpics_bg_put(&mut self, k: &str, name: Option<String>) {
        let mut map = self.fpics_bgs();
        match name {
            Some(n) => map.insert(k.to_string(), Value::String(n)),
            None => map.remove(k),
        };
        self.store.set(KEYB, if map.is_empty() { Value::Null } else { Value::Object(map) });
        self.note(format!("folderbg set {k} {}", self.fpics_bgs().get(k).and_then(Value::as_str).unwrap_or("-")));
    }

    /// The background the open folder has of its own, its page's folder as the library keys it: a list, Liked songs,
    /// Downloads, a smart playlist, and the places' pages (Explore, the three shows' pages and the show open in them, Your
    /// stats) — whether home is under the page or not, and over a theme's own scene too (the folder's own look is
    /// what was chosen). None: the page isn't a folder or it has none.
    pub(crate) fn folder_bg(&self) -> Option<&'static str> {
        let v = self.fpics_bgs().get(&view_key(self.page.as_ref()?)?)?.as_str()?.to_string();
        crate::settings::bg_named(&v).filter(|b| choosable(b))
    }

    /// The background drawn (screen.rs's frame): the app's own, or the open folder's. From one folder's (or none) to
    /// another's or the app's, the backdrop dips to black (.2 s), changes there and comes back (.35 s) as the
    /// Visualiser's does — never a cut; with less motion asked for, at once. The dip is `veil`, the frame's black over it.
    pub(crate) fn folderbg_frame(&mut self, own: &'static str, dt: f32) -> &'static str {
        // (Lyrics animation's Soul brings its own: lyrics/anim/soul.rs — melting in and out as a background picked does, no dip)
        let soul = Some(crate::lyrics::SOUL);
        let want = if self.soul_in(self.fpics.ov == soul) { soul } else { self.folder_bg() };
        if !crate::cursor::motion() || want != self.fpics.ov && (want == soul || self.fpics.ov == soul) {
            (self.fpics.ov, self.fpics.veil) = (want, 0.);
        } else {
            let step = dt.clamp(0., crate::smooth::most() as f32);
            if self.fpics.ov != want {
                self.fpics.veil = (self.fpics.veil + step / 0.2).min(1.);
                if self.fpics.veil >= 1. {
                    self.fpics.ov = want;
                    self.drawn[0][0] = -1.;
                }
                self.ctx.request_repaint();
            } else if self.fpics.veil > 0. {
                self.fpics.veil = (self.fpics.veil - step / 0.35).max(0.);
                self.ctx.request_repaint();
            }
        }
        self.fpics.ov.unwrap_or(own)
    }

    /// The dip's black, 0 to 1 (screen.rs, over the backdrop).
    pub(crate) fn folderbg_veil(&self) -> f32 {
        self.fpics.veil
    }

    // a kept picture's file let go: only ever a bare name in the profile's folder-pics (never a path elsewhere)
    fn fpics_rm(&self, name: &str) {
        if let Some(d) = self.fpics_dir().filter(|_| bare(name)) {
            let _ = std::fs::remove_file(d.join(name));
        }
    }

    /// Pictures of folders that are gone let go, their files with them: the library just kept (main.rs's keep_lib — a
    /// playlist deleted, or replaced by a sync or a takeover), and once as the app starts (`start`: then also the files
    /// in folder-pics that no folder has, as a picture kept just as the app closed).
    pub(crate) fn folderpics_tidy(&mut self, start: bool) {
        let gone: Vec<String> = self.fpics().keys().filter(|k| gone(k, |id| self.lib.playlist(id).is_some())).cloned().collect();
        for k in &gone {
            self.fpics_put(k, None);
        }
        if !gone.is_empty() {
            self.note(format!("folderpics tidied {}", gone.join(", ")));
        }
        let gone_bg: Vec<String> = self.fpics_bgs().keys().filter(|k| self::gone(k, |id| self.lib.playlist(id).is_some())).cloned().collect();
        for k in &gone_bg {
            self.fpics_bg_put(k, None);
        }
        if let (true, Some(d)) = (start, self.fpics_dir()) {
            let have: Vec<String> = self.fpics().values().filter_map(|v| v.as_str().map(str::to_string)).collect();
            for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                if !have.contains(&name) && f.file_type().is_ok_and(|t| t.is_file()) {
                    self.fpics_rm(&name);
                }
            }
        }
    }

    /// Over the rest, each frame (screen.rs): pictures kept on their threads taken in; a folder's menu, as a song's
    /// options are drawn (pages.rs) — its name and line, then its two — at the pointer, kept on the screen.
    pub fn folderpics_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        for (id, m) in std::mem::take(&mut *READ.lock().unwrap_or_else(|e| e.into_inner())) {
            self.covers.insert(id, Some(m));
        }
        let done: Vec<Done> = std::mem::take(&mut *DONE.lock().unwrap_or_else(|e| e.into_inner()));
        for d in done {
            match d {
                Done::Closed => self.fpics.picking = false,
                Done::Kept(k, name) => {
                    self.fpics_put(&k, Some(name));
                    self.note(format!("folderpic kept {k}"));
                    self.fpics_edit(&k); // (then to be moved, zoomed and turned as it should be, as the island's)
                }
                Done::Edit(k, from) => self.fpics_edit_show(k, from),
                Done::Bad(k) => {
                    self.note(format!("folderpic unreadable {k}"));
                    self.say("That picture couldn't be opened");
                }
            }
        }
        let Some((k, name, sub, at)) = self.fpics.menu.clone() else { return };
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        let have = self.fpics_bgs().get(&k).and_then(Value::as_str).map(str::to_string);
        // (its second page: the app's backgrounds, the one it has ticked; a first: Back, then the app's own)
        let mut items: Vec<(&'static icons::Icon, String, crate::Act)> = Vec::new();
        if self.fpics.bgs {
            items.push((&icons::BACK, "Back".into(), crate::Act::FolderPic(Act::BackPage)));
            items.push((if have.is_none() { &icons::CHECK } else { &icons::PLUS }, "The app's own".into(), crate::Act::FolderPic(Act::Bg(k.clone(), None))));
            for b in crate::settings::BACKGROUNDS.iter().filter(|b| choosable(b)) {
                items.push((if have.as_deref() == Some(b) { &icons::CHECK } else { &icons::PLUS }, b.to_string(), crate::Act::FolderPic(Act::Bg(k.clone(), Some(b.to_string())))));
            }
        } else {
            items.push((&icons::PLUS, "Choose a picture…".into(), crate::Act::FolderPic(Act::Pick(k.clone()))));
            if self.fpics().contains_key(&k) {
                items.push((&icons::FULL, "Edit picture…".into(), crate::Act::FolderPic(Act::Edit(k.clone()))));
                items.push((&icons::MINUS, "Remove picture".into(), crate::Act::FolderPic(Act::Clear(k.clone()))));
            }
            items.push((&icons::PLUS, "Choose a background…".into(), crate::Act::FolderPic(Act::Backs)));
            if have.is_some() {
                items.push((&icons::MINUS, "Remove background".into(), crate::Act::FolderPic(Act::Bg(k.clone(), None))));
            }
        }
        let mw = (w - 16.).min(300.);
        // (the song menu's: its head 8 + 24.15 + 3 + 16.8 + 10, its line, 4 under it; then its items, 36.8 and 2 apart —
        // taller than the window leaves: it scrolls)
        let head = 66.95 + 2.;
        let content = 16. + head + items.len() as f32 * 38.8 - 2.;
        let mh = content.min(440f32.min(h - 16.));
        let left = at.x.min(w - mw - 8.).max(8.);
        let top = if at.y + mh <= h - 8. { at.y } else { (at.y - mh).max(8.) };
        let r = Rect::from_min_size(pos2(left, top), vec2(mw, mh));
        // (pressed anywhere else: closed — the press still does what it lands on; Esc closes it)
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if esc || ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }).is_some_and(|p| !r.contains(p)) {
            self.fpics.menu = None;
            return;
        }
        let most = (content - mh).max(0.);
        if most > 0. && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| r.contains(at)) {
            self.fpics.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.fpics.scroll = self.fpics.scroll.clamp(0., most);
        let p = c.p.clone(); // (it comes in as one layer: smooth.rs)
        if !crate::themes::look::frost(c, &p, r, 16., 1.) {
            shadow(&p, r, 16., 30., 80., 0.6);
            p.rect_filled(r, 16., fade(th.bg, 0.96));
            p.rect_stroke(r, 16., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        ui.interact(r, egui::Id::unique("folderpic-menu"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        let iw = mw - 16. - if most > 0. { 10. } else { 0. };
        let pm = p.with_clip_rect(r.shrink(1.));
        let mut y = r.top() + 8. - self.fpics.scroll;
        txt(&name, 21., Fam::SerifI, th.ink).max(iw - 20.).paint(&pm, pos2(r.left() + 18., y + 8. + 12.075), Align2::LEFT_CENTER);
        lbl(&sub, th.ink(0.55)).max(iw - 20.).paint(&pm, pos2(r.left() + 18., y + 8. + 24.15 + 3. + 8.4), Align2::LEFT_CENTER);
        pm.hline(r.left() + 8.0..=r.left() + 8. + iw, y + 62.45, Stroke::new(1., th.hair()));
        y += head;
        for (i, (ic, words, act)) in items.into_iter().enumerate() {
            let ir = Rect::from_min_size(pos2(r.left() + 8., y), vec2(iw, 36.8));
            y += 38.8;
            let seen = ir.intersect(r.shrink(1.));
            if !seen.is_positive() {
                continue;
            }
            let hr = ui::hit(ui, &format!("folderpic-mi{i}"), seen, &words);
            let on = crate::screen::css(&ctx, egui::Id::unique(("folderpic-mi-h", i)), hr.hovered(), 0.2, crate::island::EASE); // (.mi: .2 s, CSS's ease)
            crate::themes::look::band(&pm, &th, ir, 10., on);
            self.icons.paint(&pm, ic, pos2(ir.left() + 19., ir.center().y), 16., th.a);
            lbl(&words, th.ink).max(ir.width() - 50.).paint(&pm, pos2(ir.left() + 40., ir.center().y), Align2::LEFT_CENTER);
            if hr.clicked() {
                acts.push(act);
            }
        }
        if most > 0. {
            let track = mh - 28.;
            let len = (track * mh / content).max(24.);
            p.rect_filled(Rect::from_min_size(pos2(r.right() - 8., r.top() + 14. + (track - len) * self.fpics.scroll / most), vec2(4., len)), 2., fade(th.a, 0.45));
        }
    }

    /// Its line in the tests' log: how many folders have a picture, those drawn with it lately, the menu's folder.
    pub(crate) fn folderpics_log(&self) -> Vec<String> {
        let recent = self.ctx.cumulative_pass_nr() <= self.fpics.shown_nr + 2;
        let shown = if recent && !self.fpics.shown.is_empty() { self.fpics.shown.join(", ") } else { "-".into() };
        let menu = self.fpics.menu.as_ref().map_or("-".to_string(), |m| m.1.clone());
        let lit = Some(&self.fpics.lit_name.1).filter(|_| self.ctx.cumulative_pass_nr() <= self.fpics.lit_name.0 + 2).map_or("-", |n| n.as_str());
        vec![format!("   folderpics {} | shown {shown} | menu {menu} | lit {lit} | bgs {} | bg {}", self.fpics().len(), self.fpics_bgs().len(), self.fpics.ov.unwrap_or("-"))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // every folder the library draws that is a place has its page keyed as its tile is, so what's chosen on the tile is
    // what that page shows (Explore, Podcasts and the rest didn't)
    #[test]
    fn a_places_page_has_its_tiles_key() {
        use crate::View;
        let card = |ring: &'static str| Card { pic: Pic::Tile(&icons::PLUS, ring, None, false), name: "x".into(), sub: String::new(), act: crate::Act::Next };
        for (v, ring) in [(View::Liked, "Liked songs"), (View::Saved, "Saved offline"), (View::Explore, "Explore"), (View::Podcasts, "Podcasts"), (View::Audiobooks, "Audiobooks"), (View::Concerts, "Live concerts"), (View::Radio, "Radio"), (View::Stats, "Your stats")] {
            assert_eq!(view_key(&v), key(&card(ring)), "{v:?}");
            assert!(TILES.contains(&ring), "{ring}: its picture's editor draws its tile");
        }
        assert_eq!(view_key(&View::Playlist("abc".into())).as_deref(), Some("list:abc"));
        assert_eq!(view_key(&View::Library), None);
        assert_eq!(view_key(&View::Search), None);
        assert_eq!(view_key(&View::Artist("1".into())), None);
    }
    #[test]
    fn places_have_pictures_and_what_is_kept_is_small() {
        let card = |pic| Card { pic, name: "x".into(), sub: String::new(), act: crate::Act::Next };
        assert_eq!(key(&card(Pic::Tile(&icons::LINE_HEART, "Liked songs", Some("3".into()), false))).as_deref(), Some("tile:Liked songs"));
        assert_eq!(key(&card(Pic::List("abc".into()))).as_deref(), Some("list:abc"));
        assert_eq!(key(&card(Pic::Tile(&icons::PLUS, "New playlist", None, true))), None, "the dashed ones do something: no picture");
        assert_eq!(key(&card(Pic::Song(Default::default()))), None);
        // (a picture kept: made small, a JPEG; one with clear parts a PNG; not a picture, nothing)
        let dir = std::env::temp_dir().join(format!("nf-folderpics-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.png");
        image::RgbImage::from_fn(1500, 900, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])).save(&big).unwrap();
        let name = keep(&big, Some(&dir.join(DIR)), SIDE).unwrap();
        assert!(name.ends_with(".jpg"), "{name}");
        let kept = image::open(dir.join(DIR).join(&name)).unwrap();
        assert_eq!((kept.width(), kept.height()), (600, 360));
        let clear = dir.join("clear.png");
        image::RgbaImage::from_fn(40, 40, |x, _| image::Rgba([200, 30, 90, if x < 20 { 0 } else { 255 }])).save(&clear).unwrap();
        assert!(keep(&clear, Some(&dir.join(DIR)), SIDE).unwrap().ends_with(".png"));
        std::fs::write(dir.join("not.png"), b"not a picture").unwrap();
        assert_eq!(keep(&dir.join("not.png"), Some(&dir.join(DIR)), SIDE), None);
        assert_eq!(keep(&dir.join("gone.png"), Some(&dir.join(DIR)), SIDE), None);
        assert_eq!(keep(&big, None, SIDE).as_deref(), Some(big.to_string_lossy().as_ref()), "no profile: the file itself");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // a picture cut: at first its middle, filling the folder's shape; moved to its side, that side; zoomed out, all of it
    // with its soft copy round it; turned, turned — and one with clear parts stays clear round it
    #[test]
    fn a_picture_is_cut_as_its_crop_says() {
        // (left half red, right half blue, twice as wide as high)
        let from = sizes(image::RgbaImage::from_fn(800, 400, |x, _| image::Rgba(if x < 400 { [255, 0, 0, 255] } else { [0, 0, 255, 255] })));
        assert!(from.len() > 3 && from[1].width() == 400);
        let px = |i: &egui::ColorImage, x: f32, y: f32| i.pixels[(y * 100.) as usize * 100 + (x * 100.) as usize].to_array();
        let at = |crop, h| cut(&from, crop, h, 100);
        let i = at(crate::island::NO_CROP, 1.);
        assert_eq!((px(&i, 0.1, 0.5), px(&i, 0.9, 0.5)), ([255, 0, 0, 255], [0, 0, 255, 255]));
        let i = at([0., 0.5, 1., 0.], 1.);
        assert_eq!((px(&i, 0.1, 0.1), px(&i, 0.9, 0.9)), ([255, 0, 0, 255], [255, 0, 0, 255]), "its left side");
        let i = at([0.5, 0.5, 0.5, 0.], 1.);
        assert_eq!((px(&i, 0.02, 0.5), px(&i, 0.98, 0.5)), ([255, 0, 0, 255], [0, 0, 255, 255]), "all of it");
        let round = px(&i, 0.02, 0.05);
        assert!(round[0] > 100 && round[0] < 160 && round[3] == 255, "its soft copy over it, at .6: {round:?}");
        let i = at([0.5, 0.5, 1., 90.], 1.);
        assert_eq!((px(&i, 0.5, 0.1), px(&i, 0.5, 0.9)), ([255, 0, 0, 255], [0, 0, 255, 255]), "turned a quarter: its left on top");
        // (the folder's front, .8 as high: its frame the square's middle, so the same width of the picture is more of it)
        let i = at([0., 0.5, 1., 0.], 0.8);
        assert_eq!(px(&i, 0.5, 0.5), [255, 0, 0, 255]);
        let clear = sizes(image::RgbaImage::from_fn(200, 100, |x, _| image::Rgba([200, 30, 90, if x < 100 { 0 } else { 255 }])));
        let i = cut(&clear, [0.5, 0.5, 0.5, 0.], 1., 100);
        assert_eq!((px(&i, 0.9, 0.5)[3], px(&i, 0.1, 0.5)[3], px(&i, 0.9, 0.05)[3]), (255, 0, 0));
    }

    #[test]
    fn a_gone_folders_picture_goes_and_nothing_out_of_its_folder() {
        let has = |id: &str| id == "abc";
        assert!(!gone("list:abc", has));
        assert!(gone("list:deleted", has), "a deleted playlist's picture goes");
        assert!(!gone("smart:On repeat", has));
        assert!(gone("smart:Not a smart playlist", has));
        assert!(!gone("tile:Liked songs", has), "the places' tiles are always there");
        assert!(bare("1765650000000.jpg"));
        for bad in ["../x.jpg", "a/b.jpg", "..", "", "/x.jpg"] {
            assert!(!bare(bad), "{bad}");
        }
        // (a backslash and a drive's colon: a path on Windows, but letters of a name elsewhere)
        for name in ["a\\b.jpg", "C:\\x.jpg", "C:x.jpg"] {
            assert_eq!(bare(name), !cfg!(windows), "{name}");
        }
    }
}
