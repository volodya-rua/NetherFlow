// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The backgrounds (the page's fxSource, scene by scene, line by line): each begins at a line "//# " and its name, and
// is made into a program of its own the first time it's shown — head.wgsl before it, tail.wgsl after (which darkens the
// corners and adds the beat's breath of light). uv: from the middle, a screen's height 1 unit, times the mood's zoom;
// t: the slow clock; g.time: the quick one; g.bass: the Background beat (0 while it's off); g.mid and g.high: 0 for a
// backdrop, as on the page. In the page's order.

//# Rings
// Rings: ripples spreading from the middle, pushed out by the bass, over a floor that brightens and darkens under each
// one; a second, slower set from a point wandering round the middle crosses them, a bright knot where two crests meet
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let p = uv / g.f.x;
  let r = length(p);
  let a = atan2(p.y, p.x);
  let wob = (fbm(vec2f(cos(a), sin(a)) * 1.6 + t * 1.5) - .5) * .22 * smoothstep(.05, .45, r); // calm in the middle
  let ph = (r + wob) * 28. - t * 40. * (1. + g.bass * .5);
  let q = p - vec2f(sin(t * .7), cos(t * .53)) * .5; // (the second set's centre)
  let r2 = length(q);
  let ph2 = r2 * 19. - t * 27.;
  let e1 = exp(-r * 1.1);
  let e2 = exp(-r2 * 1.7) * .6;
  // the water's slope, lit from above left: the floor under it (bent by it) lighter on one side of a ripple, darker on the other
  let gr = cos(ph) * e1 * p / max(r, 1e-3) + cos(ph2) * e2 * q / max(r2, 1e-3);
  let lit = dot(gr, vec2f(-.6, .8));
  let fl = fbm(p * 2.2 + gr * .12 + t * .4);
  var col = g.c0.rgb * (.8 + .35 * lit) + mix(C2, C1, fl) * fl * fl * .14 * (1. + .7 * lit);
  let s1 = max(sin(ph), 0.);
  col += mix(C1, C2, .5 + .5 * sin(r * 4. - t * 6.)) * pow(s1, 6.) * exp(-r * 1.2) * (.35 + g.bass) * g.f.w;
  col += mix(C1, g.ink.rgb, .55) * pow(s1, 70.) * e1 * (.3 + g.kick * .5) * g.f.w; // (each crest's hairline)
  col += mix(C2, C1, .4) * pow(max(sin(ph2), 0.), 8.) * e2 * .35 * g.f.w;
  col += mix(C1, g.ink.rgb, .45) * pow(max((sin(ph) * e1 + sin(ph2) * e2) / 1.6, 0.), 6.) * .7 * g.f.w; // (the knots)
  col += C1 * exp(-r * 4.5) * (.12 + g.bass * .5);
  return col;
}

//# Silk
// Silk: a sheet of satin rippling in a slow breeze, lit as cloth: the light slides along its folds in a long satin
// sheen, its colour turning with the way each fold faces; the bass sends a shiver through it
fn skH(p: vec2f, t: f32) -> f32 {
  return sin(p.x * 2.1 + sin(p.y * 1.3 + t * 2.) * 1.6 + t * 1.4) + .6 * sin(p.y * 3.1 - p.x * .8 + t * 1.7) + .35 * sin(p.x * 1.1 - p.y * 1.7 + t * 1.1 + sin(p.x * .7 + p.y * .4 + t) * 1.4) + .12 * (1. + 2. * g.bass) * sin(p.x * 5.3 + p.y * 2.2 - t * 5.);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p = uv * 1.9;
  let e = .01;
  let f0 = skH(p, t);
  let dx = (skH(p + vec2f(e, 0.), t) - f0) / e;
  let dy = (skH(p + vec2f(0., e), t) - f0) / e;
  let n = normalize(vec3f(-dx * .4, -dy * .4, 1.));
  let L = normalize(vec3f(.6 * cos(t * .8), .45 + .25 * sin(t * .6), .65));
  let H = normalize(L + vec3f(0., 0., 1.));
  let dif = max(dot(n, L), 0.);
  // satin: the highlight drawn out along the threads, which run along the folds
  let th = normalize(vec3f(-dy, dx, 0.) + vec3f(1e-4, 0., 0.));
  let tH = dot(th, H);
  let sheen = mix(1., pow(max(1. - tH * tH, 0.), 4.), smoothstep(0., .8, length(vec2f(dx, dy)))) * pow(max(dot(n, H), 0.), 7.); // (on a flat crest, no thread way)
  let rim = pow(1. - n.z, 1.5);
  let base = mix(g.c1.rgb, g.c2.rgb, .5 + .5 * sin(f0 * .7 + t + n.x * 2.5));
  let sh = .5 + .5 * sin(f0 * 2.2); // (the folds' own rhythm of light and shade, as before)
  var col = g.c0.rgb * (.5 + .5 * dif) + base * (.06 + .3 * dif * dif) * (.5 + sh);
  col += mix(base, g.ink.rgb, .4) * sheen * .4 * g.f.w + mix(g.c2.rgb, g.c1.rgb, .5 + .5 * n.y) * rim * .4 * g.f.w;
  col *= .6 + .4 * smoothstep(-1.6, 1.4, f0); // deeper in the troughs
  return col;
}

