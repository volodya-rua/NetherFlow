// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Listen together requests: a friend presses Listen on NetherFlow on your Discord status, their NetherFlow plays your
// song and asks them "Listen together with you?"; their Yes knocks on your door — a topic of the relay only your
// status's link names (a random code, new each run) — and you get "They want to listen together": Accept, and your
// Listen together session (the one on, or a new one with your song playing on) is sent to them and they join it; Reject,
// and they're told. Both sides' messages sealed as Listen together's are, with a key from the code — and since that code
// is on show in the status, more: the sharer's answers signed with a key of this run's (its public half in the link),
// a Yes's session code sealed for the requester alone (a key agreed between the two, fresh each time), and a Cancel
// proven by a secret only the requester holds.
//   The sharer: listening while Discord status and Settings › Listen together requests are both on.
//   The requester: listening on a reply topic of its own (a fresh code) before it knocks; its answer back there.
use super::{pack, relay, share, together::Role, Act, Msg};
use crate::screen::Cx;
use crate::ui::{fade, lbl, txt, Fam};
use crate::App;
use eframe::egui::{self, pos2, vec2, Align2, Rect};
use serde_json::{json, Value};
use std::sync::Arc;

/// How long a request waits for its answer, on either side.
pub const WAIT: f64 = 60.;
/// The same person again within this long: not shown again.
const AGAIN: f64 = 120.;
/// Requests a minute at most; the rest not heard.
const PER_MIN: usize = 6;
/// A message's size at most (the relay's own).
const MOST: usize = 16 * 1024;

/// A code → its key and its topic (neither gives the code away; one sha-256 each: the code is 128 random bits).
pub fn keys(code: &str) -> (Vec<u8>, String) {
    let h = |salt: &str| pack::sha256(format!("{salt}|{code}").as_bytes());
    (h("netherflow-knock-key"), format!("nf2/{}", pack::hex(&h("netherflow-knock-topic")[..16])))
}

pub fn is_code(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub fn new_code() -> String {
    pack::hex(&pack::random(16))
}

/// A door as a link names it, "<code>.<the sharer's signing key>": its code and key. None: not one.
pub fn door(s: &str) -> Option<(&str, Vec<u8>)> {
    let (c, k) = s.split_once('.')?;
    let k = pack::unb64(k).filter(|k| k.len() == 32)?;
    is_code(c).then_some((c, k))
}

fn is_key(v: &Value) -> bool {
    v.as_str().and_then(pack::unb64).is_some_and(|k| k.len() == 32)
}

/// A name as it's shown: trimmed, no control or hidden-formatting characters (no text turned round), 30 at most. None: empty.
pub fn name(v: &Value) -> Option<String> {
    use unicode_general_category::{get_general_category as cat, GeneralCategory as G};
    let n: String = v.as_str()?.chars().filter(|c| !c.is_control() && cat(*c) != G::Format).collect::<String>().trim().chars().take(30).collect();
    (!n.is_empty()).then_some(n)
}

/// A message sealed for a code's topic.
pub fn seal(code: &str, m: &Value) -> Vec<u8> {
    pack::seal(&keys(code).0, m.to_string().as_bytes())
}

/// A message opened and checked. None: too big, damaged, another code's, or not one of these.
pub fn open(key: &[u8], b: &[u8]) -> Option<Value> {
    if b.len() > MOST {
        return None;
    }
    let v: Value = serde_json::from_slice(&pack::open(key, b)?).ok()?;
    let from = v["f"].as_str().is_some_and(|f| !f.is_empty() && f.len() <= 16);
    let ok = match v["k"].as_str()? {
        "knock" => from && name(&v["n"]).is_some() && v["r"].as_str().is_some_and(is_code) && is_key(&v["e"]) && v["h"].as_str().is_some_and(|h| h.len() == 64),
        "cancel" => from && v["s"].as_str().is_some_and(is_code),
        "yes" => is_key(&v["e"]) && v["c"].as_str().is_some_and(|c| c.len() < 200) && v["g"].as_str().is_some(),
        "no" => v["g"].as_str().is_some(),
        _ => false,
    };
    ok.then_some(v)
}

// what an answer's signature covers: which answer, to which request (its reply code, the requester's key), and a Yes's
// own key and sealed code
fn signed(k: &str, reply: &str, their_e: &str, e: &str, c: &str) -> Vec<u8> {
    format!("netherflow-knock|{k}|{reply}|{their_e}|{e}|{c}").into_bytes()
}

/// The sharer's answer to a request: No, or Yes with its session's code sealed for that requester alone.
pub fn answer(sign: &ring::signature::Ed25519KeyPair, r: &Req, yes: Option<&str>) -> Value {
    use ring::agreement::{agree_ephemeral, EphemeralPrivateKey, UnparsedPublicKey, X25519};
    let (mut e, mut c) = (String::new(), String::new());
    if let Some(code) = yes {
        let rng = ring::rand::SystemRandom::new();
        let Ok(sk) = EphemeralPrivateKey::generate(&X25519, &rng) else { return json!({}) };
        e = sk.compute_public_key().map(|p| pack::b64url(p.as_ref())).unwrap_or_default();
        let their = pack::unb64(&r.e).unwrap_or_default();
        c = agree_ephemeral(sk, &UnparsedPublicKey::new(&X25519, their), |s| pack::b64url(&pack::seal(&shared_key(s), code.as_bytes()))).unwrap_or_default();
    }
    let k = if yes.is_some() { "yes" } else { "no" };
    let g = pack::b64url(sign.sign(&signed(k, &r.reply, &r.e, &e, &c)).as_ref());
    if yes.is_some() { json!({ "k": k, "e": e, "c": c, "g": g }) } else { json!({ "k": k, "g": g }) }
}

fn shared_key(secret: &[u8]) -> Vec<u8> {
    pack::sha256(&[b"netherflow-knock-answer|".as_slice(), secret].concat())
}

/// An answer checked on the requester's side: signed by the door's key, for this request; a Yes's code opened with our
/// own key (taken: it's used once). None: not theirs, not ours, or not to be opened.
pub fn check(m: &Value, door_key: &[u8], reply: &str, my_e: &str, sk: Option<ring::agreement::EphemeralPrivateKey>) -> Option<Value> {
    use ring::agreement::{agree_ephemeral, UnparsedPublicKey, X25519};
    let (k, e, c) = (m["k"].as_str()?, m["e"].as_str().unwrap_or(""), m["c"].as_str().unwrap_or(""));
    let g = pack::unb64(m["g"].as_str()?)?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, door_key).verify(&signed(k, reply, my_e, e, c), &g).ok()?;
    if k == "no" {
        return Some(json!({ "k": "no" }));
    }
    let code = agree_ephemeral(sk?, &UnparsedPublicKey::new(&X25519, pack::unb64(e)?), |s| pack::open(&shared_key(s), &pack::unb64(c)?)).ok()??;
    let code = String::from_utf8(code).ok().filter(|c| c.len() == 9 && c.bytes().all(|b| share::ABC.as_bytes().contains(&b)))?;
    Some(json!({ "k": "yes", "c": code }))
}

