// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Singer close: the voice right in front of you, or at your ear, close and dry, the music behind it. The voice is
// what's in the middle: each band alike in both ears (Space's own measure, fx.rs) and in the voice's range, its 's' and
// breath too (to 11 kHz); a drum hit there (its bands jumping at once) is left half to the music. It's given presence
// (3 kHz up, the top softened) and made clearly louder than the music — 7 dB more against it in front, 9 at your ear —
// while the whole stays as loud as the song was (read as the ear weighs it, over about 3 s, so nothing ducks with each
// sung line). At your ear: the voice in the left ear, the right ear hearing it as a head would — 14 dB under, duller,
// 0.65 ms later. The music gives the voice room (a little less of its own middle at 2.5 kHz) and keeps its width as it
// was. Turned on and off against the song as late as it is (the STFT's 21 ms), never against the song as it comes: no
// echo, no repeat. On a loud master, the louder voice's peaks would reach the master, which would duck the whole song
// with each sung line: it's all turned down a little, slowly, instead.
use super::tools::{k, kweight, two, Edge, Guard};
use super::{Biq, Glide, Space, Stft};

pub struct Near {
    s: Stft,
    ll: Vec<f64>,
    rr: Vec<f64>,
    x: Vec<f64>,
    bar: Vec<[f64; 3]>, // (each band's: where the voice begins, 1 over how far it is to all voice, the voice's range)
    jump: Vec<f64>,     // (each band's power over its last 100 ms, and all of the voice's range's: a drum's hit, kept
    half: Vec<bool>,    // out of the voice)
    all: f64,
    kj: f64,
    mid: Vec<f64>,      // (the song's middle, as late as the STFT's out)
    dry: Vec<[f64; 2]>, // (the song, as late)
    mi: usize,
    front: [Biq; 3],    // (in front: presence at 3 kHz, warmth at 180 Hz, the top softened)
    near: [Biq; 3],     // (at your ear, the near ear: presence, the top softened, closer lows)
    shade: Biq,         // (the far ear: the head's shade …)
    far: Vec<f64>,      // (… and 0.65 ms later)
    fi: usize,
    mus: Biq,           // (the music's middle: out of the voice's way at 2.5 kHz)
    kw: [[Biq; 2]; 3],  // (as the ear weighs them: the voice as heard, the music, the song)
    acc: [f64; 3],
    e: [f64; 3],
    kh: f64,
    hn: usize,
    gv: Glide,
    gm: Glide,
    ear: Glide,
    edge: Edge,
    guard: Guard,
    pub boost: f64, // (the booster after it: the voice's peaks kept from the master, there too)
    sr: f64,
    #[cfg(test)]
    pub(crate) follows: bool, // (a stem heard as the whole song has it: its mask and gains copied, not its own)
}

