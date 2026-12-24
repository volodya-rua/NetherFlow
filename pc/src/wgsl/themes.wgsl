// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The themes' own scenes (the page's fxSource, Stickman to Redline), each from its "//# Name" line to the next: added
// after scenes.wgsl's backgrounds (gfx.rs). A theme's scene lights itself: no corners darkened, no breath (VIG false).
// T the clock (g.time), t its slow twentieth, K the kick, g.bass the Background beat, g.gy the timeline's height, g.qf
// the quality's extras; Blocks' world heights in the picture (ta): its whole blocks in red, the rest in green.

//# Stickman
const VIG = false;
fn sg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let pa = p - a; let ba = b - a; return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0., 1.)); }
// a limb from a: ang 0 straight down, + to the right
fn lb(a: vec2f, ang: f32, len: f32) -> vec2f { return a + len * vec2f(sin(ang), -cos(ang)); }
// (the nearest of the limbs so far, m: from its nearest point to p, and how far squared)
fn stickmanNear(m: vec3f, p: vec2f, a: vec2f, b: vec2f) -> vec3f {
  let pa = p - a; let ba = b - a;
  let v = pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0., 1.);
  let d = dot(v, v);
  return select(m, vec3f(v, d), d < m.z);
}
// A stick figure s tall, its feet at o: where its joints are (worked out once for the figure and its shadow both).
// ph: where it is in its move; k: the kick. kind 0 dances (hips swaying, knees giving on the beat, arms up in turn),
// 1 runs (side on), 2 cheers (arms up, jumping)
struct StickmanPose { hip: vec2f, nk: vec2f, e1: vec2f, h1: vec2f, e2: vec2f, h2: vec2f, k1: vec2f, f1: vec2f, k2: vec2f, f2: vec2f, hd: vec2f };
fn stickmanPose(o: vec2f, s: f32, ph: f32, k: f32, kind: f32) -> StickmanPose {
  let sw = sin(ph * 6.2832);
  let bob = abs(sw);
  var hip: vec2f; var nk: vec2f; var e1: vec2f; var h1: vec2f; var e2: vec2f; var h2: vec2f; var k1: vec2f; var f1: vec2f; var k2: vec2f; var f2: vec2f;
  if (kind < .5) {
    hip = o + s * vec2f(sw * .05, .5 - bob * .04 - k * .07);
    nk = hip + s * vec2f(sw * .03, .32);
    let a1 = 2.5 * (.5 + .5 * sin(ph * 6.2832)) + .35;
    let a2 = 2.5 * (.5 + .5 * sin(ph * 6.2832 + 3.1416)) + .35;
    e1 = lb(nk, -a1, s * .17); h1 = lb(e1, -a1 - .6, s * .16);
    e2 = lb(nk, a2, s * .17); h2 = lb(e2, a2 + .6, s * .16);
    let bend = .3 + k * .55 + bob * .2;
    k1 = lb(hip, -.22 - bend * .45 + sw * .12, s * .26); f1 = lb(k1, -.1 + bend * .35, s * .25);
    k2 = lb(hip, .22 + bend * .45 + sw * .12, s * .26); f2 = lb(k2, .1 - bend * .35, s * .25);
  } else if (kind < 1.5) {
    hip = o + s * vec2f(0., .47 + bob * .05);
    nk = hip + s * vec2f(.1, .3);
    let l = sw * .85;
    k1 = lb(hip, l, s * .26); f1 = lb(k1, l - .25 - max(0., -sw) * 1.2, s * .25);
    k2 = lb(hip, -l, s * .26); f2 = lb(k2, -l - .25 - max(0., sw) * 1.2, s * .25);
    e1 = lb(nk, -l * .9, s * .16); h1 = lb(e1, -l * .9 + 1.5, s * .15);
    e2 = lb(nk, l * .9, s * .16); h2 = lb(e2, l * .9 + 1.5, s * .15);
  } else {
    hip = o + s * vec2f(0., .5 + k * .14 + bob * .04);
    nk = hip + s * vec2f(0., .32);
    e1 = lb(nk, -2.45 - sw * .25, s * .17); h1 = lb(e1, -2.85 - sw * .35, s * .16);
    e2 = lb(nk, 2.45 + sw * .25, s * .17); h2 = lb(e2, 2.85 + sw * .35, s * .16);
    k1 = lb(hip, -.3 - k * .3, s * .26); f1 = lb(k1, -.05 + k * .7, s * .25);
    k2 = lb(hip, .3 + k * .3, s * .26); f2 = lb(k2, .05 - k * .7, s * .25);
  }
  return StickmanPose(hip, nk, e1, h1, e2, h2, k1, f1, k2, f2, nk + normalize(nk - hip) * s * .11);
}
// how far p is from its lines (x) and its head (y), zw which way the nearest of them lies (for the marker's bead)
fn stick(p: vec2f, f: StickmanPose, s: f32) -> vec4f {
  var m = stickmanNear(vec3f(0., 0., 1e9), p, f.hip, f.nk);
  m = stickmanNear(m, p, f.nk, f.e1); m = stickmanNear(m, p, f.e1, f.h1); m = stickmanNear(m, p, f.nk, f.e2); m = stickmanNear(m, p, f.e2, f.h2);
  m = stickmanNear(m, p, f.hip, f.k1); m = stickmanNear(m, p, f.k1, f.f1); m = stickmanNear(m, p, f.hip, f.k2); m = stickmanNear(m, p, f.k2, f.f2);
  let dl = sqrt(m.z);
  let hv = p - f.hd;
  let dh = length(hv) - s * .085;
  let dir = select(m.xy / max(dl, 1e-6), hv / max(dh + s * .085, 1e-6), dh < dl - s * .027);
  return vec4f(dl, dh, dir);
}
// (its outline alone, lines s * .027 thick: its shadow)
fn stickmanDist(p: vec2f, f: StickmanPose, s: f32) -> f32 {
  let d = min(min(min(sg(p, f.hip, f.nk), sg(p, f.nk, f.e1)), min(sg(p, f.e1, f.h1), sg(p, f.nk, f.e2))),
              min(min(sg(p, f.e2, f.h2), sg(p, f.hip, f.k1)), min(min(sg(p, f.k1, f.f1), sg(p, f.hip, f.k2)), sg(p, f.k2, f.f2))));
  return min(d - s * .027, length(p - f.hd) - s * .085);
}
// a quaver, u its size: a tilted oval head, a stem, a flag
fn quaver(p0: vec2f, u: f32) -> f32 {
  let p = p0 / u;
  let hp = mat2x2f(.85, .5, -.5, .85) * p;
  let head = (length(hp * vec2f(1., 1.55)) - .3) * .7;
  return min(head, min(sg(p, vec2f(.3, .05), vec2f(.3, 1.2)), sg(p, vec2f(.3, 1.2), vec2f(.75, .8))) - .06) * u;
}
// (a pencil's outline alone, for its shadow: one lying from a to b, r thick, its edge soft over sf)
fn stickmanPencilCov(p: vec2f, a: vec2f, b: vec2f, r: f32, sf: f32) -> f32 {
  let ax = normalize(b - a);
  let u = dot(p - a, ax);
  let v = (p.x - a.x) * ax.y - (p.y - a.y) * ax.x;
  let rad = select(r, r * clamp(u / (r * 4.), 0., 1.), u < r * 4.);
  return smoothstep(sf, -sf, abs(v) - rad) * step(0., u) * step(u, length(b - a));
}
// a pencil lying on the page from a to b, r thick, lit by the lamp (ld its way, hv halfway to the eye, e its light here,
// amb the room's): x along it from the point (0) to the eraser, y across. Its lit colour and cover (w)
fn pencil(p: vec2f, a: vec2f, b: vec2f, r: f32, px: f32, ld: vec3f, hv: vec3f, e: f32, amb: vec3f) -> vec4f {
  let ax = normalize(b - a);
  let u = dot(p - a, ax);
  let v = (p.x - a.x) * ax.y - (p.y - a.y) * ax.x;
  let L = length(b - a);
  let tip = r * 4.;
  let rad = select(r, r * clamp(u / tip, 0., 1.), u < tip); // (sharpened: a cone to the point)
  let cov = smoothstep(px, -px, abs(v) - rad) * step(0., u) * step(u, L);
  let f = clamp(v / max(rad, 1e-5), -.999, .999);
  // its shape across: the paint's six flat faces (three turned to us), round where it's shaved, banded or capped
  let paint = step(tip, u) * step(u, L - r * 3.4);
  let band = step(L - r * 3.4, u) * step(u, L - r * 1.8);
  let cap = step(L - r * 1.8, u);
  let ang = mix(asin(f), select(select(0., 1.0472, f > .5), -1.0472, f < -.5), paint);
  let nn = vec3f(vec2f(ax.y, -ax.x) * sin(ang), cos(ang));
  var c = vec3f(.98, .74, .08); // its yellow paint
  c = mix(c, vec3f(.93, .76, .55), step(u, tip)); // the shaved wood
  c = mix(c, vec3f(.16, .16, .18), step(u, r * 1.3)); // the graphite
  c = mix(c, vec3f(.72, .72, .7) * (.85 + .15 * step(.5, fract(u / (r * .5)))), band); // the metal band
  c = mix(c, vec3f(.92, .45, .45), cap); // the eraser
  let dif = max(dot(nn, ld), 0.);
  let nh = max(dot(nn, hv), 0.);
  // the paint's lacquer, the metal's mirror (the room in it, brighter up its lit side), graphite's dull shine, rubber none
  let spec = pow(nh, mix(36., 90., band)) * mix(mix(.45, 1.3, band), .04, cap) * mix(1., .5, step(u, tip) * (1. - step(u, r * 1.3)));
  var col = c * (amb * (.75 + .25 * nn.z) + vec3f(1.04, .97, .86) * e * dif * 1.15);
  col += vec3f(1., .96, .9) * spec * e * 1.4;
  col += c * band * .35 * smoothstep(-.2, .9, -f * sign(ld.x * ax.y - ld.y * ax.x)); // (the metal mirroring the lit room)
  return vec4f(col, cov);
}
// Stickman: a real notebook page under a warm desk lamp — the paper's tooth and cockle caught by the lamp's slanting
// light (it falls off as a real bulb's does, the room's cooler light in the shadows), ruled lines printed into it, stick
// figures in glossy marker dancing to the beat on the timeline (its pencil line runs along it, with one more running
// there: themes/stickman.rs) — the ink soaks into the paper, pools darker at its edges, a bead of it shining toward the
// lamp —, lifted a hair off the page so they cast a shadow, sharp at the feet and softer up to the head, notes floating up
// off them, a doodled sun and pencil clouds, a pencil on the page lit as the lamp lights it. The lines boil (redrawn
// eight times a second); the motion steps on twos. (The paper's three layers, one look each at the tile of numbers with
// their slopes; the rest only where something is drawn.)
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let K = g.kick;
  let R = g.bres;
  let p = uv / g.f.x;
  let asp = R.x / R.y;
  let px = 1.4 / R.y * g.f.x;
  let fr = floor(T * 8.);
  let ts = floor(T * 12.) / 12.;
  let hi = g.qf > 1.5;
  // the lamp: up to the right, warm, breathing a little brighter on the beat
  let lamp = vec3f(asp * .32, .42, .9);
  let lv = lamp - vec3f(p, 0.);
  let l2 = dot(lv, lv);
  let ld = lv * inverseSqrt(l2);
  let hv = normalize(ld + vec3f(0., 0., 1.));
  // the paper: its tooth, its cloudy formation and the soft cockle of a page that's been handled, their slopes light it
  let o1 = gnoise(p * 420.);
  let o2 = gnoise(p * 130. + 31.);
  let o3 = gnoise(p * 9. + 7.);
  let nrm = normalize(vec3f(-(o1.yz * .04 + o2.yz * .028 + o3.yz * .0144), 1.));
  var alb = vec3f(.955, .94, .9) * (1. + .022 * o1.x + .012 * o2.x);
  let rule = abs(fract((p.y + .5) / .055 + .5) - .5) * .055;
  alb = mix(alb, vec3f(.55, .68, .88), (1. - smoothstep(0., px * 1.3, rule)) * .45);
  alb = mix(alb, vec3f(.9, .38, .38), (1. - smoothstep(0., px * 1.5, abs(p.x + asp * .5 - .085))) * .5);
  let gy = g.gy + .002;
  let s = min(.13, .2 * asp);
  let lw = s * .027;
  let sc = vec2f(asp * .5 - .13, .33);
  var q = p; // an unsteady hand (only where something is drawn)
  if ((p.y > gy - .06 && p.y < gy + s * 2.9) || (p.y > .22 && p.y < .46) || length(p - sc) < .11) {
    q += gnoise(p * 70. + fr * 7.1).yz * .0016;
  }
  // the ink: what it lets through (marker and pencil are see-through, as real ones are), its shine, the shadows on the page
  var tint = vec3f(1.);
  var cov = 0.;
  var gloss = 0.;
  var bead = 0.;
  var shade = 0.;
  for (var i = 0; i < 2; i++) { // two clouds drifting over, in blue pencil: graphite's grain, its sheen
    let fi = f32(i);
    let cx = fmod(ts * (.012 + fi * .004) + fi * .9, asp + .5) - asp * .5 - .25;
    let cy = .36 - fi * .06 + sin(fi * 2.) * .04;
    if (abs(q.x - cx) > .1 || abs(q.y - cy - .015) > .055) { continue; } // (nowhere near this one)
    let cp = (q - vec2f(cx, cy)) * (1.3 + fi * .25);
    var cl = min(min(length(cp - vec2f(-.04, 0.)) - .03, length(cp - vec2f(0., .016)) - .038), length(cp - vec2f(.045, 0.)) - .028);
    cl = max(cl, -cp.y - .012);
    let grain = smoothstep(.25, .65, n(p * 700. + fi * 30.));
    let a = (1. - smoothstep(px * .5, px * 2., abs(cl))) * .6 * (.45 + .55 * grain);
    tint *= mix(vec3f(1.), vec3f(.22, .28, .37), a); cov = max(cov, a); gloss = max(gloss, a * .5);
    let fill = smoothstep(px, -px, cl) * .07 * grain; // (a light shading inside)
    tint *= mix(vec3f(1.), vec3f(.05, .06, .08), fill * (1. - a)); cov = max(cov, fill);
  }
  for (var i = 0; i < 4; i++) {
    let fi = f32(i);
    let x = ((fi - 1.5) * .28 * asp + select(.04, -.04, fi < 1.5)) * min(1., (asp * .5 - s * .75) / (.42 * asp + .04)); // (drawn closer on a narrow page, so none is cut by its edge)
    var c = vec3f(.93, .62, .06);
    if (i == 0) { c = g.c1.rgb; } else if (i == 1) { c = g.c2.rgb; } else if (i == 2) { c = vec3f(.1, .58, .26); }
    if (abs(q.x - x) > s * .8 || q.y < gy - .05 || q.y > gy + s * 2.8) { continue; } // (nowhere near this one)
    let ph = ts * (1.75 + fi * .08) + fi * .31;
    if (q.y < gy + s * 1.5) { // (its body and its shadow: never higher than this)
      let f = stickmanPose(vec2f(x, gy), s, ph, K, step(.66, h(vec2f(floor(ts / 6.), fi))) * 2.); // (now and then a cheer)
      let d = stick(q, f, s);
      let body = min(d.x - lw, d.y);
      let a = smoothstep(px * 1.2, -px * .2, body);
      if (a > 0.) {
        // marker on paper: soaked in, darker where it pooled at the stroke's edges and in the paper's low tooth; a bead
        // of it standing up down its middle, its surface turned toward the lamp shining
        let r = select(clamp(d.x / lw, 0., 1.), clamp((d.y + s * .085) / (s * .085), 0., 1.), d.y < d.x - lw);
        tint *= mix(vec3f(1.), pow(max(c, vec3f(0.)), vec3f(1. + .75 * r * r - .3 * o1.x)), a);
        let bn = vec3f(d.zw * r, sqrt(max(1. - r * r, 0.)));
        bead = max(bead, a * pow(max(dot(bn, hv), 0.), 40.));
        cov = max(cov, a);
      }
      if (hi) { // its shadow, cast away from the lamp: sharp where its feet touch the page, softer and farther up to the head
        let up = clamp((q.y - gy) / (s * 1.6), 0., 1.);
        let pen = lw * (.5 + 2.5 * up);
        shade = max(shade, smoothstep(pen, -pen * .6, stickmanDist(q + ld.xy * s * (.02 + .085 * up), f, s)) * (.36 - .1 * up));
      } else {
        shade = max(shade, smoothstep(lw * 2.5, 0., body) * .16);
      }
    }
    if (q.y < gy + s * 1.05) { continue; } // (its notes: never lower than this)
    for (var j = 0; j < 2; j++) { // notes floating up off it
      let fj = f32(j);
      let nph = fract(ts * .22 + fi * .37 + fj * .5);
      let np = q - vec2f(x + (fj - .5) * s * .5 + sin(nph * 6. + fi) * s * .12, gy + s * 1.15 + nph * s * 1.4);
      let na = (1. - smoothstep(0., px * 1.3, quaver(np, s * .11))) * smoothstep(0., .15, nph) * smoothstep(1., .6, nph);
      tint *= mix(vec3f(1.), c * .85, na); cov = max(cov, na); gloss = max(gloss, na * .6);
    }
  }
  let sp = q - sc; // a doodled sun in the corner, its rays turning
  let sr = length(sp);
  if (sr < .1) {
    let sa = atan2(sp.y, sp.x) + ts * .15;
    let rays = max(abs(fract(sa / 6.2832 * 10. + .5) - .5) * 6.2832 / 10. * sr, max(.056 - sr, sr - .088));
    let sun = (1. - smoothstep(px * .6, px * 2.2, min(abs(sr - .04), rays))) * .9;
    tint *= mix(vec3f(1.), vec3f(.96, .58, .08), sun); cov = max(cov, sun); gloss = max(gloss, sun * .45);
  }
  // the light: the lamp's, by its slant and the square of its distance, warm; the room's, cooler, from everywhere
  let e0 = max(dot(nrm, ld), 0.) * pow(lamp.z * lamp.z / l2, .7);
  let e = e0 / (1. + .35 * e0) * (1. + K * .03 + g.bass * .04); // (the paper under it bright, never burnt out)
  let amb = vec3f(.63, .615, .6);
  // a pencil standing up the page's right edge, clear of the player bar, its shadow soft on the paper
  let pdy = select(0., max(0., gy + s * 1.6 + .25), asp < 1.); // (a page held upright: its point above the figures' heads)
  let pa = vec2f(asp * .5 - .065, -.25 + pdy);
  let pb = vec2f(asp * .5 - .05, .1 + pdy);
  var pc = vec4f(0.);
  if (p.y > -.27 + pdy && p.y < .14 + pdy && p.x > asp * .5 - .11) {
    pc = pencil(p, pa, pb, .015, px, ld, hv, e, amb);
    shade = max(shade, stickmanPencilCov(p + ld.xy * .018, pa, pb, .02, .014) * .35 * (1. - pc.w));
  }
  // lit: the paper and the ink soaked into it; the shadows take the lamp's light and some of the room's (the ink stands
  // over its own)
  let occ = 1. - shade * (1. - cov);
  let lit = amb * mix(1., occ, .6) + vec3f(1.04, .97, .86) * .55 * e * occ;
  var col = alb * tint * lit;
  col += vec3f(1., .97, .9) * e * (bead * .55 + gloss * pow(max(dot(nrm, hv), 0.), 40.) * .5 + gloss * .07);
  col = mix(col, pc.rgb, pc.w);
  // depth: the far corners fall off as a lens does
  col *= 1. - smoothstep(.55, 1.5, length(p * vec2f(.72, 1.))) * .16;
  return col;
}

