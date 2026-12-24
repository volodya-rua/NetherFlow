// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Backgrounds of light, each from its "//# Name" line to the next (gfx.rs).

//# Aurora
// Aurora: curtains of light seen from right under them. The sky is climbed in a few flat layers; in each the curtains are
// the lines of one folded, swirling field, and between two layers the light is summed exactly (a step's integral, not a
// sample), so they stay smooth and sharp. Fine rays run along the folds; a bright lower hem, the colour turning with the
// height; stars behind.
const AU_N = 22;
const AU_K = 26.;
// (a curtain at every whole number: its light summed from far below up to x; k its sharpness)
fn au_sum(x: f32, k: f32) -> f32 {
  let c = floor(x + .5);
  let d = clamp((x - c) * k, -1., 1.);
  let e = d * d;
  return c + d * (.9375 - e * (.625 - .1875 * e));
}
// (one number along a line, smooth)
fn au_n1(x: f32, s: f32) -> f32 {
  let i = floor(x);
  let f = x - i;
  return mix(hl(vec2f(i, s)), hl(vec2f(i + 1., s)), f * f * (3. - 2. * f));
}
// (the folds: x along the curtains, y across them)
fn au_fold(p0: vec2f, t: f32) -> vec2f {
  var p = p0;
  p += vec2f(.55, .80) * sin(p.yx * vec2f(.62, .50) + vec2f(t * .9, 1.3 - t * .7));
  p += vec2f(.46, .50) * sin(p.yx * vec2f(1.35, 1.22) + vec2f(2.1 - t * 1.3, t * 1.1));
  p += vec2f(.17, .19) * sin(p.yx * vec2f(3.1, 2.9) + vec2f(t * 2.1, .7 - t * 1.9));
  return p;
}
fn au_stars(p: vec2f, px: f32, k: f32, s: f32) -> f32 {
  let q = p * k;
  let i = floor(q);
  let r = hl(i + vec2f(s, 7.));
  if (r < .55) { return 0.; }
  let c = vec2f(hl(i + vec2f(s, 31.)), hl(i + vec2f(s, 57.))) * .7 + .15;
  let m = (r - .55) / .45;
  let b = m * m * m * m;
  let w = max(px * (.75 + b * .9), .0008);
  let d = length(q - i - c) / k / w;
  return exp(-d * d) * (.22 + b * 1.6) * (.72 + .28 * sin(g.time * (.8 + m * 1.9) + r * 900.));
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C0 = g.c0.rgb;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let I = g.ink.rgb;
  let T = g.time * .16;
  let px = 1. / g.bres.y;
  let s = uv / g.f.x;
  // looking up, steeply: the point straight above us is a little over the window's top edge
  let k = 1.28;
  let cp = .68;
  let sp = .733;
  let dir = vec3f(s.x * k, sp + s.y * k * cp, cp - s.y * k * sp);
  let g0 = dir.xz / dir.y; // where the look goes, over the ground, for each 1 of height
  var N = AU_N;
  if (g.qf < 1.) { N = 14; } else if (g.qf < 2.) { N = 18; }
  let sh = vec2f(T * .22, -.35 + .25 * sin(T * .21));
  let foot = px * k / dir.y; // a pixel up there
  var acc = vec3f(0.);
  var H0 = 1.;
  var f0 = au_fold(g0 + sh, T);
  for (var i = 1; i <= AU_N; i++) {
    if (i > N) { break; }
    let u = f32(i) / f32(N);
    let H1 = 1. + 3.2 * (u * .35 + u * u * .65);
    let f1 = au_fold(g0 * H1 + sh, T);
    let near = abs(au_sum(f1.y * .42, 8.) - au_sum(f0.y * .42, 8.)); // (a curtain anywhere about: look closer)
    if (near > 1e-6) {
      var Ha = H0;
      var fa = f0;
      for (var j = 1; j <= 4; j++) {
        let Hb = mix(H0, H1, f32(j) * .25);
        var fb = f1;
        if (j < 4) { fb = au_fold(g0 * Hb + sh, T); }
        let a = fa.y * .42;
        let b = fb.y * .42;
        var dd = b - a;
        let flat = abs(dd) < 2e-4;
        if (flat) { dd = 2e-4; }
        var m = (au_sum(b, AU_K) - au_sum(a, AU_K)) / dd;
        if (flat) { let d = 1. - min(pow((a - floor(a + .5)) * AU_K, 2.), 1.); m = .9375 * AU_K * d * d; }
        if (m > .001) {
          // the very point where the curtain is met (a little outside the two layers too: the neighbours must agree on it)
          let ln = floor(mix(a, b, .5) + .5);
          let d0 = b - a;
          let e = .5 + clamp((ln - .5 * (a + b)) * d0 / (d0 * d0 + 2e-6), -3.5, 3.5);
          let H = mix(Ha, Hb, e);
          let q = au_fold(g0 * H + sh, T);
          let sure = 1. - smoothstep(.001, .02, abs(ln - q.y * .42)); // (the look only grazes a fold: no detail there)
          let seed = ln * 17. + 300.;
          // the rays
          let x = q.x;
          let fw = foot * H * 1.5;
          let r1 = mix(.45, au_n1(x * 7. + T * 1.6, seed), .35 + .65 * sure);
          let f3 = sure * (1. - smoothstep(.25, .9, fw * 61.));
          let f2 = sure * (1. - smoothstep(.25, .9, fw * 23.));
          let r2 = au_n1(x * 23. - T * 2.6, seed + 3.);
          let r3 = au_n1(x * 61. + T * 4.2, seed + 5.);
          let ray = (.35 + 1.3 * r1 * r1) * mix(1., .25 + 2.1 * r2 * r2, f2) * mix(1., .45 + 1.1 * r3, f3);
          let big = smoothstep(.22, .8, au_n1(x * .55 - T * .5, seed + 9.)); // whole stretches bright, others faint
          // how the light falls with the height: a hot hem, then a long fade, longer where a ray is strong
          let y = (H - 1.) - .10 * r1;
          let up = smoothstep(-.004, .02, y);
          let fall = exp(-max(y, 0.) * (2.4 - 1.6 * r1)) * (1. - smoothstep(1., 3.1, y));
          let hem = exp(-max(y, 0.) * 26.);
          let far = exp(-dot(g0, g0) * H * H * .045);
          let lit = m * (Hb - Ha) * up * ray * (.12 + big) * far;
          let c = mix(C1, C2, smoothstep(.12, 1.05, y + .25 * r1));
          acc += lit * (c * fall * 1.25 + mix(C1, I, .6) * hem * 3.2);
        }
        Ha = Hb;
        fa = fb;
      }
    }
    H0 = H1;
    f0 = f1;
  }
  acc *= (1.9 + .9 * g.bass) * (.55 + .45 * g.f.w);
  // the sky
  var col = C0 * (.55 + .3 * s.y) + mix(C2, C1, .35) * .05 * exp(-(s.y + .5) * 2.2);
  let dim = 1. / (1. + 2.5 * dot(acc, vec3f(.333)));
  col += I * (au_stars(s + vec2f(T * .012, 0.), px, 13., 3.) + au_stars(s + vec2f(T * .012, 0.), px, 31., 11.) * .6) * dim;
  // strong light leans to ink, and is held back in the middle, where the words are
  let l = max(acc.r, max(acc.g, acc.b)) + 1e-5;
  let v = 1.38 * (1. - exp(-l * 1.05)) * (1. - .5 * exp(-dot(s * vec2f(1.5, 3.4), s * vec2f(1.5, 3.4))));
  return col + mix(acc / l, I, smoothstep(1., 7., l) * .55) * v;
}

