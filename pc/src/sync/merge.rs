// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Sync's rules, as the page has them (index.html), on the page's own JSON, so a copy made here is one the page reads and
// the other way round. Sync everywhere's: the library as plain ids (lsView), stamped against the copy the last run left
// (lsStamp: each thing's latest change, [time, on]), two copies made one (lsMerge: the latest change of each thing wins,
// a tie the taking out; a deleted playlist stays deleted; what was taken out is forgotten after 120 days), the library
// made the copy (lsApply). The Wi-Fi swap's: each keeps all of both (syncMerge). And the sealing (lsKeys, lsSeal,
// syncKey, syncSeal), with people/pack.rs's tools.
use crate::artist::kept_key;
use crate::library::{track_from, track_json, Library};
use crate::model::Track;
use crate::people::pack;
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// Sync everywhere's letters (the page's LIB_ABC: no I, L, O, 0 or 1, never misread).
pub const LIB_ABC: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

/// A library code by the key made from it, the copy's id at the relay, and the token that may replace or delete it
/// (the relay keeps only its hash) — the page's lsKeys.
pub struct Keys {
    pub code: String,
    pub key: Vec<u8>,
    pub id: String,
    pub write: String,
}

pub fn lib_keys(code: &str) -> Keys {
    Keys { code: code.into(), key: pack::stretch(code, "netherflow-library-1", 200_000, 32), id: pack::sha256hex(format!("nf-library-id:{code}").as_bytes())[..32].into(), write: pack::sha256hex(format!("nf-library-write:{code}").as_bytes()) }
}

/// The swap's key: a million rounds (the swap goes over plain HTTP: a code tried against a recording takes a GPU years).
pub fn swap_key(code: &str) -> Vec<u8> {
    pack::stretch(code, "netherflow-sync-2", 1_000_000, 32)
}

/// A library's copy sealed (lsSeal): packed (deflate-raw), then AES-GCM.
pub fn lib_seal(key: &[u8], m: &Value) -> Vec<u8> {
    pack::seal(key, &pack::deflate(m.to_string().as_bytes()))
}

/// … and opened (lsOpen). None: not this code's, or broken — or it would unpack past 16 MB (anyone with the code can
/// write a copy; a library's unpacks to four or five times its size: 16 MB is about 30,000 songs).
// ponytail: the relay keeps up to 4 MB, so a copy near that could unpack past 16 MB — sync then says it's unreadable,
// nothing lost; 32 MB if a library that big shows up
pub fn lib_open(key: &[u8], b: &[u8]) -> Option<Value> {
    serde_json::from_slice(&pack::inflate(&pack::open(key, b)?, 16 << 20)?).ok()
}

/// What the swap sends (syncSeal): AES-GCM, in base64.
pub fn swap_seal(key: &[u8], x: &Value) -> String {
    pack::b64(&pack::seal(key, x.to_string().as_bytes()))
}

/// … and opens (syncUnseal). None: sealed with another code.
pub fn swap_open(key: &[u8], b64: &str) -> Option<Value> {
    serde_json::from_slice(&pack::open(key, &pack::unb64(b64)?)?).ok()
}

/// A typed library code as the page reads one (lsRead): its capitals, letters and numbers only — 16, all of its letters.
pub fn lib_read(s: &str) -> Option<String> {
    let c: String = s.to_uppercase().chars().filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).collect();
    (c.len() == 16 && c.chars().all(|x| LIB_ABC.contains(x))).then_some(c)
}

/// A code shown in groups (lsShow: ABCD-EFGH-…; the swap's: 123 456 …).
pub fn groups(code: &str, n: usize, by: &str) -> String {
    code.as_bytes().chunks(n).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(by)
}

/// How long ago, as the page says it (lsAgo).
pub fn ago(ms: f64) -> String {
    let m = (ms / 6e4).round();
    if m < 1. {
        "just now".into()
    } else if m < 60. {
        format!("{m} min ago")
    } else if m < 1440. {
        format!("{} h ago", (m / 60.).round())
    } else {
        crate::ui::many((m / 1440.).round() as usize, "day") + " ago"
    }
}

/// The swap's words when it's done (syncSaid).
pub fn said(name: &str, (liked, lists): (usize, usize)) -> String {
    let n = |k: usize, one: &str| format!("{k} {one}{}", if k > 1 { "s" } else { "" });
    let what: Vec<String> = [(liked, "liked song"), (lists, "playlist")].into_iter().filter(|x| x.0 > 0).map(|x| n(x.0, x.1)).collect();
    format!("Synced with {name}: {}", if what.is_empty() { "all up to date".into() } else { what.join(" and ") + " new here" })
}

/// Your stats with nothing in them yet (stats.rs's shape, the page's freshStats).
pub fn fresh_stats() -> Value {
    json!({ "d": {}, "h": vec![0; 24], "songs": {}, "artists": {}, "genres": {} })
}

/// Other devices' stats put in what's kept ('netherflow.stats': { mine, others }), each under its own id.
pub fn stats_with(st: &mut Value, others: Vec<(String, Value)>) {
    if !st["mine"].is_object() {
        *st = json!({ "mine": fresh_stats(), "others": st["others"] }); // (stats.rs starts afresh without a mine)
    }
    if !st["others"].is_object() {
        st["others"] = json!({});
    }
    for (dev, s) in others {
        st["others"][dev] = s;
    }
}

fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}

// (a thing's change: [time, on] — on, or taken out)
fn on(e: &Value) -> bool {
    n(&e[1]) != 0.
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(x) => x.as_f64() != Some(0.),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// A song's id as the page's keys have it (String(trackId)).
pub fn id_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// Another device's song (the copy at the relay, a phone's in the swap, another device's stats): as track_from reads it,
/// but never a song file's — no place of that device's (src), no `file:` song (its id is that place) — its picture and
/// preview only from the catalogue's and YouTube's own hosts (an episode's picture from its show's: any https address on
/// the internet, not this computer's or its network's), its upload only an upload's id. Anyone with the code can write a copy: a place
/// in one (\\a-computer\share\a.mp3) would be opened just by drawing its row, and Windows would sign in to that computer.
pub fn theirs(v: &Value) -> Option<Track> {
    use crate::collab::{from_host, ART_HOSTS, PREVIEW_HOSTS};
    let mut t = track_from(v).filter(|t| !t.id.starts_with("file:"))?;
    t.src.clear();
    if !(from_host(&t.art, &ART_HOSTS) || (!t.ep.is_empty() && t.art.starts_with("https://") && crate::shows::outside(&t.art))) {
        t.art.clear();
    }
    if !from_host(&t.preview, &PREVIEW_HOSTS) {
        t.preview.clear();
    }
    if !(t.yt.len() == 11 && t.yt.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')) {
        t.yt.clear();
    }
    Some(t)
}

// a song's JSON without its file's place (what's sent: the place stays on this device)
fn no_src(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.remove("src");
    }
    v
}

/// A device's play stats as they're sent (view, swap_out): as view leaves song files out, a song file's left out (its
/// id is its place), and no song's src. What's kept here is unchanged (stats.rs keeps the place, to play from it).
pub fn stats_out(s: &Value) -> Value {
    let mut s = s.clone();
    if let Some(o) = s.get_mut("songs").and_then(Value::as_object_mut) {
        o.retain(|_, x| !id_str(&x["t"]["trackId"]).starts_with("file:"));
        for t in o.values_mut().filter_map(|x| x.get_mut("t")) {
            *t = no_src(t.take());
        }
    }
    s
}

