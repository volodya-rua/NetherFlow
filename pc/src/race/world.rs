// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What's round a circuit (the page's build, race/race.js), from its map (maps/<key>.json, OpenStreetMap): the ground at
// its real heights meeting the track's own, the road, its kerbs in the corners, the verge, the roads round it, the
// barriers (the map's, or walls of our own), the buildings with their lit windows, grandstands among them, the forests
// filled and the single trees, the floodlights and the light they put on the ground (baked in, as the page bakes it),
// the start line's gantry on the main straight, and the crowd. All on the processor, once a circuit: the graphics
// card's part is gpu.rs. The same seeded random as the page's: the same trees and people in the same places.
use super::paint::{Map, Rnd};
use super::track::{Track, HALF, KERB, STEP, VERGE, WALL};
use std::collections::{HashMap, HashSet};

/// The materials (the shader's own numbers for them: race.wgsl).
pub mod mat {
    pub const ROAD: f32 = 0.;
    pub const STREET: f32 = 1.;
    pub const KERB: f32 = 2.;
    pub const GROUND: f32 = 3.;
    pub const WALL: f32 = 4.;
    pub const CONCRETE: f32 = 5.;
    pub const TYRE: f32 = 6.;
    pub const FENCE: f32 = 7.;
    pub const LED_A: f32 = 8.;
    pub const LED_B: f32 = 9.;
    pub const STAND: f32 = 10.;
    pub const POLE: f32 = 11.;
    pub const HEAD: f32 = 12.;
    pub const HOUSE: f32 = 13.;
    pub const SIGN: f32 = 14.;
    pub const WHITE: f32 = 15.;
    #[allow(dead_code)] // (the trees' own program gives it: vs_tree)
    pub const TREE: f32 = 16.;
}

/// A vertex of the scenery: where, its normal, its colour (the light baked in), its texture place, its material and
/// (buildings) the seed of its windows (-1: none).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct V {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub c: [f32; 3],
    pub uv: [f32; 2],
    pub m: f32,
    pub s: f32,
}

/// A tree: where it stands, turned, its size and its tint.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Tree {
    pub p: [f32; 3],
    pub yaw: f32,
    pub s: [f32; 3],
    pub _pad: f32,
    pub c: [f32; 4],
}

/// A floodlight: its sample, its lamp up the pole.
pub struct Pole {
    pub i: usize,
    pub p: [f32; 3],
}

/// A circuit's scenery, ready for the graphics card, and what the race needs from it.
pub struct World {
    pub key: String,
    pub verts: Vec<V>,
    pub idx: Vec<u32>,
    pub fence: std::ops::Range<u32>, // (the catch fencing's share of idx: drawn see-through where the mesh is)
    pub trees: [Vec<Tree>; 2],      // (pines, leafy)
    pub poles: Vec<Pole>,
    pub dots: Vec<[f32; 3]>,           // (the floodlights' glows)
    pub crowd: Vec<([f32; 3], [f32; 3])>, // (where each person is, their colour)
    pub starts: [[f32; 3]; 5],         // (the five red lights)
    pub occ: HashSet<(i32, i32)>,      // (6 m squares where buildings stand)
    pub near: Near,
    pub away: Away,
    pub dem: Dem,
    pub x0: f32,
    pub z0: f32,
    pub sx: f32,
    pub sz: f32,
    pub said: String, // (what was built: for the log)
}

/// What's near: every 2nd sample in 40 m squares.
pub struct Near {
    cells: HashMap<(i32, i32), Vec<usize>>,
}
pub struct Hit {
    pub i: usize,
    pub d: f32,
    pub y: f32,
}

impl Near {
    fn new(t: &Track) -> Near {
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for i in (0..t.n).step_by(2) {
            cells.entry(((t.px[i] / 40.).floor() as i32, (t.pz[i] / 40.).floor() as i32)).or_default().push(i);
        }
        Near { cells }
    }
    /// The nearest sample within r metres (and the lowest within 25 m: under a bridge, the ground's the lower road).
    pub fn at(&self, t: &Track, x: f32, z: f32, r: f32) -> Option<Hit> {
        let (mut best, mut bi, mut low) = (r as f64 * r as f64, usize::MAX, f32::INFINITY);
        let (cx, cz, m) = ((x / 40.).floor() as i32, (z / 40.).floor() as i32, (r / 40.).ceil() as i32);
        for a in -m..=m {
            for b in -m..=m {
                for &i in self.cells.get(&(cx + a, cz + b)).map_or(&[][..], |v| &v[..]) {
                    let d = (t.px[i] as f64 - x as f64).powi(2) + (t.pz[i] as f64 - z as f64).powi(2);
                    if d < best {
                        (best, bi) = (d, i);
                    }
                    if d < 625. {
                        low = low.min(t.py[i]);
                    }
                }
            }
        }
        (bi != usize::MAX).then(|| Hit { i: bi, d: best.sqrt() as f32, y: low.min(t.py[bi]) })
    }
}

/// How far anywhere is from the track: a 20 m grid of distances (a chamfer pass out from the track's samples).
pub struct Away {
    x0: f32,
    z0: f32,
    nx: usize,
    nz: usize,
    d: Vec<f32>,
}
impl Away {
    fn new(t: &Track, x0: f32, z0: f32, sx: f32, sz: f32) -> Away {
        const DC: f32 = 20.;
        let (nx, nz) = ((sx / DC).ceil() as usize + 1, (sz / DC).ceil() as usize + 1);
        let mut d = vec![1e6f32; nx * nz];
        for i in 0..t.n {
            let (ci, cj) = (((t.px[i] - x0) / DC).round() as i64, ((t.pz[i] - z0) / DC).round() as i64);
            if ci >= 0 && cj >= 0 && (ci as usize) < nx && (cj as usize) < nz {
                let k = cj as usize * nx + ci as usize;
                d[k] = d[k].min(((x0 + ci as f32 * DC - t.px[i]) as f64).hypot((z0 + cj as f32 * DC - t.pz[i]) as f64) as f32);
            }
        }
        for (j0, j1, dj, i0, i1, di) in [(0i64, nz as i64, 1i64, 0i64, nx as i64, 1i64), (nz as i64 - 1, -1, -1, nx as i64 - 1, -1, -1)] {
            let mut j = j0;
            while j != j1 {
                let mut i = i0;
                while i != i1 {
                    let mut v = d[j as usize * nx + i as usize];
                    for (a, b, c) in [(-di, 0, DC), (0, -dj, DC), (-di, -dj, DC * 1.414), (di, -dj, DC * 1.414)] {
                        let (x, y) = (i + a, j + b);
                        if x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < nz {
                            v = v.min(d[y as usize * nx + x as usize] + c);
                        }
                    }
                    d[j as usize * nx + i as usize] = v;
                    i += di;
                }
                j += dj;
            }
        }
        Away { x0, z0, nx, nz, d }
    }
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let j = (((z - self.z0) / 20.).round().max(0.) as usize).min(self.nz - 1);
        let i = (((x - self.x0) / 20.).round().max(0.) as usize).min(self.nx - 1);
        self.d[j * self.nx + i]
    }
}

