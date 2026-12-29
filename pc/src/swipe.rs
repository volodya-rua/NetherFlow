// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Pages swiped left and right that go round for ever — after the last the first again, both ways, never a jump back:
//! Settings' groups, the mood menu's, the Equalizer's parts, Listen together's emojis (the user's: "rather than
//! scrolling down we can swipe left and right", "i want infinite scrolling for this too"). The wheel either way and a
//! touchpad's swipe move it, a press-and-drag carries it with the hand and throws it on release, ← → step it (while
//! nothing has the keys), and a strip of the pages' names along its top says where it is (a name pressed: it glides
//! there). A page glides on a spring with a little depth — going away it dims and steps back —; with less motion, a
//! soft cross-fade in place.

use crate::carousel::{rel, spring};
use crate::ui::{mix, txt, Fam, Th};
use eframe::egui::{self, emath::TSTransform, layers::ShapeIdx, pos2, vec2, Align2, Pos2, Rect, Sense};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// A pager's motion, kept from frame to frame.
#[derive(Clone, Copy)]
struct Pg {
    pos: f32,
    vel: f32,
    to: f32,
    drag: Option<(f32, f32)>, // (held: the place, and the pointer's x, when it was pressed)
    notch: f32,               // (a mouse wheel's turn not yet a page)
    coast: f64,               // (a touchpad's swipe carrying it: when it last moved it; it settles once that rests)
    t: f64,
    cur: usize,
    n: usize, // (how many pages it had: the one it's on found again by its name when that changes)
}

/// A page in sight this frame: which, how far it's shifted, how much of it shows, how far it has stepped back.
pub struct Seen {
    pub i: usize,
    pub dx: f32,
    pub alpha: f32,
    pub scale: f32,
}

pub struct Pager {
    /// Where it is (pages; a row of its own drawn from it — the emojis').
    pub pos: f32,
    pub seen: Vec<Seen>,
}

/// The least room between two names in the strip (a phone's names: its widest and this apart).
const GAP: f32 = 14.;

static WANT: Mutex<Option<(String, bool)>> = Mutex::new(None);
static NOW: AtomicBool = AtomicBool::new(false);
static LOG: Mutex<BTreeMap<&'static str, (u64, String)>> = Mutex::new(BTreeMap::new());
static ARROWS: AtomicU64 = AtomicU64::new(0);
static HELD: AtomicU64 = AtomicU64::new(0);

/// Something on a page held by the pointer (a slider dragged sideways): the pages stay put under it.
pub fn hold(ctx: &egui::Context) {
    HELD.store(ctx.cumulative_pass_nr(), Relaxed);
}

static SHOW: AtomicU64 = AtomicU64::new(3);

/// The next pages' strip (Settings' Page strip: knobs/setpanel.rs): its names, its dots; after them both again.
pub fn show(names: bool, dots: bool) {
    SHOW.store(names as u64 | (dots as u64) << 1, Relaxed);
}

/// `id`'s pages on page `i` at once, no glide (Settings' Opens on: knobs/setpanel.rs).
pub fn put(ctx: &egui::Context, id: &'static str, i: usize) {
    let key = egui::Id::unique(("swipe", id));
    ctx.data_mut(|d| {
        let mut s = d.get_temp::<Pg>(key).unwrap_or(Pg { pos: 0., vel: 0., to: 0., drag: None, notch: 0., coast: -9., t: 0., cur: 0, n: 0 });
        (s.pos, s.to, s.vel, s.drag, s.cur, s.n) = (i as f32, i as f32, 0., None, i, 0); // (n 0: never found again by an old name)
        d.insert_temp(key, s);
    });
}

/// A line of a panel's own in the tests' log, beside its pages' (Settings': knobs/setpanel.rs).
pub fn note(ctx: &egui::Context, id: &'static str, line: String) {
    LOG.lock().unwrap().insert(id, (ctx.cumulative_pass_nr(), line));
}

