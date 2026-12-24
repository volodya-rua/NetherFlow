// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The sound tools: Crossfeed, Clarity, Loudness at low volume and Night mode. Each is eased in and out, never a click;
// let go, each is the sound itself, and while it rests it isn't run (busy: false) — turned on again, it starts clean,
// nothing of the song from when it was last on. Each is made to be heard the moment it's on, on any song at any volume
// (the researchers' specs of 23 Dec): what each does and why is told at each.
use super::{Biq, Fft, Glide, TAU};

impl Biq {
    // a shelf with the cookbook's slope S (1: as set() has it, the browser's own); low or high
    pub(crate) fn shelf(&mut self, low: bool, f: f64, s: f64, db: f64, fs: f64) {
        let a = 10f64.powf(db / 40.);
        let (sn, c) = (TAU * f.min(fs * 0.49) / fs).sin_cos();
        let sq = a.sqrt() * sn * ((a + 1. / a) * (1. / s - 1.) + 2.).sqrt();
        let (b0, b1, b2, a0, a1, a2) = if low {
            (a * ((a + 1.) - (a - 1.) * c + sq), 2. * a * ((a - 1.) - (a + 1.) * c), a * ((a + 1.) - (a - 1.) * c - sq), (a + 1.) + (a - 1.) * c + sq, -2. * ((a - 1.) + (a + 1.) * c), (a + 1.) + (a - 1.) * c - sq)
        } else {
            (a * ((a + 1.) + (a - 1.) * c + sq), -2. * a * ((a - 1.) + (a + 1.) * c), a * ((a + 1.) + (a - 1.) * c - sq), (a + 1.) - (a - 1.) * c + sq, 2. * ((a - 1.) - (a + 1.) * c), (a + 1.) - (a - 1.) * c - sq)
        };
        self.b = [b0 / a0, b1 / a0, b2 / a0];
        self.a = [a1 / a0, a2 / a0];
    }
    // a first-order filter: b0 + b1 z^-1 over 1 + a1 z^-1
    pub(crate) fn first(&mut self, b0: f64, b1: f64, a1: f64) {
        (self.b, self.a) = ([b0, b1, 0.], [a1, 0.]);
    }
}

// (a one-pole's step for a time constant, at a rate)
pub(super) fn k(tau: f64, rate: f64) -> f64 {
    1. - (-1. / (tau * rate)).exp()
}
fn db(p: f64) -> f64 {
    10. * (p + 1e-20).log10()
}
// two filters, one after the other
#[inline]
pub(super) fn two(b: &mut [Biq], x: f64, ch: usize) -> f64 {
    let y = b[0].run(x, ch);
    b[1].run(y, ch)
}
// a band: a high-pass, then a low-pass (Q 0.707 each)
fn band(lo: f64, hi: f64, sr: f64) -> [Biq; 2] {
    let (mut h, mut l) = (Biq::default(), Biq::default());
    h.set(4, lo, -3.01, 0., sr);
    l.set(3, hi, -3.01, 0., sr);
    [h, l]
}
// BS.1770's K-weighting (loudness as the ear weighs it): its shelf over 1.7 kHz, the lowest bass let go
pub(super) fn kweight(sr: f64) -> [Biq; 2] {
    let (mut s, mut h) = (Biq::default(), Biq::default());
    s.set(2, 1681.97, 1., 4., sr);
    h.set(4, 38.13, -6.02, 0., sr);
    [s, h]
}
// a compressor's soft knee: the gain (dB, never above 0) for a level `o` dB over the threshold, ratio r, knee k dB wide
fn knee(o: f64, r: f64, k: f64) -> f64 {
    if o <= -k / 2. { 0. } else if o >= k / 2. { -o * (1. - 1. / r) } else { -(1. - 1. / r) * (o + k / 2.) * (o + k / 2.) / (2. * k) }
}

// What a tool adds at the peaks (Loudness at low volume's bass, Singer close's voice), kept from the master: its peaks
// held under the master's ceiling by turning it all down a little, slowly (in over 0.2 s, back over 4 s, the peaks read
// over about 4 s). The master would otherwise duck the whole song with each kick or sung line; this way nothing pumps.
#[derive(Clone, Copy)]
pub(super) struct Guard {
    po: f64,
    pub(super) g: f64,
    kp: f64,
    ka: f64,
    kr: f64,
    pub(super) c: f64,
}

