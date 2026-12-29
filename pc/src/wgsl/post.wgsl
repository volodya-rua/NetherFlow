// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// After the backdrop: its blur (a quarter-size copy, softened — what a panel frosts), the backdrop put on screen under a
// little film grain, and the panes over it: a panel (the page's colour over the blurred backdrop, a hairline, a deep
// shadow).

@fragment fn fs_down(i: VO) -> @location(0) vec4f {
  // (every backdrop pixel under a quarter pixel read, and as many again round it, at whatever size the backdrop is drawn —
  // twice the window's at Extreme: before, four taps read a quarter of it there, and its fine specks were left as blocks in
  // a panel's frost — the user's word of 21 Dec)
  let r = vec2f(textureDimensions(ta)) / (g.res * .25); // (the backdrop's pixels a quarter pixel covers: 4 at the window's own size, 8 at twice it)
  return shrink(i.uv, r, i32(clamp(ceil(max(r.x, r.y)), 2., 8.))); // (taps a side, two pixels each: two quarter pixels' ground)
}
// (… what's under the panels made small for their frost (gfx.rs' soften), however many of its pixels a small one covers —
// 4 at 100 %, 8 at 200 %: the frost's in points — told by how far uv moves a pixel here)
@fragment fn fs_shrink(i: VO) -> @location(0) vec4f {
  let r = vec2f(textureDimensions(ta)) * abs(vec2f(dpdx(i.uv.x), dpdy(i.uv.y)));
  return shrink(i.uv, r, i32(clamp(ceil(max(r.x, r.y) - .01), 2., 16.)));
}
// (n x n taps over the ground of two small pixels, `r` of ta's a small one)
fn shrink(uv: vec2f, r: vec2f, n: i32) -> vec4f {
  let d = vec2f(textureDimensions(ta));
  var c = vec4f(0.);
  for (var y = 0; y < n; y++) {
    for (var x = 0; x < n; x++) {
      c += textureSampleLevel(ta, smp, uv + ((vec2f(f32(x), f32(y)) + .5) / f32(n) - .5) * 2. * r / d, 0.);
    }
  }
  return c / f32(n * n);
}
fn blur(uv: vec2f, dir: vec2f) -> vec4f {
  let ts = dir / vec2f(textureDimensions(ta));
  var c = textureSample(ta, smp, uv) * .227027;
  c += (textureSample(ta, smp, uv + ts * 1.3846) + textureSample(ta, smp, uv - ts * 1.3846)) * .316216;
  c += (textureSample(ta, smp, uv + ts * 3.2308) + textureSample(ta, smp, uv - ts * 3.2308)) * .070270;
  return c;
}
@fragment fn fs_blur_h(i: VO) -> @location(0) vec4f { return blur(i.uv, vec2f(1.5, 0.)); }
@fragment fn fs_blur_v(i: VO) -> @location(0) vec4f { return blur(i.uv, vec2f(0., 1.5)); }

// the panels' frost on the computer (gfx.rs' soften): a true Gaussian over the quarter-size copy, 2.44 of its pixels — with
// the copy's own making and the smooth read (soft_at), the ~10 px of before (frosted's 106), now even all through: the
// blur above, its taps 1.5 pixels apart, left holes the copy's squares showed through (the user's word, 22 Dec: "blocky
// instead of actual frost"). Each pair of pixels in one blended read, out to 8 each side.
fn gauss(uv: vec2f, dir: vec2f) -> vec4f {
  let ts = dir / vec2f(textureDimensions(ta));
  let k = -.5 / (2.44 * 2.44);
  var c = textureSampleLevel(ta, smp, uv, 0.);
  var w = 1.;
  for (var j = 1; j < 9; j += 2) {
    let a = exp(f32(j * j) * k);
    let b = exp(f32((j + 1) * (j + 1)) * k);
    let o = ts * (f32(j) + b / (a + b));
    c += (textureSampleLevel(ta, smp, uv + o, 0.) + textureSampleLevel(ta, smp, uv - o, 0.)) * (a + b);
    w += 2. * (a + b);
  }
  return c / w;
}
@fragment fn fs_gauss_h(i: VO) -> @location(0) vec4f { return gauss(i.uv, vec2f(1., 0.)); }
@fragment fn fs_gauss_v(i: VO) -> @location(0) vec4f { return gauss(i.uv, vec2f(0., 1.)); }