/// The tests' "page:Name": the pages open glide to the one of that name, or with a row of it.
pub fn want(name: &str) {
    *WANT.lock().unwrap() = Some((name.to_string(), false));
}

/// … there at once, not glided to: the page they were on may have gone with what came or went (a part's reset: knobs.rs).
pub fn want_now(name: &str) {
    *WANT.lock().unwrap() = Some((name.to_string(), true));
}

/// A wanted page's name (taken: the pages open look for it).
pub fn wanted() -> Option<String> {
    let w = WANT.lock().unwrap().take();
    NOW.store(w.as_ref().is_some_and(|w| w.1), Relaxed);
    w.map(|w| w.0)
}

/// Whether ← → are the pages' (a panel's pages drawn this pass or the last): the song's skip keys aren't then.
pub fn arrows(ctx: &egui::Context) -> bool {
    ARROWS.load(Relaxed) + 1 >= ctx.cumulative_pass_nr()
}

/// ← → for a page that walks sideways by itself (the mood menu's wall: spread/moods.rs): which way, this frame.
pub(crate) fn step(ctx: &egui::Context) -> i32 {
    ARROWS.store(ctx.cumulative_pass_nr(), Relaxed);
    if ctx.memory(|m| m.focused().is_some() || m.top_modal_layer().is_some()) { 0 } else { ctx.input(|i| i.key_pressed(egui::Key::ArrowRight) as i32 - i.key_pressed(egui::Key::ArrowLeft) as i32) }
}

/// A panel's pages turned without a strip (Settings as a magazine's page): ← → while nothing has the keys, and the wheel
/// `over` them, a notch a page, a touchpad's swipe one every 90 points. How many on.
pub fn turned(ctx: &egui::Context, over: bool) -> i32 {
    static LEFT: Mutex<f32> = Mutex::new(0.); // (a turn not yet a page)
    let mut left = LEFT.lock().unwrap();
    *left = if over { *left + ctx.input(|i| i.events.iter().map(|e| match e { egui::Event::MouseWheel { unit, delta, .. } => -(delta.x + delta.y) / if *unit == egui::MouseWheelUnit::Point { 90. } else { 1. }, _ => 0. }).sum::<f32>()) } else { 0. };
    let by = left.signum() * (left.abs() + 0.01).floor();
    *left -= by;
    step(ctx) + by as i32
}

/// `id`'s pages, `n` of them, on page `i`: kept, for `at`; `count`: how many there were.
pub fn keep(ctx: &egui::Context, id: &'static str, i: usize, n: usize) {
    put(ctx, id, i);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("swipe-n", id)), n));
}
pub fn count(ctx: &egui::Context, id: &'static str) -> usize {
    ctx.data(|d| d.get_temp(egui::Id::unique(("swipe-n", id)))).unwrap_or(0)
}

/// The page `id` was on when last drawn (its first, before).
pub fn at(ctx: &egui::Context, id: &'static str) -> usize {
    ctx.data(|d| d.get_temp::<Pg>(egui::Id::unique(("swipe", id)))).map_or(0, |s| s.cur)
}

/// How tall `id`'s pages stand (its place when last drawn): the one in sight's height, and while they glide between the
/// two by how far along — a panel grows and shrinks with its pages, never as tall as its tallest with the rest empty.
pub fn tall(ctx: &egui::Context, id: &'static str, heights: &[f32]) -> f32 {
    let n = heights.len();
    let pos = ctx.data(|d| d.get_temp::<Pg>(egui::Id::unique(("swipe", id)))).map_or(0., |s| s.pos);
    let (h, w) = heights.iter().enumerate().fold((0f32, 0f32), |(h, w), (i, &hi)| {
        let a = (1. - rel(i, pos, n, n > 1).abs()).max(0.);
        (h + a * hi, w + a)
    });
    if w > 0. { h / w } else { heights.iter().copied().fold(0., f32::max) }
}

