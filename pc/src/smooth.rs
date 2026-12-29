// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Smooth: what opens, closes or changes comes in and goes out as one layer (the user's choice of 6 Dec: in place of the
// page's wipe from the top). A part of the screen — a region: the page or the player, the stage, a panel, a menu, a
// dialog — says each frame what it shows; when that changes, what it showed goes (its last frame, drawn once into a
// picture of its own) and what it shows now comes in (drawn into another, frame by frame), each picture faded and
// settled as a whole: nothing in it shows through what's over it. A change's clock starts on its first drawn frame
// and moves a thirtieth of a second a frame at most: a slow frame never eats the motion or makes it jump. Covers that
// come later fade in where they are. And the tests' meter: how long each frame took to make, from a press on.

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use egui::emath::TSTransform;
use egui::epaint::{ClippedPrimitive, ClippedShape, ColorMode, Primitive};
use egui::layers::ShapeIdx;
use crate::motion::{self, Spring};
use egui::epaint::Vertex;
use egui::{vec2, Color32, Mesh, PaintCallback, Pos2, Rect, Shape, TextureId};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use wgpu::util::DeviceExt;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- how things move ----------

fn eo(x: f64) -> f32 {
    1. - (1. - x.clamp(0., 1.) as f32).powi(3) // (an ease out: quick, then settling)
}

/// How a region's change looks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Page, // (a page coming in row by row as the one before recedes; back to the one before, the way it came)
    Home, // (the player coming back from a page: always the way back)
    Pop,  // (a panel, a menu, a dialog: grown out of the press that opened it — motion.rs's spring)
    Fade, // (the stage's views, one into another: as a page)
    Own,  // (what comes in its own way — home's parts, one after another: pages.rs —, drawn as it is; what goes recedes under it)
}

/// How much of a message is seen `a` seconds after it came and `b` before it goes: eased in, eased away.
pub fn toast(a: f64, b: f64) -> f32 {
    if !crate::cursor::motion() {
        return (a >= 0. && b > 0.) as u8 as f32; // (less motion: there, then gone)
    }
    eo(a / 0.3).min(eo(b / 0.25))
}

// ---------- the regions ----------

struct Out {
    key: u64, // (what it showed: opened again as it closes, it comes back from where it is)
    shapes: Vec<ClippedShape>,
    dims: Vec<ClippedShape>, // (a dim under what went: faded by itself, never shrunk)
    pic: Option<Arc<Target>>,
    gen: u64, // (the letters' atlas its shapes were laid out in: its picture made again while it's the same — end)
    at: (Pos2, bool),
    rect: (Rect, f32), // (where it was, and its corners' radius)
    k: f32, // (how much of it was seen when it began to go: a change that cut in on another)
    sp: Spring,          // (how open it still is: closing on the spring, from where it was)
    from: Option<Pos2>,  // (the press it opened from: it closes back into it)
    a: f32,              // (how much of it is seen now)
    rows: f32,           // (its rows' clock as it began to go: one cut short as it came hadn't all of them in)
}

struct Run {
    start: u64,
    t: f64,
    back: bool,
    look: Look,
    out: Option<Out>,
    seen: f32,
    sp: Spring,         // (how open what comes is: on the spring)
    from: Option<Pos2>, // (the press it grows from: none — from its middle)
    a0: f32,            // (how much of it was seen as it began: one turned back mid-way)
    rows: f32,          // (… its rows' clock then, and how much of what's in it still was: Out's)
    held: f32,
    grow: Option<(Rect, f32, bool)>, // (a page opened from a folder: the folder's place and corners — back: shrinking into it)
    began: f64, // (the time it began at, and how many frames it has been drawn in: the tests' log of how long each change took — took)
    frames: u32,
}

struct Reg {
    name: &'static str,
    key: u64,
    drawn: u64, // (the frame it was last drawn in)
    last: Vec<ClippedShape>,
    run: Option<Run>,
    from: Option<Pos2>, // (the press what it shows opened from)
}

// (a picture made this frame: undone at the frame's end if the letters' atlas moved under it)
struct Made {
    layer: egui::LayerId,
    from: usize,
    reg: usize,
    seen: f32,
    tf: TSTransform,
    pop: bool, // (a panel's: its dims are under, in the first place — not faded again with what's in it)
}

struct St {
    frame: u64,
    step: f64,
    now: f64,
    back: u64,
    regs: Vec<Reg>,
    made: Vec<Made>,
    atlas: ([usize; 2], f32),
    gen: u64, // (… and egui's count of them: epaint's generation, the last frame's)
    born: Vec<(TextureId, f64)>,
    ahead: Vec<(&'static str, usize)>, // (what's made ahead, each by its name: the next step of it — ahead)
    stepped: u64,                       // (the frame one was last made in)
    tap: Option<(Pos2, u64)>,           // (the last press let go, and its frame: what opens grows out of it)
    grow: Option<(Rect, f32, u64)>,     // (a folder pressed — its place, corners and frame: the next page grows out of it)
    opened: Option<(&'static str, Rect, f32)>, // (the region whose page grew out of a folder, and the folder: back shrinks into it)
    gaps: [f64; 5], // (the last five frames' gaps while frames came one after another: what `most` goes by)
    rest: (Option<f32>, Option<(f32, f64)>), // (the next frame comes after a rest, a refresh its step — frame.rs; this one did — rested)
}
const ST0: St = St { frame: 0, step: 0., now: 0., back: 0, regs: Vec::new(), made: Vec::new(), atlas: ([0, 0], 0.), gen: 0, born: Vec::new(), ahead: Vec::new(), stepped: 0, tap: None, grow: None, opened: None, gaps: [0.; 5], rest: (None, None) };
static ST: Mutex<St> = Mutex::new(ST0);

// (how many changes have begun since the start: the tests' log — none with less motion)
static CHANGES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn changes() -> u32 {
    CHANGES.load(std::sync::atomic::Ordering::Relaxed)
}

// (each change that has finished: how long it took by the clock of the app, the time its own clock moved, and the frames it
// was drawn in — the tests' log: a change lasts its time, not its frames, on a slow chip as on a quick one)
static TOOK: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The changes finished since the last call, for the tests' log (main.rs).
pub fn took() -> Vec<String> {
    std::mem::take(&mut *lock(&TOOK))
}

/// The next change of page goes back (Back, Esc, Home): it leaves the way it came.
pub fn back() {
    let mut st = lock(&ST);
    st.back = st.frame;
}

/// The next page grows out of `r` (a folder pressed, its corners' radius: tiles.rs) — and going back from it, shrinks
/// back into it.
pub fn grow_from(r: Rect, rad: f32) {
    let mut st = lock(&ST);
    st.grow = Some((r, rad, st.frame));
}

/// What a first opening would make in its first frame (a face opened for its words), made ahead instead: `step(k)` makes
/// `name`'s k-th, till it says there's no more (false) — from two seconds on, while nothing changes, one step of one of
/// them every sixth frame.
pub fn ahead(name: &'static str, step: impl FnOnce(usize) -> bool) {
    let k = {
        let mut st = lock(&ST);
        if st.ahead.iter().find(|a| a.0 == name).is_none_or(|a| a.1 != usize::MAX) {
            ASKED.store(st.frame, std::sync::atomic::Ordering::Relaxed); // (still to make: the window doesn't rest — busy)
        }
        st_ahead(&mut st, name)
    };
    let Some(k) = k else { return };
    let next = if step(k) { k + 1 } else { usize::MAX }; // (not under the lock: what it draws may ask this part)
    let mut st = lock(&ST);
    match st.ahead.iter_mut().find(|a| a.0 == name) {
        Some(a) => a.1 = next,
        None => st.ahead.push((name, next)),
    }
}

/// Something of its own still on its way — a change running, a step of what's made ahead still to make: the window
/// isn't left to rest till it's done (main.rs; frame.rs).
pub fn busy() -> bool {
    let st = lock(&ST);
    st.regs.iter().any(|r| r.run.is_some() && r.drawn + 1 >= st.frame) || ASKED.load(std::sync::atomic::Ordering::Relaxed) + 1 >= st.frame
}

/// The frames drawn — Windows' own frame draws none that's the same as the last at rest (frame.rs): the tests' count.
pub static DRAWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Windows' own frame, before a frame: whether it comes after a rest — none drawn while nothing moved (frame.rs) —, and a
/// refresh's length then.
pub fn rest(step: Option<f32>) {
    lock(&ST).rest.0 = step;
}

/// This frame comes after a rest: a refresh's length, and the clock of the frame before it — what moves by its own
/// clock steps by a refresh's length if it was drawn then, as it would have with a frame at each refresh all along
/// (swipe.rs). None for any other frame.
pub fn rested() -> Option<(f32, f64)> {
    lock(&ST).rest.1
}
static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // (the frame a step was last asked for, still to make)

/// Whether two frames' shapes draw the same — egui's own comparison, but a text's or a mesh's own the same one first (one
/// laid out the same is the same one), and a paint callback by its look (`look`: one without is taken as changed — what
/// its program draws may be new). Windows' own frame draws nothing again while they do (frame.rs).
pub fn same(a: &[ClippedShape], b: &[ClippedShape]) -> bool {
    fn one(a: &Shape, b: &Shape) -> bool {
        match (a, b) {
            (Shape::Vec(x), Shape::Vec(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| one(x, y)),
            (Shape::Text(x), Shape::Text(y)) => {
                (Arc::ptr_eq(&x.galley, &y.galley) || x.galley == y.galley) && (x.pos, x.underline, x.fallback_color, x.override_text_color, x.opacity_factor, x.angle) == (y.pos, y.underline, y.fallback_color, y.override_text_color, y.opacity_factor, y.angle)
            }
            (Shape::Mesh(x), Shape::Mesh(y)) => Arc::ptr_eq(x, y) || x == y,
            (Shape::Callback(x), Shape::Callback(y)) => x.rect == y.rect && look(x).is_some_and(|l| look(y) == Some(l)),
            // (a line coloured along its length — the beat ring's live one: cover.rs —: its colour the same at each of its points)
            (Shape::Path(x), Shape::Path(y)) if matches!((&x.stroke.color, &y.stroke.color), (ColorMode::UV(_), ColorMode::UV(_))) => {
                let (ColorMode::UV(f), ColorMode::UV(g)) = (&x.stroke.color, &y.stroke.color) else { return false };
                let r = Rect::from_points(&x.points);
                (&x.points, x.closed, x.fill, x.stroke.width, x.stroke.kind) == (&y.points, y.closed, y.fill, y.stroke.width, y.stroke.kind) && x.points.iter().all(|p| f(r, *p) == g(r, *p))
            }
            _ => a == b,
        }
    }
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.clip_rect == y.clip_rect && x.transform_after_tessellation == y.transform_after_tessellation && one(&x.shape, &y.shape))
}

// (`name`'s next step, when this frame makes one)
fn st_ahead(st: &mut St, name: &str) -> Option<usize> {
    let k = st.ahead.iter().find(|a| a.0 == name).map_or(0, |a| a.1);
    if k == usize::MAX || st.now < 2. || st.frame % 6 != 0 || st.stepped == st.frame || st.regs.iter().any(|r| r.run.is_some()) {
        return None;
    }
    st.stepped = st.frame;
    Some(k)
}

/// What a region shows, as a number (its Debug words, hashed).
pub fn key(x: &impl std::fmt::Debug) -> u64 {
    use std::hash::Hasher;
    // (the words hashed as they're written: no String made of them, every frame, for each region)
    struct To(std::collections::hash_map::DefaultHasher);
    impl std::fmt::Write for To {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.write(s.as_bytes());
            Ok(())
        }
    }
    let mut h = To(Default::default());
    let _ = std::fmt::write(&mut h, format_args!("{x:?}"));
    h.0.finish()
}

