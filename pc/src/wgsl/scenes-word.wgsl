// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Two pictures brought to life (added after scenes.wgsl's: gfx.rs): Soul with your word, Afterglow its light alone. Soul's
// word is in the picture ta (word.rs: red the word drawn crisp, green its near glow, blue its wide one, alpha the light
// pouring from its letters), drawn at the window's pixels; where its ink is goes in the colours' fourth numbers (c0.w left,
// c1.w right, c2.w baseline, ink.w top), in the picture's own measure: height 1 from its middle, y up, the picture
// covering the window. Every colour is the mood's (c0 its ground, c1 its main light, c2 its second colour, ink its
// brightest): in its own mood each is its picture, in any other the same light in that mood's colours. Their own breath
// with the bass and the kick (VIG false); with less motion the clock itself goes nearly still (screen.rs).

//# GoFlow
// GoFlow (Soul until 20 Dec): the ground near black, clean and smooth (no grain); your word white-hot a little above the middle with a soft bloom, nothing
// behind it but the dark and its glow; from inside every letter, its lower strokes, bottoms and bowls, light pours out
// of its foot, down and fanning out to the bottom edge like a long exposure — ink and the second colour at the letters,
// then strands of the main light, of the two mixed and of the second colour, the main light darker between. Moving:
// light runs down the strands in pulses, they sway like silk and the fan breathes, the word's bloom breathes; the beat
// swells it all and brightens the core.
const VIG = false;
// (the picture's point under this pixel, the window covered by a picture `asp` wide; and where a point of it is in ta)
fn wq(fc: vec2f, asp: f32) -> vec2f {
  let R = g.bres;
  return (fc - .5 * R) / R.y / max(1., R.x / R.y / asp);
}
fn wt(q: vec2f, asp: f32) -> vec2f {
  let a = g.bres.x / g.bres.y;
  let hp = max(1., a / asp);
  return vec2f(q.x * hp / a + .5, .5 - q.y * hp);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let ASP = 1080. / 810.;
  let q = wq(fc, ASP);
  let C0 = g.c0.rgb;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let INK = g.ink.rgb;
  let L = g.c0.w;
  let Rr = g.c1.w;
  let B = g.c2.w;
  let cx = .5 * (L + Rr);
  let beat = g.bass * .35 + g.kick * .3;
  let wk = 1. + beat + .3 * sin(t * 31.); // (the bloom breathing)
  // the dark, a breath of the main light round the light, drifting; a warm haze of the second colour to its right
  var col = C0 * .92;
  let hz = q - vec2f(cx + .07 * sin(t * 11.), B - .23 + .05 * sin(t * 9. + 1.6));
  col += C1 * .13 * exp(-dot(hz * vec2f(1.15, 1.), hz * vec2f(1.15, 1.)) * 4.5) * (1. + g.bass * .3 + .25 * sin(t * 17.));
  let wz = q - vec2f(cx + .2 + .08 * sin(t * 7.), B - .14 + .04 * sin(t * 12.));
  col += C2 * .09 * exp(-dot(wz, wz) * 18.) * (1. + .5 * sin(t * 13.));
  // the light pouring from the letters: ta's alpha, the word's ink summed down each column from inside its letters and
  // softer the further it has poured; here fanned out, swaying, light running down it. At the letters themselves (d below
  // nothing) the window's own pixels, so each stream starts inside its letter's strokes
  let d = B - q.y;
  if (q.y < g.ink.w) {
    let e = max(d, 0.);
    // (the picture's fan for its word; a longer word's fans less, a short one's more: the light ends about as wide)
    let fk = clamp(.067 / max((Rr - L) * .5, .005), .25, 2.);
    // (the fan breathing, wider and narrower — a wave of it running down —, and with the bass; at rest the picture's)
    let fan = 1. + 40. * pow(e, 2.6) * fk * (1. + .16 * sin(t * 14. - (e - .5) * 3.) + g.bass * .14);
    // (the strands swaying like silk in a slow wind: a wave running down them, each strand a little its own, so they
    // cross; never folding back on itself; at rest where the picture has them)
    let u = (q.x - cx) / fan;
    let ph = vec2f(u * 40. - e * 7., 1.3 - e * 4. - u * 25.);
    let sw = ((sin(t * 24. + ph.x) - sin(ph.x)) * .65 + (sin(t * 15. + ph.y) - sin(ph.y)) * .35) * .08 * e * smoothstep(0., .12, e);
    let x0 = cx + (q.x - cx - sw) / fan;
    let a = textureSampleLevel(ta, smp, wt(vec2f(x0, q.y), ASP), 0.).a;
    // (each strand its own colour, kept all the way down — the main light, the two mixed, the second colour —, the
    // colours sliding out and back across the strands; light running down them in pulses)
    let ax = abs(x0 - cx) * fk; // (a short word's strands as many colours as the picture's)
    let hn = .5 - .5 * cos(ax * 67. + 1.2 * sin(t * 10.) + (n(vec2f(x0 * 25., 7.)) - .5) * 3. * smoothstep(.07, .12, ax));
    let flow = n(vec2f(x0 * 45., d * 4. - t * 30.)) * .7 + n(vec2f(x0 * 90. + 9., d * 7. - t * 46.)) * .3;
    let pulse = .58 + .78 * smoothstep(.3, .8, flow) + beat * .4 + g.kick * .15; // (long packets of light running down; the kick brightens them)
    let s = smoothstep(.04, .75 - g.bass * .2, a) * (.85 + .3 * flow); // (the bass swells the strands)
    var hue = mix(C1 * .78, mix(C1, C2, .3), smoothstep(.15, .5, hn));
    hue = mix(hue, C2 * .86, smoothstep(.62, .92, hn));
    let deep = smoothstep(.2, .55, e);
    hue = mix(hue, C1 * .8, deep * .5);
    // (at the letters ink, then the two mixed, then its colour)
    let nr = smoothstep(.15, .0, d);
    hue = mix(hue, mix(mix(C1, C2, .6), INK, smoothstep(.05, .0, d)), nr);
    // (the main light between the strands, as wide as they fan: none at the letters, growing as the light pours)
    let span = (Rr - L) * .5 * fan + .02 + .05 * e;
    let inside = exp(-pow(abs(q.x - cx - sw) / span, 2.4)) * smoothstep(.0, .3, d);
    let wash = C1 * .68 * inside * mix(.45, 1., smoothstep(.0, .25, d));
    col = mix(col, wash + col * (1. - inside), inside);
    col = mix(col, hue * pulse, clamp(s * (1. - .25 * deep), 0., 1.));
  }
  // the word, white-hot, its bloom breathing (and with the beat)
  let w = textureSampleLevel(ta, smp, wt(q, ASP), 0.);
  col += mix(INK, C1, .1) * w.g * .55 * wk + C1 * .85 * w.b * .5 * wk;
  col = mix(col, mix(INK, vec3f(1.), .6), w.r);
  return max(col, vec3f(0.));
}

