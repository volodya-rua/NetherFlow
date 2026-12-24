// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A playlist's link, as the page makes and reads it (index.html: "share a playlist"). Its songs, deflated: the
// catalogue's by their ids (looked up in the sharer's store), an upload's by its video id with its name and length, a
// song with neither (a file's, one not matched yet) by its name, artist and length. The short link: those songs
// sealed here with a key made for the link that's only in the link, and kept on NetherFlow's own relay, which can't
// read them. The relay out of reach: the long link — the songs in the link itself, nothing kept anywhere.
use super::pack::{b64url, code, deflate, inflate, open, random, seal, sha256hex, unb64};
use crate::model::Track;
use crate::net;
use serde_json::{json, Value};

pub const SHARE_URL: &str = "https://volodya-rua.github.io/NetherFlow/p/#";
const SHARE_STORE: &str = "https://netherflow-relay.netherflow.workers.dev/s/";
/// Characters of link a code holds: about version 33, still easy for a phone camera to read off a screen.
pub const QR_MAX: usize = 2000;
/// The alphabet of a room's code and of a playlist's made together (no 0, 1, I, L, O).
pub const ABC: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

/// What a link of the app's page is.
#[derive(Debug, PartialEq)]
pub enum Kind {
    /// A Listen together room's: its code.
    Together(String),
    /// A playlist edited together: its code.
    Collab(String),
    /// A short link: its id on the relay, its key.
    Short(String, String),
    /// A long link: its songs, packed, in it.
    Long(String),
}

/// What comes after the # of a link to the app's page (the page's SHARE_LINK); None: not one of its links.
pub fn after_hash(link: &str) -> Option<&str> {
    const P: &str = "https://volodya-rua.github.io/netherflow/p";
    let l = link.trim();
    let rest = l.get(P.len()..).filter(|_| l[..P.len()].eq_ignore_ascii_case(P))?;
    let h = rest.strip_prefix('/').unwrap_or(rest).strip_prefix('#')?;
    (!h.is_empty() && h.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))).then_some(h)
}

pub fn kind(link: &str) -> Option<Kind> {
    let h = after_hash(link)?;
    let code = |s: &str, n: usize| (s.len() == n && s.bytes().all(|c| c.is_ascii_alphanumeric())).then(|| s.to_uppercase());
    if let Some(c) = h.get(..2).filter(|p| p.eq_ignore_ascii_case("t.")).and_then(|_| code(&h[2..], 9)) {
        return Some(Kind::Together(c));
    }
    if let Some(c) = h.get(..2).filter(|p| p.eq_ignore_ascii_case("e.")).and_then(|_| code(&h[2..], 16)) {
        return Some(Kind::Collab(c));
    }
    // (#s.<12 letters and digits>.<the key: 22 of base64>)
    if let Some((id, key)) = h.strip_prefix("s.").and_then(|r| r.split_once('.')) {
        if id.len() == 12 && id.bytes().all(|c| c.is_ascii_alphanumeric()) && key.len() == 22 && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
            return Some(Kind::Short(id.into(), key.into()));
        }
    }
    Some(Kind::Long(h.into()))
}

