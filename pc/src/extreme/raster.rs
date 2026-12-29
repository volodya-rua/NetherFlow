// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The atlas (the page's kinEntry … kinRaster): a shot's entries — a word, a letter, a block, a box, a dot, a glint, a
// pill — each drawn round (0, 0) in masks (red: fill, green: outline), packed in rows and drawn at once, all a little
// smaller if they don't fit. Words are shaped as egui's are (harfrust), their letters' outlines read from the face
// (skrifa) and drawn with the icons' painter (vello_cpu); a letter a face hasn't is taken from the lyric font's faces
// for its script, as a browser falls back.
use super::gpu::{Sheet, AW};
use super::Rand;
use eframe::egui::FontData;
use skrifa::MetadataProvider;
use std::collections::HashMap;
use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, Rect, Shape, Stroke};

/// A look's own typeface (the page's KF): its files (built in, or Windows' own), and its weight and optical size where
/// one file has them all (0: as it is).
pub struct Kf {
    pub files: &'static [&'static str],
    pub wght: f32,
    pub opsz: f32,
}
const fn kf(files: &'static [&'static str]) -> Kf {
    Kf { files, wght: 0., opsz: 0. }
}
pub const MARKER: Kf = kf(&["PermanentMarker-400-latin.woff2"]);
pub const TYPE: Kf = kf(&["SpecialElite-400-latin.woff2", "SpecialElite-400-latin-ext.woff2"]);
pub const CRT: Kf = kf(&["VT323-400-latin.woff2", "VT323-400-latin-ext.woff2"]);
pub const ORBIT: Kf = kf(&["Orbitron-wght.ttf"]); // (900: fonts.rs opens it so)
pub const WIDE: Kf = kf(&["Unbounded-900-latin.woff2", "Unbounded-900-latin-ext.woff2"]);
pub const UI: Kf = Kf { files: &["SegUIVar.ttf", "segoeuib.ttf"], wght: 700., opsz: 36. };
pub const NEON: Kf = kf(&["Pacifico-400-latin.woff2", "Pacifico-400-latin-ext.woff2"]);
pub const SCRIPT: Kf = kf(&["Yellowtail-400-latin.woff2", "Yellowtail-400-latin-ext.woff2"]);
pub const PIXEL: Kf = kf(&["PressStart2P-Regular.ttf"]);
pub const GRAFFITI: Kf = kf(&["SedgwickAveDisplay-400-latin.woff2", "SedgwickAveDisplay-400-latin-ext.woff2"]);
pub const SERIF: Kf = kf(&["InstrumentSerif-400i-latin.woff2", "InstrumentSerif-400i-latin-ext.woff2", "georgiai.ttf"]);
pub const DISPLAY: Kf = kf(&["DMSerifDisplay-400-latin.woff2", "DMSerifDisplay-400-latin-ext.woff2", "georgia.ttf"]);
pub const STENCIL: Kf = kf(&["BlackOpsOne-400-latin.woff2", "BlackOpsOne-400-latin-ext.woff2", "impact.ttf"]);
pub const MONO: Kf = Kf { files: &["MartianMono-latin.woff2", "MartianMono-latin-ext.woff2", "MartianMono-cyrillic.woff2", "MartianMono-cyrillic-ext.woff2"], wght: 500., opsz: 0. };
pub const TECH: Kf = kf(&["ChakraPetch-500-latin.woff2", "ChakraPetch-500-latin-ext.woff2"]);
pub const GARAMOND: Kf = kf(&["CormorantGaramond-500-latin.woff2", "CormorantGaramond-500-latin-ext.woff2", "georgia.ttf"]);
pub const PLAIN: Kf = kf(&["arial.ttf"]);
pub const BODONI: Kf = kf(&["LibreBodoni-400-latin.woff2", "LibreBodoni-400-latin-ext.woff2", "georgia.ttf"]);
pub const ANTON: Kf = kf(&["Anton-400-latin.woff2", "Anton-400-latin-ext.woff2", "Anton-400-vietnamese.woff2", "impact.ttf"]);
pub const ABRIL: Kf = kf(&["AbrilFatface-Regular.ttf"]);
pub const PIRATA: Kf = kf(&["PirataOne-Regular.ttf"]);
pub const PLAYFAIR_I: Kf = kf(&["PlayfairDisplay-Italic-wght.ttf"]);
/// The collage's letters, each cut from one of these (the page's KF.cut).
pub const CUT: [&Kf; 9] = [&ANTON, &ABRIL, &PIRATA, &TYPE, &STENCIL, &MARKER, &DISPLAY, &PLAYFAIR_I, &ORBIT];

