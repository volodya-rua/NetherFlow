// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Backgrounds of water, each from its "//# Name" line to the next (gfx.rs).

//# Liquid
// Liquid: a body of clear water thrown through black space, crossing the window, rolling about its own axis and rushing
// along all the time; its path bends into a twisting S, closes into a ring round the middle, and opens again (20 s each).
// Made: the nearest point of a moving curve gives each pixel a place along and across the stream; the outline there is
// the round body, its torn edge, and arms that shoot out and fall back, melted together; the inside is a glass tube's
// front and back, hundreds of fine streaks wound round it; loose droplets leave the edge, arc and fall.
const VIG = false;
const LOOP = 60.;
// (smooth noise round 0, about -1…1, whole again every 256 cells, so a place that runs for hours can be wrapped)
fn gr(i: vec2i, f: vec2f) -> f32 {
  var x = (u32(i.x & 255) * 1597334677u) ^ (u32(i.y & 255) * 3812015801u);
  x = (x ^ (x >> 15u)) * 2246822519u;
  x = x ^ (x >> 13u);
  let a = vec2f(f32(x & 1023u), f32((x >> 10u) & 1023u)) / 511.5 - 1.;
  return dot(a, f);
}
fn gn(p: vec2f) -> f32 {
  let b = floor(p);
  let f = p - b;
  let i = vec2i(b);
  let w = f * f * f * (f * (f * 6. - 15.) + 10.);
  return 1.5 * mix(mix(gr(i, f), gr(i + vec2i(1, 0), f - vec2f(1., 0.)), w.x),
    mix(gr(i + vec2i(0, 1), f - vec2f(0., 1.)), gr(i + vec2i(1, 1), f - 1.), w.x), w.y);
}
fn run(v: f32) -> f32 { return fract(g.time * v / 256.) * 256.; }
// (a bright line where the noise crosses 0, k its sharpness, c how many of its cells a pixel holds: never thinner than one)
fn line(x: f32, k: f32, c: f32) -> f32 {
  let q = clamp(.9 / c, .5, k);
  return pow(ridge(x), q) * (.25 + .75 * q / k) * (1. - smoothstep(.45, 1., c));
}
fn ridge(x: f32) -> f32 { return 1. - min(abs(x), 1.); }
fn smin(a: f32, b: f32, k: f32) -> f32 {
  let q = max(k - abs(a - b), 0.) / k;
  return min(a, b) - q * q * k * .25;
}
// (how much of each shape there is now: the stream, the S, the ring)
fn shape() -> vec3f {
  let c = fract((g.time - 40.) / LOOP) * 3.;
  let k = floor(c);
  let w = smoothstep(.42, 1., c - k);
  var v = vec3f(1. - w, w, 0.);
  if (k == 1.) { v = vec3f(0., 1. - w, w); }
  if (k == 2.) { v = vec3f(w, 0., 1. - w); }
  return v;
}
// (the path: u from -1 to 1, off the window's one side to the other, along its longer side; up: 1 in a tall window)
struct Way { w: vec3f, half: f32, rot: vec2f, up: f32, R: f32, T: f32 };
fn path(u: f32, k: Way) -> vec2f {
  let T = k.T;
  var l = vec2f(0.);
  if (k.w.x > 0.) { l += k.w.x * vec2f(u * k.half, -.19 * cos(3.1416 * (u - .2)) + .04 * sin(5.5 * u - T * .8) + .02 * sin(T * .5)); }
  if (k.w.y > 0.) {
    // (two round bends, then straight on and off the window)
    let a = mix(.27, .13, k.up);
    let o = u * (3.1416 + k.half / a);
    let e = max(abs(o) - 3.1416, 0.);
    let q = min(abs(o), 3.1416);
    let b = vec2f(-a * sin(q) + a * e, -.165 * (1. - cos(q)) + .05 * (1. - cos(e * .8))) * sign(o);
    let th = 4.6 * u + .3 * sin(T * .31);
    l += k.w.y * (mix(b, vec2f(u * k.half - .05 * sin(2. * th), .25 * sin(th)), k.up) + vec2f(.03 * sin(T * .37), .015 * sin(T * .6 + u * 5.)));
  }
  l = vec2f(l.x * k.rot.x - l.y * k.rot.y, l.x * k.rot.y + l.y * k.rot.x);
  if (k.w.z > 0.) {
    let an = 3.1416 * 1.33 * u + .4 + .5 * sin(T * .13);
    let r = k.R * (1.03 - .12 * u - .3 * smoothstep(.6, 1.05, u) + .03 * sin(2. * an + T * .5));
    l += vec2f(sin(an), -cos(an)) * r * k.w.z;
  }
  return l;
}
// (the ring's two ends run out to nothing)
fn tip(u: f32, k: Way) -> f32 { return mix(1., sqrt(smoothstep(0., .6, 1. - abs(u))), smoothstep(0., .3, k.w.z)); }
// (the water's half width at u)
fn girth(u: f32, k: Way) -> f32 {
  let roll = u * 4.2 - k.T * .55;
  let w = .1 * (.88 + .34 * cos(roll) + .16 * sin(u * 8. - k.T * 1.1)) * (1. + .16 * g.bass);
  return w * tip(u, k);
}
// (one glass ball, q from its middle in its own radius, e a pixel there: its light)
fn ball(q: vec2f, e: f32) -> f32 {
  let l = length(q);
  let m = 1. - smoothstep(1. - e, 1. + e, l);
  let rim = smoothstep(.55, .95, l) * (.55 + .45 * dot(q, vec2f(-.5, .8)));
  let glint = 1. - smoothstep(.16, .22 + e, length(q - vec2f(-.36, .42)));
  let low = smoothstep(.35, .75, l) * smoothstep(.25, .9, dot(q, vec2f(.55, -.75)));
  return m * (rim * .8 + glint * 1.2 + low * .7 + .05 + .6 * smoothstep(.4, 1., e));
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p = uv / g.f.x;
  let px = 1. / g.bres.y;
  let A = g.bres.x * px;
  let T = g.time - 40.;
  var k: Way;
  k.w = shape();
  let ro = 1.5708 * smoothstep(1.2, .8, A);
  k.rot = vec2f(cos(ro), -sin(ro));
  k.half = 1.22 * .5 * (A * cos(ro) + sin(ro));
  k.up = ro / 1.5708;
  k.R = min(.335, .5 * A - .1);
  k.T = T;
  // the nearest place on the path: looked for, then made exact
  var bu = 0.;
  var bd = 9.;
  var bc = vec2f(0.);
  var bs = 0.;
  var len = 0.;
  var mid = 0.;
  var last = path(-1., k);
  for (var i = 0; i <= 32; i++) {
    let u = f32(i) / 16. - 1.;
    let c = path(u, k);
    len += length(c - last);
    last = c;
    if (i == 16) { mid = len; }
    let d = length(p - c) - girth(u, k) * .8;
    if (d < bd) { bd = d; bu = u; bc = c; bs = len; }
  }
  if (bd > .25) { return g.c0.rgb; }
  let u0 = bu;
  var c = vec2f(0.);
  var d1 = vec2f(0.);
  var d2 = vec2f(0.);
  for (var i = 0; i < 2; i++) {
    let E = .004;
    c = path(bu, k);
    let a = path(bu - E, k);
    let b = path(bu + E, k);
    d1 = (b - a) / (2. * E);
    d2 = (a + b - 2. * c) / (E * E);
    let q = p - c;
    let v = clamp(bu + clamp(dot(q, d1) / max(dot(d1, d1) - dot(q, d2), .25 * dot(d1, d1)), -.05, .05), -1., 1.) - bu;
    c += v * (d1 + .5 * v * d2);
    d1 += v * d2;
    bu += v;
  }
  let sp = length(d1);
  let tg = d1 / sp;
  let nr = vec2f(-tg.y, tg.x);
  let d = dot(p - c, nr);
  let u = bu;
  let bend = clamp(1. - d * dot(d2, nr) / (sp * sp), .25, 2.5); // (the way along is longer outside a bend)
  let end = abs(dot(p - c, tg)); // (past the curve's end)
  let s = bs - mid + length(c - bc) * sign(u - u0); // (how far along the water, from its middle)
  let w = girth(u, k);
  let side = select(-1., 1., d > 0.);
  let y = d * side;
  // the outline: the body, its edge swelling and torn in places (the upper side more), and arms
  // (its noises: how wild it is here, 0.12 calm to 1 splashing; swells, tongues, curls, and crumbs)
  var P = array<vec2f, 6>(vec2f(s * 2.1 - run(.5), side * 7. + 100.), vec2f(s * 2.6 - run(.7), side * 7. + 30.), vec2f(s * 4.6 - run(1.5), side * 13. + y * 2.),
    vec2f(s * 7. - run(2.2), side * 3. + y * 4.), vec2f(s * 17. - run(5.2), side * 5. + y * 12.), vec2f(s * 40. - run(12.), side * 9. + y * 34.));
  var N = array<f32, 6>();
  for (var i = 0; i < select(5, 6, g.qf > .5); i++) { N[i] = gn(P[i]); }
  let wild = mix(.12, 1., smoothstep(-.3, .3, N[0] + .06 * side));
  let up = max(N[2] + .1, 0.);
  let e1 = N[3];
  let tp = tip(u, k);
  var f = y - w - tp * (.026 * N[1] + (.22 * up * up * wild + .034 * e1 + .045 * N[4] * abs(N[4]) + .009 * N[5]) * wild);
  // (the arms: one a cell, two sizes; each shoots out, leans back with the flow, thins, and falls in again)
  for (var j = 0; j < 2; j++) {
    let fj = f32(j);
    let cn = mix(13., 29., fj);
    let x = s * cn - run(mix(3., 7.6, fj));
    let x0 = floor(x);
    for (var i = -1; i <= 1; i++) {
      let ci = x0 + f32(i);
      let id = vec2f(fmod(ci, 256.), side * 11. + fj * 37. + 60.);
      let r = hl(id);
      let cl = T / (1.3 + 1.2 * r) + r * 7.;
      let gen = fmod(floor(cl), 512.);
      let ph = fract(cl);
      let r2 = hl(id + vec2f(gen * 3., 300.));
      let r3 = hl(id + vec2f(gen * 5., 700.));
      let hh = mix(.2, .09, fj) * (r2 * r2 * .8 + .2 * r2 + .05) * 4. * ph * (1. - ph) * wild * wild * (.85 + 1.3 * up) * tp * (1. + .6 * g.bass);
      let yy = y - w * .95;
      let q = clamp(yy / max(hh, .002), 0., 1.);
      let xx = (x - ci - .5 - (r3 - .5) * .6) / cn * bend + (r3 - .35) * hh * q * q * 2.6 + .004 * sin(q * 6. + r * 20.);
      // (it thins to a string of beads, and lets go of its tip)
      let th = mix(.0085, .0045, fj) * (1.35 - 1.1 * q * smoothstep(.2, .7, ph) + .12 / (q + .1) + .22 * q * q * sin(yy * 330. + r * 9.));
      var a = max(abs(xx) - th, yy - hh);
      a = min(a, length(vec2f(xx, (yy - hh) * .85)) - mix(.011, .0055, fj) * (.5 + r2) * smoothstep(0., .02, hh));
      f = smin(f, a, .02);
    }
  }
  if (end > .004) { f = max(f, end); }
  let ink = g.ink.rgb;
  let hot = mix(g.c1.rgb, ink, .65);
  var col = g.c0.rgb;
  let m = 1. - smoothstep(-px, px, f);
  if (m > 0.) {
    let dep = max(-f, 0.);
    let v = clamp(d / (w * 1.06), -.995, .995);
    let fi = asin(v);
    let calm = smoothstep(0., .022, dep) * (1. - .55 * smoothstep(w * .98, w * 1.15, y));
    let fine = 1.35 * px / (w * sqrt(1. - v * v));
    var lit = vec3f(0.);
    var grit = 0.;
    // the tube's front and back, each wound the other way, rolling. (Seven noises each, one after another in one loop,
    // so the shader holds the noise once: V 0 and 1 wind the streaks, 2 and 3 are the folds, 4 to 6 the streaks' sizes)
    var V = array<f32, 7>();
    var a = 0.;
    for (var i = 0; i < select(7, 14, g.qf > .5); i++) {
      let j = i % 7;
      let fb = f32(i / 7);
      if (j == 0) { a = select(fi, 3.1416 - fi, fb > .5) + s * 2.4; }
      var P = vec2f(s * 2.1 - run(.9), a * .9 + fb * 40. + run(.4));
      switch j {
        case 1: { P = vec2f(s * 6. - run(2.6), a * 2.6 + run(1.1)); }
        case 2: { P = vec2f(s * 2.2 - run(1.3), a * 1.5 + run(.75)); }
        case 3: { P = vec2f(s * 4.5 - run(3.2), a * 4.6 + run(2.3)); }
        case 4: { P = vec2f(s * 6. - run(5.2), a * 9. + run(4.5)); }
        case 5: { P = vec2f(s * 9. - run(7.4), a * 16. + V[4] * .9 + run(8.)); }
        case 6: { P = vec2f(s * 14. - run(13.6), a * 28. + V[5] + run(14.)); }
        default: {}
      }
      V[j] = gn(P);
      if (j == 0) { a += .6 * V[0]; }
      if (j == 1) { a += .17 * V[1]; }
      if (j < 6) { continue; }
      // the folds: where the light lies, the creases between them, the sheen
      let fold = smoothstep(-.05, .7, V[2] + .6 * V[3]);
      let crease = pow(ridge(V[2] * 2. + V[3] * .8), 10.);
      let sheen = smoothstep(.3, .36, V[3] + .25 * V[2]) * (1. - smoothstep(.4, .75, V[3]));
      let l1 = line(V[4] * 1.6, 12., 9. * fine);
      let l2 = line(V[5] * 1.5, 6., 16. * fine);
      let l3 = line(V[6] * 1.4, 4., 28. * fine);
      let dim = mix(1., .38, fb);
      if (fb < .5) { grit = l3; }
      lit += dim * (g.c2.rgb * (.04 + .3 * fold) + g.c1.rgb * (fold * (.03 + .8 * l3 + .5 * l2) + .1 * l3 + .06 * l2 + .16 * crease + sheen * (.05 + .5 * l3 + .3 * l2)));
      lit += dim * hot * (l1 * (.07 + .9 * fold) + l2 * fold * fold * 1.1 + crease * (l3 + l2) + sheen * l2 * .5);
    }
    lit *= calm * (.6 + .75 * grit);
    // foam where it's wild, the rims (bright where they face the light), the line the edge bends inside it
    let ed = exp(-dep / (.006 + .03 * wild)) * wild;
    let fo = gn(vec2f(s * 24. - run(17.), d * 75. + e1 * 2.)) + .6 * N[5];
    let face = smoothstep(-.45, .5, N[4] + .25 * dot(nr * side, vec2f(-.4, .9)));
    lit += hot * (pow(ridge(fo * 1.5), 6.) * .8 + smoothstep(.45, .7, fo) * .35) * ed;
    lit += mix(g.c1.rgb * .5, ink, face) * (1. - smoothstep(px * mix(.3, 1.2, face), px * mix(1.3, 2.4, face), dep)) * (.3 + .7 * face);
    lit += hot * (.12 + .6 * (1. - face)) * exp(-(dep - .006) * (dep - .006) / 2.6e-6) * .7;
    col = mix(col, g.c0.rgb * .6 + lit, m);
  }
  // loose droplets: they leave the edge, arc and fall back
  var dr = 0.;
  for (var j = 0; j < 6; j++) {
    let fj = f32(j);
    let cn = 9. + fj * 5.;
    let x = s * cn - run((9. + fj * 5.) * (.2 + .03 * fj));
    let id = vec2f(fmod(floor(x), 256.), side * 3. + fj * 13. + 200.);
    let r = hl(id);
    let cl = T / (1.7 + 1.6 * r) + r * 5.;
    let gen = fmod(floor(cl), 512.);
    let ph = fract(cl);
    let r2 = hl(id + vec2f(gen * 3., 900.));
    let r3 = hl(id + vec2f(gen * 7., 1300.));
    let hh = w * .7 + (.05 + .15 * r2 * r2) * 4. * ph * (1. - ph) * (1. + .5 * g.bass);
    var rad = (.0016 + .012 * r3 * r3 * r3) * (1. - .05 * fj) * smoothstep(.2, .8, wild + r2 * .4) + 1e-5;
    rad = min(rad, .19 / cn * min(bend, 1.));
    let q = vec2f((fract(x) - .25 - .5 * r3) / cn * bend, y - hh);
    let wob = .22 * sin(T * 9. * (1. - r3 * .6) + r * 6.);
    let o = q / rad * vec2f(1. + wob, 1. - wob);
    let bq = (tg * o.x + nr * o.y * side);
    dr += ball(bq, px / rad) * step(end, .004) * smoothstep(.0, .012, f + rad);
  }
  col += hot * dr;
  return col;
}

