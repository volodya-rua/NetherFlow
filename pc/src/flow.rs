// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// FlowStream, NetherFlow's playback engine (flowstream.js 0.3.3, as it is there): for a public video it finds the best
// public audio stream (Opus, format 251) as a plain stream address the app then plays itself — nothing passes through
// any server of ours. One small request a song; each answer kept for as long as its addresses are good.
//
// Only public, unprotected streams: a format with DRM is never chosen, nothing is signed in, no age check is passed, no
// address is worked out by a solver — a video that isn't given a plain address is left alone, and the app tries the
// song's next upload. The clients it asks as, in turn, are the ones given plain stream addresses (see NOTICE).
// A failure is a line that starts with its kind: id, network, limited, blocked, unplayable, drm, shape.
use crate::net;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{atomic::AtomicU8, Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const API: &str = "https://www.youtube.com/youtubei/v1/";
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const WEB_VERSION: &str = "2.20261001.00.00";
const KEEP: usize = 100; // (answers kept, at most)

fn clients() -> [(&'static str, Value); 2] {
    [
        ("101", json!({ "clientName": "VISIONOS", "clientVersion": "1.02", "deviceMake": "Apple", "deviceModel": "RealityDevice17,1", "userAgent": UA, "osName": "visionOS", "osVersion": "26.5.23O471" })),
        ("28", json!({ "clientName": "ANDROID_VR", "clientVersion": "1.65.10", "deviceMake": "Oculus", "deviceModel": "Quest 3", "androidSdkVersion": 32, "osName": "Android", "osVersion": "12L",
            "userAgent": "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip" })),
    ]
}

/// A song's stream: its address, what it is, how long, and how much louder than YouTube's own level it was made.
#[derive(Clone, Debug)]
pub struct Stream {
    pub url: String,
    pub itag: u64,
    pub mime: String,
    pub bitrate: u64,
    pub loud: f64,
    pub dur: f64,
}

#[derive(Clone)]
struct Answer {
    formats: Vec<Value>,
    dur: f64,
    expires: Instant,
}

#[derive(Default)]
struct State {
    visitor: String,
    kept: HashMap<String, Answer>,
    misses: u32,
    demoted: Option<Instant>,
    /// When a new visitor id was last asked for because the player took this connection for a bot's.
    renewed: Option<Instant>,
    /// When the ids its streams' host refused in the last minute were dropped.
    dropped: Vec<Instant>,
    /// Videos that won't play: when that was said last, how often, and why (settled).
    no: HashMap<String, (Instant, u32, String)>,
    /// The visitor id met "confirm you're not a bot" at a question nobody was waiting for: none more of those, till a song
    /// someone pressed is answered — it may ask for a new id, while the rest of them rest (ask_as). Kept with the id.
    old: bool,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// The visitor id the player asks for (one an install, kept by the app between runs): given at the start, read back to
/// keep — with a "!" before it while it's one to be confirmed (State.old).
pub fn set_visitor(v: &str) {
    let mut s = state().lock().unwrap();
    (s.visitor, s.old) = (v.trim_start_matches('!').to_string(), v.starts_with('!'));
}
pub fn visitor_kept() -> String {
    let s = state().lock().unwrap();
    format!("{}{}", if s.old { "!" } else { "" }, s.visitor)
}

/// A failure's kind: the word before its colon.
pub fn kind(e: &str) -> &str {
    e.split(':').next().unwrap_or("")
}

// a request and its JSON answer; a failed one asked once more, half a second later (a stray error page, a blip) — not
// YouTube limiting the connection: that's 'limited', for two minutes (net.rs's guard). An answer that's an error of
// YouTube's says so: read as a video's, it was one that can't play
fn ask_json(path: &str, body: &Value, headers: &[(&str, &str)]) -> Result<Value, String> {
    let mut all: Vec<(&str, &str)> = vec![("Content-Type", "application/json"), ("User-Agent", UA)];
    all.retain(|h| !headers.iter().any(|x| x.0.eq_ignore_ascii_case(h.0)));
    all.extend_from_slice(headers);
    let once = || -> Result<Value, String> {
        let t = net::text(&format!("{API}{path}?prettyPrint=false"), &all, Some(&body.to_string())).map_err(|e| if kind(&e) == "limited" { e } else { format!("network: {e}") })?;
        serde_json::from_str(&t).map_err(|_| format!("shape: the answer wasn't JSON: {}", t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect::<String>()))
    };
    match once() {
        Err(e) if kind(&e) != "limited" => {
            std::thread::sleep(Duration::from_millis(500));
            once()
        }
        r => r,
    }
    .and_then(|j| match j["error"]["message"].as_str() {
        Some(e) => Err(format!("shape: YouTube said {e}")),
        None => Ok(j),
    })
}

// the visitor id: asked for once, again only when refused — by one at a time: three songs downloading with none kept share
// the first one's, instead of each asking for its own
fn visitor(fresh: bool) -> Result<String, String> {
    static ONE: Mutex<()> = Mutex::new(());
    let kept = || Some(state().lock().unwrap().visitor.clone()).filter(|v| !fresh && !v.is_empty());
    if let Some(v) = kept() {
        return Ok(v);
    }
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = kept() {
        return Ok(v);
    }
    let j = ask_json("visitor_id", &json!({ "context": { "client": { "clientName": "WEB", "clientVersion": WEB_VERSION, "hl": "en", "gl": "US" } } }), &[("Origin", "https://www.youtube.com")])?;
    let v = j["responseContext"]["visitorData"].as_str().filter(|v| !v.is_empty()).ok_or("shape: no visitor id")?.to_string();
    set_visitor(&v);
    Ok(v)
}

fn number(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.)
}

// how long an answer's addresses are good for, as it says: a number, finite, a day at most — else six hours (an
// endless or enormous one made a Duration that panicked, and the song stayed "loading")
fn good_for(v: &Value) -> Duration {
    Duration::from_secs_f64(Some(number(v)).filter(|s| s.is_finite() && *s > 0.).map_or(21600., |s| s.min(86_400.)))
}

fn ask_as(num: &str, client: &Value, id: &str, again: bool) -> Result<Answer, String> {
    let v = visitor(false)?;
    let mut c = client.clone();
    (c["hl"], c["gl"], c["visitorData"]) = (json!("en"), json!("US"), json!(v));
    let j = ask_json(
        "player",
        &json!({ "context": { "client": c }, "videoId": id, "contentCheckOk": true, "racyCheckOk": true }),
        &[("Origin", "https://www.youtube.com"), ("User-Agent", client["userAgent"].as_str().unwrap_or(UA)), ("X-YouTube-Client-Name", num), ("X-YouTube-Client-Version", client["clientVersion"].as_str().unwrap_or("")), ("X-Goog-Visitor-Id", &v)],
    )?;
    let st = j["playabilityStatus"]["status"].as_str().unwrap_or("");
    if st != "OK" {
        let why = j["playabilityStatus"]["reason"].as_str().unwrap_or(if st.is_empty() { "no answer" } else { st });
        // ("Sign in to confirm you're not a bot": the connection refused, or its visitor id too old — so a new id, once in
        // six hours, never one after another, nor while YouTube rests — but for the press an ahead question left it to —,
        // never by what nobody's waiting for and never a sign-in; else it's YouTube limiting the connection. Not an age
        // check: no id passes that, and the song's next upload is tried)
        if st == "LOGIN_REQUIRED" && why.to_lowercase().contains("not a bot") {
            let mut s = state().lock().unwrap();
            if again && (!net::resting() || s.old) && s.renewed.is_none_or(|t| t.elapsed() > Duration::from_secs(6 * 3600)) {
                // (met ahead of a press: what nobody pressed rests from now on, and the new id is left to the press — kept
                // from it by that rest, the song pressed would wait for ten minutes and more)
                if net::unwaited() {
                    s.old = true;
                    drop(s);
                    net::rest();
                    return Err(net::LIMITED.into());
                }
                s.renewed = Some(Instant::now());
                drop(s);
                visitor(true)?;
                return ask_as(num, client, id, false);
            }
            drop(s);
            return Err(net::refused(net::PLAY));
        }
        return Err(format!("{}: {why}", if st == "LOGIN_REQUIRED" { "blocked" } else { "unplayable" }));
    }
    let all = j["streamingData"]["adaptiveFormats"].as_array().cloned().unwrap_or_default();
    let drm = |f: &Value| f.get("drmFamilies").is_some();
    // (public and unprotected only)
    let formats: Vec<Value> = all.iter().filter(|f| f["url"].as_str().is_some_and(|u| !u.is_empty()) && !drm(f)).cloned().collect();
    if formats.is_empty() {
        return Err(format!("{}: no public stream for {id}", if all.iter().any(drm) { "drm" } else { "shape" }));
    }
    Ok(Answer { formats, dur: number(&j["videoDetails"]["lengthSeconds"]), expires: Instant::now() + good_for(&j["streamingData"]["expiresInSeconds"]) })
}

// each client in turn; the first one's reason kept if none is given it (it says the most). The first client, after
// three songs in a row it wasn't given and the spare was (YouTube has stopped serving it): asked second for half an
// hour, a request saved on every song, then first again.
fn ask(id: &str) -> Result<Answer, String> {
    let cs = clients();
    let demoted = state().lock().unwrap().demoted.is_some_and(|d| Instant::now() < d);
    let mut first: Option<String> = None;
    for k in if demoted { [1, 0] } else { [0, 1] } {
        match ask_as(cs[k].0, &cs[k].1, id, true) {
            Ok(a) => {
                let mut s = state().lock().unwrap();
                if !demoted {
                    s.misses = if k == 0 { 0 } else { s.misses + 1 };
                }
                if s.misses >= 3 {
                    (s.demoted, s.misses) = (Some(Instant::now() + Duration::from_secs(1800)), 0);
                }
                return Ok(a);
            }
            // (the connection, or YouTube limiting it: not asked again as the next client, right then)
            Err(e) if matches!(kind(&e), "network" | "limited") => return Err(e),
            Err(e) => {
                first.get_or_insert(e);
            }
        }
    }
    Err(first.unwrap_or_else(|| "unplayable: no answer".into()))
}

/// One question at a time about each thing: a thread asking what another is asking this moment waits for that one's
/// answer and takes it, as the page shares a question's promise — the same request never twice at once (the next song
/// found ahead, and that song pressed while it's being found). One nobody was waiting for (net::behind: sent once, after
/// all else) has its turn at once then (net::want), is waited for a second at most, and only its answer taken, not its
/// failure: then it's asked in earnest.
#[allow(clippy::type_complexity)]
pub struct Once<T>(Mutex<HashMap<String, Arc<(Mutex<Option<Result<T, String>>>, Condvar, Option<Arc<AtomicU8>>)>>>);

impl<T: Clone> Default for Once<T> {
    fn default() -> Self {
        Once(Mutex::new(HashMap::new()))
    }
}

impl<T: Clone> Once<T> {
    pub fn ask(&self, key: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        self.ask_for(1, key, f)
    }
    /// ask(), one nobody was waiting for waited for `most` seconds (a lyrics site's isn't sent after all else: soon in).
    pub fn ask_for(&self, most: u64, key: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let (slot, mine) = {
            let mut m = self.0.lock().unwrap();
            match m.get(key) {
                Some(s) => (s.clone(), false),
                None => {
                    let s = Arc::new((Mutex::new(None), Condvar::new(), net::unwaited().then(Arc::default)));
                    m.insert(key.to_string(), s.clone());
                    (s, true)
                }
            }
        };
        let done = || {
            let mut m = self.0.lock().unwrap();
            if m.get(key).is_some_and(|s| Arc::ptr_eq(s, &slot)) {
                m.remove(key);
            }
        };
        if !mine {
            let hurry = slot.2.as_ref().filter(|_| !net::unwaited()).map(|by| net::want(by)).is_some();
            let r = slot.1.wait_timeout_while(slot.0.lock().unwrap(), Duration::from_secs(if hurry { most } else { 3600 }), |r| r.is_none()).unwrap().0.clone();
            return match r {
                Some(r) if r.is_ok() || !hurry => r,
                _ => {
                    done(); // (its place taken: the next asker waits for this one)
                    self.ask_for(most, key, f)
                }
            };
        }
        // (its work panicking is an answer too — an error — or those waiting for it would wait for ever)
        let ask = || std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err("shape: its answer couldn't be read".into()));
        let r = match &slot.2 {
            Some(by) => net::wanted(by, ask),
            None => ask(),
        };
        *slot.0.lock().unwrap() = Some(r.clone());
        slot.1.notify_all();
        done();
        r
    }
}

// (an answer good for five minutes more: trusted — asked again 5 minutes before its addresses expire)
fn good(a: &Answer) -> bool {
    Instant::now() + Duration::from_secs(300) < a.expires
}

/// A video's answer is kept, and trusted still: a stream found from it plays with nothing asked again.
pub fn trusted(id: &str) -> bool {
    state().lock().unwrap().kept.get(id).is_some_and(good)
}

// why a video won't play, if that's settled: an age check at once, anything else said twice, a second apart (it may have
// been a blip) — for two minutes: a song looked for before its press (ahead.rs) isn't asked about over again at it. Not an
// answer that made no sense, or an error of YouTube's own: that passes
fn no(id: &str) -> Option<String> {
    state().lock().unwrap().no.get(id).filter(|n| n.1 > 1 && n.0.elapsed() < Duration::from_secs(120)).map(|n| n.2.clone())
}
pub fn settled(id: &str) -> bool {
    no(id).is_some()
}
fn said_no(id: &str, e: String) -> String {
    let by = match kind(&e) {
        "blocked" => 2,
        "unplayable" | "drm" => 1,
        _ => return e,
    };
    let mut s = state().lock().unwrap();
    s.no.retain(|_, n| n.0.elapsed() < Duration::from_secs(120));
    let n = s.no.get(id).map_or(0, |n| if n.0.elapsed() < Duration::from_secs(1) { n.1 - 1 } else { n.1 });
    s.no.insert(id.into(), (Instant::now(), n + by, e.clone()));
    e
}

// the player's answer for a video: once while its addresses are good (asked again 5 minutes before they expire)
fn player(id: &str) -> Result<Answer, String> {
    if !(id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')) {
        return Err(format!("id: not a video id: {id}"));
    }
    let kept = || state().lock().unwrap().kept.get(id).filter(|a| good(a)).cloned();
    if let Some(a) = kept() {
        return Ok(a);
    }
    if let Some(e) = no(id) {
        return Err(e);
    }
    static ASKING: OnceLock<Once<Answer>> = OnceLock::new();
    ASKING.get_or_init(Default::default).ask(id, || {
        if let Some(a) = kept() {
            return Ok(a); // (answered just now, by the one asking before)
        }
        if let Some(e) = no(id).or_else(|| (net::unwaited() && state().lock().unwrap().old).then(|| net::LIMITED.into())) {
            return Err(e);
        }
        let a = ask(id).map_err(|e| said_no(id, e))?;
        let mut s = state().lock().unwrap();
        s.no.remove(id);
        s.old &= net::unwaited();
        if s.kept.len() >= KEEP {
            if let Some(old) = s.kept.iter().min_by_key(|x| x.1.expires).map(|x| x.0.clone()) {
                s.kept.remove(&old);
            }
        }
        s.kept.insert(id.to_string(), a.clone());
        Ok(a)
    })
}

/// The best public audio stream of a video — or, asked, a smaller one: "best" (Opus, ~130–160 kbps, then AAC, then
/// the smaller ones), "normal" (Opus at ~70 kbps, about half the data), "low" (~50 kbps, a data saver); each then the
/// nearest there is. `only`: the kinds this computer can play ("opus", "mp4a"), the others passed over.
pub fn audio(id: &str, quality: &str, only: &[&str]) -> Result<Stream, String> {
    let p = player(id)?;
    let order: &[u64] = match quality {
        "normal" => &[250, 249, 251, 140, 139],
        "low" => &[249, 250, 139, 251, 140],
        _ => &[251, 140, 250, 249, 139],
    };
    let mime = |f: &Value| f["mimeType"].as_str().unwrap_or("").to_string();
    let can = |f: &&Value| only.is_empty() || only.iter().any(|k| mime(f).contains(k));
    let rate = |f: &Value| f["averageBitrate"].as_u64().or(f["bitrate"].as_u64()).unwrap_or(0);
    let f = order.iter().find_map(|i| p.formats.iter().filter(can).find(|f| f["itag"].as_u64() == Some(*i))).or_else(|| {
        let mut au: Vec<&Value> = p.formats.iter().filter(|f| mime(f).starts_with("audio/")).filter(can).collect();
        au.sort_by_key(|f| f["bitrate"].as_u64().unwrap_or(0));
        if matches!(quality, "normal" | "low") { au.first().copied() } else { au.last().copied() }
    });
    let f = f.ok_or(format!("unplayable: no audio stream for {id}"))?;
    Ok(Stream { url: f["url"].as_str().unwrap_or("").to_string(), itag: f["itag"].as_u64().unwrap_or(0), mime: mime(f), bitrate: rate(f), loud: f["loudnessDb"].as_f64().unwrap_or(0.), dur: p.dur })
}

/// A video stream: its address, what it is, its size and frames a second.
#[derive(Clone, Debug)]
pub struct Video {
    pub url: String,
    pub itag: u64,
    pub mime: String,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    /// its lines, as its quality is named (lines(): 1080 for a 1080p one, standing up or wide)
    pub lines: u32,
}

/// A video stream (no sound: the sound is audio()'s) no taller than the screen needs, no faster than it shows, in the
/// first of `codecs` it has ("avc1", "vp9", "av01": the ones this computer decodes best first) — Extreme lyrics' music
/// video (extreme/mv.rs), from the same answer as the sound.
pub fn video(id: &str, height: u32, fps: u32, codecs: &[&str]) -> Result<Video, String> {
    let p = player(id)?;
    let mime = |f: &Value| f["mimeType"].as_str().unwrap_or("").to_string();
    let n = |f: &Value, k: &str| number(&f[k]) as u32;
    let rate = |f: &Value| if n(f, "fps") == 0 { 30 } else { n(f, "fps") };
    // (the sharpest it has up to `height`; of that size the fastest up to `fps`, else the slowest past it — never a
    // smaller one for its frames a second: a video at 60 has its 1440 and 2160 at 60 alone, and on battery, asked for 30,
    // it played at 480)
    // (none that small: its smallest — as Video quality shows it, extreme.rs)
    let all = decoded(&p, codecs);
    let fit = all.iter().map(|x| lines(x.0)).filter(|&l| l <= height).max().or(all.iter().map(|x| lines(x.0)).min()).unwrap_or(0);
    let mut ok: Vec<(&Value, usize)> = all.into_iter().filter(|x| lines(x.0) <= fit).collect();
    ok.sort_by_key(|&(f, c)| (std::cmp::Reverse(lines(f)), rate(f) > fps, if rate(f) > fps { rate(f) as i64 } else { -(rate(f) as i64) }, c));
    let f = ok.first().ok_or(format!("unplayable: no video stream for {id}"))?.0;
    let url = f["url"].as_str().unwrap_or("").to_string();
    let mut k = VIDEOS.lock().unwrap();
    k.truncate(7);
    k.insert(0, (url.clone(), id.to_string()));
    Ok(Video { url, itag: f["itag"].as_u64().unwrap_or(0), mime: mime(f), w: n(f, "width"), h: n(f, "height"), fps: rate(f), lines: lines(f) })
}

/// The sizes a video has (its streams' lines, as video() counts them: the tallest first), of the streams this computer
/// decodes — what the mood menu's Video quality offers for it (extreme.rs).
pub fn heights(id: &str, codecs: &[&str]) -> Vec<u32> {
    let Ok(p) = player(id) else { return Vec::new() };
    let mut h: Vec<u32> = decoded(&p, codecs).into_iter().map(|x| lines(x.0)).collect();
    h.sort_unstable_by(|a, b| b.cmp(a));
    h.dedup();
    h
}

// (a video's streams this computer decodes, each with its codec's place in `codecs` — its codec: codecs="…" up to its
// first dot, "avc1.640028" is avc1)
fn decoded<'a>(p: &'a Answer, codecs: &[&str]) -> Vec<(&'a Value, usize)> {
    p.formats
        .iter()
        .filter(|f| f["mimeType"].as_str().unwrap_or("").starts_with("video/"))
        .filter_map(|f| Some((f, f["mimeType"].as_str()?.split("codecs=\"").nth(1)?.split(['"', '.']).next().and_then(|c| codecs.iter().position(|k| *k == c))?)))
        .collect()
}