/// The map's heights (metres), or a little under the track's own when it has none.
pub struct Dem {
    grid: Option<super::paint::Grid>,
    avg: f32,
    sx: f32,
    sz: f32,
}
impl Dem {
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let Some(g) = &self.grid else { return self.avg - 2. };
        let fx = ((x - g.x0) / self.sx).clamp(0., 1.) * (g.nx - 1) as f32;
        let fz = ((z - g.z0) / self.sz).clamp(0., 1.) * (g.nz - 1) as f32;
        let (i, j) = ((fx.floor() as usize).min(g.nx - 2), (fz.floor() as usize).min(g.nz - 2));
        let (u, v) = (fx - i as f32, fz - j as f32);
        let h = |a: usize, b: usize| g.h.get(b * g.nx + a).copied().unwrap_or(0.) / 10.;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        mix(mix(h(i, j), h(i + 1, j), u), mix(h(i, j + 1), h(i + 1, j + 1), u), v)
    }
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl World {
    /// The ground: the map's heights, meeting the track's own along it.
    pub fn ground(&self, t: &Track, x: f32, z: f32) -> f32 {
        if self.away.at(x, z) > 140. {
            return self.dem.at(x, z);
        }
        match self.near.at(t, x, z, 120.) {
            Some(q) => {
                let k = ss(VERGE + 2., 110., q.d);
                (q.y - 0.35) + (self.dem.at(x, z) - (q.y - 0.35)) * k
            }
            None => self.dem.at(x, z),
        }
    }
    /// A building stands here (a camera by the track mustn't film one instead of the race).
    pub fn blocked(&self, x: f32, z: f32) -> bool {
        self.occ.contains(&((x / 6.).floor() as i32, (z / 6.).floor() as i32))
    }
}

fn in_poly(p: &[f32], x: f32, z: f32) -> bool {
    let mut k = false;
    let m = p.len() / 2;
    let mut j = m.wrapping_sub(1);
    for i in 0..m {
        let (xi, zi, xj, zj) = (p[i * 2], p[i * 2 + 1], p[j * 2], p[j * 2 + 1]);
        if (zi > z) != (zj > z) && x < (xj - xi) * (z - zi) / (zj - zi) + xi {
            k = !k;
        }
        j = i;
    }
    k
}

fn bbox(p: &[f32]) -> (f32, f32, f32, f32) {
    p.chunks_exact(2).fold((1e9, -1e9, 1e9, -1e9), |(a, b, c, d), q| (a.min(q[0]), b.max(q[0]), c.min(q[1]), d.max(q[1])))
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l > 0. { [a[0] / l, a[1] / l, a[2] / l] } else { [0., 1., 0.] }
}

/// The scenery's one mesh, piece by piece (each piece's normals smoothed over its own triangles, as three.js's
/// computeVertexNormals does for one geometry).
struct Mesh {
    v: Vec<V>,
    i: Vec<u32>,
}
impl Mesh {
    fn piece(&mut self, v: Vec<V>, tris: &[u32], smooth: bool) {
        let base = self.v.len() as u32;
        let mut v = v;
        if smooth {
            let mut acc = vec![[0f32; 3]; v.len()];
            for t in tris.chunks_exact(3) {
                let (a, b, c) = (v[t[0] as usize].p, v[t[1] as usize].p, v[t[2] as usize].p);
                let f = cross(sub(c, b), sub(a, b));
                for &k in t {
                    for q in 0..3 {
                        acc[k as usize][q] += f[q];
                    }
                }
            }
            for (x, a) in v.iter_mut().zip(acc) {
                x.n = norm(a);
            }
        }
        self.v.extend(v);
        self.i.extend(tris.iter().map(|k| k + base));
    }
}

fn vx(p: [f32; 3], c: [f32; 3], uv: [f32; 2], m: f32) -> V {
    V { p, n: [0., 1., 0.], c, uv, m, s: -1. }
}

/// The light the floodlights put on the ground (worked out once: it's what most of the track's lit by).
struct Pool {
    cells: HashMap<(i32, i32), Vec<[f32; 2]>>,
}
impl Pool {
    fn at(&self, x: f32, z: f32) -> f32 {
        let (cx, cz) = ((x / 100.).floor() as i32, (z / 100.).floor() as i32);
        let mut s = 0f64;
        for a in -1..=1 {
            for b in -1..=1 {
                for p in self.cells.get(&(cx + a, cz + b)).map_or(&[][..], |v| &v[..]) {
                    s += (-(((p[0] - x) as f64).powi(2) + ((p[1] - z) as f64).powi(2)) / (2. * 26. * 26.)).exp();
                }
            }
        }
        s as f32
    }
    fn lit(&self, x: f32, z: f32, k: f32) -> f32 {
        0.12 + self.at(x, z).min(1.6) * k
    }
}

// a strip along the track between two sideways offsets (o: left of the middle; a left of b) — or a wall at one offset
#[allow(clippy::too_many_arguments)]
fn ribbon(t: &Track, a: f32, b: f32, ya: f32, yb: f32, vlen: f32, mask: Option<&[bool]>, lit: Option<(&Pool, f32)>, m: f32, out: &mut Mesh) {
    let n = t.n;
    let lim = |i: usize, o: f32| {
        if o > 0. { o.min(t.lim[i] * if t.k[i] > 0. { 1. } else { 1e3 }) } else { o.max(-t.lim[i] * if t.k[i] < 0. { 1. } else { 1e3 }) }
    };
    let mut v = Vec::with_capacity(n * 2);
    let mut tris = Vec::with_capacity(n * 6);
    for i in 0..n {
        let (oa, ob) = (lim(i, a), lim(i, b));
        let (x, y, z) = (t.px[i], t.py[i], t.pz[i]);
        let (xa, za, xb, zb) = (x + t.nx[i] * oa, z + t.nz[i] * oa, x + t.nx[i] * ob, z + t.nz[i] * ob);
        let col = |x: f32, z: f32| lit.map_or([1.; 3], |(p, k)| [p.lit(x, z, k); 3]);
        let along = i as f32 * STEP / vlen;
        v.push(vx([xa, y + ya, za], col(xa, za), [0., along], m));
        v.push(vx([xb, y + yb, zb], col(xb, zb), [1., along], m));
        if mask.is_none_or(|k| k[i]) {
            let j = ((i + 1) % n) as u32;
            let i = i as u32;
            tris.extend([2 * i, 2 * i + 1, 2 * j, 2 * i + 1, 2 * j + 1, 2 * j]);
        }
    }
    out.piece(v, &tris, true);
}

