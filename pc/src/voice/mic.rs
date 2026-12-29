// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// One sentence from the microphone, the header's mic tapped (the page's micSentence): the computer's default microphone
// — and the one set for calls beside it, where the first gives next to nothing or nobody's been heard by it for a while
// (a headset, and a socket with nothing in it that Windows took for the default) —, cut into what's said as the page cut
// it (its speechCutter, in pieces of 1024 at 16 kHz) and made as loud as a voice close by. Nothing's kept: the sound's
// let go once it's been heard. `wav`: the tests' recording in place of the mic, at its own pace.
use super::{Job, Msg, Say};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const PIECE: usize = 1024;
const RATE: f64 = 16000.;

static TURN: AtomicU64 = AtomicU64::new(0); // (the sentence being heard now: a newer one, or a stop, ends it)
/// It was the microphone set for calls that heard the last sentence (kept: voice.rs): it listens from the start, then.
pub static CALLS: AtomicBool = AtomicBool::new(false);

pub fn begin() -> u64 {
    TURN.fetch_add(1, SeqCst) + 1
}
/// The mic tapped again: what's been said so far is the sentence.
pub fn stop() {
    TURN.fetch_add(1, SeqCst);
}
pub fn on(me: u64) -> bool {
    TURN.load(SeqCst) == me
}

// ---- the page's speechCutter: from when someone starts speaking till they stop (`over` quiet pieces), 10 s at most,
// with a third of a second from before; a click or a cough alone isn't speaking
#[derive(Default)]
pub struct Cutter {
    got: Vec<Vec<f32>>,
    room: Vec<f32>, // (how loud the last two seconds' pieces were: the quietest is the room's own sound)
    least: f32, // (what's quieter than this is never speaking)
    pub frames: u32,
    talk: u32,
    loud_n: u32,
    top: f32, // (the loudest piece since they began)
    pub quiet: u32,
    pub level: f32,
    pub over: u32,
}

impl Cutter {
    pub fn new(over: u32, least: f32) -> Self {
        Cutter { over, least, ..Default::default() }
    }
    pub fn feed(&mut self, x: Vec<f32>) -> Option<Vec<f32>> {
        self.frames += 1;
        // (noughts are a microphone still opening: a piece is as loud as what's sound in it, and one of nothing else says
        // nothing of the room in the first 0.4 s — later it does: that's one that's silent till someone speaks)
        let sound = x.iter().filter(|v| **v != 0.).count();
        let rms = (x.iter().map(|v| v * v).sum::<f32>() / sound.max(1) as f32).sqrt();
        self.level = ((rms.max(1e-6) / 0.001).log10() * 0.5).clamp(0., 1.); // (as it sounds: 0 in a quiet room, 1 close by)
        if sound > 0 || self.frames > 6 {
            self.room.drain(..(self.room.len() + 1).saturating_sub(32));
            self.room.push(rms);
        }
        let bar = self.least.max(self.room.iter().fold(f32::MAX, |m, v| m.min(*v)) * 3.);
        let loud = rms > bar;
        self.got.push(x);
        if self.talk == 0 {
            if loud {
                (self.talk, self.loud_n, self.top) = (1, 1, rms);
            } else if self.got.len() > 5 {
                self.got.remove(0);
            }
            return None;
        }
        self.talk += 1;
        self.top = self.top.max(rms);
        if loud {
            self.loud_n += 1;
        }
        self.quiet = if loud { 0 } else { self.quiet + 1 };
        if self.quiet >= self.over && (self.loud_n < 3 || self.top <= bar) {
            // (only a click, or a headset woken: its own hiss, which is the room's sound now — still waiting)
            (self.talk, self.loud_n, self.quiet) = (0, 0, 0);
            let n = self.got.len();
            self.got.drain(..n.saturating_sub(5));
            return None;
        }
        if self.quiet < self.over && self.talk <= 156 {
            return None;
        }
        (self.talk, self.loud_n, self.quiet) = (0, 0, 0);
        Some(std::mem::take(&mut self.got).concat())
    }
    pub fn waiting(&self) -> bool {
        self.talk == 0
    }
    pub fn rest(&self) -> Vec<f32> {
        self.got.concat() // (what's been said so far)
    }
}

