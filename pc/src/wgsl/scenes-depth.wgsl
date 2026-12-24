// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Backgrounds of depth, each from its "//# Name" line to the next (gfx.rs).

//# Glass Tiles
// Glass Tiles: a wall of square glass tiles, bevelled and rounded, over the whole window, a streak of light sweeping
// behind it. Where the light passes, the tiles come up out of the wall toward us as thick blocks of glass, their rims
// alight, shadowing and lighting their neighbours, and sink back behind it; on the beat others come up on their own.
// Each pixel's ray walks the few cells it crosses from the tallest tile's height down to the wall, the blocks laid over
// each other front to back by how much of the pixel each covers (so every edge is smooth).
const VIG = false;
const GT_D = 1.5;   // the eye's height over the wall
const GT_H = .38;   // the tallest a tile gets
// (a rounded square's distance: half its side b, its corners r)
fn gtBox(q: vec2f, b: f32, r: f32) -> f32 {
  let d = abs(q) - (b - r);
  return length(max(d, vec2f(0.))) + min(max(d.x, d.y), 0.) - r;
}
// (the light behind the wall at p: x the streak, y its white-hot heart, z the second colour's haze)
fn gtLight(p: vec2f) -> vec3f {
  let T = g.time;
  let u = p.x * .8 - p.y * .6 + .1 * sin(p.y * 2.4 + p.x + T * .23) - T * .13;
  let k = u / 1.25;
  let x = (fract(k) - .5) * 1.25;
  let v = p.x * .6 + p.y * .8;
  let w = .2 + .06 * sin(v * 3.1 + T * .5 + floor(k) * 2.);
  let run = .72 + .28 * sin(v * 5. - T * 1.1 + floor(k) * 1.7);
  let a = exp(-x * x / (w * w)) * run;
  let y = (fract(k + .42) - .5) * 1.25;
  let b = exp(-y * y / .03) * (.5 + .5 * sin(v * 3.4 + T * .7)) * .5;
  return vec3f(a + b * .5, exp(-x * x / (w * w * .1)) * run * run, exp(-x * x * 5.) * .5 + b);
}
// (how far up a tile stands, 0…1)
fn gtUp(id: vec2f, s: f32) -> f32 {
  let r = hl(id + 700.);
  let l = gtLight((id + .5) * s - vec2f(g.time * .012, 0.));
  let lone = smoothstep(.72, 1., sin(g.time * (.5 + .4 * r) + r * 40.));
  return clamp(smoothstep(.12, .95, l.x) * (.7 + .3 * r) + lone * (.14 + .75 * g.bass), 0., 1.);
}
// (what the raised tiles round a point do to it, at the height up over the wall: x their shadow's dark, y their rims' light)
fn gtNear(w: vec2f, cell: vec2f, up: f32, s: f32) -> vec2f {
  var sh = 1.;
  var gl = 0.;
  for (var i = 0; i < 9; i++) {
    if (i == 4 && up >= 0.) { continue; }
    let id = cell + vec2f(f32(i % 3) - 1., f32(i / 3) - 1.);
    let dz = gtUp(id, s) - max(up, 0.);
    if (dz <= .02) { continue; }
    let q = w - (id + .5) * s;
    let d = gtBox(q - vec2f(.045, -.07) * dz, s * .47, s * .12);
    let soft = .012 + .05 * dz;
    sh *= 1. - min(dz * 1.6, .85) * (1. - smoothstep(-soft, soft, d));
    gl += dz * dz * exp(-max(gtBox(q, s * .47, s * .12), 0.) / (.3 * s));
  }
  return vec2f(sh, gl);
}
fn gtCol(l: vec3f) -> vec3f {
  return g.c1.rgb * l.x * 1.05 + g.ink.rgb * l.y * .45 + g.c2.rgb * l.z * .55;
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let p = uv / g.f.x;
  let px = 1. / g.bres.y;
  let s = .135 / sqrt(g.f.x) * mix(.72, 1., clamp(g.bres.x / g.bres.y - .6, 0., 1.)); // (smaller in a narrow window)
  let eye = vec2f(.12 * sin(T * .21), .08 * cos(T * .17)); // (the eye sways, so the blocks lean)
  let pan = vec2f(T * .012, 0.);
  let hf = s * .47;
  let rc = s * .13;
  let bev = s * .13;
  // the ray in the wall's plane: from a (the tallest top) to p (the wall)
  let dir = (p - eye) / GT_D;
  var a = p - dir * GT_H + pan;
  let e = p + pan;
  var cell = floor(a / s);
  let last = floor(e / s);
  let stp = sign(dir);
  var col = vec3f(0.);
  var left = 1.;
  for (var i = 0; i < 7; i++) {
    let c = (cell + .5) * s;
    let up = gtUp(cell, s);
    let z = up * GT_H;
    let q0 = e - dir * z - c; // where the ray meets the top's height
    let q1 = e - c;           // and the wall's
    // the nearest the ray comes to the block on its way down
    var lo = 0.;
    var hi = 1.;
    for (var j = 0; j < 5; j++) {
      let m1 = mix(lo, hi, .4);
      let m2 = mix(lo, hi, .6);
      if (gtBox(mix(q0, q1, m1), hf, rc) < gtBox(mix(q0, q1, m2), hf, rc)) { hi = m2; } else { lo = m1; }
    }
    let dt = gtBox(q0, hf, rc);
    let m = (lo + hi) * .5;
    let dh = min(dt, gtBox(mix(q0, q1, m), hf, rc));
    let hull = clamp(.5 - dh / px, 0., 1.);
    if (hull > 0.) {
      let top = clamp(.5 - dt / px, 0., 1.);
      let rnd = hl(cell + 300.);
      let w0 = c - pan;
      // the top: a flat face, its edge rounded off; light from behind bent by both
      let k = clamp(1. + dt / bev, 0., 1.);
      let ed = normalize(max(abs(q0) - (hf - rc - bev), vec2f(0.)) * sign(q0) + vec2f(1e-5));
      let tilt = (vec2f(rnd, hl(cell + 90.)) - .5) * .12; // (no two laid quite flat)
      let nn = ed * k * k * .9 + tilt;
      let l = gtLight(w0 + q0 * (1. - .5 * up) - nn * (.09 + .16 * up));
      // (one come up on its own burns in the second colour)
      let tint = mix(mix(g.c2.rgb, g.c1.rgb, .25), g.c1.rgb, smoothstep(.1, .4, gtLight(w0).x));
      let lc = gtCol(l) + (tint - g.c1.rgb) * l.x * .6 + tint * up * .16;
      var face = g.c0.rgb * .75 + lc * (.2 + .95 * up * smoothstep(-.75, .45, dot(q0, vec2f(-.5, .86)) / s)) * (.8 + .3 * rnd);
      face += (g.c1.rgb * .05 + g.c2.rgb * .05) * (.3 + .7 * rnd) * (.6 - q0.y / s); // (the room in it)
      // (the block's foot, seen through it: a second, smaller frame deep in the glass)
      let foot = gtBox(mix(q0, q1, .55), hf * (1. - .2 * up), rc) + s * .05;
      face *= 1. - .35 * up * smoothstep(-px * 2., px * 4., foot);
      face += lc * .5 * up * exp(-foot * foot / (2.4 * px * px + .00001));
      // (a pane of the room's light lying across the glass)
      let gx = dot(q0 / s + tilt * 3., vec2f(.55, -.83)) + .25 - .5 * up;
      face += mix(g.c1.rgb, g.ink.rgb, .6) * (.012 + .05 * up) * smoothstep(0., .02, gx) * smoothstep(.34, .3, gx) * (1. - k);
      let nr = gtNear(e - dir * z, cell, up, s);
      face = face * nr.x + g.c1.rgb * nr.y * (.22 + .6 * k);
      let spec = max(dot(ed, normalize(vec2f(-.5, .86))), 0.);
      face += mix(tint, g.ink.rgb, .3) * k * k * (spec * spec * (.11 + .9 * up) + .05 * up);
      let rim = exp(-pow((dt + bev * .22) / (bev * .13 + px), 2.));
      face += mix(tint, g.ink.rgb, .1 + .6 * up * up) * rim * (.05 + 1.5 * up);
      // its side: thick glass, the light welling up from its foot
      var wall = vec3f(0.);
      if (top < 1.) {
        var out = 0.; // (where the ray goes in: between the top and its nearest to the middle)
        var ins = m;
        for (var j = 0; j < 6; j++) {
          let h1 = (out + ins) * .5;
          if (gtBox(mix(q0, q1, h1), hf, rc) > 0.) { out = h1; } else { ins = h1; }
        }
        let wz = (out + ins) * .5; // 0 at the top, 1 at the wall
        let qs = mix(q0, q1, wz);
        let ws = normalize(max(abs(qs) - (hf - rc), vec2f(0.)) * sign(qs) + vec2f(1e-5));
        let ls = gtCol(gtLight(w0 + qs * 1.15));
        let sun = .35 + .65 * max(dot(ws, vec2f(-.5, .86)), 0.);
        wall = g.c0.rgb * .4 + ls * (.1 + .8 * wz * wz) * (.5 + sun) + mix(tint, g.c2.rgb, wz * .6) * up * (.1 + .5 * exp(-wz * 5.)) * sun;
      }
      col += left * hull * mix(wall, face, top);
      left *= 1. - hull;
      if (left < .01) { break; }
    }
    if (all(cell == last)) { break; }
    // the next cell along
    let to = ((cell + max(stp, vec2f(0.))) * s - a) / (select(dir, vec2f(1e-6), abs(dir) < vec2f(1e-6)));
    if ((to.x < to.y && cell.x != last.x) || cell.y == last.y) { cell.x += stp.x; } else { cell.y += stp.y; }
  }
  // the grout
  if (left > 0.) {
    let nr = gtNear(e, last, -1., s);
    col += left * ((g.c0.rgb * .25 + gtCol(gtLight(p)) * .75) * nr.x + g.c1.rgb * nr.y * .3);
  }
  col *= (.75 + .25 * g.f.w) * (1. + .25 * g.bass);
  col *= 1. - .68 * exp(-dot(p, p * vec2f(1., 5.)) * 2.2) * smoothstep(0., .75, max(col.r, max(col.g, col.b))); // (calmer behind the words)
  // the brightest rolled off to the ink, never clipped flat
  let m = max(col.r, max(col.g, col.b));
  let o = max(m - .7, 0.);
  return mix(col * select(1., (.7 + .3 * (1. - exp(-o * 2.2))) / max(m, 1e-4), o > 0.), g.ink.rgb, .85 * (1. - exp(-o * o * 1.1)));
}