// a flat strip along a map's line (a road), on the ground
fn line_strip(lines: &[&Vec<f32>], width: f32, y_of: &dyn Fn(f32, f32) -> f32, col: &dyn Fn(f32, f32) -> f32, out: &mut Mesh) {
    let (mut v, mut tris) = (Vec::new(), Vec::new());
    for p in lines {
        let m = p.len() / 2;
        if m < 2 {
            continue;
        }
        let base = v.len() as u32;
        let mut along = 0f32;
        for i in 0..m {
            let (a, b) = (i.saturating_sub(1), (i + 1).min(m - 1));
            let (dx, dz) = (p[b * 2] - p[a * 2], p[b * 2 + 1] - p[a * 2 + 1]);
            let l = Some(dx.hypot(dz)).filter(|l| *l > 0.).unwrap_or(1.);
            let (x, z) = (p[i * 2], p[i * 2 + 1]);
            let (ox, oz, y) = (dz / l * width / 2., -dx / l * width / 2., y_of(x, z));
            if i > 0 {
                along += (x - p[i * 2 - 2]).hypot(z - p[i * 2 - 1]);
            }
            let c = [col(x, z); 3];
            v.push(vx([x + ox, y, z + oz], c, [0., along / 6.], mat::STREET));
            v.push(vx([x - ox, y, z - oz], c, [1., along / 6.], mat::STREET));
            if i > 0 {
                let q = base + i as u32 * 2;
                tris.extend([q - 2, q - 1, q, q - 1, q + 1, q]);
            }
        }
    }
    out.piece(v, &tris, true);
}

// a wall standing on a map's line (a barrier, a fence, a light strip)
fn line_wall(lines: &[&Vec<f32>], h0: f32, h1: f32, y_of: &dyn Fn(f32, f32) -> f32, ulen: f32, m: f32, out: &mut Mesh) {
    let (mut v, mut tris) = (Vec::new(), Vec::new());
    for p in lines {
        let n = p.len() / 2;
        if n < 2 {
            continue;
        }
        let base = v.len() as u32;
        let mut along = 0f32;
        for i in 0..n {
            let (x, z) = (p[i * 2], p[i * 2 + 1]);
            let y = y_of(x, z);
            if i > 0 {
                along += (x - p[i * 2 - 2]).hypot(z - p[i * 2 - 1]);
            }
            v.push(vx([x, y + h0, z], [1.; 3], [0., along / ulen], m));
            v.push(vx([x, y + h1, z], [1.; 3], [(h1 - h0) / ulen, along / ulen], m));
            if i > 0 {
                let q = base + i as u32 * 2;
                tris.extend([q - 2, q, q - 1, q - 1, q, q + 1]);
            }
        }
    }
    out.piece(v, &tris, true);
}

// a simple polygon cut into triangles (ear clipping: footprints are small)
// ponytail: O(n²)–O(n³) ear clipping, not earcut; a fan of what's left if no ear is found (a self-crossing footprint)
fn triangulate(ring: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..ring.len()).collect();
    let mut out = Vec::new();
    let area2 = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    let mut guard = 0;
    while idx.len() > 3 && guard < ring.len() * ring.len() {
        guard += 1;
        let m = idx.len();
        let mut cut = None;
        for k in 0..m {
            let (a, b, c) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            if area2(ring[a], ring[b], ring[c]) <= 0. {
                continue; // (a reflex corner)
            }
            let inside = idx.iter().any(|&p| {
                p != a && p != b && p != c && {
                    let q = ring[p];
                    area2(ring[a], ring[b], q) >= 0. && area2(ring[b], ring[c], q) >= 0. && area2(ring[c], ring[a], q) >= 0.
                }
            });
            if !inside {
                cut = Some(k);
                break;
            }
        }
        match cut {
            Some(k) => {
                out.push([idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]]);
                idx.remove(k);
            }
            None => break,
        }
    }
    for k in 1..idx.len().saturating_sub(1) {
        out.push([idx[0], idx[k], idx[k + 1]]);
    }
    out
}

// three.js's CylinderGeometry (a cone: rt 0, open), as positions and normals; its triangles
fn cylinder(rt: f32, rb: f32, h: f32, radial: usize, hseg: usize, open: bool) -> (Vec<([f32; 3], [f32; 3])>, Vec<u32>) {
    let (mut v, mut tri) = (Vec::new(), Vec::new());
    let slope = (rb - rt) / h;
    let mut rows = Vec::new();
    for y in 0..=hseg {
        let t = y as f32 / hseg as f32;
        let r = t * (rb - rt) + rt;
        let mut row = Vec::new();
        for x in 0..=radial {
            let th = x as f32 / radial as f32 * std::f32::consts::TAU;
            let (s, c) = th.sin_cos();
            row.push(v.len() as u32);
            v.push(([r * s, -t * h + h / 2., r * c], norm([s, slope, c])));
        }
        rows.push(row);
    }
    for x in 0..radial {
        for y in 0..hseg {
            let (a, b, c, d) = (rows[y][x], rows[y + 1][x], rows[y + 1][x + 1], rows[y][x + 1]);
            if rt > 0. || y != 0 {
                tri.extend([a, b, d]);
            }
            if rb > 0. || y != hseg - 1 {
                tri.extend([b, c, d]);
            }
        }
    }
    if !open {
        for (top, r, sign) in [(true, rt, 1f32), (false, rb, -1f32)] {
            if r <= 0. {
                continue;
            }
            let centre = v.len() as u32;
            for x in 1..=radial {
                let _ = x;
                v.push(([0., h / 2. * sign, 0.], [0., sign, 0.]));
            }
            let ring = v.len() as u32;
            for x in 0..=radial {
                let th = x as f32 / radial as f32 * std::f32::consts::TAU;
                let (s, c) = th.sin_cos();
                v.push(([r * s, h / 2. * sign, r * c], [0., sign, 0.]));
            }
            for x in 0..radial as u32 {
                let (c, i) = (centre + x, ring + x);
                if top {
                    tri.extend([i, i + 1, c]);
                } else {
                    tri.extend([i + 1, i, c]);
                }
            }
        }
    }
    (v, tri)
}

// smooth normals over indexed triangles (computeVertexNormals)
fn smooth(v: &mut [([f32; 3], [f32; 3])], tri: &[u32]) {
    let mut acc = vec![[0f32; 3]; v.len()];
    for t in tri.chunks_exact(3) {
        let (a, b, c) = (v[t[0] as usize].0, v[t[1] as usize].0, v[t[2] as usize].0);
        let f = cross(sub(c, b), sub(a, b));
        for &k in t {
            for q in 0..3 {
                acc[k as usize][q] += f[q];
            }
        }
    }
    for (x, a) in v.iter_mut().zip(acc) {
        x.1 = norm(a);
    }
}

/// A tree's own vertex: where, its normal, its colour (needles, leaves, bark).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TV {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub c: [f32; 3],
}

fn unindex(v: &[([f32; 3], [f32; 3])], tri: &[u32], c: [f32; 3], dy: f32, dx: f32, dz: f32, out: &mut Vec<TV>) {
    for &k in tri {
        let (p, n) = v[k as usize];
        out.push(TV { p: [p[0] + dx, p[1] + dy, p[2] + dz], n, c });
    }
}

fn cone(r: f32, h: f32, y: f32, c: [f32; 3], out: &mut Vec<TV>) {
    let (mut v, tri) = cylinder(0., r, h, 12, 2, true);
    for x in v.iter_mut() {
        let rr = x.0[0].hypot(x.0[2]);
        x.0[1] = x.0[1] - rr * 0.18 + (x.0[2].atan2(x.0[0]) * 6.).sin() * 0.12 * rr;
    }
    smooth(&mut v, &tri);
    unindex(&v, &tri, c, y + h / 2. + 1.5, 0., 0., out);
}