// (a stream's lines, as its quality is named: its own name's ("1440p" for a wide 2560 by 1072 one), else its short side
// — a video standing up, 1080 by 1920, is 1080p, as its site says; counted by its height, it was never picked at HD and
// played at 720 by 1280)
fn lines(f: &Value) -> u32 {
    let (w, h) = (number(&f["width"]) as u32, number(&f["height"]) as u32);
    f["qualityLabel"].as_str().and_then(|q| q.split('p').next()?.parse().ok()).unwrap_or(if w > 0 { w.min(h) } else { h })
}

// (the last 8 video streams' addresses, each with its video: the app's door address for one has no id, so a refused one
// is found anew by this — stream.rs: part_anew)
static VIDEOS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// The video a video stream's address (video()'s, lately) is of.
pub fn video_of(url: &str) -> Option<String> {
    VIDEOS.lock().unwrap().iter().find(|v| v.0 == url).map(|v| v.1.clone())
}

/// An address that stopped working (a 403, say): asked again next time.
pub fn forget(id: &str) {
    state().lock().unwrap().kept.remove(id);
}

/// A stream refused (a 403 from its host, for the address `url`): YouTube doesn't trust the visitor id it was found with
/// — a 7-day-old one's streams stopped at their first megabyte (12 Dec), as did about one brand-new id's in four (27 Dec) —
/// so a new one is asked for next, and no answer found with the old one is used again. Four new ones a minute at most.
pub fn refused(url: &str) {
    if in_vain() {
        return;
    }
    let mut s = state().lock().unwrap();
    // (once for an id: the streams found with the one before it, refused as they come in just after — a music video's end,
    // read with its start; the other songs downloading — don't drop the id just asked for, nor ask another)
    let its = s.kept.values().any(|a| a.formats.iter().any(|f| f["url"].as_str() == Some(url)));
    if !its && s.dropped.last().is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
        return;
    }
    s.dropped.push(Instant::now());
    s.visitor.clear();
    s.kept.clear();
}