//# Spider
const VIG = false;
fn sg2(p: vec2f, a: vec2f, b: vec2f) -> f32 { let pa = p - a; let ba = b - a; return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0., 1.)); }
// (a limb from a to b: ra thick at a, rb at b)
fn spider_limb(p: vec2f, a: vec2f, b: vec2f, ra: f32, rb: f32) -> f32 {
  let pa = p - a;
  let ba = b - a;
  let k = clamp(dot(pa, ba) / dot(ba, ba), 0., 1.);
  return length(pa - ba * k) - mix(ra, rb, k);
}
fn spider_rot(v: vec2f, a: f32) -> vec2f { let c = cos(a); let s = sin(a); return vec2f(v.x * c - v.y * s, v.x * s + v.y * c); }
// the masked hero, in its own frame — hanging by one hand off its line (the hand at 0, the line straight up), facing +x:
// a silhouette of no one in particular. sw where it is in its swing (-1 the back of the arc, 0 its foot, 1 its front),
// sp how fast it goes (0 to 1): the legs and the free arm trail behind at speed and swing on as the arc slows. < 0 inside
fn hero(q: vec2f, sw: f32, sp: f32) -> f32 {
  let sh = vec2f(.002, -.078);
  let hip = vec2f(-.014 - sp * .008, -.184);
  var d = min(spider_limb(q, vec2f(0.), vec2f(.004, -.04), .011, .014), spider_limb(q, vec2f(.004, -.04), sh, .014, .019)); // the arm up the line
  d = min(d, length((q - vec2f(.031, -.077)) * vec2f(1., .92)) - .027); // the head
  d = min(d, spider_limb(q, sh + vec2f(.007, -.004), hip + vec2f(.003, .03), .035, .023)); // the chest, narrowing to the waist
  d = min(d, length((q - hip - vec2f(.004, .01)) * vec2f(1., 1.2)) - .025); // the hips
  let el = sh + spider_rot(vec2f(.06, -.048), sw * .22 - sp * .25); // the other arm, reaching on
  d = min(d, min(spider_limb(q, sh + vec2f(.008, -.012), el, .016, .013), spider_limb(q, el, el + spider_rot(vec2f(.03, .035), sw * .3 - sp * .35), .013, .01)));
  let la = sw * .32 - sp * .42; // the legs: one knee tucked up, the other trailing
  let k1 = hip + spider_rot(vec2f(.078, -.03), la);
  let k2 = hip + spider_rot(vec2f(-.014, -.077), la * .8);
  d = min(d, min(spider_limb(q, hip, k1, .023, .017), spider_limb(q, k1, k1 + spider_rot(vec2f(-.027, -.067), la * 1.3), .016, .011)));
  return min(d, min(spider_limb(q, hip, k2, .022, .016), spider_limb(q, k2, k2 + spider_rot(vec2f(-.052, -.048), la * 1.4 - sp * .3), .015, .01)));
}
const SPIDER_YS = -.355; // (the street's far kerb, on the screen: the nearest row's foot)
const SPIDER_VY = -.08; // (the eye's height on the screen: every edge going away runs to the middle there)
const SPIDER_E = .275; // (the eye's height over the street, the nearest row 1 away: SPIDER_VY - SPIDER_YS)
const SPIDER_W = .2; // (a block's plot across, the street's way)
var<private> mast: f32; // (city's: the red light on a mast at p)
var<private> sglow: vec3f; // (city's: its signs' and shops' light at p, their glow in the air round them too)
// A block seen from the eye (across at cx, SPIDER_E up, looking along z): x0 to x1 across, z0 to z0 + d away, H tall, at
// the screen's p: x how far outside its walls (< 0 on them: its front, and the side turned to the view's middle), y
// outside it all (its roof too, where that's below the eye), z how far onto that side (< 0 on its front)
fn spider_box(p: vec2f, cx: f32, x0: f32, x1: f32, z0: f32, d: f32, H: f32) -> vec3f {
  let z1 = z0 + d;
  let a0 = (x0 - cx) / z0;
  let a1 = (x1 - cx) / z0;
  let yf = SPIDER_VY + (H - SPIDER_E) / z0; // (its front's top)
  let yb = SPIDER_VY + (H - SPIDER_E) / z1; // (its back's)
  let wx = max(min(a0, (x0 - cx) / z1) - p.x, p.x - max(a1, (x1 - cx) / z1));
  let q = p - vec2f(0., SPIDER_VY);
  let fs = select(a0, a1, a1 < 0.); // (the front corner of its side seen)
  let ns = vec2f(SPIDER_VY - yf, fs) * sign(fs);
  let ld = dot(q, ns) / max(length(ns), 1e-6); // (> 0 over that side's top edge, running to the eye's point)
  let fr = max(max(a0 - p.x, p.x - a1), p.y - yf);
  let mid = a0 < 0. && a1 > 0.; // (straight ahead: neither side seen)
  var walls = fr;
  var all = fr;
  if (H > SPIDER_E) {
    if (!mid) { walls = max(max(wx, p.y - yf), ld); }
    all = walls;
  } else {
    if (!mid) { walls = min(max(wx, p.y - yf), max(wx, ld)); }
    all = max(wx, p.y - yb);
    if (a0 < 0.) { let n0 = vec2f(yf - SPIDER_VY, -a0); all = max(all, dot(q, n0) / length(n0)); }
    if (a1 > 0.) { let n1 = vec2f(SPIDER_VY - yf, a1); all = max(all, dot(q, n1) / length(n1)); }
  }
  return vec3f(walls, all, select(select(-1., p.x - a1, a1 < 0.), a0 - p.x, a0 > 0.));
}
// a wall of that block at p (on its side s of it: 0 its front, 1 its side): its colour, lit by the moon on the side turned
// to it, the city's glow and the rooms behind its windows (seen into on the near fronts), deep in the haze far off; sl the
// light of a sign on it, from sp (where it hangs) in colour sc
fn spider_wall(p: vec2f, cx: f32, x0: f32, x1: f32, z: f32, d: f32, H: f32, s: f32, L: f32, fog: f32, cid: vec2f, px: f32, T: f32, sp: vec3f, sc: vec3f) -> vec3f {
  let hz = vec3f(.95, .32, .5);
  let rs = (x1 - cx) / z < 0.; // (its side on the right: turned to the moon)
  let xs = select(x0, x1, rs);
  let onSide = s > .5;
  let zs = clamp((xs - cx) / select(min(p.x, -1e-5), max(p.x, 1e-5), p.x > 0.), z, z + d);
  let zz = select(z, zs, onSide);
  let Y = SPIDER_E + (p.y - SPIDER_VY) * zz; // (how high up it, p's point)
  let X = select(cx + p.x * z, xs, onSide);
  let u = select(X - x0, zs - z, onSide); // (along the wall)
  let span = select(x1 - x0, d, onSide);
  let pw = select(vec2f(px * z), vec2f(px * zs / max(abs(p.x), 1e-4), px * zs), onSide); // (a pixel's size on it)
  let r2 = h(cid + vec2f(0., 7.));
  let fl = .016 + .006 * r2; // (a floor's height)
  let bays = max(floor(span / (.02 + .014 * r2)), 1.);
  let bw = span / bays;
  let wc = vec2f(u / bw, (H - Y) / fl);
  let c = floor(wc) + select(vec2f(0.), vec2f(57., 0.), onSide);
  let ax = min(pw.x / bw, .5);
  let ay = min(pw.y / fl, .5);
  var lw = .1; // (windows far too small to tell apart: their glow together, and nothing more to work out)
  if (max(ax, ay) < .45) {
    let on = step(.8 + .06 * sin(T * .07 + c.y * 1.3 + cid.x), hl(c + vec2f(cid.x * 31., cid.y * 97.)));
    let fw = fract(wc);
    let win = smoothstep(.2 - ax, .2 + ax, fw.x) * smoothstep(.8 + ax, .8 - ax, fw.x) * smoothstep(.28 - ay, .28 + ay, fw.y) * smoothstep(.78 + ay, .78 - ay, fw.y);
    let big = smoothstep(.16, .05, max(ax, ay)) * f32(!onSide); // (a window on a front big enough to see into)
    var room = 1.;
    if (big * on * win > 0.) { // (only in a lit window big enough to see into)
      let gw = clamp((fw - vec2f(.2, .28)) / vec2f(.6, .5), vec2f(0.), vec2f(1.)); // (across its glass, down it)
      let rd = vec2f(p.x, SPIDER_VY - p.y) * 1.2; // (the view into it, from the eye)
      let zx = select((1. - gw.x) / max(rd.x, .001), gw.x / max(-rd.x, .001), rd.x < 0.);
      let zy = select((1. - gw.y) / max(rd.y, .001), gw.y / max(-rd.y, .001), rd.y < 0.);
      let e = max(ax, ay) * 3.;
      room = 1.15 - .55 * clamp(gw.y + rd.y, 0., 1.); // its back wall, brighter up by the lamp
      room = mix(room, select(1.3, .55, rd.y > 0.), smoothstep(e, -e, zy - min(zx, 1.))); // its floor seen from above, its ceiling from below
      room = mix(room, .42 + .25 * gw.y, smoothstep(e, -e, zx - min(zy, 1.))); // a side wall
      let cu = hl(c + vec2f(cid.x * 13., 3.)); // (a curtain part way across some)
      let cw = .3 + cu * .4;
      room *= 1. - step(.62, cu) * .6 * smoothstep(cw - e, cw + e, select(gw.x, 1. - gw.x, cu > .81));
      room = mix(1., room, big);
    }
    lw = mix(win * (on * room + .06), .1, smoothstep(.18, .45, max(ax, ay)));
  }
  let lit = lw * step(.6, wc.y) * step(.035, Y) * smoothstep(0., pw.x * 2., min(u, span - u));
  let warm = hl(c + vec2f(cid.x * 7., 5.)); // (its own lamp: warm or cool)
  let dn = clamp((H - Y) / zz * 1.8, 0., 1.); // (how far down from its roof, as the eye sees it)
  var face = mix(vec3f(.05, .045, .11), vec3f(.012, .01, .025), L);
  // its side: in the moon's light where it's turned to it, darker where it's turned away
  face = mix(face, select(face * .6 + hz * .02, face + vec3f(.45, .6, .95) * (.3 - L * .14) * (1. - dn * .45), rs), s);
  face += hz * (1. - dn) * .06 * (1. - L); // the glow on the tops
  face += vec3f(.6, .72, 1.) * .3 * (1. - L * .5) * smoothstep(pw.y * 2.5, 0., H - Y) * (1. - s); // (the moon on its cornice)
  face *= 1. - dn * .35 * (1. - fog); // (darker down to the street)
  face += hz * .07 * smoothstep(.3, 0., p.y - SPIDER_YS) * (1. - L * .4); // (and lit again from it, low down)
  // a sign's light on the walls round it: its own colour, falling off as light does
  let sv = vec3f(X, Y, zz) - sp;
  face += sc * (.0015 / (.004 + dot(sv, sv) * 9.));
  face = mix(face, hz * .42 + vec3f(.05, .03, .1), fog * (.55 + .45 * dn * (1. - L)));
  return face + mix(vec3f(1., .68, .34), vec3f(.55, .82, 1.), step(.7, warm)) * lit * (.55 + .45 * warm) * (1.25 - fog) * (.85 + g.bass * .5) + hz * lit * .05 * (1. - L);
}
// one block of the city's row L (0 far … 1 near, z away, k its number) on plot id, at the screen's p: rgb its light (as
// much as covers p), a how much it covers. Its walls in perspective, its roof seen from above where it's below the eye
// with the moon on it, a narrower set-back block on the tall, a water tower on the low, a mast on some; the nearer rows'
// lit shops along the street and neon signs hung on their fronts (fr: p's own plot)
fn spider_block(p: vec2f, cx: f32, z: f32, L: f32, k: f32, id: f32, px: f32, T: f32, fog: f32, fr: bool) -> vec4f {
  let hz = vec3f(.95, .32, .5);
  let r1 = h(vec2f(id, k));
  let r2 = h(vec2f(id, k + 7.));
  let gap = .03 + step(.72, h(vec2f(id, k + 3.))) * .12;
  let x0 = (id + gap) * SPIDER_W - k * 1.73;
  let x1 = (id + 1. - gap) * SPIDER_W - k * 1.73;
  let d = SPIDER_W * (.5 + .45 * h(vec2f(id, k + 5.)));
  let H0 = mix(.4, .12, L) + r1 * r1 * mix(1.9, .5, L) + step(.86, r2) * mix(.5, .3, L);
  // (the far and middle rows' blocks under the moon stay below it, so it's never hidden: a block drifting under it
  // settles lower over many seconds; only the near rows may pass in front of it, quickly)
  let mw = smoothstep(.19, .12, abs(((x0 + x1) * .5 - cx) / z - g.bres.x / g.bres.y * .27)) * step(2.3, z);
  let H = mix(H0, min(H0, (SPIDER_E + (.155 - SPIDER_VY) * z) / 1.25), mw);
  mast = 0.;
  let yA = H * 1.25 + .16 - SPIDER_E; // (over all of it, its set-back and its mast too: nothing to work out)
  if (p.y > SPIDER_VY + max(yA / z, yA / (z + d)) + px * 3.) { return vec4f(0.); }
  let b = spider_box(p, cx, x0, x1, z, d, H);
  let wc = smoothstep(px, -px, b.x);
  let ac = smoothstep(px, -px, b.y);
  let s = smoothstep(-px, px, b.z);
  let cid = vec2f(id, k);
  // the neon sign: a narrow blade of it down the front near one side, its bars of light, its glow out in the wet air
  var smk = 0.; // (the sign's blade over p)
  var sp = vec3f(0., -9., 0.);
  var sc = vec3f(0.);
  let Xf = cx + p.x * z; // (p across, on its front)
  let Yf = SPIDER_E + (p.y - SPIDER_VY) * z; // (and up it)
  let pz = px * z;
  if (L > .55) {
    let r4 = h(vec2f(id, k + 23.));
    if (r4 > .3) {
      let sh = .045 + .06 * h(vec2f(id, k + 29.));
      // (a page held upright: hung higher, clear of the song's name and its buttons under the timeline, and of its big
      // name over it)
      let s0 = select(.045, max(.045, SPIDER_E + (g.gy + .2 - SPIDER_VY) * z), g.bres.x < g.bres.y);
      let fits = step(s0 + sh + .012, H);
      let sx = select(x0 + .014, x1 - .014, r4 > .7);
      sc = select(select(vec3f(.25, .9, 1.), vec3f(1., .55, .15), r4 > .82), vec3f(1., .22, .55), r4 < .64) * fits;
      sp = vec3f(sx, s0 + sh * .5, z - .008);
      if (fr && fits > 0.) {
        let oi = Xf - sx;
        let sy = Yf - s0;
        let bd = vec2f(abs(oi) - .0055, abs(sy - sh * .5) - sh * .5);
        let db = length(max(bd, vec2f(0.))) + min(max(bd.x, bd.y), 0.); // (< 0 on it)
        let fk = 1. - step(.93, n(vec2f(T * 6., id * 7.))) * step(.75, r4) * .85; // (a few stutter now and then)
        let tube = smoothstep(pz * 1.5, 0., abs(db + .0012)); // (its tube round the edge)
        let bar = step(.4, hl(vec2f(floor(sy / .0085), id + k * 7.))) * smoothstep(pz, -pz, abs(fract(sy / .0085) - .5) - .28) * smoothstep(pz, -pz, abs(oi) - .0032);
        let sm = smoothstep(pz, -pz, db);
        sglow += sc * fk * (sm * (.25 + bar * 1.6) + tube * 1.8 + exp(-max(db, 0.) * 90.) * .3 * (1. - s) * smoothstep(0., .012, min(Xf - x0, x1 - Xf) + .01));
        smk = sm;
      }
    }
    // lit shops along the street under the nearest
    if (fr && L > .9 && Yf < .03 && h(vec2f(id, k + 31.)) > .35) {
      let r3 = h(vec2f(id, k + 19.));
      let tone = mix(vec3f(1., .7, .4), select(vec3f(.55, .85, 1.), vec3f(1., .3, .6), r3 > .8), step(.55, r3));
      let pr = fract(Xf / .017 + id * .37);
      let fq = smoothstep(.05, .14, pr) * smoothstep(.97, .88, pr); // (between the piers)
      let shop = smoothstep(-pz, pz, Yf - .003) * smoothstep(pz, -pz, Yf - .024) * smoothstep(0., pz * 2., min(Xf - x0, x1 - Xf));
      // (a page held upright: dimmer behind the song's name and its buttons)
      let dim = select(1., .4, g.bres.x < g.bres.y && p.y < g.gy + .11);
      sglow += tone * dim * (shop * (.3 + .7 * fq) * .9 * wc * (1. - s) + .12 * smoothstep(.05, 0., abs(Yf - .013)) * step(0., min(Xf - x0, x1 - Xf)));
    }
  }
  var col = vec3f(0.);
  var a = 0.;
  var si = 0.; // (its set-back: in from its sides, how tall, how much of it covers p, how far onto its side)
  var uH = 0.;
  var uc = 0.;
  var us = 0.;
  if (wc < 1.) { // (its walls hide all else)
    // its roof, under the eye: dark tar in the moon's light, brighter to its back where the moon skims it, a pale edge
    if (H < SPIDER_E && ac > wc) {
      let zr = clamp((H - SPIDER_E) / min(p.y - SPIDER_VY, -1e-5), z, z + d);
      let rz = (zr - z) / d;
      var rf = mix(vec3f(.06, .055, .12), vec3f(.016, .014, .03), L) + vec3f(.45, .6, .95) * (.2 - L * .08) * (.35 + .65 * rz * rz);
      rf += vec3f(.6, .72, 1.) * .25 * smoothstep(pz * 2., 0., abs(Yf - H)) * (1. - L * .5); // (its parapet)
      rf += hz * .05 * (1. - L);
      rf = mix(rf, hz * .42 + vec3f(.05, .03, .1), fog * .6);
      col = rf;
      a = ac;
    }
    // what stands on its top: a water tower on a low block, a mast on a tall one
    let tall = H > SPIDER_E + .12 && r2 > .3;
    let Hu = H * (.1 + .15 * h(vec2f(id, k + 13.)));
    let Ht = select(H, H + Hu, tall);
    if (!tall && h(vec2f(id, k + 17.)) > .45) {
      let zt = z + d * .55;
      let xt = x0 + (x1 - x0) * (.3 + .4 * h(vec2f(id, k + 19.)));
      let tq = vec2f(p.x - (xt - cx) / zt, p.y - SPIDER_VY - (H - SPIDER_E) / zt) * zt; // (round its foot, as it stands)
      let tank = max(abs(tq.x) - .014, abs(tq.y - .031) - .015);
      let cap = max(tq.y - .057 + abs(tq.x) * .79, .044 - tq.y);
      let legs = max(abs(abs(tq.x) - .011) - .0012, abs(tq.y - .008) - .008);
      let tc = smoothstep(px, -px, min(min(tank, cap), legs) / zt);
      var tw = mix(vec3f(.03, .025, .06), vec3f(.01, .008, .02), L) + vec3f(.45, .6, .95) * (.3 - L * .12) * smoothstep(.004, .013, tq.x);
      tw = mix(tw, hz * .42 + vec3f(.05, .03, .1), fog * .6);
      col = mix(col, tw, tc);
      a = max(a, tc);
    }
    let ant = step(.7, h(vec2f(id, k + 11.))) * (.05 + r1 * .1) * step(SPIDER_E, H);
    if (ant > 0.) {
      let za = z + d * select(.5, .6, tall);
      let ma = vec2f(p.x - ((x0 + x1) * .5 - cx) / za, p.y - SPIDER_VY - (Ht + ant - SPIDER_E) / za);
      let mc = smoothstep(px, -px, abs(ma.x) - .0014 / za) * smoothstep(px, -px, ma.y) * min(.0028 / za / px, 1.);
      col = mix(col, mix(vec3f(.02, .018, .04), hz * .42 + vec3f(.05, .03, .1), fog * .6), mc);
      a = max(a, mc);
      mast = exp(-dot(ma, ma) / (px * px * (2.5 + L * 3.))) * step(.5, fract(T * .5 + r1 * 7.));
    }
    // the set-back: a narrower block standing back on a tall one
    if (tall) {
      si = (x1 - x0) * (.12 + .12 * h(vec2f(id, k + 15.)));
      uH = Ht;
      let u = spider_box(p, cx, x0 + si, x1 - si, z + d * .3, d * .6, Ht);
      uc = smoothstep(px, -px, u.x);
      us = smoothstep(-px, px, u.z);
    }
  }
  // its walls: the set-back's where it shows, then its own over them (one wall's code for both, in a loop the shader
  // compiler keeps a loop: the theme's program made sooner)
  for (var w = 0; w < 2 + min(0, i32(g.oct)); w++) {
    let up = w == 0;
    let cw = select(wc, uc, up);
    if (cw > 0.) {
      let wl = spider_wall(p, cx, select(x0, x0 + si, up), select(x1, x1 - si, up), select(z, z + d * .3, up), select(d, d * .6, up), select(H, uH, up), select(s, us, up), L, fog, cid + select(vec2f(0.), vec2f(0., 50.), up), px, T, sp, sc);
      col = mix(col, wl * select(1. - smk * .85, 1., up), cw);
      a = max(a, cw);
    }
  }
  return vec4f(col * a, a);
}
// a searchlight's beam from o, turned a (0 straight up), as bright as it is at p: wider and fainter as it rises
fn beam(p: vec2f, o: vec2f, a: f32) -> f32 {
  let dir = vec2f(sin(a), cos(a));
  let q = p - o;
  let along = dot(q, dir);
  let across = abs(q.x * dir.y - q.y * dir.x);
  let wd = .008 + along * .045;
  return step(0., along) * exp(-across * across / (wd * wd)) * exp(-along * 1.1) * (.6 + .4 / (1. + along * 3.));
}
// the city at p, row after row from the nearest: rgb its light, a how much of the sky still shows through it. Its blocks
// stand in true perspective from the eye at cx (the near ones big, the far ones small and deep in the haze), fog low
// between them lit from the street; searchlights between the rows. (Seen in the wet street: px wider, blurred.) A row
// none of whose blocks reach p's height, or behind one that hides it all, is never worked out
fn spider_layers(p: vec2f, T: f32, px: f32, asp: f32, cx: f32) -> vec4f {
  let hz = vec3f(.95, .32, .5); // the city's own glow, low on the sky
  let N = select(3, 6, g.qf > 1.5);
  var col = vec3f(0.);
  var tr = 1.;
  let lo = p.y - SPIDER_YS; // (the fog's drift: two noises a pixel, the far rows' slow, the near ones' quicker)
  var mn = vec2f(0.);
  if (lo < .2) { mn = vec2f(n(vec2f(p.x * 2.3 - T * .012, p.y * 6.)), n(vec2f(p.x * 3. - T * .032, p.y * 7.8 + 3.))); }
  for (var j = 0; j < N; j++) {
    let i = N - 1 - j;
    if (i == N / 2) { // the searchlights, sweeping from behind the nearer blocks, swelling on the beat
      let bl = beam(p, vec2f(-asp * .22, -.55), sin(T * .23) * .55) + beam(p, vec2f(asp * .3, -.6), sin(T * .17 + 2.) * .5 - .15);
      col += tr * vec3f(.75, .85, 1.) * bl * (.55 + g.bass * .3) * (.7 + .3 * n(p * 6. + vec2f(T * .2, 0.)));
    }
    let L = f32(i) / f32(N - 1);
    let z = pow(9., 1. - L); // (how far: the nearest 1, the farthest 9)
    // (the tallest any of its blocks stands, its set-back and mast on top)
    if (p.y > SPIDER_VY + ((mix(.4, .12, L) + mix(1.9, .5, L) + mix(.5, .3, L)) * 1.25 + .16 - SPIDER_E) / z + px * 4.) { continue; }
    let fog = mix(.78, .08, pow(L, .7));
    let k = floor(L * 8. + .5);
    sglow = vec3f(0.);
    // p's own plot, then through a gap the next one out (its side turned to the middle), if p's line of sight reaches it
    var id = floor((cx + p.x * z + k * 1.73) / SPIDER_W);
    let id1 = floor((cx + p.x * (z + SPIDER_W) + k * 1.73) / SPIDER_W);
    var b = vec4f(0.);
    var ms = 0.;
    // (2, but only known while running: a loop the shader compiler keeps a loop, not two copies of a block — the theme's
    // program made sooner)
    for (var c = 0; c < 2 + min(0, i32(g.oct)); c++) {
      let e = spider_block(p, cx, z, L, k, id, px, T, fog, c == 0);
      b = vec4f(b.rgb + e.rgb * (1. - b.a), b.a + e.a * (1. - b.a));
      ms = max(ms, mast);
      if (b.a >= .999 || id1 == id) { break; }
      id = id1;
    }
    var face = b.rgb;
    if (lo < .2) { // fog drifting low between the towers, thicker near the street
      let mist = smoothstep(.2, 0., lo) * (.45 + .55 * mix(mn.x, mn.y, L));
      face = mix(face, (hz * .38 + vec3f(.05, .03, .09)) * b.a, mist * (.5 - L * .3));
    }
    col += tr * (face + vec3f(1., .12, .08) * ms * (1.6 - fog) + sglow * (.85 + g.bass * .3));
    tr *= 1. - b.a;
    if (tr <= .002) { tr = 0.; break; }
  }
  return vec4f(col, tr);
}
// the sky at p: its glow low down, the stars, the moon, its clouds
fn spider_sky(p: vec2f, T: f32, px: f32, asp: f32) -> vec3f {
  let hz = vec3f(.95, .32, .5);
  let sy = clamp(.55 - p.y * .9, 0., 1.);
  var col = mix(vec3f(.012, .02, .06), vec3f(.1, .05, .2), smoothstep(.0, .6, sy));
  col = mix(col, hz * .55, smoothstep(.45, 1.05, sy));
  let sc = p * 300.; // stars: a soft round dot each, so none blinks in or out of a pixel as the sky zooms on the beat
  let st = step(.993, hl(floor(sc))) * smoothstep(px * 1.2, 0., length(fract(sc) - .5) / 300.);
  if (st > 0.) {
    col += vec3f(.9, .95, 1.) * st * smoothstep(.55, .1, sy) * (.4 + .6 * n(p * 40. + T * 2.));
  }
  // the moon: lit up the right, the dark seas on it, a wide soft halo in the haze round it
  let mc = vec2f(asp * .27, .25);
  let mp = p - mc;
  let mr = .085;
  let md = length(mp);
  col += vec3f(.75, .8, 1.) * (exp(-md * 6.) * .2 + exp(-md * 22.) * .45);
  if (md < mr + px) {
    let sea = fbm(mp * 22. + 3.);
    let limb = sqrt(max(0., 1. - md * md / (mr * mr)));
    let moon = vec3f(1., .97, .9) * (.72 + .38 * limb) * (1. - smoothstep(.42, .72, sea) * .3);
    col = mix(col, moon, smoothstep(mr + px, mr - px, md));
  }
  // clouds drifting by, lit from the moon's side
  if (g.qf > .5 && p.y > -.05) {
    let cp = vec2f(p.x * .9 + T * .006, p.y * 3.2);
    let cd = smoothstep(.5, .8, fbm(cp * 2.2 + vec2f(0., 4.))) * smoothstep(-.05, .2, p.y);
    let clit = mix(vec3f(.12, .08, .2), vec3f(.75, .7, .85), exp(-md * 4.)) + hz * .12 * smoothstep(.3, -.05, p.y);
    col = mix(col, clit, cd * .8);
  }
  return col;
}
// where the hero is at u (0 to 1 through its swing), going dir: its hand, the line's angle; like a pendulum, slow at
// the ends of the arc and fastest at its foot
fn spider_swing(u: f32, dir: f32, asp: f32) -> vec3f {
  let th = dir * -1.15 * cos(3.1416 * u);
  let an = vec2f(dir * mix(-asp * .4, asp * .5, u), .8);
  return vec3f(an + .82 * vec2f(sin(th), -cos(th)), th);
}
// Spider: a hero's city at night — blocks in true perspective, their sides, roofs, set-backs, water towers and masts,
// row after row into a pink haze under the moon, lit rooms behind the windows,
// neon signs and lit shops along a wet street that mirrors them, fog low between the towers, searchlights sweeping the
// clouds and swelling on the beat; a masked hero swings through now and then on a line, its weight in the arc, rim-lit
// by the moon and the city; a web catches the moonlight in the corner.
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let K = g.kick;
  let R = g.bres;
  var p = uv / g.f.x;
  let asp = R.x / R.y;
  let px = 1.4 / R.y * g.f.x;
  let sw = sin(T * .045) * .025;
  p = mat2x2f(cos(sw), -sin(sw), sin(sw), cos(sw)) * p + vec2f(0., cos(T * .09) * .015 - K * .004);
  let hz = vec3f(.95, .32, .5);
  // the eye: drifting along the street, and carried on with the hero as it swings through (slow at the ends of its arc,
  // fastest at its foot), so the near blocks slide past and the far ones hardly move
  let cyc = T / 16.;
  let ph = fract(cyc);
  let dir = select(-1., 1., fmod(floor(cyc), 2.) < .5);
  let su = .5 - .5 * cos(3.1416 * clamp(ph / .3, 0., 1.));
  let cx = T * .02 + .1 * select(1. - su, su, dir > 0.);
  // (the city drawn once a pixel: here, or in the wet street what it mirrors there)
  let street = p.y < SPIDER_YS;
  let dz = max(SPIDER_YS - p.y, 0.);
  var lp = p;
  var lpx = px;
  var pud = 0.;
  var gp = vec2f(0.);
  if (street) {
    // the wet street: puddles mirror the shops and the signs, the rest of the asphalt a blurred sheen of them, broken
    // into long streaks by the rain's ripples
    gp = vec2f(p.x / (dz + .02), 1. / (dz + .02)); // (on the street: across it, along it)
    pud = smoothstep(.45, .62, n(gp * vec2f(.35, .12)));
    let rip = (n(vec2f(gp.x * 2.5, gp.y * .8 - T * 1.5)) - .5) * .005 * (1. - pud * .7);
    lp = vec2f(p.x + rip, SPIDER_YS + dz * .5);
    lpx = px * (2. + dz * 50. * (1. - pud * .8));
  }
  let cl = spider_layers(lp, T, lpx, asp, cx);
  var col = cl.rgb;
  if (!street) {
    if (cl.a > 0.) { col += cl.a * spider_sky(p, T, px, asp); }
    // fog in the streets, drifting
    let fg = smoothstep(-.2, -.6, p.y) * (.35 + .4 * n(vec2f(p.x * 3. - T * .05, p.y * 9.)));
    col = mix(col, hz * .35 + vec3f(.04, .02, .08), fg * .55);
  } else {
    let rf = col + cl.a * mix(vec3f(.1, .05, .2), hz * .55, .8);
    let fres = mix(.62, .24, smoothstep(0., .14, dz)) * mix(.55, 1., pud);
    let tar = vec3f(.016, .015, .024) * (.75 + .5 * n(gp * vec2f(1.5, .6))) + hz * .025;
    col = mix(tar, rf, fres);
    // cars along it: red tail lights going one way, white headlights the other, each mirrored below it
    for (var l = 0; l < 2; l++) {
      let fl = f32(l);
      let y0 = .007 + fl * .016;
      let v = select(-.11, .15, l == 1);
      let cx = (p.x + T * v) / .29 + fl * 5.;
      let ci = floor(cx);
      let has = step(.4, h(vec2f(ci, fl + 40.)));
      let ox = (fract(cx) - .2 - .6 * h(vec2f(ci, fl + 41.))) * .29;
      let lc = select(vec3f(1., .08, .04), vec3f(1., .9, .7), l == 1);
      let s = .0016 + fl * .0012;
      let ly = dz - y0;
      let lx = abs(ox) - .006 - fl * .002; // (its two lamps)
      let lamp = exp(-(lx * lx + ly * ly) / (s * s));
      let streak = exp(-lx * lx / (s * s * 2.)) * step(0., ly) * exp(-ly * 30.) * .25 * (.6 + pud);
      col += lc * has * (lamp * 1.6 + streak);
    }
    col = mix(col, hz * .35 + vec3f(.04, .02, .08), .16 * smoothstep(.14, 0., dz)); // (the fog at the far kerb)
  }
  // a masked hero swinging through on a line of web, every 16 s or so: in from one side, out the other — a pendulum's
  // weight in it
  if (ph < .3) {
    let u = ph / .3;
    let s0 = spider_swing(u, dir, asp);
    let hd = s0.xy;
    let an = vec2f(dir * mix(-asp * .4, asp * .5, u), .8);
    col = mix(col, vec3f(.85, .9, 1.), (1. - smoothstep(px * .4, px * 1.4, sg2(p, an, hd))) * .7);
    let c = cos(s0.z);
    let sn = sin(s0.z);
    var q = mat2x2f(c, -sn, sn, c) * (p - hd) / 1.05; // (into its frame: its line straight up, facing its way)
    q.x *= dir;
    if (q.x > -.17 && q.x < .19 && q.y > -.38 && q.y < .06) { // (only round it)
      // its rims: the moon's cool light on the side towards it, the city's pink from below, turned into its frame
      var lm = mat2x2f(c, -sn, sn, c) * vec2f(.6, .8) * .0045;
      lm.x *= dir;
      var lq = mat2x2f(c, -sn, sn, c) * vec2f(-.2, -1.) * .0035;
      lq.x *= dir;
      let hs = -cos(3.1416 * u);
      let hp = sin(3.1416 * u);
      let hv = hero(q, hs, hp);
      let fill = smoothstep(px, -px, hv);
      col = mix(col, col * .25, smoothstep(.03, 0., hv) * .5 * (1. - fill)); // (a soft shadow of the haze round it)
      col = mix(col, vec3f(.025, .02, .045), fill);
      let rimC = fill * smoothstep(-px * 2., px * 1.5, hero(q + lm, hs, hp));
      let rimP = fill * smoothstep(-px * 2., px * 1.5, hero(q + lq, hs, hp));
      col = mix(col, vec3f(.7, .88, 1.), rimC * .8);
      col = mix(col, vec3f(1., .35, .55), rimP * .55 * (1. - rimC));
    }
  }
  let wp = p - vec2f(-asp * .5 - .02, .52); // the web, from the top-left corner: fine silk catching the light
  let wr = length(wp);
  if (wr < .62 && wp.x > 0. && wp.y < 0.) {
    let wa = atan2(-wp.y, wp.x);
    let wf = fract(wa / 1.5708 * 7.);
    let spk = abs(fract(wa / 1.5708 * 7. + .5) - .5) * 1.5708 / 7. * wr;
    let u = wr / (1. - .07 * sin(3.1416 * wf));
    let ring = abs(fract(u / .075 + .5) - .5) * .075;
    let wm = step(.03, wr) * smoothstep(.62, .3, wr);
    let glint = pow(.5 + .5 * sin(wa * 9. - wr * 30. + T * .6), 8.);
    col += vec3f(.8, .85, 1.) * (1. - smoothstep(0., max(px * .9, .0012), min(spk, ring))) * wm * (.24 + glint * .7);
  }
  col *= 1. - smoothstep(.6, 1.5, length(p * vec2f(.7, 1.))) * .4;
  col *= 1. + g.bass * .12;
  return col;
}

