// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Search (the page's #search dialog and its showResults, to its own measurements): a line to go back by, the box — as
// big as a poster till something's typed — a line that says how it's going, and what was found, laid out as the big
// music apps do: what to show (All, Songs, Artists, Albums); in All, the top result beside the first four songs, then
// what's in the library, the artists, the albums, the songs on (to the 16th), then YouTube Music's and YouTube's.
// Nothing typed: the searches songs were lately played from, and what was played lately.
use crate::model::Track;
use crate::pages::{field_look, link, shadow};
use crate::screen::{cover, cover_at, Cx};
use crate::search::{self, Album, Artist, Results, Top};
use crate::ui::{self, fade, lbl, txt, Fam, Th};
use crate::{icons, Act, App, Menu, Msg};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Stroke, StrokeKind};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Weak};

pub const KINDS: [&str; 4] = ["All", "Songs", "Artists", "Albums"];

pub struct Finder {
    /// What the box holds, when it last changed, and what the last search was sent for (the box can be ahead of it).
    pub q: String,
    pub typed_at: f64,
    pub sent: String,
    /// (when the last search was sent: the log says how long its answers took)
    pub began: f64,
    /// Which search is the newest: an older one stops asking, and its answers are dropped.
    pub live: Arc<AtomicU64>,
    /// The newest search's words may still be being typed: artists and albums aren't asked for yet (search.rs: settle).
    hold: Arc<AtomicBool>,
    /// (Enter pressed: what it searches isn't still being typed)
    entered: bool,
    pub stat: String,
    pub res: Option<Results>,
    pub filter: &'static str,
    /// Just opened: the box takes the keys.
    pub focus: bool,
    /// The search the song playing was picked from (the player says so, and opens it again).
    pub picked: String,
    /// How many times results came: for new words they come in afresh; more of the same search's, only what wasn't there
    /// comes in, and what moves glides to its new place (laid).
    pub shown: u64,
    laid: Laid,
    /// The store's songs that were (or could have been) shown by their YouTube Music upload before the store's answer was
    /// in, and that upload's id: the same row, and its picture till the store's is in.
    pub(crate) stand_in: HashMap<String, String>,
    /// The library as the last search read it: there while the keeper holds it.
    lib: Weak<search::Lib>,
    keeper: Option<mpsc::Sender<Arc<search::Lib>>>,
    /// The empty page's lists (liked, recent searches, played lately), copied only when they change.
    hist: Arc<(Vec<Track>, Vec<String>, Vec<Track>)>,
}

// one part of what's laid out: where it glides from and to (from the list's top) and since when, when it came, and the
// pass it was last laid out in
struct Part {
    from: f32,
    to: f32,
    since: f64,
    came: f64,
    pass: u64,
}
impl Part {
    fn at(&self, now: f64) -> f32 {
        self.from + (self.to - self.from) * crate::island::bez((0.22, 1., 0.36, 1.), (((now - self.since) / 0.5) as f32).clamp(0., 1.))
    }
}
// what's laid out: for which words, since when, and each of its parts
#[derive(Default)]
struct Laid {
    sig: u64,
    shown: u64,
    came: f64,
    pass: u64,
    parts: HashMap<String, Part>,
}
impl Laid {
    /// The results as they are this frame: afresh when the words, the kind shown or the page's opening are others.
    fn frame(&mut self, sig: u64, shown: u64, now: f64, opened: f64, pass: u64) {
        if self.sig != sig || opened > self.came {
            (self.sig, self.came) = (sig, if self.sig == 0 || opened > self.came { opened } else { now });
            self.parts.clear();
        } else if self.shown != shown {
            self.came = now;
        }
        (self.shown, self.pass) = (shown, pass);
    }
    /// A part whose place is `to` now: where it's drawn, and when it came. (It glides there when more results moved it;
    /// moved by anything else — the window's size —, it's there at once.)
    fn place(&mut self, ctx: &egui::Context, key: String, to: f32, now: f64) -> (f32, f64) {
        let (came, pass) = (self.came, self.pass);
        let p = self.parts.entry(key).or_insert(Part { from: to, to, since: 0., came, pass: 0 });
        if std::mem::replace(&mut p.pass, pass) == pass {
            return (to, p.came); // (one there twice: only the first glides)
        }
        if p.to != to {
            (p.from, p.since) = if now <= came && crate::cursor::motion() { (p.at(now), now) } else { (to, 0.) };
            p.to = to;
        }
        if now - p.since < 0.5 {
            ctx.request_repaint();
        }
        (p.at(now), p.came)
    }
    /// The name a song's part has in `list`: its own, or that of the upload it was shown by till now.
    fn named(&self, list: &str, id: &str, other: Option<&String>) -> String {
        let own = format!("{list} {id}");
        other.map(|o| format!("{list} {o}")).filter(|o| !self.parts.contains_key(&own) && self.parts.get(o).is_some_and(|p| p.pass != self.pass)).unwrap_or(own)
    }
}

// holds the last search's copy of the library for the next one, and lets it go after a minute with no search (its
// memory back); it sleeps otherwise
fn keeper() -> mpsc::Sender<Arc<search::Lib>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(mut _held) = rx.recv() {
            while let Ok(l) = rx.recv_timeout(std::time::Duration::from_secs(60)) {
                _held = l;
            }
        }
    });
    tx
}

impl Default for Finder {
    fn default() -> Self {
        Self { q: String::new(), typed_at: 0., sent: String::new(), began: 0., live: Default::default(), hold: Default::default(), entered: false, laid: Default::default(), stand_in: Default::default(), stat: String::new(), res: None, filter: "All", focus: false, picked: String::new(), shown: 0, lib: Weak::new(), keeper: None, hist: Default::default() }
    }
}