impl Guard {
    pub(super) fn new(sr: f64) -> Self {
        Self { po: 0., g: 1., kp: (-1. / (4. * sr)).exp(), ka: k(0.2, sr), kr: k(4., sr), c: 0.966 }
    }
    // (the master's ceiling, as the booster after it leaves it: -0.3 dBFS, -1 dBFS boosted)
    pub(super) fn ceiling(&mut self, boost: f64) {
        self.c = if boost > 1.001 { 0.891 / boost } else { 0.966 };
    }
    // what the tool gives (o): how much to turn it down now; let go quickly when `quick`
    #[inline]
    pub(super) fn gain(&mut self, o: (f64, f64), quick: bool) -> f64 {
        self.po = o.0.abs().max(o.1.abs()).max(self.po * self.kp);
        let want = if self.po > self.c { self.c / self.po } else { 1. };
        self.g += (want - self.g) * if want < self.g || quick { self.ka } else { self.kr };
        if want >= 1. && self.g > 1. - 1e-6 {
            self.g = 1.; // (at rest exactly: the tool let go is the song itself)
        }
        self.g
    }
}

// Turning on and off a tool that's late by a delay of its own (Night mode's look-ahead, Singer close's STFT): what it
// holds filled first (wait), then the song moved over from as it comes to as late as the tool (lag: 15 ms), then the tool
// faded in against that late song (mix); off, the other way round. Never the song against itself late for longer than
// that short move: no echo, no repeat, no skip.
#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub(super) on: bool,
    pub(super) wait: usize,
    fill: usize,
    pub(super) lag: f64,
    pub(super) mix: f64,
    ls: f64,
    ms: f64,
}

impl Edge {
    pub fn new(fill: usize, mix_s: f64, sr: f64) -> Self {
        Self { on: false, wait: 0, fill, lag: 0., mix: 0., ls: 1. / (0.015 * sr), ms: 1. / (mix_s * sr) }
    }
    // true: it was resting — start it clean
    pub fn set(&mut self, on: bool) -> bool {
        let fresh = on && !self.busy();
        if fresh {
            self.wait = self.fill;
        }
        self.on = on;
        fresh
    }
    pub fn busy(&self) -> bool {
        self.on || self.lag > 0. || self.mix > 0.
    }
    pub fn warming(&self) -> bool {
        self.wait > 0
    }
    // this sample's (lag, mix): the song late by lag (0 as it comes, 1 as late as the tool), the tool's own by mix
    #[inline]
    pub fn step(&mut self) -> (f64, f64) {
        if self.on {
            if self.wait > 0 {
                self.wait -= 1;
            } else if self.lag < 1. {
                self.lag = (self.lag + self.ls).min(1.);
            } else {
                self.mix = (self.mix + self.ms).min(1.);
            }
        } else if self.mix > 0. {
            self.mix = (self.mix - self.ms).max(0.);
        } else {
            self.lag = (self.lag - self.ls).max(0.);
        }
        (self.lag, self.mix)
    }
}

// ---- Crossfeed: each ear hears the other side too, as from speakers. Anything in the middle (the voice, the kick, the
// bass) passes exactly as it was; only how far apart the two sides are changes, and never further apart than they were.
// The far side's share: a low-pass at 700 Hz (the head's shade) and as much again flat up to the top, so the whole
// sound comes in from the sides, not only its lows (modern songs' lows are in the middle already: a lows-only crossfeed
// changed nothing). Light: the far ear 9.6 dB under the near one low down, 14 dB up top; Strong: 4.5 and 10.6 dB.
// What it takes from the sides given back as a touch of level (0.5 and 0.7 dB), so it's never heard as quieter ----
pub struct Cross {
    lo: f64,
    a: f64,
    g1: Glide,
    g3: Glide,
    mk: Glide,
}

