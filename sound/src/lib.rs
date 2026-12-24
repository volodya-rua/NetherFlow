// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// NetherFlow's sound engine on Windows: a small program the app starts (soundengine.js) and talks to in lines of JSON —
// stdin what to do, stdout what happened. Songs are read and decoded by Windows itself (Media Foundation: YouTube's
// Opus in WebM, AAC, MP3, FLAC, WAV… from the app's own local addresses or a file), turned to the output's rate (a
// windowed-sinc resampler), and played by Rust through the output picked (cpal, WASAPI) — Chrome's sound process
// never started. The page's two players (Smooth mix blends one into the other) are players 0 and 1 here, each at its own
// speed (a podcast's: the pitch kept, as the browser's playbackRate keeps it — dsp.rs's Stretch); everything
// after them is the page's own sound graph, in its order: the headphones' correction, the equalizer, Sing's voice
// remover (or the AI's version of the song, in its place), 360 sound, the sound tools, the spectrum the visuals move to
// (made as the browser's analyser makes it), the booster, and the master that never lets a peak past the ceiling.
//   in:  {"op":"src","id":0,"url":"…","at":0} play pause {"op":"seek","t":12.5} {"op":"vol","v":0.8} stop
//        {"op":"rate","id":0,"v":1.5} (a podcast's speed, its pitch kept: 1 again at each src; its time said as the song's)
//        {"op":"hp","pre":-6.2,"f":[["peaking",105,-3.1,0.7],…]} {"op":"eq","on":true,"g":[10 dB]} {"op":"boost","g":1.5}
//        {"op":"fx","sing":0.8,"space":"Hall","cross":"Light","clarity":true,"lowvol":0.4,"night":false} (lowvol −1: off)
//        {"op":"mood","dream":"Dream","drift":0.3,"profile":"Gaming","tune":{"level":-4},"snap":false} (Dream mode, Drift off's depth 0…1, the audio profile and its sliders moved: mood.rs)
//        {"op":"range","min":-92,"max":-12}
//        {"op":"aipart","p":3,"file":"…","start":31.2} {"op":"ai","id":0,"on":true,"voice":0.2} aiclear
//        {"op":"out","name":"Speakers (…)"} ("" the default) {"op":"meta","title":…,"artist":…,"album":…,"art":"https://…"} quit
//        {"op":"then","id":0,"to":1} (player 1 begun the moment player 0's song ends: no gap; "to":-1 none)
//        {"op":"scan","k":1,"w":"out","url":"…","from":120,"len":40} (a part listened through: its sound's start and end, fade, beat — scan.rs)
//        {"op":"main","id":1} (the app's own player now — Smooth mix swapped them: what Windows' media controls show)
//        {"op":"shown","t":190.2,"d":200} (the time Windows' media controls show, as the app's timeline shows it — a Smooth
//        mix's song going out —, on from there; no "t": the app's own player's again; "main" too)
//   out: ready meta(d) playing t(t,d,p,w,ahead,r: its speed) ended err spec(h: 512 bytes in hex) out(rate, ok, dev) key(k, t: a media key)
//        (a player's meta, playing, t, ended and err carry n: its load — one more at each src or stop — so what's said
//        of a song already left can be passed over)
// On Linux (lin.rs): the same engine, its songs decoded by Symphonia and the system's Opus, played through ALSA, the
// media keys over MPRIS. On Android (lin.rs, android.rs): inside the app itself, Opus decoded by Android's own MediaCodec,
// played through AAudio. The engine itself here (run); main.rs the desktop's program around it, android.rs the phone's.
mod dsp;
mod scan;
pub mod fx; // (public for the app's own measurements of 360 sound: eq.rs space_heard)
pub mod mood;
mod feel;
#[cfg(test)]
mod check; // (the sound tools on real songs, by the numbers, and clips to listen to)
#[cfg(test)]
mod pairs; // (every pair of the sound choices together: nothing broken, past full scale, or a click)
mod ai;
mod http;
#[cfg(windows)]
mod smtc;
#[cfg(windows)]
mod opus;
#[cfg(any(target_os = "linux", target_os = "android"))]
mod lin;
#[cfg(any(target_os = "linux", target_os = "android"))]
pub use lin::{piece, probe};
#[cfg(not(target_os = "android"))]
pub use ai::child as ai_program; // (the engine's "--ai": Sing's AI, a program of its own on computers — ai.rs)
pub use ai::voice_alone; // (the voice alone of a whole song, for the lyrics' timing — ai.rs)
#[cfg(any(target_os = "linux", target_os = "android"))]
use lin::{self as mf, mpris as smtc, open_out};
#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use lin::mpris as media; // (the phone's media controls: lin.rs)

#[cfg(windows)]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const PLAYERS: usize = 2;
const AHEAD: f64 = 2.; // seconds decoded ahead of what's heard
// a pause pressed: the sound fades out over FADE_OUT, then stands still; play pressed: it fades in over FADE_IN (the
// user's word, 19 Dec: "Fade in and Fade out While playing and pausing the music … like in apple music"; and "even
// better, smoother, richer": no corner at either end, and its top softening as it goes, opening as it comes back; and on
// 20 Dec "make the fade in and fade out better": longer, its loudness falling evenly to the ear, the music walking away
// and coming back)
pub const FADE_OUT: f64 = 0.9;
pub const FADE_IN: f64 = 1.2;
const XF: f64 = 0.09;
// (a switch crossed over 10 ms, never a jump: the equalizer turned on or off or a style picked, and the song let into 360
// sound again once what it held of before is let go)
const SMOOTH: f64 = 0.01;

// Smooth mix, played here (radio.rs says when, and how long): the song coming in begun on the very frame the one going out
// reaches `at`, and the two crossed over frame by frame — each one's bass set apart from the rest: the outgoing's held
// till the swap, on a beat, the incoming's let in there (two basslines never over each other, as a DJ swaps them); the
// rest crossed equal power; the outgoing's top let go as it leaves
#[derive(Clone, Copy)]
struct Mix {
    inn: usize,
    out: usize,
    at: f64,    // (the outgoing's second the incoming begins at; below 0: at once)
    len: f64,   // s
    keep: bool, // (the outgoing fades by itself: whole till its own fade's nearly done)
    c0: f32,    // (the incoming's loudness against the outgoing's, 1 by the end)
    xs: f32,    // (where in it the bass swaps, 0 … 1, and over how much of it)
    w: f32,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Mix {
    // a player's bass, the rest, and how much of its top is let go — x (0 … 1) through the mix
    fn gains(&self, inn: bool, x: f32) -> [f32; 3] {
        let (s, a) = (smooth((x - self.xs) / self.w.max(1e-3) + 0.5), x * std::f32::consts::FRAC_PI_2);
        if inn {
            let c = self.c0 + (1. - self.c0) * x;
            return [s * c, a.sin() * c, 0.];
        }
        let rest = if !self.keep { a.cos() } else if x < 0.6 { 1. } else { ((x - 0.6) / 0.4 * std::f32::consts::FRAC_PI_2).cos() };
        [1. - s, rest, smooth((x - 0.45) / 0.55)]
    }
} // a seek heard: what was about to be heard fades out over this long, the sound from there fades in
const FREQS: [f32; 10] = [32., 64., 125., 250., 500., 1000., 2000., 4000., 8000., 16000.]; // (the page's EQ.freqs)
const AI_SR: f64 = 44100.; // (the AI's parts: AI_SEG samples at AI_SR, the first AI_N before the part's start — the page's own)
const AI_SEG: f64 = 524_288.;
const AI_N: f64 = 4096.;

fn ld(a: &AtomicU64) -> f64 {
    f64::from_bits(a.load(Relaxed))
}
fn st(a: &AtomicU64, v: f64) {
    a.store(v.to_bits(), Relaxed)
}
fn ldf(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Relaxed))
}

#[derive(Default)]
struct Player {
    buf: Mutex<VecDeque<[f32; 2]>>, // decoded, at the output's rate, waiting to be heard
    playing: AtomicBool,
    gain: AtomicU32,     // f32: the page's volume for this player
    base: AtomicU64,     // f64: the second of the song `heard` counts from (a load or a seek)
    heard: AtomicU64,    // frames heard since
    dur: AtomicU64,      // f64: its length (0 till known)
    loaded: AtomicBool,  // a song's in it
    done: AtomicBool,    // decoded to its end
    ended: AtomicU64,    // ... and all of it heard: the event's to send (the load that ended; 0: none)
    load: AtomicU64,     // (one more at each src or stop: what's opened, read or said of a load since left, dropped)
    fresh: AtomicBool,   // a play or seek since frames were last heard
    started: AtomicBool, // frames heard after one: "playing" to send
    waiting: AtomicBool, // playing, nothing to hear yet (a stream catching up)
    url: Mutex<String>,  // its song: the AI, made here, decodes it again (ai.rs)
    speed: AtomicU64,    // f64: a podcast's speed, its pitch kept (1 for a song: each src)
    gen: AtomicU32,      // (one more at each load, seek or stop: what the output holds of before, let go)
    then: AtomicU32,     // the player begun the moment this one's song ends, + 1 (0: none) — "then"
    old: Mutex<Vec<[f32; 2]>>, // a seek heard: what was about to be heard, to fade out (and from which second of the song)
    old_t: AtomicU64,    // f64
    xf: AtomicBool,      // ... and the sound from there to fade in
    fade: AtomicU32,     // a fade asked for: 1 out (a pause pressed), 2 in (play pressed), 3 none (any other play or pause)
    fading: AtomicBool,  // fading out to a pause: a seek, a load or a stop meanwhile pauses it at once
}

struct Eq {
    on: bool,
    g: [f32; 10],
}

// what the page has on of its effects
#[derive(Clone)]
struct FxSet {
    sing: f64,
    space: String,
    cross: String,
    clarity: bool,
    lowvol: f64,
    night: bool,
    level: f64, // (the volume, 0 … 1: Night mode and the kick take it out)
}

// a part of the AI's version (Sing): the music and the voice apart, at the output's rate, from `start` (s) on
struct AiPart {
    start: f64,
    acc: Vec<[i16; 2]>,
    voice: Vec<i16>,
}

struct Ring {
    s: Vec<f32>,
    w: usize,
}

impl Ring {
    fn push(&mut self, v: f32) {
        self.s[self.w] = v;
        self.w = (self.w + 1) % self.s.len();
    }
    fn last(&self, out: &mut [f32]) {
        let (n, l) = (out.len(), self.s.len());
        for (k, o) in out.iter_mut().enumerate() {
            *o = self.s[(self.w + l - n + k) % l];
        }
    }
}

struct Shared {
    p: Vec<Player>,
    rate: AtomicU32,
    eq: Mutex<Eq>,
    eq_ver: AtomicU32,
    hp: Mutex<(f32, Vec<(u8, f32, f32, f32)>)>,
    hp_ver: AtomicU32,
    boost: AtomicU32,
    fx: Mutex<FxSet>,
    fx_ver: AtomicU32,
    ai: Mutex<HashMap<i64, Arc<AiPart>>>,
    ai_ver: AtomicU32,
    ai_on: AtomicBool,
    ai_id: AtomicU32,
    ai_voice: AtomicU32,
    mono: Mutex<Ring>,
    range: Mutex<(f32, f32)>,
    dev: Mutex<String>,
    reopen: AtomicBool,
    lat: AtomicU32, // f32: the output's delay, s (from a buffer's writing to its being heard)
    main: AtomicU32, // the app's own player (the other: a song readied, or fading in or out) — "main"
    shown: Mutex<Option<(f64, f64, std::time::Instant)>>, // the app's own timeline for the media controls, and when it was said — "shown"
    tell: AtomicBool, // the media controls told again at once ("main", "shown")
    mix: Mutex<Option<Mix>>,
    mix_ver: AtomicU32,
    mood: Mutex<mood::Set>,
    mood_ver: AtomicU32,
    vari: AtomicU64, // f64: the speed songs are read at now (Dream mode, Drift off), the clock's with the podcast speed
    near: AtomicU32, // Singer close: 0 off, 1 in front, 2 at your ear (fx/near.rs)
    bass: AtomicU32, // Feel the bass: 0 off, 1 Light, 2 Strong (feel.rs)
    kicks: Mutex<VecDeque<feel::Hit>>, // (Feel the bass: the kicks found, on their way to the controller)
    t0: std::time::Instant,            // (the engine's clock: when each kick's heard)
}

// (fade: the output's rate for a seek while it's heard — what was about to be heard kept, to fade out under the sound
// from there, no click; 0: none. All of it with the buffer held: the output sees the reset whole)
fn reset(p: &Player, at: f64, fade: u32) {
    let mut b = p.buf.lock().unwrap();
    if fade > 0 {
        let n = ((fade as f64 * XF) as usize).min(b.len());
        *p.old.lock().unwrap() = b.drain(..n).collect();
        st(&p.old_t, ld(&p.base) + p.heard.load(Relaxed) as f64 / fade as f64);
        p.xf.store(true, Relaxed);
    }
    b.clear();
    st(&p.base, at);
    p.heard.store(0, Relaxed);
    p.ended.store(0, Relaxed);
    for f in [&p.done, &p.started, &p.waiting] {
        f.store(false, Relaxed);
    }
    p.fresh.store(true, Relaxed);
    p.gen.fetch_add(1, Relaxed);
}

// the output's rate changed from `old`: a player's place worked out at the old rate and counted from there; the second
// to take its song from (None: nothing to seek — no song, one that's been heard out, a live one with no length)
fn rerate(p: &Player, old: u32) -> Option<f64> {
    if !p.loaded.load(Relaxed) {
        return None;
    }
    let t = ld(&p.base) + p.heard.load(Relaxed) as f64 / old as f64;
    let over = p.done.load(Relaxed) && p.buf.lock().unwrap().is_empty();
    if over || ld(&p.dur) <= 0. {
        st(&p.base, t);
        p.heard.store(0, Relaxed);
        return None;
    }
    reset(p, t, 0);
    Some(t)
}

// ---- Media Foundation: a song opened (an address or a file), read piece by piece as floats, its rate turned to the
// output's ----
#[cfg(windows)]
mod mf {
    use super::dsp::Resampler;
    use windows::core::{GUID, HSTRING, PCWSTR};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
    use windows::Win32::System::Variant::VT_I8;

