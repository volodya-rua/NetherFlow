// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Presets, and settings shared as codes (the user's word, 19 Dec: "A WAY TO SHARE SETTINGS AS CODES so when it is
//! clicked a panel on what all to share and then a code which others can use and get all those selected settings as a
//! new preset"). Settings › Presets: Share (what goes in the code ticked by group, the code made of it), Add a code (one
//! someone shared, read as it's typed, added as a preset or used at once), Your presets (each used, shared or deleted;
//! your own settings saved as one), Add (your settings as they are now, ticked by group as Share's, kept as a new preset
//! under a name). Using one first keeps how things were as "Before …", so there's always a way back.
//!
//! A code: "NF1-", then compact JSON {"v":1,"n":name,"s":{row: choice},"x":{special values}}, raw-deflated, in base64url
//! without padding. A code is a stranger's words: read within hard limits, and only the rows listed in GROUPS — each only
//! with one of its own choices, as the app shows them at that moment — are ever applied. Nothing that counts, downloads,
//! records, listens, posts or points at files is ever in one.

use crate::pages::{link, pill, shadow};
use crate::screen::Cx;
use crate::settings::{Kind, Row};
use crate::themes::look::{self, B};
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::App;
use base64::Engine;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Map, Value};
use std::io::{Read, Write};

pub const ROW: &str = "Presets";
pub const CHOICES: &[&str] = &["Add", "Share", "Add a code", "Your presets", "Gallery"];
const KEY: &str = "netherflow.presets";
const MOST: usize = 50;
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// What can be shared, by group, in the order a code is applied: Theme first (a theme sets its own look), and each row's
/// parent before the rows it brings (Show before Visualiser, Lyrics overlay before its options, Mood before Your colours).
/// No other row is ever read from a code or applied — never Privacy, Update, Sync, Discord, the voice and AI rows,
/// downloads, imports, Interface size, the Settings mode, Island position, Drive mode, the sound's output or its timers.
pub const GROUPS: [(&str, &[&str]); 6] = [
    ("Theme and look", &["Theme", crate::tiles::ROW, "Agent", "Top buttons", look::SHAPE, crate::spread::ROW, "Home", "Daily lines", crate::settings::SEARCH_HOME, "Folders on the home screen", "Cursor"]),
    ("Mood and background", &["Mood", "Background", crate::settings::COVER_LYRICS, "Background quality", "Background beat", crate::settings::PLATES, crate::settings::FROSTED]),
    (
        "Song page and lyrics",
        &[
            "Lyrics animation", "Extreme lyrics", "Extreme look", "Emoji", "Music video", "Video quality", "Lyrics font", "Lyrics size", "Lyrics alignment", "Song parts", "Romanize lyrics", "Show", "Visualiser",
            crate::place::ROW, "Hide controls", crate::paused::ROW, crate::paused::SCREEN, "Beat style", "Beat on the screen edges", "Edge look", "Edge size", "Rim motion", "Rim glow", "Rim colours", "Rim mix", "Timeline", "Volume slider", crate::screen::WORDS, crate::plays::TAG,
            "Lyrics overlay", "Overlay place", "Overlay see-through", "Overlay size", "Overlay animation", "Overlay font", "Overlay next line", "Overlay backing", "Overlay colour",
        ],
    ),
    ("Island", &["Island", "Island look", "Island glow", "Island size", "Island beat", "Island cover", "Island background", "Island scene", "Island brightness", "Hold to move"]),
    ("Sound", &["By style", "Quality", "Loudness", "360 sound", "Singer close", "Feel the bass", "Crossfeed", "Clarity", "Loudness at low volume", "Night mode", "Dream mode", "Audio profile"]),
    ("Playback", &["Autoplay", "Smooth mix", "Skip back / forward", "Open the player when a song starts"]),
];

/// Each group in a few words, under its name in Share.
pub(crate) const ABOUT: [&str; 6] = [
    "The theme, panels, tiles, cursor and home",
    "The mood, your colours and the background",
    "Lyrics, fonts, layout, the paused screen, edges",
    "Its look, glow, size, beat and colour",
    "The equalizer, 360 sound, Dream mode and more",
    "Autoplay, smooth mix, skips",
];

/// Choices of shared rows that are never taken: your own pictures, videos and links, and what adds or removes a font file.
const NEVER: [(&str, &str); 11] = [("Overlay place", "Move it"), ("Overlay place", "Done"), ("Lyrics font", crate::fonts::CHOOSE), ("Lyrics font", crate::fonts::REMOVE), (crate::fonts::EMOJI_ROW, crate::fonts::EMOJI_CHOOSE), (crate::fonts::EMOJI_ROW, crate::fonts::EMOJI_REMOVE), ("Background", "Pictures"), ("Background", crate::extreme::mv::OWN), ("Island background", "Picture"), ("Island background", "Video"), (crate::paused::SCREEN, "Your picture")];

const NOT: &str = "That isn't a NetherFlow settings code";
const SAVE_NOTE: &str = "Tick what goes in. It's kept in Your presets.";
const NEWER: &str = "This code is from a newer NetherFlow: update to add it";
const EMPTY: &str = "That code has no settings in it";

/// A code read (or made): its name, its rows' choices in GROUPS' order, the special values, and how many were dropped.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Code {
    pub name: String,
    pub s: Vec<(&'static str, String)>,
    pub colours: Option<[u32; 3]>, // (Your colours: text, highlight, secondary)
    pub island: Option<u32>,       // (the island's colour)
    pub eq: Option<(bool, String, [f32; 10])>,
    pub words: Option<String>, // (the paused screen's own words)
    pub rim: Option<[u32; 2]>, // (the rim's own two colours, Rim colours' Custom)
    pub layout: Option<Value>, // (the song page's own Design layout, as place.rs keeps it)
    pub word: Option<String>,  // (Soul's own word; empty: the picture's)
    pub tune: Option<Value>,   // (the Audio profile's sliders moved, with it: crate::eq::TUNE)
    pub rgb: Vec<(&'static str, u32)>, // (colour rows' own colours, Customize's: knobs.rs)
    pub whole: Option<[bool; 6]>, // (the groups whose new knobs it holds whole: one it doesn't name is today's — knobs.rs)
    pub skipped: usize,
}

impl Code {
    /// How many settings it holds.
    pub fn count(&self) -> usize {
        self.s.len() + [self.colours.is_some(), self.island.is_some(), self.eq.is_some(), self.words.is_some(), self.rim.is_some(), self.layout.is_some(), self.word.is_some(), !self.rgb.is_empty()].iter().filter(|x| **x).count()
    }

    /// Which groups it has something of.
    fn groups(&self) -> Vec<usize> {
        let mut g: Vec<usize> = self.s.iter().map(|x| x.0).chain(self.rgb.iter().map(|x| x.0)).filter_map(group_of).collect();
        g.extend([(self.colours.is_some(), 1), (self.words.is_some(), 2), (self.rim.is_some(), 2), (self.layout.is_some(), 2), (self.word.is_some(), 1), (self.island.is_some(), 3), (self.eq.is_some(), 4)].into_iter().filter(|x| x.0).map(|x| x.1));
        g.sort_unstable();
        g.dedup();
        g
    }

    /// "41 settings — Theme and look, Sound" (and what was skipped).
    pub fn about(&self) -> String {
        let n = self.count();
        if n == 0 {
            return "Its page's own choices".to_string(); // (a page's way back holding none a code can: read_item)
        }
        let gs: Vec<&str> = self.groups().into_iter().map(|g| GROUPS[g].0).collect();
        let skip = if self.skipped > 0 { format!(" ({} skipped)", self.skipped) } else { String::new() };
        format!("{n} setting{} — {}{skip}", if n == 1 { "" } else { "s" }, gs.join(", "))
    }
}

/// A group's rows: GROUPS', then Customize's new choices in it (knobs.rs).
fn rows_of(g: usize) -> impl Iterator<Item = &'static str> {
    GROUPS[g].1.iter().copied().chain(crate::knobs::grouped(g))
}

fn group_of(label: &str) -> Option<usize> {
    (0..GROUPS.len()).find(|g| rows_of(*g).any(|l| l == label))
}

/// A row's name as a group has it: only those can come from a code.
fn shareable(label: &str) -> Option<&'static str> {
    (0..GROUPS.len()).flat_map(rows_of).find(|l| *l == label)
}

/// Words from a stranger: no control characters (nor the invisible ones that turn text round or hide in it), trimmed,
/// `most` characters at most.
pub(crate) fn clean(s: &str, most: usize) -> String {
    // (the invisible ones and the blank fillers gone; the joiners emoji and some scripts' words need kept, but not at an end)
    let blank = |c: char| c.is_whitespace() || matches!(c, '\u{200c}' | '\u{200d}');
    let s: String = s.chars().filter(|c| !c.is_control() && !matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{00ad}' | '\u{034f}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}')).collect();
    s.trim_matches(blank).chars().take(most).collect::<String>().trim_end_matches(blank).to_string()
}

fn hex(x: u32) -> String {
    format!("#{:06x}", x & 0xff_ffff)
}

/// "#rrggbb" and nothing else.
fn hex_strict(v: &Value) -> Option<u32> {
    let s = v.as_str()?;
    (s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(&s[1..], 16).ok())?
}

/// Whether `v` is one of the row's own choices as the app shows it now (a stepper's: a whole number in its range), and
/// not one never taken from a code.
pub fn fits(r: &Row, v: &str) -> bool {
    !NEVER.contains(&(r.label, v)) && r.live && !r.soon.contains(&v) && choice(r, v)
}

/// A background, a mood or a lyrics animation kept under an old name (renamed since: settings::bg_named, moods::find; NFF
/// was Soul), as it's called now.
fn renamed(l: &str, x: &str) -> String {
    if let Some(v) = crate::knobs::find(l).and_then(|k| crate::knobs::fit(k, x)) {
        return v; // (a knob's names from before it took its row over, its ticks in their order: knobs.rs)
    }
    match l {
        "Background" | "Island scene" => crate::settings::bg_named(x),
        "Mood" => crate::moods::find(x).map(|k| crate::moods::MOODS[k].name),
        "Lyrics animation" => (x == "Soul").then_some("NFF"),
        _ => None,
    }
    .unwrap_or(x)
    .to_string()
}

/// Whether `v` is one of the row's choices at all (your own picks too: how things were, "Before …", takes them back).
fn choice(r: &Row, v: &str) -> bool {
    crate::knobs::takes(&r.kind, v) // (a Seg's names, a stepper's or a line's numbers, ticks, an order: knobs.rs)
}

/// The code for these settings.
pub fn make(c: &Code) -> String {
    let s: Map<String, Value> = c.s.iter().map(|(l, v)| (l.to_string(), json!(v))).collect();
    let mut x = Map::new();
    if let Some(k) = c.colours {
        x.insert("colours".into(), json!(k.map(hex)));
    }
    if let Some(k) = c.island {
        x.insert("island".into(), json!(hex(k)));
    }
    if let Some((on, p, g)) = &c.eq {
        x.insert("eq".into(), json!({ "on": on, "preset": p, "g": g.map(|v| (v * 10.).round() / 10.) }));
    }
    if let Some(w) = &c.words {
        x.insert("words".into(), json!(w));
    }
    if let Some(k) = c.rim {
        x.insert("rim".into(), json!(k.map(hex)));
    }
    if let Some(l) = &c.layout {
        x.insert("layout".into(), l.clone());
    }
    if let Some(w) = &c.word {
        x.insert("word".into(), json!(w));
    }
    if let Some(t) = &c.tune {
        x.insert("tune".into(), t.clone());
    }
    if !c.rgb.is_empty() {
        x.insert("rgb".into(), Value::Object(c.rgb.iter().map(|(l, k)| (l.to_string(), json!(hex(*k)))).collect()));
    }
    if let Some(w) = c.whole {
        x.insert("k".into(), json!((0..GROUPS.len()).filter(|g| w[*g]).collect::<Vec<_>>()));
    }
    let j = json!({ "v": 1, "n": c.name, "s": s, "x": x }).to_string();
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    let _ = z.write_all(j.as_bytes());
    format!("NF1-{}", B64.encode(z.finish().unwrap_or_default()))
}