//# Tunnel
// Tunnel: flying down a winding tube. Its wall is built of ribs and dark metal panels, some of them lit; every fourth
// rib is a ring of light coming at us, four strips of light run along it with sparks racing down them, and the polished
// floor and walls mirror it all; haze swallows the far end, which swings as the tube turns. Each pixel's ray is marched
// to the wall (gathering the rings' glow in the haze on its way), then once more from there for what it mirrors.
const VIG = false;
const TN_R = 1.;
const TN_F = .56; // the floor, under the middle
const TN_N = 1024.; // everything along the tube repeats after this, so the numbers stay small for hours
fn tnPath(z: f32) -> vec2f {
  let w = 6.28318 / TN_N;
  return vec2f(sin(z * w * 31.) * 2.6 + sin(z * w * 53.) * .9, cos(z * w * 41.) * 1.6 + sin(z * w * 67.) * .5);
}
fn tnMap(p: vec3f) -> f32 {
  let q = p.xy - tnPath(p.z);
  let rz = abs(p.z - round(p.z));
  let rib = .075 * (1. - smoothstep(.04, .15, rz));
  return min(TN_R - length(q) - rib, q.y + TN_F - rib * .12);
}
// (how bright the ring of light at k is now: a wave running down the tube)
fn tnRing(k: f32) -> f32 {
  return .62 + .38 * sin(k * 1.1 - g.time * 2.6) + g.bass * .7;
}
fn tnTint(k: f32) -> vec3f {
  return mix(g.c1.rgb, g.c2.rgb, fract(k * .5) * 2.); // (turn and turn about)
}
// (the wall at p, as lit and as alight: fw the pixel's size there, along the tube and across it)
fn tnWall(p: vec3f, fw: vec2f) -> vec3f {
  let T = g.time;
  let q = p.xy - tnPath(p.z);
  let floored = q.y < -TN_F + .03;
  let an = atan2(q.x, q.y); // 0 at the top
  // the panels: across the wall, then across the floor
  var u = an * 2.2282; // (fourteen round)
  if (floored) { u = q.x * 3.2 + 40.; }
  let iz = floor(p.z);
  let id = vec2f(floor(u), fmod(iz, TN_N));
  let rz = abs(p.z - round(p.z));
  let k4 = round(p.z / 4.);
  let dz = abs(p.z - k4 * 4.);
  let hh = hl(id + 50.);
  let h2 = hl(id + vec2f(500., 90.));
  // the rings' light on the wall
  let kk = fmod(k4, TN_N / 4.);
  let k2 = fmod(k4 + select(-1., 1., p.z > k4 * 4.), TN_N / 4.);
  let lit = tnTint(kk) * tnRing(kk) * (.15 / (.2 + dz * dz) + .07) + tnTint(k2) * tnRing(k2) * (.15 / (.2 + (4. - dz) * (4. - dz)) + .07);
  let fu = fract(u);
  let eu = min(fu, 1. - fu) / 2.2;
  let gap = smoothstep(.012, .022 + fw.y, eu) * smoothstep(.1, .13 + fw.x, rz);
  let shade = (.25 + .75 * hh) * (.55 + .45 * smoothstep(.1, .45, rz));
  var col = (g.c0.rgb * .5 + g.c2.rgb * .025) + lit * (.1 + .62 * shade * gap);
  col += lit * .45 * (1. - smoothstep(.06, .1 + fw.x, rz)); // the ribs stand out into the light
  // the lit panels
  let on = step(.7, h2) * select(1., 0., floored);
  let ins = smoothstep(.04, .05 + fw.y, eu) * smoothstep(.16, .18 + fw.x, rz);
  let bars = mix(.5, smoothstep(.1, .5, abs(fract(p.z * 8.) - .5) * 2.), smoothstep(.09, .03, fw.x));
  let beat = .6 + .4 * sin(T * (1. + 2. * hh) + h2 * 60.);
  col += mix(g.c1.rgb, g.c2.rgb, step(.5, hh)) * on * ins * bars * beat * (.9 + .6 * g.bass) * (.45 + 1.1 * smoothstep(.2, .0, abs(fu - .5)));
  // four strips of light along the tube, sparks racing down them
  var sd = abs(abs(an) - .62) ;
  let low = abs(abs(q.x) - .74) + abs(q.y + TN_F) * .5;
  sd = min(sd, low);
  let sw = .009 + fw.y * .7;
  let run = fract(p.z / 8. - T * .9 + select(0., .5, q.x > 0.));
  let spark = pow(run, 7.) * (1. - smoothstep(.985, 1., run));
  let sc = select(g.c1.rgb, g.c2.rgb, q.y > 0.);
  col += (sc * (.5 + 2. * spark) + g.ink.rgb * spark * 1.4) * exp(-sd * sd / (sw * sw)) * min(1., .012 / sw + .15);
  col += sc * (.06 + .5 * spark) * exp(-sd * 14.);
  // the rings
  let rw = .022 + fw.x * .5;
  let ring = exp(-dz * dz / (rw * rw)) * min(1., .03 / rw + .1);
  col += mix(tnTint(kk), g.ink.rgb, .6) * ring * tnRing(kk) * 2.6 * select(1., .35, floored);
  let rib = exp(-rz * rz / (rw * rw * .2)) * min(1., .012 / rw + .1); // (the others a thread of it)
  col += tnTint(kk) * rib * .5;
  return col;
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let pp = uv / g.f.x;
  let z0 = fract(T * 2.6 / TN_N) * TN_N;
  let c0 = tnPath(z0);
  let ahead = tnPath(z0 + 3.5) - c0;
  var ro = vec3f(c0 + vec2f(0., -.02), z0);
  let f = normalize(vec3f(ahead, 3.5));
  let roll = -ahead.x * .22;
  let up0 = vec3f(sin(roll), cos(roll), 0.);
  let r = normalize(cross(up0, f));
  let up = cross(f, r);
  var rd = normalize(f * .72 + r * pp.x + up * pp.y);
  let px = 1. / (g.bres.y * .72);
  var s = .55;
  var glow = vec3f(0.);
  var d = 0.;
  for (var i = 0; i < 84; i++) {
    let p = ro + rd * s;
    d = tnMap(p);
    if (d < .0015 * s || s > 26.) { break; }
    let st = max(d * .62, .003);
    // the rings' light caught in the haze
    let k4 = round(p.z / 4.);
    let kk = fmod(k4, TN_N / 4.);
    let o = vec2f(TN_R - .08 - length(p.xy - tnPath(p.z)), p.z - k4 * 4.);
    glow += tnTint(kk) * tnRing(kk) * st * .02 / (.01 + dot(o, o)) * exp(-s * .13);
    s += st;
  }
  let p = ro + rd * s;
  let q = p.xy - tnPath(p.z);
  let sl = (tnPath(p.z + .05) - tnPath(p.z - .05)) * 10.;
  let floored = q.y < -TN_F + .03;
  let qn = select(-normalize(q), vec2f(0., 1.), floored);
  let nn = normalize(vec3f(qn, -dot(qn, sl)));
  let co = max(-dot(nn, rd), .03);
  let fw = vec2f(s * px / co, s * px);
  var col = tnWall(p, fw);
  // what it mirrors
  let rr = reflect(rd, nn);
  var s2 = .05;
  for (var i = 0; i < 18; i++) {
    let d2 = tnMap(p + rr * s2);
    if (d2 < .004 * s2 || s2 > 12.) { break; }
    s2 += max(d2 * .9, .02);
  }
  let fr = select(.16, .42, floored) + .5 * pow(1. - co, 4.);
  col += tnWall(p + rr * s2, vec2f(fw.x, fw.y) + .03 * s2) * fr * exp(-s2 * .25);
  let haze = exp(-s * s * .012 - s * .03);
  col = col * haze + g.c0.rgb * (1. - haze) + glow * .9;
  col *= .7 + .3 * g.f.w;
  col *= 1. - .5 * exp(-dot(pp, pp * vec2f(1., 5.)) * 5.); // (calmer behind the words)
  let m = max(col.r, max(col.g, col.b));
  let o = max(m - .7, 0.);
  return mix(col * select(1., (.7 + .3 * (1. - exp(-o * 2.2))) / max(m, 1e-4), o > 0.), g.ink.rgb, .8 * (1. - exp(-o * o * .8)));
}