/// The tests' log: each pager drawn lately, its page and place.
pub fn log(ctx: &egui::Context) -> Vec<String> {
    let now = ctx.cumulative_pass_nr();
    LOG.lock().unwrap().values().filter(|(at, _)| at + 2 >= now).map(|(_, l)| l.clone()).collect()
}

/// The pages `names` over `area`, `id` its own; `strip`: where their names go, and in whose colours (the emojis' row
/// has none); `step`: from one page's place to the next (px); `keys`: it takes ← →; `go`: a page to glide to. The
/// painter `p` is the panel's (its strip drawn with it); `wheel`: the wheel is the pages' (not over a list of its own
/// in them). What's in sight back.
#[allow(clippy::too_many_arguments)]
pub fn pager(ui: &mut egui::Ui, p: &egui::Painter, id: &'static str, area: Rect, strip: Option<(Rect, &Th)>, names: &[String], step: f32, keys: bool, wheel: bool, go: Option<usize>, now: f64) -> Pager {
    let ctx = ui.ctx().clone();
    let show = SHOW.swap(3, Relaxed); // (its strip's names and dots, or one of them: show)
    let n = names.len().max(1);
    let key = egui::Id::unique(("swipe", id));
    let mut s = ctx.data(|d| d.get_temp::<Pg>(key)).unwrap_or(Pg { pos: 0., vel: 0., to: 0., drag: None, notch: 0., coast: -9., t: now, cur: 0, n: 0 });
    // (the pages' count changed — rows came or went, as when Extreme lyrics turn on —: still on the page it was on, found
    // by its name, never whichever page is now at its old place round the ring — the user's word, 21 Dec: "when i select
    // extreme lyrics it is going from settings 1 to settings 2")
    let nk = egui::Id::unique(("swipe-name", id));
    if s.n != 0 && s.n != n {
        if let Some(was) = ctx.data(|d| d.get_temp::<String>(nk)) {
            let same = |x: &String| *x == was || format!("{x} 1") == was || format!("{was} 1") == *x; // (a name from before pages were named by what's on them)
            if let Some(j) = names.iter().position(same) {
                let shift = j as f32 - s.to.round();
                s.pos += shift;
                s.to += shift;
                if let Some(d) = s.drag.as_mut() {
                    d.0 += shift;
                }
            }
        }
    }
    let dt = match crate::smooth::rested() {
        Some((step, was)) if s.t == was => step, // (drawn the frame before a rest: a refresh's step, as with frames all along)
        _ => ((now - s.t) as f32).clamp(0., 0.1), // (the app's own clock)
    };
    s.t = now;
    let motion = crate::cursor::motion();
    let round = n > 1;
    let r = ui.interact(area, key, Sense::drag()); // (under the pages' own buttons: a press on one is still its own, a drag is the pages')
    let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|h| area.contains(h) || strip.is_some_and(|(sr, _)| sr.contains(h)));

    // the wheel: a mouse's notch a page; a touchpad's swipe (or a big smooth turn) carries the pages along, settling once
    // it rests
    if over && round && wheel {
        let (lines, px) = ctx.input(|i| {
            i.events.iter().fold((0f32, 0f32), |(l, x), e| match e {
                egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => (l, x - (delta.x + delta.y)),
                egui::Event::MouseWheel { delta, .. } => (l - (delta.x + delta.y), x),
                _ => (l, x),
            })
        });
        s.notch += lines;
        while s.notch.abs() >= 0.99 {
            s.to = s.to.round() + s.notch.signum();
            s.notch -= s.notch.signum();
        }
        if px != 0. && s.drag.is_none() {
            s.pos += px / step;
            s.vel = if dt > 0. { px / step / dt } else { 0. };
            s.coast = now;
        }
    }
    // a press-and-drag: with the hand, thrown on release (to the next page that way, if quick enough)
    if round && r.dragged() && HELD.load(Relaxed) + 1 < ctx.cumulative_pass_nr() {
        let x = r.interact_pointer_pos().map_or(0., |p| p.x);
        let (p0, x0) = *s.drag.get_or_insert((s.pos, x));
        s.pos = p0 - (x - x0) / step;
        s.vel = -ctx.input(|i| i.pointer.velocity().x) / step;
        s.to = s.pos;
    } else if s.drag.take().is_some() || (s.coast > 0. && now - s.coast > 0.12) {
        s.coast = -9.;
        s.to = (s.pos + s.vel * 0.2).round().clamp(s.pos.floor(), s.pos.ceil());
    }
    // the arrows (a panel's: not while something has the keys)
    if keys && round {
        ARROWS.store(ctx.cumulative_pass_nr(), Relaxed);
        if ctx.memory(|m| m.focused()).is_none() && !ctx.text_edit_focused() {
            let k = ctx.input(|i| i.key_pressed(egui::Key::ArrowRight) as i32 - i.key_pressed(egui::Key::ArrowLeft) as i32);
            if k != 0 {
                s.to = s.to.round() + k as f32;
            }
        }
    }
    if let Some(g) = go.filter(|_| round) {
        s.to = s.to.round() + rel(g, s.to.round(), n, true).round();
        if NOW.swap(false, Relaxed) {
            (s.pos, s.vel) = (s.to, 0.); // (wanted at once: there, never glided to from whatever page is now at its old place)
        }
    }
    // the spring (held or swiped, the hand's place)
    if s.drag.is_none() && s.coast < 0. {
        (s.pos, s.vel) = spring(s.pos, s.vel, s.to, dt);
    }
    let moving = s.pos != s.to || s.drag.is_some() || s.coast > 0.;
    if moving {
        ctx.request_repaint();
    } else {
        let k = (s.pos / n as f32).floor() * n as f32; // (at rest: back round to the first lap, nothing seen changes)
        (s.pos, s.to) = (s.pos - k, s.to - k);
    }
    let cur = (s.to.round() as i64).rem_euclid(n as i64) as usize;
    s.cur = cur;

    // the pages in sight: the one it's on, and while it glides the next — dimmer and stepped back going away
    let seen = (0..n)
        .filter_map(|i| {
            let d = if round { rel(i, s.pos, n, true) } else { 0. };
            let a = d.abs();
            (a < 1.).then(|| if motion { Seen { i, dx: d * step, alpha: 1. - 0.7 * a, scale: 1. - 0.08 * a } } else { Seen { i, dx: 0., alpha: 1. - a, scale: 1. } })
        })
        .collect();

    // the names along the top: the middle one lit with a line under it, the others dimmer further out, sliding with the
    // pages round the ring; a dot each under them
    if let Some((sr, th)) = strip {
        let pc = p.with_clip_rect(sr);
        let slot = (sr.width() / 3.).clamp(84., 170.);
        // (a phone: never one name over the next — apart by the widest and 14 more, the far ones fading at the edges)
        let wide: Vec<f32> = names.iter().map(|n| txt(n, 10., Fam::Mono, th.ink).ls(0.12).up().width(&pc)).collect();
        let slot = if crate::ui::phone_now(&ctx) { slot.max(wide.iter().copied().fold(0., f32::max) + GAP) } else { slot };
        let xs = if round { spots(&wide, slot, s.pos) } else { vec![0.; names.len()] }; // (a computer's too: spots)
        let mid = sr.center().x;
        let ny = sr.top() + 11.;
        let mut lit_w = 0.;
        for (i, name) in names.iter().enumerate() {
            let d = if round { rel(i, s.pos, n, true) } else { 0. };
            if d.abs() > 2.6 || show & 1 == 0 {
                continue;
            }
            let x = mid + xs[i];
            let edge = ((sr.width() * 0.5 - (x - mid).abs()) / 40.).clamp(0., 1.);
            let lit = (1. - d.abs()).max(0.);
            let col = mix(th.ink(0.5), th.a, lit);
            let g = txt(name, 10., Fam::Mono, col).ls(0.12).up();
            let w = wide[i];
            lit_w += w * lit;
            g.paint(&pc.clone().tap_opacity(edge * (1. - 0.35 * (d.abs() - 1.).max(0.))), pos2(x.round(), ny), Align2::CENTER_CENTER);
            if d.abs() < 1.6 && round {
                let b = Rect::from_center_size(pos2(x, ny), vec2(w + 16., 22.)).intersect(sr);
                if b.is_positive() {
                    let hr = ui.interact(b, key.with(("name", i)), Sense::click());
                    if hr.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if hr.clicked() {
                        s.to = (s.pos + d).round();
                        ctx.request_repaint();
                    }
                }
            }
        }
        // (the line under the one in the middle: as wide as its name, growing and shrinking as the names pass — plain, no
        // glow: the user's word, 14 Dec)
        if lit_w > 1. {
            pc.rect_filled(Rect::from_center_size(pos2(mid, ny + 9.), vec2(lit_w, 2.)), 1., th.a);
        }
        if round && n <= 16 && show & 2 != 0 {
            let gap = 9.;
            let x0 = mid - gap * (n as f32 - 1.) * 0.5;
            let dy = sr.bottom() - 1.;
            for i in 0..n {
                let lit = (1. - rel(i, s.pos, n, true).abs()).max(0.);
                pc.circle_filled(pos2(x0 + i as f32 * gap, dy), 1.8 + 0.7 * lit, mix(th.ink(0.22), th.a, lit));
            }
        }
    }

    LOG.lock().unwrap().insert(id, (ctx.cumulative_pass_nr(), format!("   swipe {id} | page {}/{n} {} | pos {:.2}", cur + 1, names.get(cur).map_or("", |s| s.as_str()), s.pos)));
    s.n = n;
    ctx.data_mut(|d| {
        d.insert_temp(key, s);
        d.insert_temp(nk, names.get(cur).cloned().unwrap_or_default());
    });
    Pager { seen, pos: s.pos }
}

