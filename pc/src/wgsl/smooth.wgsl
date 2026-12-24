// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// A layer drawn into a picture of its own (smooth.rs): egui's shapes, coloured as egui draws them on the screen — the
// colour times the texture, both as stored (sRGB, premultiplied), with the same fine noise against banding — so the
// picture shown whole looks as the layer drawn straight onto the screen does.

struct Locals {
    size: vec2<f32>, // (the window, in points)
    dither: u32,
    _pad: u32,
};
@group(0) @binding(0) var<uniform> locals: Locals;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(2) @binding(0) var smp: sampler;

struct Out {
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) c: u32) -> Out {
    var o: Out;
    o.uv = uv;
    o.color = vec4<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u), f32(c >> 24u)) / 255.0;
    o.pos = vec4<f32>(2.0 * p.x / locals.size.x - 1.0, 1.0 - 2.0 * p.y / locals.size.y, 0.0, 1.0);
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    var c = i.color * textureSample(tex, smp, i.uv);
    if locals.dither == 1u {
        // (interleaved gradient noise, a little under a step of 8 bits)
        let n = fract(52.9829189 * fract(0.06711056 * i.pos.x + 0.00583715 * i.pos.y));
        c = vec4<f32>(c.rgb + (n - 0.5) * 0.95 / 255.0, c.a);
    }
    return c;
}
