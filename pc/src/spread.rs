// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The panels as a magazine's pages (Settings › Panels › Experimental; Classic: each in a card of its own, as before): one
//! spread between the header and the timeline, the lyrics or home gone from under it while it's open, the header, the
//! timeline and the bar still there to use. One rule says what's picked, on every page: choices are set in serif
//! italics, " | " between them, and whatever is on stands up in poster capitals; and one enormous word a page is the
//! thing itself — the next song, the page that's open, the preset bent by its own curve. No box, no pill, no switch.
//! Here is what every page uses: its measures, its top line, the poster words, the runs of words, how it comes in; each
//! page is a file of its own (spread/…).
use crate::island::{bez, Curve, EASE};
use crate::screen::{css, css_to, Cx};
use crate::ui::{self, fade, mix, txt, Fam, Th, Txt};
use crate::{App, Panel};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Response, Stroke};
use egui::emath::TSTransform;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use vello_cpu::kurbo::{Affine, BezPath, Rect as Ink};

pub(crate) mod moods;
mod playon;
mod queue;
pub(crate) mod quick;
mod settings;
mod sound;
mod sync;
mod together;

/// Settings' row, and its choices (the user's word, 29 Dec: "add these new panels as experimental and the normal as
/// classic ! so the user can pick which Panels they want"): Classic as it comes.
pub const ROW: &str = "Panels";
pub const LOOKS: &[&str] = &["Classic", "Experimental"];

/// A slow-out: quick, then settling (nothing springs or bounces here).
pub(crate) const OUT: Curve = (0.2, 0.8, 0.2, 1.);

/// What the pages remember while the app runs: App.spread.
#[derive(Default)]
pub struct State {
    pub(crate) on: Option<Panel>, // (the page open, and since when)
    t0: f64,
    queue: queue::State,
    settings: settings::State,
    moods: moods::State,
    sound: sound::State,
    together: together::State,
    playon: playon::State,
    sync: sync::State,
    quick: quick::State,
}

/// A page's measures in this window: `u` 1 at 1920 by 1080; from `t` (under the header) to `b` (over the timeline), `s`
/// high; its margin `m`, its right edge `r`; `slug`: the middle of its top line.
#[derive(Clone, Copy, Debug)]
pub struct Geo {
    pub w: f32,
    pub u: f32,
    pub t: f32,
    pub b: f32,
    pub s: f32,
    pub m: f32,
    pub r: f32,
    pub slug: f32,
}
impl Geo {
    pub fn of(w: f32, h: f32, pad: f32) -> Geo {
        // (in steps: a window gliding to full screen, or dragged by its edge, meets a handful of sizes, not a new one at every
        // frame, each with all its letters to be made)
        let u = (((w / 1920.).min(h / 1080.) * 40.).round() / 40.).clamp(0.6, 1.34);
        let (t, b) = (72., h - 175.);
        Geo { w, u, t, b, s: b - t, m: pad, r: w - pad, slug: t + 28. * u.max(0.72) }
    }
}

/// A page as this frame draws it: where, on what, its colours, how long it's been open.
#[derive(Clone)]
pub(crate) struct Pg {
    pub g: Geo,
    pub p: Painter,
    pub th: Th,
    pub age: f32,
    /// The mood's colour for words over the page: towards the ink till it reads (4.5 to 1).
    pub acc: Color32,
    /// A field of the mood's colour (a cover's place, Settings' own side), and the words on it.
    pub field: Color32,
    pub on: Color32,
}
impl Pg {
    pub fn of(c: &Cx, age: f32) -> Pg {
        let th = c.th;
        let mut acc = th.a;
        for _ in 0..10 {
            if contrast(acc, th.bg) >= 4.5 {
                break;
            }
            acc = mix(acc, th.ink, 0.15);
        }
        let field = mix(th.a, th.bg, 0.12);
        Pg { g: Geo::of(c.w, c.h, c.pad), p: c.p.clone(), th, age, acc, field, on: reads(field, th.bg, Color32::WHITE) }
    }
    /// How far in the page's `n`-th line is (25 ms apart, ten at most).
    pub fn k(&self, n: usize) -> f32 {
        self.come(0.06 + 0.025 * n.min(10) as f32, 0.4)
    }
    pub fn come(&self, wait: f32, secs: f32) -> f32 {
        if crate::cursor::motion() { bez(OUT, ((self.age - wait) / secs).clamp(0., 1.)) } else { 1. }
    }
    /// A field of `col` at `r` (a page's own side, a cover's place, a slip under a note), `k` of it come in: with Glass a
    /// thick slab of it, in that colour.
    pub fn fill(&self, p: &Painter, r: Rect, col: Color32, k: f32) {
        if !crate::themes::look::piece(p, r, 0., col, 0., k) {
            p.rect_filled(r, 0., fade(col, k));
        }
    }
    /// A label: small capitals of the mono face.
    pub fn label<'a>(&self, s: &'a str, col: Color32) -> Txt<'a> {
        txt(s, (12. * self.g.u).max(10.) * crate::themes::mono_k(), Fam::Mono, col).w(500.).ls(0.11).up()
    }
    /// A note: the same face, small and plain.
    pub fn note<'a>(&self, s: &'a str) -> Txt<'a> {
        txt(s, (11. * self.g.u).max(9.5) * crate::themes::mono_k(), Fam::Mono, self.th.ink(0.68)).w(500.).ls(0.01)
    }
    /// `t` risen from behind the line under it, `k` of the way, its left (or right) middle at `at`.
    pub fn rise(&self, p: &Painter, t: &Txt, at: Pos2, al: Align2, k: f32) -> Rect {
        if k >= 1. {
            return t.paint(p, at, al);
        }
        let h = t.galley(p).size().y;
        let line = Rect::from_min_max(pos2(f32::NEG_INFINITY, at.y - 0.5 * h - 2.), pos2(f32::INFINITY, at.y + 0.5 * h + 2.));
        t.paint(&p.with_clip_rect(p.clip_rect().intersect(line)), at + vec2(0., (1. - k) * (h + 4.)), al)
    }
}