//# Kaleido
// Kaleido: a slowly turning kaleidoscope, its mirrored glass shifting colors
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let p = uv / g.f.x;
  let r = length(p);
  let seg = 6.2832 / 8.;
  let a = abs(fmod(atan2(p.y, p.x) + t * .5, seg) - seg * .5); // eight mirrored wedges
  let k = vec2f(cos(a), sin(a)) * r;
  let f = fbm(k * 3. + vec2f(t * 1.5, -t));
  let f2 = fbm(k * 6. - t * 2. + f * 2.);
  let edge = pow(1. - abs(f2 - .5) * 2., 14.);
  var col = mix(g.c0.rgb, mix(C1, C2, f), smoothstep(.4, .85, f) * .45) + mix(C1, vec3f(1.), .5) * edge * .3 * g.f.w + C2 * pow(f2, 4.) * .2;
  col *= (1. - smoothstep(.15, 1.25, r)) * .8 + .2;
  return col;
}

//# Gyroid
// Gyroid: drifting through a glowing lattice of endlessly curving tunnels (ray-marched), light sliding along it
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let ro = vec3f(0., 0., t * 6.);
  var rd = normalize(vec3f(uv / g.f.x, 1.));
  let cs = cos(t * .3);
  let sn = sin(t * .3);
  rd = vec3f(mat2x2f(cs, -sn, sn, cs) * rd.xy, rd.z);
  var d = 0.;
  var glow = 0.;
  var hit = 0.;
  for (var i = 0; i < 56; i++) {
    let q = ro + rd * d;
    let gy = abs(dot(sin(q * 1.3), cos(q.zxy * 1.3))) / 1.3 - .05;
    glow += exp(-max(gy, 0.) * 18.) * .03 * exp(-d * .08);
    if (gy < .003) { hit = 1.; break; }
    if (d > 16.) { break; }
    d += max(gy * .75, .03);
  }
  let fog = exp(-d * .14);
  let q = ro + rd * d;
  let bands = .5 + .5 * sin(q.z * 2. + q.x * 1.5);
  return g.c0.rgb + mix(C2, C1, fog) * glow * .9 * g.f.w + hit * fog * fog * mix(C2, C1, bands) * .16 + mix(C1, vec3f(1.), .5) * pow(bands, 20.) * hit * fog * .35;
}

//# Fractal
// Fractal: a kaleidoscopic fractal, six-fold mirrored, folding in on itself without end, slowly turning and breathing
// with the bass; glowing filaments with a white-hot thread down each, jewelled rings, and a larger, dimmer copy turning
// the other way far behind it
fn frFold(p: vec2f, t: f32, k: f32) -> vec3f { // (how much glow, the nearest filament, the nearest ring)
  let r = length(p);
  let seg = 6.2832 / 6.;
  let a = abs(fmod(atan2(p.y, p.x) + t * .3 * k, seg) - seg * .5);
  var z = vec2f(cos(a), sin(a)) * r * (1.6 + .3 * sin(t * .5) + g.bass * .1);
  var acc = 0.;
  var lm = 0.;
  var trap = 9.;
  var ring = 9.;
  for (var i = 0; i < 9; i++) {
    z = abs(z) / max(dot(z, z), .03) - vec2f(.92 + .06 * sin(t * .7 * k), .48 + .05 * cos(t * .5)); // the fold
    let m = length(z);
    acc += exp(-abs(m - lm) * 3.);
    trap = min(trap, abs(z.y));
    ring = min(ring, abs(m - .75));
    lm = m;
  }
  return vec3f(acc / 9., trap, ring);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let p = uv / g.f.x;
  let r = length(p);
  let w = g.f.w;
  let b = frFold(p * 2.3, t + 7., -1.); // (the copy far behind)
  var col = g.c0.rgb + mix(C2, C1, .3) * pow(b.x, 2.5) * .22 * w + mix(C2, g.ink.rgb, .2) * exp(-b.y * 30.) * .07 * w;
  let f = frFold(p, t, 1.);
  col *= 1. - .5 * pow(f.x, 2.); // (the near filaments hide what's behind)
  col += mix(C2, C1, f.x) * pow(f.x, 2.5) * .7 * w + mix(C1, g.ink.rgb, .5) * exp(-f.y * 18.) * .35 * w; // glowing filaments
  col += mix(C1, g.ink.rgb, .8) * exp(-f.y * 80.) * .22 * w; // (their white-hot threads)
  col += mix(C2, g.ink.rgb, .35) * exp(-f.z * 45.) * (.12 + g.kick * .2) * w; // (the rings)
  col *= (1. - smoothstep(.1, 1.3, r)) * .8 + .2;
  return col;
}

