// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's own door to a song's stream (the shell's local server, its /_fs/media as it is there): the sound engine
// opens http://127.0.0.1:<port>/_fs/media?u=<the stream's address>&m=<its kind>, and this fetches the stream a megabyte
// at a time (a megabyte comes at once; one long answer is slowed to the song's own speed) — the first part a quarter of
// one, so the sound starts sooner — and hands it over in the ranges the engine asks for: a part that fails asked for
// again, half of it after a timeout. An episode's host is passed straight through (shows.rs). A song the engine lets go
// has its requests here cut (engine.rs), so one stalled on its host never holds the next up. No server of ours is in
// the way: this runs inside the app, on this computer only (127.0.0.1, a port of the system's choosing, never the
// current app's 41739), opens only to the app itself (a key made at each start), and fetches only from YouTube's own
// stream hosts, Audius's, and the episode's or station's playing — the catalogue's 30-second previews never.
//
// Instant start (the shell's kept starts, as they are there): a song's first 256 KB, kept — the next song's fetched
// ahead, the one playing's taken from its stream's own first part — so it starts the moment it's played, the rest from
// its address as it plays. Kept on this device while Settings › Instant start is on (the last 100: about 25 MB, in the
// profile's "heads" folder, never synced); the next two songs' in memory too, kept or not.
use crate::net;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

type Range = Option<(u64, Option<u64>)>;
const PART: u64 = 1 << 20;
const HEAD: u64 = 256 * 1024;
const KEPT: usize = 100;

#[derive(Default)]
struct Heads {
    dir: Option<PathBuf>, // (where they're kept: none, none kept)
    on: bool,             // (Settings › Instant start)
    era: u64,             // (each clear a new one: a song asked for before it isn't kept after it)
    mem: Vec<(String, u64, Vec<u8>)>, // (the next songs' starts, two at most: its id, its stream's whole length, the start)
}

fn heads() -> &'static Mutex<Heads> {
    static H: OnceLock<Mutex<Heads>> = OnceLock::new();
    H.get_or_init(Default::default)
}

/// Instant start: where the starts are kept (the profile's own folder), and whether they are (Settings › Instant start).
pub fn instant(dir: Option<PathBuf>, on: bool) {
    let mut h = heads().lock().unwrap();
    (h.dir, h.on) = (dir, on);
}

/// Kept song starts › Clear, and Instant start › Off: every start deleted, and nothing asked for before kept after.
pub fn forget_starts() {
    let mut h = heads().lock().unwrap();
    (h.era, h.mem) = (h.era + 1, Vec::new());
    for e in h.dir.as_ref().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(e.path());
    }
}

/// How many songs' starts are kept on this device; how many songs started from one (kept, or fetched ahead) this run.
pub fn starts_kept() -> (usize, u32) {
    let h = heads().lock().unwrap();
    (h.dir.as_ref().and_then(|d| std::fs::read_dir(d).ok()).map_or(0, |r| r.flatten().count()), STARTED.load(std::sync::atomic::Ordering::Relaxed))
}
static STARTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