/// A page in sight: a painter for it (dimmed, and clipped to `view` as it will be once stepped back) and where its
/// shapes start — draw it with that at its shift, then `end`.
pub fn begin(ui: &egui::Ui, p: &egui::Painter, view: Rect, s: &Seen) -> (egui::Painter, ShapeIdx) {
    let c = view.center() + vec2(s.dx, 0.);
    let inv = |q: Pos2| c + (q - c) / s.scale;
    let mut pp = p.with_clip_rect(Rect::from_min_max(inv(view.min), inv(view.max)));
    pp.multiply_opacity(s.alpha);
    let from = ui.ctx().graphics(|g| g.get(p.layer_id()).map_or(ShapeIdx(0), |l| l.next_idx()));
    (pp, from)
}

/// A page drawn: it steps back as far as it's away.
pub fn end(ui: &egui::Ui, p: &egui::Painter, view: Rect, s: &Seen, from: ShapeIdx) {
    if s.scale == 1. {
        return;
    }
    let c = (view.center() + vec2(s.dx, 0.)).to_vec2();
    let t = TSTransform::from_translation(c) * TSTransform::from_scaling(s.scale) * TSTransform::from_translation(-c);
    ui.ctx().graphics_mut(|g| {
        let l = g.entry(p.layer_id());
        let to = l.next_idx();
        l.transform_range(from, to, t);
    });
}

