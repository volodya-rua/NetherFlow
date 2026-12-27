// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The lines to the hosts, for net.rs: what a request waits for before a word of it is sent.
//
// A host's address is kept: the system forgets Apple's after fifteen seconds, and every request asked it again — 0.03 to
// 0.7 s of a search. A line is kept while its host keeps it (a hundred seconds; it was fifteen), and one is made ahead of a
// request that's about to come (ready: Search opened, a key typed) — the connection alone, nothing asked on it. One that
// turns out dead (the computer slept, the Wi-Fi changed) is doubted: the next request to that host makes a new one.
use std::collections::HashMap;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{ConnectionDetails, Connector, DefaultConnector, NextTimeout, Transport};

/// How long a line nobody uses is kept (YouTube's streams close theirs after 119 s, Apple's covers after 115).
pub const LIVE: Duration = Duration::from_secs(100);
// one never used is closed sooner: by Apple's search after 19 s, by the streams after 60
const UNUSED: Duration = Duration::from_secs(55);
// an address is taken as it is for a minute, then looked up again behind the request that uses it, for ten; then waited for
const AGAIN: Duration = Duration::from_secs(60);
const KEEP: Duration = Duration::from_secs(600);

struct Host {
    looked: Instant,
    used: Option<Instant>,
    at: Vec<SocketAddr>,
}
static HOSTS: LazyLock<Mutex<HashMap<String, Host>>> = LazyLock::new(Default::default);
static DOUBT: Mutex<Vec<String>> = Mutex::new(Vec::new());
thread_local!(static AHEAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

// "host:port" of an address
fn name(uri: &Uri) -> String {
    let port = uri.port_u16().unwrap_or(if uri.scheme_str() == Some("https") { 443 } else { 80 });
    format!("{}:{port}", uri.host().unwrap_or(""))
}

/// The hosts' addresses, kept.
#[derive(Debug, Default)]
pub struct Names(DefaultResolver);

impl Resolver for Names {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let (name, now) = (name(uri), Instant::now());
        let used = (!AHEAD.get()).then_some(now);
        if let Some(h) = HOSTS.lock().unwrap().get_mut(&name).filter(|h| h.looked.elapsed() < KEEP) {
            h.used = used.or(h.used);
            if h.looked.elapsed() > AGAIN {
                h.looked = now; // (once, not by every request meanwhile)
                let n = name.clone();
                std::thread::spawn(move || {
                    if let Some(at) = n.to_socket_addrs().ok().map(Vec::from_iter).filter(|a| !a.is_empty()) {
                        put(n, at, None);
                    }
                });
            }
            let mut all = self.empty();
            h.at.iter().take(16).for_each(|a| all.push(*a));
            return Ok(all);
        }
        let all = self.0.resolve(uri, config, timeout)?;
        put(name, all.to_vec(), used);
        Ok(all)
    }
}

fn put(name: String, at: Vec<SocketAddr>, used: Option<Instant>) {
    let mut hosts = HOSTS.lock().unwrap();
    let used = used.or(hosts.get(&name).and_then(|h| h.used));
    hosts.insert(name, Host { looked: Instant::now(), used, at });
}

/// The connections themselves: one made ahead taken when there is one, else made now.
#[derive(Debug, Default)]
pub struct Lines {
    by: DefaultConnector,
    ready: Mutex<Vec<(String, Instant, Box<dyn Transport>)>>,
}

impl Connector<()> for Lines {
    type Out = Box<dyn Transport>;
    fn connect(&self, d: &ConnectionDetails, _: Option<()>) -> Result<Option<Self::Out>, ureq::Error> {
        let name = name(d.uri);
        if !AHEAD.get() {
            let mut ready = self.ready.lock().unwrap();
            let doubted = d.config.max_idle_age().is_zero();
            ready.retain(|x| x.1.elapsed() < UNUSED && !(doubted && x.0 == name));
            while let Some(i) = ready.iter().rposition(|x| x.0 == name) {
                let mut line = ready.remove(i).2;
                if line.is_open() {
                    return Ok(Some(line));
                }
            }
        }
        // (the certificates' list made once for the app: a request with a time limit of its own made it anew at every line)
        let d = ConnectionDetails { uri: d.uri, addrs: again(&d.addrs), config: d.config, request_level: false, resolver: d.resolver, now: d.now, timeout: d.timeout, current_time: d.current_time.clone(), run_connector: d.run_connector.clone(), register_shutdown: d.register_shutdown.clone() };
        let made = self.by.connect(&d, None);
        if made.is_err() {
            HOSTS.lock().unwrap().remove(&name); // (its address may have changed)
        }
        let Some(mut line) = made? else { return Ok(None) };
        if AHEAD.get() {
            // (what a host says by itself on a new line — the keys for a next one — is read now: it's quiet then, and seen
            // to be open when it's taken)
            let _ = line.await_input(NextTimeout { after: Duration::from_millis(300).into(), ..Default::default() });
            let mut ready = self.ready.lock().unwrap();
            ready.retain(|x| x.1.elapsed() < UNUSED);
            ready.push((name, Instant::now(), line));
            return Err(ureq::Error::ConnectionFailed); // (made: nothing's asked on it now)
        }
        Ok(Some(line))
    }
}