/// Where a region's drawing begins.
pub fn mark(ui: &egui::Ui) -> ShapeIdx {
    ui.ctx().graphics(|g| g.get(ui.layer_id()).map_or(ShapeIdx(0), |l| l.next_idx()))
}

/// Something drawn over the rest (a menu, a dialog, a sheet): in as it begins to draw anything, out as it stops, and
/// one in place of another when `what` it shows changes (a menu's own page).
pub fn pop(ui: &egui::Ui, name: &'static str, from: ShapeIdx, what: impl std::fmt::Debug) {
    {
        // (its first frame: as if nothing was there the frame before — a dialog up at the start comes in too)
        let mut st = lock(&ST);
        if !st.regs.iter().any(|r| r.name == name) {
            let drawn = st.frame.saturating_sub(1);
            st.regs.push(Reg { name, key: 0, drawn, last: Vec::new(), run: None, from: None });
        }
    }
    let drawn = ui.ctx().graphics(|g| g.get(ui.layer_id()).is_some_and(|l| l.all_entries().skip(from.0).any(|c| !matches!(c.shape, Shape::Noop))));
    end(ui, name, if drawn { key(&what) | 1 } else { 0 }, from, Look::Pop);
}

/// After a region's drawing (from `from`): `key`, what it shows now. When that changed since the frame before, the
/// change begins — and while it runs, the region's drawing is put in pictures, shown faded and settled as a whole.
pub fn end(ui: &egui::Ui, name: &'static str, key: u64, from: ShapeIdx, look: Look) {
    let (ctx, layer) = (ui.ctx(), ui.layer_id());
    let shapes: Vec<ClippedShape> = ctx.graphics(|g| g.get(layer).map(|l| l.all_entries().skip(from.0).cloned().collect()).unwrap_or_default());
    let (win, ppp) = (ctx.viewport_rect(), ctx.pixels_per_point());
    let size = [(win.width() * ppp).round() as u32, (win.height() * ppp).round() as u32];
    let tap = ctx.input(|i| if i.pointer.any_released() { i.pointer.interact_pos() } else { None });
    let mut guard = lock(&ST);
    let st = &mut *guard;
    if let Some(p) = tap {
        st.tap = Some((p, st.frame));
    }
    let i = st.regs.iter().position(|r| r.name == name).unwrap_or_else(|| {
        st.regs.push(Reg { name, key, drawn: 0, last: Vec::new(), run: None, from: None });
        st.regs.len() - 1
    });
    let (frame, step, back) = (st.frame, st.step, st.back > 0 && st.frame <= st.back + 1);
    let tap = st.tap.filter(|t| t.1 + 2 >= frame).map(|t| t.0); // (a press let go these last frames: what opens grows out of it)
    // (a page opened from a folder pressed these last frames: it grows out of it; back from it, it shrinks into it)
    let folder = st.grow.filter(|g| g.2 + 2 >= frame && look == Look::Page).map(|g| (g.0, g.1, false));
    let folder = folder.or(st.opened.filter(|o| o.0 == name && back).map(|o| (o.1, o.2, true)));
    let reg = &mut st.regs[i];
    let on = reg.drawn + 1 == frame;
    reg.drawn = frame;
    if !on {
        // (not drawn the frame before — the page over it: as it is, no change)
        (reg.key, reg.run, reg.last) = (key, None, shapes);
        return;
    }
    if key != reg.key && !crate::cursor::motion() && folder.is_none() {
        // (less motion asked for — the page's prefers-reduced-motion: no transition —: the new at once)
        (reg.key, reg.run, reg.last) = (key, None, shapes);
        return;
    }
    let pop = look == Look::Pop;
    if key != reg.key {
        let was = std::mem::replace(&mut reg.key, key);
        let prev = reg.run.take();
        let k = prev.as_ref().map_or(1., |r| r.seen);
        let went = reg.from;
        let (dims, old) = if pop { split(std::mem::take(&mut reg.last), win) } else { (Vec::new(), std::mem::take(&mut reg.last)) };
        // (a turn back mid-way: what goes keeps where what came had got to, and how fast; what comes back, where it went, out
        // of the place it was going into. Shut again isn't one: nothing comes back)
        let turned = prev.as_ref().filter(|_| pop && key != 0).and_then(|r| r.out.as_ref()).filter(|o| o.key == key);
        if pop && key != 0 {
            reg.from = turned.map_or(tap, |o| o.from); // (opened — or one in place of another — by a press: it grows out of it)
        }
        let (sp, a0, rows, held) = turned.map_or((Spring::at(0.), 0., 0., 0.), |o| (o.sp, o.a, o.rows, o.held().0));
        let turned = turned.is_some();
        let out_sp = prev.as_ref().filter(|_| pop).map_or(Spring::at(1.), |r| r.sp);
        // (one still closing as another comes — a press on another's button closes the first as it goes down, opens the next as
        // it's let go —, or as what came goes again: the one there's more of on the screen goes on closing. What's shut by a
        // press beside it is still drawn on that frame, as nothing's: never seen, never what goes)
        let under = prev.as_ref().filter(|r| pop && r.look == look && !turned).and_then(|r| r.out.as_ref()).map_or(0., |o| o.a * o.sp.x);
        let more = under <= 0. || k * out_sp.x > under;
        let out = (more && (!blank(&old) || !dims.is_empty())).then(|| Out { key: was, at: middle(&old, win, ppp), rect: bounds(&old, win, ppp), shapes: old, dims, pic: None, gen: st.gen, k, sp: out_sp, from: went, a: k, rows: prev.as_ref().map_or(9., |r| r.rows + r.t as f32) });
        let out = out.or_else(|| prev.filter(|r| pop && r.look == look && !turned).and_then(|r| r.out));
        CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if folder.is_some() || st.opened.is_some_and(|o| o.0 == name) {
            st.opened = folder.filter(|g| !g.2).map(|g| (name, g.0, g.1));
        }
        reg.run = Some(Run { start: frame, t: 0., back: look == Look::Home || back, look, out, seen: 0., sp, from: reg.from, a0, rows, held, grow: folder, began: st.now, frames: 0 });
    }
    let Some(run) = reg.run.as_mut() else {
        reg.last = shapes;
        return;
    };
    let dt = if run.start != frame { step as f32 } else { 0. };
    run.t += dt as f64;
    run.frames += 1;
    let (dims, body) = if pop { split(shapes.clone(), win) } else { (Vec::new(), shapes.clone()) };
    let at = middle(&body, win, ppp);
    // this frame's pose: what comes (seen, moved, its shape), what goes, the dims under them; and whether it's over
    type Pose = (f32, TSTransform, Option<Blob>);
    let none: Pose = (0., TSTransform::IDENTITY, None);
    let (inn, out, dim, over, seen): (Pose, Pose, (f32, f32), bool, f32) = match run.look {
        // a page opened from a folder (tiles.rs): it grows out of the folder's place to the whole window on the spring,
        // shown through the folder's own corners as they relax, as the page it was on recedes; back: it shrinks into the
        // folder again over the page coming back. Less motion: a plain cross-fade
        Look::Page | Look::Home | Look::Fade if run.grow.is_some() => {
            let (fr, rad, shrink) = run.grow.unwrap_or((win, 0., false));
            let moving = run.sp.step(1., motion::OPEN, dt);
            let (p, g) = (run.sp.x, run.sp.x.clamp(0., 1.));
            // (the picture in r: scaled to cover it, about their middles)
            let place = |r: Rect| {
                let k = (r.width() / win.width()).max(r.height() / win.height());
                TSTransform::from_translation(r.center().to_vec2()) * TSTransform::from_scaling(k) * TSTransform::from_translation(-win.center().to_vec2())
            };
            let lerp = |a: Rect, b: Rect, t: f32| Rect::from_min_max(a.min + (b.min - a.min) * t, a.max + (b.max - a.max) * t);
            if !crate::cursor::motion() {
                let g = eo(run.t / 0.3);
                let out = run.out.as_ref().map_or(none, |o| (o.k * (1. - g), TSTransform::IDENTITY, None));
                ((g, TSTransform::IDENTITY, None), out, (0., 0.), g >= 1., g)
            } else if !shrink {
                let r = lerp(fr, win, p);
                let a = eo(run.t / 0.12);
                let inn = (a, place(r), Some(Blob { rad: rad * (1. - g), ..sheet(r, a) }));
                let out = run.out.as_ref().map_or(none, |o| {
                    let tf = about(o.at.0, 1. - 0.03 * g);
                    let k = o.k * (1. - g * g);
                    (k, tf, Some(Blob { shade: 1. - 0.4 * g, ..sheet(tf.mul_rect(win), k) }))
                });
                (inn, out, (0., 0.), !moving, a)
            } else {
                let tf = about(at.0, 0.97 + 0.03 * p);
                let inn = (g, tf, Some(Blob { shade: 0.6 + 0.4 * g, ..sheet(tf.mul_rect(win), g) }));
                let r = lerp(win, fr, p);
                let out = run.out.as_ref().map_or(none, |o| {
                    let k = o.k * (1. - ((g - 0.75) / 0.25).clamp(0., 1.));
                    (k, place(r), Some(Blob { rad: rad * g, ..sheet(r, k) }))
                });
                (inn, out, (0., 0.), !moving, g)
            }
        }
        // a page, the stage's views: what goes recedes (a little smaller, dimmed — over the whole window, a little larger:
        // never shrinking from its edges) as what comes rises in row by row from the top, each row 28 px under its place
        // at first, from a little larger; the two cross row by row, never a blank between. Back: the way it came — what
        // comes from a little smaller, rising less, what goes a little larger. Never a wipe
        Look::Page | Look::Home | Look::Fade => {
            let moving = run.sp.step(1., motion::OPEN, dt);
            let back = run.back && run.look != Look::Fade;
            let (p, g) = (run.sp.x, run.sp.x.clamp(0., 1.));
            let s = if back { 0.97 + 0.03 * p } else { (1. + 0.015 * (1. - p)).max(1.) };
            let tf = about(at.0, s);
            // (its bottom row 80 ms behind its top at most: the whole page rising in with its top a hair ahead — a fifth
            // of a second between them read as a curtain drawn down the window, the page wipe the user turned down)
            let wave = Some((run.t as f32, (win.height() / 800. * 0.08).min(0.08)));
            let d = Blob { wave, rise: if back { 12. } else { 28. }, ..sheet(tf.mul_rect(win), 1.) };
            let inn = (d.c(0.), tf, Some(d));
            let out = run.out.as_ref().map_or((0., TSTransform::IDENTITY, None), |o| {
                let tf = about(o.at.0, if back || o.at.1 { 1. + 0.025 * g } else { 1. - 0.03 * g });
                (o.k, tf, Some(Blob { wave, gone: true, shade: 1. - 0.3 * g, ..sheet(tf.mul_rect(win), o.k) }))
            });
            (inn, out, (0., 0.), !moving && d.c(1.) >= 1., inn.0)
        }
        // a panel, a menu, a dialog: a drop at the press swelling to its size, round till it's there; closing back into it
        Look::Pop => {
            let opening = !blank(&body) && run.sp.step(1., motion::OPEN, dt);
            let a = run.a0 + (1. - run.a0) * eo(run.t / if run.from.is_some() { 0.09 } else { 0.2 });
            // (what's in it: row by row, top to bottom, the first with the drop — rows about 30 ms apart, a fifth of a
            // second from the first to the last at most —, each risen into place over it as the drop swells)
            let b = bounds(&body, win, ppp);
            let c = 1. - (1. - run.held) * (1. - motion::settle(run.t, ROW));
            // (one that came back: its corners by its last row, as when it closes — Out::held)
            let last = if run.rows > 0. { motion::settle(run.rows as f64 + run.t - later(b.0) as f64, ROW).min(c) } else { 0. };
            let mut inn = grow(run.sp.x, run.from, b, a, last);
            if let Some(d) = inn.2.as_mut() {
                *d = d.filled((run.rows + run.t as f32, later(b.0)), c);
                // (in place of another, frosted: at its left it has what stands on that one there, a cover's colour; at its
                // right, clear of its scroll bar, nothing ever stands)
                if run.out.is_some() && body.iter().any(|s| held(&s.shape)) {
                    d.fill.x = b.0.right() - 2.5;
                }
                inn.0 = a * d.c(0.);
            }
            let rows_in = inn.2.is_none_or(|d| d.c(1.) >= 1.);
            let (o, closing) = match run.out.as_mut() {
                Some(o) => {
                    o.sp.step(0., motion::CLOSE, dt);
                    o.a = ((o.sp.x - 0.02) / 0.3).clamp(0., 1.).min(o.a);
                    // (what's in it folds back with the sheet into the press, fading as it goes — seen till the sheet is
                    // about a third of its size, about .2 s —; the drop, shrinking, after: about 70 % of the opening)
                    let (c, last) = o.held();
                    let mut g = grow(o.sp.x, o.from, o.rect, o.a, last);
                    if let Some(d) = g.2.as_mut() {
                        *d = d.filled((o.rows, later(o.rect.0)), c);
                        g.0 = o.a * d.c(0.);
                    }
                    (g, o.sp.x > 0.01)
                }
                None => ((0., TSTransform::IDENTITY, None), false),
            };
            let dims_out = run.out.as_ref().map_or(0., |o| o.sp.x.clamp(0., 1.));
            (inn, o, (run.sp.x.clamp(0., 1.), dims_out), !opening && !closing && rows_in, a)
        }
        // what comes in its own way: as it is, crisp; what goes recedes under it (a little smaller, dimmed — over the whole
        // window, a little larger) and fades on the spring its first part comes in on — the two cross, never a blank between
        Look::Own => {
            let g = motion::settle(run.t, motion::SETTLE);
            let out = run.out.as_ref().map_or((0., TSTransform::IDENTITY, None), |o| {
                let tf = about(o.at.0, if o.at.1 { 1. + 0.025 * g } else { 1. - 0.03 * g });
                let a = (1. - g) * o.k;
                (a, tf, Some(Blob { shade: 1. - 0.3 * g, ..sheet(tf.mul_rect(win), a) }))
            });
            ((1., TSTransform::IDENTITY, None), out, (0., 0.), out.0 < 0.002, 1.)
        }
    };
    if over {
        let said = format!("   change {name} | took {:.2} s | its clock {:.2} s | frames {}", st.now - run.began, run.t, run.frames);
        lock(&TOOK).push(said);
        (reg.run, reg.last) = (None, shapes);
        return;
    }
    run.seen = seen;
    // the dims: each faded where it is, by the spring of what's over it
    let mut put = Vec::new();
    for (d, a) in run.out.iter().flat_map(|o| o.dims.iter().map(|d| (d, dim.1))).chain(dims.iter().map(|d| (d, dim.0))) {
        let mut d = d.clone();
        faded(&mut d, a, TSTransform::IDENTITY);
        put.push(d.shape);
    }
    // each drop's shadow, deepening as it lifts — the panel's own (in its picture) taking over as what's in it comes (a
    // sheet of glass has a light one: its drop too, never a dark band round it as it comes)
    let dark = if crate::themes::look::glass() { 48. } else { 120. };
    for d in [inn.2, out.2].into_iter().flatten() {
        let s = d.a * d.lift * (1. - d.c(1.));
        if s > 0.004 {
            let r = d.r.translate(vec2(0., 3. + 15. * d.lift));
            put.push(Shape::Rect(egui::epaint::RectShape::filled(r, d.rad, Color32::from_black_alpha((dark * s) as u8)).with_blur_width(16. + 40. * d.lift)));
        }
    }
    // what goes: drawn once into a picture on the change's first frame (in place of its own drawing that frame — the
    // next frames have only what comes to draw), shown going — one with a frosted pane in it drawn again each frame, its
    // frost live as it goes (the lead's word, 22 Dec: it stood still the 0.3 s a panel closes in), while its letters are
    // where the atlas has them (not emptied since: gen)
    // (its letters are all in the atlas as the graphics card has it now — last frame's —: drawn for that one, the
    // picture is right even when this frame's new letters grow the atlas, and is never undone)
    let mut over_in = None;
    let (seen_in, seen_out) = (shows(&inn), shows(&out));
    let atlas = st.atlas.0;
    if let Some(o) = run.out.as_mut() {
        let live = o.pic.is_some() && o.gen == egui::epaint::text::generation() && o.shapes.iter().any(|s| held(&s.shape));
        if (o.pic.is_none() || live) && seen_out > 0.002 && !blank(&o.shapes) {
            if let Some((cb, t)) = picture(ctx, o.shapes.clone(), size, Some(atlas)) {
                put.push(cb);
                o.pic = Some(t);
            }
        }
        if let (Some(t), true) = (&o.pic, seen_out > 0.002) {
            put.push(shown(t.id, out.0, out.1, win, out.2, ppp));
            if run.grow.is_some_and(|g| g.2) {
                over_in = put.pop(); // (back into a folder: what goes over what comes)
            }
        }
    }
    // what comes: this frame's drawing, drawn into a picture, shown coming in — or (a part only egui can draw in it,
    // the graphics card's program not made yet) each part faded on its own; one that comes in its own way, as it is
    let (tf, own) = (inn.1, run.look == Look::Own);
    let (mut each, mut drawn, mut over) = (false, false, Vec::new());
    if seen_in > 0.002 && !blank(&body) && !own {
        match picture(ctx, body, size, None) {
            Some((cb, t)) => {
                over.push(cb);
                over.push(shown(t.id, inn.0, tf, win, inn.2, ppp));
                drawn = true;
            }
            None => each = true,
        }
    }
    over.extend(over_in);
    // (what's under — the dims, the shadows, what goes — in the region's first place, always: never a frame without
    // it; the region's own drawing one place on — hidden under what comes's picture, or each part faded, or as it is)
    let at = ctx.graphics_mut(|g| {
        let l = g.entry(layer);
        l.add(win, Shape::Noop);
        for (k, s) in shapes.iter().enumerate() {
            let mut s = s.clone();
            if each && !(pop && a_dim(&s, win)) {
                faded(&mut s, inn.0, tf); // (a dim is under, in the first place, already)
            } else if !own {
                s.shape = Shape::Noop;
            }
            l.mutate_shape(ShapeIdx(from.0 + 1 + k), |x| *x = s);
        }
        if shapes.is_empty() {
            l.add(win, Shape::Vec(over)); // (nothing of its own drawn: what goes over what comes, after the rest)
        } else if !over.is_empty() {
            l.set(ShapeIdx(from.0 + 1), win, Shape::Vec(over));
        }
        l.set(from, win, Shape::Vec(std::mem::take(&mut put)));
        from.0 + 1
    });
    reg.last = shapes;
    if drawn {
        st.made.push(Made { layer, from: at, reg: i, seen: inn.0, tf, pop });
    }
}