fn trunk(r: f32, h: f32, out: &mut Vec<TV>) {
    let (v, tri) = cylinder(r * 0.7, r, h, 5, 1, false);
    unindex(&v, &tri, [0.05, 0.035, 0.025], h / 2., 0., 0., out);
}

// three.js's IcosahedronGeometry(r, 2): each face cut in 9, on the sphere; then lumpy and faceted
fn blob(r: f32, y: f32, x: f32, c: [f32; 3], out: &mut Vec<TV>) {
    let t = (1. + 5f32.sqrt()) / 2.;
    let vs: [[f32; 3]; 12] = [[-1., t, 0.], [1., t, 0.], [-1., -t, 0.], [1., -t, 0.], [0., -1., t], [0., 1., t], [0., -1., -t], [0., 1., -t], [t, 0., -1.], [t, 0., 1.], [-t, 0., -1.], [-t, 0., 1.]];
    const F: [usize; 60] = [0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1];
    let lerp = |a: [f32; 3], b: [f32; 3], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
    let mut pts = Vec::new();
    let cols = 3usize;
    for f in F.chunks_exact(3) {
        let (a, b, c) = (vs[f[0]], vs[f[1]], vs[f[2]]);
        let mut g: Vec<Vec<[f32; 3]>> = Vec::new();
        for i in 0..=cols {
            let (aj, bj) = (lerp(a, c, i as f32 / cols as f32), lerp(b, c, i as f32 / cols as f32));
            let rows = cols - i;
            g.push((0..=rows).map(|j| if j == 0 && i == cols { aj } else { lerp(aj, bj, j as f32 / rows.max(1) as f32) }).collect());
        }
        for i in 0..cols {
            for j in 0..2 * (cols - i) - 1 {
                let k = j / 2;
                if j % 2 == 0 {
                    pts.extend([g[i][k + 1], g[i + 1][k], g[i][k]]);
                } else {
                    pts.extend([g[i][k + 1], g[i + 1][k + 1], g[i + 1][k]]);
                }
            }
        }
    }
    let pts: Vec<[f32; 3]> = pts
        .into_iter()
        .map(|p| {
            let p = norm(p);
            let p = [p[0] * r, p[1] * r, p[2] * r];
            let k = 1. + 0.14 * (p[0] * 2.1).sin() * (p[2] * 1.7 + p[1]).cos();
            [p[0] * k, p[1] * k * 0.82, p[2] * k]
        })
        .collect();
    for tri in pts.chunks_exact(3) {
        let n = norm(cross(sub(tri[2], tri[1]), sub(tri[0], tri[1])));
        for p in tri {
            out.push(TV { p: [p[0] + x, p[1] + y, p[2] + x * 0.4], n, c });
        }
    }
}

/// The two trees' shapes (vertex colours: needles, leaves, bark): a pine and a leafy one.
pub fn tree_shapes() -> [Vec<TV>; 2] {
    let mut pine = Vec::new();
    cone(3.6, 4.2, 0., [0.045, 0.08, 0.045], &mut pine);
    cone(3.1, 4., 2.6, [0.05, 0.088, 0.05], &mut pine);
    cone(2.5, 3.8, 5., [0.056, 0.095, 0.054], &mut pine);
    cone(1.9, 3.4, 7.3, [0.06, 0.1, 0.058], &mut pine);
    cone(1.2, 3., 9.4, [0.066, 0.108, 0.062], &mut pine);
    trunk(0.25, 2.5, &mut pine);
    let mut leafy = Vec::new();
    blob(2.9, 5.6, 0., [0.065, 0.095, 0.045], &mut leafy);
    blob(2.2, 7.4, 1.4, [0.072, 0.1, 0.05], &mut leafy);
    blob(2.1, 6.6, -1.6, [0.06, 0.09, 0.045], &mut leafy);
    trunk(0.3, 4., &mut leafy);
    [pine, leafy]
}

// a box (three.js's BoxGeometry), turned by `rot` (columns: its x, y, z) and put at `at`
fn boxed(w: f32, h: f32, d: f32, at: [f32; 3], rot: [[f32; 3]; 3], m: f32, out: &mut Mesh) {
    let tf = |p: [f32; 3]| [at[0] + rot[0][0] * p[0] + rot[1][0] * p[1] + rot[2][0] * p[2], at[1] + rot[0][1] * p[0] + rot[1][1] * p[1] + rot[2][1] * p[2], at[2] + rot[0][2] * p[0] + rot[1][2] * p[1] + rot[2][2] * p[2]];
    let tn = |p: [f32; 3]| [rot[0][0] * p[0] + rot[1][0] * p[1] + rot[2][0] * p[2], rot[0][1] * p[0] + rot[1][1] * p[1] + rot[2][1] * p[2], rot[0][2] * p[0] + rot[1][2] * p[1] + rot[2][2] * p[2]];
    let (hw, hh, hd) = (w / 2., h / 2., d / 2.);
    let mut v = Vec::new();
    let mut tris = Vec::new();
    // each face: its normal, and two axes across it (u, v) so that u × v = normal
    for (n, u, vv) in [([1., 0., 0.], [0., 0., -1.], [0., 1., 0.]), ([-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]), ([0., 1., 0.], [1., 0., 0.], [0., 0., -1.]), ([0., -1., 0.], [1., 0., 0.], [0., 0., 1.]), ([0., 0., 1.], [1., 0., 0.], [0., 1., 0.]), ([0., 0., -1.], [-1., 0., 0.], [0., 1., 0.])] {
        let b = v.len() as u32;
        let ext = [hw, hh, hd];
        let f = |a: [f32; 3], s: f32| [a[0] * s, a[1] * s, a[2] * s];
        let dot = |a: [f32; 3], e: [f32; 3]| (a[0] * e[0]).abs() + (a[1] * e[1]).abs() + (a[2] * e[2]).abs();
        let (cn, cu, cv) = (dot(n, ext), dot(u, ext), dot(vv, ext));
        for (su, sv) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let p = [f(n, cn)[0] + f(u, cu * su)[0] + f(vv, cv * sv)[0], f(n, cn)[1] + f(u, cu * su)[1] + f(vv, cv * sv)[1], f(n, cn)[2] + f(u, cu * su)[2] + f(vv, cv * sv)[2]];
            let mut x = vx(tf(p), [1.; 3], [(su + 1.) / 2., (sv + 1.) / 2.], m);
            x.n = tn(n);
            v.push(x);
        }
        tris.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    out.piece(v, &tris, false);
}

// a flat plane (three.js's PlaneGeometry, facing +z) w × h, turned and put there; uv (0, 0) at its top left
fn plane(w: f32, h: f32, at: [f32; 3], rot: [[f32; 3]; 3], c: [f32; 3], m: f32, out: &mut Mesh) {
    let tf = |p: [f32; 2]| [at[0] + rot[0][0] * p[0] + rot[1][0] * p[1], at[1] + rot[0][1] * p[0] + rot[1][1] * p[1], at[2] + rot[0][2] * p[0] + rot[1][2] * p[1]];
    let n = [rot[2][0], rot[2][1], rot[2][2]];
    let v: Vec<V> = [([-w / 2., h / 2.], [0., 0.]), ([w / 2., h / 2.], [1., 0.]), ([-w / 2., -h / 2.], [0., 1.]), ([w / 2., -h / 2.], [1., 1.])]
        .into_iter()
        .map(|(p, uv)| V { p: tf(p), n, c, uv, m, s: -1. })
        .collect();
    out.piece(v, &[0, 2, 1, 2, 3, 1], false);
}