//# Blocks
const VIG = false;
// (a cheap hash, no sine: there are many of these per pixel)
fn hb(p: vec2f) -> f32 { var q = fract(vec3f(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn vnb(p: vec2f) -> f32 {
  let i = floor(p);
  var f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(hb(i), hb(i + vec2f(1., 0.)), f.x), mix(hb(i + vec2f(0., 1.)), hb(i + vec2f(1., 1.)), f.x), f.y);
}
// the ground's height (in blocks), from the map worked out once (themes/blocks.rs: a 256×256 patch, repeating): its
// whole blocks in red, its fraction in green
fn hm(c: vec2f) -> vec4f { return textureLoad(ta, vec2i(c - 256. * floor(c / 256.)), 0); }
fn hv(c: vec2f) -> f32 { let m = hm(c); return floor(m.r * 255. + .5) + m.g; }
fn ground(c: vec2f) -> f32 { return floor(hm(c).r * 255. + .5); }
fn hills(p: vec2f) -> f32 { // (smooth between columns: the camera's height)
  let i = floor(p);
  var f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(hv(i), hv(i + vec2f(1., 0.)), f.x), mix(hv(i + vec2f(0., 1.)), hv(i + vec2f(1., 1.)), f.x), f.y);
}
// a tree for each 9×9 patch (not all of them): its trunk's column, and the ground there (z < 0: none)
fn tree(r: vec2f) -> vec3f {
  let tc = r * 9. + 2. + floor(vec2f(hb(r), hb(r + 7.1)) * 5.);
  let gr = ground(tc);
  return vec3f(tc, select(-1., gr, hb(r + 3.3) < .5 && gr > 10.));
}
// the sky, looking along rd: dusk — a warm low sun (square), its glow, the blue above, a few stars
const SUN = vec3f(-.58, .3, .76);
fn sky(rd: vec3f, T: f32) -> vec3f {
  let y = rd.y;
  var c = mix(vec3f(.93, .52, .36), vec3f(.2, .27, .55), smoothstep(-.02, .32, y));
  c = mix(c, vec3f(.06, .08, .2), smoothstep(.3, .75, y));
  c = mix(c, vec3f(.36, .22, .3), smoothstep(0., -.2, y));
  let s = normalize(SUN);
  let sr = normalize(cross(vec3f(0., 1., 0.), s));
  let su = cross(s, sr);
  let sq = vec2f(dot(rd, sr), dot(rd, su)) / max(dot(rd, s), .01);
  c += vec3f(1., .55, .25) * exp(-length(sq) * 4.) * .5 * step(0., dot(rd, s));
  c = mix(c, vec3f(1., .93, .7), step(max(abs(sq.x), abs(sq.y)), .055) * step(0., dot(rd, s)));
  let st = floor(rd.xz / max(rd.y, .05) * 90.);
  c += vec3f(.9) * step(.996, hb(st)) * smoothstep(.25, .5, y) * (.5 + .5 * sin(T * 2. + hb(st + 1.) * 40.));
  return c;
}
// the low sun on a point, from its light worked out once (themes/blocks.rs: under the heights, at 4 × 4 points a column):
// 0 in a hill's shadow, 1 in the open, the soft edge between as the sun's disc gives it — the four nearest points of its
// own column blended (never a neighbour's: a cliff's foot stays dark against its wall)
fn blocksSunAt(i: vec2f, y: f32) -> f32 {
  let e = textureLoad(ta, vec2i(i - 1024. * floor(i / 1024.)) + vec2i(0, 256), 0);
  let hard = floor(e.r * 255. + .5) + e.g;
  return select(0., smoothstep(0., 1., (y - hard + e.b * 15.9375) / max(e.a * 15.9375, .001)), y >= hard);
}
fn blocksSun(p: vec3f) -> f32 {
  let c = floor(p.xz) * 4.;
  let u = clamp(p.xz * 4. - .5, c, c + 3.);
  let i = min(floor(u), c + 2.);
  let f = u - i;
  return mix(mix(blocksSunAt(i, p.y), blocksSunAt(i + vec2f(1., 0.), p.y), f.x),
             mix(blocksSunAt(i + vec2f(0., 1.), p.y), blocksSunAt(i + vec2f(1., 1.), p.y), f.x), f.y);
}
// (the height a point must be over to see the sun, at the nearest of those points: the light shafts' one look)
fn blocksSunH(p: vec3f) -> f32 {
  let i = floor(p.xz * 4.);
  let e = textureLoad(ta, vec2i(i - 1024. * floor(i / 1024.)) + vec2i(0, 256), 0);
  return floor(e.r * 255. + .5) + e.g;
}
fn blocksBox(p: vec3f, iv: vec3f, lo: vec3f, hi: vec3f) -> bool {
  let a = (lo - p) * iv;
  let b = (hi - p) * iv;
  let n = min(a, b);
  let f = max(a, b);
  let tn = max(max(n.x, n.y), n.z);
  return tn > 0. && tn < min(min(f.x, f.y), f.z);
}
// and the trees' shadows: the ray toward the sun against the trees of the first five 9×9 patches it passes over (a
// farther one's top is under the ray by then), each tree the six boxes its blocks make — its trunk, its leaves' crosses
fn blocksTrees(p: vec3f) -> f32 {
  let sd = normalize(SUN);
  let iv = 1. / sd;
  var r = floor(p.xz / 9.);
  let st = sign(sd.xz);
  let tD = abs(9. * iv.xz);
  var side = (st * (r * 9. - p.xz) + (st * .5 + .5) * 9.) * abs(iv.xz);
  var tin = 0.;
  for (var i = 0; i < 5; i++) {
    let tr = tree(r);
    if (tr.z > 0. && p.y + sd.y * tin < tr.z + 7.) {
      let b = vec3f(tr.x, tr.z, tr.y);
      if (blocksBox(p, iv, b, b + vec3f(1., 5., 1.))
          || blocksBox(p, iv, b + vec3f(-2., 3., -1.), b + vec3f(3., 5., 2.))
          || blocksBox(p, iv, b + vec3f(-1., 3., -2.), b + vec3f(2., 5., 3.))
          || blocksBox(p, iv, b + vec3f(-1., 5., -1.), b + vec3f(2., 6., 2.))
          || blocksBox(p, iv, b + vec3f(-1., 6., 0.), b + vec3f(2., 7., 1.))
          || blocksBox(p, iv, b + vec3f(0., 6., -1.), b + vec3f(1., 7., 2.))) { return 0.; }
    }
    if (side.x < side.y) { tin = side.x; side.x += tD.x; r.x += st.x; } else { tin = side.y; side.y += tD.y; r.y += st.y; }
    if (p.y + sd.y * tin > 40.) { break; }
  }
  return 1.;
}
// What a ray met: k the block (0 nothing: the sky), d the distance, n the face's normal
struct Hit { k: f32, d: f32, n: vec3f };
// Through the world from ro along rd, block by block (the cell the ray's in, stepped to whichever face it crosses first);
// over the air above everything near — the highest top within 4 columns (the map's blue) and this patch's tree — in one
// leap, to where it leaves that air or comes down to its top: the very same blocks met, in far fewer steps (so the same
// steps now reach the far hills, where they ran out before and showed the sky)
fn march(ro: vec3f, rd: vec3f, N: i32) -> Hit {
  var o = Hit(0., 1e9, vec3f(0.));
  var cell = floor(ro);
  let st = sign(rd);
  let tD = abs(1. / rd);
  var side = (st * (cell - ro) + st * .5 + .5) * tD;
  var m = vec3f(0.);
  var col = vec2f(1e9);
  var reg = vec2f(1e9);
  var gr = 0.;
  var near = 0.;
  var tr = vec3f(0., 0., -1.);
  for (var i = 0; i < 120; i++) {
    if (i >= N) { break; }
    if (cell.x != col.x || cell.z != col.y) {
      col = cell.xz;
      let h = hm(col);
      gr = floor(h.r * 255. + .5);
      near = select(99., floor(h.b * 255. + .5), h.b > 0.); // (a map without it: no leaps)
      let r = floor(col / 9.);
      if (any(r != reg)) { reg = r; tr = tree(r); }
    }
    var k = 0.;
    if (cell.y < gr) {
      let d = gr - 1. - cell.y;
      let beach = step(gr, 10.5);
      k = select(select(3., mix(2., 4., beach), d < 3.5), mix(1., 4., beach), d < .5);
    } else if (cell.y < 9.) {
      k = 5.;
    } else if (tr.z > 0.) {
      let d = abs(cell.xz - tr.xy);
      let y = cell.y - tr.z;
      if (d.x + d.y < .5 && y < 4.5) { k = 6.; }
      else if (y > 2.5 && y < 4.5 && max(d.x, d.y) < 2.5 && d.x + d.y < 3.5) { k = 7.; }
      else if (y > 4.5 && y < 6.5 && max(d.x, d.y) < 1.5 && (y < 5.5 || d.x + d.y < 1.5)) { k = 7.; }
    }
    if (k > 0.) { o.k = k; o.d = dot(side - tD, m); o.n = -m * st; return o; }
    if (cell.y > 34. && rd.y > 0.) { break; }
    let t = dot(side - tD, m); // (where it came into this cell)
    let lo = max(near, tr.z + 7.);
    if (cell.y >= lo) {
      let b0 = max(col - 4., reg * 9.);
      let b1 = min(col + 5., reg * 9. + 9.);
      let tx = (select(b0, b1, rd.xz > vec2f(0.)) - ro.xz) / rd.xz;
      let tn = min(min(tx.x, tx.y), select(1e9, (lo - ro.y) / rd.y, rd.y < 0.));
      if (tn > t + 1.5) {
        cell = floor(ro + rd * tn);
        if (tn == tx.x) { cell.x = select(b0.x - 1., b1.x, rd.x > 0.); m = vec3f(1., 0., 0.); }
        else if (tn == tx.y) { cell.z = select(b0.y - 1., b1.y, rd.z > 0.); m = vec3f(0., 0., 1.); }
        else { cell.y = lo - 1.; m = vec3f(0., 1., 0.); }
        side = (st * (cell - ro) + st * .5 + .5) * tD;
        continue;
      }
    }
    m = step(side, side.yzx) * step(side, side.zxy);
    side += m * tD;
    cell += m * st;
  }
  return o;
}
// a face's colour: its block's texture (16×16 texels, each its own shade) — t the texel, v how far up the face (0…1)
fn tex(k: f32, nr: vec3f, t: vec2f, v: f32, T: f32) -> vec3f {
  let r = hb(t + k * 17.);
  let r2 = hb(t * 1.7 + k * 31.);
  let grass = vec3f(.36, .6, .22) * (.82 + r * .3);
  let dirt = vec3f(.52, .36, .24) * (.78 + r * .36);
  if (k < 1.5) {
    if (nr.y > .5) { return grass; }
    if (nr.y < -.5) { return dirt; }
    return select(dirt, grass, v > 1. - (2. + floor(r2 * 3.)) / 16.);
  }
  if (k < 2.5) { return dirt; }
  if (k < 3.5) { return vec3f(.47, .47, .49) * (.78 + r * .3) * select(1., .7, r2 > .9); }
  if (k < 4.5) { return vec3f(.86, .8, .56) * (.9 + r * .14); }
  if (k < 5.5) { return vec3f(.16, .3, .66) * (.85 + .2 * hb(t + floor(T * 3.))); }
  if (k < 6.5) {
    if (abs(nr.y) > .5) { return mix(vec3f(.62, .5, .32), vec3f(.45, .34, .2), step(.5, fract(length(t - 7.5) / 3.))); }
    return vec3f(.4, .3, .18) * (.8 + .3 * hb(vec2f(t.x, 0.)));
  }
  return vec3f(.2, .45, .13) * (.55 + r * .55) * select(1., .55, r2 > .85);
}
// (is this cell solid ground: for the corners' shade)
fn solid(c: vec3f) -> f32 { return step(c.y + .5, ground(c.xz)); }
// a texel's relief: each of a face's 16×16 texels raised as high as its shade is bright, so tilted by its neighbours' —
// the face's depth, which the low sun picks out texel by texel (constant across a texel: the pixels stay whole)
fn blocksBump(k: f32, t: vec2f) -> vec2f {
  let o = vec2f(k * 17.);
  return vec2f(hb((t + vec2f(15., 0.)) % 16. + o) - hb((t + vec2f(1., 0.)) % 16. + o),
               hb((t + vec2f(0., 15.)) % 16. + o) - hb((t + vec2f(0., 1.)) % 16. + o));
}
// how much open sky a face's point sees: each of its four corners darkened by the blocks beside it (sides and corner),
// blended across the face — the soft dark in every crease (a side face's eight neighbours in three columns: three looks)
fn creases(hp: vec3f, nr: vec3f) -> f32 {
  let an = abs(nr);
  let tu = select(vec3f(1., 0., 0.), vec3f(0., 0., 1.), an.x > .5);
  let tv = select(vec3f(0., 1., 0.), vec3f(0., 0., 1.), an.y > .5);
  let a = floor(hp + nr * .5);
  let f = vec2f(fract(dot(hp, tu)), fract(dot(hp, tv)));
  var su: f32; var sd: f32; var sv: f32; var sw: f32; var c00: f32; var c10: f32; var c01: f32; var c11: f32;
  if (an.y > .5) {
    su = solid(a + tu); sd = solid(a - tu); sv = solid(a + tv); sw = solid(a - tv);
    c00 = solid(a - tu - tv); c10 = solid(a + tu - tv); c01 = solid(a - tu + tv); c11 = solid(a + tu + tv);
  } else {
    let g0 = ground(a.xz);
    let gp = ground(a.xz + tu.xz);
    let gm = ground(a.xz - tu.xz);
    su = step(a.y + .5, gp); sd = step(a.y + .5, gm); sv = step(a.y + 1.5, g0); sw = step(a.y - .5, g0);
    c00 = step(a.y - .5, gm); c10 = step(a.y - .5, gp); c01 = step(a.y + 1.5, gm); c11 = step(a.y + 1.5, gp);
  }
  let v00 = select(3. - sd - sw - c00, 0., sd * sw > .5);
  let v10 = select(3. - su - sw - c10, 0., su * sw > .5);
  let v01 = select(3. - sd - sv - c01, 0., sd * sv > .5);
  let v11 = select(3. - su - sv - c11, 0., su * sv > .5);
  let s = smoothstep(vec2f(0.), vec2f(1.), f);
  return (mix(mix(v00, v10, s.x), mix(v01, v11, s.x), s.y) / 3.) * .8 + .2;
}
const SUNC = vec3f(2.2, 1.75, 1.15); // (the low sun's light: warm and strong, the grass still green in it)
const SKYC = vec3f(.3, .36, .62);   // (the blue sky's, from above)
// a face lit: the sun on every texel's own tilt (and its shadow from High up, soft-edged: the sun a disc), the sky from
// above, the warm ground's bounce, the creases' shade; leaves glow with the sun behind them, the grass's sheen, the
// stone's dull gleam; dist how far off (the texels' tilt fading as they shrink under a pixel)
fn lit(k: f32, hp: vec3f, nr: vec3f, rd: vec3f, T: f32, deep: bool, dist: f32) -> vec3f {
  let an = abs(nr);
  var fuv = hp.xy;
  var tu = vec3f(1., 0., 0.);
  var tv = vec3f(0., 1., 0.);
  if (an.y > .5) { fuv = hp.xz; tv = vec3f(0., 0., 1.); } else if (an.x > .5) { fuv = hp.zy; tu = vec3f(0., 0., 1.); }
  let tx = floor(fract(fuv) * 16.);
  var c = tex(k, nr, tx, fract(hp.y), T);
  if ((k < 1.5 && nr.y > .5) || k > 6.5) { // (the grass's and the leaves' green shifting block by block across the land)
    c *= mix(vec3f(1.1, .97, .78), vec3f(.86, 1.04, .98), vnb(floor(hp.xz) * .09));
  }
  let bp = blocksBump(k, tx) * select(.3, .8, k > 2.5 && k < 3.5) * exp(-dist * .022); // (gentle on grass: the low sun
  // makes every tilt count there; stone rough)
  let bn = normalize(nr + tu * bp.x + tv * bp.y);
  let sd = normalize(SUN);
  let facing = dot(nr, sd) > 0.;
  let sunlit = max(dot(bn, sd), 0.) * select(0., 1., facing);
  var sh = 1.;
  if (g.qf > 1.5 && facing) { // (from High up; the trees' too where it's seen straight, not mirrored)
    let sp = hp + nr * .02;
    sh = blocksSun(sp);
    if (deep && sh > 0.) { sh *= blocksTrees(sp); }
  }
  var ao = 1.;
  if (g.qf > .5 && k < 4.5) { ao = creases(hp, nr); }
  let amb = SKYC * (.55 + .45 * bn.y + .3 * dot(bn.xz, sd.xz)) + vec3f(.42, .26, .16) * (.5 - .5 * bn.y) * .55; // (the sky brighter on the sun's side: the texels' relief shows in the shade too)
  var L = SUNC * sunlit * sh + amb * ao * .7;
  if (k > 6.5) { L += SUNC * pow(max(dot(rd, sd), 0.), 4.) * .45 * ao; } // (leaves lit through)
  var col = c * L;
  if (nr.y > .5 && k < 1.5) { // (the grass's sheen toward the sun)
    col += SUNC * pow(max(dot(reflect(rd, bn), sd), 0.), 24.) * .12 * sh;
  }
  if (k > 2.5 && k < 4.5) { // (stone's and sand's dull gleam: broad, never a glint)
    col += SUNC * pow(max(dot(reflect(rd, bn), sd), 0.), 8.) * select(.05, .09, k < 3.5) * sh * ao;
  }
  return col;
}
// the air between: the haze thickening far off and low in the valleys, lit gold toward the sun
fn air(col: vec3f, sk: vec3f, rd: vec3f, d: f32, y: f32) -> vec3f {
  let sd = normalize(SUN);
  let fog = 1. - exp(-d * .004 - d * d * .00004); // (clear near, thickening far off: the horizon's haze)
  let mist = (1. - exp(-d * .025)) * exp(-max(y - 9., 0.) * .3) * .32;
  let glow = SUNC * .2 * pow(max(dot(rd, sd), 0.), 6.);
  return mix(mix(col, sk + glow, fog), vec3f(1., .62, .34) * .75 + glow, mist * (1. - fog));
}
// Blocks: flying over a blocky world at dusk, lit as a game's best light would light it — hills of grass and stone,
// sand by the water, trees, a square sun low in the sky; every face textured in 16×16 texels, the warm sun on it and the
// blue sky, every crease softly darkened (from Balanced up), long shadows (High up), water mirroring the sky and the hills
// (Ultra up), golden haze in the valleys, light shafts through it (Ultra up), the sun's bloom.
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let tt = T * .5;
  var ro = vec3f(sin(tt * .045) * 40., 0., tt * 4.2);
  ro.y = max(23., hills(ro.xz) + 8.) + g.kick * .35; // (over the hills, never through them)
  let yaw = sin(tt * .033) * .5 - .25;
  let pitch = -.24;
  let fw = vec3f(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch));
  let rt = normalize(cross(vec3f(0., 1., 0.), fw));
  let up = cross(fw, rt);
  let rd = normalize(fw * 1.35 + rt * uv.x + up * uv.y);
  let sd = normalize(SUN);
  let sk = sky(rd, T);
  let hit = march(ro, rd, select(75, 120, g.qf > 1.5));
  var col = sk;
  var dist = 1e9;
  if (hit.k > 0.) {
    let hp = ro + rd * hit.d;
    dist = hit.d;
    if (hit.k > 4.5 && hit.k < 5.5) {
      // water: rippled, deep teal where deep and clear over the sand where shallow, the sky (and from Ultra the
      // hills) mirrored in it as much as its angle gives, the sun's glints
      let q = hp.xz * .7 + vec2f(T * .35, T * .2);
      let wn = normalize(vec3f(vnb(q) - vnb(q + vec2f(.6, 0.)), 3.2, vnb(q) - vnb(q + vec2f(0., .6))));
      let depth = 9. - ground(floor(hp.xz));
      let wsh = select(1., blocksSun(hp + vec3f(0., .02, 0.)), g.qf > 1.5); // (the hills' shadows on it)
      let body = mix(vec3f(.02, .09, .12), vec3f(.32, .4, .28) * SUNC * .35 * (.45 + .55 * wsh), exp(-depth * .45));
      var rr = reflect(rd, wn);
      rr.y = abs(rr.y); // (a ripple tilted past the view never mirrors the water itself)
      let rs = sky(rr, T);
      var refl = rs;
      if (g.qf > 2.5) {
        let rh = march(hp + vec3f(0., .02, 0.), rr, 48);
        if (rh.k > 0.) { refl = air(lit(rh.k, hp + rr * rh.d, rh.n, rr, T, false, hit.d + rh.d), rs, rr, rh.d, hp.y); }
      }
      let fr = .03 + .97 * pow(1. - max(dot(-rd, wn), 0.), 5.);
      col = mix(body, refl, fr) + SUNC * pow(max(dot(rr, sd), 0.), 220.) * (1.6 + g.high * 2.) * wsh; // (glints sparkling with the highs)
    } else {
      col = lit(hit.k, hp, hit.n, rd, T, true, hit.d);
    }
    col = air(col, sk, rd, hit.d, hp.y);
  }
  if (rd.y > 0.) { // clouds: blocky slabs drifting high up, gold on the sun's side, shaded under
    let tc = (52. - ro.y) / rd.y;
    let cp = ro.xz + rd.xz * tc + vec2f(T * 1.2, 0.);
    let on = step(.62, vnb(floor(cp / 10.) * .35));
    let edge = 1. - step(.62, vnb(floor((cp - sd.xz * 14.) / 10.) * .35)); // (open toward the sun: lit there)
    let cc = mix(vec3f(.5, .4, .62), vec3f(1.5, .9, .6), .3 + .7 * edge) + SUNC * .25 * pow(max(dot(rd, sd), 0.), 5.);
    col = mix(col, mix(cc, sk, .25), on * .7 * exp(-tc * .004) * step(tc, dist));
  }
  if (g.qf > 2.5) { // light shafts: the sun's light in the haze along the view, where the hills don't hide it
    var sum = 0.;
    let j = hb(fc);
    let far = min(dist, 160.);
    for (var i = 0; i < 10; i++) {
      let p = ro + rd * far * (f32(i) + j) / 10.;
      sum += smoothstep(-2., 2., p.y - blocksSunH(p)) * exp(-max(p.y - 9., 0.) * .05);
    }
    col += SUNC * vec3f(1., .8, .6) * (sum / 10.) * pow(max(dot(rd, sd), 0.), 3.) * (1. - exp(-far * .012)) * (.5 + g.bass * .35); // (the shafts brighter on the bass)
  }
  col += SUNC * (.5 * exp(-length(rd - sd) * 14.) + (.08 + g.bass * .07) * exp(-length(rd - sd) * 3.)); // (the sun's bloom, swelling on the bass)
  col = clamp(col * (col * 2.51 + .03) / (col * (col * 2.43 + .59) + .14), vec3f(0.), vec3f(1.)); // (a film's tone curve)
  col = clamp(mix(vec3f(dot(col, vec3f(.3, .55, .15))), col, 1.3), vec3f(0.), vec3f(1.)); // (and its colour, rich)
  col = col * col * (3. - 2. * col) * .35 + col * .65;
  col *= .8 * (1. - smoothstep(.55, 1.4, length(uv / g.f.x * vec2f(.8, 1.))) * .5) * (1. + g.bass * .3); // (a little dimmed: the lyrics read over it)
  return col;
}
//# Tactical
const VIG = false;
// Tactical: a dark hangar at night, seen in 3D from a slowly drifting camera — polished concrete that mirrors the
// lights, a painted zone on it rubbed through, tall concrete pillars with signal red feet, cover blocks and crates in
// chipped paint casting real shadows, the walls' feet painted navy, the back wall's angled panels with signal red light
// strips (brighter on the kick), a cold shaft of light through a roof window with dust hanging in it and the crates'
// shadows cut through it, the floor it lands on throwing its light back up into the room, the corners darker where
// little light gets in and where things stand on the floor, a scan ring going out across the floor. The shadows soft as
// their lights are wide (sharp at a box's foot, softer off it; the red strip's long across it), each surface its own
// roughness and sheen (cast concrete, polished floor, paint, bare steel where it's chipped). Lit in linear light,
// filmic tone at the end. (What's the same all along a view — where it crosses the shaft, where the crates shade it —
// is worked out once, not at each step of the haze; only the crates can stand in the shaft's way, so only they are
// asked.)
fn tc_box(ro: vec3f, rd0: vec3f, b: vec3f) -> vec4f { // (distance in and the face's normal; x -1 when missed)
  let rd = select(rd0, vec3f(1e-5), abs(rd0) < vec3f(1e-5));
  let m = 1. / rd;
  let nn = m * ro;
  let k = abs(m) * b;
  let t1 = -nn - k;
  let t2 = -nn + k;
  let tn = max(max(t1.x, t1.y), t1.z);
  let tf = min(min(t2.x, t2.y), t2.z);
  if (tn > tf || tn < 0.) { return vec4f(-1.); }
  return vec4f(tn, -sign(rd) * step(t1.yzx, t1.xyz) * step(t1.zxy, t1.xyz));
}
fn tc_boxes(i: i32) -> array<vec3f, 2> { // (the pillars, the low cover and the crates: middle, half size)
  switch i {
    case 0: { return array<vec3f, 2>(vec3f(-5.4, 3.5, 1.), vec3f(.5, 3.5, .5)); }
    case 1: { return array<vec3f, 2>(vec3f(5.4, 3.5, 1.), vec3f(.5, 3.5, .5)); }
    case 2: { return array<vec3f, 2>(vec3f(-5.4, 3.5, 6.8), vec3f(.5, 3.5, .5)); }
    case 3: { return array<vec3f, 2>(vec3f(5.4, 3.5, 6.8), vec3f(.5, 3.5, .5)); }
    case 4: { return array<vec3f, 2>(vec3f(1.9, .55, 2.2), vec3f(1.5, .55, .3)); }
    case 5: { return array<vec3f, 2>(vec3f(-2.7, .7, 4.6), vec3f(.7, .7, .7)); }
    default: { return array<vec3f, 2>(vec3f(-2.55, 1.85, 4.7), vec3f(.45, .45, .45)); }
  }
}
struct TH { t: f32, n: vec3f, m: f32, c: vec3f };
fn tc_trace(ro: vec3f, rd: vec3f) -> TH {
  var r = TH(1e4, vec3f(0., 1., 0.), 0., vec3f(0.));
  if (rd.y < 0.) { r.t = -ro.y / rd.y; }
  if (rd.y > 0.) { let s = (7. - ro.y) / rd.y; if (s < r.t) { r = TH(s, vec3f(0., -1., 0.), 3., vec3f(0.)); } }
  if (rd.z > 0.) { let s = (10. - ro.z) / rd.z; if (s < r.t) { r = TH(s, vec3f(0., 0., -1.), 1., vec3f(0.)); } }
  if (rd.z < 0.) { let s = (-14. - ro.z) / rd.z; if (s < r.t) { r = TH(s, vec3f(0., 0., 1.), 2., vec3f(0.)); } }
  if (abs(rd.x) > 1e-4) { let s = (9. * sign(rd.x) - ro.x) / rd.x; if (s < r.t) { r = TH(s, vec3f(-sign(rd.x), 0., 0.), 2., vec3f(0.)); } }
  for (var i = 0; i < 7; i++) {
    let b = tc_boxes(i);
    let q = tc_box(ro - b[0], rd, b[1]);
    if (q.x >= 0. && q.x < r.t) { r = TH(q.x, q.yzw, 4. + f32(i), b[0]); }
  }
  return r;
}
// how much of a light dist away along l reaches p past the boxes i0 to i1 (box `own`, the one p is on, left out), the
// light kx wide along x (a strip) and k0 all round, both as seen from a metre off. A box seen along l is three bands
// across each other (one for each pair of its sides), so its shadow is worked out at once, not stepped through: each
// band's edge as soft as the light is wide where the box stands — sharp where a box meets what it stands on, wider
// further off; a strip's length softens the edges across it, never those along it (only boxes near the view asked)
fn tc_soft(p: vec3f, l: vec3f, dist: f32, kx: f32, k0: f32, i0: i32, i1: i32, own: i32) -> f32 {
  let al = abs(l);
  let nq = inverseSqrt(vec3f(l.y * l.y + l.z * l.z, l.x * l.x + l.z * l.z, l.x * l.x + l.y * l.y) + 1e-9);
  let kw = vec3f(0., al.z * nq.y, al.y * nq.z) * kx + k0; // (each band's softness at a metre: a strip blurs none along it)
  let g = nq / (2. * kw);
  let km = max(kw.y, kw.z);
  var v = 1.;
  for (var i = i0; i <= i1; i++) {
    let b = tc_boxes(i);
    let o = b[0] - p;
    let dc = dot(o, l); // (how far along the light the box stands)
    let e = b[1];
    let rb = e.x + e.y + e.z + dc * km;
    if (i == own || dc <= 0. || dc >= dist || dot(o, o) - dc * dc > rb * rb) { continue; }
    let c = clamp(.5 - (abs(cross(l, o)) - e.yxx * al.zzy - e.zzy * al.yxx) * g / dc, vec3f(0.), vec3f(1.));
    let s = c * c * (3. - 2. * c);
    v *= 1. - s.x * s.y * s.z;
  }
  return v;
}
// how open p is to the room's soft light: 1 out in the open, less where the floor, the walls and the roof meet, and
// where the pillars, the cover and the crates stand on the floor or on each other (each box's nearness found at once)
fn tc_ao(p: vec3f, n: vec3f) -> f32 {
  let a = p + n * .5;
  var d = min(min(a.y, 7. - a.y), min(9. - abs(a.x), min(10. - a.z, a.z + 14.)));
  if (abs(a.z - 4.) < 4. && abs(a.x) < 6.6) { // (the boxes: none within half a metre of the hall's other parts)
    for (var i = 0; i < 7; i++) {
      let b = tc_boxes(i);
      let q = abs(a - b[0]) - b[1];
      d = min(d, length(max(q, vec3f(0.))) + min(max(q.x, max(q.y, q.z)), 0.));
    }
  }
  return clamp(.35 + 1.3 * d, .35, 1.);
}
// the light down through the roof window at p (the window's frame and bars in it), not counting what's in its way
fn tc_shaft(p: vec3f, ld: vec3f) -> f32 {
  let q = p - ld * ((7. - p.y) / -ld.y);
  let w = vec2f(q.x + 2.6, q.z - 3.4);
  if (abs(w.x) > 2.2 || abs(w.y) > 3.) { return 0.; }
  let bars = smoothstep(.05, .1, abs(fract(w.x / 1.1) - .5) * 1.1) * smoothstep(.05, .1, abs(fract(w.y / 1.5) - .5) * 1.5);
  return bars * smoothstep(2.2, 2.05, abs(w.x)) * smoothstep(3., 2.85, abs(w.y));
}
// (and as it lands on things: the bars' and the frame's shadows softer the further below the window they fall, the
// night sky's light not one point; in the air the haze's own grain hides that)
fn tc_beam(p: vec3f, ld: vec3f) -> f32 {
  let wd = (7. - p.y) / -ld.y;
  let q = p - ld * wd;
  let w = vec2f(q.x + 2.6, q.z - 3.4);
  let b = wd * .01;
  if (abs(w.x) > 2.2 + b || abs(w.y) > 3. + b) { return 0.; }
  let bars = smoothstep(.05 - b, .1 + b, abs(fract(w.x / 1.1) - .5) * 1.1) * smoothstep(.05 - b, .1 + b, abs(fract(w.y / 1.5) - .5) * 1.5);
  return bars * smoothstep(2.2 + b, 2.05 - b, abs(w.x)) * smoothstep(3. + b, 2.85 - b, abs(w.y));
}
// (the s with a s <= b for each of the three, kept within r)
fn tc_cut(r: vec2f, a0: vec3f, b: vec3f) -> vec2f {
  let a = select(a0, vec3f(1e-7), abs(a0) < vec3f(1e-7));
  let q = b / a;
  let hi = select(vec3f(1e9), q, a > vec3f(0.));
  let lo = select(vec3f(-1e9), q, a < vec3f(0.));
  return vec2f(max(r.x, max(max(lo.x, lo.y), lo.z)), min(r.y, min(min(hi.x, hi.y), hi.z)));
}
// where along the view ro + rd s box i stands between the air and the roof window (up to 30 towards it): from x to y,
// none when x > y — the very points a step-by-step test would find shaded, found at once
fn tc_lit(ro: vec3f, rd: vec3f, ld: vec3f, i: i32) -> vec2f {
  let b = tc_boxes(i);
  let il = 1. / ld;
  let be = rd * il;
  let a0 = (ro - b[0] - sign(ld) * b[1]) * il; // (how far towards the window the box begins, at s 0, on each axis)
  let a1 = (ro - b[0] + sign(ld) * b[1]) * il; // (and ends)
  var r = vec2f(0., 1e9);
  r = tc_cut(r, be - be.yzx, a1.yzx - a0);
  r = tc_cut(r, be - be.zxy, a1.zxy - a0);
  r = tc_cut(r, -be, a1);
  return tc_cut(r, be, 30. - a0);
}
// the back wall's own light at x, y: the long strip and the angled red signals drifting along their rows; wide for a
// blurred mirror image of it
fn tc_glow(x: f32, y: f32, wide: f32, C1: vec3f, K: f32, t: f32) -> vec3f {
  let strip = exp(-pow(abs(y - 4.4) / (.035 + wide), 2.)) * smoothstep(6.6, 6.2 - wide, abs(x)) / (1. + wide * 12.);
  let u = x * .94 + y * .34;
  let v = -x * .34 + y * .94;
  let row = floor(v / .9);
  let cell = floor((u + row * 1.7 + t * select(.6, -.6, fract(row * .5) < .25)) / 2.6);
  let on = step(.72, h(vec2f(cell, row)));
  let fx = fract((u + row * 1.7 + t * select(.6, -.6, fract(row * .5) < .25)) / 2.6) * 2.6;
  let seg = smoothstep(.0, .2, fx) * smoothstep(1.8, 1.6, fx) * on * step(abs(y - 2.6), 1.6) * step(abs(x), 7.5);
  let line = exp(-pow(abs(fract(v / .9) - .5) * .9 / (.012 + wide), 2.)) / (1. + wide * 20.);
  let halo = exp(-abs(fract(v / .9) - .5) * .9 / (.08 + wide)) * seg * .25;
  return C1 * (strip * 5. + (line + halo) * seg * 3.) * (1. + K * 1.4);
}
struct TM { c: vec3f, r: f32, f: f32 }; // (a surface: its colour, its roughness, its sheen head on — .04 paint and stone, more bare steel)
// a light's glint off a surface's microfacets (GGX), its sheen rising towards a mirror's at a grazing light
fn tc_spec(n: vec3f, l: vec3f, v: vec3f, a2: f32, f0: f32) -> f32 {
  let hh = normalize(l + v);
  let nh = max(dot(n, hh), 0.);
  let dd = nh * nh * (a2 - 1.) + 1.;
  return a2 / (3.1416 * dd * dd) * (f0 + (1. - f0) * pow(1. - max(dot(hh, v), 0.), 5.));
}
fn tc_light(p: vec3f, n: vec3f, v: vec3f, m: TM, C1: vec3f, sunc: vec3f, ld: vec3f, K: f32, hq: bool, ao: f32, own: i32) -> vec3f {
  let alb = m.c;
  var o = alb * (vec3f(.018, .027, .042) + vec3f(.036, .052, .08) * (n.y * .5 + .5)) * ao; // (the dark hall's own fill)
  let cl = normalize(vec3f(-8., 6., -2.) - p); // (a cold light high on the left)
  o += alb * vec3f(.15, .3, .5) * max(dot(n, cl), 0.) * .3 * (.5 + .5 * ao);
  let bl = vec3f(.9, 0., 5.36) - p; // (the shaft's light thrown back up off the floor it lands on)
  let bd = dot(bl, bl);
  let bn = bl * inverseSqrt(bd + 1e-4);
  o += alb * sunc * .17 * max(dot(n, bn), 0.) * max(-bn.y, 0.) / (bd * .5 + 2.) * ao;
  let a2 = max(m.r * m.r, .002);
  for (var i = 0; i < 2; i++) { // the red strip, as two lights along it, each as long as its half (one, all of it)
    if (!hq && i == 1) { break; }
    let lp = vec3f(select(-3., 3., i == 1) * select(0., 1., hq), 4.4, 9.8);
    var l = lp - p;
    let d2 = dot(l, l);
    let dl = sqrt(d2);
    l /= dl;
    let nl = max(dot(n, l), 0.);
    if (nl <= 0.) { continue; }
    let sh = tc_soft(p, l, dl, select(6.6, 3.3, hq) / dl, .05 / dl, 0, 6, own);
    o += C1 * (5. / (select(2., 1., hq))) * (1. + K * 1.2) / (d2 + 1.) * nl * sh * (alb / 3.1416 + tc_spec(n, l, v, a2, m.f) * .25);
  }
  let sl = -ld;
  let nl = max(dot(n, sl), 0.);
  if (nl > 0.) {
    let sh = tc_beam(p, ld);
    if (sh > 0.) { // (the night light a little wider than the moon: crates' shadows sharp at their feet, softer off them)
      let nv = max(dot(n, v), 1e-3);
      let vis = .5 / mix(2. * nl * nv, nl + nv, m.r); // (how much of the surface's own roughness hides the glint)
      o += sunc * sh * nl * tc_soft(p, sl, 40., 0., .01, 4, 6, own) * (alb / 3.1416 + tc_spec(n, sl, v, a2, m.f) * vis);
    }
  }
  return o;
}
fn tc_albedo(r: TH, p: vec3f, C1: vec3f, C2: vec3f, CN: vec3f) -> TM {
  if (r.m < .5) { // polished concrete in big slabs, worn dry in patches; a painted zone round the middle, rubbed through
    let s = fract(p.xz / 4.) * 4.;
    let seam = smoothstep(0., .03, min(min(s.x, 4. - s.x), min(s.y, 4. - s.y)));
    let f = fbm(p.xz * .5);
    let fine = n(p.xz * 9.);
    var c = vec3f(1., 1.03, 1.1) * (.07 + .07 * f) * (.92 + .16 * fine) * (.6 + .4 * seam);
    let zone = 1. - smoothstep(.05, .065, abs(max(abs(p.x), abs(p.z - 3.)) - 3.6));
    let paint = zone * smoothstep(.3, .42, fine * .5 + f * .6);
    c = mix(c, C2 * .3, paint);
    return TM(c, mix(mix(.04, .4, smoothstep(.38, .82, f)), .5, paint), .04);
  }
  if (r.m < 3.5) { // the walls' concrete panels, their feet painted navy and scuffed along its top
    let w = select(select(p.zy, p.xy, abs(r.n.z) > .5), p.xz, abs(r.n.y) > .5);
    let s = fract(w / vec2f(3., 2.)) * vec2f(3., 2.);
    let seam = smoothstep(0., .025, min(min(s.x, 3. - s.x), min(s.y, 2. - s.y)));
    let f = fbm(w * .8 + r.m);
    let foot = smoothstep(1.32, 1.27, p.y + .12 * f) * step(r.m, 2.5);
    let c = mix(vec3f(.1 + .07 * f + .03 * h(floor(w / vec2f(3., 2.)))) * (.55 + .45 * seam), CN * (.8 + .4 * f) * (.7 + .3 * seam), foot);
    return TM(c, mix(.6, .45, foot), .04);
  }
  let q = p - r.c; // the boxes: concrete pillars with signal red feet, navy cover with a pale band, off-white crates;
  let e = fbm(q.xy * 3. + q.zy * 3. + r.m); // their paint chipped off at the edges
  let ed = tc_boxes(i32(r.m + .5) - 4)[1] - abs(q);
  let mid = ed.x + ed.y + ed.z - min(ed.x, min(ed.y, ed.z)) - max(ed.x, max(ed.y, ed.z)); // (to the nearest edge)
  let chip = 1. - smoothstep(.01, .05 + .1 * e, mid);
  var c = C2 * .28;
  var bare = vec3f(.11, .112, .115); // (bare steel: smooth, and a metal's sheen)
  var rf = .35 + .3 * e;
  var rb = .22;
  var fb = .5;
  if (r.m < 7.5) { // (the pillars rough cast concrete, the paint on their feet smoother; chipped to paler concrete)
    let foot = smoothstep(.93, .9, p.y + .06 * e);
    c = mix(vec3f(.14, .135, .13), C1 * .4, foot);
    bare = vec3f(.2, .195, .19);
    rf = mix(.7 + .25 * e, .4 + .2 * e, foot);
    rb = .85;
    fb = .04;
  } else if (r.m < 8.5) {
    c = mix(CN, C2 * .3, smoothstep(.075, .065, abs(q.y - .3)));
  }
  return TM(mix(c * (.8 + .4 * e), bare, chip), mix(rf, rb, chip), mix(.04, fb, chip));
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let K = g.kick;
  let C1 = pow(g.c1.rgb, vec3f(2.2));
  let C2 = pow(g.c2.rgb, vec3f(2.2));
  let CN = pow(g.c0.rgb, vec3f(2.2)) * 6.; // (the page's own deep colour, as paint)
  let p = uv / g.f.x;
  let hq = g.qf > 1.5;
  let ro = vec3f(sin(T * .045) * 1.3, 1.65 + sin(T * .06) * .12, -7.5 + sin(T * .031) * .9);
  let ta = vec3f(sin(T * .045 + .8) * .6, 1.9, 6.);
  let fw = normalize(ta - ro);
  let rt = normalize(cross(vec3f(0., 1., 0.), fw));
  let up = cross(fw, rt);
  let rd = normalize(p.x * rt + p.y * up + 1.45 * fw);
  let ld = normalize(vec3f(.5, -1., .28));
  let sunc = mix(vec3f(.7, .82, 1.), C2, .3) * 2.2;
  let r = tc_trace(ro, rd);
  let pos = ro + rd * r.t;
  let v = -rd;
  let ar = tc_albedo(r, pos, C1, C2, CN);
  var col = tc_light(pos, r.n, v, ar, C1, sunc, ld, K, hq, tc_ao(pos, r.n), i32(r.m + .5) - 4);
  if (r.m > 2.5 && r.m < 3.5) { col = mix(col, sunc * .035, tc_shaft(pos, ld)); } // (the roof window: the night outside)
  let fpx = 1. / (1.45 * g.bres.y * g.f.x); // (one pixel's width a metre away: thin lights never thinner than that)
  if (r.m > .5 && r.m < 1.5) { col += tc_glow(pos.x, pos.y, r.t * fpx * .7, C1, K, t); }
  if (r.m < .5) { // the floor mirrors the hall, blurred by its roughness
    let jit = (vec2f(n(pos.xz * 3.), n(pos.xz * 3. + 9.)) - .5) * ar.r * .06;
    let rn = normalize(vec3f(jit.x, 1., jit.y));
    let rr = reflect(rd, rn);
    let q = tc_trace(pos + rn * .01, rr);
    let qp = pos + rn * .01 + rr * q.t;
    let fr = .04 + .96 * pow(1. - max(dot(rn, v), 0.), 5.);
    var refl = vec3f(0.);
    if (q.m > .5 && q.m < 1.5) { refl = tc_glow(qp.x, qp.y, max(ar.r * q.t * .05, (r.t + q.t) * fpx * .7), C1, K, t); }
    if (hq || q.m > 3.5) { refl += tc_light(qp, q.n, -rr, tc_albedo(q, qp, C1, C2, CN), C1, sunc, ld, K, false, 1., i32(q.m + .5) - 4); }
    if (q.m > 2.5 && q.m < 3.5) { refl = mix(refl, sunc * .035, tc_shaft(qp, ld)); }
    col += refl * mix(fr, 1., .25) * (1. - ar.r * .9);
    let sc = length(pos.xz - vec2f(0., 3.)); // the scan going out across the floor, ticks round it
    let fr2 = r.t * fpx / max(-rd.y, .1); // (a pixel's depth on the floor: the ring widened, not broken, far off)
    let rw = max(.03, fr2 * 1.5);
    let tw = min(fr2 * 11.5 / max(sc, .1), .5);
    let ta = fract(atan2(pos.z - 3., pos.x) / 6.2832 * 72.);
    let tick = mix(smoothstep(.5 - tw, .5 + tw, ta) * smoothstep(1., 1. - tw, ta), .5, tw * 2.);
    for (var i = 0; i < 2; i++) {
      let ph = fract(t * 1.4 + f32(i) * .5);
      let rad = ph * 16.;
      let ring = (exp(-pow((sc - rad) / rw, 2.)) + tick * exp(-pow((sc - rad + .12) / (rw + .01), 2.)) * .5) * .03 / rw;
      col += mix(C2, C1, .5) * ring * (1. - ph) * (1. - ph) * (1.5 + K * 3.);
    }
  }
  // the haze: light from the window shaft and the red strip, gathered along the view
  let far = min(r.t, 40.);
  let steps = select(select(16, 20, g.qf > .5), 28, hq); // (fewer: the haze grainy)
  let dt = far / f32(steps);
  var s = dt * fract(52.9829 * fract(dot(fc, vec2f(.06711056, .00583715)))); // (a still, even dither: no boiling grain)
  let kl = ld.xz / -ld.y; // (where the view is inside the shaft: the window seen along the light, 2.2 by 3 each side)
  let w0 = ro.xz + kl * (ro.y - 7.) + vec2f(2.6, -3.4);
  let iw = 1. / select(rd.xz + kl * rd.y, vec2f(1e-6), abs(rd.xz + kl * rd.y) < vec2f(1e-6));
  let e1 = (-vec2f(2.2, 3.) - w0) * iw;
  let e2 = (vec2f(2.2, 3.) - w0) * iw;
  let sa = max(min(e1.x, e2.x), min(e1.y, e2.y));
  let sb = min(max(e1.x, e2.x), max(e1.y, e2.y));
  var c4 = vec2f(1., 0.); // (where the cover and the high crate shade it)
  var c6 = vec2f(1., 0.);
  if (sb > max(sa, 0.)) { c4 = tc_lit(ro, rd, ld, 4); c6 = tc_lit(ro, rd, ld, 6); }
  let kd = -(.25 * rd.y + .05); // (the air thinner higher up, and the light lost on its way back: one fall along the view)
  var e = .02 * exp(-.25 * ro.y + kd * s);
  let ef = exp(kd * dt);
  let lr0 = ro - vec3f(0., 4.4, 9.8);
  var fs = 0.;
  var fl = 0.;
  var fa = 0.;
  for (var i = 0; i < steps; i++) {
    if (s > sa && s < sb && (s < c4.x || s > c4.y) && (s < c6.x || s > c6.y)) { fs += tc_shaft(ro + rd * s, ld) * e; }
    let lr = lr0 + rd * s;
    fl += e / (dot(lr, lr) + 4.);
    fa += e;
    e *= ef;
    s += dt;
  }
  let fogl = (sunc * (.7 * fs) + C1 * (1.6 * (1. + K) * fl) + vec3f(.003, .006, .012) * fa) * dt;
  col = col * exp(-.02 * far) + fogl;
  col *= .9 * (1. - smoothstep(.55, 1.5, length(p * vec2f(.8, 1.))) * .6) * (1. + g.bass * .3);
  col = col * (2.51 * col + .03) / (col * (2.43 * col + .59) + .14); // (filmic)
  return pow(clamp(col, vec3f(0.), vec3f(1.)), vec3f(1. / 2.2));
}