/// A request waiting on the sharer's side: who, where to answer, who sent it (their id), when it came.
#[derive(Clone, Debug, PartialEq)]
pub struct Req {
    pub name: String,
    pub reply: String,
    pub from: String,
    pub at: f64,
    /// Their key for this request (a Yes sealed for it), and the hash of their Cancel's secret.
    pub e: String,
    pub h: String,
}

/// The sharer's door: the requests in turn (the first one shown), and what's been heard lately.
#[derive(Default)]
pub struct Door {
    pub queue: Vec<Req>,
    knocks: Vec<f64>,
    seen: Vec<(String, f64)>,
}

impl Door {
    /// A knock heard at `t`: queued (true), or not — more than PER_MIN a minute, or the same one again within AGAIN.
    pub fn knock(&mut self, m: &Value, t: f64) -> bool {
        self.knocks.retain(|k| t - k < 60.);
        self.seen.retain(|s| t - s.1 < AGAIN);
        let from = m["f"].as_str().unwrap_or("").to_string();
        if self.knocks.len() >= PER_MIN || self.seen.iter().any(|s| s.0 == from) {
            return false;
        }
        self.knocks.push(t);
        self.seen.push((from.clone(), t));
        let s = |k: &str| m[k].as_str().unwrap_or("").to_string();
        self.queue.push(Req { name: name(&m["n"]).unwrap_or_default(), reply: s("r"), from, at: t, e: s("e"), h: s("h") });
        true
    }

    /// Theirs taken back (they pressed Cancel: its secret matches their knock's hash). The replies let go.
    pub fn cancel(&mut self, from: &str, secret: &str) -> Vec<String> {
        let h = pack::hex(&pack::sha256(secret.as_bytes()));
        self.take(|r| r.from == from && r.h == h)
    }

    /// Those past their minute let go (a few seconds before the requester's own minute ends, so an Accept still finds
    /// them listening). The replies let go.
    pub fn tick(&mut self, t: f64) -> Vec<String> {
        self.take(|r| t - r.at >= WAIT - 5.)
    }

    fn take(&mut self, gone: impl Fn(&Req) -> bool) -> Vec<String> {
        let out = self.queue.iter().filter(|r| gone(r)).map(|r| r.reply.clone()).collect();
        self.queue.retain(|r| !gone(r));
        out
    }
}

/// The requester's side, as its popup shows it.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Ask {
    #[default]
    Off,
    /// "Listen together with <name>?": their name and their door's code.
    Offer { name: String, code: String },
    /// Asked: waiting since `since`, the answer to come on `reply`.
    Waiting { name: String, code: String, reply: String, since: f64 },
    /// How it ended, said (OK closes it).
    Said(String),
}

impl Ask {
    /// Yes pressed: waiting, its answer on `reply`. False: nothing offered.
    pub fn yes(&mut self, reply: &str, t: f64) -> bool {
        let Ask::Offer { name, code } = std::mem::take(self) else { return false };
        *self = Ask::Waiting { name, code, reply: reply.into(), since: t };
        true
    }

