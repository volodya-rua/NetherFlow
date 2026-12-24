// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Motion: one damped spring for what opens and closes (Apple's two numbers: response, the swing's period in seconds,
// and damping, 1 for none past the mark), stepped by the real frame time. A turn back mid-way keeps where it is and
// how fast it moves; at rest it is exactly where it was sent, so what rests is drawn as it is.

/// Opening: a whisper of overshoot (about 1.5 %), settled in about half a second.
pub const OPEN: (f32, f32) = (0.5, 0.8);
/// Closing: about 70 % of the opening, never past the mark.
pub const CLOSE: (f32, f32) = (0.35, 1.0);

/// The full screen's glide: half a second by the clock, whatever the screen's refresh — a critically damped spring's
/// shape (off gently, a long soft easing out, never past the mark, so never past the screen's edges), 6.5 of its 1/s
/// in the half second, and what it would still have to go taken in along the way: it lands at a walk, exactly at its end,
/// not crawling the last pixels.
pub const GLIDE: f32 = 0.5;
const GLIDE_W: f32 = 13.;

/// Home coming in, its parts one after another (pages.rs), and the view it takes the place of going (smooth.rs): a
/// critically damped spring's response, in seconds — never past the mark, settled in about this long.
pub const SETTLE: f32 = 0.45;

/// A critically damped spring on its way from 0 to 1, `t` seconds in, `response` its period: 0 till it starts, never past
/// 1, and exactly 1 once what's left is under half a level of 255 — nothing moves or brightens after that.
pub fn settle(t: f64, response: f32) -> f32 {
    if t <= 0. {
        return 0.;
    }
    let w = std::f32::consts::TAU / response * t as f32;
    let left = (1. + w) * (-w).exp();
    if left < 1. / 512. { 1. } else { 1. - left }
}

/// The full screen's glide (Windows' own frame: main.rs): the window's rect (left, top, right, bottom, its outer one in
/// pixels) `x` of the way from its own, `win`, to its screen's whole, `scr` — toward `to`, 1 in, 0 out, on GLIDE's way
/// from where it set off (`from`, at speed `v0`, `t` seconds ago). `max`: it was filled, and is filled again at the end;
/// `real`: resting at full screen (frame.rs's Whole); `held`: back and filled again asked for, the
/// seconds since (till Windows says it's filled).
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    pub x: f32,
    pub to: f32,
    from: f32,
    v0: f32,
    t: f32,
    pub win: [i32; 4],
    pub scr: [i32; 4],
    pub max: bool,
    pub real: bool,
    pub last: [i32; 4],
    pub held: Option<f32>,
}

impl Glide {
    pub fn new(win: [i32; 4], scr: [i32; 4], max: bool) -> Self {
        Glide { x: 0., to: 1., from: 0., v0: 0., t: 0., win, scr, max, real: false, last: win, held: None }
    }

    /// Under way: moving, or back and waiting to be filled again — not resting at full screen.
    pub fn moving(&self) -> bool {
        self.x != self.to || self.held.is_some()
    }

    /// Pressed again: toward `to` now, setting off from where it is at the speed it has — no jump, no stop.
    pub fn turn(&mut self, to: f32) {
        (self.from, self.v0, self.t, self.to) = (self.x, self.way(self.t).1, 0., to);
    }

    /// There at once (less motion asked).
    pub fn finish(&mut self) {
        (self.from, self.v0, self.t, self.x) = (self.to, 0., GLIDE, self.to);
    }

    /// Where it is and how fast it goes, `t` seconds after it set off: the spring's own way (the speed it set off
    /// with carried on), less what it would still have to go at GLIDE's end, taken in evenly along the way.
    fn way(&self, t: f32) -> (f32, f32) {
        if t >= GLIDE {
            return (self.to, 0.);
        }
        let w = GLIDE_W;
        let (c1, c2) = (self.from - self.to, self.v0 + w * (self.from - self.to));
        let left = (c1 + c2 * GLIDE) * (-w * GLIDE).exp();
        let e = (-w * t).exp();
        (self.to + (c1 + c2 * t) * e - left * t / GLIDE, (c2 - w * (c1 + c2 * t)) * e - left / GLIDE)
    }