//# Afterglow
// Afterglow (Nobody until 19 Dec): the ground, black at the top left, into a big smooth glow of the second colour from the lower right, clean
// (no grain) — the picture's light alone, no word. Moving, on a quicker clock of its own (alive within a second or two,
// paused too): the glow rolls round and swells, its body flows as smoke does, a soft ripple of light runs out of it; the
// bass swells it, the kick lifts it.
const VIG = false;
// (the picture's point under this pixel, the window covered by a picture `asp` wide)
fn wq(fc: vec2f, asp: f32) -> vec2f {
  let R = g.bres;
  return (fc - .5 * R) / R.y / max(1., R.x / R.y / asp);
}
// (the glow: two soft bodies of light fitted to the picture — its middle, its reach along and across, turned, how bright,
// how soft its edge)
fn nb(q: vec2f, c: vec2f, s: vec2f, a: f32, k: f32, p: f32) -> f32 {
  let o = q - c;
  let u = vec2f(o.x * cos(a) + o.y * sin(a), -o.x * sin(a) + o.y * cos(a)) / s;
  return k * exp(-pow(dot(u, u) + 1e-6, p * .5));
}
fn scene(uv: vec2f, t0: f32, fc: vec2f) -> vec3f {
  let ASP = 736. / 414.;
  let q = wq(fc, ASP);
  let t = t0 * 2.2; // (its own pace: the slow clock's moves are too slow to see in a smooth glow)
  let C0 = g.c0.rgb;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let beat = g.bass * .3 + g.kick * .2;
  let br = 1. + .2 * sin(t * 23.) + beat;
  // (the glow's body flowing as smoke does: its shape carried on slow noise — none at rest, where it's the picture's)
  let wp = vec2f(fbm(q * 1.4 + vec2f(t * 7., -t * 5.)) - fbm(q * 1.4), fbm(q * 1.4 + vec2f(5.2 - t * 6., 1.7 + t * 8.)) - fbm(q * 1.4 + vec2f(5.2, 1.7)));
  let qw = q + wp * .2;
  let lift = vec2f(0., g.kick * .06 + g.bass * .03); // (the kick lifts the glow)
  let c1p = vec2f(.5172, -.5208) + vec2f(sin(t * 13.) * .1, (cos(t * 10.) - 1.) * .05) + lift;
  let c2p = vec2f(-.1876, -.6331) + vec2f(.08 + sin(t * 9.) * .1, sin(t * 15.) * .08) + lift * .6;
  var b = nb(qw, c1p, vec2f(.6403, .3731) * (1. + .14 * sin(t * 17.) + g.bass * .16), -.8265 + .25 * sin(t * 8.), .7739, 2.5077) * br + nb(qw, c2p, vec2f(.3722, .6144) * (1. + .15 * sin(t * 12. + 2.) + g.bass * .1), .0848 + .3 * sin(t * 11.), .3072, 2.6744) * (1. + .3 * sin(t * 19. + 1.));
  // (a soft ripple of light running out of the glow)
  let rr = length((qw - c1p) * vec2f(.8, 1.2));
  b = pow(b * (1. + .1 * sin(rr * 9. - t * 45.) * smoothstep(1.2, .2, rr) * min(t * 50., 1.)), 1.4); // (its falloff the picture's; none at rest)
  // (with the beat, the glow's heart a little of the main light)
  return C0 + b * mix(C2 * 1.2, mix(C2, C1, .45) * 1.3, smoothstep(.55, 1.1, b) * beat);
}

