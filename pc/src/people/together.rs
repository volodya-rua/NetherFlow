// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Listen together (the page's tg…): up to 30 people hearing the same song at the same moment, each on their own device.
// One starts a session and shares its code; the others join with it. Each plays the song themselves; the one who
// started it keeps everyone on the same song at the same moment, playing or paused (a guest's own pause is theirs: Play
// catches up). Anyone can add a song (it plays next) and skip, and send a reaction. The messages go through NetherFlow's
// relay (relay.rs) — or, when it can't be reached, the first public relay that answers, in an order the topic picks —
// end-to-end encrypted with a key made from the code, under a topic that doesn't give the code away: the page's very
// keys and messages, so its app and this one meet in the same session.
use super::{pack, qr, relay, share, Msg};
use crate::model::Track;
use crate::App;
use serde_json::{json, Value};
use std::sync::Arc;

pub const TG_MAX: usize = 30;
pub const REACTS: [&str; 6] = ["❤️", "🔥", "😭", "🙌", "💀", "🎉"];
/// The emojis offered to add to your own row (its edit button: the user's "users can edit or add more emojis"), the
/// six above first; any of them goes as itself, so a friend sees it whatever their own row holds.
pub const PICK: [&str; 48] = [
    "❤️", "🔥", "😭", "🙌", "💀", "🎉", "😂", "😍", "🥹", "😎", "🤯", "🥳", "😮", "😢", "👏", "👍", "🙏", "💯", "✨", "🎶", "🎧", "🕺", "💃", "🤘",
    "😴", "🤔", "😅", "🫶", "💜", "💙", "💚", "💛", "🧡", "🖤", "🤍", "⚡", "🌊", "🌙", "⭐", "🌈", "🍿", "👀", "🥺", "😤", "🤩", "😌", "🫠", "🎤",
];
/// Your own row of emojis: at least one, 30 at most.
pub const MINE_MAX: usize = 30;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Role {
    #[default]
    Off,
    Host,
    Guest,
}

pub struct Member {
    pub id: String,
    pub name: String,
    seen: f64,
}

// the song a guest is kept on: the host's, and where it was at when (the host's clock, in ms)
struct Now {
    track: Track,
    vid: String,
    pos: f64,
    playing: bool,
    at: f64,
}

/// A session (App.people.tg).
#[derive(Default)]
pub struct Tg {
    pub role: Role,
    // (what a connection on its way is for)
    pub coming: Role,
    pub code: String,
    key: Vec<u8>,
    conn: Option<relay::Conn>,
    gen: u32,
    pub me: String,
    pub host: String,
    pub members: Vec<Member>,
    state: Option<Now>,
    offs: Vec<f64>,
    offset: f64,
    held: bool,
    applied: Option<bool>,
    // (a guest kept on the host's song just now: what starts is the session's, not the guest's own pick)
    applying: bool,
    /// The song playing here (people_song): a guest's own pick, sent to the session, leaves it playing.
    pub song: Option<Track>,
    last: String,
    last_pos: Option<f64>,
    last_at: f64,
    pub status: String,
    pub name: String,
    pub code_in: String,
    pub qr: Vec<Vec<bool>>,
    since: f64,
    every: [f64; 3],
    /// Reactions floating up: the emoji, whose, when, where across (0…1).
    pub floats: Vec<(String, String, f64, f32)>,
    /// What came lately, for the tests' log.
    pub heard: usize,
    /// Which relay the session's on (relay::relays: 0 NetherFlow's own); a guest looking on the next ones.
    pub relay: usize,
    looking: bool,
}

/// The code → its key and its topic (the page's tgKeys: PBKDF2, each from a salt of its own).
pub fn keys(code: &str) -> (Vec<u8>, String) {
    (pack::stretch(code, "netherflow-together-2", 120_000, 32), format!("nf2/{}", pack::hex(&pack::stretch(code, "netherflow-topic-2", 120_000, 16))))
}

/// A code as it's read out: ABC-DEF-GHJ.
pub fn show(code: &str) -> String {
    code.as_bytes().chunks(3).map(|c| String::from_utf8_lossy(c).to_string()).collect::<Vec<_>>().join("-")
}

fn ms() -> f64 {
    crate::epoch_ms() as f64
}