// a video's id: eleven of its letters (nothing else names a file here)
fn vid_ok(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A song's start is here: in memory, or kept on this device.
pub fn has_start(id: &str) -> bool {
    let h = heads().lock().unwrap();
    h.mem.iter().any(|m| m.0 == id) || (h.on && vid_ok(id) && h.dir.as_ref().is_some_and(|d| d.join(id).exists()))
}

fn start_of(id: &str) -> Option<(u64, Vec<u8>)> {
    let h = heads().lock().unwrap();
    let (total, mut head) = match h.mem.iter().find(|m| m.0 == id) {
        Some(m) => (m.1, m.2.clone()),
        None => {
            let b = std::fs::read(h.dir.as_ref().filter(|_| h.on && vid_ok(id))?.join(id)).ok().filter(|b| b.len() > 8)?;
            (u64::from_le_bytes(b[..8].try_into().unwrap()), b[8..].to_vec())
        }
    };
    netherflow_sound::unedited(&mut head); // (as part_flow's: this one fetched ahead, or kept by an earlier version)
    Some((total, head))
}

// a start: in memory when it's the next song's; on this device while Instant start is on (the newest 100)
fn keep_start(id: &str, total: u64, head: &[u8], era: u64, ahead: bool) {
    let mut h = heads().lock().unwrap();
    if h.era != era || !vid_ok(id) || head.is_empty() {
        return;
    }
    if ahead {
        h.mem.retain(|m| m.0 != id);
        h.mem.push((id.to_string(), total, head.to_vec()));
        if h.mem.len() > 2 {
            h.mem.remove(0);
        }
    }
    let Some(dir) = h.dir.clone().filter(|_| h.on) else { return };
    drop(h); // (the file's work outside the lock: a slow disk holds no one's start)
    if dir.join(id).exists() || std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut v = total.to_le_bytes().to_vec();
    v.extend_from_slice(head);
    // (written aside, then named: never read half written; cleared meanwhile: not kept)
    let tmp = dir.join(format!("{id}.{}", number()));
    let wrote = std::fs::write(&tmp, v).is_ok();
    let h = heads().lock().unwrap(); // (held for the naming only: a Clear can't come between)
    let named = wrote && h.era == era && std::fs::rename(&tmp, dir.join(id)).is_ok();
    drop(h);
    if !named {
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut all: Vec<_> = rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        if all.len() > KEPT {
            all.sort();
            for (_, p) in &all[..all.len() - KEPT] {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

// a kept start that isn't its stream's after all (re-encoded since): dropped, and the song asked for afresh
fn drop_start(id: &str) {
    let mut h = heads().lock().unwrap();
    h.mem.retain(|m| m.0 != id);
    if let Some(d) = h.dir.as_ref().filter(|_| vid_ok(id)) {
        let _ = std::fs::remove_file(d.join(id));
    }
}

/// The next song's start, fetched ahead (on the thread that found it): its first 256 KB in one request — none when it's
/// here already, or its bytes are still in memory (played this run: Kept), nor while YouTube rests from this connection.
pub fn fetch_start(id: &str, url: &str) {
    let era = heads().lock().unwrap().era;
    if !vid_ok(id) || !host_ok(url) || has_start(id) || enough(url) {
        return;
    }
    let mem = kept().0.lock().unwrap().get(&key_of(url, id)).and_then(|k| Some((k.total?, k.have.iter().find(|h| h.0 == 0)?.1.iter().take(HEAD as usize).copied().collect::<Vec<u8>>())));
    if let Some((total, b)) = mem {
        return keep_start(id, total, &b, era, true);
    }
    if net::resting() {
        return;
    }
    match net::part(url, 0, HEAD - 1) {
        Ok((206, Some(total), b)) => keep_start(id, total, &b, era, true),
        Ok((429, ..)) => too_many(url),
        _ => {}
    }
}

/// A song's stream just found, pressed or about to be: its first 256 KB asked for at once, on a thread of its own — the
/// engine, asking a moment later, takes them as they come (Open), whatever the quality. `best`: it's the best one, whose
/// start may be kept. `part`: how far into it it's to be carried on from (0: its start), the half megabyte round there
/// asked for too. Asked by what nobody's waiting for (net::behind): so are these, and not while YouTube rests.
pub fn warm(id: &str, url: &str, part: f64, best: bool) {
    if !url.contains(".googlevideo.com/") || !host_ok(url) || best && part <= 0. && has_start(id) || net::unwaited() && net::resting() {
        return;
    }
    let (id, url) = (id.to_string(), url.to_string());
    std::thread::spawn(net::as_here(move || {
        let open = Open::new(&url, &id);
        let url = std::cell::RefCell::new(url);
        let get = |a, z| open.get(&|a, z, t: Tee| part_anew(&url, &id, a, z, t), a, z, &mut |_, _, _| {});
        let total = match start_of(&id).filter(|_| best) {
            Some((total, head)) => {
                open.start_here(&head);
                Some(total)
            }
            None => get(0, HEAD - 1).ok().and_then(|r| r.1),
        };
        // (from a little before it: the engine starts at the piece the moment is in, ten seconds of it at most)
        if let Some(total) = total.filter(|_| part > 0.) {
            let from = ((total as f64 * part) as u64).saturating_sub(HEAD / 4 * 3).max(HEAD);
            if from < total {
                let _ = get(from, (from + 2 * HEAD).min(total) - 1);
            }
        }
    }));
}

// the door's own: the addresses handed over for songs played from their kept start (late_address; None till it's
// found), the addresses let go (cut: refused from then on), and the requests being answered — each one's address's
// number, its own, and a copy of its socket (cut shuts it)
// ponytail: the numbers let go stay for the run (8 bytes a song)
#[derive(Default)]
struct Door {
    late: HashMap<u64, Option<String>>,
    cut: std::collections::HashSet<u64>,
    live: Vec<(u64, u64, TcpStream)>,
}

fn door() -> &'static (Mutex<Door>, Condvar) {
    static D: OnceLock<(Mutex<Door>, Condvar)> = OnceLock::new();
    D.get_or_init(Default::default)
}

// a number of its own for each address (its "n") and each request
fn number() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn number_of(address: &str) -> Option<u64> {
    address.split_once("/_fs/media?")?.1.split('&').find_map(|kv| kv.strip_prefix("n="))?.parse().ok()
}

/// A song whose start is kept, its address not found yet: the address the engine opens — its start played at once, the
/// rest once the address is handed over (hand_over; 15 s at most). The address, and its token.
pub fn late_address(port: u16, mime: &str, id: &str) -> (String, String) {
    let n = number();
    door().0.lock().unwrap().late.insert(n, None);
    (format!("http://127.0.0.1:{port}/_fs/media?{}", net::query(&[("k", key()), ("m", mime.split(';').next().unwrap_or("").trim()), ("id", id), ("n", &n.to_string()), ("w", "1")])), n.to_string())
}

/// The address found for a song played from its kept start ("": none — its stream ends with its start). Its song let
/// go meanwhile: not kept.
pub fn hand_over(token: &str, url: &str) {
    let (m, cv) = door();
    let mut g = m.lock().unwrap();
    if let Some(u) = token.parse().ok().and_then(|n: u64| g.late.get_mut(&n)) {
        *u = Some(url.to_string());
    }
    cv.notify_all();
}

// an address handed over for a song played from its kept start: waited for, 15 s at most; kept while the engine has
// the song (asked again for a seek), dropped once it lets it go (cut)
fn late_url(n: u64) -> Option<String> {
    let (m, cv) = door();
    let until = Instant::now() + Duration::from_secs(15);
    let mut g = m.lock().unwrap();
    loop {
        match g.late.get(&n) {
            None => return None, // (let go)
            Some(Some(u)) => return Some(u.clone()).filter(|u| !u.is_empty()),
            Some(None) => {}
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        g = cv.wait_timeout(g, left).unwrap().0;
    }
}

/// A player of the sound engine let go of `old` (another song loaded, or stopped: engine.rs) and was given `now` (""
/// when stopped): `old`'s requests here cut — one stalled on its host no longer holds the next song up: the engine's
/// read ends at once — and refused from then on, its handed-over address dropped; `now` taken again if it was let go
/// before (played again after a TV, say).
pub fn cut(old: &str, now: &str) {
    let (m, cv) = door();
    let mut g = m.lock().unwrap();
    if let Some(n) = number_of(now) {
        g.cut.remove(&n);
    }
    let Some(n) = number_of(old).filter(|_| old != now) else { return };
    g.cut.insert(n);
    g.late.remove(&n);
    for l in g.live.iter().filter(|l| l.0 == n) {
        let _ = l.2.shutdown(std::net::Shutdown::Both);
    }
    cv.notify_all();
}

/// Whether the door can still give `address`'s whole stream: a song played from its kept start can't once it's been
/// let go (cut drops the address handed over for it) — coming back (from a TV: cast.rs), it's asked for anew.
pub fn whole(address: &str) -> bool {
    address.contains("&u=") || number_of(address).is_none_or(|n| door().0.lock().unwrap().late.contains_key(&n))
}

// a request being answered: its socket's copy let go when it's done
struct Live(u64);

impl Drop for Live {
    fn drop(&mut self) {
        door().0.lock().unwrap().live.retain(|l| l.1 != self.0);
    }
}

fn key() -> &'static str {
    static K: OnceLock<String> = OnceLock::new();
    K.get_or_init(|| {
        // (not a secret from this computer's owner: only so that nothing else on it — a page in a browser, say — can ask)
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let here = &t as *const u128 as usize as u128;
        format!("{:x}", (t ^ (std::process::id() as u128) << 64 ^ here.rotate_left(29)).wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835))
    })
}

/// The door opened; its port.
pub fn start() -> std::io::Result<u16> {
    let l = TcpListener::bind(("127.0.0.1", 0))?;
    let port = l.local_addr()?.port();
    std::thread::Builder::new().name("stream door".into()).spawn(move || {
        for s in l.incoming().flatten() {
            // (no thread to be had at the moment: this one goes without its answer, and the door stays open)
            let _ = std::thread::Builder::new().spawn(move || {
                let _ = handle(s);
            });
        }
    })?;
    Ok(port)
}

/// The address the sound engine opens for a stream (a number of its own in it: cut; w=1: the door fetches the whole of
/// it ahead itself — rest —, so Windows' engine needn't: sound/src/lib.rs, by_hand).
pub fn address(port: u16, url: &str, mime: &str) -> String {
    let w = if mime.starts_with("video/") || crate::shows::door_ok(url) { "" } else { "&w=1" };
    format!("http://127.0.0.1:{port}/_fs/media?{}{w}", net::query(&[("k", key()), ("m", mime.split(';').next().unwrap_or("").trim()), ("u", url), ("n", &number().to_string())]))
}

/// The same for a found song's stream, with its video's id: its address found anew if its host stops trusting it
/// part-way (part_anew) — and the best stream's (Sound › Quality: Best) start kept as it plays, and played from when
/// it's here (Instant start: a kept start is the best stream's; another quality's id goes as v, nothing kept).
pub fn address_for(port: u16, url: &str, mime: &str, id: &str, best: bool) -> String {
    format!("{}&{}", address(port, url, mime), net::query(&[(if best { "id" } else { "v" }, id)]))
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match ((b[i + 1] as char).to_digit(16), (b[i + 2] as char).to_digit(16)) {
                (Some(h), Some(l)) => {
                    out.push((h * 16 + l) as u8);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_range(v: &str) -> Range {
    let (a, b) = v.strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()))
}

fn reply(s: &mut TcpStream, code: u16) -> std::io::Result<()> {
    let why = match code {
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        416 => "Range Not Satisfiable",
        _ => "Bad Gateway",
    };
    write!(s, "HTTP/1.1 {code} {why}\r\nContent-Type: text/plain\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")
}

// YouTube's own stream hosts, Audius's API (its uploads' streams): nothing else is fetched for anyone — not the
// catalogue's 30-second previews: a song plays whole, or says why it can't (the user's word, 28 Dec)
pub(crate) fn host_ok(url: &str) -> bool {
    url.strip_prefix("https://").and_then(|r| r.split(['/', '?', ':']).next()).is_some_and(|h| h.ends_with(".googlevideo.com") || h == "api.audius.co")
        || crate::shows::door_ok(url) // (and the episode, chapter or concert's song being played, from its own host: shows.rs)
}

// an Audius upload's file: asked whole, in one request (each ask of its address is a play counted there, as the page's
// player asks it once), and played as it comes; the parts the engine asks for given from it — the last one kept while it
// plays; one that fails is told to ahead.rs (the song from YouTube instead)
#[derive(Default)]
struct Coming {
    // (its bytes so far; its whole length once told; come to its end: whole, or given up)
    at: Mutex<(Vec<u8>, Option<u64>, Option<bool>)>,
    more: Condvar,
}

impl Coming {
    fn fetch(&self, url: &str) -> bool {
        use std::io::Read;
        let Ok((code, head, body)) = net::open(url, Some(&format!("bytes=0-{}", 1u64 << 40)), false) else { return false };
        if code == 429 {
            too_many(url);
        }
        if !matches!(code, 200 | 206) {
            return false;
        }
        let of = |k: &str| head.iter().find(|h| h.0 == k).and_then(|h| h.1.rsplit('/').next()?.trim().parse::<u64>().ok());
        let total = of("content-range").or(of("content-length").filter(|_| code == 200));
        if total.is_some_and(|t| t > 64 << 20) {
            return false;
        }
        self.at.lock().unwrap().1 = total;
        let (mut body, mut chunk) = (body.take(64 << 20), vec![0u8; 32 << 10]);
        loop {
            match body.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    self.at.lock().unwrap().0.extend_from_slice(&chunk[..n]);
                    self.more.notify_all();
                }
                Err(_) => return false,
            }
        }
        let mut g = self.at.lock().unwrap();
        let n = g.0.len() as u64;
        let whole = n > 0 && total.is_none_or(|t| n >= t);
        if whole {
            g.1 = Some(n);
        }
        whole
    }

    // bytes a..=z, handed on as they come; none to give (the download given up short of them): a 404
    fn get(&self, a: u64, z: u64, tee: Tee) -> Result<(u16, Option<u64>, Vec<u8>), String> {
        let mut g = self.at.lock().unwrap();
        loop {
            let have = g.0.len() as u64;
            let to = have.min(z.saturating_add(1));
            if let Some(t) = g.1.filter(|_| a <= have) {
                tee(a, t, &g.0[a as usize..to as usize]);
            }
            let all = g.1.is_some_and(|t| have >= t);
            if have > z || all || g.2.is_some() {
                if a < to && (have > z || all || g.2 == Some(true)) {
                    return Ok((206, g.1, g.0[a as usize..to as usize].to_vec()));
                }
                return Ok(if g.2 == Some(true) { (206, g.1, Vec::new()) } else { (404, None, Vec::new()) });
            }
            g = self.more.wait(g).unwrap();
        }
    }
}

fn audius_file(url: &str) -> Option<std::sync::Arc<Coming>> {
    use std::sync::Arc;
    static LAST: Mutex<Option<(String, Arc<Coming>)>> = Mutex::new(None);
    if crate::ahead::audius_bad(url) {
        return None; // (failed already: not asked again)
    }
    let mut last = LAST.lock().unwrap();
    if let Some(l) = last.as_ref().filter(|l| l.0 == url) {
        return Some(l.1.clone());
    }
    if !net::refused_for(url).is_zero() {
        return None; // (its host said when to come back: not asked, and nothing held against the song)
    }
    let coming = Arc::new(Coming::default());
    *last = Some((url.to_string(), coming.clone()));
    let (url, c) = (url.to_string(), coming.clone());
    std::thread::spawn(move || {
        let whole = c.fetch(&url);
        if !whole {
            crate::ahead::audius_failed(&url);
        }
        c.at.lock().unwrap().2 = Some(whole);
        c.more.notify_all();
    });
    Some(coming)
}

fn handle(mut s: TcpStream) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    // (the request's line and headers: 16 KB at most, read before its key is checked — nothing past that is read)
    let mut rd = BufReader::new(std::io::Read::take(s.try_clone()?, 16 << 10));
    let mut line = String::new();
    rd.read_line(&mut line)?;
    let target = line.split_whitespace().nth(1).unwrap_or("/").to_string();
    let mut range = None;
    loop {
        let mut h = String::new();
        if rd.read_line(&mut h)? == 0 || h.trim_end().is_empty() {
            break;
        }
        if let Some((k, v)) = h.trim_end().split_once(':') {
            if k.eq_ignore_ascii_case("range") {
                range = parse_range(v.trim());
            }
        }
    }
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let q: HashMap<String, String> = query.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (dec(k), dec(v))).collect();
    if path != "/_fs/media" || q.get("k").map(String::as_str) != Some(key()) {
        return reply(&mut s, 403);
    }
    let mime = q.get("m").map_or("audio/webm", String::as_str);
    let (id, first) = (q.get("id").map_or("", String::as_str), matches!(range, None | Some((0, None))));
    let n = q.get("n").and_then(|n| n.parse().ok()).unwrap_or(0);
    let src = match q.get("u") {
        Some(u) => Src::Url(u),
        None => Src::Late(n),
    };
    if let Src::Url(u) = src {
        if !host_ok(u) {
            return reply(&mut s, 403);
        }
    }
    // (a song's address known: its bytes shared from now on — another request reading it meanwhile not fetching on its own;
    // a music video's never kept: tens of megabytes)
    let share = !mime.starts_with("video/");
    let vid = q.get("v").map_or(id, String::as_str);
    let early = if let (Src::Url(u), true) = (src, share) { Some(Open::new(u, vid)) } else { None };
    // (its song let go — or its kept start found to be another stream's: refused at once, so the engine gives it up and
    // the app asks anew; else answered, a copy of its socket kept for cut)
    let _live = {
        let mut g = door().0.lock().unwrap();
        if g.cut.contains(&n) {
            drop(g);
            return reply(&mut s, 404);
        }
        let me = number();
        g.live.push((n, me, s.try_clone()?));
        Live(me)
    };
    // (its host silent or failing for 30 s, just now: refused at once, as a song let go is — Windows' reader, which asks
    // again by itself, would be given its start each time and wait on the rest for good; refused, the song's given up
    // and the app moves on)
    if src.url().is_some_and(|u| gave_up(&u)) {
        return reply(&mut s, 404);
    }
    // (a song is asked for again from its start: by Linux's and Android's engine at each jump as it opens it, by Windows'
    // when the computer's busy — only its first ask is a start)
    // ponytail: the numbers asked stay for the run (8 bytes a song), as the ones let go do
    let fresh = {
        static ASKED: OnceLock<Mutex<std::collections::HashSet<u64>>> = OnceLock::new();
        ASKED.get_or_init(Default::default).lock().unwrap().insert(n)
    };
    // (its start here — kept, or fetched ahead: played from it at once, the rest from its address)
    if let Some((total, head)) = Some(id).filter(|_| first && !id.is_empty()).and_then(start_of) {
        if fresh {
            STARTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        return start_then_rest(&mut s, src, mime, range.is_some(), total, &head, id, n, early);
    }
    let Some(url) = src.url() else { return reply(&mut s, 404) };
    if !host_ok(&url) {
        return reply(&mut s, 403);
    }
    // (an Audius upload's: from its file, fetched once)
    if url.starts_with("https://api.audius.co/") {
        let Some(c) = audius_file(&url) else { return reply(&mut s, 502) };
        return stream(&mut s, &|a, z, t: Tee| c.get(a, z, t), mime, range, None, None);
    }
    // (an episode, a book's chapter, a concert's song: straight through, as its host answers the engine's own range — in
    // parts, a host that ignores ranges would send its whole file for each)
    if crate::shows::door_ok(&url) {
        return through(&mut s, &url, mime, range, q.contains_key("live"), n);
    }
    let era = heads().lock().unwrap().era;
    let open = early.or_else(|| share.then(|| Open::new(&url, vid)));
    let url = std::cell::RefCell::new(url);
    let fetch = |a, z, t: Tee| part_anew(&url, vid, a, z, t);
    let get = |a, z, t: Tee| match &open {
        Some(o) => o.get(&fetch, a, z, t),
        None => fetch(a, z, t),
    };
    // (a music video from one of its parts on — mv.rs's index: its header, then that part and the rest)
    let num = |k: &str| q.get(k).and_then(|v| v.parse::<u64>().ok());
    if let Some((i, x)) = num("i").zip(num("x")).filter(|(i, x)| x >= i) {
        return stream(&mut s, &|a, z, _: Tee| skipping(&get, i, x - i, a, z), mime, range, None, None);
    }
    let whole = url.borrow().clone();
    stream(&mut s, &get, mime, range, Some(id).filter(|id| first && !id.is_empty()).map(|id| (id, era)), open.as_ref().map(|_| (whole.as_str(), vid, n)))
}

/// Bytes a..=z of a stream with `gap` of its bytes left out from `i` on — a music video from one of its parts on: its
/// header, then that part (mv.rs's index) —: those before i as they are, the rest from gap further on; its length the
/// stream's less the gap. A part that comes short (timed out: part_again halves it) is all that's given.
fn skipping(get: Get, i: u64, gap: u64, a: u64, z: u64) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    let (mut out, mut total) = (Vec::new(), None);
    for (from, to, by) in [(a, z.min(i.saturating_sub(1)), 0), (a.max(i), z, gap)] {
        if from > to || (by == 0 && i == 0) {
            continue;
        }
        let (code, all, b) = get(from + by, to + by, &mut |_, _, _| ())?;
        if !matches!(code, 200 | 206) {
            return Ok((code, all.map(|t| t.saturating_sub(gap)), b));
        }
        let b = if code == 200 { b.get((from + by) as usize..).unwrap_or_default() } else { &b[..] };
        let want = (to - from + 1) as usize;
        out.extend_from_slice(&b[..b.len().min(want)]);
        total = total.or(all);
        if b.len() < want {
            break;
        }
    }
    Ok((206, total.map(|t| t.saturating_sub(gap)), out))
}