//# Carving
// Carving (Crystal until 19 Dec; it looks carved, not grown): a slice through a Mandelbox — box folds and sphere folds,
// again and again — cut into glowing ice: its grooves lit in relief by a slowly circling light, glinting, glowing from inside
fn cvDE(p: vec2f, sc: f32) -> vec2f { // (how far to the box, the orbit's trap)
  var dr = 1.;
  var trap = 9.;
  var z = p;
  for (var i = 0; i < 10; i++) {
    z = clamp(z, vec2f(-1.), vec2f(1.)) * 2. - z;
    let r2 = dot(z, z);
    if (r2 < .25) { z *= 4.; dr *= 4.; } else if (r2 < 1.) { z /= r2; dr /= r2; }
    z = z * sc + p;
    dr = dr * abs(sc) + 1.;
    trap = min(trap, abs(r2 - .6));
  }
  return vec2f(length(z) / abs(dr), trap);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  var p = uv / g.f.x * 2.3;
  let cs = cos(t * .1);
  let sn = sin(t * .1);
  p = mat2x2f(cs, -sn, sn, cs) * p + vec2f(sin(t * .13), cos(t * .11)) * 1.2;
  let sc = -1.9 + .18 * sin(t * .35);
  let e = .004;
  let o = cvDE(p, sc);
  let d = o.x;
  // the relief: the surface stands where the box isn't, cut down into its grooves (by the distance's log: every size of groove)
  let hh = smoothstep(0., .02, d);
  let h0 = log(max(d, 1e-6));
  let n = normalize(vec3f(h0 - log(max(cvDE(p + vec2f(e, 0.), sc).x, 1e-6)), h0 - log(max(cvDE(p + vec2f(0., e), sc).x, 1e-6)), .35));
  let L = normalize(vec3f(cos(t * .9), sin(t * .9), .7));
  let dif = dot(n, L);
  let spec = pow(max(dot(reflect(vec3f(0., 0., -1.), n), L), 0.), 30.);
  let ice = mix(C2, C1, exp(-o.y * 4.));
  let sh = clamp(.55 + .65 * dif, .15, 1.4); // (lit on the light's side of each groove, shaded on the other)
  var col = g.c0.rgb * (.7 + .4 * dif) + ice * (1. - hh) * .06 * sh * g.f.w;
  col += ice * exp(-d * 80.) * (.16 + g.bass * .2) * sh * g.f.w + mix(C1, g.ink.rgb, .6) * exp(-d * 300.) * (.34 + g.kick * .25) * g.f.w;
  col += mix(C1, g.ink.rgb, .7) * spec * .3 * g.f.w; // (glints on the cut edges)
  col += mix(C2, C1, .5) * exp(-o.y * 30.) * hh * .05 * g.f.w; // (the ice's inner veins under the surface)
  col *= (1. - smoothstep(.1, 1.3, length(uv / g.f.x))) * .8 + .2;
  return col;
}

//# Cosmos
// Cosmos: flying through a nebula grown from a folding fractal (Star Nest style): glowing gas at every depth, dark dust
// lanes winding through it, and stars streaming past — real points, small and faint far off,
// brighter as they near. Near gas takes the second colour, far gas the accent; the beat lights the gas from
// inside and makes the stars flare. More depth on better qualities.
fn cosStars(p: vec2f, T: f32) -> vec3f { // (stars in 6 sheets coming toward us, each its own cells: x light, y how near)
  var o = vec3f(0.);
  for (var l = 0; l < 6; l++) {
    let fl = f32(l);
    let z = fract(fl / 6. + T); // (0 far off, 1 at us)
    let sc = mix(26., 1.6, z);
    let q = p * sc + vec2f(fl * 17.3, fl * 9.1);
    let id = floor(q);
    let rn = hl(id + fl * 61.);
    let sp = vec2f(hl(id + 3.7), hl(id + 8.1)) * .7 + .15;
    let d = length(fract(q) - sp);
    let sz = min(mix(.012, .03, z * z), .0035 * sc); // (a near star stays a point, a few pixels at most: never a blurred disc)
    let tw = .75 + .25 * sin(g.time * (2. + rn * 4.) + rn * 50.);
    let b = step(.55, rn) * smoothstep(0., .25, z) * (1. - smoothstep(.85, 1., z)) * tw;
    o.x += b * smoothstep(sz, 0., d) * smoothstep(sz, 0., d) * 1.4;
    o.y += b * z * smoothstep(sz * 2., 0., d);
  }
  return o;
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p = uv / g.f.x;
  var dir = normalize(vec3f(p * .8, 1.));
  let eye = vec3f(1. + t * .1, .5 + t * .06, -1.5 + t * .25);
  let a1 = t * .05;
  let a2 = .5 + t * .03;
  let xz = mat2x2f(cos(a1), -sin(a1), sin(a1), cos(a1)) * dir.xz;
  dir = vec3f(xz.x, dir.y, xz.y);
  let xy = mat2x2f(cos(a2), -sin(a2), sin(a2), cos(a2)) * dir.xy;
  dir = vec3f(xy.x, xy.y, dir.z);
  var st = .1;
  var dim = 1.;
  var v = vec3f(0.);
  let steps = 12. + g.qf * 2.;
  for (var r = 0; r < 18; r++) {
    if (f32(r) >= steps) { break; }
    var q = eye + st * dir * .5;
    q = abs(vec3f(.85) - (q - 1.7 * floor(q / 1.7)));
    var pa = 0.;
    var a = 0.;
    for (var i = 0; i < 15; i++) {
      q = abs(q) / dot(q, q) - .53;
      a += abs(length(q) - pa);
      pa = length(q);
    }
    let dm = max(0., .3 - a * a * .001);
    a *= a * a;
    if (r > 5) { dim *= 1. - dm; }
    v += vec3f(st, st * st, st * st * st * st) * a * .0015 * dim;
    dim *= .74;
    st += .15;
  }
  v *= .01 * (1. + g.bass * .5 + g.kick * .25);
  let lum = v.r + v.g + v.b;
  let near = clamp(v.b / (lum + 1e-4) * 1.6, 0., 1.);
  // dust: dark lanes winding across the gas, slowly turning
  let dust = smoothstep(.35, .7, fbm(p * 2.2 + vec2f(t * .4, -t * .25) + fbm(p * 1.3 - t * .2) * 1.4));
  // (its light on a log scale, so the brightest clouds keep their shape inside instead of burning out flat)
  let lg = log2(1. + lum * 2.);
  var gas = mix(g.c2.rgb, g.c1.rgb, near) * (1. - exp(-lg * 1.6)) * .6;
  gas *= 1. - dust * .55;
  var col = g.c0.rgb + gas * g.f.w;
  col += mix(g.c1.rgb, vec3f(1.), .7) * smoothstep(1.2, 4.5, lg) * (.25 + .25 * smoothstep(3., 7., lg)) * g.f.w;
  // the stars streaming out past us (brighter on the kick)
  let s = cosStars(p, g.time * .035);
  col += mix(mix(g.c2.rgb, g.c1.rgb, .5), vec3f(1.), .45 + .45 * s.y) * s.x * (.75 + g.kick * .5) * (1. - dust * .5);
  return col;
}