/// A song as the page keeps one: this app's fields (but a song file's place: no other device can use it, and it's
/// nobody else's business), its id a number where the page's is one (a catalogue song's).
pub fn song_json(t: &Track) -> Value {
    let mut v = no_src(track_json(t));
    if let Ok(k) = t.id.parse::<u64>() {
        if k.to_string() == t.id && k < 1 << 53 {
            v["trackId"] = json!(k);
        }
    }
    v
}

/// The same whatever order its keys were made in (lsCanon): serde_json's objects keep their keys sorted.
pub fn canon(v: &Value) -> String {
    v.to_string()
}

/// An object's keys in the order the page's Object.keys gives them: those that are array indices first, by number, then
/// the rest in the order they were put in — for the copies here, made from sorted ones (lsIds), sorted.
fn js_keys(m: &Map<String, Value>) -> Vec<&String> {
    let index = |k: &str| (k == "0" || (!k.starts_with('0') && k.len() <= 10 && k.bytes().all(|b| b.is_ascii_digit()))).then(|| k.parse::<u64>().ok()).flatten().filter(|x| *x < u32::MAX as u64);
    let (mut out, rest): (Vec<&String>, Vec<&String>) = m.keys().partition(|k| index(k).is_some());
    out.sort_by_key(|k| index(k));
    out.extend(rest);
    out
}

// the keys of some objects, once each, sorted (lsIds)
fn ids(os: &[&Value]) -> Vec<String> {
    let mut v: Vec<String> = os.iter().filter_map(|o| o.as_object()).flat_map(|o| o.keys().cloned()).collect();
    v.sort();
    v.dedup();
    v
}

/// The latest change of a thing (lsLww): the later; at the same time, the taking out.
fn lww<'a>(a: Option<&'a Value>, b: Option<&'a Value>) -> Option<&'a Value> {
    match (a, b) {
        (None, b) => b,
        (a, None) => a,
        (Some(a), Some(b)) => Some(if n(&a[0]) != n(&b[0]) {
            if n(&a[0]) > n(&b[0]) { a } else { b }
        } else if n(&a[1]) <= n(&b[1]) {
            a
        } else {
            b
        }),
    }
}

/// A playlist's songs in order (lsOrder): its last order (those still in it), then any added elsewhere since, as they
/// were added.
pub fn order(e: &Value) -> Vec<String> {
    let t = &e["t"];
    let is_on = |id: &str| t.get(id).is_some_and(|x| n(&x[1]) == 1.);
    let o: Vec<String> = arr(&e["o"][0]).iter().map(id_str).collect();
    let in_o: HashSet<&str> = o.iter().map(String::as_str).collect();
    let mut out: Vec<String> = o.iter().filter(|id| is_on(id)).cloned().collect();
    if let Some(tm) = t.as_object() {
        let mut more: Vec<&String> = js_keys(tm).into_iter().filter(|id| is_on(id) && !in_o.contains(id.as_str())).collect();
        more.sort_by(|a, b| n(&tm[*a][0]).partial_cmp(&n(&tm[*b][0])).unwrap_or(Ordering::Equal));
        out.extend(more.into_iter().cloned());
    }
    out
}

/// The library here as the page's lsView has it: plain ids, its songs by id beside them — a song as the copy last had it
/// where it has it (the page's own, every field kept), else as this app keeps one. What this app doesn't keep — a
/// playlist's source and the songs it has seen — as the copy last had it. `stats`: this device's own (stats.rs's mine).
/// `cols`: each playlist edited together here, its code (collab.rs) — one that isn't, none (stopped here: told).
/// This device's own songs (own) aren't in it.
pub fn view(lib: &Library, base: &Value, stats: &Value, cols: &HashMap<String, String>) -> Value {
    let mut songs = Map::new();
    let mut id = |t: &Track| {
        if !songs.contains_key(&t.id) {
            songs.insert(t.id.clone(), base["songs"].get(&t.id).cloned().map_or_else(|| song_json(t), no_src));
        }
        Value::String(t.id.clone())
    };
    let liked: Vec<Value> = lib.liked.iter().filter(|t| !own(t)).map(&mut id).collect();
    let lists: Vec<Value> = lib
        .playlists
        .iter()
        .map(|p| {
            let b = &base["lists"][&p.id];
            let col = cols.get(&p.id).map_or("", String::as_str);
            // (edited together: its songs go by its own topic, not here)
            let ids: Vec<Value> = if col.is_empty() { p.tracks.iter().filter(|t| !own(t)).map(&mut id).collect() } else { Vec::new() };
            json!({ "id": p.id, "name": p.name, "src": b["src"].as_str().unwrap_or(""), "seen": b["seen"].as_array().cloned().unwrap_or_default(), "col": col, "ids": ids })
        })
        .collect();
    let had: HashMap<String, &Value> = arr(&base["hist"][1]["tracks"]).iter().map(|t| (id_str(&t["trackId"]), t)).collect();
    let tracks: Vec<Value> = lib.recent.iter().filter(|t| !own(t)).map(|t| had.get(&t.id).map_or_else(|| song_json(t), |v| no_src((*v).clone()))).collect();
    json!({ "songs": songs, "liked": liked, "albums": lib.albums, "lists": lists, "hist": { "tracks": tracks, "lists": lib.lists }, "stats": stats_out(stats) })
}

/// A song of this device's own — a song file's: never sent to another device (view, swap_out), where it couldn't be
/// played and where it's kept on this computer is nobody else's business. (collab.rs's own snap leaves them out too.)
pub fn own(t: &Track) -> bool {
    t.id.starts_with("file:")
}

/// This device's own songs, where each is (liked songs, each playlist's, played lately): the copy hasn't them, so they're
/// put back where they were once it's applied (own_back; sync.rs).
pub type Own = (Vec<(usize, Track)>, Vec<(String, Vec<(usize, Track)>)>, Vec<(usize, Track)>);

pub fn own_songs(lib: &Library) -> Own {
    let at = |l: &[Track]| l.iter().enumerate().filter(|(_, t)| own(t)).map(|(i, t)| (i, t.clone())).collect::<Vec<_>>();
    (at(&lib.liked), lib.playlists.iter().map(|p| (p.id.clone(), at(&p.tracks))).filter(|x| !x.1.is_empty()).collect(), at(&lib.recent))
}

pub fn own_back(lib: &mut Library, (liked, lists, recent): Own) {
    let back = |l: &mut Vec<Track>, o: Vec<(usize, Track)>| {
        for (i, t) in o {
            if !l.iter().any(|x| x.id == t.id) {
                l.insert(i.min(l.len()), t);
            }
        }
    };
    back(&mut lib.liked, liked);
    for (id, o) in lists {
        if let Some(p) = lib.playlists.iter_mut().find(|p| p.id == id) {
            back(&mut p.tracks, o);
        }
    }
    back(&mut lib.recent, recent);
    lib.recent.truncate(12);
}