    const FIRST: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    fn e(x: windows::core::Error) -> String {
        x.message().to_string()
    }

    pub struct Mf {
        r: IMFSourceReader,
        ch: usize,
        rate: u32,
        pub out: u32,
        pub dur: f64,
        rs: Resampler,
        skip_to: f64,
    }

    unsafe fn format(r: &IMFSourceReader) -> Result<(usize, u32), String> {
        let t = r.GetCurrentMediaType(FIRST).map_err(e)?;
        Ok((t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(e)?.max(1) as usize, t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(e)?))
    }

    impl Mf {
        pub fn open(url: &str, out: u32) -> Result<Self, String> {
            unsafe {
                MFStartup(0x0002_0070, 0).map_err(e)?; // (MF_VERSION, MFSTARTUP_FULL)
                let h = HSTRING::from(url);
                let r = MFCreateSourceReaderFromURL(PCWSTR(h.as_ptr()), None::<&IMFAttributes>).map_err(e)?;
                r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(e)?;
                r.SetStreamSelection(FIRST, true).map_err(e)?;
                let mt = MFCreateMediaType().map_err(e)?;
                mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(e)?;
                mt.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float).map_err(e)?;
                r.SetCurrentMediaType(FIRST, None, &mt).map_err(e)?;
                let (ch, rate) = format(&r)?;
                let dur = r
                    .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
                    .map(|v| v.Anonymous.Anonymous.Anonymous.uhVal as f64 / 1e7)
                    .unwrap_or(0.);
                Ok(Self { r, ch, rate, out, dur, rs: Resampler::new(rate, out), skip_to: 0. })
            }
        }
        pub fn set_out(&mut self, out: u32) {
            self.out = out;
            self.rs = Resampler::new(self.rate, out);
        }
        pub fn seek(&mut self, t: f64) {
            let pv = PROPVARIANT {
                Anonymous: PROPVARIANT_0 {
                    Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                        vt: VT_I8,
                        wReserved1: 0,
                        wReserved2: 0,
                        wReserved3: 0,
                        Anonymous: PROPVARIANT_0_0_0 { hVal: (t.max(0.) * 1e7) as i64 },
                    }),
                },
            };
            unsafe {
                let _ = self.r.SetCurrentPosition(&GUID::zeroed(), &pv);
            }
            self.rs = Resampler::new(self.rate, self.out);
            self.skip_to = t;
        }
        /// The next piece, stereo at the output's rate (maybe empty); None at the end.
        pub fn read(&mut self) -> Result<Option<Vec<[f32; 2]>>, String> {
            unsafe {
                let (mut flags, mut ts) = (0u32, 0i64);
                let mut sample: Option<IMFSample> = None;
                self.r.ReadSample(FIRST, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut sample)).map_err(e)?;
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return Ok(None);
                }
                if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                    let (ch, rate) = format(&self.r)?;
                    if rate != self.rate {
                        self.rs = Resampler::new(rate, self.out);
                    }
                    (self.ch, self.rate) = (ch, rate);
                }
                let Some(s) = sample else { return Ok(Some(Vec::new())) };
                let buf = s.ConvertToContiguousBuffer().map_err(e)?;
                let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
                buf.Lock(&mut p, None, Some(&mut len)).map_err(e)?;
                let f = std::slice::from_raw_parts(p as *const f32, len as usize / 4);
                let mut fr: Vec<[f32; 2]> = f.chunks_exact(self.ch).map(|c| [c[0], if self.ch > 1 { c[1] } else { c[0] }]).collect();
                buf.Unlock().map_err(e)?;
                // (after a seek: what's before the second asked for dropped — the decoder starts at the packet before it)
                if self.skip_to > 0. {
                    let t0 = ts as f64 / 1e7;
                    if self.skip_to > t0 {
                        let n = (((self.skip_to - t0) * self.rate as f64) as usize).min(fr.len());
                        fr.drain(..n);
                    }
                    if !fr.is_empty() {
                        self.skip_to = 0.;
                    }
                }
                let mut out = Vec::with_capacity(fr.len() * self.out as usize / self.rate.max(1) as usize + 64);
                self.rs.run(&fr, &mut out);
                Ok(Some(out))
            }
        }
    }

    // a song as the players read it: Media Foundation's, or an Ogg file's — Media Foundation has no reader for Ogg, so
    // Symphonia reads those (mod ogg)
    pub struct Source {
        pub out: u32,
        pub dur: f64,
        s: Either,
    }
    enum Either {
        Mf(Mf),
        Ogg(super::ogg::Ogg),
    }
    impl Source {
        pub fn open(url: &str, out: u32) -> Result<Self, String> {
            let s = match super::ogg::file(url) {
                Some(f) => Either::Ogg(super::ogg::Ogg::open(f, out)?),
                None => Either::Mf(Mf::open(url, out)?),
            };
            let dur = match &s {
                Either::Mf(m) => m.dur,
                Either::Ogg(o) => o.dur,
            };
            Ok(Self { out, dur, s })
        }
        pub fn set_out(&mut self, out: u32) {
            self.out = out;
            match &mut self.s {
                Either::Mf(m) => m.set_out(out),
                Either::Ogg(o) => o.set_out(out),
            }
        }
        pub fn seek(&mut self, t: f64) {
            match &mut self.s {
                Either::Mf(m) => m.seek(t),
                Either::Ogg(o) => o.seek(t),
            }
        }
        /// The next piece, stereo at the output's rate (maybe empty); None at the end.
        pub fn read(&mut self) -> Result<Option<Vec<[f32; 2]>>, String> {
            match &mut self.s {
                Either::Mf(m) => m.read(),
                Either::Ogg(o) => o.read(),
            }
        }
    }
}

// ---- Ogg files on Windows (Vorbis; FLAC in Ogg; Opus, .opus): Media Foundation has no reader for them — Symphonia
// reads them, as it does on Linux (lin.rs's Source; of the app's addresses, the Ogg ones), their Opus decoded by Windows' own (opus.rs) ----
#[cfg(windows)]
mod ogg {
    use super::dsp::Resampler;
    use super::opus::Opus;
    use std::io::{Read, Seek};
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL, CODEC_TYPE_OPUS};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
    use symphonia::core::io::{MediaSource, MediaSourceStream};
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;
    use symphonia::core::units::{Time, TimeBase};

    /// A song that is an Ogg one, opened: a file (its first bytes say so, whatever its name), or the app's own address
    /// for one (its kind said in it, m=audio/ogg: a podcast's .ogg or .opus episode — read as Linux reads, http.rs);
    /// None for another kind — Media Foundation's.
    pub fn file(url: &str) -> Option<Box<dyn MediaSource>> {
        if url.starts_with("http://") {
            let ogg = url.split(['?', '&']).any(|kv| kv == "m=audio%2Fogg");
            return ogg.then(|| super::http::Http::open(url).ok()).flatten().map(|h| Box::new(h) as _);
        }
        let mut f = std::fs::File::open(url).ok()?;
        let mut head = [0u8; 4];
        f.read_exact(&mut head).ok()?;
        (&head == b"OggS" && f.rewind().is_ok()).then(|| Box::new(f) as _)
    }

    fn secs(t: Time) -> f64 {
        t.seconds as f64 + t.frac
    }

    pub struct Ogg {
        fmt: Box<dyn FormatReader>,
        dec: Dec,
        sb: Option<SampleBuffer<f32>>,
        track: u32,
        tb: Option<TimeBase>,
        rate: u32,
        out: u32,
        pub dur: f64,
        rs: Resampler,
        skip_to: f64,
        pre: f64, // (Opus: its encoder's lead-in, s — the packets' times count it, the song's don't)
    }

    enum Dec {
        Sym(Box<dyn Decoder>),
        Opus(Opus),
    }

    impl Ogg {
        pub fn open(f: Box<dyn MediaSource>, out: u32) -> Result<Self, String> {
            let opts = FormatOptions { enable_gapless: true, ..Default::default() };
            let fmt = symphonia::default::get_probe().format(&Hint::new(), MediaSourceStream::new(f, Default::default()), &opts, &MetadataOptions::default()).map_err(|e| e.to_string())?.format;
            let t = fmt.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("no sound in it")?;
            let (track, p) = (t.id, t.codec_params.clone());
            let mut dur = match (p.n_frames, p.time_base, p.sample_rate) {
                (Some(n), Some(tb), _) => secs(tb.calc_time(n)),
                (Some(n), None, Some(r)) => n as f64 / r as f64,
                _ => 0.,
            };
            let (dec, rate, pre) = if p.codec == CODEC_TYPE_OPUS {
                // (Symphonia has no Opus decoder: Windows' own decodes it — opus.rs)
                let head = p.extra_data.as_deref().filter(|h| h.len() >= 19 && h.starts_with(b"OpusHead")).ok_or("no Opus header")?;
                let pre = u16::from_le_bytes([head[10], head[11]]) as f64 / 48000.;
                dur = (dur - pre).max(0.);
                (Dec::Opus(Opus::new(head)?), 48000, pre)
            } else {
                (Dec::Sym(symphonia::default::get_codecs().make(&p, &DecoderOptions::default()).map_err(|e| e.to_string())?), p.sample_rate.unwrap_or(44100), 0.)
            };
            Ok(Self { fmt, dec, sb: None, track, tb: p.time_base, rate, out, dur, rs: Resampler::new(rate, out), skip_to: 0., pre })
        }
        pub fn set_out(&mut self, out: u32) {
            self.out = out;
            self.rs = Resampler::new(self.rate, out);
        }
        pub fn seek(&mut self, t: f64) {
            // (from a little before: the decoder settles on the way, and what's before the second asked for is dropped)
            let _ = self.fmt.seek(SeekMode::Accurate, SeekTo::Time { time: Time::from((t + self.pre - 0.1).max(0.)), track_id: Some(self.track) });
            match &mut self.dec {
                Dec::Sym(d) => d.reset(),
                Dec::Opus(o) => o.reset(),
            }
            self.rs = Resampler::new(self.rate, self.out);
            self.skip_to = t;
        }
        pub fn read(&mut self) -> Result<Option<Vec<[f32; 2]>>, String> {
            let pk = match self.fmt.next_packet() {
                Ok(p) => p,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(Error::ResetRequired) => return Ok(None), // (a chained stream's next part: its end here)
                Err(e) => return Err(e.to_string()),
            };
            if pk.track_id() != self.track {
                return Ok(Some(Vec::new()));
            }
            let mut fr: Vec<[f32; 2]> = match &mut self.dec {
                Dec::Opus(o) => {
                    // (the decoder drops the lead-in at the start itself; the last packet's padding past the song's end, here)
                    let mut f = o.decode(&pk.data)?;
                    f.truncate(f.len().saturating_sub(pk.trim_end as usize));
                    f
                }
                Dec::Sym(d) => match d.decode(&pk) {
                    Ok(b) => {
                        let ch = b.spec().channels.count().max(1);
                        if self.sb.as_ref().map_or(true, |s| s.capacity() < b.capacity() * ch) {
                            self.sb = Some(SampleBuffer::new(b.capacity() as u64, *b.spec()));
                        }
                        let s = self.sb.as_mut().unwrap();
                        s.copy_interleaved_ref(b);
                        s.samples().chunks_exact(ch).map(|c| [c[0], c[ch.min(2) - 1]]).collect()
                    }
                    Err(Error::DecodeError(_)) => Vec::new(), // (a damaged piece: skipped, as players do)
                    Err(e) => return Err(e.to_string()),
                },
            };
            // (after a seek: what's before the second asked for dropped)
            if self.skip_to > 0. {
                let t0 = self.tb.map_or(0., |tb| secs(tb.calc_time(pk.ts))) - self.pre;
                if self.skip_to > t0 {
                    let n = (((self.skip_to - t0) * self.rate as f64).round() as usize).min(fr.len());
                    fr.drain(..n);
                }
                if !fr.is_empty() {
                    self.skip_to = 0.;
                }
            }
            let mut out = Vec::with_capacity(fr.len() * self.out as usize / self.rate.max(1) as usize + 64);
            self.rs.run(&fr, &mut out);
            Ok(Some(out))
        }
    }

    // an .opus file (pc/tests/tune.opus, made by ffmpeg: half a second of silence, then 440 Hz on the left, 6 s in all)
    // read by Windows' own decoder to the frame: its length, where its tone starts, its pitch; sought, from the second
    // asked for
    #[test]
    fn opus_file_reads_to_the_frame() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let read = |at: f64| {
            let mut o = Ogg::open(file(concat!(env!("CARGO_MANIFEST_DIR"), "/../pc/tests/tune.opus")).unwrap(), 48000).unwrap();
            if at > 0. {
                o.seek(at);
            }
            let mut all = Vec::new();
            while let Some(f) = o.read().unwrap() {
                all.extend(f);
            }
            (o.dur, all)
        };
        let (dur, all) = read(0.);
        assert_eq!((dur, all.len()), (6., 288_000));
        let onset = |f: &[[f32; 2]]| f.iter().position(|s| s[0].abs() > 0.05).unwrap_or(0);
        assert!((23_990..24_010).contains(&onset(&all)), "{}", onset(&all)); // (not 312 off: the lead-in dropped once)
        let up = all[48_000..240_000].windows(2).filter(|w| w[0][0] < 0. && w[1][0] >= 0.).count();
        assert!((up as f64 / 4. - 440.).abs() < 1., "{up}");
        assert_eq!(read(4.5).1.len(), 72_000);
        let rest = read(0.25).1;
        assert!((11_990..12_010).contains(&onset(&rest)), "{}", onset(&rest));
    }
}

enum Cmd {
    Load(String, f64, u64), // (its load number: "src")
    Seek(f64),
    Stop,
}