// where a stream's bytes come from: its address, or one handed over for a song played from its kept start
#[derive(Clone, Copy)]
enum Src<'a> {
    Url(&'a str),
    Late(u64),
}

impl Src<'_> {
    fn url(self) -> Option<String> {
        match self {
            Src::Url(u) => Some(u.to_string()),
            Src::Late(n) => late_url(n),
        }
    }
}

// A stream's bytes as they come, kept while any request reads it, for another reading it at once (the engine's and the
// lyrics check's, say: before 21 Dec, a song's first play fetched it all twice — the engine's had often fetched it all
// before the check's opened): each range fetched once, by whichever asks first — another wanting bytes on their way
// waits for them —, by byte ranges (a kept start or a seek shifts where parts begin). Kept in memory after its last
// request too, for the song played again this run — Repeat one, Back, a seek back, Sing, a replay by a new address —
// the newest first, MEMORY in all (the user's word, 22 Dec: "won't download the same song over and over"); never on disk.
// ponytail: bytes every reader has passed are kept till the last one's done (the song's size at most); drop them as
// they're passed if that ever matters
#[derive(Default)]
struct Kept {
    opens: usize,
    left: Option<Instant>, // (its last request gone, since when)
    total: Option<u64>,
    have: Vec<(u64, Vec<u8>)>,
    busy: Vec<(u64, u64)>,
    most: u64, // (a part came short, timed out: no more than that asked at once from then on, by whoever reads it; 0 none has)
}

// (the songs no request reads any more, kept in memory: about six songs)
const MEMORY: usize = 32 << 20;

fn kept() -> &'static (Mutex<HashMap<String, Kept>>, Condvar) {
    static K: OnceLock<(Mutex<HashMap<String, Kept>>, Condvar)> = OnceLock::new();
    K.get_or_init(Default::default)
}

// a song's bytes are kept by its video and its stream's format (the same bytes by any address: a replay's is a new
// one), else by its address
fn key_of(url: &str, vid: &str) -> String {
    match url.split(['?', '&']).find_map(|kv| kv.strip_prefix("itag=")) {
        Some(itag) if !vid.is_empty() => format!("{vid}/{itag}"),
        _ => url.to_string(),
    }
}

// a request reading a stream (key_of its address)
struct Open(String);

// a range being fetched: let go however its fetch ends, so no one waits on it for ever
struct Busy<'a>(&'a str, (u64, u64));

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        if let Some(k) = kept().0.lock().unwrap().get_mut(self.0) {
            k.busy.retain(|&b| b != self.1);
        }
        kept().1.notify_all();
    }
}

impl Open {
    // (`vid`: the video whose stream it is, "" none — key_of)
    fn new(url: &str, vid: &str) -> Open {
        let key = key_of(url, vid);
        kept().0.lock().unwrap().entry(key.clone()).or_default().opens += 1;
        Open(key)
    }

    // the song's kept start put with its bytes, for a jump back into it
    fn start_here(&self, head: &[u8]) {
        if let Some(k) = kept().0.lock().unwrap().get_mut(&self.0) {
            if !k.have.iter().any(|h| h.0 == 0) {
                k.have.push((0, head.to_vec()));
            }
        }
    }

    fn forget(&self) {
        if let Some(k) = kept().0.lock().unwrap().get_mut(&self.0) {
            (k.have, k.total) = (Vec::new(), None);
        }
    }

