// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Live radio (Library › Radio, Search's Radio strip): stations from radio-browser.info, a directory the community keeps
// (no key, no account). A server of its own is picked from all.api.radio-browser.info (what its terms ask), asked with
// "NetherFlow" as the name. Found by name, by tag (tag:jazz) or by country (country:IN), the popular ones first. A
// station is a page like a show's (shows.rs's fourth kind, "rd:<its id>"): Listen live, and Keep (Your stations). Its
// stream's address is asked for only as it plays (/json/url/<id>, which is how the directory counts a listen), and goes
// through the app's own door like an episode's: no length, no seeking — the engine reads it as it comes. What's sent: the
// words typed (or the tag or country picked) and this computer's address; shown: the station's name, country, tags and
// its own picture, "from radio-browser.info" beside it. The stream's own song titles (ICY) aren't read: the station's
// name is the title.
use crate::model::Track;
use crate::shows::{door_open, https_only, join, outside, s, Ep, Got, Show};
use crate::uploads::Ready;
use crate::{net, stream, App};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

pub const CREDIT: &str = "radio-browser.info";
const HEAD: [(&str, &str); 1] = [("User-Agent", "NetherFlow")];
/// The genres and countries the page offers to browse by (a press searches them: tag:…, country:…).
pub const TAGS: [&str; 12] = ["Pop", "Rock", "Jazz", "Classical", "Electronic", "Hip hop", "Lofi", "News", "Talk", "Country", "Ambient", "Reggae"];
pub const LANDS: [(&str, &str); 12] = [("United States", "US"), ("United Kingdom", "GB"), ("India", "IN"), ("Germany", "DE"), ("France", "FR"), ("Brazil", "BR"), ("Japan", "JP"), ("Spain", "ES"), ("Italy", "IT"), ("Canada", "CA"), ("Mexico", "MX"), ("Australia", "AU")];

// the directory's server this run asks (one of those all.api.radio-browser.info names, picked at random once — none that
// said to come back later; none found: the one it's known by); forgotten when it fails, so the next ask picks again
static SERVER: Mutex<Option<String>> = Mutex::new(None);
const ALL: &str = "https://all.api.radio-browser.info/json/servers";

fn server() -> String {
    let mut g = SERVER.lock().unwrap();
    g.get_or_insert_with(|| {
        // (the list itself said no a while ago: not asked, the name it's known by does)
        let all = net::behind(|| net::refused_for(ALL)).is_zero().then(|| net::get(ALL, &HEAD).ok()).flatten().and_then(|b| serde_json::from_str::<Value>(&b).ok());
        let mut names: Vec<String> = all.as_ref().and_then(Value::as_array).into_iter().flatten().map(|x| s(x, "name").to_string()).filter(|n| n.ends_with(".api.radio-browser.info") && net::refused_for(&format!("https://{n}/")).is_zero()).collect();
        names.sort();
        names.dedup();
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize);
        names.get(at % names.len().max(1)).cloned().unwrap_or_else(|| "de1.api.radio-browser.info".into())
    })
    .clone()
}

fn ask(path: &str) -> Result<Value, String> {
    let mut last = String::new();
    for _ in 0..2 {
        let url = format!("https://{}/json/{path}", server());
        let (no, sent) = (|| "the radio directory didn't answer".to_string(), std::time::Instant::now());
        // (one that said when to come back isn't asked before)
        let got = if net::refused_for(&url).is_zero() { net::get(&url, &HEAD) } else { Err(no()) };
        match got.and_then(|b| serde_json::from_str(&b).map_err(|_| no())) {
            Ok(v) => return Ok(v),
            Err(e) => last = e,
        }
        *SERVER.lock().unwrap() = None;
        if net::refused_since(&url, sent) {
            break; // ("too many requests": not asked a second time at once)
        }
    }
    Err(last)
}

