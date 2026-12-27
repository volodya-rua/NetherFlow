// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The sound engine's arithmetic: the resampler (a song's rate to the output's), the time-stretch (a podcast's speed), the
// equalizer's filters, the limiter, and the spectrum the page's visuals read (as the browser's analyser makes it, so they
// move the same).
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

// ---- the resampler: a 32-tap Kaiser-windowed sinc (β 8: ~80 dB of stop band), 256 steps per tap ----
const HALF: usize = 16;
const PH: usize = 256;

pub struct Resampler {
    m: usize, // (an output frame is m / l input frames on from the last: the two rates, in lowest terms)
    l: usize,
    at: usize, // (where the next output falls: ph / l of a frame past inp[at])
    ph: usize,
    inp: Vec<[f32; 2]>,        // input not yet used up (HALF frames of history before it)
    tab: Vec<[f32; 2 * HALF]>, // (for each of the l places: what each of the input frames round it counts)
}

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 { 1. } else { (PI * x).sin() / (PI * x) }
}
fn i0(x: f32) -> f32 {
    let (mut s, mut t) = (1f32, 1f32);
    for k in 1..24 {
        t *= (x / (2. * k as f32)).powi(2);
        s += t;
    }
    s
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        let (mut l, mut g) = (from.max(1), to.max(1));
        while l != 0 {
            (l, g) = (g % l, l);
        }
        let (m, l) = ((from.max(1) / g) as usize, (to.max(1) / g) as usize);
        let mut tab = Vec::new();
        if m != l {
            let cut = ((to as f64 / from as f64).min(1.) * 0.96) as f32; // (below the lower of the two Nyquists)
            let curve: Vec<f32> = (0..=2 * HALF * PH)
                .map(|i| {
                    let x = i as f32 / PH as f32 - HALF as f32;
                    let w = (1. - (x / HALF as f32).powi(2)).max(0.).sqrt();
                    cut * sinc(cut * x) * i0(8. * w) / i0(8.)
                })
                .collect();
            tab.extend((0..l).map(|p| {
                let fr = (p as f64 / l as f64) as f32;
                std::array::from_fn(|k| {
                    let at = (k as f32 + 1. - fr) * PH as f32;
                    let j = at as usize;
                    curve[j] + (curve[(j + 1).min(curve.len() - 1)] - curve[j]) * (at - j as f32)
                })
            }));
        }
        Self { m, l, at: HALF, ph: 0, inp: vec![[0.; 2]; HALF], tab }
    }
    /// From silence again (a jump in the song), its table kept.
    pub fn reset(&mut self) {
        (self.at, self.ph) = (HALF, 0);
        self.inp.clear();
        self.inp.resize(HALF, [0.; 2]);
    }
    pub fn run(&mut self, frames: &[[f32; 2]], out: &mut Vec<[f32; 2]>) {
        if self.m == self.l {
            out.extend_from_slice(frames);
            return;
        }
        self.inp.extend_from_slice(frames);
        while self.at + HALF < self.inp.len() {
            // (four sums side by side, so a processor adds eight numbers at a time)
            let mut acc = [[0f32; 2]; 4];
            let near = &self.inp[self.at + 1 - HALF..=self.at + HALF];
            for (s, w) in near.chunks_exact(4).zip(self.tab[self.ph].chunks_exact(4)) {
                for i in 0..4 {
                    acc[i][0] += s[i][0] * w[i];
                    acc[i][1] += s[i][1] * w[i];
                }
            }
            out.push([0, 1].map(|c| (acc[0][c] + acc[2][c]) + (acc[1][c] + acc[3][c])));
            self.ph += self.m;
            self.at += self.ph / self.l;
            self.ph %= self.l;
        }
        let drop = self.at.saturating_sub(HALF);
        if drop > 0 {
            self.inp.drain(..drop);
            self.at -= drop;
        }
    }
}