    // bytes a..=z, as `get` answers them: those here given, the rest fetched (or waited for) — a fetch that came short
    // (timed out: part_again halves it) ends the answer there, as it did; any other answer passed on as it is
    fn get(&self, get: Get, a: u64, z: u64, tee: Tee) -> Result<(u16, Option<u64>, Vec<u8>), String> {
        let (m, cv) = kept();
        let mut g = m.lock().unwrap();
        let mut out = Vec::new();
        loop {
            let k = g.get_mut(&self.0).expect("open");
            let mut pos = a + out.len() as u64;
            while pos <= z && k.total.is_none_or(|t| pos < t) {
                let Some((s, b)) = k.have.iter().find(|(s, b)| *s <= pos && pos < s + b.len() as u64) else { break };
                let i = (pos - s) as usize;
                let n = (b.len() - i).min((z - pos + 1) as usize);
                out.extend_from_slice(&b[i..i + n]);
                pos += n as u64;
            }
            if pos > z || k.total.is_some_and(|t| pos >= t) {
                return Ok((206, k.total, out));
            }
            if let Some(t) = k.total.filter(|_| !out.is_empty()) {
                tee(a, t, &out); // (what's here handed on before the wait for the rest)
            }
            if k.busy.iter().any(|&(s, e)| s <= pos && pos <= e) {
                if let Some(t) = k.total {
                    tee(a, t, &out); // (its headers sent before the wait)
                }
                g = cv.wait(g).unwrap();
                continue;
            }
            let to = k.have.iter().map(|h| h.0).chain(k.busy.iter().map(|b| b.0)).filter(|&s| s > pos).min().map_or(z, |s| z.min(s - 1));
            let to = if k.most > 0 { to.min(pos + k.most - 1) } else { to };
            k.busy.push((pos, to));
            drop(g);
            let busy = Busy(&self.0, (pos, to));
            // (its bytes put with the song's as they come: another reading it meanwhile — a jump ahead on a slow line —
            // has them then, not when the whole part's here)
            let r = get(pos, to, &mut |start, total, b: &[u8]| {
                if let Some(k) = m.lock().unwrap().get_mut(&self.0).filter(|k| !b.is_empty() && k.total.is_none_or(|t| t == total)) {
                    k.total = Some(total);
                    match k.have.iter_mut().find(|h| h.0 == start) {
                        Some(h) => h.1.extend_from_slice(b.get(h.1.len()..).unwrap_or_default()),
                        None => k.have.push((start, b.to_vec())),
                    }
                    cv.notify_all();
                }
                tee(start, total, b)
            });
            g = m.lock().unwrap();
            let k = g.get_mut(&self.0).expect("open");
            match r {
                Ok((206, all, mut b)) if !b.is_empty() && (k.total.is_none() || all == k.total) => {
                    let want = (to - pos + 1) as usize;
                    b.truncate(want);
                    k.total = k.total.or(all);
                    out.extend_from_slice(&b);
                    let short = b.len() < want && all.is_none_or(|t| pos + (b.len() as u64) < t);
                    if short {
                        k.most = (b.len() as u64).max(64 << 10);
                    }
                    k.have.retain(|h| h.0 != pos);
                    k.have.push((pos, b));
                    drop(g);
                    drop(busy);
                    if short {
                        return Ok((206, all, out));
                    }
                    g = m.lock().unwrap();
                }
                r => {
                    let t = k.total;
                    drop(g);
                    drop(busy);
                    return if out.is_empty() { r } else { Ok((206, t, out)) };
                }
            }
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut g = kept().0.lock().unwrap();
        if let Some(k) = g.get_mut(&self.0) {
            k.opens -= 1;
            k.left = Some(Instant::now());
        }
        // (the songs no request reads: the newest kept, MEMORY in all; one with nothing in it isn't)
        let mut idle: Vec<(Option<Instant>, usize, String)> = g.iter().filter(|k| k.1.opens == 0).map(|(u, k)| (k.left, k.have.iter().map(|h| h.1.len()).sum(), u.clone())).collect();
        idle.sort_by(|a, b| b.0.cmp(&a.0));
        let mut all = 0;
        for (_, n, u) in idle {
            all += n;
            if n == 0 || all > MEMORY {
                g.remove(&u);
            }
        }
    }
}

/// A song's first bytes are on their way — pressed, carried on, or where a jump in it goes (an engine's ask starts with a
/// quarter of a megabyte, half of one is fetched where it's carried on from; the rest comes in whole ones): its music
/// video's wait meanwhile (extreme/mv.rs), so a slow line starts the song as soon as without one
pub(crate) fn starting() -> bool {
    kept().0.lock().unwrap().values().any(|k| k.busy.iter().any(|b| b.1 - b.0 < 2 * HEAD))
}

// The rest of a song fetched at once, however slowly the engine takes it (it reads it as it's heard): a line lost a
// minute later isn't. Its bytes are put with the song's (Kept), where the door's own loop finds them; it ends with the
// request it's for (what it gives, let go), or its song let go (`n`: cut — the request may be stuck then, its engine not
// reading). Not on a phone's metered data: a song passed over costs what was heard of it. RUN of it at most, half an hour's
// sound: the rest of a ten-hour mix comes as it's heard, not all of its 600 MB into a phone's memory at once.
const RUN: u64 = 32 << 20;
fn rest(url: &str, vid: &str, n: u64, from: u64, total: u64) -> std::sync::Arc<()> {
    let request = std::sync::Arc::new(());
    let end = total.min(from + RUN);
    if from < total && !crate::phone::metered() {
        let (wanted, vid) = (std::sync::Arc::downgrade(&request), vid.to_string());
        let (open, url) = (Open::new(url, &vid), std::cell::RefCell::new(url.to_string()));
        std::thread::spawn(move || {
            let (mut at, mut failed) = (from, 0);
            while at < end && wanted.strong_count() > 0 && !door().0.lock().unwrap().cut.contains(&n) {
                match open.get(&|a, z, t: Tee| part_anew(&url, &vid, a, z, t), at, (at + PART - 1).min(end - 1), &mut |_, _, _| {}) {
                    Ok((206, Some(t), b)) if t == total && !b.is_empty() => (at, failed) = (at + b.len() as u64, 0),
                    Err(_) if failed < 10 => {
                        failed += 1;
                        std::thread::sleep(Duration::from_secs(3)); // (the line lost: tried again while it plays)
                    }
                    _ => break, // (refused, or another stream's: the door's own loop meets it)
                }
            }
        });
    }
    request
}

// a song played from its kept start: that at once, then the rest from its address, a megabyte at a time — the same
// stream's, or the start's dropped and the stream ends there, its address refused from then on (the engine's next ask
// of it, for the rest, would get another stream's bytes: it gives the song up at once instead, and the app asks afresh)
#[allow(clippy::too_many_arguments)]
fn start_then_rest(s: &mut TcpStream, src: Src, mime: &str, ranged: bool, total: u64, head: &[u8], id: &str, n: u64, early: Option<Open>) -> std::io::Result<()> {
    if ranged {
        write!(s, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-{}/{total}\r\n", total.max(1) - 1)?;
    } else {
        write!(s, "HTTP/1.1 200 OK\r\n")?;
    }
    write!(s, "Content-Type: {mime}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n")?;
    let head = &head[..head.len().min(total as usize)];
    s.write_all(head)?;
    let Some(url) = src.url().filter(|u| host_ok(u)) else { return Ok(()) };
    let open = early.unwrap_or_else(|| Open::new(&url, id));
    open.start_here(head); // (a jump back into the start: from here, not fetched)
    let _rest = rest(&url, id, n, head.len() as u64, total);
    let url = std::cell::RefCell::new(url);
    let (mut pos, mut size) = (head.len() as u64, PART);
    while pos < total {
        let mut sent = pos;
        let since = Instant::now();
        let (code, all, b) = loop {
            let mut tee = |start, all, b: &[u8]| {
                if all == total {
                    push(s, &mut sent, total, start, b);
                }
            };
            match open.get(&|a, z, t: Tee| part_anew(&url, id, a, z, t), pos, (pos + size - 1).min(total - 1), &mut tee) {
                Err(e) if !wait_again(s, since) => return Err(std::io::Error::other(e)),
                Err(_) => {}
                Ok(r) => break r,
            }
        };
        if code == 206 && all.is_some_and(|a| a != total) {
            open.forget(); // (another stream's: not its bytes)
            drop_start(id);
            door().0.lock().unwrap().cut.insert(n);
            break;
        }
        if !matches!(code, 200 | 206) || b.is_empty() {
            break;
        }
        let b = if code == 200 { &b[(pos as usize).min(b.len())..] } else { &b[..] };
        let k = (b.len() as u64).min(total - pos) as usize;
        s.write_all(&b[(sent - pos).min(k as u64) as usize..k])?;
        size = size.min((k as u64).max(64 << 10)); // (a part that timed out came as half of it: the rest asked that way)
        pos += k as u64;
    }
    Ok(())
}

// a part's bytes handed on as they come: where they start in the stream, the stream's whole length, those so far
type Tee<'a> = &'a mut dyn FnMut(u64, u64, &[u8]);

// addresses whose host is silent or failing (part_flow's tries): since when, and its last failure. Past 30 s of it, and
// asked again within 15 s of the last, given up at once — the door's tries, and the engine's asks again, don't each start
// another 30 s (the user's "up to 30 seconds before moving on"). Bytes from it end that
static FAILING: Mutex<Vec<(String, Instant, Instant)>> = Mutex::new(Vec::new());

fn fresh(f: &(String, Instant, Instant)) -> bool {
    f.2.elapsed() < Duration::from_secs(15)
}

// nothing came of a try, begun then: this address failing since, or still
fn silent(url: &str, began: Instant) {
    let mut f = FAILING.lock().unwrap();
    let first = f.iter().find(|f| f.0 == url && fresh(f)).map_or(began, |f| f.1);
    f.retain(|f| f.0 != url && fresh(f));
    f.push((url.to_string(), first, Instant::now()));
}

fn gave_up(url: &str) -> bool {
    FAILING.lock().unwrap().iter().any(|f| f.0 == url && fresh(f) && f.1.elapsed() >= Duration::from_secs(30))
}

// addresses whose host said "too many requests" (429), and not till when: none asked again for ten minutes, by whoever wants
// it — asking on makes it worse —, nor any other of that host's as long as it said, or, by what nobody's waiting for, while it rests (net.rs)
static ENOUGH: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());

fn enough(url: &str) -> bool {
    let mut e = ENOUGH.lock().unwrap();
    e.retain(|e| e.1.elapsed() < Duration::from_secs(600));
    e.iter().any(|e| e.0 == url) || !net::refused_for(url).is_zero()
}

/// Whether the stream at this address of the door's is one of those: its song's waited for, not skipped (main.rs).
pub fn limited(address: &str) -> bool {
    source(address).is_some_and(|u| enough(&u))
}

/// The stream's own address in one of the door's (none in one still to be found: a kept start's).
pub fn source(address: &str) -> Option<String> {
    address.split(['?', '&']).find_map(|kv| kv.strip_prefix("u=")).map(dec)
}

/// Whether a stream's host has been silent or failing just now (FAILING): the line, or the host — not the song.
pub fn failing() -> bool {
    FAILING.lock().unwrap().iter().any(fresh)
}

// it was said now: a stream's of YouTube's, it's limiting this connection — what nobody pressed rests (net.rs), and the
// song waits instead of being skipped (main.rs). (Said to a start fetched ahead: only the rest, what's pressed still goes)
fn too_many(url: &str) {
    if url.contains(".googlevideo.com/") || !net::told(url) {
        ENOUGH.lock().unwrap().push((url.to_string(), Instant::now()));
    }
    if url.contains(".googlevideo.com/") {
        if net::unwaited() {
            net::rest();
        } else {
            let _ = net::refused(net::PLAY);
        }
    }
}

// part_again for the door: the bytes handed on (`tee`, first with none, once the host's headers are in) as the host
// sends them, not when the whole part's here; a part broken part-way asked again from the next byte not got
fn part_flow(url: &str, from: u64, to: u64, tee: Tee) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    use std::io::Read;
    let answered = || FAILING.lock().unwrap().retain(|f| f.0 != url);
    let (mut got, mut total, mut to) = (Vec::new(), None, to);
    let (mut last, mut tries, mut chunk) = (String::new(), 0, vec![0u8; 32 << 10]);
    while tries < 4 {
        if gave_up(url) {
            last = "its host has failed for 30 s".into();
            break;
        }
        if enough(url) {
            return Ok(if got.is_empty() { (429, None, got) } else { (206, total, got) });
        }
        let (at, had, began) = (from + got.len() as u64, got.len(), Instant::now());
        let want = (to + 1).saturating_sub(from) as usize;
        match net::open_stream(url, &format!("bytes={at}-{to}")) {
            Ok((code @ (200 | 206), head, mut body)) => {
                let of = |k: &str| head.iter().find(|h| h.0 == k).and_then(|h| h.1.rsplit('/').next()?.trim().parse::<u64>().ok());
                if code == 200 {
                    // (a host that takes no ranges: the whole of it, as it comes to net::part)
                    if had > 0 {
                        return Ok((206, total, got)); // (what's got, some of it handed on already: an error would have it sent twice)
                    }
                    match body.take(64 << 20).read_to_end(&mut got) {
                        Ok(_) => {
                            answered();
                            return Ok((200, of("content-range").or(of("content-length")), got));
                        }
                        Err(e) => (last, got) = (e.to_string(), Vec::new()),
                    }
                } else {
                    let all = of("content-range");
                    if had > 0 && all != total {
                        return Ok((206, total, got)); // (another stream now: what's got first — the next ask meets it)
                    }
                    total = all;
                    if let Some(t) = total {
                        tee(from, t, &got);
                    }
                    let broke = loop {
                        match body.read(&mut chunk) {
                            Ok(0) => break None,
                            Ok(n) => {
                                if got.len() == had {
                                    answered();
                                }
                                got.extend_from_slice(&chunk[..n.min(want.saturating_sub(got.len()))]);
                                // (a song's header handed on whole, without what Windows can't read past)
                                if from == 0 {
                                    netherflow_sound::unedited(&mut got);
                                }
                                if let Some(t) = total.filter(|_| from > 0 || got.len() >= 4096) {
                                    tee(from, t, &got);
                                }
                            }
                            Err(e) => break Some(e.to_string()),
                        }
                    };
                    let whole = got.len() >= want || total.is_some_and(|t| from + got.len() as u64 >= t);
                    match broke {
                        _ if whole => return Ok((206, total, got)),
                        None if got.len() > had => return Ok((206, total, got)), // (the host's range was shorter)
                        e => last = e.unwrap_or_else(|| "an empty part".into()),
                    }
                }
            }
            Ok((code @ (403 | 404 | 410 | 429), ..)) => {
                // (as part_again — not for what nobody's waiting for: a new id is asked once a song's pressed)
                if code == 403 && url.contains(".googlevideo.com/") && !net::unwaited() {
                    crate::flow::refused(url);
                }
                if code == 429 {
                    too_many(url);
                }
                // (some of it got: that first — the next ask meets the refusal again, and finds the address anew)
                return Ok(if got.is_empty() { (code, None, got) } else { (206, total, got) });
            }
            Ok((code, ..)) => last = format!("HTTP {code}"),
            Err(e) => last = e,
        }
        if got.len() == had {
            to = at + (to - at) / 2; // (nothing came: half as much)
            silent(url, began);
        }
        tries = if got.len() >= had + (64 << 10) { 0 } else { tries + 1 }; // (one that moved on isn't a failure)
        std::thread::sleep(Duration::from_millis(300 * tries.max(1)));
    }
    if got.is_empty() {
        Err(last)
    } else {
        Ok((206, total, got))
    }
}

// a later range that failed: whether to ask it again (after a wait) — for 30 s from its first ask, while the engine
// still has the song (its socket open: a song let go has it shut, cut)
fn wait_again(s: &mut TcpStream, since: Instant) -> bool {
    let there = |s: &mut TcpStream| {
        if s.set_nonblocking(true).is_err() {
            return false;
        }
        let r = s.peek(&mut [0]);
        let _ = s.set_nonblocking(false);
        matches!(r, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock)
    };
    if since.elapsed() >= Duration::from_secs(30) || !there(s) {
        return false;
    }
    std::thread::sleep(Duration::from_millis(1200));
    there(s)
}

// what the engine's socket has room for now of `b` (the stream's bytes from `start`; `sent`: the next it's to have),
// up to `end`: never waited for, so the host's answer is read at its own pace
fn push(s: &mut TcpStream, sent: &mut u64, end: u64, start: u64, b: &[u8]) {
    if *sent < start || s.set_nonblocking(true).is_err() {
        return;
    }
    let to = (end.saturating_sub(start)).min(b.len() as u64) as usize;
    while let Some(rest) = b.get((*sent - start) as usize..to).filter(|r| !r.is_empty()) {
        match s.write(rest) {
            Ok(n) if n > 0 => *sent += n as u64,
            _ => break,
        }
    }
    let _ = s.set_nonblocking(false);
}