// ---- the microphones, or a test's recording at its own pace
pub enum Source {
    Mics(Mics),
    Wav { pcm: Vec<f32>, at: usize, t0: Instant },
}

/// The default microphone, and once asked for (`more`) the one set for calls beside it: their sounds added. Each: what's
/// come of it, and the loudest it's been.
pub struct Mics {
    all: Vec<(dev::Mic, Vec<f32>, f32)>,
    more: Option<mpsc::Receiver<dev::Mic>>,
    asked: bool,
    was: (f32, f32),
}

impl Mics {
    fn read(&mut self, out: &mut Vec<f32>) -> Result<(), &'static str> {
        match self.more.as_ref().map(|r| r.try_recv()) {
            Some(Ok(m)) => {
                self.all.push((m, Vec::new(), 0.));
                self.more = None;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => self.more = None, // (there's no other)
            _ => {}
        }
        let alone = self.all.len() == 1;
        for (m, q, top) in &mut self.all {
            let had = q.len();
            m.read(q).or_else(|e| if alone { Err(e) } else { Ok(()) })?;
            *top = q[had..].iter().fold(*top, |t, v| t.max(v.abs()));
        }
        // (as far as both have come; one that's fallen a quarter of a second behind isn't waited for)
        let len = || self.all.iter().map(|m| m.1.len());
        let (least, most) = (len().min().unwrap_or(0), len().max().unwrap_or(0));
        let n = if most > least + 4000 { most } else { least };
        for i in 0..n {
            let x: f32 = self.all.iter().map(|m| m.1.get(i).copied().unwrap_or(0.)).sum();
            // (what isn't sound taken out: a cheap microphone's steady offset, and the mains' hum)
            let y = x - self.was.0 + 0.975 * self.was.1;
            self.was = (x, y);
            out.push(y);
        }
        for m in &mut self.all {
            m.1.drain(..n.min(m.1.len()));
        }
        Ok(())
    }
    // it hears: there's sound from it — from the one set for calls, once that's asked for
    fn awake(&self) -> bool {
        match self.all.get(1) {
            Some(m) => m.2 > 0.,
            None => self.more.is_none() && self.all[0].2 > if self.asked { 0. } else { 0.0006 },
        }
    }
    // the microphone set for calls, if that's another one: opened on a thread of its own (a headset takes a second to)
    fn more(&mut self) {
        if std::mem::replace(&mut self.asked, true) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.more = Some(rx);
        std::thread::spawn(move || {
            dev::thread();
            if let Ok(m) = dev::Mic::open(true) {
                let _ = tx.send(m);
            }
        });
    }
}

impl Source {
    pub fn open(wav: &str) -> Result<Self, &'static str> {
        if wav.is_empty() {
            return Ok(Source::Mics(Mics { all: vec![(dev::Mic::open(false)?, Vec::new(), 0.)], more: None, asked: false, was: (0., 0.) }));
        }
        // (a test's recording: 16-bit, 16 kHz, one channel)
        let b = std::fs::read(wav).map_err(|_| "no microphone")?;
        let mut o = 12;
        while o + 8 <= b.len() {
            let n = u32::from_le_bytes([b[o + 4], b[o + 5], b[o + 6], b[o + 7]]) as usize;
            if &b[o..o + 4] == b"data" {
                let d = &b[o + 8..(o + 8 + n).min(b.len())];
                return Ok(Source::Wav { pcm: d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.).collect(), at: 0, t0: Instant::now() });
            }
            o += 8 + n + (n & 1);
        }
        Err("no microphone")
    }

    pub fn read(&mut self, out: &mut Vec<f32>) -> Result<(), &'static str> {
        match self {
            Source::Mics(m) => m.read(out),
            Source::Wav { pcm, at, t0 } => {
                let due = (t0.elapsed().as_secs_f64() * RATE) as usize;
                while *at < due {
                    out.push(pcm.get(*at).copied().unwrap_or(0.)); // (its end: quiet, as a room is)
                    *at += 1;
                }
                Ok(())
            }
        }
    }
}