    /// Their answer: Yes gives the session's code to join; No says so.
    pub fn answer(&mut self, m: &Value) -> Option<String> {
        let Ask::Waiting { name, .. } = self else { return None };
        match m["k"].as_str() {
            Some("yes") => {
                let c = m["c"].as_str().map(str::to_string);
                *self = Ask::Off;
                c
            }
            Some("no") => {
                *self = Ask::Said(format!("{name} said no to listening together."));
                None
            }
            _ => None,
        }
    }

    /// A minute with no answer: said so. True: it just ran out.
    pub fn tick(&mut self, t: f64) -> bool {
        let Ask::Waiting { name, since, .. } = self else { return false };
        if t - *since < WAIT {
            return false;
        }
        *self = Ask::Said(format!("No answer from {name}."));
        true
    }

    /// Cancel pressed while waiting: their door's code and our id's message to take it back. None: not waiting.
    pub fn cancel(&mut self) -> Option<String> {
        let Ask::Waiting { code, .. } = std::mem::take(self) else { return None };
        Some(code)
    }
}

/// What its threads say back (people::Msg::Knock).
pub enum KMsg {
    Up(u32, Result<relay::Conn, String>),
    In(u32, Value),
    Dropped(u32),
}

/// Its part of App.people.
#[derive(Default)]
pub struct Knock {
    /// Settings › Listen together requests.
    pub on: bool,
    /// The name Discord gave (its READY): the one the requester sees, before Listen together's.
    pub discord_name: String,
    /// This run's door code (made the first time it's opened), its signing key, and the two as the link names them.
    pub code: String,
    sign: Option<ring::signature::Ed25519KeyPair>,
    door_link: String,
    /// This run's secret in the notification's links (so a link from anywhere else can't answer for you).
    token: String,
    /// While asking: our key's private half (used once, on their Yes) and public half, and our Cancel's secret.
    eph: Option<ring::agreement::EphemeralPrivateKey>,
    my_e: String,
    secret: String,
    pub ask: Ask,
    pub door: Door,
    /// When the popup shown now came (its fade in), and what it is.
    since: f64,
    shown: String,
    gen: u32,
    door_gen: u32,
    door_conn: Option<relay::Conn>,
    opening: bool,
    retry: f64,
    reply_gen: u32,
    reply_conn: Option<relay::Conn>,
    /// Accepted: the answers to send once our session is up (the request, each).
    accepted: Vec<Req>,
}

// the relays in the order this topic picks (as Listen together's)
fn list(topic: &str) -> [&'static str; relay::ALL] {
    relay::relays(u32::from_str_radix(&topic[topic.len() - 4..], 16).unwrap_or(0))
}

// one message to a code's topic, on every relay that answers (a line of its own on each, closed after): the listener may
// have fallen back to any of them; a copy twice is harmless (a repeat knock is dropped, an answer acts once)
fn send_once(code: String, m: Value) {
    let topic = keys(&code).1;
    let b = seal(&code, &m);
    for url in list(&topic) {
        let (topic, b) = (topic.clone(), b.clone());
        std::thread::spawn(move || {
            if let Ok((c, _)) = relay::connect(&[url], 0, &topic, Arc::new(|_| {})) {
                c.publish(b);
                std::thread::sleep(std::time::Duration::from_millis(1500));
                c.close();
            }
        });
    }
}

// a request's notification taken down (it ended: answered, taken back, run out)
fn notify_gone(reply: &str) {
    #[cfg(windows)]
    crate::island::toast::take_back(&reply[..16.min(reply.len())]);
    #[cfg(target_os = "linux")]
    crate::island::lin::take_back(&reply[..16.min(reply.len())]);
    let _ = reply;
}

impl App {
    // a line listening on a code's topic, its messages opened and checked (gen: which line it is)
    fn knock_listen(&mut self, code: &str) -> u32 {
        self.people.knock.gen += 1;
        let (gen, code, tx, ctx) = (self.people.knock.gen, code.to_string(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let (key, topic) = keys(&code);
            let (tx2, ctx2) = (tx.clone(), ctx.clone());
            let on: relay::On = Arc::new(move |ev| {
                let m = match ev {
                    relay::Ev::Msg(b) => match open(&key, &b) {
                        Some(v) => KMsg::In(gen, v),
                        None => return, // (damaged, too big, not ours: dropped)
                    },
                    relay::Ev::Dropped => KMsg::Dropped(gen),
                };
                let _ = tx2.send(crate::Msg::People(Msg::Knock(m)));
                ctx2.request_repaint();
            });
            let r = relay::connect(&list(&topic), 0, &topic, on).map(|(c, _)| c);
            let _ = tx.send(crate::Msg::People(Msg::Knock(KMsg::Up(gen, r))));
            ctx.request_repaint();
        });
        gen
    }

    /// The name the other person sees: Discord's, else Listen together's.
    pub fn knock_me(&self) -> String {
        let k = &self.people.knock;
        if k.discord_name.is_empty() { self.people.tg.name.clone() } else { k.discord_name.clone() }
    }

