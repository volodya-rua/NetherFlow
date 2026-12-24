// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The sound's moods: Dream mode (slowed and deepened with a long soft echo, or sped up), Drift off / Wake up (the music
// gone soft, dark and slow — one number, 0 whole to 1 silent, that the app moves over minutes), and the audio profiles
// (Gaming, Sleeping, Focus, Work: the song kept clear but out of the way).
use crate::dsp::Bq;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// How fast each Dream mode choice plays (pitch follows the speed, as a record's does).
pub fn dream_rate(name: &str) -> f64 {
    match name {
        "Dream" => 0.85,
        "Sped up" => 1.2,
        _ => 1.,
    }
}

// Drift off at `d` (0 whole … 1 gone): how loud, how bright (the low-pass's cutoff), how fast
pub fn drift_gain(d: f64) -> f32 {
    (1. - d).max(0.).powf(1.2) as f32
}
pub fn drift_cut(d: f64) -> f32 {
    (16000. * (350f64 / 16000.).powf(d)) as f32
}
pub fn drift_rate(d: f64) -> f64 {
    1. - 0.25 * d
}

/// What the app says of the moods ({"op":"mood","dream":"Dream","drift":0.3,"profile":"Gaming","snap":false}).
#[derive(Clone, Default)]
pub struct Set {
    pub dream: String,
    pub drift: f64,
    pub profile: String,
    pub tune: Vec<(String, f64)>, // (the profile's sliders moved by the user: a knob's key and its value, in place of look()'s)
    pub snap: bool, // (drift taken at once, not eased to: a wake-up's start)
}

// ---- varispeed: frames read at a speed that eases to the one asked (pitch moves with it), linear between frames ----
pub struct Vari {
    pos: f64, // (past the first frame waiting: 0…1)
    rate: f64,
}

impl Vari {
    pub fn new() -> Self {
        Vari { pos: 0., rate: 1. }
    }
    /// Not the plain way through (a speed that isn't 1, or between two frames).
    pub fn active(&self) -> bool {
        self.rate != 1. || self.pos != 0.
    }
    pub fn clear(&mut self) {
        self.pos = 0.;
    }
    /// Up to `want` frames made at `target`'s speed (eased to over 0.5 s of sound), taken from `b`; the song's frames
    /// they come to, as a fraction. Short of frames (and the song not done): fewer are made.
    pub fn run(&mut self, b: &mut VecDeque<[f32; 2]>, want: usize, target: f64, done: bool, fs: f64, out: &mut Vec<[f32; 2]>) -> f64 {
        let k = 1. - (-1. / (0.5 * fs)).exp();
        let mut used = 0.;
        for _ in 0..want {
            if b.is_empty() || (b.len() < 2 && !done) {
                break;
            }
            self.rate += (target - self.rate) * k;
            if (self.rate - target).abs() < 1e-5 {
                self.rate = target;
            }
            let (a, c) = (b[0], *b.get(1).unwrap_or(&b[0]));
            let f = self.pos as f32;
            out.push([a[0] + (c[0] - a[0]) * f, a[1] + (c[1] - a[1]) * f]);
            self.pos += self.rate;
            used += self.rate;
            while self.pos >= 1. && !b.is_empty() {
                b.pop_front();
                self.pos -= 1.;
            }
            if self.rate == 1. && target == 1. {
                self.pos = 0.; // (settled: the plain way through again, under a sample off)
            }
        }
        used
    }
}

// ---- the long soft echo: a Freeverb's eight combs and four all-passes a side, long and dark, after a pre-delay ----
struct Comb {
    buf: Vec<f32>,
    i: usize,
    lp: f32,
}

impl Comb {
    #[inline]
    fn run(&mut self, x: f32, fb: f32, damp: f32) -> f32 {
        let y = self.buf[self.i];
        self.lp = y * (1. - damp) + self.lp * damp;
        self.buf[self.i] = x + self.lp * fb;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    i: usize,
}

impl Allpass {
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        b - x
    }
}

pub struct Reverb {
    pre: Vec<f32>,
    pi: usize,
    c: [Vec<Comb>; 2],
    a: [Vec<Allpass>; 2],
}