//# Ops
const VIG = false;
fn op_box(p: vec3f, b: vec3f) -> f32 { let d = abs(p) - b; return length(max(d, vec3f(0.))) + min(max(d.x, max(d.y, d.z)), 0.); }
// the grenades' smoke at p: three, each blooming fast, lingering, then thinning — in turn, round the middle (a puff's
// noise only worked out where it shows: past e^-10 of it there is nothing to see)
fn smoke(p: vec2f, t: f32) -> f32 {
  var d = 0.;
  for (var i = 0; i < 3; i++) {
    let fi = f32(i);
    let cyc = t * .045 + fi / 3.;
    let age = fract(cyc);
    let n0 = floor(cyc);
    let c = vec2f((fi - 1.) * .5 + (h(vec2f(n0, fi)) - .5) * .3, -.17 + h(vec2f(n0, fi + 4.)) * .06);
    let grow = 1. - exp(-age * 14.);
    let fade = smoothstep(1., .62, age) * smoothstep(0., .02, age);
    var q = (p - c) / (.28 * grow + .02) * vec2f(.85, 1.2);
    q.y -= age * .25;
    let qq = dot(q, q);
    if (qq > 20.) { continue; }
    let w = fbm(q * 1.7 + vec2f(t * .35, -t * .5) + fi * 5.3);
    d += exp(-qq * (1.7 - w * 1.2)) * (.55 + w * .8) * fade; // (its edge pushed out and in by the noise: billows)
  }
  return d;
}
// an arch's opening through the wall at x (one every 4.5 m), y: < 0 inside it
fn op_arch(x: f32, y: f32) -> f32 {
  let ax = (fract((x + 2.25) / 4.5) - .5) * 4.5;
  return min(max(abs(ax) - .8, y - 2.), length(vec2f(ax, y - 2.)) - .8);
}
// a palm at b: a leaning trunk and a crown of drooping fronds
fn op_palm(p: vec3f, b: vec3f, ht: f32) -> f32 {
  let q = p - b;
  let lean = q.y * q.y * .02;
  let trunk = length(vec2f(q.x - lean, q.z)) - .22 + q.y * .012;
  var d = max(trunk, max(q.y - ht, -q.y));
  let c = q - vec3f(ht * ht * .02, ht, 0.);
  let a = atan2(c.z, c.x);
  let sa = (fract(a / .6981 + .5) - .5) * .6981; // (nine fronds round it, each a blade drooping to its tip)
  let rr = length(c.xz);
  let f = vec3f(rr * cos(sa), c.y + .12 * rr * rr - .25 * rr, rr * sin(sa));
  let w = .34 * smoothstep(0., .6, f.x) * (1. - smoothstep(1.2, 3., f.x)) + .03;
  d = min(d, max((length(vec2f(f.y * 4., f.z)) - w) * .25, max(f.x - 3., -f.x)) * .7);
  return d;
}
// the site in 3D, its sand left out (a flat plane, met exactly in scene()): x what's there (1 the wall, 2 the steel
// shutters, 3 the town beyond, 4 the crates, 5 palms), its distance (the far town, the palms and the crates only
// measured near them: elsewhere a safe nearest guess)
fn op_map(p: vec3f) -> vec2f {
  let ar = op_arch(p.x, p.y);
  var r = vec2f(min(max(op_box(p - vec3f(0., 1.6, 4.3), vec3f(40., 1.6, .35)), -ar), op_box(p - vec3f(0., 3.25, 4.3), vec3f(40., .09, .45))), 1.);
  let door = max(op_box(p - vec3f(0., 1.5, 4.5), vec3f(.85, 1.5, .06)), ar);
  if (door < r.x) { r = vec2f(door, 2.); }
  if (p.z > 16.) {
    let town = min(min(length(p - vec3f(7., 3.6, 25.)) - 3.3, op_box(p - vec3f(6., 2., 25.), vec3f(6.5, 2.2, 3.))), min(op_box(p - vec3f(-9., 3., 29.), vec3f(5., 3., 3.)), op_box(p - vec3f(-2.5, 5., 27.), vec3f(.55, 5., .55))));
    if (town < r.x) { r = vec2f(town, 3.); }
    let pr = p.x > 4.; // (the nearer of the two palms; the line between them a wall it can't step over)
    let pb = select(vec3f(-4.6, 0., 20.5), vec3f(12.5, 0., 21.), pr);
    let ph = select(7., 6., pr);
    var palm = op_box(p - pb - vec3f(ph * ph * .02, ph * .5 + .15, 0.), vec3f(3.7, ph * .5 + .35, 3.7)); // (the box round it)
    if (palm < .4) { palm = op_palm(p, pb, ph); }
    palm = min(palm, abs(p.x - 4.) + .3);
    if (palm < r.x) { r = vec2f(palm, 5.); }
  } else if (17. - p.z < r.x) { r = vec2f(17. - p.z, 3.); }
  if (p.z < 3.) {
    let cr = min(min(op_box(p - vec3f(3.3, .56, 1.2), vec3f(.55)), op_box(p - vec3f(4.5, .56, 1.6), vec3f(.55))), op_box(p - vec3f(3.9, 1.67, 1.4), vec3f(.55)));
    if (cr < r.x) { r = vec2f(cr - .01, 4.); }
  } else if (p.z - 2.2 < r.x) { r = vec2f(p.z - 2.2, 4.); }
  return r;
}
fn op_nor(p: vec3f) -> vec3f {
  let e = vec2f(.004, -.004);
  return normalize(e.xyy * op_map(p + e.xyy).x + e.yyx * op_map(p + e.yyx).x + e.yxy * op_map(p + e.yxy).x + e.xxx * op_map(p + e.xxx).x);
}
fn op_shadow(p: vec3f, l: vec3f, n: i32) -> f32 { // (soft: how near the way to the sun passes anything)
  var s = 1.;
  var t = .03;
  for (var i = 0; i < n; i++) {
    let q = p + l * t;
    // (the sun is behind the camera: once the way to it is in front of the crates, or above all that's left on that
    // side, nothing more can stand in it)
    if (q.z < .25 || q.y > select(10.9, 3.75, q.z < 15.6)) { break; }
    let d = op_map(q).x;
    s = min(s, 10. * d / t);
    t += clamp(d, .05, 1.5);
    if (s < .01 || t > 30.) { break; }
  }
  return clamp(s, 0., 1.);
}
fn op_sky(rd: vec3f, sun: vec3f) -> vec3f {
  var c = mix(vec3f(.88, .74, .55), vec3f(.04, .15, .44), pow(smoothstep(-.02, .45, rd.y), .55));
  let sd = max(dot(rd, sun), 0.);
  return c + vec3f(1., .85, .6) * (pow(sd, 8.) * .4 + pow(sd, 400.) * 6.);
}
// Ops: a desert compound in the afternoon, in 3D from a slowly drifting camera — a sandstone wall in courses with
// arches through it (each block's worn edges catching the low sun, grime splashed up from the sand, streaks down
// from the cornice), ribbed steel shutters in the middle one, plank crates in front, palms, a town with its windows, a
// dome and a tower in the dusty haze beyond, thin high cloud; hard sunlight with soft-edged shadows, the warm light
// the sand throws back up into the shade, shade in the corners, the sky caught in the steel; smoke grenades blooming
// over it in turn (lit by the sun, a glowing rim where they thin), tracers cutting through on the kick and leaving
// tunnels that close up again. (The sand met exactly, the march only where something stands)
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let K = g.kick;
  let R = g.bres;
  let p = uv / g.f.x;
  let asp = R.x / R.y;
  let px = 1.4 / R.y * g.f.x;
  let ro = vec3f(sin(T * .04) * 1.1, 1.55 + sin(T * .05) * .08, -9. + sin(T * .03) * .5);
  let fw = normalize(vec3f(.4 + sin(T * .04 + .9) * .4, 1.75, 10.) - ro);
  let rt = normalize(cross(vec3f(0., 1., 0.), fw));
  let rd = normalize(p.x * rt + p.y * cross(fw, rt) + 1.5 * fw);
  let sun = normalize(vec3f(-.7, .5, -.5));
  let steps = select(select(48, 72, g.qf > .5), 110, g.qf > 1.5);
  let tg = select(60., -ro.y / rd.y, rd.y < -.0001); // (where the ray meets the sand)
  var tt = max(0., (.6 - ro.z) / rd.z); // (nothing stands nearer than the crates)
  var m = -1.;
  for (var i = 0; i < steps; i++) {
    let q = ro + rd * tt;
    if (tt > tg || tt > 60. || q.z > 33. || q.y > 10.6) { break; } // (the sand, or past the town and the tower's top)
    let r = op_map(q);
    if (r.x < .001 * tt) { m = r.y; break; }
    tt += r.x * .9;
  }
  if (m < -.5 && tg < 60.) { m = 0.; tt = tg; }
  var col = op_sky(rd, sun);
  if (m > -.5) {
    let q = ro + rd * tt;
    var gn = vec3f(0., 1., 0.);
    if (m > .5) { gn = op_nor(q); }
    var nm = gn;
    var alb = vec3f(.66, .5, .34);
    var rough = .9;
    if (m < .5) { // the sand: rippled by the wind, its grains
      let e = .05;
      let h0 = n(q.xz * 1.3);
      let rp = q.xz * mat2x2f(.8, -.6, .6, .8) * 9. + n(q.xz * .9) * 5.;
      let ri = cos(rp.x) * .07 * smoothstep(.3, .7, n(q.xz * .45));
      nm = normalize(vec3f((n((q.xz + vec2f(e, 0.)) * 1.3) - h0) * .4 + ri * .8, 1., (n((q.xz + vec2f(0., e)) * 1.3) - h0) * .4 - ri * .6));
      alb = vec3f(.6, .48, .34) * (.82 + .3 * fbm(q.xz * .7)) * (.92 + .12 * n(q.xz * 14.));
    } else if (m < 1.5) { // sandstone in courses, each block its own shade, worn
      let sx = abs(gn.x) > .5;
      let w = select(vec2f(q.x, q.y), vec2f(q.z, q.y), sx);
      let bk = vec2f(w.x * 2.2 + step(.5, fract(w.y * 2.5)) * .5, w.y * 2.5);
      let bf = fract(bk);
      let jx = min(bf.x, 1. - bf.x) / 2.2;
      let jy = min(bf.y, 1. - bf.y) / 2.5;
      let joint = min(jx, jy);
      let hb = h(floor(bk));
      alb = vec3f(.66, .5, .34) * (.78 + .28 * hb) * (.84 + .24 * fbm(w * vec2f(6., 9.)));
      alb *= .7 + .3 * smoothstep(0., .012, joint);
      // (each block's edges worn round into its joints, some more than others: the low sun draws them softly)
      let bev = (1. - smoothstep(.004, .045, joint)) * smoothstep(.003, .008, joint) * (.2 + .25 * hb);
      let tx = select(vec3f(1., 0., 0.), vec3f(0., 0., 1.), sx);
      nm = normalize(gn + select(tx * sign(bf.x - .5), vec3f(0., sign(bf.y - .5), 0.), jy < jx) * bev);
      let wn = n(w * vec2f(1.5, 3.));
      alb *= mix(.7, 1., smoothstep(-.1, 1.2, q.y + .35 * wn)); // (dust and grime splashed up from the sand)
      alb *= 1. - .2 * smoothstep(.55, .85, n(vec2f(w.x * 5., w.y * .3))) * smoothstep(1.3, 3.1, q.y); // (streaks down from the cornice)
      rough = .85;
    } else if (m < 2.5) { // the steel shutters: ribbed slats, olive paint gone to rust and bare metal, streaks
      let sl = fract(q.y / .11);
      alb = vec3f(.24, .26, .2) * (.85 + .2 * fbm(q.xy * vec2f(2., 12.))) * (.75 + .25 * smoothstep(0., .25, sl) * smoothstep(1., .7, sl));
      let rust = smoothstep(.5, .75, fbm(q.xy * vec2f(1.6, 3.) + 4.) + (1.5 - q.y) * .15);
      alb = mix(alb, vec3f(.36, .17, .07), rust * .8);
      alb = mix(alb, vec3f(.5, .5, .48), smoothstep(.8, .9, fbm(q.xy * 7. + 9.)) * .6);
      alb *= mix(.3, 1., smoothstep(.01, .03, abs(q.x)));
      rough = mix(.35, .85, rust);
      nm = normalize(gn + vec3f(0., -cos(sl * 3.1416) * .6, 0.)); // (each slat bulges: lit along its top, its underside in shade)
    } else if (m < 3.5) { // the town: plastered, its windows dark
      alb = vec3f(.7, .58, .44) * (.85 + .2 * fbm(q.xy * .5));
      let wq = select(q.xy, q.zy, abs(gn.x) > .5) / vec2f(2.3, 2.5);
      let wf = abs(fract(wq) - vec2f(.5, .52));
      alb *= 1. - .72 * step(wf.x, .13) * step(wf.y, .2) * step(.4, h(floor(wq) + floor(q.z * .1))) * step(.97, max(abs(gn.x), abs(gn.z))) * step(1.2, q.y);
    } else if (m < 4.5) { // crates: planks round a frame, a cross brace, their edges worn pale
      let c = select(select(vec3f(3.9, 1.67, 1.4), vec3f(4.5, .56, 1.6), q.y < 1.12 && q.x > 3.9), vec3f(3.3, .56, 1.2), q.y < 1.12 && q.x <= 3.9);
      let lq = q - c;
      let f2 = select(select(lq.xy, lq.zy, abs(gn.x) > .5), lq.xz, abs(gn.y) > .5);
      let fr = min(.55 - abs(f2.x), .55 - abs(f2.y));
      let br = min(abs(f2.x - f2.y), abs(f2.x + f2.y)) * .7071;
      alb = vec3f(.5, .35, .2) * (.8 + .25 * h(vec2f(floor(f2.y / .18), c.x))) * (.85 + .2 * n(f2 * vec2f(6., 40.)));
      alb *= mix(.55, 1., smoothstep(0., .02, fr - .09)) * mix(.6, 1., smoothstep(0., .02, br - .05) + step(fr, .09));
      alb *= 1. + .3 * (1. - smoothstep(0., .025, fr)) * n(f2 * 30.);
      rough = .8;
    } else { // palms: ringed bark below, fronds above
      alb = select(vec3f(.36, .27, .17) * (.75 + .3 * smoothstep(.3, .5, abs(fract(q.y * 3.) - .5))), vec3f(.18, .26, .1) * (.8 + .3 * n(q.xz * 5.)), q.y > 5.4);
    }
    let nl = max(dot(nm, sun), 0.);
    var sh = 0.;
    if (dot(gn, sun) > 0.) { sh = op_shadow(q + gn * .02, sun, select(select(10, 16, g.qf > .5), 32, g.qf > 1.5)); }
    var ao = 1.; // (shade in the corners: from Balanced up)
    for (var k = 1; k < select(select(1, 3, g.qf > .5), 5, g.qf > 1.5); k++) { let s = f32(k) * .15; let a = q + gn * s; ao -= (s - min(op_map(a).x, a.y)) * .5 / f32(k); }
    ao = clamp(ao, 0., 1.);
    let hh = normalize(sun - rd);
    let fre = pow(1. - max(dot(nm, -rd), 0.), 5.);
    let spec = pow(max(dot(nm, hh), 0.), mix(60., 8., rough)) * (1. - rough) * (.5 + fre);
    // (sunlight; the sky's blue from above; the sunlit sand's warm light thrown back up into the shade)
    let bounce = vec3f(.34, .24, .14) * clamp(.5 - .5 * nm.y, 0., 1.) * (.5 + .5 * exp(-q.y * .4));
    col = alb * (vec3f(1., .86, .64) * 3.4 * nl * sh + vec3f(.3, .42, .62) * .34 * (nm.y * .4 + .6) * ao + bounce * ao) + vec3f(1., .9, .7) * spec * sh;
    if (m > 1.5 && m < 2.5) { col += op_sky(reflect(rd, nm), sun) * (.04 + .96 * fre) * (1. - rough) * .35 * ao; } // (the sky in the steel)
    // (the dusty air: thicker low down, so the far town is paler at its foot than at its top)
    let ky = rd.y * .12;
    let fd = .011 * exp(-ro.y * .12) * select(tt, (1. - exp(-tt * ky)) / ky, abs(ky) > .0001);
    col = mix(col, op_sky(normalize(rd + vec3f(0., .05, 0.)), sun) * .9, 1. - exp(-fd));
  } else {
    tt = 60.;
    // (thin high cloud, drifting)
    let cp = rd.xz / (rd.y + .1) + vec2f(T * .01, T * .003);
    let cl = smoothstep(.5, .85, fbm(cp * vec2f(.5, 1.8) + 3.));
    col = mix(col, vec3f(.98, .93, .86), cl * .45 * smoothstep(.02, .25, rd.y));
  }
  col *= .5 * (1. + K * .25); // (the scene's light to the smoke's; the kick's flash on it)
  let zf = smoothstep(1.2, 2.8, ro.z + rd.z * tt); // (the smoke stands behind the crates, before the wall)
  var d = 0.;
  var dl = 0.;
  if (zf > 0.) {
    d = smoke(p, T * .5) * zf;
    dl = smoke(p + vec2f(.035, .02), T * .5) * zf; // (toward the sun)
  }
  var tracer = 0.;
  let slot = floor(T * .7);
  let age = fract(T * .7);
  for (var i = 0; i < 2; i++) {
    let fi = f32(i);
    let yb = -.3 + h(vec2f(slot, fi)) * .3;
    let tilt = (h(vec2f(slot, fi + 3.)) - .5) * .25;
    let dy = abs(p.y - yb - p.x * tilt);
    let xh = -asp * .6 + age * 9. * asp;
    let behind = step(p.x, xh);
    let tun = 1. - (1. - smoothstep(0., .014 * pow(1. - clamp(age * 1.6, 0., 1.), 2.) + .0005, dy)) * behind * .8; // (a tunnel, closing up)
    d *= tun;
    dl *= tun;
    tracer += (1. - smoothstep(0., px * 1.5 + .0015, dy)) * smoothstep(xh - .45, xh, p.x) * behind * step(age, .3) * (.6 + K);
  }
  if (d > .04) { // (where there's smoke to see)
    let dens = clamp(d, 0., 1.8);
    var dx = (dl - d) * .6; // (lower qualities: one sample fewer)
    if (g.qf > 1.5) { dx = smoke(p + vec2f(.012, 0.), T * .5) * zf - d; }
    let snm = normalize(vec3f(-dx * 14., -(dl - d) * 6., 1.));
    let sl = clamp(dot(snm, normalize(vec3f(-.6, .45, .5))), 0., 1.);
    let rim = clamp((d - dl) * 3. + .4, 0., 1.) * (1. - smoothstep(.4, 1.2, dens));
    let sm = (mix(vec3f(.3, .33, .38), vec3f(.55, .55, .56), smoothstep(.15, 1.4, dens)) * (.6 + .55 * sl) + vec3f(1., .85, .65) * rim * .3) * .6;
    col = mix(col, sm, smoothstep(.04, .75, dens) * .88);
  }
  col += vec3f(1., .85, .55) * tracer;
  col *= .95 * (1. - smoothstep(.55, 1.4, length(p * vec2f(.8, 1.))) * .5) * (1. + g.bass * .35); // (a little dimmed: the lyrics read over it)
  col = col * (2.51 * col + .03) / (col * (2.43 * col + .59) + .14); // (filmic)
  return pow(clamp(col, vec3f(0.), vec3f(1.)), vec3f(1. / 2.2));
}

