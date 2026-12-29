// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Casting's network, as the current app's cast.js and castnet.js (and its shell's desktop.rs) have it: the TVs and
// speakers in the house found — Google Cast's by mDNS, DLNA's renderers by SSDP, a Fire TV by DIAL — and a song played
// on one: a Cast device over its own TLS channel (CASTV2), a DLNA renderer by SOAP. Only ever a device in the house, and
// no port is opened here: the device fetches the song itself, from the address it's given. Off screen (the tests)
// nothing is asked of the network at all: the devices are a stand-in's on this computer (--cast-at), or there are none.
use serde_json::{json, Value};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

// ---------- where devices are looked for, and who may be talked to ----------

/// Where devices are looked for and talked to: the house's networks (a normal run), nowhere (any other run off screen:
/// no multicast or broadcast at all), or a stand-in's on this computer (the tests' --cast-at).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Where {
    House,
    Nowhere,
    Standin(SocketAddrV4),
}

static WHERE: Mutex<Where> = Mutex::new(Where::Nowhere);

pub fn set_where(w: Where) {
    *WHERE.lock().unwrap() = w;
}

fn place() -> Where {
    *WHERE.lock().unwrap()
}

/// A private address of the house's: 10/8, 192.168/16, 172.16–31, 169.254 (castnet.js's privateHost).
pub fn private_host(h: &str) -> bool {
    let Ok(ip) = h.parse::<Ipv4Addr>() else { return false };
    let o = ip.octets();
    o[0] == 10 || (o[0] == 192 && o[1] == 168) || (o[0] == 172 && (16..=31).contains(&o[1])) || (o[0] == 169 && o[1] == 254)
}

// whom this may talk to: a device in the house in a normal run; in the tests the stand-in alone; otherwise nobody
fn allowed(host: &str) -> bool {
    match place() {
        Where::House => private_host(host),
        Where::Standin(a) => host == a.ip().to_string(),
        Where::Nowhere => false,
    }
}

// the house's networks (castnet.js's houseNets): this computer's addresses on its real ones — never a VPN's or a virtual
// machine's (a work VPN's 10.x is a company's network, not the house), told by their names and by the makers' codes
// virtual adapters' addresses start with. ponytail: by name and maker's code only, as castnet.js — a VPN named
// plainly, on a real card's code, isn't told apart
fn virtual_net(name: &str, mac: &[u8]) -> bool {
    let n = name.to_lowercase();
    let named = ["vethernet", "wsl", "hyper-v", "virtualbox", "vbox", "vmware", "vmnet", "docker", "br-", "virbr", "veth", "tap", "tun", "wireguard", "nordlynx", "tailscale", "zerotier", "openvpn", "vpn", "loopback"].iter().any(|v| n.contains(v));
    let wg = n.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.starts_with("wg") && w[2..].starts_with(|c: char| c.is_ascii_digit()));
    let m: [&[u8]; 8] = [&[0x00, 0x15, 0x5d], &[0x08, 0x00, 0x27], &[0x0a, 0x00, 0x27], &[0x00, 0x50, 0x56], &[0x00, 0x0c, 0x29], &[0x00, 0x05, 0x69], &[0x00, 0x1c, 0x14], &[0x02, 0x42]];
    named || wg || m.iter().any(|p| mac.starts_with(p))
}

#[cfg(windows)]
fn house_nets() -> Vec<Ipv4Addr> {
    use windows::Win32::NetworkManagement::IpHelper::{GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH};
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
    let mut out = Vec::new();
    unsafe {
        let mut len = 20_000u32;
        let mut buf = vec![0u8; len as usize];
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut r = GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut len);
        if r == 111 {
            buf = vec![0u8; len as usize]; // (ERROR_BUFFER_OVERFLOW: as big as it says)
            r = GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut len);
        }
        if r != 0 {
            return out;
        }
        let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !p.is_null() {
            let a = &*p;
            let name = a.FriendlyName.to_string().unwrap_or_default();
            let mac = &a.PhysicalAddress[..(a.PhysicalAddressLength as usize).min(8)];
            if a.OperStatus == IfOperStatusUp && !virtual_net(&name, mac) {
                let mut u = a.FirstUnicastAddress;
                while !u.is_null() {
                    let sa = (*u).Address.lpSockaddr;
                    if !sa.is_null() && (*sa).sa_family == AF_INET {
                        let sin = &*(sa as *const SOCKADDR_IN);
                        let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.S_un.S_addr));
                        if private_host(&ip.to_string()) && !out.contains(&ip) {
                            out.push(ip);
                        }
                    }
                    u = (*u).Next;
                }
            }
            p = a.Next;
        }
    }
    out
}

// Linux: the C library's list of the computer's addresses (getifaddrs), each with its network's name and flags; the
// card's maker's code from /sys/class/net
#[cfg(target_os = "linux")]
fn house_nets() -> Vec<Ipv4Addr> {
    use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
    #[repr(C)]
    struct IfAddrs {
        next: *mut IfAddrs,
        name: *const c_char,
        flags: c_uint,
        addr: *const SockIn,
        mask: *const c_void,
        ifu: *const c_void,
        data: *const c_void,
    }
    #[repr(C)]
    struct SockIn {
        family: u16,
        port: u16,
        addr: [u8; 4],
    }
    extern "C" {
        fn getifaddrs(list: *mut *mut IfAddrs) -> c_int;
        fn freeifaddrs(list: *mut IfAddrs);
    }
    const UP_AND_RUNNING: c_uint = 0x1 | 0x40; // (IFF_UP, IFF_RUNNING: switched on, its cable or Wi-Fi connected)
    let mac = |name: &str| -> Vec<u8> {
        let s = std::fs::read_to_string(format!("/sys/class/net/{name}/address")).unwrap_or_default();
        s.trim().split(':').filter_map(|h| u8::from_str_radix(h, 16).ok()).collect()
    };
    let mut out = Vec::new();
    unsafe {
        let mut list = std::ptr::null_mut();
        if getifaddrs(&mut list) != 0 {
            return out;
        }
        let mut p = list;
        while !p.is_null() {
            let a = &*p;
            if !a.addr.is_null() && (*a.addr).family == 2 && a.flags & UP_AND_RUNNING == UP_AND_RUNNING && !a.name.is_null() {
                let name = CStr::from_ptr(a.name).to_string_lossy();
                let ip = Ipv4Addr::from((*a.addr).addr);
                if private_host(&ip.to_string()) && !virtual_net(&name, &mac(&name)) && !out.contains(&ip) {
                    out.push(ip);
                }
            }
            p = a.next;
        }
        freeifaddrs(list);
    }
    out
}

#[cfg(not(any(windows, target_os = "linux")))]
fn house_nets() -> Vec<Ipv4Addr> {
    Vec::new() // ponytail: the system's own choice of network elsewhere — each one's adapter when a build there needs it
}

// a question's sends out of that network's own adapter: std can't say which, Windows' own IP_MULTICAST_IF can
#[cfg(windows)]
fn multicast_from(s: &UdpSocket, at: Ipv4Addr) {
    use std::os::windows::io::AsRawSocket;
    use windows::Win32::Networking::WinSock::{setsockopt, IPPROTO_IP, IP_MULTICAST_IF, SOCKET};
    unsafe { setsockopt(SOCKET(s.as_raw_socket() as usize), IPPROTO_IP.0, IP_MULTICAST_IF, Some(&at.octets())) };
}

// (Linux: nothing to do — a socket bound to a network's own address sends its group questions out of that network's
// card by itself: the kernel's routing picks the card that has the address)
#[cfg(not(windows))]
fn multicast_from(_: &UdpSocket, _: Ipv4Addr) {}