impl Reverb {
    const FB: f32 = 0.95; // (a tail of about 4 s)
    const DAMP: f32 = 0.5; // (dark: the top goes first)
    pub fn new(fs: f64) -> Self {
        let sc = fs / 44100.;
        let n = |x: usize, side: usize| (((x + 23 * side) as f64 * sc) as usize).max(1);
        let side = |s: usize| (
            [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617].map(|x| Comb { buf: vec![0.; n(x, s)], i: 0, lp: 0. }).into(),
            [556, 441, 341, 225].map(|x| Allpass { buf: vec![0.; n(x, s)], i: 0 }).into(),
        );
        let ((c0, a0), (c1, a1)) = (side(0), side(1));
        Reverb { pre: vec![0.; (0.04 * fs) as usize], pi: 0, c: [c0, c1], a: [a0, a1] }
    }
    #[inline]
    pub fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let x = (l + r) * 0.5;
        let inp = std::mem::replace(&mut self.pre[self.pi], x) * 0.03;
        self.pi = (self.pi + 1) % self.pre.len();
        let mut o = [0f32; 2];
        for s in 0..2 {
            let mut y: f32 = self.c[s].iter_mut().map(|c| c.run(inp, Self::FB, Self::DAMP)).sum();
            for a in self.a[s].iter_mut() {
                y = a.run(y);
            }
            o[s] = y;
        }
        (o[0], o[1])
    }
}

// ---- the profiles ----
// each: up to three filters (kind as Bq's: 0 low shelf, 1 peaking, 2 high shelf; Hz, Q, dB), the compressor's threshold
// (dB) and ratio, the level (dB), the width (1 as it is), the ceiling no sample passes (soft), whether it ducks under others
struct Look {
    eq: [(u8, f32, f32, f32); 3],
    thr: f64,
    ratio: f64,
    level: f64,
    width: f64,
    ceil: f64,
    duck: bool,
}

const NONE: (u8, f32, f32, f32) = (1, 1000., 1., 0.);

fn look(name: &str) -> Option<Look> {
    Some(match name {
        // a gentle dip where footsteps and voices sit (1–4 kHz), the level evened and lower, ducking under the game
        "Gaming" => Look { eq: [(1, 1800., 0.9, -3.5), (1, 3400., 1.1, -3.), NONE], thr: -24., ratio: 3., level: -6., width: 1., ceil: 0.8, duck: true },
        // soft, dark, compressed, no peaks, narrower
        "Sleeping" => Look { eq: [(2, 2500., 0.7, -9.), (0, 150., 0.7, -4.), (1, 3000., 0.8, -3.)], thr: -30., ratio: 5., level: -9., width: 0.55, ceil: 0.35, duck: false },
        // an even level, the voice a touch lower, nothing suddenly loud
        "Focus" => Look { eq: [(1, 1200., 0.7, -2.5), (1, 3000., 0.9, -1.5), NONE], thr: -26., ratio: 3., level: -3., width: 0.85, ceil: 0.6, duck: false },
        "Work" => Look { eq: [(1, 1000., 0.6, -3.5), (0, 100., 0.7, -2.), (2, 6000., 0.7, -2.)], thr: -28., ratio: 3.5, level: -6., width: 0.8, ceil: 0.5, duck: false },
        _ => return None,
    })
}

/// One of a profile's sliders (the app's Sound panel, under Audio profile): its key in the mood op's "tune", its plain
/// name, the profile's own value, its range and step, and how it's shown ("dB": as it is; "%": ×100; "ratio": n:1).
pub struct Knob {
    pub key: &'static str,
    pub name: String,
    pub at: f64,
    pub lo: f64,
    pub hi: f64,
    pub step: f64,
    pub unit: &'static str,
}

/// A profile's sliders, one for each value it really has, each at its own built-in value (none for Off).
pub fn knobs(name: &str) -> Vec<Knob> {
    let Some(l) = look(name) else { return Vec::new() };
    let mut v = Vec::new();
    for (i, e) in l.eq.iter().enumerate().filter(|(_, e)| e.3 != 0.) {
        let n = match (e.0, e.1) {
            (0, _) => "Bass",
            (2, _) => "Treble",
            (_, f) if f < 1500. => "Voices",
            (_, f) if f < 2500. => "Voices and footsteps",
            _ => "Sharpness",
        };
        v.push(Knob { key: ["eq0", "eq1", "eq2"][i], name: n.into(), at: e.3 as f64, lo: -12., hi: 6., step: 0.5, unit: "dB" });
    }
    v.push(Knob { key: "level", name: "Level".into(), at: l.level, lo: -15., hi: 0., step: 0.5, unit: "dB" });
    v.push(Knob { key: "even", name: "Evenness".into(), at: l.ratio, lo: 1., hi: 10., step: 0.1, unit: "ratio" });
    v.push(Knob { key: "width", name: "Width".into(), at: l.width, lo: 0., hi: 1., step: 0.01, unit: "%" });
    v.push(Knob { key: "peaks", name: "Peaks".into(), at: l.ceil, lo: 0.1, hi: 1., step: 0.01, unit: "%" });
    v
}

