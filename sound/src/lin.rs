// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The sound engine on Linux: what Windows does for it there (main.rs's mf, cpal; smtc.rs), done here. Songs read — the
// app's own addresses (plain HTTP: anything from outside comes through the app's server, /api/media) or a file — and
// decoded by Symphonia (WebM, MP4, Ogg, MP3, FLAC, WAV; AAC, Vorbis…), Opus by the system's own libopus; played through
// ALSA (on a desktop, PipeWire's or PulseAudio's default output); the desktop's media controls and media keys over MPRIS
// (D-Bus). The system's libraries are opened when the engine starts, not linked: one missing, the app keeps Chrome's
// sound (--probe), or (D-Bus) there are just no media controls.
// On Android (android.rs: the engine inside the app), the same, but Opus by Android's own MediaCodec (an app can't open
// the system's libopus), played through AAudio; the phone's media controls are the app's own (its PlaybackService).
use crate::{dsp::Resampler, http::Http, Shared};
use serde_json::json;
#[allow(unused_imports)]
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CStr, CString};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
#[allow(unused_imports)]
use std::sync::{mpsc, Arc};
#[allow(unused_imports)]
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_MP3, CODEC_TYPE_NULL, CODEC_TYPE_OPUS};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream, ReadBytes, SeekBuffered};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