/// One sentence, from when someone starts speaking till they stop — or as far as they'd come when the mic's tapped again.
/// None heard: why (voice.rs, unheard).
pub fn take(me: u64, id: u64, wav: &str, say: &Say) -> Result<Vec<f32>, &'static str> {
    if !on(me) {
        return Err("stopped");
    }
    let mut src = Source::open(wav)?;
    // (the one set for calls: for a sentence asked for with a tap alone, never "Hey NetherFlow"'s)
    if let Source::Mics(m) = &mut src {
        if CALLS.load(SeqCst) {
            m.more();
        }
    }
    let (mut cut, mut piece) = (Cutter::new(13, 0.002), Vec::new()); // (13 quiet pieces, 0.8 s: its end)
    let (t0, mut wait, mut most, mut told) = (Instant::now(), 7., 0f32, false);
    loop {
        if !on(me) {
            return if cut.waiting() { Err("stopped") } else { Ok(louder(cut.rest())) };
        }
        src.read(&mut piece)?;
        let t = t0.elapsed().as_secs_f32();
        // ("Listening…" once it hears: a Bluetooth headset takes a second or two to wake, and what's said meanwhile is lost.
        // 2.5 s at most: one that gives nothing till somebody speaks)
        if !told && (t > 2.5 || !matches!(&src, Source::Mics(m) if !m.awake())) {
            told = true;
            say(Msg::Listening(id));
        }
        while piece.len() >= PIECE {
            let x: Vec<f32> = piece.drain(..PIECE).collect();
            most = x.iter().fold(most, |m, v| m.max(v.abs()));
            let p = cut.feed(x);
            say(Msg::Level(cut.level));
            if let Some(p) = p {
                if let Source::Mics(Mics { all, .. }) = &src {
                    let calls = all.len() > 1 && all[1].2 > all[0].2;
                    if all.len() > 1 && CALLS.swap(calls, SeqCst) != calls {
                        say(Msg::Calls(calls));
                    }
                }
                return Ok(louder(p));
            }
        }
        if t > 20. {
            return Err("no microphone"); // (its sound stopped in the middle of a sentence: pulled out, or the computer slept)
        }
        if cut.waiting() {
            // (next to nothing from it in 0.6 s, or 2.5 s and nobody heard: the one set for calls listens too)
            if let Source::Mics(m) = &mut src {
                if wait == 7. && (t > 2.5 || t > 0.6 && most < 0.0006) {
                    m.more();
                    wait = 9.;
                }
            }
            if t > wait {
                return Err(if cut.frames == 0 { "no microphone" } else if most < 0.0003 { "silent" } else { "nothing heard" });
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

// (a quiet microphone's voice as loud as one close by; never quieter)
fn louder(mut v: Vec<f32>) -> Vec<f32> {
    let top = v.iter().fold(0f32, |m, x| m.max(x.abs()));
    if top > 0. && top < 0.5 {
        let k = (0.5 / top).min(40.);
        v.iter_mut().for_each(|x| *x *= k);
    }
    v
}

/// One sentence, heard by the voice pack: the commands and the library's names as hints; its words told as Done.
pub fn sentence(id: u64, wav: String, w: mpsc::Sender<Job>, names: Vec<String>, say: Say) {
    let me = begin();
    std::thread::spawn(move || {
        dev::thread();
        let done = |text: String, why: &str| say(Msg::Done(id, text, why.into()));
        let pcm = match take(me, id, &wav, &say) {
            Ok(p) => p,
            Err(why) => return done(String::new(), why),
        };
        say(Msg::Heard(id));
        let (reply, r) = mpsc::channel();
        let _ = w.send(Job::Ask { pcm, names, wake: false, reply });
        match r.recv() {
            Ok(Ok(text)) => done(super::said::wh_clean(&text), ""),
            _ => done(String::new(), "voice pack"),
        }
    });
}

// ---- Windows' microphones, as it shares them: their sound brought to 16 kHz and one channel by Windows itself
#[cfg(windows)]
pub mod dev {
    use windows::core::{Interface, Result as Win};
    use windows::Win32::Foundation::E_ACCESSDENIED;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;

    pub struct Mic {
        client: IAudioClient,
        cap: IAudioCaptureClient,
    }
    unsafe impl Send for Mic {} // (opened on a thread of its own, both in Windows' one free-threaded apartment)

    /// Each thread of this part's, as it starts.
    pub fn thread() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    impl Mic {
        /// The default microphone — or (`calls`) the one set for calls, if that's another.
        pub fn open(calls: bool) -> Result<Self, &'static str> {
            let go = || -> Win<Option<Self>> {
                unsafe {
                    let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                    let d = all.GetDefaultAudioEndpoint(eCapture, if calls { eCommunications } else { eConsole })?;
                    if calls && all.GetDefaultAudioEndpoint(eCapture, eConsole).is_ok_and(|c| name(&c) == name(&d)) {
                        return Ok(None);
                    }
                    Self::on(&d, 0).map(Some)
                }
            };
            match go() {
                Ok(Some(m)) => Ok(m),
                Err(e) if e.code() == E_ACCESSDENIED => Err("denied"), // (Windows' privacy settings)
                Err(e) if e.code() == AUDCLNT_E_DEVICE_IN_USE => Err("in use"), // (another program has it to itself)
                Err(e) => {
                    eprintln!("microphone: {e}");
                    Err("no microphone")
                }
                Ok(None) => Err("no microphone"),
            }
        }

        // (`flags`: more of them — the test's, an output's own sound in a microphone's place)
        pub(super) unsafe fn on(d: &IMMDevice, flags: u32) -> Win<Self> {
            let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            // (said to be speech: the sound driver's own cleaning for it, where it has one)
            if let Ok(c) = client.cast::<IAudioClient2>() {
                let _ = c.SetClientProperties(&AudioClientProperties { cbSize: std::mem::size_of::<AudioClientProperties>() as u32, eCategory: AudioCategory_Speech, ..Default::default() });
            }
            let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 16000, nAvgBytesPerSec: 32000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | flags, 10_000_000, 0, &f, None)?; // (a second's room)
            let cap = client.GetService()?;
            client.Start()?;
            Ok(Mic { client, cap })
        }

        pub fn read(&mut self, out: &mut Vec<f32>) -> Result<(), &'static str> {
            let mut go = || -> Win<()> {
                unsafe {
                    while self.cap.GetNextPacketSize()? > 0 {
                        let (mut p, mut n, mut how) = (std::ptr::null_mut(), 0u32, 0u32);
                        self.cap.GetBuffer(&mut p, &mut n, &mut how, None, None)?;
                        if how & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                            out.resize(out.len() + n as usize, 0.);
                        } else {
                            out.extend(std::slice::from_raw_parts(p as *const i16, n as usize).iter().map(|&s| s as f32 / 32768.));
                        }
                        self.cap.ReleaseBuffer(n)?;
                    }
                    Ok(())
                }
            };
            go().map_err(|_| "no microphone") // (pulled out, or switched off)
        }
    }

    impl Drop for Mic {
        fn drop(&mut self) {
            unsafe {
                let _ = self.client.Stop();
            }
        }
    }

    unsafe fn name(d: &IMMDevice) -> String {
        d.GetId().map(|p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        }).unwrap_or_default()
    }
}

