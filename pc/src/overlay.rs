// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The lyrics overlay (Settings › Lyrics overlay): only the line being sung, faint, over every app — a window with no
// buttons and no cover, never taking the focus or a click, never in the taskbar or Alt+Tab (overlay/win.rs) — but while
// it's being moved (Overlay place › Move it: dragged anywhere, the spot kept). Under it, fainter, the line after it (or
// the same line in Latin letters, or the one before, or nothing: Overlay next line); a line with word times is lit word
// by word as it's sung. Its own see-through, size, animation, font, backing and colour — and Customize's
// (knobs/overlay.rs): its width and alignment, the lines' gap and the next line's size, the colours of the words sung, to
// come and next, their edge, the backing's colour, see-through, corners and room; its exact place (dragging it fills it
// in), snapped while dragged, its screen; whether it stays while NetherFlow's own window is in front, while paused, and
// how long after a line's end; its letters' spacing, weight and capitals, how its words light up and the light's edge,
// the backing's shape, how far its lines move, Pop's tile, whether it hides over a game or a video full screen and
// fades under the pointer. Away while nothing plays, the song has no timed lyrics, or (unless picked otherwise)
// NetherFlow's own window is in front or the song's paused. This file: what Settings keeps, what's told to the window,
// and the layout, place and light (pure, so the tests can check them); the window itself is win.rs's.

#![cfg_attr(not(windows), allow(dead_code))]

use crate::{fonts, island, App};
use eframe::egui;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(windows)]
mod win;
#[cfg(windows)]
mod shape; // (Outline and Shadow from the letters' own shapes: win.rs's)
#[cfg(windows)]
mod frost; // (Overlay frost: Windows' own blur in the backing's box, on a window of its own under the words': win.rs's)
#[cfg(not(windows))]
mod win {
    // (no overlay but on Windows: what's said to it goes nowhere)
    pub fn post(_: super::Msg) {}
    pub fn start(_: bool, _: Box<dyn Fn(String) + Send>) {}
    pub fn full_front() -> bool {
        false
    }
}

/// What's said to the window.
pub enum Msg {
    Line(Option<Cur>),            // (the line to show, or none: away)
    Clock(f64, bool, [f32; 3]),   // (the lyrics' clock now, whether the song plays, the mood's colour)
    Look(Look),                   // (Settings' overlay rows)
    Font(Option<(Vec<u8>, u32)>), // (the overlay's font's file and face, for the line; none: the system's)
    Rows(Rows),                   // (Customize's for its lines: long ones, in turn, other scripts, two colours)
    Move(bool),                   // (Overlay place › Move it: it takes the pointer, to be dragged — or Done)
    Shot(String),                 // (the tests: what it drew, to a PNG)
    Drop((f32, f32)),             // (the tests: let go with its middle that share of the way across and down the main screen)
    Point(Option<(f32, f32)>),    // (the tests: the pointer taken as that share of the way across and down it; none: Windows' own, never in a test run)
}

pub const ROWS: [&str; 9] = ["Lyrics overlay", "Overlay place", "Overlay see-through", "Overlay size", "Overlay animation", "Overlay font", "Overlay next line", "Overlay backing", "Overlay colour"];
const PLACES: [&str; 4] = ["Top", "Middle", "Bottom", "Move it"];
const MOVING: &[&str] = &["Top", "Middle", "Bottom", "Done"];
const SEE: [&str; 9] = ["0%", "10%", "20%", "30%", "40%", "50%", "60%", "70%", "80%"];
/// Overlay alignment's choices, and the words' edge's (Overlay text edge; knobs/overlay.rs).
pub const ALIGNS: [&str; 4] = ["Centre", "Left", "Right", "Same as the lyrics"];
pub const EDGES: [&str; 4] = ["Soft", "Off", "Outline", "Shadow"];
/// The window's width at most, in its own units.
pub const MAXW: f32 = 1700.;
/// The soft edge's copies under the line and under the next line, as they always were: each one's offset, and how much
/// of the words' ink they have.
pub const SOFT: (f32, [(f32, f32); 4]) = (0.22, [(0., 1.5), (1.2, 0.), (-1.2, 0.), (0., -0.8)]);
pub const SOFT_NEXT: (f32, [(f32, f32); 3]) = (0.2, [(0., 1.4), (1.2, 0.), (-1.2, 0.)]);
/// The app's lyrics animations the overlay draws for its one line (by their names in Settings › Lyrics animation).
pub const ANIMS: [&str; 10] = ["Classic", "Scroll", "Pop", "Smear", "Glitch", "Wave", "Drift", "Lens", "Echo", "Stretch"];
pub const SAME: &str = "Same as the app";
/// Overlay animation's choices: Same as the app (your lyrics animation, where it's one of the first five), then each.
pub const ANIM_ROW: [&str; 11] = [SAME, "Classic", "Scroll", "Pop", "Smear", "Glitch", "Wave", "Drift", "Lens", "Echo", "Stretch"];
pub const SAME_FONT: &str = "Same as the lyrics";
/// Overlay next line's choices: what's under the sung line (Translation: word-timed lyrics alone carry one).
pub const SECOND: [&str; 5] = ["Next line", "Romanised line", "Previous line", "Translation", "Off"];
/// Overlay screen's choices: the main screen, the one NetherFlow's window is on, the second or third (pick()).
pub const SCREENS: [&str; 4] = ["Main", "The screen NetherFlow is on", "Screen 2", "Screen 3"];
/// Overlay weight's choices (Today's: Semibold in the system's font, Regular in the lyrics' own), Overlay highlight's
/// (light_as), Overlay backing shape's, Overlay animation strength's and how far each moves the lines (As now: as ever).
pub const WEIGHTS: [&str; 4] = ["Today's", "Regular", "Semibold", "Bold"];
pub const LIGHTS: [&str; 3] = ["Sweep", "Word by word", "Whole line"];
pub const SHAPES: [&str; 4] = ["One box", "A box per line", "Pill", "Strip across the screen"];
pub const STRENGTHS: [&str; 3] = ["As now", "Gentle", "Strong"];
pub const STRENGTH: [f32; 3] = [1., 0.5, 1.6];
/// How much of its ink it keeps while the pointer is over it (Overlay pointer fade).
pub const UNDER_POINTER: f32 = 0.15;

/// Where it was let go: win.rs's, taken and kept by ovl_tick.
static MOVED: Mutex<Option<Dropped>> = Mutex::new(None);

/// Where it was let go: its exact place on a screen Overlay screen can name (that choice, how far across and down in
/// hundredths: exact_of) — on one past the third, its middle by the pixels, as it was always kept.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dropped {
    At(u8, u32, u32),
    Px(i32, i32),
}

// (as the log says it)
impl std::fmt::Display for Dropped {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Dropped::At(s, x, y) => write!(f, "screen {} | at {x}% {y}%", SCREEN_LOG[*s as usize % 4]),
            Dropped::Px(x, y) => write!(f, "at {x},{y} px"),
        }
    }
}

// Overlay screen's choices as the log says them
const SCREEN_LOG: [&str; 4] = ["main", "app", "2", "3"];

/// What Settings and Customize picked, as the window needs it: where (0 top, 1 middle, 2 bottom, 3 where it was moved
/// to: its exact place — or, kept so by an older version and not changed since, its middle by the pixels: `spot`), how
/// much of it shows (1 less Overlay see-through), how big (its size, in the window's units), its animation (ANIMS), a
/// line under it, the backing, white; how wide (a share of the screen, MAXW at most), where its lines sit across (0
/// left … 1 right), the gap between them, the next line's size (a share of the line's); the sung words' colour, how much
/// of the ink the words still to sing and the next line have and their own colours (none: the sung words'); the edge
/// (EDGES), its colour and width; the backing's colour, see-through in its middle, corners and room beside the words;
/// its exact place (how far across and down: 0 … 1, exact_at), its screen (SCREENS: pick()), snapped while dragged; the
/// letters' spacing (a share of their size), weight (WEIGHTS), capitals; how the words light up (LIGHTS) and whether the
/// light's edge is soft; the backing's shape (SHAPES); how far the lines move (STRENGTH); Pop's tile's own colour (none:
/// as ever); whether it fades under the pointer; Windows' own frost in the backing's box (Overlay frost: frost.rs).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub place: u8,
    pub spot: Option<(i32, i32)>,
    pub ink: f32,
    pub size: f32,
    pub anim: u8,
    pub next: bool,
    pub backing: bool,
    pub bg: bool, // (the line's backing vocals, a row of their own under it: Customize › Lyrics › Backing vocals Small)
    pub white: bool,
    pub width: f32,
    pub align: f32,
    pub gap: f32,
    pub small: f32,
    pub sung: Paint,
    pub dim: f32,
    pub dim_rgb: Option<[f32; 3]>,
    pub nink: f32,
    pub next_rgb: Option<[f32; 3]>,
    pub edge: u8,
    pub edge_rgb: [f32; 3],
    pub edge_w: f32,
    pub back: Paint,
    pub see: f32,
    pub corner: f32,
    pub pad: f32,
    pub at: (f32, f32),
    pub screen: u8,
    pub snap: bool,
    pub spacing: f32,
    pub weight: u8,
    pub caps: bool,
    pub light: u8,
    pub soft: bool,
    pub shape: u8,
    pub strength: f32,
    pub tile: Option<[f32; 3]>,
    pub pointer: bool,
    pub frost: bool,
}