//# Prism
// Prism: a burst of big cut crystals, slowly turning, in the dark. Each is a solid of fourteen flat faces; the look is bent
// into the glass and out again (or thrown back inside), through one crystal after another, down to the light behind: white
// rays that the cluster splits again and again into fans of colour. Every crystal spreads the colours a little further.
// (a crystal: its middle, its long axis y and one across it, how big; its faces are seven pairs, the cut below)
struct PrC { o: vec3f, x: vec3f, y: vec3f, b: f32 };
struct PrH { t: f32, n: vec3f, k: f32, c: PrC, id: f32 };
struct PrS { a: f32, b: f32, k: f32 };
const PR_A = vec3f(1., 0., 0.);
const PR_B = vec3f(.5, 0., .866);
const PR_C = vec3f(-.5, 0., .866);
const PR_D = vec3f(.7663, .5747, .2873);
const PR_E = vec3f(-.7012, .5843, .4090);
const PR_F = vec3f(.1411, .5834, -.7998);
const PR_G = vec3f(-.2425, .5820, .7760);
fn pr_w(b: f32) -> vec4f { return vec4f(.17 + .07 * b, .20 + .06 * b, .384 + .155 * b, .346 + .14 * b); }
var<private> pr_f: array<vec4f, 5>; // the fans: where from, their middle's angle, how wide
var<private> pr_m: i32; // (5 of them)
// (the ramp a white ray is broken into: accent, ink, second accent)
fn pr_ramp(u: f32) -> vec3f {
  let w = 1. - abs(u - .5) * 7.;
  return mix(mix(g.c1.rgb, g.c2.rgb, smoothstep(.38, .62, u)), g.ink.rgb * 1.5, smoothstep(0., 1., w));
}
// one fan: from a, towards the angle th, sp wide
fn pr_fan(p: vec2f, a: vec2f, th: f32, sp: f32, s: f32, px: f32) -> vec3f {
  let d = p - a;
  let c = cos(th);
  let n = sin(th);
  let q = vec2f(d.x * c + d.y * n, d.y * c - d.x * n);
  let qx = max(q.x, .001);
  let u = q.y / qx / sp;
  let e = px / qx / sp + .012;
  let v = u * .5 + .5;
  let on = smoothstep(0., e * 2., v) * (1. - smoothstep(1. - e * 2., 1., v));
  let T = g.time;
  let r1 = .5 + .25 * (sin(v * 31. + T * .5 + s) + sin(v * 53. - T * .37 + s * 2.3));
  let st = .30 + 1.2 * r1 * r1 * (.95 + .25 * (sin(v * 117. - T * .9 + s) + sin(v * 163. + T * .7)));
  return pr_ramp(v) * on * st * (.35 + .9 * exp(-q.x * 1.3)) * smoothstep(.0, .25, q.x) * 1.9;
}
// what stands behind the crystals
fn pr_back(p: vec2f, px: f32) -> vec3f {
  let T = g.time;
  var c = vec3f(0.);
  for (var i = 0; i < pr_m; i++) {
    let f = pr_f[i];
    c += pr_fan(p, f.xy, f.z, f.w, f32(i) * 8. + 3., px);
    // the white ray that feeds it, out of the fan before
    let a = pr_f[(i + 2) % 5].xy;
    let d = f.xy - a;
    let u = clamp(dot(p - a, d) / dot(d, d), 0., 1.);
    let l = length(p - a - d * u);
    c += g.ink.rgb * (exp(-l * l / (px * px * 2.5)) + .10 * exp(-l * 60.));
  }
  // a faint wash of the two colours drifting over the dark
  let q = p * 1.5 + vec2f(T * .05, -T * .035);
  let w = sin(q.x * 2.3 + q.y * 1.1 + 1.5 * sin(q.y * 1.9 - q.x * .6 + T * .11) + .8 * sin(q.x * 3.1 - T * .13));
  c += mix(g.c1.rgb, g.c2.rgb, .5 + .5 * sin(q.x + q.y * .7)) * .05 * smoothstep(-1.5, 2., w);
  return c;
}
// the lamps around: narrow strips, seen in the faces
fn pr_env(d: vec3f) -> vec3f {
  let T = g.time * .09;
  let a = dot(d, normalize(vec3f(cos(T), .55, sin(T))));
  let b = dot(d, normalize(vec3f(-.5, sin(T * .8 + 1.), cos(T * .8 + 1.))));
  let e = dot(d, normalize(vec3f(.7, -.6, .4)));
  var c = g.ink.rgb * (1. - smoothstep(.02, .10, abs(a - .38))) * 1.2;
  c += g.c1.rgb * (1. - smoothstep(.0, .12, abs(abs(b - .2) - .09)));
  c += g.c2.rgb * (1. - smoothstep(.0, .12, abs(abs(e + .15) - .08)));
  return c + mix(g.c2.rgb, g.c1.rgb, .5 + .5 * d.y) * .07;
}
// into a crystal's own space, and out of it
fn pr_loc(c: PrC, v: vec3f) -> vec3f { return vec3f(dot(v, c.x), dot(v, c.y), dot(v, cross(c.x, c.y))); }
fn pr_out(c: PrC, v: vec3f) -> vec3f { return c.x * v.x + c.y * v.y + cross(c.x, c.y) * v.z; }
// a pair of faces: the way through narrowed to what lies between them
fn pr_slab(s: PrS, n: vec3f, w: f32, k: f32, o: vec3f, d: vec3f) -> PrS {
  let nd = dot(n, d);
  let iv = 1. / select(nd, 1e-5, abs(nd) < 1e-5);
  let m = -dot(n, o) * iv;
  let h = w * abs(iv);
  return PrS(max(s.a, m - h), min(s.b, m + h), select(s.k, k, m - h > s.a));
}
// the nearer of the one found before and this crystal
fn pr_try(b: PrH, c: PrC, id: f32, skip: f32, ro: vec3f, rd: vec3f) -> PrH {
  let oc = ro - c.o;
  let tb = dot(oc, rd);
  let r = .95 + .32 * c.b;
  if (id == skip || dot(oc, oc) - tb * tb > r * r) { return b; }
  let o = pr_loc(c, oc);
  let d = pr_loc(c, rd);
  let w = pr_w(c.b);
  var s = PrS(-1e3, 1e3, 0.);
  s = pr_slab(s, PR_A, w.x, 0., o, d);
  s = pr_slab(s, PR_B, w.x * 1.12, 1., o, d);
  s = pr_slab(s, PR_C, w.y, 2., o, d);
  s = pr_slab(s, PR_D, w.z, 3., o, d);
  s = pr_slab(s, PR_E, w.z, 4., o, d);
  s = pr_slab(s, PR_F, w.w, 5., o, d);
  s = pr_slab(s, PR_G, w.w, 6., o, d);
  if (s.a < s.b && s.a > 1e-3 && s.a < b.t) { return PrH(s.a, vec3f(0.), s.k, c, id); }
  return b;
}
fn pr_wk(b: f32, k: i32) -> f32 {
  let w = pr_w(b);
  return select(select(select(select(w.w, w.z, k < 5), w.y, k == 2), w.x * 1.12, k == 1), w.x, k == 0);
}
fn pr_nrm(k: f32) -> vec3f {
  let a = select(select(PR_C, PR_B, k < 1.5), PR_A, k < .5);
  let b = select(select(select(PR_G, PR_F, k < 5.5), PR_E, k < 4.5), PR_D, k < 3.5);
  return select(b, a, k < 2.5);
}
// from a point on a face (its normal nk) to the face's nearest border
fn pr_e1(n: vec3f, w: f32, nk: vec3f, p: vec3f) -> f32 {
  let m = dot(n, nk);
  return select((w - abs(dot(n, p))) / sqrt(1. - m * m + 1e-4), 9., abs(m) > .99);
}
// (and, second, to the nearest one that is the crystal's outline, seen along d)
fn pr_edge(b: f32, nk: vec3f, p: vec3f, d: vec3f) -> vec2f {
  var e = vec2f(9.);
  for (var k = 0; k < pr_m + 2; k++) {
    let m = pr_nrm(f32(k));
    let x = pr_e1(m, pr_wk(b, k), nk, p);
    e = vec2f(min(e.x, x), select(e.y, min(e.y, x), dot(m, p) * dot(m, d) > 0.));
  }
  return max(e, vec2f(0.));
}
// from inside, the first face ahead (the one just left, n0, met only on its far side)
fn pr_x1(s: vec2f, n: vec3f, w: f32, k: f32, p: vec3f, q: vec3f) -> vec2f {
  let nd = dot(n, q);
  let t = (w - dot(n, p) * sign(nd)) / max(abs(nd), 1e-5);
  return select(s, vec2f(t, k), t > 1e-4 && t < s.x);
}
fn pr_make(i: i32, T: f32, ax: f32) -> PrC {
  let f = f32(i);
  let a = f * .8976 + .2 + .42 * hl(vec2f(f, 12.)) + .10 * sin(T * .10 + f * 1.7) + T * .012; // they stand out of one middle, like a burst
  let big = hl(vec2f(f, 5.));
  let dir = normalize(vec3f(cos(a) * 1.15, sin(a), .55 * sin(f * 2.4 + T * .07)));
  let spin = T * (.11 + .05 * big) * select(-1., 1., (i & 1) == 0) + f * 2.;
  let u = normalize(cross(dir, vec3f(.13, .22, 1.)));
  return PrC(vec3f(dir.x * ax * 1.22, dir.y * 1.06, dir.z) * (.80 + .30 * hl(vec2f(f, 23.))) + vec3f(0., 0., .5 * sin(f * 3.1)), u * cos(spin) + cross(dir, u) * sin(spin), dir, big);
}
fn pr_fanof(c: PrC, i: f32, T: f32, ax: f32) -> vec4f {
  let o = c.o - c.y * .34;
  let a = o.xy * 4.3 / (3.2 - o.z) * vec2f(1. / ax, 1.) * .62;
  return vec4f(a, atan2(a.y, a.x) + .4 + .45 * sin(T * .14 + i * 2.1), .34 + .10 * sin(T * .17 + i));
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let px = 1. / g.bres.y;
  let s = uv / g.f.x;
  let ax = clamp(g.bres.x / g.bres.y / 1.78, .55, 1.4);
  // (3 and 7, but only known while running: the loops stay loops, and the shader is made quickly)
  let three = min(3, i32(g.oct));
  let seven = three + 4;
  pr_m = three + 2;
  for (var i = 0; i < pr_m; i++) { pr_f[i] = pr_fanof(pr_make((i * 3 + 1) % 7, T, ax), f32(i), T, ax); }
  var ro = vec3f(0., 0., 3.2);
  var rd = normalize(vec3f(s * 1.02 * vec2f(1., 1.), -1.7));
  let foot = px * .6;
  var thr = vec3f(1.);
  var col = vec3f(0.);
  var spread = vec3f(0.);
  var skip = -1.;
  var N = three;
  if (g.qf < 1.) { N -= 1; }
  for (var i = 0; i < N; i++) {
    var b = PrH(1e3, vec3f(0.), 0., PrC(vec3f(0.), vec3f(0.), vec3f(0.), 0.), -1.);
    for (var k = 0; k < seven; k++) { b = pr_try(b, pr_make(k, T, ax), f32(k), skip, ro, rd); }
    if (b.id < 0.) { break; }
    let c = b.c;
    let d = pr_loc(c, rd);
    let n0 = pr_nrm(b.k);
    b.n = n0 * -sign(dot(n0, d));
    var p = pr_loc(c, ro + rd * b.t - c.o);
    let w = foot * (b.t + f32(i) * 1.5);
    // the face looked at: its shine and its razor edges
    let co = -dot(b.n, d);
    let fr = .06 + .6 * pow(1. - co, 5.);
    let re = reflect(d, b.n);
    let sh = pr_env(pr_out(c, re));
    let e0 = pr_edge(c.b, n0, p, d) * sqrt(max(co, .05)) / w;
    let e = e0.x;
    thr *= smoothstep(0., 1.3, e0.y); // (a smooth outline)
    let li = 1. - smoothstep(.6, 1.9, e);
    let gl = exp(-e * .10);
    let ed = mix(pr_ramp(.5 + .5 * sin(p.y * 5. + b.id * 2. + T * .5)), g.ink.rgb, .35);
    let run = pow(.5 + .5 * sin(p.y * 4. + p.x * 3. - T * .9 + b.id * 1.9), 12.); // (a glint runs along the edges)
    col += thr * (sh * fr * 2.2 + ed * (li * 1.2 + gl * .12) + g.ink.rgb * run * (li * 2. + gl * .35));
    // into the glass
    var q = refract(d, b.n, 1. / 1.52);
    for (var j = 0; j < three; j++) {
      var x = vec2f(1e3, 0.);
      for (var k = 0; k < seven; k++) { x = pr_x1(x, pr_nrm(f32(k)), pr_wk(c.b, k), f32(k), p, q); }
      let t1 = x.x;
      p += q * t1;
      var n = pr_nrm(x.y);
      n *= -sign(dot(n, q));
      let e2 = pr_edge(c.b, n, p, q).x / w;
      let l2 = 1. - smoothstep(.6, 2., e2);
      col += thr * ed * l2 * (.34 - .1 * f32(j));
      thr *= mix(vec3f(1.), .55 + .6 * mix(g.c1.rgb, g.c2.rgb, hl(vec2f(b.id, 9.))), min(t1 * .9, .8));
      let o = refract(q, n, 1.52);
      if (dot(o, o) < .5 && j < 2) { q = reflect(q, n); continue; } // thrown back inside
      let in2 = pr_env(pr_out(c, reflect(q, n)));
      col += thr * in2 * .10;
      if (dot(o, o) < .5) { q = reflect(q, n); } else { q = o; }
      break;
    }
    let nd = pr_out(c, q);
    spread += nd - rd;
    ro = c.o + pr_out(c, p);
    rd = nd;
    skip = b.id;
  }
  // down to the light behind, each colour by its own way
  let z = (ro.z + 1.1);
  let inside = skip >= 0.;
  let base = (ro.xy + rd.xy / max(-rd.z, .15) * z) / vec2f(ax, 1.) * .62;
  for (var m = 0; m < three; m++) {
    let w = pr_back(base + spread.xy * .07 * f32(m - 1), select(px, px * 2.5, inside));
    if (!inside) { col += w; break; }
    let a = dot(w, vec3f(.4));
    col += thr * select(select(g.c2.rgb * a * 1.7, w * .9, m == 1), g.c1.rgb * a * 1.7, m == 0);
  }
  col *= (1. + .5 * g.bass) * (.6 + .4 * g.f.w);
  let l = max(col.r, max(col.g, col.b)) + 1e-5;
  let v = (1. - exp(-l * 1.2)) * 1.25 * (1. - .55 * exp(-dot(s * vec2f(1.5, 3.), s * vec2f(1.5, 3.))));
  return g.c0.rgb * .7 + mix(col / l, g.ink.rgb, smoothstep(1.6, 5., l) * .6) * v;
}

