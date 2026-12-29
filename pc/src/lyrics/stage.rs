// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The lyrics' stage, drawn as the page draws it by default (index.html: the .deck's .prev, .cur and .next sized by
// fitText, the intro's record sliding out of its sleeve, the song map, the sheet of words not timed to the song, a
// message), to its CSS: sizes, faces, dimming, entrances. How the sung line looks is one of a table (LOOKS), so the
// page's other looks can join it, a function each. Nothing here asks anyone anything.
use super::timing::Deck;
use super::Lyr;
use crate::model::Track;
use crate::ui::{self, fade, lbl, mix, txt, Fam, Th, Txt};
use eframe::egui::emath::{Rot2, TSTransform};
use eframe::egui::epaint::{Mesh, Shadow, TextShape, Vertex};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Galley, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureId, Vec2};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;
pub mod under; // (the sung line's translation and backing vocals)

/// What the stage is drawn with, this frame.
pub struct Stage {
    pub p: Painter,
    pub th: Th,
    pub win: Vec2,  // (the window: the page's vw and vh)
    pub room: Rect, // (the lyrics' own: the stage, less the song map's column — a phone's as it was when the line came in, whatever its controls do since)
    pub now: Rect,  // (… and as it is this moment)
    pub least: Vec2, // (… and how large while the controls are there: what isn't a line of the song is made for that)
    pub ls: f32,    // (Settings › Lyrics size)
    pub al: f32,    // (Settings › Lyrics alignment: 0 left, .5 center, 1 right)
    pub t: f64,     // (the song's clock, with the bar's Sync)
    pub since: f32, // (how long what's on it has been there: its entrance)
    pub near: f32,  // (how much is there of the lines beside the sung one: 0, that alone — ui::low, a phone sideways)
    pub kit: f32,   // (… in the kit's looks (anim.rs): only Horizontal layout's Classic takes theirs away)
}

impl Stage {
    /// The same in another room.
    pub fn at(&self, room: Rect) -> Stage {
        Stage { room, p: self.p.clone(), ..*self }
    }
    /// The room for what stays longer than a line does: as large as while the controls are there, in the middle of the one
    /// there is now.
    pub fn middle(&self) -> Rect {
        if self.now.size() == self.least { self.now } else { Rect::from_center_size(self.now.center(), self.least) }
    }
    /// What's drawn since `from`, for a room larger than there is now (a phone's controls coming back while the line being
    /// sung was made for the whole screen), taken into the one there is as it is: `k` its size, its rows and breaks kept —
    /// about the lyrics' own side, or the room's middle.
    pub fn into_now(&self, from: usize, k: f32, middle: bool) {
        let x = if middle { self.room.center().x } else { self.room.left() + self.room.width().min(1500.) * self.al };
        let tf = TSTransform::new(vec2(x, self.now.center().y) - k * vec2(x, self.room.center().y), k);
        self.p.ctx().graphics_mut(|g| {
            let list = g.entry(self.p.layer_id());
            for i in from..list.next_idx().0 {
                list.mutate_shape(egui::layers::ShapeIdx(i), |s| s.transform(tf));
            }
        });
    }
}

/// Customize › Lyrics (knobs/lyrics.rs) as it's in force while the stage is drawn: today's look till picked. Kept for
/// the frame by lyrics.rs (set_lk), read where each number is used — the kit's words and glows reach every look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lk {
    pub prev: bool,            // (Lines around the sung one: the line before shown)
    pub next: bool,            // (… the line after)
    pub accent: bool,          // (Bigger accent word)
    pub caps: Option<bool>,    // (Lyrics capitals: none as the look has it; all capitals; none)
    pub dim: Option<f32>,      // (Words still to sing: how bright; none, each look's own)
    pub dimc: Option<Color32>, // (… your own colour for them)
    pub lift: f32,             // (Sung word lift: 1 Small, 0 Off, 2 Big)
    pub glow: f32,             // (Lyrics glow: 1 Full, .5 Soft, 0 Off)
    pub edge: f32,             // (Sweep edge: the soft edge's share of a word)
    pub rise: f32,             // (Word entrance: how far a word rises and how blurred it comes in)
}

/// Today's look.
pub const TODAY: Lk = Lk { prev: true, next: true, accent: true, caps: None, dim: None, dimc: None, lift: 1., glow: 1., edge: 0.18, rise: 1. };

impl Lk {
    /// From Customize › Lyrics' values by their rows' names (`v`), and your own colour for words still to sing
    /// (`come`) while it's picked.
    pub fn of(v: impl Fn(&str) -> String, come: Option<Color32>) -> Lk {
        let around = v("Lines around the sung one");
        let dim = v("Words still to sing").parse::<f32>().ok().filter(|k| *k != 20.).map(|k| k / 100.); // (20: each look's own)
        Lk {
            prev: around != "Next only" && around != "None",
            next: around != "Previous only" && around != "None",
            accent: v("Bigger accent word") != "Off",
            caps: match v("Lyrics capitals").as_str() {
                "Always" => Some(true),
                "Never" => Some(false),
                _ => None,
            },
            dim,
            dimc: come,
            lift: match v("Sung word lift").as_str() {
                "Off" => 0.,
                "Big" => 2.,
                _ => 1.,
            },
            glow: match v("Lyrics glow").as_str() {
                "Soft" => 0.5,
                "Off" => 0.,
                _ => 1.,
            },
            edge: match v("Sweep edge").as_str() {
                "Sharp" => 0.04,
                "Very soft" => 0.36,
                _ => 0.18,
            },
            rise: match v("Word entrance").as_str() {
                "Gentle" => 0.5,
                "Strong" => 1.6,
                _ => 1.,
            },
        }
    }

    /// A word's sweep at `prog` (0…1): lit up to the first, dim from the second, shares of its box — the soft edge
    /// between (today's 18 % with today's very numbers).
    pub fn sweep(&self, prog: f32) -> (f32, f32) {
        let (span, e) = if self.edge == 0.18 { (1.18, 0.18) } else { (1. + self.edge, self.edge) };
        (prog * span - e, prog * span)
    }

    /// What lays a line out afresh when it changes (the looks keep their layouts: anim.rs).
    pub fn lay(&self) -> (bool, bool, bool, Option<bool>) {
        (self.prev, self.next, self.accent, self.caps)
    }

    /// The tests' log.
    pub fn log(&self) -> String {
        let caps = self.caps.map_or("look", |u| if u { "always" } else { "never" });
        let dim = self.dim.map_or("own".to_string(), |k| format!("{:.0}%", k * 100.));
        let dimc = self.dimc.map_or("same".to_string(), |c| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()));
        format!("prev {} | next {} | accent {} | caps {caps} | come {dim} {dimc} | lift {} | glow {} | edge {} | rise {}", self.prev, self.next, self.accent, self.lift, self.glow, self.edge, self.rise)
    }
}

thread_local! {
    static LK: std::cell::Cell<Lk> = const { std::cell::Cell::new(TODAY) };
}

/// Customize › Lyrics now.
pub fn lk() -> Lk {
    LK.with(|c| c.get())
}

/// … kept for this frame's stage (lyrics.rs).
pub fn set_lk(k: Lk) {
    LK.with(|c| c.set(k));
}

/// Words still to sing in the colour a look gives them (`c`), unless Customize › Lyrics says how bright they are or picks
/// your own colour for them: `c` itself while neither is picked.
pub fn come(c: Color32) -> Color32 {
    let k = lk();
    if k.dim.is_none() && k.dimc.is_none() {
        return c;
    }
    let a = c.a() as f32 / 255.;
    let un = |x: u8| if a > 0. { (x as f32 / a).round().min(255.) as u8 } else { 0 }; // (its colour, not premultiplied)
    fade(k.dimc.unwrap_or_else(|| Color32::from_rgb(un(c.r()), un(c.g()), un(c.b()))), k.dim.unwrap_or(a))
}

/// Lyric words in capitals as Customize › Lyrics says (as the look has them till picked).
pub fn caps(t: Txt) -> Txt {
    match lk().caps {
        Some(up) => Txt { up, ..t },
        None => t,
    }
}

