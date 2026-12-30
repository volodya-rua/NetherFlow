// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's own sound engine (../sound: the main repository's, as it is), run inside this program on its own threads:
// what to do goes in as the lines of JSON it was built to read, what happened comes back the same way — read here into
// what the screen needs (where the song is, the spectrum the visuals move to) and the few things to act on (a song
// ended, a media key, a song that wouldn't open).
use serde_json::{json, Value};
use std::io::Write;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;

// (the engine writes lines; each goes on as one message, and the screen is woken for it — the spectrum's, ~60 a second
// while a song plays, only the newest kept: a window that reads none for a while, minimised, keeps one, not every one)
struct Lines<F: Fn()> {
    buf: Vec<u8>,
    tx: mpsc::Sender<String>,
    spec: Arc<Mutex<String>>,
    wake: F,
}

impl<F: Fn()> Write for Lines<F> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(b);
        while let Some(k) = self.buf.iter().position(|&c| c == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=k).collect();
            let s = String::from_utf8_lossy(&line[..k]).into_owned();
            if s.starts_with("{\"ev\":\"spec\"") {
                *self.spec.lock().unwrap_or_else(|e| e.into_inner()) = s;
                continue;
            }
            let loud = !s.contains("\"ev\":\"t\"");
            let _ = self.tx.send(s);
            if loud {
                (self.wake)(); // (the clock and the spectrum come every few frames anyway: the screen's already drawing)
            }
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What the engine said that the app acts on.
pub enum Ev {
    Ended(usize),
    Err(String),
    /// A media key, by the page's name for it, and where to for "seekto" (s: Windows' media box's timeline).
    Key(String, f64),
    Playing(usize),
    /// What Sing's AI says (its "ai-..." lines: sing.rs).
    Ai(Value),
    /// What a scan heard of a song's part (scan.rs: Smooth mix).
    Scan(Value),
    /// The sound's output at rest, or run again; its device stopped or not (rest).
    Rest(bool, bool),
}

#[derive(Clone, Copy, Default)]
pub struct Clock {
    pub t: f64,
    pub d: f64,
    pub playing: bool,
    pub waiting: bool,
    /// Its sound heard since it was given this song (the engine's "playing", or its time going on, not waiting): a wait
    /// for the sound after that — a seek's, a slow network's — isn't the song still loading (the stage keeps its lyrics:
    /// screen.rs).
    pub heard: bool,
    /// The engine said the song ended (and it hasn't been sought since): Play starts it again from its start. Not by
    /// the clock — a VBR MP3's decoded end can fall short of its stated length.
    pub ended: bool,
    at: Option<Instant>,
    pub r: f64, // (its speed, as the engine says it: a podcast's — the song's seconds each second)
    ease: f64, // (…and a little over or under it, on the way to the engine's last word: told)
    sought: Option<(f64, Instant)>, // (a seek the engine hasn't reached yet: where, and when it was asked)
    fading: Option<Instant>, // (a pause's fade out under way: the engine's word that it still plays passed over — the clock stays where pause was pressed)
    fade: f64, // (…and how long it takes)
}

impl Clock {
    /// Where the song is now: the last word from the engine, carried on by the clock while it plays.
    pub fn now(&self) -> f64 {
        self.place(Instant::now())
    }

    fn place(&self, now: Instant) -> f64 {
        let run = if self.playing && !self.waiting { self.at.map_or(0., |a| now.saturating_duration_since(a).as_secs_f64().min(0.25)) } else { 0. };
        let t = self.t + run * (self.r + self.ease);
        if self.d > 0. { t.min(self.d) } else { t }
    }

