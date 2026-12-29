// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Listen together's line to NetherFlow's relay: a WebSocket (its client's side, every frame masked) carrying the little
// of MQTT 3.1.1 the page's tgMqtt speaks — connect, subscribe to one topic, publish and take messages at QoS 0, a ping
// every 20 s. To the real relay over TLS (rustls, with the roots ureq trusts); to the tests' stand-in, plain — its
// address from net::at, as every request's, so a test run never reaches the real relay (and with no internet, nowhere).
// NetherFlow's own relay down: the public MQTT relays the page falls back on, in an order the code picks — one after
// another (connect: Listen together), or all at once, settled in their order (first: playlists edited together).
use super::pack::{b64, random, sha1};
use crate::net;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub const NF_RELAY: &str = "wss://netherflow-relay.netherflow.workers.dev/mqtt";
/// The public relays (the page's TG_BROKERS): a backup while NetherFlow's own can't be reached, and where members still on
/// an older NetherFlow are. ponytail: they go once every NetherFlow out there knows its own relay, as on the page.
pub const PUBLIC: [&str; 3] = ["wss://broker.emqx.io:8084/mqtt", "wss://broker.hivemq.com:8884/mqtt", "wss://test.mosquitto.org:8081/mqtt"];
/// How many relays there are to try.
pub const ALL: usize = 1 + PUBLIC.len();

/// The relays in the order to try them (the page's relays): NetherFlow's own, then the public ones in an order `seed`
/// picks — the same on every device for one code, so two people meet on the same one.
pub fn relays(seed: u32) -> [&'static str; ALL] {
    let s = seed as usize;
    [NF_RELAY, PUBLIC[s % 3], PUBLIC[(s + 1) % 3], PUBLIC[(s + 2) % 3]]
}

/// What's told what comes on a line (shared by the tries).
pub type On = Arc<dyn Fn(Ev) + Send + Sync>;

trait Io: Read + Write + Send {}
impl<T: Read + Write + Send> Io for T {}

/// A connection up: what's given to it published on its topic; dropped or closed, it leaves.
pub struct Conn(mpsc::Sender<Option<(u8, Vec<u8>)>>);

impl Conn {
    pub fn publish(&self, payload: Vec<u8>) {
        let _ = self.0.send(Some((0x30, payload)));
    }
    /// … and kept on the relay for whoever comes next (MQTT's retain: a playlist edited together's latest copy — collab.rs).
    pub fn keep(&self, payload: Vec<u8>) {
        let _ = self.0.send(Some((0x31, payload)));
    }
    pub fn close(&self) {
        let _ = self.0.send(None);
    }
}

/// What the connection says: a message on its topic (anyone's: ours too), or that it dropped.
pub enum Ev {
    Msg(Vec<u8>),
    Dropped,
}

// a WebSocket frame from the client: FIN, its kind, its length, the mask and the bytes masked
fn frame(op: u8, data: &[u8]) -> Vec<u8> {
    let n = data.len();
    let mut f = vec![0x80 | op];
    if n < 126 {
        f.push(0x80 | n as u8);
    } else if n < 65536 {
        f.push(0x80 | 126);
        f.extend((n as u16).to_be_bytes());
    } else {
        f.push(0x80 | 127);
        f.extend((n as u64).to_be_bytes());
    }
    let mask = random(4);
    f.extend(&mask);
    f.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    f
}

// an MQTT packet: its first byte, its length as MQTT writes it, its body
fn packet(head: u8, body: &[u8]) -> Vec<u8> {
    let (mut p, mut n) = (vec![head], body.len());
    loop {
        let x = (n % 128) as u8;
        n /= 128;
        p.push(if n > 0 { x | 128 } else { x });
        if n == 0 {
            break;
        }
    }
    p.extend(body);
    p
}

fn mqtt_str(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    [&[(b.len() >> 8) as u8, b.len() as u8][..], b].concat()
}

// The bytes that came: WebSocket frames, and in them, MQTT packets (a frame may hold several, or part of one).
#[derive(Default)]
struct Reader {
    ws: Vec<u8>,
    mq: Vec<u8>,
}

/// The most a frame or a packet may be: one said to be longer lets the line go (the biggest message sent is a playlist's
/// copy, 240 KB at most — collab.rs; anyone can send to a public relay's topic, and a relay can say any length).
const MOST: u64 = 1 << 20;