// (an address on one of these hosts, as the page's checks have it: https, the host or one under it, then a /)
fn on_hosts(url: &str, hosts: &[&str]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let Some((host, _)) = rest.split_once('/') else { return false };
    host.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)) && hosts.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// A song as someone else in a session sends it (the page's collabTrack): only a song's own fields, its cover and preview
/// from the stores' own hosts. None: not taken.
pub fn their_track(v: &Value) -> Option<Track> {
    let id = match &v["trackId"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_u64()?.to_string(),
        _ => return None,
    };
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-';
    let ok = id.strip_prefix("yt:").is_some_and(|y| y.len() == 11 && y.bytes().all(word))
        || id.strip_prefix("q:").is_some_and(|q| (1..=7).contains(&q.len()) && q.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()))
        || ((1..=15).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_digit()));
    if !ok {
        return None;
    }
    let s = |k: &str| v[k].as_str().filter(|x| x.len() <= 500).unwrap_or("").to_string();
    let mut t = Track { id, title: s("trackName"), artist: s("artistName"), album: s("collectionName"), art: s("artworkUrl100"), yt: s("ytId"), preview: s("previewUrl"), genre: s("primaryGenreName"), ..Default::default() };
    t.dur = v["trackTimeMillis"].as_f64().filter(|d| d.is_finite() && *d >= 0.).unwrap_or(0.) / 1000.;
    t.artist_id = v["artistId"].as_u64().unwrap_or(0);
    if !on_hosts(&t.art, &["mzstatic.com", "ytimg.com", "googleusercontent.com", "ggpht.com"]) {
        t.art.clear();
    }
    if !on_hosts(&t.preview, &["apple.com", "mzstatic.com"]) {
        t.preview.clear();
    }
    if !(t.yt.len() == 11 && t.yt.bytes().all(word)) {
        t.yt.clear();
    }
    (!t.title.is_empty()).then_some(t)
}

impl App {
    /// A session started (its code new; a test run may give it one).
    pub fn tg_start(&mut self, code: Option<String>) {
        let code = code.filter(|_| self.people_test()).unwrap_or_else(|| pack::code(share::ABC, 9));
        self.people.tg.status = "Starting…".into();
        self.tg_connect(Role::Host, code, 0);
    }

    /// A session joined with its code (as typed: dashes and small letters are fine).
    pub fn tg_join(&mut self, code: &str) {
        let code: String = code.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let agreed = self.about_agreed();
        let tg = &mut self.people.tg;
        if code.chars().count() != 9 {
            tg.status = if code.chars().count() == 8 { "That code is from an older NetherFlow: ask them to update" } else { "A code has 9 letters and numbers" }.into();
            return;
        }
        if !agreed {
            // (a friend's link opened first of all: nothing's sent before the terms; the code waits in its box)
            (tg.code_in, tg.status) = (code, "Agree to the terms first, then press Join".into());
            return;
        }
        tg.status = "Joining…".into();
        self.tg_connect(Role::Guest, code, 0);
    }

    /// Paused while the song was waited for (radio.rs's Stay): a guest's own Pause, it holds till their Play.
    pub fn tg_hold(&mut self) {
        if self.tg_guest() {
            (self.people.tg.held, self.people.tg.applied) = (true, Some(false));
        }
    }

    // the keys made (slowly, on purpose) and the first relay that answers reached, off the screen's thread: from `from`
    // on, in the order the topic picks — so both ends try the same, and which one it is says nothing more about the code
    // (from past 0: a guest that found no host there looking on the next ones, the session going on meanwhile)
    /// In someone else's session: their song plays, not one's own.
    pub fn tg_guest(&self) -> bool {
        self.people.tg.role == Role::Guest
    }