/// After the frame's drawing: what comes's picture made this frame took its letters from the atlas as the graphics
/// card has it — if this frame's grew it or began it again, the card's own is made afresh and the picture's letters
/// aren't in it: undone, its parts faded each on its own for this one frame, over what goes (whose picture is right).
pub fn done(ctx: &egui::Context) {
    {
        let mut m = lock(&METER);
        m.drew = m.began.map_or(0., |b| b.elapsed().as_secs_f32() * 1000. - m.logged as f32 * 1000.); // (the frame's drawing, for the meter)
    }
    if let Some(g) = GPU.get() {
        g.trim();
    }
    let now = ctx.fonts(|f| (f.font_image_size(), f.font_atlas_fill_ratio()));
    let mut st = lock(&ST);
    let was = std::mem::replace(&mut st.atlas, now);
    st.gen = egui::epaint::text::generation();
    let made = std::mem::take(&mut st.made);
    if made.is_empty() || now.0 == was.0 && now.1 >= was.1 {
        return;
    }
    for m in made {
        let win = ctx.viewport_rect();
        let back: Vec<ClippedShape> = st.regs[m.reg].last.iter().filter(|s| !(m.pop && a_dim(s, win))).cloned().collect();
        ctx.graphics_mut(|g| {
            let l = g.entry(m.layer);
            l.mutate_shape(ShapeIdx(m.from), |s| s.shape = Shape::Noop);
            for (k, mut s) in back.into_iter().enumerate() {
                faded(&mut s, m.seen, m.tf);
                l.mutate_shape(ShapeIdx(m.from + k), |x| *x = s);
            }
        });
    }
}

fn blank(s: &[ClippedShape]) -> bool {
    s.iter().all(|c| matches!(c.shape, Shape::Noop))
}

// (what shapes cover, within their clips and the window, and the corners' radius of the biggest of them — a panel's
// ground, its own frosted pane (gfx.rs) too, never only what's on it: a drop shaped as what's on it was square at rest,
// the panel's round corners cut off till the change was over. A blurred shadow left out: it isn't the panel, and its
// almost clear edge, 40 px out, would be where the drop takes its colour)
fn cover(shapes: &[ClippedShape], win: Rect, ppp: f32) -> Option<(Rect, f32)> {
    let (mut r, mut big) = (Rect::NOTHING, (0f32, 0f32));
    for s in shapes {
        let (b, rad) = match &s.shape {
            Shape::Noop => continue,
            Shape::Rect(b) if b.blur_width > 0. => continue,
            Shape::Rect(b) => (b.visual_bounding_rect(), b.corner_radius.average()),
            Shape::Callback(c) => match panes(c) {
                Some((px, rad)) => (Rect::from_min_size(Pos2::new(px[0], px[1]) / ppp, vec2(px[2], px[3]) / ppp), rad / ppp),
                None => continue,
            },
            sh => (sh.visual_bounding_rect(), 0.),
        };
        let b = b.intersect(s.clip_rect);
        if b.is_positive() && b.area() > big.0 {
            big = (b.area(), rad);
        }
        r = r.union(b);
    }
    Some((r.intersect(win), big.1)).filter(|(r, _)| r.is_positive())
}

fn bounds(shapes: &[ClippedShape], win: Rect, ppp: f32) -> (Rect, f32) {
    cover(shapes, win, ppp).unwrap_or((win, 0.))
}

// (the middle of what shapes cover; and whether that's most of the window)
fn middle(shapes: &[ClippedShape], win: Rect, ppp: f32) -> (Pos2, bool) {
    cover(shapes, win, ppp).map_or((win.center(), false), |(r, _)| (r.center(), r.area() > 0.8 * win.area()))
}

// (a dim over the whole window, under what opens — faded where it is, never grown — and the rest)
fn split(s: Vec<ClippedShape>, win: Rect) -> (Vec<ClippedShape>, Vec<ClippedShape>) {
    s.into_iter().partition(|c| a_dim(c, win))
}

fn a_dim(c: &ClippedShape, win: Rect) -> bool {
    !matches!(c.shape, Shape::Callback(_) | Shape::Noop) && c.shape.visual_bounding_rect().intersect(c.clip_rect).intersect(win).area() > 0.8 * win.area()
}