impl Near {
    const TRIM: f64 = 0.933; // (-0.6 dB)
    pub fn new(sr: f64) -> Self {
        let (n, b) = (Space::N, Space::N / 2 + 1);
        let bar = (0..b)
            .map(|k| {
                let f = k as f64 * sr / n as f64;
                let x = ((f - 3500.) / 1000.).clamp(0., 1.);
                let (lo, hi) = (0.6 - 0.2 * x, 0.95 - 0.1 * x);
                [lo, 1. / (hi - lo), ((f - 100.) / 100.).clamp(0., 1.) * ((11000. - f) / 3000.).clamp(0., 1.)]
            })
            .collect();
        let eq = |set: &[(u8, f64, f64, f64)]| {
            let mut f = [Biq::default(); 3];
            for (b, &(kind, hz, q, g)) in f.iter_mut().zip(set) {
                b.set(kind, hz, q, g, sr);
            }
            f
        };
        let mut near = eq(&[(1, 3000., 1., 2.), (2, 7000., 1., -2.), (1, 3000., 1., 0.)]);
        near[2].shelf(true, 250., 1., 3., sr);
        let (p, q) = ((-super::TAU * 800. / sr).exp(), (-super::TAU * 2500. / sr).exp());
        let (mut shade, kk) = (Biq::default(), (1. - p) / (1. - q));
        shade.first(kk, -kk * q, -p);
        let mut mus = Biq::default();
        mus.set(1, 2500., 0.6, -3., sr);
        Self {
            s: Stft::new(n),
            ll: vec![0.; b],
            rr: vec![0.; b],
            x: vec![0.; b],
            bar,
            jump: vec![0.; b],
            half: vec![false; b],
            all: 0.,
            kj: k(0.1, sr / (n / 4) as f64),
            mid: vec![0.; n],
            dry: vec![[0.; 2]; n],
            mi: 0,
            front: eq(&[(1, 3000., 1., 3.), (1, 180., 0.9, 1.5), (2, 7000., 1., -2.5)]),
            near,
            shade,
            far: vec![0.; (0.00065 * sr).round().max(1.) as usize],
            fi: 0,
            mus,
            kw: [kweight(sr), kweight(sr), kweight(sr)],
            acc: [0.; 3],
            e: [0.; 3],
            kh: k(3., sr / (n / 4) as f64),
            hn: 0,
            gv: Glide::new(1., 0.05, sr),
            gm: Glide::new(1., 0.05, sr),
            ear: Glide::new(0., 0.05, sr),
            edge: Edge::new(n + n, 0.05, sr),
            guard: Guard::new(sr),
            boost: 1.,
            sr,
            #[cfg(test)]
            follows: false,
        }
    }
    /// 0 off, 1 in front, 2 at your ear
    pub fn set(&mut self, how: u32) {
        if how > 0 && !self.busy() {
            *self = Self { ear: Glide::new(if how == 2 { 1. } else { 0. }, 0.05, self.sr), boost: self.boost, ..Self::new(self.sr) };
        }
        if how > 0 {
            self.ear.to = if how == 2 { 1. } else { 0. };
        }
        self.edge.set(how > 0);
    }
    pub fn busy(&self) -> bool {
        self.edge.busy()
    }
    #[cfg(test)]
    fn own(&self) -> bool {
        !self.follows
    }
    #[cfg(not(test))]
    fn own(&self) -> bool {
        true
    }
    fn frame(&mut self) {
        self.s.analyse();
        let own = self.own();
        // (a hit — a drum in the middle —: the voice's whole range 3 dB up on its last 100 ms, at once; its bands that
        // jumped 6 dB on theirs only half the voice's. A sung note gliding from band to band moves nothing as a whole)
        if own {
            let p: f64 = (0..self.bar.len()).filter(|&k| self.bar[k][2] > 0.).map(|k| { let (lr, li, rr, ri) = self.s.band(k); lr * lr + li * li + rr * rr + ri * ri }).sum();
            let hit = p > 2. * self.all;
            self.all += (p - self.all) * self.kj;
            for k in 0..self.bar.len() {
                let (lr, li, rr, ri) = self.s.band(k);
                let p = lr * lr + li * li + rr * rr + ri * ri;
                self.half[k] = hit && p > 4. * self.jump[k];
                self.jump[k] += (p - self.jump[k]) * self.kj;
            }
        }
        for k in 0..self.bar.len() {
            let (lr, li, rr, ri) = self.s.band(k);
            if own {
                self.ll[k] = 0.85 * self.ll[k] + 0.15 * (lr * lr + li * li);
                self.rr[k] = 0.85 * self.rr[k] + 0.15 * (rr * rr + ri * ri);
                self.x[k] = 0.85 * self.x[k] + 0.15 * (lr * rr + li * ri);
            }
            let (pl, pr) = (self.ll[k], self.rr[k]);
            let psi = (pl - pr) / (pl + pr + 1e-20);
            let alike = self.x[k].max(0.) / (pl * pr + 1e-30).sqrt();
            let [lo, w, band] = self.bar[k];
            let mut v = ((alike * (1. - psi * psi) - lo) * w).clamp(0., 1.) * band;
            if self.half[k] {
                v *= 0.5;
            }
            let (mr, mi) = ((lr + rr) * 0.5 * v, (li + ri) * 0.5 * v);
            self.s.el[2 * k] = lr - mr;
            self.s.el[2 * k + 1] = li - mi;
            self.s.er[2 * k] = rr - mr;
            self.s.er[2 * k + 1] = ri - mi;
        }
        self.s.synthesise();
    }
    // a sample in: the voice, the music (left, right) and the song itself, all Space::N late
    #[inline]
    pub fn split(&mut self, l: f64, r: f64) -> (f64, f64, f64, [f64; 2]) {
        let ((ml, mr), due) = self.s.push(l, r);
        let (m, d) = (self.mid[self.mi], self.dry[self.mi]);
        self.mid[self.mi] = (l + r) * 0.5;
        self.dry[self.mi] = [l, r];
        self.mi = (self.mi + 1) % self.mid.len();
        if due {
            self.frame();
        }
        (m - (ml + mr) * 0.5, ml, mr, d)
    }
    #[inline]
    pub fn run(&mut self, l: f64, r: f64) -> (f64, f64) {
        let (v, ml, mr, d) = self.split(l, r);
        let fresh = self.edge.wait > Space::N; // (its STFT not yet full: nothing of it read)
        let (lag, mix) = self.edge.step();
        if fresh {
            return (l, r);
        }
        // (the music: its middle out of the voice's way, its sides as they were)
        let (mm, ms) = (self.mus.run((ml + mr) * 0.5, 0), (ml - mr) * 0.5);
        let (ml, mr) = (mm + ms, mm - ms);
        // (the voice: in front, and at your ear — the far ear 14 dB under through the head's shade, 0.65 ms late)
        let f = self.front.iter_mut().fold(v, |x, b| b.run(x, 0));
        let nr = self.near.iter_mut().fold(v, |x, b| b.run(x, 0));
        let late = self.far[self.fi];
        self.far[self.fi] = self.shade.run(nr, 0) * 0.19953;
        self.fi = (self.fi + 1) % self.far.len();
        let e = self.ear.next();
        let (vl, vr) = (f + e * (nr - f), f + e * (late - f));
        // (as loud as the song: each hop, the voice's, the music's and the song's loudness over about 3 s — the voice D dB
        // over the music, the two together as loud as the song was; the voice at most 9 dB up, the music 9 dB down)
        for (i, (a, b)) in [(vl, vr), (ml, mr), (d[0], d[1])].into_iter().enumerate() {
            let w = &mut self.kw[i];
            let (a, b) = (two(w, a, 0), two(w, b, 1));
            self.acc[i] += a * a + b * b;
        }
        self.hn += 1;
        if self.hn == self.s.h {
            self.hn = 0;
            for i in 0..3 {
                self.e[i] += (self.acc[i] / self.s.h as f64 - self.e[i]) * self.kh;
                self.acc[i] = 0.;
            }
            self.guard.ceiling(self.boost);
            let r2 = 10f64.powf((7. + 2. * e) / 10.);
            let both = r2 * self.e[0] + self.e[1];
            if self.own() && self.e[2] > 1e-14 && both > 1e-14 {
                let gm = (self.e[2] / both).sqrt();
                (self.gm.to, self.gv.to) = (gm.max(0.355), (r2.sqrt() * gm).min(2.818));
            }
        }
        let (gv, gm) = (self.gv.next(), self.gm.next());
        let (pl, pr) = ((gv * vl + gm * ml) * Self::TRIM, (gv * vr + gm * mr) * Self::TRIM);
        let h = if self.own() { self.guard.gain((pl, pr), false) } else { self.guard.g };
        if lag < 1. {
            return (l + lag * (d[0] - l), r + lag * (d[1] - r));
        }
        (d[0] + mix * (h * pl - d[0]), d[1] + mix * (h * pr - d[1]))
    }
    // (a stem test: this one hears its stem as the whole song's Near does — the same mask, gains and fades)
    #[cfg(test)]
    pub(crate) fn follow(&mut self, lead: &Near) {
        self.follows = true;
        self.ll.copy_from_slice(&lead.ll);
        self.rr.copy_from_slice(&lead.rr);
        self.x.copy_from_slice(&lead.x);
        self.half.copy_from_slice(&lead.half);
        (self.gv, self.gm, self.ear, self.edge, self.guard) = (lead.gv, lead.gm, lead.ear, lead.edge, lead.guard);
    }
}

