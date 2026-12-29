// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The Glass theme's panes (themes/look.rs, gfx.rs): frosted glass laid over what's on the screen, lit by what's behind it.
// White light is split into its colours, as a prism does; over each side of a pane the light beside it runs in, deep, melting
// and dying away the further in it is; its body is all the light behind it melted together, lit up as a whole where that's
// dim; round it one fine line of its own light. Never white. Read after post.wgsl (its pane, its smooth read of tb): ta is
// the light behind, soft, its colours apart (fs_near), td the same, deep (fs_far), tb what's behind, soft, tc the same,
// hardly soft (gfx.rs: soften, deepen, light).
//
// A pane's prm: x its corners' radius (px) · y what it is (3 a panel, 4 a button, 5 the light alone on a dome of it, over what
// the app has drawn there, 6 a panel once more, over what's drawn on it: look.rs's again), which glass in its fraction (the
// mood menu's Glass: 0 Frost, .25 Clear, .5 Smoke) · z the pointer on a button (0…1) · w its kind (2 whole … 2.4 gone). Its
// tint: a panel's page colour; a button's light (its colour), how much of it in a.

@group(1) @binding(2) var td: texture_2d<f32>;
@group(1) @binding(3) var tc: texture_2d<f32>;

// (a small picture read smoothly, as post.wgsl's soft_at reads tb)
fn read(t: texture_2d<f32>, uv: vec2f) -> vec3f {
  let d = vec2f(textureDimensions(t));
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
  let a = (c - 1. + w1 / g0) / d;
  let b = (c + 1. + w3 / g1) / d;
  return (textureSampleLevel(t, smp, a, 0.).rgb * g0.x + textureSampleLevel(t, smp, vec2f(b.x, a.y), 0.).rgb * g1.x) * g0.y
    + (textureSampleLevel(t, smp, vec2f(a.x, b.y), 0.).rgb * g0.x + textureSampleLevel(t, smp, b, 0.).rgb * g1.x) * g1.y;
}

fn lum(c: vec3f) -> f32 { return dot(c, vec3f(.2126, .7152, .0722)); }
fn sat(x: f32) -> f32 { return clamp(x, 0., 1.); }
// (light with hardly any white in it: what's grey or white of it a little of `tone` instead)
fn hue(c: vec3f, tone: vec3f) -> vec3f { let w = min(c.r, min(c.g, c.b)); return c - w * 0.88 + tone * w * 0.38; }
// (the mood's two colours from corner to corner, at `at` of a whole; over Extreme lyrics or a music video, p2, none of them:
// what's grey there stays a quiet grey)
fn tone_at(at: vec2f) -> vec3f { return mix(mix(g.c1.rgb, g.c2.rgb, smoothstep(.1, .9, .35 * at.x + .65 * at.y)), vec3f(.5), g.p2); }
// (how bright a light is, as a colour: its strongest part)
fn high(c: vec3f) -> f32 { return max(c.r, max(c.g, c.b)); }
// (its brightest held under 1, its colour kept)
fn held(c: vec3f) -> vec3f { let m = max(high(c), .0001); return c * (1. - exp(-1.25 * m)) / m; }
// (held under m, softly: what's well below it as it is. A pane is never brighter than what's behind it, but at its very edge:
// over a dim background it's dim and calm)
fn under(c: vec3f, m: f32) -> vec3f { let h = high(c) / m; return c / pow(1. + h * h * h * h, .25); }
// (its colours strong, its darks dark; the brighter a colour is to the eye the more it's held back, `k`, so words read on it)
fn quiet(l: vec3f, k: f32) -> vec3f {
  var c = max(mix(vec3f(lum(l)), l, 0.95), vec3f(0.));
  c /= 1. + k * max(lum(c) - .12, 0.) + .55 * max(high(c) - .35, 0.);
  c = mix(c, c * c * (3. - 2. * c), .30);
  return c + tone_at(vec2f(0.)) * .03 + .004;
}

