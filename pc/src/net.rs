// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's requests to the internet (ureq, rustls): the catalogues' searches, a song's address, its stream a megabyte
// at a time, covers, lyrics. Each is made on a thread of its own by whoever asks: nothing here ever runs on the screen's.
//
// FlowGuard (the page's lib.js, kept as it is there): the requests to YouTube's pages and API — not the streams, not
// the pictures — go at a listener's pace: sixty a minute at most, a burst of twenty, three at once, so a connection is
// never taken for a bot's. And if YouTube limits it anyway (its "unusual traffic" page): seen on the first, and from
// then on only a request now and then to see if it's over — the rest refused at once, as 'limited'. Over when one is
// answered, or after two quiet minutes. The searches and a song's stream stopped each by its own first refusal: songs
// already looked up play on while searches are refused. In the queue for those: what the song someone picked needs goes
// first (front), and a search or suggestion whose words have since changed leaves it, spending nothing (text_unless).
//
// What nobody pressed — an imported song looked up ahead (in_turn), a list read again by itself — has a ceiling on top,
// kept between runs: none while the last hour holds 260 requests to YouTube of any kind; none for ten minutes after a
// refusal, longer each time, and then a lookup every 30 seconds for an hour. Under it the guard's own pace is the pace.
// What someone plays or searches is never held back for them: it has places and turns of its own in the guard.
//
// A request that hangs is asked once more alongside, and the first answer wins (the page's lib.hedged): raced. The
// computer's own proxy is used, as the old app's browser did: agent.
//
// The tests never reach the real internet: --net <address> sends every request to a stand-in there (its host first in
// the path: https://itunes.apple.com/search → <address>/itunes.apple.com/search); off screen with no --net, every
// request fails at once; --net real is the one that asks for the real thing.
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

mod lines;
pub use lines::{ready, way};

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
            // (its lines kept while their hosts keep them, and what each may hold less than ureq's 256 KB: lines.rs)
            let mut c = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(8))).timeout_global(Some(Duration::from_secs(30))).http_status_as_error(false).max_idle_age(lines::LIVE).max_idle_connections(16).max_idle_connections_per_host(4).output_buffer_size(32 << 10);
            if let Some(p) = pick {
                c = c.proxy(p.as_deref().and_then(|p| ureq::Proxy::new(p).ok()));
            }
            ureq::Agent::with_parts(c.build(), lines::Lines::default(), lines::Names::default())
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