#[cfg(test)]
mod tests {
    use super::super::TAU;
    use super::*;
    fn corr(a: &[f64], b: &[f64]) -> f64 {
        let (ab, aa, bb) = a.iter().zip(b).fold((0., 0., 0.), |s, (x, y)| (s.0 + x * y, s.1 + x * x, s.2 + y * y));
        ab / (aa * bb).sqrt()
    }
    // a voice in the middle (a tone in both ears, gliding a little) with music only at the sides (noise, each ear its
    // own): the voice comes out as the voice, the sides hardly in it; then the voice alone: in front both ears alike,
    // at your ear the left far over the right
    #[test]
    fn singer_close_takes_the_middle() {
        let sr = 48_000.;
        let mut seed = 1u64;
        let mut noise = move || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.5 };
        let len = 96_000;
        let voice: Vec<f64> = (0..len).map(|i| { let t = i as f64 / sr; 0.3 * (TAU * (440. + 30. * (TAU * 3. * t).sin()) * t).sin() }).collect();
        let sides: Vec<(f64, f64)> = (0..len).map(|_| (noise(), noise())).collect();
        let mut near = Near::new(sr);
        let out: Vec<(f64, f64, f64, [f64; 2])> = (0..len).map(|i| near.split(voice[i] + sides[i].0, voice[i] + sides[i].1)).collect();
        let n = Space::N;
        let got: Vec<f64> = out[n + 24_000..].iter().map(|o| o.0).collect();
        let want = &voice[24_000..len - n];
        let c = corr(&got, want);
        assert!(c > 0.9, "the voice out is like the voice in by {c}");
        let side_in_voice: f64 = got.iter().zip(want).map(|(g, w)| (g - w).powi(2)).sum::<f64>() / want.iter().map(|w| w * w).sum::<f64>();
        assert!(side_in_voice < 0.2, "{side_in_voice} of the voice's power is the sides'");
        let rest_l: Vec<f64> = out[n + 24_000..].iter().map(|o| o.1).collect();
        assert!(corr(&rest_l, want).abs() < 0.3, "the voice left in the rest: {}", corr(&rest_l, want));
        let level = |how: u32| {
            let mut s = Near::new(sr);
            s.set(how);
            let o: Vec<(f64, f64)> = voice.iter().map(|&v| s.run(v, v)).collect();
            o[60_000..].iter().fold((0., 0.), |a, x| (a.0 + x.0 * x.0, a.1 + x.1 * x.1))
        };
        let (fl, fr) = level(1);
        assert!((10. * (fl / fr).log10()).abs() < 0.1, "in front: {fl} {fr}");
        let (el, er) = level(2);
        assert!(10. * (el / er).log10() > 12., "at your ear: {el} {er}");
    }

    // turned on: once it's in, as late as its STFT, always — the song moved late only in one short move (15 ms) before
    // it's faded in; let go, it rests and is the song itself as it comes; turned on again, it starts from the song as it
    // comes, nothing of before
    #[test]
    fn comes_and_goes_without_an_echo() {
        let sr = 48_000.;
        let mut s = Near::new(sr);
        let tone: Vec<f64> = (0..96_000).map(|i| 0.3 * (TAU * 330. * i as f64 / sr).sin()).collect();
        s.set(1);
        let mut moved = 0;
        for (i, &v) in tone.iter().enumerate() {
            s.run(v, v);
            if s.edge.lag > 0. && s.edge.lag < 1. {
                moved += 1;
                assert_eq!(s.edge.mix, 0., "faded in only once it's late: sample {i}");
            }
        }
        assert!(moved <= 721, "{moved} samples moving");
        s.set(0);
        for &v in &tone[..9600] {
            s.run(v, v);
        }
        assert!(!s.busy(), "let go");
        s.set(1);
        assert_eq!(s.run(0.25, 0.1), (0.25, 0.1), "the song as it comes, nothing of before");
    }
}