// (the small blurred copy read smoothly at uv: a cubic B-spline over four by four of its pixels, in four of the card's own
// blended reads — never its pixels seen as squares, four of the screen's across each, as one blended read left them)
fn soft_at(uv: vec2f) -> vec3f {
  let d = vec2f(textureDimensions(tb));
  let p = uv * d - .5;
  let f = fract(p);
  let c = p - f + .5;
  let f2 = f * f;
  let f3 = f2 * f;
  let w0 = (1. - 3. * f + 3. * f2 - f3) / 6.;
  let w1 = (4. - 6. * f2 + 3. * f3) / 6.;
  let w2 = (1. + 3. * f + 3. * f2 - 3. * f3) / 6.;
  let w3 = f3 / 6.;
  let g0 = w0 + w1;
  let g1 = w2 + w3;
  let q0 = (c - 1. + w1 / g0) / d;
  let q1 = (c + 1. + w3 / g1) / d;
  let top = textureSampleLevel(tb, smp, q0, 0.).rgb * g0.x + textureSampleLevel(tb, smp, vec2f(q1.x, q0.y), 0.).rgb * g1.x;
  let foot = textureSampleLevel(tb, smp, vec2f(q0.x, q1.y), 0.).rgb * g0.x + textureSampleLevel(tb, smp, q1, 0.).rgb * g1.x;
  return top * g0.y + foot * g1.y;
}

// the backdrop on screen; the grain: fine noise that only ever lightens (white, laid over as an "overlay"), stepping six
// times in its 0.9 s as the app's does
@fragment fn fs_blit(i: VO) -> @location(0) vec4f {
  var c = textureSample(ta, smp, i.uv).rgb;
  if (g.grain > 0.) {
    let p = i.pos.xy / g.ppp + g.gt * vec2f(37., 61.);
    let nz = (n(p * .85) * .5 + n(p * 1.7 + 11.) * .3 + n(p * 3.4 + 23.) * .2) * 1.1;
    let over = select(vec3f(1.), 2. * c, c < vec3f(.5)); // (overlay with white: twice it below half, white above)
    c = mix(c, over, clamp(nz * g.grain, 0., 1.));
  }
  return vec4f(c, 1.);
}

// (without the grain — its own, because a processor doing the drawing works the grain out even when it's turned off)
@fragment fn fs_plain(i: VO) -> @location(0) vec4f { return vec4f(textureSample(ta, smp, i.uv).rgb, 1.); }

// (software graphics: the still picture, made at the window's own size, read pixel for pixel — the processor's blend of
// four for each took most of its frame)
@fragment fn fs_still(i: VO) -> @location(0) vec4f {
  return vec4f(textureLoad(ta, vec2i(i.pos.xy * vec2f(textureDimensions(ta)) / g.res), 0).rgb, 1.);
}

// a background changing (gfx.rs' Swap): the picture as it was (ta, held) melting into the new one (tb, alive) — the new
// one blooming from the middle out through slow drifting smoke, its front a soft seam of the mood's light, the old one's
// light swelling a little and drawing nearer as it goes. g.drift: how far along (0…1, this pass's own copy of the
// numbers). Less motion: the two simply faded, one into the other.
@fragment fn fs_mix(i: VO) -> @location(0) vec4f {
  let k = clamp(g.drift, 0., 1.);
  let nw = textureSample(tb, smp, i.uv).rgb;
  if (g.calm > .5) {
    return vec4f(mix(textureSample(ta, smp, i.uv).rgb, nw, k * k * (3. - 2. * k)), 1.);
  }
  let p = (i.uv - .5) * vec2f(g.bres.x / g.bres.y, 1.);
  let q = p * 2.6 + vec2f(.42, -.3) * k;
  let sm = n(q) * .55 + n(q * 2.13 + 7.3) * .3 + n(q * 4.71 - 3.1) * .15;
  let v = clamp(sm * .62 + length(p * vec2f(.72, 1.)) * .6 - .05, 0., 1.);
  let w = .1;
  let a = smoothstep(v - w, v + w, k * (1. + 2. * w) - w); // (1: the new one; every point there by the end)
  let ou = (i.uv - .5) * (1. - .05 * k) + .5;
  let old = textureSample(ta, smp, ou).rgb * (1. + .3 * k * (1. - a));
  let seam = 4. * a * (1. - a);
  let glow = mix(g.c1.rgb, g.c2.rgb, clamp(sm * 1.4 - .2, 0., 1.)) * seam * seam * .42;
  return vec4f(mix(old, nw, a) + glow, 1.);
}

