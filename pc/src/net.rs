// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's requests to the internet (ureq, rustls): the catalogues' searches, a song's address, its stream a megabyte
// at a time, covers, lyrics. Each is made on a thread of its own by whoever asks: nothing here ever runs on the screen's.
//
// FlowGuard (the page's lib.js, kept as it is there): the requests to YouTube's pages and API — not the streams, not
// the pictures — go at a listener's pace: sixty a minute at most, a burst of twenty, three at once, so a connection is
// never taken for a bot's. And if YouTube limits it anyway (its "unusual traffic" page): seen on the first, and from
// then on only a request now and then to see if it's over — the rest refused at once, as 'limited'. Over when one is
// answered, or after two quiet minutes. In the queue for those: what the song someone picked needs goes first (front),
// and a search or suggestion whose words have since changed leaves it, spending nothing (text_unless).
//
// A request that hangs is asked once more alongside, and the first answer wins (the page's lib.hedged): raced. The
// computer's own proxy is used, as the old app's browser did: agent.
//
// The tests never reach the real internet: --net <address> sends every request to a stand-in there (its host first in
// the path: https://itunes.apple.com/search → <address>/itunes.apple.com/search); off screen with no --net, every
// request fails at once; --net real is the one that asks for the real thing.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
pub const LIMITED: &str = "limited: YouTube is limiting this connection for now";

// None: the real internet. Some(""): none at all. Some(address): a stand-in.
static WHERE: OnceLock<Option<String>> = OnceLock::new();

pub fn init(mode: Option<String>) {
    let _ = WHERE.set(mode);
}

/// Whether there is an internet to ask at all (the tests' "off" says no).
pub fn on() -> bool {
    WHERE.get().and_then(|w| w.as_deref()) != Some("")
}

/// Where a request really goes (the tests' stand-in, or nowhere): what isn't asked through here — a WebSocket
/// (people.rs) — is opened at this address, so it never reaches the real thing in a test either.
pub fn at(url: &str) -> Result<String, String> {
    match WHERE.get().and_then(|w| w.as_deref()) {
        None => Ok(url.to_string()),
        Some("") => Err("offline".into()),
        Some(base) => Ok(format!("{base}/{}", url.split_once("://").map_or(url, |x| x.1))),
    }
}

// the agent for an address: through the computer's proxy when it has one (read at each request, an agent made once for
// each), never for this computer itself; with none set, ureq's own (the environment's)
fn agent(to: &str) -> ureq::Agent {
    static MADE: OnceLock<Mutex<HashMap<Option<Option<String>>, ureq::Agent>>> = OnceLock::new();
    let pick = if loopback(host_of(to)) { Some(None) } else { system_proxy().map(|(server, skip)| proxy_for(to, &server, &skip)) };
    MADE.get_or_init(Default::default)
        .lock()
        .unwrap()
        .entry(pick)
        .or_insert_with_key(|pick| {
            let mut c = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(8))).timeout_global(Some(Duration::from_secs(30))).http_status_as_error(false);
            if let Some(p) = pick {
                c = c.proxy(p.as_deref().and_then(|p| ureq::Proxy::new(p).ok()));
            }
            c.build().new_agent()
        })
        .clone()
}

fn host_of(url: &str) -> &str {
    let at = url.split_once("://").map_or(url, |x| x.1).split(['/', '?', '#']).next().unwrap_or("");
    let at = at.rsplit('@').next().unwrap_or("");
    match at.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => at.split(':').next().unwrap_or(""),
    }
}

fn loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host == "::1" || host.starts_with("127.")
}

// the proxy for an address by the system's setting: `server` as Windows writes it ("host:port", or
// "http=a:1;https=b:2"), `skip` the addresses asked straight ("*.local;<local>", a phone's "a.com,*.b.com"); a SOCKS
// one, and a PAC script, aren't followed
fn proxy_for(url: &str, server: &str, skip: &str) -> Option<String> {
    let host = host_of(url).to_ascii_lowercase();
    let skipped = skip.split([';', ',']).map(|p| p.trim().to_ascii_lowercase()).any(|p| if p == "<local>" { !host.contains('.') } else { !p.is_empty() && like(&host, &p) });
    if loopback(&host) || skipped {
        return None;
    }
    let scheme = url.split_once("://").map_or("http", |x| x.0).replace("ws", "http");
    let at = if server.contains('=') { server.split(';').find_map(|e| e.trim().split_once('=').filter(|x| x.0.eq_ignore_ascii_case(&scheme)).map(|x| x.1))? } else { server };
    let at = at.trim();
    (!at.is_empty()).then(|| if at.contains("://") { at.to_string() } else { format!("http://{at}") })
}

