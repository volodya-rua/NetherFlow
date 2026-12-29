// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Home's rows of songs and lists as carousels: tall cards, the middle one large and in front, the others stepping back
// on both sides — smaller, turned away round their upright middle in real perspective, each behind its neighbour, dimmer
// further out —, a soft shadow under each and a glow behind the middle one in its cover's colours. Each card is its
// cover filling it (cropped, never stretched), round corners, a thin near-black border, frosted glass at its foot (its cover
// blurred, rising into the sharp picture with no edge) with its name in bold white and what it is under it. It glides on by itself every 3.75 s on a soft spring (none with less motion),
// waits while the pointer's over it; the wheel, a drag (thrown, it carries on), the arrows once it has the keys and a
// press on a side card move it; a press on the middle card does what a card on home did.
use crate::pages::{Card, Pic};
use crate::screen::{cover, cover_frost, cover_quarters, had, level, Cx};
use crate::ui::{fade, mix, txt, Fam};
use crate::{icons, Act, App};
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Sense, Shape, Stroke};
use std::f32::consts::{PI, TAU};

/// A card's height for its width (tall: 3:4).
pub const TALL: f32 = 4. / 3.;
/// How far the first card on either side stands from the middle, and each after it from the one before (card widths).
const X1: f32 = 0.64;
const X2: f32 = 0.44;
/// How far back they stand (card widths): the first, and each after it.
const Z1: f32 = 0.42;
const Z2: f32 = 0.3;
/// How far the side cards are turned away (radians: 40°).
const TURN: f32 = 40. * PI / 180.;
/// The eye's distance from the cards (card widths): the perspective's strength.
const CAM: f32 = 2.6;
/// Every how many seconds it glides on by itself, and its spring (a critically damped one's period: settled in about .6 s).
const EVERY: f64 = 3.75;
const SPRING: f32 = 0.62;

/// Where the card `d` places from the middle stands (d fractional while it glides): its middle's x and its depth (card
/// widths), and its turn (radians; the left ones' inner edges back, the right ones' too).
pub fn place(d: f32) -> (f32, f32, f32) {
    let (a, s) = (d.abs().min(4.), d.signum());
    let (near, far) = (a.min(1.), (a - 1.).max(0.));
    (s * (X1 * near + X2 * far), Z1 * near + Z2 * far, -s * TURN * near)
}

/// How far out (card widths, from the middle) the outer edge of the card `d` places away comes, in perspective: what
/// the carousel needs of its room's width on each side to show the second ones whole.
pub fn reach(d: f32) -> f32 {
    let (x, z, a) = place(d);
    let (ex, ez) = (x + 0.5 * a.cos() * d.signum(), z - 0.5 * a.sin().abs());
    ex.abs() * CAM / (CAM + ez)
}

/// The middle card's width in a room `w` x `h`: as tall as the room leaves, a little for its float and shadow, and as wide
/// as lets the second ones on each side show whole; on whole pixels.
pub fn fit(w: f32, h: f32) -> f32 {
    ((h - 18.).floor().max(40.) / TALL).min((w - 12.) / (2. * reach(2.))).round()
}

/// The card `i` of `n`'s place from the middle, `pos` the place at the middle: round the ring when it goes round (in
/// [-n/2, n/2)), straight along when it doesn't.
pub fn rel(i: usize, pos: f32, n: usize, round: bool) -> f32 {
    let d = i as f32 - pos;
    if !round {
        return d;
    }
    let nf = n as f32;
    d - nf * ((d + nf * 0.5) / nf).floor()
}

/// How much of a card `d` from the middle is seen: all of the near ones, fading out between 2 and 3 places away — and,
/// going round, near the far side of the ring, where a card leaves one end for the other.
pub fn seen(d: f32, n: usize, round: bool) -> f32 {
    let far = (3. - d.abs()).clamp(0., 1.);
    let ring = if round { ((n as f32 * 0.5 - d.abs()) / 0.5).clamp(0., 1.) } else { 1. };
    far * ring
}

/// A critically damped spring's step (exact for any frame's length): from `x` at speed `v` toward `to`, `dt` seconds on —
/// never past it; at it exactly once what's left is too small to see.
pub fn spring(x: f32, v: f32, to: f32, dt: f32) -> (f32, f32) {
    let w = TAU / SPRING;
    let (x0, e) = (x - to, (-w * dt).exp());
    let b = v + w * x0;
    let (x1, v1) = ((x0 + b * dt) * e, (v - w * b * dt) * e);
    if x1.abs() < 2e-4 && v1.abs() < 2e-3 { (to, 0.) } else { (to + x1, v1) }
}

/// Past either end, held (at the user's word, "make it smooth ... rich too and like water or bubble"): the pull given
/// less and less the further it goes, as a rubber band — never past 0.42 of a place, never stopped dead.
pub fn rubber(over: f32) -> f32 {
    const L: f32 = 0.42;
    over.signum() * L * (1. - 1. / (1. + over.abs() / L))
}

/// A soft, springy step (a jelly's: a little past and back, twice or so, settled in about a second): from `x` at speed
/// `v` toward `to`, `dt` seconds on — the card let go past an end, and its wobble.
pub fn jelly(x: f32, v: f32, to: f32, dt: f32) -> (f32, f32) {
    let (w, z) = (TAU / 0.52, 0.32);
    let (mut x, mut v) = (x - to, v);
    let k = (dt / (1. / 480.)).ceil().max(1.);
    let h = dt / k;
    for _ in 0..k as usize {
        v += (-w * w * x - 2. * z * w * v) * h;
        x += v * h;
    }
    if x.abs() < 2e-4 && v.abs() < 2e-3 { (to, 0.) } else { (to + x, v) }
}