//# Tide
// Tide (the user's "navy tide", from their own picture, 13 Dec; brought back on 19 Dec at their word — "i liked the before
// animations just make that one better"): a white-blue glow top right, a royal-blue band sweeping from the top left
// down to the right, a navy-black band through the middle, a white glow in the bottom-left corner. The picture: a
// 16 x 11 grid. Moving: the bands roll like a slow wave (three waves running along them, the whole tide leaning in and
// out), the water flowing inside them with a finer current over it, a second tide behind rising faintly through the
// dark band, the bands' faces catching the light as satin does, soft pools of brighter water drifting in the lit bands,
// the two glows ebbing and flowing in turn. No grain (the tail's dither keeps the gradients smooth).
const VIG = false;
const W = 16;
const H = 11;
const K = .75;
const L = .22;
const PIC = array<u32, 176>(
  0x53d77333u, 0x0e143ae1u, 0x0ccd07aeu, 0x233307aeu, 0x3ae10ccdu, 0x56662e14u, 0x65c22e14u, 0x751e30a4u, 0x86663852u, 0x928f451eu, 0x9851547bu, 0x9ccc68f5u, 0xa28f7ae1u, 0xa7ad9999u, 0xa8f5bae1u, 0xac28d47au,
  0x05c37d70u, 0x00a4199au, 0x05c31eb8u, 0x100011ebu, 0x1eb80000u, 0x2d700000u, 0x399907aeu, 0x4ae11eb8u, 0x5ae12b85u, 0x63332b85u, 0x68f52b85u, 0x71eb30a4u, 0x7e143ae1u, 0x8b854a3du, 0x95c263d7u, 0x9ccc7d70u,
  0x00000000u, 0x00000000u, 0x03338f5cu, 0x0852147bu, 0x10000000u, 0x1a3d0000u, 0x20000000u, 0x25c20000u, 0x2ae10000u, 0x35c207aeu, 0x40a40ccdu, 0x4d701c29u, 0x50001c29u, 0x59992e14u, 0x628f30a4u, 0x6eb83333u,
  0x00a44000u, 0x00000000u, 0x01484a3du, 0x03336147u, 0x08523d70u, 0x0b852148u, 0x0eb8051fu, 0x128f051fu, 0x16660000u, 0x1e140000u, 0x270a0000u, 0x29990000u, 0x270a0000u, 0x20a40000u, 0x1ae10f5cu, 0x247b2148u,
  0x00000000u, 0x00a411ebu, 0x00a411ebu, 0x03d7828fu, 0x051f35c2u, 0x070a30a4u, 0x085207aeu, 0x099a2b85u, 0x0ae12b85u, 0x10a4147bu, 0x16660000u, 0x16660000u, 0x0eb80000u, 0x08f62148u, 0x028f199au, 0x0148199au,
  0x00a411ebu, 0x03d75999u, 0x047b3852u, 0x070a2e14u, 0x099a0000u, 0x0b85051fu, 0x0ae10ccdu, 0x0852051fu, 0x07ae2148u, 0x0a3d451eu, 0x099a170au, 0x0ae12148u, 0x051f35c2u, 0x0333851eu, 0x00000000u, 0x00a43852u,
  0x35c223d7u, 0x085207aeu, 0x08f60a3du, 0x10a40ccdu, 0x18f60000u, 0x1e140000u, 0x1eb80000u, 0x18520000u, 0x0e140000u, 0x06660ccdu, 0x051f35c2u, 0x03d75999u, 0x014811ebu, 0x00000000u, 0x00000000u, 0x00000000u,
  0x97ad570au, 0x570a2e14u, 0x2e140a3du, 0x2999028fu, 0x30000000u, 0x33d7028fu, 0x33330000u, 0x30000000u, 0x23330000u, 0x128f0000u, 0x08f60000u, 0x05c31c29u, 0x01ec1eb8u, 0x00000000u, 0x00000000u, 0x00000000u,
  0xaffff5c2u, 0xa47a8a3du, 0x81eb35c2u, 0x69992b85u, 0x61eb2b85u, 0x5f5c3333u, 0x5b8535c2u, 0x50002e14u, 0x3eb811ebu, 0x2e140000u, 0x1d710000u, 0x10000000u, 0x070a0f5cu, 0x00a411ebu, 0x00000000u, 0x00000000u,
  0xd147ffffu, 0xb0a3ffffu, 0xac28bfffu, 0xa28f7333u, 0x947a4cccu, 0x88513d70u, 0x7f5c3ae1u, 0x78513ae1u, 0x71473852u, 0x5f5c35c2u, 0x3e140f5cu, 0x29990000u, 0x170a0000u, 0x05c30f5cu, 0x00a40a3du, 0x00000000u,
  0xdb84ffffu, 0xd7adffffu, 0xbc28ffffu, 0xaeb8ee14u, 0xaccca8f5u, 0xa7ad7851u, 0xa28f6147u, 0x9d70547bu, 0x98f5547bu, 0x8f5c4cccu, 0x79993852u, 0x5f5c35c2u, 0x43d72666u, 0x2ae12b85u, 0x1b85428fu, 0x1c2947aeu);
