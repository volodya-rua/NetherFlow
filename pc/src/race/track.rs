// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A circuit as the race reads it (the page's sampleTrack, bridges and paceOf, race/race.js): its line from tracks.json
// through three.js's centripetal Catmull-Rom curve, taken every 3 m round the lap (three's own way: 200 arc-length
// steps, so the samples are where the page's are), its heights smoothed, a crossing raised onto a bridge, which way it
// points, how it bends, the racing line, how far out the scenery may go, and how fast each car takes each bit of it.

pub const STEP: f32 = 3.; // (metres between the track's samples)
pub const HALF: f32 = 6.5; // (the road's half width)
pub const KERB: f32 = 7.7;
pub const WALL: f32 = 18.;
pub const VERGE: f32 = 14.;

/// The samples round the lap (each list n long): where, which way along (t) and to the left (n), how it bends (k: >0
/// turning left), how steep, the racing line (metres left of the middle), how far out the scenery may go.
pub struct Track {
    pub n: usize,
    pub len: f32,
    pub px: Vec<f32>,
    pub py: Vec<f32>,
    pub pz: Vec<f32>,
    pub tx: Vec<f32>,
    pub tz: Vec<f32>,
    pub nx: Vec<f32>,
    pub nz: Vec<f32>,
    pub k: Vec<f32>,
    pub slope: Vec<f32>,
    pub line: Vec<f32>,
    pub lim: Vec<f32>,
    pub gantry: usize, // (the start line's sample: the world sets it)
}

// three.js's CubicPoly for a non-uniform Catmull-Rom segment
fn poly(x0: f64, x1: f64, x2: f64, x3: f64, dt0: f64, dt1: f64, dt2: f64, w: f64) -> f64 {
    let t1 = ((x1 - x0) / dt0 - (x2 - x0) / (dt0 + dt1) + (x2 - x1) / dt1) * dt1;
    let t2 = ((x2 - x1) / dt1 - (x3 - x1) / (dt1 + dt2) + (x3 - x2) / dt2) * dt1;
    let (c0, c1, c2, c3) = (x1, t1, -3. * x1 + 3. * x2 - 2. * t1 - t2, 2. * x1 - 2. * x2 + t1 + t2);
    c0 + c1 * w + c2 * w * w + c3 * w * w * w
}

// CatmullRomCurve3(pts, closed, 'centripetal').getPoint(t)
fn point(p: &[[f64; 3]], t: f64) -> [f64; 3] {
    let l = p.len();
    let f = l as f64 * t;
    let mut i = f.floor() as i64;
    let w = f - i as f64;
    if i <= 0 {
        i += ((i.unsigned_abs() as usize / l) as i64 + 1) * l as i64;
    }
    let i = i as usize;
    let (p0, p1, p2, p3) = (p[(i + l - 1) % l], p[i % l], p[(i + 1) % l], p[(i + 2) % l]);
    let d2 = |a: [f64; 3], b: [f64; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).powf(0.25);
    let mut dt1 = d2(p1, p2);
    if dt1 < 1e-4 {
        dt1 = 1.;
    }
    let dt0 = Some(d2(p0, p1)).filter(|d| *d >= 1e-4).unwrap_or(dt1);
    let dt2 = Some(d2(p2, p3)).filter(|d| *d >= 1e-4).unwrap_or(dt1);
    std::array::from_fn(|a| poly(p0[a], p1[a], p2[a], p3[a], dt0, dt1, dt2, w))
}

// getSpacedPoints(divisions): even steps of three's arc length table (200 divisions), linear between its entries
fn spaced(p: &[[f64; 3]], divisions: usize) -> Vec<[f64; 3]> {
    const ARC: usize = 200;
    let mut sums = vec![0.];
    let mut last = point(p, 0.);
    for d in 1..=ARC {
        let c = point(p, d as f64 / ARC as f64);
        let s = sums[d - 1] + ((c[0] - last[0]).powi(2) + (c[1] - last[1]).powi(2) + (c[2] - last[2]).powi(2)).sqrt();
        sums.push(s);
        last = c;
    }
    (0..=divisions)
        .map(|d| {
            let target = d as f64 / divisions as f64 * sums[ARC];
            let (mut lo, mut hi) = (0i64, ARC as i64);
            while lo <= hi {
                let i = lo + (hi - lo) / 2;
                let c = sums[i as usize] - target;
                if c < 0. {
                    lo = i + 1;
                } else if c > 0. {
                    hi = i - 1;
                } else {
                    hi = i;
                    break;
                }
            }
            let i = hi.max(0) as usize;
            let t = if sums[i] == target || i >= ARC { i as f64 / ARC as f64 } else { (i as f64 + (target - sums[i]) / (sums[i + 1] - sums[i])) / ARC as f64 };
            point(p, t)
        })
        .collect()
}