/// Whether `at` is inside the four corners (in order round): a card's outline, for a press.
fn inside(q: &[Pos2; 4], at: Pos2) -> bool {
    let mut sign = 0.;
    for k in 0..4 {
        let (a, b) = (q[k], q[(k + 1) % 4]);
        let c = (b - a).x * (at - a).y - (b - a).y * (at - a).x;
        if c != 0. {
            if sign != 0. && c.signum() != sign {
                return false;
            }
            sign = c.signum();
        }
    }
    true
}

/// A cover's glass darkened under white words (home's cards at their foot; home's Now playing — pages.rs's now_panel):
/// by the two colours of the cover it's over, the lighter — a light cover more, white words read on it too; a dark one a
/// little —, in the cover's own deep colour, never a black-grey: half the tint their own hue, each channel by as much as
/// keeps the glass's lightness at `deep`. Each channel's share kept.
pub fn deep_tint(a: Color32, b: Color32) -> [f32; 3] {
    let lum = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let rgb = |c: Color32| [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.);
    let deep = (0.45 / (0.1 + 0.9 * lum(rgb(a)).max(lum(rgb(b))))).clamp(0.5, 0.88);
    let c = [0, 1, 2].map(|j| (rgb(a)[j] + rgb(b)[j]) * 0.5);
    let c = c.map(|v| v / c[0].max(c[1]).max(c[2]).max(1e-3)); // (its hue, at full)
    c.map(|v| (deep * (0.5 + 0.5 * v / lum(c).max(1e-3))).min(1.))
}

/// A light: `col` at the middle of the ellipse, falling smoothly to nothing at its edge, (1 - r²)² — as much light in
/// all as a straight fall, but no rim where it ends (a straight fall leaves one: an outline, a box where several end at
/// the same room's sides).
fn soft(p: &egui::Painter, c: Pos2, rx: f32, ry: f32, col: Color32) {
    const N: u32 = 48;
    const R: u32 = 8;
    let mut m = Mesh::default();
    m.colored_vertex(c, col);
    for j in 1..=R {
        let t = j as f32 / R as f32;
        let k = (1. - t * t).powi(2);
        for i in 0..N {
            let a = i as f32 / N as f32 * TAU;
            m.colored_vertex(c + vec2(a.cos() * rx * t, a.sin() * ry * t), col.gamma_multiply(k));
        }
    }
    for i in 0..N {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
    }
    for j in 0..R - 1 {
        let (a, b) = (1 + j * N, 1 + (j + 1) * N);
        for i in 0..N {
            let i1 = (i + 1) % N;
            m.add_triangle(a + i, b + i, b + i1);
            m.add_triangle(a + i, b + i1, a + i1);
        }
    }
    p.add(Shape::mesh(m));
}

/// A carousel's motion, kept from frame to frame.
#[derive(Clone, Copy)]
struct Spin {
    pos: f32,
    vel: f32,
    to: f32,
    last: f64,               // (when it last moved by itself or was moved: the next glide 3.75 s after)
    drag: Option<(f32, f32)>, // (held: the place at the middle, and the pointer's x, when it was pressed)
    wheel: f32,              // (the wheel's turn not yet a step)
    faded: f64,              // (less motion: when it last changed, fading in)
    t: f64,
    boing: bool,             // (let go past an end: back on the jelly's spring)
    wob: (f32, f32),         // (the end card's stretch, as wide for as tall, and its speed: pulled, then wobbling back)
}

/// What a card shows: its cover (the texture and its square), its colours (for the glow), its frosted copies (the glass
/// at its foot, light to strong), or an icon on the mood.
struct Art {
    pic: Option<(egui::TextureId, Rect)>,
    cols: Option<[Color32; 4]>,
    frost: Option<[egui::TextureId; 5]>,
    icon: Option<&'static icons::Icon>,
}

// (a card's copies of its cover, sharp to strongest: the sharp one, then C of them)
const C: usize = 5;
// (how far over its middle the glass's top is at a card's sides, down the card)
const ARC: f32 = 0.025;

