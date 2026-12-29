// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The equalizer and the sound's tools: the panel under the header's Equalizer button, as the page's own (index.html's
// #eqPanel: drawEq, renderLoud, renderHp) — ten bands an octave apart on a curve that's dragged, On / Off, the presets,
// By style (the preset that suits the song's genre, and what's set by hand kept for that song), then the rows under it.
// Every choice kept under the page's own name for it, and told to the sound engine (its eq, range and fx: see route) as
// the app starts and whenever it changes.
use crate::model::Track;
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{gfx, App, Panel};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};

/// The bands' names under the curve (32 Hz to 16 kHz, an octave apart: the engine's FREQS).
pub(crate) const LABELS: [&str; 10] = ["32", "64", "125", "250", "500", "1K", "2K", "4K", "8K", "16K"];

/// The presets, in the page's order (its EQ.presets): each band's gain in dB.
pub const PRESETS: [(&str, [f32; 10]); 13] = [
    ("Flat", [0., 0., 0., 0., 0., 0., 0., 0., 0., 0.]),
    ("Bass boost", [7., 6., 4., 2., 0., 0., 0., 0., 0., 0.]),
    ("Vocal", [-2., -2., -1., 1., 3., 4., 4., 2., 0., -1.]),
    ("Pop", [-1., 0., 1., 3., 3., 2., 0., -1., 0., 1.]),
    ("Rock", [5., 4., 2., 0., -1., 0., 1., 3., 4., 4.]),
    ("Hip-hop", [6., 5., 3., 1., 0., -1., 0., 1., 2., 2.]),
    ("Electronic", [6., 5., 2., 0., -1., -1., 0., 2., 4., 5.]),
    ("Acoustic", [3., 3., 2., 1., 1., 2., 2., 3., 3., 2.]),
    ("Jazz", [3., 2., 1., 2., 2., 1., 0., 1., 2., 3.]),
    ("Classical", [4., 3., 2., 1., 0., 0., 0., 1., 2., 3.]),
    ("Treble boost", [0., 0., 0., 0., 0., 1., 2., 4., 5., 6.]),
    ("Loudness", [6., 4., 2., 0., -1., -1., 0., 2., 4., 6.]),
    ("Night", [2., 1., 1., 0., 0., -1., -2., -3., -4., -5.]),
];

/// The presets' names, in their order: Customize's Built-in presets (knobs/sound.rs) ticks the ones the panel shows —
/// all of them today (ALL_SHOWN).
pub(crate) const NAMES: [&str; PRESETS.len()] = {
    let mut n = [""; PRESETS.len()];
    let mut i = 0;
    while i < n.len() {
        n[i] = PRESETS[i].0;
        i += 1;
    }
    n
};
pub(crate) const ALL_SHOWN: &str = "Flat | Bass boost | Vocal | Pop | Rock | Hip-hop | Electronic | Acoustic | Jazz | Classical | Treble boost | Loudness | Night";

/// Its pages, as Customize's Sound page order names them (the rows' own: "Sound", or "Sound 1", "Sound 2"…).
pub(crate) const PAGES: [&str; 3] = ["Presets and bands", "Headphones", "Sound"];

/// How the curve is drawn, as Customize's Sound page has it (knobs/sound.rs) — nothing picked: today's look.
#[derive(Debug, PartialEq)]
pub(crate) struct Curve {
    pub col: Color32,      // (the curve, its glow, its shade, its points and their values: the mood's highlight)
    pub glow: bool,        // (its soft glow)
    pub straight: bool,    // (straight from point to point, not the smooth curve)
    pub shade: f32,        // (the shade under it at its highest: 35 %)
    pub point: (f32, f32), // (a point's size in the graph's units, and how much bigger under the pointer: 8 and 3)
    pub values: u8,        // (each point's dB over it: 2 shown, 1 only the pointed one's, 0 none)
    pub tall: f32,         // (the graph's height: 1, or half as tall again)
}

impl Curve {
    /// From the knobs' values (`knob`: one by its name), your own colour as `yours`.
    pub(crate) fn of(knob: impl Fn(&str) -> String, th: &ui::Th, yours: Option<u32>) -> Self {
        Self {
            col: match knob("Curve colour").as_str() {
                "Secondary" => th.b,
                "Ink" => th.ink,
                "Yours" => yours.map_or(th.a, ui::rgb),
                _ => th.a,
            },
            glow: knob("Curve look") != "Plain line",
            straight: knob("Curve shape") == "Straight",
            shade: match knob("Shade under the curve").as_str() {
                "Off" => 0.,
                "60 %" => 0.6,
                _ => 0.35,
            },
            point: match knob("Curve points").as_str() {
                "Small" => (5., 2.),
                "Big" => (11., 4.),
                _ => (8., 3.),
            },
            values: match knob("Values over points").as_str() {
                "Hidden" => 0,
                "When pointed" => 1,
                _ => 2,
            },
            tall: if knob("Graph height") == "Tall" { 1.5 } else { 1. },
        }
    }

    /// As the tests' log says it.
    fn line(&self) -> String {
        let c = self.col;
        format!("glow {} | straight {} | shade {} | point {} | values {} | tall {} | colour #{:02x}{:02x}{:02x}", self.glow, self.straight, self.shade, self.point.0, self.values, self.tall, c.r(), c.g(), c.b())
    }
}

/// Your own presets (the user's: "make it so that users can make their own presets so add an option call add"): each
/// its name and its ten bands, kept in the order made.
const MINE: &str = "netherflow.eqmine";

/// The rows under the curve (the page's renderLoud, as a computer has them): each its name, its choices, its note — the
/// page's own words.
pub(crate) const ROWS: &[(&str, &[&str], &str)] = &[
    ("By style", &["Off", "On"], "Picks a preset for each song's style (rap, jazz, rock…)."),
    ("Quality", &["Best", "Normal", "Data saver"], "Best: up to 160 kbps | Normal: 70 | Data saver: 50. Saved songs: Best."),
    ("Loudness", &["Original", "Levelled"], "Original: as each song was made. Levelled: all about as loud."),
    ("360 sound", &["Off", "Orbit", "Wander", "Comet", "Ping-pong", "Around", "Wide", "Hall"], "On headphones: the song all around you. Orbit: the 8D sound."),
    ("Singer close", &["Off", "In front", "At your ear"], "On headphones: the voice close, the music wide."),
    ("Feel the bass", &["Off", "Light", "Strong"], "A connected game controller rumbles with the kick."),
    ("Crossfeed", &["Off", "Light", "Strong"], "On headphones: like speakers, easier on long listens."),
    ("Clarity", &["Off", "On"], "Brings back the airy top end streaming squeezes out."),
    ("Loudness at low volume", &["Off", "On"], "Turns bass and treble up as you turn the volume down."),
    ("Night mode", &["Off", "On"], "Loud parts down, quiet parts up: for late nights and trains."),
    ("Dream mode", &["Off", "Dream", "Sped up"], "Dream: slowed + reverb. Sped up: a little faster and higher."),
    ("Drift off", &["Off", "15 min", "30 min", "45 min", "60 min", "90 min", "End of song", "Your own"], "A sleep timer: the music slowly fades out, then pauses."),
    ("Wake up", &["Off", "05:00", "06:00", "06:30", "07:00", "07:30", "08:00", "09:00", "10:00", "Your own"], "At this time, your last song fades in. The app must be open."),
    ("Audio profile", &["Off", "Gaming", "Sleeping", "Focus", "Work"], "Sound tuned for gaming, sleep, focus or work."),
];

/// A phone's own music volume, dB (0 at its top; Kotlin tells it: Phone.kt) — Loudness at low volume follows it too.
pub static SYS_DB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Drift off's and Wake up's own: its − and + under the choices (mood.rs).
const OWN_H: f32 = 52.;

/// The sound's tools, as the page keeps them together (netherflow.tools): each its own name there, and its row's.
const TOOLS: [(&str, &str); 6] = [("cross", "Crossfeed"), ("clarity", "Clarity"), ("lowvol", "Loudness at low volume"), ("night", "Night mode"), ("near", "Singer close"), ("bass", "Feel the bass")];

/// The Audio profile's sliders' act: a knob's key and its value (tests: set:Profile tune=level=-4). Each profile's moved
/// values kept in netherflow.profile.<its name> (none: its own, the engine's built-in ones — mood.rs's knobs()).
pub const TUNE: &str = "Profile tune";

/// Where each row's choice is kept (the page's keys; the tools' in netherflow.tools).
pub(crate) fn key(label: &str) -> &'static str {
    match label {
        "By style" => "netherflow.eqauto",
        "Quality" => "netherflow.quality",
        "Loudness" => "netherflow.loud",
        "360 sound" => "netherflow.space",
        "Dream mode" => "netherflow.dream",
        "Audio profile" => "netherflow.profile",
        _ => "netherflow.tools",
    }
}

/// An output's name without the driver's part in brackets at its end ("Speakers (Realtek(R) Audio)": "Speakers").
pub fn short(name: &str) -> String {
    let t = name.trim();
    let mut depth = 0;
    if t.ends_with(')') {
        for (i, c) in t.char_indices().rev() {
            depth += match c {
                ')' => 1,
                '(' => -1,
                _ => 0,
            };
            if depth == 0 {
                let s = t[..i].trim_end();
                return if s.is_empty() { "Speakers".into() } else { s.into() };
            }
        }
    }
    if t.is_empty() { "Speakers".into() } else { t.into() }
}

// ---------- the headphones' correction (the page's renderHp): AutoEq's (MIT, Jaakko Pasanen) — its index when the list
// is opened, then the one chosen (a preamp and up to 12 filters), kept on this device so it works offline ----------

const AUTOEQ: &str = "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/";

/// Whose measurement of a model is kept when there are several (AutoEq's own order of trust).
const HP_BY: [&str; 6] = ["oratory1990", "crinacle", "Rtings", "Innerfidelity", "Super Review", "Headphone.com Legacy"];

/// A model in AutoEq's index: its name, its folder there (as the index has it: already escaped), whose measurement.
pub type Model = (String, String, String);

/// The index ("- [Sennheiser HD 650](./oratory1990/over-ear/Sennheiser%20HD%20650) by oratory1990"): one of each
/// model, the most trusted measurement of it, in the index's order.
pub fn parse_index(t: &str) -> Vec<Model> {
    let rank = |by: &str| HP_BY.iter().position(|b| by.starts_with(b)).unwrap_or(HP_BY.len());
    let (mut out, mut at): (Vec<Model>, std::collections::HashMap<String, usize>) = Default::default();
    for line in t.lines() {
        let Some((name, rest)) = line.strip_prefix("- [").and_then(|r| r.split_once("](./")) else { continue };
        let Some((path, by)) = rest.split_once(") by ") else { continue };
        let m = (name.to_string(), path.to_string(), by.trim_end().to_string());
        match at.get(&name.to_lowercase()) {
            Some(&i) if rank(&m.2) < rank(&out[i].2) => out[i] = m,
            Some(_) => {}
            None => {
                at.insert(name.to_lowercase(), out.len());
                out.push(m);
            }
        }
    }
    out
}

/// A ParametricEQ.txt ("Preamp: -6.0 dB", then "Filter 1: ON PK Fc 105 Hz Gain 2.6 dB Q 0.70"; PK, LSC, HSC): its
/// preamp (−20…0) and its filters as the engine takes them, [kind, Hz, dB, Q] — twelve at most, none out of bounds.
pub fn parse_hp(t: &str) -> (f64, Vec<(String, f64, f64, f64)>) {
    let num = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<f64>().ok();
    let (mut pre, mut fs) = (None, Vec::new());
    for line in t.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        let low: Vec<String> = w.iter().map(|x| x.to_ascii_lowercase()).collect();
        let after = |k: &str| low.iter().position(|x| x == k).and_then(|i| w.get(i + 1)).and_then(|x| num(x));
        if low.first().is_some_and(|x| x == "preamp:") {
            pre = pre.or(w.get(1).and_then(|x| num(x)));
            continue;
        }
        let Some(on) = low.iter().position(|x| x == "on").filter(|_| low.first().is_some_and(|x| x.starts_with("filter"))) else { continue };
        let kind = match low.get(on + 1).map(String::as_str) {
            Some("pk" | "peq") => "peaking",
            Some("lsc" | "ls") => "lowshelf",
            Some("hsc" | "hs") => "highshelf",
            _ => continue,
        };
        if let (Some(f), Some(g), Some(q)) = (after("fc"), after("gain"), after("q")) {
            if (10. ..=22000.).contains(&f) && g.abs() <= 20. && q > 0. && q <= 20. && fs.len() < 12 {
                fs.push((kind.to_string(), f, g, q));
            }
        }
    }
    (pre.unwrap_or(0f64).clamp(-20., 0.), fs)
}

/// The models whose name has every word typed (a word of the name starting with each): the ones it starts with first,
/// then the shorter; 40 at most (the page's hpFind).
pub fn hp_find(list: &[Model], q: &str) -> Vec<Model> {
    let want = crate::search::words(q);
    if want.is_empty() {
        return Vec::new();
    }
    let ql = q.trim().to_lowercase();
    let mut out: Vec<&Model> = list.iter().filter(|h| { let n = crate::search::words(&h.0); want.iter().all(|x| n.iter().any(|y| y.starts_with(x.as_str()))) }).collect();
    out.sort_by_key(|h| (!h.0.to_lowercase().starts_with(&ql), h.0.chars().count()));
    out.into_iter().take(40).cloned().collect()
}

/// A browser's biquad (Web Audio's, at 48 kHz, as the page works the curve out): its gain in dB at f. The shelves at
/// slope 1, as a browser's are (they don't use Q).
pub fn biquad_db(kind: &str, f0: f64, g: f64, q: f64, f: f64) -> f64 {
    let a = 10f64.powf(g / 40.);
    let (s, c) = (2. * std::f64::consts::PI * f0 / 48000.).sin_cos();
    let k = s * std::f64::consts::SQRT_2 * a.sqrt(); // (2 · αS · √A, αS at slope 1)
    let [b0, b1, b2, a0, a1, a2] = match kind {
        "lowshelf" => [a * ((a + 1.) - (a - 1.) * c + k), 2. * a * ((a - 1.) - (a + 1.) * c), a * ((a + 1.) - (a - 1.) * c - k), (a + 1.) + (a - 1.) * c + k, -2. * ((a - 1.) + (a + 1.) * c), (a + 1.) + (a - 1.) * c - k],
        "highshelf" => [a * ((a + 1.) + (a - 1.) * c + k), -2. * a * ((a - 1.) + (a + 1.) * c), a * ((a + 1.) + (a - 1.) * c - k), (a + 1.) - (a - 1.) * c + k, 2. * ((a - 1.) - (a + 1.) * c), (a + 1.) - (a - 1.) * c - k],
        _ => {
            let al = s / (2. * q);
            [1. + al * a, -2. * c, 1. - al * a, 1. + al / a, -2. * c, 1. - al / a]
        }
    };
    let w = 2. * std::f64::consts::PI * f / 48000.;
    let m = |x0: f64, x1: f64, x2: f64| (x0 + x1 * w.cos() + x2 * (2. * w).cos()).hypot(x1 * w.sin() + x2 * (2. * w).sin());
    20. * (m(b0, b1, b2) / m(a0, a1, a2)).max(1e-6).log10()
}

/// The correction's curve on the graph (in its units): what it does from 20 Hz to 20 kHz, each frequency placed between
/// the bands' own (the page's hpCurveNow, its places past 16 kHz as the page works them out).
pub fn hp_curve(pre: f64, filters: &[(String, f64, f64, f64)]) -> Vec<Pos2> {
    const F: [f64; 10] = [32., 64., 125., 250., 500., 1000., 2000., 4000., 8000., 16000.];
    (0..120)
        .map(|k| {
            let f = 20. * 1000f64.powf(k as f64 / 119.);
            let db = pre + filters.iter().map(|(t, f0, g, q)| biquad_db(t, *f0, *g, *q, f)).sum::<f64>();
            let i = F.iter().position(|&v| v >= f).filter(|&i| i > 0).unwrap_or(1);
            let (x0, x1) = (eqx(i - 1) as f64, eqx(i) as f64);
            let x = x0 + (x1 - x0) * (f.ln() - F[i - 1].ln()) / (F[i].ln() - F[i - 1].ln());
            pos2(x.clamp(0., 600.) as f32, eqy(db as f32).clamp(4., 186.))
        })
        .collect()
}

