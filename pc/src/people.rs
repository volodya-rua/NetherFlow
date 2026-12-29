// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// With your people: Discord status (the song playing, on the person's Discord profile), sharing a playlist (its link
// and QR code; a shared link opened here), Listen together (people/together.rs). Playlists edited together and Mix with
// a friend: collab.rs. Sync: sync.rs. This file is that part's own — its presses, what its threads say back, what
// it remembers, and the places the rest of the app calls (main.rs, screen.rs, pages.rs, settings.rs, find.rs).
//
// The relay these talk to is the person's real, live service, and Discord is the real app on their PC: no test run
// (off screen, --demo, --net, --profile) ever reaches either. The relay is asked only through net::* — its WebSocket
// opened at net::at's address (the tests' stand-in, or nowhere); Discord, in a test run, is a pretend one (people/discord.rs).
mod discord;
pub(crate) mod draw; // (draw, pack and qr: Sync's too — sync.rs)
pub(crate) mod pack;
pub(crate) mod qr;
pub(crate) mod relay;
pub(crate) mod share; // (bridge.rs: a link of the app's page pasted in Search or Import)
pub(crate) mod together;
pub(crate) mod knock; // (Listen together requests: from a friend's press on your Discord status)

use crate::model::Track;
use crate::App;
use eframe::egui;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

/// What a press of this part's does: Act::People(..) in a screen's `acts`, done in people_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// A list's Share button (Liked songs, a playlist): its link and code made, the share sheet shown.
    Share(crate::View),
    /// A link of the app's page opened (a shared playlist's, a song's own, a Listen together room's).
    Open(String),
    /// The share sheet's buttons.
    SheetClose,
    SheetStop,
    SheetSave,
    SheetCopy,
    /// Listen together's panel opened; its buttons: Start a session (a test run may give its code), Join (with a
    /// code), End the session or Leave, a reaction, Copy (the code), Scan the code; the name kept.
    TgPanel,
    TgStart(Option<String>),
    TgJoin(String),
    TgLeave,
    TgReact(usize),
    TgEmoji(String), // (an emoji of the picker pressed: into your row, or out of it — together.rs)
    TgCopy,
    TgLink, // (its link, for a friend who hasn't NetherFlow open: spread/together.rs)
    TgScan,
    TgName(String),
    /// Listen together requests' popups (knock.rs): the requester's Yes, Not now, Cancel, OK; the sharer's Accept, Reject.
    KnockYes,
    KnockNo,
    KnockCancel,
    KnockOk,
    KnockAccept,
    KnockReject,
}

/// What its threads say back: sent as `self.tx.send(crate::Msg::People(..))` (then `ctx.request_repaint()`), taken in people_msg.
pub enum Msg {
    /// A quarter of a second went by (while something of this part's needs the time: see wake).
    Tick,
    /// What Discord was just sent, in a few words.
    Discord(String),
    /// A list's link and code made: its sheet, and a short link made just now (what it holds, then its id, key and
    /// delete token: kept here, for Stop sharing).
    Shared(Sheet, Option<(String, share::Made)>),
    /// Stop sharing: done or not (what the link held: forgotten here when it's done).
    Stopped(String, bool),
    /// Save QR's card saved (where), or why not.
    SavedQr(Result<std::path::PathBuf, String>),
    /// A link read (the link, then its list and its songs as the app's, or why not).
    Read(String, Result<(share::Read, Vec<Track>), String>),
    /// Listen together, its connection (which one: a late one from a session left is let go): up (on which relay, its key
    /// with it) or not; a message from someone else in it, opened; dropped.
    TgUp(u32, Result<(relay::Conn, usize, Vec<u8>), String>),
    TgIn(u32, Value),
    TgDropped(u32),
    /// Listen together requests' lines (knock.rs).
    Knock(knock::KMsg),
}

/// The share sheet (the page's qrShare dialog): what's shared, its link, its code, how many of the songs the code
/// holds; a short link made here can be stopped (pressed once: until when a second press stops it).
pub struct Sheet {
    pub name: String,
    pub link: String,
    pub modules: Vec<Vec<bool>>,
    pub n: usize,
    pub total: usize,
    pub ours: bool,
    pub sure: f64,
    pub stopping: bool,
    pub at: f64,
}