struct PI { @location(0) rect: vec4f, @location(1) prm: vec4f, @location(2) tint: vec4f, @location(3) near0: vec4f, @location(4) near1: vec4f, @location(5) near2: vec4f, @location(6) near3: vec4f, @location(7) tie: vec4f, @location(8) tie2: vec4f, @location(9) tie3: vec4f };
struct GO {
  @builtin(position) pos: vec4f,
  @location(0) px: vec2f,
  @location(1) @interpolate(flat) rect: vec4f,
  @location(2) @interpolate(flat) prm: vec4f,
  @location(3) @interpolate(flat) tint: vec4f,
  @location(4) @interpolate(flat) near0: vec4f,
  @location(5) @interpolate(flat) near1: vec4f,
  @location(6) @interpolate(flat) near2: vec4f,
  @location(7) @interpolate(flat) near3: vec4f,
  @location(8) @interpolate(flat) tie: vec4f,
  @location(9) @interpolate(flat) tie2: vec4f,
  @location(10) @interpolate(flat) tie3: vec4f,
};

@vertex fn vs_glass(@builtin(vertex_index) vi: u32, pi: PI) -> GO {
  var c = array<vec2f, 6>(vec2f(0., 0.), vec2f(1., 0.), vec2f(0., 1.), vec2f(0., 1.), vec2f(1., 0.), vec2f(1., 1.));
  // (room round each pane for its shadow — a bare frost has none)
  let m = select(120., 0., pi.prm.z < 0.) * g.ppp;
  let px = pi.rect.xy - m + c[vi] * (pi.rect.zw + 2. * m);
  var o: GO;
  o.pos = vec4f(px / g.res * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.);
  o.px = px;
  o.rect = pi.rect;
  o.prm = pi.prm;
  o.tint = pi.tint;
  o.near0 = pi.near0;
  o.near1 = pi.near1;
  o.near2 = pi.near2;
  o.near3 = pi.near3;
  o.tie = pi.tie;
  o.tie2 = pi.tie2;
  o.tie3 = pi.tie3;
  return o;
}

fn sdr(p: vec2f, b: vec2f, r: f32) -> f32 {
  let q = abs(p) - b + r;
  return length(max(q, vec2f(0.))) + min(max(q.x, q.y), 0.) - r;
}

// The boxes behind the player's controls (place.rs, place_grounds): each is drawn as one shape with the four nearest it (near0 …
// near3), its edge running over into theirs as drops do (how softly, px: tie, into each of them; tie2 and tie3.xy, those into
// one another — 01 02 03 12, 13 23); every pixel by the one box it's nearest to, and all of them make the same of it — no
// seam where they meet.
fn box_d(px: vec2f, r: vec4f, rad: f32) -> f32 {
  let hb = .5 * r.zw;
  return sdr(px - r.xy - hb, hb, min(rad, min(hb.x, hb.y)));
}
fn melt(a: vec4f, b: vec4f, m: f32, k: vec4f) -> f32 {
  let h = max(k - abs(a - b) - (min(a, b) - m), vec4f(0.)) / max(k, vec4f(1e-6));
  return .25 * dot(h * h, k);
}
// (how far px is from the whole shape; from this box, and from the four)
struct Joint { d: f32, own: f32, near: vec4f };
fn joint(px: vec2f, i: GO) -> Joint {
  let own = box_d(px, i.rect, i.prm.x);
  var n = vec4f(1e6);
  if (i.near0.z > 0.) { n.x = box_d(px, i.near0, i.prm.x); }
  if (i.near1.z > 0.) { n.y = box_d(px, i.near1, i.prm.x); }
  if (i.near2.z > 0.) { n.z = box_d(px, i.near2, i.prm.x); }
  if (i.near3.z > 0.) { n.w = box_d(px, i.near3, i.prm.x); }
  let m = min(own, min(min(n.x, n.y), min(n.z, n.w)));
  return Joint(m - melt(vec4f(own), n, m, i.tie) - melt(n.xxxy, n.yzwz, m, i.tie2) - melt(n.yzyz, n.wwww, m, vec4f(i.tie3.xy, 0., 0.)), own, n);
}
// (another's pixel: nearer to it, or as near and that one drawn first — tie3.z: 1, 2, 4, 8)
fn others(j: Joint, i: GO) -> bool {
  let first = vec4f(vec4u(u32(i.tie3.z)) & vec4u(1u, 2u, 4u, 8u));
  return any(j.near < vec4f(j.own)) || dot(select(vec4f(0.), vec4f(1.), j.near == vec4f(j.own)), first) > 0.;
}
// (how much each of the five counts there)
struct Shares { own: f32, near: vec4f };
fn shares(j: Joint) -> Shares {
  let m = min(j.own, min(min(j.near.x, j.near.y), min(j.near.z, j.near.w)));
  let o = exp((m - j.own) / (9. * g.ppp));
  let n = exp((m - j.near) / (9. * g.ppp));
  let sum = o + dot(n, vec4f(1.));
  return Shares(o / sum, n / sum);
}

