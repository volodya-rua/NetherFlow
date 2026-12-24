// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Five of the app's lyrics looks for the overlay's line (Settings › Lyrics animation's own: lyrics/anim/easy.rs, echo.rs,
// stretch.rs), drawn with Direct2D, their times kept: Wave (the letters ride a wave running along the line, the word
// being sung lifted), Drift (each word at a depth of its own, sliding slowly, the one being sung coming forward on its
// block), Lens (the line in one row through a magnifying glass: the word being sung big in its middle, the others smaller,
// fainter and turned away), Echo (a word at a time in tall capitals: at its place across, or in the middle — the longest
// growing with a faint copy behind it, the word after it in a script in its split —, or the line built word by word in
// a round face) and Stretch (a block of heavy capitals, its letters stretching like rubber as they're sung). Each with
// the overlay's own light (the words sung and to come, in their colours), edge, backing and line after it; a line going
// fades as the others' do (Stretch's squashes flat as well). Where the app's looks turn in depth, Lens's words narrow
// as they turn and Stretch's block stays flat; Echo's worn print, the blocks' soft shadows and every glow are left out.

use super::*;
use std::cell::Cell;
use std::f32::consts::TAU;
use std::mem::ManuallyDrop;
use std::sync::OnceLock;

const LOOKS: [&str; 5] = ["Wave", "Drift", "Lens", "Echo", "Stretch"];
/// Lens: the words' size at 1 as a share of the line's (the word being sung 1.75 times it: a little over the line's).
const LENS: f32 = 1.15 / 1.75;
/// Room between words, in their size (Lens's row, Echo's rows).
const GAP_EM: f32 = 0.28;
/// Stretch: its letters a little narrower, the word beside the rows narrower still; room between a row's words (in its
/// ems), between rows (in the smaller row's letter heights), beside the side word (in the block's height); how much
/// taller a sung letter stretches, at most (2.5 times).
const SQ: f32 = 0.8;
const SIDE_SQ: f32 = 0.42;
const GAP: f32 = 0.26;
const ROW_GAP: f32 = 0.1;
const SIDE_GAP: f32 = 0.07;
const PULL: f32 = 1.5;

thread_local! {
    static LINES: RefCell<Vec<Made>> = const { RefCell::new(Vec::new()) };
    static FACES: RefCell<Vec<(&'static str, Option<Custom>)>> = const { RefCell::new(Vec::new()) };
    static DECK: RefCell<Option<ID2D1Layer>> = const { RefCell::new(None) };
    static COUNT: Cell<usize> = const { Cell::new(0) };
    static GLIDING: Cell<f64> = const { Cell::new(-1.) }; // (when a glide last set off, on the app's clock: Lens's)
}

// the look picked, when it's one of these
fn which(lk: &Look) -> Option<&'static str> {
    let a = ANIMS[(lk.anim as usize).min(ANIMS.len() - 1)];
    LOOKS.contains(&a).then_some(a)
}

/// One of these is picked: its words move (no picture of a line's still parts stands in for them).
pub(super) fn moving(lk: &Look) -> bool {
    which(lk).is_some()
}

/// One of these is picked and its line is out: its words move all the while the song plays, while they come in, and
/// while a glide set off (paused too) is on its way.
pub(super) fn busy(ui: &Ui) -> bool {
    let gliding = wall() - GLIDING.with(Cell::get) < 0.6;
    moving(&ui.look) && ui.vis.2 > 0. && ui.cur.as_ref().is_some_and(|l| ui.clock.2 || gliding || l.born.elapsed().as_secs_f32() < 2.)
}

/// One line in one of these looks, as draw() has it (`k` how far it has come in, or — `out` — gone): its backing, its
/// words, the line after it. False: another look is picked (draw() draws it).
pub(super) unsafe fn line(ui: &Ui, l: &Line, y: f32, a: f32, k: f32, out: bool, ink: [f32; 3]) -> bool {
    let Some(name) = which(&ui.look) else { return false };
    let e = smooth(k);
    let (wa, ba) = if out { (a * (1. - e), a * (1. - e)) } else { (a, a * e) }; // (its words come in their own way; the backing and the next line as the others')
    if wa.max(ba) <= 0.002 {
        return true;
    }
    let since = if out || !motion() { 1e4 } else { l.born.elapsed().as_secs_f32() };
    let gone = if !out { 0. } else if motion() { k * FADE } else { 1e4 };
    LINES.with(|m| {
        let mut m = m.borrow_mut();
        let i = made_for(&mut m, ui, l, name);
        let md = &mut m[i];
        backing(ui, l, y, if name == "Lens" { lens_span(ui, l, md, y) } else { md.span }, ba);
        match name {
            "Wave" => wave(ui, l, md, y, wa, ink, since),
            "Drift" => drift(ui, l, md, y, wa, ink, since),
            "Lens" => lens(ui, l, md, y, wa, ink),
            "Echo" => echo(ui, l, md, y, wa, ink),
            _ => stretch(ui, l, md, y, wa, ink, since, gone),
        }
    });
    next_line(ui, l, y, ba, ink);
    ui.rt.SetTransform(&Matrix3x2::identity());
    true
}

// ---- the app's curves and steps (lyrics/stage.rs, lyrics/anim.rs, stretch.rs: theirs are the song page's own) ----

// the page's cubic-bezier(x1, y1, x2, y2) at x (0…1)
fn bez(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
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

fn ez(e: [f32; 4], x: f32) -> f32 {
    bez(e[0], e[1], e[2], e[3], x)
}

const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.];
const IN_OUT: [f32; 4] = [0.42, 0., 0.58, 1.];
const EASE_IN: [f32; 4] = [0.42, 0., 1., 1.];

// the computer asks for no animations: entrances done, nothing moving (as the app's looks have it)
fn motion() -> bool {
    crate::cursor::motion()
}

// out to its 50 % and back, eased each half, `t` seconds in (the page's bob), over and over
fn bob(t: f32, dur: f32) -> f32 {
    if t < 0. {
        return 0.;
    }
    let u = (t / dur).fract();
    if u < 0.5 { ez(IN_OUT, u * 2.) } else { 1. - ez(IN_OUT, u * 2. - 1.) }
}