//# Deep Field
// Deep Field: the deepest photograph of the sky, flown through: thousands of far galaxies of every kind (spirals seen
// from every side, ellipses, edge-on slivers with their lane of dust, smudges) and a few near stars with fine spikes, on
// black. Eleven sheets of cells, each cell one galaxy or none, each sheet growing toward us as it comes, sliding past
// faster the nearer it is, fading in far off and out close by, then starting again far away with new ones.
const VIG = false;
const DF_N = 11.;
// (one galaxy: d from its middle in its own radii, k four numbers of its own, px a pixel in its radii, big 0…1 how near)
fn dfGalaxy(d0: vec2f, k: vec4f, px: f32, big: f32) -> vec3f {
  let a = k.x * 6.28318;
  let d = vec2f(d0.x * cos(a) + d0.y * sin(a), d0.y * cos(a) - d0.x * sin(a));
  let warm = mix(g.c1.rgb, g.c2.rgb, smoothstep(.35, .65, k.w));
  let cool = mix(g.c2.rgb, g.c1.rgb, smoothstep(.35, .65, k.w));
  let soft = px * .8;
  if (k.y < .34) { // an ellipse: all core
    let q = vec2f(d.x, d.y / mix(.45, 1., k.z));
    let r = sqrt(dot(q, q) + soft * soft);
    return mix(warm, g.ink.rgb, .3 + .5 * exp(-r * 9.)) * exp(-5.2 * sqrt(r)) * 4.2 * smoothstep(1., .5, r);
  }
  let tilt = mix(.14, 1., k.z * k.z);
  let q = vec2f(d.x, d.y / tilt);
  let r = sqrt(dot(q, q) + soft * soft);
  if (r > 1.) { return vec3f(0.); }
  let edge = smoothstep(1., .55, r);
  // the bulge, round whatever the tilt
  let rb = length(vec2f(d.x, d.y / mix(.6, 1., k.z)));
  var col = mix(warm, g.ink.rgb, .65) * exp(-dot(vec2f(rb, soft), vec2f(rb, soft)) * 90.) * 1.1;
  col += mix(warm, g.ink.rgb, .25) * exp(-rb * 11.) * .9;
  if (k.y > .9) { // a smudge, out of shape
    let w = .4 + .9 * n(d * 3. + k.xy * 90.);
    return (col * .3 + mix(cool, g.ink.rgb, .15) * exp(-r * 3.4) * w * 1.1) * edge;
  }
  // the disc and its arms, wound by their own amount, turning
  let turn = select(-1., 1., k.w > .5);
  let th = atan2(q.y, q.x) * turn;
  let arms = select(2., 3., fract(k.w * 17.) > .7);
  let ph = th * arms - (4. + 5. * fract(k.z * 13.)) * log(r + .04) * arms * .5 - g.time * .12;
  let arm = .5 + .5 * cos(ph);
  var detail = 1.;
  if (big > .02) { // (near enough to see: knots of new stars along the arms, lanes of dust)
    let kn = n(q * 9. + k.xy * 70.) * .6 + n(q * 21. + k.zw * 70.) * .6;
    detail = mix(1., .25 + 1.5 * kn * kn * 1.5, big);
  }
  let sharp = mix(1.6, 3., big);
  let disc = exp(-r * 3.3) * (.22 + 1.5 * pow(arm, sharp) * smoothstep(.03, .22, r)) * detail;
  col += mix(cool, g.ink.rgb, .12 + .25 * arm * detail * .6) * disc * 1.25 * mix(1.3, .8, tilt);
  // the dust across one seen from its side
  let lane = smoothstep(.36, .22, tilt) * exp(-d.y * d.y / (.0011 + soft * soft)) * smoothstep(.8, .1, r);
  return col * (1. - .8 * lane) * edge;
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let p0 = uv / g.f.x;
  let ro = .12 * sin(T * .05);
  let p = vec2f(p0.x * cos(ro) - p0.y * sin(ro), p0.x * sin(ro) + p0.y * cos(ro)) - vec2f(.22 * sin(T * .07), .12 * cos(T * .09));
  let px = 1. / g.bres.y;
  var col = g.c0.rgb * .35;
  let sheets = select(8., DF_N, g.qf > .9);
  for (var i = 0; i < 11; i++) {
    if (f32(i) >= sheets) { break; }
    let x = f32(i) / sheets + T * .026;
    let d = fract(x);          // 0 far, 1 here
    let seed = fmod(floor(x), 997.) * 7. + f32(i) * 31.;
    let z = 52. * exp2(-d * 5.5); // cells in the window's height
    let an = hl(vec2f(seed, 3.)) * 6.28;
    let rp = vec2f(p.x * cos(an) - p.y * sin(an), p.x * sin(an) + p.y * cos(an));
    let wz = vec2f(T * .11, T * .035);
    let w = rp * z + vec2f(wz.x * cos(an) - wz.y * sin(an), wz.x * sin(an) + wz.y * cos(an)) + hl(vec2f(seed, 9.)) * 400.;
    let id = floor(w);
    let k = vec4f(hl(id + seed), hl(id + seed + 171.), hl(id - seed + 313.), hl(id + seed * 2. + 57.));
    let k5 = hl(id - seed * 3. + 911.);
    // (they gather in threads and clusters, with dark between)
    let crowd = smoothstep(.2, .75, n((id + .5) * .16 + seed));
    if (k5 > .35 + .6 * crowd) { continue; }
    let k6 = fract(k5 * 37.);
    let big = smoothstep(.35, .75, d);
    let rad = mix(.1, .46, k6 * k6 * mix(1., k6, 1. - big));
    let c = .5 + (vec2f(fract(k.x * 91.), fract(k.y * 53.)) - .5) * (1. - 2. * rad);
    let q = (fract(w) - c) / rad;
    if (dot(q, q) > 1.) { continue; }
    let a = smoothstep(0., .12, d) * smoothstep(1., .86, d) * mix(.85, 1.1, big) * (.55 + .6 * k.w);
    col += dfGalaxy(q, k, px * z / rad, big) * a * mix(1.25, 1.5, big);
  }
  // the near stars: a hard point, a soft glow, four fine spikes
  for (var i = 0; i < 3; i++) {
    let x = f32(i) / 3. + T * .03;
    let d = fract(x);
    let seed = fmod(floor(x), 997.) * 5. + f32(i) * 77. + 2000.;
    let z = 5.5 * exp2(-d * 2.);
    let w = p0 * z + vec2f(T * .16, T * .05) + hl(vec2f(seed, 5.)) * 300.;
    let id = floor(w);
    let h1 = hl(id + seed);
    if (h1 > .42) { continue; }
    let h2 = hl(id + seed + 99.);
    let h3 = hl(id - seed - 5.);
    let R = .42;
    let q = (fract(w) - .5 - (vec2f(h2, h3) - .5) * .16) / z; // in window heights
    let m = .25 + .75 * h3 * h3;
    let a = smoothstep(0., .2, d) * smoothstep(1., .75, d) * m;
    let r = length(q);
    let rr = R / z;
    let wn = smoothstep(1., .2, r / rr);
    let s = .0013 + .0016 * m;
    let cw = max(px * .75, .0007);
    let sp = exp(-q.x * q.x / (cw * cw)) * exp(-abs(q.y) * 30. / m) + exp(-q.y * q.y / (cw * cw)) * exp(-abs(q.x) * 30. / m);
    let tint = mix(select(g.c1.rgb, g.c2.rgb, h2 > .5), g.ink.rgb, .45);
    col += (g.ink.rgb * exp(-r * r / (s * s)) * 1.6 + tint * (sp * .95 + .010 / (r + .012) * .28 )) * a * wn * (1. + .5 * g.bass);
  }
  col *= 1. + .45 * g.bass;
  col *= (.75 + .25 * g.f.w) * (1. - .45 * exp(-dot(p0, p0 * vec2f(1., 5.)) * 4.)); // (calmer behind the words)
  let m = max(col.r, max(col.g, col.b));
  let o = max(m - .7, 0.);
  return mix(col * select(1., (.7 + .3 * (1. - exp(-o * 2.2))) / max(m, 1e-4), o > 0.), g.ink.rgb, .8 * (1. - exp(-o * o * .8)));
}