//# Ribbons
// Ribbons: bands of silk twisting through the dark in slow motion, eight of them one behind another — the far ones dim
// and soft, the near ones bright. Each is lit from above: a sheen runs along it as it turns, fine threads show in its
// weave, its edges glow, and where it turns edge-on it flares into a bright seam. The bass lifts their waves, the kick
// sends a flash of light down the seams.
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p = uv / g.f.x;
  var col = g.c0.rgb;
  let amp = 1. + g.bass * .35;
  for (var i = 0; i < 8; i++) {
    let fi = f32(i);
    let dep = fi / 7.; // (0 far, 1 near)
    let x = p.x * (1. + fi * .1) + fi * 1.9;
    let y0 = (sin(x * 1.25 + t * (3. + fi * .4) + fi) * .2 + sin(x * .6 - t * 2. + fi * 2.3) * .16 + sin(x * 3.1 + t * 5. + fi * 4.1) * .025) * amp + (fi - 3.5) * .06;
    let tw = cos(x * 2.3 - t * (4. + fi * .5) + fi * 1.4); // the twist: edge-on, it's thin
    let w = (.01 + .1 * abs(tw)) * (.7 + .5 * dep);
    let dy = p.y - y0;
    let d = abs(dy);
    let side = dy / w * sign(tw); // (-1 to 1 across it, flipped as it turns over)
    let k = mix(g.c2.rgb, g.c1.rgb, fract(dep * .8 + sin(x * .4 + t + fi) * .15));
    let soft = mix(.012, .003, dep); // (the far ones out of focus)
    let body = 1. - smoothstep(w - soft, w, d);
    // the light from above across it: brighter toward its lit edge, a sheen sliding along as it turns
    let shade = .45 + .55 * (side * .5 + .5);
    let sheen = pow(max(0., sin(x * 1.7 - t * 6. + fi * 2.) * (side * .5 + .5)), 6.) * abs(tw);
    let threads = .85 + .15 * sin(side * 18. + x * 2.);
    let rim = exp(-abs(d - w) / (soft * .5 + .0015));
    let seam = exp(-d * 120.) * pow(1. - abs(tw), 6.) * (1. + g.kick * 1.5);
    let lit = .35 + .65 * dep;
    col += (k * body * (.05 + .13 * abs(tw)) * shade * threads * lit
          + mix(k, vec3f(1.), .6) * body * sheen * .35 * lit
          + k * rim * (.18 + .35 * abs(tw)) * lit
          + mix(k, vec3f(1.), .55) * seam * .65 * lit
          + k * exp(-d * mix(10., 22., dep)) * .04 * lit) * g.f.w;
  }
  return col;
}