fn ss(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// A card's face as the glass at its foot has it, for its size and how far down its name is: each corner's place on it and
/// what the glass does there. All the cards of a row have the same, frame after frame: made once, not for each of twenty
/// thousand corners each frame.
struct Glass {
    key: [u32; 4],
    rows: Vec<f32>,
    us: Vec<(f32, f32)>,        // (across, and how far down its top is there: the round corners)
    at: Vec<(f32, f32)>,        // (each corner's place on the card, from its middle: column by column)
    dark: Vec<f32>,             // (how far darkened there, 0 to 1)
    come: Vec<f32>,             // (how far the glass has come there)
    share: Vec<[f32; C + 1]>,   // (how much of each copy's seen there, the card whole)
    seen: [Option<(usize, usize)>; C + 1], // (the rows each copy's drawn over)
}

impl Glass {
    fn of(cw: f32, ch: f32, tn: f32, rad: f32) -> std::rc::Rc<Glass> {
        thread_local!(static KEPT: std::cell::RefCell<Vec<std::rc::Rc<Glass>>> = const { std::cell::RefCell::new(Vec::new()) });
        let key = [cw, ch, tn, rad].map(f32::to_bits);
        KEPT.with_borrow_mut(|k| {
            if let Some(g) = k.iter().find(|g| g.key == key) {
                return g.clone();
            }
            if k.len() >= 16 {
                k.remove(0);
            }
            let g = std::rc::Rc::new(Glass::new(key, cw, ch, tn, rad));
            k.push(g.clone());
            g
        })
    }

    fn new(key: [u32; 4], cw: f32, ch: f32, tn: f32, rad: f32) -> Glass {
        let (hw, hh) = (cw * 0.5, ch * 0.5);
        // (tn: its name's top, down the card)
        let (t0, t1) = (tn - 0.13, tn - 0.03);
        let arc = |u: f32, t: f32| t + ARC * (u / hw).powi(2);
        let e = |t: f32| ss((t - t0) / (t1 - t0)); // (how far the glass has come at t, down the card 0 to 1)
        // (how far darkened: on a longer, softer curve, all of it at its name's top — on a white cover, where the blur
        // shows nothing, no band —, a little more to its foot)
        let kd = |t: f32| ss((t - t0) / (tn - t0)) * (0.8 + 0.2 * ((t - tn) / (1. - tn)).clamp(0., 1.));
        // (the rows: its top, then close together through the glass — at its sides too, higher —, then its foot. A phone's
        // glass is some seventy pixels tall: a row each three or four of them there)
        let n = if crate::settings::phone_card() { 20 } else { 40 };
        let rows: Vec<f32> = std::iter::once(0.).chain((0..=n).map(|j| t0 - ARC + (tn - t0 + ARC) * j as f32 / n as f32)).chain(std::iter::once(1.)).collect();
        let mut us: Vec<(f32, f32)> = Vec::new();
        const M: usize = 6;
        const K: usize = 18;
        for j in 0..=M {
            let f = j as f32 / M as f32 * PI * 0.5;
            us.push((-hw + rad * (1. - f.cos()), rad * (1. - f.sin())));
        }
        for j in 1..K {
            us.push((-hw + rad + (cw - 2. * rad) * j as f32 / K as f32, 0.));
        }
        for j in (0..=M).rev() {
            let f = j as f32 / M as f32 * PI * 0.5;
            us.push((hw - rad * (1. - f.cos()), rad * (1. - f.sin())));
        }
        // (how much is seen of the sharp picture and each copy at t: each copy over the ones before it — its own share
        // fading in over a fifth of the glass and a little of the next's)
        let shares = |t: f32| -> [f32; C + 1] {
            let b = (C as f32 + 0.6) * e(t) - 0.3;
            let on: [f32; C + 1] = std::array::from_fn(|q| if q == 0 { 1. } else { ss((b - q as f32 + 1.3) / 1.6) });
            std::array::from_fn(|q| on[q] * on[q + 1..].iter().map(|x| 1. - x).product::<f32>())
        };
        let seen_at = |q: usize, t: f32| {
            let s = shares(t);
            opacity(&s, q, 1.) > 0. && (q == C || (q + 1..=C).all(|j| opacity(&s, j, 1.) < 1.))
        };
        let seen = std::array::from_fn(|q| {
            let seen: Vec<usize> = (0..rows.len()).filter(|&j| seen_at(q, rows[j]) || seen_at(q, rows[j] + ARC)).collect();
            Some((seen.first()?.saturating_sub(1), (seen.last()? + 1).min(rows.len() - 1)))
        });
        let mut g = Glass { key, at: Vec::new(), dark: Vec::new(), come: Vec::new(), share: Vec::new(), seen, us, rows };
        for &(u, top) in &g.us {
            for &t in &g.rows {
                let v = (-hh + top).max(-hh + t * ch).min(hh - top);
                let t = arc(u, (v + hh) / ch);
                g.at.push((u, v));
                g.dark.push(kd(t));
                g.come.push(e(t));
                g.share.push(shares(t));
            }
        }
        g
    }
}

/// How opaque copy `q` is drawn where the copies' shares are these and the card is `o` there: each over the ones before
/// it, all together the card.
fn opacity(share: &[f32; C + 1], q: usize, o: f32) -> f32 {
    let (mut left, mut op) = (1f32, 0.);
    for j in (q..=C).rev() {
        op = if left < 1e-4 { 1. } else { (o * share[j] / left).clamp(0., 1.) };
        left *= 1. - op;
    }
    op
}

impl App {
    fn card_art(&mut self, ctx: &egui::Context, card: &Card, room: &mut u32) -> Art {
        // (a list's: its first song that has one — as tiles.rs covers4 —; a song's own card says when it has none)
        let song = matches!(&card.pic, Pic::Song(_) | Pic::Round(_));
        let one = |s: &mut Self, t: &crate::model::Track, room: &mut u32| {
            let pic = cover(&mut s.covers, ctx, t, room);
            if song { pic } else { had(&s.covers, &t.id) }.map(|p| (p, cover_quarters(&s.covers, &t.id), cover_frost(ctx, &s.covers, &t.id)))
        };
        let songs: Vec<crate::model::Track> = match &card.pic {
            Pic::Tile(ic, ..) => return Art { pic: None, cols: None, frost: None, icon: Some(ic) },
            Pic::List(id) => self.lib.playlist(id).map(|l| l.tracks.iter().take(12).cloned().collect()).unwrap_or_default(),
            Pic::Song(t) | Pic::Round(t) => vec![t.clone()],
            Pic::Smart(songs, ..) => songs.iter().take(12).cloned().collect(),
        };
        for t in &songs {
            if let Some((p, cols, frost)) = one(self, t, room) {
                return Art { pic: Some(p), cols, frost, icon: None };
            }
        }
        let icon = match &card.pic {
            Pic::Smart(_, _, ic, _) => *ic,
            _ => &icons::NOTE,
        };
        Art { pic: None, cols: None, frost: None, icon: Some(icon) }
    }

    /// One of home's rows as a carousel, in `area` (its cards' room: the middle one as tall as it leaves); come: how far
    /// in it's come as home shows (its opacity, how far under its place it still is). Its glow is cut at `glow_clip`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn carousel(&mut self, ui: &mut egui::Ui, c: &Cx, area: Rect, glow_clip: Rect, cards: Vec<Card>, id: &str, come: (f32, f32), acts: &mut Vec<Act>, room: &mut u32) {
        let (ctx, th) = (c.ctx.clone(), c.th);
        let n = cards.len();
        if n == 0 || !area.is_positive() {
            return;
        }
        let area = area.translate(vec2(0., come.1));
        let (motion, now) = (crate::cursor::motion(), self.t);
        let round = n >= 3;
        let cw = fit(area.width(), area.height());
        let ch = (cw * TALL).round();
        let mid = pos2(area.center().x.round(), (area.center().y - 2.).round());

        // ---------- what moves it: read first (egui's state is locked while its data is written) ----------
        let key = egui::Id::unique(("carousel", id));
        let r = ui.interact(area, key, Sense::click_and_drag());
        let (pointer, wheel, keys, vel_x) = ctx.input(|i| {
            // (the wheel: a notch a card; a touchpad's smooth turn, a card each 50 px of it)
            let wheel: f32 = i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, unit, .. } = e { let k = if *unit == egui::MouseWheelUnit::Point { 1. } else { 50. }; (delta.y + delta.x) * k } else { 0. }).sum();
            let keys = i.key_pressed(egui::Key::ArrowRight) as i32 - i.key_pressed(egui::Key::ArrowLeft) as i32;
            (i.pointer.interact_pos(), wheel, keys, i.pointer.velocity().x)
        });
        let open = self.menu.is_none() && self.ask.is_none();
        let mut s = ctx.data(|d| d.get_temp::<Spin>(key)).unwrap_or(Spin { pos: 0., vel: 0., to: 0., last: now, drag: None, wheel: 0., faded: -9., t: now, boing: false, wob: (0., 0.) });
        let dt = ((now - s.t) as f32).clamp(0., 0.1); // (the app's own clock: egui's guess is 1/60 s when frames aren't steady)
        s.t = now;
        let step = cw * X1; // (a place's width, for a drag)
        let moved = |s: &mut Spin, to: f32| {
            s.to = if round { to } else { to.clamp(0., (n - 1) as f32) };
            s.last = now;
            if !motion {
                (s.pos, s.vel, s.faded) = (s.to, 0., now); // (less motion: there at once, fading in)
            }
        };
        if r.hovered() || r.dragged() {
            s.last = now; // (it waits while the pointer's over it)
        }
        if r.hovered() && open && wheel != 0. {
            s.wheel += wheel;
            let k = (s.wheel / 50.).trunc();
            if k != 0. {
                s.wheel -= k * 50.;
                let to = s.to - k;
                moved(&mut s, to);
            }
        }
        if r.has_focus() && keys != 0 {
            let to = s.to + keys as f32;
            moved(&mut s, to);
        }
        if r.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(key, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        }
        if r.drag_started() {
            if let Some(p) = pointer {
                s.drag = Some((s.pos, p.x));
                r.request_focus();
            }
        }
        if let (Some((p0, x0)), Some(p)) = (s.drag, pointer) {
            if r.dragged() {
                let want = p0 - (p.x - x0) / step;
                let want = if round { want } else { let c = want.clamp(0., (n - 1) as f32); c + rubber(want - c) };
                s.vel = if dt > 0. { (want - s.pos) / dt } else { s.vel };
                (s.pos, s.to) = (want, want);
                // (pulled past an end: the card stretches the way it's pulled, thinner as it goes — a drop of water)
                let over = if round { 0. } else { (s.pos - s.pos.clamp(0., (n - 1) as f32)).abs() };
                let w = 0.55 * over;
                s.wob = (w, if dt > 0. { (w - s.wob.0) / dt } else { 0. });
            }
        }
        if r.drag_stopped() && s.drag.is_some() {
            s.drag = None;
            s.vel = -vel_x / step;
            let thrown = (s.pos + s.vel * 0.22).round(); // (thrown: where it would carry on to, the nearest card there)
            s.boing = !round && (s.pos < -1e-3 || s.pos > (n - 1) as f32 + 1e-3);
            moved(&mut s, thrown);
            if motion {
                s.vel = s.vel.clamp(-12., 12.);
            }
        }
        // (by itself: on to the next every EVERY seconds — none with less motion, nor with one card; two go to and fro)
        if motion && n > 1 && s.drag.is_none() && now - s.last >= EVERY && open {
            let to = if round || (s.to.round() as usize) < n - 1 { s.to.round() + 1. } else { 0. };
            moved(&mut s, to);
        }
        if s.drag.is_none() {
            // (let go past an end: back on a jelly's spring, a little past and back; else the soft one)
            (s.pos, s.vel) = if s.boing && motion { jelly(s.pos, s.vel, s.to, dt) } else { spring(s.pos, s.vel, s.to, dt) };
            s.boing &= s.pos != s.to;
            s.wob = if motion { jelly(s.wob.0, s.wob.1, 0., dt) } else { (0., 0.) }; // (its stretch wobbles back: wide, tall, wide, still)
        }
        if round && s.drag.is_none() && (s.to >= n as f32 || s.to < 0.) {
            let k = (s.to / n as f32).floor() * n as f32; // (kept within one turn of the ring)
            (s.pos, s.to) = (s.pos - k, s.to - k);
        }
        ctx.data_mut(|d| d.insert_temp(key, s));
        if motion || s.pos != s.to || s.wob.0 != 0. {
            ctx.request_repaint();
        }

        // ---------- each card's place ----------
        let fade_in = if motion { 1. } else { 0.35 + 0.65 * (((now - s.faded) / 0.2) as f32).clamp(0., 1.) };
        let alpha = come.0 * fade_in;
        let float = if motion { (now as f32 * TAU / 5.).sin() * 0.012 * ch } else { 0. }; // (the middle one floats, gently)
        let cam = CAM * cw;
        // (coming in — home shown, or what it shows changed —: the cards dealt out from under the middle one as they fade
        // in and rise, each to its place on the row's spring, exactly there at its end — the user's "come in a smooth and
        // rich way", 15 Dec; less motion: at their places)
        let deal = if motion { come.0 } else { 1. };
        let mut order: Vec<(usize, f32)> = (0..n).map(|i| (i, rel(i, s.pos, n, round))).filter(|&(_, d)| seen(d, n, round) > 0.).map(|(i, d)| (i, d * deal)).collect();
        order.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        let (wob, wdir) = (s.wob.0, if s.pos < 0. { -1. } else { 1. });
        let corners = |d: f32| {
            let (x, z, a) = place(d);
            let lift = float * (1. - d.abs()).max(0.);
            let (x, z) = (x * cw, z * cw);
            // (the end card's stretch, as much as it's near the middle: wider and as much less tall — kept as big as it
            // was, a drop of water —, its far side held where it was, the near one drawn the way it's pulled)
            let sx = 1. + wob * (1.5 - d.abs()).clamp(0., 1.);
            let sy = 1. / sx;
            let x = x - wdir * (sx - 1.) * 0.5 * cw * 0.6;
            let (ca, sa) = (a.cos(), a.sin());
            move |u: f32, v: f32| {
                let (u, v) = (u * sx, v * sy + (1. - sy) * 0.5 * ch);
                let (wx, wz) = (x + u * ca, z + u * sa);
                let k = cam / (cam + wz);
                mid + vec2(wx * k, (v - lift) * k)
            }
        };

        // ---------- the glow behind the middle: the colours of the cards nearest it, as near as they are ----------
        let pg = {
            let mut p = c.p.with_clip_rect(glow_clip);
            p.multiply_opacity(alpha);
            p
        };
        let arts: Vec<(usize, Art)> = order.iter().map(|&(i, _)| (i, self.card_art(&ctx, &cards[i], room))).collect();
        let art_of = |i: usize| &arts.iter().find(|a| a.0 == i).expect("drawn").1;
        let (mut glow, mut wsum) = ([[0f32; 3]; 4], 0.);
        for &(i, d) in &order {
            let w = (1. - d.abs()).max(0.);
            if w <= 0. {
                continue;
            }
            let cols = art_of(i).cols.unwrap_or([th.a, th.b, th.b, th.a]);
            for q in 0..4 {
                for (ch, v) in [cols[q].r(), cols[q].g(), cols[q].b()].into_iter().enumerate() {
                    glow[q][ch] += v as f32 * w;
                }
            }
            wsum += w;
        }
        if wsum > 0. {
            // (each quarter's colour, made brighter and fuller: a glow, not the picture's own grey)
            let lit = |q: usize| {
                let [r, g, b] = glow[q].map(|v| v / wsum);
                let m = r.max(g).max(b).max(1.);
                let k = (215. / m).min(3.);
                let base = Color32::from_rgb((r * k).min(255.) as u8, (g * k).min(255.) as u8, (b * k).min(255.) as u8);
                mix(base, Color32::from_rgb(r as u8, g as u8, b as u8), 0.3)
            };
            // (wide and soft, gone before the room's edges: a field of light behind the row, brightest behind the middle —
            // light added to what's behind, mostly, as a glow is: little of the backdrop covered)
            let room = glow_clip.shrink(2.);
            let light = |c0: Pos2, rx: f32, ry: f32, col: Color32, k: f32| {
                let (rx, ry) = (rx.min(c0.x - room.left()).min(room.right() - c0.x), ry.min(c0.y - room.top()).min(room.bottom() - c0.y));
                let lit = Color32::from_rgba_premultiplied((col.r() as f32 * k) as u8, (col.g() as f32 * k) as u8, (col.b() as f32 * k) as u8, (255. * k * 0.3) as u8);
                if rx > 1. && ry > 1. {
                    soft(&pg, c0, rx, ry, lit);
                }
            };
            let all = mix(mix(lit(0), lit(3), 0.5), mix(lit(1), lit(2), 0.5), 0.5);
            light(mid, 2.1 * cw, 0.85 * ch, all, 0.42);
            light(mid, 1.15 * cw, 0.62 * ch, all, 0.3);
            light(mid + vec2(-0.45 * cw, -0.18 * ch), 0.95 * cw, 0.5 * ch, lit(0), 0.32);
            light(mid + vec2(0.45 * cw, 0.2 * ch), 0.95 * cw, 0.5 * ch, lit(3), 0.32);
        }

        // ---------- the cards, the farthest first ----------
        let mut ps = c.p.with_clip_rect(glow_clip.expand2(vec2(48., 0.)).intersect(c.s));
        ps.multiply_opacity(alpha);
        let mut pl = c.p.with_clip_rect(area.expand2(vec2(0., 8.)).intersect(glow_clip));
        pl.multiply_opacity(alpha);
        let font = ctx.fonts(|f| f.font_image_size());
        let uvk = vec2(1. / font[0] as f32, 1. / font[1] as f32);
        let ppp = c.ppp;
        let (tsize, inset, foot) = ((0.08 * cw).clamp(10., 18.).round(), (0.07 * cw).round(), (0.045 * cw).round()); // (the words smaller and lower, at the user's word, 13 Dec)
        // (at the room's sides the cards fade out across what's left of it past the second ones, never cut there: one
        // going out past the second place as it glides; the second ones at rest as they were)
        let lr = pl.clip_rect();
        let fall = ((mid.x - lr.left()).min(lr.right() - mid.x) - reach(2.) * cw).max(1.);
        let side = |x: f32| ((x - lr.left()).min(lr.right() - x) / fall).clamp(0., 1.);
        let mut quads: Vec<(usize, f32, [Pos2; 4])> = Vec::new();
        for &(i, d) in &order {
            let card = &cards[i];
            let art = art_of(i);
            let k = corners(d);
            let (hw, hh) = (cw * 0.5, ch * 0.5);
            let a = seen(d, n, round);
            let dim = 1. - 0.16 * d.abs().min(3.);
            let quad = [k(-hw, -hh), k(hw, -hh), k(hw, hh), k(-hw, hh)];
            quads.push((i, d, quad));
            let out = quad.iter().map(|q| side(q.x)).fold(1f32, f32::min); // (its edge and shadow: as faded as its outer side)
            // its shadow: soft, a little under it
            let bb = Rect::from_points(&quad);
            crate::pages::shadow(&ps, bb.shrink2(vec2(bb.width() * 0.06, 0.)), 0.07 * cw, 0.05 * ch, 0.14 * ch, 0.42 * a * out); // (cut far out only: a soft edge all round)
            // its name and what it is, at their place at its foot (first: the glass rises to just above them)
            let tw = cw - 2. * inset;
            let g1 = txt(&card.name, tsize, Fam::Sans, Color32::WHITE).w(700.).ls(-0.01).max(tw).galley(&pl);
            let g2 = txt(&card.sub, (tsize * 0.8).round().max(9.), Fam::Sans, Color32::WHITE).w(500.).max(tw).galley(&pl);
            let (h2, gap) = (g2.size().y, (0.008 * ch).round());
            let y2 = hh - foot - h2;
            let y1 = y2 - gap - g1.size().y;
            // its picture, in narrow upright strips (each at one depth: the cover in true perspective), and over its lower part
            // frosted glass, at the user's word ("too up and doesn't blend in as it goes up", "make it low like make it only
            // slightly up from the name and make it kinda curved to down too like slight curve not a big one", then "the
            // frosted glass is too low and i want the curve to be in not out and the frosted glass can look way better"):
            // its cover blurred (five copies, light to strong, fuller in colour, made with it for home's: screen.rs), the blur
            // growing as it goes down — in its middle from 13 % of its height above its name, all of it from 3 % above, a
            // long soft rise —, each copy fading in over its own part of that, overlapping the next, on one eased curve;
            // under its words a little darker, in the cover's own deep colour, the same way and a little more to its foot.
            // Its top a gentle curve in: lowest in its middle, toward its sides higher, 2.5 % of its height at its edges
            // (`arc`: a place's t as far down the glass as the middle's is)
            let glass = Glass::of(cw, ch, (y1 + hh) / ch, (0.065 * cw).round());
            let (rows, us) = (&glass.rows, &glass.us);
            let flat = art.pic.is_none();
            // (how dark under its words: by its lower quarters' colours — deep_tint)
            let tint = match art.cols {
                Some(q) if !flat => deep_tint(q[2], q[3]),
                _ => [0.8; 3],
            };
            // (its tint on the same curve: all of it where the glass is whole, the words wholly on it; `k`, how much of it is
            // there: Glass's dark)
            let tinted = |k: f32, o: f32| {
                let [r, g, b] = tint.map(|m| ((1. - (1. - m) * k) * dim * o * 255.).round() as u8);
                Color32::from_rgba_premultiplied(r, g, b, (o * 255.).round() as u8)
            };
            let flat_col = |u: f32, t: f32, dark: f32, soft: f32| {
                // (no cover: the mood's two colours across it, darker at its foot; its glass softer across, a little lighter)
                let c0 = mix(th.a, th.b, 0.5 + ((u / cw + 0.5) * 0.7 + t * 0.3 - 0.5) * (1. - 0.5 * soft));
                let c0 = mix(mix(c0, Color32::BLACK, 0.35), Color32::WHITE, 0.12 * soft);
                mix(Color32::BLACK, c0, dim * (1. - 0.2 * dark))
            };
            let (tex, uv) = match art.pic {
                Some((tex, uv)) => (level(&pl, tex, uv, ch), uv), // (its copy near the size it's shown: the square as tall as the card)
                None => (egui::TextureId::default(), Rect::from_min_max(pos2(0., 0.), pos2(0., 0.))),
            };
            // (cropped to fill: the square's middle 3/4 across, all of it down)
            let uw = uv.width() * (cw / ch);
            let uv_at = |u: f32, v: f32| pos2(uv.center().x + u / cw * uw, uv.top() + (v / ch + 0.5) * uv.height());
            // (a mesh on its face over the rows `rs`, each corner's colour by where it is and how faded it is there)
            let places: Vec<(Pos2, Pos2, f32)> = glass.at.iter().map(|&(u, v)| { let pos = k(u, v); (pos, if flat { pos2(0., 0.) } else { uv_at(u, v) }, a * side(pos.x)) }).collect();
            let face = |tex: egui::TextureId, rs: std::ops::RangeInclusive<usize>, col: &dyn Fn(usize, f32) -> Color32| {
                let mut m = Mesh::with_texture(tex);
                let across = rows.len();
                let rs = *rs.start()..*rs.end() + 1;
                m.vertices.reserve(us.len() * rs.len());
                m.indices.reserve(6 * (us.len() - 1) * (rs.len() - 1));
                for c in 0..us.len() {
                    for i in c * across + rs.start..c * across + rs.end {
                        let (pos, uv, o) = places[i];
                        m.vertices.push(Vertex { pos, uv, color: col(i, o) });
                    }
                }
                let n = rs.len() as u32;
                for c in 0..us.len() as u32 - 1 {
                    for r in 0..n - 1 {
                        let (a0, b0) = (c * n + r, (c + 1) * n + r);
                        m.add_triangle(a0, b0, b0 + 1);
                        m.add_triangle(a0, b0 + 1, a0 + 1);
                    }
                }
                Shape::mesh(m)
            };
            let all = 0..=rows.len() - 1;
            match (flat, art.frost) {
                // (no cover: its colours, softer and lighter down the glass)
                (true, _) => {
                    pl.add(face(tex, all, &|i, o| flat_col(glass.at[i].0, (glass.at[i].1 + hh) / ch, glass.dark[i], glass.come[i]).gamma_multiply(o)));
                }
                (false, None) => {
                    pl.add(face(tex, all, &|i, o| tinted(glass.dark[i], o)));
                }
                // (the sharp picture, then each copy over the rows where it's seen — in its middle or, higher, at its sides —
                // and one more each way)
                (false, Some(fr)) => {
                    for (q, tex) in std::iter::once(tex).chain(fr).enumerate() {
                        if let Some((j0, j1)) = glass.seen[q] {
                            pl.add(face(tex, j0..=j1, &|i, o| tinted(glass.dark[i], opacity(&glass.share[i], q, o))));
                        }
                    }
                }
            }
            // (no cover: its icon, in the mood's colour, in its upper middle)
            if let Some(ic) = art.icon {
                let at = k(0., -0.12 * ch);
                let sz = 0.3 * cw * (at.distance(k(0., 0.12 * ch)) / (0.24 * ch));
                self.icons.paint_w(&pl, ic, at, sz, fade(th.a, a * dim * side(at.x)), 1.3);
            }
            // its thin border, all round, a near-black grey, at the user's word ("a small border too like blackish gray one
            // like a thin border"): on its outline in perspective, round its corners (drawn smooth: the strips' own edge is
            // a hard one); 1.5 px on a big card
            let mut edge: Vec<Pos2> = us.iter().map(|&(u, top)| k(u, -hh + top)).collect();
            edge.extend(us.iter().rev().map(|&(u, top)| k(u, hh - top)));
            let bw = if cw >= 160. { 1.5 } else { 1. };
            pl.add(Shape::closed_line(edge, Stroke::new(bw, Color32::from_rgba_unmultiplied(36, 36, 40, 235).gamma_multiply(a * out))));
            // its name and what it is, at its foot on the left — on the card's own face (turned with it); at rest in the
            // middle, on whole pixels
            let x0 = -hw + inset;
            let cols = [Color32::WHITE.gamma_multiply(a * dim), Color32::from_white_alpha(190).gamma_multiply(a * dim)];
            // (a soft shadow under them, a pixel and two down, faint: they read on a light cover's glass too)
            let shade = [Color32::from_black_alpha(70).gamma_multiply(a), Color32::from_black_alpha(30).gamma_multiply(a)];
            if d.abs() < 1e-3 {
                let o = k(0., 0.) - mid;
                let at = |x: f32, y: f32| {
                    let q = mid + o + vec2(x, y);
                    pos2((q.x * ppp).round() / ppp, (q.y * ppp).round() / ppp)
                };
                for (dy, sh) in [(1., shade[0]), (2., shade[1])] {
                    pl.galley_with_override_text_color(at(x0, y1 + dy / ppp), g1.clone(), sh);
                    pl.galley_with_override_text_color(at(x0, y2 + dy / ppp), g2.clone(), sh);
                }
                pl.galley_with_override_text_color(at(x0, y1), g1, cols[0]);
                pl.galley_with_override_text_color(at(x0, y2), g2, cols[1]);
            } else {
                let (s1, s2) = (shade[0], shade[1]);
                for (g, y, col) in [(&g1, y1 + 1. / ppp, s1), (&g2, y2 + 1. / ppp, s1), (&g1, y1 + 2. / ppp, s2), (&g2, y2 + 2. / ppp, s2), (&g1, y1, cols[0]), (&g2, y2, cols[1])] {
                    let mut tm = Mesh::default();
                    for row in &g.rows {
                        let base = tm.vertices.len() as u32;
                        tm.indices.extend(row.visuals.mesh.indices.iter().map(|ix| ix + base));
                        tm.vertices.extend(row.visuals.mesh.vertices.iter().map(|vx| {
                            let p = row.pos + vx.pos.to_vec2();
                            let pos = k(x0 + p.x, y + p.y);
                            Vertex { pos, uv: (vx.uv.to_vec2() * uvk).to_pos2(), color: col.gamma_multiply(side(pos.x)) } // (white words: a colour emoji keeps its own)
                        }));
                    }
                    pl.add(Shape::mesh(tm));
                }
            }
        }

        // ---------- a press: on the middle card, what a card on home does; on another, that one to the middle ----------
        let over = pointer.filter(|_| r.hovered()).and_then(|p| quads.iter().rev().find(|q| inside(&q.2, p)).map(|q| (q.0, q.1)));
        if over.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let front = order.last().map(|o| o.0);
        if r.clicked() {
            r.request_focus();
            if let Some((i, d)) = over {
                if d.abs() < 0.5 {
                    acts.push(cards[i].act.clone());
                } else {
                    let to = s.to + d.round();
                    let mut s2 = s;
                    s2.to = if round { to } else { (i as f32).clamp(0., (n - 1) as f32) };
                    s2.last = now;
                    if !motion {
                        (s2.pos, s2.vel, s2.faded) = (s2.to, 0., now);
                    }
                    ctx.data_mut(|dd| dd.insert_temp(key, s2));
                }
            }
        }
        crate::ui::keyring(ui, &r, front.map_or("", |i| cards[i].name.as_str()));
        // (no arrows at its sides, at the user's word ("for these remove the arrows the left and right ones", 15 Dec): the
        // wheel, a drag, the keys and a press on a side card move it)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_step_back_evenly_on_both_sides() {
        assert_eq!(place(0.), (0., 0., -0.));
        let (x1, z1, t1) = place(1.);
        let (xm, zm, tm) = place(-1.);
        assert!((x1 + xm).abs() < 1e-6 && (z1 - zm).abs() < 1e-6 && (t1 + tm).abs() < 1e-6, "mirrored");
        assert!(t1 < 0. && (t1.abs() - TURN).abs() < 1e-6, "the right one turned away");
        let (x2, z2, t2) = place(2.);
        assert!(x2 > x1 && z2 > z1 && t2 == t1, "further out: further along, further back, turned no more");
        // (a glide moves every card smoothly: no jump between two nearby places)
        for k in 0..400 {
            let d = -2. + k as f32 * 0.01;
            let (a, b) = (place(d), place(d + 0.01));
            assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01 && (a.2 - b.2).abs() < 0.01);
        }
    }

    #[test]
    fn the_second_ones_fit_in_two_and_a_half_widths() {
        let r = reach(2.);
        assert!(r > reach(1.) && r > 1. && r < 1.3, "{r}");
        assert!((reach(2.) - reach(-2.)).abs() < 1e-6);
    }

    #[test]
    fn going_round_keeps_each_card_once() {
        // (ten cards, the third in the middle: two to its left, the rest to its right and round)
        let d: Vec<f32> = (0..10).map(|i| rel(i, 2., 10, true)).collect();
        assert_eq!(d, vec![-2., -1., 0., 1., 2., 3., 4., -5., -4., -3.]);
        assert_eq!(rel(0, 9.5, 10, true), 0.5, "past the last: the first comes next");
        assert_eq!(rel(1, 0., 2, false), 1., "two: straight along");
        // (the far side of the ring unseen, where a card goes from one end to the other)
        assert_eq!(seen(-5., 10, true), 0.);
        assert_eq!(seen(2., 10, true), 1.);
        assert_eq!(seen(1., 3, true), 1., "three: all of them");
        assert_eq!(seen(-2., 4, true), 0., "four: the one across from the middle hidden");
    }

    #[test]
    fn pulled_past_an_end_it_gives_less_and_wobbles_back() {
        // (the rubber band: smooth from nothing, always giving a little more, never past its 0.42)
        assert_eq!(rubber(0.), 0.);
        let mut last = 0.;
        for k in 1..200 {
            let v = rubber(k as f32 * 0.05);
            assert!(v > last && v < 0.42, "{k} {v}");
            last = v;
        }
        assert!((rubber(-1.) + rubber(1.)).abs() < 1e-6 && (rubber(0.01) - 0.01).abs() < 0.001);
        // (the jelly: let go, a little past and back, then still — at any frame's length)
        for dt in [1. / 60., 1. / 144., 1. / 24.] {
            let (mut x, mut v, mut past, mut t) = (0.3f32, 0f32, 0f32, 0.);
            while (x, v) != (0., 0.) && t < 3. {
                (x, v) = jelly(x, v, 0., dt);
                past = past.min(x);
                t += dt;
            }
            assert!(t < 2. && past < -0.02 && past > -0.15, "{dt}: settled in {t} s, past by {past}");
        }
    }

    #[test]
    fn the_spring_settles_softly_never_past() {
        let (mut x, mut v) = (0., 0.);
        let mut most = 0f32;
        for f in 0..90 {
            (x, v) = spring(x, v, 1., 1. / 60.);
            most = most.max(x);
            if f == 35 {
                assert!(x > 0.97, "nearly there in .6 s: {x}");
            }
        }
        assert!(most <= 1. && x == 1. && v == 0., "never past, then exactly there (in 1.5 s)");
        // (a slow frame: the same way, not a jump past)
        let (x2, _) = spring(0., 0., 1., 0.1);
        assert!(x2 > 0. && x2 < 1.);
    }

    #[test]
    fn a_press_finds_its_card() {
        let q = [pos2(0., 0.), pos2(10., 1.), pos2(10., 19.), pos2(0., 20.)];
        assert!(inside(&q, pos2(5., 10.)));
        assert!(!inside(&q, pos2(11., 10.)) && !inside(&q, pos2(5., 0.2)));
    }
}