// (a drop: its shape on the screen (a rounded rect; `own`: the panel's own corners there), where at rest its colour is taken from (one point of the picture),
// `a` of it seen, its body (that colour) `body` at most; what's in it is the picture itself, over it — seen `out` past
// the drop's edge: its shadow —, coming in row by row down it, each row faded in and risen `rise` px into place: `wave`,
// the seconds since its first row began and how much later its last does (none: all rows at once, `c` of the way);
// `lift`, how far it has opened (its shadow's depth); `gone`: what goes, each row fading as the same wave brings in
// what comes over it; `shade`, how bright it still is (1: as it is))
#[derive(Clone, Copy)]
struct Blob {
    r: Rect,
    rad: f32,
    own: f32,
    fill: Pos2,
    a: f32,
    c: f32,
    wave: Option<(f32, f32)>,
    rise: f32,
    lift: f32,
    body: f32,
    out: f32,
    gone: bool,
    shade: f32,
}

// (a page's picture as a drop: square, no body, all of it in, `a` of it seen)
fn sheet(r: Rect, a: f32) -> Blob {
    Blob { r, rad: 0., own: 0., fill: r.center(), a, c: 1., wave: None, rise: 0., lift: 0., body: 0., out: 0., gone: false, shade: 1. }
}

/// A row's own coming in: a critically damped spring's response, in seconds (what's in a panel, one row after another).
const ROW: f32 = 0.3;

/// How far past a panel's edge its shadow goes at most, in points: a box's 40 down and half its blur of 120 (pages.rs), a
/// frosted pane's room (post.wgsl), a sheet of glass's (glass.wgsl). A drop is seen that far out all the way: cut nearer —
/// 48, once — a panel had a dark box round it till it had opened (the user's word, 30 Dec).
const REACH: f32 = 120.;

impl Blob {
    // (how much of what's in it is in, `f` of the way down it: as its row's clock has it, `c` at most)
    fn c(&self, f: f32) -> f32 {
        self.wave.map_or(1., |(t, later)| motion::settle((t - later * f.clamp(0., 1.)) as f64, ROW)).min(self.c)
    }

    // (a drop with its rows by `wave`, `c` of each in at most; its body where the last isn't)
    fn filled(mut self, wave: (f32, f32), c: f32) -> Self {
        (self.wave, self.c) = (Some(wave), c);
        self.body = self.a * (1. - self.c(1.));
        self
    }
}

impl Out {
    // (how much of what's in it is still in as it closes; and of its last row)
    fn held(&self) -> (f32, f32) {
        let c = ((self.sp.x - 0.15) / 0.45).clamp(0., 1.);
        (c, motion::settle((self.rows - later(self.rect.0)) as f64, ROW).min(c))
    }
}

// (how much later a panel's last row comes in than its first)
fn later(r: Rect) -> f32 {
    (r.height() / 44. * 0.03).min(0.2)
}

// (what opens, `p` of the way open, at rest in `rect` with its corners' radius, `a` of it seen and `c` of what's in it:
// from a press, a drop a fifth of its size there, round, swelling to it as its corners relax — never squarer than its
// own —, what's in it rising in over it, its shadow with it; from nothing pressed, the same from 92 % about its middle,
// its own corners all the way; as it closes, rounder as what's in it goes)
fn grow(p: f32, from: Option<Pos2>, (rect, own): (Rect, f32), a: f32, c: f32) -> (f32, TSTransform, Option<Blob>) {
    let (at, k) = match from {
        Some(at) => (at, 1. - 0.8 * (1. - p)),
        None => (rect.center(), 1. - 0.08 * (1. - p)),
    };
    let tf = about(at, k); // (exactly 1 at rest)
    let r = tf.mul_rect(rect);
    let round = if from.is_some() { (1. - p).clamp(0., 1.).powf(1.5) * (1. - c) * r.width().min(r.height()) / 2. } else { 0. };
    let own = own * k;
    let rad = round.max(own);
    let fill = Pos2::new(rect.left() + 4., rect.center().y); // (its edge, half way down: the panel's own ground)
    (a * c, tf, Some(Blob { r, rad, own, fill, a, c, wave: None, rise: 10., lift: p.clamp(0., 1.), body: a * (1. - c), out: REACH, gone: false, shade: 1. }))
}

// (how much of a pose is seen: what's in it, or its drop)
fn shows(p: &(f32, TSTransform, Option<Blob>)) -> f32 {
    p.0.max(p.2.map_or(0., |b| b.body))
}

fn about(at: Pos2, k: f32) -> TSTransform {
    TSTransform::from_translation(at.to_vec2()) * TSTransform::from_scaling(k) * TSTransform::from_translation(-at.to_vec2())
}

// (a part faded and moved on its own — a pane of glass can't be faded by itself: there till half way)
pub(crate) fn faded(s: &mut ClippedShape, o: f32, tf: TSTransform) {
    match &mut s.shape {
        Shape::Callback(_) => {
            if o < 0.5 {
                s.shape = Shape::Noop;
            }
            return;
        }
        Shape::Text(t) => t.opacity_factor *= o,
        sh => egui::epaint::shape_transform::adjust_colors(sh, move |c| {
            if *c != Color32::PLACEHOLDER {
                *c = c.gamma_multiply(o);
            }
        }),
    }
    s.clip_rect = tf.mul_rect(s.clip_rect);
    s.transform_after_tessellation = tf * s.transform_after_tessellation;
}

// (a picture shown: the whole window's, faded, moved — or a drop: its body one colour of the picture, then the
// picture in its shape, each point of it from where it is at rest; the edge feathered a pixel)
fn shown(id: TextureId, o: f32, tf: TSTransform, win: Rect, blob: Option<Blob>, ppp: f32) -> Shape {
    let col = |o: f32| {
        let v = (o.clamp(0., 1.) * 255.).round() as u8;
        Color32::from_rgba_premultiplied(v, v, v, v)
    };
    let mut m = Mesh::with_texture(id);
    let Some(d) = blob else {
        m.add_rect_with_uv(tf.mul_rect(win), Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)), col(o));
        return Shape::mesh(m);
    };
    let on = |q: Pos2| Pos2::new((q.x - win.min.x) / win.width(), (q.y - win.min.y) / win.height());
    let inv = tf.inverse();
    // (where the picture itself is, the window's own edge moved with it: past it there's only its last row or column, again and
    // again — under a panel by the window's foot, a dark band as it came. What's seen past a drop's edge ends there, faded
    // out: the nearer to the window's own edge the less, and at rest not at all)
    let pic = tf.mul_rect(win);
    let gap = [pic.left() - win.left(), pic.top() - win.top(), win.right() - pic.right(), win.bottom() - pic.bottom()];
    let fade = |at: f32, long: f32| if long > 0. { (at / long).clamp(0., 1.) } else { 1. };
    // (a page's whole picture, come inside the window's edges — it rises in, or comes from a little smaller —: its straight edges
    // the same, over twice as far as they've come)
    let page = d.rad <= 0. && d.r == pic;
    let rise = if page && !d.gone { d.rise * (1. - d.c(0.)) } else { 0. };
    // (a drop rounder than its panel: the picture in the drop's own shape alone — the panel's corners, and the shade round
    // them, stood out past it like a box. `q`: how much is seen past it)
    let q = if d.out > 0. { (1. - (d.rad - d.own) / 12.).clamp(0., 1.) } else { 0. };
    // (its body — one colour of the picture —, then what's in it, the picture itself: row by row down its rounded shape,
    // each row as far in as the wave has brought it — what goes: as far gone —, under its place by what it still has to
    // rise (a rounded drop's, within its shape; a page's, moved down itself: nothing from past its picture's edge); the
    // round sides feathered; how much is seen is the drop's own, `o` its first row's)
    for (body, by, part) in [(true, 0., 1.), (false, d.out, q), (false, 0., 1. - q)] {
        if (if body { d.body } else { o }) * part <= 0. {
            continue;
        }
        let r = if by > 0. { d.r.expand(by).intersect(pic) } else { d.r };
        if !r.is_positive() {
            continue; // (the window made smaller under a panel that closes: its place lies past the window's new edge)
        }
        let near = [d.r.left() - r.left(), d.r.top() - r.top(), r.right() - d.r.right(), r.bottom() - d.r.bottom()];
        let [fl, ft, fr, fb]: [f32; 4] = std::array::from_fn(|i| match page {
            true => (2. * (gap[i] + if i == 1 { rise } else { 0. })).max(0.),
            false if near[i] < by - 0.1 => near[i].min(2. * gap[i]).min(4. * (by - near[i])).max(0.), // (from nothing on, as its end comes in sight)
            false => 0.,
        });
        let rad = (d.rad + near.into_iter().fold(by, f32::min).max(0.)).clamp(0., r.width().min(r.height()) / 2.);
        let fe = if rad > 0. { 0.5 / ppp } else { 0. };
        let mut ys = rows(r, rad);
        if ft + fb > 0. {
            ys.extend([r.top() + ft, r.bottom() - fb]);
            ys.sort_by(f32::total_cmp);
        }
        let base = m.vertices.len() as u32;
        for (n, y) in ys.into_iter().enumerate() {
            let dy = (r.top() + rad - y).max(y - (r.bottom() - rad)).max(0.);
            let inset = rad - (rad * rad - dy * dy).max(0.).sqrt();
            let c = d.c((y - d.r.top()) / d.r.height());
            let (a, lift) = match (body, d.gone) {
                (true, _) => (d.a * (1. - c), 0.),
                (false, true) => (d.a * (1. - c * c), 0.),
                (false, false) => (d.a * c, d.rise * (1. - c)),
            };
            // (both the parts of it, one over the other in the drop: as much of it there as with one)
            let a = if body || by > 0. { a * part } else { a * part / (1. - a * q).max(1e-3) };
            let v = (a.clamp(0., 1.) * fade(y - r.top(), ft) * fade(r.bottom() - y, fb) * 255.).round();
            let cc = Color32::from_rgba_premultiplied((v * d.shade) as u8, (v * d.shade) as u8, (v * d.shade) as u8, v as u8);
            let (down, under) = if rad > 0. { (0., lift) } else { (lift, 0.) };
            let (x0, x1) = ((r.left() + inset + fe.max(fl)).min(r.center().x), (r.right() - inset - fe.max(fr)).max(r.center().x));
            for (x, cc) in [(r.left() + inset - fe, Color32::TRANSPARENT), (x0, cc), (x1, cc), (r.right() - inset + fe, Color32::TRANSPARENT)] {
                let p = Pos2::new(x, y);
                let uv = if body { on(d.fill) } else { on(inv.mul_pos(p) - vec2(0., under)) };
                m.vertices.push(Vertex { pos: p + vec2(0., down), uv, color: cc });
            }
            if n > 0 {
                let (a, b) = (base + 4 * (n as u32 - 1), base + 4 * n as u32);
                for q in 0..3 {
                    m.indices.extend([a + q, a + q + 1, b + q + 1, a + q, b + q + 1, b + q]);
                }
            }
        }
    }
    Shape::mesh(m)
}

// (the heights a rounded rect's rows are at, top to bottom: close together round its corners, 8 px apart between)
fn rows(r: Rect, rad: f32) -> Vec<f32> {
    const N: usize = 12; // (rows a corner)
    let q = |i: usize| rad * (1. - (std::f32::consts::FRAC_PI_2 * i as f32 / N as f32).sin());
    let (y0, y1) = (r.top() + rad, r.bottom() - rad);
    let k = ((y1 - y0) / 8.).ceil().max(1.) as usize;
    let mut ys: Vec<f32> = (0..=N).map(|i| r.top() + q(N - i)).collect();
    ys.extend((1..k).map(|i| y0 + (y1 - y0) * i as f32 / k as f32));
    ys.extend((0..=N).map(|i| r.bottom() - q(i)));
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    ys
}

// ---------- covers: one that comes in fades in where it is ----------

/// A cover's picture, just made.
pub fn born(id: TextureId) {
    let mut st = lock(&ST);
    let now = st.now;
    st.born.retain(|(_, t)| now - t < 1.);
    st.born.push((id, now));
}