//# Synapse
// (the page's h() of a cell, here from whole numbers alone — head.wgsl's hl: a node must come out the very same from
// every cell that draws a wire to it, which the sine's hash doesn't promise once a compiler has rearranged its sum)
fn hc(c: vec2f, k: f32) -> f32 { return hl(c + vec2f(k * 37., k * 91.)); }
// a web of nodes, each wired to some of its neighbours: x the wires, y the signals running along them (each trailing a
// fading tail), z the nodes
// (its four numbers, hc(c, 0) to hc(c, 3) bit for bit: the two multiplications they share worked out once — 10 for 16.
// The constants added: hl's two multipliers, times 37 and 91 for each of 1, 2 and 3, as whole numbers wrap)
fn node(c: vec2f, t: f32) -> vec2f {
  let q = vec2u(vec2i(c));
  var x = (q.x * 1597334677u + vec4u(0u, 3266808201u, 2238649106u, 1210490011u)) ^ (q.y * 3812015801u + vec4u(0u, 3296054211u, 2297141126u, 1298228041u));
  x = (x ^ (x >> vec4u(16u))) * 2246822519u;
  x = (x ^ (x >> vec4u(13u))) * 3266489917u;
  x = x ^ (x >> vec4u(16u));
  let v = vec4f(x >> vec4u(8u)) * (1. / 16777216.);
  return c + .5 + .36 * sin(v.xy * 6.2832 + t * vec2f(2. + v.z, 1.7 + v.w));
}
fn web(p: vec2f, t: f32, T: f32, fire: f32) -> vec3f {
  let id = floor(p);
  // (the 16 nodes the 3 × 3 cells round p are wired to, each worked out once — not once for every wire that ends there:
  // cell id + (i, j)'s at nd[(j + 1) * 4 + i + 1])
  var nd: array<vec2f, 16>;
  for (var j = 0; j < 4; j++) {
    for (var i = 0; i < 4; i++) {
      nd[j * 4 + i] = node(id + vec2f(f32(i - 1), f32(j - 1)), t);
    }
  }
  var o = vec3f(0.);
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let c = id + vec2f(f32(i), f32(j));
      let at = (j + 1) * 4 + i + 1;
      let a = nd[at];
      let dn = length(p - a);
      // a node: a hot core, a halo, each breathing at its own pace (and all on the kick)
      let br = .75 + .25 * sin(T * (1.5 + hc(c, 5.) * 2.) + hc(c, 6.) * 6.2832) + g.kick * .5;
      o.z += (exp(-dn * 30.) * 1.2 + .25 * exp(-dn * 8.)) * br;
      for (var k = 0; k < 3; k++) {
        let fk = f32(k);
        let on = step(.3, hc(c, 4. + fk)); // (not every pair is wired)
        if (on == 0.) { continue; } // (and one that isn't adds nothing: passed by)
        let b = nd[at + select(0, 1, k != 1) + select(0, 4, k != 0)]; // (to the right, above, and across)
        let pa = p - a;
        let ba = b - a;
        let u = clamp(dot(pa, ba) / dot(ba, ba), 0., 1.);
        let d = length(pa - ba * u);
        o.x += exp(-d * 95.) + .12 * exp(-d * 16.);
        let sg = step(.55 - fire, hc(c, 13. + fk));
        if (sg == 0.) { continue; } // (no signal on it now: nothing more to add)
        let sp = fract(T * (.25 + .35 * hc(c, 7. + fk)) + hc(c, 10. + fk)); // a signal on its way along it
        o.y += exp(-length(p - mix(a, b, sp)) * 38.);
        let behind = sp - u; // (its tail: the wire it has just run along, lit and fading)
        o.y += step(0., behind) * exp(-behind * 7.) * exp(-d * 110.) * .6;
      }
    }
  }
  return o;
}
// Synapse: a web of nerve cells, each a glowing node wired to some of its neighbours by fine filaments; signals race
// along them trailing light (more on the beat), the nodes breathing; behind, a second web, dimmer and slower, and a
// third farther still on the best qualities, all in a faint glowing haze
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let p = uv / g.f.x;
  let haze = fbm(p * 1.6 + vec2f(t * .3, -t * .2));
  var col = g.c0.rgb + mix(C2, C1, haze) * smoothstep(.3, .8, haze) * .07 * (1. + g.bass * .6) * g.f.w;
  if (g.qf > 1.5) {
    let w3 = web(p * 14. + vec2f(t * .25, t * .1) + 41., t * .5, g.time * .6, g.bass * .3);
    col += (C2 * w3.x * .03 + C1 * w3.y * .1 + C2 * w3.z * .07) * g.f.w;
  }
  if (g.qf > .5) {
    let w2 = web(p * 8.5 + vec2f(t * .45, -t * .2) + 17., t * .7, g.time * .8, g.bass * .4);
    col += (C2 * w2.x * .07 + mix(C1, C2, .3) * w2.y * .3 + C2 * w2.z * .17) * g.f.w;
  }
  let w1 = web(p * 4.2 + vec2f(t * .9, t * .4), t, g.time, g.bass * .5);
  col += (C2 * w1.x * .17 + mix(C1, vec3f(1.), .45) * w1.y * .75 + mix(C1, C2, .3) * w1.z * .45) * g.f.w;
  col += mix(C1, vec3f(1.), .7) * pow(min(w1.z * .5, 1.), 3.) * .35 * g.f.w; // (the near nodes' hot hearts)
  return col;
}