// a bare frost's backdrop at px: blurred b px (a CSS blur's, in pixels) in all — the blurred copy's own ~10 points and 5 × 5
// taps of it for the rest —, read only inside rect: what's past its edges mirrored back in, as a backdrop-filter reads
fn frosted(px: vec2f, rect: vec4f, b: f32) -> vec3f {
  let d = sqrt(max(b * b - 106. * g.ppp * g.ppp, 0.));
  var w = array<f32, 5>(1., 4., 6., 4., 1.);
  let lo = rect.xy;
  let hi = rect.xy + rect.zw;
  var c = vec3f(0.);
  for (var y = 0; y < 5; y++) {
    for (var x = 0; x < 5; x++) {
      var q = px + vec2f(f32(x - 2), f32(y - 2)) * d;
      q = select(q, 2. * lo - q, q < lo);
      q = select(q, 2. * hi - q, q > hi);
      c += textureSampleLevel(tb, smp, q / g.res, 0.).rgb * w[x] * w[y];
    }
  }
  return c / 256.;
}

// rect: the pane, in pixels · prm: x its corners' radius (px), y not read, z its shadow (1 none: its owner draws its own;
// under 0 a bare frost, blurred -z px: no hairline, no shadow), w its kind (a panel: 2 whole … 2.4 gone) · tint: a
// panel's colour, and how much of it (a) lies over the backdrop
@fragment fn fs_glass(i: GO) -> @location(0) vec4f {
  let hb = .5 * i.rect.zw;
  let r = min(i.prm.x, min(hb.x, hb.y));
  let p = i.px - (i.rect.xy + hb);
  let alone = i.near0.z <= 0.;
  let at = select(floor(i.px) + .5, i.px, alone); // (the same place, to the last bit, for each of them)
  let j = joint(at, i);
  let d = j.d;
  let uv = i.px / g.res;
  let kind = i.prm.w;
  let s = g.ppp;
  let aa = clamp(.5 - d, 0., 1.);
  let depth = max(-d, 0.);
  let soft = soft_at(uv); // (read before any branch: a picture is read in every pixel alike)
  if (i.prm.z < 0.) {
    return vec4f(mix(frosted(i.px, i.rect, -i.prm.z), i.tint.rgb, i.tint.a) * aa, aa);
  }
  if (!alone && others(j, i)) { return vec4f(0.); }
  // a panel: the page's colour over the blurred backdrop, a hairline in the ink, a deep soft shadow under it
  var c = mix(soft, i.tint.rgb, i.tint.a);
  var hair = .14;
  if (i.prm.y > 1.5) {
    // (the player's bars — prm.y 2: the page's colour deep at the top, the backdrop coming through towards the foot; the
    // hairline lit from above, fine and clear at the top, quiet at the foot)
    var v = clamp(p.y / max(hb.y, 1.) * .5 + .5, 0., 1.);
    if (!alone) {
      let w = shares(j);
      let hs = vec4f(i.near0.w, i.near1.w, i.near2.w, i.near3.w);
      v = w.own * clamp((at.y - i.rect.y) / max(i.rect.w, 2.), 0., 1.) + dot(w.near, clamp((at.y - vec4f(i.near0.y, i.near1.y, i.near2.y, i.near3.y)) / max(hs, vec4f(2.)), vec4f(0.), vec4f(1.)));
    }
    c = mix(soft, i.tint.rgb, clamp(i.tint.a + mix(.2, -.16, v), 0., 1.));
    hair = mix(.34, .12, v);
  }
  c = mix(c, g.ink.rgb, (1. - smoothstep(0., 1.2 * s, depth)) * hair);
  let ds = joint(at - vec2f(0., 30. * s), i).d;
  let sa = (1. - smoothstep(-40. * s, 40. * s, ds)) * .6 * (1. - i.prm.z); // (prm.z 1: no shadow, its owner draws its own)
  // (coming in, as the page's panels do: faded by its kind's fraction — 2 whole … 2.4 gone)
  let fo = select(1., clamp(1. - (kind - 2.) * 2.5, 0., 1.), kind < 2.5);
  return (vec4f(0., 0., 0., sa) * (1. - aa) + vec4f(c * aa, aa)) * fo;
}