/// How much of a cover is seen: one that came in the last quarter second fades in, eased.
pub fn seen(id: TextureId) -> f32 {
    let st = lock(&ST);
    st.born.iter().rev().find(|(i, _)| *i == id).filter(|_| crate::cursor::motion()).map_or(1., |(_, t)| eo((st.now - t) / 0.25))
}

// ---------- the pictures: drawn on the graphics card before the frame's own drawing ----------

struct Gpu {
    rs: egui_wgpu::RenderState,
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    locals: wgpu::BindGroup,
    pool: Mutex<Vec<Arc<Target>>>,
}
static GPU: crate::crash::Of<Gpu> = crate::crash::Of::new();

struct Target {
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    id: TextureId,
    size: [u32; 2],
    used: Mutex<std::time::Instant>, // (when it was last held: trim)
}

/// The graphics card's door (App::new): the pictures' program made on a thread of its own — till it's made, a change
/// fades each part on its own.
pub fn gpu(rs: &egui_wgpu::RenderState) {
    SOFT.store(rs.adapter.get_info().device_type == wgpu::DeviceType::Cpu, std::sync::atomic::Ordering::Relaxed);
    let rs = rs.clone();
    GPU.make(move || Gpu::new(rs));
}

/// The graphics card gone (main.rs, forget): what was made on it, the pictures of this frame's changes with it.
#[cfg(target_os = "android")]
pub fn gone() {
    GPU.clear();
    let mut st = lock(&ST);
    crate::crash::aside((std::mem::take(&mut st.regs), std::mem::take(&mut st.made)));
}

impl Gpu {
    fn new(rs: egui_wgpu::RenderState) -> Self {
        let d = &rs.device;
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("smooth"), source: wgpu::ShaderSource::Wgsl(include_str!("wgsl/smooth.wgsl").into()) });
        let frag = wgpu::ShaderStages::FRAGMENT;
        let l0 = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("smooth"),
            entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(16) }, count: None }],
        });
        // (egui's own pictures' layout, entry for entry: the graphics card's layouts alike are one, so egui's bind groups
        // — its letters, the covers — are used here as they are)
        let l1 = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("smooth"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: frag, ty: wgpu::BindingType::Texture { multisampled: false, sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2 }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: frag, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(16) }, count: None },
            ],
        });
        let l2 = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("smooth"), entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: frag, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None }] });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("smooth"), bind_group_layouts: &[Some(&l0), Some(&l1), Some(&l2)], immediate_size: 0 });
        let blend = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::OneMinusDstAlpha, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        };
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("smooth"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 20, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32] })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState { format: rs.target_format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        let buf = d.create_buffer(&wgpu::BufferDescriptor { label: Some("smooth"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let locals = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("smooth"), layout: &l0, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }] });
        Self { rs, pipe, buf, locals, pool: Mutex::new(Vec::new()) }
    }

    // (the pictures nobody has held for 10 s let go: each is the window's size — 8 MB at 1080p, 33 at 4K — and made again
    // at the next change, as at the first one)
    fn trim(&self) {
        let now = std::time::Instant::now();
        lock(&self.pool).retain(|t| {
            let mut used = lock(&t.used);
            if Arc::strong_count(t) > 1 {
                *used = now;
            }
            let keep = now.duration_since(*used).as_secs() < 10;
            if !keep {
                self.rs.renderer.write().free_texture(&t.id);
            }
            keep
        });
    }

    // (a picture of the window's size not in use, or a new one — eight at most; those of another size let go)
    fn take(&self, size: [u32; 2]) -> Option<Arc<Target>> {
        let mut pool = lock(&self.pool);
        pool.retain(|t| {
            let keep = t.size == size || Arc::strong_count(t) > 1;
            if !keep {
                self.rs.renderer.write().free_texture(&t.id);
            }
            keep
        });
        if let Some(t) = pool.iter().find(|t| Arc::strong_count(t) == 1) {
            return Some(t.clone());
        }
        if pool.len() >= 8 || size[0] == 0 || size[1] == 0 {
            return None;
        }
        let tex = self.rs.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("smooth"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.rs.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let id = self.rs.renderer.write().register_native_texture(&self.rs.device, &view, wgpu::FilterMode::Linear);
        let t = Arc::new(Target { _tex: tex, view, id, size, used: Mutex::new(std::time::Instant::now()) });
        pool.push(t.clone());
        Some(t)
    }
}

// (shapes drawn into a picture of their own: the callback that draws it, and the picture — none when they can't be:
// the program not made yet, or a part in them only egui can draw)
// (`atlas`: the letters' atlas's size its letters were drawn for, when that isn't this moment's — what goes's, last
// frame's: the graphics card's own till this frame ends)
fn picture(ctx: &egui::Context, shapes: Vec<ClippedShape>, size: [u32; 2], atlas: Option<[usize; 2]>) -> Option<(Shape, Arc<Target>)> {
    fn ours(s: &Shape) -> bool {
        match s {
            Shape::Vec(v) => v.iter().all(ours),
            Shape::Callback(c) => known(c).is_some(),
            _ => true,
        }
    }
    if !shapes.iter().all(|s| ours(&s.shape)) {
        return None;
    }
    let target = GPU.get()?.take(size)?;
    let ppp = ctx.pixels_per_point();
    let held = shapes.iter().any(|s| held(&s.shape));
    let prims = match atlas.filter(|a| a[0] > 0 && *a != ctx.fonts(|f| f.font_image_size())) {
        Some(a) => egui::epaint::Tessellator::new(ppp, ctx.options(|o| o.tessellation_options), a, Vec::new()).tessellate_shapes(shapes),
        None => ctx.tessellate(shapes, ppp),
    };
    let r = Redraw::of(prims, ppp, false, known)?;
    let win = Rect::from_min_size(Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32) / ppp);
    Some((Shape::Callback(register(win, None, None, if held { HOLDS } else { 0 }, Shot { r, target: target.clone() })), target))
}

/// Shapes drawn again, as egui draws them, into a picture of the window's size: what's in them that draws itself painted
/// there too (made ready already). A layer's picture here (Shot); what's under the panels, for their frost (gfx.rs).
pub struct Redraw {
    prims: Vec<ClippedPrimitive>,
    groups: Vec<Option<(wgpu::BindGroup, wgpu::BindGroup)>>, // (egui's own: the picture's and its sampler's)
    inner: Vec<Option<Arc<dyn egui_wgpu::CallbackTrait>>>,
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    locals: wgpu::BindGroup,
    ppp: f32,
}

/// What's under the panels, for their frost (gfx.rs): `shapes` as egui will draw them this frame — the music video and
/// Extreme lyrics painted again too. `fresh`: the letters' atlas made anew this frame — the graphics card doesn't have it
/// yet, so the letters are left out this once.
pub fn redraw(ctx: &egui::Context, shapes: Vec<ClippedShape>, ppp: f32, fresh: bool) -> Option<Redraw> {
    Redraw::of(ctx.tessellate(shapes, ppp), ppp, fresh, paints)
}

impl Redraw {
    fn of(prims: Vec<ClippedPrimitive>, ppp: f32, fresh: bool, inner: fn(&PaintCallback) -> Option<Arc<dyn egui_wgpu::CallbackTrait>>) -> Option<Self> {
        let g = GPU.get()?;
        let groups = {
            let r = g.rs.renderer.read();
            prims.iter().map(|p| if let Primitive::Mesh(m) = &p.primitive { r.texture(&m.texture_id).filter(|_| !fresh || m.texture_id != TextureId::default()).map(|t| (t.bind_group.clone(), t.sampler_group.clone())) } else { None }).collect()
        };
        let inner = prims.iter().map(|p| if let Primitive::Callback(c) = &p.primitive { inner(c) } else { None }).collect();
        Some(Self { prims, groups, inner, pipe: g.pipe.clone(), buf: g.buf.clone(), locals: g.locals.clone(), ppp })
    }

    /// Drawn into `view` (`size` px, the window's): over `clear`, or over what's there (None).
    pub fn draw(&self, view: &wgpu::TextureView, [w, h]: [u32; 2], clear: Option<wgpu::Color>, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, res: &egui_wgpu::CallbackResources) {
        let (mut vs, mut is, mut at) = (Vec::new(), Vec::new(), Vec::new());
        for p in &self.prims {
            if let Primitive::Mesh(m) = &p.primitive {
                at.push((is.len() as u32, (is.len() + m.indices.len()) as u32, vs.len() as i32));
                vs.extend_from_slice(&m.vertices);
                is.extend_from_slice(&m.indices);
            } else {
                at.push((0, 0, 0));
            }
        }
        let bufs = (!is.is_empty()).then(|| {
            let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("smooth"), contents: bytemuck::cast_slice(&vs), usage: wgpu::BufferUsages::VERTEX });
            (vb, device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("smooth"), contents: bytemuck::cast_slice(&is), usage: wgpu::BufferUsages::INDEX }))
        });
        queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(&[(w as f32 / self.ppp).to_bits(), (h as f32 / self.ppp).to_bits(), 1, 0]));
        let mut rp = enc
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("smooth"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        let mut fresh = true;
        for (k, p) in self.prims.iter().enumerate() {
            if fresh {
                rp.set_viewport(0., 0., w as f32, h as f32, 0., 1.);
                rp.set_pipeline(&self.pipe);
                rp.set_bind_group(0, &self.locals, &[]);
                fresh = false;
            }
            // (its clip, in pixels — as egui rounds it)
            let c = p.clip_rect;
            let x0 = ((c.min.x * self.ppp).round().max(0.) as u32).min(w);
            let y0 = ((c.min.y * self.ppp).round().max(0.) as u32).min(h);
            let x1 = ((c.max.x * self.ppp).round().max(0.) as u32).clamp(x0, w);
            let y1 = ((c.max.y * self.ppp).round().max(0.) as u32).clamp(y0, h);
            if x1 == x0 || y1 == y0 {
                continue;
            }
            rp.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            match (&p.primitive, &self.groups[k], &self.inner[k]) {
                (Primitive::Mesh(_), Some((g, smp)), _) => {
                    let ((i0, i1, base), Some((vb, ib))) = (at[k], &bufs) else { continue };
                    rp.set_bind_group(1, g, &[]);
                    rp.set_bind_group(2, smp, &[]);
                    rp.set_vertex_buffer(0, vb.slice(..));
                    rp.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(i0..i1, base, 0..1);
                }
                (Primitive::Callback(cb), _, Some(inner)) => {
                    let info = egui::PaintCallbackInfo { viewport: cb.rect, clip_rect: c, pixels_per_point: self.ppp, screen_size_px: [w, h] };
                    let v = info.viewport_in_pixels();
                    if v.width_px > 0 && v.height_px > 0 {
                        rp.set_viewport(v.left_px as f32, v.top_px as f32, v.width_px as f32, v.height_px as f32, 0., 1.);
                        inner.paint(info, &mut rp, res);
                        fresh = true;
                    }
                }
                _ => {} // (a picture not on the graphics card yet — a cover just come: it's there the next frame)
            }
        }
    }
}

struct Shot {
    r: Redraw,
    target: Arc<Target>,
}

impl egui_wgpu::CallbackTrait for Shot {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, sd: &egui_wgpu::ScreenDescriptor, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        // what's in it that draws itself (a pane of glass, a picture in the picture): made ready first, as egui does
        let mut cmds = Vec::new();
        for c in self.r.inner.iter().flatten() {
            cmds.extend(c.prepare(device, queue, sd, enc, res));
        }
        for c in self.r.inner.iter().flatten() {
            cmds.extend(c.finish_prepare(device, queue, enc, res));
        }
        if sd.size_in_pixels == self.target.size {
            self.r.draw(&self.target.view, self.target.size, Some(wgpu::Color::TRANSPARENT), device, queue, enc, res);
        } // (else the window's size changed under it: it's made afresh the next frame)
        cmds
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, _rp: &mut wgpu::RenderPass<'static>, _res: &egui_wgpu::CallbackResources) {}
}