impl Default for Look {
    fn default() -> Look {
        let (sung, back) = (Paint::Tint, Paint::Rgb([0.; 3]));
        Look { place: 2, spot: None, ink: 0.7, size: 38., anim: 0, next: true, backing: false, bg: false, white: false, width: 1., align: 0.5, gap: 8., small: 0.55, sung, dim: 0.5, dim_rgb: None, nink: 0.42, next_rgb: None, edge: 0, edge_rgb: [0.; 3], edge_w: 1., back, see: 0.6, corner: 16., pad: 22., at: (0.5, 0.84), screen: 0, snap: false, spacing: 0., weight: 0, caps: false, light: 0, soft: false, shape: 0, strength: 1., tile: None, pointer: false, frost: false }
    }
}

impl Look {
    /// Its place as the log says it: the screen, the exact place (or an older version's spot, by the pixels), snapped.
    pub fn place_log(&self) -> String {
        let at = match self.spot {
            Some((x, y)) => format!("{x},{y} px"),
            None => format!("{}% {}%", (self.at.0 * 100.).round(), (self.at.1 * 100.).round()),
        };
        format!("screen {} | at {at} | snap {}", SCREEN_LOG[self.screen as usize % 4], if self.snap { "on" } else { "off" })
    }

    /// Its type, light, backing's shape, strength, Pop's tile and the pointer as the log says them.
    pub fn type_log(&self) -> String {
        let name = |list: &[&str], i: u8| list[(i as usize).min(list.len() - 1)].to_lowercase();
        let strength = STRENGTH.iter().position(|s| *s == self.strength).map_or(format!("{}", self.strength), |i| STRENGTHS[i].to_lowercase());
        format!(
            "type {}% {} {} | light {} {} | shape {} | strength {strength} | tile {} | pointer {}",
            (self.spacing * 100.).round(),
            name(&WEIGHTS, self.weight),
            if self.caps { "all capitals" } else { "as written" },
            name(&LIGHTS, self.light),
            if self.soft { "soft" } else { "sharp" },
            name(&SHAPES, self.shape),
            self.tile.map_or("mood".to_string(), hex),
            if self.pointer { "on" } else { "off" }
        )
    }
}

/// A colour as picked: the mood's, lightly (a quarter of it over white: the words' colour as it always was) or its own,
/// or one of its own.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Tint,
    Mood,
    Rgb([f32; 3]),
}

impl Paint {
    /// Its colour, the mood's being `mood`.
    pub fn of(self, mood: [f32; 3]) -> [f32; 3] {
        match self {
            Paint::Tint => mood.map(|c| 0.25 * c + 0.75),
            Paint::Mood => mood,
            Paint::Rgb(c) => c,
        }
    }
}

// (as the log says it)
impl std::fmt::Display for Paint {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Paint::Tint => f.write_str("tint"),
            Paint::Mood => f.write_str("mood"),
            Paint::Rgb(c) => f.write_str(&hex(*c)),
        }
    }
}

/// "#rrggbb".
pub fn hex(c: [f32; 3]) -> String {
    let b = c.map(|x| (x.clamp(0., 1.) * 255.).round() as u32);
    format!("#{:02x}{:02x}{:02x}", b[0], b[1], b[2])
}

// 0xrrggbb as a colour
fn rgb(x: u32) -> [f32; 3] {
    [(x >> 16) & 255, (x >> 8) & 255, x & 255].map(|b| b as f32 / 255.)
}

/// The line being sung: its words' times where the lyrics have them (word, start, end; NaN end: till the next word), the
/// line after it, its backing vocals as shown (each word's times: none while they're hidden).
#[derive(Clone, Debug, Default)]
pub struct Cur {
    pub text: String,
    pub t: f64,
    pub end: f64,
    pub words: Vec<(String, f64, f64)>,
    pub next: String,
    pub bg: Vec<(String, f64, f64)>,
}

// (by the bits: a line's end that's NaN — not said — is still the same line as it was)
impl PartialEq for Cur {
    fn eq(&self, o: &Cur) -> bool {
        let bits = |x: &Cur| (x.t.to_bits(), x.end.to_bits(), x.words.iter().map(|w| (w.1.to_bits(), w.2.to_bits())).collect::<Vec<_>>());
        let bg = |x: &Cur| x.bg.iter().map(|w| (w.0.clone(), w.1.to_bits(), w.2.to_bits())).collect::<Vec<_>>();
        self.text == o.text && self.next == o.next && bits(self) == bits(o) && bg(self) == bg(o)
    }
}

/// Customize's choices for its lines (knobs/overlay.rs), as the window needs them: a line too long for its width wrapped
/// onto two rows (else shrunk, then cut), the line after it waiting on the other row as big and sung there, other
/// scripts in the faces the lyrics draw them in (each script's: fonts::script_faces; none: the system's), the sung line
/// from one colour to another, left to right. Default: as it always was.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rows {
    pub wrap: bool,
    pub turn: bool,
    pub faces: Option<[Option<&'static str>; 12]>,
    pub two: Option<(Paint, Paint)>,
}

/// The room its Rows need past what the window has for its lines, a row of its words `one` tall (as laid out) and the
/// smaller line after it `small` (box_h's guess, or box_need's as laid out): a second row for a line on two; in turn, the
/// line after it as big as the sung one (on two rows too, wrapped) in place of the smaller one — none for neither, as it
/// always was.
pub fn rows_more(r: &Rows, one: f32, small: f32) -> f32 {
    let n = if r.wrap { 2. } else { 1. };
    (n - 1.) * one + if r.turn { n * one - small } else { 0. }
}

/// What it remembers while the app runs: App.ovl.
#[derive(Default)]
pub struct State {
    on: bool,
    started: bool,
    told: Option<Cur>, // (the line out on the window now; None: nothing out)
    at: Option<Instant>, // (when the clock was last told)
    was_front: bool,
    font: usize,
    rows: Option<Rows>, // (Customize's for its lines, last told)
    look: Option<Look>, // (the look last told)
    moving: bool,       // (Move it pressed, Done not yet)
    move_told: bool,
    told_playing: bool, // (whether the song played, as the clock last told it)
    exact: u64,         // (its exact place's changes so far, as last seen)
    full: (bool, Option<Instant>), // (a game or a video full screen in front, as last looked, and when: Overlay over full screen)
    full_test: Option<bool>,       // (the tests': island:ovlshot:full:<1|0>, in place of Windows' word)
    was_full: bool,
}

// ---- layout and light (pure) ----

/// Overlay see-through as kept (the old Very faint, Faint and Clear read as their nearest) — its choice, and how much of
/// its ink the lit words have then (the words still to come are half of it).
pub fn see_of(v: &str) -> (&'static str, f32) {
    let c = match v {
        "Very faint" => "50%",
        "Clear" => "0%",
        v => SEE.iter().copied().find(|s| *s == v).unwrap_or("30%"),
    };
    (c, 1. - c.trim_end_matches('%').parse::<f32>().unwrap_or(30.) / 100.)
}

/// The size a line of natural width `w` takes to stay within `max`: shrunk, never under 55 % (past that it's trimmed).
pub fn fit(size: f32, w: f32, max: f32) -> f32 {
    if w <= max || w <= 0. {
        size
    } else {
        size * (max / w).clamp(0.55, 1.)
    }
}

/// … and the room for the backing vocals' row under the line while they're shown (half the gap above it; DirectWrite's
/// lines are near 1.5 their size), whether this line has any or not: the window keeps its size line to line.
pub fn bg_h(l: &Look) -> f32 {
    if l.bg { l.size * l.small * 1.5 + 0.5 * l.gap } else { 0. }
}

/// The window's height for its look: the line, the gap, the fainter one under it, their room and the edge's.
pub fn box_h(l: &Look) -> f32 {
    l.size * 1.3 + l.gap + l.size * l.small * 1.3 + 28.
}

/// … and what its lines need, `h1` and `h2` tall as DirectWrite lays them out (most faces' lines are near 1.5 their size,
/// not box_h's 1.3: big sizes were cut off at the foot): 12 above them, the gap, and under them room for the lower one's
/// edge (as far down as its copies go: edge_copies), or for the backing's soft edge. The window is the taller of the two,
/// placed as box_h places it.
pub fn box_need(l: &Look, h1: f32, h2: f32) -> f32 {
    let (share, soft): (f32, &[(f32, f32)]) = if l.next { (SOFT_NEXT.0, &SOFT_NEXT.1) } else { (SOFT.0, &SOFT.1) };
    let mut down = edge_copies(l.edge, l.edge_w, soft, share).0.iter().fold(0f32, |m, c| m.max(c.1));
    if l.edge == 3 {
        // (Shadow, from the letters' own shapes: its soft tail, as far down as its blur reaches — shape.rs)
        let (_, dy, sigma) = shadow_of(l.edge_w);
        down = down.max(dy + 3. * sigma);
    }
    let under = if l.backing { (down + 2.).max(11.) } else { down + 2. };
    12. + h1 + if l.next { l.gap + h2 } else { 0. } + under
}