    // The engine's word of where the song is, read at `now` (was: the clock as this frame found it). The engine counts what
    // the device has taken, a buffer at a time: its word is up to one early or late — a tenth of a second and more on a
    // phone with Bluetooth. So while a song plays on, the clock goes on from where it is and is drawn to the word over a
    // second, a tenth quicker or slower at most: set to each word, it stepped back and forth, and the words being sung with
    // it (a user's phone, 30 Dec). Anything else — a start, a pause, a seek, a word further off — is set there at once.
    fn told(&mut self, v: &Value, was: &Clock, now: Instant) {
        self.t = v["t"].as_f64().unwrap_or(0.);
        self.d = v["d"].as_f64().unwrap_or(0.);
        self.playing = v["p"].as_bool().unwrap_or(false);
        self.waiting = v["w"].as_bool().unwrap_or(false);
        self.heard |= self.playing && !self.waiting;
        self.r = v["r"].as_f64().unwrap_or(1.);
        self.ease = 0.;
        let on = |c: &Clock| c.playing && !c.waiting && c.heard;
        let here = was.place(now);
        let off = self.t - here;
        if on(was) && on(self) && was.sought.is_none() && was.fading.is_none() && off.abs() < 0.25 {
            (self.t, self.ease) = (here, off.clamp(-0.1, 0.1) * self.r);
        }
        self.at = Some(now);
        (self.sought, self.fading) = (None, None);
    }
}

pub struct Engine {
    tx: mpsc::Sender<String>,
    rx: mpsc::Receiver<String>,
    th: Option<std::thread::JoinHandle<()>>, // (the engine's thread: its end waited for a moment as the app closes)
    spec_in: Arc<Mutex<String>>, // (the newest spectrum line, "" once read: Lines)
    pub p: [Clock; 2],
    held: [bool; 2],
    may: bool, // (whether its output may rest, as last said: rest)
    // (which of the engine's two players is the app's own (0) and which the other (1): swapped when Smooth mix's next
    // song, faded in on the other, takes over — radio.rs)
    map: [usize; 2],
    // (each of the engine's players: its load — one more at each src or stop, as the engine counts them: what it says
    // of an earlier one is passed over — and the address it was given last, cut at the app's door when it's let go)
    loads: [u64; 2],
    srcs: [String; 2],
    // (each player's load it last said an error of: its "ended", said after it, isn't a song's end — Repeat one played
    // a dead stream again 40 times a second, each an error and a "Can't play"; Off, it went on to the next song while
    // the failed one was being loaded again — 12 Dec)
    failed: [Option<u64>; 2],
    /// The other player's song wouldn't open or stopped (Smooth mix's next: the mix is dropped, the song played as usual).
    pub other_failed: bool,
    /// When Windows' media box was last told the app's own timeline (radio.rs's media_box; 0: its player's own time).
    pub boxed: f64,
    pub spec: [u8; 512],
    spec_at: Option<Instant>,
    pub ready: bool,
    pub out: bool,
    pub dev: String,
}

