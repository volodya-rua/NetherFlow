// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The song's page laid out your own way (the user's word, 16 Dec: "Custom layout designing"): Settings › Layout — the
//! app's own (Classic), three ready ones, or Design: each part of the page in a frame, to drag where it's wanted (it
//! snaps to the middle and to the other parts), to size by its corner, to hide by its ×, put back by a double press.
//! On home too (the user's word, 22 Dec: the layout picked is the one seen, from the start): home's own things keep
//! clear of the parts (place_home); only the lyrics' room is the song's page's alone.
//!
//! How: a part is drawn and pressed as ever, where the app has it, between place_in and place_out (screen.rs). Meanwhile
//! its presses are taken where it's moved to (`to`: ui.rs's hit), and once it's drawn, what it drew is moved and sized
//! there — its words set again at their new size and its icons drawn for it (icons.rs), never a picture stretched. The
//! lyrics and the timeline take their new room themselves (place_room).

use crate::island::edit::pill;
use crate::screen::{css_to, Cx};
use crate::ui::{fade, lbl, txt, Fam};
use crate::{icons, App};
use eframe::egui::emath::TSTransform;
use eframe::egui::epaint::{ClippedShape, Shape};
use eframe::egui::layers::ShapeIdx;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use serde_json::{json, Value};
use std::cell::Cell;

pub const ROW: &str = "Layout";
pub const CHOICES: &[&str] = &["Classic", "Centered", "Split", "Minimal", "Design"];
const KEY: &str = "netherflow.layout";

/// The page's parts, as the designer names them: the seven from before — four of them groups of pieces —, then each
/// piece on its own (the user's word, 22 Dec: "A full customizable UI like everything from the layout to … music cover
/// positions"), and the Cover view's record.
const PARTS: [&str; 26] = [
    "Lyrics", "Timeline", "Buttons", "Song", "Actions", "Time", "Volume", // (the seven from before)
    "Skip back", "Previous", "Play", "Next", "Skip forward", "Shuffle", "Repeat", // (the buttons' pieces)
    "Like", "Sing", "Queue", "More", "Sound", // (the actions')
    "Cover", "Title", "Artist", "From", // (the song's)
    "Song time", "Sync", // (the time's)
    "Record",
];
const N: usize = PARTS.len();
pub const LYRICS: usize = 0;
pub const TIMELINE: usize = 1;
pub const BUTTONS: usize = 2;
pub const SONG: usize = 3;
pub const ACTIONS: usize = 4;
pub const TIME: usize = 5;
pub const VOLUME: usize = 6;
pub const COVER: usize = 19;
pub const TITLE: usize = 20;
pub const ARTIST: usize = 21;
pub const FROM: usize = 22;
pub const CLOCK: usize = 23;
pub const SYNC: usize = 24;
pub const RECORD: usize = 25;
/// The buttons' and the actions' pieces by the page's names for them, in PARTS' order (screen.rs: `of`).
const IDS: [&str; 12] = ["back10", "prev", "play", "next", "fwd10", "shuffle", "repeat", "like", "sing", "queue", "more", "sound"];

/// A button's or an action's part, by the page's name for it.
pub fn of(id: &str) -> usize {
    debug_assert!(IDS.contains(&id), "{id}");
    7 + IDS.iter().position(|x| *x == id).unwrap_or(0)
}

/// The group a piece goes with while it has no place of its own — a design kept before 23 Dec has none: each piece where
/// its group takes it, as it was drawn then. None: a part of its own.
const fn group(part: usize) -> Option<usize> {
    match part {
        7..=13 => Some(BUTTONS),
        14..=18 => Some(ACTIONS),
        19..=22 => Some(SONG),
        23 | 24 => Some(TIME),
        _ => None,
    }
}

/// A room: any shape, sized by its corner freely (the lyrics', the Cover view's).
fn room(part: usize) -> bool {
    part == LYRICS || part == RECORD
}

/// A piece's place where its group takes it: moved and sized with it, from where each is in the app's own.
fn follow((c, size, op): (Pos2, Vec2, f32), gown: Rect, own: Rect) -> (Pos2, Vec2, f32) {
    let k = size.x / gown.width().max(1.);
    (c + (own.center() - gown.center()) * k, own.size() * k, op)
}

/// How long the parts take from one layout to another, and between home's and the song's (today's: never shorter).
const GLIDE: f64 = 0.5;
/// How far a part's size goes, of its own.
const SIZES: (f32, f32) = (0.5, 2.5);
/// Customize › Layout (knobs/design.rs): how a part dragged in Design is caught (On: by the lines near it, CATCH px;
/// a grid: its edge on the grid's lines; Alt held: by nothing), and how long the parts glide.
pub const SNAP: &str = "Design snap";
pub const SNAPS: [&str; 5] = ["On", "Off", "Grid 8", "Grid 16", "Grid 32"];
pub const GLIDE_ROW: &str = "Layout glide";
pub const GLIDES: [&str; 3] = ["0.5 s", "0.8 s", "1.2 s"];
const CATCH: f32 = 6.;

fn glide_of(v: &str) -> f64 {
    match v {
        "0.8 s" => 0.8,
        "1.2 s" => 1.2,
        _ => GLIDE,
    }
}
fn grid_of(v: &str) -> Option<f32> {
    v.strip_prefix("Grid ")?.parse().ok()
}
// a middle `c` with its edge (`half` from it) on the nearest line of a grid of `n`
fn on_grid(c: f32, half: f32, n: f32) -> f32 {
    ((c - half) / n).round() * n + half
}

/// Where a part is: `x` a share of the window — of its left side, its middle or its right one, whichever side of the
/// window it's on (`side` 0, 1, 2), so it keeps to that side as the window changes —, `y` its middle: a share of the
/// window from its top, or, in its lower part, how far up from its foot in pixels (below 0). `k` its size, of its own;
/// the lyrics' and the timeline's room instead as shares of the window (`room`).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Put {
    side: u8,
    x: f32,
    y: f32,
    k: f32,
    room: [f32; 2],
    off: bool,
}

impl Put {
    const fn at(side: u8, x: f32, y: f32, k: f32) -> Self {
        Put { side, x, y, k, room: [0.; 2], off: false }
    }
    const fn room(x: f32, y: f32, room: [f32; 2]) -> Self {
        Put { side: 1, x, y, k: 1., room, off: false }
    }