// rubber let go: 0 till `t` is past 0, then up to 1, a third past it and back, a wobble, still within a second
fn spr(t: f64) -> f32 {
    if t <= 0. {
        return 0.;
    }
    let (z, w, t) = (0.3f32, 12f32, t as f32);
    let wd = w * (1. - z * z).sqrt();
    1. - (-z * w * t).exp() * ((wd * t).cos() + z * w / wd * (wd * t).sin())
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

// eased out, 0…1 over `dur` seconds from `t0` (Echo's; less motion: there at once)
fn eased(t: f64, t0: f64, dur: f32) -> f32 {
    if !motion() {
        return (t >= t0) as u8 as f32;
    }
    ez([0.16, 1., 0.3, 1.], ((t - t0) as f32 / dur).clamp(0., 1.))
}

// a transition run from song time `at`, eased, 0…1 (0 till then; less motion: none)
fn after(at: f64, now: f64, dur: f32, e: [f32; 4]) -> f32 {
    if !motion() {
        return (now >= at) as u8 as f32;
    }
    if at.is_finite() { ez(e, ((now - at) / dur as f64) as f32) } else { 0. }
}

// numbers that look random, the same each time for the same seed
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    fn f(&mut self, a: f32, b: f32) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        a + (b - a) * ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

// a value gliding to where it's going (as a transition interrupted takes off from where it got to)
#[derive(Clone, Copy, Default)]
struct Glide {
    from: f32,
    to: f32,
    at: f64,
    dur: f32,
    e: [f32; 4],
}

impl Glide {
    fn get(&self, now: f64) -> f32 {
        if self.dur <= 0. || !motion() {
            return self.to;
        }
        self.from + (self.to - self.from) * ez(self.e, ((now - self.at) / self.dur as f64) as f32)
    }
    fn go(&mut self, to: f32, now: f64, dur: f32, e: [f32; 4]) {
        if to != self.to {
            *self = Glide { from: self.get(now), to, at: now, dur, e };
            GLIDING.with(|g| g.set(now));
        }
    }
    fn snap(v: f32) -> Glide {
        Glide { from: v, to: v, ..Default::default() }
    }
}

// seconds on the app's own clock (Lens's glides, as the app's: not the song's)
fn wall() -> f64 {
    static T0: OnceLock<Instant> = OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_secs_f64()
}

// ---- the line: its words, their times, its light ----

// the line's words, where each is in its text (UTF-16, as DirectWrite counts): the lyrics' own where they're the
// line's, else as spaces part them
fn words_of(text: &str, spans: Option<&Vec<(u32, u32)>>) -> Vec<(u32, u32)> {
    if let Some(sp) = spans {
        return sp.clone();
    }
    let (mut out, mut at, mut start) = (Vec::new(), 0u32, None);
    for c in text.chars() {
        if c.is_whitespace() {
            if let Some(s) = start.take() {
                out.push((s, at - s));
            }
        } else if start.is_none() {
            start = Some(at);
        }
        at += c.len_utf16() as u32;
    }
    if let Some(s) = start {
        out.push((s, at - s));
    }
    out
}

// each word's start and end on the song's clock: the lyrics' own (`timed`); else spread over the line's first 85 % by
// their lengths, as the app spreads words it has no times for
fn times_of(c: &Cur, words: &[(u32, u32)], timed: bool) -> Vec<(f64, f64)> {
    if timed && c.words.len() == words.len() {
        return (0..words.len()).map(|i| (c.words[i].1, word_end(&c.words, c.end, i))).collect();
    }
    let total = words.iter().map(|w| w.1).sum::<u32>().max(1) as f64;
    let end = if c.end.is_finite() && c.end > c.t { c.end } else { c.t + 0.25 * total };
    let span = (end - c.t) * 0.85;
    let mut acc = 0.;
    words
        .iter()
        .map(|w| {
            let a = c.t + span * acc / total;
            acc += w.1 as f64;
            (a, c.t + span * acc / total)
        })
        .collect()
}

// how far the light has got, as the overlay lights its line: None, the whole line lit (no word times); else the word
// it's in and how far through it (none before the first)
fn lit_now(ui: &Ui, l: &Line) -> Option<Option<(usize, f32)>> {
    l.spans.as_ref()?;
    Some(light(&l.cur.words, l.cur.end, ui.now()))
}

// a piece of word `w` (`part`: its share of the word, the reading way): lit up to the first share of it, dim from the
// second
fn lit_part(lit: Option<Option<(usize, f32)>>, w: usize, part: (f32, f32)) -> (f32, f32) {
    match lit {
        None => (1., 1.),
        Some(None) => (0., 0.),
        Some(Some((i, _))) if w < i => (1., 1.),
        Some(Some((i, _))) if w > i => (0., 0.),
        Some(Some((_, f))) => {
            let g = ((f - part.0) / (part.1 - part.0).max(1e-6)).clamp(0., 1.);
            (g, g)
        }
    }
}

// ---- a line made once for these looks ----

#[derive(Clone, PartialEq)]
struct Key {
    lay: usize,
    t: u64,
    size: u32,
    win: u32,
    h: u32,
    name: &'static str,
    font: usize,
}

// a piece of the line laid out alone (Wave's letters, Drift's words): its layout (the line's font and size), where its
// box goes on the line's, its text across its box, its box's height, its ink (left, top, right, bottom in its box), its
// word and its share of it (the reading way)
struct Piece {
    lay: IDWriteTextLayout,
    at: (f32, f32),
    x: (f32, f32),
    h: f32,
    ink: [f32; 4],
    word: usize,
    part: (f32, f32),
}

// a word alone in a face (Lens's, Echo's, Stretch's): its layout, its text across its box, its box's height, its ink
// (left, top, right, bottom in its box), its letters across (spaces left out) and (Stretch) each letter alone
struct Word {
    lay: IDWriteTextLayout,
    x: (f32, f32),
    h: f32,
    ink: [f32; 4],
    cl: Vec<(f32, f32)>,
    parts: Vec<Part>,
}

// a letter alone: its layout, where its box's left is in its word's box, its text across its own box
struct Part {
    lay: IDWriteTextLayout,
    at: f32,
    x: (f32, f32),
}

// a line as these looks draw it: what it's for, its place among the lines seen (Echo's turns), its random numbers, its
// direction, its size, its words and their times, its pieces or its words in the look's faces (Echo: Poster's, Bubble's
// and Waltz's), Lens's glides, the backing's left and right (as wide as the look's words are, still)
struct Made {
    key: Key,
    text: String,
    idx: usize,
    seed: u64,
    rtl: bool,
    fs: f32,
    words: Vec<(u32, u32)>,
    times: Vec<(f64, f64)>,
    pieces: Vec<Piece>,
    own: Vec<Word>,
    more: Vec<Word>,
    script: Vec<Word>,
    glide: Vec<[Glide; 4]>,
    row: Glide,
    span: (f32, f32),
}

impl Made {
    // how far word i is sung, 0…1
    fn p(&self, i: usize, now: f64) -> f32 {
        let (t0, t1) = self.times[i];
        ((now - t0) / (t1 - t0).max(0.05)).clamp(0., 1.) as f32
    }
    // the last word begun (none before any)
    fn sung(&self, now: f64) -> Option<usize> {
        (0..self.times.len()).rev().find(|&i| self.p(i, now) > 0.)
    }
    // word i's transitions as it starts and as it ends
    fn turns(&self, i: usize, now: f64, dur: f32, e: [f32; 4]) -> (f32, f32) {
        let (t0, t1) = self.times[i];
        (after(t0, now, dur, e), after(t1.max(t0 + 0.05), now, dur, e))
    }
    // its lift as it's sung (.3 s, springy)
    fn lift(&self, i: usize, now: f64) -> f32 {
        let (a, b) = self.turns(i, now, 0.3, [0.3, 1.6, 0.5, 1.]);
        a - b
    }
    // the poster looks' block under the word being sung: how far it has swept in (.3 s from the word's start; gone at once
    // after it)
    fn block(&self, i: usize, now: f64) -> f32 {
        let p = self.p(i, now);
        if p <= 0. || p >= 1. {
            return 0.;
        }
        after(self.times[i].0, now, 0.3, [0.2, 0.9, 0.3, 1.15])
    }
}

// this line's, made now if it isn't yet (four kept: the line, the one going, and two before)
unsafe fn made_for(m: &mut Vec<Made>, ui: &Ui, l: &Line, name: &'static str) -> usize {
    let key = Key { lay: l.layout.as_raw() as usize, t: l.cur.t.to_bits(), size: ui.look.size.to_bits(), win: ui.win.0.to_bits(), h: l.h.to_bits(), name, font: ui.font.as_ref().map_or(0, |f| f.coll.as_raw() as usize) };
    if let Some(i) = m.iter().position(|x| x.key == key && x.text == l.cur.text) {
        return i;
    }
    let idx = m.iter().find(|x| x.text == l.cur.text && x.key.t == key.t).map(|x| x.idx).unwrap_or_else(|| COUNT.with(|c| {
        c.set(c.get() + 1);
        c.get()
    }));
    if m.len() >= 4 {
        m.remove(0);
    }
    m.push(make(ui, l, name, key, idx));
    m.len() - 1
}

// every one, or none
fn all<T>(v: impl Iterator<Item = Option<T>>) -> Vec<T> {
    v.collect::<Option<Vec<T>>>().unwrap_or_default()
}

unsafe fn make(ui: &Ui, l: &Line, name: &'static str, key: Key, idx: usize) -> Made {
    let text = l.cur.text.clone();
    let rtl = crate::fonts::rtl(&text);
    let mut fs = ui.look.size;
    let _ = l.layout.GetFontSize(0, &mut fs, None); // (shrunk to fit, maybe)
    let words = words_of(&text, l.spans.as_ref());
    let times = times_of(&l.cur, &words, l.spans.is_some());
    let seed = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) ^ l.cur.t.to_bits();
    let span = across(ui.win.0, l.w, ui.look.align);
    let mut md = Made { key, text, idx, seed, rtl, fs, words, times, pieces: vec![], own: vec![], more: vec![], script: vec![], glide: vec![], row: Glide::default(), span };
    let utf = wide(&md.text);
    let own: Vec<Vec<u16>> = md.words.iter().map(|w| utf.get(w.0 as usize..(w.0 + w.1) as usize).unwrap_or_default().to_vec()).collect();
    let caps: Vec<Vec<u16>> = own.iter().map(|w| wide(&String::from_utf16_lossy(w).to_uppercase())).collect();
    let (room, cx) = (ui.win.0 - 120., ui.win.0 / 2.);
    match name {
        "Wave" => md.pieces = pieces(ui, l, &md.words, true, fs, rtl),
        "Drift" => {
            md.pieces = pieces(ui, l, &md.words, false, fs, rtl);
            md.span = across(ui.win.0, drift_wide(l, &md).min(room), ui.look.align);
        }
        "Lens" => {
            let p = fs * LENS;
            if let Some(f) = ui.format(p, &md.text) {
                md.own = all(own.iter().map(|w| alone(&ui.dw, &f, w, false)));
            }
        }
        "Echo" => {
            md.own = faces(ui, "Poster", fs, &caps, &md.text, false);
            md.more = faces(ui, "Bubble", fs, &caps, &md.text, false);
            md.script = faces(ui, "Waltz", fs, &own, &md.text, false);
            let half = match way(idx, md.own.len()) {
                Way::March => 0.46 * room,
                Way::Centre => md.own.iter().map(|o| (o.ink[2] - o.ink[0]) * echo_k(o, l.h, room, false)).fold(0f32, f32::max) / 2.,
                Way::Build => {
                    let ws: Vec<f32> = md.more.iter().map(|o| o.x.1 - o.x.0).collect();
                    let (_, rs) = build_fit(&ws, md.more.first().map_or(1., |o| o.h), fs, l.h, 0.84 * room);
                    rs.iter().map(|r| r.2).fold(0f32, f32::max) / 2.
                }
            };
            md.span = (cx - half, cx + half);
        }
        _ => {
            md.own = faces(ui, "Wide", fs, &caps, &md.text, true);
            if let Some((_, bk)) = stretch_block(&md, l.h, room) {
                md.span = (cx - bk.bw / 2., cx + bk.bw / 2.);
            }
        }
    }
    md
}

// a layout's letters (DirectWrite's clusters) in the text's order: where each starts and how long, its box's left and
// top, its width, whether it's a space
unsafe fn clusters(lay: &IDWriteTextLayout) -> Vec<(u32, u32, f32, f32, f32, bool)> {
    let mut n = 0u32;
    let _ = lay.GetClusterMetrics(None, &mut n);
    let mut cm = vec![DWRITE_CLUSTER_METRICS::default(); n as usize];
    if n == 0 || lay.GetClusterMetrics(Some(&mut cm), &mut n).is_err() {
        return vec![];
    }
    let mut at = 0u32;
    cm.iter()
        .map(|c| {
            let (mut x, mut y, mut m) = (0f32, 0f32, DWRITE_HIT_TEST_METRICS::default());
            let _ = lay.HitTestTextPosition(at, false.into(), &mut x, &mut y, &mut m);
            let r = (at, c.length as u32, m.left, m.top, m.width, c._bitfield & 2 != 0);
            at += c.length as u32;
            r
        })
        .collect()
}

// a layout's rows: each one's top and baseline (down from its top)
unsafe fn rows_of(lay: &IDWriteTextLayout) -> Vec<(f32, f32)> {
    let mut n = 0u32;
    let _ = lay.GetLineMetrics(None, &mut n);
    let mut lm = vec![DWRITE_LINE_METRICS::default(); n.max(1) as usize];
    if lay.GetLineMetrics(Some(&mut lm), &mut n).is_err() {
        return vec![(0., 0.)];
    }
    let mut top = 0.;
    lm.iter()
        .take(n.max(1) as usize)
        .map(|r| {
            let v = (top, r.baseline);
            top += r.height;
            v
        })
        .collect()
}

// laid out with nothing cut (a piece is as wide as it is)
unsafe fn plain(lay: &IDWriteTextLayout) {
    let _ = lay.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_NONE, delimiter: 0, delimiterCount: 0 }, None::<&IDWriteInlineObject>);
}

// `text` laid out alone in `f`, its box as wide as it is: the layout and its text's left and width
unsafe fn laid(dw: &IDWriteFactory, f: &IDWriteTextFormat, text: &[u16]) -> Option<(IDWriteTextLayout, DWRITE_TEXT_METRICS)> {
    let lay = dw.CreateTextLayout(text, f, 1e5, 1e4).ok()?;
    plain(&lay);
    let mut m = DWRITE_TEXT_METRICS::default();
    lay.GetMetrics(&mut m).ok()?;
    lay.SetMaxWidth(m.widthIncludingTrailingWhitespace + 2.).ok()?;
    lay.SetMaxHeight(m.height.max(1.)).ok()?;
    lay.GetMetrics(&mut m).ok()?;
    Some((lay, m))
}

// the line's letters (`letters`; a line read right to left — its letters joined — by its words) or its words, each laid
// out alone at its place on the line's rows
unsafe fn pieces(ui: &Ui, l: &Line, words: &[(u32, u32)], letters: bool, fs: f32, rtl: bool) -> Vec<Piece> {
    let Some(f) = ui.format(fs, &l.cur.text) else { return vec![] };
    let (text, rows, mut cs) = (wide(&l.cur.text), rows_of(&l.layout), clusters(&l.layout));
    let most = l.layout.GetMaxWidth() + 0.5;
    cs.retain(|c| c.2 + c.4 <= most); // (none past a line trimmed to fit)
    // (each word's left and right on the line, and its row's top)
    let boxes: Vec<(f32, f32, f32)> = words
        .iter()
        .map(|&(s, n)| cs.iter().filter(|c| c.0 >= s && c.0 < s + n && !c.5).fold((f32::MAX, f32::MIN, 0f32), |b, c| (b.0.min(c.2), b.1.max(c.2 + c.4), c.3)))
        .collect();
    let list: Vec<(u32, u32, f32, f32, f32)> = if letters && !rtl {
        cs.iter().filter(|c| !c.5 && c.4 > 0.).map(|c| (c.0, c.1, c.2, c.3, c.4)).collect()
    } else {
        words.iter().zip(&boxes).filter(|(_, b)| b.0 < b.1).map(|(&(s, n), b)| (s, n, b.0, b.2, b.1 - b.0)).collect()
    };
    list.into_iter()
        .filter_map(|(s, n, left, top, w)| {
            let (lay, m) = laid(&ui.dw, &f, text.get(s as usize..(s + n) as usize)?)?;
            let row = rows.iter().rev().find(|r| r.0 <= top + 0.5).copied().unwrap_or((0., 0.));
            let base = rows_of(&lay).first().map_or(0., |r| r.1);
            let wi = words.iter().rposition(|x| x.0 <= s).unwrap_or(0);
            let (a, b) = boxes.get(wi).filter(|b| b.0 < b.1).map_or((left, left + w), |b| (b.0, b.1));
            let span = (b - a).max(1e-3);
            let part = if rtl { ((b - left - w) / span, (b - left) / span) } else { ((left - a) / span, (left + w - a) / span) };
            let o = lay.GetOverhangMetrics().ok()?;
            let ink = [-o.left, -o.top, m.widthIncludingTrailingWhitespace + 2. + o.right, m.height.max(1.) + o.bottom];
            Some(Piece { lay, at: (left - m.left, row.0 + row.1 - base), x: (m.left, m.left + m.width), h: m.height, ink, word: wi, part: (part.0.clamp(0., 1.), part.1.clamp(0., 1.)) })
        })
        .collect()
}