// a player's decoder: kept AHEAD seconds ahead of what's heard; a load, seek or stop at once. One song at a time: a
// song left (another loaded, or stopped — the player's load number moved on) is never opened if it's still waiting,
// and what its open or read gives back once it's left is dropped — no frames, no end, no error said for the next.
fn decoder(i: usize, sh: Arc<Shared>, rx: mpsc::Receiver<Cmd>, tx: mpsc::Sender<String>) {
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let p = &sh.p[i];
    let mut src: Option<mf::Source> = None;
    let mut n = 0u64; // (the load the song in `src` is)
    loop {
        let rate = sh.rate.load(Relaxed).max(8000);
        let feed = src.is_some() && !p.done.load(Relaxed) && (p.buf.lock().unwrap().len() as f64) < rate as f64 * AHEAD;
        let mut cmd = if feed {
            rx.try_recv().ok()
        } else if src.is_none() {
            // (no song: nothing to do till told — no waking to look)
            match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            }
        } else {
            match rx.recv_timeout(Duration::from_millis(40)) {
                Ok(c) => Some(c),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            }
        };
        // (the timeline dragged: of the seeks waiting, only the last made — each is a request of its own to the app's
        // door; a load or a stop waiting wins, and a seek after it waits its turn)
        while let Some(Cmd::Seek(_)) = cmd {
            match rx.try_recv() {
                Ok(c) => cmd = Some(c),
                Err(_) => break,
            }
        }
        match cmd {
            Some(Cmd::Load(url, at, k)) => {
                src = None;
                if p.load.load(Relaxed) != k {
                    continue; // (a newer load or a stop since: never opened)
                }
                reset(p, at, 0);
                st(&p.dur, 0.);
                let opened = mf::Source::open(&url, rate);
                if p.load.load(Relaxed) != k {
                    continue; // (left while it opened — its address cut, say: nothing of it kept or said)
                }
                n = k;
                match opened {
                    Ok(mut s) => {
                        st(&p.dur, s.dur);
                        if at > 0. {
                            s.seek(at);
                        }
                        let _ = tx.send(json!({ "ev": "meta", "id": i, "d": s.dur, "n": k }).to_string());
                        src = Some(s);
                    }
                    Err(m) => {
                        p.loaded.store(false, Relaxed);
                        p.playing.store(false, Relaxed);
                        let _ = tx.send(json!({ "ev": "err", "id": i, "msg": m, "n": k }).to_string());
                    }
                }
            }
            Some(Cmd::Seek(t)) => {
                if let Some(s) = src.as_mut() {
                    s.seek(t);
                }
                reset(p, t, 0);
            }
            Some(Cmd::Stop) => src = None, // (loaded, playing and the rest are the stop command's: see "stop")
            None => {}
        }
        if let (true, Some(s)) = (feed, src.as_mut()) {
            if s.out != rate {
                s.set_out(rate); // (the output opened again at another rate)
            }
            let g = p.gen.load(Relaxed);
            let got = s.read();
            // (a seek, load or stop meanwhile — the commands' own reset: what was read is of before it, dropped)
            if p.load.load(Relaxed) != n {
                src = None;
                continue;
            }
            if p.gen.load(Relaxed) != g {
                continue;
            }
            match got {
                Ok(Some(fr)) => p.buf.lock().unwrap().extend(fr),
                Ok(None) => p.done.store(true, Relaxed),
                Err(m) => {
                    p.done.store(true, Relaxed);
                    let _ = tx.send(json!({ "ev": "err", "id": i, "msg": m, "n": n }).to_string());
                }
            }
        }
    }
}

// the computer's own volume, how far down (40 dB down: 1), while Loudness at low volume is on: looked at twice a second
static SYS_DOWN: AtomicU32 = AtomicU32::new(0);

#[cfg(windows)]
fn sys_down() -> f32 {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    // ponytail: the default speakers' volume, also when another's picked in Play on
    let db = unsafe {
        (|| -> windows::core::Result<f32> {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let v: IAudioEndpointVolume = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            v.GetMasterVolumeLevel()
        })()
    };
    (-db.unwrap_or(0.) / 40.).clamp(0., 1.)
}