//# Ridges
// Ridges: rows of thin glowing lines one behind another, rising into peaks in the middle, coming slowly toward us — a
// new row rising out of the haze far off as the nearest passes below. The bass lifts the peaks, which run hotter
// toward white; each row's dark ground hides the rows behind and holds a faint glow of its own line; over the farthest
// row a low glow.
fn ridgeY(p: vec2f, t: f32, k: f32, u: f32) -> vec2f { // (row k's line over p.x, u rows from the back: y, and its peak's height)
  let y0 = .46 - u * .034;
  let env = exp(-p.x * p.x * 7.);
  let hg = (n(vec2f(p.x * 4. + k * 7.1, k * 1.7 + t * 3.)) * .7 + n(vec2f(p.x * 11. - k * 3.3, t * 5. + k)) * .3 - .32) * env * (.16 + g.bass * .16 + g.mid * .05);
  let pk = max(hg, 0.);
  return vec2f(y0 + pk + env * .012 * sin(p.x * 30. + k + t * 9.) * g.high, pk);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C0 = g.c0.rgb;
  let p = uv / g.f.x;
  let px = 1.3 / g.bres.y * g.f.x;
  let S = t * 4.; // (how many rows have come forward)
  let fr = fract(S);
  let k0 = floor(S);
  // (the frontmost row whose ground hides p found first, from the front: every row behind it is hidden, so it isn't
  // worked out at all)
  var yls: array<vec2f, 29>;
  var front = 0;
  var hid = false;
  for (var i = 28; i >= 0; i--) {
    yls[i] = ridgeY(p, t, fmod(f32(i) - k0, 256.), f32(i) + fr); // (a row's own number, kept small: it stays the same for its whole life)
    if (p.y < yls[i].x) { front = i; hid = true; break; }
  }
  var col = C0;
  // (the farthest row just rising hides the sky only as it comes up out of the haze)
  var sky = 1.;
  if (hid) { sky = select(0., 1. - smoothstep(0., 1.5, fr), front == 0); }
  if (sky > 0.) { // the sky over the farthest row: a low glow
    col += mix(g.c2.rgb, g.c1.rgb, .3) * exp(-(p.y - .46) * 9.) * .12 * sky * g.f.w;
  }
  for (var i = front; i < 29; i++) {
    let fi = f32(i) + fr;
    let dep = fi / 28.; // (0 far, 1 near)
    let env = exp(-p.x * p.x * 7.);
    let yl = yls[i].x;
    let pk = yls[i].y;
    let dd = p.y - yl;
    let ln = px * px / (dd * dd + px * px);
    let k = mix(mix(g.c1.rgb, g.c2.rgb, dep), vec3f(1.), clamp(pk * 3., 0., .6)); // (the peaks run hot)
    let fade = smoothstep(0., 1.5, fi) * (1. - smoothstep(.55, 1.35, abs(p.x))) * (.55 + env * .45) * (.3 + .7 * dep);
    col += k * (ln * (.7 + pk * 2.) + exp(-abs(dd) * 70.) * .08 * (1. + g.kick)) * fade * g.f.w; // (the rows behind fainter)
    if (i == front && hid) { col += k * exp(dd * 14.) * .05 * fade * g.f.w; } // (its own ground, lit faintly from its line)
  }
  return col;
}

//# Rosette
// Rosette: rings of glowing line, each a curve looping round the middle (a rose: its radius rising and falling k times
// a turn), turning at their own pace. The bass swells them, the mids change their loops.
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let p = uv / g.f.x;
  let r = length(p);
  let a = atan2(p.y, p.x);
  let px = 1.4 / g.bres.y * g.f.x;
  var col = g.c0.rgb;
  let rings = 9. + min(g.qf, 2.) * 2.;
  for (var i = 0; i < 13; i++) {
    let fi = f32(i);
    if (fi >= rings) { break; }
    let k = 3. + fmod(fi * 2., 7.);
    let sp = (fmod(fi, 2.) * 2. - 1.) * (.4 + fi * .07);
    let ph = k * a + t * sp * 6. + fi;
    let base = (.1 + fi * .042) * (1. + g.bass * .1);
    let wob = (.16 + g.mid * .07) * cos(ph);
    let rr = base * (1. + wob);
    let dd = abs(r - rr);
    let ln = px * px / (dd * dd + px * px);
    let kc = mix(C1, C2, fi / max(rings - 1., 1.));
    col += kc * (ln * .62 + exp(-dd * 55.) * .05) * g.f.w;
  }
  return col;
}