// a word alone in `f`: its layout, its ink, its letters (and, `parts`, each letter alone)
unsafe fn alone(dw: &IDWriteFactory, f: &IDWriteTextFormat, text: &[u16], parts: bool) -> Option<Word> {
    let (lay, m) = laid(dw, f, text)?;
    let o = lay.GetOverhangMetrics().ok()?;
    let bw = m.widthIncludingTrailingWhitespace + 2.;
    let ink = [-o.left, -o.top, bw + o.right, m.height.max(1.) + o.bottom];
    let cs: Vec<_> = clusters(&lay).into_iter().filter(|c| !c.5).collect();
    let cl = cs.iter().map(|c| (c.2, c.2 + c.4)).collect();
    let parts = if parts {
        all(cs.iter().map(|c| {
            let (p, pm) = laid(dw, f, text.get(c.0 as usize..(c.0 + c.1) as usize)?)?;
            Some(Part { lay: p, at: c.2 - pm.left, x: (pm.left, pm.left + pm.width) })
        }))
    } else {
        vec![]
    };
    Some(Word { lay, x: (m.left, m.left + m.width), h: m.height, ink, cl, parts })
}

// one of the app's faces (Poster, Bubble, Waltz, Wide: their Latin letters, loaded once) at `size` for a line `text` —
// the system's, bold, for a line in another script (as the overlay's own font has it)
unsafe fn face(ui: &Ui, pair: &'static str, size: f32, text: &str) -> Option<IDWriteTextFormat> {
    FACES.with(|f| {
        let mut f = f.borrow_mut();
        if !f.iter().any(|x| x.0 == pair) {
            let data = crate::fonts::chain(crate::fonts::pair_k(pair), 0, 0).into_iter().find_map(crate::fonts::opened);
            f.push((pair, data.and_then(|d| custom(&ui.dw, (*d.font).as_ref()))));
        }
        let own = f.iter().find(|x| x.0 == pair).and_then(|x| x.1.as_ref()).filter(|_| crate::fonts::script(text).is_none());
        let (fam, coll, weight) = match own {
            Some(c) => (c.family.as_str(), Some(&c.coll), DWRITE_FONT_WEIGHT_NORMAL),
            None => ("Segoe UI Variable Display", None, DWRITE_FONT_WEIGHT_BOLD),
        };
        let fm = ui.dw.CreateTextFormat(&HSTRING::from(fam), coll, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &HSTRING::from("en-us")).ok()?;
        let _ = fm.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        if crate::fonts::rtl(text) {
            let _ = fm.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
        }
        Some(fm)
    })
}

// the words in one of those faces, each alone
unsafe fn faces(ui: &Ui, pair: &'static str, size: f32, words: &[Vec<u16>], text: &str, parts: bool) -> Vec<Word> {
    let Some(f) = face(ui, pair, size, text) else { return vec![] };
    all(words.iter().map(|w| alone(&ui.dw, &f, w, parts)))
}

// pieces by the row they're on (their tops), each row's left to right
fn rows_in(ps: &[Piece]) -> Vec<Vec<usize>> {
    let mut rows: Vec<(f32, Vec<usize>)> = Vec::new();
    for (j, p) in ps.iter().enumerate() {
        match rows.iter_mut().find(|r| (r.0 - p.at.1).abs() < 1.) {
            Some(r) => r.1.push(j),
            None => rows.push((p.at.1, vec![j])),
        }
    }
    rows.into_iter()
        .map(|(_, mut r)| {
            r.sort_by(|&a, &b| (ps[a].at.0 + ps[a].x.0).total_cmp(&(ps[b].at.0 + ps[b].x.0)));
            r
        })
        .collect()
}

// ---- drawing ----

// a piece's edge (Overlay text edge, its colour and width), each copy by `text` moved by its offset: Outline's in a
// layer the piece's size (`b`, in its own space), at its strength
unsafe fn edge(ui: &Ui, a: f32, b: D2D_RECT_F, text: impl Fn(f32, f32)) {
    let (copies, layer) = edge_copies(ui.look.edge, ui.look.edge_w, &SOFT.1, SOFT.0);
    if copies.is_empty() {
        return;
    }
    let c = ui.look.edge_rgb;
    if layer {
        ui.rt.PushLayer(&D2D1_LAYER_PARAMETERS { contentBounds: b, maskTransform: Matrix3x2::identity(), opacity: a, ..Default::default() }, &ui.layer);
    }
    for (dx, dy, k) in copies {
        ui.br.SetColor(&rgba(c[0], c[1], c[2], if layer { k } else { k * a }));
        text(dx, dy);
    }
    if layer {
        ui.rt.PopLayer();
    }
}

fn stop(p: f32, c: ([f32; 3], f32)) -> D2D1_GRADIENT_STOP {
    D2D1_GRADIENT_STOP { position: p, color: rgba(c.0[0], c.0[1], c.0[2], c.1) }
}

// a piece's words (its box at 0, 0 in the transform set; `x` its text across): lit to `g.0` of it, dim from `g.1` (the
// reading way — from its right in a line read right to left), each a colour and its strength
unsafe fn fill(ui: &Ui, lay: &IDWriteTextLayout, x: (f32, f32), lit: ([f32; 3], f32), dim: ([f32; 3], f32), g: (f32, f32), rtl: bool) {
    let (rt, br, o) = (&ui.rt, &ui.br, Vector2 { X: 0., Y: 0. });
    let solid = |c: ([f32; 3], f32)| {
        br.SetColor(&rgba(c.0[0], c.0[1], c.0[2], c.1));
        rt.DrawTextLayout(o, lay, br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
    };
    if g.0 >= 1. || lit == dim {
        return solid(lit);
    }
    if g.1 <= 0. {
        return solid(dim);
    }
    let (s, e) = if rtl { (x.1, x.0) } else { (x.0, x.1) };
    let stops = [stop(0., lit), stop(g.0, lit), stop(g.1.max(g.0 + 1e-4).min(1.), dim), stop(1., dim)];
    let Ok(sc) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return solid(lit) };
    let Ok(gb) = rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: s, Y: 0. }, endPoint: Vector2 { X: e, Y: 0. } }, None, &sc) else { return solid(lit) };
    rt.DrawTextLayout(o, lay, &gb, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
}

// one piece through `m`: its edge (not under Echo's faint copy: `edged`) as wide on the screen as it's picked however
// big or stretched the piece is drawn, then its words lit to `g` (`cols`: the lit and the dim colours, each with its
// strength), `x` its text across its box, `h` its box's height, `a` its strength
#[allow(clippy::too_many_arguments)]
unsafe fn put(ui: &Ui, m: &Matrix3x2, lay: &IDWriteTextLayout, x: (f32, f32), h: f32, a: f32, cols: [([f32; 3], f32); 2], g: (f32, f32), rtl: bool, edged: bool) {
    if a <= 0.002 {
        return;
    }
    ui.rt.SetTransform(m);
    if edged {
        let (sx, sy) = (m.M11.hypot(m.M12).max(1e-3), m.M21.hypot(m.M22).max(1e-3));
        let p = 2. * ui.look.edge_w + 3.;
        let b = D2D_RECT_F { left: x.0 - p / sx, top: -p / sy, right: x.1 + p / sx, bottom: h + p / sy };
        edge(ui, a, b, |dx, dy| ui.rt.DrawTextLayout(Vector2 { X: dx / sx, Y: dy / sy }, lay, &ui.br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP));
    }
    fill(ui, lay, x, cols[0], cols[1], g, rtl);
}

// moved by `d`
fn moved(d: (f32, f32)) -> Matrix3x2 {
    turn(1., 0., (0., 0.), d)
}

// grown `sx` across and `sy` down, its point `p` (in its own space) put at `at`
fn placed(sx: f32, sy: f32, p: (f32, f32), at: (f32, f32)) -> Matrix3x2 {
    Matrix3x2 { M11: sx, M12: 0., M21: 0., M22: sy, M31: at.0 - p.0 * sx, M32: at.1 - p.1 * sy }
}

// the soft backing behind the look's words and the line after it (as draw()'s: rings a little apart, for a soft edge),
// `span` across the look's words
unsafe fn backing(ui: &Ui, l: &Line, y: f32, span: (f32, f32), a: f32) {
    let lk = &ui.look;
    if !lk.backing || a <= 0.002 {
        return;
    }
    let ny = y + l.h + lk.gap;
    let (nl, nr) = if l.next.is_some() { across(ui.win.0, l.next_w, lk.align) } else { span };
    let (left, right, bottom) = (span.0.min(nl), span.1.max(nr), if l.next.is_some() { ny + l.next_h } else { y + l.h });
    let (c, ra) = (lk.back.of(ui.col), rings(lk.see));
    ui.rt.SetTransform(&Matrix3x2::identity());
    let first = D2D_RECT_F { left: left - lk.pad, top: y - 2., right: right + lk.pad, bottom: bottom + 2. };
    if super::super::frost::mark(&ui.rt, &[(first, lk.corner)], a / lk.ink, ui.scale, ui.win) {
        return; // (Overlay frost: its box, as much of it as shows — only marked: draw()'s picture has it)
    }
    for (i, r) in ra.iter().enumerate() {
        let g = i as f32 * 2.;
        ui.br.SetColor(&rgba(c[0], c[1], c[2], r * a));
        let rect = D2D_RECT_F { left: left - lk.pad - g, top: y - 2. - g, right: right + lk.pad + g, bottom: bottom + 2. + g };
        ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: lk.corner + g, radiusY: lk.corner + g }, &ui.br);
    }
}

// the line after it, fainter, smaller, under it (as draw()'s)
unsafe fn next_line(ui: &Ui, l: &Line, y: f32, a: f32, ink: [f32; 3]) {
    let (lk, rt, br) = (&ui.look, &ui.rt, &ui.br);
    let Some(n) = &l.next else { return };
    if a <= 0.002 {
        return;
    }
    rt.SetTransform(&Matrix3x2::identity());
    let (nx, ny) = (across(ui.win.0, l.next_w, lk.align).0.round(), y + l.h + lk.gap);
    ui.edge(a, &SOFT_NEXT.1, SOFT_NEXT.0, |dx, dy| rt.DrawTextLayout(Vector2 { X: nx + dx, Y: ny + dy }, n, br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP));
    let c = lk.next_rgb.unwrap_or(ink);
    br.SetColor(&rgba(c[0], c[1], c[2], a * lk.nink));
    rt.DrawTextLayout(Vector2 { X: nx, Y: ny }, n, br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
}

// the poster looks' block under the word being sung (Drift's, Lens's), through `m`: on its box `b` (left, top, right,
// bottom in its own space; `em` its size there), turned -2.5° and swept in to `k` from its start (its right, read
// right to left), in the tile's colour (Pop's: the mood's, or white)
#[allow(clippy::too_many_arguments)]
unsafe fn block(ui: &Ui, m: &Matrix3x2, b: (f32, f32, f32, f32), em: f32, k: f32, rtl: bool, tile: [f32; 3], a: f32) {
    let r = D2D_RECT_F { left: b.0 - 0.14 * em, top: b.1 + 0.04 * em, right: b.2 + 0.14 * em, bottom: b.3 };
    let o = (if rtl { r.right } else { r.left }, (r.top + r.bottom) / 2.);
    let sweep = Matrix3x2 { M11: k, M12: 0., M21: 0., M22: 1., M31: o.0 * (1. - k), M32: 0. };
    ui.rt.SetTransform(&then(&then(&turn(1., -2.5, o, (0., 0.)), &sweep), m)); // (turned, then swept: the page's)
    ui.br.SetColor(&rgba(tile[0], tile[1], tile[2], a));
    ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 0.12 * em, radiusY: 0.12 * em }, &ui.br);
}

