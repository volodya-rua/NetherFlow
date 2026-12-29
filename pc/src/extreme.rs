// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! Extreme lyrics (the mood menu under Background quality, and the search of Settings: Extreme lyrics › Music
//! video; at any quality — on a computer the app starts at Low too, the user's word 19 Dec), as the page's
//! kinetic lyrics: the lyrics cut like a music video — every word coming in as it's sung, a few words a shot, each shot
//! in one of the looks (the loud ones in a chorus, quieter in a verse), laid out so nothing is ever cut off, drawn on
//! the graphics card with their own glow (lifted on the beat), no film over them, over the backdrop and under
//! everything else; the lyrics' own deck hidden under them (their look Classic), the song's intro and its map left as
//! they are. The machinery is here and in extreme/ (gpu: the passes; raster: the atlas; lay: the layout and the
//! cards); the looks are in extreme/looks.rs (a theme's own looks go there too: `skin`, see LOOKS).
use crate::lyrics::Lyr;
use crate::screen::Cx;
use crate::settings::{Kind, Row};
use crate::App;
use eframe::egui;
use std::sync::Arc;

mod emoji;
#[cfg(any(windows, target_os = "android"))] // (Android reads the WebPs with its own decoder: android.rs, picture)
mod emoji_files;
mod gpu;
mod lay;
mod looks;
pub(crate) mod mv;
pub(crate) mod raster; // (and the intro's name: intro.rs; your word on Soul: word.rs)
pub use gpu::Gpu;
use lay::{Geo, Lay, K};
use raster::{Ents, Fonts, Kf};

/// The mood menu's rows that are Extreme lyrics' (the tests' set:Name=Choice).
pub const LABELS: &[&str] = &["Extreme lyrics", "Extreme look", "Emoji", "Music video", "Video quality"];
/// Video quality's choices: each its name and the lines it plays at, up to (mv_height).
const VQ: [(&str, u32); 4] = [("Low", 480), ("HD", 1080), ("QHD", 1440), ("4K", 2160)];
/// (the quality picked not there for this video: said first, with what plays instead — the user's yes, 21 Dec, to "when a
/// video doesn't have the quality you picked, it plays the best it has without saying so")
fn vq_short(picked: usize, have: &[usize], has: Option<&[u32]>) -> String {
    let lines = |l: u32| if l == 2160 { "4K".to_string() } else { format!("{l}p") };
    match has {
        Some(h) if !have.contains(&picked) => h.iter().copied().filter(|&l| l <= VQ[picked].1).max().or_else(|| h.iter().copied().min())
            .map_or(String::new(), |l| format!("{} isn't there for this video: playing {}. ", VQ[picked].0, lines(l))),
        _ => String::new(),
    }
}
const NOTE: &str = "Each word lands as it's sung, like a lyric video: 58 looks.";
const FLASH: &str = "Some looks flash fast. Sensitive to flashing light? Pick a calm look.";
/// Every look's key and name, in the page's order (KIN_NAMES).
pub const NAMES: [(&str, &str); 59] = [
    ("slam", "Slam"), ("echo", "Echo"), ("sketch", "Sketch"), ("marker", "Marker"), ("floor", "Floor"), ("track", "VHS"), ("typewriter", "Typewriter"), ("drop", "Drop"),
    ("decode", "Decode"), ("depth", "Depth"), ("extrude", "3D"), ("split", "Split"), ("chrome", "Chrome"), ("neon", "Neon"), ("stack", "Editorial"), ("highlighter", "Highlighter"),
    ("ripple", "Ripple"), ("strobe", "Strobe"), ("cube", "Cube"), ("flap", "Split-flap"), ("flip", "Flip"), ("tunnel", "Tunnel"), ("script", "Handwriting"), ("sticker", "Sticker"),
    ("arcade", "Arcade"), ("graffiti", "Graffiti"), ("collage", "Collage"), ("ring", "Ring"), ("slice", "Slice"), ("focus", "Focus"), ("karaoke", "Karaoke"), ("spotlight", "Spotlight"),
    ("mirror", "Mirror"), ("jelly", "Jelly"), ("captions", "Captions"), ("glass", "Music app"), ("coverfill", "Cover cut-out"), ("outline", "Outline"), ("dreamy", "Dreamy"), ("velocity", "Velocity"),
    ("shatter", "Shatter"), ("dust", "Particles"), ("fontmix", "Font mix"), ("cinema", "Cinematic"), ("slot", "Slot machine"), ("texts", "Texts"), ("label", "Label maker"), ("holo", "Holographic"),
    ("liquid", "Liquid"), ("swirl", "Swirl"), ("story", "Story text"), ("acid", "Acid green"),
    ("doodle", "Doodle"), ("comic", "Comic"), ("blocks", "Blocks"), ("tactical", "Tactical"), ("killfeed", "Kill feed"), ("speed", "Speed"), ("prism", "Prism"),
];
const MENU: [&str; 60] = [
    "Mixed", "Slam", "Echo", "Sketch", "Marker", "Floor", "VHS", "Typewriter", "Drop", "Decode", "Depth", "3D", "Split", "Chrome", "Neon", "Editorial", "Highlighter", "Ripple", "Strobe", "Cube",
    "Split-flap", "Flip", "Tunnel", "Handwriting", "Sticker", "Arcade", "Graffiti", "Collage", "Ring", "Slice", "Focus", "Karaoke", "Spotlight", "Mirror", "Jelly", "Captions", "Music app",
    "Cover cut-out", "Outline", "Dreamy", "Velocity", "Shatter", "Particles", "Font mix", "Cinematic", "Slot machine", "Texts", "Label maker", "Holographic", "Liquid", "Swirl", "Story text",
    "Acid green", "Doodle", "Comic", "Blocks", "Tactical", "Kill feed", "Speed", "Prism",
];
/// Customize's choices for them (knobs/extreme.rs, behind the mood menu's door), by their names.
pub const K_SIZE: &str = "Extreme word size";
pub const K_MOST: &str = "Extreme words a shot";
pub const K_MARGIN: &str = "Extreme margin";
pub const K_FONT: &str = "Extreme font";
pub const K_MOOD: &str = "Extreme Mixed mood";
pub const K_LOOKS: &str = "Extreme Mixed looks";
pub const K_THEMES: &str = "Extreme in themes";
pub const K_CHANGES: &str = "Extreme look changes";
pub const K_COLOURS: &str = "Extreme colours";
pub const K_COLOUR2: &str = "Extreme second colour";
pub const K_GROUNDS: &str = "Extreme grounds";
pub const K_DARK: &str = "Extreme darkening";
pub const K_GLOW: &str = "Extreme glow";
pub const K_KICK: &str = "Extreme kick and zoom";
pub const K_FLASHES: &str = "Extreme flashes";
/// (Mixed's own: shown while Extreme look is Mixed — In themes only with a theme on)
const MIXED: [&str; 4] = [K_MOOD, K_LOOKS, K_THEMES, K_CHANGES];
/// Every look's name, in the page's order: the ones Mixed picks from, ticked (Extreme Mixed looks).
pub const LOOK_NAMES: [&str; 59] = {
    let mut a = [""; 59];
    let mut i = 0;
    while i < 59 {
        a[i] = NAMES[i].1;
        i += 1;
    }
    a
};
/// … every one ticked: today's.
pub const LOOKS_ALL: &str = "Slam | Echo | Sketch | Marker | Floor | VHS | Typewriter | Drop | Decode | Depth | 3D | Split | Chrome | Neon | Editorial | Highlighter | Ripple | Strobe | Cube | Split-flap | Flip | Tunnel | Handwriting | Sticker | Arcade | Graffiti | Collage | Ring | Slice | Focus | Karaoke | Spotlight | Mirror | Jelly | Captions | Music app | Cover cut-out | Outline | Dreamy | Velocity | Shatter | Particles | Font mix | Cinematic | Slot machine | Texts | Label maker | Holographic | Liquid | Swirl | Story text | Acid green | Doodle | Comic | Blocks | Tactical | Kill feed | Speed | Prism";