/// Where each name of the strip stands from its middle, the ring at `pos` (`wide`: each name's width): a slot apart, as
/// they always were, but two too wide for the slot between them apart by half of each and GAP — never one over the
/// next (the checker's "the page names run into each other", 23 Dec) —, gliding between pages as the pages do.
fn spots(wide: &[f32], slot: f32, pos: f32) -> Vec<f32> {
    let n = wide.len();
    if n == 0 {
        return Vec::new();
    }
    let more = |i: usize| ((wide[i] + wide[(i + 1) % n]) * 0.5 + GAP - slot).max(0.); // (from page i to the next)
    let at = pos.floor();
    let (c, f) = ((at as i64).rem_euclid(n as i64) as usize, pos - at);
    (0..n)
        .map(|i| {
            let d = rel(i, pos, n, true);
            let k = (d + f).round() as i64; // (how many pages on from the one it's at)
            let far: f32 = if k > 0 { (0..k).map(|j| more((c + j as usize) % n)).sum() } else { (1..=-k).map(|j| -more((c as i64 - j).rem_euclid(n as i64) as usize)).sum() };
            d * slot + far - f * more(c)
        })
        .collect()
}

trait Tap {
    fn tap_opacity(self, k: f32) -> Self;
}
impl Tap for egui::Painter {
    fn tap_opacity(mut self, k: f32) -> Self {
        self.multiply_opacity(k);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_round_both_ways() {
        // (seven pages: past the last is the first, before the first the last — the nearest copy, never a jump back)
        assert!((rel(0, 6.4, 7, true) - 0.6).abs() < 1e-5);
        assert!((rel(6, -0.4, 7, true) + 0.6).abs() < 1e-5);
        assert!((rel(0, 6.0, 7, true) - 1.).abs() < 1e-5);
        // (two: each the other's both neighbours, met halfway)
        assert!((rel(1, 0.3, 2, true) - 0.7).abs() < 1e-5 && (rel(1, -0.3, 2, true) + 0.7).abs() < 1e-5);
    }

    #[test]
    fn the_names_never_run_into_each_other() {
        // (names that fit a slot apart: just that, as they always were)
        let slot = 120.;
        for pos in [0., 0.3, 2.5, 6.9, -0.4] {
            for (i, x) in spots(&[60.; 7], slot, pos).into_iter().enumerate() {
                assert_eq!(x, rel(i, pos, 7, true) * slot);
            }
        }
        // (long ones — Customize's pages named by their first row: half of each and GAP apart at least, wherever the ring
        // is, and gliding with it, never a jump)
        let wide = [60., 230., 90., 200., 210., 40., 150.];
        let mut was: Option<Vec<f32>> = None;
        for step in -140..=140 {
            let pos = step as f32 * 0.05;
            let xs = spots(&wide, slot, pos);
            for i in 0..7 {
                let j = (i + 1) % 7;
                let (di, dj) = (rel(i, pos, 7, true), rel(j, pos, 7, true));
                if dj > di && di.abs() < 2.6 && dj.abs() < 2.6 {
                    assert!(xs[j] - xs[i] >= (wide[i] + wide[j]) * 0.5 + GAP - 1e-3, "{i} and {j} at {pos}: {xs:?}");
                }
            }
            if let Some(w) = &was {
                for i in (0..7).filter(|&i| (rel(i, pos, 7, true) - rel(i, pos - 0.05, 7, true)).abs() < 1.) {
                    assert!((xs[i] - w[i]).abs() < 30., "{i} jumped at {pos}: {} to {}", w[i], xs[i]);
                }
            }
            was = Some(xs);
        }
    }

    #[test]
    fn a_panel_is_as_tall_as_the_page_in_sight() {
        // (at a page, its height; halfway, between the two — round from the first to the last too)
        let ctx = egui::Context::default();
        let at = |pos: f32| ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("swipe", "tall-test")), Pg { pos, vel: 0., to: pos, drag: None, notch: 0., coast: -9., t: 0., cur: 0, n: 0 }));
        let hs = [100., 300., 50.];
        assert_eq!(tall(&ctx, "tall-test", &hs), 100.);
        at(1.);
        assert!((tall(&ctx, "tall-test", &hs) - 300.).abs() < 1e-3);
        at(0.5);
        assert!((tall(&ctx, "tall-test", &hs) - 200.).abs() < 1e-3);
        at(-0.5);
        assert!((tall(&ctx, "tall-test", &hs) - 75.).abs() < 1e-3);
    }
}