// the tile's colour and the words' on it (black on a light tile, white on a dark one), as Pop's
fn tile(ui: &Ui) -> ([f32; 3], [f32; 3]) {
    let t = if ui.look.white { [1.; 3] } else { ui.col };
    (t, if 0.299 * t[0] + 0.587 * t[1] + 0.114 * t[2] > 0.6 { [0.; 3] } else { [1.; 3] })
}

// ---- Wave ----

// the letters ride a wave running along the line (each 0.075 s after the one before, 1.5 s up and down), each word
// popping in as Classic's do and lifted as it's sung, its letters with it
unsafe fn wave(ui: &Ui, l: &Line, md: &Made, y: f32, a: f32, ink: [f32; 3], since: f32) {
    let (lk, now, fs) = (&ui.look, ui.now(), md.fs);
    let x = across(ui.win.0, l.w, lk.align).0.round();
    let (lit, dim) = (lit_now(ui, l), (lk.dim_rgb.unwrap_or(ink), lk.dim));
    let phase = if motion() { (now - l.cur.t) as f32 } else { 1e4 };
    // (each word's middle: its letters' boxes')
    let mut mid = vec![(f32::MAX, f32::MAX, f32::MIN, f32::MIN); md.words.len()];
    for p in &md.pieces {
        if let Some(b) = mid.get_mut(p.word) {
            *b = (b.0.min(p.at.0 + p.x.0), b.1.min(p.at.1), b.2.max(p.at.0 + p.x.1), b.3.max(p.at.1 + p.h));
        }
    }
    for (kk, p) in md.pieces.iter().enumerate() {
        let i = p.word;
        let e = bez(0.2, 0.9, 0.3, 1., (since - i as f32 * 0.018) / 0.4);
        let lf = md.lift(i, now);
        let b = mid.get(i).copied().unwrap_or((p.at.0 + p.x.0, p.at.1, p.at.0 + p.x.1, p.at.1 + p.h));
        let c = (x + (b.0 + b.2) / 2., y + (b.1 + b.3) / 2.);
        let span = turn(1. + 0.04 * lf, 0., c, (0., -0.05 * fs * lf + (1. - e) * 0.306 * fs));
        let v = bob(phase + kk as f32 * 0.075, 1.5);
        let o = (x + p.at.0, y + p.at.1);
        let lc = (o.0 + (p.x.0 + p.x.1) / 2., o.1 + p.h / 2.);
        let m = then(&then(&moved(o), &turn(1., -4. * v, lc, (0., -0.16 * fs * v))), &span);
        let al = a * e.clamp(0., 1.);
        put(ui, &m, &p.lay, p.x, p.h, al, [(ink, al), (dim.0, al * dim.1)], lit_part(lit, i, p.part), md.rtl, true);
    }
}

// ---- Drift ----

// each word at a depth of its own (seen 0.86 to 1.06 times as big, never two alike side by side), sliding slowly — the
// nearer the more — and the whole a little; in from the depth one after another; the one being sung coming forward on
// its block, and back once it's sung
unsafe fn drift(ui: &Ui, l: &Line, md: &Made, y: f32, a: f32, ink: [f32; 3], since: f32) {
    let (lk, now, fs) = (&ui.look, ui.now(), md.fs);
    let x = across(ui.win.0, l.w, lk.align).0.round();
    let (lit, dim, (tile, on)) = (lit_now(ui, l), (lk.dim_rgb.unwrap_or(ink), lk.dim), tile(ui));
    let d = 7. * fs;
    let z = |k: f32| d * (1. - 1. / k);
    let u0 = Rng::new(md.seed).f(0., 1.);
    let size = |i: usize| lerp(0.86, 1.06, (u0 + i as f32 * 0.618_034).fract());
    let t = now as f32;
    let sw = |p: f32, ph: f32| if motion() { (t * TAU / p + ph).sin() } else { 0. };
    let par = (0.14 * sw(26., 0.), 0.07 * sw(19., 1.3));
    let whole = (0.05 * sw(23., 0.4) * fs, 0.035 * sw(17., 2.1) * fs);
    // (a little more room between the words, for their depths: each row spread from where its alignment holds it)
    let mut shift = vec![0f32; md.pieces.len()];
    for r in rows_in(&md.pieces) {
        for (q, &j) in r.iter().enumerate() {
            shift[j] = (q as f32 - (r.len() - 1) as f32 * lk.align) * 0.16 * fs;
        }
    }
    // (that line, wider than the overlay's room, fitted in it as a whole — as the app fits it in its stage —, about
    // where its alignment holds it)
    let f = ((ui.win.0 - 120.) / drift_wide(l, md)).min(1.);
    let held = (ui.win.0 * lk.align + 60. * (1. - 2. * lk.align), y + l.h / 2.);
    let fit = placed(f, f, held, held);
    let mut ws: Vec<(usize, f32, f32, f32, f32)> = md
        .pieces
        .iter()
        .enumerate()
        .map(|(j, p)| {
            let i = p.word;
            let e = ez([0.25, 0.8, 0.3, 1.], (since - i as f32 * 0.045) / 0.7);
            let (ta, tb) = md.turns(i, now, 0.5, [0.25, 0.8, 0.3, 1.]);
            let (k, lw) = (size(i), (ta - tb).clamp(0., 1.));
            (j, k, lw, e, lerp(z(k), z(1.1), lw) - 2. * fs * (1. - e))
        })
        .collect();
    ws.sort_by(|p, q| p.4.total_cmp(&q.4)); // (the far ones first)
    for &(j, k, lw, e, zz) in &ws {
        let p = &md.pieces[j];
        let i = p.word;
        let mut r = Rng::new(md.seed ^ (i as u64 + 1).wrapping_mul(0x2545_F491_4F6C_DD1D));
        let mine = (0.035 * sw(r.f(9., 15.), r.f(0., TAU)) * fs, 0.03 * sw(r.f(11., 17.), r.f(0., TAU)) * fs);
        let sc = d / (d - zz);
        let o = (x + shift[j] + p.at.0, y + p.at.1);
        let bc = (o.0 + (p.x.0 + p.x.1) / 2., o.1 + p.h / 2.);
        let dz = z(k) - z(0.86);
        let c = (bc.0 + (par.0 * dz + whole.0 + mine.0) * sc, bc.1 + (par.1 * dz + whole.1 + mine.1 + 0.4 * fs * (1. - e)) * sc);
        // (kept in the window, its block's room too from a little before it's sung till a little after)
        let (t0, t1) = md.times[i];
        let wb = ez(EASE, ((now - t0) as f32 + 0.3) / 0.3).min(1. - ez(EASE, (now - t1.max(t0 + 0.05)) as f32 / 0.5));
        let m = kept(ui, &then(&then(&moved(o), &turn(sc, 0., bc, (c.0 - bc.0, c.1 - bc.1))), &fit), p, fs, md.rtl, wb);
        // (the far ones fainter, every one sharp; the one being sung dark where its block has swept in under it)
        let al = a * lerp(0.7, 1., (k - 0.86) / 0.2).max(lw) * e.clamp(0., 1.);
        let kin = md.block(i, now);
        if kin > 0.001 {
            block(ui, &m, (p.x.0, 0., p.x.1, p.h), fs, kin, md.rtl, tile, a * e.clamp(0., 1.));
            put(ui, &m, &p.lay, p.x, p.h, al, [(on, al), (ink, al)], (kin, kin), md.rtl, false);
        } else {
            put(ui, &m, &p.lay, p.x, p.h, al, [(ink, al), (dim.0, al * dim.1)], lit_part(lit, i, p.part), md.rtl, true);
        }
    }
}

// Drift's line with its words a little further apart (0.16 of their size more between each two, for their depths): how
// wide it is (the overlay's line, and the most room added in a row)
fn drift_wide(l: &Line, md: &Made) -> f32 {
    let most = rows_in(&md.pieces).iter().map(|r| r.len()).max().unwrap_or(1);
    l.w + 0.16 * md.fs * most.saturating_sub(1) as f32
}

// Drift: word `p`'s place `m` moved just enough to keep its ink, with its edge, inside the window wherever its depth,
// drift and size take it — and its block (`em` its size in its own space), whole, while `wb` says (from a little before
// its word is sung till a little after: so the word never jumps as its block comes and goes)
fn kept(ui: &Ui, m: &Matrix3x2, p: &Piece, em: f32, rtl: bool, wb: f32) -> Matrix3x2 {
    let keep = 2. + ui.look.edge_w;
    let at = |x: f32, y: f32| (x * m.M11 + y * m.M21 + m.M31, x * m.M12 + y * m.M22 + m.M32);
    let span = |q: [(f32, f32); 4]| q.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(a, b, c, d), v| (a.min(v.0), b.min(v.1), c.max(v.0), d.max(v.1)));
    let i = p.ink;
    let mut b = span([at(i[0], i[1]), at(i[2], i[1]), at(i[0], i[3]), at(i[2], i[3])]);
    if wb > 0. {
        // (block()'s, swept all the way in: turned -2.5° about its near end's middle)
        let r = (p.x.0 - 0.14 * em, 0.04 * em, p.x.1 + 0.14 * em, p.h);
        let o = (if rtl { r.2 } else { r.0 }, (r.1 + r.3) / 2.);
        let (sn, cs) = (-2.5f32).to_radians().sin_cos();
        let tip = |x: f32, y: f32| at(o.0 + (x - o.0) * cs - (y - o.1) * sn, o.1 + (x - o.0) * sn + (y - o.1) * cs);
        let k = span([tip(r.0, r.1), tip(r.2, r.1), tip(r.0, r.3), tip(r.2, r.3)]);
        b = (lerp(b.0, b.0.min(k.0), wb), lerp(b.1, b.1.min(k.1), wb), lerp(b.2, b.2.max(k.2), wb), lerp(b.3, b.3.max(k.3), wb));
    }
    let (dx, dy) = kept_by(ui.win, keep, b);
    Matrix3x2 { M31: m.M31 + dx, M32: m.M32 + dy, ..*m }
}

// how far to move something whose ink spans `b` (left, top, right, bottom) to have it `keep` inside a window `win` big:
// back in at whichever side it's out, not at all where it's in
fn kept_by(win: (f32, f32), keep: f32, b: (f32, f32, f32, f32)) -> (f32, f32) {
    ((keep - b.0).max(0.) + (win.0 - keep - b.2).min(0.), (keep - b.1).max(0.) + (win.1 - keep - b.3).min(0.))
}

// ---- Lens ----