/// Customize's choices for them as they're used: the layout's (size, margin, font), the words a shot, Mixed's mood (0 by
/// the song, 1 calm only, 2 loud only), all looks under a theme, when the look changes (0 every few words, 1 every
/// line, 2 every song part), the colours (0 the look's own, 1 the mood's, 2 white, 3 yours) and yours, the app's
/// background behind every look, the night ground's darkness, the glow's, the kick's and the cut zoom's share, flashes.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Opts {
    lay: lay::Opts,
    most: usize,
    mood: u8,
    all: bool,
    changes: u8,
    colours: u8,
    yours: [[f32; 3]; 2],
    app_bg: bool,
    dark: f32,
    glow: f32,
    kick: f32,
    flashes: bool,
}

// … from each choice's value by its name (`k`), and the two colours of your own (while Yours is picked)
fn opts(k: impl Fn(&str) -> String, yours: [Option<u32>; 2]) -> Opts {
    let rgb = |x: u32| [((x >> 16) & 255) as f32 / 255., ((x >> 8) & 255) as f32 / 255., (x & 255) as f32 / 255.];
    let first = yours[0].map_or([1.; 3], rgb);
    let num = |l: &str| k(l).parse::<f32>().unwrap_or(0.);
    let pick = |l: &str, names: &[&str]| names.iter().position(|n| *n == k(l)).map_or(0, |i| i as u8 + 1);
    Opts {
        lay: lay::Opts { size: [1., 0.8, 1.2, 1.45][pick(K_SIZE, &["Smaller", "Bigger", "Biggest"]) as usize], margin: num(K_MARGIN) / 100., pair: k(K_FONT) == "Your lyrics font" },
        most: [3, 2, 5][pick(K_MOST, &["1 or 2", "Up to 5"]) as usize],
        mood: pick(K_MOOD, &["Calm only", "Loud only"]),
        all: k(K_THEMES) == "All looks",
        changes: pick(K_CHANGES, &["Every line", "Every song part"]),
        colours: pick(K_COLOURS, &["Mood", "White", "Yours"]),
        yours: [first, yours[1].map_or(first, rgb)],
        app_bg: k(K_GROUNDS) == "The app's background",
        dark: num(K_DARK) / 100.,
        glow: [1., 0.5, 0.][pick(K_GLOW, &["Soft", "Off"]) as usize],
        kick: [1., 0., 0.5, 1.5][pick(K_KICK, &["Off", "Gentle", "Strong"]) as usize],
        flashes: k(K_FLASHES) != "Off",
    }
}

// how bright a colour looks
fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// A shot's colours as the user has them (`o`): the look's own, or theirs — the mood's (`a`, `b`, its two), white,
/// their own two —, made to read on what's behind (`lit`: a light ground, paper, white or lime; `was`: the look's own
/// was): on a light ground a colour taken dark in its own hue, on a dark one a near-black taken to the looks' white.
fn recolour(own: Cols, o: &Opts, a: [f32; 3], b: [f32; 3], was: bool, lit: bool) -> Cols {
    let dark = |c: [f32; 3]| if luma(c) > 0.12 { c.map(|x| x * 0.12 / luma(c)) } else { c };
    let fit = |c: [f32; 3]| if lit && !was && luma(c) > 0.3 { dark(c) } else if !lit && was && luma(c) < 0.15 { looks::kc::WHITE } else { c };
    let pair = match o.colours {
        1 => Some((a, b)),
        2 => Some((looks::kc::WHITE, looks::kc::WHITE)),
        3 => Some((o.yours[0], o.yours[1])),
        _ => None,
    };
    let Some((f, e)) = pair else { return Cols { fill: fit(own.fill), line: fit(own.line), echo: fit(own.echo), hl: own.hl } };
    let (fill, echo) = if lit { (dark(f), dark(e)) } else { (f, e) };
    // (an outline in the words' own colour follows them; another kept, read on what's behind)
    Cols { fill, line: if own.line == own.fill { fill } else { fit(own.line) }, echo, hl: if o.colours == 2 { own.hl } else { e } }
}

/// The looks Mixed may pick a shot from (the page's): the loud ones for a chorus (`loud`), the calm for a verse, those
/// for both in either; while a theme's on its own looks alone (`own`) — `all`: with every look but the themes' own —,
/// with none on every look but the themes'; of those the ones ticked (`ticked`, each look's by its place: none ticked or
/// all, every one), and when none of them suits the song's part, the ticked ones that suit the theme, else every one
/// ticked; never paper under the music video (`video`), nor Strobe when flashes are off or the computer asks for less
/// motion (`calm`), while another's left.
fn mixed_pool(loud: bool, own: Option<&[&str]>, all: bool, ticked: &[bool], video: bool, calm: bool) -> Vec<usize> {
    let n = looks::LOOKS.len();
    let ours = |k: &usize| {
        let l = &looks::LOOKS[*k];
        own.map_or(!l.skin, |o| o.contains(&l.key) || all && !l.skin)
    };
    let base: Vec<usize> = (0..n).filter(|&k| looks::LOOKS[k].pool != if loud { Pool::Calm } else { Pool::Loud }).collect();
    let mut pool: Vec<usize> = base.iter().copied().filter(ours).collect();
    if pool.is_empty() {
        pool = if own.is_some() { (0..n).filter(ours).collect() } else { base };
    }
    let tick = |k: &usize| ticked.get(*k).copied().unwrap_or(true);
    if (0..n).any(|k| tick(&k)) && !(0..n).all(|k| tick(&k)) {
        let t: Vec<usize> = pool.iter().copied().filter(tick).collect();
        pool = if !t.is_empty() {
            t
        } else {
            let a: Vec<usize> = (0..n).filter(|k| tick(k) && ours(k)).collect();
            if a.is_empty() { (0..n).filter(tick).collect() } else { a }
        };
    }
    if video && pool.iter().any(|&k| !mv::PAPER.contains(&looks::LOOKS[k].key)) {
        pool.retain(|&k| !mv::PAPER.contains(&looks::LOOKS[k].key)); // (paper would hide the music video)
    }
    if calm && pool.len() > 1 {
        pool.retain(|&k| looks::LOOKS[k].key != "strobe"); // (less motion asked for, or no flashes: no strobe)
    }
    pool
}

// ---------- what a look is ----------

/// A seeded random (the page's kinRand): the same shot's jitter the same each time.
pub struct Rand(u32);
impl Rand {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }
    pub fn f(&mut self) -> f32 {
        let s = self.0;
        self.0 = (s ^ (s >> 15)).wrapping_mul(2246822507) ^ (s ^ (s >> 13)).wrapping_mul(3266489909);
        ((self.0 as f64 / 4294967296.) as f32).min(0.99999994)
    }
    /// One of a list (the page's pickR).
    pub fn pick<T: Copy>(&mut self, l: &[T]) -> T {
        l[((self.f() * l.len() as f32) as usize).min(l.len() - 1)]
    }
}

/// How a look lays its words out: a word a row (short words riding small over the next), one row, two a row, a word a
/// row each as wide as the rest (an editorial stack), rows of about 14 letters, each word alone in the middle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rows {
    Stack,
    Line,
    Pairs,
    Justify,
    Type,
    One,
}