thread_local!(static BEHIND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// What `f` asks on this thread nobody is waiting for (a song looked up ahead, a list read again by itself): never sent
/// twice, and never the check now and then that a refusal is over — that one's left for what someone picked.
pub fn behind<T>(f: impl FnOnce() -> T) -> T {
    let was = BEHIND.replace(true);
    let out = f();
    BEHIND.set(was);
    out
}

thread_local!(static WANTED: std::cell::RefCell<Vec<Arc<AtomicU8>>> = const { std::cell::RefCell::new(Vec::new()) });

/// `f`, asking for nobody (behind), told by `by` once somebody waits for it after all (want): on from there it asks as that
/// one would — its turn at once, not after all else — and nothing's asked a second time (flow.rs: Once).
pub fn wanted<T>(by: &Arc<AtomicU8>, f: impl FnOnce() -> T) -> T {
    WANTED.with_borrow_mut(|w| w.push(by.clone()));
    let out = f();
    WANTED.with_borrow_mut(Vec::pop);
    out
}
pub fn want(by: &AtomicU8) {
    let _g = guard().0.lock().unwrap(); // (so that none of those waiting for a turn misses it)
    by.store(1 + u8::from(FRONT.get()), Relaxed);
    guard().1.notify_all();
}
// (0: nobody waits for it; 1: somebody does; 2: for the song someone picked — front)
fn hurried() -> u8 {
    WANTED.with_borrow(|w| w.iter().map(|w| w.load(Relaxed)).max().unwrap_or(0))
}

/// `f`, about to run on a thread of its own, asks as this one does: what nobody's waiting for here, nobody is there.
pub fn as_here<T>(f: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let (unwaited, by) = (unwaited(), WANTED.with_borrow(Vec::clone));
    move || {
        if !unwaited {
            return f();
        }
        let was = WANTED.replace(by);
        let out = behind(f);
        WANTED.set(was);
        out
    }
}

thread_local!(static SAVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// The turns of the minute that songs being saved leave to one picked meanwhile (saved.rs: none once the last is on its way).
pub static LEAVE: AtomicU32 = AtomicU32::new(0);

/// What `f` asks on this thread is for a song being saved: it leaves LEAVE turns.
pub fn saving<T>(f: impl FnOnce() -> T) -> T {
    let was = SAVING.replace(true);
    let out = f();
    SAVING.set(was);
    out
}

struct Guard {
    /// How many at the front are waiting: nothing else takes a turn meanwhile.
    front: u32,
    tokens: f64,
    at: Instant,
    /// On their way: what someone asked for, and what nobody's waiting for.
    live: u32,
    back: u32,
    /// Refused till then, and when it was last checked: the searches (LOOK), a song's stream (PLAY).
    until: [Option<Instant>; 2],
    probe: [Option<Instant>; 2],
}

const PER_MINUTE: f64 = 60.; // (the tests' knob: NETHERFLOW_YT_MINUTE)
const BURST: f64 = 20.;
const TOGETHER: u32 = 3;
const LEFT: f64 = 4.; // (turns that what nobody's waiting for leaves: a song picked meanwhile goes at once)
const LOOK: usize = 0;
pub const PLAY: usize = 1;

impl Guard {
    fn new(tokens: f64) -> Self {
        Self { front: 0, tokens, at: Instant::now(), live: 0, back: 0, until: [None; 2], probe: [None; 2] }
    }
    fn closed(&self, what: usize) -> bool {
        self.until[what].is_some_and(|u| Instant::now() < u)
    }
    fn close(&mut self, what: usize) {
        self.until[what] = Some(Instant::now() + Duration::from_secs_f64(knobs().1.min(120.)));
        self.probe[what] = Some(Instant::now());
    }
}

fn guard() -> &'static (Mutex<Guard>, Condvar) {
    static G: OnceLock<(Mutex<Guard>, Condvar)> = OnceLock::new();
    G.get_or_init(|| (Mutex::new(Guard::new(BURST)), Condvar::new()))
}

fn youtube(url: &str) -> bool {
    let host = url.split_once("://").map_or("", |x| x.1).split(['/', '?', ':']).next().unwrap_or("");
    host == "youtube.com" || host.ends_with(".youtube.com")
}

// which of the two a request is: a song's stream (the player, and the visitor id it's asked with), or a search
fn what(url: &str) -> usize {
    usize::from(url.contains("/youtubei/v1/player") || url.contains("/youtubei/v1/visitor_id"))
}

/// YouTube limiting this connection (in the last two minutes): only the song someone's waiting for is asked about.
pub fn limited() -> bool {
    let g = guard().0.lock().unwrap();
    g.closed(LOOK) || g.closed(PLAY)
}

/// Songs' streams refused (the searches may be, or not): PLAY, as limited().
pub fn limited_playing() -> bool {
    guard().0.lock().unwrap().closed(PLAY)
}

/// Whether YouTube has turns to spare this very moment, for a song nobody has pressed yet (ahead.rs: near): it isn't
/// limiting the connection, nothing's waiting, and half the turns, the hour's too, are left for what someone does press.
pub fn idle() -> bool {
    let g = guard().0.lock().unwrap();
    let turns = g.tokens + g.at.elapsed().as_secs_f64() * knobs().3 / 60.;
    let free = !g.closed(LOOK) && !g.closed(PLAY) && g.front == 0 && g.live + g.back < TOGETHER - 1 && turns >= BURST / 2.;
    drop(g);
    free && pace(|p| p.room(now(), hour() / 2).is_ok() && !p.slow(now(), knobs().1))
}

/// YouTube refused this connection in words of its own (the player's "confirm you're not a bot": flow.rs): as its
/// "unusual traffic" page would have. The error to give.
pub fn refused(what: usize) -> String {
    guard().0.lock().unwrap().close(what);
    pace(|p| p.refused(now(), knobs().1));
    LIMITED.into()
}

// a request to YouTube: its turn waited for, and a refusal seen — its "unusual traffic" page, or `f` said so (no())
fn guarded(url: &str, stale: &dyn Fn() -> bool, f: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    if !youtube(url) {
        return f();
    }
    // (what nobody's waiting for: only while the hour has room for it, and counted at once — in_turn's has been)
    if BEHIND.get() && !COUNTED.get() && pace(|p| p.room(now(), hour()).map(|_| p.asked(now()))).is_err() {
        return Err(LIMITED.into());
    }
    paced(guard(), what(url), stale, || {
        let r = f().and_then(|t| if is_limited(&t) { Err(LIMITED.to_string()) } else { Ok(t) });
        if r.as_ref().is_err_and(|e| e == LIMITED) {
            pace(|p| p.refused(now(), knobs().1));
        }
        r
    })
}

// an answer that's YouTube refusing the connection, not answering: "too many requests" (429), or a "forbidden" (403)
// that isn't an answer of its API's
fn no(status: u16, text: &str) -> bool {
    status == 429 || status == 403 && !text.trim_start().starts_with('{')
}

fn paced((m, cv): &(Mutex<Guard>, Condvar), what: usize, stale: &dyn Fn() -> bool, f: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    if stale() {
        return Err(STALE.into());
    }
    let (mut front, mut behind, saving, minute) = (FRONT.get() || hurried() == 2, unwaited(), SAVING.get(), knobs().3);
    let mut g = m.lock().unwrap();
    if g.closed(what) {
        if behind || g.probe[what].is_some_and(|p| p.elapsed() < Duration::from_secs(8)) {
            return Err(LIMITED.into());
        }
        g.probe[what] = Some(Instant::now()); // (a check now and then)
    }
    g.front += u32::from(front);
    loop {
        if behind && !unwaited() {
            behind = false; // (somebody waits for it now)
            if hurried() == 2 && !front {
                front = true;
                g.front += 1;
            }
        }
        // (passed over while it waited; or, wanted by nobody yet, YouTube refused something meanwhile)
        let no = if stale() { STALE } else if behind && resting() { LIMITED } else { "" };
        if !no.is_empty() {
            g.front -= u32::from(front);
            return Err(no.into());
        }
        let now = Instant::now();
        g.tokens = (g.tokens + now.duration_since(g.at).as_secs_f64() * minute / 60.).min(BURST);
        g.at = now;
        // (what nobody's waiting for goes only while less than three of any kind are out, and leaves a few turns; the
        // rest doesn't count it)
        let (out, need) = if behind { (g.live + g.back, 1. + LEFT) } else { (g.live, if saving { 1. + LEAVE.load(Relaxed) as f64 } else { 1. }) };
        if out < TOGETHER && g.tokens >= need && (front || g.front == 0) {
            g.tokens -= 1.;
            *(if behind { &mut g.back } else { &mut g.live }) += 1;
            break;
        }
        let wait = if out >= TOGETHER { 5. } else { ((need - g.tokens) * 60. / minute).clamp(0.05, 1.) }; // (1: LEAVE may be less by then)
        g = cv.wait_timeout(g, Duration::from_secs_f64(wait)).unwrap().0;
    }
    g.front -= u32::from(front);
    cv.notify_all();
    drop(g);
    let r = f();
    let mut g = m.lock().unwrap();
    *(if behind { &mut g.back } else { &mut g.live }) -= 1;
    cv.notify_all();
    match &r {
        Err(e) if e == LIMITED => g.close(what),
        Ok(_) => g.until[what] = None, // (answered: it's over)
        Err(_) => {}
    }
    r
}

// ---------- the ceiling of what nobody pressed ----------

// (requests to YouTube in the last hour, of any kind, from which on these wait: a list of about four hundred songs is
// looked up whole, in about four minutes; YouTube has refused at some three hundred an hour)
pub(crate) const HOUR: usize = 260;
const REST: f64 = 600.; // (seconds without one after a refusal; twice as long at each other one within a day)
const REST_MOST: f64 = 28800.;
const EACH: f64 = 30.; // (seconds between two lookups in the hour after such a rest)

struct Pace {
    /// When each request to YouTube of the last hour went, of any kind (seconds since 1970, the oldest first).
    asked: VecDeque<f64>,
    /// When a lookup last went; till when none does, and when and how many times (within a day) YouTube has refused.
    took: f64,
    until: f64,
    last: f64,
    times: u32,
    changed: bool,
    /// Till when the lookups leave a fifth of the hour alone: a YouTube list waits to be read (leave_room).
    leave: f64,
}

static PACE: Mutex<Pace> = Mutex::new(Pace::new());
fn pace<T>(f: impl FnOnce(&mut Pace) -> T) -> T {
    f(&mut PACE.lock().unwrap())
}
fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64())
}

// the tests' knobs: the hour's most (NETHERFLOW_YT_HOUR), the rest's seconds (NETHERFLOW_YT_REST; the slow while after
// it six times as long), those between two lookups then (NETHERFLOW_SLOW_GAP), and how many the guard lets through a
// minute (NETHERFLOW_YT_MINUTE)
fn knobs() -> (usize, f64, f64, f64) {
    static K: OnceLock<(usize, f64, f64, f64)> = OnceLock::new();
    *K.get_or_init(|| {
        let n = |k: &str, d: f64| std::env::var(k).ok().and_then(|s| s.parse().ok()).filter(|x: &f64| *x > 0.).unwrap_or(d);
        (n("NETHERFLOW_YT_HOUR", HOUR as f64) as usize, n("NETHERFLOW_YT_REST", REST), n("NETHERFLOW_SLOW_GAP", EACH), n("NETHERFLOW_YT_MINUTE", PER_MINUTE))
    })
}
fn hour() -> usize {
    knobs().0
}

