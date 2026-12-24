// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Discord's "Now playing" (the current app's shell/src/desktop.rs, as it is there): the Discord app's own local pipe,
// one thread; at most one change every 4 s; Discord not running: asked again 20 s later.
//
// The tests never open that pipe: a test run is given a pretend Discord — one that says READY at once and takes every
// frame the real one would be sent, written as they are (the 8-byte head, then the JSON) to discord-pipe.bin in the
// test's own --profile folder (no folder: nowhere), and told back to the app for its log. Or, with
// NETHERFLOW_DISCORD_PIPE, a stand-in of the pipe itself (tests/discord_pipe.py), by that name — then no other is tried.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const DISCORD_ID: &str = "1559725339968540834";

/// Who the thread talks to.
pub enum To {
    /// The Discord app on this PC.
    Discord,
    /// The tests' pretend one: its frames kept in this file (None: kept nowhere).
    Pretend(Option<PathBuf>),
}

pub fn frame(op: i32, v: &Value) -> Vec<u8> {
    let j = v.to_string().into_bytes();
    let mut f = op.to_le_bytes().to_vec();
    f.extend((j.len() as i32).to_le_bytes());
    f.extend(j);
    f
}

/// The song as Discord shows it, in the app's words and fields. w: title, artist, album, art, start, end, url.
pub fn activity(w: &Value) -> Value {
    let s = |k: &str| w[k].as_str().unwrap_or("").to_string();
    let cut = |s: String| s.chars().take(128).collect::<String>();
    json!({ "type": 2, "status_display_type": 2, "details": cut(s("title")), "state": cut(format!("by {}", s("artist"))),
        "timestamps": { "start": w["start"], "end": w["end"] },
        "assets": { "large_image": if s("art").is_empty() { "netherflow-discord".into() } else { s("art") }, "large_text": cut(if s("album").is_empty() { s("title") } else { s("album") }), "small_image": "netherflow-discord", "small_text": "NetherFlow" },
        "buttons": [{ "label": "Listen on NetherFlow", "url": if s("url").is_empty() { "https://volodya-rua.github.io/NetherFlow/".into() } else { s("url") } }] })
}

/// The song checked as the app checks it before it goes: the cover only an https one, the button's link only the
/// song's own on the app's page. None: not a song to show.
pub fn checked(w: &Value) -> Option<Value> {
    let ok = w["title"].is_string() && w["artist"].is_string() && w["start"].is_number() && w["end"].is_number();
    ok.then(|| {
        let art = w["art"].as_str().filter(|a| a.starts_with("https://")).unwrap_or("");
        // (the website's /o/ page: it opens the song in the app — links.rs; a Listen link made already, as it is)
        let url = w["url"].as_str().and_then(|u| if u.starts_with(crate::links::OPEN_PAGE) { Some(u.to_string()).filter(|u| u.len() <= 512) } else { crate::links::open_url(u) }).unwrap_or_default();
        json!({ "title": w["title"], "artist": w["artist"], "album": w["album"].as_str().unwrap_or(""), "start": w["start"], "end": w["end"], "art": art, "url": url })
    })
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn PeekNamedPipe(pipe: *mut core::ffi::c_void, buf: *mut u8, size: u32, read: *mut u32, avail: *mut u32, left: *mut u32) -> i32;
}

// the pipe of the Discord app, if it's running (Linux: its socket, discord-ipc-N in the session's folder — or its Flatpak's
// or Snap's place there — else the temporary folder, as Discord's own SDK looks)
fn discord() -> Option<std::fs::File> {
    if let Some(p) = std::env::var_os("NETHERFLOW_DISCORD_PIPE") {
        #[cfg(unix)]
        if let Ok(s) = std::os::unix::net::UnixStream::connect(&p) {
            return Some(std::fs::File::from(std::os::fd::OwnedFd::from(s)));
        }
        return std::fs::OpenOptions::new().read(true).write(true).open(p).ok();
    }
    #[cfg(windows)]
    return (0..10).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\?\pipe\discord-ipc-{i}")).ok());
    #[cfg(unix)]
    {
        let dirs: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().filter_map(|v| std::env::var_os(v)).filter(|d| !d.is_empty()).map(PathBuf::from).chain([PathBuf::from("/tmp")]).collect();
        let places = dirs.iter().flat_map(|d| [d.clone(), d.join("app/com.discordapp.Discord"), d.join("snap.discord")]);
        return places.flat_map(|d| (0..10).map(move |i| d.join(format!("discord-ipc-{i}")))).find_map(|f| std::os::unix::net::UnixStream::connect(f).ok()).map(|s| std::fs::File::from(std::os::fd::OwnedFd::from(s)));
    }
    #[cfg(not(any(windows, unix)))]
    None
}