// the light behind a layer of panes, made once a frame (gfx.rs' light): each colour of it read from a place of its own, as a
// prism spreads white light, from what's soft and what's deep. Kept as square roots: the darks' steps fine enough to be lit up
@fragment fn fs_near(i: VO) -> @location(0) vec4f {
  let w = vec2f(3., 2.25) * g.ppp / g.res;
  let c = vec3f(textureSampleLevel(ta, smp, i.uv - w, 0.).r, textureSampleLevel(ta, smp, i.uv, 0.).g, textureSampleLevel(ta, smp, i.uv + w, 0.).b);
  return vec4f(sqrt(hue(c, tone_at(i.uv))), 1.);
}
@fragment fn fs_far(i: VO) -> @location(0) vec4f {
  let w = vec2f(5.5, 4.25) * g.ppp / g.res;
  return vec4f(sqrt(hue(vec3f(soft_at(i.uv - w).r, soft_at(i.uv).g, soft_at(i.uv + w).b), tone_at(i.uv))), 1.);
}
fn near(q: vec2f) -> vec3f { let c = read(ta, q / g.res); return c * c; }
fn far(q: vec2f) -> vec3f { let c = textureSampleLevel(td, smp, q / g.res, 0.).rgb; return c * c; }

// a phone's (gfx.rs' frost_screen): its panes are laid by Kotlin over all of this program's screen (Glass.kt), from the same
// light, painted as they show it: at their sides (fs_rim), and their body (fs_body; Clear's: fs_clear), lit up by how much
// light there is round each place. ta is what's behind, soft — Clear's body: hardly —, tb deep
fn lit_up(uv: vec2f) -> vec2f { // (… and how bright it is there as it is)
  let d = vec2f(textureDimensions(tb));
  let r = .22 * min(d.x, d.y) / d * vec2f(1., 1.5);
  var level = 0.;
  var whole = 0.;
  for (var k = 0; k < 9; k++) {
    let o = vec2f(f32(k % 3), f32(k / 3)) - 1.;
    let c = textureSampleLevel(tb, smp, clamp(uv + o * r, vec2f(0.), vec2f(1.)), 0.).rgb;
    level += high(hue(c, tone_at(vec2f(0.)))) / 9.;
    whole += high(c) / 9.;
  }
  return vec2f(clamp(pow(.33 / (level + .02), .4), 1.1, 1.8), whole + .05);
}
fn aside(k: f32) -> vec2f { let d = vec2f(textureDimensions(tb)); return vec2f(.8, .6) * k * min(d.x, d.y) / d; }
@fragment fn fs_rim(i: VO) -> @location(0) vec4f {
  let w = aside(.009);
  let c = mix(vec3f(textureSampleLevel(ta, smp, i.uv - w, 0.).r, textureSampleLevel(ta, smp, i.uv, 0.).g, textureSampleLevel(ta, smp, i.uv + w, 0.).b), soft_at(i.uv), .4);
  let l = lit_up(i.uv);
  return vec4f(quiet(under(held(hue(c, tone_at(i.uv)) * l.x * 1.8), 1.5 * l.y), 1.6), 1.);
}
@fragment fn fs_body(i: VO) -> @location(0) vec4f {
  let w = aside(.017);
  let c = vec3f(soft_at(i.uv - w).r, soft_at(i.uv).g, soft_at(i.uv + w).b);
  let l = lit_up(i.uv);
  return vec4f(quiet(under(held(hue(c, tone_at(i.uv)) * l.x), l.y), 5.), 1.);
}
@fragment fn fs_clear(i: VO) -> @location(0) vec4f {
  let c = textureSampleLevel(ta, smp, i.uv, 0.).rgb;
  let l = lit_up(i.uv);
  return vec4f(quiet(under(held(hue(c, tone_at(i.uv)) * l.x), l.y), 5.), 1.);
}