fn again(a: &ResolvedSocketAddrs) -> ResolvedSocketAddrs {
    let mut all = ResolvedSocketAddrs::from_fn(|_| SocketAddr::from(([0, 0, 0, 0], 0)));
    a.iter().for_each(|x| all.push(*x));
    all
}

/// How long a line to this host may have been idle to be used again: LIVE, or not at all when one was doubted, or the
/// computer slept.
pub fn idle(host: &str) -> Duration {
    static LAST: Mutex<Option<(SystemTime, Instant)>> = Mutex::new(None);
    if slept(&LAST, (SystemTime::now(), Instant::now())) {
        forget();
    }
    let mut d = DOUBT.lock().unwrap();
    match d.iter().position(|h| h == host) {
        Some(i) => {
            d.swap_remove(i);
            Duration::ZERO
        }
        None => LIVE,
    }
}

// Whether it slept since this was last asked (a phone in a pocket, a laptop closed): the clock on the wall went on, and
// Linux's and Android's own stood still — a line an hour old looks young there, and what's asked on it is never answered.
fn slept(last: &Mutex<Option<(SystemTime, Instant)>>, now: (SystemTime, Instant)) -> bool {
    last.lock().unwrap().replace(now).is_some_and(|was| now.0.duration_since(was.0).unwrap_or_default() > now.1 - was.1 + Duration::from_secs(20))
}

/// A line to this host broke or hangs: the next request makes a new one.
pub fn doubt(host: &str) {
    let mut d = DOUBT.lock().unwrap();
    if !d.iter().any(|h| h == host) {
        d.push(host.into());
    }
}

/// The connection came back, or is another one: nothing kept is to be trusted.
pub fn forget() {
    for (name, _) in HOSTS.lock().unwrap().drain() {
        doubt(name.rsplit_once(':').map_or("", |x| x.0));
    }
}

// Where an address led, and the hosts it came by. A podcast's file is reached by way of two or three counters' hosts, and
// every part asked of it — a seek, each megabyte of one being saved — went round by them again: 1 to 3 s. Its later parts
// only: from its start it's always asked by its own address (net.rs: straight).
static LED: Mutex<Vec<Led>> = Mutex::new(Vec::new());
struct Led {
    from: String,
    to: String,
    by: Vec<String>,
    at: Instant,
}

/// Where this address led the last time, for ten minutes (nowhere else: itself).
pub fn led(from: &str) -> String {
    let l = LED.lock().unwrap();
    l.iter().rev().find(|x| x.from == from && x.at.elapsed() < KEEP).map_or(from, |x| &x.to).into()
}

/// An answer came (its request with save_redirect_history): where it led is kept, if elsewhere.
pub fn went(from: &str, by: Option<&[Uri]>) {
    let Some([_, .., to]) = by else { return };
    let mut l = LED.lock().unwrap();
    l.retain(|x| x.from != from && x.at.elapsed() < KEEP);
    l.push(Led { from: from.into(), to: to.to_string(), by: by.into_iter().flatten().filter_map(place).collect(), at: Instant::now() });
}

/// It isn't given there any more: its own address again.
pub fn lost(from: &str) {
    LED.lock().unwrap().retain(|x| x.from != from);
}

fn place(u: &Uri) -> Option<String> {
    Some(format!("{}://{}", u.scheme_str()?, u.authority()?))
}

/// The hosts a file is likely reached by (ready's): its address's own, those named in it (a counter's address has the
/// next one's in it: …/redirect.mp3/traffic.host.fm/…), and those another address of the same host came by.
pub fn way(url: &str) -> Vec<String> {
    let Some(first) = url.parse::<Uri>().ok().as_ref().and_then(place) else { return Vec::new() };
    let named = |s: &&str| s.split_once('.').is_some_and(|x| !x.0.is_empty()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b)) && s.rsplit('.').next().is_some_and(|e| (2..=6).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_lowercase()) && !["mpga", "aac", "ogg", "opus", "flac", "wav", "php", "xml", "html"].contains(&e));
    let mut all = vec![first.clone()];
    let path = url.split(['?', '#']).next().unwrap_or("").rsplit_once('/').map_or("", |x| x.0); // (without the file's own name)
    all.extend(path.split('/').skip(3).filter(named).map(|h| format!("https://{h}")));
    all.extend(LED.lock().unwrap().iter().rev().find(|x| x.by.first() == Some(&first)).map(|x| x.by.clone()).unwrap_or_default());
    let mut seen = std::collections::HashSet::new();
    all.retain(|h| seen.insert(h.clone()));
    all.truncate(6);
    all
}

