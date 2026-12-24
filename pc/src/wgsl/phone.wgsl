// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A phone's backdrop, worked out at a few pixels a point (settings.rs: phone_px), and how it ends: toned towards the
// page's colour as far as a page asks (p1), then the film grain (post.wgsl's fs_blit). In the scene's own pass where that
// draws straight on the screen (p0: 1 — on the pages the picture behind them is itself that small, and the display
// stretches it), else as the small picture is put on screen: one look at it a pixel.
fn toned(was: vec3f, at: vec2f) -> vec3f {
  var c = mix(clamp(was, vec3f(0.), vec3f(1.)), g.c0.rgb, g.p1);
  if (g.grain > 0.) {
    let p = at / g.ppp + g.gt * vec2f(37., 61.);
    let nz = .55 + (n(p * 1.7) - .5) * .7; // (as bright and as strong as the computer's three layers of it, in one look)
    c = mix(c, select(vec3f(1.), 2. * c, c < vec3f(.5)), nz * g.grain);
  }
  return c;
}
fn ended(c: vec3f, at: vec2f) -> vec3f {
  if (g.p0 < .5) { return c; }
  return toned(c, at);
}
@fragment fn fs_screen(i: VO) -> @location(0) vec4f { return vec4f(toned(textureSampleLevel(ta, smp, i.uv, 0.).rgb, i.pos.xy), 1.); }