/// The library here as the shared copy (lsStamp): each thing as the last run left it (its time kept) unless it changed
/// here since — then with now's time (taken out: a "taken out" with now's). `b`: that copy (null: none); `me`: this
/// device's id.
pub fn stamp(b: &Value, v: &Value, now: i64, me: &str) -> Value {
    let (bl, bp, ba) = (&b["liked"], &b["lists"], &b["albums"]);
    let mut liked = Map::new();
    // (liked here since: in the order shown)
    for (i, id) in arr(&v["liked"]).iter().enumerate() {
        let id = id_str(id);
        let e = bl.get(&id).filter(|e| on(e)).cloned().unwrap_or_else(|| json!([now - i as i64, 1]));
        liked.insert(id, e);
    }
    for (id, e) in bl.as_object().into_iter().flatten() {
        if !liked.contains_key(id) {
            liked.insert(id.clone(), if on(e) { json!([now, 0]) } else { e.clone() });
        }
    }
    let vl = arr(&v["lists"]);
    let mut lists = Map::new();
    for (i, p) in vl.iter().enumerate() {
        let pid = p["id"].as_str().unwrap_or("").to_string();
        let b = bp.get(&pid).filter(|b| !truthy(&b["del"]));
        let col = p["col"].as_str().unwrap_or("");
        let bt = b.and_then(|b| b["t"].as_object());
        let mut t = Map::new();
        if col.is_empty() {
            for id in arr(&p["ids"]) {
                let id = id_str(id);
                let e = bt.and_then(|bt| bt.get(&id)).filter(|e| on(e)).cloned().unwrap_or_else(|| json!([now, 1]));
                t.insert(id, e);
            }
            for (id, e) in bt.into_iter().flatten() {
                if !t.contains_key(id) {
                    t.insert(id.clone(), if on(e) { json!([now, 0]) } else { e.clone() });
                }
            }
        } else if let Some(bt) = bt {
            t = bt.clone(); // (edited together: its songs left as they were — its own topic carries them)
        }
        let c = b.map(|b| &b["c"]).filter(|c| truthy(c)).cloned().unwrap_or_else(|| json!(now - (vl.len() - i) as i64));
        let name = b.filter(|b| b["n"][0] == p["name"]).map_or_else(|| json!([p["name"], now]), |b| b["n"].clone());
        let cn = b.filter(|b| b["col"][0] == p["col"]).map_or_else(|| json!([p["col"], now]), |b| b["col"].clone());
        let ids: Vec<String> = arr(&p["ids"]).iter().map(id_str).collect();
        let o = if !col.is_empty() {
            b.map(|b| b["o"].clone()).filter(truthy).unwrap_or_else(|| json!([[], 0]))
        } else {
            match b {
                Some(b) if order(b) == ids => b["o"].clone(),
                _ => json!([p["ids"], now]),
            }
        };
        lists.insert(pid, json!({ "c": c, "n": name, "src": p["src"], "seen": p["seen"], "col": cn, "del": 0, "t": t, "o": o }));
    }
    // (deleted here)
    for (id, b) in bp.as_object().into_iter().flatten() {
        if !lists.contains_key(id) {
            let mut b = b.clone();
            if !truthy(&b["del"]) {
                b["del"] = json!(now);
                b["t"] = json!({});
            }
            lists.insert(id.clone(), b);
        }
    }
    let mut albums = Map::new();
    for (i, r) in arr(&v["albums"]).iter().enumerate() {
        let k = kept_key(r);
        let e = ba.get(&k).filter(|e| on(e)).cloned().unwrap_or_else(|| json!([now - i as i64, 1, r]));
        albums.insert(k, e);
    }
    for (k, e) in ba.as_object().into_iter().flatten() {
        if !albums.contains_key(k) {
            albums.insert(k.clone(), if on(e) { json!([now, 0, e[2]]) } else { e.clone() });
        }
    }
    // (a device with nothing played yet, just joined: nothing to say)
    let played = !arr(&v["hist"]["tracks"]).is_empty() || !arr(&v["hist"]["lists"]).is_empty();
    let hist = if !b["hist"].is_null() && canon(&b["hist"][1]) == canon(&v["hist"]) {
        b["hist"].clone()
    } else if played || !b["hist"].is_null() {
        json!([now, v["hist"]])
    } else {
        Value::Null
    };
    let mut stats = b["stats"].as_object().cloned().unwrap_or_default();
    let mine = b["stats"].get(me).filter(|e| canon(&e[1]) == canon(&v["stats"])).cloned().unwrap_or_else(|| json!([now, v["stats"]]));
    stats.insert(me.into(), mine);
    let mut s = json!({ "v": 1, "songs": v["songs"], "liked": liked, "lists": lists, "albums": albums, "stats": stats });
    if !hist.is_null() {
        s["hist"] = hist;
    }
    s
}

/// Two copies as one (lsMerge): the latest of each thing; a deleted playlist stays deleted; "taken out"s forgotten after
/// 120 days. History: the newer device's first, then the other's not in it — unless the newer was cleared: then cleared
/// everywhere. `r`: the relay's copy (null: none yet); `l`: this device's, stamped.
pub fn merge(r: &Value, l: &Value, now: i64) -> Value {
    let join = |a: &[Value], b: &[Value], key: &dyn Fn(&Value) -> String, max: usize| -> Vec<Value> {
        let had: HashSet<String> = a.iter().map(key).collect();
        a.iter().chain(b.iter().filter(|x| !had.contains(&key(x)))).take(max).cloned().collect()
    };
    let (hn, ho) = if n(&r["hist"][0]) >= n(&l["hist"][0]) { (&r["hist"], &l["hist"]) } else { (&l["hist"], &r["hist"]) };
    let hist = if hn.is_null() || ho.is_null() || arr(&hn[1]["tracks"]).is_empty() && arr(&hn[1]["lists"]).is_empty() {
        if hn.is_null() { ho.clone() } else { hn.clone() }
    } else {
        json!([hn[0], { "tracks": join(arr(&hn[1]["tracks"]), arr(&ho[1]["tracks"]), &|t: &Value| id_str(&t["trackId"]), 12), "lists": join(arr(&hn[1]["lists"]), arr(&ho[1]["lists"]), &kept_key, 10) }])
    };
    let old = (now - 120 * 86_400_000) as f64;
    let live = |e: &Value| on(e) || n(&e[0]) > old;
    let (mut liked, mut albums, mut stats, mut lists) = (Map::new(), Map::new(), Map::new(), Map::new());
    for k in ids(&[&r["liked"], &l["liked"]]) {
        if let Some(e) = lww(r["liked"].get(&k), l["liked"].get(&k)).filter(|e| live(e)) {
            liked.insert(k, e.clone());
        }
    }
    for k in ids(&[&r["albums"], &l["albums"]]) {
        if let Some(e) = lww(r["albums"].get(&k), l["albums"].get(&k)).filter(|e| live(e)) {
            albums.insert(k, e.clone());
        }
    }
    for k in ids(&[&r["stats"], &l["stats"]]) {
        if let Some(e) = lww(r["stats"].get(&k), l["stats"].get(&k)) {
            stats.insert(k, e.clone());
        }
    }
    for k in ids(&[&r["lists"], &l["lists"]]) {
        let Some(a) = r["lists"].get(&k).or_else(|| l["lists"].get(&k)) else { continue };
        let b = l["lists"].get(&k).unwrap_or(a);
        let del = if n(&a["del"]) >= n(&b["del"]) { &a["del"] } else { &b["del"] };
        if n(del) != 0. && n(del) < old {
            continue;
        }
        let mut t = Map::new();
        if n(del) == 0. {
            for id in ids(&[&a["t"], &b["t"]]) {
                if let Some(e) = lww(a["t"].get(&id), b["t"].get(&id)).filter(|e| live(e)) {
                    t.insert(id, e.clone());
                }
            }
        }
        let mut seen: Vec<Value> = Vec::new();
        for x in arr(&a["seen"]).iter().chain(arr(&b["seen"])) {
            if !seen.contains(x) {
                seen.push(x.clone());
            }
        }
        let pick = |k: &str| if n(&a[k][1]) >= n(&b[k][1]) { a[k].clone() } else { b[k].clone() };
        let c = if n(&a["c"]) <= n(&b["c"]) { &a["c"] } else { &b["c"] };
        let src = if truthy(&b["src"]) { &b["src"] } else { &a["src"] };
        let o = if n(del) != 0. { json!([[], 0]) } else { pick("o") };
        lists.insert(k, json!({ "c": c, "n": pick("n"), "src": src, "seen": seen, "col": pick("col"), "del": del, "t": t, "o": o }));
    }
    let mut songs = Map::new();
    let wanted = liked.iter().filter(|(_, e)| on(e)).map(|(id, _)| id).chain(lists.values().flat_map(|x| x["t"].as_object().into_iter().flatten().filter(|(_, e)| on(e)).map(|(id, _)| id)));
    for id in wanted {
        if !songs.contains_key(id) {
            if let Some(s) = l["songs"].get(id).or_else(|| r["songs"].get(id)) {
                songs.insert(id.clone(), s.clone());
            }
        }
    }
    let mut m = json!({ "v": 1, "songs": songs, "liked": liked, "lists": lists, "albums": albums, "stats": stats });
    if !hist.is_null() {
        m["hist"] = hist;
    }
    m
}

