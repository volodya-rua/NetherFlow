// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Playlists edited together, and Mix with a friend (index.html: collab*, blendInvite, blendWith).
//
// A playlist edited together: shared by its link (…/p/#e.<16 letters and digits>), and everyone who has it can add songs
// to it, take them out and rename it, here or in the page. Kept in step through NetherFlow's own relay (the topic nf1/l…,
// the same little MQTT line as Listen together's: people/relay.rs) — down, the first public relay that answers, in an
// order the code picks; on ours, a copy kept on a public one too, for members still on an older NetherFlow — sealed end
// to end with a key made from the link's code: the relay keeps the latest copy, only noise to it, for whoever opens it
// next. Each song remembers when it was
// added and when it was taken out, the name when it was given, so two people editing at once both count — for the same
// song, the later of the two — and the songs are in the order they were added. What the page keeps with such a playlist
// (collab, ops, nameAt, nameSeen) is kept with it here too, in the library as the page keeps it: written in as the
// library is kept (main.rs's keep_lib), read back at the start.
//
// Mix with a friend (Explore): your taste as a share link marked as a mix; a friend's, opened here, becomes "Mix with
// <their name>": the songs you both love first, then theirs and yours in turn. The songs ride in the link.
use crate::library::{track_from, track_json, Playlist};
use crate::model::Track;
use crate::pages::{field_look, link, shadow};
use crate::people::{self, pack, qr, relay, share};
use crate::screen::Cx;
use crate::ui::{self, fade, lbl};
use crate::{search, App};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The most songs a playlist edited together holds (the page's COLLAB_MAX).
pub const MAX: usize = 2500;
/// The share sheet's words under an invite's code (the page's collabInvite).
pub const INVITE: &str = "Anyone with this link can edit. They paste it in search to join.";
// the fields a song has (the page's TRACK_KEYS): what's sent of one of ours, and all that's taken of another member's
const TRACK_KEYS: [&str; 21] = [
    "trackId", "trackName", "artistId", "artistName", "collectionName", "trackNumber", "discNumber", "artworkUrl100", "trackTimeMillis", "previewUrl", "releaseDate", "primaryGenreName", "kind", "ytId",
    "ytTitle", "epUrl", "epShow", "epBook", "epAbout", "epLive", "epNoSave",
];
/// Where another member's song's picture and preview may come from: the catalogue's and YouTube's own hosts (also what
/// another device's synced song may bring: sync/merge.rs's theirs).
pub(crate) const ART_HOSTS: [&str; 4] = ["mzstatic.com", "ytimg.com", "googleusercontent.com", "ggpht.com"];
pub(crate) const PREVIEW_HOSTS: [&str; 2] = ["apple.com", "mzstatic.com"];

/// What a press of this part's does: Act::Collab(..), done in collab_act.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// A playlist's Edit together: made one to edit together (its code, the relay, the invite) — or, once it is, its Invite.
    Edit(String),
    /// Its Stop editing together: this copy stays, as an ordinary playlist; the others go on without it.
    Stop(String),
    /// Explore's Mix with a friend: the name asked for; then given (Make my link), or not (Cancel, Esc: None).
    BlendAsk,
    BlendName(Option<String>),
    /// (the tests: a press of the app's own on the open playlist — a song taken out, one moved — and a rename)
    Press(Box<crate::Act>),
    Rename(String, String),
}

/// What its threads say back (crate::Msg::Collab): a playlist's connection to the relay up (which one: a late answer for
/// one let go is let go too; on which relay, its key with it) or not; on ours, its copy on a public relay up too (on
/// which); a copy that came, opened; a connection dropped (true: the public relay's copy).
pub enum Msg {
    Up(String, u32, Result<(relay::Conn, usize, Vec<u8>), String>),
    Old(String, u32, relay::Conn, usize),
    Got(String, u32, Value),
    Dropped(String, u32, bool),
}

/// A playlist's own memory of being edited together (the page's p.collab, p.ops, p.nameAt, p.nameSeen): its code; each
/// song's last add and last taking out, by its id (ms); when its name was given, and the name last seen here (a
/// rename is caught by looking).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub code: String,
    pub ops: BTreeMap<String, [f64; 2]>,
    pub name_at: f64,
    pub name_seen: Option<String>,
}

// a code's line to the relay: its topic and key, the connection (or one coming), the copy the relay holds (its sig);
// what's due — a send, a connection — and what's done once it's up; how often it dropped in a row (the wait before
// the next try grows with it); what was sent and taken (the tests' log)
struct Link {
    topic: String,
    key: Vec<u8>,
    conn: Option<relay::Conn>,
    at: usize,                              // (which relay it's on: relay::relays)
    old: Option<(relay::Conn, u32, usize)>, // (on ours: the copy on a public relay — its connection's gen, which relay)
    gen: u32,
    connecting: bool,
    sent: String,
    tries: u32,
    push_at: Option<f64>,
    connect_at: Option<f64>,
    after: Option<f64>,
    invite: bool,
    pushed: u32,
    got: u32,
}

impl Link {
    fn new(code: &str) -> Self {
        Link { topic: topic_of(code), key: Vec::new(), conn: None, at: 0, old: None, gen: 0, connecting: false, sent: String::new(), tries: 0, push_at: None, connect_at: None, after: None, invite: false, pushed: 0, got: 0 }
    }
}

/// What it remembers while the app runs: App.collab.
#[derive(Default)]
pub struct State {
    // each playlist edited together here, by its id; each code's line to the relay
    meta: HashMap<String, Meta>,
    links: HashMap<String, Link>,
    // the library's rev and meta as their fields were last put into the kept one: neither changed, not made again
    put: Option<(u64, HashMap<String, Meta>)>,
    // a join waiting for the playlist (its code, till when, from which relay on)
    joining: Option<(String, f64, usize)>,
    // Mix with a friend's name box: what's typed, and whether it was just opened; the last mix made here (the tests' log)
    pub(crate) ask: Option<(String, bool)>,
    mixed: String,
}

// ---------- what the page does to a playlist edited together, step by step (its own functions, the same results) ----------

/// The key a code's copies are sealed with (the page's collabKeys: PBKDF2, 120,000 rounds — off the screen's thread).
pub fn seal_key(code: &str) -> Vec<u8> {
    pack::stretch(code, "netherflow-list-1", 120_000, 32)
}

/// The relay's topic for a code (nothing in it says what the code is).
pub fn topic_of(code: &str) -> String {
    format!("nf1/l{}", &pack::sha256hex(format!("nf-list:{code}").as_bytes())[..32])
}

/// A copy squeezed, then sealed (the page's collabSeal), and opened again (collabUnseal: not ours, or broken — None;
/// its unpacking capped at 8 MB).
pub fn seal(key: &[u8], s: &Value) -> Vec<u8> {
    pack::seal(key, &pack::deflate(s.to_string().as_bytes()))
}
pub fn unseal(key: &[u8], b: &[u8]) -> Option<Value> {
    serde_json::from_slice(&pack::inflate(&pack::open(key, b)?, 8_000_000)?).ok()
}

// a number as the page's JSON writes it (a whole one without ".0")
fn num(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 9e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

// what's true to the page: words, a number but 0, true, a list, an object
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

// String(v), as the page makes a song's id of what came
fn js_str(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => num(n.as_f64().unwrap_or(0.)).to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Null) => "null".into(),
        Some(Value::Array(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { js_str(Some(x)) }).collect::<Vec<_>>().join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

// +v || 0, as the page reads a time that came
fn js_num(v: Option<&Value>) -> f64 {
    let n = match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.),
        Some(Value::String(s)) => match js_trim(s) {
            "" => 0.,
            "Infinity" | "+Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            w if w.bytes().all(|c| c.is_ascii_digit() || b"+-.eE".contains(&c)) => w.parse().unwrap_or(f64::NAN),
            _ => f64::NAN,
        },
        Some(Value::Bool(b)) => *b as u8 as f64,
        Some(Value::Array(a)) if a.len() <= 1 => js_num(a.first()),
        _ => f64::NAN,
    };
    if n.is_nan() {
        0.
    } else {
        n
    }
}

// what the page's trim takes off
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

// the first n UTF-16 units of a name, as the page's slice counts them (a pair split there left out)
fn cut16(s: &str, n: usize) -> String {
    let mut used = 0;
    s.chars().take_while(|c| {
        used += c.len_utf16();
        used <= n
    })
    .collect()
}

fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

/// A song's id that a playlist edited together holds (the page's COLLAB_ID): the catalogue's, an upload's (yt:), one
/// imported and not matched yet (q:).
pub fn id_ok(id: &str) -> bool {
    if let Some(v) = id.strip_prefix("yt:") {
        return v.len() == 11 && v.bytes().all(word);
    }
    if let Some(v) = id.strip_prefix("q:") {
        return (1..=7).contains(&v.len()) && v.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase());
    }
    (1..=15).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_digit())
}

