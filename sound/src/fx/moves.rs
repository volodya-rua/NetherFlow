// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// 360 sound's moving kinds, on top of Space (fx.rs): Wander (the song drifts round you on a path that never comes back
// the same: a slow turn plus two swings whose speeds have no common beat, and a little nearer and farther), Comet (it
// flies round, a tail of echoes left at the places it has just been, each later one softer and duller) and Ping-pong
// (the song hops from ear to ear on the beat, its echoes answering from one ear and the other in turn).
use super::{PI, TAU, A_C};

const TAPS: usize = 8;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Still,
    Wander,
    Comet,
    Pong,
}

pub fn kind(name: &str) -> Kind {
    match name {
        "Wander" => Kind::Wander,
        "Comet" => Kind::Comet,
        "Ping-pong" => Kind::Pong,
        _ => Kind::Still,
    }
}

// Wander's place at t seconds: its angle round the head (0 in front, + to the right) and how far (1 as Orbit, more
// farther). The speeds 1, √2 and the golden ratio never line up, so the path never repeats; at most about 0.45 rad/s
pub fn wander(t: f64) -> (f64, f64) {
    let (s2, g) = (std::f64::consts::SQRT_2, 1.618_033_988_75);
    let th = TAU * 0.02 * t + 1.9 * (TAU * 0.0113 * t + 0.7).sin() + 1.1 * (TAU * 0.0113 * s2 * 1.7 * t + 2.1).sin();
    let far = 1.1 + 0.3 * (TAU * 0.0097 * g * t + 1.3).sin() + 0.15 * (TAU * 0.0231 * s2 * t).sin();
    (th, far)
}

// Comet's angle at t: about one turn in 6.5 s, a little faster and slower as it goes
pub fn comet(t: f64) -> f64 {
    TAU * 0.15 * t + 0.4 * (TAU * 0.031 * t).sin()
}

// an echo heard from angle th: each ear's level and delay (s), the far ear in the head's shadow
pub(super) fn place(th: f64) -> (f64, f64, f64, f64) {
    let s = th.sin();
    let itd = A_C * (s.asin() + s);
    ((0.5 * (1. - 0.85 * s)).sqrt(), (0.5 * (1. + 0.85 * s)).sqrt(), itd.max(0.), (-itd).max(0.))
}

struct Tap {
    d: f64,   // its delay, s
    g: f64,   // how loud
    cut: f64, // its one-pole's step (duller later, and behind)
    to: (f64, f64, f64, f64),
    now: (f64, f64, f64, f64),
    lp: (f64, f64),
}

pub struct Moves {
    sr: f64,
    pub kind: Kind,
    pub t: f64, // the clock, s (frames heard since it started)
    ring: Vec<f64>, // (a power of two, over 2.5 s at the rate: Ping-pong's last echo is 2.4 s back)
    w: usize,
    taps: Vec<Tap>,
    pub far: f64,
    // Ping-pong: where the song is (rad), the ear it hops to (-1 left, 1 right), this frame's loudness, the last half
    // second's, and the time since its last hop (s)
    hop: f64,
    side: f64,
    en: f64,
    avg: f64,
    since: f64,
}