impl Cross {
    pub fn new(sr: f64) -> Self {
        Self { lo: 0., a: 1. - (-TAU * 700. / sr).exp(), g1: Glide::new(0., 0.05, sr), g3: Glide::new(0., 0.05, sr), mk: Glide::new(1., 0.05, sr) }
    }
    pub fn set(&mut self, v: &str) {
        let (g1, g3, mk) = match v { "Strong" => (0.155, 0.22, 0.7), "Light" => (0.09, 0.16, 0.5), _ => (0., 0., 0.) };
        if g1 > 0. && !self.busy() {
            self.lo = 0.;
        }
        (self.g1.to, self.g3.to, self.mk.to) = (g1, g3, 10f64.powf(mk / 20.));
    }
    pub fn busy(&self) -> bool {
        !(self.g1.at(0.) && self.g3.at(0.) && self.mk.at(1.))
    }
    #[inline]
    pub fn run(&mut self, l: f64, r: f64) -> (f64, f64) {
        let d = r - l;
        self.lo += (d - self.lo) * self.a;
        if self.lo.abs() < 1e-30 {
            self.lo = 0.; // (never left to decay into denormals)
        }
        let y = self.g1.next() * self.lo + self.g3.next() * d;
        let mk = self.mk.next();
        ((l + y) * mk, (r - y) * mk)
    }
}

// ---- Clarity: the air up top that streaming squeezes out, back. A gentle tilt (a first-order shelf from about 6 kHz,
// 7 dB at the very top: +2 dB at 4 kHz, +4.6 at 8, +6.6 at 16) and the song's own 2.5-10 kHz made again an octave up
// (squared, each note's double: nothing made below or between), kept over 5 kHz — and where a stream's top was cut
// off (a cliff found over 10 kHz), that made part lifted over the cliff, so what was cut comes back. Kept clean: a
// bright song gets less (down to 0.7), an 's' less (down to 0.4), a quiet part none (no hiss made of hiss), all read
// from the song's own level so it's the same at any volume; and what it adds never takes a peak past +1 dBFS, so the
// master never has to duck the song much for it. Both ears the same, so nothing in the picture moves ----
pub struct Clarity {
    tilt: Biq,
    tilt_db: f64,
    bp: [Biq; 2],
    hp4: [Biq; 2],
    fill: Biq,
    fill_db: Glide,
    fill_hz: f64,
    fill_to_hz: f64,
    e: [f64; 2],
    ke: f64,
    det: [[Biq; 2]; 4], // (the weight's bands, on the song's own level: 8-16 kHz, 1-4 kHz, 4.5-10 kHz, 0.2-4.5 kHz)
    acc: [f64; 4],
    nb: usize,
    f816: f64,
    f14: f64,
    hf: f64,
    mf: f64,
    lvl: f64,
    w: f64,
    kb: [f64; 8], // (each block's steps: 3 s; 1 ms, 60 ms; 5 ms, 300 ms; 2 ms, 30 ms)
    head: f64,
    kh: f64,
    t: Glide,
    // (the edge: the song's top, power by band over about 3 s, looked at every half second)
    fft: Fft,
    win: Vec<f64>,
    ring: Vec<f64>,
    ri: usize,
    re: Vec<f64>,
    im: Vec<f64>,
    pw: Vec<f64>,
    hops: u32,
    pub vol: f64,   // (the volume: the song's own level read, the same at any volume)
    pub boost: f64, // (the booster after it: what it adds kept under +1 dBFS after that too)
    pub high: f64,  // (Loudness at low volume's lift up top, dB: the tilt less by half of it)
    sr: f64,
    n: u32,
}

