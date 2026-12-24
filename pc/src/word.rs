// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// GoFlow (Soul until 20 Dec), the background with a word in it (wgsl/scenes-word.wgsl; Afterglow beside it is its picture's light alone): your
// own word (Settings › Your word; none: the picture's), drawn crisp at the window's pixels into the scene's picture, made again only
// when the word, the size or the scale changes (on a thread: the last one shows meanwhile). Its channels: red the word,
// green its near glow, blue its wide one; alpha the light that pours from its letters (begun inside them, carried down
// each column, softer row by row). Where the word sits goes to the scene in the colours' fourth numbers (c0, c1,
// c2 and ink: left, right, baseline, top); their colours stay the mood's, as every background's.
use crate::extreme::raster::{Fnt, Fonts, Kf};
use crate::gfx;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use unicode_segmentation::UnicodeSegmentation;

pub const ROW: &str = "Your word";

/// The background with a word: its name, the picture's own word, where yours is kept, its face, and the picture's
/// composition (height 1, from its middle, y up): its width, the word's baseline, its em, its widest.
struct Bg {
    name: &'static str,
    word: &'static str,
    key: &'static str,
    face: Kf,
    aspect: f32,
    base: f32,
    em: f32,
    widest: f32,
    bold: f32, // (its outline drawn round it too, this part of an em wide: heavier than the face's heaviest)
}
// (its face: the app's own sans — Windows' Segoe UI Variable, its Display cut —, heavy; a script it hasn't, the lyric
// font's face for it: extreme/raster.rs)
const BGS: [Bg; 1] = [
    Bg { name: "GoFlow", word: "NFF", key: "netherflow.word.soul", face: Kf { files: &["SegUIVar.ttf", "segoeuib.ttf"], wght: 700., opsz: 36. }, aspect: 1080. / 810., base: 0.073, em: 0.088, widest: 0.62, bold: 0.05 },
];

/// A word as kept: one word (spaces dropped), at most 10 letters as a person counts them (graphemes, any script).
pub fn clean(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    s.graphemes(true).take(10).collect()
}

// what the scene's picture shows (the background, the word, the window's pixels), the picture, and where the word sits
type Key = (usize, String, u32, u32);
struct Made {
    key: Key,
    pic: Arc<gfx::Pic>,
    at: [f32; 8],
}
static MADE: Mutex<Option<Made>> = Mutex::new(None);
static ASKED: Mutex<Option<Key>> = Mutex::new(None);
static IDS: AtomicU64 = AtomicU64::new((5 << 56) + 1); // (after the stand-in's, 5 << 56)
static SEEN: AtomicU64 = AtomicU64::new(0);
static SINCE: Mutex<Option<(usize, f64)>> = Mutex::new(None); // (which of the two is on, and since when)

impl crate::App {
    fn word_bg(bg: &str) -> Option<usize> {
        BGS.iter().position(|b| b.name == bg)
    }

    /// Your word for background k as drawn: yours, else the picture's.
    fn word_of(&self, k: usize) -> String {
        let w = clean(self.store.get(BGS[k].key));
        if w.is_empty() { BGS[k].word.to_string() } else { w }
    }

    /// The word drawn now (the tests' look): Soul's, else "-".
    pub fn word_now(&self) -> String {
        Self::word_bg(self.background()).map_or("-".into(), |k| self.word_of(k))
    }

    /// Your word's row, under Background while Soul is picked (settings.rs): Change opens the box that asks
    /// for it, Reset gives the picture's back.
    pub fn word_row(&self) -> Option<crate::settings::Row> {
        let k = Self::word_bg(self.background())?;
        let mine = clean(self.store.get(BGS[k].key));
        let note = format!("One word, up to 10 letters. Now: {}{}.", self.word_of(k), if mine.is_empty() { " (the picture's own)" } else { "" });
        Some(crate::settings::Row { label: ROW, kind: crate::settings::Kind::Seg(&["Change", "Reset"]), cur: String::new(), note, live: true, soon: vec![] })
    }