/// A question asked of the house's devices — mDNS's group or SSDP's — out of each of its networks, from a port of its
/// own (the answers come straight back to it: nothing listens on the shared ports), three times (at 0, 0.6 and 1.3 s);
/// each answer that comes within ms told (hear) as it comes, with whom it came from. The tests: asked of the stand-in
/// alone; any other run off screen: not asked at all.
fn udp(group: Ipv4Addr, port: u16, q: &[u8], ms: u64, hear: impl Fn(Ipv4Addr, &[u8]) + Sync) {
    let (to, nets) = match place() {
        Where::Nowhere => return,
        Where::Standin(a) => (a, vec![Ipv4Addr::LOCALHOST]),
        Where::House => (SocketAddrV4::new(group, port), house_nets()),
    };
    let nets = if nets.is_empty() { vec![Ipv4Addr::UNSPECIFIED] } else { nets }; // (none: the system's own choice)
    // (Android: its Wi-Fi drops group packets — mDNS answers — unless an app holds a multicast lock: held while it asks)
    #[cfg(target_os = "android")]
    crate::android::to_kotlin("multicast", "1");
    let wait = Duration::from_millis(ms.clamp(500, 8000));
    let (got, hear) = (AtomicUsize::new(0), &hear);
    std::thread::scope(|all| {
        for at in nets {
            let got = &got;
            all.spawn(move || {
                let Ok(s) = UdpSocket::bind((at, 0)) else { return };
                let _ = s.set_multicast_ttl_v4(2);
                if !at.is_unspecified() && !at.is_loopback() {
                    multicast_from(&s, at);
                }
                let _ = s.set_read_timeout(Some(Duration::from_millis(100)));
                let (t0, mut sends, mut buf) = (Instant::now(), vec![0u64, 600, 1300], [0u8; 9000]);
                while t0.elapsed() < wait {
                    if sends.first().is_some_and(|&t| t0.elapsed() >= Duration::from_millis(t)) {
                        sends.remove(0);
                        let _ = s.send_to(q, to);
                    }
                    if let Ok((n, SocketAddr::V4(from))) = s.recv_from(&mut buf) {
                        if allowed(&from.ip().to_string()) && got.fetch_add(1, Ordering::Relaxed) < 200 {
                            hear(*from.ip(), &buf[..n]);
                        }
                    }
                }
            });
        }
    });
    #[cfg(target_os = "android")]
    crate::android::to_kotlin("multicast", "0");
}

// ---------- the questions, and what their answers say ----------

const RENDERER: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
const DIAL: &str = "urn:dial-multiscreen-org:service:dial:1"; // (a TV's own casting: how a Fire TV is found, and NetherFlow opened on it)

// SSDP's question for a kind of device (MX: each answers within a second, at a moment of its own)
fn search(st: &str) -> Vec<u8> {
    format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {st}\r\n\r\n").into_bytes()
}

/// mDNS's question for a kind of service (its PTR, class IN with the unicast-answer bit: the answer straight back).
pub fn mdns_query(name: &str) -> Vec<u8> {
    let mut b = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for p in name.split('.') {
        b.push(p.len() as u8);
        b.extend_from_slice(p.as_bytes());
    }
    b.extend_from_slice(&[0, 0, 12, 0x80, 1]);
    b
}

/// What an mDNS answer says of a service (its TXT's fn, md and id; its SRV's port: 8009 if it gives none).
#[derive(Debug, PartialEq)]
pub struct Txt {
    pub name: String,
    pub model: String,
    pub port: u16,
    pub id: String,
}

// a name in an mDNS message from i (its labels, or a pointer back to some of them): it, and where what follows begins
fn dns_name(d: &[u8], mut i: usize, hops: u32) -> (String, usize) {
    let mut parts: Vec<String> = Vec::new();
    loop {
        let Some(&l) = d.get(i) else { return (parts.join("."), i) };
        if l == 0 {
            return (parts.join("."), i + 1);
        }
        if l & 0xc0 == 0xc0 {
            if hops <= 10 {
                let rest = dns_name(d, ((l as usize & 0x3f) << 8) | *d.get(i + 1).unwrap_or(&0) as usize, hops + 1).0;
                if !rest.is_empty() {
                    parts.push(rest);
                }
            }
            return (parts.join("."), i + 2);
        }
        let l = l as usize;
        parts.push(String::from_utf8_lossy(&d[(i + 1).min(d.len())..(i + 1 + l).min(d.len())]).into_owned());
        i += 1 + l;
    }
}

/// An mDNS answer for the service svc ("_googlecast", or a TV running NetherFlow's "_netherflow") → what it says of it;
/// None when it isn't one (cast.js's mdnsParse).
pub fn mdns_parse(d: &[u8], svc: &str) -> Option<Txt> {
    if d.len() < 12 {
        return None;
    }
    let n16 = |i: usize| -> u16 { if i + 1 < d.len() { u16::from_be_bytes([d[i], d[i + 1]]) } else { 0 } };
    let mut i = 12;
    for _ in 0..n16(4) {
        i = dns_name(d, i, 0).1 + 4;
    }
    let (mut out, mut is) = (Txt { name: String::new(), model: String::new(), port: 8009, id: String::new() }, false);
    let mut left = n16(6) as u32 + n16(8) as u32 + n16(10) as u32;
    while left > 0 && i + 10 <= d.len() {
        left -= 1;
        let (rn, j) = dns_name(d, i, 0);
        let (kind, len, at) = (n16(j), n16(j + 8) as usize, j + 10);
        if rn.to_lowercase().contains(&format!("{svc}._tcp")) {
            is = true;
        }
        if kind == 33 && at + 6 <= d.len() {
            out.port = n16(at + 4); // (SRV)
        }
        if kind == 16 {
            let mut k = at; // (TXT: its strings, key=value)
            while k < at + len && k < d.len() {
                let l = d[k] as usize;
                let s = String::from_utf8_lossy(&d[(k + 1).min(d.len())..(k + 1 + l).min(d.len())]).into_owned();
                k += 1 + l;
                let (key, val) = s.split_once('=').unwrap_or((s.as_str(), ""));
                match key {
                    "fn" => out.name = val.to_string(),
                    "md" => out.model = val.to_string(),
                    "id" => out.id = val.to_string(),
                    _ => {}
                }
            }
        }
        i = at + len;
    }
    is.then_some(out)
}

/// An SSDP answer's LOCATION: where the device's description is.
pub fn location(d: &[u8]) -> Option<String> {
    String::from_utf8_lossy(d).lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.eq_ignore_ascii_case("location").then(|| v.split_whitespace().next().map(str::to_string)).flatten()
    })
}

pub fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

fn unxml(s: &str) -> String {
    crate::shows::entities(s)
}

// where the name ends, if s holds it at i — after a prefix ("u:", "dlna:") or none
fn named_at(s: &str, i: usize, name: &str) -> Option<usize> {
    let r = s.get(i..)?;
    if r.starts_with(name) {
        return Some(i + name.len());
    }
    let p = r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?;
    (p > 0 && r[p..].starts_with(':') && r[p + 1..].starts_with(name)).then_some(i + p + 1 + name.len())
}

/// The words in an XML element by its name (any prefix, any case), unescaped and trimmed; "" when there's none — as
/// cast.js's tag(): a description's or an answer's few fields read without a parser.
pub fn tag(x: &str, name: &str) -> String {
    let (lx, ln) = (x.to_ascii_lowercase(), name.to_ascii_lowercase());
    let mut i = 0;
    while let Some(k) = lx[i..].find('<') {
        i += k + 1;
        let Some(end) = named_at(&lx, i, &ln) else { continue };
        let Some(gt) = lx[end..].find('>') else { break };
        let body = end + gt + 1;
        let mut j = body;
        while let Some(c) = lx[j..].find("</") {
            if named_at(&lx, j + c + 2, &ln).is_some_and(|e| lx[e..].starts_with('>')) {
                return unxml(&x[body..j + c]).trim().to_string();
            }
            j += c + 2;
        }
    }
    String::new()
}

// a description's <service> blocks
fn services(x: &str) -> Vec<&str> {
    let lx = x.to_ascii_lowercase();
    let (mut out, mut i) = (Vec::new(), 0);
    while let Some(a) = lx[i..].find("<service>") {
        let s = i + a;
        let Some(b) = lx[s..].find("</service>") else { break };
        out.push(&x[s..s + b + 10]);
        i = s + b + 10;
    }
    out
}