/// A typeface as the looks name it: the lyric font's poster face (the pair in use's big one), or a look's own.
#[derive(Clone, Copy)]
pub enum Fnt {
    Pair,
    Kf(&'static Kf),
}
impl Fnt {
    fn id(self) -> usize {
        match self {
            Fnt::Pair => 0,
            Fnt::Kf(k) => k as *const Kf as usize,
        }
    }
}

// (a face, ready: its file, and where on its axes it's drawn)
struct Face {
    data: FontData,
    vars: Vec<(skrifa::Tag, f32)>,
}

/// The faces opened so far, and words shaped (a shot measures the same words again and again).
#[derive(Default)]
pub struct Fonts {
    kf: HashMap<usize, Vec<std::sync::Arc<Face>>>,
    shaped: HashMap<(usize, usize, String, u32), std::sync::Arc<Run>>,
}

/// The face a look draws its words in (for the log): its own (`f`), or the lyric font's (Fnt::Pair) — its family's
/// name, and where on its axes.
pub fn face(f: Option<&'static Kf>) -> String {
    let d = match f {
        Some(k) => k.files.iter().find_map(|n| crate::fonts::opened(n)),
        None => crate::fonts::faces(0, "").into_iter().next(),
    };
    let Some(d) = d else { return "-".into() };
    let name = skrifa::FontRef::from_index(d.font.as_ref().as_ref(), d.index).ok().and_then(|f| f.localized_strings(skrifa::string::StringId::FAMILY_NAME).english_or_first().map(|n| n.to_string()));
    format!("{}{}", name.unwrap_or_else(|| "?".into()), d.tweak.coords.as_ref().iter().map(|(t, v)| format!(" {t} {v}")).collect::<String>())
}

/// A run of text shaped at a size: its outline (the alphabetic baseline at y 0, from x 0, y down), how far it advances,
/// and the em square's middle above the baseline (where the page's textBaseline 'middle' is).
pub struct Run {
    pub path: BezPath,
    pub adv: f32,
    pub mid: f32,
    pub ink: Rect,
}

impl Run {
    /// The ink's reach above and below the em square's middle (the page's actualBoundingBoxAscent and Descent, with
    /// textBaseline 'middle').
    pub fn reach(&self) -> (f32, f32) {
        ((-(self.ink.y0 + self.mid as f64)) as f32, (self.ink.y1 + self.mid as f64) as f32)
    }
}

impl Fonts {
    fn faces(&mut self, f: Fnt, text: &str) -> Vec<std::sync::Arc<Face>> {
        let mut out = match f {
            Fnt::Pair => Vec::new(),
            Fnt::Kf(k) => self
                .kf
                .entry(f.id())
                .or_insert_with(|| {
                    k.files
                        .iter()
                        .filter_map(|n| crate::fonts::opened(n))
                        .map(|data| {
                            let mut vars: Vec<(skrifa::Tag, f32)> = data.tweak.coords.as_ref().to_vec();
                            if k.wght > 0. {
                                vars.push((skrifa::Tag::new(b"wght"), k.wght));
                            }
                            if k.opsz > 0. {
                                vars.push((skrifa::Tag::new(b"opsz"), k.opsz));
                            }
                            std::sync::Arc::new(Face { data, vars })
                        })
                        .collect()
                })
                .clone(),
        };
        // (then the lyric font's faces for the words' scripts, as the page's stacks fall back to the system's)
        out.extend(crate::fonts::faces(0, text).into_iter().map(|data| std::sync::Arc::new(Face { vars: data.tweak.coords.as_ref().to_vec(), data })));
        out
    }

    /// `text` shaped in `f` at `fs` px.
    pub fn run(&mut self, f: Fnt, text: &str, fs: f32) -> std::sync::Arc<Run> {
        let key = (f.id(), crate::fonts::in_use(), text.to_string(), fs.to_bits()); // (another pair: other faces)
        if let Some(r) = self.shaped.get(&key) {
            return r.clone();
        }
        if self.shaped.len() > 4000 {
            self.shaped.clear();
        }
        let faces = self.faces(f, text);
        let r = std::sync::Arc::new(shape(&faces, text, fs));
        self.shaped.insert(key, r.clone());
        r
    }