/// How much wider than its widest word a line is fitted to: room for the sung word's lift and glow (Big lifts more).
pub fn spare() -> f32 {
    1.06 + 0.04 * (lk().lift - 1.).max(0.)
}

/// The sung word's glow: rings of copies round it, how far out (in ems) and how strong each.
const RINGS: [(f32, f32); 4] = [(0.04, 0.005), (0.09, 0.011), (0.15, 0.009), (0.22, 0.010)];

/// A look of the sung line and the two beside it (the page's LANIMS, Settings › Lyrics animation).
pub type Look = fn(&Stage, &Deck);

/// The looks, by name: the page's own (Classic) is built; the others join it here.
pub const LOOKS: &[(&str, Look)] = &[("Classic", classic)];

/// The page's cubic-bezier(x1, y1, x2, y2) at x (0…1).
pub fn bez(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    let at = |a: f32, b: f32, s: f32| 3. * a * s * (1. - s) * (1. - s) + 3. * b * s * s * (1. - s) + s * s * s;
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let m = (lo + hi) * 0.5;
        if at(x1, x2, m) < x {
            lo = m;
        } else {
            hi = m;
        }
    }
    at(y1, y2, (lo + hi) * 0.5)
}

// the page's plain "ease", and its fade (from below, see-through)
fn ease(x: f32) -> f32 {
    bez(0.25, 0.1, 0.25, 1., x)
}

fn faded(p: &Painter, k: f32) -> Painter {
    let mut q = p.clone();
    q.multiply_opacity(k.clamp(0., 1.));
    q
}

// The page's filter: blur(b px), as a thing comes in (its pop and rise keyframes): what `draw` paints at an offset — the
// sharp copy fading as faint ones in two rings round it, about as wide as the blur spreads, take its place
fn soft(p: &Painter, b: f32, draw: impl Fn(&Painter, Vec2)) {
    let m = (b / 4.).clamp(0., 1.);
    if m < 0.06 || crate::smooth::software() {
        return draw(p, Vec2::ZERO); // (software graphics: drawn once, sharp — smooth::software)
    }
    draw(&faded(p, 1. - m), Vec2::ZERO);
    let q = faded(p, m / 10.);
    for j in 0..12 {
        let (a, r) = if j < 6 { (j as f32 * TAU / 6., 0.7) } else { ((j as f32 + 0.5) * TAU / 6., 1.6) };
        draw(&q, vec2(a.cos(), a.sin()) * r * b);
    }
}

fn align2(al: f32) -> Align2 {
    if al < 0.25 {
        Align2::LEFT_CENTER
    } else if al < 0.75 {
        Align2::CENTER_CENTER
    } else {
        Align2::RIGHT_CENTER
    }
}

// where a galley's first row has its baseline, from its top
fn baseline(g: &Galley) -> f32 {
    g.rows.first().map_or(g.size().y * 0.8, |r| r.pos.y + r.glyphs.first().map_or(g.size().y * 0.8, |x| x.pos.y))
}

/// The page's fitText: as large as fits, up to `max` — no taller than `max_h`, the widest word (with `k` to spare for
/// the sung word's lift and glow) no wider than `w`. One look at the largest, a close guess from it, then small steps.
pub fn fit(max: f32, w: f32, max_h: f32, k: f32, wide: impl Fn(f32) -> f32, tall: impl Fn(f32) -> f32) -> f32 {
    let fits = |px: f32| tall(px) <= max_h && wide(px) * k <= w + 1.;
    if fits(max) {
        return max;
    }
    let mut px = (max * w / (wide(max) * k).max(1.)).min(max * (max_h / tall(max).max(1.)).sqrt()).max(6.);
    if fits(px) {
        for _ in 0..6 {
            if px * 1.04 > max || !fits(px * 1.04) {
                break;
            }
            px *= 1.04;
        }
    } else {
        loop {
            px *= 0.96;
            if px <= 6. || fits(px) {
                break;
            }
        }
    }
    px
}

// a line beside the sung one: on one row, cut short with "…", aligned as the lyrics are; its middle at y
fn beside(s: &Stage, q: &Painter, t: Txt, y: f32, w: f32, al: f32) {
    if !t.s.trim().is_empty() && s.near > 0. {
        t.max(w).paint(&faded(q, s.near), pos2(s.room.left() + w * al, y), align2(al));
    }
}

/// The page's own look (Classic): the line before, small, italic and dim, rising in; the sung line as large as fits,
/// its longest word set apart in the italic serif and the accent, its words popping in one after another and each lit
/// as it's sung; the line after, small and quiet.
fn classic(s: &Stage, d: &Deck) {
    let (p, th, vw, vh) = (&s.p, s.th, s.win.x, s.win.y);
    let w = s.room.width().min(1500.);
    let near = s.near; // (a phone sideways: the sung line alone)
    let (sp, sn) = if near <= 0. { (0., 0.) } else { ((0.024 * vw).clamp(18., 32.) * s.ls, (0.024 * vw).clamp(16., 34.) * s.ls) };
    let kn = lk(); // (Customize › Lyrics)
    let face = |i: usize, px: f32| caps(if d.accent == Some(i) { txt(&d.words[i], px * 1.12, Fam::Lyr(2), th.ink).ls(-0.01) } else { txt(&d.words[i], px, Fam::Lyr(0), th.ink).ls(0.012).up() });
    // (its words measured once, at 100 px; between them the face's space, its spacing and the page's .04em more)
    let w100: Vec<f32> = (0..d.words.len()).map(|i| face(i, 100.).width(p)).collect();
    let poster = |x: &str| txt(x, 100., Fam::Lyr(0), th.ink).ls(0.012).width(p);
    let gap = (poster("A A") - poster("AA")) / 100. + 0.04 + crate::fonts::now().ws;
    let all = d.words.concat();
    let (lh, rtl) = (crate::fonts::cur_lh(&all), crate::fonts::rtl(&all)); // (a row's height in ems — the pair's, more for a taller script —; read right to left)
    let rows = |px: f32| {
        let mut out: Vec<(usize, usize, f32)> = Vec::new(); // (its first word, past its last, how wide)
        for (i, ww) in w100.iter().map(|x| x * px / 100.).enumerate() {
            match out.last_mut() {
                Some(r) if r.2 + gap * px + ww <= w => {
                    r.1 = i + 1;
                    r.2 += gap * px + ww;
                }
                _ => out.push((i, i + 1, ww)),
            }
        }
        out
    };
    let phone = vw <= 720.;
    let max = (vh * if phone { 0.095 } else { 0.15 }).min(if phone { 80. } else { 150. }) * s.ls;
    let widest = w100.iter().fold(0f32, |a, b| a.max(*b)) / 100.;
    let px = fit(max, w, s.room.height() * if vh <= 400. { 0.92 } else { egui::lerp(0.92..=0.58, near) }, spare(), |px| widest * px, |px| rows(px).len() as f32 * lh * px);
    let lines = rows(px);
    let (mb, mt) = (0.018 * vh, 0.034 * vh);
    let (over, after) = (near * (1.1 * sp + mb), near * (mt + 1.1 * sn));
    let top = s.room.center().y - (over + lines.len() as f32 * lh * px + after) * 0.5;
    let below = under::rows(s, px, sn, w); // (its backing vocals and translation, when shown: the deck taller by them)
    let top = top - 0.5 * below.h;

    // the line before (.45 s up from below)
    let e = bez(0.16, 1., 0.3, 1., s.since / 0.45);
    let cur = top + over;
    beside(s, &faded(p, 0.45 * e), caps(txt(&d.prev, sp, Fam::Lyr(2), th.ink)), cur - mb - 0.55 * sp + (1. - e) * 1.32 * sp, w, s.al);

    // the sung line: each row's words on its baseline, the row aligned as the lyrics are
    let probe = txt("A", px, Fam::Lyr(0), th.ink).galley(p);
    let base = (lh * px - probe.size().y) * 0.5 + baseline(&probe);
    for (r, &(from, to, rw)) in lines.iter().enumerate() {
        let mut x = s.room.left() + (w - rw) * s.al;
        for k in from..to {
            let i = if rtl { from + to - 1 - k } else { k }; // (right to left: the row's last word leftmost)
            let g = face(i, px).galley(p);
            let em = d.accent == Some(i);
            let (lit, dim) = if em || d.rest { (th.a, fade(th.a, if em { 0.26 } else { 0.22 })) } else { (th.ink, fade(th.ink, 0.2)) };
            let colors = (lit, come(crate::fonts::to_come(lit, dim, 0.3))); // (a colour face's: 30 %, the page's mask)
            let (t0, t1) = d.times.get(i).copied().unwrap_or((f64::INFINITY, f64::INFINITY));
            let prog = ((s.t - t0) / (t1 - t0).max(0.05)).clamp(0., 1.) as f32;
            // (the word being sung: in and out with the page's springy .3 s)
            let on = |at: f64| if crate::cursor::motion() { bez(0.3, 1.6, 0.5, 1., ((s.t - at) / 0.3) as f32) } else { (s.t >= at) as u8 as f32 };
            let now = if d.rest { 0. } else { on(t0) - on(t1) };
            // (still at its sung size: laid out at that size — the small one stretched 4 % was soft at every edge)
            let big = ((now - 1.).abs() < 1e-4).then(|| face(i, px * (1. + 0.04 * kn.lift)).galley(p));
            // (each word popping in, 18 ms after the one before: .4 s, from a little below and blurred 4 px — as far and
            // as blurred as Word entrance says, its time kept)
            let e = bez(0.2, 0.9, 0.3, 1., (s.since - i as f32 * 0.018) / 0.4);
            let at = pos2(x, cur + r as f32 * lh * px + base - baseline(&g) + (1. - e) * 0.306 * px * kn.rise);
            soft(&faded(p, e), 4. * (1. - e) * kn.rise, |q, off| word(q, &g, big.as_ref(), at + off, if em { 1.12 * px } else { px }, prog, now, colors, th.a));
            x += g.size().x + gap * px;
        }
    }
    under::draw(s, &below, cur + lines.len() as f32 * lh * px, sn, w);
    let cur = cur + below.h; // (the line after under them)

    // the line after (.5 s, from .1 s)
    let e = ease((s.since - 0.1) / 0.5);
    let y = cur + lines.len() as f32 * lh * px + mt + 0.55 * sn + (1. - e) * 0.33 * sn;
    beside(s, &faded(p, e), caps(txt(&d.next, sn, Fam::Lyr(0), th.ink(0.4)).ls(0.04).up().ws(crate::fonts::now().ws)), y, w, s.al);
}