// the page's sound graph, at the output's rate and channels: both players mixed, then the page's effects in its order —
// asked for each buffer by the output (cpal's callback on Windows, ALSA's writer on Linux: lin.rs)
fn graph(sh: Arc<Shared>, rate: u32, ch: usize) -> impl FnMut(&mut [f32]) + Send + 'static {
    let fs = rate as f64;
    sh.rate.store(rate, Relaxed);
    let mut eq = [dsp::Bq::default(); 10];
    let (mut eq_ver, mut eq_on) = (u32::MAX, false);
    // (the equalizer changed: the bank as it was, still run, crossed into the new over SMOOTH; frames of the cross left)
    let (mut eq_was, mut eq_was_on, mut eq_x, eq_n) = ([dsp::Bq::default(); 10], false, 0usize, ((SMOOTH * fs) as usize).max(1));
    let (mut hp, mut hp_pre, mut hp_ver) = (Vec::<dsp::Bq>::new(), 1f32, u32::MAX);
    let (mut sing, mut space, mut master) = (fx::Sing::new(fs), fx::Space::new(fs, fx::mode("Around").unwrap()), fx::Master::new(fs));
    let (mut cross, mut clarity, mut lowvol, mut night) = (fx::Cross::new(fs), fx::Clarity::new(fs), fx::LowVol::new(fs), fx::Night::new(fs));
    let (mut fx_ver, mut ai_ver) = (u32::MAX, u32::MAX);
    let (mut near, mut kick, mut bass_was) = (fx::near::Near::new(fs), feel::Kick::new(fs), false);
    // (Feel the bass: frames heard so far — where a kick's found —, what the detector said, the kicks not yet handed over)
    let (mut frames, mut found, mut hits) = (0u64, Vec::new(), Vec::<feel::Hit>::new());
    // (360 sound: turned on or off, let in and out over 50 ms, never a click; turned on, what it held of before let go
    // and heard once its own delay's filled again; run last buffer)
    let (mut space_w, mut space_wait, mut space_ran, space_step) = (0f64, 0usize, false, 1. / (0.05 * fs));
    // (... and the song let into it again over SMOOTH, frames of it so far: what its echoes play back never begins with a cut;
    // the output's first buffer, nothing heard before, at once)
    let (mut space_in, space_in_n, mut begun) = (usize::MAX, ((SMOOTH * fs) as usize).max(1), false);
    let mut on = FxSet { sing: 0., space: "Off".into(), cross: "Off".into(), clarity: false, lowvol: -1., night: false, level: 1. };
    let mut ai: HashMap<i64, Arc<AiPart>> = HashMap::new();
    let mut scratch: Vec<Vec<[f32; 2]>> = (0..PLAYERS).map(|_| Vec::with_capacity(16384)).collect();
    let mut last_gain = [0f32; PLAYERS];
    let mut last_boost = 1f64; // (the booster as the buffer before ended: a change ramped over the next, as the volume's)
    let mut stretch: Vec<dsp::Stretch> = (0..PLAYERS).map(|_| dsp::Stretch::new(rate)).collect(); // (each player's speed)
    let (mut md, mut md_ver, mut vari) = (mood::Mood::new(fs), u32::MAX, (0..PLAYERS).map(|_| mood::Vari::new()).collect::<Vec<_>>());
    let (mut gens, mut carry) = ([0u32; PLAYERS], [0f64; PLAYERS]);
    // (a seek heard: each player's sound before it fading out, from `at`; frames of the sound after it faded in so far)
    let xn = (fs * XF) as usize;
    let (mut tail, mut at, mut fin): (Vec<Vec<[f32; 2]>>, [usize; PLAYERS], [usize; PLAYERS]) = ((0..PLAYERS).map(|_| Vec::new()).collect(), [0; PLAYERS], [xn; PLAYERS]);
    let fade = move |k: usize, rising: bool| {
        let x = (k as f64 / xn.max(1) as f64).min(1.) * std::f64::consts::FRAC_PI_2; // (equal power: as loud as one, crossing)
        (if rising { x.sin() } else { x.cos() }) as f32
    };
    // (a pause's fade out: frames left of it; play's fade in: frames of it so far — `fin_n` and over, none; heard playing
    // the buffer before)
    let (fo_n, fi_n) = ((fs * FADE_OUT) as usize, (fs * FADE_IN) as usize);
    let (mut fo, mut fi, mut was) = ([0usize; PLAYERS], [fi_n; PLAYERS], [false; PLAYERS]);
    let mut held_at: Option<f64> = None; // (the volume when the master's hold began)
    let mut soft = [[[0f32; 2]; 2]; PLAYERS]; // (each one's top softened as it fades: two low-passes, by how far in it is)
    let k_soft = std::f32::consts::TAU * 20000. / fs as f32;
    let mut keep: Vec<Vec<[f32; 2]>> = (0..PLAYERS).map(|_| Vec::new()).collect(); // (what a pause's fade took, unfaded)
    // (Smooth mix: the one under way, and its frames since the incoming began — none yet; each player's bass, the rest and
    // its top let go as heard last, the filters that set them apart; a mix let go: each back to whole over 0.3 s)
    let (mut mix, mut mix_ver): (Option<(Mix, Option<i64>)>, u32) = (None, 0);
    const WHOLE: [f32; 3] = [1., 1., 0.];
    let mut band = [WHOLE; PLAYERS];
    let (mut split, mut top) = ([dsp::Bq::default(); PLAYERS], [dsp::Bq::default(); PLAYERS]);
    let rel = 1. / (0.3 * fs as f32);
    let silent = std::env::var_os("NETHERFLOW_SOUND_MUTE").is_some(); // (the tests: everything done, nothing heard)
    move |out: &mut [f32]| {
        let n = out.len() / ch;
        // what's changed since: the equalizer, the headphones' correction, the effects, the AI's parts
        let v = sh.eq_ver.load(Relaxed);
        if v != eq_ver && eq_x == 0 {
            if let Ok(e) = sh.eq.try_lock() {
                // (the first, nothing heard before, at once; then crossed — turned on, the new from nothing held of before)
                if eq_ver != u32::MAX && (eq_on || e.on) {
                    (eq_was, eq_was_on, eq_x) = (eq, eq_on, eq_n);
                    if !eq_on {
                        eq = [dsp::Bq::default(); 10];
                    }
                }
                (eq_ver, eq_on) = (v, e.on);
                for (k, b) in eq.iter_mut().enumerate() {
                    let kind = if k == 0 { 0 } else if k == 9 { 2 } else { 1 };
                    b.set(kind, FREQS[k], 1.4, if e.on { e.g[k] } else { 0. }, rate as f32);
                }
            }
        }
        let v = sh.hp_ver.load(Relaxed);
        if v != hp_ver {
            if let Ok(h) = sh.hp.try_lock() {
                hp_ver = v;
                hp_pre = 10f32.powf(h.0 / 20.);
                hp = h.1.iter().map(|&(k, f, g, q)| { let mut b = dsp::Bq::default(); b.set(k, f, q, g, rate as f32); b }).collect();
            }
        }
        let v = sh.fx_ver.load(Relaxed);
        if v != fx_ver {
            if let Ok(f) = sh.fx.try_lock() {
                fx_ver = v;
                on = f.clone();
                sing.to = on.sing;
                if on.space != "Off" {
                    space.set(&on.space);
                }
                clarity.set(on.clarity);
                night.set(on.night);
            }
        }
        let v = sh.mood_ver.load(Relaxed);
        if v != md_ver {
            if let Ok(m) = sh.mood.try_lock() {
                md_ver = v;
                md.set(&m);
            }
        }
        md.block(n);
        let vr = md.rate(); // (Dream mode's speed and Drift off's, as songs are read: pitch with it)
        st(&sh.vari, vr);
        let v = sh.ai_ver.load(Relaxed);
        if v != ai_ver {
            if let Ok(a) = sh.ai.try_lock() {
                ai_ver = v;
                ai = a.clone();
            }
        }
        let ai_on = sh.ai_on.load(Relaxed) && !ai.is_empty();
        let (ai_id, ai_voice) = (sh.ai_id.load(Relaxed) as usize, ldf(&sh.ai_voice));
        let fsr = rate as f64;
        // (the AI's version of a second of the song, where there's a part of it)
        let ai_at = |t: f64| -> Option<[f32; 2]> {
            let a = ai.get(&(((t * AI_SR + AI_N) / AI_SEG).floor() as i64))?;
            let x = ((t - a.start) * fsr).round();
            (x >= 0. && (x as usize) < a.acc.len()).then(|| {
                let (c, vo) = (a.acc[x as usize], a.voice[x as usize] as f32 * ai_voice);
                [(c[0] as f32 + vo) / 32767., (c[1] as f32 + vo) / 32767.]
            })
        };
        // (Smooth mix: a new one taken; its incoming begun on the frame the outgoing reaches its start)
        if sh.mix_ver.load(Relaxed) != mix_ver {
            mix_ver = sh.mix_ver.load(Relaxed);
            mix = sh.mix.lock().unwrap().map(|m| (m, None));
        }
        let mut delay = [0usize; PLAYERS];
        if let Some((m, began @ None)) = &mut mix {
            let o = &sh.p[m.out];
            let late = (ld(&o.base) + o.heard.load(Relaxed) as f64 / fs - m.at) * fs; // (frames past its start: below 0, to come)
            if m.at < 0. || late > -(n as f64) {
                let j0 = if m.at < 0. { 0 } else { (-late).round().clamp(0., n as f64 - 1.) as usize };
                let q = &sh.p[m.inn];
                q.fresh.store(true, Relaxed);
                q.playing.store(true, Relaxed);
                delay[m.inn] = j0;
                *began = Some(-(j0 as i64));
            }
        }
        // each player: what's to be heard now (the AI's version in its place, where there's a part of it)
        for (i, p) in sh.p.iter().enumerate() {
            scratch[i].clear();
            // (a fade asked for: from where the other one had got to, when one was under way)
            match p.fade.swap(0, Relaxed) {
                1 => {
                    fo[i] = if fi[i] < fi_n { fo_n * fi[i] / fi_n.max(1) } else if fo[i] > 0 { fo[i] } else { fo_n };
                    fi[i] = fi_n;
                }
                2 if fo[i] > 0 => (fi[i], fo[i]) = (fi_n * fo[i] / fo_n.max(1), 0),
                2 if !was[i] => fi[i] = 0,
                3 => (fo[i], fi[i]) = (0, fi_n),
                _ => {}
            }
            was[i] = p.playing.load(Relaxed);
            if was[i] && fo[i] == 0 && p.fading.swap(false, Relaxed) {
                // (a fade out's end: paused, what it faded out given back — play carries on from the moment pause was
                // pressed, nothing missed; play pressed right at its end isn't lost)
                let mut b = p.buf.lock().unwrap();
                if p.gen.load(Relaxed) == gens[i] {
                    p.heard.fetch_sub(keep[i].len() as u64, Relaxed);
                    for f in keep[i].drain(..).rev() {
                        b.push_front(f);
                    }
                } else {
                    p.xf.store(false, Relaxed); // (sought right at its end: paused at the seek, nothing of before it kept)
                }
                p.playing.store(p.fade.load(Relaxed) == 2, Relaxed);
                was[i] = false;
            }
            if !p.fading.load(Relaxed) {
                keep[i].clear();
            }
            if !was[i] {
                tail[i].clear(); // (a seek's fading out isn't kept for a later play)
                continue;
            }
            // (fading out: no more frames than the fade has left — the song stands where it ends; Smooth mix's incoming:
            // begun on its frame in this buffer)
            scratch[i].resize(delay[i], [0.; 2]);
            let room = n - delay[i];
            let want = if p.fading.load(Relaxed) { room.min(fo[i]) } else { room };
            let load = p.load.load(Relaxed);
            let speed = ld(&p.speed);
            let mut b = p.buf.lock().unwrap();
            let heard0 = p.heard.load(Relaxed);
            if p.gen.load(Relaxed) != gens[i] {
                (gens[i], carry[i]) = (p.gen.load(Relaxed), 0.);
                stretch[i].clear();
                vari[i].clear();
                keep[i].clear(); // (sought while fading out: what's kept is from the seek on)
                // a seek heard: what's still fading out of one before, and what was about to be heard — each as loud as it
                // would have been — fade out from here; the sound from the seek on fades in
                if p.xf.swap(false, Relaxed) {
                    let mut old = std::mem::take(&mut *p.old.lock().unwrap());
                    if ai_on && i == ai_id && speed == 1. {
                        let t0 = ld(&p.old_t);
                        for (j, s) in old.iter_mut().enumerate() {
                            *s = ai_at(t0 + j as f64 / fsr).unwrap_or(*s);
                        }
                    }
                    let t: Vec<[f32; 2]> = (0..xn)
                        .map(|j| {
                            let (a, ga) = (tail[i].get(at[i] + j).copied().unwrap_or([0.; 2]), fade(at[i] + j, false));
                            let (o, gn) = (old.get(j).copied().unwrap_or([0.; 2]), fade(fin[i] + j, true));
                            [a[0] * ga + o[0] * gn, a[1] * ga + o[1] * gn]
                        })
                        .collect();
                    (tail[i], at[i], fin[i]) = (t, 0, 0);
                }
            }
            let stretched = speed != 1. || stretch[i].busy(); // (at 1× again: it carries on unbroken till the next load or seek)
            let varied = !stretched && (vr != 1. || vari[i].active()); // (Dream mode / Drift off: read faster or slower, pitch moving)
            let mut used = 0.;
            if varied {
                // (the AI's version in place first, by the song's own time: as many frames as can be read now and more)
                if ai_on && i == ai_id {
                    let base = ld(&p.base);
                    for (j, s) in b.iter_mut().take(want * 2 + 2).enumerate() {
                        *s = ai_at(base + (heard0 + j as u64) as f64 / fsr).unwrap_or(*s);
                    }
                }
                used = vari[i].run(&mut b, want, vr, p.done.load(Relaxed), fsr, &mut scratch[i]); // (a pause's fade out isn't kept here: it plays on from where it ended)
            } else if stretched {
                stretch[i].run(&mut b, want, speed, p.done.load(Relaxed), &mut scratch[i]); // (a podcast at its speed, its pitch kept: dsp.rs)
            } else {
                let k = want.min(b.len());
                scratch[i].extend(b.drain(..k));
                if p.fading.load(Relaxed) {
                    keep[i].extend_from_slice(&scratch[i][delay[i]..]);
                }
            }
            let k = scratch[i].len() - delay[i];
            let empty = b.is_empty();
            drop(b);
            // (the song's own frames heard: at a speed, more or fewer than were played — its time as the page's says it)
            let adv = carry[i] + if varied { used } else { k as f64 * speed };
            carry[i] = adv.fract();
            p.heard.fetch_add(adv as u64, Relaxed);
            if ai_on && i == ai_id && !stretched && !varied {
                let base = ld(&p.base);
                for (j, s) in scratch[i].iter_mut().skip(delay[i]).enumerate() {
                    *s = ai_at(base + (heard0 + j as u64) as f64 / fsr).unwrap_or(*s);
                }
            }
            if k > 0 {
                p.waiting.store(false, Relaxed);
                if p.fresh.swap(false, Relaxed) {
                    p.started.store(true, Relaxed);
                }
            }
            if k < want {
                if p.done.load(Relaxed) && empty {
                    // (its load's end — not if another came meanwhile: that one's play isn't taken with it)
                    if p.load.load(Relaxed) == load {
                        p.playing.store(false, Relaxed);
                        p.ended.store(load, Relaxed);
                        // (the song readied to follow it begun here and now, not when the app hears of the end: no gap)
                        if let Some(q) = (p.then.swap(0, Relaxed) as usize).checked_sub(1).and_then(|j| sh.p.get(j)).filter(|q| q.loaded.load(Relaxed)) {
                            q.fresh.store(true, Relaxed);
                            q.playing.store(true, Relaxed);
                        }
                    }
                } else {
                    p.waiting.store(true, Relaxed);
                }
            }
            // (a seek's: the sound from there fading in, under the sound before it fading out)
            for (j, s) in scratch[i].iter_mut().enumerate().take(xn.saturating_sub(fin[i])) {
                let g = fade(fin[i] + j, true);
                *s = [s[0] * g, s[1] * g];
            }
            fin[i] = (fin[i] + k).min(xn);
            let left = tail[i].len().saturating_sub(at[i]).min(n);
            if left > 0 {
                if scratch[i].len() < left {
                    scratch[i].resize(left, [0.; 2]);
                }
                for (j, s) in scratch[i].iter_mut().enumerate().take(left) {
                    let (o, g) = (tail[i][at[i] + j], fade(at[i] + j, false));
                    *s = [s[0] + o[0] * g, s[1] + o[1] * g];
                }
                at[i] += left;
            }
            // (a pause's fade out, play's fade in — how far in, t, eased with no corner at either end (smootherstep, e): its
            // loudness to the ear follows e evenly (the ear hears loudness as the level to the 0.6th power, so the level is
            // e^(5/3) — in decibels it falls evenly, never off a cliff, never lingering at the end); its top let through
            // from 600 Hz at silence to 20 kHz near whole, 12 dB an octave (the music walking away, and back), and the
            // sound unfiltered mixed back in over the last quarter of the way — whole, it's the sound itself, bit for bit; after a seek's
            // crossfade, so the sound from before it fades as well. The same curve both ways: turned round, the same level)
            if fo[i] > 0 || fi[i] < fi_n {
                for s in scratch[i].iter_mut() {
                    let t = if fo[i] > 0 {
                        fo[i] -= 1;
                        if fo[i] == 0 {
                            fi[i] = 0; // (silent now: anything heard after it fades in)
                        }
                        fo[i] as f32 / fo_n as f32
                    } else if fi[i] < fi_n {
                        fi[i] += 1;
                        fi[i] as f32 / fi_n as f32
                    } else {
                        1.
                    };
                    let e = t * t * t * (t * (t * 6. - 15.) + 10.);
                    let d = ((e - 0.75) * 4.).max(0.); // (only near whole: lower, mixed with the filtered, they'd cancel)
                    let (g, a, dry) = (e.powf(5. / 3.), 1. - (-k_soft * 0.03f32.powf(1. - e)).exp(), d * d * (3. - 2. * d));
                    for c in 0..2 {
                        let f = &mut soft[i];
                        f[0][c] += a * (s[c] - f[0][c]);
                        f[1][c] += a * (f[0][c] - f[1][c]);
                        s[c] = g * (s[c] * dry + f[1][c] * (1. - dry));
                    }
                }
            }
        }
        // (Smooth mix: each player's bass set apart from the rest, each at the mix's level — or back to whole)
        let mixing = mix.and_then(|(m, p)| p.map(|p| (m, p)));
        for i in 0..PLAYERS {
            let mine = mixing.filter(|(m, _)| i == m.inn || i == m.out);
            if mine.is_none() && (band[i] == WHOLE || scratch[i].is_empty()) {
                band[i] = WHOLE;
                continue;
            }
            if band[i] == WHOLE {
                (split[i], top[i]) = (dsp::Bq::default(), dsp::Bq::default()); // (from whole: no old state)
            }
            let at = |j: usize| mine.map(|(m, p)| m.gains(i == m.inn, ((p + j as i64) as f64 / (m.len * fs)).clamp(0., 1.) as f32));
            split[i].set(3, 180., 0.707, 0., fs as f32);
            top[i].set(3, 20000. * 0.15f32.powf(at(n / 2).map_or(band[i][2], |g| g[2])), 0.707, 0., fs as f32);
            let rel = if fo[i] > 0 { 0. } else { rel }; // (in a pause's fade out: held where it was — back to whole, two songs whole would swell over the fade)
            for (j, s) in scratch[i].iter_mut().enumerate() {
                band[i] = at(j).unwrap_or([(band[i][0] + rel).min(1.), (band[i][1] + rel).min(1.), (band[i][2] - rel).max(0.)]);
                let low = split[i].run(*s);
                let y = [low[0] * band[i][0] + (s[0] - low[0]) * band[i][1], low[1] * band[i][0] + (s[1] - low[1]) * band[i][1]];
                let t = top[i].run(y); // (kept warm, heard only while the top's let go)
                *s = if band[i][2] > 0. { t } else { y };
            }
        }
        if let Some((_, Some(p))) = &mut mix {
            *p += n as i64;
        }
        let boost = ldf(&sh.boost) as f64;
        master.set_boost(boost.max(last_boost)); // (its ceiling the louder one's while it's ramped)
        #[cfg(test)]
        if check::OPEN.load(Relaxed) {
            master.ceil = 1e9; // (a test: what reaches the master, nothing held back)
        }
        // (fading, or paused at a fade's end till play fades it in — not while another plays whole: that one's its own)
        let whole = |i: usize| fo[i] == 0 && fi[i] == fi_n;
        let want = (0..PLAYERS).any(|i| !whole(i)) && !(0..PLAYERS).any(|i| was[i] && whole(i));
        held_at = if want { held_at.or(Some(boost)) } else { None };
        master.hold = want && held_at == Some(boost); // (the volume changed while held: let go, the hold from before no longer fits)
        let space_on = on.space != "Off";
        // (Singer close: not with 360 sound, which places the voice again; Crossfeed: not with either — it would pull the
        // voice back to the middle, and 360 sound places the song itself)
        let near_on = if space_on { 0 } else { sh.near.load(Relaxed) };
        near.set(near_on);
        cross.set(if space_on || near_on > 0 { "Off" } else { &on.cross });
        // (Loudness at low volume: how far down the app's volume is, and the computer's own — and the room that leaves)
        let app_down = if on.level > 1e-6 { (-20. * on.level.log10()).min(40.) } else { 40. };
        (lowvol.down, lowvol.app, lowvol.vol) = (40. * (on.lowvol.max(0.) + f32::from_bits(SYS_DOWN.load(Relaxed)) as f64), app_down, on.level);
        lowvol.set(on.lowvol >= 0.);
        // (Clarity: the song's own level read, kept under +1 dBFS after the booster, its tilt less as the low volume's
        // lift up top is more)
        (clarity.vol, clarity.boost, clarity.high) = (on.level, boost.max(last_boost), if lowvol.busy() { lowvol.lift } else { 0. });
        (lowvol.boost, near.boost, night.boost) = (boost.max(last_boost), boost.max(last_boost), boost.max(last_boost));
        // (each tool run while it's on or still letting go)
        let tools = [cross.busy(), clarity.busy(), lowvol.busy(), night.busy()];
        let any_tool = tools.iter().any(|&t| t);
        let gains: Vec<f32> = sh.p.iter().map(|p| ldf(&p.gain)).collect();
        // (the volume: Night mode and the kick read the song's own level — the same at any volume)
        let vol = on.level;
        (night.vol, night.hold) = (on.level, want);
        let mood_on = md.active();
        let bass_on = sh.bass.load(Relaxed) > 0;
        if bass_on && !bass_was {
            kick = feel::Kick::new(fs); // (turned on: nothing of the song from before)
        }
        bass_was = bass_on;
        let (t_cb, lat) = (sh.t0.elapsed().as_secs_f64(), ldf(&sh.lat) as f64);
        let near_ran = near.busy();
        if space_on && !space_ran {
            space.clear();
            space_wait = 2 * fx::Space::N;
            space_in = if begun { 0 } else { usize::MAX };
        }
        begun = true;
        space_ran = space_on || space_w > 0.;
        let master_on = eq_on || eq_x > 0 || boost.max(last_boost) > 1.001 || !hp.is_empty() || any_tool || space_ran || mood_on || near_ran;
        let sing_on = on.sing > 0.;
        let mut mono = sh.mono.try_lock().ok();
        for (j, f) in out.chunks_mut(ch).enumerate() {
            let mut m = [0f32; 2];
            for i in 0..PLAYERS {
                if let Some(s) = scratch[i].get(j) {
                    let g = last_gain[i] + (gains[i] - last_gain[i]) * (j as f32 / n as f32); // (a volume change ramped: no click)
                    m[0] += s[0] * g;
                    m[1] += s[1] * g;
                }
            }
            if !hp.is_empty() {
                m = [m[0] * hp_pre, m[1] * hp_pre];
                for b in hp.iter_mut() {
                    m = b.run(m);
                }
            }
            if eq_on || eq_x > 0 {
                let mut y = m;
                if eq_on {
                    for b in eq.iter_mut() {
                        y = b.run(y);
                    }
                }
                if eq_x > 0 {
                    let mut o = m;
                    if eq_was_on {
                        for b in eq_was.iter_mut() {
                            o = b.run(o);
                        }
                    }
                    let w = 0.5 - 0.5 * (std::f32::consts::PI * (eq_n - eq_x) as f32 / eq_n as f32).cos();
                    y = [o[0] + (y[0] - o[0]) * w, o[1] + (y[1] - o[1]) * w];
                    eq_x -= 1;
                }
                m = y;
            }
            let (mut l, mut r) = (m[0] as f64, m[1] as f64);
            if sing_on {
                (l, r) = sing.run(l, r);
            }
            if near_ran {
                (l, r) = near.run(l, r); // (its own fades: against the song as late as it is, never an echo)
            }
            if space_ran {
                let (sl, sr) = if space_in < space_in_n {
                    let g = 0.5 - 0.5 * (std::f64::consts::PI * space_in as f64 / space_in_n as f64).cos();
                    space_in += 1;
                    space.run(l * g, r * g)
                } else {
                    space.run(l, r)
                };
                if space_wait > 0 {
                    space_wait -= 1;
                } else {
                    space_w = if space_on { (space_w + space_step).min(1.) } else { (space_w - space_step).max(0.) };
                }
                // (all the way in: the 360 sound itself, sample for sample as it always was)
                (l, r) = if space_w >= 1. { (sl, sr) } else { (l + (sl - l) * space_w, r + (sr - r) * space_w) };
            }
            if tools[0] {
                (l, r) = cross.run(l, r);
            }
            if tools[1] {
                (l, r) = clarity.run(l, r);
            }
            // (Night mode before the low volume's lift: it levels the song, and the lift follows the volume after it)
            if tools[3] {
                (l, r) = night.run(l, r);
            }
            if tools[2] {
                (l, r) = lowvol.run(l, r);
            }
            if mood_on {
                (l, r) = md.run(l, r);
            }
            if let Some(rg) = mono.as_mut() {
                rg.push(((l + r) * 0.5) as f32); // (the analyser's place: before the booster)
            }
            if bass_on && vol > 1e-4 {
                kick.run((l + r) * 0.5 / vol, &mut found);
                for f in found.drain(..) {
                    // (heard: this buffer's start heard lat on, the master's 10 ms after that, this frame's place in it)
                    let back = j as f64 + 1. - f.back as f64;
                    hits.push(feel::Hit { heard: t_cb + lat + 0.01 + back / fs, at: (frames + j as u64 + 1).saturating_sub(f.back as u64), dec: frames + j as u64, s: f.s, light: f.light, fin: f.fin });
                }
            }
            let b = last_boost + (boost - last_boost) * (j as f64 / n as f64); // (a booster change ramped too: no click)
            (l, r) = (l * b, r * b);
            (l, r) = master.run(l, r, master_on); // (off: only its delay, so nothing jumps as it comes and goes)
            if silent {
                (l, r) = (0., 0.);
            }
            f[0] = l as f32;
            if ch > 1 {
                f[1] = r as f32;
                for x in &mut f[2..] {
                    *x = 0.;
                }
            }
        }
        last_gain.copy_from_slice(&gains);
        last_boost = boost;
        frames += n as u64;
        if !hits.is_empty() {
            if let Ok(mut q) = sh.kicks.try_lock() {
                q.extend(hits.drain(..)); // (else kept for the next buffer: the sound never waits)
                let over = q.len().saturating_sub(64);
                q.drain(..over); // (none taking them — a computer without the controller's tick: never piled up)
            }
        }
    }
}