impl Clarity {
    const N: usize = 1024;
    const B: usize = 32; // (the weight's block: 0.67 ms)
    pub fn new(sr: f64) -> Self {
        let mut hp4 = [Biq::default(); 2];
        hp4[0].set(4, 5000., 20. * 0.5412f64.log10(), 0., sr);
        hp4[1].set(4, 5000., 20. * 1.3066f64.log10(), 0., sr);
        let bk = |tau: f64| k(tau, sr / Self::B as f64);
        let mut c = Self {
            tilt: Biq::default(),
            tilt_db: f64::NAN,
            bp: band(2500., 10000., sr),
            hp4,
            fill: Biq::default(),
            fill_db: Glide::new(0., 0.33, sr),
            fill_hz: 16000.,
            fill_to_hz: 16000.,
            e: [0.; 2],
            ke: k(0.002, sr),
            det: [band(8000., 16000., sr), band(1000., 4000., sr), band(4500., 10000., sr), band(200., 4500., sr)],
            acc: [0.; 4],
            nb: 0,
            f816: 0.,
            f14: 0.,
            hf: 0.,
            mf: 0.,
            lvl: 0.,
            w: 0.,
            kb: [bk(3.), bk(0.001), bk(0.06), bk(0.005), bk(0.3), bk(0.002), bk(0.03), 0.],
            head: 1.,
            kh: k(0.02, sr),
            t: Glide::new(0., 0.05, sr),
            fft: Fft::new(Self::N),
            win: (0..Self::N).map(|i| 0.5 - 0.5 * (TAU * i as f64 / Self::N as f64).cos()).collect(),
            ring: vec![0.; Self::N],
            ri: 0,
            re: vec![0.; Self::N],
            im: vec![0.; Self::N],
            pw: Vec::new(),
            hops: 0,
            vol: 1.,
            boost: 1.,
            high: 0.,
            sr,
            n: 0,
        };
        c.fill.shelf(false, c.fill_hz, 1., 0., sr); // (flat till a cliff's found)
        c.coefs();
        c
    }
    pub fn set(&mut self, on: bool) {
        if on && !self.busy() {
            let (vol, boost, high) = (self.vol, self.boost, self.high);
            *self = Self { vol, boost, high, ..Self::new(self.sr) };
        }
        self.t.to = if on { 1. } else { 0. };
    }
    pub fn busy(&self) -> bool {
        !self.t.at(0.)
    }
    // (the tilt as it is now: 7 dB at the top, less half of Loudness at low volume's lift; the fill at its edge)
    fn coefs(&mut self) {
        let want = 7. - 0.5 * self.high;
        if (want - self.tilt_db).abs() > 0.01 || self.tilt_db.is_nan() {
            self.tilt_db = want;
            let (g, kk) = (10f64.powf(want / 20.), (std::f64::consts::PI * 6000f64.min(self.sr * 0.45) / self.sr).tan());
            let (r, a0) = (g.sqrt(), 1. / kk + g.sqrt());
            self.tilt.first(g * (1. / kk + 1. / r) / a0, g * (-1. / kk + 1. / r) / a0, (-1. / kk + r) / a0);
        }
        if !self.fill_db.at(self.fill_db.to) || self.fill_hz != self.fill_to_hz {
            self.fill_hz = self.fill_to_hz;
            self.fill.shelf(false, self.fill_hz, 1., self.fill_db.v, self.sr);
        }
    }
    // each block: the weight — how bright the song is already (8-16 kHz against 1-4 kHz over 3 s), how much of an 's'
    // there is now (4.5-10 kHz against 0.2-4.5 kHz), how loud it is (nothing under -62 dB, all from -48 dB)
    fn block(&mut self) {
        let n = self.nb as f64;
        let p = self.acc.map(|a| a / n);
        (self.acc, self.nb) = ([0.; 4], 0);
        let kb = self.kb;
        let follow = |v: &mut f64, x: f64, ka: f64, kr: f64| *v += (x - *v) * if x > *v { ka } else { kr };
        self.f816 += (p[0] - self.f816) * kb[0];
        self.f14 += (p[1] - self.f14) * kb[0];
        follow(&mut self.hf, p[2], kb[1], kb[2]);
        follow(&mut self.mf, p[3], kb[1], kb[2]);
        follow(&mut self.lvl, p[2] + p[3], kb[3], kb[4]);
        let bright = ((-6. - (db(self.f816) - db(self.f14))) / 8.).clamp(0.7, 1.);
        let sib = (1. - (db(self.hf) - db(self.mf) + 4.) / 12.).clamp(0.4, 1.);
        let gate = ((db(self.lvl) + 62.) / 14.).clamp(0., 1.);
        follow(&mut self.w, bright * sib * gate, kb[5], kb[6]);
    }
    // each hop (256): the song's power by band; every half second, where its top is cut off, if it is
    fn hop(&mut self) {
        let n = Self::N;
        for i in 0..n {
            self.re[i] = self.ring[(self.ri + i) % n] * self.win[i];
            self.im[i] = 0.;
        }
        self.fft.run(&mut self.re, &mut self.im, false);
        let kp = 1. - (-(n as f64 / 4.) / (3. * self.sr)).exp();
        let fresh = self.pw.is_empty();
        if fresh {
            self.pw = vec![0.; n / 2 + 1];
        }
        for (b, p) in self.pw.iter_mut().enumerate() {
            let x = self.re[b] * self.re[b] + self.im[b] * self.im[b];
            *p = if fresh { x } else { *p + (x - *p) * kp };
        }
        self.hops += 1;
        if self.hops % ((0.5 * self.sr / (n as f64 / 4.)).round() as u32).max(1) == 0 {
            let fc = self.edge();
            if (10000.0..19000.0).contains(&fc) && fc < self.sr * 0.45 {
                (self.fill_to_hz, self.fill_db.to) = (fc, 10.);
            } else {
                self.fill_db.to = 0.;
            }
        }
    }
    // the cliff: from 10 kHz up, the first band 20 dB over what's half a kHz above it, with nothing over that within
    // 18 dB of it — a codec's cut, never a song's own gentle roll-off. Where it is, half a kHz up (0: none)
    fn edge(&self) -> f64 {
        let (n, bw) = (self.pw.len(), self.sr / Self::N as f64);
        let l: Vec<f64> = self.pw.iter().map(|&p| db(p)).collect();
        let ls: Vec<f64> = (0..n).map(|b| { let (a, z) = (b.saturating_sub(1), (b + 1).min(n - 1)); l[a..=z].iter().sum::<f64>() / (z - a + 1) as f64 }).collect();
        let bk = (500. / bw).round() as usize;
        let from = (10000. / bw) as usize;
        for b in from.max(3)..n.saturating_sub(bk + 1) {
            let below = ls[b - 3..=b].iter().sum::<f64>() / 4.;
            let above = ls[b + bk - 2..=b + bk + 1].iter().sum::<f64>() / 4.;
            if below - above >= 20. && ls[b + bk..].iter().cloned().fold(f64::MIN, f64::max) < below - 18. {
                return b as f64 * bw + 500.;
            }
        }
        0.
    }
    #[inline]
    pub fn run(&mut self, l: f64, r: f64) -> (f64, f64) {
        let t = self.t.next();
        self.n += 1;
        if self.n % 64 == 0 {
            self.coefs();
        }
        self.fill_db.next();
        // (the detectors, on the song's own level)
        let m = (l + r) * 0.5 / self.vol.max(1e-4);
        for (i, b) in self.det.iter_mut().enumerate() {
            let y = two(b, m, 0);
            self.acc[i] += y * y;
        }
        self.nb += 1;
        if self.nb == Self::B {
            self.block();
        }
        self.ring[self.ri] = m;
        self.ri = (self.ri + 1) % Self::N;
        if self.ri % (Self::N / 4) == 0 {
            self.hop();
        }
        let (w, floor) = (self.w * t, 3.16e-4 * self.vol);
        let mut add = [0.; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let d = self.tilt.run(x, ch) - x;
            let s = two(&mut self.bp, x, ch);
            self.e[ch] += (s * s - self.e[ch]) * self.ke;
            let pk = (1.414 * self.e[ch].sqrt()).max(floor).max(1e-12);
            let u = 2. * (s / (2. * pk)).tanh();
            let exc = two(&mut self.hp4, u * u * pk, ch);
            add[ch] = w * (d + 0.35 * self.fill.run(exc, ch));
        }
        // (what it adds never takes a peak past +1 dBFS: held back at once, let go over 20 ms — both ears alike. Any lower
        // and a loud master would hardly get its top back; the master's limiter takes the last dB, under 1 dB more work)
        let c = 1.122 / self.boost.max(1.);
        let mut f = 1f64;
        for (x, a) in [(l, add[0]), (r, add[1])] {
            if x * a > 0. && (x + a).abs() > c {
                f = f.min(((c - x.abs()) / a.abs()).max(0.));
            }
        }
        self.head = if f < self.head { f } else { self.head + (f - self.head) * self.kh };
        (l + self.head * add[0], r + self.head * add[1])
    }
}