/// What it remembers while the app runs: App.people.
#[derive(Default)]
pub struct State {
    // the thread that sends Tick, while it's wanted (its flag put out: it stops)
    wake: Option<Arc<AtomicBool>>,
    // Discord status: on; the thread that talks to Discord; the song it was last given (the page's presLast), when
    // that was last looked at, and what the thread said it sent (the tests' log: how many, and the last)
    discord: bool,
    pres: Option<mpsc::Sender<Option<Value>>>,
    pres_last: String,
    pres_at: f64,
    pres_said: (usize, String),
    // sharing: the sheet open; a list's link being made (one at a time); the tests' log: the last link shown, the last
    // link opened and what came of it
    pub(crate) sheet: Option<Sheet>,
    making: bool,
    shown: String,
    opened: String,
    // Listen together; its reactions drawn this frame already (under its panel)
    pub(crate) tg: together::Tg,
    pub(crate) floated: bool,
    // Listen together requests
    knock: knock::Knock,
}

/// The short links made here (the page's netherflow.shares): by what they hold (the first 32 of its packed songs' SHA-256
/// in hex), each one's id, key, delete token and when it was made — the same list shared again unchanged is the same link.
const SHARES: &str = "netherflow.shares";

impl App {
    /// A test run: never the real Discord, never the person's own clipboard or folders. (Not told by --profile: the
    /// person's own app may run with one — its status went to the pretend one, its links to no clipboard)
    fn people_test(&self) -> bool {
        self.o.offscreen || self.o.demo || self.o.net.is_some() || self.o.mute
    }

