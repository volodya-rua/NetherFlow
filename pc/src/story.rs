// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Story clips: a song's options' "Make a story" (the page's makeStory, storyBase, storyLyricsBlock, storyVideo,
// shareStory and its #story dialog), grown into a maker. "Your story" shows the story as it'll be, made again off the
// screen's thread as each option changes (story/maker.rs: the dialog), beside its options: the clip, from when to when
// (its handles on the song's timeline, or a lyric line pressed); its lyrics — on or off, how many lines, their style,
// size, place, alignment and font; what's shown — the cover (big, small, a turning record or none), the title and
// artist, a timeline, beat bars, the mark; its background — the app's, any of its scenes (moving through the video as
// they do in the app), the cover blurred, the Gradient, a colour, or your own picture, dimmed and blurred as you like;
// and its format — 9:16, square or wide, 720p or 1080p, 30 or 60 a second (story/draw.rs draws it). Save picture and
// Copy take the picture as it's shown, at its full size; Save video makes the video with the options in force — H.264
// and AAC in an MP4 by Windows' own encoders (story/mf.rs), the song's own sound for the clip — and saves it when it's
// ready, in Pictures as Your stats' card is. The options last used are kept (netherflow.storyopts).
mod draw;
mod maker;
#[cfg(windows)]
mod mf;
mod moving;

use crate::icons;
use crate::model::Track;
use crate::ui::{txt, Fam};
use crate::{net, App};
use eframe::egui::{self, Color32};
use eframe::egui_wgpu;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

/// The backgrounds a story draws itself (the page's PLAIN); every other one is the renderer's own scene.
const PLAIN: [&str; 4] = ["Gradient", "Cover", "Pictures", crate::settings::SIDE];
const CLIP: f64 = 15.; // (a clip's first length: the page's STORY_CLIP)
/// The background that's a file of yours: a picture, a moving one or a video (moving through the video: story/moving.rs).
const OWN: &str = "Picture or video";

// the page's ico('story'): a phone, a face on it
static STORY: icons::Icon = icons::Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[icons::P::SR(6., 2.5, 12., 19., 2.5), icons::P::SC(12., 10.5, 3.2), icons::P::S("M9 16.5h6")] };

// (the screen's renderer: a scene's frames are drawn with its device, by programs of their own)
pub(crate) static GPU: crate::crash::Of<egui_wgpu::RenderState> = crate::crash::Of::new();

/// As the window opens (main.rs): the renderer a story's backdrop is drawn with.
pub fn gpu(rs: &egui_wgpu::RenderState) {
    GPU.set(rs.clone());
}

/// The graphics card gone (main.rs, forget): what was made on it.
#[cfg(target_os = "android")]
pub fn gone() {
    GPU.clear();
    // (not waited for: a story's preview may be at that card, and hang there)
    std::thread::spawn(|| drop(draw::SCENE.lock().unwrap_or_else(|e| e.into_inner()).take()));
}

/// What a press of this part's does: Act::Story(..) in a screen's `acts`, done in story_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// The song's options' Make a story.
    Make(Track),
    Close,
    /// Copy: the picture on the clipboard.
    Copy,
    /// Save picture.
    Picture,
    /// Save video: made with the options in force, saved when it's ready.
    Video,
    /// An option given a value (its name, the value).
    Set(String, String),
    /// The clip from (and/or) to, in seconds of the song.
    Clip(Option<f64>, Option<f64>),
    /// Your picture or video: a file of yours (copied into the profile's folder first).
    File(String),
    /// Choose a picture or video… (Windows' file box) and Pick a colour… (the app's picker).
    PickFile,
    PickColour,
    /// The options' list scrolled to (a test's: the wheel does it).
    Scroll(f32),
}

/// What its threads say back.
pub enum Msg {
    /// The song's cover and its lyrics found — (when, words, each word's own times), and the line being sung.
    Got(u64, Option<image::RgbaImage>, Vec<(f64, String, Vec<(f64, f64)>)>, Option<usize>),
    /// The picture made for some options, or why not.
    Picture(u64, Result<Pic, String>),
    /// How far the video's got.
    Note(u64, String),
    /// The video made — where, and the tests' checks of it — or why not.
    Video(u64, Result<(PathBuf, String), String>),
    /// A colour picked in the picker.
    Colour(u32),
    /// A picture or video chosen, kept in the profile's folder: its path (None: it couldn't be read).
    Kept(Option<String>),
    /// The video copied into Pictures: where, or why not.
    Saved(Result<PathBuf, String>),
}

/// The options: (name, its choices — none: a number or words of its own —, its first value).
const OPTS: &[(&str, &[&str], &str)] = &[
    ("Lyrics", &["On", "Off"], "On"),
    ("Lines", &["1", "2", "3", "4"], "3"),
    ("Style", &["Fade", "Word by word", "Karaoke", "Pop"], "Fade"),
    ("Size", &["Small", "Medium", "Large", "Huge"], "Medium"),
    ("Place", &["Top", "Middle", "Bottom"], "Bottom"),
    ("Alignment", &["Left", "Centre", "Right"], "Centre"),
    ("Font", &[], ""),
    ("Cover", &["Big", "Small", "Record", "Off"], "Big"),
    ("Title and artist", &["On", "Off"], "On"),
    ("Timeline", &["On", "Off"], "Off"),
    ("Beat bars", &["On", "Off"], "Off"),
    ("Background", &[], "As the app"),
    ("Colour", &[], "#7C5CFF"),
    ("Picture", &[], ""),
    ("Fit", &["Fill", "Fit"], "Fill"),
    ("Position", &["Top", "Middle", "Bottom"], "Middle"),
    ("Dim", &[], "0"),
    ("Blur", &[], "0"),
    ("Format", &["Story", "Square", "Wide"], "Story"),
    ("Video", &["720p", "1080p"], "1080p"),
    ("Frames", &["30", "60"], "30"),
];

/// A story's options: each by its name, and the clip (seconds of the song).
#[derive(Clone, PartialEq, Debug)]
pub struct Opts {
    v: BTreeMap<&'static str, String>,
    pub from: f64,
    pub to: f64,
}

/// The fonts a story's lyrics can be in: the lyrics' own pairs, as Settings › Lyrics font lists them — a theme's own
/// first while it's on.
fn fonts() -> Vec<&'static str> {
    let now = crate::fonts::now().name;
    let pairs = crate::fonts::PAIRS.iter().map(|p| p.name);
    if crate::fonts::PAIRS.iter().any(|p| p.name == now) { pairs.collect() } else { std::iter::once(now).chain(pairs).collect() }
}

/// The backgrounds it can have: the app's, any of its scenes (the mood menu's list), your Pictures and Your video when
/// they're set up (`mine`: the picture shown, the video's id), the cover blurred, the Gradient, a colour, your picture.
fn backs(mine: &[String; 2]) -> Vec<&'static str> {
    let own = |b: &&str| !["Pictures", crate::wall::NAME, "Cover", crate::settings::SIDE, crate::extreme::mv::OWN, "GoFlow", "Gradient"].contains(b) && crate::gfx::scene(b).is_some();
    let set_up = ["Pictures", crate::extreme::mv::OWN].into_iter().zip(mine).filter(|x| !x.1.is_empty()).map(|x| x.0);
    std::iter::once("As the app").chain(crate::settings::BACKGROUNDS.iter().copied().filter(own)).chain(set_up).chain(["Cover", "Gradient", "Colour", OWN]).collect()
}

impl Opts {
    /// The first options, then those kept (each kept one that's still a value it can have).
    fn kept(v: &Value) -> Opts {
        let mut o = Opts { v: OPTS.iter().map(|(k, _, d)| (*k, d.to_string())).collect(), from: 0., to: CLIP };
        o.v.insert("Font", crate::fonts::now().name.into());
        for (k, _, _) in OPTS {
            if let Some(x) = v.get(*k).and_then(Value::as_str) {
                // (kept before videos could be, or under a background's old name)
                o.set(k, if *k != "Background" { x } else if x == "Picture" { OWN } else { crate::settings::bg_named(x).unwrap_or(x) });
            }
        }
        o.to = v.get("len").and_then(Value::as_f64).unwrap_or(CLIP);
        o
    }
    fn json(&self) -> Value {
        let mut m: serde_json::Map<String, Value> = self.v.iter().map(|(k, v)| (k.to_string(), Value::from(v.as_str()))).collect();
        m.insert("len".into(), Value::from(((self.to - self.from) * 10.).round() / 10.));
        Value::Object(m)
    }
    pub fn get(&self, k: &str) -> &str {
        self.v.get(k).map_or("", |s| s.as_str())
    }
    pub fn on(&self, k: &str) -> bool {
        self.get(k) == "On"
    }
    pub fn num(&self, k: &str) -> f32 {
        self.get(k).parse().unwrap_or(0.)
    }
    /// An option given a value, if it's one it can have: whether it was.
    fn set(&mut self, k: &str, x: &str) -> bool {
        let Some((name, choices, _)) = OPTS.iter().find(|o| o.0 == k) else { return false };
        let ok = match *name {
            _ if !choices.is_empty() => choices.contains(&x),
            "Font" => fonts().contains(&x),
            "Background" => backs(&[" ".into(), " ".into()]).contains(&x), // (one not set up now: the cover, saying so)
            "Colour" => crate::moods::hex_of(x).is_some(),
            "Dim" => x.parse::<u32>().is_ok_and(|n| n <= 80),
            "Blur" => x.parse::<u32>().is_ok_and(|n| n <= 100),
            _ => true,
        };
        if ok {
            self.v.insert(name, if *name == "Colour" { x.to_uppercase() } else { x.to_string() });
        }
        ok
    }
    /// The options in force, for the tests' log.
    fn about(&self) -> String {
        let shown = |k: &&str| !matches!(*k, "Picture" | "Colour") || matches!((self.get("Background"), *k), (OWN, "Picture") | ("Colour", "Colour"));
        self.v.iter().filter(|(k, _)| shown(k)).map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")
    }
}