// what the results are made of, top to bottom
enum Block<'a> {
    Kinds(Vec<&'static str>),
    Hero(Option<&'a Top>, &'a [Track], &'static str),
    Head(String, Option<(String, Act)>),
    Rows(&'a [Track], usize, &'static str),
    Artists(&'a [Artist], bool),
    Albums(&'a [Album], bool),
    More(String, Act),
    Terms(&'a [String]),
    Liked(&'a [Track]),
    Link(&'static str, &'static str, Act),
    Live(Vec<serde_json::Value>, String), // (the artist typed: their live concerts, and the words typed)
    Radio(Vec<serde_json::Value>, String), // (the stations named by the words typed, and the words: stations.rs)
}

// a round-ended chip (the page's .chip): its box back, and whether it was pressed
#[allow(clippy::too_many_arguments)]
pub(crate) fn chip(ui: &mut egui::Ui, p: &egui::Painter, th: &Th, clip: Rect, id: &str, at: egui::Pos2, words: &str, size: f32, pad: (f32, f32), on: bool) -> (Rect, bool) {
    let t = txt(words, size, Fam::SerifI, th.ink);
    let r = Rect::from_min_size(at, vec2(t.width(p) + 2. * pad.0 + 2., size + 2. * pad.1 + 2.));
    if !r.intersects(clip) {
        return (r, false);
    }
    let hr = ui::hit(ui, id, r.intersect(clip), words);
    let over = ui.ctx().animate_bool_with_time_and_easing(egui::Id::unique((id, "h")), hr.hovered() || hr.has_focus(), crate::cursor::secs(0.2), crate::pages::ease);
    let ink = crate::themes::look::bead(p, th, r, on, over, true).unwrap_or_else(|| {
        if on {
            p.rect_filled(r, crate::themes::look::ends(r), th.a);
        }
        p.rect_stroke(r, crate::themes::look::ends(r), Stroke::new(1., if on { th.a } else { ui::mix(th.hair(), th.a, over) }), StrokeKind::Inside);
        if on { th.bg } else { ui::mix(th.ink, th.a, over) }
    });
    txt(words, size, Fam::SerifI, ink).line(p, pos2(at.x + 1. + pad.0, at.y + 1. + pad.1), size); // (its line as tall as its size, the page's 1: the letters where the page's are)
    (r, hr.clicked())
}

impl App {
    /// A search begun, for what the box holds now: the one before it stops, and what it finds comes back as messages.
    pub fn find_now(&mut self, ctx: &egui::Context, term: &str) {
        // (a link pasted in: nothing is searched for — a single song's plays at once, the box emptied and Search closed,
        // and a Listen together session's is joined at once; any other: what it is, and the pill that opens it (bridge.rs),
        // as the page has them — Spotify's short link read first: a song's plays at once too)
        let link = crate::bridge::link_words(term).filter(|_| !crate::bridge::own_song(term));
        if link.is_none() && self.bridge_link(ctx, term.trim()) {
            return;
        }
        let f = &mut self.finder;
        // (typed this moment — the box's own search a pause after a letter, a phone's as it's typed —, not Enter, not
        // words pressed elsewhere)
        let since = self.t - f.typed_at;
        let typing = !std::mem::take(&mut f.entered) && term == f.q && since < 0.5;
        f.hold = Arc::new(AtomicBool::new(typing));
        (f.sent, f.began) = (term.to_string(), self.t);
        let gen = f.live.fetch_add(1, Relaxed) + 1;
        (f.filter, self.page_scroll) = ("All", 0.);
        let term = term.trim().to_string();
        if term.is_empty() {
            (f.res, f.stat) = (None, String::new());
            return;
        }
        if let Some([stat, ..]) = link {
            (f.res, f.stat) = (None, stat.into());
            return self.bridge_short(gen, &term);
        }
        if !crate::net::on() {
            (f.res, f.stat) = (None, "You're offline. Saved songs are in your Library.".into());
            return;
        }
        f.stat = "● searching".into();
        // (yours: liked, in a playlist, or downloaded — a saved song is "there" too, the user's word, 15 Dec)
        let lib = self.search_lib();
        let (tx, live, hold, ctx) = (self.tx.clone(), self.finder.live.clone(), self.finder.hold.clone(), ctx.clone());
        // (the songs suggested for a name not whole yet: shown now, and what's asked waits for a longer pause; else
        // Apple's is asked 0.28 s after the last letter, as it was: it answers some twenty questions a minute)
        let hints = self.artist.sugg_kept.get(&term.to_lowercase()).map_or(Vec::new(), |s| s.songs.clone());
        let wait = std::time::Duration::from_secs_f64((if search::known(&term) { 0. } else if hints.is_empty() { 0.28 } else { 0.6 } - since).clamp(0., 0.6));
        std::thread::spawn(move || {
            search::run(&term, &lib, &hints, (&hold, wait), &|| live.load(Relaxed) != gen, &|r| {
                let _ = tx.send(Msg::Found(gen, r));
                ctx.request_repaint();
            });
        });
    }

    // the library for a search: the last one's copy if every song in it is still as it was, else copied anew
    // ponytail: the saved songs are still copied to be compared (saved.rs keeps its list to itself); hundreds, not thousands
    fn search_lib(&mut self) -> Arc<search::Lib> {
        let saved = self.saved_list();
        let mine = || self.lib.liked.iter().chain(self.lib.playlists.iter().flat_map(|p| &p.tracks));
        let kept = self.finder.lib.upgrade().filter(|l| {
            let n = mine().count();
            l.tracks.len() == n + saved.len() && mine().eq(&l.tracks[..n]) && saved[..] == l.tracks[n..]
        });
        let lib = kept.unwrap_or_else(|| Arc::new(search::Lib::new(mine().cloned().chain(saved).collect())));
        self.finder.lib = Arc::downgrade(&lib);
        let _ = self.finder.keeper.get_or_insert_with(keeper).send(lib.clone());
        lib
    }

    /// What a search found, come back: shown if it's still the newest.
    pub fn found(&mut self, gen: u64, r: Results) {
        if self.finder.live.load(Relaxed) != gen {
            return;
        }
        // (past 300 songs' uploads: only the queue's kept — the rest looked up again if they're played: uploads.rs)
        if self.uploads.len() > 300 {
            let q = &self.pl.queue;
            self.uploads.retain(|id, _| q.iter().any(|t| t.id == *id));
        }
        // (a song shown by its YouTube Music upload and now by the store's: the same one — its row and picture stay, and
        // what's done with either is done with both: library.rs, twins)
        if self.finder.res.as_ref().is_none_or(|o| o.term != r.term) {
            self.finder.stand_in.clear();
        }
        for (id, v) in &r.uploads {
            self.uploads.insert(id.clone(), vec![v.clone()]);
            self.finder.stand_in.insert(id.clone(), format!("yt:{}", v.id));
            if let Some(t) = r.list.iter().chain(&r.songs_all).find(|t| t.id == *id) {
                self.lib.twin(t, &search::ytm_track(v));
            }
        }
        let top = match &r.top {
            Some(Top::Song(s, _)) => format!("song {}", s.title),
            Some(Top::Artist(a, _)) => format!("artist {}", a.name),
            Some(Top::Album(a)) => format!("album {}", a.name),
            None => "-".into(),
        };
        self.note(format!("found {:?} | quick {} | songs {} | artists {} | albums {} | mine {} | extra {:?} | top {top} | uploads {} | stat {} | in {:.2} s", r.term, r.quick, r.list.len(), r.artists.len(), r.albums.len(), r.mine.len(), r.extra.iter().map(|x| format!("{} ({})", x.head, x.list.len())).collect::<Vec<_>>(), r.uploads.len(), r.stat, self.t - self.finder.began));
        let first = |l: &[Track]| l.iter().take(5).map(|t| format!("{} / {}", t.title, t.artist)).collect::<Vec<_>>().join(" ; ");
        self.note(format!("   list {} | {}", first(&r.list), r.extra.iter().map(|x| format!("{}: {}", x.head, first(&x.list))).collect::<Vec<_>>().join(" | ")));
        self.finder.stat = r.stat.clone();
        // (the song most likely played next: its sound looked for now, so it starts at the press — ahead.rs)
        let first = match &r.top {
            _ if r.quick && !r.sure => None,
            Some(Top::Song(s, _)) => Some(s.clone()),
            Some(Top::Artist(..)) => r.list.first().cloned(),
            _ => None,
        };
        self.finder.res = Some(r);
        self.finder.shown += 1;
        if let Some(t) = first {
            self.warm(&t);
        }
    }

    pub fn find_page(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<Act>, room: &mut u32) {
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        self.find_frame(); // (artist.rs: suggestions, the keys, Add songs)
        // the page's own colour over everything
        let p = c.p.clone(); // (it comes in as one layer, settling, as all that opens does: smooth.rs)
        if !crate::themes::look::frost(c, &p, c.s, 0., 1.) {
            p.rect_filled(c.s, 0., th.bg);
        }

        // ---------- the top line ----------
        let back = link(ui, &p, "find-back", pos2(pad, 36.4), "← Back", th.ink);
        let esc = lbl("esc", th.ink(0.55));
        let er = Rect::from_min_size(pos2(back.rect.right() + 6., 28.), vec2(esc.width(&p) + 10., 16.8));
        if !cfg!(target_os = "android") {
            p.rect_stroke(er, 3., Stroke::new(1., th.ink(0.55)), StrokeKind::Inside);
            esc.paint(&p, er.center(), Align2::CENTER_CENTER);
        } // (no keys on a phone: the page hides its kbd on a touch screen)
        if back.clicked() {
            acts.push(Act::Back);
        }
        crate::ui::kind(&p, lbl("Search | all catalogs", th.ink(0.5)), w, c.h, pad, self.full_k);

        // ---------- the box: a poster's letters, smaller once something's typed (room for the results) ----------
        let typed = !self.finder.q.trim().is_empty();
        let fs = if typed { (0.05 * w).clamp(30., 72.) } else { (0.10 * w).clamp(44., 160.) };
        let top = 64.8 + if typed { 0.01 } else { 0.04 } * h;
        let font = egui::FontId::new(fs, egui::FontFamily::Name("poster".into()));
        let ink = th.ink;
        // (the page's field is as tall as its face's own line, whatever its line-height says — Chrome's input: the face's
        // ascent and descent, each to a whole pixel —, then .08em under the letters, then its line)
        let lh = ui.fonts_mut(|f| f.layout_no_wrap("A".into(), font.clone(), ink)).rows.first().and_then(|r| r.glyphs.first()).map_or(1.08 * fs, |g| g.font_ascent.round() + (g.font_height - g.font_ascent).round());
        let field = Rect::from_min_size(pos2(pad, top), vec2(w - 2. * pad, lh));
        // (shown in capitals, kept as typed: a letter whose capital is two stays as it is, so the caret's count holds)
        let mut capitals = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
            let up: String = text.as_str().chars().map(|ch| { let mut u = ch.to_uppercase(); match (u.next(), u.next()) { (Some(a), None) => a, _ => ch } }).collect();
            let format = egui::TextFormat { font_id: egui::FontId::new(fs, egui::FontFamily::Name("poster".into())), color: ink, extra_letter_spacing: 0.01 * fs, line_height: Some(lh), ..Default::default() };
            ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section(up, format)))
        };
        // (the hint laid out as the letters typed are, on the field's line: the page's placeholder, its line-height 1,
        // sits in the middle of the field, on the typed letters' baseline)
        let hint = egui::text::LayoutJob::single_section(
            "TYPE A SONG".into(), // (the page's placeholder: in capitals)
            egui::TextFormat { font_id: font.clone(), color: th.ink(0.16), extra_letter_spacing: 0.01 * fs, line_height: Some(lh), ..Default::default() },
        );
        let resp = ui
            .scope(|ui| {
                field_look(ui, &th);
                ui.set_clip_rect(p.clip_rect());
                let edit = egui::TextEdit::singleline(&mut self.finder.q).font(font.clone()).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(field.width()).hint_text(hint).layouter(&mut capitals);
                ui.put(field, edit)
            })
            .inner;
        if std::mem::take(&mut self.finder.focus) {
            resp.request_focus();
            self.caret(resp.id, true); // (what it holds picked out, as the page's openSearch does)
        }
        if resp.changed() {
            self.finder.typed_at = self.t;
            self.sugg_typed();
            if self.may_ahead() {
                search::ready(); // (the lines to what's about to be asked, made while it's typed)
            }
        }
        // (Enter searches what it was pressed on, at once; typing, a moment after the last letter)
        let enter = resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
        if enter {
            resp.request_focus();
            self.sugg_off();
            self.finder.hold.store(false, Relaxed); // (the search typing began, and what it still holds back, asked now)
        }
        let q = self.finder.q.clone();
        // (words whose answers are both here still: at once)
        let due = self.finder.typed_at + if self.finder.q != self.finder.sent && search::known(&q) { 0. } else if self.sugg_wait() { 0.45 } else { 0.28 };
        if crate::q::maybe(&q) && self.q_box(&q, enter) {
            self.sugg_off();
            if enter {
                self.finder.q.clear();
                self.find_now(&ctx, "");
                acts.push(Act::Back);
            }
        } else if self.finder.q != self.finder.sent && (enter || self.t >= due || self.sugg_whole()) || enter && self.finder.stat.starts_with("Couldn't reach") {
            // (and Enter again after a search that reached nothing: the connection may be back)
            let q = self.finder.q.clone();
            self.finder.entered = enter;
            self.find_now(&ctx, &q);
        } else if self.finder.q != self.finder.sent {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((due - self.t).clamp(0.002, 0.5))); // (at rest too, on time)
        }
        let line = top + lh + 0.08 * fs;
        // (the page's .q: its line lit while it's typed in, the colour easing over .3 s each way — border-color .3s)
        let lit = ctx.animate_bool_with_time_and_easing(egui::Id::unique("find-line"), resp.has_focus(), crate::cursor::secs(0.3), crate::pages::ease);
        p.hline(pad..=w - pad, line + 0.5, Stroke::new(1., ui::mix(th.hair(), th.a, lit)));

        // ---------- how it's going ----------
        let history = self.finder.sent.trim().is_empty();
        let stat = self.adding_stat(if !history { self.finder.stat.clone() } else if self.lib.terms.is_empty() && self.lib.recent.is_empty() && self.lib.liked.is_empty() { "Song, artist, anything.".into() } else { String::new() }, history); // (no "Your history" words over it, at the user's word: the recent searches and Clear history stay)
        // (the field's box ends under its 1 px line: the grid's 14 after that)
        lbl(&stat, th.a).max(w - 2. * pad).paint(&p, pos2(pad, line + 15. + 8.4), Align2::LEFT_CENTER);
        let sugg = self.sugg_row(ui, c, &p, line + 15. + 16.8, acts); // (what the catalog's search suggests: artist.rs)

        // ---------- what was found: scrolled by the wheel ----------
        // (nothing said and nothing suggested — the history —: no empty band between two lines, it starts on the box's
        // own line, at the user's word ("remove that gap in the search"))
        let band = if history && stat.is_empty() && sugg == 0. { 0. } else { 15. + 16.8 + sugg + 14. };
        let list = Rect::from_min_max(pos2(pad, line + band), pos2(w - pad, h - 18.));
        if band > 0. {
            p.hline(list.x_range(), list.top() + 0.5, Stroke::new(1., th.hair()));
        }
        let pl = p.with_clip_rect(list.intersect(p.clip_rect()));
        let near = list.expand2(vec2(0., 78.)); // (in sight, and what's just past either edge, unseen: Tab reaches it, brought into view — artist.rs's keys)
        let inner = crate::pages::rows_room(&ctx, "find", list); // (the scroll bar's room, once there's one)
        if self.menu.is_none() && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| list.contains(at)) {
            self.page_scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let res = self.finder.res.take();
        let l = &self.lib;
        let h = &self.finder.hist;
        if history && !(l.liked.iter().take(20).eq(&h.0) && l.terms == h.1 && l.recent == h.2) {
            self.finder.hist = Arc::new((l.liked.iter().take(20).cloned().collect(), l.terms.clone(), l.recent.clone()));
        }
        let hist = self.finder.hist.clone();
        let (liked, terms, recent) = (&hist.0, &hist.1, &hist.2);
        let filter = self.finder.filter;
        let (stations, audius) = self.catalog_hits(res.as_ref().filter(|r| !r.quick).map(|r| r.term.as_str())); // (the catalogues beside the songs: stations.rs, audius.rs)
        let mut blocks: Vec<Block> = Vec::new();
        // (an artist's page opened, with one of their covers for its picture till their own comes)
        let page_of = |a: &Artist, songs: &[Track]| Act::Artist(crate::artist::Act::Artist(a.clone(), songs.iter().find(|s| s.artist_id == a.id && !s.art.is_empty()).map_or(String::new(), |s| s.art.clone())));
        match &res {
            _ if history => {
                // (Clear history: on the first heading — Recently played's when there are no searches)
                let armed = self.sure.as_ref().is_some_and(|(x, until)| x == "history" && self.t < *until);
                let clear = Some((if armed { "Tap again to clear" } else { "Clear history" }.to_string(), Act::ClearHistory));
                if !liked.is_empty() {
                    blocks.push(Block::Head("Liked songs".into(), Some(("See all".into(), Act::Open(crate::View::Liked)))));
                    blocks.push(Block::Liked(liked));
                }
                if !terms.is_empty() {
                    blocks.push(Block::Head("Recent searches".into(), clear.clone()));
                    blocks.push(Block::Terms(terms));
                }
                if !recent.is_empty() {
                    blocks.push(Block::Head("Recently played".into(), clear.filter(|_| terms.is_empty())));
                    blocks.push(Block::Rows(recent, 0, "h"));
                }
            }
            // (a link typed: what can be done with it, and the pill that does it — none while it's still being read)
            None => blocks.extend(crate::bridge::link_words(&self.finder.sent).filter(|_| self.finder.stat != crate::bridge::OPENING).map(|[_, words, pill]| Block::Link(words, pill, Act::Bridge(crate::bridge::Act::Link(self.finder.sent.clone()))))),
            Some(r) => {
                let first = r.extra.iter().find(|x| x.ahead && !x.list.is_empty());
                // (the songs to lead with: YouTube's when Apple's were weak)
                let (main_head, main): (&str, &[Track]) = match first {
                    Some(x) if r.exact.is_none() => (&x.head, &x.list),
                    _ => (&r.label, &r.list),
                };
                let led = first.is_some() && r.exact.is_none();
                let kinds: Vec<&'static str> = KINDS.into_iter().zip([1, r.list.len() + r.extra.len(), r.artists.len(), r.albums.len()]).filter(|k| k.1 > 0).map(|k| k.0).collect();
                // (from the first songs on: the artists' and albums' come beside them; none came: no row, as ever)
                if kinds.len() > if r.quick { 1 } else { 2 } {
                    blocks.push(Block::Kinds(kinds));
                }
                let songs_head = |head: &str, n: usize| match &r.exact {
                    Some(a) if head == r.label => Block::Head(head.to_string(), Some(("Artist page".into(), page_of(a, &r.songs_all)))),
                    _ => Block::Head(if n > 0 { format!("{head} | {n}") } else { head.to_string() }, None),
                };
                // (asked for as soon as the artist is known, whichever kind is shown — the page's liveOf; shown under All)
                let live = r.exact.as_ref().filter(|_| !r.quick).map(|a| self.concerts_of(&a.name)).unwrap_or_default();
                match filter {
                    "Songs" => {
                        for x in r.extra.iter().filter(|x| x.ahead) {
                            blocks.push(songs_head(&x.head, x.list.len()));
                            blocks.push(Block::Rows(&x.list, 0, "sa"));
                        }
                        if !r.list.is_empty() {
                            blocks.push(songs_head(&r.label, r.list.len()));
                            blocks.push(Block::Rows(&r.list, 0, "sl"));
                        }
                        for x in r.extra.iter().filter(|x| !x.ahead && !x.list.is_empty()) {
                            blocks.push(songs_head(&x.head, x.list.len()));
                            blocks.push(Block::Rows(&x.list, 0, "sx"));
                        }
                    }
                    "Artists" => blocks.push(Block::Artists(&r.artists, true)),
                    "Albums" => blocks.push(Block::Albums(&r.albums, true)),
                    _ => {
                        if r.top.is_some() || !main.is_empty() {
                            blocks.push(Block::Hero(r.top.as_ref(), &main[..main.len().min(4)], if matches!(r.top, Some(Top::Artist(..))) { "Popular" } else { "Songs" }));
                        }
                        if !r.mine.is_empty() {
                            blocks.push(Block::Head("In your library".into(), None));
                            blocks.push(Block::Rows(&r.mine, 0, "m"));
                        }
                        if !r.artists.is_empty() {
                            blocks.push(Block::Head("Artists".into(), None));
                            blocks.push(Block::Artists(&r.artists, false));
                        }
                        if !r.albums.is_empty() {
                            blocks.push(Block::Head("Albums".into(), None));
                            blocks.push(Block::Albums(&r.albums, false));
                        }
                        if main.len() > 4 {
                            blocks.push(songs_head(main_head, 0));
                            blocks.push(Block::Rows(&main[4..main.len().min(16)], 4, "l"));
                            if main.len() > 16 {
                                blocks.push(Block::More(format!("Show all {}", main.len()), Act::Filter("Songs")));
                            }
                        }
                        if led && !r.list.is_empty() {
                            blocks.push(Block::Head(r.label.clone(), None));
                            blocks.push(Block::Rows(&r.list[..r.list.len().min(10)], 0, "la"));
                        }
                        for x in r.extra.iter().filter(|x| !x.list.is_empty() && !(led && first.is_some_and(|f| std::ptr::eq(*x, f)))) {
                            blocks.push(Block::Head(x.head.clone(), None));
                            blocks.push(Block::Rows(&x.list[..x.list.len().min(10)], 0, if x.ahead { "xa" } else { "xb" }));
                        }
                        // (the artist typed: their live concerts at the Internet Archive, when it has them — in at the end,
                        // whenever they come; All: Library › Live concerts, the words typed searched — shows.rs)
                        if !live.is_empty() {
                            blocks.push(Block::Head("Live concerts | Internet Archive".into(), Some(("All".into(), Act::Shows(crate::shows::Act::Lives(r.term.clone(), None))))));
                            blocks.push(Block::Live(live, r.term.clone()));
                        }
                        if !audius.is_empty() {
                            blocks.push(Block::Head("Audius | free songs from artists".into(), None));
                            blocks.push(Block::Rows(&audius[..audius.len().min(5)], 0, "au"));
                        }
                        if !stations.is_empty() {
                            blocks.push(Block::Head("Radio | live stations".into(), Some(("All".into(), Act::Shows(crate::shows::Act::Radio(r.term.clone(), None))))));
                            blocks.push(Block::Radio(stations, r.term.clone()));
                        }
                    }
                }
            }
        }

        // (laid out afresh — new words' results, another kind shown, the history — they come in again: song_row, top_hit;
        // more of the same search's: only what's new, the rest glides to where it is now)
        self.finder.laid.frame(crate::pages::sig((res.as_ref().map(|r| &r.term), filter, history)), self.finder.shown, self.t, self.page_at, ctx.cumulative_pass_nr());
        let mut y = list.top() + 1. - self.page_scroll;
        let y0 = y;
        let (left, x1) = (list.left(), list.left() + inner);
        let play = |t: &Track| Act::PlaySong(t.clone(), vec![t.clone()]); // (one from the search: that song alone)
        for (bi, b) in blocks.iter().enumerate() {
            let name = match b {
                Block::Kinds(_) => "kinds".to_string(),
                Block::Hero(..) => "hero".into(),
                Block::Head(words, _) => format!("head {words}"),
                Block::Rows(_, _, key) => format!("rows {key}"),
                Block::Artists(..) => "artists".into(),
                Block::Albums(..) => "albums".into(),
                Block::More(..) => "more".into(),
                Block::Terms(_) => "terms".into(),
                Block::Liked(_) => "liked".into(),
                Block::Link(..) => "link".into(),
                Block::Live(..) => "live".into(),
                Block::Radio(..) => "radio".into(),
            };
            let (at, came) = self.finder.laid.place(&ctx, name, y - y0, self.t);
            let dy = at - (y - y0);
            y += dy;
            crate::pages::rows_since(&ctx, came);
            // (artists and albums, in after the songs: they fade in where the songs under them have made room)
            let mut faded = pl.clone();
            if matches!(b, Block::Artists(..) | Block::Albums(..)) {
                faded.multiply_opacity(crate::pages::come_in(&ctx, self.t, 0.1, 0.4));
            }
            let pl = &faded;
            match b {
                Block::Kinds(kinds) => {
                    // (12 under the line above, as far as they're in from the side: the page's 2 sat them against it)
                    let mut x = left + 12.;
                    for name in kinds {
                        let (r, hit) = chip(ui, &pl, &th, list, &format!("kind-{name}"), pos2(x, y + 12.), name, 15., (14., 6.), *name == filter);
                        self.stop(&format!("kind-{name}"), r, true);
                        x = r.right() + 8.;
                        if hit {
                            acts.push(Act::Filter(name));
                        }
                    }
                    y += 12. + 29. + 6.;
                }
                // (the page's .hist-h: 18 over, 8 under; with its button — a .link, 6 over and under its words — taller)
                Block::Head(words, action) => {
                    let mid = y + if action.is_some() { 32.4 } else { 26.4 };
                    lbl(words, th.a).max(inner - 180.).paint(&pl, pos2(left + 12., mid), Align2::LEFT_CENTER);
                    if let Some((label, act)) = action {
                        let tw = lbl(label, th.ink).width(&pl);
                        let r = Rect::from_min_size(pos2(x1 - 12. - tw, mid - 14.4), vec2(tw, 28.8));
                        self.stop(&format!("head{bi}"), r, true);
                        if r.intersects(near) {
                            // (half seen, 1 under the pointer — at once; Tap again to clear: red, and pulsing to .55 and back
                            // each second while the pointer's on it)
                            let armed = (*act == Act::ClearHistory).then(|| self.sure.as_ref().filter(|(x, until)| x == "history" && self.t < *until).map(|s| s.1)).flatten();
                            let pulse = armed.map_or(0., |until| {
                                ctx.request_repaint();
                                let k = (self.t - (until - 3.5)).max(0.);
                                let f = k.fract() as f32;
                                0.45 * crate::island::bez((0.42, 0., 0.58, 1.), if k as u64 % 2 == 0 { f } else { 1. - f })
                            });
                            let col = if armed.is_some() { Color32::from_rgb(0xff, 0x5d, 0x6c) } else { th.ink };
                            let hr = crate::pages::link_lit(ui, &pl, &format!("head{bi}"), pos2(r.left(), mid), label, |lit| fade(col, if lit { 1. - pulse } else { 0.55 }));
                            if hr.clicked() {
                                acts.push(act.clone());
                            }
                        }
                    }
                    y += if action.is_some() { 54.8 } else { 42.8 };
                }
                Block::Rows(songs, from, key) => {
                    for (i, t) in songs.iter().enumerate() {
                        let r = Rect::from_min_size(pos2(left, y), vec2(inner, 77.));
                        y += 77.;
                        let (r, came) = self.row_at(&ctx, key, t, r, y0, dy);
                        let key = format!("f{key}{bi}-{i}");
                        self.stop(&key, r, true);
                        if !r.intersects(near) {
                            continue;
                        }
                        crate::pages::rows_since(&ctx, came);
                        let (hit, more, _) = self.song_row(ui, c, pl, list, r, &key, from + i + 1, t, self.plus_room(), false, false, room);
                        if hit {
                            acts.push(play(t));
                        }
                        if let Some(by) = more {
                            acts.push(Act::SongMenu(Menu { t: t.clone(), by, list: None, lists: false }));
                        }
                        self.plus(ui, &th, &pl, list, r, &key, t, acts); // (adding songs to a playlist: artist.rs)
                    }
                }
                Block::Hero(top, four, head) => {
                    // (the top result, and beside it the first four songs; a window under 1200: one under the other, the
                    // songs' rows wide enough for who and which album whole)
                    let narrow = w < 1200. || top.is_none() || four.is_empty();
                    let lw = if narrow { inner } else { (inner - 18.) * 5. / 12. };
                    let mut tall = 0f32;
                    if let Some(top) = top {
                        let fill = if narrow { 0. } else { 42.8 + 77. * four.len() as f32 }; // (beside the songs: as tall as they are, no hole under it)
                        // (it stays while it's the same song, artist or album that's named; another comes in in its place)
                        let named = match top {
                            Top::Song(s, _) => self.finder.laid.named("top", &s.id, self.finder.stand_in.get(&s.id)),
                            Top::Artist(a, _) => format!("top {}", search::flat(&a.name)),
                            Top::Album(a) => format!("top album {}", a.id),
                        };
                        let (_, came) = self.finder.laid.place(&ctx, named, 0., self.t);
                        crate::pages::rows_since(&ctx, came);
                        tall = self.top_hit(ui, c, pl, list, pos2(left, y), lw, top, w < 1200., fill, acts, room);
                    }
                    if !four.is_empty() {
                        let gap = if tall > 0. { 4. } else { 0. }; // (one under the other: the hero grid's 4 between)
                        let (sx, sw, sy) = if narrow { (left, inner, y + tall + gap) } else { (left + lw + 18., inner - lw - 18., y) };
                        lbl(head, th.a).paint(pl, pos2(sx + 12., sy + 26.4), Align2::LEFT_CENTER);
                        for (i, t) in four.iter().enumerate() {
                            let r = Rect::from_min_size(pos2(sx, sy + 42.8 + 77. * i as f32), vec2(sw, 77.));
                            let (r, came) = self.row_at(&ctx, "four", t, r, y0, dy);
                            let key = format!("four{i}");
                            self.stop(&key, r, true);
                            if !r.intersects(near) {
                                continue;
                            }
                            crate::pages::rows_since(&ctx, came);
                            let (hit, more, _) = self.song_row(ui, c, pl, list, r, &key, i + 1, t, self.plus_room(), false, false, room);
                            if hit {
                                acts.push(play(t));
                            }
                            if let Some(by) = more {
                                acts.push(Act::SongMenu(Menu { t: t.clone(), by, list: None, lists: false }));
                            }
                            self.plus(ui, &th, &pl, list, r, &key, t, acts);
                        }
                        let side = 42.8 + 77. * four.len() as f32;
                        tall = if narrow { tall + gap + side } else { tall.max(side) };
                    }
                    y += tall;
                }
                Block::Artists(artists, wrap) => {
                    // (Apple has no artist photos: one of their covers, or their first letter. A row as tall as its
                    // tallest card: the others' spare room shared out over their three parts, as the page's grid does)
                    let per = if *wrap { (((inner - 14.) / 134.).floor() as usize).max(1) } else { artists.len().max(1) };
                    y += 6.;
                    for (n, row) in artists.chunks(per).enumerate() {
                        let names: Vec<_> = row.iter().map(|a| txt(&a.name, 17., Fam::SerifI, th.ink).ls(0.33 / 17.).lh(18.7).wrap(112.).center().galley(&pl)).collect();
                        let row_h = names.iter().map(|g| 10. + 86. + 8. + g.size().y + 8. + 15.2 + 10.).fold(0., f32::max);
                        for (k, a) in row.iter().enumerate() {
                            let (i, name) = (n * per + k, &names[k]);
                            let e = (row_h - (10. + 86. + 8. + name.size().y + 8. + 15.2 + 10.)) / 3.;
                            let r = Rect::from_min_size(pos2(left + 12. + k as f32 * 134., y), vec2(124., row_h));
                            self.stop(&format!("artist{bi}-{i}"), r, true);
                            if !r.intersects(near) {
                                continue;
                            }
                            let hr = ui::hit(ui, &format!("artist{bi}-{i}"), r.intersect(list), &a.name);
                            let over = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("artist-h", bi, i)), hr.hovered() || hr.has_focus(), crate::cursor::secs(0.2), crate::pages::ease);
                            crate::themes::look::band(&pl, &th, r, 14., over);
                            let pic = Rect::from_min_size(pos2(r.center().x - 43., r.top() + 10.), vec2(86., 86.));
                            shadow(&pl, pic, 43., 12., 30., 0.45);
                            let song = res.as_ref().and_then(|r| r.songs_all.iter().find(|s| s.artist_id == a.id && !s.art.is_empty()));
                            match song.and_then(|s| cover(&mut self.covers, &ctx, s, room)) {
                                Some(got) => cover_at(&pl, &th, pic, 43., Some(got)),
                                None => {
                                    pl.rect_filled(pic, 43., th.hair());
                                    txt(&a.name.chars().take(1).collect::<String>(), 40., Fam::SerifI, th.a).paint(&pl, pic.center(), Align2::CENTER_CENTER);
                                }
                            }
                            pl.galley(pos2(r.center().x, pic.bottom() + e + 8.), name.clone(), th.ink);
                            txt(if a.genre.is_empty() { "Artist" } else { &a.genre }, 9.5, Fam::Mono, th.ink(0.5)).ls(0.1).up().max(112.).paint(&pl, pos2(r.center().x, pic.bottom() + e + 8. + name.size().y + e + 8. + 7.6), Align2::CENTER_CENTER);
                            let go = || page_of(a, res.as_ref().map_or(&[][..], |r| r.songs_all.as_slice()));
                            self.near_page(&hr, go);
                            if hr.clicked() {
                                acts.push(go());
                            }
                        }
                        y += row_h + 10.;
                    }
                    y += 14. - 10.;
                }
                Block::Albums(albums, grid) => {
                    // (a row of them, or — Albums alone — as many columns as fit, each 146 wide at least; each as tall
                    // as its row's tallest)
                    let room_w = inner - 24.;
                    let cols = if *grid { (((room_w + 10.) / 156.).floor() as usize).max(1) } else { albums.len().max(1) };
                    let cw = if *grid { (room_w - 10. * (cols - 1) as f32) / cols as f32 } else { 150. };
                    y += 6.;
                    for (n, row) in albums.chunks(cols).enumerate() {
                        let names: Vec<_> = row.iter().map(|a| crate::pages::card_name(&a.name, th.ink).wrap(cw - 16.).galley(&pl)).collect();
                        let subs: Vec<_> = row.iter().map(|a| {
                            let sub = [a.artist.as_str(), a.year.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ");
                            txt(&sub, 9.5, Fam::Mono, th.ink(0.5)).ls(0.1).up().lh(15.2).wrap(cw - 16.).galley(&pl)
                        }).collect();
                        let row_h = (0..row.len()).map(|k| 8. + (cw - 16.) + 6. + ui::css_h(&names[k]) + 6. + ui::css_h(&subs[k]).max(15.2) + 8.).fold(0., f32::max);
                        for (k, a) in row.iter().enumerate() {
                            let i = n * cols + k;
                            let r = Rect::from_min_size(pos2(left + 12. + k as f32 * (cw + 10.), y), vec2(cw, row_h));
                            self.stop(&format!("album{bi}-{i}"), r, true);
                            if !r.intersects(near) {
                                continue;
                            }
                            let hr = ui::hit(ui, &format!("album{bi}-{i}"), r.intersect(list), &a.name);
                            let over = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("album-h", bi, i)), hr.hovered() || hr.has_focus(), crate::cursor::secs(0.2), crate::pages::ease);
                            crate::themes::look::band(&pl, &th, r, 10., over);
                            let pic = Rect::from_min_size(r.min + vec2(8., 8.), vec2(cw - 16., cw - 16.));
                            let art = cover(&mut self.covers, &ctx, &Track { id: format!("album:{}", a.id), art: a.art.clone(), ..Default::default() }, room);
                            cover_at(&pl, &th, pic, 4., art);
                            pl.galley(pos2(pic.left(), ui::css_top(&names[k], pic.bottom() + 6., None)), names[k].clone(), th.ink); // (the letters where the page's are)
                            pl.galley(pos2(pic.left(), ui::css_top(&subs[k], pic.bottom() + 6. + ui::css_h(&names[k]) + 6., None)), subs[k].clone(), th.ink(0.5));
                            let go = || Act::Artist(crate::artist::Act::Album(a.clone()));
                            self.near_page(&hr, go);
                            if hr.clicked() {
                                acts.push(go());
                            }
                        }
                        y += row_h + 10.;
                    }
                    y += 22. - 10.;
                }
                Block::More(words, act) => {
                    self.stop(&format!("more{bi}"), Rect::from_min_size(pos2(left + 12., y + 4.), vec2(1., 28.8)), true);
                    if link(ui, &pl, &format!("more{bi}"), pos2(left + 12., y + 4. + 14.4), words, th.ink).clicked() {
                        acts.push(act.clone());
                    }
                    y += 4. + 28.8 + 18.;
                }
                // (the page's p.empty — its margins too — and the .pill under it, at the results' edge)
                Block::Link(words, pill, act) => {
                    y += crate::pages::empty_note(&pl, &th, pos2(left, y), inner, words);
                    let r = Rect::from_min_size(pos2(left, y), vec2(lbl(pill, th.bg).w(500.).css_width(&pl) + 40., 38.8));
                    self.stop("link-pill", r, true);
                    if r.intersects(near) {
                        let hr = ui::hit(ui, "link-pill", r.intersect(list), pill);
                        crate::pages::pill(&pl, &th, r, pill);
                        if hr.clicked() {
                            acts.push(act.clone());
                        }
                    }
                    y += 38.8;
                }
                // (the liked songs, the empty Search's first strip — the page's liked-strip: a press plays them from that one)
                // ponytail: a row not scrolled sideways, as Artists' isn't: See all has the rest
                Block::Liked(songs) => {
                    let mut x = left + 12.;
                    y += 6.;
                    let card_h = 10. + 86. + 8. + 18.7 + 8. + 15.2 + 10.;
                    for (i, t) in songs.iter().enumerate() {
                        let r = Rect::from_min_size(pos2(x, y), vec2(124., card_h));
                        x += 134.;
                        self.stop(&format!("liked{bi}-{i}"), r, true);
                        if !r.intersects(near) {
                            continue;
                        }
                        let hr = ui::hit(ui, &format!("liked{bi}-{i}"), r.intersect(list), &t.title);
                        self.near(&hr, t);
                        let over = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("liked-h", bi, i)), hr.hovered() || hr.has_focus(), crate::cursor::secs(0.2), crate::pages::ease);
                        crate::themes::look::band(&pl, &th, r, 14., over);
                        let pic = Rect::from_min_size(pos2(r.center().x - 43., r.top() + 10.), vec2(86., 86.));
                        shadow(&pl, pic, 12., 12., 30., 0.45);
                        cover_at(&pl, &th, pic, 12., cover(&mut self.covers, &ctx, t, room));
                        txt(&t.title, 17., Fam::SerifI, th.ink).ls(0.33 / 17.).lh(18.7).max(112.).paint(&pl, pos2(r.center().x, pic.bottom() + 8. + 9.35), Align2::CENTER_CENTER);
                        txt(&t.artist, 9.5, Fam::Mono, th.ink(0.5)).ls(0.1).up().max(112.).paint(&pl, pos2(r.center().x, pic.bottom() + 8. + 18.7 + 8. + 7.6), Align2::CENTER_CENTER);
                        if hr.clicked() {
                            acts.push(Act::PlaySong(t.clone(), self.lib.liked.clone()));
                        }
                    }
                    y += card_h + 14.;
                }
                Block::Live(l, term) => y += self.concerts_strip(ui, c, &pl, list, y, inner, l, term, acts, room),
                Block::Radio(l, term) => y += self.stations_strip(ui, c, &pl, list, y, inner, l, term, acts, room),
                Block::Terms(terms) => {
                    let mut x = left + 12.;
                    y += 4.;
                    for (i, term) in terms.iter().enumerate() {
                        let tw = txt(term, 19., Fam::SerifI, th.ink).width(&pl) + 32.;
                        if x + tw > x1 - 12. && x > left + 12. {
                            (x, y) = (left + 12., y + 37. + 8.);
                        }
                        let (r, hit) = chip(ui, &pl, &th, list, &format!("term{i}"), pos2(x, y), term, 19., (15., 8.), false);
                        self.stop(&format!("term{i}"), r, true);
                        x = r.right() + 8.;
                        if hit {
                            acts.push(Act::Find(term.clone()));
                        }
                    }
                    y += 37. + 14.;
                }
            }
            y -= dy;
        }
        drop(blocks);
        self.finder.res = res;

        // (how far it goes: the wheel stops at its end; a thin bar in the mood's colour says where)
        crate::pages::scroll_bar(ui, &p, &th, "find", list, y - y0, &mut self.page_scroll);
        self.find_keys(&ctx, resp.id, list); // (Up and Down: artist.rs)
    }

    // where a song's row is drawn this frame, laid out at `r` (its list's own glide, `dy`, in it), and when it came: a song
    // that's in the list already — by either of its ids — stays, and glides when its place is another
    fn row_at(&mut self, ctx: &egui::Context, list: &str, t: &Track, r: Rect, y0: f32, dy: f32) -> (Rect, f64) {
        let named = self.finder.laid.named(list, &t.id, self.finder.stand_in.get(&t.id));
        let to = r.top() - dy - y0;
        let (at, came) = self.finder.laid.place(ctx, named, to, self.t);
        (r.translate(vec2(0., at - to - dy)), came)
    }

    // the top result's card: its picture, its name as a poster's, what it is, and a round button to play it; how tall
    // it came out, its margins with it (`fill`: as tall as that at least, its words and button at its foot)
    #[allow(clippy::too_many_arguments)]
    fn top_hit(&mut self, ui: &mut egui::Ui, c: &Cx, pl: &egui::Painter, clip: Rect, at: egui::Pos2, lw: f32, top: &Top, small: bool, fill: f32, acts: &mut Vec<Act>, room: &mut u32) -> f32 {
        let (ctx, th, w) = (c.ctx.clone(), c.th, c.w);
        // (its picture, and the one it had till now: a song's by its upload, an artist's by the songs found first)
        let (name, sub, round, art, was, act) = match top {
            Top::Song(s, from) => (s.title.clone(), format!("Song | {}", s.artist), false, s.clone(), self.finder.stand_in.get(&s.id).cloned(), Act::PlaySong(s.clone(), from.clone())),
            Top::Artist(a, art) => (a.name.clone(), format!("Artist | {}", if a.genre.is_empty() { "top result" } else { &a.genre }), true, Track { id: format!("artist:{}", if a.id == 0 { a.name.clone() } else { a.id.to_string() }), art: art.clone(), ..Default::default() }, Some(format!("artist:{}", a.name)), Act::Artist(crate::artist::Act::Artist(a.clone(), art.clone()))),
            Top::Album(a) => (a.name.clone(), format!("Album | {}", a.artist), false, Track { id: format!("album:{}", a.id), art: a.art.clone(), ..Default::default() }, None, Act::Artist(crate::artist::Act::Album(a.clone()))),
        };
        let (mt, mb, img) = if small { (6., 4., 96.) } else { (44., 12., 120.) };
        let (x, cw) = (at.x + 12., lw - if small { 24. } else { 12. });
        let fs = (0.04 * w).clamp(26., 46.);
        let text_w = (cw - 40. - 18. - 52.).max(60.);
        let lines = ui::poster_lines(pl, &name.to_uppercase(), fs, text_w);
        let text_h = lines.len().max(1) as f32 * fs + 9. + 14.;
        let row2 = text_h.max(52.);
        let r = Rect::from_min_size(pos2(x, at.y + mt), vec2(cw, (20. + img + 18. + row2 + 20.).max(fill - mt - mb)));
        // (laid out afresh, it comes in: the page's fade, .4 s, up from 30 % of its height)
        let e = crate::pages::come_in(&ctx, self.t, 0., 0.4);
        let r = r.translate(vec2(0., (1. - e) * 0.3 * r.height()));
        let mut faded = pl.clone();
        faded.multiply_opacity(e);
        let pl = &faded;
        self.stop("top-hit", r, true);
        if r.intersects(clip) {
            let hr = ui::hit(ui, "top-hit", r.intersect(clip), &format!("{name}: {sub}"));
            match top {
                Top::Song(s, _) => self.near(&hr, s),
                _ => self.near_page(&hr, || act.clone()),
            }
            let lit = hr.hovered() || hr.has_focus();
            let over = ctx.animate_bool_with_time_and_easing(egui::Id::unique("top-hit-h"), lit, crate::cursor::secs(0.2), crate::pages::ease);
            let grow = ctx.animate_bool_with_time_and_easing(egui::Id::unique("top-hit-go"), lit, crate::cursor::secs(0.2), crate::pages::spring);
            if !crate::themes::look::piece(pl, r, 16., fade(th.a, 0.10 + 0.07 * over), over, 1.) {
                pl.rect_filled(r, 16., fade(th.a, 0.10 + 0.07 * over));
                pl.rect_stroke(r, 16., Stroke::new(1., th.hair()), StrokeKind::Inside);
            }
            let pic = Rect::from_min_size(r.min + vec2(20., 20.), vec2(img, img));
            let radius = if round { img / 2. } else { 8. };
            shadow(pl, pic, radius, 16., 40., 0.5);
            let got = cover(&mut self.covers, &ctx, &art, room);
            crate::screen::cover_over(pl, &th, pic, radius, was.and_then(|id| crate::screen::had(&self.covers, &id)), got);
            let ty = r.bottom() - 20. - row2 + (row2 - text_h) * 0.5;
            ui::poster(pl, pos2(pic.left(), ty), &lines, fs, th.ink, 1.);
            txt(&sub, 10., Fam::Mono, th.ink(0.6)).ls(0.12).up().max(text_w).paint(pl, pos2(pic.left(), ty + lines.len().max(1) as f32 * fs + 9. + 7.), Align2::LEFT_CENTER);
            // (its button: the mood's colour, a little bigger under the pointer)
            let gc = pos2(r.right() - 20. - 26., r.bottom() - 20. - 26.);
            let s = 1. + 0.08 * grow; // (the whole button scaled: its arrow too)
            let gr = 26. * s;
            if !crate::themes::look::piece(pl, Rect::from_center_size(gc, vec2(2. * gr, 2. * gr)), 999., th.a, over, 1.) {
                pl.circle_filled(gc, gr, th.a);
            }
            self.icons.paint(pl, &icons::GO, gc, 22. * s, th.bg);
            if hr.clicked() {
                acts.push(act);
            }
        }
        mt + r.height() + mb
    }
}