// ---- Loudness at low volume: quieter, the ear hears less bass and less top (ISO 226's equal-loudness curves), so both
// are given back: how far under the level songs are made at is the app's volume, the computer's own, and how quiet the
// song itself is — and 12 dB more, as nobody listens at full volume on everything (a DAC or speakers with their own
// knob tell the computer nothing): so it's heard at full volume too, more as the volume goes down. Bass up to 15 dB
// (a gentle shelf from 135 Hz), the top up to 6 dB (from 11 kHz); where there's no room for the bass (a loud song at
// full volume), the whole song a little down first, and more, slowly, if its bass would still reach the master: nothing
// pumps. Each change glides over 0.3 s, the song's
// quietness over about 5 s ----
pub struct LowVol {
    low: Biq,
    high: Biq,
    d: Glide,
    p: Glide,
    on: bool,
    pre: f64,
    kw: [Biq; 2],
    acc: f64,
    na: usize,
    sub: [f64; 4],
    si: usize,
    subs: usize,
    pa: f64,
    kq: f64,
    pub down: f64, // (how far down the volume is, dB: the app's and the computer's)
    pub app: f64,  // (… the app's alone: room the song has here)
    pub vol: f64,
    pub lift: f64,  // (its lift up top now, dB: Clarity tilts less by half of it)
    pub boost: f64, // (the booster after it: its bass kept from the master, there too)
    guard: Guard,
    sr: f64,
    n: u32,
}