//# Gradient
// Gradient: plain and still, in the mood's colours (the page's CSS, not its shader: a line at 160 degrees - down and a
// little to the right - from a quarter of the first accent, to the page's own colour 55 % of the way, to a fifth of the
// second accent). No darker corners, no beat.
const VIG = false;
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let R = g.bres;
  let C0 = g.c0.rgb;
  let dir = vec2f(sin(2.7925268), cos(2.7925268)); // (160 degrees, with y up)
  let s = clamp(dot(fc - .5 * R, dir) / (abs(R.x * dir.x) + abs(R.y * dir.y)) + .5, 0., 1.);
  let ca = mix(C0, g.c1.rgb, .26);
  let cb = mix(C0, g.c2.rgb, .2);
  return select(mix(C0, cb, (s - .55) / .45), mix(ca, C0, s / .55), s < .55);
}

//# Cover
// Cover: the song's own cover, sharp, in the middle of the stage on a soft shadow; behind it the same cover filling the
// window and more — 1.25 times past filling it, from its middle — read softly (ta: the card's copy of it nearest a
// texel to 14 of the window's px, through a cubic B-spline: a soft blur its shapes and colours read through — 15 Dec,
// the user's word: "make it kinda visible but have a nice blur"; before 1.6 times, a texel to 37 px), deep but in its own colours (the
// lightest toned down most so the words over it read — a pale cover comes out deep —, its colours fuller the paler they
// are), drifting slowly (to 1.18 times its size and
// 8 degrees round and back, swelling with the beat), darker toward the corners; round the window's edge a thin plain
// line in the cover's own colour there. g.pic: 1 the soft cover alone, 2 the sharp one too (tb); g.light: how much the
// sharp one shows (a faint ghost under words, the back a little darker then). A song without a cover: the mood's round
// gradient, the same way.
const VIG = false;
// (a rounded box's signed distance: p from its middle, b its half size, r its corners' radius)
fn rbox(p: vec2f, b: vec2f, r: f32) -> f32 {
  let d = abs(p) - b + r;
  return length(max(d, vec2f(0.))) + min(max(d.x, d.y), 0.) - r;
}
// (ta read through a cubic B-spline: smooth, no seams of its pixels — four of the card's own reads, each two texels'
// weights in one)
fn spline(uv: vec2f) -> vec3f {
  let n = vec2f(textureDimensions(ta));
  let p = uv * n - .5;
  let i = floor(p);
  let f = p - i;
  let f2 = f * f;
  let f3 = f2 * f;
  let w0 = (1. - f) * (1. - f) * (1. - f) / 6.;
  let w1 = (4. - 6. * f2 + 3. * f3) / 6.;
  let w2 = (1. + 3. * f + 3. * f2 - 3. * f3) / 6.;
  let w3 = f3 / 6.;
  let g0 = w0 + w1;
  let g1 = w2 + w3;
  let a = (i - .5 + w1 / g0) / n;
  let b = (i + 1.5 + w3 / g1) / n;
  let top = g0.x * textureSampleLevel(ta, smp, a, 0.).rgb + g1.x * textureSampleLevel(ta, smp, vec2f(b.x, a.y), 0.).rgb;
  let bottom = g0.x * textureSampleLevel(ta, smp, vec2f(a.x, b.y), 0.).rgb + g1.x * textureSampleLevel(ta, smp, b, 0.).rgb;
  return g0.y * top + g1.y * bottom;
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let W = g.res / g.ppp; // (the window in the page's px)
  let q = (fc / g.bres - .5) * vec2f(W.x, -W.y); // (from its middle, y down)
  let a = radians(8.) * g.drift;
  let L = vec2f(q.x * cos(a) + q.y * sin(a), q.y * cos(a) - q.x * sin(a)) / ((1. + .18 * g.drift) * (1. + .07 * g.kick));
  var raw: vec3f;
  if (g.pic > .5) {
    let n = vec2f(textureDimensions(ta));
    let k = max(W.x / n.x, W.y / n.y) * 1.25; // (the page's px to one of the copy's: filling the window, 1.25 times over)
    raw = spline(clamp(L / (k * n) + .5, vec2f(0.), vec2f(1.)));
  } else {
    let B = 1.24 * W;
    let d = length(L + .2 * B) / length(.7 * B); // (circle at 30% 30%, out to the farthest corner)
    raw = select(mix(g.c2.rgb, g.c0.rgb, clamp((d - .6) / .4, 0., 1.)), mix(g.c1.rgb, g.c2.rgb, d / .6), d < .6);
  }
  // deep, in its own colours: the lightest toned down most (white comes out a deep grey, a full red stays bright, so
  // the words over it read), its colours fuller the paler they are; darker still under words
  let l = dot(raw, vec3f(.2126, .7152, .0722));
  var c = raw * (1. / (1. + .9 * l)); // (white .53, mid grey .34: the cover seen through — before .28 and .21)
  let hi = max(max(c.r, c.g), c.b);
  let full = (hi - min(min(c.r, c.g), c.b)) / max(hi, 1e-4);
  c = clamp(mix(vec3f(dot(c, vec3f(.2126, .7152, .0722))), c, 1.2 + .8 * (1. - full)), vec3f(0.), vec3f(1.)) * (.7 + .3 * g.light);
  // darker toward the corners, the middle left as it is
  let v = q / (.5 * W);
  c *= 1. - .4 * smoothstep(.35, 1.45, length(v * vec2f(.85, 1.)));
  // round the window's edge a thin plain line, the cover's own colour there at its fullest, a little lighter
  let m = max(max(raw.r, raw.g), raw.b);
  let lc = mix(clamp(mix(vec3f(l), raw, 1.6), vec3f(0.), vec3f(1.)) / max(m, .2), vec3f(1.), .3);
  let dE = min(.5 * W.x - abs(q.x), .5 * W.y - abs(q.y)) * g.ppp; // (in pixels)
  c = mix(c, lc, .85 * clamp(1.5 * g.ppp + .5 - dE, 0., 1.));
  if (g.pic > 1.5) {
    // the cover itself, in the middle of the stage (58 px from the top, 166 from the bottom: screen.rs' mid) — Side by
    // side's in the middle of its left half (g.side: how far left), as wide as it can be there
    // (a phone's Side by side says its own: -vstep how long, vgo how far under the middle — phone.rs, phone_side)
    let own = g.vstep < 0.;
    let side = max(select(min(.78 * (W.y - 224.), select(.38, .4, g.side > 0.) * W.x), -g.vstep, own), 1.) * (1. + .025 * g.kick);
    let p = q - vec2f(-g.side, select(-54., g.vgo, own));
    let rad = .022 * side;
    // (its shadow: soft and wide, a little below it, deepest close in)
    let ds = rbox(p - vec2f(0., .035 * side), vec2f(.5 * side), rad);
    let sh = exp(-max(ds, 0.) / (.09 * side)) * .62 + exp(-max(ds, 0.) / (.025 * side)) * .2;
    c *= 1. - clamp(sh, 0., .85) * g.light;
    let d = rbox(p, vec2f(.5 * side), rad);
    let px = 1. / g.ppp;
    let inside = clamp(.5 - d * g.ppp, 0., 1.);
    let art = textureSampleLevel(tb, smp, clamp(p / side + .5, vec2f(0.), vec2f(1.)), 0.).rgb;
    // (a hair of light round its edge, as glass catches it)
    let rim = (1. - smoothstep(0., 1.2 * px, abs(d + .6 * px))) * .07;
    c = mix(c, art * (.6 + .4 * g.light), inside * g.light) + rim * g.light;
  }
  return c;
}