// the output (the device named, or the default), playing the graph
#[cfg(windows)]
fn open_out(sh: Arc<Shared>, broken: Arc<AtomicBool>) -> Option<(cpal::Stream, String)> {
    let host = cpal::default_host();
    let want = sh.dev.lock().unwrap().clone();
    let named = if want.is_empty() {
        None
    } else {
        host.output_devices().ok().and_then(|mut it| it.find(|d| d.name().is_ok_and(|n| n == want || n.contains(&want) || want.contains(&n))))
    };
    let dev = named.or_else(|| host.default_output_device())?;
    let dev_name = dev.name().unwrap_or_default();
    let cfg = dev.default_output_config().ok()?;
    if cfg.sample_format() != cpal::SampleFormat::F32 {
        return None;
    }
    let mut run = graph(sh.clone(), cfg.sample_rate().0, cfg.channels() as usize);
    let s = dev
        .build_output_stream(
            &cfg.config(),
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let ts = info.timestamp();
                if let Some(d) = ts.playback.duration_since(&ts.callback) {
                    sh.lat.store(d.as_secs_f32().min(2.).to_bits(), Relaxed);
                }
                run(out);
            },
            move |_| broken.store(true, Relaxed),
            None,
        )
        .ok()?;
    s.play().ok()?;
    Some((s, dev_name))
}

// a part of the AI's version, read from the file the page wrote, or the AI program (16-bit: its music's left, right, then
// its voice, each AI_SEG long at 44.1 kHz), turned to the output's rate, kept; the file deleted
fn load_ai(sh: Arc<Shared>, part: i64, file: String, start: f64) -> bool {
    let Ok(bytes) = std::fs::read(&file) else { return false };
    let _ = std::fs::remove_file(&file);
    let seg = bytes.len() / 6;
    let at = |i: usize| i16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]) as f32;
    let acc: Vec<[f32; 2]> = (0..seg).map(|i| [at(i), at(seg + i)]).collect();
    let voice: Vec<f32> = (0..seg).map(|i| at(2 * seg + i)).collect();
    put_ai(&sh, part, start, &acc, &voice);
    true
}

// a part of the AI's version (in 16-bit's units, at 44.1 kHz), turned to the output's rate and kept — from the page's
// file, or made here (ai.rs)
fn put_ai(sh: &Arc<Shared>, part: i64, start: f64, acc_in: &[[f32; 2]], voice_in: &[f32]) {
    let rate = sh.rate.load(Relaxed).max(8000);
    let (mut ra, mut rv) = (dsp::Resampler::new(AI_SR as u32, rate), dsp::Resampler::new(AI_SR as u32, rate));
    let voice_in: Vec<[f32; 2]> = voice_in.iter().map(|v| [*v; 2]).collect();
    let (mut acc, mut voice) = (Vec::new(), Vec::new());
    ra.run(acc_in, &mut acc);
    rv.run(&voice_in, &mut voice);
    let q = |x: f32| x.round().clamp(-32767., 32767.) as i16;
    let a = AiPart { start, acc: acc.iter().map(|s| [q(s[0]), q(s[1])]).collect(), voice: voice.iter().map(|s| q(s[0])).collect() };
    sh.ai.lock().unwrap().insert(part, Arc::new(a));
    sh.ai_ver.fetch_add(1, Relaxed);
}

fn command(v: &Value, sh: &Arc<Shared>, dec: &[mpsc::Sender<Cmd>], tx: &mpsc::Sender<String>, keys: &mpsc::Sender<smtc::Msg>, ai: &mpsc::Sender<ai::Job>) -> bool {
    let id = v["id"].as_u64().unwrap_or(0) as usize;
    let (p, d) = (sh.p.get(id), dec.get(id));
    match v["op"].as_str().unwrap_or("") {
        "src" => {
            if let (Some(p), Some(d)) = (p, d) {
                p.fade.store(3, Relaxed);
                p.fading.store(false, Relaxed);
                // (a load of its own number — what the decoder still holds of the one before is left, never said for
                // this one; its song before let go at once — the decoder's reset comes a moment later, and an output
                // asking meanwhile found the old one ended, and said so for the new)
                let k = p.load.fetch_add(1, Relaxed) + 1;
                p.then.store(0, Relaxed);
                reset(p, v["at"].as_f64().unwrap_or(0.), 0);
                st(&p.speed, 1.); // (a podcast's own speed comes after it: "rate")
                p.loaded.store(true, Relaxed);
                p.playing.store(false, Relaxed);
                *p.url.lock().unwrap() = v["url"].as_str().unwrap_or("").to_string(); // (the AI's song, if Sing asks: ai.rs)
                let _ = d.send(Cmd::Load(v["url"].as_str().unwrap_or("").to_string(), v["at"].as_f64().unwrap_or(0.), k));
            }
        }
        // Sing's AI, made here (ai.rs): the nets (the page's copies of the pack's), a song (the player's own) from a part
        "ai-model" => {
            let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
            let _ = ai.send(ai::Job::Model(s("scnet"), s("vocals"), s("acc")));
        }
        "ai-song" => {
            if let Some(p) = p {
                let url = p.url.lock().unwrap().clone();
                let _ = ai.send(ai::Job::Song { song: v["song"].clone(), url, from: v["from"].as_i64().unwrap_or(0) });
            }
        }
        "ai-stop" => {
            let _ = ai.send(ai::Job::Sleep); // (Sing off — the song changing is "aiclear")
        }
        "play" => {
            if let Some(p) = p.filter(|p| p.loaded.load(Relaxed)) {
                p.fade.store(if v["fade"].as_bool() == Some(true) { 2 } else { 3 }, Relaxed);
                p.fading.store(false, Relaxed);
                p.fresh.store(true, Relaxed);
                p.playing.store(true, Relaxed);
            }
        }
        "mix" => {
            if let Some(p) = p.filter(|p| p.loaded.load(Relaxed)) {
                let f = |k: &str, d: f64| v[k].as_f64().unwrap_or(d);
                p.fade.store(3, Relaxed);
                p.fading.store(false, Relaxed);
                let out = (v["out"].as_u64().unwrap_or(0) as usize).min(PLAYERS - 1);
                *sh.mix.lock().unwrap() = Some(Mix { inn: id, out, at: f("at", -1.), len: f("len", 8.).max(0.5), keep: v["keep"] == true, c0: f("c0", 1.) as f32, xs: f("xs", 0.5) as f32, w: f("w", 0.06) as f32 });
                sh.mix_ver.fetch_add(1, Relaxed);
            }
        }
        "unmix" => {
            *sh.mix.lock().unwrap() = None;
            sh.mix_ver.fetch_add(1, Relaxed);
        }
        "pause" => {
            if let Some(p) = p {
                // (waiting for the song's next part, nothing heard: paused at once — the fade would wait for it)
                if v["fade"].as_bool() == Some(true) && p.playing.load(Relaxed) && !p.waiting.load(Relaxed) {
                    p.fading.store(true, Relaxed); // (the output pauses it at the fade's end)
                    p.fade.store(1, Relaxed);
                } else {
                    p.fade.store(3, Relaxed);
                    p.fading.store(false, Relaxed);
                    p.playing.store(false, Relaxed);
                }
            }
        }
        "seek" => {
            if let (Some(p), Some(d)) = (p, d) {
                // (from there at once, as "src": a song at its end sought back and played — Repeat one, Play at the end
                // — was found by the output still ended, its end said again, or it stayed silent, its clock still)
                // (fading out to a pause: the fade carries on over the sound from there, the sound before it crossfaded
                // away under it — cut dead, it clicked — and it pauses there at the fade's end)
                let t = v["t"].as_f64().unwrap_or(0.);
                reset(p, t, if p.playing.load(Relaxed) { sh.rate.load(Relaxed) } else { 0 });
                let _ = d.send(Cmd::Seek(t));
            }
        }
        "vol" => {
            if let Some(p) = p {
                p.gain.store((v["v"].as_f64().unwrap_or(1.) as f32).clamp(0., 1.).to_bits(), Relaxed);
            }
        }
        // a part of a song listened through (scan.rs), for Smooth mix: said as {"ev":"scan","k":…,"w":…,…}
        "scan" => {
            let (tx, v) = (tx.clone(), v.clone());
            std::thread::spawn(move || {
                let (k, w) = (v["k"].clone(), v["w"].clone());
                let (from, len) = (v["from"].as_f64().unwrap_or(0.), v["len"].as_f64().unwrap_or(30.));
                if let Ok(mut r) = scan::run(v["url"].as_str().unwrap_or(""), from, len, w == "out") {
                    (r["k"], r["w"]) = (k, w);
                    let _ = tx.send(r.to_string());
                }
            });
        }
        "main" => {
            sh.main.store(id.min(PLAYERS - 1) as u32, Relaxed);
            *sh.shown.lock().unwrap() = None;
            sh.tell.store(true, Relaxed);
        }
        "shown" => {
            *sh.shown.lock().unwrap() = v["t"].as_f64().map(|t| (t, v["d"].as_f64().unwrap_or(0.), std::time::Instant::now()));
            sh.tell.store(true, Relaxed);
        }
        "then" => {
            if let Some(p) = p {
                p.then.store(v["to"].as_i64().filter(|&j| j >= 0 && (j as usize) < PLAYERS && j as usize != id).map_or(0, |j| j as u32 + 1), Relaxed);
            }
        }
        "rate" => {
            if let Some(p) = p {
                st(&p.speed, v["v"].as_f64().unwrap_or(1.).clamp(0.5, 4.));
            }
        }
        "stop" => {
            // (unloaded here, in the commands' own order: the decoder, still busy reading, can take its stop after a
            // newer src and play, and once took their play with it — the song after never started)
            if let Some(p) = p {
                p.load.fetch_add(1, Relaxed);
                p.then.store(0, Relaxed);
                reset(p, 0., 0);
                p.loaded.store(false, Relaxed);
                p.playing.store(false, Relaxed);
                p.fade.store(3, Relaxed);
                p.fading.store(false, Relaxed);
            }
            if let Some(d) = d {
                let _ = d.send(Cmd::Stop);
            }
        }
        "eq" => {
            let mut e = sh.eq.lock().unwrap();
            e.on = v["on"].as_bool().unwrap_or(false);
            for (k, x) in v["g"].as_array().into_iter().flatten().take(10).enumerate() {
                e.g[k] = (x.as_f64().unwrap_or(0.) as f32).clamp(-24., 24.);
            }
            sh.eq_ver.fetch_add(1, Relaxed);
        }
        "hp" => {
            let pre = v["pre"].as_f64().unwrap_or(0.) as f32;
            let fs: Vec<(u8, f32, f32, f32)> = v["f"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| {
                    let kind = match x[0].as_str()? { "lowshelf" => 0, "peaking" => 1, "highshelf" => 2, _ => return None };
                    Some((kind, x[1].as_f64()? as f32, (x[2].as_f64()? as f32).clamp(-24., 24.), (x[3].as_f64().unwrap_or(0.7) as f32).max(0.05)))
                })
                .take(32)
                .collect();
            *sh.hp.lock().unwrap() = (pre.clamp(-30., 12.), fs);
            sh.hp_ver.fetch_add(1, Relaxed);
        }
        "fx" => {
            let s = |k: &str| v[k].as_str().unwrap_or("Off").to_string();
            *sh.fx.lock().unwrap() = FxSet {
                sing: v["sing"].as_f64().unwrap_or(0.).clamp(0., 1.),
                space: s("space"),
                cross: s("cross"),
                clarity: v["clarity"].as_bool().unwrap_or(false),
                lowvol: v["lowvol"].as_f64().unwrap_or(-1.).min(1.),
                night: v["night"].as_bool().unwrap_or(false),
                level: v["level"].as_f64().unwrap_or(1.).clamp(0., 1.),
            };
            sh.near.store(match v["near"].as_str() { Some("In front") => 1, Some("At your ear") => 2, _ => 0 }, Relaxed);
            sh.bass.store(match v["bass"].as_str() { Some("Light") => 1, Some("Strong") => 2, _ => 0 }, Relaxed);
            sh.fx_ver.fetch_add(1, Relaxed);
        }
        "mood" => {
            let s = |k: &str| v[k].as_str().unwrap_or("Off").to_string();
            *sh.mood.lock().unwrap() = mood::Set { dream: s("dream"), drift: v["drift"].as_f64().unwrap_or(0.).clamp(0., 1.), profile: s("profile"), tune: v["tune"].as_object().map_or(Vec::new(), |o| o.iter().filter_map(|(k, x)| Some((k.clone(), x.as_f64()?))).collect()), snap: v["snap"].as_bool().unwrap_or(false) };
            sh.mood_ver.fetch_add(1, Relaxed);
        }
        "aipart" => {
            let (sh, file, part, start) = (sh.clone(), v["file"].as_str().unwrap_or("").to_string(), v["p"].as_i64().unwrap_or(0), v["start"].as_f64().unwrap_or(0.));
            std::thread::spawn(move || load_ai(sh, part, file, start)); // (turned to the output's rate away from the sound)
        }
        "ai" => {
            sh.ai_id.store(id as u32, Relaxed);
            sh.ai_voice.store((v["voice"].as_f64().unwrap_or(0.) as f32).clamp(0., 1.).to_bits(), Relaxed);
            sh.ai_on.store(v["on"].as_bool().unwrap_or(false), Relaxed);
        }
        "aiclear" => {
            sh.ai.lock().unwrap().clear();
            let _ = ai.send(ai::Job::Stop); // (and the AI made here, stopped)
            sh.ai_on.store(false, Relaxed);
            sh.ai_ver.fetch_add(1, Relaxed);
        }
        "boost" => sh.boost.store((v["g"].as_f64().unwrap_or(1.) as f32).clamp(0., 4.).to_bits(), Relaxed),
        "range" => *sh.range.lock().unwrap() = (v["min"].as_f64().unwrap_or(-92.) as f32, v["max"].as_f64().unwrap_or(-12.) as f32),
        "out" => {
            *sh.dev.lock().unwrap() = v["name"].as_str().unwrap_or("").to_string();
            sh.reopen.store(true, Relaxed);
        }
        "meta" => {
            let s = |k: &str| v[k].as_str().unwrap_or("").chars().take(500).collect::<String>();
            let _ = keys.send(smtc::Msg::Meta { title: s("title"), artist: s("artist"), album: s("album"), art: s("art") });
        }
        "quit" => return false,
        _ => {
            let _ = tx.send(json!({ "ev": "err", "msg": format!("unknown: {v}") }).to_string());
        }
    }
    true
}