// a choice's most characters in a code: 300, or a row of ticks or an order all its names — Extreme Mixed looks' 59 some
// 600 (the checker's "a code drops Mixed's looks", 23 Dec)
fn longest(l: &str) -> usize {
    match crate::knobs::find(l).map(|k| k.kind) {
        Some(Kind::Ticks(n) | Kind::Order(n)) => n.iter().map(|x| x.chars().count() + 3).sum::<usize>().max(300),
        _ => 300,
    }
}

/// A code read: what's in it, or why it can't be. Whitespace and line breaks anywhere are ignored (chat apps wrap long
/// words). Hard limits, as it may come from anyone: 32 KB of text, 64 KB unpacked (read through take(): a small code
/// that unpacks to gigabytes stops there), 400 settings, a choice 300 characters (a row of ticks or an order: all its
/// names), a name 40. A row not shareable, a value that isn't a short string, or a special value not exactly as it
/// should be is dropped and counted.
pub fn read(text: &str) -> Result<Code, &'static str> {
    if text.len() > 32 * 1024 {
        return Err("That code is too long to be a NetherFlow settings code");
    }
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let (head, body) = t.split_once('-').ok_or(NOT)?;
    let ver = head.get(..2).filter(|h| h.eq_ignore_ascii_case("NF")).and_then(|_| head[2..].parse::<u32>().ok()).ok_or(NOT)?;
    match ver {
        1 => {}
        n if n > 1 => return Err(NEWER),
        _ => return Err(NOT),
    }
    let raw = B64.decode(body.trim_end_matches('=')).map_err(|_| NOT)?;
    let mut j = Vec::new();
    flate2::read::DeflateDecoder::new(&raw[..]).take(64 * 1024 + 1).read_to_end(&mut j).map_err(|_| NOT)?;
    if j.len() > 64 * 1024 {
        return Err("That code holds too much to be a NetherFlow settings code");
    }
    let v: Value = serde_json::from_slice(&j).map_err(|_| NOT)?;
    match v["v"].as_u64() {
        Some(1) => {}
        Some(n) if n > 1 => return Err(NEWER),
        _ => return Err(NOT),
    }
    let s = v["s"].as_object().ok_or(NOT)?;
    if s.len() > 400 {
        return Err("That code holds too many settings");
    }
    let mut c = Code { name: clean(v["n"].as_str().unwrap_or(""), 40), ..Default::default() };
    for g in 0..GROUPS.len() {
        for l in rows_of(g) {
            match s.get(l).map(|x| x.as_str().filter(|x| x.chars().count() <= longest(l))) {
                Some(Some(x)) => c.s.push((l, renamed(l, x))),
                Some(None) => c.skipped += 1,
                None => {}
            }
        }
    }
    c.skipped += s.keys().filter(|k| shareable(k).is_none()).count();
    let Some(x) = v["x"].as_object() else { return if c.count() == 0 { Err(EMPTY) } else { Ok(c) } };
    for (k, val) in x {
        let ok = match k.as_str() {
            "colours" => {
                c.colours = val.as_array().filter(|a| a.len() == 3).and_then(|a| Some([hex_strict(&a[0])?, hex_strict(&a[1])?, hex_strict(&a[2])?]));
                c.colours.is_some()
            }
            "island" => {
                c.island = hex_strict(val);
                c.island.is_some()
            }
            "eq" => {
                let g: Option<Vec<f32>> = val["g"].as_array().filter(|a| a.len() == 10).and_then(|a| a.iter().map(|x| x.as_f64().filter(|f| f.is_finite()).map(|f| f.clamp(-12., 12.) as f32)).collect());
                // (the app's preset, Custom, or a name of someone's own — 40 characters at most, nothing hidden in it)
                let p = val["preset"].as_str().filter(|p| *p == "Custom" || crate::eq::PRESETS.iter().any(|x| x.0 == *p) || !p.trim().is_empty() && clean(p, 40) == *p);
                c.eq = match (val["on"].as_bool(), p, g.and_then(|g| <[f32; 10]>::try_from(g).ok())) {
                    (Some(on), Some(p), Some(g)) => Some((on, p.to_string(), g)),
                    _ => None,
                };
                c.eq.is_some()
            }
            "rim" => {
                c.rim = val.as_array().filter(|a| a.len() == 2).and_then(|a| Some([hex_strict(&a[0])?, hex_strict(&a[1])?]));
                c.rim.is_some()
            }
            "words" => {
                c.words = val.as_str().map(|w| clean(w, 80)).filter(|w| !w.is_empty());
                c.words.is_some()
            }
            "layout" => {
                let (l, n) = crate::place::design_read(val);
                (c.layout, c.skipped) = (l, c.skipped + n);
                true // (what was dropped counted there)
            }
            "word" => {
                // (one word as the app's box keeps it, or none: the picture's; longer, or more than one, dropped)
                c.word = val.as_str().filter(|w| w.len() <= 400).map(|w| clean(w, 100)).filter(|w| crate::word::clean(w) == *w);
                c.word.is_some()
            }
            "tune" => {
                // (numbers by their knobs' keys only; the engine keeps each within its slider's range)
                c.tune = val.as_object().map(|o| Value::Object(o.iter().filter(|(k, x)| ["eq0", "eq1", "eq2", "level", "even", "width", "peaks"].contains(&k.as_str()) && x.as_f64().is_some_and(f64::is_finite)).map(|(k, x)| (k.clone(), x.clone())).collect())).filter(|t| t.as_object().is_some_and(|o| !o.is_empty()));
                c.tune.is_some()
            }
            "rgb" => {
                // (a colour row's own colour, in the tables' order; one for no colour row a code holds, or not exactly
                // #rrggbb, dropped and counted)
                let m = val.as_object();
                c.rgb = crate::knobs::colours().filter(|k| shareable(k.label).is_some()).filter_map(|k| Some((k.label, hex_strict(m?.get(k.label)?)?))).collect();
                c.skipped += m.map_or(0, |m| m.len() - c.rgb.len());
                m.is_some()
            }
            "k" => {
                // (each group once)
                let g: Option<Vec<usize>> = val.as_array().filter(|a| (1..=GROUPS.len()).contains(&a.len())).and_then(|a| a.iter().map(|x| x.as_u64().map(|g| g as usize).filter(|g| *g < GROUPS.len())).collect());
                c.whole = g.filter(|g| g.iter().enumerate().all(|(i, x)| !g[..i].contains(x))).map(|g| std::array::from_fn(|i| g.contains(&i)));
                c.whole.is_some()
            }
            _ => false,
        };
        c.skipped += usize::from(!ok);
    }
    // (a Design layout only with Layout's own Design: what puts it in force)
    if c.layout.is_some() && !c.s.iter().any(|x| x.0 == crate::place::ROW && x.1 == "Design") {
        (c.layout, c.skipped) = (None, c.skipped + 1);
    }
    if c.count() == 0 {
        return Err(EMPTY);
    }
    Ok(c)
}

/// A preset's code read — a page's way back may hold none, every choice of its page in no code (Customize › Settings
/// panel's): what its reset wrote itself (`keep`) is all of it then.
fn read_item(code: &str, keep: Option<&Map<String, Value>>) -> Option<Code> {
    match read(code) {
        Err(EMPTY) if keep.is_some_and(|k| !k.is_empty()) => Some(Code::default()),
        r => r.ok(),
    }
}

/// One step of applying a code, in order.
#[derive(Debug, PartialEq)]
enum Step<'a> {
    Row(usize, &'static str, &'a str),
    Words(&'a str),
    Island(u32),
    Rim([u32; 2]),
    Eq,
    Colours([u32; 3]),
    Word(&'a str),
    Rgb(&'static str, u32),
}

/// The order a code is applied in: GROUPS' (Theme first), each special value where the rows after it need it — the
/// paused screen's words before Paused screen, the island's colour and the equalizer before their rows, Your colours
/// after Mood.
fn plan(c: &Code) -> Vec<Step<'_>> {
    let mut out = Vec::new();
    for g in 0..GROUPS.len() {
        out.extend(c.rgb.iter().filter(|x| group_of(x.0) == Some(g)).map(|x| Step::Rgb(x.0, x.1))); // (before its row's Yours)
        match g {
            2 => {
                out.extend(c.words.as_deref().map(Step::Words));
                out.extend(c.rim.map(Step::Rim));
            }
            3 => out.extend(c.island.map(Step::Island)),
            4 => out.extend(c.eq.as_ref().map(|_| Step::Eq)),
            _ => {}
        }
        for l in rows_of(g) {
            if let Some((_, v)) = c.s.iter().find(|x| x.0 == l) {
                out.push(Step::Row(g, l, v));
            }
        }
        if g == 1 {
            out.extend(c.colours.map(Step::Colours));
            out.extend(c.word.as_deref().map(Step::Word));
        }
    }
    out
}

fn seg(label: &'static str, names: &'static [&'static str], cur: &str) -> Row {
    Row { label, kind: Kind::Seg(names), cur: cur.to_string(), note: String::new(), live: true, soon: vec![] }
}

// (Mood's choices: Auto, each mood, Custom, Mood swing)
fn mood_names() -> &'static [&'static str] {
    static N: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    N.get_or_init(|| ["Auto"].into_iter().chain(crate::moods::MOODS.iter().map(|m| m.name)).chain(["Custom", crate::moods::SWING_NAME]).collect())
}

/// A preset kept: its name, its code, whether it's the one that goes back ("Before …"), what's in it; a page of
/// Customize's way back, what its reset wrote itself as it was (knobs.rs: never in a code).
#[derive(Clone)]
struct Item {
    name: String,
    code: String,
    before: bool,
    about: String,
    keep: Option<Map<String, Value>>,
}

/// What the phone's sheet shows of the open panel (presets_shown).
pub(crate) enum Shown {
    /// (`save`: Add's — what's ticked kept as a new preset, never a code)
    Share { ticks: [bool; 6], counts: [usize; 6], name: String, code: String, fixed: Option<String>, note: String, copied: bool, save: bool },
    Add { msg: String, good: bool, text: String },
    /// Each preset: its name, what's in it, whether it's a "Before …" one, whether its Delete waits for a second press.
    List { items: Vec<(String, String, bool, bool)>, name: String, room: bool },
}

/// Which panel is open.
#[derive(Clone, Copy, PartialEq, Debug, Default, Hash)]
pub enum Dlg {
    #[default]
    None,
    Share,
    Add,
    List,
    /// Add: your settings now, as a new preset.
    Save,
}

/// What a press of this part's does: Act::Presets(..), done in presets_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Open(Dlg),
    Close,
    Tick(usize),
    /// The code made of what's ticked.
    Make,
    /// Back to the ticks from the code made.
    Change,
    Copy,
    Paste,
    /// The code in Add a code added: used now too, or not.
    Add(bool),
    Use(usize),
    Share(usize),
    Delete(usize),
    /// Your settings saved as a preset.
    Save,
    /// The tests' own: what's typed (in Add a code's box, or a name).
    Text(String),
    Name(String),
    /// The tests' share:<groups>: those ticked alone, the code made.
    Only([bool; 6]),
}