/// The page's hash36: a short name for a line of text.
pub fn hash36(s: &str) -> String {
    let mut h = 0i32;
    for c in s.chars() {
        h = h.wrapping_mul(31).wrapping_add(c.encode_utf16(&mut [0; 2])[0] as i32);
    }
    let (mut n, mut out) = (h as u32, Vec::new());
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

// a number as the page writes it into a line (24, not 24.0)
fn num(n: f64) -> String {
    if n.fract() == 0. && n.abs() < 1e15 { format!("{}", n as i64) } else { n.to_string() }
}

/// A song known only by its name, artist and length (the page's pendingTrack): its upload is looked for as it starts.
pub fn pending(title: &str, artist: &str, dur: f64) -> Track {
    Track { id: format!("q:{}", hash36(&format!("{title}|{artist}|{}", num(dur)))), title: title.into(), artist: artist.into(), dur, ..Default::default() }
}

/// A song found on YouTube or YouTube Music, as a link names it (the page's ytmToTrack).
pub fn upload(vid: &str, title: &str, artist: &str, dur: f64) -> Track {
    Track { id: format!("yt:{vid}"), yt: vid.into(), title: title.into(), artist: artist.into(), album: "YouTube Music".into(), art: format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"), dur, ..Default::default() }
}

// a song as a link carries it
fn song(t: &Track) -> Option<Value> {
    let d = t.dur.round() as u64;
    if let Some(v) = t.id.strip_prefix("yt:") {
        return Some(json!([if t.yt.is_empty() { v } else { &t.yt }, t.title, t.artist, d]));
    }
    if let Some(n) = t.id.parse::<u64>().ok().filter(|n| *n > 0) {
        return Some(json!(n));
    }
    // (not the catalogue's, not an upload: a file's song, one not matched yet — by its name, matched where the link's opened)
    (!t.title.is_empty()).then(|| json!(["", t.title, t.artist, d]))
}

/// The page's own JSON for a list: { n, s, t } and what's extra (`,"o":1`: a song's own link; `,"b":1`: a blend's).
pub fn line(name: &str, store: &str, tracks: &[Track], extra: &str) -> String {
    let t: Vec<Value> = tracks.iter().filter_map(song).collect();
    format!("{{\"n\":{},\"s\":{},\"t\":{}{extra}}}", json!(name), json!(store), json!(t))
}

/// A list packed for a link.
pub fn packed(name: &str, store: &str, tracks: &[Track], extra: &str) -> Vec<u8> {
    deflate(line(name, store, tracks, extra).as_bytes())
}

/// The long link: the songs in the link itself.
pub fn long_link(z: &[u8]) -> String {
    format!("{SHARE_URL}{}", b64url(z))
}

/// A song in a link that was read.
#[derive(Debug, PartialEq, Clone)]
pub enum Song {
    /// The catalogue's, by its id.
    Apple(u64),
    /// An upload (yt: its video id) or, with none, a song by its name.
    Named { yt: String, title: String, artist: String, dur: f64 },
}

/// A link's list, read and checked (anyone can make a link).
#[derive(Debug, PartialEq, Clone)]
pub struct Read {
    pub name: String,
    pub store: String,
    pub blend: bool,
    /// A song's own link (Discord's button): played, not made into a playlist.
    pub one: bool,
    pub songs: Vec<Song>,
}

/// What a link's packed songs hold: its first 5,000 songs at most (a link's catalogue songs are looked up 150 at a time —
/// a link of a few MB would be thousands of asks), each a day long at most. None: cut short or broken (or it would unpack
/// to more than 4 MB).
pub fn unpacked(z: &[u8]) -> Option<Read> {
    let v: Value = serde_json::from_slice(&inflate(z, 4_000_000)?).ok()?;
    v.as_object()?;
    let cut = |v: &Value, n: usize| v.as_str().map(str::to_string).or_else(|| v.as_f64().map(num)).unwrap_or_default().chars().take(n).collect::<String>();
    let t = v["t"].as_array().cloned().unwrap_or_default();
    let songs: Vec<Song> = t
        .iter()
        .filter_map(|x| match x {
            Value::Array(a) => {
                let (yt, title) = (a.first().and_then(Value::as_str).unwrap_or("-"), cut(a.get(1).unwrap_or(&Value::Null), 300));
                let ok = (yt.len() == 11 && yt.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')) || (yt.is_empty() && !title.is_empty());
                ok.then(|| Song::Named { yt: yt.into(), title, artist: cut(a.get(2).unwrap_or(&Value::Null), 300), dur: a.get(3).and_then(Value::as_f64).unwrap_or(0.).clamp(0., 86_400.) })
            }
            Value::Number(n) => n.as_u64().filter(|n| *n > 0 && *n <= 9_007_199_254_740_991).map(Song::Apple),
            _ => None,
        })
        .take(5000)
        .collect();
    let name = Some(cut(&v["n"], 80)).filter(|n| !n.is_empty()).unwrap_or("Shared playlist".into());
    let store = v["s"].as_str().filter(|s| s.len() == 2 && s.bytes().all(|c| c.is_ascii_uppercase())).unwrap_or("").to_string();
    Some(Read { name, store, blend: v["b"] == 1, one: v["o"] == 1 && t.len() == 1, songs })
}

/// Apple's songs by their ids, from one store (150 asked at a time, as the page asks): those it still has.
pub fn lookup(ids: &[u64], store: &str) -> Vec<Track> {
    crate::search::asked();
    let mut out = Vec::new();
    for part in ids.chunks(150) {
        let ids = part.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        let url = format!("https://itunes.apple.com/lookup?{}", net::query(&[("id", &ids), ("country", store)]));
        let found: Value = net::get(&url, &[]).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        out.extend(found["results"].as_array().into_iter().flatten().filter(|v| v["wrapperType"] == "track").filter_map(crate::library::track_from));
    }
    out
}

/// A read link's songs as the app's (the page's importPlaylistNow, fill): Apple's looked up in the link's store, an
/// upload as it is, a song by its name waiting to be matched as it plays; in the link's order, those Apple no longer
/// has left out.
// ponytail: a song by its name isn't matched to one the library already has (the page's own(k)); the matcher as it plays does it
pub fn tracks(r: &Read) -> Vec<Track> {
    let ids: Vec<u64> = r.songs.iter().filter_map(|s| if let Song::Apple(n) = s { Some(*n) } else { None }).collect();
    let apple = if ids.is_empty() { Vec::new() } else { lookup(&ids, if r.store.is_empty() { crate::search::country() } else { &r.store }) };
    r.songs
        .iter()
        .filter_map(|s| match s {
            Song::Apple(n) => apple.iter().find(|t| t.id == n.to_string()).cloned(),
            Song::Named { yt, title, artist, dur } if !yt.is_empty() => Some(upload(yt, title, artist, *dur)),
            Song::Named { title, artist, dur, .. } => Some(pending(title, artist, *dur)),
        })
        .collect()
}

/// The most of these songs a code can hold (its link at most QR_MAX long: the long link, as the relay out of reach
/// leaves it), and that link — the page's halving search.
pub fn fit_qr(name: &str, store: &str, tracks: &[Track], extra: &str) -> (usize, String) {
    let link = |n: usize| long_link(&packed(name, store, &tracks[..n], extra));
    let (mut lo, mut hi) = (1, tracks.len().saturating_sub(1).max(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if link(mid).len() <= QR_MAX {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    (lo, link(lo.min(tracks.len())))
}

/// A short link made: its id on the relay, its key, its delete token (kept on this device: Stop sharing).
pub struct Made {
    pub id: String,
    pub key: String,
    pub del: String,
}

impl Made {
    pub fn link(id: &str, key: &str) -> String {
        format!("{SHARE_URL}s.{id}.{key}")
    }
}

/// These packed songs put on the relay (None: it didn't take them, or they're more than it keeps: 256 KB).
pub fn put_short(z: &[u8]) -> Option<Made> {
    if z.len() > 256 * 1024 - 64 {
        return None;
    }
    let (id, raw, del) = (code("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789", 12), random(16), b64url(&random(16)));
    let body = seal(&raw, z);
    let r = net::ask("PUT", &format!("{SHARE_STORE}{id}"), &[("Content-Type", "application/octet-stream"), ("X-Delete-Hash", &sha256hex(del.as_bytes()))], &body, "", 8);
    (r.ok()?.0 == 201).then(|| Made { id, key: b64url(&raw), del })
}

/// A short link's copy deleted from the relay (true: gone — now, or already).
pub fn delete_short(id: &str, del: &str) -> bool {
    matches!(net::ask("DELETE", &format!("{SHARE_STORE}{id}"), &[("X-Delete-Token", del)], &[], "", 8), Ok((204 | 404, ..)))
}

/// A link's list: a short link's from the relay, opened with the link's own key; a long one's from the link.
/// Err: "gone" (the relay no longer has it), "fetch failed" (it couldn't be reached), "broken".
pub fn read(link: &str) -> Result<Read, String> {
    let z = match kind(link) {
        Some(Kind::Short(id, key)) => {
            let (status, _, body) = net::ask("GET", &format!("{SHARE_STORE}{id}"), &[], &[], "", 12).map_err(|_| "fetch failed")?;
            match status {
                200 => open(&unb64(&key).ok_or("broken")?, &body).ok_or("broken")?,
                404 => return Err("gone".into()),
                _ => return Err("fetch failed".into()),
            }
        }
        Some(Kind::Long(z)) => unb64(&z).ok_or("broken")?,
        _ => return Err("broken".into()),
    };
    unpacked(&z).ok_or("broken".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn songs() -> Vec<Track> {
        vec![
            Track { id: "1440833098".into(), title: "Apple one".into(), artist: "A".into(), dur: 215.4, ..Default::default() },
            Track { id: "yt:dQw4w9WgXcQ".into(), yt: "dQw4w9WgXcQ".into(), title: "Never \"gonna\" \\ give".into(), artist: "Rick Astley".into(), dur: 212.6, ..Default::default() },
            pending("नया गीत", "परीक्षक", 24.),
        ]
    }

    // (the values: worked out with the page's own code — shareLink, shortLink, readShareLink, hash36 — in node)
    #[test]
    fn a_link_is_the_pages_link() {
        const LINE: &str = r#"{"n":"Road songs","s":"IN","t":[1440833098,["dQw4w9WgXcQ","Never \"gonna\" \\ give","Rick Astley",213],["","नया गीत","परीक्षक",24]]}"#;
        const LONG: &str = "https://volodya-rua.github.io/NetherFlow/p/#Hci_CoJQFAfgV7n85jP4b1C3xhZBlwKvg6hcpFDoihIR9AKN0gscIVpqa-tZzqMEjt93QYcYWV_WyvadsSBYxNgmIAyIczcInND3nSikHHU6BVO0M_sqBSFpxuakNEzfdaWG0lqZdmxAyNrqoDZ2ODZnkOf6BeUAQfgp_Bb-KeGHLDdhXvcl_Fk5y3IX_grPIC8oiusf";
        // what this app writes into a link is, byte for byte, what the page writes
        assert_eq!(line("Road songs", "IN", &songs(), ""), LINE);
        assert_eq!(line(&songs()[1].title, "IN", &songs()[1..2], ",\"o\":1"), r#"{"n":"Never \"gonna\" \\ give","s":"IN","t":[["dQw4w9WgXcQ","Never \"gonna\" \\ give","Rick Astley",213]],"o":1}"#);
        assert_eq!(songs()[2].id, "q:1wnta7s");
        // the page's own long link, read here
        let want = Read { name: "Road songs".into(), store: "IN".into(), blend: false, one: false, songs: vec![Song::Apple(1440833098),
            Song::Named { yt: "dQw4w9WgXcQ".into(), title: "Never \"gonna\" \\ give".into(), artist: "Rick Astley".into(), dur: 213. }, Song::Named { yt: "".into(), title: "नया गीत".into(), artist: "परीक्षक".into(), dur: 24. }] };
        assert_eq!(read(LONG).unwrap(), want);
        // one made here: read back the same
        let z = packed("Road songs", "IN", &songs(), "");
        assert_eq!(read(&long_link(&z)).unwrap(), want);
        assert!(unpacked(&packed("One", "IN", &songs()[1..2], ",\"o\":1")).unwrap().one);
        // a short link's copy as the page seals it (AES-GCM, its key of 16 bytes in the link): opened here
        let body: Vec<u8> = (0..BODY.len() / 2).map(|i| u8::from_str_radix(&BODY[i * 2..i * 2 + 2], 16).unwrap()).collect();
        assert_eq!(unpacked(&open(&unb64("EBESExQVFhcYGRobHB0eHw").unwrap(), &body).unwrap()).unwrap(), want);
        // what anyone could put in a link: checked
        let odd = deflate(br#"{"n":"","s":"in","t":[0,-4,1.5,"x",["short","a","b",1],["","","b",1],["","Named","",null],[],12],"b":1}"#);
        let r = unpacked(&odd).unwrap();
        assert_eq!((r.name.as_str(), r.store.as_str(), r.blend, r.one), ("Shared playlist", "", true, false));
        assert_eq!(r.songs, vec![Song::Named { yt: "".into(), title: "Named".into(), artist: "".into(), dur: 0. }, Song::Apple(12)]);
        assert!(unpacked(b"not deflate at all").is_none() && read("https://volodya-rua.github.io/NetherFlow/p/#AAAA").is_err());
    }
    const BODY: &str = "6465666768696a6b6c6d6e6f9d8b34c2434807bb8e9a2fc69eba19afa490a71d27df32dcdc52226cd2e17e5cc7f152e54870de4ddebfa39cd5a6015799333738382df8a547da4f9f93af798e4a4b6eac833b88ee2c663620fb2a3694a76458118259600783d9196f4cf6840564c5d1ac8e300522d663b40d56798e542e6f345632f11f946900c0c73817da42330385fffb8defa2c6c2a68f1221f1b0affcaf27dc97451faa7e301015471ced45eb79d36485";

    // too many songs for one code: the most that fit (one more and it's too long), in the long link
    #[test]
    fn the_code_holds_what_fits() {
        let many: Vec<Track> = (0..400).map(|i| pending(&format!("A song with a long name, number {i}"), "Some artist", 200. + i as f64)).collect();
        let (n, link) = fit_qr("Big", "IN", &many, "");
        assert!(n > 10 && n < 400 && link.len() <= QR_MAX, "{n}");
        assert_eq!(link, long_link(&packed("Big", "IN", &many[..n], "")));
        assert!(long_link(&packed("Big", "IN", &many[..n + 1], "")).len() > QR_MAX);
        assert!(super::super::qr::qr(&link).is_some());
    }

    // anyone's link of 6,000 songs: its first 5,000 read (to be looked up 150 at a time: 34 asks); a song a day long at most
    #[test]
    fn a_link_holds_5000_songs_at_most() {
        let t: Vec<Value> = (1..=6000u64).map(|n| json!(n)).collect();
        let r = unpacked(&deflate(json!({ "n": "Huge", "s": "IN", "t": t }).to_string().as_bytes())).unwrap();
        assert_eq!((r.songs.len(), r.songs.first(), r.songs.last()), (5000, Some(&Song::Apple(1)), Some(&Song::Apple(5000))));
        let r = unpacked(&deflate(br#"{"t":[["","Long one","A",1e300],["","Backwards","B",-5]]}"#)).unwrap();
        assert_eq!(r.songs.iter().map(|s| if let Song::Named { dur, .. } = s { *dur } else { -1. }).collect::<Vec<_>>(), [86_400., 0.]);
    }

    #[test]
    fn link_shapes() {
        let k = |s: &str| kind(&format!("https://volodya-rua.github.io/NetherFlow/p/#{s}"));
        assert_eq!(k("t.abcDEF234"), Some(Kind::Together("ABCDEF234".into())));
        assert_eq!(k("e.ABCDEFGHJKMNPQRS"), Some(Kind::Collab("ABCDEFGHJKMNPQRS".into())));
        assert_eq!(k("s.Ab3dEf6hIj9L.EBESExQVFhcYGRobHB0eHw"), Some(Kind::Short("Ab3dEf6hIj9L".into(), "EBESExQVFhcYGRobHB0eHw".into())));
        assert_eq!(k("Hci_CoJQ-x"), Some(Kind::Long("Hci_CoJQ-x".into())));
        // (a code a letter short, a key a letter short: not a room's, not a short link — read as a long one, which then fails)
        assert_eq!(k("t.ABCDEFGH"), Some(Kind::Long("t.ABCDEFGH".into())));
        assert_eq!(k("s.Ab3dEf6hIj9L.short"), Some(Kind::Long("s.Ab3dEf6hIj9L.short".into())));
        assert_eq!(kind("  HTTPS://Volodya-Rua.github.io/netherflow/p#t.ABCDEFGHJ "), Some(Kind::Together("ABCDEFGHJ".into())));
        for not in ["https://volodya-rua.github.io/NetherFlow/p/#", "https://volodya-rua.github.io/NetherFlow/p/#a b", "https://volodya-rua.github.io/NetherFlow/", "https://example.com/NetherFlow/p/#abc", "crystal clear", "", "héllo wörld, a long line that is no link at all and has no # in it"] {
            assert_eq!(kind(not), None, "{not}");
        }
        assert_eq!(Made::link("Ab3dEf6hIj9L", "EBESExQVFhcYGRobHB0eHw"), "https://volodya-rua.github.io/NetherFlow/p/#s.Ab3dEf6hIj9L.EBESExQVFhcYGRobHB0eHw");
        assert_eq!(hash36(""), "0");
    }
}