    /// The door, as the link names it, while requests are heard (for Discord's button). None: not heard.
    pub fn knock_code(&self) -> Option<&str> {
        let k = &self.people.knock;
        (self.people.discord && k.on && !k.door_link.is_empty()).then_some(k.door_link.as_str())
    }

    /// A Listen link opened: their song plays (links.rs), and this asks.
    pub fn knock_offer(&mut self, name: &str, code: &str) {
        if !self.about_agreed() {
            return; // (the terms not agreed to yet: nothing is sent, nobody's name with it)
        }
        let Some(name) = self::name(&json!(name)).filter(|_| door(code).is_some()) else { return };
        if matches!(self.people.knock.ask, Ask::Waiting { .. }) {
            return; // (one at a time: the one asked already waits its answer)
        }
        self.note(format!("knock offer {name}"));
        self.people.knock.ask = Ask::Offer { name, code: code.into() };
        self.people_wake();
    }

    pub fn knock_act(&mut self, a: &Act) {
        let t = self.t;
        match a {
            Act::KnockYes => {
                let reply = new_code();
                if self.people.knock.ask.yes(&reply, t) {
                    let k = &mut self.people.knock;
                    let rng = ring::rand::SystemRandom::new();
                    k.eph = ring::agreement::EphemeralPrivateKey::generate(&ring::agreement::X25519, &rng).ok();
                    k.my_e = k.eph.as_ref().and_then(|sk| sk.compute_public_key().ok()).map(|p| pack::b64url(p.as_ref())).unwrap_or_default();
                    k.secret = new_code();
                    self.people.knock.reply_gen = self.knock_listen(&reply); // (listening first: the answer can't come before it)
                }
            }
            Act::KnockNo | Act::KnockOk => self.people.knock.ask = Ask::Off,
            Act::KnockCancel => {
                if let Some(code) = self.people.knock.ask.cancel() {
                    let code = door(&code).map(|d| d.0.to_string()).unwrap_or_default();
                    send_once(code, json!({ "k": "cancel", "f": self.knock_id(), "s": self.people.knock.secret }));
                    self.knock_reply_off();
                    self.note("knock cancelled".into());
                }
            }
            Act::KnockAccept | Act::KnockReject => {
                if self.people.knock.door.queue.is_empty() {
                    return;
                }
                let r = self.people.knock.door.queue.remove(0);
                notify_gone(&r.reply);
                self.note(format!("knock {} {}", if *a == Act::KnockAccept { "accepted" } else { "rejected" }, r.name));
                if *a == Act::KnockReject {
                    if let Some(sign) = &self.people.knock.sign {
                        send_once(r.reply.clone(), answer(sign, &r, None));
                    }
                } else {
                    // (your session: the one on, or a new one — your song playing on); sent once it's up (knock_tick)
                    (self.page, self.panel, self.scroll) = (None, Some(crate::Panel::Together), 0.);
                    if self.people.tg.role == Role::Off && self.people.tg.coming == Role::Off {
                        self.tg_start(None);
                    }
                    self.say(format!("{} is joining you", r.name));
                    self.people.knock.accepted.push(r);
                }
            }
            _ => {}
        }
        self.people_wake();
    }

    // our id in a session (Listen together's), made if there's none yet
    fn knock_id(&mut self) -> String {
        if self.people.tg.me.is_empty() {
            self.people.tg.me = pack::code("abcdefghijklmnopqrstuvwxyz0123456789", 8);
        }
        self.people.tg.me.clone()
    }

    fn knock_reply_off(&mut self) {
        let k = &mut self.people.knock;
        if let Some(c) = k.reply_conn.take() {
            c.close();
        }
        (k.reply_gen, k.eph) = (0, None);
    }