/// What a copy holds that this device shows (lsRun's seen): to tell whether the other devices brought anything new.
pub fn seen(x: &Value, me: &str) -> String {
    let others: Vec<Value> = x["stats"].as_object().map(|o| js_keys(o).into_iter().filter(|d| *d != me).map(|d| json!([d, o[d]])).collect()).unwrap_or_default();
    canon(&json!([x["liked"], x["lists"], x["albums"], x["hist"], others]))
}

/// The heavy part of a copy (liked songs, playlists, albums: sent as soon as they change) and the light (history and
/// stats: with a change of the rest, or once an hour).
pub fn heavy(x: &Value) -> String {
    canon(&json!([x["liked"], x["lists"], x["albums"]]))
}

pub fn light(x: &Value) -> String {
    canon(&json!([x["hist"], x["stats"]]))
}

/// The library made the copy (lsApply): the songs already here kept as they are, the rest from the copy — but a playlist
/// the copy has edited together (here, or joined here now: collab.rs's synced), its songs and name as they are here
/// (one new here: its name, no songs yet), its own topic carries them. What it gives back: the other devices' stats,
/// each under its own id, for Your stats to add up.
pub fn apply(lib: &mut Library, m: &Value, me: &str) -> Vec<(String, Value)> {
    let mut have: HashMap<String, Track> = HashMap::new();
    for t in lib.recent.iter().chain(&lib.liked).chain(lib.playlists.iter().flat_map(|p| p.tracks.iter())) {
        have.insert(t.id.clone(), t.clone());
    }
    let song = |id: &String| have.get(id).cloned().or_else(|| theirs(&m["songs"][id]));
    // (those on, the latest first: a tie, as the page's sort leaves it)
    let on_list = |o: &Value| -> Vec<(String, Value)> {
        let Some(o) = o.as_object() else { return Vec::new() };
        let mut v: Vec<(String, Value)> = js_keys(o).into_iter().filter(|k| on(&o[*k])).map(|k| (k.clone(), o[k].clone())).collect();
        v.sort_by(|x, y| n(&y.1[0]).partial_cmp(&n(&x.1[0])).unwrap_or(Ordering::Equal));
        v
    };
    lib.liked = on_list(&m["liked"]).iter().filter_map(|(id, _)| song(id)).collect();
    let mut lists: Vec<(&String, &Value)> = m["lists"].as_object().map(|o| js_keys(o).into_iter().map(|k| (k, &o[k])).filter(|(_, e)| !truthy(&e["del"])).collect()).unwrap_or_default();
    lists.sort_by(|x, y| n(&x.1["c"]).partial_cmp(&n(&y.1["c"])).unwrap_or(Ordering::Equal));
    let mut old = std::mem::take(&mut lib.playlists);
    for (id, e) in lists {
        match old.iter().position(|p| p.id == *id) {
            Some(i) => lib.playlists.push(old.remove(i)),
            None => {
                lib.new_playlist("", 0);
                if let Some(p) = lib.playlists.last_mut() {
                    (p.id, p.name) = (id.clone(), e["n"][0].as_str().unwrap_or("").into());
                }
            }
        }
        if let Some(p) = lib.playlists.last_mut().filter(|_| e["col"][0].as_str().is_none_or(str::is_empty)) {
            p.name = e["n"][0].as_str().unwrap_or("").into();
            p.tracks = order(e).iter().filter_map(song).collect();
        }
    }
    lib.albums = on_list(&m["albums"]).into_iter().map(|(_, e)| e[2].clone()).collect();
    if !m["hist"].is_null() {
        // (a song already here as it is here — a song file's with its place: theirs never takes one)
        lib.recent = arr(&m["hist"][1]["tracks"]).iter().filter_map(|t| have.get(&id_str(&t["trackId"])).cloned().or_else(|| theirs(t))).collect();
        lib.lists = arr(&m["hist"][1]["lists"]).to_vec();
    }
    m["stats"].as_object().into_iter().flatten().filter(|(dev, _)| *dev != me).map(|(dev, e)| (dev.clone(), e[1].clone())).collect()
}

/// What this device sends in the swap (syncExport): all of its library, its history, its stats under its own id.
pub fn swap_out(lib: &Library, stats: &Value, me: &str, name: &str) -> Value {
    let songs = |l: &[Track]| l.iter().filter(|t| !own(t)).map(song_json).collect::<Vec<_>>();
    let lists: Vec<Value> = lib.playlists.iter().map(|p| json!({ "id": p.id, "name": p.name, "tracks": songs(&p.tracks) })).collect();
    let mine = if stats["mine"].is_object() { stats_out(&stats["mine"]) } else { fresh_stats() };
    let others: Map<String, Value> = stats["others"].as_object().into_iter().flatten().map(|(d, s)| (d.clone(), stats_out(s))).collect();
    json!({ "v": 1, "dev": me, "name": name, "liked": songs(&lib.liked), "playlists": lists, "albums": lib.albums, "hist": songs(&lib.recent), "stats": { "dev": me, "mine": mine, "others": others } })
}