impl LowVol {
    const BASE: f64 = 12.; // (dB: how far under the song's own level people listen, at full volume)
    pub fn new(sr: f64) -> Self {
        Self { low: Biq::default(), high: Biq::default(), d: Glide::new(0., 0.3, sr / 64.), p: Glide::new(0., 0.3, sr / 64.), on: false, pre: 1., kw: kweight(sr), acc: 0., na: 0, sub: [0.; 4], si: 0, subs: 0, pa: -1., kq: 1. - (-0.1f64 / 5.).exp(), down: 0., app: 0., vol: 1., lift: 0., boost: 1., guard: Guard::new(sr), sr, n: 63 }
    }
    pub fn set(&mut self, on: bool) {
        if on && !self.busy() {
            let (down, app, vol, boost) = (self.down, self.app, self.vol, self.boost);
            *self = Self { down, app, vol, boost, ..Self::new(self.sr) };
        }
        self.on = on;
    }
    pub fn busy(&self) -> bool {
        self.on || !self.d.at(0.) || !self.p.at(0.) || self.guard.g < 1.
    }
    // every 64 samples: the lift for how far down it's heard, glided
    fn control(&mut self) {
        let q = if self.pa > 0. { (-9. - (-0.691 + db(self.pa))).clamp(0., 12.) } else { 0. };
        let (d, p) = if self.on {
            let d = (Self::BASE + self.down + q).clamp(0., 40.);
            (d, (0.7 * (0.51 * d).min(15.) - (self.app + q)).clamp(0., 10.))
        } else {
            (0., 0.)
        };
        (self.d.to, self.p.to) = (d, p);
        let (mut d, mut p) = (self.d.next(), self.p.next());
        if !self.on && d < 0.05 && p < 0.05 {
            (self.d, self.p, d, p) = (Glide { v: 0., ..self.d }, Glide { v: 0., ..self.p }, 0., 0.); // (off: at rest, the song itself)
        }
        self.lift = (0.2 * d).min(6.);
        self.low.shelf(true, 135., 0.4, (0.51 * d).min(15.), self.sr);
        self.high.shelf(false, 11000., 1., self.lift, self.sr);
        self.pre = 10f64.powf(-p / 20.);
        self.guard.ceiling(self.boost);
    }
    #[inline]
    pub fn run(&mut self, l: f64, r: f64) -> (f64, f64) {
        // (the song's own loudness, as the ear weighs it: 400 ms blocks every 100 ms, silence and quiet bits left out)
        let v = self.vol.max(1e-4);
        let (a, b) = (two(&mut self.kw, l / v, 0), two(&mut self.kw, r / v, 1));
        self.acc += a * a + b * b;
        self.na += 1;
        if self.na as f64 >= 0.1 * self.sr {
            self.sub[self.si] = self.acc / self.na as f64;
            (self.si, self.acc, self.na, self.subs) = ((self.si + 1) % 4, 0., 0, self.subs + 1);
            if self.subs >= 4 {
                let pb = self.sub.iter().sum::<f64>() / 4.;
                let lb = -0.691 + db(pb);
                if lb > -70. && (self.pa < 0. || lb > -0.691 + db(self.pa) - 10.) {
                    self.pa = if self.pa < 0. { pb } else { self.pa + (pb - self.pa) * self.kq };
                }
            }
        }
        self.n += 1;
        if self.n % 64 == 0 {
            self.control();
        }
        let g = self.pre;
        let o = (self.high.run(self.low.run(l * g, 0), 0), self.high.run(self.low.run(r * g, 1), 1));
        let h = self.guard.gain(o, !self.on);
        (o.0 * h, o.1 * h)
    }
}

