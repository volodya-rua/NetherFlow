// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The phone's app: its screens are Kotlin's own (android/, Jetpack Compose), this program under them. What they show is
//! said here as JSON, sent when it changes — `now` (the song), `theme`, `page` (the page open, as blocks), `sheet` (what's
//! open over it: a song's options, the queue, Settings), `toast` —, and what a finger presses there comes back as a word,
//! done here as the computer's own presses are. Only the backdrop and the stage (the lyrics, the cover, the visualiser) are
//! drawn by this program, on the picture behind the Kotlin screens.
//!
//! The words a press sends (`do`):
//!   #…              an `Act` a page gave out (App::tap)
//!   row:<i>         the open page's i-th song (State::songs) played in its list; more:<i>: its options
//!   tab:<name>      home, explore, search, library
//!   back            what's on top closed, else the page before
//!   anything else   `named`'s words (toggle, next, seek:<0..1>, set:<row>=<choice>, tick:<row>=<name>, …), then pages.rs' and panels.rs' own
//! A press with a value (a slider, a box typed in, a choice) sends its word, "=", and the value.
//!
//! The blocks a page or a sheet is made of (each {"k": …}; Blocks.kt draws them; `do`, `menu`: words; art: see art()):
//!   hero    {t, s, over, art|arts|icon, round, small, note, btns:[btn]}      the head of a list, an artist, an album; small: its picture beside its name
//!   title   {t, x, do}                                                       a section's name; x: its press's word ("See all")
//!   songs   {rows:[{id,t,a,x,art,off,liked,p,do,menu,drop}], move, at}  p: how far it was heard, 0..1;            no do: row:<at+i> / more:<at+i>; move: "<word>:<from>:<to>"
//!   cards   {items:[{t,s,art|arts|icon,round,look,n,ghost,do,menu}]}         a row that runs sideways; look: Settings › Tiles (1 Classic, 2 Folders, 3 CD cases); n: its count; ghost: an empty one's dashes
//!   grid    {items:[…as cards]}                                              two across
//!   tiles   {items:[{t,s,art|arts|icon,do}]}                                 two across, small
//!   chips   {items:[{t,on,do}]}
//!   rows    {items:[{icon,art,round,t,s,x,on,do,menu,bad}]}                  on: a switch; bad: red
//!   choice  {t,s,cur,opts:[…],do}                                            sends do=<choice>
//!   slider  {t,s,v,from,to,step,unit,do}       step {the same: − and +}      sends do=<v>
//!   btns    {items:[{t,icon,do,main,bad,go}]}                                go: words with a line under them, no pill
//!   text    {t, style: body|note|big|kick}                                   big: home's two lines (t, s)
//!   input   {id,v,hint,go,do,live,lines}                                     sends do=<words> on Enter or its button (go), live: as they're typed
//!   stats   {items:[{v,t}]}        bars {items:[{t,v,x}]} (v: 0..1)          numbers; a chart
//!   eq      {bands:[{t,v}],from,to,do}                                       sends do=<i>:<v>
//!   moods   {items:[{t,c:[bg,a,b,ink],on,do}]}   themes {the same}
//!   empty   {icon,t,s,x,do}        busy {t}        meter {t,v}
//!   code    {t,do}                 a link or a code to copy: do copies it
//!   qr      {v}                    a link as a QR code
//!   colour  {t,v,do}               one of your own colours: sends do=<rrggbb>
//!   picture {art,v}                a picture as wide as the page (v: its width by its height)
//! A sheet says too: find, what its search field asks; tabs, each of its titles a page of its own, swiped; at, the page to show.
use crate::{model::Track, screen::Cx, settings, Act, App, Ask, Menu, Panel, View};
use eframe::egui::{self, pos2, vec2, Rect};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

mod own;
pub(crate) mod pages;
pub(crate) mod panels;

/// The screens are Kotlin's: draw() makes the backdrop and the stage alone. (NETHERFLOW_KOTLIN=1 on a computer: the tests —
/// what would be sent goes in the --log, a line each: "phone page {…}"; the --do word phone:<word> presses.)
static ON: AtomicBool = AtomicBool::new(false);
pub fn on() -> bool {
    ON.load(Relaxed)
}
/// This is a TV, as Kotlin found it (Core.kt); `DEAF`: with no microphone, or nothing that knows what's said to it.
pub static TV: AtomicBool = AtomicBool::new(false);
pub static DEAF: AtomicBool = AtomicBool::new(false);
pub fn tv() -> bool {
    TV.load(Relaxed)
}
/// A phone's words, or a TV's: it's worked with its remote.
pub fn or_tv(phone: &'static str, on_tv: &'static str) -> &'static str {
    if tv() { on_tv } else { phone }
}
/// On mobile data now (a computer's never said to be).
pub fn metered() -> bool {
    own::METERED.load(Relaxed)
}
pub fn start() {
    ON.store(true, Relaxed);
}

pub const TABS: [&str; 4] = ["home", "explore", "search", "library"];

pub struct State {
    acts: HashMap<String, Act>, // (what a page's presses do, by the words given out for them)
    sent: HashMap<&'static str, u64>, // (what each kind last said)
    pub due: bool, // (something was pressed, or came: looked at again now — else twice a second)
    looked: Option<Instant>,
    light: bool, // (the volume moved: said at once, the pages not looked at again for it)
    kept: Option<(Vec<Track>, u64)>, // (the list's page as last built: its songs, the rest of what it shows — pages.rs, list_key)
    pause: f32, // (how long till they're looked at by themselves again: a page long to say — a list of thousands —, seldom)
    at: (f64, Option<Instant>, (bool, bool)), // (the song's place as last said, when, and whether it was playing, and not heard yet)
    pub tab: usize,
    paths: [Vec<View>; 4], // (each tab's pages, the last the one open)
    pub songs: Vec<Track>, // (the open page's songs: row:<i>, more:<i>)
    pub list: Option<String>, // (the playlist they're in, if it's one of the library's)
    rows: Vec<Track>, // (the songs whose rows are on the screen: whether they have lyrics is looked up — lyrics.rs)
    liked: std::collections::HashSet<String>, // (the liked songs, for a row's heart)
    /// The stage on the screen, in points (x, y, w, h), how far the player is up (0 … 1), and how much is there of what's
    /// beside the sung line while its controls are (Horizontal layout's Classic: none till they go); then where it is and
    /// how tall once Hide controls has faded them; the timeline's place.
    pub stage: [f32; 8],
    hide: (f32, f32, Option<f64>), // (how far they've gone, from and to — 0: there —, and since when: phone_gone)
    pub rooms: Option<[Rect; 2]>, // (the lyrics' room with the controls and without, as the stage is drawn: stage_rooms)
    pub hud: [f32; 2],  // (a theme's clock or dash in the head: its right end, its middle; 0: not there)
    pub disc: [f32; 2], // (the play button's middle: Redline's rev counter goes round it)
    pub line: [f32; 5], // (its place and size, and how much of it shows: faded as the controls are)
    alone: Option<Instant>, // (since when home waits for what a new background costs: phone_bar)
    pub area: f32, // (the screen's own, in square points: what a background costs there — settings.rs)
    pub room: f32, // (how long a background's picture may take the graphics, ms)
    pub small: bool, // (a window with no room for the new panels' pages, beside another app: the cards — Spread.kt)
    dim: [f32; 4], // (how far a page wants the backdrop toned towards its colour; where that began, is, and how far along)
    pub group: String, // (the section of Settings open)
    pub vol: bool, // (the volume's little panel open)
    pub snd: bool, // (the sound button's: sounds.rs's rows)
    pub own: own::Own, // (the phone's own settings: what it's connected to)
    pub again: bool, // (the start's film asked for again: said anew whether it's on)
    tell: Vec<&'static str>, // (what the phone itself is asked: Phone.kt)
    side: [f32; 4], // (Side by side's cover, as last placed: phone_side)
    edit: bool, // (Settings › Layout › Design pressed: Kotlin's screens arranged — Lay.kt)
    ahead: usize, // (how many of the panels were said ahead of a press: Kotlin shows them as they were, at once)
    pub open: bool, // (the player asked up: a song picked with Settings › Open the player when a song starts On)
    pub low: bool, // (… and down: a link opened with the app shows a page, the same one that was open maybe)
    pub wheel: bool, // (Wheel mode open: Settings › Car › Wheel mode — over.rs, Kotlin's Wheel.kt)
}