// how many bytes Discord has sent that aren't read yet (None: the pipe's gone)
fn waiting(p: &std::fs::File) -> Option<u32> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        let mut avail = 0u32;
        let ok = unsafe { PeekNamedPipe(p.as_raw_handle() as _, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut avail, std::ptr::null_mut()) };
        return (ok != 0).then_some(avail);
    }
    // (Linux: a peek that doesn't wait — nothing at all back: Discord closed it; else how much is there, FIONREAD)
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        unsafe extern "C" {
            fn recv(fd: i32, buf: *mut u8, n: usize, flags: i32) -> isize;
            fn ioctl(fd: i32, req: std::ffi::c_ulong, ...) -> i32;
        }
        let mut b = 0u8;
        let r = unsafe { recv(p.as_raw_fd(), &mut b, 1, 0x2 | 0x40) }; // (MSG_PEEK | MSG_DONTWAIT)
        if r == 0 || r < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::WouldBlock {
            return None;
        }
        let mut n = 0i32;
        return (r < 0 || unsafe { ioctl(p.as_raw_fd(), 0x541B, &mut n) } == 0).then_some(n.max(0) as u32); // (FIONREAD)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = p;
        None
    }
}

/// The thread: given the song to show (None: nothing plays — cleared), it tells Discord. `said`: each thing sent, in
/// a few words, for the app's log.
pub fn start(to: To, said: impl Fn(String) + Send + 'static) -> mpsc::Sender<Option<Value>> {
    let (tx, rx) = mpsc::channel::<Option<Value>>();
    std::thread::spawn(move || {
        let pretend = matches!(to, To::Pretend(_));
        let (mut pipe, mut ready, mut want, mut sent, mut last, mut retry): (Option<std::fs::File>, bool, Option<Value>, String, Instant, Instant) =
            (None, false, None, "x".into(), Instant::now() - Duration::from_secs(9), Instant::now());
        // (the pretend one with no file to keep its frames in: they go nowhere)
        let mut nowhere = false;
        loop {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(w) => want = w,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
            }
            if pipe.is_none() && !nowhere && want.is_some() && Instant::now() >= retry {
                pipe = match &to {
                    To::Discord => discord(),
                    To::Pretend(Some(f)) => std::fs::OpenOptions::new().create(true).append(true).open(f).ok(),
                    To::Pretend(None) => None,
                };
                nowhere = pretend && pipe.is_none();
                ready = pretend; // (the pretend one is ready as soon as it's asked)
                match pipe.as_mut() {
                    Some(p) => {
                        let _ = p.write_all(&frame(0, &json!({ "v": 1, "client_id": DISCORD_ID })));
                        said("hello".into());
                    }
                    None if nowhere => said("hello".into()),
                    None => retry = Instant::now() + Duration::from_secs(20), // (not running: asked again later)
                }
            }
            // (what Discord sent: read only what's there — a pipe read waits, and writes wait behind it)
            let mut lost = false;
            if let (Some(p), false) = (pipe.as_mut(), pretend) {
                loop {
                    let Some(avail) = waiting(p) else {
                        lost = true;
                        break;
                    };
                    if avail < 8 {
                        break;
                    }
                    let mut head = [0u8; 8];
                    if p.read_exact(&mut head).is_err() {
                        lost = true;
                        break;
                    }
                    let (op, n) = (i32::from_le_bytes(head[..4].try_into().unwrap()), i32::from_le_bytes(head[4..].try_into().unwrap()).max(0) as usize);
                    let mut body = vec![0u8; n.min(1 << 20)];
                    if p.read_exact(&mut body).is_err() {
                        lost = true;
                        break;
                    }
                    let m: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                    if op == 3 {
                        let _ = p.write_all(&frame(4, &m)); // (its ping: pong)
                    } else if op == 2 {
                        said(format!("closed {}", m["message"].as_str().unwrap_or("")));
                        lost = true;
                        break;
                    } else if m["evt"] == "READY" {
                        ready = true;
                        // (the name Discord knows the person by: a friend's request shows it — knock.rs)
                        let u = &m["data"]["user"];
                        if let Some(n) = u["global_name"].as_str().filter(|n| !n.is_empty()).or(u["username"].as_str()) {
                            said(format!("ready {n}"));
                        }
                    } else if m["evt"] == "ERROR" {
                        said(format!("refused {}", m["data"]["message"].as_str().unwrap_or(""))); // (the log's: what it didn't take)
                    }
                }
            }
            if lost {
                pipe = None;
                ready = false;
                sent = "x".into();
                retry = Instant::now() + Duration::from_secs(20);
                continue;
            }
            if !ready || (pipe.is_none() && !nowhere) {
                continue;
            }
            let a = want.as_ref().map(activity);
            let msg = a.as_ref().map_or("null".into(), |a| a.to_string());
            if msg == sent || last.elapsed() < Duration::from_secs(4) {
                continue;
            }
            let line = match &a {
                Some(a) => format!("{} | {} | {} | {} to {} | {}", a["details"].as_str().unwrap_or(""), a["state"].as_str().unwrap_or(""), a["assets"]["large_text"].as_str().unwrap_or(""), a["timestamps"]["start"], a["timestamps"]["end"], a["buttons"][0]["url"].as_str().unwrap_or("")),
                None => "cleared".into(),
            };
            let mut args = json!({ "pid": std::process::id() });
            if let Some(a) = a {
                args["activity"] = a;
            }
            let f = frame(1, &json!({ "cmd": "SET_ACTIVITY", "args": args, "nonce": format!("{:x}", last.elapsed().as_nanos() ^ std::process::id() as u128) }));
            if pipe.as_mut().map_or(nowhere, |p| p.write_all(&f).is_ok()) {
                sent = msg;
                last = Instant::now();
                said(line);
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_the_song_as_discord_shows_it() {
        let f = frame(1, &json!({ "a": 1 }));
        assert_eq!(f, [&[1u8, 0, 0, 0, 7, 0, 0, 0][..], br#"{"a":1}"#].concat());
        let w = checked(&json!({ "title": "Crystal clear", "artist": "The Testers", "album": "", "art": "http://plain/cover.jpg", "start": 1000, "end": 25000,
            "url": "https://elsewhere.example/p/#x" })).unwrap();
        let a = activity(&w);
        assert_eq!(a["details"], "Crystal clear");
        assert_eq!(a["state"], "by The Testers");
        assert_eq!(a["type"], 2);
        assert_eq!(a["timestamps"], json!({ "start": 1000, "end": 25000 }));
        // (a cover that isn't https, a link that isn't the app's page: the app's own picture and page instead)
        assert_eq!(a["assets"], json!({ "large_image": "netherflow-discord", "large_text": "Crystal clear", "small_image": "netherflow-discord", "small_text": "NetherFlow" }));
        assert_eq!(a["buttons"], json!([{ "label": "Listen on NetherFlow", "url": "https://volodya-rua.github.io/NetherFlow/" }]));
        let w = checked(&json!({ "title": "x".repeat(300), "artist": "A", "album": "The album", "art": "https://is1.mzstatic.com/a/300x300bb.jpg", "start": 1, "end": 2,
            "url": "https://volodya-rua.github.io/NetherFlow/p/#abc" })).unwrap();
        let a = activity(&w);
        assert_eq!(a["details"].as_str().unwrap().len(), 128);
        assert_eq!(a["assets"]["large_image"], "https://is1.mzstatic.com/a/300x300bb.jpg");
        assert_eq!(a["assets"]["large_text"], "The album");
        assert_eq!(a["buttons"][0]["url"], if crate::links::open_live() { "https://volodya-rua.github.io/NetherFlow/o/#netherflow://p/%23abc" } else { "https://volodya-rua.github.io/NetherFlow/p/#abc" });
        assert!(checked(&json!({ "title": "no times" })).is_none());
    }

    // the pretend Discord: hello, the song, and — four seconds on — cleared; every frame in the test's own file
    #[test]
    fn the_pretend_discord_takes_what_the_real_one_would() {
        let file = std::env::temp_dir().join(format!("netherflow-people-test-{}.bin", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let (stx, srx) = mpsc::channel();
        let tx = start(To::Pretend(Some(file.clone())), move |l| {
            let _ = stx.send(l);
        });
        tx.send(Some(json!({ "title": "Crystal clear", "artist": "The Testers", "album": "Demo", "art": "", "start": 1000, "end": 25000, "url": "" }))).unwrap();
        assert_eq!(srx.recv_timeout(Duration::from_secs(3)).unwrap(), "hello");
        assert_eq!(srx.recv_timeout(Duration::from_secs(3)).unwrap(), "Crystal clear | by The Testers | Demo | 1000 to 25000 | https://volodya-rua.github.io/NetherFlow/");
        tx.send(None).unwrap();
        assert!(srx.recv_timeout(Duration::from_secs(2)).is_err(), "a change within four seconds of the last waits");
        assert_eq!(srx.recv_timeout(Duration::from_secs(4)).unwrap(), "cleared");
        let b = std::fs::read(&file).unwrap();
        let _ = std::fs::remove_file(&file);
        // (three frames: the handshake, the song, the clearing — each its op, its length, its JSON)
        let (mut at, mut ops) = (0, Vec::new());
        while at < b.len() {
            let (op, n) = (i32::from_le_bytes(b[at..at + 4].try_into().unwrap()), i32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap()) as usize);
            let m: Value = serde_json::from_slice(&b[at + 8..at + 8 + n]).unwrap();
            ops.push((op, m));
            at += 8 + n;
        }
        assert_eq!(ops.len(), 3);
        assert_eq!(ops[0], (0, json!({ "v": 1, "client_id": DISCORD_ID })));
        assert_eq!((ops[1].0, &ops[1].1["cmd"], &ops[1].1["args"]["activity"]["details"]), (1, &json!("SET_ACTIVITY"), &json!("Crystal clear")));
        assert!(ops[2].1["args"].get("activity").is_none() && ops[2].1["args"]["pid"].is_number());
    }
}
