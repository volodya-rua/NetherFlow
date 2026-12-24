// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Feel the bass: a connected game controller rumbles with the kick. A rumble motor can't follow sound: it takes 40 ms
// or more to spin up, and turning slowly it's hardly felt at all (its push goes with its speed squared). So each kick is
// found as it comes (Kick, on the sound's own thread: the 30-120 Hz lows' level jumping 9 dB or more over the 40 ms
// before it, on the song's own level), and the controller is given a shaped push for it (Plan): full speed for 25-35 ms
// to spin it up, then held, then let go quickly, stopped once it would be too slow to feel. Light: only the main hits
// (the ones standing out as much as the strongest of late), a firm push; Strong: every kick, harder and longer, and the
// small motor's snap on a big one. Each push sent 40 ms before its kick is heard (the motor's spin-up, and touch a
// little first; at once if that's past): felt with the sound, Bluetooth headphones too. The controller (Pads, on a tick
// of its own, every 3 ms) gets it through XInput, told only when it changes. No controller: nothing happens. Paused,
// off or closed: still at once; off, it's never told anything (another program's rumble left alone).
use crate::fx::Biq;
use std::collections::VecDeque;

/// (s: a push is sent this long before its kick is heard — the motor's 35 ms to spin up, and touch 5 ms first)
pub const LEAD: f64 = 0.04;
const F0: f32 = 0.22; // (slower than this, a motor doesn't start: sent as still)

/// A kick on its way to the controller: when it's heard (s, the engine's clock), where it was found and when that was
/// decided (frames of the sound so far), how strong (0.2 to 1), and for which setting (Light: only the main hits;
/// Strong: every one). fin: its strength as it turned out, for one already on its way.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub heard: f64,
    pub at: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    pub dec: u64,
    pub s: f32,
    pub light: bool,
    pub fin: bool,
}

/// … as the detector tells it: how far back from the sample just read it begins (samples)
#[derive(Clone, Copy, Debug)]
pub struct Found {
    pub back: usize,
    pub s: f32,
    pub light: bool,
    pub fin: bool,
}

struct Pend {
    start: u64,
    lmax: f64,
    ls: f64,
    min40: f64,
    strong: bool,
    light: bool,
}

pub struct Kick {
    bq: [Biq; 3],
    blk: usize,
    nb: usize,
    acc: f64,
    kf: f64,
    ks: f64,
    f: f64,
    s: f64,
    hist: [f64; 40],
    hi: usize,
    i: u64,
    last: i64,
    last_light: i64,
    amax: f64,
    tmax: f64,
    pend: Option<Pend>,
}