// A word of the sung line at `at`: lit up to where it's sung (prog — a soft edge sweeping across it, as the page's
// gradient over the word's box, padded .14em at its sides), the one being sung (now, eased) a little larger and lifted,
// glowing in the accent `a`. em: its size; big: the word laid out at its sung size, drawn as it is (still at it).
#[allow(clippy::too_many_arguments)]
fn word(p: &Painter, g: &Arc<Galley>, big: Option<&Arc<Galley>>, at: Pos2, em: f32, prog: f32, now: f32, (lit, dim): (Color32, Color32), a: Color32) {
    let glow = fade(a, 0.55);
    let r = Rect::from_min_size(at, g.size());
    let c = r.center().to_vec2();
    let k = lk(); // (Customize › Lyrics: how far it lifts, its glow, its sweep's edge)
    let sc = 1. + 0.04 * now * k.lift;
    let tf = TSTransform::from_translation(c + vec2(0., -0.05 * em * now * k.lift)) * TSTransform::from_scaling(sc) * TSTransform::from_translation(-c);
    let shape = |col: Color32, off: Vec2| {
        if let Some(b) = big {
            return TextShape::new(tf * r.center() - b.size() * 0.5 + off, b.clone(), col).with_override_text_color(col);
        }
        let mut s = TextShape::new(at + off, g.clone(), col).with_override_text_color(col);
        if now != 0. {
            s.transform(tf);
        }
        s
    };
    let soft = crate::smooth::software(); // (software graphics: no glow copies, the colour change in fewer steps)
    // (lit up to a, dim from b — the edge between: 18 % of the box, as Sweep edge has it)
    let clip = p.clip_rect();
    let pad = crate::fonts::pad(); // (a script face's .32em: room for its swashes)
    let x = |f: f32| c.x + (r.left() - pad * em + (r.width() + 2. * pad * em) * f - c.x) * sc;
    let (xa, xb) = if prog <= 0. {
        (clip.left(), clip.left())
    } else if prog >= 1. {
        (clip.right(), clip.right())
    } else {
        let (a, b) = k.sweep(prog);
        (x(a), x(b))
    };
    // (a lit pair's — Neon, Disco, Marquee, Laser: lit tubes —: every word alight, the page's .1em of the accent, as strong
    // as its ink there; the one being sung full, and a wide one round it, the page's .4em, in place of the glow below)
    if crate::fonts::now().glow && k.glow > 0. {
        // (not begun, or over: all of it — its edge then is the window's, and none wide)
        let dimmed = |x: f32| if prog <= 0. { 1. } else if prog >= 1. { 0. } else { ((c.x + (at.x + x - c.x) * sc - xa) / (xb - xa)).clamp(0., 1.) };
        let ink = |x: f32| (lit.a() as f32 + (dim.a() as f32 - lit.a() as f32) * dimmed(x)) / 255.;
        let (at, on) = (|q: Pos2| tf * (at + q.to_vec2()), now.clamp(0., 1.));
        if on > 0. {
            crate::letters::lit(p, g, true, &at, &|x| fade(a, super::anim::WIDE * on * k.glow * ink(x)));
        }
        crate::letters::lit(p, g, false, &at, &|x| fade(a, (0.7 + 0.3 * on) * k.glow * ink(x)));
    }
    // (its glow: the page's drop-shadow, a blur .22em wide of the accent at 55 % — copies of the word in four rings of
    // sixteen round it, the nearer the stronger, each so faint they melt into one haze: eight copies at two
    // distances showed as outlines round big letters, the word looking smudged. Under what's still to be sung, a fifth
    // as strong — the page's shadow follows the dim part's 20 % ink; a colour face's 30 %: its mask dims the shadow too —
    // so a letter not yet sung isn't muddied by it)
    // ponytail: a colour face's copies keep their own colours (epaint draws a colour letter so), a haze of the face's
    // colours where the page's drop-shadow is the accent's; a copy of the face with its colour table set aside would fix it
    let dk = if crate::fonts::colr() { 0.3 } else { 0.2 };
    // (Lyrics glow: Soft half as strong — every other copy, each as strong as Full's: a copy's own strength halved was
    // rounded away in 8-bit colour but for the accent's blue, the haze turning blue —, Off none)
    let gk = k.glow;
    if now > 0.02 && !soft && gk > 0. && !crate::fonts::now().glow {
        let glow_in = |a: f32, b: f32, k: f32| {
            if b <= a {
                return;
            }
            let pc = p.with_clip_rect(Rect::from_x_y_ranges(a..=b, clip.y_range()));
            for (ring, (rad, w)) in RINGS.into_iter().enumerate() {
                for j in 0..16 {
                    if gk < 1. && (j + ring) % 2 == 1 {
                        continue;
                    }
                    let t = (j as f32 + 0.5 * (ring % 2) as f32) * TAU / 16.;
                    pc.add(shape(fade(glow, w * k * now.min(1.)), vec2(t.cos(), t.sin()) * rad * em));
                }
            }
        };
        glow_in(clip.left(), xa, 1.);
        for k in 0..4 {
            let (u, v) = (xa + (xb - xa) * k as f32 / 4., xa + (xb - xa) * (k + 1) as f32 / 4.);
            glow_in(u, v, 1. - (1. - dk) * (k as f32 + 0.5) / 4.);
        }
        glow_in(xb, clip.right(), dk);
    }
    if prog <= 0. || prog >= 1. {
        p.add(shape(if prog <= 0. { dim } else { lit }, Vec2::ZERO));
        return;
    }
    let band = |a: f32, b: f32, col: Color32| {
        if b > a {
            p.with_clip_rect(Rect::from_x_y_ranges(a..=b, clip.y_range())).add(shape(col, Vec2::ZERO));
        }
    };
    band(clip.left(), xa, lit);
    // (in steps of a pixel and a half or less, so big letters show no stripes)
    let n = if soft { 4 } else { ((xb - xa) / 1.5).clamp(16., 64.) as usize };
    for k in 0..n {
        let (u, v) = (xa + (xb - xa) * k as f32 / n as f32, xa + (xb - xa) * (k + 1) as f32 / n as f32);
        band(u, v, mix(lit, dim, (k as f32 + 0.5) / n as f32));
    }
    band(xb, clip.right(), dim);
}