/// How far something that began at `t0` is, `secs` long (at once with less motion).
pub(crate) fn eased(now: f64, t0: f64, secs: f32) -> f32 {
    if crate::cursor::motion() { bez(OUT, ((now - t0) as f32 / secs).clamp(0., 1.)) } else { 1. }
}

/// Words set in the pages' italics, and whatever is on: poster capitals as high as the italics' tall letters.
pub(crate) fn ital(s: &str, size: f32, col: Color32) -> Txt<'_> {
    txt(s, size, Fam::SerifI, col).ls(-0.02).ws(0.07)
}
pub(crate) fn caps(s: &str, size: f32, col: Color32) -> Txt<'_> {
    txt(s, 0.86 * size, Fam::Poster, col).ls(0.004).up()
}

fn light(c: Color32) -> f32 {
    let f = |v: u8| { let v = v as f32 / 255.; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}
/// How well one colour reads on another (WCAG's: 1 to 21).
pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// Whichever of the two reads better on `ground`.
pub(crate) fn reads(ground: Color32, a: Color32, b: Color32) -> Color32 {
    if contrast(a, ground) >= contrast(b, ground) { a } else { b }
}

/// What `f` draws, with what has the keys ringed in `col`: on a field of the mood's colour, whose own ring isn't seen there.
pub(crate) fn ringed<R>(ui: &mut egui::Ui, col: Color32, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let (ctx, id) = (ui.ctx().clone(), egui::Id::unique(ui::RING));
    let was = ctx.data(|d| d.get_temp::<Color32>(id)).filter(|w| *w != Color32::TRANSPARENT);
    let ring = |c: Option<Color32>| {
        if let Some(c) = c {
            ctx.data_mut(|d| d.insert_temp(id, c));
        }
    };
    ring(was.map(|_| col));
    let out = f(ui);
    ring(was);
    out
}

/// A word's place on its baseline: how far under the top of its laid-out box that is (Blocks' capitals stand an eighth of
/// their size over theirs).
pub(crate) fn base(t: &Txt, p: &Painter) -> f32 {
    let g = t.galley(p);
    let over = if t.fam == Fam::Poster && crate::themes::poster_face() == Some("Press Start 2P") { 0.125 * t.size } else { 0. };
    g.rows.first().and_then(|r| r.glyphs.first().map(|gl| r.pos.y + gl.pos.y)).unwrap_or(0.8 * g.size().y) - over
}
/// Drawn from `x` on, its baseline at `y`.
pub(crate) fn on_base(t: &Txt, p: &Painter, x: f32, y: f32) -> Rect {
    t.paint(p, pos2(x, y - base(t, p)), Align2::LEFT_TOP)
}
/// Drawn on its baseline at `at`, `k` times its size about it (a row growing as it comes up: its words laid out at its
/// place's size, sized between — so the letters' picture holds ten sizes, not hundreds).
pub(crate) fn sized(ui: &egui::Ui, p: &Painter, t: &Txt, at: Pos2, k: f32) {
    let from = crate::smooth::mark(ui);
    on_base(t, p, at.x, at.y);
    if (k - 1.).abs() < 0.002 {
        return;
    }
    let tf = TSTransform::new(at.to_vec2() * (1. - k), k);
    ui.ctx().graphics_mut(|g| {
        let l = g.entry(ui.layer_id());
        l.transform_range(from, l.next_idx(), tf);
    });
}

/// A picture over `r`, cut to its shape from the middle.
pub(crate) fn picture(p: &Painter, pic: (egui::TextureId, Rect), r: Rect, a: f32) {
    let (tex, uv) = pic;
    let k = (r.width() / r.height()).min(1.);
    let j = (r.height() / r.width()).min(1.);
    let uv = Rect::from_center_size(uv.center(), vec2(uv.width() * k, uv.height() * j));
    p.image(tex, r, uv, Color32::WHITE.gamma_multiply(a));
}

// ---------- the poster words ----------

// (a word's outline, a thousand units an em, its baseline at 0; how high it stands over its foot, and where that is — over the
// baseline in Blocks' letters —: a script with no capitals stands on its lowest ink and is as high as all of it)
struct Word {
    path: BezPath,
    ink: Ink,
    cap: f64,
    foot: f64,
}
struct Drawn {
    tex: egui::TextureHandle,
    at: Rect, // (about the word's left edge on its foot, points)
    seen: u64,
}
thread_local! {
    static WORDS: RefCell<(usize, HashMap<String, Option<Arc<Word>>>)> = Default::default(); // (the theme they were made in: its poster face)
    static DRAWN: RefCell<HashMap<u64, Drawn>> = Default::default();
}

// what a poster word is set in: capitals, without the emoji and signs no poster face has
fn set_in(s: &str) -> String {
    let odd = |c: char| matches!(c as u32, 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x1F000..=0x1FAFF);
    let s = crate::q::shown(s.to_string());
    let t = s.chars().filter(|c| !odd(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { s } else { t }.to_uppercase()
}

fn word(s: &str) -> Option<Arc<Word>> {
    let on = crate::themes::on_at();
    if let Some(w) = WORDS.with_borrow(|k| if k.0 == on { k.1.get(s).cloned() } else { None }) {
        return w;
    }
    let of = |t: &str| crate::extreme::raster::outline(crate::fonts::poster(crate::themes::poster_face(), t), t, 1000.);
    let run = of(s);
    let made = (run.ink.width() > 1. && run.ink.height() > 1.).then(|| {
        let latin = s.chars().any(|c| c.is_ascii_alphanumeric() || ('À'..='ɏ').contains(&c));
        let h = of("H").ink;
        let (cap, foot) = if latin { ((h.y1 - run.ink.y0).max(0.6 * h.height()), h.y1) } else { (run.ink.height(), run.ink.y1) };
        Arc::new(Word { path: run.path.clone(), ink: run.ink, cap: cap.max(1.), foot })
    });
    WORDS.with_borrow_mut(|k| {
        if k.0 != on || k.1.len() > 600 {
            *k = (on, HashMap::new());
        }
        k.1.insert(s.to_string(), made.clone());
    });
    made
}

/// How high a poster word's capitals are by nature when its ink is `w` wide.
pub(crate) fn nat(s: &str, w: f32) -> f32 {
    word(&set_in(s)).map_or(0.2 * w, |x| w * (x.cap / x.ink.width()) as f32)
}
/// … and how wide its ink is when they're `cap` high.
pub(crate) fn wide(s: &str, cap: f32) -> f32 {
    word(&set_in(s)).map_or(5. * cap, |x| cap * (x.ink.width() / x.cap) as f32)
}
/// A height wanted for its capitals, `w` wide, kept near what they are by nature: drawn up by a third at most, down by a
/// tenth.
pub(crate) fn height(s: &str, w: f32, want: f32) -> f32 {
    let n = nat(s, w);
    want.clamp(0.9 * n, 1.35 * n)
}

/// A poster word's picture, its ink `w` wide and its capitals `cap` high, white, on the screen's own pixels, and where it
/// goes about its left edge on its foot. None: no outline to be had (egui's own letters then).
pub(crate) fn drawn(ctx: &egui::Context, s: &str, w: f32, cap: f32) -> Option<(egui::TextureId, Rect)> {
    let x = word(&set_in(s))?;
    let ppp = ctx.pixels_per_point();
    let side = ctx.input(|i| i.max_texture_side).min(u16::MAX as usize) as f32 - 4.;
    // (never past what the graphics card takes: finer than that, stretched)
    let q = ppp * (side / (w * ppp)).min(side / (cap * ppp * 1.6)).min(1.);
    let (wp, cp) = ((w * q).round().max(1.) as f64, (cap * q).round().max(1.) as f64);
    let pass = ctx.cumulative_pass_nr();
    let mut key = std::collections::hash_map::DefaultHasher::new();
    let tf = ctx.global_style().visuals.text_options.color_transfer_function;
    (Arc::as_ptr(&x) as usize, wp as u32, cp as u32, format!("{tf:?}")).hash(&mut key);
    let key = key.finish();
    DRAWN.with_borrow_mut(|k| {
        if let Some(d) = k.get_mut(&key) {
            d.seen = pass;
            return Some((d.tex.id(), d.at));
        }
        let (sx, sy) = (wp / x.ink.width(), cp / x.cap);
        let (top, bot) = (((x.ink.y0 - x.foot) * sy).floor() - 1., ((x.ink.y1 - x.foot) * sy).ceil() + 1.);
        let (pw, ph) = (wp as u16 + 2, (bot - top) as u16);
        let mut cx = vello_cpu::RenderContext::new(pw, ph);
        cx.set_paint(vello_cpu::color::palette::css::WHITE);
        cx.set_transform(Affine::translate((1. - x.ink.x0 * sx, -top - x.foot * sy)) * Affine::scale_non_uniform(sx, sy));
        cx.fill_path(&x.path);
        let mut pm = vello_cpu::Pixmap::new(pw, ph);
        cx.flush();
        cx.render(&mut pm, &mut vello_cpu::Resources::new());
        let mut img = egui::ColorImage::from_rgba_premultiplied([pw as usize, ph as usize], pm.data_as_u8_slice());
        // (white, so what it becomes hangs on its alpha alone: a word at 4K is two million of them)
        let of: [Color32; 256] = std::array::from_fn(|a| tf.to_atlas_color(Color32::from_white_alpha(a as u8)));
        img.pixels.iter_mut().for_each(|px| *px = of[px.a() as usize]);
        let tex = ctx.load_texture("poster", img, egui::TextureOptions::LINEAR);
        let at = Rect::from_min_size(pos2(-1. / q, top as f32 / q), vec2(pw as f32, ph as f32) / q);
        let id = tex.id();
        k.insert(key, Drawn { tex, at, seen: pass });
        Some((id, at))
    })
}

/// The words' pictures not drawn for two frames, let go.
fn tidy(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    DRAWN.with_borrow_mut(|k| if !k.is_empty() { k.retain(|_, d| d.seen + 2 >= pass) });
}

/// A poster word: its ink from `x` to `x + w`, its capitals `cap` high over `foot`, `up` of it risen (it grows from its
/// foot, its width whole).
pub(crate) fn poster(p: &Painter, s: &str, at: Pos2, w: f32, cap: f32, col: Color32, up: f32) {
    if up <= 0. || w < 1. || cap < 1. {
        return;
    }
    let ppp = p.pixels_per_point();
    let at = pos2((at.x * ppp).round(), (at.y * ppp).round()) / ppp;
    match drawn(p.ctx(), s, w, cap) {
        Some((tex, r)) => {
            let r = Rect::from_min_max(pos2(at.x + r.min.x, at.y + r.min.y * up), pos2(at.x + r.max.x, at.y + r.max.y * up));
            p.image(tex, r, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), col);
        }
        None => {
            let t = txt(s, cap, Fam::Poster, col).up().max(w);
            on_base(&t, p, at.x, at.y);
        }
    }
}

/// A title as wood type: broken into lines so the block, every line `w` wide, comes nearest `want` high, `most` at the
/// most; its lines from the top, each with its capitals' height and its width (a short word's narrower, rather than squashed
/// flat), and the room between them.
pub(crate) fn wood(s: &str, w: f32, want: f32, most: f32) -> (Vec<(String, f32, f32)>, f32) {
    let all: Vec<&str> = s.split_whitespace().collect();
    // (a long title: its words joined up into ten at most, to try the breaks between)
    let per = all.len().div_ceil(10).max(1);
    let words: Vec<String> = all.chunks(per).map(|c| c.join(" ")).collect();
    let (n, gap) = (words.len(), 0.022 * w);
    if n == 0 {
        return (Vec::new(), gap);
    }
    let mut high = vec![vec![0f32; n + 1]; n];
    for (i, row) in high.iter_mut().enumerate() {
        for (j, h) in row.iter_mut().enumerate().skip(i + 1) {
            *h = nat(&words[i..j].join(" "), w);
        }
    }
    let mut best: Option<(f32, u32, f32)> = None;
    for m in 0..1u32 << (n - 1) {
        let (mut from, mut sum) = (0, 0.);
        for i in 1..=n {
            if i == n || m >> (i - 1) & 1 == 1 {
                sum += high[from][i];
                from = i;
            }
        }
        let tall = sum + gap * m.count_ones() as f32;
        let off = (tall - want).abs() + 3. * (tall - most).max(0.);
        if best.is_none_or(|b| off < b.0) {
            best = Some((off, m, sum));
        }
    }
    let (_, m, sum) = best.unwrap_or_default();
    let k = ((most - gap * m.count_ones() as f32) / sum).min(1.);
    // (too high even so — one short word —: down by a tenth at most, then narrower)
    let (squash, narrow) = if k >= 0.9 { (k, 1.) } else { (0.9, k / 0.9) };
    let (mut out, mut from) = (Vec::new(), 0);
    for i in 1..=n {
        if i == n || m >> (i - 1) & 1 == 1 {
            out.push((words[from..i].join(" "), high[from][i] * squash * narrow, w * narrow));
            from = i;
        }
    }
    (out, gap)
}

// ---------- the runs of words ----------

/// One word of a run: what a press of it is called, its words, whether it's on.
pub(crate) struct Say<'a> {
    pub id: String,
    pub say: &'a str,
    pub on: bool,
    pub dim: bool, // (not what's typed: faint)
}
impl<'a> Say<'a> {
    pub fn new(id: impl Into<String>, say: &'a str, on: bool) -> Say<'a> {
        Say { id: id.into(), say, on, dim: false }
    }
}

/// How much of a line of the page shows in `view`: whole inside it, fading over the last 26 as it goes past an edge —
/// never cut through its letters.
pub(crate) fn shows(r: Rect, view: Rect) -> f32 {
    let over = (r.bottom() - view.bottom()).max(view.top() - r.top()).max(0.);
    (1. - over / 26f32.min(0.6 * r.height())).clamp(0., 1.)
}

const BAR: (f32, f32) = (0.42, 0.46); // (the room before and after a " | ", ems)

// (a choice's word, and what stands small after it: "Sharper | 67 MB")
fn small(say: &str, size: f32, col: Color32) -> (&str, Option<Txt<'_>>) {
    say.split_once(" | ").map_or((say, None), |(a, b)| (a, Some(txt(b, 0.32 * size, Fam::Mono, col).w(700.).ls(0.04).up())))
}

// (how wide a word is, ems: measured at one size, so trying sizes leaves no letters of them all in the atlas)
fn ems(p: &Painter, say: &str, on: bool) -> f32 {
    const AT: f32 = 32.;
    let (say, after) = small(say, AT, Color32::WHITE);
    let w = if on { caps(say, AT, Color32::WHITE).width(p) } else { ital(say, AT, Color32::WHITE).width(p) };
    w / AT + after.map_or(0., |t| 0.2 + t.width(p) / AT)
}

/// Where a run's words go in `w` at `size`: each one's line, its left and its width; and how many lines.
fn lay(p: &Painter, words: &[Say], w: f32, size: f32) -> (Vec<(usize, f32, f32)>, usize) {
    let (mut out, mut line, mut x) = (Vec::with_capacity(words.len()), 0, 0.);
    for it in words {
        let ww = ems(p, it.say, it.on) * size;
        if x > 0. && x + ww > w {
            (line, x) = (line + 1, 0.);
        }
        out.push((line, x, ww));
        x += ww + (BAR.0 + BAR.1) * size;
    }
    (out, if words.is_empty() { 0 } else { line + 1 })
}
/// How many lines a run takes.
pub(crate) fn lines(p: &Painter, words: &[Say], w: f32, size: f32) -> usize {
    lay(p, words, w, size).1
}
/// The largest size, `size` at most, at which it takes no more than `most` lines.
pub(crate) fn fit(p: &Painter, words: &[Say], w: f32, mut size: f32, most: usize, least: f32) -> f32 {
    while size > least && lines(p, words, w, size) > most {
        size -= 0.5;
    }
    size
}

/// A run of words from `at`, `w` wide, its lines `lh` high, in `col`: each one's response, its place, how much of it is on.
/// `n`: which line of the page it starts as (it comes in with it). Words outside `view` aren't drawn nor pressed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run(ui: &mut egui::Ui, pg: &Pg, p: &Painter, name: &str, words: &[Say], at: Pos2, w: f32, size: f32, lh: f32, col: Color32, n: usize, view: Rect, now: f64) -> Vec<Option<Response>> {
    let ctx = ui.ctx().clone();
    let (put, _) = lay(p, words, w, size);
    let mut out = Vec::with_capacity(words.len());
    for (i, (it, (line, x, ww))) in words.iter().zip(&put).enumerate() {
        let id = egui::Id::unique(("spread-run", name, it.id.as_str()));
        let k = css(&ctx, id.with("on"), it.on, 0.35, OUT);
        // (the line closes up round the one that changed: each glides to its new place)
        let x = css_to(&ctx, id.with("x"), *x, 0.35, OUT, now);
        let y = css_to(&ctx, id.with("y"), *line as f32, 0.35, OUT, now) * lh;
        let ww = css_to(&ctx, id.with("w"), *ww, 0.35, OUT, now);
        let r = Rect::from_min_size(at + vec2(x, y), vec2(ww, lh));
        let seen = shows(r, view);
        if seen <= 0. {
            ui::hit(ui, &it.id, Rect::NOTHING, it.say); // (out of sight: pressed nowhere, but Tab reaches it)
            out.push(None);
            continue;
        }
        let mut faded = p.clone();
        faded.multiply_opacity(seen * if it.dim { 0.28 } else { 1. });
        let p = &faded;
        let hit = Rect::from_min_max(pos2(r.left() - 0.3 * size, r.top()), pos2(r.right() + 0.3 * size, r.bottom())).intersect(view);
        let re = ui::hit(ui, &it.id, hit, it.say);
        let lit = css(&ctx, id.with("lit"), re.hovered(), 0.2, EASE);
        let foot = r.center().y + 0.3 * size;
        let come = pg.k(n + line);
        // (each risen from behind its line's foot, the italics sinking as the capitals stand up)
        let clip = Rect::from_min_max(pos2(r.left() - size, r.top() - 0.2 * lh), pos2(r.right() + size, foot + 0.3 * size)).intersect(p.clip_rect()).intersect(view);
        let down = |k: f32| (1. - k) * 1.1 * size;
        let (say, after) = small(it.say, size, fade(col, 0.72 + 0.28 * k.max(lit)));
        if let Some(t) = after {
            on_base(&t, &p.with_clip_rect(clip), r.right() - t.width(p), foot + down(come));
        }
        if k < 1. {
            let t = ital(say, size, fade(col, (0.8 + 0.2 * lit) * (1. - k)));
            on_base(&t, &p.with_clip_rect(clip), r.left(), foot + down(come) + 0.5 * k * size);
        }
        if k > 0. {
            let t = caps(say, size, col);
            on_base(&t, &p.with_clip_rect(clip), r.left(), foot + down(come * k));
        }
        // (the line to the next: plain, on the small letters; none at a line's end)
        if put.get(i + 1).is_some_and(|b| b.0 == *line) {
            let bx = r.right() + BAR.0 * size;
            let c = foot - 0.2 * size;
            p.with_clip_rect(clip.expand2(vec2(size, 0.))).vline(bx, c - 0.25 * size..=c + 0.25 * size, Stroke::new((1.5 * pg.g.u).max(1.), fade(col, 0.4 * come)));
        }
        out.push(Some(re));
    }
    out
}

// ---------- a part of a page, a ruler, a value to step, a line to type in ----------

/// A part: a line over it, its name in the mood's colour, its choices as a run, a note under them.
pub(crate) struct Part<'a> {
    pub name: &'a str,
    pub words: Vec<Say<'a>>,
    pub note: &'a str,
}
impl Part<'_> {
    pub fn head(u: f32) -> f32 {
        (40. * u).max(28.)
    }
    fn note_at<'b>(&'b self, pg: &Pg, w: f32) -> Txt<'b> {
        pg.note(self.note).lh((17. * pg.g.u).max(14.5)).wrap(w)
    }
    /// How high it is, `w` wide, its words at `size` on lines of `lh`.
    pub fn high(&self, pg: &Pg, w: f32, size: f32, lh: f32) -> f32 {
        let note = if self.note.is_empty() { 0. } else { self.note_at(pg, w).galley(&pg.p).size().y + (10. * pg.g.u).max(7.) };
        Part::head(pg.g.u) + lines(&pg.p, &self.words, w, size) as f32 * lh + note
    }
    /// Drawn from `at` down: each word's response, and where it ends. `n`: which line of the page it comes in as.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, ui: &mut egui::Ui, pg: &Pg, p: &Painter, at: Pos2, w: f32, size: f32, lh: f32, n: usize, view: Rect, now: f64) -> (Vec<Option<Response>>, f32) {
        let u = pg.g.u;
        let head = Rect::from_min_size(at, vec2(w, Part::head(u)));
        let k = shows(head, view);
        if k > 0. {
            let mut p = p.clone();
            p.multiply_opacity(k);
            p.hline(at.x..=at.x + w * pg.k(n), at.y, Stroke::new(1., pg.th.ink(0.16)));
            pg.rise(&p, &pg.label(self.name, pg.acc), pos2(at.x, at.y + (24. * u).max(17.)), Align2::LEFT_CENTER, pg.k(n));
        }
        let got = run(ui, pg, p, self.name, &self.words, pos2(at.x, head.bottom()), w, size, lh, pg.th.ink, n + 1, view, now);
        let mut y = head.bottom() + lines(p, &self.words, w, size) as f32 * lh;
        if !self.note.is_empty() {
            let t = self.note_at(pg, w);
            let h = t.galley(p).size().y;
            let r = Rect::from_min_size(pos2(at.x, y + (4. * u).max(2.)), vec2(w, h));
            let k = (1. - (r.bottom() - view.bottom()).max(view.top() - r.top()) / 12.).clamp(0., 1.) * pg.k(n + 2); // (small lines: gone before an edge cuts them)
            if k > 0. {
                let mut p = p.clone();
                p.multiply_opacity(k);
                t.paint(&p, r.min, Align2::LEFT_TOP);
            }
            y += h + (10. * u).max(7.);
        }
        (got, y)
    }
}