/// Lens's sizes for the word on `k` of words `w` wide at 1 em (`px`; with `gap` between): the sung word's fit and the
/// others', each word's middle along the row, the row's width, and the row's move to put the sung word in the middle of
/// a `deck` that wide (easy.rs's lens_lay).
fn lens_lay(w: &[f32], gap: f32, k: usize, deck: f32, px: f32) -> (f32, f32, Vec<f32>, f32, f32) {
    let n = w.len();
    let d = |i: usize| (i as f32 - k as f32).abs();
    let z = |i: usize, fit: f32, rest: f32| (1.75 - d(i).min(3.) * 0.32) * if i == k { fit } else { rest };
    let width = |fit: f32, rest: f32| (0..n).map(|i| w[i] * z(i, fit, rest)).sum::<f32>() + gap * n.saturating_sub(1) as f32;
    let mut fit = (deck * 0.9 / (w[k] * 1.75).max(1e-3)).min(1.);
    let (safe, floor, gaps) = (deck * 0.9, if deck < 600. { 0.45 } else { 0.6 }, gap * n.saturating_sub(1) as f32);
    let (w1, wk) = (width(fit, 1.), w[k] * 1.75 * fit);
    let others = w1 - wk - gaps;
    let mut rest = 1.;
    if w1 > safe && others > 0. {
        rest = ((safe - wk - gaps) / others).min(1.).max(floor);
        if rest == floor && n <= 6 {
            fit *= ((safe - gaps - floor * others) / wk).min(1.).max(0.7);
        }
    }
    let mut xs = Vec::with_capacity(n);
    let mut x = 0.;
    for i in 0..n {
        let ww = w[i] * z(i, fit, rest);
        xs.push(x + ww * 0.5);
        x += ww + gap;
    }
    let big = x - gap;
    let half = safe * 0.5 - z(k, fit, rest) * px * 0.14;
    let (lo, hi) = ((half - big).min(-half), (half - big).max(-half));
    let tr = (-xs[k]).clamp(lo, hi);
    (fit, rest, xs, big, tr)
}

// Lens's deck: what a long line can't fit fades out at its sides (4 % of it), never cut in half — a layer whose
// strength runs so across; its brush kept till it's taken off
unsafe fn deck(ui: &Ui, dl: f32, dr: f32) -> Option<D2D1_LAYER_PARAMETERS> {
    let f = 0.04;
    let stops = [stop(0., ([1.; 3], 0.)), stop(f, ([1.; 3], 1.)), stop(1. - f, ([1.; 3], 1.)), stop(1., ([1.; 3], 0.))];
    let sc = ui.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
    let gb = ui.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: dl, Y: 0. }, endPoint: Vector2 { X: dr, Y: 0. } }, None, &sc).ok()?;
    let layer = DECK.with(|d| {
        let mut d = d.borrow_mut();
        if d.is_none() {
            *d = ui.rt.CreateLayer(None).ok();
        }
        d.clone()
    })?;
    let brush = ManuallyDrop::new(Some(gb.cast::<ID2D1Brush>().ok()?));
    ui.rt.SetTransform(&Matrix3x2::identity());
    let p = D2D1_LAYER_PARAMETERS { contentBounds: D2D_RECT_F { left: dl, top: -1e4, right: dr, bottom: 1e4 }, maskTransform: Matrix3x2::identity(), opacity: 1., opacityBrush: brush, ..Default::default() };
    ui.rt.PushLayer(&p, &layer);
    Some(p)
}

// the line in one row through a magnifying glass: the word being sung nearest, big in the middle; the others smaller,
// fainter and turned away the further off they are; the row gliding along (0.4 s, the row 0.5 s); a new line's words in
// from the line's own size, turned away and faint
// Lens: the whole deck's size where the window's low for the sung word at its biggest — its block tipped about its near
// end, its hop —, its edge kept clear of the window's top and foot (1: as it is; the same for the whole line)
fn lens_low(ui: &Ui, own: &[Word], p: f32, cy: f32) -> f32 {
    let (oh, ow) = own.iter().fold((0f32, 0f32), |(h, w), o| (h.max(o.h), w.max(o.x.1 - o.x.0)));
    let need = 1.75 * (1.05 * (0.5 * oh + 0.044 * (ow + 0.28 * p)) + 0.06 * p);
    let keep = 2. + ui.look.edge_w;
    ((cy - keep).min(ui.win.1 - keep - cy) / need.max(1.)).clamp(0.1, 1.)
}

// Lens's words in the row's order (read right to left: from its right)
fn lens_widths(md: &Made) -> Vec<f32> {
    let w = md.own.iter().map(|o| o.x.1 - o.x.0);
    if md.rtl { w.rev().collect() } else { w.collect() }
}

// Lens: its backing across wherever the row goes as its words are sung, from the furthest left to the furthest right
// (in its deck: a longer line fades out at the deck's sides)
fn lens_span(ui: &Ui, l: &Line, md: &Made, y: f32) -> (f32, f32) {
    let (p, w1, cx, room) = (md.fs * LENS, lens_widths(md), ui.win.0 / 2., ui.win.0 - 120.);
    let fv = lens_low(ui, &md.own, p, y + l.h / 2.);
    let (lo, hi) = (0..w1.len()).map(|k| lens_lay(&w1, GAP_EM * p, k, room, p)).fold((0f32, 0f32), |(lo, hi), r| (lo.min(r.4), hi.max(r.4 + r.3)));
    (cx + (lo * fv).max(-room / 2.), cx + (hi * fv).min(room / 2.))
}

unsafe fn lens(ui: &Ui, l: &Line, md: &mut Made, y: f32, a: f32, ink: [f32; 3]) {
    let n = md.own.len();
    if n == 0 || md.times.len() != n {
        return;
    }
    let (lk, now, fs) = (&ui.look, ui.now(), md.fs);
    let (lit, dim, (tile, on)) = (lit_now(ui, l), (lk.dim_rgb.unwrap_or(ink), lk.dim), tile(ui));
    let p = fs * LENS;
    let order: Vec<usize> = if md.rtl { (0..n).rev().collect() } else { (0..n).collect() };
    let w1 = lens_widths(md);
    let gap = GAP_EM * p;
    let k = md.sung(now).unwrap_or(0);
    let kk = order.iter().position(|&i| i == k).unwrap_or(0);
    let room = ui.win.0 - 120.;
    let (fit, rest, xs, _, tr) = lens_lay(&w1, gap, kk, room, p);
    let z = |i: usize| (1.75 - (i as f32 - k as f32).abs().min(3.) * 0.32) * if i == k { fit } else { rest };
    let t = wall();
    if md.glide.len() != n {
        let z0 = 0.79 * fs / p;
        let mut x = 0.;
        let mut g = vec![[Glide::default(); 4]; n];
        for (j, &i) in order.iter().enumerate() {
            let ww = w1[j] * z0;
            g[i] = [Glide::snap(x + ww * 0.5), Glide::snap(z0), Glide::snap(-39.), Glide::snap(0.49)];
            x += ww + gap;
        }
        (md.glide, md.row) = (g, Glide::snap(0.));
    }
    let gl = [0.2, 0.8, 0.2, 1.];
    for (j, &i) in order.iter().enumerate() {
        let d = (i as f32 - k as f32).abs();
        let side = if i < k { -1. } else { 1. };
        let g = &mut md.glide[i];
        g[0].go(xs[j], t, 0.4, gl);
        g[1].go(z(i), t, 0.4, gl);
        g[2].go(side * d.min(3.) * -13., t, 0.4, EASE);
        g[3].go(1. - d.min(4.) * 0.17, t, 0.4, EASE);
    }
    md.row.go(tr, t, 0.5, gl);
    let (cx, cy) = (ui.win.0 / 2., y + l.h / 2.);
    let fv = lens_low(ui, &md.own, p, cy);
    let row_x = md.row.get(t);
    let mask = deck(ui, cx - room / 2., cx + room / 2.);
    for i in 0..n {
        let o = &md.own[i];
        let [gx, gz, gr, go] = md.glide[i].map(|g| g.get(t));
        let lf = md.lift(i, now);
        let s = gz * (1. + 0.04 * lf) * fv;
        let m = placed(s * gr.to_radians().cos(), s, ((o.x.0 + o.x.1) / 2., o.h / 2.), (cx + (row_x + gx) * fv, cy - 0.05 * gz * p * lf * fv));
        let al = a * go;
        let kin = md.block(i, now);
        if kin > 0.001 {
            block(ui, &m, (o.x.0, 0., o.x.1, o.h), p, kin, md.rtl, tile, al);
            put(ui, &m, &o.lay, o.x, o.h, al, [(on, al), (ink, al)], (kin, kin), md.rtl, false);
        } else {
            put(ui, &m, &o.lay, o.x, o.h, al, [(ink, al), (dim.0, al * dim.1)], lit_part(lit, i, (0., 1.)), md.rtl, true);
        }
    }
    if let Some(mut p) = mask {
        ui.rt.PopLayer();
        ManuallyDrop::drop(&mut p.opacityBrush);
    }
}

// ---- Echo ----

// how a line is drawn: a word at a time at its place across (March) or in the middle (Centre), or built word by word
// (Build) — in turn, line after line; one word alone in the middle
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    March,
    Centre,
    Build,
}

fn way(idx: usize, n: usize) -> Way {
    if n <= 1 {
        return Way::Centre;
    }
    [Way::March, Way::Centre, Way::Build][idx % 3]
}

// a word's size in Echo (its scale from the size it's laid out at): its capitals a share of the line's height (the
// app's 0.3 and 0.46 of its stage: here 0.52 and 0.8 of the line's), as wide as the room lets it
fn echo_k(o: &Word, band: f32, room: f32, march: bool) -> f32 {
    let (kh, kw) = if march { (0.3, 0.9) } else { (0.46, 0.86) };
    (kh / 0.46 * 0.8 * band / (o.ink[3] - o.ink[1]).max(1e-3)).min(kw * room / (o.ink[2] - o.ink[0]).max(1e-3))
}

/// March: each word's middle at its place in the line, the line stretched to the room (`w` wide): the first word at its
/// left edge, the last at its right, each kept whole on it (echo.rs's march).
fn march(ws: &[f32], gap: f32, w: f32) -> Vec<f32> {
    let total: f32 = ws.iter().sum::<f32>() + gap * ws.len().saturating_sub(1) as f32;
    let mut before = 0.;
    ws.iter()
        .map(|&wi| {
            let f = if total - wi > 0. { (before / (total - wi)).clamp(0., 1.) } else { 0.5 };
            before += wi + gap;
            let x = (w - wi).max(0.) * f + 0.5 * wi;
            x.clamp(0.5 * wi.min(w), w - 0.5 * wi.min(w))
        })
        .collect()
}

/// Words `w` wide (each as laid out), grown `s`, in rows at most `max` wide, `gap` between them: each row's first word,
/// past its last, and how wide it is (echo.rs's rows).
fn echo_rows(w: &[f32], s: f32, gap: f32, max: f32) -> Vec<(usize, usize, f32)> {
    let mut out: Vec<(usize, usize, f32)> = Vec::new();
    for (i, w) in w.iter().map(|x| x * s).enumerate() {
        match out.last_mut() {
            Some(r) if r.2 + gap * s + w <= max => {
                r.1 = i + 1;
                r.2 += gap * s + w;
            }
            _ => out.push((i, i + 1, w)),
        }
    }
    out
}

// Build's size (grown from the size its words are laid out at, `h` a row's height there) and rows: as big as the line's
// height holds them in as many rows as it takes, `max` wide at most (the app's: rows within its stage)
fn build_fit(ws: &[f32], h: f32, fs: f32, band: f32, max: f32) -> (f32, Vec<(usize, usize, f32)>) {
    let widest = ws.iter().fold(1e-3f32, |a, b| a.max(*b));
    let gap = GAP_EM * fs;
    let mut s = (band / h.max(1e-3)).min(max / widest);
    while s > 0.05 && echo_rows(ws, s, gap, max).len() as f32 * h * s > band + 0.5 {
        s *= 0.92;
    }
    (s, echo_rows(ws, s, gap, max))
}

