// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Road trip and Drive mode (the page's tripButton, roadTrip, tripMore; its #drive, openDrive and updateDrive).
// Road trip (a list's page: Road trip): before a drive, the list and more like it, saved on this device at once — the
// list, and an hour or three more like it, picked as Autoplay picks, from YouTube Music's radios of a few of its songs
// (their feel, the list's language, a mix of artists, none of its own again), kept as a playlist of its own ("Road trip
// · …", made again the next time) and saved for offline through saved.rs, so tunnels and dead zones don't stop the music.
// Drive mode (Settings › Drive mode › Start): big, simple controls for the road over the whole window — the clock, the
// song and the line being sung, how far it's got, previous / play / next, the skips, Like and Speak; a swipe left or right
// changes the song; Space plays and pauses, the arrows change the song, every other key does nothing; the window full
// screen and the screen kept on while it's open.
use crate::icons::{self, Icon, P::{F, S, SR}};
use crate::model::{Repeat, Track};
use crate::pages::shadow;
use crate::radio::{self, Cand};
use crate::screen::{cover, cover_at, Cx};
use crate::search::{self, Yt};
use crate::ui::{self, fade, lbl, txt, Fam};
use crate::{uploads, App, View};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Galley, Pos2, Rect, Sense, Stroke, StrokeKind};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What a press of this part's does: Act::Trip(..) in a screen's `acts`, done in trip_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// A library list's Road trip (Liked songs, a playlist): its menu, for the list as it's shown.
    List(View),
    /// Another page's Road trip (a YouTube Music list, a smart playlist): its menu, for these songs, by this name.
    Songs(String, Vec<Track>),
    /// One of the menu's three: the list alone (0), or with an hour (1) or three (3) more like it.
    Go(u32),
    /// Settings › Drive mode › Start.
    Drive,
    /// Drive mode's Exit (and Esc).
    Exit,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::Trip(..))`, taken in trip_msg.
pub enum Msg {
    /// The songs like a list's, found (none: YouTube Music didn't answer): the list's name, its own songs, them.
    More(String, Vec<Track>, Vec<Track>),
}

// the Road trip menu, by the button that opened it: for which list
struct Menu {
    name: String,
    songs: Vec<Track>,
    by: Rect,
}

// Drive mode, open: since when (it fades in), whether it made the window full screen, whether home was showing under it,
// where a press began (a swipe), and what it shows four times a second (the page's updateDrive): up next, the clock;
// the room its title gives between words past a space's own, in ems (the tests' log: Disco's .12)
struct Drive {
    at: f64,
    full: bool,
    home: bool,
    x0: Option<Pos2>,
    tick: f64,
    next: String,
    clock: String,
    gap: f32,
}

/// What it remembers while the app runs: App.trip.
#[derive(Default)]
pub struct State {
    menu: Option<Menu>,
    drive: Option<Drive>,
    finding: usize,
}

pub(crate) const NOTE: &str = "Saved with lyrics to play offline. Adding more needs the internet.";

// the page's own drawings for Drive mode: the transport's (filled and stroked, 2.4), the small buttons' (stroked, 2)
const HEART: &str = "M12 20.5s-7.5-4.6-7.5-10.2A4.3 4.3 0 0 1 12 7.6a4.3 4.3 0 0 1 7.5 2.7c0 5.6-7.5 10.2-7.5 10.2z";
static DV_PREV: Icon = Icon { w: 24., h: 24., sw: 2.4, round: true, parts: &[F("M19 5.5 9 12l10 6.5z"), S("M6 5v14M19 5.5 9 12l10 6.5z")] };
static DV_PLAY: Icon = Icon { w: 24., h: 24., sw: 2.4, round: true, parts: &[F("M7 4.5v15L19.5 12z"), S("M7 4.5v15L19.5 12z")] };
static DV_PAUSE: Icon = Icon { w: 24., h: 24., sw: 2.4, round: true, parts: &[S("M7.5 4.5v15M16.5 4.5v15")] };
static DV_NEXT: Icon = Icon { w: 24., h: 24., sw: 2.4, round: true, parts: &[F("M5 5.5 15 12 5 18.5z"), S("M18 5v14M5 5.5 15 12 5 18.5z")] };
static DV_BACK: Icon = Icon { w: 24., h: 24., sw: 2., round: true, parts: &[S("M4.5 12a7.5 7.5 0 1 0 2.2-5.3M6.7 3v3.7h3.7")] };
static DV_FWD: Icon = Icon { w: 24., h: 24., sw: 2., round: true, parts: &[S("M19.5 12a7.5 7.5 0 1 1-2.2-5.3M17.3 3v3.7h-3.7")] };
static DV_LIKE: Icon = Icon { w: 24., h: 24., sw: 2., round: true, parts: &[S(HEART)] };
static DV_LIKED: Icon = Icon { w: 24., h: 24., sw: 2., round: true, parts: &[F(HEART), S(HEART)] };
static DV_MIC: Icon = Icon { w: 24., h: 24., sw: 2., round: true, parts: &[SR(9., 3., 6., 11., 3.), S("M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")] };

impl App {
    pub fn trip_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::List(v) => {
                let name = match &v {
                    View::Playlist(id) => self.lib.playlist(id).map_or(String::new(), |p| p.name.clone()),
                    _ => "Liked songs".to_string(),
                };
                let songs = self.shown(&v); // (as it's shown: found, sorted — the page's listView)
                self.trip_menu(ctx, name, songs);
            }
            Act::Songs(name, songs) => self.trip_menu(ctx, name, songs),
            Act::Go(hours) => {
                if let Some(m) = self.trip.menu.take() {
                    self.trip_go(m.name, m.songs, hours);
                }
            }
            Act::Drive => self.drive_open(ctx),
            Act::Exit => self.drive_close(ctx),
        }
    }

    pub fn trip_msg(&mut self, m: Msg) {
        match m {
            Msg::More(name, own, more) => {
                self.trip.finding = self.trip.finding.saturating_sub(1);
                if more.is_empty() {
                    self.trip_say(format!("YouTube Music didn't answer: {name} alone, for now"), 2.8);
                }
                self.trip_keep(&name, [own, more].concat());
            }
        }
    }

    /// Settings › Drive mode: a row of its own (built), no choice of its to show.
    pub fn trip_row(&self, label: &str) -> Option<String> {
        (label == "Drive mode").then(String::new)
    }

    /// Its Start pressed: the panel closed, Drive mode open (false: not its row).
    pub fn trip_set(&mut self, ctx: &egui::Context, label: &str, v: &str) -> bool {
        if label != "Drive mode" || v != "Start" {
            return false;
        }
        self.drive_open(ctx);
        true
    }

    /// The tests' --do names of this part's: trip (the list page showing: its Road trip pressed), tripgo:0|1|3 (one of
    /// its menu's three), drive (Drive mode opened), driveexit (its Exit).
    pub fn trip_named(&self, name: &str, arg: &str) -> Option<Act> {
        match name {
            "trip" => match self.page.clone()? {
                v @ (View::Liked | View::Playlist(_)) => Some(Act::List(v)),
                _ => None,
            },
            "tripgo" => Some(Act::Go(arg.parse().ok()?)),
            "drive" => Some(Act::Drive),
            "driveexit" => Some(Act::Exit),
            _ => None,
        }
    }

    /// Its lines in the tests' log, after each --do step: the Road trip menu open (for which list, by which button),
    /// how many Road trips are looking for songs, and Drive mode as it's showing.
    pub fn trip_log(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(m) = &self.trip.menu {
            out.push(format!("   trip menu {} | {} songs | by {:.0},{:.0}", m.name, m.songs.len(), m.by.center().x, m.by.center().y));
        }
        if self.trip.finding > 0 {
            out.push(format!("   trip finding {}", self.trip.finding));
        }
        if let Some(d) = &self.trip.drive {
            let cur = self.pl.current.as_ref();
            let (t, dur) = self.clock();
            let line = self.lyrics_line();
            out.push(format!(
                "   drive {} | {} | {} −{} | up next {} | liked {} | playing {} | line {} | clock {} | home before {} | title gap {:.2}",
                cur.map_or("-", |c| c.title.as_str()),
                cur.map_or("-", |c| c.artist.as_str()),
                ui::mmss(t),
                ui::mmss((dur - t).max(0.)),
                if d.next.is_empty() { "-" } else { &d.next },
                cur.is_some_and(|c| self.lib.is_liked(&c.id)),
                self.playing,
                if line.is_empty() { "-" } else { &line },
                if d.clock.is_empty() { "-" } else { &d.clock },
                d.home,
                d.gap,
            ));
        }
        out
    }

    /// Drawn over the page or the player, before the other parts' overlays (the voice's listening, the toast, the window's
    /// buttons stay over it): the Road trip menu, and Drive mode over everything.
    pub fn trip_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        if self.menu.is_some() {
            self.trip.menu = None; // (a song's options opened: one menu at a time, as the page's)
        }
        self.trip_menu_draw(ui, c, acts);
        self.drive_draw(ui, c, acts);
    }

    /// Drive mode's keys, taken after what opens over it (a question of the voice's takes them first, as the page's top
    /// dialog does) and before the app's own: Space plays and pauses, the arrows change the song, Esc closes it; every
    /// other key does nothing. (One of its buttons with the keys, going round by Tab, takes Space: the page's.)
    pub fn trip_keys(&mut self, ctx: &egui::Context, acts: &mut Vec<crate::Act>) {
        if self.trip.drive.is_none() {
            return;
        }
        let held = ui::tabbing(ctx) && ctx.memory(|m| m.focused()).is_some(); // (going round by Tab: the page's)
        let keys = ctx.input_mut(|i| {
            use egui::Key::*;
            let k = [Space, ArrowRight, ArrowLeft, Escape].map(|k| i.key_pressed(k));
            i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
            k
        });
        for (k, (on, a)) in keys.into_iter().zip([crate::Act::Toggle, crate::Act::Next, crate::Act::Prev, crate::Act::Trip(Act::Exit)]).enumerate() {
            if on && !(held && k == 0) {
                acts.push(a);
            }
        }
    }

    /// Road trip's menu open, for which list (the phone's sheet); and its close.
    pub(crate) fn trip_asking(&self) -> Option<String> {
        self.trip.menu.as_ref().map(|m| m.name.clone())
    }
    pub(crate) fn trip_ask_shut(&mut self) {
        self.trip.menu = None;
    }

    /// Drive mode open (voice.rs: the header's mic doesn't glow over it; desktop.rs: the screen kept on).
    pub fn driving(&self) -> bool {
        self.trip.drive.is_some()
    }

    /// Drive mode over the whole window, its solid background faded in: nothing under it drawn (screen.rs) — the page
    /// or the player, the backdrop.
    pub fn drive_covers(&self) -> bool {
        self.trip.drive.as_ref().is_some_and(|d| self.t - d.at >= 0.3)
    }

    // ---------- Road trip ----------

    // its menu opened by the button pressed (where the press was; a test's or a voice's, at the window's top middle)
    fn trip_menu(&mut self, ctx: &egui::Context, name: String, songs: Vec<Track>) {
        let by = ctx.interaction_snapshot(|i| i.clicked).and_then(|id| ctx.read_response(id)).map(|r| r.rect);
        let by = by.unwrap_or_else(|| Rect::from_center_size(pos2(ctx.input(|i| i.content_rect()).center().x, 120.), egui::Vec2::ZERO));
        self.menu = None;
        self.trip.menu = Some(Menu { name, songs, by });
    }

    // the menu (the page's showMenu, as a song's options are drawn — pages.rs): by its button, kept on the screen
    fn trip_menu_draw(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let Some(by) = self.trip.menu.as_ref().map(|m| m.by) else { return };
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        let mw = (w - 16.).min(300.);
        // (inside its 1 px border and 8 px padding: the three items, 37.6 tall and 2 apart, then the note — .mi-note, the
        // label's face in its own case, 40 in from the items' edge as their words are, 10 short of their right)
        let note = txt(NOTE, 10.5, Fam::Mono, th.ink(0.5)).ls(0.02).lh(16.8).wrap(mw - 18. - 50.).galley(&c.p);
        let mh = 18. + 3. * 39.6 + 2. + note.size().y + 8.;
        let left = (by.right() - mw).min(w - mw - 8.).max(8.);
        let top = if by.bottom() + 6. + mh <= h - 8. { by.bottom() + 6. } else { (by.top() - 6. - mh).max(8.) };
        let r = Rect::from_min_size(pos2(left, top), vec2(mw, mh));
        // (pressed anywhere else: closed — the press still does what it lands on; Esc closes it)
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if esc || ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }).is_some_and(|at| !r.contains(at) && !by.contains(at)) {
            self.trip.menu = None;
            return;
        }
        let p = c.p.clone(); // (it comes in as one layer: smooth.rs)
        if !crate::themes::look::frost(c, &p, r, 16., 1.) {
            shadow(&p, r, 16., 30., 80., 0.6);
            p.rect_filled(r, 16., fade(th.bg, 0.96));
            p.rect_stroke(r, 16., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        ui.interact(r, egui::Id::unique("trip-menu"), Sense::CLICK | Sense::DRAG); // (nothing under it takes its presses)
        let mut y = r.top() + 9.;
        for (i, (words, hours)) in [("Just this list", 0), ("This list + 1 hour like it", 1), ("This list + 3 hours like it", 3)].into_iter().enumerate() {
            let ir = Rect::from_min_size(pos2(r.left() + 9., y), vec2(mw - 18., 37.6));
            y += 39.6;
            let hr = ui::hit(ui, &format!("trip-mi{i}"), ir, words);
            let on = ctx.animate_bool_with_time_and_easing(egui::Id::unique(("trip-mi-h", i)), hr.hovered(), crate::cursor::secs(0.2), ease); // (.mi's background, .2 s)
            p.rect_filled(ir, 10., fade(th.hair(), on));
            self.icons.paint(&p, &icons::CAR, pos2(ir.left() + 19., ir.center().y), 16., th.a);
            txt(words, 11., Fam::Mono, th.ink).max(ir.width() - 50.).paint(&p, pos2(ir.left() + 40., ir.center().y), Align2::LEFT_CENTER);
            if hr.clicked() {
                acts.push(crate::Act::Trip(Act::Go(hours)));
            }
        }
        p.galley(pos2(r.left() + 9. + 40., y + 2.), note, th.ink(0.5));
    }

    // the page's roadTrip: the list's songs (not a podcast's episodes); `hours` more like them looked for first
    fn trip_go(&mut self, name: String, tracks: Vec<Track>, hours: u32) {
        let own: Vec<Track> = tracks.into_iter().filter(|t| !t.title.is_empty() && t.ep.is_empty()).collect();
        if own.is_empty() {
            return;
        }
        if hours == 0 {
            return self.trip_keep(&name, own);
        }
        let span = if hours == 1 { "an hour".to_string() } else { format!("{hours} hours") };
        self.trip_say(format!("Road trip: finding {span} of songs like {name}…"), 9.);
        // (the radios of up to six of its songs, spread through it — their uploads as far as they're known here; and
        // how much each artist is liked, as Autoplay keeps it: radio.rs)
        let step = (own.len() / 6).max(1);
        let seeds: Vec<(Track, Vec<Yt>)> = own.iter().step_by(step).take(6).map(|t| (t.clone(), self.uploads.get(&t.id).cloned().unwrap_or_default())).collect();
        let v = self.store.json("netherflow.autoplay.mem");
        let v = v.as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or_else(|| v.clone());
        let taste: HashMap<String, f64> = v["taste"].as_object().map(|o| o.iter().filter_map(|(k, x)| Some((k.clone(), x.as_f64()?))).collect()).unwrap_or_default();
        self.trip.finding += 1;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let more = more(seeds, &own, hours as f64 * 3600., &taste);
            let _ = tx.send(crate::Msg::Trip(Msg::More(name, own, more)));
            ctx.request_repaint();
        });
    }

    // the rest of roadTrip: its playlist ("Road trip · …", the one made last time filled again), saved for offline
    // (saved.rs says it's downloading), how long it is, and its page — the library being open
    fn trip_keep(&mut self, name: &str, all: Vec<Track>) {
        let title: String = format!("Road trip · {name}").chars().take(80).collect();
        let id = match self.lib.playlists.iter().find(|p| p.name == title) {
            Some(p) => p.id.clone(),
            None => self.lib.new_playlist(&title, crate::epoch_ms()),
        };
        if let Some(p) = self.lib.playlists.iter_mut().find(|p| p.id == id) {
            p.tracks = all.clone();
        }
        self.keep_lib();
        let ctx = self.ctx.clone();
        let secs: f64 = all.iter().map(|t| t.dur).sum();
        let n = all.len();
        self.act(&ctx, crate::Act::Saved(crate::saved::Act::Save(all)));
        self.trip_say(format!("Road trip: {n} songs, {}, downloading. In the car, play \"{title}\"", length(secs)), 7.);
        if matches!(self.page, Some(View::Library | View::Liked | View::Playlist(_) | View::Saved | View::Explore | View::Smart(_))) {
            self.act(&ctx, crate::Act::Open(View::Playlist(id)));
        }
    }

    // a toast of its own, shown `secs` (the page's toast(text, ms))
    fn trip_say(&mut self, words: String, secs: f64) {
        self.note(format!("trip said {words}")); // (the tests' log: a download's own word may follow it at once)
        self.toast = Some((words, self.t, self.t + secs));
    }

    // ---------- Drive mode ----------

    pub(crate) fn drive_open(&mut self, ctx: &egui::Context) {
        if self.trip.drive.is_some() {
            return;
        }
        self.panel = None; // (from Settings: its panel closed first)
        self.menu = None;
        self.trip.menu = None;
        // full screen, if the window isn't already (then left so after) — not in the tests, whose window stays off
        // screen; the screen kept on while it's open: desktop.rs
        let full = !self.full && !self.o.offscreen;
        if full {
            self.act(ctx, crate::Act::Full); // (gliding there, as F does: main.rs's glide_press)
        }
        // (home under it once it covers the window — nothing of the stage drawn, and the controls never hidden: Hide
        // controls' sheet would take Drive mode's first press —; till then the page as it was, under it coming in: home's
        // first drawing on its first frame made it a long one, and changed what showed through — drive_draw)
        self.trip.drive = Some(Drive { at: self.t, full, home: self.home, x0: None, tick: f64::MIN, next: String::new(), clock: String::new(), gap: 0. });
    }

    pub fn drive_close(&mut self, ctx: &egui::Context) {
        let Some(d) = self.trip.drive.take() else { return };
        if d.full && self.full {
            self.act(ctx, crate::Act::Full);
        }
        self.home = d.home;
    }

    // the song Next would play now (the page's nextUp)
    pub(crate) fn drive_next(&mut self) -> Option<Track> {
        let pl = &mut self.pl;
        if let Some(t) = pl.up_next.first() {
            return Some(t.clone());
        }
        if pl.shuffling() {
            let cur = pl.current.as_ref().map(|c| c.id.clone());
            let pick = pl.shuffle_order().into_iter().next();
            return pick.or_else(|| pl.queue.iter().find(|t| pl.repeat == Repeat::All && Some(&t.id) != cur.as_ref()).cloned());
        }
        pl.queue.get(pl.qi + 1).or_else(|| pl.queue.first().filter(|_| pl.repeat == Repeat::All)).cloned()
    }

    // Drive mode, over the whole window (the page's #drive): #050505, white, the mood's accent; laid out as the page's
    // grid — one column, or (a window 720 tall or less) the song and its line left of the transport
    fn drive_draw(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        if self.trip.drive.is_none() {
            return;
        }
        let (ctx, th, w, h, pad) = (c.ctx.clone(), c.th, c.w, c.h, c.pad);
        if !self.home && self.drive_covers() {
            // (home now it covers the window — drive_open; a song begun meanwhile: its stage, once Drive mode's closed)
            if let Some(d) = &mut self.trip.drive {
                d.home = false;
            }
            self.home = true;
        }
        // what it shows four times a second: up next, the clock
        if self.trip.drive.as_ref().is_some_and(|d| self.t - d.tick >= 0.25) {
            let (next, clock) = (self.drive_next().map(|t| t.title).unwrap_or_default(), clock());
            if let Some(d) = &mut self.trip.drive {
                (d.tick, d.next, d.clock) = (self.t, next, clock);
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let Some(d) = &self.trip.drive else { return };
        let (next, clock) = (d.next.clone(), d.clock.clone());

        // (the dialog's backdrop black at once — the page's .drive::backdrop —, the page over it coming in as one layer:
        // smooth.rs)
        c.p.rect_filled(c.s, 0., Color32::BLACK);
        let p = c.p.clone();
        let white = Color32::WHITE;
        p.rect_filled(c.s, 0., Color32::from_rgb(5, 5, 5));
        // (nothing under it takes a press — but the window's edges, which still resize it); a swipe on it (moved more than
        // 90 across and more across than down, let go): left the next song, right the one before — not through a
        // question of the voice's open over it, which takes the drag as the page's modal dialog takes the pointer
        let block = if self.maxed { c.s } else { c.s.shrink(6. * (1. - self.full_k)) }; // (full screen: the glide's own way)
        // (Space plays or pauses — not the button with the keys — unless going round by Tab, and the arrows change the song
        // without moving the keys, as the page's; a box over it takes its own)
        if ctx.memory(|m| m.top_modal_layer()).is_some_and(|l| l.id == egui::Id::unique(("modal", "drive"))) {
            if !ui::tabbing(&ctx) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                acts.push(crate::Act::Toggle);
            }
            use egui::Key::*;
            if ctx.input(|i| [ArrowLeft, ArrowRight, ArrowUp, ArrowDown].into_iter().any(|k| i.key_pressed(k))) {
                ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
        }
        // (the page's dialog: the keys go in with it, to Exit first, and Tab stays in it — the window's edges still resize it)
        let ui = &mut self.kbd_modal(ui, "drive");
        let r = ui.interact(block, egui::Id::unique("drive"), Sense::CLICK | Sense::DRAG);
        if let Some(d) = &mut self.trip.drive {
            if r.drag_started() {
                d.x0 = ctx.input(|i| i.pointer.press_origin());
            }
            if r.drag_stopped() {
                if let (Some(a), Some(b)) = (d.x0.take(), ctx.input(|i| i.pointer.interact_pos())) {
                    let v = b - a;
                    if v.x.abs() > 90. && v.x.abs() > v.y.abs() * 1.5 {
                        acts.push(if v.x < 0. { crate::Act::Next } else { crate::Act::Prev });
                    }
                }
            }
        }

        // ---------- the sizes: the page's, by the window's ----------
        let (vw, vh, vmin) = (w / 100., h / 100., w.min(h) / 100.);
        let two = h <= 720. && w > h; // (a short, wide window: two columns)
        let tall = |px: f32, k: f32| if two { px.min(k * vh) } else { px };
        let (x0, x1, y0, y1) = (pad, w - pad, 22., h - 28.);
        let gap = 3. * vh;
        let cw = if two { (x1 - x0 - pad) / 2. } else { x1 - x0 }; // (a column's width)
        let top_h = 14. * 1.6 + 28. + 4.; // (Exit's: its words, 14 above and below them, its border)
        let line_px = (4. * vmin).clamp(22., 44.);
        let prog_h = 10.5 * 1.6; // (the times: labels — .lbl's 10.5 px over the row's own size, as the page has them)
        let btn = tall((22. * vw).clamp(84., 130.).min(0.26 * cw), 24.);
        let main = tall((34. * vw).clamp(120., 190.).min(0.38 * cw), 36.);
        let mgap = (5. * vw).clamp(18., 64.).min(0.05 * cw);
        let art = tall((26.7 * vw).min(96.).max((22. * vmin).min(260.)), 30.);
        let title_px = tall((9.5 * vw).clamp(24., 34.).max((7. * vmin).min(92.)), 7.5);
        let (artist_px, next_px) = ((2.4 * vmin).clamp(14., 22.), (1.9 * vmin).clamp(12., 17.));
        let (artist_gap, next_gap) = if two { (8., 8.) } else { (12., 14.) };

        // the line being sung (two lines' room, three at most — two under 850 tall)
        let line = self.lyrics_line();
        let line_lh = txt("Ag", line_px, Fam::Lyr(2), th.a).galley(&p).size().y;
        let line_g = clamped(&line, if h < 850. { 2 } else { 3 }, &|s| txt(s, line_px, Fam::Lyr(2), th.a).wrap(cw).galley(&p));
        let line_h = line_lh * line_g.rows.len().max(2) as f32;
        // the rows: the top, the song (what's left), its line, the timeline, the transport, the small buttons — or, in two
        // columns, the top, the song | the transport, its line | (the transport), the timeline, the small buttons
        let song_h = (y1 - y0 - top_h - line_h - prog_h - 52. - if two { 4. * gap } else { main + 5. * gap }).max(0.);
        let song_y = y0 + top_h + gap;
        let line_y = song_y + song_h + gap;
        let prog_y = line_y + line_h + gap;
        let (ctl, skip_y) = if two {
            (pos2(x0 + cw + pad + cw * 0.5, song_y + (song_h + gap + line_h) * 0.5), prog_y + prog_h + gap)
        } else {
            (pos2((x0 + x1) * 0.5, prog_y + prog_h + gap + main * 0.5), prog_y + prog_h + gap + main + gap)
        };

        // ---------- the top: the label, the clock in the middle, Exit (room right of it for the window's buttons) ----------
        let mid = y0 + top_h * 0.5;
        let dot = Rect::from_center_size(pos2(x0 + 4.5, mid), vec2(9., 9.));
        p.add(egui::epaint::RectShape::filled(dot, 4.5, th.a).with_blur_width(12.));
        p.circle_filled(dot.center(), 4.5, th.a);
        lbl("Drive mode", th.a).size(13.).paint(&p, pos2(x0 + 19., mid), Align2::LEFT_CENTER);
        let clock_px = (4. * vmin).clamp(22., 40.).min((7. * vw).max(16.));
        txt(&clock, clock_px, Fam::Lyr(0), white).ls(0.05).paint(&p, pos2((x0 + x1) * 0.5, mid), Align2::CENTER_CENTER);
        let exit = lbl("Exit", white).size(14.);
        let ew = exit.width(&p) + 56.;
        let er = Rect::from_min_size(pos2(x1 - 140. * (1. - self.full_k) - ew, y0), vec2(ew, top_h));
        p.rect_stroke(er, 999., Stroke::new(2., fade(white, 0.35)), StrokeKind::Inside);
        exit.paint(&p, er.center(), Align2::CENTER_CENTER);
        if ui::hit(ui, "dv-exit", er, "Exit").clicked() {
            acts.push(crate::Act::Trip(Act::Exit));
        }

        // ---------- the song: its cover, its name (three lines at most), its artist, what's up next ----------
        let cur = self.pl.current.clone();
        let title = cur.as_ref().map_or("", |t| t.title.as_str());
        let artist = cur.as_ref().map_or("", |t| t.artist.as_str());
        let sgap = (3. * vw).clamp(12., 36.);
        let (tx, tw) = (x0 + art + sgap, (cw - art - sgap).max(20.));
        // (a pair whose own space is narrow, Disco's: more room between the words — the page's .dv-title, its --ws)
        let title_g = clamped(title, 3, &|s| txt(s, title_px, Fam::Lyr(0), white).up().lh(title_px).ws(crate::fonts::now().ws).wrap(tw).galley(&p));
        if let Some(d) = &mut self.trip.drive {
            d.gap = word_gap(&title_g) / title_px;
        }
        let title_h = if title.is_empty() { 0. } else { title_g.size().y };
        let text_h = title_h + artist_gap + if artist.is_empty() { 0. } else { artist_px * 1.6 } + next_gap + if next.is_empty() { 0. } else { next_px * 1.6 };
        let mid = song_y + song_h * 0.5;
        let ar = Rect::from_min_size(pos2(x0, mid - art * 0.5), vec2(art, art));
        let mut room = 1;
        match cur.as_ref().and_then(|t| cover(&mut self.covers, &ctx, t, &mut room)) {
            Some(pic) => cover_at(&p, &th, ar, 14., Some(pic)),
            None => {
                p.rect_filled(ar, 14., Color32::from_gray(0x22));
            }
        }
        let mut y = mid - text_h * 0.5;
        if fonts_glow() && !title.is_empty() {
            // (a lit lyrics font, Neon's: the name glows in the accent — the page's text-shadow, a soft haze)
            for j in 0..12 {
                let a = j as f32 * std::f32::consts::TAU / 12.;
                p.add(egui::epaint::TextShape::new(pos2(tx, y) + vec2(a.cos(), a.sin()) * 0.15 * title_px, title_g.clone(), th.a).with_override_text_color(fade(th.a, 0.06)));
            }
        }
        p.galley(pos2(tx, y), title_g, white);
        y += title_h + artist_gap;
        if !artist.is_empty() {
            lbl(artist, fade(white, 0.7)).size(artist_px).max(tw).paint(&p, pos2(tx, y + artist_px * 0.8), Align2::LEFT_CENTER);
            y += artist_px * 1.6;
        }
        y += next_gap;
        if !next.is_empty() {
            let r = lbl("Up next | ", fade(white, 0.6)).size(next_px).paint(&p, pos2(tx, y + next_px * 0.8), Align2::LEFT_CENTER);
            lbl(&next, fade(th.a, 0.6)).size(next_px).w(500.).max((tw - r.width()).max(10.)).paint(&p, pos2(r.right(), y + next_px * 0.8), Align2::LEFT_CENTER);
        }

        // ---------- the line being sung ----------
        p.galley(pos2(x0, line_y), line_g, th.a);

        // ---------- how far it's got: the time, the bar, what's left ----------
        let (t, dur) = self.clock();
        let t = if dur > 0. { t.min(dur) } else { t };
        let pm = prog_y + prog_h * 0.5;
        let pgap = (4. * vw).clamp(8., 16.);
        let cr = lbl(&ui::mmss(t), white).paint(&p, pos2(x0, pm), Align2::LEFT_CENTER);
        let lr = lbl(&format!("−{}", ui::mmss((dur - t).max(0.))), white).paint(&p, pos2(x1, pm), Align2::RIGHT_CENTER);
        let bar = Rect::from_min_max(pos2(cr.right() + pgap, pm - 4.), pos2((lr.left() - pgap).max(cr.right() + pgap), pm + 4.));
        p.rect_filled(bar, 4., fade(white, 0.12));
        let k = if dur > 0. { (t / dur).clamp(0., 1.) as f32 } else { 0. };
        if k > 0. {
            let done = Rect::from_min_size(bar.min, vec2(bar.width() * k, 8.));
            // (its glow, the page's box-shadow 0 0 14px: seen only past the fill's end, the bar hiding what's outside it)
            let end = done.right();
            let reach = (bar.right() - 4. - end).clamp(0., 14.); // (short of the bar's round end)
            if reach > 0. {
                let mut m = egui::Mesh::default();
                for (v, a) in [(pos2(end, bar.top()), 0.22), (pos2(end + reach, bar.top()), 0.22 * (1. - reach / 14.)), (pos2(end + reach, bar.bottom()), 0.22 * (1. - reach / 14.)), (pos2(end, bar.bottom()), 0.22)] {
                    m.colored_vertex(v, fade(th.a, a));
                }
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                p.add(m);
            }
            fill(&p, done, th.b, th.a);
        }

        // ---------- the transport: previous, play / pause (the accent's), next ----------
        let row_w = 2. * btn + main + 2. * mgap;
        let playing = self.playing;
        for (x, d, id, name, ic, bg, col, a) in [
            (ctl.x - row_w * 0.5 + btn * 0.5, btn, "dv-prev", "Previous song", &DV_PREV, fade(white, 0.1), white, crate::Act::Prev),
            (ctl.x, main, "dv-play", "Play or pause", if playing { &DV_PAUSE } else { &DV_PLAY }, th.a, th.bg, crate::Act::Toggle),
            (ctl.x + row_w * 0.5 - btn * 0.5, btn, "dv-next", "Next song", &DV_NEXT, fade(white, 0.1), white, crate::Act::Next),
        ] {
            let r = Rect::from_center_size(pos2(x, ctl.y), vec2(d, d));
            let hr = ui::hit(ui, id, r, name);
            let k = if hr.is_pointer_button_down_on() { 0.94 } else { 1. }; // (pressed: a little smaller)
            p.circle_filled(r.center(), d * 0.5 * k, bg);
            self.icons.paint(&p, ic, r.center(), d * 0.46 * k, col);
            if hr.clicked() {
                acts.push(a);
            }
        }

        // ---------- the small buttons: back, Like, Speak (where there's speech recognition), forward ----------
        let jump = self.jump();
        let skip = format!("{jump} s");
        let can_like = cur.as_ref().is_some_and(|t| t.ep.is_empty()); // (a podcast's episode, an audiobook's chapter: no liking it)
        let liked = can_like && cur.as_ref().is_some_and(|t| self.lib.is_liked(&t.id));
        let mut small: Vec<(&str, String, &'static Icon, String, bool, crate::Act)> = vec![
            ("dv-back", format!("Back {jump} seconds"), &DV_BACK, skip.clone(), false, crate::Act::Skip(-(jump as f64))),
            ("dv-like", "Like this song".into(), if liked { &DV_LIKED } else { &DV_LIKE }, "Like".into(), false, crate::Act::Like),
            ("dv-voice", "Speak: a song, or what to do".into(), &DV_MIC, "Speak".into(), false, crate::Act::Voice(crate::voice::Act::Mic)),
            ("dv-fwd", format!("Forward {jump} seconds"), &DV_FWD, skip, true, crate::Act::Skip(jump as f64)),
        ];
        if !cfg!(windows) {
            small.remove(2);
        }
        // (24 in from each end, 12 apart; a phone too narrow for that: closer — 6 apart, 10 in at least — so none is cut off)
        let inner: Vec<f32> = small.iter().map(|s| 18. + 8. + lbl(&s.3, white).size(14.).width(&p)).collect();
        let n = inner.len() as f32;
        let tight = crate::ui::phone_now(&ctx) && inner.iter().sum::<f32>() + 48. * n + 12. * (n - 1.) > x1 - x0;
        let (pd, gap) = if tight { (((x1 - x0 - inner.iter().sum::<f32>() - 6. * (n - 1.)) / (2. * n)).clamp(10., 24.), 6.) } else { (24., 12.) };
        let laid: Vec<f32> = inner.iter().map(|i| pd + i + pd).collect();
        let mut x = (x0 + x1) * 0.5 - (laid.iter().sum::<f32>() + gap * (laid.len() - 1) as f32) * 0.5;
        for ((id, name, ic, words, words_first, a), bw) in small.into_iter().zip(laid) {
            let r = Rect::from_min_size(pos2(x, skip_y), vec2(bw, 52.));
            x += bw + gap;
            let like = id == "dv-like";
            let off = like && !can_like;
            let mut pb = p.clone();
            if off {
                pb.multiply_opacity(0.35);
            }
            let (bg, col) = if like && liked { (fade(th.a, 0.24), th.a) } else { (fade(white, 0.08), white) };
            pb.rect_filled(r, 999., bg);
            let (ix, wx) = if words_first { (r.right() - pd - 9., r.left() + pd) } else { (r.left() + pd + 9., r.left() + pd + 18. + 8.) };
            self.icons.paint(&pb, ic, pos2(ix, r.center().y), 18., col);
            lbl(&words, col).size(14.).paint(&pb, pos2(wx, r.center().y), Align2::LEFT_CENTER);
            let hr = ui::hit(ui, id, r, &name);
            if hr.clicked() && !off {
                acts.push(a);
            }
        }
    }
}

// ---------- tripMore: the songs like a list's ----------

// The songs like these, enough for `secs`: the radios of the seeds (up to six of the list's songs, spread through it;
// then of the songs found, once more, if that's not enough), ranked as Autoplay ranks — on a thread of its own.
fn more(seeds: Vec<(Track, Vec<Yt>)>, own: &[Track], secs: f64, taste: &HashMap<String, f64>) -> Vec<Track> {
    let mut taken: HashSet<String> = own.iter().map(search::song_key).collect();
    // (the list's language: the one most of its songs are in, the first of them on a tie)
    let langs: Vec<&str> = own.iter().map(uploads::song_lang).filter(|l| !l.is_empty()).collect();
    let lang = langs.iter().fold(("", 0), |best, &l| {
        let n = langs.iter().filter(|&&x| x == l).count();
        if n > best.1 { (l, n) } else { best }
    });
    let (mut out, mut recent, mut got, mut seeds) = (Vec::new(), Vec::new(), 0., seeds);
    for _ in 0..2 {
        if got >= secs || seeds.is_empty() {
            break;
        }
        // (each seed's upload — its own, or the first found for it — and that upload's radio, all asked at once)
        let lists: Vec<Vec<Cand>> = std::thread::scope(|sc| {
            let hs: Vec<_> = seeds
                .iter()
                .map(|(t, known)| {
                    sc.spawn(move || {
                        let id = if t.yt.is_empty() { uploads::videos_for(t, known).ok()?.into_iter().next()?.id } else { t.yt.clone() };
                        radio::radio(&id).ok().map(|r| r.0)
                    })
                })
                .collect();
            hs.into_iter().filter_map(|h| h.join().ok().flatten()).filter(|l| !l.is_empty()).collect()
        });
        let found = pick(&lists, &mut taken, lang.0, taste, &mut recent, &mut got, secs);
        seeds = found.iter().step_by(4).take(4).map(|c| (c.track(), Vec::new())).collect();
        out.extend(found.iter().map(Cand::track));
    }
    out
}

// From the radios that came: each song not taken yet (none of the list's, none twice), a minute to ten long, not a
// remix or a live take, in the list's language, the label's recording or its video — scored by how many of the radios
// have it and how near their start (10 down to 0, and 3 for being there), plus how much its artist is liked; then the
// best first, but an artist no closer than 4 songs, till there's enough.
fn pick(lists: &[Vec<Cand>], taken: &mut HashSet<String>, lang: &str, taste: &HashMap<String, f64>, recent: &mut Vec<String>, got: &mut f64, secs: f64) -> Vec<Cand> {
    let named = |c: &Cand| Track { title: c.title.clone(), artist: c.artist.clone(), album: c.album.clone(), ..Default::default() };
    let mut scored: Vec<(Cand, f64)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for l in lists {
        for (i, c) in l.iter().enumerate() {
            let s = named(c);
            let (k, cl) = (search::song_key(&s), uploads::song_lang(&s));
            if taken.contains(&k) || c.dur < 60. || c.dur > 600. || search::is_modded(&s) || !lang.is_empty() && !cl.is_empty() && !same_lang(lang, cl) || !c.kind.is_empty() && c.kind != "ATV" && c.kind != "OMV" {
                continue;
            }
            let n = *at.entry(k).or_insert_with(|| {
                scored.push((c.clone(), taste.get(&art_key(&c.artist)).copied().unwrap_or(0.)));
                scored.len() - 1
            });
            scored[n].1 += 10. * (1. - i as f64 / l.len() as f64) + 3.;
        }
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1)); // (a tie: the one met first)
    let mut ranked: Vec<Cand> = scored.into_iter().map(|x| x.0).collect();
    let mut found = Vec::new();
    while *got < secs && !ranked.is_empty() {
        let i = ranked.iter().position(|c| !recent.contains(&art_key(&c.artist))).unwrap_or(0);
        let c = ranked.remove(i);
        taken.insert(search::song_key(&named(&c)));
        *got += c.dur;
        recent.push(art_key(&c.artist));
        if recent.len() > 4 {
            recent.remove(0);
        }
        found.push(c);
    }
    found
}

// an artist's own name in a credit: the first one named (as radio.rs reads it)
fn art_key(artist: &str) -> String {
    search::flat(&search::first_artist(artist))
}

// (Marathi and Urdu sung are close kin of Hindi: not told apart — as radio.rs and uploads.rs have it)
fn same_lang(a: &str, b: &str) -> bool {
    let n = |x: &str| if matches!(x, "mr" | "ur") { "hi".to_string() } else { x.to_string() };
    n(a) == n(b)
}

// how long, as the page says it: "45 min", "1 h 12 min"
fn length(secs: f64) -> String {
    let mins = (secs / 60.).round() as u64;
    if mins >= 60 { format!("{} h {} min", mins / 60, mins % 60) } else { format!("{mins} min") }
}

// ---------- the drawing's helpers ----------

/// CSS's cubic-bezier(x1, y1, x2, y2) at x (0…1): where along the curve x is, found by halving; then its y.
pub(crate) fn bez(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let b = |s: f32, p1: f32, p2: f32| 3. * (1. - s) * (1. - s) * s * p1 + 3. * (1. - s) * s * s * p2 + s * s * s;
    let x = x.clamp(0., 1.);
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let m = (lo + hi) / 2.;
        if b(m, x1, x2) < x {
            lo = m;
        } else {
            hi = m;
        }
    }
    b((lo + hi) / 2., y1, y2)
}

/// The page's plain "ease" (an animation's or a transition's own when it names none): cubic-bezier(.25, .1, .25, 1).
pub(crate) fn ease(x: f32) -> f32 {
    bez(0.25, 0.1, 0.25, 1., x)
}

// words on `rows` lines at most, the last cut with "…" where there's more (the page's -webkit-line-clamp)
fn clamped(s: &str, rows: usize, lay: &dyn Fn(&str) -> Arc<Galley>) -> Arc<Galley> {
    let g = lay(s);
    if g.rows.len() <= rows {
        return g;
    }
    let cs: Vec<char> = s.chars().collect();
    let cut = |n: usize| format!("{}…", cs[..n].iter().collect::<String>().trim_end());
    let (mut lo, mut hi) = (0, cs.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if lay(&cut(mid)).rows.len() <= rows {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lay(&cut(lo))
}

// the room before a laid-out line's first space past the word before it (0: none, or no space)
fn word_gap(g: &Galley) -> f32 {
    let mut pairs = g.rows.iter().flat_map(|r| r.glyphs.windows(2));
    pairs.find(|w| w[1].chr == ' ').map_or(0., |w| w[1].pos.x - w[0].pos.x - w[0].advance_width)
}

// how far the song's got: the second accent to the first, rounded at both ends (the page's .dv-prog b)
fn fill(p: &egui::Painter, r: Rect, b: Color32, a: Color32) {
    let rad = r.height() * 0.5;
    if r.width() <= 2. * rad {
        p.rect_filled(r, rad, b);
        return;
    }
    let at = |x: f32| ui::mix(b, a, (x - r.left()) / r.width());
    let (l, rr) = (r.left() + rad, r.right() - rad);
    p.circle_filled(pos2(l, r.center().y), rad, at(l));
    p.circle_filled(pos2(rr, r.center().y), rad, at(rr));
    let mut m = egui::Mesh::default();
    for (v, col) in [(pos2(l, r.top()), at(l)), (pos2(rr, r.top()), at(rr)), (pos2(rr, r.bottom()), at(rr)), (pos2(l, r.bottom()), at(l))] {
        m.colored_vertex(v, col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

// the lyrics font in use lights its letters (Neon's)
fn fonts_glow() -> bool {
    crate::fonts::now().glow
}

// the time on this computer's clock, as the person's region writes it without seconds ("4:52 PM", "16:52": the page's
// toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }))
fn clock() -> String {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Globalization::{GetTimeFormatEx, TIME_FORMAT_FLAGS};
        let mut b = [0u16; 40];
        // (no locale named: the person's own; 2: TIME_NOSECONDS; no format: the region's own)
        let n = unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_FORMAT_FLAGS(2), None, PCWSTR::null(), Some(&mut b)) };
        if n > 1 {
            return String::from_utf16_lossy(&b[..n as usize - 1]);
        }
    }
    // (elsewhere the clock where the person is, 24-hour — Linux's: local_ms)
    let s = crate::local_ms() / 1000;
    format!("{}:{:02}", s / 3600 % 24, s / 60 % 60)
}


#[cfg(test)]
mod tests {
    use super::*;

    fn cand(id: &str, title: &str, artist: &str, dur: f64, kind: &str) -> Cand {
        Cand { id: id.into(), title: title.into(), artist: artist.into(), dur, kind: kind.into(), ..Default::default() }
    }

    #[test]
    fn ease_as_css_has_it() {
        // (CSS's "ease" is 80.2 % of the way at half its time; its ends are its ends)
        assert!(ease(0.).abs() < 1e-5 && ease(-1.).abs() < 1e-5);
        assert!((ease(1.) - 1.).abs() < 1e-5 && (ease(2.) - 1.).abs() < 1e-5);
        assert!((ease(0.5) - 0.8024).abs() < 1e-3);
        assert!((bez(0.2, 0.9, 0.2, 1., 0.25) - 0.8072).abs() < 1e-3);
    }

    #[test]
    fn length_as_the_page_says_it() {
        assert_eq!(length(0.), "0 min");
        assert_eq!(length(59. * 60. + 20.), "59 min");
        assert_eq!(length(3600.), "1 h 0 min");
        assert_eq!(length(72. * 60. + 10.), "1 h 12 min");
    }

    #[test]
    fn picks_as_trip_more_picks() {
        // (two radios: "Both" is in both, so it leads; the list's own song, a remix, a live take, one too short, one too
        // long and a fan's upload are left out; A's three songs come no closer than 4 apart while others are left)
        let a = vec![
            cand("v1", "Mine", "Own", 200., "ATV"),
            cand("v2", "Alpha", "A", 200., "ATV"),
            cand("v3", "Beta", "A", 200., "ATV"),
            cand("v4", "Gamma (Remix)", "B", 200., "ATV"),
            cand("v5", "Delta", "C", 30., "ATV"),
            cand("v6", "Epsilon", "D", 700., "ATV"),
            cand("v7", "Zeta", "E", 200., "UGC"),
            cand("v8", "Eta", "A", 200., "OMV"),
        ];
        let b = vec![cand("w1", "Both", "F", 200., "ATV"), cand("w2", "Theta", "G", 200., ""), cand("w3", "Iota (Live)", "H", 200., "ATV"), cand("v2", "Alpha", "A", 200., "ATV")];
        let mut taken: HashSet<String> = [search::song_key(&Track { title: "Mine".into(), artist: "Own".into(), ..Default::default() })].into();
        let (mut recent, mut got) = (Vec::new(), 0.);
        let found = pick(&[a.clone(), b.clone()], &mut taken, "", &HashMap::new(), &mut recent, &mut got, 1e9);
        let names: Vec<&str> = found.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(names, ["Alpha", "Both", "Theta", "Beta", "Eta"]);
        assert_eq!(got, 1000.);
        // (enough: it stops once there's as much as was asked for; an artist liked comes first)
        let (mut taken, mut recent, mut got) = (HashSet::new(), Vec::new(), 0.);
        let taste = HashMap::from([(art_key("G"), 50.)]);
        let found = pick(&[a, b], &mut taken, "", &taste, &mut recent, &mut got, 350.);
        assert_eq!(found.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Theta", "Alpha"]);
    }
}