    /// How wide `text` is (the page's measureText(…).width).
    pub fn width(&mut self, f: Fnt, text: &str, fs: f32) -> f32 {
        self.run(f, text, fs).adv
    }
}

struct Pen<'a> {
    path: &'a mut BezPath,
    dx: f64,
    dy: f64,
}
impl skrifa::outline::OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to((x as f64 + self.dx, self.dy - y as f64));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to((x as f64 + self.dx, self.dy - y as f64));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.path.quad_to((cx0 as f64 + self.dx, self.dy - cy0 as f64), (x as f64 + self.dx, self.dy - y as f64));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.path.curve_to((cx0 as f64 + self.dx, self.dy - cy0 as f64), (cx1 as f64 + self.dx, self.dy - cy1 as f64), (x as f64 + self.dx, self.dy - y as f64));
    }
    fn close(&mut self) {
        self.path.close_path();
    }
}

thread_local! {
    // (each face's shaping tables, read once)
    static SHAPERS: std::cell::RefCell<HashMap<usize, harfrust::ShaperData>> = std::cell::RefCell::new(HashMap::new());
}

/// The shaping tables let go (with the faces they were for: Extreme lyrics off).
pub fn let_go() {
    SHAPERS.with(|s| *s.borrow_mut() = HashMap::new());
}

/// `text`'s outline at `fs` in these faces (the magazine's poster words: spread.rs).
pub fn outline(files: Vec<FontData>, text: &str, fs: f32) -> Run {
    let faces: Vec<_> = files.into_iter().map(|data| std::sync::Arc::new(Face { vars: data.tweak.coords.as_ref().to_vec(), data })).collect();
    shape(&faces, text, fs)
}

// The text in runs of the first face that has their letters (a letter none has: the first face's), each shaped and its
// glyphs' outlines laid end to end.
fn shape(faces: &[std::sync::Arc<Face>], text: &str, fs: f32) -> Run {
    let refs: Vec<(skrifa::FontRef, &Face)> = faces.iter().filter_map(|f| Some((skrifa::FontRef::from_index(f.data.font.as_ref().as_ref(), f.data.index).ok()?, &**f))).collect();
    let mut path = BezPath::new();
    let Some((first, _)) = refs.first() else { return Run { path, adv: fs * 0.5 * text.chars().count() as f32, mid: fs * 0.3, ink: Rect::ZERO } };
    let maps: Vec<_> = refs.iter().map(|r| r.0.charmap()).collect();
    let m = first.metrics(skrifa::instance::Size::new(fs), skrifa::instance::LocationRef::default());
    let (a, d) = (m.ascent.max(1.), (-m.descent).max(0.));
    let mid = (a - d) / (a + d) * fs / 2.; // (the em square's middle: (ascent − descent) / 2, the two made an em between them, as Blink's 'middle')
    let mut runs: Vec<(usize, usize, usize)> = Vec::new(); // (face, from, to: bytes)
    for (i, c) in text.char_indices() {
        let has = |k: usize| maps[k].map(c).is_some_and(|g| g.to_u32() != 0);
        let k = match runs.last() {
            Some(r) if has(r.0) || c.is_whitespace() || (c as u32) < 0x20 || matches!(c as u32, 0x200c | 0x200d | 0xfe00..=0xfe0f) => r.0,
            _ => (0..refs.len()).find(|&k| has(k)).unwrap_or(runs.last().map_or(0, |r| r.0)),
        };
        match runs.last_mut() {
            Some(r) if r.0 == k => r.2 = i + c.len_utf8(),
            _ => runs.push((k, i, i + c.len_utf8())),
        }
    }
    let mut x = 0f64;
    for (k, from, to) in runs {
        let (fref, face) = &refs[k];
        let upem = fref.metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default()).units_per_em.max(1) as f64;
        let scale = fs as f64 / upem;
        let vars: Vec<harfrust::Variation> = face.vars.iter().map(|&(tag, value)| harfrust::Variation { tag, value }).collect();
        let inst = (!vars.is_empty()).then(|| harfrust::ShaperInstance::from_variations(fref, vars));
        let id = face.data.font.as_ref().as_ref().as_ptr() as usize + face.data.index as usize;
        let gb = SHAPERS.with(|s| {
            let mut s = s.borrow_mut();
            let data = s.entry(id).or_insert_with(|| harfrust::ShaperData::new(fref));
            let shaper = data.shaper(fref).instance(inst.as_ref()).build();
            let mut buf = harfrust::UnicodeBuffer::new();
            buf.push_str(&text[from..to]);
            buf.guess_segment_properties();
            shaper.shape(buf, harfrust::ShapeOptions::new())
        });
        let glyphs = fref.outline_glyphs();
        let loc = fref.axes().location(face.vars.iter().copied());
        for (info, pos) in gb.glyph_infos().iter().zip(gb.glyph_positions()) {
            if let Some(g) = glyphs.get(skrifa::GlyphId::new(info.glyph_id)) {
                let mut pen = Pen { path: &mut path, dx: x + pos.x_offset as f64 * scale, dy: -(pos.y_offset as f64) * scale };
                let _ = g.draw(skrifa::outline::DrawSettings::unhinted(skrifa::instance::Size::new(fs), &loc), &mut pen);
            }
            x += pos.x_advance as f64 * scale;
        }
    }
    let ink = if path.elements().is_empty() { Rect::ZERO } else { path.bounding_box() };
    Run { path, adv: x as f32, mid, ink }
}