    /// Your word's row pressed: Change asks for it (the box that names a playlist); Reset, the picture's; anything else
    /// is the word itself (the tests' "set:Your word=…", as typed in the box).
    pub fn word_set(&mut self, v: &str) {
        let Some(k) = Self::word_bg(self.background()) else { return };
        match v {
            "Change" => {
                let value = clean(self.store.get(BGS[k].key));
                self.ask = Some(crate::Ask { title: ROW, action: "Save", value, song: None, rename: None, fresh: true });
            }
            "Reset" => self.store.set(BGS[k].key, ""),
            _ => self.store.set(BGS[k].key, clean(v)),
        }
        self.drawn[0][0] = -1.; // (a still backdrop: drawn afresh)
    }

    /// Soul's word as kept, whatever background is on (a shared settings code carries it: presets.rs) — empty is the
    /// picture's; and one put in its place.
    pub fn word_soul(&self) -> String {
        clean(self.store.get(BGS[0].key))
    }
    pub fn word_soul_set(&mut self, v: &str) {
        self.store.set(BGS[0].key, clean(v));
        self.drawn[0][0] = -1.;
    }

    /// The box's word saved (main.rs: Save, or Enter) — empty is the picture's.
    pub fn word_typed(&mut self, v: &str) {
        if let Some(k) = Self::word_bg(self.background()) {
            self.store.set(BGS[k].key, clean(v));
            self.drawn[0][0] = -1.;
        }
    }

    /// Soul's picture, for the frame (screen.rs): the one made for this word at this size, else asked for
    /// on a thread (the last one meanwhile, laid where the picture has it); where the word sits, and how still it is.
    pub fn word_frame(&mut self, bg: &str, pic: &mut Option<Arc<gfx::Pic>>, g: &mut gfx::Globals, w: f32, h: f32, ppp: f32) {
        let k = Self::word_bg(bg);
        let mut since = SINCE.lock().unwrap_or_else(|e| e.into_inner());
        if since.map(|s| s.0) != k {
            *since = k.map(|k| (k, self.t));
        }
        drop(since);
        let Some(k) = k else { return };
        let key: Key = (k, self.word_of(k), (w * ppp).round().max(1.) as u32, (h * ppp).round().max(1.) as u32);
        let made = MADE.lock().unwrap_or_else(|e| e.into_inner());
        let ok = made.as_ref().is_some_and(|m| m.key == key);
        let shown = made.as_ref().filter(|m| m.key.0 == k).map(|m| (m.pic.clone(), m.at));
        drop(made);
        if !ok {
            let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
            if asked.as_ref() != Some(&key) {
                *asked = Some(key.clone());
                let ctx = self.ctx.clone();
                std::thread::spawn(move || {
                    let (pic, at) = make(&key);
                    *MADE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Made { key, pic: Arc::new(pic), at });
                    ctx.request_repaint();
                });
            }
        }
        if ok && shown.is_some() {
            // (new since the last frame: a still backdrop drawn again with it)
            let id = shown.as_ref().map_or(0, |s| s.0.id);
            if SEEN.swap(id, Relaxed) != id {
                self.drawn[0][0] = -1.;
            }
        }
        let (p, at) = shown.unwrap_or_else(|| (Arc::new(gfx::Pic { id: 5 << 56, w: 1, h: 1, rgba: vec![0; 4] }), [0., 0., 0., 0., 1., 1., 0., 0.]));
        *pic = Some(p);
        g.pic = 1.;
        (g.c0[3], g.c1[3], g.c2[3], g.ink[3]) = (at[0], at[1], at[2], at[3]); // (the colours themselves are the mood's)
    }

    /// Soul drawn as sharp as the screen (its word is in the backdrop), as your pictures are — from a
    /// moment after one is picked: its program is made meanwhile, on its own thread, at the size before (at once, the new
    /// size would wait for it: a frame of 170 ms).
    pub fn word_q(&self, q: &crate::settings::Bgq, bg: &str, vis: bool) -> crate::settings::Bgq {
        let settled = SINCE.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|s| self.t - s.1 > 0.8);
        if Self::word_bg(bg).is_some() && !vis && settled { crate::settings::Bgq { res: 1., max_px: f32::INFINITY, dpr: f32::INFINITY, ..*q } } else { crate::settings::Bgq { ..*q } }
    }
}