// a word at a time, big, in tall heavy capitals — each in the other of the two colours (the sung words' and the mood's)
// in turn: at its place across the line (March), or in the middle (Centre: the longest growing with a huge faint copy
// of it behind, a dashed cut across it a moment, the word after it written in a script between its two halves as it
// splits), or the line built word by word (Build); a word held long lit letter by letter
unsafe fn echo(ui: &Ui, l: &Line, md: &Made, y: f32, a: f32, ink: [f32; 3]) {
    let n = md.own.len();
    if n == 0 || md.times.len() != n {
        return;
    }
    let now = ui.now();
    let wy = way(md.idx, n);
    let cols = [ink, tile(ui).0]; // (the sung words' colour, and every other word or line the tile's: the mood's, or white)
    let (band, room, cx, cy) = (l.h, ui.win.0 - 120., ui.win.0 / 2., y + l.h / 2.);
    let keep = 2. + ui.look.edge_w; // (its words and their edge clear of the window's top and foot)
    if wy == Way::Build {
        return build(ui, md, y, band, a, cols[(md.idx + 1) % 2]);
    }
    // (none begun yet: the line's come in LEAD before its first word is sung — that word coming in with it, never an empty
    // overlay as the line changes)
    let i = md.sung(now).unwrap_or(0);
    let (t0, t1) = md.times[i];
    let t_in = if i == 0 { t0 - crate::lyrics::LEAD } else { t0 };
    let chars = |j: usize| md.words[j].1;
    let longest = (0..n).fold(0, |b, j| if chars(j) > chars(b) { j } else { b });
    let c = cols[(md.idx + i) % 2];
    let mo = motion();
    let mid = |o: &Word| ((o.ink[0] + o.ink[2]) / 2., (o.ink[1] + o.ink[3]) / 2.);
    // (the word after the longest, short: written small in a script between the longest's two halves as it splits)
    if wy == Way::Centre && i == longest + 1 && chars(i) <= 7 && md.script.len() == n {
        let g = &md.own[longest];
        let (gw, gh) = (g.ink[2] - g.ink[0], (g.ink[3] - g.ink[1]).max(1e-3));
        let f = (0.38 / 0.46 * 0.8 * band / gh).min(0.86 * room / gw.max(1e-3));
        let gap = gh * f * (0.62 * eased(now, t0, 0.32) + if mo { 0.12 * ((now - t0) as f32).min(3.) } else { 0. });
        let gap = gap.min(2. * (cy - keep).min(ui.win.1 - keep - cy) - gh * f).max(0.); // (its halves kept in the window)
        let cut = g.ink[1] + 0.58 * gh;
        for (clip, dy) in [((-1e4, cut), -0.5 * gap), ((cut, 1e4), 0.5 * gap)] {
            let m = placed(f, f, mid(g), (cx, cy + dy));
            ui.rt.SetTransform(&m);
            ui.rt.PushAxisAlignedClip(&D2D_RECT_F { left: -1e4, top: clip.0, right: 1e4, bottom: clip.1 }, D2D1_ANTIALIAS_MODE_ALIASED);
            put(ui, &m, &g.lay, g.x, g.h, a, [(c, a); 2], (1., 1.), md.rtl, true);
            ui.rt.PopAxisAlignedClip();
        }
        // (the script word, in the gap's middle: as tall as the gap lets it, its letters drawn in)
        let s = &md.script[i];
        let (sw, sh) = (s.ink[2] - s.ink[0], s.ink[3] - s.ink[1]);
        let ss = (0.62 * gh * f * 0.8 / sh.max(1e-3)).min(0.7 * gw * f / sw.max(1e-3));
        let m = placed(ss, ss, mid(s), (cx, cy + 0.08 * gh * f));
        ui.rt.SetTransform(&m);
        ui.rt.PushAxisAlignedClip(&D2D_RECT_F { left: -1e4, top: -1e4, right: s.ink[0] + sw * eased(now, t0, 0.45), bottom: 1e4 }, D2D1_ANTIALIAS_MODE_ALIASED);
        put(ui, &m, &s.lay, s.x, s.h, a, [(c, a); 2], (1., 1.), md.rtl, true);
        ui.rt.PopAxisAlignedClip();
        return;
    }
    let o = &md.own[i];
    let march_on = wy == Way::March;
    let px = echo_k(o, band, room, march_on);
    let echo = wy == Way::Centre && i == longest && chars(i) >= 3;
    let u = eased(now, t_in, 0.6);
    // (the longest grows a half again as it's sung; the others a little, coming in)
    let k = px * if echo { 0.68 + 0.32 * u } else if wy == Way::Centre { 0.92 + 0.08 * u } else { 1. };
    let fade_in = if echo || march_on { 1. } else { eased(now, t_in, 0.2) };
    let at_x = if march_on {
        let ws: Vec<f32> = md.own.iter().map(|w| (w.ink[2] - w.ink[0]).max(0.) * px).collect();
        let xs = march(&ws, 0.18 * md.fs * px, room * 0.92);
        cx - room * 0.46 + if md.rtl { room * 0.92 - xs[i] } else { xs[i] }
    } else {
        cx // (Centre: in the middle, whatever the alignment — the look's own)
    };
    let aa = a * fade_in;
    if echo {
        // (as tall as the window holds it, at most)
        let e = (k * (1.28 + 0.25 * u)).min((cy - 1.).min(ui.win.1 - 1. - cy) / (0.5 * (o.ink[3] - o.ink[1])).max(1e-3));
        put(ui, &placed(e, e, mid(o), (at_x, cy)), &o.lay, o.x, o.h, 0.24 * aa, [(c, 0.24 * aa); 2], (1., 1.), md.rtl, false);
    }
    // (held long: its letters dim, the one being sung lit — running across them)
    let m = placed(k, k, mid(o), (at_x, cy));
    if t1 - t0 >= 0.9 && !o.cl.is_empty() {
        let lit = ((md.p(i, now) * o.cl.len() as f32) as usize).min(o.cl.len() - 1);
        put(ui, &m, &o.lay, o.x, o.h, aa, [(c, 0.4 * aa); 2], (1., 1.), md.rtl, true);
        let (x0, x1) = o.cl[lit];
        ui.rt.PushAxisAlignedClip(&D2D_RECT_F { left: x0, top: -1e4, right: x1, bottom: 1e4 }, D2D1_ANTIALIAS_MODE_ALIASED);
        fill(ui, &o.lay, o.x, (c, aa), (c, aa), (1., 1.), md.rtl);
        ui.rt.PopAxisAlignedClip();
    } else {
        put(ui, &m, &o.lay, o.x, o.h, aa, [(c, aa); 2], (1., 1.), md.rtl, true);
    }
    // (the longest: a dashed cut across it a moment, as a print slips)
    let e = (now - t0) as f32;
    if echo && mo && (0.15..0.55).contains(&e) {
        let (bw, bh, fpx) = (o.ink[2] - o.ink[0], o.ink[3] - o.ink[1], md.fs * px);
        let yy = cy + bh * k * if ((e / 0.12) as i32) % 2 == 0 { 0.14 } else { -0.2 };
        let (x0, x1) = ((at_x - 0.55 * bw * k).max(cx - room / 2.), (at_x + 0.62 * bw * k).min(cx + room / 2.));
        let (dash, step) = (0.09 * fpx, 0.14 * fpx);
        ui.rt.SetTransform(&Matrix3x2::identity());
        ui.br.SetColor(&rgba(c[0], c[1], c[2], 0.5 * aa));
        let mut x = x0 + (e * 3. * fpx) % step;
        while x < x1 {
            ui.rt.FillRectangle(&D2D_RECT_F { left: x, top: yy - 0.011 * fpx, right: (x + dash).min(x1), bottom: yy + 0.011 * fpx }, &ui.br);
            x += step;
        }
    }
}

// Build: the line in the round face, in rows centred whatever the alignment (as the app's), each word coming in faint as
// it's sung and filling in; the line fading back once sung
unsafe fn build(ui: &Ui, md: &Made, y: f32, band: f32, a: f32, c: [f32; 3]) {
    let n = md.more.len();
    if n == 0 || md.times.len() != n {
        return;
    }
    let (now, room, cx) = (ui.now(), ui.win.0 - 120., ui.win.0 / 2.);
    let max = 0.84 * room;
    let ws: Vec<f32> = md.more.iter().map(|o| o.x.1 - o.x.0).collect();
    let h = md.more[0].h;
    let (s, rs) = build_fit(&ws, h, md.fs, band, max);
    let top = y + band / 2. - 0.5 * h * s * rs.len() as f32;
    let back = 1. - 0.45 * eased(now, md.times[n - 1].1 + 0.2, 0.3);
    for (row, &(from, to, rw)) in rs.iter().enumerate() {
        let mut x = cx - max / 2. + (max - rw) * 0.5;
        for kk in from..to {
            let i = if md.rtl { from + to - 1 - kk } else { kk };
            let o = &md.more[i];
            if now >= md.times[i].0 {
                let aa = (0.42 + 0.58 * eased(now, md.times[i].0 + 0.08, 0.2)) * back * a;
                put(ui, &placed(s, s, (o.x.0, 0.), (x, top + row as f32 * h * s)), &o.lay, o.x, o.h, aa, [(c, aa); 2], (1., 1.), md.rtl, true);
            }
            x += ws[i] * s + GAP_EM * md.fs * s;
        }
    }
}

// ---- Stretch ----

/// Words `w` wide (at 1 em) in at most `n` rows, each word in the row its middle falls in when they're laid end to end
/// (`gap` between them) and cut into `n` equal lengths: in order, none empty (stretch.rs's split).
fn split(w: &[f32], gap: f32, n: usize) -> Vec<Vec<usize>> {
    let total = w.iter().sum::<f32>() + gap * w.len().saturating_sub(1) as f32;
    let len = total / n.max(1) as f32;
    let (mut rows, mut at, mut last): (Vec<Vec<usize>>, f32, usize) = (Vec::new(), 0., usize::MAX);
    for (i, &x) in w.iter().enumerate() {
        let r = (((at + x * 0.5) / len.max(1e-6)) as usize).min(n.max(1) - 1);
        if r != last {
            rows.push(Vec::new());
            last = r;
        }
        if let Some(row) = rows.last_mut() {
            row.push(i);
        }
        at += x + gap;
    }
    rows
}

// the block for these rows, its rows 1 wide: its width and height, and its smallest letters' height (words `w` wide and
// `h` tall at 1 em; `side`: word 0 standing beside the rows, the block's full height)
fn measure(w: &[f32], h: f32, rows: &[Vec<usize>], side: bool) -> (f32, f32, f32) {
    let ks: Vec<f32> = rows.iter().map(|r| 1. / row_w(w, r).max(1e-3)).collect();
    let bh = ks.iter().map(|k| k * h).sum::<f32>() + ks.windows(2).map(|p| p[0].min(p[1]) * h * ROW_GAP).sum::<f32>();
    let small = ks.iter().fold(f32::MAX, |a, &k| a.min(k)) * h;
    let bw = if side { 1. + bh * (SIDE_GAP + w[0] / h * SIDE_SQ) } else { 1. };
    (bw, bh, small)
}

fn row_w(w: &[f32], r: &[usize]) -> f32 {
    r.iter().map(|&i| w[i]).sum::<f32>() + GAP * r.len().saturating_sub(1) as f32
}