/// A lyric line: when (NaN: not timed), its words, each word's own times where the lyrics have them.
#[derive(Clone, Debug)]
pub struct L {
    pub t: f64,
    pub text: String,
    pub words: Vec<(f64, f64)>,
}

/// What a story is drawn from, whatever its options: the song, its cover and lyrics, the mood, where its sound is.
pub struct Data {
    t: Track,
    cur: bool,
    art: Option<image::RgbaImage>,
    ls: Vec<L>,
    at: Option<usize>,
    timed: bool,
    len: f64,
    shift: f64,
    pal: [[f32; 4]; 4],
    fx: [f32; 4],
    fx_t: f32,
    app_bg: &'static str,
    mine: [String; 2], // (your Pictures' picture shown now, Your video's id: each empty when it isn't set up)
    door: u16,
    src: Src,
}

/// The picture: itself, full size (Save picture's and the clipboard's), as the dialog shows it, the options it's for,
/// and what's said of your picture or video by its choice (draw::Prep's note).
pub struct Pic {
    full: egui::ColorImage,
    small: egui::ColorImage,
    opts: Opts,
    about: String,
    back: String,
}

// (the dialog's picture's pixels for a box of w × h points at ppp: the format's shape, as big as fits)
fn pic_px(format: &str, w: f32, h: f32, ppp: f32) -> [usize; 2] {
    let (fw, fh) = draw::size(format);
    let k = (w / fw as f32).min(h / fh as f32);
    [((fw as f32 * k) * ppp).round().max(1.) as usize, ((fh as f32 * k) * ppp).round().max(1.) as usize]
}

// (the picture made w × h, once, well: Catmull-Rom, its words as sharp as the screen can show them)
fn shown_at(full: &egui::ColorImage, [w, h]: [usize; 2]) -> egui::ColorImage {
    let [fw, fh] = full.size;
    let Some(im) = image::RgbaImage::from_raw(fw as u32, fh as u32, full.as_raw().to_vec()) else { return egui::ColorImage::filled([w, h], Color32::BLACK) };
    egui::ColorImage::from_rgba_premultiplied([w, h], image::imageops::resize(&im, w as u32, h as u32, image::imageops::FilterType::CatmullRom).as_raw())
}

/// Where the timeline's being dragged: an end, or the whole clip (grabbed this far from its start).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    From,
    To,
    Move(f64),
}

/// The story being made or shown.
struct Story {
    t: Track,
    cur: bool,
    name: String, // (its files' name, as the page names them)
    data: Option<Arc<Data>>,
    opts: Opts,
    asked: Option<Opts>,  // (the options the picture being made is for)
    changed: f64,         // (when they last changed: the picture's made again once they've stayed a moment)
    pic: Option<(Pic, egui::TextureHandle)>,
    px: [usize; 2], // (the picture's pixels in the dialog)
    note: String,
    video: Option<(Opts, u32)>, // (the video being made: its options, and how far it's got, in %)
    saved: Vec<String>,
    about: String,  // (the tests' log: its lyrics, its clip, its options, its checks)
    checks: String, // (… and the saved ones')
    scroll: f32,    // (the options' list, scrolled)
    lines_scroll: f32,
    drag: Option<Drag>,
    later: Vec<Act>, // (Copy or Save picture pressed while the picture for the options as they are was being made)
    at: [f32; 4],    // (where the picture is on the screen, for the tests)
}

/// What the phone's sheet shows of the story open (story_shown).
pub(crate) struct Shown {
    pub song: String,
    pub from: f64,
    pub to: f64,
    pub len: f64,
    pub loaded: bool,
    pub made: bool,
    pub note: String,
    pub video: Option<u32>,
    pub colour: Option<String>,
    pub dim: f32,
    pub blur: f32,
    pub rows: Vec<ShownRow>,
}

/// One option: its section, its words, its name, its choices, the one in force, whether it can be changed now.
pub(crate) struct ShownRow {
    pub section: &'static str,
    pub label: &'static str,
    pub name: &'static str,
    pub choices: Vec<String>,
    pub cur: String,
    pub on: bool,
}

/// What it remembers while the app runs: App.story.
#[derive(Default)]
pub struct State {
    job: u64,
    now: Arc<AtomicU64>, // (the story going: a thread whose isn't stops)
    pic: u64,
    pic_now: Arc<AtomicU64>, // (the picture being made: one for older options stops)
    vid: u64,
    vid_now: Arc<AtomicU64>, // (the video being made)
    open: Option<Story>,
    making: Vec<std::thread::JoinHandle<()>>, // (its threads: waited for as the app quits)
}
// ---------- the words: sizes and rows as the page's canvas finds them ----------

// The page's storyRows: words onto rows no wider than `max_w` (a word too long alone gets a row of its own).
fn rows(text: &str, max_w: f32, w: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if line.is_empty() || w(&next) <= max_w {
            line = next;
        } else {
            out.push(std::mem::replace(&mut line, word.to_string()));
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

// The page's storyFit: the biggest size from `max` down to `min`, 2 at a time, whose rows are no more than `most` and
// all fit; else the smallest, cut to `most` rows ending in "…". `w100`: a text's width at 100 px.
fn fit(text: &str, max: f32, min: f32, max_w: f32, most: usize, w100: &dyn Fn(&str) -> f32) -> (f32, Vec<String>) {
    let mut size = max;
    while size >= min {
        let w = |s: &str| w100(s) * size / 100.;
        let r = rows(text, max_w, &w);
        if r.len() <= most && r.iter().all(|x| w(x) <= max_w) {
            return (size, r);
        }
        size -= 2.;
    }
    let mut r = rows(text, max_w, &|s: &str| w100(s) * min / 100.);
    if r.len() > most {
        r.truncate(most);
        r[most - 1].push('…');
    }
    (min, r)
}

// The page's storyOne: on one row, cut short with "…" if it must be.
fn one(text: &str, max_w: f32, w: &dyn Fn(&str) -> f32) -> String {
    if w(text) <= max_w {
        return text.to_string();
    }
    let mut t = text.to_string();
    while !t.is_empty() && w(&format!("{t}…")) > max_w {
        t.pop();
    }
    format!("{}…", t.trim_end())
}

// The page's storyLines, from what was found: the lines with words, the one to start from — the one being sung, else
// the hook (the line sung most often: the first of them) — and whether they're timed.
fn lines(found: &[L], now: Option<usize>) -> (Vec<L>, Option<usize>, bool) {
    let keep = |s: &str| !s.trim().is_empty() && !s.chars().all(|c| matches!(c, '♪' | '●' | '.') || c.is_whitespace());
    let kept: Vec<(usize, &L)> = found.iter().enumerate().filter(|l| keep(&l.1.text)).collect();
    let timed = kept.first().is_some_and(|l| !l.1.t.is_nan());
    let mut at = now.and_then(|n| kept.iter().position(|l| l.0 == n));
    if let (None, true, Some(n)) = (at, timed, now) {
        at = kept.iter().rposition(|l| l.1.t <= found[n].t);
    }
    if at.is_none() && !kept.is_empty() {
        let key = |s: &str| s.trim().to_lowercase();
        let mut n: HashMap<String, usize> = HashMap::new();
        for l in &kept {
            *n.entry(key(&l.1.text)).or_default() += 1;
        }
        let mut best = 0;
        for (i, l) in kept.iter().enumerate() {
            if n[&key(&l.1.text)] > n[&key(&kept[best].1.text)] {
                best = i;
            }
        }
        at = Some(best);
    }
    (kept.into_iter().map(|l| l.1.clone()).collect(), at, timed)
}

// The page's lineAt: the line shown at `lt` on the lyrics' clock — the one sung by then (not timed: the first, always).
fn line_at(ls: &[L], at: Option<usize>, timed: bool, lt: f64) -> Option<usize> {
    let mut i = at?;
    if timed {
        while i + 1 < ls.len() && ls[i + 1].t <= lt {
            i += 1;
        }
        while i > 0 && ls[i].t > lt {
            i -= 1;
        }
    }
    Some(i)
}

// Where in the song the clip starts (the page's storyVideo): a moment before the line (moved by the lyrics' shift),
// else where the song playing is, else 30 % in — never so late that the clip's `secs` don't fit.
fn clip_from(line: Option<f64>, shift: f64, playing: Option<f64>, len: f64, secs: f64) -> f64 {
    let from = match (line, playing) {
        (Some(l), _) => l - 0.4 - shift,
        (None, Some(t)) => t,
        _ => len * 0.3,
    };
    from.min(len - secs - 0.5).max(0.)
}

/// A clip's shortest and longest.
const SHORTEST: f64 = 3.;
const LONGEST: f64 = 60.;

// The clip kept inside the song, 3 to 60 s long: the end that was moved where it was put, as far as it can go, the
// other giving way (both moved: its length kept).
fn clip_fit(from: f64, to: f64, len: f64, moved: Drag) -> (f64, f64) {
    let short = SHORTEST.min(len);
    match moved {
        Drag::From => {
            let from = from.clamp(0., (len - short).max(0.));
            (from, to.clamp(from + short, (from + LONGEST).min(len)))
        }
        Drag::To => {
            let to = to.clamp(short, len);
            (from.clamp((to - LONGEST).max(0.), to - short), to)
        }
        Drag::Move(_) => {
            let d = (to - from).clamp(short, LONGEST.min(len));
            let from = from.clamp(0., len - d);
            (from, from + d)
        }
    }
}

// (the clip with From or To set — one past its other end moving the whole clip, its length kept as far as the song
// lets it — or both)
fn clip_set(was: (f64, f64), from: Option<f64>, to: Option<f64>, len: f64) -> (f64, f64) {
    let d = was.1 - was.0;
    match (from, to) {
        (Some(f), Some(t)) => clip_fit(f, t, len, Drag::Move(0.)),
        (Some(f), None) if f >= was.1 => clip_fit(f, f + d, len, Drag::From),
        (Some(f), None) => clip_fit(f, was.1, len, Drag::From),
        (None, Some(t)) if t <= was.0 => clip_fit(t - d, t, len, Drag::To),
        (None, t) => clip_fit(was.0, t.unwrap_or(was.1), len, Drag::To),
    }
}

// (a moment moved to the nearest of `marks` within `near` seconds of it: a handle dropped by a lyric line's start)
fn snap(t: f64, marks: &[f64], near: f64) -> f64 {
    marks.iter().copied().filter(|m| (m - t).abs() <= near).min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())).unwrap_or(t)
}