/// A circuit's line (x, y, z triples, as tracks.json has it) and its length, sampled round the lap.
pub fn sample(pts: &[f64], len: f64) -> Track {
    let src: Vec<[f64; 3]> = pts.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    let mut sp = spaced(&src, (len / STEP as f64).round() as usize);
    sp.pop();
    let n = sp.len();
    let at = |i: i64| sp[i.rem_euclid(n as i64) as usize];
    let z = || vec![0f32; n];
    let mut s = Track { n, len: n as f32 * STEP, px: z(), py: z(), pz: z(), tx: z(), tz: z(), nx: z(), nz: z(), k: z(), slope: z(), line: z(), lim: z(), gantry: 0 };
    for i in 0..n {
        let y: f64 = (-4..=4).map(|j| at(i as i64 + j)[1]).sum();
        (s.px[i], s.py[i], s.pz[i]) = (sp[i][0] as f32, (y / 9.) as f32, sp[i][2] as f32);
    }
    bridges(&mut s);
    let mut head = vec![0f64; n];
    for i in 0..n {
        let (a, b) = (at(i as i64 - 1), at(i as i64 + 1));
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let l = Some(dx.hypot(dz)).filter(|l| *l > 0.).unwrap_or(1.);
        (s.tx[i], s.tz[i], s.nx[i], s.nz[i]) = ((dx / l) as f32, (dz / l) as f32, (dz / l) as f32, (-dx / l) as f32); // (n: to the left, going round)
        head[i] = dx.atan2(dz);
        s.slope[i] = ((s.py[(i + 1) % n] as f64 - s.py[(i + n - 1) % n] as f64) / (2. * STEP as f64)) as f32;
    }
    let w = 4;
    let raw: Vec<f64> = (0..n)
        .map(|i| {
            let mut d = head[(i + w) % n] - head[(i + n - w) % n];
            d -= (d / std::f64::consts::TAU).round() * std::f64::consts::TAU;
            d / (2. * w as f64 * STEP as f64)
        })
        .collect();
    for i in 0..n {
        s.k[i] = ((-3..=3).map(|j| raw[(i as i64 + j).rem_euclid(n as i64) as usize]).sum::<f64>() / 7.) as f32;
    }
    // the racing line: out before a corner, in at its apex, out again after (smoothed)
    let ahead = (36. / STEP).round() as usize;
    let line: Vec<f64> = (0..n).map(|i| ((s.k[i] as f64 - s.k[(i + ahead) % n] as f64 * 1.1) * 420.).clamp(-4.6, 4.6)).collect();
    for i in 0..n {
        s.line[i] = ((-12..=12).map(|j| line[(i as i64 + j).rem_euclid(n as i64) as usize]).sum::<f64>() / 25.) as f32;
    }
    // how far out the scenery may go on each side before it folds over itself in a tight corner
    for i in 0..n {
        let m = (-6..=6).map(|j| s.k[(i as i64 + j).rem_euclid(n as i64) as usize].abs()).fold(0f32, f32::max);
        s.lim[i] = if m > 1e-4 { ((0.85 / m as f64) as f32).min(1e9) } else { 1e9 };
    }
    s
}

// Where a circuit crosses itself (Suzuka), the second pass over is raised onto a bridge (the map's heights are the ground's)
fn bridges(s: &mut Track) {
    let (n, gap) = (s.n, (300. / STEP).round() as usize);
    let mut i = 0;
    while i < n {
        let mut j = i + gap;
        while j < n.saturating_sub(if i < gap { gap - i } else { 0 }) {
            if ((s.px[i] - s.px[j]) as f64).hypot((s.pz[i] - s.pz[j]) as f64) <= 6. {
                let span = (160. / STEP).round() as i64;
                let lift = (9. + s.py[i] as f64 - s.py[j] as f64).max(0.);
                for d in -span..=span {
                    let at = (j as i64 + d).rem_euclid(n as i64) as usize;
                    s.py[at] = (s.py[at] as f64 + lift * (0.5 + 0.5 * (std::f64::consts::PI * d as f64 / span as f64).cos())) as f32;
                }
                return;
            }
            j += 2;
        }
        i += 2;
    }
}