// a profile's look with the user's moved values in place of its own (each kept within its slider's range)
fn tuned(name: &str, tune: &[(String, f64)]) -> Option<Look> {
    let mut l = look(name)?;
    let ks = knobs(name);
    for (k, x) in tune {
        let Some(kn) = ks.iter().find(|n| n.key == k) else { continue };
        let x = x.clamp(kn.lo, kn.hi);
        match kn.key {
            "eq0" => l.eq[0].3 = x as f32,
            "eq1" => l.eq[1].3 = x as f32,
            "eq2" => l.eq[2].3 = x as f32,
            "level" => l.level = x,
            "even" => l.ratio = x,
            "width" => l.width = x,
            _ => l.ceil = x,
        }
    }
    Some(l)
}

// ---- the sound of other programs (Windows' audio sessions' peak meters), for Gaming to duck under: 0…1 ----
static OTHERS: AtomicU32 = AtomicU32::new(0);
static WATCH: AtomicBool = AtomicBool::new(false);

pub fn others() -> f32 {
    f32::from_bits(OTHERS.load(Relaxed))
}

#[cfg(windows)]
fn watch() {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::{eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            let me = std::process::id();
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if !WATCH.load(Relaxed) {
                        OTHERS.store(0, Relaxed);
                        continue;
                    }
                    // (the default speakers' sessions, looked at afresh each time: one opens or closes any moment)
                    let peak = (|| -> windows::core::Result<f32> {
                        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
                        let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
                        let list = mgr.GetSessionEnumerator()?;
                        let mut top = 0f32;
                        for i in 0..list.GetCount()? {
                            let s = list.GetSession(i)?;
                            if s.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()).is_ok_and(|p| p == me) {
                                continue;
                            }
                            if let Ok(m) = s.cast::<IAudioMeterInformation>() {
                                top = top.max(m.GetPeakValue().unwrap_or(0.));
                            }
                        }
                        Ok(top)
                    })();
                    OTHERS.store(peak.unwrap_or(0.).to_bits(), Relaxed);
                }
            }
        });
    });
}

#[cfg(not(windows))]
fn watch() {} // (ponytail: ducking is Windows' only; elsewhere Gaming is the curve and the compressor alone)

struct Profile {
    bq: [Bq; 3],
    look: Option<Look>,
    env: f64,   // (the compressor's reduction, dB)
    duck: f64,  // (1, or lower while others are heard)
    width: f64, // (eased)
    lv: f64,    // (the level, eased: a slider moved never clicks)
    cl: f64,    // (the ceiling, eased)
    fs: f64,
}

impl Profile {
    fn new(fs: f64) -> Self {
        Profile { bq: Default::default(), look: None, env: 0., duck: 1., width: 1., lv: 0., cl: 1., fs }
    }
    fn set(&mut self, name: &str, tune: &[(String, f64)]) {
        self.tune(name, tune);
        if let Some(l) = &self.look {
            (self.lv, self.cl) = (l.level, l.ceil);
        }
        WATCH.store(self.look.as_ref().is_some_and(|l| l.duck), Relaxed);
        if WATCH.load(Relaxed) {
            watch();
        }
    }
    // its values moved (or set): the filters' curves in place (their state kept), the level and ceiling eased to
    fn tune(&mut self, name: &str, tune: &[(String, f64)]) {
        self.look = tuned(name, tune);
        if let Some(l) = &self.look {
            for (b, e) in self.bq.iter_mut().zip(l.eq) {
                b.set(e.0, e.1, e.2, e.3, self.fs as f32);
            }
        }
    }
    #[inline]
    fn run(&mut self, l: f64, r: f64) -> (f64, f64) {
        let Some(k) = &self.look else { return (l, r) };
        let mut x = [l as f32, r as f32];
        for b in self.bq.iter_mut() {
            x = b.run(x);
        }
        let (mut l, mut r) = (x[0] as f64, x[1] as f64);
        // (the compressor: the louder of the two, its reduction eased in over 5 ms and out over 250 ms)
        let lvl = 20. * l.abs().max(r.abs()).max(1e-9).log10();
        let want = if lvl > k.thr { (k.thr - lvl) * (1. - 1. / k.ratio) } else { 0. };
        let c = 1. - (-1. / ((if want < self.env { 0.005 } else { 0.25 }) * self.fs)).exp();
        self.env += (want - self.env) * c;
        // (the level, the duck — 0.5 s in, 2 s out, to half while another program's heard — the width)
        let td = if k.duck && others() > 0.04 { 0.5 } else { 1. };
        self.duck += (td - self.duck) * (1. - (-1. / ((if td < self.duck { 0.5 } else { 2. }) * self.fs)).exp());
        self.width += (k.width - self.width) * 0.0005;
        self.lv += (k.level - self.lv) * 0.0005;
        self.cl += (k.ceil - self.cl) * 0.0005;
        let g = 10f64.powf((self.env + self.lv) / 20.) * self.duck;
        let (m, s) = ((l + r) * 0.5, (l - r) * 0.5 * self.width);
        (l, r) = ((m + s) * g, (m - s) * g);
        // (no peaks: a soft ceiling that's only felt near it)
        let c = self.cl;
        let soft = |v: f64| if v.abs() < c * 0.6 { v } else { c * (v / c).tanh() };
        (soft(l), soft(r))
    }
}