// ---- Linux's: ALSA's default input — on a desktop PipeWire's or PulseAudio's, the microphone picked in its settings
#[cfg(target_os = "linux")]
pub mod dev {
    pub struct Mic(netherflow_sound::Mic);

    pub fn thread() {}

    impl Mic {
        pub fn open(calls: bool) -> Result<Self, &'static str> {
            if calls { None } else { netherflow_sound::Mic::open() }.map(Mic).ok_or("no microphone") // (one default alone there)
        }
        pub fn read(&mut self, out: &mut Vec<f32>) -> Result<(), &'static str> {
            self.0.read(out).ok_or("no microphone")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a voice's worth of sound: `k` loud, with quiet (a room's hiss) before and after it
    fn said(k: f32, hiss: f32) -> Vec<Vec<f32>> {
        let piece = |i: usize, a: f32| (0..PIECE).map(|j| a * ((i * PIECE + j) as f32 * 0.21).sin() + hiss * ((i * 7919 + j * 104729) % 200) as f32 / 100. - hiss).collect();
        (0..8).map(|i| piece(i, 0.)).chain((8..24).map(|i| piece(i, k))).chain((24..44).map(|i| piece(i, 0.))).collect()
    }
    fn cut(least: f32, x: Vec<Vec<f32>>) -> Option<Vec<f32>> {
        let mut c = Cutter::new(13, least);
        x.into_iter().find_map(|p| c.feed(p))
    }

    #[test]
    fn a_quiet_microphone_is_heard() {
        for k in [0.9, 0.05, 0.006] {
            let v = louder(cut(0.002, said(k, 0.0002)).unwrap_or_else(|| panic!("a voice at {k} wasn't heard")));
            let top = v.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!((0.2..=1.).contains(&top), "{k}: as loud as one close by, not {top}");
            assert!(v.len() >= 16 * PIECE && v.len() <= 40 * PIECE, "{k}: all of it, and no more: {}", v.len() / PIECE);
        }
        assert!(cut(0.002, said(0., 0.0005)).is_none(), "a room's hiss isn't speaking");
        assert!(cut(0.002, said(0., 0.)).is_none(), "nor is nothing at all");
    }

    #[test]
    fn noughts_are_not_the_room() {
        // (a microphone that opens with 0.1 s of them, in a room louder than `least`)
        let opens = |k: f32| {
            let mut x = said(k, 0.01).concat();
            x[..1600].fill(0.);
            x.chunks(PIECE).map(<[f32]>::to_vec).collect::<Vec<_>>()
        };
        assert!(cut(0.002, opens(0.)).is_none(), "that room isn't speaking");
        let v = cut(0.002, opens(0.3)).expect("a voice in it wasn't heard");
        assert!(v.len() <= 40 * PIECE, "its end wasn't noticed: {} pieces", v.len() / PIECE);
        assert!(cut(0.002, said(0.3, 0.)).is_some(), "nor was one after nothing but noughts");
    }

    #[test]
    fn a_hiss_that_begins_is_not_a_voice() {
        // (a headset woken beside a socket with nothing in it: its hiss from the 10th piece on; at the 55th someone speaks)
        let hiss = said(0., 0.006).concat();
        let mut x: Vec<Vec<f32>> = said(0., 0.0003).into_iter().take(10).collect();
        x.extend((0..81).map(|i| (0..PIECE).map(|j| hiss[(i * PIECE + j) % hiss.len()] + if (45..61).contains(&i) { 0.2 * (j as f32 * 0.21).sin() } else { 0. }).collect()));
        let v = cut(0.002, x).expect("what was said over it wasn't heard");
        assert!(v.iter().any(|x| *x > 0.15) && v.len() <= 40 * PIECE, "the hiss was taken for a sentence: {} pieces", v.len() / PIECE);
    }

    #[test]
    fn a_click_is_not_a_voice() {
        let mut x = said(0., 0.0002);
        x[10] = vec![0.5; PIECE];
        assert!(cut(0.002, x).is_none());
    }

    // Windows' way to a microphone tried on an output's own sound (counted, never looked at): NETHERFLOW_LOOPBACK=1
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn the_real_way_in() {
        use windows::Win32::Media::Audio::*;
        use windows::Win32::System::Com::*;
        dev::thread();
        let mut m = unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            dev::Mic::on(&all.GetDefaultAudioEndpoint(eRender, eConsole).unwrap(), AUDCLNT_STREAMFLAGS_LOOPBACK).unwrap()
        };
        let (t0, mut n) = (Instant::now(), 0);
        while t0.elapsed() < Duration::from_secs(2) {
            let mut v = Vec::new();
            m.read(&mut v).unwrap();
            n += v.len();
            std::thread::sleep(Duration::from_millis(20));
        }
        eprintln!("{n} samples in {:.2} s", t0.elapsed().as_secs_f32());
        assert!((28_000..=34_000).contains(&n), "16 kHz, one channel: {n} samples in 2 s");
    }
}