// ---- Night mode: loud parts down, quiet parts up, and the hits that make you jump softened — for late nights and
// trains. Three parts, all reading the song itself (the volume taken out: the same at any volume), each 5 ms ahead of
// what's heard so it moves just before a hit or an entrance:
// - the song brought toward one level, -16 LUFS (under the -14 songs are levelled to, so they come down too): three
//   quarters of the way there, 12 dB at most either way; a loud entrance caught within 20 ms, turned down over 0.15 s,
//   up over 2 s; near silence (under -45) left as it is, so no hiss is lifted;
// - the kick's and the bass's peaks (under 120 Hz) brought down over -22 dBFS, 4:1 — on a song whose bass itself is
//   far louder than that, its own level brought down 3 dB at most, only its peaks more: never all its bass (not an EQ);
// - whatever stands out over the song's own level up top (a snare, a clap, a hit) brought down, 6:1: the body of the
//   song untouched, on any master;
// then 3 dB of level back, its peaks kept under -1 dBTP (a bass-heavy loud song a little down, slowly). Held still
// through a pause's or play's fade ----
pub struct Night {
    kw: [Biq; 2],
    xo: [Biq; 4], // (the split at 120 Hz: two low-passes, two high-passes — together the song as it was, its phase turned)
    dl: Vec<[f64; 4]>,
    di: usize,
    ms_s: f64,
    ms_f: f64,
    plo: f64,
    pbl: f64, // (the bass's own level, over 1 s)
    pf: f64,
    pb: f64,
    sum: [f64; 4], // (while it fills: the song's power, to start from)
    g1: f64,
    glo: f64,
    ghi: f64,
    now: [f64; 3], // (the gains as linear now: low band, top, all — and their step per sample)
    step: [f64; 3],
    k: [f64; 4],   // (per sample: 0.4 s, 20 ms, 8 ms, 1 ms)
    kb: f64,       // (… 1 s)
    kc: [f64; 7],  // (each step of 16: 20 ms, 0.15 s, 2 s; 5 ms, 150 ms; 1 ms, 60 ms)
    edge: Edge,
    guard: Guard,
    sr: f64,
    n: u32,
    pub boost: f64, // (the booster after it: the peaks kept under -1.4 dBFS after it too)
    pub vol: f64,   // (the volume: the level the song comes at, taken out)
    pub hold: bool, // (a pause's or play's fade under way)
}