// a turn about y by a (as columns)
fn yaw(a: f32) -> [[f32; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[c, 0., -s], [0., 1., 0.], [s, 0., c]]
}
fn mul3(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    std::array::from_fn(|j| std::array::from_fn(|i| a[0][i] * b[j][0] + a[1][i] * b[j][1] + a[2][i] * b[j][2]))
}
fn apply(r: [[f32; 3]; 3], p: [f32; 3]) -> [f32; 3] {
    [r[0][0] * p[0] + r[1][0] * p[1] + r[2][0] * p[2], r[0][1] * p[0] + r[1][1] * p[1] + r[2][1] * p[2], r[0][2] * p[0] + r[1][2] * p[1] + r[2][2] * p[2]]
}

/// A circuit's scenery from its track (its gantry placed on it) and its map.
pub fn build(key: &str, tm: &mut Track, m: &Map) -> World {
    let t: &Track = tm;
    let n = t.n;
    let mut r = Rnd::new(n as u64);
    let near = Near::new(t);
    let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for i in 0..n {
        (lo[0], lo[1], hi[0], hi[1]) = (lo[0].min(t.px[i]), lo[1].min(t.pz[i]), hi[0].max(t.px[i]), hi[1].max(t.pz[i]));
    }
    let avg = (t.py.iter().map(|&y| y as f64).sum::<f64>() / n as f64) as f32;
    let (x0, z0, sx, sz) = match &m.grid {
        Some(g) => (g.x0, g.z0, (g.nx - 1) as f32 * g.step, (g.nz - 1) as f32 * g.step),
        None => (lo[0] - 700., lo[1] - 700., hi[0] - lo[0] + 1400., hi[1] - lo[1] + 1400.),
    };
    let away = Away::new(t, x0, z0, sx, sz);
    let dem = Dem { grid: m.grid.as_ref().map(|g| super::paint::Grid { x0: g.x0, z0: g.z0, step: g.step, nx: g.nx, nz: g.nz, h: g.h.clone() }), avg, sx, sz };
    let mut w = World { key: key.into(), verts: Vec::new(), idx: Vec::new(), fence: 0..0, trees: [Vec::new(), Vec::new()], poles: Vec::new(), dots: Vec::new(), crowd: Vec::new(), starts: [[0.; 3]; 5], occ: HashSet::new(), near, away, dem, x0, z0, sx, sz, said: String::new() };
    let ground = |w: &World, x: f32, z: f32| w.ground(t, x, z);

    // the floodlights, and the light they put on the ground
    let mut poles = Vec::new();
    let (mut i, mut side) = (0usize, 1f32);
    let every = (70. / STEP).round() as usize;
    while i < n {
        let o = side * (WALL + 5.).min(t.lim[i] * 0.8);
        let (x, z) = (t.px[i] + t.nx[i] * o, t.pz[i] + t.nz[i] * o);
        poles.push((i, [x, t.py[i] + 20., z], [x, t.py[i], z], [t.px[i] - t.nx[i] * o * 0.25, t.py[i], t.pz[i] - t.nz[i] * o * 0.25]));
        i += every;
        side = -side;
    }
    let mut pool = Pool { cells: HashMap::new() };
    for p in &poles {
        pool.cells.entry(((p.3[0] / 100.).floor() as i32, (p.3[2] / 100.).floor() as i32)).or_default().push([p.3[0], p.3[2]]);
    }
    let mut corner = vec![false; n];
    for i in 0..n {
        if t.k[i].abs() > 1. / 260. {
            for j in -7i64..=7 {
                corner[(i as i64 + j).rem_euclid(n as i64) as usize] = true;
            }
        }
    }
    let mut mesh = Mesh { v: Vec::new(), i: Vec::new() };

    // the track, its kerbs, the verge beside it (the map's colours: the real grass, gravel or tarmac run-off)
    ribbon(t, HALF, -HALF, 0.04, 0.04, 6., None, Some((&pool, 1.4)), mat::ROAD, &mut mesh);
    for s in [1f32, -1.] {
        let (a, b) = if s > 0. { (KERB, HALF) } else { (-HALF, -KERB) };
        ribbon(t, a, b, 0.07, 0.07, 3., Some(&corner[..]), Some((&pool, 1.2)), mat::KERB, &mut mesh);
        let (a, b, ya, yb) = if s > 0. { (VERGE, HALF, -0.3, 0.) } else { (-HALF, -VERGE, 0., -0.3) };
        ribbon(t, a, b, ya, yb, 10., None, Some((&pool, 1.1)), mat::GROUND, &mut mesh);
    }
    // the ground: the map's heights, meeting the track's own along it (12 m apart)
    let (gx, gz) = ((sx / 12.).round() as usize, (sz / 12.).round() as usize);
    let mut tv = Vec::with_capacity((gx + 1) * (gz + 1));
    for iz in 0..=gz {
        for ix in 0..=gx {
            let (x, z) = (x0 + ix as f32 * sx / gx as f32, z0 + iz as f32 * sz / gz as f32);
            let f = pool.lit(x, z, 0.9);
            tv.push(vx([x, ground(&w, x, z) - 0.05, z], [f; 3], [0., 0.], mat::GROUND));
        }
    }
    let mut tt = Vec::with_capacity(gx * gz * 6);
    for iz in 0..gz as u32 {
        for ix in 0..gx as u32 {
            let row = gx as u32 + 1;
            let (a, b, c, d) = (ix + row * iz, ix + row * (iz + 1), ix + 1 + row * (iz + 1), ix + 1 + row * iz);
            tt.extend([a, b, d, b, c, d]);
        }
    }
    mesh.piece(tv, &tt, true);
    // the roads round it and the pit lane, on the ground
    let mut widths: Vec<f32> = Vec::new();
    for (wd, _) in &m.roads {
        if !widths.contains(wd) {
            widths.push(*wd);
        }
    }
    for wd in widths {
        let lines: Vec<&Vec<f32>> = m.roads.iter().filter(|r| r.0 == wd).map(|r| &r.1).collect();
        line_strip(&lines, wd, &|x, z| ground(&w, x, z) + 0.06, &|x, z| pool.lit(x, z, 0.9), &mut mesh);
    }
    // barriers: the map's, where it has them along the track; otherwise a wall each side
    let bars: Vec<&(u8, Vec<f32>)> = m.barriers.iter().filter(|b| b.1.len() >= 4 && w.away.at(b.1[0], b.1[1]) < 45.).collect();
    let bar_len: f32 = bars.iter().map(|b| b.1.chunks_exact(2).collect::<Vec<_>>().windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum::<f32>()).sum();
    let own_walls = bar_len < t.len * 0.8;
    let on_ground = |x: f32, z: f32| ground(&w, x, z) + 0.02;
    let of = |k: u8| bars.iter().filter(|b| b.0 == k).map(|b| &b.1).collect::<Vec<_>>();
    line_wall(&of(1), 0., 0.75, &on_ground, 4., mat::WALL, &mut mesh);
    line_wall(&of(2), 0., 1.1, &on_ground, 4., mat::CONCRETE, &mut mesh);
    line_wall(&of(4), 0., 0.9, &on_ground, 4., mat::TYRE, &mut mesh);
    let mut fence = Mesh { v: Vec::new(), i: Vec::new() }; // (the catch fencing: its own share of the indices, see-through where the mesh is)
    line_wall(&of(3), 0., 3.2, &on_ground, 0.35, mat::FENCE, &mut fence);
    let lit2: Vec<&Vec<f32>> = bars.iter().filter(|b| (b.0 == 1 || b.0 == 2) && w.away.at(b.1[0], b.1[1]) < 30.).map(|b| &b.1).collect();
    for k in 0..2 {
        let some: Vec<&Vec<f32>> = lit2.iter().enumerate().filter(|(i, _)| i % 2 == k).map(|(_, b)| *b).collect();
        line_wall(&some, 1.12, 1.26, &on_ground, 6., if k == 0 { mat::LED_A } else { mat::LED_B }, &mut mesh);
    }
    if own_walls {
        for s in [1f32, -1.] {
            ribbon(t, s * WALL, s * WALL, 0., 1.05, 4., None, None, mat::WALL, &mut mesh);
            ribbon(t, s * (WALL - 0.02), s * (WALL - 0.02), 1.05, 1.2, 6., None, None, if s > 0. { mat::LED_A } else { mat::LED_B }, &mut mesh);
        }
    }
    // the buildings, grandstands among them
    let houses = buildings(&m.buildings, &w, t, &pool, &mut mesh);
    // the floodlights: a pole, a lamp facing the track, a glow
    let (pv, pt) = cylinder(0.22, 0.32, 20., 8, 1, false);
    for p in &poles {
        let v: Vec<V> = pv.iter().map(|(q, nn)| V { p: [q[0] + p.2[0], q[1] + 10. + p.2[1], q[2] + p.2[2]], n: *nn, c: [1.; 3], uv: [0.; 2], m: mat::POLE, s: -1. }).collect();
        mesh.piece(v, &pt, false);
        let dir = norm(sub(p.3, p.1));
        // (turned from facing +z to face the lamp's aim: the shortest turn, as setFromUnitVectors)
        let rot = turn([0., 0., 1.], dir);
        boxed(3.4, 1.3, 0.35, p.1, rot, mat::HEAD, &mut mesh);
        w.dots.push([p.1[0] + dir[0] * 0.4, p.1[1] + dir[1] * 0.4, p.1[2] + dir[2] * 0.4]);
    }
    // the main straight (the longest): the start line's gantry over it, two thirds along
    let (mut best, mut run) = ((0usize, 0usize), 0usize);
    for j in 0..n * 2 {
        if t.k[j % n].abs() < 1. / 900. {
            run += 1;
            if run > best.1 {
                best = (j + 1 - run, run);
            }
        } else {
            run = 0;
        }
    }
    let (g0, glen) = (best.0 % n, best.1.min(n));
    let gantry = (g0 + (glen as f32 * 0.62).round() as usize) % n;

    // trees: the map's forests filled (near the track; further off the ground's colour and the dark do), its single trees
    let mut spots: Vec<(f32, f32, u8)> = m.trees.chunks_exact(2).map(|q| (q[0], q[1], 1)).collect();
    for (cls, p) in &m.areas {
        if *cls != 1 {
            continue;
        }
        let (bx0, bx1, bz0, bz1) = bbox(p);
        let many = (4000f32).min((bx1 - bx0) * (bz1 - bz0) / 85.);
        let mut k = 0f32;
        while k < many {
            let x = bx0 + r.next() as f32 * (bx1 - bx0);
            let z = bz0 + r.next() as f32 * (bz1 - bz0);
            let d = w.away.at(x, z);
            if d > 26. && d < 420. && in_poly(p, x, z) {
                spots.push((x, z, if r.next() < 0.7 { 0 } else { 1 }));
            }
            k += 1.;
        }
    }
    if spots.len() > 14000 {
        spots.sort_by(|a, b| w.away.at(a.0, a.1).total_cmp(&w.away.at(b.0, b.1)));
        spots.truncate(14000);
    }
    for kind in 0..2u8 {
        for &(x, z, _) in spots.iter().filter(|s| s.2 == kind) {
            let s = 0.75 + r.next() as f32 * 0.7;
            let f = pool.lit(x, z, 2.2);
            let yaw = r.next() as f32 * 6.3;
            let ys = s * (0.85 + r.next() as f32 * 0.4);
            let (cr, cg) = (f * (0.8 + r.next() as f32 * 0.4), f * (0.8 + r.next() as f32 * 0.4));
            let y = ground(&w, x, z) - 0.2;
            w.trees[kind as usize].push(Tree { p: [x, y, z], yaw, s: [s, ys, s], _pad: 0., c: [cr, cg, f, 1.] });
        }
    }

    // the crowd: on the map's grandstands (their seats slope up away from the track), or a grandstand of ours along the
    // straight where the map has none by it
    let person = |r: &mut Rnd| {
        let (tt, b) = (r.next() as f32, 0.5 + r.next() as f32);
        let g = (0.1 + r.next() as f32 * 0.2) * b;
        [(0.12 + tt * 0.3) * b, g, (0.12 + (1. - tt) * 0.3) * b]
    };
    let stands: Vec<&(f32, Vec<f32>, u8)> = m.buildings.iter().filter(|b| b.2 == 1 && b.1.len() >= 2 && w.away.at(b.1[0], b.1[1]) < 160.).collect();
    for (h, p, _) in &stands {
        let (bx0, bx1, bz0, bz1) = bbox(p);
        let ds: Vec<f32> = p.chunks_exact(2).map(|q| w.away.at(q[0], q[1])).collect();
        let (dn, df) = (ds.iter().copied().fold(f32::INFINITY, f32::min), ds.iter().copied().fold(f32::NEG_INFINITY, f32::max));
        let ys: Vec<f32> = p.chunks_exact(2).map(|q| ground(&w, q[0], q[1])).collect();
        let base = ys.iter().copied().fold(f32::INFINITY, f32::min) - 0.3;
        let top = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max) + h;
        let many = (2500f32).min((bx1 - bx0) * (bz1 - bz0) / 1.6);
        let mut k = 0f32;
        while k < many {
            k += 1.;
            let x = bx0 + r.next() as f32 * (bx1 - bx0);
            let z = bz0 + r.next() as f32 * (bz1 - bz0);
            if !in_poly(p, x, z) {
                continue;
            }
            let y = base + 2. + (top - base - 2.) * ((w.away.at(x, z) - dn) / (df - dn).max(1.)).clamp(0., 1.) + 0.45;
            let c = person(&mut r);
            w.crowd.push(([x, y, z], c));
        }
    }
    let near_stand = stands.iter().any(|(_, p, _)| w.near.at(t, p[0], p[1], 200.).is_some_and(|q| (q.i + n - g0) % n < glen));
    let mut own_stand = false;
    if !near_stand && glen > 0 {
        own_stand = true;
        let room = |side: f32| {
            let mut m = 1e9f32;
            let mut j = 0.15f32;
            while j <= 0.85 + 1e-6 {
                let i = (g0 + (glen as f32 * j).round() as usize) % n;
                if let Some(q) = w.near.at(t, t.px[i] + t.nx[i] * side * 46., t.pz[i] + t.nz[i] * side * 46., 160.) {
                    if ((q.i as f32 - i as f32 + n as f32 * 1.5).rem_euclid(n as f32) - n as f32 / 2.).abs() > 30. {
                        m = m.min(q.d);
                    }
                }
                j += 0.1;
            }
            m
        };
        let sd = if room(1.) >= room(-1.) { 1f32 } else { -1. };
        let mut sm = vec![false; n];
        let mut j = (glen as f32 * 0.18).round() as usize;
        while (j as f32) < glen as f32 * 0.82 {
            sm[(g0 + j) % n] = true;
            j += 1;
        }
        let mut seat = Vec::new();
        for k in 0..12 {
            let (o0, y) = (24. + k as f32 * 1.7, 1. + k as f32 * 0.95);
            let o1 = o0 + 1.7;
            let (a, b) = if sd > 0. { (o1, o0) } else { (-o0, -o1) };
            ribbon(t, a, b, y, y, 8., Some(&sm[..]), None, mat::STAND, &mut mesh);
            ribbon(t, sd * o0, sd * o0, y - 0.95, y, 8., Some(&sm[..]), None, mat::STAND, &mut mesh);
            seat.push((o0 + 0.5, y));
        }
        ribbon(t, sd * 44.4, sd * 44.4, -1., 12.4, 8., Some(&sm[..]), None, mat::STAND, &mut mesh);
        let (a, b) = if sd > 0. { (46., 22.) } else { (-22., -46.) };
        ribbon(t, a, b, 17., 15.5, 8., Some(&sm[..]), None, mat::STAND, &mut mesh); // (its roof)
        ribbon(t, sd * 22.2, sd * 22.2, 15.2, 15.6, 8., Some(&sm[..]), None, if sd > 0. { mat::LED_A } else { mat::LED_B }, &mut mesh); // (a light strip along the roof's edge)
        for i in 0..n {
            if !sm[i] {
                continue;
            }
            for &(o, y) in &seat {
                for _ in 0..2 {
                    let off = sd * (o + r.next() as f32 * 0.9);
                    let along = (r.next() as f32 - 0.5) * STEP;
                    let p = [t.px[i] + t.nx[i] * off + t.tx[i] * along, t.py[i] + y + 0.45, t.pz[i] + t.nz[i] * off + t.tz[i] * along];
                    let c = person(&mut r);
                    w.crowd.push((p, c));
                }
            }
        }
    }

    // the gantry: two posts, a beam with the five red lights; the start line and the grid's boxes painted behind it
    let gi = gantry;
    let (gp, grot) = ([t.px[gi], t.py[gi], t.pz[gi]], yaw(t.tx[gi].atan2(t.tz[gi])));
    let at = |p: [f32; 3]| {
        let q = apply(grot, p);
        [gp[0] + q[0], gp[1] + q[1], gp[2] + q[2]]
    };
    for x in [-1f32, 1.] {
        boxed(0.7, 8., 0.7, at([x * (HALF + 1.4), 4., 0.]), grot, mat::POLE, &mut mesh);
    }
    boxed(HALF * 2. + 3.5, 1.6, 0.9, at([0., 7.4, 0.]), grot, mat::STAND, &mut mesh);
    plane(HALF * 2. + 3., 1.1, at([0., 7.4, -0.47]), mul3(grot, yaw(std::f32::consts::PI)), [2.; 3], mat::SIGN, &mut mesh);
    plane(HALF * 2. + 3., 1.1, at([0., 7.4, 0.47]), grot, [2.; 3], mat::SIGN, &mut mesh);
    let flat = mul3(grot, [[1., 0., 0.], [0., 0., -1.], [0., 1., 0.]]); // (rotateX(-π/2): lying on the road)
    plane(HALF * 2., 0.5, at([0., 0.06, 0.]), flat, [1.; 3], mat::WHITE, &mut mesh);
    for k in 0..10 {
        plane(2.4, 0.25, at([if k % 2 == 1 { 1. } else { -1. } * 2.6, 0.06, -8. - k as f32 * 8.]), flat, [1.; 3], mat::WHITE, &mut mesh);
    }
    for k in 0..5 {
        w.starts[k] = at([(k as f32 - 2.) * 1.3, 8.6, -0.5]);
    }

    // the catch fencing last
    let fence_from = mesh.i.len() as u32;
    mesh.piece(fence.v, &fence.i, false);
    w.fence = fence_from..mesh.i.len() as u32;

    // where the buildings stand (a 6 m grid of their footprints): a camera by the track mustn't film one
    for (_, p, _) in &m.buildings {
        let (bx0, bx1, bz0, bz1) = bbox(p);
        let big = (bx1 - bx0) * (bz1 - bz0) > 4000.;
        for x in (bx0 / 6.).floor() as i32..=(bx1 / 6.).floor() as i32 {
            for z in (bz0 / 6.).floor() as i32..=(bz1 / 6.).floor() as i32 {
                if !big || in_poly(p, x as f32 * 6. + 3., z as f32 * 6. + 3.) {
                    w.occ.insert((x, z));
                }
            }
        }
    }
    w.poles = poles.iter().map(|p| Pole { i: p.0, p: p.1 }).collect();
    w.said = format!(
        "{} buildings ({} grandstands), {} trees ({} pines), {} floodlights, {} barriers{}, {} people{}, {} triangles",
        houses,
        m.buildings.iter().filter(|b| b.2 == 1).count(),
        w.trees[0].len() + w.trees[1].len(),
        w.trees[0].len(),
        w.poles.len(),
        bars.len(),
        if own_walls { " + walls of our own" } else { "" },
        w.crowd.len(),
        if own_stand { " (in a grandstand of our own)" } else { "" },
        mesh.i.len() / 3
    );
    (w.verts, w.idx) = (mesh.v, mesh.i);
    tm.gantry = gantry;
    w
}