// a name against a pattern whose * stands for anything
fn like(name: &str, pattern: &str) -> bool {
    let mut parts = pattern.split('*');
    let Some(mut rest) = name.strip_prefix(parts.next().unwrap_or("")) else { return false };
    let mut parts = parts.peekable();
    if parts.peek().is_none() {
        return rest.is_empty();
    }
    while let Some(p) = parts.next() {
        if parts.peek().is_none() {
            return rest.ends_with(p);
        }
        let Some(i) = rest.find(p) else { return false };
        rest = &rest[i + p.len()..];
    }
    true
}

// (what Windows' own Internet settings say, read only)
#[cfg(windows)]
fn system_proxy() -> Option<(String, String)> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
    let (mut on, mut len) = (0u32, 4u32);
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("ProxyEnable"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut u32 as *mut _), Some(&mut len)) };
    if got.0 != 0 || on == 0 {
        return None;
    }
    let text = |name: PCWSTR| {
        let mut b = vec![0u16; 4096];
        let mut len = (b.len() * 2) as u32;
        let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut len)) };
        if got.0 != 0 {
            return String::new();
        }
        String::from_utf16_lossy(&b[..(len as usize / 2).saturating_sub(1)])
    };
    Some((text(w!("ProxyServer")), text(w!("ProxyOverride")))).filter(|x| !x.0.is_empty())
}

// (a phone's: told by its Java side as the network changes — Phone.kt: "host:port|skipped,skipped", "" for none)
#[cfg(not(windows))]
static PHONE_PROXY: Mutex<String> = Mutex::new(String::new());
#[cfg(not(windows))]
fn system_proxy() -> Option<(String, String)> {
    let p = PHONE_PROXY.lock().unwrap().clone();
    p.split_once('|').filter(|x| !x.0.is_empty()).map(|x| (x.0.to_string(), x.1.to_string()))
}
#[cfg(target_os = "android")]
pub fn phone_proxy(said: &str) {
    *PHONE_PROXY.lock().unwrap() = said.to_string();
}

/// A word for an address: every byte but letters, digits and - _ . ~ as %XX.
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

/// An address's query from its pairs.
pub fn query(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&")
}

pub fn is_limited(text: &str) -> bool {
    let head: String = text.chars().take(3000).collect::<String>().to_lowercase();
    head.contains("<title>sorry...</title>") || head.contains("unusual traffic from your computer network")
}

pub const STALE: &str = "stale: the words have changed";

thread_local!(static FRONT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// What `f` asks on this thread goes to the front of the guard's queue: everything the song someone picked needs.
pub fn front<T>(f: impl FnOnce() -> T) -> T {
    let was = FRONT.replace(true);
    let out = f();
    FRONT.set(was);
    out
}

struct Guard {
    /// How many at the front are waiting: nothing else takes a turn meanwhile.
    front: u32,
    tokens: f64,
    at: Instant,
    live: u32,
    until: Option<Instant>,
    probe: Option<Instant>,
}

const PER_MINUTE: f64 = 60.;
const BURST: f64 = 20.;
const TOGETHER: u32 = 3;

fn guard() -> &'static (Mutex<Guard>, Condvar) {
    static G: OnceLock<(Mutex<Guard>, Condvar)> = OnceLock::new();
    G.get_or_init(|| (Mutex::new(Guard { front: 0, tokens: BURST, at: Instant::now(), live: 0, until: None, probe: None }), Condvar::new()))
}

fn youtube(url: &str) -> bool {
    let host = url.split_once("://").map_or("", |x| x.1).split(['/', '?', ':']).next().unwrap_or("");
    host == "youtube.com" || host.ends_with(".youtube.com")
}

/// YouTube limiting this connection (in the last two minutes): only the song someone's waiting for is asked about.
pub fn limited() -> bool {
    guard().0.lock().unwrap().until.is_some_and(|u| Instant::now() < u)
}

fn guarded(url: &str, f: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    if !youtube(url) {
        return f();
    }
    paced(guard(), &|| false, f)
}