//# Pictures
// Pictures: your own (the page's CSS, not its shader: .pic-bg). Each fills the window as an <img> with object-fit: cover
// fills it - over a box three blurs past each edge when it's blurred, so no edge thins out on screen - zooming slowly
// toward a spot of its own (1.02 to 1.12 times, and back); the next fading in over it; dimmed in the page's own colour;
// the whole swelling with the beat. In ta, the app's copies of the two, each made for this window (edges/pictures.rs):
// above, the one it fades in over; below, the one fading in - premultiplied, a picture's clear parts showing the page's
// colour, as the <img>'s own background does. None yet: the mood's gradient at 160 degrees, as Gradient's.
// (f: the one coming in - its spot, its zoom, how far in it's faded; c0.w, c1.w, c2.w: the one under it - its spot and
// zoom, 0 for none; drift: the blur, in the page's px; calm: the dim; kick: the beat)
const VIG = false;
// (a picture's colour at P in its box B, zoomed z times toward o - 0...1 across and down it - from half k of ta)
fn shot(P: vec2f, B: vec2f, o: vec2f, z: f32, k: f32) -> vec3f {
  let C = (o * B + (P - o * B) / z) / B;
  let n = vec2f(textureDimensions(ta));
  let y = (clamp(C.y * n.y * .5, .5, n.y * .5 - .5) + k * n.y * .5) / n.y; // (never a row of the other half)
  let c = textureSampleLevel(ta, smp, vec2f(C.x, y), 0.);
  return c.rgb + g.c0.rgb * (1. - c.a);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let W = g.res / g.ppp; // (the window in the page's px)
  let S = (fc / g.bres - .5) * vec2f(W.x, -W.y) / (1. + .05 * g.kick); // (from its middle, y down; the beat's swell)
  let dir = vec2f(sin(radians(160.)), -cos(radians(160.)));
  let s = clamp(dot(S, dir) / (abs(W.x * dir.x) + abs(W.y * dir.y)) + .5, 0., 1.);
  let C0 = g.c0.rgb;
  var col = select(mix(C0, mix(C0, g.c2.rgb, .2), (s - .55) / .45), mix(mix(C0, g.c1.rgb, .26), C0, s / .55), s < .55);
  if (g.pic > .5) {
    let B = W + 6. * g.drift;
    let P = S + .5 * B;
    if (g.c2.w > 0.) {
      col = shot(P, B, vec2f(g.c0.w, g.c1.w), g.c2.w, 0.);
    }
    col = mix(col, shot(P, B, g.f.xy, g.f.z, 1.), g.f.w);
  }
  return mix(col, C0, g.calm);
}