/// How a line's words (`w` wide, `h` tall at 1 em) are packed in a box `room` (w, h): whether word 0 stands beside the
/// rows, the rows, and how wide they are — of every way to split them, the one whose smallest letters are biggest
/// (stretch.rs's pack).
fn pack(w: &[f32], h: f32, room: (f32, f32), side: bool) -> (bool, Vec<Vec<usize>>, f32) {
    let mut best = (0f32, false, vec![(0..w.len()).collect::<Vec<_>>()], 0f32);
    for sd in [false, true] {
        let from = sd as usize;
        let beside = side && w.len() >= 3;
        if sd != beside {
            continue;
        }
        for n in 1..=(w.len() - from).min(7) {
            let rows: Vec<Vec<usize>> = split(&w[from..], GAP, n).into_iter().map(|r| r.into_iter().map(|i| i + from).collect()).collect();
            let (bw, bh, small) = measure(w, h, &rows, sd);
            let wr = (room.0 / bw).min(room.1 / bh);
            let score = small * wr;
            if score > best.0 * 1.0001 {
                best = (score, sd, rows, wr);
            }
        }
    }
    (best.1, best.2, best.3)
}

// the block as it's laid out: whether word 0 stands beside, the rows, how wide they are, each row's size (px an em) and
// top, the block's height, the side word's size and width, the block's width
struct Block {
    side: bool,
    rows: Vec<Vec<usize>>,
    wr: f32,
    ks: Vec<f32>,
    ys: Vec<f32>,
    bh: f32,
    sk: f32,
    sw: f32,
    bw: f32,
}

// Stretch's block for a line (its words in the Wide face's capitals) in the line's height and the room across: the band
// its capitals' ink fills (top, down from its words' tops; height, at 1 px) and the block
fn stretch_block(md: &Made, band: f32, room: f32) -> Option<((f32, f32), Block)> {
    if md.own.is_empty() {
        return None;
    }
    let b = md.fs;
    let (top, bot) = md.own.iter().fold((f32::MAX, f32::MIN), |(t, bb), o| (t.min(o.ink[1]), bb.max(o.ink[3])));
    if top >= bot {
        return None;
    }
    let h = (bot - top) / b;
    let w: Vec<f32> = md.own.iter().map(|o| (o.x.1 - o.x.0) / b * SQ).collect();
    let side_ok = md.own[0].cl.len() <= 3;
    let (side, rows, wr) = pack(&w, h, (room, band), side_ok);
    if wr < 1. {
        return None;
    }
    let ks: Vec<f32> = rows.iter().map(|r| wr / row_w(&w, r).max(1e-3)).collect();
    let (mut ys, mut yy) = (Vec::with_capacity(rows.len()), 0.);
    for (j, &k) in ks.iter().enumerate() {
        if j > 0 {
            yy += ks[j - 1].min(k) * h * ROW_GAP;
        }
        ys.push(yy);
        yy += k * h;
    }
    let (bh, sk) = (yy, yy / h);
    let sw = if side { w[0] * sk * SIDE_SQ } else { 0. };
    let bw = wr + if side { sw + SIDE_GAP * bh } else { 0. };
    Some(((top, h), Block { side, rows, wr, ks, ys, bh, sk, sw, bw }))
}

// a row's stretch at `x` across it (its letters' middles and stretches, left to right): between two letters, part each
fn at_x(f: &[(f32, f32)], x: f32) -> f32 {
    match f.iter().position(|v| v.0 >= x) {
        None => f.last().map_or(1., |v| v.1),
        Some(0) => f[0].1,
        Some(k) => {
            let (a, b) = (f[k - 1], f[k]);
            lerp(a.1, b.1, ((x - a.0) / (b.0 - a.0).max(1e-3)).clamp(0., 1.))
        }
    }
}

// the line packed into one tight block of heavy capitals — its rows at different sizes so its edges are straight, a
// short first word standing its full height beside them —, in the middle; as a word is sung its letters stretch like
// rubber, each as it lights (the letters beside it pulled along), away from the block's middle, and spring back once
// it's done (the app's block twists in depth as well: not here, flat — on the overlay's low, wide block it tipped the
// letters out of the window); a new line springs up out of its letters, one after another, the old one
// squashing flat
#[allow(clippy::too_many_arguments)]
unsafe fn stretch(ui: &Ui, l: &Line, md: &Made, y: f32, a: f32, ink: [f32; 3], since: f32, gone: f32) {
    let n = md.own.len();
    if n == 0 || md.times.len() != n {
        return;
    }
    let (lk, now, b) = (&ui.look, ui.now(), md.fs);
    let Some(((top, h), bk)) = stretch_block(md, l.h, ui.win.0 - 120.) else { return };
    let w: Vec<f32> = md.own.iter().map(|o| (o.x.1 - o.x.0) / b * SQ).collect();
    let (bx, by) = (ui.win.0 / 2. - bk.bw * 0.5, y + l.h / 2. - bk.bh * 0.5);
    let mid = by + bk.bh * 0.5;
    let (side_x, rows_x) = match (bk.side, md.rtl) {
        (false, _) => (0., bx),
        (true, false) => (bx, bx + bk.sw + SIDE_GAP * bk.bh),
        (true, true) => (bx + bk.wr + SIDE_GAP * bk.bh, bx),
    };
    // (each word: which, its left, its letters' top, its size across and down, the line it stretches from, its row)
    let mut puts: Vec<(usize, f32, f32, f32, f32, f32, usize)> = Vec::with_capacity(n);
    if bk.side {
        puts.push((0, side_x, by, bk.sk * SQ * SIDE_SQ, bk.sk, by, bk.rows.len()));
    }
    for (j, r) in bk.rows.iter().enumerate() {
        let k = bk.ks[j];
        let (t, bb) = (by + bk.ys[j], by + bk.ys[j] + k * h);
        // (a row above the block's middle stretches up, one below it down, a lone row both ways)
        let anchor = if bk.rows.len() == 1 && !bk.side { (t + bb) * 0.5 } else if (t + bb) * 0.5 < mid - 1. { bb } else { t };
        let mut x = rows_x;
        let order: Vec<usize> = if md.rtl { r.iter().rev().copied().collect() } else { r.clone() };
        for i in order {
            puts.push((i, x, t, k * SQ, k, anchor, j));
            x += (w[i] + GAP) * k;
        }
    }
    // (each letter's middle and how far it's stretched: sung, coming, going, breathing)
    let mo = motion();
    let mut first = vec![0usize; n];
    let mut count = 0;
    for (i, f) in first.iter_mut().enumerate() {
        *f = count;
        count += md.own[i].parts.len();
    }
    let total = count.max(1) as f32;
    let mut raw: Vec<Vec<(f32, f32)>> = vec![Vec::new(); bk.rows.len() + 1]; // (each row's letters: across, come and go)
    let mut own: Vec<Vec<f32>> = vec![Vec::new(); bk.rows.len() + 1]; // (… and how far each is stretched: sung, breathing)
    let centre = |o: &Word, gi: usize, x: f32, kx: f32| x + ((o.cl[gi].0 + o.cl[gi].1) * 0.5 - o.x.0) / b * kx;
    for &(i, x, _, kx, _, _, row) in &puts {
        let o = &md.own[i];
        let ng = o.parts.len();
        let (t0, t1) = md.times[i];
        for gi in 0..ng.min(o.cl.len()) {
            let lit = t0 + (t1 - t0).max(0.05) * (gi as f64 + 0.5) / ng.max(1) as f64;
            let st = if mo && now >= lit { PULL * (spr(now - lit) - spr(now - t1.max(t0 + 0.35).max(lit + 0.2))) } else { 0. };
            let st = if st < 0. { 0.2 * st } else { st }; // (let go, it dips a little under its height and settles)
            let j = (first[i] + if md.rtl { ng - 1 - gi } else { gi }) as f32 / total;
            let come = spr(since as f64 - 0.12 - 0.4 * j as f64);
            let go = 1. - ez(EASE_IN, (gone - 0.12 * j) / 0.22);
            let idle = if mo { 0.07 * ((now * 2.1) as f32 + 0.9 * (first[i] + gi) as f32).sin() } else { 0. };
            raw[row].push((centre(o, gi, x, kx), come * go));
            own[row].push(st + idle);
        }
    }
    // (a letter pulls the ones beside it in its row up with it, less with each: each row's, left to right)
    let field: Vec<Vec<(f32, f32)>> = raw
        .iter()
        .zip(&own)
        .map(|(f, st)| {
            let mut ix: Vec<usize> = (0..f.len()).collect();
            ix.sort_by(|&p, &q| f[p].0.total_cmp(&f[q].0));
            ix.iter()
                .enumerate()
                .map(|(p, &i0)| {
                    let pulled = ix.iter().enumerate().map(|(q, &j0)| st[j0].max(0.) * 0.55f32.powi((p as i32 - q as i32).abs())).fold(0f32, f32::max);
                    (f[i0].0, f[i0].1 * (1. + pulled + st[i0].min(0.)))
                })
                .collect()
        })
        .collect();
    let (lit, dim, keep) = (lit_now(ui, l), (lk.dim_rgb.unwrap_or(ink), lk.dim), 2. + lk.edge_w);
    // (how far down a letter may go: to the ink of the line under it where there's one — never stretched over it —,
    // else to the window's foot)
    let under = l.next.as_ref().and_then(|n| n.GetOverhangMetrics().ok()).map(|o| y + l.h + lk.gap - o.top);
    let foot = under.map_or(ui.win.1, |u| u.min(ui.win.1)) - keep;
    for &(i, x, ty, kx, k, anchor, row) in &puts {
        let o = &md.own[i];
        // (the room each way: no letter stretched past the window's top or that foot, its edge kept in too)
        let (t, bb) = (ty, ty + h * k);
        let most = reach(t, bb, anchor, keep, foot);
        let ng = o.parts.len();
        for (gi, pt) in o.parts.iter().enumerate().take(o.cl.len()) {
            let v = at_x(&field[row], centre(o, gi, x, kx)).min(most.max(1.));
            let (sx, sy) = (kx / b, k / b * v);
            let m = Matrix3x2 { M11: sx, M12: 0., M21: 0., M22: sy, M31: x + (pt.at - o.x.0) * sx, M32: anchor + (ty - top * k / b - anchor) * v + lifted(t, bb, anchor, foot, v) };
            let g = lit_part(lit, i, (gi as f32 / ng as f32, (gi + 1) as f32 / ng as f32));
            put(ui, &m, &pt.lay, pt.x, o.h, a, [(ink, a), (dim.0, a * dim.1)], g, md.rtl, true);
        }
    }
}

// Stretch: how many times its height a letter of a row (its letters' top `t` and foot `bb` as they stand, the row held
// at `anchor`: its foot, its top or — a lone row — its middle) may stretch to, no further than the window's top (`keep`
// in) and `foot` (where it reaches its foot, a lone row goes on growing upward alone: lifted())
fn reach(t: f32, bb: f32, anchor: f32, keep: f32, foot: f32) -> f32 {
    let (h, up) = ((bb - t).max(1.), anchor - keep);
    if (anchor - bb).abs() < 0.5 {
        return up / h; // (held at its foot: up)
    }
    if (anchor - t).abs() < 0.5 {
        return (foot - anchor) / h; // (held at its top: down)
    }
    let low = foot.max(bb); // (as it stands: kept, whatever's under it)
    if up >= low - anchor { (low - keep) / h } else { up / (0.5 * h) }
}