// the line after the sung one (and the first one, under the intro): small poster capitals, quiet, fading in
fn next(s: &Stage, text: &str, y: f32, w: f32, al: f32) {
    let sn = (0.024 * s.win.x).clamp(16., 34.) * s.ls;
    let e = ease((s.since - 0.1) / 0.5);
    beside(s, &faded(&s.p, e), caps(txt(text, sn, Fam::Lyr(0), s.th.ink(0.4)).ls(0.04).up().ws(crate::fonts::now().ws)), y + 0.55 * sn + (1. - e) * 0.33 * sn, w, al);
}

// the record's sheen (the page's conic gradient from 30°: two soft highlights across it)
fn sheen(p: &Painter, c: Pos2, r: f32) {
    const N: usize = 72;
    let al = |f: f32| if f < 0.12 { 1. - f / 0.12 } else if f < 0.5 { (f - 0.12) / 0.38 } else if f < 0.62 { 1. - (f - 0.5) / 0.12 } else { 0. };
    let at = |f: f32| c + Rot2::from_angle((30f32 - 90.).to_radians() + f * TAU) * vec2(r, 0.);
    let col = |f: f32| Color32::from_white_alpha((al(f) * 0.12 * 255.) as u8);
    let mut m = Mesh::default();
    for i in 0..N {
        let (f0, f1) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
        let k = m.vertices.len() as u32;
        m.colored_vertex(c, col((f0 + f1) * 0.5));
        m.colored_vertex(at(f0), col(f0));
        m.colored_vertex(at(f1), col(f1));
        m.add_triangle(k, k + 1, k + 2);
    }
    p.add(Shape::mesh(m));
}

// the intro's record: out of its sleeve to its right (.9 s, from .15 s), its grooves, its sheen, its label the cover.
// `c`: the sleeve's middle, `sz` its size; `turn`: the label's
fn record(s: &Stage, art: Option<(TextureId, Rect)>, c: Pos2, sz: f32, turn: f32) {
    let (p, th) = (&s.p, s.th);
    let dr = 0.46 * sz;
    let dc = c + vec2(bez(0.2, 0.8, 0.2, 1., (s.since - 0.15) / 0.9) * 1.4 * dr, 0.);
    let disc = Rect::from_center_size(dc, Vec2::splat(2. * dr));
    p.add(Shadow { offset: [0, 20], blur: 50, spread: 0, color: Color32::from_black_alpha(128) }.as_shape(disc, dr));
    p.add(Shadow { offset: [0, 0], blur: 30, spread: 0, color: fade(th.a, 0.18) }.as_shape(disc, dr));
    p.circle_filled(dc, dr, ui::rgb(0x141111));
    let mut groove = 2.5;
    while groove < dr {
        p.circle_stroke(dc, groove, Stroke::new(1., ui::rgb(0x221d1d)));
        groove += 3.;
    }
    sheen(p, dc, dr);
    p.circle_stroke(dc, 0.456 * dr, Stroke::new(0.02 * dr, Color32::from_white_alpha(20)));
    p.circle_stroke(dc, dr - 0.5, Stroke::new(1., Color32::from_white_alpha(31)));
    let lr = 0.34 * dr;
    match art {
        Some((tex, uv)) => {
            if crate::smooth::seen(tex) < 1. {
                p.circle_filled(dc, lr, th.a); // (under a cover just come, fading in: smooth.rs)
            }
            ui::disc(p, dc, Some((tex, uv, turn, lr)), &[(0., Color32::WHITE), (lr - 0.5, Color32::WHITE), (lr + 0.5, Color32::TRANSPARENT)])
        }
        None => {
            p.circle_filled(dc, lr, th.a);
        }
    }
    p.circle_filled(dc, 0.034 * dr, th.bg);

    // the sleeve over it: the cover, a little turned, rising in (.9 s)
    let e = bez(0.16, 1., 0.3, 1., s.since / 0.9);
    let q = faded(p, e);
    let cc = c + vec2(0., (1. - e) * 0.75 * sz);
    q.add(Shadow { offset: [0, 30], blur: 70, spread: 0, color: Color32::from_black_alpha(153) }.as_shape(Rect::from_center_size(cc, Vec2::splat(sz)), 4.));
    let turned = Rot2::from_angle((7. - 10. * e).to_radians());
    let corner = |u: f32, v: f32| cc + turned * vec2(u - 0.5, v - 0.5) * sz;
    // (from the cover's copy nearest its size; its edges smoothed over a pixel — turned, they were steps: half a pixel in
    // from each side, then clear half a pixel out)
    let mut m = art.map_or_else(Mesh::default, |a| Mesh::with_texture(crate::screen::level(p, a.0, a.1, sz)));
    let half = 0.5 / (sz * p.pixels_per_point()).max(1.);
    for (o, k) in [(-half, 1.), (half, 0.)] {
        for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
            let (u, v) = (u + if u < 0.5 { -o } else { o }, v + if v < 0.5 { -o } else { o });
            match art {
                Some((_, uv)) => m.vertices.push(Vertex { pos: corner(u, v), uv: pos2(uv.min.x + u.clamp(0., 1.) * uv.width(), uv.min.y + v.clamp(0., 1.) * uv.height()), color: fade(Color32::WHITE, k) }),
                None => m.colored_vertex(corner(u, v), fade(mix(th.a, th.b, (u + v) * 0.5), k)),
            }
        }
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.add_triangle(i, 4 + i, 4 + j);
        m.add_triangle(i, 4 + j, j);
    }
    soft(&q, 12. * (1. - e), |q, off| {
        let mut m = m.clone();
        m.translate(off);
        q.add(Shape::mesh(m));
    });
    q.add(Shape::closed_line(vec![corner(0., 0.), corner(1., 0.), corner(1., 1.), corner(0., 1.)], Stroke::new(1., Color32::from_white_alpha(18))));
}