    /// `dt` seconds on: the rect it's at now, and false once it rests at its end (exactly there).
    pub fn step(&mut self, dt: f32) -> ([i32; 4], bool) {
        self.t = (self.t + dt).min(GLIDE);
        self.x = self.way(self.t).0;
        (between(self.win, self.scr, self.x), self.x != self.to)
    }
}

/// A rect `p` of the way from `a` to `b`, each edge rounded to a pixel and kept between the two — never past the
/// screen's edge, whatever `p`.
pub fn between(a: [i32; 4], b: [i32; 4], p: f32) -> [i32; 4] {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] - a[i]) as f32 * p).round().clamp(a[i].min(b[i]) as f32, a[i].max(b[i]) as f32) as i32)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub const fn at(x: f32) -> Self {
        Spring { x, v: 0. }
    }

    /// `dt` seconds on toward `to`; true while it still moves.
    pub fn step(&mut self, to: f32, (response, damping): (f32, f32), dt: f32) -> bool {
        let w = std::f32::consts::TAU / response;
        let (k, c) = (w * w, 2. * damping * w);
        let n = (dt * 240.).ceil().max(1.) as usize; // (small steps: steady whatever the frame's length)
        let h = dt / n as f32;
        for _ in 0..n {
            self.v += (-k * (self.x - to) - c * self.v) * h;
            self.x += self.v * h;
        }
        if (self.x - to).abs() < 1e-3 && self.v.abs() < 1e-2 {
            *self = Spring::at(to); // (at rest: exactly there)
        }
        self.x != to || self.v != 0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mut s: Spring, to: f32, p: (f32, f32), secs: f32) -> (Spring, f32, f32) {
        let (mut lo, mut hi) = (s.x, s.x);
        for _ in 0..(secs * 60.) as usize {
            s.step(to, p, 1. / 60.);
            (lo, hi) = (lo.min(s.x), hi.max(s.x));
        }
        (s, lo, hi)
    }

    // home's spring (pages.rs, smooth.rs): from 0, never back, never past 1, nearly there at its response and exactly 1 -
    // nothing left to move or brighten - by .65 s
    #[test]
    fn settles_without_a_swing_and_ends_exactly() {
        let mut last = 0.;
        for k in 0..=60 {
            let q = settle(k as f64 / 120., SETTLE);
            assert!(q >= last && q <= 1., "{k}: {q}");
            last = q;
        }
        assert_eq!((settle(0., SETTLE), settle(-1., SETTLE), settle(0.65, SETTLE)), (0., 0., 1.));
        assert!(settle(SETTLE as f64, SETTLE) > 0.98);
    }

    #[test]
    fn opens_with_a_gentle_overshoot_and_rests_exactly() {
        let (s, _, hi) = run(Spring::at(0.), 1., OPEN, 1.);
        assert_eq!(s, Spring::at(1.)); // (at rest: exactly open, so what's drawn is as it is)
        assert!(hi > 1.005 && hi < 1.03, "{hi}");
        let mut t = s;
        assert!(!t.step(1., OPEN, 1. / 60.) && t == s); // (resting stays put)
    }

    #[test]
    fn closes_quicker_never_past() {
        let (s, lo, _) = run(Spring::at(1.), 0., CLOSE, 0.6);
        assert_eq!(s, Spring::at(0.));
        assert!(lo >= 0., "{lo}");
        let (open, mut close) = (Spring::at(0.), Spring::at(1.));
        let (mut o, mut a, mut b) = (open, 0, 0);
        while o.step(1., OPEN, 1. / 60.) {
            a += 1;
        }
        while close.step(0., CLOSE, 1. / 60.) {
            b += 1;
        }
        assert!(b < a, "{b} {a}");
    }

    #[test]
    fn a_turn_back_keeps_place_and_speed() {
        let mut s = Spring::at(0.);
        for _ in 0..6 {
            s.step(1., OPEN, 1. / 60.);
        }
        let was = s;
        assert!(was.v > 0.);
        s.step(0., CLOSE, 1. / 60.);
        assert!(s.x > was.x && s.x - was.x < was.v / 60. + 1e-3, "{was:?} {s:?}"); // (still going its way a moment: no jump)
        let (s, _, _) = run(s, 0., CLOSE, 1.);
        assert_eq!(s, Spring::at(0.));
    }

    // the full screen's glide: from where the window is, exactly onto the screen, never past its edges; turned round
    // mid-way it carries on from where it is, no jump, and rests exactly where it came from
    #[test]
    fn the_glide_starts_where_it_is_and_ends_on_the_screen() {
        let (win, scr) = ([320, 139, 1600, 940], [0, 0, 1920, 1080]);
        let mut g = Glide::new(win, scr, false);
        assert_eq!(between(win, scr, 0.), win);
        let (mut frames, mut was) = (0, win);
        loop {
            let (r, moving) = g.step(1. / 60.);
            for i in 0..4 {
                assert!(r[i] >= win[i].min(scr[i]) && r[i] <= win[i].max(scr[i]), "{r:?}"); // (never past the screen's edges)
                assert!((r[i] - was[i]) * (scr[i] - win[i]).signum() >= 0, "{r:?} {was:?}"); // (only ever toward the screen)
            }
            was = r;
            frames += 1;
            if !moving {
                break;
            }
        }
        assert_eq!(was, scr); // (exactly on the screen at the end)
        assert!((30..=31).contains(&frames), "{frames}"); // (half a second at 60 a second)
        let (r, moving) = g.step(1. / 60.);
        assert!(!moving && r == scr);
    }

    // half a second whatever the screen's refresh: at 144 a second the same way, more finely; off gently, landing at a
    // walk — never a jump, the first and last steps small, the speed changing a little at a time
    #[test]
    fn the_glide_is_the_same_half_second_at_any_refresh() {
        let (win, scr) = ([320, 139, 1600, 940], [0, 0, 1920, 1080]);
        for hz in [60., 120., 144.] {
            let mut g = Glide::new(win, scr, false);
            let mut xs = vec![win[2] as f32];
            loop {
                let (r, moving) = g.step(1. / hz);
                xs.push(r[2] as f32);
                if !moving {
                    break;
                }
                assert!(xs.len() < 1000);
            }
            assert!((xs.len() as f32 - 1. - GLIDE * hz).abs() <= 1., "{hz} {}", xs.len());
            let d: Vec<f32> = xs.windows(2).map(|w| w[1] - w[0]).collect();
            let most = d.iter().fold(0f32, |a, x| a.max(*x));
            assert!(most < 320. * 6. / hz, "{hz} {most}"); // (the quickest step a sixth of the way at most a second)
            assert!(d[0] <= most * 0.4 && d[d.len() - 1] <= 3., "{hz} {d:?}"); // (off gently, and lands at a walk)
            assert!(d.windows(2).all(|w| (w[1] - w[0]).abs() <= most * 0.45 + 1.), "{hz} {d:?}");
        }
    }

    #[test]
    fn the_glide_turns_round_smoothly() {
        let (win, scr) = ([320, 139, 1600, 940], [0, 0, 1920, 1080]);
        let mut g = Glide::new(win, scr, false);
        let mut xs = vec![win[0] as f32];
        for _ in 0..6 {
            xs.push(g.step(1. / 60.).0[0] as f32);
        }
        g.turn(0.); // (pressed again mid-way, as glide_press does)
        loop {
            let (r, moving) = g.step(1. / 60.);
            xs.push(r[0] as f32);
            for i in 0..4 {
                assert!(r[i] >= win[i].min(scr[i]) && r[i] <= win[i].max(scr[i]), "{r:?}");
            }
            if !moving {
                assert_eq!(r, win); // (exactly back where it was)
                break;
            }
            assert!(xs.len() < 80);
        }
        // (no jump: each frame's move no bigger than the biggest before the turn, and the speed changes gently)
        let d: Vec<f32> = xs.windows(2).map(|w| w[1] - w[0]).collect();
        let most = d[..6].iter().fold(0f32, |a, x| a.max(x.abs()));
        assert!(d.iter().all(|x| x.abs() <= most + 1.), "{d:?}");
        assert!(d.windows(2).all(|w| (w[1] - w[0]).abs() <= most * 0.6 + 1.), "{d:?}");
    }

    #[test]
    fn a_long_frame_moves_it_steadily() {
        let (mut a, mut b) = (Spring::at(0.), Spring::at(0.));
        a.step(1., OPEN, 0.1);
        for _ in 0..6 {
            b.step(1., OPEN, 0.1 / 6.);
        }
        assert!((a.x - b.x).abs() < 0.02, "{a:?} {b:?}");
    }
}