    fn tg_connect(&mut self, role: Role, code: String, from: usize) {
        if from == 0 && self.people.tg.role != Role::Off {
            self.tg_leave(true);
        }
        let tg = &mut self.people.tg;
        if from == 0 {
            tg.gen += 1;
            tg.coming = role;
        }
        tg.looking = from > 0;
        tg.code = code.clone();
        if tg.me.is_empty() {
            tg.me = pack::code("abcdefghijklmnopqrstuvwxyz0123456789", 8);
        }
        let (gen, me, tx, ctx) = (tg.gen, tg.me.clone(), self.tx.clone(), self.ctx.clone());
        self.people_wake();
        std::thread::spawn(move || {
            let (key, topic) = keys(&code);
            let list = relay::relays(u32::from_str_radix(&topic[topic.len() - 4..], 16).unwrap_or(0));
            let (tx2, ctx2, k) = (tx.clone(), ctx.clone(), key.clone());
            let on: relay::On = Arc::new(move |ev| {
                let m = match ev {
                    relay::Ev::Msg(b) => match pack::open(&k, &b).and_then(|p| serde_json::from_slice::<Value>(&p).ok()) {
                        Some(v) if v.is_object() && v["f"].as_str().is_some_and(|f| f != me) => Msg::TgIn(gen, v),
                        _ => return, // (not one of ours, or our own: dropped)
                    },
                    relay::Ev::Dropped => Msg::TgDropped(gen),
                };
                let _ = tx2.send(crate::Msg::People(m));
                ctx2.request_repaint();
            });
            let r = relay::connect(&list, from, &topic, on);
            let _ = tx.send(crate::Msg::People(Msg::TgUp(gen, r.map(|(c, at)| (c, at, key)))));
            ctx.request_repaint();
        });
    }

    pub fn tg_up(&mut self, gen: u32, r: Result<(relay::Conn, usize, Vec<u8>), String>) {
        let (t, name) = (self.t, self.people.tg.name.clone());
        let tg = &mut self.people.tg;
        if gen != tg.gen {
            if let Ok((c, ..)) = r {
                c.close();
            }
            return;
        }
        if std::mem::take(&mut tg.looking) {
            // (a guest's look on the next relays: there now, said hello again — the old line closed once the new one's
            // up; the host heard on the old meanwhile, it stays there; none of them answering, no such session)
            match r {
                Ok((c, at, _)) if tg.role == Role::Guest && tg.host.is_empty() => {
                    if let Some(old) = tg.conn.replace(c) {
                        old.close();
                    }
                    (tg.relay, tg.since) = (at, t);
                    self.tg_send(json!({ "k": "hi", "n": name }));
                }
                Ok((c, ..)) => c.close(),
                Err(_) => {
                    tg.status = "No session with that code (or it's ended)".into();
                    self.tg_leave(true);
                }
            }
            return self.people_wake();
        }
        let role = std::mem::take(&mut tg.coming);
        let (conn, at, key) = match r {
            Ok(x) => x,
            Err(e) => {
                self.note(format!("together couldn't reach the relay: {e}"));
                self.people.tg.status = "Couldn't connect: check your internet".into();
                return self.people_wake();
            }
        };
        if role == Role::Guest {
            // (one's own song waited for, or its next: let go — found later, its start would skip the host's for everyone)
            let ctx = self.ctx.clone();
            self.radio_act(&ctx, crate::radio::Act::Stay);
        }
        let tg = &mut self.people.tg;
        (tg.conn, tg.key, tg.role, tg.relay, tg.since, tg.every, tg.held, tg.applied, tg.state, tg.offs) = (Some(conn), key, role, at, t, [t; 3], false, None, None, Vec::new());
        (tg.last, tg.last_pos) = (String::new(), None);
        if role == Role::Host {
            (tg.host, tg.status) = (tg.me.clone(), String::new());
            tg.members = vec![Member { id: tg.me.clone(), name, seen: t }];
            tg.qr = qr::qr(&format!("{}t.{}", share::SHARE_URL, tg.code)).unwrap_or_default();
        } else {
            tg.host.clear();
            tg.members.clear();
            self.tg_send(json!({ "k": "hi", "n": name }));
        }
        self.people_wake();
    }

    fn tg_send(&self, mut m: Value) {
        let tg = &self.people.tg;
        if let Some(c) = &tg.conn {
            m["f"] = json!(tg.me);
            c.publish(pack::seal(&tg.key, m.to_string().as_bytes()));
        }
    }

    /// Left (the host: ended for everyone). quiet: what it says stays (why it was left).
    pub fn tg_leave(&mut self, quiet: bool) {
        let role = self.people.tg.role;
        if role != Role::Off {
            self.tg_send(json!({ "k": if role == Role::Host { "end" } else { "bye" } }));
        }
        let tg = &mut self.people.tg;
        if let Some(c) = tg.conn.take() {
            c.close(); // (after the goodbye: the same line, in order)
        }
        tg.gen += 1;
        (tg.role, tg.coming, tg.state, tg.held, tg.looking) = (Role::Off, Role::Off, None, false, false);
        tg.host.clear();
        tg.members.clear();
        if !quiet {
            tg.status.clear();
        }
        self.people_wake();
    }