//# Redline
const VIG = false;
// A row of lights X metres to the side and hl high, seen from a car 1.2 m up looking down the road: on the screen, a ray
// out of the vanishing point (0, hz). x: the pixel's distance across it; y: how far off (metres) that point of it is.
fn ray(p: vec2f, X: f32, hl: f32, hz: f32) -> vec2f {
  let w = vec2f(X, hl - 1.2);
  let d = normalize(w);
  let q = p - vec2f(0., hz);
  let along = dot(q, d);
  return vec2f(abs(q.x * d.y - q.y * d.x), select(1e4, .9 * length(w) / along, along > 0.));
}
// its light in a long exposure: a hot core and a glow (nearer, wider; wd: how much wider — a reflection's blur), the
// streams of cars in it thinning and bunching as they drift along (v: which way, how fast)
fn trail(p: vec2f, X: f32, hl: f32, hz: f32, px: f32, s: f32, v: f32, wd: f32) -> f32 {
  let r = ray(p, X, hl, hz);
  let th = .055 / r.y * wd;
  let lit = .3 + .7 * smoothstep(.2, .75, n(vec2f(r.y * .04 - s * v, X * 1.7)));
  return (smoothstep(th + px, th * .2, r.x) * 1.5 + exp(-r.x / (th * 5. + .0015)) * .4) * lit * smoothstep(700., 25., r.y);
}
// a lamp-post row's lamps (every 36 m, coming at us as we drive), each a bright head with a glow round it
fn lamps(p: vec2f, X: f32, hz: f32, px: f32, s: f32, wd: f32) -> f32 {
  let r = ray(p, X, 9., hz);
  let th = .09 / r.y * wd;
  let dz = fmod(r.y + s * 10., 36.);
  let along = min(dz, 36. - dz);
  return exp(-along * along * .05) * (smoothstep(th + px, th * .3, r.x) * 2. + exp(-r.x / (th * 6. + .002)) * .7) * smoothstep(500., 15., r.y)
       + exp(-r.x / (th * 1.5 + .0008)) * .12 * smoothstep(400., 10., r.y); // (and the streak they leave in the exposure)
}
// Redline: a motorway at night in a long exposure — red tail-lights streaming away on the right, white headlights
// rushing in on the left, sodium lamps streaking overhead, lane lines flying under, a city glowing on the horizon, the
// wet road mirroring it all; a punch in on every kick; rain on Ultra and Extreme. (The 3D race, once it's drawn, takes
// its place: themes.rs's race_ready.)
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let T = g.time;
  let K = g.kick;
  let R = g.bres;
  let QF = g.qf;
  let p = uv / g.f.x * (1. - K * .035);
  let asp = R.x / R.y;
  let px = 1.4 / R.y * g.f.x;
  let hz = .05;
  let s = T * 1.8;
  var col = mix(vec3f(.09, .045, .1), vec3f(.01, .014, .036), smoothstep(hz, .55, p.y));
  col += vec3f(1., .45, .2) * exp(-abs(p.y - hz) * 14.) * .2 + vec3f(.45, .25, .85) * exp(-abs(p.y - hz) * 4.) * .09;
  var pd = 0.; // (puddles on the road: sharper, brighter mirrors)
  if (p.y > hz) { // the city: a far row of towers in the haze, then the near ones against the glow, their windows lit,
    // a red light blinking on the tallest
    let fx = floor(p.x * 46. + 13.);
    let fw = vec2f(fract(p.x * 46. + 13.) * 3., (p.y - hz) * 330.);
    let fl = step(.72, h(floor(fw) + fx * 7.)) * step(.35, fract(fw.x)) * step(.35, fract(fw.y));
    col = mix(col, vec3f(.075, .035, .07) + vec3f(1., .62, .36) * fl * .22, step(p.y - hz, h(vec2f(fx, 5.)) * .075 + .012) * .9);
    let cx = p.x * 22. + 50.;
    let id = floor(cx);
    let tall = step(.85, h(vec2f(id, 2.)));
    let bh = h(vec2f(id, 1.)) * .05 + tall * .06 + .008;
    let wc = vec2f(fract(cx) * 4., (p.y - hz) * 260.);
    let win = step(.64, h(floor(wc) + id)) * step(.3, fract(wc.x)) * step(fract(wc.x), .7) * step(.3, fract(wc.y)) * step(fract(wc.y), .7);
    col = mix(col, vec3f(.014, .014, .024) + mix(vec3f(1., .72, .38), vec3f(.55, .78, 1.), step(.5, h(floor(wc) + 3.))) * win * (.38 + .25 * g.mid * step(.6, h(floor(wc) + 9.))), step(p.y - hz, bh) * .95);
    col += vec3f(1., .12, .1) * exp(-length(p - vec2f((id + .5 - 50.) / 22., hz + bh + .004)) * 700.) * tall * (.55 + .45 * sin(T * 3. + id));
  } else { // the road: wet asphalt, the lane lines rushing under
    let z = 1.08 / (hz - p.y);
    let xw = p.x * z / .9;
    let wz = z + s * 10.;
    col = vec3f(.02, .022, .028) * (.75 + .5 * n(vec2f(xw * 4., wz * 2.)));
    pd = smoothstep(.45, .65, n(vec2f(xw * .45, wz * .09))) * smoothstep(80., 20., z); // (gone before the far rows can't hold its grain)
    let rp = hz - p.y; // (the city's glow and the sky mirrored in it, brightest in the puddles)
    col += (vec3f(1., .45, .2) * exp(-rp * 14.) * .2 + vec3f(.45, .25, .85) * exp(-rp * 4.) * .09) * (.35 + 1.4 * pd) * (1. + g.bass * .4);
    col *= 1. - pd * .45; // (and the puddles darker, glassy, between)
    for (var i = 0; i < 4; i++) {
      var X = 8.8;
      if (i == 0) { X = -2.3; } else if (i == 1) { X = 1.4; } else if (i == 2) { X = 5.1; }
      let solid = select(step(fract(wz / 12.), .45), 1., i == 0 || i == 3);
      col += vec3f(.8, .8, .74) * smoothstep(.1 + px * z, .06, abs(xw - X)) * solid * smoothstep(220., 8., z) * .32;
    }
  }
  var L = vec3f(0.);
  let road = step(p.y, hz) * step(1.5, QF); // (the reflections: from High up)
  for (var i = 0; i < 2; i++) {
    let fi = f32(i);
    let X = 3.25 + fi * 3.7;
    let Y = -4.6 - fi * 3.7;
    // our way: tail-lights streaming away, two a car; the other way: headlights rushing at us
    L += vec3f(1., .06, .09) * (trail(p, X - .75, .8, hz, px, s, .5 + fi * .2, 1.) + trail(p, X + .75, .8, hz, px, s, .5 + fi * .2, 1.));
    L += vec3f(1., .9, .72) * (trail(p, Y - .75, .7, hz, px, s, -2.5 - fi, 1.) + trail(p, Y + .75, .7, hz, px, s, -2.5 - fi, 1.)) * .85;
    if (road > .5) { // their reflections in the wet road: lower, wider, softer
      L += vec3f(1., .08, .1) * trail(p, X, -.8, hz, px * 3., s, .5 + fi * .2, 4. - pd * 2.5) * (.22 + pd * 1.1);
      L += vec3f(1., .9, .72) * trail(p, Y, -.7, hz, px * 3., s, -2.5 - fi, 4. - pd * 2.5) * (.2 + pd * 1.);
    }
  }
  let sodium = vec3f(1., .58, .18);
  L += sodium * (lamps(p, 10.5, hz, px, s, 1.) + lamps(p, -11.5, hz, px, s, 1.));
  if (road > .5) { // (mirrored in the road)
    let m = vec2f(p.x, 2. * hz - p.y);
    L += sodium * (lamps(m, 10.5, hz, px * 3., s, 3. - pd * 2.) + lamps(m, -11.5, hz, px * 3., s, 3. - pd * 2.)) * (.18 + pd * .9);
  }
  col += L * g.f.w;
  if (QF > 2.5) { // rain, lit by it all
    let rq = vec2f(p.x * 36. + p.y * 7., p.y * 5. + T * 10.);
    let rid = floor(rq);
    col += (vec3f(.55, .62, .75) + L * .4) * step(.9, h(rid)) * smoothstep(.06, 0., abs(fract(rq.x) - .5 - (h(rid + 1.) - .5) * .5)) * smoothstep(0., .4, fract(rq.y)) * smoothstep(1., .55, fract(rq.y)) * .16;
  }
  col = 1. - exp(-col * 1.35); // (the brightest lights roll off, never clip)
  col *= (1. - smoothstep(.5, 1.35, length(p * vec2f(.75, 1.))) * .6) * (1. + g.bass * .3);
  return col;
}