impl State {
    pub fn new() -> Self {
        State { side: [0.; 4], acts: HashMap::new(), sent: HashMap::new(), due: true, looked: None, light: false, kept: None, pause: 0.5, at: (0., None, (false, false)), tab: 0, paths: Default::default(), songs: vec![], list: None, rows: vec![], liked: Default::default(), stage: [0., 0., 0., 0., 0., 1., 0., 0.], hide: (0., 0., None), rooms: None, hud: [0.; 2], disc: [0.; 2], small: false, line: [0., 0., 0., 0., 1.], alone: None, area: 3.8e5, room: 8.3, dim: [0., 0., 0., 1.], group: String::new(), vol: false, snd: false, own: Default::default(), again: false, tell: vec![], edit: false, ahead: 0, open: false, low: false, wheel: false }
    }
}

fn print(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// A song's cover as the Kotlin side asks for it (cover_file): its id, its address or file, its upload — a line each; and one
/// more once an imported song's been looked for and nobody has its cover, so it's asked for again (NO COVER FOUND then).
pub fn art(t: &Track) -> String {
    if !t.src.is_empty() {
        return format!("{}\nfile:{}", t.id, t.src);
    }
    let yt = crate::uploads::known_for(t, &[]).unwrap_or_default();
    let none = t.art.is_empty() && yt.is_empty() && crate::screen::is_bare(&t.id);
    format!("{}\n{}\n{yt}{}", t.id, t.art, if none { "\nnone" } else { "" })
}
/// A picture by its address alone (an artist's, a card's).
pub fn pic(url: &str) -> String {
    if url.is_empty() { String::new() } else { format!("\n{url}") }
}
// (a story's picture as its options make it: its number — 0: none yet —, its width by its height, a PNG)
static STORY: std::sync::Mutex<(u32, f32, Vec<u8>)> = std::sync::Mutex::new((0, 1., Vec::new()));
pub fn story_pic(im: Option<&egui::ColorImage>) {
    let mut png = Vec::new();
    if let Some(im) = im {
        let px: Vec<u8> = im.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
        let at = std::io::Cursor::new(&mut png);
        let _ = image::write_buffer_with_format(&mut { at }, &px, im.size[0] as u32, im.size[1] as u32, image::ExtendedColorType::Rgb8, image::ImageFormat::Png);
    }
    let mut s = STORY.lock().unwrap_or_else(|e| e.into_inner());
    *s = (if png.is_empty() { 0 } else { s.0.max(NEXT.fetch_add(1, Relaxed)) + 1 }, im.map_or(1., |i| i.size[0] as f32 / i.size[1].max(1) as f32), png);
}
static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
pub(crate) fn story_now() -> Option<(u32, f32)> {
    let s = STORY.lock().unwrap_or_else(|e| e.into_inner());
    (s.0 > 0).then_some((s.0, s.1))
}
// (imported songs not looked up yet whose cover a screen has just asked for: shown there, so looked up first — phone_out)
static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// A cover's file, for Kotlin's own decoder (its threads ask): `what` as art() or pic() says it, for `px` across — less
/// than none: only one kept on this device, never asked of the internet (Images.kt's warm: warm.rs).
pub fn cover_file(what: &str, px: i32) -> Option<Vec<u8>> {
    let mut l = what.split('\n');
    let (id, at, yt) = (l.next()?, l.next().unwrap_or(""), l.next().unwrap_or(""));
    if px > 0 && id.starts_with("q:") {
        SEEN.lock().unwrap_or_else(|e| e.into_inner()).push(id.to_string());
    }
    if let Some(b) = Some(id).filter(|i| !i.is_empty()).and_then(crate::saved::kept_cover) {
        return Some(b);
    }
    if at.starts_with("story:") {
        return Some(STORY.lock().unwrap_or_else(|e| e.into_inner()).2.clone()).filter(|b| !b.is_empty());
    }
    if at == "pfp:" {
        return Some(crate::about::INSTA_PIC.to_vec()); // (the maker's: insta_sheet)
    }
    // (a song with no picture anywhere: the drawn one that says so — an imported one not found yet, once it's been looked for;
    // not as a quarter of a list's picture, too small to read: faces leaves it out from then on)
    let none = |looked: bool| {
        if !id.is_empty() && (looked || !id.starts_with("q:")) {
            crate::screen::bare(id, true);
        }
        (!what.ends_with("\nface") && crate::screen::is_bare(id)).then(|| crate::screen::NO_COVER.to_vec())
    };
    if let Some(f) = at.strip_prefix("file:") {
        return crate::tags::read(std::path::Path::new(f)).cover.or_else(|| none(true));
    }
    let n = px.unsigned_abs();
    let urls = cover_urls(at, yt, n);
    if urls.is_empty() {
        return none(false);
    }
    // (or its next size up, kept from before: here already, and there without the internet)
    let kept = crate::screen::cover_kept(&urls).or_else(|| crate::screen::cover_kept(&cover_urls(at, yt, n * 2)));
    if kept.is_some() || px < 0 { kept } else { crate::screen::cover_asked(&urls, crate::screen::playing(id)).map_or_else(|gone| if gone { none(true) } else { None }, Some) }
}
/// A cover's addresses as Kotlin's pictures ask for it `px` across (cover_file): the catalogue's picture a quarter wider
/// than that at least, the full-size one, its upload's own. (Android draws a picture made smaller by skipping some of its
/// pixels: from the 1000 px one, a cover 446 px across is further from the picture itself than from the 600 px one, and
/// 223 px across from the 600 further than from the 300 — and takes two or three times the bytes)
pub fn cover_urls(at: &str, yt: &str, px: u32) -> String {
    let n = if px <= 240 { 300 } else if px <= 480 { 600 } else { 1000 };
    let mut urls = vec![crate::search::art_url(at, n), at.to_string(), if yt.is_empty() { String::new() } else { format!("https://i.ytimg.com/vi/{yt}/mqdefault.jpg") }];
    let mut seen = std::collections::HashSet::new();
    urls.retain(|u| !u.is_empty() && !u.contains(' ') && seen.insert(u.clone()));
    urls.join(" ")
}

/// How long, as the computer's rows say it: 03:07, 1:02:15.
pub fn long(s: f64) -> String {
    let s = s.max(0.) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

pub fn title(t: &str) -> Value {
    json!({ "k": "title", "t": t })
}
pub fn text(t: &str, style: &str) -> Value {
    json!({ "k": "text", "t": t, "style": style })
}
pub fn btn(t: &str, icon: &str, go: String) -> Value {
    json!({ "t": t, "icon": icon, "do": go })
}
/// … as words with a line under them (the computer's Rename, Delete).
pub fn link(t: &str, go: String) -> Value {
    json!({ "t": t, "do": go, "go": true })
}
pub fn btns(items: Vec<Value>) -> Value {
    json!({ "k": "btns", "items": items })
}
pub fn empty(icon: &str, t: &str, s: &str) -> Value {
    json!({ "k": "empty", "icon": icon, "t": t, "s": s })
}

/// An icon by its name in Kotlin (Icons.kt has the same drawings as icons.rs, by these names).
pub fn icon(i: &'static crate::icons::Icon) -> &'static str {
    macro_rules! names { ($($n:ident)*) => { $( if std::ptr::eq(i, &crate::icons::$n) { return stringify!($n); } )* } }
    names!(HOME SEARCH LIBRARY TOGETHER CAST SETTINGS EQ PREV NEXT PLAY PAUSE SHUFFLE REPEAT HEART HEART_ON SING SING_ON QUEUE HEADPHONES MORE VOL_HIGH VOL_LOW VOL_MUTE X GRIP NOTE LINE_HEART SHELF DOWN PLUS MINUS CHECK BACK CHART IMPORT MIC SPEAKER RADIO MUTE BOOK COMPASS GO PLAY_NEXT CAR QR FIND);
    // (the ones a page keeps for itself: told by their drawing)
    use crate::icons::P;
    let (full, first) = i.parts.iter().find_map(|p| match p { P::S(d) | P::W(d, _) => Some((false, *d)), P::F(d) => Some((true, *d)), _ => None }).unwrap_or((false, ""));
    match first {
        d if d.starts_with("M13.5 4.5H19.5") => "OUT",
        d if d.starts_with("M12 3.6l2.6") => if full { "STARRED" } else { "STAR" },
        d if d.starts_with("M12 7.5V12l3") => "CLOCK",
        d if d.starts_with("M8.6 15.4") => "RADIO",
        d if d.starts_with("M3 19.5c.6") => "TOGETHER",
        d if d.starts_with("M4.5 12.5V11") => "LOOP",
        d if d.starts_with("M4 7h16M4 12") => "LINES",
        d if d.starts_with("M5.5 11a6.5") => "MIC",
        d if d.starts_with("M9 16.5h6") => "STORY",
        _ => "",
    }
}

// (a computer's words for its keys, its mouse and itself, as a phone has them; then a TV)
fn phone_say(s: &str) -> String {
    let mut s = s.to_string();
    for (a, b) in [("this computer", "this phone"), ("This computer", "This phone"), (", or press V,", ""), (" (not in small windows)", ""), (" and the ← → keys", ""), ("any touch, mouse move or key brings", "any touch brings"), ("Full screen: only there.", "Full screen: only in the Visualiser and sideways."), ("double-click (or a double-tap)", "double-tap"), (" | arrow keys nudge it", "")] {
        s = s.replace(a, b);
    }
    if tv() {
        for (a, b) in [("this phone", "this TV"), ("This phone", "This TV"), ("any touch brings", "any button brings"), (" Full screen: only in the Visualiser and sideways.", ""), ("Tap the cover to switch.", "The song's name, pressed, switches too."), ("(a right press on it, or hold it)", "(hold OK on it)"), ("On a phone a long press on a row shows them.", "Hold OK on a row to see them."), ("Drag a page to its place, or press it to move it up one.", "Press a page to move it up one."), (" Swipe to change songs.", "")] {
            s = s.replace(a, b);
        }
    }
    s
}

impl App {
    /// A press given out: the word that does it (the same for the same press, so a page made again is the same page).
    pub fn tap(&mut self, a: Act) -> String {
        let k = format!("#{:x}", print(&format!("{a:?}")));
        self.phone.acts.insert(k.clone(), a);
        k
    }

    /// A song as a row of the page's own list: its presses are its place there.
    pub fn row(&self, t: &Track) -> Value {
        let by = if t.album.is_empty() { t.artist.clone() } else { format!("{} — {}", t.artist, t.album) };
        json!({ "id": t.id, "t": t.title, "a": by, "liked": self.phone.liked.contains(&t.id), "x": if t.dur > 0. { long(t.dur) } else { String::new() }, "art": art(t), "off": self.saved.has(&t.id) })
    }
    /// … and one with presses of its own: what it plays, its options.
    pub fn row_of(&mut self, t: &Track, play: Act) -> Value {
        let (go, menu) = (self.tap(play), self.options(t, None));
        let mut r = self.row(t);
        (r["do"], r["menu"]) = (go.into(), menu.into());
        r
    }
    // The song a row's ⋯ is of, by its word: one that can have lyrics (an episode can't).
    fn song_of(&self, menu: &str) -> Option<Track> {
        let t = match menu.strip_prefix("more:") {
            Some(i) => self.phone.songs.get(i.parse::<usize>().ok()?)?,
            None => match self.phone.acts.get(menu)? {
                Act::SongMenu(m) => &m.t,
                _ => return None,
            },
        };
        t.ep.is_empty().then(|| t.clone())
    }
    /// A song's options, opened.
    pub fn options(&mut self, t: &Track, list: Option<String>) -> String {
        self.tap(Act::SongMenu(Menu { t: t.clone(), by: [0.; 4], list, lists: false }))
    }
    /// A Settings row (settings.rs) as a block.
    pub fn setting(&self, r: &settings::Row) -> Value {
        let go = format!("set:{}", r.label);
        // (a phone's backdrop has its steps, as 1.6.5's: each its own sharpness — settings.rs, phone_px)
        if r.label == "Background quality" {
            let now = self.bgq().name;
            return json!({ "k": "choice", "t": r.label, "s": or_tv("Lower saves battery. Off: it stands still.", "Lower is easier on a slow TV. Off: it stands still."), "cur": if now.starts_with("Extreme") { "Ultra" } else { now }, "opts": ["Ultra", "High", "Balanced", "Low", "Off"], "do": go });
        }
        if r.label == "Liked songs offline" {
            return json!({ "k": "choice", "t": r.label, "s": "Songs you like are saved on Wi-Fi, to play offline.", "cur": r.cur, "opts": ["Off", "On"], "do": go });
        }
        if r.label == own::NEWS {
            return json!({ "k": "choice", "t": r.label, "s": "When a newer NetherFlow is out.", "cur": if self.phone.own.notes { r.cur.as_str() } else { "Off" }, "opts": ["On", "Off"], "do": format!("own:{}", own::NEWS) });
        }
        match r.kind {
            // (Lyrics font's Your PC's fonts…: a computer's own fonts, none on a phone — the checks', 23 Dec)
            settings::Kind::Seg(o) => json!({ "k": "choice", "t": r.label, "s": phone_say(&r.note), "cur": r.cur, "opts": o.iter().filter(|n| **n != crate::sysfonts::CHIP).collect::<Vec<_>>(), "do": go }),
            settings::Kind::Step(a, b, unit) => json!({ "k": "step", "t": r.label, "s": phone_say(&r.note), "v": r.cur.trim_matches(|c: char| !c.is_ascii_digit() && c != '-').parse::<f64>().unwrap_or(a as f64), "from": a, "to": b, "step": 1, "unit": unit, "do": go }),
            settings::Kind::Pill(w) => json!({ "k": "btns", "t": r.label, "s": phone_say(&r.note), "items": [{ "t": w, "do": format!("{go}={w}") }] }),
            // (Customize's: a line as the slider; ticks and an order as chips, each press a tick:<row>=<name> — knobs.rs)
            settings::Kind::Slide(a, b, step, unit) => json!({ "k": "slider", "t": r.label, "s": phone_say(&r.note), "v": r.cur.parse::<f64>().unwrap_or(a as f64), "from": a, "to": b, "step": step, "unit": unit, "do": go }),
            settings::Kind::Ticks(o) | settings::Kind::Order(o) => {
                let ticks = matches!(r.kind, settings::Kind::Ticks(_));
                // (Settings page order: the pages a phone has alone — each press moving one past the one before it there:
                // panels.rs's pageup —, not the computer's Island, Voice or Discord: the checks', 23 Dec)
                let mut names = o.to_vec();
                let mut word = format!("tick:{}=", r.label);
                if r.label == settings::ORDER_ROW {
                    let here = self.phone_pages();
                    names.retain(|n| here.contains(n));
                    word = "pageup:".into();
                }
                json!({ "k": "btns", "t": r.label, "s": phone_say(&r.note), "items": names.iter().map(|n| json!({ "t": n, "on": ticks && r.cur.split(" | ").any(|t| t == *n), "do": format!("{word}{n}") })).collect::<Vec<_>>() })
            }
        }
    }

    /// What was sent from Kotlin's screens: `do`, a press; `near`, one likely next; `rows`, the songs on the screen;
    /// `stage`, `line`, where they are.
    pub fn phone_in(&mut self, ctx: &egui::Context, kind: &str, data: &str) {
        let n = || data.split(' ').filter_map(|x| x.parse::<f32>().ok());
        // (where things are on the screen, and a finger on the timeline: what's drawn follows, nothing Kotlin shows does —
        // said by many a second, so never a look at the pages for them: each built them all again, a long list 150 ms)
        match kind {
            "do" if data.starts_with("vol:") => {
                self.phone_do(ctx, data);
                self.phone.light = true;
                return;
            }
            "do" => self.phone_do(ctx, data),
            "stage" => {
                n().zip(self.phone.stage.iter_mut()).for_each(|(v, s)| *s = v);
                let to = n().nth(8).unwrap_or(0.);
                if to != self.phone.hide.1 {
                    self.phone.hide = (self.phone_gone(), to, None);
                }
            }
            "line" => n().zip(self.phone.line.iter_mut()).for_each(|(v, s)| *s = v),
            "hud" => n().zip(self.phone.hud.iter_mut()).for_each(|(v, s)| *s = v),
            "disc" => n().zip(self.phone.disc.iter_mut()).for_each(|(v, s)| *s = v),
            "small" => (self.phone.small, self.phone.due) = (data == "1", true),
            "dim" => {
                let ([to, _, now, _], v) = (self.phone.dim, n().next().unwrap_or(0.).clamp(0., 1.));
                if v != to {
                    self.phone.dim = [v, now, now, 0.];
                }
            }
            "lay" => {
                if let Some(v) = lay_read(data) {
                    self.store.set(LAY, v);
                }
            }
            "route" => self.own_route(ctx, data),
            // (from Wi-Fi to paid data, or back: another network — the lines made on the one before go nowhere)
            "metered" => {
                own::METERED.store(data == "1", Relaxed);
                crate::net::back();
            }
            #[cfg(target_os = "android")]
            "net" => crate::net::seen(data == "1"),
            #[cfg(target_os = "android")]
            "proxy" => crate::net::phone_proxy(data),
            // (the phone's own music volume, dB: Loudness at low volume follows it — Phone.kt)
            "sysvol" => {
                crate::eq::SYS_DB.store(data.parse::<f32>().unwrap_or(0.).clamp(-96., 0.).to_bits(), Relaxed);
                self.eq_route();
            }
            "all" => {
                self.phone.sent.clear();
                if data == "film" {
                    if self.store.get(crate::intro::KEY) != "Off" {
                        crate::intro::play_now(); // (opened afresh: its start's film, as at every opening)
                    }
                    self.phone.again = true;
                }
            }
            "scrub" => self.scrub = data.parse().ok(), // (a finger on the timeline: its look follows; let go, seek: comes)
            // (a finger down on something for a moment now, not scrolling, or a remote come to rest on it: what its
            // press would play or open is made ready, as under a computer's pointer: ahead.rs)
            "near" => {
                let song = |i: usize| self.phone.songs.get(i).map(|t| Act::PlaySong(t.clone(), Vec::new()));
                let act = match (data.strip_prefix("row:"), self.phone.acts.get(data)) {
                    (Some(i), _) => i.parse().ok().and_then(song),
                    (_, Some(Act::PlayList(_, i))) => song(*i),
                    (_, a) => a.cloned(),
                };
                if let Some(a) = act {
                    self.near_act(a);
                }
                return;
            }
            // (the song rows on the screen, once their list stands still, by their ⋯'s words)
            "rows" => {
                self.phone.rows = data.split(' ').filter_map(|w| self.song_of(w)).collect();
                return;
            }
            _ => return,
        }
        if matches!(kind, "stage" | "line" | "hud" | "disc" | "dim" | "scrub") {
            return;
        }
        self.phone.due = true;
    }

    fn phone_do(&mut self, ctx: &egui::Context, word: &str) {
        let was = self.page.clone();
        let (name, arg) = word.split_once(':').unwrap_or((word, ""));
        let i = arg.parse::<usize>().unwrap_or(0);
        match name {
            _ if word.starts_with('#') => {
                if let Some(a) = self.phone.acts.get(word).cloned() {
                    self.act(ctx, a);
                }
            }
            "tab" => {
                let k = TABS.iter().position(|t| *t == arg).unwrap_or(0);
                (self.panel, self.menu, self.sure) = (None, None, None);
                self.phone.paths[k].clear(); // (always its first page, as the current phone app's buttons)
                self.phone.tab = k;
                match k {
                    1 => self.page_to(ctx, View::Explore),
                    2 => self.page_to(ctx, View::Search),
                    3 => self.page_to(ctx, View::Library),
                    _ => self.page = None,
                }
                self.home = true;
                return self.phone_path(None);
            }
            "back" => return self.phone_back(ctx),
            "shut" => {
                // (what's open over the page, closed whole)
                for _ in 0..8 {
                    if self.phone_sheet().is_null() {
                        break;
                    }
                    self.phone_back(ctx);
                }
            }
            "volume" => self.phone.vol = true, // (its panel, over its button)
            // (the sound button's, likewise; "sound:all", its last row: the Equalizer's own panel, at its Sound page)
            "sound" if arg == "all" => {
                (self.phone.snd, self.phone.group, self.panel) = (false, "Sound".into(), Some(Panel::Eq));
            }
            "sound" => self.phone.snd = true,
            "syncby" => self.act(ctx, Act::Sync(if arg == "-1" { -0.1 } else { 0.1 })), // (the lyrics a little later, or sooner)
            // (home or the song's page, whichever is up, with nothing over it)
            "arrange" => {
                self.phone.edit = true;
                return self.phone_do(ctx, "tab:home");
            }
            "own" => self.own_do(ctx, arg),
            "classic" => self.store.set(LAY, Value::Null),
            "icon" => {
                let mut v = self.store.json(LAY).clone();
                let mut off = off_of(&v);
                match off.iter().position(|x| x == arg) {
                    Some(i) => drop(off.remove(i)),
                    None => off.push(arg.to_string()),
                }
                if !v.is_object() {
                    v = json!({});
                }
                v["off"] = json!(off);
                self.store.set(LAY, v);
            }
            "row" => {
                if let Some(v) = self.page.clone() {
                    self.act(ctx, Act::PlayList(v, i));
                }
            }
            "more" => {
                if let Some(t) = self.phone.songs.get(i).cloned() {
                    let list = self.phone.list.clone();
                    self.act(ctx, Act::SongMenu(Menu { t, by: [0.; 4], list, lists: false }));
                }
            }
            "name" => {
                // (the box that asks for a name, done)
                if let Some(a) = self.ask.as_mut() {
                    a.value = arg.strip_prefix('=').unwrap_or(arg).to_string();
                }
                self.act(ctx, Act::AskDone(true));
            }
            _ if self.pages_do(ctx, word) || self.panels_do(ctx, word) => {}
            _ => {
                if name == "seek" {
                    self.scrub = None;
                }
                if let Some(a) = self.named(word) {
                    self.act(ctx, a);
                }
            }
        }
        if self.page != was {
            self.phone_path(was);
        }
    }

    // a page opened by its tab: as Act::Open does it, the way back being the tab's own
    fn page_to(&mut self, ctx: &egui::Context, v: View) {
        self.act(ctx, Act::Open(v));
        self.finder.focus = false;
    }

    // the page that's open now, put on its tab's path (one already on it: back to there); Sing's bar, over the song's
    // page, gone with it (it floated over the next page's list: the checks', 23 Dec)
    fn phone_path(&mut self, _was: Option<View>) {
        self.sing_bar_shut();
        let Some(v) = self.page.clone() else {
            self.phone.tab = 0;
            return self.phone.paths[0].clear();
        };
        // (opened from another page, it's a step further on that one's way: Back goes back there)
        let p = &mut self.phone.paths[self.phone.tab];
        match p.iter().position(|x| *x == v) {
            Some(i) => p.truncate(i + 1),
            None => p.push(v),
        }
    }

    // the phone's Back: the box, the options or the panel on top closed; else the page before on this tab; else home
    fn phone_back(&mut self, ctx: &egui::Context) {
        if self.voice_off() {
            return; // (listening, what it last said, its question: the newest thing there)
        }
        if self.insta_due() {
            return self.act(ctx, Act::About(crate::about::Act::Insta(false)));
        }
        if self.news_due() {
            return self.act(ctx, Act::About(crate::about::Act::News(false)));
        }
        if self.ask.is_some() {
            return self.act(ctx, Act::AskDone(false));
        }
        if std::mem::take(&mut self.phone.vol) || std::mem::take(&mut self.phone.snd) {
            return;
        }
        if let Some(m) = self.menu.take() {
            if m.lists {
                self.menu = Some(Menu { lists: false, ..m });
            }
            return;
        }
        if self.panels_back(ctx) {
            return;
        }
        if self.panel.take().is_some() || self.pages_back(ctx) {
            return;
        }
        let k = self.phone.tab;
        self.phone.paths[k].pop();
        match self.phone.paths[k].last().cloned() {
            Some(v) => self.page_to(ctx, v),
            None => {
                (self.page, self.phone.tab, self.home) = (None, 0, true);
                self.phone.paths[k].clear();
            }
        }
        if let Some(v) = self.phone.paths[0].last().cloned().filter(|_| self.page.is_none()) {
            self.page_to(ctx, v);
        }
    }

    /// After each pass: what changed, to Kotlin — or, a test on a computer, to the --log. `seen` false (the phone's screen
    /// off, another app in front): the line being sung alone, which the lock screen and the widget show.
    pub fn phone_say(&mut self, seen: bool) {
        let mut l = Vec::new();
        self.phone_out(seen, &mut |k, d| l.push((k.to_string(), d.to_string())));
        for (k, d) in l {
            #[cfg(target_os = "android")]
            crate::android::to_kotlin(&k, &d);
            #[cfg(not(target_os = "android"))]
            self.note(format!("phone {k} {d}"));
        }
    }

    /// What the screens show, said again where it changed. Called after each pass.
    fn phone_out(&mut self, seen: bool, send: &mut dyn FnMut(&str, &str)) {
        let line = self.own_line();
        self.say_it(send, "lyric", json!([line, self.phone.own.car]));
        if !seen {
            return;
        }
        let (t, d) = self.clock();
        // (the song's place: said when it isn't where the last one said would have it — a jump, a pause, a song's start)
        let how = (self.playing, self.not_heard());
        let want = self.phone.at.0 + self.phone.at.1.filter(|_| self.phone.at.2 == (true, false)).map_or(0., |i| i.elapsed().as_secs_f64());
        let moved = (t - want).abs() > 0.35 || self.phone.at.2 != how || self.phone.at.1.is_none_or(|i| i.elapsed().as_secs() >= 15);
        for w in std::mem::take(&mut self.phone.tell) {
            send("phone", w);
        }
        let seen = std::mem::take(&mut *SEEN.lock().unwrap_or_else(|e| e.into_inner()));
        for id in seen {
            self.bridge_seen(&id);
        }
        let over = crate::screen::rests_over();
        if over > 0 {
            self.say_it(send, "covers", over.into()); // (the pictures a server's rest kept back: asked for again — Images.kt)
        }
        if let Some(w) = crate::warm::phone_list() {
            send("warm", &w); // (the library's first screens' pictures, kept here now: Kotlin's own made ready — warm.rs)
        }
        // (their lyrics looked for at each pass, as a computer's rows are when they're drawn)
        let rows = std::mem::take(&mut self.phone.rows);
        let marks = self.lyrics_marks(&rows);
        self.phone.rows = rows;
        self.say_it(send, "marks", marks);
        let due = std::mem::take(&mut self.phone.due) || self.phone.looked.is_none_or(|i| i.elapsed().as_secs_f32() >= self.phone.pause);
        if !(std::mem::take(&mut self.phone.light) || due || moved) {
            return;
        }
        if due {
            self.phone.looked = Some(Instant::now());
        }
        self.say_it(send, "theme", self.phone_theme());
        let lay = self.store.json(LAY).clone();
        self.say_it(send, "lay", lay);
        let mut now = self.phone_now(d);
        // (said again for another reason — the view turned, a heart —: the place with it is the one it has got to by now.
        // It was the last word's own, up to 15 s old, and Kotlin counts on from what it's told: the time at the foot went
        // from 0:33 to 0:31 at a tap on the cover — a user's phone, 30 Dec)
        let k = print(&now.to_string());
        if self.phone.sent.insert("now", k) != Some(k) || moved {
            self.phone.at = (if moved { t } else { want }, Some(Instant::now()), how);
            now["at"] = ((self.phone.at.0 * 100.).round() / 100.).into();
            send("now", &now.to_string());
        }
        let low = std::mem::take(&mut self.phone.low);
        if std::mem::take(&mut self.phone.open) {
            send("player", "");
        } else if low {
            send("low", "");
        }
        if std::mem::take(&mut self.phone.edit) {
            send("edit", "");
        }
        if let Some((words, from, _)) = &self.toast {
            let v = json!({ "t": words, "n": from });
            self.say_it(send, "toast", v);
        }
        if !due {
            return;
        }
        if self.phone.acts.len() > 20_000 {
            self.phone.acts.clear();
            self.phone.kept = None; // (the page's words gone with them: given out again)
        }
        // (what's open over the page first: the page under it may be long to say)
        let mut sheet = self.phone_sheet();
        // (a link as a QR code: its squares)
        for b in sheet.get_mut("blocks").and_then(|b| b.as_array_mut()).into_iter().flatten().filter(|b| b["k"] == "qr") {
            if let Some(m) = crate::people::qr::qr(b["v"].as_str().unwrap_or("")) {
                b["n"] = m.len().into();
                b["bits"] = m.iter().flatten().map(|on| if *on { '1' } else { '0' }).collect::<String>().into();
            }
        }
        let none = sheet.is_null();
        if !none {
            self.say_it(send, "sheet", sheet);
        }
        let began = Instant::now();
        // (a list's page stays as built while what it shows does: thousands of songs are long to build)
        let key = self.list_key();
        if key.is_none() || key != self.phone.kept || !self.phone.sent.contains_key("page") {
            self.phone.liked = self.lib.liked.iter().map(|t| t.id.clone()).collect();
            let page = self.phone_page();
            self.say_it(send, "page", page);
            self.phone.kept = key;
        }
        self.phone.pause = (began.elapsed().as_secs_f32() * 200.).clamp(0.5, 5.);
        if none {
            self.say_it(send, "sheet", Value::Null);
        }
        // (the start over and nothing open: the long panels said ahead, one a time)
        if let Some(p) = [Panel::Settings, Panel::Moods, Panel::Eq].get(self.phone.ahead).filter(|_| none && !crate::intro::covers()) {
            self.phone.ahead += 1;
            let v = self.panels_sheet(*p);
            send("ahead", &v.to_string());
        }
    }

    fn say_it(&mut self, send: &mut dyn FnMut(&str, &str), kind: &'static str, v: Value) {
        let s = v.to_string();
        let k = print(&s);
        if self.phone.sent.insert(kind, k) != Some(k) {
            send(kind, &s);
        }
    }

    fn phone_theme(&self) -> Value {
        let m = self.mood_now();
        let mut v = json!({ "bg": m.bg, "a": m.a, "b": m.b, "ink": m.ink, "name": m.name, "mood": if self.theme().is_some() { "Theme" } else { "Mood" }, "app": self.app_name(), "motion": crate::cursor::motion(), "mic": self.voice_mic(), "size": self.own_size(), "side": self.side_by(), "old": self.own_classic(), "isle": self.own_isle(), "twice": self.own_twice(), "plate": self.plates(), "frosted": self.frosted(), "bar": self.phone_bar(), "ruler": self.ruler(), "c": self.knob_look() }); // ("c": Customize's choices Kotlin draws, Ui.kt's Look.c — knobs.rs)
        // (a theme's own letters — files Kotlin opens —, how much larger its small ones are, the words round the button)
        if let Some(s) = self.theme() {
            let f = s.faces;
            (v["skin"], v["badge"], v["mk"]) = (s.name.into(), s.badge.into(), s.mono_k.into());
            v["faces"] = [(f[0], false), (f[1], false), (f[1], true), (f[2], false)].map(|(f, i)| crate::fonts::face_file(f, i)).to_vec().into();
        }
        // (Glass: the app's own look, its panels and buttons of glass — Glass.kt; the picture behind them wanted as Frosted panels' is)
        if self.glass() {
            (v["glass"], v["frosted"]) = ((1 + self.glass_kind()).into(), true.into());
        }
        v
    }

    fn phone_now(&mut self, d: f64) -> Value {
        let next = self.pl.has_next();
        let vol = (self.vol as f64 * 1e5).round() / 1e5; // (the strength, fine enough for the quietest numbers — volume.rs)
        let (shuffle, repeat, cast) = (self.pl.shuffle, self.pl.repeat.name(), self.casting());
        let snd = self.sounds_on();
        let Some(c) = self.pl.current.clone() else { return json!({ "vol": vol, "shuffle": shuffle, "repeat": repeat, "cast": cast, "snd": snd }) };
        let from = match &self.from {
            Some(View::Playlist(id)) => self.lib.playlist(id).map_or(String::new(), |p| p.name.clone()),
            Some(View::Liked) => "Liked songs".into(),
            Some(View::Saved) => "Downloads".into(),
            Some(View::Search) => format!("Search: {}", self.finder.picked),
            Some(v @ (View::Artist(_) | View::Album(_))) => self.artist_name(v).unwrap_or_default(),
            Some(View::Smart(id)) => crate::follow::smart_name(id).unwrap_or("").into(),
            _ => String::new(),
        };
        let menu = self.options(&c, None);
        let hold = self.radio_waiting(); // (nothing plays, a song starts by itself: the button pauses that)
        let artist = if c.artist.is_empty() || !c.ep.is_empty() { String::new() } else { self.tap(Act::Artist(crate::artist::Act::Artist(crate::search::Artist::of(&c), c.art.clone()))) };
        json!({
            "vol": vol, "cast": cast, "snd": snd, "id": c.id, "t": c.title, "a": c.artist, "al": c.album, "art": art(&c), "playing": self.playing, "dur": d,
            "wait": self.not_heard(), "hold": hold,
            "say": if self.stuck() { self.status.as_str() } else { "" },
            "liked": self.lib.is_liked(&c.id), "off": self.saved.has(&c.id),
            "shuffle": shuffle, "repeat": repeat, "next": next, "from": from, "view": self.view(),
            "jump": self.jump(), "hide": self.hides(), "sing": self.sing.on, "talk": !c.ep.is_empty(), "sync": self.sync, "menu": menu, "artist": artist, "carry": self.resume.is_some(), "tag": self.tag_json(),
        })
    }

    // the song playing isn't heard yet: the button turns, and the time stands (Ui.kt: place)
    fn not_heard(&self) -> bool {
        self.status.starts_with('●') || (self.playing && self.eng.p[0].waiting && self.resume.is_none())
    }

    fn phone_sheet(&mut self) -> Value {
        if let Some(v) = self.agree_sheet().or_else(|| self.insta_sheet()).or_else(|| self.news_sheet()) {
            return v;
        }
        if let Some(a) = self.ask.clone() {
            return ask(&a);
        }
        if self.phone.vol {
            return json!({ "key": "vol", "by": true, "blocks": [{ "k": "vol" }] });
        }
        if self.phone.snd {
            return self.sounds_sheet();
        }
        if let Some(m) = self.menu.clone() {
            return self.song_sheet(&m);
        }
        if let Some(v) = self.panels_over() {
            return v;
        }
        match self.panel {
            Some(p) => self.panels_sheet(p),
            None => Value::Null,
        }
    }

    // a song's options, as the computer's menu has them (pages.rs, over)
    fn song_sheet(&mut self, m: &Menu) -> Value {
        let mut items: Vec<(&'static crate::icons::Icon, String, String, Act)> = Vec::new();
        self.song_menu(m, &mut items);
        let rows: Vec<Value> = items
            .into_iter()
            .map(|(ic, words, end, act)| {
                let idle = act == Act::Saved(crate::saved::Act::Nothing);
                let go = if idle { String::new() } else { self.tap(act) };
                json!({ "icon": icon(ic), "t": words, "x": if end == "›" { "" } else { &end }, "do": go })
            })
            .collect();
        json!({ "key": format!("song{}", m.lists), "by": true, "t": if m.lists { "Add to playlist" } else { &m.t.title }, "s": if m.lists { &m.t.title } else { &m.t.artist }, "art": art(&m.t), "blocks": [{ "k": "rows", "items": rows }] })
    }

    /// Nothing of this side's on the picture behind the screens but the backdrop: the player down, no timeline of its own
    /// on home, no theme's clock over it.
    pub fn phone_bare(&self) -> bool {
        on() && self.phone.stage[4] <= 0.01 && self.phone.hud[0] <= 0. && !self.phone_lined() && self.background() != "Redline" // (its circuit's name)
    }

    // the timeline's place said, and some of it there
    fn phone_lined(&self) -> bool {
        self.phone.line[2] > 40. && self.phone.line[4] > 0.01
    }

    /// Whether home has the timeline in its look too, as on the computer (Player.kt): one picked, or a theme's own — the
    /// app's first keeps home's quiet dashes. A new background first: what it costs is learnt from a picture with nothing
    /// else on it (android.rs; a second at the most, once: phone_stage).
    fn phone_bar(&self) -> bool {
        self.bar() != "Spectrum" && self.phone_tried()
    }

    /// A page open, its plain ground all the way there.
    pub fn phone_plain(&self) -> bool {
        // (not phone_bare: Redline's too — only its circuit's name is over the plain ground, drawn by egui)
        on() && self.phone.stage[4] <= 0.01 && self.phone.hud[0] <= 0. && self.phone.dim[0] >= 1. && self.phone.dim[2] >= 1.
    }

    /// Every how many of its frames the backdrop is drawn afresh: each, on a page (the picture itself then comes at its own
    /// pace: android.rs); under the stage every other where it's dear.
    pub fn phone_every(&self, ppp: f32) -> u32 {
        1 + (!self.phone_bare() && self.phone_slow(ppp)) as u32
    }

    /// How many pixels a point that picture itself needs, the display stretching it over the screen — none: the screen's own.
    pub fn phone_small(&self, ppp: f32) -> Option<f32> {
        let px = self.phone_dots(self.background());
        (self.phone_bare() && px < ppp * 0.95 && !crate::intro::covers()).then_some(px)
    }

    /// The start's film: as sharp as these graphics draw it 60 times a second — what it costs them learnt once, while the
    /// screen is still dark, as a background's is —, never softer than a background.
    #[cfg(target_os = "android")]
    pub fn phone_film(&mut self, ppp: f32) -> Option<f32> {
        if !crate::intro::covers() {
            return None;
        }
        let ms = self.phone_ms("Film 6").or_else(|| {
            let ms = crate::intro::cost()?;
            crate::android::log(&format!("the start's film costs {ms:.1} ms a million pixels"));
            self.phone_learnt("Film 6", ms); // (another number each time its drawing gets cheaper: learnt again)
            Some(ms)
        })?;
        Some((9e6 / (ms * self.phone.area)).sqrt().max(0.9)).filter(|px| *px < ppp * 0.95)
    }

    /// How far the backdrop is toned towards the page's colour now: as Kotlin asked (`dim`), over .26 s; none on the stage.
    pub fn phone_dim(&mut self, ctx: &egui::Context, dt: f32) -> f32 {
        let [to, from, now, u] = &mut self.phone.dim;
        if *u < 1. {
            *u = (*u + dt / 0.26).min(1.);
            *now = *from + (*to - *from) * crate::island::bez(crate::island::EASE, *u);
            ctx.request_repaint();
        }
        *now * (1. - self.phone.stage[4].clamp(0., 1.))
    }

    /// How far the controls have gone from over the stage (Settings › Hide controls), 0 … 1: Kotlin says which way, this goes
    /// there on the picture's own clock — .7 s as they fade, .35 s as they come back.
    pub fn phone_gone(&mut self) -> f32 {
        let (from, to, at) = &mut self.phone.hide;
        let u = (self.t - *at.get_or_insert(self.t)) as f32 / if to > from { 0.7 } else { 0.35 };
        if u >= 1. || !crate::cursor::motion() { *to } else { *from + (*to - *from) * crate::island::bez(crate::island::EASE, u) }
    }

    /// Whether they go, or are gone.
    pub fn phone_hides(&self) -> bool {
        self.phone.hide.1 > 0.
    }

    /// The lyrics' room while the controls are there, the one they have once they've gone, and how far they've gone; on a
    /// computer `mid`, both.
    pub fn stage_rooms(&mut self, mid: Rect) -> (Rect, Rect, f32) {
        match self.phone.rooms {
            Some([a, b]) => (a, b, self.phone_gone()),
            None => (mid, mid, 0.),
        }
    }

    // the stage's two rooms, and the one it has now, between them
    fn phone_rooms(&mut self) -> [Rect; 3] {
        let [x, y, w, h, _, _, y2, h2] = self.phone.stage;
        let k = self.phone_gone();
        [(y, h), (y2, h2), (egui::lerp(y..=y2, k), egui::lerp(h..=h2, k))].map(|(y, h)| Rect::from_min_size(pos2(x, y), vec2(w, h)))
    }

    /// Side by side's cover: how long its side is, how far left of the screen's middle its own is and how far under it, and
    /// the longest it gets — in the stage's left half, or held upright in its upper part; it grows as the song's page
    /// comes up, and with the stage.
    pub fn phone_side(&mut self, w: f32, h: f32) -> Option<[f32; 4]> {
        if !on() {
            return None;
        }
        let (r, k) = (self.phone_rooms()[2], self.phone.stage[4]);
        let (x, y, sw, sh) = (r.min.x, r.min.y, r.width(), r.height());
        let (most, high, cx, cy) = if w > h { (0.42 * sw, 0.9, x + 0.25 * sw, y + 0.5 * sh) } else { (0.62 * sw, 0.36, x + 0.5 * sw, y + 0.2 * sh) };
        let at = [(most.min(high * sh) * k.clamp(0., 1.)).max(1.), 0.5 * w - cx, if k < 0.03 { 9e3 } else { cy - 0.5 * h }, most.min(high * h).max(1.)]; // (not up: out of sight)
        if at != self.phone.side {
            self.phone.side = at;
            self.drawn[0][0] = -1.; // (a still picture: drawn again)
        }
        Some(at)
    }

    /// The stage, for the player's Kotlin screen: the lyrics, the cover or the visualiser, where that screen says, as far
    /// up as it is — then the timeline, its look Settings'.
    pub fn phone_stage(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>, room: &mut u32) {
        // (the song's cover, for its colours: Kotlin draws the picture itself)
        if let Some(s) = self.pl.current.as_ref() {
            crate::screen::cover(&mut self.covers, &c.ctx, s, room);
        }
        let [_, _, w, h, k, ..] = self.phone.stage;
        let [right, mid] = self.phone.hud;
        if right > 0. {
            if let Some(w) = self.themes_hud_w(c, 170.) {
                self.themes_hud(c, pos2(right - w, mid));
            }
        }
        self.home = k < 0.5; // (the player down: the Visualiser and what's the player's alone stay off)
        self.place_frame(&c.ctx, self.home);
        // (nor while it's still being made, or melting in)
        if k > 0.01 || self.phone_plain() || crate::intro::covers() || self.phone_tried() || crate::gfx::COMING.load(Relaxed) {
            self.phone.alone = None;
        } else if self.phone.alone.get_or_insert_with(Instant::now).elapsed().as_secs() > 0 {
            self.phone_untold(); // (some never are: a theme's, with its clock over it)
        }
        if k <= 0.01 || w < 40. || h < 40. || self.pl.current.is_none() {
            self.phone_line(c, room);
            return self.extreme_over(c);
        }
        let all = c; // (the timeline's as far there as Kotlin says, not as the stage is)
        // (Side by side: the lyrics in the half beside its cover; held upright, under it)
        let side = self.side_by();
        let [a, b, mid] = self.phone_rooms().map(|mut r| {
            if side {
                if c.w > c.h { r.min.x += 0.5 * w + 8. } else { r.min.y += 0.42 * r.height() }
            }
            r
        });
        self.phone.rooms = Some([a, b]);
        if self.phone_gone() != self.phone.hide.1 {
            c.ctx.request_repaint(); // (on the way from one to the other)
        }
        let mut p = c.p.clone();
        p.multiply_opacity(k);
        let c = &Cx { ctx: c.ctx.clone(), p: p.clone(), th: c.th, ..*c };
        self.themes_under(ui, c);
        ui.scope(|ui| {
            ui.multiply_opacity(k);
            let live = self.flow_live();
            if let Some(t) = self.paused_thing().filter(|t| *t != "Cover") {
                self.extreme_bare();
                self.paused_stage(c, room, mid, t);
            } else if self.view() == "Visualiser" {
            } else if self.stuck() || self.status.starts_with('●') || self.view() == "Cover" || !self.lyrics_stage(ui, c, acts, room, mid, live.as_ref()) {
                if !self.stuck() && self.status.starts_with('●') && self.view() != "Cover" {
                    self.extreme_soon();
                }
                if self.cover_bg.as_ref().is_none_or(|x| x.3.is_none()) {
                    self.cover_view(c, room, mid, live.as_ref(), c.dt);
                }
            }
        });
        self.extreme_over(c);
        self.edges_over(ui, c);
        if self.phone.disc[0] > 0. {
            let mut p = c.p.clone();
            p.multiply_opacity(self.phone.line[4]);
            self.themes_core(&p, self.phone.disc.into());
        }
        self.themes_over(&c.p, c);
        self.phone_line(all, room);
    }

    // the timeline in its look, where Kotlin has it and as much of it as that says: under the song's page, and on home
    fn phone_line(&mut self, c: &Cx, room: &mut u32) {
        if !self.phone_lined() {
            return;
        }
        let [x, y, w, h, seen] = self.phone.line;
        let mut p = c.p.clone();
        p.multiply_opacity(seen);
        let (t, d) = self.clock();
        let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
        let live = self.flow_live();
        let (amp, speed) = if self.playing { (0.1, 260.) } else { (0.04, 900.) };
        let now = self.flow as f32 * 1000.;
        let level = |x: f32| {
            let heard = live.map_or(0., |f| (f[((x / w).clamp(0., 1.).powf(1.5) * 380.) as usize] as f32 / 255.).powf(1.4));
            heard.max(amp * (1.2 + (x / 4. * 0.35 + now / speed).sin()))
        };
        let look = self.bar();
        let art = if look == "Vinyl" || look == "Film" { self.pl.current.as_ref().and_then(|s| { crate::screen::cover(&mut self.covers, &c.ctx, s, room); crate::screen::had(&self.covers, &s.id) }) } else { None };
        let id = self.pl.current.as_ref().map_or("", |c| c.id.as_str());
        let parts = if look == "Chapters" { self.lyrics_parts(d) } else { Vec::new() };
        let frac = self.scrub.unwrap_or(if d > 0. { (t / d).clamp(0., 1.) as f32 } else { 0. });
        let still = self.line_still();
        self.tl.show(&p, &c.th, look, still, crate::timeline::Now { r, frac, playing: self.playing, kick: c.kick, ms: now, dt: c.dt, level: &level, dur: d, id, art, parts: &parts });
    }
}

// the box that asks for a name
fn ask(a: &Ask) -> Value {
    json!({ "key": "ask", "t": a.title, "box": true, "blocks": [{ "k": "input", "id": "ask", "v": a.value, "hint": if a.title == crate::extreme::mv::LINK { "Paste a video's link" } else { "A name" }, "go": a.action, "do": "name:", "focus": true }] })
}

impl Panel {
    pub fn word(self) -> &'static str {
        match self {
            Panel::Queue => "queue",
            Panel::Settings => "settings",
            Panel::Moods => "moods",
            Panel::Eq => "eq",
            Panel::Together => "together",
            Panel::Cast => "cast",
            Panel::Sync => "sync",
        }
    }
}

/// The phone's own Layout (Lay.kt has its parts' names): each line's order, and what's removed under "off".
pub(crate) const LAY: &str = "netherflow.phonelayout";
/// The head icons hidden, as Customize's Reset top bar keeps them to give back (knobs.rs): never a key in the store.
pub(crate) const TOP_ICONS: &str = "phone top icons";
/// What Kotlin asks kept: lists of names alone; none of it left: forgotten. None: not that.
fn lay_read(s: &str) -> Option<Value> {
    let v: std::collections::BTreeMap<String, Vec<String>> = serde_json::from_str(s).ok().filter(|_| s.len() < 4000)?;
    Some(if v.is_empty() { Value::Null } else { json!(v) })
}
fn names(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}
/// The head's icons (Settings › Top icons): each one's name in Lay.kt, and in words.
const TOP: [(&str, &str); 8] = [("SEARCH", "Search"), ("MIC", "Mic"), ("LIBRARY", "Library"), ("TOGETHER", "Listen together"), ("CAST", "Play on"), ("SETTINGS", "Settings"), ("EQ", "Equalizer"), ("FULL", "Full screen")];
/// The head as it comes: Play on hidden (the user's word, 23 Dec: "Top icons - Search, library, Settings, Equalizer, full
/// screen, listen together"). Hidden while the layout keeps no "off" of its own; once it keeps one, that's the user's,
/// every icon shown or hidden by name (Lay.kt's off: the same).
const TOP_OFF: [&str; 1] = ["CAST"];
/// What's taken away: the layout's own "off", or the head as it comes.
fn off_of(v: &Value) -> Vec<String> {
    if v.get("off").is_some() { names(&v["off"]) } else { TOP_OFF.map(String::from).to_vec() }
}
impl App {
    /// Settings' two rows for it, in the places of the computer's Top buttons and Layout.
    fn phone_lay(&self, top: bool) -> Value {
        let v = self.store.json(LAY);
        let off = off_of(v);
        if top {
            let items: Vec<Value> = TOP.iter().filter(|(k, _)| (*k != "MIC" || self.voice_mic()) && (*k != "FULL" || !tv())).map(|(k, t)| json!({ "t": t, "on": !off.iter().any(|x| x == k), "do": format!("icon:{k}") })).collect();
            return json!({ "k": "btns", "t": "Top icons", "s": or_tv("Tap an icon to hide or show it.", "Choose an icon to hide or show it."), "items": items });
        }
        let own = v.as_object().is_some_and(|o| !o.is_empty());
        json!({ "k": "btns", "t": crate::place::ROW, "s": "Design: move, resize or hide the icons and controls.", "items": [{ "t": "Classic", "on": !own, "do": "classic" }, { "t": "Design", "on": own, "do": "arrange" }] })
    }

    /// Customize's reset of the page with Top buttons (`top`) or Layout, on a phone: its own two in their places as they
    /// came — the head as it comes (TOP_OFF); the classic layout, as its Classic does.
    pub(crate) fn phone_lay_reset(&mut self, top: bool) {
        let mut v = if top { self.store.json(LAY).clone() } else { Value::Null };
        if let Some(o) = v.as_object_mut() {
            if let Some(off) = o.get_mut("off").and_then(Value::as_array_mut) {
                off.retain(|x| !TOP.iter().any(|t| x.as_str() == Some(t.0)));
                if off.is_empty() {
                    o.remove("off");
                } else {
                    off.extend(TOP_OFF.map(Value::from)); // (others of its own kept: the head's as it comes beside them)
                }
            }
            if o.is_empty() {
                v = Value::Null;
            }
        }
        self.store.set(LAY, v);
    }

    /// The head icons hidden now (Reset top bar puts the head as it comes: knobs.rs keeps these to give back).
    pub(crate) fn phone_top(&self) -> Value {
        json!(off_of(self.store.json(LAY)).into_iter().filter(|x| TOP.iter().any(|t| t.0 == x)).collect::<Vec<_>>())
    }

    /// … the head's hidden as they were again (those alone), the rest of the layout as it is now.
    pub(crate) fn phone_top_put(&mut self, hidden: &Value) {
        let mut v = self.store.json(LAY).clone();
        let was = off_of(&v);
        let mut off: Vec<String> = was.iter().filter(|x| !TOP.iter().any(|t| t.0 == x.as_str())).cloned().collect();
        let head: Vec<String> = names(hidden).into_iter().filter(|x| TOP.iter().any(|t| t.0 == x) && !off.contains(x)).collect();
        off.extend(head);
        if off == was {
            return; // (as it is: the layout as it is — an empty one stays Classic)
        }
        if !v.is_object() {
            v = json!({});
        }
        v["off"] = json!(off);
        self.store.set(LAY, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lists_picture_looks_at_its_first_twelve_and_an_imported_song_says_when_nobody_has_its_cover() {
        let t = |id: &str, art: &str, src: &str| crate::model::Track { id: id.into(), art: art.into(), src: src.into(), ..Default::default() };
        let n = |l: &[crate::model::Track]| super::pages::faces(l).as_array().unwrap().len();
        let l: Vec<_> = (0..40).map(|i| t(&format!("faces-{i}"), "", "a.mp3")).collect();
        assert_eq!(n(&l), 4);
        l.iter().take(10).for_each(|t| crate::screen::bare(&t.id, true));
        assert_eq!(n(&l), 2); // (the eleventh and the twelfth, none after them)
        crate::screen::bare("faces-x", true);
        assert_eq!(n(&[t("faces-x", "https://a.test/1.jpg", ""), t("faces-y", "https://a.test/1.jpg", "")]), 0); // (one address: asked for once)
        let q = t("q:faces", "", "");
        let before = super::art(&q);
        assert!(super::cover_file(&before, 300).is_none());
        crate::screen::bare(&q.id, true);
        assert_ne!(super::art(&q), before);
        assert!(super::cover_file(&super::art(&q), 300).is_some_and(|b| b == crate::screen::NO_COVER));
    }

    // the head as it comes hides Play on alone (the user's word, 23 Dec); a layout with an "off" of its own keeps it as
    // it is — an empty one too, every icon shown — so a default never turns a pick (Lay.kt's off reads the same)
    #[test]
    fn the_heads_picks_stay() {
        assert_eq!(off_of(&Value::Null), ["CAST"]); // (a fresh profile)
        assert_eq!(off_of(&lay_read("{}").unwrap()), ["CAST"]); // (the designer's Reset)
        assert_eq!(off_of(&json!({ "at": ["SEARCH t 0.5000 23.0 1.00 0.0000"] })), ["CAST"]); // (moved, none hidden or shown)
        assert!(off_of(&lay_read(r#"{"off":[]}"#).unwrap()).is_empty()); // (Play on shown: kept)
        assert_eq!(off_of(&json!({ "off": ["SEARCH"] })), ["SEARCH"]); // (Search hidden, Play on shown: kept)
    }
}