/// How fast a car takes each bit of the lap (m/s): its grip in the corners, braking before them, its power out of them.
pub fn pace(s: &Track, grip: f32, power: f32) -> Vec<f32> {
    let (n, step) = (s.n, STEP as f64);
    let (top, brake, acc) = (72. + 16. * power as f64, 27. * grip as f64, 8.5 * power as f64);
    let mut v: Vec<f64> = s.k.iter().map(|k| top.min((27. * grip as f64 / (k.abs() as f64).max(1e-4)).sqrt())).collect();
    for _ in 0..2 {
        for i in (0..n).rev() {
            v[i] = v[i].min((v[(i + 1) % n].powi(2) + 2. * brake * step).sqrt());
        }
    }
    for _ in 0..2 {
        for i in 0..n {
            v[i] = v[i].min((v[(i + n - 1) % n].powi(2) + 2. * acc * step).sqrt());
        }
    }
    v.into_iter().map(|x| x as f32).collect()
}

impl Track {
    /// A list's value s metres round the lap, between its samples.
    pub fn at(&self, list: &[f32], s: f32) -> f32 {
        let f = (s / STEP).rem_euclid(self.n as f32);
        let i = (f.floor() as usize).min(self.n - 1);
        let (j, t) = ((i + 1) % self.n, f - i as f32);
        list[i] + (list[j] - list[i]) * t
    }

    /// The sample at s metres round the lap.
    pub fn index(&self, s: f32) -> usize {
        ((s / STEP).rem_euclid(self.n as f32).floor() as usize).min(self.n - 1)
    }

    /// Where s metres round the lap is, d metres left of the middle (on the road).
    pub fn pos(&self, s: f32, d: f32) -> [f32; 3] {
        [self.at(&self.px, s) + self.at(&self.nx, s) * d, self.at(&self.py, s), self.at(&self.pz, s) + self.at(&self.nz, s) * d]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a circle of radius r, its line given every 10 degrees
    fn ring(r: f64) -> Track {
        let pts: Vec<f64> = (0..36).flat_map(|i| {
            let a = i as f64 / 36. * std::f64::consts::TAU;
            [r * a.cos(), 0., r * a.sin()]
        }).collect();
        sample(&pts, std::f64::consts::TAU * r)
    }

    #[test]
    fn a_ring_bends_evenly_and_its_samples_are_3_m_apart() {
        let t = ring(200.);
        assert_eq!(t.n, (std::f64::consts::TAU * 200. / 3.).round() as usize);
        for i in 0..t.n {
            let j = (i + 1) % t.n;
            let d = (t.px[j] - t.px[i]).hypot(t.pz[j] - t.pz[i]);
            assert!((d - 3.).abs() < 0.1, "sample {i}: {d} m on");
            assert!((t.k[i].abs() - 1. / 200.).abs() < 2e-4, "k {}", t.k[i]);
            assert!((t.tx[i] * t.tx[i] + t.tz[i] * t.tz[i] - 1.).abs() < 1e-4);
            assert!(t.lim[i] > 160. && t.lim[i] < 180.); // (.85 / k)
        }
        // going round anticlockwise seen from above (+x to +z): the middle is to the right, so it turns right (k < 0)
        assert!(t.k[0] < 0.);
    }

    #[test]
    fn pace_holds_to_grip_braking_and_power() {
        let mut t = ring(100.);
        for i in 0..t.n / 2 {
            t.k[i] = 0.; // (half a straight)
        }
        let v = pace(&t, 1., 1.);
        let step = STEP;
        for i in 0..t.n {
            let j = (i + 1) % t.n;
            assert!(v[i] <= 88.001);
            if t.k[i] != 0. {
                assert!(v[i] <= (27. / t.k[i].abs()).sqrt() + 1e-3);
            }
            assert!(v[i] * v[i] <= v[j] * v[j] + 2. * 27. * step + 0.01, "brakes too late at {i}");
            assert!(v[j] * v[j] <= v[i] * v[i] + 2. * 8.5 * step + 0.01, "pulls too hard at {j}");
        }
        assert!(v[t.n / 4] > v[3 * t.n / 4]); // (quicker on the straight than in the corner)
    }

    #[test]
    fn every_circuit_samples_round_its_length() {
        let j: serde_json::Value = serde_json::from_slice(super::super::TRACKS).unwrap();
        for (key, t) in j["tracks"].as_object().unwrap() {
            let pts: Vec<f64> = t["pts"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
            let len = t["len"].as_f64().unwrap();
            let s = sample(&pts, len);
            assert_eq!(s.n, (len / 3.).round() as usize, "{key}");
            let lap: f32 = (0..s.n).map(|i| (s.px[(i + 1) % s.n] - s.px[i]).hypot(s.pz[(i + 1) % s.n] - s.pz[i])).sum();
            assert!((lap - len as f32).abs() < len as f32 * 0.02, "{key}: {lap} m round, {len} m long");
            assert!(s.k.iter().all(|k| k.is_finite()) && s.line.iter().all(|l| l.abs() <= 4.6));
        }
    }
}