fn px(i: i32, j: i32) -> vec2f {
  let c = PIC[clamp(j, 0, H - 1) * W + clamp(i, 0, W - 1)];
  return vec2f(f32(c >> 16u), f32(c & 65535u)) / 65535.;
}
fn cw(f: f32) -> vec4f { return vec4f(f * (-.5 + f * (1. - .5 * f)), 1. + f * f * (-2.5 + 1.5 * f), f * (.5 + f * (2. - 1.5 * f)), f * f * (-.5 + .5 * f)); }
// (the picture at p: 0 to 1 across, 0 to 1 down; past an edge, mirrored)
fn pic(p: vec2f) -> vec2f {
  let q = (1. - abs(1. - abs(p))) * vec2f(f32(W - 1), f32(H - 1));
  let b = floor(q);
  let wx = cw(q.x - b.x);
  let wy = cw(q.y - b.y);
  let i = i32(b.x) - 1;
  let j = i32(b.y) - 1;
  var c = vec2f(0.);
  for (var y = 0; y < 4; y++) {
    c += (px(i, j + y) * wx.x + px(i + 1, j + y) * wx.y + px(i + 2, j + y) * wx.z + px(i + 3, j + y) * wx.w) * wy[y];
  }
  return c;
}
// (the mood's ramp: the ground, a deep shade of the colour, the colour, the ink)
fn tone(v: f32, h: f32) -> vec3f {
  let acc = mix(g.c1.rgb, g.c2.rgb, clamp(h, 0., 1.));
  let a2 = acc * acc; // (its deep shade: as saturated, no brighter than L)
  var c = mix(g.c0.rgb, a2 * min(K, L / max(dot(a2, vec3f(.2126, .7152, .0722)), .001)), clamp(v / .35, 0., 1.));
  c = mix(c, acc, clamp((v - .35) / .35, 0., 1.));
  return mix(c, g.ink.rgb, clamp((v - .7) / .3, 0., 1.));
}
// (the window as the picture covers it: from its middle, its height 1, y up; A its width over height)
fn cover(uv: vec2f, A: f32) -> vec2f { return uv / g.f.x * min(1., A * g.bres.y / g.bres.x); }
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let A = 563. / 364.;
  let P = cover(uv, A);
  let m = g.time - 40.;
  let go = min(m * .5, 1.); // (the flow coming in over the first two seconds)
  let al = dot(P, vec2f(.912, -.41)); // (along the bands, falling to the right)
  let ac = vec2f(.41, .912); // (across them)
  // (gentler toward the frame's edges, where the glows lie)
  let e = mix(.35, 1., smoothstep(0., .3, .5 - max(abs(P.x) - .5 * A + .5, abs(P.y))));
  // the tide: three waves running along the bands, each from its rest (0 s: the picture), the whole of it leaning in
  // and out
  let d = .06 * (sin(al * 3.2 - m * 1.3) - sin(al * 3.2)) + .032 * (sin(al * 5.3 + m * .9 + 1.) - sin(al * 5.3 + 1.))
    + .016 * (sin(al * 8.4 - m * 2.1 + 2.) - sin(al * 8.4 + 2.)) + .035 * sin(m * .5) * (1. - .3 * abs(al));
  // the water flowing inside the bands, as smoke flows; a finer current over it
  let fl = vec2f(fbm(P * 1.7 + vec2f(m * .16, -m * .06)), fbm(P * 1.7 + vec2f(7.3 - m * .09, 2.1 + m * .13))) - .5;
  let ff = vec2f(fbm(P * 4.1 + fl * 1.5 + vec2f(-m * .21, m * .11)), fbm(P * 4.1 + fl * 1.5 + vec2f(3.7 + m * .17, 9.2 - m * .08))) - .5;
  let Q = P + (ac * d + (fl * .12 + ff * .025) * go) * e;
  let at = vec2f(Q.x / A + .5, .5 - Q.y);
  var vh = pic(at);
  // (its slope, across and up: which way the water's face is turned)
  let k = .012;
  let sl = vec2f(pic(at + vec2f(k / A, 0.)).x, pic(at - vec2f(0., k)).x) - vh.x;
  // a second tide behind, slower and further off, its light rising faintly through the dark band
  let B = P * 1.18 + vec2f(.05, -.02) + (ac * .05 * (sin(al * 2.4 - m * .8) - sin(al * 2.4)) + fl * .1 * go) * e;
  let back = pic(vec2f(B.x / A + .5, .5 - B.y)).x;
  vh.x += (1. - smoothstep(.06, .34, vh.x)) * back * .3 * (.8 + .2 * sin(m * .4));
  // the two glows ebbing and flowing in turn; the beat swelling the light
  let s = clamp(dot(P, vec2f(.9, .75)) * 1.6, -1., 1.); // (1 toward the glow top right, -1 toward the one bottom left)
  vh.x += (.1 * sin(m * .7) * s + g.bass * .12 + g.kick * .05) * smoothstep(.45, .85, vh.x);
  var col = tone(vh.x, vh.y);
  // the satin: a band's face turned toward the light top right catches it, its back falls into shade
  let face = clamp(-dot(sl / k, vec2f(.62, .78)) * .35, -1., 1.);
  let band = smoothstep(.12, .45, vh.x) * (1. - smoothstep(.8, .97, vh.x));
  col = mix(col, tone(min(vh.x + .2, 1.), vh.y), max(face, 0.) * band * .45);
  col *= 1. - max(-face, 0.) * band * .22;
  // the light inside the water: soft pools of brighter water drifting with the flow, in the lit bands only (never
  // lines)
  let pool = smoothstep(.5, .78, fbm(Q * 2.2 + ff * 1.6 + vec2f(m * .06, -m * .04)));
  let lit = smoothstep(.3, .62, vh.x) * (1. - smoothstep(.9, 1., vh.x));
  col += mix(g.c1.rgb, g.ink.rgb, .4) * pool * pool * lit * (.13 + .07 * g.bass);
  // (the glows a breath brighter round their middles, swelling with the bass)
  col += g.ink.rgb * pow(max(vh.x - .6, 0.) / .4, 3.) * (.1 + .12 * g.bass);
  return col * (1. + g.bass * .12);
}