/// Lines to these hosts (a name: over https; or scheme://name:port) made ahead, for what's about to be asked of them: the
/// connections alone, no request sent. Not to one asked in the last 40 s (its line is still there), nor when one was made
/// in the last 50 — 12 for Apple, who drops a line nothing's asked on after 19.
pub fn ready<H: AsRef<str>>(hosts: &[H]) {
    static MADE: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
    for h in hosts.iter().map(AsRef::as_ref) {
        let Ok(to) = super::at(&if h.contains("://") { format!("{h}/") } else { format!("https://{h}/") }) else { return };
        let Ok(uri) = to.parse::<Uri>() else { return };
        if HOSTS.lock().unwrap().get(&name(&uri)).and_then(|x| x.used).is_some_and(|t| t.elapsed().as_secs() < 40) {
            continue;
        }
        let mut made = MADE.lock().unwrap();
        made.retain(|x| x.1.elapsed().as_secs() < if x.0.ends_with(".apple.com") { 12 } else { 50 });
        if made.iter().any(|x| x.0 == h) {
            continue;
        }
        made.push((h.to_string(), Instant::now()));
        let _ = std::thread::Builder::new().name("line".into()).spawn(move || {
            AHEAD.set(true);
            let _ = super::agent(&to).head(&to).config().max_idle_age(Duration::ZERO).build().call();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::Arc;

    // the hosts a podcast's file comes by: those named in its address, then those the last one of that counter's came by
    #[test]
    fn the_way_to_an_episode() {
        let (a, end) = ("https://count.example/track/15E3G4/traffic.host.fm/GLT45.mp3", "https://dcs.host.fm/x/GLT45.mp3?k=1");
        assert_eq!(way(&format!("{a}?updated=1")), ["https://count.example", "https://traffic.host.fm"]);
        let u = |s: &str| s.parse::<Uri>().unwrap();
        went(a, Some(&[u(a), u("https://traffic.host.fm/GLT45.mp3"), u(end)]));
        assert_eq!(led(a), end);
        assert_eq!(way("https://count.example/track/15E3G4/traffic.host.fm/B.mp3"), ["https://count.example", "https://traffic.host.fm", "https://dcs.host.fm"]);
        lost(a);
        went("https://one.example/a.mp3", Some(&[u("https://one.example/a.mp3")]));
        assert_eq!((led(a), led("https://one.example/a.mp3")), (a.to_string(), "https://one.example/a.mp3".to_string()));
        assert_eq!(way("https://files.example/shows/an.episode.mp3"), ["https://files.example"], "the file's own name is no host");
        assert_eq!(way("radio:1|mp3"), Vec::<String>::new());
    }

    // an hour gone by on the wall while the app's own clock went on by a second: it slept, said once; a clock set back isn't
    #[test]
    fn a_sleep_is_seen() {
        let (last, wall, own) = (Mutex::new(None), SystemTime::now(), Instant::now());
        let at = |w: u64, o: u64| slept(&last, (wall + Duration::from_secs(w), own + Duration::from_secs(o)));
        assert_eq!([at(9000, 0), at(9060, 60), at(12660, 61), at(12661, 62), at(100, 63)], [false, false, true, false, false]);
    }

    // a line made ahead: nothing is asked on it, and the next request goes out on it — one connection in all, not two;
    // one doubted isn't used
    #[test]
    fn a_line_made_ahead_is_used() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (lines, asked) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (n, a) = (lines.clone(), asked.clone());
        std::thread::spawn(move || {
            for s in l.incoming() {
                let (mut s, a) = (s.unwrap(), a.clone());
                n.fetch_add(1, SeqCst);
                std::thread::spawn(move || {
                    let mut b = [0; 4096];
                    while s.read(&mut b).is_ok_and(|k| k > 0) {
                        a.fetch_add(1, SeqCst);
                        let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
                    }
                });
            }
        });
        let agent = ureq::Agent::with_parts(ureq::Agent::config_builder().build(), Lines::default(), Names::default());
        let (to, host) = (format!("http://localhost:{port}/"), format!("localhost:{port}"));
        let ask = || agent.get(&to).config().max_idle_age(idle("localhost")).build().call().unwrap().body_mut().read_to_string().unwrap();
        AHEAD.set(true);
        assert!(agent.head(&to).config().max_idle_age(Duration::ZERO).build().call().is_err());
        AHEAD.set(false);
        let count = || (lines.load(SeqCst), asked.load(SeqCst));
        assert_eq!(count(), (1, 0));
        assert!(HOSTS.lock().unwrap()[&host].used.is_none());
        assert_eq!((ask(), count()), ("ok".to_string(), (1, 1)));
        assert_eq!((ask(), count()), ("ok".to_string(), (1, 2)));
        assert!(HOSTS.lock().unwrap()[&host].used.is_some());
        doubt("localhost");
        assert_eq!((ask(), count()), ("ok".to_string(), (2, 3)));
    }
}