fn paced((m, cv): &(Mutex<Guard>, Condvar), stale: &dyn Fn() -> bool, f: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    if stale() {
        return Err(STALE.into());
    }
    let front = FRONT.get();
    let mut g = m.lock().unwrap();
    if g.until.is_some_and(|u| Instant::now() < u) {
        if g.probe.is_some_and(|p| p.elapsed() < Duration::from_secs(8)) {
            return Err(LIMITED.into());
        }
        g.probe = Some(Instant::now()); // (a check now and then)
    }
    g.front += u32::from(front);
    loop {
        if stale() {
            g.front -= u32::from(front);
            return Err(STALE.into());
        }
        let now = Instant::now();
        g.tokens = (g.tokens + now.duration_since(g.at).as_secs_f64() * PER_MINUTE / 60.).min(BURST);
        g.at = now;
        if g.live < TOGETHER && g.tokens >= 1. && (front || g.front == 0) {
            g.tokens -= 1.;
            g.live += 1;
            break;
        }
        let wait = if g.live >= TOGETHER { 5. } else { ((1. - g.tokens) * 60. / PER_MINUTE).max(0.05) };
        g = cv.wait_timeout(g, Duration::from_secs_f64(wait)).unwrap().0;
    }
    g.front -= u32::from(front);
    cv.notify_all();
    drop(g);
    let r = f();
    let mut g = m.lock().unwrap();
    g.live -= 1;
    cv.notify_all();
    match r {
        Ok(t) if is_limited(&t) => {
            g.until = Some(Instant::now() + Duration::from_secs(120));
            g.probe = Some(Instant::now());
            Err(LIMITED.into())
        }
        Ok(t) => {
            g.until = None; // (answered: it's over)
            Ok(t)
        }
        e => e,
    }
}

