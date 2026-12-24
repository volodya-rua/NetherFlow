// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Backgrounds of things with a shape of their own, each from its "//# Name" line to the next (gfx.rs).

//# Lava
// Lava: a lava lamp seen from very near. Big smooth lobes of molten glass lie over one another, each with a crisp outline
// and its own depth; a pool of heat lights each from inside, white-yellow to orange to red, and falls off into a nearly
// black, see-through side, the pool's edge dissolved in a fine stipple of dots that rides along with its lobe. Each lobe is
// three bulbs run together, forever swelling, stretching, rising and parting; small ones climb the whole window. Drawn
// from the front back, and no further than can be seen through.
const VIG = false;
// (the mood's two accents: the darker one first, held to a deep glow, then the lighter: heat only ever grows lighter)
fn pair() -> mat2x3f {
  let lw = vec3f(.2126, .7152, .0722);
  let s = smoothstep(-.03, .03, dot(g.c2.rgb - g.c1.rgb, lw));
  let D = mix(g.c2.rgb, g.c1.rgb, s);
  return mat2x3f(D * min(1., .42 / max(dot(D, lw), .01)), mix(g.c1.rgb, g.c2.rgb, s));
}
// (a heat's colour: the page, a deep glow, the accent, the second accent, white-hot)
fn warm(k: f32, two: mat2x3f) -> vec3f {
  let A = two[0];
  let B = two[1];
  var c = A * A * .42 * smoothstep(0., .24, k);
  c = mix(c, A, smoothstep(.16, .46, k));
  c = mix(c, sqrt(mix(A * A, B * B, .42)), smoothstep(.46, .68, k));
  c = mix(c, B, smoothstep(.66, .92, k));
  return mix(c, max(g.ink.rgb, B), smoothstep(1., 1.5, k) * .8);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p = uv / g.f.x;
  let px = 1. / g.bres.y;
  let hw = .5 * g.bres.x / g.bres.y;
  let T = g.time * .42;
  let narrow = clamp(hw / .89, .62, 1.12); // (a tall window: smaller lobes)
  // where (x in half widths, y), how big, how turned; then how hot, how bent, its pool's place along it, its kind (above
  // 0: a hollow lobe, hot all round a dark middle)
  var at = array<vec4f, 17>(
    vec4f(-.70, .10, .33, .20), vec4f(.76, -.10, .36, -.28), vec4f(-.40, -.40, .17, .75), vec4f(.47, .36, .18, -.95),
    vec4f(-1.0, -.30, .24, -.35), vec4f(.0, .0, .085, .2), vec4f(.0, .0, .07, -.3), vec4f(.0, .0, .10, .5),
    vec4f(1.03, .34, .25, .5), vec4f(.42, -.44, .19, .5), vec4f(-.97, .42, .25, .7), vec4f(-.36, .34, .21, -.6),
    vec4f(.16, .02, .27, .35), vec4f(-.14, -.16, .28, -.5), vec4f(.02, .47, .23, 1.3), vec4f(.60, .12, .42, .5),
    vec4f(-.66, -.12, .46, -.5));
  var how = array<vec4f, 17>(
    vec4f(1.12, .34, .35, 0.), vec4f(1.15, -.36, .30, 0.), vec4f(.95, .25, -.1, 0.), vec4f(.95, -.3, .2, 0.),
    vec4f(.95, .3, .3, 0.), vec4f(.8, .2, .1, 0.), vec4f(.85, -.2, .2, 0.), vec4f(.8, .3, -.2, 0.),
    vec4f(.85, .3, -.3, 0.), vec4f(.75, -.3, .3, 0.), vec4f(.7, .3, -.3, 1.), vec4f(.62, .3, .3, 0.),
    vec4f(.36, .4, .2, 0.), vec4f(.34, -.4, .4, 0.), vec4f(.4, .3, .1, 0.), vec4f(.56, .4, .0, 1.),
    vec4f(.56, -.4, .0, 1.));
  let two = pair();
  let grain = 1. / max(1. / 640., 1.5 * px);
  let soft = px * grain;
  var col = vec3f(0.);
  var left = 1.; // what still shows through
  var glow = 0.;
  for (var i = 0; i < 17; i++) {
    if (left < .02) { break; }
    let a = at[i];
    let b = how[i];
    let k = f32(i);
    let s = a.z * narrow * (1. + g.bass * .07);
    var c = vec2f(a.x * hw, a.y);
    if (i >= 5 && i <= 7) { // (the climbers: from under the window to over it, each time somewhere else)
      let w = T * (.085 + .02 * (k - 5.)) + k * .37;
      let turn = floor(w);
      let side = select(-1., 1., fmod(turn + k, 2.) > .5);
      c = vec2f(side * hw * (.30 + .55 * hl(vec2f(turn, k))), mix(-.74, .74, fract(w)));
    }
    c += s * vec2f(.34 * sin(T * .43 + k * 2.1) + .12 * sin(T * .9 + k), .42 * sin(T * .55 + k * 1.7) + .14 * sin(T * 1.1 + k * 3.1));
    let d0 = p - c;
    let far = length(d0) - s * 1.75;
    if (far > .42) { continue; }
    let an = a.w + .32 * sin(T * .37 + k * 1.3);
    let cs = cos(an);
    let sn = sin(an);
    let q = vec2f(cs * d0.x + sn * d0.y, cs * d0.y - sn * d0.x) / s;
    // three bulbs along a bow
    let tp = .17 * sin(k * 2.4 + 1.); // (fat at one end, like a petal)
    let st = select(.78, .70, i < 2) + select(.17, .08, i < 2) * sin(T * .62 + k * 2.7);
    let bow = b.y * 1.5 + .22 * sin(T * .5 + k);
    let r0 = .42 + tp + .08 * sin(T * .7 + k * 1.9);
    let r1 = .46 + .07 * sin(T * .58 + k * 2.3);
    let r2 = .38 - tp + .08 * sin(T * .66 + k * 3.7);
    let m = vec2f(1.12, .80); // (longer than wide, like petals)
    let e = vec3f(length((q - vec2f(bow, st)) * m) - r0, length((q + vec2f(bow * .35, 0.)) * m) - r1, length((q - vec2f(bow * .8, -st * 1.05)) * m) - r2);
    let d = -log(dot(exp(-e * 4.6), vec3f(1.))) / 4.6;
    let sd = d * s;
    let cover = 1. - smoothstep(-.7 * px, .7 * px, sd);
    if (cover < 1.) { // its light on what's behind, and the shade where it lies on it
      let o = max(d, 0.);
      let gl = exp(-o * 3.6) * b.x * a.z * 2.1 * (1. - smoothstep(.2, .42, far));
      glow += gl * (1. - cover) * left;
    }
    if (cover > 0.) {
      // the pool's edge: a slow S down the lobe; + on the hot side
      let side = select(-1., 1., fmod(k, 2.) > .5);
      let w = side * (q.x - bow * .35) + .26 * sin(q.y * 2.3 + T * .5 + k * 2.) + .04;
      // the stipple: grains that lie in the lobe itself, each lit or not by its own lot
      let dq = q * s * grain;
      let cell = floor(dq);
      let lot = hl(cell) * .94 + .03;
      let jit = (vec2f(hl(cell + 57.), hl(cell + 113.)) - .5) * .24;
      let dotm = 1. - smoothstep(.5 - .35 * soft, .5 + .35 * soft, length(fract(dq) - .5 - jit));
      let band = smoothstep(-.20, .17, w);
      let hot = mix(band * band * band, smoothstep(lot - .05, lot + .05, band), dotm);
      let p1 = exp(-4.2 * dot(q - vec2f(side * .2 + bow * .5, b.z + .3), q - vec2f(side * .2 + bow * .5, b.z + .3)));
      let p2 = exp(-7. * dot(q - vec2f(side * .16 + bow * .4, b.z - .95), q - vec2f(side * .16 + bow * .4, b.z - .95)));
      var heat = .10 * smoothstep(-.8, -.2, w) + .28 * smoothstep(-.42, .16, w) + hot * (.20 + .88 * p1 + .36 * p2);
      if (b.w > 0.) {
        let hq = (q - vec2f(bow * .5, .1 + .2 * sin(T * .4 + k))) * vec2f(1.9, 1.05);
        heat = .62 + .25 * p1 - .62 * exp(-pow(dot(hq, hq) * 2.2, 2.));
      }
      let rim = exp(d * 13.);
      heat = heat * b.x * (1. + g.bass * .22);
      var body = warm(heat, two);
      body += two[0] * (rim * .9 + exp(d * 70.) * .75) * (1. - smoothstep(.3, .7, heat)) * min(b.x * 1.1, 1.);
      let solid = cover * mix(.66, .985, smoothstep(.08, .5, heat + rim * .4));
      col += left * solid * body;
      left *= 1. - solid;
    }
    if (cover < 1.) { left *= 1. - .42 * exp(-max(d, 0.) * 9.) * (1. - cover); }
  }
  let A = two[0];
  let gk = glow / (1. + glow);
  col += left * g.c0.rgb * .6 + (A * A * gk * .58 + two[1] * A * gk * gk * .4) * g.f.w;
  // (dimmer where the words lie: the whole width of the stage, full again at the sides and the foot)
  let m = uv / g.f.x / vec2f(.5 * g.bres.x / g.bres.y, .5);
  return col * mix(.42, 1., smoothstep(.45, 1.12, length((m - vec2f(0., .14)) * vec2f(.86, 1.25))));
}