/// Four ids refused within a minute: it isn't the ids — another one won't do either.
pub fn in_vain() -> bool {
    let d = &mut state().lock().unwrap().dropped;
    d.retain(|t| t.elapsed() < Duration::from_secs(60));
    d.len() >= 4
}

/// The address of a video's stream in the same format (its itag) — whichever quality picked it — from its player answer,
/// asked anew once refused() has dropped the old one (stream.rs: part_anew).
pub fn same(id: &str, itag: u64) -> Option<String> {
    player(id).ok()?.formats.iter().find(|f| f["itag"].as_u64() == Some(itag))?["url"].as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_format_picked_and_what_is_never_asked() {
        assert_eq!(kind("limited: YouTube is limiting this connection for now"), "limited");
        assert!(player("not-an-id").is_err_and(|e| kind(&e) == "id"), "a video's id is eleven of its letters: nothing else is asked about");
        let f = |itag: u64, mime: &str, rate: u64| json!({ "itag": itag, "mimeType": mime, "bitrate": rate, "url": format!("https://x.googlevideo.com/{itag}") });
        let kept = Answer { formats: vec![f(140, "audio/mp4; codecs=\"mp4a.40.2\"", 130000), f(251, "audio/webm; codecs=\"opus\"", 140000), f(249, "audio/webm; codecs=\"opus\"", 50000), f(18, "video/mp4", 500000)], dur: 200., expires: Instant::now() + Duration::from_secs(3600) };
        state().lock().unwrap().kept.insert("abcdefghijk".into(), kept);
        let pick = |q: &str, only: &[&str]| audio("abcdefghijk", q, only).map(|s| s.itag);
        assert_eq!((pick("best", &[]), pick("normal", &[]), pick("low", &[]), pick("best", &["mp4a"])), (Ok(251), Ok(249), Ok(249), Ok(140)));
        assert!(trusted("abcdefghijk") && !trusted("zzzzzzzzzzz"));
        forget("abcdefghijk");
        assert!(!trusted("abcdefghijk"));
        // (an age check is settled by one answer, a video gone by two that aren't of one moment, no connection never)
        said_no("ageagegate1", "blocked: Sign in to confirm your age".into());
        said_no("gonegonegon", "unplayable: Video unavailable".into());
        said_no("gonegonegon", "unplayable: Video unavailable".into());
        said_no("netnetnetne", "network: no answer".into());
        assert_eq!(["ageagegate1", "gonegonegon", "netnetnetne"].map(settled), [true, false, false]);
        assert!(player("ageagegate1").is_err_and(|e| kind(&e) == "blocked"));
        state().lock().unwrap().no.get_mut("gonegonegon").unwrap().0 -= Duration::from_secs(2);
        said_no("gonegonegon", "unplayable: Video unavailable".into());
        assert!(settled("gonegonegon"));
    }

    #[test]
    fn a_video_stream_no_taller_or_faster_than_asked_in_the_codec_asked_first() {
        let f = |itag: u64, codec: &str, h: u32, fps: u32| json!({ "itag": itag, "mimeType": format!("video/mp4; codecs=\"{codec}\""), "height": h, "width": h * 16 / 9, "fps": fps, "url": format!("https://x.googlevideo.com/{itag}") });
        let formats = vec![f(137, "avc1.640028", 1080, 30), f(299, "avc1.64002a", 1080, 60), f(303, "vp9", 1080, 60), f(298, "avc1.4d4020", 720, 60), f(401, "av01.0.12M.08", 2160, 60), f(400, "vp09.02.51.10", 1440, 60), json!({ "itag": 251, "mimeType": "audio/webm; codecs=\"opus\"", "url": "https://x.googlevideo.com/251" })];
        state().lock().unwrap().kept.insert("mvpickvideo".into(), Answer { formats, dur: 218., expires: Instant::now() + Duration::from_secs(3600) });
        let pick = |h: u32, fps: u32, codecs: &[&str]| video("mvpickvideo", h, fps, codecs).map(|v| (v.itag, v.h, v.fps));
        assert_eq!(pick(1080, 60, &["avc1", "vp9", "av01"]), Ok((299, 1080, 60)), "the tallest that fits, the faster, the codec asked first");
        assert_eq!((pick(1080, 30, &["avc1", "vp9"]), pick(800, 60, &["avc1"]), pick(1080, 60, &["vp9", "avc1"])), (Ok((137, 1080, 30)), Ok((298, 720, 60)), Ok((303, 1080, 60))));
        assert_eq!(pick(2160, 60, &["av01", "vp9"]), Ok((401, 2160, 60)), "vp09 (HDR) isn't vp9");
        assert_eq!(pick(480, 60, &["avc1", "vp9", "av01"]), Ok((298, 720, 60)), "none small enough: its smallest, as Video quality shows it");
        assert_eq!(heights("mvpickvideo", &["avc1", "vp9"]), vec![1080, 720], "the sizes it has, of those decoded here");
        let up = |itag: u64, w: u32, h: u32| json!({ "itag": itag, "mimeType": "video/mp4; codecs=\"avc1.640028\"", "width": w, "height": h, "fps": 30, "url": format!("https://x.googlevideo.com/{itag}") });
        state().lock().unwrap().kept.insert("mvstandsup1".into(), Answer { formats: vec![up(137, 1080, 1920), up(136, 720, 1280), up(135, 480, 854)], dur: 30., expires: Instant::now() + Duration::from_secs(3600) });
        assert_eq!(video("mvstandsup1", 1080, 60, &["avc1"]).map(|v| (v.itag, v.w, v.h)), Ok((137, 1080, 1920)), "a video standing up: its 1080p is 1080 wide");
        assert_eq!(heights("mvstandsup1", &["avc1"]), vec![1080, 720, 480]);
        forget("mvstandsup1");
        let wide = |itag: u64, w: u32, h: u32, q: &str| json!({ "itag": itag, "mimeType": "video/webm; codecs=\"vp9\"", "width": w, "height": h, "qualityLabel": q, "fps": 24, "url": format!("https://x.googlevideo.com/{itag}") });
        state().lock().unwrap().kept.insert("mvcinema001".into(), Answer { formats: vec![wide(313, 3840, 1608, "2160p"), wide(271, 2560, 1072, "1440p"), wide(248, 1920, 804, "1080p")], dur: 30., expires: Instant::now() + Duration::from_secs(3600) });
        assert_eq!(heights("mvcinema001", &["vp9"]), vec![2160, 1440, 1080], "a wide one's sizes as its site names them");
        assert_eq!(video("mvcinema001", 1080, 60, &["vp9"]).map(|v| (v.itag, v.lines)), Ok((248, 1080)), "HD plays its 1080p, not its 1440p");
        forget("mvcinema001");
        let at = |itag: u64, h: u32, fps: u32| json!({ "itag": itag, "mimeType": "video/webm; codecs=\"vp9\"", "width": h * 16 / 9, "height": h, "fps": fps, "url": format!("https://x.googlevideo.com/{itag}") });
        state().lock().unwrap().kept.insert("mvsixtyfps1".into(), Answer { formats: vec![at(308, 1440, 60), at(303, 1080, 60), at(244, 480, 30)], dur: 30., expires: Instant::now() + Duration::from_secs(3600) });
        assert_eq!(video("mvsixtyfps1", 1440, 30, &["vp9"]).map(|v| (v.itag, v.h)), Ok((308, 1440)), "on battery (30 asked) a video at 60 still plays at its size");
        forget("mvsixtyfps1");
        forget("mvpickvideo");
    }

    #[test]
    fn the_same_question_at_the_same_moment_is_asked_once() {
        use std::sync::atomic::{AtomicU32, Ordering};
        let (once, asked) = (Arc::new(Once::<u32>::default()), Arc::new(AtomicU32::new(0)));
        let all: Vec<_> = (0..4)
            .map(|_| {
                let (once, asked) = (once.clone(), asked.clone());
                std::thread::spawn(move || {
                    once.ask("song", || {
                        std::thread::sleep(Duration::from_millis(200));
                        Ok(asked.fetch_add(1, Ordering::SeqCst) + 7)
                    })
                })
            })
            .collect();
        let got: Vec<_> = all.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!((got, asked.load(Ordering::SeqCst)), (vec![Ok(7); 4], 1), "four asking at once: one question, its answer for all four");
        assert_eq!(once.ask("song", || Err("network: none".into())), Err("network: none".to_string()), "asked again once it's answered: a new question");
    }

    // a song pressed while it's being looked for ahead: that one's answer when it's in within a second — not its failure,
    // nor a question that hangs —, and a third asker then waits for the one asked in earnest
    #[test]
    fn a_press_doesnt_hang_on_what_nobody_waits_for() {
        let run = |takes: u64, says: Result<u32, String>| {
            let once = Arc::new(Once::<u32>::default());
            let o = once.clone();
            let ahead = std::thread::spawn(move || {
                net::behind(|| {
                    o.ask("song", || {
                        std::thread::sleep(Duration::from_millis(takes));
                        says
                    })
                })
            });
            std::thread::sleep(Duration::from_millis(50));
            let o = once.clone();
            let third = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1300));
                o.ask("song", || Ok(3))
            });
            let press = once.ask("song", || {
                std::thread::sleep(Duration::from_millis(900));
                Ok(2)
            });
            (press, third.join().unwrap(), ahead.join().unwrap())
        };
        assert_eq!(run(200, Ok(1)).0, Ok(1), "its answer taken");
        assert_eq!(run(200, Err(net::LIMITED.into())).0, Ok(2), "its failure isn't the press's");
        assert_eq!(run(3000, Ok(1)), (Ok(2), Ok(2), Ok(1)), "hanging: a second, no more; the third joined the press, and the one ahead ended on its own");
        let once = Arc::new(Once::<u32>::default());
        let o = once.clone();
        let ahead = std::thread::spawn(move || {
            net::behind(|| {
                o.ask("song", || {
                    while net::unwaited() {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Ok(1)
                })
            })
        });
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((once.ask("song", || Ok(2)), ahead.join().unwrap()), (Ok(1), Ok(1)), "still waiting its turn: brought on by the press, not asked twice");
    }

    // an answer whose work panics is an error for everyone waiting on it — not a wait for ever (a song "loading" for
    // good); and how long an address is good for never panics, whatever its answer says
    #[test]
    fn a_question_that_panics_answers_everyone_still() {
        let once = Arc::new(Once::<u32>::default());
        let other = once.clone();
        let waits = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            other.ask("bad", || Ok(1))
        });
        let mine = once.ask("bad", || {
            std::thread::sleep(Duration::from_millis(300));
            panic!("a shape no one expected")
        });
        assert!(mine.is_err_and(|e| kind(&e) == "shape"));
        assert!(waits.join().unwrap().is_err(), "the one waiting got the same answer");
        assert_eq!(once.ask("bad", || Ok(2)), Ok(2), "asked again: a new question");
        let secs = |v: Value| good_for(&v).as_secs();
        assert_eq!((secs(json!("inf")), secs(json!("1e400")), secs(json!(1e300)), secs(json!(-5)), secs(json!("x"))), (21_600, 21_600, 86_400, 21_600, 21_600));
        assert_eq!(secs(json!("21540")), 21_540);
    }
}