// an address on one of these hosts (or their own subdomains): https://<host>/…
pub(crate) fn from_host(url: &str, hosts: &[&str]) -> bool {
    let Some((host, _)) = url.strip_prefix("https://").and_then(|r| r.split_once('/')) else { return false };
    hosts.iter().any(|d| host == *d || host.strip_suffix(d).and_then(|h| h.strip_suffix('.')).is_some_and(|h| h.split('.').all(|l| !l.is_empty() && l.bytes().all(word))))
}

/// Another member's song, as the page takes one (its collabTrack — anyone with the link can write to it, so nothing
/// else gets in): only the fields a song has, of the kinds they are; its picture and preview only from Apple's and
/// YouTube's own hosts; a song, never an episode's sound from anyone's address. None: not a song.
pub fn take(t: &Value) -> Option<Value> {
    let o = t.as_object()?;
    let id = js_str(o.get("trackId"));
    if !id_ok(&id) {
        return None;
    }
    let mut out = Map::new();
    for k in TRACK_KEYS {
        match o.get(k) {
            Some(Value::String(s)) if !k.starts_with("ep") && s.encode_utf16().count() <= 500 => {
                out.insert(k.into(), json!(s));
            }
            Some(Value::Number(n)) if !k.starts_with("ep") => {
                out.insert(k.into(), Value::Number(n.clone()));
            }
            _ => {}
        }
    }
    let bad = |v: Option<&Value>, ok: &dyn Fn(&str) -> bool| v.is_some_and(|v| truthy(v) && !v.as_str().is_some_and(ok));
    if bad(out.get("artworkUrl100"), &|u: &str| from_host(u, &ART_HOSTS)) {
        out.remove("artworkUrl100");
    }
    if bad(out.get("previewUrl"), &|u: &str| from_host(u, &PREVIEW_HOSTS)) {
        out.remove("previewUrl");
    }
    if bad(out.get("ytId"), &|y: &str| y.len() == 11 && y.bytes().all(word)) {
        out.remove("ytId");
    }
    out.insert("trackId".into(), if id.bytes().all(|c| c.is_ascii_digit()) { json!(id.parse::<u64>().ok()?) } else { json!(id) });
    out.insert("kind".into(), json!("song"));
    truthy(out.get("trackName")?).then_some(Value::Object(out))
}

// a song of ours as it's sent (the page's slim): the fields a song has, a catalogue song's id a number
fn slim(t: &Track) -> Value {
    let j = track_json(t);
    let mut o = Map::new();
    for k in TRACK_KEYS {
        if let Some(v) = j.get(k) {
            o.insert(k.into(), v.clone());
        }
    }
    if let Some(n) = t.id.parse::<u64>().ok().filter(|_| id_ok(&t.id)) {
        o.insert("trackId".into(), json!(n));
    }
    Value::Object(o)
}

/// What changed here since the last time, as times on each song and on the name (the page's collabNote): every way a
/// playlist changes (a song added or taken out, an import) is caught by looking, not by each of them saying so.
pub fn note(p: &Playlist, m: &mut Meta, now: f64) {
    let mut here = HashSet::new();
    let mut k = 0.;
    for t in &p.tracks {
        here.insert(t.id.as_str());
        let o = m.ops.get(&t.id).copied();
        if o.is_none_or(|o| o[1] >= o[0]) {
            let r = o.map_or(0., |o| o[1]);
            m.ops.insert(t.id.clone(), [(now + k).max(r + 1.), r]); // (a ms apart: the order they're in)
            k += 1.;
        }
    }
    for (id, o) in m.ops.iter_mut() {
        if o[0] > o[1] && !here.contains(id.as_str()) {
            o[1] = now.max(o[0] + 1.);
        }
    }
    if m.name_seen.as_deref() != Some(p.name.as_str()) {
        (m.name_at, m.name_seen) = (now, Some(p.name.clone()));
    }
}

/// The playlist as it's sent (the page's collabSnap): its songs with when each was added and taken out — one taken out
/// as just its id, for 90 days, so it's taken out everywhere.
pub fn snap(p: &Playlist, m: &Meta, now: f64) -> Value {
    let have: HashMap<&str, &Track> = p.tracks.iter().map(|t| (t.id.as_str(), t)).collect();
    let old = now - 90. * 864e5;
    let i: Vec<Value> = m
        .ops
        .iter()
        .filter(|(id, o)| if o[0] > o[1] { have.contains_key(id.as_str()) } else { o[1] > old })
        // (a song of this device's own — a song file's — isn't sent: no other copy could take it, and the place it's
        // kept on this computer is nobody else's business; the page's has no such songs)
        .filter(|(id, _)| id_ok(id))
        .map(|(id, o)| json!([if o[0] > o[1] { slim(have[id.as_str()]) } else { json!({ "trackId": id }) }, num(o[0]), num(o[1])]))
        .collect();
    json!({ "v": 1, "n": p.name, "na": num(m.name_at), "i": i })
}

// a value as the page's JSON.stringify writes it in a list (nothing there: null)
fn js_json(v: Option<&Value>) -> Value {
    match v {
        None => Value::Null,
        Some(Value::Number(n)) => num(n.as_f64().unwrap_or(0.)),
        Some(v) => v.clone(),
    }
}

/// What a copy holds, whatever order its songs' details came in (the page's collabSig: two equal copies never trade
/// sends for ever). None where the page's fails (a copy it lets go).
pub fn sig(s: &Value) -> Option<String> {
    let items = s.get("i")?.as_array()?;
    let mut out = Vec::with_capacity(items.len());
    for x in items {
        out.push(match x {
            Value::Array(a) => {
                let first = a.first().filter(|v| !v.is_null())?;
                let id = if let Value::Object(o) = first { js_str(o.get("trackId")) } else { "undefined".into() };
                json!([id, js_json(a.get(1)), js_json(a.get(2))])
            }
            // ponytail: a string's letters as its items (the page's are UTF-16 units: the same for any id that counts)
            Value::String(w) if !w.is_empty() => {
                let c: Vec<String> = w.chars().map(String::from).collect();
                json!(["undefined", c.get(1), c.get(2)])
            }
            _ => return None,
        });
    }
    Some(json!([js_json(s.get("n")), js_json(s.get("na")), out]).to_string())
}

/// Another member's copy into this one (the page's collabMerge): for each song the later of the two adds and the later
/// of the two removals; the later of the two names. True: this copy changed.
pub fn merge(p: &mut Playlist, m: &mut Meta, s: &Value, now: f64) -> bool {
    let Some(items) = s.get("i").and_then(Value::as_array).filter(|_| s.get("v").and_then(Value::as_f64) == Some(1.)) else { return false };
    let mut known: HashMap<String, Track> = p.tracks.iter().map(|t| (t.id.clone(), t.clone())).collect();
    let soon = now + 7. * 864e5; // (a time from the far future is someone's broken clock: not believed)
    let mut changed = false;
    for it in items.iter().take(MAX * 3) {
        let Some(a) = it.as_array() else { continue };
        let Some(first) = a.first().filter(|v| truthy(v)) else { continue };
        let id = if let Value::Object(o) = first { js_str(o.get("trackId")) } else { "undefined".into() };
        let (add, rem) = (js_num(a.get(1)), js_num(a.get(2)));
        if !id_ok(&id) || add > soon || rem > soon || add < 0. || rem < 0. {
            continue;
        }
        let o = m.ops.get(&id).copied().unwrap_or([0., 0.]);
        let mut n = [o[0].max(add), o[1].max(rem)];
        if n[0] > n[1] && !known.contains_key(&id) {
            match take(first).and_then(|t| track_from(&t)) {
                Some(t) => {
                    known.insert(id.clone(), t);
                }
                None => n[0] = o[0], // (a song this copy can't take: its add left out, never sent back as a removal)
            }
        }
        // (a removal of a song this copy never had, with three playlists' worth of songs known already: a flood, not an
        // edit — kept, removals are sent on for 90 days and would grow the copy past what the relay takes)
        // ponytail: after a flood, copies holding different parts of it (the page's keeps all) differ, and send theirs
        // back and forth till its removals are 90 days old; the same cap in the page's collabMerge if floods happen
        if n[0] <= n[1] && !m.ops.contains_key(&id) && m.ops.len() >= MAX * 3 {
            continue;
        }
        if n != o {
            m.ops.insert(id, n);
            changed = true;
        }
    }
    let na = js_num(s.get("na"));
    if let Some(name) = s.get("n").and_then(Value::as_str).map(js_trim).filter(|n| !n.is_empty() && na > m.name_at && na <= soon) {
        p.name = cut16(name, 80);
        (m.name_at, m.name_seen) = (na, Some(p.name.clone()));
        changed = true;
    }
    if changed {
        p.tracks = m.ops.iter().filter(|(id, o)| o[0] > o[1] && known.contains_key(*id)).map(|(id, _)| known[id].clone()).collect();
    }
    order(p, m) || changed
}