// What Windows can decode here (MFTs for Opus, AAC, MP3) and whether there's an output: the app asks once (--probe)
// before it lets the engine play, and keeps Chrome's sound where it can't
#[cfg(windows)]
pub fn probe() -> String {
    use windows::Win32::Media::MediaFoundation::*;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let mf = MFStartup(0x0002_0070, 0).is_ok();
        let has = |sub: windows::core::GUID| {
            let info = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Audio, guidSubtype: sub };
            let (mut arr, mut n): (*mut Option<IMFActivate>, u32) = (std::ptr::null_mut(), 0);
            let ok = MFTEnumEx(MFT_CATEGORY_AUDIO_DECODER, MFT_ENUM_FLAG_ALL, Some(&info), None, &mut arr, &mut n).is_ok();
            if !arr.is_null() {
                for i in 0..n as usize {
                    drop(std::ptr::read(arr.add(i)));
                }
                windows::Win32::System::Com::CoTaskMemFree(Some(arr as _));
            }
            ok && n > 0
        };
        let winml = windows::AI::MachineLearning::LearningModelDevice::Create(windows::AI::MachineLearning::LearningModelDeviceKind::Cpu).is_ok(); // (Sing's AI, made here: ai.rs)
        json!({ "mf": mf, "winml": winml, "opus": mf && has(MFAudioFormat_Opus), "aac": mf && has(MFAudioFormat_AAC), "mp3": mf && has(MFAudioFormat_MP3), "out": cpal::default_host().default_output_device().is_some() }).to_string()
    }
}

// (Windows' media controls show whose music it is: the app's own ID, as the app gives it — --aumid)
#[cfg(windows)]
pub fn set_aumid(id: &str) {
    unsafe {
        let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&windows::core::HSTRING::from(id));
    }
}

impl Shared {
    fn new() -> Self {
        Shared {
            p: (0..PLAYERS).map(|_| Player { gain: AtomicU32::new(1f32.to_bits()), speed: AtomicU64::new(1f64.to_bits()), ..Default::default() }).collect(),
            rate: AtomicU32::new(0),
            eq: Mutex::new(Eq { on: false, g: [0.; 10] }),
            eq_ver: AtomicU32::new(0),
            hp: Mutex::new((0., Vec::new())),
            hp_ver: AtomicU32::new(0),
            boost: AtomicU32::new(1f32.to_bits()),
            fx: Mutex::new(FxSet { sing: 0., space: "Off".into(), cross: "Off".into(), clarity: false, lowvol: -1., night: false, level: 1. }),
            fx_ver: AtomicU32::new(0),
            ai: Mutex::new(HashMap::new()),
            ai_ver: AtomicU32::new(0),
            ai_on: AtomicBool::new(false),
            ai_id: AtomicU32::new(0),
            ai_voice: AtomicU32::new(0),
            mono: Mutex::new(Ring { s: vec![0.; dsp::FFT * 2], w: 0 }),
            range: Mutex::new((-92., -12.)),
            dev: Mutex::new(String::new()),
            reopen: AtomicBool::new(false),
            lat: AtomicU32::new(0),
            main: AtomicU32::new(0),
            shown: Mutex::new(None),
            tell: AtomicBool::new(false),
            mix: Mutex::new(None),
            mix_ver: AtomicU32::new(0),
            mood: Mutex::new(mood::Set::default()),
            mood_ver: AtomicU32::new(0),
            vari: AtomicU64::new(1f64.to_bits()),
            near: AtomicU32::new(0),
            bass: AtomicU32::new(0),
            kicks: Mutex::new(VecDeque::new()),
            t0: std::time::Instant::now(),
        }
    }
}

// The time and length Windows' media controls show: the app's own timeline when it said one ("shown": on from there as
// the music plays), else the app's own player's
fn media_time(shown: Option<(f64, f64, std::time::Instant)>, playing: bool, own: (f64, f64)) -> (f64, f64) {
    match shown {
        Some((t, d, at)) => (t + if playing { at.elapsed().as_secs_f64() } else { 0. }, d),
        None => own,
    }
}

// The engine: lines of JSON in (their end — the app gone — or quit: its end too), what happened out, a tick at a time
pub fn run(lines: mpsc::Receiver<String>, out: &mut dyn Write) {
    let sh = Arc::new(Shared::new());
    let broken = Arc::new(AtomicBool::new(false));
    let mut stream = open_out(sh.clone(), broken.clone());
    let (tx, events) = mpsc::channel::<String>();
    let keys = smtc::start(tx.clone());
    let ai = ai::start(sh.clone(), tx.clone());
    let mut dec = Vec::new();
    for i in 0..PLAYERS {
        let (t, r) = mpsc::channel();
        dec.push(t);
        let (sh, tx) = (sh.clone(), tx.clone());
        std::thread::spawn(move || decoder(i, sh, r, tx));
    }
    let seeks = dec.clone();
    let quit = Arc::new(AtomicBool::new(false));
    #[cfg(windows)]
    let felt = std::env::var_os("NETHERFLOW_SOUND_MUTE").is_none(); // (the tests: no controller shaken)
    {
        let wake = tx.clone(); // (an empty word after each command: the telling loop below, asleep while nothing plays, looks at once)
        let (sh, tx, quit, keys, ai) = (sh.clone(), tx.clone(), quit.clone(), keys.clone(), ai.clone());
        std::thread::spawn(move || {
            for line in lines {
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                if !command(&v, &sh, &dec, &tx, &keys, &ai) {
                    break;
                }
                let _ = wake.send(String::new());
            }
            // (closed: the controller stilled here and now, as quit's heard — the app's process may end before the tick)
            #[cfg(windows)]
            if felt && sh.bass.swap(0, Relaxed) != 0 {
                feel::still();
            }
            quit.store(true, Relaxed); // (the app gone, or quit: so is the engine)
            let _ = wake.send(String::new());
        });
    }
    let _ = writeln!(out, "{}", json!({ "ev": "ready", "rate": sh.rate.load(Relaxed), "out": stream.is_some(), "dev": stream.as_ref().map(|s| s.1.clone()) }));
    let _ = out.flush();
    let mut spec = dsp::Spectrum::new();
    let (mut samp, mut bytes) = (vec![0f32; dsp::FFT], vec![0u8; dsp::FFT / 2]);
    let (mut tick, mut was) = (0u64, [false; PLAYERS]);
    let mut shown = 0u8; // (Windows' media controls: what they were told)
    // Feel the bass: the controller on a tick of its own, every 3 ms (a motor's 25 ms spin-up kept whole; 50 ms while
    // it's off), told only when what it feels changes — each kick 40 ms before it's heard (feel.rs)
    #[cfg(windows)]
    let pads = felt.then(|| {
        let (sh, quit) = (sh.clone(), quit.clone());
        std::thread::spawn(move || {
            let mut pads = feel::Pads::new();
            while !quit.load(Relaxed) {
                let how = if sh.p.iter().any(|p| p.playing.load(Relaxed)) { sh.bass.load(Relaxed) } else { 0 };
                let now = sh.t0.elapsed().as_secs_f64();
                pads.tick(now, how, &mut sh.kicks.lock().unwrap());
                std::thread::sleep(Duration::from_millis(if how > 0 { 3 } else { 50 }));
            }
            pads.stop(); // (closed: the controller still)
        })
    });
    #[cfg(windows)]
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) }; // (the computer's volume asked from here)
    let mut hex = String::with_capacity(dsp::FFT);
    const HX: &[u8; 16] = b"0123456789abcdef";
    while !quit.load(Relaxed) {
        // a look every 16 ms while something plays; with nothing playing every 100 ms, or at once when told or a player
        // has something to say. `tick` counts 16 ms steps either way (due: its n-th step has just gone by)
        let before = tick;
        if sh.p.iter().any(|p| p.playing.load(Relaxed)) {
            std::thread::sleep(Duration::from_millis(16));
            tick += 1;
        } else {
            match events.recv_timeout(Duration::from_millis(100)) {
                Ok(m) if !m.is_empty() => {
                    let _ = writeln!(out, "{m}");
                }
                Ok(_) => {}
                Err(_) => tick += 6,
            }
        }
        let due = |n: u64| tick / n != before / n;
        #[cfg(windows)]
        if due(30) {
            let on = sh.fx.lock().is_ok_and(|f| f.lowvol >= 0.);
            SYS_DOWN.store(if on { sys_down() } else { 0. }.to_bits(), Relaxed);
        }
        // the output lost (a device unplugged), or another picked: opened again on it (or the default)
        // (following the default, as Chrome does: headphones plugged in or Bluetooth connected, the music moves there)
        #[cfg(windows)]
        let moved = due(60) && sh.dev.lock().unwrap().is_empty() && stream.as_ref().is_some_and(|s| cpal::default_host().default_output_device().and_then(|d| d.name().ok()).is_some_and(|n| n != s.1));
        #[cfg(not(windows))]
        let moved = false; // (ALSA's default follows the desktop's pick by itself)
        if broken.swap(false, Relaxed) || sh.reopen.swap(false, Relaxed) || moved || (stream.is_none() && due(60)) {
            drop(stream.take());
            let before = sh.rate.load(Relaxed);
            stream = open_out(sh.clone(), broken.clone());
            // (a device at another rate: what's been heard is counted at the old one — each song taken from there anew)
            let now = sh.rate.load(Relaxed);
            if before != 0 && now != before {
                for (p, d) in sh.p.iter().zip(&seeks) {
                    if let Some(t) = rerate(p, before) {
                        let _ = d.send(Cmd::Seek(t));
                    }
                }
            }
            let _ = writeln!(out, "{}", json!({ "ev": "out", "rate": sh.rate.load(Relaxed), "ok": stream.is_some(), "dev": stream.as_ref().map(|s| s.1.clone()) }));
        }
        while let Ok(m) = events.try_recv() {
            if !m.is_empty() {
                let _ = writeln!(out, "{m}");
            }
        }
        let rate = sh.rate.load(Relaxed).max(1) as f64;
        let mut any = false;
        for (i, p) in sh.p.iter().enumerate() {
            // (each word with the load it's of, n: the app passes over what's said of a song it has left)
            let n = p.load.load(Relaxed);
            let playing = p.playing.load(Relaxed);
            any |= playing;
            if p.started.swap(false, Relaxed) {
                let _ = writeln!(out, "{}", json!({ "ev": "playing", "id": i, "n": n }));
            }
            if playing != was[i] || (playing && tick % 4 == 0) {
                let t = ld(&p.base) + p.heard.load(Relaxed) as f64 / rate;
                let ahead = p.buf.lock().unwrap().len() as f64 / rate;
                let _ = writeln!(out, "{}", json!({ "ev": "t", "id": i, "t": (t * 1000.).round() / 1000., "d": ld(&p.dur), "p": playing, "w": p.waiting.load(Relaxed), "ahead": (ahead * 10.).round() / 10., "lat": (ldf(&sh.lat) * 1000.).round() / 1000., "r": ld(&p.speed) * ld(&sh.vari), "n": n }));
            }
            let e = p.ended.swap(0, Relaxed);
            if e > 0 {
                let _ = writeln!(out, "{}", json!({ "ev": "ended", "id": i, "n": e }));
            }
            was[i] = playing;
        }
        // Windows' media controls told: playing or paused at once, the time once a second — the app's own player's (a
        // song fading in under the one named there isn't its time or length)
        // Feel the bass on a phone: its own motor, a buzz for each kick as it's heard (Light: the main hits)
        #[cfg(target_os = "android")]
        {
            let how = if any { sh.bass.load(Relaxed) } else { 0 };
            let now = sh.t0.elapsed().as_secs_f64();
            let mut q = sh.kicks.lock().unwrap();
            if how == 0 {
                q.clear();
            }
            while let Some(h) = q.front().copied() {
                if h.heard - feel::LEAD > now {
                    break;
                }
                q.pop_front();
                if !h.fin && (how == 1) == h.light {
                    smtc::kick(if how == 2 { 0.7 + 0.3 * h.s } else { 0.55 + 0.25 * h.s });
                }
            }
        }
        let st = if any { 2 } else { u8::from(sh.p.iter().any(|p| p.loaded.load(Relaxed))) };
        if sh.tell.swap(false, Relaxed) || st != shown || (any && due(60)) {
            let p = &sh.p[sh.main.load(Relaxed) as usize % PLAYERS];
            let (t, d) = media_time(*sh.shown.lock().unwrap(), any, (ld(&p.base) + p.heard.load(Relaxed) as f64 / rate, ld(&p.dur)));
            let _ = keys.send(smtc::Msg::State { status: st, t, d });
            shown = st;
        }
        if any {
            sh.mono.lock().unwrap().last(&mut samp);
            let (lo, hi) = *sh.range.lock().unwrap();
            spec.run(&samp, lo, hi, &mut bytes);
            hex.clear();
            for b in &bytes {
                hex.push(HX[(b >> 4) as usize] as char);
                hex.push(HX[(b & 15) as usize] as char);
            }
            let _ = writeln!(out, "{{\"ev\":\"spec\",\"h\":\"{hex}\"}}");
        } else if due(30) {
            spec.clear();
        }
        let _ = out.flush();
    }
    #[cfg(windows)]
    if let Some(t) = pads {
        let _ = t.join();
    }
}