/// Which mask a drawing goes to: red (the fill), green (the outline); or it rubs out what's there (destination-out).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ch {
    R,
    G,
    Out,
}

/// A drawing in an entry: a path filled (None) or stroked that wide, into a mask, at an alpha.
pub struct Op {
    pub path: BezPath,
    pub stroke: Option<f32>,
    pub ch: Ch,
    pub alpha: f32,
}

/// An entry: its size on screen (px) and its drawings round (0, 0); once packed, its place in the atlas.
#[derive(Default)]
pub struct Entry {
    pub w: f32,
    pub h: f32,
    pub ops: Vec<Op>,
    /// (a word's: its width; a pill's: its box)
    pub tw: f32,
    pub bw: f32,
    pub bh: f32,
    pub ax: f32,
    pub ay: f32,
    pub aw: f32,
    pub ah: f32,
    pub uv: [f32; 4],
}

/// A shot's entries, each once (by its key).
#[derive(Default)]
pub struct Ents {
    pub list: Vec<Entry>,
    keys: HashMap<String, usize>,
}

/// An entry's place in a shot's list.
pub type E = usize;

impl Ents {
    /// The entry by its key, made by `make` the first time (the page's kinEntry).
    pub fn ent(&mut self, key: String, w: f32, h: f32, make: impl FnOnce() -> Vec<Op>) -> E {
        if let Some(&k) = self.keys.get(&key) {
            return k;
        }
        self.list.push(Entry { w, h, ops: make(), ..Default::default() });
        self.keys.insert(key, self.list.len() - 1);
        self.list.len() - 1
    }
}

/// How a word is drawn (kWord's o): its outline's width (px), outline only, drawn three times by a shaky hand (that
/// variant's seed), a neon tube (a thick outline round a thin core).
#[derive(Clone, Copy, Default)]
pub struct WordO {
    pub lw: f32,
    pub no_fill: bool,
    pub jit: u32,
    pub neon: bool,
}

// (a run's outline placed as the page's fillText(text, 0, 0) puts it: centred, its em square's middle at y 0)
fn centred(r: &Run, tf: Affine) -> BezPath {
    tf * (Affine::translate((-r.adv as f64 / 2., r.mid as f64)) * r.path.clone())
}