/// Before the first line: the record slides out of its sleeve as the intro plays — the song's name beside it, the
/// time to the vocals counting down —, the first line under it. `first`: when that line comes; `turn`: the label's;
/// `bare`: a phone's Side by side, its cover there already beside these: the words alone.
pub fn intro(s: &Stage, song: &Track, art: Option<(TextureId, Rect)>, first: f64, first_words: &str, turn: f32, status: &str, bare: bool) {
    let (p, th, vw, vh) = (&s.p, s.th, s.win.x, s.win.y);
    let w = s.room.width().min(1500.);
    let near = s.near; // (none beside the sung line, a phone sideways: all of it within the room there is)
    // (a phone held upright: the sleeve and its record, smaller, the words under them the whole width — 1.6.5's)
    let up = crate::phone::on() && vw <= 720. && near >= 1.;
    let status = if up || bare { "" } else { status };
    let sn = (0.024 * vw).clamp(16., 34.) * s.ls;
    let sz = if bare { 0. } else if near < 1. { (0.75 * s.room.height()).min(130.) } else if up { (0.22 * vh).min(s.room.height() - 158.).clamp(56., 180.) } else { (0.3 * vh).clamp(130., 300.) };
    let gap = (0.03 * vw).clamp(20., 48.);
    let sz = if up || bare { sz } else { sz.min(((w - gap - 130.) / 1.66).max(56.)) }; // (a small phone sideways: "vocals in 00:04" whole beside it)
    let tx = s.room.left() + if up || bare { 0. } else { 1.66 * sz + gap };
    let tw = (s.room.left() + w - tx).max(40.);
    // the song's name, as large as fits
    let tmax = (0.13 * vh).min(if vw <= 720. { 64. } else { 140. });
    let title = |px: f32| txt(&song.title, px, Fam::Lyr(2), th.ink).ls(-0.01).lh(px).wrap(tw);
    let widest = song.title.split_whitespace().map(|x| txt(x, 100., Fam::Lyr(2), th.ink).ls(-0.01).width(p)).fold(0f32, f32::max) / 100.;
    let tall = if up { s.room.height() - sz - 20. - 98.4 - 0.034 * vh - 1.1 * sn } else { egui::lerp(0.25..=0.42, near) * s.room.height() };
    let by = if near < 1. && s.room.height() < 129. { 0. } else { 14. + 16.8 }; // (who it's by: not where there's next to no room, a phone's parts set large)
    let tall = if crate::phone::on() && !up && !bare && !crate::phone::tv() { tall.min(s.room.height() - 88.4 - by - near * (0.034 * vh + 1.1 * sn)) } else { tall }; // (a phone sideways, its controls under it: the rest of the words have their room too)
    let tp = fit(tmax, tw, tall.max(30.), 1., |px| widest * px, |px| title(px).galley(p).size().y);
    let tg = title(tp).galley(p);
    // (the status beside "Now spinning" — under 1280 wide, where it isn't whole there: on a line of its own under it)
    let under = by > 0. && vw < 1280. && !status.is_empty() && lbl("Now spinning", th.a).width(p) + 24. + lbl(status, th.ink).width(p) > tw;
    let text_h = 16.8 + 12. + tg.size().y + by + 22. + 16.8 + if under { 16.8 + 4. } else { 0. };
    let wrap_h = if bare { text_h } else if up { sz + 20. + text_h } else { sz.max(text_h) };
    // (a short phone: the first line only where there's room for it under them)
    let first_too = !(up || bare) || wrap_h + 0.034 * vh + 1.1 * sn <= s.room.height();
    let top = s.room.center().y - (wrap_h + if !first_too { 0. } else { (0.034 * vh + 1.1 * sn) * if bare { 1. } else { near } }) * 0.5;
    let c = pos2(s.room.left() + 0.5 * sz, top + 0.5 * if up { sz } else { wrap_h });

    if !bare {
        record(s, art, c, sz, turn);
    }

    // the words: "Now spinning" and after it the status (where the sound is from, the lyrics: lyrics.rs — moved here from
    // the bar, the user's ask), the name, who by and the album; the bar to the vocals and the time left
    let mut y = top + if up && !bare { sz + 20. } else { (wrap_h - text_h) * 0.5 };
    let e = ease(s.since / 0.6);
    let ns = lbl("Now spinning", th.a).paint(&faded(p, e), pos2(tx, y + 8.4 + (1. - e) * 5.), Align2::LEFT_CENTER);
    if under {
        y += 16.8 + 4.;
        lbl(status, th.ink).max(tw).paint(&faded(p, 0.6 * e), pos2(tx, y + 8.4 + (1. - e) * 5.), Align2::LEFT_CENTER);
    } else if !status.is_empty() && tw - ns.width() > 40. {
        lbl(status, th.ink).max(tw - ns.width() - 24.).paint(&faded(p, 0.6 * e), pos2(ns.right() + 24., y + 8.4 + (1. - e) * 5.), Align2::LEFT_CENTER);
    }
    y += 16.8 + 12.;
    let e = bez(0.16, 1., 0.3, 1., (s.since - 0.1) / 0.9);
    soft(&faded(p, e), 12. * (1. - e), |q, off| {
        q.add(TextShape::new(pos2(tx, y + (1. - e) * 0.75 * tg.size().y) + off, tg.clone(), th.ink).with_angle_and_anchor((7. * (1. - e)).to_radians(), Align2::CENTER_CENTER));
    });
    y += tg.size().y;
    if by > 0. {
        let meta = [song.artist.as_str(), song.album.as_str(), song.genre.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" | ");
        let e = ease((s.since - 0.25) / 0.6);
        lbl(&meta, th.ink).max(tw).paint(&faded(p, 0.6 * e), pos2(tx, y + 14. + 8.4 + (1. - e) * 5.), Align2::LEFT_CENTER);
    }
    y += by + 22. + 8.4;
    let left = (first - s.t).ceil().max(0.);
    let cd = if left > 0. { format!("vocals in {}", ui::mmss(left)) } else { "here we go".into() };
    let cd = lbl(&cd, th.a).max(tw);
    let bw = 360f32.min(tw - 16. - cd.width(p));
    if bw >= 16. {
        let bar = Rect::from_min_size(pos2(tx, y - 1.), vec2(bw, 2.));
        p.rect_filled(bar, 0., th.hair());
        let fill = Rect::from_min_size(bar.min, vec2(bw * if first > 0. { (s.t / first).clamp(0., 1.) as f32 } else { 1. }, 2.));
        p.add(Shadow { offset: [0, 0], blur: 12, spread: 0, color: th.a }.as_shape(fill, 0.));
        p.rect_filled(fill, 0., th.a);
    }
    cd.paint(p, pos2(if bw >= 16. { tx + bw + 16. } else { tx }, y), Align2::LEFT_CENTER); // (no room for the bar, a small phone sideways: the words alone)

    // the first line, under it all (not aligned as the lyrics are: the intro is the page's own)
    if !first_too {
        return;
    }
    let first_words: &str = &crate::roman::shown(first_words); // (Settings › Romanize lyrics: roman.rs)
    next(s, first_words, top + wrap_h + 0.034 * vh, w, 0.);
}

/// Settings › Song parts: the song map whole, without its dots, its bars alone, or none.
pub const PARTS: &[&str] = &["Full", "No dots", "Lines only", "Off"];