//# ASCII Koi
// ASCII Koi (the user's picture of two koi in a yin-yang, 20 Dec, "made ASCII type"): seen from above, a light half of
// water with caustic light holding a black koi, a dark half holding a white koi, split by an S-shaped wave — all of it
// drawn as characters on a fixed grid (a cell 12 pixels tall at 1080p, as tall to the window at any size), brightness
// picked from light to dense, the wave's rim and the ripples in the dark in line characters that follow them. The two
// swim round each other for ever, each in its own half, the S turning with them; bodies bending, tails and fins waving,
// their scales a lattice in the characters; the caustics shimmer, ripples spread from each fish and from the edge.
const VIG = false;
// (its own small font: " .:-=+*o%#@" from light to dense, then / | \ ~; 5 dots across, 6 down, a bit a dot from the
// top row's left)
const GL = array<u32, 15>(0x00000000u, 0x00400000u, 0x00400080u, 0x00070000u, 0x01f07c00u, 0x084f9080u, 0x004abaa4u,
  0x1d18b800u, 0x019d1173u, 0x00afabeau, 0x1ddaf62eu, 0x00111110u, 0x08421084u, 0x01041041u, 0x0006c800u);
fn gbit(c: u32, i: vec2i) -> f32 {
  if (i.x < 0 || i.x > 4 || i.y < 0 || i.y > 5) { return 0.; }
  return f32((GL[c] >> u32(i.y * 5 + i.x)) & 1u);
}
// (character c at l, 0 to 1 across its cell and down it: its dots blended into round strokes, x the stroke, a pixel
// soft at the edge for a cell s pixels tall; y a soft halo round it)
fn glyph(c: u32, l: vec2f, s: f32) -> vec2f {
  let q = vec2f((l.x - .1) / .8 * 5., (l.y - .08) / .8 * 6.) - .5;
  let i = vec2i(floor(q));
  let f = q - floor(q);
  let v = mix(mix(gbit(c, i), gbit(c, i + vec2i(1, 0)), f.x), mix(gbit(c, i + vec2i(0, 1)), gbit(c, i + vec2i(1, 1)), f.x), f.y);
  let w = clamp(5. / s, .1, .45);
  return vec2f(smoothstep(.5 - w, .5 + w, v), smoothstep(0., .6, v));
}
// (the S: the edge's height at x in the turning frame, and its slope — a yin-yang's S in the middle, flat beyond, a slow
// swell running along it)
fn sedge(x: f32, m: f32) -> vec2f {
  let en = exp(-x * x * 3.);
  let s = .15 * sin(x * 6.) * en + .01 * sin(x * 11. - m * .7);
  let ds = .15 * en * (6. * cos(x * 6.) - 6. * x * sin(x * 6.)) + .11 * cos(x * 11. - m * .7);
  return vec2f(s, ds);
}
// (a koi's half width, t along it from the nose (0) to the tail's root (1): a blunt round head, broadest a third back,
// a slim stalk)
fn kw(t: f32, L: f32) -> f32 { return L * .28 * pow(max(t + .03, 0.), .42) * pow(max(1. - t, 0.), .9); }
// (a fin from its root b reaching along r, len long and wid wide, broadest near the root, in the koi's own (back, left))
fn fin(q: vec2f, b: vec2f, r: vec2f, len: f32, wid: f32, e: f32) -> f32 {
  let o = q - b;
  let s = dot(o, r) / len;
  let hw = wid * 2. * sqrt(max(s * (1. - s), 0.)) * (1.2 - .6 * s);
  return select(0., smoothstep(e, -e, abs(dot(o, vec2f(-r.y, r.x))) - hw), s > 0. && s < 1.);
}
// (a koi, its nose at h, heading a, L long, its swim at phase ph, its body bent round at curvature k, e a cell's softness:
// x its body, y its fins (their rays in them), z its body's light (round, a lattice of scales, the ridge of its back
// fin), w its eyes; tg set to the way its outline runs here, in the window, as long as the outline is near (0 to 1))
fn koi(p: vec2f, h: vec2f, a: f32, L: f32, ph: f32, k: f32, e: f32, tg: ptr<function, vec2f>) -> vec4f {
  let ax = vec2f(cos(a), sin(a));
  let d = p - h;
  let u = -dot(d, ax);
  let t = u / L;
  // the spine: bent round toward the middle they circle (to its left), the swim's wave running down it, growing
  // toward the tail
  let v = dot(d, vec2f(-ax.y, ax.x)) - .5 * k * u * u - L * (.08 * t * t * sin(t * 5.5 - ph) + .012 * sin(ph));
  let w = kw(t, L);
  let body = select(0., smoothstep(e, -e, abs(v) - w), t > -.03 && t < 1.);
  let q = vec2f(u, v);
  // the tail: forked, swinging a beat behind the body's wave, its rays fanning
  let tu = t - .8;
  let tv = v / L - .3 * max(tu, 0.) * sin(ph - 1.6);
  let dd = max(max(abs(tv) - (.02 + .95 * tu), tu - (.14 + 1.05 * abs(tv))), max(abs(tv) - .17, -tu));
  var fins = smoothstep(e / L, -e / L, dd) * (.6 + .4 * abs(sin(atan2(tv, tu + .04) * 16.)));
  // the fins on each side: the long front pair sweeping back and out, the small pair behind, the two barbels at the
  // nose; each pair rowing in turn
  for (var j = 0; j < 2; j++) {
    let s = f32(j) * 2. - 1.;
    let fa = .95 + .32 * sin(ph * .5 + s * 1.3);
    fins = max(fins, fin(q, vec2f(.24 * L, s * .8 * kw(.24, L)), vec2f(cos(fa), s * sin(fa)), .22 * L, .08 * L, e) * (.7 + .3 * sin(length(q - vec2f(.24 * L, 0.)) / L * 60.)));
    let fb = .75 + .22 * sin(ph * .5 + 2. + s);
    fins = max(fins, fin(q, vec2f(.53 * L, s * .85 * kw(.53, L)), vec2f(cos(fb), s * sin(fb)), .12 * L, .045 * L, e) * .8);
    let fc = 2.3 + .2 * sin(ph * .8 + s);
    fins = max(fins, fin(q, vec2f(.01 * L, s * .4 * kw(.01, L)), vec2f(cos(fc), s * sin(fc)), .08 * L, .012 * L, e * .6) * .9);
  }
  // its body's light: round across, a lattice of scales from behind the head, the ridge of the fin along its back
  let rd = sqrt(max(1. - v * v / max(w * w, 1e-6), 0.));
  let sc = abs(sin((u + abs(v) * .7) / (L * .028)) * sin((u - abs(v) * .7) / (L * .028)));
  let dors = smoothstep(.016 * L + e, 0., abs(v)) * smoothstep(.27, .33, t) * smoothstep(.66, .58, t);
  let lit = rd * (.72 + .28 * mix(1., sc, smoothstep(.16, .24, t))) + .3 * dors;
  let eye = smoothstep(.026 * L + e * .5, .026 * L - e * .5, length(vec2f(u - .085 * L, abs(v) - .72 * kw(.085, L))));
  // (its outline: the side's slope along it, the spine's bend and swim with the body's own widening, a cell wide)
  let dw = (kw(t + .01, L) - kw(t - .01, L)) / (.02 * L);
  let sl = k * u + .08 * (2. * t * sin(t * 5.5 - ph) + 5.5 * t * t * cos(t * 5.5 - ph)) + sign(v) * dw;
  let edge = select(0., exp(-pow((abs(v) - w) / e, 2.) * 1.5), t > .02 && t < .98);
  *tg = normalize(-ax + vec2f(-ax.y, ax.x) * sl) * edge;
  return vec4f(body, fins * (1. - body), lit, eye * body);
}
// the grid: fixed to the window's pixels, a cell 12 tall at 1080p
fn ak_cs() -> vec2f {
  let ch = max(round(12. * g.bres.y / 1080.), 6.);
  return vec2f(round(ch * .6), ch);
}
// (a cell's own: its character's colour, brightness and which one)
struct AK { tint: vec3f, bv: f32, c: u32 };
fn ak_cell(cell: vec2f) -> AK {
  let R = g.bres;
  let cs = ak_cs();
  let ch = cs.y;
  let P = ((cell + .5) * cs - .5 * R) / R.y;
  let e = .6 * ch / R.y;
  let m = g.time;
  // the S, turning with the fish (a turn in about two minutes): which side, how far (d: light above)
  let th = m * .05;
  let rt = mat2x2f(cos(th), -sin(th), sin(th), cos(th)); // (the window into the turning frame)
  let Q = rt * P;
  let se = sedge(Q.x, m);
  let d = (Q.y - se.x) / sqrt(1. + se.y * se.y);
  let half = smoothstep(-e, e, d);
  let tq = normalize(vec2f(1., se.y));
  let tan_s = vec2f(cos(th) * tq.x - sin(th) * tq.y, sin(th) * tq.x + cos(th) * tq.y); // (the S's way, in the window: rt's turn undone)
  // the two koi: round the middle at either side of it, each in its own half, wandering ahead and back, in and out
  let L = .3;
  var ks = array<vec4f, 2>();
  var fp = array<vec2f, 2>();
  var kt = array<vec2f, 2>();
  for (var j = 0; j < 2; j++) {
    let o = f32(j);
    let an = th + 2.9 - o * 3.14159 + .14 * sin(m * .29 + o * 2.1);
    let rr = .27 + .025 * sin(m * .23 + o * 1.7);
    let hd = rr * vec2f(cos(an), sin(an));
    let a = an + 1.5708 + .2 * cos(m * .29 + o * 2.1) - .25 * cos(m * .23 + o * 1.7);
    fp[j] = hd - .3 * L * vec2f(cos(a), sin(a));
    // (its way through a variable of its own, not &kt[j]: Vulkan's shader writer, naga's SPIR-V, fails on a pointer
    // into an array given to a function — Linux and Android draw through it; the same numbers everywhere)
    var tj = vec2f(0.);
    ks[j] = koi(P, hd, a, L, m * 2.6 + o * 1.9, .8 / rr, e, &tj);
    kt[j] = tj;
  }
  // the water: the light half's caustics (two nets of light, drifting apart, the ripples' rings bending them)
  var rip = 0.;
  var rl = 0.;
  var rdir = vec2f(1., 0.);
  for (var j = 0; j < 2; j++) {
    let o = P - fp[j];
    let r = length(o);
    let w = sin(r * 60. - m * 2.4 + f32(j) * 2.) * exp(-r * 3.) * smoothstep(.06, .13, r);
    rip += w;
    if (w > rl) { rl = w; rdir = vec2f(-o.y, o.x) / max(r, 1e-4); }
  }
  // (the edge's own ripples, running out into the dark)
  let ew = sin(d * 80. + m * 1.8) * exp(d * 9.) * step(d, -.012);
  let wp = P + .006 * rip * normalize(P + 1e-4);
  let n1 = gnoise(wp * 4.2 + vec2f(m * .09, -m * .04) + .4 * gnoise(P * 1.6 + m * .04).yz).x;
  let n2 = gnoise(wp * 6.8 + vec2f(-m * .07, m * .1) + 7.3).x;
  let caus = pow(clamp(1. - abs(n1) * 3.2, 0., 1.), 2.) + .6 * pow(clamp(1. - abs(n2) * 3.2, 0., 1.), 2.);
  let light = .34 + .6 * clamp(caus, 0., 1.1) + .2 * rip + .3 * exp(-length(P - fp[0]) * 6.) + g.bass * .08; // (the sun brightest round the black koi)
  let dark = .05 + .05 * gnoise(P * 5. + m * .05).x + .5 * max(rip, 0.) * .35;
  var v = mix(dark, light, half);
  // the koi: the black one in the light, the white one in the dark; their fins half seen through
  let kb = ks[0];
  let kwh = ks[1];
  v = mix(v, .1 + .08 * caus, kb.y * .85);
  v = mix(v, .3 + .5 * kwh.y, min(kwh.y * 1.6, 1.)); // (the white koi's tail and fins lit by their own rays)
  v = mix(v, .03 + .28 * kb.z * kb.z + .6 * kb.w, kb.x); // (the black koi dim: its scales ".:-" and a bright eye)
  v = mix(v, .55 + .45 * kwh.z - .45 * kwh.w, kwh.x);
  // the characters: lines where the rim and the dark's ripples run, else the ramp by brightness
  let fish = max(max(kb.x, kb.y), max(kwh.x, kwh.y));
  let rim = exp(-d * d / (e * e * 2.5)) * (1. - fish);
  let rline = max(rl, max(ew, 0.)) * (1. - fish);
  var c = u32(clamp(v, 0., 1.) * 10. + .5);
  var dir = rdir;
  var lv = 0.;
  if (rline > .42) { lv = rline; if (ew > rl) { dir = tan_s; } }
  if (rim > .5) { lv = 1.; dir = tan_s; }
  // (the koi's outlines in line characters too, each the way its side runs)
  for (var j = 0; j < 2; j++) {
    if (length(kt[j]) > .5 && ks[j].x > .05 && ks[j].w < .5) { lv = .75; dir = kt[j]; }
  }
  if (lv > 0.) {
    let an = fract(atan2(dir.y, dir.x) / 3.14159) * 3.14159;
    c = select(select(select(13u, 12u, an < 1.94), 11u, an < 1.2), 3u, an < .45 || an > 2.69);
  }
  // the colours: the mood's ink for the light, its accents for the dark's lines and the caustics' brightest
  let ink = g.ink.rgb;
  let bv = select(clamp(v, 0., 1.), .5 + .5 * lv, lv > 0.);
  var tint = mix(ink, mix(g.c1.rgb, g.c2.rgb, .5 + .5 * sin(th + P.x * 2.)), .3 * (1. - half) + .25 * smoothstep(.75, 1., v) * half);
  tint = mix(tint, ink, kwh.x);
  return AK(tint, bv, c);
}
@fragment fn fs_cells(i: VO) -> @location(0) vec4f {
  let at = floor(i.pos.xy);
  let x = u32(at.x);
  let a = ak_cell(vec2f(f32(x / 5u), at.y));
  if (x % 5u == 4u) { return nf_put(f32(a.c)); }
  return nf_put(vec4f(a.tint, a.bv)[x % 5u]);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let R = g.bres;
  let cs = ak_cs();
  let ch = cs.y;
  let cell = floor(fc / cs);
  let l = vec2f(fc.x / cs.x - cell.x, 1. - (fc.y / cs.y - cell.y));
  let e = .6 * ch / R.y;
  let m = g.time;
  let th = m * .05;
  let rt = mat2x2f(cos(th), -sin(th), sin(th), cos(th)); // (the window into the turning frame)
  let ink = g.ink.rgb;
  let tint = vec3f(nf_get(cell, 0), nf_get(cell, 1), nf_get(cell, 2));
  let bv = nf_get(cell, 3);
  let gl = glyph(u32(nf_get(cell, 4)), l, ch);
  // (the ground under the characters: the halves' own, its edge smooth at the pixel)
  let Qp = rt * ((fc - .5 * R) / R.y);
  let sp = sedge(Qp.x, m);
  let ground = mix(g.c0.rgb * .5, mix(g.c0.rgb, ink, .08), smoothstep(-1.5, 1.5, (Qp.y - sp.x) / sqrt(1. + sp.y * sp.y) * R.y));
  return ground + tint * (gl.x + .18 * gl.y) * (.25 + .85 * bv) * (1. + g.bass * .15);
}