//# 900
const VIG = false;
fn t900_hill(x: f32, b: f32, a: vec3f, k: vec3f, o: vec3f) -> vec2f {
  return vec2f(b + dot(a, sin(x * k + o)), dot(a * k, cos(x * k + o)));
}
fn t900_fbm(p0: vec2f) -> f32 {
  var v = 0.;
  var a = .3;
  var p = p0;
  let m = mat2x2f(1.6, 1.2, -1.2, 1.6);
  for (var i = 1; i < 6; i++) {
    if (f32(i) >= g.oct) { break; }
    p = m * p;
    v += a * gnoise(p).x;
    a *= .5;
  }
  return v;
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let R = g.bres;
  let asp = R.x / R.y;
  let y = uv.y;
  let hx = uv.x / asp;
  let aa = 1.5 / R.y * g.f.x;
  let T = g.time;
  let sun = vec3f(1., .9, .74);
  let sp = vec2f(asp * .3, .28);
  let sd = length(uv - sp);
  let haze = mix(C2, vec3f(1.), .45);
  let glow = sun * (exp(-sd * 2.6) * .42 + exp(-sd * 9.) * .75 + exp(-sd * 28.) * .5) * (1. + g.kick * .3);
  let wind = .55 + .2 * sin(T * .37) + g.bass * .9;
  let fh = t900_hill(hx, -.015, vec3f(.045, .022, .007), vec3f(3.1, 7.3, 17.), vec3f(1.3, .4, 2.));
  var mh = t900_hill(hx, -.11, vec3f(.07, .022, .008), vec3f(2.3, 9.1, 23.), vec3f(4.1, .7 + t * .3, 1.));
  let cop = n(vec2f(uv.x * 14.6, 5.));
  let tq = fract(uv.x * 75.) * 2. - 1.;
  mh.x += smoothstep(.5, .66, cop) * (.005 + .004 * hl(vec2f(floor(uv.x * 75.), 3.))) * sqrt(max(1. - tq * tq, 0.)) + smoothstep(.5, .7, cop) * .006;
  var nh = t900_hill(hx, -.215 + g.bass * .012, vec3f(.09, .02, .006), vec3f(1.7, 6.2, 15.), vec3f(.6, -t * .2, 3.));
  if (abs(y - nh.x) < .01) { nh.x += (n(vec2f(uv.x * 900., 1.)) - .5) * .007; }
  let an = smoothstep(nh.x + aa, nh.x - aa, y);
  let am = smoothstep(mh.x + aa, mh.x - aa, y);
  let af = smoothstep(fh.x + aa, fh.x - aa, y);
  let shade = smoothstep(.5, .75, n(vec2f(uv.x * 2.2 - t * 2.4, y * 9.))) * .32;
  var col = vec3f(0.);
  var clo = 1.;
  if (an < 1. && am < 1. && af < 1.) {
    let up = max(y + .02, 0.);
    col = mix(haze, C2 * .95, 1. - exp(-up * 5.)) + glow;
    let z = .42 / (up + .06);
    let cp = vec2f(uv.x * z * .9 - t * .55, z * .75 + 3.1);
    let zs = .42 / (sp.y + .08);
    let ds = normalize(vec2f(sp.x * zs * .9 - t * .55, zs * .75 + 3.1) - cp + vec2f(1e-4));
    let o1 = gnoise(cp).x;
    let d = .5 + .55 * o1 + t900_fbm(cp);
    let c = smoothstep(.56, .8, d) * smoothstep(0., .12, up);
    let lit = clamp(.62 + (o1 - gnoise(cp + ds * .45).x) * 2.4 + (d - .62) * .4, 0., 1.);
    let cc = mix(mix(C2, vec3f(.86), .6) * .82, vec3f(1., .98, .95) * 1.3, lit) + sun * exp(-sd * 6.) * (1. - c) * 1.5;
    col = mix(col, cc, c * .92);
    clo = c;
  }
  if (an < 1. && am < 1. && af > 0.) {
    let l = clamp(.6 - fh.y * .9, .2, 1.);
    let fcol = mix(mix(C1, C2, .4) * (.45 + .3 * l + .12 * n(vec2f(uv.x * 34., y * 90.))) * (1. - shade * .5), haze, .62) + glow * .7;
    col = mix(col, mix(fcol, haze * 1.05, smoothstep(fh.x - .05, fh.x, y) * .25), af);
  }
  if (an < 1. && am > 0.) {
    let l = clamp(.55 - mh.y * .8, .15, 1.);
    let tex = n(vec2f(uv.x * 19., y * 70.)) * .6 + n(vec2f(uv.x * 67., y * 200.)) * .4;
    let trees = max(smoothstep(.62, .7, tex) * smoothstep(mh.x - .07, mh.x - .015, y), smoothstep(.5, .62, cop) * smoothstep(mh.x - .04, mh.x - .005, y));
    let mcol = C1 * (.5 + .35 * l) * (.82 + .25 * tex) * mix(vec3f(1.), vec3f(.32, .42, .48), trees) * (1. - shade);
    col = mix(col, mix(mcol, haze, .34) + glow * .45, am);
  }
  if (an > 0.) {
    let s = max(nh.x - y, 0.);
    let zf = 1. / (s * 7. + .12);
    let gx = uv.x * zf;
    let wv = smoothstep(-.6, 1., sin(gx * 1.3 + zf * 1.9 - T * 1.4 + n(vec2f(gx * .5 - T * .2, zf * .6)) * 4.));
    let lit = clamp(.55 - nh.y * .6, .2, 1.);
    var gcol = C1 * (.32 + .2 * n(vec2f(gx * 70., zf * 9.)) + .16 * lit) * (1. + wv * .32 * wind) + sun * C1 * wv * .1 * wind;
    gcol = gcol * (1. - shade) * (1. - .35 * smoothstep(.1, .4, s));
    gcol = mix(gcol, haze * .9, exp(-s * 18.) * .45) + glow * .35 * exp(-s * 6.);
    var acc = vec3f(0.);
    var cov = 0.;
    for (var i = 15; i >= 0; i--) {
      let fi = f32(i) / 15.;
      let dep = .024 + .36 * fi * sqrt(sqrt(fi));
      let H = .02 + .115 * fi * fi;
      let r0 = y - (nh.x - dep);
      if (r0 < -.2 * H) { break; }
      if (r0 > H * 1.2) { continue; }
      let sn = clamp(r0 / H, 0., 1.);
      let bend = (sin(uv.x * 1.4 + T * 1.3 + f32(i) * .9) * .6 + sin(uv.x * 4.3 - T * 2.1) * .25 + wv * .5) * wind;
      let w = H * .1;
      let xu = uv.x - bend * H * .22 * sn * sn + f32(i) * .37 * w;
      let ci = floor(xu / w);
      let rn = hl(vec2f(ci, f32(i) * 17.));
      let r = r0 + (fract(rn * 5.3) - .5) * .4 * H;
      let hh = H * (.5 + .5 * rn);
      if (r < 0. || r > hh) { continue; }
      let k = r / hh;
      let hw = w * .5 * (1. - k * k * .9);
      let dx = xu - (ci + .5 + (fract(rn * 13.7) - .5) * .5) * w;
      let a = smoothstep(hw + aa, hw - aa * .5, abs(dx)) * (1. - cov);
      if (a <= 0.) { continue; }
      let tone = mix(C1, C1 * vec3f(1.25, 1.1, .55) + vec3f(.06, .05, 0.), step(.82, fract(rn * 7.1)) * .7);
      let edge = smoothstep(-hw, hw * .2, -dx) * .35;
      var bc = tone * (.26 + .5 * k + edge * k) * (.9 + .2 * fract(rn * 3.3)) * (1. - shade * .6);
      bc += (sun * .5 + C1 * .6) * k * k * k * (.35 + exp(-abs(uv.x - sp.x) * 2.) * .5) * (.6 + wv * .4);
      acc += mix(bc, gcol, (1. - fi) * .3) * a;
      cov += a;
      if (cov > .985) { break; }
    }
    col = mix(col, acc + gcol * (1. - cov), an);
  }
  col = 1. - exp(-col * 1.5);
  col *= 1. - smoothstep(.15, .7, 1. - abs(y + .02) / .32) * .2;
  col *= .74 + .1 * g.bass;
  col *= smoothstep(1.35, .1, length(uv * vec2f(.8, 1.))) * .85 + .15;
  let disc = smoothstep(.019, .015, sd) * (1. - clo * .85) * (1. - an) * (1. - am) * (1. - af);
  return mix(col, vec3f(1., .98, .93), disc) + sun * (exp(-sd * 40.) * .55 + exp(-sd * 9.) * .2) * (1. - clo * .7) * (1. - af);
}