/// An address given in a description, read against where the description is (an address of its own, one from its
/// host's root, or one beside the description); nothing given: the description's own.
// ponytail: no ./ or ../ in a device's addresses, nor //host — read when a device that gives them shows
pub fn join(base: &str, rel: &str) -> String {
    if rel.is_empty() {
        return base.split('#').next().unwrap_or("").to_string();
    }
    if rel.starts_with("http://") || rel.starts_with("https://") {
        return rel.to_string();
    }
    let Some((scheme, rest)) = base.split_once("://") else { return String::new() };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if rel.starts_with('/') {
        return format!("{scheme}://{host}{rel}");
    }
    let path = rest[host.len()..].split(['?', '#']).next().unwrap_or("");
    let dir = &path[..path.rfind('/').map_or(0, |k| k + 1)];
    format!("{scheme}://{host}{}{rel}", if dir.is_empty() { "/" } else { dir })
}

fn url_host(u: &str) -> &str {
    u.split_once("://").map_or("", |x| x.1).split(['/', ':', '?', '#']).next().unwrap_or("")
}

/// A TV or a speaker found (cast.js's device): Cast's (its host and port), DLNA's (where its AVTransport and
/// RenderingControl are told what to do), or a Fire TV without NetherFlow open on it (apps: its DIAL address).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Dev {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub model: String,
    pub host: String,
    pub port: u16,
    pub av: String,
    pub rc: String,
    pub apps: String,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Kind {
    Cast,
    #[default]
    Dlna,
    FireTv,
}

impl Kind {
    pub fn name(self) -> &'static str {
        ["cast", "dlna", "firetv"][self as usize]
    }
}

/// A DLNA renderer's description (at loc, from host) → it: its name, maker and model, where its commands go; None
/// when it has no AVTransport (cast.js's dlnaDescribe).
pub fn read_desc(x: &str, loc: &str, host: &str) -> Option<Dev> {
    let base = Some(tag(x, "URLBase")).filter(|b| !b.is_empty()).unwrap_or_else(|| loc.to_string());
    let service = |id: &str| services(x).into_iter().find(|b| tag(b, "serviceType").contains(&format!("service:{id}:"))).map_or(String::new(), |b| join(&base, &tag(b, "controlURL")));
    let av = service("AVTransport");
    if av.is_empty() {
        return None;
    }
    let model = [tag(x, "manufacturer"), tag(x, "modelName")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let name = Some(tag(x, "friendlyName")).filter(|s| !s.is_empty()).unwrap_or_else(|| "TV or speaker".into());
    Some(Dev { id: format!("dlna:{loc}"), kind: Kind::Dlna, name, model, host: host.into(), av, rc: service("RenderingControl"), ..Default::default() })
}

fn describe(loc: &str, host: &str) -> Option<Dev> {
    let r = http(false, loc, &[], "", 3).ok().filter(|r| r.status < 400)?;
    read_desc(&r.text, loc, host)
}

// a DIAL device's description: a Fire TV's (its maker Amazon) is one, with where its apps are opened
fn fire_tv(host: &str, loc: &str) -> Option<Dev> {
    let r = http(false, loc, &[], "", 3).ok().filter(|r| r.status < 400)?;
    if !tag(&r.text, "manufacturer").to_lowercase().contains("amazon") {
        return None;
    }
    let name = Some(tag(&r.text, "friendlyName")).filter(|s| !s.is_empty()).unwrap_or_else(|| "Fire TV".into());
    Some(Dev { id: format!("firetv:{host}"), kind: Kind::FireTv, name, model: "Fire TV".into(), host: host.into(), apps: r.apps, ..Default::default() })
}

// what's found, by name: one both Cast and DLNA is Cast's — the better of the two; a Fire TV without NetherFlow open on
// it is shown only when nothing else of it is (wake)
fn best(found: &[Dev]) -> Vec<Dev> {
    let of = |d: &Dev, better: fn(Kind) -> bool| found.iter().any(|x| x.host == d.host && better(x.kind));
    let mut out: Vec<Dev> = found.iter().filter(|d| !(d.kind == Kind::Dlna && of(d, |k| k == Kind::Cast) || d.kind == Kind::FireTv && of(d, |k| k != Kind::FireTv))).cloned().collect();
    out.sort_by_key(|d| d.name.to_lowercase());
    out
}

/// The TVs and speakers that answer within ms (cast.js's devices): show is given them all each time there's one more,
/// the moment it answers — true from it ends the look there. A TV running NetherFlow is found by SSDP, or by mDNS
/// (_netherflow._tcp: a Fire TV's own DIAL may hold SSDP's port there); a Fire TV without it open, by DIAL.
pub fn devices(ms: u64, mut show: impl FnMut(&[Dev]) -> bool) -> Vec<Dev> {
    enum Got {
        Said(usize, String, Vec<u8>), // (to which question, who, what)
        Is(Option<Dev>),              // (a description, read)
        Asked,                        // (a question's time over)
    }
    let (mdns, ssdp) = (Ipv4Addr::new(224, 0, 0, 251), Ipv4Addr::new(239, 255, 255, 250));
    let asks = [(mdns, 5353, mdns_query("_googlecast._tcp.local")), (mdns, 5353, mdns_query("_netherflow._tcp.local")), (ssdp, 1900, search(RENDERER)), (ssdp, 1900, search(DIAL))];
    let (tx, rx) = mpsc::channel();
    let mut left = asks.len();
    for (i, (g, p, q)) in asks.into_iter().enumerate() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            udp(g, p, &q, ms, |from, d| _ = tx.send(Got::Said(i, from.to_string(), d.to_vec())));
            let _ = tx.send(Got::Asked);
        });
    }
    let (mut found, mut read, mut shown): (Vec<Dev>, Vec<(bool, String)>, Vec<Dev>) = Default::default();
    while left > 0 {
        // (never past the last description's three seconds)
        let Ok(got) = rx.recv_timeout(Duration::from_millis(ms + 4000)) else { break };
        let is_cast = |host: &str| found.iter().any(|x| x.kind == Kind::Cast && x.host == host);
        match got {
            Got::Asked => left -= 1,
            Got::Is(d) => {
                left -= 1;
                if let Some(d) = d.filter(|d| !found.iter().any(|x| x.id == d.id)) {
                    found.push(d);
                }
            }
            Got::Said(0, host, d) => {
                if let Some(c) = mdns_parse(&d, "_googlecast").filter(|_| !is_cast(&host)) {
                    let name = if c.name.is_empty() { "Cast device".into() } else { c.name };
                    found.push(Dev { id: format!("cast:{host}"), kind: Kind::Cast, name, model: c.model, host, port: c.port, ..Default::default() });
                }
            }
            Got::Said(i, host, d) => {
                // (its description: where its answer says, or at the port a TV running NetherFlow says — each read once,
                // side by side, three seconds at most)
                let loc = if i == 1 { mdns_parse(&d, "_netherflow").filter(|c| c.port > 0).map(|c| format!("http://{host}:{}/desc.xml", c.port)) } else { location(&d).filter(|l| allowed(url_host(l))) };
                let dial = i == 3;
                if let Some(loc) = loc.filter(|l| (dial || !is_cast(&host)) && !read.iter().any(|(k, x)| (*k, x) == (dial, l))) {
                    read.push((dial, loc.clone()));
                    left += 1;
                    let tx = tx.clone();
                    std::thread::spawn(move || tx.send(Got::Is(if dial { fire_tv(&host, &loc) } else { describe(&loc, &host) })));
                }
            }
        }
        let now = best(&found);
        if now != shown {
            shown = now;
            if show(&shown) {
                break;
            }
        }
    }
    shown
}