/// The song map, right of the lyrics (the page's .map): a row per section, sized by how long it lasts — the one being
/// sung larger and in the accent, with a dot per line; those sung, dimmer —, a row pressed plays from there.
/// `ip`: before the first line, how far into the intro; `how`: Settings › Song parts (PARTS: without its dots, or its
/// bars alone). Its width back (the lyrics have the rest of the stage).
#[allow(clippy::too_many_arguments)]
pub fn map(ui: &mut egui::Ui, s: &Stage, l: &Lyr, idx: Option<usize>, ip: f32, dur: f64, area: Rect, scroll: &mut f32, show: f32, press: bool, how: &str, acts: &mut Vec<crate::Act>) -> f32 {
    let (p, th, vw) = (&s.p, s.th, s.win.x);
    let rows = &l.rows;
    let names = how != "Lines only";
    if rows.is_empty() {
        return 0.;
    }
    if crate::phone::on() && crate::ui::upright(vw, s.win.y) {
        return map_line(ui, s, l, idx, ip, dur, area, show, press, how, acts);
    }
    let last = l.lines.last().map_or(0., |x| x.t) + 4.;
    let end = |k: usize| rows.get(k + 1).map_or(last.max(dur), |r| r.t);
    let longest = (0..rows.len()).map(|k| end(k) - rows[k].t).fold(0.1, f64::max);
    let at = idx.map_or(-1., |i| l.lines[i].t);
    let now = rows.iter().rposition(|r| r.t <= at + 0.01).unwrap_or(0);
    // (the sung line's place in its section, for the dots: a section of 14 lines at most)
    let dots = idx.filter(|_| names && how != "No dots").and_then(|i| {
        let sec = &l.secs[rows[now].sec?];
        (sec.lines.len() <= 14).then(|| (sec.lines.len(), sec.lines.iter().position(|&x| x == i)))
    });
    let big = (0.018 * vw).clamp(20., 27.);
    // (each row's own motion, the page's .mrow transitions: its colour and opacity .3 s, its padding .4 s — its words'
    // size at once —, its dots fading in .4 s)
    let ctx = ui.ctx().clone();
    let anim = |k: usize, what: &str, on: bool, secs: f32, curve: fn(f32) -> f32| ctx.animate_bool_with_time_and_easing(egui::Id::unique(("lyr-map", l as *const Lyr as usize, k, what)), on, crate::cursor::secs(secs), curve);
    let (lit, fd): (Vec<f32>, Vec<f32>) = (0..rows.len()).map(|k| (anim(k, "lit", k == now, 0.3, ease), anim(k, "dots", k == now, 0.4, ease))).unzip();
    let col = |k: usize| mix(th.ink, th.a, lit[k]);
    let name = |k: usize| if k == now { txt(&rows[k].name, big, Fam::SerifI, col(k)) } else { txt(&rows[k].name, 10., Fam::Mono, col(k)).ls(0.12).up().w(400.) };
    let tag = |k: usize| txt(&rows[k].tag, if k == now { 10. } else { 8. }, Fam::Mono, col(k)).w(500.);
    let dots_w = |n: usize| n as f32 * 11. + 15.; // (6 px each, 5 apart; the sung line's 26)
    // each row: (which, its name's width, its first column's, its height) — narrower than the least window (a bigger
    // Interface size): the one being sung alone
    let mut sizes = Vec::new();
    for k in (0..rows.len()).filter(|&k| vw >= 959.5 || k == now) {
        let nw = if !names { 0. } else { name(k).css_width(p) + if rows[k].tag.is_empty() { 0. } else { 4. + tag(k).css_width(p) } }; // (as the page's: the spacing after the last letter too)
        let d = dots.filter(|_| k == now).map(|x| x.0);
        let pad = 5. + 7. * anim(k, "pad", k == now, 0.4, |x| bez(0.2, 0.9, 0.3, 1., x));
        // (a count raised after a small name makes its row taller, as the page's sup — 8 px, raised a third of 10 and 1 —
        // lifts its line's top: 2.33)
        let grow = if k != now && !rows[k].tag.is_empty() { 10. / 3. + 1. + 8. - 10. } else { 0. };
        let h = 2. * pad + grow + if k == now { big } else { 12. };
        sizes.push((k, nw, nw.max(d.map_or(0., dots_w)), h + if d.is_some() { 10. } else { 0. }, pad, grow));
    }
    let total = 8. + sizes.iter().map(|x| x.3).sum::<f32>();
    let width = sizes.iter().map(|x| x.2 + 14. + 92.).fold(0f32, f32::max);
    // taller than the stage: scrolled to keep the one being sung in sight
    if total > area.height() {
        let a = 4. + sizes.iter().take_while(|x| x.0 != now).map(|x| x.3).sum::<f32>();
        let b = a + sizes.iter().find(|x| x.0 == now).map_or(0., |x| x.3);
        let want = (*scroll).max(b - area.height()).min(a).clamp(0., total - area.height());
        *scroll += (want - *scroll) * if crate::cursor::motion() { 1. - 0.85f32.powf(60. * ctx.input(|i| i.stable_dt).min(0.1)) } else { 1. }; // (15 % a 60th of a second; less motion: there at once)
    } else {
        *scroll = 0.;
    }
    let mut y = if total > area.height() { area.top() - *scroll } else { area.center().y - 0.5 * total } + 4.;
    let q = faded(&p.with_clip_rect(Rect::from_x_y_ranges(area.left() - 40.0..=area.right() + 40., area.y_range())), ease(show));
    let (xb, xn) = (area.right() - 92., area.right() - 106.);
    for &(k, nw, col1, h, pad, grow) in &sizes {
        let r = &rows[k];
        let here = k == now;
        let line_h = if here { big } else { 12. };
        let mid_y = y + pad + grow + 0.5 * line_h; // (its name's middle)
        let rect = Rect::from_min_max(pos2(xn - col1, y), pos2(area.right(), y + h));
        let hovered = if press && area.intersects(rect) {
            let hit = ui::hit(ui, &format!("lyr-map-{k}"), rect.intersect(area), format!("Jump to {} {}", r.name, r.tag).trim());
            if hit.clicked() {
                acts.push(crate::Act::Lyrics(super::Act::Seek((r.t - 0.4).max(0.))));
            }
            hit.hovered()
        } else {
            false
        };
        // (those sung .24, those to come .42 — .85 under the pointer: the page's :hover loses to .past —, the one being sung 1)
        let base = 0.42 - 0.18 * anim(k, "past", k < now, 0.3, ease) + 0.43 * anim(k, "over", hovered && k > now, 0.3, ease);
        let qq = faded(&q, base + (1. - base) * lit[k]);
        // its name, its count raised after it
        if names && !r.tag.is_empty() {
            let up = if here { 0.3 * line_h } else { 10. / 3. + 1. - 1.4 }; // (a small one: its baseline the name's less 4.33)
            tag(k).paint(&qq, pos2(xn - tag(k).trail(), mid_y - up), Align2::RIGHT_CENTER);
        }
        if names {
            name(k).paint(&qq, pos2(xn - (nw - name(k).css_width(p)) - name(k).trail(), mid_y), Align2::RIGHT_CENTER);
        }
        // its bar, as long as it lasts, filled as it goes
        let fill = if k < now {
            1.
        } else if !here {
            0.
        } else if idx.is_none() {
            ip
        } else {
            ((s.t - r.t) / (end(k) - r.t).max(0.1)).clamp(0., 1.) as f32
        };
        let bh = if here { 3. } else { 2. };
        let b = Rect::from_min_size(pos2(xb, mid_y - 0.5 * grow - 0.5 * bh), vec2(92. * ((end(k) - r.t) / longest).max(0.12) as f32, bh));
        if here {
            qq.add(Shadow { offset: [0, 0], blur: 14, spread: 0, color: fade(th.a, 0.4) }.as_shape(b, 0.));
        }
        qq.rect_filled(b, 0., fade(th.ink, 0.25));
        qq.rect_filled(Rect::from_min_size(b.min, vec2(b.width() * fill, bh)), 0., col(k));
        // the one being sung: a dot per line, those sung filled, the one being sung a pill filling as it goes
        if let (true, Some((n, pos))) = (here, dots) {
            let i_now = idx.unwrap_or(0);
            let (lt, le) = (l.lines[i_now].t, l.lines.get(i_now + 1).map_or(if dur > 0. { dur } else { l.lines[i_now].t + 4. }, |x| x.t));
            let line = ((s.t - lt) / (le - lt).max(0.1)).clamp(0., 1.) as f32;
            let mut x = xn - dots_w(n);
            let fd = fd[k]; // (the page's fade: in from 30 % of their height below)
            for i in 0..n {
                let on = pos == Some(i);
                let dr = Rect::from_min_size(pos2(x, y + pad + line_h + 4. + (1. - fd) * 1.8), vec2(if on { 26. } else { 6. }, 6.));
                let dq = faded(&qq, fd * if on { 1. } else { 0.45 });
                dq.rect_stroke(dr, 3., Stroke::new(1., col(k)), StrokeKind::Inside);
                if pos.is_some_and(|x| i < x) {
                    dq.rect_filled(dr, 3., col(k));
                } else if on {
                    dq.rect_filled(Rect::from_min_size(dr.min, vec2(26. * line, 6.)), 3., col(k));
                }
                x += dr.width() + 5.;
            }
        }
        y += h;
    }
    width
}