/// The soft shadow for an edge `w` wide (Overlay text edge Shadow, from the letters' own shapes: shape.rs): how far right
/// and down it lies (today's copies' place) and how soft it is (its Gaussian's σ, in the window's units).
pub fn shadow_of(w: f32) -> (f32, f32, f32) {
    (0.5 * w, w, 0.5 + 0.35 * w)
}

/// The window's width on a screen `mw` wide (in its units): Overlay width's share of the screen, MAXW at most.
pub fn win_w(mw: f32, width: f32) -> f32 {
    mw.min(MAXW) * width
}

/// A line `w` wide's left and right edges on a window `win` wide, aligned `f` (0 left … 1 right) in the room 60 in from
/// each side — in the middle exactly where it always was: (win − w) / 2 and (win + w) / 2.
pub fn across(win: f32, w: f32, f: f32) -> (f32, f32) {
    let m = 60. * (1. - 2. * f);
    ((win - w) * f + m, win * f + w * (1. - f) + m)
}

/// The words' edge (EDGES), `w` wide: the copies of them drawn under them — each one's offset and how much of the
/// words' ink it has — and whether they go in a layer of their own (Outline: copies all round, never darker where they
/// overlap). Soft is the line's own copies (`soft`, at `share`) — at width 1 as it always was —, then rings of them
/// further out, fainter, to its width; Shadow a soft copy down and a little right.
pub fn edge_copies(edge: u8, w: f32, soft: &[(f32, f32)], share: f32) -> (Vec<(f32, f32, f32)>, bool) {
    let round = |n: usize, r: f32, turn: f32| (0..n).map(move |i| (i as f32 + turn) * std::f32::consts::TAU / n as f32).map(move |t| (r * t.cos(), r * t.sin(), 1.));
    match edge {
        1 => (vec![], false),
        2 => (round(8, w, 0.).chain(round(if w >= 2. { 8 } else { 0 }, w * 0.5, 0.5)).collect(), true),
        3 => ([(0., 0.), (0.6, 0.), (-0.6, 0.), (0., 0.6), (0., -0.6)].iter().map(|&(dx, dy)| (0.5 * w + dx, w + dy, 0.3)).collect(), false),
        _ => {
            let n = w.round().max(1.) as usize;
            let copies = (1..=n).flat_map(|r| soft.iter().map(move |&(dx, dy)| (dx * r as f32, dy * r as f32, share * ((n + 1 - r) as f32 / n as f32))));
            (copies.collect(), false)
        }
    }
}

/// The soft backing's five rings' share each — the first its box's, the rest its soft edge's, 2 apart further out —
/// for its see-through in its middle (`see`, 0 … 0.9): as it always was at 60 % (0.1 each: 59 % in the middle shows
/// through), solid at 0 %; its edge never harder than it was, so its corners and room are what's picked at every one.
pub fn rings(see: f32) -> [f32; 5] {
    if see == 0.6 {
        return [0.1; 5]; // (exactly as it was)
    }
    let clear = see.clamp(0., 1.) * (0.9f32.powi(5) / 0.6); // (what shows through its middle)
    let edge = (1. - clear.powf(0.2)).min(0.1);
    [(1. - clear / (1. - edge).powi(4)).clamp(0., 1.), edge, edge, edge, edge]
}

/// The window's top, on a screen `mon_h` tall, for a box `h` tall: near the top, in the middle, or near the bottom (above
/// the taskbar) — the box grown `more` further down as placed (taller faces' room: Rows) —, and whole in the screen's room
/// for windows (`work`: its top and bottom, down from the screen's top) as far as it goes.
pub fn top_of(place: u8, mon_h: f32, h: f32, more: f32, work: (f32, f32)) -> f32 {
    let top = match place {
        0 => mon_h * 0.07,
        1 => (mon_h - h) / 2.,
        _ => mon_h * 0.86 - h,
    };
    top.min(work.1 - h - more).max(work.0)
}

/// The window's top left for the spot it was moved to (its middle, `c`), on a screen `r` (left, top, right, bottom): the
/// middle kept on that screen — gone screens' spots come back onto the one there is.
pub fn spot_at(c: (i32, i32), r: (i32, i32, i32, i32), px: (i32, i32)) -> (i32, i32) {
    (c.0.clamp(r.0, r.2 - 1) - px.0 / 2, c.1.clamp(r.1, r.3 - 1) - px.1 / 2)
}

/// The window's top left at its exact place (Overlay across and down: `at`, 0 … 1) on a screen `r` (left, top, right,
/// bottom), the window `px` big: 0 its left or top edge on the screen's, 1 its right or bottom edge on the screen's, ½ in
/// the middle — whole on the screen at every one.
pub fn exact_at(at: (f32, f32), r: (i32, i32, i32, i32), px: (i32, i32)) -> (i32, i32) {
    let along = |a: i32, b: i32, n: i32, f: f32| a + ((b - a - n).max(0) as f32 * f.clamp(0., 1.)).round() as i32;
    (along(r.0, r.2, px.0, at.0), along(r.1, r.3, px.1, at.1))
}

/// … and back (dragged there): how far across and down a window with its top left at `pos` is, in whole hundredths (0
/// to 100: past an edge, that edge's); half way where it can't move (as wide or tall as the screen).
pub fn exact_of(pos: (i32, i32), r: (i32, i32, i32, i32), px: (i32, i32)) -> (u32, u32) {
    let along = |p: i32, a: i32, b: i32, n: i32| if b - a - n <= 0 { 50 } else { ((p - a) as f32 / (b - a - n) as f32 * 100.).round().clamp(0., 100.) as u32 };
    (along(pos.0, r.0, r.2, px.0), along(pos.1, r.1, r.3, px.1))
}

// the screens' places in the list, in Overlay screen's order: the main one, then the others by Windows' number for them
pub fn order(all: &[(bool, u32)]) -> Vec<usize> {
    let mut o: Vec<usize> = (0..all.len()).collect();
    o.sort_by_key(|&i| (!all[i].0, all[i].1));
    o
}

/// Which screen it goes on, each given as (whether it's the main one, Windows' number for it): Overlay screen's pick
/// (SCREENS: the main one, NetherFlow's — `app`, the one its window is on —, the second, the third) — the main one when
/// there's no such screen.
pub fn pick(all: &[(bool, u32)], screen: u8, app: Option<usize>) -> usize {
    let o = order(all);
    let main = o.first().copied().unwrap_or(0);
    match screen {
        1 => app.filter(|&a| a < all.len()).unwrap_or(main),
        2 | 3 => o.get(screen as usize - 1).copied().unwrap_or(main),
        _ => main,
    }
}

/// The choice that names screen `i` (dragged onto it): the one picked now (`now`) if it's that screen, else the main
/// one, the second, the third; none for a screen past the third.
pub fn named(all: &[(bool, u32)], i: usize, now: u8, app: Option<usize>) -> Option<u8> {
    if pick(all, now, app) == i {
        return Some(now);
    }
    match order(all).iter().position(|&j| j == i)? {
        0 => Some(0),
        p @ 1..=2 => Some(p as u8 + 1),
        _ => None,
    }
}

/// Snapped while dragged (Overlay snap): how far to move a window `w` (left, top, right, bottom) so its middle is on a
/// middle line of the screen (`scr`), or a side on an edge of it (`work`: the screen less the taskbar) — each way the
/// nearest within `d`, else not at all.
pub fn snap(w: (i32, i32, i32, i32), scr: (i32, i32, i32, i32), work: (i32, i32, i32, i32), d: i32) -> (i32, i32) {
    let near = |c: [i32; 3]| c.into_iter().filter(|v| v.abs() <= d).min_by_key(|v| v.abs()).unwrap_or(0);
    (near([(scr.0 + scr.2) / 2 - (w.0 + w.2) / 2, work.0 - w.0, work.2 - w.2]), near([(scr.1 + scr.3) / 2 - (w.1 + w.3) / 2, work.1 - w.1, work.3 - w.3]))
}

/// A window (left, top, right, bottom) over the whole of a screen: a game or a video full screen (Overlay over full
/// screen), borderless or a little past its edges.
pub fn covers(w: (i32, i32, i32, i32), scr: (i32, i32, i32, i32)) -> bool {
    w.0 <= scr.0 && w.1 <= scr.1 && w.2 >= scr.2 && w.3 >= scr.3
}

/// A spring's step (0 to 1, past it a little once, settled by .3 s): a word popping up as it's sung (Pop).
pub fn spring(t: f64) -> f32 {
    if t <= 0. {
        return 0.;
    }
    let (z, w, t) = (0.55f32, 32f32, t as f32);
    let wd = w * (1. - z * z).sqrt();
    1. - (-z * w * t).exp() * ((wd * t).cos() + z * w / wd * (wd * t).sin())
}

/// Where each word starts and how long it is, in UTF-16 units of the line's text (what DirectWrite counts in), found one
/// after the other; None when the words aren't the line's (then no word light: the line is lit whole).
pub fn spans(text: &str, words: &[(String, f64, f64)]) -> Option<Vec<(u32, u32)>> {
    let (mut at, mut u, mut out) = (0usize, 0u32, Vec::new());
    for (w, _, _) in words {
        let w = w.trim();
        let i = text[at..].find(w).filter(|_| !w.is_empty())? + at;
        u += text[at..i].encode_utf16().count() as u32;
        let n = w.encode_utf16().count() as u32;
        out.push((u, n));
        u += n;
        at = i + w.len();
    }
    Some(out)
}