impl Pace {
    const fn new() -> Self {
        Self { asked: VecDeque::new(), took: 0., until: 0., last: 0., times: 0, changed: false, leave: 0. }
    }

    fn asked(&mut self, now: f64) {
        self.asked.push_back(now);
        self.asked.drain(..self.asked.len().saturating_sub(400)); // (guard() lets more through in an hour; these are enough to say no by)
        self.changed = true;
    }

    fn refused(&mut self, now: f64, rest: f64) {
        if now < self.until {
            self.until = self.until.max(now + rest); // (still resting, and what someone played was refused: not over yet)
        } else {
            self.times = if now - self.last < 86400. { self.times + 1 } else { 0 };
            self.until = now + (rest * 2f64.powi(self.times.min(10) as i32)).min(REST_MOST);
        }
        (self.last, self.changed) = (now, true);
    }

    // whether the hour has room for one; or in how many seconds to see again
    fn room(&mut self, now: f64, hour: usize) -> Result<(), f64> {
        self.asked.iter_mut().for_each(|t| *t = t.min(now)); // (a clock set back: what's ahead of it went just now)
        self.asked.retain(|t| now - t < 3600.);
        self.until = self.until.min(now + REST_MOST);
        if now < self.until {
            return Err(self.until - now);
        }
        match self.asked.len().checked_sub(hour) {
            Some(over) => Err(self.asked.get(over).map_or(3600., |t| t + 3600. - now)),
            None => Ok(()),
        }
    }

    // the hour after a rest, when lookups go one at a time
    fn slow(&self, now: f64, rest: f64) -> bool {
        now < self.until + 6. * rest
    }

    fn turn(&mut self, now: f64, (hour, rest, each, _): (usize, f64, f64, f64)) -> Result<(), f64> {
        self.room(now, if now < self.leave { hour - hour / 5 } else { hour })?;
        let next = self.took.min(now) + each;
        if self.slow(now, rest) && now < next {
            return Err(next - now);
        }
        self.took = now;
        self.asked(now); // (counted as it's given: two at once never take the hour's last)
        Ok(())
    }
}