/// What came from the other device, added in (syncMerge): songs and playlists not here yet (and a playlist's new songs),
/// its history, and its stats under its own id (so they're counted once, however often it syncs). A sync never deletes.
/// How many liked songs and playlists were new here.
pub fn swap_in(lib: &mut Library, x: &Value, st: &mut Value, me: &str) -> (usize, usize) {
    let ok = |t: &&Value| t.is_object() && !t["trackId"].is_null() && t["trackName"].is_string();
    let had: HashSet<String> = lib.liked.iter().map(|t| t.id.clone()).collect();
    // (as many as an import can bring: big lists sync whole)
    let liked: Vec<Track> = arr(&x["liked"]).iter().filter(|t| ok(t) && !had.contains(&id_str(&t["trackId"]))).take(20000).filter_map(theirs).collect();
    let new_liked = liked.len();
    lib.liked.extend(liked);
    let mut lists = 0;
    for p in arr(&x["playlists"]).iter().take(2000) {
        let (Some(pid), Some(tr)) = (p["id"].as_str(), p["tracks"].as_array()) else { continue };
        let tracks: Vec<Track> = tr.iter().filter(ok).take(20000).filter_map(theirs).collect();
        match lib.playlists.iter().position(|q| q.id == pid) {
            None => {
                lib.new_playlist("", 0);
                if let Some(q) = lib.playlists.last_mut() {
                    q.id = pid.into();
                    q.name = p["name"].as_str().filter(|s| !s.is_empty()).unwrap_or("Playlist").chars().take(80).collect();
                    q.tracks = tracks;
                }
                lists += 1;
            }
            Some(i) => {
                let mine = &mut lib.playlists[i];
                let ids: HashSet<String> = mine.tracks.iter().map(|t| t.id.clone()).collect();
                let more: Vec<Track> = tracks.into_iter().filter(|t| !ids.contains(&t.id)).collect();
                if !more.is_empty() {
                    mine.tracks.extend(more);
                    lists += 1;
                }
            }
        }
    }
    // (an older NetherFlow sends none)
    let safe = |v: &Value| v.as_f64().is_some_and(|f| f.fract() == 0. && f.abs() <= 9_007_199_254_740_991.);
    let ok_album = |r: &&Value| r["title"].is_string() && if r["k"] == "album" { safe(&r["a"]["collectionId"]) } else { r["k"] == "yt" && r["key"].as_str().and_then(|k| k.strip_prefix("album:")).is_some_and(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')) };
    let saved: HashSet<String> = lib.albums.iter().map(kept_key).collect();
    let albums: Vec<Value> = arr(&x["albums"]).iter().filter(|r| ok_album(r) && !saved.contains(&kept_key(r))).take(2000).cloned().collect();
    lib.albums.extend(albums);
    let seen: HashSet<String> = lib.recent.iter().map(|t| t.id.clone()).collect();
    let more: Vec<Track> = arr(&x["hist"]).iter().filter(|t| ok(t) && !seen.contains(&id_str(&t["trackId"]))).filter_map(theirs).collect();
    lib.recent.extend(more);
    lib.recent.truncate(12);
    let s = &x["stats"];
    if let Some(dev) = s["dev"].as_str().filter(|d| *d != me && truthy(&s["mine"])) {
        let mut others = vec![(dev.to_string(), s["mine"].clone())];
        others.extend(s["others"].as_object().into_iter().flatten().filter(|(id, v)| *id != me && truthy(v)).map(|(id, v)| (id.clone(), v.clone())));
        stats_with(st, others);
    }
    (new_liked, lists)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collab::{self, Meta};

    const IV: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

    // (the page's own sealing, run in node with this code and these 12 bytes: vectors.mjs in the part's notes)
    #[test]
    fn sealed_as_the_page_seals() {
        let k = lib_keys("ABCDEFGHJKMNPQRS");
        assert_eq!(pack::hex(&k.key), "99d0ceed5025042d9da2207f169330d06df7b4a76a6c10eb8cb368e5a6a6f725");
        assert_eq!(k.id, "7f712a89b12ffde1114e6a9cf93267da");
        assert_eq!(k.write, "7162c44907d4d4815c65f059429972ad1e229f7589a5f248c49d85c7751fa077");
        let page = pack::unb64("AQIDBAUGBwgJCgsMoythy+nTFu9lH60uZlbjr3TSQCp57qgmMFFW972SfXuOU99tYBKopBF8Djmv3FvR8t6oCmjInfUOF/FE5eBKv7TnVFxjJzhSbGrc7uzg7KXnI/fimgwhzxCsg7K7XKJlFHGEthFIoxuRjg9iq07qyEoQgRZwfjXjOockBTA74eV4IsXuDdFyvg==").unwrap();
        let text = r#"{"v":1,"songs":{"1001":{"trackId":1001,"trackName":"Crystal Clear","artistName":"The Testers"}},"liked":{"1001":[1796000000000,1]},"lists":{},"albums":{},"stats":{}}"#;
        assert_eq!(lib_open(&k.key, &page), Some(serde_json::from_str::<Value>(text).unwrap()), "the page's sealed copy opens here");
        // (AES-GCM to the byte: the page's packed bytes sealed here with the same 12 bytes are the page's copy)
        let z = pack::unb64("RU27DsIwDPyV6mYP8QIiaycWpm6IwVALqqYgxQYJVfl3FFrELed7yDfjhcgEe9yvhjiDQ+DKnuUy7nvEatAiDzIpItr8NpfUtEklgyDZB/M17G7adGqu2VAKIQ2j9v/HR97uNuEH4tO3Yl63C0HS+Tmtt7ksdvkA").unwrap();
        assert_eq!(pack::seal_with(&k.key, &IV, &z), page);
        let m = json!({ "v": 1, "liked": { "x": [5, 1] }, "names": "Ünïcødé ✨" });
        assert_eq!(lib_open(&k.key, &lib_seal(&k.key, &m)), Some(m.clone()), "and what's sealed here opens");
        assert_eq!(lib_open(&lib_keys("ABCDEFGHJKMNPQRT").key, &page), None, "never with another code");
        // the swap: a million rounds, and the page's base64 to the letter
        let sk = swap_key("123456789012");
        assert_eq!(pack::hex(&sk), "ea265692f594c255318a52b1571db22d7e0274c72f4e6e7e76fa062baf22907a");
        let text = r#"{"liked":[{"trackId":1001,"trackName":"Crystal Clear"}],"name":"your phone","v":1}"#;
        let page = "AQIDBAUGBwgJCgsMHwf34Q0O0tlxDFI0bwjCcAuFFQOtI04VvWhYVlx1XGGMvV/OXn9wrwx0mZUwLQPI5Gnk1jXpQbD4weZMo0bM+rM5tZ/3n5cJeRCq3wBxfSjLhPzI+muSnp/HHO6C7JF+rmw=";
        assert_eq!(pack::b64(&pack::seal_with(&sk, &IV, text.as_bytes())), page);
        let x: Value = serde_json::from_str(text).unwrap();
        assert_eq!(x.to_string(), text, "a copy's keys are written sorted, as lsCanon compares them");
        assert_eq!(swap_open(&sk, page), Some(x.clone()));
        assert_eq!(swap_open(&sk, &swap_seal(&sk, &x)), Some(x));
        assert_eq!(swap_open(&swap_key("123456789013"), page), None);
        // the codes as the page reads and shows them
        assert_eq!(lib_read("abcd-efgh-jkmn-pqrs"), Some("ABCDEFGHJKMNPQRS".into()));
        assert_eq!((lib_read("ABCD-EFGH-JKMN-PQRI"), lib_read("ABCDEFGH")), (None, None), "an I is never one of its letters; 16 of them");
        assert_eq!((groups("ABCDEFGHJKMNPQRS", 4, "-"), groups("123456789012", 3, " ")), ("ABCD-EFGH-JKMN-PQRS".into(), "123 456 789 012".into()));
        assert_eq!([ago(20e3), ago(90e3), ago(150. * 6e4), ago(3. * 864e5), ago(864e5)], ["just now", "2 min ago", "3 h ago", "3 days ago", "1 day ago"]);
        assert_eq!((said("your phone", (1, 0)), said("Ana's phone", (3, 2)), said("x", (0, 0))), ("Synced with your phone: 1 liked song new here".into(), "Synced with Ana's phone: 3 liked songs and 2 playlists new here".into(), "Synced with x: all up to date".into()));
    }

    fn t(id: &str) -> Track {
        Track { id: id.into(), title: format!("Song {id}"), artist: "The Testers".into(), dur: 200., ..Default::default() }
    }

    // a device: its library, the copy its last run left, its id; its playlists edited together (collab.rs's)
    struct Dev {
        lib: Library,
        base: Value,
        me: &'static str,
        meta: HashMap<String, Meta>,
    }

    impl Dev {
        fn new(me: &'static str) -> Self {
            Self { lib: Library::default(), base: Value::Null, me, meta: HashMap::new() }
        }
        // a run, against the relay's copy: stamped, made one, the library made that, the result the relay's
        fn run(&mut self, relay: &mut Value, now: i64) {
            let cols = self.meta.iter().map(|(id, m)| (id.clone(), m.code.clone())).collect();
            let v = view(&self.lib, &self.base, &json!({ "plays": self.me }), &cols);
            let l = stamp(&self.base, &v, now, self.me);
            let m = merge(relay, &l, now);
            if seen(&m, self.me) != seen(&l, self.me) {
                apply(&mut self.lib, &m, self.me);
                collab::synced(&self.lib.playlists, &mut self.meta, &m); // (sync.rs's sync_apply)
            }
            (self.base, *relay) = (m.clone(), m);
        }
        // its playlists edited together, kept in step by their own topic (collab.rs's collab_got, then collab_push): the
        // copy kept there taken in, then this one kept there
        fn together(&mut self, topic: &mut HashMap<String, Value>, now: f64) {
            for p in self.lib.playlists.iter_mut() {
                let Some(m) = self.meta.get_mut(&p.id) else { continue };
                collab::note(p, m, now);
                if let Some(s) = topic.get(&m.code) {
                    collab::merge(p, m, s, now);
                }
                collab::order(p, m);
                topic.insert(m.code.clone(), collab::snap(p, m, now));
            }
        }
        fn cols(&self) -> Vec<&str> {
            self.meta.values().map(|m| m.code.as_str()).collect()
        }
        fn liked(&self) -> Vec<&str> {
            self.lib.liked.iter().map(|t| t.id.as_str()).collect()
        }
        fn lists(&self) -> Vec<String> {
            self.lib.playlists.iter().map(|p| format!("{}: {}", p.name, p.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>().join(" "))).collect()
        }
    }

    #[test]
    fn two_devices_kept_the_same() {
        let mut relay = Value::Null;
        let (mut a, mut b) = (Dev::new("pc"), Dev::new("phone"));
        // the computer: a like, a playlist of three; turned on
        a.lib.toggle_like(&t("1001"));
        let road = a.lib.new_playlist("Road songs", 1_000);
        a.lib.add(&road, &[t("1001"), t("yt:abc"), t("1003")]);
        a.run(&mut relay, 1_000_000);
        assert_eq!(relay["songs"]["1001"]["trackId"], 1001, "a catalogue song's id goes as the page's: a number");
        // the phone joins: all of it
        b.run(&mut relay, 2_000_000);
        assert_eq!((b.liked(), b.lists()), (vec!["1001"], vec!["Road songs: 1001 yt:abc 1003".to_string()]));
        // the phone: the playlist renamed, a song taken out of it, a new one made, another song liked
        b.lib.playlists[0].name = "Trip".into();
        b.lib.remove(&road, "yt:abc");
        let gym = b.lib.new_playlist("Gym", 3_000_000);
        b.lib.add(&gym, &[t("1004")]);
        b.lib.toggle_like(&t("1004"));
        b.run(&mut relay, 3_000_000);
        // the computer, meanwhile: its like taken back (later than anything the phone did to it)
        a.lib.toggle_like(&t("1001"));
        a.run(&mut relay, 3_500_000);
        assert_eq!((a.liked(), a.lists()), (vec!["1004"], vec!["Trip: 1001 1003".to_string(), "Gym: 1004".to_string()]));
        // the computer deletes Gym; the phone hears of it, and of the like taken back
        a.lib.playlists.retain(|p| p.id != gym);
        a.run(&mut relay, 4_000_000);
        b.run(&mut relay, 5_000_000);
        assert_eq!((b.liked(), b.lists()), (vec!["1004"], vec!["Trip: 1001 1003".to_string()]));
        assert_eq!(relay["lists"][&gym]["del"], 4_000_000, "a deleted playlist stays deleted");
        assert_eq!((relay["liked"]["1001"].clone(), relay["lists"][&road]["t"]["yt:abc"][1].clone()), (json!([3_500_000, 0]), json!(0)), "taken out: a \"taken out\", with its time");
        // nothing new: nothing changes, and the copy is the same
        let was = relay.clone();
        a.run(&mut relay, 6_000_000);
        assert_eq!(heavy(&was), heavy(&relay));
        // each device's stats its own; the other's come back for Your stats to add up
        assert_eq!((relay["stats"]["pc"][1]["plays"].as_str(), relay["stats"]["phone"][1]["plays"].as_str()), (Some("pc"), Some("phone")));
        assert_eq!(apply(&mut Library::default(), &relay, "pc"), vec![("phone".to_string(), json!({ "plays": "phone" }))]);
        // 120 days on, what was taken out is forgotten, and the deleted playlist with it
        let later = 6_000_000 + 121 * 86_400_000;
        b.run(&mut relay, later);
        assert!(relay["liked"].get("1001").is_none() && relay["lists"].get(&gym).is_none() && relay["lists"][&road]["t"].get("yt:abc").is_none());
    }

    // a playlist edited together on one device (collab.rs): the copy says so, not its songs (its own topic carries
    // them), so the other devices join it too — the phone with its songs as they were, the TV, new to it, with none till
    // the topic's come; a change on either reaches the other by the topic, and the copy's runs change none of it;
    // stopped on one, the copy says that too: an ordinary playlist everywhere again, the songs the one that stopped had
    #[test]
    fn edited_together_everywhere() {
        let (mut relay, mut topic, code) = (Value::Null, HashMap::new(), "ABCDEFGHJKMNPQRS");
        let (mut a, mut b, mut c) = (Dev::new("pc"), Dev::new("phone"), Dev::new("tv"));
        let road = a.lib.new_playlist("Road songs", 1_000);
        a.lib.add(&road, &[t("1001"), t("1002"), t("1003")]);
        a.run(&mut relay, 1_000_000);
        b.run(&mut relay, 2_000_000);
        // the computer's Edit together (collab.rs's collab_share: its code, its copy kept on the topic), synced
        a.meta.insert(road.clone(), Meta { code: code.into(), ..Default::default() });
        a.together(&mut topic, 3e6);
        a.run(&mut relay, 3_000_000);
        assert_eq!(relay["lists"][&road]["col"], json!([code, 3_000_000]));
        b.run(&mut relay, 4_000_000);
        c.run(&mut relay, 4_100_000);
        let one = |s: &str| vec![s.to_string()];
        assert_eq!((b.cols(), b.lists(), c.cols(), c.lists()), (vec![code], one("Road songs: 1001 1002 1003"), vec![code], one("Road songs: ")));
        c.together(&mut topic, 4.2e6);
        assert_eq!(c.lists(), one("Road songs: 1001 1002 1003"));
        // the phone adds a song, the computer takes one out: each has the other's
        b.together(&mut topic, 5e6);
        b.lib.add(&road, &[t("1004")]);
        b.together(&mut topic, 6e6);
        a.together(&mut topic, 7e6);
        a.lib.remove(&road, "1002");
        a.together(&mut topic, 8e6);
        b.together(&mut topic, 9e6);
        assert_eq!((a.lists(), b.lists()), (one("Road songs: 1001 1003 1004"), one("Road songs: 1001 1003 1004")));
        // a song liked on the computer: the phone takes the copy in, its playlist edited together as it is
        a.lib.toggle_like(&t("1009"));
        a.run(&mut relay, 10_000_000);
        b.run(&mut relay, 11_000_000);
        assert_eq!((b.liked(), b.cols(), b.lists()), (vec!["1009"], vec![code], one("Road songs: 1001 1003 1004")));
        // the computer's Stop (its copy stays): told in the copy; the phone and the TV leave it too, the computer's songs
        a.meta.clear();
        a.run(&mut relay, 12_000_000);
        assert_eq!(relay["lists"][&road]["col"], json!(["", 12_000_000]));
        b.run(&mut relay, 13_000_000);
        c.run(&mut relay, 13_100_000);
        for d in [&a, &b, &c] {
            assert_eq!((d.cols(), d.lists()), (Vec::<&str>::new(), one("Road songs: 1001 1003 1004")), "{}", d.me);
        }
        // …and an ordinary playlist from then on, synced as any is
        b.lib.remove(&road, "1001");
        b.run(&mut relay, 14_000_000);
        a.run(&mut relay, 15_000_000);
        assert_eq!((a.cols(), a.lists()), (Vec::<&str>::new(), one("Road songs: 1003 1004")));
    }

    #[test]
    fn the_merge_rules() {
        // the latest change wins; at the same time, the taking out
        let (x, y) = (json!([5, 1]), json!([5, 0]));
        assert_eq!((lww(Some(&x), Some(&y)), lww(Some(&y), Some(&x)), lww(Some(&json!([6, 1])), Some(&y))), (Some(&y), Some(&y), Some(&json!([6, 1]))));
        // an object's keys in the page's order: array indices first, by number
        let o = json!({ "b": 1, "10": 1, "9": 1, "a": 1, "4294967295": 1, "007": 1 });
        assert_eq!(js_keys(o.as_object().unwrap()), ["9", "10", "007", "4294967295", "a", "b"]);
        // a playlist's order: its own, then songs added elsewhere since, as they were added
        let e = json!({ "o": [["c", "a", "gone"], 9], "t": { "a": [1, 1], "c": [1, 1], "gone": [3, 0], "late": [8, 1], "early": [7, 1], "12": [8, 1] } });
        assert_eq!(order(&e), ["c", "a", "early", "12", "late"]);
        // history: the newer device's first, then the other's; cleared on the newer, cleared everywhere
        let h = |at: i64, ids: &[i64]| json!({ "hist": [at, { "tracks": ids.iter().map(|i| json!({ "trackId": i, "trackName": "x" })).collect::<Vec<_>>(), "lists": [] }] });
        let got = merge(&h(5, &[1, 2]), &h(9, &[3, 1]), 10);
        assert_eq!(got["hist"][1]["tracks"].as_array().unwrap().iter().map(|t| t["trackId"].as_i64().unwrap()).collect::<Vec<_>>(), [3, 1, 2]);
        assert_eq!(merge(&h(5, &[1, 2]), &h(9, &[]), 10)["hist"], json!([9, { "tracks": [], "lists": [] }]));
        // a device that has played nothing says nothing about it; one that has, says it once
        let lib = Library::default();
        let v = view(&lib, &Value::Null, &fresh_stats(), &HashMap::new());
        assert!(stamp(&Value::Null, &v, 1, "me").get("hist").is_none());
        // a playlist's new name and its songs stamped only when they changed here
        let mut lib = Library::default();
        let id = lib.new_playlist("Road", 1);
        lib.add(&id, &[t("1"), t("2")]);
        let s1 = stamp(&Value::Null, &view(&lib, &Value::Null, &fresh_stats(), &HashMap::new()), 100, "me");
        let s2 = stamp(&s1, &view(&lib, &s1, &fresh_stats(), &HashMap::new()), 200, "me");
        assert_eq!(s1["lists"][&id], s2["lists"][&id], "unchanged: as the last run left it");
        lib.playlists[0].tracks.reverse();
        let s3 = stamp(&s2, &view(&lib, &s2, &fresh_stats(), &HashMap::new()), 300, "me");
        assert_eq!((s3["lists"][&id]["o"].clone(), s3["lists"][&id]["n"].clone()), (json!([["2", "1"], 300]), json!(["Road", 100])), "moved: the order stamped, the name not");
        assert_eq!(canon(&json!({ "b": 1, "a": { "d": 1, "c": 2 } })), r#"{"a":{"c":2,"d":1},"b":1}"#, "lsCanon's order: sorted keys");
    }

    #[test]
    fn the_swap_keeps_all_of_both() {
        let mut lib = Library::default();
        lib.toggle_like(&t("1001"));
        let road = lib.new_playlist("Road songs", 1);
        lib.add(&road, &[t("1001")]);
        let mut st = json!({ "mine": { "d": { "2026-12-01": 5 } }, "others": {} });
        let out = swap_out(&lib, &st, "pc", "your computer");
        assert_eq!((out["liked"][0]["trackId"].clone(), out["stats"]["dev"].clone(), out["name"].clone()), (json!(1001), json!("pc"), json!("your computer")));
        let song = |id: i64| json!({ "trackId": id, "trackName": "Song", "artistName": "Somebody" });
        let x = json!({ "v": 1, "dev": "phone1", "name": "your phone",
            "liked": [song(1001), song(2002), { "trackId": null, "trackName": "broken" }],
            "playlists": [{ "id": road, "name": "Road songs", "tracks": [song(1001), song(3003)] }, { "id": "pnew", "name": "", "tracks": [song(4004)] }, { "id": 5, "tracks": [] }],
            "albums": [{ "k": "album", "title": "An album", "a": { "collectionId": 77 } }, { "k": "album", "title": "No id", "a": {} }, { "k": "yt", "key": "album:MPRE-x_1", "title": "Another" }],
            "hist": [song(9), song(10)],
            "stats": { "dev": "phone1", "mine": { "d": { "2026-12-02": 7 } }, "others": { "pc": { "d": {} }, "tv": { "d": { "2026-11-30": 1 } } } } });
        assert_eq!(swap_in(&mut lib, &x, &mut st, "pc"), (1, 2), "one liked song and two playlists new here (one new, one with a new song)");
        assert_eq!(lib.liked.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["1001", "2002"], "after this device's own, nothing taken away");
        assert_eq!(lib.playlists.iter().map(|p| format!("{} {}", p.name, p.tracks.len())).collect::<Vec<_>>(), ["Road songs 2", "Playlist 1"]);
        assert_eq!((lib.albums.len(), lib.recent.len()), (2, 2));
        assert_eq!((st["others"]["phone1"]["d"]["2026-12-02"].clone(), st["others"]["tv"]["d"]["2026-11-30"].clone(), st["others"].get("pc").is_none()), (json!(7), json!(1), true), "its stats under its id, this one's own never");
        assert_eq!(swap_in(&mut lib, &x, &mut st, "pc"), (0, 0), "again: all up to date");
    }

    // another device's song as anyone with the code could write it — a place on a computer in its src (\\host\s\a.mp3),
    // a song file's own id, its picture on the home network, an upload's id that isn't one —: none of that taken, by the
    // swap or by Sync everywhere's copy; the song itself is. An episode's picture may be its show's own. A song file of
    // this device's own keeps its place here — and what this device sends never has one.
    #[test]
    fn another_devices_song_brings_no_place() {
        let unc = r"\\host.invalid\s\a.mp3";
        let fid = format!("file:{unc}");
        let bad = json!({ "trackId": 2002, "trackName": "Planted", "src": unc, "artworkUrl100": "http://192.168.1.1/a.jpg", "previewUrl": "file:///c:/x.m4a", "ytId": "../../x" });
        let file = json!({ "trackId": fid, "trackName": "A file", "src": unc });
        let t = theirs(&bad).unwrap();
        assert_eq!((t.id.as_str(), t.title.as_str(), t.src.as_str(), t.art.as_str(), t.preview.as_str(), t.yt.as_str()), ("2002", "Planted", "", "", "", ""));
        assert!(theirs(&file).is_none());
        let good = theirs(&json!({ "trackId": 3003, "trackName": "Fine", "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/x/100x100bb.jpg", "previewUrl": "https://audio-ssl.itunes.apple.com/x.m4a", "ytId": "dQw4w9WgXcQ" })).unwrap();
        assert!(!good.art.is_empty() && !good.preview.is_empty() && good.yt == "dQw4w9WgXcQ");
        let ep = |art: &str| theirs(&json!({ "trackId": "ep:abc", "trackName": "An episode", "kind": "episode", "epUrl": "https://feeds.example.com/1.mp3", "artworkUrl100": art })).unwrap().art;
        assert_eq!([ep("https://images.example.com/show.jpg"), ep("https://192.168.1.1/a.jpg"), ep("http://images.example.com/a.jpg")], ["https://images.example.com/show.jpg", "", ""]);
        // the swap: the phone's songs taken in without the place, its song file not at all
        let mut lib = Library::default();
        let mut st = json!({ "mine": fresh_stats(), "others": {} });
        swap_in(&mut lib, &json!({ "liked": [bad, file], "playlists": [{ "id": "p1", "name": "Planted", "tracks": [bad, file] }], "hist": [bad, file] }), &mut st, "pc");
        let all: Vec<&Track> = lib.liked.iter().chain(lib.playlists.iter().flat_map(|p| p.tracks.iter())).chain(lib.recent.iter()).collect();
        assert!(all.len() == 3 && all.iter().all(|t| t.id == "2002" && t.src.is_empty() && t.art.is_empty()), "{all:?}");
        // Sync everywhere's copy: the same — and a song file of this device's own, liked and played here, kept as it is
        let mine = Track { id: "file:C:/Music/mine.mp3".into(), title: "Mine".into(), src: "C:/Music/mine.mp3".into(), ..Default::default() };
        let mut lib = Library::default();
        lib.toggle_like(&mine);
        lib.recent.push(mine.clone());
        let mut m = json!({ "songs": { "2002": bad }, "liked": { "2002": [5, 1] }, "hist": [5, { "tracks": [bad, file, song_json(&mine)], "lists": [] }] });
        m["songs"][&fid] = file;
        m["liked"][&fid] = json!([5, 1]);
        m["songs"][&mine.id] = song_json(&mine);
        m["liked"][&mine.id] = json!([4, 1]);
        apply(&mut lib, &m, "pc");
        let got = |l: &[Track]| l.iter().map(|t| format!("{} {}", t.id, t.src)).collect::<Vec<_>>();
        let want = ["2002 ", "file:C:/Music/mine.mp3 C:/Music/mine.mp3"];
        assert_eq!((got(&lib.liked), got(&lib.recent)), (want.map(String::from).to_vec(), want.map(String::from).to_vec()));
        // sent: no song's place — not even one an older copy had kept; this device's own song file not at all (own)
        m["songs"][&mine.id]["src"] = json!("C:/Music/mine.mp3");
        let v = view(&lib, &m, &fresh_stats(), &HashMap::new());
        let sent: Vec<&Value> = v["songs"].as_object().unwrap().values().chain(v["hist"]["tracks"].as_array().unwrap()).collect();
        assert!(sent.len() == 2 && sent.iter().all(|s| s.get("src").is_none() && s["trackId"] == json!(2002)), "{v}");
        assert!(swap_out(&lib, &st, "pc", "your computer")["liked"].as_array().unwrap().iter().all(|s| s.get("src").is_none()));
    }

    #[test]
    fn a_song_file_never_goes_out() {
        let mut relay = Value::Null;
        let (mut a, mut b) = (Dev::new("pc"), Dev::new("phone"));
        let f = Track { id: "file:C:/Music/mine.mp3".into(), src: "C:/Music/mine.mp3".into(), ..t("x") };
        a.lib.toggle_like(&t("1001"));
        a.lib.toggle_like(&f);
        let road = a.lib.new_playlist("Road songs", 1_000);
        a.lib.add(&road, &[f.clone(), t("1003")]);
        a.lib.recent = vec![f.clone(), t("1001")];
        assert!(!swap_out(&a.lib, &json!({}), "pc", "PC").to_string().contains("file:"), "not in the swap");
        a.run(&mut relay, 1_000_000);
        b.run(&mut relay, 2_000_000);
        assert!(!relay.to_string().contains("file:"), "nor in the copy");
        assert_eq!((b.liked(), b.lists()), (vec!["1001"], vec!["Road songs: 1003".to_string()]));
        // (the copy made the library here: this device's own back where they were — sync.rs)
        b.lib.toggle_like(&t("1002"));
        b.run(&mut relay, 3_000_000);
        let mine = own_songs(&a.lib);
        a.run(&mut relay, 4_000_000);
        own_back(&mut a.lib, mine);
        assert!(a.liked().len() == 3 && a.liked().contains(&f.id.as_str()) && a.liked().contains(&"1002"));
        assert_eq!(a.lists(), ["Road songs: file:C:/Music/mine.mp3 1003"]);
        assert_eq!(a.lib.recent.iter().filter(|t| own(t)).count(), 1);
        // a playlist edited together here: its code in the copy, its songs by its own topic (collab.rs)
        let v = view(&a.lib, &a.base, &json!({}), &HashMap::from([(road, "c0ffee12ab".to_string())]));
        assert_eq!((v["lists"][0]["col"].as_str(), v["lists"][0]["ids"].as_array().map(Vec::len)), (Some("c0ffee12ab"), Some(0)));
    }

    // the play stats sent — Sync everywhere's copy, the swap's own and the other devices' it passes on —: a song file's
    // not at all (its id is its place), no song's src; the counts and days as they are, and what's kept here unchanged
    #[test]
    fn play_stats_send_no_place() {
        let mine = json!({ "d": { "2026-12-12": 60 }, "songs": {
            "mine|me": { "t": { "trackId": "file:C:/Music/mine.mp3", "trackName": "Mine", "src": "C:/Music/mine.mp3" }, "m": { "2026-12": 30 }, "n": 1 },
            "crystal clear|the testers": { "t": { "trackId": 1001, "trackName": "Crystal Clear", "src": r"\\host\s\a.mp3" }, "m": { "2026-12": 30 }, "n": 1 } } });
        let kept = mine.clone();
        let lib = Library::default();
        let swap = swap_out(&lib, &json!({ "mine": mine, "others": { "tv": mine, "odd": 7 } }), "pc", "PC");
        for sent in [view(&lib, &Value::Null, &mine, &HashMap::new())["stats"].clone(), swap["stats"]["mine"].clone(), swap["stats"]["others"]["tv"].clone()] {
            let s = sent.to_string();
            assert!(!s.contains("file:") && !s.contains(".mp3") && !s.contains("src"), "{s}");
            assert_eq!((sent["songs"]["crystal clear|the testers"]["n"].clone(), sent["d"].clone()), (json!(1), json!({ "2026-12-12": 60 })));
        }
        assert_eq!((mine, swap["stats"]["others"]["odd"].clone()), (kept, json!(7)));
    }
}