//# Soul Lyrics
// Soul with the song's words in its word's place (Settings › Lyrics animation's Soul: lyrics/anim/soul.rs draws them):
// its dark, and from inside the letters of the row being sung its light, strand by strand, down and fanning out to the
// window's foot, and its glow round them. It runs down from the whole row as it's reached (a breath from where it's read
// from to its end, never word by word), the light of the words sung settling back behind the one being sung, and lets go
// of it as the row ends, falling away while the next one's comes. ta's first row has each row of words' numbers, the rows
// under it what its letters' feet pour, softer row by row, the next when each column's word is sung (TILL), and under
// those its letters softened, near and wide. c0.w the song's time, c1.w the rows lit now (the first one times 16, and how
// many; its fraction how settled the light is, paused: none), c2.w and ink.w where the haze round them is and how much.
const VIG = false;
const ASP = 1080. / 810.;
const LV = 12.; // (how many rows, and how deep the last one is, in the picture's heights: soul.rs)
const DEEP = .6;
const DOTS = 11;
const GLOW = 15.;
const LIGHTS = .3; // (how long a line's light takes to run from where it's read from to its end)
const TILL = 13; // (the row with when each column's word is sung: soul.rs)
fn raw(k: i32, j: i32) -> vec4f { return round(textureLoad(ta, vec2i(k * DOTS + j, 0), 0) * 255.); }
fn two(k: i32, j: i32) -> vec2f {
  let a = raw(k, j);
  return vec2f(a.x * 256. + a.y, a.z * 256. + a.w);
}
// (a place in the window, 0 to 1 across it and down it, in Soul's own measure: height 1 from its middle, y up)
fn px(v: f32) -> f32 { return (v / 65535. * 2. - 1.) * g.bres.x / g.bres.y / max(1., g.bres.x / g.bres.y / ASP); }
fn py(v: f32) -> f32 { return (1. - v / 65535. * 2.) / max(1., g.bres.x / g.bres.y / ASP); }
fn secs(k: i32, j: i32) -> f32 { return dot(raw(k, j).xyz, vec3f(65536., 256., 1.)) / 1000.; }
// how far the light at `sx` (a share of row k's pour, across; `r` columns soft) has settled back as its word was sung: in the
// letters' own 0.9 s
fn settled(k: i32, sx: f32, r: f32, on: f32) -> f32 {
  let w = two(k, 0);
  var s = 0.;
  for (var i = -1; i <= 1; i++) {
    let c = clamp(i32(w.x + clamp(sx, 0., 1.) * w.y + f32(i) * r), i32(w.x), i32(w.x + w.y) - 1);
    let a = round(textureLoad(ta, vec2i(c, TILL), 0) * 255.);
    s += smoothstep(0., .9, g.c0.w - on - (a.z * 256. + a.w) / 1000.) * select(.25, .5, i == 0);
  }
  return s;
}
// ta at `p` (its dots), smooth between its dots: a cubic spline through them, as four looks
fn smooth_at(p: vec2f, size: vec2f) -> vec4f {
  let i = floor(p - .5) + .5;
  let f = p - i;
  let a = (1. - f) * (1. - f) * (1. - f) / 6.;
  let b = (4. - 6. * f * f + 3. * f * f * f) / 6.;
  let d = f * f * f / 6.;
  let c = 1. - a - b - d;
  let lo = (i - 1. + b / (a + b)) / size;
  let hi = (i + 1. + d / (c + d)) / size;
  let k = a + b;
  return mix(mix(textureSampleLevel(ta, smp, hi, 0.), textureSampleLevel(ta, smp, vec2f(lo.x, hi.y), 0.), k.x),
    mix(textureSampleLevel(ta, smp, vec2f(hi.x, lo.y), 0.), textureSampleLevel(ta, smp, lo, 0.), k.x), k.y);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let INK = g.ink.rgb;
  let q = (fc - .5 * g.bres) / g.bres.y / max(1., g.bres.x / g.bres.y / ASP);
  let foot = -.5 / max(1., g.bres.x / g.bres.y / ASP);
  let beat = g.bass * .35 + g.kick * .3;
  var col = g.c0.rgb * .92;
  // the dark, a breath of the main light round the word, a warm haze of the second colour to its right
  let there = g.pic > .5; // (as another background is made ready this one's still drawn, without its picture: no words then)
  let at = select(0., g.c2.w, there);
  let much = select(.6, g.ink.w, there);
  let hz = q - vec2f(at + .07 * sin(t * 11.), -.14 + .05 * sin(t * 9. + 1.6));
  col += C1 * .13 * much * exp(-dot(hz * vec2f(1.15, 1.), hz * vec2f(1.15, 1.)) * 4.5) * (1. + g.bass * .3 + .25 * sin(t * 17.));
  let wz = q - vec2f(at + .2 + .08 * sin(t * 7.), -.06 + .04 * sin(t * 12.));
  col += C2 * .09 * much * exp(-dot(wz, wz) * 18.) * (1. + .5 * sin(t * 13.));
  let size = vec2f(textureDimensions(ta));
  var glow = vec3f(0.);
  let calm = 1. - fract(g.c1.w) / .99;
  let first = i32(g.c1.w) / 16;
  for (var k = first; k < first + select(0, i32(g.c1.w) % 16, there); k++) {
    let on = secs(k, 4);
    let off = secs(k, 5);
    let gone = g.c0.w - off;
    let y = two(k, 2); // (its baseline, and its letters' middle)
    let top = py(y.y);
    let B = py(y.x);
    let i0 = two(k, 3);
    let L = px(i0.x);
    let Rr = px(i0.y);
    let own = two(k, 6); // (where the rows under it end; its own number, odd: read right to left)
    let back = own.y % 2. > .5;
    // its glow, as Soul's word has: along the whole line as it begins, going with its light
    let gl = two(k, 8);
    let gt = two(k, 9);
    let p = vec2f((q.x - px(gl.x)) / (px(gl.y) - px(gl.x)), (q.y - py(gt.x)) / (py(gt.y) - py(gt.x)));
    if (all(abs(p - .5) < vec2f(.5)) && gone < 1.1) {
      let w = two(k, 7);
      let near = smooth_at(vec2f(w.x + p.x * w.y, GLOW + p.y * (size.y - GLOW - 2.)), size);
      let rim = (top - B) * .8;
      let x = clamp(select(q.x - L, Rr - q.x, back), 0., Rr - L);
      let sung = mix(-rim, Rr - L + rim, clamp((g.c0.w - on) / LIGHTS, 0., 1.));
      let s1 = two(k, 1);
      glow += (mix(INK, C1, .1) * near.r * .55 + C1 * .85 * near.g * .5) * smoothstep(sung + rim, sung - rim, x) * smoothstep(1.1, .0, gone)
        * (1. - settled(k, (q.x - px(s1.x)) / (px(s1.y) - px(s1.x)), 4., on)) // (sung: gone, to nothing)
        * smoothstep(0., .3, secs(k, 10) - g.c0.w); // (none left once its letters are gone)
    }
    if (q.y > top) { continue; }
    let d = B - q.y;
    let e = max(d, 0.);
    let cx = .5 * (L + Rr);
    let hw = max(.5 * (Rr - L), .005);
    let sd = own.y * .37;
    // the fan: each word's as wide at the window's foot as Soul's; breathing, and with the bass
    let fk = clamp(.067 / hw, .25, 2.);
    let fan = 1. + 40. * pow(e, 2.6) * fk * (1. + .16 * sin(t * 14. - (e - .5) * 3. + sd) + g.bass * .14);
    // (the strands swaying like silk in a slow wind, each a little its own)
    let u = (q.x - cx) / fan;
    let ph = vec2f(u * 40. - e * 7. + sd, 1.3 - e * 4. - u * 25.);
    let sw = ((sin(t * 24. + ph.x) - sin(ph.x)) * .65 + (sin(t * 15. + ph.y) - sin(ph.y)) * .35) * .08 * e * smoothstep(0., .12, e);
    let x0 = cx + (q.x - cx - sw) / fan;
    // when: the light runs down from all the line's letters as it begins; it lets go of them as the line ends, and falls
    var along = clamp((x0 - L) / (Rr - L), 0., 1.);
    if (back) { along = 1. - along; }
    let age = g.c0.w - on - along * LIGHTS;
    if (age <= 0. || gone > 1.3) { continue; }
    let way = max(B - foot, .1);
    var life = smoothstep(0., .09, age) * smoothstep(1.3, .5, gone) * calm;
    if (MOTION > .5) {
      let front = way * 1.4 * pow(age / .5, 1.15);
      life *= smoothstep(front, front - way * .4, e);
      if (gone > 0.) {
        let tail = way * 1.3 * pow(gone / 1.05, 1.5);
        life *= smoothstep(tail - .02, tail + way * .45, e + .02);
      }
    }
    // (calmer behind the rows of words under it)
    life *= 1. - .5 * smoothstep(.0, .03, d) * smoothstep(-.04, .015, q.y - py(own.x));
    // what its letters pour there: beginning at their feet (not further up: each letter stays itself), full below them;
    // a word sung lets all of its light go, to nothing, in its letters' own 0.9 s — its strands and its share of the wash
    let s0 = two(k, 1);
    let sx = (x0 - px(s0.x)) / (px(s0.y) - px(s0.x));
    let left = 1. - settled(k, sx, 1. + 5. * min(e / DEEP, 1.), on);
    life *= left;
    if (life <= 0.) { continue; }
    var a = 0.;
    if (sx > 0. && sx < 1.) {
      let w = two(k, 0);
      a = textureSampleLevel(ta, smp, vec2f(w.x + sx * w.y, 1.5 + min(e / DEEP, 1.) * (LV - 1.)) / size, 0.).r;
      a *= smoothstep((top - B) * .55, 0., -d);
    }
    // (each strand its own colour, kept all the way down; light running down them in pulses)
    let ax = abs(x0 - cx) * 1.34; // (as many colours a letter as a word of its own had: a whole row's fk is at its floor)
    let hn = .5 - .5 * cos(ax * 67. + sd * 1.7 + 1.2 * sin(t * 10. + sd) + (n(vec2f(x0 * 25. + sd, 7.)) - .5) * 3. * smoothstep(.07, .12, ax));
    let flow = n(vec2f(x0 * 45. + sd, d * 4. - t * 30.)) * .7 + n(vec2f(x0 * 90. + 9., d * 7. - t * 46.)) * .3;
    let pulse = .58 + .78 * smoothstep(.3, .8, flow) + beat * .4 + g.kick * .15;
    let s = smoothstep(.04, .75 - g.bass * .2, a) * (.85 + .3 * flow);
    var hue = mix(C1 * .78, mix(C1, C2, .3), smoothstep(.15, .5, hn));
    hue = mix(hue, C2 * .86, smoothstep(.62, .92, hn));
    let deep = smoothstep(.2, .55, e);
    hue = mix(hue, C1 * .8, deep * .5);
    // (at the letters ink, then the two mixed, then its colour)
    hue = mix(hue, mix(mix(C1, C2, .6), INK, smoothstep(.04, .0, d)), smoothstep(.15, .0, d));
    // (the main light between the strands, as wide as they fan: none at the letters, growing as the light pours)
    let span = hw * fan + .02 + .05 * e;
    let inside = exp(-pow(abs(q.x - cx - sw) / span, 2.4)) * smoothstep(.0, .3, d) * life;
    let wash = C1 * .68 * inside * mix(.45, 1., smoothstep(.0, .25, d));
    col = mix(col, wash + col * (1. - inside), inside);
    col = mix(col, hue * pulse, clamp(s * (1. - .25 * deep), 0., 1.) * life);
  }
  col += glow * calm * (1. + beat + .3 * sin(t * 31.)); // (breathing, and with the beat)
  return max(col, vec3f(0.));
}