/// A request's answer as text, whatever its status (a lookup reads what came). body: a POST's.
pub fn text(url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<String, String> {
    text_unless(url, headers, body, &|| false)
}

/// As text(), dropped from the guard's queue (STALE) if `stale` says its words have changed before its turn came.
pub fn text_unless(url: &str, headers: &[(&str, &str)], body: Option<&str>, stale: &dyn Fn() -> bool) -> Result<String, String> {
    let to = at(url)?;
    // (asked twice when it hangs: what the old app asked so — YouTube's reads, and the lookups by GET; not Apple's,
    // which counts them, nor a POST of our own, which would count twice)
    let apple = host_of(url) == "itunes.apple.com";
    let kind = if url.contains("/youtubei/v1/player") || url.contains("/youtubei/v1/visitor_id") { 2 } else { usize::from(body.is_some()) };
    let twice = !apple && (body.is_none() || youtube(url));
    let headers: Vec<(String, String)> = headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let body = body.map(str::to_string);
    let once = move |head: &dyn Fn()| -> Result<String, String> {
        let e = |e: ureq::Error| e.to_string();
        // (a lookup: twelve seconds for the whole of it — a search waits no longer for a source that hangs)
        let mut res = match &body {
            Some(b) => {
                let mut r = agent(&to).post(&to).config().timeout_global(Some(Duration::from_secs(12))).build();
                for (k, v) in &headers {
                    r = r.header(k, v);
                }
                r.send(b.as_str()).map_err(e)?
            }
            None => {
                let mut r = agent(&to).get(&to).config().timeout_global(Some(Duration::from_secs(12))).build();
                for (k, v) in &headers {
                    r = r.header(k, v);
                }
                r.call().map_err(e)?
            }
        };
        head();
        // (Apple saying no, or not so fast: an error, not "no songs" — asked no more for now: search.rs)
        if apple && matches!(res.status().as_u16(), 403 | 429) {
            return Err(format!("HTTP {}", res.status().as_u16()));
        }
        res.body_mut().read_to_string().map_err(e)
    };
    let run = || if twice { raced(kind, once) } else { once(&|| {}) };
    reached(if youtube(url) { paced(guard(), stale, run) } else { run() })
}

// (how long an answer of each kind takes to start: the last 20 of each — a slow connection is given three times its
// usual before it's asked again)
static TOOK: Mutex<[Vec<u64>; 3]> = Mutex::new([Vec::new(), Vec::new(), Vec::new()]);

// how long a request is waited on before its second: the page's (a lookup by GET 1.5 s, by POST 1.2 s, a stream's
// address 0.9 s), three times the usual if that's longer, half its old limit at most
fn patience(kind: usize, took: &[u64]) -> Duration {
    let (after, most) = [(1500, 4000), (1200, 4000), (900, 2250)][kind];
    let mut t = took.to_vec();
    t.sort_unstable();
    let usual = if t.len() >= 5 { t[t.len() / 2] } else { 0 };
    Duration::from_millis((usual * 3).max(after).min(most))
}

// `once` run; nothing begun after the patience: run once more alongside, the first good answer taken (the other's left
// to end unread). One turn of the guard's for both. Never twice while YouTube is limiting.
fn raced(kind: usize, once: impl Fn(&dyn Fn()) -> Result<String, String> + Send + Sync + 'static) -> Result<String, String> {
    let once = std::sync::Arc::new(once);
    let (tx, rx) = std::sync::mpsc::channel::<Option<Result<String, String>>>(); // (None: an answer has begun)
    let send = || {
        let (once, tx) = (once.clone(), tx.clone());
        std::thread::spawn(move || {
            let began = Instant::now();
            let r = once(&|| {
                let t = &mut TOOK.lock().unwrap()[kind];
                t.push(began.elapsed().as_millis() as u64);
                if t.len() > 20 {
                    t.remove(0);
                }
                let _ = tx.send(None);
            });
            let _ = tx.send(Some(r));
        });
    };
    send();
    let wait = patience(kind, &TOOK.lock().unwrap()[kind]);
    let mut out = 1;
    match rx.recv_timeout(wait) {
        Ok(Some(r)) => return r,
        Ok(None) => {}
        Err(_) if !limited() => {
            send();
            out = 2;
        }
        Err(_) => {}
    }
    loop {
        match rx.recv().map_err(|e| e.to_string())? {
            Some(Ok(t)) => return Ok(t),
            Some(Err(e)) => {
                out -= 1;
                if out == 0 {
                    return Err(e);
                }
            }
            None => {}
        }
    }
}

/// A whole file's bytes (Gallery's: gallery.rs), `most` at most, read a piece at a time: `each` told how much has come,
/// and stopping it when it says false.
pub fn fetch(url: &str, most: u64, mut each: impl FnMut(u64) -> bool) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let to = at(url)?;
    let mut res = agent(&to).get(&to).header("User-Agent", "NetherFlow").config().timeout_global(Some(Duration::from_secs(600))).build().call().map_err(|e| e.to_string())?;
    if res.status().as_u16() != 200 {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    let mut r = res.body_mut().with_config().limit(most).reader();
    let (mut out, mut buf) = (Vec::new(), vec![0u8; 64 << 10]);
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(out);
        }
        out.extend_from_slice(&buf[..n]);
        if !each(out.len() as u64) {
            return Err("stopped".into());
        }
    }
}

pub fn get(url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
    text(url, headers, None)
}