// (the lines a clip shows, on the lyrics' clock moved by `shift`)
fn in_clip(ls: &[L], at: Option<usize>, timed: bool, from: f64, to: f64, shift: f64) -> std::collections::BTreeSet<usize> {
    let n = ((to - from) * 30.).round().max(1.) as usize;
    (0..n).filter_map(|i| line_at(ls, at, timed, from + shift + i as f64 / 30.)).collect()
}

// The files' name, as the page's: "NetherFlow - <title> story", what a file name can't have taken out.
fn file_name(title: &str) -> String {
    format!("NetherFlow - {title} story").chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect()
}

// (another rate turned to 48 kHz, as the page's OfflineAudioContext does: in a straight line between samples)
// ponytail: linear, for the rare file at another rate; the engine's windowed-sinc resampler if it's ever heard
fn at_48k(rate: u32, a: Vec<[f32; 2]>) -> (u32, Vec<[f32; 2]>) {
    if rate == 44_100 || rate == 48_000 || a.is_empty() {
        return (rate, a);
    }
    let n = (a.len() as f64 * 48_000. / rate as f64) as usize;
    let b = (0..n)
        .map(|i| {
            let x = i as f64 * rate as f64 / 48_000.;
            let (j, k) = (x as usize, (x.fract()) as f32);
            let (p, q) = (a[j.min(a.len() - 1)], a[(j + 1).min(a.len() - 1)]);
            [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k]
        })
        .collect();
    (48_000, b)
}

// ---------- the drawing: a canvas of its own, in the page's numbers (story/draw.rs draws with it) ----------

/// A picture being drawn: premultiplied colours in the screen's own (sRGB) numbers, as the page's canvas keeps them.
#[derive(Clone)]
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0.; 4]; w * h] }
    }
    // (a colour, premultiplied by its coverage k, laid over the pixel at i)
    fn over(&mut self, i: usize, c: [f32; 3], k: f32) {
        let d = &mut self.px[i];
        for j in 0..3 {
            d[j] = c[j] + d[j] * (1. - k);
        }
        d[3] = k + d[3] * (1. - k);
    }
}

// (how much of the pixel centred at x, y a rounded box covers: its signed distance, smoothed over a pixel)
fn rounded(x: f32, y: f32, r: [f32; 4], rad: f32) -> f32 {
    let (qx, qy) = ((x - r[0] - r[2] / 2.).abs() - (r[2] / 2. - rad), (y - r[1] - r[3] / 2.).abs() - (r[3] / 2. - rad));
    qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - rad
}

/// Words to draw: laid out by the screen's own text engine (every script and emoji as the screen has them), where their
/// baseline starts (the canvas's pixels) and their colour (straight, its opacity last).
struct Word {
    g: Arc<egui::Galley>,
    at: [f32; 2],
    col: [f32; 4],
}

// (the words' glyphs from the text engine's own pictures, onto a canvas whose top is at `top`: in their colour — an
// emoji in its own — at their opacity)
fn words(c: &mut Canvas, ws: &[Word], atlas: &egui::ColorImage, ppp: f32, top: f32) {
    let aw = atlas.size[0];
    for w in ws {
        let base = w.g.rows.first().and_then(|r| r.glyphs.first().map(|gl| r.pos.y + gl.pos.y)).unwrap_or(0.);
        for row in &w.g.rows {
            for gl in &row.glyphs {
                let uv = gl.uv_rect;
                if uv.is_nothing() {
                    continue;
                }
                let lt = row.pos + gl.pos.to_vec2() + uv.offset;
                let (x0, y0) = ((w.at[0] + lt.x * ppp).round() as i64, (w.at[1] - top + (lt.y - base) * ppp).round() as i64);
                for ty in 0..(uv.max[1] - uv.min[1]) as i64 {
                    for tx in 0..(uv.max[0] - uv.min[0]) as i64 {
                        let (x, y) = (x0 + tx, y0 + ty);
                        if x < 0 || y < 0 || x >= c.w as i64 || y >= c.h as i64 {
                            continue;
                        }
                        let p = atlas.pixels[(uv.min[1] as usize + ty as usize) * aw + uv.min[0] as usize + tx as usize];
                        let k = p.a() as f32 / 255. * w.col[3];
                        if k <= 0. {
                            continue;
                        }
                        let src = if gl.is_color { [p.r(), p.g(), p.b()].map(|v| v as f32 / 255. * w.col[3]) } else { [w.col[0] * k, w.col[1] * k, w.col[2] * k] };
                        c.over(y as usize * c.w + x as usize, src, k);
                    }
                }
            }
        }
    }
}

// (two pictures' average difference, out of 255, over their colours — every `step` bytes a pixel)
fn diff(a: &[u8], b: &[u8], step: usize) -> f32 {
    let n = a.len().min(b.len()) / step;
    let sum: u64 = (0..n).map(|i| (0..3).map(|j| a[i * step + j].abs_diff(b[i * step + j]) as u64).sum::<u64>()).sum();
    sum as f32 / (n.max(1) * 3) as f32
}

// (a song's cover: a file's from its tags, a saved song's kept one, a found song's from the internet at 1000 — none
// for a pretend one)
fn cover(t: &Track) -> Option<image::RgbaImage> {
    let bytes = if !t.src.is_empty() {
        crate::tags::read(std::path::Path::new(&t.src)).cover?
    } else if let Some(b) = crate::saved::kept_cover(&t.id) {
        b // (a saved song's own, on this device)
    } else if !t.art.is_empty() && net::on() {
        net::bytes(&crate::search::art_url(&t.art, 1000)).ok()?
    } else {
        return None;
    };
    Some(image::load_from_memory(&bytes).ok()?.to_rgba8())
}

/// One font as the page's canvas has it: a face, the mono's weight, a size and a letter spacing in pixels.
#[derive(Clone, Copy)]
struct Font {
    fam: Fam,
    wght: f32,
    px: f32,
    ls: f32,
}

fn serif(px: f32) -> Font {
    Font { fam: Fam::SerifI, wght: 400., px, ls: 0. }
}
fn mono(wght: f32, px: f32, ls: f32) -> Font {
    Font { fam: Fam::Mono, wght, px, ls }
}

/// Words laid out by the screen's text engine, measured and placed in the canvas's pixels.
struct Pen {
    p: egui::Painter,
    ppp: f32,
}