/// A word (or a letter) in the atlas (the page's kWord).
pub fn k_word(fo: &mut Fonts, es: &mut Ents, text: &str, f: Fnt, fs: f32, o: WordO) -> E {
    let r = fo.run(f, text, fs);
    let lw = o.lw;
    let pad_x = fs * 0.2 + lw;
    // (its cell: the ink's own reach above and below the middle, whichever's more, both ways — some faces stand far
    // taller than their size — and room for the outline, the jitter, an italic's lean)
    let (asc, desc) = r.reach();
    let reach = (fs * 0.6).max(asc).max(desc) + fs * 0.08 + lw;
    let w = r.adv.max((r.ink.x1 - r.ink.x0) as f32) + pad_x * 2.;
    let h = reach * 2.;
    let key = format!("w|{text}|{}|{fs}|{lw}|{}|{}|{}", f.id(), o.no_fill, o.jit, o.neon);
    let e = es.ent(key, w, h, || {
        let p = centred(&r, Affine::IDENTITY);
        if o.neon {
            return vec![Op { path: p.clone(), stroke: Some(fs * 0.045), ch: Ch::G, alpha: 1. }, Op { path: p, stroke: None, ch: Ch::R, alpha: 1. }];
        }
        if o.jit != 0 {
            let mut rr = Rand::new(o.jit);
            let mut j = |m: f32| (rr.f() - 0.5) * 2. * m;
            return (0..3)
                .map(|_| {
                    let (tx, ty, rot) = (j(fs * 0.014), j(fs * 0.014), j(0.014));
                    Op { path: centred(&r, Affine::translate((tx as f64, ty as f64)) * Affine::rotate(rot as f64)), stroke: Some(lw), ch: Ch::G, alpha: 1. }
                })
                .collect();
        }
        if !o.no_fill && lw > 0. {
            // (the outline outside the letters only: inside, a face's overlapping parts — Unbounded's — would show through)
            return vec![Op { path: p.clone(), stroke: Some(lw * 2.), ch: Ch::G, alpha: 1. }, Op { path: p.clone(), stroke: None, ch: Ch::Out, alpha: 1. }, Op { path: p, stroke: None, ch: Ch::R, alpha: 1. }];
        }
        let mut ops = Vec::new();
        if !o.no_fill {
            ops.push(Op { path: p.clone(), stroke: None, ch: Ch::R, alpha: 1. });
        }
        if lw > 0. {
            ops.push(Op { path: p, stroke: Some(lw), ch: Ch::G, alpha: 1. });
        }
        ops
    });
    es.list[e].tw = r.adv;
    e
}

fn poly(pts: impl IntoIterator<Item = (f32, f32)>, close: bool) -> BezPath {
    let mut p = BezPath::new();
    for (i, (x, y)) in pts.into_iter().enumerate() {
        if i == 0 {
            p.move_to((x as f64, y as f64));
        } else {
            p.line_to((x as f64, y as f64));
        }
    }
    if close {
        p.close_path();
    }
    p
}

/// A filled block (rough: its edges torn by that much of its height — a highlighter's stroke; ch: its mask).
pub fn k_rect(es: &mut Ents, w: f32, h: f32, rough: f32, seed: u32, ch: Ch) -> E {
    let key = format!("r|{}|{}|{rough}|{seed}|{ch:?}", w as i32, h as i32);
    es.ent(key, w + h * rough * 2. + 4., h * (1. + rough * 2.) + 4., || {
        if rough == 0. {
            return vec![Op { path: Rect::new(-w as f64 / 2., -h as f64 / 2., w as f64 / 2., h as f64 / 2.).to_path(0.1), stroke: None, ch, alpha: 1. }];
        }
        let mut r = Rand::new(seed);
        (0..3)
            .map(|_| {
                // three passes of a marker, each a little off
                let y0 = -h / 2. + (r.f() - 0.5) * h * rough;
                let y1 = h / 2. + (r.f() - 0.5) * h * rough;
                let n = 14;
                let mut pts = Vec::new();
                for i in 0..=n {
                    pts.push((-w / 2. + w * i as f32 / n as f32 + (r.f() - 0.5) * h * 0.1, y0 + (r.f() - 0.5) * h * rough));
                }
                for i in (0..=n).rev() {
                    pts.push((-w / 2. + w * i as f32 / n as f32 + (r.f() - 0.5) * h * 0.1, y1 + (r.f() - 0.5) * h * rough));
                }
                Op { path: poly(pts, true), stroke: None, ch, alpha: 0.45 }
            })
            .collect()
    })
}

/// A box scribbled round a word, twice over by a shaky hand (in green: the outline's colour).
pub fn k_box(es: &mut Ents, w: f32, h: f32, lw: f32, seed: u32) -> E {
    let p = h * 0.25;
    es.ent(format!("b|{}|{}|{seed}", w as i32, h as i32), w + p * 2. + lw * 2., h + p * 2. + lw * 2., || {
        let mut r = Rand::new(seed);
        let mut j = |m: f32| (r.f() - 0.5) * 2. * m;
        let (x0, y0, x1, y1) = (-w / 2., -h / 2., w / 2., h / 2.);
        (0..2)
            .map(|_| {
                let mut pts = vec![(x0 + j(p * 0.4), y0 + j(p * 0.3))];
                for (x, y) in [(x1, y0), (x1, y1), (x0, y1), (x0, y0)] {
                    pts.push((x + j(p * 0.4), y + j(p * 0.3)));
                }
                Op { path: poly(pts, false), stroke: Some(lw), ch: Ch::G, alpha: 1. }
            })
            .collect()
    })
}