// The picture for a word at a window's pixels; and where it sits, in the picture's own measure (height 1, from its
// middle, y up): its ink's left, right, baseline and top, then the window's width over its height, the picture's height
// in window heights (it covers the window), and the em.
fn make(key: &Key) -> (gfx::Pic, [f32; 8]) {
    let (k, word, w, h) = (key.0, key.1.as_str(), key.2 as usize, key.3 as usize);
    let b = &BGS[k];
    let aspect = w as f32 / h as f32;
    let hp = (aspect / b.aspect).max(1.); // (the picture's height in window heights: it covers the window)
    let ph = hp * h as f32; // (the picture's height in pixels)
    let mut fonts = Fonts::default();
    let mut fs = b.em * ph;
    let mut run = fonts.run(Fnt::Kf(&b.face), word, fs);
    // (wider than the picture's room — or the window's —: smaller, its baseline kept)
    let room = b.widest * b.aspect.min(aspect / hp) * ph;
    let wide = (run.ink.x1 - run.ink.x0) as f32;
    if wide > room {
        fs *= room / wide;
        run = fonts.run(Fnt::Kf(&b.face), word, fs);
    }
    let ink = run.ink.inflate((b.bold * fs * 0.5) as f64, (b.bold * fs * 0.5) as f64);
    // (the ink's middle at the picture's, its baseline where the picture's is: pixels, y down)
    let (cx, by) = (w as f64 * 0.5, h as f64 * 0.5 - (b.base * ph) as f64);
    let (dx, dy) = (cx - (ink.x0 + ink.x1) * 0.5, by);
    let (x0, y0) = (((ink.x0 + dx).floor() as i64 - 2).max(0) as usize, ((ink.y0 + dy).floor() as i64 - 2).max(0) as usize);
    let (x1, y1) = ((((ink.x1 + dx).ceil() as i64 + 2).max(0) as usize).min(w), (((ink.y1 + dy).ceil() as i64 + 2).max(0) as usize).min(h));
    let mut rgba = vec![0u8; w * h * 4];
    let at = |px: f64, py: f64| [((px - w as f64 * 0.5) / ph as f64) as f32, ((h as f64 * 0.5 - py) / ph as f64) as f32];
    let (lt, rb) = (at(ink.x0 + dx, ink.y0 + dy), at(ink.x1 + dx, ink.y1 + dy));
    let out = [lt[0], rb[0], (b.base), lt[1], aspect, hp, fs / ph, 0.];
    if x1 <= x0 || y1 <= y0 || run.path.elements().is_empty() {
        return (gfx::Pic { id: IDS.fetch_add(1, Relaxed), w: w as u32, h: h as u32, rgba }, out);
    }
    // the word, crisp: its outline filled at these pixels (the icons' painter)
    let (cw, ch) = (x1 - x0, y1 - y0);
    let mut cx_ = vello_cpu::RenderContext::new(cw as u16, ch as u16);
    let mut pm = vello_cpu::Pixmap::new(cw as u16, ch as u16);
    cx_.set_transform(vello_cpu::kurbo::Affine::translate((dx - x0 as f64, dy - y0 as f64)));
    cx_.set_paint(vello_cpu::color::palette::css::WHITE);
    cx_.fill_path(&run.path);
    if b.bold > 0. {
        cx_.set_stroke(vello_cpu::kurbo::Stroke::new((b.bold * fs) as f64).with_join(vello_cpu::kurbo::Join::Round));
        cx_.stroke_path(&run.path);
    }
    cx_.flush();
    cx_.render(&mut pm, &mut vello_cpu::Resources::new());
    let mut mask = vec![0f32; w * h];
    for (i, p) in pm.data_as_u8_slice().chunks_exact(4).enumerate() {
        mask[(y0 + i / cw) * w + x0 + i % cw] = p[3] as f32 / 255.;
    }
    // its glows: near (a tenth of an em) and wide (half of one), each over the room it reaches
    let near = blurred(&mask, w, h, (x0, y0, x1, y1), (fs * 0.07).max(1.) as usize);
    let wide = blurred(&mask, w, h, (x0, y0, x1, y1), (fs * 0.3).max(2.) as usize);
    // Soul: the light pouring from the letters, at the window's pixels — down each column the word's ink summed from the
    // letters' middles (their lower strokes, bottoms and bowls seed it, so a counter stays dark), a stream beginning inside
    // a letter and leaving from its foot; below the word the sum carried on to the window's foot, each row softer (wider)
    // the deeper it is. Its brightest strand full: below the baseline row by row, above it as at the baseline (so the
    // light grows through the letters)
    let mut pour = vec![0f32; w * h];
    if k == 0 {
        let mid = by - 0.5 * (by - (ink.y0 + dy));
        let pad = (0.03 * ph) as usize + 4;
        let (px0, px1) = (x0.saturating_sub(pad), (x1 + pad).min(w));
        let mut acc = vec![0f32; px1 - px0];
        let mut base: Option<f32> = None;
        for y in y0..h {
            let yc = y as f64 + 0.5;
            let u = ((yc - mid) / (by - mid).max(1.)).clamp(0., 1.) as f32;
            let seed = u * u * (3. - 2. * u);
            for (x, a) in (px0..px1).zip(acc.iter_mut()) {
                *a += mask[y * w + x] * seed;
            }
            let dep = ((yc - by) / ph as f64).max(0.) as f32; // (how far below the baseline, in picture heights)
            let r = (ph * (0.003 + 0.008 * dep)).max(1.);
            // (between two whole widths, the two mixed: no seam where one gives way to the next)
            let soft = |r: usize| (0..3).fold(acc.clone(), |c, _| boxed(&c, r));
            let (r0, fr) = (r as usize, r.fract());
            let mut c = soft(r0);
            if fr > 0.01 {
                c.iter_mut().zip(soft(r0 + 1)).for_each(|(a, b)| *a += (b - *a) * fr);
            }
            let row = &mut pour[y * w + px0..y * w + px1];
            row.copy_from_slice(&c);
            if yc >= by {
                let most = c.iter().fold(1e-3f32, |a, b| a.max(*b));
                base.get_or_insert(most);
                row.iter_mut().for_each(|v| *v /= most);
            }
        }
        let base = base.unwrap_or(1.);
        for y in y0..h.min((by.max(0.) + 0.5) as usize) {
            pour[y * w + px0..y * w + px1].iter_mut().for_each(|v| *v /= base);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let q = &mut rgba[i * 4..i * 4 + 4];
            q[0] = (mask[i] * 255. + 0.5) as u8;
            q[1] = (near[i].min(1.) * 255. + 0.5) as u8;
            q[2] = (wide[i].min(1.) * 255. + 0.5) as u8;
            q[3] = (pour[i].min(1.) * 255. + 0.5) as u8;
        }
    }
    (gfx::Pic { id: IDS.fetch_add(1, Relaxed), w: w as u32, h: h as u32, rgba }, out)
}

