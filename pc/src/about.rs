// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// About NetherFlow (the page's #about: the terms, privacy and licenses as legal.html has them, in a frame of its own
// colours, and the Credits) and "Before you press play" (the page's #consent: at the first start, and again whenever the
// terms change, over everything till it's agreed to — nothing streams before). And the install count: Count me once, in
// that agreement and in Settings › Privacy. Legal's words are the app's own files, copied unchanged into assets/about
// and built in (legal.html, licenses/, and the two dialogs as index.html writes them); nothing here rewords them.
// This file is that part's own — its presses, what its threads say back, what it remembers, and the places the rest of
// the app calls (main.rs, screen.rs, pages.rs, settings.rs).
pub(crate) mod html;
pub(crate) mod licenses;
pub(crate) mod news;

use crate::model::Track;
use crate::pages::{link, shadow};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{App, View};
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Galley, Rect, Sense, Stroke, StrokeKind, Vec2};
use eframe::epaint::text::VariationCoords;
use html::{Block, Run};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

const LEGAL: &str = include_str!("../assets/about/legal.html");
const DIALOG: &str = include_str!("../assets/about/about.html");
const CONSENT: &str = include_str!("../assets/about/consent.html");

// (the page's own keys and words: terms.js and count.js, as index.html has them — a test holds these to them)
const TERMS: &str = "netherflow.terms";
const TERMS_VERSION: &str = ASKED[ASKED.len() - 1].0;
// Each version of the terms asked for since 1.6.11: its day (terms.js has the last one's too), a print of its words (a
// test's), and what it changed, said on top to who agreed to an earlier one. Their words changed: one line more here, and
// everyone is asked again. They didn't: nobody is.
const ASKED: [(&str, &str, &str); 2] = [
    ("2026-12-29", "7022f3473f8488a9", ""),
    ("2026-12-30", "ddabbd253a9d0431", "Changed since you last agreed: the Privacy Policy now says what the large card in vivo's and iQOO's Origin Island gets, what stays on your phone, that your queue is kept on your device, and what a song's radio sends to YouTube Music."),
];
const TERMS_MORE: &str = " There are other changes since the version you agreed to.";
// (after the agreement, once: the maker's Instagram — the name and the picture there, the line under them)
const INSTA: &str = "netherflow.insta"; // ('1': seen)
pub(crate) const INSTA_NAME: &str = "volodya.rua";
pub(crate) const INSTA_SAY: &str = "If you like the app, consider following my Instagram for further updates.";
pub(crate) const INSTA_PIC: &[u8] = include_bytes!("../assets/about/instagram.png");
const COUNTED: &str = "netherflow.counted"; // ('1' counted · 'no' unticked when the terms were agreed to · 'retry' once more)
const COUNT_URL: &str = "https://netherflow-relay.netherflow.workers.dev/c";
pub(crate) const COUNTED_SAY: &str = "This install was counted once, with nothing about you.";
pub const COUNTED_NOTE: &str = "Added 1 to the public install count, with nothing about you.";
const FROM_SOURCE: &str = "Not counted: source and test builds never count";
const NOT_REACHED: &str = "Not counted: couldn't connect. It tries again next time.";

// legal.html's own colours (its :root): its frame keeps them whatever the mood, as the page's frame does
const L_BG: Color32 = Color32::from_rgb(0x0b, 0x05, 0x03);
const L_INK: Color32 = Color32::from_rgb(0xf6, 0xed, 0xe4);
const L_A: Color32 = Color32::from_rgb(0xff, 0x4a, 0x1c);