// ---------- callbacks the pictures can draw themselves ----------

// (each: its panes, if it has any — what they cover, in pixels, and their corners' radius)
type Panes = Option<([f32; 4], f32)>;
// (… its look: what it draws as a number, the same while it draws the same — none: it may draw something new each frame;
// and what else it is: NO_PIC, HOLDS)
static KNOWN: Mutex<Vec<(usize, Weak<dyn egui_wgpu::CallbackTrait>, Panes, Option<u64>, u8)>> = Mutex::new(Vec::new());
const NO_PIC: u8 = 1; // (no picture here holds it — the music video's, Extreme lyrics': painted again only under the panels' frost, gfx.rs)
const HOLDS: u8 = 2; // (a picture with a frosted pane in it)

fn at(c: &PaintCallback) -> usize {
    Arc::as_ptr(&c.callback) as *const () as usize
}

fn known(c: &PaintCallback) -> Option<Arc<dyn egui_wgpu::CallbackTrait>> {
    let p = at(c);
    lock(&KNOWN).iter().rev().find(|k| k.0 == p).filter(|k| k.4 & NO_PIC == 0).and_then(|k| k.1.upgrade())
}

// (… or painted again under the panels' frost: redraw)
fn paints(c: &PaintCallback) -> Option<Arc<dyn egui_wgpu::CallbackTrait>> {
    let p = at(c);
    lock(&KNOWN).iter().rev().find(|k| k.0 == p).and_then(|k| k.1.upgrade())
}

/// Whether a shape draws a frosted pane (gfx.rs's): a panel's own, or a picture with one in it.
pub fn held(s: &Shape) -> bool {
    match s {
        Shape::Vec(v) => v.iter().any(held),
        Shape::Callback(c) => {
            let p = at(c);
            lock(&KNOWN).iter().rev().find(|k| k.0 == p).is_some_and(|k| k.2.is_some() || k.4 & HOLDS != 0)
        }
        _ => false,
    }
}

fn panes(c: &PaintCallback) -> Panes {
    let p = at(c);
    lock(&KNOWN).iter().rev().find(|k| k.0 == p).and_then(|k| k.2)
}

/// A paint callback's look, when it was given one (callback_panes; same).
pub fn look(c: &PaintCallback) -> Option<u64> {
    let p = at(c);
    lock(&KNOWN).iter().rev().find(|k| k.0 == p).and_then(|k| k.3)
}

/// A paint callback (a picture's own): drawn by egui as any is, and known here — so a picture with it in can draw it too.
pub fn callback(rect: Rect, cb: impl egui_wgpu::CallbackTrait + 'static) -> PaintCallback {
    callback_panes(rect, None, None, cb)
}

/// … one that draws panes (gfx.rs's: a panel's frosted ground): what they cover (x, y, w, h in pixels) and their
/// corners' radius (pixels) — what grows in is shaped as its ground from its first frame (cover); and its look, when
/// what it draws can be told by a number (same).
pub fn callback_panes(rect: Rect, panes: Panes, look: Option<u64>, cb: impl egui_wgpu::CallbackTrait + 'static) -> PaintCallback {
    register(rect, panes, look, 0, cb)
}

/// … one no picture here holds (the music video's, Extreme lyrics'), painted again under the panels' frost (gfx.rs).
pub fn callback_no_pic(rect: Rect, cb: impl egui_wgpu::CallbackTrait + 'static) -> PaintCallback {
    register(rect, None, None, NO_PIC, cb)
}

fn register(rect: Rect, panes: Panes, look: Option<u64>, what: u8, cb: impl egui_wgpu::CallbackTrait + 'static) -> PaintCallback {
    let a: Arc<dyn egui_wgpu::CallbackTrait> = Arc::new(cb);
    let pc = egui_wgpu::Callback::new_paint_callback(rect, Fwd(a.clone()));
    let mut k = lock(&KNOWN);
    if k.len() >= 256 {
        k.retain(|k| k.1.strong_count() > 0);
    }
    k.push((at(&pc), Arc::downgrade(&a), panes, look, what));
    pc
}

struct Fwd(Arc<dyn egui_wgpu::CallbackTrait>);

impl egui_wgpu::CallbackTrait for Fwd {
    fn prepare(&self, d: &wgpu::Device, q: &wgpu::Queue, sd: &egui_wgpu::ScreenDescriptor, e: &mut wgpu::CommandEncoder, r: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        self.0.prepare(d, q, sd, e, r)
    }
    fn finish_prepare(&self, d: &wgpu::Device, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, r: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        self.0.finish_prepare(d, q, e, r)
    }
    fn paint(&self, info: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, r: &egui_wgpu::CallbackResources) {
        self.0.paint(info, rp, r)
    }
}

// ---------- the meter (--log): each test press's frames, how long each took to make ----------

/// Frames a second off screen: 60, as a screen gives — or NETHERFLOW_HZ's (the tests' 144: as on a 144 Hz screen).
pub fn hz() -> f64 {
    static HZ: OnceLock<f64> = OnceLock::new();
    *HZ.get_or_init(|| std::env::var("NETHERFLOW_HZ").ok().and_then(|v| v.parse().ok()).filter(|v: &f64| *v >= 1.).unwrap_or(60.))
}

struct Meter {
    slept: f64,
    logged: f64, // (the frame's writing to the tests' log, so far)
    last: f64,
    press: Option<(String, f64)>,
    work: Vec<f32>,
    gaps: Vec<f32>,
    ui: Vec<f32>,
    began: Option<std::time::Instant>,
    drew: f32,
    made: Option<f32>, // (Windows' own frame: how long the frame before took to make, its wait not in it — frame.rs)
    drawn: u64,        // (… and the frames it had drawn at the press: of those after it, how many were drawn — frame.rs)
}
static METER: Mutex<Meter> = Mutex::new(Meter { slept: 0., logged: 0., last: 0., press: None, work: Vec::new(), gaps: Vec::new(), ui: Vec::new(), began: None, drew: 0., made: None, drawn: 0 });
const WINDOW: f64 = 0.8; // (a press's frames: the .8 s after it — what it opened or closed comes and goes in that)

/// Windows' own frame (frame.rs), each frame once it's shown: how long it took to make, from its wait's end — what
/// eframe's frame gives as its time (its info's cpu_usage, none in frame.rs's).
pub fn made(secs: f32) {
    lock(&METER).made = Some(secs);
}

/// Time spent writing to the tests' log (--log): no part of a frame's time — the app without it never writes there.
pub fn logged(secs: f64) {
    lock(&METER).logged += secs;
}

/// The time written to the tests' log so far this frame (logged_since's mark).
pub fn logged_now() -> f64 {
    lock(&METER).logged
}

/// A press's state lines for the tests (main.rs), `secs` since `mark` — their writing in it: none of it a frame's time.
pub fn logged_since(mark: f64, secs: f64) {
    let mut m = lock(&METER);
    m.logged = m.logged.max(mark + secs);
}

/// A test's press (not a look): its frames counted from this one. What the press before it had, if it's still open.
pub fn press(name: &str, t: f64) -> Option<String> {
    if name == "look" || name == "key:F24" {
        return None; // (a look, and the tests' spacer — a key nothing takes: no frames of their own)
    }
    let mut m = lock(&METER);
    let said = m.say();
    m.press = Some((name.to_string(), t));
    m.drawn = DRAWN.load(std::sync::atomic::Ordering::Relaxed);
    said
}

static SOFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The most a frame moves what moves by its own clock on: a thirtieth of a second — a slow frame never eats the motion or
/// makes it jump —; on software graphics, whose frames come a few a second, a quarter (each move as long as ever, in
/// fewer frames — at a thirtieth a frame it took three to eight times as long, slow frames all the while)
pub fn most() -> f64 {
    f64::from_bits(CAP.load(std::sync::atomic::Ordering::Relaxed)).max(1. / 30.)
}

// (what `most` is now, as f64 bits: set each frame — cap_of)
static CAP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A frame's longest step from the last frames' gaps: a thirtieth of a second while frames come quick — one slow frame
/// never eats the motion or makes it jump —, but twice the middle one of the last five gaps when they all come slowly (a
/// weak graphics chip, a few frames a second), up to half a second: a change then takes the time it is meant to, in fewer
/// frames, not three to eight times as long (the frame rate is not the duration). Software graphics: a quarter.
fn cap_of(gaps: &[f64; 5], software: bool) -> f64 {
    let mut g = *gaps;
    g.sort_by(|a, b| a.total_cmp(b));
    let cap = (2. * g[2]).clamp(1. / 30., 0.5);
    if software { cap.max(0.25) } else { cap }
}

/// Whether a page is drawn plainer on software graphics (the device the processor's): never now — every PC gets the full
/// picture, the record's grooves, glow copies and wide soft shadows too (the user's word, 21 Dec: "Yes, full quality");
/// only the frames' clock (cap_of) still knows software graphics, so a change keeps its length there.
/// ponytail: the plain branches at its callers are dead now; take them out as those files are next touched.
pub fn software() -> bool {
    false
}

/// Each frame as it begins, after its wait: the changes' clock moved on (by the time since the last frame, a thirtieth
/// of a second at most — most); `cpu`, eframe's time for the frame before (its making and its wait — the wait, and its writing
/// to the tests' log, taken off here), `slept`, this one's wait. Once a press's .8 s are over, what its frames took.
pub fn frame(now: f64, cpu: Option<f32>, slept: f64) -> Option<String> {
    {
        let mut st = lock(&ST);
        st.frame += 1;
        let gap = now - st.now;
        if st.frame > 1 && gap > 0. && gap < 1. {
            // (a gap that is a rest — nothing drawn for a while — isn't a frame's: left out)
            let i = (st.frame % 5) as usize;
            st.gaps[i] = gap;
        }
        CAP.store(cap_of(&st.gaps, SOFT.load(std::sync::atomic::Ordering::Relaxed)).to_bits(), std::sync::atomic::Ordering::Relaxed);
        st.step = if st.frame > 1 { gap.clamp(0., most()) } else { 0. };
        st.rest.1 = st.rest.0.take().map(|s| (s, st.now));
        st.now = now;
    }
    let mut m = lock(&METER);
    let cpu = cpu.or(m.made.take());
    let (last, was) = (std::mem::replace(&mut m.last, now), std::mem::replace(&mut m.slept, slept));
    let (drew, logged) = (std::mem::take(&mut m.drew), std::mem::take(&mut m.logged));
    m.began = Some(std::time::Instant::now());
    let at = m.press.as_ref()?.1;
    if last >= at + WINDOW {
        return m.say();
    }
    if let (true, Some(c)) = (last >= at, cpu) {
        m.work.push(((c as f64 - was - logged).max(0.) * 1000.) as f32);
        m.gaps.push(((now - last) * 1000.) as f32);
        m.ui.push(drew);
    }
    None
}