// a 1-D box of radius r (out of it: nothing)
fn boxed(v: &[f32], r: usize) -> Vec<f32> {
    let n = v.len();
    let mut out = vec![0f32; n];
    let mut s = 0f32;
    let k = 1. / (2 * r + 1) as f32;
    for i in 0..n + r {
        if i < n {
            s += v[i];
        }
        if i >= 2 * r + 1 && i - 2 * r - 1 < n {
            s -= v[i - 2 * r - 1];
        }
        if i >= r && i - r < n {
            out[i - r] = s * k;
        }
    }
    out
}

// the mask softened (three boxes each way: near a Gaussian of about r), over the box it was drawn in and the room it
// spreads to
pub(crate) fn blurred(m: &[f32], w: usize, h: usize, b: (usize, usize, usize, usize), r: usize) -> Vec<f32> {
    let pad = 3 * r + 2;
    let (x0, y0, x1, y1) = (b.0.saturating_sub(pad), b.1.saturating_sub(pad), (b.2 + pad).min(w), (b.3 + pad).min(h));
    let mut out = vec![0f32; w * h];
    let (rw, rh) = (x1 - x0, y1 - y0);
    let mut buf: Vec<f32> = (y0..y1).flat_map(|y| m[y * w + x0..y * w + x1].iter().copied()).collect();
    for _ in 0..3 {
        for y in 0..rh {
            let row = boxed(&buf[y * rw..(y + 1) * rw], r);
            buf[y * rw..(y + 1) * rw].copy_from_slice(&row);
        }
        for x in 0..rw {
            let col: Vec<f32> = (0..rh).map(|y| buf[y * rw + x]).collect();
            for (y, v) in boxed(&col, r).into_iter().enumerate() {
                buf[y * rw + x] = v;
            }
        }
    }
    for y in 0..rh {
        out[(y0 + y) * w + x0..(y0 + y) * w + x1].copy_from_slice(&buf[y * rw..(y + 1) * rw]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_one_word_of_ten_letters_at_most() {
        assert_eq!(clean(""), "");
        assert_eq!(clean("  "), "");
        assert_eq!(clean(" my soul "), "mysoul");
        assert_eq!(clean("NetherFlow"), "NetherFlow");
        assert_eq!(clean("NetherFlowX"), "NetherFlow"); // (the 11th cut)
        assert_eq!(clean("a\tb\nc"), "abc");
        assert_eq!(clean("आत्मा"), "आत्मा"); // (its marks stay with their letters)
        assert_eq!(clean("e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}").graphemes(true).count(), 10);
        assert_eq!(clean("👍🏽👍🏽👍🏽👍🏽👍🏽👍🏽👍🏽👍🏽👍🏽👍🏽👍🏽"), "👍🏽".repeat(10));
        assert_eq!(BGS.map(|b| (b.name, b.word)), [("GoFlow", "NFF")]); // (empty: the picture's own; Afterglow has none)
        assert_eq!(BGS[0].key, "netherflow.word.soul"); // (a word typed while it was Soul, kept)
    }

    #[test]
    fn the_word_sits_where_the_picture_has_it() {
        let (p, at) = make(&(0, "soul".into(), 1080, 810));
        assert_eq!((p.w, p.h, p.rgba.len()), (1080, 810, 1080 * 810 * 4));
        assert!(at[0] < 0. && at[1] > 0. && (at[0] + at[1]).abs() < 0.01, "in the middle: {at:?}");
        let lit = p.rgba.chunks_exact(4).filter(|q| q[0] > 128).count();
        assert!(lit > 300, "the word is drawn: {lit}");
    }

    #[test]
    fn the_light_pours_from_inside_the_letters() {
        let (w, h) = (1080usize, 810usize); // (the picture's own size: one picture height is the window's)
        let (p, at) = make(&(0, "soul".into(), w as u32, h as u32));
        let px = |x: usize, y: usize| &p.rgba[(y * w + x) * 4..(y * w + x) * 4 + 4];
        let row = |v: f32| (h as f32 * 0.5 - v * h as f32) as usize;
        let (top, base) = (row(at[3]), row(at[2]));
        let mid = (top + base) / 2;
        // nothing above the letters' middles
        assert!((0..mid - 2).all(|y| (0..w).all(|x| px(x, y)[3] == 0)));
        // born inside the strokes: most of the ink in the letters' lower part already carries light
        let low: Vec<_> = (base - (base - mid) / 3..base).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| px(x, y)[0] > 200).collect();
        let lit = low.iter().filter(|&&(x, y)| px(x, y)[3] > 40).count();
        assert!(low.len() > 500 && lit * 10 > low.len() * 8, "{lit} of {}", low.len());
        // no straight line where the streams start: each column's light begins where its own letter has it
        let starts: std::collections::BTreeSet<usize> = (0..w).filter_map(|x| (top..h).find(|&y| px(x, y)[3] > 64)).collect();
        assert!(starts.iter().any(|&y| y + 6 < base) && starts.len() > 12, "{starts:?}");
        // below the word, the gaps between letters stay dark
        let gaps = (0..w).filter(|&x| (top..base + 4).all(|y| px(x, y)[0] == 0) && (0..w).any(|k| k < x && px(k, base - 4)[0] > 0) && (x..w).any(|k| px(k, base - 4)[0] > 0));
        assert!(gaps.clone().count() > 0 && gaps.clone().all(|x| px(x, base + 3)[3] < 128));
    }
}