    pub fn tg_dropped(&mut self, gen: u32) {
        if gen == self.people.tg.gen && self.people.tg.role != Role::Off {
            self.say("Listen together: the connection dropped");
            self.tg_leave(true);
        }
    }

    // the upload the song playing is heard from ("" not known yet)
    fn tg_vid<'a>(&'a self, c: &'a Track) -> &'a str {
        self.fs.as_ref().map(|f| f.vid.as_str()).filter(|v| !v.is_empty()).unwrap_or(&c.yt)
    }

    // playing, as the guests are told it: a song only being tried again isn't
    fn tg_playing(&self) -> bool {
        self.playing && !(self.trouble > 0 && self.status == "● loading")
    }

    // what's playing, as a guest needs it: the song (and its very upload, so the timing's the same), where it's at
    fn tg_now(&self) -> Option<Value> {
        let c = self.pl.current.as_ref()?;
        let vid = self.tg_vid(c);
        let mut track = crate::library::track_json(c);
        if let Some(o) = track.as_object_mut() {
            o.remove("src"); // (a song file's place on this device: never sent)
        }
        let id = c.id.parse::<u64>().map_or(json!(c.id), |n| json!(n));
        track["trackId"] = id.clone();
        Some(json!({ "id": id, "track": track, "vid": vid, "pos": (self.clock().0 * 100.).round() / 100., "playing": self.tg_playing(), "at": ms() as u64 }))
    }

    /// Four times a second, in a session: the host's song sent every 2 s, changed or not, members not heard from in 30 s
    /// let go; a guest kept on the host's song, the clocks compared now and then.
    pub fn tg_tick(&mut self) {
        let t = self.t;
        match self.people.tg.role {
            Role::Host => {
                if t - self.people.tg.every[0] >= 0.5 {
                    self.people.tg.every[0] = t;
                    self.tg_host(true);
                }
                if t - self.people.tg.every[1] >= 5. {
                    self.people.tg.every[1] = t;
                    let me = self.people.tg.me.clone();
                    let n = self.people.tg.members.len();
                    self.people.tg.members.retain(|m| m.id == me || t - m.seen <= 30.);
                    if self.people.tg.members.len() != n {
                        self.tg_members();
                    }
                }
            }
            Role::Guest => {
                self.tg_follow();
                let tg = &mut self.people.tg;
                if !tg.host.is_empty() && t - tg.every[2] >= 3. {
                    tg.every[2] = t;
                    self.tg_send(json!({ "k": "ping", "t0": ms() as u64 }));
                } else if tg.host.is_empty() && t - tg.since > 7. && !tg.looking {
                    // (no host answering on this relay: the next ones in turn — each end takes the first that answers it,
                    // so the host may be on a later one — and only then no such session)
                    if tg.relay + 1 < relay::ALL {
                        let (code, from) = (tg.code.clone(), tg.relay + 1);
                        self.tg_connect(Role::Guest, code, from);
                    } else {
                        tg.status = "No session with that code (or it's ended)".into();
                        self.tg_leave(true);
                    }
                }
            }
            Role::Off => {}
        }
    }

    /// The host's song, sent the moment it's another one, paused or played (looked at each pass: main.rs) — one whose
    /// upload isn't known yet, or a jump in it, at the next half second (`tick`) —, and every 2 s anyway.
    pub fn tg_host(&mut self, tick: bool) {
        let Some(c) = self.pl.current.as_ref().filter(|_| self.people.tg.role == Role::Host) else { return };
        let (vid, tg) = (self.tg_vid(c), &self.people.tg);
        let (pos, playing, now, sig) = (self.clock().0, self.tg_playing(), ms(), format!("{}|{vid}|{}", c.id, self.tg_playing()));
        let drift = tg.last_pos.map_or(0., |lp| (pos - (lp + if playing { (now - tg.last_at) / 1000. } else { 0. })).abs());
        if sig != tg.last && !vid.is_empty() || tick && (sig != tg.last || drift > 1.5 || now - tg.last_at > 2000.) {
            let Some(s) = self.tg_now() else { return };
            let tg = &mut self.people.tg;
            (tg.last, tg.last_pos, tg.last_at) = (sig, Some(pos), now);
            self.tg_send(json!({ "k": "state", "s": s }));
        }
    }