/// Which part of a song a look is for: a chorus's (loud), a verse's (calm), or both.
#[derive(Clone, Copy, PartialEq)]
pub enum Pool {
    Loud,
    Calm,
    Both,
}

/// The grounds (the page behind the words): night (the backdrop through), blood, paper, white, y2k, ink, mesh (the cover's colours),
/// lime, clear.
pub const NIGHT: u8 = 0;
pub const BLOOD: u8 = 1;
pub const PAPER: u8 = 2;
pub const WHITE: u8 = 3;
pub const Y2K: u8 = 4;
pub const INK: u8 = 5;
pub const MESH: u8 = 6;
pub const LIME: u8 = 7;
pub const CLEAR: u8 = 8; // (the backdrop as it is: Stickman's own paper)
/// A look's ground as it's laid: ink — near black — is night, the backdrop through, as the user asked (15 Dec: "for the
/// extreme lyrics which don't have or need their own background use the normal background cause sometimes for few the
/// background is going black"); a look's own grounds — paper, blood, the cover's colours… — kept.
pub fn ground_laid(ground: u8) -> u8 {
    if ground == INK { NIGHT } else { ground }
}
const GROUNDS: [&str; 9] = ["night", "blood", "paper", "white", "y2k", "ink", "mesh", "lime", "clear"];

/// A shot's colours: its words' fill and outline, an echo's, a highlight's.
#[derive(Clone, Copy, Default)]
pub struct Cols {
    pub fill: [f32; 3],
    pub line: [f32; 3],
    pub echo: [f32; 3],
    pub hl: [f32; 3],
}

/// A look (the page's KIN_LOOKS): which part of a song it's for, how it lays its words out (the most of the area's
/// height a row may take, of its width, its face, capitals, tilt, worn print…), its words' glow, its ground and colours, its
/// atlas entries (prep) and its cards every frame (draw). `skin`: a theme's own (only while that theme is on).
pub struct Look {
    pub key: &'static str,
    pub pool: Pool,
    pub rows: Rows,
    pub caps: bool,
    pub cap: f32,
    pub wide: f32,
    pub tilt: f32,
    pub wear: f32,
    pub lh: f32,
    pub gap: f32,
    pub room: f32,
    pub raise: f32,
    pub low_anchor: bool,
    pub left: bool,
    pub font: Option<&'static Kf>,
    pub kicker: Option<&'static Kf>,
    pub glow: f32,
    pub ground: fn(&mut Rand) -> u8,
    pub colors: fn(&mut Rand, [f32; 3], [f32; 3]) -> Cols,
    pub prep: fn(&mut Shot, &mut Fonts),
    pub draw: fn(&Shot, &mut K),
    pub skin: bool,
}
pub const LOOK: Look = Look {
    key: "",
    pool: Pool::Both,
    rows: Rows::Stack,
    caps: false,
    cap: 0.,
    wide: 0.,
    tilt: 0.,
    wear: 0.,
    lh: 0.,
    gap: 0.,
    room: 0.,
    raise: 0.,
    low_anchor: false,
    left: false,
    font: None,
    kicker: None,
    glow: 1.,
    ground: |_| NIGHT,
    colors: |_, _, _| Cols::default(),
    prep: |_, _| {},
    draw: |_, _| {},
    skin: false,
};

/// A shot: a few of a line's words in one look (none: an instrumental break, the ground alone), when it was cut, its
/// randoms, its ground and colours, its layout, its atlas entries, and what the look keeps of its own.
#[derive(Default)]
pub struct Shot {
    pub key: String,
    pub look: Option<usize>,
    pub words: Vec<String>,
    pub em: Vec<Option<String>>,
    pub times: Vec<(f64, f64)>,
    pub h: u32,
    pub seed: f32,
    pub roll: f32,
    pub t0: f64,
    pub cut: f64,
    pub ground: u8,
    pub col: Cols,
    pub lay: Lay,
    pub laid: bool,
    pub ents: Ents,
    pub geo: Vec<Geo>,
    pub sheet: Option<Arc<gpu::Sheet>>,
    /// (a look's own: an entry or a word picked, numbers)
    pub es: Vec<raster::E>,
    pub pick: i32,
    pub n: [f32; 8],
    /// (the words that may flash: asked once a word — kinFlash)
    pub lits: std::cell::RefCell<Vec<(i64, bool)>>,
    /// (a look's own pieces — labels, rules, a ring's letters, bubbles — and a number it keeps from frame to frame)
    pub items: Vec<Item>,
    pub cell: std::cell::Cell<i64>,
    /// (the line: its place, when it's sung, its section's name, the lines either side, what was sung before these words,
    /// which of its shots this is)
    pub line_no: usize,
    pub line_t: f64,
    pub sec: String,
    pub around: [String; 2],
    pub before: String,
    pub ci: usize,
    /// (which looks it was picked from: a chorus's loud ones, a verse's calm ones, now and then the other kind)
    pub pool: &'static str,
}

/// A look's own piece of a shot: its entry, where it goes, its numbers.
#[derive(Clone, Copy, Default)]
pub struct Item {
    pub e: raster::E,
    pub x: f32,
    pub y: f32,
    pub n: [f32; 4],
}

// ---------- the part's state ----------

// What the stage handed over this frame: the line being sung (its place, its words as shown, and their times), its
// section's name (and its place: the song's part).
struct LineIn {
    idx: usize,
    text: String,
    sec: String,
    words: Vec<String>,
    times: Vec<(f64, f64)>,
    at: f64,
    around: [String; 2],
    part: Option<usize>,
}

#[derive(Default)]
pub struct State {
    /// (its place under everything: screen.rs, as the edges')
    at: Option<egui::layers::ShapeIdx>,
    seen: bool,
    /// (seen for its music video alone: a song with no timed words — extreme_bare)
    bare: bool,
    shown: bool,
    t: f64,
    line: Option<LineIn>,
    deck_for: Option<(usize, usize, bool)>,
    deck: (Vec<String>, Vec<(f64, f64)>),
    room: Option<egui::Rect>,
    shot: Option<Shot>,
    recent: Vec<usize>,
    line_idx: Option<usize>,
    line_txt: String,
    words: Vec<String>,
    idx: Vec<usize>,
    em: Vec<Option<String>>,
    chunks: Vec<(usize, usize)>,
    fonts: Fonts,
    t0: Option<f64>,
    sheets: u64,
    drawn: u64,
    slow_ms: f32,
    /// (the emoji on the graphics card)
    emo: emoji::Slots,
    /// (the song's cover, for the looks that show it through their letters: which song's, its picture once read)
    cover_for: String,
    cover: Option<Arc<crate::gfx::Pic>>,
    cover_in: Arc<std::sync::Mutex<Option<(String, crate::gfx::Pic)>>>,
    /// (the music video under them: mv.rs)
    mv: mv::State,
    /// (something of theirs is kept, in the app or on the card)
    held: bool,
    /// (Customize's: the words a shot the line was cut by; the look kept for a line or a song's part, and which; the last
    /// frame's darkness, glow and kick share, the brightest flash so far — the log's)
    most: usize,
    hold: Option<(usize, u32)>,
    fx: [f32; 4],
}

// (the computer asks for no animations: cursor.rs reads it)
fn motion() -> bool {
    crate::cursor::motion()
}

/// Freed heap given back to the system (glibc keeps it for itself otherwise: the numbers a task manager shows).
pub(crate) fn trim() {
    #[cfg(target_os = "linux")]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        unsafe { malloc_trim(0) };
    }
    #[cfg(target_os = "android")]
    {
        extern "C" {
            fn mallopt(what: i32, v: i32) -> i32;
        }
        // (M_PURGE_ALL, Android 14 on; else M_PURGE)
        unsafe { (mallopt(-104, 0) == 0).then(|| mallopt(-101, 0)) };
    }
}