//# Halftone
// Halftone: a slow liquid of light and dark, thick paint swirling in the mood's colours, printed as a fine screen of
// dots tilted like a magnified print: where the paint is light its dots grow till they touch, leaving only small dark
// holes; into the dark they shrink to nothing. The screen stays still and the liquid flows under it, so the dots
// follow the paint; the bass swells the light. Corners: the dots shrink there (not dimmed: a print has one ink).
const VIG = false;
fn ht_n(p: vec2f) -> f32 { // (the paint's own noise: two layers, soft)
  return n(p) * .78 + n(p * 2.03 + vec2f(11.3, 4.1)) * .22;
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  // the paint: bands of light and dark carried by a flow bent by itself twice, so they swirl, pinch into streams and
  // swell into rounded blobs
  let p = uv * (2.2 * pow(g.bres.y / min(g.bres.x, g.bres.y), .6)) + vec2f(3.1, 7.4); // (on a phone, held upright, a little smaller)
  let T = t * 1.8;
  let sw = .6 + .4 * g.f.y; // (the mood's swirl, a share of it: all of it crumpled the paint into thin marbled lines)
  let q = vec2f(ht_n(p + vec2f(0., T * .31)), ht_n(p + vec2f(5.2, 1.3) - vec2f(T * .27, 0.)));
  let r = vec2f(ht_n(p + 2.6 * sw * q + vec2f(1.7, 9.2) + vec2f(T * .42, T * .1)), ht_n(p + 2.6 * sw * q + vec2f(8.3, 2.8) - vec2f(T * .12, T * .36)));
  let w = p + (r - .5) * 2.4 * sw + (q - .5) * .8;
  let f = sin(w.x * 6.5 + w.y * 2.3 + (r.y - .5) * 5. - T * 1.3);
  var v = smoothstep(-.4, 1., f) * smoothstep(.2, .55, r.x + q.y * .3); // (rounded bands; some of it dark all through)
  v = v * (1. + g.bass * .35 + g.kick * .08); // (the bass swells the light)
  v *= 1. - .55 * smoothstep(.45, 1.25, length(uv / g.f.x * vec2f(.72, 1.))); // (the corners' dots smaller)
  v = clamp(v, 0., 1.);
  // the screen: square, tilted 15 degrees, 4 points a dot, kept to the window (still, sharp at any size)
  let k = select(1., g.bres.y / g.res.y, g.res.y > 1.);
  let P = 4. * max(g.ppp, 1.) * k; // (a dot's pitch, in the picture's pixels)
  let sc = mat2x2f(.9659, .2588, -.2588, .9659) * (fc - .5 * g.bres) / P;
  let d = length(fract(sc) - .5) * P; // (how far from the nearest dot's middle, in pixels)
  let rad = .63 * sqrt(v) * P; // (its size: the light's share of the cell; at full light only small dark holes left)
  let e = max(rad, .7);
  let cov = clamp(e - d + .5, 0., 1.) * min(rad * rad / (e * e), 1.); // (a dot under a pixel: as faint as it's small)
  // the ink: deep in the dim dots, the mood's light in the bright, toward white at the brightest
  let ink = mix(mix(C2 * .35, C2 * .85, smoothstep(0., .5, v)), mix(C1, g.ink.rgb, .32), smoothstep(.35, 1., v)) * (.85 + .15 * g.f.w);
  let ground = g.c0.rgb + C2 * .018 * (1. + v);
  return mix(ground, ink, cov);
}
