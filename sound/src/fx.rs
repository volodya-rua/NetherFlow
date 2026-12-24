// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The sound's effects, as the page's own sound graph has them (index.html: SPACE_WORKLET, SING_WORKLET, MASTER_WORKLET,
// makeCross, makeClarity, makeLowVol, makeNight), moved over line for line so they sound the same: what each does and
// why is told there. The browser's own nodes they're built from are as the browser makes them (its filters' formulas,
// its delay's interpolation, its compressor's make-up gain).
use std::f64::consts::PI;
const TAU: f64 = 2. * PI;
mod ears;
mod moves;
pub mod near;

// ---- an FFT of one size (the worklets' own: radix 2, in place; inv the inverse, unscaled) ----
pub struct Fft {
    n: usize,
    rev: Vec<usize>,
    wc: Vec<f64>,
    ws: Vec<f64>,
}

impl Fft {
    pub fn new(n: usize) -> Self {
        let bits = n.trailing_zeros();
        let rev = (0..n).map(|i| (0..bits).fold(0, |r, b| (r << 1) | ((i >> b) & 1))).collect();
        Self { n, rev, wc: (0..n / 2).map(|i| (TAU * i as f64 / n as f64).cos()).collect(), ws: (0..n / 2).map(|i| (TAU * i as f64 / n as f64).sin()).collect() }
    }
    pub fn run(&self, re: &mut [f64], im: &mut [f64], inv: bool) {
        let n = self.n;
        for i in 0..n {
            let j = self.rev[i];
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sg = if inv { 1. } else { -1. };
        let mut size = 2;
        while size <= n {
            let (half, step) = (size >> 1, n / size);
            for i in (0..n).step_by(size) {
                for j in 0..half {
                    let (a, b, k) = (i + j, i + j + half, j * step);
                    let (c, s) = (self.wc[k], sg * self.ws[k]);
                    let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            size <<= 1;
        }
    }
}

fn sqrt_hann(n: usize) -> Vec<f64> {
    (0..n).map(|i| (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()).sqrt()).collect()
}

// one frame of a short-time FFT, both ears at once (left real, right imaginary): the shared parts of Sing and Space
struct Stft {
    n: usize,
    h: usize,
    fft: Fft,
    win: Vec<f64>,
    xl: Vec<f64>,
    xr: Vec<f64>,
    al: Vec<f64>,
    ar: Vec<f64>,
    yl: Vec<f64>,
    yr: Vec<f64>,
    k: usize,
    re: Vec<f64>,
    im: Vec<f64>,
    el: Vec<f64>,
    er: Vec<f64>,
}

impl Stft {
    fn new(n: usize) -> Self {
        let (h, b) = (n / 4, n / 2 + 1);
        Self { n, h, fft: Fft::new(n), win: sqrt_hann(n), xl: vec![0.; n], xr: vec![0.; n], al: vec![0.; n], ar: vec![0.; n], yl: vec![0.; h], yr: vec![0.; h], k: 0, re: vec![0.; n], im: vec![0.; n], el: vec![0.; 2 * b], er: vec![0.; 2 * b] }
    }
    fn analyse(&mut self) {
        for i in 0..self.n {
            self.re[i] = self.xl[i] * self.win[i];
            self.im[i] = self.xr[i] * self.win[i];
        }
        self.fft.run(&mut self.re, &mut self.im, false);
    }
    // band k of each ear: (lr, li, rr, ri)
    #[inline]
    fn band(&self, k: usize) -> (f64, f64, f64, f64) {
        let j = (self.n - k) % self.n;
        let (zr, zi, yr, yi) = (self.re[k], self.im[k], self.re[j], self.im[j]);
        ((zr + yr) / 2., (zi - yi) / 2., (zi + yi) / 2., (yr - zr) / 2.)
    }
    fn synthesise(&mut self) {
        let (n, h, b) = (self.n, self.h, self.n / 2 + 1);
        self.el[1] = 0.;
        self.er[1] = 0.;
        self.el[2 * b - 1] = 0.;
        self.er[2 * b - 1] = 0.;
        for k in 0..b {
            let (a, bb, c, d) = (self.el[2 * k], self.el[2 * k + 1], self.er[2 * k], self.er[2 * k + 1]);
            self.re[k] = a - d;
            self.im[k] = bb + c;
            if k > 0 && k < b - 1 {
                self.re[n - k] = a + d;
                self.im[n - k] = c - bb;
            }
        }
        self.fft.run(&mut self.re, &mut self.im, true);
        let s = 0.5 / n as f64;
        for i in 0..n {
            self.al[i] += self.re[i] * self.win[i] * s;
            self.ar[i] += self.im[i] * self.win[i] * s;
        }
        self.yl.copy_from_slice(&self.al[..h]);
        self.yr.copy_from_slice(&self.ar[..h]);
        self.al.copy_within(h.., 0);
        self.ar.copy_within(h.., 0);
        self.al[n - h..].fill(0.);
        self.ar[n - h..].fill(0.);
        self.xl.copy_within(h.., 0);
        self.xr.copy_within(h.., 0);
    }
    // a sample in; the sample out (n later); true when a frame's due
    #[inline]
    fn push(&mut self, l: f64, r: f64) -> ((f64, f64), bool) {
        let k = self.k;
        self.xl[self.n - self.h + k] = l;
        self.xr[self.n - self.h + k] = r;
        let o = (self.yl[k], self.yr[k]);
        self.k += 1;
        let due = self.k == self.h;
        if due {
            self.k = 0;
        }
        (o, due)
    }
}

// ---- Sing's voice remover (SING_WORKLET) ----
pub struct Sing {
    s: Stft,
    s_ll: Vec<f64>,
    s_rr: Vec<f64>,
    s_x: Vec<f64>,
    s_m: Vec<f64>,
    band: Vec<f64>,
    a: f64,
    pub to: f64,
}

impl Sing {
    pub const N: usize = 2048;
    pub fn new(sr: f64) -> Self {
        let b = Self::N / 2 + 1;
        let band = (0..b)
            .map(|k| {
                let f = k as f64 * sr / Self::N as f64;
                if f < 90. { 0. } else if f < 150. { (f - 90.) / 60. } else if f < 18000. { 1. } else if f < 21000. { 1. - (f - 18000.) / 3000. } else { 0. }
            })
            .collect();
        Self { s: Stft::new(Self::N), s_ll: vec![0.; b], s_rr: vec![0.; b], s_x: vec![0.; b], s_m: vec![0.; b], band, a: 0., to: 0. }
    }
    fn frame(&mut self) {
        self.a += (self.to - self.a) * 0.3;
        let a = self.a;
        self.s.analyse();
        for k in 0..Self::N / 2 + 1 {
            let (lr, li, rr, ri) = self.s.band(k);
            self.s_ll[k] = 0.95 * self.s_ll[k] + 0.05 * (lr * lr + li * li);
            self.s_rr[k] = 0.95 * self.s_rr[k] + 0.05 * (rr * rr + ri * ri);
            self.s_x[k] = 0.95 * self.s_x[k] + 0.05 * (lr * rr + li * ri);
            let (cr, ci) = ((lr + rr) * 0.5, (li + ri) * 0.5);
            self.s_m[k] = 0.95 * self.s_m[k] + 0.05 * (cr * cr + ci * ci);
            let pc = self.s_x[k].min(self.s_ll[k]).min(self.s_rr[k]).max(0.);
            let w = (pc / (self.s_m[k] + 1e-20)).min(1.);
            let m = a * self.band[k] * w.powf(1.2);
            self.s.el[2 * k] = lr - m * cr;
            self.s.el[2 * k + 1] = li - m * ci;
            self.s.er[2 * k] = rr - m * cr;
            self.s.er[2 * k + 1] = ri - m * ci;
        }
        self.s.synthesise();
    }
    #[inline]
    pub fn run(&mut self, l: f64, r: f64) -> (f64, f64) {
        let (o, due) = self.s.push(l, r);
        if due {
            self.frame();
        }
        o
    }
}

// ---- 360 sound (SPACE_WORKLET) ----
#[derive(Clone, Copy)]
pub struct Mode {
    front: f64,
    amb: f64,
    wet: f64,
    decay: f64,
    damp: f64,
    turn: f64,
    low: f64,
    pan: f64,    // how much of the song the far ear loses on top of the head's shadow (1: all of it, at the side)
    spread: f64, // how far round the head the song's notes are fanned out, each band its own way (rad): wide on a mono song too
    head: f64,   // the whole head, for a song going round you (1): its time difference in every band, the outer ears' notches
                 // turning with it, its echoes duller at the far ear and its room's tail from its side
}

pub fn mode(name: &str) -> Option<Mode> {
    let m = |front, amb, wet, decay, damp, turn, low, pan, spread, head| Mode { front, amb, wet, decay, damp, turn, low, pan, spread, head };
    Some(match name {
        "Around" => m(60., 125., 0.5, 0.9, 7000., 0., 300., 0.7, 2.2, 0.),
        "Wide" => m(90., 145., 0.25, 0.35, 8000., 0., 300., 0.95, 1.1, 0.),
        "Hall" => m(40., 120., 0.65, 2.6, 4500., 0., 300., 0.5, 0.6, 0.),
        // (Orbit: the old app's, exactly — the user's "that shit was perfect" (23 Dec): the song's middle above 120 Hz going
        // round you once every 10 s through the old app's own ears (fx/ears.rs: its browser's, made once and kept), in its
        // room (MODES.Orbit's numbers; front and amb as the page had them, unused with its ears))
        "Orbit" => m(15., 60., 0.16, 0.8, 6500., 0.1, 120., 0., 0., 0.),
        // (moves.rs: Wander and Comet are turned by their own paths, the turn here only says they move; Ping-pong hops)
        "Wander" => m(15., 60., 0.58, 0.9, 6500., 0.1, 120., 0., 0., 1.),
        "Comet" => m(15., 60., 0.435, 0.7, 6500., 0.1, 120., 0., 0., 1.),
        "Ping-pong" => m(25., 90., 0.18, 0.5, 7000., 0., 300., 0.995, 0., 0.),
        _ => return None,
    })
}

const A_C: f64 = 0.0875 / 343.;
// (the head's shadow as a real head with its outer ears casts it: as a sphere this much wider — a sphere alone shades
// the far ear only in the top; a head does from the low middle up, about 5 dB at 500 Hz, 10 at 1 kHz, 16 from 4 kHz)
const SHADE: f64 = 1.8;
const E: usize = 9; // (each direction's numbers, ears())
const DIRS: usize = 256; // (the directions round the head with their numbers worked out: Space's pt)

// the outer ear's colour, by frequency: behind, duller (the top down to 15 dB, a little more round 1 kHz); in front, a
// little more presence round 4 kHz — and the sums that keep the level the same wherever the song is (pink noise's)
struct Colour {
    rc: Vec<f64>,
    fc: Vec<f64>,
    sum: [f64; 6],
}

impl Colour {
    fn new(sr: f64, n: usize) -> Self {
        let bump = |f: f64, at: f64, oct: f64| (-(f.max(1.) / at).log2().powi(2) / (2. * oct * oct)).exp();
        let (mut rc, mut fc, mut sum) = (vec![0.; n / 2 + 1], vec![0.; n / 2 + 1], [0.; 6]);
        for k in 0..rc.len() {
            let f = k as f64 * sr / n as f64;
            rc[k] = (1. - (1. - 10f64.powf(-15. / 20.)) * f * f / (f * f + 2800. * 2800.)) * (1. + (10f64.powf(2. / 20.) - 1.) * bump(f, 1100., 0.5)) - 1.;
            fc[k] = (10f64.powf(4. / 20.) - 1.) * bump(f, 3800., 0.6);
            if f >= 200. {
                let w = 1. / f;
                for (s, v) in sum.iter_mut().zip([1., rc[k], rc[k] * rc[k], fc[k], fc[k] * fc[k], rc[k] * fc[k]]) {
                    *s += w * v;
                }
            }
        }
        Self { rc, fc, sum }
    }
    // the level that keeps a sound this far behind and in front as loud as straight ahead with no colour
    fn keep(&self, back: f64, front: f64) -> f64 {
        let s = self.sum;
        (s[0] / (s[0] + 2. * back * s[1] + back * back * s[2] + 2. * front * s[3] + front * front * s[4] + 2. * back * front * s[5])).sqrt()
    }
}

// the head: a sound from angle th (0 in front, + to the right), into e at o — each ear's shadow (Brown and Duda's
// sphere), each ear's delay (Woodworth's), how far behind and how far in front it is (the outer ear's colour), the
// level that keeps it as loud, and each ear's share as the kind pans it (pan 1: at the side, all in the near ear)
fn ears(th: f64, c: &Colour, pan: f64, head: f64, e: &mut [f64], o: usize) {
    for k in 0..2 {
        let d = th + if k == 1 { -PI / 2. } else { PI / 2. };
        let d = d.sin().atan2(d.cos()).abs();
        e[o + k] = (1.05 + 0.95 * (d * 1.2).cos()).max(0.1 + 0.15 * head); // (the whole head: the far ear's shadow as a real head's, never deeper)
        e[o + k + 2] = if d < PI / 2. { -A_C * d.cos() } else { A_C * (d - PI / 2.) };
    }
    let cs = th.cos();
    let (back, front) = ((-cs).max(0.).powf(1.2), cs.max(0.).powf(1.5));
    e[o + 4] = back;
    e[o + 5] = front;
    e[o + 6] = c.keep(back, front);
    e[o + 7] = 1. - pan * th.sin();
    e[o + 8] = 1. + pan * th.sin();
}

// the outer ear's notches for a sound at th (0 in front, + toward this ear): two, moving as its folds' echoes do (Brown and
// Duda's pinna delays, A cos(th/2) + B: about 5.9 kHz in front, 6.8 at the side, 11 behind), deepest at the near ear:
// (each notch's middle and width as log2 of Hz, how deep); ear: this ear's own size (a head's two ears are never alike: the
// left's notches a tenth of an octave over the right's, so even a song straight ahead differs a little between them)
fn notches(th: f64, ear: f64) -> (f64, f64) {
    let f1 = ear * 44_100. / (3.54 * (th / 2.).cos().abs() + 4.);
    (f1.log2(), 0.62 * (0.45 + 0.55 * (1. + th.sin()) / 2.))
}

// a band's level through those notches (lf: its log2 Hz)
#[inline]
fn notch(lf: f64, at: (f64, f64)) -> f64 {
    let bell = |c: f64| (-(lf - c) * (lf - c) / (2. * 0.15 * 0.15)).exp();
    1. - at.1 * (bell(at.0) + 0.7 * bell(at.0 + 0.63))
}

// direction th's numbers, between the table's two nearest
fn toward(pt: &[f64], th: f64) -> [f64; E] {
    let x = (th / TAU).rem_euclid(1.) * DIRS as f64;
    let (i, f) = (x as usize % DIRS, x.fract());
    let (a, b) = (i * E, (i + 1) % DIRS * E);
    std::array::from_fn(|q| pt[a + q] + (pt[b + q] - pt[a + q]) * f)
}

// band k's two ears' levels from direction o (x2: the shadow's size at its frequency; rc, fc: the colour's): the two as
// loud together as the song, wherever it is
#[inline]
fn gains(e: &[f64], o: usize, x2: f64, rc: f64, fc: f64) -> (f64, f64) {
    let gl = e[o + 7] * (1. + e[o] * e[o] * x2) / (1. + x2);
    let gr = e[o + 8] * (1. + e[o + 1] * e[o + 1] * x2) / (1. + x2);
    let n = e[o + 6] * (1. + e[o + 4] * rc + e[o + 5] * fc) / (gl + gr).sqrt();
    (gl.sqrt() * n, gr.sqrt() * n)
}

// an early reflection: its delay (samples) and level, where it comes from against the song (rad: they come round it,
// so the room turns with it), each ear's level and delay (samples) now, and how much of it each ear hears in the head's
// shadow (duller: the far ear's); in Orbit, the old app's level (its reflections stood still, each from one side)
struct Reflection {
    d: usize,
    g: f64,
    off: f64,
    at: (f64, f64, f64, f64),
    dk: (f64, f64),
    old: f64,
}

pub struct Space {
    sr: f64,
    s: Stft,
    s_ll: Vec<f64>,
    s_rr: Vec<f64>,
    s_x: Vec<f64>,
    dir: Vec<f64>,
    w: Vec<f64>,
    x2: Vec<f64>,
    low_p: Vec<f64>,
    col: Colour,
    pt: Vec<f64>,
    pt_pan: (f64, f64),
    fan: Vec<f64>,
    back: f64,
    at: [f64; 4],
    ea: [f64; 2 * E],
    ph: [f64; 16],
    m: Mode,
    to: Mode,
    turn: f64,
    pub orbit: bool,
    more: moves::Moves,
    ears: std::sync::Arc<Vec<f32>>, // (Orbit's: the old app's, fx/ears.rs)
    dl: Vec<f64>,
    dr: Vec<f64>,
    di: usize,
    hb: [f64; 5],
    hs: [f64; 12],
    refl: Vec<Reflection>,
    itd: usize, // (in Orbit, the old app's room: each reflection this much later at the far ear)
    rl: Vec<f64>,
    ri: usize,
    len: [usize; 8],
    line: Vec<Vec<f64>>,
    pos: [usize; 8],
    lp: [f64; 8],
    v: [f64; 8],
    wet: f64,
    fb: [f64; 8],
    damp: f64,
    lf: Vec<f64>,     // (each band's log2 Hz: the outer ears' notches)
    shade: [f64; 2],  // (each ear's shadowed echoes, through a one-pole: duller)
    shc: f64,
    tail: (f64, f64), // (each ear's share of the room's tail: more from the song's side)
}

impl Space {
    pub const N: usize = 1024;
    pub fn new(sr: f64, first: Mode) -> Self {
        let (n, b) = (Self::N, Self::N / 2 + 1);
        let cosine = |f: f64, a: f64, bb: f64| if f <= a { 1. } else if f >= bb { 0. } else { 0.5 + 0.5 * (PI * (f - a) / (bb - a)).cos() };
        let mut w = vec![0.; b];
        let mut x2 = vec![0.; b];
        // (each band's way round the head when the song is fanned out: to one side and back to the other every half octave)
        let fan = (0..b).map(|k| { let f = k as f64 * sr / n as f64; if f < 1. { 0. } else { 4. * ((2. * (f / 250.).log2()).rem_euclid(1.) - 0.5).abs() - 1. } }).collect();
        for k in 0..b {
            let f = k as f64 * sr / n as f64;
            let xk = TAU * f * A_C * SHADE / 2.;
            w[k] = TAU * f * cosine(f, 1000., 2000.);
            x2[k] = xk * xk;
        }
        let hp = TAU * 200. / sr;
        let (q, cs) = (std::f64::consts::FRAC_1_SQRT_2, hp.cos());
        let al = hp.sin() / (2. * q);
        let a0 = 1. + al;
        let at = |ms: f64| (ms * sr / 1000.).round() as usize;
        // (round the song: from it, a third of the way to each side, past each side, behind each side and behind you —
        // each ear's level as moves.rs places an echo, the far ear in the shadow; a little louder, the far ear softer)
        let offs = [0., 0.6, -0.6, 1.4, -1.4, 2.3, -2.3, PI];
        let refl = [3.1, 5.3, 7.9, 10.7, 13.3, 16.9, 21.1, 25.7].iter().enumerate().map(|(i, &ms)| Reflection { d: at(ms), g: 1.15 * 0.42 * 0.82f64.powi(i as i32), off: offs[i], at: (0., 0., 0., 0.), dk: (0., 0.), old: 0.42 * 0.82f64.powi(i as i32) }).collect();
        let len = [887., 1109., 1327., 1559., 1783., 2011., 2293., 2531.].map(|x: f64| (x * sr / 48000.).round() as usize);
        let mut s = Self {
            sr,
            s: Stft::new(n),
            s_ll: vec![0.; b],
            s_rr: vec![0.; b],
            s_x: vec![0.; b],
            dir: vec![0.; b],
            w,
            x2,
            low_p: vec![0.; b],
            col: Colour::new(sr, n),
            pt: vec![0.; DIRS * E],
            pt_pan: (f64::NAN, f64::NAN),
            fan,
            back: 0.,
            at: [f64::NAN; 4],
            ea: [0.; 2 * E],
            ph: [0.; 16],
            m: first,
            to: first,
            turn: 0.,
            orbit: false,
            more: moves::Moves::new(sr),
            ears: ears::at(sr),
            dl: vec![0.; n],
            dr: vec![0.; n],
            di: 0,
            hb: [(1. + cs) / 2. / a0, -(1. + cs) / a0, (1. + cs) / 2. / a0, -2. * cs / a0, (1. - al) / a0],
            hs: [0.; 12],
            refl,
            itd: at(0.35),
            rl: vec![0.; 4096],
            ri: 0,
            len,
            line: len.iter().map(|&l| vec![0.; l]).collect(),
            pos: [0; 8],
            lp: [0.; 8],
            v: [0.; 8],
            wet: 0.,
            fb: [0.; 8],
            damp: 0.,
            lf: (0..b).map(|k| (k.max(1) as f64 * sr / n as f64).log2()).collect(),
            shade: [0.; 2],
            shc: 1. - (-TAU * 1500. / sr).exp(),
            tail: (1., 1.),
        };
        s.lows();
        s.room();
        s
    }
    pub fn set(&mut self, name: &str) {
        if let Some(m) = mode(name) {
            self.to = m;
        }
        self.orbit = name == "Orbit"; // (Orbit alone: Wander and Comet keep their own way round)
        self.more.set(name);
    }
    // turned on again: nothing held of before (the song then, its room), and the kind set already as it is
    pub fn clear(&mut self) {
        let s = &mut self.s;
        [&mut s.xl, &mut s.xr, &mut s.al, &mut s.ar, &mut s.yl, &mut s.yr].into_iter().for_each(|v| v.fill(0.));
        [&mut self.s_ll, &mut self.s_rr, &mut self.s_x, &mut self.dir, &mut self.dl, &mut self.dr, &mut self.rl].into_iter().chain(self.line.iter_mut()).for_each(|v| v.fill(0.));
        (self.hs, self.lp, self.v, self.shade, self.wet) = ([0.; 12], [0.; 8], [0.; 8], [0.; 2], 0.);
        self.more.clear();
        self.m = self.to;
        self.at = [f64::NAN; 4];
        self.lows();
        self.room();
    }
    fn lows(&mut self) {
        let (a, n) = (self.m.low, Self::N as f64);
        let b = a * 5. / 3.;
        for k in 0..self.low_p.len() {
            let f = k as f64 * self.sr / n;
            self.low_p[k] = if f <= a { 1. } else if f >= b { 0. } else { 0.5 + 0.5 * (PI * (f - a) / (b - a)).cos() };
        }
    }
    fn room(&mut self) {
        for i in 0..8 {
            self.fb[i] = 10f64.powf(-3. * self.len[i] as f64 / (self.sr * self.m.decay));
        }
        self.damp = 1. - (-TAU * self.m.damp / self.sr).exp();
    }
    fn frame(&mut self) {
        let (n, h, b) = (Self::N, Self::N / 4, Self::N / 2 + 1);
        // the mode glides over (a step a frame), and Orbit turns
        let (mut moved, mut low) = (false, false);
        macro_rules! glide {
            ($($f:ident),*) => {$(
                let d = self.to.$f - self.m.$f;
                if d.abs() > 1e-6 { self.m.$f += d * 0.08; moved = true; if stringify!($f) == "low" { low = true; } }
            )*};
        }
        glide!(front, amb, wet, decay, damp, low, pan, spread, head);
        if moved {
            self.room();
        }
        if low {
            self.lows();
        }
        self.more.frame(h);
        self.turn = if let Some(t) = self.more.turn() { t } else if self.to.turn != 0. { (self.turn + TAU * self.to.turn * h as f64 / self.sr) % TAU } else { self.turn.sin().atan2(self.turn.cos()) * 0.92 };
        if self.orbit {
            // Orbit, the old app's (its Rust engine's, the page's SPACE_WORKLET): the song's middle as each ear hears it from
            // where it is round the head now, between two of the ears' 72 directions; under Orbit's low (120 Hz, blended over
            // to 200) the song as it was — nothing else of it
            self.s.analyse();
            let e = &self.ears;
            let az = e.len() / (4 * b);
            let at = ((self.turn / TAU) % 1. + 1.) % 1. * az as f64;
            let i0 = at.floor() as usize;
            let e1 = at - i0 as f64;
            let (b0, b1, e0) = ((i0 % az) * 4 * b, ((i0 + 1) % az) * 4 * b, 1. - e1);
            for k in 0..b {
                let (lr, li, rr, ri) = self.s.band(k);
                let (lpk, mr, mi) = (self.low_p[k], (lr + rr) * 0.5, (li + ri) * 0.5);
                let at = |o: usize| e0 * e[b0 + o + k] as f64 + e1 * e[b1 + o + k] as f64;
                let (hlr, hli, hrr, hri) = (at(0), at(b), at(2 * b), at(3 * b));
                self.s.el[2 * k] = lpk * lr + (1. - lpk) * (mr * hlr - mi * hli);
                self.s.el[2 * k + 1] = lpk * li + (1. - lpk) * (mr * hli + mi * hlr);
                self.s.er[2 * k] = lpk * rr + (1. - lpk) * (mr * hrr - mi * hri);
                self.s.er[2 * k + 1] = lpk * ri + (1. - lpk) * (mr * hri + mi * hrr);
            }
            self.s.synthesise();
            return;
        }
        let (turn, m) = (self.turn, self.m);
        let (front, amb) = (m.front * PI / 180., m.amb * PI / 180.);
        if (m.pan, m.head) != self.pt_pan {
            self.pt_pan = (m.pan, m.head);
            for i in 0..DIRS {
                ears(i as f64 * TAU / DIRS as f64, &self.col, m.pan, m.head, &mut self.pt, i * E);
            }
        }
        self.back = (-turn.cos()).max(0.);
        if turn != self.at[0] || m.amb != self.at[1] || m.pan != self.at[2] || m.head != self.at[3] {
            self.at = [turn, m.amb, m.pan, m.head];
            ears(turn - amb, &self.col, m.pan, m.head, &mut self.ea, 0);
            ears(turn + amb, &self.col, m.pan, m.head, &mut self.ea, E);
            for t in &mut self.refl {
                let p = moves::place(turn + t.off);
                t.at = (p.0, p.1, p.2 * self.sr, p.3 * self.sr);
                let s = (turn + t.off).sin();
                t.dk = (m.head * 0.8 * (1. + s) / 2., m.head * 0.8 * (1. - s) / 2.);
            }
            let s = 0.35 * m.head * turn.sin();
            self.tail = ((1. - s).sqrt(), (1. + s).sqrt());
        }
        // (the outer ears' notches, each ear's own: the song's angle from its side)
        let (nl, nr) = (notches(-turn, 1.035), notches(turn, 0.965));
        let dw = TAU * self.sr / n as f64;
        for q in 0..4 {
            let t = self.ea[(q >> 1) * E + 2 + (q & 1)];
            self.ph[q * 4] = 1.;
            self.ph[q * 4 + 1] = 0.;
            self.ph[q * 4 + 2] = (dw * t).cos();
            self.ph[q * 4 + 3] = -(dw * t).sin();
        }
        self.s.analyse();
        for k in 0..b {
            let (lr, li, rr, ri) = self.s.band(k);
            self.s_ll[k] = 0.8 * self.s_ll[k] + 0.2 * (lr * lr + li * li);
            self.s_rr[k] = 0.8 * self.s_rr[k] + 0.2 * (rr * rr + ri * ri);
            self.s_x[k] = 0.8 * self.s_x[k] + 0.2 * (lr * rr + li * ri);
            let (pl, pr) = (self.s_ll[k], self.s_rr[k]);
            let psi = (pl - pr) / (pl + pr + 1e-20);
            let alike = self.s_x[k].max(0.) / (pl * pr + 1e-30).sqrt();
            let (lp, wk, xx, rc, fc) = (self.low_p[k], self.w[k], self.x2[k], self.col.rc[k], self.col.fc[k]);
            let wk = wk + m.head * (k as f64 * dw - wk); // (the whole head: its time difference in every band, a true delay)
            let wide = ((1. - alike) * (1. - psi * psi)).clamp(0., 1.);
            let (pa, wa) = ((1. - wide).sqrt(), wide.sqrt());
            let (mut olr, mut oli, mut orr, mut ori) = (0., 0., 0., 0.);
            if lp < 1. {
                let (plr, pli, prr, pri) = (pa * lr, pa * li, pa * rr, pa * ri);
                let power = plr * plr + pli * pli + prr * prr + pri * pri;
                let (mut sr_, mut si_) = (plr + prr, pli + pri);
                if sr_ * sr_ + si_ * si_ < power * 1e-3 {
                    let left = plr * plr + pli * pli >= prr * prr + pri * pri;
                    (sr_, si_) = if left { (plr, pli) } else { (prr, pri) };
                }
                let sm = (sr_ * sr_ + si_ * si_).sqrt();
                let fs = if sm > 1e-20 { power.sqrt() / sm } else { 0. };
                let (s_r, s_i) = (sr_ * fs, si_ * fs);
                self.dir[k] += (psi - self.dir[k]) * 0.25;
                let e = toward(&self.pt, turn - self.dir[k] * front + m.spread * self.fan[k]);
                let mut g = gains(&e, 0, xx, rc, fc);
                if m.head > 0. && self.lf[k] > 11.5 {
                    let lf = self.lf[k];
                    g = (g.0 * (1. - m.head * (1. - notch(lf, nl))), g.1 * (1. - m.head * (1. - notch(lf, nr))));
                }
                let (mut cl, mut sl, mut cr, mut sr2) = (1., 0., 1., 0.);
                if wk != 0. {
                    cl = (wk * e[2]).cos();
                    sl = -(wk * e[2]).sin();
                    cr = (wk * e[3]).cos();
                    sr2 = -(wk * e[3]).sin();
                }
                olr = g.0 * (s_r * cl - s_i * sl);
                oli = g.0 * (s_r * sl + s_i * cl);
                orr = g.1 * (s_r * cr - s_i * sr2);
                ori = g.1 * (s_r * sr2 + s_i * cr);
                for side in 0..2 {
                    let p0 = side * 8;
                    let (xr_, xi_) = if side == 1 { (wa * ri, -wa * rr) } else { (-wa * li, wa * lr) };
                    let g = gains(&self.ea, side * E, xx, rc, fc);
                    let (c1, s1, c2, s2) = (self.ph[p0], self.ph[p0 + 1], self.ph[p0 + 4], self.ph[p0 + 5]);
                    olr += g.0 * (xr_ * c1 - xi_ * s1);
                    oli += g.0 * (xr_ * s1 + xi_ * c1);
                    orr += g.1 * (xr_ * c2 - xi_ * s2);
                    ori += g.1 * (xr_ * s2 + xi_ * c2);
                }
            }
            for q in (0..16).step_by(4) {
                let (c, s) = (self.ph[q], self.ph[q + 1]);
                self.ph[q] = c * self.ph[q + 2] - s * self.ph[q + 3];
                self.ph[q + 1] = c * self.ph[q + 3] + s * self.ph[q + 2];
            }
            self.s.el[2 * k] = lp * lr + (1. - lp) * olr;
            self.s.el[2 * k + 1] = lp * li + (1. - lp) * oli;
            self.s.er[2 * k] = lp * rr + (1. - lp) * orr;
            self.s.er[2 * k + 1] = lp * ri + (1. - lp) * ori;
        }
        self.s.synthesise();
    }
    #[inline]
    pub fn run(&mut self, l: f64, r: f64) -> (f64, f64) {
        // (Wander farther, and anything behind you: more of the room, a little less of the song itself — with the whole head,
        // farther behind by less of the song far more than by more room: never louder behind than in front; Orbit's room as
        // the old app had it, the same all the way round)
        let wet_to = if self.orbit { self.m.wet } else { self.m.wet * self.more.far * (1. + (1.2 - self.m.head) * self.back) };
        let ((out_l, out_r), due) = self.s.push(l, r);
        // the room: the song as late as the rest, its bass taken out, mono
        let n = Self::N;
        let di = self.di;
        let (ml, mr) = (self.dl[di], self.dr[di]);
        self.dl[di] = l;
        self.dr[di] = r;
        self.di = (di + 1) % n;
        let (hb, hs) = (self.hb, &mut self.hs);
        let mono = (ml + mr) * 0.5;
        let hh = hb[0] * mono + hb[1] * hs[0] + hb[2] * hs[1] - hb[3] * hs[2] - hb[4] * hs[3];
        hs[1] = hs[0];
        hs[0] = mono;
        hs[3] = hs[2];
        hs[2] = hh;
        let ri = self.ri;
        self.rl[ri] = hh;
        self.ri = (ri + 1) & 4095;
        let (tl, tr) = self.more.run(hh);
        let (mut wl, mut wr) = (0., 0.);
        let rl = &self.rl;
        if self.orbit {
            // (Orbit's reflections, the old app's: from one side and the other in turn, the far ear's later and softer)
            for (i, t) in self.refl.iter().enumerate() {
                let near = rl[(ri + 8192 - t.d) & 4095] * t.old;
                let far = rl[(ri + 8192 - t.d - self.itd) & 4095] * t.old * 0.55;
                if i % 2 == 0 {
                    wl += near;
                    wr += far;
                } else {
                    wr += near;
                    wl += far;
                }
            }
        } else {
            let read = |back: f64| {
                let (i, f) = (back as usize, back.fract());
                let a = rl[(ri + 8192 - i) & 4095];
                a + (rl[(ri + 8192 - i - 1) & 4095] - a) * f
            };
            let (mut sl, mut sr) = (0., 0.);
            for t in &self.refl {
                let (xl, xr) = (read(t.d as f64 + t.at.2) * t.g * t.at.0, read(t.d as f64 + t.at.3) * t.g * t.at.1);
                wl += xl * (1. - t.dk.0);
                wr += xr * (1. - t.dk.1);
                sl += xl * t.dk.0;
                sr += xr * t.dk.1;
            }
            self.shade[0] += (sl - self.shade[0]) * self.shc;
            self.shade[1] += (sr - self.shade[1]) * self.shc;
            wl += self.shade[0];
            wr += self.shade[1];
        }
        // the tail: eight delay lines, each into all the others (a Householder mix), each darker as it goes round
        let mut sum = 0.;
        for q in 0..8 {
            let y = self.line[q][self.pos[q]];
            self.lp[q] += (y - self.lp[q]) * self.damp;
            self.v[q] = self.lp[q] * self.fb[q];
            sum += self.v[q];
        }
        let mix = sum * 0.25;
        for q in 0..8 {
            self.line[q][self.pos[q]] = self.v[q] - mix + hh * 0.35;
            self.pos[q] = (self.pos[q] + 1) % self.len[q];
        }
        let (v, tail) = (self.v, if self.orbit { (1., 1.) } else { self.tail });
        wl += (v[0] - v[1] + v[2] - v[3] + v[4] - v[5] + v[6] - v[7]) * tail.0;
        wr += (v[0] + v[1] - v[2] - v[3] + v[4] + v[5] - v[6] - v[7]) * tail.1;
        self.wet += (wet_to - self.wet) * 0.0005;
        let hs = &mut self.hs;
        let hl = hb[0] * wl + hb[1] * hs[4] + hb[2] * hs[5] - hb[3] * hs[6] - hb[4] * hs[7];
        hs[5] = hs[4];
        hs[4] = wl;
        hs[7] = hs[6];
        hs[6] = hl;
        let hr = hb[0] * wr + hb[1] * hs[8] + hb[2] * hs[9] - hb[3] * hs[10] - hb[4] * hs[11];
        hs[9] = hs[8];
        hs[8] = wr;
        hs[11] = hs[10];
        hs[10] = hr;
        if due {
            self.frame();
        }
        if self.orbit {
            return (out_l + hl * self.wet, out_r + hr * self.wet); // (the song and its room, nothing taken off: the old app's)
        }
        // (the song itself as much less as the room adds, about as loud with any kind: the room's share of pink noise, as
        // measured, wet² (0.46 + 0.4 × its decay))
        let room = self.m.wet * self.m.wet * (0.46 + 0.4 * self.m.decay);
        let dry = (1.3 - 0.3 * self.more.far) * (1. - (0.15 + 0.15 * self.m.head) * self.back) * (1. - room).max(0.3).sqrt();
        (out_l * dry + hl * self.wet + tl, out_r * dry + hr * self.wet + tr)
    }
}

// ---- the master (MASTER_WORKLET): a limiter looking 10 ms ahead, never a peak past the ceiling ----
pub struct Master {
    d: usize,
    w: usize,
    dl: [Vec<f64>; 2],
    di: usize,
    qi: Vec<i64>,
    qv: Vec<f64>,
    qh: usize,
    qt: usize,
    n: i64,
    bx: Vec<f64>,
    bi: usize,
    sum: f64,
    g: f64,
    fast: f64,
    slow: f64,
    act: f64,
    act_c: f64,
    pub ceil: f64,
    pub hold: bool, // (a pause's or play's fade under way: its hold on a loud song not let go — the fade heard evenly at any volume)
    easing: bool,
}

impl Master {
    pub fn new(sr: f64) -> Self {
        let co = |s: f64| 1. - (-1. / (s * sr)).exp();
        let d = (0.01 * sr).round() as usize;
        let w = d + 1;
        Self { d, w, dl: [vec![0.; d], vec![0.; d]], di: 0, qi: vec![0; w + 1], qv: vec![0.; w + 1], qh: 0, qt: 0, n: 0, bx: vec![1.; w], bi: 0, sum: w as f64, g: 1., fast: co(0.15), slow: co(0.6), act: 0., act_c: co(0.8), ceil: 10f64.powf(-0.3 / 20.), hold: false, easing: false }
    }
    pub fn set_boost(&mut self, boost: f64) {
        self.ceil = 10f64.powf(if boost > 1.001 { -1. } else { -0.3 } / 20.);
    }
    /// `on` false: the sound only delayed as when on (its peaks still followed), clipped at full scale and nothing else —
    /// so turning it on or off never jumps 10 ms or plays old sound.
    #[inline]
    pub fn run(&mut self, l: f64, r: f64, on: bool) -> (f64, f64) {
        let (w, cap, ceil) = (self.w, self.w + 1, if on { self.ceil } else { 1. });
        let p = l.abs().max(r.abs());
        let need = if p > ceil { ceil / p } else { 1. };
        let at = self.n;
        self.n += 1;
        while self.qt != self.qh && self.qi[self.qh] <= at - w as i64 {
            self.qh = (self.qh + 1) % cap;
        }
        while self.qt != self.qh && self.qv[(self.qt + cap - 1) % cap] >= need {
            self.qt = (self.qt + cap - 1) % cap;
        }
        self.qi[self.qt] = at;
        self.qv[self.qt] = need;
        self.qt = (self.qt + 1) % cap;
        let least = self.qv[self.qh];
        self.sum += least - self.bx[self.bi];
        self.bx[self.bi] = least;
        self.bi = (self.bi + 1) % w;
        let eased = self.sum / w as f64;
        self.act += (if eased < 0.999 { 1. } else { 0. } - self.act) * self.act_c;
        if self.act < 1e-9 {
            self.act = 0.; // (never left to decay into denormals, slow on the sound thread, in a long quiet stretch)
        }
        self.g = if eased < self.g { eased } else if self.hold { self.g } else { self.g + (eased - self.g) * (self.fast + (self.slow - self.fast) * (self.act * 6.).min(1.)) };
        self.easing = on || (self.easing && self.g < 0.999);
        let (j, g) = (self.di, if self.easing { self.g } else { 1. });
        let (ol, or) = (self.dl[0][j] * g, self.dl[1][j] * g);
        self.dl[0][j] = l;
        self.dl[1][j] = r;
        self.di = (j + 1) % self.d;
        (ol.clamp(-ceil, ceil), or.clamp(-ceil, ceil))
    }
}

// ---- the browser's own filters (its BiquadFilter: lowpass and highpass take Q in dB; the shelves a slope of 1) ----
#[derive(Clone, Copy, Default)]
pub struct Biq {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 2],
}

impl Biq {
    /// kind: 0 low shelf, 1 peaking, 2 high shelf, 3 lowpass, 4 highpass
    pub fn set(&mut self, kind: u8, f: f64, q: f64, db: f64, fs: f64) {
        let a = 10f64.powf(db / 40.);
        let (s, c) = (TAU * f.min(fs * 0.49) / fs).sin_cos();
        let (b0, b1, b2, a0, a1, a2) = match kind {
            1 => {
                let al = s / (2. * q);
                (1. + al * a, -2. * c, 1. - al * a, 1. + al / a, -2. * c, 1. - al / a)
            }
            3 | 4 => {
                let al = s / (2. * 10f64.powf(q / 20.));
                if kind == 3 { ((1. - c) / 2., 1. - c, (1. - c) / 2., 1. + al, -2. * c, 1. - al) } else { ((1. + c) / 2., -(1. + c), (1. + c) / 2., 1. + al, -2. * c, 1. - al) }
            }
            _ => {
                let sq = 2. * a.sqrt() * (s / 2. * std::f64::consts::SQRT_2);
                if kind == 0 {
                    (a * ((a + 1.) - (a - 1.) * c + sq), 2. * a * ((a - 1.) - (a + 1.) * c), a * ((a + 1.) - (a - 1.) * c - sq), (a + 1.) + (a - 1.) * c + sq, -2. * ((a - 1.) + (a + 1.) * c), (a + 1.) + (a - 1.) * c - sq)
                } else {
                    (a * ((a + 1.) + (a - 1.) * c + sq), -2. * a * ((a - 1.) + (a + 1.) * c), a * ((a + 1.) + (a - 1.) * c - sq), (a + 1.) - (a - 1.) * c + sq, 2. * ((a - 1.) - (a + 1.) * c), (a + 1.) - (a - 1.) * c - sq)
                }
            }
        };
        self.b = [b0 / a0, b1 / a0, b2 / a0];
        self.a = [a1 / a0, a2 / a0];
    }
    #[inline]
    pub fn run(&mut self, x: f64, ch: usize) -> f64 {
        let y = self.b[0] * x + self.z[0][ch];
        self.z[0][ch] = self.b[1] * x - self.a[0] * y + self.z[1][ch];
        self.z[1][ch] = self.b[2] * x - self.a[1] * y;
        y
    }
}

// a gain gliding to where it's set, as the browser's setTargetAtTime does — there at last exactly, so a tool let go is
// the sound itself again, bit for bit
#[derive(Clone, Copy)]
struct Glide {
    v: f64,
    to: f64,
    k: f64,
}

impl Glide {
    fn new(v: f64, tau: f64, sr: f64) -> Self {
        Self { v, to: v, k: 1. - (-1. / (tau * sr)).exp() }
    }
    #[inline]
    fn next(&mut self) -> f64 {
        self.v += (self.to - self.v) * self.k;
        if (self.to - self.v).abs() < 1e-7 {
            self.v = self.to;
        }
        self.v
    }
    // (resting at v: set there and got there)
    fn at(&self, v: f64) -> bool {
        self.v == v && self.to == v
    }
}

// ---- the sound tools (Crossfeed, Clarity, Loudness at low volume, Night mode): fx/tools.rs ----
mod tools;
pub use tools::{Clarity, Cross, LowVol, Night};

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(f: f64, sr: f64, n: usize, a: f64) -> Vec<(f64, f64)> {
        (0..n).map(|i| { let v = (TAU * f * i as f64 / sr).sin() * a; (v, v) }).collect()
    }
    // the master: a tone pushed 9 dB over, never past the ceiling once it's settled
    #[test]
    fn master_holds_the_ceiling() {
        let mut m = Master::new(48_000.);
        m.set_boost(2.);
        let peak = tone(100., 48_000., 48_000, 2.8).into_iter().map(|(l, r)| m.run(l, r, true)).skip(4800).map(|(l, _)| l.abs()).fold(0., f64::max);
        assert!(peak <= 10f64.powf(-1. / 20.) + 1e-9 && peak > 0.8, "{peak}");
    }

    // turned on and off every 0.1 s: never a jump (it's always on its delay), and off, a quiet song is left as it is
    #[test]
    fn master_turned_off_lets_go_gently() {
        // (turned off while holding a loud part down — the volume back to 100% from 200% —: what's in its delay still
        // leaves held down, never 10 ms at full scale)
        let mut m = Master::new(48_000.);
        for (l, r) in tone(100., 48_000., 9600, 2.) {
            m.run(l, r, true);
        }
        let most = tone(100., 48_000., 9600, 1.).into_iter().map(|(l, r)| m.run(l, r, false).0.abs()).fold(0., f64::max);
        assert!(most < 0.98, "{most}");
    }

    #[test]
    fn master_comes_and_goes_without_a_jump() {
        let mut m = Master::new(48_000.);
        let (mut last, mut most) = (0f64, 0f64);
        for (i, (l, r)) in tone(220., 48_000., 48_000, 0.5).into_iter().enumerate() {
            let (o, _) = m.run(l, r, (i / 4800) % 2 == 1);
            (most, last) = (most.max((o - last).abs()), o);
        }
        assert!(most < 0.05, "{most}");
    }
    // Sing at full: a voice in the middle (the same in both ears) at 1 kHz taken well down; at 0, left as it is
    #[test]
    fn sing_takes_the_middle_out() {
        let level = |a: f64| {
            let mut s = Sing::new(48_000.);
            s.to = a;
            let out: Vec<(f64, f64)> = tone(1000., 48_000., 48_000, 0.5).into_iter().map(|(l, r)| s.run(l, r)).collect();
            out[24_000..].iter().map(|o| o.0.abs()).fold(0., f64::max)
        };
        let (off, on) = (level(0.), level(1.));
        assert!((off - 0.5).abs() < 0.02, "{off}");
        assert!(20. * (on / off).log10() < -15., "{on}");
    }
    // 360 sound (Around): a sound in the middle stays about as loud (both ears together), and comes out 1024 samples late
    #[test]
    fn space_keeps_the_level() {
        let mut s = Space::new(48_000., mode("Around").unwrap());
        let out: Vec<(f64, f64)> = tone(2000., 48_000., 96_000, 0.3).into_iter().map(|(l, r)| s.run(l, r)).collect();
        let (pl, pr) = out[60_000..].iter().fold((0f64, 0f64), |a, o| (a.0.max(o.0.abs()), a.1.max(o.1.abs())));
        let both = (pl * pl + pr * pr).sqrt() / (2f64 * 0.09).sqrt();
        assert!((0.7..1.5).contains(&both), "{pl} {pr}");
    }
    // pink noise (Kellet's filter on a seeded white noise): mono
    fn pink(secs: f64, sr: f64, seed: u64) -> Vec<f64> {
        let (mut b, mut s) = ([0f64; 3], seed);
        (0..(secs * sr) as usize)
            .map(|_| {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let w = (s >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
                b = [0.99765 * b[0] + w * 0.0990460, 0.96300 * b[1] + w * 0.2965164, 0.57000 * b[2] + w * 1.0526913];
                (b[0] + b[1] + b[2] + w * 0.1848) * 0.12
            })
            .collect()
    }
    // Orbit is the old app's, sample for sample: a stereo pink noise (its sides partly alike) through Space at 48 and 44.1
    // kHz, against the same through the old app's Rust engine (its sound/src/fx.rs, its ears from the page's earsFor in
    // Electron): 32 frames of each ear every 1.25 s, once round the head and more (fx/orbit-ref.bin, f32 [rate][8][32][2])
    #[test]
    fn orbit_is_the_old_apps() {
        let want: Vec<f32> = include_bytes!("fx/orbit-ref.bin").chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        for (r, sr) in [48_000., 44_100.].into_iter().enumerate() {
            let (a, b) = (pink(10.5, sr, 7), pink(10.5, sr, 11));
            let mut sp = Space::new(sr, mode("Orbit").unwrap());
            sp.set("Orbit");
            let y: Vec<(f64, f64)> = a.iter().zip(&b).map(|(&l, &r)| sp.run(l, 0.5 * (l + r))).collect();
            let (mut most, mut big) = (0f64, 0f64);
            for c in 0..8 {
                let at = ((0.6 + 1.25 * c as f64) * sr) as usize;
                for i in 0..32 {
                    for e in 0..2 {
                        let w = want[((r * 8 + c) * 32 + i) * 2 + e] as f64;
                        let o = if e == 0 { y[at + i].0 } else { y[at + i].1 };
                        (most, big) = (most.max((o - w).abs()), big.max(w.abs()));
                    }
                }
            }
            assert!(big > 0.05 && most < 1e-6, "{sr}: {most:e} apart at most (the largest sample {big})");
        }
    }

    // the night compressor: a quiet passage comes up a lot, a loud one much less
    // the tools: a sound in the middle comes through Crossfeed as it was (the same in both ears, only Strong's 0.7 dB
    // of level given back); each tool let go rests (it isn't run: the sound itself, bit for bit); Night mode turns a song
    // up or down as much at any volume
    #[test]
    fn tools_let_go_and_keep_the_middle() {
        let sr = 48_000.;
        let t = tone(220., sr, 96_000, 0.3);
        let mut c = Cross::new(sr);
        c.set("Strong");
        let mk = 10f64.powf(0.7 / 20.);
        assert!(t.iter().enumerate().all(|(i, &(l, _))| { let o = c.run(l, l); o.0 == o.1 && (i < 48_000 || (o.0 - l * mk).abs() < 1e-9) }), "the middle as it was");
        c.set("Off");
        t.iter().for_each(|&(l, r)| _ = c.run(l, r * 0.5));
        let mut cl = Clarity::new(sr);
        cl.set(true);
        t.iter().for_each(|&(l, r)| _ = cl.run(l, r));
        cl.set(false);
        t.iter().for_each(|&(l, r)| _ = cl.run(l, r));
        let mut lv = LowVol::new(sr);
        lv.set(true);
        t.iter().for_each(|&(l, r)| _ = lv.run(l, r));
        lv.set(false);
        t.iter().for_each(|&(l, r)| _ = lv.run(l, r));
        let mut n = Night::new(sr);
        n.set(true);
        t.iter().for_each(|&(l, r)| _ = n.run(l, r));
        n.set(false);
        t.iter().for_each(|&(l, r)| _ = n.run(l, r));
        assert!(!c.busy() && !cl.busy() && !lv.busy() && !n.busy(), "all let go");
        let gain = |vol: f64| {
            let mut n = Night::new(sr);
            n.vol = vol;
            n.set(true);
            let out: Vec<(f64, f64)> = t.iter().map(|&(l, r)| n.run(l * vol * 0.03, r * vol * 0.03)).collect();
            20. * (out[90_000..].iter().map(|o| o.0.abs()).fold(0., f64::max) / (0.3 * 0.03 * vol)).log10()
        };
        let (full, low) = (gain(1.), gain(0.1));
        assert!(full > 6. && (full - low).abs() < 0.1, "{full} {low}");
    }
    #[test]
    fn night_brings_the_quiet_up() {
        let gain = |a: f64| {
            let mut n = Night::new(48_000.);
            n.set(true);
            let out: Vec<(f64, f64)> = tone(440., 48_000., 48_000, a).into_iter().map(|(l, r)| n.run(l, r)).collect();
            out[40_000..].iter().map(|o| o.0.abs()).fold(0., f64::max) / a
        };
        let (quiet, loud) = (gain(0.01), gain(0.5));
        assert!(quiet > 3. * loud, "{quiet} {loud}");
    }
}