//# Bloom
// Bloom: one great flower of light in black space. Each petal is a real curved sheet (a height over its own plane: cupped
// at its foot, bowed, curling back at its tip, its rims rolled and ruffled) that the eye's ray is run through, so its
// folds lie over one another; thin as glass, it glows where it's seen edge on, and carries veins and a bright rim. Over
// them the stamens wave, lit at their tips, round a white-hot heart; a few stars behind. It breathes open
// and closed, the petals swaying one after another.
const VIG = false;
// (a petal's half width at x along it, 0 its foot, 1 its tip)
fn wide(x: f32) -> f32 {
  let k = clamp(x, 0., 1.);
  return 1.62 * pow(k, .66) * pow(1. - k * k * k, .86);
}
// (its height over its own plane at x along, v across)
fn sheet(x: f32, v: f32, ph: f32, T: f32, curl: f32) -> f32 {
  let e = max(x - .55, 0.);
  let r = max(abs(v) - .5, 0.);
  let a = v * v;
  let late = smoothstep(.08, .6, x);
  return .34 * x - .42 * x * x - curl * e * e
    + a * (.26 - .16 * x)
    - 1.15 * r * r * late
    + (.15 * a + .02) * sin(7. * x + 1.9 * v + ph - T) * late
    + .05 * a * a * sin(15. * x - 2. * v + ph * 3. + T * 1.3) * late;
}
// (the same height, with its two slopes: x the height, y along, z across)
fn slope(x: f32, v: f32, ph: f32, T: f32, curl: f32) -> vec3f {
  let e = max(x - .55, 0.);
  let r = max(abs(v) - .5, 0.);
  let a = v * v;
  let w = clamp((x - .08) / .52, 0., 1.);
  let late = w * w * (3. - 2. * w);
  let s1 = 7. * x + 1.9 * v + ph - T;
  let s2 = 15. * x - 2. * v + ph * 3. + T * 1.3;
  let m = .15 * a + .02;
  let k = -1.15 * r * r + m * sin(s1) + .05 * a * a * sin(s2);
  return vec3f(.34 * x - .42 * x * x - curl * e * e + a * (.26 - .16 * x) + k * late,
    .34 - .84 * x - 2. * curl * e - .16 * a + k * 11.54 * w * (1. - w) + late * (m * 7. * cos(s1) + .75 * a * a * cos(s2)),
    2. * v * (.26 - .16 * x) + late * (-2.3 * r * sign(v) + .3 * v * sin(s1) + m * 1.9 * cos(s1) + .2 * v * a * sin(s2) - .1 * a * a * cos(s2)));
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p = uv / g.f.x;
  let px = 1. / g.bres.y;
  let hw = .5 * g.bres.x / g.bres.y;
  let T = g.time * .55;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let ink = g.ink.rgb;
  let heart = vec2f(min(hw * .47, .44), -.02 + .012 * sin(T * .6));
  let P = p - heart;
  let size = min(1., hw / .56) * 1.02;
  let R = length(P);

  // the flower's own frame: tilted to the eye, turning slowly on its stalk
  let tx = .72 + .10 * sin(T * .31);
  let ty = -.42 + .12 * sin(T * .23 + 1.);
  let cx = cos(tx); let sx = sin(tx);
  let cy = cos(ty); let sy = sin(ty);
  var o = vec3f(P / size, 0.);
  var d = normalize(vec3f(P * .45, -1.));
  o = vec3f(o.x, cx * o.y + sx * o.z, cx * o.z - sx * o.y);
  d = vec3f(d.x, cx * d.y + sx * d.z, cx * d.z - sx * d.y);
  o = vec3f(cy * o.x + sy * o.z, o.y, cy * o.z - sy * o.x);
  d = vec3f(cy * d.x + sy * d.z, d.y, cy * d.z - sy * d.x);
  var ld = normalize(vec3f(-.5, .75, .55)); // (the light, over the eye's left shoulder)
  ld = vec3f(ld.x, cx * ld.y + sx * ld.z, cx * ld.z - sx * ld.y);
  ld = vec3f(cy * ld.x + sy * ld.z, ld.y, cy * ld.z - sy * ld.x);
  let spin = T * .07;
  let open = .5 + .5 * sin(T * .5); // it breathes
  var lit = vec3f(0.);
  if (R < .66 * size) {
  for (var i = 0; i < 14; i++) {
    let k = f32(i);
    let inner = step(7.5, k);
    let ph = fract(k * .618 + .21) * 6.283;
    let sway = sin(T * .8 - k * .9);
    let az = spin + select(k * 2.3562 + .12 * sin(k * 5.), (k - 8. + .5) * 6.2832 / 6. + .3, i >= 8) + .06 * sin(T * .6 + ph);
    let el = mix(mix(.50, .10, open), mix(1.10, .72, open), inner) + .09 * sway - g.bass * .08;
    let L = mix(.50, .30, inner) * (.92 + .16 * fract(k * .37 + .4));
    let wm = mix(.33, .34, inner) * (.9 + .25 * fract(k * .73 + .15));
    let curl = mix(1.9, 1.5, inner) + .5 * sin(T * .7 + ph);
    let ca = cos(az); let sa = sin(az);
    let ce = cos(el); let se = sin(el);
    var a = vec3f(ca * o.x + sa * o.y, ca * o.y - sa * o.x, o.z) / L;
    var b = vec3f(ca * d.x + sa * d.y, ca * d.y - sa * d.x, d.z) / L;
    a = vec3f(ce * a.x + se * a.z, a.y, ce * a.z - se * a.x);
    b = vec3f(ce * b.x + se * b.z, b.y, ce * b.z - se * b.x);
    var la = vec3f(ca * ld.x + sa * ld.y, ca * ld.y - sa * ld.x, ld.z);
    la = vec3f(ce * la.x + se * la.z, la.y, ce * la.z - se * la.x);
    // where the ray passes the petal's box
    let lo = (vec3f(0., -wm * 1.15, -.95) - a) / b;
    let hi = (vec3f(1.04, wm * 1.15, .56) - a) / b;
    let mn = min(lo, hi);
    let mx = max(lo, hi);
    let t0 = max(mn.x, max(mn.y, mn.z));
    let t1 = min(mx.x, min(mx.y, mx.z));
    if (t0 >= t1) { continue; }
    let N = select(7, 9, g.qf > .5);
    let st = (t1 - t0) / f32(N);
    var q = a;
    var f0 = 0.;
    var f9 = 0.; // (the two heights before)
    // where the ray meets the sheet: between two steps once, or twice just inside a fold's outline
    var cut = vec4f(-99.); // (the last found first)
    for (var j = 0; j < 10; j++) {
      if (j > N) { break; }
      let tj = t0 + st * f32(j);
      q = a + b * tj;
      let f1 = q.z - sheet(q.x, q.y / wm, ph, T, curl);
      if (j > 0 && f0 * f1 < 0.) {
        cut = vec4f(tj - st + st * f0 / (f0 - f1), cut.xyz);
      } else if (j > 1 && f9 * f0 > 0. && abs(f0) < abs(f9) && abs(f0) <= abs(f1)) {
        let tv = tj - st + st * clamp(.5 * (f9 - f1) / (f9 - 2. * f0 + f1), -1., 1.);
        q = a + b * tv;
        let fv = q.z - sheet(q.x, q.y / wm, ph, T, curl);
        if (fv * f0 < 0.) {
          cut = vec4f(mix(tv, tj, clamp(sqrt(fv / (fv - f1)), .02, .98)), mix(tv, tj - 2. * st, clamp(sqrt(fv / (fv - f9)), .02, .98)), cut.xy);
        } else { // (a hair past it: the outline's own soft edge)
          let ins = smoothstep(0., .04, wide(q.x) - abs(q.y / wm)) * step(0., q.x) * step(q.x, 1.);
          lit += mix(C1, ink, .2) * .55 * ins * (1. - smoothstep(.2 * px, 1.5 * px, abs(fv) * .55 * L * size));
        }
      }
      f9 = f0;
      f0 = f1;
    }
    for (var y = 0; y < 4; y++) {
      var tm = cut.x;
      if (tm < -90.) { break; }
      cut = vec4f(cut.yzw, -99.);
      var sl = vec3f(0.);
      for (var m = 0; m < 3; m++) { // (nearer, along its own slope)
        q = a + b * tm;
        sl = slope(q.x, q.y / wm, ph, T, curl);
        let rate = b.z - sl.y * b.x - sl.z / wm * b.y;
        tm -= clamp((q.z - sl.x) / (rate + select(-.02, .02, rate > 0.)), -.4 * st, .4 * st);
      }
      let gx = sl.y;
      let gy = sl.z / wm;
        let x = q.x;
        let v = q.y / wm;
        let W = wide(x);
        let u = v / max(W, .001);
        let nn = normalize(vec3f(-gx, -gy, 1.));
        let face = abs(dot(nn, normalize(b)));
        let foot = px / (L * size) / max(face, .12); // a pixel's width on the sheet
        let ed = (W - abs(v)) * wm;
        let cover = smoothstep(-.5 * foot, .8 * foot, ed) * smoothstep(0., .03, x) * step(x, .998);
        if (cover > 0.) {
          let edge = min(1. / max(face, .1), 7.);
          let vn = u * 17.;
          let vf = 17. * foot / max(W * wm, .01);
          let vd = abs(fract(vn + .5) - .5);
          let vein = (1. - smoothstep(0., .06 + vf * 1.3, vd)) * min(1., .16 / max(vf, .05)) * smoothstep(1., .75, abs(u));
          let rim = exp(-ed / (.010 + foot)) ;
          let nearH = exp(-x * 4.2);
          // glass: faint flat on, bright where the eye runs along it, and light caught on its bows
          let lv = normalize(b);
          let half1 = normalize(la - lv);
          let spec = pow(abs(dot(nn, half1)), 34.);
          let lamb = abs(dot(nn, la));
          let au = abs(u);
          var e = .05 + .13 * lamb * lamb + .055 * (edge - 1.) + .30 * au * au * au * au * (.35 + lamb) + .20 * smoothstep(.62, 1., x);
          e += vein * (.12 + .22 * lamb + .25 * nearH) + rim * .75 + spec * .55;
          let warmth = clamp(nearH * 1.25 + .16 * spec, 0., 1.);
          var c = e * mix(mix(C1 * C1 * 1.1, C1, smoothstep(0., .45, e)), ink, smoothstep(.45, 1.5, e) * .75);
          c = mix(c, C2 * mix(C2, vec3f(1.), .4) * (e * .9 + .16), warmth);
          lit += c * cover;
        }
    }
  }
  }
  // the stamens: most in one sheaf, hanging out to the lower right, a few the other ways
  let th = atan2(P.y, P.x);
  for (var i = 0; i < 20; i++) {
    let k = f32(i);
    let r1 = fract(k * .618 + .3);
    let r2 = fract(k * .381 + .7);
    let lone = i % 5 == 4;
    let len = (.31 + .20 * r1) * size * select(1., .82, lone);
    if (R > len + .045) { continue; }
    let x = R / len;
    let a0 = select(-.72 + (k / 19. - .5) * 1.5 + .2 * (r2 - .5), .5 + k * .33, lone) + .05 * sin(T * .43 + k);
    let bend = select(-.12 + (k / 19. - .5) * 1.3, 1.1 * (r2 - .5), lone) + .20 * sin(T * .7 + k * .5);
    let lash = .09 * sin(T * 1.1 + k * .7 - x * 4.2);
    var da = th - a0 - bend * x * x - lash * x;
    da = da - 6.2832 * round(da / 6.2832);
    let slope1 = x * (2. * bend * x + lash - .38 * x * cos(T * 1.1 + k * .7 - x * 4.2));
    let dist = abs(da) * R / sqrt(1. + slope1 * slope1);
    let wl = px * (.25 + .75 * (1. - x));
    let on = (1. - smoothstep(wl, wl + px * 1.1, dist)) * smoothstep(1.004, .985, x) * smoothstep(.0, .1, x);
    lit += mix(C1, ink, .4) * on * (.42 + .3 * (1. - x)) + C2 * on * (exp(-x * 4.) + .9 * smoothstep(.93, .99, x));
    let at = a0 + bend + .09 * sin(T * 1.1 + k * .7 - 4.2);
    let td = length(P - len * vec2f(cos(at), sin(at)));
    lit += (C2 * 1.2 + ink * .25) * (1. - smoothstep(.0026, .0026 + px * 1.2, td)) + C2 * exp(-td * 170.) * .5 * smoothstep(.045, .02, td);
  }
  // the heart
  let hr = R / size;
  lit += mix(C2, ink, .65) * exp(-hr * hr * 700.) * 1.7 + C2 * exp(-hr * 20.) * (1.1 + .5 * g.bass) + C2 * exp(-hr * 7.) * .14 + C1 * C1 * exp(-hr * 3.6) * .22;
  // stars and dust
  var back = g.c0.rgb + C1 * .05 * exp(-R * 3.) ;
  // a lane of dust across the dark, with a warm side, drifting out from the flower
  let dq = vec2f(p.x * .8 + p.y * .6, p.y * .8 - p.x * .6);
  let dust = fbm(dq * vec2f(1.7, 3.) + vec2f(T * .035, 3.));
  let lane = exp(-pow((dq.y - .12 + .25 * dust) * 3.2, 2.));
  back += (C1 * C1 * .42 + C2 * C2 * .16 * smoothstep(.45, .75, dust)) * lane * smoothstep(.22, .85, dust);
  for (var s = 0; s < 2; s++) {
    let gp = p * select(16., 34., s == 1) + vec2f(T * .02, 7.);
    let ce = floor(gp);
    let r1 = hl(ce + f32(s) * 19.);
    if (r1 > .72) {
      let cq = fract(gp) - .5 - .7 * (vec2f(hl(ce + 5.), hl(ce + 9.)) - .5);
      let dd = length(cq) / select(16., 34., s == 1);
      let sz = px * (.8 + 1.6 * fract(r1 * 31.) * f32(1 - s));
      back += mix(C1, ink, .5) * exp(-dd * dd / (sz * sz)) * (.35 + .4 * sin(T * (1. + 2. * r1) + r1 * 60.)) ;
    }
  }
  lit *= g.f.w * (1. + g.bass * .3);
  let m = max(lit.r, max(lit.g, lit.b)); // (held by its brightest part, so the colour stays)
  let held = lit * (1. - exp(-m * 1.3)) / max(m, .001);
  return back * exp(-m * 1.5) + held + ink * .25 * smoothstep(1.6, 4., m);
}