@vertex fn vs_lens(@builtin(vertex_index) vi: u32, pi: PI) -> GO {
  var c = array<vec2f, 6>(vec2f(0., 0.), vec2f(1., 0.), vec2f(0., 1.), vec2f(0., 1.), vec2f(1., 0.), vec2f(1., 1.));
  let small = pi.prm.y >= 4. && pi.prm.y < 6.;
  let m = select(80., 18., small) * g.ppp; // (room round it for its shadow)
  // (what reaches the window's own edge goes on past it: no rim along the window's border)
  let past = vec2f(60. * g.ppp);
  let end = pi.rect.xy + pi.rect.zw;
  let lo = pi.rect.xy - select(vec2f(0.), past, pi.rect.xy < vec2f(1.));
  let hi = end + select(vec2f(0.), past, end > g.res - 1.);
  let px = lo - m + c[vi] * (hi - lo + 2. * m);
  var o: GO;
  o.pos = vec4f(px / g.res * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.);
  o.px = px;
  o.rect = vec4f(lo, pi.rect.zw + (pi.rect.xy - lo) + (hi - end)); // (as sent, to the last bit: those it runs into have it so)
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

// a pane's body at px, `rect` its own or that of a box it runs into (post.wgsl's joint), d from the whole shape's edge: its
// colour, the light that's in its edge there, the mood's tone, and where in it that is (0…1)
struct Body { c: vec3f, rim: vec3f, tone: vec3f, at: vec2f };
fn body(rect: vec4f, px: vec2f, d: f32, small: bool, look: vec3f, i: GO) -> Body {
  let s = g.ppp;
  let hb = .5 * rect.zw;
  let p = px - (rect.xy + hb);
  let mn = min(hb.x, hb.y);
  let at = clamp((px - rect.xy) / rect.zw, vec2f(0.), vec2f(1.));

  // its body: all of the light behind it melted together, its colours apart; a page over most of the window and a large
  // panel the most, a bar less (its light would be one flat tone)
  let part = min(rect.zw, g.res) / g.res;
  let page = select(smoothstep(.45, .62, part.x * part.y), 0., small);
  let large = smoothstep(18., 80., mn / s);
  let tone = tone_at(at);
  // (how much light there is behind all of it, its white gone, and as it is: a dim wall's is lit up a little as a whole)
  var level = 0.;
  var whole = 0.;
  for (var k = 0; k < 9; k++) {
    let q = rect.xy + rect.zw * (vec2f(f32(k % 3), f32(k / 3)) + .5) / 3.;
    level += high(far(q)) / 9.;
    whole += high(textureSampleLevel(tb, smp, q / g.res, 0.).rgb) / 9.;
  }
  let gain = clamp(pow(0.33 / (level + .02), 0.4), 1.1, 1.8);
  var c: vec3f;
  let near_too = select(.4 * (1. - large) * (1. - page), .2, small);
  if (look.y > .5) {
    c = hue(mix(read(tc, px / g.res), soft_at(px / g.res), .5), tone); // (Clear's: seen through)
  } else {
    c = far(px);
    if (near_too > .01) { c = mix(c, near(px), near_too); }
  }

  // over each of its sides the light beside it runs in: what lies along the side drawn far into the pane, its colours
  // further and further apart, melting and dying away the further in it is
  let reach = select(clamp(.62 * mn, 14. * s, 170. * s) * (1. - .55 * look.y), .8 * mn, small);
  let inside = vec4f(p + hb, hb - p);
  var flow = vec3f(0.);
  var most = 0.;
  for (var k = 0; k < 4; k++) {
    let x = max(inside[k], 0.);
    var w = exp(-1.7 * x / reach) * sat(4. - x / reach);
    if (w < .01) { continue; }
    let out = vec2f(f32(k == 2) - f32(k == 0), f32(k == 3) - f32(k == 1));
    if (i.near0.z > 0.) { w *= clear_of(px + out * x, i); } // (none over a side it has run into another box with)
    let q = px + out * x * (.76 - .40 * sat(x / (1.5 * reach)));
    let m = sat(1.33 * x / reach - .2);
    var l = far(q);
    if (m < 1.) { l = mix(near(q), l, m); }
    flow += l * w;
    most = max(most, w);
  }
  let rim = held(flow * gain * mix(1.2, 2., exp(d / (30. * s))));
  c = held(c * gain) * (1. - .6 * most) + rim * mix(1., .5, page);
  c = under(c, (whole + .05) * mix(1., 1.5, exp(d / (30. * s))));

  // words read on it: held back in its middle
  c = quiet(c * dot(look, vec3f(1., .95, .6)), mix(5., 1.2, exp(d / (.22 * reach))));
  if (!small) {
    c = mix(c, i.tint.rgb, dot(look, vec3f(.0, .10, .40)) + .16 * page);
  }
  return Body(c, rim, tone, at);
}
// (whether a place on a box's side is on the outline of the shape they make together, or inside it)
fn clear_of(px: vec2f, i: GO) -> f32 { return smoothstep(-8. * g.ppp, -g.ppp, joint(px, i).d); }
// (a shadow's depth: as the pane's size — a large one stands higher over the page than a bar)
fn tall_of(r: vec4f) -> f32 { return clamp(.25 * min(r.z, r.w), 11. * g.ppp, 38. * g.ppp); }

@fragment fn fs_lens(i: GO) -> @location(0) vec4f {
  let s = g.ppp;
  let which = fract(i.prm.y);
  let look = vec3f(f32(which < .1), f32(which > .1 && which < .4), f32(which > .4)); // (Frost, Clear, Smoke)
  let small = i.prm.y >= 4. && i.prm.y < 6.;
  let dome = small && i.prm.y >= 5.;
  let on = i.prm.z;
  let mn = .5 * min(i.rect.z, i.rect.w);
  let alone = i.near0.z <= 0.;
  let px = select(floor(i.px) + .5, i.px, alone); // (the same place, to the last bit, for each box of a shape)
  let j = joint(px, i);
  if (!alone && others(j, i)) { return vec4f(0.); }
  let d = j.d;
  let aa = sat(.5 - d);
  let share = shares(j);

  // under it: a panel's shadow, the light one a frosted pane has (post.wgsl: 30 down, 40 soft, at a panel's size), never a
  // dark band round it; a button's, small. No glow round it, lit or not
  var sh = 0.;
  if (small) {
    let ds = joint(px - vec2f(0., 2.5 * s), i).d;
    sh = .16 * exp(-pow(max(ds, 0.) / (5. * s), 2.));
  } else {
    let tall = share.own * tall_of(i.rect) + dot(share.near, vec4f(tall_of(i.near0), tall_of(i.near1), tall_of(i.near2), tall_of(i.near3)));
    sh = .24 * (1. - smoothstep(-1.05 * tall, 1.05 * tall, joint(px - vec2f(0., .79 * tall), i).d));
  }
  let fade = select(1., clamp(1. - (i.prm.w - 2.) * 2.5, 0., 1.), i.prm.w < 2.5);
  if (aa <= 0.) { return vec4f(0., 0., 0., sh) * f32(!dome) * fade; } // (nothing of the pane itself here)

  // its edge, rounded over its last bv
  let bv = select(clamp(.40 * mn, 10. * s, 40. * s), min(.9 * mn, 12. * s), small);
  let t = sat(-d / bv);

  var b = body(i.rect, px, d, small, look, i);
  if (!alone) {
    b = Body(b.c * share.own, b.rim * share.own, b.tone * share.own, b.at * share.own);
    for (var k = 0; k < 4; k++) {
      let w = share.near[k];
      if (w < .002) { continue; }
      let o = body(select(select(i.near0, i.near1, k == 1), select(i.near2, i.near3, k == 3), k > 1), px, d, small, look, i);
      b = Body(b.c + o.c * w, b.rim + o.rim * w, b.tone + o.tone * w, b.at + o.at * w);
    }
  }
  var c = b.c;
  let rim = b.rim;
  let tone = b.tone;
  let at = b.at;
  let gr = hl(floor(i.px - i.rect.xy));

  // a button: a clearer spot of it, lit a little from above — in its colour where it's picked
  if (small) {
    c += tone * (.035 + .06 * on) * mix(1.5, .6, at.y);
    let gem = i.tint.rgb * mix(1.12, .84, at.y) + .08 * smoothstep(.55, 1., at.y);
    c = mix(c, gem, i.tint.a * mix(.70, .90, t));
  }

  // its grain: frost's own, fine and still, held to the pane
  c += (gr - hl(floor(i.px - i.rect.xy) + 71.)) * (.010 + .012 * lum(c)) * dot(look, vec3f(1., .3, .8));

  // its border: one fine line of the light that's in its edge there, in its own colour — the mood's where none is —, a
  // little brighter by the lamp up at the left and at the far corner; a button's a quiet one. Never white
  let u = .5 * (at.x + at.y);
  let lamp = pow(sat(1. - 1.9 * u), 1.6) + .8 * pow(sat(2. * u - 1.), 1.7);
  let q = (d + .6 * s) / (.62 * s);
  let prof = exp(-q * q);
  let e = rim - .8 * min(rim.r, min(rim.g, rim.b)) + select(tone * .06, mix(tone, i.tint.rgb, i.tint.a) * .25, small);
  let me = max(e.r, max(e.g, e.b));
  let own = e / max(me, .001);
  let line = own * sqrt(.25 / max(lum(own), .25)); // (as bright to the eye in every colour: green shines more than violet)
  let lit = 1. - exp(-3. * me);
  c = mix(c, line, prof * sat(select(.14 + .22 * lamp + .40 * lit, .10 + .10 * lamp + .12 * lit + .10 * on, small)));

  if (dome) { return vec4f(line * prof * (.14 + .20 * lamp), .35 * smoothstep(.5, 0., t)) * aa * fade; }
  let out = 1. - aa;
  return (vec4f(clamp(c, vec3f(0.), vec3f(1.)) * aa, aa) + vec4f(0., 0., 0., sh * out)) * fade;
}