const STILL: u64 = if cfg!(test) { 1 } else { 7 }; // (seconds)

/// Bytes from..=to of a stream — fewer when it stops part-way: what came, the rest asked for from there —, a part that fails
/// asked for again — half as much after a timeout, so a slow line still gets something through (a song saved on this device
/// is fetched by it too: saved.rs).
pub(crate) fn part_again(url: &str, from: u64, to: u64) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    let (mut last, mut to) = (String::new(), to);
    // (a song's host answers in hundredths of a second: with nothing from it for 7 s that connection is dead, and a new one is
    // asked — a line that only is slow gives a few bytes in that time, and gets longer at the later tries. An episode's own
    // host may take its time: half a minute at each)
    let quick = url.contains(".googlevideo.com/") || url.contains("//api.audius.co/");
    for (k, secs) in (0..).zip(if quick { [STILL, STILL, 15, 30] } else { [30; 4] }) {
        if enough(url) {
            return Ok((429, None, Vec::new()));
        }
        match net::part_in(url, from, to, secs, true) {
            Ok(r) if matches!(r.0, 200 | 206) => return Ok(r),
            Ok(r) if r.0 == 429 => {
                too_many(url);
                return Ok(r);
            }
            Ok(r) if matches!(r.0, 403 | 404 | 410) => {
                if r.0 == 403 && url.contains(".googlevideo.com/") {
                    crate::flow::refused(url); // (its visitor id not trusted: a new one for what's asked next)
                }
                return Ok(r); // (the address gone: the app asks anew)
            }
            Ok(r) => last = format!("HTTP {}", r.0),
            Err(e) => (last, to) = (e, from + (to - from) / 2),
        }
        std::thread::sleep(Duration::from_millis(300 * (k + 1)));
    }
    Err(last)
}

// a part of a found song's stream (its video's id known, at any quality) or a music video's (its id from flow::video_of),
// its address refused — YouTube stopped trusting the visitor id it was found with (part_again asks a new one): the same
// stream's address (its itag) found anew, kept for the parts after and for the door's later asks of the old one (a seek:
// not refused again, nor a new id asked each time), and the part asked of it. A 7-day-old id's streams stopped at their
// first megabyte: each song went quiet ~40 s in, and failed (12 Dec)
fn part_anew(url: &std::cell::RefCell<String>, id: &str, from: u64, to: u64, tee: Tee) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    static ANEW: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new()); // (the last 8 found anew: the old one, the new)
    if let Some(u) = ANEW.lock().unwrap().iter().find(|a| a.0 == *url.borrow()).map(|a| a.1.clone()) {
        *url.borrow_mut() = u;
    }
    let mut ask = |u: &str| part_flow(u, from, to, &mut *tee);
    let r = ask(&url.borrow())?;
    if r.0 != 403 || net::unwaited() || !url.borrow().contains(".googlevideo.com/") {
        return Ok(r);
    }
    let id = Some(id.to_string()).filter(|i| vid_ok(i)).or_else(|| crate::flow::video_of(&url.borrow()));
    let itag = url.borrow().split(['?', '&']).find_map(|kv| kv.strip_prefix("itag=")?.parse().ok());
    let Some(u) = id.zip(itag).and_then(|(id, i)| crate::flow::same(&id, i)).filter(|u| host_ok(u) && *u != *url.borrow()) else { return Ok(r) };
    let mut a = ANEW.lock().unwrap();
    a.truncate(7);
    a.insert(0, (url.replace(u.clone()), u));
    drop(a);
    let u = url.borrow().clone();
    ask(&u)
}

/// Bytes from..=to of a music video's stream, as the door gets them — its address found anew where YouTube stopped
/// trusting it —, handed on as they come: mv.rs's own reader of its parts, which asks for them itself
pub(crate) fn video_part(url: &str, from: u64, to: u64, tee: Tee) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    part_anew(&std::cell::RefCell::new(url.to_string()), "", from, to, tee)
}

// an episode's stream (shows.rs), or a station's (`live`), straight through: the engine's range asked of its host, and
// what it answers passed on as it comes — its status, length and range as it says them. "Too many requests": asked once more
// two seconds later (the player asks again by itself: Windows' own four times, then the app's reload), then not for five;
// its address stays the same, where a song's is found anew: enough would keep it from playing
fn through(s: &mut TcpStream, url: &str, mime: &str, range: Range, live: bool, n: u64) -> std::io::Result<()> {
    static MANY: Mutex<Option<(String, Instant, bool)>> = Mutex::new(None); // (the last address refused, when, and whether twice)
    // (its host said when to come back: waited for here if that's a few seconds, else not asked before)
    let left = net::refused_for(url);
    if left > Duration::from_secs(5) {
        return reply(s, 404);
    }
    std::thread::sleep(left);
    let had = MANY.lock().unwrap().clone().filter(|m| m.0 == url && m.1.elapsed() < Duration::from_secs(5));
    if let Some((_, at, twice)) = &had {
        if !twice {
            std::thread::sleep(Duration::from_secs(2).saturating_sub(at.elapsed()));
        }
        if *twice || door().0.lock().unwrap().cut.contains(&n) {
            return reply(s, 404); // (or its song let go meanwhile)
        }
    }
    let asked = range.map(|(a, z)| format!("bytes={a}-{}", z.map_or(String::new(), |z| z.to_string())));
    let began = Instant::now();
    let (code, head, mut body) = match net::open(url, asked.as_deref(), live) {
        Ok((code @ (200 | 206), head, body)) => {
            MANY.lock().unwrap().take_if(|m| m.0 == url);
            FAILING.lock().unwrap().retain(|f| f.0 != url);
            (code, head, body)
        }
        Ok((429, ..)) => {
            *MANY.lock().unwrap() = Some((url.to_string(), Instant::now(), had.is_some() && net::refused_for(url).is_zero()));
            return reply(s, 404);
        }
        Ok((403 | 404 | 410, ..)) => return reply(s, 404),
        Ok((416, ..)) => return reply(s, 416),
        r => {
            if r.is_err() {
                silent(url, began); // (no answer: the line, or its host — its song's kept: main.rs)
            }
            return reply(s, 502);
        }
    };
    write!(s, "HTTP/1.1 {code} {}\r\nContent-Type: {mime}\r\nCache-Control: no-store\r\nConnection: close\r\n", if code == 206 { "Partial Content" } else { "OK" })?;
    for (k, v) in head {
        write!(s, "{k}: {v}\r\n")?;
    }
    s.write_all(b"\r\n")?;
    std::io::copy(&mut body, s).map(drop)
}

// `get`: bytes a..=z of it (its address's, a part that fails asked for again); `keep`: a song's best stream from its
// start — its first 256 KB kept from this first part (Instant start), with the era it was asked for in
type Get<'a> = &'a dyn Fn(u64, u64, Tee) -> Result<(u16, Option<u64>, Vec<u8>), String>;
/// What the door has to say of a music video's parts, for the log (Extreme lyrics' music video takes it): each range
/// the decoder asked, what its first part's answer was and how long it took.
pub static VIDEO_LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

// (`song`: a song's address, its video and its number — the rest of it fetched ahead)
fn stream(s: &mut TcpStream, get: Get, mime: &str, range: Range, keep: Option<(&str, u64)>, song: Option<(&str, &str, u64)>) -> std::io::Result<()> {
    let from = range.map_or(0, |r| r.0);
    // (a quarter of a megabyte first: the engine has its headers and first sound sooner — then a megabyte at a time)
    let t0 = Instant::now();
    // (its headers sent and its bytes handed on as they come from the host; `sent`: the next byte the engine's to have)
    let (mut sent, mut said) = (from, None);
    let got = {
        let mut tee = |start, total: u64, b: &[u8]| {
            if said.is_none() {
                if from >= total {
                    return;
                }
                said = Some(total);
                let _ = headers(s, mime, range, total);
            }
            if said == Some(total) {
                push(s, &mut sent, last_of(range, total) + 1, start, b);
            }
        };
        get(from, from + HEAD - 1, &mut tee)
    };
    if mime.starts_with("video/") {
        let said = got.as_ref().map_or_else(|e| format!("failed: {e}"), |r| format!("{} | {} bytes", r.0, r.2.len()));
        let mut l = VIDEO_LOG.lock().unwrap();
        if l.len() < 64 {
            l.push(format!("mv door {from}- | {said} | {:.2} s", t0.elapsed().as_secs_f64()));
        }
    }
    let (code, total, mut first) = match got {
        Ok(r) => r,
        Err(_) if said.is_none() => return reply(s, 502),
        Err(_) => return Ok(()), // (answered already: closed short, and the engine asks from where it got to)
    };
    if said.is_some_and(|t| code != 206 || total != Some(t)) {
        return Ok(());
    }
    if matches!(code, 403 | 404 | 410 | 429) {
        return reply(s, 404);
    }
    if code == 200 && from > 0 {
        first.drain(..(from as usize).min(first.len())); // (the whole of it sent: from where it was asked)
    }
    let total = total.unwrap_or(from + first.len() as u64);
    if from >= total {
        return reply(s, 416);
    }
    let end = last_of(range, total);
    if said.is_none() {
        headers(s, mime, range, total)?;
    }
    let n = (first.len() as u64).min(end - from + 1);
    let _rest = song.filter(|_| code == 206).map(|(url, vid, no)| rest(url, vid, no, from + n, end + 1));
    let wrote = s.write_all(&first[(sent - from).min(n) as usize..n as usize]);
    if let Some((id, era)) = keep.filter(|_| matches!(code, 200 | 206) && from == 0) {
        keep_start(id, total, &first[..first.len().min(HEAD as usize)], era, false); // (for next time)
    }
    wrote?;
    let (mut pos, mut size) = (from + n, PART);
    while pos <= end {
        let mut sent = pos;
        let since = Instant::now();
        let (code, all, b) = loop {
            let mut tee = |start, all, b: &[u8]| {
                if all == total {
                    push(s, &mut sent, end + 1, start, b);
                }
            };
            match get(pos, (pos + size - 1).min(end), &mut tee) {
                Err(e) if !wait_again(s, since) => return Err(std::io::Error::other(e)),
                Err(_) => {}
                Ok(r) => break r,
            }
        };
        if !matches!(code, 200 | 206) || (code == 206 && all.is_some_and(|a| a != total)) || b.is_empty() {
            break;
        }
        let b = if code == 200 { &b[(pos as usize).min(b.len())..] } else { &b[..] };
        let n = (b.len() as u64).min(end + 1 - pos) as usize;
        s.write_all(&b[(sent - pos).min(n as u64) as usize..n])?;
        size = size.min((n as u64).max(64 << 10)); // (a part that timed out came as half of it: the rest asked that way)
        pos += n as u64;
    }
    Ok(())
}

// the last byte the engine's range asks of a stream `total` long
fn last_of(range: Range, total: u64) -> u64 {
    range.and_then(|r| r.1).map_or(total - 1, |e| e.min(total - 1))
}

