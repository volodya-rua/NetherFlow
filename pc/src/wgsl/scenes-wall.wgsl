
//# Song Wall
// Song Wall: the songs you played as a wall of tilted cards (wall.rs draws each card once into ta: a SLOT each, SLOTS_X
// a row - red its name and buttons, green its artist and line, blue a cover not come yet, alpha its cover, premultiplied;
// a slot's top left texel: red its cover new, green its song new, blue no words; the last row: the songs in order, each
// its slot). Three layers drift slowly, the farther slower, darker and softer: the back one full, the middle and front
// ones scattered; a card is a whole player, its cover alone or its lower strip; each leans its own way, turns a little,
// its timeline runs; now and then a new one slides in on top at the front. The song playing's card comes in at the
// front, its timeline the song's own. In the mood's colours: the cards dark, their words, lines and buttons its ink and
// accent; the whole dim and calm under the app. (f: x the song playing's slot, -1 none - y how far it's come in, z how
// far along the song is, w how many songs; c0.w the card it comes over, -1 none; c1.w how far the newest have faded in)
const VIG = false;
const SLOT = vec2f(288., 400.);
const SLOTS_X = 6.;
const COVER = vec4f(16., 16., 272., 272.);
const STRIP = 278.;
const TL = vec3f(18., 270., 350.); // (its timeline: from, to, at)