// a number as the page writes it (toLocaleString: 8,123)
pub(crate) fn grouped(n: usize) -> String {
    let s = n.to_string();
    s.chars().enumerate().flat_map(|(i, c)| (i > 0 && (s.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}

// the page's star (.hp-star), drawn round and filled when it's starred
pub(crate) static STAR: crate::icons::Icon = crate::icons::Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[crate::icons::P::S("M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z")] };
pub(crate) static STARRED: crate::icons::Icon = crate::icons::Icon {
    w: 24.,
    h: 24.,
    sw: 1.7,
    round: true,
    parts: &[crate::icons::P::F("M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z"), crate::icons::P::S("M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z")],
};

// ---------- the curve: the page's own sums, in the graph's own units (600 across, 210 down) ----------

/// A band's place across (the page's EQX).
pub fn eqx(i: usize) -> f32 {
    (44. + i as f32 * 512. / 9. + 0.5).floor()
}

/// A gain's height: 0 dB in the middle (95), +12 at 20, −12 at 170 (EQY).
pub fn eqy(g: f32) -> f32 {
    95. - g * 6.25
}

/// A height's gain, in half dBs, ±12 at most (EQG; rounded as the page rounds: halves up).
pub fn eqg(y: f32) -> f32 {
    (((95. - y) / 6.25 * 2. + 0.5).floor() / 2.).clamp(-12., 12.)
}

/// The band whose column a place across is in: the nearest one.
pub fn band_at(x: f32) -> usize {
    ((x - eqx(0)) / (eqx(1) - eqx(0)) + 0.5).floor().clamp(0., 9.) as usize
}

/// The curve through the bands, out to the graph's edges at the end bands' heights (the page's smoothPath: Catmull-Rom
/// as cubic Béziers), as points along it, n to each piece.
pub fn curve(g: &[f32; 10], n: usize) -> Vec<Pos2> {
    let mut pts = vec![pos2(0., eqy(g[0]))];
    pts.extend((0..10).map(|i| pos2(eqx(i), eqy(g[i]))));
    pts.push(pos2(600., eqy(g[9])));
    let mut out = vec![pts[0]];
    for i in 0..pts.len() - 1 {
        let (p0, p1, p2) = (pts[i.saturating_sub(1)], pts[i], pts[i + 1]);
        let p3 = *pts.get(i + 2).unwrap_or(&p2);
        let (c1, c2) = (p1 + (p2 - p0) / 6., p2 - (p3 - p1) / 6.);
        for s in 1..=n {
            let t = s as f32 / n as f32;
            let u = 1. - t;
            out.push((p1.to_vec2() * u * u * u + c1.to_vec2() * 3. * u * u * t + c2.to_vec2() * 3. * u * t * t + p2.to_vec2() * t * t * t).to_pos2());
        }
    }
    out
}

/// The bands joined by straight lines, out to the graph's edges at the end bands' heights (Curve shape's Straight).
pub fn straight(g: &[f32; 10]) -> Vec<Pos2> {
    std::iter::once(pos2(0., eqy(g[0]))).chain((0..10).map(|i| pos2(eqx(i), eqy(g[i])))).chain([pos2(600., eqy(g[9]))]).collect()
}

/// The preset for a song's style (the page's STYLE_EQ, in its order: the first that matches), from the catalogue's genre
/// for it; "" for none. (And Apple's own names for the styles the page's list missed: Afrobeats with Hip-hop, India's
/// film and regional music with Bollywood's Pop, devotional songs with Vocal.)
pub fn style_preset(genre: &str) -> &'static str {
    let g = genre.to_lowercase();
    let any = |ws: &[&str]| ws.iter().any(|w| g.contains(w));
    // ("rap" ending a word: "Hip-Hop/Rap", not "Rapture"; "drum and bass" with its spaces or not, "&", "n" or "and")
    let rap = g.match_indices("rap").any(|(i, _)| g[i + 3..].chars().next().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_')));
    let dnb = ["&", "n", "and"].iter().any(|s| ["", " "].iter().any(|a| ["", " "].iter().any(|b| g.contains(&format!("drum{a}{s}{b}bass")))));
    if rap || any(&["hiphop", "hip-hop", "trap", "drill", "grime", "afrobeat", "afro-beat"]) {
        "Hip-hop"
    } else if any(&["jazz", "blues", "swing", "bossa"]) {
        "Jazz"
    } else if any(&["r&b", "soul", "gospel", "vocal", "a cappella", "devotional"]) {
        "Vocal"
    } else if dnb || any(&["electro", "dance", "house", "techno", "trance", "edm", "dubstep", "disco"]) {
        "Electronic"
    } else if any(&["classical", "opera", "orchestr"]) {
        "Classical"
    } else if any(&["metal", "rock", "punk", "grunge", "alternative"]) {
        "Rock"
    } else if any(&["acoustic", "folk", "country", "singer"]) {
        "Acoustic"
    } else if any(&["pop", "latin", "reggaeton", "bollywood", "indian", "tamil", "telugu", "punjabi", "kannada", "malayalam", "bengali", "marathi", "bhojpuri"]) {
        "Pop"
    } else {
        ""
    }
}

/// By style: what was set by hand while a song played, kept for it — each numbered past the rest as it's set, so past
/// 300 the oldest goes (kept, they come back in their names' order, not their age; the page's, with no number, are older
/// than any).
fn keep_song(songs: &mut serde_json::Map<String, Value>, id: &str, mut v: Value) {
    v["n"] = json!(songs.values().filter_map(|x| x["n"].as_u64()).max().unwrap_or(0) + 1);
    songs.insert(id.to_string(), v);
    while songs.len() > 300 {
        let old = songs.iter().min_by_key(|x| x.1["n"].as_u64().unwrap_or(0)).map(|x| x.0.clone()).unwrap_or_default();
        songs.remove(&old);
    }
}

/// A band's name as the search reads it: its label and its frequency in words ("1K 1 kHz").
pub(crate) fn band_name(i: usize) -> String {
    let l = LABELS[i];
    format!("{l} {}", l.strip_suffix('K').map_or(format!("{l} Hz"), |n| format!("{n} kHz")))
}

// CSS's cubic-bezier(x1, y1, x2, y2) at t: where along the curve t is (found by halving), then its height
fn bez(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let b = |s: f32, a: f32, c: f32| 3. * (1. - s) * (1. - s) * s * a + 3. * (1. - s) * s * s * c + s * s * s;
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..20 {
        let m = (lo + hi) / 2.;
        if b(m, x1, x2) < t {
            lo = m;
        } else {
            hi = m;
        }
    }
    b((lo + hi) / 2., y1, y2)
}

// a gain as the page keeps it: a whole number as one (5, not 5.0)
fn num(x: f32) -> Value {
    if x.fract() == 0. { json!(x as i64) } else { json!(x) }
}

// where some words' baseline is, from their galley's top (an SVG's text is placed by its baseline)
fn base(g: &egui::Galley) -> f32 {
    g.rows.first().map_or(g.size().y * 0.8, |r| r.pos.y + r.glyphs.first().map_or(r.size.y * 0.8, |gl| gl.pos.y))
}

/// What a press of this part's does: Act::Eq(..) in a screen's `acts`, done in eq_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Open,                      // (the panel, opened or closed: the tests' "eq")
    Switch,                    // (On / Off)
    Preset(String),            // (a preset pressed: the app's or one of yours)
    Name(Option<String>),      // (Add: the box for a name, opened with this name in it or typed in; None: closed)
    Keep,                      // (the bands as they are now kept as your own preset, under the name typed)
    Remove(String),            // (one of yours taken out)
    Band(usize, f32, bool),    // (a band set: which, to what, and whether it's let go — kept — or still being dragged)
    Set(&'static str, String), // (one of the rows under the curve: the tests' "eqset:Row=Choice")
    HpOpen,                    // (the headphones' list, shown or not: "Pick yours" / "Change")
    HpOff,                     // (no correction)
    HpPick(Model),             // (a model pressed in the list: its correction asked for)
    HpStar(Model),             // (starred, or not: kept at the top of the list)
    Menu(Option<String>),      // (a preset's own menu, by its name: opened by a right-click on it — a hold on a phone —, or shut)
    Rename(String),            // (one of yours to rename: Add's name box, with its name in it)
    Move(String, bool),        // (one of yours a place earlier — true — or later)
    Share(String),             // (one of yours as a code: Share's box shows it — presets.rs)
    Hide(String),              // (one of the app's off the panel: Customize's Built-in presets unticks it)
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Eq(..))` (then `ctx.request_repaint()`), taken in eq_msg.
pub enum Msg {
    Outputs(Vec<String>),                                          // (the computer's speakers and headphones, by name: Play on's choices)
    Index(Result<Vec<Model>, String>),                             // (AutoEq's index)
    Hp(Model, Result<(f64, Vec<(String, f64, f64, f64)>), String>), // (a model's correction: its preamp, its filters)
    Style(String, Option<String>),                                 // (By style: a song's style looked up, by its id — "": none found; None: couldn't ask)
    Ahead,                                                         // (By style: 15 s into a song, the next one's style looked up)
}

/// What it remembers while the app runs: App.eq.
#[derive(Default)]
pub struct State {
    pub(crate) on: bool,
    pub(crate) preset: String, // (the preset picked: "Custom" once a band's moved by hand)
    pub(crate) g: [f32; 10],
    pub(crate) auto: bool,                            // (By style)
    songs: serde_json::Map<String, Value>, // (By style: what was set by hand while each song played, the latest 300)
    styles: serde_json::Map<String, Value>, // (By style: the styles looked up for songs that came with none, by their ids)
    asking: String,                        // (the song whose style is being looked up)
    ask_n: std::sync::Arc<std::sync::atomic::AtomicU64>, // (songs started so far: a lookup for one that's gone isn't made)
    pub(crate) drag: Option<usize>,                   // (the band held)
    sent: String,                          // (what the engine was last told)
    eq_line: String,                       // (its equalizer's line, its tools' and the headphones', for the tests' log)
    fx_line: String,
    hp_line: String,
    pub(crate) outputs: Vec<String>, // (looked up as the panel opens, as the page does: none till then)
    pub(crate) looked: f64,          // (when they were last looked up)
    pub(crate) drawn: u64,           // (the pass after the one the panel was last drawn in, 0 never: a pass without it, and it's just been opened — by passes, never by time: a slow frame isn't an opening)
    // the headphones' list: shown or not, what's typed in its box, AutoEq's index (asked for when it's first shown;
    // Some(Err): why it didn't come), what was found for the words typed, how it's going with one picked
    pub(crate) hp_open: bool,
    pub(crate) hp_q: String,
    pub(crate) hp_index: Option<Result<Vec<Model>, String>>,
    hp_asking: bool,
    hp_found: Option<(String, Vec<Model>)>,
    pub(crate) hp_note: Option<String>,
    pub(crate) hp_scroll: f32,
    pub(crate) hp_focus: bool,
    playon_h: f32, // (Play on's row's height when last drawn: see the panel's scroll)
    pages: Vec<Vec<&'static str>>, // (the rows on each of its Sound pages when last drawn, and the row last picked or
    asked: String,                 // asked for: packed anew, the page in sight goes along with it)
    pub(crate) mood: crate::mood::Mood, // (mood.rs: the timers)
    scrolls: bool, // (whether it scrolled when last drawn: its bar's 10 px then off its width, as the page's)
    pub(crate) naming: Option<String>, // (Add pressed: the name typed for your new preset)
    own_hold: Option<(u8, f64, u32)>,  // (Drift off's or Wake up's own − or + held down: which, when it counts next, how often)
    pub(crate) name_focus: bool,
    pub(crate) menu: Option<String>,     // (a preset's own menu open: its name)
    pub(crate) renaming: Option<String>, // (Rename pressed: which of yours the name box renames)
    pub(crate) graph: Option<Rect>,                 // (where the graph was last drawn in place: the tests' pictures of it)
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn eq_start(&mut self) {
        (self.eq.on, self.eq.preset, self.eq.g) = self.eq_own();
        // (By style: On to start with — but Off for whoever had set their own equalizer before it came; decided once)
        let auto = self.store.get("netherflow.eqauto");
        self.eq.auto = if auto.is_empty() { !self.eq.on } else { auto == "On" };
        self.store.set("netherflow.eqauto", if self.eq.auto { "On" } else { "Off" });
        self.eq.songs = self.store.json("netherflow.eqsongs").as_object().cloned().unwrap_or_default();
        self.eq.styles = self.store.json("netherflow.eqstyles").as_object().cloned().unwrap_or_default();
        self.eq_route();
        // (the speakers picked, by their name: the engine finds them, or plays on the computer's own till they're back)
        let out = self.store.get("netherflow.sink").to_string();
        if !out.is_empty() {
            self.eng.send(json!({ "op": "out", "name": out }));
        }
    }

    // a row's choice in force, as it's kept (one that isn't among its choices: its first — Off, Best, Original)
    pub(crate) fn eq_choice(&self, label: &str) -> &'static str {
        let Some(row) = ROWS.iter().find(|r| r.0 == label) else { return "" };
        let kept = match TOOLS.iter().find(|t| t.1 == label) {
            Some(t) => self.store.json(key(label))[t.0].as_str().unwrap_or(""),
            None => self.store.get(key(label)),
        };
        if label == "Quality" && kept == "Auto" && crate::phone::on() {
            return "Auto"; // (a phone's own: Best on Wi-Fi, Normal on mobile data)
        }
        row.1.iter().find(|c| **c == kept).copied().unwrap_or(row.1[0])
    }

    /// The picked profile's moved values, as the mood op's "tune" ({}: its own).
    pub fn profile_tune(&self) -> Value {
        Some(self.store.json(&format!("netherflow.profile.{}", self.eq_choice("Audio profile")))).filter(|v| v.is_object()).cloned().unwrap_or(json!({}))
    }

    // the picked profile's sliders, each with its value now (none for Off)
    pub(crate) fn tune_knobs(&self) -> Vec<(netherflow_sound::mood::Knob, f64)> {
        let t = self.profile_tune();
        netherflow_sound::mood::knobs(self.eq_choice("Audio profile")).into_iter().map(|k| { let v = t[k.key].as_f64().unwrap_or(k.at); (k, v) }).collect()
    }

    // the equalizer as kept (the page's eqOwn): its ten bands, or none (off, flat)
    fn eq_own(&self) -> (bool, String, [f32; 10]) {
        let v = self.store.json("netherflow.eq");
        let g: Vec<f32> = v["gains"].as_array().map_or(Vec::new(), |a| a.iter().map(|x| x.as_f64().unwrap_or(0.).clamp(-12., 12.) as f32).collect());
        match <[f32; 10]>::try_from(g) {
            Ok(g) => (v["on"].as_bool().unwrap_or(false), v["preset"].as_str().unwrap_or("Custom").to_string(), g),
            Err(_) => (false, "Flat".into(), [0.; 10]), // (a saved 6-band one: reset — pick the preset again)
        }
    }

    /// Your own presets: each its name and its ten bands.
    pub(crate) fn eq_mine(&self) -> Vec<(String, [f32; 10])> {
        let v = self.store.json(MINE);
        v.as_array().map_or(Vec::new(), |a| {
            a.iter()
                .filter_map(|x| {
                    let g: Vec<f32> = x["gains"].as_array()?.iter().map(|y| y.as_f64().unwrap_or(0.).clamp(-12., 12.) as f32).collect();
                    Some((x["name"].as_str().filter(|n| !n.is_empty())?.to_string(), g.try_into().ok()?))
                })
                .collect()
        })
    }

    fn eq_mine_keep(&mut self, all: &[(String, [f32; 10])]) {
        let v: Vec<Value> = all.iter().map(|(n, g)| json!({ "name": n, "gains": g.iter().map(|&x| num(x)).collect::<Vec<_>>() })).collect();
        self.store.set(MINE, if v.is_empty() { Value::Null } else { Value::Array(v) });
    }

    /// How the curve is drawn now, in the colours `th` (Customize's Sound page: knobs/sound.rs).
    pub(crate) fn eq_curve(&self, th: &ui::Th) -> Curve {
        Curve::of(|l| self.knob(l), th, self.knob_rgb("Curve colour"))
    }

    /// A plain name to start a new one with: "My preset 1", 2… the first not taken.
    pub(crate) fn eq_new_name(&self) -> String {
        let mine = self.eq_mine();
        (1..).map(|n| format!("My preset {n}")).find(|s| !mine.iter().any(|m| m.0 == *s)).unwrap_or_default()
    }

    /// Your own equalizer as kept, not a song's By style (presets.rs).
    pub(crate) fn eq_kept(&self) -> (bool, String, [f32; 10]) {
        self.eq_own()
    }

    /// One from a preset: kept as your own, and in force now unless By style has the song playing's own or its style's
    /// (presets.rs).
    pub(crate) fn eq_take(&mut self, on: bool, preset: &str, g: [f32; 10]) {
        let preset = self.eq_keep_shared(preset, g);
        self.store.set("netherflow.eq", json!({ "on": on, "preset": preset, "gains": g.iter().map(|&x| num(x.clamp(-12., 12.))).collect::<Vec<_>>() }));
        match self.pl.current.clone().filter(|_| self.eq.auto) {
            Some(t) => self.eq_by_style(&t),
            None => (self.eq.on, self.eq.preset, self.eq.g) = self.eq_own(),
        }
        self.eq_route();
    }

    // a name for one of yours: `base`, else with a number ("Rock 2", "My preset 1 2") — none the app's, Custom or another
    // of yours (`but`: the one being renamed)
    fn eq_free_name(&self, base: &str, but: Option<&str>) -> String {
        let mine = self.eq_mine();
        let taken = |n: &str| n == "Custom" || PRESETS.iter().any(|p| p.0.eq_ignore_ascii_case(n)) || mine.iter().any(|m| m.0.eq_ignore_ascii_case(n) && Some(m.0.as_str()) != but);
        std::iter::once(base.to_string()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken(n)).unwrap_or_default()
    }

    // a preset that came in a code (someone's "Share as a code", or settings shared): one of your own from then on — its
    // name, with a number when you have one so for other bands. Its name as kept.
    fn eq_keep_shared(&mut self, name: &str, g: [f32; 10]) -> String {
        let (mut mine, g) = (self.eq_mine(), g.map(|x| x.clamp(-12., 12.)));
        if name.is_empty() || name == "Custom" || PRESETS.iter().any(|p| p.0.eq_ignore_ascii_case(name)) {
            return name.to_string();
        }
        if let Some(m) = mine.iter().find(|m| m.0.eq_ignore_ascii_case(name) && m.1 == g) {
            return m.0.clone();
        }
        let name = self.eq_free_name(&crate::presets::clean(name, 30), None);
        mine.push((name.clone(), g));
        self.eq_mine_keep(&mine);
        name
    }

    // Rename's name box kept: the one of yours under the name typed (a name taken gets a number), in its place; in force
    // under it, if it is — nothing else changed (a song's own By style settings never made by it)
    fn eq_rename(&mut self) {
        let (Some(old), Some(typed)) = (self.eq.renaming.take(), self.eq.naming.take()) else { return };
        let mut mine = self.eq_mine();
        let Some(i) = mine.iter().position(|m| m.0 == old) else { return };
        let name = self.eq_free_name(&Some(crate::presets::clean(&typed, 30)).filter(|n| !n.is_empty()).unwrap_or_else(|| old.clone()), Some(&old));
        mine[i].0 = name.clone();
        self.eq_mine_keep(&mine);
        if self.eq.preset == old {
            self.eq.preset = name.clone();
        }
        let mut kept = self.store.json("netherflow.eq").clone();
        if kept["preset"] == old.as_str() {
            kept["preset"] = json!(name);
            self.store.set("netherflow.eq", kept);
        }
        if name != old {
            self.say(format!("\u{201c}{old}\u{201d} is now \u{201c}{name}\u{201d}"));
        }
    }

    // the equalizer in the shape the page keeps it
    fn eq_json(&self) -> Value {
        json!({ "on": self.eq.on, "preset": self.eq.preset, "gains": self.eq.g.iter().map(|&x| num(x)).collect::<Vec<_>>() })
    }

    /// The engine told what this part has set — the equalizer, the analyser's range (it follows the volume), the sound's
    /// tools — when any of it changed (the page's rustRoute; the booster is the volume's own, main.rs).
    pub fn eq_route(&mut self) {
        let level = if self.muted { 0. } else { self.vol.min(1.) };
        let r = 20. * level.max(0.02).log10(); // (the spectrum's range moves with the player's level: the page's levelAnalyser)
        let eq = json!({ "op": "eq", "on": self.eq.on, "g": self.eq.g.iter().map(|&x| num(x)).collect::<Vec<_>>() });
        let on = |l| self.eq_choice(l) == "On";
        // (Loudness at low volume: how far down the volume is, 40 dB down the most — a phone's own volume too; -1 off.
        // The engine adds the computer's own volume: sound/src/lib.rs)
        let down = -(20. * (self.vol.min(1.) as f64).log10() + f32::from_bits(SYS_DB.load(std::sync::atomic::Ordering::Relaxed)) as f64);
        let lowvol = if on("Loudness at low volume") { ((down / 40.).clamp(0., 1.) * 1000.).round() / 1000. } else { -1. };
        // (sing: Sing's voice remover, how much of the voice it takes out — sing.rs; level: the volume, which Night mode
        // and Feel the bass take out — the same at any volume)
        let mut fx = json!({ "op": "fx", "sing": self.sing_fx(), "space": self.eq_choice("360 sound"), "cross": self.eq_choice("Crossfeed"), "clarity": on("Clarity"), "lowvol": lowvol, "night": on("Night mode"), "level": (level as f64 * 1000.).round() / 1000. });
        // (Singer close and Feel the bass: told only when on — fx/near.rs, feel.rs)
        for (k, l) in [("near", "Singer close"), ("bass", "Feel the bass")] {
            if self.eq_choice(l) != "Off" {
                fx[k] = json!(self.eq_choice(l));
            }
        }
        // (the headphones' correction, as strong as it's set: its preamp and each filter's gain times it)
        let (hp, st) = (self.store.json("netherflow.hp"), self.hp_strength());
        let hp = match hp["filters"].as_array().filter(|f| !f.is_empty()) {
            Some(fs) => json!({ "op": "hp", "pre": hp["pre"].as_f64().unwrap_or(0.) * st, "f": fs.iter().map(|x| json!([x[0], x[1], x[2].as_f64().unwrap_or(0.) * st, x[3]])).collect::<Vec<_>>() }),
            None => json!({ "op": "hp", "pre": 0, "f": [] }),
        };
        let lines = [eq.clone(), json!({ "op": "range", "min": -92. + r, "max": -12. + r }), hp.clone(), fx.clone()];
        let all = lines.iter().map(Value::to_string).collect::<Vec<_>>().join("\n");
        if all == self.eq.sent {
            return;
        }
        self.eq.sent = all;
        self.eq.eq_line = eq.to_string();
        self.eq.fx_line = fx.to_string();
        self.eq.hp_line = hp.to_string();
        for l in lines {
            self.eng.send(l);
        }
    }

    // the equalizer changed: told to the engine; kept when it's by hand and let go (and, By style on, kept for the song
    // playing too — never changed by its style again)
    fn eq_apply(&mut self, keep: bool) {
        self.eq_route();
        if !keep {
            return;
        }
        let v = self.eq_json();
        self.store.set("netherflow.eq", v.clone());
        if let (true, Some(c)) = (self.eq.auto, self.pl.current.as_ref()) {
            keep_song(&mut self.eq.songs, &c.id, v);
            self.store.set("netherflow.eqsongs", Value::Object(self.eq.songs.clone()));
        }
    }

    // By style: a song's style — the catalogue's, as it came, else the one looked up for it (eq_ask_style)
    fn style_of<'a>(&'a self, t: &'a Track) -> &'a str {
        Some(t.genre.trim()).filter(|g| !g.is_empty()).or_else(|| self.eq.styles.get(&t.id).and_then(Value::as_str)).unwrap_or("")
    }

    // By style: a song's own settings if some were set by hand while it played, else the preset for its style, else your own
    fn eq_by_style(&mut self, t: &Track) {
        let p = style_preset(self.style_of(t));
        (self.eq.on, self.eq.preset, self.eq.g) = match (self.eq.songs.get(&t.id), PRESETS.iter().find(|x| x.0 == p)) {
            (Some(v), _) => {
                let g: Vec<f32> = v["gains"].as_array().map_or(Vec::new(), |a| a.iter().map(|x| x.as_f64().unwrap_or(0.).clamp(-12., 12.) as f32).collect());
                (v["on"].as_bool().unwrap_or(false), v["preset"].as_str().unwrap_or("Custom").to_string(), g.try_into().unwrap_or([0.; 10]))
            }
            (None, Some(x)) => (true, x.0.to_string(), x.1),
            (None, None) => self.eq_own(),
        };
        self.eq_apply(false);
    }

    pub fn eq_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Open => self.act(ctx, crate::Act::Panel(Panel::Eq)),
            Act::Switch => {
                self.eq.on = !self.eq.on;
                self.eq_apply(true);
            }
            Act::Preset(name) => {
                if let Some(g) = PRESETS.iter().find(|x| x.0 == name).map(|x| x.1).or_else(|| self.eq_mine().into_iter().find(|x| x.0 == name).map(|x| x.1)) {
                    (self.eq.on, self.eq.preset, self.eq.g) = (true, name, g);
                    self.eq_apply(true);
                }
            }
            Act::Name(n) => {
                self.eq.name_focus = self.eq.naming.is_none() && n.is_some();
                if n.is_none() {
                    self.eq.renaming = None;
                }
                self.eq.naming = n.map(|n| n.chars().take(30).collect());
            }
            Act::Keep if self.eq.renaming.is_some() => self.eq_rename(),
            Act::Keep => {
                let Some(typed) = self.eq.naming.take() else { return };
                let mut mine = self.eq_mine();
                let base = Some(crate::presets::clean(&typed, 30)).filter(|n| !n.is_empty()).unwrap_or_else(|| self.eq_new_name());
                // (a name already taken, the app's or yours: "Rock 2", "My preset 1 2")
                let name = self.eq_free_name(&base, None);
                mine.push((name.clone(), self.eq.g));
                self.eq_mine_keep(&mine);
                self.eq.preset = name.clone();
                self.eq_apply(true);
                self.say(format!("\u{201c}{name}\u{201d} is in your presets"));
            }
            Act::Remove(name) => {
                self.eq.menu = None; // (its menu, a phone's, with it)
                let mut mine = self.eq_mine();
                mine.retain(|m| m.0 != name);
                self.eq_mine_keep(&mine);
                if self.eq.preset == name {
                    self.eq.preset = "Custom".into(); // (its bands stay as they are)
                    self.eq_apply(true);
                }
                self.say(format!("\u{201c}{name}\u{201d} removed"));
            }
            Act::Band(i, db, keep) => {
                if i < 10 {
                    self.eq.g[i] = db.clamp(-12., 12.);
                    (self.eq.preset, self.eq.on) = ("Custom".into(), true);
                    self.eq_apply(keep);
                }
            }
            Act::Set(label, v) => {
                self.eq_set(ctx, label, &v); // (every row of its is built: one that isn't its does nothing)
            }
            Act::Menu(m) => self.eq.menu = m,
            Act::Rename(name) => {
                self.eq.menu = None;
                if self.eq_mine().iter().any(|m| m.0 == name) {
                    (self.eq.renaming, self.eq.naming, self.eq.name_focus) = (Some(name.clone()), Some(name), true);
                }
            }
            Act::Move(name, up) => {
                let mut mine = self.eq_mine();
                let Some(i) = mine.iter().position(|m| m.0 == name) else { return };
                if let Some(j) = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < mine.len()) } {
                    mine.swap(i, j);
                    self.eq_mine_keep(&mine);
                }
            }
            Act::Share(name) => {
                self.eq.menu = None;
                if let Some((name, g)) = self.eq_mine().into_iter().find(|m| m.0 == name) {
                    self.presets_show(&crate::presets::Code { name: name.clone(), eq: Some((true, name, g)), ..Default::default() });
                }
            }
            Act::Hide(name) => {
                self.eq.menu = None;
                let (label, cur) = ("Built-in presets", self.knob("Built-in presets"));
                let shown = self.knob_list(label).contains(&name.as_str());
                if let Some(v) = crate::knobs::find(label).filter(|_| shown).and_then(|k| crate::knobs::press(k, &cur, &name)) {
                    self.knobs_put(label, &v);
                    self.say(format!("\u{201c}{name}\u{201d} hidden. Customize \u{203a} Sound brings it back"));
                }
            }
            Act::HpOpen => {
                self.eq.hp_open = !self.eq.hp_open;
                self.eq.hp_focus = self.eq.hp_open;
                if self.eq.hp_open {
                    self.hp_ask_index();
                }
            }
            Act::HpOff => {
                self.store.set("netherflow.hp", Value::Null);
                self.eq_route();
            }
            Act::HpPick(m) => {
                self.eq.hp_note = Some("Getting its correction…".into());
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                // (the folder as the index has it — already escaped — and the file in it named after it)
                let url = format!("{AUTOEQ}{}/{} ParametricEQ.txt", m.1, m.1.rsplit('/').next().unwrap_or("")).replace(' ', "%20");
                std::thread::spawn(move || {
                    let got = crate::net::bytes(&url).map_err(|_| "its correction didn't load".to_string()).and_then(|b| match parse_hp(&String::from_utf8_lossy(&b)) {
                        (_, f) if f.is_empty() => Err("no correction for these".to_string()),
                        p => Ok(p),
                    });
                    let _ = tx.send(crate::Msg::Eq(Msg::Hp(m, got)));
                    ctx.request_repaint();
                });
            }
            Act::HpStar(m) => {
                let mut fav = self.hp_favs();
                match fav.iter().position(|f| f.0 == m.0) {
                    Some(i) => drop(fav.remove(i)),
                    None => fav.insert(0, m),
                }
                self.store.set("netherflow.hpfav", Value::Array(fav.iter().map(|f| json!({ "name": f.0, "path": f.1, "by": f.2 })).collect()));
                self.eq.hp_found = None;
            }
        }
    }

    // the headphones' correction as strong as it's set (Correction strength: 1 is all of it)
    pub(crate) fn hp_strength(&self) -> f64 {
        match self.store.get("netherflow.hpstrength") {
            "" => 1.,
            s => s.parse::<f64>().unwrap_or(0.).clamp(0., 1.),
        }
    }

    // the models starred, kept on this device (the latest first)
    pub(crate) fn hp_favs(&self) -> Vec<Model> {
        let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        self.store.json("netherflow.hpfav").as_array().map_or(Vec::new(), |a| a.iter().map(|v| (s(v, "name"), s(v, "path"), s(v, "by"))).filter(|m| !m.0.is_empty()).collect())
    }

    // AutoEq's index, asked for on a thread of its own (once it's come; again after it didn't)
    pub(crate) fn hp_ask_index(&mut self) {
        if self.eq.hp_asking || matches!(self.eq.hp_index, Some(Ok(_))) {
            return;
        }
        self.eq.hp_asking = true;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let got = crate::net::bytes(&format!("{AUTOEQ}INDEX.md")).map(|b| parse_index(&String::from_utf8_lossy(&b)));
            let got = got.ok().filter(|l| !l.is_empty()).ok_or_else(|| "the list didn't load".to_string());
            let _ = tx.send(crate::Msg::Eq(Msg::Index(got)));
            ctx.request_repaint();
        });
    }

    // what the list shows for the words typed: the starred that have them first (all of them before anything's typed),
    // then the rest; nothing till the index has come
    pub(crate) fn hp_list(&mut self) -> Vec<Model> {
        let q = self.eq.hp_q.clone();
        if let Some((_, l)) = self.eq.hp_found.as_ref().filter(|f| f.0 == q) {
            return l.clone();
        }
        let Some(Ok(all)) = &self.eq.hp_index else { return Vec::new() };
        let fav = self.hp_favs();
        let mut l = if q.trim().is_empty() { fav.clone() } else { hp_find(&fav, &q) };
        l.extend(hp_find(all, &q).into_iter().filter(|h| !fav.iter().any(|f| f.0 == h.0)));
        self.eq.hp_found = Some((q, l.clone()));
        l
    }

    pub fn eq_msg(&mut self, m: Msg) {
        match m {
            Msg::Outputs(names) => self.eq.outputs = names,
            Msg::Index(got) => {
                (self.eq.hp_asking, self.eq.hp_found) = (false, None);
                self.eq.hp_index = Some(got);
            }
            Msg::Hp(m, Ok((pre, f))) => {
                let f: Vec<Value> = f.into_iter().map(|(t, hz, g, q)| json!([t, hz, g, q])).collect();
                self.store.set("netherflow.hp", json!({ "name": m.0, "by": m.2, "pre": pre, "filters": f }));
                (self.eq.hp_open, self.eq.hp_note) = (false, None);
                self.eq_route();
                self.say(format!("Corrected for {}", m.0));
            }
            Msg::Hp(_, Err(e)) => self.eq.hp_note = Some(format!("Couldn't get it: {e}.")),
            Msg::Ahead => {
                if let Some(t) = crate::ahead::next_of(&mut self.pl).filter(|x| self.eq.auto && self.style_unasked(x)) {
                    self.eq_ask(t, false);
                }
            }
            Msg::Style(id, got) => {
                if self.eq.asking == id {
                    self.eq.asking.clear();
                }
                let Some(g) = got else { return }; // (couldn't ask: asked again when it next plays)
                // ponytail: past 2,000 songs, all forgotten (each asked again as it plays); the oldest first if it matters
                if self.eq.styles.len() >= 2000 {
                    self.eq.styles.clear();
                }
                self.eq.styles.insert(id.clone(), json!(g.trim()));
                self.store.set("netherflow.eqstyles", Value::Object(self.eq.styles.clone()));
                if let Some(t) = self.pl.current.clone().filter(|c| c.id == id && self.eq.auto) {
                    self.eq_by_style(&t);
                }
            }
        }
    }

    // the computer's speakers and headphones, looked up on a thread of their own (a few ms of the system's time)
    pub(crate) fn eq_look_up_outputs(&self) {
        self.note("speakers looked up".into()); // (the tests' log: how often)
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        // (a test run, off screen or with its pretend songs: none — the panel laid out alike on every computer, Play on's
        // row never above the rows a test presses)
        #[cfg(windows)]
        let test = self.o.offscreen || self.o.demo;
        std::thread::spawn(move || {
            #[cfg(windows)]
            let names = if test {
                Vec::new()
            } else {
                use cpal::traits::{DeviceTrait, HostTrait};
                cpal::default_host().output_devices().map(|ds| ds.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
            };
            // (Linux and Android: the engine plays to the system's default output, whatever is picked — so Default alone)
            #[cfg(not(windows))]
            let names: Vec<String> = Vec::new();
            let _ = tx.send(crate::Msg::Eq(Msg::Outputs(names)));
            ctx.request_repaint();
        });
    }

    // Play on's choices: the computer's own, then each by its name (the driver's part left off, unless two would then
    // read the same) — with the name the engine knows it by
    pub(crate) fn eq_outputs(&self) -> Vec<(String, String)> {
        let mut out = vec![("Default".to_string(), String::new())];
        for d in &self.eq.outputs {
            let same = self.eq.outputs.iter().filter(|x| short(x) == short(d)).count() > 1;
            out.push((if same { d.clone() } else { short(d) }, d.clone()));
        }
        out
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it.
    pub fn eq_song(&mut self, t: &Track, _at: f64) {
        self.eq.ask_n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.eq.asking.clear();
        if self.eq.auto {
            self.eq_by_style(t);
            self.eq_ask_style(t);
            // (15 s in, the next song's style too — Autoplay's pick is in the queue by then; one skipped sooner asks nothing
            // more —: its preset on as it starts)
            let (tx, ctx, ask_n) = (self.tx.clone(), self.ctx.clone(), self.eq.ask_n.clone());
            let n = ask_n.load(std::sync::atomic::Ordering::Relaxed);
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(15));
                if ask_n.load(std::sync::atomic::Ordering::Relaxed) == n {
                    let _ = tx.send(crate::Msg::Eq(Msg::Ahead));
                    ctx.request_repaint();
                }
            });
        }
        if self.store.get("netherflow.loud") == "Levelled" {
            self.apply_volume(); // (the song before's level gone: this one's comes with its stream)
        }
    }

    // By style, a song that came with no style (YouTube's, an imported one's, a file's): a file's own tag, else Apple's
    // catalogue's word for it (the very song's genre there, or its artist's: the artist page's own lookup), asked 1.5 s
    // in (skipping on fast, nothing's asked) — and the next song's 15 s in (eq_song) —, once each, and kept; never for one
    // set by hand, a pretend song, an episode or a station
    fn eq_ask_style(&mut self, t: &Track) {
        if self.style_unasked(t) {
            self.eq.asking = t.id.clone();
            self.eq_ask(t.clone(), true);
        }
    }

    fn eq_ask(&self, t: Track, wait: bool) {
        let (tx, ctx, ask_n) = (self.tx.clone(), self.ctx.clone(), self.eq.ask_n.clone());
        let n = ask_n.load(std::sync::atomic::Ordering::Relaxed);
        std::thread::spawn(move || {
            let tag = if t.src.is_empty() { String::new() } else { crate::tags::read(std::path::Path::new(&t.src)).genre };
            let got = if !tag.trim().is_empty() || crate::search::first_artist(&t.artist).trim().is_empty() {
                Some(tag) // (its tag's, or none: with no artist's name there's nothing to ask Apple)
            } else if !crate::net::on() {
                None // (a file with none, offline: asked again when it next plays)
            } else {
                if wait {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                }
                if ask_n.load(std::sync::atomic::Ordering::Relaxed) != n {
                    return; // (another song since)
                }
                let failed = std::sync::atomic::AtomicBool::new(false);
                match crate::search::artist_of_song(&t.title, &t.artist, &failed) {
                    Some(a) => Some(a.genre),
                    None if failed.load(std::sync::atomic::Ordering::Relaxed) => None,
                    None => Some(String::new()),
                }
            };
            let _ = tx.send(crate::Msg::Eq(Msg::Style(t.id, got)));
            ctx.request_repaint();
        });
    }

    // a song whose style isn't known, nor being looked up, and can be
    fn style_unasked(&self, t: &Track) -> bool {
        let known = !self.style_of(t).is_empty() || self.eq.styles.contains_key(&t.id) || self.eq.songs.contains_key(&t.id) || self.eq.asking == t.id;
        self.about_agreed() && !(known || t.id.starts_with("demo:") || t.id.starts_with("rd:") || !t.ep.is_empty() || t.title.trim().is_empty() || (t.src.is_empty() && !crate::net::on()))
    }

    /// By style's word on the song playing, on a line of its own under its row's (so the row keeps its height as the
    /// word changes): the preset it put on, and why. (None for the song left from last time till Play: your own is on
    /// till then.)
    pub(crate) fn style_note(&self) -> String {
        let Some(t) = self.pl.current.as_ref().filter(|_| self.eq.auto && self.resume.is_none()) else { return String::new() };
        let g = self.style_of(t);
        match style_preset(g) {
            _ if self.eq.songs.contains_key(&t.id) => "\nThis song: as you set it.".into(),
            _ if self.eq.asking == t.id => "\nThis song: finding its style…".into(),
            "" if g.is_empty() => "\nThis song: your own (its style isn't known).".into(),
            "" => format!("\nThis song: your own (no preset for {g})."),
            p if p.eq_ignore_ascii_case(g) => format!("\nThis song: {p}."),
            p => format!("\nThis song: {p} ({g})."),
        }
    }

    /// The stream playing's level (Loudness: Levelled turns it down as YouTube would — the page's fsLevel). main.rs's
    /// volume is times it.
    pub fn eq_level(&self) -> f32 {
        match &self.fs {
            Some(f) if self.store.get("netherflow.loud") == "Levelled" && !f.vid.is_empty() && f.loud > 0. => 10f32.powf(-f.loud as f32 / 20.),
            _ => 1.,
        }
    }

    /// The level of a song coming in by a Smooth mix, by its stream's loudness (radio.rs — the page's mixLevel).
    pub fn eq_level_of(&self, loud: f64) -> f32 {
        if self.store.get("netherflow.loud") == "Levelled" && loud > 0. { 10f32.powf(-loud as f32 / 20.) } else { 1. }
    }

    /// One of the rows under the curve: its choice in force. None: not one of its rows.
    pub fn eq_row(&self, label: &str) -> Option<String> {
        match label {
            "By style" => Some((if self.eq.auto { "On" } else { "Off" }).to_string()),
            "Play on" => {
                let kept = self.store.get("netherflow.sink");
                Some(self.eq_outputs().into_iter().find(|o| !kept.is_empty() && o.1 == kept).map_or("Default".into(), |o| o.0))
            }
            "Correction strength" => Some(((self.hp_strength() * 100.).round() as i32).to_string()),
            "Drift off" | "Wake up" => self.mood_row(label),
            _ => ROWS.iter().any(|r| r.0 == label).then(|| self.eq_choice(label).to_string()),
        }
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn eq_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        self.eq.asked = label.to_string();
        if label == "Play on" {
            if let Some((_, name)) = self.eq_outputs().into_iter().find(|o| o.0 == v) {
                self.store.set("netherflow.sink", name.clone());
                self.eng.send(json!({ "op": "out", "name": name }));
            }
            return true;
        }
        if label == "Correction strength" {
            if let Ok(n) = v.parse::<f64>() {
                let s = (n / 100.).clamp(0., 1.);
                self.store.set("netherflow.hpstrength", if s == 1. { String::new() } else { s.to_string() });
                self.eq_route();
            }
            return true;
        }
        if label == TUNE {
            // (a slider moved: its value, on its step, kept for the profile picked; back at its own, forgotten)
            let name = self.eq_choice("Audio profile");
            let kn = v.split_once('=').and_then(|(k, x)| Some((netherflow_sound::mood::knobs(name).into_iter().find(|n| n.key == k)?, x.parse::<f64>().ok().filter(|x| x.is_finite())?)));
            if let Some((kn, x)) = kn {
                let x = (x.clamp(kn.lo, kn.hi) / kn.step).round() * kn.step;
                let key = format!("netherflow.profile.{name}");
                let mut o = self.store.json(&key).as_object().cloned().unwrap_or_default();
                if (x - kn.at).abs() < kn.step * 0.5 {
                    o.remove(kn.key);
                } else {
                    o.insert(kn.key.into(), json!(x));
                }
                self.store.set(&key, if o.is_empty() { Value::Null } else { Value::Object(o) });
            }
            return true;
        }
        if matches!(label, "Dream mode" | "Drift off" | "Wake up" | "Audio profile") {
            return self.mood_set(label, v); // (mood.rs: a test may give a time or minutes of its own)
        }
        let Some(row) = ROWS.iter().find(|r| r.0 == label) else { return false };
        if !row.1.contains(&v) && !(label == "Quality" && v == "Auto" && crate::phone::on()) {
            return true; // (not one of its choices: nothing)
        }
        match label {
            "Quality" => {
                self.store.set("netherflow.quality", if v == "Best" { "" } else { v });
                // (a stream playing: in the new quality now, from where it was — a file or a saved song as they are)
                let streaming = self.fs.as_ref().is_some_and(|f| !f.vid.is_empty());
                if let (true, Some(t)) = (self.playing && streaming, self.pl.current.clone()) {
                    let at = self.clock().0;
                    self.load_song(&t, at);
                }
            }
            "Loudness" => {
                self.store.set("netherflow.loud", if v == "Original" { "" } else { v });
                self.apply_volume();
            }
            "By style" => {
                self.eq.auto = v == "On";
                self.store.set("netherflow.eqauto", if self.eq.auto { "On" } else { "Off" });
                match self.pl.current.clone() {
                    Some(t) if self.eq.auto => {
                        self.eq_by_style(&t);
                        self.eq_ask_style(&t); // (turned on while a song with no style plays: looked up now)
                    }
                    _ => {
                        (self.eq.on, self.eq.preset, self.eq.g) = self.eq_own();
                        self.eq_apply(false);
                    }
                }
            }
            // (Orbit: sent as the page sends it; its ears the engine's own, the page's browser's made once and kept in it:
            // sound/src/fx/ears.rs)
            "360 sound" => {
                self.store.set(key(label), if v == "Off" { "" } else { v });
                self.eq_route();
            }
            _ => {
                // (the tools kept together, each its choice, while any is on; nothing kept when they're all off)
                let all: serde_json::Map<String, Value> = TOOLS.iter().map(|(k, l)| (k.to_string(), json!(if *l == label { v } else { self.eq_choice(l) }))).collect();
                let any = all.values().any(|x| x != "Off");
                self.store.set(key(label), if any { Value::Object(all) } else { Value::Null });
                self.eq_route();
            }
        }
        true
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    pub fn eq_named(&self, name: &str, arg: &str) -> Option<Act> {
        Some(match name {
            "eq" => Act::Open,
            "eqon" => Act::Switch,
            "preset" => Act::Preset(PRESETS.iter().map(|x| x.0.to_string()).chain(self.eq_mine().into_iter().map(|m| m.0)).find(|x| x == arg)?),
            // (Add: the box opened with its plain name; a name typed; kept; one of yours removed by its name)
            "eqadd" => Act::Name(Some(self.eq_new_name())),
            "eqname" => Act::Name(Some(arg.to_string())),
            "eqkeep" => Act::Keep,
            "eqremove" => Act::Remove(arg.to_string()),
            // (a preset's own menu opened by its name, or shut — "eqmenu:"; one of yours renamed: the box, then eqname: and
            // eqkeep; moved; shared as a code; one of the app's hidden)
            "eqmenu" => Act::Menu(Some(arg.to_string()).filter(|a| !a.is_empty())),
            "eqrename" => Act::Rename(arg.to_string()),
            "equp" | "eqdown" => Act::Move(arg.to_string(), name == "equp"),
            "eqshare" => Act::Share(arg.to_string()),
            "eqhide" => Act::Hide(arg.to_string()),
            // ("band:3:-4.5": the fourth band to −4.5 dB, let go)
            "band" => {
                let (i, db) = arg.split_once(':')?;
                Act::Band(i.parse().ok()?, db.parse().ok()?, true)
            }
            "eqset" => {
                let (l, v) = arg.split_once('=')?;
                Act::Set(ROWS.iter().map(|r| r.0).chain(["Play on", "Correction strength", TUNE]).find(|x| *x == l)?, v.to_string())
            }
            // the headphones' list: shown or not; a model in it picked, or starred, by its name; none
            "hplist" => Act::HpOpen,
            "hpoff" => Act::HpOff,
            "hppick" | "hpstar" => {
                let all = self.eq.hp_index.as_ref().and_then(|r| r.as_ref().ok())?;
                let m = all.iter().find(|m| m.0 == arg)?.clone();
                if name == "hppick" { Act::HpPick(m) } else { Act::HpStar(m) }
            }
            _ => return None,
        })
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn eq_log(&self) -> Vec<String> {
        let g: Vec<String> = self.eq.g.iter().map(|x| x.to_string()).collect();
        let row = |l| self.eq_row(l).unwrap_or_default();
        let hp = self.store.json("netherflow.hp");
        let (style, hand) = self.pl.current.as_ref().map_or((String::new(), false), |t| (self.style_of(t).to_string(), self.eq.songs.contains_key(&t.id)));
        vec![
            // (By style's word on the song playing at its end, not on a line of its own: some tests count the log's lines)
            format!(
                "   eq on {} | preset {} | g [{}] | by style {} | engine {} | song style {style:?} | asking {} | by hand {hand} | kept {} | known {} | note {}",
                self.eq.on,
                self.eq.preset,
                g.join(", "),
                row("By style"),
                self.eq.eq_line,
                !self.eq.asking.is_empty(),
                self.eq.songs.len(),
                self.eq.styles.len(),
                self.style_note().trim()
            ),
            // (and, after it, the presets' menu and the curve's look — Customize's Sound page: knobs/sound.rs)
            format!(
                "   eq mine {} | naming {:?} | renaming {:?} | menu {:?} | look {} | shown {} | pages {} | graph {}",
                self.eq_mine().iter().map(|m| format!("{} [{}]", m.0, m.1.map(|x| x.to_string()).join(", "))).collect::<Vec<_>>().join(" / "),
                self.eq.naming,
                self.eq.renaming,
                self.eq.menu,
                self.eq_curve(&ui::Th { bg: ui::col(self.pal[0]), a: ui::col(self.pal[1]), b: ui::col(self.pal[2]), ink: ui::col(self.pal[3]) }).line(),
                self.knob_list("Built-in presets").len(),
                self.knob_list("Sound page order").join(" | "),
                self.eq.graph.map_or("-".into(), |r| format!("{:.0} {:.0} {:.0} {:.0}", r.left(), r.top(), r.right(), r.bottom()))
            ),
            format!("   sound quality {} | loudness {} | level {} | now {} | tag {}", row("Quality"), row("Loudness"), (self.eq_level() * 1000.).round() / 1000., self.quality_now(), self.tag_line()),
            format!("   sound tools 360 {} | crossfeed {} | clarity {} | low volume {} | night {} | outputs {} | play on {} | engine {}", row("360 sound"), row("Crossfeed"), row("Clarity"), row("Loudness at low volume"), row("Night mode"), self.eq.outputs.len(), row("Play on"), self.eq.fx_line),
            format!("   sound moods dream {} | drift {} | wake {} | own {} min, {} | profile {} | engine {}", row("Dream mode"), row("Drift off"), row("Wake up"), self.mood_own().0, crate::mood::hhmm(self.mood_own().1), row("Audio profile"), self.eq.mood.line),
            format!(
                "   headphones {} | by {} | filters {} | preamp {} | strength {} | list {} | index {} | found [{}] | starred {} | note {} | engine {}",
                hp["name"].as_str().unwrap_or("None"),
                hp["by"].as_str().unwrap_or("-"),
                hp["filters"].as_array().map_or(0, Vec::len),
                hp["pre"],
                row("Correction strength"),
                if self.eq.hp_open { "open" } else { "shut" },
                match &self.eq.hp_index {
                    Some(Ok(l)) => l.len().to_string(),
                    Some(Err(e)) => e.clone(),
                    None => "-".into(),
                },
                self.eq.hp_found.as_ref().map_or(String::new(), |f| f.1.iter().map(|m| m.0.as_str()).collect::<Vec<_>>().join(", ")),
                self.hp_favs().len(),
                self.eq.hp_note.as_deref().unwrap_or("-"),
                self.eq.hp_line
            ),
        ]
    }

    /// The rows under the bands: each its name, its choices, the one on, its note — Play on first, when there's a choice of
    /// speakers.
    pub(crate) fn eq_rows(&self) -> Vec<(&'static str, Vec<String>, String, String)> {
        let mut rows: Vec<(&'static str, Vec<String>, String, String)> = ROWS.iter().map(|r| (r.0, r.1.iter().map(|s| s.to_string()).collect(), self.eq_row(r.0).unwrap_or_default(), r.2.to_string())).collect();
        if self.eq.outputs.len() > 1 {
            let names = self.eq_outputs().into_iter().map(|o| o.0).collect();
            rows.insert(0, ("Play on", names, self.eq_row("Play on").unwrap_or_default(), "Speakers or headphones to play on. Default: your computer's.".into()));
        }
        let left = self.mood_left();
        if let Some(r) = rows.iter_mut().find(|r| r.0 == "Drift off") {
            r.3 += &left;
        }
        let style = self.style_note();
        if let Some(r) = rows.iter_mut().find(|r| r.0 == "By style") {
            r.3 += &style;
        }
        // (what the engine leaves off while another's on: 360 sound takes both, Singer close takes Crossfeed — lib.rs)
        let (space, near) = (self.eq_choice("360 sound") != "Off", self.eq_choice("Singer close") != "Off");
        for r in rows.iter_mut() {
            match r.0 {
                "Crossfeed" | "Singer close" if space => r.3 += " (Not with 360 sound on.)",
                "Crossfeed" if near => r.3 += " (Not with Singer close on.)",
                _ => {}
            }
        }
        rows
    }

    /// Its panel (Panel::Eq), drawn where Settings' is. `pressed`: where a press landed this frame (one outside closes
    /// it, as settings.rs does); `btn`: the header's Equalizer button.
    pub fn eq_panel(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, pressed: Option<Pos2>, btn: Rect) {
        let (ctx, p, th, w, h, ppp) = (c.ctx.clone(), c.p.clone(), c.th, c.w, c.h, c.ppp);
        // (the page's .eq: 540 wide at most, under the header at the right; 18 round its content, 14 under it; a grid with
        // 14 between its parts)
        let pw = 540f32.min(w - 32.);
        let cw = pw - 38. - if self.eq.scrolls { 10. } else { 0. }; // (one that scrolls: its bar's 10 narrower)
        #[allow(non_snake_case)]
        let BACK = crate::settings::back_h() + 14.; // (Back atop it, the grid's 14 under it)
        let k = cw / 600.; // (the graph's units to the screen's: it fills the width)
        let chip_w = |name: &str, pad: f32| txt(name, 10., Fam::Mono, th.ink).ls(0.1).up().css_width(&p) + pad; // (the page's width: its letter spacing after the last letter too)
        // the presets: buttons, as many to a line as fit
        let (words, typed) = crate::pfind::begin(&ctx, "eq"); // (the search line's words: presets and bands named so, the rest dimmed or gone — pfind.rs)
        let band_hit: Vec<bool> = (0..10).map(|i| words.is_empty() || crate::pfind::has(&band_name(i), &words)).collect();
        // (the app's, then yours — each with × to remove it —, then Add: 0, 1, 2)
        let (mut x, mut py, mut chips) = (0f32, 0f32, Vec::new());
        let shown = self.knob_list("Built-in presets"); // (the app's ones ticked in Customize: knobs/sound.rs)
        let all = PRESETS.iter().filter(|p| shown.contains(&p.0)).map(|p| (p.0.to_string(), 0u8)).chain(self.eq_mine().into_iter().map(|m| (m.0, 1)));
        for (name, kind) in all.filter(|p| crate::pfind::has(&p.0, &words)).chain(words.is_empty().then(|| ("Add".to_string(), 2))) {
            let bw = chip_w(&name, 26.) + [0., 16., 14.][kind as usize];
            if x > 0. && x + bw > cw + 0.5 {
                (x, py) = (0., py + 36.);
            }
            chips.push((name, kind, Rect::from_min_size(pos2(x, py), vec2(bw, 30.))));
            x += bw + 6.;
        }
        let pass = self.ctx.cumulative_pass_nr();
        let opened = self.eq.drawn == 0 || pass > self.eq.drawn;
        if opened {
            self.eq.naming = None; // (the panel just opened: no name box left open from before)
            (self.eq.renaming, self.eq.menu) = (None, None);
        }
        // (Add pressed: a line under them for the name, with Add and Cancel)
        let naming = self.eq.naming.is_some() && words.is_empty();
        let name_y = py + 30. + 10.;
        let presets_h = if naming { name_y + 30. } else if !chips.is_empty() { py + 30. } else if words.is_empty() { 0. } else { 20. }; // (nothing typed matches: room for its one line)
        let found = chips.len() + if words.is_empty() { 0 } else { band_hit.iter().filter(|b| **b).count() };
        crate::pfind::found(&ctx, "eq", found);
        let note = txt(if cfg!(target_os = "android") { "Drag the points" } else { "Drag the points | arrow keys on a point nudge it" }, 10., Fam::Mono, th.ink(0.5)).ls(0.12).up().lh(16.).wrap(cw).galley(&p);
        // the headphones' block (the page's .eq-hp, 10 between its parts): their row — "Headphones", their name and what
        // it does, its buttons —; with some picked, how strong; the list, shown: its box, a line saying how it's going,
        // the models found (240 tall at most, scrolled on its own)
        let hp = self.store.json("netherflow.hp").clone();
        let has_hp = hp["filters"].as_array().is_some_and(|f| !f.is_empty());
        let hp_k = lbl("Headphones", th.ink).galley(&p);
        let pick = lbl(if has_hp { "Change" } else { "Pick yours" }, th.a).w(500.).galley(&p);
        let off = lbl("Off", th.ink).galley(&p);
        let tr = lbl("Headphones", th.ink).trail(); // (each one's width as the page's: the spacing after its last letter too)
        let name_w = (cw - hp_k.size().x - tr - 24. - pick.size().x - tr - 32. - if has_hp { 14. + off.size().x + tr } else { 0. }).max(140.);
        let (hp_name, hp_what) = match has_hp {
            true => (hp["name"].as_str().unwrap_or("").to_string(), format!("measured by {} | {} | preamp {} dB", hp["by"].as_str().unwrap_or(""), crate::ui::many(hp["filters"].as_array().map_or(0, Vec::len), "filter"), hp["pre"].as_f64().unwrap_or(0.))),
            false => ("None".to_string(), "Evens out your headphones' own sound (AutoEQ)".to_string()),
        };
        let hp_b = txt(&hp_name, 18., Fam::SerifI, th.ink).lh(19.8).wrap(name_w).galley(&p);
        let hp_s = txt(&hp_what, 10., Fam::Mono, th.ink(0.55)).w(500.).ls(0.04).lh(13.).wrap(name_w).galley(&p);
        let hp_h = (hp_b.size().y + 3. + hp_s.size().y).max(36.8);
        let st_note = txt("How much to correct. Lower it if it's too strong.", 8.75, Fam::Mono, th.ink(0.5)).ls(0.02).lh(14.).wrap(cw - 20.).galley(&p);
        let st_h = if has_hp { 10. + 6. + 1. + 12. + 16.8 + 8. + 40. + 8. + st_note.size().y + 4. } else { 0. };
        let list = if self.eq.hp_open { self.hp_list() } else { Vec::new() };
        let list_note = match (&self.eq.hp_note, &self.eq.hp_index) {
            (Some(n), _) => n.clone(),
            (None, Some(Ok(all))) if self.eq.hp_q.trim().is_empty() => format!("{} headphones. Type yours, star it to keep it here.", grouped(all.len())),
            (None, Some(Ok(_))) => (if list.is_empty() { "None of that name. Try just the model (WH-1000XM4, HD 600)." } else { "" }).to_string(),
            (None, Some(Err(_))) if !crate::net::on() => "You're offline: the list needs the internet.".into(),
            (None, Some(Err(_))) => "The list didn't load: try again in a moment.".into(),
            (None, None) => "Loading the list…".into(),
        };
        let note_g = txt(&list_note, 10., Fam::Mono, th.ink(0.6)).ls(0.12).up().lh(16.).wrap(cw).galley(&p);
        let note_h = if list_note.is_empty() { 0. } else { note_g.size().y };
        let list_h = (list.len() as f32 * 34.6).min(240f32.min(0.34 * h));
        let y_list_in = 13. + hp_h + st_h + 10. + 35. + 10. + note_h + 10.; // (from the block's top)
        let hp_block = if self.eq.hp_open { y_list_in + list_h } else { 13. + hp_h + st_h };
        // the rows under it: each its name, its choices (wrapped), its note — Play on first, when there's a choice of
        // speakers (looked up as the panel opens)
        // (and again every 3 s while it's open: one plugged in or out is noticed — the page, by the system's word of it)
        if opened || self.t - self.eq.looked > 3. {
            self.eq.looked = self.t;
            self.eq_look_up_outputs();
        }
        self.eq.drawn = pass + 1;
        let rows = self.eq_rows();
        // (the Audio profile's sliders under its choices, a profile picked: 30 each)
        let knobs = self.tune_knobs();
        let tune_h = if knobs.is_empty() { 0. } else { 6. + 30. * knobs.len() as f32 };
        let laid: Vec<(Vec<Rect>, f32, std::sync::Arc<egui::Galley>)> = rows
            .iter()
            .map(|(label, names, cur, note)| {
                let (mut x, mut y, mut out, bh) = (0f32, 0f32, Vec::new(), 32. + crate::themes::look::seg_taller()); // (a theme's taller: themes/look.rs)
                for n in names {
                    let bw = chip_w(n, 28.);
                    if x > 0. && x + bw > cw + 0.5 {
                        (x, y) = (0., y + bh + 6.);
                    }
                    out.push(Rect::from_min_size(pos2(x, y), vec2(bw, bh)));
                    x += bw + 6.;
                }
                let more = if *label == "Audio profile" { tune_h } else if cur == crate::mood::OWN { OWN_H } else { 0. };
                (out, y + bh + more, txt(note, 8.75, Fam::Mono, th.ink(0.5)).ls(0.02).lh(14.).wrap(cw).galley(&p))
            })
            .collect();
        let row_h = |l: &(Vec<Rect>, f32, std::sync::Arc<egui::Galley>)| 1. + 12. + 16.8 + 8. + l.1 + 8. + l.2.size().y;
        // (Play on's row coming or going above what's in sight — a speaker plugged in, or the first look-up answering
        // late — moves the panel by as much, so what's under the pointer stays put, as the page's scroll anchoring keeps it)
        let playon_h = if rows.first().is_some_and(|r| r.0 == "Play on") { 6. + row_h(&laid[0]) } else { 0. };
        if self.scroll > 0. {
            self.scroll += playon_h - self.eq.playon_h;
        }
        self.eq.playon_h = playon_h;
        // (over them: what's playing now, and at what quality)
        let now = self.quality_now();
        let now_g = (!now.is_empty()).then(|| txt(&format!("Playing now: {now}"), 12., Fam::Mono, th.ink(0.7)).lh(19.2).wrap(cw).galley(&p));
        let now_h = now_g.as_ref().map_or(0., |g| g.size().y);
        // the parts' tops, down the panel's content
        let y_presets = 28. + 14.;
        let y_graph = y_presets + presets_h + 14.;
        // its pages, swiped round (swipe.rs; the user's: "same goes for equilizer too but make sure you group them"):
        // the presets with the bands they make, the headphones, the rest ("Sound 1 | 2" when taller than the room) —
        // under its name and switch, and the strip of their names
        const STRIP: f32 = 30.;
        let head = BACK + 42.; // (Back; its name and the switch)
        let room = (crate::ui::panel_max(w, h) + 4. - 38. - head - STRIP - 6.).max(160.);
        let mut cv = self.eq_curve(&th); // (the curve's look: Customize's Sound page — knobs/sound.rs)
        if cv.tall > 1. {
            // (Tall: half as tall again as far as the page's room goes, never shorter than Normal — the note under it
            // never cut off, as at 960 by 600: the checker's, 23 Dec)
            cv.tall = ((room - (y_graph - y_presets) - 14. - note.size().y) / (210. * k)).clamp(1., cv.tall);
        }
        let y_note = y_graph + 210. * k * cv.tall + 14.;
        let y_hp = y_note + note.size().y + 14.;
        let mut sound: Vec<Vec<usize>> = vec![Vec::new()];
        let mut acc = now_h;
        for (j, l) in laid.iter().enumerate() {
            let rh = 6. + row_h(l);
            if acc + rh > room && sound.last().is_some_and(|v| !v.is_empty()) {
                sound.push(Vec::new());
                acc = 0.;
            }
            sound.last_mut().unwrap().push(j);
            acc += rh;
        }
        let sound_h = sound.iter().enumerate().map(|(q, js)| if q == 0 { now_h } else { 0. } + js.iter().map(|&j| 6. + row_h(&laid[j])).sum::<f32>());
        let heights: Vec<f32> = [y_note + note.size().y - y_presets, hp_block].into_iter().chain(sound_h).collect();
        // (in your order — Customize's Sound page order —: each place's page as made here, the one in sight's)
        let slots = page_slots(&self.knob_list("Sound page order"), sound.len());
        let at_page = slots.get(crate::swipe::at(&ctx, "eq")).copied().unwrap_or(0);
        let tallest = crate::swipe::tall(&ctx, "eq", &slots.iter().map(|&o| heights[o]).collect::<Vec<_>>()); // (the page in sight's, gliding with it: swipe.rs)
        let mut names: Vec<String> = vec!["Presets and bands".into(), "Headphones".into()];
        names.extend((0..sound.len()).map(|q| if sound.len() > 1 { format!("Sound {}", q + 1) } else { "Sound".into() }));
        self.eq.scrolls = false;

        // (down to the bar's top — the presets and bands, the headphones as tall as they are, in a window too small for
        // them over the bar as far as they ever went: ui::panel_max)
        let whole = 38. + head + STRIP + 6. + heights[0].max(heights[1]);
        let most = (crate::ui::panel_max(w, h) + 4.).max(if crate::ui::upright(w, h) { 0. } else { whole.min(h - 80.) });
        let panel = Rect::from_min_size(pos2(w - c.pad - pw, crate::ui::panel_top(w, h)), vec2(pw, (38. + head + STRIP + 6. + tallest).min(most)));
        let view = panel.shrink(1.);
        // (pressed anywhere else: closed, as the page's panels are — the press still does what it lands on)
        if pressed.is_some_and(|at| !panel.contains(at) && !btn.contains(at)) && !self.presets_open() {
            self.panel = None; // (a press in Share's box over it — a preset shared as a code — is the box's: presets.rs)
        }
        // (with a theme on, its own panel if Customize's Sound under a theme says so, and the colours on it: themes/look.rs)
        let own = (self.knob("Sound under a theme") == "The theme's").then(|| crate::themes::look::panel(c, &p, panel, self.still)).flatten();
        let th = own.unwrap_or(th);
        // (the page's .eq: its colour at 96 % — nothing blurred behind it —, a hairline, a deep soft shadow)
        if own.is_some() || crate::themes::look::frost(c, &p, panel, 18., 1.) {
        } else if self.still {
            p.rect_filled(panel, 18., fade(th.bg, 0.96));
            p.rect_stroke(panel, 18., Stroke::new(1., th.hair()), StrokeKind::Inside);
        } else {
            let px = [panel.min.x * ppp, panel.min.y * ppp, panel.width() * ppp, panel.height() * ppp];
            p.add(gfx::Layer::new(None, vec![gfx::Pane { rect: px, prm: [18. * ppp, 0., 0., 2.], tint: [self.pal[0][0], self.pal[0][1], self.pal[0][2], 0.96], ..Default::default() }]).callback(c.s));
        }
        ui.interact(panel, egui::Id::unique("eq-panel"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        let pc = p.with_clip_rect(view);
        let x0 = panel.left() + 19.;
        let top = panel.top() + 19. + BACK;
        let strip = Rect::from_min_size(pos2(x0, top + 42.), vec2(cw, STRIP));
        let area = Rect::from_min_max(pos2(view.left(), strip.bottom() + 6.), pos2(view.right(), view.bottom() - 4.));
        // (the wheel: the headphones' list's, over it on its page; the pages' anywhere else in it)
        let list_r = Rect::from_min_size(pos2(x0, area.top() + y_list_in), vec2(cw, list_h));
        let list_most = (list.len() as f32 * 34.6 - list_h).max(0.);
        let on_list = self.eq.hp_open && list_most > 0. && at_page == 1 && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| list_r.contains(at));
        if on_list {
            self.eq.hp_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.eq.hp_scroll = self.eq.hp_scroll.clamp(0., list_most);
        self.scroll = 0.;
        // (the rows packed into pages anew — a picked profile's sliders under it, Play on's row come or gone —: the page
        // in sight goes along with the row last picked on it, else its first, never left behind on others)
        let pages: Vec<Vec<&'static str>> = sound.iter().map(|js| js.iter().map(|&j| rows[j].0).collect()).collect();
        let page_of = |n: &str| pages.iter().position(|v| v.iter().any(|r| *r == n)).map(|q| 2 + q);
        let was = self.eq.pages.get(at_page.wrapping_sub(2)).filter(|_| pages != self.eq.pages);
        let along = was.and_then(|v| v.iter().find(|r| **r == self.eq.asked).or(v.first())).and_then(|r| page_of(r));
        // (the tests' "page:Name": a page by its name, or the one with a row of that name)
        let wanted = crate::swipe::wanted();
        let go = wanted.as_ref().and_then(|n| names.iter().position(|x| x == n || x.strip_suffix(" 1") == Some(n)).or_else(|| page_of(n))).or(if typed && !words.is_empty() { Some(0) } else { along }); // (what's typed changed: back to the first page)
        // (… to its place in your order; just opened, to the first if Customize's Sound opens on says so)
        let go = go.and_then(|o| slots.iter().position(|s| *s == o)).or((opened && self.knob("Sound opens on") == "The first").then_some(0));
        self.eq.asked = wanted.unwrap_or(std::mem::take(&mut self.eq.asked));
        self.eq.pages = pages;
        // the search line, at Back's right
        crate::pfind::line(ui, &pc, &th, &mut self.icons, "eq", crate::pfind::beside_back(pos2(x0, top - BACK), cw), Some(crate::settings::back_w(&p)), "Find a preset or band", 1.);
        if !words.is_empty() && found == 0 {
            txt("Nothing found", 10., Fam::Mono, th.ink(0.5)).ls(0.12).up().paint(&pc, pos2(x0, area.top() + 8.), Align2::LEFT_CENTER);
        }
        let mut pg = crate::swipe::pager(ui, &p, "eq", area, Some((strip, &th)), &slots.iter().map(|&o| names[o].clone()).collect::<Vec<_>>(), pw, true, !on_list, go, self.t);
        for s in pg.seen.iter_mut() {
            s.i = slots[s.i]; // (each page in sight as it's made here)
        }
        let mut menu_at = None; // (where a preset with its menu open is: the menu under it)
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        // a place to press: the hand over it — None when it's scrolled out of sight
        let press = |ui: &mut egui::Ui, id: String, b: Rect, name: &str| -> Option<egui::Response> {
            let seen = b.intersect(view);
            if !seen.is_positive() {
                return None;
            }
            let r = ui.interact(seen, egui::Id::unique(id), Sense::click());
            ui::keyring(ui, &r, name);
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            Some(r)
        };

        // ---------- Back, atop it all (the page's .panel-back) ----------
        if crate::settings::back(ui, &pc, &th, &mut self.icons, "eq-back", pos2(x0, top - BACK), view, "Back: close Equalizer") {
            self.panel = None;
        }
        // ---------- its name, and On / Off (the words and the switch: one press) ----------
        let on = self.eq.on;
        txt("Equalizer", 28., Fam::SerifI, th.ink).ls(0.).paint(&pc, pos2(x0, top + 14.), Align2::LEFT_CENTER);
        let state = lbl(if on { "On" } else { "Off" }, th.ink).galley(&p);
        let sw = Rect::from_min_size(pos2(x0 + cw - 44., top + 2.), vec2(44., 24.));
        let label = Rect::from_min_max(pos2(sw.left() - 10. - state.size().x, sw.top()), sw.max);
        pc.galley(pos2(label.left(), ui::css_top(&state, sw.center().y - 8.4, Some(16.8))), state, th.ink); // (its letters where the page's are: its line of 16.8 in the row's middle)
        if press(ui, "eq-switch".into(), label, "Equalizer on or off").is_some_and(|r| r.clicked()) {
            acts.push(crate::Act::Eq(Act::Switch));
        }
        // (the knob springs across, a little past and back: the page's cubic-bezier(.3, 1.4, .5, 1))
        let s = ctx.animate_bool_with_time(egui::Id::unique("eq-switch-k"), on, crate::cursor::secs(0.25));
        let along = if on { bez(s, 0.3, 1.4, 0.5, 1.) } else { 1. - bez(1. - s, 0.3, 1.4, 0.5, 1.) };
        let round = crate::themes::look::ends(sw).min(12.);
        if !crate::themes::look::piece(&pc, sw, round, fade(th.a, s), 0., 1.) {
            pc.rect_filled(sw, round, ui::mix(th.hair(), th.a, s));
        }
        let (knob, at) = (ui::mix(th.ink, th.bg, s), pos2(sw.left() + 12. + 20. * along, sw.center().y));
        crate::themes::look::disc(&pc, at, 9., knob, Stroke::NONE);
        crate::themes::look::dome(&pc, at, 9., (round * 0.75).min(9.));

        for s in pg.seen.iter().filter(|s| s.i == 0) {
            let (pc, from) = crate::swipe::begin(ui, &p, area, s);
            let (x0, top) = (x0 + s.dx, area.top() - y_presets);
            // ---------- the presets: the one in force in the mood's colour ----------
            for (name, kind, b) in &chips {
                let b = b.translate(vec2(x0, top + y_presets));
                let sel = if *kind == 2 { naming && self.eq.renaming.is_none() } else { self.eq.preset == *name };
                // (one of yours: its × at its right end, a press of its own)
                let xr = Rect::from_min_max(pos2(b.right() - 26., b.top()), b.max);
                let body = if *kind == 1 { Rect::from_min_max(b.min, pos2(xr.left(), b.bottom())) } else { b };
                let id = match kind {
                    0 => format!("eq-preset-{name}"),
                    1 => format!("eq-mine-{name}"),
                    _ => "eq-add".into(),
                };
                let Some(r) = press(ui, id, body, if *kind == 2 { "Add your own preset" } else { name }) else { continue };
                if *kind < 2 && r.secondary_clicked() {
                    acts.push(crate::Act::Eq(Act::Menu(Some(name.clone())))); // (its own menu: Rename, Move, Share; Hide)
                }
                if self.eq.menu.as_ref() == Some(name) {
                    menu_at = Some(b);
                }
                let x = (*kind == 1).then(|| press(ui, format!("eq-mine-x-{name}"), xr, &format!("Remove {name}"))).flatten();
                let x_over = x.as_ref().is_some_and(|x| x.hovered());
                let over = ctx.animate_bool_with_time(egui::Id::unique(("eq-preset-h", *kind, name.as_str())), r.hovered() || x_over, crate::cursor::secs(0.2));
                let ink = crate::themes::look::bead(&pc, &th, b, sel, over, true).unwrap_or_else(|| {
                    pc.rect_stroke(b, crate::themes::look::ends(b), Stroke::new(1., if sel { th.a } else { ui::mix(th.hair(), fade(th.a, 0.6), over) }), StrokeKind::Inside);
                    if sel { th.a } else { th.ink }
                });
                let t = txt(name, 10., Fam::Mono, ink).ls(0.1).up();
                let cy = b.center().y;
                match kind {
                    0 => {
                        t.paint(&pc, b.center(), Align2::CENTER_CENTER);
                    }
                    1 => {
                        t.paint(&pc, pos2(b.left() + 13., cy), Align2::LEFT_CENTER);
                        let (c, s) = (pos2(b.right() - 17., cy), 3.5);
                        let st = Stroke::new(1.2, if !x_over { ink.gamma_multiply(0.6) } else if crate::themes::look::glass() { ink } else { th.a }); // (glass: a picked one is all the mood's colour)
                        pc.line_segment([c + vec2(-s, -s), c + vec2(s, s)], st);
                        pc.line_segment([c + vec2(-s, s), c + vec2(s, -s)], st);
                    }
                    _ => {
                        let c = pos2(b.left() + 17., cy);
                        let st = Stroke::new(1.2, ink);
                        pc.line_segment([c + vec2(-4., 0.), c + vec2(4., 0.)], st);
                        pc.line_segment([c + vec2(0., -4.), c + vec2(0., 4.)], st);
                        t.paint(&pc, pos2(b.left() + 27., cy), Align2::LEFT_CENTER);
                    }
                }
                if x.is_some_and(|x| x.clicked()) {
                    acts.push(crate::Act::Eq(Act::Remove(name.clone())));
                } else if r.clicked() {
                    acts.push(crate::Act::Eq(match kind {
                        2 if naming => Act::Name(None),
                        2 => Act::Name(Some(self.eq_new_name())),
                        _ => Act::Preset(name.clone()),
                    }));
                }
            }
            // ---------- Add's line: the name (a plain one to start), Add, Cancel ----------
            if naming {
                let y = top + y_presets + name_y;
                let main_w = if self.eq.renaming.is_some() { "Rename" } else { "Add" }; // (Rename's box: the same, its button so named)
                let (aw, nw) = (chip_w(main_w, 26.), chip_w("Cancel", 26.));
                let add = Rect::from_min_size(pos2(x0 + cw - nw - 6. - aw, y), vec2(aw, 30.));
                let cancel = Rect::from_min_size(pos2(x0 + cw - nw, y), vec2(nw, 30.));
                let field = Rect::from_min_max(pos2(x0, y + 6.), pos2(add.left() - 14., y + 24.));
                let font = egui::FontId::new(15., egui::FontFamily::Proportional);
                let hint = egui::RichText::new("Name it").font(font.clone()).color(th.ink(0.4));
                let mut name = self.eq.naming.clone().unwrap_or_default();
                let resp = ui
                    .scope(|ui| {
                        crate::pages::field_look(ui, &th);
                        ui.set_clip_rect(view);
                        ui.put(field, egui::TextEdit::singleline(&mut name).id(egui::Id::unique("eq-name")).font(font.clone()).text_color(th.ink).char_limit(30).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(field.width()).hint_text(hint))
                    })
                    .inner;
                if std::mem::take(&mut self.eq.name_focus) {
                    resp.request_focus();
                }
                if resp.changed() {
                    acts.push(crate::Act::Eq(Act::Name(Some(name))));
                }
                pc.hline(field.x_range(), y + 28.5, Stroke::new(1., th.a));
                let enter = resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                for (r, w, id, act) in [(add, main_w, "eq-name-add", Act::Keep), (cancel, "Cancel", "eq-name-cancel", Act::Name(None))] {
                    let Some(hr) = press(ui, id.into(), r, w) else { continue };
                    let over = ctx.animate_bool_with_time(egui::Id::unique(("eq-name-h", id)), hr.hovered(), crate::cursor::secs(0.2));
                    let main = id == "eq-name-add";
                    let ink = crate::themes::look::bead(&pc, &th, r, main, over, true).unwrap_or_else(|| {
                        pc.rect_stroke(r, crate::themes::look::ends(r), Stroke::new(1., if main { th.a } else { ui::mix(th.hair(), fade(th.a, 0.6), over) }), StrokeKind::Inside);
                        if main { th.a } else { th.ink }
                    });
                    txt(w, 10., Fam::Mono, ink).ls(0.1).up().paint(&pc, r.center(), Align2::CENTER_CENTER);
                    if hr.clicked() || main && enter {
                        acts.push(crate::Act::Eq(act));
                    }
                }
            }

            crate::swipe::end(ui, &p, area, s, from);
        }
        for s in pg.seen.iter().filter(|s| s.i == 0) {
            let (pc, from) = crate::swipe::begin(ui, &p, area, s);
            let (x0, top) = (x0 + s.dx, area.top() - y_presets);
            // ---------- the graph: its lines, the curve over its glow and the shade under it, a point on each band ----------
            let g0 = pos2(x0, top + y_graph);
            let at = |x: f32, y: f32| g0 + vec2(x * k, y * k * cv.tall);
            let graph = Rect::from_min_size(g0, vec2(cw, 210. * k * cv.tall));
            if s.dx == 0. {
                self.eq.graph = Some(graph);
            }
            let dim = if on { 1. } else { 0.3 }; // (off: the curve, its shade, its points and their values faint)
            for y in [20., 170.] {
                pc.line_segment([at(0., y), at(600., y)], Stroke::new(k, th.hair()));
            }
            pc.extend(egui::Shape::dashed_line(&[at(0., 95.), at(600., 95.)], Stroke::new(k, th.ink(0.3)), 3. * k, 5. * k));
            let gt = |pc: &egui::Painter, s: &str, x: f32, y: f32, col: Color32, al: Align2| {
                let g = txt(s, 10. * k, Fam::Mono, col).w(500.).ls(0.06).galley(&p);
                let r = al.anchor_size(at(x, y), g.size());
                pc.galley(pos2(r.left(), at(x, y).y - base(&g)), g, col);
            };
            for (s, y) in [("+12", 16.), ("0", 91.), ("−12", 166.)] {
                gt(&pc, s, 4., y, th.ink(0.65), Align2::LEFT_TOP);
            }
            let line: Vec<Pos2> = if cv.straight { straight(&self.eq.g) } else { curve(&self.eq.g, 16) }.into_iter().map(|q| at(q.x, q.y)).collect();
            // (the shade: the mood's colour at 35 % at the curve's highest point, nothing at the graph's foot)
            let hi = line.iter().map(|q| q.y).fold(f32::INFINITY, f32::min);
            let foot = at(0., 210.).y;
            let shade = |y: f32| fade(cv.col, cv.shade * dim * ((foot - y) / (foot - hi).max(1.)).clamp(0., 1.));
            let mut m = egui::Mesh::default();
            for (i, q) in line.iter().enumerate() {
                m.colored_vertex(*q, shade(q.y));
                m.colored_vertex(pos2(q.x, foot), Color32::TRANSPARENT);
                if i > 0 {
                    let j = 2 * i as u32;
                    m.add_triangle(j - 2, j - 1, j);
                    m.add_triangle(j - 1, j + 1, j);
                }
            }
            pc.add(egui::Shape::mesh(m));
            // (the headphones' correction, dashed under the bands: what it does to each frequency)
            if has_hp {
                let f: Vec<(String, f64, f64, f64)> = hp["filters"].as_array().map_or(Vec::new(), |a| a.iter().map(|x| (x[0].as_str().unwrap_or("").to_string(), x[1].as_f64().unwrap_or(1000.), x[2].as_f64().unwrap_or(0.), x[3].as_f64().unwrap_or(0.7))).collect());
                let pts: Vec<Pos2> = hp_curve(hp["pre"].as_f64().unwrap_or(0.), &f).into_iter().map(|q| at(q.x, q.y)).collect();
                pc.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.5 * k, th.ink(0.5)), 4. * k, 5. * k));
            }
            // (its glow: the page's drop-shadow — 6 of the graph's px, the mood's colour at 60 % — as bands of faint line)
            for (half, a) in [(7.5f32, 0.005f32), (6., 0.017), (4.5, 0.043), (3., 0.068), (1.5, 0.058)].into_iter().filter(|_| cv.glow) {
                pc.line(line.clone(), Stroke::new(2. * half * k, fade(cv.col, a * dim)));
            }
            pc.line(line, Stroke::new(2.5 * k, fade(cv.col, dim)));
            // the points: dragged up and down (the band nearest the press); one with the keys' focus nudged by them
            let near = pointer.filter(|q| graph.contains(*q) && view.contains(*q));
            for i in 0..10 {
                let (x, y) = (eqx(i), eqy(self.eq.g[i]));
                let c = at(x, y);
                let nr = ui.interact(Rect::from_center_size(c, vec2(22. * k, 22. * k)).intersect(view), egui::Id::unique(("eq-band", i)), Sense::focusable_noninteractive());
                let focus = nr.has_focus();
                if focus {
                    ctx.memory_mut(|m| m.set_focus_lock_filter(nr.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
                    let (up, down, home, big) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::Home), i.modifiers.shift));
                    let step = if up { 1. } else if down { -1. } else { 0. } * if big { 3. } else { 1. };
                    if step != 0. || home {
                        acts.push(crate::Act::Eq(Act::Band(i, if home { 0. } else { (self.eq.g[i] + step).clamp(-12., 12.) }, true)));
                    }
                }
                let (rad, grow) = cv.point;
                let hot = focus || self.eq.drag == Some(i) || near.is_some_and(|q| q.distance(c) <= (rad + 1.) * k) || (!words.is_empty() && band_hit[i]);
                let dim = if band_hit[i] { dim } else { dim * 0.25 }; // (searching: the bands not named so, faint)
                let r = ctx.animate_bool_with_time(egui::Id::unique(("eq-band-h", i)), hot, crate::cursor::secs(0.15));
                let v = self.eq.g[i];
                // (its value over it: always, only while it's pointed at — coming as it grows —, or never)
                let shown = [0., r, 1.][cv.values.min(2) as usize];
                if shown > 0. {
                    gt(&pc, &format!("{}{v}", if v > 0. { "+" } else { "" }), x, y - (8. + rad) / cv.tall, fade(cv.col, dim * shown), Align2::CENTER_TOP);
                }
                gt(&pc, LABELS[i], x, 204., fade(th.ink(0.65), if band_hit[i] { 1. } else { 0.3 }), Align2::CENTER_TOP);
                let fill = th.bg;
                pc.circle(c, (rad + grow * r) * k, fade(fill, dim), Stroke::new(2.5 * k, fade(ui::mix(cv.col, th.ink, r), dim)));
            }
            if graph.intersect(view).is_positive() {
                let gr = ui.interact(graph.intersect(view), egui::Id::unique("eq-graph"), Sense::CLICK | Sense::DRAG);
                if gr.hovered() || gr.dragged() {
                    ctx.set_cursor_icon(if gr.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                }
                if gr.is_pointer_button_down_on() {
                    if let Some(q) = ctx.input(|i| i.pointer.latest_pos()) {
                        let (sx, sy) = ((q.x - g0.x) / k, (q.y - g0.y) / (k * cv.tall));
                        let i = *self.eq.drag.get_or_insert(band_at(sx));
                        if eqg(sy) != self.eq.g[i] || self.eq.preset != "Custom" || !on {
                            acts.push(crate::Act::Eq(Act::Band(i, eqg(sy), false)));
                        }
                    }
                } else if let Some(i) = self.eq.drag.take() {
                    acts.push(crate::Act::Eq(Act::Band(i, self.eq.g[i], true))); // (let go: kept)
                }
            }
            pc.galley(pos2(x0, top + y_note), note.clone(), th.ink(0.5));

            crate::swipe::end(ui, &p, area, s, from);
        }
        for s in pg.seen.iter().filter(|s| s.i == 1) {
            let (pc, from) = crate::swipe::begin(ui, &p, area, s);
            let (x0, top) = (x0 + s.dx, area.top() - y_hp);
            // ---------- the headphones' correction ----------
            let hy = top + y_hp;
            pc.hline(x0..=x0 + cw, hy + 0.5, Stroke::new(1., th.hair()));
            let mid = hy + 13. + hp_h * 0.5;
            pc.galley(pos2(x0, ui::css_top(&hp_k, mid - 8.4, Some(16.8))), hp_k.clone(), th.ink);
            let nx = x0 + hp_k.size().x + tr + 12.;
            let ny = mid - (hp_b.size().y + 3. + hp_s.size().y) * 0.5;
            pc.galley(pos2(nx, ui::css_top(&hp_b, ny, None)), hp_b.clone(), th.ink);
            pc.galley(pos2(nx, ui::css_top(&hp_s, ny + hp_b.size().y + 3., None)), hp_s.clone(), th.ink(0.55));
            // its buttons, at the right: Pick yours (Change, once some are picked), and Off — a link, its line a third under it
            // and all of it under the pointer
            let off_r = Rect::from_min_size(pos2(x0 + cw - off.size().x - tr, mid - 14.4), vec2(off.size().x + tr, 28.8));
            let pb = Rect::from_min_size(pos2(if has_hp { off_r.left() - 14. } else { x0 + cw } - pick.size().x - tr - 32., mid - 18.4), vec2(pick.size().x + tr + 32., 36.8));
            if press(ui, "eq-hp-pick".into(), pb, if has_hp { "Change" } else { "Pick yours" }).is_some_and(|r| r.clicked()) {
                acts.push(crate::Act::Eq(Act::HpOpen));
            }
            let ink = crate::themes::look::ghost(&pc, &th, pb);
            pc.add(egui::epaint::TextShape::new(pos2(pb.left() + 14., ui::css_top(&pick, pb.center().y - 8.4, Some(16.8))), pick.clone(), ink).with_override_text_color(ink));
            if has_hp {
                let r = press(ui, "eq-hp-off".into(), off_r, "Off");
                let over = ctx.animate_bool_with_time(egui::Id::unique("eq-hp-off-h"), r.as_ref().is_some_and(|r| r.hovered()), crate::cursor::secs(0.5));
                pc.galley(pos2(off_r.left(), ui::css_top(&off, off_r.center().y - 8.4, Some(16.8))), off.clone(), th.ink);
                pc.hline(off_r.left()..=off_r.left() + off.size().x * (0.3 + 0.7 * over), off_r.bottom() - 1.5, Stroke::new(1., th.ink));
                if r.is_some_and(|r| r.clicked()) {
                    acts.push(crate::Act::Eq(Act::HpOff));
                }
            }
            let mut y = hy + 13. + hp_h;
            // how strong: a row as Settings' − and + (held down, they keep counting), inside the block's 10 at each side
            if has_hp {
                y += 10. + 6.;
                pc.hline(x0..=x0 + cw, y + 0.5, Stroke::new(1., th.hair()));
                let lx = x0 + 10.;
                lbl("Correction strength", th.ink).line(&pc, pos2(lx, y + 13.), 16.8);
                let (v, by) = ((self.hp_strength() * 100.).round() as i32, y + 37.8);
                let mut held = false;
                for (dir, bx, sign, word) in [(-1, 0., "−", "less"), (1, 115.3, "+", "more")] {
                    let b = Rect::from_min_size(pos2(lx + bx, by), vec2(40., 40.));
                    let on = if dir < 0 { v > 0 } else { v < 100 };
                    let Some(hr) = press(ui, format!("eq-hp-{word}"), b, &format!("Correction strength: {word}")) else { continue };
                    if !on && hr.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::Default);
                    }
                    let over = ctx.animate_bool_with_time(egui::Id::unique(("eq-hp-h", word)), on && hr.hovered(), crate::cursor::secs(0.2));
                    let ink = crate::themes::look::bead(&pc, &th, b, false, over, on).unwrap_or_else(|| {
                        crate::themes::look::disc(&pc, b.center(), 19.5, Color32::TRANSPARENT, Stroke::new(1., ui::mix(th.hair(), th.a, over)));
                        fade(ui::mix(th.ink, th.a, over), if on { 1. } else { 0.35 })
                    });
                    txt(sign, 20., Fam::Mono, ink).w(400.).ls(0.).paint(&pc, b.center(), Align2::CENTER_CENTER);
                    if on && hr.is_pointer_button_down_on() {
                        held = true;
                        let step = match self.hold {
                            Some((d, due, n)) if d == dir => (self.t >= due).then(|| (if n > 5 { 5 } else { 1 }, n + 1, 0.11)),
                            _ => Some((1, 0, 0.45)),
                        };
                        if let Some((by_, n, wait)) = step {
                            self.hold = Some((dir, self.t + wait, n));
                            acts.push(crate::Act::Set("Correction strength", (v + dir * by_).clamp(0, 100).to_string()));
                        }
                    }
                }
                if !held {
                    self.hold = None;
                }
                txt(&format!("{v}%"), 15., Fam::Mono, th.a).w(500.).ls(0.).paint(&pc, pos2(lx + 54. + 47.3 * 0.5, by + 20.), Align2::CENTER_CENTER);
                pc.galley(pos2(lx, ui::css_top(&st_note, by + 48., None)), st_note.clone(), th.ink(0.5));
                y += 1. + 12. + 16.8 + 8. + 40. + 8. + st_note.size().y + 4.;
            }
            // the list: its box (what's typed, a line in the mood's colour under it), how it's going, the models
            if self.eq.hp_open {
                y += 10.;
                let field = Rect::from_min_size(pos2(x0, y + 8.), vec2(cw, 18.));
                let (ink, font) = (th.ink, egui::FontId::new(15., egui::FontFamily::Proportional));
                let mut look = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _w: f32| {
                    let mut f = egui::TextFormat { font_id: egui::FontId::new(15., egui::FontFamily::Proportional), color: ink, extra_letter_spacing: 0.45, ..Default::default() };
                    f.coords = eframe::epaint::text::VariationCoords::new([(b"wght", 400.)]);
                    ui.fonts_mut(|fo| fo.layout_job(egui::text::LayoutJob::single_section(text.as_str().to_string(), f)))
                };
                let hint = egui::RichText::new("Your headphones (Sony WH-1000XM5, AirPods Pro…)").font(font.clone()).color(th.ink(0.4));
                let resp = ui
                    .scope(|ui| {
                        crate::pages::field_look(ui, &th);
                        ui.set_clip_rect(view);
                        ui.put(field, egui::TextEdit::singleline(&mut self.eq.hp_q).font(font.clone()).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(cw).hint_text(hint).layouter(&mut look))
                    })
                    .inner;
                if std::mem::take(&mut self.eq.hp_focus) {
                    resp.request_focus();
                }
                if resp.changed() {
                    (self.eq.hp_note, self.eq.hp_scroll) = (None, 0.);
                    if matches!(self.eq.hp_index, Some(Err(_))) {
                        self.hp_ask_index(); // (each letter typed asks again, as the page's does, till it comes)
                    }
                }
                pc.hline(x0..=x0 + cw, y + 34.5, Stroke::new(1., th.a));
                y += 35. + 10.;
                if note_h > 0. {
                    pc.galley(pos2(x0, y), note_g.clone(), th.ink(0.6));
                }
                // the models: each a press (its name, whose measurement) and a star; the pointer's under the mood's colour
                let lr = Rect::from_min_size(pos2(x0, y + note_h + 10.), vec2(cw, list_h));
                let clip = lr.intersect(view);
                let pl = p.with_clip_rect(clip);
                let fav = self.hp_favs();
                for (i, m) in list.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(x0, lr.top() + i as f32 * 34.6 - self.eq.hp_scroll), vec2(cw, 34.6));
                    // (in sight, and the one just past either edge, unseen: Tab reaches it, brought into view)
                    if !r.intersects(clip.expand2(vec2(0., 35.))) || !clip.is_positive() {
                        continue;
                    }
                    let keys = ui::keys_at(&ctx);
                    let item = Rect::from_min_max(r.min, pos2(r.right() - 36., r.bottom() - 1.));
                    let star = Rect::from_min_max(pos2(r.right() - 36., r.top()), pos2(r.right(), r.bottom() - 1.));
                    let ir = ui.interact(item.intersect(clip), egui::Id::unique(("eq-hp-item", &m.1)), Sense::click());
                    ui::keyring(ui, &ir, &m.0);
                    let hot = ir.hovered() || ir.has_focus();
                    if hot {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        pl.rect_filled(item, 0., th.a);
                    }
                    let col = if hot { th.bg } else { th.ink };
                    let by_g = txt(&m.2, 9., Fam::Mono, col).ls(0.12).up().galley(&p);
                    let name_g = txt(&m.0, 11., Fam::Mono, col).w(500.).max(item.width() - 24. - by_g.size().x).galley(&p);
                    let line = item.center().y - name_g.size().y * 0.5 + base(&name_g);
                    pl.galley(pos2(item.left() + 6., line - base(&name_g)), name_g, col);
                    pl.galley(pos2(item.right() - 6. - by_g.size().x, line - base(&by_g)), by_g, fade(col, 0.5));
                    if ir.clicked() {
                        acts.push(crate::Act::Eq(Act::HpPick(m.clone())));
                    }
                    let starred = fav.iter().any(|f| f.0 == m.0);
                    let sr = ui.interact(star.intersect(clip), egui::Id::unique(("eq-hp-star", &m.1)), Sense::click());
                    ui::keyring(ui, &sr, &format!("Star {}", m.0));
                    if sr.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let o = if starred || sr.hovered() || sr.has_focus() { 1. } else { 0.4 };
                    self.icons.paint(&pl, if starred { &STARRED } else { &STAR }, star.center(), 16., fade(if starred { th.a } else { th.ink }, o));
                    if sr.clicked() {
                        acts.push(crate::Act::Eq(Act::HpStar(m.clone())));
                    }
                    pl.hline(r.left()..=r.right(), r.bottom() - 0.5, Stroke::new(1., th.hair()));
                    if ui::keys_came(&ctx, keys) {
                        self.eq.hp_scroll += ui::into_view(r, clip);
                    }
                }
            }

            crate::swipe::end(ui, &p, area, s, from);
        }
        for s in pg.seen.iter().filter(|s| s.i >= 2) {
            let (pc, from) = crate::swipe::begin(ui, &p, area, s);
            let (x0, top) = (x0 + s.dx, area.top());
            // ---------- the rows: a hairline over each, its name, its choices, its note ----------
            let mut y = top;
            if let Some(g) = now_g.clone().filter(|_| s.i == 2) {
                pc.galley(pos2(x0, y), g, th.ink(0.7));
                y += now_h;
            }
            for (_, ((label, names, cur, _), l)) in rows.iter().zip(&laid).enumerate().filter(|(j, _)| sound[s.i - 2].contains(j)) {
                y += 6.;
                let rh = row_h(l);
                if y > view.bottom() || y + rh < view.top() {
                    y += rh;
                    continue;
                }
                pc.hline(x0..=x0 + cw, y + 0.5, Stroke::new(1., th.hair()));
                lbl(label, th.ink).line(&pc, pos2(x0, y + 13.), 16.8);
                for (name, b) in names.iter().zip(&l.0) {
                    let b = b.translate(vec2(x0, y + 37.8));
                    let sel = cur == name;
                    let Some(r) = press(ui, format!("eq-{label}-{name}"), b, &format!("{label}: {name}")) else { continue };
                    let over = ctx.animate_bool_with_time(egui::Id::unique(("eq-row-h", *label, name.as_str())), r.hovered(), crate::cursor::secs(0.2));
                    let ink = crate::themes::look::bead(&pc, &th, b, sel, over, true).unwrap_or_else(|| {
                        pc.rect_filled(b, crate::themes::look::ends(b), fade(th.ink, 0.06 * over));
                        pc.rect_stroke(b, crate::themes::look::ends(b), Stroke::new(1., if sel { th.a } else { th.hair() }), StrokeKind::Inside);
                        if sel { th.a } else { th.ink }
                    });
                    txt(name, 10., Fam::Mono, ink).ls(0.1).up().paint(&pc, b.center(), Align2::CENTER_CENTER);
                    if r.clicked() {
                        acts.push(crate::Act::Set(label, name.clone()));
                    }
                }
                if *label == "Audio profile" {
                    // its sliders: the name, a ball on a track (the mood's colour up to it, no glow — as the Story maker's),
                    // the value; dragged, pressed or the arrow keys
                    for (i, (kn, v)) in knobs.iter().enumerate() {
                        let cy = y + 37.8 + l.1 - tune_h + 6. + 30. * i as f32 + 15.;
                        txt(&kn.name, 10., Fam::Mono, th.ink(0.75)).ls(0.1).up().paint(&pc, pos2(x0, cy), Align2::LEFT_CENTER);
                        let shown = match kn.unit {
                            "%" => format!("{:.0} %", v * 100.),
                            "ratio" => format!("{v:.1} : 1"),
                            _ => format!("{v:+.1} dB"),
                        };
                        txt(&shown, 11., Fam::Mono, th.ink(0.75)).paint(&pc, pos2(x0 + cw, cy), Align2::RIGHT_CENTER);
                        let (kr, tx) = (9., x0 + 170.);
                        let tw = (cw - 170. - 74. - 2. * kr).max(40.);
                        let f = ((v - kn.lo) / (kn.hi - kn.lo)).clamp(0., 1.) as f32;
                        let track = Rect::from_min_size(pos2(tx + kr, cy - 2.), vec2(tw, 4.));
                        pc.rect_filled(track, 2., th.hair());
                        pc.rect_filled(Rect::from_min_max(track.min, pos2(track.left() + tw * f, track.bottom())), 2., th.a);
                        let ball = pos2(track.left() + tw * f, cy);
                        pc.circle_filled(ball, 8., th.a);
                        pc.circle_stroke(ball, 8., Stroke::new(1.5, th.bg));
                        crate::themes::look::dome(&pc, ball, 8., 999.);
                        let hit = Rect::from_min_max(pos2(tx, cy - 14.), pos2(tx + tw + 2. * kr, cy + 14.)).intersect(view);
                        if hit.height() <= 0. {
                            continue;
                        }
                        let r = ui.interact(hit, egui::Id::unique(("eq-tune", kn.key)), Sense::click_and_drag());
                        crate::cursor::hand(&r);
                        let mut to = *v;
                        // (held: the value under the pointer — the pages kept still under it, as the graph's points do)
                        if r.is_pointer_button_down_on() || r.clicked() {
                            crate::swipe::hold(&ctx);
                            if let Some(at) = ctx.input(|i| i.pointer.latest_pos()) {
                                to = kn.lo + ((at.x - track.left()) / tw).clamp(0., 1.) as f64 * (kn.hi - kn.lo);
                            }
                        }
                        to += ui::slider_keys(ui, &r, kn.step as f32, (kn.step * 10.) as f32) as f64;
                        let to = (to.clamp(kn.lo, kn.hi) / kn.step).round() * kn.step;
                        if (to - v).abs() > kn.step * 0.5 {
                            acts.push(crate::Act::Set(TUNE, format!("{}={to}", kn.key)));
                        }
                        ui::keyring(ui, &r, &format!("{label}: {}", kn.name));
                    }
                }
                if cur == crate::mood::OWN {
                    // Your own: − and + (held down, they keep counting) — the timer's minutes, or the wake-up's hour and minute
                    let ((mins, at), by, drift) = (self.mood_own(), y + 37.8 + l.1 - OWN_H + 6., *label == "Drift off");
                    let parts = if drift { vec![(mins.round(), format!("{} min", mins.round()))] } else { vec![((at / 60) as f64, format!("{:02}", at / 60)), ((at % 60) as f64, format!("{:02}", at % 60))] };
                    let (gap, mut held) = (if drift { 130. } else { 88. }, false);
                    for (k, (v, shown)) in parts.iter().enumerate() {
                        let gx = x0 + 150. * k as f32;
                        for (dir, bx, sign, word) in [(-1, 0., "−", "less"), (1, gap, "+", "more")] {
                            let b = Rect::from_min_size(pos2(gx + bx, by), vec2(40., 40.));
                            let Some(hr) = press(ui, format!("eq-own-{label}-{k}-{word}"), b, &format!("{label}: {word}")) else { continue };
                            let over = ctx.animate_bool_with_time(egui::Id::unique(("eq-own-h", *label, k, word)), hr.hovered(), crate::cursor::secs(0.2));
                            let ink = crate::themes::look::bead(&pc, &th, b, false, over, true).unwrap_or_else(|| {
                                crate::themes::look::disc(&pc, b.center(), 19.5, Color32::TRANSPARENT, Stroke::new(1., ui::mix(th.hair(), th.a, over)));
                                ui::mix(th.ink, th.a, over)
                            });
                            txt(sign, 20., Fam::Mono, ink).w(400.).ls(0.).paint(&pc, b.center(), Align2::CENTER_CENTER);
                            let key = hr.clicked() && !hr.clicked_by(egui::PointerButton::Primary); // (Enter on it: one step)
                            if key || hr.is_pointer_button_down_on() {
                                let id = (k * 2 + usize::from(dir > 0)) as u8;
                                let step = match self.eq.own_hold {
                                    _ if key => Some((1., 0, 0.)),
                                    Some((d, due, n)) if d == id => (self.t >= due).then(|| (if n > 5 { 5. } else { 1. }, n + 1, 0.11)),
                                    _ => Some((1., 0, 0.45)),
                                };
                                if !key {
                                    held = true;
                                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                                }
                                if let Some((by_, n, wait)) = step {
                                    self.eq.own_hold = Some((id, self.t + wait, n)).filter(|_| !key);
                                    // (minutes: 1 to 600; the hour and the minute go round)
                                    let to = v + dir as f64 * by_;
                                    acts.push(crate::Act::Set(label, match (drift, k) {
                                        (true, _) => format!("{} {} min", crate::mood::OWN, to.clamp(1., 600.)),
                                        (_, 0) => format!("{} {}", crate::mood::OWN, crate::mood::hhmm(to.rem_euclid(24.) as u32 * 60 + at % 60)),
                                        _ => format!("{} {}", crate::mood::OWN, crate::mood::hhmm(at / 60 * 60 + to.rem_euclid(60.) as u32)),
                                    }));
                                }
                            }
                        }
                        txt(shown, 15., Fam::Mono, th.a).w(500.).ls(0.).paint(&pc, pos2(gx + 20. + gap * 0.5, by + 20.), Align2::CENTER_CENTER);
                    }
                    if !drift {
                        txt(":", 15., Fam::Mono, th.a).w(500.).paint(&pc, pos2(x0 + 139., by + 20.), Align2::CENTER_CENTER);
                    }
                    if !held {
                        self.eq.own_hold = None;
                    }
                }
                pc.galley(pos2(x0, ui::css_top(&l.2, y + 37.8 + l.1 + 8., None)), l.2.clone(), th.ink(0.5)); // (its letters where the page's are)
                y += rh;
            }
            crate::swipe::end(ui, &p, area, s, from);
        }
        // ---------- a preset's own menu, over it all under its preset (its preset gone from sight: shut) ----------
        match (self.eq.menu.clone(), menu_at) {
            (Some(name), Some(at)) => self.eq_menu(ui, c, &th, view, at, &name, acts),
            (Some(_), None) => self.eq.menu = None,
            _ => {}
        }
    }

    // a preset's menu (a right-click on it), as the app's menus are (folderpics.rs): its name, then yours' Rename…, Move
    // earlier, Move later, Share as a code — the app's one's Hide. A press anywhere else, or Esc, shuts it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn eq_menu(&mut self, ui: &mut egui::Ui, c: &Cx, th: &ui::Th, view: Rect, at: Rect, name: &str, acts: &mut Vec<crate::Act>) {
        let ctx = c.ctx.clone();
        let mine = self.eq_mine();
        let Some(i) = mine.iter().position(|m| m.0 == name).map(Some).or(PRESETS.iter().any(|p| p.0 == name).then_some(None)) else {
            self.eq.menu = None;
            return;
        };
        let n = name.to_string();
        let items: Vec<(&'static crate::icons::Icon, &str, Act, bool)> = match i {
            Some(i) => vec![
                (&crate::icons::FULL, "Rename\u{2026}", Act::Rename(n.clone()), true),
                (&crate::icons::BACK, "Move earlier", Act::Move(n.clone(), true), i > 0),
                (&LATER, "Move later", Act::Move(n.clone(), false), i + 1 < mine.len()),
                (&crate::icons::QR, "Share as a code", Act::Share(n), true),
            ],
            None => vec![(&crate::icons::MINUS, "Hide", Act::Hide(n), true)],
        };
        let mw = (view.width() - 16.).min(260.);
        let head = 66.95 + 2.;
        let mh = 16. + head + items.len() as f32 * 38.8 - 2.;
        let left = at.left().min(view.right() - mw - 8.).max(view.left() + 8.);
        let top = if at.bottom() + 6. + mh <= view.bottom() - 8. { at.bottom() + 6. } else { (at.top() - 6. - mh).max(view.top() + 8.) };
        let r = Rect::from_min_size(pos2(left, top), vec2(mw, mh));
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if esc || ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }).is_some_and(|q| !r.contains(q)) {
            self.eq.menu = None;
            return;
        }
        let p = c.p.with_clip_rect(view);
        if !crate::themes::look::frost(c, &p, r, 16., 1.) {
            crate::pages::shadow(&p, r, 16., 30., 80., 0.6);
            p.rect_filled(r, 16., fade(th.bg, 0.96));
            p.rect_stroke(r, 16., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        ui.interact(r, egui::Id::unique("eq-menu"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        let iw = mw - 16.;
        let pm = p.with_clip_rect(r.shrink(1.).intersect(view));
        let mut y = r.top() + 8.;
        txt(name, 21., Fam::SerifI, th.ink).max(iw - 20.).paint(&pm, pos2(r.left() + 18., y + 8. + 12.075), Align2::LEFT_CENTER);
        lbl(if i.is_some() { "Your preset" } else { "The app's preset" }, th.ink(0.55)).max(iw - 20.).paint(&pm, pos2(r.left() + 18., y + 8. + 24.15 + 3. + 8.4), Align2::LEFT_CENTER);
        pm.hline(r.left() + 8.0..=r.left() + 8. + iw, y + 62.45, Stroke::new(1., th.hair()));
        y += head;
        for (k, (ic, words, act, can)) in items.into_iter().enumerate() {
            let ir = Rect::from_min_size(pos2(r.left() + 8., y), vec2(iw, 36.8));
            y += 38.8;
            let hr = ui.interact(ir.intersect(view), egui::Id::unique(("eq-menu-i", k)), Sense::click());
            ui::keyring(ui, &hr, words);
            if hr.hovered() && can {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let on = crate::screen::css(&ctx, egui::Id::unique(("eq-menu-h", k)), hr.hovered() && can, 0.2, crate::island::EASE); // (.mi: .2 s, CSS's ease)
            crate::themes::look::band(&pm, th, ir, 10., on);
            let o = if can { 1. } else { 0.35 }; // (the first can't go earlier, the last later: faint)
            self.icons.paint(&pm, ic, pos2(ir.left() + 19., ir.center().y), 16., fade(th.a, o));
            lbl(words, fade(th.ink, o)).max(ir.width() - 50.).paint(&pm, pos2(ir.left() + 40., ir.center().y), Align2::LEFT_CENTER);
            if hr.clicked() && can {
                acts.push(crate::Act::Eq(act));
            }
        }
    }
}

// the Sound panel's pages in `order` (Customize's Sound page order: knobs/sound.rs) — each place's page as eq_panel makes
// them: 0 the presets and bands, 1 the headphones, 2… its `n` Sound pages, together
fn page_slots(order: &[&str], n: usize) -> Vec<usize> {
    let order = if order.len() == PAGES.len() { order } else { &PAGES[..] };
    order.iter().flat_map(|p| match *p {
        "Presets and bands" => 0..1,
        "Headphones" => 1..2,
        _ => 2..2 + n,
    })
    .collect()
}

// Move later's arrow (the app's Back, turned round)
static LATER: crate::icons::Icon = crate::icons::Icon { w: 24., h: 24., sw: 1.7, round: true, parts: &[crate::icons::P::S("M9.5 5.5L16 12l-6.5 6.5")] };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_and_the_presets_are_the_pages() {
        // the bands' places, a gain's height and back (in half dBs, halves rounded up as the page's Math.round does)
        assert_eq!((0..10).map(eqx).collect::<Vec<_>>(), [44., 101., 158., 215., 272., 328., 385., 442., 499., 556.]);
        assert_eq!((eqy(12.), eqy(0.), eqy(-12.)), (20., 95., 170.));
        assert_eq!([eqg(95.), eqg(20.), eqg(0.), eqg(210.), eqg(97.), eqg(102.8125), eqg(87.1875)], [0., 12., 12., -12., -0.5, -1., 1.5]);
        assert!((-24..=24).map(|h| h as f32 / 2.).all(|g| eqg(eqy(g)) == g), "every half dB is where it's drawn");
        // a press finds the nearest band's column
        assert_eq!([band_at(0.), band_at(72.), band_at(73.), band_at(330.), band_at(600.)], [0, 0, 1, 5, 9]);
        // the curve runs through every point, from the left edge to the right at the end bands' heights
        let g = PRESETS[4].1;
        let c = curve(&g, 16);
        assert_eq!(c.len(), 11 * 16 + 1);
        assert!((0..10).all(|i| c[16 * (i + 1)].distance(pos2(eqx(i), eqy(g[i]))) < 1e-3));
        assert!(c[0] == pos2(0., eqy(5.)) && c[c.len() - 1].distance(pos2(600., eqy(4.))) < 1e-3);
        assert!(c.windows(2).all(|w| w[1].x > w[0].x), "it never turns back");
        // the presets, as many as the page's, each its ten bands within ±12
        assert_eq!(PRESETS.len(), 13);
        assert!(PRESETS.iter().all(|p| p.1.iter().all(|g| g.abs() <= 12.)));
        // a song's style: the first of the page's patterns that matches
        let s = ["Hip-Hop/Rap", "Rapture", "Drum & Bass", "drumnbass", "R&B/Soul", "Singer/Songwriter", "K-Pop", "Pop/Rock", "Dance Pop", "Alternative", "Bollywood", "Classical", "Jazz", "Country", "Spoken Word", ""].map(style_preset);
        assert_eq!(s, ["Hip-hop", "", "Electronic", "Electronic", "Vocal", "Acoustic", "Pop", "Rock", "Electronic", "Rock", "Pop", "Classical", "Jazz", "Acoustic", "", ""]);
        // (and Apple's names the page's list missed: Afrobeats, India's film and regional music, devotional songs)
        let s = ["Afro-Beat", "Afrobeats", "Afro House", "Indian", "Tamil", "Punjabi Pop", "Indian Classical", "Devotional & Spiritual", "Soundtrack"].map(style_preset);
        assert_eq!(s, ["Hip-hop", "Hip-hop", "Electronic", "Pop", "Pop", "Pop", "Classical", "Vocal", ""]);
        // what's set by hand for a song: the latest 300 kept, whatever their names — set again, a song is the newest
        let mut kept = serde_json::Map::new();
        kept.insert("yt:page".into(), json!({ "preset": "Rock" })); // (the page's own, with no number: older than any)
        for i in 0..299 {
            keep_song(&mut kept, &format!("yt:{i:03}"), json!({ "preset": "Pop" }));
        }
        keep_song(&mut kept, "yt:000", json!({ "preset": "Jazz" }));
        keep_song(&mut kept, "1001", json!({ "preset": "Vocal" })); // (first by name: kept all the same)
        assert!(kept.len() == 300 && kept.contains_key("1001") && kept["yt:000"]["preset"] == "Jazz");
        assert!(!kept.contains_key("yt:page") && kept.contains_key("yt:001"));
        keep_song(&mut kept, "yt:new", json!({}));
        assert!(!kept.contains_key("yt:001") && kept.contains_key("yt:000") && kept.contains_key("yt:new"), "the oldest goes");
        // the switch's spring goes a little past the end and back
        assert!(bez(0., 0.3, 1.4, 0.5, 1.) < 0.01 && bez(0.5, 0.3, 1.4, 0.5, 1.) > 1. && (bez(1., 0.3, 1.4, 0.5, 1.) - 1.).abs() < 0.01);
        // Play on's names: the driver's part in brackets left off (brackets in it too), never nothing
        let o = ["Speakers (Realtek(R) Audio)", "Monitor (HDMI Audio) ", "(Some Driver)", "Headphones", "Odd) name", ""].map(short);
        assert_eq!(o, ["Speakers", "Monitor", "Speakers", "Headphones", "Odd) name", "Speakers"]);
        // every row's choice kept where the page keeps it; the tools together, each one of its own row's
        assert!(ROWS.iter().all(|r| !r.1.is_empty()) && TOOLS.iter().all(|t| key(t.1) == "netherflow.tools" && ROWS.iter().any(|r| r.0 == t.1)));
    }

    #[test]
    fn the_headphones_correction_is_autoeqs() {
        // the index: one of each model (named alike, any case), the most trusted measurement kept, in the index's order
        let ix = parse_index("# Index\n- [Model A](./Rtings/over-ear/Model%20A) by Rtings\n- [Model B](./crinacle/in-ear/Model%20B) by crinacle\n- [model a](./oratory1990/over-ear/Model%20A) by oratory1990 \nnot a line\n");
        assert_eq!(ix.iter().map(|m| (m.0.as_str(), m.2.as_str())).collect::<Vec<_>>(), [("model a", "oratory1990"), ("Model B", "crinacle")]);
        assert_eq!(ix[0].1, "oratory1990/over-ear/Model%20A");
        // a correction: its preamp (−20…0), its filters as the engine takes them; one that's off, or out of bounds, left out
        let (pre, f) = parse_hp("Preamp: -6.2 dB\nFilter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70\nFilter 2: OFF PK Fc 50 Hz Gain 1 dB Q 1\nFilter 3: ON PK Fc 3200Hz Gain -4.0dB Q 2.00\nFilter 4: ON HS Fc 10000 Hz Gain 2 dB Q 0.7\nFilter 5: ON PK Fc 5 Hz Gain 1 dB Q 1\nFilter 6: ON PK Fc 900 Hz Gain 30 dB Q 1\n");
        assert_eq!(pre, -6.2);
        assert_eq!(f, [("lowshelf".to_string(), 105., 5.5, 0.7), ("peaking".to_string(), 3200., -4., 2.), ("highshelf".to_string(), 10000., 2., 0.7)]);
        assert_eq!((parse_hp("Preamp: 3 dB").0, parse_hp("").0, parse_hp("Preamp: -40 dB").0), (0., 0., -20.));
        // found: every word typed starting one of the name's; the ones the name starts with first, then the shorter
        let l: Vec<Model> = ["Sony WH-1000XM4", "Sony WH-1000XM5", "AirPods Pro", "Beats Studio Pro", "Pro Sony"].iter().map(|n| (n.to_string(), String::new(), String::new())).collect();
        let names = |q| hp_find(&l, q).into_iter().map(|m| m.0).collect::<Vec<_>>();
        assert_eq!(names("pro"), ["Pro Sony", "AirPods Pro", "Beats Studio Pro"]);
        assert_eq!(names("sony 1000"), ["Sony WH-1000XM4", "Sony WH-1000XM5"]);
        assert!(names("  ").is_empty() && names("bose").is_empty());
        // a browser's filters: a peak's gain at its own frequency, the shelves' all the way below or above
        assert!((biquad_db("peaking", 1000., 6., 1.4, 1000.) - 6.).abs() < 1e-9);
        assert!((biquad_db("lowshelf", 105., 5.5, 0.7, 10.) - 5.5).abs() < 0.05 && biquad_db("lowshelf", 105., 5.5, 0.7, 15000.).abs() < 0.05);
        assert!((biquad_db("highshelf", 10000., -2.5, 0.7, 23000.) + 2.5).abs() < 0.1 && biquad_db("highshelf", 10000., -2.5, 0.7, 100.).abs() < 0.05);
        // its curve: 20 Hz to 20 kHz across the graph (each band's frequency at its point: 20 Hz a little in from the left,
        // 20 kHz a little past 16 kHz's), the preamp under it all
        let c = hp_curve(-6., &[]);
        assert!(c.len() == 120 && (5. ..6.).contains(&c[0].x) && (570. ..576.).contains(&c[119].x) && c.windows(2).all(|w| w[1].x > w[0].x));
        assert!(c.iter().all(|p| p.y == eqy(-6.)));
        let top = hp_curve(0., &[("peaking".into(), 1000., 6., 1.4)]).into_iter().fold(pos2(0., 999.), |a, p| if p.y < a.y { p } else { a });
        assert!((top.x - eqx(5)).abs() < 4. && top.y < eqy(5.8), "a peak at 1 kHz is highest at the 1K band's point: {top:?}");
        assert_eq!((grouped(8123), grouped(123), grouped(1234567)), ("8,123".to_string(), "123".to_string(), "1,234,567".to_string()));
    }
}

// 360 sound measured, never heard: pink noise and the stand-in's tune (standin.py's own formula, the one tune.webm is
// made from) through each kind; how far the ears' level and time differences swing, how much the front and the back
// colour the sound apart, how steady the level stays, the peaks, the bass's centre, and the cost per second of sound.
// With NF_SPACE_OUT (a folder): the numbers into <tag>.txt there, and 12 s of each kind with the tune as <tag>-<kind>.wav.
#[cfg(test)]
mod space_heard {
    use netherflow_sound::fx::{mode, Fft, Space};
    use std::f64::consts::TAU;
    const SR: f64 = 48_000.;
    const W: usize = 2048;

    fn tune(i: usize) -> f64 {
        let t = i as f64 / SR;
        let beat = t % 0.5;
        ((TAU * 55. * t).sin() * 0.3 + (TAU * [220., 277.18, 329.63, 277.18][(t * 2.) as usize % 4] * t).sin() * 0.2 + (TAU * 60. * beat).sin() * (-beat * 9.).exp() * 0.45) * 0.7
    }

    fn pink(n: usize) -> Vec<f64> {
        let (mut b, mut seed) = ([0f64; 3], 7u64);
        (0..n)
            .map(|_| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let w = (seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
                b = [0.99765 * b[0] + w * 0.0990460, 0.96300 * b[1] + w * 0.2965164, 0.57000 * b[2] + w * 1.0526913];
                (b[0] + b[1] + b[2] + w * 0.1848) * 0.12
            })
            .collect()
    }

    fn wav(path: &str, s: &[(f64, f64)]) {
        let n = s.len() as u32;
        let mut b = Vec::with_capacity(44 + 4 * s.len());
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + 4 * n).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        for v in [16u32.to_le_bytes(), [1, 0, 2, 0], 48_000u32.to_le_bytes(), (48_000u32 * 4).to_le_bytes(), [4, 0, 16, 0]] {
            b.extend_from_slice(&v);
        }
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(4 * n).to_le_bytes());
        for &(l, r) in s {
            for x in [l, r] {
                b.extend_from_slice(&((x.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes());
            }
        }
        std::fs::write(path, b).unwrap();
    }

    // one window's numbers: each band's level difference (left over right, dB: 30-120 Hz, 200-1000, 1-4k, 4-12k), the
    // time difference under 1.4 kHz (ms, + the left later: the song to the right), the top's level over the low-mid's
    // (dB) and the whole level (power)
    struct Win {
        ild: [f64; 4],
        itd: f64,
        tilt: f64,
        pow: f64,
    }

    fn look(fft: &Fft, hann: &[f64], l: &[f64], r: &[f64]) -> Win {
        let (mut re, mut im) = (vec![0.; W], vec![0.; W]);
        for i in 0..W {
            re[i] = l[i] * hann[i];
            im[i] = r[i] * hann[i];
        }
        fft.run(&mut re, &mut im, false);
        let edges = [(30., 120.), (200., 1000.), (1000., 4000.), (4000., 12000.)];
        let (mut pl, mut pr) = ([1e-20f64; 4], [1e-20f64; 4]);
        let (mut xr, mut xi) = (vec![0.; W], vec![0.; W]);
        let mut pow = 0.;
        for k in 1..W / 2 {
            let j = W - k;
            let (zr, zi, yr, yi) = (re[k], im[k], re[j], im[j]);
            let (lr, li, rr, ri) = ((zr + yr) / 2., (zi - yi) / 2., (zi + yi) / 2., (yr - zr) / 2.);
            let f = k as f64 * SR / W as f64;
            let (a, c) = (lr * lr + li * li, rr * rr + ri * ri);
            if f >= 30. {
                pow += a + c;
            }
            for (b, &(lo, hi)) in edges.iter().enumerate() {
                if f >= lo && f < hi {
                    pl[b] += a;
                    pr[b] += c;
                }
            }
            if (200. ..1400.).contains(&f) {
                // (the cross spectrum, its size taken out: one sharp peak at the delay)
                let (cr, ci) = (lr * rr + li * ri, li * rr - lr * ri);
                let m = (cr * cr + ci * ci).sqrt() + 1e-20;
                (xr[k], xi[k], xr[j], xi[j]) = (cr / m, ci / m, cr / m, -ci / m);
            }
        }
        fft.run(&mut xr, &mut xi, true);
        let best = (-48i64..=48).max_by(|&a, &b| xr[(a.rem_euclid(W as i64)) as usize].total_cmp(&xr[(b.rem_euclid(W as i64)) as usize])).unwrap();
        let db = |a: f64, b: f64| 10. * (a / b).log10();
        Win { ild: [0, 1, 2, 3].map(|b| db(pl[b], pr[b])), itd: best as f64 / SR * 1000., tilt: db(pl[3] + pr[3], pl[1] + pr[1]), pow }
    }

    // the stereo test: a plucked arpeggio on the left, a shaker and a pad on the right, a voice in the middle and the
    // bass in both (a real mix's parts, each in its own place)
    fn stereo(i: usize) -> (f64, f64) {
        let t = i as f64 / SR;
        let pluck = (TAU * [440., 554.37, 659.25, 554.37][(t * 4.) as usize % 4] * t).sin() * (-(t % 0.25) * 12.).exp();
        let mut z = (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let shaker = ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
        let shaker = shaker * (-(t % 0.125) * 40.).exp();
        let pad = (TAU * 329.63 * t).sin() * 0.5 + (TAU * 392. * t).sin() * 0.3;
        let voice: f64 = (1..6).map(|h| (TAU * 196. * h as f64 * t + 0.3 * (TAU * 5. * t).sin()).sin() / h as f64).sum();
        let bass = (TAU * 55. * t).sin();
        (0.6 * (0.35 * pluck + 0.2 * voice + 0.2 * bass), 0.6 * (0.6 * shaker + 0.15 * pad + 0.2 * voice + 0.2 * bass))
    }

    #[test]
    fn space_is_heard_round_the_head() {
        let dir = std::env::var("NF_SPACE_OUT").ok();
        let tag = std::env::var("NF_SPACE_TAG").unwrap_or_else(|_| "now".into());
        let fft = Fft::new(W);
        let hann: Vec<f64> = (0..W).map(|i| 0.5 - 0.5 * (TAU * i as f64 / W as f64).cos()).collect();
        let mut text = String::new();
        let kinds = ["Orbit", "Wander", "Comet", "Ping-pong", "Around", "Wide", "Hall"];
        if let Some(d) = &dir {
            wav(&format!("{d}/dry-tune.wav"), &(0..12 * 48_000).map(|i| (tune(i), tune(i))).collect::<Vec<_>>());
            wav(&format!("{d}/dry-stereo.wav"), &(0..12 * 48_000).map(stereo).collect::<Vec<_>>());
        }
        // (the side over the middle, dB: how wide)
        let width = |y: &[(f64, f64)]| {
            let (s, m) = y.iter().fold((1e-20, 1e-20), |a, o| (a.0 + (o.0 - o.1).powi(2), a.1 + (o.0 + o.1).powi(2)));
            10. * (s / m).log10()
        };
        for name in kinds {
            for (what, secs) in [("noise", if name == "Wander" { 90 } else { 30 }), ("tune", 12), ("stereo", 12)] {
                let n = secs * 48_000;
                let x: Vec<(f64, f64)> = match what {
                    "noise" => pink(n).into_iter().map(|v| (v, v)).collect(),
                    "tune" => (0..n).map(|i| (tune(i), tune(i))).collect(),
                    _ => (0..n).map(stereo).collect(),
                };
                let mut sp = Space::new(SR, mode(name).unwrap());
                sp.set(name);
                let t0 = std::time::Instant::now();
                let y: Vec<(f64, f64)> = x.iter().map(|&(l, r)| sp.run(l, r)).collect();
                let cost = t0.elapsed().as_secs_f64() * 1000. / secs as f64;
                let (yl, yr): (Vec<f64>, Vec<f64>) = y.iter().copied().unzip();
                let (xl, xr): (Vec<f64>, Vec<f64>) = x.iter().copied().unzip();
                // (the windows after the first second: the room filled, the glides done)
                let mut ws = vec![];
                let mut i = 48_000;
                while i + W <= n {
                    let o = look(&fft, &hann, &yl[i..i + W], &yr[i..i + W]);
                    let d = look(&fft, &hann, &xl[i - 1024..i - 1024 + W], &xr[i - 1024..i - 1024 + W]); // (the engine's own lateness: 1024)
                    ws.push((o, d));
                    i += W;
                }
                let span = |f: &dyn Fn(&(Win, Win)) -> f64| ws.iter().map(f).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
                let ild: Vec<(f64, f64)> = (1..4).map(|b| span(&|w| w.0.ild[b])).collect();
                let itd = span(&|w| w.0.itd);
                let tilt = span(&|w| w.0.tilt - w.1.tilt);
                // (the level against the song's, over about 0.43 s at a time: steady or not)
                let lv: Vec<f64> = ws.chunks(10).filter(|c| c.len() == 10).map(|c| 10. * (c.iter().map(|w| w.0.pow).sum::<f64>() / c.iter().map(|w| w.1.pow).sum::<f64>()).log10()).collect();
                let (lo, hi) = lv.iter().fold((f64::MAX, f64::MIN), |a, &v| (a.0.min(v), a.1.max(v)));
                let bass = ws.iter().map(|w| w.0.ild[0].abs()).fold(0., f64::max);
                let peak = y.iter().map(|o| o.0.abs().max(o.1.abs())).fold(0., f64::max);
                // (how much of the time the middle notes are mostly in one ear: 12 dB or more apart)
                let one = ws.iter().filter(|w| w.0.ild[1].abs() >= 12.).count() as f64 * 100. / ws.len() as f64;
                let line = format!(
                    "{name:9} {what:6} | level diff 200-1k {:+5.1}..{:+5.1} dB | 1-4k {:+5.1}..{:+5.1} | 4-12k {:+5.1}..{:+5.1} | one ear {one:3.0}% | width {:+5.1} dB (song {:+5.1}) | time diff {:+.2}..{:+.2} ms | front/back colour {:+5.1}..{:+5.1} dB | level {:+.1}..{:+.1} dB | bass side {:.1} dB | peak {:.2} | cost {:.1} ms per s",
                    ild[0].0, ild[0].1, ild[1].0, ild[1].1, ild[2].0, ild[2].1, width(&y[48_000..]), width(&x).max(-99.), itd.0, itd.1, tilt.0, tilt.1, lo, hi, bass, peak, cost
                );
                text += &line;
                text += "\n";
                if let (Some(d), "tune" | "stereo") = (&dir, what) {
                    wav(&format!("{d}/{tag}-{name}{}.wav", if what == "stereo" { "-stereo" } else { "" }), &y);
                }
                assert!(y.iter().all(|o| o.0.is_finite() && o.1.is_finite()), "{name}: not a number out");
            }
            // the room's tail: half a second of noise, then quiet; what's left 50-550 ms and 550-1550 ms after, against
            // the noise's own level (dB)
            let burst = pink(24_000);
            let mut sp = Space::new(SR, mode(name).unwrap());
            sp.set(name);
            let y: Vec<(f64, f64)> = (0..48_000 * 3).map(|i| { let v = if i < 24_000 { burst[i] } else { 0. }; sp.run(v, v) }).collect();
            let e = |a: usize, b: usize| y[a..b].iter().map(|o| o.0 * o.0 + o.1 * o.1).sum::<f64>() / (b - a) as f64;
            let on = e(1024 + 4_800, 1024 + 24_000);
            let end = 1024 + 24_000;
            text += &format!("{name:9} room   | tail 50-550 ms {:+5.1} dB | 550-1550 ms {:+5.1} dB\n", 10. * (e(end + 2_400, end + 26_400) / on).log10(), 10. * (e(end + 26_400, end + 74_400) / on).log10());
        }
        if let Some(d) = &dir {
            std::fs::write(format!("{d}/{tag}.txt"), &text).unwrap();
        }
    }
}

// the Sound panel's look and your presets' own menu (Customize's Sound page: knobs/sound.rs)
#[cfg(test)]
mod look_tests {
    use super::*;

    // nothing picked: today's curve — the mood's highlight, its glow, smooth, a 35 % shade, points of 8 growing 3 under
    // the pointer, each value over its point, the graph 210 tall; each choice as it says
    #[test]
    fn the_curve_is_todays_till_its_look_is_picked() {
        let th = ui::Th { bg: Color32::BLACK, a: Color32::RED, b: Color32::GREEN, ink: Color32::WHITE };
        let today = |l: &str| crate::knobs::find(l).map_or(String::new(), |k| k.today.to_string());
        let cv = Curve::of(today, &th, None);
        assert_eq!(cv, Curve { col: Color32::RED, glow: true, straight: false, shade: 0.35, point: (8., 3.), values: 2, tall: 1. });
        assert_eq!(cv.line(), "glow true | straight false | shade 0.35 | point 8 | values 2 | tall 1 | colour #ff0000");
        let with = |l: &'static str, v: &'static str, yours: Option<u32>| Curve::of(move |x: &str| if x == l { v.to_string() } else { today(x) }, &th, yours);
        assert!(!with("Curve look", "Plain line", None).glow && with("Curve shape", "Straight", None).straight);
        assert_eq!([with("Shade under the curve", "Off", None).shade, with("Shade under the curve", "60 %", None).shade], [0., 0.6]);
        assert_eq!([with("Curve points", "Small", None).point, with("Curve points", "Big", None).point], [(5., 2.), (11., 4.)]);
        assert_eq!([with("Values over points", "When pointed", None).values, with("Values over points", "Hidden", None).values], [1, 0]);
        assert_eq!(with("Graph height", "Tall", None).tall, 1.5);
        let col = |v: &'static str, yours| with("Curve colour", v, yours).col;
        assert_eq!([col("Secondary", None), col("Ink", None), col("Yours", Some(0x123456)), col("Yours", None)], [Color32::GREEN, Color32::WHITE, ui::rgb(0x123456), Color32::RED]);
        // every knob of it a choice of its own, today's the first
        for l in ["Curve look", "Curve shape", "Shade under the curve", "Curve colour", "Curve points", "Values over points", "Graph height", "Sound opens on", "Sound under a theme"] {
            let k = crate::knobs::find(l).unwrap_or_else(|| panic!("{l}"));
            assert!(matches!(k.kind, crate::settings::Kind::Seg(n) if n[0] == k.today), "{l}");
        }
    }

    // Straight: the points joined by straight lines, out to the edges at the end bands' heights
    #[test]
    fn straight_joins_the_points() {
        let g = PRESETS[4].1;
        let s = straight(&g);
        assert_eq!(s.len(), 12);
        assert!(s[0] == pos2(0., eqy(g[0])) && s[11] == pos2(600., eqy(g[9])));
        assert!((0..10).all(|i| s[i + 1] == pos2(eqx(i), eqy(g[i]))));
    }

    // the app's presets all shown, the pages in their order, to start with; the pages as you order them, the Sound
    // pages together
    #[test]
    fn the_presets_and_pages_start_as_today() {
        assert_eq!(NAMES.to_vec(), PRESETS.iter().map(|p| p.0).collect::<Vec<_>>());
        assert_eq!(ALL_SHOWN, NAMES.join(" | "));
        assert_eq!(crate::knobs::find("Built-in presets").map(|k| k.today), Some(ALL_SHOWN));
        assert_eq!(crate::knobs::find("Sound page order").map(|k| k.today), Some(PAGES.join(" | ").as_str()));
        assert_eq!(page_slots(&PAGES, 1), [0, 1, 2]);
        assert_eq!(page_slots(&PAGES, 3), [0, 1, 2, 3, 4]);
        assert_eq!(page_slots(&["Sound", "Presets and bands", "Headphones"], 2), [2, 3, 0, 1]);
        assert_eq!(page_slots(&["Headphones", "Sound", "Presets and bands"], 1), [1, 2, 0]);
        assert_eq!(page_slots(&[], 2), [0, 1, 2, 3], "none kept: as today");
    }

    // one of yours shared as a code reads back as it was: its name, its bands, on
    #[test]
    fn a_shared_preset_reads_back() {
        let g = [6., -2.5, 0., 1., 3., 4., -12., 12., 0.5, -1.];
        let c = crate::presets::Code { name: "Late night".into(), eq: Some((true, "Late night".into(), g)), ..Default::default() };
        let code = crate::presets::make(&c);
        let back = crate::presets::read(&code).expect("it reads");
        assert_eq!((back.name.as_str(), back.eq), ("Late night", Some((true, "Late night".to_string(), g))));
        assert_eq!(back.whole, None, "a friend's own Sound look left as theirs");
    }
}