/// A round dot.
pub fn k_dot(es: &mut Ents, s: f32) -> E {
    es.ent(format!("dot|{}", s as i32), s * 1.2, s * 1.2, || vec![Op { path: vello_cpu::kurbo::Circle::new((0., 0.), s as f64 / 2.).to_path(0.05), stroke: None, ch: Ch::R, alpha: 1. }])
}

/// A four-pointed glint. (No look has one since 22 Dec: kept for whoever needs it.)
#[allow(dead_code)]
pub fn k_star(es: &mut Ents, s: f32) -> E {
    es.ent(format!("star|{}", s as i32), s, s, || {
        let pts = (0..8).map(|i| {
            let a = i as f32 * std::f32::consts::PI / 4.;
            let r = if i % 2 == 1 { s * 0.07 } else { s * 0.5 };
            (a.sin() * r, -a.cos() * r)
        });
        vec![Op { path: poly(pts, true), stroke: None, ch: Ch::R, alpha: 1. }]
    })
}

/// A rounded box (r: its corners); tail: a chat bubble's, at a bottom corner (-1 the left, 1 the right).
pub fn k_pill(es: &mut Ents, w: f32, h: f32, r: f32, tail: i32) -> E {
    let e = es.ent(format!("p|{}|{}|{}|{tail}", w as i32, h as i32, r as i32), w + r * 2., h + r, || {
        let rr = r.min(h / 2.) as f64;
        let mut ops = vec![Op { path: vello_cpu::kurbo::RoundedRect::new(-w as f64 / 2., -h as f64 / 2., w as f64 / 2., h as f64 / 2., rr).to_path(0.05), stroke: None, ch: Ch::R, alpha: 1. }];
        if tail != 0 {
            let t = tail as f64;
            let (r, x, y) = (r as f64, t * w as f64 / 2., h as f64 / 2.); // (out of the corner's curve, down to a point, and back up under it)
            let mut p = BezPath::new();
            p.move_to((x - t * r * 1.1, y - r * 0.5));
            p.quad_to((x - t * r * 0.1, y), (x + t * r * 0.45, y + r * 0.3));
            p.quad_to((x - t * r * 0.35, y + r * 0.15), (x - t * r * 1.3, y - r * 0.05));
            p.close_path();
            ops.push(Op { path: p, stroke: None, ch: Ch::R, alpha: 1. });
        }
        ops
    });
    (es.list[e].bw, es.list[e].bh) = (w, h);
    e
}

/// A slanted bar (sk: how far its top runs on past its bottom).
pub fn k_slant(es: &mut Ents, w: f32, h: f32, sk: f32) -> E {
    es.ent(format!("sl|{}|{}|{}", w as i32, h as i32, sk as i32), w + sk, h, || {
        let pts = [(-w / 2. + sk / 2., -h / 2.), (w / 2. + sk / 2., -h / 2.), (w / 2. - sk / 2., h / 2.), (-w / 2. - sk / 2., h / 2.)];
        vec![Op { path: poly(pts, true), stroke: None, ch: Ch::R, alpha: 1. }]
    })
}

// ---- the themes' looks' pieces (the page's kStick, kBurst, kFrame, kCross) ----

// (a path stroked as a canvas strokes it unless told otherwise — square corners, flat ends — made a shape to fill: the
// painter here strokes round)
fn sharp(p: &BezPath, w: f32) -> BezPath {
    let st = Stroke::new(w as f64).with_caps(Cap::Butt).with_join(Join::Miter).with_miter_limit(10.);
    vello_cpu::kurbo::stroke(p.iter(), &st, &Default::default(), 0.02)
}