fn wh(c: vec2i, l: i32) -> vec4f {
  var x = (bitcast<u32>(c.x) * 1597334677u) ^ (bitcast<u32>(c.y) * 3812015801u) ^ (bitcast<u32>(l) * 2654435761u);
  x = (x ^ (x >> 16u)) * 2246822519u;
  x = (x ^ (x >> 13u)) * 3266489917u;
  x = x ^ (x >> 16u);
  var y = x * 747796405u + 2891336453u;
  y = (y ^ (y >> 16u)) * 2246822519u;
  y = y ^ (y >> 13u);
  return vec4f(f32(x & 65535u), f32(x >> 16u), f32(y & 65535u), f32(y >> 16u)) / 65535.;
}
fn wbox(p: vec2f, b: vec2f, r: f32) -> f32 {
  let q = abs(p) - b + r;
  return length(max(q, vec2f(0.))) + min(max(q.x, q.y), 0.) - r;
}
// (song k's slot: the last row's texel)
fn wslot(k: i32) -> i32 {
  let n = max(i32(g.f.w), 1);
  let d = textureDimensions(ta);
  return i32(textureLoad(ta, vec2i(((k % n) + n) % n, i32(d.y) - 1), 0).r * 255. + .5);
}
struct WCard { c: vec2f, half: vec2f, ang: f32, slot: i32, kind: i32, prog: f32, bright: f32, soft: f32, al: f32 };
// (slot: a song's place in order, or 1000 + a slot itself)
// (a card's colour at P - premultiplied, and how much of it covers P -; s.w: its shadow on what's under it)
fn wdraw(cd: WCard, P: vec2f, sh: ptr<function, f32>) -> vec4f {
  let cs = cos(cd.ang);
  let sn = sin(cd.ang);
  let d = P - cd.c;
  let q = vec2f(cs * d.x + sn * d.y, -sn * d.x + cs * d.y);
  let r = cd.half.x * select(.055, .078, cd.kind == 1);
  let sd = wbox(q, cd.half, r);
  // (its shadow, below it and soft: what's under it a little darker)
  let ds = d - vec2f(0., cd.half.y * .05);
  let qs = vec2f(cs * ds.x + sn * ds.y, -sn * ds.x + cs * ds.y);
  let sdw = wbox(qs, cd.half, r);
  *sh = *sh * (1. - .42 * (1. - smoothstep(-cd.half.x * .02, cd.half.x * .16, sdw)));
  let a = clamp(.5 - sd, 0., 1.);
  if (a <= 0.) { return vec4f(0.); }
  // (the crop of its slot it shows: a whole player, its cover, its strip)
  var o = vec2f(0.);
  var sz = SLOT;
  if (cd.kind == 1) { o = COVER.xy; sz = COVER.zw - COVER.xy; }
  if (cd.kind == 2) { o = vec2f(0., STRIP); sz = vec2f(SLOT.x, SLOT.y - STRIP); }
  let k = sz.y / (2. * cd.half.y); // (texels a pixel)
  let tx = o + (q / (2. * cd.half) + .5) * sz;
  let si = select(wslot(cd.slot), cd.slot - 1000, cd.slot >= 1000);
  let sl = vec2f(f32(si % i32(SLOTS_X)), f32(si / i32(SLOTS_X))) * SLOT;
  let dims = vec2f(textureDimensions(ta));
  var tex = textureSampleLevel(ta, smp, (sl + tx) / dims, 0.);
  if (cd.soft > 0.) {
    let e = cd.soft * k;
    tex = (tex + textureSampleLevel(ta, smp, (sl + tx + vec2f(e, .4 * e)) / dims, 0.) + textureSampleLevel(ta, smp, (sl + tx + vec2f(-.4 * e, e)) / dims, 0.) + textureSampleLevel(ta, smp, (sl + tx - vec2f(.6 * e, .6 * e)) / dims, 0.)) * .25;
  }
  let info = textureLoad(ta, vec2i(sl), 0);
  let fade = g.c1.w;
  // (the card: dark, a breath of the mood's colour down it; its words, buttons and line the mood's ink, its artist softer)
  let v = clamp((tx.y - o.y) / sz.y, 0., 1.);
  var col = mix(vec3f(.045), g.c0.rgb, .42) * (1.08 - .2 * v) + g.c1.rgb * .025;
  let cov = tex.a > .004;
  let m = select(tex.rg, vec2f(0.), cov);
  let ink = mix(g.ink.rgb, g.c1.rgb, .18);
  col = mix(col, ink * .8, m.x);
  col = mix(col, mix(ink, g.c0.rgb, .38), m.y * .85);
  // (a cover not come yet, or coming: a tile in the mood's colours; a cover fades in over it)
  let cu = clamp((tx - COVER.xy) / (COVER.zw - COVER.xy), vec2f(0.), vec2f(1.));
  let tile = mix(mix(g.c1.rgb, g.c2.rgb, cu.x * .6 + cu.y * .4), g.c0.rgb, .35) * (.75 + .25 * smoothstep(.62, .1, length(cu - .5)));
  let pb = select(tex.b, 0., cov);
  col = mix(col, tile, pb);
  if (cov) {
    let ck = select(1., fade, info.r > .5);
    col = mix(col * (1. - tex.a) + tile * tex.a, col * (1. - tex.a) + tex.rgb, ck);
  }
  // (its timeline: how far along, in the accent, and its dot)
  if (cd.kind != 1 && info.b < .5) {
    let x = mix(TL.x, TL.y, cd.prog);
    let on = clamp((1.4 - abs(tx.y - TL.z)) / k + .5, 0., 1.) * step(TL.x, tx.x) * step(tx.x, x);
    let pt = clamp((5.5 - length(tx - vec2f(x, TL.z))) / k + .5, 0., 1.);
    col = mix(col, g.c1.rgb * .95 + .05, max(on, pt));
  }
  // (its edge: a hairline in the accent)
  col = mix(col, g.c1.rgb * .55, clamp(1. - abs(sd + .9) / .9, 0., 1.) * .28);
  let al = a * cd.al * select(1., fade, info.g > .5);
  return vec4f(col * cd.bright * al, al);
}
// (P over what's above it: what's left of it seen, with the shadows of the cards above)
fn wover(c: vec4f, acc: ptr<function, vec4f>, sh: f32) {
  *acc = vec4f((*acc).rgb + (1. - (*acc).a) * c.rgb * sh, (*acc).a + (1. - (*acc).a) * c.a);
}
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  let R = g.bres;
  let U = min(R.x, R.y);
  let T = g.time;
  // (from its top left, y down, in the backdrop's pixels; the beat's swell)
  let P0 = (vec2f(fc.x, R.y - fc.y) - .5 * R) / (1. + .04 * g.kick) + .5 * R;
  let n = max(i32(g.f.w), 1);
  var acc = vec4f(0.);
  var sh = 1.;
  // the song playing's card, in front: in from the lower right as it starts, the one before under it till it's in
  if (g.pic > .5 && g.f.x >= 0.) {
    let half = vec2f(.72, 1.) * .2 * U;
    let rest = vec2f(R.x - max(.21 * R.x, half.x * 1.25), max(.3 * R.y, half.y * 1.1));
    let e = g.f.y;
    var cd = WCard(mix(rest + vec2f(.5 * R.x, .9 * R.y), rest, e), half, -.13 + .025 * sin(T * .21) + (1. - e) * .5, 1000 + i32(g.f.x), 0, g.f.z, 1., 0., 1.);
    wover(wdraw(cd, P0, &sh), &acc, 1.);
    if (g.c0.w >= 0. && acc.a < .999) {
      cd = WCard(rest, half, -.13 + .025 * sin(T * .21), 1000 + i32(g.c0.w), 0, g.f.z, 1., 0., 1.);
      var s2 = 1.;
      wover(wdraw(cd, P0, &s2), &acc, sh);
    }
  }
  // the layers, front to back: their cells (each with a card, or the front two's here and there), each card over those
  // above and left of it
  let dir = normalize(vec2f(1., .38));
  for (var l = 2; l >= 0 && g.pic > .5; l--) {
    if (acc.a > .997) { break; }
    let lf = f32(l);
    let cell = U * (.14 + .055 * lf);
    let P = P0 + dir * T * U * (.006 + .005 * lf) + vec2f(lf * 977., lf * 613.);
    let ci = vec2i(floor(P / cell));
    let nl = select(n, min(n, 8 + 4 * (2 - l)), l > 0); // (nearer, the newest)
    let st = select(1, clamp(i32(round(f32(nl) * .382)), 2, max(nl - 2, 2)), nl >= 4);
    for (var dy = 1; dy >= -1; dy--) {
      for (var dx = 1; dx >= -1; dx--) {
        if (acc.a > .997) { break; }
        let c = ci + vec2i(dx, dy);
        let h1 = wh(c, l);
        let h2 = wh(c, l + 7);
        if (l > 0 && h1.w > select(.34, .5, l == 1)) { continue; }
        // (its kind and size, in cells: a player, its cover, its strip)
        var kind = 0;
        if (h1.x < .38) { kind = 1; } else if (l > 0 && h1.x < .62) { kind = 2; }
        var half = vec2f(.72, 1.) * (.62 + .14 * h1.y);
        if (kind == 1) { half = vec2f(.52 + .12 * h1.y); }
        if (kind == 2) { half = vec2f(1., 122. / 288.) * (.66 + .14 * h1.y); }
        half *= cell * select(1., 1.12, l == 0);
        let at = (vec2f(c) + .5 + (h1.zw - .5) * .3) * cell;
        let ang = (h2.x - .5) * 1.04 + .035 * sin(T * (.15 + .1 * h2.y) + h2.z * 6.283);
        // (its song: no two the same side by side; the front's change now and then, the new one sliding in on top)
        var k = (c.x + c.y * st + l * 5) % nl;
        k = (k + nl) % nl;
        let dur = 150. + 120. * h2.w;
        let prog = fract(T / dur + h2.y);
        let bright = .55 + .2 * lf;
        let soft = select(.45, .6, l == 0) * step(lf, 1.5);
        if (l == 2) {
          let per = 34. + 40. * h2.z;
          let u = (T * .6 + h2.w * per) / per;
          let cyc = i32(floor(u));
          let into = fract(u) * per / .6;
          let e = clamp(into / 1.5, 0., 1.);
          let ee = 1. - (1. - e) * (1. - e) * (1. - e);
          let fro = vec2f(cos(h2.z * 6.283), sin(h2.z * 6.283)) * cell * .55;
          var s1 = 1.;
          let top = WCard(at + fro * (1. - ee), half * (1. + .1 * (1. - ee)), ang + (1. - ee) * .25 * (h2.x - .5), k + cyc, kind, prog, bright, soft, smoothstep(0., .6, e));
          wover(wdraw(top, P, &s1), &acc, sh);
          if (e < 1.) {
            var s2 = 1.;
            let low = WCard(at, half, ang, k + cyc - 1, kind, prog, bright, soft, 1.);
            wover(wdraw(low, P, &s2), &acc, sh * s1);
          }
          sh *= s1;
        } else {
          var s1 = 1.;
          wover(wdraw(WCard(at, half, ang, k, kind, prog, bright, soft, 1.), P, &s1), &acc, sh);
          sh *= s1;
        }
      }
    }
  }
  // (between them, the dark: the page's colour, deep)
  let ground = mix(vec3f(.02), g.c0.rgb, .3) * sh;
  var col = acc.rgb + (1. - acc.a) * ground;
  // (dim and calm under the app, the corners darker)
  let vu = (vec2f(fc.x, R.y - fc.y) - .5 * R) / R.y;
  col *= .5 * (1. - .42 * smoothstep(.25, 1.05, length(vu * vec2f(.75, 1.))));
  return col;
}