/// How far the light is at `now`: the word it's in (or the last one passed) and how far through that word (0 … 1); None
/// before the first word. A word with no end lasts till the next one's start, the last till the line's end.
pub fn light(words: &[(String, f64, f64)], end: f64, now: f64) -> Option<(usize, f32)> {
    let mut at = None;
    for (i, (_, t, _)) in words.iter().enumerate() {
        if now < *t {
            break;
        }
        let e = word_end(words, end, i);
        at = Some((i, (((now - t) / (e - t).max(0.05)).clamp(0., 1.)) as f32));
    }
    at
}

/// The light as Overlay highlight shows it (LIGHTS): swept through each word as it's sung (light()), or each word lit
/// whole as it starts. (Whole line: no light — the line lit whole, as one with no word times: by_word.)
pub fn light_as(how: u8, words: &[(String, f64, f64)], end: f64, now: f64) -> Option<(usize, f32)> {
    light(words, end, now).map(|(i, f)| (i, if how == 1 { 1. } else { f }))
}

/// Whether its words light up one by one (Overlay highlight Sweep or Word by word), where the lyrics have their times.
pub fn by_word(how: u8) -> bool {
    how != 2
}

/// Word i's end: its own, else the next one's start, the last's the line's end (or 0.6 s on).
pub fn word_end(words: &[(String, f64, f64)], end: f64, i: usize) -> f64 {
    let (t, e) = (words[i].1, words[i].2);
    if e.is_nan() {
        words.get(i + 1).map_or(if end.is_nan() { t + 0.6 } else { end }, |n| n.1)
    } else {
        e
    }
}

// ---- Settings ----

fn index(list: &[&str], v: &str, first: usize) -> u8 {
    list.iter().position(|x| *x == v).unwrap_or(first) as u8
}

/// Overlay font's choices: as the lyrics, the app's typefaces, the user's own fonts (as Settings › Lyrics font has them).
fn font_names() -> &'static [&'static str] {
    let mut v = vec![SAME_FONT];
    v.extend(fonts::PAIRS.iter().map(|p| p.name));
    v.extend(fonts::row_names(&[]).iter().copied().filter(|n| *n != fonts::CHOOSE && *n != fonts::REMOVE));
    crate::pfind::names(v)
}

// its exact place's knobs, as a drag fills them in (ovl_dropped)
const EXACT: [&str; 3] = ["Overlay across", "Overlay down", "Overlay screen"];

/// The look from what's kept (`st`), Customize's choices (`knob`: a knob's value by its name; `own`: a colour row's own
/// colour while Yours is picked) and the lyrics' alignment (Same as the lyrics). A spot an older version kept by the
/// pixels is in force till its exact place is first changed.
fn look_of(st: &crate::store::Store, knob: &dyn Fn(&str) -> String, own: &dyn Fn(&str) -> Option<u32>, lyrics_align: &str) -> Look {
    let spot = st.get("netherflow.ovlspot").split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)));
    let untouched = EXACT.iter().filter_map(|l| crate::knobs::find(l)).all(|k| st.get(k.key).is_empty());
    let anim = match st.get("netherflow.ovlanim") {
        SAME => ANIMS[index(&ANIMS[..5], crate::lyrics::anim::pick(st), 0) as usize], // (the app's own, where the overlay had it before its five newer ones: else Classic)
        v => v,
    };
    let num = |l: &str| knob(l).parse::<f32>().unwrap_or(0.);
    let own = |l: &str| own(l).map(rgb);
    let colour = knob("Overlay colour");
    Look {
        place: match st.get("netherflow.ovlplace") {
            "Top" => 0,
            "Middle" => 1,
            "Move it" => 3,
            _ => 2,
        },
        spot: spot.filter(|_| untouched && st.get("netherflow.ovlplace") == "Move it"),
        ink: see_of(st.get("netherflow.ovlfaint")).1,
        size: num("Overlay size"),
        anim: index(&ANIMS, anim, 0),
        next: knob("Overlay next line") != "Off",
        backing: st.get("netherflow.ovlback") == "Soft",
        bg: knob("Backing vocals") == "Small",
        white: colour == "White",
        width: num("Overlay width") / 100.,
        align: match knob("Overlay alignment").as_str() {
            "Left" => 0.,
            "Right" => 1.,
            "Same as the lyrics" => match lyrics_align {
                "Center" => 0.5,
                "Right" => 1.,
                _ => 0.,
            },
            _ => 0.5,
        },
        gap: num("Overlay line gap"),
        small: num("Overlay next line size") / 100.,
        sung: match colour.as_str() {
            "White" => Paint::Rgb([1.; 3]),
            "Full mood" => Paint::Mood,
            "Yours" => own("Overlay colour").map_or(Paint::Tint, Paint::Rgb),
            _ => Paint::Tint,
        },
        dim: num("Overlay words to come") / 100.,
        dim_rgb: own("Overlay words to come colour"),
        nink: num("Overlay next line brightness") / 100.,
        next_rgb: own("Overlay next line colour"),
        edge: index(&EDGES, &knob("Overlay text edge"), 0),
        edge_rgb: own("Overlay edge colour").unwrap_or([0.; 3]),
        edge_w: num("Overlay edge width"),
        back: if knob("Overlay backing colour") == "Mood" { Paint::Mood } else { Paint::Rgb(own("Overlay backing colour").unwrap_or([0.; 3])) },
        see: num("Overlay backing see-through") / 100.,
        corner: num("Overlay backing corners"),
        pad: num("Overlay backing padding"),
        at: (num("Overlay across") / 100., num("Overlay down") / 100.),
        screen: index(&SCREENS, &knob("Overlay screen"), 0),
        snap: knob("Overlay snap") == "On",
        spacing: num("Overlay letter spacing") / 100.,
        weight: index(&WEIGHTS, &knob("Overlay weight"), 0),
        caps: knob("Overlay capitals") == "All capitals",
        light: index(&LIGHTS, &knob("Overlay highlight"), 0),
        soft: knob("Overlay sweep edge") == "Soft",
        shape: index(&SHAPES, &knob("Overlay backing shape"), 0),
        strength: STRENGTH[index(&STRENGTHS, &knob("Overlay animation strength"), 0) as usize],
        tile: own("Overlay Pop tile"),
        pointer: knob("Overlay pointer fade") == "On",
        frost: knob("Overlay frost") == "Frost",
    }
}

/// Customize's choices for its lines (Rows) from its knobs (`knob`, `own`: as look_of's), the sung words' colour (`sung`:
/// Overlay left colour's Same) and the font's pair (`k`: its faces for other scripts).
fn rows_of(knob: &dyn Fn(&str) -> String, own: &dyn Fn(&str) -> Option<u32>, sung: Paint, k: usize) -> Rows {
    let own = |l: &str| own(l).map(|c| Paint::Rgb(rgb(c)));
    Rows {
        wrap: knob("Overlay long lines") == "Wrap onto two rows",
        turn: knob("Overlay lines in turn") == "On" && knob("Overlay next line") == "Next line",
        faces: (knob("Overlay other scripts") == "The app's own").then(|| fonts::script_faces(k)),
        two: (knob("Overlay two colours") == "Gradient").then(|| (own("Overlay left colour").unwrap_or(sung), own("Overlay right colour").unwrap_or(Paint::Mood))),
    }
}

impl App {
    fn ovl_look(&self) -> Look {
        let lyrics_align = self.part_row("Lyrics alignment").unwrap_or_default();
        look_of(&self.store, &|l: &str| self.knob(l), &|l: &str| self.knob_rgb(l), &lyrics_align)
    }

    // the font the overlay's line is in: the lyrics' own, or the one picked for it
    fn ovl_font(&self) -> usize {
        match self.store.get("netherflow.ovlfont") {
            "" | SAME_FONT => fonts::in_use(),
            v => fonts::pair_k(v),
        }
    }

    /// Once, as the app starts (and as Settings are read again): what was kept is read back.
    pub fn ovl_start(&mut self) {
        self.ovl.on = self.store.get("netherflow.ovl") == "On";
    }

    /// A Settings row of this part's: its choice in force.
    pub fn ovl_row(&self, label: &str) -> Option<String> {
        if !cfg!(windows) || !ROWS.contains(&label) {
            return None;
        }
        let (l, st) = (self.ovl_look(), &self.store);
        Some(match label {
            "Lyrics overlay" => if self.ovl.on { "On" } else { "Off" }.to_string(),
            "Overlay place" if self.ovl.moving => "Done".into(),
            "Overlay place" => PLACES[l.place.min(3) as usize].to_string(),
            "Overlay see-through" => see_of(st.get("netherflow.ovlfaint")).0.to_string(),
            "Overlay animation" if st.get("netherflow.ovlanim") == SAME => SAME.into(),
            "Overlay animation" => ANIMS[l.anim as usize].to_string(),
            "Overlay font" => match st.get("netherflow.ovlfont") {
                "" => SAME_FONT,
                v => v,
            }
            .to_string(),
            "Overlay backing" => if l.backing { "Soft" } else { "Off" }.to_string(),
            _ => return None, // (Overlay size, next line and colour: Customize's now — knobs.rs, knobs/overlay.rs)
        })
    }