// a station as the page keeps it (its card): { id, name, art, country, sub, codec, tags }
fn card(x: &Value) -> Option<Value> {
    let (id, name) = (s(x, "stationuuid"), s(x, "name").trim());
    if id.is_empty() || name.is_empty() || !outside(s(x, "url_resolved")) {
        return None;
    }
    let tags: Vec<&str> = s(x, "tags").split(',').map(str::trim).filter(|t| !t.is_empty()).take(3).collect();
    let (country, bits) = (s(x, "country").to_string(), [s(x, "codec"), ""]);
    Some(json!({ "id": id, "name": name, "art": https_only(s(x, "favicon")), "country": country, "sub": join(&[country.clone(), tags.join(", ")]), "tags": tags.join(", "), "codec": bits[0], "bitrate": x["bitrate"].as_u64().unwrap_or(0) }))
}

/// Stations for what's typed — tag:jazz, country:IN, or words of a name; nothing typed: the most listened — each as its
/// card, the same name once, most listened first.
pub fn search(arg: &str, limit: u32) -> Result<Got, String> {
    let arg = arg.trim();
    let (key, val) = arg.split_once(':').filter(|(k, _)| matches!(*k, "tag" | "country")).unwrap_or(("name", arg));
    let val = val.trim();
    let lim = (limit * 2).to_string();
    let mut p = vec![("hidebroken", "true"), ("is_hls", "false"), ("order", "clickcount"), ("reverse", "true"), ("limit", lim.as_str())];
    match (key, val.len()) {
        ("tag", _) => p.push(("tag", val)),
        ("country", 2) => p.push(("countrycode", val)),
        ("country", _) => p.push(("country", val)),
        _ if !val.is_empty() => p.push(("name", val)),
        _ => {}
    }
    let mut seen = std::collections::HashSet::new();
    let l = ask(&format!("stations/search?{}", net::query(&p)))?;
    let cards: Vec<Value> = l.as_array().into_iter().flatten().filter_map(card).filter(|c| seen.insert(s(c, "name").to_lowercase())).take(limit as usize).collect();
    Ok(Got::Cards(Arc::new(cards)))
}

// a station's track: what plays it (its card's id and codec in `ep`, as an address of its own — "radio:<id>|<codec>")
fn track_of(v: &Value) -> Track {
    let country = s(v, "country");
    Track { id: format!("rd:{}", s(v, "id")), title: s(v, "name").into(), artist: if country.is_empty() { "Live radio".into() } else { country.into() }, album: "Live radio".into(), art: s(v, "art").into(), about: s(v, "tags").into(), ep: format!("radio:{}|{}", s(v, "id"), s(v, "codec")), no_save: true, ..Default::default() }
}

/// A station's card, from the track playing (the player's "Go to station").
pub fn card_of(t: &Track) -> Value {
    let (id, codec) = t.ep.strip_prefix("radio:").and_then(|r| r.split_once('|')).unwrap_or(("", ""));
    json!({ "id": id, "name": t.title, "art": t.art, "country": if t.artist == "Live radio" { "" } else { t.artist.as_str() }, "sub": t.artist, "codec": codec })
}

/// A station's page, made from its card (no ask of the internet): one stream to play, live.
pub fn show_of(card: &str) -> Result<Got, String> {
    let v: Value = serde_json::from_str(card).map_err(|_| "not a station".to_string())?;
    if s(&v, "id").is_empty() {
        return Err("not a station".into());
    }
    let about = join(&[s(&v, "tags").to_string(), s(&v, "codec").to_string(), Some(v["bitrate"].as_u64().unwrap_or(0)).filter(|b| *b > 0).map(|b| format!("{b} kbps")).unwrap_or_default()]);
    let eps = Arc::new(vec![Ep { t: track_of(&v), mime: mime_of(s(&v, "codec")).into(), ..Default::default() }]);
    Ok(Got::Show(Arc::new(Show { name: s(&v, "name").into(), by: s(&v, "sub").into(), art: s(&v, "art").into(), about, eps, stream_only: true, ..Default::default() })))
}