/// A Fire TV: NetherFlow opened on it by DIAL's launch (its app's name there: NetherFlow, as whisperplay.xml has it) →
/// "opened", "missing" (not on it, or it won't be opened that way) or "off" (no answer).
pub fn wake(d: &Dev) -> &'static str {
    let url = format!("{}/NetherFlow", d.apps.trim_end_matches('/'));
    if d.kind != Kind::FireTv || !url.starts_with("http://") || !allowed(url_host(&url)) {
        return "missing";
    }
    // (who asks: the origin whisperplay.xml allows)
    match http(true, &url, &[("Content-Type", "text/plain; charset=utf-8"), ("Origin", "package:io.github.volodya_rua.netherflow")], "", 8) {
        Err(_) => "off",
        Ok(r) if r.status == 200 || r.status == 201 => "opened",
        Ok(_) => "missing",
    }
}

// ---------- HTTP to a device in the house ----------

/// A device's answer: its status, its DIAL address (the Application-URL header: a Fire TV's), its words.
pub struct Res {
    pub status: u16,
    pub text: String,
    pub apps: String,
}

fn find(hay: &[u8], what: &[u8]) -> Option<usize> {
    hay.windows(what.len()).position(|w| w == what)
}

// an answer whose length it gives is whole once that much has come, whether the device closes or not
fn whole(got: &[u8]) -> bool {
    let Some(h) = find(got, b"\r\n\r\n") else { return false };
    let head = String::from_utf8_lossy(&got[..h]).to_ascii_lowercase();
    head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).is_some_and(|n| got.len() >= h + 4 + n)
}

// a body sent in chunks, put together
fn unchunk(b: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (Vec::new(), 0);
    while let Some(e) = find(&b[i..], b"\r\n") {
        let size = String::from_utf8_lossy(&b[i..i + e]).split(';').next().unwrap_or("").trim().to_string();
        let n = usize::from_str_radix(&size, 16).unwrap_or(0);
        if n == 0 {
            break;
        }
        let s = i + e + 2;
        out.extend_from_slice(&b[s.min(b.len())..(s + n).min(b.len())]);
        i = s + n + 2;
        if i >= b.len() {
            break;
        }
    }
    out
}

/// A device's answer from its bytes.
pub fn read_res(got: &[u8]) -> Result<Res, String> {
    let h = find(got, b"\r\n\r\n").ok_or("the device's answer was cut off")?;
    let head = String::from_utf8_lossy(&got[..h]);
    let mut lines = head.split("\r\n");
    let status = lines.next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).ok_or("not an answer")?;
    let (mut apps, mut chunked) = (String::new(), false);
    for (k, v) in lines.filter_map(|l| l.split_once(':')) {
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        if k == "application-url" {
            apps = v.to_string();
        } else if k == "transfer-encoding" && v.eq_ignore_ascii_case("chunked") {
            chunked = true;
        }
    }
    let mut body = got[h + 4..].to_vec();
    if chunked {
        body = unchunk(&body);
    }
    Ok(Res { status, text: String::from_utf8_lossy(&body).into_owned(), apps })
}

/// HTTP to a device in the house, GET or POST — none anywhere else, none other (castnet.js's httpReq), `secs` at most.
/// By hand: the headers go as they're spelled (a TV may read SOAPACTION by its capitals), and nothing in between.
fn http(post: bool, url: &str, headers: &[(&str, &str)], body: &str, secs: u64) -> Result<Res, String> {
    let rest = url.strip_prefix("http://").ok_or("not a device in the house")?;
    let (hostport, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let host = hostport.split(':').next().unwrap_or("");
    if !allowed(host) {
        return Err("not a device in the house".into());
    }
    let ip: Ipv4Addr = host.parse().map_err(|_| "a strange address")?;
    let port: u16 = hostport.split_once(':').map_or(Ok(80), |x| x.1.parse()).map_err(|_| "a strange address")?;
    let wait = Duration::from_secs(secs);
    let mut s = TcpStream::connect_timeout(&SocketAddr::from((ip, port)), wait).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(wait));
    let _ = s.set_write_timeout(Some(wait));
    let mut req = format!("{} {} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n", if post { "POST" } else { "GET" }, if path.is_empty() { "/" } else { path });
    for (k, v) in headers {
        req += &format!("{k}: {v}\r\n");
    }
    if post {
        req += &format!("Content-Length: {}\r\n", body.len());
    }
    req += "\r\n";
    req += body;
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let (t0, mut got, mut b) = (Instant::now(), Vec::new(), [0u8; 8192]);
    loop {
        match s.read(&mut b) {
            Ok(0) => break,
            Ok(n) => got.extend_from_slice(&b[..n]),
            Err(e) => return Err(e.to_string()),
        }
        if whole(&got) || got.len() > 2_000_000 {
            break; // (a description or an answer: small)
        }
        if t0.elapsed() > wait {
            return Err("the device didn't answer".into());
        }
    }
    read_res(&got)
}

// ---------- a device played on ----------

/// What the device is told to play: the song's address (it fetches it itself), what it is, its name, artist, album and
/// cover, from where, and how long it is.
#[derive(Clone, Default, Debug)]
pub struct Media {
    pub url: String,
    pub mime: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art: String,
    pub at: f64,
    pub dur: f64,
}

/// What the app asks of the device. Load's number is the app's own for it (an answer about an older one is old news).
pub enum Cmd {
    Load(u64, Media),
    Play,
    Pause,
    Seek(f64),
    Volume(f64),
    Close,
}

/// Where the device says it is: playing, paused, buffering, idle, ended or error; the place and the song's length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct St {
    pub state: &'static str,
    pub t: f64,
    pub dur: f64,
}

/// What the device says back: where it is (Cast: every second and a half; DLNA: each second), whether a song it was
/// given plays (or why not), and that it let go (turned off, gone from the network, another phone took it).
pub enum Said {
    Status(St),
    Loaded(u64, Result<(), String>),
    Gone,
}

pub type Tell = Box<dyn Fn(Said) + Send>;

/// A device played on: what to tell it, its own thread doing it (what it says back: tell). Err: it couldn't be
/// reached, or wouldn't open its player (cast.js's open).
pub fn open(d: &Dev, from: &str, tell: Tell) -> Result<mpsc::Sender<Cmd>, String> {
    if !allowed(&d.host) || d.kind == Kind::FireTv {
        return Err("not a device in the house".into());
    }
    match d.kind {
        Kind::Cast => cast_open(d, tell),
        _ => Ok(dlna_open(d, from, tell)),
    }
}

// ---------- Google Cast: its CASTV2 messages over TLS (port 8009), each a 4-byte length, then a protobuf CastMessage
// (protocol_version 1, source_id 2, destination_id 3, namespace 4, payload_type 5 — 0: text — payload_utf8 6) ----------

const NS_CONN: &str = "urn:x-cast:com.google.cast.tp.connection";
const NS_BEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const NS_RECV: &str = "urn:x-cast:com.google.cast.receiver";
const NS_MEDIA: &str = "urn:x-cast:com.google.cast.media";
const APP: &str = "CC1AD845"; // (the Default Media Receiver: Google's own player on every Cast device)