/// What a press of this part's does: Act::About(..) in a screen's `acts`, done in about_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// About opened at a section: "" (its top), terms, privacy, licenses, credits (the tests' about:<section>).
    Open(String),
    /// A link in its words: #<section>, licenses/<a licence's file>, or the browser's (https:, mailto:).
    Link(String),
    /// The agreement's Count me once, ticked or not.
    Tick,
    Agree,
    Decline,
    /// The maker's Instagram, shown once: opened, or gone on without.
    Insta(bool),
    /// What's new (about/news.rs), shown after an update: gone on from; true: shown (the tests').
    News(bool),
    /// "Play the intro" (intro.rs).
    Intro,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::About(..))` (then `ctx.request_repaint()`), taken in about_msg.
pub enum Msg {
    /// The count's answer: whether it was counted, and whether to say so if not (Settings' press).
    Counted(bool, bool),
    /// A little after a start that found the last count not through: its one more try (the page's 15 s).
    Retry,
}

/// What it remembers while the app runs: App.about.
#[derive(Default)]
pub struct State {
    agreed: bool,
    insta: bool, // (the maker's Instagram not seen yet: shown once it's agreed to)
    pic: Option<egui::TextureHandle>, // (… its picture, while it's up)
    news: news::State,
    ticked: bool, // (Count me once's box)
    pub(crate) tab: String,  // ("" none, terms, privacy, licenses, credits)
    jump: Option<String>, // (a section to scroll to once it's laid out)
    pub(crate) text: Option<usize>,  // (a licence's own text shown in the frame: licenses::TEXTS)
    counting: bool,
    last: bool, // (the count on its way is the one more try: not through, it's left)
    waiting: bool, // (a found song's sound held back till the agreement)
    pub(crate) link: String, // (a link from outside, too: links.rs, link_given)
    scroll: f32, // (the agreement's own, on a window too short for it)
    face: bool,  // (Segoe UI asked for)
    ui: bool,    // (… and there to draw with, this frame)
}

/// The press that opens About at a section (the header's brand: "", home's legal line: Terms, Privacy, Licenses).
pub fn open(section: &str) -> crate::Act {
    crate::Act::About(Act::Open(section.to_lowercase()))
}

pub(crate) struct Docs {
    pub(crate) legal: Vec<Block>,
    pub(crate) about: Vec<Block>,
    pub(crate) consent: Vec<Block>,
}

pub(crate) fn docs() -> &'static Docs {
    static D: OnceLock<Docs> = OnceLock::new();
    D.get_or_init(|| Docs { legal: html::read(LEGAL), about: html::read(DIALOG), consent: html::read(CONSENT) })
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Ui, // (system-ui: Segoe UI)
    Mono,
    SerifI,
}

/// How some words look, as a rule of the page's CSS says: their face, size and weight, each line's height, the letters'
/// spacing (in ems), capitals or not, the colour of plain words, of bold ones, of a link.
#[derive(Clone, Copy)]
struct Look {
    face: Face,
    size: f32,
    w: f32,
    lh: f32,
    ls: f32,
    up: bool,
    col: Color32,
    strong: Color32,
    link: Color32,
}

const fn look(face: Face, size: f32, w: f32, lh: f32, col: Color32) -> Look {
    Look { face, size, w, lh, ls: 0., up: false, col, strong: col, link: col }
}

// legal.html's paragraphs and list items (15 px), its tables' cells (14 px)
fn para(size: f32) -> Look {
    Look { strong: L_INK, link: L_A, ..look(Face::Ui, size, 400., size * 1.7, fade(L_INK, 0.62)) }
}

/// Its links underlined as a browser does, `dy` under their letters' baseline (egui's own line sits at the line's foot).
fn underline(p: &egui::Painter, g: &Galley, runs: &[Run], at: egui::Pos2, col: Color32, dy: f32) {
    let linked: Vec<bool> = runs.iter().flat_map(|r| std::iter::repeat_n(!r.href.is_empty(), r.s.chars().count())).collect();
    let mut i = 0;
    for row in &g.rows {
        let mut span: Option<(f32, f32, f32)> = None; // (from, to, at)
        for gl in &row.glyphs {
            let x = at.x + row.pos.x + gl.pos.x;
            let on = linked.get(i).copied().unwrap_or(false);
            // (a space neither starts nor stretches it: none under the space a line ends in)
            if on && !gl.chr.is_whitespace() {
                span = Some(span.map_or((x, x + gl.advance_width, at.y + row.pos.y + gl.pos.y + dy), |s| (s.0, x + gl.advance_width, s.2)));
            } else if on {
            } else if let Some((a, b, y)) = span.take() {
                p.hline(a..=b, y, Stroke::new(1., col));
            }
            i += 1;
        }
        if let Some((a, b, y)) = span {
            p.hline(a..=b, y, Stroke::new(1., col));
        }
        i += row.ends_with_newline as usize;
    }
}

/// A piece of a block's words, laid out: where (x on the screen, y from the block's top), and its runs (for its links).
struct Piece {
    at: Vec2,
    g: Arc<Galley>,
    runs: &'static [Run],
    up: bool,
}

struct Laid {
    y: f32,
    h: f32,
    b: &'static Block,
    pieces: Vec<Piece>,
}

// legal.html's blocks' margins (their own, or a paragraph's 1em), a list's round its first and last items
fn margins(b: &Block, prev: Option<&Block>, next: Option<&Block>) -> (f32, f32) {
    match (b.tag.as_str(), b.class.as_str()) {
        ("h1", _) => (12., 8.),
        ("p", "meta") => (11., 11.),
        ("p", _) => (15., 15.),
        ("nav", _) => (18., 0.),
        ("h2", _) => (64., 6.),
        ("h3", _) => (30., 6.),
        ("li", _) => (if prev.is_some_and(|p| p.list == b.list) { 0. } else { 15. }, if next.is_some_and(|n| n.list == b.list) { 0. } else { 15. }),
        _ => (0., 0.),
    }
}

/// A table's columns, as a browser's automatic layout shares its width out: each at least as wide as its longest word,
/// what's left given as their words' whole widths ask (lo, hi: each column's narrowest and widest).
fn share(lo: &[f32], hi: &[f32], room: f32) -> Vec<f32> {
    let (sl, sh): (f32, f32) = (lo.iter().sum(), hi.iter().sum());
    if sh <= room {
        hi.iter().map(|x| x + (room - sh) * x / sh.max(1.)).collect()
    } else if sl >= room {
        lo.to_vec()
    } else {
        lo.iter().zip(hi).map(|(l, h)| l + (room - sl) * (h - l) / (sh - sl)).collect()
    }
}

/// The link under a point of a galley (relative to its top left), if any: the run its letter is in.
fn link_at<'a>(g: &Galley, runs: &'a [Run], up: bool, rel: Vec2) -> Option<&'a str> {
    let mut base = 0usize;
    for row in &g.rows {
        if rel.y >= row.min_y() && rel.y <= row.max_y() {
            let x = rel.x - row.pos.x;
            let mut at = base + row.glyphs.iter().position(|gl| x >= gl.pos.x && x < gl.pos.x + gl.advance_width)?;
            for r in runs {
                let n = if up { r.s.to_uppercase().chars().count() } else { r.s.chars().count() };
                if at < n {
                    return (!r.href.is_empty()).then_some(r.href.as_str());
                }
                at -= n;
            }
            return None;
        }
        base += row.glyphs.len() + row.ends_with_newline as usize;
    }
    None
}

/// A galley's links for the keys (the page's inline links are buttons of their own): each one's href, words and box on
/// the screen (its first line's letters, if it runs onto a second).
fn link_boxes(g: &Galley, runs: &[Run], at: egui::Pos2) -> Vec<(String, String, Rect)> {
    let of: Vec<usize> = runs.iter().enumerate().flat_map(|(k, r)| std::iter::repeat_n(k, r.s.chars().count())).collect();
    let mut out: Vec<(usize, Rect)> = Vec::new();
    let mut i = 0;
    for row in &g.rows {
        for gl in &row.glyphs {
            if let Some(&k) = of.get(i).filter(|&&k| !runs[k].href.is_empty()) {
                let b = Rect::from_x_y_ranges(at.x + row.pos.x + gl.pos.x..=at.x + row.pos.x + gl.pos.x + gl.advance_width, at.y + row.min_y()..=at.y + row.max_y());
                match out.iter_mut().find(|(o, _)| *o == k) {
                    Some((_, r)) if (r.center().y - b.center().y).abs() < 1. => *r = r.union(b),
                    Some(_) => {}
                    None => out.push((k, b)),
                }
            }
            i += 1;
        }
        i += row.ends_with_newline as usize;
    }
    out.into_iter().map(|(k, r)| (runs[k].href.clone(), runs[k].s.clone(), r)).collect()
}

// (a line of a licence's text, broken anywhere as the frame's width runs out: how many lines it takes)
fn rows_of(line: &str, per_row: usize) -> usize {
    line.chars().count().div_ceil(per_row.max(1)).max(1)
}

impl App {
    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn about_start(&mut self) {
        // (a test run counts as agreed — unless it's there to try the agreement: --agreement)
        let test = (self.o.offscreen || self.o.demo) && !std::env::args().any(|a| a == "--agreement");
        self.about.agreed = test || self.store.get(TERMS) == TERMS_VERSION;
        crate::net::agree(self.about.agreed);
        self.about.insta = !test && self.store.get(INSTA).is_empty();
        self.news_start(test);
        self.about.ticked = self.store.get(COUNTED) != "no";
        // the try that didn't get through: once more, a little after this start (offline: at the next start that isn't)
        if self.store.get(COUNTED) == "retry" {
            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(15));
                let _ = tx.send(crate::Msg::About(Msg::Retry));
                ctx.request_repaint();
            });
        }
    }

    /// Whether "Before you press play" has been agreed to (what streams waits for it).
    pub fn about_agreed(&self) -> bool {
        self.about.agreed
    }

    /// "Before you press play" due (a phone's own sheet of it: phone/pages/more/aboutpg.rs): whether Count me once is ticked.
    pub(crate) fn about_asks(&self) -> Option<bool> {
        (!self.about.agreed && self.page != Some(View::About)).then_some(self.about.ticked)
    }

    /// … what it says on top to who agreed to an earlier version of the terms: what's changed since (Legal's words).
    pub(crate) fn terms_news(&self) -> Option<String> {
        let was = self.store.get(TERMS);
        let [.., (before, ..), (now, _, news)] = ASKED;
        (!was.is_empty() && was != now).then(|| format!("{news}{}", if was < before { TERMS_MORE } else { "" }))
    }

    /// The maker's Instagram due: once, after the agreement — who had agreed before it was there sees it at the next start.
    pub(crate) fn insta_due(&self) -> bool {
        self.about.agreed && self.about.insta
    }

    /// load_song's question: must a found song's sound wait for the agreement? (Asked for once it's agreed to.)
    pub fn about_wait(&mut self) -> bool {
        self.about.waiting |= !self.about.agreed;
        !self.about.agreed
    }

    /// Whether this install has been counted (Settings' Privacy row says so).
    pub fn about_counted(&self) -> bool {
        self.store.get(COUNTED) == "1"
    }

    /// What the page shows — its section, a licence's text: one in place of another comes in as a page does (smooth.rs)
    pub(crate) fn about_shown(&self) -> (&str, Option<usize>) {
        (&self.about.tab, self.about.text)
    }

    pub fn about_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Open(section) => {
                self.act(ctx, crate::Act::Open(View::About));
                self.about.text = None;
                self.about.jump = Some(section.clone()).filter(|s| !s.is_empty() && s != "credits");
                self.about.tab = section;
            }
            Act::Link(href) => self.about_link(&href),
            Act::Tick => self.about.ticked = !self.about.ticked,
            Act::Agree => {
                self.store.set(TERMS, TERMS_VERSION);
                self.about.agreed = true;
                // (and the pictures on the screen, which waited for it)
                crate::net::agree(true);
                crate::screen::covers_back();
                #[cfg(target_os = "android")]
                crate::android::to_kotlin("covers", "");
                // (Count me once: counted if it's still ticked; unticked, remembered — so it starts unticked next time)
                if self.about.ticked {
                    self.count_once(false, false);
                } else if !self.about_counted() {
                    self.store.set(COUNTED, "no");
                }
                // the found song that waited for it: its sound asked for now
                if std::mem::take(&mut self.about.waiting) {
                    if let Some(c) = self.pl.current.clone().filter(|c| self.fs.is_none() && c.src.is_empty() && self.saved_file(c).is_none()) {
                        let at = self.clock().0;
                        self.load_song(&c, at);
                        if !self.playing {
                            self.eng.play(0, false); // (paused meanwhile: an episode starts at once)
                        }
                    }
                }
                // (and what goes with it, the songs a run before left to save, the imported lists': nobody's asked for any of
                // that till now either)
                if let Some(c) = self.pl.current.clone().filter(|_| self.resume.is_none()) {
                    self.eq_song(&c, 0.);
                    self.say_meta(&c);
                    self.island_song(&c, 0.); // (Linux: with a file's own cover, as when it started)
                }
                self.store.soon(); // (an app ended by force within half a minute asked for it once more)
                self.lyrics_agreed();
                self.saved_agreed();
                self.bridge_auto();
                let link = std::mem::take(&mut self.about.link);
                if !link.is_empty() {
                    self.link_given(ctx, &link);
                }
            }
            Act::Decline => self.act(ctx, crate::Act::Close), // (the desktop app's: the window closed)
            Act::Insta(open) => {
                (self.about.insta, self.about.pic) = (false, None);
                self.store.set(INSTA, "1");
                self.store.soon();
                if open {
                    self.web(&format!("https://www.instagram.com/{INSTA_NAME}/"));
                }
            }
            Act::News(show) => self.news_act(show),
            // (the start played again, as the app starts: About and what's open closed, home shown — its parts come in as
            // the intro goes —, the song playing on as it was)
            Act::Intro => {
                if self.page == Some(View::About) {
                    self.act(ctx, crate::Act::Back);
                }
                (self.panel, self.menu) = (None, None);
                self.act(ctx, crate::Act::Home(true));
                crate::intro::play_now();
            }
        }
    }

    // a link pressed in About's words: a section of the terms, a licence's text, or a page in the browser
    fn about_link(&mut self, href: &str) {
        if let Some(section) = href.strip_prefix('#') {
            (self.about.text, self.about.jump) = (None, Some(section.to_string()));
        } else if let Some(file) = href.strip_prefix("licenses/") {
            if let Some(i) = licenses::TEXTS.iter().position(|t| t.0 == file) {
                (self.about.text, self.page_scroll) = (Some(i), 0.);
            }
        } else if href.starts_with("https://") || href.starts_with("http://") || href.starts_with("mailto:") {
            self.web(href);
        }
    }

    // a page of the web, in the browser (never from a test: said in its log instead)
    fn web(&self, url: &str) {
        if self.o.offscreen || self.o.demo {
            return self.note(format!("about open {url}"));
        }
        #[cfg(windows)]
        unsafe {
            use windows::core::{w, HSTRING, PCWSTR};
            // (Windows' own opener, as artist.rs's open_link: no command line — cmd read a link's "%…%" as its own)
            windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
        }
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        #[cfg(target_os = "android")]
        crate::android::open(url); // (the phone opens it: android.rs)
    }

    // only NetherFlow as people install it is counted for real (the page's rule: never a run from its source or a
    // test's): a release build on the real internet counts; a test run's stand-in internet hears its count; a unit
    // test, or a build run from its source (a debug build), never counts
    fn count_goes(&self) -> bool {
        match self.o.net.as_deref() {
            None | Some("real") => cfg!(not(any(debug_assertions, test))),
            Some(_) => true,
        }
    }

    // the install counted: one bare POST, nothing about the user in it — once, never two on their way at once
    fn count_once(&mut self, said: bool, last: bool) {
        if !self.count_goes() || self.about_counted() || self.about.counting {
            return;
        }
        (self.about.counting, self.about.last) = (true, last);
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            // (the relay's answer to a count is an empty 204; anything else — its "Slow down", an error page — isn't one)
            let ok = matches!(crate::net::text(COUNT_URL, &[], Some("")), Ok(b) if b.is_empty());
            let _ = tx.send(crate::Msg::About(Msg::Counted(ok, said)));
            ctx.request_repaint();
        });
    }

    pub fn about_msg(&mut self, m: Msg) {
        match m {
            Msg::Counted(ok, said) => {
                self.about.counting = false;
                self.note(format!("about counted {ok}"));
                if ok {
                    self.store.set(COUNTED, "1");
                } else {
                    // (not through: tried once more at the next start — unless this was that try, then left; Settings' row tries again)
                    self.store.set(COUNTED, if self.about.last { "" } else { "retry" });
                    if said {
                        self.toast = Some((NOT_REACHED.into(), self.t, self.t + 6.));
                    }
                }
            }
            Msg::Retry => {
                // (offline: 'retry' kept for the next start that's online — the page's navigator.onLine)
                if self.about.agreed && crate::net::online() && self.store.get(COUNTED) == "retry" {
                    self.count_once(false, true);
                }
            }
        }
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it.
    pub fn about_song(&mut self, _t: &Track, _at: f64) {}

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn about_row(&self, label: &str) -> Option<String> {
        match label {
            "Privacy" => Some(if self.about_counted() { "Counted once" } else { "" }.into()),
            _ => None,
        }
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn about_set(&mut self, _ctx: &egui::Context, label: &str, _v: &str) -> bool {
        match label {
            // (counted already: nothing to do; else counted now — said if it can't be)
            "Privacy" if self.about_counted() => true,
            "Privacy" if !self.count_goes() => {
                self.say(FROM_SOURCE);
                true
            }
            "Privacy" => {
                self.count_once(true, false);
                true
            }
            _ => false,
        }
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    pub fn about_named(&self, name: &str, arg: &str) -> Option<Act> {
        Some(match name {
            "about" => Act::Open(arg.to_string()),
            "aboutlink" => Act::Link(arg.to_string()),
            "countbox" => Act::Tick,
            "agree" => Act::Agree,
            "decline" => Act::Decline,
            "insta" => Act::Insta(arg == "open"),
            "news" => Act::News(arg == "show"),
            "playintro" => Act::Intro,
            _ => return None,
        })
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn about_log(&self) -> Vec<String> {
        let d = docs();
        // (its sections: legal.html's top — what NetherFlow is, the date, its links — and its three, and the Credits)
        let sections = 1 + d.legal.iter().filter(|b| b.tag == "h2").count() + d.about.iter().filter(|b| b.tag == "h2").count();
        let a = &self.about;
        vec![format!(
            "   about sections {sections} | scroll {:.0} | tab {} | text {} | agreement {} | box {} | counted {} | waiting {} | insta {}",
            if self.page == Some(View::About) { self.page_scroll } else { 0. },
            if a.tab.is_empty() { "-" } else { &a.tab },
            a.text.map_or("-", |i| licenses::TEXTS[i].0),
            if a.agreed { "agreed" } else { "up" },
            if a.ticked { "on" } else { "off" },
            match self.store.get(COUNTED) {
                "" => "-",
                v => v,
            },
            a.waiting,
            if self.insta_due() { "up" } else { "-" }
        ), self.news_log()]
    }

    // the system's own face (system-ui: Segoe UI) for Legal's paragraphs, as the page has them: read from Windows' fonts
    // the first time About or the agreement is drawn, there to draw with from the next frame (till then, the app's mono)
    pub(crate) fn about_face(&mut self, ctx: &egui::Context) {
        self.about.ui = ctx.fonts(|f| f.definitions().families.contains_key(&FontFamily::Name("ui".into())));
        if self.about.ui || std::mem::replace(&mut self.about.face, true) {
            return;
        }
        let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts");
        let Ok(plain) = std::fs::read(dir.join("segoeui.ttf")) else { return };
        let bold = std::fs::read(dir.join("seguisb.ttf")).unwrap_or_else(|_| plain.clone()); // (Semibold: strong's 600)
        for (name, family, b) in [("about-segoeui", "ui", plain), ("about-seguisb", "ui-b", bold)] {
            ctx.add_font(egui::FontInsert::new(name, egui::FontData::from_owned(b), vec![egui::InsertFontFamily { family: FontFamily::Name(family.into()), priority: egui::FontPriority::Highest }]));
        }
    }

    // some runs of words laid out as a look has them, none wider than `width`
    fn galley(&self, ctx: &egui::Context, runs: &[Run], k: &Look, width: f32) -> Arc<Galley> {
        let mut job = LayoutJob { wrap: TextWrapping { max_width: width, ..Default::default() }, ..Default::default() };
        for r in runs {
            // (code: the browser's monospace, 13/16 of the words round it)
            let (face, size) = if r.code { (Face::Mono, k.size * 13. / 16.) } else { (k.face, k.size) };
            let family = match face {
                Face::Ui if self.about.ui => FontFamily::Name(if r.bold { "ui-b" } else { "ui" }.into()),
                Face::Ui | Face::Mono => FontFamily::Proportional,
                Face::SerifI => FontFamily::Name("serif-i".into()),
            };
            let linked = !r.href.is_empty();
            let col = if linked { k.link } else if r.bold { k.strong } else { k.col };
            let mut f = TextFormat { font_id: FontId::new(size, family), color: col, extra_letter_spacing: k.ls * size, line_height: Some(k.lh), ..Default::default() };
            if face == Face::Mono || face == Face::Ui && !self.about.ui {
                f.coords = VariationCoords::new([(b"wght", if r.bold { 600. } else if face == Face::Ui { 400. } else { k.w })]);
            }
            job.append(&if k.up { r.s.to_uppercase() } else { r.s.clone() }, 0., f);
        }
        ctx.fonts_mut(|f| f.layout_job(job))
    }

    // legal.html's looks, as its own CSS has them (fw: its frame's width, for h1's vw; th: a table's heading cell)
    fn legal_look(b: &Block, fw: f32, th: bool) -> Look {
        let dim = fade(L_INK, 0.62);
        match (b.tag.as_str(), b.class.as_str()) {
            ("div", _) => Look { ls: 0.14, up: true, ..look(Face::Mono, 10.5, 500., 10.5, L_A) },
            ("h1", _) => look(Face::SerifI, (0.07 * fw).clamp(38., 60.), 400., (0.07 * fw).clamp(38., 60.), L_INK),
            ("p", "meta") => look(Face::Mono, 11., 300., 17.6, dim),
            ("nav", _) => Look { ls: 0.1, up: true, ..look(Face::Mono, 11., 500., 11., L_INK) },
            ("h2", _) => look(Face::SerifI, 34., 400., 37.4, L_INK),
            ("h3", _) => Look { ls: 0.12, up: true, ..look(Face::Mono, 11., 500., 15.4, L_A) },
            ("tr", _) if th => Look { ls: 0.1, up: true, ..look(Face::Mono, 10.5, 500., 14.7, L_INK) },
            ("tr", _) => para(14.),
            _ => para(15.),
        }
    }

    // a table's columns (cw: its width): each cell's longest word and its words on one line, measured
    fn columns(&self, ctx: &egui::Context, rows: &[&Block], cw: f32) -> Vec<f32> {
        let n = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        let (mut lo, mut hi) = (vec![16f32; n], vec![16f32; n]);
        for r in rows {
            for (j, (th, runs)) in r.cells.iter().enumerate() {
                let k = Self::legal_look(r, cw, *th);
                let word = runs.iter().flat_map(|x| x.s.split(' ').map(move |w| Run { s: w.to_string(), ..x.clone() })).max_by_key(|x| x.s.chars().count());
                lo[j] = lo[j].max(word.map_or(0., |x| self.galley(ctx, &[x], &k, f32::INFINITY).size().x) + 16.);
                hi[j] = hi[j].max(self.galley(ctx, runs, &k, f32::INFINITY).size().x + 16.);
            }
        }
        share(&lo, &hi, cw)
    }

    // a block of legal.html laid out at x, `width` wide: its height and its pieces
    fn lay_block(&self, ctx: &egui::Context, b: &'static Block, x: f32, width: f32, fw: f32, cols: &[f32]) -> (f32, Vec<Piece>) {
        let k = Self::legal_look(b, fw, false);
        match b.tag.as_str() {
            "tr" => {
                // (each cell 9 and 8 inside its edges, the row as tall as its tallest, a hairline under it; on a screen
                // too narrow for its columns' longest words, as a phone's, its cells one under another, each the full
                // width, an empty one left out)
                let stack = cols.iter().sum::<f32>() > width + 0.5;
                let (mut cx, mut cy, mut hh, mut out) = (x, 0f32, 0f32, Vec::new());
                for (j, (th, runs)) in b.cells.iter().enumerate() {
                    if stack && runs.iter().all(|r| r.s.trim().is_empty()) {
                        continue;
                    }
                    let cw = if stack { width } else { cols.get(j).copied().unwrap_or(width) };
                    let k = Self::legal_look(b, fw, *th);
                    let g = self.galley(ctx, runs, &k, (cw - 16.).max(10.));
                    let gh = g.size().y + 18.;
                    out.push(Piece { at: vec2(cx + 8., cy + 9.), g, runs, up: k.up });
                    if stack {
                        cy += gh;
                        hh = cy;
                    } else {
                        hh = hh.max(gh);
                        cx += cw;
                    }
                }
                (hh + 1., out)
            }
            "nav" => {
                // (its links side by side, wrapping: 8 between rows, 18 between them; each underlined 4 below)
                let (mut cx, mut y, mut out) = (x, 0f32, Vec::new());
                for r in b.runs.iter().filter(|r| !r.href.is_empty()) {
                    let g = self.galley(ctx, std::slice::from_ref(r), &k, f32::INFINITY);
                    if cx + g.size().x > x + width && cx > x {
                        (cx, y) = (x, y + 16. + 8.);
                    }
                    let gw = g.size().x;
                    out.push(Piece { at: vec2(cx, y), g, runs: std::slice::from_ref(r), up: true });
                    cx += gw + 18.;
                }
                (y + 16., out)
            }
            "h2" => {
                // (a hairline over it, 12 above its words)
                let g = self.galley(ctx, &b.runs, &k, width);
                (13. + g.size().y, vec![Piece { at: vec2(x, 13.), g, runs: &b.runs, up: false }])
            }
            _ => {
                let g = self.galley(ctx, &b.runs, &k, width);
                (g.size().y, vec![Piece { at: vec2(x, 0.), g, runs: &b.runs, up: k.up }])
            }
        }
    }

    // legal.html in its frame, as its own CSS lays it out (main: 760 at most, in the middle, its paddings and margins),
    // scrolled by the wheel; its links pressed
    fn legal_frame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &egui::Painter, frame: Rect, acts: &mut Vec<crate::Act>) {
        let blocks: &'static [Block] = &docs().legal;
        let hair = fade(L_INK, 0.14);
        let fw = frame.width();
        let mw = (fw - 6.).min(760.); // (its own scroll bar's room beside it)
        let (cx, cw) = (frame.left() + (fw - 6. - mw) * 0.5 + 20., mw - 40.);
        let mut cols: HashMap<usize, Vec<f32>> = HashMap::new();
        let mut laid: Vec<Laid> = Vec::with_capacity(blocks.len());
        let mut boxes: Vec<(f32, f32)> = Vec::new();
        let (mut y, mut prev_mb, mut in_box, mut box_top) = (32f32, 0f32, false, 0f32);
        for (i, b) in blocks.iter().enumerate() {
            let (mt, mb) = margins(b, i.checked_sub(1).map(|j| &blocks[j]), blocks.get(i + 1));
            // (a box: its border and padding round its paragraphs, whose margins stay inside it; its own 18 outside)
            if b.boxed && !in_box {
                y += prev_mb.max(18.);
                (box_top, in_box, prev_mb) = (y, true, 0.);
                y += 15.;
            } else if !b.boxed && in_box {
                y += prev_mb + 15.;
                boxes.push((box_top, y));
                (in_box, prev_mb) = (false, 18.);
            }
            y += mt.max(prev_mb);
            let (x, width) = if b.boxed { (cx + 19., cw - 38.) } else if b.tag == "li" { (cx + 40., cw - 40.) } else { (cx, cw) };
            if b.table > 0 && !cols.contains_key(&b.table) {
                let rows: Vec<&Block> = blocks.iter().filter(|x| x.table == b.table).collect();
                cols.insert(b.table, self.columns(ctx, &rows, cw));
            }
            let (h, pieces) = self.lay_block(ctx, b, x, width, fw, cols.get(&b.table).map_or(&[][..], Vec::as_slice));
            laid.push(Laid { y, h, b, pieces });
            y += h;
            prev_mb = mb;
        }
        if in_box {
            y += prev_mb + 15.;
            boxes.push((box_top, y));
            prev_mb = 18.;
        }
        let doc_h = y + prev_mb + 80.;

        // where it's scrolled to: a section asked for (its heading at the top), the wheel's
        let most = (doc_h - frame.height()).max(0.);
        if let Some(s) = self.about.jump.take() {
            self.page_scroll = laid.iter().find(|l| l.b.tag == "h2" && l.b.id == s).map_or(0., |l| l.y);
        }
        let hover = ctx.input(|i| i.pointer.hover_pos()).filter(|at| frame.contains(*at));
        if hover.is_some() {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.page_scroll = self.page_scroll.clamp(0., most);
        let top = frame.top() - self.page_scroll;

        p.rect_filled(frame, 0., L_BG);
        for (a, b) in boxes {
            p.rect_stroke(Rect::from_min_max(pos2(cx, top + a), pos2(cx + cw, top + b)), 12., Stroke::new(1., hair), StrokeKind::Inside);
        }
        let resp = ui.interact(frame, egui::Id::unique("about-legal"), Sense::CLICK); // (a press on a link: which, by where — its links are the Tab stops)
        let mut under: Option<&'static str> = None;
        let bullet = self.galley(ctx, &[Run { s: "• ".into(), ..Default::default() }], &para(15.), f32::INFINITY);
        for (k, l) in laid.iter().enumerate() {
            let y0 = top + l.y;
            let seen = y0 <= frame.bottom() && y0 + l.h >= frame.top();
            // (its links, each a button of its own for the keys, as the page's — those out of sight too, so Tab reaches them,
            // each brought into view as it comes)
            for (j, pc) in l.pieces.iter().enumerate().filter(|(_, pc)| pc.runs.iter().any(|r| !r.href.is_empty())) {
                for (n, (href, name, lr)) in link_boxes(&pc.g, pc.runs, pos2(pc.at.x, y0 + pc.at.y)).into_iter().enumerate() {
                    let keys = ui::keys_at(ctx);
                    if ui::hit(ui, &format!("about-link-{k}-{j}-{n}"), lr.intersect(frame), &name).clicked() {
                        acts.push(crate::Act::About(Act::Link(href)));
                    }
                    if ui::keys_came(ctx, keys) {
                        self.page_scroll += ui::into_view(lr.expand(12.), frame);
                    }
                }
            }
            if !seen {
                continue;
            }
            match l.b.tag.as_str() {
                "h2" => {
                    p.hline(cx..=cx + cw, y0 + 0.5, Stroke::new(1., hair));
                }
                "tr" => {
                    p.hline(cx..=cx + cw, y0 + l.h - 0.5, Stroke::new(1., hair));
                }
                "li" => p.galley(pos2(cx + 40. - bullet.size().x, y0), bullet.clone(), L_INK),
                _ => {}
            }
            for pc in &l.pieces {
                let at = pos2(pc.at.x, y0 + pc.at.y);
                if l.b.tag == "nav" {
                    p.hline(at.x..=at.x + pc.g.size().x, at.y + 15.5, Stroke::new(1., L_A));
                }
                if let Some(hp) = hover.filter(|hp| Rect::from_min_size(at, pc.g.size()).contains(*hp)) {
                    under = under.or(link_at(&pc.g, pc.runs, pc.up, hp - at));
                }
                if l.b.tag != "nav" && pc.runs.iter().any(|r| !r.href.is_empty()) {
                    underline(p, &pc.g, pc.runs, at, L_A, 2.5);
                }
                p.galley(at, pc.g.clone(), L_INK);
            }
        }
        if let Some(href) = under {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                acts.push(crate::Act::About(Act::Link(href.to_string())));
            }
        }
        // (its own scroll bar, as legal.html's: 6 wide, the accent at 45 %)
        if most > 0. {
            let len = (frame.height() * frame.height() / doc_h).max(20.);
            p.rect_filled(Rect::from_min_size(pos2(frame.right() - 6., frame.top() + (frame.height() - len) * self.page_scroll / most), vec2(6., len)), 3., fade(L_A, 0.45));
        }
    }

    // a licence's own text in the frame, as a browser shows a text file: as it's written, a long line broken where the
    // frame's width runs out (only the lines in sight laid out)
    fn text_frame(&mut self, ctx: &egui::Context, p: &egui::Painter, frame: Rect, i: usize) {
        let k = look(Face::Mono, 11., 300., 15., L_INK);
        let width = frame.width() - 6. - 16.;
        let adv = self.galley(ctx, &[Run { s: "0".into(), ..Default::default() }], &k, f32::INFINITY).size().x;
        let per_row = ((width / adv.max(1.)).floor() as usize).max(1);
        let lines: Vec<String> = licenses::TEXTS[i].1.lines().map(|l| l.replace('\t', "        ")).collect();
        let total = 26. + lines.iter().map(|l| rows_of(l, per_row) as f32 * k.lh).sum::<f32>();
        let most = (total - frame.height()).max(0.);
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| frame.contains(at)) {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.page_scroll = self.page_scroll.clamp(0., most);
        p.rect_filled(frame, 0., L_BG);
        let mut y = frame.top() + 13. - self.page_scroll;
        for line in lines {
            let h = rows_of(&line, per_row) as f32 * k.lh;
            if y + h >= frame.top() && y <= frame.bottom() {
                let mut job = LayoutJob::single_section(line, TextFormat { font_id: FontId::new(k.size, FontFamily::Proportional), color: L_INK, line_height: Some(k.lh), coords: VariationCoords::new([(b"wght", k.w)]), ..Default::default() });
                job.wrap = TextWrapping { max_width: width, break_anywhere: true, ..Default::default() };
                p.galley(pos2(frame.left() + 8., y), ctx.fonts_mut(|f| f.layout_job(job)), L_INK);
            }
            y += h;
        }
        if most > 0. {
            let len = (frame.height() * frame.height() / total).max(20.);
            p.rect_filled(Rect::from_min_size(pos2(frame.right() - 6., frame.top() + (frame.height() - len) * self.page_scroll / most), vec2(6., len)), 3., fade(L_A, 0.45));
        }
    }

    // the Credits pane (about.html's #creditsPane, to its CSS): who made NetherFlow, who tested it
    fn credits(&mut self, c: &Cx, p: &egui::Painter, area: Rect) {
        let (ctx, th, w) = (c.ctx.clone(), c.th, c.w);
        let blocks: &'static [Block] = &docs().about;
        let from = blocks.iter().position(|b| b.tag == "h2").unwrap_or(blocks.len());
        // (a wide window: two columns side by side, so the page's width is used, not one column by an empty half)
        let gap = 48.;
        let two = area.width() >= 900.;
        let width = if two { (area.width() - gap) / 2. } else { area.width().min(720.) };
        let note_w = width.min(60. * txt("0", 11., Fam::Mono, th.ink).ls(0.).width(p)); // (60ch)
        let (f1, f2) = ((0.06 * w).clamp(40., 72.), (0.034 * w).clamp(26., 40.));
        // each block's words laid out, with the margins above and below it; a name's small tag (a <small> in its li) apart
        let laid: Vec<(f32, f32, Arc<Galley>, Option<Arc<Galley>>)> = blocks[from..]
            .iter()
            .enumerate()
            .map(|(k, b)| {
                let tag: String = b.runs.iter().filter(|r| b.tag == "li" && r.tag == "small").map(|r| r.s.as_str()).collect();
                let s = if tag.is_empty() { b.text() } else { b.runs.iter().filter(|r| r.tag != "small").map(|r| r.s.as_str()).collect::<String>().trim_end().to_string() };
                let small = (!tag.is_empty()).then(|| lbl(tag.trim(), th.a).ls(0.14).galley(p));
                let prev_li = k > 0 && blocks[from + k - 1].tag == "li";
                let (t, mt, mb) = match (b.tag.as_str(), b.class.as_str()) {
                    ("h2", _) => (txt(&s, f1, Fam::SerifI, th.ink).lh(f1), 0., 22.),
                    ("p", "lbl") => (lbl(&s, th.a).ls(0.14).lh(16.8), 26., 8.),
                    ("p", "cr-note") => (txt(&s, 11., Fam::Mono, th.ink(0.7)).lh(16.5), 10., 0.),
                    ("li", _) => (txt(&s, f2, Fam::Poster, th.ink).ls(0.01).lh(1.15 * f2), if prev_li { 6. } else { 0. }, 0.),
                    _ => (txt(&s, f2, Fam::Poster, th.ink).ls(0.01).lh(1.15 * f2), 0., 0.),
                };
                (mt, mb, t.wrap(if b.class == "cr-note" { note_w } else { width }).galley(p), small)
            })
            .collect();
        // each block's top (one column, from the pane's top), and where the words end
        let (mut tops, mut y, mut prev) = (Vec::with_capacity(laid.len()), 8f32, 0f32); // (its padding above)
        for (mt, mb, g, _) in &laid {
            y += mt.max(prev);
            tops.push(y);
            y += g.size().y;
            prev = *mb;
        }
        // two columns: the second starts at a label (the one that evens the columns best), level with the first label
        let lbls: Vec<usize> = (0..laid.len()).filter(|&k| blocks[from + k].class == "lbl").collect();
        let split = (two && lbls.len() > 1)
            .then(|| {
                let first = tops[lbls[0]];
                let end = |s: usize| tops[s - 1] + laid[s - 1].2.size().y;
                lbls[1..].iter().copied().min_by(|&a, &b| end(a).max(y - tops[a] + first).total_cmp(&end(b).max(y - tops[b] + first)))
            })
            .flatten();
        let (shift, bottom) = match split {
            Some(s) => (tops[lbls[0]] - tops[s], (tops[s - 1] + laid[s - 1].2.size().y).max(y - tops[s] + tops[lbls[0]])),
            None => (0., y),
        };
        let content = bottom + 40.; // (and its padding below)
        let most = (content - area.height()).max(0.);
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| area.contains(at)) {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.page_scroll = self.page_scroll.clamp(0., most);
        let pc = p.with_clip_rect(area.intersect(p.clip_rect()));
        for (k, (_, _, g, small)) in laid.into_iter().enumerate() {
            let (x, dy) = if split.is_some_and(|s| k >= s) { (area.left() + width + gap, shift) } else { (area.left(), 0.) };
            let y = area.top() - self.page_scroll + tops[k] + dy;
            let (gw, gh) = (g.size().x, g.size().y);
            pc.galley(pos2(x, y), g, th.ink);
            // (the tag: small capitals in a thin line round them, just after the name, on the middle of its letters)
            if let Some(sg) = small {
                let at = pos2(x + gw + 16., y + (gh - sg.size().y) / 2.);
                pc.rect_stroke(Rect::from_min_size(at - vec2(7., 4.), sg.size() + vec2(14., 8.)), 4., Stroke::new(1., fade(th.a, 0.6)), StrokeKind::Inside);
                pc.galley(at, sg, th.a);
            }
        }
        if most > 0. {
            let track = area.height() - 28.;
            let len = (track * area.height() / content).max(24.);
            let right = if split.is_some() { area.right() } else { area.left() + width };
            p.rect_filled(Rect::from_min_size(pos2(right - 7., area.top() + 14. + (track - len) * self.page_scroll / most), vec2(4., len)), 2., fade(th.a, 0.45));
        }
    }

    /// Its page (View::About), over the whole window (as find.rs draws Search's).
    pub fn about_page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>, _room: &mut u32) {
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        let _k = crate::q::AsIs::new();
        self.about_face(&ctx);
        let dialog: &'static [Block] = &docs().about;
        // the page's own colour over everything
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        if !crate::themes::look::slab(&p, &th, c.s, 0., 1.) {
            p.rect_filled(c.s, 0., th.bg);
        }

        // ---------- the top line: Back (esc), and whose it is ----------
        let top = dialog.iter().find(|b| b.class.contains("s-top"));
        let word = |tag: &str| top.and_then(|b| b.runs.iter().find(|r| r.tag == tag)).map_or("", |r| r.s.as_str());
        let back = link(ui, &p, "about-back", pos2(pad, 36.4), word("button"), th.ink);
        let esc = lbl(word("kbd"), th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(&p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(&p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(crate::Act::Back);
        }
        let whose = if self.qn.is_empty() { word("span").to_string() } else { word("span").replacen("NetherFlow", &format!("{} (NetherFlow)", self.qn), 1) };
        crate::ui::kind(&p, lbl(&whose, th.ink(0.5)), w, c.h, pad, self.full_k);

        // ---------- the tabs: Terms of Use, Privacy, Licenses, Credits (the one open in the accent, underlined) ----------
        let mut x = pad;
        for r in dialog.iter().find(|b| b.tag == "nav").map_or(&[][..], |b| &b.runs[..]) {
            let id = r.href.trim_start_matches('#').trim_end_matches("Tab");
            let on = self.about.tab == id;
            let t = lbl(&r.s, if on { th.a } else { th.ink });
            let tw = t.width(&p);
            if ui::hit(ui, &format!("about-tab-{id}"), Rect::from_min_size(pos2(x, 64.8), vec2(tw, 29.8)), &r.s).clicked() {
                acts.push(open(id));
            }
            t.paint(&p, pos2(x, 64.8 + 14.4), Align2::LEFT_CENTER);
            if on {
                p.hline(x..=x + tw, 64.8 + 29.3, Stroke::new(1., th.a));
            }
            x += t.css_width(&p) + 22.; // (its width as the page's: the spacing after its last letter too)
        }
        // (and at the tabs' far end, the start played again — the intro, home coming in after it: intro.rs)
        let words = "Play the intro";
        let below = if ui::phone(w, h) { 34. } else { 0. }; // (a phone: on a line of its own under the tabs — beside them, it ran over them)
        let iw = lbl(words, th.ink).css_width(&p);
        if link(ui, &p, "about-intro", pos2(w - pad - iw, 64.8 + 14.4 + below), words, th.ink(0.7)).clicked() {
            acts.push(crate::Act::About(Act::Intro));
        }

        // ---------- what's open: the terms (or a licence's text) in their frame, or the Credits ----------
        let area = Rect::from_min_max(pos2(pad, 108.6 + below), pos2(w - pad, h));
        if self.about.tab == "credits" {
            return self.credits(c, &p, area);
        }
        p.hline(area.x_range(), area.top() + 0.5, Stroke::new(1., th.hair()));
        let frame = Rect::from_min_max(pos2(area.left(), area.top() + 1.), area.max);
        let pf = p.with_clip_rect(frame.intersect(p.clip_rect()));
        match self.about.text {
            Some(i) => self.text_frame(&ctx, &pf, frame, i),
            None => self.legal_frame(ui, &ctx, &pf, frame, acts),
        }
    }

    /// After "Before you press play", in a box as its own: the maker's Instagram, once (insta_due).
    pub fn insta_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        if !self.insta_due() {
            return;
        }
        let (ctx, th, w, h, p) = (c.ctx.clone(), c.th, c.w, c.h, c.p.clone());
        let _k = crate::q::AsIs::new();
        self.about_face(&ctx);
        let ui = &mut self.kbd_modal(ui, "insta");
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("insta-behind"), Sense::CLICK | Sense::DRAG);
        let (dw, across) = ((w - 32.).min(560.), 104.);
        let iw = dw - 58.;
        let fs = (0.05 * w).clamp(32., 46.);
        let kick = lbl("Instagram", th.a).lh(16.8).galley(&p);
        let name = txt(INSTA_NAME, fs, Fam::SerifI, th.ink).lh(fs).wrap((iw - across - 24.).max(80.)).galley(&p);
        let line = self.galley(&ctx, &[Run { s: INSTA_SAY.into(), ..Default::default() }], &look(Face::Ui, 14., 400., 23.8, th.ink(0.76)), iw);
        let r = Rect::from_center_size(pos2(w, h) * 0.5, vec2(dw, 58. + kick.size().y + 16. + across + 18. + line.size().y + 22. + 38.8));
        shadow(&p, r, 22., 40., 120., 0.7);
        p.rect_filled(r, 22., th.bg);
        p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        let (x, mut y) = (r.left() + 29., r.top() + 29.);
        let gh = kick.size().y;
        p.galley(pos2(x, y), kick, th.a);
        y += gh + 16.;
        // the picture, round, a line in the mood's colour about it, the name beside it
        let px = ((across - 10.) * ctx.pixels_per_point()).round().max(1.) as u32;
        let pic = self.about.pic.get_or_insert_with(|| {
            let im = crate::edges::pictures::decode(INSTA_PIC).map_or_else(Default::default, |im| im.resize_exact(px, px, image::imageops::FilterType::Lanczos3).to_rgba8());
            ctx.load_texture("instagram", egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im), Default::default())
        });
        let f = Rect::from_min_size(pos2(x, y), vec2(across, across));
        p.add(egui::epaint::RectShape::filled(f.shrink(5.), across, Color32::WHITE).with_texture(pic.id(), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))));
        p.circle_stroke(f.center(), across * 0.5 - 0.75, Stroke::new(1.5, th.a));
        let at = pos2(f.right() + 24., f.center().y - name.size().y * 0.5);
        ui::heading(ui, "insta-name", Rect::from_min_size(at, name.size()), INSTA_NAME);
        p.galley(at, name, th.ink);
        y += across + 18.;
        let gh = line.size().y;
        p.galley(pos2(x, y), line, th.ink);
        y += gh + 22.;
        let words = "Open Instagram";
        let okw = lbl(words, th.bg).w(500.).css_width(&p) + 40.;
        let okr = Rect::from_min_size(pos2(r.right() - 29. - okw, y), vec2(okw, 38.8));
        let on = link(ui, &p, "insta-on", pos2(okr.left() - 24. - lbl("Continue", th.ink).width(&p), okr.center().y), "Continue", th.ink);
        let okh = ui::hit(ui, "insta-open", okr, words);
        crate::pages::pill(&p, &th, okr, words);
        if okh.clicked() {
            acts.push(crate::Act::About(Act::Insta(true)));
        } else if on.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            acts.push(crate::Act::About(Act::Insta(false)));
        }
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)))); // (no one's behind it)
    }

    /// Drawn last, over everything: "Before you press play" where it is due (nothing otherwise).
    pub fn about_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        // (agreed to; or About opened from it, over it)
        if self.about.agreed || self.page == Some(View::About) {
            return;
        }
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        let _k = crate::q::AsIs::new();
        self.about_face(&ctx);
        let p = c.p.clone();
        // (the page's modal dialog: nothing behind it takes a press, the keys or a Tab — they're its own, its heading
        // first; Esc doesn't count as agreeing)
        let ui = &mut self.kbd_modal(ui, "agree");
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("agree-behind"), Sense::CLICK | Sense::DRAG);
        let pd = p.clone(); // (it comes in as one layer: smooth.rs)

        let blocks: &'static [Block] = &docs().consent;
        let find = |tag: &str, n: usize| blocks.iter().filter(|b| b.tag == tag && !b.hidden).nth(n);
        let counted = self.about_counted();
        let dw = (w - 32.).min(560.);
        let iw = dw - 58.; // (inside its padding, 28, and border)
        let fs = (0.05 * w).clamp(32., 46.);
        let kick = lbl(&find("div", 0).map_or(String::new(), Block::text), th.a).lh(16.8).wrap(iw).galley(&p);
        let head = txt(&find("h2", 0).map_or(String::new(), Block::text), fs, Fam::SerifI, th.ink).lh(fs).wrap(iw).galley(&p);
        let say = Look { strong: th.ink, link: th.a, ..look(Face::Ui, 14., 400., 23.8, th.ink(0.76)) };
        // (the first paragraph's last words: how the install is counted — or that it has been)
        let p1: Vec<Run> = find("p", 0).map_or(Vec::new(), |b| b.runs.iter().map(|r| if r.id == "countSay" && counted { Run { s: COUNTED_SAY.into(), ..r.clone() } } else { r.clone() }).collect());
        let p2: &'static [Run] = find("p", 1).map_or(&[], |b| &b.runs[..]);
        let (g1, g2) = (self.galley(&ctx, &p1, &say, iw), self.galley(&ctx, p2, &say, iw));
        let g0 = self.terms_news().map(|s| self.galley(&ctx, &[Run { s, bold: true, ..Default::default() }], &say, iw));
        let label = find("label", 0).map_or(String::new(), Block::text);
        let tick = self.galley(&ctx, &[Run { s: label.clone(), bold: true, ..Default::default() }], &Look { strong: th.ink(0.76), ..look(Face::Ui, 13., 400., 20.8, th.ink(0.76)) }, iw - 28.);
        let box_h = if counted { 0. } else { tick.size().y.max(19.) + 12. };
        let content = kick.size().y + 10. + head.size().y + 14. + g0.as_ref().map_or(0., |g| g.size().y + 12.) + g1.size().y + 12. + g2.size().y + box_h + 22. + 38.8;
        // (a dialog's own most: the window less 2em and 6 — past that, it scrolls)
        let dh = (content + 58.).min(h - 38.);
        let r = Rect::from_min_size(pos2((w - dw) * 0.5, (h - dh) * 0.5), vec2(dw, dh));
        let most = (content + 58. - dh).max(0.);
        // (too short for it: its buttons kept at its foot, where they are when it fits, and the words above them scroll
        // — 22 over the buttons, as when it fits)
        let foot = r.bottom() - 29. - 38.8;
        let view = if most > 0. { Rect::from_min_max(r.min, pos2(r.right(), foot - 22.)) } else { r };
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| r.contains(at)) {
            self.about.scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        self.about.scroll = self.about.scroll.clamp(0., most);

        shadow(&pd, r, 22., 40., 120., 0.7);
        pd.rect_filled(r, 22., th.bg);
        pd.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        let resp = ui.interact(r, egui::Id::unique("agree-box"), Sense::CLICK);
        let pc = pd.with_clip_rect(r.shrink(1.));
        let pt = pd.with_clip_rect(r.shrink(1.).intersect(view)); // (its words)
        let x = r.left() + 29.;
        let mut y = r.top() + 29. - self.about.scroll;
        let inner = r.shrink(14.).intersect(view);
        let mut to_view = 0.; // (a control the keys came to, out of sight in it: the box scrolled to it)
        let gh = kick.size().y;
        pt.galley(pos2(x, y), kick, th.a);
        y += gh + 10.;
        let gh = head.size().y;
        // (its heading, as the page's: what has the keys as it opens)
        ui::heading(ui, "agree-head", Rect::from_min_size(pos2(x, y), head.size()).intersect(view), head.text());
        pt.galley(pos2(x, y), head, th.ink);
        y += gh + 14.;
        if let Some(g) = g0 {
            let gh = g.size().y;
            pt.galley(pos2(x, y), g, th.ink);
            y += gh + 12.;
        }
        // its two paragraphs, the second's links opening About (over it) at the terms or the privacy policy — each a
        // button of its own for the keys (the page's .inline-link), the pointer's found by the letter under it
        let hover = ctx.input(|i| i.pointer.hover_pos()).filter(|at| view.contains(*at));
        let mut under: Option<String> = None;
        for (g, runs) in [(g1, &p1[..]), (g2, p2)] {
            let at = pos2(x, y);
            if let Some(hp) = hover.filter(|hp| Rect::from_min_size(at, g.size()).contains(*hp)) {
                under = under.or(link_at(&g, runs, false, hp - at).map(str::to_string));
            }
            for (href, name, lr) in link_boxes(&g, runs, at) {
                let lh = ui::hit(ui, &format!("agree-{href}"), lr.intersect(view), &name);
                if lh.gained_focus() {
                    to_view = ui::into_view(lr, inner);
                }
                if lh.clicked() {
                    acts.push(open(href.trim_start_matches('#')));
                }
            }
            underline(&pt, &g, runs, at, th.a, 3.5); // (text-underline-offset: 3px)
            y += g.size().y + 12.;
            pt.galley(at, g, th.ink);
        }
        if let Some(href) = under {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                acts.push(open(href.trim_start_matches('#')));
            }
        }
        // Count me once (gone once counted): the box beside its words, the whole of it to press
        if !counted {
            let lh = tick.size().y.max(19.);
            let cr = Rect::from_min_size(pos2(x, y), vec2(28. + tick.size().x, lh));
            let ch = ui::hit(ui, "agree-count", cr.intersect(view), &label);
            if ch.gained_focus() {
                to_view = ui::into_view(cr, inner);
            }
            if ch.clicked() {
                acts.push(crate::Act::About(Act::Tick));
            }
            let b = Rect::from_min_size(pos2(x, y + 2.), vec2(17., 17.));
            if self.about.ticked {
                // (accent-color: the box in the accent, its tick white on a dark one and black on a light one)
                let light = th.a.r() as f32 * 0.299 + th.a.g() as f32 * 0.587 + th.a.b() as f32 * 0.114 > 150.;
                pt.rect_filled(b, 3., th.a);
                pt.line(vec![b.min + vec2(4., 8.8), b.min + vec2(7.2, 12.), b.min + vec2(13., 5.2)], Stroke::new(2., if light { Color32::BLACK } else { Color32::WHITE }));
            } else {
                pt.rect_filled(b, 3., th.ink(0.08));
                pt.rect_stroke(b, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            }
            pt.galley(pos2(x + 28., y), tick, th.ink);
            y += lh + 12.;
        }
        y += 22. - 12.;
        // its buttons, at the right: Decline, Agree & continue
        let buttons = find("div", 1);
        let words = |id: &str| buttons.and_then(|b| b.runs.iter().find(|x| x.href == id)).map_or("", |x| x.s.as_str());
        let ok = lbl(words("#agree"), th.bg).w(500.);
        let okw = ok.css_width(&p) + 40.;
        let okr = Rect::from_min_size(pos2(r.right() - 29. - okw, if most > 0. { foot } else { y }), vec2(okw, 38.8));
        // (Decline made first: Tab goes to it, then Agree & continue, as the page's)
        let no = link(ui, &pc, "agree-decline", pos2(okr.left() - 24. - lbl(words("#decline"), th.ink).width(&p), okr.center().y), words("#decline"), th.ink);
        let okh = ui::hit(ui, "agree-ok", okr.intersect(r), words("#agree"));
        crate::pages::pill(&pc, &th, okr, words("#agree"));
        self.about.scroll += to_view;
        if okh.clicked() {
            acts.push(crate::Act::About(Act::Agree));
        } else if no.clicked() {
            acts.push(crate::Act::About(Act::Decline));
        }
        // (and what's left of the keys is no one's behind it: the app's own, Space and the letters, don't come through)
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        if most > 0. {
            let track = view.height() - 28.;
            let len = (track * view.height() / (view.height() + most)).max(24.);
            pd.rect_filled(Rect::from_min_size(pos2(r.right() - 7., r.top() + 14. + (track - len) * self.about.scroll / most), vec2(4., len)), 2., fade(th.a, 0.45));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a print of what's agreed to: the agreement's words, the Terms of Use's and the Privacy Policy's — not the line that
    // dates them, nor the date at the policy's end, nor the list of licences after it
    fn print(legal: &str) -> String {
        let (agree, legal) = (html::read(CONSENT), html::read(legal));
        let own = legal.iter().take_while(|b| b.tag != "h2" || b.id != "licenses").filter(|b| b.class != "meta");
        let mut all = String::new();
        for b in agree.iter().chain(own) {
            let s: String = b.runs.iter().chain(b.cells.iter().flat_map(|c| &c.1)).map(|r| r.s.as_str()).collect();
            all += s.split_once("Effective date: ").map_or(&s[..], |s| s.0).trim();
            all.push('\n');
        }
        ring::digest::digest(&ring::digest::SHA256, all.as_bytes()).as_ref()[..8].iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn the_terms_are_asked_for_again_when_their_words_change_and_only_then() {
        if let Ok(f) = std::env::var("NETHERFLOW_TERMS") {
            let was = print(&std::fs::read_to_string(&f).unwrap()); // (another legal.html, the last release's: one of these)
            assert!(ASKED.iter().any(|a| a.1 == was), "{f}: {was}");
        }
        assert_eq!(ASKED[ASKED.len() - 1].1, print(LEGAL), "the terms' words changed: a line more in ASKED, its day in terms.js and legal.html");
        // (a day, words and a line of what changed of its own, each)
        assert!(ASKED.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 != w[1].1 && w[0].2 != w[1].2 && w[1].2.len() > 40));
        let of = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        let day: Vec<usize> = TERMS_VERSION.split('-').map(|n| n.parse().unwrap()).collect();
        let day = format!("{} {} {}", day[2], of[day[1] - 1], day[0]);
        assert!(LEGAL.contains(&format!("Effective {day} ·")) && LEGAL.contains(&format!("Effective date: {day}.")), "legal.html is of {day}");
    }

    #[test]
    fn legals_words_are_the_pages() {
        // (the keys written here are the page's own: count.js and terms.js are index.html's, copied unchanged; the count's
        // lines are the app's own short ones since 22 Dec, at the user's word)
        let (count, terms) = (include_str!("../assets/about/count.js"), include_str!("../assets/about/terms.js"));
        for s in [COUNT_URL, COUNTED, "'Counted once'", "'Count me once'"] {
            assert!(count.contains(s) || count.contains(&s.replace('\'', "\\'")), "count.js has: {s}");
        }
        assert!(terms.contains(&format!("TERMS = '{TERMS}', TERMS_VERSION = '{TERMS_VERSION}'")));
        // legal.html: its three sections, its box, its two tables; every licence it links to is built in
        let d = docs();
        let ids: Vec<&str> = d.legal.iter().filter(|b| b.tag == "h2").map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["terms", "privacy", "licenses"]);
        assert_eq!(d.legal.iter().filter(|b| b.boxed).count(), 1);
        assert_eq!(d.legal.iter().map(|b| b.table).max(), Some(2));
        let links: Vec<&str> = d.legal.iter().flat_map(|b| b.runs.iter().chain(b.cells.iter().flat_map(|c| &c.1))).map(|r| r.href.as_str()).filter(|h| h.starts_with("licenses/")).collect();
        assert!(links.len() > 100, "{} licence links", links.len());
        for l in links {
            assert!(licenses::TEXTS.iter().any(|t| format!("licenses/{}", t.0) == l), "{l} is built in");
        }
        // the agreement: its kicker, heading, two paragraphs (the first ends in countSay), the hidden one, the box, the buttons
        let c: Vec<(&str, bool)> = d.consent.iter().map(|b| (b.tag.as_str(), b.hidden)).collect();
        assert_eq!(c, [("div", false), ("h2", false), ("p", false), ("p", false), ("p", true), ("label", false), ("div", false)]);
        assert_eq!(d.consent[2].runs.last().map(|r| r.id.as_str()), Some("countSay"));
        assert_eq!(d.consent[3].runs.iter().filter(|r| !r.href.is_empty()).map(|r| r.href.as_str()).collect::<Vec<_>>(), ["#terms", "#privacy"]);
        // About: its top line, its tabs, and the three testers in Credits
        let top = d.about.iter().find(|b| b.class.contains("s-top")).map(|b| b.runs.iter().map(|r| (r.tag.as_str(), r.s.as_str())).collect::<Vec<_>>());
        assert_eq!(top, Some(vec![("button", "← Back"), ("kbd", "esc"), ("span", "NetherFlow · by Volodya.rua")]));
        let tabs: Vec<&str> = d.about.iter().find(|b| b.tag == "nav").map_or(Vec::new(), |b| b.runs.iter().map(|r| r.href.as_str()).collect());
        assert_eq!(tabs, ["#terms", "#privacy", "#licenses", "#creditsTab"]);
        assert_eq!(d.about.iter().filter(|b| b.tag == "li").map(Block::text).collect::<Vec<_>>(), ["richxoxo", "unknown_brain_07", "ready2.play", "atharvvv.dev", "richxoxo", "Sid PVT"]);
        // (made by, then the co-dev under it — the user's word, 15 Dec; the name as written, never in capitals)
        assert_eq!(d.about.iter().filter(|b| b.class == "cr-name").map(Block::text).collect::<Vec<_>>(), ["Volodya.rua", "richxoxo"]);
    }

    #[test]
    fn a_tables_columns_and_a_long_lines_rows() {
        // (room for every word on one line: what's over shared as each asks; too little: each its longest word, then the
        // rest shared by how much more each would take)
        assert_eq!(share(&[20., 20.], &[100., 300.], 800.), vec![200., 600.]);
        assert_eq!(share(&[100., 50.], &[200., 1000.], 100.), vec![100., 50.]);
        let w = share(&[100., 50.], &[200., 450.], 350.);
        assert!((w[0] - 140.).abs() < 0.01 && (w[1] - 210.).abs() < 0.01, "{w:?}");
        assert_eq!((rows_of("", 80), rows_of("abc", 80), rows_of(&"x".repeat(161), 80)), (1, 1, 3));
        let (p, li) = (Block { tag: "p".into(), ..Default::default() }, Block { tag: "li".into(), list: 2, ..Default::default() });
        assert_eq!((margins(&li, Some(&p), Some(&li)), margins(&li, Some(&li), Some(&p))), ((15., 0.), (0., 15.)));
    }
}