// The song map on a phone held upright, 1.6.5's: the section being sung alone, its name and a dot a line beside it, in one
// line at the right of the strip under the app's head.
#[allow(clippy::too_many_arguments)]
fn map_line(ui: &mut egui::Ui, s: &Stage, l: &Lyr, idx: Option<usize>, ip: f32, dur: f64, area: Rect, show: f32, press: bool, how: &str, acts: &mut Vec<crate::Act>) -> f32 {
    let (th, y) = (s.th, area.center().y);
    let q = faded(&s.p, ease(show));
    let at = idx.map_or(-1., |i| l.lines[i].t);
    let now = l.rows.iter().rposition(|r| r.t <= at + 0.01).unwrap_or(0);
    let r = &l.rows[now];
    let mut x = area.right();
    let sec = idx.zip(r.sec).map(|(i, k)| (i, &l.secs[k].lines)).filter(|x| x.1.len() <= 14 && how != "No dots" && how != "Lines only");
    if let Some((i, lines)) = sec {
        x -= lines.len() as f32 * 11. + 15.; // (6 px each, 5 apart; the sung line's 26)
        let (lt, le) = (l.lines[i].t, l.lines.get(i + 1).map_or(if dur > 0. { dur } else { l.lines[i].t + 4. }, |x| x.t));
        let done = ((s.t - lt) / (le - lt).max(0.1)).clamp(0., 1.) as f32;
        let mut dx = x;
        for &k in lines {
            let on = k == i;
            let dot = Rect::from_min_size(pos2(dx, y - 3.), vec2(if on { 26. } else { 6. }, 6.));
            let dq = faded(&q, if on { 1. } else { 0.45 });
            dq.rect_stroke(dot, 3., Stroke::new(1., th.a), StrokeKind::Inside);
            if k < i {
                dq.rect_filled(dot, 3., th.a);
            } else if on {
                dq.rect_filled(Rect::from_min_size(dot.min, vec2(26. * done, 6.)), 3., th.a);
            }
            dx += dot.width() + 5.;
        }
        x -= 8.;
    }
    if how == "Lines only" {
        let last = l.lines.last().map_or(0., |x| x.t) + 4.;
        let end = l.rows.get(now + 1).map_or(last.max(dur), |r| r.t);
        let k = if idx.is_none() { ip } else { ((s.t - r.t) / (end - r.t).max(0.1)).clamp(0., 1.) as f32 };
        x -= 92.;
        q.rect_filled(Rect::from_min_size(pos2(x, y - 1.5), vec2(92., 3.)), 0., fade(th.ink, 0.25));
        q.rect_filled(Rect::from_min_size(pos2(x, y - 1.5), vec2(92. * k, 3.)), 0., th.a);
    } else {
        if !r.tag.is_empty() {
            let tag = txt(&r.tag, 10., Fam::Mono, th.a).w(500.);
            tag.paint(&q, pos2(x, y - 6.), Align2::RIGHT_CENTER);
            x -= tag.css_width(&q) + 4.;
        }
        let name = txt(&r.name, 20., Fam::SerifI, th.a);
        name.paint(&q, pos2(x, y), Align2::RIGHT_CENTER);
        x -= name.css_width(&q);
    }
    let whole = Rect::from_min_max(pos2(x, area.top()), area.max);
    if press && crate::ui::hit(ui, "lyr-map", whole, format!("Jump to {} {}", r.name, r.tag).trim()).clicked() {
        acts.push(crate::Act::Lyrics(super::Act::Seek((r.t - 0.4).max(0.))));
    }
    whole.width()
}

/// Lyrics not timed to the song (the page's .sheet): an even, calm column to read along — no line picked out —,
/// drifting down with the song (`frac`: how far into it) unless the wheel moved it in the last 4 s; its top and bottom
/// fading out. Its head's box back (where it's on the sheet's view: a press there is the head's — lyrics.rs).
#[allow(clippy::too_many_arguments)]
pub fn sheet(ui: &egui::Ui, s: &Stage, lines: &[&str], head: &str, frac: Option<f32>, scroll: &mut f32, wheel_at: &mut f64, clock: f64) -> Rect {
    let (p, th, vw, vh) = (&s.p, s.th, s.win.x, s.win.y);
    let shown: Vec<_> = lines.iter().map(|x| crate::roman::shown(x)).collect(); // (Settings › Romanize lyrics: roman.rs)
    let lines: Vec<&str> = shown.iter().map(|x| &**x).collect();
    let f = (0.026 * vw).clamp(20., 36.) * s.ls;
    let pw = s.room.width().min(1000.);
    let pad = 0.18 * vh;
    // each line on as many rows as it takes
    let rows: Vec<Vec<String>> = lines
        .iter()
        .map(|x| ui::rows(&caps(txt(x, f, Fam::Lyr(1), th.ink)).ls(-0.01).lh(1.28 * f).wrap(pw).galley(p), x))
        .collect();
    let content = 2. * pad + 16.8 + 14.7 + rows.iter().map(|r| (r.len() as f32 * 1.28 + 0.32) * f).sum::<f32>();
    let view = content.min(s.room.height());
    let bx = Rect::from_center_size(s.room.center(), vec2(s.room.width(), view));
    let far = content - view;
    let dy = if ui.ctx().input(|i| i.pointer.hover_pos()).is_some_and(|at| bx.contains(at)) { ui.ctx().input(|i| i.smooth_scroll_delta.y) } else { 0. };
    if dy != 0. {
        *scroll -= dy;
        *wheel_at = clock;
    } else if let Some(k) = frac.filter(|_| clock - *wheel_at > 4.) {
        *scroll = k * far;
    }
    *scroll = scroll.clamp(0., far);
    let alpha = |y: f32| ((y - bx.top()) / view / 0.18).min((bx.bottom() - y) / view / 0.18).clamp(0., 1.);
    let q = p.with_clip_rect(bx.intersect(p.clip_rect()));
    // what these are: a short line, then the words
    let mut y = bx.top() - *scroll + pad + 8.4;
    let qa = faded(&q, alpha(y));
    qa.hline(bx.left()..=bx.left() + 34., y, Stroke::new(1., th.a));
    let hr = lbl(head, th.a).max(bx.width() - 46.).paint(&qa, pos2(bx.left() + 46., y), Align2::LEFT_CENTER).intersect(bx);
    y += 8.4 + 14.7;
    let x = s.room.left() + (s.room.width() - pw) * s.al + pw * s.al;
    for r in &rows {
        for row in r {
            let mid = y + 0.64 * f;
            if mid > bx.top() - f && mid < bx.bottom() + f {
                txt(row, f, Fam::Lyr(1), th.ink(0.88)).ls(-0.01).paint(&faded(&q, alpha(mid)), pos2(x, mid), align2(s.al));
            }
            y += 1.28 * f;
        }
        y += 0.32 * f;
    }
    hr
}

/// A message on the stage (the page's .count over its big .msg): what's being done, or why there are no words.
pub fn message(s: &Stage, big: &str, small: &str) {
    let (p, th, vw, vh) = (&s.p, s.th, s.win.x, s.win.y);
    let sz = (0.15 * vw).clamp(40., 240.).min(100. * s.room.width() / txt(big, 100., Fam::Lyr(0), th.a).ls(0.005).up().width(p)); // (never past its room: Side by side's half)
    let sz = if crate::phone::on() { sz.min((s.room.height() - 14. - 0.024 * vh) / 0.88).max(30.) } else { sz }; // (nor taller than it: a phone sideways, its controls under it)
    let x = s.room.left();
    let y = s.room.center().y - (14. + 0.024 * vh + 0.88 * sz) * 0.5;
    p.hline(x..=x + 34., y + 7., Stroke::new(1., th.a));
    lbl(small, th.a).max(s.room.width() - 46.).paint(p, pos2(x + 46., y + 7.), Align2::LEFT_CENTER);
    // (rising in, 1.2 s; then pulsing — the page's ghost, its letters' outline alone)
    let e = bez(0.16, 1., 0.3, 1., s.since / 1.2);
    let pulse = if s.since < 1.2 || !crate::cursor::motion() { 1. } else { 0.15 + 0.85 * (0.5 - 0.5 * ((s.since - 1.2) / 1.4 * PI).cos()) };
    soft(p, 12. * (1. - e), |q, off| {
        txt(big, sz, Fam::Lyr(0), th.ink(pulse * e)).ls(0.005).up().ghost(q, pos2(x, y + 14. + 0.024 * vh + 0.44 * sz + (1. - e) * 0.66 * sz) + off, Align2::LEFT_CENTER);
    });
}

