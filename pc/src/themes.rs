// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The themes (the page's SKINS): a whole look over the app at once — its colours, its faces (the screens' words and the
// lyrics' pair), its own scene behind everything (wgsl/themes.wgsl), its timeline, its cursor, the words round the play
// button and home's big line — and each its extras, in its own file (themes/<name>.rs). Picked from the mood menu's
// cards or Settings › Theme, kept as netherflow.skin ('' : NetherFlow's own look); a background picked over a theme's
// own scene as netherflow.skinbg. Redline is for Extreme+ alone: picking it sets Extreme+, and another quality takes it
// off again. Everything here is the page's own: its names, words, colours and measurements.
// This part's places in the rest of the app: main.rs (its doors), settings.rs (the colours, the background, the rows,
// the mood menu's cards), screen.rs (the header's word, the backdrop's numbers, the ring's words, the extras), pages.rs
// (home's big line), timeline.rs (the timelines), cursor.rs (the cursors), ui.rs and fonts.rs (the faces), lyrics.rs
// (the section being sung).
mod blocks;
mod cards;
mod cursors;
pub(crate) mod look;
mod ops;
mod redline;
mod spider;
mod stickman;
mod tactical;

pub use tactical::{AGENTS, AGENT_ROW};

use crate::screen::Cx;
use crate::settings::{Kind, Row};
use crate::timeline::Now;
use crate::ui::{Fam, Th};
use crate::{gfx, moods, App};
use eframe::egui::{self, pos2, vec2, Color32, FontFamily, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

/// A theme: its name, the page's note on it, its colours (the page's, the two accents, the ink), its faces (poster,
/// serif, mono: families built in, fonts.rs), how much larger its mono face is read (the page's .lbl: 12 px, Blocks'
/// 17, against the app's 10.5), its timeline, the words round the play button ('' none), home's big line (its two
/// lines, their size against the app's, the second's against the first, and the face of the second), the quality it
/// needs.
pub struct Skin {
    pub name: &'static str,
    pub note: &'static str,
    pub bg: u32,
    pub a: u32,
    pub b: u32,
    pub ink: u32,
    pub faces: [&'static str; 3],
    pub mono_k: f32,
    pub bar: &'static str,
    pub badge: &'static str,
    pub msg: (&'static str, &'static str, f32, f32, Fam),
    pub needs: Option<&'static str>,
}

pub const SKINS: [Skin; 6] = [
    Skin {
        name: "Stickman",
        note: "Ink on notebook paper, stick figures dancing to the beat",
        bg: 0xf2eee4,
        a: 0xe0362a,
        b: 0x2a5bd7,
        ink: 0x1d1b18,
        faces: ["Permanent Marker", "Permanent Marker", "Special Elite"],
        mono_k: 12. / 10.5,
        bar: "Pencil",
        badge: "DRAW IT LOUD ✦ STICKMAN ✦ DRAW IT LOUD ✦ STICKMAN ✦",
        msg: ("Draw silence", "into song", 10. / 15., 0.9, Fam::SerifI),
        needs: None,
    },
    Skin {
        name: "Spider",
        note: "A hero's city at night, searchlights on the beat",
        bg: 0x0e0716,
        a: 0xff2d55,
        b: 0x2de2ff,
        ink: 0xfff5ef,
        faces: ["Sedgwick Ave Display", "Permanent Marker", "Permanent Marker"],
        mono_k: 12. / 10.5,
        bar: "Web",
        badge: "SWING ✦ NETHERFLOW ✦ SWING ✦ NETHERFLOW ✦ SWING ✦",
        msg: ("Swing", "into song", 12. / 15., 1.08, Fam::SerifI),
        needs: None,
    },
    Skin {
        name: "Blocks",
        note: "A blocky world at dusk: pixel textures, stone buttons",
        bg: 0x17120e,
        a: 0x7ed321,
        b: 0xffd23f,
        ink: 0xffffff,
        faces: ["Press Start 2P", "VT323", "VT323"],
        mono_k: 17. / 10.5,
        bar: "XP",
        badge: "", // (the page hides it)
        msg: ("Build silence", "into song", 5.6 / 15., 1.5, Fam::SerifI),
        needs: None,
    },
    Skin {
        name: "Tactical",
        note: "Sharp and tactical: cut corners, signal red on deep navy",
        bg: 0x0f1923,
        a: 0xff4655,
        b: 0xece8e1,
        ink: 0xece8e1,
        faces: ["Anton", "Chakra Petch", "Chakra Petch"],
        mono_k: 1.,
        bar: "Tactical",
        badge: "LOCK IN ✦ NETHERFLOW ✦ LOCK IN ✦ NETHERFLOW ✦ LOCK IN ✦",
        msg: ("Lock in", "TO THE SONG", 1., 0.92, Fam::Poster),
        needs: None,
    },
    Skin {
        name: "Ops",
        note: "A desert afternoon: drifting smoke, tracers on the kick",
        bg: 0x0d1115,
        a: 0xf0a830,
        b: 0x6d8fd1,
        ink: 0xe8ecef,
        faces: ["Black Ops One", "Chakra Petch", "Space Mono"],
        mono_k: 1.,
        bar: "Ops",
        badge: "GO GO GO ✦ NETHERFLOW ✦ GO GO GO ✦ NETHERFLOW ✦",
        msg: ("Go go go", "INTO SONG", 11. / 15., 0.62, Fam::Serif),
        needs: None,
    },
    Skin {
        name: "Redline",
        note: "Extreme+ only: 3D night races cut to the beat",
        bg: 0x060708,
        a: 0xff1e2d,
        b: 0x18c8ff,
        ink: 0xf5f6f7,
        faces: ["Unbounded", "Chakra Petch", "Chakra Petch"],
        mono_k: 1.,
        bar: "Lap",
        badge: "", // (the page hides it: the rev counter is round the play button)
        msg: ("Floor it", "INTO THE SONG", 9. / 15., 0.5, Fam::Serif),
        needs: Some("Extreme+"),
    },
];

/// The theme with no look of SKINS: the panels, menus and buttons of glass over everything NetherFlow's own.
pub const GLASS: &str = "Glass";

/// The theme's timelines (Settings › Timeline gives way to them while one is on: timeline.rs draws them from here).
pub const BARS: [&str; 6] = ["Pencil", "Web", "XP", "Tactical", "Ops", "Lap"];

// (the theme on, for what draws without the app at hand — the faces, the cursors: its place in SKINS, or none)
static ON: AtomicUsize = AtomicUsize::new(usize::MAX);
/// The magazine's pages are being drawn (spread.rs): there alone Blocks' dark words, on a field of the mood's colour, have no shadow.
static FIELD: AtomicBool = AtomicBool::new(false);
pub fn field(on: bool) {
    FIELD.store(on, Relaxed);
}

/// A theme's lines for the app's: Blocks sets its words' lines 1.25 their size, the page's own 1.6 (.skin-blocks).
pub fn lh_k() -> f32 {
    if on().is_some_and(|s| s.name == "Blocks") { 1.25 / 1.6 } else { 1. }
}

/// How much larger the theme's mono face is set, to read as the app's own does (Blocks' is very small for its size).
pub fn mono_k() -> f32 {
    on().map_or(1., |s| s.mono_k)
}

fn on() -> Option<&'static Skin> {
    SKINS.get(ON.load(Relaxed))
}

/// What it remembers while the app runs: App.themes.
#[derive(Default)]
pub struct State {
    on: Option<usize>,         // (the theme on: its place in SKINS)
    glass: bool,               // (Glass on: no theme of SKINS — NetherFlow's own look, its panels and buttons of glass: themes/look.rs)
    extras: Extras,            // (each theme's extras, as they stand)
    cards: cards::Made,        // (the mood menu's cards' pictures — cards.rs)
    agent: tactical::Made,     // (Tactical's agents' pictures, and the one by the lyrics — tactical.rs)
    seen: (&'static str, u32), // (the theme's scene given to the backdrop, and in how many frames: for the tests)
    room: f32,                 // (the round timer's room in the header, this frame)
}

#[cfg(target_os = "android")]
impl State {
    /// The graphics card gone (main.rs, forget): the pictures made for it.
    pub fn gone(&mut self) {
        (self.cards, self.agent) = Default::default();
        *look::TILES.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// The extras' state (the page's banner, sfx, rev): what each theme's file keeps from frame to frame — afresh for each
/// song and each theme put on.
#[derive(Default)]
pub struct Extras {
    song: String,                                         // (whose: a new song starts them afresh)
    sec: Option<usize>,                                   // (the section being sung: a new chorus is a banner)
    n: u32,                                               // (the banners shown for this song: Tactical's in turn, every fifth gold; Ops' teams in turn)
    banner: Option<(&'static str, u8, f64)>,              // (the banner up: its words, its kind — 0 red, 1 gold, 2 blue, 3 orange, 4 the bomb — when it came)
    bomb: bool,                                           // (Ops: FINAL 40 SECONDS said for this song)
    sfx: Option<(&'static str, [f32; 2], f32, u32, f64)>, // (Spider: the word up — where, as shares of the window, turned, its burst's colour, when)
    said: Vec<&'static str>,                              // (the words that came up this song: for the tests)
    last_sfx: f64,
    rev: f32,     // (Redline: the needle, 0…1)
    gear: u32,    // (0: N)
    kmh: u32,
    dash_at: f64, // (the dash's numbers, set 15 times a second)
    seed: u32,
}

// (the page's elements a theme sets in its poster face, in capitals (Tactical's Anton); those it stands upright (Redline's,
// the rest of its italics kept); those Ops shadows — Txt.el, ui.rs)
const POSTER: [&str; 6] = ["brand", "title", "cta", "cs-title", "it-title", "msg-em"];
const UPRIGHT: [&str; 3] = ["row", "card", "chip"];
const SHADOWED: [&str; 7] = ["brand", "prev", "it-title", "cs-title", "msg", "cta", "hint"];

/// The faces the screens' words are drawn in (ui.rs): a theme's poster, serif and mono faces while one is on — its labels
/// (the page's .lbl: 10.5 px, .12em) and the words in the page's own size (11 px, .03em) at its size and spacing, words
/// of a size of their own keeping it; its italics as the page's rules have them (`t.el`: which of the page's elements);
/// the app's own otherwise. The lyrics take the theme's pair from fonts.rs. Back: the face, its size, the spacing (em).
pub fn face(t: &crate::ui::Txt, own: FontFamily) -> (FontFamily, f32, f32) {
    match on() {
        Some(s) => face_in(s, t, own),
        None => (own, t.size, t.ls),
    }
}

fn face_in(s: &Skin, t: &crate::ui::Txt, own: FontFamily) -> (FontFamily, f32, f32) {
    let name = |k: usize, i: bool| FontFamily::Name(format!("face:{}:{}", i as u8, s.faces[k]).into());
    let el = |list: &[&str]| list.contains(&t.el);
    match (t.fam, s.name) {
        (Fam::Poster | Fam::Serif, _) if t.el == "msg-em" => (name(if t.fam == Fam::Poster { 0 } else { 1 }, false), t.size, match s.name { "Tactical" => 0.03, "Ops" => 0.06, "Redline" => 0.14, _ => 0. }), // (home's second line: .msg em's spacing)
        (Fam::Poster, _) => (name(0, false), t.size, t.ls),
        (Fam::Serif, _) => (name(1, false), t.size, t.ls),
        (Fam::SerifI, "Tactical") if el(&POSTER) => (name(0, false), t.size, 0.03),
        (Fam::SerifI, "Tactical" | "Ops") => (name(1, false), t.size, 0.01),
        (Fam::SerifI, "Redline") if el(&UPRIGHT) => (name(1, false), t.size, 0.01),
        (Fam::SerifI, "Redline") => (name(1, true), t.size, t.ls),
        (Fam::SerifI, _) if t.el == "title" && s.name == "Blocks" => (name(1, false), (t.size * 30. / 28.).clamp(26., 40.), 0.), // (.title: clamp(26px, 3vw, 40px) for the app's clamp(24px, 2.8vw, 38px))
        (Fam::SerifI, _) => (name(1, true), t.size, 0.),
        (Fam::Mono, _) => {
            let mine = t.el != "btn"; // (a button's words: the page's .pill, .seg button… keep their own)
            let (lbl, body) = (mine && t.size == 10.5 && t.ls == 0.12, mine && t.ls == 0.03);
            let ls = match s.name {
                "Stickman" => 0.02,
                "Spider" => 0.04,
                "Blocks" => 0.03,
                "Ops" => 0.08,
                _ => 0.1,
            };
            let small = mine && t.size == 8.75; // (a .lbl's small, its size over 1.2: Settings' and the EQ's notes)
            let size = if lbl || body && t.size == 11. { 10.5 * s.mono_k } else if small { 8.75 * s.mono_k } else { t.size };
            (name(2, false), if s.mono_k == 1. { t.size } else { size }, if lbl || body { ls } else { t.ls })
        }
        (Fam::Lyr(_) | Fam::Sans, _) => (own, t.size, t.ls), // (home's cards keep their face in every theme)
    }
}

/// The theme on's own poster face (none on: the app's).
pub fn poster_face() -> Option<&'static str> {
    on().map(|s| s.faces[0])
}

/// Which theme's faces are on (ui.rs: words laid out in one aren't another's).
pub fn on_at() -> usize {
    ON.load(Relaxed)
}

/// Words a theme sets in capitals (ui.rs): Tactical's titles in its poster face, Ops' song title.
pub fn upper(t: &crate::ui::Txt) -> bool {
    on().is_some_and(|s| upper_in(s, t))
}

fn upper_in(s: &Skin, t: &crate::ui::Txt) -> bool {
    match s.name {
        "Tactical" => t.fam == Fam::SerifI && POSTER.contains(&t.el),
        "Ops" => t.fam == Fam::SerifI && t.el == "title",
        _ => false,
    }
}

/// A theme's shadow under words (ui.rs's paint), drawn: Spider's song title (3 px, black) and home's big line (4 px and
/// a thin black line round it), every word on Blocks' screens but in its panels and buttons (2 px, dark grey at 75 %),
/// Ops' big words and its name (a dark one 1 px under them — the page's 2 px blur and its 16 px glow left out).
pub fn shadow(t: &crate::ui::Txt, p: &Painter, at: Pos2, g: &Arc<Galley>) {
    let Some(s) = on() else { return };
    let msg = t.el == "msg" || t.el == "msg-em";
    let dark = FIELD.load(Relaxed) && 2 * t.col.r().max(t.col.g()).max(t.col.b()) as u32 <= t.col.a() as u32; // (a magazine page's dark words, on a field of the mood's colour: a dark shadow would only smudge them)
    let (by, col): (&[Vec2], Color32) = match s.name {
        "Spider" if t.el == "title" => (&[vec2(3., 3.)], Color32::BLACK),
        "Spider" if msg => (&[vec2(4., 4.), vec2(-1., -1.), vec2(1., -1.), vec2(-1., 1.)], Color32::BLACK),
        "Blocks" if t.el != "btn" && !dark && !look::in_panel(p, at) => (&[vec2(2., 2.)], Color32::from_rgba_unmultiplied(30, 30, 30, 191)),
        "Ops" if msg || SHADOWED.contains(&t.el) => (&[vec2(0., 1.)], Color32::from_black_alpha(100)),
        // (Ops' small words on the bright sand: a dark drop under them and a second coat of their own colour, so dim
        // ones read as a game's HUD text does)
        "Ops" if t.size <= 13. && !look::in_panel(p, at) => {
            let sh = Color32::from_black_alpha(150);
            p.add(egui::epaint::TextShape::new(at + vec2(0.5, 1.), g.clone(), sh).with_override_text_color(sh));
            p.add(egui::epaint::TextShape::new(at, g.clone(), t.col).with_override_text_color(t.col));
            return;
        }
        _ => return,
    };
    let col = col.gamma_multiply(t.col.a() as f32 / 255.);
    for d in by {
        p.add(egui::epaint::TextShape::new(at + *d, g.clone(), col).with_override_text_color(col));
    }
}

/// Redline's leaning words (the page's skewX(-10deg) on .msg — home's big line —, .prev, .it-title, .cs-title): `g` drawn
/// at `at`, leaning right about its own middle; false where a theme doesn't lean them (ui.rs draws them).
// ponytail: the font atlas's size read as the words are drawn — on a frame where it grows they come out wrong once;
// a shape of their own (a callback) if that's ever seen
pub fn skew(t: &crate::ui::Txt, p: &Painter, at: Pos2, g: &Arc<Galley>) -> bool {
    if !on().is_some_and(|s| s.name == "Redline") || !["msg", "msg-em", "prev", "it-title", "cs-title"].contains(&t.el) {
        return false;
    }
    let k = lean();
    let [aw, ah] = p.ctx().fonts(|f| f.font_image_size());
    let n = vec2(1. / aw as f32, 1. / ah as f32);
    let mid = at.y + g.size().y * 0.5;
    let mut m = egui::epaint::Mesh::default();
    for row in &g.rows {
        let (o, base) = (at + row.pos.to_vec2(), m.vertices.len() as u32);
        m.indices.extend(row.visuals.mesh.indices.iter().map(|i| i + base));
        m.vertices.extend(row.visuals.mesh.vertices.iter().map(|v| {
            let q = o + v.pos.to_vec2();
            egui::epaint::Vertex { pos: pos2(q.x - k * (q.y - mid), q.y), uv: (v.uv.to_vec2() * n).to_pos2(), color: if v.color == Color32::PLACEHOLDER { t.col } else { v.color } }
        }));
    }
    p.add(Shape::mesh(m));
    true
}

/// How far Redline's words lean (skewX(-10deg)): the points a line moves right for each it is above the middle of what
/// leans as one (home's two big lines lean together: pages.rs); 0 in the other themes.
pub fn lean() -> f32 {
    if on().is_some_and(|s| s.name == "Redline") { 10f32.to_radians().tan() } else { 0. }
}

/// Home's big line in a theme (pages.rs): its size where the page's rule for it wins (no song, no folders, nothing
/// beside it: .skin-<name> .msg's clamp), and its lines' height (the page's line-height; .88 its own).
pub fn msg_size(w: f32) -> Option<f32> {
    let (lo, vw, hi) = match on()?.name {
        "Stickman" => (36., 0.1, 170.),
        "Spider" => (40., 0.12, 200.),
        "Blocks" => (22., 0.056, 92.),
        "Ops" => (40., 0.11, 190.),
        "Redline" => (34., 0.09, 150.),
        _ => return None,
    };
    Some((vw * w).clamp(lo, hi))
}

pub fn msg_lh() -> f32 {
    match on().map(|s| s.name) {
        Some("Stickman") => 1.,
        Some("Spider") => 0.95,
        Some("Blocks") => 1.25,
        Some("Redline") => 0.98,
        _ => 0.88,
    }
}

/// The line-height of home's second line (its em), over its own size: the page's .8; Redline's 1.2.
pub fn msg_em_lh() -> f32 {
    if on().is_some_and(|s| s.name == "Redline") { 1.2 } else { 0.8 }
}

/// The colour of home's second line: the accent, Spider's its caption yellow.
pub fn msg_em(a: Color32) -> Color32 {
    if on().is_some_and(|s| s.name == "Spider") { Color32::from_rgb(0xff, 0xe1, 0x4d) } else { a }
}

/// The backdrop's first scene, read as the app starts (main.rs makes its program first): a theme's own while one is
/// kept on (Redline's at Extreme+ only) and no background is picked over it; else the background kept.
pub fn first_scene(store: &crate::store::Store) -> &str {
    let (skin, over) = (store.get("netherflow.skin"), store.get("netherflow.skinbg"));
    match SKINS.iter().find(|s| s.name == skin && s.needs.is_none_or(|n| store.get("netherflow.bg") == n)) {
        Some(s) if over.is_empty() => s.name,
        Some(_) => crate::settings::bg_named(over).unwrap_or(over),
        None => {
            let v = store.get("netherflow.theme");
            if v == crate::extreme::mv::OWN && std::path::Path::new(store.get(crate::extreme::mv::OWN_KEY)).is_file() { "Gradient" } else if v.is_empty() { crate::settings::BACKGROUND } else { crate::settings::bg_named(v).unwrap_or("Smoke") } // (the Gallery's video: over the Gradient)
        }
    }
}

/// Words in a face of their own (a family built in), whatever theme is on: the cards' names, the extras' words.
pub fn word(p: &Painter, s: &str, face: &str, size: f32, ls: f32, col: Color32) -> Arc<Galley> {
    let fam = FontFamily::Name(format!("face:0:{face}").into());
    let f = egui::TextFormat { font_id: FontId::new(size, fam), color: col, extra_letter_spacing: ls * size, ..Default::default() };
    p.ctx().fonts_mut(|x| x.layout_job(egui::text::LayoutJob::single_section(s.to_string(), f)))
}

/// A theme's cursor (cursor.rs): its picture for the arrow (0) or over something to press (1), px × px, premultiplied,
/// and its hot spot (in a 24 px drawing); none for the I-beam or with no theme on.
pub fn cursor(kind: usize, px: u16) -> Option<(Vec<u8>, [f32; 2])> {
    let s = on()?;
    (kind < 2).then(|| cursors::picture(s.name, kind == 1, px))
}

// (the Background row's choices while a theme is on: its own scene first, then every background — made once a theme)
fn bg_names(k: usize, rest: &'static [&'static str]) -> &'static [&'static str] {
    static LISTS: [OnceLock<Vec<&'static str>>; 6] = [const { OnceLock::new() }; 6];
    LISTS[k].get_or_init(|| std::iter::once(SKINS[k].name).chain(rest.iter().copied().filter(|b| *b != SKINS[k].name)).collect())
}

const AGENT_NOTE: &str = "A new agent each song, or always the one you pick.";

// ---------- the timelines (the page's skinBar): each theme's in its file, drawn from timeline.rs ----------

/// A theme's timeline being drawn (the page's skinBar's `o`): its painter (cut to its box), its box's corner and size,
/// its middle, now's place along it, the accent and the ink, whether it plays, the beat, the clock (ms), the song's
/// place and length (s), which song, the music along it.
struct Bar<'a> {
    p: &'a Painter,
    o: Vec2,
    w: f32,
    h: f32,
    mid: f32,
    px: f32,
    a: Color32,
    i: Color32,
    live: bool,
    kick: f32,
    now: f32,
    t: f64,
    dur: f64,
    id: &'a str,
    level: &'a dyn Fn(f32) -> f32,
}

impl Bar<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(x, y) + self.o
    }
    fn rc(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w.max(0.), h.max(0.)))
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color32) {
        if w > 0. && h > 0. {
            self.p.rect_filled(self.rc(x, y, w, h), 0., c);
        }
    }
    fn dot(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_filled(self.at(x, y), r, c);
    }
    fn line(&self, pts: &[(f32, f32)], width: f32, c: Color32) {
        self.p.add(Shape::line(pts.iter().map(|&(x, y)| self.at(x, y)).collect(), Stroke::new(width, c)));
    }
    // (the canvas's dashed line from x0 to x1 at y: dash, gap)
    fn dashed(&self, x0: f32, x1: f32, y: f32, width: f32, c: Color32, dash: f32, gap: f32) {
        if x1 > x0 {
            self.p.extend(Shape::dashed_line(&[self.at(x0, y), self.at(x1, y)], Stroke::new(width, c), dash, gap));
        }
    }
    // (a closed shape, filled: a fan from its first point — the shapes here are all convex)
    fn fill(&self, pts: &[(f32, f32)], c: Color32) {
        self.p.add(Shape::convex_polygon(pts.iter().map(|&(x, y)| self.at(x, y)).collect(), c, Stroke::NONE));
    }
}

