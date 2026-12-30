// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Play on a TV or speaker (index.html's casting; cast.js's protocols in cast/dev.rs). The header's button opens a panel
// of the TVs and speakers on the Wi-Fi — Google Cast's, DLNA's, a Fire TV — and one picked plays the song from where it
// is: the address of its stream handed to it (it fetches the song itself), its name, artist and cover. This app is then
// its remote: play, pause, the timeline, the volume and the next song are the TV's, and what it does by itself (its own
// remote's pause, the song's end) is followed here; the lyrics, the queue and the controls stay here. "This computer"
// brings the song back, from where it is. (This app as a TV others cast to is Android TV's, not a computer's.)
use crate::model::{Repeat, Track};
use crate::pages::{glow, link};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{gfx, icons, uploads, App, Panel};
use dev::{Cmd, Dev, Kind, Media, Said, St, Where};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind};
use serde_json::json;
use std::net::SocketAddrV4;
use std::sync::{mpsc, OnceLock};

mod dev;

/// What a press of this part's does: Act::Cast(..) in a screen's `acts`, done in cast_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// The header's button: the panel opened (and looked in, if it's been 15 s since) or closed.
    Button,
    /// Look again.
    Look,
    /// A device's row, by its id: the song moves there — a Fire TV's: NetherFlow opened on it.
    Pick(String),
    /// This computer: the song back here.
    Here,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Cast(..))` (then `ctx.request_repaint()`), taken in cast_msg.
pub enum Msg {
    /// What a look has found so far, and whether it's over.
    Found(Vec<Dev>, bool),
    /// A device picked, reached (its session) or not: which pick it was.
    Opened(u64, Dev, Result<mpsc::Sender<Cmd>, String>),
    /// What a session's device said.
    Dev(u64, Said),
    /// What a song is, for the TV (its stream looked up), or why it can't be: which load it was.
    Media(u64, Result<Media, String>),
    /// A word for the panel (a Fire TV woken, or not): which pick's.
    Note(u64, String),
    /// A Fire TV woken: NetherFlow on it, found — played on, if nothing else was picked since.
    Woke(u64, Vec<Dev>, Dev),
}

// what the TV plays: a full song's upload (its stream looked up for the TV), Audius's file, an episode or a station (its
// own address), a song saved here whose upload isn't known (looked for, as when it streams), or a song file (no TV can
// reach it)
#[derive(Clone, PartialEq, Debug)]
enum Src {
    Vid(String),
    Url(String),
    Find,
    Here,
}

/// What's played where, and what's found (index.html's cast): App.cast.
#[derive(Default)]
pub struct State {
    list: Vec<Dev>, // (in the order they're shown: merged)
    pub(crate) looking: bool,
    looked_at: f64,
    note: String,
    dev: Option<Dev>,             // (the one played on)
    s: Option<mpsc::Sender<Cmd>>, // (its session: what it's told)
    sid: u64,                     // (whose words are heard: that session's)
    next: u64,                    // (the last pick)
    pub(crate) coming: String,    // (the device picked, by its id, till it's reached or not)
    src: Option<Src>,             // (what it plays; None: nothing yet)
    got: Option<String>,          // (the address it was given for that, once it's known)
    fs: Option<uploads::Ready>,   // (the computer's own stream, kept for the song's coming back)
    found: u64,                   // (the load whose stream was the TV's at once: main.rs's self.load)
    want: bool,                   // (playing there, as far as this app's concerned)
    loading: bool,
    held: Option<(f64, f64)>, // (a place it was put at, and when)
    last: Option<(St, f64)>,  // (what it said last, and when)
    cmd_at: f64,
    n: u64,               // (the song given to it: an older one's answer is old news)
    lt: f64,              // (where that song was given from)
    vol: (f64, f64, f64), // (the level seen, when it last moved, the one the TV was told)
    shown: (f64, f64),    // (the place shown, and when)
    #[cfg(target_os = "android")]
    told: (f64, bool, f64), // (what the phone's controls were told: when, playing, how long the song is)
}

static STANDIN: OnceLock<SocketAddrV4> = OnceLock::new();
const FROM: &str = "NetherFlow on a computer"; // (what this is: a TV running NetherFlow shows who's playing on it)

/// The tests' --cast-at <address>: the TVs and speakers are a stand-in's on this computer, at that address, and nothing
/// is asked of the network itself. Anything but an address on this computer: said, and nothing opened.
pub fn flag(v: Option<String>) {
    match v.as_deref().and_then(|v| v.parse::<SocketAddrV4>().ok()).filter(|a| a.ip().is_loopback()) {
        Some(a) => {
            let _ = STANDIN.set(a);
        }
        None => {
            eprintln!("netherflow: --cast-at wants a stand-in's address on this computer (127.0.0.1:port)");
            std::process::exit(2);
        }
    }
}

// a stream found here, for the TV: its upload, or the address the app's door fetches it from
fn src_of(r: &uploads::Ready) -> Src {
    if r.vid.is_empty() { Src::Url(crate::stream::source(&r.url).unwrap_or_default()) } else { Src::Vid(r.vid.clone()) }
}

// what the TV is given for a song (index.html's castLoad): its stream's address — FlowStream's, AAC first (every TV and
// speaker plays it), Opus after; another's own — what it is, its name, artist, album and cover (https only). "here
// only": a song file, or an address only this computer can reach
fn media(src: Src, t: &Track, at: f64, known: &[crate::search::Yt], door: u16) -> Result<Media, String> {
    let stream = |vid: &str| -> Result<(String, String), String> {
        let s = match crate::flow::audio(vid, "best", &["mp4a"]) {
            Ok(s) if s.itag == 140 => s,
            aac => crate::flow::audio(vid, "best", &["opus"]).or(aac)?,
        };
        Ok((s.url, s.mime.split(';').next().unwrap_or("").trim().to_string()))
    };
    let (url, mime) = match src {
        Src::Here => return Err("here only".into()),
        Src::Url(u) => (u, String::new()),
        Src::Vid(v) => stream(&v)?,
        // (an episode, a chapter or a concert's song saved here: its own address, never a song looked for by its name)
        Src::Find if !t.ep.is_empty() => (t.ep.clone(), String::new()),
        Src::Find => match uploads::resolve(t, known, "best", &crate::can_play(), door, &|| false)? {
            r if r.vid.is_empty() => (crate::stream::source(&r.url).unwrap_or_default(), r.mime),
            r => stream(&r.vid)?,
        },
    };
    let host = url.split_once("://").map_or("", |x| x.1);
    if !(url.starts_with("http://") || url.starts_with("https://")) || host.starts_with("localhost") || host.starts_with("127.") {
        return Err("here only".into());
    }
    let art = if t.art.is_empty() { String::new() } else { crate::search::art_url(&t.art, 600) };
    Ok(Media { mime: if mime.is_empty() { mime_of(&url) } else { mime }, url, title: t.title.clone(), artist: t.artist.clone(), album: t.album.clone(), art: if art.starts_with("https:") { art } else { String::new() }, at, dur: t.dur })
}

// what an address is, by its ending (index.html's castMime)
fn mime_of(u: &str) -> String {
    let p = u.split(['?', '#']).next().unwrap_or("").to_lowercase();
    let ends = |e: &[&str]| e.iter().any(|x| p.ends_with(x));
    (if ends(&[".m4a", ".mp4", ".aac"]) { "audio/mp4" } else if ends(&[".ogg", ".oga"]) { "audio/ogg" } else if ends(&[".flac"]) { "audio/flac" } else { "audio/mpeg" }).into()
}

// a TV or a speaker, by what it's called and its maker's words for it; neither says: as before
fn what(words: &str) -> &'static str {
    const SPEAKER: &[&str] = &["speaker", "sound", "audio", "sonos", "home mini", "nest mini", "google home", "cast group", "receiver", "denon", "marantz", "yamaha", "wiim", "volumio", "hi-fi", "hifi", "homepod"];
    const TV: &[&str] = &["chromecast", "bravia", "viera", "oled", "qled", "webos", "shield", "projector", "kodi", "roku"];
    let w = words.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|x| w.contains(x));
    if has(SPEAKER) {
        "Speaker"
    } else if has(TV) || w.split(|c: char| !c.is_alphanumeric()).any(|t| t.ends_with("tv")) {
        "TV"
    } else {
        "TV or speaker"
    }
}

// the panel's rows as a look goes on (list: what it has found so far): one shown keeps its place, the new ones come
// under it, and one that didn't answer goes as the look ends (done) — never the one played on, found this time or not
fn merged(old: Vec<Dev>, list: Vec<Dev>, on: Option<&Dev>, done: bool) -> Vec<Dev> {
    let mut rows: Vec<Dev> = old.into_iter().filter_map(|o| list.iter().find(|d| d.id == o.id).cloned().or_else(|| (on.is_some_and(|x| x.id == o.id) || !done && !list.iter().any(|d| d.host == o.host)).then_some(o))).collect();
    let new: Vec<Dev> = list.into_iter().filter(|d| !rows.iter().any(|x| x.id == d.id)).collect();
    rows.extend(new);
    if let Some(d) = on.filter(|d| !rows.iter().any(|x| x.id == d.id)) {
        rows.insert(0, d.clone());
    }
    rows
}

impl App {
    /// Once, as the app starts: where devices are looked for — the house's networks; off screen nowhere (the tests: a
    /// stand-in's, --cast-at).
    pub fn cast_start(&mut self) {
        dev::set_where(match STANDIN.get() {
            Some(a) => Where::Standin(*a),
            None if self.o.offscreen => Where::Nowhere,
            None => Where::House,
        });
        (self.cast.looked_at, self.cast.cmd_at) = (-1e9, -1e9);
    }

    pub fn cast_act(&mut self, _ctx: &egui::Context, a: Act) {
        match a {
            Act::Button => {
                self.panel = if self.panel == Some(Panel::Cast) { None } else { Some(Panel::Cast) };
                self.scroll = 0.;
                self.cast.list.sort_by_key(|d| d.name.to_lowercase());
                if self.panel == Some(Panel::Cast) && self.t - self.cast.looked_at > 15. {
                    self.cast_look();
                }
            }
            Act::Look => self.cast_look(),
            Act::Pick(id) => match self.cast.list.iter().find(|d| d.id == id).cloned() {
                Some(d) if d.kind == Kind::FireTv => self.cast_wake(d),
                Some(d) => self.cast_to(d),
                None => {}
            },
            Act::Here => {
                self.cast_let_go();
                self.cast_stop(false);
            }
        }
    }

    // one still being reached: not wanted any more (its answer is an older pick's: cast_opened)
    fn cast_let_go(&mut self) {
        if !std::mem::take(&mut self.cast.coming).is_empty() {
            self.cast.next += 1;
            self.cast.note.clear();
        }
    }

    pub fn cast_msg(&mut self, m: Msg) {
        match m {
            Msg::Found(list, done) => {
                let list = merged(std::mem::take(&mut self.cast.list), list, self.cast.dev.as_ref(), done);
                self.note(format!("cast found {}", list.iter().map(|d| format!("{} ({})", d.name, d.kind.name())).collect::<Vec<_>>().join(", ")));
                (self.cast.list, self.cast.looking) = (list, !done);
            }
            Msg::Opened(sid, d, r) => self.cast_opened(sid, d, r),
            Msg::Dev(sid, said) if sid == self.cast.sid && self.cast.s.is_some() => match said {
                Said::Status(st) => self.cast_status(st),
                Said::Loaded(n, r) => self.cast_loaded(n, r),
                Said::Gone => self.cast_stop(true),
            },
            Msg::Dev(..) => {}
            Msg::Media(n, r) if n == self.cast.n && self.cast.s.is_some() => match r {
                Ok(m) => {
                    self.note(format!("cast load {} | {} | {} | at {:.1}", m.title, m.mime, m.url, m.at));
                    (self.cast.lt, self.cast.got) = (m.at, Some(m.url.clone()));
                    self.cast_cmd(Cmd::Load(n, m));
                }
                Err(e) if e == "here only" => self.cast_failed(&e),
                // (it can't be had just now, for a TV as for this computer: waited for, or passed over — main.rs; what the TV
                // still plays paused meanwhile: cast_tick)
                Err(e) => {
                    (self.cast.loading, self.cast.src) = (false, None);
                    self.song_failed(if crate::flow::kind(&e) == "limited" { uploads::REFUSED } else { &e });
                }
            },
            Msg::Media(..) => {}
            Msg::Note(n, s) if n == self.cast.next => (self.cast.note, self.cast.coming) = (s, String::new()),
            Msg::Note(..) => {} // (another picked since)
            Msg::Woke(n, list, d) => {
                // (that look ended as it answered: the others' rows stay)
                self.cast.list = merged(std::mem::take(&mut self.cast.list), list, Some(&d), false);
                if n == self.cast.next {
                    self.cast_to(d); // (still the one wanted)
                }
            }
        }
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it: while a TV plays, it's the TV's — the
    /// computer's own player left silent; a found one's once its stream is found (cast_found).
    pub fn cast_song(&mut self, t: &Track, at: f64) {
        if self.cast.s.is_none() {
            return;
        }
        self.cast.want = true; // (a song started is a song played)
        if self.cast.found == self.load {
            return; // (its stream was found already, and given to the TV)
        }
        self.eng.hold(0, at);
        if let Some(r) = self.fs.take() {
            return self.cast_found(r, at); // (one readied in the other player, made the app's own: radio.rs)
        }
        if !t.src.is_empty() {
            return self.cast_load(Src::Here, at);
        }
        if self.saved_file(t).is_some() {
            return self.cast_load(if t.yt.is_empty() { Src::Find } else { Src::Vid(t.yt.clone()) }, at);
        }
        self.cast.n += 1; // (still being looked for: there from `at`, the TV told once it's found)
        (self.cast.loading, self.cast.held, self.cast.src) = (true, Some((at, self.t)), None);
    }

    /// A TV or speaker plays the song (main.rs's stream_found: a stream found is its, not this computer's).
    pub fn casting(&self) -> bool {
        self.cast.s.is_some()
    }

    /// The song's stream a TV plays, once found (the lyrics part: the length that plays, and its upload).
    pub fn cast_ready(&self) -> Option<&uploads::Ready> {
        self.cast.fs.as_ref().filter(|_| self.casting() && self.cast.found == self.load)
    }

    /// Where a TV has a song saved here from (plays.rs): "" YouTube's very upload of it, else the address found for it; None: not
    /// known yet.
    pub fn cast_from(&self) -> Option<&str> {
        match &self.cast.src {
            Some(Src::Vid(_)) => Some(""),
            Some(Src::Find) => self.cast.got.as_deref(),
            _ => None,
        }
    }

    /// A found song's stream, found while a TV plays (main.rs's stream_found): the TV given it, from `at` — the
    /// computer's own player silent, the stream kept for when the song comes back.
    pub fn cast_found(&mut self, r: uploads::Ready, at: f64) {
        self.cast.found = self.load;
        self.eng.hold(0, at);
        self.status = "◆ full song".into();
        self.note(format!("cast stream {} | {}", self.pl.current.as_ref().map_or("", |c| c.title.as_str()), r.vid));
        let src = src_of(&r);
        self.cast.fs = Some(r);
        self.cast_load(src, at);
    }

    /// A press, while a TV plays (main.rs's act, before anything else): Play and Pause are the TV's, and a place on the
    /// timeline — done here (None); every other press goes on as it does.
    pub fn cast_first(&mut self, a: crate::Act) -> Option<crate::Act> {
        if self.cast.s.is_none() || self.resume.is_some() || self.pl.current.is_none() {
            return Some(a);
        }
        match a {
            crate::Act::Toggle if !self.radio_held() => self.cast_toggle(),
            crate::Act::SeekTo(f) => {
                let d = self.clock().1;
                self.cast_seek((f * d).min((d - 0.05).max(0.)));
            }
            a => return Some(a),
        }
        None
    }

    /// The song moved to `t` (main.rs's seek — the skips, Previous's start again, a lyric pressed): on the TV while one
    /// plays — true, and nothing more to do here.
    pub fn cast_seek(&mut self, t: f64) -> bool {
        if self.cast.s.is_none() || self.resume.is_some() {
            return false;
        }
        let t = self.cast_at(t);
        (self.cast.held, self.cast.cmd_at) = (Some((t, self.t)), self.t);
        if !self.cast.loading {
            self.cast_cmd(Cmd::Seek(t));
        }
        true
    }

    /// A Settings row of this part's: none on a computer (Let phones and computers… play here is a TV's).
    pub fn cast_row(&self, _label: &str) -> Option<String> {
        None
    }

    pub fn cast_set(&mut self, _ctx: &egui::Context, _label: &str, _v: &str) -> bool {
        false
    }

    /// The tests' --do names: cast (the header's button), castlook, castpick:<n> (the nth found), caststop (This computer).
    pub fn cast_named(&self, name: &str, arg: &str) -> Option<Act> {
        Some(match name {
            "cast" => Act::Button,
            "castlook" => Act::Look,
            "castpick" => Act::Pick(self.cast.list.get(arg.parse::<usize>().ok()?)?.id.clone()),
            "caststop" => Act::Here,
            _ => return None,
        })
    }

    /// Its line in the tests' log, after each --do step: while its panel's open or something's found or played on.
    pub fn cast_log(&self) -> Vec<String> {
        let c = &self.cast;
        if self.panel != Some(Panel::Cast) && c.s.is_none() && c.list.is_empty() && !c.looking {
            return Vec::new();
        }
        let found: Vec<String> = c.list.iter().map(|d| format!("{} ({})", d.name, d.kind.name())).collect();
        let tv = c.last.map_or("-".into(), |(l, _)| format!("{} {:.1} / {:.1}", l.state, l.t, l.dur));
        let on = c.dev.as_ref().filter(|_| c.s.is_some()).map_or("-", |d| d.name.as_str());
        vec![format!("   cast looking {} | found {found:?} | on {on} | want {} | loading {} | tv {tv} | note {}", c.looking, c.want, c.loading, if c.note.is_empty() { "-" } else { &c.note })]
    }

    /// Every frame: while a TV plays, its place is the song's (the computer's own player's clock shows it — that player
    /// silent), the app's own pause of a song the TV's too, and the volume the TV's, 150 ms after the slider stops.
    pub fn cast_tick(&mut self, ctx: &egui::Context) {
        if self.cast.s.is_none() {
            return;
        }
        // (nothing readied in the other player meanwhile — Smooth mix's, an album's next: radio.rs lets one go when it
        // can't play, as it can't now)
        self.eng.other_failed = true;
        // (a song that won't play, the list's end: the app pauses by itself)
        if !self.playing && self.cast.want {
            (self.cast.want, self.cast.cmd_at) = (false, self.t);
            self.cast_cmd(Cmd::Pause);
        }
        let (e, loading) = (self.cast_clock(), self.cast.loading);
        let d = if loading { 0. } else { self.cast.last.map_or(0., |l| l.0.dur) };
        // (a DLNA TV says where it is in whole seconds: a word within a second of the place running on is that place —
        // the timeline and the lyrics never step back for it)
        let run = self.cast.want && !loading;
        let on = self.cast.shown.0 + if run { self.t - self.cast.shown.1 } else { 0. };
        let t = if run && (e - on).abs() < 1.1 { on } else { e };
        let t = if d > 0. { t.min(d) } else { t };
        self.cast.shown = (t, self.t);
        let p = &mut self.eng.p[0];
        (p.t, p.d, p.playing, p.waiting) = (t, d, false, loading && self.cast.want);
        // (a phone's notification and lock screen: what the TV does, as it changes and once a second — a song that's waited for
        // has a word of its own: android.rs)
        #[cfg(target_os = "android")]
        if self.resume.is_none() && self.pl.current.is_some() && !self.radio_waiting() && ((self.cast.told.1, self.cast.told.2) != (self.cast.want, d) || self.t - self.cast.told.0 >= 1.) {
            self.cast.told = (self.t, self.cast.want, d);
            crate::android::on_tv(self.cast.want, t, d);
        }
        let v = self.cast_level();
        if v != self.cast.vol.0 {
            (self.cast.vol.0, self.cast.vol.1) = (v, self.t);
        }
        if v != self.cast.vol.2 {
            if self.t - self.cast.vol.1 >= 0.15 {
                self.cast.vol.2 = v;
                self.cast_cmd(Cmd::Volume(v));
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
    }

    /// The header's button (the page's #castBtn, after Listen together's): its panel opened or closed; while a TV
    /// plays, lit (.tg-btn.on: its icon in the mood's colour, glowing). Its box back: a press on it isn't one outside.
    pub fn cast_button(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, b: Rect, n: f32) -> Rect {
        // (`b`: its box as the header lays the tools out; `n`: how far its name has come in for its icon — Settings › Top
        // buttons — its glow as wide as the name)
        let r = ui::pill(ui, &c.th, "nav-cast", b, "Play on a TV or speaker");
        let r = r.on_hover_text("Play on a TV or speaker"); // (the page's title)
        let on = self.cast.s.is_some();
        if on {
            glow(&c.p, b.center(), 15. + (b.width() - 36.) * 0.5, 15., fade(c.th.a, 0.35));
        }
        crate::screen::nav_face(&c.p, &mut self.icons, &icons::CAST, 19., crate::screen::nav_word("nav-cast", false), b, n, if on { c.th.a } else { c.th.ink });
        if r.clicked() {
            acts.push(crate::Act::Cast(Act::Button));
        }
        r.rect
    }

    /// Its panel (Panel::Cast; the page's #castPanel, a .moods.textp.qpanel popover): under the header at the right,
    /// moved by the wheel, closed by a press anywhere else; in it what castRender shows — Play on and Look again; This
    /// computer, then each TV and speaker found; a word under them.
    pub fn cast_panel(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, pressed: Option<egui::Pos2>, btn: Rect) {
        let (ctx, p, th, w, h, ppp) = (c.ctx.clone(), c.p.clone(), c.th, c.w, c.h, c.ppp);
        let pw = 420f32.min(w - 32.);
        let iw = pw - 20.; // (inside its padding)
        let (rows, note, looking) = self.cast_rows();
        let ng = txt(&note, 10.5, Fam::Mono, th.ink(0.6)).ls(0.02).lh(16.8).wrap(iw - 16.).galley(&p);
        // (the head: 2 above, Look again's 28.8 — its words alone, 16.8, while it looks — 6 under; each row 45.4, its
        // line under it; 2 between each and the next; the word 14 above and under)
        let head = if looking { 24.8 } else { 36.8 };
        let content = head + rows.len() as f32 * (2. + 45.4) + 2. + 28. + ng.size().y;
        let panel = Rect::from_min_size(pos2(w - c.pad - pw, crate::ui::panel_top(w, h)), vec2(pw, (content + 20.).min(crate::ui::panel_max(w, h))));
        let view = panel.shrink(1.);
        if pressed.is_some_and(|at| !panel.contains(at) && !btn.contains(at)) {
            self.panel = None;
        }
        if crate::themes::look::frost(c, &p, panel, 18., 1.) {
        } else if self.still {
            p.rect_filled(panel, 18., fade(th.bg, 0.96));
            p.rect_stroke(panel, 18., Stroke::new(1., th.ink(0.14)), StrokeKind::Inside);
        } else {
            let px = [panel.min.x * ppp, panel.min.y * ppp, panel.width() * ppp, panel.height() * ppp];
            p.add(gfx::Layer::new(None, vec![gfx::Pane { rect: px, prm: [18. * ppp, 1., 0., 2.], tint: [self.pal[0][0], self.pal[0][1], self.pal[0][2], 0.72], ..Default::default() }]).callback(c.s));
        }
        ui.interact(panel, egui::Id::unique("cast-panel"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| panel.contains(at)) {
            self.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.scroll = self.scroll.clamp(0., (content + 20. - panel.height()).max(0.));
        // (its insides in a part of the screen of their own: drawn, and pressed, only within the panel)
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
        inside.set_clip_rect(view);
        let ui = &mut inside;
        let pc = ui.painter().clone();
        let (x0, mut y) = (panel.left() + 10., panel.top() + 10. - self.scroll);
        // the head (.hist-h): Play on, and Look again at its right — gone while it looks
        let cy = y + 2. + if looking { 8.4 } else { 14.4 };
        lbl("Play on", th.a).paint(&pc, pos2(x0 + 8., cy), Align2::LEFT_CENTER);
        if !looking {
            let tw = lbl("Look again", th.ink).width(&pc);
            let at = pos2(x0 + iw - 8. - tw, cy);
            let lit = ui.rect_contains_pointer(Rect::from_min_size(pos2(at.x, cy - 14.4), vec2(tw, 28.8)));
            if link(ui, &pc, "cast-look", at, "Look again", th.ink(if lit { 1. } else { 0.55 })).clicked() {
                acts.push(crate::Act::Cast(Act::Look));
            }
        }
        y += head;
        // the rows (.cast-dev): a name at the left, a small word at the right on its line; the one playing in the mood's
        // colour, a quiet light under the pointer
        for (i, (name, sub, lit, a)) in rows.into_iter().enumerate() {
            y += 2.;
            let r = Rect::from_min_size(pos2(x0, y), vec2(iw, 45.4));
            let hr = ui::hit(ui, &format!("cast-dev-{i}"), r, &name);
            if hr.hovered() {
                pc.rect_filled(r, 0., Color32::from_white_alpha(10));
            }
            let col = if lit { th.a } else { th.ink };
            let s = lbl(&sub, fade(col, 0.6));
            let sw = if sub.is_empty() { 0. } else { s.width(&pc) + 12. };
            txt(&name, 14., Fam::Mono, col).max(iw - 28. - sw).paint(&pc, pos2(x0 + 14., y + 22.2), Align2::LEFT_CENTER);
            if sw > 0. {
                s.paint(&pc, pos2(x0 + iw - 14., y + 23.7), Align2::RIGHT_CENTER);
            }
            pc.hline(x0..=x0 + iw, y + 44.9, Stroke::new(1., th.hair()));
            if hr.clicked() {
                acts.push(crate::Act::Cast(a));
            }
            y += 45.4;
        }
        // the word under them (.q-empty)
        pc.galley(pos2(x0 + 8., y + 16.), ng, th.ink(0.6));
    }

    /// The panel's rows (name, small word, the one playing, its press), the word under them, and whether it's looking.
    pub(crate) fn cast_rows(&self) -> (Vec<(String, String, bool, Act)>, String, bool) {
        let cs = &self.cast;
        let casting = cs.s.is_some();
        let on = cs.dev.as_ref().filter(|_| casting).map(|d| d.id.clone());
        let mut rows = vec![("This computer".to_string(), if casting { String::new() } else { "playing here".into() }, !casting, Act::Here)];
        for d in &cs.list {
            let here = on.as_deref() == Some(d.id.as_str());
            let sub = if d.kind == Kind::FireTv {
                "Open NetherFlow on it".into()
            } else if here {
                "playing here".into()
            } else if d.model.is_empty() {
                "TV or speaker".into()
            } else {
                d.model.clone()
            };
            rows.push((d.name.clone(), sub, here, Act::Pick(d.id.clone())));
        }
        let note = if !cs.note.is_empty() {
            cs.note.clone()
        } else if cs.looking {
            "Looking for TVs and speakers on your Wi-Fi…".into()
        } else if cs.list.is_empty() {
            "None found. Is it on, and on the same Wi-Fi?".into()
        } else if let Some(d) = cs.dev.as_ref().filter(|_| casting) {
            format!("Playing on {}. Lyrics and controls stay here.", d.name)
        } else {
            "Pick one: the song moves there.".into()
        };
        (rows, note, cs.looking)
    }

    /// What a row's device is, in a word (the magazine's page: never its maker's name — spread/playon.rs).
    pub(crate) fn cast_what(&self, a: &Act) -> &'static str {
        let Act::Pick(id) = a else { return "" };
        self.cast.list.iter().find(|d| d.id == *id).map_or("", |d| if d.kind == Kind::FireTv { "TV" } else { what(&format!("{} {}", d.name, d.model)) })
    }

    // ---------- the panel's insides ----------

    // the TVs and speakers on the Wi-Fi looked for (index.html's castLook)
    fn cast_look(&mut self) {
        if self.cast.looking {
            return;
        }
        (self.cast.looking, self.cast.looked_at) = (true, self.t);
        self.cast.note.clear();
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let say = |list: Vec<Dev>, done: bool| {
                let _ = tx.send(crate::Msg::Cast(Msg::Found(list, done)));
                ctx.request_repaint();
            };
            // (each in its list as it answers)
            let list = dev::devices(2500, |l| {
                say(l.to_vec(), false);
                false
            });
            say(list, true);
        });
    }

    // a device picked: the song moves there, from where it is (index.html's castTo) — once it's reached
    fn cast_to(&mut self, d: Dev) {
        if self.cast.s.is_some() && self.cast.dev.as_ref().is_some_and(|x| x.id == d.id) {
            return self.cast_let_go();
        }
        (self.cast.note, self.cast.coming) = (format!("Connecting to {}…", d.name), d.id.clone());
        self.cast.next += 1;
        let (sid, tx, ctx) = (self.cast.next, self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let (tx2, ctx2) = (tx.clone(), ctx.clone());
            let tell: dev::Tell = Box::new(move |s| {
                let _ = tx2.send(crate::Msg::Cast(Msg::Dev(sid, s)));
                ctx2.request_repaint();
            });
            let r = dev::open(&d, FROM, tell);
            let _ = tx.send(crate::Msg::Cast(Msg::Opened(sid, d, r)));
            ctx.request_repaint();
        });
    }

    // reached (or not): the song there, from where it is — what this computer had, the TV's; this computer's own
    // player silent (index.html's castTo, after its open)
    fn cast_opened(&mut self, sid: u64, d: Dev, r: Result<mpsc::Sender<Cmd>, String>) {
        if sid != self.cast.next {
            if let Ok(s) = r {
                let _ = s.send(Cmd::Close); // (another picked since)
            }
            return;
        }
        self.cast.coming.clear();
        let s = match r {
            Ok(s) => s,
            Err(e) => {
                self.note(format!("cast couldn't reach {} | {e}", d.name));
                self.cast.note = format!("Couldn't reach {}: it may be off, or on another Wi-Fi.", d.name);
                return;
            }
        };
        let at = self.clock().0;
        let loaded = self.resume.is_none() && self.pl.current.is_some();
        let playing = loaded && self.playing;
        if let Some(old) = self.cast.s.take() {
            let _ = old.send(Cmd::Close); // (from one TV to another: what it played, this one's)
        } else if loaded {
            self.eng.send(json!({ "op": "stop", "id": 1 })); // (Smooth mix's other player too)
            self.eng.hold(0, at);
            let t = self.pl.current.clone().unwrap_or_default();
            self.cast.fs = self.fs.take();
            if self.cast.fs.is_some() {
                self.cast.found = self.load; // (this song's: cast_ready)
            }
            self.cast.src = if !t.src.is_empty() {
                Some(Src::Here)
            } else if self.saved_file(&t).is_some() {
                Some(if t.yt.is_empty() { Src::Find } else { Src::Vid(t.yt.clone()) })
            } else {
                self.cast.fs.as_ref().map(src_of)
            };
        }
        // (a found song whose stream's still being looked for: the TV's once it's found — main.rs's stream_found)
        let finding = loaded && self.cast.src.is_none() && self.status.starts_with('●');
        self.cast.s = Some(s);
        (self.cast.sid, self.cast.dev, self.cast.last) = (sid, Some(d.clone()), None);
        self.cast.note.clear();
        self.cast.want = playing && (self.cast.src.is_some() || finding);
        let v = self.cast_level();
        self.cast.vol = (v, self.t, v); // (its own volume, till the slider moves)
        if let Some(src) = self.cast.src.clone() {
            self.cast_load(src, at);
        } else if finding {
            self.cast.n += 1;
            (self.cast.loading, self.cast.held) = (true, Some((at, self.t)));
        }
        self.playing = self.cast.want;
        self.note(format!("cast on {} | {} | at {at:.1} | playing {}", d.name, d.kind.name(), self.playing));
        self.say(format!("Playing on {}", d.name));
    }

    // a Fire TV without NetherFlow open on it (found by DIAL, its own casting): NetherFlow opened on it from here, then
    // played on as soon as it's in the list; not on it (or it won't be opened that way): how to put it there
    fn cast_wake(&mut self, d: Dev) {
        (self.cast.note, self.cast.coming) = (format!("Opening NetherFlow on {}…", d.name), d.id.clone());
        self.cast.next += 1;
        let (n, tx, ctx) = (self.cast.next, self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let say = |m: Msg| {
                let _ = tx.send(crate::Msg::Cast(m));
                ctx.request_repaint();
            };
            match dev::wake(&d) {
                "opened" => {}
                "off" => return say(Msg::Note(n, format!("Couldn't reach {}: it may be asleep, or on another Wi-Fi.", d.name))),
                _ => return say(Msg::Note(n, format!("Open NetherFlow on {} and it shows here. Not on it? In the Downloader app, go to github.com/volodya-rua/NetherFlow/releases/tag/v1.6.5", d.name))),
            }
            // (opened: a few seconds for it to start, then in the list — looked for for 36 s, till it answers)
            let t0 = std::time::Instant::now();
            let it = |l: &[Dev]| l.iter().find(|x| x.host == d.host && x.kind != Kind::FireTv).cloned();
            while t0.elapsed().as_secs() < 36 {
                std::thread::sleep(std::time::Duration::from_millis(1000));
                let list = dev::devices(2000, |l| it(l).is_some());
                if let Some(it) = it(&list) {
                    return say(Msg::Woke(n, list, it));
                }
            }
            say(Msg::Note(n, format!("NetherFlow on {} isn't answering: it takes version 1.6.5 there, with its Settings › \"Let phones and computers on this Wi-Fi play here\" on", d.name)));
        });
    }

    // ---------- the song on the TV ----------

    // the song given to the TV, from `at` (index.html's castLoad): what it is looked up on a thread (its stream's
    // address), then told — the TV's answer in cast_loaded
    fn cast_load(&mut self, src: Src, at: f64) {
        let at = self.cast_at(at);
        self.cast.n += 1;
        let n = self.cast.n;
        (self.cast.loading, self.cast.held, self.cast.src, self.cast.got) = (true, Some((at, self.t)), Some(src.clone()), None);
        let t = self.pl.current.clone().unwrap_or_default();
        let (tx, ctx, known, door) = (self.tx.clone(), self.ctx.clone(), self.uploads.get(&t.id).cloned().unwrap_or_default(), self.door);
        std::thread::spawn(move || {
            let m = media(src, &t, at, &known, door);
            let _ = tx.send(crate::Msg::Cast(Msg::Media(n, m)));
            ctx.request_repaint();
        });
    }

    // the TV playing the song it was given (or not): moved meanwhile, there; paused meanwhile, paused
    fn cast_loaded(&mut self, n: u64, r: Result<(), String>) {
        if n != self.cast.n {
            return;
        }
        if let Err(e) = r {
            // (one the device won't take among those it played: passed over as here. Nothing played on it yet: it may take none)
            return if self.cast.last.is_none() { self.cast_failed(&e) } else { self.cast_refused() };
        }
        self.radio.since = None; // (it's heard, there)
        // (its time from now: where it was put — moved meanwhile, there — till it says where it is)
        let t = self.cast.held.map_or(self.cast.lt, |h| h.0);
        (self.cast.loading, self.cast.held, self.cast.last) = (false, Some((t, self.t)), None);
        self.note(format!("cast loaded | want {}", self.cast.want));
        if t != self.cast.lt {
            self.cast_cmd(Cmd::Seek(t));
        }
        if !self.cast.want {
            self.cast_cmd(Cmd::Pause);
        }
    }

    // a song the TV won't take, or gave up part-way: its address asked for afresh next time, and on as from any that can't
    // be had (main.rs) — tried again, or the next
    fn cast_refused(&mut self) {
        if let Some(Src::Vid(v)) = self.cast.src.take() {
            crate::flow::forget(&v);
        }
        self.cast.loading = false;
        self.song_failed("wouldn't load");
    }

    // a song the TV can't play: said, here and on the status line (a song file: it's this computer's only)
    fn cast_failed(&mut self, e: &str) {
        let want = self.cast.want;
        (self.cast.loading, self.cast.want, self.playing) = (false, false, false);
        let name = self.cast.dev.as_ref().map_or("the TV".to_string(), |d| d.name.clone());
        let why = if e == "here only" { "it's saved on this computer only".to_string() } else { format!("{name} couldn't play it") };
        if self.cast.src != Some(Src::Here) {
            self.cast.src = None; // (Play: given to it afresh)
        }
        self.note(format!("cast failed | {e}"));
        self.status = format!("◇ {why}");
        self.toast = Some((format!("Not on {name}: {why}"), self.t, self.t + 6.));
        // (a song file among Autoplay's, put next before the TV came: said, and on to the one after it — not one that's paused)
        let theirs = want && e == "here only" && self.pl.current.as_ref().is_some_and(|c| self.radio_pick(&c.id));
        if let Some(t) = theirs.then(|| self.pl.next()).flatten() {
            self.start(t, 0.);
        }
    }

    // what the TV says it's doing (index.html's castStatus): its own remote's pause and play followed, the song's end on
    // to the next — not while it loads, nor its answer to what was just asked of it
    fn cast_status(&mut self, st: St) {
        if self.cast.loading || matches!(self.cast.src, None | Some(Src::Here)) {
            return; // (the song before's, or this one's first word; or what it plays isn't this app's)
        }
        self.cast.last = Some((st, self.t));
        if st.state == "ended" {
            if self.cast.want {
                (self.cast.want, self.playing) = (false, false);
                self.note("cast ended".into());
                self.cast_ended();
            }
            return;
        }
        if self.t - self.cast.cmd_at < 2.5 {
            return;
        }
        match st.state {
            "playing" if !self.cast.want => (self.cast.want, self.playing) = (true, true),
            "paused" if self.cast.want => (self.cast.want, self.playing) = (false, false),
            "error" if self.cast.want => self.cast_refused(),
            _ => {}
        }
    }

    // the song's end, on the TV (index.html's songEnded): Repeat one — from its start there; otherwise the next, which
    // the TV plays too
    fn cast_ended(&mut self) {
        self.trouble = 0; // (it played: the songs in a row that couldn't be had, counted afresh)
        if self.pl.repeat == Repeat::One {
            self.cast_seek(0.);
            (self.cast.want, self.playing) = (true, true);
            return self.cast_cmd(Cmd::Play);
        }
        self.next(true);
    }

    // Play or Pause, on the TV (index.html's castEl.play and pause)
    fn cast_toggle(&mut self) {
        self.cast.cmd_at = self.t;
        if !self.cast.loading {
            self.cast.held = Some((self.clock().0, self.t)); // (stopped, or going on, from where it's shown)
        }
        if self.cast.want {
            (self.cast.want, self.playing) = (false, false);
            return self.cast_cmd(Cmd::Pause);
        }
        match self.cast.src.clone() {
            Some(Src::Here) => {
                self.cast.want = true;
                self.cast_failed("here only")
            }
            Some(_) => {
                (self.cast.want, self.playing) = (true, true);
                self.cast_cmd(Cmd::Play);
            }
            // (nothing on the TV, or what it couldn't play: the song given to it afresh)
            None => {
                let (c, t) = (self.pl.current.clone(), self.clock().0);
                if let Some(c) = c {
                    self.start(c, t);
                }
            }
        }
    }

    // back to this computer, from where it was (index.html's castStop): playing on if it played there; the TV let go
    // (turned off, gone, another phone took it): paused here
    fn cast_stop(&mut self, gone: bool) {
        if gone && self.cast.s.is_some() {
            let ctx = self.ctx.clone();
            self.radio_act(&ctx, crate::radio::Act::Stay); // (a song or its next waited for: none starts here by itself)
        }
        let Some(s) = self.cast.s.take() else { return };
        let at = self.clock().0;
        let want = self.cast.want && !gone;
        // (a song still looked for: its look goes on, and it plays here once it's found — main.rs's stream_found)
        let finding = want && self.cast.src.is_none() && self.status.starts_with('●');
        // (the phone's controls: its own player's again; what's waited for goes on)
        self.phone_waits(want && self.cast.src.is_some() || finding || self.radio_waiting());
        let name = self.cast.dev.take().map_or(String::new(), |d| d.name);
        if !gone {
            let _ = s.send(Cmd::Close);
        }
        let (src, fs) = (self.cast.src.take(), self.cast.fs.take().filter(|_| self.cast.found == self.load)); // (this song's, not one's before it)
        self.cast.n += 1;
        (self.cast.loading, self.cast.want, self.cast.held, self.cast.last) = (false, false, None, None);
        self.eng.other_failed = false;
        self.playing = finding;
        if let (Some(_), Some(c)) = (src, self.pl.current.clone()) {
            self.playing = want;
            match fs {
                Some(r) if crate::stream::whole(&r.url) => {
                    self.eng.play_src(0, &r.url, at);
                    self.fs = Some(r);
                }
                // (a file, a saved song: at once; a stream: once it's found — and one played from its kept start, whose
                // address the app's door let go of with the song: stream.rs)
                _ => self.load_song(&c, at),
            }
            if !want {
                self.eng.play(0, false);
            }
            self.apply_volume();
        }
        self.note(format!("cast stopped {name} | at {at:.1} | playing {}", self.playing));
        self.say(if gone { format!("{name} let go: the song's back here, paused") } else { "Playing on this computer again".into() });
    }

    // where the song is on the TV (index.html's castEl.currentTime): moved, or starting — where it was put, till the TV
    // says where it is (a word from it 1.6 s after); then its own word, carried on while it plays
    fn cast_clock(&self) -> f64 {
        let c = &self.cast;
        let run = c.want && !c.loading;
        if let Some((t, at)) = c.held.filter(|h| c.loading || c.last.is_none_or(|l| l.1 < h.1 + 1.6)) {
            return t + if run { self.t - at } else { 0. };
        }
        c.last.map_or(0., |(l, at)| (l.t + if l.state == "playing" { self.t - at } else { 0. }).min(if l.dur > 0. { l.dur } else { f64::INFINITY }))
    }

    // a place on the TV: a DLNA one's told in whole seconds (h:mm:ss), so the place shown is where it goes
    fn cast_at(&self, t: f64) -> f64 {
        if self.cast.dev.as_ref().is_some_and(|d| d.kind == Kind::Dlna) { t.floor() } else { t }
    }

    // the TV's volume, as this one's slider has it (muted: nothing; past 100 %: its whole)
    fn cast_level(&self) -> f64 {
        if self.muted { 0. } else { self.vol.min(1.) as f64 }
    }

    fn cast_cmd(&self, c: Cmd) {
        if let Some(s) = &self.cast.s {
            let _ = s.send(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_stay_where_they_are() {
        let d = |id: &str, host: &str| Dev { id: id.into(), host: host.into(), name: id.into(), ..Default::default() };
        let ids = |l: &[Dev]| l.iter().map(|d| d.id.clone()).collect::<Vec<_>>();
        let (a, b, z) = (d("a", "1"), d("b", "2"), d("z", "3"));
        // (z shown from the last look: a answers, under it; the look over without z: gone, unless it's played on)
        let now = merged(vec![z.clone()], vec![a.clone()], None, false);
        assert_eq!(ids(&now), ["z", "a"]);
        assert_eq!(ids(&merged(now.clone(), vec![a.clone(), b.clone()], None, true)), ["a", "b"]);
        assert_eq!(ids(&merged(now, vec![a.clone(), b.clone()], Some(&z), true)), ["z", "a", "b"]);
        // (the same TV found a better way: that in its stead at once; the one played on, not in the list: at its top)
        assert_eq!(ids(&merged(vec![a.clone(), b.clone()], vec![d("a2", "1"), b.clone()], None, false)), ["b", "a2"]);
        assert_eq!(ids(&merged(vec![], vec![b.clone()], Some(&a), false)), ["a", "b"]);
    }

    #[test]
    fn a_tv_or_a_speaker() {
        for (words, is) in [("[TV] Samsung 7 Series (55) Samsung Electronics UE55NU7400", "TV"), ("Dad's office LG Electronics OLED55C1", "TV"), ("Den Google Chromecast Audio", "Speaker"), ("Bedroom Chromecast Ultra", "TV"), ("Kitchen Sonos, Inc. One", "Speaker"), ("AndroidTV Mi", "TV"), ("Attic Acme Renderer 1", "TV or speaker")] {
            assert_eq!(what(words), is, "{words}");
        }
    }

    #[test]
    fn what_an_address_is() {
        assert_eq!((mime_of("https://a.example/x.m4a?x=1"), mime_of("https://a.example/song.FLAC"), mime_of("https://a.example/v?id=1&itag=140")), ("audio/mp4".into(), "audio/flac".into(), "audio/mpeg".into()));
        // a song file, or an address only this computer can reach: no TV's
        let t = Track { title: "A".into(), ..Default::default() };
        assert_eq!(media(Src::Here, &t, 0., &[], 0).unwrap_err(), "here only");
        assert_eq!(media(Src::Url("http://127.0.0.1:9/p.m4a".into()), &t, 0., &[], 0).unwrap_err(), "here only");
        // (an episode saved here: its own address, no song looked for by its name)
        let ep = Track { ep: "https://host.example/12.mp3?x=1".into(), title: "Episode 12".into(), ..Default::default() };
        let m = media(Src::Find, &ep, 0., &[], 0).unwrap();
        assert_eq!((m.url.as_str(), m.mime.as_str()), ("https://host.example/12.mp3?x=1", "audio/mpeg"));
        let m = media(Src::Url("https://audio.example/p.m4a".into()), &Track { art: "https://is1.example/a/100x100bb.jpg".into(), dur: 30., ..t }, 12., &[], 0).unwrap();
        assert_eq!((m.mime.as_str(), m.at, m.dur), ("audio/mp4", 12., 30.));
    }
}