/// The cover view's line (the page's .cs-line): the line being sung under the song's name, in the accent, glowing —
/// at most a little over two rows of it. `at`: its top (its left, or its middle when it's centred).
pub fn cover_line(p: &Painter, th: Th, at: Pos2, tw: f32, max: f32, wide: bool, line: &str) {
    let line: &str = &crate::roman::shown(line); // (Settings › Romanize lyrics: roman.rs)
    if line.trim().is_empty() {
        return;
    }
    let lay = |px: f32| {
        let t = txt(line, px, Fam::Lyr(0), th.a).ls(0.02).up().lh(1.15 * px).wrap(tw).ws(crate::fonts::now().ws);
        if wide { t } else { t.center() }
    };
    let widest = line.split_whitespace().map(|x| txt(x, 100., Fam::Lyr(0), th.a).ls(0.02).up().width(p)).fold(0f32, f32::max) / 100.;
    let px = fit(max, tw, 2.45 * max, 1., |px| widest * px, |px| lay(px).galley(p).size().y);
    let g = lay(px).galley(p);
    if crate::fonts::now().glow {
        crate::letters::lit(p, &g, false, &|q| at + q.to_vec2(), &|_| fade(th.a, 0.7)); // (a lit pair's own: Neon's)
    }
    // (its glow: the page's text-shadow, 24 px of the accent at 45 % — a wide, faint haze)
    for (r, k) in [(6., 0.022), (12., 0.016), (18., 0.01)].into_iter().filter(|_| !crate::smooth::software()) {
        for j in 0..12 {
            let a = j as f32 * TAU / 12.;
            p.add(TextShape::new(at + vec2(a.cos(), a.sin()) * r, g.clone(), th.a).with_override_text_color(fade(th.a, k)));
        }
    }
    p.galley(at, g, th.a);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_curves_and_fit_are_kept() {
        // its curves: the ends where they are, the springy one past 1 on its way
        assert!(bez(0.16, 1., 0.3, 1., 0.).abs() < 1e-4 && (bez(0.16, 1., 0.3, 1., 1.) - 1.).abs() < 1e-4);
        assert!((0..=20).map(|i| bez(0.3, 1.6, 0.5, 1., i as f32 / 20.)).fold(0f32, f32::max) > 1.05);
        assert!((ease(0.5) - 0.8024).abs() < 0.01, "{}", ease(0.5));
        // as large as it may be when that fits; else the largest that does, in the page's steps
        assert_eq!(fit(150., 1000., 400., 1.06, |px| 3. * px, |px| px), 150.);
        let px = fit(150., 1000., 400., 1.06, |px| 8. * px, |px| px);
        assert!(px * 8. * 1.06 <= 1001. && px * 1.04 * 8. * 1.06 > 1001., "{px}");
        // (rows that wrap: their height grows faster than the size)
        let px = fit(150., 1000., 200., 1., |px| px, |px| (px * 12. / 1000.).ceil() * px);
        assert!((px * 12. / 1000.).ceil() * px <= 200. && px > 50., "{px}");
    }

    #[test]
    fn customize_lyrics_keeps_todays_look_till_picked() {
        // nothing picked, or each row's today: the sung word 1.04 times as big and lifted .05 em, the sweep's edge 18 % of
        // the word, 4 rings of glow, a word's entrance as far, words still to come as each look has them (20 %: Classic's
        // 0.2 of the ink), the lines around both shown, the accent word bigger, capitals as the look has them
        assert_eq!(Lk::of(|_| String::new(), None), TODAY);
        let today = |l: &str| crate::knobs::line(l).map_or(String::new(), |k| k.today.to_string());
        assert_eq!(today("Words still to sing"), "20");
        assert_eq!(Lk::of(today, None), TODAY);
        assert_eq!((1. + 0.04 * TODAY.lift, 0.05 * TODAY.lift, TODAY.edge, RINGS.len(), TODAY.glow, TODAY.rise), (1.04, 0.05, 0.18, 4, 1., 1.));
        assert_eq!((TODAY.prev, TODAY.next, TODAY.accent, TODAY.caps, TODAY.dim, TODAY.dimc), (true, true, true, None, None, None));
        assert_eq!(spare(), 1.06);
        set_lk(TODAY);
        let dim = fade(Color32::from_rgb(200, 100, 50), 0.2);
        assert_eq!(come(dim), dim);
        let t = txt("word", 10., Fam::Sans, Color32::WHITE);
        assert!(caps(t.clone().up()).up && !caps(t).up);
        assert_eq!(TODAY.sweep(0.5), (0.5 * 1.18 - 0.18, 0.5 * 1.18));
        // (a deck as it was: the line before and after, the longest word the accent)
        let line = |t: f64, s: &str| super::super::timing::Line::new(t, s);
        let ls = [line(0., "one before"), line(5., "a much longer line"), line(9., "after")];
        let d = super::super::timing::deck(&ls, 1, 20., 0.24);
        assert_eq!((d.prev.as_str(), d.accent, d.next.as_str()), ("one before", Some(2), "after"));
    }

    #[test]
    fn customize_lyrics_picks() {
        let pick = |rows: &'static [(&'static str, &'static str)]| move |l: &str| rows.iter().find(|r| r.0 == l).map_or(String::new(), |r| r.1.to_string());
        let mine = Color32::from_rgb(0, 128, 255);
        let k = Lk::of(pick(&[("Lines around the sung one", "Next only"), ("Bigger accent word", "Off"), ("Lyrics capitals", "Never"), ("Words still to sing", "40"), ("Sung word lift", "Big"), ("Lyrics glow", "Soft"), ("Sweep edge", "Sharp"), ("Word entrance", "Strong")]), Some(mine));
        assert_eq!((k.prev, k.next, k.accent, k.caps, k.dim, k.dimc, k.lift, k.glow, k.edge, k.rise), (false, true, false, Some(false), Some(0.4), Some(mine), 2., 0.5, 0.04, 1.6));
        let k2 = Lk::of(pick(&[("Lines around the sung one", "Previous only"), ("Lyrics capitals", "Always"), ("Sung word lift", "Off"), ("Lyrics glow", "Off"), ("Sweep edge", "Very soft"), ("Word entrance", "Gentle")]), None);
        assert_eq!((k2.prev, k2.next, k2.caps, k2.dim, k2.lift, k2.glow, k2.edge, k2.rise), (true, false, Some(true), None, 0., 0., 0.36, 0.5));
        assert_eq!(Lk::of(pick(&[("Lines around the sung one", "None")]), None).lay(), (false, false, true, None));
        // (Big lifts more: more room kept round the line for it)
        set_lk(k);
        assert!((spare() - 1.10).abs() < 1e-6);
        // words still to come: your colour at 40 %; or, no colour of yours, the look's own colour at 40 %
        assert_eq!(come(fade(Color32::WHITE, 0.2)), fade(mine, 0.4));
        set_lk(Lk { dimc: None, ..k });
        assert_eq!(come(fade(Color32::from_rgb(250, 200, 100), 0.2)), fade(Color32::from_rgb(250, 200, 100), 0.4));
        assert_eq!(k.sweep(1.), (1.04 - 0.04, 1.04));
        // capitals never: not even where the look has them
        assert!(!caps(txt("word", 10., Fam::Sans, Color32::WHITE).up()).up);
        // the deck: no line before, no accent word
        let line = |t: f64, s: &str| super::super::timing::Line::new(t, s);
        let ls = [line(0., "one before"), line(5., "a much longer line"), line(9., "after")];
        let d = super::super::timing::deck(&ls, 1, 20., 0.24);
        assert_eq!((d.prev.as_str(), d.accent, d.next.as_str()), ("", None, "after"));
        set_lk(k2);
        let d = super::super::timing::deck(&ls, 1, 20., 0.24);
        assert_eq!((d.prev.as_str(), d.accent, d.next.as_str()), ("one before", Some(2), ""));
        set_lk(TODAY);
    }
}