// what a station's sound is, by what the directory says of its codec (an MP3 when it says nothing)
fn mime_of(codec: &str) -> &'static str {
    let c = codec.to_ascii_lowercase();
    if c.contains("aac") {
        "audio/aac"
    } else if c.contains("ogg") || c.contains("opus") || c.contains("vorbis") {
        "audio/ogg"
    } else if c.contains("flac") {
        "audio/flac"
    } else {
        "audio/mpeg"
    }
}

// the stream's address, asked for as it plays (the directory counts it as a listen) — `alone`: tried again by itself, its line
// broken off: the one it was told last, not a listen more
fn resolve(id: &str, alone: bool) -> Result<String, String> {
    static LAST: Mutex<(String, String)> = Mutex::new((String::new(), String::new())); // (the station's id, its address)
    if let Some(l) = Some(LAST.lock().unwrap().clone()).filter(|l| alone && l.0 == id) {
        return Ok(l.1);
    }
    let j = ask(&format!("url/{}", net::enc(id)))?;
    let url = Some(s(&j, "url").to_string()).filter(|u| outside(u)).ok_or("the station has no stream")?;
    *LAST.lock().unwrap() = (id.into(), url.clone());
    Ok(url)
}

impl App {
    /// A station starts (main.rs's load_song): its address asked for on a thread of its own, then played through the app's
    /// door as the stream of a song is — the song before stopped meanwhile.
    pub(crate) fn station_load(&mut self, t: &Track) {
        self.load += 1;
        self.fs = None;
        self.eng.hold(0, 0.);
        self.status = "● loading".into();
        let (tx, ctx, which, door, alone) = (self.tx.clone(), self.ctx.clone(), self.load, self.door, self.radio.alone);
        let (id, codec) = t.ep.strip_prefix("radio:").and_then(|r| r.split_once('|')).map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
        std::thread::spawn(move || {
            let r = if !net::on() {
                Err("offline".to_string())
            } else {
                resolve(&id, alone).map(|url| {
                    door_open(&url);
                    let mime = mime_of(&codec);
                    Ready { url: format!("{}&live=1", stream::address(door, &url, mime)), vid: String::new(), itag: 0, mime: mime.into(), bitrate: 0, dur: 0., loud: 0. }
                })
            };
            let _ = tx.send(crate::Msg::Stream(which, 0., r));
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a station's card keeps what the page shows; one with no name or no stream is none; its page is one live stream
    #[test]
    fn a_station_is_a_page_with_one_live_stream() {
        let x = json!({ "stationuuid": "u-1", "name": " Moon FM ", "url_resolved": "https://radio.example/live", "favicon": "http://x.example/f.png", "country": "India", "tags": "lofi, chill,,jazz,blues", "codec": "AAC+", "bitrate": 64 });
        let c = card(&x).unwrap();
        assert_eq!((s(&c, "name"), s(&c, "art"), s(&c, "sub")), ("Moon FM", "", "India | lofi, chill, jazz"));
        assert!(card(&json!({ "stationuuid": "u-2", "name": "", "url_resolved": "https://radio.example/live" })).is_none());
        assert!(card(&json!({ "stationuuid": "u-3", "name": "Home", "url_resolved": "http://127.0.0.1:8000/live" })).is_none());
        let Ok(Got::Show(sh)) = show_of(&c.to_string()) else { panic!("no page") };
        let t = &sh.eps[0].t;
        assert_eq!((t.id.as_str(), t.ep.as_str(), t.dur, t.no_save, sh.eps[0].mime.as_str()), ("rd:u-1", "radio:u-1|AAC+", 0., true, "audio/aac"));
        assert_eq!(card_of(t)["id"], "u-1");
        assert_eq!(mime_of(""), "audio/mpeg");
    }
}