    // the thread that wakes this part four times a second, kept only while something needs the time
    fn people_wake(&mut self) {
        let tg = &self.people.tg;
        let want = self.people.discord || tg.role != together::Role::Off || tg.coming != together::Role::Off || self.knock_busy();
        match (&self.people.wake, want) {
            (None, true) => {
                let (flag, tx, ctx) = (Arc::new(AtomicBool::new(true)), self.tx.clone(), self.ctx.clone());
                self.people.wake = Some(flag.clone());
                std::thread::spawn(move || {
                    while flag.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        if tx.send(crate::Msg::People(Msg::Tick)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                });
            }
            (Some(flag), false) => {
                flag.store(false, Ordering::Relaxed);
                self.people.wake = None;
            }
            _ => {}
        }
    }

    // Discord's "Now playing" (the page's presence, every 2 s): the song while it plays, with its cover, how far in,
    // and a Listen on NetherFlow button; nothing while paused. Sent when it changes.
    fn people_presence(&mut self) {
        let (t, d) = self.clock();
        let on = self.about_agreed() && self.people.discord && self.playing && d > 0. && self.status != "● loading" && !self.stuck();
        let cur = self.pl.current.clone().filter(|_| on);
        let start = ((crate::epoch_ms() as f64 - t * 1000.) / 1000.).round() as i64 * 1000;
        // (requests heard: the button carries the door's code and your name — knock.rs)
        let knock = self.knock_code().map(|k| (k.to_string(), self.knock_me()));
        let key = cur.as_ref().map_or(String::new(), |c| format!("{}|{}|{knock:?}", c.id, (start as f64 / 3000.).round()));
        if key == self.people.pres_last {
            return;
        }
        self.people.pres_last = key;
        let w = cur.and_then(|c| {
            // (the button opens the song's own link — a one-song share link: the song in the link itself, nothing kept
            // anywhere — for a song of the catalogue's or an upload; a file's: the website)
            let song = c.id.starts_with("yt:") || c.id.starts_with("q:") || c.id.parse::<u64>().is_ok_and(|n| n > 0);
            let url = Some(share::long_link(&share::packed(&c.title, crate::search::country(), std::slice::from_ref(&c), ",\"o\":1"))).filter(|u| song && u.len() <= 512).unwrap_or_default();
            let url = knock.as_ref().and_then(|(k, n)| crate::links::listen_url(&url, k, n)).unwrap_or(url);
            let art = if c.art.starts_with("https:") { crate::search::art_url(&c.art, 300) } else { String::new() };
            discord::checked(&json!({ "title": c.title, "artist": c.artist, "album": c.album, "art": art, "start": start, "end": start + (d * 1000.).round() as i64, "url": url }))
        });
        if self.people.pres.is_none() {
            if w.is_none() {
                return; // (nothing to show and nobody told yet: Discord is left alone)
            }
            // (a stand-in of its pipe, named: the real way, to that one alone — discord.rs)
            let stand_in = std::env::var_os("NETHERFLOW_DISCORD_PIPE").is_some();
            let to = if self.people_test() && !stand_in { discord::To::Pretend(self.o.profile.as_ref().map(|p| p.join("discord-pipe.bin"))) } else { discord::To::Discord };
            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
            self.people.pres = Some(discord::start(to, move |line| {
                let _ = tx.send(crate::Msg::People(Msg::Discord(line)));
                ctx.request_repaint();
            }));
        }
        if let Some(p) = &self.people.pres {
            let _ = p.send(w);
        }
    }

    /// Once, as the app starts: what was kept is read back (self.store).
    pub fn people_start(&mut self) {
        self.people.discord = self.store.get("netherflow.discord") == "On";
        self.people.knock.on = self.store.get("netherflow.knockreq") != "Off";
        let name = self.store.get("netherflow.tgname");
        self.people.tg.name = if name.is_empty() { format!("Listener {}", 10 + pack::random(1)[0] as u32 % 90) } else { name.to_string() };
        self.people_wake();
    }

    pub fn people_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Share(v) => self.people_share(&v),
            Act::Open(link) => {
                self.people_open_shared(ctx, &link);
            }
            Act::SheetClose => self.people.sheet = None,
            Act::SheetCopy => {
                let Some(s) = &self.people.sheet else { return };
                #[cfg(target_os = "android")]
                crate::android::to_kotlin("share", &s.link); // (and the phone's own Share, to send it on: android.rs)
                if !self.people_test() {
                    ctx.copy_text(s.link.clone()); // (a test run: the person's own clipboard left alone)
                }
                self.say("Link copied");
            }
            Act::SheetSave => self.people_save_qr(ctx),
            // (twice, as Delete: whoever has the link can't open it any more)
            Act::SheetStop => {
                let t = self.t;
                let Some(s) = &mut self.people.sheet else { return };
                if s.stopping || !s.ours {
                    return;
                }
                if t >= s.sure {
                    s.sure = t + 4.;
                    return;
                }
                (s.stopping, s.sure) = (true, 0.);
                let id = match share::kind(&s.link) {
                    Some(share::Kind::Short(id, _)) => id,
                    _ => String::new(),
                };
                let kept = self.store.json(SHARES).as_object();
                let had = kept.and_then(|m| m.iter().find(|(_, k)| k["id"] == id.as_str())).map(|(what, k)| (what.clone(), k["del"].as_str().unwrap_or("").to_string()));
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let ok = had.as_ref().is_some_and(|(_, del)| share::delete_short(&id, del));
                    let _ = tx.send(crate::Msg::People(Msg::Stopped(had.map_or(String::new(), |h| h.0), ok)));
                    ctx.request_repaint();
                });
            }
            Act::TgPanel => (self.panel, self.scroll) = (Some(crate::Panel::Together), 0.),
            Act::TgStart(code) => self.tg_start(code),
            Act::TgJoin(code) => self.tg_join(&code),
            Act::TgLeave => self.tg_leave(false),
            Act::TgReact(i) => {
                if let Some(e) = self.tg_reacts().get(i) {
                    self.tg_react(&e.clone()); // (one of your own row: any emoji goes as itself)
                }
            }
            Act::TgEmoji(e) => self.tg_emoji(&e),
            Act::TgCopy => {
                if !self.people_test() {
                    ctx.copy_text(together::show(&self.people.tg.code));
                }
                self.say("Code copied");
            }
            Act::TgLink => {
                if !self.people_test() {
                    ctx.copy_text(format!("{}t.{}", share::SHARE_URL, self.people.tg.code));
                }
                self.say("Link copied");
            }
            Act::TgScan => self.scan_do(crate::bridge::scan::Do::Open(crate::bridge::scan::Mode::Together)), // (the page's openScan('together'))
            Act::KnockYes | Act::KnockNo | Act::KnockCancel | Act::KnockOk | Act::KnockAccept | Act::KnockReject => self.knock_act(&a),
            // (left empty: the name kept before, as the page's)
            Act::TgName(n) => {
                let n: String = n.trim().chars().take(30).collect();
                if n.is_empty() {
                    let kept = self.store.get("netherflow.tgname");
                    self.people.tg.name = if kept.is_empty() { "Listener".into() } else { kept.to_string() };
                } else {
                    self.store.set("netherflow.tgname", n.as_str());
                    self.people.tg.name = n;
                    self.tg_named();
                }
            }
        }
    }

    pub fn people_msg(&mut self, m: Msg) {
        match m {
            Msg::Tick => {
                if self.people.discord && self.t - self.people.pres_at >= 2. {
                    self.people.pres_at = self.t;
                    self.people_presence();
                }
                self.tg_tick();
                self.knock_tick();
            }
            Msg::Knock(m) => self.knock_msg(m),
            Msg::TgUp(gen, r) => self.tg_up(gen, r),
            Msg::TgIn(gen, m) => self.tg_in(gen, m),
            Msg::TgDropped(gen) => self.tg_dropped(gen),
            // (Discord's READY: the name it knows you by, the one a friend's request popup shows)
            Msg::Discord(line) if line.starts_with("ready ") => {
                self.people.knock.discord_name = knock::name(&json!(line[6..])).unwrap_or_default();
                self.note(format!("discord {line}"));
            }
            Msg::Discord(line) => {
                self.note(format!("discord sent {line}"));
                self.people.pres_said = (self.people.pres_said.0 + 1, line);
            }
            Msg::Shared(mut s, made) => {
                self.people.making = false;
                let mut kept = self.store.json(SHARES).as_object().cloned().unwrap_or_default();
                if let Some((what, m)) = made {
                    kept.insert(what, json!({ "id": m.id, "key": m.key, "del": m.del, "at": crate::epoch_ms() as u64 }));
                    // (the latest 300)
                    let mut by: Vec<(u64, String)> = kept.iter().map(|(k, v)| (v["at"].as_u64().unwrap_or(0), k.clone())).collect();
                    by.sort();
                    for (_, k) in by.iter().take(by.len().saturating_sub(300)) {
                        kept.remove(k);
                    }
                    self.store.set(SHARES, Value::Object(kept.clone()));
                }
                s.ours = kept.values().any(|k| k["id"].as_str().is_some_and(|id| s.link.contains(&format!("#s.{id}."))));
                s.at = self.t;
                self.people.shown = s.link.clone();
                self.people.sheet = Some(s);
            }
            Msg::Stopped(what, ok) => {
                if ok {
                    let mut kept = self.store.json(SHARES).as_object().cloned().unwrap_or_default();
                    kept.remove(&what);
                    self.store.set(SHARES, Value::Object(kept));
                    self.people.sheet = None;
                    self.say("Stopped sharing: that link no longer opens");
                } else {
                    if let Some(s) = &mut self.people.sheet {
                        s.stopping = false;
                    }
                    self.say("Couldn't stop sharing: check the connection");
                }
            }
            Msg::Read(link, r) => self.people_read(&link, r),
            Msg::SavedQr(r) => match r {
                Ok(path) => self.say(crate::stats::saved_to(&path)),
                Err(e) => self.say(format!("Couldn't save the card: {e}")),
            },
        }
    }

    // Save QR (the page's qrSave): a card to post or send — the list's name, its code, how to use it. Its words laid out
    // here by the screen's own text engine; drawn and saved on a thread of its own, where Your stats' card goes (Pictures,
    // numbered beside one already there; a test run: its own folder) — the page's computer download, netherflow-playlist.png
    fn people_save_qr(&mut self, ctx: &egui::Context) {
        use crate::ui::Fam;
        let Some(s) = &self.people.sheet else { return };
        let ppp = ctx.pixels_per_point();
        let p = egui::Painter::new(ctx.clone(), egui::LayerId::background(), egui::Rect::EVERYTHING);
        // (the canvas's fillText: words in a face, its size in pixels and weight, cut to a width with "…")
        let lay = |s: &str, fam: Fam, size: f32, weight: f32, cut: f32| crate::ui::txt(s, size / ppp, fam, egui::Color32::WHITE).ls(0.).w(weight).max(cut / ppp).galley(&p);
        let scan = lay("SCAN IT WITH YOUR PHONE CAMERA", Fam::Mono, 28., 500., f32::INFINITY);
        let words = vec![
            (lay("NETHERFLOW | A PLAYLIST FOR YOU", Fam::Mono, 30., 600., f32::INFINITY), [80., 120.], 0.7),
            (lay(&s.name, Fam::Poster, 96., 400., 920.), [76., 236.], 1.),
            (lay(&crate::ui::many(s.total, "song").to_uppercase(), Fam::Mono, 32., 600., f32::INFINITY), [82., 296.], 0.75),
            (scan.clone(), [540. - scan.size().x * ppp * 0.5, 1250.], 0.7),
        ];
        // (the glyphs' pictures, as they are now that every word above is laid out)
        let (a, b, modules, atlas) = (self.pal[1], self.pal[2], s.modules.clone(), ctx.fonts(|f| f.image()));
        let dir = if self.people_test() { Some(self.o.profile.clone().unwrap_or_else(std::env::temp_dir)) } else { crate::stats::pictures() };
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = (|| -> Result<std::path::PathBuf, String> {
                let dir = dir.ok_or("there's no Pictures folder")?;
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let path = (0..).map(|n| dir.join(if n == 0 { "netherflow-playlist.png".into() } else { format!("netherflow-playlist ({n}).png") })).find(|p| !p.exists()).unwrap_or_default();
                draw::qr_card(a, b, &modules, &words, &atlas, ppp).save(&path).map_err(|e| e.to_string())?;
                Ok(path)
            })();
            let _ = tx.send(crate::Msg::People(Msg::SavedQr(r)));
            ctx.request_repaint();
        });
    }

    // A list's Share: its link (a short one, made on the relay, or the same one again; the relay out of reach, the long
    // one) and its code, made off the screen's thread — then the sheet (the page's sharePlaylist).
    fn people_share(&mut self, v: &crate::View) {
        let (name, tracks) = match v {
            crate::View::Liked => ("Liked songs".to_string(), self.lib.liked.clone()),
            crate::View::Playlist(id) => match self.lib.playlist(id) {
                Some(p) => (p.name.clone(), p.tracks.clone()),
                None => return,
            },
            _ => return,
        };
        if tracks.is_empty() || self.people.making {
            return;
        }
        self.people.making = true;
        let store = crate::search::country().to_string();
        let z = share::packed(&name, &store, &tracks, "");
        // (the same list shared again, unchanged: the same link, nothing put again — till 300 days on, well before it goes)
        let what = pack::sha256hex(&z)[..32].to_string();
        let k = &self.store.json(SHARES)[&what];
        let had = k["id"].as_str().filter(|_| crate::epoch_ms() as f64 - k["at"].as_f64().unwrap_or(0.) < 300. * 864e5).map(|id| share::Made::link(id, k["key"].as_str().unwrap_or("")));
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let made = if had.is_some() { None } else { share::put_short(&z) };
            let link = had.or_else(|| made.as_ref().map(|m| share::Made::link(&m.id, &m.key))).unwrap_or_else(|| share::long_link(&z));
            // (too many songs for one code: the most that fit, the link keeps them all)
            let (n, code) = if link.len() > share::QR_MAX { share::fit_qr(&name, &store, &tracks, "") } else { (tracks.len(), link.clone()) };
            let s = Sheet { modules: qr::qr(&code).unwrap_or_default(), name, link, n, total: tracks.len(), ours: false, sure: 0., stopping: false, at: 0. };
            let _ = tx.send(crate::Msg::People(Msg::Shared(s, made.map(|m| (what, m)))));
            ctx.request_repaint();
        });
    }

    /// A link of the app's page opened — pasted in Search, scanned, Discord's button (the door for the part that reads
    /// what's pasted): a shared playlist's made into a playlist here, a song's own played. False: not one of the app's
    /// links (nothing done).
    pub fn people_open_shared(&mut self, ctx: &egui::Context, link: &str) -> bool {
        let _ = ctx;
        let Some(link) = crate::links::own(link) else { return false };
        self.phone.low = true; // (a phone's song page down: what the link opens is seen — a song's own: the player up, below)
        if link.is_empty() || crate::links::is_link(&link) {
            self.open_nf_link(&link);
            return true;
        }
        match share::kind(&link) {
            None => {
                self.phone.low = false;
                return false;
            }
            // (a session's link: the player, its panel open, joining it — a session already on, left first)
            Some(share::Kind::Together(code)) => {
                (self.page, self.panel, self.scroll) = (None, Some(crate::Panel::Together), 0.);
                self.tg_join(&code);
            }
            Some(share::Kind::Collab(code)) => self.collab_join(&code), // (a playlist edited together's: collab.rs)
            Some(k) => {
                // (a song's own link has its song in it: no need to ask anyone to know it's one)
                let one = matches!(k, share::Kind::Long(_)) && share::read(&link).is_ok_and(|r| r.one);
                self.phone.low = !one;
                // (made into a playlist here before: that one open at once, and the link read meanwhile for what's new)
                match self.lib.playlists.iter().find(|p| !one && share::after_hash(&p.src).is_some() && share::after_hash(&p.src) == share::after_hash(&link)).map(|p| (p.id.clone(), p.name.clone())) {
                    Some((id, name)) => {
                        let ctx = self.ctx.clone();
                        self.act(&ctx, crate::Act::Open(crate::View::Playlist(id)));
                        self.say(format!("{name}: looking for new songs in it…"));
                    }
                    None => self.say(if one { "Opening the song…" } else { "Reading the playlist…" }),
                }
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let r = share::read(&link).map(|r| {
                        let t = share::tracks(&r);
                        (r, t)
                    });
                    let _ = tx.send(crate::Msg::People(Msg::Read(link, r)));
                    ctx.request_repaint();
                });
            }
        }
        true
    }

    // A link read (the page's importPlaylistNow, said in its words): a new playlist of its songs, opened — its link kept
    // with it; one made from this link before: the songs it lacks added to it (opened already), not a second copy; a
    // song's own link: the song plays.
    // ponytail: what it lacks, by the song's id (the page's: by its name and first artist too); a blend's link comes in
    // mixed with your own taste first (Mix with a friend: collab.rs)
    fn people_read(&mut self, link: &str, r: Result<(share::Read, Vec<Track>), String>) {
        let (r, tracks) = match r {
            Ok(x) => x,
            Err(e) => {
                self.say(match e.as_str() {
                    "gone" => "That shared playlist is gone",
                    "fetch failed" => "Couldn't reach it: check the connection and try again",
                    _ => "That playlist link is cut short or broken",
                });
                self.people.opened = e;
                return;
            }
        };
        let (r, tracks) = self.collab_blend_with(r, tracks); // (a friend's mix link: their taste with yours — collab.rs)
        if r.one {
            let Some(t) = tracks.into_iter().next() else {
                return self.say(if r.songs.is_empty() { "Couldn't open that song: its link is broken" } else { "Couldn't get that song from Apple Music" });
            };
            self.people.opened = format!("song {}", t.title);
            if let Some(t) = self.pl.play_list(&[t], 0) {
                if !crate::phone::on() {
                    self.page = None; // (a phone's stays under its player: another page there takes that down again — start_page)
                }
                self.start(t, 0.);
                self.phone.open = crate::phone::on() && self.open_player(); // (what the link opened: a phone's player, up over the page)
            }
            return;
        }
        if tracks.is_empty() {
            return self.say(if r.songs.is_empty() { "That playlist looks empty (or private)" } else { "None of its songs could be found here" });
        }
        if let Some(p) = self.lib.playlists.iter().find(|p| share::after_hash(&p.src).is_some() && share::after_hash(&p.src) == share::after_hash(link)) {
            let id = p.id.clone();
            let (added, name) = self.lib.add(&id, &tracks).unwrap_or_default();
            self.keep_lib();
            self.store.soon();
            self.people.opened = format!("{name} again (+{added})");
            return self.say(match added {
                0 => format!("{name}: nothing new in it"),
                1 => format!("{name}: 1 new song added"),
                _ => format!("{name}: {added} new songs added"),
            });
        }
        let id = self.lib.new_playlist(&r.name, crate::epoch_ms());
        if let Some(p) = self.lib.playlists.iter_mut().find(|p| p.id == id) {
            p.src = link.to_string();
        }
        self.lib.add(&id, &tracks);
        self.keep_lib();
        self.store.soon();
        let n = self.lib.playlist(&id).map_or(0, |p| p.tracks.len());
        self.people.opened = format!("{} ({n})", r.name);
        self.say(format!("Imported {}: {}, ready to play", r.name, crate::ui::many(n, "song")));
        let ctx = self.ctx.clone();
        self.act(&ctx, crate::Act::Open(crate::View::Playlist(id)));
    }

    /// A song starts (a file's or a found one's), from `at` seconds into it.
    pub fn people_song(&mut self, t: &Track, _at: f64) {
        self.people.tg.song = Some(t.clone()); // (Listen together: what a guest's own pick leaves playing)
    }

    /// A Settings row of this part's (settings.rs, ROWS): its choice in force. None: not one of its rows, or not
    /// built — the row stays dim and says "not built yet".
    pub fn people_row(&self, label: &str) -> Option<String> {
        match label {
            "Discord status" => Some(if self.people.discord { "On" } else { "Off" }.into()),
            "Listen together requests" => Some(if self.people.knock.on { "On" } else { "Off" }.into()),
            _ => None,
        }
    }

    /// A choice pressed on one of its rows: done and kept (false: not one of its rows).
    pub fn people_set(&mut self, ctx: &egui::Context, label: &str, v: &str) -> bool {
        match label {
            "Discord status" => {
                self.people.discord = v == "On";
                self.store.set("netherflow.discord", if self.people.discord { "On" } else { "" });
                self.people.pres_last = "-".into();
                self.people.pres_at = self.t;
                self.people_presence();
                self.people_wake();
            }
            "Listen together requests" => {
                self.people.knock.on = v == "On";
                self.store.set("netherflow.knockreq", if self.people.knock.on { "" } else { "Off" });
                self.people.pres_last = "-".into();
                self.knock_tick();
                self.people_presence();
                self.people_wake();
            }
            _ => return false,
        }
        true
    }

    /// The tests' --do names of this part's (`name:arg`): the press each stands for. None: not one of them.
    /// (share: the open list's Share; openlink:<a link>: a link opened, as if pasted; sheet:close|stop|copy|save;
    /// together: its panel; tg:start[=code]|join=code|leave|react=0…5|copy|link|scan|name=a name)
    pub fn people_named(&self, name: &str, arg: &str) -> Option<Act> {
        let (verb, val) = arg.split_once('=').unwrap_or((arg, ""));
        Some(match (name, verb) {
            ("share", _) => Act::Share(self.page.clone()?),
            ("openlink", _) => Act::Open(arg.to_string()),
            ("sheet", "close") => Act::SheetClose,
            ("sheet", "stop") => Act::SheetStop,
            ("sheet", "copy") => Act::SheetCopy,
            ("sheet", "save") => Act::SheetSave,
            ("together", _) => Act::TgPanel,
            ("tg", "start") => Act::TgStart(Some(val.to_string()).filter(|v| !v.is_empty())),
            ("tg", "join") => Act::TgJoin(val.to_string()),
            ("tg", "leave") => Act::TgLeave,
            ("tg", "react") => Act::TgReact(val.parse().ok()?),
            ("tg", "emoji") => Act::TgEmoji(together::PICK.get(val.parse::<usize>().ok()?)?.to_string()), // ("tg:emoji=n": the picker's nth)
            ("tg", "copy") => Act::TgCopy,
            ("tg", "link") => Act::TgLink,
            ("tg", "scan") => Act::TgScan,
            ("tg", "name") => Act::TgName(val.to_string()),
            ("knock", "yes") => Act::KnockYes,
            ("knock", "no") => Act::KnockNo,
            ("knock", "cancel") => Act::KnockCancel,
            ("knock", "ok") => Act::KnockOk,
            ("knock", "accept") => Act::KnockAccept,
            ("knock", "reject") => Act::KnockReject,
            _ => return None,
        })
    }

    /// Its lines in the tests' log, written after each --do step (smoke runs look for them).
    pub fn people_log(&self) -> Vec<String> {
        let p = &self.people;
        let dash = |s: &str| if s.is_empty() { "-".to_string() } else { s.to_string() };
        let sheet = p.sheet.as_ref().map_or("-".into(), |s| format!("{} of {}{}{}", s.n, s.total, if s.ours { " ours" } else { "" }, if s.stopping { " stopping" } else if self.t < s.sure { " sure" } else { "" }));
        let tg = &p.tg;
        let names: Vec<&str> = tg.members.iter().map(|m| m.name.as_str()).collect();
        vec![
            format!("   discord {} | sent {} | last {}", if p.discord { "On" } else { "Off" }, p.pres_said.0, dash(&p.pres_said.1)),
            format!("   share {} | sheet {sheet} | opened {}", dash(&p.shown), dash(&p.opened)),
            format!("   room {:?} | code {} | members {} {names:?} | host {} | heard {} | floats {} | status {} | relay {}", tg.role, if tg.role == together::Role::Off { "-".into() } else { together::show(&tg.code) }, tg.members.len(), !tg.host.is_empty(), tg.heard, tg.floats.len(), dash(&tg.status), tg.relay),
            format!("   emojis {} | {}", self.tg_reacts().len(), self.tg_reacts().join(" ")), // (your own row: together.rs)
            self.knock_log(),
        ]
    }
}