/// A stick figure in a pose — 0 waving, 1 cheering, 2 pointing back, 3 kicking, 4 jumping, 5 dancing — its feet at the
/// bottom of its box.
pub fn k_stick(es: &mut Ents, s: f32, pose: usize) -> E {
    // (each pose: the hip raised, then the angles of the upper and lower arms, both, and of the legs; 0 straight down)
    const P: [[f32; 9]; 6] = [
        [0., -0.3, -0.2, 2.6, 2.9, -0.25, -0.15, 0.25, 0.15],
        [0.02, -2.6, -2.9, 2.6, 2.9, -0.35, -0.2, 0.35, 0.2],
        [0., -1.57, -1.57, 0.4, 0.2, -0.2, -0.1, 0.2, 0.1],
        [0., -1.2, -0.6, 1.9, 1.5, -0.15, -0.1, 1.25, 1.65],
        [0.12, -2.4, -2.9, 2.4, 2.9, -0.9, 0.4, 0.9, -0.4],
        [0.03, -2.5, -3., 0.5, 1.2, -0.45, 0.05, 0.2, 0.2],
    ];
    es.ent(format!("stick|{pose}|{}", s as i32), s * 1.1, s * 1.2, || {
        let p = P[pose];
        let lb = |a: (f32, f32), ang: f32, len: f32| (a.0 + len * ang.sin(), a.1 + len * ang.cos());
        let hip = (0., s * (0.1 - p[0]));
        let nk = (0., hip.1 - s * 0.32);
        let (e1, e2) = (lb(nk, p[1], s * 0.17), lb(nk, p[3], s * 0.17));
        let (h1, h2) = (lb(e1, p[2], s * 0.16), lb(e2, p[4], s * 0.16));
        let (k1, k2) = (lb(hip, p[5], s * 0.25), lb(hip, p[7], s * 0.25));
        let (f1, f2) = (lb(k1, p[6], s * 0.25), lb(k2, p[8], s * 0.25));
        let mut body = BezPath::new();
        for (a, b) in [(hip, nk), (nk, e1), (e1, h1), (nk, e2), (e2, h2), (hip, k1), (k1, f1), (hip, k2), (k2, f2)] {
            body.move_to((a.0 as f64, a.1 as f64));
            body.line_to((b.0 as f64, b.1 as f64));
        }
        let head = vello_cpu::kurbo::Circle::new((0., (nk.1 - s * 0.11) as f64), (s * 0.085) as f64).to_path(0.05);
        vec![Op { path: body, stroke: Some(s * 0.045), ch: Ch::R, alpha: 1. }, Op { path: head, stroke: None, ch: Ch::R, alpha: 1. }]
    })
}

/// A comic burst: a star of uneven points, r across, outlined (green: the outline's colour) — made at half its size, as
/// it's big and flat (a chorus's cut at 1080 p took a frame and more): drawn at s 2.
pub fn k_burst(es: &mut Ents, r: f32, seed: u32) -> E {
    let r = r / 2.;
    es.ent(format!("burst|{}|{seed}", r as i32), r * 1.04, r * 1.04, || {
        let (mut rnd, n) = (Rand::new(seed), 14);
        let star = poly(
            (0..n * 2).map(|i| {
                let a = i as f32 / (n * 2) as f32 * std::f32::consts::PI * 2.;
                let rr = if i % 2 == 1 { 0.3 + rnd.f() * 0.06 } else { 0.45 + rnd.f() * 0.04 } * r;
                (a.cos() * rr, a.sin() * rr)
            }),
            true,
        );
        let edge = sharp(&star, r * 0.022);
        vec![Op { path: star, stroke: None, ch: Ch::R, alpha: 1. }, Op { path: edge, stroke: None, ch: Ch::G, alpha: 1. }]
    })
}

/// A frame: a box's outline alone, lw wide.
pub fn k_frame(es: &mut Ents, w: f32, h: f32, lw: f32) -> E {
    es.ent(format!("fr|{}|{}|{}", w as i32, h as i32, lw as i32), w + lw * 2., h + lw * 2., || {
        let r = Rect::new(-w as f64 / 2., -h as f64 / 2., w as f64 / 2., h as f64 / 2.).to_path(0.1);
        vec![Op { path: sharp(&r, lw), stroke: None, ch: Ch::R, alpha: 1. }]
    })
}

/// A crosshair: a ring, four ticks across it, a dot in the middle.
pub fn k_cross(es: &mut Ents, s: f32) -> E {
    es.ent(format!("cross|{}", s as i32), s, s, || {
        let mut p = vello_cpu::kurbo::Circle::new((0., 0.), (s * 0.3) as f64).to_path(0.05);
        for (x, y) in [(0., -1.), (0., 1.), (-1., 0.), (1., 0.)] {
            p.move_to(((x * s * 0.14) as f64, (y * s * 0.14) as f64));
            p.line_to(((x * s * 0.48) as f64, (y * s * 0.48) as f64));
        }
        let dot = vello_cpu::kurbo::Circle::new((0., 0.), (s * 0.05) as f64).to_path(0.05);
        vec![Op { path: sharp(&p, s * 0.09), stroke: None, ch: Ch::R, alpha: 1. }, Op { path: dot, stroke: None, ch: Ch::R, alpha: 1. }]
    })
}