fn headers(s: &mut TcpStream, mime: &str, range: Range, total: u64) -> std::io::Result<()> {
    let (from, end) = (range.map_or(0, |r| r.0), last_of(range, total));
    let len = end - from + 1;
    if range.is_some() {
        write!(s, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {from}-{end}/{total}\r\n")?;
    } else {
        write!(s, "HTTP/1.1 200 OK\r\n")?;
    }
    write!(s, "Content-Type: {mime}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_door_opens_only_to_the_app_and_only_for_streams() {
        assert!(host_ok("https://rr3---sn-abc.googlevideo.com/videoplayback?x=1") && host_ok("https://api.audius.co/v1/tracks/a/stream"));
        assert!(!host_ok("https://audio-ssl.itunes.apple.com/p.m4a") && !host_ok("https://a1.mzstatic.com/p.m4a"), "a 30-second preview never plays");
        assert!(!host_ok("http://rr3.googlevideo.com/x") && !host_ok("https://googlevideo.com.evil.example/x") && !host_ok("https://example.com/?u=.googlevideo.com") && !host_ok("file:///c:/x"));
        assert_eq!((parse_range("bytes=0-"), parse_range("bytes=100-199"), parse_range("lines=1-2")), (Some((0, None)), Some((100, Some(199))), None));
        let a = address(4321, "https://rr1---sn-x.googlevideo.com/videoplayback?id=a&sig=b%2Fc", "audio/webm; codecs=\"opus\"");
        let q = a.split_once('?').unwrap().1;
        let got: HashMap<String, String> = q.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (dec(k), dec(v))).collect();
        assert_eq!((got["u"].as_str(), got["m"].as_str(), got["k"].as_str()), ("https://rr1---sn-x.googlevideo.com/videoplayback?id=a&sig=b%2Fc", "audio/webm", key()));
        // (asked without the key, or for anything else: refused before anything is fetched)
        let port = start().unwrap();
        let ask = |path: &str| {
            use std::io::Read;
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut b = String::new();
            let _ = s.read_to_string(&mut b);
            b.chars().take(12).collect::<String>()
        };
        assert_eq!(ask("/_fs/media?u=https%3A%2F%2Frr1.googlevideo.com%2Fx&m=audio%2Fwebm"), "HTTP/1.1 403");
        assert_eq!(ask(&format!("/_fs/media?k={}&u=https%3A%2F%2Fexample.com%2Fx", key())), "HTTP/1.1 403");
        assert_eq!(ask(&format!("/index.html?k={}", key())), "HTTP/1.1 403");
    }

    // (the tests that keep starts, one at a time: forget_starts clears them all)
    static STARTS: Mutex<()> = Mutex::new(());

    // the engine's ask of a door address — with a range, or none — and what came: the answer's head, and its body
    fn ask_door(port: u16, address: &str, range: Option<&str>) -> (String, Vec<u8>) {
        use std::io::Read;
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(s, "GET {} HTTP/1.1\r\nHost: x\r\n{}\r\n", &address[address.find("/_fs").unwrap()..], range.map_or(String::new(), |r| format!("Range: {r}\r\n"))).unwrap();
        let mut b = Vec::new();
        let _ = s.read_to_end(&mut b);
        let k = b.windows(4).position(|w| w == b"\r\n\r\n").map_or(b.len(), |k| k + 4);
        (String::from_utf8_lossy(&b[..k]).into_owned(), b[k..].to_vec())
    }

    // the first part a quarter of a megabyte — the engine has its headers and first sound sooner — then a megabyte at a time
    #[test]
    fn a_music_video_from_one_of_its_parts_on() {
        // (its header 0..10, then its part at 40 on: 10 + 60 bytes)
        let file: Vec<u8> = (0..100).collect();
        let get = |a: u64, z: u64, _: Tee| Ok::<_, String>((206u16, Some(100u64), file[a as usize..=(z as usize).min(99)].to_vec()));
        assert_eq!(skipping(&get, 10, 30, 5, 14).unwrap(), (206, Some(70), vec![5, 6, 7, 8, 9, 40, 41, 42, 43, 44]));
        assert_eq!(skipping(&get, 10, 30, 12, 13).unwrap(), (206, Some(70), vec![42, 43]));
        assert_eq!(skipping(&get, 10, 30, 0, 3).unwrap(), (206, Some(70), vec![0, 1, 2, 3]));
        // (a part that comes short: all that's given, nothing after it)
        let short = |a: u64, _z: u64, _: Tee| Ok::<_, String>((206u16, Some(100u64), vec![a as u8]));
        assert_eq!(skipping(&short, 10, 30, 8, 12).unwrap().2, vec![8]);
    }

    #[test]
    fn the_first_part_is_a_quarter_of_a_megabyte() {
        let url = "https://rr9---first.googlevideo.com/videoplayback?first=1";
        let b: Vec<u8> = (0..3u32 << 20).map(|i| (i % 251) as u8).collect();
        let body = b.clone();
        fake::host(url, move |r, s| fake::ranged(&body, r, s));
        let port = start().unwrap();
        let (head, got) = ask_door(port, &address(port, url, "audio/webm"), Some("bytes=0-"));
        assert!(head.starts_with("HTTP/1.1 206") && got == b, "{head}");
        assert_eq!(fake::asked(url), ["bytes=0-262143", "bytes=262144-1310719", "bytes=1310720-2359295", "bytes=2359296-3145727"]);
    }

    // a part that fails (a timeout; here its host hangs up on anything big) is asked again as half of it, and the rest
    // of the stream that way — not the same megabyte again and again till it gives up
    #[test]
    fn a_part_that_fails_is_asked_again_as_half() {
        let url = "https://rr9---half.googlevideo.com/videoplayback?half=1";
        let b: Vec<u8> = (0..2u32 << 20).map(|i| (i % 253) as u8).collect();
        let body = b.clone();
        fake::host(url, move |r, s| {
            if parse_range(r).is_some_and(|(a, z)| z.is_some_and(|z| z + 1 - a > 600 << 10)) {
                return; // (hung up on: no answer)
            }
            fake::ranged(&body, r, s)
        });
        let (code, total, got) = part_again(url, 0, (1 << 20) - 1).unwrap();
        assert_eq!((code, total, got.len()), (206, Some(2 << 20), 512 << 10));
        let port = start().unwrap();
        let (head, all) = ask_door(port, &address(port, url, "audio/webm"), None);
        assert!(head.starts_with("HTTP/1.1 200") && all == b, "{head}");
        let big = fake::asked(url).iter().filter(|r| parse_range(r).is_some_and(|(a, z)| z.is_some_and(|z| z + 1 - a > 600 << 10))).count();
        assert_eq!(big, 2, "{:?}", fake::asked(url));
    }

    // the rest of a song is fetched at once while the engine has read only its first bytes (it reads them as they're
    // heard): a line lost a minute later isn't. Let go, nothing more is asked
    #[test]
    fn the_rest_of_a_song_is_fetched_at_once() {
        use std::io::Read;
        let ask = |url: &str, wait: u64| {
            let body = vec![7u8; 24 << 20];
            fake::host(url, move |r, s| {
                std::thread::sleep(Duration::from_millis(wait));
                fake::ranged(&body, r, s)
            });
            let port = start().unwrap();
            let a = address(port, url, "audio/webm");
            let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(c, "GET {} HTTP/1.1\r\nHost: x\r\nRange: bytes=0-\r\n\r\n", &a[a.find("/_fs").unwrap()..]).unwrap();
            c.read_exact(&mut [0u8; 4096]).unwrap();
            (a, c)
        };
        let url = "https://rr9---rest.googlevideo.com/videoplayback?rest=1";
        let (_, _c) = ask(url, 0);
        let (t, last) = (Instant::now(), format!("-{}", (24 << 20) - 1));
        while !fake::asked(url).iter().any(|r| r.ends_with(&last)) {
            assert!(t.elapsed() < Duration::from_secs(8), "{:?}", fake::asked(url));
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut parts = fake::asked(url);
        parts.sort();
        parts.dedup();
        assert_eq!((parts.len(), fake::asked(url).len()), (25, 25), "{parts:?}"); // (each part once: 256 KB, then a megabyte at a time)
        let url = "https://rr9---restcut.googlevideo.com/videoplayback?rest=2";
        let (a, _c) = ask(url, 100);
        std::thread::sleep(Duration::from_millis(350));
        cut(&a, "");
        std::thread::sleep(Duration::from_millis(400));
        let n = fake::asked(url).len();
        std::thread::sleep(Duration::from_millis(500));
        assert!(n < 12 && fake::asked(url).len() == n, "{n} {:?}", fake::asked(url));
    }

    // a range broken part-way (its host hangs up mid-answer) is asked again from the next byte not yet got: the engine
    // has the file's bytes, none twice or missing
    #[test]
    fn a_range_cut_part_way_is_asked_again_from_there() {
        let url = "https://rr9---broken.googlevideo.com/videoplayback?broken=1";
        let b: Vec<u8> = (0..3u32 << 20).map(|i| (i % 241) as u8).collect();
        let body = b.clone();
        let cuts = std::sync::atomic::AtomicU32::new(0);
        fake::host(url, move |r, s| {
            let (a, z) = parse_range(r).unwrap();
            let z = z.unwrap().min(body.len() as u64 - 1);
            if cuts.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < 3 {
                // (the whole promised, a third sent, hung up)
                let _ = write!(s, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{z}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len(), z + 1 - a);
                let _ = s.write_all(&body[a as usize..(a + (z - a) / 3) as usize]);
                return;
            }
            fake::ranged(&body, r, s)
        });
        let port = start().unwrap();
        let (head, got) = ask_door(port, &address(port, url, "audio/webm"), Some("bytes=0-"));
        assert!(head.starts_with("HTTP/1.1 206") && got == b, "{head} {}", got.len());
        assert_eq!(fake::asked(url)[1], "bytes=87381-262143", "{:?}", fake::asked(url));
    }

    // a song let go (the engine given another, or stopped: engine.rs) has its request stalled on its host cut at once —
    // the engine's read ends then, not when the host answers — and is refused asked again; given again (after a TV,
    // say), it's answered. Its handed-over address (a song played from its kept start) is dropped with it.
    #[test]
    fn a_song_let_go_has_its_request_cut_at_once() {
        let url = "https://rr9---stall.googlevideo.com/videoplayback?stall=1";
        let first = std::sync::atomic::AtomicBool::new(true);
        fake::host(url, move |r, s| {
            if first.swap(false, std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(Duration::from_secs(8)); // (stalled)
            }
            fake::ranged(&[7; 1000], r, s)
        });
        let port = start().unwrap();
        let a = address(port, url, "audio/webm");
        let asking = {
            let a = a.clone();
            std::thread::spawn(move || {
                let t = Instant::now();
                let got = ask_door(port, &a, None);
                (t.elapsed(), got.0)
            })
        };
        std::thread::sleep(Duration::from_millis(500));
        cut(&a, "");
        let (took, head) = asking.join().unwrap();
        assert!(took < Duration::from_secs(4) && head.is_empty(), "{took:?} {head}");
        assert!(ask_door(port, &a, None).0.starts_with("HTTP/1.1 404"));
        cut("", &a);
        assert!(ask_door(port, &a, None).0.starts_with("HTTP/1.1 200"));
        let (late, token) = late_address(port, "audio/webm", "latecut0001");
        let n: u64 = token.parse().unwrap();
        hand_over(&token, url);
        assert_eq!(late_url(n).as_deref(), Some(url));
        assert!(whole(&late) && whole(&a));
        cut(&late, &a);
        let t = Instant::now();
        assert!(late_url(n).is_none() && t.elapsed() < Duration::from_secs(1));
        assert!(!whole(&late) && whole(&a)); // (its address gone with it: asked for anew if it comes back — cast.rs)
        hand_over(&token, url); // (found after its song was let go: not kept)
        assert!(!door().0.lock().unwrap().late.contains_key(&n));
    }

    // a kept start that isn't its stream's any more (re-encoded since): the stream ends with the start, the start's
    // dropped, and the engine's next ask — for the rest, which would be another stream's bytes — refused at once
    #[test]
    fn a_kept_start_found_stale_has_the_rest_refused() {
        let _one = STARTS.lock().unwrap_or_else(|e| e.into_inner());
        let url = "https://rr9---stale.googlevideo.com/videoplayback?stale=1";
        fake::host(url, |r, s| fake::ranged(&[9; 5000], r, s));
        let era = heads().lock().unwrap().era;
        keep_start("stalestart1", 2000, &[1; 100], era, true);
        let port = start().unwrap();
        let a = address_for(port, url, "audio/webm", "stalestart1", true);
        let (head, got) = ask_door(port, &a, None);
        assert!(head.starts_with("HTTP/1.1 200") && got == [1; 100], "{head}");
        assert!(!has_start("stalestart1"));
        assert!(ask_door(port, &a, Some("bytes=100-")).0.starts_with("HTTP/1.1 404"));
    }

    // an episode's host, passed straight through: asked the engine's own range, its answer given as it comes — one that
    // ignores ranges sends its whole file once, not once for every part
    #[test]
    fn an_episode_passes_straight_through() {
        let url = "https://pods.example.org/playfix/ep1.mp3";
        let file: Vec<u8> = (0..3000u32).map(|i| (i % 249) as u8).collect();
        let body = file.clone();
        fake::host(url, move |_, s| {
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = s.write_all(&body);
        });
        crate::shows::door_open(url);
        let port = start().unwrap();
        let (head, got) = ask_door(port, &address(port, url, "audio/mpeg"), Some("bytes=1000-"));
        assert!(head.starts_with("HTTP/1.1 200") && head.contains("content-length: 3000\r\n") && got == file, "{head}");
        assert_eq!(fake::asked(url), ["bytes=1000-"]);
    }

    // one reached by way of a counter's host: a seek in it asks the file's own host straight away; refused there later, by
    // way of the counter again
    #[test]
    fn an_episodes_way_is_gone_once() {
        let (count, end) = ("https://count.example.org/r/pods.example.org/way/ep2.mp3", "https://pods.example.org/way/ep2.mp3");
        fake::host(end, |r, s| {
            let gone = r == "bytes=900-" && fake::asked("https://pods.example.org/way/ep2.mp3").iter().filter(|x| *x == r).count() == 1;
            let _ = write!(s, "HTTP/1.1 {}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nabcd", if gone { "403 Forbidden" } else { "206 Partial Content" });
        });
        let to = net::at(end).unwrap(); // (the stand-in's, started by now)
        fake::host(count, move |_, s| {
            let _ = write!(s, "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        });
        crate::shows::door_open(count);
        let port = start().unwrap();
        for r in ["bytes=0-", "bytes=500-", "bytes=900-", "bytes=0-"] {
            let (head, got) = ask_door(port, &address(port, count, "audio/mpeg"), Some(r));
            assert!(head.starts_with("HTTP/1.1 206") && got == b"abcd", "{head}");
        }
        assert_eq!(fake::asked(end), ["bytes=0-", "bytes=500-", "bytes=900-", "bytes=900-", "bytes=0-"]);
        assert_eq!(fake::asked(count), ["bytes=0-", "bytes=900-", "bytes=0-"], "played again: counted again");
        for _ in 0..2 {
            assert!(ask_door(port, &format!("{}&live=1", address(port, count, "audio/mpeg")), Some("bytes=500-")).1 == b"abcd");
        }
        assert_eq!(fake::asked(count)[3..], ["bytes=500-", "bytes=500-"], "a station's: never where it led");
    }

    // a host that says "too many requests": told so once — not by the door's next ask, a download's, nor the start of a
    // song fetched ahead; an episode's later part neither, by its own address after the one that led to, and asked for again
    // just once, two seconds on (once more each time it's been served meanwhile)
    #[test]
    fn too_many_requests_is_asked_once() {
        let url = "https://many.googlevideo.com/videoplayback/many/p.m4a";
        fake::host(url, |_, s| drop(s.write_all(b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        let port = start().unwrap();
        for _ in 0..2 {
            let (head, _) = ask_door(port, &address(port, url, "audio/mp4"), Some("bytes=0-"));
            assert!(head.starts_with("HTTP/1.1 404"), "{head}");
        }
        assert!(matches!(part_again(url, 0, 99), Ok((429, ..))));
        assert!(limited(&address_for(port, url, "audio/mp4", "toomanyvid1", true)) && !limited(&address(port, "https://many.googlevideo.com/videoplayback/other.m4a", "audio/mp4")));
        fetch_start("toomanyvid1", url);
        assert_eq!(fake::asked(url).len(), 1, "{:?}", fake::asked(url));
        let (count, end) = ("https://count.example.org/r/pods.example.org/many/ep3.mp3", "https://pods.example.org/many/ep3.mp3");
        fake::host(end, |r, s| {
            let _ = write!(s, "HTTP/1.1 {}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nabcd", if r == "bytes=0-" { "206 Partial Content" } else { "429 Too Many Requests" });
        });
        let to = net::at(end).unwrap();
        fake::host(count, move |_, s| {
            let _ = write!(s, "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        });
        crate::shows::door_open(count);
        let t = Instant::now();
        for r in ["bytes=0-", "bytes=500-", "bytes=0-", "bytes=500-", "bytes=500-", "bytes=500-"] {
            ask_door(port, &address(port, count, "audio/mpeg"), Some(r));
        }
        assert_eq!(fake::asked(end), ["bytes=0-", "bytes=500-", "bytes=0-", "bytes=500-", "bytes=500-"]);
        assert!(t.elapsed() >= Duration::from_secs(4), "{:?}", t.elapsed());
        assert_eq!(fake::asked(count), ["bytes=0-", "bytes=0-"], "a later part not round by its own address again");
    }

    // a release's file, got a piece at a time (an update, the voice packs): by its page's redirect once, each piece after
    // the first straight from where that led
    #[test]
    fn a_files_pieces_go_by_its_page_once() {
        let (page, end) = ("https://release.example.org/pack.bin", "https://files.example.org/pack.bin");
        fake::host(end, |r, s| {
            let _ = write!(s, "HTTP/1.1 206 Partial Content\r\nContent-Range: {}/9\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc", r.replace('=', " "));
        });
        let to = net::at(end).unwrap();
        fake::host(page, move |_, s| {
            let _ = write!(s, "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        });
        for (a, z) in [(0, 2), (3, 5), (6, 8)] {
            assert_eq!(net::part(page, a, z), Ok((206, Some(9), b"abc".to_vec())));
        }
        assert_eq!((fake::asked(page), fake::asked(end)), (vec!["bytes=0-2".to_string()], ["bytes=0-2", "bytes=3-5", "bytes=6-8"].map(String::from).to_vec()));
    }

    // a song to be carried on from its middle: its start and the piece round there are here before the engine asks, which
    // then asks its host for neither
    #[test]
    fn a_song_carried_on_is_here_already() {
        let url = "https://r1---sn-carry.googlevideo.com/videoplayback?itag=251&carry=1";
        let file: Vec<u8> = (0..3u32 << 20).map(|i| (i / 7 % 251) as u8).collect();
        let body = file.clone();
        fake::host(url, move |r, s| {
            let (a, z) = parse_range(r).unwrap();
            let z = z.unwrap().min(body.len() as u64 - 1);
            let _ = write!(s, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{z}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len(), z - a + 1);
            let _ = s.write_all(&body[a as usize..=z as usize]);
        });
        warm("carryonvid1", url, 0.5, true);
        let t0 = Instant::now();
        let mid = 3 << 19; // (its middle)
        let from = mid - HEAD / 4 * 3;
        let has = |at: u64| kept().0.lock().unwrap().get("carryonvid1/251").is_some_and(|k| k.busy.is_empty() && k.have.iter().any(|h| h.0 == at));
        while !(has(0) && has(from)) {
            assert!(t0.elapsed().as_secs() < 5, "not fetched");
            std::thread::sleep(Duration::from_millis(5));
        }
        let open = Open::new(url, "carryonvid1");
        let (code, total, b) = open.get(&|_, _, _: Tee| panic!("asked again"), mid, mid + HEAD - 1, &mut |_, _, _| {}).unwrap();
        assert!(code == 206 && total == Some(3 << 20) && b == file[mid as usize..(mid + HEAD) as usize]);
        assert_eq!(fake::asked(url), [format!("bytes=0-{}", HEAD - 1), format!("bytes={from}-{}", from + 2 * HEAD - 1)]);
    }

    // a request's line and headers are read 16 KB at most before its key is checked: one that goes on is refused there
    #[test]
    fn a_request_is_read_16_kb_at_most() {
        use std::io::Read;
        let port = start().unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut req = b"GET /_fs/media?k=nope HTTP/1.1\r\n".to_vec();
        while req.len() < 16 << 10 {
            req.extend_from_slice(&[b"X-Pad: ".as_slice(), &[b'a'; 91], b"\r\n"].concat());
        }
        req.truncate(16 << 10);
        s.write_all(&req).unwrap();
        let mut b = String::new();
        let _ = s.read_to_string(&mut b);
        assert!(b.starts_with("HTTP/1.1 403"), "{b:?}");
    }

    #[test]
    fn a_stream_read_twice_at_once_is_fetched_once() {
        let song: Vec<u8> = (0..3000u32).map(|i| (i * 7) as u8).collect();
        let asked = Mutex::new(Vec::new());
        let get = |a: u64, z: u64, _: Tee| {
            asked.lock().unwrap().push((a, z));
            std::thread::sleep(Duration::from_millis(30));
            Ok::<_, String>((206u16, Some(3000u64), song[a as usize..=(z as usize).min(2999)].to_vec()))
        };
        // (the engine a part at a time; the check from another start — a kept start's or a seek's —, at once)
        let (one, two) = (Open::new("test://twice", ""), Open::new("test://twice", ""));
        let (a, b) = std::thread::scope(|s| {
            let a = s.spawn(|| (0..3000u64).step_by(1000).flat_map(|p| one.get(&get, p, p + 999, &mut |_, _, _| ()).unwrap().2).collect::<Vec<u8>>());
            let b = [(0, 249), (250, 1249), (1250, 2999)].iter().flat_map(|&(p, q)| two.get(&get, p, q, &mut |_, _, _| ()).unwrap().2).collect::<Vec<u8>>();
            (a.join().unwrap(), b)
        });
        assert!(a == song && b == song);
        let mut got = asked.lock().unwrap().clone();
        got.sort();
        assert!(got.windows(2).all(|w| w[0].1 < w[1].0) && got.first().unwrap().0 == 0 && got.last().unwrap().1 >= 2999, "each byte once: {got:?}");
        drop((one, two));
        // (kept in memory after its last request: played again, nothing asked)
        assert!(kept().0.lock().unwrap().contains_key("test://twice"));
        let again = Open::new("test://twice", "");
        asked.lock().unwrap().clear();
        assert_eq!(again.get(&get, 0, 2999, &mut |_, _, _| ()).unwrap().2, song);
        assert!(asked.lock().unwrap().is_empty(), "played again: from memory");
        drop(again);
        // (read by one request alone: its ranges asked as they are; the next ask after a jump from what's here)
        let one = Open::new("test://once", "");
        asked.lock().unwrap().clear();
        assert_eq!(one.get(&get, 0, 999, &mut |_, _, _| ()).unwrap().2, song[..1000]);
        assert_eq!(*asked.lock().unwrap(), [(0, 999)]);
        drop(one);
        let one = Open::new("test://once", "");
        asked.lock().unwrap().clear();
        assert_eq!(one.get(&get, 200, 799, &mut |_, _, _| ()).unwrap().2, song[200..800]);
        assert!(asked.lock().unwrap().is_empty(), "the next ask after a jump: from what's here");
        drop(one);
        // (a replay's address is a new one: the same video's same format is the same bytes, kept under them)
        let (a1, a2) = ("https://rr1---a.googlevideo.com/videoplayback?expire=1&itag=251&sig=x", "https://rr7---b.googlevideo.com/videoplayback?itag=251&expire=2");
        assert_eq!((key_of(a1, "vidkeyed01"), key_of(a2, "vidkeyed01"), key_of(a1, "")), ("vidkeyed01/251".to_string(), "vidkeyed01/251".to_string(), a1.to_string()));
        // (the next song's start, found ahead, from its bytes in memory: nothing asked)
        let o = Open::new(a1, "vidmemory01");
        if let Some(k) = kept().0.lock().unwrap().get_mut(&o.0) {
            (k.total, k.have) = (Some(3000), vec![(0, song.clone())]);
        }
        drop(o);
        fetch_start("vidmemory01", a2);
        assert_eq!(start_of("vidmemory01").map(|s| (s.0, s.1.len())), Some((3000, 3000)), "its start from memory");
        // (only so much is kept: the newest songs; the oldest let go first)
        let big = |name: &str| {
            let o = Open::new(name, "");
            let n = MEMORY / 3 + 1;
            kept().0.lock().unwrap().get_mut(&o.0).unwrap().have.push((0, vec![0; n]));
            std::thread::sleep(Duration::from_millis(5));
        };
        for name in ["test://big1", "test://big2", "test://big3", "test://big4"] {
            big(name);
        }
        let g = kept().0.lock().unwrap();
        assert!(!g.contains_key("test://big1") && !g.contains_key("test://big2") && g.contains_key("test://big3") && g.contains_key("test://big4"));
        assert!(!g.contains_key("test://twice"), "an older song let go for newer ones");
    }

    // a second reader of a part still coming (the engine's jump ahead on a slow line) has its bytes as they come
    #[test]
    fn a_part_still_coming_is_read_as_it_comes() {
        let song: Vec<u8> = (0..3000u32).map(|i| (i * 11) as u8).collect();
        let get = |a: u64, z: u64, t: Tee| {
            t(a, 3000, &song[a as usize..a as usize + 1000]);
            std::thread::sleep(Duration::from_millis(1500));
            Ok::<_, String>((206u16, Some(3000u64), song[a as usize..=z as usize].to_vec()))
        };
        let (one, two) = (Open::new("test://coming", ""), Open::new("test://coming", ""));
        let start = Instant::now();
        std::thread::scope(|s| {
            let a = s.spawn(|| one.get(&get, 0, 2999, &mut |_, _, _| ()).unwrap().2);
            std::thread::sleep(Duration::from_millis(200));
            let mut first = None;
            let b = two.get(&get, 500, 2999, &mut |_, _, b: &[u8]| {
                if !b.is_empty() {
                    first.get_or_insert_with(|| (start.elapsed(), b.to_vec()));
                }
            });
            let (when, early) = first.expect("handed on");
            assert!(when < Duration::from_millis(1200) && early == song[500..1000], "{when:?} {}", early.len());
            assert!(a.join().unwrap() == song && b.unwrap().2 == song[500..]);
        });
    }

    // a music video's bytes wait while a song's first ones come
    #[test]
    fn a_videos_bytes_make_way_for_a_songs_first() {
        let url = "https://rr1---sn-way.googlevideo.com/videoplayback?itag=136&id=way1";
        fake::host(url, |range, s| fake::ranged(&[7; 9000], range, s));
        let (song, t0) = (Open::new("test://way", ""), Instant::now());
        std::thread::scope(|s| {
            let slow = |_, _, _: Tee| {
                std::thread::sleep(Duration::from_millis(400));
                Ok::<_, String>((206u16, Some(100u64), vec![1; 100]))
            };
            s.spawn(move || song.get(&slow, 0, HEAD - 1, &mut |_, _, _| ()).unwrap());
            std::thread::sleep(Duration::from_millis(100));
            assert_eq!(crate::extreme::mv::fetch(url, true)(0, 8999, &mut |_| ()), Ok(9000));
        });
        assert!(t0.elapsed() >= Duration::from_millis(400), "{:?}", t0.elapsed());
    }

    // an Audius upload plays while it comes: its first bytes before its last are sent, its address asked once
    #[test]
    fn an_audius_upload_plays_as_it_comes() {
        use std::io::Read;
        let url = "https://api.audius.co/v1/tracks/coming1/stream";
        let b: Vec<u8> = (0..300_000u32).map(|i| (i % 239) as u8).collect();
        let body = b.clone();
        fake::host(url, move |_, s| {
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = s.write_all(&body[..100_000]);
            std::thread::sleep(Duration::from_millis(2000));
            let _ = s.write_all(&body[100_000..]);
        });
        let port = start().unwrap();
        let a = address(port, url, "audio/mpeg");
        let t = Instant::now();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {} HTTP/1.1\r\nHost: x\r\n\r\n", &a[a.find("/_fs").unwrap()..]).unwrap();
        let mut got = vec![0; 1000];
        s.read_exact(&mut got).unwrap();
        assert!(t.elapsed() < Duration::from_millis(1500), "{:?}", t.elapsed());
        s.read_to_end(&mut got).unwrap();
        assert!(got.ends_with(&b) && got.starts_with(b"HTTP/1.1 200"));
        assert_eq!(fake::asked(url).len(), 1);
    }

    // the network gone for 8 s at a later range: asked again till it's back; and one silent: a fresh connection after 10 s
    #[test]
    fn a_later_range_outlasts_a_blip_and_a_silent_connection() {
        let b: Vec<u8> = (0..600_000u32).map(|i| (i % 237) as u8).collect();
        for (url, silent) in [("https://rr9---blip.googlevideo.com/videoplayback?blip=1", false), ("https://rr9---quiet.googlevideo.com/videoplayback?quiet=1", true)] {
            let (body, since) = (b.clone(), Mutex::new(None::<Instant>));
            fake::host(url, move |r, s| {
                if parse_range(r).is_some_and(|x| x.0 >= HEAD) {
                    let mut since = since.lock().unwrap();
                    let first = since.is_none();
                    let gone = since.get_or_insert_with(Instant::now).elapsed();
                    drop(since);
                    if silent && first {
                        std::thread::sleep(Duration::from_secs(20));
                        return;
                    }
                    if !silent && gone < Duration::from_secs(8) {
                        return; // (hung up on)
                    }
                }
                fake::ranged(&body, r, s)
            });
            let port = start().unwrap();
            let t = Instant::now();
            let (head, got) = ask_door(port, &address(port, url, "audio/webm"), Some("bytes=0-"));
            assert!(head.starts_with("HTTP/1.1 206") && got == b, "{head} {}", got.len());
            assert!(t.elapsed() < Duration::from_secs(if silent { 15 } else { 14 }), "{:?}", t.elapsed());
        }
    }

    #[test]
    fn a_kept_start_plays_at_once_before_its_address_is_found() {
        use std::io::Read;
        let _one = STARTS.lock().unwrap_or_else(|e| e.into_inner());
        let era = heads().lock().unwrap().era;
        keep_start("keptstart01", 10, b"abcd", era, true); // (the next song's: in memory)
        assert!(has_start("keptstart01") && !has_start("notkept0001"));
        let port = start().unwrap();
        let (url, token) = late_address(port, "audio/webm; codecs=\"opus\"", "keptstart01");
        hand_over(&token, ""); // (its address not found: the stream ends with its start)
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {} HTTP/1.1\r\nHost: x\r\n\r\n", &url[url.find("/_fs").unwrap()..]).unwrap();
        let mut b = Vec::new();
        let _ = s.read_to_end(&mut b);
        let b = String::from_utf8_lossy(&b);
        assert!(b.starts_with("HTTP/1.1 200") && b.contains("Content-Type: audio/webm\r\n") && b.contains("Content-Length: 10\r\n") && b.ends_with("\r\n\r\nabcd"), "{b}");
        forget_starts();
        assert!(!has_start("keptstart01"));
    }
}

/// The unit tests' stand-in for every host the app asks (net::init sends each request there: never the real internet):
/// each address answered by a function of the range asked ("" none), given the socket to answer on; every range asked
/// of it kept.
#[cfg(test)]
pub(crate) mod fake {
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex, OnceLock};

    type Answer = Arc<dyn Fn(&str, &mut TcpStream) + Send + Sync>;

    #[derive(Default)]
    struct Hosts {
        answers: HashMap<String, Answer>,
        asked: HashMap<String, Vec<String>>,
    }

    fn hosts() -> &'static Mutex<Hosts> {
        static H: OnceLock<Mutex<Hosts>> = OnceLock::new();
        H.get_or_init(|| {
            let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            crate::net::init(Some(format!("http://127.0.0.1:{}", l.local_addr().unwrap().port())));
            std::thread::spawn(move || {
                for s in l.incoming().flatten() {
                    std::thread::spawn(move || answer(s));
                }
            });
            Default::default()
        })
    }

    fn answer(mut s: TcpStream) {
        let mut rd = BufReader::new(s.try_clone().unwrap());
        let (mut line, mut range) = (String::new(), String::new());
        let _ = rd.read_line(&mut line);
        loop {
            let mut h = String::new();
            if rd.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                break;
            }
            if let Some((_, v)) = h.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("range")) {
                range = v.trim().to_string();
            }
        }
        let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
        let f = {
            let mut h = hosts().lock().unwrap();
            h.asked.entry(path.clone()).or_default().push(range.clone());
            h.answers.get(&path).cloned()
        };
        match f {
            Some(f) => f(&range, &mut s),
            None => {
                let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        }
    }

    // (an address as the stand-in is asked it: its host first in the path — net::at)
    fn path(url: &str) -> String {
        format!("/{}", url.split_once("://").map_or(url, |x| x.1))
    }

    /// How `url` is answered.
    pub fn host(url: &str, f: impl Fn(&str, &mut TcpStream) + Send + Sync + 'static) {
        hosts().lock().unwrap().answers.insert(path(url), Arc::new(f));
    }

    /// The ranges asked of `url`, in turn.
    pub fn asked(url: &str) -> Vec<String> {
        hosts().lock().unwrap().asked.get(&path(url)).cloned().unwrap_or_default()
    }

    /// A stream's bytes for a range, as a host that takes ranges answers.
    pub fn ranged(b: &[u8], range: &str, s: &mut TcpStream) {
        let (a, z) = super::parse_range(range).unwrap_or((0, None));
        let z = z.map_or(b.len() as u64 - 1, |z| z.min(b.len() as u64 - 1));
        let _ = write!(s, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{z}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len(), z + 1 - a);
        let _ = s.write_all(&b[a as usize..=z as usize]);
    }
}

/// Whether the door can be reached at all: not when something on this computer blocks the app's own connection to itself
/// (asked only as a song fails — main.rs: song_failed).
pub fn reachable(port: u16) -> bool {
    port != 0 && TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), std::time::Duration::from_millis(500)).is_ok()
}