/// A theme's timeline (timeline.rs, for the looks in BARS): drawn as the page's skinBar draws it, line for line.
pub fn draw_bar(p: &Painter, th: &Th, style: &str, n: &Now) {
    let (w, h) = (n.r.width(), n.r.height());
    let b = Bar { p, o: n.r.min.to_vec2(), w, h, mid: h / 2., px: n.frac * w, a: th.a, i: th.ink, live: n.playing, kick: n.kick, now: n.ms, t: n.frac as f64 * n.dur, dur: n.dur, id: n.id, level: n.level };
    match style {
        "Pencil" => stickman::bar(&b),
        "Web" => spider::bar(&b),
        "XP" => blocks::bar(&b),
        "Tactical" => tactical::bar(&b),
        "Ops" => ops::bar(&b),
        _ => redline::bar(&b),
    }
}

// ---------- the extras' motion ----------

/// CSS's cubic-bezier(x1, y1, x2, y2) at u (0…1): how far an animation is.
fn bez(x1: f32, y1: f32, x2: f32, y2: f32, u: f32) -> f32 {
    let u = u.clamp(0., 1.);
    let f = |a: f32, b: f32, t: f32| 3. * a * t * (1. - t).powi(2) + 3. * b * t * t * (1. - t) + t.powi(3);
    let mut t = u;
    for _ in 0..10 {
        let d = 3. * x1 * (1. - t).powi(2) + 6. * (x2 - x1) * t * (1. - t) + 3. * (1. - x2) * t * t;
        if d.abs() < 1e-5 {
            break;
        }
        t = (t - (f(x1, x2, t) - u) / d).clamp(0., 1.);
    }
    f(y1, y2, t)
}