impl Reader {
    // what's whole so far: MQTT packets (their first byte, their body); Err: the relay closed it, or said a message longer
    // than MOST. `pong`: a ping's answer to send.
    fn take(&mut self, pong: &mut Vec<Vec<u8>>) -> Result<Vec<(u8, Vec<u8>)>, ()> {
        loop {
            let b = &self.ws;
            if b.len() < 2 {
                break;
            }
            let (op, masked, n7) = (b[0] & 15, b[1] & 128 != 0, b[1] & 127);
            let (n, mut at) = match n7 {
                126 if b.len() >= 4 => (u16::from_be_bytes([b[2], b[3]]) as u64, 4),
                127 if b.len() >= 10 => (u64::from_be_bytes(b[2..10].try_into().unwrap()), 10),
                126 | 127 => break,
                n => (n as u64, 2),
            };
            if n > MOST {
                return Err(()); // (before any sum is made with it: a length near 2^64 once overflowed one)
            }
            let n = n as usize;
            let mask: Option<[u8; 4]> = if masked { b.get(at..at + 4).map(|m| m.try_into().unwrap()) } else { Some([0; 4]) };
            let Some(mask) = mask else { break };
            at += if masked { 4 } else { 0 };
            if b.len() < at + n {
                break;
            }
            let data: Vec<u8> = b[at..at + n].iter().enumerate().map(|(i, x)| x ^ mask[i % 4]).collect();
            self.ws.drain(..at + n);
            match op {
                0 | 2 => self.mq.extend(data), // (binary, or a binary one's continuation)
                8 => return Err(()),
                9 => pong.push(frame(10, &data)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        loop {
            let b = &self.mq;
            let (mut n, mut mul, mut i) = (0usize, 1usize, 1usize);
            loop {
                let Some(&c) = b.get(i) else { return Ok(out) };
                i += 1;
                n += (c & 127) as usize * mul;
                mul *= 128;
                if c & 128 == 0 {
                    break;
                }
                if mul > 128usize.pow(3) {
                    return Err(());
                }
            }
            if n as u64 > MOST {
                return Err(());
            }
            if b.len() < i + n {
                return Ok(out);
            }
            out.push((b[0], b[i..i + n].to_vec()));
            self.mq.drain(..i + n);
        }
    }
}

// some bytes from the line, if any came (Err: it's closed)
fn pull(io: &mut dyn Io, r: &mut Reader) -> Result<(), ()> {
    let mut buf = [0u8; 16384];
    match io.read(&mut buf) {
        Ok(0) => Err(()),
        Ok(n) => {
            r.ws.extend(&buf[..n]);
            Ok(())
        }
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(()),
        Err(_) => Err(()),
    }
}

fn send(io: &mut dyn Io, bytes: &[u8]) -> std::io::Result<()> {
    io.write_all(bytes)?;
    io.flush()
}

// TLS to the relay, its handshake done (within the socket's own waits)
fn tls(host: &str, tcp: &mut TcpStream) -> Result<rustls::ClientConnection, String> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|e| e.to_string())?;
    let mut c = rustls::ClientConnection::new(Arc::new(cfg), name).map_err(|e| e.to_string())?;
    while c.is_handshaking() {
        c.complete_io(tcp).map_err(|e| e.to_string())?;
    }
    Ok(c)
}

/// Connected on this topic through the first of `list` that answers, from `from` on, one after another (the page's
/// tgConnect): the connection, and which of the list it's on. Called off the screen's thread: it waits, 7 s at most
/// for each.
pub fn connect(list: &[&str], from: usize, topic: &str, on: On) -> Result<(Conn, usize), String> {
    let mut err = String::from("no relay");
    for (i, url) in list.iter().enumerate().skip(from) {
        match line(url, topic, on.clone()) {
            Ok(c) => return Ok((c, i)),
            Err(e) => err = e,
        }
    }
    Err(err)
}

/// … through all of them from `from` on at once, settled in the list's order (the page's tgFirst): the first in it that
/// connects wins, so everyone meets on the same one — one that's down fails at once and holds nothing up, one that's
/// slow but up is waited for. What comes on any is passed on (a copy twice is harmless); only the winner's dropping.
/// The others closed.
pub fn first(list: &[&str], from: usize, topic: &str, on: On) -> Result<(Conn, usize), String> {
    let urls: Vec<String> = list.iter().skip(from).map(|u| u.to_string()).collect();
    let chosen = Arc::new(AtomicUsize::new(usize::MAX));
    let (tx, rx) = mpsc::channel();
    for (i, url) in urls.iter().cloned().enumerate() {
        let (tx, on, chosen, topic) = (tx.clone(), on.clone(), chosen.clone(), topic.to_string());
        std::thread::spawn(move || {
            let mine: On = Arc::new(move |ev| match ev {
                Ev::Dropped if chosen.load(SeqCst) != i => {} // (one let go, or not chosen: nothing to us)
                ev => on(ev),
            });
            let _ = tx.send((i, line(&url, &topic, mine))); // (once it's settled, one coming late is dropped: closed)
        });
    }
    drop(tx);
    settle(urls.len(), rx, |i| chosen.store(i, SeqCst)).map(|(c, i)| (c, i + from))
}

// the answers as they come, settled in the list's order: the first in it that's up, once every one before it has
// failed (`pick` told it first); the rest dropped. All failed: the first one's reason.
fn settle<C>(n: usize, rx: mpsc::Receiver<(usize, Result<C, String>)>, pick: impl Fn(usize)) -> Result<(C, usize), String> {
    let mut r: Vec<Option<Result<C, String>>> = (0..n).map(|_| None).collect();
    for (i, x) in rx {
        r[i] = Some(x);
        match r.iter().position(|x| !matches!(x, Some(Err(_)))) {
            None => break,
            Some(j) if r[j].is_none() => {} // (one before still to answer)
            Some(j) => {
                pick(j);
                if let Some(Ok(c)) = r[j].take() {
                    return Ok((c, j));
                }
            }
        }
    }
    Err(r.into_iter().find_map(|x| x.and_then(Result::err)).unwrap_or_else(|| "no relay".into()))
}

// connected to one relay on this topic (the page's tgMqtt: 7 s at most, then it gives up), what comes given to `on` as
// it comes, from a thread of its own (NetherFlow's own is told the topic in its address too)
fn line(url: &str, topic: &str, on: On) -> Result<Conn, String> {
    line_to(&net::at(&if url == NF_RELAY { format!("{url}?t={}", net::enc(topic)) } else { url.to_string() })?, topic, on)
}
fn line_to(url: &str, topic: &str, on: On) -> Result<Conn, String> {
    let (scheme, rest) = url.split_once("://").ok_or("a bad address")?;
    let secure = matches!(scheme, "wss" | "https");
    let (hostport, path) = rest.split_once('/').map_or((rest, "/".to_string()), |(h, p)| (h, format!("/{p}")));
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => (h, p.parse().unwrap()),
        _ => (hostport, if secure { 443 } else { 80 }),
    };
    let until = Instant::now() + Duration::from_secs(7);
    let addr = (host, port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let mut tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(7)).map_err(|e| e.to_string())?;
    let _ = tcp.set_nodelay(true);
    tcp.set_read_timeout(Some(Duration::from_secs(7))).map_err(|e| e.to_string())?;
    tcp.set_write_timeout(Some(Duration::from_secs(7))).map_err(|e| e.to_string())?;
    let secured = if secure { Some(tls(host, &mut tcp)?) } else { None };
    // (from here a read waits 80 ms at most — the setup's, again and again till its deadline; then the line's own
    // thread's, which looks at what's to be sent between them. Set on this very socket: on Windows, a copy's
    // (try_clone's) waits aren't the socket's — the line sat in a read for ever, its messages never sent)
    tcp.set_read_timeout(Some(Duration::from_millis(80))).map_err(|e| e.to_string())?;
    let mut io: Box<dyn Io> = match secured {
        Some(c) => Box::new(rustls::StreamOwned::new(c, tcp)),
        None => Box::new(tcp),
    };