//# ASCII Hands
// ASCII Hands (the user's two pictures of hands reaching, 20 Dec): drawn wholly in characters on a fixed grid, each cell
// one of " .:-=+*#%@" by how bright it is there, in that look's colour, a soft glow round its ink. Two hands reach for
// each other, fingertips almost touching: the left's from the left, the right's from the lower right, each drawn here
// (a forearm, a palm, four fingers of three joints and a thumb; inside, thinner bones). Two kinds: blue — a deep ground
// of drifting haze, the left hand a dark shadow with a rim of light, the right glowing white with a bloom — and x-ray —
// near black, both hands glowing in the second colour, their bones bright inside. Every 18 s a wave of light runs out
// from the fingertips along the arms and, as it passes, each character turns to the other kind, the hands moving on
// through it. Alive: the fingers breathe and curl, the hands drift nearer and back, a pulse of light jumps the gap. The
// bass swells the light, the kick lights the pulse.
const VIG = false;
// (the characters, light to dense: 7 rows of 5, the left column the 16s bit — six rows in x, the last in y: a table this
// small stays in the card's own hands; a number a row was memory of its own for every pixel, as Soul's were)
const GL = array<vec2u, 10>(
  vec2u(0u, 0u), vec2u(402653184u, 12u), vec2u(415248768u, 0u), vec2u(458752u, 0u), vec2u(32537600u, 0u),
  vec2u(139432064u, 0u), vec2u(720353952u, 0u), vec2u(368409930u, 10u), vec2u(377621337u, 19u), vec2u(561700398u, 14u));