/// What it remembers while the app runs: App.presets.
#[derive(Default)]
pub struct State {
    pub(crate) dlg: Dlg,
    since: f64,  // (when it opened: it fades in)
    fresh: bool, // (just opened: its box takes the keys)
    ticks: [bool; 6],
    counts: [usize; 6],
    name: String,
    code: String,
    copied: f64,
    fixed: Option<(String, String, String)>, // (a preset's own code shown: its name, its code, what's in it)
    text: String,
    read: Option<(String, Result<Code, &'static str>)>, // (the text last read, and what it said)
    items: Vec<Item>,
    sure: Option<(usize, f64)>, // (Delete pressed once: which, until when a second press deletes it)
    scroll: f32,
    did: String,            // (the tests' log: what was last done)
}

impl App {
    /// Whether one of its panels is open (Settings under it stays open: settings.rs).
    pub fn presets_open(&self) -> bool {
        self.presets.dlg != Dlg::None
    }

    /// Every row a code may hold, as the app shows it now with every row (Advanced, whatever Settings' mode is): Settings'
    /// rows, the theme's own (Agent), the mood menu's, Theme and Mood themselves, the Sound panel's.
    fn rows_now(&self) -> Vec<Row> {
        let mut rows = self.setting_rows_in(true);
        rows.extend(self.themes_rows(self.setting_rows_in(true), false).into_iter().filter(|r| r.label == "Agent"));
        rows.extend(self.extreme_rows(self.themes_rows(self.mood_rows(), true), "Background quality")); // (Extreme lyrics' rows: the mood menu's alone)
        rows.push(seg("Theme", crate::settings::theme_names(), self.theme_name()));
        rows.push(seg("Mood", mood_names(), self.mood_pref()));
        rows.extend(crate::eq::ROWS.iter().map(|r| seg(r.0, r.1, &self.eq_row(r.0).unwrap_or_default())));
        self.knobs_take(&mut rows); // (rows a knob has taken over; Customize's own, shown or not: knobs.rs)
        let have: Vec<&str> = rows.iter().map(|r| r.label).collect();
        let more: Vec<Row> = self.knob_rows_all().into_iter().filter(|r| !have.contains(&r.label)).collect();
        rows.extend(more);
        rows
    }

    /// Your settings in these groups, as a code's contents. `own`: how things are, kept to go back to ("Before …") —
    /// your own picks too (Pictures, your picture…), and your colours, words and the island's and rim's colours whether
    /// in use or not, as a code used may change them all.
    fn presets_code(&self, groups: [bool; 6], name: &str, own: bool) -> Code {
        let rows = self.rows_now();
        let mut c = Code { name: clean(name, 40), ..Default::default() };
        for g in (0..GROUPS.len()).filter(|g| groups[*g]) {
            for l in rows_of(g) {
                if crate::knobs::find(l).is_some_and(|k| crate::knobs::new(k) && self.knob(l) == k.today) {
                    continue; // (a new choice at today's look: said by the groups held whole — knobs.rs)
                }
                if let Some(r) = rows.iter().find(|r| r.label == l).filter(|r| if own { choice(r, &r.cur) } else { fits(r, &r.cur) && !r.cur.starts_with("own:") }) {
                    c.s.push((l, r.cur.clone()));
                }
            }
        }
        // (Customize's: the groups whose new choices it holds whole, when one has any; colour rows' own colours — in use
        // in a shared code, all of them in how things are — knobs.rs)
        c.whole = Some(groups).filter(|w| (0..GROUPS.len()).any(|g| w[g] && crate::knobs::grouped(g).next().is_some()));
        c.rgb = crate::knobs::colours().filter(|k| group_of(k.label).is_some_and(|g| groups[g]) && (own || self.knob(k.label) == "Yours")).filter_map(|k| Some((k.label, crate::knobs::rgb(&self.store, k)?))).collect();
        let u = |c: Color32| u32::from(c.r()) << 16 | u32::from(c.g()) << 8 | u32::from(c.b());
        let hex_of = |k: &str| crate::moods::hex_of(self.store.get(k));
        if groups[1] && (own || self.mood_pref() == "Custom") {
            c.colours = crate::moods::YOURS.iter().map(|n| self.custom_dot(n).map(u)).collect::<Option<Vec<u32>>>().and_then(|v| v.try_into().ok());
        }
        if groups[2] && (own || self.paused_thing_pick() == "Your words") {
            c.words = Some(clean(self.paused_words(), 80)).filter(|w| !w.is_empty());
        }
        if groups[2] && (own || self.store.get("netherflow.rimcolours") == "Custom") {
            c.rim = hex_of("netherflow.rima").zip(hex_of("netherflow.rimb")).map(|(a, b)| [a, b]);
        }
        if groups[1] {
            c.word = Some(self.word_soul()).filter(|w| own || !w.is_empty());
        }
        if groups[2] {
            c.layout = self.place_design_kept();
        }
        if groups[3] && (own || self.store.get("netherflow.islandbg") == "Colour") {
            c.island = hex_of("netherflow.islandcol");
        }
        if groups[4] {
            c.eq = Some(self.eq_kept());
            c.tune = Some(self.profile_tune()).filter(|t| t.as_object().is_some_and(|o| !o.is_empty()));
        }
        c
    }

    /// A code read, its values that aren't one of their row's choices (as the app has them now) moved to what's
    /// skipped, so what it says it holds is what it can do. A row not shown now (its parent off) is judged as it's used;
    /// with another theme in it, so is every row but a stepper's (a theme brings choices of its own: Agent, Background).
    fn presets_check(&self, mut c: Code) -> Code {
        let rows = self.rows_now();
        let theme = rows.iter().find(|r| r.label == "Theme");
        let other = c.s.iter().any(|(l, v)| *l == "Theme" && theme.is_some_and(|r| r.cur != *v && fits(r, v)));
        let n = c.s.len();
        c.s.retain(|(l, v)| rows.iter().find(|r| r.label == *l).is_none_or(|r| other && *l != "Theme" && !matches!(r.kind, Kind::Step(..) | Kind::Slide(..)) || !NEVER.contains(&(r.label, v.as_str())) && choice(r, v)));
        c.skipped += n - c.s.len();
        c
    }

    // the paused screen's pick, as its row shows it
    fn paused_thing_pick(&self) -> String {
        self.paused_row(crate::paused::SCREEN).unwrap_or_default()
    }

    /// A code applied, as presses of the rows would (App::set, the Sound panel's own setters): each value checked
    /// against its row as it is at that moment (a row brought by an earlier one — Visualiser by Show — is there by
    /// then). What was applied, and what skipped.
    /// A row already as the code has it isn't pressed again (a press may do more than set it: Quality reloads the
    /// song playing, a theme picked again drops its own background). `own`: how things were, taken back — your own
    /// picks too, and your colours, words and the island's and rim's colours whatever their rows say.
    fn presets_apply(&mut self, ctx: &egui::Context, c: &Code, own: bool) -> (usize, usize) {
        let (mut done, mut skipped) = (0, c.skipped);
        let has = |l: &str, v: &str| c.s.iter().any(|x| x.0 == l && x.1 == v);
        // (a group it holds whole: its new choices it doesn't name go back to today's look, not counted — knobs.rs)
        for g in (0..GROUPS.len()).filter(|g| c.whole.is_some_and(|w| w[*g])) {
            for k in crate::knobs::grouped(g).filter_map(crate::knobs::find).filter(|k| !c.s.iter().any(|x| x.0 == k.label)) {
                if self.knob(k.label) != k.today {
                    self.knobs_put(k.label, k.today);
                }
            }
        }
        for step in plan(c) {
            let ok = match step {
                // (Design: the code's own layout put in force, never the designer opened)
                Step::Row(_, l, "Design") if l == crate::place::ROW => {
                    c.layout.as_ref().inspect(|v| self.place_design_take(v)).is_some()
                }
                Step::Row(g, l, v) => {
                    let rows = self.rows_now();
                    let r = rows.iter().find(|r| r.label == l);
                    let fit = r.is_some_and(|r| if own { choice(r, v) } else { fits(r, v) });
                    // (Your words with none to show: never the box that asks for them)
                    let fit = fit && !(l == crate::paused::SCREEN && v == "Your words" && self.paused_words().is_empty());
                    if fit && r.is_some_and(|r| r.cur == v) {
                        // (as it is already)
                    } else if fit && crate::knobs::find(l).is_some() {
                        self.knobs_put(l, v); // (kept as it is: never the picker its Yours opens when pressed — knobs.rs)
                    } else if fit && g == 4 {
                        self.eq_set(ctx, l, v);
                    } else if fit {
                        self.set(ctx, l, v.to_string());
                    }
                    // (the Audio profile's sliders go with it: the code's moved values, or none — its own)
                    if fit && l == "Audio profile" && v != "Off" {
                        self.store.set(&format!("netherflow.profile.{v}"), c.tune.clone().unwrap_or(Value::Null));
                    }
                    fit
                }
                Step::Words(w) => {
                    self.paused_words_typed(w);
                    true
                }
                Step::Island(x) => {
                    let ok = own || has("Island background", "Colour");
                    if ok && self.store.get("netherflow.islandbg") == "Colour" {
                        self.island_msg(crate::island::Msg::Colour(x)); // (on already: the island drawn in it)
                    } else if ok {
                        self.store.set("netherflow.islandcol", hex(x)); // (Island background's own press puts it on)
                    }
                    ok
                }
                Step::Rim([a, b]) => {
                    let ok = own || has("Rim colours", "Custom");
                    if ok {
                        self.store.set("netherflow.rima", hex(a));
                        self.store.set("netherflow.rimb", hex(b));
                    }
                    ok
                }
                Step::Eq => {
                    let (on, p, g) = c.eq.clone().unwrap_or_default();
                    self.eq_take(on, &p, g);
                    true
                }
                Step::Word(w) => {
                    self.word_soul_set(w);
                    true
                }
                Step::Colours(k) => {
                    for (n, x) in crate::moods::YOURS.iter().zip(k) {
                        self.custom_set(&format!("{n}={}", hex(x)));
                    }
                    true
                }
                Step::Rgb(l, x) => {
                    // (a colour row's own colour: with its Yours, or how things were)
                    let ok = own || has(l, "Yours");
                    if let Some(k) = crate::knobs::find(l).filter(|_| ok) {
                        self.store.set(&format!("{}.rgb", k.key), hex(x));
                        self.drawn[0][0] = -1.;
                    }
                    ok
                }
            };
            if ok {
                done += 1;
            } else {
                skipped += 1;
            }
        }
        (done, skipped)
    }