impl Moves {
    pub fn new(sr: f64) -> Self {
        let taps = (0..TAPS).map(|_| Tap { d: 0., g: 0., cut: 1., to: place(0.), now: place(0.), lp: (0., 0.) }).collect();
        Self { sr, kind: Kind::Still, t: 0., ring: vec![0.; ((2.5 * sr) as usize).next_power_of_two()], w: 0, taps, far: 1., hop: 0., side: 1., en: 0., avg: 0., since: 0. }
    }
    // 360 sound turned on again: none of the song before still echoing
    pub fn clear(&mut self) {
        self.ring.fill(0.);
        self.taps.iter_mut().for_each(|t| t.lp = (0., 0.));
    }
    pub fn set(&mut self, name: &str) {
        let k = kind(name);
        if k == self.kind {
            return;
        }
        self.kind = k;
        for (i, tp) in self.taps.iter_mut().enumerate() {
            let i = i as f64;
            (tp.d, tp.g) = match k {
                Kind::Comet => (0.09 * (i + 1.), 0.42 * 0.74f64.powf(i)),
                Kind::Pong => (0.3 * (i + 1.), 0.2 * 0.6f64.powf(i)), // (soft: the song itself is what hops)
                _ => (0., 0.),
            };
            tp.cut = 1. - (-TAU * 6500. * 0.8f64.powf(i) / self.sr).exp();
        }
        self.retarget();
        for tp in &mut self.taps {
            tp.now = tp.to;
        }
    }
    // where the song itself is now (Wander and Comet turn it): None, where Space puts it
    pub fn turn(&self) -> Option<f64> {
        match self.kind {
            Kind::Wander => Some(wander(self.t).0),
            Kind::Comet => Some(comet(self.t)),
            Kind::Pong => Some(self.hop),
            _ => None,
        }
    }
    // each echo's place: Comet's where it was d ago, Ping-pong's the other ear from the song's, then the same, in turn
    pub fn retarget(&mut self) {
        for (i, tp) in self.taps.iter_mut().enumerate() {
            let th = match self.kind {
                Kind::Comet => comet(self.t - tp.d),
                Kind::Pong => self.side * if i % 2 == 0 { -PI / 2. } else { PI / 2. },
                _ => 0.,
            };
            let p = place(th);
            tp.to = (p.0, p.1, p.2 * self.sr, p.3 * self.sr);
        }
        self.far = if self.kind == Kind::Wander { wander(self.t).1 } else { 1. };
    }
    // a frame of `n` samples gone by: the clock on, the places after it
    pub fn frame(&mut self, n: usize) {
        if self.kind == Kind::Pong {
            // (a hop on a beat: a frame much louder than the last half second, at least 0.3 s after the last hop — or
            // 1.5 s after it with no beat; over in about 60 ms, never a click)
            let (dt, e) = (n as f64 / self.sr, self.en / n as f64);
            self.since += dt;
            if (e > 2.5 * self.avg && self.since > 0.3) || self.since > 1.5 {
                self.side = -self.side;
                self.since = 0.;
            }
            self.avg += (e - self.avg) * (dt / 0.5).min(1.);
            self.en = 0.;
            self.hop += (self.side * PI / 2. - self.hop) * 0.3;
        }
        if self.kind != Kind::Still {
            self.t += n as f64 / self.sr;
            self.retarget();
        }
    }
    #[inline]
    fn at(&self, back: f64) -> f64 {
        let b = back.max(1.);
        let (i, f) = (b.floor() as usize, b - b.floor());
        let m = self.ring.len() - 1;
        let (a, c) = (self.ring[self.w.wrapping_sub(i) & m], self.ring[self.w.wrapping_sub(i + 1) & m]);
        a + (c - a) * f
    }
    // the song in (mono, its bass out: Space's), the echoes out (left, right)
    #[inline]
    pub fn run(&mut self, x: f64) -> (f64, f64) {
        self.ring[self.w] = x;
        self.w = (self.w + 1) & (self.ring.len() - 1);
        self.en += x * x;
        if !matches!(self.kind, Kind::Comet | Kind::Pong) {
            return (0., 0.);
        }
        let (mut l, mut r) = (0., 0.);
        for i in 0..TAPS {
            let (d, g, cut) = (self.taps[i].d * self.sr, self.taps[i].g, self.taps[i].cut);
            let (to, mut now) = (self.taps[i].to, self.taps[i].now);
            let k = 0.002; // (each echo glides to its new place: no click)
            now = (now.0 + (to.0 - now.0) * k, now.1 + (to.1 - now.1) * k, now.2 + (to.2 - now.2) * k, now.3 + (to.3 - now.3) * k);
            let (xl, xr) = (self.at(d + now.2), self.at(d + now.3));
            let tp = &mut self.taps[i];
            tp.now = now;
            tp.lp.0 += (xl - tp.lp.0) * cut;
            tp.lp.1 += (xr - tp.lp.1) * cut;
            l += tp.lp.0 * g * now.0;
            r += tp.lp.1 * g * now.1;
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Wander: smooth (no step bigger than its slow speed allows) and never the same: the path's places a minute apart,
    // over ten minutes, never all close to an earlier stretch's
    #[test]
    fn wander_is_smooth_and_never_repeats() {
        let dt = 1. / 187.5; // (a frame: 256 samples at 48 kHz)
        let mut last = wander(0.).0;
        let mut top: f64 = 0.;
        for i in 1..(600. / dt) as usize {
            let th = wander(i as f64 * dt).0;
            top = top.max(((th - last) / dt).abs());
            last = th;
        }
        assert!(top < 0.6, "fastest {top} rad/s");
        let path = |t0: f64| (0..60).map(move |s| { let (th, far) = wander(t0 + s as f64); (th.sin(), th.cos(), far) }).collect::<Vec<_>>();
        let a = path(0.);
        for t0 in (5..600).step_by(5) {
            let b = path(t0 as f64);
            let d: f64 = a.iter().zip(&b).map(|(p, q)| (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2) + (p.2 - q.2).powi(2)).sum::<f64>() / 60.;
            assert!(d > 0.02, "the minute from {t0} s is the first one again ({d})");
        }
        // (and it goes all the way round, both ways: not a swing in front)
        let ths: Vec<f64> = (0..600).map(|s| wander(s as f64).0).collect();
        assert!(ths.iter().any(|t| t.cos() < -0.9) && ths.iter().any(|t| t.sin() > 0.9) && ths.iter().any(|t| t.sin() < -0.9));
    }
    // the song through Space as Wander: the ears' level difference, half a second at a time over two minutes, goes to
    // both sides and glides there (no jump); Comet's, a twentieth of a second at a time, swings both ways as fast
    #[test]
    fn the_stereo_image_moves() {
        use super::super::{mode, Space};
        for (name, secs, win, most) in [("Wander", 120, 24_000, 6.), ("Comet", 20, 2_400, 3.)] {
            let mut sp = Space::new(48_000., mode(name).unwrap());
            sp.set(name);
            let mut ild = vec![];
            let (mut el, mut er, mut seed) = (0., 0., 3u64);
            for i in 0..48_000 * secs {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let v = ((seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.5; // (noise: a tone would beat with its echoes)
                let (l, r) = sp.run(v, v);
                (el, er) = (el + l * l, er + r * r);
                if i % win == win - 1 && i > 4_800 {
                    ild.push(10. * (el / er).log10());
                    (el, er) = (0., 0.);
                }
            }
            let jump = ild.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f64::max);
            let (lo, hi) = ild.iter().fold((0f64, 0f64), |a, &x| (a.0.min(x), a.1.max(x)));
            eprintln!("{name}: level difference {lo:.1} to {hi:.1} dB, biggest step {jump:.1} dB");
            assert!(lo < -3. && hi > 3., "{name} stays on one side: {lo} {hi}");
            assert!(jump < most, "{name} jumps {jump} dB");
        }
    }
    // the echoes: Comet's each where it was, later ones softer; Ping-pong's from one ear and the other in turn
    #[test]
    fn echoes_land_where_they_should() {
        let mut m = Moves::new(48_000.);
        m.set("Ping-pong");
        for i in 1..TAPS {
            assert!(m.taps[i].g < m.taps[i - 1].g);
        }
        // an impulse in, the song on the right: each echo at its time, the first in the left ear, the next in the right...
        let mut out = vec![];
        for n in 0..130_000 {
            out.push(m.run(if n == 0 { 1. } else { 0. }));
        }
        for i in 0..TAPS {
            let c = (0.3 * (i + 1) as f64 * 48_000.) as usize;
            let (el, er) = out[c - 200..c + 2000].iter().fold((0., 0.), |a, o| (a.0 + o.0 * o.0, a.1 + o.1 * o.1));
            assert!(el + er > 1e-6, "echo {i} missing");
            assert!(if i % 2 == 0 { el > 10. * er } else { er > 10. * el }, "echo {i}: left {el} right {er}");
        }
        let mut c = Moves::new(48_000.);
        c.set("Comet");
        c.frame(48_000 * 3);
        for (i, tp) in c.taps.iter().enumerate() {
            let want = place(comet(3. - tp.d));
            assert!((tp.to.0 - want.0).abs() < 1e-9 && (tp.to.1 - want.1).abs() < 1e-9, "tap {i}");
        }
    }
    // Ping-pong through Space: a beat every half second (a click of noise), the song in one ear and then the other, hopping
    // on the beats
    #[test]
    fn ping_pong_hops_on_the_beat() {
        use super::super::{mode, Space};
        let mut sp = Space::new(48_000., mode("Ping-pong").unwrap());
        sp.set("Ping-pong");
        let (mut seed, mut sides) = (5u64, vec![]);
        let (mut el, mut er) = (0., 0.);
        for i in 0..48_000 * 8 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let w = (seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
            let v = w * (0.05 + 0.6 * (-((i % 24_000) as f64) / 2_000.).exp());
            let (l, r) = sp.run(v, v);
            (el, er) = (el + l * l, er + r * r);
            if i % 12_000 == 11_999 {
                sides.push(10. * (el / er).log10());
                (el, er) = (0., 0.);
            }
        }
        eprintln!("Ping-pong, each quarter second: {sides:.0?}");
        // (a quarter second with a beat in it holds the hop; the next, the song in one ear, its last echo in the other)
        let strong: Vec<f64> = sides[4..].iter().copied().filter(|d| d.abs() > 6.).collect();
        let flips = strong.windows(2).filter(|w| w[0].signum() != w[1].signum()).count();
        assert!(strong.len() >= 10 && flips * 10 >= (strong.len() - 1) * 8, "hops: {sides:?}");
    }
    // at 192 kHz too: Ping-pong's last echo 2.4 s back, none before the first (0.3 s)
    #[test]
    fn echoes_at_a_high_rate() {
        let sr = 192_000.;
        let mut m = Moves::new(sr);
        m.set("Ping-pong");
        let out: Vec<f64> = (0..(2.5 * sr) as usize).map(|n| { let o = m.run(if n == 0 { 1. } else { 0. }); o.0.abs() + o.1.abs() }).collect();
        assert!(out[..(0.29 * sr) as usize].iter().all(|&x| x < 1e-9), "an echo before the first");
        let c = (2.4 * sr) as usize;
        assert!(out[c - 800..c + 8000].iter().any(|&x| x > 1e-4), "the last echo missing");
    }
}