impl Meter {
    fn say(&mut self) -> Option<String> {
        let (name, _) = self.press.take()?;
        let (w, g) = (std::mem::take(&mut self.work), std::mem::take(&mut self.gaps));
        if w.is_empty() {
            return None;
        }
        let budget = 1000. / hz() as f32;
        let worst = w.iter().copied().fold(0., f32::max);
        let mean = w.iter().sum::<f32>() / w.len() as f32;
        let gap = g.iter().copied().fold(0., f32::max);
        let over = w.iter().filter(|x| **x > budget).count();
        let ui = std::mem::take(&mut self.ui);
        let each = w.iter().zip(&ui).map(|(x, u)| format!("{x:.1}/{u:.1}")).collect::<Vec<_>>().join(" ");
        let drawn = Some(DRAWN.load(std::sync::atomic::Ordering::Relaxed)).filter(|d| *d > 0).map_or(String::new(), |d| format!(" | drawn {}", d - self.drawn));
        Some(format!("frames after {name}: {} | work worst {worst:.2} ms mean {mean:.2} | gap worst {gap:.1} ms | over {over} of {budget:.2} ms at {} Hz | each (work/its drawing) {each}{drawn}", w.len(), hz()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a page's change (the stage's views' too): what comes begins unseen, its top rows first; by 650 ms every row
    // exactly in — what goes, row by row, gone as the same rows come
    #[test]
    fn a_page_comes_in_row_by_row_and_ends_whole() {
        let win = Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.));
        let d = Blob { wave: Some((0., 0.2)), rise: 28., ..sheet(win, 1.) };
        assert_eq!((d.c(0.), d.c(1.)), (0., 0.));
        let d = Blob { wave: Some((0.15, 0.2)), ..d };
        assert!(d.c(0.) > 0.5 && d.c(1.) == 0., "{} {}", d.c(0.), d.c(1.));
        let d = Blob { wave: Some((0.65, 0.2)), ..d };
        assert_eq!((d.c(0.), d.c(1.)), (1., 1.));
    }

    // a drop: round at its press, only its body seen at first, never squarer than the panel's own corners on the way; at
    // rest exactly as drawn (no move, its own corners, no body, its shadow seen)
    #[test]
    fn a_drop_starts_round_and_rests_as_drawn() {
        let (rect, at) = (Rect::from_min_size(Pos2::new(800., 60.), vec2(400., 700.)), Some(Pos2::new(964., 40.)));
        let (c0, tf0, b0) = grow(0., at, (rect, 18.), 1., 0.);
        let b0 = b0.unwrap();
        assert!(c0 == 0. && b0.body == 1. && (b0.rad - b0.r.width().min(b0.r.height()) / 2.).abs() < 1e-3);
        assert!(b0.r.width() < 0.25 * rect.width() && shows(&(c0, tf0, Some(b0))) == 1.);
        for k in 0..=40 {
            let p = k as f32 / 40. * 1.03;
            let b = grow(p, at, (rect, 18.), 1., 0.5).2.unwrap();
            assert!(b.rad >= 18. * (1. - 0.8 * (1. - p)) - 1e-3, "{p}: {}", b.rad);
            assert_eq!(b.out, REACH, "{p}: its shadow, whole");
        }
        // (the room each kind of pane has for its shadow, 70 px out at most: never more than is seen)
        for w in [include_str!("wgsl/glass.wgsl"), include_str!("wgsl/post.wgsl")] {
            let room: f32 = w.split("let m = select(").nth(1).unwrap().split(',').next().unwrap().parse().unwrap();
            assert!((70. ..=REACH).contains(&room), "{room}");
        }
        let (c1, tf1, b1) = grow(1., at, (rect, 18.), 1., 1.);
        let b1 = b1.unwrap();
        assert_eq!((c1, tf1, b1.body, b1.rad, b1.r), (1., TSTransform::IDENTITY, 0., 18., rect));
        assert_eq!(grow(1., None, (rect, 18.), 1., 1.).1, TSTransform::IDENTITY);
        // what's in it: row by row, the top first, every row exactly in at the end
        let mut d = grow(1., None, (rect, 18.), 1., 0.).2.unwrap().filled((0.25, 0.2), 1.);
        assert!(d.c(0.) > d.c(0.5) && d.c(0.5) > d.c(1.) && d.c(1.) > 0., "{} {} {}", d.c(0.), d.c(0.5), d.c(1.));
        d.wave = Some((1.2, 0.3));
        assert_eq!((d.c(0.), d.c(1.)), (1., 1.));
        // its rows: top to bottom, round its corners close together, never more than 8 px apart
        let ys = rows(rect, 18.);
        assert!(ys.windows(2).all(|w| w[1] > w[0] && w[1] - w[0] <= 8.01) && (ys[0] - rect.top()).abs() < 1e-3 && (ys[ys.len() - 1] - rect.bottom()).abs() < 1e-3, "{ys:?}");
    }

    #[test]
    fn a_drop_ends_where_its_picture_does() {
        // (a panel 16 px from the window's foot and side, opened by a press far from it)
        let win = Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.));
        let panel = (Rect::from_min_max(Pos2::new(600., 60.), Pos2::new(984., 684.)), 18.);
        for k in 0..=50 {
            let p = k as f32 / 50.;
            let (o, tf, d) = grow(p, Some(Pos2::new(300., 30.)), panel, 1., 1.);
            let Shape::Mesh(m) = shown(TextureId::default(), o, tf, win, d, 1.) else { unreachable!() };
            // nothing seen from past the picture; at its foot nothing seen, till it's at rest: then all of it is
            assert!(m.vertices.iter().all(|v| v.color.a() == 0 || [v.uv.x, v.uv.y].iter().all(|t| (-1e-4..=1.0001).contains(t))), "{p}");
            let foot = m.vertices.iter().filter(|v| v.uv.y > 0.99999).map(|v| v.color.a()).max();
            assert_eq!(foot, Some(if k < 50 { 0 } else { 255 }), "{p}");
            // … and the panel itself is whole all the way, round as it is
            let d = d.unwrap();
            let own = d.r.shrink(d.rad);
            assert!(m.vertices.iter().filter(|v| v.pos.distance(own.clamp(v.pos)) < d.rad - 1.).all(|v| v.color.a() == 255), "{p}");
        }
    }

    // a window made smaller under a panel that still closes (Restore pressed with a panel open: that press closes it too): the
    // panel's place lies past the window's new edge, and nothing of it is left to draw there — it stopped the app
    #[test]
    fn a_window_made_smaller_under_a_closing_panel() {
        let panel = (Rect::from_min_max(Pos2::new(1444., 76.), Pos2::new(1864., 972.)), 18.);
        for win in [[1280., 800.], [960., 600.], [1700., 70.], [1., 1.]].map(|s| Rect::from_min_size(Pos2::ZERO, s.into())) {
            for from in [None, Some(Pos2::new(1800., 982.)), Some(Pos2::new(1760., 40.))] {
                for k in 0..=60 {
                    let p = 1. - k as f32 / 60.;
                    let (o, tf, d) = grow(p, from, panel, 1., ((p - 0.15) / 0.45_f32).clamp(0., 1.));
                    let Shape::Mesh(m) = shown(TextureId::default(), o, tf, win, d, 1.) else { unreachable!() };
                    assert!(m.vertices.iter().all(|v| v.pos.x.is_finite() && v.pos.y.is_finite()), "{p}");
                }
            }
        }
    }

    // a panel closing into the press: once its drop is rounder than its own corners, nothing of its picture is seen past the drop
    // (its square corners stood round it like a box: the user's word, 30 Dec) — and at first it's as it was at rest
    #[test]
    fn a_closing_panels_corners_stay_in_its_drop() {
        let win = Rect::from_min_size(Pos2::ZERO, vec2(1568., 1032.));
        let panel = (Rect::from_min_max(Pos2::new(1132., 64.), Pos2::new(1512., 700.)), 18.);
        for k in 0..=60 {
            let p = 1. - k as f32 / 60.;
            let c = ((p - 0.15) / 0.45_f32).clamp(0., 1.);
            let (o, tf, d) = grow(p, Some(Pos2::new(1243., 964.)), panel, 1., c);
            let Shape::Mesh(m) = shown(TextureId::default(), o, tf, win, d, 1.) else { unreachable!() };
            let d = d.unwrap();
            assert!(c < 1. || d.rad == d.own, "{p}: its own corners while it's whole");
            let own = d.r.shrink(d.rad);
            let past = m.vertices.iter().filter(|v| v.pos.distance(own.clamp(v.pos)) > d.rad + 1.).map(|v| v.color.a()).max().unwrap_or(0);
            let room = d.rad - d.own; // (how much rounder it is: its panel's corners reach .41 of that past it)
            assert!(if room >= 12. { past == 0 } else { c < 0.5 || past > 0 || room > 0. }, "{p}: {past} seen past a drop {room} rounder");
        }
    }

    // a page rising in, or coming back from a little smaller: no straight edge of its picture in the window; at rest whole
    #[test]
    fn a_pages_edges_fade_where_they_come_in() {
        let win = Rect::from_min_size(Pos2::ZERO, vec2(1568., 1032.));
        for (s, t) in [(1.01, 0.05), (0.98, 0.1), (0.97, 0.), (1., 0.2)] {
            let tf = about(win.center(), s);
            let d = Blob { wave: Some((t, 0.08)), rise: 28., ..sheet(tf.mul_rect(win), 1.) };
            let Shape::Mesh(m) = shown(TextureId::default(), 1., tf, win, Some(d), 1.) else { unreachable!() };
            // (each point where its picture ends, inside the window: not seen)
            let ends = |v: &Vertex| (v.uv.x < 1e-4 && v.pos.x > 0.6) || (v.uv.y < 1e-4 && v.pos.y > 0.6) || (v.uv.x > 0.9999 && v.pos.x < win.right() - 0.6) || (v.uv.y > 0.9999 && v.pos.y < win.bottom() - 0.6);
            assert!(m.vertices.iter().filter(|v| ends(v)).all(|v| v.color.a() == 0), "{s} {t}");
        }
        let Shape::Mesh(m) = shown(TextureId::default(), 1., TSTransform::IDENTITY, win, Some(Blob { wave: Some((2., 0.08)), rise: 28., ..sheet(win, 1.) }), 1.) else { unreachable!() };
        assert!(m.vertices.iter().filter(|v| win.shrink(-0.1).contains(v.pos)).all(|v| v.color.a() == 255 || v.pos.x <= 0. || v.pos.x >= win.right()));
    }

    // a panel's bounds (its drop, and where the drop takes its colour): the panel itself, not its blurred shadow under it
    // — and one whose ground is its own frosted pane (a paint callback, gfx.rs's): the pane, its corners, not only
    // what's on it (the drop was square at rest, the panel's round corners cut off till it was in)
    #[test]
    fn a_panels_bounds_leave_its_shadow_out() {
        let (win, panel) = (Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.)), Rect::from_min_size(Pos2::new(800., 200.), vec2(300., 400.)));
        let shadow = egui::epaint::RectShape::filled(panel.translate(vec2(0., 30.)), 16., Color32::from_black_alpha(90)).with_blur_width(80.);
        let clipped = |shape| ClippedShape { clip_rect: win, shape, transform_after_tessellation: TSTransform::IDENTITY };
        let shapes = [Shape::Rect(shadow), Shape::Rect(egui::epaint::RectShape::filled(panel, 16., Color32::WHITE))].map(clipped);
        assert_eq!(bounds(&shapes, win, 1.), (panel, 16.));
        let fill = grow(1., Some(panel.center()), bounds(&shapes, win, 1.), 1., 1.).2.unwrap().fill;
        assert!(panel.contains(fill), "{fill:?}");
        struct Nil;
        impl egui_wgpu::CallbackTrait for Nil {
            fn paint(&self, _: egui::PaintCallbackInfo, _: &mut wgpu::RenderPass<'static>, _: &egui_wgpu::CallbackResources) {}
        }
        let ppp = 1.5;
        let pane = callback_panes(win, Some(([panel.min.x * ppp, panel.min.y * ppp, panel.width() * ppp, panel.height() * ppp], 18. * ppp)), None, Nil);
        let shapes = [Shape::Callback(pane), Shape::rect_filled(panel.shrink(11.), 0., Color32::WHITE)].map(clipped);
        let (r, rad) = bounds(&shapes, win, ppp);
        assert!((r.min - panel.min).length() < 1e-3 && (r.max - panel.max).length() < 1e-3 && (rad - 18.).abs() < 1e-3, "{r:?} {rad}");
    }

    // a still window rests (frame.rs): two frames drawn the same are told the same — a line coloured along its length
    // made again, a picture of its own with the same look —; one a hair moved, a colour along a line changed, a picture
    // with another look or none (what it draws may be new) are not
    #[test]
    fn a_frame_drawn_the_same_is_told() {
        struct Nil;
        impl egui_wgpu::CallbackTrait for Nil {
            fn paint(&self, _: egui::PaintCallbackInfo, _: &mut wgpu::RenderPass<'static>, _: &egui_wgpu::CallbackResources) {}
        }
        let win = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
        let clipped = |shape| ClippedShape { clip_rect: win, shape, transform_after_tessellation: TSTransform::IDENTITY };
        let along = |g: u8| Shape::Path(egui::epaint::PathShape { points: vec![Pos2::new(10., 10.), Pos2::new(90., 40.)], closed: false, fill: Color32::TRANSPARENT, stroke: egui::epaint::PathStroke::new_uv(2., move |_, p| Color32::from_gray(g + (p.x as u8 & 1))) });
        let frame = |x: f32, g: u8, look: Option<u64>| [Shape::circle_filled(Pos2::new(x, 50.), 9., Color32::RED), along(g), Shape::Callback(callback_panes(win, None, look, Nil))].map(clipped);
        assert!(same(&frame(50., 7, Some(3)), &frame(50., 7, Some(3))));
        assert!(!same(&frame(50.01, 7, Some(3)), &frame(50., 7, Some(3))));
        assert!(!same(&frame(50., 8, Some(3)), &frame(50., 7, Some(3))));
        assert!(!same(&frame(50., 7, Some(4)), &frame(50., 7, Some(3))));
        assert!(!same(&frame(50., 7, None), &frame(50., 7, None)));
        assert!(!same(&frame(50., 7, Some(3))[..2], &frame(50., 7, Some(3))));
    }

    // a region's change: its clock starts on its first drawn frame (what comes in is unseen then), and a slow frame moves
    // it a thirtieth of a second at most — the motion never jumps. (No graphics card here: each part fades on its own.)
    #[test]
    fn a_change_starts_on_its_first_frame_and_never_jumps() {
        let ctx = egui::Context::default();
        let mut now = 0.;
        let mut seen = |key: u64, gap: f64| -> Option<u8> {
            now += gap;
            frame(now, None, 0.);
            let mut a = None;
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                let at = mark(ui);
                ui.painter().rect_filled(Rect::from_min_size(Pos2::new(10., 10.), egui::vec2(50., 50.)), 0., Color32::WHITE);
                end(ui, "test", key, at, Look::Pop);
                a = ui.ctx().graphics(|g| g.get(ui.layer_id()).unwrap().all_entries().skip(at.0).find_map(|c| if let Shape::Rect(r) = &c.shape { Some(r.fill.a()) } else { None }));
            });
            a
        };
        assert_eq!(seen(1, 1. / 60.), Some(255)); // (first drawn: as it is)
        assert_eq!(seen(1, 1. / 60.), Some(255));
        assert_eq!(seen(2, 1. / 60.), None); // (changed: unseen on its first frame)
        let a = seen(2, 1.).unwrap(); // (a whole second's frame: the clock moved a thirtieth)
        let want = eo(1. / 30. / 0.2) * motion::settle(1. / 30., ROW) * 255.;
        assert!((a as f32 - want).abs() <= 2., "{a} {want}");
        let mut last = a;
        for _ in 0..30 {
            let a = seen(2, 1. / 60.).unwrap();
            assert!(a >= last);
            last = a;
        }
        assert_eq!(last, 255);
        // something over the rest, up from its very first frame (a dialog at the start): it comes in too
        let mut over = |gap: f64| -> Option<u8> {
            now += gap;
            frame(now, None, 0.);
            let mut a = None;
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                let at = mark(ui);
                ui.painter().rect_filled(Rect::from_min_size(Pos2::new(10., 10.), egui::vec2(50., 50.)), 0., Color32::WHITE);
                pop(ui, "test-over", at, ());
                a = ui.ctx().graphics(|g| g.get(ui.layer_id()).unwrap().all_entries().skip(at.0).find_map(|c| if let Shape::Rect(r) = &c.shape { Some(r.fill.a()) } else { None }));
            });
            a
        };
        assert_eq!(over(1. / 60.), None);
        assert!(over(1. / 60.).is_some_and(|a| a > 0 && a < 255));
        // a panel opened by a press: each frame's drop shadows (their rects and corners) and how much of what's in it is seen
        fn shades(s: &Shape, l: &mut Vec<(Rect, f32)>) {
            match s {
                Shape::Vec(v) => v.iter().for_each(|s| shades(s, l)),
                Shape::Rect(r) if r.blur_width > 0. => l.push((r.rect, r.corner_radius.average())),
                _ => {}
            }
        }
        let win = Rect::from_min_size(Pos2::ZERO, vec2(1568., 1032.));
        let by = Pos2::new(1240., 960.);
        let mut one = |key: u64, drawn: bool, press: Option<Pos2>| -> (Vec<(Rect, f32)>, u8) {
            now += 1. / 60.;
            frame(now, None, 0.);
            let (mut l, mut a) = (Vec::new(), 0);
            let button = |at, pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            let events = press.map_or(Vec::new(), |at| vec![egui::Event::PointerMoved(at), button(at, true), button(at, false)]);
            let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(win), events, ..Default::default() }, |ui| {
                let from = mark(ui);
                if drawn {
                    ui.painter().rect_filled(Rect::from_min_size(Pos2::new(1100., 400.), vec2(380., 500.)), 14., Color32::WHITE);
                }
                end(ui, "test-panel", key, from, Look::Pop);
                ui.ctx().graphics(|g| g.get(ui.layer_id()).into_iter().flat_map(|g| g.all_entries().skip(from.0)).for_each(|c| {
                    shades(&c.shape, &mut l);
                    a = a.max(if let Shape::Rect(r) = &c.shape { r.fill.a() } else { 0 });
                }));
            });
            (l, a)
        };
        let mut panel = |key: u64, press: bool| one(key, key != 0, press.then_some(by));
        let _ = (panel(0, false), panel(0, false), panel(1, true));
        // shut again as it still swells: its corners go on from where they were, never a jump
        let mut last = (0..6).map(|_| panel(1, false)).last().unwrap().0[0].1;
        assert!(last > 25., "{last}: round yet");
        for k in 0..6 {
            let l = panel(0, k == 0).0;
            assert_eq!(l.len(), 1, "{k}");
            assert!((l[0].1 - last).abs() < 9., "{k}: {last} to {}", l[0].1);
            last = l[0].1;
        }
        // opened again as it closes: what was in it still is
        let _ = ((0..80).map(|_| panel(0, false)).last(), panel(1, true), (0..80).map(|_| panel(1, false)).last());
        assert_eq!(panel(1, false), (Vec::new(), 255));
        let _ = (panel(0, true), panel(0, false), panel(0, false));
        assert!(panel(1, true).1 > 200);
        assert!((0..10).all(|_| panel(1, false).1 > 200));
        // another's button pressed, and shut at once, as this one still closes: no shade of a panel that isn't there
        let _ = ((0..80).map(|_| panel(1, false)).last(), panel(0, true), panel(0, false), panel(2, true), panel(2, false), panel(2, false));
        let mut wide = 0f32;
        for k in 0..30 {
            let l = panel(0, k == 0).0;
            assert!(l.iter().all(|s| s.0.width() < 400.), "{k}: {l:?}");
            wide = l.iter().fold(wide, |w, s| w.max(s.0.width()));
        }
        assert!(wide > 200., "{wide}: the first one, still nearly whole, goes on closing — not the other's small drop");
        // shut by a press beside it — still drawn on that frame —, the one before it still closing: unseen from then on
        let rest = |one: &mut dyn FnMut(u64, bool, Option<Pos2>) -> (Vec<(Rect, f32)>, u8), key: u64| { (0..80).for_each(|_| _ = one(key, key != 0, None)) };
        rest(&mut one, 1);
        let _ = (one(0, true, Some(by)), one(0, false, None), one(2, true, Some(by)), one(2, true, None), one(2, true, None));
        let mut l = vec![one(0, true, Some(by))];
        l.extend((0..30).map(|_| one(0, false, None)));
        assert!(l.iter().all(|x| x.1 == 0 && x.0.iter().all(|s| s.0.width() < 400.)), "{l:?}");
        // shut the same way, what's drawn called something else on that frame (a song's options): it closes as a drop all the same
        rest(&mut one, 1);
        let _ = one(3, true, Some(by));
        assert!((0..25).filter(|_| !one(0, false, None).0.is_empty()).count() > 4);
        // a press let go on another's button in the very frame it went down: the first closes under the one that opens
        rest(&mut one, 1);
        let _ = one(0, true, Some(by));
        assert!((0..25).any(|_| one(2, true, None).0.len() == 2));
        // opened again from somewhere else as it closes: from where it is, never a hop; and shut once more: its corners go on
        rest(&mut one, 0);
        let _ = one(1, true, Some(by));
        rest(&mut one, 1);
        let _ = one(0, false, Some(by));
        let was = (0..12).map(|_| one(0, false, None)).last().unwrap().0[0].0;
        let is = one(1, true, Some(Pos2::new(200., 40.))).0[0].0;
        assert!((was.center() - is.center()).length() < 30. && (was.width() - is.width()).abs() < 40., "{was:?} {is:?}");
        let mut last = (0..4).map(|_| one(1, true, None)).last().unwrap().0[0].1; // (its last rows not in yet)
        for k in 0..6 {
            let l = one(0, false, (k == 0).then_some(by)).0;
            assert!((l[0].1 - last).abs() < 9., "{k}: {last} to {}", l[0].1);
            last = l[0].1;
        }
    }

    // a change takes its time, not its frames: quick frames step a thirtieth at most (one slow one doesn't jump the motion),
    // but frames that all come slowly step by their own gap — a change on a weak chip lasts as long as on a strong one
    #[test]
    fn a_slow_chips_changes_last_their_time() {
        assert!((cap_of(&[1. / 60.; 5], false) - 1. / 30.).abs() < 1e-9);
        assert!((cap_of(&[1. / 60., 1. / 60., 0.4, 1. / 60., 1. / 60.], false) - 1. / 30.).abs() < 1e-9, "one hitch among quick frames");
        assert!((cap_of(&[0.125; 5], false) - 0.25).abs() < 1e-9, "8 frames a second: a step is its whole gap");
        assert!((cap_of(&[0.35; 5], false) - 0.5).abs() < 1e-9, "3 frames a second: half a second at most");
        assert!((cap_of(&[0.08, 0.1, 0.09, 0.1, 0.11], false) - 0.2).abs() < 1e-9);
        assert_eq!(cap_of(&[1. / 60.; 5], true), 0.25);
        assert_eq!(cap_of(&[0.35; 5], true), 0.5);
    }

    // what's made ahead: not in the first two seconds, one step of one of them every sixth frame, each till it's done
    #[test]
    fn made_ahead_a_step_at_a_time() {
        let mut st = ST0;
        st.frame = 6;
        assert_eq!(st_ahead(&mut st, "cards"), None); // (the start)
        st.now = 3.;
        assert_eq!(st_ahead(&mut st, "cards"), Some(0));
        assert_eq!(st_ahead(&mut st, "queue"), None); // (this frame's step taken)
        st.ahead.push(("cards", usize::MAX));
        for (frame, want) in [(7, None), (12, Some(0)), (18, Some(0))] {
            st.frame = frame;
            assert_eq!(st_ahead(&mut st, "cards"), None, "{frame}");
            assert_eq!(st_ahead(&mut st, "queue"), want, "{frame}");
        }
    }
}