// (the colour type is named in the helpers' signatures only)
#[allow(dead_code)]
type _C = Color32;

#[cfg(test)]
mod tests {
    use super::*;

    // a row that more results moved glides to its new place; moved by anything else (the window's size) it's there at
    // once; and a song shown by its upload till now goes on from that row's place, once
    #[test]
    fn rows_glide_to_their_new_places() {
        let (ctx, mut l) = (egui::Context::default(), Laid::default());
        let mut at = |shown, now, pass, to| {
            l.frame(1, shown, now, 0., pass);
            l.place(&ctx, "s a".into(), to, now).0
        };
        assert_eq!((at(1, 0., 1, 100.), at(2, 1., 2, 177.).round()), (100., 100.));
        let mid = at(2, 1.1, 3, 177.);
        assert!(mid > 101. && mid < 176., "{mid}");
        assert!((at(2, 2., 4, 177.) - 177.).abs() < 0.01);
        assert_eq!(at(2, 3., 5, 300.), 300.);
        l.frame(1, 3, 4., 0., 6);
        let upload = "a".to_string();
        assert_eq!(l.named("s", "b", Some(&upload)), "s a");
        l.place(&ctx, "s a".into(), 300., 4.);
        assert_eq!(l.named("s", "b", Some(&upload)), "s b");
    }
}