/// A CSS animation's value at u (0…1) between its keyframes (share, value), each stretch eased by `ease`.
fn keys(k: &[(f32, f32)], u: f32, ease: impl Fn(f32) -> f32) -> f32 {
    let u = u.clamp(0., 1.);
    for w in k.windows(2) {
        if u <= w[1].0 {
            let s = ((u - w[0].0) / (w[1].0 - w[0].0).max(1e-6)).clamp(0., 1.);
            return w[0].1 + (w[1].1 - w[0].1) * ease(s);
        }
    }
    k.last().map_or(0., |x| x.1)
}

// (a dice for the extras: 0…1)
fn dice(seed: &mut u32) -> f32 {
    crate::cover::dice(seed)
}

impl App {
    /// The theme on, if one is.
    pub fn theme(&self) -> Option<&'static Skin> {
        self.themes.on.map(|k| &SKINS[k])
    }

    /// Whether Glass is on: NetherFlow's own look — its background, moods, faces and timeline —, its panels, menus and
    /// buttons of glass (themes/look.rs).
    pub fn glass(&self) -> bool {
        self.themes.glass
    }

    /// Which glass it is (the mood menu's Glass): 0 Frost, 1 Clear, 2 Smoke.
    pub fn glass_kind(&self) -> u8 {
        match self.knob(GLASS).as_str() {
            "Clear" => 1,
            "Smoke" => 2,
            _ => 0,
        }
    }

    /// What a theme's card says of it, under the pointer.
    pub fn theme_says(name: &str) -> &'static str {
        SKINS.iter().find(|s| s.name == name).map_or(if name == GLASS { "NetherFlow's own look, its panels and buttons of glass" } else { "NetherFlow's own look: the moods, and every background" }, |s| s.note)
    }

    /// The theme's name, as Settings' Theme and the cards have it.
    pub fn theme_name(&self) -> &'static str {
        self.theme().map_or(if self.themes.glass { GLASS } else { "NetherFlow" }, |s| s.name)
    }

    /// Its colours, over the mood's (settings.rs's mood_now).
    pub fn theme_mood(&self) -> Option<moods::Mood> {
        self.theme().map(|s| moods::Mood { name: s.name, bg: s.bg, a: s.a, b: s.b, ink: s.ink, fx: [1., 1., 1., 1.] })
    }

    /// Its own scene for the backdrop, unless a background is picked over it (settings.rs's background): built here —
    /// else none, and the background as kept. Redline's: the race's, once it has drawn (race_ready); its night motorway
    /// till then.
    pub fn theme_scene(&self) -> Option<&'static str> {
        let s = self.theme()?;
        let over = self.store.get("netherflow.skinbg");
        if !over.is_empty() && !(over == crate::extreme::mv::OWN && !std::path::Path::new(self.store.get(crate::extreme::mv::OWN_KEY)).is_file()) {
            return None;
        }
        if s.name == "Redline" && self.race_ready() {
            return Some("Gradient"); // (the race over it: the backdrop one still picture, drawn once)
        }
        gfx::scene(s.name).map(|_| s.name)
    }

    /// The door for the 3D race (race.rs): true once it's drawn and faded right in, when Redline's backdrop is the
    /// race's — the night motorway under it till then, and again the moment it goes (it fades out over the motorway).
    pub fn race_ready(&self) -> bool {
        self.race_drawn()
    }

    /// The timeline in force while a theme is on (timeline.rs's bar).
    pub fn theme_bar(&self) -> Option<&'static str> {
        self.theme().map(|s| s.bar)
    }

    /// The words round the play button (screen.rs's ring): the theme's, while one is on ('' : none).
    pub fn theme_badge(&self) -> Option<&'static str> {
        self.theme().map(|s| s.badge)
    }

    /// Home's big line (pages.rs): its two lines, its size against the app's, the second's against the first, its face.
    pub fn theme_msg(&self) -> (&'static str, &'static str, f32, f32, Fam) {
        self.theme().map_or(("Turn silence", "into song", 1., 1.08, Fam::SerifI), |s| s.msg)
    }

    /// The backdrop's share of the window for a theme's heavy scene at Balanced and Low (the page's sceneScale).
    pub fn themes_scale(&self, bg: &str, q: &str) -> f32 {
        match (bg, q) {
            ("Blocks", "Balanced" | "Low") => 0.7,
            ("Ops" | "Redline", "Balanced" | "Low") => 0.8,
            _ => 1.,
        }
    }

    /// The backdrop's numbers for a theme's scene (screen.rs): where the timeline is (the page's GY: Stickman's figures
    /// stand on it), and Blocks' world. True while Blocks' world is still being made (the backdrop's `wait`).
    pub fn themes_frame(&mut self, bg: &str, pic: &mut Option<Arc<gfx::Pic>>, g: &mut gfx::Globals, w: f32, h: f32) -> bool {
        let Some(s) = SKINS.iter().find(|s| s.name == bg) else { return false };
        self.themes.seen = (s.name, if self.themes.seen.0 == s.name { self.themes.seen.1 + 1 } else { 1 });
        // (the timeline's middle as screen.rs lays it — held upright it's over the song's row —, or the phone's own as its
        // screens send it: the figures stand on it, never over the song's name and the buttons under it)
        let [_, ly, lw, lh, _] = self.phone.line;
        let mid = if cfg!(target_os = "android") && lw > 40. { ly + lh / 2. } else { h - 147. - if crate::ui::upright(w, h) { 110. } else if crate::ui::low(h) { -56. } else { 0. } };
        g.gy = 0.5 - (mid + 7.) / h.max(1.);
        if bg == "Blocks" {
            *pic = blocks::map();
            g.pic = pic.is_some() as u8 as f32;
            return pic.is_none();
        }
        false
    }

    /// A theme picked (None: NetherFlow's own look): Redline's quality on first, the background over it forgotten.
    fn theme_pick(&mut self, k: Option<usize>) {
        // (kept as one's own pick even where the app's own is that already — Background quality On, from its sharpest —:
        // the app's own steps down when frames come slowly, and the theme would go with it)
        if let Some(need) = k.and_then(|k| SKINS[k].needs).filter(|n| self.store.get("netherflow.bg") != *n) {
            self.store.set("netherflow.bg", need);
        }
        self.store.set("netherflow.skin", k.map_or("", |k| SKINS[k].name));
        self.store.set("netherflow.skinbg", "");
        self.themes_on(k);
    }

    // (on from now: what draws without the app at hand told, the extras afresh, a still backdrop drawn again)
    fn themes_on(&mut self, k: Option<usize>) {
        if k.is_some_and(|k| SKINS[k].name == "Blocks") {
            _ = blocks::map(); // (its world begun now, on a thread of its own: there by its first frame, or soon after)
        }
        (self.themes.on, self.themes.glass) = (k, false);
        ON.store(k.unwrap_or(usize::MAX), Relaxed);
        crate::fonts::theme(k.map(|k| SKINS[k].name));
        self.themes.extras = Extras { seed: self.themes.extras.seed | 1, ..Default::default() };
        self.themes.agent.cur = None;
        self.drawn[0][0] = -1.;
    }

    /// The rows while a theme is on (settings.rs): the mood menu's Background with the theme's own scene first; in
    /// Settings, Tactical's Agent under Tiles, and the lyrics' font and the timeline gone (the theme's own).
    pub fn themes_rows(&self, mut rows: Vec<Row>, menu: bool) -> Vec<Row> {
        if self.themes.glass && !menu {
            rows.retain(|r| r.label != crate::settings::FROSTED); // (they're all glass)
        }
        let Some(k) = self.themes.on else { return rows };
        let s = &SKINS[k];
        if menu {
            if let Some(r) = rows.iter_mut().find(|r| r.label == "Background") {
                if let Kind::Seg(names) = &r.kind {
                    r.kind = Kind::Seg(bg_names(k, names));
                }
                r.cur = if self.store.get("netherflow.skinbg").is_empty() { s.name } else { self.kept_bg() }.to_string();
                let own = if ["Tactical", "Ops"].contains(&s.name) { "Pictures: your own, shots from your games too. " } else { "" };
                r.note = format!("{}: the theme's own. {own}{}", s.name, r.note);
            }
            return rows;
        }
        rows.retain(|r| r.label != "Lyrics font" && r.label != "Timeline");
        if s.name == "Tactical" {
            if let Some(i) = rows.iter().position(|r| r.label == crate::tiles::ROW) {
                rows.insert(i + 1, Row { label: "Agent", kind: Kind::Seg(&AGENT_ROW), cur: self.agent_pref().to_string(), note: AGENT_NOTE.to_string(), live: true, soon: vec![] });
            }
        }
        rows
    }

    /// Tactical's agent as kept: one by name, or Each song.
    pub fn agent_pref(&self) -> &'static str {
        let v = self.store.get("netherflow.agent");
        AGENT_ROW.iter().copied().find(|a| *a == v).unwrap_or("Each song")
    }

    /// A choice on one of this part's rows (settings.rs's set, before its own): a theme, a background over one, the
    /// quality (another than Redline's takes Redline off — and is still set: false), Tactical's agent.
    pub fn themes_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            "Theme" if v == "NetherFlow" || v == GLASS || SKINS.iter().any(|s| s.name == v) => {
                self.theme_pick(SKINS.iter().position(|s| s.name == v));
                if v == GLASS {
                    self.store.set("netherflow.skin", v);
                    self.themes.glass = true;
                }
                true
            }
            "Background" if self.theme().is_some() => {
                let s = self.theme().map_or("", |s| s.name);
                let own = v == s;
                // (another background: one that's built, and not a theme's own scene)
                if !own && (gfx::scene(v).is_none() || SKINS.iter().any(|x| x.name == v)) {
                    return false;
                }
                self.store.set("netherflow.skinbg", if own { "" } else { v });
                self.drawn[0][0] = -1.;
                true
            }
            "Background quality" => {
                if crate::phone::on() && v == "Ultra" && self.bgq().name.starts_with("Extreme") {
                    return true; // (a phone's row says Ultra for the Extreme steps: in force already)
                }
                if let Some((s, need)) = self.theme().and_then(|s| Some((s.name, s.needs?))).filter(|x| x.1 != v) {
                    self.say(format!("{s} is for {need} only: back to NetherFlow's own look"));
                    self.theme_pick(None);
                }
                false
            }
            "Agent" if AGENT_ROW.contains(&v) => {
                self.store.set("netherflow.agent", if v == "Each song" { "" } else { v });
                true
            }
            _ => false,
        }
    }

    /// At the start: the theme kept, unless it needs a quality that isn't the one in force.
    pub fn themes_start(&mut self) {
        let v = self.store.get("netherflow.skin");
        let q = self.bgq().name;
        let k = SKINS.iter().position(|s| s.name == v).filter(|&k| SKINS[k].needs.is_none_or(|n| n == q));
        let glass = v == GLASS;
        self.themes_on(k);
        self.themes.glass = glass;
    }

    /// A song begins: the extras afresh for it (its banners, its bomb, its sound effects).
    pub fn themes_song(&mut self, t: &crate::model::Track, _at: f64) {
        let x = &mut self.themes.extras;
        if x.song != t.id {
            *x = Extras { song: t.id.clone(), seed: x.seed | 1, last_sfx: x.last_sfx, ..Default::default() };
        }
    }

    /// The tests' named steps: agent:Name (Tactical's Agent row).
    pub fn themes_named(&self, name: &str, arg: &str) -> Option<crate::Act> {
        (name == "agent").then(|| crate::Act::Set("Agent", arg.to_string()))
    }

    /// Every frame, a theme on (the page's skinTick): Redline's needle and dash, a chorus's banner (Tactical, Ops), Ops'
    /// final seconds, Spider's sound effects on the big kicks.
    pub fn themes_tick(&mut self, ctx: &egui::Context) {
        let Some(s) = self.theme() else { return };
        let (now, playing, kick) = (self.t, self.playing, if self.playing { self.kick } else { 0. });
        let (t, dur) = self.clock();
        match s.name {
            "Redline" => self.redline_tick(now, kick, t, dur),
            "Tactical" | "Ops" => {
                let (sec, _) = self.lyrics_sections();
                let x = &mut self.themes.extras;
                if let Some((k, name)) = sec.filter(|(k, _)| x.sec != Some(*k)) {
                    x.sec = Some(k);
                    let lower = name.to_lowercase();
                    if ["chorus", "hook", "drop"].iter().any(|w| lower.contains(w)) && !self.still {
                        let n = x.n;
                        x.n += 1;
                        x.banner = Some(if s.name == "Tactical" {
                            (["ACE", "CLUTCH", "FLAWLESS", "TEAM ACE", "THRIFTY"][n as usize % 5], if n % 5 == 0 { 1 } else { 0 }, now)
                        } else {
                            (if n % 2 == 1 { "ORANGE TEAM WINS" } else { "BLUE TEAM WINS" }, if n % 2 == 1 { 3 } else { 2 }, now) // (generic words: no game's own lines — Legal, 1.6.3)
                        });
                    }
                }
                if s.name == "Ops" && dur > 90. && dur - t < 40. && playing && !x.bomb {
                    x.bomb = true;
                    x.banner = Some(("FINAL 40 SECONDS", 4, now));
                }
            }
            "Spider" => self.spider_tick(now, kick),
            _ => {}
        }
        // (keep the frames coming while something moves on its own)
        let x = &self.themes.extras;
        if x.banner.as_ref().is_some_and(|b| now - b.2 < 2.7) || x.sfx.as_ref().is_some_and(|f| now - f.4 < 1.2) || self.themes.agent.moving(now) {
            ctx.request_repaint();
        }
    }

    /// Under the header and the stage (the page's z-index 1): Tactical's agent by the lyrics.
    pub fn themes_under(&mut self, ui: &mut egui::Ui, c: &Cx) {
        if self.theme().is_some_and(|s| s.name == "Tactical") && !(self.view() == "Visualiser" && !self.home && self.pl.current.is_some()) {
            self.agent_draw(ui, c);
        }
    }

    /// The mood button's words while Tactical or Ops (the round timer) or Redline (the dash) is on: how wide.
    pub fn themes_hud_w(&mut self, c: &Cx, room: f32) -> Option<f32> {
        self.themes.room = room;
        match self.theme()?.name {
            "Tactical" => Some(self.tactical_hud(c, None)),
            "Ops" => Some(self.ops_hud(c, None)),
            "Redline" => Some(self.redline_dash(c, None)),
            _ => None,
        }
    }

    /// Those drawn, from `at` (its left, the header's middle): false with no theme that has them.
    pub fn themes_hud(&mut self, c: &Cx, at: Pos2) -> bool {
        match self.theme().map(|s| s.name) {
            Some("Tactical") => self.tactical_hud(c, Some(at)),
            Some("Ops") => self.ops_hud(c, Some(at)),
            Some("Redline") => self.redline_dash(c, Some(at)),
            _ => return false,
        };
        true
    }

    /// Round the play button at `c` (Redline): the rev counter and its needle.
    pub fn themes_core(&self, p: &Painter, c: Pos2) {
        if self.theme().is_some_and(|s| s.name == "Redline") {
            redline::tacho(p, c, self.themes.extras.rev);
        }
    }

    /// Over the player: a chorus's banner (Tactical, Ops), Spider's sound effects, Redline's shift lights.
    pub fn themes_over(&mut self, p: &Painter, c: &Cx) {
        let Some(s) = self.theme() else { return };
        match s.name {
            "Tactical" | "Ops" => {
                if let Some((words, kind, at)) = self.themes.extras.banner {
                    let u = ((self.t - at) / 2.7) as f32;
                    if u < 1. {
                        if s.name == "Tactical" {
                            tactical::banner(p, c, words, kind, u);
                        } else {
                            ops::banner(p, c, words, kind, u);
                        }
                    }
                }
            }
            "Spider" if !self.home => {
                if let Some((words, at, turn, col, t0)) = self.themes.extras.sfx {
                    spider::sfx(p, c, words, at, turn, col, ((self.t - t0) / 1.2) as f32);
                }
            }
            "Redline" => redline::lights(p, c, self.themes.extras.rev),
            _ => {}
        }
    }

    /// For the tests: the theme, its scene and timeline, the faces, and its extras as they stand.
    pub fn themes_log(&self) -> Vec<String> {
        let held = crate::gfx::HELD.load(std::sync::atomic::Ordering::Relaxed);
        let Some(s) = self.theme() else {
            return vec![format!("   theme - | scene {} | bar {} | programs {held}", self.background(), self.bar())];
        };
        let x = &self.themes.extras;
        let bg = self.background();
        let seen = if self.themes.seen.0 == bg { self.themes.seen.1 } else { 0 };
        let mut out = vec![format!("   theme {} | scene {bg} | bar {} | q {} | face {} / {} / {} | drawn {seen} frames | programs {held}", s.name, self.bar(), self.bgq().name, s.faces[0], s.faces[1], s.faces[2])];
        let banner = x.banner.as_ref().map_or("-", |b| b.0);
        match s.name {
            "Tactical" => out.push(format!("   agent {} | pick {} | drawn {} | banner {banner} | still {}", self.themes.agent.cur.map_or("-", |a| AGENTS[a.0].name), self.agent_pref(), self.themes.agent.drawn(), self.themes.agent.still.map_or("-".into(), |r| format!("{:.2} {:.2} {:.2} {:.2}", r.min.x, r.min.y, r.width(), r.height())))),
            "Ops" => out.push(format!("   ops | banner {banner} | bomb {}", x.bomb)),
            "Spider" => out.push(format!("   sfx {}", if x.said.is_empty() { "-".to_string() } else { x.said.join(" ") })),
            "Redline" => out.push(format!("   dash | gear {} | kmh {} | rev {:.2} | race {}", if x.gear == 0 { "N".to_string() } else { x.gear.to_string() }, x.kmh, x.rev, self.race_ready())),
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // every theme is the page's: its scene built and checked with the rest (gfx.rs), its faces built in, its timeline
    // one of the theme's, Redline alone needing a quality
    #[test]
    fn every_theme_is_whole() {
        for s in &SKINS {
            assert!(gfx::scene(s.name).is_some(), "{}: no scene", s.name);
            assert!(BARS.contains(&s.bar), "{}: {}", s.name, s.bar);
            assert_eq!(s.needs.is_some(), s.name == "Redline");
            for f in s.faces {
                assert!(crate::fonts::has_family(f), "{}: {f} isn't built in", s.name);
            }
        }
        assert_eq!(bg_names(2, &["Smoke", "Aurora"]), ["Blocks", "Smoke", "Aurora"]);
        // (the banners' ease: CSS's own curve, its ends fixed; keyframes in between)
        assert!((bez(0.16, 1., 0.3, 1., 0.) - 0.).abs() < 1e-4 && (bez(0.16, 1., 0.3, 1., 1.) - 1.).abs() < 1e-4);
        assert!(bez(0.16, 1., 0.3, 1., 0.3) > 0.8);
        assert_eq!(keys(&[(0., 0.), (0.5, 1.), (1., 0.)], 0.5, |u| u), 1.);
    }

    // every theme's timeline draws, at the song's start, in the middle on a beat, at its end, and in a bar too narrow
    #[test]
    fn every_timeline_draws() {
        let ctx = egui::Context::default();
        let th = Th { bg: Color32::BLACK, a: Color32::RED, b: Color32::YELLOW, ink: Color32::WHITE };
        let _ = ctx.run_pass(egui::RawInput::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for style in BARS {
                for (w, frac, playing, kick) in [(1200., 0., false, 0.), (1200., 0.4, true, 0.9), (1200., 1., true, 1.), (9., 0.5, true, 0.5)] {
                    let r = Rect::from_min_size(pos2(40., 600.), vec2(w, 38.));
                    draw_bar(&p, &th, style, &Now { r, frac, playing, kick, ms: 12345., dt: 1. / 60., level: &|x| (x * 0.01).sin().abs(), dur: 240., id: "a", art: None, parts: &[] });
                }
            }
        });
    }

    // the page's words in a theme: its labels and the words in the page's own size at its size and spacing, a button's
    // words and words of a size of their own as they are; Tactical's titles in its poster face and in capitals, its rows
    // upright; Redline's rows upright and its title in italics; Blocks' song title its own size
    #[test]
    fn theme_words_as_the_page_sets_them() {
        use crate::ui::{lbl, txt};
        let sk = |n: &str| SKINS.iter().find(|s| s.name == n).unwrap();
        let (own, w) = (FontFamily::Proportional, Color32::WHITE);
        let fam = |f: (FontFamily, f32, f32)| format!("{:?}", f.0);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let st = sk("Stickman");
        assert!(near(face_in(st, &lbl("Label", w), own.clone()).1, 12.));
        assert_eq!(face_in(st, &lbl("Label", w), own.clone()).2, 0.02);
        assert!(near(face_in(st, &txt("05:12", 11., Fam::Mono, w), own.clone()).1, 12.));
        assert_eq!(face_in(st, &txt("Title", 10., Fam::Mono, w).ls(0.1), own.clone()).1, 10.);
        assert_eq!(face_in(st, &txt("Title", 10., Fam::Mono, w).ls(0.1), own.clone()).2, 0.1);
        assert_eq!(face_in(st, &lbl("Play all", w).el("btn"), own.clone()).1, 10.5);
        assert_eq!(face_in(sk("Ops"), &lbl("Label", w), own.clone()).1, 10.5);
        let tac = sk("Tactical");
        let title = txt("Song", 30., Fam::SerifI, w).el("title");
        assert!(fam(face_in(tac, &title, own.clone())).contains("face:0:Anton") && upper_in(tac, &title));
        assert!(fam(face_in(tac, &txt("Song", 30., Fam::SerifI, w).el("row"), own.clone())).contains("face:0:Chakra Petch"));
        let red = sk("Redline");
        assert!(fam(face_in(red, &txt("Song", 30., Fam::SerifI, w).el("row"), own.clone())).contains("face:0:"));
        assert!(fam(face_in(red, &title, own.clone())).contains("face:1:"));
        assert!((face_in(sk("Blocks"), &txt("Song", 35.84, Fam::SerifI, w).el("title"), own).1 - 38.4).abs() < 1e-3);
    }
}