    /// A code used: how things were kept first as "Before <name>" (one such preset, replaced each time), then applied.
    /// `page`: a page of Customize's — its reset, or that undone (knobs.rs) —, its rows and what its reset writes itself
    /// as it is now: its "Before …" holds only those, and stays beside the other pages' (one each, the newest first), so
    /// a second page's reset never takes the first one's way back, and undoing one page never undoes another.
    pub(crate) fn presets_use(&mut self, ctx: &egui::Context, c: &Code, own: bool, page: Option<(Vec<&'static str>, Map<String, Value>)>) -> String {
        let name = if c.name.is_empty() { "Shared settings".to_string() } else { c.name.clone() };
        let back = clean(&format!("Before {}", name.strip_prefix("Before ").unwrap_or(&name)), 40);
        let mut before = self.presets_code([true; 6], &back, true);
        let keep = page.map(|(rows, keep)| {
            let mut only = Code { name: back.clone(), s: before.s.iter().filter(|x| rows.contains(&x.0)).cloned().collect(), rgb: before.rgb.iter().filter(|x| rows.contains(&x.0)).copied().collect(), layout: before.layout.clone().filter(|_| rows.contains(&crate::place::ROW)), ..Default::default() };
            if only.count() == 0 {
                // (every one a new choice at today's, which a code leaves out: those, as they are — a code holds one at least)
                only.s = rows.iter().filter(|l| crate::knobs::find(l).is_some_and(|k| crate::knobs::new(k)) && group_of(l).is_some()).map(|l| (*l, self.knob(l))).collect();
            }
            if only.count() > 0 || !keep.is_empty() {
                before = only; // (none of its rows a code can hold: what its reset wrote itself alone — none of that either: all of how things were, as any code's)
            }
            keep
        });
        let mut items = self.presets_items();
        let paged = keep.is_some();
        items.retain(|i| !i.before || i.name != back && (paged || i.keep.is_some()));
        items.insert(0, Item { name: back.clone(), code: make(&before), before: true, about: before.about(), keep });
        // (50 at most: the oldest way back goes first — never one of yours, 49 at most: presets_add)
        while items.len() > MOST {
            let Some(j) = items.iter().rposition(|i| i.before) else { break };
            items.remove(j);
        }
        self.presets_keep(items);
        let (done, skipped) = self.presets_apply(ctx, c, own);
        self.presets.did = format!("used {name:?}: applied {done} | skipped {skipped}");
        // (Customize's resets, "reset: <page>": the page back to how it came — what a code can't reach done after it: knobs.rs)
        let said = match name.strip_prefix("reset: ") {
            Some("all") => "Every page back to how it came".to_string(),
            Some(page) => format!("{page} back to how it came"),
            None => format!("{name} in use{}", if skipped > 0 { format!(", {skipped} skipped") } else { String::new() }),
        };
        self.say(format!("{said}. \u{201c}{back}\u{201d} takes you back"));
        back
    }

    // a plain name for your settings kept: "My settings 22 Dec"
    fn presets_new_name() -> String {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let (_, m, d) = crate::explore::civil(crate::explore::local_now().0);
        format!("My settings {d} {}", MONTHS[(m as usize).clamp(1, 12) - 1])
    }

    // the presets kept: each read again (what's in it); one that doesn't read, dropped
    fn presets_items(&self) -> Vec<Item> {
        let v = self.store.json(KEY);
        let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
        v.as_array().map_or(Vec::new(), |a| {
            a.iter().take(MOST).filter_map(|x| read_item(x["code"].as_str()?, x["keep"].as_object()).map(|c| Item { name: s(x, "name"), code: s(x, "code"), before: x["before"].as_bool().unwrap_or(false), about: c.about(), keep: x["keep"].as_object().cloned() })).collect()
        })
    }

    fn presets_keep(&mut self, items: Vec<Item>) {
        let v: Vec<Value> = items
            .iter()
            .map(|i| {
                let mut o = json!({ "name": i.name, "code": i.code, "before": i.before });
                if let Some(k) = &i.keep {
                    o["keep"] = Value::Object(k.clone());
                }
                o
            })
            .collect();
        self.store.set(KEY, Value::Array(v));
        self.presets.items = items;
    }

    // a preset added (a code someone shared, or your settings): false when there are 50 already — "Before …" among them
    // always, kept or not, so using one never pushes one of yours out
    fn presets_add(&mut self, c: &Code, name: String) -> bool {
        let mut items = self.presets_items();
        if items.iter().filter(|i| !i.before).count() >= MOST - 1 {
            self.say(format!("{MOST} presets is the most: delete one to add another"));
            return false;
        }
        let c = Code { name: name.clone(), ..c.clone() };
        let at = items.iter().take_while(|i| i.before).count();
        items.insert(at, Item { name, code: make(&c), before: false, about: c.about(), keep: None });
        self.presets_keep(items);
        true
    }

    /// A code of something's own shown in Share's box, as a preset's is (the Sound panel's "Share as a code": eq.rs).
    pub(crate) fn presets_show(&mut self, c: &Code) {
        self.presets_open_dlg(Dlg::Share);
        self.presets.fixed = Some((c.name.clone(), make(c), c.about()));
    }

    fn presets_open_dlg(&mut self, d: Dlg) {
        let p = &mut self.presets;
        (p.dlg, p.since, p.fresh, p.sure, p.scroll, p.copied) = (d, self.t, true, None, 0., 0.);
        match d {
            Dlg::Share | Dlg::Save => {
                p.fixed = None;
                p.code.clear();
                p.ticks = [true; 6];
                if d == Dlg::Save {
                    p.name = Self::presets_new_name(); // (a plain name to start with: typed over, or kept)
                }
                let counts: Vec<usize> = (0..6).map(|g| self.presets_code(std::array::from_fn(|i| i == g), "", false).count()).collect();
                self.presets.counts.copy_from_slice(&counts);
            }
            Dlg::Add => {
                p.text.clear();
                p.read = None;
            }
            Dlg::List => self.presets.items = self.presets_items(),
            Dlg::None => {}
        }
    }

    /// What the phone's sheet shows of the panel open (the computer draws it in presets_over).
    pub(crate) fn presets_shown(&mut self) -> Option<Shown> {
        let d = self.presets.dlg;
        if d == Dlg::Add && self.presets.read.as_ref().is_none_or(|r| r.0 != self.presets.text) {
            let t = self.presets.text.clone();
            self.presets.read = (!t.trim().is_empty()).then(|| (t.clone(), read(&t).map(|c| self.presets_check(c))));
        }
        let p = &self.presets;
        Some(match d {
            Dlg::None => return None,
            Dlg::Share | Dlg::Save => {
                let code = p.fixed.as_ref().map_or(p.code.clone(), |f| f.1.clone());
                let note = match (&p.fixed, code.is_empty()) {
                    (Some((_, _, about)), _) => format!("{about}."),
                    (None, false) => format!("{}.", read(&code).map(|c| c.about()).unwrap_or_default()),
                    (None, true) if d == Dlg::Save => SAVE_NOTE.to_string(),
                    (None, true) => "Tick what to share. Only settings go in, nothing about you.".to_string(),
                };
                Shown::Share { ticks: p.ticks, counts: p.counts, name: p.name.clone(), code, fixed: p.fixed.as_ref().map(|f| f.0.clone()), note, copied: self.t - p.copied < 2., save: d == Dlg::Save }
            }
            Dlg::Add => {
                let (msg, good) = match &p.read {
                    Some((_, Ok(code))) => (format!("{}: {}", if code.name.is_empty() { "Shared settings" } else { &code.name }, code.about()), true),
                    Some((_, Err(e))) => (e.to_string(), false),
                    None => ("Waiting for a code".to_string(), false),
                };
                Shown::Add { msg, good, text: p.text.clone() }
            }
            Dlg::List => Shown::List { items: p.items.iter().enumerate().map(|(i, it)| (it.name.clone(), it.about.clone(), it.before, p.sure.is_some_and(|(k, until)| k == i && self.t < until))).collect(), name: p.name.clone(), room: p.items.iter().filter(|i| !i.before).count() < MOST - 1 },
        })
    }

    /// Its row's buttons (settings.rs's set, through part_set).
    pub fn presets_set(&mut self, label: &str, v: &str) -> bool {
        if label != ROW {
            return false;
        }
        let d = [Dlg::Save, Dlg::Share, Dlg::Add, Dlg::List];
        if v == "Gallery" {
            self.gallery_open(2); // (themes people can take: gallery.rs)
        } else if let Some(i) = CHOICES.iter().position(|c| *c == v) {
            self.presets_open_dlg(d[i]);
        }
        true
    }

    /// A share code from Gallery's themes (gallery.rs): added and used, as Add a code's "Add and use" does — or, added
    /// before (the same name and settings), that preset used again, never a second of it.
    pub(crate) fn presets_import(&mut self, ctx: &egui::Context, code: &str) {
        let c = read(code).map(|c| self.presets_check(c)).map(|c| Code { name: if c.name.is_empty() { "Shared settings".into() } else { c.name.clone() }, ..c });
        let had = c.ok().and_then(|c| self.presets_items().iter().position(|i| !i.before && i.code == make(&c)));
        if let Some(i) = had {
            return self.presets_act(ctx, Act::Use(i));
        }
        self.presets.text = code.to_string();
        self.presets_act(ctx, Act::Add(true));
    }

    pub fn presets_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Open(d) => self.presets_open_dlg(d),
            Act::Close => {
                if self.presets.dlg == Dlg::Save {
                    self.presets.name.clear(); // (Add's plain name never left for Share's)
                }
                self.presets.dlg = Dlg::None;
                self.presets.fixed = None;
            }
            Act::Tick(i) if i < 6 => {
                self.presets.ticks[i] ^= true;
                self.presets.code.clear();
            }
            Act::Tick(_) => {}
            Act::Change => self.presets.code.clear(),
            Act::Make => {
                if self.presets.ticks.iter().any(|t| *t) {
                    let c = self.presets_code(self.presets.ticks, &self.presets.name.clone(), false);
                    self.presets.code = make(&c);
                    self.presets.did = format!("made {}", c.about());
                }
            }
            Act::Only(t) => {
                self.presets_open_dlg(Dlg::Share);
                self.presets.ticks = t;
                self.presets_act(ctx, Act::Make);
            }
            Act::Copy => {
                let code = self.presets.fixed.as_ref().map_or(self.presets.code.clone(), |f| f.1.clone());
                if code.is_empty() {
                    return;
                }
                if self.o.offscreen {
                    self.note("presets copy: a test run, the clipboard left alone".into());
                } else {
                    ctx.copy_text(code);
                }
                self.presets.copied = self.t;
                self.say("Code copied: send it to anyone");
            }
            Act::Paste => {
                // (the system's clipboard into the box, as Ctrl+V: frame.rs hands it over; a test leaves it alone)
                if self.o.offscreen {
                    self.note("presets paste: a test run, the clipboard left alone".into());
                } else {
                    ctx.memory_mut(|m| m.request_focus(egui::Id::unique("presets-text")));
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                }
            }
            Act::Text(t) => self.presets.text = t,
            Act::Name(n) => self.presets.name = clean(&n, 40),
            Act::Add(now) => {
                let Ok(c) = read(&self.presets.text).map(|c| self.presets_check(c)) else { return };
                let name = if c.name.is_empty() { "Shared settings".to_string() } else { c.name.clone() };
                // (always a new preset in Your presets; used now too, "Before …" kept first to go back)
                let back = now.then(|| self.presets_use(ctx, &c, false, None));
                if now {
                    self.presets.dlg = Dlg::None;
                }
                if self.presets_add(&c, name.clone()) {
                    match back {
                        Some(back) => self.say(format!("\u{201c}{name}\u{201d} is in your presets and in use. \u{201c}{back}\u{201d} takes you back")),
                        None => {
                            self.say(format!("\u{201c}{name}\u{201d} is in your presets"));
                            self.presets.did = format!("added {name:?}");
                        }
                    }
                    self.presets.dlg = Dlg::None;
                }
            }
            Act::Use(i) => {
                let Some((c, own, keep)) = self.presets_items().get(i).and_then(|it| read_item(&it.code, it.keep.as_ref()).map(|c| (Code { name: it.name.clone(), ..c }, it.before, it.keep.clone()))) else { return };
                // (a page's way back: its rows, then what its reset wrote itself put back as it was — knobs.rs)
                let page = keep.as_ref().map(|k| (c.s.iter().map(|x| x.0).chain(c.rgb.iter().map(|x| x.0)).collect(), self.knobs_kept(k.keys().map(String::as_str))));
                self.presets_use(ctx, &c, own, page);
                if let Some(k) = &keep {
                    self.knobs_kept_put(k);
                }
                self.presets.dlg = Dlg::None;
            }
            Act::Share(i) => {
                let Some(it) = self.presets_items().get(i).cloned() else { return };
                self.presets_open_dlg(Dlg::Share);
                self.presets.fixed = Some((it.name, it.code, it.about));
            }
            Act::Delete(i) => {
                let t = self.t;
                if !self.presets.sure.is_some_and(|(k, until)| k == i && t < until) {
                    self.presets.sure = Some((i, t + 4.));
                    return;
                }
                self.presets.sure = None;
                let mut items = self.presets_items();
                if i < items.len() {
                    let gone = items.remove(i);
                    self.presets.did = format!("deleted {:?}", gone.name);
                    self.say(format!("\u{201c}{}\u{201d} deleted", gone.name));
                    self.presets_keep(items);
                }
            }
            Act::Save => {
                let name = Some(clean(&self.presets.name, 40)).filter(|n| !n.is_empty()).unwrap_or_else(Self::presets_new_name);
                // (Add's: what's ticked; Your presets' Save: all of it)
                let add = self.presets.dlg == Dlg::Save;
                if add && !self.presets.ticks.iter().any(|t| *t) {
                    return;
                }
                let c = self.presets_code(if add { self.presets.ticks } else { [true; 6] }, &name, false);
                if self.presets_add(&c, name.clone()) {
                    self.presets.name.clear();
                    self.presets.did = format!("saved {name:?}: {}", c.about());
                    if add {
                        self.presets.dlg = Dlg::None;
                        self.say(format!("\u{201c}{name}\u{201d} is in your presets: {} settings", c.count()));
                    } else {
                        self.say(format!("\u{201c}{name}\u{201d} saved: {} settings", c.count()));
                    }
                }
            }
        }
    }