    /// Its middle, `size` as it is there.
    fn middle(&self, size: Vec2, win: Vec2) -> Pos2 {
        let x = self.x * win.x + [0.5, 0., -0.5][self.side.min(2) as usize] * size.x;
        pos2(x, if self.y < 0. { win.y + self.y } else { self.y * win.y })
    }
    /// The one with its middle here.
    fn moved(mut self, c: Pos2, size: Vec2, win: Vec2) -> Self {
        self.side = if c.x < win.x / 3. { 0 } else if c.x > win.x * 2. / 3. { 2 } else { 1 };
        self.x = (c.x - [0.5, 0., -0.5][self.side as usize] * size.x) / win.x;
        self.y = if c.y > 0.6 * win.y { c.y - win.y } else { c.y / win.y };
        self
    }
    fn json(&self) -> Value {
        let r = |v: f32| (v as f64 * 1e4).round() / 1e4;
        json!([self.side, r(self.x), r(self.y), r(self.k), r(self.room[0]), r(self.room[1]), self.off])
    }
    fn read(v: &Value) -> Option<Self> {
        let n = |i: usize| v.get(i)?.as_f64().map(|n| n as f32).filter(|n| n.is_finite());
        let (x, y) = (n(1)?, n(2)?);
        Some(Put {
            side: (n(0)? as u8).min(2),
            x: x.clamp(-0.2, 1.2),
            y: if y < 0. { y.max(-4000.) } else { y.min(1.) },
            k: n(3)?.clamp(SIZES.0, SIZES.1),
            room: [n(4)?.clamp(0., 1.), n(5)?.clamp(0., 1.)],
            off: v.get(6)?.as_bool()?,
        })
    }
    /// One from a stranger (a shared settings code: presets.rs): only as the app itself keeps one — seven values, every
    /// number already within its limits (none held to them), the side a whole 0, 1 or 2.
    fn strict(v: &Value) -> Option<Self> {
        let q = Self::read(v)?;
        let a = v.as_array().filter(|a| a.len() == 7)?;
        let f = |i: usize| a[i].as_f64().unwrap_or(f64::NAN) as f32;
        (f(0) == f32::from(q.side) && f(1) == q.x && f(2) == q.y && f(3) == q.k && f(4) == q.room[0] && f(5) == q.room[1]).then_some(q)
    }
}

/// A Design layout from a shared settings code (presets.rs), as the app keeps one — each part in the window's own terms
/// (shares of it, or pixels up from its foot) and the window it was designed in, so it fits another window as the app's
/// own does —: only the parts it knows, each exactly as one is kept, the window a real size. What's left of it (none when
/// the window isn't, when it has more than the parts, or no part is left), and how many were dropped.
pub fn design_read(v: &Value) -> (Option<Value>, usize) {
    let Some(o) = v.as_object().filter(|o| o.len() <= PARTS.len() + 1) else { return (None, 1) };
    let win = o.get("win").and_then(Value::as_array).filter(|w| w.len() == 2).and_then(|w| Some([w[0].as_f64()?, w[1].as_f64()?]));
    let Some(win) = win.filter(|w| w.iter().all(|n| (200. ..=16384.).contains(n))) else { return (None, 1) };
    let mut out = json!({ "win": win });
    let mut skipped = 0;
    for (k, x) in o.iter().filter(|(k, _)| *k != "win") {
        match (PARTS.contains(&k.as_str()), Put::strict(x)) {
            (true, Some(q)) => out[k.as_str()] = q.json(),
            _ => skipped += 1,
        }
    }
    if out.as_object().is_some_and(|o| o.len() == 1) {
        return (None, skipped.max(1));
    }
    (Some(out), skipped)
}

type Parts = [Option<Put>; N];

/// The ready ones (none: the app's own).
fn ready(name: &str) -> Parts {
    let mut p = [None; N];
    match name {
        // the song at the left, the buttons in the middle under the timeline, the rest at the right
        "Centered" => {
            p[TIMELINE] = Some(Put::room(0.5, -138., [0.56, 0.]));
            p[BUTTONS] = Some(Put::at(1, 0.5, -68., 1.));
            p[SONG] = Some(Put::at(0, 0.04, -68., 1.));
            p[ACTIONS] = Some(Put::at(2, 0.83, -68., 1.));
            p[TIME] = Some(Put::at(2, 0.96, -138., 0.95));
            p[VOLUME] = Some(Put::at(2, 0.96, -68., 1.));
        }
        // the song and everything about it at the left, its lyrics at the right
        "Split" => {
            p[LYRICS] = Some(Put::room(0.725, 0.53, [0.47, 0.82]));
            p[SONG] = Some(Put::at(0, 0.04, 0.32, 1.35));
            p[TIMELINE] = Some(Put::room(0.21, 0.47, [0.34, 0.]));
            p[BUTTONS] = Some(Put::at(0, 0.04, 0.61, 1.1));
            p[ACTIONS] = Some(Put::at(0, 0.04, 0.755, 1.1));
            p[TIME] = Some(Put::at(0, 0.23, 0.755, 1.));
            p[VOLUME] = Some(Put::at(0, 0.04, 0.84, 1.1));
        }
        // the lyrics, a short timeline, the buttons small
        "Minimal" => {
            p[LYRICS] = Some(Put::room(0.5, 0.45, [0.92, 0.76]));
            p[BUTTONS] = Some(Put::at(1, 0.5, -78., 0.75));
            p[TIMELINE] = Some(Put::room(0.5, -28., [0.4, 0.]));
            // (the rest hidden: where the designer shows them, clear of one another)
            for (i, q) in [(SONG, Put::at(0, 0.04, -84., 0.85)), (ACTIONS, Put::at(2, 0.83, -84., 1.)), (TIME, Put::at(2, 0.96, -84., 1.)), (VOLUME, Put::at(2, 0.96, -36., 1.))] {
                p[i] = Some(Put { off: true, ..q });
            }
        }
        _ => {}
    }
    p
}

/// What the app remembers of it while it runs.
#[derive(Default)]
pub struct State {
    now: Option<(Parts, [f32; 2])>, // (as kept — with the window it was designed in —, read when first needed)
    grows: bool,                    // (Split: its parts larger in a larger window, as everything about the song is in one place there)
    drawn: [Option<(Rect, f32)>; N], // (where each part was last drawn, and how much of it showed: place_grounds)
    was: Option<(Parts, f64)>,      // (the layout before, and when it changed: the parts glide from it)
    show: f32,                      // (0 the app's own; 1 a layout's, or on the way from one)
    home: bool,                     // (home this frame: its stage stays where it is — place_in)
    seen: [Option<Rect>; N],        // (each part where the app had it, the frame before: place_home)
    own: [Option<Rect>; N],         // (each part where the app has it, this frame)
    at: [Option<Rect>; N],          // (and where it is)
    open: bool,                     // (the designer)
    grab: Option<(usize, bool, Vec2, Pos2)>, // (a part held: which; by its corner; that point of it — or its middle — from the pointer; its upper left)
    glide: f64,                     // (how long the parts glide, this frame: Customize › Layout's Layout glide)
    done: Vec<std::ops::Range<usize>>, // (the shapes of pieces drawn where they are by themselves this frame: their group's place_out leaves them)
    hot: Option<usize>,             // (the piece the pointer is on in the designer: its name, × and corner show)
}