// ---- the time-stretch: a podcast's speed with its pitch kept (WSOLA, as the browser's own playbackRate keeps it) —
// 20 ms blocks, each half over the last under a Hann window; each next block from within 15 ms of where the speed puts
// it: unbroken while that's in reach, else the place there most like what would have come next ----
pub struct Stretch {
    w: usize, // (a block; a hop is half of it)
    d: usize, // (how far each way a block is looked for)
    win: Vec<f32>,
    inp: Vec<[f32; 2]>,       // the player's frames taken in, from where the next block may start
    pos: f64,                 // where the speed puts the next block (in inp)
    next: usize,              // where the last block carries on unbroken (in inp)
    tail: Vec<[f32; 2]>,      // the last block's second half, windowed: under the next one's first
    ready: VecDeque<[f32; 2]>, // made, not yet played
    pad: usize,               // silence put after the song's end (in inp): its last frames played out
}

impl Stretch {
    pub fn new(rate: u32) -> Self {
        let w = (rate as usize / 50) & !1;
        let win = (0..w).map(|i| 0.5 - 0.5 * (TAU * i as f32 / w as f32).cos()).collect();
        Self { w, d: rate as usize * 3 / 200, win, inp: Vec::new(), pos: 0., next: 0, tail: Vec::new(), ready: VecDeque::new(), pad: 0 }
    }
    pub fn clear(&mut self) {
        (self.pos, self.next, self.pad) = (0., 0, 0);
        self.inp.clear();
        self.tail.clear();
        self.ready.clear();
    }
    /// Holding frames of the song (taken from the player, or made).
    pub fn busy(&self) -> bool {
        !self.inp.is_empty() || !self.ready.is_empty()
    }
    /// Up to n frames at `speed` onto out (fewer when the player's run dry), its frames taken from b as they're needed;
    /// `end`: the player's done (b holds the song's last frames) — played to its end, the speed's place past it.
    pub fn run(&mut self, b: &mut VecDeque<[f32; 2]>, n: usize, speed: f64, end: bool, out: &mut Vec<[f32; 2]>) {
        let (w, h, d) = (self.w, self.w / 2, self.d);
        let to = out.len() + n;
        while out.len() < to {
            if self.ready.is_empty() {
                let p = self.pos as usize;
                let need = (p + d + w).max(self.next + w);
                if self.inp.len() < need {
                    let k = (need - self.inp.len()).min(b.len());
                    self.inp.extend(b.drain(..k));
                    if self.inp.len() < need {
                        // (the song's end: what's still taken in made into blocks too, silence after it)
                        if !end || p >= self.inp.len().saturating_sub(self.pad) {
                            break;
                        }
                        self.pad += need - self.inp.len();
                        self.inp.resize(need, [0.; 2]);
                    }
                }
                let lo = p.saturating_sub(d);
                let at = if (lo..=p + d).contains(&self.next) { self.next } else { self.best(lo, p + d) };
                if self.tail.is_empty() {
                    // (the first block: under its own other half, so it starts as it is)
                    self.tail = (0..h).map(|k| self.inp[at + k].map(|s| s * self.win[h + k])).collect();
                }
                for k in 0..h {
                    let (s, t) = (self.inp[at + k], self.tail[k]);
                    self.ready.push_back([t[0] + s[0] * self.win[k], t[1] + s[1] * self.win[k]]);
                    self.tail[k] = self.inp[at + h + k].map(|s| s * self.win[h + k]);
                }
                self.next = at + h;
                self.pos += h as f64 * speed;
                // (what's behind both, let go)
                let gone = self.next.min((self.pos as usize).saturating_sub(d));
                self.inp.drain(..gone);
                self.next -= gone;
                self.pos -= gone as f64;
            }
            let k = (to - out.len()).min(self.ready.len());
            out.extend(self.ready.drain(..k));
        }
    }
    // the start in lo..=hi whose block is most like the one that would have come next (their product over the
    // candidate's size: the browser's measure) — every 4th place first, then around the best
    fn best(&self, lo: usize, hi: usize) -> usize {
        let like = |c: usize| {
            let (mut xy, mut xx) = (0f32, 0f32);
            for (a, b) in self.inp[c..c + self.w].iter().zip(&self.inp[self.next..self.next + self.w]) {
                let x = a[0] + a[1];
                xy += x * (b[0] + b[1]);
                xx += x * x;
            }
            xy / (xx + 1e-9).sqrt()
        };
        let pick = |from: usize, to: usize, step: usize| (from..=to).step_by(step).map(|c| (c, like(c))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(from, |x| x.0);
        let c = pick(lo, hi, 4);
        pick(c.saturating_sub(3).max(lo), (c + 3).min(hi), 1)
    }
}

// ---- a biquad (the Audio EQ Cookbook's, as the browser's BiquadFilter has them: shelves with a slope of 1) ----
#[derive(Clone, Copy, Default)]
pub struct Bq {
    b: [f32; 3],
    a: [f32; 2],
    z: [[f32; 2]; 2],
}

impl Bq {
    /// kind: 0 low shelf, 1 peaking, 2 high shelf, 3 low pass
    pub fn set(&mut self, kind: u8, f: f32, q: f32, db: f32, fs: f32) {
        let a = 10f32.powf(db / 40.);
        let (s, c) = (TAU * f.min(fs * 0.49) / fs).sin_cos();
        let (b0, b1, b2, a0, a1, a2) = if kind == 3 {
            let al = s / (2. * q);
            ((1. - c) / 2., 1. - c, (1. - c) / 2., 1. + al, -2. * c, 1. - al)
        } else if kind == 1 {
            let al = s / (2. * q);
            (1. + al * a, -2. * c, 1. - al * a, 1. + al / a, -2. * c, 1. - al / a)
        } else {
            let sq = 2. * a.sqrt() * (s / 2. * 2f32.sqrt());
            if kind == 0 {
                (a * ((a + 1.) - (a - 1.) * c + sq), 2. * a * ((a - 1.) - (a + 1.) * c), a * ((a + 1.) - (a - 1.) * c - sq), (a + 1.) + (a - 1.) * c + sq, -2. * ((a - 1.) + (a + 1.) * c), (a + 1.) + (a - 1.) * c - sq)
            } else {
                (a * ((a + 1.) + (a - 1.) * c + sq), -2. * a * ((a - 1.) + (a + 1.) * c), a * ((a + 1.) + (a - 1.) * c - sq), (a + 1.) - (a - 1.) * c + sq, 2. * ((a - 1.) - (a + 1.) * c), (a + 1.) - (a - 1.) * c - sq)
            }
        };
        self.b = [b0 / a0, b1 / a0, b2 / a0];
        self.a = [a1 / a0, a2 / a0];
    }
    #[inline]
    pub fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut y = [0f32; 2];
        for c in 0..2 {
            y[c] = self.b[0] * x[c] + self.z[0][c];
            self.z[0][c] = self.b[1] * x[c] - self.a[0] * y[c] + self.z[1][c];
            self.z[1][c] = self.b[2] * x[c] - self.a[1] * y[c];
        }
        y
    }
}