/// A slider, as a ruler: 41 lines from `at` on (their foot), `w` wide, bright up to the value, the mood's colour standing
/// where it is, the value itself in capitals at the right end (`k`: how big it all is). Pressed, dragged or by the keys:
/// its new place, 0 to 1.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ruler(ui: &mut egui::Ui, pg: &Pg, p: &Painter, id: egui::Id, name: &str, at: Pos2, w: f32, f: f32, shown: &str, step: f32, k: f32, view: Rect) -> Option<f32> {
    let (u, th) = (pg.g.u.max(0.72) * k, pg.th);
    let value = txt(shown, 66. * u, Fam::Poster, th.ink);
    let sw = w - (190. * u).max(value.width(p) + 28. * u);
    let r = Rect::from_min_max(pos2(at.x, at.y - 52. * u), pos2(at.x + w, at.y));
    let seen = shows(r, view);
    if seen <= 0. {
        return None;
    }
    let mut p = p.clone();
    p.multiply_opacity(seen);
    let re = ui.interact(Rect::from_min_max(pos2(at.x - 10., r.top() - 6.), pos2(at.x + sw + 10., at.y + 8.)).intersect(view), id, egui::Sense::click_and_drag());
    crate::cursor::hand(&re);
    ui::keyring(ui, &re, name);
    let lit = css(ui.ctx(), id.with("h"), re.hovered() || re.dragged(), 0.2, EASE);
    for i in 0..41 {
        let q = i as f32 / 40.;
        let h = if i % 5 == 0 { 26. } else { 14. } * u;
        p.vline(at.x + q * sw, at.y - h..=at.y, Stroke::new(1.4 * u.max(0.7), th.ink(if q <= f + 0.004 { 0.95 } else { 0.3 })));
    }
    p.rect_filled(Rect::from_min_max(pos2(at.x + f * sw - 1.5, at.y - (52. + 6. * lit) * u), pos2(at.x + f * sw + 1.5, at.y)), 0., pg.acc);
    let vw = value.width(&p);
    on_base(&value, &p, at.x + w - vw, at.y);
    let mut to = f;
    if re.is_pointer_button_down_on() || re.clicked() {
        crate::swipe::hold(ui.ctx());
        if let Some(q) = ui.ctx().input(|i| i.pointer.latest_pos()) {
            to = ((q.x - at.x) / sw).clamp(0., 1.);
        }
    }
    to = (to + ui::slider_keys(ui, &re, step, step * 10.)).clamp(0., 1.);
    (to != f).then_some(to)
}