/// A part being drawn: from where in the page's shapes, how it's moved, how much of it shows; where presses went before
/// it (a piece's group's), whether it's drawn where it is by itself (a piece going with its group: its group moves it).
pub struct Held {
    from: ShapeIdx,
    tf: TSTransform,
    op: f32,
    was: TSTransform,
    mine: bool,
}

thread_local! {
    static AT: Cell<TSTransform> = const { Cell::new(TSTransform::IDENTITY) };
}
/// Where this place of the part being drawn is on the screen (none being moved: there).
pub fn to(r: Rect) -> Rect {
    AT.get().mul_rect(r)
}
pub fn to_pos(p: Pos2) -> Pos2 {
    AT.get().mul_pos(p)
}
/// And back: a place on the screen as the part being drawn knows it.
pub fn from(r: Rect) -> Rect {
    AT.get().inverse().mul_rect(r)
}
pub fn from_pos(p: Pos2) -> Pos2 {
    AT.get().inverse().mul_pos(p)
}
/// How large it's drawn, of its own size.
pub fn scale() -> f32 {
    AT.get().scaling
}

// parts near one another as one: what a panel under them covers
fn joined(parts: impl Iterator<Item = Rect>) -> Vec<Rect> {
    let mut out: Vec<Rect> = Vec::new();
    for mut r in parts {
        while let Some(i) = out.iter().position(|o| o.expand2(vec2(18., 12.)).intersects(r.expand2(vec2(18., 12.)))) {
            r = r.union(out.swap_remove(i));
        }
        out.push(r);
    }
    out
}

// a shape moved and sized: its words set again at their new size
fn moved(ctx: &egui::Context, s: &mut Shape, tf: TSTransform) {
    match s {
        Shape::Vec(v) => v.iter_mut().for_each(|s| moved(ctx, s, tf)),
        Shape::Text(t) if (tf.scaling - 1.).abs() > 1e-3 && t.galley.rows.len() == 1 => {
            let (mut job, k) = ((*t.galley.job).clone(), tf.scaling);
            for x in &mut job.sections {
                x.leading_space *= k;
                x.format.font_id.size *= k;
                x.format.extra_letter_spacing *= k;
                x.format.line_height = x.format.line_height.map(|l| l * k);
            }
            job.wrap.max_width *= k;
            job.first_row_min_height *= k;
            t.pos = tf * t.pos;
            t.underline.width *= k;
            t.galley = ctx.fonts_mut(|f| f.layout_job(job));
        }
        s => s.transform(tf),
    }
}

impl App {
    fn place_parts(&mut self) -> (Parts, [f32; 2]) {
        if self.place.now.is_none() {
            let v = self.store.json(KEY);
            let name = v["name"].as_str().unwrap_or("");
            let parts = if name == "Design" { std::array::from_fn(|i| Put::read(&v[PARTS[i]])) } else { ready(name) };
            let win = [v["win"][0].as_f64().unwrap_or(1280.) as f32, v["win"][1].as_f64().unwrap_or(800.) as f32];
            self.place.grows = name == "Split";
            self.place.now = Some((parts, win));
        }
        self.place.now.unwrap_or_default()
    }

    /// The frame's start of the song's page and home (screen.rs): how far the parts are from the app's own places.
    pub fn place_frame(&mut self, ctx: &egui::Context, home: bool) {
        self.place.seen = self.place.own;
        (self.place.own, self.place.at, self.place.home) = ([None; N], [None; N], home);
        self.place.done.clear();
        self.place.glide = glide_of(&self.knob(GLIDE_ROW));
        if home || self.page.is_some() || self.panel.is_some() || self.menu.is_some() {
            (self.place.open, self.place.grab) = (false, None);
        }
        self.place.show = if self.place_parts().0 == [None; N] && self.place.was.is_none() { 0. } else { 1. };
        if let Some((_, t)) = self.place.was {
            if self.t - t < self.place_glide() && crate::cursor::motion() {
                ctx.request_repaint();
            } else {
                self.place.was = None;
            }
        }
    }

    // the parts' size in this window, of the one they were designed in (smaller: smaller with it, so they keep clear of one another)
    fn place_fit(&self, win: Vec2, made: [f32; 2]) -> f32 {
        (win.x / made[0]).min(win.y / made[1]).clamp(0.6, if self.place.grows { 1.6 } else { 1. })
    }

    // a part as a layout has it: its middle, its size (its own times that; a room's, all of it), how much of it shows
    fn place_pose(&self, part: usize, put: Option<Put>, own: Rect, win: Vec2, made: [f32; 2]) -> (Pos2, Vec2, f32) {
        let Some(q) = put else { return (own.center(), own.size(), 1.) };
        let size = match part {
            LYRICS | RECORD => vec2(q.room[0] * win.x, q.room[1] * win.y),
            TIMELINE => vec2(q.room[0] * win.x, own.height()),
            _ => own.size() * q.k * self.place_fit(win, made),
        };
        let c = q.middle(size, win);
        let room = Rect::from_min_max(pos2(4., 58.), pos2(win.x - 4., win.y - 4.)); // (never off the window, nor over the header: it stays)
        let keep = |v: f32, half: f32, a: f32, b: f32| if 2. * half >= b - a { (a + b) / 2. } else { v.clamp(a + half, b - half) };
        let c = pos2(keep(c.x, size.x / 2., room.left(), room.right()), keep(c.y, size.y / 2., room.top(), room.bottom()));
        (c, size, if !q.off { 1. } else if self.place.open { 0.25 } else { 0. })
    }

    // … a piece with no place of its own in it: where its group takes it (its group drawn before it, this frame)
    fn place_pose_of(&self, part: usize, parts: &Parts, own: Rect, win: Vec2, made: [f32; 2]) -> (Pos2, Vec2, f32) {
        match (parts[part], group(part).and_then(|g| Some((g, self.place.own[g]?)))) {
            (None, Some((g, gown))) => follow(self.place_pose(g, parts[g], gown, win, made), gown, own),
            (q, _) => self.place_pose(part, q, own, win, made),
        }
    }

    // how long the parts glide (never shorter than today's)
    fn place_glide(&self) -> f64 {
        self.place.glide.max(GLIDE)
    }

    // whether a part is drawn where it is by itself: a piece only while it has a place of its own, or glides from or to one
    // (the record, in the lyrics' room, likewise)
    fn place_apart(&self, part: usize) -> bool {
        let mine = |p: &Parts| p[part].is_some();
        (group(part).is_none() && part != RECORD) || self.place.now.is_some_and(|(p, _)| mine(&p)) || self.place.was.is_some_and(|(p, _)| mine(&p))
    }