fn varint(mut n: usize, out: &mut Vec<u8>) {
    while n > 127 {
        out.push((n & 127) as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

fn field(no: u8, s: &str, out: &mut Vec<u8>) {
    out.push(no << 3 | 2);
    varint(s.len(), out);
    out.extend_from_slice(s.as_bytes());
}

/// A CastMessage, as it goes over the wire.
pub fn frame(src: &str, dst: &str, ns: &str, v: &Value) -> Vec<u8> {
    let mut b = vec![8, 0];
    field(2, src, &mut b);
    field(3, dst, &mut b);
    field(4, ns, &mut b);
    b.extend_from_slice(&[40, 0]);
    field(6, &v.to_string(), &mut b);
    let mut f = (b.len() as u32).to_be_bytes().to_vec();
    f.extend(b);
    f
}

/// A CastMessage's bytes (its length taken off) → whom it's from, to, its namespace, its words.
#[derive(Debug, Default, PartialEq)]
pub struct CastMsg {
    pub src: String,
    pub dst: String,
    pub ns: String,
    pub payload: String,
}

pub fn read_msg(b: &[u8]) -> CastMsg {
    let mut m = CastMsg::default();
    let mut i = 0;
    let vi = |i: &mut usize| -> usize {
        let (mut n, mut s) = (0usize, 0);
        while let Some(&c) = b.get(*i) {
            *i += 1;
            if s < 64 {
                n |= ((c & 127) as usize) << s;
            }
            s += 7;
            if c & 128 == 0 {
                break;
            }
        }
        n
    };
    while i < b.len() {
        let t = vi(&mut i);
        match t & 7 {
            0 => {
                vi(&mut i);
            }
            2 => {
                let l = vi(&mut i);
                let s = String::from_utf8_lossy(&b[i.min(b.len())..i.saturating_add(l).min(b.len())]).into_owned();
                i = i.saturating_add(l);
                match t >> 3 {
                    2 => m.src = s,
                    3 => m.dst = s,
                    4 => m.ns = s,
                    6 => m.payload = s,
                    _ => {}
                }
            }
            _ => break,
        }
    }
    m
}

#[derive(Debug)]
struct AnyCert; // (a TV makes its own certificate: taken as it is, as castnet.js does — only ever a device in the house)
impl rustls::client::danger::ServerCertVerifier for AnyCert {
    fn verify_server_cert(&self, _: &rustls::pki_types::CertificateDer<'_>, _: &[rustls::pki_types::CertificateDer<'_>], _: &rustls::pki_types::ServerName<'_>, _: &[u8], _: rustls::pki_types::UnixTime) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &rustls::pki_types::CertificateDer<'_>, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(&self, _: &[u8], _: &rustls::pki_types::CertificateDer<'_>, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
    }
}

type Tls = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;

fn tls_open(host: &str, port: u16) -> Result<Tls, String> {
    let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().map_err(|e| e.to_string())?.dangerous().with_custom_certificate_verifier(Arc::new(AnyCert)).with_no_client_auth();
    let ip: Ipv4Addr = host.parse().map_err(|_| "a strange address")?;
    let addr = SocketAddr::from((ip, if port == 0 { 8009 } else { port }));
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(8)).map_err(|e| e.to_string())?;
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(8)));
    let conn = rustls::ClientConnection::new(Arc::new(cfg), rustls::pki_types::ServerName::IpAddress(addr.ip().into())).map_err(|e| e.to_string())?;
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    while tls.conn.is_handshaking() {
        tls.conn.complete_io(&mut tls.sock).map_err(|e| e.to_string())?;
    }
    let _ = tls.sock.set_read_timeout(Some(Duration::from_millis(50)));
    Ok(tls)
}

struct CastConn {
    tls: Tls,
    buf: Vec<u8>,
    req: u64,
}

impl CastConn {
    fn send(&mut self, dst: &str, ns: &str, v: Value) {
        let f = frame("sender-nf", dst, ns, &v);
        let _ = self.tls.write_all(&f).and_then(|_| self.tls.flush());
    }
    fn next(&mut self) -> u64 {
        self.req += 1;
        self.req
    }
    // what's come in (waiting 50 ms at most), as messages; Err: the connection's gone
    fn pump(&mut self) -> Result<Vec<CastMsg>, ()> {
        let mut b = [0u8; 16384];
        match self.tls.read(&mut b) {
            Ok(0) => return Err(()),
            Ok(n) => self.buf.extend_from_slice(&b[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return Err(()),
        }
        let mut out = Vec::new();
        while self.buf.len() >= 4 {
            let l = u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
            if l > 1 << 20 {
                return Err(()); // (no message of a device's is that long)
            }
            if self.buf.len() < 4 + l {
                break;
            }
            out.push(read_msg(&self.buf[4..4 + l]));
            self.buf.drain(..4 + l);
        }
        Ok(out)
    }
    fn close(mut self) {
        self.tls.conn.send_close_notify();
        let _ = self.tls.flush();
        let _ = self.tls.sock.shutdown(std::net::Shutdown::Both);
    }
}

fn failed(j: &Value) -> Option<String> {
    let ty = j["type"].as_str().unwrap_or("");
    (ty.contains("FAILED") || ty.contains("INVALID") || ty.contains("ERROR")).then(|| j["reason"].as_str().or(j["detailedErrorCode"].as_str()).unwrap_or(ty).to_string())
}

// a Cast device's MEDIA_STATUS, as cast.js reads it
fn cast_state(st: &Value, last: Option<St>) -> St {
    let state = match st["playerState"].as_str().unwrap_or("") {
        "PLAYING" => "playing",
        "PAUSED" => "paused",
        "BUFFERING" | "LOADING" => "buffering",
        _ => match st["idleReason"].as_str() {
            Some("FINISHED") => "ended",
            Some("ERROR") => "error",
            _ => "idle",
        },
    };
    St { state, t: st["currentTime"].as_f64().unwrap_or(last.map_or(0., |l| l.t)), dur: st["media"]["duration"].as_f64().or(last.map(|l| l.dur)).unwrap_or(0.) }
}

// connected, the Default Media Receiver opened on it (20 s for that at most), its player's channel joined
fn cast_open(d: &Dev, tell: Tell) -> Result<mpsc::Sender<Cmd>, String> {
    let mut c = CastConn { tls: tls_open(&d.host, d.port)?, buf: Vec::new(), req: 0 };
    c.send("receiver-0", NS_CONN, json!({ "type": "CONNECT" }));
    let id = c.next();
    c.send("receiver-0", NS_RECV, json!({ "type": "LAUNCH", "appId": APP, "requestId": id }));
    let t0 = Instant::now();
    let launched = 'wait: loop {
        if t0.elapsed() > Duration::from_secs(20) {
            return Err("the device didn't answer".into());
        }
        for m in c.pump().map_err(|_| "the device let go")? {
            let j: Value = serde_json::from_str(&m.payload).unwrap_or_default();
            if m.ns == NS_BEAT && j["type"] == "PING" {
                c.send(&m.src, NS_BEAT, json!({ "type": "PONG" }));
            } else if j["requestId"].as_u64() == Some(id) {
                if let Some(why) = failed(&j) {
                    return Err(why);
                }
                break 'wait j;
            }
        }
    };
    let app = launched["status"]["applications"].as_array().and_then(|a| a.iter().find(|a| a["appId"] == APP)).cloned().unwrap_or_default();
    let (to, session) = (app["transportId"].as_str().unwrap_or("").to_string(), app["sessionId"].as_str().unwrap_or("").to_string());
    if to.is_empty() {
        c.close();
        return Err("the device didn't open its player".into());
    }
    c.send(&to, NS_CONN, json!({ "type": "CONNECT" }));
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || cast_run(c, to, session, rx, tell));
    Ok(tx)
}