thread_local!(static COUNTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// `f`, a lookup nobody pressed that asks YouTube once, in its turn (behind()) — or in how many seconds to ask again.
pub fn in_turn<T>(f: impl FnOnce() -> T) -> Result<T, f64> {
    pace(|p| p.turn(now(), knobs()))?;
    let was = COUNTED.replace(true);
    let out = behind(f);
    COUNTED.set(was);
    Ok(out)
}

/// Whether YouTube may be asked for a whole list nobody pressed just now (one read again by itself, page after page): the
/// hour has room, and it's not the slow one after a refusal.
pub fn room() -> bool {
    pace(|p| p.room(now(), hour()).is_ok() && !p.slow(now(), knobs().1))
}

/// In how many seconds YouTube may be asked for one of many, if not now — the hour is full, or it refused and rests: a long
/// list is saved (saved.rs) without a refusal half-way, and what's played meanwhile goes on.
pub fn room_in() -> Option<f64> {
    pace(|p| p.room(now(), hour()).err())
}

/// YouTube refused this connection and rests: nothing that nobody pressed is asked of it.
pub fn resting() -> bool {
    pace(|p| now() < p.until)
}

/// The streams of songs being saved refused, whatever they're asked with (flow::in_vain), or the player's "confirm you're
/// not a bot" met before anyone pressed (flow::ask_as): such a rest — what's pressed is still asked.
pub fn rest() {
    pace(|p| p.refused(now(), knobs().1));
}

/// Whether what's asked on this thread is something nobody is waiting for (behind(), and not since: want).
pub fn unwaited() -> bool {
    BEHIND.get() && hurried() == 0
}

/// A YouTube list is due a read and the hour has no room: the lookups, which take every turn that comes free, leave it
/// some of the next one.
pub fn leave_room() {
    pace(|p| p.leave = now() + 4500.);
}

/// The pace kept between runs, put in as the app starts; and what to keep, when it has changed (main.rs).
pub fn pace_load(v: &Value) {
    let n = |k: &str| v[k].as_f64().filter(|x| x.is_finite() && *x >= 0.).unwrap_or(0.);
    pace(|p| {
        p.asked = v["asked"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        (p.took, p.until, p.last, p.times) = (n("took"), n("until"), n("last"), n("times") as u32);
    });
}
pub fn pace_changed() -> Option<Value> {
    pace(|p| std::mem::take(&mut p.changed).then(|| p.kept()))
}
impl Pace {
    fn kept(&self) -> Value {
        json!({ "asked": self.asked.iter().map(|t| *t as u64).collect::<Vec<_>>(), "took": self.took, "until": self.until, "last": self.last, "times": self.times })
    }
}

// ---------- a host that says "too many requests" (429) ----------
// A stream's, a lyrics site, an episode's — not YouTube's lookups nor Apple's songs, which have rests of their own. It says when to
// come back (Retry-After): nothing's asked of it before, an hour at most. It doesn't: what nobody's waiting for (behind)
// leaves it alone, twice as long each time it says no again, and what's pressed is tried at its own growing waits (radio.rs:
// then_of). It answers: over. Legal, 28 Dec
struct No {
    of: String, // (the host — or the one address that led on to another, which said it)
    at: Option<Instant>, // (when it last did: None, its askers only gave up on it — gave_up)
    told: Instant, // (when it was last left alone, either way: what was sent before that says nothing of it)
    all: Instant,
    behind: Instant,
    times: u32,
}
static NOES: Mutex<Vec<No>> = Mutex::new(Vec::new());

/// How long what's asked on this thread still leaves an address's host alone (zero: it's asked now).
pub fn refused_for(url: &str) -> Duration {
    let (host, now) = (host_of(url), Instant::now());
    let l = NOES.lock().unwrap();
    let till = l.iter().filter(|n| n.of == host || n.of == url).map(|n| if unwaited() { n.all.max(n.behind) } else { n.all }).max();
    till.map_or(Duration::ZERO, |t| t.saturating_duration_since(now))
}

/// Whether an address's host said till when it's to be left alone, and that's still to come.
pub fn told(url: &str) -> bool {
    told_for(url).is_some()
}

/// How long still, in whole seconds as it says it (Retry-After).
pub fn told_for(url: &str) -> Option<String> {
    let (host, now) = (host_of(url), Instant::now());
    let till = NOES.lock().unwrap().iter().filter(|n| (n.of == host || n.of == url) && n.all > now).map(|n| n.all).max()?;
    Some((till - now).as_secs_f64().ceil().to_string())
}

/// Whether an address's host has said no since `t`: to a question just asked, or to another's while one waited its turn.
pub fn refused_since(url: &str, t: Instant) -> bool {
    let host = host_of(url);
    NOES.lock().unwrap().iter().any(|n| (n.of == host || n.of == url) && n.at >= Some(t))
}

/// As refused_since, and it didn't say till when (one that did is over once that time is).
pub fn refused_untold(url: &str, t: Instant) -> bool {
    let host = host_of(url);
    NOES.lock().unwrap().iter().any(|n| (n.of == host || n.of == url) && n.at >= Some(t) && Some(n.all) <= n.at)
}

/// A host (or an address) said no: `after`, its Retry-After (seconds, or a date); `secs`, its first rest when it says none.
pub fn said_no(of: &str, after: Option<&str>, secs: u64) {
    leave(of, after, secs, true);
}

/// What nobody's waiting for gave up on a host that's only busy: such a rest from all of that, and no "no" of the host's.
pub fn gave_up(of: &str, secs: u64) {
    leave(of, None, secs, false);
}

// (a Retry-After — seconds, or a date — in seconds from now: an hour at most)
fn said_secs(after: Option<&str>) -> Option<u64> {
    let till = |s: &str| u64::try_from(crate::shows::when(s) - crate::epoch_ms() as i64 / 1000).ok();
    after.and_then(|s| s.trim().parse::<u64>().ok().or_else(|| till(s))).filter(|s| *s > 0).map(|s| s.min(3600))
}

fn leave(of: &str, after: Option<&str>, secs: u64, refused: bool) {
    let now = Instant::now();
    let said = said_secs(after);
    let mut l = NOES.lock().unwrap();
    let i = l.iter().position(|n| n.of == of).unwrap_or_else(|| {
        l.push(No { of: of.into(), at: None, told: now, all: now, behind: now, times: 0 });
        l.len() - 1
    });
    let n = &mut l[i];
    n.at = if refused { Some(now) } else { n.at };
    n.told = now;
    n.times += u32::from(now >= n.behind); // (several asked at one moment: one refusal)
    let rest = (said.unwrap_or(secs) << n.times.saturating_sub(1).min(6)).min(3600);
    n.all = n.all.max(now + Duration::from_secs(said.unwrap_or(0)));
    n.behind = n.behind.max(now + Duration::from_secs(rest));
}

/// It answered what was sent then: its rest is over — but for the time it said itself, or a "no" since.
pub fn answered(of: &str, sent: Instant) {
    let now = Instant::now();
    NOES.lock().unwrap().retain(|n| now < n.all || sent < n.told || n.of != of);
}

/// The host of an address, as said_no is told of it.
pub fn host(url: &str) -> &str {
    host_of(url)
}

// what a host's answer says of that (at: the address asked, a test's stand-in's maybe; sent: when; words: a lookup's, not
// a stream's: any error of it that says when to come back is a no, but a 404, "there's none")
fn heard(url: &str, at: &str, sent: Instant, res: &ureq::http::Response<ureq::Body>, words: bool) {
    let till = res.headers().get("retry-after").and_then(|v| v.to_str().ok());
    match res.status().as_u16() {
        // (an error page that says when to come back is a no too; a stream's of YouTube's passes)
        s if s == 429 || (s >= 500 || words && s >= 400 && s != 404) && till.is_some() && !host_of(url).ends_with(".googlevideo.com") => {
            let own = host_of(&ureq::ResponseExt::get_uri(res).to_string()) == host_of(at);
            said_no(if own { host_of(url) } else { url }, till, 600);
        }
        200 | 206 | 404 => [host_of(url), url].iter().for_each(|of| answered(of, sent)),
        _ => {}
    }
}

/// A request's answer as text, whatever its status (a lookup reads what came). body: a POST's.
pub fn text(url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<String, String> {
    text_unless(url, headers, body, &|| false)
}

/// As text(), dropped from the guard's queue (STALE) if `stale` says its words have changed before its turn came.
pub fn text_unless(url: &str, headers: &[(&str, &str)], body: Option<&str>, stale: &dyn Fn() -> bool) -> Result<String, String> {
    let to = at(url)?;
    // (asked twice when it hangs: what the old app asked so — YouTube's reads, and the lookups by GET; not Apple's, its
    // charts' neither, which counts them, nor a POST of our own, which would count twice)
    let apple = host_of(url) == "itunes.apple.com";
    let (yt, counted) = (youtube(url), BEHIND.get()); // (what nobody's waiting for is counted before it's sent: guarded)
    // (its host said no a while ago, and nobody's waiting for this: not asked)
    if !yt && unwaited() && !refused_for(url).is_zero() {
        return Err("HTTP 429".into());
    }
    let kind = if what(url) == PLAY { 2 } else { usize::from(body.is_some()) };
    let twice = !apple && host_of(url) != "rss.marketingtools.apple.com" && (body.is_none() || yt) && !BEHIND.get();
    let headers: Vec<(String, String)> = headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let (body, from) = (body.map(str::to_string), url.to_string());
    let once = move |head: &dyn Fn()| -> Result<String, String> {
        if apple {
            apples().push(Instant::now());
        }
        let e = |e: ureq::Error| e.to_string();
        if yt && !counted {
            pace(|p| p.asked(now()));
        }
        // (a lookup: twelve seconds for the whole of it — a search waits no longer for a source that hangs)
        let send = || match &body {
            Some(b) => {
                let mut r = agent(&to).post(&to).config().timeout_global(Some(Duration::from_secs(12))).max_idle_age(lines::idle(host_of(&to))).build();
                for (k, v) in &headers {
                    r = r.header(k, v);
                }
                r.send(b.as_str())
            }
            None => {
                let mut r = agent(&to).get(&to).config().timeout_global(Some(Duration::from_secs(12))).max_idle_age(lines::idle(host_of(&to))).build();
                for (k, v) in &headers {
                    r = r.header(k, v);
                }
                r.call()
            }
        };
        let sent = Instant::now();
        // (a kept line that had broken: asked at once on a new one)
        let mut res = match send() {
            Err(ureq::Error::Io(_)) if body.is_none() || yt => {
                lines::doubt(host_of(&to));
                send()
            }
            r => r,
        }
        .map_err(e)?;
        head();
        // (Apple saying no, or not so fast: an error, not "no songs" — asked no more for now: search.rs)
        if apple && matches!(res.status().as_u16(), 403 | 429) {
            apple_no(res.headers().get("retry-after").and_then(|v| v.to_str().ok()));
            return Err(format!("HTTP {}", res.status().as_u16()));
        }
        if !yt && !apple {
            heard(&from, &to, sent, &res, true);
        }
        let status = res.status().as_u16();
        let text = res.body_mut().read_to_string().map_err(e)?;
        if yt && no(status, &text) {
            return Err(LIMITED.into());
        }
        Ok(text)
    };
    let r = reached(guarded(url, stale, || if twice { raced(host_of(&at(url)?), kind, once) } else { once(&|| {}) }));
    if yt && r.is_ok() {
        ANSWERS.fetch_add(1, Relaxed);
    }
    r
}

static ANSWERS: AtomicU32 = AtomicU32::new(0);
/// How often YouTube has answered since the app started (its searches, its player): a song that can't be had though it
/// did meanwhile isn't the line's fault (radio.rs: then_of).
pub fn answers() -> u32 {
    ANSWERS.load(Relaxed)
}

// (when Apple's catalogue was asked in the last minute)
fn apples() -> std::sync::MutexGuard<'static, Vec<Instant>> {
    static A: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
    let mut a = A.lock().unwrap();
    a.retain(|t| t.elapsed() < Duration::from_secs(60));
    a
}

// (it said no, or not so fast: till when it rests — ten minutes, or longer if it says so itself)
static APPLE_REST: Mutex<Option<Instant>> = Mutex::new(None);
pub(crate) fn apple_no(after: Option<&str>) {
    let till = Instant::now() + Duration::from_secs(said_secs(after).unwrap_or(0).max(600));
    let mut r = APPLE_REST.lock().unwrap();
    *r = Some(r.map_or(till, |t| t.max(till)));
}

/// How long still, in seconds, Apple's catalogue isn't asked for anything nobody pressed (0: it may be).
pub fn apple_rest() -> f64 {
    APPLE_REST.lock().unwrap().map_or(0., |t| t.saturating_duration_since(Instant::now()).as_secs_f64())
}

/// Whether Apple's catalogue may be asked for a page nobody has pressed yet (ahead.rs: page_room): it answers about twenty
/// questions a minute, and half of them are left for what someone does ask; none while it rests.
pub fn apple_room() -> bool {
    apples().len() < 10 && apple_rest() <= 0.
}

// (how long an answer of each kind takes to start: the last 20 of each — a slow connection is given three times its
// usual before it's asked again)
static TOOK: Mutex<[Vec<u64>; 3]> = Mutex::new([Vec::new(), Vec::new(), Vec::new()]);

// how long a request is waited on before its second: the page's (a lookup by GET 1.5 s, by POST 1.2 s, a stream's
// address 0.9 s) till five have told the usual; then three times that, 0.7 s at least, half its old limit at most
fn patience(kind: usize, took: &[u64]) -> Duration {
    let (after, most) = [(1500, 4000), (1200, 4000), (900, 2250)][kind];
    let mut t = took.to_vec();
    t.sort_unstable();
    Duration::from_millis(if t.len() >= 5 { (t[t.len() / 2] * 3).clamp(700, most) } else { after })
}

// `once` run; nothing begun after the patience: run once more alongside, the first good answer taken (the other's left
// to end unread). One turn of the guard's for both. Never twice while YouTube is limiting.
fn raced(host: &str, kind: usize, once: impl Fn(&dyn Fn()) -> Result<String, String> + Send + Sync + 'static) -> Result<String, String> {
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
            lines::doubt(host); // (the second on a line of its own)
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

/// A long text (a podcast's feed) read only till `enough` says so of what has come: 64 MB at most, and twelve seconds for
/// each read of it, not for the whole.
pub fn till(url: &str, headers: &[(&str, &str)], mut enough: impl FnMut(&[u8]) -> bool) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let (to, wait) = (at(url)?, Some(Duration::from_secs(12)));
    let send = || {
        let mut r = agent(&to).get(&to).config().timeout_global(None).timeout_recv_response(wait).timeout_per_read(wait).max_idle_age(lines::idle(host_of(&to))).build();
        for (k, v) in headers {
            r = r.header(*k, *v);
        }
        r.call()
    };
    // (a kept line that had broken: asked at once on a new one)
    let mut res = reached(match send() {
        Err(ureq::Error::Io(_)) => {
            lines::doubt(host_of(&to));
            send()
        }
        r => r,
    }
    .map_err(|e| e.to_string()))?;
    if res.status().as_u16() != 200 {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    let mut r = res.body_mut().with_config().limit(64 << 20).reader();
    let (mut out, mut buf) = (Vec::new(), vec![0u8; 64 << 10]);
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        out.extend_from_slice(&buf[..n]);
        if n == 0 || enough(&out) {
            return Ok(out);
        }
    }
}

/// A whole file's bytes (Gallery's: gallery.rs), `most` at most, read a piece at a time: `each` told how much has come,
/// and stopping it when it says false.
pub fn fetch(url: &str, most: u64, mut each: impl FnMut(u64) -> bool) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let to = at(url)?;
    let mut res = agent(&to).get(&to).header("User-Agent", "NetherFlow").config().timeout_global(Some(Duration::from_secs(600))).max_idle_age(lines::idle(host_of(&to))).build().call().map_err(|e| e.to_string())?;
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
    let (yt, idle) = (youtube(url), lines::idle(host_of(&to)));
    guarded(url, &|| false, || {
        let e = |e: ureq::Error| e.to_string();
        if yt && !BEHIND.get() {
            pace(|p| p.asked(now()));
        }
        let mut res = match body {
            Some(b) => {
                let mut r = agent(&to).post(&to).config().timeout_global(Some(Duration::from_secs(60))).max_idle_age(idle).build();
                for (k, v) in headers {
                    r = r.header(*k, *v);
                }
                r.send(b).map_err(e)?
            }
            None => {
                let mut r = agent(&to).get(&to).config().timeout_global(Some(Duration::from_secs(60))).max_idle_age(idle).build();
                for (k, v) in headers {
                    r = r.header(*k, *v);
                }
                r.call().map_err(e)?
            }
        };
        let status = res.status().as_u16();
        let text = res.body_mut().with_config().limit(32 << 20).read_to_string().map_err(e)?;
        if yt && no(status, &text) {
            return Err(LIMITED.into());
        }
        if status == 429 {
            return Err("HTTP 429".into()); // (told to slow down: its reader waits)
        }
        Ok(text)
    })
}

// Whether the terms are agreed to (about.rs)
static AGREED: AtomicBool = AtomicBool::new(cfg!(test));
pub fn agree(yes: bool) {
    AGREED.store(yes, Relaxed);
}
pub fn agreed() -> bool {
    AGREED.load(Relaxed)
}

/// A picture's bytes (a cover: 4 MB at most): none before the terms are agreed to.
pub fn bytes(url: &str) -> Result<Vec<u8>, String> {
    if !agreed() {
        return Err("not agreed to yet".into());
    }
    let to = at(url)?;
    let mut res = reached(agent(&to).get(&to).header("User-Agent", UA).config().max_idle_age(lines::idle(host_of(&to))).build().call().map_err(|e| {
        lines::doubt(host_of(&to));
        e.to_string()
    }))?;
    let code = res.status().as_u16();
    if code != 200 {
        // (too many asked, or busy and it says when to come back: left alone till then, ten minutes when it doesn't say — screen.rs)
        let said = said_secs(res.headers().get("retry-after").and_then(|v| v.to_str().ok()));
        if code == 403 || code == 429 || code >= 500 {
            crate::screen::refused(url, if code == 429 { said.or(Some(crate::screen::REST)) } else { said });
        }
        return Err(format!("HTTP {code}"));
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
    let (e, within, idle) = (|e: ureq::Error| e.to_string(), Some(Duration::from_secs(secs)), lines::idle(host_of(&to)));
    let mut res = if body.is_empty() {
        agent(&to).run(agent(&to).configure_request(req.body(()).map_err(|e| e.to_string())?).timeout_global(within).max_idle_age(idle).build()).map_err(e)?
    } else {
        agent(&to).run(agent(&to).configure_request(req.body(body).map_err(|e| e.to_string())?).timeout_global(within).max_idle_age(idle).build()).map_err(e)?
    };
    let head = res.headers().get(want).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let b = res.body_mut().with_config().limit(8 << 20).read_to_vec().map_err(e)?;
    Ok((res.status().as_u16(), head, b))
}

// a file asked for (`ask`, its redirects' history kept): from its start (`first`) always by its own address — an episode's
// goes by its counters, and each time one's played or saved is theirs to count —, a later part of it where that led, not
// round by there again (a release's comes by GitHub's own page at 0.23 s a piece); refused there: its own address, but
// never after a "too many requests". `live`: a station's, always by its own
fn straight(at: &str, first: bool, live: bool, ask: impl Fn(&str) -> Result<ureq::http::Response<ureq::Body>, String>) -> Result<ureq::http::Response<ureq::Body>, String> {
    let led = if first || live { at.to_string() } else { lines::led(at) };
    let mut res = ask(&led);
    if led != at && !res.as_ref().is_ok_and(|r| matches!(r.status().as_u16(), 200 | 206 | 416 | 429)) {
        lines::lost(at);
        res = ask(at);
    }
    let res = reached(res)?;
    if !live && matches!(res.status().as_u16(), 200 | 206) {
        lines::went(at, ureq::ResponseExt::get_redirect_history(&res));
    }
    Ok(res)
}

/// Bytes from..=last of a stream: (status, its whole length if told, the bytes). Thirty seconds for each read and no
/// limit on the whole, as open() has: a part coming slowly finishes instead of being thrown away and asked again.
pub fn part(url: &str, from: u64, last: u64) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    part_in(url, from, last, 30, false)
}

/// part(), with `secs` for each read — and with `some`, a range that stops part-way (its host hangs up, or gives nothing for
/// that long) is what came of it: its reader asks for the rest from there, on a new connection.
pub fn part_in(url: &str, from: u64, last: u64, secs: u64, some: bool) -> Result<(u16, Option<u64>, Vec<u8>), String> {
    let (at, sent) = (at(url)?, Instant::now());
    let mut res = straight(&at, from == 0, false, |to| {
        let r = agent(to).get(to).header("Range", format!("bytes={from}-{last}")).config();
        r.timeout_global(None).timeout_per_read(Some(Duration::from_secs(secs))).max_idle_age(lines::idle(host_of(to))).save_redirect_history(true).build().call().map_err(|e| {
            lines::doubt(host_of(to));
            e.to_string()
        })
    })?;
    heard(url, &at, sent, &res, false);
    let code = res.status().as_u16();
    let head = |k: &str| res.headers().get(k).and_then(|v| v.to_str().ok()).map(str::to_string);
    let total = head("content-range").and_then(|s| s.rsplit('/').next().and_then(|n| n.trim().parse().ok()));
    let total = if code == 200 { total.or(head("content-length").and_then(|n| n.parse().ok())) } else { total };
    let mut b = Vec::new();
    let Err(e) = std::io::Read::read_to_end(&mut res.body_mut().with_config().limit(64 << 20).reader(), &mut b) else { return Ok((code, total, b)) };
    lines::doubt(host_of(&lines::led(&at)));
    if some && code == 206 && !b.is_empty() {
        Ok((code, total, b))
    } else {
        Err(ureq::Error::from(e).to_string())
    }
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

/// Whether the last request reached nothing at all (no name found, no route): the line here, no host's fault.
pub fn nothing() -> bool {
    NOTHING.load(Relaxed)
}

/// The connection back (the system said so, or a test), or another one, never offline between the two (a phone's Wi-Fi and its
/// paid data): the lines made on the one before go nowhere. Counted, and the app woken to see it.
pub fn back() {
    lines::forget();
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
/// seconds to connect and thirty for each read, but no limit on the whole: it's read at the song's own pace. `live`: a
/// station's, which has no parts.
pub fn open(url: &str, range: Option<&str>, live: bool) -> Result<(u16, Vec<(&'static str, String)>, impl std::io::Read), String> {
    let (at, sent) = (at(url)?, Instant::now());
    let ask = |to: &str| {
        let mut r = agent(to).get(to).header("Accept-Encoding", "identity"); // (its bytes as they are: its length is theirs)
        if let Some(range) = range {
            r = r.header("Range", range);
        }
        r.config().timeout_global(None).timeout_per_read(Some(Duration::from_secs(30))).max_idle_age(lines::idle(host_of(to))).save_redirect_history(true).build().call().map_err(|e| {
            lines::doubt(host_of(to));
            e.to_string()
        })
    };
    let res = straight(&at, range.is_none_or(|r| r.starts_with("bytes=0-")), live, ask)?;
    heard(url, &at, sent, &res, false);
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

    // a host that says no is left alone: as long as it said, by everything; said nothing, only by what nobody's waiting for,
    // longer each time
    #[test]
    fn a_host_that_says_no_is_left_alone() {
        let left = |u: &str| (refused_for(u).as_secs_f64().round(), behind(|| refused_for(u)).as_secs_f64().round());
        let u = "https://no.example/one";
        assert_eq!(left(u), (0., 0.));
        said_no("no.example", None, 600);
        said_no("no.example", None, 600); // (the same moment's)
        assert_eq!((left(u), left("https://no.example/two"), left("https://yes.example/one")), ((0., 600.), (0., 600.), (0., 0.)));
        assert!(!told(u));
        let over = || NOES.lock().unwrap().iter_mut().for_each(|n| (n.all, n.behind) = (Instant::now(), Instant::now()));
        over();
        said_no("no.example", None, 600);
        assert_eq!(left(u), (0., 1200.));
        over();
        said_no("no.example", Some("30"), 600);
        assert_eq!(left(u), (30., 120.));
        assert!(told(u));
        said_no("no.example", Some("86400"), 600);
        assert_eq!(left(u), (3600., 3600.));
        // (a date: till then; one that's past, no time at all)
        said_no("later.example", Some("Thu, 31 Dec 2099 23:59:59 GMT"), 600);
        said_no("past.example", Some("Fri, 28 Nov 2025 02:30:00 GMT"), 600);
        assert_eq!((left("https://later.example/"), left("https://past.example/")), ((3600., 3600.), (0., 600.)));
        // (an address that led on to another host: that address alone)
        said_no("https://counter.example/a", Some("30"), 600);
        assert_eq!((left("https://counter.example/a").0, left("https://counter.example/b").0), (30., 0.));
        // (it answers what was asked before that: it rests on; what was asked since: over)
        let ok = ureq::http::Response::builder().status(200).body(ureq::Body::builder().data("")).unwrap();
        said_no("busy.example", None, 600);
        heard("https://busy.example/a", "http://127.0.0.1:1/busy.example/a", Instant::now() - Duration::from_millis(5), &ok, true);
        assert_eq!(left("https://busy.example/b"), (0., 600.));
        heard("https://busy.example/a", "http://127.0.0.1:1/busy.example/a", Instant::now(), &ok, true);
        assert_eq!(left("https://busy.example/b"), (0., 0.));
        // (since when it said no: what's asked after that isn't it; an error of a lookup's that names a time, a stream's not)
        let began = Instant::now();
        assert!(!refused_since("https://since.example/a", began));
        for (s, words, no) in [(403, false, false), (404, true, false), (403, true, true)] {
            let url = format!("https://since.example/{s}");
            crate::stream::fake::host(&url, move |_, c| drop(std::io::Write::write_all(c, format!("HTTP/1.1 {s} No\r\nRetry-After: 30\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes())));
            if words {
                let _ = get(&url, &[]);
            } else {
                let _ = open(&url, None, false);
            }
            assert_eq!(refused_since("https://since.example/b", began), no, "{s} {words}");
        }
        assert!(!refused_since("https://since.example/a", Instant::now() + Duration::from_millis(1)));
        // (one only busy, given up on by what nobody's waiting for: left alone by that, and it said no "no")
        gave_up("tired.example", 60);
        assert_eq!((left("https://tired.example/a"), refused_since("https://tired.example/a", began)), ((0., 60.), false));
        // (an answer to what was asked before that says nothing of it either; to what was asked since: over)
        heard("https://tired.example/a", "http://127.0.0.1:1/tired.example/a", began, &ok, true);
        assert_eq!(left("https://tired.example/a"), (0., 60.));
        heard("https://tired.example/a", "http://127.0.0.1:1/tired.example/a", Instant::now(), &ok, true);
        assert_eq!(left("https://tired.example/a"), (0., 0.));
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
        let gd = Arc::new((Mutex::new(Guard::new(0.)), Condvar::new()));
        let (changed, sent) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::new())));
        let ask = |name: &'static str, first: bool, can_go_stale: bool| {
            let (gd, changed, sent) = (gd.clone(), changed.clone(), sent.clone());
            std::thread::spawn(move || {
                let go = || paced(&gd, LOOK, &|| can_go_stale && changed.load(Relaxed), || Ok(sent.lock().unwrap().push(name)).map(|_| String::new()));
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

    // searches refused: a song's stream is still asked for, and a check now and then sees when it's over — made for what
    // someone picked, never for a lookup nobody waits for
    #[test]
    fn searches_and_streams_stop_by_themselves() {
        let gd = (Mutex::new(Guard::new(BURST)), Condvar::new());
        let ask = |what: usize, r: Result<String, String>| paced(&gd, what, &|| false, || r);
        let yes = || Ok::<_, String>("{}".to_string());
        assert_eq!(ask(LOOK, Err(LIMITED.into())), Err(LIMITED.into()));
        assert_eq!((ask(LOOK, yes()), ask(PLAY, yes())), (Err(LIMITED.into()), yes()));
        assert!(gd.0.lock().unwrap().closed(LOOK), "a song that played says nothing of the searches");
        gd.0.lock().unwrap().probe[LOOK] = Instant::now().checked_sub(Duration::from_secs(9));
        assert_eq!(behind(|| ask(LOOK, yes())), Err(LIMITED.into()));
        assert_eq!((ask(LOOK, yes()), ask(LOOK, yes())), (yes(), yes()));
        assert!(no(429, "{}") && no(403, "<html>") && !no(403, " {\"error\":{}}") && !no(200, "<html>"));
    }

    // what nobody's waiting for leaves room: a song picked while two lookups are out, and all the turns they may take are
    // taken, goes at once
    #[test]
    fn lookups_leave_room_for_what_someone_picks() {
        let gd = std::sync::Arc::new((Mutex::new(Guard::new(LEFT + 2.)), Condvar::new()));
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let wait = std::sync::Arc::new(Mutex::new(wait));
        let out: Vec<_> = (0..2)
            .map(|_| {
                let (gd, wait) = (gd.clone(), wait.clone());
                std::thread::spawn(move || behind(|| paced(&gd, LOOK, &|| false, || wait.lock().unwrap().recv().map(|_| String::new()).map_err(|e| e.to_string()))))
            })
            .collect();
        while gd.0.lock().unwrap().back < 2 {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(gd.0.lock().unwrap().tokens < 1. + LEFT);
        let t = Instant::now();
        for _ in 0..3 {
            assert_eq!(paced(&gd, PLAY, &|| false, || Ok(String::new())), Ok(String::new()));
        }
        assert!(t.elapsed() < Duration::from_millis(900), "{:?}", t.elapsed());
        go.send(()).unwrap();
        go.send(()).unwrap();
        assert!(out.into_iter().all(|t| t.join().unwrap().is_ok()));
        let g = gd.0.lock().unwrap();
        assert_eq!((g.live, g.back), (0, 0));
    }

    // a lookup nobody was waiting for, waiting for its turn after all else, goes at once when somebody does wait for it (flow.rs:
    // Once) — on a thread of its own too (as_here)
    #[test]
    fn a_lookup_somebody_waits_for_after_all_goes_at_once() {
        let gd = Arc::new((Mutex::new(Guard::new(1.)), Condvar::new())); // (a turn for what's picked, none for the rest: LEFT)
        let by = Arc::<AtomicU8>::default();
        let (g, b, t) = (gd.clone(), by.clone(), Instant::now());
        let ahead = std::thread::spawn(move || {
            let ask = || (paced(&g, LOOK, &|| false, || Ok(String::new())), unwaited());
            wanted(&b, || behind(|| std::thread::scope(|s| s.spawn(as_here(ask)).join().unwrap())))
        });
        std::thread::sleep(Duration::from_millis(100));
        assert!(!ahead.is_finished() && gd.0.lock().unwrap().front == 0);
        front(|| want(&by));
        gd.1.notify_all();
        assert_eq!(ahead.join().unwrap(), (Ok(String::new()), false));
        assert!(t.elapsed() < Duration::from_millis(900), "{:?}", t.elapsed());
        let g = gd.0.lock().unwrap();
        assert_eq!((g.front, g.live, g.back), (0, 0, 0));
    }

    // songs being saved leave two turns to one picked meanwhile, till the last of them is on its way
    #[test]
    fn songs_being_saved_leave_turns_to_one_picked() {
        let gd = std::sync::Arc::new((Mutex::new(Guard::new(2.)), Condvar::new()));
        LEAVE.store(2, Relaxed);
        let (g, t) = (gd.clone(), Instant::now());
        let saved = std::thread::spawn(move || saving(|| paced(&g, PLAY, &|| false, || Ok(String::new()))));
        std::thread::sleep(Duration::from_millis(50));
        for _ in 0..2 {
            assert_eq!(front(|| paced(&gd, PLAY, &|| false, || Ok(String::new()))), Ok(String::new()));
        }
        assert!(t.elapsed() < Duration::from_millis(900) && !saved.is_finished(), "{:?}", t.elapsed());
        LEAVE.store(0, Relaxed);
        assert!(saved.join().unwrap().is_ok() && t.elapsed() < Duration::from_millis(2500), "{:?}", t.elapsed());
    }

    const K: (usize, f64, f64, f64) = (HOUR, REST, EACH, PER_MINUTE);

    // under the ceiling a lookup goes whenever it's asked for; at 260 requests in the hour, of any kind, none till the
    // oldest is an hour old — the app started again or not
    #[test]
    fn lookups_nobody_pressed_wait_for_the_hour() {
        let (mut p, z) = (Pace::new(), 1e6);
        for i in 0..120 {
            p.asked(z + 1000. + f64::from(i)); // (played and searched)
        }
        for i in 120..HOUR {
            assert_eq!(p.turn(z + 1100. + i as f64 / 2., K), Ok(()));
        }
        let kept = p.kept();
        for mut p in [p, Pace { asked: kept["asked"].as_array().unwrap().iter().filter_map(Value::as_f64).collect(), ..Pace::new() }] {
            assert_eq!((p.turn(z + 1300., K), p.asked.len()), (Err(3300.), HOUR));
            assert_eq!((p.turn(z + 4600., K), p.turn(z + 4600., K), p.turn(z + 4601., K)), (Ok(()), Err(1.), Ok(())));
            p.leave = z + 9000.; // (a list waiting to be read: from four fifths of it on none goes)
            assert!(p.turn(z + 4602., K).is_err() && p.room(z + 4602., HOUR + 1).is_ok());
            assert_eq!((p.room(z + 900., HOUR - 1), p.asked.len()), (Err(3600.), HOUR - 1), "a clock set back: they went just now");
        }
        // (a whole day of lookups asked for as fast as they go: never more than its most in any hour)
        let (mut p, mut now, mut went) = (Pace::new(), 1e6, Vec::new());
        while now < 1e6 + 86400. {
            match p.turn(now, K) {
                Ok(()) => went.push(now),
                Err(wait) => now += wait,
            }
            now += 0.5;
        }
        assert!(went.windows(HOUR + 1).all(|w| w[HOUR] - w[0] >= 3600.) && went.len() > 23 * HOUR, "{}", went.len());
    }

    // refused: none for ten minutes, then one every 30 seconds for an hour, then as before; refused again, twice as long —
    // forgotten after a day without one. All of it kept between runs
    #[test]
    fn a_refusal_rests_the_lookups_longer_each_time() {
        let mut p = Pace::new();
        let turn = |p: &mut Pace, at: f64| p.turn(1e6 + at, K).map_err(f64::round);
        assert_eq!((turn(&mut p, -2.), turn(&mut p, -2.)), (Ok(()), Ok(())), "none refused yet: no pace of its own");
        p.refused(1e6, REST);
        assert_eq!(turn(&mut p, 10.), Err(590.));
        p.refused(1e6 + 500., REST); // (what someone played, refused still)
        assert_eq!(turn(&mut p, 1000.), Err(100.));
        let k = p.kept();
        let n = |x: &str| k[x].as_f64().unwrap();
        p = Pace { took: n("took"), until: n("until"), last: n("last"), times: n("times") as u32, ..p };
        assert_eq!((turn(&mut p, 1130.), turn(&mut p, 1131.), turn(&mut p, 1160.)), (Ok(()), Err(29.), Ok(())), "one every 30 seconds");
        assert!(p.slow(1e6 + 4690., REST) && !p.slow(1e6 + 4701., REST));
        assert_eq!((turn(&mut p, 4701.), turn(&mut p, 4701.)), (Ok(()), Ok(())), "an hour later, as before");
        p.refused(1e6 + 5000., REST);
        assert_eq!(p.room(1e6 + 5000., HOUR), Err(1200.));
        p.refused(1e6 + 7000., REST);
        assert_eq!(p.room(1e6 + 7000., HOUR), Err(2400.));
        for i in 0..9 {
            p.refused(1e6 + 40000. * f64::from(i + 1), REST);
        }
        assert_eq!(p.room(1e6 + 360000., HOUR), Err(REST_MOST));
        p.refused(1e6 + 460000., REST);
        assert_eq!(p.room(1e6 + 460000., HOUR), Err(600.));
    }

    // a hung request is asked once more, after the page's wait, and the second's answer is taken
    #[test]
    fn a_hung_request_asked_again() {
        use std::sync::atomic::AtomicU32;
        let n = std::sync::Arc::new(AtomicU32::new(0));
        let (m, t) = (n.clone(), Instant::now());
        let r = raced("", 2, move |head| {
            if m.fetch_add(1, Relaxed) == 0 {
                std::thread::sleep(Duration::from_secs(5));
                return Err("late".into());
            }
            head();
            Ok("second".into())
        });
        assert_eq!((r, n.load(Relaxed)), (Ok("second".to_string()), 2));
        assert!(t.elapsed() >= Duration::from_millis(900) && t.elapsed() < Duration::from_millis(1800), "{:?}", t.elapsed());
        assert_eq!((patience(0, &[]).as_millis(), patience(1, &[100; 5]).as_millis(), patience(1, &[900; 5]).as_millis(), patience(2, &[9000; 5]).as_millis()), (1500, 700, 2700, 2250));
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
    let (at, sent) = (at(url)?, Instant::now());
    let r = agent(&at).get(&at).header("Accept-Encoding", "identity").header("Range", range);
    let res = r.config().timeout_global(None).timeout_per_read(Some(Duration::from_secs(10))).max_idle_age(lines::idle(host_of(&at))).build().call();
    let res = reached(res.map_err(|e| {
        lines::doubt(host_of(&at));
        e.to_string()
    }))?;
    heard(url, &at, sent, &res, false);
    let head = ["content-length", "content-range", "accept-ranges"].into_iter().filter_map(|k| Some((k, res.headers().get(k)?.to_str().ok()?.to_string()))).collect();
    Ok((res.status().as_u16(), head, res.into_body().into_reader()))
}