// ---- all of it, in the engine's chain ----
pub struct Mood {
    fs: f64,
    pub set: Set,
    d: f64, // (drift, eased to)
    g: f32, // (its gain, now)
    dg: f32,
    cut: Bq,
    wet: f64, // (Dream's echo and low-pass, eased 0…1)
    rev: Reverb,
    lp: Bq,
    ring: usize, // (frames the echo's still heard for after Dream's let go)
    prof: Profile,
    was: Option<Profile>, // (the profile before, heard under the new one as it comes in: no click)
    xf: f64,
}

impl Mood {
    pub fn new(fs: f64) -> Self {
        let mut m = Mood { fs, set: Set::default(), d: 0., g: 1., dg: 0., cut: Bq::default(), wet: 0., rev: Reverb::new(fs), lp: Bq::default(), ring: 0, prof: Profile::new(fs), was: None, xf: 0. };
        m.lp.set(3, 8500., 0.6, 0., fs as f32);
        m
    }
    pub fn set(&mut self, s: &Set) {
        if s.profile != self.set.profile {
            // ponytail: a switch mid-crossing starts from the newer alone (a small step); keep three if that's heard
            let mut p = Profile::new(self.fs);
            p.set(&s.profile, &s.tune);
            let old = std::mem::replace(&mut self.prof, p);
            if old.look.is_some() || self.prof.look.is_some() {
                (self.was, self.xf) = (Some(old), 0.);
            }
        } else if s.tune != self.set.tune {
            self.prof.tune(&s.profile, &s.tune);
        }
        if s.snap {
            self.d = s.drift;
            self.g = drift_gain(s.drift);
        }
        self.set = s.clone();
    }
    /// The speed songs are read at, now.
    pub fn rate(&self) -> f64 {
        dream_rate(&self.set.dream) * drift_rate(self.d)
    }
    /// Anything at work (the master's ceiling is kept on while it is).
    pub fn active(&self) -> bool {
        self.d > 0.0005 || self.wet > 0. || self.ring > 0 || self.prof.look.is_some() || self.was.is_some() || self.set.drift > 0.
    }
    /// Once for each buffer of `n` frames: drift eased to (over 0.4 s), its gain ramped across the buffer, its cutoff set.
    pub fn block(&mut self, n: usize) {
        self.d += (self.set.drift - self.d) * (1. - (-(n as f64) / (0.4 * self.fs)).exp());
        if (self.d - self.set.drift).abs() < 1e-4 {
            self.d = self.set.drift;
        }
        let g = drift_gain(self.d);
        self.dg = (g - self.g) / n.max(1) as f32;
        self.cut.set(3, drift_cut(self.d), 0.707, 0., self.fs as f32);
    }
    #[inline]
    pub fn run(&mut self, l0: f64, r0: f64) -> (f64, f64) {
        let (mut l, mut r) = self.prof.run(l0, r0);
        // (a profile switched: the one before crossed into the new one over 50 ms)
        if let Some(o) = &mut self.was {
            let (ol, or) = o.run(l0, r0);
            self.xf = (self.xf + 1. / (0.05 * self.fs)).min(1.);
            (l, r) = (ol + (l - ol) * self.xf, or + (r - or) * self.xf);
            if self.xf >= 1. {
                self.was = None;
            }
        }
        // Dream's echo: in and out over 0.4 s, the tail left to ring out after
        let w_to = f64::from(self.set.dream == "Dream");
        let step = 1. / (0.4 * self.fs);
        self.wet = if self.wet < w_to { (self.wet + step).min(w_to) } else { (self.wet - step).max(w_to) };
        if self.wet > 0. {
            self.ring = (6. * self.fs) as usize;
        }
        if self.ring > 0 {
            let w = self.wet as f32;
            let x = [l as f32, r as f32];
            let y = self.lp.run(x);
            let d = [x[0] + (y[0] - x[0]) * w, x[1] + (y[1] - x[1]) * w];
            let (el, er) = self.rev.run(d[0], d[1]);
            // (the echo is let in with Dream, but what's already in it is heard to its end)
            let wet = (self.wet.max(0.1)) as f32 * 1.6;
            l = (d[0] * (1. - 0.25 * w) + el * wet) as f64;
            r = (d[1] * (1. - 0.25 * w) + er * wet) as f64;
            if self.wet <= 0. {
                self.ring -= 1;
            }
        }
        if self.d > 0.0005 || self.dg != 0. {
            let y = self.cut.run([l as f32, r as f32]);
            self.g += self.dg;
            (l, r) = ((y[0] * self.g) as f64, (y[1] * self.g) as f64);
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FS: f64 = 48_000.;

    fn rms(v: &[(f64, f64)]) -> f64 {
        (v.iter().map(|s| s.0 * s.0 + s.1 * s.1).sum::<f64>() / (2. * v.len().max(1) as f64)).sqrt()
    }
    fn db(x: f64) -> f64 {
        20. * x.max(1e-12).log10()
    }
    fn tone(f: f64, n: usize, a: f64) -> Vec<(f64, f64)> {
        (0..n).map(|i| { let v = (std::f64::consts::TAU * f * i as f64 / FS).sin() * a; (v, v) }).collect()
    }
    // a Mood run over a signal, in 512-frame buffers as the output asks
    fn render(m: &mut Mood, x: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        for c in x.chunks(512) {
            m.block(c.len());
            out.extend(c.iter().map(|s| m.run(s.0, s.1)));
        }
        out
    }
    fn mood(dream: &str, drift: f64, profile: &str) -> Mood {
        let mut m = Mood::new(FS);
        m.set(&Set { dream: dream.into(), drift, profile: profile.into(), snap: true, ..Default::default() });
        m
    }
    // the frequency of a mono sine, by its rising zero crossings
    fn freq(v: &[[f32; 2]]) -> f64 {
        let z: Vec<usize> = (1..v.len()).filter(|&i| v[i - 1][0] < 0. && v[i][0] >= 0.).collect();
        (z.len() - 1) as f64 * FS / (z[z.len() - 1] - z[0]) as f64
    }

    // the varispeed reads 0.85 of a second of song in a second, the pitch 0.85 of 440 Hz; at 1 it's the song itself
    #[test]
    fn varispeed_rate_and_pitch() {
        let src: Vec<[f32; 2]> = tone(440., 96_000, 0.5).iter().map(|s| [s.0 as f32; 2]).collect();
        let (mut b, mut out): (VecDeque<[f32; 2]>, Vec<[f32; 2]>) = (src.iter().copied().collect(), Vec::new());
        let mut v = Vari::new();
        v.rate = 0.85;
        let used = v.run(&mut b, 48_000, 0.85, false, FS, &mut out);
        assert!((used - 0.85 * 48_000.).abs() < 2., "used {used}");
        assert!((freq(&out) - 440. * 0.85).abs() < 1., "freq {}", freq(&out));
        let (mut b, mut out): (VecDeque<[f32; 2]>, Vec<[f32; 2]>) = (src.iter().copied().collect(), Vec::new());
        let mut v = Vari::new();
        v.run(&mut b, 1000, 1., false, FS, &mut out);
        assert!(out.iter().zip(&src).all(|(a, b)| a == b) && !v.active());
        // sped up: 1.2
        let (mut b, mut out): (VecDeque<[f32; 2]>, Vec<[f32; 2]>) = (src.iter().copied().collect(), Vec::new());
        let mut v = Vari::new();
        v.rate = 1.2;
        v.run(&mut b, 40_000, 1.2, false, FS, &mut out);
        assert!((freq(&out) - 528.).abs() < 1.5, "freq {}", freq(&out));
    }

    // the speed eases: a switch from 1 to 0.85 isn't a jump in the pitch, and eases back to the plain way through
    #[test]
    fn varispeed_eases_both_ways() {
        let src: Vec<[f32; 2]> = tone(440., 480_000, 0.5).iter().map(|s| [s.0 as f32; 2]).collect();
        let (mut b, mut out): (VecDeque<[f32; 2]>, Vec<[f32; 2]>) = (src.iter().copied().collect(), Vec::new());
        let mut v = Vari::new();
        v.run(&mut b, 24_000, 0.85, false, FS, &mut out); // (0.5 s in)
        assert!(v.active() && v.rate > 0.85 && v.rate < 1., "rate {}", v.rate);
        v.run(&mut b, 144_000, 0.85, false, FS, &mut out);
        assert!((v.rate - 0.85).abs() < 3e-3, "rate {}", v.rate);
        v.run(&mut b, 240_000, 1., false, FS, &mut out);
        assert!(!v.active());
        // (no frame jumps: the output never steps by more than a sine could)
        assert!(out.windows(2).all(|w| (w[1][0] - w[0][0]).abs() < 0.1));
    }

    // Dream: the echo's tail is still heard seconds after the sound stops, quieter and quieter, silent in the first
    // 30 ms (the pre-delay); with Dream off there's nothing
    #[test]
    fn dream_tail_rings_and_decays() {
        let mut m = mood("Dream", 0., "Off");
        let mut x = tone(300., 24_000, 0.4); // (half a second of sound, then nothing)
        x.extend(vec![(0., 0.); 48_000 * 8]);
        let y = render(&mut m, &x);
        let at = |s: f64, len: f64| rms(&y[(s * FS) as usize..((s + len) * FS) as usize]);
        let (t1, t3, t6) = (db(at(1., 0.25)), db(at(3., 0.25)), db(at(6., 0.25)));
        println!("dream tail: 1 s {t1:.1} dB, 3 s {t3:.1} dB, 6 s {t6:.1} dB; the sound {:.1} dB", db(rms(&y[..24_000])));
        assert!(t1 > -45. && t3 > -75., "the tail is long: {t1} {t3}");
        assert!(t1 > t3 && t3 > t6 + 5., "and decays: {t1} {t3} {t6}");
        // the pre-delay: with an impulse the wet side is silent for the first ~40 ms
        let mut m = mood("Dream", 0., "Off");
        let mut imp = vec![(0., 0.); 4800];
        imp[0] = (0.5, 0.5);
        let y = render(&mut m, &imp);
        assert!(y[1500..1900].iter().all(|s| s.0.abs() < 0.2 * 0.5 * 1.2) && y[2200..4800].iter().any(|s| s.0.abs() > 1e-4));
        let mut off = mood("Off", 0., "Off");
        let y = render(&mut off, &x);
        assert!(rms(&y[(3. * FS) as usize..(3.25 * FS) as usize]) < 1e-9);
        // darker: a 12 kHz tone comes out well under a 300 Hz one
        let (mut a, mut b) = (mood("Dream", 0., "Off"), mood("Dream", 0., "Off"));
        let (hi, lo) = (render(&mut a, &tone(12000., 48_000, 0.3)), render(&mut b, &tone(300., 48_000, 0.3)));
        assert!(db(rms(&hi[24_000..])) < db(rms(&lo[24_000..])) - 3.);
    }

    // Dream switched on and off never clicks: no step in the output bigger than the input's own
    #[test]
    fn dream_switch_is_smooth() {
        let mut m = mood("Off", 0., "Off");
        let x = tone(220., 96_000, 0.4);
        let mut y = render(&mut m, &x[..32_000]);
        m.set(&Set { dream: "Dream".into(), ..m.set.clone() });
        y.extend(render(&mut m, &x[32_000..64_000]));
        m.set(&Set { dream: "Off".into(), ..m.set.clone() });
        y.extend(render(&mut m, &x[64_000..]));
        let step = y.windows(2).map(|w| (w[1].0 - w[0].0).abs()).fold(0., f64::max);
        assert!(step < 0.2, "step {step}");
    }

    // Drift off: the level falls, the top goes first, and at 1 it's silent; at 0 it's the sound untouched
    #[test]
    fn drift_softer_darker() {
        let hi = tone(8000., 48_000, 0.5);
        let mut m = mood("Off", 0., "Off");
        let a = db(rms(&render(&mut m, &hi)[24_000..]));
        let mut m = mood("Off", 0.5, "Off");
        let (h5, l5) = (db(rms(&render(&mut m, &hi)[24_000..])), db(rms(&render(&mut mood("Off", 0.5, "Off"), &tone(200., 48_000, 0.5))[24_000..])));
        let mut m = mood("Off", 1., "Off");
        let silent = db(rms(&render(&mut m, &tone(200., 48_000, 0.5))[24_000..]));
        println!("drift: whole {a:.1} dB, half: 8 kHz {h5:.1} dB / 200 Hz {l5:.1} dB, gone {silent:.1} dB");
        assert!(a > -10. && h5 < a - 12. && l5 > h5 + 6. && silent < -90.);
        // (and the speed: slower, never below 0.75)
        assert!(drift_rate(0.) == 1. && (drift_rate(1.) - 0.75).abs() < 1e-9);
        // (eased: from 0 to 1 the level never falls in a step)
        let mut m = mood("Off", 0., "Off");
        m.set(&Set { drift: 1., snap: false, ..m.set.clone() });
        let y = render(&mut m, &tone(200., 96_000, 0.5));
        let step = y.windows(2).map(|w| (w[1].0 - w[0].0).abs()).fold(0., f64::max);
        assert!(step < 0.1 && rms(&y[90_000..]) < rms(&y[..6_000]) * 0.1, "step {step}, end {} start {}", rms(&y[90_000..]), rms(&y[..6_000]));
    }

    // the profiles' curves: Gaming dips 1–4 kHz under the bass; Sleeping is dark, quieter and narrower; Focus and Work
    // are even; all never past their ceiling
    #[test]
    fn profile_curves() {
        let lvl = |p: &str, f: f64| db(rms(&render(&mut mood("Off", 0., p), &tone(f, 48_000, 0.02))[24_000..]));
        let (g100, g2k, g8k) = (lvl("Gaming", 100.), lvl("Gaming", 2000.), lvl("Gaming", 8000.));
        let (s200, s8k) = (lvl("Sleeping", 200.), lvl("Sleeping", 8000.));
        let (f1k, f100) = (lvl("Focus", 1200.), lvl("Focus", 100.));
        println!("gaming 100 Hz {g100:.1} | 2 kHz {g2k:.1} | 8 kHz {g8k:.1}; sleeping 200 Hz {s200:.1} | 8 kHz {s8k:.1}; focus 1.2k {f1k:.1} | 100 {f100:.1}; plain {:.1}", lvl("Off", 2000.));
        assert!(g2k < g100 - 3. && g2k < g8k - 2. && g100 < lvl("Off", 100.) - 4.);
        assert!(s8k < s200 - 8. && s200 < lvl("Off", 200.) - 7.);
        assert!(f1k < f100 - 2. && f1k > lvl("Off", 1200.) - 7.);
        // no peaks: a loud tone stays under each ceiling (once crossed into it from Off: 50 ms)
        for (p, c) in [("Gaming", 0.8), ("Sleeping", 0.35), ("Focus", 0.6), ("Work", 0.5)] {
            let y = render(&mut mood("Off", 0., p), &tone(1000., 48_000, 1.));
            assert!(y[2_400..].iter().all(|s| s.0.abs() <= c + 1e-6), "{p}");
        }
        // narrower: a side-only signal comes out quieter than a centre one at Sleeping, the same level in
        let side: Vec<(f64, f64)> = tone(500., 96_000, 0.1).iter().map(|s| (s.0, -s.1)).collect();
        let (cen, sid) = (rms(&render(&mut mood("Off", 0., "Sleeping"), &tone(500., 96_000, 0.1))[60_000..]), rms(&render(&mut mood("Off", 0., "Sleeping"), &side)[60_000..]));
        assert!(sid < cen * 0.7, "{sid} {cen}");
        // compressed: a loud and a quiet tone come closer together than they went in
        let (q, l) = (db(rms(&render(&mut mood("Off", 0., "Work"), &tone(500., 48_000, 0.1))[24_000..])), db(rms(&render(&mut mood("Off", 0., "Work"), &tone(500., 48_000, 0.4))[24_000..])));
        assert!(l - q < db(0.4) - db(0.1) - 3., "{l} {q}");
    }

    // the profiles at their built-in values sound exactly as before the sliders came (the same samples, bit for bit)
    #[test]
    fn profile_builtin_unchanged() {
        let x: Vec<(f64, f64)> = (0..48_000).map(|i| { let t = i as f64 / FS; let m = 0.3 * (std::f64::consts::TAU * 100. * t).sin() + 0.2 * (std::f64::consts::TAU * 2000. * t).sin() + 0.4 * (std::f64::consts::TAU * 8000. * t).sin(); let s = 0.2 * (std::f64::consts::TAU * 500. * t).sin(); (m + s, m - s) }).collect();
        for p in ["Gaming", "Sleeping", "Focus", "Work"] {
            let y = render(&mut mood("Off", 0., p), &x);
            let sum: f64 = y.iter().enumerate().map(|(i, s)| (s.0 * 3. + s.1) * (1. + (i % 7) as f64)).sum();
            let gold = [367.7031414573828, 395.2555436645447, 361.26655959898477, 383.17661553665494][["Gaming", "Sleeping", "Focus", "Work"].iter().position(|q| *q == p).unwrap()];
            // (Gaming ducks under other programs' sound: this computer playing something then, its sum may differ)
            assert!(sum == gold || (p == "Gaming" && others() > 0.), "{p} {sum:?}");
            // the same values given as moved ones: the very same
            let tune = knobs(p).iter().map(|k| (k.key.to_string(), k.at)).collect();
            let mut m = Mood::new(FS);
            m.set(&Set { dream: "Off".into(), profile: p.into(), tune, snap: true, ..Default::default() });
            let z = render(&mut m, &x);
            assert!(z == y || p == "Gaming", "{p}");
        }
    }

    // a slider moved changes the sound (and live, with no click); each knob its own; Off has none
    #[test]
    fn profile_tune_moves() {
        assert!(knobs("Off").is_empty());
        let names: Vec<String> = knobs("Gaming").iter().map(|k| k.name.clone()).collect();
        assert_eq!(names, ["Voices and footsteps", "Sharpness", "Level", "Evenness", "Width", "Peaks"]);
        assert_eq!(knobs("Sleeping").iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["Treble", "Bass", "Sharpness", "Level", "Evenness", "Width", "Peaks"]);
        let lvl = |tune: Vec<(String, f64)>, f: f64| {
            let mut m = Mood::new(FS);
            m.set(&Set { dream: "Off".into(), profile: "Work".into(), tune, snap: true, ..Default::default() });
            db(rms(&render(&mut m, &tone(f, 48_000, 0.02))[24_000..]))
        };
        let t = |k: &str, v: f64| vec![(k.to_string(), v)];
        assert!(lvl(t("level", -12.), 500.) < lvl(vec![], 500.) - 5.);
        assert!(lvl(t("eq2", 4.), 9000.) > lvl(vec![], 9000.) + 4.); // (Work's treble shelf, up)
        assert!(lvl(t("eq1", -10.), 60.) < lvl(vec![], 60.) - 6.); // (its bass, down)
        // moved while playing: no step much bigger than the tone's own
        let mut m = mood("Off", 0., "Work");
        let x = tone(220., 96_000, 0.4);
        let mut y = render(&mut m, &x[..24_000]);
        for (k, (key, v)) in [("level", -15.), ("eq0", 6.), ("peaks", 0.2), ("width", 0.)].iter().enumerate() {
            let mut tune = m.set.tune.clone();
            tune.push((key.to_string(), *v));
            m.set(&Set { tune, ..m.set.clone() });
            y.extend(render(&mut m, &x[24_000 + 18_000 * k..24_000 + 18_000 * (k + 1)]));
        }
        let step = y.windows(2).map(|w| (w[1].0 - w[0].0).abs()).fold(0., f64::max);
        assert!(step < 0.03, "step {step}");
    }

    // a profile switched on, to another and off never clicks: no step in the output much bigger than the input's own
    #[test]
    fn profile_switch_is_smooth() {
        let mut m = mood("Off", 0., "Off");
        let x = tone(220., 128_000, 0.4);
        let mut y = render(&mut m, &x[..32_000]);
        for (k, p) in ["Sleeping", "Gaming", "Off"].iter().enumerate() {
            m.set(&Set { profile: p.to_string(), ..m.set.clone() });
            y.extend(render(&mut m, &x[32_000 * (k + 1)..32_000 * (k + 2)]));
        }
        let step = y.windows(2).map(|w| (w[1].0 - w[0].0).abs()).fold(0., f64::max);
        assert!(step < 0.03, "step {step}");
    }
}