#[cfg(test)]
mod tests {
    // 200 s into a song at 48 kHz is 200 s at 44.1 kHz too
    #[test]
    fn the_place_holds_when_the_rate_changes() {
        let sh = Shared::new();
        let p = &sh.p[0];
        p.loaded.store(true, Relaxed);
        st(&p.dur, 300.);
        st(&p.base, 10.);
        p.heard.store(190 * 48000, Relaxed);
        assert_eq!(rerate(p, 48000), Some(200.));
        assert_eq!(ld(&p.base) + p.heard.load(Relaxed) as f64 / 44100., 200.);
    }

    use super::*;

    const TUNE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../pc/tests/tune.mp3"); // (the stand-in's 100 s tune, an MP3)

    // the engine's command thread, as run() has it, without the output or the media keys
    struct Rig {
        sh: Arc<Shared>,
        dec: Vec<mpsc::Sender<Cmd>>,
        rx: Vec<Option<mpsc::Receiver<Cmd>>>,
        tx: mpsc::Sender<String>,
        ev: mpsc::Receiver<String>,
        keys: mpsc::Sender<smtc::Msg>,
        ai: mpsc::Sender<ai::Job>,
    }

    impl Rig {
        fn new() -> Self {
            let sh = Arc::new(Shared::new());
            sh.rate.store(48000, Relaxed);
            let (mut dec, mut rx) = (Vec::new(), Vec::new());
            for _ in 0..PLAYERS {
                let (t, r) = mpsc::channel();
                dec.push(t);
                rx.push(Some(r));
            }
            let (tx, ev) = mpsc::channel();
            Rig { sh, dec, rx, tx, ev, keys: mpsc::channel().0, ai: mpsc::channel().0 }
        }
        fn say(&self, v: Value) {
            command(&v, &self.sh, &self.dec, &self.tx, &self.keys, &self.ai);
        }
        // player 0's decoder started (what was said to it before waits in its channel, as when it's busy)
        fn decode(&mut self) {
            let (sh, rx, tx) = (self.sh.clone(), self.rx[0].take().unwrap(), self.tx.clone());
            std::thread::spawn(move || decoder(0, sh, rx, tx));
        }
        fn until(&self, what: &str, ok: impl Fn(&Player) -> bool) {
            let end = std::time::Instant::now() + Duration::from_secs(10);
            while !ok(&self.sh.p[0]) {
                assert!(std::time::Instant::now() < end, "{what}: not in 10 s");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    // Smooth mix: the incoming begun on the frame the outgoing reaches the mix's start; the outgoing's bass held till the
    // swap, the incoming's let in at it, the rest crossed equal power; let go: the outgoing whole again
    #[test]
    fn a_mix_begins_on_its_frame_and_swaps_the_bass() {
        let r = Rig::new();
        for id in 0..2 {
            r.say(json!({ "op": "src", "id": id, "url": TUNE, "at": 0 }));
        }
        r.say(json!({ "op": "play", "id": 0 }));
        let (a, b) = (&r.sh.p[0], &r.sh.p[1]);
        // (the outgoing all bass — a steady level; the incoming all top — the highest note there is)
        a.buf.lock().unwrap().extend(std::iter::repeat_n([0.5f32; 2], 480000));
        b.buf.lock().unwrap().extend((0..480000).map(|j| [if j % 2 == 0 { 0.3f32 } else { -0.3 }; 2]));
        let mut out = graph(r.sh.clone(), 48000, 2);
        let mut buf = vec![0f32; 960];
        out(&mut buf);
        r.say(json!({ "op": "mix", "id": 1, "out": 0, "at": 0.0151, "len": 2.0, "xs": 0.5, "w": 0.05 }));
        let mut parts = |n: usize| {
            (0..n).map(|_| out(&mut buf)).count();
            ((buf[956] + buf[958]) / 2., (buf[956] - buf[958]).abs() / 2.) // (the bass, and the top's level)
        };
        parts(1);
        assert_eq!(b.heard.load(Relaxed), 480 - 245, "begun on its frame");
        let (lo, hi) = parts(49);
        assert!((lo - 0.5).abs() < 0.01 && (hi - 0.3 * (0.25f32 * std::f32::consts::FRAC_PI_2).sin()).abs() < 0.01, "a quarter in: {lo} {hi}");
        let (lo, hi) = parts(100);
        assert!(lo.abs() < 0.01 && (hi - 0.3 * (0.75f32 * std::f32::consts::FRAC_PI_2).sin()).abs() < 0.01, "past the swap: {lo} {hi}");
        let (lo, hi) = parts(60);
        assert!(lo.abs() < 0.01 && (hi - 0.3).abs() < 0.005, "its end: {lo} {hi}");
        r.say(json!({ "op": "unmix" }));
        let (lo, hi) = parts(40);
        assert!((lo - 0.5).abs() < 0.01 && (hi - 0.3).abs() < 0.005, "let go: {lo} {hi}");
    }

    // pause pressed: the sound fades out, then stands where pause was pressed (what faded out given back); play pressed:
    // it fades in from there; play pressed mid-fade turns it round from where it had got to
    #[test]
    fn pause_and_play_fade() {
        let r = Rig::new();
        let p = &r.sh.p[0];
        r.say(json!({ "op": "vol", "id": 0, "v": 1 }));
        r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
        r.say(json!({ "op": "play", "id": 0 }));
        p.buf.lock().unwrap().extend(std::iter::repeat_n([0.5f32; 2], 96000));
        let mut out = graph(r.sh.clone(), 48000, 2);
        let mut buf = vec![0f32; 960];
        let mut run = |n: usize| (0..n).map(|_| { out(&mut buf); buf[958] }).collect::<Vec<f32>>();
        // (all heard one buffer late: the master's 10 ms delay, 480 frames, the size of a buffer here)
        let full = run(3);
        assert!((full[2] - 0.5).abs() < 1e-3, "full: {full:?}");
        r.say(json!({ "op": "pause", "id": 0, "fade": true }));
        let down = run(92);
        assert!(down[6] < 0.5 && down[6] > down[60] && down[60] > 0. && down[80] > 0., "fading out: {down:?}");
        assert!(!p.playing.load(Relaxed) && down[91] == 0., "paused at its end");
        assert_eq!((p.heard.load(Relaxed), p.buf.lock().unwrap().len()), (1440, 96000 - 1440), "where pause was pressed");
        r.say(json!({ "op": "play", "id": 0, "fade": true }));
        let up = run(122);
        assert!(up[1] < 0.01 && up[21] > up[1] && up[61] > up[21] && up[119] < 0.5 && (up[121] - 0.5).abs() < 1e-3, "fading in: {up:?}");
        r.say(json!({ "op": "pause", "id": 0, "fade": true }));
        let mid = run(11)[10];
        r.say(json!({ "op": "play", "id": 0, "fade": true }));
        let back = run(3);
        assert!(back[1] > mid * 0.8 && back[2] > back[1], "turned round, no dip: {mid} {back:?}");
    }

    // the fades, frame by frame: never a step (on the loudest steady sound, the change from one frame to the next stays
    // tiny, out and in, and turned round mid-way either way); a pause mid fade-in carries on down from its level; the top
    // softened while it's faded (the highest note quieter than a steady one), and once whole, the sound bit for bit
    #[test]
    fn pause_and_play_fade_smooth_and_soft() {
        for nyq in [false, true] {
            let r = Rig::new();
            let p = &r.sh.p[0];
            r.say(json!({ "op": "vol", "id": 0, "v": 1 }));
            r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
            r.say(json!({ "op": "play", "id": 0 }));
            let x = |j: usize| if nyq && j % 2 == 1 { -0.5f32 } else { 0.5 };
            p.buf.lock().unwrap().extend((0..480000).map(|j| [x(j); 2]));
            let mut out = graph(r.sh.clone(), 48000, 2);
            let mut buf = vec![0f32; 960];
            let mut heard = Vec::new();
            let mut run = |n: usize, heard: &mut Vec<f32>| {
                for _ in 0..n {
                    out(&mut buf);
                    heard.extend(buf.iter().step_by(2));
                }
                heard[heard.len() - 1]
            };
            let whole = run(3, &mut heard);
            let say = |op: &str| r.say(json!({ "op": op, "id": 0, "fade": true }));
            say("pause");
            run(20, &mut heard);
            say("play"); // (turned round mid fade-out)
            run(70, &mut heard);
            let back = run(2, &mut heard);
            assert_eq!(back, whole, "whole again: the sound itself, bit for bit (nyq {nyq})");
            say("pause");
            run(95, &mut heard);
            say("play");
            let lvl = run(60, &mut heard).abs();
            say("pause"); // (mid fade-in; heard a buffer late, so the turn is a buffer on)
            let (top, next) = (run(1, &mut heard).abs(), run(1, &mut heard).abs());
            assert!(top > lvl && next < top && next > top - 0.03, "carries on down from its level: {top} {next} (nyq {nyq})");
            if nyq {
                // (half way in, a steady sound is at 0.16 — see below; the highest note well under it)
                assert!(lvl < 0.1, "its top softened: {lvl}");
            } else {
                assert!(lvl > 0.13, "a steady sound at its level: {lvl}");
                // (from the fades on: the song's own start, before them, has no fade asked for)
                let step = heard[3 * 480..].windows(2).enumerate().map(|(j, w)| ((w[1] - w[0]).abs(), j)).fold((0f32, 0), |m, x| if x.0 > m.0 { x } else { m });
                assert!(step.0 < 2e-4, "never a step: {step:?}");
            }
        }
    }

    // the fades by the numbers, on a song-like sound (a low note and a high one), at 100% and at 200% (the master holding
    // a loud song down): each 10 ms, its loudness to the ear (the level to the 0.6th power) never moves by more than a
    // little, and half way out it's about half as loud — not a cliff, not a long flat end; its brightness (the share of
    // the sound in its sample-to-sample changes: the high note's) falls every 100 ms of the fade out and rises every 100
    // ms of the fade in; never a sample-to-sample jump bigger than the music's own, silent at both ends; play pressed
    // mid fade-out turns round from its level, no dip; whole again, the sound as it was
    #[test]
    fn pause_and_play_fades_by_the_numbers() {
        let mut curves: Vec<Vec<f64>> = Vec::new();
        for boost in [1f32, 2.] {
            let r = Rig::new();
            let p = &r.sh.p[0];
            r.say(json!({ "op": "vol", "id": 0, "v": 1 }));
            r.say(json!({ "op": "boost", "g": boost }));
            r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
            r.say(json!({ "op": "play", "id": 0 }));
            // (200 Hz and 6 kHz: whole cycles in each 10 ms, so a steady sound's measures are the same every 10 ms)
            let x = |j: usize| 0.2 * boost * ((j as f32 * std::f32::consts::TAU * 200. / 48000.).sin() + (j as f32 * std::f32::consts::TAU / 8.).sin());
            p.buf.lock().unwrap().extend((0..480000).map(|j| [x(j); 2]));
            let mut out = graph(r.sh.clone(), 48000, 2);
            let mut buf = vec![0f32; 960];
            let mut heard: Vec<f32> = Vec::new();
            let mut run = |n: usize, heard: &mut Vec<f32>| {
                for _ in 0..n {
                    out(&mut buf);
                    heard.extend(buf.iter().step_by(2));
                }
            };
            let say = |op: &str| r.say(json!({ "op": op, "id": 0, "fade": true }));
            run(50, &mut heard);
            say("pause"); // (heard a buffer late: the fade out is the 10 ms parts 51 to 140)
            run(95, &mut heard);
            assert!(!p.playing.load(Relaxed), "paused (boost {boost})");
            say("play"); // (the fade in: 146 to 265)
            run(125, &mut heard);
            say("pause"); // (from 271; turned round 40 parts in, at 311)
            run(40, &mut heard);
            say("play");
            run(130, &mut heard);
            let part = |k: usize| &heard[k * 480..(k + 1) * 480];
            let rms = |k: usize| (part(k).iter().map(|&v| v as f64 * v as f64).sum::<f64>() / 480.).sqrt();
            let bright = |k: usize| part(k).windows(2).map(|w| (w[1] - w[0]) as f64).map(|d| d * d).sum::<f64>() / part(k).iter().map(|&v| v as f64 * v as f64).sum::<f64>();
            let (full, full_b) = (rms(45), bright(45));
            let loud = |k: usize| (rms(k) / full).powf(0.6);
            let parts = heard.len() / 480;
            let step = (40..parts - 1).map(|k| ((loud(k + 1) - loud(k)).abs(), k)).fold((0., 0), |m, x| if x.0 > m.0 { x } else { m });
            assert!(step.0 < 0.035, "its loudness never steps: {step:?} (boost {boost})");
            let mid = loud(96);
            assert!(mid > 0.3 && mid < 0.6, "half way out, about half as loud: {mid} (boost {boost})");
            let win = |k: usize| (k..k + 10).map(bright).sum::<f64>();
            // (down to about -70 dB: below that only the low note is left, and the fade's own shape is all that changes)
            for k in (51..121).step_by(10) {
                assert!(win(k + 10) < win(k), "darker every 100 ms out: {k} {} {} (boost {boost})", win(k), win(k + 10));
            }
            for k in (166..256).step_by(10) {
                assert!(win(k + 10) > win(k), "brighter every 100 ms in: {k} {} {} (boost {boost})", win(k), win(k + 10));
            }
            assert!(bright(120) < full_b * 0.5 && bright(160) < full_b * 0.5, "its top rolled off as it's faded (boost {boost})");
            let jump = |a: usize, b: usize| heard[a * 480..b * 480].windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
            let own = jump(10, 50);
            // (within 2 %: softened, the high note lags the low a little, meeting it at other points of its swing)
            assert!(jump(50, parts) <= own * 1.02, "never a jump bigger than the music's own: {} {own} (boost {boost})", jump(50, parts));
            assert!(jump(140, 141) < own * 1e-3 && jump(146, 147) < own * 1e-3 && rms(142) == 0., "silent at both ends (boost {boost})");
            assert!((loud(311) - loud(310)).abs() < 0.02 && loud(311) > 0.3 && loud(316) > loud(311), "turned round from its level: {} {} {} (boost {boost})", loud(310), loud(311), loud(316));
            assert!((rms(parts - 1) / full - 1.).abs() < 1e-3 && (bright(parts - 1) / full_b - 1.).abs() < 1e-3, "whole again (boost {boost})");
            curves.push((50..parts).map(loud).collect());
        }
        // (at 200%, the master holding the song down: its hold kept through the fade — let go, the fade's first half was
        // flattened under it — so the fade is heard just as at 100%)
        let most = curves[0].iter().zip(&curves[1]).fold(0f64, |m, (a, b)| m.max((a - b).abs()));
        assert!(most < 0.02, "the same fade at 200%: {most}");
    }

    // a pause mid Smooth mix (as radio.rs's: the mix let go, both songs paused with a fade): both fade out together —
    // never a step — and both stand paused at the end
    #[test]
    fn a_pause_mid_mix_fades_both() {
        let r = Rig::new();
        for id in 0..2 {
            r.say(json!({ "op": "vol", "id": id, "v": 1 }));
            r.say(json!({ "op": "src", "id": id, "url": TUNE, "at": 0 }));
        }
        r.say(json!({ "op": "play", "id": 0 }));
        let (a, b) = (&r.sh.p[0], &r.sh.p[1]);
        a.buf.lock().unwrap().extend(std::iter::repeat_n([0.4f32; 2], 480000));
        b.buf.lock().unwrap().extend(std::iter::repeat_n([0.4f32; 2], 480000));
        let mut out = graph(r.sh.clone(), 48000, 2);
        let mut buf = vec![0f32; 960];
        let mut heard: Vec<f32> = Vec::new();
        let mut run = |n: usize, heard: &mut Vec<f32>| {
            for _ in 0..n {
                out(&mut buf);
                heard.extend(buf.iter().step_by(2));
            }
        };
        run(2, &mut heard);
        r.say(json!({ "op": "mix", "id": 1, "out": 0, "at": -1, "len": 2.0, "xs": 0.5, "w": 0.05 }));
        run(70, &mut heard);
        assert!(a.playing.load(Relaxed) && b.playing.load(Relaxed), "both heard, mid mix");
        let before = heard.len();
        r.say(json!({ "op": "unmix" }));
        for id in 0..2 {
            r.say(json!({ "op": "pause", "id": id, "fade": true }));
        }
        run(95, &mut heard);
        let fade = &heard[before..];
        assert!(fade[480 * 45] > fade[480 * 80] && fade[480 * 80] > 0., "fading: {} {}", fade[480 * 45], fade[480 * 80]);
        let rms: Vec<f32> = fade.chunks(480).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
        assert!(rms.windows(2).all(|w| w[1] <= w[0] + 1e-6), "never louder after the pause: {:?}", &rms[..30]);
        let step = heard[before - 480..].windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
        assert!(step < 1e-3 && heard[heard.len() - 1] == 0., "never a step, silent at the end: {step}");
        assert!(!a.playing.load(Relaxed) && !b.playing.load(Relaxed), "both paused");
    }

    // a seek in a fade: in a fade-in, the sound from before it fades in with it (it blipped in whole); in a pause's fade
    // out, the fade carries on over the sound from the seek and pauses there (it was cut dead: a click) — never a step
    #[test]
    fn a_seek_in_a_fade_never_steps() {
        for pausing in [false, true] {
            let r = Rig::new();
            let p = &r.sh.p[0];
            r.say(json!({ "op": "vol", "id": 0, "v": 1 }));
            r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
            r.say(json!({ "op": "play", "id": 0, "fade": !pausing }));
            p.buf.lock().unwrap().extend((0..480000).map(|_| [0.5f32; 2]));
            let mut out = graph(r.sh.clone(), 48000, 2);
            let mut buf = vec![0f32; 960];
            let mut heard = Vec::new();
            let mut run = |n: usize, heard: &mut Vec<f32>| {
                for _ in 0..n {
                    out(&mut buf);
                    heard.extend(buf.iter().step_by(2));
                }
            };
            run(5, &mut heard);
            if pausing {
                r.say(json!({ "op": "pause", "id": 0, "fade": true }));
                run(10, &mut heard);
            }
            let before = heard[heard.len() - 1];
            r.say(json!({ "op": "seek", "id": 0, "t": 50 }));
            p.buf.lock().unwrap().extend((0..480000).map(|_| [0.5f32; 2])); // (as its decoder would, from the seek)
            run(4, &mut heard);
            let most = heard[heard.len() - 4 * 480..].iter().fold(0f32, |m, &x| m.max(x));
            assert!(most < before * 1.5 + 0.05, "no blip of the sound before it: {most} after {before} (pausing {pausing})");
            run(90, &mut heard);
            // (from the fades on: the song's own start, before them, has its own short ramp)
            let step = heard[5 * 480..].windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
            assert!(step < 1e-3, "never a step: {step} (pausing {pausing})");
            if pausing {
                assert!(!p.playing.load(Relaxed) && heard[heard.len() - 1] == 0., "paused");
                assert_eq!(p.heard.load(Relaxed), 0, "paused at the seek");
            }
        }
    }

    // Repeat one, and Play pressed at a song's end: sought to its start and played — it plays, not "ended" again at
    // the output's next call (the seek's reset came later, on the decoder's thread)
    #[test]
    fn a_song_sought_back_from_its_end_plays_again() {
        let r = Rig::new();
        let p = &r.sh.p[0];
        r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
        r.say(json!({ "op": "play", "id": 0 }));
        p.done.store(true, Relaxed); // (decoded to its end, all of it heard)
        let mut out = graph(r.sh.clone(), 48000, 2);
        let mut buf = vec![0f32; 960];
        out(&mut buf);
        assert_eq!((p.ended.swap(0, Relaxed), p.playing.load(Relaxed)), (1, false), "its end, once");
        r.say(json!({ "op": "seek", "id": 0, "t": 0 }));
        r.say(json!({ "op": "play", "id": 0 }));
        out(&mut buf);
        assert_eq!((p.ended.load(Relaxed), p.playing.load(Relaxed), p.waiting.load(Relaxed)), (0, true, true), "playing again, its frames awaited");
    }

    // an album's next track, Autoplay's pick: readied in the other player and begun by the output itself the moment the
    // song ends — no gap while the app hears of the end; once (its link gone with it); never one that's been stopped
    #[test]
    fn the_song_readied_to_follow_begins_as_the_other_ends() {
        let r = Rig::new();
        let (a, b) = (&r.sh.p[0], &r.sh.p[1]);
        let mut out = graph(r.sh.clone(), 48000, 2);
        for stopped in [false, true] {
            r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
            r.say(json!({ "op": "play", "id": 0 }));
            r.say(json!({ "op": "src", "id": 1, "url": TUNE, "at": 0 }));
            r.say(json!({ "op": "then", "id": 0, "to": 1 }));
            if stopped {
                r.say(json!({ "op": "stop", "id": 1 }));
            }
            a.done.store(true, Relaxed);
            out(&mut vec![0f32; 960]);
            assert_eq!((a.ended.swap(0, Relaxed) > 0, b.playing.load(Relaxed), a.then.load(Relaxed)), (true, !stopped, 0), "stopped first: {stopped}");
            r.say(json!({ "op": "stop", "id": 1 }));
        }
    }

    // a seek while the song is heard: what was about to be heard fades out and the sound from there fades in — never a
    // jump (a click) from one frame to the next; the same with the sound from there late (its part still on its way)
    #[test]
    fn a_seek_heard_never_clicks() {
        for late in [false, true] {
            let r = Rig::new();
            let p = &r.sh.p[0];
            r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
            r.say(json!({ "op": "play", "id": 0 }));
            let mut out = graph(r.sh.clone(), 48000, 2);
            p.buf.lock().unwrap().extend(std::iter::repeat_n([0.5f32, 0.5], 48000));
            let (mut heard, mut buf) = (Vec::new(), vec![0f32; 960]);
            for step in 0..30 {
                if step == 3 {
                    r.say(json!({ "op": "seek", "id": 0, "t": 50 }));
                }
                if step == if late { 12 } else { 3 } {
                    p.buf.lock().unwrap().extend(std::iter::repeat_n([-0.5f32, -0.5], 48000));
                }
                out(&mut buf);
                heard.extend(buf.iter().step_by(2).copied());
            }
            let jump = heard.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
            assert!(jump < 0.01, "late {late}: a jump of {jump}");
            assert_eq!((heard[1439], heard.last()), (0.5, Some(&-0.5)), "late {late}: each at its own level, before and after");
        }
    }

    // a song left before it opened (another pressed meanwhile) is never opened: no error of its said for the next
    // one, which plays — its words carry its own load number
    #[test]
    fn a_song_left_says_nothing_into_the_next() {
        let mut r = Rig::new();
        r.say(json!({ "op": "src", "id": 0, "url": "C:/no/such/song.mp3", "at": 0 }));
        r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
        r.say(json!({ "op": "play", "id": 0 }));
        r.decode();
        r.until("its frames", |p| !p.buf.lock().unwrap().is_empty());
        std::thread::sleep(Duration::from_millis(200));
        let said: Vec<Value> = r.ev.try_iter().filter_map(|l| serde_json::from_str(&l).ok()).collect();
        assert!(said.iter().all(|v| v["ev"] != "err"), "{said:?}");
        assert!(said.iter().any(|v| v["ev"] == "meta" && v["n"] == 2), "{said:?}");
    }

    // the timeline dragged: the seeks that waited while the decoder was busy, made once — the last one's place
    #[test]
    fn only_the_last_of_the_seeks_waiting_is_made() {
        let mut r = Rig::new();
        let sh = r.sh.clone();
        let p = &sh.p[0];
        r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
        for t in [10, 20, 30, 40] {
            r.say(json!({ "op": "seek", "id": 0, "t": t }));
        }
        let g = p.gen.load(Relaxed); // (each command's own reset)
        r.decode();
        r.until("its frames from 40 s", |p| ld(&p.base) == 40. && !p.buf.lock().unwrap().is_empty());
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(p.gen.load(Relaxed) - g, 2, "the load's reset and one seek's, not four");
    }

    // a load waiting wins over the seeks before it: none of them made on the song it leaves
    #[test]
    fn a_load_waiting_wins_over_the_seeks_before_it() {
        let mut r = Rig::new();
        let sh = r.sh.clone();
        let p = &sh.p[0];
        r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
        r.dec[0].send(Cmd::Seek(50.)).unwrap(); // (its own: without the seek command's reset)
        r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 5 }));
        let g = p.gen.load(Relaxed);
        r.decode();
        r.until("the new load's frames, from 5 s", |p| ld(&p.base) == 5. && !p.buf.lock().unwrap().is_empty());
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(p.gen.load(Relaxed) - g, 1, "the new load's reset alone");
    }