//# LED Stars
// LED Stars: five-pointed stars lit on a board of small round lights, as an LED sign shows them — solid ones, outlines,
// and outlines round a smaller star — drifting past at many depths (the far ones small, dim and slow, the near ones big
// and bright), each turning slowly at its own pace; the bass swells them and the beat lights them up. Every light is
// the same crisp round dot wherever it is, in the mood's colours, lit as much as a star covers its middle.
const LED_PX = 5.; // (a light's pitch, in pixels at a point a pixel: more as the screen's points are finer — a phone's 8)
// (how far out p is, in its star's sizes: 1 on the edge, under it inside — the tips at 1, the inner corners at .382,
// straight edges between them; the five tips up)
fn ledStar(p0: vec2f) -> f32 {
  // (folded by mirrors into the tenth of a turn right of the top tip: the same measure as from its angle, with no
  // angle, sine or cosine worked out for it)
  let k = vec2f(.80901699, -.58778525);
  var p = vec2f(abs(p0.x), p0.y);
  p -= 2. * max(dot(k, p), 0.) * k;
  p -= 2. * max(dot(vec2f(-k.x, k.y), p), 0.) * vec2f(-k.x, k.y);
  return 3.0776835 * abs(p.x) + p.y;
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let R = g.bres;
  let pitch = LED_PX * sqrt(max(g.ppp, .5)) * R.y / max(g.res.y, 1.); // (in the backdrop's pixels)
  let c = (floor(fc / pitch) + .5) * pitch; // (this light's middle)
  let fit = max(R.y / R.x, 1.); // (a tall screen's stars sized by its width, as a wide one's by its height)
  let lu1 = pitch / R.y * g.f.x * (1. - g.bass * .05); // (a light's pitch, in uv)
  let u = (uv + (c - fc) / pitch * lu1) * fit; // (this light's middle, in the stars' measure)
  let lu = lu1 * fit;
  let lu0 = pitch / R.y * g.f.x * fit;
  var best = 0.;
  var lc = vec3f(0.);
  for (var i = 0; i < 4; i++) {
    let z = f32(i) / 3.; // (0 the farthest layer, 1 the nearest)
    let sc = .16 + .44 * z * z; // (a cell's size, in uv: one star in it or none)
    let dens = .4 + .2 * z; // (how many cells have one)
    let q = (u - vec2f(.3, 1.) * t * (.15 + .6 * z)) / sc + f32(i) * vec2f(17.31, 5.17); // (the nearer, the quicker)
    let id = floor(q);
    let k = vec2f(0., f32(i) * 101.);
    let h0 = hl(id + k);
    if (h0 > dens) { continue; } // (an empty cell)
    let h1 = hl(id + k + vec2f(37., 0.));
    let h2 = hl(id + k + vec2f(71., 0.));
    let h3 = hl(id + k + vec2f(113., 0.));
    let r0 = mix(.2, .32, h1);
    let rad = r0 * (1. + g.bass * (.06 + .1 * z)); // (its size in the cell's: the bass swells it)
    let room = max(.5 - r0 * 1.17 - lu0 / sc, 0.); // (room to sit off the cell's middle, whole at its biggest)
    let p = q - id - .5 - (vec2f(h2, h3) - .5) * 2. * room;
    let m = .309017 * rad * sc / lu; // (lights from the edge, a step of gg)
    let e = m * 1.6; // (a light half lit .3 of a pitch inside or out of the edge: crisp edges that still move smoothly)
    let lim = rad * (1. + .5 / e);
    if (dot(p, p) >= lim * lim) { continue; } // (no light of it lit this far out — gg is never under |p| / rad: the same picture, less work)
    let h4 = hl(id + k + vec2f(173., 0.));
    let a = h4 * 6.2831853 + t * (fract(h4 * 61.7) - .5) * 5.; // (each turns at its own pace, either way)
    let gg = ledStar(mat2x2f(cos(a), sin(a), -sin(a), cos(a)) * p / rad);
    let kind = h0 / dens;
    var v = clamp(.5 - (gg - 1.) * e, 0., 1.); // (solid)
    if (kind > .38) { // (an outline: some with a smaller star in it, solid, or an outline round a solid one)
      let w = max(.3, 1.8 / m);
      v = clamp(.5 - max(gg - 1., 1. - w - gg) * e, 0., 1.);
      if (kind > .82) {
        v = max(v, clamp(.5 - max(gg - .58, .58 - max(.16, 1.6 / m) - gg) * e, 0., 1.));
        v = max(v, clamp(.5 - (gg - .2) * e, 0., 1.));
      } else if (kind > .62) {
        v = max(v, clamp(.5 - (gg - .44) * e, 0., 1.));
      }
    }
    v *= (.45 + .55 * z) * (1. + g.kick * (.15 + .3 * z));
    if (v > best) { best = v; lc = mix(g.c2.rgb, g.c1.rgb, clamp(z * .8 + (h2 - .5) * .6, 0., 1.)); }
  }
  let d = length(fc - c) / pitch; // (from the light's middle, in pitches)
  let aa = .8 / pitch;
  let lit = 1. - smoothstep(.36 - aa, .36 + aa, d) + exp(-d * d * 14.) * .22; // (the round light, and its own glow round it)
  return g.c0.rgb + lc * best * lit * 1.2 * g.f.w;
}