    /// The tests' own presses: presets (Your presets), presetshare, presetnew (Add), presetadd, share:<groups>[:name] (those groups
    /// ticked — share:0245 — and the code made), addcode:<code> (Add a code, the code typed in), addas, addnow,
    /// presetname:<name>, presetsave, usepreset:<n>, sharepreset:<n>, presetdel:<n> (twice: deleted), presetcopy,
    /// presetsclose.
    pub fn presets_named(&self, name: &str, arg: &str) -> Option<Act> {
        let n = arg.parse::<usize>().ok();
        Some(match name {
            "presets" => Act::Open(Dlg::List),
            "presetshare" => Act::Open(Dlg::Share),
            "presetnew" => Act::Open(Dlg::Save),
            "presetadd" => Act::Open(Dlg::Add),
            "share" => {
                let (g, _) = arg.split_once(':').unwrap_or((arg, ""));
                Act::Only(std::array::from_fn(|i| g == "all" || g.contains(char::from(b'0' + i as u8))))
            }
            "addcode" => Act::Text(arg.to_string()),
            "addas" => Act::Add(false),
            "addnow" => Act::Add(true),
            "presetname" => Act::Name(arg.to_string()),
            "presetsave" => Act::Save,
            "usepreset" => Act::Use(n?),
            "sharepreset" => Act::Share(n?),
            "presetdel" => Act::Delete(n?),
            "presetcopy" => Act::Copy,
            "presetsclose" => Act::Close,
            _ => return None,
        })
    }

    /// Its lines in the tests' log: the panel, what's ticked, the code made, what Add a code read, the presets kept, what
    /// was last done; and a few settings in force.
    pub fn presets_log(&self) -> Vec<String> {
        let p = &self.presets;
        let read = match &p.read {
            Some((_, Ok(c))) => format!("{}: {}", c.name, c.about()),
            Some((_, Err(e))) => e.to_string(),
            None => "-".into(),
        };
        let items: Vec<String> = self.presets_items().iter().map(|i| format!("{}{} ({})", if i.before { "^" } else { "" }, i.name, i.about)).collect();
        let ticks: String = p.ticks.iter().map(|t| if *t { '1' } else { '0' }).collect();
        let rows = self.rows_now();
        let now = |l: &str| rows.iter().find(|r| r.label == l).map_or("-".to_string(), |r| r.cur.clone());
        let (eq_on, eq_p, _) = self.eq_kept();
        let mut out = vec![
            format!("   presets dlg {:?} | ticks {ticks} | counts {:?} | read {read} | did {} | items {}: {}", p.dlg, p.counts, p.did, items.len(), items.join(" / ")),
            format!(
                "   presets now theme {} | mood {} | background {} | anim {} | size {} | island look {} | jump {} | 360 {} | eq {eq_on} {eq_p} | words {:?} | islandcol {} | soul word {:?} | {}",
                now("Theme"),
                now("Mood"),
                now("Background"),
                now("Lyrics animation"),
                now("Lyrics size"),
                now("Island look"),
                now("Skip back / forward"),
                now("360 sound"),
                self.paused_words(),
                self.store.get("netherflow.islandcol"),
                self.word_soul(),
                self.place_design_kept().map_or("no design".into(), |v| format!("design of {} parts", v.as_object().map_or(0, |o| o.len() - 1)))
            ),
        ];
        let code = p.fixed.as_ref().map_or(p.code.as_str(), |f| f.1.as_str());
        if !code.is_empty() {
            out.push(format!("   presets code {code}"));
        }
        out
    }