    // and as it is this moment: gliding from the layout before, or home's
    fn place_now(&mut self, part: usize, own: Rect, win: Vec2) -> (Rect, f32) {
        self.place.own[part] = Some(own);
        let (now, made) = self.place_parts();
        let mix = |a: (Pos2, Vec2, f32), b: (Pos2, Vec2, f32), k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k);
        let mut q = self.place_pose_of(part, &now, own, win, made);
        if let Some((was, t)) = self.place.was {
            let k = crate::island::bez(crate::island::EASE, ((self.t - t) / self.place_glide()).clamp(0., 1.) as f32);
            q = mix(self.place_pose_of(part, &was, own, win, made), q, k);
        }
        q = mix((own.center(), own.size(), 1.), q, self.place.show);
        let r = Rect::from_center_size(q.0, q.1);
        self.place.at[part] = Some(r);
        (r, q.2)
    }

    /// The room the lyrics or the timeline have (the app's own: `own`).
    pub fn place_room(&mut self, part: usize, own: Rect, win: Vec2) -> Rect {
        if self.place.show <= 0. && !self.place.open { own } else { self.place_now(part, own, win).0 }
    }

    /// The Cover view's record, its name and its line (cover.rs) in a room of their own where the layout gives them one
    /// (none: the lyrics', `mid`), shown or hidden by themselves (screen.rs, in the lyrics' part).
    pub fn place_record(&mut self, ui: &egui::Ui, c: &Cx, room: &mut u32, mid: Rect, live: Option<&[u8; 512]>) {
        let win = vec2(c.w, c.h);
        let at = self.place_room(RECORD, mid, win);
        c.p.add(Shape::Noop); // (a place before it: a view fading into another moves the stage's drawing one place on — smooth.rs —, and the lyrics' part, hidden, then hides the old view's picture there, never the record)
        let held = self.place_in(ui, RECORD, at, win);
        self.cover_view(c, room, at, live, c.dt);
        self.place_out(ui, held);
    }

    /// Home's room (`mid`: its big lines, Search, the song playing, its cards) clear of the parts as the layout has them:
    /// all of it where they're under it (the app's own, Centered, Minimal), else the largest side of it they leave (Split:
    /// beside them), gliding with them from the layout before.
    pub fn place_home(&self, mid: Rect, win: Vec2) -> Rect {
        let (now, made) = self.place.now.unwrap_or_default();
        let gap = (0.04 * win.x).clamp(16., 56.); // (the page's own margin)
        let clear = |parts: &Parts| {
            let pieces = (0..N).filter(|&i| group(i).is_some() && parts[i].is_some()); // (a piece of its own: where it is)
            let on = [TIMELINE, BUTTONS, SONG, ACTIONS, TIME, VOLUME].into_iter().chain(pieces).filter_map(|i| {
                let (c, s, op) = self.place_pose(i, parts[i], self.place.seen[i]?, win, made);
                Some(Rect::from_center_size(c, s)).filter(|r| op > 0.2 && mid.intersect(*r).is_positive())
            });
            let Some(u) = on.reduce(Rect::union) else { return mid };
            let area = |r: &Rect| r.width().max(0.) * r.height().max(0.);
            let sides = [
                Rect::from_min_max(pos2(u.right() + gap, mid.top()), mid.max),
                Rect::from_min_max(mid.min, pos2(u.left() - gap, mid.bottom())),
                Rect::from_min_max(pos2(mid.left(), u.bottom() + gap), mid.max),
                Rect::from_min_max(mid.min, pos2(mid.right(), u.top() - gap)),
            ];
            sides.into_iter().max_by(|a, b| area(a).total_cmp(&area(b))).unwrap_or(mid) // ponytail: one side for all the parts; a layout with parts on every side squeezes home
        };
        let r = clear(&now);
        match self.place.was {
            Some((was, t)) => clear(&was).lerp_towards(&r, crate::island::bez(crate::island::EASE, ((self.t - t) / self.place_glide()).clamp(0., 1.) as f32)),
            None => r,
        }
    }

    /// A part from here on, `own` where the app has it: moved, sized, gone as it's laid out.
    pub fn place_in(&mut self, ui: &egui::Ui, part: usize, own: Rect, win: Vec2) -> Held {
        let (from, was) = (self.hide_mark(ui), AT.get());
        if (self.place.show <= 0. && !self.place.open) || (part == LYRICS && self.place.home) {
            self.place.drawn[part] = Some((own, 1.));
            return Held { from, tf: TSTransform::IDENTITY, op: 1., was, mine: false };
        }
        let (r, op) = self.place_now(part, own, win);
        self.place.drawn[part] = Some((r, op));
        if !self.place_apart(part) {
            return Held { from, tf: TSTransform::IDENTITY, op: 1., was, mine: false }; // (a piece with its group: moved by it)
        }
        // (the lyrics, the record and the timeline are drawn in their room as it is; a part that's gone takes no press)
        let tf = if room(part) || part == TIMELINE { TSTransform::IDENTITY } else { TSTransform::from_translation(r.center().to_vec2()) * TSTransform::from_scaling(r.width() / own.width().max(1.)) * TSTransform::from_translation(-own.center().to_vec2()) };
        AT.set(if op <= 0. { TSTransform::from_translation(vec2(-1e5, -1e5)) } else { tf });
        Held { from, tf, op, was, mine: true }
    }

    /// The part drawn: what it drew, taken there (what pieces in it drew where they are by themselves left as it is).
    pub fn place_out(&mut self, ui: &egui::Ui, h: Held) {
        AT.set(h.was);
        if !h.mine {
            return;
        }
        let (ctx, layer) = (ui.ctx(), ui.layer_id());
        let end = ctx.graphics(|g| g.get(layer).map_or(h.from.0, |l| l.next_idx().0));
        let inner: Vec<_> = self.place.done.iter().filter(|r| r.start >= h.from.0).cloned().collect();
        self.place.done.retain(|r| r.start < h.from.0);
        self.place.done.push(h.from.0..end);
        if h.tf == TSTransform::IDENTITY && h.op >= 1. {
            return;
        }
        let mut shapes: Vec<ClippedShape> = ctx.graphics(|g| g.get(layer).map(|l| l.all_entries().skip(h.from.0).cloned().collect()).unwrap_or_default());
        for (k, s) in shapes.iter_mut().enumerate() {
            if inner.iter().any(|r| r.contains(&(h.from.0 + k))) {
                continue;
            }
            if h.op <= 0. {
                s.shape = Shape::Noop;
                continue;
            }
            moved(ctx, &mut s.shape, h.tf);
            s.clip_rect = h.tf.mul_rect(s.clip_rect);
            if s.transform_after_tessellation != TSTransform::IDENTITY {
                s.transform_after_tessellation = h.tf * s.transform_after_tessellation * h.tf.inverse(); // (a press's shrink: about its place there)
            }
            if h.op < 1. {
                crate::smooth::faded(s, h.op, TSTransform::IDENTITY);
            }
        }
        ctx.graphics_mut(|g| {
            let l = g.entry(layer);
            for (i, s) in shapes.into_iter().enumerate() {
                l.mutate_shape(ShapeIdx(h.from.0 + i), |x| *x = s);
            }
        });
    }

    /// What the panel behind the controls covers (screen.rs, plate): the parts under the timeline as they were just drawn —
    /// the whole bar as one, in the app's own layout —, and how much of it shows: none halfway from one layout to another.
    pub fn place_grounds(&self) -> (Vec<Rect>, f32) {
        let way = |k: f32| (2. * k.clamp(0., 1.) - 1.).abs();
        let turn = self.place.was.map_or(1., |(_, t)| way(((self.t - t) / self.place_glide()) as f32));
        // (a group's while any piece of it goes with it; a piece of its own, its own where it is)
        let apart = |k: usize| self.place.now.is_some_and(|(p, _)| p[k].is_some());
        let groups = [BUTTONS, SONG, ACTIONS, TIME].into_iter().filter(|&g| (0..N).any(|k| group(k) == Some(g) && !apart(k)));
        let pieces = (0..N).filter(|&k| group(k).is_some() && apart(k));
        let parts = groups.chain([VOLUME]).chain(pieces).filter_map(|k| self.place.drawn[k]).filter(|x| x.1 > 0.2);
        (joined(parts.map(|x| x.0)), way(self.place.show) * turn)
    }

    /// The lyrics' size in their room, of the one they have in the app's own.
    pub fn place_ls(&self) -> f32 {
        match (self.place.own[LYRICS], self.place.at[LYRICS]) {
            (Some(own), Some(r)) => ((r.width() / own.width()) * (r.height() / own.height())).sqrt().clamp(0.45, 1.6),
            _ => 1.,
        }
    }

    /// Where the lyrics' room is, where a layout of its own has them (Sing's bar is at its foot: sing.rs).
    pub fn place_lyrics(&self) -> Option<Rect> {
        self.place.at[LYRICS].filter(|_| self.place_own(LYRICS))
    }

    /// Whether the song's page has a layout of its own now (the song's name keeps a width of its own there), and whether
    /// it's being designed (the controls don't hide meanwhile).
    pub fn place_own(&self, part: usize) -> bool {
        self.place.show > 0. && self.place.now.is_some_and(|(p, _)| p[part].is_some())
    }
    pub fn place_designing(&self) -> bool {
        self.place.open
    }

    /// The Design layout in force, as a shared settings code carries it (presets.rs): none with another layout.
    pub fn place_design_kept(&self) -> Option<Value> {
        // (each part read as the app reads it, held to its limits: the designer keeps a part dragged to an edge past them)
        let v = self.store.json(KEY);
        if v["name"] != "Design" {
            return None;
        }
        let mut o = json!({ "win": v["win"] });
        for (p, q) in PARTS.iter().filter_map(|p| Some((p, Put::read(&v[p])?))) {
            o[p] = q.json();
        }
        design_read(&o).0
    }
    /// And one from a code put in force (as design_read left it).
    pub fn place_design_take(&mut self, v: &Value) {
        let win = vec2(v["win"][0].as_f64().unwrap_or(1280.) as f32, v["win"][1].as_f64().unwrap_or(800.) as f32);
        self.place_take(std::array::from_fn(|i| Put::read(&v[PARTS[i]])), "Design", Some(win));
    }

    /// Settings › Layout as kept; a choice pressed.
    pub fn place_row(&self, label: &str) -> Option<String> {
        (label == ROW).then(|| CHOICES.iter().find(|c| **c == self.store.json(KEY)["name"]).unwrap_or(&CHOICES[0]).to_string())
    }
    pub fn place_set(&mut self, label: &str, v: &str) -> bool {
        if label != ROW || !CHOICES.contains(&v) {
            return false;
        }
        if v == "Design" {
            // (the designer, over the song's page)
            if self.pl.current.is_none() {
                self.say("Layout: play a song first");
                return true;
            }
            (self.page, self.panel, self.home) = (None, None, false);
            self.place.open = true;
            return true;
        }
        self.place_take(ready(v), v, None);
        true
    }

    // a layout from now on, the parts gliding to it
    fn place_take(&mut self, parts: Parts, name: &str, win: Option<Vec2>) {
        let (was, made) = self.place_parts();
        if was != parts && win.is_none() {
            self.place.was = Some((was, self.t));
        }
        let made = if name == "Design" { win.map_or(made, |w| [w.x, w.y]) } else { [1280., 800.] };
        self.place.grows = name == "Split";
        self.place.now = Some((parts, made));
        self.store.set(
            KEY,
            if name == "Classic" || parts == [None; N] {
                Value::Null
            } else {
                let mut v = json!({ "name": name });
                if name == "Design" {
                    v["win"] = json!(made);
                    for (i, q) in parts.iter().enumerate().filter_map(|(i, q)| Some((i, (*q)?))) {
                        v[PARTS[i]] = q.json();
                    }
                }
                v
            },
        );
    }

    /// Over the song's page while it's designed (screen.rs): each part in its frame, and the ready ones.
    pub fn place_design(&mut self, ui: &mut egui::Ui, c: &Cx) {
        if !self.place.open {
            return;
        }
        let (ctx, p, th, win) = (c.ctx.clone(), c.p.clone(), c.th, vec2(c.w, c.h));
        let ui = &mut self.kbd_modal(ui, "layout");
        let all = Rect::from_min_size(Pos2::ZERO, win);
        ui.interact(all, egui::Id::unique("layout-back"), Sense::click_and_drag()); // (nothing under it takes a press)
        p.rect_filled(all, 0., Color32::from_black_alpha(90));
        let (mut parts, made) = self.place_parts();
        let fit = self.place_fit(win, made);
        parts.iter_mut().flatten().for_each(|q| q.k = (q.k * fit).clamp(SIZES.0, SIZES.1)); // (as they are in this window: changed here, they're designed in it)
        let (before, mut guide) = (parts, [None::<f32>; 2]);
        let edge = (0.04 * win.x).clamp(16., 56.); // (the page's own margins)
        let snap = self.knob(SNAP);
        let (grid, free, mut hot) = (grid_of(&snap), ctx.input(|i| i.modifiers.alt), None); // (Alt held: caught by nothing)
        let mut all_at: Vec<(usize, Rect)> = self.place.at.iter().enumerate().filter_map(|(i, r)| Some((i, (*r)?))).collect();
        all_at.sort_by_key(|x| self.place.hot == Some(x.0)); // (the piece the pointer's on, last: its name and × over the rest)
        for &(i, r) in &all_at {
            let own = self.place.own[i].unwrap_or(r);
            let piece = group(i).is_some(); // (a piece going with its group: put as it is there now, shown or hidden with it)
            let mut q = parts[i].unwrap_or(Put { side: 1, x: 0., y: 0., k: (r.width() / own.width().max(1.)).clamp(SIZES.0, SIZES.1), room: [r.width() / win.x, r.height() / win.y], off: group(i).and_then(|g| parts[g]).is_some_and(|g| g.off) }.moved(r.center(), r.size(), win));
            let f = if room(i) || piece { r } else { r.expand2(vec2(8., 5.)) };
            let held = self.place.grab.filter(|g| g.0 == i);
            let body = ui.interact(f, egui::Id::unique(("layout", i)), Sense::click_and_drag()).on_hover_cursor(if held.is_some() { CursorIcon::Grabbing } else { CursorIcon::Grab });
            let corner = Rect::from_center_size(f.right_bottom(), Vec2::splat(if piece { 14. } else { 22. })).translate(if room(i) { vec2(-8., -8.) } else { Vec2::ZERO });
            let size = ui.interact(corner, egui::Id::unique(("layout-size", i)), Sense::drag()).on_hover_cursor(CursorIcon::ResizeNwSe);
            let mut put = None;
            if body.drag_started() || size.drag_started() {
                let at = ctx.input(|i| i.pointer.press_origin()).unwrap_or_default();
                let by = size.drag_started();
                self.place.grab = Some((i, by, if by { r.max } else { r.center() } - at, r.min));
            }
            if let Some((_, by, off, min)) = self.place.grab.filter(|g| g.0 == i) {
                let at = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default() + off;
                if by {
                    // (sized from its upper left: a part keeps its shape, the timeline its height, the lyrics take any)
                    let d = at - min;
                    let s = match i {
                        LYRICS | RECORD => vec2(d.x.clamp(0.2 * win.x, win.x - 8.), d.y.clamp(0.18 * win.y, win.y - 62.)),
                        TIMELINE => vec2(d.x.clamp(0.12 * win.x, win.x - 8.), r.height()),
                        _ => own.size() * (d.x / own.width()).max(d.y / own.height()).clamp(SIZES.0, SIZES.1),
                    };
                    (q.k, q.room) = (s.x / own.width(), [s.x / win.x, s.y / win.y]);
                    put = Some(q.moved(min + s / 2., s, win));
                } else {
                    // (moved: its middle, or a side of it, caught by the window's middle and by the other parts' — Snap On —, or
                    // its edges by a grid's lines)
                    let mut m = at;
                    for x in (0..2).filter(|_| snap == "On" && !free) {
                        let (c, half) = (m[x], r.size()[x] / 2.);
                        let lines = [win[x] / 2., if x == 0 { edge } else { -99. }, if x == 0 { win.x - edge } else { -99. }].into_iter().chain(all_at.iter().filter(|o| o.0 != i && !room(o.0) && (group(o.0).is_none() || parts[o.0].is_some())).flat_map(|o| [o.1.center()[x], o.1.min[x], o.1.max[x]]));
                        let near = lines.flat_map(|l| [(l, l), (l, l + half), (l, l - half)]).min_by(|a, b| (a.1 - c).abs().total_cmp(&(b.1 - c).abs())).filter(|n| (n.1 - c).abs() < CATCH);
                        if let Some((l, to)) = near {
                            (m[x], guide[x]) = (to, Some(l));
                        }
                    }
                    if let (Some(n), false) = (grid, free) {
                        m = pos2(on_grid(m.x, r.width() / 2., n), on_grid(m.y, r.height() / 2., n));
                    }
                    put = Some(q.moved(m, r.size(), win));
                }
                if body.drag_stopped() || size.drag_stopped() {
                    self.place.grab = None;
                }
            }
            let on = css_to(&ctx, egui::Id::unique(("layout-h", i)), (body.hovered() || size.hovered() || held.is_some()) as u8 as f32, 0.2, crate::island::EASE, self.t);
            // (a piece: a fainter frame; its name, × and corner only while the pointer's on it — now, or the frame before)
            let lit = !piece || held.is_some() || body.hovered() || size.hovered() || self.place.hot == Some(i);
            let line = crate::ui::mix(Color32::from_white_alpha(if piece { 34 } else { 70 }), th.a, on);
            p.rect_stroke(f, 8., Stroke::new(1. + 0.5 * on, line), StrokeKind::Inside);
            if lit { p.circle(corner.center(), 4.5, th.bg, Stroke::new(1.5, line)); }
            // its name on the frame's line, and its × (hidden: its +)
            let name = txt(PARTS[i], 10., Fam::Mono, crate::ui::mix(Color32::from_white_alpha(200), th.a, on)).up();
            let tag = Rect::from_min_size(pos2(f.left() + 8., f.top() - if i == RECORD { -32. } else if room(i) { -8. } else { 8. }), vec2(name.width(&p) + 12., 16.)); // (the record's under the lyrics': their rooms one till it's moved)
            let tag = tag.translate(if lit { vec2((win.x - 26. - tag.right()).min(0.), 0.) } else { vec2(-1e5, -1e5) }); // (its × in the window)
            p.rect_filled(tag, 8., th.bg);
            name.paint(&p, tag.center(), Align2::CENTER_CENTER);
            let eye = pos2(tag.right() + 12., tag.center().y);
            let words = if q.off { format!("Show: {}", PARTS[i]) } else { format!("Hide: {}", PARTS[i]) };
            let hr = crate::ui::hit(ui, &format!("layout-eye{i}"), Rect::from_center_size(eye, Vec2::splat(20.)), &words).on_hover_text(words.as_str());
            p.circle(eye, 8., th.bg, Stroke::new(1., if hr.hovered() { th.a } else { line }));
            self.icons.paint(&p, if q.off { &icons::PLUS } else { &icons::X }, eye, 9., if hr.hovered() { th.a } else { Color32::from_white_alpha(200) });
            if hr.clicked() {
                put = Some(Put { off: !q.off, ..q });
            }
            if piece && (held.is_some() || body.hovered() || size.hovered() || hr.hovered()) {
                hot = Some(i);
            }
            if body.double_clicked() {
                (parts[i], put) = (None, None); // (its own place again)
            }
            if let Some(q) = put {
                parts[i] = Some(q);
            }
        }
        self.place.hot = hot;
        // (the lines it's caught by: a grid's, while a part's dragged)
        if let (Some(n), true, false) = (grid, self.place.grab.is_some_and(|g| !g.1), free) {
            let st = Stroke::new(1., Color32::from_white_alpha(14));
            (1..=(win.x / n) as i32).for_each(|k| { p.vline(k as f32 * n, all.y_range(), st); });
            (1..=(win.y / n) as i32).for_each(|k| { p.hline(all.x_range(), k as f32 * n, st); });
        }
        if let Some(x) = guide[0] {
            p.vline(x, all.y_range(), Stroke::new(1., fade(th.a, 0.7)));
        }
        if let Some(y) = guide[1] {
            p.hline(all.x_range(), y, Stroke::new(1., fade(th.a, 0.7)));
        }
        if parts != before {
            self.place_take(parts, "Design", Some(win));
        }

        // the ready ones and Done, at the top; how to, under them
        let names = ["Classic", "Centered", "Split", "Minimal", "Done"];
        let widths = names.map(|n| txt(n, 11., Fam::Mono, th.ink).width(&p) + 30.);
        let title = lbl(ROW, th.a);
        let wide = title.width(&p) + 20. + widths.iter().sum::<f32>() + 8. * 4. + 36.;
        let bar = Rect::from_min_size(pos2((win.x - wide) / 2., 12.), vec2(wide, 50.));
        crate::pages::shadow(&p, bar, 16., 20., 60., 0.5);
        p.rect_filled(bar, 25., fade(th.bg, 0.97));
        p.rect_stroke(bar, 25., Stroke::new(1., th.hair()), StrokeKind::Inside);
        ui.interact(bar, egui::Id::unique("layout-bar"), Sense::click_and_drag());
        let mut x = bar.left() + 20.;
        title.paint(&p, pos2(x, bar.center().y), Align2::LEFT_CENTER);
        x += title.width(&p) + 20.;
        let now = self.place_row(ROW).unwrap_or_default();
        let mut done = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        for (n, w) in names.into_iter().zip(widths) {
            if pill(ui, &p, &th, Rect::from_min_size(pos2(x, bar.top() + 9.), vec2(w, 32.)), n, n, n == now) {
                if n == "Done" {
                    done = true;
                } else {
                    self.place_take(ready(n), n, None);
                }
            }
            x += w + 8.;
        }
        let how = txt("Drag to move | Corner to resize | × to hide | Double-click: reset", 10.5, Fam::Mono, Color32::from_white_alpha(190));
        let hw = how.width(&p) + 20.;
        p.rect_filled(Rect::from_center_size(pos2(win.x / 2., bar.bottom() + 16.), vec2(hw, 20.)), 10., fade(th.bg, 0.8));
        how.paint(&p, pos2(win.x / 2., bar.bottom() + 16.), Align2::CENTER_CENTER);
        if done {
            (self.place.open, self.place.grab) = (false, None);
        }
    }

    /// Its line in the tests' log: the layout, whether it's being designed, each part that isn't in its own place; while
    /// it's designed, every frame where it is.
    pub fn place_log(&self) -> String {
        let at = |i: usize, r: Rect| format!(" {} {:.0},{:.0} {:.0}x{:.0}", PARTS[i], r.center().x, r.center().y, r.width(), r.height());
        let of = |i: usize| {
            let (q, r) = (self.place.now?.0[i]?, self.place.at[i]?);
            Some(if q.off { format!(" {} off", PARTS[i]) } else { at(i, r) })
        };
        let frames: Vec<String> = (0..N).filter(|_| self.place.open).filter_map(|i| Some(at(i, self.place.at[i]?))).collect();
        let frames = if frames.is_empty() { String::new() } else { format!(" | frames{}", frames.join(",")) };
        format!("   layout {} | design {} |{}{frames}", self.place_row(ROW).unwrap_or_default(), self.place.open, (0..N).filter_map(of).collect::<Vec<_>>().join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a part put somewhere is there again, in any window on the side it was put; kept and read back the same
    #[test]
    fn a_part_stays_where_it_is_put() {
        let (win, size) = (vec2(1280., 800.), vec2(160., 36.));
        for c in [pos2(200., 700.), pos2(640., 300.), pos2(1150., 732.), pos2(100., 60.)] {
            let q = Put::at(1, 0., 0., 1.).moved(c, size, win);
            assert!((q.middle(size, win) - c).length() < 0.01, "{c:?} {q:?}");
            let back = Put::read(&q.json()).unwrap();
            assert!((back.middle(size, win) - c).length() < 0.2, "{c:?} {back:?}");
        }
        // (near the right side and the foot: as far from them in a larger window)
        let q = Put::at(1, 0., 0., 1.).moved(pos2(1150., 732.), size, win);
        let c = q.middle(size, vec2(2560., 1440.));
        assert!((1440. - c.y - 68.).abs() < 0.01 && (c.x + 80. - 2560. * (1230. / 1280.)).abs() < 0.1, "{c:?}");
        assert_eq!(Put::read(&json!([1, 0.5])), None);
        assert_eq!(Put::read(&json!([9, 0.5, 0.5, 99., 0.1, 0.1, true])).unwrap().k, SIZES.1);
    }

    // a Design layout from a code: kept as it is, each part as the app keeps one; anything else dropped and counted
    #[test]
    fn a_shared_design_is_read_strictly() {
        let good = json!({ "win": [1280., 800.], "Song": [0, 0.04, -68., 1.2, 0., 0., false], "Lyrics": [1, 0.5, 0.45, 1., 0.9, 0.7, false], "Volume": [2, 0.96, -36., 1., 0., 0., true] });
        assert_eq!(design_read(&good), (Some(good.clone()), 0));
        let bad = json!({ "win": [1280, 800], "Song": [0, 0.04, -68., 1.2, 0, 0, false], "Lyrics": [1, 0.5, 1e300, 1, 0.9, 0.7, false], "Time": [1, 0.5, 0.5, 99, 0, 0, false],
            "Nope": [1, 0.5, 0.5, 1, 0, 0, false], "Buttons": [1.5, 0.5, 0.5, 1, 0, 0, false], "Actions": [1, "x", 0.5, 1, 0, 0, false] });
        let (v, n) = design_read(&bad);
        assert_eq!((v.unwrap().as_object().unwrap().len(), n), (2, 5), "only the song kept: a huge number, too large, an unknown part, half a side, a word");
        assert_eq!(design_read(&json!({ "win": [1e9, 800], "Song": [0, 0.04, -68., 1.2, 0, 0, false] })), (None, 1));
        assert_eq!(design_read(&json!({ "win": [1280, 800], "Nope": [0, 0, 0, 1, 0, 0, false] })), (None, 1));
        let many: serde_json::Map<String, Value> = (0..N + 2).map(|i| (format!("p{i}"), json!(0))).collect();
        assert_eq!(design_read(&Value::Object(many)), (None, 1));
    }

    // a design kept before the pieces (seven parts) reads as it was, its pieces none of their own: each where its group
    // takes it, exactly as the group's own move takes it; one with pieces of their own keeps them
    #[test]
    fn old_designs_read_the_same_and_pieces_go_with_their_groups() {
        let old = json!({ "win": [1280., 800.], "Buttons": [1, 0.5, -68., 1.5, 0., 0., false], "Time": [2, 0.96, -36., 1., 0., 0., true] });
        assert_eq!(design_read(&old), (Some(old.clone()), 0));
        assert!((7..N).all(|i| Put::read(&old[PARTS[i]]).is_none()), "no piece of its own");
        let (gown, own) = (Rect::from_min_size(pos2(51., 682.), vec2(322., 100.)), Rect::from_center_size(pos2(169., 732.), vec2(100., 100.)));
        let (c, s, op) = follow((pos2(640., 400.), gown.size() * 1.5, 0.25), gown, own);
        let tf = TSTransform::from_translation(vec2(640., 400.)) * TSTransform::from_scaling(1.5) * TSTransform::from_translation(-gown.center().to_vec2());
        let (a, b) = (Rect::from_center_size(c, s), tf.mul_rect(own));
        assert!((a.min - b.min).length() < 1e-3 && (a.max - b.max).length() < 1e-3 && op == 0.25, "{a:?} {b:?}");
        assert_eq!(follow((gown.center(), gown.size(), 1.), gown, own), (own.center(), own.size(), 1.), "its group in its own place: so is it");
        let new = json!({ "win": [1280., 800.], "Buttons": [1, 0.5, -68., 1.5, 0., 0., false], "Play": [1, 0.5, 0.5, 2., 0., 0., false], "Like": [2, 0.9, -40., 1., 0., 0., true], "Record": [0, 0.05, 0.5, 1., 0.4, 0.6, false] });
        assert_eq!(design_read(&new), (Some(new.clone()), 0));
        let every: serde_json::Map<String, Value> = PARTS.iter().map(|p| (p.to_string(), json!([1, 0.5, 0.5, 1., 0.1, 0.1, false]))).chain([("win".to_string(), json!([1280., 800.]))]).collect();
        assert_eq!(design_read(&Value::Object(every)).0.map(|v| v.as_object().unwrap().len()), Some(N + 1), "every part");
    }

    // each piece by its name, in its group; each button and action by the page's name for it
    #[test]
    fn every_piece_has_its_group() {
        assert!(PARTS.iter().all(|p| PARTS.iter().filter(|x| *x == p).count() == 1));
        for (id, name) in IDS.iter().zip(["Skip back", "Previous", "Play", "Next", "Skip forward", "Shuffle", "Repeat", "Like", "Sing", "Queue", "More", "Sound"]) {
            assert_eq!(PARTS[of(id)], name);
        }
        let named = |i: usize| PARTS[i];
        assert_eq!([COVER, TITLE, ARTIST, FROM, CLOCK, SYNC, RECORD].map(named), ["Cover", "Title", "Artist", "From", "Song time", "Sync", "Record"]);
        assert!((0..7).chain([RECORD]).all(|i| group(i).is_none()), "the seven and the record: parts of their own");
        assert!((7..RECORD).all(|i| group(i).is_some()));
        assert_eq!([of("back10"), of("repeat"), of("like"), of("sound"), COVER, FROM, CLOCK, SYNC].map(group), [BUTTONS, BUTTONS, ACTIONS, ACTIONS, SONG, SONG, TIME, TIME].map(Some));
        assert!(room(LYRICS) && room(RECORD) && !room(TIMELINE) && !room(of("play")));
    }

    // Customize › Layout's choices: none kept is today's — snapped as today (6 px), gliding 0.5 s; never a shorter glide
    #[test]
    fn snap_and_glide_default_to_todays() {
        let k = |l: &str| crate::knobs::find(l).unwrap();
        assert_eq!((k(SNAP).today, k(GLIDE_ROW).today, SNAPS[0], GLIDES[0]), ("On", "0.5 s", "On", "0.5 s"));
        assert_eq!((k(SNAP).group, k(GLIDE_ROW).group), (Some(2), Some(2)), "both in the song page's codes, as the layout");
        assert_eq!((GLIDE, glide_of(""), glide_of("0.5 s"), glide_of("0.8 s"), glide_of("1.2 s"), CATCH), (0.5, 0.5, 0.5, 0.8, 1.2, 6.));
        assert!(GLIDES.iter().all(|g| glide_of(g) >= GLIDE));
        assert_eq!(SNAPS.map(grid_of), [None, None, Some(8.), Some(16.), Some(32.)]);
        // (a grid: the part's edge on its nearest line)
        assert_eq!((on_grid(103., 17., 8.), on_grid(100., 50., 16.), on_grid(9., 4., 32.)), (105., 98., 4.));
    }

    #[test]
    fn the_ready_ones_are_told_apart_and_classic_is_the_apps_own() {
        assert_eq!(ready("Classic"), [None; N]);
        for n in ["Centered", "Split", "Minimal"] {
            assert!(CHOICES.contains(&n) && ready(n) != [None; N], "{n}");
        }
        assert!(ready("Minimal")[SONG].unwrap().off && !ready("Minimal")[BUTTONS].unwrap().off);
    }

    // moved and sized: its presses go where it's drawn, and back
    // (the panel behind the controls: one bar where they stand in a row, one each where they're apart)
    #[test]
    fn near_parts_share_a_ground() {
        let r = |x: f32, w: f32| Rect::from_min_size(pos2(x, 900.), vec2(w, 100.));
        assert_eq!(joined([r(40., 322.), r(990., 156.), r(384., 600.)].into_iter()), vec![Rect::from_min_max(pos2(40., 900.), pos2(1146., 1000.))]);
        assert_eq!(joined([r(40., 100.), r(600., 100.)].into_iter()).len(), 2);
    }

    #[test]
    fn a_moved_parts_presses_go_with_it() {
        let r = Rect::from_min_size(pos2(10., 20.), vec2(30., 40.));
        assert_eq!(to(r), r);
        AT.set(TSTransform::from_translation(vec2(100., 0.)) * TSTransform::from_scaling(2.));
        assert_eq!(to(r), Rect::from_min_size(pos2(120., 40.), vec2(60., 80.)));
        assert_eq!((from(to(r)), from_pos(to_pos(r.min)), scale()), (r, r.min, 2.));
        AT.set(TSTransform::IDENTITY);
    }
}