    // Sing's AI with Dream mode on (the song read slower): the AI's version still heard in its place — here silence
    // for a steady level
    #[test]
    fn the_ai_version_is_heard_at_a_dream_speed() {
        let r = Rig::new();
        let p = &r.sh.p[0];
        r.say(json!({ "op": "vol", "id": 0, "v": 1 }));
        r.say(json!({ "op": "src", "id": 0, "url": TUNE, "at": 0 }));
        r.say(json!({ "op": "play", "id": 0 }));
        p.buf.lock().unwrap().extend(std::iter::repeat_n([0.5f32; 2], 96000));
        r.sh.ai.lock().unwrap().insert(0, Arc::new(AiPart { start: 0., acc: vec![[0; 2]; 480000], voice: vec![0; 480000] }));
        r.sh.ai_ver.fetch_add(1, Relaxed);
        r.say(json!({ "op": "ai", "id": 0, "on": true, "voice": 0 }));
        r.say(json!({ "op": "mood", "dream": "Dream", "drift": 0, "profile": "Off" }));
        let mut out = graph(r.sh.clone(), 48000, 2);
        let mut buf = vec![0f32; 960];
        for _ in 0..50 {
            out(&mut buf);
        }
        assert!(ld(&r.sh.vari) < 1. && buf.iter().all(|x| x.abs() < 0.01), "{}", buf[0]);
    }
}