    pub fn knock_msg(&mut self, m: KMsg) {
        let t = self.t;
        match m {
            KMsg::Up(gen, r) => {
                let k = &mut self.people.knock;
                if gen == k.door_gen && k.opening {
                    k.opening = false;
                    match r {
                        Ok(c) => {
                            k.door_conn = Some(c);
                            self.note("knock listening".into());
                        }
                        Err(e) => {
                            k.retry = t + 10.; // (tried again in a while)
                            self.note(format!("knock couldn't listen: {e}"));
                        }
                    }
                } else if gen == k.reply_gen {
                    let Ask::Waiting { name, code, reply, .. } = k.ask.clone() else {
                        if let Ok(c) = r {
                            c.close();
                        }
                        return;
                    };
                    match r {
                        Ok(c) => {
                            k.reply_conn = Some(c);
                            if let Ask::Waiting { since, .. } = &mut k.ask {
                                *since = t; // (its minute counted from the knock itself, as the sharer's is)
                            }
                            let h = pack::hex(&pack::sha256(k.secret.as_bytes()));
                            let (e, code) = (k.my_e.clone(), door(&code).map(|d| d.0.to_string()).unwrap_or_default());
                            let (me, id) = (self.knock_me(), self.knock_id());
                            send_once(code, json!({ "k": "knock", "n": me, "r": reply, "f": id, "e": e, "h": h }));
                            self.note(format!("knock asked {name} as {me}"));
                        }
                        Err(_) => k.ask = Ask::Said(format!("Couldn't reach {name}: check the connection and try again.")),
                    }
                } else if let Ok(c) = r {
                    c.close(); // (a line no longer wanted)
                }
            }
            KMsg::In(gen, v) => {
                let k = &mut self.people.knock;
                if gen == k.door_gen && k.door_conn.is_some() {
                    match v["k"].as_str() {
                        Some("knock") => {
                            let took = k.door.knock(&v, t);
                            let n = name(&v["n"]).unwrap_or_default();
                            self.note(format!("knock {} {n}", if took { "from" } else { "ignored" }));
                            if took && self.people.knock.door.queue.len() == 1 {
                                self.knock_notify(&n);
                            }
                        }
                        Some("cancel") => {
                            let gone = k.door.cancel(v["f"].as_str().unwrap_or(""), v["s"].as_str().unwrap_or(""));
                            gone.iter().for_each(|r| notify_gone(r));
                            if !gone.is_empty() {
                                self.note("knock taken back".into());
                            }
                        }
                        _ => {}
                    }
                } else if gen == k.reply_gen {
                    let (name, key, reply) = match &k.ask {
                        Ask::Waiting { name, code, reply, .. } => (name.clone(), door(code).map(|d| d.1).unwrap_or_default(), reply.clone()),
                        _ => return,
                    };
                    // (signed by them, for this request; a Yes's code opened with our key — else not theirs: dropped)
                    let sk = if v["k"] == "yes" { k.eph.take() } else { None };
                    let Some(v) = check(&v, &key, &reply, &k.my_e, sk) else {
                        self.note("knock answer not theirs".into());
                        return;
                    };
                    let join = k.ask.answer(&v);
                    if !matches!(k.ask, Ask::Waiting { .. }) {
                        self.knock_reply_off();
                    }
                    self.note(format!("knock answer {}", v["k"].as_str().unwrap_or("")));
                    if let Some(code) = join {
                        (self.page, self.panel, self.scroll) = (None, Some(crate::Panel::Together), 0.);
                        self.tg_join(&code);
                        self.say(format!("Joining {name}…"));
                    }
                }
            }
            KMsg::Dropped(gen) => {
                let k = &mut self.people.knock;
                if gen == k.door_gen {
                    (k.door_conn, k.retry) = (None, t + 5.); // (opened again in a moment)
                } else if gen == k.reply_gen {
                    k.reply_conn = None;
                }
            }
        }
        self.people_wake();
    }