//# Satin
// Satin (Mesh until 19 Dec): the mood's colours as heavy liquid silk. Nine sheets lie over one another, each with a long flowing hem; the hems
// wander, meet and cross, so the colours fold through one another. A sheet is a height field: its rolled hem, pleats that
// run along it and fan out and in, a broad swell. Its slope takes a satin light; each hem throws a soft shadow below.
const MS_TAU = 6.2831853;
fn ms_ph(r: f32) -> f32 { return MS_TAU * fract(g.time * r); } // (turns a second, wrapped: exact after hours)
fn ms_saw(u: f32, k: f32) -> f32 { return atan2(k * sin(u), 1. - k * cos(u)); }
fn ms_hem(x: f32, i: f32) -> f32 { // where sheet i's hem runs
  return -1.08 + i * .235 + .2 * sin(x * 2.1 + ms_ph(.022) + i * .33) + .1 * sin(x * 3.7 - ms_ph(.031) + i * 1.15)
    + .075 * sin(x * 1.3 + ms_ph(.041) + i * 2.4);
}
fn ms_h(x: f32, v: f32, i: f32) -> f32 { // sheet i's height, v in from its hem
  let fan = 1. + .55 * sin(x * 1.9 + i * 1.7 + ms_ph(.019));
  let u = v * 19. * fan + 1.5 * sin(x * 1.6 + i * 2.1 - ms_ph(.033)) + ms_ph(.053) + i * 2.;
  let a = .5 + .5 * sin(x * 1.5 + v * 3. + i * 3.1 + ms_ph(.027));
  var y = ms_saw(u, .72) * .034 * (.3 + a) / fan;
  y += .05 * sin(v * 8. - x * 3.1 + i * 1.3 + ms_ph(.037)) + .02 * sin(v * 5. + x * 7.3 + i * 4. - ms_ph(.045));
  return y - .05 * exp(-max(v, 0.) * 34.); // the hem rolls under
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p0 = uv / g.f.x;
  let p = mat2x2f(.891, .454, -.454, .891) * p0 * (.94 + .06 * g.f.x);
  let px = 1. / g.bres.y;
  let e = .0015;
  let la = ms_ph(.017);
  let L = normalize(vec3f(.35 * sin(la), -.8 + .2 * cos(la), .75));
  let hv = normalize(L + vec3f(0., 0., 1.));
  var col = g.c0.rgb * .5;
  for (var k = 0; k < 9; k++) {
    let i = f32(k);
    let y = ms_hem(p.x, i);
    let sl = (ms_hem(p.x + e, i) - ms_hem(p.x - e, i)) / (2. * e);
    let v = p.y - y;
    let d = v / sqrt(1. + sl * sl); // the true way to the hem
    col *= 1. - .82 * exp(min(d, 0.) * 15.); // its shadow on what lies under
    if (d < -px) { continue; }
    let gv = (ms_h(p.x, v + e, i) - ms_h(p.x, v - e, i)) / (2. * e);
    let gx = (ms_h(p.x + e, v, i) - ms_h(p.x - e, v, i)) / (2. * e) - gv * sl;
    let N = normalize(vec3f(-vec2f(gx, gv) * 1.15, 1.));
    let m = smoothstep(.1, .9, .5 + .5 * sin(i * 2.15 + p.x * 1.7 + v * 2.6 + ms_ph(.029)));
    let tint = mix(g.c1.rgb, g.c2.rgb, m);
    let dif = max(dot(N, L), 0.);
    let s = max(dot(N, hv), 0.);
    let far = exp(-max(d, 0.) * 2.6); // into the dark, under the next
    var c = mix(g.c0.rgb * .5, mix(tint * tint * .8, tint, dif * dif), .12 + .98 * dif * dif) * (.25 + .85 * far);
    c += mix(tint, g.ink.rgb, .2) * pow(s, 12.) * .26 * far * g.f.w;
    c += mix(tint, g.ink.rgb, .7) * pow(s, 70.) * .42 * far * g.f.w;
    col = mix(col, c, smoothstep(-px, px, d));
  }
  let mid = length(p0 * vec2f(.75 / min(g.bres.x / g.bres.y, 1.), 1.15));
  return col * mix(.46, 1.14, smoothstep(.1, .66, mid)) * (1. + .3 * g.bass);
}