/// A value to step: "− 45 min +", held down it goes on counting. How far it goes now (0: not), and how wide it is.
#[allow(clippy::too_many_arguments)]
pub(crate) fn steps(ui: &mut egui::Ui, pg: &Pg, p: &Painter, id: &str, name: &str, at: Pos2, shown: &str, size: f32, view: Rect, now: f64) -> (i32, f32) {
    let (ctx, th) = (ui.ctx().clone(), pg.th);
    let held = egui::Id::unique(("spread-steps", id));
    let value = caps(shown, size, th.ink);
    let vw = value.width(p);
    let (box_, gap) = ((44f32).max(size), 0.3 * size);
    let r = Rect::from_min_size(pos2(at.x, at.y - 0.6 * size), vec2(2. * box_ + 2. * gap + vw, 1.2 * size));
    let k = shows(r, view);
    let (mut by, mut down) = (0, false);
    if k > 0. {
        let mut p = p.clone();
        p.multiply_opacity(k);
        for (dir, x, sign, word) in [(-1, r.left(), "\u{2212}", "less"), (1, r.right() - box_, "+", "more")] {
            let b = Rect::from_min_size(pos2(x, r.top()), vec2(box_, r.height()));
            let hr = ui::hit(ui, &format!("{id}-{word}"), b.intersect(view), &format!("{name}: {word}"));
            let lit = css(&ctx, held.with(word), hr.hovered(), 0.2, EASE);
            txt(sign, 0.8 * size, Fam::Mono, mix(th.ink(0.8), pg.acc, lit)).w(300.).ls(0.).paint(&p, pos2(if dir < 0 { b.left() } else { b.right() }, at.y), if dir < 0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER });
            let key = hr.clicked() && !hr.clicked_by(egui::PointerButton::Primary); // (Enter on it: one step)
            if key {
                by = dir;
            } else if hr.is_pointer_button_down_on() {
                down = true;
                let was = ctx.data(|d| d.get_temp::<(i32, f64, u32)>(held));
                let step = match was {
                    Some((d, due, n)) if d == dir => (now >= due).then(|| (if n > 5 { 5 } else { 1 }, n + 1, 0.11)),
                    _ => Some((1, 0, 0.45)),
                };
                if let Some((n_, n, wait)) = step {
                    by = dir * n_;
                    ctx.data_mut(|d| d.insert_temp(held, (dir, now + wait, n)));
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        on_base(&value, &p, r.left() + box_ + gap, at.y + 0.3 * size);
    }
    if !down {
        ctx.data_mut(|d| d.remove::<(i32, f64, u32)>(held));
    }
    (by, r.width())
}

/// A line to type in, in the pages' italics, a line in the mood's colour under it.
pub(crate) fn field(ui: &mut egui::Ui, pg: &Pg, id: egui::Id, words: &mut String, r: Rect, size: f32, hint: &str, view: Rect) -> Response {
    let f = ital("x", size, pg.th.ink).format();
    let hint = egui::RichText::new(hint).font(f.font_id.clone()).color(pg.th.ink(0.4));
    let mut look = |ui: &egui::Ui, t: &dyn egui::TextBuffer, _: f32| ui.fonts_mut(|fo| fo.layout_job(egui::text::LayoutJob::single_section(t.as_str().to_string(), f.clone())));
    let re = ui
        .scope(|ui| {
            crate::pages::field_look(ui, &pg.th);
            ui.set_clip_rect(view);
            ui.put(r, egui::TextEdit::singleline(words).id(id).font(f.font_id.clone()).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(r.width()).align(Align2::LEFT_CENTER).hint_text(hint).layouter(&mut look))
        })
        .inner;
    pg.p.with_clip_rect(view).hline(r.x_range(), r.bottom() + 1., Stroke::new(1., pg.acc));
    re
}

// ---------- the page itself ----------

impl App {
    /// Whether the new panels are picked (Settings › Panels; a TV's are always the cards beside its song: knobs.rs).
    pub(crate) fn experimental(&self) -> bool {
        self.knob(ROW) == LOOKS[1] && !self.phone.small
    }
    /// Whether they're the magazine's pages in this window: picked, and room for them (a small window: the cards; a phone
    /// draws its own: Spread.kt).
    pub(crate) fn magazine(&self, w: f32, h: f32) -> bool {
        !cfg!(target_os = "android") && !ui::upright(w, h) && w >= 900. && h >= 600. && self.experimental()
    }
    /// … and one is open now.
    pub(crate) fn spread_on(&self, w: f32, h: f32) -> bool {
        self.panel.is_some() && self.magazine(w, h)
    }

    /// The page's ground, under the header, the timeline and the bar: the page's colour over what plays behind it, soft at
    /// its two ends (Frosted panels: blurred, as the cards are).
    pub(crate) fn spread_under(&mut self, c: &Cx) {
        let open = self.spread_on(c.w, c.h);
        tidy(&c.ctx);
        let now = if open { self.panel } else { None };
        if self.spread.on != now {
            (self.spread.on, self.spread.t0) = (now, self.t);
            self.spread.moods = Default::default(); // (a mood tried on, the little pictures: with the page)
            if now.is_none() {
                WORDS.take(); // (up to 600 words' outlines, anew in 2 ms; and their pictures, kept by where the outlines were)
                DRAWN.take();
            }
        }
        let k = css(&c.ctx, egui::Id::unique("spread-ground"), open, 0.35, EASE);
        if k <= 0. {
            return;
        }
        let g = Geo::of(c.w, c.h, c.pad);
        let all = Rect::from_min_size(Pos2::ZERO, vec2(c.w, c.h));
        if crate::themes::look::frost(c, &c.p, all.expand(24.), 0., k) {
            return;
        }
        // (small words over a bright figure or a ring; over a background made of letters itself, deeper still)
        let deep = if self.background().starts_with("ASCII") { 0.9 } else { 0.8 };
        let bg = c.th.bg;
        ui::scrim(&c.p, Rect::from_min_max(all.min, pos2(c.w, g.t + 30.)), bg, 0., deep * k);
        c.p.rect_filled(Rect::from_min_max(pos2(0., g.t + 30.), pos2(c.w, g.b - 30.)), 0., fade(bg, deep * k));
        ui::scrim(&c.p, Rect::from_min_max(pos2(0., g.b - 30.), all.max), bg, deep * k, 0.);
    }

    /// The page open, over it all; `btn`: the header's button it opened from (a short line under it).
    pub(crate) fn spread(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, room: &mut u32, btn: Rect) {
        let pg = Pg::of(c, (self.t - self.spread.t0) as f32);
        if pg.age < 0.8 {
            c.ctx.request_repaint();
        }
        if btn.is_positive() {
            let k = pg.come(0., 0.35);
            c.p.hline(btn.center().x - 9. * k..=btn.center().x + 9. * k, btn.bottom() + 3., Stroke::new(2., pg.acc));
        }
        match self.panel {
            Some(Panel::Queue) => self.spread_queue(ui, c, &pg, acts, room),
            Some(Panel::Settings) => self.spread_settings(ui, c, &pg, acts, room),
            Some(Panel::Moods) => self.spread_moods(ui, c, &pg, acts, room),
            Some(Panel::Eq) => self.spread_sound(ui, c, &pg, acts),
            Some(Panel::Together) => self.spread_together(ui, c, &pg, acts),
            Some(Panel::Cast) => self.spread_playon(ui, c, &pg, acts, room),
            Some(Panel::Sync) => self.spread_sync(ui, c, &pg, acts),
            None => {}
        }
    }

    /// What's under the page asked for (home, the song's page another way): the page goes. (A card stands beside it.)
    pub(crate) fn spread_away(&mut self) {
        if self.spread.on.is_some() {
            self.panel = None;
        }
    }

    /// The top line's right end: Close.
    pub(crate) fn spread_close(&mut self, ui: &mut egui::Ui, pg: &Pg, col: Color32) {
        let t = pg.label("Close", col);
        let w = t.width(&pg.p);
        let r = Rect::from_min_max(pos2(pg.g.r - w - 12., pg.g.slug - 18.), pos2(pg.g.r + 12., pg.g.slug + 18.));
        let h = ui::hit(ui, "spread-close", r, "Close");
        let k = css(ui.ctx(), egui::Id::unique("spread-close-h"), h.hovered(), 0.3, EASE);
        pg.rise(&pg.p, &t, pos2(pg.g.r, pg.g.slug), Align2::RIGHT_CENTER, pg.k(0));
        if k > 0. {
            pg.p.hline(pg.g.r - w * k..=pg.g.r, pg.g.slug + 11., Stroke::new(1., col));
        }
        if h.clicked() {
            self.panel = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a title as wood type: its words all there and in order, the block no higher than asked, a short word narrower
    // rather than squashed flat, a very long one still broken in a moment; and what reads on what
    #[test]
    fn a_title_is_broken_into_lines_that_fill_the_block() {
        for t in ["Satellite Bloom", "Go", "The Very Long And Winding Road That Leads To Your Door And Then On Past It Again", "Ode"] {
            let (l, gap) = wood(t, 750., 450., 500.);
            assert_eq!(l.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(" "), t);
            let tall: f32 = l.iter().map(|x| x.1).sum::<f32>() + gap * (l.len() - 1) as f32;
            assert!(tall <= 501. && l.iter().all(|x| x.2 <= 750.5 && x.1 > 8.), "{t}: {tall} {l:?}");
        }
        assert!(wood("", 750., 450., 500.).0.is_empty());
        assert!(contrast(Color32::WHITE, Color32::BLACK) > 20.9 && reads(Color32::BLACK, Color32::DARK_GRAY, Color32::WHITE) == Color32::WHITE);
        assert_eq!(set_in("Low  tide 🔥 neon"), "LOW TIDE NEON");
    }
}