    /// Its panels over every screen (the page's .consent dialogs, as "Your story" is): Share your settings, Add a code,
    /// Your presets.
    pub fn presets_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let d = self.presets.dlg;
        if d == Dlg::None {
            return;
        }
        // (Add a code: read again as it changes)
        if d == Dlg::Add && self.presets.read.as_ref().is_none_or(|r| r.0 != self.presets.text) {
            let t = self.presets.text.clone();
            self.presets.read = (!t.trim().is_empty()).then(|| (t.clone(), read(&t).map(|c| self.presets_check(c))));
        }
        // (the page's modal dialog: the keys go in with it; nothing behind takes them or a Tab; Esc closes it)
        let ui = &mut self.kbd_modal(ui, "presets");
        let ctx = c.ctx.clone();
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            acts.push(crate::Act::Presets(Act::Close));
        }
        // (its own words, faded in with it as the ask box's are: .4 s, CSS's ease — the rest comes in as one layer, smooth.rs)
        let k = if crate::cursor::motion() { crate::island::bez(crate::island::EASE, ((self.t - self.presets.since) / 0.4).clamp(0., 1.) as f32) } else { 1. };
        if k < 1. {
            ctx.request_repaint();
        }
        let mut out = Vec::new();
        match d {
            Dlg::Share | Dlg::Save => self.share_dlg(ui, c, k, &mut out),
            Dlg::Add => self.add_dlg(ui, c, k, &mut out),
            Dlg::List => self.list_dlg(ui, c, k, &mut out),
            Dlg::None => {}
        }
        acts.extend(out.into_iter().map(crate::Act::Presets));
        self.presets.fresh = false;
        // (what's left of the keys is no one's behind it)
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Paste(_))));
    }

    // the dialog's box, `bh` tall, `bw` wide at most, in the middle: the screen dimmed behind it, its theme's own panel
    // or the app's (the page's .consent: its hairline and dark shadow — no glow round it, no line on its top). Its box
    // and the colours on it.
    pub(crate) fn dlg_box(&self, ui: &mut egui::Ui, c: &Cx, bw: f32, bh: f32) -> (Rect, ui::Th) {
        let th = c.th;
        c.p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("presets-behind"), Sense::CLICK | Sense::DRAG);
        let r = Rect::from_min_size(pos2((c.w - bw) * 0.5, ((c.h - bh) * 0.5).max(8.)).round(), vec2(bw, bh));
        let own = look::panel(c, &c.p, r, self.still);
        if own.is_none() && !look::frost(c, &c.p, r, 22., 1.) {
            shadow(&c.p, r, 22., 40., 120., 0.7);
            c.p.rect_filled(r, 22., th.bg);
            c.p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        (r, own.unwrap_or(th))
    }

    // a name line (the ask box's: its italic face over a line of the mood's colour), 40 characters at most
    fn name_field(&mut self, ui: &mut egui::Ui, th: &ui::Th, at: Rect, k: f32, hint: &str) {
        let id = egui::Id::unique("presets-name");
        let font = egui::FontId::new(22., egui::FontFamily::Name("serif-i".into()));
        ui.painter().with_clip_rect(at.expand(12.)).hline(at.x_range(), at.bottom() + 6.5, Stroke::new(1., fade(th.a, k)));
        let name = &mut self.presets.name;
        ui.scope(|ui| {
            ui.multiply_opacity(k);
            crate::pages::field_look(ui, th);
            let edit = egui::TextEdit::singleline(name).id(id).font(font.clone()).text_color(th.ink).char_limit(40).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).hint_text(egui::RichText::new(hint).font(font).color(th.ink(0.3)));
            ui.put(at, edit)
        });
    }

    fn share_dlg(&mut self, ui: &mut egui::Ui, c: &Cx, k: f32, out: &mut Vec<Act>) {
        let p = c.p.clone();
        let bw = (c.w - 32.).min(480.);
        let (pad, inner) = (26., bw - 52.);
        let th0 = c.th;
        let fixed = self.presets.fixed.clone();
        let code = fixed.as_ref().map_or(self.presets.code.clone(), |f| f.1.clone());
        let save = self.presets.dlg == Dlg::Save; // (Add: the same ticks and name, kept as a new preset — no code)
        // (a code made: what's in it in place of the ticks — a tick would make it again —, and Change to go back to them)
        let note_s = match (&fixed, code.is_empty()) {
            (Some((_, _, about)), _) => format!("{about}."),
            (None, false) => format!("{}.", read(&code).map(|c| c.about()).unwrap_or_default()),
            (None, true) if save => SAVE_NOTE.to_string(),
            (None, true) => "Tick what to share. Only settings go in, nothing about you.".to_string(),
        };
        let note = |th: &ui::Th| txt(&note_s, 8.75, Fam::Mono, th.ink(0.55)).ls(0.02).lh(14.).wrap(inner).galley(&p);
        let mut nh = note(&th0).size().y;
        let code_h = if code.is_empty() { 0. } else { 3. * 15. + 24. + 8. + 14. + 16. };
        let ticks = code.is_empty();
        // (the ticks' rows as tall as the window has room for — 46 at most; under 40, one line each —, and in a window
        // too small even so, the note left out: Make code always on screen)
        let room = c.h - 16. - (pad + 16.8 + 10. + 14. + 10. + 16.8 + 6. + 30. + 18. + 38.8 + pad);
        let mut rh = ((room - nh) / 6.).floor().clamp(30., 46.);
        if ticks && room - nh < 6. * rh {
            (nh, rh) = (-14., ((room + 14.) / 6.).floor().clamp(30., 46.));
        }
        let groups_h = if ticks { 6. * rh + 10. + 16.8 + 6. + 30. + 18. } else { 0. };
        let bh = pad + 16.8 + 10. + nh + 14. + groups_h + code_h + 38.8 + pad;
        let (r, th) = self.dlg_box(ui, c, bw, bh);
        let (left, right) = (r.left() + pad, r.right() - pad);
        let mut y = r.top() + pad;
        let title = if save { "Add a preset".to_string() } else { fixed.as_ref().map_or("Share your settings".to_string(), |f| format!("Share \u{201c}{}\u{201d}", f.0)) };
        lbl(&title, th.a).max(inner).paint(&p, pos2(left, y + 8.4), Align2::LEFT_CENTER);
        y += 16.8 + 10.;
        if nh > 0. {
            p.galley(pos2(left, y), note(&th), th.ink(0.55));
        }
        y += nh + 14.;
        if ticks {
            let two = rh >= 40.;
            for g in 0..6 {
                let row = Rect::from_min_size(pos2(left, y), vec2(inner, rh));
                let on = self.presets.ticks[g];
                let n = self.presets.counts[g];
                let hr = ui::hit(ui, &format!("presets-tick{g}"), row, GROUPS[g].0);
                let over = ui.ctx().animate_bool_with_time(egui::Id::unique(("presets-tick-h", g)), hr.hovered(), crate::cursor::secs(0.2));
                let kk = crate::screen::css(&c.ctx, egui::Id::unique(("presets-tick-k", g)), on, 0.25, crate::island::EASE);
                if over > 0. {
                    crate::themes::look::band(&p, &th, row.expand2(vec2(10., 0.)), 12., 0.6 * over);
                }
                let cy = row.center().y;
                tick(&p, &th, Rect::from_center_size(pos2(left + 11., cy), vec2(20., 20.)), kk, over);
                // (two lines each — its name over what it holds, the count over "settings" —, or one where room is short)
                let (dy, word) = if two { (8., pos2(right, cy + 10.)) } else { (0., pos2(right - 30., cy + 1.)) };
                lbl(GROUPS[g].0, ui::mix(th.ink(0.6), th.ink, kk)).max(inner - 120.).paint(&p, pos2(left + 36., cy - dy), Align2::LEFT_CENTER);
                if two {
                    txt(ABOUT[g], 8.75, Fam::Mono, th.ink(0.45)).ls(0.02).max(inner - 120.).paint(&p, pos2(left + 36., cy + 9.), Align2::LEFT_CENTER);
                }
                txt(&n.to_string(), 15., Fam::Mono, ui::mix(th.ink(0.35), th.a, kk)).w(500.).ls(0.).paint(&p, pos2(right, cy - if two { 7. } else { 0. }), Align2::RIGHT_CENTER);
                txt(if n == 1 { "setting" } else { "settings" }, 8., Fam::Mono, th.ink(0.4)).ls(0.12).up().paint(&p, word, Align2::RIGHT_CENTER);
                if hr.clicked() {
                    out.push(Act::Tick(g));
                }
                y += rh;
            }
            y += 10.;
            lbl(if save { "Name it" } else { "Name it (optional)" }, th.ink(0.5)).paint(&p, pos2(left, y + 8.4), Align2::LEFT_CENTER);
            y += 16.8 + 6.;
            let before = self.presets.name.clone();
            self.name_field(ui, &th, Rect::from_min_size(pos2(left, y), vec2(inner, 28.)), k, "My mix");
            if self.presets.name != before {
                self.presets.code.clear(); // (named again: made again)
            }
            y += 30. + 18.;
        }
        if !code.is_empty() {
            // (the code in its box, in the app's own mono face whatever the theme — every letter as it is —, broken
            // anywhere, three lines of it, the rest cut with "…": Copy takes all of it)
            let bx = Rect::from_min_size(pos2(left, y), vec2(inner, 3. * 15. + 24.));
            if !look::piece(&p, bx, 14., Color32::TRANSPARENT, 0., 1.) {
                p.rect_filled(bx, 14., fade(th.ink, 0.05));
                p.rect_stroke(bx, 14., Stroke::new(1., fade(th.a, 0.45)), StrokeKind::Inside);
            }
            let mut job = egui::text::LayoutJob::single_section(code.clone(), egui::TextFormat { font_id: egui::FontId::new(10.5, egui::FontFamily::Proportional), color: th.ink(0.88), line_height: Some(15.), ..Default::default() });
            job.wrap = egui::text::TextWrapping { max_width: inner - 28., max_rows: 3, break_anywhere: true, overflow_character: Some('\u{2026}') };
            p.galley(pos2(left + 14., y + 12.), c.ctx.fonts_mut(|f| f.layout_job(job)), th.ink);
            y += bx.height() + 8.;
            txt("Others add it in Settings \u{203a} Presets \u{203a} Add a code", 8.75, Fam::Mono, th.ink(0.5)).ls(0.02).max(inner - 110.).paint(&p, pos2(left, y + 7.), Align2::LEFT_CENTER);
            txt(&format!("{} characters", code.chars().count()), 8., Fam::Mono, th.ink(0.4)).ls(0.12).up().paint(&p, pos2(right, y + 7.), Align2::RIGHT_CENTER);
            y += 14. + 16.;
        }
        // its buttons, from the right: Copy once it's made (else Make code), Close
        let cy = y + 19.4;
        let main = if save { "Add" } else if code.is_empty() { "Make code" } else if self.t - self.presets.copied < 2. { "Copied" } else { "Copy" };
        let mw = pill_w(&p, main);
        let live = !code.is_empty() || self.presets.ticks.iter().any(|t| *t);
        let close_w = lbl("Close", th.ink).css_width(&p);
        if link(ui, &p, "presets-close", pos2(right - mw - 22. - close_w, cy), "Close", th.ink).clicked() {
            out.push(Act::Close);
        }
        if fixed.is_none() && !code.is_empty() && link(ui, &p, "presets-change", pos2(left, cy), "Change", th.ink(0.6)).clicked() {
            out.push(Act::Change);
        }
        if pill_btn(ui, &p, &th, "presets-main", Rect::from_min_size(pos2(right - mw, y), vec2(mw, 38.8)), main, live) {
            out.push(if save { Act::Save } else if code.is_empty() { Act::Make } else { Act::Copy });
        }
    }

    fn add_dlg(&mut self, ui: &mut egui::Ui, c: &Cx, k: f32, out: &mut Vec<Act>) {
        let p = c.p.clone();
        let bw = (c.w - 32.).min(500.);
        let (pad, inner) = (26., bw - 52.);
        let note_s = "Paste a shared code: it becomes a new preset. Only settings come with it.";
        let nh = txt(note_s, 8.75, Fam::Mono, c.th.ink).ls(0.02).lh(14.).wrap(inner).galley(&p).size().y;
        let (msg, good) = match &self.presets.read {
            Some((_, Ok(code))) => (format!("{}: {}", if code.name.is_empty() { "Shared settings" } else { &code.name }, code.about()), true),
            Some((_, Err(e))) => (e.to_string(), false),
            None => ("Waiting for a code".to_string(), false),
        };
        let msg_g = |th: &ui::Th| txt(&msg, 9.5, Fam::Mono, if good { th.a } else { th.ink(if self.presets.read.is_some() { 0.7 } else { 0.35 }) }).w(if good { 500. } else { 300. }).ls(0.04).lh(15.).wrap(inner - 22.).galley(&p);
        let mh = msg_g(&c.th).size().y.max(15.);
        let box_h = 5. * 15. + 24.;
        let bh = pad + 16.8 + 10. + nh + 14. + box_h + 12. + mh + 18. + 38.8 + pad;
        let (r, th) = self.dlg_box(ui, c, bw, bh);
        let (left, right) = (r.left() + pad, r.right() - pad);
        let mut y = r.top() + pad;
        lbl("Add a code", th.a).paint(&p, pos2(left, y + 8.4), Align2::LEFT_CENTER);
        let paste_w = lbl("Paste", th.a).css_width(&p);
        if link(ui, &p, "presets-paste", pos2(right - paste_w, y + 8.4), "Paste", th.a).clicked() {
            out.push(Act::Paste); // (as Ctrl+V in the box)
        }
        y += 16.8 + 10.;
        p.galley(pos2(left, y), txt(note_s, 8.75, Fam::Mono, th.ink(0.55)).ls(0.02).lh(14.).wrap(inner).galley(&p), th.ink(0.55));
        y += nh + 14.;
        // the box: the code typed or pasted (Ctrl+V, or Paste), its words wrapped, scrolled when long
        let bx = Rect::from_min_size(pos2(left, y), vec2(inner, box_h));
        let id = egui::Id::unique("presets-text");
        let focused = c.ctx.memory(|m| m.has_focus(id));
        let lit = crate::screen::css(&c.ctx, egui::Id::unique("presets-text-lit"), focused, 0.25, crate::island::EASE);
        let glass = look::piece(&p, bx, 14., Color32::TRANSPARENT, 0., 1.);
        if !glass {
            p.rect_filled(bx, 14., fade(th.ink, 0.05));
        }
        p.rect_stroke(bx, 14., Stroke::new(1., if glass { fade(th.a, lit) } else { ui::mix(th.hair(), th.a, lit) }), StrokeKind::Inside); // (typed in: its line in the mood's colour, no glow)
        if self.presets.fresh {
            c.ctx.memory_mut(|m| m.request_focus(id));
        }
        let text_r = bx.shrink2(vec2(14., 12.));
        let text = &mut self.presets.text;
        ui.scope_builder(egui::UiBuilder::new().max_rect(text_r), |ui| {
            ui.multiply_opacity(k);
            crate::pages::field_look(ui, &th);
            egui::ScrollArea::vertical().id_salt("presets-text-scroll").max_height(text_r.height()).auto_shrink([false, false]).show(ui, |ui| {
                let font = egui::FontId::new(11., egui::FontFamily::Proportional);
                ui.add(egui::TextEdit::multiline(text).id(id).font(font.clone()).text_color(th.ink(0.9)).desired_width(text_r.width()).desired_rows(3).char_limit(32 * 1024).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).hint_text(egui::RichText::new("NF1-…").font(font).color(th.ink(0.3))));
            });
        });
        y += box_h + 12.;
        // what's in it, or why it can't be added: a dot of the mood's colour when it can
        let dot = pos2(left + 5., y + 7.5);
        if good {
            p.circle_filled(dot, 4., th.a);
        } else {
            p.circle_stroke(dot, 3.5, Stroke::new(1., th.ink(0.4)));
        }
        p.galley(pos2(left + 22., y), msg_g(&th), th.ink);
        y += mh + 18.;
        // its buttons, from the right: Add and use now, Add as a preset, Close
        let mw = pill_w(&p, "Add and use now");
        let aw = lbl("Add as a preset", th.ink).css_width(&p);
        let cw = lbl("Close", th.ink).css_width(&p);
        let cy = y + 19.4;
        if link(ui, &p, "presets-close", pos2(right - mw - 22. - aw - 22. - cw, cy), "Close", th.ink).clicked() {
            out.push(Act::Close);
        }
        let add = link(ui, &p, "presets-addas", pos2(right - mw - 22. - aw, cy), "Add as a preset", if good { th.ink } else { th.ink(0.3) });
        if add.clicked() && good {
            out.push(Act::Add(false));
        }
        if pill_btn(ui, &p, &th, "presets-addnow", Rect::from_min_size(pos2(right - mw, y), vec2(mw, 38.8)), "Add and use now", good) {
            out.push(Act::Add(true));
        }
    }

    fn list_dlg(&mut self, ui: &mut egui::Ui, c: &Cx, k: f32, out: &mut Vec<Act>) {
        let p = c.p.clone();
        let bw = (c.w - 32.).min(520.);
        let (pad, inner) = (26., bw - 52.);
        let items = self.presets.items.clone();
        const RH: f32 = 60.;
        let fixed_h = pad + 16.8 + 14. + 16. + 16.8 + 6. + 30. + 18. + 38.8 + pad;
        let most_rows = ((c.h - 16. - fixed_h) / RH).floor().max(1.);
        let list_h = if items.is_empty() { 44. } else { RH * (items.len() as f32).min(most_rows) };
        let bh = fixed_h + list_h;
        let (r, th) = self.dlg_box(ui, c, bw, bh);
        let (left, right) = (r.left() + pad, r.right() - pad);
        let mut y = r.top() + pad;
        lbl("Your presets", th.a).paint(&p, pos2(left, y + 8.4), Align2::LEFT_CENTER);
        if !items.is_empty() {
            txt(&format!("{} of {MOST}", items.len()), 8., Fam::Mono, th.ink(0.4)).ls(0.12).up().paint(&p, pos2(right, y + 8.4), Align2::RIGHT_CENTER);
        }
        y += 16.8 + 14.;
        let list = Rect::from_min_size(pos2(left - 10., y), vec2(inner + 20., list_h));
        if items.is_empty() {
            txt("None yet. Save yours below, or add a shared code.", 8.75, Fam::Mono, th.ink(0.55)).ls(0.02).lh(14.).wrap(inner).paint(&p, pos2(left, y + 4.), Align2::LEFT_TOP);
        } else {
            // (more than fit: moved by the wheel over them, a thin thumb of the mood's colour at their right)
            let content = RH * items.len() as f32;
            let most = (content - list_h).max(0.);
            if ui.rect_contains_pointer(list) {
                self.presets.scroll -= c.ctx.input(|i| i.smooth_scroll_delta.y);
            }
            self.presets.scroll = self.presets.scroll.clamp(0., most);
            let sy = self.presets.scroll;
            let pc = p.with_clip_rect(list);
            let t = self.t;
            for (i, it) in items.iter().enumerate() {
                let row = Rect::from_min_size(pos2(left, y + i as f32 * RH - sy), vec2(inner, RH));
                if !row.intersects(list) {
                    continue;
                }
                if i > 0 {
                    pc.hline(left..=right, row.top() + 0.5, Stroke::new(1., th.hair()));
                }
                let cy = row.center().y;
                let sure = self.presets.sure.is_some_and(|(k, until)| k == i && t < until);
                if sure {
                    c.ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.presets.sure.map_or(0., |s| s.1 - t))); // (back to Delete on time)
                }
                let words = ["Use", "Share", if sure { "Sure?" } else { "Delete" }];
                let ws: Vec<f32> = words.iter().map(|w| lbl(w, th.ink).css_width(&p)).collect();
                let xs: Vec<f32> = ui::from_right(&ws, right, 18.).iter().zip(&ws).map(|(r, w)| r - w).collect(); // (each one's left)
                let name_w = xs[0] - left - 18.;
                if it.before {
                    txt("To go back", 8., Fam::Mono, th.a).ls(0.12).up().paint(&pc, pos2(left, cy - 19.), Align2::LEFT_CENTER);
                }
                txt(&it.name, 15., Fam::Sans, th.ink).w(500.).max(name_w).paint(&pc, pos2(left, cy - if it.before { 3. } else { 8. }), Align2::LEFT_CENTER);
                txt(&it.about, 8.75, Fam::Mono, th.ink(0.5)).ls(0.02).max(name_w).paint(&pc, pos2(left, cy + if it.before { 14. } else { 11. }), Align2::LEFT_CENTER);
                let clip = |ui: &mut egui::Ui, id: String, x: f32, w: &str, col: Color32| {
                    let hr = link(ui, &pc, &id, pos2(x, cy), w, col);
                    hr.clicked() && ui.ctx().input(|i| i.pointer.interact_pos()).is_none_or(|at| list.contains(at))
                };
                if clip(ui, format!("presets-use{i}"), xs[0], "Use", th.a) {
                    out.push(Act::Use(i));
                }
                if clip(ui, format!("presets-share{i}"), xs[1], "Share", th.ink) {
                    out.push(Act::Share(i));
                }
                if clip(ui, format!("presets-del{i}"), xs[2], words[2], if sure { th.a } else { th.ink(0.6) }) {
                    out.push(Act::Delete(i));
                }
            }
            if most > 0. {
                let track = list_h - 8.;
                let len = (track * list_h / content).max(24.);
                p.rect_filled(Rect::from_min_size(pos2(list.right() - 3., list.top() + 4. + (track - len) * sy / most.max(1.)), vec2(3., len)), 1.5, fade(th.a, 0.45));
            }
        }
        y += list_h + 16.;
        lbl("Save my settings as a preset", th.ink(0.5)).paint(&p, pos2(left, y + 8.4), Align2::LEFT_CENTER);
        y += 16.8 + 6.;
        self.name_field(ui, &th, Rect::from_min_size(pos2(left, y), vec2(inner, 28.)), k, "Name it, or leave it to the date");
        y += 30. + 18.;
        let mw = pill_w(&p, "Save");
        let cw = lbl("Close", th.ink).css_width(&p);
        let cy = y + 19.4;
        if link(ui, &p, "presets-close", pos2(right - mw - 22. - cw, cy), "Close", th.ink).clicked() {
            out.push(Act::Close);
        }
        if pill_btn(ui, &p, &th, "presets-save", Rect::from_min_size(pos2(right - mw, y), vec2(mw, 38.8)), "Save", items.iter().filter(|i| !i.before).count() < MOST - 1) {
            out.push(Act::Save);
        }
    }
}