    // the WebSocket: asked for, and the relay's answer checked (its accept: the key we sent, hashed as the standard says)
    let key = b64(&random(16));
    let ask = format!("GET {path} HTTP/1.1\r\nHost: {hostport}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Protocol: mqtt\r\n\r\n");
    send(io.as_mut(), ask.as_bytes()).map_err(|e| e.to_string())?;
    let mut r = Reader::default();
    let end = loop {
        if let Some(i) = r.ws.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if Instant::now() > until || r.ws.len() > 16384 {
            return Err("no answer".into());
        }
        pull(io.as_mut(), &mut r).map_err(|_| "closed")?;
    };
    let head = String::from_utf8_lossy(&r.ws[..end]).to_string();
    r.ws.drain(..end + 4);
    let want = b64(&sha1(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()));
    let accept = head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("sec-websocket-accept")).map(|(_, v)| v.trim().to_string()));
    if !head.starts_with("HTTP/1.1 101") || accept.as_deref() != Some(want.as_str()) {
        return Err(head.lines().next().unwrap_or("no WebSocket").to_string());
    }

    // MQTT: connected (a clean session, kept alive by a ping within 30 s), then subscribed to the topic
    let id = format!("nf{}", super::pack::code("abcdefghijklmnopqrstuvwxyz0123456789", 10));
    let connect = packet(0x10, &[&mqtt_str("MQTT")[..], &[4, 2, 0, 30], &mqtt_str(&id)].concat());
    send(io.as_mut(), &frame(2, &connect)).map_err(|e| e.to_string())?;
    let mut pongs = Vec::new();
    let mut early = Vec::new();
    'up: loop {
        if Instant::now() > until {
            return Err("timeout".into());
        }
        pull(io.as_mut(), &mut r).map_err(|_| "closed")?;
        let mut got = r.take(&mut pongs).map_err(|_| "closed")?.into_iter();
        while let Some((head, _)) = got.next() {
            match head >> 4 {
                2 => send(io.as_mut(), &frame(2, &packet(0x82, &[&[0, 1][..], &mqtt_str(topic), &[0]].concat()))).map_err(|e| e.to_string())?,
                9 => {
                    early.extend(got); // (what came with it — a playlist's kept copy, right after — passed on below)
                    break 'up;
                }
                _ => {}
            }
        }
    }

    // its own thread from now on: what's to be sent, sent; a ping every 20 s; what comes, passed on
    let (tx, rx) = mpsc::channel::<Option<(u8, Vec<u8>)>>();
    let topic = topic.to_string();
    std::thread::spawn(move || {
        let mut pinged = Instant::now();
        let gone = |io: &mut dyn Io| {
            let _ = send(io, &frame(2, &[0xe0, 0])); // (DISCONNECT, then the WebSocket closed: "going away")
            let _ = send(io, &frame(8, &[0x03, 0xe9]));
        };
        loop {
            loop {
                match rx.try_recv() {
                    Ok(Some((head, p))) => {
                        if send(io.as_mut(), &frame(2, &packet(head, &[mqtt_str(&topic), p].concat()))).is_err() {
                            return on(Ev::Dropped);
                        }
                    }
                    Ok(None) | Err(mpsc::TryRecvError::Disconnected) => return gone(io.as_mut()),
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
            if pinged.elapsed() >= Duration::from_secs(20) {
                pinged = Instant::now();
                if send(io.as_mut(), &frame(2, &[0xc0, 0])).is_err() {
                    return on(Ev::Dropped);
                }
            }
            let mut pongs = Vec::new();
            let got = pull(io.as_mut(), &mut r).and_then(|_| r.take(&mut pongs));
            for p in pongs {
                let _ = send(io.as_mut(), &p);
            }
            match got {
                Err(_) => return on(Ev::Dropped),
                Ok(packets) => {
                    for (head, body) in std::mem::take(&mut early).into_iter().chain(packets) {
                        if head >> 4 == 3 && body.len() >= 2 {
                            let tl = (body[0] as usize) << 8 | body[1] as usize;
                            let at = 2 + tl + if (head >> 1) & 3 > 0 { 2 } else { 0 };
                            if body.len() >= at {
                                on(Ev::Msg(body[at..].to_vec()));
                            }
                        }
                    }
                }
            }
        }
    });
    Ok(Conn(tx))
}

#[cfg(test)]
mod tests {
    use super::*;

    // what a server sends comes apart into the MQTT packets in it: a frame come in pieces, two packets to a frame, one
    // packet over two frames
    #[test]
    fn frames_and_packets() {
        let mut r = Reader::default();
        let publish = packet(0x30, &[mqtt_str("nf2/abc"), vec![7; 300]].concat());
        let both = [&[0x20, 2, 0, 0][..], &publish].concat();
        // (a server's frame: not masked)
        let srv = |data: &[u8]| [&[0x82, 126][..], &(data.len() as u16).to_be_bytes(), data].concat();
        let f = srv(&both);
        let mut pongs = Vec::new();
        r.ws.extend(&f[..100]);
        assert!(r.take(&mut pongs).unwrap().is_empty(), "nothing till its frame's whole");
        r.ws.extend(&f[100..]);
        let got: Vec<(u8, usize)> = r.take(&mut pongs).unwrap().iter().map(|p| (p.0, p.1.len())).collect();
        assert_eq!(got, [(0x20, 2), (0x30, 2 + 7 + 300)]);
        r.ws.extend(srv(&publish[..50]));
        assert!(r.take(&mut pongs).unwrap().is_empty(), "half a packet");
        r.ws.extend(srv(&publish[50..]));
        assert_eq!(r.take(&mut pongs).unwrap().len(), 1);
        r.ws.extend([0x89, 2, b'h', b'i']);
        assert!(r.take(&mut pongs).unwrap().is_empty() && pongs.len() == 1 && pongs[0][0] == 0x8a);
        r.ws.extend([0x88, 0]);
        assert!(r.take(&mut pongs).is_err(), "closed");
        // ours: masked, and readable back the same
        let ours = frame(2, b"a song and a pause");
        assert_eq!((ours[0], ours[1]), (0x82, 0x80 | 18));
        let mut back = Reader { ws: ours, ..Default::default() };
        back.mq.clear();
        let _ = back.take(&mut pongs);
        assert_eq!(back.mq, b"a song and a pause");
        assert_eq!(packet(0x30, &[0; 200])[..3], [0x30, 200, 1]);
    }

    // NetherFlow's own first, then the public ones in the order the seed picks; answers settled in the list's order —
    // a later one that's up waits for every one before it, the first up wins however late, none up: the first's reason
    #[test]
    fn order_and_settling() {
        assert_eq!(relays(0), [NF_RELAY, PUBLIC[0], PUBLIC[1], PUBLIC[2]]);
        assert_eq!(relays(4)[1..], [PUBLIC[1], PUBLIC[2], PUBLIC[0]]);
        assert_eq!(relays(0x8fba)[1], PUBLIC[2]);
        let run = |n: usize, came: Vec<(usize, Result<&'static str, String>)>| {
            let (tx, rx) = mpsc::channel();
            for x in came {
                tx.send(x).unwrap();
            }
            drop(tx);
            let picked = std::cell::Cell::new(None);
            (settle(n, rx, |i| picked.set(Some(i))), picked.get())
        };
        let no = |s: &str| Err(s.to_string());
        assert_eq!(run(4, vec![(2, Ok("c")), (0, no("down")), (1, no("404"))]), (Ok(("c", 2)), Some(2)));
        assert_eq!(run(3, vec![(1, Ok("b")), (0, Ok("a")), (2, Ok("c"))]), (Ok(("a", 0)), Some(0)));
        assert_eq!(run(3, vec![(2, no("x")), (1, no("y")), (0, no("offline"))]), (Err("offline".to_string()), None));
        assert_eq!(run(2, vec![(1, Ok("b"))]), (Err("no relay".to_string()), None), "the first never answered");
    }

    // a relay that says a message is longer than any may be — a frame of 2^64 - 1 bytes, one of 100 MB, an MQTT packet of
    // 256 MB in a small frame —: let go at once, nothing of it waited for or kept; a message of half a megabyte still
    // comes whole. Then each from a stand-in relay on 127.0.0.1, once the line is up: its thread ends and says Dropped,
    // and the app (here, the tests) goes on.
    #[test]
    fn a_huge_message_drops_the_line() {
        let huge: [Vec<u8>; 3] = [[&[0x82, 127][..], &[0xff; 8], &[0; 16]].concat(), [&[0x82, 127][..], &100_000_000u64.to_be_bytes(), &[0; 16]].concat(), vec![0x82, 5, 0x30, 0xff, 0xff, 0xff, 0x7f]];
        for bad in &huge {
            assert!(Reader { ws: bad.clone(), ..Default::default() }.take(&mut Vec::new()).is_err());
        }
        let big = packet(0x30, &[mqtt_str("nf1/l"), vec![1; 1 << 19]].concat());
        let mut r = Reader { ws: [&[0x82, 127][..], &(big.len() as u64).to_be_bytes(), &big].concat(), ..Default::default() };
        assert_eq!(r.take(&mut Vec::new()).unwrap().len(), 1);
        for bad in huge {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap();
                let ask = String::from_utf8_lossy(&buf[..n]).to_string();
                let key = ask.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).unwrap().trim().to_string();
                let accept = b64(&sha1(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()));
                s.write_all(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").as_bytes()).unwrap();
                let _ = s.read(&mut buf); // (its CONNECT: CONNACK)
                s.write_all(&[0x82, 4, 0x20, 2, 0, 0]).unwrap();
                let _ = s.read(&mut buf); // (its SUBSCRIBE: SUBACK)
                s.write_all(&[0x82, 5, 0x90, 3, 0, 1, 0]).unwrap();
                let _ = s.read(&mut buf); // (a PUBLISH: the line's up, on its own thread)
                s.write_all(&bad).unwrap();
                while s.read(&mut buf).is_ok_and(|n| n > 0) {} // (kept open: only the line lets it go)
            });
            let (tx, rx) = mpsc::channel();
            let on: On = Arc::new(move |ev| {
                let _ = tx.send(matches!(ev, Ev::Dropped));
            });
            let c = line_to(&format!("ws://127.0.0.1:{port}/mqtt"), "nf2/test", on).expect("the stand-in relay's line up");
            c.publish(b"hello".to_vec());
            assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(true), "dropped — not a message, not stuck waiting for it");
        }
    }
}
