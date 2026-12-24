// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The race (the page's drive, cut, film and lights, race/race.js): each car drives itself round at its own pace (a
// little quicker as the music's louder): off the throttle behind a slower car in its line, in its slipstream on the
// straights, past it on the other side when it's quicker, never through it; the field kept together. Filmed like a
// broadcast: shots of one car (the hero), cut on the beat — quick in a chorus, long in a verse or a break — a camera
// by the track placed where nothing built or no hill hides the car; slow motion as a chorus lands. Then what's lit:
// the floodlights nearest the hero, its headlights, the light trails and their reflections in the wet road, sparks
// on the beat, a drifting car's smoke, the crowd's phones flashing, the start lights through a build.
use super::track::{pace, Track, HALF, STEP, WALL};
use super::world::World;

const TRAIL: usize = 40;
const SPARKS: usize = 500;
const PUFFS: usize = 700;
pub const PACK: usize = 6;
pub const LIGHTS: usize = 6;

fn c01(x: f32) -> f32 {
    x.clamp(0., 1.)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn add(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A turn in three.js's 'YXZ' order (x: nose up, y: heading, z: lean), as columns.
pub fn euler(r: [f32; 3]) -> [[f32; 3]; 3] {
    let (sx, cx) = r[0].sin_cos();
    let (sy, cy) = r[1].sin_cos();
    let (sz, cz) = r[2].sin_cos();
    // R = Ry · Rx · Rz
    let m = [
        [cy * cz + sy * sx * sz, sy * sx * cz - cy * sz, sy * cx],
        [cx * sz, cx * cz, -sx],
        [cy * sx * sz - sy * cz, sy * sz + cy * sx * cz, cy * cx],
    ];
    [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]]
}
pub fn rotate(r: &[[f32; 3]; 3], p: [f32; 3]) -> [f32; 3] {
    [r[0][0] * p[0] + r[1][0] * p[1] + r[2][0] * p[2], r[0][1] * p[0] + r[1][1] * p[1] + r[2][1] * p[2], r[0][2] * p[0] + r[1][2] * p[1] + r[2][2] * p[2]]
}

/// A random of the race's own (the page's Math.random: shots, sparks, smoke, flashes).
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A car in the race: which model, how it drives, where it is and how it sits.
pub struct Car {
    pub model: usize,
    pub name: String,
    pub len: f32,
    pub wid: f32,
    pub hgt: f32,
    pub power: f32,
    pub grip: f32,
    pub drift: bool,
    pub paint: Option<[f32; 3]>, // (a twin's own colour)
    pub s: f32,
    pub v: f32,
    pub d: f32,
    pub a: f32,
    pub a_s: f32,
    pub slip: f32,
    pub pass: f32,
    pub passing: Option<usize>,
    pub passed_at: f64,
    pub steer: f32,
    pub line_k: f32,
    pub pace: Vec<f32>,
    pub pop_at: f64,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub spin: Vec<f32>, // (each wheel's turn)
    pub radii: Vec<f32>, // (each wheel's own size)
    pub trail: [Vec<[f32; 3]>; 2],
    pub braking: bool,
}

/// The shot being filmed.
pub struct Shot {
    pub kind: &'static str,
    pub at: f64,
    pub beats: f32,
    pub hero: usize,
    pub side: f32,
    pub seed: f32,
    pub fix: [f32; 3],
    pub fov: f32,
    pub n: u64,
    pub snap: bool,
    pub want: Option<&'static str>, // (tests: this shot every time)
    pub want_hero: Option<usize>,
}

/// The camera as filmed: where, what it looks at, which way is up, how wide (degrees, upright).
#[derive(Clone, Copy, Default)]
pub struct Cam {
    pub p: [f32; 3],
    pub look: [f32; 3],
    pub up: [f32; 3],
    pub fov: f32,
}

pub const SHOTS: [(&str, &[&str]); 4] = [
    ("drop", &["low", "flyby", "wheel", "front", "orbit", "chase", "roof", "low"]),
    ("build", &["chase", "trackside", "heli", "front", "wheel", "roof"]),
    ("flow", &["chase", "heli", "trackside", "top", "orbit", "chase", "roof"]),
    ("break", &["heli", "top", "orbit", "trackside"]),
];
pub const KINDS: [&str; 12] = ["chase", "roof", "low", "wheel", "front", "orbit", "trackside", "flyby", "gantry", "heli", "top", "-"];

pub struct Field {
    pub cars: Vec<Car>,
    pub shot: Shot,
    pub cam: Cam,
    pub onsets: Vec<f64>,
    pub beat: f32,
    k_prev: f32,
    kind: &'static str,
    pub ts: f32,
    slow_until: f64,
    pub clock: f64,
    last: f64,
    pub start_n: usize,
    pub sparks: Vec<([f32; 3], [f32; 3], f32)>,
    sp_n: usize,
    pub puffs: Vec<([f32; 3], [f32; 3], f32)>,
    pu_n: usize,
    pub crowd: Vec<[f32; 3]>,
    pub rng: Rng,
    pub lamps: [[f32; 3]; LIGHTS],
    pub led_off: f32,
    pub flash: f32,
    pub overtakes: u64, // (passes completed: for the log)
    pub swaps: u64,     // (places changed on the road)
    order: Vec<usize>,
}

impl Car {
    #[allow(clippy::too_many_arguments)]
    pub fn new(model: usize, name: &str, len: f32, wid: f32, hgt: f32, power: f32, grip: f32, drift: bool, radii: Vec<f32>, k: usize, paint: Option<[f32; 3]>) -> Car {
        let mut r = super::paint::Rnd::new(k as u64 + 3);
        Car { model, name: name.into(), len, wid, hgt, power, grip, drift, paint, s: 0., v: 0., d: 0., a: 0., a_s: 0., slip: 0., pass: 0., passing: None, passed_at: 0., steer: 0., line_k: 0.85 + r.next() as f32 * 0.2, pace: Vec::new(), pop_at: -1e9, pos: [0.; 3], rot: [0.; 3], spin: vec![0.; radii.len()], radii, trail: [Vec::new(), Vec::new()], braking: false }
    }
}

impl Field {
    pub fn new(cars: Vec<Car>, seed: u64) -> Field {
        Field {
            cars,
            shot: Shot { kind: "chase", at: 0., beats: 8., hero: 0, side: 1., seed: 0., fix: [0.; 3], fov: 55., n: 0, snap: true, want: None, want_hero: None },
            cam: Cam { p: [0., 10., 0.], look: [0., 0., 1.], up: [0., 1., 0.], fov: 55. },
            onsets: Vec::new(),
            beat: 0.5,
            k_prev: 0.,
            kind: "flow",
            ts: 1.,
            slow_until: 0.,
            clock: 0.,
            last: 0.,
            start_n: 0,
            sparks: vec![([0., -9999., 0.], [0.; 3], 0.); SPARKS],
            sp_n: 0,
            puffs: vec![([0.; 3], [0.; 3], 1.); PUFFS],
            pu_n: 0,
            crowd: Vec::new(),
            rng: Rng::new(seed),
            lamps: [[0., -999., 0.]; LIGHTS],
            led_off: 0.,
            flash: 0.,
            overtakes: 0,
            swaps: 0,
            order: Vec::new(),
        }
    }

    /// A new circuit: each car's pace on it.
    pub fn track(&mut self, t: &Track) {
        for c in &mut self.cars {
            c.pace = pace(t, c.grip, c.power);
        }
        self.shot.at = -1e9; // (a new shot at once: the last one was set up on the old circuit)
    }

    fn pace_at(c: &Car, t: &Track, s: f32) -> f32 {
        t.at(&c.pace, s)
    }

    /// The field lined up two by two, rolling.
    pub fn place(&mut self, t: &Track, s0: f32) {
        for (i, c) in self.cars.iter_mut().enumerate() {
            c.s = s0 - i as f32 * 24.;
            c.v = Self::pace_at(c, t, c.s) * 0.9;
            c.d = if i % 2 == 1 { -2.6 } else { 2.6 };
            (c.pass, c.passing, c.slip) = (0., None, 0.);
            c.trail = [Vec::new(), Vec::new()];
        }
        self.order.clear();
    }

    /// The race moved on by dt seconds (energy: how loud, 0..1; now: ms).
    pub fn drive(&mut self, t: &Track, dt: f32, energy: f32, now: f64) {
        if dt <= 0. || self.cars.is_empty() {
            return;
        }
        let mut order: Vec<f32> = self.cars.iter().map(|c| c.s).collect();
        order.sort_by(f32::total_cmp);
        let (median, mf) = (order[order.len() >> 1], 0.86 + energy * 0.2);
        for ci in 0..self.cars.len() {
            let c = &self.cars[ci];
            let mut target = Self::pace_at(c, t, c.s) * mf * (1. + ((median - c.s) / 600.).clamp(-0.03, 0.03));
            let (mut ahead, mut gap) = (None, 1e9f32);
            for (oi, o) in self.cars.iter().enumerate() {
                let g = o.s - c.s;
                if oi != ci && g > 0. && g < gap {
                    (gap, ahead) = (g, Some(oi));
                }
            }
            let straight = t.at(&t.k, c.s).abs() < 1. / 500.;
            let (mut passing, mut pass, mut passed_at) = (c.passing, c.pass, c.passed_at);
            if let Some(ai) = ahead.filter(|_| gap < 45.) {
                let a = &self.cars[ai];
                if straight && gap > 5. && gap < 35. && (a.d - c.d).abs() < 2. {
                    target *= 1.04; // (its slipstream)
                }
                if passing.is_none() && gap < 22. && target > a.v * 1.025 + 0.5 && now - c.passed_at > 3000. {
                    passing = Some(ai); // (out of its wake, the other side)
                    pass = if a.d > t.at(&t.line, c.s) { -1. } else { 1. };
                }
            }
            // (no room: off the throttle — behind any car ahead in its way, not only the nearest: the page's only looked
            // at that one, and a third car, its pass taking it to a lane already filled, drove through the car there)
            for (oi, o) in self.cars.iter().enumerate() {
                let g = o.s - c.s;
                if oi != ci && g > 0. && (o.d - c.d).abs() < (c.wid + o.wid) / 2. + 0.5 && g < (c.len + o.len) / 2. + 6. {
                    target = target.min(o.v - 0.5);
                }
            }
            if let Some(p) = passing.map(|p| &self.cars[p]) {
                if c.s > p.s + p.len + 3. || p.s - c.s > 45. {
                    if c.s > p.s + p.len + 3. {
                        self.overtakes += 1;
                    }
                    (passing, pass, passed_at) = (None, 0., now); // (past it, or it got away)
                }
            }
            let (pw, gr, v0) = (c.power, c.grip, c.v);
            let dv = if target > v0 { (target - v0).min((8.5 * pw * (1. - v0 / 105.) + 1.5) * dt) } else { -(v0 - target).min(27. * gr * dt) };
            // across the road: the racing line (each a little their own), or beside the car being passed
            let lim = HALF - c.wid / 2. - 0.35;
            let want = match passing {
                Some(p) => self.cars[p].d + pass * ((c.wid + self.cars[p].wid) / 2. + 1.),
                None => t.at(&t.line, c.s) * c.line_k,
            };
            let d0 = c.d;
            let mut d = c.d + (want.clamp(-lim, lim) - c.d).clamp(-2.8 * dt, 2.8 * dt);
            let mut v1 = (v0 + dv).max(0.);
            for (oi, o) in self.cars.iter().enumerate() {
                if oi != ci && o.s > c.s && (o.d - d).abs() < (c.wid + o.wid) / 2. + 0.1 && v1 * dt > o.s - c.s - (c.len + o.len) / 2. - 0.3 {
                    v1 = v1.min(o.v); // (never into the car ahead: quicker into a corner, braking no harder than it, it ran through)
                }
            }
            let s1 = c.s + v1 * dt;
            for (oi, o) in self.cars.iter().enumerate() {
                if oi != ci && (o.s - s1).abs() < (c.len + o.len) / 2. + 0.6 && (o.d - d).abs() < (c.wid + o.wid) / 2. + 0.3 {
                    if (o.d - d).abs() < (o.d - d0).abs() {
                        d = d0; // (not steered into it: the page's push below lost to the steering)
                    }
                    d += if d - o.d == 0. { 1. } else { (d - o.d).signum() } * 1.5 * dt; // (never through each other)
                }
            }
            let c = &mut self.cars[ci];
            (c.passing, c.pass, c.passed_at) = (passing, pass, passed_at);
            c.v = v1;
            c.s = s1;
            c.a = (v1 - v0) / dt;
            c.a_s += (c.a - c.a_s) * c01(dt * 5.);
            c.d = d.clamp(-lim, lim);
            // how it sits: nose down braking, squatting under power, leaning out in a corner, the tail out (a drift car's far)
            let (k, slope) = (t.at(&t.k, c.s), t.at(&t.slope, c.s));
            let (tx, tz) = (t.at(&t.tx, c.s), t.at(&t.tz, c.s));
            let lat = c.v * c.v * k;
            let slip_to = if c.drift { (lat * 0.02).clamp(-0.55, 0.55) } else { (lat * 0.0022).clamp(-0.06, 0.06) };
            c.slip += (slip_to - c.slip) * c01(dt * if c.drift { 2.5 } else { 4. });
            c.pos = t.pos(c.s, c.d);
            if c.d.abs() > HALF - c.wid / 2. - 0.25 && k.abs() > 1. / 260. {
                c.pos[1] += (c.s * 9.).sin() * 0.018; // (over a kerb: a rattle)
            }
            c.rot = [-slope.atan() - c.a_s * 0.0011, tx.atan2(tz) + ((c.d - d0) / (c.v * dt).max(0.01)).atan() * 0.6 + c.slip, (lat * 0.0013).clamp(-0.05, 0.05)];
            c.steer += (((2.7 * k).atan() - c.slip * if c.drift { 1.1 } else { 0.6 }).clamp(-0.55, 0.55) - c.steer) * c01(dt * 8.); // (into the corner; against a slide)
            for (a, r) in c.spin.iter_mut().zip(&c.radii) {
                *a = (*a + c.v * dt / r.max(0.05)) % std::f32::consts::TAU;
            }
            // brake lights; a pop from the exhaust as it lifts
            c.braking = c.a_s < -6.;
            let roll = self.rng.f();
            let c = &mut self.cars[ci];
            if c.a < -12. && c.a_s > -4. && now - c.pop_at > 400. && roll < 0.5 {
                c.pop_at = now;
            }
            if c.drift && c.slip.abs() > 0.16 && c.v > 10. {
                self.smoke(ci, dt);
            }
        }
        // (places changed on the road: for the log)
        let mut now_order: Vec<usize> = (0..self.cars.len()).collect();
        now_order.sort_by(|a, b| self.cars[*b].s.total_cmp(&self.cars[*a].s));
        if !self.order.is_empty() && self.order != now_order {
            self.swaps += self.order.iter().zip(&now_order).filter(|(a, b)| a != b).count() as u64 / 2;
        }
        self.order = now_order;
    }

    fn smoke(&mut self, ci: usize, dt: f32) {
        let c = &self.cars[ci];
        let r = euler(c.rot);
        let (f, l) = (rotate(&r, [0., 0., 1.]), rotate(&r, [1., 0., 0.]));
        let (pos, len, wid) = (c.pos, c.len, c.wid);
        for side in [-1f32, 1.] {
            for _ in 0..(60. * dt).ceil() as usize {
                let i = self.pu_n % PUFFS;
                self.pu_n += 1;
                let mut p = add(add(pos, f, -len * 0.32), l, side * wid * 0.42);
                p[1] += 0.12; // (spray off the wet road: low behind the wheels, drifting out and back, never rising over the car)
                let v = [(self.rng.f() - 0.5) * 1.2 + l[0] * side * 1.2 - f[0] * 2., 0.1 + self.rng.f() * 0.25, (self.rng.f() - 0.5) * 1.2 + l[2] * side * 1.2 - f[2] * 2.];
                self.puffs[i] = (p, v, 0.);
            }
        }
    }

    fn spark(&mut self, ci: usize, k: usize) {
        let c = &self.cars[ci];
        let r = euler(c.rot);
        let (f, l) = (rotate(&r, [0., 0., 1.]), rotate(&r, [1., 0., 0.]));
        let (pos, len, wid, v) = (c.pos, c.len, c.wid, c.v);
        for _ in 0..k {
            let i = self.sp_n % SPARKS;
            self.sp_n += 1;
            let back = self.rng.f() - 0.5;
            let sp = v * (0.55 + self.rng.f() * 0.3);
            let p = add(add(pos, f, -len * 0.3), l, back * wid * 0.8);
            let vel = [f[0] * sp + (self.rng.f() - 0.5) * 6. + l[0] * back * 5., 1. + self.rng.f() * 3.5, f[2] * sp + (self.rng.f() - 0.5) * 6. + l[2] * back * 5.];
            let life = 0.3 + self.rng.f() * 0.5;
            self.sparks[i] = ([p[0], p[1] + 0.05, p[2]], vel, life);
        }
    }

    fn cut(&mut self, t: &Track, w: &World, now: f64, kind: &str, into: bool) {
        let list = SHOTS.iter().find(|s| s.0 == kind).map_or(SHOTS[2].1, |s| s.1);
        let mut ty;
        loop {
            ty = list[(self.rng.f() * list.len() as f32) as usize % list.len()];
            if !(ty == self.shot.kind && self.rng.f() < 0.8) {
                break;
            }
        }
        if into {
            ty = "gantry";
        }
        if let Some(wt) = self.shot.want {
            ty = wt; // (tests)
        }
        let n = self.cars.len();
        let mut hero = if n > 1 && self.rng.f() < 0.55 { (self.shot.hero + 1 + (self.rng.f() * (n - 1) as f32) as usize) % n } else { self.shot.hero.min(n - 1) };
        if ty == "front" {
            hero = (0..n).fold(0, |b, i| if self.cars[i].s > self.cars[b].s { i } else { b }); // (the leader: nobody ahead for the camera to be in)
        }
        if ["orbit", "wheel", "low", "roof"].contains(&ty) {
            let room = |c: usize| (0..n).filter(|&o| o != c).map(|o| (self.cars[o].s - self.cars[c].s).hypot((self.cars[o].d - self.cars[c].d) * 2.)).fold(f32::INFINITY, f32::min);
            let best = (0..n).fold(0, |b, c| if room(c) > room(b) { c } else { b });
            if room(hero) < 14. {
                hero = best; // (a car with room round it: the camera in no one else)
            }
        }
        if let Some(h) = self.shot.want_hero {
            hero = h % n;
        }
        let side = if self.rng.f() < 0.5 { -1. } else { 1. };
        let seed = self.rng.f();
        let beats = match kind {
            "drop" => if self.rng.f() < 0.6 { 2. } else { 4. },
            "build" => 4.,
            "break" => 16.,
            _ => if self.rng.f() < 0.6 { 8. } else { 16. },
        };
        let fov = self.shot.fov;
        self.shot = Shot { kind: ty, at: now, beats, hero, side, seed, fix: [0.; 3], fov, n: self.shot.n + 1, snap: true, want: self.shot.want, want_hero: self.shot.want_hero };
        if ty == "gantry" {
            // (the chorus lands: the field put just short of the start line, the lights going out)
            let target = t.gantry as f32 * STEP - 28.;
            self.place(t, target + hero as f32 * 24.);
            self.shot.beats = 4.;
            self.shot.fix = t.pos(target + 54., side * (HALF - 1.6));
            self.shot.fix[1] += 1.1;
        }
        if ty == "trackside" || ty == "flyby" {
            // (a camera by the track, ahead: the car comes to it and past)
            let c = &self.cars[hero];
            let fly = ty == "flyby";
            let ahead = if fly { 60. + self.rng.f() * 30. } else { 260f32.min(70. + c.v * beats * self.beat * 0.55) };
            let s = c.s + ahead;
            let mut top = f32::NEG_INFINITY;
            let mut d = 0.;
            while d < ahead {
                top = top.max(t.at(&t.py, c.s + d)); // (over any crest between)
                d += STEP;
            }
            let mut from = t.pos(c.s, c.d);
            from[1] += 1.;
            let clear = |fix: [f32; 3]| (1..=24).all(|k| {
                let q = add(from, [fix[0] - from[0], fix[1] - from[1], fix[2] - from[2]], k as f32 / 24.);
                !w.blocked(q[0], q[2]) && w.ground(t, q[0], q[2]) <= q[1] - 0.3
            });
            let mut ok = false;
            'find: for sd in [side, -side] {
                let outs: Vec<f32> = if fly { vec![8.8] } else { vec![15. + self.rng.f() * 6., 11.] };
                for out in outs {
                    let lifts: Vec<f32> = if fly { vec![0.7, 2.] } else { vec![2.5 + self.rng.f() * 5., 9.] };
                    for lift in lifts {
                        let mut fix = t.pos(s, sd * (WALL - 1.).min(out));
                        fix[1] = (fix[1] + lift).max(top + if fly { 0.7 } else { 3. }).max(w.ground(t, fix[0], fix[2]) + 1.6);
                        if clear(fix) {
                            ok = true;
                            self.shot.side = sd;
                            self.shot.fix = fix;
                            break 'find;
                        }
                    }
                }
            }
            if !ok {
                self.shot.kind = "chase"; // (hemmed in both sides: a chase shot instead)
            }
        }
    }

    // the camera, as the shot has it
    fn film(&mut self, t: &Track, dt: f32, now: f64, kick: f32, punch: f32) {
        let c = &self.cars[self.shot.hero.min(self.cars.len() - 1)];
        let (p, e) = (c.pos, ((now - self.shot.at) / 1000.) as f32);
        let r = euler(c.rot);
        let (f, l, u) = (rotate(&r, [0., 0., 1.]), rotate(&r, [1., 0., 0.]), [0., 1., 0.]);
        let (mut lag, mut sh) = (0f32, 0.02f32);
        let fov: f32;
        let mut up = [0., 1., 0.];
        let side = self.shot.side;
        let (cam, look) = match self.shot.kind {
            "roof" => {
                (fov, sh) = (72., 0.035); // (onboard, over the roof: the race ahead)
                (add(add(p, f, -c.len * 0.05), u, c.hgt + 0.22), add(add(p, f, 40.), u, c.hgt * 0.5))
            }
            "low" => {
                (fov, sh) = (74., 0.05);
                (add(add(add(p, f, -c.len / 2. - 2.4), u, 0.42), l, side * 0.8), add(add(p, f, 12.), u, 0.5))
            }
            "wheel" => {
                (fov, sh) = (86., 0.06);
                (add(add(add(p, l, side * (c.wid / 2. + 0.38)), f, -c.len * 0.28), u, 0.42), add(add(add(p, f, 30.), l, side * 0.9), u, 0.3))
            }
            "front" => {
                (fov, lag) = (46., 9.);
                (add(add(add(p, f, c.len / 2. + 6. + (e * 0.7).sin() * 1.5), u, 1.), l, side * 1.3), add(p, u, 0.6))
            }
            "orbit" => {
                let a = self.shot.seed * 6.28 + e * 0.38 * side;
                fov = 40.;
                (add(add(add(p, f, a.cos() * 6.4), l, a.sin() * 6.4), u, 1.3), add(p, u, 0.55))
            }
            "trackside" | "flyby" => {
                let look = add(p, u, 0.6);
                let d = dist(self.shot.fix, look);
                fov = if self.shot.kind == "flyby" { 66. } else { (2. * (7. / d).atan() * 57.3).clamp(9., 48.) };
                sh = 0.01;
                (self.shot.fix, look)
            }
            "gantry" => {
                (fov, sh) = (54., 0.01); // (the gantry behind the car as it comes; then a whip round after it)
                (self.shot.fix, add(p, u, 1.6))
            }
            "heli" => {
                (fov, lag) = (32., 2.5);
                (add(add(add(p, f, -42.), l, side * 34.), u, 36.), add(p, f, 18.))
            }
            "top" => {
                (fov, lag) = (42., 3.);
                up = f;
                (add(add(p, u, 52.), f, -8.), add(p, f, 14.))
            }
            _ => {
                (fov, lag) = (54. + c.v * 0.08, 30.); // (chase)
                (add(add(add(p, f, -c.len / 2. - 3.4 - c.v * 0.012), u, 1.9), l, side * 0.5), add(add(p, f, 7.), u, 0.8))
            }
        };
        let (nf, s0) = (now as f32, 1. + kick * 4.);
        let (jx, jy) = ((nf * 0.031).sin() * (nf * 0.017).cos(), (nf * 0.027 + 1.).sin() * (nf * 0.013).cos());
        let cam = add(add(cam, l, jx * sh * s0), u, jy * sh * s0);
        let mut at = if self.shot.snap || lag == 0. { cam } else { add(self.cam.p, [cam[0] - self.cam.p[0], cam[1] - self.cam.p[1], cam[2] - self.cam.p[2]], c01(dt * lag)) };
        if lag != 2.5 && lag != 3. && !["trackside", "flyby", "gantry"].contains(&self.shot.kind) {
            at[1] = at[1].max(t.at(&t.py, c.s) + 0.25); // (on the car: never under the road)
        }
        self.shot.fov = if self.shot.snap { fov } else { mix(self.shot.fov, fov, c01(dt * 4.)) };
        self.shot.snap = false;
        self.cam = Cam { p: at, look, up, fov: self.shot.fov * (1. - punch * 0.06) + kick * 1.5 };
    }

    // the floodlights that light the hero car, the trails, the LED strips
    fn lights(&mut self, t: &Track, w: &World, kick: f32, lamps_of: &dyn Fn(usize) -> Vec<([f32; 3], bool)>) {
        let c = &self.cars[self.shot.hero.min(self.cars.len() - 1)];
        let (i, n) = (t.index(c.s) as f32, t.n as f32);
        let mut near: Vec<(f32, usize)> = w.poles.iter().enumerate().map(|(k, p)| (((p.i as f32 - i + n * 1.5).rem_euclid(n) - n / 2.).abs(), k)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (k, (_, pi)) in near.iter().take(LIGHTS).enumerate() {
            self.lamps[k] = w.poles[*pi].p;
        }
        self.led_off -= 0.02 + kick * 0.05;
        let cam = self.cam.p;
        for car in self.cars.iter_mut() {
            let r = euler(car.rot);
            let mut ti = 0;
            for (lp, front) in lamps_of(car.model) {
                if front || ti >= 2 {
                    continue;
                }
                let q = rotate(&r, lp);
                let p = add(car.pos, q, 1.);
                let tr = &mut car.trail[ti];
                ti += 1;
                tr.insert(0, p);
                if tr.len() > TRAIL || tr.len() > 2 && dist(tr[0], tr[tr.len() - 1]) > 22. {
                    tr.pop(); // (a few car lengths, however fast)
                }
            }
        }
        let _ = cam;
    }

    /// Every frame (ms; show: on screen — otherwise the race goes on unseen, the beat still followed). The hero's speed.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, t: &Track, w: &World, now: f64, show: bool, kick: f32, energy: f32, playing: bool, kind: &'static str, lamps_of: &dyn Fn(usize) -> Vec<([f32; 3], bool)>) -> Option<f32> {
        let dt = if self.last > 0. { (((now - self.last) / 1000.) as f32).min(0.05) } else { 0. };
        self.last = now;
        let mut onset = false;
        if kick > 0.5 && self.k_prev <= 0.5 && now - self.onsets.last().copied().unwrap_or(-1e9) > 200. {
            self.onsets.push(now);
            if self.onsets.len() > 16 {
                self.onsets.remove(0);
            }
            onset = true;
        }
        self.k_prev = kick;
        let mut gaps: Vec<f32> = self.onsets.windows(2).map(|x| {
            let mut g = ((x[1] - x[0]) / 1000.) as f32;
            while g > 0.9 {
                g /= 2.;
            }
            while g < 0.33 {
                g *= 2.;
            }
            g
        }).collect();
        gaps.sort_by(f32::total_cmp);
        if gaps.len() >= 4 {
            self.beat += (gaps[gaps.len() >> 1] - self.beat) * 0.1;
        }
        let into = kind == "drop" && self.kind != "drop";
        self.kind = kind;
        if self.cars.is_empty() || self.cars[0].pace.is_empty() {
            return None;
        }
        // slow motion: as a chorus lands, and now and then on its beat
        if into || (kind == "drop" && onset && self.rng.f() < 0.08) {
            self.slow_until = now + if into { 1600. } else { 800. };
        }
        let slow = now < self.slow_until;
        self.ts = mix(self.ts, if !playing { 0.06 } else if slow { 0.22 } else { 1. }, c01(dt * if slow { 12. } else { 3. }));
        let sdt = dt * self.ts;
        self.clock += sdt as f64;
        self.drive(t, sdt, energy, now);
        if !show {
            return None;
        }
        let e = ((now - self.shot.at) / 1000.) as f32;
        if into || self.shot.n == 0 || (onset && e > self.shot.beats * self.beat * 0.8) || e > self.shot.beats * self.beat * 1.6 {
            self.cut(t, w, now, kind, into && self.shot.n > 0);
        }
        let punch = 1. - c01(((now - self.shot.at) / 300.) as f32);
        // the start lights: one more on each beat of a build; out as anything else begins
        if kind == "build" {
            if onset && self.start_n < 5 {
                self.start_n += 1;
            }
        } else {
            self.start_n = 0;
        }
        // the crowd's flashes: on the beat, and now and then
        let flashes = if onset { 70 } else if self.rng.f() < 0.4 { 2 } else { 0 };
        for (cur, base) in self.crowd.iter_mut().zip(&w.crowd) {
            for k in 0..3 {
                cur[k] += (base.1[k] - cur[k]) * 0.2;
            }
        }
        if !self.crowd.is_empty() {
            for _ in 0..flashes {
                let i = (self.rng.f() * self.crowd.len() as f32) as usize % self.crowd.len();
                self.crowd[i] = [7.; 3];
            }
        }
        if onset && kind == "drop" && playing {
            self.spark(self.shot.hero.min(self.cars.len() - 1), 40);
        }
        for s in self.sparks.iter_mut() {
            if s.2 <= 0. {
                s.0[1] = -9999.;
                continue;
            }
            s.2 -= sdt;
            s.1[1] -= 9.8 * sdt;
            s.0 = add(s.0, s.1, sdt);
        }
        for (p, v, age) in self.puffs.iter_mut() {
            if *age < 1. {
                *age = (*age + sdt / 2.2).min(1.);
                *p = add(*p, *v, sdt);
            }
        }
        self.film(t, dt, now, kick, if kind == "drop" { punch } else { 0. });
        self.lights(t, w, kick, lamps_of);
        self.flash = if into { 0.25 } else { self.flash * 0.85 };
        Some(self.cars[self.shot.hero.min(self.cars.len() - 1)].v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monza() -> (Track, World) {
        let j: serde_json::Value = serde_json::from_slice(super::super::TRACKS).unwrap();
        let tr = &j["tracks"]["monza"];
        let pts: Vec<f64> = tr["pts"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let mut t = super::super::track::sample(&pts, tr["len"].as_f64().unwrap());
        let m = super::super::paint::Map::parse(super::super::map("monza").unwrap());
        let w = super::super::world::build("monza", &mut t, &m);
        (t, w)
    }

    fn field(t: &Track) -> Field {
        // (the page's five cars and a twin: their power and grip from cars.json, the box car's size)
        let spec = [(0.9, 0.9, false), (1., 1., false), (0.98, 0.9, true), (0.99, 0.99, false), (0.95, 0.96, false), (0.9, 0.9, false)];
        let cars = spec.iter().enumerate().map(|(k, &(p, g, d))| Car::new(0, "box", 4.5, 2.08, 1.4, p, g, d, vec![0.34; 4], k, None)).collect();
        let mut f = Field::new(cars, 7);
        f.track(t);
        f.place(t, t.len * 0.3);
        f
    }

    #[test]
    fn they_race_overtake_and_never_drive_through_each_other() {
        let (t, w) = monza();
        let mut f = field(&t);
        let lamps = |_: usize| vec![([0.8, 0.6, 2.3], true), ([-0.8, 0.6, 2.3], true), ([0.8, 0.7, -2.2], false), ([-0.8, 0.7, -2.2], false)];
        let mut now = 1000.;
        let mut worst = 0f32;
        for _ in 0..60 * 90 {
            now += 1000. / 60.;
            f.frame(&t, &w, now, true, 0.3, 0.6, true, "flow", &lamps);
            for a in 0..f.cars.len() {
                for b in a + 1..f.cars.len() {
                    let (x, y) = (&f.cars[a], &f.cars[b]);
                    let over_s = (x.len + y.len) / 2. - (x.s - y.s).abs();
                    let over_d = (x.wid + y.wid) / 2. - (x.d - y.d).abs();
                    if over_s > 0. && over_d > 0. {
                        worst = worst.max(over_s.min(over_d));
                    }
                }
            }
        }
        assert!(f.swaps > 0, "nobody changed places in 90 s");
        assert!(f.overtakes > 0, "no pass made in 90 s");
        assert!(worst < 0.6, "two cars {worst} m into each other");
        assert!(f.cars.iter().all(|c| c.d.abs() <= HALF - c.wid / 2. - 0.35 + 1e-3), "a car off the road");
        assert!(f.cars.iter().all(|c| c.v > 5. && c.v < 90.));
        assert!(f.shot.n > 3, "the film never cut");
    }

    #[test]
    fn the_slipstream_tows_on_a_straight() {
        let (t, w) = monza();
        let _ = w;
        // (the main straight: a car 20 m behind another in its line goes quicker than its own pace there)
        let mut f = field(&t);
        f.cars.truncate(2);
        let s = t.gantry as f32 * STEP - 200.;
        for (i, c) in f.cars.iter_mut().enumerate() {
            (c.s, c.d, c.v, c.line_k) = (s - i as f32 * 20., 0., 60., 0.);
            (c.power, c.grip) = (1., 1.);
            c.pace = pace(&t, 1., 1.);
        }
        let own = f.cars[1].pace[t.index(f.cars[1].s)] * (0.86 + 0.5 * 0.2);
        f.drive(&t, 0.5, 0.5, 10000.);
        assert!(f.cars[1].v > 60. && f.cars[1].v <= own * 1.04 * 1.03 + 0.01);
    }

    #[test]
    fn every_car_points_the_way_it_moves() {
        // (a model's front is +z: turned by its heading, that must lie along the way it went since the last frame)
        let (t, w) = monza();
        let mut f = field(&t);
        let lamps = |_: usize| vec![([0.8, 0.6, 2.3], true), ([0.8, 0.7, -2.2], false)];
        let mut now = 1000.;
        let mut was: Vec<[f32; 3]> = f.cars.iter().map(|c| c.pos).collect();
        for k in 0..60 * 30 {
            now += 1000. / 60.;
            f.frame(&t, &w, now, true, 0.3, 0.6, true, "flow", &lamps);
            for (i, (c, p)) in f.cars.iter().zip(was.iter_mut()).enumerate() {
                let (dx, dz) = (c.pos[0] - p[0], c.pos[2] - p[2]);
                let nose = rotate(&euler(c.rot), [0., 0., 1.]);
                let cos = (nose[0] * dx + nose[2] * dz) / (dx.hypot(dz) * nose[0].hypot(nose[2])).max(1e-6);
                // (a drift car's tail slides out by up to 0.55 rad; never more than about 40 degrees off)
                assert!(k < 2 || cos > 0.75, "car {i} points {:.0} degrees off the way it moves", cos.acos().to_degrees());
                *p = c.pos;
            }
        }
    }
}