impl App {
    /// Extreme lyrics on and able to show, whatever the Lyrics animation — NFF too: they take the stage in its place while
    /// they're on (lyrics.rs's soul_on; the user's word, 21 Dec: "when the lyrics animations is NFF the extreme lyrics
    /// never even come").
    pub fn extreme_on(&self) -> bool {
        self.store.get("netherflow.kinetic") == "On" && !self.still
    }

    fn kin_look(&self) -> Option<usize> {
        let k = self.store.get("netherflow.kinlook");
        looks::LOOKS.iter().position(|l| l.key == k && !k.is_empty())
    }

    // (the theme on, by its name; '' with none)
    fn skin(&self) -> &'static str {
        self.theme().map_or("", |s| s.name)
    }

    /// Customize's choices for them, as they're used (knobs/extreme.rs; none kept: today's).
    fn x_opts(&self) -> Opts {
        opts(|l| self.knob(l), [self.knob_rgb(K_COLOURS), self.knob_rgb(K_COLOUR2)])
    }

    // (the looks Mixed may pick from, each by its place in LOOKS: ticked or not)
    fn x_ticked(&self) -> Vec<bool> {
        if crate::knobs::find(K_LOOKS).is_none_or(|k| self.store.get(k.key).is_empty()) {
            return Vec::new(); // (none kept: every one, today's)
        }
        let t = self.knob_list(K_LOOKS);
        NAMES.iter().map(|n| t.contains(&n.1)).collect()
    }

    /// Extreme lyrics' rows, after the row `after` (the mood menu's Background quality; Settings' Lyrics animation).
    pub fn extreme_rows(&self, rows: Vec<Row>, after: &str) -> Vec<Row> {
        // (Customize's choices for them, knobs/extreme.rs — the mood menu's own, at its foot —: taken out, put back below)
        let (mut ks, mut rows): (Vec<Row>, Vec<Row>) = rows.into_iter().partition(|r| crate::knobs::find(r.label).is_some_and(|k| k.key.starts_with("netherflow.k.extreme.")));
        let Some(i) = rows.iter().position(|r| r.label == after) else { return rows };
        let on = self.store.get("netherflow.kinetic") == "On";
        let row = |label, names: &'static [&'static str], cur: &str, note: &str| Row { label, kind: Kind::Seg(names), cur: cur.to_string(), note: note.to_string(), live: true, soon: vec![] };
        let mut mine = vec![row("Extreme lyrics", &["Off", "Music video"], if on { "Music video" } else { "Off" }, NOTE)];
        if on {
            let k = self.store.get("netherflow.kinlook");
            let cur = NAMES.iter().find(|n| n.0 == k).map_or("Mixed", |n| n.1);
            mine.push(row("Extreme look", &MENU, cur, "Mixed: a new look every few words. Or pick one.")); // (every look built: looks.rs's test holds LOOKS to NAMES)
            mine.push(row("Emoji", &["On", "Off"], if self.store.get("netherflow.kinemoji") == "Off" { "Off" } else { "On" }, "3D emoji pop up as words like fire, love or moon are sung."));
            mine.push(row("Music video", &["On", "Off"], if self.store.get("netherflow.vedit") == "Off" { "Off" } else { "On" }, "The song's video behind the lyrics (uses more data)."));
            if self.store.get("netherflow.vedit") != "Off" {
                // (the qualities the video now playing has, each a size of its own — the user's word, 21 Dec: "it shows
                // 4k even if the video doesn't have 4k" —; all four till its sizes are known; the one in force the
                // sharpest it has up to the one picked)
                let picked = VQ.iter().position(|x| x.0 == self.store.get("netherflow.vq")).unwrap_or(1);
                let has = self.mv_has();
                let mut have: Vec<usize> = (0..VQ.len()).filter(|&k| has.is_none_or(|h| h.iter().any(|&l| l <= VQ[k].1 && (k == 0 || l > VQ[k - 1].1)))).collect();
                if have.is_empty() {
                    have = (0..VQ.len()).collect();
                }
                let cur = have.iter().rev().find(|&&k| k <= picked).or(have.first()).map_or("HD", |&k| VQ[k].0);
                let sizes = has.map_or(String::new(), |h| format!(" This video: {}.", h.iter().map(|l| if *l == 2160 { "4K".into() } else { format!("{l}p") }).collect::<Vec<_>>().join(" | ")));
                mine.push(row("Video quality", crate::pfind::names(have.iter().map(|&k| VQ[k].0).collect()), cur, &format!("{}Low 480p | HD 1080p | QHD 1440p | 4K 2160p.{sizes}", vq_short(picked, &have, has))));
            }
        }
        // (the Video link right under Extreme lyrics whenever they're on, whatever the background — the user's word, 21 Dec:
        // "the video link should be there")
        if on {
            rows.retain(|r| r.label != mv::LINK);
            mine.splice(1..1, self.own_row());
        }
        let i = rows.iter().position(|r| r.label == after).unwrap_or(i);
        for (k, r) in mine.into_iter().enumerate() {
            rows.insert(i + 1 + k, r);
        }
        // (… after Background beat — the long Extreme look goes there, settings.rs, so after it —: while they're on;
        // Mixed's own while it's Mixed, In themes with a theme on)
        let mixed = self.kin_look().is_none();
        ks.retain(|r| on && (mixed || !MIXED.contains(&r.label)) && (r.label != K_THEMES || self.theme().is_some()));
        let at = rows.iter().position(|r| r.label == "Background beat").or_else(|| rows.iter().rposition(|r| LABELS.contains(&r.label))).map_or(rows.len(), |j| j + 1);
        for (k, r) in ks.into_iter().enumerate() {
            rows.insert(at + k, r);
        }
        rows
    }

    // (the sizes of the video now playing, as Video quality offers them: None till they're known)
    fn mv_has(&self) -> Option<&[u32]> {
        let id = self.own_video().map(|v| format!("own:{v}")).or_else(|| self.pl.current.as_ref().map(|t| t.id.clone()))?;
        let h = &self.extreme.mv.has;
        (h.0 == id && !h.1.is_empty()).then_some(h.1.as_slice())
    }

    pub fn extreme_row(&self, label: &str) -> Option<String> {
        // (only its own rows build the mood menu's: every row of Settings after it in main.rs's part_row asked here — they
        // once built it each, a frame of Settings 18 ms on a fast computer, 3 of it its own)
        if !LABELS.contains(&label) {
            return None;
        }
        if label == "Extreme lyrics" {
            // (at once: Customize's choices for them show while they're on, and ask it as the mood menu's rows are built)
            return Some(if self.store.get("netherflow.kinetic") == "On" { "Music video" } else { "Off" }.into());
        }
        let rows = self.extreme_rows(self.mood_rows(), "Background quality");
        rows.into_iter().find(|r| r.label == label).map(|r| r.cur)
    }

    pub fn extreme_set(&mut self, _ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            "Extreme lyrics" => {
                self.store.set("netherflow.kinetic", if v == "Music video" { "On" } else { "" });
                if v == "Music video" {
                    // (picked by that name, the music video comes with them: Music video On — Off on its own row keeps
                    // them without it)
                    self.store.set("netherflow.vedit", "");
                }
            }
            "Extreme look" => {
                let k = NAMES.iter().find(|n| n.1 == v).map_or("", |n| n.0);
                if k == "strobe" {
                    self.flash_note();
                }
                self.store.set("netherflow.kinlook", k);
                self.extreme.shot = None;
            }
            "Emoji" => self.store.set("netherflow.kinemoji", if v == "Off" { "Off" } else { "" }),
            "Video quality" => {
                self.store.set("netherflow.vq", if v == "HD" { "" } else { v });
                self.mv_stop(); // (looked for afresh at it: its list kept, no search again)
            }
            "Music video" => {
                self.store.set("netherflow.vedit", if v == "Off" { "Off" } else { "" });
                if v == "Off" {
                    self.mv_stop();
                } else if !cfg!(any(windows, target_os = "linux", target_os = "android")) {
                    self.say("Music video: not built yet");
                }
            }
            _ => return false,
        }
        true
    }

    pub fn extreme_log(&self) -> Vec<String> {
        let e = &self.extreme;
        let on = self.store.get("netherflow.kinetic") == "On";
        let look = self.kin_look().map_or("Mixed", |k| NAMES.iter().find(|n| n.0 == looks::LOOKS[k].key).map_or("?", |n| n.1));
        let shot = e.shot.as_ref().map_or("-".to_string(), |s| format!("{} {}", s.key, s.look.map_or("break", |k| looks::LOOKS[k].key)));
        let why = if !on {
            "off"
        } else if self.still {
            "off: software graphics"
        } else if e.shown {
            "showing"
        } else {
            "not on the lyrics"
        };
        let emoji = if self.store.get("netherflow.kinemoji") == "Off" { "Off" } else { "On" };
        let made = gpu::MADE_MS.load(std::sync::atomic::Ordering::Relaxed);
        // (and the last frame's darkness, glow and kick share, the brightest flash so far: Customize's choices — knobs/extreme.rs)
        let fx = format!(" | dark {:.2} | glow {:.2} | kick x{:.2} | flash {:.2}", e.fx[0], e.fx[1], e.fx[2], e.fx[3]);
        vec![format!("   extreme {why} | look {look} | emoji {emoji} | shot {shot} | frames {} | slowest frame {:.1} ms | passes made in {made} ms{fx}", e.drawn, e.slow_ms), self.mv_log()]
    }

    fn flash_note(&mut self) {
        if self.store.get("netherflow.flashnote").is_empty() {
            self.store.set("netherflow.flashnote", "1");
            self.toast = Some((FLASH.to_string(), self.t, self.t + 9.));
        }
    }

    /// The stage's moment, from the lyrics (lyrics.rs, each frame they're on the stage): the lyrics' clock, their timed
    /// lines (none: not showing lines), the line being sung, and its words as shown with their times. Whether Extreme
    /// lyrics are drawn over the stage.
    pub fn extreme_line(&mut self, t: f64, l: Option<&Lyr>, idx: Option<usize>, deck: impl Fn(usize, &Lyr) -> (Vec<String>, Vec<(f64, f64)>)) -> bool {
        let seen = self.extreme_on() && !self.home;
        let e = &mut self.extreme;
        (e.seen, e.bare, e.t, e.line, e.room) = (seen, false, t, None, None);
        if !seen {
            return false;
        }
        if let (Some(l), Some(i)) = (l, idx) {
            let key = (l as *const Lyr as usize, i, crate::roman::on());
            if e.deck_for != Some(key) {
                e.deck = deck(i, l);
                e.deck_for = Some(key);
            }
            let line = &l.lines[i];
            let sec = line.sec.and_then(|k| l.secs.get(k)).map_or(String::new(), |s| s.name.clone());
            let around = [i.checked_sub(1).and_then(|k| l.lines.get(k)).map_or(String::new(), |x| x.text.clone()), l.lines.get(i + 1).map_or(String::new(), |x| x.text.clone())];
            e.line = Some(LineIn { idx: i, text: line.text.clone(), sec, words: e.deck.0.clone(), times: e.deck.1.clone(), at: line.t, around, part: line.sec });
        }
        true
    }

    /// A song with no timed words, where its cover would show by itself (lyrics.rs): with Extreme lyrics on and their
    /// music video On, its video's looked for all the same and, once a frame of it is up, it's the stage — the cover
    /// fading away, nothing over the video (no words to lay out, no ground). The user's word, 15 Dec: "make sure for
    /// every music i get the video cause i am not getting for a lot of music's". False: the cover by itself.
    pub fn extreme_bare(&mut self) -> bool {
        let on = self.extreme_on() && !self.home && self.store.get("netherflow.vedit") != "Off";
        let e = &mut self.extreme;
        (e.seen, e.bare, e.line, e.room) = (on, on, None, None);
        on && e.mv.shown
    }

    /// The deck's turn (lyrics.rs, as it picks its look): while Extreme lyrics show, it's drawn in Classic and hidden
    /// under them; the lyrics' room (the stage less the song map) is where the words go.
    pub fn extreme_deck(&mut self, p: &mut egui::Painter, room: egui::Rect) -> bool {
        if self.extreme.seen {
            self.extreme.room = Some(room);
            p.set_invisible();
        }
        self.extreme.seen
    }

    /// Whether they, or a music video, are what's seen behind the app's panels and not the backdrop alone (as the last frame
    /// had it): glass then has their own light in it, none of the mood's (screen.rs, glass.wgsl).
    pub fn extreme_covers(&self) -> bool {
        let e = &self.extreme;
        e.mv.shown || e.shown && e.line.is_some()
    }

    /// Their place: over the backdrop, under everything else (screen.rs, after the backdrop).
    pub fn extreme_under(&mut self, p: &egui::Painter) {
        self.extreme.mv.at = Some(p.add(egui::Shape::Noop)); // (the music video, under them: mv.rs)
        self.extreme.at = Some(p.add(egui::Shape::Noop));
    }

    // (the page's kinShot: which words are up now, and in what look)
    fn kin_shot(&mut self, now: f64, o: &Opts) {
        let forced = self.kin_look();
        let title = self.pl.current.as_ref().map_or(String::new(), |t| t.title.clone());
        let (a, b) = (self.pal[1], self.pal[2]);
        let emo_on = self.store.get("netherflow.kinemoji") != "Off";
        let skin = self.skin();
        let ticked = self.x_ticked();
        let e = &mut self.extreme;
        let Some(li) = e.line.as_ref() else {
            e.shot = None;
            return;
        };
        if !lay::has_word(&li.text) {
            // an instrumental break (or a line that's only "♪"): no words, only the ground and its light, with the music
            let key = format!("b{}", li.idx);
            if e.shot.as_ref().is_none_or(|s| s.key != key) {
                e.shot = Some(Shot { key, look: None, ground: NIGHT, seed: (now % 1000.) as f32 / 1000., t0: now, cut: now, ..Default::default() });
            }
            return;
        }
        let shown = li.words.join(" "); // (romanized, when that's on)
        if e.line_idx != Some(li.idx) || e.line_txt != shown || e.most != o.most {
            e.line_idx = Some(li.idx);
            e.line_txt = shown;
            e.most = o.most;
            let mut list: Vec<(String, usize, Option<String>)> = Vec::new();
            for (i, w) in li.words.iter().enumerate() {
                let (em, rest) = looks::split_emoji(w);
                let t = lay::word(&rest);
                if lay::has_word(&t) {
                    let em = em.or_else(|| looks::emoji_for(&t));
                    list.push((t, i, em));
                } else if let (Some(em), Some(last)) = (em, list.last_mut()) {
                    last.2.get_or_insert(em);
                }
            }
            e.words = list.iter().map(|x| x.0.clone()).collect();
            e.idx = list.iter().map(|x| x.1).collect();
            e.em = list.into_iter().map(|x| x.2).collect();
            e.chunks = lay::chunks(&e.words, o.most);
        }
        let t = e.t;
        let n = e.idx.iter().enumerate().filter(|(_, &i)| li.times.get(i).is_some_and(|x| t > x.0)).map(|(j, _)| j + 1).last().unwrap_or(0);
        if n == 0 {
            return; // (the line's first word not sung yet: the last shot holds)
        }
        let Some(ci) = e.chunks.iter().position(|&(a, b)| n - 1 >= a && n - 1 < b) else { return };
        let (a0, b0) = e.chunks[ci];
        let key = format!("{}:{ci}", li.idx);
        if e.shot.as_ref().is_some_and(|s| s.key == key) {
            return;
        }
        // a cut: the next shot, in another look — a chorus's loud, a verse's quieter (and now and then the other kind)
        let h = crate::moods::hash(&format!("{title}{key}"));
        let mut r = Rand::new(h);
        let lname = li.sec.to_lowercase();
        let loud = lname.contains("chorus") || lname.contains("hook");
        let coin = r.f() < 0.2;
        let from_loud = match o.mood {
            1 => false, // (Customize's Extreme Mixed mood: Calm only)
            2 => true,  // (… Loud only)
            _ => coin != loud,
        };
        // (a theme on: its own looks alone; none: every look but the themes' — and of them those ticked: mixed_pool)
        let own = looks::OWN.iter().find(|t| t.0 == skin).map(|t| t.1);
        let pool = mixed_pool(from_loud, own, o.all, &ticked, e.mv.shown, !motion() || !o.flashes);
        // (Customize's Extreme look changes: the look kept for the rest of the line, or of the song's part — a line in no
        // part, for itself)
        let unit = match o.changes {
            1 => Some(format!("{title}\n{}", li.idx)),
            2 => Some(li.part.map_or_else(|| format!("{title}\n{}", li.idx), |p| format!("{title}\n\n{p}"))),
            _ => None,
        }
        .map(|u| crate::moods::hash(&u));
        let kept = unit.and_then(|u| e.hold.filter(|h| h.1 == u)).map(|h| h.0).filter(|_| forced.is_none());
        let fresh: Vec<usize> = pool.iter().copied().filter(|k| !e.recent.contains(k)).collect();
        let look = forced.or(kept).unwrap_or_else(|| r.pick(if fresh.is_empty() { &pool } else { &fresh }));
        let mx = a[0].max(a[1]).max(a[2]).max(0.01);
        let acc = [a[0] / mx, a[1] / mx, a[2] / mx];
        if kept.is_none() {
            e.recent.insert(0, look);
            e.recent.truncate(6);
        }
        e.hold = unit.filter(|_| forced.is_none()).map(|u| (look, u));
        let words = e.words[a0..b0].to_vec();
        let em = e.em[a0..b0].to_vec();
        if emo_on {
            for c in em.iter().flatten() {
                e.emo.get(c, now); // (asked for at the cut: there by the time its word's sung)
            }
        }
        let times = e.idx[a0..b0].iter().map(|&i| li.times.get(i).copied().unwrap_or((0., 0.))).collect();
        let lk = &looks::LOOKS[look];
        let seed = r.f();
        let roll = (r.f() - 0.5) * 0.3;
        let raw = ground_laid((lk.ground)(&mut r));
        // (Customize's Extreme grounds: the app's own background behind every look — Stickman's paper as it is; and its
        // colours, read on what's behind them: recolour)
        let ground = if !o.app_bg { raw } else if skin == "Stickman" { CLEAR } else { NIGHT };
        let light = |g: u8| matches!(g, PAPER | WHITE | LIME | CLEAR);
        let mb = b[0].max(b[1]).max(b[2]).max(0.01);
        let col = recolour((lk.colors)(&mut r, acc, [b[0], b[1], b[2]]), o, acc, [b[0] / mb, b[1] / mb, b[2] / mb], light(raw), light(ground));
        let before = if ci > 0 { e.words[e.chunks[ci - 1].0..e.chunks[ci - 1].1].join(" ") } else { li.around[0].clone() };
        let (line_no, line_t, sec, around) = (li.idx, li.at, li.sec.clone(), li.around.clone());
        let pool = if from_loud { "from the loud looks" } else { "from the calm looks" };
        e.shot = Some(Shot { key, look: Some(look), words, em, times, h, seed, roll, t0: now, cut: now, ground, col, line_no, line_t, sec, around, before, ci, pool, ..Default::default() });
        if lk.key == "strobe" {
            self.flash_note(); // (the warning when a strobe shot first comes, not with any look)
        }
    }

    // the album cover, for the looks that show it through their letters: read on a thread of its own when the song
    // changes (as the island reads it: a found song's from its address, a file's from its tags, a pretend song's its own)
    fn kin_cover(&mut self) {
        let key = self.pl.current.as_ref().map_or(String::new(), |t| format!("{}
{}", t.id, if t.art.is_empty() { String::new() } else { crate::search::art_url(&t.art, 600) }));
        let e = &mut self.extreme;
        let came = e.cover_in.lock().unwrap().take().filter(|x| x.0 == e.cover_for);
        if let Some((k, p)) = came {
            e.cover = Some(Arc::new(p));
            self.note(format!("extreme cover in: {}", k.lines().next().unwrap_or("")));
            return;
        }
        if key == e.cover_for || !crate::net::agreed() {
            return;
        }
        (e.cover_for, e.cover) = (key.clone(), None);
        e.sheets += 1;
        let (back, id) = (e.cover_in.clone(), e.sheets);
        #[cfg(any(windows, target_os = "linux", target_os = "android"))]
        std::thread::spawn(move || {
            let Some(im) = crate::island::art_bytes(&key).and_then(|b| image::load_from_memory(&b).ok()) else { return };
            let im = if im.width().max(im.height()) > 2048 { im.thumbnail(2048, 2048) } else { im }.into_rgba8(); // (inside what a card takes)
            *back.lock().unwrap() = Some((key, crate::gfx::Pic { id, w: im.width(), h: im.height(), rgba: im.into_raw() }));
        });
        #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
        let _ = (back, id); // ponytail: the island's cover reader is Windows' and Linux's only: plain letters elsewhere, for now
    }

    /// Off: what they kept — the fonts' words, the atlas' pixels, the emoji, the cover — let go, and the graphics card's
    /// textures; on again, made afresh as the first time. (So too when that card is gone: main.rs, forget)
    pub fn extreme_let_go(&mut self) {
        let e = &mut self.extreme;
        *e = State { mv: std::mem::take(&mut e.mv), at: None, sheets: e.sheets, cover_in: e.cover_in.clone(), ..State::default() };
        raster::let_go();
        gpu::Gpu::let_go();
        trim();
    }

    /// A frame of Extreme lyrics (screen.rs, once everything else is drawn), into their place under it.
    pub fn extreme_over(&mut self, c: &Cx) {
        let Some(slot) = self.extreme.at.take() else { return };
        self.extreme.shown = std::mem::take(&mut self.extreme.seen);
        self.mv_frame(c);
        if !self.extreme_on() && std::mem::take(&mut self.extreme.held) {
            self.extreme_let_go();
        }
        if !self.extreme.shown || std::mem::take(&mut self.extreme.bare) {
            return; // (a song with no timed words: its music video alone — extreme_bare)
        }
        let started = std::time::Instant::now();
        let now = self.flow * 1000.; // (paused.rs)
        let t0 = *self.extreme.t0.get_or_insert(now);
        // (the words' picture: 1.25 pixels per point at most)
        let d = c.ppp.min(if crate::phone::on() { 3. } else { 1.25 }); // (a phone's points are small and its screen sharp)
        let (cw, ch) = ((c.w * d).round().max(1.), (c.h * d).round().max(1.));
        let o = self.x_opts(); // (Customize's choices for them: knobs/extreme.rs)
        self.kin_shot(now, &o);
        self.kin_cover();
        let (emo_on, forced, skin) = (self.store.get("netherflow.kinemoji") != "Off", self.kin_look().is_some(), self.skin());
        let mo = motion();
        let kick = if mo { c.kick } else { 0. };
        let room = self.extreme.room;
        let (pair_lh, script) = (crate::fonts::now().lh, crate::fonts::now().script);
        let e = &mut self.extreme;
        let (mut laid, mut shot) = (None, None);
        if let Some(s) = e.shot.as_mut().filter(|s| s.look.is_some() && !s.laid) {
            let lk = &looks::LOOKS[s.look.unwrap()];
            let area = room.map_or(lay::Bx { x0: 0., y0: 0., x1: cw, y1: ch }, |r| lay::Bx { x0: r.min.x * d, y0: r.min.y * d, x1: r.max.x * d, y1: r.max.y * d });
            let t = std::time::Instant::now();
            s.lay = lay::layout(&mut e.fonts, &s.words, s.h, lk, area, pair_lh, script, &o.lay);
            (lk.prep)(s, &mut e.fonts);
            e.sheets += 1;
            let sheet = raster::raster(&mut s.ents, e.sheets);
            s.geo = s.ents.list.iter().map(|x| Geo { w: x.w, h: x.h, uv: x.uv, ax: x.ax }).collect();
            s.sheet = Some(Arc::new(sheet));
            s.laid = true;
            let name = NAMES.iter().find(|n| n.0 == lk.key).map_or(lk.key, |n| n.1);
            let rows: Vec<String> = s.lay.rows.iter().map(|r| r.iter().map(|&k| s.lay.words[k].t.clone()).collect::<Vec<_>>().join(" ")).collect();
            let fs: Vec<String> = s.lay.words.iter().map(|w| format!("{:.0}", w.fs)).collect();
            laid = Some(format!(
                "extreme laid out {} {name} ({}) | {}: {} | ground {} | rows {} | fs {} | entries {} | atlas {} rows | {:.1} ms | face {}",
                s.key,
                lk.key,
                if s.sec.is_empty() { "-" } else { &s.sec },
                if forced { "picked" } else { s.pool },
                GROUNDS[s.ground as usize],
                rows.iter().map(|r| format!("{r:?}")).collect::<Vec<_>>().join(" / "),
                fs.join(","),
                s.ents.list.len(),
                s.sheet.as_ref().map_or(0, |x| x.h),
                t.elapsed().as_secs_f32() * 1000.,
                raster::face(if o.lay.pair { None } else { lk.font })
            ));
            // (and how Customize's choices laid it: its words, the room they keep inside, its colours — the tests')
            let (b, hex) = (s.lay.bx, |c: [f32; 3]| c.iter().fold(0u32, |x, v| (x << 8) | (v.clamp(0., 1.) * 255.).round() as u32));
            shot = Some(format!("extreme shot {} | words {} | room {:.0} {:.0} {:.0} {:.0} | colours #{:06x} #{:06x} #{:06x}", s.key, s.words.len(), b.x0, b.y0, b.x1, b.y1, hex(s.col.fill), hex(s.col.line), hex(s.col.echo)));
        }
        let s = e.shot.as_ref();
        let look = s.and_then(|s| s.look).map(|k| &looks::LOOKS[k]);
        let empty: [Geo; 0] = [];
        let mut k = K {
            now,
            kick: kick * o.kick, // (Customize's Extreme kick and zoom)
            f: ch * 1.1,
            cx: s.filter(|s| s.laid).map_or(cw / 2., |s| s.lay.cx),
            cy: s.filter(|s| s.laid).map_or(ch / 2., |s| s.lay.cy),
            ws: Vec::new(),
            nk: -1,
            sprites: Vec::new(),
            flash: 0.,
            invert: 0.,
            ground: None,
            fill: s.map_or([1.; 3], |s| s.col.fill),
            line: s.map_or([0.; 3], |s| s.col.line),
            wear: look.map_or(0., |l| l.wear),
            geo: s.map_or(&empty[..], |s| &s.geo[..]),
            motion: mo,
            cover: e.cover.is_some(),
            flashes: o.flashes,
            bg: o.app_bg.then_some(skin == "Stickman"),
        };
        let mut v = (Vec::new(), 0);
        if let (Some(s), Some(lk)) = (s.filter(|s| s.laid), look) {
            let t = e.t;
            k.ws = s.times.iter().map(|&(a, b)| lay::WS { sung: t >= a - 0.02, age: (t - a).max(0.) as f32, p: ((t - a) / (b - a).max(0.05)).clamp(0., 1.) as f32, dur: (b - a).max(0.05) as f32 }).collect();
            if !mo {
                for w in k.ws.iter_mut() {
                    w.age = 9.; // (reduced motion: every word as it ends up, at once)
                }
            }
            k.nk = k.ws.iter().rposition(|w| w.sung).map_or(-1, |i| i as i32);
            (lk.draw)(s, &mut k);
            if emo_on {
                k.kick = kick; // (the emoji's own beat, as it was)
                emoji::react(s, &mut k, &mut e.emo, lk);
            }
            v = lay::flush(&mut k.sprites, k.f, k.cx, k.cy, s.lay.bx, cw, ch);
        }
        let ground = ground_laid(k.ground.or(s.map(|s| s.ground)).unwrap_or(NIGHT));
        let ground = if skin == "Stickman" && (ground == PAPER || ground == WHITE) { CLEAR } else { ground }; // (Stickman: on its own paper)
        let ground = if !o.app_bg { ground } else if skin == "Stickman" { CLEAR } else { NIGHT }; // (Customize's Extreme grounds: as kin_shot's)
        let (a, b) = (self.pal[1], self.pal[2]);
        let fl = mo && o.flashes; // (Customize's Extreme flashes)
        let u = gpu::Uni {
            r: [cw, ch],
            c: [k.cx / cw, k.cy / ch],
            time: ((now - t0) / 1000. % 1000.) as f32,
            kick: kick * o.kick,
            burst: s.filter(|_| mo).map_or(0., |s| (-(now - s.cut) / 140.).exp() as f32) * o.kick,
            ground: ground as f32,
            seed: s.map_or(0., |s| s.seed),
            glow: look.map_or(1., |l| l.glow) * o.glow,
            invert: if fl { k.invert } else { 0. },
            flash: if fl { k.flash } else { 0. },
            col_a: [a[0], a[1], a[2], 1.],
            col_b: [b[0], b[1], b[2], 1.],
            vid: e.mv.shown as u8 as f32,
            dark: o.dark,
            ..Default::default()
        };
        e.fx = [u.dark, u.glow, o.kick, e.fx[3].max(u.flash)];
        let (sent, came) = if gpu::ready() { e.emo.take() } else { Default::default() };
        let frame = gpu::Frame { size: [cw as u32, ch as u32], u, v: v.0, ne: v.1, sheet: s.and_then(|s| s.sheet.clone()), emoji: sent, cover: e.cover.clone() };
        e.held = true;
        c.p.set(slot, egui::Shape::Callback(crate::smooth::callback_no_pic(c.s, frame))); // (painted again under the panels' frost: gfx.rs)
        e.drawn += 1;
        let ms = started.elapsed().as_secs_f32() * 1000.;
        if e.drawn > 30 {
            e.slow_ms = e.slow_ms.max(ms);
        }
        for l in [laid, shot].into_iter().flatten() {
            self.note(l);
        }
        for c in came {
            self.note(format!("extreme emoji in: {c}"));
        }
    }
}

#[cfg(test)]
mod vq_tests {
    use super::vq_short;

    #[test]
    fn video_quality_says_when_the_picked_one_isnt_there() {
        assert_eq!(vq_short(3, &[0, 1], Some(&[1080, 720, 360])), "4K isn't there for this video: playing 1080p. ");
        assert_eq!(vq_short(2, &[1, 3], Some(&[2160, 1080])), "QHD isn't there for this video: playing 1080p. ");
        assert_eq!(vq_short(0, &[1], Some(&[1080])), "Low isn't there for this video: playing 1080p. ");
        assert_eq!(vq_short(1, &[0, 1], Some(&[1080, 360])), "");
        assert_eq!(vq_short(3, &[0, 1, 2, 3], None), "");
    }
}

#[cfg(test)]
mod knob_tests {
    use super::*;

    // (each choice as it is today: knobs/extreme.rs)
    fn today() -> Opts {
        opts(|l| crate::knobs::find(l).map_or(String::new(), |k| k.today.to_string()), [None, None])
    }

    #[test]
    fn the_choices_start_as_today() {
        let o = today();
        assert_eq!(o.lay, lay::OPTS);
        assert_eq!((o.lay.margin, o.dark, o.lay.size), (0.05, 0.3, 1.));
        assert_eq!((o.most, o.mood, o.all, o.changes, o.colours, o.app_bg), (3, 0, false, 0, 0, false));
        assert_eq!((o.glow, o.kick, o.flashes), (1., 1., true));
        for l in [K_SIZE, K_MOST, K_MARGIN, K_FONT, K_MOOD, K_LOOKS, K_THEMES, K_CHANGES, K_COLOURS, K_COLOUR2, K_GROUNDS, K_DARK, K_GLOW, K_KICK, K_FLASHES] {
            let k = crate::knobs::find(l).unwrap_or_else(|| panic!("{l}: no knob"));
            assert!(k.key.starts_with("netherflow.k.extreme.") && k.door == crate::knobs::Door::Moods, "{l}");
        }
        // (every look ticked, in the page's order: the same places as the looks')
        assert_eq!(LOOKS_ALL, LOOK_NAMES.join(" | "));
        assert!((0..59).all(|i| looks::LOOKS[i].key == NAMES[i].0));
        // (and as set)
        let set = |l: &'static str, v: &'static str| opts(move |x| if x == l { v.into() } else { crate::knobs::find(x).map_or(String::new(), |k| k.today.to_string()) }, [Some(0xff0000), None]);
        assert_eq!(set(K_SIZE, "Biggest").lay.size, 1.45);
        assert_eq!(set(K_MOST, "1 or 2").most, 2);
        assert_eq!(set(K_MOST, "Up to 5").most, 5);
        assert_eq!(set(K_MARGIN, "12").lay.margin, 0.12);
        assert!(set(K_FONT, "Your lyrics font").lay.pair);
        assert_eq!(set(K_MOOD, "Loud only").mood, 2);
        assert_eq!(set(K_CHANGES, "Every song part").changes, 2);
        assert_eq!(set(K_COLOURS, "Yours").yours, [[1., 0., 0.]; 2]);
        assert_eq!(set(K_DARK, "80").dark, 0.8);
        assert_eq!(set(K_GLOW, "Off").glow, 0.);
        assert_eq!(set(K_KICK, "Strong").kick, 1.5);
        assert!(!set(K_FLASHES, "Off").flashes);
    }

    // today's choice of looks (kin_shot before the choices)
    fn pool_before(loud: bool, own: Option<&[&str]>, video: bool, calm: bool) -> Vec<usize> {
        let base: Vec<usize> = (0..looks::LOOKS.len()).filter(|&k| looks::LOOKS[k].pool != if loud { Pool::Calm } else { Pool::Loud }).collect();
        let ours = |k: &usize| own.map_or(!looks::LOOKS[*k].skin, |o| o.contains(&looks::LOOKS[*k].key));
        let mut pool: Vec<usize> = base.iter().copied().filter(ours).collect();
        if pool.is_empty() {
            pool = if own.is_some() { (0..looks::LOOKS.len()).filter(ours).collect() } else { base };
        }
        if video && pool.iter().any(|&k| !mv::PAPER.contains(&looks::LOOKS[k].key)) {
            pool.retain(|&k| !mv::PAPER.contains(&looks::LOOKS[k].key));
        }
        if calm && pool.len() > 1 {
            pool.retain(|&k| looks::LOOKS[k].key != "strobe");
        }
        pool
    }

    #[test]
    fn mixed_picks_as_today_until_told() {
        let all = [true; 59];
        let none = [false; 59];
        let owns: Vec<Option<&[&str]>> = std::iter::once(None).chain(looks::OWN.iter().map(|o| Some(o.1))).collect();
        for own in &owns {
            for (loud, video, calm) in (0..8).map(|b| (b & 1 > 0, b & 2 > 0, b & 4 > 0)) {
                let was = pool_before(loud, *own, video, calm);
                assert_eq!(mixed_pool(loud, *own, false, &all, video, calm), was);
                assert_eq!(mixed_pool(loud, *own, false, &none, video, calm), was, "none ticked: every one");
            }
        }
        let at = |key: &str| looks::LOOKS.iter().position(|l| l.key == key).unwrap();
        // (two ticked: those alone, whichever part of the song)
        let mut two = [false; 59];
        two[at("slam")] = true;
        two[at("echo")] = true;
        for loud in [false, true] {
            let p = mixed_pool(loud, None, false, &two, false, false);
            assert!(!p.is_empty() && p.iter().all(|&k| two[k]), "{p:?}");
        }
        // (a theme's own looks, or with All looks every look but the other themes')
        let (name, own) = looks::OWN[0];
        let p = mixed_pool(true, Some(own), true, &all, false, false);
        assert!(p.iter().any(|&k| !own.contains(&looks::LOOKS[k].key)), "{name}: all looks");
        assert!(p.iter().all(|&k| own.contains(&looks::LOOKS[k].key) || !looks::LOOKS[k].skin));
        // (flashes off: no strobe while another's left)
        let mut st = [false; 59];
        st[at("strobe")] = true;
        st[at("slam")] = true;
        assert!(!mixed_pool(true, None, false, &st, false, true).contains(&at("strobe")));
    }

    #[test]
    fn colours_read_on_what_is_behind() {
        let own = Cols { fill: [0.9, 0.2, 0.3], line: [0., 0., 0.], echo: [0.3, 0.6, 0.9], hl: [1., 1., 0.] };
        let same = |a: Cols, b: Cols| a.fill == b.fill && a.line == b.line && a.echo == b.echo && a.hl == b.hl;
        let mut o = today();
        let (a, b) = ([1., 0.5, 0.2], [0.2, 0.5, 1.]);
        // (the look's own, on its own ground: as it was)
        for lit in [false, true] {
            assert!(same(recolour(own, &o, a, b, lit, lit), own));
        }
        // (… on the app's dark background in place of its paper: a near-black taken to white; on paper, bright goes dark)
        let ink = Cols { fill: [0.05; 3], ..own };
        assert_eq!(recolour(ink, &o, a, b, true, false).fill, looks::kc::WHITE);
        assert!(luma(recolour(own, &o, a, b, false, true).fill) <= 0.121);
        o.colours = 2;
        assert_eq!(recolour(own, &o, a, b, false, false).fill, looks::kc::WHITE);
        assert!(luma(recolour(own, &o, a, b, true, true).fill) <= 0.121, "white words on paper go dark");
        o.colours = 3;
        o.yours = [[1., 0., 0.], [0., 0., 1.]];
        let c = recolour(own, &o, a, b, false, false);
        assert_eq!((c.fill, c.echo, c.line), ([1., 0., 0.], [0., 0., 1.], own.line));
        o.colours = 1;
        assert_eq!(recolour(own, &o, a, b, false, false).fill, a);
    }
}