// a tick box: filled with the mood's colour as it's ticked (`k` 0…1, no glow), its ring brighter under the pointer
fn tick(p: &egui::Painter, th: &ui::Th, r: Rect, k: f32, over: f32) {
    if !look::piece(p, r, 6., fade(th.a, k), over, 1.) {
        p.rect_filled(r, 6., fade(th.a, k));
        p.rect_stroke(r, 6., Stroke::new(1.5, ui::mix(ui::mix(th.ink(0.3), th.ink(0.65), over), th.a, k)), StrokeKind::Inside);
    }
    if k > 0. {
        let c = r.center();
        p.add(egui::Shape::line(vec![c + vec2(-5., 0.2), c + vec2(-1.6, 3.6), c + vec2(5., -3.8)], Stroke::new(2., fade(th.bg, k))));
    }
}

// a pill's width for its words (the page's .pill: 20 of padding a side; a theme's wider: themes/look.rs)
fn pill_w(p: &egui::Painter, words: &str) -> f32 {
    lbl(words, Color32::WHITE).w(500.).css_width(p) + 40. + look::wider(B::Pill).iter().sum::<f32>()
}

// a dialog's main button (the page's .pill, glowing under the pointer; a theme's own: themes/look.rs), dimmed where it
// can't be pressed. Whether it was.
pub(crate) fn pill_btn(ui: &mut egui::Ui, p: &egui::Painter, th: &ui::Th, id: &str, r: Rect, words: &str, live: bool) -> bool {
    let hr = ui::hit(ui, id, r, words);
    let on = ui.ctx().animate_bool_with_time(egui::Id::unique((id, "h")), live && hr.hovered(), crate::cursor::secs(0.2));
    match look::button(p, th, r, B::Pill, false, on, live) {
        Some(k) => {
            k.words(p, lbl(words, th.bg).w(500.), r.center(), Align2::CENTER_CENTER);
        }
        None => {
            // (no glow round it: under the pointer its colour a little lighter)
            let lit = ui::Th { a: ui::mix(th.a, th.ink, 0.15 * on), ..*th };
            let mut pp = p.clone();
            pp.multiply_opacity(if live { 1. } else { 0.4 });
            pill(&pp, &lit, r, words);
        }
    }
    live && hr.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Code {
        Code {
            name: "My mix".into(),
            s: vec![("Theme", "Spider".into()), ("Mood", "Custom".into()), ("Lyrics animation", "NFF".into()), (crate::paused::SCREEN, "Your words".into()), ("Island look", "Edge".into()), ("Island background", "Colour".into()), ("360 sound", "Orbit".into()), ("Skip back / forward", "15".into())],
            colours: Some([0xffffff, 0xff4a1c, 0x112233]),
            island: Some(0xabcdef),
            eq: Some((true, "Rock".into(), [5., 4., 2., 0., -1., 0., 1., 3., 4., 4.])),
            words: Some("Back soon".into()),
            rim: Some([0x00ff88, 0x8800ff]),
            layout: None,
            word: None,
            tune: None,
            rgb: vec![],
            whole: None,
            skipped: 0,
        }
    }

    // (raw-deflated compact JSON in base64url, as a code is made — whatever it holds)
    fn pack(j: &Value) -> String {
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(j.to_string().as_bytes()).unwrap();
        format!("NF1-{}", B64.encode(z.finish().unwrap()))
    }

    // the equalizer's preset: the app's, Custom, or a name of your own goes along; one with hidden letters or too long, never
    #[test]
    fn an_own_equalizer_presets_name_goes_along() {
        let eq = |p: &str| read(&pack(&json!({ "v": 1, "n": "x", "s": {}, "x": { "eq": { "on": true, "preset": p, "g": [6, 0, 0, 0, 0, 0, 0, 0, 0, 0] } } }))).ok().and_then(|c| c.eq).map(|e| e.1);
        assert_eq!(eq("Late night"), Some("Late night".into()));
        assert_eq!(eq("Rock"), Some("Rock".into()));
        assert_eq!(eq("Custom"), Some("Custom".into()));
        assert_eq!(eq("\u{202e}x"), None);
        assert_eq!(eq(" "), None);
        assert_eq!(eq(&"a".repeat(41)), None);
    }

    // Extreme Mixed looks with all but one ticked (some 600 characters) goes along and back; a choice that long elsewhere,
    // never
    #[test]
    fn mixed_looks_all_but_one_go_along() {
        let most = crate::extreme::LOOKS_ALL.replacen("Slam | ", "", 1);
        assert!(most.len() > 300);
        let c = read(&pack(&json!({ "v": 1, "n": "x", "s": { crate::extreme::K_LOOKS: most, "Theme": "a".repeat(301) } }))).unwrap();
        assert_eq!(c.s.iter().find(|x| x.0 == crate::extreme::K_LOOKS).map(|x| x.1.as_str()), Some(most.as_str()));
        assert!(!c.s.iter().any(|x| x.0 == "Theme"));
        assert_eq!(c.skipped, 1);
    }

    // a code from before Soul II was Soul (22 Dec) opens it and its mood; the lyrics animation called Soul is NFF
    #[test]
    fn a_code_with_soul_ii_opens_soul() {
        let c = read(&pack(&json!({"v": 1, "s": {"Background": "Soul II", "Mood": "Soul II", "Lyrics animation": "Soul"}}))).unwrap();
        let get = |l: &str| c.s.iter().find(|x| x.0 == l).map(|x| x.1.as_str());
        assert_eq!((get("Background"), get("Mood"), get("Lyrics animation")), (Some("Soul"), Some("Soul"), Some("NFF")));
        assert_eq!(crate::settings::bg_named("Soul"), Some("Soul"));
    }

    // a code made and read again gives the same settings, wrapped by a chat app or not
    #[test]
    fn a_code_reads_back_the_same() {
        let c = sample();
        let code = make(&c);
        assert!(code.starts_with("NF1-") && code[4..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'), "{code}");
        assert_eq!(read(&code), Ok(c.clone()));
        let wrapped: String = code.chars().enumerate().flat_map(|(i, ch)| if i % 40 == 39 { vec![ch, '\n', ' '] } else { vec![ch] }).collect();
        assert_eq!(read(&format!("  {wrapped}\r\n")), Ok(c.clone()));
        // the Audio profile's moved values go along with it; unknown keys and non-numbers dropped
        let t = Code { s: vec![("Audio profile", "Gaming".into())], tune: Some(json!({ "level": -4.0, "eq0": -8.0 })), ..sample() };
        assert_eq!(read(&make(&t)), Ok(t.clone()));
        let j = json!({ "v": 1, "s": { "Audio profile": "Gaming" }, "x": { "tune": { "level": -4.0, "nope": 1, "width": "wide" } } });
        assert_eq!(read(&pack(&j)).map(|c| c.tune), Ok(Some(json!({ "level": -4.0 }))));
        assert_eq!(c.count(), 13);
        assert_eq!(c.about(), "13 settings — Theme and look, Mood and background, Song page and lyrics, Island, Sound, Playback");
    }

    // wrong, cut, oversized, a zip bomb, a newer version: each refused, with its reason, never a panic
    #[test]
    fn bad_codes_are_refused_cleanly() {
        let code = make(&sample());
        assert_eq!(read("hello there"), Err(NOT));
        assert_eq!(read(""), Err(NOT));
        assert_eq!(read("NF1-"), Err(NOT));
        assert_eq!(read("NF1-!!!!"), Err(NOT));
        assert_eq!(read(&code[..code.len() / 2]), Err(NOT), "cut short");
        assert_eq!(read(&code.replace("NF1-", "NF2-")), Err(NEWER));
        assert_eq!(read(&pack(&json!({ "v": 3, "n": "", "s": {} }))), Err(NEWER));
        assert_eq!(read(&pack(&json!({ "v": 0, "s": {} }))), Err(NOT));
        assert_eq!(read(&pack(&json!([1, 2, 3]))), Err(NOT));
        assert!(read(&format!("NF1-{}", "A".repeat(40_000))).is_err(), "over 32 KB");
        // (a tiny code that unpacks to 10 MB: stopped at 64 KB)
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(format!("{{\"v\":1,\"n\":\"{}\"}}", " ".repeat(10 << 20)).as_bytes()).unwrap();
        let bomb = format!("NF1-{}", B64.encode(z.finish().unwrap()));
        assert!(bomb.len() < 32 * 1024);
        assert_eq!(read(&bomb), Err("That code holds too much to be a NetherFlow settings code"));
        let many: Map<String, Value> = (0..401).map(|i| (format!("r{i}"), json!("x"))).collect();
        assert_eq!(read(&pack(&json!({ "v": 1, "s": many }))), Err("That code holds too many settings"));
        assert_eq!(read(&pack(&json!({ "v": 1, "s": { "Privacy": "Count me once" } }))), Err(EMPTY));
        // (a page's way back holding only what its reset wrote itself reads; a code with none, from anyone else, doesn't)
        let keep: Map<String, Value> = [("netherflow.k.setpanel.list".to_string(), json!("One long list"))].into_iter().collect();
        let empty = make(&Code::default());
        assert!(read_item(&empty, Some(&keep)).is_some_and(|c| c.count() == 0) && read_item(&empty, None).is_none() && read_item(&empty, Some(&Map::new())).is_none());
    }

    // rows that aren't shareable, values that aren't short strings and special values not exactly right: dropped and
    // counted; a name cleaned and cut; a value not among a row's choices never fits it
    #[test]
    fn what_isnt_allowed_is_dropped() {
        let j = json!({
            "v": 1,
            "n": "  A\u{7}\nname that goes on far longer than forty characters  ",
            "s": { "Theme": "Ops", "Privacy": "Count me once", "Sync": "Set up", "Interface size": "150%", "Island position": "Move it", "Lyrics size": "x".repeat(301), "Autoplay": 5, "Smooth mix": "On" },
            "x": { "colours": ["#fff", "#000000", "#123456"], "island": "red", "eq": { "on": true, "preset": "Rock", "g": [99, -99, 0, 0, 0, 0, 0, 0, 0, 0] }, "words": "\u{1b}[31m \u{202e}hi ", "rim": ["#00ff88"], "file": "C:/x" }
        });
        let c = read(&pack(&j)).unwrap();
        assert_eq!(c.s, vec![("Theme", "Ops".to_string()), ("Smooth mix", "On".to_string())]);
        assert_eq!(c.name, "Aname that goes on far longer than forty");
        assert_eq!(c.colours, None);
        assert_eq!(c.island, None);
        assert_eq!(c.eq, Some((true, "Rock".into(), [12., -12., 0., 0., 0., 0., 0., 0., 0., 0.])), "gains held to the app's range");
        assert_eq!(c.words.as_deref(), Some("[31m hi"));
        assert_eq!(c.rim, None);
        assert_eq!(c.skipped, 4 + 2 + 4, "four rows not shareable, two bad values, colours, island, rim and an unknown special");
        let row = |kind| Row { label: "Island background", kind, cur: String::new(), note: String::new(), live: true, soon: vec![] };
        assert!(fits(&row(Kind::Seg(&["Black", "Colour", "Picture"])), "Colour"));
        assert!(!fits(&row(Kind::Seg(&["Black", "Colour", "Picture"])), "Picture"), "your own pictures never come from a code");
        assert!(!fits(&row(Kind::Seg(&["Black", "Colour"])), "Purple"));
        assert!(fits(&row(Kind::Step(1, 60, " s")), "15") && !fits(&row(Kind::Step(1, 60, " s")), "61") && !fits(&row(Kind::Step(1, 60, " s")), "1e9"));
        assert!(!fits(&row(Kind::Pill("Go")), ""));
        for never in ["Privacy", "Update", "Sync", "Discord status", "Hey NetherFlow", "Voice pack", "AI karaoke", "Instant start", "Kept song starts", "Download music videos", "Liked songs offline", "Imported playlists", "Your other NetherFlow", "Island picture", "Island video", "Interface size", "Settings", "Island position", "Drive mode", "Play on", "Drift off", "Wake up", crate::extreme::mv::LINK, crate::paused::YOURS, "Your pictures"] {
            assert!(shareable(never).is_none(), "{never} is never shared");
        }
    }

    // the song page's Design layout and Soul's word come back as they went; bad ones are dropped and counted
    #[test]
    fn a_design_and_a_word_go_along() {
        let design = json!({ "win": [1280., 800.], "Song": [0, 0.04, -68., 1.2, 0., 0., false], "Lyrics": [1, 0.5, 0.45, 1., 0.9, 0.7, false], "Time": [2, 0.96, -36., 1., 0., 0., true] });
        let mut c = sample();
        c.s.insert(3, (crate::place::ROW, "Design".into())); // (after Lyrics animation, as GROUPS has it)
        (c.layout, c.word) = (Some(design.clone()), Some("glow".into()));
        assert_eq!(read(&make(&c)), Ok(c.clone()));
        assert_eq!(c.count(), 16);
        let p = plan(&c);
        assert!(p.contains(&Step::Word("glow")) && p.contains(&Step::Row(2, crate::place::ROW, "Design")));
        // (none: the picture's own word, as "Before …" gives it back)
        c.word = Some(String::new());
        assert_eq!(read(&make(&c)).unwrap().word.as_deref(), Some(""));
        let bad = |x: Value| read(&pack(&json!({ "v": 1, "s": { "Layout": "Design", "Smooth mix": "On" }, "x": x }))).unwrap();
        let b = bad(json!({ "layout": { "win": [1280, 800], "Song": [0, 0.04, 1e300, 1.2, 0, 0, false], "Lyrics": [1, 0.5, 0.45, 99, 0.9, 0.7, false], "Nope": [1, 0.5, 0.5, 1, 0, 0, false], "Time": [2, 0.96, -36., 1., 0., 0., true] }, "word": "x".repeat(10_000) }));
        assert_eq!((b.layout.as_ref().map(|l| l.as_object().unwrap().len()), b.word.as_deref(), b.skipped), (Some(2), None, 4), "a huge number, too large, an unknown part, 10 000 letters");
        let b = bad(json!({ "layout": { "win": [1280, 800], "Song": ["NaN", 0.04, -68., 1.2, 0, 0, false] }, "word": "two words" }));
        assert_eq!((b.layout, b.word, b.skipped), (None, None, 2));
        assert_eq!(bad(json!({ "word": " \u{202e}glow\u{7} " })).word.as_deref(), Some("glow"), "trimmed, the invisible and control characters gone");
        assert_eq!(bad(json!({ "word": "\u{3164}\u{ad}\u{200d}" })).word.as_deref(), Some(""), "only blank fillers: none (the picture's own word)");
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        assert_eq!(bad(json!({ "word": family })).word.as_deref(), Some(family), "the joiners inside an emoji kept");
        // (a layout without Layout's own Design: nothing puts it in force)
        let j = json!({ "v": 1, "s": { "Smooth mix": "On" }, "x": { "layout": design } });
        let b = read(&pack(&j)).unwrap();
        assert_eq!((b.layout, b.skipped), (None, 1));
    }

    // Theme first, then the groups in order, each special value where its rows need it
    #[test]
    fn theme_goes_first() {
        let mut c = sample();
        c.s.reverse();
        let c = read(&make(&c)).unwrap();
        let p = plan(&c);
        assert_eq!(p[0], Step::Row(0, "Theme", "Spider"));
        let at = |s: &Step| p.iter().position(|x| x == s).unwrap();
        assert!(at(&Step::Row(1, "Mood", "Custom")) < at(&Step::Colours([0xffffff, 0xff4a1c, 0x112233])));
        assert!(at(&Step::Words("Back soon")) < at(&Step::Row(2, crate::paused::SCREEN, "Your words")));
        assert!(at(&Step::Rim([0x00ff88, 0x8800ff])) < at(&Step::Row(3, "Island look", "Edge")));
        assert!(at(&Step::Island(0xabcdef)) < at(&Step::Row(3, "Island background", "Colour")));
        assert!(at(&Step::Eq) < at(&Step::Row(4, "360 sound", "Orbit")));
        let rows: Vec<&str> = GROUPS.iter().flat_map(|g| g.1.iter().copied()).collect();
        assert!(rows.iter().all(|l| rows.iter().filter(|x| *x == l).count() == 1), "no row in two groups");
    }
}