impl Kick {
    pub fn new(fs: f64) -> Self {
        let mut bq = [Biq::default(); 3];
        bq[0].set(4, 30., -3.01, 0., fs);
        bq[1].set(3, 120., -3.01, 0., fs);
        bq[2].set(3, 120., -3.01, 0., fs);
        let blk = (fs / 1000.).round().max(1.) as usize; // (read 1000 times a second)
        let k = |t: f64| 1. - (-(blk as f64) / (t * fs)).exp();
        Self { bq, blk, nb: 0, acc: 0., kf: k(0.004), ks: k(1.5), f: 0., s: 0., hist: [-120.; 40], hi: 0, i: 0, last: -1_000_000, last_light: -1_000_000, amax: -99., tmax: 0., pend: None }
    }
    // the kick being read, as far as it's known: a Strong push once it surely counts (its peak no more than 3 dB under
    // the lows' own level over 1.5 s), a Light one once it's surely a main hit — 12 dB over the 40 ms before it, over
    // the lows' own level, and within 2.5 dB of the strongest hit of late (that falling 3 dB a second), 180 ms after the
    // last; after 2 s without one, the next as strong as that, whatever its jump (a loud master)
    fn choose(&mut self, i: u64, out: &mut Vec<Found>) {
        let blk = self.blk;
        let Some(p) = self.pend.as_mut() else { return };
        let (a, rise) = (p.lmax - p.ls, p.lmax - p.min40);
        let (back, s) = ((i + 1 - p.start) as usize * blk, (0.5 + a / 8.).clamp(0.2, 1.) as f32);
        if !p.strong && a >= -3. {
            p.strong = true;
            out.push(Found { back, s, light: false, fin: false });
        }
        if p.strong && !p.light {
            let best = self.amax - 3. * (p.start as f64 - self.tmax) / 1000.;
            let gap = p.start as i64 - self.last_light;
            if if gap > 2000 { a >= best - 2.5 } else { rise >= 12. && a >= 0. && a >= best - 2.5 && gap >= 180 } {
                p.light = true;
                out.push(Found { back, s, light: true, fin: false });
            }
        }
    }
    /// a sample of what's heard (both ears together, the volume taken out); the kicks found, into `out`
    #[inline]
    pub fn run(&mut self, x: f64, out: &mut Vec<Found>) {
        let y = self.bq.iter_mut().fold(x, |y, b| b.run(y, 0));
        self.acc += y * y;
        self.nb += 1;
        if self.nb < self.blk {
            return;
        }
        let e = self.acc / self.blk as f64;
        (self.acc, self.nb) = (0., 0);
        self.f += (e - self.f) * self.kf;
        // (the lows' own level: over its first 80 ms, their average so far — just turned on, no kick out of nothing)
        self.s += (self.f - self.s) * if self.i < 80 { 1. / (self.i + 1) as f64 } else { self.ks };
        let (l, ls) = (10. * (self.f + 1e-12).log10(), 10. * (self.s + 1e-12).log10());
        let min40 = self.hist.iter().cloned().fold(f64::MAX, f64::min);
        self.hist[self.hi] = l;
        self.hi = (self.hi + 1) % 40;
        let i = self.i;
        self.i += 1;
        if let Some(p) = self.pend.as_mut() {
            if l > p.lmax {
                (p.lmax, p.ls) = (l, ls);
            }
        } else if i >= 80 && i as i64 - self.last >= 100 && l > -60. && l - min40 >= 9. {
            self.pend = Some(Pend { start: i, lmax: l, ls, min40, strong: false, light: false });
        } else {
            return;
        }
        self.choose(i, out);
        let p = self.pend.as_ref().unwrap();
        if i - p.start >= 14 {
            // (its peak's past, 15 ms on: how strong it was, for the next ones)
            let (a, start, light, strong) = (p.lmax - p.ls, p.start, p.light, p.strong);
            self.pend = None;
            if strong {
                // (the strongest of late: not from the first 1.5 s, while the lows' own level is still being read — a
                // kick then stands out more than it truly does)
                if start >= 1500 && a >= self.amax - 3. * (start as f64 - self.tmax) / 1000. {
                    (self.amax, self.tmax) = (a, start as f64);
                }
                if light {
                    self.last_light = start as i64;
                }
                self.last = start as i64;
                let (back, s) = ((i + 1 - start) as usize * self.blk, (0.5 + a / 8.).clamp(0.2, 1.) as f32);
                out.push(Found { back, s, light: false, fin: true });
                if light {
                    out.push(Found { back, s, light: true, fin: true });
                }
            }
        }
    }
}

/// a push, `t` s in, for strength s: how fast each motor turns (big, small; 0 to 1). Light: full for 25 ms, then
/// 0.55-0.8 for 40 ms, then let go over 40 ms; Strong: full for 35 ms, then 0.76-1 for 50 ms, let go over 50 ms, and the
/// small motor's snap (0.6 of s for 40 ms) on a big one; stopped once it would be too slow to feel (a quarter)
pub fn push(t: f64, s: f32, how: u32) -> (f32, f32) {
    if t < 0. {
        return (0., 0.);
    }
    let (kick, hold, a, tau) = if how == 2 { (0.035, 0.05, 0.7 + 0.3 * s, 0.05) } else { (0.025, 0.04, 0.55 + 0.25 * s, 0.04) };
    let big = if t < kick { 1. } else if t < kick + hold { a } else { a * (-(t - kick - hold) / tau).exp() as f32 };
    let small = if how == 2 && s >= 0.75 && t < 0.04 { 0.6 * s } else { 0. };
    (if big < 0.25 { 0. } else { big }, small)
}

struct Pulse {
    start: f64,
    at: u64,
    s: f32,
    light: bool,
}

/// the pushes under way
#[derive(Default)]
pub struct Plan {
    p: Vec<Pulse>,
}

