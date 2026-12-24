// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Smoke: domain-warped noise folding over itself, lit from one side so it has body — bright where it faces the light,
// deep in the mood's second colour in its folds, its thin edges glowing; the bass lights it, the mids bring the
// second colour up, the highs make its edges flicker
const VIG = true;
fn scene(uv: vec2f, t: f32, fc: vec2f) -> vec3f {
  var col = g.c0.rgb;
  let C1 = g.c1.rgb;
  let C2 = g.c2.rgb;
  let q = vec2f(fbm(uv * 1.3 + t), fbm(uv * 1.3 - t + 4.7));
  let r = vec2f(fbm(uv * 1.1 + 2.6 * g.f.y * q + vec2f(1.7, 9.2) + t * 1.4 + g.bass * .4),
                fbm(uv * 1.1 + 2.6 * g.f.y * q + vec2f(8.3, 2.8) - t * 1.1));
  let w = uv * .9 + 3. * g.f.y * r;
  let f = fbm(w);
  // its body: how the smoke a hair toward the light compares (lit where it rises toward it, shadowed behind)
  let ld = normalize(vec2f(cos(t * .6), sin(t * .6) * .6 + .5));
  let lit = clamp((fbm(w + ld * .06) - f) * -9. + .5, 0., 1.);
  let dens = smoothstep(.3, .8, f);
  col = mix(col, C2 * .5, smoothstep(.2, .6, f) * (1. - lit) * .6); // (the folds, deep)
  col = mix(col, C1, smoothstep(.42, .9, f) * (.45 + g.bass * .6) * (.5 + lit * .8));
  col = mix(col, C2, smoothstep(.6, .95, r.x) * (.3 + g.mid * .7));
  col += mix(C1, vec3f(1.), .35) * dens * lit * lit * .3 * (1. + g.bass * .8) * g.f.w; // (where it faces the light)
  col += C1 * pow(max(0., 1. - abs(f - .5) * 10.), 8.) * (.12 + g.high * 1.2) * g.f.w;
  if (g.qf > .5) { // silk: fine glowing threads woven through the smoke
    let s = fbm(uv * 3.2 + r * 2.2 - t * 1.6);
    col += mix(C1, C2, .5) * pow(max(0., 1. - abs(s - .5) * 7.), 12.) * .32 * (.7 + g.mid) * (.6 + lit * .6) * g.f.w;
  }
  return col;
}