/// The atlas's room round each entry (px).
const PAD: f32 = 8.;

/// Packs the entries in rows (all a little smaller if they don't fit) and draws them: the atlas, `id` its name.
pub fn raster(es: &mut Ents, id: u64) -> Sheet {
    let aw = AW as f32;
    let (mut sc, mut hh) = (1f32, 0f32);
    while sc > 0.12 {
        let (mut x, mut y, mut row, mut ok) = (0f32, 0f32, 0f32, true);
        for e in es.list.iter_mut() {
            let (w, h) = ((e.w * sc).ceil() + PAD * 2., (e.h * sc).ceil() + PAD * 2.);
            if w > aw {
                ok = false;
                break;
            }
            if x + w > aw {
                (x, y, row) = (0., y + row, 0.);
            }
            (e.ax, e.ay, e.aw, e.ah) = (x + PAD, y + PAD, w - PAD * 2., h - PAD * 2.);
            x += w;
            row = row.max(h);
        }
        hh = y + row;
        if ok && hh <= aw {
            break;
        }
        sc *= 0.8;
    }
    let h = (hh.ceil() as u32).clamp(1, AW);
    let mut px = vec![0u8; (AW * h * 2) as usize];
    for e in es.list.iter_mut() {
        e.uv = [e.ax / aw, e.ay / aw, (e.ax + e.aw) / aw, (e.ay + e.ah) / aw];
        draw(e, &mut px, h);
    }
    Sheet { id, h, px }
}

// An entry drawn into its cell (and the room round it), each drawing's coverage added to its mask as the page's
// 'lighter' adds them, or rubbing out what's there.
fn draw(e: &Entry, px: &mut [u8], ah: u32) {
    let (x0, y0) = ((e.ax - PAD).max(0.) as u32, (e.ay - PAD).max(0.) as u32);
    let cw = ((e.aw + PAD * 2.) as u32).min(AW - x0).max(1);
    let ch = ((e.ah + PAD * 2.) as u32).min(ah.saturating_sub(y0)).max(1);
    if e.ops.is_empty() || e.w <= 0. || e.h <= 0. {
        return;
    }
    let tf = Affine::translate(((e.ax - x0 as f32 + e.aw / 2.) as f64, (e.ay - y0 as f32 + e.ah / 2.) as f64)) * Affine::scale_non_uniform((e.aw / e.w) as f64, (e.ah / e.h) as f64);
    let n = (cw * ch) as usize;
    let mut m = vec![[0f32; 2]; n];
    let mut cx = vello_cpu::RenderContext::new(cw as u16, ch as u16);
    let mut pm = vello_cpu::Pixmap::new(cw as u16, ch as u16);
    let mut res = vello_cpu::Resources::new();
    for op in &e.ops {
        cx.reset();
        cx.set_transform(tf);
        cx.set_paint(vello_cpu::color::palette::css::WHITE);
        match op.stroke {
            Some(sw) => {
                cx.set_stroke(Stroke::new(sw as f64).with_caps(Cap::Round).with_join(Join::Round));
                cx.stroke_path(&op.path);
            }
            None => cx.fill_path(&op.path),
        }
        cx.flush();
        pm.data_as_u8_slice_mut().fill(0);
        cx.render(&mut pm, &mut res);
        for (k, p) in pm.data_as_u8_slice().chunks_exact(4).enumerate() {
            let a = p[3] as f32 / 255. * op.alpha;
            match op.ch {
                Ch::R => m[k][0] = (m[k][0] + a).min(1.),
                Ch::G => m[k][1] = (m[k][1] + a).min(1.),
                Ch::Out => (m[k][0], m[k][1]) = (m[k][0] * (1. - a), m[k][1] * (1. - a)),
            }
        }
    }
    for y in 0..ch {
        for x in 0..cw {
            let v = m[(y * cw + x) as usize];
            let at = (((y0 + y) * AW + x0 + x) * 2) as usize;
            px[at] = px[at].saturating_add((v[0] * 255. + 0.5) as u8);
            px[at + 1] = px[at + 1].saturating_add((v[1] * 255. + 0.5) as u8);
        }
    }
}