    /// Settings' rows: the overlay's options show while it's on; Done while it's being moved; its fonts as they are.
    pub fn ovl_rows(&self, out: &mut Vec<crate::settings::Row>) {
        out.retain(|r| r.label == "Lyrics overlay" || !ROWS.contains(&r.label) || self.ovl.on);
        for r in out.iter_mut() {
            match r.label {
                "Overlay place" if self.ovl.moving => r.kind = crate::settings::Kind::Seg(MOVING),
                "Overlay font" => r.kind = crate::settings::Kind::Seg(font_names()),
                _ => {}
            }
        }
    }

    /// A choice pressed on one of its rows: done and kept (the window told on the next frame).
    pub fn ovl_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        if !cfg!(windows) {
            return false;
        }
        let key = match label {
            "Lyrics overlay" if ["Off", "On"].contains(&v) => {
                self.ovl.on = v == "On";
                self.ovl.moving &= self.ovl.on;
                self.store.set("netherflow.ovl", if self.ovl.on { "On" } else { "" });
                return true;
            }
            "Overlay place" if v == "Move it" || v == "Done" => {
                self.ovl.moving = v == "Move it"; // (kept as it's let go: ovl_tick)
                return true;
            }
            "Overlay place" if PLACES.contains(&v) => {
                self.ovl.moving = false;
                "netherflow.ovlplace"
            }
            "Overlay see-through" if SEE.contains(&v) => "netherflow.ovlfaint",
            "Overlay animation" if v == SAME || ANIMS.contains(&v) => "netherflow.ovlanim",
            "Overlay font" if v == SAME_FONT || font_names().contains(&v) => "netherflow.ovlfont",
            "Overlay backing" if ["Off", "Soft"].contains(&v) => "netherflow.ovlback",
            _ => return false,
        };
        self.store.set(key, v);
        true
    }

    // let go where it was dragged (or where an older version's spot put it, once: win.rs): its exact place and screen
    // filled in — on a screen past the third, its middle by the pixels, as before —, and Move it picked
    fn ovl_dropped(&mut self, d: Dropped) {
        let (spot, vals) = match d {
            Dropped::At(s, x, y) => (String::new(), [x.to_string(), y.to_string(), SCREENS[s as usize % 4].to_string()]),
            Dropped::Px(x, y) => (format!("{x},{y}"), EXACT.map(|l| crate::knobs::find(l).map_or(String::new(), |k| k.today.to_string()))),
        };
        for (l, v) in EXACT.iter().zip(&vals) {
            self.knobs_put(l, v);
        }
        self.store.set("netherflow.ovlspot", spot);
        self.store.set("netherflow.ovlplace", "Move it");
        self.note(format!("overlay kept {d}"));
    }

    // a game or a video full screen in front of its screen (Overlay over full screen: Hide): Windows' word, looked at
    // twice a second — never in a test run, whose are the tests' (island:ovlshot:full) —, and again till it's gone
    fn ovl_full(&mut self, ctx: &egui::Context) -> bool {
        if let Some(t) = self.ovl.full_test {
            return t;
        }
        if self.ovl.full.1.is_none_or(|t| t.elapsed() >= Duration::from_millis(500)) {
            self.ovl.full = (!self.o.offscreen && win::full_front(), Some(Instant::now()));
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        self.ovl.full.0
    }

    /// Every frame: the window made once it's wanted, and told the look, the line being sung (when they change) and the
    /// clock (four times a second while it's out, and at once as the song's played or paused).
    pub fn ovl_tick(&mut self, ctx: &egui::Context) {
        if !cfg!(windows) {
            return;
        }
        if let Some(d) = MOVED.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.ovl_dropped(d); // (dragged there and let go: kept)
        }
        // (its exact place picked: put there — Move it —, as a drag puts it; put back to today's, as by a reset: not)
        let keys = [EXACT[0], EXACT[1]].map(|l| crate::knobs::find(l).map_or("", |k| k.key));
        let rev = keys.iter().map(|k| self.store.rev(k)).sum();
        if rev != self.ovl.exact {
            self.ovl.exact = rev;
            if keys.iter().any(|k| !self.store.get(k).is_empty()) {
                self.store.set("netherflow.ovlspot", "");
                self.store.set("netherflow.ovlplace", "Move it");
            }
        }
        let on = self.ovl.on && self.pl.current.is_some();
        let front = on && self.knob("Overlay with NetherFlow in front") == "Hide" && self.nf_front(ctx, self.ovl.was_front);
        self.ovl.was_front = front;
        let full = on && self.knob("Overlay over full screen") == "Hide" && self.ovl_full(ctx);
        if full != self.ovl.was_full {
            self.ovl.was_full = full;
            self.note(format!("overlay full screen {}", full as u8));
        }
        let want = on && !front && !full && (self.playing || self.knob("Overlay when paused") == "Keep the line");
        let cur = if want {
            let between = self.knob("Overlay between lines");
            let wait = match between.as_str() {
                "Never hide" => None,
                "Hide after" => Some(self.knob_f("Overlay hides after") as f64),
                _ => Some(4.), // (today's: 4 s after the line's end, at a break at once)
            };
            self.lyrics_overlay(index(&SECOND, &self.knob("Overlay next line"), 0), wait, between == "Hide")
        } else {
            None
        };
        let idle = cur.is_none() && self.ovl.told.is_none() && !self.ovl.moving && !self.ovl.move_told;
        if idle && !self.ovl.started {
            return;
        }
        if !self.ovl.started {
            self.ovl.started = true;
            let (tx, c, off) = (self.tx.clone(), self.ctx.clone(), self.o.offscreen);
            win::start(off, Box::new(move |s| {
                let _ = tx.send(crate::Msg::Island(island::Msg::Said(s)));
                c.request_repaint();
            }));
            self.ovl.font = usize::MAX;
        }
        let look = self.ovl_look();
        if self.ovl.look != Some(look) {
            self.ovl.look = Some(look);
            win::post(Msg::Look(look));
        }
        if self.ovl.moving != self.ovl.move_told {
            self.ovl.move_told = self.ovl.moving;
            win::post(Msg::Move(self.ovl.moving));
        }
        if idle {
            return;
        }
        let font = self.ovl_font();
        if self.ovl.font != font {
            self.ovl.font = font;
            win::post(Msg::Font(fonts::chain(self.ovl.font, 0, 0).into_iter().find_map(fonts::opened).map(|d| ((*d.font).as_ref().to_vec(), d.index))));
        }
        let rows = rows_of(&|l: &str| self.knob(l), &|l: &str| self.knob_rgb(l), look.sung, font);
        if self.ovl.rows != Some(rows) {
            self.ovl.rows = Some(rows);
            win::post(Msg::Rows(rows));
        }
        if cur != self.ovl.told {
            win::post(Msg::Line(cur.clone()));
            self.ovl.at = None;
        }
        if cur.is_some() || self.ovl.moving {
            if self.ovl.at.is_none_or(|a| a.elapsed() >= Duration::from_millis(250)) || self.ovl.told_playing != self.playing {
                (self.ovl.at, self.ovl.told_playing) = (Some(Instant::now()), self.playing);
                win::post(Msg::Clock(self.lyrics_clock(), self.playing, [self.pal[1][0], self.pal[1][1], self.pal[1][2]]));
            }
            if self.playing || self.ovl.moving {
                ctx.request_repaint_after(Duration::from_millis(150)); // (a line change reaches it within that, NetherFlow behind or not; paused, its line holds still)
            }
        }
        self.ovl.told = cur;
    }

    /// The tests' (island:ovlshot:<file>): what the overlay drew, to a PNG — or (island:ovlshot:drop:<x>:<y>) it let go
    /// with its middle that share of the way across and down the main screen, as if dragged there; (…:ptr:<x>:<y>) the
    /// pointer taken as that share of the way across and down it (anything else: none, the real one never read in a
    /// test); (…:full:<1|0>) a game full screen in front of it, or none (anything else: Windows' word).
    pub fn ovl_shot(&mut self, file: String) {
        let two = |r: &str| r.split_once(':').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        if let Some(r) = file.strip_prefix("full:") {
            self.ovl.full_test = ["0", "1"].iter().position(|v| *v == r).map(|i| i == 1);
            return;
        }
        if let Some(r) = file.strip_prefix("ptr:") {
            return win::post(Msg::Point(two(r)));
        }
        let drop = file.strip_prefix("drop:").and_then(two);
        win::post(drop.map_or(Msg::Shot(file), Msg::Drop));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ws(v: &[(&str, f64, f64)]) -> Vec<(String, f64, f64)> {
        v.iter().map(|x| (x.0.to_string(), x.1, x.2)).collect()
    }

    // a line shrinks to fit, to 55 % at the most
    #[test]
    fn fits() {
        assert_eq!(fit(38., 500., 800.), 38.);
        assert!((fit(38., 1000., 800.) - 30.4).abs() < 0.01);
        assert!((fit(38., 4000., 800.) - 38. * 0.55).abs() < 0.01);
    }

    // the window sits near the top, in the middle, near the bottom, always whole on the screen
    #[test]
    fn places() {
        let (h, all, bar) = (box_h(&Look::default()), (0., 1080.), (0., 1032.));
        for p in 0..3 {
            let y = top_of(p, 1080., h, 0., all);
            assert!(y >= 0. && y + h <= 1080., "{p} {y}");
            assert_eq!(top_of(p, 1080., h, 0., bar), y, "{p}: as it always was, above a taskbar");
        }
        assert!(top_of(0, 1080., h, 0., all) < top_of(1, 1080., h, 0., all) && top_of(1, 1080., h, 0., all) < top_of(2, 1080., h, 0., all));
        // (taller faces' room: grown downward, placed as it was — its lines where they were —, as far as the taskbar; a box
        // taller than its place leaves room for — two rows in turn, in a tall face —: whole on the screen still, or from
        // its top where it's taller than the screen)
        for p in 0..3 {
            assert_eq!(top_of(p, 1080., h, 46., bar), top_of(p, 1080., h, 0., bar));
        }
        assert_eq!(top_of(2, 1080., 113., 200., bar), 719.);
        assert_eq!(top_of(2, 1080., 600., 400., all), 80.);
        assert_eq!([top_of(0, 1080., 1040., 0., all), top_of(1, 1080., 1040., 0., all), top_of(2, 1080., 1040., 0., all)], [40., 20., 0.]);
        assert_eq!([top_of(0, 1080., 900., 324., all), top_of(1, 1080., 900., 324., all), top_of(2, 1080., 900., 324., all)], [0., 0., 0.]);
    }

    // a spot it was moved to: its middle there; a spot off every screen there is comes back onto this one
    #[test]
    fn spots() {
        let r = (0, 0, 1920, 1080);
        assert_eq!(spot_at((960, 200), r, (1700, 120)), (110, 140));
        assert_eq!(spot_at((5000, -300), r, (1700, 120)), (1919 - 850, -60));
    }

    // its exact place: 0 an edge on the screen's, 100 the other, 50 the middle — whole on the screen at each, on a screen
    // anywhere; as wide as the screen it stays put across; and back from where it was let go, in whole hundredths
    #[test]
    fn spot_from_exact_place() {
        let (r, px) = ((0, 0, 1920, 1080), (1700, 113));
        assert_eq!([(0., 0.), (1., 1.), (0.5, 0.5)].map(|a| exact_at(a, r, px)), [(0, 0), (220, 967), (110, 484)]);
        assert_eq!(exact_at((0.25, 0.85), (-1280, 200, 0, 1224), (640, 100)), (-1280 + 160, 200 + 785));
        assert_eq!(exact_at((0.9, 0.1), (0, 0, 1280, 800), (1280, 113)).0, 0);
        assert_eq!(exact_at((2., -1.), r, px), (220, 0), "kept on the screen");
        for at in [(0u32, 0u32), (13, 77), (50, 85), (100, 100)] {
            let pos = exact_at((at.0 as f32 / 100., at.1 as f32 / 100.), r, px);
            assert_eq!(exact_of(pos, r, px), at, "{at:?} there and back");
        }
        assert_eq!((exact_of((-500, 5000), r, px), exact_of((0, 0), (0, 0, 1280, 800), (1280, 113))), ((0, 100), (50, 0)));
    }

    // which screen: the main one first wherever it's listed, then the others by Windows' number; NetherFlow's where its
    // window is; a screen there isn't, the main one — and dragged onto a screen, the choice that names it (the one picked
    // kept if it's that one; past the third, none)
    #[test]
    fn the_screen_pick() {
        let three = [(false, 3), (true, 2), (false, 1)];
        assert_eq!([0u8, 2, 3].map(|s| pick(&three, s, None)), [1, 2, 0]);
        assert_eq!((pick(&three, 1, Some(2)), pick(&three, 1, None), pick(&three, 1, Some(9))), (2, 1, 1));
        let one = [(true, 1)];
        assert_eq!([0u8, 1, 2, 3].map(|s| pick(&one, s, None)), [0; 4]);
        assert_eq!((pick(&[], 2, None), pick(&[(false, 1), (false, 2)], 0, None)), (0, 0), "none main: the first by number");
        assert_eq!([0usize, 1, 2].map(|i| named(&three, i, 0, None)), [Some(3), Some(0), Some(2)]);
        assert_eq!((named(&three, 2, 1, Some(2)), named(&three, 1, 3, None)), (Some(1), Some(0)), "NetherFlow's kept on its screen");
        assert_eq!(named(&[(true, 1), (false, 2), (false, 3), (false, 4)], 3, 0, None), None);
    }

    // snapped while dragged: its middle onto the screen's middle lines, a side onto an edge of its work area, the nearest
    // within reach each way, else as it is
    #[test]
    fn snaps() {
        let (scr, work) = ((0, 0, 1920, 1080), (0, 0, 1920, 1040));
        assert_eq!(snap((105, 400, 1805, 513), scr, work, 12), (5, 0), "across the middle");
        assert_eq!(snap((8, 920, 1708, 1033), scr, work, 12), (-8, 7), "onto the left and the taskbar's edge");
        assert_eq!(snap((300, 480, 1000, 593), scr, work, 12), (0, 4), "down the middle");
        assert_eq!(snap((300, 300, 1000, 413), scr, work, 12), (0, 0), "too far from all: as it is");
        assert_eq!(snap((1925, 10, 2625, 123), (1920, 0, 3840, 1080), (1920, 0, 3840, 1080), 12), (-5, -10), "a second screen's own");
    }

    // see-through: its ten steps; the old words read as their nearest; nothing kept is 30 %
    #[test]
    fn see_through() {
        assert_eq!(see_of("0%"), ("0%", 1.));
        assert_eq!(see_of("80%").0, "80%");
        assert!((see_of("80%").1 - 0.2).abs() < 1e-6);
        assert_eq!(see_of("Very faint"), ("50%", 0.5));
        assert_eq!(see_of("Clear").0, "0%");
        assert_eq!(see_of("").0, "30%");
    }

    // Pop's spring: nothing before, past 1 once (about 12 % at 0.12 s), settled by 0.3 s
    #[test]
    fn springs() {
        assert_eq!(spring(-1.), 0.);
        let (peak, at) = (0..400).map(|ms| (spring(ms as f64 / 1000.), ms)).fold((0f32, 0), |a, b| if b.0 > a.0 { b } else { a });
        assert!((1.1..1.15).contains(&peak) && (100..140).contains(&at), "{peak} at {at}");
        assert!((300..3000).all(|ms| (spring(ms as f64 / 1000.) - 1.).abs() < 0.02));
    }

    // words found in order, in UTF-16 units; words that aren't the line's: none
    #[test]
    fn word_spans() {
        let w = ws(&[("Héllo", 0., 1.), ("wörld", 1., 2.)]);
        assert_eq!(spans("Héllo wörld", &w), Some(vec![(0, 5), (6, 5)]));
        assert_eq!(spans("Hello there", &w), None);
        assert_eq!(spans("😀 ok", &ws(&[("😀", 0., 1.), ("ok", 1., 2.)])), Some(vec![(0, 2), (3, 2)]));
    }

    // a line whose end isn't said is the same line as itself (NaN never equals NaN: it was sent again every frame)
    #[test]
    fn same_line() {
        let c = Cur { text: "a".into(), t: 1., end: f64::NAN, words: ws(&[("a", 1., f64::NAN)]), next: String::new(), bg: ws(&[("(oh)", 2., f64::NAN)]) };
        assert!(c == c.clone() && Some(c.clone()) == Some(c.clone()));
        assert!(c != Cur { bg: Vec::new(), ..c.clone() } && c != Cur { bg: ws(&[("(oh)", 2.5, f64::NAN)]), ..c.clone() });
    }

    // what's under the line: its translation one more choice (Off still the last), a line under it as the others are;
    // its backing vocals' row while Customize › Lyrics › Backing vocals is Small — the window that much taller — else
    // none, as ever
    #[test]
    fn translation_and_backing_vocals() {
        assert_eq!((index(&SECOND, "Translation", 0), index(&SECOND, "Off", 0), SECOND.last()), (3, 4, Some(&"Off")));
        let look = |kept: &[(&str, &str)]| {
            let mut st = crate::store::Store::open(None);
            for &(k, v) in kept {
                st.set(k, v);
            }
            look_of(&st, &|l: &str| crate::knobs::find(l).map_or(String::new(), |k| crate::knobs::value(k, st.get(k.key))), &|_: &str| None::<u32>, "Left")
        };
        let l = look(&[]);
        assert_eq!((l.bg, bg_h(&l)), (false, 0.));
        let l = look(&[("netherflow.k.lyrics.backing", "Small"), ("netherflow.ovlnext", "Translation")]);
        assert!(l.bg && l.next);
        assert_eq!(bg_h(&l), 38. * 0.55 * 1.5 + 4.);
        assert_eq!(l, Look { bg: true, ..Look::default() });
    }

    // Overlay animation: each of its ten looks as kept; Same as the app follows your lyrics animation into the first five
    // only, as before (Wave there is still Classic here); the row's choices are those
    #[test]
    fn animations_and_same_as_the_app() {
        let anim = |kept: &[(&str, &str)]| {
            let mut st = crate::store::Store::open(None);
            for (k, v) in kept {
                st.set(k, *v);
            }
            let knob = |l: &str| crate::knobs::find(l).map_or(String::new(), |k| crate::knobs::value(k, st.get(k.key)));
            ANIMS[look_of(&st, &knob, &|_: &str| None::<u32>, "Left").anim as usize]
        };
        for a in ANIMS {
            assert_eq!(anim(&[("netherflow.ovlanim", a)]), a);
        }
        assert_eq!([anim(&[]), anim(&[("netherflow.ovlanim", "Nope")])], ["Classic"; 2]);
        for (app, here) in [("Pop", "Pop"), ("Glitch", "Glitch"), ("Wave", "Classic"), ("Stretch", "Classic"), ("Shatter", "Classic")] {
            assert_eq!(anim(&[("netherflow.ovlanim", SAME), ("netherflow.lanim", app)]), here, "{app}");
        }
        assert_eq!((ANIM_ROW[0], &ANIM_ROW[1..]), (SAME, &ANIMS[..]));
        assert!(crate::knobs::find("Overlay animation").is_some_and(|k| matches!(k.kind, crate::settings::Kind::Seg(c) if c == ANIM_ROW) && k.today == "Classic"));
    }

    // an empty profile's look is the overlay as it always was: 38 px, the screen's width up to 1700 px (its line in that
    // less 120), the lines 8 apart, the next one at 55 %, the words to come at half the ink and the next line at 42 %,
    // the soft edge at 0.22 (0.2 under the next line), the backing's rings at 0.1, its corners 16 and its room 22
    #[test]
    fn defaults_are_todays() {
        let st = crate::store::Store::open(None);
        let knob = |l: &str| crate::knobs::find(l).map_or(String::new(), |k| crate::knobs::value(k, st.get(k.key)));
        let l = look_of(&st, &knob, &|_: &str| None::<u32>, "Left");
        assert_eq!(l, Look::default());
        assert_eq!((l.size, l.width, l.align, l.gap, l.small, l.dim, l.nink, l.corner, l.pad, l.edge, l.edge_w), (38., 1., 0.5, 8., 0.55, 0.5, 0.42, 16., 22., 0, 1.));
        // (where and when: at the bottom of the main screen, unsnapped; the line after it under it; away with NetherFlow in
        // front, paused, and 4 s after a line's end)
        assert_eq!((l.place, l.spot, l.screen, l.snap, l.next), (2, None, 0, false, true));
        assert_eq!(["Overlay with NetherFlow in front", "Overlay when paused", "Overlay between lines", "Overlay hides after", "Overlay next line"].map(knob), ["Hide", "Hide", "Hide", "4", "Next line"]);
        assert_eq!(l.place_log(), "screen main | at 50% 84% | snap off");
        assert_eq!((l.sung, l.dim_rgb, l.next_rgb, l.edge_rgb, l.back), (Paint::Tint, None, None, [0.; 3], Paint::Rgb([0.; 3])));
        assert_eq!((win_w(1920., l.width), win_w(1280., l.width), MAXW), (1700., 1280., 1700.));
        assert_eq!(box_h(&l), 38. * 1.3 + 8. + 38. * 0.55 * 1.3 + 28.);
        assert_eq!((SOFT.0, SOFT_NEXT.0, rings(l.see)), (0.22, 0.2, [0.1; 5]));
        assert_eq!(Paint::Tint.of([0.2, 0.6, 1.]), [0.25 * 0.2 + 0.75, 0.25 * 0.6 + 0.75, 1.]);
        // (its type, light, shape, strength, tile and pointer: no spacing, today's weight, as written, swept, a sharp
        // edge, one box, the lines moving as far as ever, the mood's tile, no fade under the pointer; over full-screen
        // apps as ever)
        assert_eq!((l.spacing, l.weight, l.caps, l.light, l.soft, l.shape, l.strength, l.tile, l.pointer), (0., 0, false, 0, false, 0, 1., None, false));
        assert_eq!(l.type_log(), "type 0% today's as written | light sweep sharp | shape one box | strength as now | tile mood | pointer off");
        assert_eq!((knob("Overlay over full screen"), STRENGTH[0], UNDER_POINTER), ("Show".to_string(), 1., 0.15));
        // (and what's kept read: an old size name, a colour of its own, the lyrics' alignment, the backing's own)
        let mut st = crate::store::Store::open(None);
        for (k, v) in [("netherflow.ovlsize", "Large"), ("netherflow.ovlcolour", "Yours"), ("netherflow.k.overlay.align", "Same as the lyrics"), ("netherflow.k.overlay.edge", "Outline"), ("netherflow.k.overlay.backcolour", "Mood"), ("netherflow.k.overlay.width", "55"), ("netherflow.k.overlay.dimcolour", "Yours")] {
            st.set(k, v);
        }
        let knob = |l: &str| crate::knobs::find(l).map_or(String::new(), |k| crate::knobs::value(k, st.get(k.key)));
        let own = |l: &str| (l == "Overlay colour" || l == "Overlay words to come colour").then_some(0xff4a1c);
        let l = look_of(&st, &knob, &own, "Right");
        assert_eq!((l.size, l.align, l.edge, l.back, l.width), (48., 1., 2, Paint::Mood, 0.55));
        assert_eq!((l.sung, l.dim_rgb, l.white), (Paint::Rgb([1., 74. / 255., 28. / 255.]), Some([1., 74. / 255., 28. / 255.]), false));
        assert_eq!(hex(Paint::Rgb([1., 74. / 255., 28. / 255.]).of([0.; 3])), "#ff4a1c");
    }

    // where it was moved to: a spot an older version kept by the pixels, in force (on its own screen) till the exact
    // place is first changed — then the exact place, on the screen picked; Move it with no spot at all, its exact place
    #[test]
    fn an_older_spot_and_the_exact_place() {
        let look = |kept: &[(&str, &str)]| {
            let mut st = crate::store::Store::open(None);
            for (k, v) in kept {
                st.set(k, *v);
            }
            let knob = |l: &str| crate::knobs::find(l).map_or(String::new(), |k| crate::knobs::value(k, st.get(k.key)));
            look_of(&st, &knob, &|_: &str| None::<u32>, "Left")
        };
        let old = [("netherflow.ovlplace", "Move it"), ("netherflow.ovlspot", "2500,300")];
        let l = look(&old);
        assert_eq!((l.place, l.spot, l.place_log().as_str()), (3, Some((2500, 300)), "screen main | at 2500,300 px | snap off"));
        let l = look(&[old[0], old[1], ("netherflow.k.overlay.across", "20"), ("netherflow.k.overlay.screen", "Screen 2"), ("netherflow.k.overlay.snap", "On")]);
        assert_eq!((l.place, l.spot, l.at, l.screen, l.snap), (3, None, (0.2, 0.84), 2, true));
        assert_eq!(l.place_log(), "screen 2 | at 20% 84% | snap on");
        assert_eq!([&old[..1], &old[1..]].map(|k| (look(k).place, look(k).spot)), [(3, None), (2, None)], "Move it with no spot; a spot with another place");
        // (what's under the line: Off is none; the other three a line)
        for (v, next) in [("Off", false), ("On", true), ("Previous line", true), ("Romanised line", true)] {
            assert_eq!(look(&[("netherflow.ovlnext", v)]).next, next, "{v}");
        }
    }

    // Overlay size: any size from 16 to 120 px; the names kept before read as the sizes they were
    #[test]
    fn old_size_names() {
        let k = crate::knobs::find("Overlay size").unwrap();
        assert_eq!(["Small", "Normal", "Large", "", "16", "120", "121", "Huge"].map(|v| crate::knobs::value(k, v)), ["30", "38", "48", "38", "16", "120", "38", "38"]);
        assert_eq!(crate::knobs::value(crate::knobs::find("Overlay colour").unwrap(), "White"), "White");
    }

    // a line at the smallest and the biggest size: shrunk to fit as at any, the window as tall as its lines
    #[test]
    fn fit_and_box_at_the_ends() {
        for size in [16f32, 120.] {
            assert_eq!(fit(size, 300., 800.), size);
            assert!((fit(size, 1600., 800.) - size * 0.55).abs() < 0.01);
            let l = Look { size, ..Look::default() };
            assert!((box_h(&l) - (size * 1.3 + 8. + size * 0.715 + 28.)).abs() < 0.01, "{size}");
            let h = box_h(&l);
            let y = top_of(2, 1080., h, 0., (0., 1080.));
            assert!(y >= 0. && y + h <= 1080.);
        }
        assert!(box_h(&Look { size: 120., ..Look::default() }) < 1080. * 0.3);
        assert!(box_h(&Look { gap: 40., small: 1., ..Look::default() }) > box_h(&Look::default()));
    }

    // Customize's choices for its lines: as they always were with none picked — the window box_h's —; a row more for a
    // line on two rows; in turn the next line as big as the sung one (two rows each, wrapped too); in turn only with the
    // next line under it; the two colours the sung words' and the mood's unless picked
    #[test]
    fn rows_and_their_room() {
        let st = crate::store::Store::open(None);
        let knob = |l: &str| crate::knobs::find(l).map_or(String::new(), |k| crate::knobs::value(k, st.get(k.key)));
        assert_eq!(rows_of(&knob, &|_: &str| None::<u32>, Paint::Tint, 0), Rows::default());
        let names = ["Overlay long lines", "Overlay lines in turn", "Overlay other scripts", "Overlay two colours", "Overlay left colour", "Overlay right colour"];
        assert_eq!(names.map(knob), ["Shrink then cut", "Off", "Segoe UI Variable", "Off", "Same", "Mood"]);
        let (l, one) = (Look::default(), 38. * 1.5);
        let h = |r: Rows| box_h(&l) + rows_more(&r, one, l.size * l.small * 1.3);
        assert_eq!(h(Rows::default()), box_h(&l));
        assert_eq!(h(Rows { wrap: true, ..Rows::default() }), box_h(&l) + one);
        assert!((h(Rows { turn: true, ..Rows::default() }) - (38. * 1.3 + 8. + one + 28.)).abs() < 1e-3);
        assert!((h(Rows { wrap: true, turn: true, ..Rows::default() }) - (38. * 1.3 + 8. + 3. * one + 28.)).abs() < 1e-3);
        let picked = |l: &str| {
            match l {
                "Overlay long lines" => "Wrap onto two rows",
                "Overlay lines in turn" => "On",
                "Overlay next line" => "Next line",
                "Overlay other scripts" => "The app's own",
                "Overlay two colours" => "Gradient",
                _ => "",
            }
            .to_string()
        };
        let red = |l: &str| (l == "Overlay left colour").then_some(0xff0000);
        assert_eq!(rows_of(&picked, &red, Paint::Tint, 0), Rows { wrap: true, turn: true, faces: Some(fonts::script_faces(0)), two: Some((Paint::Rgb([1., 0., 0.]), Paint::Mood)) });
        assert_eq!(rows_of(&picked, &|_: &str| None, Paint::Tint, 0).two, Some((Paint::Tint, Paint::Mood)));
        let before = |l: &str| if l == "Overlay next line" { "Previous line".to_string() } else { picked(l) };
        assert!(!rows_of(&before, &|_: &str| None, Paint::Tint, 0).turn);
    }

    // aligned: in the middle exactly where it always was; left and right 60 in from the window's sides
    #[test]
    fn alignment() {
        for (win, w) in [(1700f32, 543.21875f32), (1280., 1179.9), (1536., 12.3456)] {
            assert_eq!(across(win, w, 0.5), ((win - w) / 2., (win + w) / 2.), "{win} {w}");
            assert_eq!(across(win, w, 0.), (60., w + 60.));
            let (l, r) = across(win, w, 1.);
            assert!((l - (win - w - 60.)).abs() < 1e-3 && (r - (win - 60.)).abs() < 1e-3);
        }
    }

    // the words' edge: Soft at width 1 its copies as they always were, wider in rings that fade out; Off none; Outline
    // copies all round in a layer of their own; Shadow a soft copy down and to the right
    #[test]
    fn edges() {
        let (soft, layer) = edge_copies(0, 1., &SOFT.1, SOFT.0);
        assert_eq!((soft, layer), (SOFT.1.iter().map(|&(x, y)| (x, y, 0.22)).collect::<Vec<_>>(), false));
        assert_eq!(edge_copies(0, 1., &SOFT_NEXT.1, SOFT_NEXT.0).0, SOFT_NEXT.1.iter().map(|&(x, y)| (x, y, 0.2)).collect::<Vec<_>>());
        let (wide, _) = edge_copies(0, 4., &SOFT.1, SOFT.0);
        assert_eq!(wide.len(), 16);
        assert!(wide.windows(2).all(|p| p[1].2 <= p[0].2) && wide[15].2 < wide[0].2 && wide[12].1 == 1.5 * 4.);
        assert_eq!(edge_copies(1, 6., &SOFT.1, SOFT.0), (vec![], false));
        let (out, layer) = edge_copies(2, 3., &SOFT.1, SOFT.0);
        assert!(layer && out.len() == 16 && out.iter().all(|c| c.2 == 1. && [3., 1.5].iter().any(|r| (c.0.hypot(c.1) - r).abs() < 1e-4)));
        assert_eq!(edge_copies(2, 1., &SOFT.1, SOFT.0).0.len(), 8);
        let (sh, layer) = edge_copies(3, 6., &SOFT.1, SOFT.0);
        assert!(!layer && sh.len() == 5 && sh.iter().all(|c| c.0 > 2. && c.1 > 5. && c.2 < 0.5));
    }

    // the backing's see-through: as it always was at 60 %, solid at 0, about what it says in its middle in between
    #[test]
    fn backing_see_through() {
        let mid = |see: f32| 1. - rings(see).iter().map(|a| 1. - a).product::<f32>();
        assert_eq!((rings(0.6), rings(0.)), ([0.1; 5], [1., 0.1, 0.1, 0.1, 0.1]));
        assert!((mid(0.6) - 0.40951).abs() < 1e-4);
        let mut last = 1.01;
        for see in (0..=18).map(|i| i as f32 * 0.05) {
            let r = rings(see);
            assert!(r[1..].iter().all(|&e| e <= 0.1) && r.iter().all(|a| (0. ..=1.).contains(a)), "{see}: {r:?}");
            assert!((mid(see) - (1. - see)).abs() < 0.03 && mid(see) < last, "{see}: {}", mid(see));
            last = mid(see);
        }
    }

    // the light: none before the first word, through a word, held in a gap, whole at the end
    #[test]
    fn lights() {
        let w = ws(&[("a", 1., 2.), ("b", 3., f64::NAN), ("c", 5., 6.)]);
        assert_eq!(light(&w, 6., 0.5), None);
        assert_eq!(light(&w, 6., 1.5), Some((0, 0.5)));
        assert_eq!(light(&w, 6., 2.5), Some((0, 1.)));
        assert_eq!(light(&w, 6., 4.), Some((1, 0.5))); // (b: no end, lasts to c's start)
        assert_eq!(light(&w, 6., 9.), Some((2, 1.)));
        assert_eq!(word_end(&w, 6., 1), 5.);
    }

    // the light for each highlight: swept through each word as ever; word by word each one whole once it starts (none
    // before the first); the whole line no word light at all
    #[test]
    fn light_for_each_highlight() {
        let w = ws(&[("a", 1., 2.), ("b", 3., f64::NAN), ("c", 5., 6.)]);
        for now in [0.5, 1.5, 2.5, 4., 5.5, 9.] {
            assert_eq!(light_as(0, &w, 6., now), light(&w, 6., now), "{now}");
        }
        assert_eq!([0.5, 1.2, 1.9, 4., 9.].map(|t| light_as(1, &w, 6., t)), [None, Some((0, 1.)), Some((0, 1.)), Some((1, 1.)), Some((2, 1.))]);
        assert!(by_word(0) && by_word(1) && !by_word(2));
        // (and as kept: each by its name)
        let mut st = crate::store::Store::open(None);
        for (k, v) in [("netherflow.k.overlay.highlight", "Word by word"), ("netherflow.k.overlay.sweep", "Soft"), ("netherflow.k.overlay.spacing", "-5"), ("netherflow.k.overlay.weight", "Bold"), ("netherflow.k.overlay.caps", "All capitals"), ("netherflow.k.overlay.backshape", "Pill"), ("netherflow.k.overlay.strength", "Strong"), ("netherflow.k.overlay.poptile", "Yours"), ("netherflow.k.overlay.pointer", "On")] {
            st.set(k, v);
        }
        let knob = |l: &str| crate::knobs::find(l).map_or(String::new(), |k| crate::knobs::value(k, st.get(k.key)));
        let l = look_of(&st, &knob, &|l: &str| (l == "Overlay Pop tile").then_some(0x3050ff), "Left");
        assert_eq!((l.light, l.soft, l.spacing, l.weight, l.caps, l.shape, l.strength, l.pointer), (1, true, -0.05, 3, true, 2, 1.6, true));
        assert_eq!(l.type_log(), "type -5% bold all capitals | light word by word soft | shape pill | strength strong | tile #3050ff | pointer on");
    }

    // the window holds its lines: as it always was where that held them (an empty profile's exactly), taller where the
    // lines' own heights need it — big sizes, the backing's soft edge, a wide edge
    #[test]
    fn the_window_holds_its_lines() {
        let l = Look::default();
        assert!(box_need(&l, 57., 31.35) <= box_h(&l), "38 px: as it always was");
        let big = Look { size: 120., ..l };
        assert!(box_need(&big, 180., 99.) > box_h(&big) + 20.);
        assert_eq!(box_need(&Look { backing: true, ..big }, 180., 99.), 12. + 180. + 8. + 99. + 11.);
        assert!(box_need(&Look { next: false, ..big }, 180., 99.) < box_need(&big, 180., 99.) - 99.);
        assert!(box_need(&Look { edge: 2, edge_w: 6., ..big }, 180., 99.) > box_need(&big, 180., 99.));
        assert!(box_need(&Look { edge: 1, ..big }, 180., 99.) < box_need(&big, 180., 99.));
    }

    // a window over the whole of a screen covers it (a little past its edges too); short of it anywhere, never
    #[test]
    fn full_screen_windows() {
        let s = (0, 0, 1920, 1080);
        assert!(covers(s, s) && covers((-8, -8, 1928, 1088), s));
        assert!(!covers((0, 0, 1920, 1040), s) && !covers((1, 0, 1920, 1080), s));
        assert!(covers((1920, 0, 4480, 1440), (1920, 0, 4480, 1440)) && !covers(s, (1920, 0, 4480, 1440)));
    }
}