    // a guest kept on the host's song: as it's told of it, and at each tick
    fn tg_follow(&mut self) {
        self.people.tg.applying = true;
        self.tg_guest_tick();
        self.people.tg.applying = false;
    }

    fn tg_guest_tick(&mut self) {
        let Some(s) = &self.people.tg.state else { return };
        let target = s.pos + if s.playing { (ms() + self.people.tg.offset - s.at) / 1000. } else { 0. };
        if self.pl.current.as_ref().map(|c| c.id.as_str()) != Some(s.track.id.as_str()) {
            let mut t = s.track.clone();
            if !s.vid.is_empty() {
                t.yt = s.vid.clone();
            }
            (self.people.tg.held, self.people.tg.applied) = (false, None);
            if let Some(t) = self.pl.play_list(&[t], 0) {
                self.start(t, 0.);
            }
            return;
        }
        if self.status == "● loading" || self.stuck() {
            return;
        }
        let playing = s.playing;
        // (the person's own Play or Pause since: theirs — paused, it stays paused; played, it catches up)
        let tg = &mut self.people.tg;
        if tg.applied.is_some_and(|was| was != self.playing) {
            (tg.held, tg.applied) = (!self.playing, Some(self.playing));
        }
        if tg.held {
            return;
        }
        let ctx = self.ctx.clone();
        if playing != self.playing {
            self.act(&ctx, crate::Act::Toggle);
        }
        self.people.tg.applied = Some(self.playing);
        let (t, d) = self.clock();
        if d > 0. && (t - target).abs() > 0.45 && target < d - 1. {
            self.seek(target.max(0.));
        }
    }

    /// Your name changed in a session: told to everyone (the host's list is theirs; a guest says hello again).
    pub fn tg_named(&mut self) {
        let tg = &mut self.people.tg;
        let (role, name) = (tg.role, tg.name.clone());
        let Some(m) = tg.members.iter_mut().find(|m| m.id == tg.me && m.name != name) else { return };
        if role == Role::Host {
            m.name = name;
            self.tg_members();
        } else {
            self.tg_send(json!({ "k": "hi", "n": name }));
        }
    }

    fn tg_members(&mut self) {
        let list: Vec<Value> = self.people.tg.members.iter().map(|m| json!({ "id": m.id, "name": m.name })).collect();
        self.tg_send(json!({ "k": "members", "list": list }));
    }