/// As text(), for a playlist's own page (bridge.rs): megabytes of it on a slow line, so a minute for the whole of it
/// — cut off at twelve seconds, a long list was said to be private — and room for 32 MB.
pub fn long(url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<String, String> {
    let to = at(url)?;
    guarded(url, || {
        let e = |e: ureq::Error| e.to_string();
        let mut res = match body {
            Some(b) => {
                let mut r = agent(&to).post(&to).config().timeout_global(Some(Duration::from_secs(60))).build();
                for (k, v) in headers {
                    r = r.header(*k, *v);
                }
                r.send(b).map_err(e)?
            }
            None => {
                let mut r = agent(&to).get(&to).config().timeout_global(Some(Duration::from_secs(60))).build();
                for (k, v) in headers {
                    r = r.header(*k, *v);
                }
                r.call().map_err(e)?
            }
        };
        res.body_mut().with_config().limit(32 << 20).read_to_string().map_err(e)
    })
}

/// A picture's bytes (a cover: 4 MB at most).
pub fn bytes(url: &str) -> Result<Vec<u8>, String> {
    let to = at(url)?;
    let mut res = reached(agent(&to).get(&to).header("User-Agent", UA).call().map_err(|e| e.to_string()))?;
    if res.status().as_u16() != 200 {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    res.body_mut().with_config().limit(4 << 20).read_to_vec().map_err(|e| e.to_string())
}

/// Any way of asking (the relay's PUT, DELETE, a GET with headers: people.rs), bytes sent, within `secs`: the
/// answer's status, one header of it (`want`; "" when it has none), its bytes (8 MB at most).
pub fn ask(method: &str, url: &str, headers: &[(&str, &str)], body: &[u8], want: &str, secs: u64) -> Result<(u16, String, Vec<u8>), String> {
    let to = at(url)?;
    let mut req = ureq::http::Request::builder().method(method).uri(&to);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let (e, within) = (|e: ureq::Error| e.to_string(), Some(Duration::from_secs(secs)));
    let mut res = if body.is_empty() {
        agent(&to).run(agent(&to).configure_request(req.body(()).map_err(|e| e.to_string())?).timeout_global(within).build()).map_err(e)?
    } else {
        agent(&to).run(agent(&to).configure_request(req.body(body).map_err(|e| e.to_string())?).timeout_global(within).build()).map_err(e)?
    };
    let head = res.headers().get(want).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let b = res.body_mut().with_config().limit(8 << 20).read_to_vec().map_err(e)?;
    Ok((res.status().as_u16(), head, b))
}

/// Bytes from..=to of a stream: (status, its whole length if told, the bytes). Thirty seconds for each read and no
/// limit on the whole, as open() has: a part coming slowly finishes instead of being thrown away and asked again.
pub fn part(url: &str, from: u64, to: u64) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    let at = at(url)?;
    let res = agent(&at).get(&at).header("Range", format!("bytes={from}-{to}")).config().timeout_global(None).timeout_per_read(Some(Duration::from_secs(30))).build().call();
    let mut res = reached(res.map_err(|e| e.to_string()))?;
    let code = res.status().as_u16();
    let head = |k: &str| res.headers().get(k).and_then(|v| v.to_str().ok()).map(str::to_string);
    let total = head("content-range").and_then(|s| s.rsplit('/').next().and_then(|n| n.trim().parse().ok()));
    let total = if code == 200 { total.or(head("content-length").and_then(|n| n.parse().ok())) } else { total };
    let b = res.body_mut().with_config().limit(64 << 20).read_to_vec().map_err(|e| e.to_string())?;
    Ok((code, total, b))
}

// ---------- the connection coming back (the page's "online" event) ----------
// Windows says when it has the internet again: its connectivity hint, the level its Network List Manager keeps (the
// internet, the local network only, none) — Windows 10's 2004 update and newer: looked up, so an older one (2019's
// LTSC) still starts, with nothing but the parts' own timers. Linux: its routing tables, read every 3 s — a way out (a
// default route) by a device that isn't the computer itself is the internet there. The tests: --do online (sync.rs).

static BACKS: AtomicU32 = AtomicU32::new(0);
static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static WAS: Mutex<Option<bool>> = Mutex::new(None); // (online, as the system last said; None: it hasn't yet)

/// No internet: the tests' "off", or the system saying so of the real one (the page's !navigator.onLine — what plays
/// next: main.rs) and a request since then having reached nothing: a system that says "no internet" wrongly doesn't
/// keep a song from being tried. The tests' stand-in is never offline, whatever this computer's connection.
pub fn offline() -> bool {
    match WHERE.get().and_then(|w| w.as_deref()) {
        None => *WAS.lock().unwrap() == Some(false) && NOTHING.load(Relaxed),
        Some(base) => base.is_empty(),
    }
}

// whether the last request to get anywhere or nowhere got nowhere (unreached)
static NOTHING: AtomicBool = AtomicBool::new(false);
fn reached<T>(r: Result<T, String>) -> Result<T, String> {
    match &r {
        Ok(_) => NOTHING.store(false, Relaxed),
        Err(e) if unreached(e) => NOTHING.store(true, Relaxed),
        Err(_) => {}
    }
    r
}

/// A request's error that says this device reached no internet at all — no answer for the name (no network to ask:
/// the system's "failed to lookup address information"), no route —, not that a host was down or said no: on a phone,
/// whose system says nothing here (offline()), how the lists tell "You're offline" in place of the raw words (the
/// checks', 23 Dec).
pub fn unreached(e: &str) -> bool {
    let e = e.to_ascii_lowercase();
    e.contains("failed to lookup address") || e.contains("unreachable network") || e.contains("network is unreachable")
}

/// Online, as far as is known: an internet to ask (on()) and the system not saying it's offline.
pub fn online() -> bool {
    on() && *WAS.lock().unwrap() != Some(false)
}

/// How many times the connection has come back since the app started: a part keeps the count it last saw.
pub fn backs() -> u32 {
    BACKS.load(Relaxed)
}

/// The connection back (the system said so, or a test): counted, and the app woken to see it.
pub fn back() {
    BACKS.fetch_add(1, Relaxed);
    if let Some(wake) = WAKE.get() {
        wake();
    }
}

/// Once, as the app starts (sync.rs): the system's word on the connection listened for, `wake` waking the app.
pub fn watch(wake: impl Fn() + Send + Sync + 'static) {
    if WAKE.set(Box::new(wake)).is_ok() {
        listen();
    }
}

// online or not, as the system says now: back when it last said offline (its first word only says where it is);
// a phone's from its Java side (Phone.kt)
pub(crate) fn seen(on: bool) {
    let mut was = WAS.lock().unwrap();
    if !on && *was != Some(false) {
        NOTHING.store(false, Relaxed); // (offline only once a request from now on reaches nothing)
    }
    let back_now = step(&mut was, on);
    drop(was);
    if back_now {
        back();
    }
}

fn step(was: &mut Option<bool>, on: bool) -> bool {
    std::mem::replace(was, Some(on)) == Some(false) && on
}

#[cfg(windows)]
fn listen() {
    use windows::core::{s, w};
    use windows::Win32::Foundation::{HANDLE, WIN32_ERROR};
    use windows::Win32::NetworkManagement::IpHelper::PNETWORK_CONNECTIVITY_HINT_CHANGE_CALLBACK;
    use windows::Win32::Networking::WinSock::{NetworkConnectivityLevelHintInternetAccess, NL_NETWORK_CONNECTIVITY_HINT};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    type Notify = unsafe extern "system" fn(PNETWORK_CONNECTIVITY_HINT_CHANGE_CALLBACK, *const std::ffi::c_void, bool, *mut HANDLE) -> WIN32_ERROR;
    unsafe extern "system" fn hint(_: *const std::ffi::c_void, h: NL_NETWORK_CONNECTIVITY_HINT) {
        seen(h.ConnectivityLevel == NetworkConnectivityLevelHintInternetAccess);
    }
    unsafe {
        let Some(f) = LoadLibraryExW(w!("iphlpapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok().and_then(|m| GetProcAddress(m, s!("NotifyNetworkConnectivityHintChange"))) else { return };
        let notify: Notify = std::mem::transmute(f);
        let mut h = HANDLE::default();
        let _ = notify(Some(hint), std::ptr::null(), true, &mut h); // (its first word at once; kept for the app's life)
    }
}

#[cfg(target_os = "linux")]
fn listen() {
    let _ = std::thread::Builder::new().name("online".into()).spawn(|| loop {
        let read = |f: &str| std::fs::read_to_string(f).unwrap_or_default();
        seen(routed(&read("/proc/net/route"), &read("/proc/net/ipv6_route")));
        std::thread::sleep(Duration::from_secs(3));
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
fn listen() {}

// a default route in the kernel's tables (/proc/net/route, /proc/net/ipv6_route), up (RTF_UP), not a refusal (RTF_REJECT),
// by a device that isn't the computer itself (lo)
#[cfg(any(target_os = "linux", test))]
fn routed(v4: &str, v6: &str) -> bool {
    let up = |flags: &str| u32::from_str_radix(flags, 16).is_ok_and(|f| f & 1 != 0 && f & 0x200 == 0);
    let v4 = v4.lines().skip(1).map(|l| l.split_whitespace().collect::<Vec<_>>()).any(|c| c.len() >= 8 && c[0] != "lo" && c[1] == "00000000" && c[7] == "00000000" && up(c[3]));
    v4 || v6.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).any(|c| c.len() == 10 && c[9] != "lo" && c[1] == "00" && c[0].bytes().all(|b| b == b'0') && up(c[8]))
}

/// A stream as its host answers it, its bytes read as they come (an episode's, passed straight through: stream.rs):
/// the status, the headers that say what came — its length, its range, whether it takes ranges — and the bytes. Eight
/// seconds to connect and thirty for each read, but no limit on the whole: it's read at the song's own pace.
pub fn open(url: &str, range: Option<&str>) -> Result<(u16, Vec<(&'static str, String)>, impl std::io::Read), String> {
    let at = at(url)?;
    let mut r = agent(&at).get(&at).header("Accept-Encoding", "identity"); // (its bytes as they are: its length is theirs)
    if let Some(range) = range {
        r = r.header("Range", range);
    }
    let res = reached(r.config().timeout_global(None).timeout_per_read(Some(Duration::from_secs(30))).build().call().map_err(|e| e.to_string()))?;
    let head = ["content-length", "content-range", "accept-ranges"].into_iter().filter_map(|k| Some((k, res.headers().get(k)?.to_str().ok()?.to_string()))).collect();
    Ok((res.status().as_u16(), head, res.into_body().into_reader()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // offline, online: back only after an offline word — the first one says where it is; online twice is no change
    #[test]
    fn the_connection_coming_back() {
        let mut was = None;
        let backs: Vec<bool> = [false, false, true, true, false, true].into_iter().map(|on| step(&mut was, on)).collect();
        assert_eq!(backs, [false, false, true, false, false, true]);
        assert!(!step(&mut None, true), "its first word, online: not a coming back");
        // (Linux's tables: a way out by Wi-Fi; then only the local network's own; IPv6's way out; the kernel's refusal on lo)
        let head = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n";
        let wifi = "wlan0\t00000000\t0100A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n";
        let lan = "wlan0\t0000A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n";
        let (zero, none) = ("00000000000000000000000000000000", "00000000");
        let v6 = format!("{zero} 00 {zero} 00 fe800000000000000000000000000001 00000400 00000001 00000000 00000003 eth0\n");
        let refused = format!("{zero} 00 {zero} 00 {zero} ffffffff 00000001 00000000 00200200 lo\n");
        assert!(routed(&format!("{head}{wifi}{lan}"), &refused) && routed(head, &v6));
        assert!(!routed(&format!("{head}{lan}"), &refused) && !routed("", "") && !routed(&format!("{head}{}", wifi.replace("0003", "0203")), none));
    }

    // Windows gives its first word on the connection at once (the function found, its callback called)
    #[cfg(windows)]
    #[test]
    fn windows_says_where_the_connection_is() {
        listen();
        let t = Instant::now();
        while WAS.lock().unwrap().is_none() && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(WAS.lock().unwrap().is_some(), "Windows said nothing of the connection");
    }

    // a request that reached no internet (no name found, no route) says so; a host down, or one that said no, doesn't
    #[test]
    fn no_internet_reached() {
        assert!(unreached("io: failed to lookup address information: No address associated with hostname"));
        assert!(unreached("io: failed to lookup address information: No such host is known. (os error 11001)"));
        assert!(unreached("io: Network is unreachable (os error 101)") && unreached("io: A socket operation was attempted to an unreachable network. (os error 10051)"));
        assert!(!unreached("io: Connection refused (os error 111)") && !unreached("http status: 500") && !unreached("offline"));
    }

    // the system's "no internet" counts only once a request since has reached nothing
    #[test]
    fn no_internet_only_when_nothing_is_reached() {
        if WHERE.get().is_some() {
            return;
        }
        let _ = reached::<()>(Err("io: Network is unreachable".into()));
        seen(false);
        let said = offline();
        let _ = reached::<()>(Err("io: Network is unreachable".into()));
        let tried = offline();
        let _ = reached(Ok(()));
        let answered = offline();
        *WAS.lock().unwrap() = None;
        assert_eq!((said, tried, answered), (false, true, false));
    }

    // in the queue: a search whose words changed leaves it and takes no turn; what the picked song needs goes first
    #[test]
    fn the_picked_song_first_and_old_words_never() {
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;
        let gd = Arc::new((Mutex::new(Guard { front: 0, tokens: 0., at: Instant::now(), live: 0, until: None, probe: None }), Condvar::new()));
        let (changed, sent) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::new())));
        let ask = |name: &'static str, first: bool, can_go_stale: bool| {
            let (gd, changed, sent) = (gd.clone(), changed.clone(), sent.clone());
            std::thread::spawn(move || {
                let go = || paced(&gd, &|| can_go_stale && changed.load(Relaxed), || Ok(sent.lock().unwrap().push(name)).map(|_| String::new()));
                if first { front(go) } else { go() }
            })
        };
        let old: Vec<_> = (0..3).map(|_| ask("old", false, true)).collect();
        std::thread::sleep(Duration::from_millis(100));
        let other = ask("other", false, false);
        std::thread::sleep(Duration::from_millis(100));
        let song = ask("song", true, false);
        std::thread::sleep(Duration::from_millis(100));
        changed.store(true, Relaxed);
        for t in old {
            assert_eq!(t.join().unwrap(), Err(STALE.to_string()));
        }
        assert_eq!((song.join().unwrap(), other.join().unwrap()), (Ok(String::new()), Ok(String::new())));
        assert_eq!(*sent.lock().unwrap(), ["song", "other"]);
        assert_eq!(gd.0.lock().unwrap().front, 0);
    }

    // a hung request is asked once more, after the page's wait, and the second's answer is taken
    #[test]
    fn a_hung_request_asked_again() {
        use std::sync::atomic::AtomicU32;
        let n = std::sync::Arc::new(AtomicU32::new(0));
        let (m, t) = (n.clone(), Instant::now());
        let r = raced(2, move |head| {
            if m.fetch_add(1, Relaxed) == 0 {
                std::thread::sleep(Duration::from_secs(5));
                return Err("late".into());
            }
            head();
            Ok("second".into())
        });
        assert_eq!((r, n.load(Relaxed)), (Ok("second".to_string()), 2));
        assert!(t.elapsed() >= Duration::from_millis(900) && t.elapsed() < Duration::from_millis(1800), "{:?}", t.elapsed());
        assert_eq!((patience(0, &[]).as_millis(), patience(1, &[100; 5]).as_millis(), patience(1, &[900; 5]).as_millis(), patience(2, &[9000; 5]).as_millis()), (1500, 1200, 2700, 2250));
    }

    #[test]
    fn the_computers_proxy() {
        let p = |url: &str, server: &str, skip: &str| proxy_for(url, server, skip);
        assert_eq!(p("https://itunes.apple.com/search", "10.0.0.1:8080", ""), Some("http://10.0.0.1:8080".into()));
        assert_eq!(p("https://a.example/x", "http=h:1;https=s:2", ""), Some("http://s:2".into()));
        assert_eq!(p("http://a.example/x", "http=h:1;https=s:2", ""), Some("http://h:1".into()));
        assert_eq!((p("https://a.example/", "http=h:1", ""), p("https://a.example/", "socks=h:1", "")), (None, None));
        assert_eq!((p("http://127.0.0.1:5000/x", "h:1", ""), p("http://localhost/x", "h:1", ""), p("http://[::1]:80/", "h:1", "")), (None, None, None));
        assert_eq!((p("http://nas/x", "h:1", "<local>"), p("https://a.corp.lan/", "h:1", "*.corp.lan;10.*"), p("https://10.1.2.3/", "h:1", "*.corp.lan;10.*")), (None, None, None));
        assert_eq!(p("https://corp.lan.example/", "h:1", "*.corp.lan,<local>"), Some("http://h:1".into()));
        assert!(like("a.b.c", "a*c") && like("abc", "abc") && !like("abcd", "abc") && !like("xabc", "abc*"));
    }

    #[test]
    fn addresses_and_the_limit_page() {
        assert_eq!(enc("tum hi ho & more/é"), "tum%20hi%20ho%20%26%20more%2F%C3%A9");
        assert_eq!(query(&[("term", "a b"), ("limit", "50")]), "term=a%20b&limit=50");
        assert!(youtube("https://www.youtube.com/results?x=1") && youtube("https://music.youtube.com/youtubei/v1/search"));
        assert!(!youtube("https://rr3---sn-x.googlevideo.com/videoplayback") && !youtube("https://notyoutube.com/") && !youtube("https://itunes.apple.com/search"));
        assert!(is_limited("<html><head><title>Sorry...</title>") && is_limited("… unusual traffic from your computer network …") && !is_limited("{\"contents\":{}}"));
    }
}

/// As open(), for a song's stream range (the door's: stream.rs): a silent connection given up after 10 s, not 30 — a
/// fresh one is tried sooner.
pub fn open_stream(url: &str, range: &str) -> Result<(u16, Vec<(&'static str, String)>, impl std::io::Read), String> {
    let at = at(url)?;
    let r = agent(&at).get(&at).header("Accept-Encoding", "identity").header("Range", range);
    let res = reached(r.config().timeout_global(None).timeout_per_read(Some(Duration::from_secs(10))).build().call().map_err(|e| e.to_string()))?;
    let head = ["content-length", "content-range", "accept-ranges"].into_iter().filter_map(|k| Some((k, res.headers().get(k)?.to_str().ok()?.to_string()))).collect();
    Ok((res.status().as_u16(), head, res.into_body().into_reader()))
}