impl Pen {
    fn galley(&self, s: &str, f: Font) -> Arc<egui::Galley> {
        txt(s, f.px / self.ppp, f.fam, Color32::WHITE).ls(f.ls / f.px).w(f.wght).galley(&self.p)
    }
    fn width(&self, s: &str, f: Font) -> f32 {
        self.galley(s, f).size().x * self.ppp
    }
    // (a text's width at 100 px: the canvas's at any size, the same shapes scaled)
    fn w100(&self, fam: Fam) -> impl Fn(&str) -> f32 + '_ {
        move |s: &str| self.width(s, Font { fam, wght: 400., px: 100., ls: 0. })
    }
    // (words with their baseline at x, y: its start, its middle or its end there — k 0, ½, 1)
    #[allow(clippy::too_many_arguments)]
    fn put(&self, out: &mut Vec<Word>, s: &str, f: Font, x: f32, y: f32, col: [f32; 4], k: f32) {
        if s.trim().is_empty() {
            return;
        }
        let g = self.galley(s, f);
        let x = x - g.size().x * self.ppp * k;
        out.push(Word { g, at: [x, y], col });
    }
}


/// Where the song's sound is read from: a file (the song's own, or saved), the app's own door to the stream playing,
/// or its stream to be found as playing it would — or nowhere yet, and why.
enum Src {
    At(String), // (a file's path, or the address of the app's own door)
    Find(Track, Vec<crate::search::Yt>, u16),
    Not(&'static str),
}

/// A picture or a video being made, on a thread of its own: for these options, from this story's data.
struct Job {
    id: u64,
    now: Arc<AtomicU64>,
    tx: std::sync::mpsc::Sender<crate::Msg>,
    ctx: egui::Context,
    opts: Opts,
    data: Arc<Data>,
}

// (a video's drawers and encoder: a step below the app's other threads, so the screen's own work goes first — on a
// machine otherwise idle, just as fast)
const BEHIND: i32 = -1;

// (this thread's priority set to `to`, if given; what it was, given back)
fn place(to: Option<i32>) -> i32 {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY};
        let was = GetThreadPriority(GetCurrentThread());
        if let Some(p) = to.filter(|p| *p != was) {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY(p));
        }
        was
    }
    #[cfg(not(windows))]
    to.unwrap_or(0)
}

impl Job {
    fn live(&self) -> bool {
        self.now.load(Relaxed) == self.id
    }
    fn send(&self, m: Msg) {
        let _ = self.tx.send(crate::Msg::Story(m));
        self.ctx.request_repaint();
    }

    // The picture for its options, at full size, and as the dialog shows it (`px`).
    fn picture(self, px: [usize; 2]) {
        let (o, d) = (&self.opts, &self.data);
        let (w, h) = draw::size(o.get("Format"));
        let Some(prep) = draw::Prep::new(o, d, &self.ctx, w, h, &|| self.live()) else { return };
        // (its moment: the first line that starts in the clip, as it's sung — else the clip's start)
        let at = d.ls.iter().map(|l| l.t - d.shift - o.from).find(|x| *x >= 0.).filter(|x| d.timed && *x < o.to - o.from).map_or(0., |x| x + 0.05);
        // (your moving picture or video: its first frame, as the video starts)
        let bg = prep.scene_at(if matches!(prep.bg, draw::Bg::Moving(..)) { 0. } else { at });
        if !self.live() {
            return;
        }
        let f = prep.draw(at, true, bg, &draw::rest(40));
        let full = egui::ColorImage::from_rgba_unmultiplied([w, h], &f.px);
        let small = shown_at(&full, px);
        let say = |i: usize| crate::roman::shown(&d.ls[i].text).into_owned();
        let line = d.at.map_or("-".to_string(), |i| format!("{:?}", say(i)));
        let inside = if o.on("Lyrics") { in_clip(&d.ls, d.at, d.timed, o.from, o.to, d.shift).len() } else { 0 };
        let about = format!(
            "{} | lyrics {} {} | line {line} | clip from {:.1} s to {:.1} s | lines in it {inside} | {} | picture {w}x{h} | back note {}",
            draw::back_of(o, d.app_bg).0,
            d.ls.len(),
            if d.timed { "timed" } else { "plain" },
            o.from,
            o.to,
            o.about(),
            prep.note
        );
        if self.live() {
            self.send(Msg::Picture(self.id, Ok(Pic { full, small, opts: self.opts.clone(), about, back: prep.note.clone() })));
        }
    }

    // The video, with its options: the song's sound for the clip, each frame drawn — a scene background afresh — and
    // encoded (never recorded as it plays: as fast as the computer goes). Stopped, or failed: its file thrown away.
    fn video(self, file: PathBuf, test: bool) {
        // (one of its drawers falling over — a phone's graphics gone meanwhile — is its end, not a wait without one)
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.make(&file, test))).unwrap_or_else(|_| Err("its drawing stopped".into()));
        if !self.live() || r.is_err() {
            let _ = std::fs::remove_file(&file);
        }
        if self.live() {
            self.send(Msg::Video(self.id, r.map(|c| (file, c))));
        }
    }

    fn make(&self, file: &std::path::Path, test: bool) -> Result<String, String> {
        let _mf = media::On::start()?;
        let (o, d) = (&self.opts, &self.data);
        let url = match &d.src {
            Src::At(f) => f.clone(),
            Src::Not(why) => return Err(why.to_string()),
            Src::Find(t, known, door) => {
                if !net::on() {
                    return Err("it didn't download".into());
                }
                self.send(Msg::Note(self.id, "Adding the song… 0%".into()));
                match crate::uploads::resolve(t, known, "best", &crate::can_play(), *door, &|| true) {
                    Ok(r) => r.url,
                    Err(e) if e.starts_with("not found") => return Err("it isn't on YouTube".into()),
                    _ => return Err("it didn't download".into()),
                }
            }
        };
        // (a stream: how much is in, as the page says while it downloads)
        let far = std::sync::atomic::AtomicU32::new(0);
        let said = |f: f32| {
            let pc = (f * 100.).round() as u32;
            if url.starts_with("http") && far.swap(pc, Relaxed) != pc {
                self.send(Msg::Note(self.id, format!("Adding the song… {pc}%")));
            }
        };
        let secs = o.to - o.from;
        let began = std::time::Instant::now();
        let (rate, pcm) = media::sound(&url, o.from, secs, &said, &|| !self.live())?;
        let (rate, pcm) = at_48k(rate, pcm);
        let heard = began.elapsed().as_secs_f64();
        let (mut waited, mut sending) = (0., 0.);
        let (vw, vh) = draw::video_size(o.get("Format"), o.get("Video") == "1080p");
        let fps: f64 = o.get("Frames").parse().unwrap_or(30.);
        let n = (secs * fps).round() as usize;
        let levels = if o.on("Beat bars") { draw::bands(&pcm, rate, fps, n, 40) } else { Vec::new() };
        // (its bits a second: 5 Mbit/s at 720p and 30 a second — the page's 3.5 left its moving scenes' detail soft — as
        // many more as its pixels and frames ask)
        let bits = (5e6 * (vw * vh) as f64 / (720. * 1280.) * (fps / 30.).powf(0.75)) as u32;
        let (mut first, mut said) = (Vec::new(), u32::MAX);
        // (made at once on threads of their own, never on the wall clock: `k` drawers, each with its own copy of
        // everything that stays the same and of a scene background's program, drawer j drawing frames j, j + k… on the
        // story's own clock; here they're taken in order and handed on; and the encoder encodes them as they come. Your
        // picture or video moves through its frames in order: one drawer)
        let k = if ["video", "picture", "pictures"].contains(&draw::back_of(o, d.app_bg).0) { 1 } else { std::thread::available_parallelism().map_or(4, |c| c.get() / 2).max(2) };
        let levels = &levels;
        std::thread::scope(|sc| -> Result<(), String> {
            let drawers: Vec<_> = (0..k)
                .map(|j| {
                    let (tx, rx) = std::sync::mpsc::sync_channel::<Option<Vec<u8>>>(2);
                    sc.spawn(move || {
                        place(Some(BEHIND));
                        let _mf = media::On::start(); // (your video read here: Windows' readers on this thread too)
                        let Some(prep) = draw::Prep::new(o, d, &self.ctx, vw, vh, &|| self.live()) else { return drop(tx.send(None)) };
                        let mut ahead = prep.scenes(fps, n, k).and_then(|v| v.into_iter().nth(j));
                        for i in (j..n).step_by(k) {
                            let t = i as f64 / fps;
                            let bg = match ahead.as_mut() {
                                Some(it) => it.next().flatten(),
                                None => prep.scene_at(t),
                            };
                            let px = prep.draw(t, false, bg, levels.get(i).map_or(&[][..], |v| v)).bgra();
                            if !self.live() || tx.send(Some(px)).is_err() {
                                return;
                            }
                        }
                    });
                    rx
                })
                .collect();
            let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(4);
            let pcm = &pcm;
            let enc = sc.spawn(move || -> Result<(), String> {
                place(Some(BEHIND));
                let _mf = media::On::start()?;
                media::encode(file, vw as u32, vh as u32, fps as u32, bits, n, &mut |_| rx.recv().ok(), rate, pcm)
            });
            for i in 0..n {
                let w0 = std::time::Instant::now();
                let Some(px) = drawers[i % k].recv().ok().flatten().filter(|_| self.live()) else { break };
                waited += w0.elapsed().as_secs_f64();
                let pc = (i * 100 / n.max(1)) as u32;
                if pc != said {
                    said = pc;
                    self.send(Msg::Note(self.id, format!("Making the video… {pc}%")));
                }
                if i == 0 {
                    first = px.clone();
                }
                let s0 = std::time::Instant::now();
                if tx.send(px).is_err() {
                    break;
                }
                sending += s0.elapsed().as_secs_f64();
            }
            drop((tx, drawers));
            enc.join().unwrap_or_else(|_| Err("the encoder stopped".into()))
        })?;
        let took = format!("made in {:.1} s | sound {heard:.1} s | waiting on the drawers {waited:.1} s | on the encoder {sending:.1} s", began.elapsed().as_secs_f64());
        if !test {
            return Ok(String::new());
        }
        // (read back, in a test: its size, length and frames a second; its first picture against the one drawn; and
        // whether its background moves — the top corner, where nothing else is, late in it against its start)
        let (w, h, dur, fr, px) = media::frames(file, &[0., secs * 0.85])?;
        let row = w as usize * 4;
        let flip = |p: &[u8]| -> Vec<u8> { p.chunks_exact(row).rev().flatten().copied().collect() };
        let up = px.first().is_some_and(|p| p.len() == first.len() && diff(&flip(p), &first, 4) < diff(p, &first, 4));
        let px: Vec<Vec<u8>> = px.iter().map(|p| if up { flip(p) } else { p.clone() }).collect();
        let off = if px[0].len() == first.len() { diff(&px[0], &first, 4) } else { 255. };
        // (the corner as 16 px blocks' means: the codec's own speckle evens out, a moving scene doesn't)
        let corner = |p: &[u8]| -> Vec<u8> {
            let (bw, bh) = (w as usize / 4 / 16, h as usize / 10 / 16);
            let mut out = Vec::with_capacity(bw * bh * 4);
            for (by, bx) in (0..bh).flat_map(|by| (0..bw).map(move |bx| (by, bx))) {
                let mut sum = [0u32; 4];
                for (y, x) in (0..16).flat_map(|y| (0..16).map(move |x| (y, x))) {
                    let i = (by * 16 + y) * row + (bx * 16 + x) * 4;
                    (0..4).for_each(|c| sum[c] += p[i + c] as u32);
                }
                out.extend(sum.map(|v| (v / 256) as u8));
            }
            out
        };
        let moves = px.get(1).map_or(0., |late| diff(&corner(late), &corner(&px[0]), 4));
        Ok(format!("video {w}x{h} | {dur:.2} s | {fr:.0} fps | first frame off by {off:.1} | background moves by {moves:.1} | {took} | {}", o.about()))
    }
}