/// The order every copy has (the page's collabOrder): when each song was added, then its id — nothing about this device
/// in it, so two adds at the same moment come out the same way everywhere. True: a song moved.
pub fn order(p: &mut Playlist, m: &Meta) -> bool {
    let before: Vec<String> = p.tracks.iter().map(|t| t.id.clone()).collect();
    let at = |t: &Track| m.ops.get(&t.id).map_or(0., |o| o[0]);
    p.tracks.sort_by(|x, y| at(x).partial_cmp(&at(y)).unwrap_or(std::cmp::Ordering::Equal).then_with(|| x.id.cmp(&y.id)));
    p.tracks.truncate(MAX);
    p.tracks.iter().map(|t| &t.id).ne(before.iter())
}

/// Sync everywhere's copy, just applied, against each playlist here (the page's lsApply): one it has edited together
/// under another code, or no longer — stopped on another device —, left here (its code given back: its line let go);
/// one it has edited together that isn't here, joined (as the page joins it: nothing known of its songs yet, its name
/// as it is here — its code given back: its line made).
pub fn synced(lists: &[Playlist], meta: &mut HashMap<String, Meta>, m: &Value) -> (Vec<String>, Vec<String>) {
    let (mut gone, mut joined) = (Vec::new(), Vec::new());
    for p in lists {
        let col = m["lists"][&p.id]["col"][0].as_str().unwrap_or("");
        if meta.get(&p.id).is_some_and(|x| x.code != col) {
            gone.extend(meta.remove(&p.id).map(|x| x.code));
        }
        if !col.is_empty() && !meta.contains_key(&p.id) {
            meta.insert(p.id.clone(), Meta { code: col.into(), name_seen: Some(p.name.clone()), ..Default::default() });
            joined.push(col.to_string());
        }
    }
    (gone, joined)
}

// ---------- Mix with a friend ----------

// a song as a mix's link names it, for telling the same song (the page's blendWith's key): its name and first artist;
// one known only by its catalogue id (a link carries no more of it), by that
fn blend_key(title: &str, artist: &str, apple: &str) -> String {
    if title.is_empty() {
        format!("apple:{apple}")
    } else {
        format!("{}|{}", search::flat(&search::clean(title)), crate::bridge::first_artist(artist))
    }
}

/// The page's blendWith: the mix's name ("Mix with Ana": whose taste it is; "Blend with": the first test links'), and
/// which of theirs (its key, whether it's named, the song) and mine (key, song) it holds, in order — the songs you both
/// love first, then theirs and yours in turn, 60 at most.
pub fn blend<T: Clone>(name: &str, theirs: &[(String, bool, T)], mine: &[(String, T)]) -> (String, Vec<T>) {
    let low = name.to_ascii_lowercase();
    let rest = ["mix with", "blend with"].into_iter().find(|p| low.starts_with(p)).map_or(name, |p| &name[p.len()..]);
    let friend = Some(js_trim(rest)).filter(|f| !f.is_empty()).unwrap_or("a friend");
    let (theirs, mine) = (&theirs[..theirs.len().min(60)], &mine[..mine.len().min(60)]);
    let keys: HashSet<&str> = mine.iter().map(|x| x.0.as_str()).collect();
    let mut out: Vec<(&String, &T)> = theirs.iter().filter(|x| x.1 && keys.contains(x.0.as_str())).map(|x| (&x.0, &x.2)).collect(); // (both of you: first)
    let mut used: HashSet<&String> = out.iter().map(|x| x.0).collect();
    let mut i = 0;
    while out.len() < 60 && (i < theirs.len() || i < mine.len()) {
        for x in [theirs.get(i).map(|x| (&x.0, &x.2)), mine.get(i).map(|x| (&x.0, &x.1))].into_iter().flatten() {
            if used.insert(x.0) {
                out.push(x);
            }
        }
        i += 1;
    }
    out.truncate(60);
    (format!("Mix with {friend}"), out.into_iter().map(|x| x.1.clone()).collect())
}

impl App {
    // the playlist edited together with this code, here: its id
    fn collab_list_of(&self, code: &str) -> Option<String> {
        self.lib.playlists.iter().find(|p| self.collab.meta.get(&p.id).is_some_and(|m| m.code == code)).map(|p| p.id.clone())
    }

