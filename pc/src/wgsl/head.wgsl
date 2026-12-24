// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What every shader here starts with: the frame's numbers (as the app's backdrop has them: bres its size, time its
// clock, bass / kick the beat, c0 the page's colour, c1 and c2 the mood's accents, f the mood's zoom, swirl, speed and
// glow, oct the noise's detail, qf the quality's extra layers, since the clock since this background came), the two pictures a pass reads, and the noise.

struct G {
  res: vec2f, bres: vec2f,
  c0: vec4f, c1: vec4f, c2: vec4f, f: vec4f, ink: vec4f,
  time: f32, kick: f32, bass: f32, mid: f32,
  high: f32, dither: f32, oct: f32, qf: f32,
  light: f32, calm: f32, grain: f32, gy: f32,
  ppp: f32, gt: f32, drift: f32, pic: f32,
  vstep: f32, vgo: f32, since: f32, side: f32,
  win: f32, p0: f32, p1: f32, p2: f32,
};
@group(0) @binding(0) var<uniform> g: G;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var ta: texture_2d<f32>;
@group(0) @binding(3) var tb: texture_2d<f32>;

struct VO { @builtin(position) pos: vec4f, @location(0) uv: vec2f };

@vertex fn vs_full(@builtin(vertex_index) i: u32) -> VO {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  var o: VO;
  o.pos = vec4f(p * 2. - 1., 0., 1.);
  o.uv = vec2f(p.x, 1. - p.y);
  return o;
}

// (a scene drawn in characters: each cell's numbers worked out once, in a pass of its own (fs_cells, a small picture
// five texels a cell: gfx.rs), and read by every pixel of the cell — each number's very bits, a byte a colour)
fn nf_put(x: f32) -> vec4f { return unpack4x8unorm(bitcast<u32>(x)); }
fn nf_get(cell: vec2f, k: i32) -> f32 { return bitcast<f32>(pack4x8unorm(textureLoad(tb, vec2i(cell) * vec2i(5, 1) + vec2i(k, 0), 0))); }
// (GLSL's mod: what's left of a over b, never below 0 for a b above it)
fn fmod(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn h(p: vec2f) -> f32 { return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453); }
// (the noise's own corners, from whole numbers alone: a corner must be the very same number from each of the four cells
// that share it. The sine above isn't, to its last bit, once a shader compiler has rearranged the sum inside it — and
// then every cell's edge shows, the smoke turned to crumpled foil)
fn hl(i: vec2f) -> f32 {
  let q = vec2u(vec2i(i));
  var x = (q.x * 1597334677u) ^ (q.y * 3812015801u);
  x = (x ^ (x >> 16u)) * 2246822519u;
  x = (x ^ (x >> 13u)) * 3266489917u;
  x = x ^ (x >> 16u);
  return f32(x >> 8u) * (1. / 16777216.);
}
// (hl at its four corners, the same numbers bit for bit: what they share worked out once — 10 whole-number
// multiplications for 16, the slowest thing a graphics chip does here)
fn n(p: vec2f) -> f32 {
  let i = floor(p);
  var f = fract(p);
  f = f * f * (3. - 2. * f);
  let q = vec2u(vec2i(i));
  let a = q.x * 1597334677u;
  let b = q.y * 3812015801u;
  var x = vec4u(a, a + 1597334677u, a, a + 1597334677u) ^ vec4u(b, b, b + 3812015801u, b + 3812015801u);
  x = (x ^ (x >> vec4u(16u))) * 2246822519u;
  x = (x ^ (x >> vec4u(13u))) * 3266489917u;
  x = x ^ (x >> vec4u(16u));
  let v = vec4f(x >> vec4u(8u)) * (1. / 16777216.);
  return mix(mix(v.x, v.y, f.x), mix(v.z, v.w, f.x), f.y);
}
fn fbm(p0: vec2f) -> f32 {
  var v = 0.;
  var a = .5;
  var p = p0;
  let m = mat2x2f(1.6, 1.2, -1.2, 1.6);
  for (var i = 0; i < 7; i++) {
    if (f32(i) >= g.oct) { break; }
    v += a * n(p);
    p = m * p;
    a *= .5;
  }
  return v;
}
// (a finer noise for the scenes that need much of it: its numbers read from a tile — gfx.rs's grain —, four corners at one
// look, a slope in each, so it has no squares in it. Its value, about -.6 to .6, and which way and how steeply it rises)
fn gnoise(p: vec2f) -> vec3f {
  let i = floor(p);
  let f = p - i;
  let u = f * f * f * (f * (f * 6. - 15.) + 10.);
  let du = 30. * f * f * (f * (f - 2.) + 1.);
  let n = textureGather(0, ta, smp, (i - 512. * floor(i / 512.) + 1.) / 513.); // (above left, above right, right, here)
  let x = n * 2. - 1.;
  let y = fract(n * 157.5986) * 2. - 1.; // (one number, 256 slopes)
  let a = vec2f(x.w, y.w);
  let r = vec2f(x.z, y.z);
  let l = vec2f(x.x, y.x);
  let d = vec2f(x.y, y.y);
  let va = dot(a, f);
  let vr = dot(r, f - vec2f(1., 0.)) - va;
  let vl = dot(l, f - vec2f(0., 1.)) - va;
  let k = dot(d, f - 1.) - va - vr - vl;
  return vec3f(va + u.x * vr + u.y * vl + u.x * u.y * k, a + u.x * (r - a) + u.y * (l - a) + u.x * u.y * (a - r - l + d) + du * (u.yx * k + vec2f(vr, vl)));
}