//# Coral
// Coral: a living reef at night. Staghorn trees, sea fans, tube corals with open polyps, and brain and star corals along
// the sea floor, growing in from the lower edge and the sides; three depths, the far ones dim and soft. Painted from the
// front to the back (what is hidden costs nothing), each branch, tube and dome a solid with its own normal, its light from above and its rim, so every
// edge is clean; all of it leans and curls in one slow current. Light shafts.
const VIG = false;
var<private> cr_c: vec3f;   // the picture so far
var<private> cr_s: f32;     // how much of what lies behind still shows
var<private> cr_px: f32;    // a pixel
var<private> cr_w: vec3f;   // the water a far thing fades into
var<private> cr_z: vec3f;   // the layer: (its light, how much water lies before it, its edge's softness)
var<private> cr_t: f32;
// (two numbers for a place, from whole numbers)
fn cr_h(i: vec2f) -> vec2f {
  let q = vec2u(vec2i(i));
  var x = (q.x * 1597334677u) ^ (q.y * 3812015801u);
  x = (x ^ (x >> 16u)) * 2246822519u;
  x = (x ^ (x >> 13u)) * 3266489917u;
  return vec2f(f32(x & 65535u), f32(x >> 16u)) / 65536.;
}
fn cr_rot(a: f32) -> vec2f { return vec2f(cos(a), sin(a)); }
// (lay a colour behind what's painted already)
fn cr_lay(c: vec3f, a: f32) {
  cr_c += cr_s * a * mix(c * cr_z.x, cr_w, cr_z.y);
  cr_s *= 1. - a;
}
fn cr_cov(d: f32) -> f32 { let w = cr_px * .75 + cr_z.z; return 1. - smoothstep(-w, w, d); }
// (what stands in front darkens what's right behind it)
fn cr_shade(d: f32, w: f32, k: f32) { cr_s *= 1. - k * exp(-max(d, 0.) / w); }
// (light on a solid: from above, the sea's glow round it, and the rim)
fn cr_light(N: vec3f, c: vec3f) -> vec3f {
  let key = max(dot(N, vec3f(-.25, .78, .57)), 0.);
  let rim = pow(1. - clamp(N.z, 0., 1.), 2.2);
  return c * (.13 + 1.15 * key * key + .22 * max(N.z, 0.)) + mix(c * 1.25, g.ink.rgb, .16) * (.3 + .8 * smoothstep(-.6, .7, N.y)) * rim;
}
// one branch: from a, along dir, bent by k, r0 thick to r1, studded with little cups whose polyps open
fn cr_branch(p: vec2f, a: vec2f, dir: vec2f, L: f32, r0: f32, r1: f32, k: f32, sd: f32, A: vec3f, B: vec3f, root: f32, tipk: f32) {
  let q = p - a;
  let pd = vec2f(-dir.y, dir.x);
  let x = dot(q, dir);
  let w = dot(q, pd);
  let x0 = clamp(x, 0., L);
  let m0 = 2. * k * x0;
  let xc = clamp(x0 + (x - x0 + m0 * (w - k * x0 * x0)) / (1. + m0 * m0), 0., L); // (the bent axis' nearest point)
  let m = 2. * k * xc;
  let im = inverseSqrt(1. + m * m);
  let o = vec2f(x - xc, w - k * xc * xc);
  let y = (o.y - m * o.x) * im;
  let e = (o.x + m * o.y) * im;
  let s = xc / L;
  let c = .0052 + r0 * .18;
  let sid = select(0., 37., y > 0.);
  let ro = mix(r0, r1, s * s * .6 + s * .4);
  let nv = x / c * 4.1 + sd * 2. + sid;
  let nub = .5 + .22 * sin(nv) + .22 * sin(nv * 1.63 + 1.3 * sid);
  let r = ro + c * .55 * (nub - .5) * step(cr_z.z, .003) * (1. - smoothstep(L - r0 * 2., L - r0 * .4, x));
  let d = length(o) - r;
  let tipd = length(vec2f(x - L, w - k * L * L));
  if (!(max(x - L, -x) > r0 * 3.5 || d > r0 * 3.5)) {
  let join = mix(1., smoothstep(-.5 * r0, .9 * r0, x), root);
  let cov = cr_cov(d) * join;
  if (cov > .004) {
    let T = (dir + pd * m) * im;
    let P = vec2f(-T.y, T.x);
    let u = clamp(y / r, -1., 1.);
    let v = clamp(e / r, -1., 1.);
    let nz = sqrt(max(1. - u * u - v * v, 0.));
    var N = vec3f(T * v + P * u, nz);
    let tip = (1. - smoothstep(r0 * .4, r0 * 3.6, tipd)) * tipk;
    var col = mix(A, B, s * .75 * tipk + .1);
    var dots = 0.;
    if (cr_z.z < .003) { // the cups
      let row = floor(x / c);
      let th = asin(u) * ro / c + hl(vec2f(row, sd));
      let f = vec2f(fract(x / c) - .5, fract(th) - .5);
      let fd = length(f);
      let id = hl(vec2f(row + sd * 31., floor(th)));
      let bump = smoothstep(.08, .3, fd) * (1. - smoothstep(.3, .5, fd));
      N = normalize(N + vec3f((T * f.x + P * f.y) / max(fd, .05) * bump * .75, 0.));
      let open = .5 + .5 * sin(cr_t * (.7 + id * .9) + id * 40.);
      let sz = .10 + .13 * open + .07 * g.bass;
      let soft = cr_px / c * .8;
      dots = (1. - smoothstep(sz - soft, sz + soft, fd)) * (.35 + .65 * open) * smoothstep(.15, .6, nz);
      col *= 1. - .45 * (1. - smoothstep(.2, .34, fd)) * (1. - tip);
    }
    var lit = cr_light(N, col);
    lit += mix(B, g.ink.rgb, .40) * dots * (.75 + .6 * g.bass) + B * B * (.10 + .16 * s);
    lit += mix(B, g.ink.rgb, .15 + .6 * tip) * tip * (.35 + .65 * nz) * (.7 + .5 * g.bass);
    cr_lay(lit, cov);
  }
  cr_shade(d, r0 * .7, .5 * join);
  let halo = max(1. - tipd / (r0 * 3.4), 0.);
  cr_c += cr_s * mix(B, g.ink.rgb, .08) * cr_z.x * cr_z.x * (halo * halo * halo * (.34 + .3 * g.bass));
  }
}
// (how far from a straight line from nothing to e)
fn cr_seg(p: vec2f, e: vec2f) -> f32 { return length(p - e * clamp(dot(p, e) / dot(e, e), 0., 1.)); }
// a staghorn tree: stems fanned about an angle, each with side branches, each of those with twigs
fn cr_stag(p0: vec2f, b: vec2f, a0: f32, spread: f32, S: f32, nst: i32, sd: f32, A: vec3f, B: vec3f) {
  let hgt = length(p0 - b) / S;
  if (!(hgt > 1.3)) {
  var p = p0;
  p.x -= S * .05 * hgt * hgt * sin(cr_t * .62 + sd * 1.7 + hgt * .8);
  for (var i = nst - 1; i >= 0; i--) {
    if (cr_s < .01) { break; }
    let fi = f32(i);
    let hi = cr_h(vec2f(sd, fi));
    let h1 = hi.x;
    let h2 = hi.y;
    // (the outer stems first, the middle ones over them)
    let pos = (f32(i / 2) + .5) / (f32(nst) * .5);
    let side = select(-1., 1., (i & 1) == 1);
    let ang = a0 + spread * side * (1. - pos) + (h1 - .5) * .22 + .05 * sin(cr_t * .5 + fi * 2.1 + sd);
    let L = S * (.72 + .33 * h2) * (.8 + .2 * pos);
    let k = (-side * .28 * (1. - pos) + (h2 - .5) * .5 + .14 * sin(cr_t * .43 + fi * 1.7 + sd)) / L;
    let dir = cr_rot(ang);
    let r0 = S * .045;
    let q = p - b;
    if (cr_seg(q, (dir + vec2f(-dir.y, dir.x) * k * L) * L) > L * .50 + r0 * 2.) { continue; }
    for (var j = 5; j >= 0; j--) { // (0: the stem itself)
      let fj = f32(j) - 1.;
      let hj = cr_h(vec2f(sd + fi * 7., fj + 9.));
      let h3 = hj.x;
      let h4 = hj.y;
      let sg = select(1., -1., ((i + j) & 1) == 1);
      var base = b;
      var an = ang;
      var l = L;
      var kk = k;
      var r = r0;
      var s = 0.;
      if (j > 0) {
        s = .2 + .155 * fj + .07 * h3;
        let x = s * L;
        base = b + dir * x + vec2f(-dir.y, dir.x) * k * x * x;
        l = L * (.5 - .3 * s) * (.75 + .45 * h4);
        an = ang + atan(2. * k * x) + sg * (.62 + .4 * h3) + .08 * sin(cr_t * .7 + fj * 1.9 + fi);
        kk = -sg * (.5 + .35 * h4 + .22 * sin(cr_t * .55 + fj + fi * 2.)) / l;
        r = r0 * (.82 - .3 * s);
        let qq = p - base;
        if (dot(qq, qq) > l * l * 3.4) { continue; }
      }
      let d2 = cr_rot(an);
      let q2 = p - base;
      if (j > 0 && cr_seg(q2, (d2 + vec2f(-d2.y, d2.x) * kk * l) * l) > l * .42 + r0 * 2.) { continue; }
      for (var m = select(select(1, 2, cr_z.z < .003), 0, j == 0); m >= 0; m--) { // (0: the branch itself)
        var mb = base;
        var md = d2;
        var ml = l;
        var mk = kk;
        var mr = r;
        if (m > 0) {
          let h5 = hl(vec2f(sd + fi * 3. + fj * 17., f32(m) + 2.));
          let x3 = l * (.08 + .3 * f32(m) + .1 * h5);
          mb = base + d2 * x3 + vec2f(-d2.y, d2.x) * kk * x3 * x3;
          ml = l * (.36 + .22 * h5);
          if (length(p - mb) > ml * 1.1 + mr * 4.) { continue; }
          let s3 = select(-sg, sg, m == 2);
          md = cr_rot(an + atan(2. * kk * x3) + s3 * (.7 + .3 * h5));
          mk = -s3 * .4 / ml;
          mr = r * .76;
        }
        cr_branch(p, mb, md, ml, mr, mr * select(.62, .5, j == 0), mk, sd + fi * 5. + fj * 3. + f32(m), mix(A, B, select(s * .5, .4, m > 0)), B, select(1., 0., j == 0), 1.);
      }
    }
  }
  }
}
// the nearest of scattered points, and how far the border to the next one is: (to the point, the border, its number)
fn cr_vor(x: vec2f) -> vec4f {
  let i = floor(x);
  let f = x - i;
  var best = 9.;
  var br = vec2f(0.);
  var bi = vec2f(0.);
  for (var a = -1; a <= 1; a++) { for (var b = -1; b <= 1; b++) {
    let o = vec2f(f32(a), f32(b));
    let w = i + o;
    let r = o + .12 + .76 * cr_h(w) - f;
    let d = dot(r, r);
    if (d < best) { best = d; br = r; bi = o; }
  } }
  var e = 9.;
  for (var a = -1; a <= 1; a++) { for (var b = -1; b <= 1; b++) {
    let o = bi + vec2f(f32(a), f32(b));
    let w = i + o;
    let r = o + .12 + .76 * cr_h(w) - f;
    let dd = r - br;
    if (dot(dd, dd) > .0001) { e = min(e, dot(.5 * (br + r), normalize(dd))); }
  } }
  return vec4f(br, e, hl(i + bi + 91.));
}
// a sea fan: ribs that fork and fork again from one stalk, and a fine net between them
fn cr_fan(p0: vec2f, b: vec2f, a0: f32, S: f32, sd: f32, A: vec3f, B: vec3f) {
  var q = p0 - b;
  let l0 = length(q) / S;
  if (!(l0 > 1.15)) {
  let bend = .10 * sin(cr_t * .58 + sd * 2. - l0 * .9) * l0 + .025 * sin(cr_t * 1.3 + l0 * 6. + sd) * l0;
  let cs = cr_rot(-a0 + bend);
  q = vec2f(q.x * cs.x - q.y * cs.y, q.x * cs.y + q.y * cs.x) / S; // (x along the fan, y across)
  let r = length(q);
  var a = atan2(q.y, q.x);
  let rim = (.84 + .05 * sin(a * 4. + sd) + .045 * sin(a * 9. + sd * 3.) + .03 * sin(a * 17. + sd)) * sqrt(max(1. - pow(abs(a) / 1.36, 5.), 0.02));
  let wa = 1.30;
  if (!(abs(a) > wa + .1 || r > rim + .06)) {
  a += (sin(q.x * 9. + 2. * sin(q.y * 7. + sd) + sd * 3.) * .035 + sin(q.x * 23. - q.y * 17. + sd) * .013 + sin(q.x * 13. + q.y * 29. + sd * 5.) * .010) * smoothstep(.05, .3, r);
  let px = cr_px / S;
  // the ribs
  var rib = 0.;
  var ribn = 0.;
  var dark = 0.;
  var nn = 3.;
  var rk = -.15;
  let u = a / (2. * wa) + .5;
  for (var k = 0; k < 6; k++) {
    let own = floor(u * nn);
    for (var j = 0; j < 2; j++) {
      let c = own + f32(j) * select(-1., 1., fract(u * nn) > .5);
      if (c < 0. || c >= nn) { continue; }
      let hh = hl(vec2f(c + nn * 7., sd));
      let me = (c + .5 + (hh - .5) * .5) / nn;
      let pc = floor(c * .5);
      let pn = nn * .5;
      var par = .5;
      if (k > 0) { par = (pc + .5 + (hl(vec2f(pc + pn * 7., sd)) - .5) * .5) / pn; }
      let st = rk + .07 * hh;
      let at = mix(par, me, smoothstep(st, st + .26, r));
      let w = .0115 * pow(.64, f32(k)) * (1.1 - .85 * r) + .0007;
      let dd = (u - at) * 2. * wa * r;
      let end = smoothstep(st, st + .03, r) * (1. - smoothstep(rim - .05 - .12 * hh, rim - .1 * hh, r));
      let cv = (1. - smoothstep(w - px * .75 - cr_z.z / S, w + px * .75 + cr_z.z / S, abs(dd))) * end;
      if (cv > rib) { rib = cv; ribn = clamp(dd / w, -1., 1.); }
      dark = max(dark, exp(-abs(dd) / (w * 2.5)) * end);
    }
    rk += .13;
    nn *= 2.;
  }
  // the net
  let v = cr_vor(q * 52. + sd * 13.);
  let cen = q + v.xy / 52.;
  let inside = 1. - smoothstep(rim - .04, rim - .01, length(cen));
  let ins = inside * (1. - smoothstep(wa - .04, wa, abs(a))) * smoothstep(.03, .16, r);
  let lw = .075 + .05 * v.w;
  let soft = px * 52. * .8 + cr_z.z / S * 52.;
  let net = (1. - smoothstep(lw - soft, lw + soft, v.z)) * ins;
  let edge = smoothstep(rim - .38, rim, r);
  let wave = .75 + .25 * sin(r * 9. - cr_t * 1.1 + sd) + .4 * g.bass;
  // (the open polyps on the net's knots, then the ribs, the net, and the thin skin)
  let op = .5 + .5 * sin(cr_t * (.8 + v.w) + v.w * 50.);
  cr_lay(mix(B, g.ink.rgb, .6) * (.8 + .5 * g.bass), (1. - smoothstep(.12 - soft, .12 + soft, length(v.xy))) * ins * op * (.25 + .75 * edge) * .8);
  let N = normalize(vec3f(ribn * cs.y, ribn * cs.x * .6 + .25, sqrt(max(1. - ribn * ribn, 0.)) + .05));
  cr_lay(cr_light(N, mix(A, B, .25 + .6 * r)) * 1.1 + B * (.25 + .35 * edge) + g.ink.rgb * .22 * edge, rib);
  cr_s *= 1. - .45 * dark * ins;
  cr_lay(mix(A, B, edge) * (.65 + 1.15 * edge) * wave + g.ink.rgb * .34 * edge * edge, net);
  cr_lay(mix(A, B, r * .6) * (.07 + .20 * edge), ins * .55);
  cr_s *= 1. - .55 * ins;
  }}
}
// tube corals: a bundle of ribbed cups, each with its mouth open to the light and a crown of arms
fn cr_tubes(p0: vec2f, b: vec2f, S: f32, nt: i32, lean: f32, sd: f32, A: vec3f, B: vec3f) {
  if (!(length(p0 - b - vec2f(0., S * .5)) > S * 1.25)) {
  for (var i = nt - 1; i >= 0; i--) {
    if (cr_s < .01) { break; }
    let fi = f32(i);
    let hi = cr_h(vec2f(sd, fi + 2.));
    let h1 = hi.x;
    let h2 = hi.y;
    let row = (fi + .5) / f32(nt); // (the back ones first, and taller)
    let x0 = (fract(fi * .618 + .31) - .5) * 1.15;
    let ba = b + vec2f(x0 * S * .5, -S * .1 * row);
    let L = S * mix(1.02, .42, row) * (.85 + .3 * h1);
    let r1 = S * (.085 + .04 * h2);
    let ang = 1.5708 - x0 * .75 + lean + (h1 - .5) * .18 + .035 * sin(cr_t * .6 + fi * 1.3 + sd);
    let dir = cr_rot(ang);
    let pd = vec2f(dir.y, -dir.x);
    let q = p0 - ba;
    var x = dot(q, pd);
    let y = dot(q, dir);
    if (abs(x) > r1 * 4. || y < -S * .3 || y > L + r1 * 3.5) { continue; }
    x -= (h2 - .5) * .28 * y * (1. - y / L) ; // (a soft bend)
    let s = clamp(y / L, 0., 1.);
    let r = r1 * (.66 + .34 * s * s + .05 * sin(y / r1 * 2.6 + h1 * 6.));
    let sq = .40;
    let ey = (y - L) / (r1 * sq);
    let e = length(vec2f(x / r1, ey));
    let dEl = (e - 1.) * r1 * sq * mix(1., 2.2, min(abs(x) / r1, 1.));
    let d = min(max(abs(x) - r, y - L), dEl);
    let open = (.62 + .38 * sin(cr_t * (.45 + .3 * h2) + h1 * 6.28)) * .75 + .25 + .25 * g.bass;
    let pl = vec2f(x, y - L) / r1; // (from the mouth, in mouths)
    let soft = cr_px / (r1 * sq) + cr_z.z / r1;
    for (var j = 16; j >= 0; j--) { // (the crown's near half, the cup, the far half)
      var N = vec3f(0., 0., 1.);
      var cc = A;
      var em = vec3f(0.);
      var cv = 0.;
      if (j == 8) {
        cv = cr_cov(d);
        if (cv > .004) {
          let u = clamp(x / r, -1., 1.);
          let th = asin(u);
          let nx = sin(th + .34 * sin(th * 9.));
          N = normalize(vec3f(pd * nx + dir * .22, sqrt(max(1. - nx * nx, 0.)) + .02));
          // the mouth: a lit lip, a deep throat, its far wall catching the light
          let lip = 1. - smoothstep(1. - soft, 1. + soft, e);
          let thr = 1. - smoothstep(.74 - soft, .74 + soft, e);
          cc = mix(A, B, s * s * .5) * ((.72 + .28 * cos(th * 9.)) * mix(.35, 1.1, s) * (1. - lip));
          let hot = mix(B, g.ink.rgb, .4);
          let tc = mix(A * .05, B * .75, smoothstep(-.1, .9, ey + .25 * pl.x * pl.x)) + hot * max(1. - dot(vec2f(pl.x, ey + .2), vec2f(pl.x, ey + .2)) * 4., 0.) * (.3 + .5 * g.bass);
          em = mix(B * .35 * smoothstep(.72, 1., s) * (.5 + .5 * N.z), mix(hot * (.62 + .38 * ey), tc, thr), lip);
        }
      } else {
        let nr = j > 8;
        let ca = cr_rot((f32(select(j, j - 9, nr)) + .5) / 8. * 3.1416 + select(0., 3.1416, nr));
        let wv = .16 * sin(cr_t * 1.2 + f32(j) * 1.7 + fi);
        let lift = select((1.25 - .45 * open) + ca.y * (sq + .25), .55 - .35 * open + ca.y * (sq + .5 * open), nr);
        let a0 = vec2f(ca.x, ca.y * sq) * .88;
        let ad = vec2f(ca.x * (1. + open) + wv, lift) - a0;
        let z = clamp(dot(pl - a0, ad) / dot(ad, ad), 0., 1.);
        let o = pl - a0 - ad * z;
        let bulb = smoothstep(.7, 1., z);
        let w = .115 * (1. - .4 * z) + .065 * bulb;
        cv = cr_cov((length(o) - w) * r1);
        let k = o / w;
        N = vec3f(pd * k.x + dir * k.y, sqrt(max(1. - dot(k, k), 0.)));
        cc = mix(A, B, z);
        em = mix(B, g.ink.rgb, .5) * bulb * (.4 + .6 * N.z);
      }
      if (cv > .004) { cr_lay(cr_light(N, cc) + em, cv); }
      if (j == 8) { cr_shade(d, r1 * .6, .55); }
    }
  }
  }
}
// a rounded head of coral: the winding ridges of a brain coral, or the cups of a star coral
fn cr_dome(p: vec2f, c: vec2f, R: f32, kind: f32, sd: f32, A: vec3f, B: vec3f) {
  let q0 = p - c;
  let aa = atan2(q0.y, q0.x);
  let q = q0 * vec2f(1., 1.12) / (R * (1. + .045 * sin(aa * 3. + sd * 5.) + .03 * sin(aa * 7. + sd * 2.)));
  let l = length(q);
  let d = (l - 1.) * R;
  if (!(d > R * .7 || cr_s < .01)) {
  let cv = cr_cov(d);
  if (cv < .004) { cr_shade(d, R * .14, .6); } else {
  let z = sqrt(max(1. - l * l, 0.));
  var N = vec3f(q, z);
  let s = q * asin(min(l, 1.)) / max(l, .001) * R;
  var col = vec3f(0.);
  var cc = A;
  let det = smoothstep(.12, .45, z); // (the pattern rests where it turns away)
  if (kind < .5) {
    let k = 6.2832 / .0185;
    var f = 0.;
    var gr = vec2f(0.);
    for (var i = 0; i < 7; i++) {
      let an = f32(i) * .4488 + .2 * hl(vec2f(sd, f32(i)));
      let dr = cr_rot(an);
      let ph = dot(s, dr) * k + 6.2832 * hl(vec2f(sd + 3., f32(i)));
      f += cos(ph);
      gr -= dr * sin(ph);
    }
    f *= .53;
    let ridge = smoothstep(-.28, .50, f);
    let sl = 4. * ridge * (1. - ridge);
    let lg = length(gr);
    N = normalize(N - vec3f(gr / max(lg, .6) * sl * .95 * det, 0.));
    cc = mix(B * .5, A, ridge) * mix(1., .35 + .75 * ridge, det);
    let pulse = .55 + .45 * sin(cr_t * .9 + dot(s, vec2f(14., 9.)) + sd);
    col = B * (1. - smoothstep(-1., -.1, f)) * det * (.45 + .5 * pulse + .4 * g.bass);
  } else {
    let sw = s / .027 + sd * 11. + .16 * sin(s.yx * vec2f(230., 190.) + sd);
    let ro = floor(sw.y / .866 + .5);
    let hx = sw.x - .5 * fmod(ro, 2.);
    let vc = vec2f(floor(hx + .5), ro);
    let v = vec3f(vc.x - hx, ro * .866 - sw.y, cr_h(vc + 500.).x); // (to the cup, its number)
    let fd = length(v.xy);
    let ring = smoothstep(.16, .30, fd) * (1. - smoothstep(.30, .46, fd));
    N = normalize(N + vec3f(-v.xy / max(fd, .05) * (smoothstep(.12, .24, fd) * (1. - smoothstep(.24, .31, fd)) * -.9 + smoothstep(.30, .36, fd) * (1. - smoothstep(.36, .5, fd)) * 1.) * det, 0.));
    let sep = .7 + .3 * cos(atan2(v.y, v.x) * 12.);
    cc = mix(A * .6, mix(A, B, .5), ring) * (1. - .55 * (1. - smoothstep(.05, .24, fd)) * det);
    let op = .5 + .5 * sin(cr_t * (.7 + v.z * .7) + v.z * 30.);
    col = mix(B, g.ink.rgb, .35) * (1. - smoothstep(.05, .13 + .13 * op, fd)) * det * sep * (.4 + .4 * op + .4 * g.bass);
  }
  col += cr_light(N, cc);
  cr_lay(col * mix(.25, 1.15, smoothstep(-.05, .85, q.y)), cv);
  }}
}
fn cr_ord(j: i32) -> f32 { return select(f32(j) * 3. - 1., f32(j) - 2., j > 1); }
// a row of heads along the floor
fn cr_floor(p: vec2f, W: f32, y0: f32, rise: f32, cw: f32, sd: f32, A: vec3f, B: vec3f) {
  if (!(p.y > y0 + rise + cw * .75 + .03)) {
  let i = floor(p.x / cw);
  for (var j = 0; j < 4; j++) {
    let c = i + cr_ord(3 - j);
    let hc = cr_h(vec2f(c + 300., sd));
    let a = hc.x;
    let b = hc.y;
    let cx = (c + .5 + (a - .5) * .5) * cw;
    let up = rise * smoothstep(.25, 1.05, abs(cx) / W);
    let R = cw * (.30 + .42 * b * b + .12 * a);
    cr_dome(p, vec2f(cx, y0 + up + (a - .5) * .05 - R * .35), R, step(.5, fract(b * 7.3)), a * 9. + sd, mix(A, B, .7 * fract(a * 5.)), mix(B, A, .7 * fract(b * 9.)));
  }
  }
}
// the reef, from the back to the front: what it is (0 a staghorn, 1 a fan, 2 tubes, 3 a row of heads), where, its angle;
// its spread or lean, size, count, number; its two colours (how much of the accent, how bright; how much, how much ink)
fn cr_item(i: i32) -> mat3x4f {
  switch i {
    case 0: { return mat3x4f(0., .50, -.52, 1.75, .70, .50, 4., 11., .1, 1., .1, 0.); }
    case 1: { return mat3x4f(0., 1.02, .06, 2.75, .6, .44, 4., 15., .1, 1., .1, 0.); }
    case 2: { return mat3x4f(0., .14, -.58, 1.6, .8, .26, 4., 19., .1, 1., .1, 0.); }
    case 3: { return mat3x4f(3., .07, -.42, 0., .10, .20, 0., 21., .1, 1., .1, 0.); }
    case 4: { return mat3x4f(1., .88, -.42, 1.84, 0., .70, 0., 2., .55, 1., .8, 0.); }
    case 5: { return mat3x4f(0., -.58, -.50, 1.40, .70, .52, 4., 31., .1, .8, .05, .2); }
    case 6: { return mat3x4f(0., -1.04, .12, .38, .55, .42, 4., 37., .6, .8, .9, 0.); }
    case 7: { return mat3x4f(2., .36, -.45, 0., .05, .20, 6., 8., .1, .9, .1, .15); }
    case 8: { return mat3x4f(3., 0., -.47, 0., .12, .18, 0., 25., .15, .8, .6, 0.); }
    case 9: { return mat3x4f(1., -.36, -.50, 1.78, 0., .34, 0., 6., .3, 1., .95, .0); }
    case 10: { return mat3x4f(0., .16, -.53, 1.5, .8, .18, 5., 51., .2, .8, .0, .25); }
    case 11: { return mat3x4f(0., -1.0, -.56, 1.22, .66, .70, 6., 43., 1., .72, 1., .12); }
    case 12: { return mat3x4f(2., .72, -.46, 0., .10, .32, 9., 5., .75, .85, 1., .08); }
    case 13: { return mat3x4f(0., 1.03, -.55, 2.0, .55, .54, 5., 47., .0, .85, .05, .22); }
    case 14: { return mat3x4f(2., -.40, -.51, 0., -.1, .19, 7., 17., .5, .85, 1., .08); }
    case 15: { return mat3x4f(3., .04, -.53, 0., .09, .17, 0., 29., 1., .7, .3, 0.); }
    case 16: { return mat3x4f(0., .33, -.58, 1.55, .85, .20, 6., 53., 1., .75, 1., .12); }
    case 17: { return mat3x4f(2., .06, -.56, 0., .1, .13, 6., 23., .1, .9, .05, .2); }
    case 18: { return mat3x4f(0., -.17, -.60, 1.6, .85, .19, 6., 57., .1, .85, .05, .22); }
    default: { return mat3x4f(3., .11, -.585, 0., .07, .15, 0., 33., .6, .7, .9, 0.); }
  }
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p = uv / g.f.x;
  let W = .5 * g.bres.x / g.bres.y;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let I = g.ink.rgb;
  cr_px = 1. / g.bres.y;
  cr_t = g.time;
  // the water: a little light from above, and shafts of it
  let sun = vec2f(-.18 * W, 1.05);
  let sv = p - sun;
  let sa = atan2(sv.x, -sv.y);
  let up = smoothstep(-.6, .62, p.y);
  var shaft = (.5 + .25 * sin(sa * 17. + t * 2.3) + .25 * sin(sa * 29. - t * 3.1 + 1.)) * (.5 + .28 * sin(sa * 53. - t * 4.7) + .22 * sin(sa * 83. + t * 5.9 + 2.)) * 1.9;
  shaft *= smoothstep(1.75, .35, length(sv)) * exp(-sa * sa * 1.1);
  cr_w = g.c0.rgb * .8 + C2 * (.035 + .13 * up * up);
  cr_c = vec3f(0.);
  cr_s = 1.;
  let far = min(W, 1.);
  for (var i = 19; i >= 0; i--) {
    if (cr_s < .01) { break; }
    if (i < 4) { cr_z = vec3f(.34, .50, .0042); } // (far: soft, blue-black)
    else if (i < 11) { cr_z = vec3f(.70, .16, .0010); } // (the middle distance)
    else { cr_z = vec3f(1., 0., 0.); }
    if (i == 3) { cr_c += cr_s * mix(C2, C1, .2) * shaft * .10; } // (the shafts fall before the far ones)
    let m = cr_item(i);
    let b = vec2f(m[0].y * W, m[0].z);
    let A = mix(C2, C1, m[2].x) * m[2].y;
    let B = mix(mix(C2, C1, m[2].z), I, m[2].w);
    let S = m[1].y * (.5 + .5 * far);
    if (m[0].x < .5) { cr_stag(p, b, m[0].w, m[1].x, S, i32(m[1].z), m[1].w, A, B); }
    else if (m[0].x < 1.5) { cr_fan(p, b, m[0].w, S, m[1].w, A, B); }
    else if (m[0].x < 2.5) { cr_tubes(p, b, S, i32(m[1].z), m[1].x, m[1].w, A, B); }
    else { cr_floor(p + vec2f(m[0].y, 0.), W, m[0].z, m[1].x, m[1].y, m[1].w, A, B); }
  }
  cr_c += cr_s * (cr_w + mix(C2, C1, .15) * shaft * .30 * g.f.w);
  // (quieter behind the words)
  let mid = (1. - smoothstep(.22, .62, abs(p.x) / W)) * smoothstep(-.42, -.20, p.y);
  return cr_c * (1. + .18 * g.bass) * (1. - .38 * mid);
}