//# Julia
// Julia: inside a Julia set, close by the eye of one of its great spirals, whose arms fill the window, each lump of an
// arm a spiral again. The seed is given by how the map turns about that eye (so there is always one, whatever the seed),
// and that turn wanders: arms split, join and unroll. Light from the distance to the set (filaments a pixel wide or
// more), relief from its slope, colour from the smooth escape time, fine veins from the orbit's nearest pass to a cross.
const JL_TAU = 6.2831853;
fn jl_ph(r: f32) -> f32 { return JL_TAU * fract(g.time * r); }
fn jl_mul(a: vec2f, b: vec2f) -> vec2f { return vec2f(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
fn jl_one(z0: vec2f, lam: vec2f, px: f32, an: f32) -> vec4f { // (w: pixels to the set)
  let c = .5 * lam - .25 * jl_mul(lam, lam);
  var z = z0;
  var dz = vec2f(1., 0.);
  var m2 = 0.;
  var k = 0.;
  var trap = 1e3;
  var eye = 1e3;
  var esc = false;
  let top = 90. + 14. * g.qf;
  for (var i = 0; i < 132; i++) {
    if (k >= top) { break; }
    dz = 2. * jl_mul(z, dz);
    z = jl_mul(z, z) + c;
    m2 = dot(z, z);
    k += 1.;
    if (m2 > 1e5) { esc = true; break; }
    if (m2 < 4.) {
      let w = jl_mul(z - .5 * lam, vec2f(.8, .6));
      trap = min(trap, min(abs(w.x), abs(w.y)) + .02 * k / (k + 8.));
    }
    eye = min(eye, m2);
    let dd = dot(dz, dz);
    if (dd > 1e32 || (dd < 1e-5 && k > 24.)) { break; } // (too fine to see, or drawn in for good: inside)
  }
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let ink = g.ink.rgb;
  // inside, and where the arms are too dense to tell from it: a dark body with light deep in it, round the orbit's heart
  let hr = sqrt(eye);
  let inner = C2 * C2 * .05 + mix(C2 * mix(C2, vec3f(1.), .2), C1, exp(-hr * 16.)) * (exp(-hr * 8.) * .36 + exp(-hr * 24.) * .34);
  if (!esc) { return vec4f(g.c0.rgb * .5 + inner, 9.); }
  let lm = .5 * log(m2);
  let d = sqrt(m2) * lm / max(length(dz), 1e-12) / (px * g.bres.y); // the distance to the set, in window heights
  let mu = k - log2(lm / 5.75);
  let dp = d * g.bres.y;
  let keep = smoothstep(.3, 4., dp); // (where the colours turn faster than the pixels, their mean)
  let wv = .5 + .5 * cos(mu * .42 - jl_ph(.05)) * keep;
  let tint = mix(C2, C1, smoothstep(.15, .85, .5 + .5 * sin(mu * .085 + jl_ph(.02))));
  // relief: the slope of the escape time, as a direction, under a low light
  let u = jl_mul(z, vec2f(dz.x, -dz.y));
  let nd = u / max(length(u), 1e-20);
  let rel = .5 + .5 * dot(nd, vec2f(cos(an + 2.2), sin(an + 2.2))) * keep;
  let sat = tint * mix(tint, vec3f(1.), .25); // (its dim tones stay deep, not grey)
  let near = exp(-d * 22.);
  var col = g.c0.rgb * .5;
  // the air between the arms: waves of light folded round them
  col += sat * (.03 + 1.1 * wv * wv * rel * rel) * (.1 + .6 * exp(-d * 11.)) * keep;
  // the arms: lit from inside, hotter the deeper the orbit
  let deep = smoothstep(6., 60., mu);
  col += mix(sat, tint, deep) * near * (.093 + .227 * deep + .3 * rel * rel) * keep * g.f.w;
  col += inner * (1. - keep) * smoothstep(30., 60., mu) + sat * .2 * (1. - keep) * (1. - smoothstep(30., 60., mu));
  // their hems, fine and bright, and the veins
  col += mix(tint, ink, .55) * exp(-dp * dp * .3) * smoothstep(.1, 1.1, dp) * .8 * g.f.w;
  col += mix(tint, ink, .5) * (exp(-trap * 120.) * .8 + exp(-trap * 26.) * .147) * exp(-d * 7.) * keep * (.3 + .7 * rel) * g.f.w;
  return vec4f(min(col, vec3f(1.2)), dp);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  // (from just past a quarter of a turn to just short of a third: four arms, then many, then three, never a closed body)
  let th = 1.815 + .172 * sin(jl_ph(.0045) + .1) + .012 * sin(jl_ph(.0273));
  let lam = (1.05 + .008 * sin(jl_ph(.0133))) * vec2f(cos(th), sin(th)); // the map's turn and growth at the eye
  let zoom = .36 * exp(.35 * sin(jl_ph(.012) + 4.)) * (1. - .04 * g.bass);
  let an = jl_ph(.0045) + .3 * sin(jl_ph(.011));
  let ax = g.bres.x / g.bres.y;
  let p = uv / g.f.x;
  let eye = vec2f(min(.21 * ax, .42), .07);
  let rot = zoom * vec2f(cos(an), sin(an));
  let px = zoom / g.bres.y;
  let o = vec2f(.275, .2) / g.bres.y;
  let one = jl_one(.5 * lam + jl_mul(p - eye + o, rot), lam, px, an);
  var col = one.rgb;
  if (one.w < 4. && one.w > .12) { col = .5 * (col + jl_one(.5 * lam + jl_mul(p - eye - o, rot), lam, px, an).rgb); } // (by a hem: twice)
  let mid = length(p * vec2f(.8 / min(ax, 1.), 1.2));
  return col * mix(.46, 1.1, smoothstep(.06, .5, mid)) * (1. + .3 * g.bass);
}