    /// Four times a second (people_msg's Tick): the door opened or shut as the switches say, waits run out, an accepted
    /// request answered once the session is up. No door till the website's /o/ page is up (links::open_live): no request
    /// could come to it before.
    pub fn knock_tick(&mut self) {
        let (t, want) = (self.t, self.people.discord && self.people.knock.on && crate::links::open_live() && self.about_agreed());
        let k = &mut self.people.knock;
        if want && k.door_conn.is_none() && !k.opening && t >= k.retry {
            if k.code.is_empty() {
                let rng = ring::rand::SystemRandom::new();
                k.sign = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).ok().and_then(|p| ring::signature::Ed25519KeyPair::from_pkcs8(p.as_ref()).ok());
                use ring::signature::KeyPair;
                let key = k.sign.as_ref().map(|s| pack::b64url(s.public_key().as_ref())).unwrap_or_default();
                (k.code, k.token) = (new_code(), new_code());
                k.door_link = format!("{}.{key}", k.code);
            }
            k.opening = true;
            let code = k.code.clone();
            self.people.knock.door_gen = self.knock_listen(&code);
        } else if !want && (k.door_conn.is_some() || k.opening) {
            if let Some(c) = k.door_conn.take() {
                c.close();
            }
            (k.opening, k.door_gen) = (false, 0);
            k.door.queue.drain(..).for_each(|r| notify_gone(&r.reply));
            self.note("knock closed".into());
        }
        let k = &mut self.people.knock;
        k.door.tick(t).iter().for_each(|r| notify_gone(r));
        if k.ask.tick(t) {
            self.knock_reply_off();
            self.note("knock no answer".into());
        }
        let tg = &self.people.tg;
        if !self.people.knock.accepted.is_empty() && tg.coming == Role::Off {
            let acc = std::mem::take(&mut self.people.knock.accepted);
            // (the session up: each accepted one sent it; it didn't start: their waits run out)
            if tg.role != Role::Off {
                let code = tg.code.clone();
                for r in acc {
                    if let Some(sign) = &self.people.knock.sign {
                        send_once(r.reply.clone(), answer(sign, &r, Some(&code)));
                    }
                    self.note(format!("knock sent the session to {}", r.name));
                }
            }
        }
    }

    // NetherFlow not in front: Windows' own notification, its buttons links back to this window (never a test run)
    fn knock_notify(&mut self, name: &str) {
        let front = self.ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if front || self.people_test() || self.o.profile.is_some() {
            return;
        }
        #[cfg(windows)]
        if let Some(r) = self.people.knock.door.queue.first() {
            let tk = &self.people.knock.token;
            let acts = [("Accept", format!("netherflow://knock/accept/{}/{tk}", r.reply)), ("Reject", format!("netherflow://knock/reject/{}/{tk}", r.reply))];
            let left = (WAIT - 5. - (self.t - r.at)).max(1.);
            let _ = crate::island::toast::ask(&format!("{name} wants to listen together"), "They pressed Listen on your Discord status.", &acts, &r.reply[..16], left);
        }
        // (Linux: the desktop's own, its buttons pressed handed back as the same links — as another start hands one)
        #[cfg(target_os = "linux")]
        if let Some(r) = self.people.knock.door.queue.first() {
            let tk = &self.people.knock.token;
            let acts = [("Accept", format!("netherflow://knock/accept/{}/{tk}", r.reply)), ("Reject", format!("netherflow://knock/reject/{}/{tk}", r.reply))];
            let left = (WAIT - 5. - (self.t - r.at)).max(1.);
            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
            let on = move |link: String| {
                let _ = tx.send(crate::Msg::Again(vec![link.into()]));
                ctx.request_repaint();
            };
            let (title, reply) = (format!("{name} wants to listen together"), r.reply[..16].to_string());
            std::thread::spawn(move || {
                if let Err(e) = crate::island::lin::ask(&title, "They pressed Listen on your Discord status.", &acts, &reply, left, on) {
                    eprintln!("notification: {e}");
                }
            });
        }
    }

    /// A notification's button (links.rs, "<reply>/<this run's secret>"): that request accepted or rejected, if it's still
    /// waiting; a link without this run's secret (from anywhere else) does nothing.
    pub fn knock_link(&mut self, accept: bool, r: &str) {
        let Some((reply, _)) = r.split_once('/').filter(|(_, tk)| !tk.is_empty() && *tk == self.people.knock.token) else { return };
        let q = &mut self.people.knock.door.queue;
        if let Some(i) = q.iter().position(|r| r.reply == reply) {
            let r = q.remove(i);
            q.insert(0, r);
            self.knock_act(if accept { &Act::KnockAccept } else { &Act::KnockReject });
        } else {
            self.say("That request has ended");
        }
    }

    /// Whether this part needs the time (people_wake).
    pub fn knock_busy(&self) -> bool {
        let k = &self.people.knock;
        k.ask != Ask::Off || !k.door.queue.is_empty() || !k.accepted.is_empty() || k.door_conn.is_some() || k.opening
    }

    /// The tests' log line.
    pub fn knock_log(&self) -> String {
        let k = &self.people.knock;
        let ask = match &k.ask {
            Ask::Off => "-".to_string(),
            Ask::Offer { name, .. } => format!("offer {name}"),
            Ask::Waiting { name, .. } => format!("waiting {name}"),
            Ask::Said(s) => format!("said {s}"),
        };
        format!("   knock {} | door {} | waiting {} | ask {ask}", if k.on { "On" } else { "Off" }, if k.door_conn.is_some() { "open" } else { "shut" }, k.door.queue.len())
    }

    /// What its popup says now: its title, its line, its buttons (words, press). None: nothing asked.
    pub(crate) fn knock_ask(&self) -> Option<(String, String, Vec<(&'static str, Act)>)> {
        let k = &self.people.knock;
        let me = self.knock_me();
        Some(match (&k.ask, k.door.queue.first()) {
            (Ask::Offer { name, .. }, _) => (format!("Listen together with {name}?"), format!("You'll hear their song, live. They'll see you as {me}."), vec![("Not now", Act::KnockNo), ("Yes", Act::KnockYes)]),
            (Ask::Waiting { name, .. }, _) => (format!("Asking {name}"), "Waiting for their yes (up to a minute).".into(), vec![("Cancel", Act::KnockCancel)]),
            (Ask::Said(s), _) => (s.clone(), "Their song plays on here.".into(), vec![("OK", Act::KnockOk)]),
            (Ask::Off, Some(r)) => (format!("{} wants to listen together", r.name), format!("From your Discord status. They'll hear your song and see you as {me}."), vec![("Reject", Act::KnockReject), ("Accept", Act::KnockAccept)]),
            _ => return None,
        })
    }

    /// Its popup, over every screen: the requester's ask first, else the request at the front of the door.
    pub fn knock_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let Some((title, line, btns)) = self.knock_ask() else {
            self.people.knock.shown.clear();
            return;
        };
        let (t, waiting) = (self.t, matches!(self.people.knock.ask, Ask::Waiting { .. }));
        if self.people.knock.shown != title {
            (self.people.knock.shown, self.people.knock.since) = (title.clone(), t);
        }
        let ctx = c.ctx.clone();
        // (fades in as the app's dialogs do: .4 s, CSS's ease)
        let fade_in = if crate::cursor::motion() { crate::island::bez(crate::island::EASE, ((t - self.people.knock.since) / 0.4).clamp(0., 1.) as f32) } else { 1. };
        if fade_in < 1. || waiting {
            ctx.request_repaint();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            acts.push(crate::Act::People(btns[0].1.clone()));
        }
        let ui = &mut self.kbd_modal(ui, "knock");
        let p = {
            let mut p = c.p.clone();
            p.multiply_opacity(fade_in);
            p
        };
        let bw = (c.w - 32.).min(520.);
        let inner = bw - 58.;
        let th0 = c.th;
        let head = p.layout(title.clone(), egui::FontId::new((0.05 * c.w).clamp(26., 34.), egui::FontFamily::Name("serif-i".into())), th0.ink, inner);
        let body = txt(&line, 13., Fam::Mono, th0.ink(0.6)).ls(0.01).lh(20.).wrap(inner).galley(&p);
        let bh = 29. + 16.8 + 16. + head.size().y + 12. + body.size().y + 26. + 38.8 + 29.;
        let c2 = Cx { ctx: c.ctx.clone(), p: p.clone(), th: c.th, s: c.s, w: c.w, h: c.h, ppp: c.ppp, pad: c.pad, kick: c.kick, dt: c.dt };
        let (r, th) = self.dlg_box(ui, &c2, bw, bh);
        let x = r.left() + 29.;
        let mut y = r.top() + 29.;
        // its label, and while it waits three dots lit one after another
        let kick = lbl("Listen together", th.a);
        kick.paint(&p, pos2(x, y + 8.4), Align2::LEFT_CENTER);
        if waiting {
            let at = x + kick.width(&p) + 14.;
            for i in 0..3 {
                let w = (((t * 1.6 - i as f64 * 0.22).rem_euclid(1.)) as f32 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                p.circle_filled(pos2(at + i as f32 * 11., y + 8.4), 2.6, fade(th.a, 0.25 + 0.75 * w));
            }
        }
        y += 16.8 + 16.;
        p.galley(pos2(x, y), head.clone(), th.ink);
        y += head.size().y + 12.;
        p.galley(pos2(x, y), body, th.ink);
        // its buttons, from the right: the main one, then the other as a quiet word
        let mut right = r.right() - 29.;
        for (i, (words, act)) in btns.iter().enumerate().rev() {
            let main = i == btns.len() - 1;
            let w = if main { lbl(words, th.bg).w(500.).css_width(&p) + 40. } else { lbl(words, th.ink).width(&p) };
            let br = Rect::from_min_size(pos2(right - w, r.bottom() - 29. - 38.8), vec2(w, 38.8));
            let id = format!("knock-{words}");
            let hit = if main { crate::presets::pill_btn(ui, &p, &th, &id, br, words, true) } else { crate::pages::link(ui, &p, &id, pos2(br.left(), br.center().y), words, th.ink).clicked() };
            if hit {
                acts.push(crate::Act::People(act.clone()));
            }
            right -= w + 24.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knock(f: &str) -> Value {
        json!({ "k": "knock", "n": "Mia", "r": "0123456789abcdef0123456789abcdef", "f": f, "e": pack::b64url(&[1; 32]), "h": pack::hex(&pack::sha256(f.as_bytes())) })
    }

    #[test]
    fn messages_sealed_and_checked() {
        let code = new_code();
        assert!(is_code(&code) && !is_code("0123") && !is_code(&"G".repeat(32)));
        let (key, topic) = keys(&code);
        assert!(topic.starts_with("nf2/") && is_code(&topic[4..]) && !topic.contains(&code), "the topic doesn't give the code away");
        let b = seal(&code, &knock("abc12345"));
        assert_eq!(open(&key, &b).unwrap()["n"], "Mia");
        // (damaged, another code's, too big, not one of these, missing what it needs: nothing)
        let mut bad = b.clone();
        bad[20] ^= 1;
        assert!(open(&key, &bad).is_none());
        assert!(open(&keys(&new_code()).0, &b).is_none());
        assert!(open(&key, &seal(&code, &json!({ "k": "knock", "n": "x".repeat(MOST), "r": "0123456789abcdef0123456789abcdef", "f": "a" }))).is_none());
        assert!(open(&key, &seal(&code, &json!({ "k": "boom" }))).is_none());
        assert!(open(&key, &seal(&code, &json!({ "k": "knock", "n": "Mia", "r": "short", "f": "a" }))).is_none());
        assert!(open(&key, &seal(&code, &json!({ "k": "knock", "n": "  ", "r": "0123456789abcdef0123456789abcdef", "f": "a" }))).is_none());
        assert!(open(&key, &seal(&code, &json!({ "k": "knock", "n": "Mia", "r": "0123456789abcdef0123456789abcdef", "f": "a" }))).is_none(), "no key, no hash: nothing");
        assert!(open(&key, &seal(&code, &json!({ "k": "yes", "e": pack::b64url(&[1; 32]), "c": "x", "g": "y" }))).is_some());
        assert!(open(&key, &seal(&code, &json!({ "k": "yes", "c": "ABCDEFGHJ" }))).is_none(), "an unsigned Yes: nothing");
        assert!(open(&key, &[0u8; 10]).is_none());
        assert_eq!(name(&json!("  Mia\u{7}  the  great and a very long name indeed ")).unwrap(), "Mia  the  great and a very lon");
        assert_eq!(name(&json!("\u{202E}tropuS\u{200B} drocsiD\u{2066}")).unwrap(), "tropuS drocsiD", "no text turned round, nothing hidden");
    }

    #[test]
    fn the_requesters_states() {
        let offer = || Ask::Offer { name: "Mia".into(), code: "c".into() };
        // ask → waiting → accepted
        let mut a = offer();
        assert!(a.yes("r", 10.) && matches!(a, Ask::Waiting { since: 10., .. }));
        assert_eq!(a.answer(&json!({ "k": "yes", "c": "ABCDEFGHJ" })), Some("ABCDEFGHJ".into()));
        assert_eq!(a, Ask::Off);
        // rejected
        let mut a = offer();
        a.yes("r", 0.);
        assert_eq!(a.answer(&json!({ "k": "no" })), None);
        assert_eq!(a, Ask::Said("Mia said no to listening together.".into()));
        // no answer: not before the minute, then said once
        let mut a = offer();
        a.yes("r", 0.);
        assert!(!a.tick(59.));
        assert!(a.tick(60.) && a == Ask::Said("No answer from Mia.".into()));
        assert!(!a.tick(200.));
        // cancelled: the door's code to tell
        let mut a = offer();
        a.yes("r", 0.);
        assert_eq!(a.cancel(), Some("c".into()));
        assert_eq!(a, Ask::Off);
        // nothing offered: Yes, an answer and Cancel do nothing
        let mut a = Ask::Off;
        assert!(!a.yes("r", 0.) && a.answer(&json!({ "k": "yes", "c": "ABCDEFGHJ" })).is_none() && a.cancel().is_none());
    }

    #[test]
    fn answers_only_from_the_sharer_and_only_for_the_requester() {
        use ring::agreement::{EphemeralPrivateKey, X25519};
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let rng = ring::rand::SystemRandom::new();
        let pair = || Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&rng).unwrap().as_ref()).unwrap();
        let (ana, mallory) = (pair(), pair());
        let ana_key = ana.public_key().as_ref().to_vec();
        let eph = || {
            let sk = EphemeralPrivateKey::generate(&X25519, &rng).unwrap();
            let e = pack::b64url(sk.compute_public_key().unwrap().as_ref());
            (sk, e)
        };
        let (sk, e) = eph();
        let r = Req { name: "Ben".into(), reply: "0123456789abcdef0123456789abcdef".into(), from: "b".into(), at: 0., e: e.clone(), h: String::new() };
        // Ana's Yes: Ben opens the session's code
        let yes = answer(&ana, &r, Some("ABCDEFGHJ"));
        assert!(!yes.to_string().contains("ABCDEFGHJ"), "the code sealed, not in the clear");
        assert_eq!(check(&yes, &ana_key, &r.reply, &e, Some(sk)), Some(json!({ "k": "yes", "c": "ABCDEFGHJ" })));
        // someone else's key (Ben's key taken by another): not opened
        let (sk2, _) = eph();
        assert_eq!(check(&yes, &ana_key, &r.reply, &e, Some(sk2)), None);
        // Ana's No: read; Mallory's No or Yes, or Ana's for another request: dropped
        let no = answer(&ana, &r, None);
        assert_eq!(check(&no, &ana_key, &r.reply, &e, None), Some(json!({ "k": "no" })));
        assert_eq!(check(&answer(&mallory, &r, None), &ana_key, &r.reply, &e, None), None);
        let (sk3, e3) = eph();
        assert_eq!(check(&answer(&mallory, &r, Some("ZZZZZZZZZ")), &ana_key, &r.reply, &e, Some(sk3)), None);
        assert_eq!(check(&no, &ana_key, "fedcba9876543210fedcba9876543210", &e, None), None);
        assert_eq!(check(&no, &ana_key, &r.reply, &e3, None), None);
        // a door as the link names it
        let d = format!("0123456789abcdef0123456789abcdef.{}", pack::b64url(&ana_key));
        assert_eq!(door(&d), Some(("0123456789abcdef0123456789abcdef", ana_key.clone())));
        assert!(door("0123456789abcdef0123456789abcdef").is_none() && door("0123.abc").is_none());
    }

    #[test]
    fn the_sharers_queue() {
        let mut d = Door::default();
        assert!(d.knock(&knock("a"), 0.) && d.knock(&knock("b"), 1.));
        assert_eq!(d.queue.iter().map(|r| r.from.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        // the same one again within two minutes: not heard; after: heard
        assert!(!d.knock(&knock("a"), 30.));
        d.tick(56.);
        assert!(d.queue.is_empty(), "each lets go after its minute");
        assert!(d.knock(&knock("a"), 121.));
        // Cancel takes theirs back, only with their secret
        assert!(d.cancel("a", "wrong").is_empty() && d.queue.len() == 1);
        assert_eq!(d.cancel("a", "a"), ["0123456789abcdef0123456789abcdef"]);
        assert!(d.queue.is_empty());
        // six a minute, the seventh not heard; a minute on, heard again
        let mut d = Door::default();
        for i in 0..6 {
            assert!(d.knock(&knock(&format!("p{i}")), i as f64));
        }
        assert!(!d.knock(&knock("p7"), 10.));
        assert!(d.knock(&knock("p8"), 61.));
    }
}