fn ah_bit(k: i32, c: i32, r: i32) -> bool {
  if (c < 0 || c > 4 || r < 0 || r > 6) { return false; }
  let g = GL[k];
  return ((select(g.x, g.y, r > 5) >> (u32(r * 5 + 4 - c) % 30u)) & 1u) == 1u;
}
fn ah_cap(p: vec2f, a: vec2f, b: vec2f, r: f32) -> f32 {
  let pa = p - a;
  let ba = b - a;
  return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0., 1.)) - r;
}
fn ah_smin(a: f32, b: f32, k: f32) -> f32 {
  let hh = clamp(.5 + .5 * (b - a) / k, 0., 1.);
  return mix(b, a, hh) - k * hh * (1. - hh);
}
fn ah_dir(a: f32) -> vec2f { return vec2f(cos(a), sin(a)); }
// (one joint of a finger: its skin joined smoothly to the rest, its bone a thinner, shorter piece inside)
fn ah_seg(p: vec2f, a: vec2f, b: vec2f, r: f32, d: vec2f) -> vec2f {
  let u = (b - a) * .15;
  return vec2f(ah_smin(d.x, ah_cap(p, a, b, r), .008), min(d.y, ah_cap(p, a + u, b - u, r * .4)));
}
// (a finger from its knuckle b: three joints, each bending k further down; its bone from the wrist to the knuckle too)
fn ah_finger(p: vec2f, d0: vec2f, b: vec2f, a0: f32, L: vec3f, k: vec2f, r: f32) -> vec2f {
  var d = d0;
  let e1 = b + L.x * ah_dir(a0);
  let e2 = e1 + L.y * ah_dir(a0 + k.x);
  let e3 = e2 + L.z * ah_dir(a0 + k.x + k.y);
  d = ah_seg(p, b, e1, r, d);
  d = ah_seg(p, e1, e2, r * .9, d);
  d = ah_seg(p, e2, e3, r * .8, d);
  d.y = min(d.y, ah_cap(p, vec2f(.025, b.y * .4 - .004), b - ah_dir(a0) * .01, r * .36));
  return d;
}
// (a hand in its own measure: the wrist at 0, pointing along x, the back of the hand up, the fingers curling down by
// `c`; how far p is outside its skin, and outside its bones; the index finger's tip in `tip`)
fn ah_hand(p: vec2f, c: vec4f, tip: ptr<function, vec2f>) -> vec2f {
  let a0 = -.04 - c.x * .25;
  let ki = vec2f(-.12, -.1) - c.x * vec2f(.3, .25);
  let iL = vec3f(.058, .036, .028);
  let ib = vec2f(.128, .012);
  *tip = ib + iL.x * ah_dir(a0) + iL.y * ah_dir(a0 + ki.x) + (iL.z + .009) * ah_dir(a0 + ki.x + ki.y);
  // (a quick way out far from the hand: its forearm and its reach)
  // (the skin is never nearer the forearm's line than .1, so far + .06 stays under the true distance: the glows go on smoothly)
  let far = ah_cap(p, vec2f(-1.2, -.03), vec2f(.2, -.02), .16);
  if (far > .12) { return vec2f(far + .06); }
  // the forearm (two bones inside it), the palm and the wrist's little bones
  var d = vec2f(ah_cap(p, vec2f(-1.2, -.035), vec2f(0., 0.), .038 + .01 * smoothstep(0., -.6, p.x)), 1e3);
  d.y = min(ah_cap(p, vec2f(-1.2, -.05), vec2f(-.02, -.017), .011), ah_cap(p, vec2f(-1.2, -.012), vec2f(-.02, .011), .01));
  d = vec2f(ah_smin(d.x, ah_cap(p, vec2f(.0, -.002), vec2f(.112, -.004), .036), .03), min(d.y, length(p - vec2f(.008, -.002)) - .016));
  // four fingers, the index reaching, the others curling under it more and more; the thumb under
  d = ah_finger(p, d, ib, a0, iL, ki, .0115);
  d = ah_finger(p, d, vec2f(.124, .0), -.22 - c.y * .3, vec3f(.062, .04, .03), vec2f(-.55, -.5) - c.y * vec2f(.3, .25), .011);
  d = ah_finger(p, d, vec2f(.116, -.011), -.4 - c.z * .3, vec3f(.056, .036, .027), vec2f(-.75, -.6) - c.z * vec2f(.3, .2), .0105);
  d = ah_finger(p, d, vec2f(.102, -.02), -.55 - c.w * .3, vec3f(.044, .028, .024), vec2f(-.85, -.6) - c.w * vec2f(.25, .2), .0095);
  let tb = vec2f(.028, -.024);
  let t1 = tb + .05 * ah_dir(-.8 - c.x * .1);
  d = ah_seg(p, tb, t1, .014, d);
  d = ah_seg(p, t1, t1 + .036 * ah_dir(-.45 - c.x * .1), .012, d);
  return d;
}
// (a hand on the screen: its wrist w, turned by a, s 1 pointing right or -1 left, at size S)
fn ah_place(p: vec2f, w: vec2f, a: f32, s: f32, c: vec4f, tip: ptr<function, vec2f>) -> vec2f {
  let S = 1.2;
  var v = p - w;
  v.x *= s;
  let l = vec2f(v.x * cos(a) + v.y * sin(a), -v.x * sin(a) + v.y * cos(a)) / S;
  var tl = vec2f(0.);
  let d = ah_hand(l, c, &tl) * S;
  let tw = vec2f(tl.x * cos(a) - tl.y * sin(a), tl.x * sin(a) + tl.y * cos(a)) * S;
  *tip = w + vec2f(tw.x * s, tw.y);
  return d;
}
// (which kind a point is now, 0 blue, 1 x-ray: the wave from the gap g has passed it or not; and the wave's own light)
fn ah_kind(p: vec2f, gp: vec2f, tm: f32) -> vec2f {
  let cy = tm / 18.;
  let si = floor(cy);
  let f = (cy - si) * 18.;
  let nk = fmod(si, 2.);
  let R = f * .55; // (out past the window's corners in under 3 s)
  let dg = length((p - gp) * vec2f(1., 1.15));
  let m = smoothstep(R + .012, R - .012, dg);
  return vec2f(mix(1. - nk, nk, m), exp(-pow((dg - R) / .04, 2.)) * smoothstep(3.2, 2.2, f));
}
// the grid: whole pixels, about 11 tall at 1080p (scaled with the window), 0.7 as wide (a clear gap between characters)
fn ah_cs() -> vec2f {
  let ch = max(round(g.bres.y / 96.), 8.);
  return vec2f(round(ch * .7), ch);
}
// (the two hands as they are now: their skins' and bones' distances at p, and their index fingertips)
struct AH { dl: vec2f, dr: vec2f, tl: vec2f, tr: vec2f };
fn ah_both(p: vec2f, tm: f32) -> AH {
  // the hands, drifting nearer and back, the fingers breathing (each its own way), the left one limper
  let near = .5 + .5 * sin(tm * .31);
  let wl = vec2f(-.34 + .025 * near, -.06 + .012 * sin(tm * .23));
  let wr = vec2f(.34 - .025 * near, -.19 + .012 * sin(tm * .2 + .5));
  let al = -.13 + .05 * sin(tm * .27);
  let ar = .2 + .05 * sin(tm * .25 + 2.);
  let cl = vec4f(.35, .3, .25, .2) + .22 * sin(tm * vec4f(.53, .47, .41, .37) + vec4f(0., .8, 1.6, 2.4));
  let cr = vec4f(0., .1, .15, .1) + .18 * sin(tm * vec4f(.49, .43, .39, .35) + vec4f(1., 1.9, 2.6, 3.3));
  var tl = vec2f(0.);
  var tr = vec2f(0.);
  let dl = ah_place(p, wl, al, 1., cl, &tl);
  let dr = ah_place(p, wr, ar, -1., cr, &tr);
  return AH(dl, dr, tl, tr);
}
// (a cell's own: its character's colour and brightness)
fn ah_cell(cell: vec2f) -> vec4f {
  let R = g.bres;
  let C0 = g.c0.rgb;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let INK = g.ink.rgb;
  let tm = (g.time - 40.) * MOTION;
  let cs = ah_cs();
  let p = (cell * cs + .5 * cs - .5 * R) / R.y / g.f.x; // (the cell's middle, at the mood's zoom)
  let hands = ah_both(p, tm);
  let dl = hands.dl;
  let dr = hands.dr;
  let tl = hands.tl;
  let tr = hands.tr;
  let gp = .5 * (tl + tr);
  let kw = ah_kind(p, gp, tm);
  let k = kw.x;
  let beat = 1. + g.bass * .25;
  let BL = mix(vec3f(.3, .55, 1.), C1, .3); // (the blue kind stays blue in a pink mood, the x-ray stays magenta)
  // the haze drifting through the ground
  let hz = n(p * vec2f(3., 4.) + vec2f(tm * .05, -tm * .03)) * .6 + n(p * 9. + vec2f(-tm * .08, tm * .04)) * .4;
  // blue: the ground brighter above the gap, the left hand a shadow with a rim of light, the right one glowing
  let lg = exp(-length((p - gp - vec2f(0., .1)) * vec2f(.5, 1.)) * 1.7); // (the light behind the gap, above it)
  var va = .03 + smoothstep(.35, .9, hz) * .16 + lg * (.1 + .17 * smoothstep(.3, .7, hz));
  let ml = smoothstep(.004, -.004, dl.x);
  // (the shadowed hand: a void in a denser ground round it, its edge caught by the light in two or three bright cells)
  let rim = exp(-abs(dl.x) * 40.) * mix(.55, 1., smoothstep(-.8, .0, p.x));
  va = max(va, .32 * exp(-max(dl.x, 0.) * 6.));
  va = va * (1. - ml) + ml * .04 + .9 * rim;
  let mr = smoothstep(.004, -.004, dr.x);
  va = max(va, mr * (.6 + .3 * smoothstep(0., -.025, dr.x) + .08 * n(p * 40. + tm * .4))); // (the edges a little less dense: the fingers apart)
  va += (1. - mr) * .34 * exp(-max(dr.x, 0.) * 30.);
  let ca = mix(mix(mix(BL, INK, clamp(mr * .75 + exp(-max(dr.x, 0.) * 40.) * .3, 0., 1.)), mix(C0, BL, .45), ml * (1. - mr)), mix(BL, INK, .4), clamp(rim, 0., 1.) * (1. - mr));
  // x-ray: near black, the flesh a dim glow brighter at its edge, the bones bright inside
  let fl = max(smoothstep(.006, -.012, dl.x) * .2 + exp(-abs(dl.x) * 80.) * .32, smoothstep(.006, -.012, dr.x) * .2 + exp(-abs(dr.x) * 80.) * .32);
  let bo = max(smoothstep(.003, -.003, min(dl.y, dr.y)) * .95, exp(-max(min(dl.y, dr.y), 0.) * 110.) * .35) * smoothstep(.01, -.005, min(dl.x, dr.x));
  var vb = .015 + .04 * hz + fl + bo + .08 * exp(-max(min(dl.x, dr.x), 0.) * 30.);
  let xr = mix(vec3f(1., .16, .55), C2, .35);
  let cb = mix(xr, mix(xr, vec3f(1.), .6), clamp(bo, 0., 1.));
  // the pulse of light jumping the gap
  let ax = tr - tl;
  let s = clamp(dot(p - tl, ax) / dot(ax, ax), 0., 1.);
  let off = .012 * sin(s * 19. + tm * 7.) * sin(3.1416 * s);
  let da = length(p - (tl + ax * s) - vec2f(-ax.y, ax.x) / length(ax) * off);
  let pp = fract(tm * .7);
  let arc = exp(-da * 260.) * (.3 + 1.2 * exp(-pow((s - pp) / .14, 2.))) * (1. + g.kick);
  var v = mix(va, vb, k) * beat + arc + kw.y * (.25 + .9 * exp(-max(min(dl.x, dr.x), 0.) * 25.));
  return vec4f(mix(ca, cb, k), v);
}
@fragment fn fs_cells(i: VO) -> @location(0) vec4f {
  let at = floor(i.pos.xy);
  let x = u32(at.x);
  if (x % 5u > 3u) { return vec4f(0.); }
  return nf_put(ah_cell(vec2f(f32(x / 5u), at.y))[x % 5u]);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let R = g.bres;
  let C0 = g.c0.rgb;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let INK = g.ink.rgb;
  let tm = (g.time - 40.) * MOTION;
  let cs = ah_cs();
  let cw = cs.x;
  let ch = cs.y;
  let cell = floor(fc / cs);
  let q = (fc - .5 * R) / R.y / g.f.x; // (this pixel)
  let cc = vec3f(nf_get(cell, 0), nf_get(cell, 1), nf_get(cell, 2));
  let v = nf_get(cell, 3);
  // (the gap between the fingertips: p far off, where the hands cost nothing but their tips)
  let hands = ah_both(vec2f(100.), tm);
  let gp = .5 * (hands.tl + hands.tr);
  let BL = mix(vec3f(.3, .55, 1.), C1, .3);
  let xr = mix(vec3f(1., .16, .55), C2, .35);
  // the character: its ink, crisp at the window's pixels, and a soft glow round it
  let gi = i32(clamp(v, 0., .999) * 10.);
  let u = min(ch / 9., cw / 6.2);
  let gq = (fc - cell * cs - vec2f(.5 * (cw - 5. * u), 1.1 * u)) / u;
  let g0 = vec2i(floor(gq));
  var dd = 9.;
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let b = g0 + vec2i(i, j);
      if (ah_bit(gi, b.x, 6 - b.y)) {
        let e = abs(gq - vec2f(b) - .5) - .38;
        dd = min(dd, length(max(e, vec2f(0.))) + min(max(e.x, e.y), 0.) - .12);
      }
    }
  }
  let ink = clamp(.5 - dd * u, 0., 1.);
  let halo = max(exp(-max(dd, 0.) * 1.4) - exp(-1.4), 0.) / (1. - exp(-1.4)); // (down to nothing within the search's reach: no square edge)
  // under it all a dim, smooth ground of the kind here, and a soft glow at the gap
  let kq = ah_kind(q, gp, tm).x;
  var col = mix(mix(C0, BL * .4, .25 + .35 * smoothstep(-.6, .5, q.y)) * .55, C0 * .25, kq);
  col += mix(mix(BL, INK, .5), xr, kq) * .1 * exp(-length(q - gp) * 7.) * (1. + .3 * sin(tm * 1.3) + g.bass * .4);
  col += cc * (ink * (.3 + 1.1 * min(v, 1.2)) + halo * .22 * min(v, 1.));
  return col;
}