#[cfg(windows)]
use mf as media;
#[cfg(target_os = "android")]
#[path = "story/droid.rs"]
mod media;
#[cfg(not(any(windows, target_os = "android")))]
mod media {
    // ponytail: the video is Windows' and Android's encoders' — a Linux build makes the picture alone, until its own are wired in
    pub struct On;
    impl On {
        pub fn start() -> Result<On, String> {
            Err("not built yet".into())
        }
    }
    pub fn sound(_: &str, _: f64, _: f64, _: &dyn Fn(f32), _: &dyn Fn() -> bool) -> Result<(u32, Vec<[f32; 2]>), String> {
        Err("not built yet".into())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn encode(_: &std::path::Path, _: u32, _: u32, _: u32, _: u32, _: usize, _: &mut dyn FnMut(usize) -> Option<Vec<u8>>, _: u32, _: &[[f32; 2]]) -> Result<(), String> {
        Err("not built yet".into())
    }
    #[allow(clippy::type_complexity)]
    pub fn frames(_: &std::path::Path, _: &[f64]) -> Result<(u32, u32, f64, f64, Vec<Vec<u8>>), String> {
        Err("not built yet".into())
    }
}

impl App {
    /// The song's options: Make a story, last (every song).
    pub fn story_menu(&self, t: &Track, items: &mut Vec<(&'static icons::Icon, String, String, crate::Act)>) {
        if crate::phone::tv() {
            return; // (a picture to share: from a phone)
        }
        items.push((&STORY, "Make a story".into(), String::new(), crate::Act::Story(Act::Make(t.clone()))));
    }

    pub fn story_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Make(t) => self.story_make(ctx, t),
            Act::Close => self.story_end(),
            Act::Copy | Act::Picture if self.story.open.as_ref().is_some_and(|s| s.pic.as_ref().is_some_and(|p| p.0.opts != s.opts)) => {
                // (the picture for the options as they are is still being made: done once it's here)
                self.story.open.iter_mut().for_each(|s| s.later.push(a.clone()));
            }
            Act::Copy => {
                let Some((pic, _)) = self.story.open.as_ref().and_then(|s| s.pic.as_ref()) else { return };
                if self.o.offscreen {
                    self.note("story copy: a test run, the clipboard left alone".into());
                } else {
                    ctx.copy_image(pic.full.clone());
                }
                self.say("Copied: paste it anywhere");
            }
            Act::Picture => self.story_save(None),
            Act::Video => self.story_video(),
            Act::Set(k, v) => self.story_set(&k, &v),
            Act::Clip(from, to) => {
                let Some(s) = self.story.open.as_mut() else { return };
                let len = s.data.as_ref().map_or(240., |d| d.len);
                let mut o = s.opts.clone();
                (o.from, o.to) = clip_set((o.from, o.to), from, to, len);
                self.story_opts(o);
            }
            Act::File(p) => self.story_keep(Some(PathBuf::from(p))),
            Act::PickFile => {
                if self.o.offscreen {
                    return self.say("Choose a picture or video: Windows' file box isn't opened in a test");
                }
                self.story_keep(None);
            }
            Act::Scroll(y) => self.story.open.iter_mut().for_each(|s| s.scroll = y),
            Act::PickColour => {
                let now = self.story.open.as_ref().and_then(|s| crate::moods::hex_of(s.opts.get("Colour"))).unwrap_or(0x7c5cff);
                self.pick_colour("Story colour", now, |x| crate::Msg::Story(Msg::Colour(x)));
            }
        }
    }

    // (an option given a value — one it can't have left as it was)
    fn story_set(&mut self, k: &str, v: &str) {
        let Some(s) = self.story.open.as_ref() else { return };
        let mut o = s.opts.clone();
        if o.set(k, v) {
            self.story_opts(o);
        } else {
            self.note(format!("story: no {k} {v:?}"));
        }
    }

    // The options changed: kept, the picture made again in a moment, and a video being made with others stopped.
    fn story_opts(&mut self, o: Opts) {
        let t = self.t;
        let Some(s) = self.story.open.as_mut() else { return };
        if s.opts == o {
            return;
        }
        (s.opts, s.changed) = (o, t);
        if s.video.as_ref().is_some_and(|v| v.0 != s.opts) {
            self.story.vid += 1;
            self.story.vid_now.store(self.story.vid, Relaxed);
            (s.video, s.note) = (None, "Stopped: an option changed. Save video makes it again.".into());
        }
        let json = s.opts.json();
        self.store.set("netherflow.storyopts", json);
        self.ctx.request_repaint_after(std::time::Duration::from_millis(130));
    }