impl Engine {
    /// The engine started. wake: called when it has something new to say (to draw a frame for it).
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let (tx, lines) = mpsc::channel::<String>();
        let (etx, rx) = mpsc::channel::<String>();
        let spec_in = Arc::new(Mutex::new(String::new()));
        let spec = spec_in.clone();
        let th = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || netherflow_sound::run(lines, &mut Lines { buf: Vec::new(), tx: etx, spec, wake }))
            .expect("the sound engine's thread");
        let mut e = Self::with(tx, rx);
        (e.spec_in, e.th) = (spec_in, Some(th));
        e
    }

    fn with(tx: mpsc::Sender<String>, rx: mpsc::Receiver<String>) -> Self {
        Self { tx, rx, th: None, spec_in: Default::default(), p: [Clock::default(); 2], held: [false; 2], may: false, map: [0, 1], loads: [0; 2], srcs: Default::default(), failed: [None; 2], other_failed: false, boxed: 0., spec: [0; 512], spec_at: None, ready: false, out: false, dev: String::new() }
    }

    pub fn send(&mut self, mut v: Value) {
        if let Some(id) = v["id"].as_u64() {
            let e = self.map[id.min(1) as usize];
            v["id"] = json!(e);
            // (a song loaded, or the player stopped: the song before let go — its request at the app's door cut, so one
            // stalled there doesn't hold this one up; what the engine still says of it, passed over: poll)
            if let Some(op @ ("src" | "stop")) = v["op"].as_str() {
                self.loads[e] += 1;
                let now = if op == "src" { v["url"].as_str().unwrap_or("").to_string() } else { String::new() };
                let old = std::mem::replace(&mut self.srcs[e], now);
                crate::stream::cut(if self.srcs.contains(&old) { "" } else { &old }, &self.srcs[e]);
            }
        }
        let _ = self.tx.send(v.to_string());
    }

    /// Each frame: whether the sound's output may rest — nothing plays, nothing's about to and nothing needs it running
    /// (mood.rs says; sound/src/lib.rs's Rest: after a minute of silence, till the next thing to hear).
    pub fn rest(&mut self, may: bool) {
        if std::mem::replace(&mut self.may, may) != may {
            self.send(json!({ "op": "rest", "on": may }));
        }
    }

    /// The song (its address or file) a player has.
    pub fn src_of(&self, id: usize) -> String {
        self.srcs[self.map[id]].clone()
    }

    /// The other player becomes the app's own, and the app's own the other (Smooth mix: the song faded in plays on).
    pub fn swap(&mut self) {
        self.map.swap(0, 1);
        self.p.swap(0, 1);
        self.held.swap(0, 1);
        self.send(json!({ "op": "main", "id": 0 })); // (Windows' media controls: its time and length)
    }

    /// The other player begun by the engine itself the moment this one's song ends (an album's next track, Autoplay's
    /// pick — radio.rs: no gap while the app hears of the end), or not.
    pub fn then(&mut self, on: bool) {
        let to = if on { self.map[1] as i64 } else { -1 };
        self.send(json!({ "op": "then", "id": 0, "to": to }));
    }

    /// A song into a player (a file's path, or an address), from `at` seconds, and played.
    pub fn play_src(&mut self, id: usize, url: &str, at: f64) {
        self.p[id] = Clock { t: at, playing: true, waiting: true, r: 1., ..Default::default() };
        self.held[id] = false;
        self.send(json!({ "op": "src", "id": id, "url": url, "at": at }));
        self.send(json!({ "op": "play", "id": id }));
    }

    /// A song whose sound is still being found: the player emptied (the song before isn't left playing under this
    /// one's name), its clock held where the song will start.
    pub fn hold(&mut self, id: usize, at: f64) {
        self.p[id] = Clock { t: at, playing: true, waiting: true, r: 1., ..Default::default() };
        self.held[id] = true; // (what the engine still says of the song before isn't this one's time or length)
        self.send(json!({ "op": "stop", "id": id }));
    }

    /// Play or pause pressed: as play(), the sound fading in or out (the engine's FADE_IN, FADE_OUT).
    pub fn press(&mut self, id: usize, on: bool) {
        self.turn(id, on, true);
    }

    /// Smooth mix: the other player begun by the engine itself the moment the app's own reaches how["at"] seconds of its
    /// song (below 0: now), and the two crossed over there, frame by frame — how: its length, bass swap and loudness match
    /// (sound/src/lib.rs: Mix).
    pub fn mix(&mut self, mut how: Value) {
        let at = how["at"].as_f64().unwrap_or(-1.);
        let wait = if at < 0. { 0. } else { ((at - self.p[0].now()) / self.p[0].r.max(0.01)).clamp(0., 5.) };
        let c = &mut self.p[1];
        (c.playing, c.ease, c.at) = (true, 0., Some(Instant::now() + std::time::Duration::from_secs_f64(wait)));
        (how["op"], how["id"], how["out"]) = (json!("mix"), json!(1), json!(self.map[0]));
        self.send(how);
    }

    /// Played, or paused where it is.
    pub fn play(&mut self, id: usize, on: bool) {
        self.turn(id, on, false);
    }

    fn turn(&mut self, id: usize, on: bool, fade: bool) {
        let c = &mut self.p[id];
        c.t = c.now();
        // (Play pressed in a pause's fade out: the engine carries on from where the fade had got to, not from the pause —
        // the clock goes there too, not jumping at its next word)
        if let Some(e) = c.fading.filter(|_| on).map(|at| at.elapsed().as_secs_f64()).filter(|&e| e < c.fade) {
            c.t += e * c.r;
        }
        (c.at, c.ease) = (Some(Instant::now()), 0.);
        c.playing = on;
        (c.fading, c.fade) = ((!on && fade).then(Instant::now), netherflow_sound::FADE_OUT);
        self.send(json!({ "op": if on { "play" } else { "pause" }, "id": id, "fade": fade }));
    }

    /// The pause just pressed, hurried — in a mix both songs': a microphone's about to listen.
    pub fn hush(&mut self) {
        self.p[0].fade = netherflow_sound::HUSH;
        for id in 0..2 {
            self.send(json!({ "op": "pause", "id": id, "fade": "quick" }));
        }
    }

    pub fn seek(&mut self, id: usize, t: f64) {
        self.p[id].t = t;
        (self.p[id].at, self.p[id].ease) = (Some(Instant::now()), 0.);
        self.p[id].sought = Some((t, Instant::now()));
        self.p[id].ended = false;
        self.send(json!({ "op": "seek", "id": id, "t": t }));
    }

    /// The spectrum, while it's fresh (the song playing): 512 bytes, as a browser's analyser gives them.
    pub fn live(&self) -> Option<&[u8; 512]> {
        self.spec_at.filter(|a| a.elapsed().as_millis() < 120).map(|_| &self.spec)
    }

    /// Everything the engine has said since the last frame.
    pub fn poll(&mut self) -> Vec<Ev> {
        let mut out = Vec::new();
        let line = std::mem::take(&mut *self.spec_in.lock().unwrap_or_else(|e| e.into_inner()));
        if let Some(hex) = line.strip_prefix("{\"ev\":\"spec\",\"h\":\"") {
            for (k, c) in hex.as_bytes().chunks_exact(2).take(512).enumerate() {
                let d = |x: u8| if x >= b'a' { x - b'a' + 10 } else { x.wrapping_sub(b'0') };
                self.spec[k] = (d(c[0]) << 4) | (d(c[1]) & 15);
            }
            self.spec_at = Some(Instant::now());
        }
        let (was, now) = (self.p, Instant::now());
        while let Ok(line) = self.rx.try_recv() {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            let e = v["id"].as_u64().unwrap_or(0).min(1) as usize;
            if v["n"].as_u64().is_some_and(|n| n < self.loads[e]) {
                continue; // (of a song that player has let go since: its error isn't the next one's, nor its end)
            }
            let id = self.map.iter().position(|&m| m == e).unwrap_or(0);
            match v["ev"].as_str().unwrap_or("") {
                "t" | "meta" if self.held[id] => {}
                // (its words of before a seek it hasn't reached yet — its player still seeking: passed over, the clock
                // left at the seek, not taken back for a moment to where the song was)
                "t" if v["p"].as_bool() == Some(true) && self.p[id].fading.is_some_and(|at| at.elapsed().as_secs_f64() < 2.) => {}
                "t" if self.p[id].sought.is_some_and(|(s, at)| (v["t"].as_f64().unwrap_or(0.) - s).abs() > 1. && at.elapsed().as_secs_f64() < 3.) => {}
                "t" => self.p[id].told(&v, &was[id], now),
                "meta" => self.p[id].d = v["d"].as_f64().unwrap_or(0.),
                "playing" => {
                    (self.p[id].waiting, self.p[id].heard) = (false, true);
                    out.push(Ev::Playing(id));
                }
                "ended" => {
                    (self.p[id].playing, self.p[id].ended) = (false, true);
                    if !v["n"].as_u64().is_some_and(|n| self.failed[e] == Some(n)) {
                        out.push(Ev::Ended(id));
                    }
                }
                "err" if id == 1 => (self.failed[e], self.other_failed) = (v["n"].as_u64(), true), // (not the song playing: radio.rs)
                "err" => {
                    self.failed[e] = v["n"].as_u64();
                    out.push(Ev::Err(v["msg"].as_str().unwrap_or("").to_string()));
                }
                "key" => out.push(Ev::Key(v["k"].as_str().unwrap_or("").to_string(), v["t"].as_f64().unwrap_or(0.))),
                "ready" | "out" => {
                    self.ready = true;
                    self.out = v["out"].as_bool().or(v["ok"].as_bool()).unwrap_or(false);
                    self.dev = v["dev"].as_str().unwrap_or("").to_string();
                }
                "scan" => out.push(Ev::Scan(v.clone())),
                "rest" => out.push(Ev::Rest(v["on"] == true, v["stopped"] == true)),
                e if e.starts_with("ai-") => out.push(Ev::Ai(v.clone())),
                _ => {}
            }
        }
        out
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.send(json!({ "op": "quit" }));
        // (its own end let happen before the app's — a controller's rumble stilled, the sound device let go —, 0.3 s at most)
        if let Some(t) = self.th.take() {
            let end = std::time::Instant::now() + std::time::Duration::from_millis(300);
            while !t.is_finished() && std::time::Instant::now() < end {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // between the engine's words (every 64 ms) the clock runs at the song's speed: 0.2 s at 1.5× is 0.3 s of it, not 0.2
    #[test]
    fn clock_runs_at_the_speed() {
        let c = Clock { t: 10., d: 100., playing: true, at: Instant::now().checked_sub(std::time::Duration::from_millis(200)), r: 1.5, ..Default::default() };
        assert!((c.now() - 10.3).abs() < 0.02, "{}", c.now());
    }
    // the device takes its sound a buffer at a time — a computer's 10 ms, 120 and more on a phone with Bluetooth —, so the
    // engine's words run ahead by up to one: looked at 120 times a second, the clock never steps back, nor by more than a
    // tenth over its pace, and stays within a buffer of the song (at 1x and a podcast's 1.5x, its words read as they come)
    #[test]
    fn the_clock_never_steps_back() {
        use std::time::Duration;
        for (buffer, r) in [(0.01, 1.), (0.04, 1.), (0.08, 1.), (0.12, 1.), (0.2, 1.), (0.12, 1.5)] {
            let (mut c, t0) = (Clock { playing: true, waiting: true, r, ..Default::default() }, Instant::now());
            let (mut last, mut said) = (0., -1.);
            for k in 0..2400 {
                let s = k as f64 / 120.;
                let now = t0 + Duration::from_secs_f64(s);
                let word = (s / 0.064).floor() * 0.064;
                if word > said {
                    said = word;
                    let was = c;
                    c.told(&json!({ "t": (word / buffer).floor() * buffer * r + buffer * r, "d": 100., "p": true, "w": false, "r": r }), &was, now);
                }
                let at = c.place(now);
                if k > 0 {
                    assert!((0.0..=r * 1.11 / 120.).contains(&(at - last)), "{buffer} s, {r}x: from {last} to {at} at {s}");
                }
                assert!((at - s * r).abs() <= (buffer + 0.02) * r, "{buffer} s, {r}x: {at} at {s}");
                last = at;
            }
        }
    }
    // a seek the engine hasn't reached yet: what it still says of before it doesn't take the clock back there (the music
    // video followed it back and stuck — the mv part's run); its first word from the seek on is the clock's again
    #[test]
    fn a_seek_holds_till_the_engine_is_there() {
        let (tx, _ops) = mpsc::channel();
        let (says, rx) = mpsc::channel();
        let mut e = Engine::with(tx, rx);
        let t = |t: f64| json!({ "ev": "t", "id": 0, "t": t, "d": 100., "p": true, "w": false, "r": 1. }).to_string();
        e.seek(0, 30.);
        for (said, clock) in [(10.75, 30.), (30.06, 30.06), (12., 12.)] {
            says.send(t(said)).unwrap();
            e.poll();
            assert_eq!(e.p[0].t, clock, "after {said}");
        }
    }
    // a pause's fade out: the engine's words that it still plays leave the clock where pause was pressed; its word that
    // it's paused is the clock's again; Play pressed mid-fade carries on from where the fade had got to
    #[test]
    fn a_pause_fading_out_holds_the_clock() {
        let (tx, _ops) = mpsc::channel();
        let (says, rx) = mpsc::channel();
        let mut e = Engine::with(tx, rx);
        let t = |t: f64, p: bool| json!({ "ev": "t", "id": 0, "t": t, "d": 100., "p": p, "w": false, "r": 1. }).to_string();
        says.send(t(10., true)).unwrap();
        e.poll();
        e.press(0, false);
        let at = e.p[0].t;
        says.send(t(10.2, true)).unwrap();
        e.poll();
        assert_eq!((e.p[0].t, e.p[0].playing), (at, false), "held at the pause");
        std::thread::sleep(std::time::Duration::from_millis(100));
        e.press(0, true);
        assert!(e.p[0].t - at > 0.09 && e.p[0].t - at < netherflow_sound::FADE_OUT && e.p[0].fading.is_none(), "on from the fade's point: {}", e.p[0].t - at);
        e.press(0, false);
        says.send(t(10.4, false)).unwrap();
        e.poll();
        assert_eq!((e.p[0].t, e.p[0].fading), (10.4, None), "paused: the engine's word");
    }
    // what the engine says of a song its player has let go of since — it wouldn't open, it ended — isn't the next one's:
    // passed over. The end of the one playing is said (and Play then starts it again: main.rs), till it's sought.
    #[test]
    fn what_is_said_of_a_song_let_go_is_passed_over() {
        let (tx, _ops) = mpsc::channel();
        let (says, rx) = mpsc::channel();
        let mut e = Engine::with(tx, rx);
        e.play_src(0, "first.mp3", 0.);
        e.play_src(0, "second.mp3", 0.);
        says.send(json!({ "ev": "err", "id": 0, "n": 1, "msg": "first.mp3 wouldn't open" }).to_string()).unwrap();
        says.send(json!({ "ev": "ended", "id": 0, "n": 1 }).to_string()).unwrap();
        assert!(e.poll().is_empty() && !e.p[0].ended);
        says.send(json!({ "ev": "ended", "id": 0, "n": 2 }).to_string()).unwrap();
        assert!(matches!(e.poll()[..], [Ev::Ended(0)]) && e.p[0].ended);
        e.seek(0, 0.);
        assert!(!e.p[0].ended);
    }
    // the spectrum unread for a while (a minimised window under eframe's frame read nothing — 60 lines a second piled up):
    // only the newest waits, and it's the one read; what else was said still comes, in order
    #[test]
    fn only_the_newest_spectrum_waits() {
        let (etx, rx) = mpsc::channel();
        let spec_in: Arc<Mutex<String>> = Default::default();
        let mut l = Lines { buf: Vec::new(), tx: etx, spec: spec_in.clone(), wake: || {} };
        for i in 0..10_000u32 {
            writeln!(l, "{{\"ev\":\"spec\",\"h\":\"{}\"}}", format!("{:02x}", i % 256).repeat(512)).unwrap();
        }
        writeln!(l, "{{\"ev\":\"ended\",\"id\":0}}").unwrap();
        let (tx, _ops) = mpsc::channel();
        let mut e = Engine::with(tx, rx);
        e.spec_in = spec_in;
        assert!(matches!(e.poll()[..], [Ev::Ended(0)]));
        assert_eq!((e.spec[0], e.spec[511]), (15, 15), "the newest: 9999 % 256");
        assert!(e.live().is_some());
        e.poll();
        assert_eq!(e.spec_in.lock().unwrap().len(), 0, "read once");
    }
    // Windows' media box's timeline moved (smtc.rs's "seekto" with its time): the time comes with the key; other keys none
    #[test]
    fn the_media_boxs_seek_comes_with_its_time() {
        let (tx, _ops) = mpsc::channel();
        let (says, rx) = mpsc::channel();
        let mut e = Engine::with(tx, rx);
        says.send(r#"{"ev":"key","k":"seekto","t":42.125}"#.to_string()).unwrap();
        says.send(r#"{"ev":"key","k":"nexttrack"}"#.to_string()).unwrap();
        let got: Vec<(String, f64)> = e.poll().into_iter().filter_map(|v| if let Ev::Key(k, t) = v { Some((k, t)) } else { None }).collect();
        assert_eq!(got, [("seekto".to_string(), 42.125), ("nexttrack".to_string(), 0.)]);
    }
    // a song whose stream failed as it played: its error is said, and the end the engine says after it isn't — Repeat
    // one took it as one and played the dead stream again, 40 times a second (12 Dec); the next load's end is an end
    #[test]
    fn a_failed_songs_end_is_not_an_end() {
        let (tx, _ops) = mpsc::channel();
        let (says, rx) = mpsc::channel();
        let mut e = Engine::with(tx, rx);
        e.play_src(0, "failed.webm", 0.);
        says.send(json!({ "ev": "err", "id": 0, "n": 1, "msg": "" }).to_string()).unwrap();
        says.send(json!({ "ev": "ended", "id": 0, "n": 1 }).to_string()).unwrap();
        assert!(matches!(e.poll()[..], [Ev::Err(_)]));
        e.play_src(0, "next.webm", 0.);
        says.send(json!({ "ev": "ended", "id": 0, "n": 2 }).to_string()).unwrap();
        assert!(matches!(e.poll()[..], [Ev::Ended(0)]));
    }
}