// … and how far a lone row's letter stretched `v` times is lifted to keep its foot at `foot` (as it stands: not at all)
fn lifted(t: f32, bb: f32, anchor: f32, foot: f32, v: f32) -> f32 {
    let lone = (anchor - bb).abs() >= 0.5 && (anchor - t).abs() >= 0.5;
    if lone { (foot.max(bb) - (anchor + 0.5 * (bb - t) * v)).min(0.) } else { 0. }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Stretch's room: a row held at its foot stretches up to the window's top; held at its top, down to the line under
    // it (not at all where that's above its foot); a lone row both ways — with nothing close under it, as far as the
    // window's top lets it, as before — and, down at the line under it, on upward alone, never past it; as they stand,
    // where they were
    #[test]
    fn stretch_room() {
        let (t, bb, mid, keep) = (40f32, 80f32, 60f32, 3f32);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(near(reach(t, bb, mid, keep, 200.), (mid - keep) / 20.) && lifted(t, bb, mid, 200., reach(t, bb, mid, keep, 200.)) == 0.);
        let v = reach(t, bb, mid, keep, 90.);
        assert!(near(v, (90. - keep) / 40.));
        let foot = mid + 20. * v + lifted(t, bb, mid, 90., v);
        assert!(near(foot, 90.) && near(foot - 40. * v, keep), "{foot}");
        assert_eq!([lifted(t, bb, mid, 90., 1.), lifted(t, bb, mid, 70., 1.), lifted(t, bb, t, 70., 2.)], [0.; 3]);
        assert!(near(reach(t, bb, t, keep, 90.), 50. / 40.) && reach(t, bb, t, keep, 70.) < 1.);
        assert!(near(reach(t, bb, bb, keep, 90.), (bb - keep) / 40.));
    }

    // Drift: something out of the window moved back in just enough, at whichever side it's out; inside, left where it is
    #[test]
    fn drift_kept_in() {
        let win = (1000f32, 100f32);
        assert_eq!(kept_by(win, 3., (10., 10., 200., 60.)), (0., 0.));
        assert_eq!(kept_by(win, 3., (-5., -8., 200., 60.)), (8., 11.));
        assert_eq!(kept_by(win, 3., (900., 50., 1010., 105.)), (-13., -8.));
    }

    // the app's curves: CSS's ease, the bob's to and fro over and over, the rubber's overshoot and settling
    #[test]
    fn curves() {
        assert!(ez(EASE, 0.).abs() < 1e-6 && (ez(EASE, 1.) - 1.).abs() < 1e-6 && (ez(EASE, 0.5) - 0.8024).abs() < 0.002);
        assert!(bob(-1., 1.5) == 0. && bob(0., 1.5).abs() < 1e-6);
        assert!((bob(0.75, 1.5) - 1.).abs() < 1e-3 && (bob(1.8, 1.5) - bob(0.3, 1.5)).abs() < 1e-4);
        assert_eq!(spr(0.), 0.);
        let peak = (1..600).map(|ms| spr(ms as f64 / 1000.)).fold(0f32, f32::max);
        assert!((1.25..1.45).contains(&peak) && (spr(1.2) - 1.).abs() < 0.03, "{peak}");
        let mut g = Glide::snap(0.);
        g.go(10., 1., 0.4, EASE);
        assert!(g.get(1.).abs() < 1e-4 && g.get(1.2) > 0. && (g.get(1.4) - 10.).abs() < 1e-4);
        g.go(20., 1.2, 0.4, EASE);
        assert!((g.get(1.2) - g.from).abs() < 1e-4 && g.from > 0. && g.from < 10., "takes off from where it got to");
    }

    // a line's words: the lyrics' own where they're its, else as spaces part them (UTF-16, as DirectWrite counts); words
    // with no times spread over the line's first 85 % by their lengths, the lyrics' own as they are
    #[test]
    fn words_and_times() {
        assert_eq!(words_of("Héllo  wörld 😀", None), vec![(0, 5), (7, 5), (13, 2)]);
        assert_eq!(words_of("  ", None), vec![]);
        assert_eq!(words_of("a b", Some(&vec![(0, 1), (2, 1)])), vec![(0, 1), (2, 1)]);
        let c = Cur { text: "ab cd".into(), t: 10., end: 12., words: vec![], next: String::new(), bg: vec![] };
        let t = times_of(&c, &words_of(&c.text, None), false);
        assert_eq!(t.len(), 2);
        assert!((t[0].0 - 10.).abs() < 1e-9 && (t[0].1 - 10.85).abs() < 1e-9 && (t[1].1 - 11.7).abs() < 1e-9);
        let c = Cur { words: vec![("ab".into(), 10., f64::NAN), ("cd".into(), 10.5, 11.)], ..c };
        assert_eq!(times_of(&c, &[(0, 2), (3, 2)], true), vec![(10., 10.5), (10.5, 11.)]);
    }

    // the light on a piece: the whole line lit with no word times; none before the first word; words past lit, words to
    // come dim; the word being sung lit across its pieces as far as the light has got
    #[test]
    fn light_on_pieces() {
        assert_eq!((lit_part(None, 3, (0., 1.)), lit_part(Some(None), 0, (0., 1.))), ((1., 1.), (0., 0.)));
        let at = Some(Some((1, 0.5)));
        assert_eq!((lit_part(at, 0, (0., 1.)), lit_part(at, 2, (0., 1.))), ((1., 1.), (0., 0.)));
        assert_eq!((lit_part(at, 1, (0., 0.25)), lit_part(at, 1, (0.25, 0.75)), lit_part(at, 1, (0.75, 1.))), ((1., 1.), (0.5, 0.5), (0., 0.)));
    }

    // Lens: the sung word's middle on the deck's; a line longer than the deck, the others smaller (down to .6), held at
    // the deck's left rather than centred on its first word (easy.rs's own test)
    #[test]
    fn lens_centres_the_sung_word() {
        let (fit, rest, xs, big, tr) = lens_lay(&[100.; 5], 20., 2, 1500., 100.);
        assert_eq!((fit, rest), (1., 1.));
        assert!((xs[2] + tr).abs() < 1e-3 && big > 0. && xs.windows(2).all(|w| w[1] > w[0]));
        let (_, _, xs, _, tr) = lens_lay(&[100.; 5], 20., 0, 1500., 100.);
        assert!((xs[0] + tr).abs() < 1e-3);
        let (_, rest, xs, _, tr) = lens_lay(&[300.; 9], 20., 0, 1200., 100.);
        assert!(rest == 0.6 && xs[0] + tr < 0. && tr >= -540., "{rest} {} {tr}", xs[0] + tr);
    }

    // Echo: March, Centre and Build in turn, one word alone in the middle; March's words from the room's left edge to its
    // right, each whole on it; Build's rows within their width, and as big as the line's height holds them
    #[test]
    fn echo_turns_and_places() {
        assert_eq!([0, 1, 2, 3].map(|i| way(i, 4)), [Way::March, Way::Centre, Way::Build, Way::March]);
        assert_eq!(way(2, 1), Way::Centre);
        let xs = march(&[100., 50., 80.], 20., 1000.);
        assert!((xs[0] - 50.).abs() < 1e-3 && (xs[2] - 960.).abs() < 1e-3 && xs[0] < xs[1] && xs[1] < xs[2]);
        let rows = echo_rows(&[100., 100., 100.], 2., 10., 450.);
        assert_eq!(rows.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), vec![(0, 2), (2, 3)]);
        assert!(rows.iter().all(|r| r.2 <= 450.));
        let (s, rs) = build_fit(&[300., 200., 250.], 50., 38., 50., 1300.);
        assert!(rs.len() == 1 && (s - 1.).abs() < 1e-3, "{s} {rs:?}");
        let (s, rs) = build_fit(&[600., 500., 650.], 50., 38., 100., 900.);
        assert!(rs.len() as f32 * 50. * s <= 100.5 && rs.iter().all(|r| r.2 <= 900.5), "{s} {rs:?}");
    }

    // Stretch: rows flush, in order, none empty; a short first word beside the rest; it all fits its room (stretch.rs's
    // own test)
    #[test]
    fn stretch_packs_rows_flush_in_order() {
        assert_eq!(split(&[1., 1., 1., 1.], 0., 2), vec![vec![0, 1], vec![2, 3]]);
        assert_eq!(split(&[3., 1.], 0.2, 3).concat(), vec![0, 1]);
        let (side, rows, wr) = pack(&[1.8, 3.0, 4.5, 4.2], 0.75, (650., 330.), true);
        assert!(side && rows.concat() == vec![1, 2, 3] && rows.len() >= 2, "{side} {rows:?}");
        let (bw, bh, _) = measure(&[1.8, 3.0, 4.5, 4.2], 0.75, &rows, true);
        assert!(bw * wr <= 650.5 && bh * wr <= 330.5);
        let (side, rows, _) = pack(&[3.0, 4.5, 1.8, 4.2], 0.75, (650., 330.), false);
        assert!(!side && rows.concat() == vec![0, 1, 2, 3]);
        // (the overlay's room: wide and low — one row, as tall as it is)
        let (_, rows, wr) = pack(&[2., 3., 2.5, 4.], 0.75, (1580., 50.), false);
        let (bw, bh, _) = measure(&[2., 3., 2.5, 4.], 0.75, &rows, false);
        assert!(rows.len() == 1 && bw * wr <= 1580.5 && (bh * wr - 50.).abs() < 0.5, "{rows:?} {wr}");
        assert!((at_x(&[(0., 1.), (10., 2.)], 5.) - 1.5).abs() < 1e-5 && at_x(&[(0., 1.), (10., 2.)], 20.) == 2.);
    }

    // a line on two rows (as a narrow overlay may lay it out): its letters found on each — the second row's a row lower —,
    // each piece's place there putting its baseline on its row's
    #[test]
    fn two_rows() {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            let Ok(f) = dw.CreateTextFormat(&HSTRING::from("Arial"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 40., &HSTRING::from("en-us")) else { return };
            let lay = dw.CreateTextLayout(&wide("Crystal clear, crystal clear"), &f, 300., 1e4).unwrap();
            let (rows, cs) = (rows_of(&lay), clusters(&lay));
            assert!(rows.len() == 2 && rows[1].0 > 30. && (rows[0].1 - rows[1].1).abs() < 0.5, "{rows:?}");
            let tops: Vec<f32> = cs.iter().filter(|c| !c.5).map(|c| c.3).collect();
            assert_eq!(tops.len(), 25);
            assert!(tops[..13].iter().all(|&t| t == 0.) && tops[13..].iter().all(|&t| (t - rows[1].0).abs() < 0.5), "{tops:?}");
            // (a letter alone in the same face: its box's top on its row's top)
            let (piece, m) = laid(&dw, &f, &wide("c")).unwrap();
            assert!(m.height > 0. && (rows[1].1 - rows_of(&piece)[0].1).abs() < 0.5);
        }
    }

    // a word laid out alone: its ink inside its box (capitals: from below its top to its baseline), its letters left to
    // right; each letter alone where it is in the word
    #[test]
    fn words_laid_out_alone() {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            let Ok(f) = dw.CreateTextFormat(&HSTRING::from("Arial"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 100., &HSTRING::from("en-us")) else { return };
            let w = alone(&dw, &f, &wide("HELLO"), true).expect("laid out");
            assert!(w.ink[1] > 5. && w.ink[3] < w.h && w.ink[3] > w.ink[1] + 60., "{:?} in {}", w.ink, w.h);
            assert!(w.ink[0] >= -2. && w.ink[2] <= w.x.1 + 4. && w.x.1 - w.x.0 > 250., "{:?} {:?}", w.ink, w.x);
            assert_eq!((w.cl.len(), w.parts.len()), (5, 5));
            assert!(w.cl.windows(2).all(|p| p[1].0 >= p[0].1 - 0.01));
            assert!(w.parts.iter().zip(&w.cl).all(|(p, c)| (p.at + p.x.0 - c.0).abs() < 0.01));
        }
    }
}