    // Your picture or video: chosen in Windows' box (none given), or a file of the tests', copied into the profile's folder
    // on a thread of its own, so it's there later whatever becomes of the file — a still picture as a picture is kept
    // (folderpics.rs), one that moves and a video as they are (a video over 300 MB used where it is, as the island's)
    fn story_keep(&mut self, f: Option<PathBuf>) {
        let (dir, tx, ctx) = (self.store.dir().map(|d| d.join("story")), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let Some(f) = f.or_else(|| crate::edges::file_box("Pictures and videos", &format!("{};{}", crate::edges::PICTURES, crate::edges::VIDEOS)).into_iter().next()) else { return };
            let ext = f.extension().map_or(String::new(), |x| x.to_string_lossy().to_lowercase());
            let video = moving::is_video(&f.to_string_lossy());
            let moves = video || std::fs::read(&f).is_ok_and(|b| crate::edges::moving_frames(&b.into()).is_some());
            let kept = match &dir {
                Some(d) if moves && !(video && std::fs::metadata(&f).is_ok_and(|m| m.len() > 300 << 20)) => {
                    let to = d.join(format!("{}.{ext}", crate::epoch_ms()));
                    let copied = std::fs::create_dir_all(d).and_then(|_| std::fs::copy(&f, &to));
                    if copied.is_err() {
                        let _ = std::fs::remove_file(&to); // (a part copied: the disk full)
                    }
                    copied.ok().map(|_| to.to_string_lossy().into_owned())
                }
                _ if moves => Some(f.to_string_lossy().into_owned()),
                _ => crate::folderpics::keep(&f, dir.as_deref(), 2160).map(|n| dir.as_ref().map_or(n.clone(), |d| d.join(&n).to_string_lossy().into_owned())),
            };
            let _ = tx.send(crate::Msg::Story(Msg::Kept(kept)));
            ctx.request_repaint();
        });
    }

    // (the story going stopped — its picture and video too — the dialog closed)
    fn story_end(&mut self) {
        let st = &mut self.story;
        (st.job, st.pic, st.vid) = (st.job + 1, st.pic + 1, st.vid + 1);
        st.now.store(st.job, Relaxed);
        st.pic_now.store(st.pic, Relaxed);
        st.vid_now.store(st.vid, Relaxed);
        st.open = None;
        st.making.retain(|m| !m.is_finished());
    }

    /// As the app quits (main.rs): the story stopped, and a video still being made given a moment to stop and throw its
    /// file away — it does at its next picture (2 s at most: the quit isn't held up for long).
    pub fn story_quit(&mut self) {
        self.story_end();
        let since = std::time::Instant::now();
        while self.story.making.iter().any(|m| !m.is_finished()) && since.elapsed().as_secs_f32() < 2. {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    // Make a story: the one before stopped; the dialog open, the options last used; the cover and the lyrics fetched on
    // a thread of their own
    fn story_make(&mut self, ctx: &egui::Context, t: Track) {
        self.menu = None;
        self.story_end();
        crate::phone::story_pic(None); // (a phone's screens: not the last one's picture till its own is made)
        let (id, now) = (self.story.job, self.story.now.clone());
        let cur = self.pl.current.as_ref().is_some_and(|c| c.id == t.id);
        let lyr = self.lyrics_story(&t);
        let upload = self.uploads.get(&t.id).and_then(|u| u.first()).map_or(String::new(), |y| y.title.clone());
        let opts = Opts::kept(self.store.json("netherflow.storyopts"));
        self.story.open = Some(Story { name: file_name(&t.title), t: t.clone(), cur, data: None, opts, asked: None, changed: 0., pic: None, px: [1, 1], note: String::new(), video: None, saved: Vec::new(), about: String::new(), checks: String::new(), scroll: 0., lines_scroll: f32::NAN, drag: None, later: Vec::new(), at: [0.; 4] });
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let art = cover(&t);
            let (found, at) = lyr.unwrap_or_else(|| (crate::lyrics::lines_now(&t, &upload).into_iter().map(|(t, s)| (t, s, Vec::new())).collect(), None));
            if now.load(Relaxed) == id {
                let _ = tx.send(crate::Msg::Story(Msg::Got(id, art, found, at)));
                ctx.request_repaint();
            }
        });
    }

    pub fn story_msg(&mut self, m: Msg) {
        let job = self.story.job;
        match m {
            Msg::Got(id, art, found, now) if id == job => self.story_lay(art, found, now),
            Msg::Picture(id, r) if id == self.story.pic => match r {
                Ok(pic) => {
                    let tex = self.ctx.load_texture("story", pic.small.clone(), egui::TextureOptions::LINEAR);
                    let Some(s) = self.story.open.as_mut() else { return };
                    s.about = pic.about.clone();
                    if crate::phone::on() {
                        crate::phone::story_pic(Some(&pic.small));
                    }
                    s.pic = Some((pic, tex));
                    if s.pic.as_ref().is_some_and(|p| p.0.opts == s.opts) {
                        for a in std::mem::take(&mut s.later) {
                            self.story_act(&self.ctx.clone(), a);
                        }
                    }
                }
                Err(e) => {
                    self.story.open = None;
                    self.note(format!("story: {e}"));
                    self.say("Couldn't make the story");
                }
            },
            Msg::Note(id, words) if id == self.story.vid => {
                if let Some(s) = self.story.open.as_mut() {
                    if let Some(v) = s.video.as_mut() {
                        v.1 = words.rsplit(' ').next().and_then(|p| p.trim_end_matches('%').parse().ok()).unwrap_or(0);
                    }
                    s.note = words;
                }
            }
            Msg::Video(id, r) if id == self.story.vid => {
                let Some(s) = self.story.open.as_mut() else { return };
                s.video = None;
                match r {
                    Ok((file, check)) => {
                        s.checks = format!("{} | {check}", s.checks);
                        s.note = String::new();
                        self.story_save(Some(file));
                    }
                    Err(e) if e == "cancelled" => {}
                    Err(e) => s.note = format!("Couldn't make the video: {}. The picture still works.", e.trim_end_matches('.')),
                }
            }
            // (one finished just as its story was closed, or its options changed: thrown away)
            Msg::Video(_, Ok((file, _))) => {
                let _ = std::fs::remove_file(file);
            }
            Msg::Colour(x) => {
                self.story_set("Colour", &format!("#{x:06X}"));
                self.story_set("Background", "Colour");
            }
            Msg::Kept(Some(p)) => {
                self.story_set("Picture", &p);
                self.story_set("Background", OWN);
                // (the copies of pictures picked before, or of this one if the story's closed: only the one in use kept)
                let keep = Opts::kept(self.store.json("netherflow.storyopts")).get("Picture").to_string();
                for e in self.store.dir().map(|d| d.join("story")).and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
                    if e.path().to_string_lossy() != keep {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            Msg::Saved(r) => self.story_saved(r),
            Msg::Kept(None) => self.say("That file couldn't be opened"),
            _ => {}
        }
    }

    // The cover and the lyrics are in: what every picture of it is drawn from, and where its clip starts — a moment
    // before the line being sung (else where the song is, else 30 % in), as long as the last one made
    fn story_lay(&mut self, art: Option<image::RgbaImage>, found: Vec<(f64, String, Vec<(f64, f64)>)>, now: Option<usize>) {
        let Some(s) = self.story.open.as_ref() else { return };
        let (t, cur) = (s.t.clone(), s.cur);
        let found: Vec<L> = found.into_iter().map(|(t, text, words)| L { t, text, words }).collect();
        let (ls, at, timed) = lines(&found, now);
        let (playing, dur) = self.clock();
        let shift = if cur { self.sync as f64 } else { 0. };
        let len = [t.dur, if cur { dur } else { 0. }, 240.].into_iter().find(|d| *d > 0.).unwrap_or(240.);
        let secs = (s.opts.to - s.opts.from).clamp(SHORTEST, LONGEST).min(len);
        let from = clip_from(at.filter(|_| timed).map(|i| ls[i].t), shift, cur.then_some(playing), len, secs);
        // the song's sound: its file, the one saved, the stream playing it (the app's own door), or its stream found
        let src = match self.saved_file(&t) {
            Some(f) => Src::At(f),
            None if !t.src.is_empty() => Src::At(t.src.clone()),
            None => match self.fs.as_ref().filter(|_| cur) {
                Some(f) => Src::At(f.url.clone()),
                // (nothing streams before "Before you press play" is agreed to: about.rs)
                None if !self.about_agreed() => Src::Not("it didn't download"),
                None => Src::Find(t.clone(), self.uploads.get(&t.id).cloned().unwrap_or_default(), self.door),
            },
        };
        let mine = [self.picture_now().unwrap_or_default(), [crate::extreme::mv::VLINK, crate::extreme::mv::OWN_KEY].map(|k| self.store.get(k)).into_iter().find(|v| !v.is_empty()).unwrap_or_default().to_string()]; // (the link given, else the Gallery's video)
        let data = Data { t, cur, art, ls, at, timed, len, shift, pal: self.pal, fx: self.fx, fx_t: self.fx_t, app_bg: self.background(), mine, door: self.door, src };
        let Some(s) = self.story.open.as_mut() else { return };
        (s.opts.from, s.opts.to) = clip_fit(from, from + secs, len, Drag::Move(0.));
        s.data = Some(Arc::new(data));
        s.changed = -1.;
    }

    // The picture made again for the options as they are now (the one before stopped), on a thread of its own.
    /// What the phone's sheet shows: no frame draws the dialog there, so the picture is asked for as the options settle,
    /// at a size of its own (Save picture and Save video take the full one).
    pub(crate) fn story_tick(&mut self) {
        let t = self.t;
        let Some(s) = self.story.open.as_mut().filter(|s| s.data.is_some()) else { return };
        s.px = pic_px(s.opts.get("Format"), 450., 800., 1.);
        if s.asked.as_ref() != Some(&s.opts) && t - s.changed >= 0.12 {
            self.story_ask();
        }
    }

    /// The options as the phone's sheet lists them (the dialog's own order and words): (section, label, name, choices,
    /// the one in force, whether it can be changed now); then the two sliders; the clip.
    pub(crate) fn story_shown(&self) -> Option<Shown> {
        let s = self.story.open.as_ref()?;
        let o = &s.opts;
        let (len, mine) = s.data.as_ref().map_or((240., [String::new(), String::new()]), |d| (d.len, d.mine.clone()));
        let own = |n: &str| OPTS.iter().find(|x| x.0 == n).map_or(Vec::new(), |x| x.1.iter().map(|c| c.to_string()).collect());
        let (lyr, bg) = (o.on("Lyrics"), o.get("Background"));
        let mut rows: Vec<ShownRow> = Vec::new();
        let mut add = |section: &'static str, label: &'static str, name: &'static str, choices: Vec<String>, on: bool| rows.push(ShownRow { section, label, name, choices, cur: o.get(name).to_string(), on });
        add("Lyrics", "Lyrics", "Lyrics", own("Lyrics"), true);
        for (l, n) in [("Lines at once", "Lines"), ("Style", "Style"), ("Size", "Size"), ("Place", "Place"), ("Alignment", "Alignment")] {
            add("Lyrics", l, n, own(n), lyr);
        }
        add("Lyrics", "Font", "Font", fonts().into_iter().map(String::from).collect(), lyr);
        for n in ["Cover", "Title and artist", "Timeline", "Beat bars"] {
            add("What's shown", n, n, own(n), true);
        }
        add("Background", "Background", "Background", backs(&mine).into_iter().map(String::from).collect(), true);
        if matches!(bg, OWN | "Pictures") || bg == crate::extreme::mv::OWN {
            add("Background", "Fit", "Fit", own("Fit"), true);
            add("Background", "Where it sits", "Position", own("Position"), true);
        }
        add("Format", "Shape", "Format", own("Format"), true);
        add("Format", "Video", "Video", own("Video"), true);
        add("Format", "Frames a second", "Frames", own("Frames"), true);
        Some(Shown {
            song: s.t.title.clone(),
            from: o.from,
            to: o.to,
            len,
            loaded: s.data.is_some(),
            made: s.pic.as_ref().is_some_and(|p| p.0.opts == s.opts),
            note: s.note.clone(),
            video: s.video.as_ref().map(|v| v.1),
            colour: (bg == "Colour").then(|| o.get("Colour").to_string()),
            dim: o.num("Dim"),
            blur: o.num("Blur"),
            rows,
        })
    }

    fn story_ask(&mut self) {
        let st = &mut self.story;
        let Some(s) = st.open.as_mut() else { return };
        let Some(data) = s.data.clone() else { return };
        st.pic += 1;
        st.pic_now.store(st.pic, Relaxed);
        s.asked = Some(s.opts.clone());
        let job = Job { id: st.pic, now: st.pic_now.clone(), tx: self.tx.clone(), ctx: self.ctx.clone(), opts: s.opts.clone(), data };
        let px = s.px;
        st.making.retain(|m| !m.is_finished());
        st.making.push(std::thread::spawn(move || job.picture(px)));
    }

    // Save video: made with the options in force (one already being made with them goes on), saved when it's ready.
    fn story_video(&mut self) {
        let st = &mut self.story;
        let Some(s) = st.open.as_mut() else { return };
        let Some(data) = s.data.clone() else { return };
        if s.video.is_some() {
            return;
        }
        st.vid += 1;
        st.vid_now.store(st.vid, Relaxed);
        (s.video, s.note) = (Some((s.opts.clone(), 0)), "Making the video… 0%".into());
        // (made in a folder of the app's till it's saved — a test's own, or the system's temporary one)
        // ponytail: one left by an app killed while making it stays there; swept at the start if one's ever seen
        let dir = if self.o.offscreen || self.o.demo { self.o.profile.clone() } else { None }.unwrap_or_else(std::env::temp_dir);
        let file = dir.join(format!("netherflow-story-{}-{}.mp4", std::process::id(), st.vid));
        let job = Job { id: st.vid, now: st.vid_now.clone(), tx: self.tx.clone(), ctx: self.ctx.clone(), opts: s.opts.clone(), data };
        let test = self.o.offscreen;
        st.making.retain(|m| !m.is_finished());
        st.making.push(std::thread::spawn(move || job.video(file, test)));
    }

    // Save picture (None), or the video made (its file): into Pictures (a test's own folder in a test), named as the
    // page names them — one already there kept, the new one beside it numbered as a browser numbers a download. The
    // video (up to 140 MB) moved or copied on a thread of its own, its made file gone after
    fn story_save(&mut self, video: Option<PathBuf>) {
        let dir = if self.o.offscreen || self.o.demo { Some(self.o.profile.clone().unwrap_or_else(std::env::temp_dir)) } else { crate::stats::pictures() };
        let Some(s) = self.story.open.as_mut() else {
            return drop(video.map(std::fs::remove_file));
        };
        let ext = if video.is_some() { "mp4" } else { "jpg" };
        let r = (|| -> Result<PathBuf, String> {
            let dir = dir.ok_or("there's no Pictures folder")?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let path = (0..).map(|n| dir.join(if n == 0 { format!("{}.{ext}", s.name) } else { format!("{} ({n}).{ext}", s.name) })).find(|p| !p.exists()).unwrap_or_default();
            match (&video, &s.pic) {
                (Some(_), _) => drop(std::fs::File::create(&path).map_err(|e| e.to_string())?), // (its name held meanwhile)
                (None, Some((p, _))) => {
                    let [w, h] = p.full.size;
                    let rgb: Vec<u8> = p.full.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
                    let mut jpeg = Vec::new();
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 93).encode(&rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
                    // (the JPEG read back: how far it is from what was drawn, out of 255 — the tests' check)
                    let off = image::load_from_memory(&jpeg).map_or(255., |d| diff(&d.to_rgb8().into_raw(), &rgb, 3));
                    s.checks = format!("{} | jpeg {w}x{h} off by {off:.1}", s.checks);
                    std::fs::write(&path, &jpeg).map_err(|e| e.to_string())?
                }
                _ => return Err("it isn't made yet".into()),
            }
            Ok(path)
        })();
        match (r, video) {
            (Ok(p), Some(v)) => {
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                self.story.making.retain(|m| !m.is_finished());
                self.story.making.push(std::thread::spawn(move || {
                    let r = std::fs::rename(&v, &p).or_else(|_| std::fs::copy(&v, &p).map(drop)).map(|_| p.clone()).map_err(|e| e.to_string());
                    if r.is_err() {
                        let _ = std::fs::remove_file(&p);
                    }
                    let _ = std::fs::remove_file(&v);
                    let _ = tx.send(crate::Msg::Story(Msg::Saved(r)));
                    ctx.request_repaint();
                }));
            }
            (r, v) => {
                if let Some(v) = v {
                    let _ = std::fs::remove_file(v);
                }
                self.story_saved(r)
            }
        }
    }

    // (saved — the name in the story's list — or why not)
    fn story_saved(&mut self, r: Result<PathBuf, String>) {
        match r {
            Ok(p) => {
                if let Some(s) = self.story.open.as_mut() {
                    s.saved.push(p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()));
                }
                self.say(crate::stats::saved_to(&p));
            }
            Err(e) => self.say(format!("Couldn't save it: {e}")),
        }
    }

    /// The tests' own presses: story (the song playing's; story:<n> the queue's nth), storypic, storyvid, storycopy,
    /// storyclose; storyset:<Option>=<Value>, storyfile:<a picture's or video's path> (without the file box),
    /// storyfrom:<s>, storyto:<s> or storyto:+<s> (the clip), storyscroll:<px> (the options' list).
    pub fn story_named(&self, name: &str, arg: &str) -> Option<Act> {
        Some(match name {
            "story" => Act::Make(match arg.parse::<usize>() {
                Ok(i) => self.pl.queue.get(i)?.clone(),
                Err(_) => self.pl.current.clone()?,
            }),
            "storypic" => Act::Picture,
            "storyvid" => Act::Video,
            "storycopy" => Act::Copy,
            "storyclose" => Act::Close,
            "storyset" => {
                let (k, v) = arg.split_once('=')?;
                Act::Set(k.into(), v.into())
            }
            "storyfile" => Act::File(arg.into()),
            "storyfrom" => Act::Clip(Some(arg.parse().ok()?), None),
            "storyto" => Act::Clip(None, Some(match arg.strip_prefix('+') {
                Some(len) => self.story.open.as_ref()?.opts.from + len.parse::<f64>().ok()?, // (+<s>: that long from its start)
                None => arg.parse().ok()?,
            })),
            "storyscroll" => Act::Scroll(arg.parse().ok()?),
            _ => return None,
        })
    }

    /// Its line in the tests' log: the story being made, or shown — its background, its lyrics, its clip, its options,
    /// the picture's size, the checks of what's been saved and made, the line under it, its button, what's been saved,
    /// and where its picture is on the screen.
    pub fn story_log(&self) -> Vec<String> {
        let Some(s) = &self.story.open else { return Vec::new() };
        if s.pic.is_none() {
            return vec![format!("   story making {:?}", s.t.title)];
        }
        let button = if s.video.is_some() { "Making…" } else { "Save video" };
        let fresh = s.pic.as_ref().is_some_and(|p| p.0.opts == s.opts);
        vec![format!("   story {:?} | {}{} | note {} | button {button} | saved {:?} | preview {:.0} {:.0} {:.0} {:.0} | fresh {fresh}", s.t.title, s.about, s.checks, s.note, s.saved, s.at[0], s.at[1], s.at[2], s.at[3])]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // (a pretend face: every letter 50 px wide at 100 px, a space 25)
    fn w100(s: &str) -> f32 {
        s.chars().map(|c| if c == ' ' { 25. } else { 50. }).sum()
    }
    fn ls(v: &[(f64, &str)]) -> Vec<L> {
        v.iter().map(|(t, s)| L { t: *t, text: s.to_string(), words: Vec::new() }).collect()
    }

    // the dialog's picture: the format's shape as big as fits its box, made at its pixels from the full one
    #[test]
    fn the_dialogs_picture_is_made_at_its_pixels() {
        assert_eq!(pic_px("Story", 326., 600., 1.), [326, 580]);
        assert_eq!(pic_px("Wide", 400., 600., 1.25), [500, 281]);
        assert_eq!(pic_px("Square", 300., 200., 1.), [200, 200]);
        let (w, h) = (1080, 1920);
        let full = egui::ColorImage::new([w, h], (0..w * h).map(|i| if (i % w + i / w) % 2 == 0 { Color32::WHITE } else { Color32::BLACK }).collect());
        let s = shown_at(&full, [326, 580]);
        assert_eq!(s.size, [326, 580]);
        assert!(s.pixels.iter().all(|p| (p.r() as i32 - 128).abs() < 24), "checks too fine to show: an even grey, no false pattern");
    }

    #[test]
    fn words_fit_as_the_page_fits_them() {
        // one row at the biggest size when it fits
        assert_eq!(fit("Crystal", 104., 56., 940., 2, &w100), (104., vec!["Crystal".to_string()]));
        // two rows when one won't do: 22 letters at 104 px is 1144 px
        let (size, r) = fit("Crystal clear crystals", 104., 56., 940., 2, &w100);
        assert_eq!((size, r.len()), (104., 2));
        // too long at the smallest: cut to its rows, the last ending in …
        let (size, r) = fit(&"word ".repeat(80), 104., 56., 940., 2, &w100);
        assert_eq!((size, r.len()), (56., 2));
        assert!(r[1].ends_with('…'));
        // a row that's too wide: cut short with …
        let w = |s: &str| w100(s) * 0.36;
        assert_eq!(one("Short", 940., &w), "Short");
        let cut = one(&"x".repeat(100), 940., &w);
        assert!(cut.ends_with('…') && w(&cut) <= 940.);
    }

    #[test]
    fn the_hook_and_the_line_sung() {
        let all = ls(&[(1., "One"), (2., "♪"), (3., "Hook"), (4., "Two"), (5., "hook "), (6., "Three")]);
        // nothing sung yet: the hook — the line sung most often, the first of them; the "♪" left out
        let (kept, at, timed) = lines(&all, None);
        assert_eq!((kept.len(), at, timed), (5, Some(1), true));
        // the line being sung, where it is among those kept; one left out: the last before it
        assert_eq!(lines(&all, Some(3)).1, Some(2));
        assert_eq!(lines(&all, Some(1)).1, Some(0));
        // the line shown as the clip goes on: the one sung by then, either way
        assert_eq!(line_at(&kept, Some(1), true, 4.5), Some(2));
        assert_eq!(line_at(&kept, Some(1), true, 0.5), Some(0));
        assert_eq!(line_at(&kept, Some(1), false, 9.), Some(1));
        assert_eq!(line_at(&kept, None, true, 9.), None);
    }

    #[test]
    fn where_the_clip_starts_and_its_name() {
        assert_eq!(clip_from(Some(21.), 0., Some(3.), 215., 15.), 20.6);
        assert_eq!(clip_from(None, 0., Some(3.), 215., 15.), 3.);
        assert_eq!(clip_from(None, 0., None, 100., 15.), 30.);
        assert_eq!(clip_from(None, 0., Some(20.), 24., 15.), 8.5); // (15 s must fit)
        assert_eq!(clip_from(None, 0., Some(200.), 215., 40.), 174.5); // (and a longer one)
        assert_eq!(clip_from(Some(0.2), 0., None, 24., 15.), 0.);
        assert_eq!(file_name("AC/DC: \"Live\"?"), "NetherFlow - ACDC Live story");
        assert_eq!(at_48k(24_000, vec![[0., 0.], [1., 1.]]).1.len(), 4);
    }

    // the clip's range: inside the song, 3 to 60 s, the end moved where it was put and the other giving way; its handles
    // dropped by a line's start; the lines it shows
    #[test]
    fn the_clips_range() {
        assert_eq!(clip_fit(10., 25., 200., Drag::From), (10., 25.));
        assert_eq!(clip_fit(24., 25., 200., Drag::From), (24., 27.)); // (3 s at least: the end gives way)
        assert_eq!(clip_fit(-5., 25., 200., Drag::From), (0., 25.));
        assert_eq!(clip_fit(10., 100., 200., Drag::From), (10., 70.)); // (60 s at most)
        assert_eq!(clip_fit(199., 200., 200., Drag::From), (197., 200.)); // (inside the song)
        assert_eq!(clip_fit(10., 11., 200., Drag::To), (8., 11.));
        assert_eq!(clip_fit(10., 1., 200., Drag::To), (0., 3.));
        assert_eq!(clip_fit(10., 300., 200., Drag::To), (140., 200.));
        assert_eq!(clip_fit(190., 205., 200., Drag::Move(0.)), (185., 200.)); // (moved: its length kept)
        assert_eq!(clip_fit(-4., 11., 200., Drag::Move(0.)), (0., 15.));
        assert_eq!(clip_fit(0., 15., 8., Drag::Move(0.)), (0., 8.)); // (a song shorter than the clip: all of it)
        // From pressed past its end, To before its start: the clip moved there, its 15 s kept; inside it: as fitted
        assert_eq!(clip_set((20., 35.), Some(100.), None, 200.), (100., 115.));
        assert_eq!(clip_set((20., 35.), None, Some(10.), 200.), (0., 10.));
        assert_eq!(clip_set((40., 55.), None, Some(30.), 200.), (15., 30.));
        assert_eq!(clip_set((20., 35.), Some(33.), None, 200.), (33., 36.));
        assert_eq!(clip_set((20., 35.), Some(195.), None, 200.), (195., 200.)); // (where it was pressed, as long as fits)
        let marks = [10., 14.6, 30.];
        assert_eq!(snap(14.1, &marks, 1.), 14.6);
        assert_eq!(snap(12., &marks, 1.), 12.);
        let l = ls(&[(1., "a"), (5., "b"), (9., "c"), (13., "d")]);
        assert_eq!(in_clip(&l, Some(0), true, 4.5, 9.5, 0.).into_iter().collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(in_clip(&l, Some(0), true, 5., 8.9, 0.).into_iter().collect::<Vec<_>>(), vec![1]);
        assert_eq!(in_clip(&l, Some(0), true, 4.5, 8.9, 1.).into_iter().collect::<Vec<_>>(), vec![1, 2]); // (the lyrics' shift)
        assert_eq!(in_clip(&l, Some(2), false, 0., 20., 0.).into_iter().collect::<Vec<_>>(), vec![2]); // (not timed: the one)
    }

    // the options: the first ones, a value it can have taken, one it can't left as it was, and kept as they were
    #[test]
    fn the_options_and_what_is_kept() {
        let mut o = Opts::kept(&Value::Null);
        assert_eq!((o.get("Style"), o.get("Video"), o.get("Frames"), o.to - o.from), ("Fade", "1080p", "30", 15.));
        assert!(o.set("Style", "Karaoke") && o.set("Dim", "40") && o.set("Colour", "#ff8800"));
        assert!(!o.set("Dim", "90") && !o.set("Style", "Spin") && !o.set("Nothing", "x"));
        assert_eq!((o.get("Style"), o.num("Dim"), o.get("Colour")), ("Karaoke", 40., "#FF8800"));
        o.to = 30.;
        let back = Opts::kept(&o.json());
        assert_eq!((back.get("Style"), back.get("Dim"), back.to), ("Karaoke", "40", 30.));
        // (one kept while the mark could be turned off: the rest of it loads, the mark no option now)
        let old = Opts::kept(&serde_json::json!({ "Mark": "Off", "Style": "Pop" }));
        assert_eq!((old.get("Style"), old.get("Mark")), ("Pop", ""));
    }
}