impl Night {
    const C: usize = 16; // (the gains worked out every 16 samples, eased between)
    pub fn new(sr: f64) -> Self {
        let mut xo = [Biq::default(); 4];
        for (i, b) in xo.iter_mut().enumerate() {
            b.set(if i < 2 { 3 } else { 4 }, 120., -3.01, 0., sr);
        }
        let kc = |tau: f64| k(tau, sr / Self::C as f64);
        let la = (0.005 * sr).round() as usize;
        Self {
            kw: kweight(sr),
            xo,
            dl: vec![[0.; 4]; la.max(1)],
            di: 0,
            ms_s: 0.,
            ms_f: 0.,
            plo: 0.,
            pbl: 0.,
            pf: 0.,
            pb: 0.,
            sum: [0.; 4],
            g1: 0.,
            glo: 0.,
            ghi: 0.,
            now: [1., 1., 10f64.powf(3. / 20.)],
            step: [0.; 3],
            k: [k(0.4, sr), k(0.02, sr), k(0.008, sr), k(0.001, sr)],
            kb: k(1., sr),
            kc: [kc(0.02), kc(0.15), kc(2.), kc(0.005), kc(0.15), kc(0.001), kc(0.06)],
            edge: Edge::new(la + (0.1 * sr) as usize, 0.1, sr), // (0.1 s of the song read first: its level, to start at)
            guard: Guard::new(sr),
            sr,
            n: 0,
            boost: 1.,
            vol: 1.,
            hold: false,
        }
    }
    pub fn set(&mut self, on: bool) {
        if on && !self.busy() {
            let (vol, hold, boost) = (self.vol, self.hold, self.boost);
            *self = Self { vol, hold, boost, ..Self::new(self.sr) };
        }
        self.edge.set(on);
    }
    pub fn busy(&self) -> bool {
        self.edge.busy()
    }
    // every 16 samples: the gains, from what the detectors read (dB), eased toward over the next 16
    fn control(&mut self) {
        let lv = |m: f64| -0.691 + db(m);
        let kc = self.kc;
        let l = lv(self.ms_s).max(lv(self.ms_f) - 8.);
        if l > -45. {
            let t = ((-16. - l) * 0.75).clamp(-12., 12.);
            self.g1 += (t - self.g1) * if t < self.g1 - 3. { kc[0] } else if t < self.g1 { kc[1] } else { kc[2] };
        }
        let t = knee((db(self.plo) + self.g1 + 22.).min(db(self.plo) - db(self.pbl) + 4.), 4., 6.);
        self.glo += (t - self.glo) * if t < self.glo { kc[3] } else { kc[4] };
        let t = knee(db(self.pf) - db(self.pb), 6., 4.);
        self.ghi += (t - self.ghi) * if t < self.ghi { kc[5] } else { kc[6] };
        let to = [10f64.powf(self.glo / 20.), 10f64.powf(self.ghi / 20.), 10f64.powf((self.g1 + 3.) / 20.)];
        for i in 0..3 {
            self.step[i] = (to[i] - self.now[i]) / Self::C as f64;
        }
    }
    #[inline]
    pub fn run(&mut self, l: f64, r: f64) -> (f64, f64) {
        let (lo, hi) = ([two(&mut self.xo[..2], l, 0), two(&mut self.xo[..2], r, 1)], [two(&mut self.xo[2..], l, 0), two(&mut self.xo[2..], r, 1)]);
        let warming = self.edge.warming();
        if !self.hold && self.vol > 1e-4 {
            let v = 1. / self.vol;
            let (kl, kr) = (two(&mut self.kw, l * v, 0), two(&mut self.kw, r * v, 1));
            let p = kl * kl + kr * kr;
            let g1 = self.now[2] * 0.70795; // (the level's gain now, the 3 dB back taken out)
            let (plo, phi) = ((lo[0] * lo[0] + lo[1] * lo[1]) * 0.5 * v * v, (hi[0] * hi[0] + hi[1] * hi[1]) * 0.5 * v * v * g1 * g1);
            self.ms_s += (p - self.ms_s) * self.k[0];
            self.ms_f += (p - self.ms_f) * self.k[1];
            self.plo += (plo - self.plo) * self.k[2];
            self.pbl += (plo - self.pbl) * self.kb;
            self.pf += (phi - self.pf) * self.k[3];
            self.pb += (phi - self.pb) * self.kb;
            if warming {
                self.sum = [self.sum[0] + p, self.sum[1] + phi, self.sum[2] + plo, self.sum[3] + 1.];
            } else if self.sum[3] > 0. {
                // (filled: the slow ones start from the song's level over that, not from silence — and the song at its
                // night level at once, not crept up to over seconds: heard the moment it's turned on)
                self.ms_s = self.sum[0] / self.sum[3];
                self.pbl = self.sum[2] / self.sum[3];
                let l = -0.691 + db(self.ms_s);
                if l > -45. {
                    self.g1 = ((-16. - l) * 0.75).clamp(-12., 12.);
                    self.now[2] = 10f64.powf((self.g1 + 3.) / 20.);
                }
                (self.pb, self.sum) = (self.sum[1] / self.sum[3] * 10f64.powf(self.g1 / 10.), [0.; 4]);
            }
            self.n += 1;
            if self.n % Self::C as u32 == 0 && !warming {
                self.control();
            }
        } else {
            self.step = [0.; 3];
        }
        for i in 0..3 {
            self.now[i] += self.step[i];
        }
        let o = self.dl[self.di];
        self.dl[self.di] = [lo[0], lo[1], hi[0], hi[1]];
        self.di = (self.di + 1) % self.dl.len();
        let (dry_l, dry_r) = (o[0] + o[2], o[1] + o[3]);
        let (lag, mix) = self.edge.step();
        if lag < 1. {
            return (l + lag * (dry_l - l), r + lag * (dry_r - r));
        }
        let [a, b, g] = self.now;
        let (pl, pr) = ((o[0] * a + o[2] * b) * g, (o[1] * a + o[3] * b) * g);
        // (its peaks kept under -1.4 dBFS — true peaks under -1 dBTP —, slowly, never left to the master)
        self.guard.c = 0.851 / self.boost.max(1.);
        let h = self.guard.gain((pl, pr), false);
        (dry_l + mix * (h * pl - dry_l), dry_r + mix * (h * pr - dry_r))
    }
}