// the shortest turn taking unit vector a to unit vector b (as columns)
fn turn(a: [f32; 3], b: [f32; 3]) -> [[f32; 3]; 3] {
    let v = cross(a, b);
    let c = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if c < -0.9999 {
        return [[-1., 0., 0.], [0., 1., 0.], [0., 0., -1.]];
    }
    let k = 1. / (1. + c);
    // Rodrigues: I + [v]x + [v]x² k (rows), returned as columns
    let r = [
        [v[0] * v[0] * k + c, v[0] * v[1] * k - v[2], v[0] * v[2] * k + v[1]],
        [v[1] * v[0] * k + v[2], v[1] * v[1] * k + c, v[1] * v[2] * k - v[0]],
        [v[2] * v[0] * k - v[1], v[2] * v[1] * k + v[0], v[2] * v[2] * k + c],
    ];
    [[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]]]
}

// the buildings: walls and a roof for each footprint, as tall as mapped; a grandstand's roof sloping up away from the
// track (its seats). Each gets a seed for its lit windows (see the shader). How many were built.
fn buildings(list: &[(f32, Vec<f32>, u8)], w: &World, t: &Track, pool: &Pool, out: &mut Mesh) -> usize {
    let mut r = Rnd::new(17);
    let mut built = 0;
    const TONES: [[f32; 3]; 5] = [[0.42, 0.4, 0.37], [0.36, 0.33, 0.3], [0.3, 0.31, 0.33], [0.45, 0.36, 0.3], [0.25, 0.25, 0.26]];
    for (h, flat, kind) in list {
        let mut ring: Vec<[f32; 2]> = flat.chunks_exact(2).map(|q| [q[0], q[1]]).collect();
        if ring.len() > 3 && (ring[0][0] - ring[ring.len() - 1][0]).hypot(ring[0][1] - ring[ring.len() - 1][1]) < 0.5 {
            ring.pop();
        }
        if ring.len() < 3 {
            continue;
        }
        let area: f32 = (0..ring.len()).map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            a[0] * b[1] - b[0] * a[1]
        }).sum();
        if area < 0. {
            ring.reverse(); // (one way round, so "out" is always the same side)
        }
        let ys: Vec<f32> = ring.iter().map(|p| w.ground(t, p[0], p[1])).collect();
        let base = ys.iter().copied().fold(f32::INFINITY, f32::min) - 0.3;
        let top = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max) + h;
        let seat = *kind == 1;
        let ds: Vec<f32> = ring.iter().map(|p| w.away.at(p[0], p[1])).collect();
        let (near, far) = (ds.iter().copied().fold(f32::INFINITY, f32::min), ds.iter().copied().fold(f32::NEG_INFINITY, f32::max));
        let roof_y = |p: [f32; 2]| if seat { base + 2. + (top - base - 2.) * ((w.away.at(p[0], p[1]) - near) / (far - near).max(1.)).clamp(0., 1.) } else { top };
        let (cx, cz) = (ring.iter().map(|p| p[0]).sum::<f32>() / ring.len() as f32, ring.iter().map(|p| p[1]).sum::<f32>() / ring.len() as f32);
        let lit = 0.25 + pool.at(cx, cz).min(1.5) * 0.8;
        let tone = if seat { [0.16, 0.16, 0.18] } else { TONES[(r.next() * 5.).floor() as usize % 5] };
        let s = if seat { -1. } else { r.next() as f32 * 100. };
        let c = [tone[0] * lit, tone[1] * lit, tone[2] * lit];
        let (mut v, mut tris) = (Vec::new(), Vec::new());
        let mut put = |p: [f32; 3], n: [f32; 3], uv: [f32; 2]| {
            v.push(V { p, n, c, uv, m: mat::HOUSE, s });
            v.len() as u32 - 1
        };
        let mut along = 0f32;
        let mut wall_tris = Vec::new();
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let l = Some((b[0] - a[0]).hypot(b[1] - a[1])).filter(|l| *l > 0.).unwrap_or(1.);
            let (ox, oz) = ((b[1] - a[1]) / l, -(b[0] - a[0]) / l);
            let (t1, t2) = (roof_y(a), roof_y(b));
            let q0 = put([a[0], base, a[1]], [ox, 0., oz], [along, 0.]);
            let q1 = put([b[0], base, b[1]], [ox, 0., oz], [along + l, 0.]);
            let q2 = put([b[0], t2, b[1]], [ox, 0., oz], [along + l, t2 - base]);
            let q3 = put([a[0], t1, a[1]], [ox, 0., oz], [along, t1 - base]);
            wall_tris.push(([q0, q1, q2], [ox, 0., oz]));
            wall_tris.push(([q0, q2, q3], [ox, 0., oz]));
            along += l;
        }
        let b0 = v.len() as u32;
        for p in &ring {
            v.push(V { p: [p[0], roof_y(*p), p[1]], n: [0., 1., 0.], c, uv: [0., -1.], m: mat::HOUSE, s });
        }
        let wound = |q: [u32; 3], want: [f32; 3], tris: &mut Vec<u32>, v: &[V]| {
            let (a, b, c) = (v[q[0] as usize].p, v[q[1] as usize].p, v[q[2] as usize].p);
            let f = cross(sub(b, a), sub(c, a));
            if f[0] * want[0] + f[1] * want[1] + f[2] * want[2] < 0. {
                tris.extend([q[0], q[2], q[1]]);
            } else {
                tris.extend(q);
            }
        };
        for (q, want) in wall_tris {
            wound(q, want, &mut tris, &v);
        }
        for [i, j, k] in triangulate(&ring) {
            wound([b0 + i as u32, b0 + j as u32, b0 + k as u32], [0., 1., 0.], &mut tris, &v);
        }
        out.piece(v, &tris, false);
        built += 1;
    }
    built
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ears_cut_a_footprint_into_its_area() {
        let l = [[0., 0.], [10., 0.], [10., 10.], [5., 4.], [0., 10.]]; // (an arrowhead: one corner turned in)
        let tris = triangulate(&l);
        assert_eq!(tris.len(), 3);
        let area: f32 = tris.iter().map(|t| {
            let (a, b, c) = (l[t[0]], l[t[1]], l[t[2]]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])) / 2.
        }).sum();
        assert!((area - 70.).abs() < 1e-3, "{area}");
    }

    #[test]
    fn a_tree_stands_up() {
        let [pine, leafy] = tree_shapes();
        assert_eq!(pine.len() % 3, 0);
        assert!(pine.iter().all(|v| v.p[1] > -0.01 && v.p[1] < 15.));
        assert!(leafy.iter().map(|v| v.p[1]).fold(0f32, f32::max) > 7.);
        // (its needles' normals point out and mostly up)
        let up = pine.iter().filter(|v| v.c[1] > 0.07 && v.n[1] > 0.).count();
        assert!(up > pine.len() / 3);
    }

    #[test]
    fn monza_is_built_round_its_track() {
        let j: serde_json::Value = serde_json::from_slice(super::super::TRACKS).unwrap();
        let tr = &j["tracks"]["monza"];
        let pts: Vec<f64> = tr["pts"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let mut t = super::super::track::sample(&pts, tr["len"].as_f64().unwrap());
        let m = Map::parse(super::super::map("monza").unwrap());
        let w = build("monza", &mut t, &m);
        assert!(w.verts.len() > 50000 && w.idx.len() % 3 == 0);
        assert!(w.idx.iter().all(|&i| (i as usize) < w.verts.len()));
        assert!(w.trees[0].len() + w.trees[1].len() > 100, "{}", w.said);
        assert!(w.crowd.len() > 100, "{}", w.said);
        assert!(!w.poles.is_empty() && w.gantry_ok(&t));
        // (the ground meets the road: just under it by the track)
        let i = t.n / 3;
        let g = w.ground(&t, t.px[i] + t.nx[i] * 10., t.pz[i] + t.nz[i] * 10.);
        assert!((g - t.py[i]).abs() < 3., "ground {g} by a road at {}", t.py[i]);
    }
}

impl World {
    #[cfg(test)]
    fn gantry_ok(&self, t: &Track) -> bool {
        t.k[t.gantry].abs() < 1. / 900.
    }
}