impl Plan {
    /// a kick's push, begun at `start` — or, for one already under way, its strength as it turned out
    pub fn add(&mut self, start: f64, h: &Hit) {
        if let Some(q) = self.p.iter_mut().find(|q| q.at == h.at && q.light == h.light) {
            q.s = h.s;
        } else if !h.fin {
            self.p.push(Pulse { start, at: h.at, s: h.s, light: h.light });
        }
    }
    pub fn clear(&mut self) {
        self.p.clear();
    }
    /// how fast each motor turns at `now` (Light 1, Strong 2): the strongest of the pushes under way
    pub fn at(&mut self, now: f64, how: u32) -> (f32, f32) {
        self.p.retain(|q| now - q.start < 0.6);
        self.p.iter().filter(|q| q.light == (how == 1)).map(|q| push(now - q.start, q.s, how)).fold((0., 0.), |a, b| (a.0.max(b.0), a.1.max(b.1)))
    }
}

// the controllers: told only when what they'd feel has changed; one not there asked again every 2 s
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Pads {
    there: [bool; 4],
    sent: (u16, u16),
    probe: f64,
    plan: Plan,
    set: fn(u32, u16, u16) -> bool, // (controller i told how fast its big and small motors turn: true, it's there)
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Pads {
    #[cfg(windows)]
    pub fn new() -> Self {
        Self::with(|i, big, small| {
            use windows::Win32::UI::Input::XboxController::{XInputSetState, XINPUT_VIBRATION};
            unsafe { XInputSetState(i, &XINPUT_VIBRATION { wLeftMotorSpeed: big, wRightMotorSpeed: small }) == 0 }
        })
    }
    pub fn with(set: fn(u32, u16, u16) -> bool) -> Self {
        Self { there: [false; 4], sent: (0, 0), probe: f64::MIN, plan: Plan::default(), set }
    }
    /// each tick: now (s, the engine's clock), how strong (0 off, 1 Light, 2 Strong; 0 when nothing plays), and the
    /// kicks found so far — each taken once it's due (LEAD before it's heard)
    pub fn tick(&mut self, now: f64, how: u32, hits: &mut VecDeque<Hit>) {
        if how == 0 {
            hits.clear();
            self.plan.clear();
        }
        while let Some(h) = hits.front().copied() {
            if h.heard - LEAD > now {
                break;
            }
            hits.pop_front();
            if (how == 1) == h.light {
                self.plan.add(now, &h);
            }
        }
        if how == 0 && self.sent == (0, 0) {
            return; // (off and still: never asks, never stills another program's rumble)
        }
        let (b, s) = self.plan.at(now, how);
        let q = |v: f32| if v < F0 { 0 } else { (v.min(1.) * 65535.) as u16 };
        let want = (q(b), q(s));
        let ask = now - self.probe >= 2.;
        if want == self.sent && !ask {
            return;
        }
        if ask {
            self.probe = now;
        }
        for (i, t) in self.there.iter_mut().enumerate() {
            if *t || ask {
                *t = (self.set)(i as u32, want.0, want.1);
            }
        }
        self.sent = want;
    }
    pub fn stop(&mut self) {
        let now = self.probe; // (not a look for controllers: only the ones there stilled)
        self.tick(now, 0, &mut VecDeque::new());
    }
}

// every controller still at once (the engine's end, from the thread that hears quit)
#[cfg(windows)]
pub fn still() {
    use windows::Win32::UI::Input::XboxController::{XInputSetState, XINPUT_VIBRATION};
    for i in 0..4 {
        let _ = unsafe { XInputSetState(i, &XINPUT_VIBRATION::default()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // a kick track: a kick every half second (a thump falling from 120 to 50 Hz), a hi-hat between, a held bass note
    // under it all: each kick found once, on time (within 10 ms of its start), for both settings, and nothing else
    #[test]
    fn finds_each_kick() {
        let fs = 48_000.;
        let mut seed = 7u32;
        let mut hat = move || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f64 / (1u32 << 24) as f64 - 0.5 };
        let mut k = Kick::new(fs);
        let (mut strong, mut light, mut found) = (vec![], vec![], vec![]);
        let (n, beat) = (48_000 * 8, 24_000);
        let mut ph = 0f64;
        for i in 0..n {
            let t = (i % beat) as f64 / fs;
            ph += std::f64::consts::TAU * (50. + 70. * (-t * 30.).exp()) / fs;
            let kick = if i >= beat { ph.sin() * (-t * 18.).exp() * 0.8 } else { 0. };
            let hh = if (i + beat / 2) % beat < 1500 { hat() * 0.3 } else { 0. };
            let bass = 0.03 * (std::f64::consts::TAU * 55. * i as f64 / fs).sin();
            k.run(kick + hh + bass, &mut found);
            for f in found.drain(..) {
                if !f.fin {
                    (if f.light { &mut light } else { &mut strong }).push(i + 1 - f.back);
                }
            }
        }
        for hits in [&strong, &light] {
            assert_eq!(hits.len(), n / beat - 1, "{hits:?}");
            for (j, h) in hits.iter().enumerate() {
                let at = (j + 1) * beat;
                assert!(*h >= at && *h < at + 480, "kick {j} found {} ms late", (*h as i64 - at as i64) * 1000 / 48_000);
            }
        }
    }

    // a push: full at once, then held, then let go; Strong harder and longer than Light, with the small motor's snap
    #[test]
    fn a_push_spins_the_motor_up() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6;
        assert!(near(push(0.01, 0.5, 1), (1., 0.)));
        assert!(near(push(0.03, 1., 1), (0.8, 0.)));
        assert!(near(push(0.3, 1., 1), (0., 0.)));
        assert!(near(push(0.03, 1., 2), (1., 0.6)));
        assert!(near(push(0.06, 0.5, 2), (0.85, 0.)));
        assert!(push(0.1, 1., 2).0 > push(0.1, 1., 1).0);
        assert!(near(push(-0.001, 1., 2), (0., 0.)));
    }

    // a pretend controller: it rumbles with the kick (the first look asks all four), dies away after, only the one
    // there told; Light only the main hits; off, never told anything
    #[test]
    fn the_controller_rumbles_with_the_kick() {
        use std::sync::Mutex;
        static SAID: Mutex<Vec<(u32, u16, u16)>> = Mutex::new(Vec::new());
        fn pretend(i: u32, big: u16, small: u16) -> bool {
            SAID.lock().unwrap().push((i, big, small));
            i == 0 // (one controller, the first)
        }
        let take = || std::mem::take(&mut *SAID.lock().unwrap());
        let mut p = Pads::with(pretend);
        let hit = |heard: f64, light: bool| Hit { heard, at: (heard * 48_000.) as u64, dec: 0, s: 0.8, light, fin: false };
        let mut q: VecDeque<Hit> = [hit(0.039, false), hit(0.039, true)].into();
        p.tick(0., 2, &mut q);
        let said = take();
        assert_eq!(said.len(), 4, "the first look: all four asked");
        assert!(said[0].0 == 0 && said[0].1 == 65535 && (31450..31460).contains(&said[0].2), "{said:?}");
        let mut t = 0.;
        for _ in 0..150 {
            t += 0.003;
            p.tick(t, 2, &mut q);
        }
        let said = take();
        assert!(said.iter().all(|s| s.0 == 0), "only the one there: {said:?}");
        assert!(said.windows(2).all(|w| w[1].1 <= w[0].1), "dies away: {said:?}");
        assert_eq!(said.last().map(|s| (s.1, s.2)), Some((0, 0)), "still at last");
        let mut q: VecDeque<Hit> = [hit(t + 0.039, false), hit(t + 0.039, true)].into();
        p.tick(t, 1, &mut q);
        let said = take();
        assert!(said.len() == 1 && said[0].1 == 65535 && said[0].2 == 0, "Light: its main hit only, the big motor: {said:?}");
        p.stop();
        take();
        for _ in 0..300 {
            t += 0.003;
            let mut q: VecDeque<Hit> = [hit(t, false)].into();
            p.tick(t, 0, &mut q);
        }
        assert!(take().is_empty(), "off: never told anything");
    }

    // sent 40 ms before it's heard (the motor's spin-up), at once if that's past
    #[test]
    fn felt_as_heard() {
        static SAID: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());
        fn pretend(_: u32, big: u16, _: u16) -> bool {
            SAID.lock().unwrap().push(big);
            true
        }
        let mut p = Pads::with(pretend);
        let mut q: VecDeque<Hit> = [Hit { heard: 1., at: 1, dec: 0, s: 1., light: false, fin: false }].into();
        p.tick(0.95, 2, &mut q);
        assert!(SAID.lock().unwrap().iter().all(|&b| b == 0), "not yet");
        SAID.lock().unwrap().clear();
        p.tick(0.961, 2, &mut q);
        assert_eq!(SAID.lock().unwrap().last(), Some(&65535), "due: 40 ms before it's heard");
        let mut q: VecDeque<Hit> = [Hit { heard: 1.5, at: 2, dec: 0, s: 1., light: false, fin: false }].into();
        p.tick(1.6, 2, &mut q);
        assert!(q.is_empty() && p.plan.p.iter().any(|x| x.at == 2 && x.start == 1.6), "late: at once");
    }
}