    /// A message from someone else in the session (opened and checked: the relay passes on only noise).
    pub fn tg_in(&mut self, gen: u32, m: Value) {
        let tg = &mut self.people.tg;
        if gen != tg.gen || tg.role == Role::Off {
            return;
        }
        tg.heard += 1;
        let (t, f, k) = (self.t, m["f"].as_str().unwrap_or("").to_string(), m["k"].as_str().unwrap_or("").to_string());
        let who = tg.members.iter().position(|x| x.id == f);
        if let Some(i) = who {
            tg.members[i].seen = t;
        }
        let name_of = |tg: &super::together::Tg| who.map(|i| tg.members[i].name.clone());
        let to_me = m["to"].as_str() == Some(tg.me.as_str());
        match (tg.role, k.as_str()) {
            (Role::Host, "hi") => {
                if tg.members.len() >= TG_MAX && who.is_none() {
                    return self.tg_send(json!({ "k": "full", "to": f }));
                }
                let name: String = m["n"].as_str().filter(|n| !n.is_empty()).unwrap_or("Listener").chars().take(30).collect();
                match who {
                    Some(i) => tg.members[i].name = name.clone(),
                    None => tg.members.push(Member { id: f, name: name.clone(), seen: t }),
                }
                self.tg_members();
                if let Some(s) = self.tg_now() {
                    self.tg_send(json!({ "k": "state", "s": s }));
                }
                if who.is_none() {
                    self.say(format!("{name} joined")); // (not one there already, saying another name: tg_named)
                }
            }
            (Role::Host, "ping") => self.tg_send(json!({ "k": "pong", "to": f, "t0": m["t0"], "th": ms() as u64 })),
            (Role::Host, "bye") => {
                let n = name_of(tg);
                tg.members.retain(|x| x.id != f);
                self.tg_members();
                if let Some(n) = n {
                    self.say(format!("{n} left"));
                }
            }
            (Role::Host, "add") => {
                if let (Some(n), Some(tr)) = (name_of(tg), their_track(&m["track"])) {
                    self.say(format!("{n} added {}", tr.title));
                    self.pl.enqueue(tr, false);
                    self.radio_added();
                }
            }
            (Role::Host, "skip") => {
                if let Some(n) = name_of(tg) {
                    let ctx = self.ctx.clone();
                    self.act(&ctx, crate::Act::Next);
                    self.say(format!("{n} skipped"));
                }
            }
            (Role::Guest, "members") => {
                let Some(list) = m["list"].as_array() else { return };
                let first = tg.host.is_empty();
                tg.host = f.clone();
                tg.members = list.iter().filter_map(|x| Some(Member { id: x["id"].as_str()?.to_string(), name: x["name"].as_str().unwrap_or("").chars().take(30).collect(), seen: t })).take(TG_MAX).collect();
                if first {
                    tg.status.clear();
                    self.say("Joined: listening together");
                }
            }
            (Role::Guest, "state") if tg.host.is_empty() || f == tg.host => {
                let s = &m["s"];
                if let Some(track) = their_track(&s["track"]) {
                    let vid = s["vid"].as_str().filter(|v| v.len() == 11 && v.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')).unwrap_or("").to_string();
                    tg.state = Some(Now { track, vid, pos: s["pos"].as_f64().unwrap_or(0.), playing: s["playing"].as_bool().unwrap_or(false), at: s["at"].as_f64().unwrap_or_else(ms) });
                    self.tg_follow();
                }
            }
            // (the host's clock less ours, from the round trip: the middle of the last few)
            (Role::Guest, "pong") if to_me => {
                let t1 = ms();
                let off = m["th"].as_f64().unwrap_or(t1) + (t1 - m["t0"].as_f64().unwrap_or(t1)) / 2. - t1;
                tg.offs.push(off);
                if tg.offs.len() > 7 {
                    tg.offs.remove(0);
                }
                let mut o = tg.offs.clone();
                o.sort_by(f64::total_cmp);
                tg.offset = o[o.len() / 2];
            }
            (Role::Guest, "full") if to_me => {
                tg.status = "That session is full".into();
                self.tg_leave(true);
            }
            (Role::Guest, "end") if f == tg.host => {
                self.say("The session ended");
                self.tg_leave(false);
            }
            _ => {}
        }
        if k == "react" {
            if let Some(e) = m["e"].as_str() {
                let tg = &mut self.people.tg;
                let name = who.and_then(|i| tg.members.get(i)).map_or(String::new(), |x| x.name.clone());
                tg.floats.push((e.chars().take(8).collect(), name, t, 0.15 + (pack::random(1)[0] as f32 / 255.) * 0.7));
            }
        }
    }

    /// A song about to start (main.rs's start): a guest's own pick goes to the session instead (the page's tgIntercept)
    /// — it plays next for everyone, and the session's song plays on here. True: taken.
    pub fn tg_pick(&mut self, t: &Track) -> bool {
        let tg = &self.people.tg;
        // (the song playing started again — Play after a restart, a song that didn't load tried again: not a pick)
        if tg.role != Role::Guest || tg.applying || tg.song.as_ref().is_some_and(|s| s.id == t.id) {
            return false;
        }
        let mut track = crate::library::track_json(t);
        if let Some(o) = track.as_object_mut() {
            o.remove("src"); // (a song file's place on this device: never sent)
        }
        track["trackId"] = t.id.parse::<u64>().map_or(json!(t.id), |n| json!(n));
        self.tg_send(json!({ "k": "add", "track": track }));
        self.pl.current = self.people.tg.song.clone(); // (the list it was picked from is the queue now, as the page's)
        self.say(format!("Added to the session: {}", t.title));
        true
    }

    /// Next, or a song's end (main.rs's next), for a guest: Next skips for everyone (the page's tgIntercept); its song's
    /// end does nothing — what's next is the host's to say. True: taken.
    pub fn tg_next(&mut self, ended: bool) -> bool {
        if self.people.tg.role != Role::Guest || self.people.tg.applying {
            return false;
        }
        if !ended {
            self.tg_send(json!({ "k": "skip" }));
        }
        true
    }

    /// Your own row of emojis, as kept (none kept: the six).
    pub fn tg_reacts(&self) -> Vec<String> {
        let mine: Vec<String> = self.store.get("netherflow.reacts").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
        if mine.is_empty() { REACTS.iter().map(|s| s.to_string()).collect() } else { mine }
    }

    /// An emoji of the picker pressed: put at the end of your row, or taken out if it's in it (the last one stays).
    pub fn tg_emoji(&mut self, e: &str) {
        let mut mine = self.tg_reacts();
        match mine.iter().position(|m| m == e) {
            Some(_) if mine.len() == 1 => return self.say("Keep at least one emoji"),
            Some(i) => {
                mine.remove(i);
            }
            None if mine.len() >= MINE_MAX => return self.say(format!("{MINE_MAX} emojis at most")),
            None => mine.push(e.to_string()),
        }
        let v = mine.join(" ");
        self.store.set("netherflow.reacts", if v == REACTS.join(" ") { String::new() } else { v });
    }

    /// A reaction sent, and floated here.
    pub fn tg_react(&mut self, e: &str) {
        self.tg_send(json!({ "k": "react", "e": e }));
        let t = self.t;
        self.people.tg.floats.push((e.to_string(), "You".into(), t, 0.15 + (pack::random(1)[0] as f32 / 255.) * 0.7));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // (the values: the page's own tgKeys and tgSend, run in node)
    #[test]
    fn a_room_is_the_pages_room() {
        let (key, topic) = keys("ABCDEFGHJ");
        assert_eq!(topic, "nf2/6c8cf19e2f9d95cf6627df22f7eb8fba");
        assert_eq!(pack::hex(&key), "97943771351e537d58fd314a2add3bf56f206091fe873b07851735f33db40738");
        const MSG: &str = r#"{"k":"state","s":{"id":"yt:dQw4w9WgXcQ","vid":"dQw4w9WgXcQ","pos":12.5,"playing":true,"at":1700000000000},"f":"abc12345"}"#;
        const SEALED: &str = "000102030405060708090a0bdadbcd1cc9d8916bbcaffde5b48886c88f9bd8b2defc3496bea1ba6c13dd1a7c04dda78ca23fa0ccdf7e59cb8f36e457a2bb74a14276f93e21b50bc1f0e7bfe227e2a0ab12d9974e1588867f87d62f442e20e27afb1ed354e8ef9f76f0c6f0857ee0fb10174db03860ee13e09271955ffe171846c2f569d379bb666f0d18f9757d7e4cfeecc759117c";
        let iv: [u8; 12] = std::array::from_fn(|i| i as u8);
        assert_eq!(pack::hex(&pack::seal_with(&key, &iv, MSG.as_bytes())), SEALED);
        let page: Vec<u8> = (0..SEALED.len() / 2).map(|i| u8::from_str_radix(&SEALED[i * 2..i * 2 + 2], 16).unwrap()).collect();
        assert_eq!(pack::open(&key, &page).unwrap(), MSG.as_bytes());
        assert!(pack::open(&keys("ABCDEFGHK").0, &page).is_none(), "another code's key opens nothing");
        assert_eq!(show("ABCDEFGHJ"), "ABC-DEF-GHJ");
    }

    // what someone else sends is checked as the page checks it
    #[test]
    fn their_songs_are_checked() {
        let t = their_track(&json!({ "trackId": 1001, "trackName": "Crystal Clear", "artistName": "The Testers", "trackTimeMillis": 215000, "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/x/100x100bb.jpg", "previewUrl": "http://evil.example/p.m4a", "ytId": "vid00001001", "src": "C:/Users/x.mp3" })).unwrap();
        assert_eq!((t.id.as_str(), t.dur, t.yt.as_str(), t.preview.as_str(), t.src.as_str()), ("1001", 215., "vid00001001", "", ""));
        assert!(t.art.starts_with("https://is1-ssl.mzstatic.com/"));
        let art = |a: &str| their_track(&json!({ "trackId": "yt:dQw4w9WgXcQ", "trackName": "x", "artworkUrl100": a })).unwrap().art;
        assert_eq!(art("https://mzstatic.com.evil.example/a.jpg"), "");
        assert_eq!(art("https://i.ytimg.com/vi/x/hqdefault.jpg"), "https://i.ytimg.com/vi/x/hqdefault.jpg");
        for bad in [json!({ "trackId": "demo:1", "trackName": "x" }), json!({ "trackId": "q:TOOLONG12", "trackName": "x" }), json!({ "trackId": 5, "trackName": "" }), json!({ "trackId": -5, "trackName": "x" }), json!("x")] {
            assert!(their_track(&bad).is_none(), "{bad}");
        }
    }
}