// a system library's functions, opened once (None: it isn't there, or is too old)
macro_rules! api {
    ($name:ident, $so:literal, { $($f:ident: fn($($a:ty),*) $(-> $r:ty)?;)* }) => {
        #[allow(non_snake_case)]
        struct $name { $($f: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
        impl $name {
            fn get() -> Option<&'static Self> {
                static L: std::sync::OnceLock<Option<$name>> = std::sync::OnceLock::new();
                L.get_or_init(|| unsafe {
                    let lib: &'static libloading::Library = Box::leak(Box::new(libloading::Library::new($so).ok()?));
                    Some($name { $($f: *lib.get::<unsafe extern "C" fn($($a),*) $(-> $r)?>(concat!(stringify!($f), "\0").as_bytes()).ok()?,)* })
                })
                .as_ref()
            }
        }
    };
}

#[cfg(target_os = "linux")]
api!(Alsa, "libasound.so.2", {
    snd_pcm_open: fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
    snd_pcm_set_params: fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
    snd_pcm_get_params: fn(*mut c_void, *mut c_ulong, *mut c_ulong) -> c_int;
    snd_pcm_writei: fn(*mut c_void, *const c_void, c_ulong) -> c_long;
    snd_pcm_readi: fn(*mut c_void, *mut c_void, c_ulong) -> c_long;
    snd_pcm_start: fn(*mut c_void) -> c_int;
    snd_pcm_recover: fn(*mut c_void, c_int, c_int) -> c_int;
    snd_pcm_delay: fn(*mut c_void, *mut c_long) -> c_int;
    snd_pcm_close: fn(*mut c_void) -> c_int;
});

#[cfg(target_os = "linux")]
api!(Opus, "libopus.so.0", {
    opus_decoder_create: fn(i32, c_int, *mut c_int) -> *mut c_void;
    opus_decode_float: fn(*mut c_void, *const u8, i32, *mut f32, c_int, c_int) -> c_int;
    opus_decoder_destroy: fn(*mut c_void);
});

// What this system can play: the app asks once (--probe), and keeps Chrome's sound where it can't
#[cfg(target_os = "linux")]
pub fn probe() -> String {
    json!({ "dec": "symphonia", "opus": Opus::get().is_some(), "aac": true, "mp3": true, "winml": false, "ort": crate::ai::available(), "out": Alsa::get().is_some() }).to_string()
}

// ---- the output ----

#[cfg(target_os = "linux")]
const RATE: u32 = 48000;

// the output's writer: stopped, and the device closed, when this goes (another output picked, or the device lost); a
// phone's let stand still, kept open, and run again (lib.rs's Rest, and brisk)
#[derive(Default)]
struct Word {
    quit: AtomicBool,
    rest: AtomicBool,
}
pub struct Out(Arc<Word>, Option<std::thread::JoinHandle<()>>);
impl Out {
    pub fn pause(&self) -> Result<(), ()> {
        self.0.rest.store(true, Relaxed);
        Ok(())
    }
    pub fn play(&self) -> Result<(), ()> {
        self.0.rest.store(false, Relaxed);
        let t = self.1.as_ref().filter(|t| !t.is_finished()).ok_or(())?;
        t.thread().unpark();
        Ok(())
    }
    // told to end, and not waited for: a phone's that stands still may never come back from where it is (lib.rs: Pulse)
    #[cfg(target_os = "android")]
    pub fn leave(&mut self) {
        self.0.quit.store(true, Relaxed);
        if let Some(t) = self.1.take() {
            t.thread().unpark();
        }
    }
}
impl Drop for Out {
    fn drop(&mut self) {
        self.0.quit.store(true, Relaxed);
        if let Some(t) = self.1.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}
#[cfg(target_os = "android")]
impl Word {
    // the writer at rest: till it's to run again, or to end
    fn park(&self) {
        while self.rest.load(Relaxed) && !self.quit.load(Relaxed) {
            std::thread::park();
        }
    }
}
struct Pcm(*mut c_void);
unsafe impl Send for Pcm {}

/// ALSA's default microphone (on a desktop PipeWire's or PulseAudio's: the one picked in the desktop's own settings), for
/// voice control: 16 kHz, one channel. (NETHERFLOW_ALSA_MIC: the tests' own)
#[cfg(target_os = "linux")]
pub struct Mic(Pcm, &'static Alsa);
#[cfg(target_os = "linux")]
impl Mic {
    pub fn open() -> Option<Self> {
        let a = Alsa::get()?;
        let name = CString::new(std::env::var("NETHERFLOW_ALSA_MIC").unwrap_or_else(|_| "default".into())).ok()?;
        let mut pcm = std::ptr::null_mut();
        if unsafe { (a.snd_pcm_open)(&mut pcm, name.as_ptr(), 1, 1) } < 0 {
            return None; // (capture; never waiting for it)
        }
        let m = Mic(Pcm(pcm), a);
        // (S16_LE, interleaved, half a second's room; a capture is started by hand)
        unsafe { (a.snd_pcm_set_params)(pcm, 2, 3, 1, 16000, 1, 500_000) >= 0 && (a.snd_pcm_start)(pcm) >= 0 }.then_some(m)
    }
    /// What it has heard since the last time. None: it's gone.
    pub fn read(&mut self, out: &mut Vec<f32>) -> Option<()> {
        let mut b = [0i16; 1600];
        loop {
            let n = unsafe { (self.1.snd_pcm_readi)((self.0).0, b.as_mut_ptr().cast(), b.len() as c_ulong) };
            if n > 0 {
                out.extend(b[..n as usize].iter().map(|&s| s as f32 / 32768.));
            } else if n == 0 || n == -11 {
                return Some(()); // (EAGAIN: nothing more yet)
            } else {
                // (fallen behind: carried on from now)
                return unsafe { (self.1.snd_pcm_recover)((self.0).0, n as c_int, 1) >= 0 && (self.1.snd_pcm_start)((self.0).0) >= 0 }.then_some(());
            }
        }
    }
}
#[cfg(target_os = "linux")]
impl Drop for Mic {
    fn drop(&mut self) {
        unsafe { (self.1.snd_pcm_close)((self.0).0) };
    }
}

// ALSA's default output (on a desktop, PipeWire's or PulseAudio's: the speakers picked in the desktop's own settings —
// the page's picks are Chrome's names for them, which ALSA doesn't know), or NETHERFLOW_ALSA_DEVICE's; floats, else
// 16-bit; ~60 ms buffered, written a period at a time from the page's sound graph
#[cfg(target_os = "linux")]
pub fn open_out(sh: Arc<Shared>, broken: Arc<AtomicBool>) -> Option<(Out, String)> {
    let a = Alsa::get()?;
    let dev = std::env::var("NETHERFLOW_ALSA_DEVICE").unwrap_or_else(|_| "default".into());
    let name = CString::new(dev.clone()).ok()?;
    let mut pcm = std::ptr::null_mut();
    let (float, period) = unsafe {
        if (a.snd_pcm_open)(&mut pcm, name.as_ptr(), 0, 0) < 0 {
            return None; // (playback, blocking)
        }
        let float = (a.snd_pcm_set_params)(pcm, 14, 3, 2, RATE, 1, 60_000) >= 0; // (FLOAT_LE, interleaved, stereo)
        if !float && (a.snd_pcm_set_params)(pcm, 2, 3, 2, RATE, 1, 60_000) < 0 {
            (a.snd_pcm_close)(pcm); // (S16_LE neither)
            return None;
        }
        let (mut size, mut period) = (0, 0);
        (a.snd_pcm_get_params)(pcm, &mut size, &mut period);
        (float, (period as usize).clamp(64, 8192))
    };
    let pcm = Pcm(pcm);
    let mut run = crate::graph(sh.clone(), RATE, 2);
    let word = Arc::new(Word::default());
    let told = word.clone();
    let null = dev == "null"; // (the tests' device takes everything at once: paced here as a real one would be)
    let th = std::thread::spawn(move || {
        let pcm = pcm;
        let (mut buf, mut s16) = (vec![0f32; period * 2], vec![0i16; if float { 0 } else { period * 2 }]);
        while !told.quit.load(Relaxed) {
            run(&mut buf);
            if !float {
                for (o, x) in s16.iter_mut().zip(&buf) {
                    *o = (x.clamp(-1., 1.) * 32767.) as i16;
                }
            }
            let mut done = 0;
            while done < period {
                let p: *const c_void = if float { buf[done * 2..].as_ptr().cast() } else { s16[done * 2..].as_ptr().cast() };
                let r = unsafe { (a.snd_pcm_writei)(pcm.0, p, (period - done) as c_ulong) };
                if r >= 0 {
                    done += r as usize;
                } else if unsafe { (a.snd_pcm_recover)(pcm.0, r as c_int, 1) } < 0 {
                    broken.store(true, Relaxed); // (an underrun's recovered from; anything else: the output's gone)
                    unsafe { (a.snd_pcm_close)(pcm.0) };
                    return;
                }
            }
            let mut d: c_long = 0;
            if unsafe { (a.snd_pcm_delay)(pcm.0, &mut d) } == 0 {
                sh.lat.store((d.max(0) as f32 / RATE as f32).min(2.).to_bits(), Relaxed);
            }
            if null {
                std::thread::sleep(Duration::from_secs_f64(period as f64 / RATE as f64));
            }
        }
        unsafe { (a.snd_pcm_close)(pcm.0) };
    });
    Some((Out(word, Some(th)), dev))
}

#[cfg(target_os = "android")]
api!(AAudio, "libaaudio.so", {
    AAudio_createStreamBuilder: fn(*mut *mut c_void) -> i32;
    AAudioStreamBuilder_setFormat: fn(*mut c_void, i32);
    AAudioStreamBuilder_setChannelCount: fn(*mut c_void, i32);
    AAudioStreamBuilder_setPerformanceMode: fn(*mut c_void, i32);
    AAudioStreamBuilder_openStream: fn(*mut c_void, *mut *mut c_void) -> i32;
    AAudioStreamBuilder_delete: fn(*mut c_void) -> i32;
    AAudioStream_requestStart: fn(*mut c_void) -> i32;
    AAudioStream_requestStop: fn(*mut c_void) -> i32;
    AAudioStream_requestPause: fn(*mut c_void) -> i32;
    AAudioStream_requestFlush: fn(*mut c_void) -> i32;
    AAudioStream_waitForStateChange: fn(*mut c_void, i32, *mut i32, i64) -> i32;
    AAudioStream_close: fn(*mut c_void) -> i32;
    AAudioStream_write: fn(*mut c_void, *const c_void, i32, i64) -> i32;
    AAudioStream_getSampleRate: fn(*mut c_void) -> i32;
    AAudioStream_getFramesPerBurst: fn(*mut c_void) -> i32;
    AAudioStream_getFramesWritten: fn(*mut c_void) -> i64;
    AAudioStream_getFramesRead: fn(*mut c_void) -> i64;
});

// (Android 9 on: what it's for, music — its volume and the system's ducking as for any music app)
#[cfg(target_os = "android")]
api!(AAudio28, "libaaudio.so", {
    AAudioStreamBuilder_setUsage: fn(*mut c_void, i32);
    AAudioStreamBuilder_setContentType: fn(*mut c_void, i32);
});

// The phone's output: AAudio's, at its own rate, floats, for power saving (music's deep buffer: the battery spared), a
// burst at a time from the page's sound graph. Gone (headphones in or out, a call taking it): opened again, as on the
// computer.
#[cfg(target_os = "android")]
pub fn open_out(sh: Arc<Shared>, broken: Arc<AtomicBool>) -> Option<(Out, String)> {
    let a = AAudio::get()?;
    let mut s = std::ptr::null_mut();
    unsafe {
        let mut b = std::ptr::null_mut();
        if (a.AAudio_createStreamBuilder)(&mut b) != 0 {
            return None;
        }
        (a.AAudioStreamBuilder_setFormat)(b, 2); // (PCM_FLOAT)
        (a.AAudioStreamBuilder_setChannelCount)(b, 2);
        (a.AAudioStreamBuilder_setPerformanceMode)(b, 11); // (POWER_SAVING)
        if let Some(x) = AAudio28::get() {
            (x.AAudioStreamBuilder_setUsage)(b, 1); // (MEDIA)
            (x.AAudioStreamBuilder_setContentType)(b, 2); // (MUSIC)
        }
        let r = (a.AAudioStreamBuilder_openStream)(b, &mut s);
        (a.AAudioStreamBuilder_delete)(b);
        if r != 0 || s.is_null() || (a.AAudioStream_requestStart)(s) != 0 {
            if !s.is_null() {
                (a.AAudioStream_close)(s);
            }
            return None;
        }
    }
    let rate = unsafe { (a.AAudioStream_getSampleRate)(s) }.max(8000) as u32;
    let burst = unsafe { (a.AAudioStream_getFramesPerBurst)(s) }.clamp(64, 4096) as usize;
    let pcm = Pcm(s);
    let mut run = crate::graph(sh.clone(), rate, 2);
    let word = Arc::new(Word::default());
    let told = word.clone();
    // (the tests': the first output takes nothing more after so many seconds)
    static ONCE: AtomicBool = AtomicBool::new(false);
    let halt = std::env::var("NETHERFLOW_SOUND_STUCK").ok().and_then(|s| s.parse::<f64>().ok()).filter(|_| !ONCE.swap(true, Relaxed)).map(|s| Instant::now() + Duration::from_secs_f64(s.clamp(0., 3600.)));
    let th = std::thread::spawn(move || {
        let pcm = pcm;
        let mut buf = vec![0f32; burst * 2];
        while !told.quit.load(Relaxed) {
            if told.rest.load(Relaxed) {
                // (paused, and once it is, what's still queued — silence — dropped: what's written after is heard the sooner)
                unsafe {
                    (a.AAudioStream_requestPause)(pcm.0);
                    (a.AAudioStream_waitForStateChange)(pcm.0, 5, &mut 0, 500_000_000); // (5: PAUSING; ns)
                    (a.AAudioStream_requestFlush)(pcm.0);
                }
                told.park();
                if !told.quit.load(Relaxed) && unsafe { (a.AAudioStream_requestStart)(pcm.0) } != 0 {
                    broken.store(true, Relaxed); // (gone meanwhile — headphones pulled out: opened again)
                    unsafe { (a.AAudioStream_close)(pcm.0) };
                    return;
                }
                continue;
            }
            run(&mut buf);
            let mut done = 0;
            while done < burst && !told.quit.load(Relaxed) {
                if halt.is_some_and(|t| Instant::now() > t) {
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
                let r = unsafe { (a.AAudioStream_write)(pcm.0, buf[done * 2..].as_ptr().cast(), (burst - done) as i32, 1_000_000_000) };
                if r < 0 {
                    if !told.quit.load(Relaxed) {
                        broken.store(true, Relaxed); // (disconnected: opened again)
                    }
                    unsafe {
                        (a.AAudioStream_requestStop)(pcm.0);
                        (a.AAudioStream_close)(pcm.0);
                    }
                    return;
                }
                done += r as usize;
            }
            let (w, r) = unsafe { ((a.AAudioStream_getFramesWritten)(pcm.0), (a.AAudioStream_getFramesRead)(pcm.0)) };
            sh.lat.store(((w - r).max(0) as f32 / rate as f32).min(2.).to_bits(), Relaxed);
        }
        unsafe {
            (a.AAudioStream_requestStop)(pcm.0);
            (a.AAudioStream_close)(pcm.0);
        }
    });
    Some((Out(word, Some(th)), "the phone's".into()))
}

// ---- decoding ----

enum Dec {
    Sym(Box<dyn Decoder>, Option<SampleBuffer<f32>>),
    Opus(OpusDec),
}

// Opus on Linux: the system's libopus (its decoder, its channels, room for its longest frame)
#[cfg(target_os = "linux")]
struct OpusDec(*mut c_void, usize, Vec<f32>);

#[cfg(target_os = "linux")]
impl OpusDec {
    fn new(ch: usize, _head: Option<&[u8]>) -> Result<Self, String> {
        let o = Opus::get().ok_or("Opus isn't on this system (libopus)")?;
        let mut err = 0;
        let d = unsafe { (o.opus_decoder_create)(48000, ch as c_int, &mut err) };
        if d.is_null() {
            return Err(format!("Opus wouldn't start ({err})"));
        }
        Ok(OpusDec(d, ch, vec![0.; 5760 * ch]))
    }
    fn decode(&mut self, data: &[u8], _us: i64) -> Result<Vec<[f32; 2]>, String> {
        let n = unsafe { (Opus::get().unwrap().opus_decode_float)(self.0, data.as_ptr(), data.len() as i32, self.2.as_mut_ptr(), 5760, 0) };
        let ch = self.1;
        Ok(self.2[..n.max(0) as usize * ch].chunks_exact(ch).map(|c| [c[0], c[ch - 1]]).collect())
    }
    fn reset(&mut self) {
        if let Ok(d) = OpusDec::new(self.1, None) {
            *self = d; // (the old one let go)
        }
    }
    fn drain(&mut self) -> Vec<[f32; 2]> {
        Vec::new() // (it holds nothing back)
    }
}

#[cfg(target_os = "linux")]
impl Drop for OpusDec {
    fn drop(&mut self) {
        if let Some(o) = Opus::get() {
            unsafe { (o.opus_decoder_destroy)(self.0) };
        }
    }
}

// Opus on Android: its MediaCodec's own decoder (every phone since Android 5 has one), told the stream's header, its
// lead-in (which it drops itself) and the pre-roll after a seek; 16-bit out
#[cfg(target_os = "android")]
api!(Media, "libmediandk.so", {
    AMediaCodec_createDecoderByType: fn(*const c_char) -> *mut c_void;
    AMediaCodec_configure: fn(*mut c_void, *const c_void, *mut c_void, *mut c_void, u32) -> i32;
    AMediaCodec_start: fn(*mut c_void) -> i32;
    AMediaCodec_stop: fn(*mut c_void) -> i32;
    AMediaCodec_delete: fn(*mut c_void) -> i32;
    AMediaCodec_flush: fn(*mut c_void) -> i32;
    AMediaCodec_dequeueInputBuffer: fn(*mut c_void, i64) -> isize;
    AMediaCodec_getInputBuffer: fn(*mut c_void, usize, *mut usize) -> *mut u8;
    AMediaCodec_queueInputBuffer: fn(*mut c_void, usize, isize, usize, u64, u32) -> i32;
    AMediaCodec_dequeueOutputBuffer: fn(*mut c_void, *mut BufInfo, i64) -> isize;
    AMediaCodec_getOutputBuffer: fn(*mut c_void, usize, *mut usize) -> *mut u8;
    AMediaCodec_releaseOutputBuffer: fn(*mut c_void, usize, bool) -> i32;
    AMediaCodec_getOutputFormat: fn(*mut c_void) -> *mut c_void;
    AMediaFormat_new: fn() -> *mut c_void;
    AMediaFormat_delete: fn(*mut c_void) -> i32;
    AMediaFormat_setString: fn(*mut c_void, *const c_char, *const c_char);
    AMediaFormat_setInt32: fn(*mut c_void, *const c_char, i32);
    AMediaFormat_getInt32: fn(*mut c_void, *const c_char, *mut i32) -> bool;
    AMediaFormat_setBuffer: fn(*mut c_void, *const c_char, *const c_void, usize);
});

#[cfg(target_os = "android")]
#[repr(C)]
struct BufInfo {
    offset: i32,
    size: i32,
    pts: i64,
    flags: u32,
}

#[cfg(target_os = "android")]
struct OpusDec {
    c: *mut c_void,
    ch: usize,
    done: bool,
    of: (usize, Option<Vec<u8>>), // (what it was made for: again)
    made: Instant,
}

// (the tests' NETHERFLOW_DECODER_GONE=<s>: every decoder made in the first so many seconds is taken back then)
#[cfg(target_os = "android")]
fn taken(made: Instant) -> bool {
    static AT: std::sync::OnceLock<Option<Instant>> = std::sync::OnceLock::new();
    let at = || Some(Instant::now() + Duration::from_secs_f64(std::env::var("NETHERFLOW_DECODER_GONE").ok()?.parse().ok()?));
    AT.get_or_init(at).is_some_and(|t| made < t && Instant::now() >= t)
}

#[cfg(target_os = "android")]
impl OpusDec {
    fn new(ch: usize, head: Option<&[u8]>) -> Result<Self, String> {
        let m = Media::get().ok_or("no MediaCodec here")?;
        // (its header: the file's, or one made: version 1, its channels, a lead-in of 312, 48 kHz, no gain, one stream)
        let h = head.map(<[u8]>::to_vec).unwrap_or_else(|| [&b"OpusHead"[..], &[1, ch as u8, 0x38, 0x01, 0x80, 0xbb, 0, 0, 0, 0, 0]].concat());
        let lead = u16::from_le_bytes([h[10], h[11]]) as i64 * 1_000_000_000 / 48000;
        unsafe {
            let c = (m.AMediaCodec_createDecoderByType)(c"audio/opus".as_ptr());
            if c.is_null() {
                return Err("this phone has no Opus decoder".into());
            }
            let f = (m.AMediaFormat_new)();
            (m.AMediaFormat_setString)(f, c"mime".as_ptr(), c"audio/opus".as_ptr());
            (m.AMediaFormat_setInt32)(f, c"sample-rate".as_ptr(), 48000);
            (m.AMediaFormat_setInt32)(f, c"channel-count".as_ptr(), ch as i32);
            (m.AMediaFormat_setBuffer)(f, c"csd-0".as_ptr(), h.as_ptr().cast(), h.len());
            (m.AMediaFormat_setBuffer)(f, c"csd-1".as_ptr(), lead.to_le_bytes().as_ptr().cast(), 8);
            (m.AMediaFormat_setBuffer)(f, c"csd-2".as_ptr(), 80_000_000i64.to_le_bytes().as_ptr().cast(), 8);
            let r = (m.AMediaCodec_configure)(c, f, std::ptr::null_mut(), std::ptr::null_mut(), 0);
            (m.AMediaFormat_delete)(f);
            if r != 0 || (m.AMediaCodec_start)(c) != 0 {
                (m.AMediaCodec_delete)(c);
                return Err(format!("Opus wouldn't start ({r})"));
            }
            Ok(OpusDec { c, ch, done: false, of: (ch, head.map(<[u8]>::to_vec)), made: Instant::now() })
        }
    }
    // a packet in, and what's come out meanwhile (its output lags a packet or so). The phone's decoders are a program of
    // their own: gone — it fell over, or was ended for its memory while other apps are used —, this one's made again and
    // given the packet once more (it was passed over without a word, and all the rest of the song with it)
    fn decode(&mut self, data: &[u8], us: i64) -> Result<Vec<[f32; 2]>, String> {
        if let Some(out) = unsafe { self.put(data, us) } {
            return Ok(out);
        }
        self.again()?;
        unsafe { self.put(data, us) }.ok_or_else(|| "the phone's Opus decoder stopped".into())
    }
    // What the decoder answers: a buffer's place, or less than nothing — -1 none yet, -2 and -3 news of its format and its
    // buffers. But one the phone took back (for another app, or with the program it ran in) says 1100 or 1101: above nought,
    // where a place would be. Taken for one, it was asked again for ever: the song shown as playing, no sound, and no press
    // heard any more. (No decoder has a thousand buffers)
    fn told(&self, i: isize) -> isize {
        if (if taken(self.made) { 1101 } else { i }) >= 1000 { -10_000 } else { i }
    }
    // (None: it's gone)
    unsafe fn put(&mut self, data: &[u8], us: i64) -> Option<Vec<[f32; 2]>> {
        let m = Media::get().unwrap();
        let mut out = Vec::new();
        // (room for the packet waited for, a second at the most: a phone busy opening another app can be late with it)
        for _ in 0..50 {
            let i = self.told((m.AMediaCodec_dequeueInputBuffer)(self.c, 20_000));
            if i < -1 {
                return None;
            }
            if i >= 0 {
                let mut cap = 0usize;
                let b = (m.AMediaCodec_getInputBuffer)(self.c, i as usize, &mut cap);
                let n = data.len().min(cap);
                if !b.is_null() {
                    std::ptr::copy_nonoverlapping(data.as_ptr(), b, n);
                }
                let r = (m.AMediaCodec_queueInputBuffer)(self.c, i as usize, 0, n, us.max(0) as u64, 0);
                out.extend(self.take(0)?);
                return (r == 0).then_some(out);
            }
            out.extend(self.take(0)?);
        }
        None
    }
    // made anew, two seconds of tries: its program may be starting again
    fn again(&mut self) -> Result<(), String> {
        let mut why = String::new();
        for _ in 0..8 {
            match OpusDec::new(self.of.0, self.of.1.as_deref()) {
                Ok(d) => {
                    *self = d; // (the old one let go)
                    return Ok(());
                }
                Err(e) => why = e,
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Err(why)
    }
    // (None: it's gone)
    unsafe fn take(&mut self, wait_us: i64) -> Option<Vec<[f32; 2]>> {
        let m = Media::get().unwrap();
        let mut out = Vec::new();
        loop {
            let mut info = BufInfo { offset: 0, size: 0, pts: 0, flags: 0 };
            let o = self.told((m.AMediaCodec_dequeueOutputBuffer)(self.c, &mut info, wait_us));
            if o == -2 {
                // (its format told: the channels it gives)
                let f = (m.AMediaCodec_getOutputFormat)(self.c);
                let mut n = 0;
                if (m.AMediaFormat_getInt32)(f, c"channel-count".as_ptr(), &mut n) && n > 0 {
                    self.ch = n as usize;
                }
                (m.AMediaFormat_delete)(f);
                continue;
            }
            if o == -3 {
                continue; // (its buffers changed: older phones)
            }
            if o < 0 {
                return (o == -1).then_some(out); // (nothing more yet)
            }
            let mut cap = 0usize;
            let b = (m.AMediaCodec_getOutputBuffer)(self.c, o as usize, &mut cap);
            if !b.is_null() && info.size > 0 {
                let p = std::slice::from_raw_parts(b.add(info.offset.max(0) as usize) as *const i16, info.size as usize / 2);
                let ch = self.ch.max(1);
                out.extend(p.chunks_exact(ch).map(|c| [c[0] as f32 / 32768., c[ch.min(2) - 1] as f32 / 32768.]));
            }
            (m.AMediaCodec_releaseOutputBuffer)(self.c, o as usize, false);
            if info.flags & 4 != 0 {
                self.done = true; // (END_OF_STREAM)
                return Some(out);
            }
        }
    }
    fn reset(&mut self) {
        if unsafe { (Media::get().unwrap().AMediaCodec_flush)(self.c) } != 0 {
            let _ = self.again();
        }
        self.done = false;
    }
    // the song's end: what it still holds, given up
    fn drain(&mut self) -> Vec<[f32; 2]> {
        if self.done {
            return Vec::new();
        }
        let m = Media::get().unwrap();
        let mut out = Vec::new();
        unsafe {
            let i = self.told((m.AMediaCodec_dequeueInputBuffer)(self.c, 20_000));
            if i >= 0 {
                (m.AMediaCodec_queueInputBuffer)(self.c, i as usize, 0, 0, 0, 4);
            }
            for _ in 0..50 {
                let Some(o) = self.take(10_000) else { break };
                out.extend(o);
                if self.done {
                    break;
                }
            }
        }
        self.done = true;
        out
    }
}

#[cfg(target_os = "android")]
impl Drop for OpusDec {
    fn drop(&mut self) {
        if let Some(m) = Media::get() {
            unsafe {
                (m.AMediaCodec_stop)(self.c);
                (m.AMediaCodec_delete)(self.c);
            }
        }
    }
}

// What this phone can play: Opus by its MediaCodec, the output AAudio's (Android 8 on). (Sing's AI by the engine:
// whether ONNX Runtime's library is there is the app's own to ask — not asked here at each start: the library's opened
// when Sing's AI is first used)
#[cfg(target_os = "android")]
pub fn probe() -> String {
    let opus = Media::get().is_some_and(|m| unsafe {
        let c = (m.AMediaCodec_createDecoderByType)(c"audio/opus".as_ptr());
        !c.is_null() && (m.AMediaCodec_delete)(c) == 0
    });
    json!({ "dec": "symphonia", "opus": opus, "aac": true, "mp3": true, "winml": false, "out": AAudio::get().is_some() }).to_string()
}

fn secs(t: Time) -> f64 {
    t.seconds as f64 + t.frac
}

// a song opened (an address or a file), read piece by piece as floats, its rate turned to the output's — as mf::Source
pub struct Source {
    fmt: Box<dyn FormatReader>,
    dec: Dec,
    track: u32,
    tb: Option<TimeBase>,
    rate: u32,
    pub out: u32,
    pub dur: f64,
    rs: Resampler,
    skip_to: f64,
    pre: usize, // (Opus in WebM: the encoder's lead-in, dropped at the start — Ogg's trims say it themselves; Android's decoder drops it itself)
    mp3: Option<(u64, u64)>, // (an MP3 from the internet: its bytes, and its samples — far)
    now: u64, // (the samples read up to)
    lost: bool, // (a far jump whose bytes didn't come: its reader at the new place, its clock at the old)
}

impl Source {
    pub fn open(url: &str, out: u32) -> Result<Self, String> {
        let src: Box<dyn MediaSource> = if url.starts_with("http://") {
            Box::new(Http::open(url).map_err(|e| e.to_string())?)
        } else {
            Box::new(std::fs::File::open(url.strip_prefix("file://").unwrap_or(url)).map_err(|e| e.to_string())?)
        };
        let bytes = src.byte_len().filter(|_| url.starts_with("http://"));
        let mut src = MediaSourceStream::new(src, Default::default());
        let mut tag = [0; 10]; // (an MP3's tag comes first, with its cover: no sound in it)
        let _ = src.read_buf_exact(&mut tag);
        src.seek_buffered(0);
        let tag = if tag.starts_with(b"ID3") { 10 + tag[6..].iter().fold(0, |n, b| n << 7 | *b as u64) } else { 0 };
        let mut hint = Hint::new();
        if let Some(x) = url.split(['?', '#']).next().and_then(|p| p.rsplit_once('.')).map(|x| x.1).filter(|x| x.len() <= 4 && !x.contains('/')) {
            hint.with_extension(x); // (the files the app writes for it: their kind in their names)
        }
        let opts = FormatOptions { enable_gapless: true, ..Default::default() };
        let fmt = symphonia::default::get_probe().format(&hint, src, &opts, &MetadataOptions::default()).map_err(|e| e.to_string())?.format;
        let t = fmt.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("no sound in it")?;
        let (track, p) = (t.id, t.codec_params.clone());
        let dur = match (p.n_frames, p.time_base, p.sample_rate) {
            (Some(n), Some(tb), _) => secs(tb.calc_time(n)),
            (Some(n), None, Some(r)) => n as f64 / r as f64,
            _ => 0.,
        };
        let (dec, rate, pre) = if p.codec == CODEC_TYPE_OPUS {
            let head = p.extra_data.as_deref().filter(|h| h.len() >= 12 && h.starts_with(b"OpusHead"));
            let ch = p.channels.map(|c| c.count()).or(head.map(|h| h[9] as usize)).unwrap_or(2);
            if !(1..=2).contains(&ch) {
                return Err("Opus in more than two channels".into());
            }
            let pre = if p.delay.is_some() || cfg!(target_os = "android") { 0 } else { head.map_or(0, |h| u16::from_le_bytes([h[10], h[11]]) as usize) };
            (Dec::Opus(OpusDec::new(ch, head)?), 48000, pre)
        } else {
            (Dec::Sym(symphonia::default::get_codecs().make(&p, &DecoderOptions::default()).map_err(|e| e.to_string())?, None), p.sample_rate.unwrap_or(44100), 0)
        };
        let mp3 = bytes.map(|b| b.saturating_sub(tag)).zip(p.n_frames).filter(|_| p.codec == CODEC_TYPE_MP3);
        Ok(Self { fmt, dec, track, tb: p.time_base, rate, out, dur, rs: Resampler::new(rate, out), skip_to: 0., pre, mp3, now: 0, lost: false })
    }

    pub fn set_out(&mut self, out: u32) {
        self.out = out;
        self.rs = Resampler::new(self.rate, out);
    }

    pub fn seek(&mut self, t: f64) {
        // (from a little before: the decoder settles on the way, and what's before the second asked for is dropped)
        let to = (t - 0.1).max(0.);
        let far = self.lost || self.far(to);
        let mut cut = || {
            let r = self.fmt.seek(if far { SeekMode::Coarse } else { SeekMode::Accurate }, SeekTo::Time { time: Time::from(to), track_id: Some(self.track) });
            matches!(r, Err(Error::IoError(e)) if e.kind() != io::ErrorKind::UnexpectedEof) // (that one is its end)
        };
        // (a far jump whose bytes didn't come is made once more, from nothing; if they don't come then either, the next
        // read says so, and the song's loaded again from there. Read on as it is, it'd be somewhere else without a word)
        self.lost = cut() && far && cut();
        match &mut self.dec {
            Dec::Opus(o) => o.reset(),
            Dec::Sym(d, _) => d.reset(),
        }
        self.rs.reset();
        (self.skip_to, self.pre) = (t, 0);
    }

    // a jump back, or over a megabyte on, in an MP3 from the internet whose frames are all of one size (the next 32, and
    // as many bytes a second as the whole file): its place is worked out, right to a frame (two seconds an hour out at
    // most, in one with something else after its sound). The exact way reads all there is up to it: tens of megabytes of a
    // long podcast, from its start for a jump back
    fn far(&mut self, to: f64) -> bool {
        let Some((bytes, samples)) = self.mp3 else { return false };
        let each = bytes as f64 / samples as f64;
        if (0. ..1e6).contains(&((to * self.rate as f64 - self.now as f64) * each)) {
            return false;
        }
        let (mut b, mut d, mut least, mut most) = (0, 0, usize::MAX, 0);
        for _ in 0..32 {
            let Ok(p) = self.fmt.next_packet() else { return false };
            (b, d, least, most) = (b + p.data.len(), d + p.block_dur(), least.min(p.data.len()), most.max(p.data.len()));
        }
        most <= least + 1 && (b as f64 / d as f64 / each - 1.).abs() < 0.0005
    }

    /// The next piece, stereo at the output's rate (maybe empty); None at the end.
    pub fn read(&mut self) -> Result<Option<Vec<[f32; 2]>>, String> {
        if self.lost {
            return Err("the stream was cut short".into());
        }
        let pk = match self.fmt.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => {
                // (its end: what the decoder still holds — Android's keeps a little)
                let f = if let Dec::Opus(o) = &mut self.dec { o.drain() } else { Vec::new() };
                if f.is_empty() {
                    return Ok(None);
                }
                let mut out = Vec::new();
                self.rs.run(&f, &mut out);
                return Ok(Some(out));
            }
            Err(Error::ResetRequired) => return Ok(None), // (a chained stream's next part: its end here)
            Err(e) => return Err(e.to_string()),
        };
        if pk.track_id() != self.track {
            return Ok(Some(Vec::new()));
        }
        self.now = pk.ts + pk.dur;
        let mut fr: Vec<[f32; 2]> = match &mut self.dec {
            Dec::Sym(d, sb) => match d.decode(&pk) {
                Ok(b) => {
                    let ch = b.spec().channels.count().max(1);
                    if sb.as_ref().map_or(true, |s| s.capacity() < b.capacity() * ch) {
                        *sb = Some(SampleBuffer::new(b.capacity() as u64, *b.spec()));
                    }
                    let s = sb.as_mut().unwrap();
                    s.copy_interleaved_ref(b);
                    s.samples().chunks_exact(ch).map(|c| [c[0], c[ch.min(2) - 1]]).collect()
                }
                Err(Error::DecodeError(_)) => Vec::new(), // (a damaged piece: skipped, as players do)
                Err(e) => return Err(e.to_string()),
            },
            Dec::Opus(o) => {
                let us = self.tb.map_or(0., |tb| secs(tb.calc_time(pk.ts))) * 1e6;
                let mut f = o.decode(&pk.data, us as i64)?;
                f.truncate(f.len().saturating_sub(pk.trim_end as usize));
                f.drain(..(pk.trim_start as usize).min(f.len()));
                f
            }
        };
        if self.pre > 0 {
            let k = self.pre.min(fr.len());
            fr.drain(..k);
            self.pre -= k;
        }
        // (after a seek: what's before the second asked for dropped)
        if self.skip_to > 0. {
            let t0 = self.tb.map_or(0., |tb| secs(tb.calc_time(pk.ts)));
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

// ---- the desktop's media controls and media keys: MPRIS, over the session's D-Bus (libdbus) — as smtc.rs on Windows:
// told the song and whether it plays, it tells the page the keys pressed ({"ev":"key","k":…}, the page's mediaSession
// actions) ----
#[cfg(target_os = "linux")]
pub mod mpris {
    use super::*;

    pub enum Msg {
        Meta { title: String, artist: String, album: String, art: String },
        State { status: u8, t: f64, d: f64 }, // (status: 0 nothing, 1 paused, 2 playing)
    }

    #[repr(C, align(8))]
    struct It([u8; 128]); // (libdbus's DBusMessageIter: 72 bytes on 64-bit — room to spare)
    impl It {
        fn new() -> Self {
            It([0; 128])
        }
    }

    api!(Dbus, "libdbus-1.so.3", {
        dbus_error_init: fn(*mut c_void);
        dbus_error_free: fn(*mut c_void);
        dbus_bus_get_private: fn(c_int, *mut c_void) -> *mut c_void;
        dbus_bus_request_name: fn(*mut c_void, *const c_char, c_uint, *mut c_void) -> c_int;
        dbus_connection_set_exit_on_disconnect: fn(*mut c_void, u32);
        dbus_connection_get_unix_fd: fn(*mut c_void, *mut c_int) -> u32;
        dbus_connection_has_messages_to_send: fn(*mut c_void) -> u32;
        dbus_connection_read_write: fn(*mut c_void, c_int) -> u32;
        dbus_connection_pop_message: fn(*mut c_void) -> *mut c_void;
        dbus_connection_send: fn(*mut c_void, *mut c_void, *mut u32) -> u32;
        dbus_message_get_type: fn(*mut c_void) -> c_int;
        dbus_message_get_interface: fn(*mut c_void) -> *const c_char;
        dbus_message_get_member: fn(*mut c_void) -> *const c_char;
        dbus_message_get_no_reply: fn(*mut c_void) -> u32;
        dbus_message_new_method_return: fn(*mut c_void) -> *mut c_void;
        dbus_message_new_error: fn(*mut c_void, *const c_char, *const c_char) -> *mut c_void;
        dbus_message_new_signal: fn(*const c_char, *const c_char, *const c_char) -> *mut c_void;
        dbus_message_unref: fn(*mut c_void);
        dbus_message_iter_init: fn(*mut c_void, *mut It) -> u32;
        dbus_message_iter_get_arg_type: fn(*mut It) -> c_int;
        dbus_message_iter_get_basic: fn(*mut It, *mut c_void);
        dbus_message_iter_next: fn(*mut It) -> u32;
        dbus_message_iter_init_append: fn(*mut c_void, *mut It);
        dbus_message_iter_append_basic: fn(*mut It, c_int, *const c_void) -> u32;
        dbus_message_iter_open_container: fn(*mut It, c_int, *const c_char, *mut It) -> u32;
        dbus_message_iter_close_container: fn(*mut It, *mut It) -> u32;
    });

    const PATH: &CStr = c"/org/mpris/MediaPlayer2";
    const ROOT: &str = "org.mpris.MediaPlayer2";
    const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
    const PROPS: &str = "org.freedesktop.DBus.Properties";

    // a value as D-Bus writes it
    enum V {
        B(bool),
        S(String),
        O(String),
        X(i64),
        D(f64),
        As(Vec<String>),
        Map(Vec<(&'static str, V)>), // (a{sv})
    }

    fn sig(v: &V) -> &'static CStr {
        match v {
            V::B(_) => c"b",
            V::S(_) => c"s",
            V::O(_) => c"o",
            V::X(_) => c"x",
            V::D(_) => c"d",
            V::As(_) => c"as",
            V::Map(_) => c"a{sv}",
        }
    }

    unsafe fn put(d: &Dbus, it: *mut It, v: &V) {
        let basic = |t: u8, p: *const c_void| (d.dbus_message_iter_append_basic)(it, t as c_int, p);
        match v {
            V::B(b) => {
                basic(b'b', (&(*b as u32) as *const u32).cast());
            }
            V::S(s) | V::O(s) => {
                let c = CString::new(s.replace('\0', "")).unwrap_or_default();
                basic(if matches!(v, V::O(_)) { b'o' } else { b's' }, (&c.as_ptr() as *const *const c_char).cast());
            }
            V::X(x) => {
                basic(b'x', (x as *const i64).cast());
            }
            V::D(x) => {
                basic(b'd', (x as *const f64).cast());
            }
            V::As(a) => {
                let mut sub = It::new();
                (d.dbus_message_iter_open_container)(it, b'a' as c_int, c"s".as_ptr(), &mut sub);
                for s in a {
                    put(d, &mut sub, &V::S(s.clone()));
                }
                (d.dbus_message_iter_close_container)(it, &mut sub);
            }
            V::Map(m) => {
                let mut sub = It::new();
                (d.dbus_message_iter_open_container)(it, b'a' as c_int, c"{sv}".as_ptr(), &mut sub);
                for (k, x) in m {
                    let mut e = It::new();
                    (d.dbus_message_iter_open_container)(&mut sub, b'e' as c_int, std::ptr::null(), &mut e);
                    put(d, &mut e, &V::S(k.to_string()));
                    var(d, &mut e, x);
                    (d.dbus_message_iter_close_container)(&mut sub, &mut e);
                }
                (d.dbus_message_iter_close_container)(it, &mut sub);
            }
        }
    }

    unsafe fn var(d: &Dbus, it: *mut It, v: &V) {
        let mut sub = It::new();
        (d.dbus_message_iter_open_container)(it, b'v' as c_int, sig(v).as_ptr(), &mut sub);
        put(d, &mut sub, v);
        (d.dbus_message_iter_close_container)(it, &mut sub);
    }

    struct St {
        status: u8,
        t: f64,
        d: f64,
        at: Instant,
        track: u32,
        title: String,
        artist: String,
        album: String,
        art: String,
    }

    impl St {
        fn pos(&self) -> f64 {
            self.t + if self.status == 2 { self.at.elapsed().as_secs_f64() } else { 0. }
        }
        fn meta(&self) -> V {
            let mut m = vec![
                ("mpris:trackid", V::O(format!("/io/github/volodya_rua/netherflow/track/{}", self.track))),
                ("xesam:title", V::S(self.title.clone())),
                ("xesam:artist", V::As(if self.artist.is_empty() { vec![] } else { vec![self.artist.clone()] })),
                ("xesam:album", V::S(self.album.clone())),
            ];
            if self.d > 0. {
                m.push(("mpris:length", V::X((self.d * 1e6) as i64)));
            }
            if !self.art.is_empty() {
                m.push(("mpris:artUrl", V::S(self.art.clone())));
            }
            V::Map(m)
        }
        fn props(&self, iface: &str) -> Vec<(&'static str, V)> {
            match iface {
                ROOT => vec![
                    ("CanQuit", V::B(false)),
                    ("CanRaise", V::B(false)),
                    ("HasTrackList", V::B(false)),
                    ("Identity", V::S("NetherFlow".into())),
                    ("DesktopEntry", V::S("netherflow".into())),
                    ("SupportedUriSchemes", V::As(vec![])),
                    ("SupportedMimeTypes", V::As(vec![])),
                ],
                PLAYER => vec![
                    ("PlaybackStatus", V::S(["Stopped", "Paused", "Playing"][self.status.min(2) as usize].into())),
                    ("Metadata", self.meta()),
                    ("Position", V::X((self.pos() * 1e6) as i64)),
                    ("Rate", V::D(1.)),
                    ("MinimumRate", V::D(1.)),
                    ("MaximumRate", V::D(1.)),
                    ("Volume", V::D(1.)),
                    ("CanGoNext", V::B(true)),
                    ("CanGoPrevious", V::B(true)),
                    ("CanPlay", V::B(true)),
                    ("CanPause", V::B(true)),
                    ("CanSeek", V::B(true)),
                    ("CanControl", V::B(true)),
                ],
                _ => vec![],
            }
        }
    }

    // the session's bus, and a name of the app's own on it (one per engine, as MPRIS asks of a second instance)
    unsafe fn connect(d: &Dbus) -> *mut c_void {
        let mut e = [0usize; 8]; // (a DBusError: 32 bytes)
        (d.dbus_error_init)(e.as_mut_ptr().cast());
        let c = (d.dbus_bus_get_private)(0, e.as_mut_ptr().cast());
        if !c.is_null() {
            (d.dbus_connection_set_exit_on_disconnect)(c, 0); // (the bus gone: the media controls with it, never the music)
            let name = CString::new(format!("org.mpris.MediaPlayer2.netherflow.instance{}", std::process::id())).unwrap();
            (d.dbus_bus_request_name)(c, name.as_ptr(), 4, e.as_mut_ptr().cast()); // (DO_NOT_QUEUE)
        }
        (d.dbus_error_free)(e.as_mut_ptr().cast());
        c
    }

    unsafe fn signal(d: &Dbus, c: *mut c_void, iface: &CStr, name: &CStr, args: &[V]) {
        let m = (d.dbus_message_new_signal)(PATH.as_ptr(), iface.as_ptr(), name.as_ptr());
        let mut w = It::new();
        (d.dbus_message_iter_init_append)(m, &mut w);
        for a in args {
            put(d, &mut w, a);
        }
        (d.dbus_connection_send)(c, m, std::ptr::null_mut());
        (d.dbus_message_unref)(m);
    }

    unsafe fn changed(d: &Dbus, c: *mut c_void, props: Vec<(&'static str, V)>) {
        signal(d, c, c"org.freedesktop.DBus.Properties", c"PropertiesChanged", &[V::S(PLAYER.into()), V::Map(props), V::As(vec![])]);
    }

    // a call from the desktop: its properties read, or a key pressed (told to the page)
    unsafe fn serve(d: &Dbus, c: *mut c_void, m: *mut c_void, st: &St, tx: &mpsc::Sender<String>) {
        let s = |p: *const c_char| if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
        let (iface, member) = (s((d.dbus_message_get_interface)(m)), s((d.dbus_message_get_member)(m)));
        let (mut strs, mut nums) = (Vec::new(), Vec::new()); // (its arguments: MPRIS's are strings, paths and numbers)
        let mut i = It::new();
        (d.dbus_message_iter_init)(m, &mut i);
        loop {
            match (d.dbus_message_iter_get_arg_type)(&mut i) as u8 {
                0 => break,
                b's' | b'o' => {
                    let mut p: *const c_char = std::ptr::null();
                    (d.dbus_message_iter_get_basic)(&mut i, (&mut p as *mut *const c_char).cast());
                    strs.push(s(p));
                }
                b'x' => {
                    let mut x = 0i64;
                    (d.dbus_message_iter_get_basic)(&mut i, (&mut x as *mut i64).cast());
                    nums.push(x);
                }
                _ => {}
            }
            (d.dbus_message_iter_next)(&mut i);
        }
        let arg = |k: usize| strs.get(k).map_or("", |s| s.as_str());
        let key = |k: &str| drop(tx.send(json!({ "ev": "key", "k": k }).to_string()));
        let seek = |t: f64| drop(tx.send(json!({ "ev": "key", "k": "seekto", "t": (t.max(0.) * 1000.).round() / 1000. }).to_string()));
        let r = (d.dbus_message_new_method_return)(m);
        let mut w = It::new();
        (d.dbus_message_iter_init_append)(r, &mut w);
        let mut ok = true;
        match (iface.as_str(), member.as_str()) {
            (PROPS, "Get") => match st.props(arg(0)).into_iter().find(|(k, _)| *k == arg(1)) {
                Some((_, v)) => var(d, &mut w, &v),
                None => ok = false,
            },
            (PROPS, "GetAll") => put(d, &mut w, &V::Map(st.props(arg(0)))),
            (PROPS, "Set") => {} // (nothing's set from outside: the volume is the page's)
            (PLAYER | "", k) => match k {
                "Play" => key("play"),
                "Pause" => key("pause"),
                "PlayPause" => key(if st.status == 2 { "pause" } else { "play" }),
                "Stop" => key("stop"),
                "Next" => key("nexttrack"),
                "Previous" => key("previoustrack"),
                "Seek" => seek(st.pos() + nums.first().copied().unwrap_or(0) as f64 / 1e6), // (µs, from where it plays)
                "SetPosition" => seek(nums.first().copied().unwrap_or(0) as f64 / 1e6),
                "OpenUri" | "Raise" | "Quit" => {}
                _ => ok = false,
            },
            (ROOT, "Raise" | "Quit") => {}
            _ => ok = false,
        }
        let r = if ok {
            r
        } else {
            (d.dbus_message_unref)(r);
            (d.dbus_message_new_error)(m, c"org.freedesktop.DBus.Error.UnknownMethod".as_ptr(), c"not here".as_ptr())
        };
        if (d.dbus_message_get_no_reply)(m) == 0 {
            (d.dbus_connection_send)(c, r, std::ptr::null_mut());
        }
        (d.dbus_message_unref)(r);
    }

    // the engine's news: the desktop told what changed (the song; playing or paused; a jump — Position's never sent as
    // it moves, MPRIS asks only for jumps)
    unsafe fn news(d: &Dbus, c: &mut *mut c_void, tried: &mut bool, st: &mut St, m: Msg) {
        match m {
            Msg::Meta { title, artist, album, art } => {
                st.track += 1;
                (st.title, st.artist, st.album, st.art) = (title, artist, album, art);
                if !c.is_null() {
                    changed(d, *c, vec![("Metadata", st.meta())]);
                }
            }
            Msg::State { status, t, d: len } => {
                if c.is_null() && status > 0 && !*tried {
                    *tried = true; // (on the first song, as Windows' controls appear: once — no bus, no controls)
                    *c = connect(d);
                }
                let jumped = st.status > 0 && status > 0 && (t - st.pos()).abs() > 1.5;
                let (was, was_d) = (st.status, st.d);
                (st.status, st.t, st.d, st.at) = (status, t, len, Instant::now());
                if c.is_null() {
                    return;
                }
                let mut ch = Vec::new();
                if status != was {
                    ch.push(("PlaybackStatus", V::S(["Stopped", "Paused", "Playing"][status.min(2) as usize].into())));
                }
                if len != was_d {
                    ch.push(("Metadata", st.meta()));
                }
                if !ch.is_empty() {
                    changed(d, *c, ch);
                }
                if jumped {
                    signal(d, *c, c"org.mpris.MediaPlayer2.Player", c"Seeked", &[V::X((t * 1e6) as i64)]);
                }
            }
        }
    }

    #[repr(C)]
    struct Fd {
        fd: c_int,
        want: i16,
        got: i16,
    }
    extern "C" {
        fn poll(fds: *mut Fd, n: c_ulong, ms: c_int) -> c_int; // (the C library's, which Rust's own links)
    }

    pub fn start(tx: mpsc::Sender<String>) -> mpsc::Sender<Msg> {
        let (s, news_in) = mpsc::channel::<Msg>();
        std::thread::spawn(move || unsafe {
            let Some(d) = Dbus::get() else { return };
            let mut st = St { status: 0, t: 0., d: 0., at: Instant::now(), track: 0, title: String::new(), artist: String::new(), album: String::new(), art: String::new() };
            let (mut c, mut tried): (*mut c_void, bool) = (std::ptr::null_mut(), false);
            while c.is_null() {
                let Ok(m) = news_in.recv() else { return };
                news(d, &mut c, &mut tried, &mut st, m);
            }
            // (on the bus: asleep till it or the engine has something to say — the engine's news passed on with a ring at
            // a socket of our own, which can be waited on together with the bus's)
            let Ok((mut ring, mut bell)) = std::os::unix::net::UnixStream::pair() else { return };
            let (mut bus, ears) = (-1, std::os::fd::AsRawFd::as_raw_fd(&ring));
            if ring.set_nonblocking(true).is_err() || (d.dbus_connection_get_unix_fd)(c, &mut bus) == 0 {
                return;
            }
            let (pass, rx) = mpsc::channel();
            std::thread::spawn(move || {
                for m in news_in {
                    if pass.send(m).is_err() || io::Write::write_all(&mut bell, &[1]).is_err() {
                        return;
                    }
                }
            });
            loop {
                if (d.dbus_connection_read_write)(c, 0) == 0 {
                    return; // (the bus gone)
                }
                loop {
                    let m = (d.dbus_connection_pop_message)(c);
                    if m.is_null() {
                        break;
                    }
                    if (d.dbus_message_get_type)(m) == 1 {
                        serve(d, c, m, &st, &tx); // (a method call)
                    }
                    (d.dbus_message_unref)(m);
                }
                loop {
                    match rx.try_recv() {
                        Ok(m) => news(d, &mut c, &mut tried, &mut st, m),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(_) => return,
                    }
                }
                // (1: something to read, 4: room to write what's still waiting to go)
                let out = if (d.dbus_connection_has_messages_to_send)(c) != 0 { 4 } else { 0 };
                poll([Fd { fd: bus, want: 1 | out, got: 0 }, Fd { fd: ears, want: 1, got: 0 }].as_mut_ptr(), 2, -1);
                while io::Read::read(&mut ring, &mut [0; 64]).is_ok_and(|n| n == 64) {}
            }
        });
        s
    }
}

// (Android: the phone's media controls are the app's own — a media session on the Kotlin side. The engine's news of
// the song and its state go to whoever set_hook'd (the native app's android.rs; the Electron app's page sets none and
// drives its own), and that side's presses come back with key, as a computer's media keys do)
#[cfg(target_os = "android")]
pub mod mpris {
    use std::sync::{mpsc, Mutex, OnceLock};

    pub enum Msg {
        Meta { title: String, artist: String, album: String, art: String },
        State { status: u8, t: f64, d: f64 }, // (status: 0 nothing, 1 paused, 2 playing)
        Kick(f32), // (Feel the bass, a phone's own motor: how strong, 0 to 1)
    }
    static HOOK: OnceLock<fn(Msg)> = OnceLock::new();
    static KEYS: Mutex<Option<mpsc::Sender<String>>> = Mutex::new(None);

    /// A kick, told at once: never behind a cover still being fetched.
    pub fn kick(k: f32) {
        if let Some(f) = HOOK.get() {
            f(Msg::Kick(k));
        }
    }
    /// Where the engine's news goes (once, before the engine starts).
    pub fn set_hook(f: fn(Msg)) {
        let _ = HOOK.set(f);
    }

    /// A press on the phone's media controls (play, pause, nexttrack, previoustrack, seekto with t …).
    pub fn key(k: &str, t: f64) {
        if let Some(tx) = KEYS.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = tx.send(serde_json::json!({ "ev": "key", "k": k, "t": t }).to_string());
        }
    }

    pub fn start(tx: mpsc::Sender<String>) -> mpsc::Sender<Msg> {
        *KEYS.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        let (s, rx) = mpsc::channel::<Msg>();
        let _ = std::thread::Builder::new().name("media".into()).spawn(move || {
            for m in rx {
                if let Some(f) = HOOK.get() {
                    f(m);
                }
            }
        });
        s
    }
}

/// `secs` seconds of a song from `from` seconds into it (a file's path, or an address), stereo at 48 kHz, silence after
/// its end: a story's sound. `got` told how much is in (0…1), `stop` asked as it goes.
pub fn piece(url: &str, from: f64, secs: f64, got: &dyn Fn(f32), stop: &dyn Fn() -> bool) -> Result<Vec<[f32; 2]>, String> {
    let n = (secs * 48000.) as usize;
    let mut s = Source::open(url, 48000)?;
    if from > 0. {
        s.seek(from);
    }
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        if stop() {
            return Err("cancelled".into());
        }
        let Some(f) = s.read()? else { break };
        out.extend(f);
        got((out.len() as f32 / n.max(1) as f32).min(1.));
    }
    out.resize(n, [0.; 2]);
    Ok(out)
}