    /// Once, as the app starts (the page's collabStart): each playlist edited together connected, a little apart — what
    /// changed while away taken in — and this copy's changes sent five seconds on.
    pub fn collab_start(&mut self) {
        if !self.store.library_says("\"collab\"") {
            return; // (none: not the whole library made from its words again to find that)
        }
        let t = self.t;
        let kept = self.store.shared("netherflow.library");
        for p in kept["playlists"].as_array().into_iter().flatten() {
            let (Some(id), Some(code)) = (p["id"].as_str(), p["collab"].as_str().filter(|c| !c.is_empty())) else { continue };
            if self.lib.playlist(id).is_none() {
                continue;
            }
            let ops = p["ops"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), [v[0].as_f64()?, v[1].as_f64()?]))).collect();
            let m = Meta { code: code.to_string(), ops, name_at: p["nameAt"].as_f64().unwrap_or(0.), name_seen: p["nameSeen"].as_str().map(str::to_string) };
            let n = self.collab.links.len() as f64;
            let l = self.collab.links.entry(code.to_string()).or_insert_with(|| Link::new(code));
            (l.connect_at, l.after) = (Some(t + 0.4 * n), Some(5.));
            self.collab.meta.insert(id.to_string(), m);
        }
    }

    /// The library just kept (main.rs's keep_lib — the page's saveLib, then collabChanged): a playlist edited together
    /// that was deleted is left; the others' own fields kept with them, and each one's copy sent a moment after the
    /// last change.
    pub fn collab_changed(&mut self) {
        let gone: Vec<String> = self.collab.meta.keys().filter(|id| self.lib.playlist(id).is_none()).cloned().collect();
        for id in gone {
            if let Some(m) = self.collab.meta.remove(&id) {
                self.collab_drop(&m.code);
            }
        }
        if self.collab.meta.is_empty() {
            return;
        }
        // (the kept library is words, made into values to be changed: only when it or their fields have changed)
        if !self.collab.put.as_ref().is_some_and(|(rev, meta)| *rev == self.store.rev("netherflow.library") && *meta == self.collab.meta) {
            let mut lib = std::sync::Arc::unwrap_or_clone(self.store.shared("netherflow.library"));
            for p in lib["playlists"].as_array_mut().into_iter().flatten() {
                if let Some(m) = p["id"].as_str().and_then(|id| self.collab.meta.get(id)) {
                    p["collab"] = json!(m.code);
                    p["ops"] = m.ops.iter().map(|(id, o)| (id.clone(), json!([num(o[0]), num(o[1])]))).collect::<Map<_, _>>().into();
                    p["nameAt"] = num(m.name_at);
                    p["nameSeen"] = m.name_seen.as_ref().map_or(Value::Null, |s| json!(s));
                }
            }
            self.store.set("netherflow.library", lib);
            self.collab.put = Some((self.store.rev("netherflow.library"), self.collab.meta.clone()));
        }
        let (t, c) = (self.t, &mut self.collab);
        for m in c.meta.values() {
            if let Some(l) = c.links.get_mut(&m.code) {
                l.push_at = Some(t + 0.7);
            }
        }
    }

    /// Each playlist edited together here, by its id: its code — what Sync everywhere's copy says of it (sync/merge.rs's
    /// view), so the other devices know it as the page's do.
    pub fn collab_codes(&self) -> HashMap<String, String> {
        self.collab.meta.iter().map(|(id, m)| (id.clone(), m.code.clone())).collect()
    }

    /// After Sync everywhere's copy is applied (sync.rs; the page's lsApply): a playlist stopped on another device, or
    /// under another code there, left here — this copy stays, an ordinary playlist, with the copy's songs; one edited
    /// together there joined here too — connected now (what the relay keeps taken in), this copy sent five seconds on,
    /// as the page's collabConnect, then collabSoon(5000).
    pub fn collab_synced(&mut self, m: &Value) {
        let (gone, joined) = synced(&self.lib.playlists, &mut self.collab.meta, m);
        for code in gone {
            self.collab_drop(&code);
        }
        for code in joined {
            self.collab.links.entry(code.clone()).or_insert_with(|| Link::new(&code)).after = Some(5.);
            self.collab_connect(&code, 0);
        }
    }

    pub fn collab_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Edit(id) if self.collab.meta.contains_key(&id) => self.collab_invite(&id),
            Act::Edit(id) => self.collab_share(&id),
            Act::Stop(id) => {
                let name = self.lib.playlist(&id).map_or(String::new(), |p| p.name.clone());
                if let Some(m) = self.collab.meta.remove(&id) {
                    self.collab_drop(&m.code);
                    self.keep_lib();
                    self.say(format!("{name}: no longer edited together here (your copy stays)"));
                }
            }
            Act::BlendAsk => self.collab_blend_ask(),
            Act::BlendName(name) => {
                self.collab.ask = None;
                if let Some(n) = name {
                    self.collab_blend(&n);
                }
            }
            Act::Press(a) => self.act(ctx, *a),
            Act::Rename(id, name) => {
                self.act(ctx, crate::Act::AskName(crate::Ask { title: "Rename playlist", action: "Save", value: name, song: None, rename: Some(id), fresh: false }));
                self.act(ctx, crate::Act::AskDone(true));
            }
        }
    }

    pub fn collab_msg(&mut self, m: Msg) {
        match m {
            Msg::Up(code, gen, r) => {
                let t = self.t;
                let Some(l) = self.collab.links.get_mut(&code).filter(|l| l.gen == gen) else {
                    if let Ok((c, ..)) = r {
                        c.close(); // (one let go meanwhile)
                    }
                    return;
                };
                l.connecting = false;
                let invite = std::mem::take(&mut l.invite);
                match r {
                    Ok((c, at, key)) => {
                        (l.conn, l.at, l.key, l.tries) = (Some(c), at, key, 0);
                        if let Some(after) = l.after.take() {
                            l.push_at = Some(t + after);
                        }
                        if let Some(id) = self.collab_list_of(&code).filter(|_| invite) {
                            self.collab_invite(&id);
                        }
                    }
                    Err(e) => {
                        l.after = None;
                        if self.collab.joining.as_ref().is_some_and(|j| j.0 == code) {
                            self.collab_join_failed(e == "offline");
                        } else if invite {
                            self.say("Couldn't connect: check your internet");
                        }
                    }
                }
            }
            // (the copy on a public relay up: this copy sent there too, a moment on; one there already, or the line let
            // go meanwhile: closed)
            Msg::Old(code, gen, c, at) => match self.collab.links.get_mut(&code).filter(|l| l.gen == gen && l.old.is_none()) {
                Some(l) => {
                    (l.old, l.sent, l.push_at) = (Some((c, gen, at)), String::new(), Some(self.t + 0.7));
                }
                None => c.close(),
            },
            Msg::Got(code, gen, s) => self.collab_got(&code, gen, s),
            Msg::Dropped(code, gen, true) => {
                if let Some(l) = self.collab.links.get_mut(&code).filter(|l| l.old.as_ref().is_some_and(|o| o.1 == gen)) {
                    l.old = None;
                }
            }
            // dropped: connected again soon, the wait growing only if it keeps happening (2, 4, 8… up to 30 s); a
            // try that fails is the last till the app starts again, as the page's
            Msg::Dropped(code, gen, false) => {
                let (t, has) = (self.t, self.collab_list_of(&code).is_some());
                let Some(l) = self.collab.links.get_mut(&code).filter(|l| l.gen == gen) else { return };
                (l.conn, l.sent) = (None, String::new());
                if has {
                    l.tries += 1;
                    (l.connect_at, l.after) = (Some(t + 2f64.powi(l.tries as i32).min(30.)), Some(0.7));
                }
            }
        }
    }

    /// Every frame: what's due — a copy sent, a connection made again, a join that found nothing — and a frame asked for
    /// when the next is.
    pub fn collab_tick(&mut self, ctx: &egui::Context) {
        if !self.about_agreed() {
            return; // (new terms not agreed to yet: nothing's sent; what's due goes once they are)
        }
        let t = self.t;
        if self.collab.joining.as_ref().is_some_and(|j| t >= j.1) {
            self.collab_join_next();
        }
        let mut due = Vec::new();
        for (code, l) in self.collab.links.iter_mut() {
            if l.push_at.is_some_and(|at| t >= at) {
                l.push_at = None;
                due.push((code.clone(), true));
            }
            if l.connect_at.is_some_and(|at| t >= at) {
                l.connect_at = None;
                due.push((code.clone(), false));
            }
        }
        for (code, push) in due {
            if push {
                self.collab_push(&code);
            } else {
                self.collab_connect(&code, 0);
            }
        }
        let next = self.collab.links.values().flat_map(|l| [l.push_at, l.connect_at]).chain([self.collab.joining.as_ref().map(|j| j.1)]).flatten().reduce(f64::min);
        if let Some(at) = next {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((at - t).max(0.01)));
        }
    }

    // a code's line to the relay, made off the screen's thread (its key too, the first time): the relays from `from` on
    // in an order the code picks, so every member tries the same first — all at once, the first in that order that
    // answers taken; what comes on it opened there, and told here. On ours, a copy on the first public relay that
    // answers too, where members still on an older NetherFlow are (ponytail: goes with the public relays)
    fn collab_connect(&mut self, code: &str, from: usize) {
        let l = self.collab.links.entry(code.to_string()).or_insert_with(|| Link::new(code));
        if l.conn.is_some() || l.connecting {
            return;
        }
        l.gen += 1;
        l.connecting = true;
        let (gen, code, topic, key, old, tx, ctx) = (l.gen, code.to_string(), l.topic.clone(), l.key.clone(), l.old.is_none(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let key = if key.is_empty() { seal_key(&code) } else { key };
            let list = relay::relays(code.chars().map(|c| c as u32).sum());
            let on = |old: bool| -> relay::On {
                let (k, c, tx, ctx) = (key.clone(), code.clone(), tx.clone(), ctx.clone());
                std::sync::Arc::new(move |ev| {
                    let m = match ev {
                        relay::Ev::Msg(b) => match unseal(&k, &b) {
                            Some(s) => Msg::Got(c.clone(), gen, s),
                            None => return, // (not one of ours, or broken)
                        },
                        relay::Ev::Dropped => Msg::Dropped(c.clone(), gen, old),
                    };
                    let _ = tx.send(crate::Msg::Collab(m));
                    ctx.request_repaint();
                })
            };
            let up = relay::first(&list, from, &topic, on(false));
            let ours = matches!(up, Ok((_, 0)));
            let _ = tx.send(crate::Msg::Collab(Msg::Up(code.clone(), gen, up.map(|(c, at)| (c, at, key.clone())))));
            ctx.request_repaint();
            if ours && old {
                if let Ok((c, at)) = relay::connect(&list, 1, &topic, on(true)) {
                    let _ = tx.send(crate::Msg::Collab(Msg::Old(code, gen, c, at)));
                    ctx.request_repaint();
                }
            }
        });
    }

    // a code's line closed and forgotten (its copy on a public relay too)
    fn collab_drop(&mut self, code: &str) {
        if let Some(c) = self.collab.links.remove(code).and_then(|l| l.conn) {
            c.close();
        }
    }

    // this copy sent to the relay, kept there (the page's collabPush): the changes noted, the order put back, and sent
    // only if the relay doesn't hold the same already
    fn collab_push(&mut self, code: &str) {
        let Some(id) = self.collab_list_of(code) else { return };
        if self.collab.links.get(code).is_none_or(|l| l.conn.is_none()) {
            return;
        }
        let now = crate::epoch_ms() as f64;
        let (Some(p), Some(m)) = (self.lib.playlists.iter_mut().find(|p| p.id == id), self.collab.meta.get_mut(&id)) else { return };
        note(p, m, now);
        let moved = order(p, m);
        let (s, name) = (snap(p, m, now), p.name.clone());
        if moved {
            self.keep_lib();
        }
        let sig = sig(&s).unwrap_or_default();
        let Some(l) = self.collab.links.get_mut(code) else { return };
        if sig == l.sent {
            return;
        }
        let bytes = seal(&l.key, &s);
        if bytes.len() > 240_000 {
            return self.say(format!("{name} is too big to edit together: up to about {MAX} songs"));
        }
        if let Some((o, ..)) = &l.old {
            o.keep(bytes.clone()); // (and on the public relay, for members still on an older NetherFlow)
        }
        if let Some(c) = &l.conn {
            c.keep(bytes);
        }
        (l.sent, l.pushed) = (sig, l.pushed + 1);
    }

    // a copy that came (the page's collabGot): into this one; and if this one has what that one hadn't, it's sent
    fn collab_got(&mut self, code: &str, gen: u32, s: Value) {
        if self.collab.links.get(code).is_none_or(|l| l.gen != gen && l.old.as_ref().is_none_or(|o| o.1 != gen)) {
            return; // (not from its line, nor its copy on a public relay)
        }
        let Some(id) = self.collab_list_of(code) else {
            if self.collab.joining.as_ref().is_some_and(|j| j.0 == code) {
                self.collab_joined(code, s); // (a join waiting for it: the playlist as the relay has it)
            }
            return;
        };
        let Some(sig) = sig(&s) else { return }; // (a copy the page couldn't read either: let go)
        let (now, t) = (crate::epoch_ms() as f64, self.t);
        if let Some(l) = self.collab.links.get_mut(code) {
            (l.sent, l.got, l.push_at) = (sig, l.got + 1, Some(t + 0.7));
        }
        let (Some(p), Some(m)) = (self.lib.playlists.iter_mut().find(|p| p.id == id), self.collab.meta.get_mut(&id)) else { return };
        note(p, m, now);
        if merge(p, m, &s, now) {
            self.keep_lib();
        }
    }

    // a playlist made one to edit together (the page's collabShare): its code, the relay, then the invite
    fn collab_share(&mut self, id: &str) {
        let Some(n) = self.lib.playlist(id).map(|p| p.tracks.len()) else { return };
        if n > MAX {
            return self.say(format!("Up to {MAX} songs can be edited together: this one has {n}"));
        }
        let mut m = Meta { code: pack::code(share::ABC, 16), ..Default::default() };
        if let Some(p) = self.lib.playlist(id) {
            note(p, &mut m, crate::epoch_ms() as f64);
        }
        let code = m.code.clone();
        self.collab.meta.insert(id.to_string(), m);
        self.keep_lib();
        // (sent at once, once it's up, and the invite shown — or said that the relay couldn't be reached)
        let l = self.collab.links.entry(code.clone()).or_insert_with(|| Link::new(&code));
        (l.after, l.invite) = (Some(0.), true);
        self.collab_connect(&code, 0);
    }

    // the invite: the share sheet with the playlist's link and its code (people/draw.rs, with the words for it)
    fn collab_invite(&mut self, id: &str) {
        let (Some(p), Some(m)) = (self.lib.playlist(id), self.collab.meta.get(id)) else { return };
        let link = format!("{}e.{}", share::SHARE_URL, m.code);
        let s = people::Sheet { name: p.name.clone(), modules: qr::qr(&link).unwrap_or_default(), link, n: p.tracks.len(), total: p.tracks.len(), ours: false, sure: 0., stopping: false, at: 0. };
        self.people_msg(people::Msg::Shared(s, None));
    }

    /// A playlist edited together's link opened — pasted in Search, scanned, given to the app (people.rs's
    /// people_open_shared; the page's collabJoin): the playlist as the relay has it, a few seconds, into the library;
    /// one that's there already, opened.
    pub fn collab_join(&mut self, code: &str) {
        let code = code.to_uppercase();
        if let Some(id) = self.collab_list_of(&code) {
            let ctx = self.ctx.clone();
            return self.act(&ctx, crate::Act::Open(crate::View::Playlist(id)));
        }
        if !self.about_agreed() {
            return self.say("Agree to the terms first, then open the link again"); // (nothing's asked of a relay before)
        }
        self.say("Joining the playlist…");
        // ponytail: one join at a time (another link opened meanwhile: that one's let go); the page waits on each
        if let Some((was, ..)) = self.collab.joining.take().filter(|j| j.0 != code) {
            self.collab_drop(&was);
        }
        self.collab.joining = Some((code.clone(), self.t + 7., 0));
        self.collab_connect(&code, 0);
    }

    // nothing on that relay in 7 s: the ones after it in turn (not the first that answers: the others — the page's
    // collabJoin), its line let go (its copy on a public relay kept listening); after the last, said so
    fn collab_join_next(&mut self) {
        let Some((code, _, from)) = self.collab.joining.clone() else { return };
        if from + 1 >= relay::ALL {
            return self.collab_join_failed(false);
        }
        if let Some(l) = self.collab.links.get_mut(&code) {
            if let Some(c) = l.conn.take() {
                c.close();
            }
            l.connecting = false;
        }
        self.collab.joining = Some((code.clone(), self.t + 7., from + 1));
        self.collab_connect(&code, from + 1);
    }

    fn collab_join_failed(&mut self, offline: bool) {
        if let Some((code, ..)) = self.collab.joining.take() {
            self.collab_drop(&code);
        }
        self.say(if offline { "You're offline: joining needs the internet" } else { "Not found: someone in it must open NetherFlow, then try again" });
    }

    fn collab_joined(&mut self, code: &str, s: Value) {
        self.collab.joining = None;
        let id = self.lib.new_playlist("Shared playlist", crate::epoch_ms());
        let mut m = Meta { code: code.to_string(), name_seen: Some("Shared playlist".into()), ..Default::default() };
        let Some(p) = self.lib.playlists.iter_mut().find(|p| p.id == id) else { return };
        merge(p, &mut m, &s, crate::epoch_ms() as f64);
        let said = format!("Joined {}: {}, edited together", p.name, crate::ui::many(p.tracks.len(), "song"));
        self.collab.meta.insert(id.clone(), m);
        if let Some(l) = self.collab.links.get_mut(code) {
            l.sent = sig(&s).unwrap_or_default();
        }
        self.keep_lib();
        self.say(said);
        let ctx = self.ctx.clone();
        self.act(&ctx, crate::Act::Open(crate::View::Playlist(id)));
    }

    // ---------- where the playlist's page and its card show it (pages.rs) ----------

    /// A playlist page's line over its name, edited together: after its length, "edited together", and "live" while
    /// it's connected.
    pub fn collab_sub(&self, v: &crate::View, sub: String) -> String {
        let crate::View::Playlist(id) = v else { return sub };
        match self.collab.meta.get(id) {
            Some(m) if self.collab.links.get(&m.code).is_some_and(|l| l.conn.is_some()) => format!("{sub} | edited together | live"),
            Some(_) => format!("{sub} | edited together"),
            None => sub,
        }
    }

    /// Its button: Edit together, or Invite once it's edited together.
    pub fn collab_btn(&self, id: &str) -> (String, crate::Act) {
        (if self.collab.meta.contains_key(id) { "Invite" } else { "Edit together" }.into(), crate::Act::Collab(Act::Edit(id.to_string())))
    }

    /// Its Stop editing together, while it is.
    pub fn collab_stop(&self, id: &str) -> Option<crate::Act> {
        self.collab.meta.contains_key(id).then(|| crate::Act::Collab(Act::Stop(id.to_string())))
    }

    /// A playlist's card: " · together" after its count while it's edited together.
    pub fn collab_card(&self, v: &crate::View) -> &'static str {
        if matches!(v, crate::View::Playlist(id) if self.collab.meta.contains_key(id)) {
            " | together"
        } else {
            ""
        }
    }

    // ---------- Mix with a friend ----------

    // what you love (the page's myTaste): the most played, then the liked songs — once each
    pub(crate) fn collab_taste(&self) -> Vec<Track> {
        let mut seen = HashSet::new();
        self.stats_for("all").songs.iter().map(|x| x.0.clone()).chain(self.lib.liked.iter().cloned()).filter(|t| !t.title.is_empty() && seen.insert(search::song_key(t))).collect()
    }

    /// Explore's Mix with a friend (the page's blendInvite): made from your taste — a few songs played and liked first
    /// — and your name asked for, so they know it's you.
    pub fn collab_blend_ask(&mut self) {
        if self.collab_taste().len() < 5 {
            return self.say("Play and like a few more songs first: the mix needs your taste");
        }
        self.collab.ask = Some((String::new(), true));
    }

    // the name given: your link — a share link of your 40 most played and liked, marked as a mix — and its sheet
    fn collab_blend(&mut self, name: &str) {
        let name = cut16(js_trim(name), 40);
        if name.is_empty() {
            return;
        }
        let tracks: Vec<Track> = self.collab_taste().into_iter().take(40).collect();
        let name = format!("Mix with {}", js_trim(&name));
        // (made as a playlist's share is: people.rs's people_share — a short link on the relay, or the long one)
        let store = search::country().to_string();
        let z = share::packed(&name, &store, &tracks, ",\"b\":1");
        let what = pack::sha256hex(&z)[..32].to_string();
        let k = &self.store.json("netherflow.shares")[&what];
        let had = k["id"].as_str().filter(|_| crate::epoch_ms() as f64 - k["at"].as_f64().unwrap_or(0.) < 300. * 864e5).map(|id| share::Made::link(id, k["key"].as_str().unwrap_or("")));
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let made = if had.is_some() { None } else { share::put_short(&z) };
            let link = had.or_else(|| made.as_ref().map(|m| share::Made::link(&m.id, &m.key))).unwrap_or_else(|| share::long_link(&z));
            let (n, code) = if link.len() > share::QR_MAX { share::fit_qr(&name, &store, &tracks, ",\"b\":1") } else { (tracks.len(), link.clone()) };
            let s = people::Sheet { modules: qr::qr(&code).unwrap_or_default(), name, link, n, total: tracks.len(), ours: false, sure: 0., stopping: false, at: 0. };
            let _ = tx.send(crate::Msg::People(people::Msg::Shared(s, made.map(|m| (what, m)))));
            ctx.request_repaint();
        });
    }

    /// A shared link read (people.rs's people_read): a friend's mix link becomes "Mix with <their name>" — their taste
    /// and yours (the page's blendWith; theirs that the catalogue no longer has left out after, as its fill leaves them).
    pub fn collab_blend_with(&mut self, r: share::Read, tracks: Vec<Track>) -> (share::Read, Vec<Track>) {
        if !r.blend || r.songs.is_empty() {
            return (r, tracks);
        }
        let theirs: Vec<(String, bool, Option<Track>)> = r
            .songs
            .iter()
            .map(|s| match s {
                share::Song::Apple(n) => (blend_key("", "", &n.to_string()), false, tracks.iter().find(|t| t.id == n.to_string()).cloned()),
                share::Song::Named { yt, title, artist, dur } => (blend_key(title, artist, "undefined"), !title.is_empty(), Some(if yt.is_empty() { share::pending(title, artist, *dur) } else { share::upload(yt, title, artist, *dur) })),
            })
            .collect();
        let mine: Vec<(String, Option<Track>)> = self.collab_taste().into_iter().take(60).map(|t| (blend_key(&t.title, &t.artist, &t.id), Some(t))).collect();
        let (name, out) = blend(&r.name, &theirs, &mine);
        let out: Vec<Track> = out.into_iter().flatten().collect();
        self.collab.mixed = format!("{name:?} {:?}", out.iter().map(|t| t.title.as_str()).collect::<Vec<_>>());
        (share::Read { name, ..r }, out)
    }

    /// Mix with a friend's name box (the page's askName: near the top, the screen dimmed behind it).
    pub fn collab_over(&mut self, ui: &mut egui::Ui, c: &Cx, acts: &mut Vec<crate::Act>) {
        let Some((mut value, fresh)) = self.collab.ask.take() else {
            c.ctx.data_mut(|d| d.remove::<f64>(egui::Id::unique("blend-at")));
            return;
        };
        let (ctx, th, w, h) = (c.ctx.clone(), c.th, c.w, c.h);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            acts.push(crate::Act::Collab(Act::BlendName(None)));
        }
        // (it fades in as the page's dialog does, .4 s, CSS's ease)
        let t = self.t;
        let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(egui::Id::unique("blend-at"), || t));
        let k = if !crate::cursor::motion() { 1. } else { crate::island::bez(crate::island::EASE, ((t - since) / 0.4).clamp(0., 1.) as f32) };
        let mut p = c.p.clone();
        p.multiply_opacity(k);
        // (the page's modal dialog: the keys are its field's, Tab goes round its own, back on what opened it when it closes)
        let ui = &mut self.kbd_modal(ui, "blend");
        p.rect_filled(c.s, 0., fade(th.bg, 0.82));
        ui.interact(c.s, egui::Id::unique("blend-behind"), Sense::CLICK | Sense::DRAG);
        // (560 wide at most, its 1 px border and 28 in from it)
        let bw = (w - 32.).min(560.);
        let fs = (0.06 * w).clamp(28., 40.);
        let r = Rect::from_min_size(pos2((w - bw) * 0.5, (0.08 * h).max(14.)), vec2(bw, 58. + 16.8 + 14. + 4. + 1.15 * fs + 9. + 4. + 22. + 38.8));
        if !crate::themes::look::frost(c, &p, r, 22., 1.) {
            shadow(&p, r, 22., 40., 120., 0.7);
            p.rect_filled(r, 22., th.bg);
            p.rect_stroke(r, 22., Stroke::new(1., th.hair()), StrokeKind::Inside);
        }
        let kick = lbl("Mix with a friend", th.a);
        kick.paint(&p, pos2(r.left() + 29., r.top() + 29. + 8.4), Align2::LEFT_CENTER);
        let field = Rect::from_min_size(pos2(r.left() + 29., r.top() + 29. + 16.8 + 14. + 4.), vec2(bw - 58., 1.15 * fs));
        let (at, font, ink, hint) = (field, egui::FontId::new(fs, egui::FontFamily::Name("serif-i".into())), th.ink, th.ink(0.3));
        p.hline(field.x_range(), field.bottom() + 8.5, Stroke::new(1., th.a));
        let id = egui::Id::unique("blend-name");
        if fresh {
            ctx.memory_mut(|m| m.request_focus(id)); // (just opened: the keys are its field's — asked before it's drawn, so a key typed the moment it opens isn't lost)
        }
        let typed = ui
            .scope(|ui| {
                ui.multiply_opacity(k);
                field_look(ui, &th);
                let edit = egui::TextEdit::singleline(&mut value).id(id).font(font.clone()).text_color(ink).char_limit(40).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).hint_text(egui::RichText::new("Your name (so they know it's you)").font(font).color(hint));
                ui.put(at, edit)
            })
            .inner;
        let entered = typed.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
        // its buttons, from the right: Make my link (never dimmed, as the page's: with no name it does nothing), Cancel
        let ok = lbl("Make my link", th.bg).w(500.);
        let okr = Rect::from_min_size(pos2(r.right() - 29. - ok.css_width(&p) - 40., r.bottom() - 29. - 38.8), vec2(ok.css_width(&p) + 40., 38.8));
        let has = !value.trim().is_empty();
        let cw = lbl("Cancel", th.ink).width(&p);
        let cancel = link(ui, &p, "blend-cancel", pos2(okr.left() - 24. - cw, okr.center().y), "Cancel", th.ink); // (made first: Tab goes to it, then the other, as the page's)
        let okh = ui::hit(ui, "blend-ok", okr, "Make my link");
        crate::pages::pill(&p, &th, okr, "Make my link");
        if cancel.clicked() {
            acts.push(crate::Act::Collab(Act::BlendName(None)));
        } else if (okh.clicked() || entered) && has {
            acts.push(crate::Act::Collab(Act::BlendName(Some(value.clone()))));
        }
        self.collab.ask = Some((value, false));
    }

    /// The tests' --do names of this part's: collab:edit (the open playlist's Edit together, or its Invite once it is),
    /// collab:stop (Stop editing together); collab:remove=<n> (its nth song taken out), collab:move=<from>-<to> (one
    /// moved, Edit order), collab:rename=<a name>; blend (Explore's Mix with a friend), blend:<your name> (typed, then
    /// Make my link).
    pub fn collab_named(&self, name: &str, arg: &str) -> Option<Act> {
        let (verb, val) = arg.split_once('=').unwrap_or((arg, ""));
        let open = || match &self.page {
            Some(crate::View::Playlist(id)) => Some(id.clone()),
            _ => None,
        };
        Some(match (name, verb) {
            ("collab", "edit") => Act::Edit(open()?),
            ("collab", "stop") => Act::Stop(open()?),
            ("collab", "remove") => {
                let id = open()?;
                let song = self.lib.playlist(&id)?.tracks.get(val.parse::<usize>().ok()?)?.id.clone();
                Act::Press(Box::new(crate::Act::RemoveFrom(id, song)))
            }
            ("collab", "move") => {
                let (a, b) = val.split_once('-')?;
                Act::Press(Box::new(crate::Act::MoveSong(open()?, a.parse().ok()?, b.parse().ok()?)))
            }
            ("collab", "rename") => Act::Rename(open()?, val.to_string()),
            ("blend", "") => Act::BlendAsk,
            ("blend", _) => Act::BlendName(Some(arg.to_string())),
            _ => return None,
        })
    }

    /// Its lines in the tests' log: each playlist edited together here (its name, code, connected or not, its songs in
    /// order, copies sent and taken); a join waiting; the last mix made.
    pub fn collab_log(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .lib
            .playlists
            .iter()
            .filter_map(|p| {
                let m = self.collab.meta.get(&p.id)?;
                let l = self.collab.links.get(&m.code);
                let live = if l.is_some_and(|l| l.conn.is_some()) { "live" } else { "off" };
                let old = l.and_then(|l| l.old.as_ref()).map_or("-".into(), |o| o.2.to_string());
                Some(format!("   collab {:?} {} {live} | songs {:?} | pushed {} | got {} | relay {} | old {old}", p.name, m.code, p.tracks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), l.map_or(0, |l| l.pushed), l.map_or(0, |l| l.got), l.map_or(0, |l| l.at)))
            })
            .collect();
        if out.is_empty() {
            out.push("   collab -".into());
        }
        if let Some((code, _, from)) = &self.collab.joining {
            out.push(format!("   collab joining {code} | from {from}"));
        }
        if let Some((v, _)) = &self.collab.ask {
            out.push(format!("   blend asking {v:?}"));
        }
        if !self.collab.mixed.is_empty() {
            out.push(format!("   mixed {}", self.collab.mixed));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "ABCDEFGHJKMNPQRS";

    fn t(id: &str, name: &str, artist: &str) -> Track {
        Track { id: id.into(), title: name.into(), artist: artist.into(), album: "Album".into(), dur: 200., ..Default::default() }
    }
    fn list(name: &str, tracks: Vec<Track>) -> Playlist {
        Playlist { id: "p".into(), name: name.into(), tracks, src: String::new() }
    }
    fn ids(p: &Playlist) -> Vec<&str> {
        p.tracks.iter().map(|t| t.id.as_str()).collect()
    }

    // a member's flood of removals of songs no copy ever had, copy after copy: kept to three playlists' worth of songs
    // known, no more (each would be sent on for 90 days, the copy past what the relay takes); a removal of a song here
    // still counts after it, and so does a new song
    #[test]
    fn a_removal_flood_is_capped() {
        let now = 1800000000000.;
        let mut p = list("Road songs", vec![t("1001", "Crystal Clear", "The Testers")]);
        let mut m = Meta { code: CODE.into(), ..Default::default() };
        note(&p, &mut m, now);
        for round in 0..3 {
            let i: Vec<Value> = (0..MAX * 3).map(|k| json!([{ "trackId": 10_000_000 + round * MAX * 3 + k }, 1, now])).collect();
            merge(&mut p, &mut m, &json!({ "v": 1, "n": "Road songs", "na": 0, "i": i }), now);
        }
        assert_eq!(m.ops.len(), MAX * 3, "three copies of 7,500 removals: 7,500 kept in all, not 22,501");
        let s = json!({ "v": 1, "n": "Road songs", "na": 0, "i": [[{ "trackId": 1001 }, 1, now + 5.], [{ "trackId": 1002, "trackName": "Clear Water" }, now + 6., 0]] });
        assert!(merge(&mut p, &mut m, &s, now + 10.));
        assert_eq!(ids(&p), ["1002"]);
    }
    fn ops(m: &Meta) -> BTreeMap<String, [f64; 2]> {
        m.ops.clone()
    }
    fn ops_of(page: &str) -> BTreeMap<String, [f64; 2]> {
        serde_json::from_str(page).unwrap()
    }

    // the page's own keys and seal for a known code (worked out with node from index.html's collabKeys and collabSeal)
    #[test]
    fn sealed_as_the_page_seals() {
        assert_eq!(pack::hex(&seal_key(CODE)), "a8f87d4b940df88488b9ac9dc984e67af495fb828490d4dd9b0d995399bd48e9");
        assert_eq!(topic_of(CODE), "nf1/l4dd30cc280f445b2f0332d927cac19d5");
        let page = "378c2e92c3d7c6fa0b1c0724c3a462d1138dcf2f02d5bfd717b501451a2f7fa5e02f433c83008add78bc0ed13d2e079b1ef7e303de9e2191f8c26bf86b186d87840809e8c4cc59715d1917d579ccf2da225263d68c6e7d6004ccc524f574ba18c59ef09d49c72f763182f13d74f462a35bc8ad46bee85ecf345de69c00473917f13a1e18f16aa0352bc8b08ebab7fc1eadc3c8913f04fe3d4dc17af31614c46b3b0a2046686ecd";
        let bytes: Vec<u8> = (0..page.len()).step_by(2).map(|i| u8::from_str_radix(&page[i..i + 2], 16).unwrap()).collect();
        let want: Value = serde_json::from_str(r#"{"v":1,"n":"Road songs","na":1800000000000,"i":[[{"trackId":1001,"trackName":"Crystal Clear","artistName":"The Testers","kind":"song"},1800000000000,0],[{"trackId":"yt:dQw4w9WgXcQ"},1800000000001,1800000000500]]}"#).unwrap();
        let key = seal_key(CODE);
        assert_eq!(unseal(&key, &bytes).unwrap(), want, "the page's sealed copy opens here");
        let ours = seal(&key, &want);
        assert_eq!(unseal(&key, &ours).unwrap(), want);
        // (and the page opens ours: scratch vectors.js, given this — checked by hand)
        eprintln!("SEALED_HERE {}", pack::hex(&ours));
        assert!(unseal(&seal_key("ABCDEFGHJKMNPQRT"), &bytes).is_none(), "another code's key opens nothing");
    }

    // two copies edited at once, merged both ways: every step as the page's own functions gave it (node, its clock held)
    #[test]
    fn merged_as_the_page_merges() {
        let (t1, t2, t3, t4, t5) = (t("1001", "Crystal Clear", "The Testers"), t("yt:AAAAAAAAAAA", "Glass", "Neon"), t("q:abc12", "Pending one", "Somebody"), t("1004", "Tide and Tether", "The Testers"), t("1005", "Clear Water", "The Testers"));
        let mut a = list("Road songs", vec![t1, t2, t3]);
        let mut ma = Meta { code: CODE.into(), ..Default::default() };
        note(&a, &mut ma, 1800000000000.);
        let s0 = snap(&a, &ma, 1800000000000.);
        assert_eq!(sig(&s0).unwrap(), r#"["Road songs",1800000000000,[["1001",1800000000000,0],["q:abc12",1800000000002,0],["yt:AAAAAAAAAAA",1800000000001,0]]]"#);
        assert_eq!(ops(&ma), ops_of(r#"{"1001":[1800000000000,0],"yt:AAAAAAAAAAA":[1800000000001,0],"q:abc12":[1800000000002,0]}"#));
        assert_eq!(s0["i"][0][0], json!({ "trackId": 1001, "trackName": "Crystal Clear", "artistName": "The Testers", "collectionName": "Album", "trackTimeMillis": 200000 }));
        // (one joins, from the page's own copy)
        let page_s0: Value = serde_json::from_str(r#"{"v":1,"n":"Road songs","na":1800000000000,"i":[[{"trackId":1001,"trackName":"Crystal Clear","artistName":"The Testers","collectionName":"Album","trackTimeMillis":200000,"kind":"song"},1800000000000,0],[{"trackId":"q:abc12","trackName":"Pending one","artistName":"Somebody","collectionName":"Album","trackTimeMillis":200000,"kind":"song"},1800000000002,0],[{"trackId":"yt:AAAAAAAAAAA","trackName":"Glass","artistName":"Neon","collectionName":"Album","trackTimeMillis":200000,"kind":"song"},1800000000001,0]]}"#).unwrap();
        let mut b = list("Shared playlist", vec![]);
        let mut mb = Meta { code: CODE.into(), name_seen: Some("Shared playlist".into()), ..Default::default() };
        assert!(merge(&mut b, &mut mb, &page_s0, 1800000000100.));
        assert_eq!((b.name.as_str(), mb.name_at, ids(&b)), ("Road songs", 1800000000000., vec!["1001", "yt:AAAAAAAAAAA", "q:abc12"]));
        assert_eq!(sig(&snap(&b, &mb, 1800000000100.)), sig(&s0));
        assert_eq!(b.tracks[0].title, "Crystal Clear");
        // both edit: one takes Glass out and adds a song; the other adds one and renames it
        a.tracks.retain(|x| x.id != "yt:AAAAAAAAAAA");
        a.tracks.push(t4);
        note(&a, &mut ma, 1800000001000.);
        assert!(!order(&mut a, &ma));
        b.tracks.push(t5);
        b.name = "Road trip".into();
        note(&b, &mut mb, 1800000002000.);
        assert!(!order(&mut b, &mb));
        assert_eq!(ids(&a), ["1001", "q:abc12", "1004"]);
        assert_eq!(ops(&ma), ops_of(r#"{"1001":[1800000000000,0],"1004":[1800000001000,0],"yt:AAAAAAAAAAA":[1800000000001,1800000001000],"q:abc12":[1800000000002,0]}"#));
        assert_eq!((b.name.as_str(), mb.name_at), ("Road trip", 1800000002000.));
        let (sa, sb) = (snap(&a, &ma, 1800000002000.), snap(&b, &mb, 1800000002000.));
        assert_eq!(sig(&sa).unwrap(), r#"["Road songs",1800000000000,[["1001",1800000000000,0],["1004",1800000001000,0],["q:abc12",1800000000002,0],["yt:AAAAAAAAAAA",1800000000001,1800000001000]]]"#);
        assert_eq!(sig(&sb).unwrap(), r#"["Road trip",1800000002000,[["1001",1800000000000,0],["1005",1800000002000,0],["q:abc12",1800000000002,0],["yt:AAAAAAAAAAA",1800000000001,0]]]"#);
        // each takes the other's: the same playlist on both
        note(&a, &mut ma, 1800000003000.);
        assert!(merge(&mut a, &mut ma, &sb, 1800000003000.));
        note(&b, &mut mb, 1800000003100.);
        assert!(merge(&mut b, &mut mb, &sa, 1800000003100.));
        let both = r#"["Road trip",1800000002000,[["1001",1800000000000,0],["1004",1800000001000,0],["1005",1800000002000,0],["q:abc12",1800000000002,0],["yt:AAAAAAAAAAA",1800000000001,1800000001000]]]"#;
        assert_eq!(sig(&snap(&a, &ma, 1800000003100.)).unwrap(), both);
        assert_eq!(sig(&snap(&b, &mb, 1800000003100.)).unwrap(), both);
        assert_eq!(ids(&a), ["1001", "q:abc12", "1004", "1005"]);
        assert_eq!(ids(&b), ids(&a));
        assert_eq!((a.name.as_str(), ma.name_at), ("Road trip", 1800000002000.));
        // one takes out the song the other added, and moves a song: its next send puts the order back
        a.tracks.retain(|x| x.id != "1005");
        note(&a, &mut ma, 1800000004000.);
        let last = a.tracks.pop().unwrap();
        a.tracks.insert(0, last);
        assert!(order(&mut a, &ma), "the order put back");
        note(&b, &mut mb, 1800000004500.);
        assert!(merge(&mut b, &mut mb, &snap(&a, &ma, 1800000004500.), 1800000004500.));
        assert_eq!(ids(&a), ["1001", "q:abc12", "1004"]);
        assert_eq!(ids(&b), ids(&a));
        assert_eq!(ops(&mb), ops_of(r#"{"1001":[1800000000000,0],"1004":[1800000001000,0],"1005":[1800000002000,1800000004000],"q:abc12":[1800000000002,0],"yt:AAAAAAAAAAA":[1800000000001,1800000001000]}"#));
        // a copy taken again changes nothing
        assert!(!merge(&mut b, &mut mb, &snap(&a, &ma, 1800000004600.), 1800000004600.));
    }

    // what nobody may send: a bad id, a time from the far future, a song that isn't one, a picture from elsewhere, a
    // name too long; and the copies the page can't read at all
    #[test]
    fn what_another_copy_cannot_bring() {
        let odd: Value = serde_json::from_str(r#"{"v":1,"n":"  A name that is much too long to be a playlist name at all, really far too long for it, honestly  ","na":1800000004000,"i":[
            [{"trackId":"file:C:/x.mp3","trackName":"A file"},1,0],[{"trackId":1006,"trackName":"Far future"},1900000000000,0],[{"trackId":1007},5,0],
            [{"trackId":"1008","trackName":"Pictures","artworkUrl100":"https://evil.example.com/a.jpg","previewUrl":"https://audio-ssl.itunes.apple.com/p.m4a","ytId":"short"},7,0],[{"trackId":"q:zz9","trackName":"Gone"},3,4],
            [{"trackId":1009,"trackName":"Numbers as words"},"12","0"],"x",[5,1,0],[{"trackId":"yt:BBBBBBBBBBB","trackName":"Upload","kind":"episode","epUrl":"https://x"},8,0]]}"#).unwrap();
        assert_eq!(sig(&odd).unwrap(), r#"["  A name that is much too long to be a playlist name at all, really far too long for it, honestly  ",1800000004000,[["file:C:/x.mp3",1,0],["1006",1900000000000,0],["1007",5,0],["1008",7,0],["q:zz9",3,4],["1009","12","0"],["undefined",null,null],["undefined",1,0],["yt:BBBBBBBBBBB",8,0]]]"#);
        let mut c = list("Shared playlist", vec![]);
        let mut m = Meta { code: CODE.into(), name_seen: Some("Shared playlist".into()), ..Default::default() };
        assert!(merge(&mut c, &mut m, &odd, 1800000005000.));
        assert_eq!(c.name, "A name that is much too long to be a playlist name at all, really far too long f");
        assert_eq!(m.name_at, 1800000004000.);
        assert_eq!(ids(&c), ["1008", "yt:BBBBBBBBBBB", "1009"]);
        assert_eq!(ops(&m), ops_of(r#"{"1008":[7,0],"1009":[12,0],"q:zz9":[3,4],"yt:BBBBBBBBBBB":[8,0]}"#));
        assert_eq!(sig(&snap(&c, &m, 1800000005000.)).unwrap(), r#"["A name that is much too long to be a playlist name at all, really far too long f",1800000004000,[["1008",7,0],["1009",12,0],["yt:BBBBBBBBBBB",8,0]]]"#);
        // (each song as the page's collabTrack takes it)
        let page: Vec<Value> = serde_json::from_str(r#"[{"trackId":1008,"trackName":"Pictures","previewUrl":"https://audio-ssl.itunes.apple.com/p.m4a","kind":"song"},{"trackId":"yt:BBBBBBBBBBB","trackName":"Upload","kind":"song"},{"trackId":1009,"trackName":"Numbers as words","kind":"song"}]"#).unwrap();
        let taken: Vec<Value> = [3, 8, 5].iter().map(|i| take(&odd["i"][*i][0]).unwrap()).collect();
        assert_eq!(taken, page);
        assert!(take(&odd["i"][2][0]).is_none() && take(&odd["i"][0][0]).is_none(), "no name; not an id a song has");
        assert!(c.tracks[0].art.is_empty() && c.tracks[0].yt.is_empty() && c.tracks[1].ep.is_empty());
        assert!(take(&json!({ "trackId": 1, "trackName": "x", "artworkUrl100": "https://is1-ssl.mzstatic.com/image/a.jpg" })).unwrap()["artworkUrl100"].is_string());
        assert!(take(&json!({ "trackId": 1, "trackName": "x", "artworkUrl100": "https://mzstatic.com.evil.com/a.jpg" })).unwrap().get("artworkUrl100").is_none());
        // (what the page's collabSig throws on: a copy let go whole)
        let threw: Vec<bool> = [json!({ "i": [null] }), json!({ "i": [[null, 1, 0]] }), json!({ "i": [5] }), json!({ "i": [""] }), json!({ "i": "x" }), json!({ "i": [[{}]] }), json!({ "i": ["abc"] })].iter().map(|s| sig(s).is_none()).collect();
        assert_eq!(threw, [true, true, true, true, true, false, false]);
        assert!(!merge(&mut c, &mut m, &json!({ "v": 2, "i": [] }), 1800000005000.), "not the page's kind of copy");
        // (a song of this device's own stays in its copy, and isn't sent)
        let mut d = list("Mine", vec![t("1001", "Crystal Clear", "The Testers"), t("file:C:/Music/a.mp3", "A file", "Me")]);
        let mut md = Meta::default();
        note(&d, &mut md, 1000.);
        assert_eq!(snap(&d, &md, 1000.)["i"].as_array().unwrap().len(), 1);
        assert!(!merge(&mut d, &mut md, &json!({ "v": 1, "n": "Mine", "na": 1000, "i": [] }), 2000.));
        assert_eq!(ids(&d), ["1001", "file:C:/Music/a.mp3"]);
    }

    // a mix: the songs you both love first (by their names and first artists), then theirs and yours in turn — the
    // page's blendWith's own order for the same lists
    #[test]
    fn mixed_as_the_page_mixes() {
        let theirs: Vec<(String, bool, &str)> = [("", "", "1001"), ("Night Drive - Live", "Neon and Others", ""), ("Paper Moons (2020 Remaster)", "Lumen Vale feat. X", ""), ("Their own", "Them", ""), ("", "", "1002")]
            .iter()
            .map(|(n, a, apple)| (blend_key(n, a, apple), !n.is_empty(), if n.is_empty() { *apple } else { *n }))
            .collect();
        let mine: Vec<(String, &str)> = [("Crystal Clear", "The Testers"), ("Night Drive (Live)", "Neon & the 808s"), ("Paper Moons", "Lumen Vale, Somebody"), ("Harbour Lights", "Lumen Vale"), ("Glass Harbour", "The Testers")].iter().map(|(n, a)| (blend_key(n, a, ""), *n)).collect();
        let (name, out) = blend("Mix with Ana", &theirs, &mine);
        assert_eq!(name, "Mix with Ana");
        assert_eq!(out, ["Night Drive - Live", "Paper Moons (2020 Remaster)", "1001", "Crystal Clear", "Their own", "Harbour Lights", "1002", "Glass Harbour"]);
        assert_eq!(blend::<&str>("Blend with  Ben ", &[], &[]).0, "Mix with Ben");
        assert_eq!(blend::<&str>("Mix with", &[], &[]).0, "Mix with a friend");
        let many: Vec<(String, &str)> = (0..100).map(|i| (format!("k{i}"), "x")).collect();
        assert_eq!(blend("Mix with Ana", &[], &many).1.len(), 60);
    }
}