// the session's own thread: the app's commands told, the pings answered, where it's at asked a second and a half
// apart, and what it says passed on — till it lets go (no answer to a ping for 20 s, its player closed, another app
// on it) or the app does
fn cast_run(mut c: CastConn, to: String, session: String, rx: mpsc::Receiver<Cmd>, tell: Tell) {
    let (mut media, mut last, mut pending) = (None::<u64>, None::<St>, None::<(u64, u64, Instant)>);
    let (mut pong, mut ping, mut asked) = (Instant::now(), Instant::now(), Instant::now());
    loop {
        loop {
            let ctl = |c: &mut CastConn, media: Option<u64>, mut v: Value| {
                if let Some(mid) = media {
                    v["mediaSessionId"] = json!(mid);
                    v["requestId"] = json!(c.next());
                    c.send(&to, NS_MEDIA, v);
                }
            };
            match rx.try_recv() {
                Ok(Cmd::Load(n, m)) => {
                    (media, last) = (None, None); // (what it said of the song before isn't this one's)
                    let id = c.next();
                    pending = Some((id, n, Instant::now()));
                    let mut info = json!({ "contentId": m.url, "contentType": if m.mime.is_empty() { "audio/mp4" } else { m.mime.as_str() }, "streamType": "BUFFERED",
                        "metadata": { "metadataType": 3, "title": m.title, "artist": m.artist, "albumName": m.album, "images": if m.art.is_empty() { json!([]) } else { json!([{ "url": m.art }]) } } });
                    if m.dur > 0. {
                        info["duration"] = json!(m.dur);
                    }
                    c.send(&to, NS_MEDIA, json!({ "type": "LOAD", "requestId": id, "autoplay": true, "currentTime": m.at, "media": info }));
                }
                Ok(Cmd::Play) => ctl(&mut c, media, json!({ "type": "PLAY" })),
                Ok(Cmd::Pause) => ctl(&mut c, media, json!({ "type": "PAUSE" })),
                Ok(Cmd::Seek(t)) => ctl(&mut c, media, json!({ "type": "SEEK", "currentTime": t.max(0.) })),
                Ok(Cmd::Volume(v)) => {
                    let id = c.next();
                    c.send("receiver-0", NS_RECV, json!({ "type": "SET_VOLUME", "volume": { "level": v.clamp(0., 1.) }, "requestId": id }));
                }
                Ok(Cmd::Close) => {
                    if !session.is_empty() {
                        let id = c.next();
                        c.send("receiver-0", NS_RECV, json!({ "type": "STOP", "sessionId": session, "requestId": id }));
                    }
                    std::thread::sleep(Duration::from_millis(300));
                    return c.close();
                }
                Err(mpsc::TryRecvError::Disconnected) => return c.close(), // (the app's gone: the song plays on there)
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        let Ok(msgs) = c.pump() else { return tell(Said::Gone) };
        for m in msgs {
            let j: Value = serde_json::from_str(&m.payload).unwrap_or_default();
            let ty = j["type"].as_str().unwrap_or("");
            if m.ns == NS_BEAT {
                if ty == "PING" {
                    c.send(&m.src, NS_BEAT, json!({ "type": "PONG" }));
                } else if ty == "PONG" {
                    pong = Instant::now();
                }
                continue;
            }
            if m.ns == NS_CONN && ty == "CLOSE" {
                if m.src != "receiver-0" && m.src == to {
                    return tell(Said::Gone);
                }
                continue;
            }
            // (where it is first, then whether the song it was given plays: the app reads the second as the load done)
            if ty == "MEDIA_STATUS" {
                if let Some(st) = j["status"].get(0) {
                    media = st["mediaSessionId"].as_u64().or(media);
                    let s = cast_state(st, last);
                    last = Some(s);
                    tell(Said::Status(s));
                }
            }
            if let Some((_, n, _)) = pending.filter(|p| j["requestId"].as_u64() == Some(p.0)) {
                pending = None;
                tell(Said::Loaded(n, failed(&j).map_or(Ok(()), Err)));
            }
            if ty == "RECEIVER_STATUS" && !j["status"]["applications"].as_array().is_some_and(|a| a.iter().any(|a| a["transportId"] == to.as_str())) {
                return tell(Said::Gone); // (another app on it now)
            }
        }
        if let Some((_, n, _)) = pending.filter(|p| p.2.elapsed() > Duration::from_secs(25)) {
            pending = None;
            tell(Said::Loaded(n, Err("the device didn't answer".into())));
        }
        if asked.elapsed() >= Duration::from_millis(1500) {
            asked = Instant::now();
            if let Some(mid) = media {
                c.send(&to, NS_MEDIA, json!({ "type": "GET_STATUS", "mediaSessionId": mid, "requestId": 0 }));
            }
        }
        if ping.elapsed() >= Duration::from_secs(5) {
            ping = Instant::now();
            c.send("receiver-0", NS_BEAT, json!({ "type": "PING" }));
            if pong.elapsed() > Duration::from_secs(20) {
                return tell(Said::Gone);
            }
        }
    }
}

// ---------- DLNA: SOAP to the renderer's AVTransport (what plays) and RenderingControl (its volume), asked where
// it's at a second apart (it says nothing by itself) ----------

const AV: &str = "urn:schemas-upnp-org:service:AVTransport:1";
const RC: &str = "urn:schemas-upnp-org:service:RenderingControl:1";

/// h:mm:ss, as DLNA's times are.
pub fn hms(t: f64) -> String {
    let t = t.max(0.).floor() as u64;
    format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}

/// A DLNA time (h:mm:ss, with a fraction or not) in seconds; nothing readable: 0.
pub fn secs(s: &str) -> f64 {
    s.split(':').fold(0., |a, n| a * 60. + n.trim().parse::<f64>().unwrap_or(0.))
}

/// A SOAP command's body: its action, InstanceID 0, then its arguments, each escaped.
pub fn soap_body(svc: &str, action: &str, args: &[(&str, String)]) -> String {
    let mut a = String::from("<InstanceID>0</InstanceID>");
    for (k, v) in args {
        a += &format!("<{k}>{}</{k}>", xml(v));
    }
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{svc}\">{a}</u:{action}></s:Body></s:Envelope>")
}

/// What a song is, for a renderer to show (DIDL-Lite): its name, artist, album and cover, and the address itself.
pub fn didl(m: &Media) -> String {
    let art = if m.art.is_empty() { String::new() } else { format!("<upnp:albumArtURI>{}</upnp:albumArtURI>", xml(&m.art)) };
    let dur = if m.dur > 0. { format!(" duration=\"{}.000\"", hms(m.dur)) } else { String::new() };
    let (title, artist, album, mime) = (xml(&m.title), xml(&m.artist), xml(&m.album), xml(if m.mime.is_empty() { "audio/mp4" } else { &m.mime }));
    format!("<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\"><item id=\"0\" parentID=\"-1\" restricted=\"1\"><dc:title>{title}</dc:title><dc:creator>{artist}</dc:creator><upnp:artist>{artist}</upnp:artist><upnp:album>{album}</upnp:album>{art}<upnp:class>object.item.audioItem.musicTrack</upnp:class><res protocolInfo=\"http-get:*:{mime}:*\"{dur}>{}</res></item></DIDL-Lite>", xml(&m.url))
}

fn dlna_open(d: &Dev, from: &str, tell: Tell) -> mpsc::Sender<Cmd> {
    let (tx, rx) = mpsc::channel();
    let (av, rc, from) = (d.av.clone(), d.rc.clone(), from.to_string());
    std::thread::spawn(move || {
        let soap = |url: &str, svc: &str, action: &str, args: &[(&str, String)], secs: u64| -> Result<String, String> {
            let act = format!("\"{svc}#{action}\"");
            let mut h = vec![("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPACTION", act.as_str())];
            if !from.is_empty() {
                h.push(("X-NetherFlow-From", from.as_str())); // (a TV running NetherFlow shows who's playing on it)
            }
            let r = http(true, url, &h, &soap_body(svc, action, args), secs)?;
            if r.status >= 400 {
                let why = [tag(&r.text, "errorDescription"), tag(&r.text, "faultstring")].into_iter().find(|s| !s.is_empty()).unwrap_or_else(|| r.status.to_string());
                return Err(format!("the device said no ({why})"));
            }
            Ok(r.text)
        };
        let (mut last, mut playing, mut load_at, mut fails, mut poll_at) = (None::<St>, false, Instant::now(), 0, Instant::now());
        loop {
            match rx.recv_timeout((poll_at + Duration::from_secs(1)).saturating_duration_since(Instant::now())) {
                Ok(Cmd::Load(n, m)) => {
                    (playing, load_at, last) = (false, Instant::now(), None); // (what it said of the song before isn't this one's)
                    let r = soap(&av, AV, "SetAVTransportURI", &[("CurrentURI", m.url.clone()), ("CurrentURIMetaData", didl(&m))], 8).and_then(|_| soap(&av, AV, "Play", &[("Speed", "1".into())], 8));
                    if r.is_ok() && m.at > 1. {
                        // (from where it was: once it plays — five seconds at most)
                        let till = Instant::now() + Duration::from_secs(5);
                        while Instant::now() < till {
                            std::thread::sleep(Duration::from_millis(200));
                            if soap(&av, AV, "GetTransportInfo", &[], 2).is_ok_and(|x| tag(&x, "CurrentTransportState") == "PLAYING") {
                                break;
                            }
                        }
                        let _ = soap(&av, AV, "Seek", &[("Unit", "REL_TIME".into()), ("Target", hms(m.at))], 8);
                    }
                    tell(Said::Loaded(n, r.map(|_| ())));
                }
                Ok(Cmd::Play) => drop(soap(&av, AV, "Play", &[("Speed", "1".into())], 8)),
                Ok(Cmd::Pause) => drop(soap(&av, AV, "Pause", &[], 8)),
                Ok(Cmd::Seek(t)) => drop(soap(&av, AV, "Seek", &[("Unit", "REL_TIME".into()), ("Target", hms(t))], 8)),
                Ok(Cmd::Volume(v)) if !rc.is_empty() => drop(soap(&rc, RC, "SetVolume", &[("Channel", "Master".into()), ("DesiredVolume", ((v.clamp(0., 1.) * 100.).round() as u32).to_string())], 8)),
                Ok(Cmd::Volume(_)) => {}
                Ok(Cmd::Close) => return drop(soap(&av, AV, "Stop", &[], 3)),
                Err(mpsc::RecvTimeoutError::Disconnected) => return, // (the app's gone: the song plays on there)
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    poll_at = Instant::now();
                    let got = soap(&av, AV, "GetTransportInfo", &[], 2).and_then(|ti| Ok((ti, soap(&av, AV, "GetPositionInfo", &[], 2)?)));
                    let Ok((ti, pi)) = got else {
                        fails += 1;
                        if fails > 8 {
                            tell(Said::Gone); // (gone ten seconds: turned off, or off the network)
                            return drop(soap(&av, AV, "Stop", &[], 2));
                        }
                        continue;
                    };
                    fails = 0;
                    let (ts, t) = (tag(&ti, "CurrentTransportState"), secs(&tag(&pi, "RelTime")));
                    let dur = Some(secs(&tag(&pi, "TrackDuration"))).filter(|d| *d > 0.).or(last.map(|l| l.dur)).unwrap_or(0.);
                    if ts == "PLAYING" {
                        playing = true;
                    }
                    // (stopped after playing, near its end, or a while after it began: the song over)
                    let state = match ts.as_str() {
                        "PLAYING" => "playing",
                        "PAUSED_PLAYBACK" => "paused",
                        "TRANSITIONING" => "buffering",
                        _ if playing && ((dur > 0. && last.map_or(0., |l| l.t) > dur - 4.) || load_at.elapsed() > Duration::from_secs(8)) => "ended",
                        _ => "idle",
                    };
                    if state == "ended" {
                        playing = false;
                    }
                    // (h:mm:ss with no fraction: somewhere in that second — its middle taken)
                    let t = if t > 0. && matches!(state, "playing" | "paused") && !tag(&pi, "RelTime").contains('.') { t + 0.5 } else { t };
                    let st = St { state, t: if t > 0. { t } else if state == "ended" { dur } else { last.map_or(0., |l| l.t) }, dur };
                    last = Some(st);
                    tell(Said::Status(st));
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_house_only() {
        assert!(private_host("192.168.1.20") && private_host("10.0.0.5") && private_host("172.20.1.1") && private_host("169.254.3.4"));
        assert!(!private_host("172.32.0.1") && !private_host("8.8.8.8") && !private_host("example.com") && !private_host(""));
        assert!(virtual_net("vEthernet (WSL)", &[]) && virtual_net("wg0", &[]) && virtual_net("Ethernet 3", &[0x00, 0x15, 0x5d, 1, 2, 3]));
        assert!(!virtual_net("Wi-Fi", &[0x3c, 0x22, 0xfb, 1, 2, 3]) && !virtual_net("Wigig", &[]));
        // (no stand-in named, and nothing said where: nothing asked of anyone, nothing reached)
        assert_eq!(place(), Where::Nowhere);
        let t0 = Instant::now();
        assert!(devices(2500, |_| panic!("nobody asked, nobody there")).is_empty() && t0.elapsed() < Duration::from_millis(400), "off screen, a look asks nobody");
        assert!(http(false, "http://192.168.1.20:1400/desc.xml", &[], "", 1).is_err_and(|e| e == "not a device in the house"));
        assert!(open(&Dev { host: "192.168.1.20".into(), av: "http://192.168.1.20:1400/av".into(), ..Default::default() }, "", Box::new(|_| {})).is_err());
        // (Linux's networks' names: a container's bridge or a VPN's isn't the house)
        assert!(virtual_net("docker0", &[]) && virtual_net("virbr0", &[]) && virtual_net("tailscale0", &[]) && virtual_net("tun0", &[]));
        assert!(!virtual_net("wlp2s0", &[0x3c, 0x22, 0xfb, 1, 2, 3]) && !virtual_net("enp3s0", &[0x3c, 0x22, 0xfb, 1, 2, 3]));
        // (this computer's own: private addresses only, read without asking anyone anything)
        let nets = house_nets();
        eprintln!("the house's networks here: {nets:?}");
        assert!(nets.iter().all(|ip| private_host(&ip.to_string())));
    }

    #[test]
    fn one_row_for_each_tv() {
        let d = |kind: Kind, name: &str, host: &str| Dev { id: format!("{}:{host}", kind.name()), kind, name: name.into(), host: host.into(), ..Default::default() };
        let (tv, tv_cast, stick, open, den) = (d(Kind::Dlna, "TV", "10.0.0.2"), d(Kind::Cast, "TV", "10.0.0.2"), d(Kind::FireTv, "Stick", "10.0.0.3"), d(Kind::Dlna, "NetherFlow on Stick", "10.0.0.3"), d(Kind::Dlna, "den", "10.0.0.4"));
        // (whichever answers first, it's there at once; the better way to it in its place as that answers)
        assert_eq!(best(&[tv.clone(), stick.clone()]), [stick.clone(), tv.clone()]);
        assert_eq!(best(&[tv, stick, den.clone(), tv_cast.clone(), open.clone()]), [den, open, tv_cast]);
    }

    #[test]
    fn what_ssdp_and_dial_answers_say() {
        let a = b"HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nEXT:\r\nLocation: http://192.168.1.31:49152/description.xml \r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\nUSN: uuid:x::urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n";
        assert_eq!(location(a).as_deref(), Some("http://192.168.1.31:49152/description.xml"));
        assert_eq!(location(b"HTTP/1.1 200 OK\r\nST: x\r\n\r\n"), None);
        assert_eq!(url_host("http://192.168.1.31:49152/description.xml"), "192.168.1.31");
        // a renderer's description: its name, its maker and model, where its two services are told (relative to its
        // own address, or its URLBase); without an AVTransport it isn't one
        let desc = r#"<?xml version="1.0"?><root xmlns="urn:schemas-upnp-org:device-1-0"><device><deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>
<friendlyName>Living Room &amp; Kitchen</friendlyName><manufacturer>Sonos, Inc.</manufacturer><modelName>One</modelName><serviceList>
<service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><controlURL>/MediaRenderer/RenderingControl/Control</controlURL></service>
<service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><controlURL>ctl/AVTransport</controlURL></service></serviceList></device></root>"#;
        let d = read_desc(desc, "http://192.168.1.31:1400/xml/device_description.xml", "192.168.1.31").unwrap();
        assert_eq!((d.name.as_str(), d.model.as_str(), d.kind), ("Living Room & Kitchen", "Sonos, Inc. One", Kind::Dlna));
        assert_eq!((d.av.as_str(), d.rc.as_str()), ("http://192.168.1.31:1400/xml/ctl/AVTransport", "http://192.168.1.31:1400/MediaRenderer/RenderingControl/Control"));
        assert_eq!(d.id, "dlna:http://192.168.1.31:1400/xml/device_description.xml");
        let based = desc.replace("<device>", "<URLBase>http://192.168.1.31:1400/</URLBase><device>");
        assert_eq!(read_desc(&based, "http://192.168.1.31:1400/xml/d.xml", "192.168.1.31").unwrap().av, "http://192.168.1.31:1400/ctl/AVTransport");
        assert!(read_desc(&desc.replace("AVTransport:1", "Other:1"), "http://192.168.1.31/d.xml", "192.168.1.31").is_none());
        assert_eq!(tag("<x/><friendlyName>TV</friendlyName>", "friendlyname"), "TV");
        assert_eq!(tag("<friendlyName>Dad&#39;s &amp;lt; Mum&#x27;s</friendlyName>", "friendlyName"), "Dad's &lt; Mum's");
        assert_eq!(tag("<u:GetPositionInfoResponse><RelTime>0:01:30</RelTime><TrackDuration>NOT_IMPLEMENTED</TrackDuration>", "RelTime"), "0:01:30");
        assert_eq!(tag("<a>no end", "a"), "");
        // a DIAL answer's own header: where a Fire TV's apps are opened
        let r = read_res(b"HTTP/1.1 200 OK\r\nApplication-URL: http://192.168.1.40:8009/apps/\r\nContent-Length: 5\r\n\r\nhello").unwrap();
        assert_eq!((r.status, r.apps.as_str(), r.text.as_str()), (200, "http://192.168.1.40:8009/apps/", "hello"));
        assert_eq!(read_res(b"HTTP/1.1 500 Internal\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nfaul\r\n2;x\r\nt!\r\n0\r\n\r\n").unwrap().text, "fault!");
        assert!(whole(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok") && !whole(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nok"));
        assert!(read_res(b"HTTP/1.1 200 OK\r\nContent-").is_err());
        assert_eq!(join("http://h:1/a/b.xml", ""), "http://h:1/a/b.xml");
        assert_eq!(join("http://h:1/a/b.xml", "http://h:2/x"), "http://h:2/x");
        assert_eq!(join("http://h:1", "x"), "http://h:1/x");
    }

    #[test]
    fn what_mdns_answers_say() {
        // the question: PTR, class IN with the unicast-answer bit
        assert_eq!(mdns_query("_googlecast._tcp.local"), [&[0u8, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 11][..], b"_googlecast", &[4], b"_tcp", &[5], b"local", &[0, 0, 12, 0x80, 1]].concat());
        // an answer: its PTR (the instance's name, pointing back into the question's), SRV (its port) and TXT (fn, md, id)
        let mut d = vec![0, 0, 0x84, 0, 0, 0, 0, 3, 0, 0, 0, 0];
        let name_at = d.len();
        for l in ["_googlecast", "_tcp", "local"] {
            d.push(l.len() as u8);
            d.extend_from_slice(l.as_bytes());
        }
        d.push(0);
        d.extend_from_slice(&[0, 12, 0, 1, 0, 0, 0, 120, 0, 8]);
        let inst_at = d.len();
        d.extend_from_slice(&[5]);
        d.extend_from_slice(b"Den-1");
        d.extend_from_slice(&[0xc0, name_at as u8]);
        d.extend_from_slice(&[0xc0, inst_at as u8, 0, 33, 0x80, 1, 0, 0, 0, 120, 0, 8, 0, 0, 0, 0, 0x1f, 0x4a, 0xc0, inst_at as u8]);
        let txt: Vec<u8> = ["id=abc123", "md=Chromecast Audio", "fn=Den speaker", "rs="].iter().flat_map(|s| [&[s.len() as u8][..], s.as_bytes()].concat()).collect();
        d.extend_from_slice(&[0xc0, inst_at as u8, 0, 16, 0x80, 1, 0, 0, 0, 120, 0, txt.len() as u8]);
        d.extend_from_slice(&txt);
        assert_eq!(mdns_parse(&d, "_googlecast"), Some(Txt { name: "Den speaker".into(), model: "Chromecast Audio".into(), port: 8010, id: "abc123".into() }));
        assert_eq!(mdns_parse(&d, "_netherflow"), None);
        assert_eq!(mdns_parse(&d[..30], "_googlecast"), Some(Txt { name: String::new(), model: String::new(), port: 8009, id: String::new() }), "cut short: what came is read, no further");
        // (a pointer to itself: not followed for ever)
        let looped = [0u8, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0xc0, 12, 0, 12, 0, 1, 0, 0, 0, 1, 0, 0];
        assert_eq!(mdns_parse(&looped, "_googlecast"), None);
    }

    #[test]
    fn the_dlna_commands() {
        assert_eq!(
            soap_body(AV, "Seek", &[("Unit", "REL_TIME".into()), ("Target", hms(95.7))]),
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:Seek xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><InstanceID>0</InstanceID><Unit>REL_TIME</Unit><Target>0:01:35</Target></u:Seek></s:Body></s:Envelope>"
        );
        assert_eq!((hms(3725.), hms(-3.), secs("1:02:05.500"), secs("NOT_IMPLEMENTED"), secs("")), ("1:02:05".to_string(), "0:00:00".to_string(), 3725.5, 0., 0.));
        let m = Media { url: "https://rr1.example/v?id=1&itag=140".into(), mime: "audio/mp4".into(), title: "Rock & <Roll>".into(), artist: "The \"Band\"".into(), album: "It's".into(), art: "https://lh3.example/a=w600".into(), at: 0., dur: 215. };
        assert_eq!(
            didl(&m),
            "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\"><item id=\"0\" parentID=\"-1\" restricted=\"1\"><dc:title>Rock &amp; &lt;Roll&gt;</dc:title><dc:creator>The &quot;Band&quot;</dc:creator><upnp:artist>The &quot;Band&quot;</upnp:artist><upnp:album>It&apos;s</upnp:album><upnp:albumArtURI>https://lh3.example/a=w600</upnp:albumArtURI><upnp:class>object.item.audioItem.musicTrack</upnp:class><res protocolInfo=\"http-get:*:audio/mp4:*\" duration=\"0:03:35.000\">https://rr1.example/v?id=1&amp;itag=140</res></item></DIDL-Lite>"
        );
        // (the metadata goes inside SetAVTransportURI escaped once more, as any argument)
        let set = soap_body(AV, "SetAVTransportURI", &[("CurrentURI", m.url.clone()), ("CurrentURIMetaData", didl(&m))]);
        assert!(set.contains("<CurrentURI>https://rr1.example/v?id=1&amp;itag=140</CurrentURI><CurrentURIMetaData>&lt;DIDL-Lite xmlns=&quot;") && set.contains("Rock &amp;amp; &amp;lt;Roll&amp;gt;"));
        assert_eq!(tag(&set, "CurrentURIMetaData"), didl(&m), "read back, it's the DIDL as it was");
    }

    #[test]
    fn a_cast_message_both_ways() {
        let f = frame("sender-nf", "receiver-0", NS_RECV, &json!({ "type": "LAUNCH", "appId": APP, "requestId": 1 }));
        assert_eq!(u32::from_be_bytes([f[0], f[1], f[2], f[3]]) as usize, f.len() - 4);
        assert_eq!(&f[4..8], &[8, 0, 0x12, 9]);
        let m = read_msg(&f[4..]);
        assert_eq!((m.src.as_str(), m.dst.as_str(), m.ns.as_str()), ("sender-nf", "receiver-0", NS_RECV));
        assert_eq!(serde_json::from_str::<Value>(&m.payload).unwrap()["appId"], APP);
        // (a long payload: its length in two bytes)
        let long = frame("a", "b", NS_MEDIA, &json!({ "title": "x".repeat(300) }));
        assert_eq!(read_msg(&long[4..]).payload.len(), 312);
        assert_eq!(read_msg(&[0x12, 200, 1, b'x']), CastMsg { src: "x".into(), ..Default::default() }, "cut short: no further than it goes");
        let st = cast_state(&json!({ "playerState": "IDLE", "idleReason": "FINISHED" }), Some(St { state: "playing", t: 210., dur: 215. }));
        assert_eq!(st, St { state: "ended", t: 210., dur: 215. });
        assert_eq!(cast_state(&json!({ "playerState": "BUFFERING", "currentTime": 3.5, "media": { "duration": 99 } }), None), St { state: "buffering", t: 3.5, dur: 99. });
        assert_eq!(failed(&json!({ "type": "LOAD_FAILED" })).as_deref(), Some("LOAD_FAILED"));
        assert_eq!(failed(&json!({ "type": "MEDIA_STATUS" })), None);
    }
}