// ---- the spectrum: 1024 points, a Blackman window, |X| / N smoothed over time (0.55), in dB, to bytes between the
// page's min and max — the browser's AnalyserNode, step for step ----
pub const FFT: usize = 1024;

pub struct Spectrum {
    win: Vec<f32>,
    smooth: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Spectrum {
    pub fn new() -> Self {
        let a = 0.16f32;
        let win = (0..FFT)
            .map(|i| {
                let x = i as f32 / FFT as f32;
                (1. - a) / 2. - 0.5 * (TAU * x).cos() + a / 2. * (2. * TAU * x).cos()
            })
            .collect();
        Self { win, smooth: vec![0.; FFT / 2], re: vec![0.; FFT], im: vec![0.; FFT] }
    }
    pub fn clear(&mut self) {
        self.smooth.fill(0.);
    }
    /// samples: the last FFT mono samples, oldest first; into out: FFT/2 bytes
    pub fn run(&mut self, samples: &[f32], min_db: f32, max_db: f32, out: &mut [u8]) {
        for i in 0..FFT {
            self.re[i] = samples[i] * self.win[i];
            self.im[i] = 0.;
        }
        fft(&mut self.re, &mut self.im);
        let span = (max_db - min_db).max(1.);
        for k in 0..FFT / 2 {
            let m = (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt() / FFT as f32;
            self.smooth[k] = 0.55 * self.smooth[k] + 0.45 * m;
            let db = 20. * self.smooth[k].max(1e-12).log10();
            out[k] = ((255. / span) * (db - min_db)).clamp(0., 255.) as u8;
        }
    }
}

// an in-place radix-2 FFT
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -TAU / len as f32;
        let (ws, wc) = ang.sin_cos();
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1f32, 0f32);
            for k in 0..len / 2 {
                let (a, b) = (s + k, s + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let ncr = cr * wc - ci * ws;
                ci = cr * ws + ci * wc;
                cr = ncr;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // a 1 kHz tone at 44.1 kHz, resampled to 48 kHz: still 1 kHz (its zero crossings ~48 samples apart), no louder
    #[test]
    fn resampler_keeps_pitch_and_level() {
        let mut r = Resampler::new(44_100, 48_000);
        let inp: Vec<[f32; 2]> = (0..44_100).map(|i| { let v = (TAU * 1000. * i as f32 / 44_100.).sin() * 0.5; [v, v] }).collect();
        let mut out = Vec::new();
        r.run(&inp, &mut out);
        assert!((out.len() as i32 - 48_000).abs() < 40, "{}", out.len());
        let peak = out[2000..40_000].iter().map(|s| s[0].abs()).fold(0f32, f32::max);
        assert!((peak - 0.5).abs() < 0.01, "{peak}");
        let crossings = out[2000..40_000].windows(2).filter(|w| w[0][0] < 0. && w[1][0] >= 0.).count();
        assert!((crossings as f32 - 38_000. / 48.).abs() < 3., "{crossings}");
    }
    // each output frame is the same sum it was when what each input frame counts was looked up as it went (till 27 Dec): to
    // the last bits of a float, however the song comes in pieces, and after a jump. (Its place counted in whole numbers
    // here too: added up as it was, it fell a hair short of a whole frame now and then, and took the next frame along)
    #[test]
    fn resampler_sums_the_same() {
        fn looked_up(from: u32, to: u32, inp: &[[f32; 2]]) -> Vec<[f32; 2]> {
            let cut = ((to as f64 / from as f64).min(1.) * 0.96) as f32;
            let tab: Vec<f32> = (0..=2 * HALF * PH)
                .map(|i| {
                    let x = i as f32 / PH as f32 - HALF as f32;
                    cut * sinc(cut * x) * i0(8. * (1. - (x / HALF as f32).powi(2)).max(0.).sqrt()) / i0(8.)
                })
                .collect();
            let inp: Vec<[f32; 2]> = [[0.; 2]; HALF].into_iter().chain(inp.iter().copied()).collect();
            let (mut n, mut out) = (0u64, Vec::new());
            loop {
                let (i, mut acc) = (HALF as isize + (n / to as u64) as isize, [0f32; 2]);
                if i as usize + HALF >= inp.len() {
                    return out;
                }
                let fr = ((n % to as u64) as f64 / to as f64) as f32;
                for k in (1 - HALF as isize)..=(HALF as isize) {
                    let at = (k as f32 - fr + HALF as f32) * PH as f32;
                    let j = at as usize;
                    let w = tab[j] + (tab[(j + 1).min(tab.len() - 1)] - tab[j]) * (at - j as f32);
                    let s = inp[(i + k) as usize];
                    acc = [acc[0] + s[0] * w, acc[1] + s[1] * w];
                }
                out.push(acc);
                n += from as u64;
            }
        }
        let mut x = 7u32;
        let mut noise = || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as f32 / (1 << 23) as f32 - 1.
        };
        let song: Vec<[f32; 2]> = (0..30_000).map(|_| [noise(), noise()]).collect();
        for (from, to) in [(44_100, 48_000), (48_000, 44_100), (48_000, 16_000), (22_050, 48_000), (44_100, 192_000), (48_000, 48_000), (37_801, 48_000)] {
            let (was, mut r, mut now) = (looked_up(from, to, &song), Resampler::new(from, to), Vec::new());
            for again in 0..2 {
                now.clear();
                for piece in song.chunks([960, 7][again]) {
                    r.run(piece, &mut now);
                }
                r.reset();
                if from == to {
                    assert_eq!(now, song);
                    continue;
                }
                assert_eq!(now.len(), was.len(), "{from} to {to}");
                let most = now.iter().zip(&was).map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs())).fold(0f32, f32::max);
                assert!(most < 5e-6, "{from} to {to}: {most}");
            }
        }
    }
    // the stretch, fed as the output asks (10 ms at a time) till it has nothing more to give (the whole song given it)
    fn stretched(inp: &[[f32; 2]], speed: f64) -> Vec<[f32; 2]> {
        let (mut b, mut s, mut out) = (inp.iter().copied().collect::<VecDeque<_>>(), Stretch::new(48_000), Vec::new());
        loop {
            let n0 = out.len();
            s.run(&mut b, 480, speed, true, &mut out);
            if out.len() == n0 {
                return out;
            }
        }
    }
    fn tones(hz: &[f32], secs: usize) -> Vec<[f32; 2]> {
        (0..48_000 * secs).map(|i| { let v = hz.iter().map(|f| (TAU * f * i as f32 / 48_000.).sin()).sum::<f32>() * 0.5 / hz.len() as f32; [v, v] }).collect()
    }
    // a tone sped up keeps its pitch (its zero crossings: still 440 Hz), lasts 1/speed as long, stays as loud, with no
    // step in it steeper than the tone's own (a click)
    #[test]
    fn stretch_keeps_the_pitch_at_a_speed() {
        let inp = tones(&[440.], 4);
        for speed in [1.25, 1.5, 1.75, 2., 0.8] {
            let out = stretched(&inp, speed);
            let heard = out.len() as f64 * speed; // (the song's frames those played)
            assert!((heard - inp.len() as f64).abs() < 0.05 * 48_000., "{speed}×: {} frames for {}", out.len(), inp.len());
            let mid = &out[4800..out.len() - 4800];
            let up = mid.windows(2).filter(|w| w[0][0] < 0. && w[1][0] >= 0.).count();
            let hz = up as f64 * 48_000. / (mid.len() - 1) as f64;
            assert!((hz - 440.).abs() < 1., "{speed}×: {hz} Hz");
            let steep = mid.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0f32, f32::max);
            assert!(steep < 0.5 * TAU * 440. / 48_000. * 1.05, "{speed}×: a step of {steep}");
            for c in mid.chunks_exact(480) {
                let peak = c.iter().map(|s| s[0].abs()).fold(0f32, f32::max);
                assert!((peak - 0.5).abs() < 0.01, "{speed}×: a peak of {peak}");
            }
        }
    }
    // at 1× it gives the song back as it is, to its last frame (the speed changed back mid-song: nothing heard of it)
    #[test]
    fn stretch_is_the_song_itself_at_1x() {
        let inp = tones(&[440., 1250.], 1);
        let out = stretched(&inp, 1.);
        assert!(out.len() >= inp.len(), "{}", out.len());
        assert!(out.iter().zip(&inp).all(|(a, b)| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6));
    }
    // at a speed it plays to the song's end too (its last ~40 ms were left out): its time the song's own, to within a
    // hop (10 ms played)
    #[test]
    fn stretch_plays_to_the_end() {
        let inp = tones(&[440.], 1);
        for speed in [0.8, 1.25, 1.5, 2.] {
            let heard = stretched(&inp, speed).len() as f64 * speed;
            assert!(heard >= inp.len() as f64 && heard < inp.len() as f64 + 480. * speed, "{speed}×: {heard} of {}", inp.len());
        }
    }
    // the spectrum of a full-scale 1 kHz tone peaks at its bin (1000 / (48000/1024) ≈ 21)
    #[test]
    fn spectrum_finds_the_tone() {
        let mut s = Spectrum::new();
        let x: Vec<f32> = (0..FFT).map(|i| (TAU * 1000. * i as f32 / 48_000.).sin()).collect();
        let mut out = vec![0u8; FFT / 2];
        for _ in 0..20 {
            s.run(&x, -100., -10., &mut out);
        }
        let top = out.iter().enumerate().max_by_key(|(_, v)| **v).unwrap().0;
        assert!((20..=22).contains(&top), "{top}");
    }
    // a peaking band at +6 dB lifts its own frequency by ~6 dB
    #[test]
    fn peaking_band_lifts_its_frequency() {
        let mut b = Bq::default();
        b.set(1, 1000., 1.4, 6., 48_000.);
        let mut peak = 0f32;
        for i in 0..48_000 {
            let v = (TAU * 1000. * i as f32 / 48_000.).sin();
            let y = b.run([v, v]);
            if i > 24_000 { peak = peak.max(y[0].abs()); }
        }
        assert!((20. * peak.log10() - 6.).abs() < 0.2, "{peak}");
    }
}