//# Mandala
// Mandala: a true one, drawn in ink, gold and light — plate upon plate, the small ones lying on the large, each ring its
// own ornament: lotus petals with pearls along their edge and a drop within, veined leaves, round petals full of dots,
// scallops, lattice, lace, strings of beads. Sixteen-fold throughout, every shape a true distance, so each line is a pixel
// or two wide and smooth. Neighbouring rings turn against each other, a wave of light goes out from ring to ring, and the
// petals open on the beat. Painted from the middle outwards; what an upper plate hides is never worked out.
const VIG = false;
const MD_N = 27;
var<private> md_c: vec3f;  // the picture so far
var<private> md_s: f32;    // how much of what lies beneath still shows
var<private> md_px: f32;   // a pixel
fn md_cov(d: f32) -> f32 { return clamp(.5 - d / md_px, 0., 1.); }
// (a line along d = 0: w half its width, in pixels)
fn md_ln(d: f32, w: f32) -> f32 { return clamp(max(w, w * .00094 / md_px) + .5 - abs(d) / md_px, 0., 1.) * min(w * 2., 1.); }
fn md_h(i: f32) -> f32 { return hl(vec2f(i, 7.)); }
// a petal's half width along its height: broad low down, drawn in to a point (og: how much, as an onion dome is)
fn md_prof(s: f32, og: f32) -> f32 { return sin(3.14159 * (.27 + .73 * clamp(s, -.1, 1.35))) * (1. - og * smoothstep(.25, 1., s)); }
// a drop: round at a, r wide there, running out to a point at b (both up the middle)
fn md_drop(q: vec2f, a: f32, b: f32, r: f32) -> f32 {
  let s = clamp((q.y - a) / (b - a), 0., 1.);
  return length(vec2f(q.x, q.y - mix(a, b, s))) - r * (1. - s) * (1. + .6 * s);
}
// the rings, from the middle outwards: what (0 lotus, 1 round petal, 2 scallop, 3 lattice, 4 beads, 5 leaf, 6 lace), how
// many, the half step, the plate it's on; from and to which radius, half its width, how drawn in; the fill's and the
// line's share of the first accent, the fill's light
fn md_ring(i: i32) -> mat3x4f {
  switch i {
    case 0: { return mat3x4f(4., 1., 0., 0., .0, .014, .0110, 0., 1., 1., 1., 0.); }
    case 1: { return mat3x4f(5., 16., 0., 0., .012, .050, .0085, .2, 0., 1., .9, 0.); }
    case 2: { return mat3x4f(0., 16., .5, 0., .020, .078, .0135, .4, .9, 1., .7, 0.); }
    case 3: { return mat3x4f(4., 32., 0., 1., .078, .097, .0078, 0., 1., 1., .8, 0.); }
    case 4: { return mat3x4f(0., 16., 0., 2., .097, .168, .0215, .45, 0., 1., 1., 0.); }
    case 5: { return mat3x4f(5., 16., .5, 2., .100, .192, .0260, .25, .8, 1., .7, 0.); }
    case 6: { return mat3x4f(6., 48., 0., 3., .176, .222, 0., 0., .15, 1., .8, 0.); }
    case 7: { return mat3x4f(2., 32., 0., 3., .222, .245, .0215, 0., .9, 1., .8, 0.); }
    case 8: { return mat3x4f(1., 16., 0., 4., .225, .335, .0430, 0., 0., 1., 1.2, 0.); }
    case 9: { return mat3x4f(5., 16., .5, 4., .230, .372, .0520, .35, .75, 1., .9, 0.); }
    case 10: { return mat3x4f(3., 64., 0., 5., .325, .386, 0., 0., .1, 1., .8, 0.); }
    case 11: { return mat3x4f(4., 128., 0., 5., .386, .406, .0088, 0., 1., 1., 1., 0.); }
    case 12: { return mat3x4f(0., 16., 0., 6., .406, .590, .0790, .5, 0., 1., 1.25, 0.); }
    case 13: { return mat3x4f(0., 16., .5, 6., .415, .648, .0900, .45, .9, 1., .8, 0.); }
    case 14: { return mat3x4f(5., 32., .5, 6., .480, .640, .0480, .2, 0., 1., 1., 0.); }
    case 15: { return mat3x4f(3., 96., 0., 7., .560, .702, 0., 0., .05, 1., .8, 0.); }
    case 16: { return mat3x4f(4., 192., 0., 7., .702, .726, .0105, 0., 1., 1., 1., 0.); }
    case 17: { return mat3x4f(2., 32., 0., 8., .726, .796, .0690, 0., 0., 1., 1.1, 0.); }
    case 18: { return mat3x4f(2., 32., .5, 8., .752, .826, .0720, 0., .85, 1., .8, 0.); }
    case 19: { return mat3x4f(1., 32., 0., 9., .780, .900, .0560, 0., .1, 1., 1.1, 0.); }
    case 20: { return mat3x4f(0., 16., 0., 9., .800, 1.040, .1420, .5, .9, 1., .8, 0.); }
    case 21: { return mat3x4f(5., 16., .5, 9., .800, 1.110, .1480, .35, 0., 1., 1.1, 0.); }
    case 22: { return mat3x4f(6., 128., 0., 10., .960, 1.090, 0., 0., .8, 1., .6, 0.); }
    case 23: { return mat3x4f(4., 256., 0., 10., 1.090, 1.118, .0120, 0., 1., 1., 1., 0.); }
    case 24: { return mat3x4f(0., 32., 0., 11., 1.118, 1.290, .0950, .5, 0., 1., 1.1, 0.); }
    case 25: { return mat3x4f(5., 32., .5, 11., 1.118, 1.350, .1000, .3, .85, 1., .8, 0.); }
    default: { return mat3x4f(3., 160., 0., 12., 1.180, 9.000, 0., 0., .05, 1., .7, 0.); }
  }
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let p = uv / g.f.x;
  let r = length(p);
  let a = atan2(p.y, p.x);
  let I = g.ink.rgb;
  md_px = 1. / g.bres.y;
  md_c = vec3f(0.);
  md_s = 1.;
  let calm = mix(.30, 1., smoothstep(.10, .52, length(p * vec2f(min(.62, .28 * g.bres.x / g.bres.y + .12), 1.)))); // (finer and dimmer, for the words)
  for (var i = 0; i < MD_N; i++) {
    let m = md_ring(i);
    let kind = i32(m[0].x);
    let r0 = m[1].x;
    var r1 = m[1].y;
    let H0 = r1 - r0;
    // the wave of light, and the petals' breath with it
    let wv = pow(.5 + .5 * cos(6.2832 * (g.time * .15 - (r0 + r1 * .5) * .62)), 5.) * select(1., .6, i == 26) * mix(.35, 1., calm);
    let band = kind == 3 || kind == 4 || kind == 6;
    let grow = .05 * wv + .13 * g.bass;
    if (!band) { r1 += H0 * grow * .7; }
    if (r > r1 + .03) { continue; }
    let H = r1 - r0;
    let w = m[1].z * select(1. + grow, 1., band);
    let pl = m[0].w;
    let dir = select(-1., 1., (i32(pl) & 1) == 0);
    let nn = m[0].y;
    let seg = 6.2832 / nn;
    let th = a + dir * g.time * (.026 + .018 / (.35 + r0)) + 1.5708 / 16. * pl + m[0].z * seg;
    let cell = floor(th / seg + .5);
    let al = th - cell * seg;
    let q = vec2f(sin(al), cos(al)) * r;
    let y = q.y - r0;
    let s = y / H;
    let CF = mix(g.c2.rgb, g.c1.rgb, m[2].x);
    let CL = mix(g.c2.rgb, g.c1.rgb, m[2].y);
    let fine = H / .18; // (the ornament's size, against a large petal's)
    var d = r - r1;
    var fill = CF * .12;
    var line = 0.;   // the lines in the first colour
    var hot = 0.;    // those in ink
    var tint = 0.;   // light in the fill
    switch kind {
      case 0, 5: { // the pointed petals
        let og = m[1].w;
        let W = md_prof(s, og);
        let dW = (md_prof(s + .02, og) - md_prof(s - .02, og)) * 25.;
        let sl = sqrt(1. + dW * dW * w * w / (H * H));
        d = (abs(q.x) - w * W) / sl;
        let ins = w * .13;
        line = max(md_ln(d, 1.0), md_ln(d + ins, .45));
        let inner = md_cov(d + ins);
        let u = q.x / max(w * W, .0001);
        if (kind == 0) {
          // three outlines, pearls between two of them, strokes from the foot, and a drop that holds a drop
          let in2 = ins * 2.35;
          line = max(line, md_ln(d + in2, .6));
          if (w > .02) {
            let sp = ins * 1.25;
            let sy = dW * w / H;
            let yf = y + (d + ins * 1.68) * sy / sl; // (the edge's nearest point, its height)
            let cs = sp / sqrt(1. + .6 * sy * sy);
            let pe = length(vec2f(d + ins * 1.68, (fract(yf / cs) - .5) * cs * sl)) - ins * .34;
            hot = max(hot, md_cov(pe) * step(.06, s) * step(s, .93) * .9);
          }
          let in3 = md_cov(d + in2);
          let dr = md_drop(q, r0 + H * .36, r0 + H * .80, w * .34);
          let stro = abs(fract(u * 5.5 + .5) - .5) / 5.5 * w * W / sl;
          line = max(line, md_ln(stro, .4) * in3 * (1. - smoothstep(.25, .80, s)) * .75 * md_cov(-dr - w * .08));
          line = max(line, md_ln(dr, .8) * in3);
          line = max(line, md_ln(dr + w * .10, .4) * in3);
          let eye = length(vec2f(q.x, y - H * .37));
          hot = max(hot, md_cov(eye - w * .085));
          line = max(line, md_ln(eye - w * .16, .5));
          hot = max(hot, md_cov(length(vec2f(q.x, y - H * .52)) - w * .045) * .9);
          hot = max(hot, md_cov(length(vec2f(q.x, y - H * .60)) - w * .030) * .8);
          tint = md_cov(dr) * .9;
        } else {
          // a leaf: its midrib and its veins, one half in shade
          let vs = H / 11.;
          let vy = y - abs(q.x) * .95 + q.x * q.x / w * .35;
          let vd = (abs(fract(vy / vs) - .5) - 0.) * vs * .72;
          line = max(line, md_ln(vd, .45) * inner * smoothstep(.04, .14, s) * .85);
          line = max(line, md_ln(q.x, .8) * inner);
          let bl = fract(vy / vs); // (each blade between two veins, rounded)
          tint = select(.25, 1., q.x > 0.) * inner * (.35 + 1.5 * bl * bl);
          let mid = fract(vy / vs + .5) - .5;
          if (w > .05) { // (a bead at the outer end of each vein)
            hot = max(hot, md_cov(length(vec2f(d + ins * 2.1, mid * vs * .72)) - ins * .30) * step(.10, s) * step(s, .86) * .9);
          }
          hot = max(hot, md_cov(length(vec2f(q.x, y - H * 1.0)) - w * .07) * .9);
        }
        fill = CF * (.07 + .26 * s * s + .34 * exp(d / (w * .16)));
      }
      case 1: { // a round petal, full of dots
        let yc = r1 - w;
        let z = clamp((q.y - r0) / (yc - r0), 0., 1.);
        let o = vec2f(q.x, q.y - mix(r0, yc, z));
        d = length(o) - w * mix(.45, 1., z * z * (3. - 2. * z));
        let c = vec2f(q.x, q.y - yc);
        let rc = length(c);
        let ac = atan2(c.x, c.y);
        line = max(md_ln(d, 1.), md_ln(d + w * .12, .45));
        let k = 14.;
        let da = (fract(ac / 6.2832 * k + .5) - .5) * 6.2832 / k;
        hot = md_cov(length(vec2f(sin(da), cos(da)) * rc - vec2f(0., w * .66)) - w * .085);
        line = max(line, md_ln(rc - w * .46, .7));
        line = max(line, md_ln(rc - w * (.30 + .07 * cos(ac * 8.)), .5));
        hot = max(hot, md_cov(rc - w * .13));
        line = max(line, md_ln(abs(q.x) - w * .16 * (1. - z), .45) * md_cov(d + w * .1) * md_cov(w * .84 - rc));
        tint = md_cov(rc - w * .46) * .9;
        fill = CF * (.08 + .20 * s + .34 * exp(d / (w * .18)));
      }
      case 2: { // scallops, arch within arch
        d = length(vec2f(q.x, max(y, 0.))) - w;
        line = max(md_ln(d, 1.), md_ln(d + w * .14, .45));
        line = max(line, md_ln(d + w * .50, .6));
        let ac = atan2(q.x, y);
        let k = 18.;
        let da = (fract(ac / 6.2832 * k + .5) - .5) * 6.2832 / k;
        let rc = length(vec2f(q.x, y));
        hot = md_cov(length(vec2f(sin(da), cos(da)) * rc - vec2f(0., w * .68)) - w * .075);
        line = max(line, md_ln(abs(fract(ac / 6.2832 * k + .5) - .5) * 6.2832 / k * rc, .4) * md_cov(d + w * .50) * smoothstep(.16, .22, rc / w) * .7);
        hot = max(hot, md_cov(rc - w * .15));
        tint = md_cov(d + w * .5) * .5;
        fill = CF * (.08 + .40 * exp(d / (w * .22)) + .12 * rc / w);
      }
      case 3: { // a lattice, a dot at each crossing and in each eye
        let bh = min(H, .13) * .5;
        let v = y / bh;
        let uu = th / seg;
        let gs = inverseSqrt(1. / (seg * seg * r * r) + 1. / (bh * bh));
        let e1 = abs(fract(uu + v) - .5);
        let e2 = abs(fract(uu - v) - .5);
        line = max(md_ln((.5 - e1) * gs, .6), md_ln((.5 - e2) * gs, .6));
        line = max(line, max(md_ln(e1 * gs * 1., 0.) , md_ln(d + .003, .9)));
        let k1 = vec2f((.5 - e1) * gs, (.5 - e2) * gs);
        let k2 = vec2f(e1, e2) * gs;
        hot = max(md_cov(length(k1) - gs * .13), md_cov(length(k2) - gs * .10) * .7);
        line = max(line, md_ln(max(k2.x, k2.y) - gs * .24, .45) * .8);
        tint = md_cov(max(k2.x, k2.y) - gs * .24) * .55;
        fill = CF * .20;
      }
      case 4: { // a string of beads, each lit from the middle
        let c = vec2f(q.x, q.y - select((r0 + r1) * .5, 0., nn < 2.));
        let b = length(c) - w;
        let nz = sqrt(max(1. - dot(c, c) / (w * w), 0.));
        let lit = .22 + .55 * max(-c.y / w * .6 + nz * .75, 0.) + .9 * pow(max(-c.y / w * .55 + nz * .8, 0.), 12.);
        fill = mix(CF * .05, mix(CF, I, .25) * lit * (.65 + .5 * wv), md_cov(b));
        line = max(md_ln(r - r1 + md_px, .7), md_ln(r - r0 - md_px, .7) * step(.001, r0));
      }
      default: { // lace: two strands winding round one another, loops and picots
        let v = y / H;
        let fr = al / seg; // (-.5 to .5)
        let wd = seg * r;
        let c1 = cos(fr * 6.2832);
        let sl = inverseSqrt(1. + pow(sin(fr * 6.2832) * 6.2832 * H * .16 / wd, 2.));
        line = max(md_ln((v - .74 - .16 * c1) * H * sl, .7), md_ln((v - .74 + .16 * c1) * H * sl, .7));
        let f2 = fract(fr * 2. + .5) - .5;
        line = max(line, md_ln(length(vec2f(f2 * wd * .5, (v - .42) * H)) - min(wd * .22, H * .12), .6));
        hot = md_cov(length(vec2f(f2 * wd * .5, (v - .42) * H)) - min(wd, H) * .05);
        hot = max(hot, md_cov(length(vec2f(fr * wd, (v - .74) * H)) - min(wd, H) * .055));
        line = max(line, max(md_ln(d + .002, .9), md_ln((v - .25) * H, .6)));
        line = max(line, md_ln(abs(f2) * wd * .5, .45) * step(v, .25) * .7);
        fill = CF * .16;
      }
    }
    let cv = md_cov(d);
    if (cv > 0.) {
      let lum = calm * (1.0 + 1.05 * wv + .55 * g.bass);
      var col = g.c0.rgb * .6 + (fill + CF * tint * .22) * (.95 + 1.0 * wv + .4 * g.bass) * mix(.45, 1., calm);
      let glow = exp(-abs(d) / .005) * .16;
      col = mix(col, mix(CL, I, .18 + .25 * wv) * lum, line * .92);
      col = mix(col, mix(CL, I, .72) * lum * 1.05, hot * .95);
      col += CL * glow * lum;
      md_c += md_s * cv * col;
      md_s *= 1. - cv;
      if (md_s < .01) { break; }
    }
    md_s *= 1. - .62 * exp(-max(d, 0.) / (.006 + .012 * min(fine, 1.))); // (its shadow on the plate below)
  }
  let cor = 1. - .30 * smoothstep(.55, 1.35, r);
  // (calmer where the words lie, the whole width of the stage: lines still to come are faint)
  let q = uv / g.f.x / vec2f(.5 * g.bres.x / g.bres.y, .5);
  let lay = mix(.5, 1., smoothstep(.5, 1.15, length((q - vec2f(0., .14)) * vec2f(.8, 1.3))));
  return md_c * cor * lay * min(g.f.w, 1.35);
}
